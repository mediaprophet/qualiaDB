// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` clean-room metastable Snowball/Avalanche DAG consensus, capped PoUW quorum
//! ticket accounting, and `PartitionEpochLease` bioregional reconciliation for QualiaDB.

#![no_std]
#![forbid(unsafe_code)]

use core::mem::{align_of, offset_of, size_of};
pub use qualia_vault::{
    ct_eq_32, LeU128, PartitionEpochLease, ScopedVelocityEnvelope, LEASE_FLAG_ISLAND_ACTIVE,
    LEASE_FLAG_RECONCILED_WAN,
};

/// Peers sampled per `pulse` poll (`k = 20`).
pub const SNOW_K: usize = 20;
/// Supermajority threshold per poll (`alpha = 14 / 20`).
pub const SNOW_ALPHA: usize = 14;
/// Virtuous (uncontested) consecutive-confidence finality threshold (`beta_1 = 15`).
pub const SNOW_BETA_1: u16 = 15;
/// Contested consecutive-confidence finality threshold (`beta_2 = 30`).
pub const SNOW_BETA_2: u16 = 30;
/// Maximum PoUW quorum voting tickets credited per attested entity commitment.
pub const MAX_ENTITY_TICKET_CAP: usize = 1;

/// Vertex payload kind: hybrid post-quantum/Schnorr state channel voucher.
pub const PAYLOAD_CHANNEL_VOUCHER: u8 = 0x01;
/// Vertex payload kind: ESG certificate or retirement assertion.
pub const PAYLOAD_ESGCERT: u8 = 0x02;
/// Vertex payload kind: statutory fiscal escrow / tax settlement delta.
pub const PAYLOAD_TAX_SETTLEMENT: u8 = 0x03;
/// Vertex payload kind: cooperative guild charter or PoUW governance update.
pub const PAYLOAD_GUILD_CHARTER: u8 = 0x04;
/// Vertex payload kind: bioregional discovery or local carriage batch.
pub const PAYLOAD_BIO_DISCOVERY: u8 = 0x05;

/// `DagConflictSet.state_flags` bit marking a finalized conflict domain.
pub const CONFLICT_FLAG_FINALIZED: u16 = 0x0001;
/// `DagConflictSet.state_flags` bit marking a contested conflict domain (`beta_2` threshold).
pub const CONFLICT_FLAG_CONTESTED: u16 = 0x0002;
/// Number of simulated nodes in [`simulate_100_node_convergence`].
pub const SIM_NODE_COUNT: usize = 100;

/// Fail-closed consensus, lease spend, and WAN reconciliation errors.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SnowError {
    LeaseExpired,
    LeaseAlreadyReconciled,
    LeaseBudgetExceeded,
    BioregionMismatch,
    LeaseNotActive,
    EnvelopeMismatch,
    ZeroSpendUnits,
}

/// 104-byte zero-copy DAG conflict domain state machine (`wasm32` / `x86_64` / `aarch64` uniform).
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
    /// Initializes an unfinalized conflict domain with an initial preferred vertex digest.
    #[inline]
    pub const fn new(conflict_domain_id: [u8; 32], initial_preferred: [u8; 32]) -> Self {
        Self {
            conflict_domain_id, preferred_vertex: initial_preferred,
            last_polled_vertex: [0u8; 32], consecutive_counter: 0, state_flags: 0, _reserved_align: [0u8; 4],
        }
    }
    #[inline] pub const fn is_finalized(&self) -> bool { (self.state_flags & CONFLICT_FLAG_FINALIZED) != 0 }
    #[inline] pub const fn is_contested(&self) -> bool { (self.state_flags & CONFLICT_FLAG_CONTESTED) != 0 }
    #[inline] pub const fn finality_threshold(&self) -> u16 { if self.is_contested() { SNOW_BETA_2 } else { SNOW_BETA_1 } }
    #[inline] pub fn mark_contested(&mut self) { self.state_flags |= CONFLICT_FLAG_CONTESTED; }

    /// Applies the outcome of one `k`-peer poll round using Snowball confidence rules.
    pub fn apply_poll_winner(&mut self, winner: Option<[u8; 32]>, switch_preference: bool) {
        if self.is_finalized() { return; }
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
            None => { self.consecutive_counter = 0; }
        }
    }
}

/// 208-byte zero-copy Avalanche DAG vertex header (`wasm32` / `x86_64` / `aarch64` uniform).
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

/// Returns `true` when `kind` matches one of the canonical `PAYLOAD_*` discriminants.
#[inline]
pub const fn is_valid_payload_kind(kind: u8) -> bool {
    matches!(kind, PAYLOAD_CHANNEL_VOUCHER | PAYLOAD_ESGCERT | PAYLOAD_TAX_SETTLEMENT | PAYLOAD_GUILD_CHARTER | PAYLOAD_BIO_DISCOVERY)
}

/// Computes the domain-separated deterministic BLAKE3 vertex digest over header body fields.
pub fn compute_vertex_id(header: &AvalancheVertexHeader) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"qualia-snow/avalanche-vertex-id/v1\0");
    for parent in &header.parent_vertices { hasher.update(parent); }
    hasher.update(&[header.parent_count, header.payload_kind]);
    hasher.update(&header.reserved_align);
    hasher.update(&header.pouw_epoch_ref.to_le_bytes());
    hasher.update(&header.shacl_policy_root);
    *hasher.finalize().as_bytes()
}

impl AvalancheVertexHeader {
    /// Constructs a canonical vertex header with zeroed alignment padding and computed `vertex_id`.
    pub fn new(
        parent_vertices: [[u8; 32]; 4], parent_count: u8, payload_kind: u8, pouw_epoch_ref: u64, shacl_policy_root: [u8; 32],
    ) -> Self {
        let mut header = Self {
            vertex_id: [0u8; 32], parent_vertices, parent_count, payload_kind,
            reserved_align: [0u8; 6], pouw_epoch_ref, shacl_policy_root,
        };
        header.vertex_id = compute_vertex_id(&header);
        header
    }

    /// Verifies `parent_count <= 4`, valid payload discriminant, zero padding, and `vertex_id`.
    pub fn verify_structure(&self) -> bool {
        self.parent_count <= 4 && is_valid_payload_kind(self.payload_kind)
            && self.reserved_align == [0u8; 6] && ct_eq_32(&self.vertex_id, &compute_vertex_id(self))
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

/// Counts capped quorum voting weight across an arbitrary-length slice of [`QuorumTicket`]s.
///
/// Checks `tickets[..i]` directly without any fixed-size seen buffer so entities beyond index 64
/// cannot bypass `MAX_ENTITY_TICKET_CAP`.
pub fn count_capped_quorum_weight(tickets: &[QuorumTicket]) -> usize {
    let mut weight = 0usize;
    let mut i = 0usize;
    while i < tickets.len() {
        let candidate = &tickets[i].entity_class_commitment;
        let mut prior_matches = 0usize;
        let mut j = 0usize;
        while j < i {
            if ct_eq_32(&tickets[j].entity_class_commitment, candidate) {
                prior_matches += 1;
                if prior_matches >= MAX_ENTITY_TICKET_CAP { break; }
            }
            j += 1;
        }
        if prior_matches < MAX_ENTITY_TICKET_CAP { weight += 1; }
        i += 1;
    }
    weight
}

/// Companion island sub-quota ledger pairing a [`PartitionEpochLease`] with unit counters.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct IslandLeaseAccount {
    pub lease: PartitionEpochLease,
    pub allocated_quota_units: LeU128,
    pub spent_units: LeU128,
}

/// Validates an offline island spend against lease status, expiry, bioregional `CB-USRI`, and non-zero `spend_units`.
/// `PartitionEpochLease` carries no sub-quota counter; callers enforcing quota budgets must use [`apply_island_quota_spend`].
pub fn apply_island_spend(lease: &mut PartitionEpochLease, spend_units: LeU128, island_cb_usri: u32, now_epoch: u64) -> Result<(), SnowError> {
    if lease.is_reconciled_wan() { return Err(SnowError::LeaseAlreadyReconciled); }
    if !lease.is_island_active() { return Err(SnowError::LeaseNotActive); }
    if !lease.is_active_at(now_epoch) { return Err(SnowError::LeaseExpired); }
    if lease.coarse_bioregion_cb_usri != island_cb_usri { return Err(SnowError::BioregionMismatch); }
    if spend_units == LeU128::ZERO { return Err(SnowError::ZeroSpendUnits); }
    Ok(())
}

/// Validates and records an offline island spend against a bounded [`IslandLeaseAccount`].
pub fn apply_island_quota_spend(account: &mut IslandLeaseAccount, spend_units: LeU128, island_cb_usri: u32, now_epoch: u64) -> Result<(), SnowError> {
    apply_island_spend(&mut account.lease, spend_units, island_cb_usri, now_epoch)?;
    let next_spent = account.spent_units.checked_add(spend_units).ok_or(SnowError::LeaseBudgetExceeded)?;
    if next_spent.gt(account.allocated_quota_units) { return Err(SnowError::LeaseBudgetExceeded); }
    account.spent_units = next_spent;
    Ok(())
}

/// Reconciles an offline island [`PartitionEpochLease`] back onto WAN consensus.
pub fn reconcile_island_with_wan(
    lease: &mut PartitionEpochLease, envelope: &ScopedVelocityEnvelope,
    island_spent_units: LeU128, wan_committed_units: LeU128, expected_cb_usri: u32,
) -> Result<LeU128, SnowError> {
    if lease.is_reconciled_wan() { return Err(SnowError::LeaseAlreadyReconciled); }
    if !lease.is_island_active() { return Err(SnowError::LeaseNotActive); }
    if !ct_eq_32(&lease.envelope_id, &envelope.envelope_id) { return Err(SnowError::EnvelopeMismatch); }
    if lease.coarse_bioregion_cb_usri != expected_cb_usri { return Err(SnowError::BioregionMismatch); }
    let combined = wan_committed_units.checked_add(island_spent_units).ok_or(SnowError::LeaseBudgetExceeded)?;
    if combined.gt(envelope.max_units_per_24h) { return Err(SnowError::LeaseBudgetExceeded); }
    lease.lease_flags = (lease.lease_flags & !LEASE_FLAG_ISLAND_ACTIVE) | LEASE_FLAG_RECONCILED_WAN;
    Ok(combined)
}

/// Summary of a deterministic 100-node Snowball convergence simulation.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ConvergenceReport {
    pub rounds_executed: u16,
    pub finalized_nodes: usize,
    pub winning_vertex: [u8; 32],
    pub all_agreed: bool,
}

#[inline]
fn next_prng(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Runs a deterministic, zero-heap 100-node Snowball convergence simulation (`k=20`, `alpha=14`).
pub fn simulate_100_node_convergence(
    conflict_domain_id: [u8; 32],
    vertex_a: [u8; 32],
    vertex_b: [u8; 32],
    initial_a_count: usize,
    max_rounds: u16,
    seed: u64,
) -> ConvergenceReport {
    let a_init = initial_a_count.min(SIM_NODE_COUNT);
    let mut nodes = [DagConflictSet::new(conflict_domain_id, vertex_a); SIM_NODE_COUNT];
    let mut confidence = [[0u16; 2]; SIM_NODE_COUNT];
    let mut pref_idx = [0usize; SIM_NODE_COUNT];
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
            for p in 0..SIM_NODE_COUNT {
                if p != i { peer_pool[p_cursor] = p; p_cursor += 1; }
            }
            let (mut votes_a, mut votes_b) = (0usize, 0usize);
            for s in 0..SNOW_K {
                let pick = s + ((next_prng(&mut prng) as usize) % ((SIM_NODE_COUNT - 1) - s));
                peer_pool.swap(s, pick);
                if snapshot[peer_pool[s]] == 0 { votes_a += 1; } else { votes_b += 1; }
            }
            if votes_a > 0 && votes_b > 0 { nodes[i].mark_contested(); }
            let winner_idx = if votes_a >= SNOW_ALPHA { Some(0) } else if votes_b >= SNOW_ALPHA { Some(1) } else { None };
            let (winner_vertex, switch_pref) = match winner_idx {
                Some(w) => {
                    confidence[i][w] = confidence[i][w].saturating_add(1);
                    let should_switch = w != pref_idx[i] && confidence[i][w] > confidence[i][pref_idx[i]];
                    if should_switch { pref_idx[i] = w; }
                    (Some(if w == 0 { vertex_a } else { vertex_b }), should_switch)
                }
                None => (None, false),
            };
            nodes[i].apply_poll_winner(winner_vertex, switch_pref);
        }
        if nodes.iter().all(DagConflictSet::is_finalized) { break; }
    }

    let winning_vertex = nodes[0].preferred_vertex;
    let finalized_nodes = nodes.iter().filter(|n| n.is_finalized()).count();
    let all_agreed = nodes.iter().all(|n| ct_eq_32(&n.preferred_vertex, &winning_vertex));
    ConvergenceReport { rounds_executed, finalized_nodes, winning_vertex, all_agreed }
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
    assert!(size_of::<IslandLeaseAccount>() == 112 && align_of::<IslandLeaseAccount>() == 8);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_id_computation_and_header_validation() {
        let parents = [[0x11u8; 32], [0x22u8; 32], [0u8; 32], [0u8; 32]];
        let hdr = AvalancheVertexHeader::new(parents, 2, PAYLOAD_CHANNEL_VOUCHER, 42, [0x99u8; 32]);
        assert_eq!(hdr.vertex_id, compute_vertex_id(&hdr));
        assert!(hdr.verify_structure());

        let mut bad_pad = hdr;
        bad_pad.reserved_align[0] = 1;
        assert!(!bad_pad.verify_structure());

        let mut bad_kind = hdr;
        bad_kind.payload_kind = 0x7F;
        bad_kind.vertex_id = compute_vertex_id(&bad_kind);
        assert!(!bad_kind.verify_structure());
    }

    #[test]
    fn unbounded_quorum_weight_blocks_entity_68_duplicate_above_64() {
        let mut tickets = [QuorumTicket {
            ticket_id: [0u8; 32],
            entity_class_commitment: [0u8; 32],
            pouw_epoch: 10,
            expiry_epoch: 20,
            coarse_bioregion_cb_usri: 3001,
            ticket_flags: 0,
        }; 71];
        for (i, t) in tickets.iter_mut().take(70).enumerate() {
            t.ticket_id[0] = i as u8;
            t.entity_class_commitment[0] = (i + 1) as u8;
            t.entity_class_commitment[1] = 0xA5;
        }
        tickets[70].ticket_id = [0xEEu8; 32];
        tickets[70].entity_class_commitment = tickets[67].entity_class_commitment;
        assert_eq!(count_capped_quorum_weight(&tickets), 70);
    }

    #[test]
    fn island_lease_spend_expiry_bioregion_budget_and_wan_reconcile() {
        let envelope = ScopedVelocityEnvelope {
            envelope_id: [0x44u8; 32],
            entity_class_commitment: [0x55u8; 32],
            allowed_domain_mask: 0x0F,
            max_units_per_24h: LeU128::from_u64(1_000),
            expiry_epoch: 500,
            authority_tree_proof_root: [0x66u8; 32],
        };
        let mut account = IslandLeaseAccount {
            lease: PartitionEpochLease {
                lease_id: [0x77u8; 32],
                envelope_id: envelope.envelope_id,
                lease_expiry_epoch: 200,
                lease_flags: LEASE_FLAG_ISLAND_ACTIVE,
                coarse_bioregion_cb_usri: 88,
            },
            allocated_quota_units: LeU128::from_u64(400),
            spent_units: LeU128::ZERO,
        };

        assert_eq!(apply_island_spend(&mut account.lease, LeU128::from_u64(50), 88, 201), Err(SnowError::LeaseExpired));
        assert_eq!(apply_island_spend(&mut account.lease, LeU128::from_u64(50), 99, 200), Err(SnowError::BioregionMismatch));
        assert_eq!(apply_island_spend(&mut account.lease, LeU128::ZERO, 88, 190), Err(SnowError::ZeroSpendUnits));
        apply_island_quota_spend(&mut account, LeU128::from_u64(250), 88, 190).unwrap();
        assert_eq!(apply_island_quota_spend(&mut account, LeU128::from_u64(200), 88, 191), Err(SnowError::LeaseBudgetExceeded));

        let total = reconcile_island_with_wan(&mut account.lease, &envelope, account.spent_units, LeU128::from_u64(700), 88).unwrap();
        assert_eq!(total, LeU128::from_u64(950));
        assert!(account.lease.is_reconciled_wan() && !account.lease.is_island_active());
        assert_eq!(apply_island_spend(&mut account.lease, LeU128::from_u64(1), 88, 195), Err(SnowError::LeaseAlreadyReconciled));
    }

    #[test]
    fn non_preferred_poll_winners_never_finalize_preferred_vertex() {
        let (v_pref, v_other) = ([0xAAu8; 32], [0xBBu8; 32]);
        let mut dag = DagConflictSet::new([0x01u8; 32], v_pref);
        for _ in 0..SNOW_BETA_2 { dag.apply_poll_winner(Some(v_other), false); }
        assert!(!dag.is_finalized());
        assert!(dag.is_contested());
        assert_eq!((dag.preferred_vertex, dag.consecutive_counter), (v_pref, 0));
    }

    #[test]
    fn simulation_100_node_uncontested_and_contested_convergence() {
        let (domain, v_a, v_b) = ([0x01u8; 32], [0xAAu8; 32], [0xBBu8; 32]);
        let virtuous = simulate_100_node_convergence(domain, v_a, v_b, 100, 64, 0x1234_5678);
        assert_eq!((virtuous.rounds_executed, virtuous.finalized_nodes, virtuous.winning_vertex, virtuous.all_agreed), (SNOW_BETA_1, 100, v_a, true));

        let contested = simulate_100_node_convergence(domain, v_a, v_b, 65, 200, 0x9E37_79B9);
        assert_eq!((contested.finalized_nodes, contested.winning_vertex, contested.all_agreed), (100, v_a, true));
        assert!(contested.rounds_executed >= SNOW_BETA_2);
    }
}
