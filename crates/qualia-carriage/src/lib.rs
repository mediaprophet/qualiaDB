// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` zero-surveillance QDNF packet carriage and verified human-attention micro-tick clearing.

#![no_std]
#![forbid(unsafe_code)]

use core::fmt;
use core::mem::{align_of, offset_of, size_of};
use qualia_vault::{
    ct_eq_32, digest_to_m31_x, evaluate_rln_share, recover_slash_key, LeU128, RlnShare,
    ScopedVelocityEnvelope, BASIS_POINTS_ONE_HUNDRED_PCT, DOMAIN_MASK_CARRIAGE,
    DOMAIN_MASK_CPC_CPM_MEDIA, M31_PRIME,
};

/// Tick flag marking the final flush closing the carriage channel session.
pub const TICK_FLAG_FINAL_FLUSH: u8 = 1 << 0;
/// Tick flag marking sponsor-subsidized commons media or carriage delivery.
pub const TICK_FLAG_SPONSOR_SUBSIDIZED: u8 = 1 << 1;
/// Tick flag marking a multi-hop relay split across two or more distinct relays.
pub const TICK_FLAG_MULTI_HOP_SPLIT: u8 = 1 << 2;
/// Bitmask of all valid `QdnfCarriageMicroTick.flags` bits.
pub const TICK_ALLOWED_FLAGS_MASK: u8 =
    TICK_FLAG_FINAL_FLUSH | TICK_FLAG_SPONSOR_SUBSIDIZED | TICK_FLAG_MULTI_HOP_SPLIT;

/// Maximum number of distinct relay hops per cleared micro-tick.
pub const MAX_RELAY_HOPS: usize = 8;
/// Fixed zero-heap cooldown window capacity for verified human-attention deduplication.
pub const MAX_ATTENTION_WINDOW_ENTRIES: usize = 64;
/// Default minimum human dwell duration (seconds) required for CPC/CPM attention ticks.
pub const DEFAULT_MIN_ATTENTION_DWELL_SECS: u32 = 5;
/// Default anti-bot-wash cooldown duration (seconds) per `(session, artifact)`.
pub const DEFAULT_ATTENTION_COOLDOWN_SECS: u64 = 60;
/// All carriage, compute, and verified human-attention ticks receive non-royalty treatment.
pub const CARRIAGE_IS_NON_ROYALTY: bool = true;

/// Discriminant for `QdnfCarriageMicroTick.unit_kind` (non-royalty carriage classifications).
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CarriageUnitKind {
    PerMiBCarriage = 0x01,
    VerifiedHumanAttentionCpm = 0x02,
    SparqlComputeTick = 0x03,
}

impl CarriageUnitKind {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x01 => Some(Self::PerMiBCarriage),
            0x02 => Some(Self::VerifiedHumanAttentionCpm),
            0x03 => Some(Self::SparqlComputeTick),
            _ => None,
        }
    }
    #[inline]
    pub const fn required_domain_mask(self) -> u64 {
        match self {
            Self::PerMiBCarriage | Self::SparqlComputeTick => DOMAIN_MASK_CARRIAGE,
            Self::VerifiedHumanAttentionCpm => DOMAIN_MASK_CPC_CPM_MEDIA,
        }
    }
    #[inline] pub const fn is_non_royalty(self) -> bool { CARRIAGE_IS_NON_ROYALTY }
    #[inline]
    pub const fn tax_treatment(self) -> CarriageTaxTreatment {
        match self {
            Self::PerMiBCarriage => CarriageTaxTreatment::NonRoyaltyPacketCarriage,
            Self::VerifiedHumanAttentionCpm => CarriageTaxTreatment::NonRoyaltyMediaAttention,
            Self::SparqlComputeTick => CarriageTaxTreatment::NonRoyaltyComputeCarriage,
        }
    }
}

/// Non-royalty fiscal classification attached to every cleared carriage/attention receipt.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CarriageTaxTreatment {
    NonRoyaltyPacketCarriage = 0x01,
    NonRoyaltyMediaAttention = 0x02,
    NonRoyaltyComputeCarriage = 0x03,
}

/// Fail-closed validation and clearing errors for `qualia-carriage`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CarriageError {
    ChannelClosed, SessionIdMismatch, InvalidUnitKind, InvalidFlags, NonZeroPadding,
    DomainNotPermitted, EnvelopeExpired, InvalidEpochWindow, FutureIssuedEpoch, TickExpired,
    ClockRegression, InvalidRlnFieldElement, RlnNullifierMismatch, InvalidAuthenticator,
    NonMonotonicNonce, NonMonotonicUnits, VelocityCapExceeded, InsufficientAttentionDwell,
    DuplicateAttentionBotWash, DuplicateNullifier, AttentionRateLimitExceeded, EmptyRelayHops,
    TooManyRelayHops, InvalidMultiHopFlag, InvalidRelayNodeId, DuplicateRelayNodeId,
    ZeroRelayShare, RelaySplitSumMismatch, OutputBufferTooSmall, ArithmeticOverflow,
}

/// 128-byte zero-surveillance QDNF carriage and CPC/CPM micro-payment wire tick (Volume III §5.4).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct QdnfCarriageMicroTick {
    pub envelope_session_id: [u8; 32],
    pub cumulative_micro_units: u64,
    pub sequence_nonce: u64,
    pub unit_kind: u8,
    pub flags: u8,
    pub reserved_pad: [u8; 14],
    pub compact_authenticator: [u8; 64],
}

/// 64-byte RLN nullifier, dwell, artifact, and epoch validity proof bound to a micro-tick.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AttentionProof {
    pub rln_epoch_slot: u32,
    pub rln_y_m31: u32,
    pub rln_x_m31: u32,
    pub dwell_duration_secs: u32,
    pub artifact_digest: [u8; 32],
    pub issued_epoch: u64,
    pub expiry_epoch: u64,
}

/// Single relay hop share inside a multi-hop carriage split.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RelayHop {
    pub relay_node_id: [u8; 32],
    pub share_bps: u32,
}

/// 136-byte cleared micro-tick receipt emitted by `CarriageChannelState::clear_tick`.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CarriageClearingReceipt {
    pub envelope_session_id: [u8; 32],
    pub unit_kind: u8,
    pub is_non_royalty: u8,
    pub hop_count: u8,
    pub flags: u8,
    pub rln_epoch_slot: u32,
    pub delta_micro_units: u64,
    pub cumulative_micro_units: u64,
    pub sequence_nonce: u64,
    pub cleared_epoch: u64,
    pub hop_amounts: [u64; MAX_RELAY_HOPS],
}

const _: () = {
    assert!(size_of::<QdnfCarriageMicroTick>() == 128 && align_of::<QdnfCarriageMicroTick>() == 8);
    assert!(offset_of!(QdnfCarriageMicroTick, envelope_session_id) == 0 && offset_of!(QdnfCarriageMicroTick, cumulative_micro_units) == 32);
    assert!(offset_of!(QdnfCarriageMicroTick, sequence_nonce) == 40 && offset_of!(QdnfCarriageMicroTick, unit_kind) == 48);
    assert!(offset_of!(QdnfCarriageMicroTick, flags) == 49 && offset_of!(QdnfCarriageMicroTick, reserved_pad) == 50);
    assert!(offset_of!(QdnfCarriageMicroTick, compact_authenticator) == 64);
    assert!(size_of::<AttentionProof>() == 64 && align_of::<AttentionProof>() == 8);
    assert!(offset_of!(AttentionProof, rln_epoch_slot) == 0 && offset_of!(AttentionProof, rln_y_m31) == 4);
    assert!(offset_of!(AttentionProof, rln_x_m31) == 8 && offset_of!(AttentionProof, dwell_duration_secs) == 12);
    assert!(offset_of!(AttentionProof, artifact_digest) == 16 && offset_of!(AttentionProof, issued_epoch) == 48 && offset_of!(AttentionProof, expiry_epoch) == 56);
    assert!(size_of::<CarriageClearingReceipt>() == 136 && align_of::<CarriageClearingReceipt>() == 8);
    assert!(offset_of!(CarriageClearingReceipt, envelope_session_id) == 0 && offset_of!(CarriageClearingReceipt, unit_kind) == 32);
    assert!(offset_of!(CarriageClearingReceipt, is_non_royalty) == 33 && offset_of!(CarriageClearingReceipt, hop_count) == 34);
    assert!(offset_of!(CarriageClearingReceipt, flags) == 35 && offset_of!(CarriageClearingReceipt, rln_epoch_slot) == 36);
    assert!(offset_of!(CarriageClearingReceipt, delta_micro_units) == 40 && offset_of!(CarriageClearingReceipt, cumulative_micro_units) == 48);
    assert!(offset_of!(CarriageClearingReceipt, sequence_nonce) == 56 && offset_of!(CarriageClearingReceipt, cleared_epoch) == 64 && offset_of!(CarriageClearingReceipt, hop_amounts) == 72);
};

/// Computes the canonical `BLAKE3` digest mapped into the RLN `M31` `x` coordinate.
#[allow(clippy::too_many_arguments)]
pub fn compute_tick_rln_msg_digest(
    session_id: &[u8; 32], cumulative_units: u64, nonce: u64, unit_kind: u8, flags: u8,
    rln_slot: u32, dwell_secs: u32, artifact_digest: &[u8; 32], issued: u64, expiry: u64,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-carriage/rln-msg/v1\0");
    h.update(session_id);
    h.update(&cumulative_units.to_le_bytes());
    h.update(&nonce.to_le_bytes());
    h.update(&[unit_kind, flags]);
    h.update(&rln_slot.to_le_bytes());
    h.update(&dwell_secs.to_le_bytes());
    h.update(artifact_digest);
    h.update(&issued.to_le_bytes());
    h.update(&expiry.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Computes the 64-byte keyed `BLAKE3` XOF compact authenticator binding a tick and `AttentionProof`.
pub fn compute_tick_authenticator(session_mac_key: &[u8; 32], tick: &QdnfCarriageMicroTick, proof: &AttentionProof) -> [u8; 64] {
    let mut h = blake3::Hasher::new_keyed(session_mac_key);
    h.update(b"qualia-carriage/micro-tick-mac/v1\0");
    h.update(&tick.envelope_session_id);
    h.update(&tick.cumulative_micro_units.to_le_bytes());
    h.update(&tick.sequence_nonce.to_le_bytes());
    h.update(&[tick.unit_kind, tick.flags]);
    h.update(&tick.reserved_pad);
    h.update(&proof.rln_epoch_slot.to_le_bytes());
    h.update(&proof.rln_y_m31.to_le_bytes());
    h.update(&proof.rln_x_m31.to_le_bytes());
    h.update(&proof.dwell_duration_secs.to_le_bytes());
    h.update(&proof.artifact_digest);
    h.update(&proof.issued_epoch.to_le_bytes());
    h.update(&proof.expiry_epoch.to_le_bytes());
    let mut out = [0u8; 64];
    h.finalize_xof().fill(&mut out);
    out
}

fn ct_eq_64(a: &[u8; 64], b: &[u8; 64]) -> bool {
    let (mut a0, mut a1, mut b0, mut b1) = ([0u8; 32], [0u8; 32], [0u8; 32], [0u8; 32]);
    a0.copy_from_slice(&a[..32]); a1.copy_from_slice(&a[32..]);
    b0.copy_from_slice(&b[..32]); b1.copy_from_slice(&b[32..]);
    ct_eq_32(&a0, &b0) & ct_eq_32(&a1, &b1)
}

/// Constructs an authenticated `QdnfCarriageMicroTick` and RLN-bound `AttentionProof`.
#[allow(clippy::too_many_arguments)]
pub fn sign_carriage_tick(
    session_mac_key: &[u8; 32], session_id: [u8; 32], cumulative_units: u64, nonce: u64,
    unit_kind: CarriageUnitKind, flags: u8, rln_slash_key: u32, rln_slot: u32,
    dwell_secs: u32, artifact_digest: [u8; 32], issued_epoch: u64, expiry_epoch: u64,
) -> Result<(QdnfCarriageMicroTick, AttentionProof), CarriageError> {
    if (flags & !TICK_ALLOWED_FLAGS_MASK) != 0 { return Err(CarriageError::InvalidFlags); }
    if issued_epoch > expiry_epoch { return Err(CarriageError::InvalidEpochWindow); }
    let rln_msg = compute_tick_rln_msg_digest(&session_id, cumulative_units, nonce, unit_kind.as_u8(), flags, rln_slot, dwell_secs, &artifact_digest, issued_epoch, expiry_epoch);
    let share = evaluate_rln_share(rln_slash_key, rln_slot, &rln_msg);
    let proof = AttentionProof { rln_epoch_slot: share.epoch_slot, rln_y_m31: share.y, rln_x_m31: share.x, dwell_duration_secs: dwell_secs, artifact_digest, issued_epoch, expiry_epoch };
    let mut tick = QdnfCarriageMicroTick { envelope_session_id: session_id, cumulative_micro_units: cumulative_units, sequence_nonce: nonce, unit_kind: unit_kind.as_u8(), flags, reserved_pad: [0u8; 14], compact_authenticator: [0u8; 64] };
    tick.compact_authenticator = compute_tick_authenticator(session_mac_key, &tick, &proof);
    Ok((tick, proof))
}

/// Validates unique non-zero relay node IDs and splits `delta_micro_units` with exact conservation.
pub fn split_carriage_delta(delta: u64, hops: &[RelayHop], out: &mut [u64]) -> Result<usize, CarriageError> {
    if hops.is_empty() { return Err(CarriageError::EmptyRelayHops); }
    if hops.len() > MAX_RELAY_HOPS { return Err(CarriageError::TooManyRelayHops); }
    if out.len() < hops.len() { return Err(CarriageError::OutputBufferTooSmall); }
    let mut bps_sum: u32 = 0;
    for i in 0..hops.len() {
        if ct_eq_32(&hops[i].relay_node_id, &[0u8; 32]) { return Err(CarriageError::InvalidRelayNodeId); }
        if hops[i].share_bps == 0 { return Err(CarriageError::ZeroRelayShare); }
        for j in (i + 1)..hops.len() {
            if ct_eq_32(&hops[i].relay_node_id, &hops[j].relay_node_id) { return Err(CarriageError::DuplicateRelayNodeId); }
        }
        bps_sum = bps_sum.checked_add(hops[i].share_bps).ok_or(CarriageError::ArithmeticOverflow)?;
    }
    if bps_sum != BASIS_POINTS_ONE_HUNDRED_PCT { return Err(CarriageError::RelaySplitSumMismatch); }
    let (denom, total, last) = (BASIS_POINTS_ONE_HUNDRED_PCT as u128, delta as u128, hops.len() - 1);
    let mut allocated: u64 = 0;
    for i in 0..last {
        let amt = ((total * (hops[i].share_bps as u128)) / denom) as u64;
        out[i] = amt;
        allocated = allocated.checked_add(amt).ok_or(CarriageError::ArithmeticOverflow)?;
    }
    out[last] = delta.checked_sub(allocated).ok_or(CarriageError::ArithmeticOverflow)?;
    Ok(hops.len())
}

/// Recovers the RLN slashing secret when two conflicting shares share an `epoch_slot`.
#[inline] pub const fn detect_rln_double_spend(s1: &RlnShare, s2: &RlnShare) -> Option<u32> { recover_slash_key(s1, s2) }

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct AttentionEntry { artifact_digest: [u8; 32], rln_epoch_slot: u32, rln_x_m31: u32, issued_epoch: u64, active: u8 }
impl AttentionEntry {
    const EMPTY: Self = Self { artifact_digest: [0u8; 32], rln_epoch_slot: 0, rln_x_m31: 0, issued_epoch: 0, active: 0 };
}

/// Zero-heap clearing state machine enforcing RLN binding, epoch checks, deduplication, and conservation.
#[derive(Clone)]
pub struct CarriageChannelState {
    envelope_session_id: [u8; 32],
    session_mac_key: [u8; 32],
    max_session_units: u64,
    last_sequence_nonce: u64,
    last_cumulative_units: u64,
    last_epoch: u64,
    total_ticks_cleared: u64,
    total_non_royalty_units: u64,
    min_dwell_secs: u32,
    attention_cooldown_secs: u64,
    has_seen_tick: u8,
    closed: u8,
    recent_attention: [AttentionEntry; MAX_ATTENTION_WINDOW_ENTRIES],
}

impl fmt::Debug for CarriageChannelState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CarriageChannelState")
            .field("envelope_session_id", &self.envelope_session_id)
            .field("last_sequence_nonce", &self.last_sequence_nonce)
            .field("last_cumulative_units", &self.last_cumulative_units)
            .field("total_ticks_cleared", &self.total_ticks_cleared)
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

impl CarriageChannelState {
    /// Initializes a new clearing state anchored to a `ScopedVelocityEnvelope` cap.
    pub const fn new(
        envelope_session_id: [u8; 32], session_mac_key: [u8; 32], max_session_units: u64,
        min_dwell_secs: u32, attention_cooldown_secs: u64,
    ) -> Self {
        Self {
            envelope_session_id, session_mac_key, max_session_units,
            last_sequence_nonce: 0, last_cumulative_units: 0, last_epoch: 0,
            total_ticks_cleared: 0, total_non_royalty_units: 0, min_dwell_secs,
            attention_cooldown_secs, has_seen_tick: 0, closed: 0,
            recent_attention: [AttentionEntry::EMPTY; MAX_ATTENTION_WINDOW_ENTRIES],
        }
    }
    #[inline] pub const fn total_ticks_cleared(&self) -> u64 { self.total_ticks_cleared }
    #[inline] pub const fn total_non_royalty_units(&self) -> u64 { self.total_non_royalty_units }
    #[inline] pub const fn is_closed(&self) -> bool { self.closed != 0 }

    /// Verifies and clears a micro-tick across `hops`, returning a conserved non-royalty receipt.
    pub fn clear_tick(
        &mut self, envelope: &ScopedVelocityEnvelope, tick: &QdnfCarriageMicroTick,
        proof: &AttentionProof, hops: &[RelayHop], now_epoch: u64,
    ) -> Result<CarriageClearingReceipt, CarriageError> {
        if self.closed != 0 { return Err(CarriageError::ChannelClosed); }
        if !ct_eq_32(&tick.envelope_session_id, &self.envelope_session_id)
            || !ct_eq_32(&envelope.envelope_id, &self.envelope_session_id) { return Err(CarriageError::SessionIdMismatch); }
        let kind = CarriageUnitKind::from_u8(tick.unit_kind).ok_or(CarriageError::InvalidUnitKind)?;
        if (tick.flags & !TICK_ALLOWED_FLAGS_MASK) != 0 { return Err(CarriageError::InvalidFlags); }
        if tick.reserved_pad != [0u8; 14] { return Err(CarriageError::NonZeroPadding); }
        if !envelope.is_domain_allowed(kind.required_domain_mask()) { return Err(CarriageError::DomainNotPermitted); }
        if !envelope.is_active_at(now_epoch) { return Err(CarriageError::EnvelopeExpired); }
        if proof.issued_epoch > proof.expiry_epoch { return Err(CarriageError::InvalidEpochWindow); }
        if now_epoch < proof.issued_epoch { return Err(CarriageError::FutureIssuedEpoch); }
        if now_epoch > proof.expiry_epoch { return Err(CarriageError::TickExpired); }
        if self.has_seen_tick != 0 && now_epoch < self.last_epoch { return Err(CarriageError::ClockRegression); }
        if proof.rln_y_m31 >= M31_PRIME { return Err(CarriageError::InvalidRlnFieldElement); }
        let rln_msg = compute_tick_rln_msg_digest(&tick.envelope_session_id, tick.cumulative_micro_units, tick.sequence_nonce, tick.unit_kind, tick.flags, proof.rln_epoch_slot, proof.dwell_duration_secs, &proof.artifact_digest, proof.issued_epoch, proof.expiry_epoch);
        if proof.rln_x_m31 != digest_to_m31_x(&rln_msg) { return Err(CarriageError::RlnNullifierMismatch); }
        let expected_auth = compute_tick_authenticator(&self.session_mac_key, tick, proof);
        if !ct_eq_64(&expected_auth, &tick.compact_authenticator) { return Err(CarriageError::InvalidAuthenticator); }
        if self.has_seen_tick != 0 && tick.sequence_nonce <= self.last_sequence_nonce { return Err(CarriageError::NonMonotonicNonce); }
        if tick.cumulative_micro_units < self.last_cumulative_units { return Err(CarriageError::NonMonotonicUnits); }
        let env_cap = LeU128::from_u64(self.max_session_units);
        let eff_cap = if env_cap.gt(envelope.max_units_per_24h) { envelope.max_units_per_24h } else { env_cap };
        if LeU128::from_u64(tick.cumulative_micro_units).gt(eff_cap) { return Err(CarriageError::VelocityCapExceeded); }
        let is_multi_hop = (tick.flags & TICK_FLAG_MULTI_HOP_SPLIT) != 0;
        if (is_multi_hop && hops.len() < 2) || (!is_multi_hop && hops.len() != 1) { return Err(CarriageError::InvalidMultiHopFlag); }
        let delta = tick.cumulative_micro_units - self.last_cumulative_units;
        let mut hop_amounts = [0u64; MAX_RELAY_HOPS];
        let hop_count = split_carriage_delta(delta, hops, &mut hop_amounts)?;
        let mut free_slot: Option<usize> = None;
        if kind == CarriageUnitKind::VerifiedHumanAttentionCpm {
            if proof.dwell_duration_secs < self.min_dwell_secs { return Err(CarriageError::InsufficientAttentionDwell); }
            for (idx, entry) in self.recent_attention.iter_mut().enumerate() {
                if entry.active != 0 && now_epoch.saturating_sub(entry.issued_epoch) >= self.attention_cooldown_secs {
                    *entry = AttentionEntry::EMPTY;
                }
                if entry.active != 0 {
                    if ct_eq_32(&entry.artifact_digest, &proof.artifact_digest) { return Err(CarriageError::DuplicateAttentionBotWash); }
                    if entry.rln_epoch_slot == proof.rln_epoch_slot && entry.rln_x_m31 == proof.rln_x_m31 { return Err(CarriageError::DuplicateNullifier); }
                } else if free_slot.is_none() { free_slot = Some(idx); }
            }
            if free_slot.is_none() { return Err(CarriageError::AttentionRateLimitExceeded); }
        }
        let next_ticks = self.total_ticks_cleared.checked_add(1).ok_or(CarriageError::ArithmeticOverflow)?;
        let next_total = self.total_non_royalty_units.checked_add(delta).ok_or(CarriageError::ArithmeticOverflow)?;
        if let Some(idx) = free_slot {
            self.recent_attention[idx] = AttentionEntry { artifact_digest: proof.artifact_digest, rln_epoch_slot: proof.rln_epoch_slot, rln_x_m31: proof.rln_x_m31, issued_epoch: now_epoch, active: 1 };
        }
        self.last_sequence_nonce = tick.sequence_nonce;
        self.last_cumulative_units = tick.cumulative_micro_units;
        self.last_epoch = now_epoch;
        self.total_ticks_cleared = next_ticks;
        self.total_non_royalty_units = next_total;
        self.has_seen_tick = 1;
        if (tick.flags & TICK_FLAG_FINAL_FLUSH) != 0 { self.closed = 1; }
        Ok(CarriageClearingReceipt {
            envelope_session_id: tick.envelope_session_id, unit_kind: tick.unit_kind,
            is_non_royalty: u8::from(kind.is_non_royalty()), hop_count: hop_count as u8, flags: tick.flags,
            rln_epoch_slot: proof.rln_epoch_slot, delta_micro_units: delta,
            cumulative_micro_units: tick.cumulative_micro_units, sequence_nonce: tick.sequence_nonce,
            cleared_epoch: now_epoch, hop_amounts,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    fn fixture() -> (ScopedVelocityEnvelope, [u8; 32], u32, [RelayHop; 3]) {
        let seed = VaultMasterSeed::from_bytes([0x42u8; 32]);
        let mac_key = seed.derive_bytes::<32>(VaultBranch::CarriageAndMedia, 1, b"mac");
        let slash_key = seed.derive_rln_slash_key(VaultBranch::CarriageAndMedia, 1, b"rln");
        let env = ScopedVelocityEnvelope {
            envelope_id: [0x10u8; 32], entity_class_commitment: [0x20u8; 32],
            allowed_domain_mask: DOMAIN_MASK_CARRIAGE | DOMAIN_MASK_CPC_CPM_MEDIA,
            max_units_per_24h: LeU128::from_u64(5_000_000), expiry_epoch: 1_000_000,
            authority_tree_proof_root: [0x30u8; 32],
        };
        let hops = [
            RelayHop { relay_node_id: [0x01u8; 32], share_bps: 5_000 },
            RelayHop { relay_node_id: [0x02u8; 32], share_bps: 3_000 },
            RelayHop { relay_node_id: [0x03u8; 32], share_bps: 2_000 },
        ];
        (env, mac_key, slash_key, hops)
    }

    #[test]
    fn rejects_invalid_rln_future_epoch_dup_relay_and_bot_wash() {
        let (env, mac_key, slash_key, hops) = fixture();
        let mut st = CarriageChannelState::new(env.envelope_id, mac_key, 5_000_000, DEFAULT_MIN_ATTENTION_DWELL_SECS, DEFAULT_ATTENTION_COOLDOWN_SECS);
        let art_a = [0xAAu8; 32];
        let (t1, p1) = sign_carriage_tick(&mac_key, env.envelope_id, 100, 1, CarriageUnitKind::VerifiedHumanAttentionCpm, 0, slash_key, 7, 12, art_a, 1_000, 1_100).unwrap();
        let mut bad_y = p1; bad_y.rln_y_m31 = M31_PRIME;
        assert_eq!(st.clear_tick(&env, &t1, &bad_y, &hops[..1], 1_010), Err(CarriageError::InvalidRlnFieldElement));
        let mut bad_x = p1; bad_x.rln_x_m31 ^= 1;
        assert_eq!(st.clear_tick(&env, &t1, &bad_x, &hops[..1], 1_010), Err(CarriageError::RlnNullifierMismatch));
        assert_eq!(st.clear_tick(&env, &t1, &p1, &hops[..1], 999), Err(CarriageError::FutureIssuedEpoch));
        let dup_hops = [RelayHop { relay_node_id: [0x01u8; 32], share_bps: 5_000 }, RelayHop { relay_node_id: [0x01u8; 32], share_bps: 5_000 }];
        let (tm, pm) = sign_carriage_tick(&mac_key, env.envelope_id, 100, 1, CarriageUnitKind::PerMiBCarriage, TICK_FLAG_MULTI_HOP_SPLIT, slash_key, 7, 0, art_a, 1_000, 1_100).unwrap();
        assert_eq!(st.clear_tick(&env, &tm, &pm, &dup_hops, 1_010), Err(CarriageError::DuplicateRelayNodeId));
        let single_hop = [RelayHop { relay_node_id: [0x01u8; 32], share_bps: 10_000 }];
        let (short_t, short_p) = sign_carriage_tick(&mac_key, env.envelope_id, 100, 1, CarriageUnitKind::VerifiedHumanAttentionCpm, 0, slash_key, 7, 2, art_a, 1_000, 1_100).unwrap();
        assert_eq!(st.clear_tick(&env, &short_t, &short_p, &single_hop, 1_010), Err(CarriageError::InsufficientAttentionDwell));
        let r1 = st.clear_tick(&env, &t1, &p1, &single_hop, 1_010).unwrap();
        assert_eq!(r1.is_non_royalty, 1);
        assert!(CarriageUnitKind::VerifiedHumanAttentionCpm.is_non_royalty());
        let (t2, p2) = sign_carriage_tick(&mac_key, env.envelope_id, 200, 2, CarriageUnitKind::VerifiedHumanAttentionCpm, 0, slash_key, 8, 12, art_a, 1_020, 1_120).unwrap();
        assert_eq!(st.clear_tick(&env, &t2, &p2, &single_hop, 1_020), Err(CarriageError::DuplicateAttentionBotWash));
        let s1 = RlnShare { epoch_slot: p1.rln_epoch_slot, x: p1.rln_x_m31, y: p1.rln_y_m31 };
        let (_, p_eq) = sign_carriage_tick(&mac_key, env.envelope_id, 300, 3, CarriageUnitKind::PerMiBCarriage, 0, slash_key, 7, 0, [0xBBu8; 32], 1_030, 1_130).unwrap();
        let s2 = RlnShare { epoch_slot: p_eq.rln_epoch_slot, x: p_eq.rln_x_m31, y: p_eq.rln_y_m31 };
        assert_eq!(detect_rln_double_spend(&s1, &s2), Some(slash_key));
    }

    #[test]
    fn ten_thousand_tick_conservation_stress_test() {
        let (env, mac_key, slash_key, hops) = fixture();
        let mut st = CarriageChannelState::new(env.envelope_id, mac_key, 5_000_000, DEFAULT_MIN_ATTENTION_DWELL_SECS, DEFAULT_ATTENTION_COOLDOWN_SECS);
        let (mut relay_totals, mut cum, mut epoch) = ([0u64; 3], 0u64, 10_000u64);
        for seq in 1u64..=10_000 {
            let delta = 17 + (seq % 13);
            cum += delta;
            let is_cpm = (seq % 2) == 0;
            let kind = if is_cpm { CarriageUnitKind::VerifiedHumanAttentionCpm } else { CarriageUnitKind::PerMiBCarriage };
            let flags = if seq == 10_000 { TICK_FLAG_MULTI_HOP_SPLIT | TICK_FLAG_FINAL_FLUSH } else { TICK_FLAG_MULTI_HOP_SPLIT };
            let mut art = [0u8; 32]; art[..8].copy_from_slice(&seq.to_le_bytes());
            epoch += if is_cpm { 2 } else { 0 };
            let (t, p) = sign_carriage_tick(&mac_key, env.envelope_id, cum, seq, kind, flags, slash_key, (seq / 50) as u32, if is_cpm { 10 } else { 0 }, art, epoch, epoch + 100).unwrap();
            let r = st.clear_tick(&env, &t, &p, &hops, epoch + 1).unwrap();
            assert_eq!(r.is_non_royalty, 1);
            assert_eq!(r.hop_amounts[..r.hop_count as usize].iter().sum::<u64>(), delta);
            for i in 0..3 { relay_totals[i] += r.hop_amounts[i]; }
        }
        assert_eq!(st.total_ticks_cleared(), 10_000);
        assert_eq!(st.total_non_royalty_units(), cum);
        assert_eq!(relay_totals[0] + relay_totals[1] + relay_totals[2], cum);
        assert!(st.is_closed());
    }
}
