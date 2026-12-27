// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` people-centric fixed-bucket velocity gates, anti-smurfing split-burst checks,
//! and Tier-3 `ML-KEM-768` + `ChaCha20-Poly1305` + `ML-DSA-65` disclosure envelopes.

#![no_std]
#![forbid(unsafe_code)]

pub mod envelope;
pub mod iso3166;

pub use envelope::{
    open_disclosure_envelope, seal_disclosure_envelope, verify_mac_with_dk,
    DisclosureHeaderParams, DisclosureKind, EnvelopeError, StatutoryDisclosureEnvelope,
    VerifiedDisclosureCapability, ENVELOPE_ALLOWED_FLAGS_MASK, ENVELOPE_FLAG_TRANSPARENCY_MODE,
    ENVELOPE_MAGIC, ENVELOPE_MLDSA_CTX, ENVELOPE_VERSION, MAX_DISCLOSURE_PLAINTEXT_LEN,
};
pub use iso3166::{is_valid_iso3166_numeric, is_valid_jurisdiction_pair};
pub use qualia_vault::{ct_eq_32, LeU128, ScopedVelocityEnvelope, BASIS_POINTS_ONE_HUNDRED_PCT};

/// Rolling 24-hour window duration in seconds.
pub const WINDOW_24H_SECS: u64 = 86_400;
/// Rolling 30-day window duration in seconds.
pub const WINDOW_30D_SECS: u64 = 30 * WINDOW_24H_SECS;
/// Fixed 15-minute bucket span covering 24h via 96 ring buckets (`>= 10,000` ticks, zero DoS lock).
pub const QUARTER_BUCKET_SECS: u64 = 900;
pub const QUARTER_BUCKETS: usize = 96;
/// Fixed 1-day bucket span covering 30 days via 30 ring buckets.
pub const DAY_BUCKETS: usize = 30;
/// Exact open-addressed tagged counterparty slots per bucket (zero false positives up to `256`/bucket).
pub const CP_EXACT_SLOTS: usize = 256;
/// Width of each 2-lane conservative `LeU128` overflow Count-Min Sketch (`> 256` distinct counterparties/bucket).
pub const CP_CMS_WIDTH: usize = 128;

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
    BlockedZeroAmount = 0x18,
    BlockedInvalidPolicy = 0x19,
}

impl ComplianceVerdict {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn is_permitted(self) -> bool { matches!(self, Self::Permitted) }
    #[inline] pub const fn requires_tier3_step_up(self) -> bool { matches!(self, Self::StepUpTier3DisclosureRequired) }
}

/// Configurable rolling velocity, counterparty, and anti-smurfing (near-threshold + split-burst) policy.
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
    /// Rolling window (seconds, `<= 86_400`) catching sub-80% split bursts below `near_threshold_bps`.
    pub split_burst_window_secs: u64,
    /// Minimum sub-threshold tx count inside `split_burst_window_secs` summing `>= tier3_single_threshold`
    /// to trigger `BlockedAntiSmurfingStructuring` (`0` disables split-burst check).
    pub split_burst_min_tx_count: u32,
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
    pub burst_sub_threshold_count: u32,
    pub burst_sub_threshold_sum: LeU128,
}

#[derive(Copy, Clone, Debug)]
struct CpSlot { tag: [u8; 8], amount: LeU128 }
impl CpSlot { const EMPTY: Self = Self { tag: [0u8; 8], amount: LeU128::ZERO }; }

#[derive(Copy, Clone, Debug)]
struct QuarterBucket {
    bucket_id: u64, active: u8, _pad: [u8; 7],
    total: LeU128, sub_threshold_sum: LeU128,
    tx_count: u32, near_count: u32, sub_threshold_count: u32, _pad2: u32,
    cp_exact: [CpSlot; CP_EXACT_SLOTS], cp_cms: [[LeU128; CP_CMS_WIDTH]; 2],
}
impl QuarterBucket {
    const EMPTY: Self = Self {
        bucket_id: 0, active: 0, _pad: [0; 7], total: LeU128::ZERO, sub_threshold_sum: LeU128::ZERO,
        tx_count: 0, near_count: 0, sub_threshold_count: 0, _pad2: 0,
        cp_exact: [CpSlot::EMPTY; CP_EXACT_SLOTS], cp_cms: [[LeU128::ZERO; CP_CMS_WIDTH]; 2],
    };
}

#[derive(Copy, Clone, Debug)]
struct DayBucket {
    bucket_id: u64, active: u8, _pad: [u8; 7],
    total: LeU128, tx_count: u32, _pad2: u32,
    cp_exact: [CpSlot; CP_EXACT_SLOTS], cp_cms: [[LeU128; CP_CMS_WIDTH]; 2],
}
impl DayBucket {
    const EMPTY: Self = Self {
        bucket_id: 0, active: 0, _pad: [0; 7], total: LeU128::ZERO, tx_count: 0, _pad2: 0,
        cp_exact: [CpSlot::EMPTY; CP_EXACT_SLOTS], cp_cms: [[LeU128::ZERO; CP_CMS_WIDTH]; 2],
    };
}

fn cms_indices(cp: &[u8; 32]) -> (usize, usize) {
    let mut h0 = blake3::Hasher::new(); h0.update(b"qualia-compliance/cp-cms-0/v1\0"); h0.update(cp);
    let mut h1 = blake3::Hasher::new(); h1.update(b"qualia-compliance/cp-cms-1/v1\0"); h1.update(cp);
    let (d0, d1) = (h0.finalize(), h1.finalize());
    let (b0, b1) = (d0.as_bytes(), d1.as_bytes());
    ((u16::from_le_bytes([b0[0], b0[1]]) as usize) % CP_CMS_WIDTH, (u16::from_le_bytes([b1[0], b1[1]]) as usize) % CP_CMS_WIDTH)
}
fn cp_tag(cp: &[u8; 32]) -> [u8; 8] {
    let mut h = blake3::Hasher::new(); h.update(b"qualia-compliance/cp-tag/v1\0"); h.update(cp);
    let mut t = [0u8; 8]; t.copy_from_slice(&h.finalize().as_bytes()[..8]);
    if t == [0u8; 8] { t[7] = 1; } t
}
fn cp_get(exact: &[CpSlot; CP_EXACT_SLOTS], cms: &[[LeU128; CP_CMS_WIDTH]; 2], tag: [u8; 8], i0: usize, i1: usize) -> LeU128 {
    let start = (u64::from_le_bytes(tag) as usize) % CP_EXACT_SLOTS;
    for off in 0..CP_EXACT_SLOTS {
        let s = exact[(start + off) % CP_EXACT_SLOTS];
        if s.tag == tag { return s.amount; }
        if s.tag == [0u8; 8] { return LeU128::ZERO; }
    }
    min_leu128(cms[0][i0], cms[1][i1])
}
fn cp_add(exact: &mut [CpSlot; CP_EXACT_SLOTS], cms: &mut [[LeU128; CP_CMS_WIDTH]; 2], tag: [u8; 8], i0: usize, i1: usize, amt: LeU128) {
    let start = (u64::from_le_bytes(tag) as usize) % CP_EXACT_SLOTS;
    for off in 0..CP_EXACT_SLOTS {
        let s = &mut exact[(start + off) % CP_EXACT_SLOTS];
        if s.tag == tag { s.amount = s.amount.checked_add(amt).unwrap_or(LeU128([0xFF; 16])); return; }
        if s.tag == [0u8; 8] { s.tag = tag; s.amount = amt; return; }
    }
    cms[0][i0] = cms[0][i0].checked_add(amt).unwrap_or(LeU128([0xFF; 16]));
    cms[1][i1] = cms[1][i1].checked_add(amt).unwrap_or(LeU128([0xFF; 16]));
}

#[inline]
fn min_leu128(a: LeU128, b: LeU128) -> LeU128 {
    if a.gt(b) { b } else { a }
}

/// Zero-heap fixed-bucket rolling 24h/30d anti-smurfing velocity and counterparty ledger.
///
/// Scales past `10,000+` ticks in `O(1)` update time with zero heap and zero capacity-lock DoS.
#[derive(Clone, Debug)]
pub struct VelocityLedger {
    quarters: [QuarterBucket; QUARTER_BUCKETS],
    days: [DayBucket; DAY_BUCKETS],
    last_epoch: u64,
}

impl Default for VelocityLedger {
    fn default() -> Self { Self::new() }
}

impl VelocityLedger {
    pub const fn new() -> Self {
        Self {
            quarters: [QuarterBucket::EMPTY; QUARTER_BUCKETS],
            days: [DayBucket::EMPTY; DAY_BUCKETS],
            last_epoch: 0,
        }
    }

    /// Returns active recorded transaction count inside the rolling 30-day window at `now_epoch`.
    pub fn tx_count_30d(&self, now_epoch: u64) -> u64 {
        let now_d = now_epoch / WINDOW_24H_SECS;
        let mut total = 0u64;
        for b in &self.days {
            if b.active != 0 && now_d >= b.bucket_id && now_d - b.bucket_id < (DAY_BUCKETS as u64) {
                total = total.saturating_add(u64::from(b.tx_count));
            }
        }
        total
    }

    fn compute_near_floor(policy: &VelocityPolicy) -> Result<Option<LeU128>, ComplianceVerdict> {
        if policy.near_threshold_bps > BASIS_POINTS_ONE_HUNDRED_PCT
            || policy.split_burst_window_secs == 0
            || policy.split_burst_window_secs > WINDOW_24H_SECS
        {
            return Err(ComplianceVerdict::BlockedInvalidPolicy);
        }
        if policy.near_threshold_bps == 0 { return Ok(None); }
        policy.tier3_single_threshold.mul_bps_round_half_up(policy.near_threshold_bps)
            .map(Some).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)
    }

    fn compute_totals(&self, now_epoch: u64, cp: &[u8; 32], policy: &VelocityPolicy) -> Result<VelocitySnapshot, ComplianceVerdict> {
        let ((i0, i1), tag) = (cms_indices(cp), cp_tag(cp));
        let now_q = now_epoch / QUARTER_BUCKET_SECS;
        let now_d = now_epoch / WINDOW_24H_SECS;
        let burst_span = policy.split_burst_window_secs.div_ceil(QUARTER_BUCKET_SECS).max(1).min(QUARTER_BUCKETS as u64);
        let (mut total_24h, mut cp_24h, mut tx_24h, mut near_24h) = (LeU128::ZERO, LeU128::ZERO, 0u32, 0u32);
        let (mut burst_cnt, mut burst_sum) = (0u32, LeU128::ZERO);
        for q in &self.quarters {
            if q.active == 0 || now_q < q.bucket_id || now_q - q.bucket_id >= (QUARTER_BUCKETS as u64) { continue; }
            total_24h = total_24h.checked_add(q.total).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
            cp_24h = cp_24h.checked_add(cp_get(&q.cp_exact, &q.cp_cms, tag, i0, i1)).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
            tx_24h = tx_24h.checked_add(q.tx_count).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
            near_24h = near_24h.checked_add(q.near_count).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
            if now_q - q.bucket_id < burst_span {
                burst_cnt = burst_cnt.checked_add(q.sub_threshold_count).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
                burst_sum = burst_sum.checked_add(q.sub_threshold_sum).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
            }
        }
        let (mut total_30d, mut cp_30d) = (LeU128::ZERO, LeU128::ZERO);
        for d in &self.days {
            if d.active == 0 || now_d < d.bucket_id || now_d - d.bucket_id >= (DAY_BUCKETS as u64) { continue; }
            total_30d = total_30d.checked_add(d.total).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
            cp_30d = cp_30d.checked_add(cp_get(&d.cp_exact, &d.cp_cms, tag, i0, i1)).ok_or(ComplianceVerdict::BlockedArithmeticOverflow)?;
        }
        Ok(VelocitySnapshot {
            total_24h, total_30d, counterparty_24h: cp_24h, counterparty_30d: cp_30d,
            tx_count_24h: tx_24h, near_threshold_count_24h: near_24h,
            burst_sub_threshold_count: burst_cnt, burst_sub_threshold_sum: burst_sum,
        })
    }

    /// Computes a read-only rolling snapshot at `now_epoch`, returning `None` on regression, bad policy, or overflow.
    pub fn snapshot_at(&self, now_epoch: u64, cp: &[u8; 32], policy: &VelocityPolicy) -> Option<VelocitySnapshot> {
        if now_epoch < self.last_epoch { return None; }
        let _ = Self::compute_near_floor(policy).ok()?;
        self.compute_totals(now_epoch, cp, policy).ok()
    }

    /// Read-only evaluation requiring an unforgeable [`VerifiedDisclosureCapability`] for Tier-3 step-up.
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        &self, envelope: &ScopedVelocityEnvelope, policy: &VelocityPolicy, amount: LeU128,
        counterparty_commitment: &[u8; 32], domain_mask: u64, now_epoch: u64,
        tier3_capability: Option<&VerifiedDisclosureCapability>,
    ) -> ComplianceVerdict {
        let near_floor = match Self::compute_near_floor(policy) { Ok(v) => v, Err(e) => return e };
        if !amount.gt(LeU128::ZERO) { return ComplianceVerdict::BlockedZeroAmount; }
        if now_epoch < self.last_epoch { return ComplianceVerdict::BlockedInvalidTimestamp; }
        if !envelope.is_domain_allowed(domain_mask) { return ComplianceVerdict::BlockedDomainNotPermitted; }
        if !envelope.is_active_at(now_epoch) { return ComplianceVerdict::BlockedEnvelopeExpired; }
        let snap = match self.compute_totals(now_epoch, counterparty_commitment, policy) { Ok(v) => v, Err(e) => return e };
        let (next_24h, next_30d, next_cp_24h, next_cp_30d, next_cnt_24h) = match (
            snap.total_24h.checked_add(amount), snap.total_30d.checked_add(amount),
            snap.counterparty_24h.checked_add(amount), snap.counterparty_30d.checked_add(amount),
            snap.tx_count_24h.checked_add(1),
        ) {
            (Some(a), Some(b), Some(c), Some(d), Some(e)) => (a, b, c, d, e),
            _ => return ComplianceVerdict::BlockedArithmeticOverflow,
        };
        let eff_24h_cap = min_leu128(policy.max_24h_total, envelope.max_units_per_24h);
        if next_24h.gt(eff_24h_cap) { return ComplianceVerdict::BlockedVelocity24hExceeded; }
        if next_30d.gt(policy.max_30d_total) { return ComplianceVerdict::BlockedVelocity30dExceeded; }
        if next_cp_24h.gt(policy.max_counterparty_24h) || next_cp_30d.gt(policy.max_counterparty_30d) {
            return ComplianceVerdict::BlockedCounterpartyLimitExceeded;
        }
        let is_sub_threshold = !amount.ge(policy.tier3_single_threshold);
        let mut next_near_24h = snap.near_threshold_count_24h;
        if let Some(floor) = near_floor {
            if amount.ge(floor) && is_sub_threshold {
                next_near_24h = match next_near_24h.checked_add(1) { Some(v) => v, None => return ComplianceVerdict::BlockedArithmeticOverflow };
            }
        }
        let split_burst_hit = if policy.split_burst_min_tx_count > 0 && is_sub_threshold {
            let next_bc = match snap.burst_sub_threshold_count.checked_add(1) { Some(v) => v, None => return ComplianceVerdict::BlockedArithmeticOverflow };
            let next_bs = match snap.burst_sub_threshold_sum.checked_add(amount) { Some(v) => v, None => return ComplianceVerdict::BlockedArithmeticOverflow };
            next_bc >= policy.split_burst_min_tx_count && next_bs.ge(policy.tier3_single_threshold)
        } else { false };
        if next_cnt_24h > policy.max_tx_count_24h
            || (policy.max_near_threshold_count_24h > 0 && next_near_24h >= policy.max_near_threshold_count_24h)
            || split_burst_hit
        {
            return ComplianceVerdict::BlockedAntiSmurfingStructuring;
        }
        let crosses_tier3 = !is_sub_threshold
            || next_24h.ge(policy.tier3_cumulative_24h_threshold)
            || next_30d.ge(policy.tier3_cumulative_30d_threshold);
        if crosses_tier3 {
            let valid_cap = tier3_capability.is_some_and(|cap| {
                cap.is_valid_for(&envelope.entity_class_commitment, counterparty_commitment, amount, now_epoch)
            });
            if !valid_cap { return ComplianceVerdict::StepUpTier3DisclosureRequired; }
        }
        ComplianceVerdict::Permitted
    }

    /// Evaluates a transfer and mutates buckets STRICTLY when returning [`ComplianceVerdict::Permitted`].
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_and_record(
        &mut self, envelope: &ScopedVelocityEnvelope, policy: &VelocityPolicy, amount: LeU128,
        counterparty_commitment: [u8; 32], domain_mask: u64, now_epoch: u64,
        tier3_capability: Option<&VerifiedDisclosureCapability>,
    ) -> ComplianceVerdict {
        let verdict = self.evaluate(envelope, policy, amount, &counterparty_commitment, domain_mask, now_epoch, tier3_capability);
        if !verdict.is_permitted() { return verdict; }
        let ((i0, i1), tag) = (cms_indices(&counterparty_commitment), cp_tag(&counterparty_commitment));
        let now_q = now_epoch / QUARTER_BUCKET_SECS;
        let q = &mut self.quarters[(now_q as usize) % QUARTER_BUCKETS];
        if q.active == 0 || q.bucket_id != now_q { *q = QuarterBucket::EMPTY; q.bucket_id = now_q; q.active = 1; }
        q.total = q.total.checked_add(amount).unwrap_or(LeU128([0xFF; 16]));
        q.tx_count = q.tx_count.saturating_add(1);
        cp_add(&mut q.cp_exact, &mut q.cp_cms, tag, i0, i1, amount);
        let is_sub = !amount.ge(policy.tier3_single_threshold);
        if is_sub {
            q.sub_threshold_count = q.sub_threshold_count.saturating_add(1);
            q.sub_threshold_sum = q.sub_threshold_sum.checked_add(amount).unwrap_or(LeU128([0xFF; 16]));
            if let Ok(Some(floor)) = Self::compute_near_floor(policy) {
                if amount.ge(floor) { q.near_count = q.near_count.saturating_add(1); }
            }
        }
        let now_d = now_epoch / WINDOW_24H_SECS;
        let d = &mut self.days[(now_d as usize) % DAY_BUCKETS];
        if d.active == 0 || d.bucket_id != now_d { *d = DayBucket::EMPTY; d.bucket_id = now_d; d.active = 1; }
        d.total = d.total.checked_add(amount).unwrap_or(LeU128([0xFF; 16]));
        d.tx_count = d.tx_count.saturating_add(1);
        cp_add(&mut d.cp_exact, &mut d.cp_cms, tag, i0, i1, amount);
        self.last_epoch = now_epoch;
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
            max_tx_count_24h: 20, near_threshold_bps: 8_000, max_near_threshold_count_24h: 3,
            split_burst_window_secs: 3_600, split_burst_min_tx_count: 4,
        }
    }

    fn make_cap(sender: [u8; 32], recipient: [u8; 32], amount: u64, created: u64, expiry: u64) -> VerifiedDisclosureCapability {
        let (s_sk, s_vk) = VaultMasterSeed::from_bytes([0x11; 32]).derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 1, b"tx");
        let (r_dk, r_ek) = VaultMasterSeed::from_bytes([0x22; 32]).derive_mlkem768_keypair(VaultBranch::StatutoryFiscalEscrow, 2, b"rx");
        let params = DisclosureHeaderParams {
            envelope_id: [0x44; 32], disclosure_kind: DisclosureKind::TravelRuleTransfer,
            flags: ENVELOPE_FLAG_TRANSPARENCY_MODE, sender_entity_commitment: sender,
            recipient_entity_commitment: recipient, transfer_amount: LeU128::from_u64(amount),
            created_epoch: created, expiry_epoch: expiry, jurisdiction_pair: (36 << 16) | 840,
        };
        let env = seal_disclosure_envelope(&params, b"ubo-root:verified", &r_ek, &s_sk, [0x77; 32]).unwrap();
        let mut out = [0u8; 64];
        let (len, cap) = open_disclosure_envelope(&env, &r_dk, &s_vk, created, &mut out).unwrap();
        assert_eq!(&out[..len], b"ubo-root:verified");
        cap
    }

    #[test]
    fn chacha20poly1305_envelope_semantics_and_tamper_checks() {
        let (s_sk, s_vk) = VaultMasterSeed::from_bytes([0x11; 32]).derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 1, b"tx");
        let (_, r_ek) = VaultMasterSeed::from_bytes([0x22; 32]).derive_mlkem768_keypair(VaultBranch::StatutoryFiscalEscrow, 2, b"rx");
        let (r_dk, _) = VaultMasterSeed::from_bytes([0x22; 32]).derive_mlkem768_keypair(VaultBranch::StatutoryFiscalEscrow, 2, b"rx");
        let bad_iso = DisclosureHeaderParams {
            envelope_id: [1; 32], disclosure_kind: DisclosureKind::TravelRuleTransfer, flags: 0,
            sender_entity_commitment: [2; 32], recipient_entity_commitment: [3; 32],
            transfer_amount: LeU128::from_u64(100), created_epoch: 10, expiry_epoch: 20, jurisdiction_pair: (999 << 16) | 840,
        };
        assert_eq!(seal_disclosure_envelope(&bad_iso, b"x", &r_ek, &s_sk, [9; 32]), Err(EnvelopeError::InvalidJurisdictionPair));
        let zero_amt = DisclosureHeaderParams { transfer_amount: LeU128::ZERO, jurisdiction_pair: (36 << 16) | 840, ..bad_iso };
        assert_eq!(seal_disclosure_envelope(&zero_amt, b"x", &r_ek, &s_sk, [9; 32]), Err(EnvelopeError::ZeroTransferAmount));
        let zero_ent = DisclosureHeaderParams { sender_entity_commitment: [0; 32], jurisdiction_pair: (36 << 16) | 840, ..bad_iso };
        assert_eq!(seal_disclosure_envelope(&zero_ent, b"x", &r_ek, &s_sk, [9; 32]), Err(EnvelopeError::ZeroEntityCommitment));
        let ok_p = DisclosureHeaderParams { jurisdiction_pair: (36 << 16) | 840, ..bad_iso };
        let mut env = seal_disclosure_envelope(&ok_p, b"secret-ubo", &r_ek, &s_sk, [9; 32]).unwrap();
        assert_eq!(verify_mac_with_dk(&env, &r_dk, 15), Ok(()));
        env.mac_tag[16] = 1;
        assert_eq!(verify_mac_with_dk(&env, &r_dk, 15), Err(EnvelopeError::NonZeroPadding));
        env.mac_tag[16] = 0; env.ciphertext[0] ^= 1;
        let mut buf = [0u8; 32];
        assert_eq!(open_disclosure_envelope(&env, &r_dk, &s_vk, 15, &mut buf), Err(EnvelopeError::InvalidMlDsaSignature));
    }

    extern crate std;

    fn run_large_stack<F: FnOnce() + Send + 'static>(f: F) {
        std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(f).unwrap().join().unwrap();
    }

    #[test]
    fn sub_80_smurfing_burst_zero_amount_non_mutation_and_10k_ticks() {
        run_large_stack(|| {
            let policy = sample_policy();
            let env = ScopedVelocityEnvelope {
                envelope_id: [1; 32], entity_class_commitment: [2; 32],
                allowed_domain_mask: DOMAIN_MASK_FISCAL_ESCROW, max_units_per_24h: LeU128::from_u64(20_000),
                expiry_epoch: 10 * WINDOW_30D_SECS, authority_tree_proof_root: [3; 32],
            };
            let (cp_a, cp_b) = ([0xA1; 32], [0xB2; 32]);
            let mut ledger = VelocityLedger::new();
            assert_eq!(ledger.evaluate_and_record(&env, &policy, LeU128::ZERO, cp_a, DOMAIN_MASK_FISCAL_ESCROW, 500, None), ComplianceVerdict::BlockedZeroAmount);
            assert_eq!(ledger.last_epoch, 0);
            assert_eq!(ledger.evaluate_and_record(&env, &policy, LeU128::from_u64(10), cp_a, DOMAIN_MASK_CARRIAGE, 500, None), ComplianceVerdict::BlockedDomainNotPermitted);
            assert_eq!(ledger.last_epoch, 0);

            let high = VelocityPolicy { max_24h_total: LeU128::from_u64(20_000), tier3_cumulative_24h_threshold: LeU128::from_u64(20_000), max_counterparty_24h: LeU128::from_u64(20_000), ..policy };
            for i in 0..9u64 {
                assert_eq!(ledger.evaluate_and_record(&env, &high, LeU128::from_u64(500), cp_a, DOMAIN_MASK_FISCAL_ESCROW, 1_000 + i * 10, None), ComplianceVerdict::Permitted);
            }
            assert_eq!(ledger.evaluate_and_record(&env, &high, LeU128::from_u64(500), cp_a, DOMAIN_MASK_FISCAL_ESCROW, 1_100, None), ComplianceVerdict::BlockedAntiSmurfingStructuring);
            drop(ledger);

            let cap = make_cap(env.entity_class_commitment, cp_b, 10_000, 1_000, 200_000);
            let mut t3 = VelocityLedger::new();
            assert_eq!(t3.evaluate_and_record(&env, &policy, LeU128::from_u64(5_000), cp_b, DOMAIN_MASK_FISCAL_ESCROW, 1_000, None), ComplianceVerdict::StepUpTier3DisclosureRequired);
            assert_eq!(t3.evaluate_and_record(&env, &policy, LeU128::from_u64(5_000), cp_b, DOMAIN_MASK_FISCAL_ESCROW, 1_000, Some(&cap)), ComplianceVerdict::Permitted);
            drop(t3);

            let scale_env = ScopedVelocityEnvelope { max_units_per_24h: LeU128::from_u64(100_000), ..env };
            let scale_pol = VelocityPolicy { max_24h_total: LeU128::from_u64(100_000), max_30d_total: LeU128::from_u64(200_000), tier3_single_threshold: LeU128::from_u64(50_000), tier3_cumulative_24h_threshold: LeU128::from_u64(100_000), tier3_cumulative_30d_threshold: LeU128::from_u64(200_000), max_counterparty_24h: LeU128::from_u64(100_000), max_counterparty_30d: LeU128::from_u64(200_000), max_tx_count_24h: 20_000, near_threshold_bps: 0, max_near_threshold_count_24h: 0, split_burst_window_secs: 3_600, split_burst_min_tx_count: 0 };
            let mut big = VelocityLedger::new();
            for i in 0..10_000u64 {
                assert_eq!(big.evaluate_and_record(&scale_env, &scale_pol, LeU128::from_u64(1), cp_a, DOMAIN_MASK_FISCAL_ESCROW, 1_000 + i, None), ComplianceVerdict::Permitted);
            }
            assert_eq!(big.tx_count_30d(11_000), 10_000);
        });
    }

    #[test]
    fn two_hundred_distinct_counterparties_without_collision() {
        run_large_stack(|| {
            assert_eq!((CP_EXACT_SLOTS, CP_CMS_WIDTH), (256, 128));
            let env = ScopedVelocityEnvelope {
                envelope_id: [1; 32], entity_class_commitment: [2; 32],
                allowed_domain_mask: DOMAIN_MASK_FISCAL_ESCROW, max_units_per_24h: LeU128::from_u64(50_000),
                expiry_epoch: 10 * WINDOW_30D_SECS, authority_tree_proof_root: [3; 32],
            };
            let pol = VelocityPolicy {
                max_24h_total: LeU128::from_u64(50_000), max_30d_total: LeU128::from_u64(100_000),
                tier3_single_threshold: LeU128::from_u64(10_000), tier3_cumulative_24h_threshold: LeU128::from_u64(50_000),
                tier3_cumulative_30d_threshold: LeU128::from_u64(100_000),
                max_counterparty_24h: LeU128::from_u64(100), max_counterparty_30d: LeU128::from_u64(100),
                max_tx_count_24h: 300, near_threshold_bps: 0, max_near_threshold_count_24h: 0,
                split_burst_window_secs: 3_600, split_burst_min_tx_count: 0,
            };
            let mut ledger = VelocityLedger::new();
            let mut saw_wide_index = false;
            for i in 0..200u16 {
                let mut cp = [0u8; 32]; cp[0..2].copy_from_slice(&(i + 1).to_le_bytes()); cp[31] = 0xC5;
                let (i0, i1) = cms_indices(&cp);
                saw_wide_index |= i0 >= 32 || i1 >= 32;
                let v = ledger.evaluate_and_record(&env, &pol, LeU128::from_u64(100), cp, DOMAIN_MASK_FISCAL_ESCROW, 1_000 + u64::from(i), None);
                assert_eq!(v, ComplianceVerdict::Permitted, "false-positive collision at counterparty {i}");
            }
            let mut cp0 = [0u8; 32]; cp0[0..2].copy_from_slice(&1u16.to_le_bytes()); cp0[31] = 0xC5;
            assert_eq!(ledger.evaluate_and_record(&env, &pol, LeU128::from_u64(1), cp0, DOMAIN_MASK_FISCAL_ESCROW, 1_300, None), ComplianceVerdict::BlockedCounterpartyLimitExceeded);
            assert!(saw_wide_index);
        });
    }
}
