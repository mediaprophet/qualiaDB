// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` clean-room metastable Snowball/Avalanche DAG consensus, capped PoUW quorum
//! ticket accounting, fixed-slab conflict arena, radix prefix sync, and pinned WAN reconciliation.

#![no_std]
#![forbid(unsafe_code)]

pub mod attestation;
pub mod dag_arena;
pub mod radix_sync;

use core::mem::{align_of, offset_of, size_of};
pub use attestation::{
    quorum_ticket_signing_digest, reconcile_island_with_wan, reserve_fiduciary_pk_digest,
    sign_reserve_reconcile_attestation, verify_attested_quorum_ticket, AttestedQuorumTicket,
    ReserveReconcileAttestation, RECONCILE_MLDSA_CTX, TICKET_MLDSA_CTX,
};
pub use dag_arena::{ArenaError, DagArena, DagArenaStats};
pub use qualia_vault::{
    ct_eq_32, LeU128, PartitionEpochLease, ScopedVelocityEnvelope, LEASE_FLAG_ISLAND_ACTIVE,
    LEASE_FLAG_RECONCILED_WAN, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};
pub use radix_sync::{
    simulate_partition_split_merge, sync_missing_tickets, PartitionMergeReport, RadixPrefixDigest,
    RadixTicketSet, SyncStats,
};

pub const SNOW_K: usize = 20;
pub const SNOW_ALPHA: usize = 14;
pub const SNOW_BETA_1: u16 = 15;
pub const SNOW_BETA_2: u16 = 30;
pub const MAX_ENTITY_TICKET_CAP: usize = 1;

pub const PAYLOAD_CHANNEL_VOUCHER: u8 = 0x01;
pub const PAYLOAD_ESGCERT: u8 = 0x02;
pub const PAYLOAD_TAX_SETTLEMENT: u8 = 0x03;
pub const PAYLOAD_GUILD_CHARTER: u8 = 0x04;
pub const PAYLOAD_BIO_DISCOVERY: u8 = 0x05;

pub const CONFLICT_FLAG_FINALIZED: u16 = 0x0001;
pub const CONFLICT_FLAG_CONTESTED: u16 = 0x0002;
pub const SIM_NODE_COUNT: usize = 100;

/// Ticket flag asserting a verified PoUW proof digest bound to `ticket_id`.
pub const TICKET_FLAG_POUW_ATTESTED: u32 = 1 << 0;
/// Ticket flag asserting a verified bioregional membership proof for `coarse_bioregion_cb_usri`.
pub const TICKET_FLAG_BIOREGION_VERIFIED: u32 = 1 << 1;
/// Bitmask of all defined `QuorumTicket.ticket_flags` bits.
pub const TICKET_ALLOWED_FLAGS_MASK: u32 =
    TICKET_FLAG_POUW_ATTESTED | TICKET_FLAG_BIOREGION_VERIFIED;

/// Fail-closed consensus, lease spend, and WAN reconciliation errors.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SnowError {
    LeaseExpired,
    EnvelopeExpired,
    LeaseAlreadyReconciled,
    LeaseBudgetExceeded,
    BioregionMismatch,
    LeaseNotActive,
    EnvelopeMismatch,
    ZeroSpendUnits,
    UntrustedAttestationSigner,
    InvalidAttestation,
    InvalidTicket,
}

/// 104-byte zero-copy DAG conflict domain state machine (`wasm32`/`x86_64`/`aarch64` uniform).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DagConflictSet {
    pub conflict_domain_id: [u8; 32],
    pub preferred_vertex: [u8; 32],
    pub last_polled_vertex: [u8; 32],
    pub consecutive_counter: u16,
    pub state_flags: u16,
    pub _reserved_align: [u8; 4],
}

impl DagConflictSet {
    #[inline]
    pub const fn new(conflict_domain_id: [u8; 32], initial_preferred: [u8; 32]) -> Self {
        Self {
            conflict_domain_id,
            preferred_vertex: initial_preferred,
            last_polled_vertex: [0u8; 32],
            consecutive_counter: 0,
            state_flags: 0,
            _reserved_align: [0u8; 4],
        }
    }
    #[inline] pub const fn is_finalized(&self) -> bool { (self.state_flags & CONFLICT_FLAG_FINALIZED) != 0 }
    #[inline] pub const fn is_contested(&self) -> bool { (self.state_flags & CONFLICT_FLAG_CONTESTED) != 0 }
    #[inline] pub const fn finality_threshold(&self) -> u16 { if self.is_contested() { SNOW_BETA_2 } else { SNOW_BETA_1 } }
    #[inline] pub fn mark_contested(&mut self) { self.state_flags |= CONFLICT_FLAG_CONTESTED; }

    /// Applies the outcome of one `k`-peer poll round using Snowball confidence rules.
    pub fn apply_poll_winner(&mut self, winner: Option<[u8; 32]>, switch_preference: bool) {
        if self.is_finalized() {
            return;
        }
        match winner {
            Some(w) => {
                if !ct_eq_32(&w, &self.preferred_vertex) {
                    self.state_flags |= CONFLICT_FLAG_CONTESTED;
                    if switch_preference {
                        self.preferred_vertex = w;
                    } else {
                        self.last_polled_vertex = w;
                        self.consecutive_counter = 0;
                        return;
                    }
                }
                if self.consecutive_counter > 0 && ct_eq_32(&w, &self.last_polled_vertex) {
                    self.consecutive_counter = self.consecutive_counter.saturating_add(1);
                } else {
                    self.last_polled_vertex = w;
                    self.consecutive_counter = 1;
                }
                if self.consecutive_counter >= self.finality_threshold() {
                    self.state_flags |= CONFLICT_FLAG_FINALIZED;
                }
            }
            None => self.consecutive_counter = 0,
        }
    }
}

/// 208-byte zero-copy Avalanche DAG vertex header (`wasm32`/`x86_64`/`aarch64` uniform).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AvalancheVertexHeader {
    pub vertex_id: [u8; 32],
    pub parent_vertices: [[u8; 32]; 4],
    pub parent_count: u8,
    pub payload_kind: u8,
    pub reserved_align: [u8; 6],
    pub pouw_epoch_ref: u64,
    pub shacl_policy_root: [u8; 32],
}

#[inline]
pub const fn is_valid_payload_kind(kind: u8) -> bool {
    matches!(
        kind,
        PAYLOAD_CHANNEL_VOUCHER
            | PAYLOAD_ESGCERT
            | PAYLOAD_TAX_SETTLEMENT
            | PAYLOAD_GUILD_CHARTER
            | PAYLOAD_BIO_DISCOVERY
    )
}

/// Computes the domain-separated deterministic BLAKE3 vertex digest over header body fields.
pub fn compute_vertex_id(header: &AvalancheVertexHeader) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"qualia-snow/avalanche-vertex-id/v1\0");
    for parent in &header.parent_vertices {
        hasher.update(parent);
    }
    hasher.update(&[header.parent_count, header.payload_kind]);
    hasher.update(&header.reserved_align);
    hasher.update(&header.pouw_epoch_ref.to_le_bytes());
    hasher.update(&header.shacl_policy_root);
    *hasher.finalize().as_bytes()
}

impl AvalancheVertexHeader {
    pub fn new(
        parent_vertices: [[u8; 32]; 4],
        parent_count: u8,
        payload_kind: u8,
        pouw_epoch_ref: u64,
        shacl_policy_root: [u8; 32],
    ) -> Self {
        let mut header = Self {
            vertex_id: [0u8; 32],
            parent_vertices,
            parent_count,
            payload_kind,
            reserved_align: [0u8; 6],
            pouw_epoch_ref,
            shacl_policy_root,
        };
        header.vertex_id = compute_vertex_id(&header);
        header
    }

    /// Verifies `parent_count <= 4`, zeroed unused parent slots, valid payload kind, zero padding, and `vertex_id`.
    pub fn verify_structure(&self) -> bool {
        if self.parent_count > 4
            || !is_valid_payload_kind(self.payload_kind)
            || self.reserved_align != [0u8; 6]
        {
            return false;
        }
        let mut i = self.parent_count as usize;
        while i < 4 {
            if !ct_eq_32(&self.parent_vertices[i], &[0u8; 32]) {
                return false;
            }
            i += 1;
        }
        ct_eq_32(&self.vertex_id, &compute_vertex_id(self))
    }
}

/// 88-byte Option-B PoUW quorum admission ticket bound to a grounded entity commitment.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct QuorumTicket {
    pub ticket_id: [u8; 32],
    pub entity_class_commitment: [u8; 32],
    pub pouw_epoch: u64,
    pub expiry_epoch: u64,
    pub coarse_bioregion_cb_usri: u32,
    pub ticket_flags: u32,
}

/// Validates ticket epoch window, flags, and non-zero digest/commitment bindings.
#[inline]
pub fn is_valid_quorum_ticket(ticket: &QuorumTicket, now_epoch: u64) -> bool {
    ticket.pouw_epoch <= ticket.expiry_epoch
        && ticket.pouw_epoch <= now_epoch
        && now_epoch <= ticket.expiry_epoch
        && (ticket.ticket_flags & !TICKET_ALLOWED_FLAGS_MASK) == 0
        && (ticket.ticket_flags & TICKET_FLAG_POUW_ATTESTED) != 0
        && !ct_eq_32(&ticket.ticket_id, &[0u8; 32])
        && !ct_eq_32(&ticket.entity_class_commitment, &[0u8; 32])
}

fn sift_down_tickets(slice: &mut [QuorumTicket], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = left;
        let right = left + 1;
        if right < end && slice[right].entity_class_commitment > slice[largest].entity_class_commitment {
            largest = right;
        }
        if slice[largest].entity_class_commitment > slice[root].entity_class_commitment {
            slice.swap(root, largest);
            root = largest;
        } else {
            break;
        }
    }
}

/// Validates tickets and counts capped quorum weight in `O(N log N)` time and `O(1)` stack space
/// via in-place heapsort deduplication over `entity_class_commitment` (no heap, no 64-entity cap).
pub fn count_capped_quorum_weight(tickets: &mut [QuorumTicket], now_epoch: u64) -> usize {
    let n = tickets.len();
    if n == 0 {
        return 0;
    }
    let mut start = n / 2;
    while start > 0 {
        start -= 1;
        sift_down_tickets(tickets, start, n);
    }
    let mut end = n;
    while end > 1 {
        end -= 1;
        tickets.swap(0, end);
        sift_down_tickets(tickets, 0, end);
    }
    let (mut weight, mut entity_count) = (0usize, 0usize);
    let mut prev: Option<[u8; 32]> = None;
    for t in tickets.iter() {
        if !is_valid_quorum_ticket(t, now_epoch) {
            continue;
        }
        if matches!(prev, Some(ref p) if ct_eq_32(p, &t.entity_class_commitment)) {
            if entity_count < MAX_ENTITY_TICKET_CAP {
                entity_count += 1;
                weight += 1;
            }
        } else {
            prev = Some(t.entity_class_commitment);
            entity_count = 1;
            weight += 1;
        }
    }
    weight
}

/// 112-byte companion island sub-quota ledger pairing a [`PartitionEpochLease`] with unit counters.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct IslandLeaseAccount {
    pub lease: PartitionEpochLease,
    pub allocated_quota_units: LeU128,
    pub spent_units: LeU128,
}

/// Validates and records an offline island spend against a quota-bounded [`IslandLeaseAccount`].
pub fn apply_island_quota_spend(
    account: &mut IslandLeaseAccount,
    spend_units: LeU128,
    island_cb_usri: u32,
    now_epoch: u64,
) -> Result<(), SnowError> {
    if account.lease.is_reconciled_wan() { return Err(SnowError::LeaseAlreadyReconciled); }
    if !account.lease.is_island_active() { return Err(SnowError::LeaseNotActive); }
    if !account.lease.is_active_at(now_epoch) { return Err(SnowError::LeaseExpired); }
    if account.lease.coarse_bioregion_cb_usri != island_cb_usri { return Err(SnowError::BioregionMismatch); }
    if spend_units == LeU128::ZERO { return Err(SnowError::ZeroSpendUnits); }
    let next_spent = account.spent_units.checked_add(spend_units).ok_or(SnowError::LeaseBudgetExceeded)?;
    if next_spent.gt(account.allocated_quota_units) { return Err(SnowError::LeaseBudgetExceeded); }
    account.spent_units = next_spent;
    Ok(())
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ConvergenceReport {
    pub rounds_executed: u16,
    pub finalized_nodes: usize,
    pub winning_vertex: [u8; 32],
    pub all_agreed: bool,
}

#[inline]
pub(crate) fn next_prng(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline]
pub(crate) fn next_bounded(state: &mut u64, bound: usize) -> usize {
    let b = bound as u64;
    let threshold = b.wrapping_neg() % b;
    loop {
        let r = next_prng(state);
        if r >= threshold {
            return (r % b) as usize;
        }
    }
}

/// Runs a deterministic, zero-heap 100-node Snowball convergence simulation (`k=20`, `alpha=14`).
pub fn simulate_100_node_convergence(
    conflict_domain_id: [u8; 32], vertex_a: [u8; 32], vertex_b: [u8; 32],
    initial_a_count: usize, max_rounds: u16, seed: u64,
) -> ConvergenceReport {
    let a_init = initial_a_count.min(SIM_NODE_COUNT);
    let mut nodes = [DagConflictSet::new(conflict_domain_id, vertex_a); SIM_NODE_COUNT];
    let (mut confidence, mut pref_idx) = ([[0u16; 2]; SIM_NODE_COUNT], [0usize; SIM_NODE_COUNT]);
    for i in 0..SIM_NODE_COUNT {
        let init_idx = usize::from(i >= a_init);
        pref_idx[i] = init_idx;
        confidence[i][init_idx] = 1;
        nodes[i].preferred_vertex = if init_idx == 0 { vertex_a } else { vertex_b };
    }
    let (mut prng, mut rounds_executed, mut peer_pool) = (seed, 0u16, [0usize; SIM_NODE_COUNT - 1]);
    for round in 1..=max_rounds {
        rounds_executed = round;
        let snapshot = pref_idx;
        for i in 0..SIM_NODE_COUNT {
            if nodes[i].is_finalized() { continue; }
            let mut p_cursor = 0usize;
            for p in 0..SIM_NODE_COUNT { if p != i { peer_pool[p_cursor] = p; p_cursor += 1; } }
            let (mut votes_a, mut votes_b) = (0usize, 0usize);
            for s in 0..SNOW_K {
                let pick = s + next_bounded(&mut prng, (SIM_NODE_COUNT - 1) - s);
                peer_pool.swap(s, pick);
                if snapshot[peer_pool[s]] == 0 { votes_a += 1; } else { votes_b += 1; }
            }
            if votes_a > 0 && votes_b > 0 { nodes[i].mark_contested(); }
            let winner_idx = if votes_a >= SNOW_ALPHA { Some(0) } else if votes_b >= SNOW_ALPHA { Some(1) } else { None };
            let (winner_vertex, switch_pref) = match winner_idx {
                Some(w) => {
                    confidence[i][w] = confidence[i][w].saturating_add(1);
                    let sw = w != pref_idx[i] && confidence[i][w] > confidence[i][pref_idx[i]];
                    if sw { pref_idx[i] = w; }
                    (Some(if w == 0 { vertex_a } else { vertex_b }), sw)
                }
                None => (None, false),
            };
            nodes[i].apply_poll_winner(winner_vertex, switch_pref);
        }
        if nodes.iter().all(DagConflictSet::is_finalized) { break; }
    }
    let winning_vertex = nodes[0].preferred_vertex;
    ConvergenceReport {
        rounds_executed,
        finalized_nodes: nodes.iter().filter(|n| n.is_finalized()).count(),
        winning_vertex,
        all_agreed: nodes.iter().all(|n| ct_eq_32(&n.preferred_vertex, &winning_vertex)),
    }
}

const _: () = {
    assert!(size_of::<DagConflictSet>() == 104 && align_of::<DagConflictSet>() == 8);
    assert!(offset_of!(DagConflictSet, conflict_domain_id) == 0 && offset_of!(DagConflictSet, preferred_vertex) == 32);
    assert!(offset_of!(DagConflictSet, last_polled_vertex) == 64 && offset_of!(DagConflictSet, consecutive_counter) == 96);
    assert!(offset_of!(DagConflictSet, state_flags) == 98 && offset_of!(DagConflictSet, _reserved_align) == 100);
    assert!(size_of::<AvalancheVertexHeader>() == 208 && align_of::<AvalancheVertexHeader>() == 8);
    assert!(offset_of!(AvalancheVertexHeader, vertex_id) == 0 && offset_of!(AvalancheVertexHeader, parent_vertices) == 32);
    assert!(offset_of!(AvalancheVertexHeader, parent_count) == 160 && offset_of!(AvalancheVertexHeader, payload_kind) == 161);
    assert!(offset_of!(AvalancheVertexHeader, reserved_align) == 162 && offset_of!(AvalancheVertexHeader, pouw_epoch_ref) == 168);
    assert!(offset_of!(AvalancheVertexHeader, shacl_policy_root) == 176);
    assert!(size_of::<QuorumTicket>() == 88 && align_of::<QuorumTicket>() == 8);
    assert!(offset_of!(QuorumTicket, ticket_id) == 0 && offset_of!(QuorumTicket, entity_class_commitment) == 32);
    assert!(offset_of!(QuorumTicket, pouw_epoch) == 64 && offset_of!(QuorumTicket, expiry_epoch) == 72);
    assert!(offset_of!(QuorumTicket, coarse_bioregion_cb_usri) == 80 && offset_of!(QuorumTicket, ticket_flags) == 84);
    assert!(size_of::<IslandLeaseAccount>() == 112 && align_of::<IslandLeaseAccount>() == 8);
    assert!(offset_of!(IslandLeaseAccount, lease) == 0 && offset_of!(IslandLeaseAccount, allocated_quota_units) == 80);
    assert!(offset_of!(IslandLeaseAccount, spent_units) == 96);
};

#[cfg(test)]
mod tests;
