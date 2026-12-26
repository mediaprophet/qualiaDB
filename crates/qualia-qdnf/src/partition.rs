// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-heap split-island lease allocation and WAN reconciliation with pinned spender keys,
//! monotonic per-lease nonces, and Schnorr-authenticated RLN slashing.

use crate::quic_pulse::PulseError;
use qualia_vault::{
    ct_eq_32, recover_slash_key, sign_schnorr_raw, verify_schnorr_xonly_raw, LeU128,
    PartitionEpochLease, RlnShare, SchnorrSigningKey, ScopedVelocityEnvelope,
    LEASE_FLAG_ISLAND_ACTIVE, LEASE_FLAG_RECONCILED_WAN, M31_PRIME,
};

/// Domain-separated pinned digest of an island spender's BIP-340 x-only verifying key.
pub fn spender_vk_digest(vk_bytes: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-qdnf/island-spender-vk/v1\0");
    h.update(vk_bytes);
    *h.finalize().as_bytes()
}

/// Disconnected island lease pairing `PartitionEpochLease`, non-overlapping quota, and pinned spender digest.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct IslandLeaseAllocation {
    pub lease: PartitionEpochLease,
    pub allocated_quota_units: LeU128,
    pub spent_units: LeU128,
    pub expected_spender_vk_digest: [u8; 32],
}

/// Single BIP-340 Schnorr-authenticated spend record tracked during split-island operation and WAN merge.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct IslandSpendRecord {
    pub envelope_id: [u8; 32],
    pub lease_id: [u8; 32],
    pub share: RlnShare,
    pub amount_units: LeU128,
    pub nonce: u64,
    pub spender_schnorr_vk: [u8; 32],
    pub sig_64: [u8; 64],
}

impl IslandSpendRecord {
    /// Computes the domain-separated `BLAKE3` digest signed by `spender_schnorr_vk`.
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-qdnf/island-spend/v1\0");
        h.update(&self.envelope_id);
        h.update(&self.lease_id);
        h.update(&self.share.epoch_slot.to_le_bytes());
        h.update(&self.share.x.to_le_bytes());
        h.update(&self.share.y.to_le_bytes());
        h.update(&self.amount_units.0);
        h.update(&self.nonce.to_le_bytes());
        h.update(&self.spender_schnorr_vk);
        *h.finalize().as_bytes()
    }

    /// Constructs and signs an `IslandSpendRecord` with the spender's BIP-340 `secp256k1` key.
    pub fn sign(
        envelope_id: [u8; 32],
        lease_id: [u8; 32],
        share: RlnShare,
        amount_units: LeU128,
        nonce: u64,
        sk: &SchnorrSigningKey,
    ) -> Result<Self, PulseError> {
        if amount_units.to_u128() == 0 {
            return Err(PulseError::ZeroSpendAmount);
        }
        if share.x == 0 || share.x >= M31_PRIME || share.y >= M31_PRIME {
            return Err(PulseError::InvalidRlnShare);
        }
        let mut spender_schnorr_vk = [0u8; 32];
        spender_schnorr_vk.copy_from_slice(sk.verifying_key().to_bytes().as_slice());
        let mut rec = Self {
            envelope_id,
            lease_id,
            share,
            amount_units,
            nonce,
            spender_schnorr_vk,
            sig_64: [0u8; 64],
        };
        let digest = rec.signing_digest();
        let mut aux_h = blake3::Hasher::new();
        aux_h.update(b"qualia-qdnf/island-spend-aux/v1\0");
        aux_h.update(&digest);
        let aux_rand = *aux_h.finalize().as_bytes();
        rec.sig_64 =
            sign_schnorr_raw(sk, &digest, &aux_rand).ok_or(PulseError::InvalidSpendSignature)?;
        Ok(rec)
    }

    /// Verifies the embedded BIP-340 `secp256k1` Schnorr signature over `signing_digest()`.
    pub fn verify_signature(&self) -> bool {
        let digest = self.signing_digest();
        verify_schnorr_xonly_raw(&self.spender_schnorr_vk, &digest, &self.sig_64)
    }
}

/// Summary returned after reconciling an island partition ledger back onto WAN consensus.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PartitionMergeReport {
    pub merged_count: usize,
    pub total_spent_units: LeU128,
}

/// Splits a parent `ScopedVelocityEnvelope` into two strictly disjoint, spender-pinned,
/// non-zero-quota island leases.
#[allow(clippy::too_many_arguments)]
pub fn split_envelope_into_islands_pinned(
    parent: &ScopedVelocityEnvelope,
    lease_a_id: [u8; 32],
    bioregion_a: u32,
    quota_a: LeU128,
    spender_a_vk_digest: [u8; 32],
    lease_b_id: [u8; 32],
    bioregion_b: u32,
    quota_b: LeU128,
    spender_b_vk_digest: [u8; 32],
    lease_expiry: u64,
) -> Result<(IslandLeaseAllocation, IslandLeaseAllocation), PulseError> {
    if ct_eq_32(&lease_a_id, &lease_b_id) || bioregion_a == bioregion_b || lease_expiry > parent.expiry_epoch {
        return Err(PulseError::OverlappingLeaseAllocation);
    }
    if quota_a == LeU128::ZERO || quota_b == LeU128::ZERO {
        return Err(PulseError::ZeroSpendAmount);
    }
    if ct_eq_32(&spender_a_vk_digest, &[0u8; 32]) || ct_eq_32(&spender_b_vk_digest, &[0u8; 32]) {
        return Err(PulseError::InvalidConfig);
    }
    let total = quota_a.checked_add(quota_b).ok_or(PulseError::LeaseQuotaExceeded)?;
    if total.gt(parent.max_units_per_24h) {
        return Err(PulseError::LeaseQuotaExceeded);
    }
    let a = IslandLeaseAllocation {
        lease: PartitionEpochLease {
            lease_id: lease_a_id,
            envelope_id: parent.envelope_id,
            lease_expiry_epoch: lease_expiry,
            lease_flags: LEASE_FLAG_ISLAND_ACTIVE,
            coarse_bioregion_cb_usri: bioregion_a,
        },
        allocated_quota_units: quota_a,
        spent_units: LeU128::ZERO,
        expected_spender_vk_digest: spender_a_vk_digest,
    };
    let b = IslandLeaseAllocation {
        lease: PartitionEpochLease {
            lease_id: lease_b_id,
            envelope_id: parent.envelope_id,
            lease_expiry_epoch: lease_expiry,
            lease_flags: LEASE_FLAG_ISLAND_ACTIVE,
            coarse_bioregion_cb_usri: bioregion_b,
        },
        allocated_quota_units: quota_b,
        spent_units: LeU128::ZERO,
        expected_spender_vk_digest: spender_b_vk_digest,
    };
    Ok((a, b))
}

/// Splits a parent envelope into two disjoint, spender-pinned, non-zero-quota island leases.
///
/// Delegates to [`split_envelope_into_islands_pinned`] so unpinned leases cannot be constructed.
#[allow(clippy::too_many_arguments)]
pub fn split_envelope_into_islands(
    parent: &ScopedVelocityEnvelope,
    lease_a_id: [u8; 32],
    bioregion_a: u32,
    quota_a: LeU128,
    spender_a_vk_digest: [u8; 32],
    lease_b_id: [u8; 32],
    bioregion_b: u32,
    quota_b: LeU128,
    spender_b_vk_digest: [u8; 32],
    lease_expiry: u64,
) -> Result<(IslandLeaseAllocation, IslandLeaseAllocation), PulseError> {
    split_envelope_into_islands_pinned(
        parent,
        lease_a_id,
        bioregion_a,
        quota_a,
        spender_a_vk_digest,
        lease_b_id,
        bioregion_b,
        quota_b,
        spender_b_vk_digest,
        lease_expiry,
    )
}

fn validate_spend_record(
    rec: &IslandSpendRecord,
    expected_spender_vk_digest: &[u8; 32],
) -> Result<(), PulseError> {
    if rec.amount_units.to_u128() == 0 {
        return Err(PulseError::ZeroSpendAmount);
    }
    if rec.share.x == 0 || rec.share.x >= M31_PRIME || rec.share.y >= M31_PRIME {
        return Err(PulseError::InvalidRlnShare);
    }
    if ct_eq_32(expected_spender_vk_digest, &[0u8; 32])
        || !ct_eq_32(&spender_vk_digest(&rec.spender_schnorr_vk), expected_spender_vk_digest)
    {
        return Err(PulseError::InvalidSpendSignature);
    }
    if !rec.verify_signature() {
        return Err(PulseError::InvalidSpendSignature);
    }
    Ok(())
}

fn check_pair_conflict(existing: &IslandSpendRecord, rec: &IslandSpendRecord) -> Result<(), PulseError> {
    if ct_eq_32(&existing.envelope_id, &rec.envelope_id)
        && existing.share.epoch_slot == rec.share.epoch_slot
    {
        if existing.share.x == rec.share.x && existing.share.y == rec.share.y {
            return Err(PulseError::DuplicateSpendRecord);
        }
        return Err(PulseError::ConflictingIslandDoubleSpend {
            recovered_slash_key: recover_slash_key(&existing.share, &rec.share),
        });
    }
    Ok(())
}

fn check_nonce_against_prev(prev_nonce: u64, candidate_nonce: u64) -> Result<(), PulseError> {
    if candidate_nonce == prev_nonce {
        return Err(PulseError::DuplicateSpendRecord);
    }
    if candidate_nonce < prev_nonce {
        return Err(PulseError::InvalidStreamSequence);
    }
    Ok(())
}

/// Zero-heap partition ledger enforcing pinned spender keys, unique monotonic per-lease nonces,
/// RLN uniqueness/slashing, and cap conservation.
///
/// Scan complexity is bounded by fixed `MAX_SPENDS` (`O(M * (N + M))` on `merge_from`).
#[derive(Clone, Debug)]
pub struct PartitionLedger<const MAX_SPENDS: usize> {
    records: [Option<IslandSpendRecord>; MAX_SPENDS],
    count: usize,
    total_spent: LeU128,
}

impl<const MAX_SPENDS: usize> Default for PartitionLedger<MAX_SPENDS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const MAX_SPENDS: usize> PartitionLedger<MAX_SPENDS> {
    pub const fn new() -> Self {
        Self { records: [None; MAX_SPENDS], count: 0, total_spent: LeU128::ZERO }
    }

    #[inline] pub const fn len(&self) -> usize { self.count }
    #[inline] pub const fn is_empty(&self) -> bool { self.count == 0 }
    #[inline] pub const fn total_spent(&self) -> LeU128 { self.total_spent }

    fn check_conflict(&self, rec: &IslandSpendRecord) -> Result<(), PulseError> {
        for existing in self.records[..self.count].iter().flatten() {
            check_pair_conflict(existing, rec)?;
        }
        Ok(())
    }

    fn max_nonce_for_lease(&self, envelope_id: &[u8; 32], lease_id: &[u8; 32]) -> Option<u64> {
        let mut max_n: Option<u64> = None;
        for existing in self.records[..self.count].iter().flatten() {
            if ct_eq_32(&existing.envelope_id, envelope_id)
                && ct_eq_32(&existing.lease_id, lease_id)
            {
                max_n = Some(match max_n {
                    Some(prev) if prev > existing.nonce => prev,
                    _ => existing.nonce,
                });
            }
        }
        max_n
    }

    /// Applies a pinned, Schnorr-authenticated island spend against its allocated sub-quota lease.
    pub fn apply_island_spend(
        &mut self,
        alloc: &mut IslandLeaseAllocation,
        rec: IslandSpendRecord,
        now_epoch: u64,
    ) -> Result<(), PulseError> {
        if !alloc.lease.is_island_active() || alloc.lease.is_reconciled_wan() {
            return Err(PulseError::LeaseAlreadyReconciledOrInactive);
        }
        if !alloc.lease.is_active_at(now_epoch) {
            return Err(PulseError::LeaseExpired);
        }
        validate_spend_record(&rec, &alloc.expected_spender_vk_digest)?;
        if !ct_eq_32(&rec.envelope_id, &alloc.lease.envelope_id)
            || !ct_eq_32(&rec.lease_id, &alloc.lease.lease_id)
        {
            return Err(PulseError::LeaseMismatch);
        }
        // Check RLN conflicts before nonce monotonicity so forked same-slot spends slash.
        self.check_conflict(&rec)?;
        if let Some(max_n) = self.max_nonce_for_lease(&rec.envelope_id, &rec.lease_id) {
            check_nonce_against_prev(max_n, rec.nonce)?;
        }
        let next_alloc = alloc.spent_units.checked_add(rec.amount_units).ok_or(PulseError::LeaseQuotaExceeded)?;
        if next_alloc.gt(alloc.allocated_quota_units) {
            return Err(PulseError::LeaseQuotaExceeded);
        }
        let next_total = self.total_spent.checked_add(rec.amount_units).ok_or(PulseError::LeaseQuotaExceeded)?;
        if self.count >= MAX_SPENDS {
            return Err(PulseError::LedgerFull);
        }
        self.records[self.count] = Some(rec);
        self.count += 1;
        self.total_spent = next_total;
        alloc.spent_units = next_alloc;
        Ok(())
    }

    /// Atomically reconciles an active, unreconciled island partition back onto WAN consensus.
    ///
    /// Rejects repeat merges, mismatched `lease_id`/`envelope_id`, unpinned or invalid spender
    /// signatures, zero amounts, intra-island and cross-partition RLN double-spends, duplicate or
    /// non-monotonic per-lease nonces, and lease or parent quota overruns.
    pub fn merge_from<const M: usize>(
        &mut self,
        island: &PartitionLedger<M>,
        alloc: &mut IslandLeaseAllocation,
        parent: &ScopedVelocityEnvelope,
    ) -> Result<PartitionMergeReport, PulseError> {
        if !alloc.lease.is_island_active() || alloc.lease.is_reconciled_wan() {
            return Err(PulseError::LeaseAlreadyReconciledOrInactive);
        }
        if !ct_eq_32(&alloc.lease.envelope_id, &parent.envelope_id) {
            return Err(PulseError::LeaseMismatch);
        }
        if island.count > M || self.count.saturating_add(island.count) > MAX_SPENDS {
            return Err(PulseError::LedgerFull);
        }
        let wan_max_nonce = self.max_nonce_for_lease(&parent.envelope_id, &alloc.lease.lease_id);
        let mut prev_island_nonce: Option<u64> = None;
        let mut combined = self.total_spent;
        let mut island_total = LeU128::ZERO;
        for i in 0..island.count {
            let rec = island.records[i].as_ref().ok_or(PulseError::InvalidConfig)?;
            validate_spend_record(rec, &alloc.expected_spender_vk_digest)?;
            if !ct_eq_32(&rec.envelope_id, &parent.envelope_id)
                || !ct_eq_32(&rec.lease_id, &alloc.lease.lease_id)
            {
                return Err(PulseError::LeaseMismatch);
            }
            for j in 0..i {
                let prev = island.records[j].as_ref().ok_or(PulseError::InvalidConfig)?;
                check_pair_conflict(prev, rec)?;
            }
            self.check_conflict(rec)?;
            if let Some(prev_n) = prev_island_nonce {
                check_nonce_against_prev(prev_n, rec.nonce)?;
            }
            if let Some(max_n) = wan_max_nonce {
                check_nonce_against_prev(max_n, rec.nonce)?;
            }
            prev_island_nonce = Some(rec.nonce);
            island_total = island_total.checked_add(rec.amount_units).ok_or(PulseError::LeaseQuotaExceeded)?;
            if island_total.gt(alloc.allocated_quota_units) {
                return Err(PulseError::LeaseQuotaExceeded);
            }
            combined = combined.checked_add(rec.amount_units).ok_or(PulseError::LeaseQuotaExceeded)?;
            if combined.gt(parent.max_units_per_24h) {
                return Err(PulseError::LeaseQuotaExceeded);
            }
        }
        for i in 0..island.count {
            self.records[self.count] = island.records[i];
            self.count += 1;
        }
        self.total_spent = combined;
        alloc.spent_units = island_total;
        alloc.lease.lease_flags = (alloc.lease.lease_flags & !LEASE_FLAG_ISLAND_ACTIVE) | LEASE_FLAG_RECONCILED_WAN;
        Ok(PartitionMergeReport { merged_count: island.count, total_spent_units: combined })
    }
}
