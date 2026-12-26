// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` people-centric velocity gates, anti-smurfing checks, and Tier-3 disclosure envelopes.

#![no_std]
#![deny(unsafe_code)]

pub mod envelope;

pub use envelope::{
    open_disclosure_envelope, seal_disclosure_envelope, verify_mac_with_dk,
    DisclosureHeaderParams, DisclosureKind, EnvelopeError, StatutoryDisclosureEnvelope,
    ENVELOPE_ALLOWED_FLAGS_MASK, ENVELOPE_FLAG_TRANSPARENCY_MODE, ENVELOPE_MAGIC,
    ENVELOPE_MLDSA_CTX, ENVELOPE_VERSION, MAX_DISCLOSURE_PLAINTEXT_LEN,
};
pub use qualia_vault::{ct_eq_32, LeU128, ScopedVelocityEnvelope, BASIS_POINTS_ONE_HUNDRED_PCT};

/// Rolling 24-hour window duration in seconds.
pub const WINDOW_24H_SECS: u64 = 86_400;
/// Rolling 30-day window duration in seconds.
pub const WINDOW_30D_SECS: u64 = 30 * WINDOW_24H_SECS;
/// Fixed zero-heap capacity for active rolling 30-day velocity records.
pub const MAX_VELOCITY_EVENTS: usize = 128;

/// Four-tier people- and boundary-based compliance classification (Volume II §5.2).
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ComplianceTier {
    Tier0EphemeralCarriage = 0,
    Tier1CommercialMetering = 1,
    Tier2VitalWorkMutualCredit = 2,
    Tier3StatutoryDisclosure = 3,
}

/// Fail-closed compliance gate verdict for a proposed economic transfer.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ComplianceVerdict {
    Permitted = 0x00,
    StepUpTier3DisclosureRequired = 0x01,
    BlockedAntiSmurfingStructuring = 0x10,
    BlockedVelocity24hExceeded = 0x11,
    BlockedVelocity30dExceeded = 0x12,
    BlockedCounterpartyLimitExceeded = 0x13,
    BlockedDomainNotPermitted = 0x14,
    BlockedEnvelopeExpired = 0x15,
    BlockedInvalidTimestamp = 0x16,
    BlockedArithmeticOverflow = 0x17,
    BlockedTrackerFull = 0x18,
    BlockedInvalidPolicy = 0x19,
}

impl ComplianceVerdict {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn is_permitted(self) -> bool { matches!(self, Self::Permitted) }
    #[inline] pub const fn requires_tier3_step_up(self) -> bool { matches!(self, Self::StepUpTier3DisclosureRequired) }
}

/// Configurable rolling velocity, counterparty, and anti-smurfing policy parameters.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct VelocityPolicy {
    pub max_24h_total: LeU128,
    pub max_30d_total: LeU128,
    pub tier3_single_threshold: LeU128,
    pub tier3_cumulative_24h_threshold: LeU128,
    pub tier3_cumulative_30d_threshold: LeU128,
    pub max_counterparty_24h: LeU128,
    pub max_counterparty_30d: LeU128,
    pub max_tx_count_24h: u32,
    pub near_threshold_bps: u32,
    pub max_near_threshold_count_24h: u32,
}

/// Snapshot of rolling window totals for an evaluation timestamp and counterparty.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct VelocitySnapshot {
    pub total_24h: LeU128,
    pub total_30d: LeU128,
    pub counterparty_24h: LeU128,
    pub counterparty_30d: LeU128,
    pub tx_count_24h: u32,
    pub near_threshold_count_24h: u32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct VelocityRecord {
    timestamp_epoch: u64,
    amount: LeU128,
    counterparty_commitment: [u8; 32],
}

impl VelocityRecord {
    const EMPTY: Self = Self { timestamp_epoch: 0, amount: LeU128::ZERO, counterparty_commitment: [0u8; 32] };
}

/// Zero-heap rolling 24h/30d anti-smurfing velocity and counterparty tracker.
#[derive(Clone, Debug)]
pub struct VelocityLedger {
    records: [VelocityRecord; MAX_VELOCITY_EVENTS],
    count: usize,
    last_epoch: u64,
}

impl Default for VelocityLedger {
    fn default() -> Self { Self::new() }
}

impl VelocityLedger {
    /// Creates an empty velocity ledger.
    pub const fn new() -> Self {
        Self { records: [VelocityRecord::EMPTY; MAX_VELOCITY_EVENTS], count: 0, last_epoch: 0 }
    }
    #[inline] pub const fn len(&self) -> usize { self.count }
    #[inline] pub const fn is_empty(&self) -> bool { self.count == 0 }

    fn prune_expired(&mut self, now_epoch: u64) {
        let mut write = 0usize;
        for read in 0..self.count {
            let rec = self.records[read];
            if now_epoch.saturating_sub(rec.timestamp_epoch) < WINDOW_30D_SECS {
                self.records[write] = rec;
                write += 1;
            }
        }
        for slot in &mut self.records[write..self.count] { *slot = VelocityRecord::EMPTY; }
        self.count = write;
    }

    fn compute_near_floor(policy: &VelocityPolicy) -> Result<Option<LeU128>, ComplianceVerdict> {
        if policy.near_threshold_bps > BASIS_POINTS_ONE_HUNDRED_PCT {
            return Err(ComplianceVerdict::BlockedInvalidPolicy);
        }
        if policy.near_threshold_bps == 0 { return Ok(None); }
        policy.tier3_single_threshold.mul_bps_round_half_up(policy.near_threshold_bps)
            .map(Some).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)
    }

    fn compute_totals(
        &self,
        now_epoch: u64,
        cp: &[u8; 32],
        near_floor: Option<LeU128>,
        tier3_single: LeU128,
    ) -> Result<(VelocitySnapshot, usize), ComplianceVerdict> {
        let mut s = VelocitySnapshot {
            total_24h: LeU128::ZERO, total_30d: LeU128::ZERO,
            counterparty_24h: LeU128::ZERO, counterparty_30d: LeU128::ZERO,
            tx_count_24h: 0, near_threshold_count_24h: 0,
        };
        let mut active_30d = 0usize;
        for rec in &self.records[..self.count] {
            let age = now_epoch.saturating_sub(rec.timestamp_epoch);
            if age >= WINDOW_30D_SECS { continue; }
            active_30d += 1;
            s.total_30d = s.total_30d.checked_add(rec.amount).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
            let same_cp = ct_eq_32(&rec.counterparty_commitment, cp);
            if same_cp {
                s.counterparty_30d = s.counterparty_30d.checked_add(rec.amount).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
            }
            if age < WINDOW_24H_SECS {
                s.total_24h = s.total_24h.checked_add(rec.amount).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
                s.tx_count_24h = s.tx_count_24h.checked_add(1).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
                if same_cp {
                    s.counterparty_24h = s.counterparty_24h.checked_add(rec.amount).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
                }
                if let Some(floor) = near_floor {
                    if rec.amount.ge(floor) && !rec.amount.ge(tier3_single) {
                        s.near_threshold_count_24h = s.near_threshold_count_24h.checked_add(1).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
                    }
                }
            }
        }
        Ok((s, active_30d))
    }

    /// Computes a read-only rolling snapshot at `now_epoch`, returning `None` on regression, bad policy, or overflow.
    pub fn snapshot_at(&self, now_epoch: u64, cp: &[u8; 32], policy: &VelocityPolicy) -> Option<VelocitySnapshot> {
        if now_epoch < self.last_epoch { return None; }
        let near_floor = Self::compute_near_floor(policy).ok()?;
        self.compute_totals(now_epoch, cp, near_floor, policy.tier3_single_threshold).ok().map(|(s, _)| s)
    }

    /// Evaluates a candidate transfer against envelope scope, rolling 24h/30d caps, counterparty limits, and structuring checks.
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        &self,
        envelope: &ScopedVelocityEnvelope,
        policy: &VelocityPolicy,
        amount: LeU128,
        counterparty_commitment: &[u8; 32],
        domain_mask: u64,
        now_epoch: u64,
        has_valid_tier3_envelope: bool,
    ) -> ComplianceVerdict {
        let near_floor = match Self::compute_near_floor(policy) { Ok(v) => v, Err(e) => return e };
        if now_epoch < self.last_epoch { return ComplianceVerdict::BlockedInvalidTimestamp; }
        if !envelope.is_domain_allowed(domain_mask) { return ComplianceVerdict::BlockedDomainNotPermitted; }
        if !envelope.is_active_at(now_epoch) { return ComplianceVerdict::BlockedEnvelopeExpired; }
        let (snap, active_30d) = match self.compute_totals(now_epoch, counterparty_commitment, near_floor, policy.tier3_single_threshold) {
            Ok(pair) => pair, Err(v) => return v,
        };
        if active_30d >= MAX_VELOCITY_EVENTS { return ComplianceVerdict::BlockedTrackerFull; }
        let (next_24h, next_30d, next_cp_24h, next_cp_30d, next_cnt_24h) = match (
            snap.total_24h.checked_add(amount), snap.total_30d.checked_add(amount),
            snap.counterparty_24h.checked_add(amount), snap.counterparty_30d.checked_add(amount),
            snap.tx_count_24h.checked_add(1),
        ) {
            (Some(a), Some(b), Some(c), Some(d), Some(e)) => (a, b, c, d, e),
            _ => return ComplianceVerdict::BlockedArithmeticOverflow,
        };
        let eff_24h_cap = if policy.max_24h_total.gt(envelope.max_units_per_24h) {
            envelope.max_units_per_24h
        } else { policy.max_24h_total };
        if next_24h.gt(eff_24h_cap) { return ComplianceVerdict::BlockedVelocity24hExceeded; }
        if next_30d.gt(policy.max_30d_total) { return ComplianceVerdict::BlockedVelocity30dExceeded; }
        if next_cp_24h.gt(policy.max_counterparty_24h) || next_cp_30d.gt(policy.max_counterparty_30d) {
            return ComplianceVerdict::BlockedCounterpartyLimitExceeded;
        }
        let mut next_near_24h = snap.near_threshold_count_24h;
        if let Some(floor) = near_floor {
            if amount.ge(floor) && !amount.ge(policy.tier3_single_threshold) {
                next_near_24h = match next_near_24h.checked_add(1) { Some(v) => v, None => return ComplianceVerdict::BlockedArithmeticOverflow };
            }
        }
        if next_cnt_24h > policy.max_tx_count_24h
            || (policy.max_near_threshold_count_24h > 0 && next_near_24h >= policy.max_near_threshold_count_24h)
        {
            return ComplianceVerdict::BlockedAntiSmurfingStructuring;
        }
        let crosses_tier3 = amount.ge(policy.tier3_single_threshold)
            || next_24h.ge(policy.tier3_cumulative_24h_threshold)
            || next_30d.ge(policy.tier3_cumulative_30d_threshold);
        if crosses_tier3 && !has_valid_tier3_envelope {
            return ComplianceVerdict::StepUpTier3DisclosureRequired;
        }
        ComplianceVerdict::Permitted
    }

    /// Evaluates a transfer and appends it to the rolling window strictly when `Permitted`.
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_and_record(
        &mut self,
        envelope: &ScopedVelocityEnvelope,
        policy: &VelocityPolicy,
        amount: LeU128,
        counterparty_commitment: [u8; 32],
        domain_mask: u64,
        now_epoch: u64,
        has_valid_tier3_envelope: bool,
    ) -> ComplianceVerdict {
        if now_epoch < self.last_epoch { return ComplianceVerdict::BlockedInvalidTimestamp; }
        self.prune_expired(now_epoch);
        let verdict = self.evaluate(envelope, policy, amount, &counterparty_commitment, domain_mask, now_epoch, has_valid_tier3_envelope);
        if verdict.is_permitted() {
            self.records[self.count] = VelocityRecord { timestamp_epoch: now_epoch, amount, counterparty_commitment };
            self.count += 1;
            self.last_epoch = now_epoch;
        }
        verdict
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::{VaultBranch, VaultMasterSeed, DOMAIN_MASK_CARRIAGE, DOMAIN_MASK_FISCAL_ESCROW};

    fn sample_policy() -> VelocityPolicy {
        VelocityPolicy {
            max_24h_total: LeU128::from_u64(10_000), max_30d_total: LeU128::from_u64(50_000),
            tier3_single_threshold: LeU128::from_u64(5_000),
            tier3_cumulative_24h_threshold: LeU128::from_u64(7_000),
            tier3_cumulative_30d_threshold: LeU128::from_u64(25_000),
            max_counterparty_24h: LeU128::from_u64(6_000), max_counterparty_30d: LeU128::from_u64(20_000),
            max_tx_count_24h: 10, near_threshold_bps: 8_000, max_near_threshold_count_24h: 3,
        }
    }

    #[test]
    fn disclosure_envelope_roundtrip_tamper_wrong_dk_and_epoch_checks() {
        let sender_seed = VaultMasterSeed::from_bytes([0x11u8; 32]);
        let recip_seed = VaultMasterSeed::from_bytes([0x22u8; 32]);
        let wrong_seed = VaultMasterSeed::from_bytes([0x33u8; 32]);
        let (s_sk, s_vk) = sender_seed.derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 1, b"tx");
        let (_, other_vk) = wrong_seed.derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 1, b"tx");
        let (r_dk, r_ek) = recip_seed.derive_mlkem768_keypair(VaultBranch::StatutoryFiscalEscrow, 2, b"rx");
        let (wrong_dk, _) = wrong_seed.derive_mlkem768_keypair(VaultBranch::StatutoryFiscalEscrow, 2, b"rx");
        let params = DisclosureHeaderParams {
            envelope_id: [0x44u8; 32], disclosure_kind: DisclosureKind::TravelRuleTransfer,
            flags: ENVELOPE_FLAG_TRANSPARENCY_MODE, sender_entity_commitment: [0x55u8; 32],
            recipient_entity_commitment: [0x66u8; 32], transfer_amount: LeU128::from_u64(12_500_000),
            created_epoch: 1_000, expiry_epoch: 2_000, jurisdiction_pair: (36 << 16) | 840,
        };
        let msg = b"ubo-root:verified|travel-rule:tier3-fiduciary-envelope";
        let env = seal_disclosure_envelope(&params, msg, &r_ek, &s_sk, [0x77u8; 32]).unwrap();
        assert_eq!(verify_mac_with_dk(&env, &r_dk, 1_500), Ok(()));
        let mut out = [0u8; 64];
        let len = open_disclosure_envelope(&env, &r_dk, &s_vk, 1_500, &mut out).unwrap();
        assert_eq!(&out[..len], msg);
        assert_eq!(open_disclosure_envelope(&env, &r_dk, &s_vk, 999, &mut out), Err(EnvelopeError::NotYetValid));
        assert_eq!(open_disclosure_envelope(&env, &r_dk, &s_vk, 2_001, &mut out), Err(EnvelopeError::Expired));
        assert_eq!(verify_mac_with_dk(&env, &wrong_dk, 1_500), Err(EnvelopeError::RecipientKeyMismatch));
        assert_eq!(open_disclosure_envelope(&env, &r_dk, &other_vk, 1_500, &mut out), Err(EnvelopeError::SenderKeyMismatch));
        let mut bad_ct = env.clone(); bad_ct.ciphertext[0] ^= 0x01;
        assert_eq!(verify_mac_with_dk(&bad_ct, &r_dk, 1_500), Err(EnvelopeError::MacVerificationFailed));
        let mut bad_trail = env.clone(); bad_trail.ciphertext[msg.len() + 5] = 0xAA;
        assert_eq!(verify_mac_with_dk(&bad_trail, &r_dk, 1_500), Err(EnvelopeError::NonZeroTrailingCiphertext));
        let mut bad_pad = env.clone(); bad_pad._trailing_padding[1] = 1;
        assert_eq!(verify_mac_with_dk(&bad_pad, &r_dk, 1_500), Err(EnvelopeError::NonZeroPadding));
        let mut bad_sig = env; bad_sig.ml_dsa_65_sig[0] ^= 0x80;
        assert_eq!(open_disclosure_envelope(&bad_sig, &r_dk, &s_vk, 1_500, &mut out), Err(EnvelopeError::InvalidMlDsaSignature));
    }

    #[test]
    fn velocity_24h_30d_counterparty_and_anti_smurfing_gates() {
        let mut ledger = VelocityLedger::new();
        let policy = sample_policy();
        let env = ScopedVelocityEnvelope {
            envelope_id: [1u8; 32], entity_class_commitment: [2u8; 32],
            allowed_domain_mask: DOMAIN_MASK_FISCAL_ESCROW, max_units_per_24h: LeU128::from_u64(10_000),
            expiry_epoch: 10 * WINDOW_30D_SECS, authority_tree_proof_root: [3u8; 32],
        };
        let (cp_a, cp_b) = ([0xA1u8; 32], [0xB2u8; 32]);
        assert_eq!(ledger.evaluate(&env, &policy, LeU128::from_u64(10), &cp_a, DOMAIN_MASK_CARRIAGE, 100, false), ComplianceVerdict::BlockedDomainNotPermitted);
        assert_eq!(ledger.evaluate_and_record(&env, &policy, LeU128::from_u64(4_000), cp_a, DOMAIN_MASK_FISCAL_ESCROW, 1_000, false), ComplianceVerdict::Permitted);
        assert_eq!(ledger.evaluate_and_record(&env, &policy, LeU128::from_u64(4_000), cp_b, DOMAIN_MASK_FISCAL_ESCROW, 1_100, false), ComplianceVerdict::StepUpTier3DisclosureRequired);
        assert_eq!(ledger.evaluate_and_record(&env, &policy, LeU128::from_u64(4_000), cp_b, DOMAIN_MASK_FISCAL_ESCROW, 1_100, true), ComplianceVerdict::Permitted);
        assert_eq!(ledger.evaluate_and_record(&env, &policy, LeU128::from_u64(1_500), cp_a, DOMAIN_MASK_FISCAL_ESCROW, 1_200, true), ComplianceVerdict::Permitted);
        // 9,500 + 4,000 exceeds rolling 24h cap (10,000)
        assert_eq!(ledger.evaluate_and_record(&env, &policy, LeU128::from_u64(4_000), cp_b, DOMAIN_MASK_FISCAL_ESCROW, 1_300, true), ComplianceVerdict::BlockedVelocity24hExceeded);
        assert_eq!(ledger.evaluate_and_record(&env, &policy, LeU128::from_u64(100), cp_a, DOMAIN_MASK_FISCAL_ESCROW, 1_150, false), ComplianceVerdict::BlockedInvalidTimestamp);
        let mut smurf = VelocityLedger::new();
        let high_cap = VelocityPolicy { max_24h_total: LeU128::from_u64(20_000), tier3_cumulative_24h_threshold: LeU128::from_u64(20_000), max_counterparty_24h: LeU128::from_u64(20_000), ..policy };
        let high_env = ScopedVelocityEnvelope { max_units_per_24h: LeU128::from_u64(20_000), ..env };
        assert_eq!(smurf.evaluate_and_record(&high_env, &high_cap, LeU128::from_u64(4_000), cp_a, DOMAIN_MASK_FISCAL_ESCROW, 100, false), ComplianceVerdict::Permitted);
        assert_eq!(smurf.evaluate_and_record(&high_env, &high_cap, LeU128::from_u64(4_000), cp_b, DOMAIN_MASK_FISCAL_ESCROW, 200, false), ComplianceVerdict::Permitted);
        assert_eq!(smurf.evaluate_and_record(&high_env, &high_cap, LeU128::from_u64(4_000), cp_b, DOMAIN_MASK_FISCAL_ESCROW, 300, false), ComplianceVerdict::BlockedAntiSmurfingStructuring);
        let d2 = 1_200 + WINDOW_24H_SECS + 1;
        let d3 = d2 + WINDOW_24H_SECS + 1;
        let d4 = d3 + WINDOW_24H_SECS + 1;
        let d5 = d4 + WINDOW_24H_SECS + 1;
        assert_eq!(ledger.evaluate_and_record(&high_env, &policy, LeU128::from_u64(4_000), cp_a, DOMAIN_MASK_FISCAL_ESCROW, d2, true), ComplianceVerdict::Permitted);
        assert_eq!(ledger.evaluate_and_record(&high_env, &policy, LeU128::from_u64(4_000), cp_a, DOMAIN_MASK_FISCAL_ESCROW, d3, true), ComplianceVerdict::Permitted);
        assert_eq!(ledger.evaluate_and_record(&high_env, &policy, LeU128::from_u64(4_000), cp_a, DOMAIN_MASK_FISCAL_ESCROW, d4, true), ComplianceVerdict::Permitted);
        assert_eq!(ledger.evaluate_and_record(&high_env, &policy, LeU128::from_u64(4_000), cp_a, DOMAIN_MASK_FISCAL_ESCROW, d5, true), ComplianceVerdict::BlockedCounterpartyLimitExceeded);
        assert!(ledger.snapshot_at(d5, &cp_a, &policy).is_some());
        assert_eq!(ledger.evaluate_and_record(&high_env, &policy, LeU128::from_u64(1_000), cp_a, DOMAIN_MASK_FISCAL_ESCROW, d5 + WINDOW_30D_SECS, false), ComplianceVerdict::Permitted);
        assert_eq!(ledger.len(), 1);
    }
}
