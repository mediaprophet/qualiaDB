// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-heap RLN slot conflict/slashing table and widened human-attention cooldown window.

use qualia_vault::{ct_eq_32, recover_slash_key, RlnShare};

/// Open-addressed RLN nullifier table capacity (`>= 10,000` ticks across all tick kinds).
pub const MAX_RLN_SLOTS: usize = 16_384;
const RLN_SLOT_MASK: usize = MAX_RLN_SLOTS - 1;
const RLN_BITSET_WORDS: usize = MAX_RLN_SLOTS / 64;

/// Widened fixed zero-heap cooldown window capacity for verified human-attention deduplication.
pub const MAX_ATTENTION_WINDOW_ENTRIES: usize = 512;

/// Outcome of probing the RLN slot table before committing state.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RlnSlotCheck {
    Available(usize),
    DuplicateNullifier,
    DoubleSpendSlashed { recovered_slash_key: Option<u32> },
    TableFull,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct RlnSlotEntry {
    epoch_slot: u32,
    x: u32,
    y: u32,
    c1: [u8; 32],
}

impl RlnSlotEntry {
    const EMPTY: Self = Self { epoch_slot: 0, x: 0, y: 0, c1: [0u8; 32] };
}

/// Zero-heap open-addressed RLN `(epoch_slot, x, y)` conflict and slashing table.
#[derive(Clone)]
pub struct RlnSlotTable {
    entries: [RlnSlotEntry; MAX_RLN_SLOTS],
    occupied: [u64; RLN_BITSET_WORDS],
    count: usize,
}

impl RlnSlotTable {
    pub const fn new() -> Self {
        Self {
            entries: [RlnSlotEntry::EMPTY; MAX_RLN_SLOTS],
            occupied: [0u64; RLN_BITSET_WORDS],
            count: 0,
        }
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.count
    }

    #[inline]
    const fn is_occupied(&self, idx: usize) -> bool {
        ((self.occupied[idx >> 6] >> (idx & 63)) & 1) != 0
    }

    #[inline]
    fn set_occupied(&mut self, idx: usize) {
        self.occupied[idx >> 6] |= 1u64 << (idx & 63);
    }

    #[inline]
    const fn slot_hash(epoch_slot: u32) -> usize {
        // Multiplicative integer mixer (zero floats) for uniform open-addressing probe starts.
        let mixed = epoch_slot.wrapping_mul(0x9E37_79B1);
        (mixed ^ (mixed >> 16)) as usize & RLN_SLOT_MASK
    }

    /// Read-only probe checking `c1` consistency, duplicate `(slot, x, y)`, or slashable conflict.
    pub fn probe(&self, share: &RlnShare, c1: &[u8; 32]) -> RlnSlotCheck {
        let start = Self::slot_hash(share.epoch_slot);
        for offset in 0..MAX_RLN_SLOTS {
            let idx = (start + offset) & RLN_SLOT_MASK;
            if !self.is_occupied(idx) {
                return RlnSlotCheck::Available(idx);
            }
            let e = self.entries[idx];
            if e.epoch_slot == share.epoch_slot {
                if !ct_eq_32(&e.c1, c1) {
                    return RlnSlotCheck::DoubleSpendSlashed { recovered_slash_key: None };
                }
                if e.x == share.x && e.y == share.y {
                    return RlnSlotCheck::DuplicateNullifier;
                }
                let existing = RlnShare { epoch_slot: e.epoch_slot, x: e.x, y: e.y };
                return RlnSlotCheck::DoubleSpendSlashed {
                    recovered_slash_key: recover_slash_key(&existing, share),
                };
            }
        }
        RlnSlotCheck::TableFull
    }

    /// Commits a previously probed `Available(idx)` slot after all tick validations succeed.
    #[inline]
    pub fn commit(&mut self, idx: usize, share: &RlnShare, c1: [u8; 32]) {
        debug_assert!(!self.is_occupied(idx));
        self.entries[idx] = RlnSlotEntry {
            epoch_slot: share.epoch_slot,
            x: share.x,
            y: share.y,
            c1,
        };
        self.set_occupied(idx);
        self.count += 1;
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct AttentionEntry {
    artifact_digest: [u8; 32],
    rln_epoch_slot: u32,
    rln_x_m31: u32,
    issued_epoch: u64,
    active: u8,
    _pad: [u8; 7],
}

impl AttentionEntry {
    const EMPTY: Self = Self {
        artifact_digest: [0u8; 32],
        rln_epoch_slot: 0,
        rln_x_m31: 0,
        issued_epoch: 0,
        active: 0,
        _pad: [0u8; 7],
    };
}

/// Outcome of probing the widened attention deduplication window without mutating state.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AttentionCheck {
    Available(usize),
    DuplicateArtifact,
    DuplicateNullifier,
    WindowFull,
}

/// Fixed 512-entry zero-heap cooldown window for verified human-attention deduplication.
#[derive(Clone)]
pub struct AttentionWindow {
    entries: [AttentionEntry; MAX_ATTENTION_WINDOW_ENTRIES],
}

impl AttentionWindow {
    pub const fn new() -> Self {
        Self { entries: [AttentionEntry::EMPTY; MAX_ATTENTION_WINDOW_ENTRIES] }
    }

    /// Read-only probe treating entries aged `>= cooldown_secs` as logically expired.
    pub fn probe(
        &self,
        artifact_digest: &[u8; 32],
        rln_epoch_slot: u32,
        rln_x_m31: u32,
        now_epoch: u64,
        cooldown_secs: u64,
    ) -> AttentionCheck {
        let mut free_slot = None;
        for (idx, e) in self.entries.iter().enumerate() {
            let expired = e.active != 0 && now_epoch.saturating_sub(e.issued_epoch) >= cooldown_secs;
            if e.active == 0 || expired {
                if free_slot.is_none() {
                    free_slot = Some(idx);
                }
                continue;
            }
            if ct_eq_32(&e.artifact_digest, artifact_digest) {
                return AttentionCheck::DuplicateArtifact;
            }
            if e.rln_epoch_slot == rln_epoch_slot && e.rln_x_m31 == rln_x_m31 {
                return AttentionCheck::DuplicateNullifier;
            }
        }
        match free_slot {
            Some(idx) => AttentionCheck::Available(idx),
            None => AttentionCheck::WindowFull,
        }
    }

    /// Commits a verified attention entry into the slot returned by `probe`.
    #[inline]
    pub fn commit(
        &mut self,
        idx: usize,
        artifact_digest: [u8; 32],
        rln_epoch_slot: u32,
        rln_x_m31: u32,
        now_epoch: u64,
    ) {
        self.entries[idx] = AttentionEntry {
            artifact_digest,
            rln_epoch_slot,
            rln_x_m31,
            issued_epoch: now_epoch,
            active: 1,
            _pad: [0u8; 7],
        };
    }
}
