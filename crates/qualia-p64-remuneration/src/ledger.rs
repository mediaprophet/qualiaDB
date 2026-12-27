// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Two-phase finite recoupment ledger, replay protection, live invocation binding, and
//! pinned-attestation incremental host re-forge accounting.

use qualia_thermodynamics::{
    compute_base_resource_floor_units, compute_microledger_id, verify_resource_floor,
    EnergySourceClass, TransactionMicroLedger,
};
use qualia_vault::{ct_eq_32, LeU128};

use crate::{
    issuer_pk_digest_of, ComputeWeightTier, ContributionPoolWeights, ReforgeAttestationBundle,
    RemunerationError, RECEIPT_FLAG_CAP_STRADDLED,
};

/// Finite recoupment phase enforcing automatic sunset into commons maintenance.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum RecoupmentPhase {
    ActiveRecoupment = 1,
    CommonsMaintenance = 2,
}

impl RecoupmentPhase {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::ActiveRecoupment),
            2 => Some(Self::CommonsMaintenance),
            _ => None,
        }
    }
}

/// Configuration for initializing a [`CartridgeRecoupmentLedger`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CartridgeLedgerConfig {
    pub cartridge_sha256: [u8; 32],
    pub initial_host_backbone_sha256: [u8; 32],
    pub pool_weights_bps: [u16; 4],
    pub host_tier: ComputeWeightTier,
    pub domain_ontology_qhash: u64,
    pub recoupment_cap_units: u64,
    pub thermodynamic_and_effort_floor_per_unit: LeU128,
    pub commons_maintenance_rate_per_unit: LeU128,
}

/// Replay-protection slot binding a commercial session digest to its last accepted nonce and epoch.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SessionNonceEntry {
    pub session_id: [u8; 32],
    pub last_nonce: u64,
    pub epoch: u64,
}

impl SessionNonceEntry {
    const EMPTY: Self = Self { session_id: [0u8; 32], last_nonce: 0, epoch: 0 };
}

/// Immutable audit record of an incremental host-backbone re-forge delta.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HostReforgeRecord {
    pub prev_host_backbone_sha256: [u8; 32],
    pub new_host_backbone_sha256: [u8; 32],
    pub energy_microledger_id: [u8; 32],
    pub reforge_energy_units: u64,
    pub validation_effort_units: u64,
    pub reforge_nonce: u64,
}

impl HostReforgeRecord {
    const EMPTY: Self = Self {
        prev_host_backbone_sha256: [0u8; 32],
        new_host_backbone_sha256: [0u8; 32],
        energy_microledger_id: [0u8; 32],
        reforge_energy_units: 0,
        validation_effort_units: 0,
        reforge_nonce: 0,
    };
}

/// Outcome returned after recording a commercial invocation in [`CartridgeRecoupmentLedger`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct InvocationAccountingResult {
    pub phase_before: RecoupmentPhase,
    pub phase_after: RecoupmentPhase,
    pub phase1_units: u64,
    pub phase2_units: u64,
    pub phase1_fee: LeU128,
    pub phase2_fee: LeU128,
    pub total_fee: LeU128,
    pub remaining_cap_units: u64,
    pub receipt_flags: u16,
}

/// Live invocation snapshot bound to `sign_invocation_receipt_from_ledger`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LastInvocationProof {
    pub session_id: [u8; 32],
    pub sequence_nonce: u64,
    pub u_p64: u64,
    pub u_q42: u64,
    pub accounting: InvocationAccountingResult,
}

#[inline]
const fn mul_leu128_u64(rate: LeU128, units: u64) -> Option<LeU128> {
    match rate.to_u128().checked_mul(units as u128) {
        Some(v) => Some(LeU128::from_u128(v)),
        None => None,
    }
}

/// Fixed-capacity `#![no_std]` cartridge recoupment ledger with zero heap allocation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CartridgeRecoupmentLedger<const MAX_SESSIONS: usize = 64, const MAX_REFORGES: usize = 16>
{
    cartridge_sha256: [u8; 32],
    current_host_backbone_sha256: [u8; 32],
    pool_weights_bps: [u16; 4],
    host_tier: ComputeWeightTier,
    domain_ontology_qhash: u64,
    active_epoch: u64,
    seen_backbones: [[u8; 32]; 8],
    seen_backbone_count: usize,
    recoupment_cap_units: u64,
    cumulative_recouped_units: u64,
    thermodynamic_and_effort_floor_per_unit: LeU128,
    commons_maintenance_rate_per_unit: LeU128,
    phase: RecoupmentPhase,
    sessions: [SessionNonceEntry; MAX_SESSIONS],
    session_count: usize,
    reforges: [HostReforgeRecord; MAX_REFORGES],
    reforge_count: usize,
    last_reforge_nonce: u64,
    last_invocation: Option<LastInvocationProof>,
}

impl<const MAX_SESSIONS: usize, const MAX_REFORGES: usize>
    CartridgeRecoupmentLedger<MAX_SESSIONS, MAX_REFORGES>
{
    /// Creates a new ledger in [`RecoupmentPhase::ActiveRecoupment`].
    pub fn new(config: CartridgeLedgerConfig) -> Result<Self, RemunerationError> {
        if config.cartridge_sha256 == [0u8; 32] { return Err(RemunerationError::InvalidCartridgeDigest); }
        if config.initial_host_backbone_sha256 == [0u8; 32] { return Err(RemunerationError::InvalidHostBackbone); }
        let _ = ContributionPoolWeights::new(
            u32::from(config.pool_weights_bps[0]), u32::from(config.pool_weights_bps[1]),
            u32::from(config.pool_weights_bps[2]), u32::from(config.pool_weights_bps[3]),
        )?;
        if config.domain_ontology_qhash == 0 { return Err(RemunerationError::OntologyMismatch); }
        if config.recoupment_cap_units == 0 { return Err(RemunerationError::ZeroRecoupmentCap); }
        if config.commons_maintenance_rate_per_unit.gt(config.thermodynamic_and_effort_floor_per_unit) {
            return Err(RemunerationError::MaintenanceRateExceedsFloor);
        }
        let mut seen_backbones = [[0u8; 32]; 8];
        seen_backbones[0] = config.initial_host_backbone_sha256;
        Ok(Self {
            cartridge_sha256: config.cartridge_sha256,
            current_host_backbone_sha256: config.initial_host_backbone_sha256,
            pool_weights_bps: config.pool_weights_bps,
            host_tier: config.host_tier,
            domain_ontology_qhash: config.domain_ontology_qhash,
            active_epoch: 0,
            seen_backbones,
            seen_backbone_count: 1,
            recoupment_cap_units: config.recoupment_cap_units,
            cumulative_recouped_units: 0,
            thermodynamic_and_effort_floor_per_unit: config.thermodynamic_and_effort_floor_per_unit,
            commons_maintenance_rate_per_unit: config.commons_maintenance_rate_per_unit,
            phase: RecoupmentPhase::ActiveRecoupment,
            sessions: [SessionNonceEntry::EMPTY; MAX_SESSIONS],
            session_count: 0,
            reforges: [HostReforgeRecord::EMPTY; MAX_REFORGES],
            reforge_count: 0,
            last_reforge_nonce: 0,
            last_invocation: None,
        })
    }

    #[inline] pub const fn cartridge_sha256(&self) -> &[u8; 32] { &self.cartridge_sha256 }
    #[inline] pub const fn current_host_backbone_sha256(&self) -> &[u8; 32] { &self.current_host_backbone_sha256 }
    #[inline] pub const fn pool_weights_bps(&self) -> [u16; 4] { self.pool_weights_bps }
    #[inline] pub const fn host_tier(&self) -> ComputeWeightTier { self.host_tier }
    #[inline] pub const fn domain_ontology_qhash(&self) -> u64 { self.domain_ontology_qhash }
    #[inline] pub const fn active_epoch(&self) -> u64 { self.active_epoch }
    #[inline] pub const fn seen_backbones(&self) -> &[[u8; 32]; 8] { &self.seen_backbones }
    #[inline] pub const fn seen_backbone_count(&self) -> usize { self.seen_backbone_count }
    #[inline] pub const fn recoupment_cap_units(&self) -> u64 { self.recoupment_cap_units }
    #[inline] pub const fn cumulative_recouped_units(&self) -> u64 { self.cumulative_recouped_units }
    #[inline] pub const fn phase(&self) -> RecoupmentPhase { self.phase }
    #[inline] pub fn reforge_history(&self) -> &[HostReforgeRecord] { &self.reforges[..self.reforge_count] }
    #[inline] pub const fn session_count(&self) -> usize { self.session_count }
    #[inline] pub const fn last_invocation(&self) -> Option<&LastInvocationProof> { self.last_invocation.as_ref() }

    /// Monotonically advances the active epoch, marking earlier session slots eligible for eviction.
    pub fn advance_epoch(&mut self, next_epoch: u64) -> Result<(), RemunerationError> {
        if next_epoch < self.active_epoch { return Err(RemunerationError::NonMonotonicEpoch); }
        self.active_epoch = next_epoch;
        Ok(())
    }

    pub fn session_nonce(&self, session_id: &[u8; 32]) -> Option<u64> {
        self.sessions[..self.session_count]
            .iter()
            .find(|e| ct_eq_32(&e.session_id, session_id))
            .map(|e| e.last_nonce)
    }

    #[inline]
    pub const fn remaining_cap_units(&self) -> u64 {
        match self.phase {
            RecoupmentPhase::ActiveRecoupment => self.recoupment_cap_units.saturating_sub(self.cumulative_recouped_units),
            RecoupmentPhase::CommonsMaintenance => 0,
        }
    }

    /// Meters a commercial invocation at `self.active_epoch`.
    pub fn record_commercial_invocation(
        &mut self,
        session_id: [u8; 32],
        sequence_nonce: u64,
        u_p64: u64,
        u_q42: u64,
        applied_phase1_rate_per_unit: LeU128,
    ) -> Result<InvocationAccountingResult, RemunerationError> {
        self.record_commercial_invocation_at_epoch(
            session_id, sequence_nonce, u_p64, u_q42, applied_phase1_rate_per_unit, self.active_epoch,
        )
    }

    /// Meters a commercial invocation atomically at `epoch`, evicting the oldest finalized epoch
    /// session slot when `MAX_SESSIONS` is full and failing closed on active same-epoch exhaustion.
    pub fn record_commercial_invocation_at_epoch(
        &mut self,
        session_id: [u8; 32],
        sequence_nonce: u64,
        u_p64: u64,
        u_q42: u64,
        applied_phase1_rate_per_unit: LeU128,
        epoch: u64,
    ) -> Result<InvocationAccountingResult, RemunerationError> {
        if sequence_nonce == 0 { return Err(RemunerationError::ZeroNonce); }
        if epoch < self.active_epoch { return Err(RemunerationError::NonMonotonicEpoch); }
        let phase_before = self.phase;
        if phase_before == RecoupmentPhase::ActiveRecoupment
            && !applied_phase1_rate_per_unit.ge(self.thermodynamic_and_effort_floor_per_unit)
        {
            return Err(RemunerationError::BelowThermodynamicFloor {
                agreed: applied_phase1_rate_per_unit,
                floor: self.thermodynamic_and_effort_floor_per_unit,
            });
        }
        let session_idx = self.sessions[..self.session_count]
            .iter()
            .position(|entry| ct_eq_32(&entry.session_id, &session_id));
        let mut evict_idx = None;
        if let Some(idx) = session_idx {
            let prev = self.sessions[idx].last_nonce;
            if sequence_nonce <= prev {
                return Err(RemunerationError::NonMonotonicSessionNonce { prev, next: sequence_nonce });
            }
        } else if self.session_count >= MAX_SESSIONS {
            evict_idx = self.sessions[..self.session_count]
                .iter()
                .enumerate()
                .filter(|(_, e)| e.epoch < epoch)
                .min_by_key(|(idx, e)| (e.epoch, *idx))
                .map(|(idx, _)| idx);
            if evict_idx.is_none() { return Err(RemunerationError::SessionCapacityFull); }
        }

        let total_units = u_p64.checked_add(u_q42).ok_or(RemunerationError::ArithmeticOverflow)?;
        let (phase1_units, phase2_units, phase1_fee, phase2_fee, next_recouped, phase_after) =
            match phase_before {
                RecoupmentPhase::ActiveRecoupment => {
                    let p1 = total_units.min(self.remaining_cap_units());
                    let p2 = total_units - p1;
                    let f1 = mul_leu128_u64(applied_phase1_rate_per_unit, p1).ok_or(RemunerationError::ArithmeticOverflow)?;
                    let f2 = mul_leu128_u64(self.commons_maintenance_rate_per_unit, p2).ok_or(RemunerationError::ArithmeticOverflow)?;
                    let recouped = self.cumulative_recouped_units.checked_add(p1).ok_or(RemunerationError::ArithmeticOverflow)?;
                    let next_phase = if recouped >= self.recoupment_cap_units { RecoupmentPhase::CommonsMaintenance } else { RecoupmentPhase::ActiveRecoupment };
                    (p1, p2, f1, f2, recouped, next_phase)
                }
                RecoupmentPhase::CommonsMaintenance => {
                    let f2 = mul_leu128_u64(self.commons_maintenance_rate_per_unit, total_units).ok_or(RemunerationError::ArithmeticOverflow)?;
                    (0, total_units, LeU128::ZERO, f2, self.cumulative_recouped_units, RecoupmentPhase::CommonsMaintenance)
                }
            };
        let total_fee = phase1_fee.checked_add(phase2_fee).ok_or(RemunerationError::ArithmeticOverflow)?;

        self.active_epoch = epoch;
        match (session_idx, evict_idx) {
            (Some(idx), _) => self.sessions[idx] = SessionNonceEntry { session_id, last_nonce: sequence_nonce, epoch },
            (None, Some(idx)) => self.sessions[idx] = SessionNonceEntry { session_id, last_nonce: sequence_nonce, epoch },
            (None, None) => {
                self.sessions[self.session_count] = SessionNonceEntry { session_id, last_nonce: sequence_nonce, epoch };
                self.session_count += 1;
            }
        }
        self.cumulative_recouped_units = next_recouped;
        self.phase = phase_after;
        let receipt_flags = if phase1_units > 0 && phase2_units > 0 { RECEIPT_FLAG_CAP_STRADDLED } else { 0 };
        let accounting = InvocationAccountingResult {
            phase_before, phase_after, phase1_units, phase2_units, phase1_fee, phase2_fee,
            total_fee, remaining_cap_units: self.remaining_cap_units(), receipt_flags,
        };
        self.last_invocation = Some(LastInvocationProof { session_id, sequence_nonce, u_p64, u_q42, accounting });
        Ok(accounting)
    }

    /// Adds only the verified incremental host re-forge delta (`reforge_energy + validation_effort`)
    /// after verifying BOTH pinned `ML-DSA-65` metering-authority energy AND validation-effort
    /// attestations bound to `(cartridge_sha256, new_host_backbone_sha256)`.
    pub fn apply_host_reforge_delta(
        &mut self,
        new_host_backbone_sha256: [u8; 32],
        reforge_energy_units: u64,
        validation_effort_units: u64,
        reforge_nonce: u64,
        energy_receipt: &TransactionMicroLedger,
        attestations: &ReforgeAttestationBundle<'_>,
    ) -> Result<HostReforgeRecord, RemunerationError> {
        if new_host_backbone_sha256 == [0u8; 32] { return Err(RemunerationError::InvalidHostBackbone); }
        if ct_eq_32(&new_host_backbone_sha256, &self.current_host_backbone_sha256) {
            return Err(RemunerationError::SameHostBackbone);
        }
        let reused_seen = self.seen_backbones[..self.seen_backbone_count.min(8)]
            .iter()
            .any(|b| ct_eq_32(b, &new_host_backbone_sha256));
        let reused_history = self.reforges[..self.reforge_count].iter().any(|r| {
            ct_eq_32(&r.prev_host_backbone_sha256, &new_host_backbone_sha256)
                || ct_eq_32(&r.new_host_backbone_sha256, &new_host_backbone_sha256)
        });
        if reused_seen || reused_history { return Err(RemunerationError::HostBackboneReused); }
        if reforge_nonce == 0 { return Err(RemunerationError::ZeroNonce); }
        if self.reforge_count > 0 && reforge_nonce <= self.last_reforge_nonce {
            return Err(RemunerationError::NonMonotonicReforgeNonce { prev: self.last_reforge_nonce, next: reforge_nonce });
        }
        if self.reforge_count >= MAX_REFORGES { return Err(RemunerationError::ReforgeCapacityFull); }
        if validation_effort_units == 0 { return Err(RemunerationError::InvalidValidationAttestation); }
        let meter_pk = issuer_pk_digest_of(attestations.metering_authority_vk);
        let validator_pk = issuer_pk_digest_of(attestations.validator_vk);
        if ct_eq_32(&meter_pk, &validator_pk) {
            return Err(RemunerationError::ValidatorEqualsMeteringAuthority);
        }
        if energy_receipt.domain_ontology_qhash == 0
            || energy_receipt.domain_ontology_qhash != self.domain_ontology_qhash
        {
            return Err(RemunerationError::OntologyMismatch);
        }
        let Some(source_class) = EnergySourceClass::from_u8(energy_receipt.energy_source_class) else {
            return Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt);
        };
        let Ok(expected_floor) = compute_base_resource_floor_units(
            energy_receipt.expended_millijoules, energy_receipt.exergy_recovered_bps, source_class, 0, 0,
        ) else {
            return Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt);
        };
        let receipt_floor = energy_receipt.base_resource_floor_units.to_u128();
        if reforge_energy_units == 0
            || receipt_floor == 0
            || receipt_floor != expected_floor
            || (reforge_energy_units as u128) != receipt_floor
            || energy_receipt.expended_millijoules == 0
            || energy_receipt.granular_cert_blake3 == [0u8; 32]
            || !ct_eq_32(&energy_receipt.microledger_id, &compute_microledger_id(energy_receipt))
            || verify_resource_floor(energy_receipt, reforge_energy_units as u128).is_err()
            || self.reforges[..self.reforge_count].iter().any(|r| ct_eq_32(&r.energy_microledger_id, &energy_receipt.microledger_id))
        {
            return Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt);
        }

        attestations.energy_attestation.verify_pinned(
            &self.cartridge_sha256, &new_host_backbone_sha256, &energy_receipt.microledger_id,
            reforge_energy_units, attestations.metering_authority_vk, attestations.pinned_metering_pk_digests,
        )?;
        attestations.validation_attestation.verify_pinned(
            &self.cartridge_sha256, &new_host_backbone_sha256, &energy_receipt.microledger_id,
            reforge_nonce, validation_effort_units, attestations.validator_vk, attestations.pinned_validator_pk_digests,
        )?;

        let delta = reforge_energy_units.checked_add(validation_effort_units).ok_or(RemunerationError::ArithmeticOverflow)?;
        let new_cap = self.recoupment_cap_units.checked_add(delta).ok_or(RemunerationError::ArithmeticOverflow)?;
        let record = HostReforgeRecord {
            prev_host_backbone_sha256: self.current_host_backbone_sha256,
            new_host_backbone_sha256,
            energy_microledger_id: energy_receipt.microledger_id,
            reforge_energy_units, validation_effort_units, reforge_nonce,
        };
        if self.seen_backbone_count < 8 {
            self.seen_backbones[self.seen_backbone_count] = new_host_backbone_sha256;
            self.seen_backbone_count += 1;
        } else {
            self.seen_backbones.copy_within(1..8, 0);
            self.seen_backbones[7] = new_host_backbone_sha256;
        }
        self.current_host_backbone_sha256 = new_host_backbone_sha256;
        self.recoupment_cap_units = new_cap;
        self.phase = RecoupmentPhase::ActiveRecoupment;
        self.reforges[self.reforge_count] = record;
        self.reforge_count += 1;
        self.last_reforge_nonce = reforge_nonce;
        Ok(record)
    }
}

#[cfg(test)]
#[path = "ledger_tests.rs"]
mod tests;

#[cfg(test)]
mod remediation_tests {
    use super::*;
    use crate::{
        evaluate_agent_obligation, evaluate_agent_obligation_with_nonce,
        sign_invocation_receipt_from_ledger, to_settlement_tax_plan_verified,
        P64AgentObligationClass, SignedReforgeEnergyAttestation, SignedValidationEffortAttestation,
    };
    use qualia_license::{BlindedHumanitarianCredential, LicenseCallerClass};
    use qualia_tax::DoubleTaxAgreementRate;
    use qualia_thermodynamics::MILLIJOULES_PER_KWH;
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    #[test]
    fn remediation_nonce_binding_charter_duties_pingpong_and_eviction() {
        let seed = VaultMasterSeed::from_bytes([0x61; 32]);
        let (m_sk, m_vk) = seed.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"meter");
        let (v_sk, v_vk) = seed.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 2, b"val");
        let (m_pin, v_pin) = (issuer_pk_digest_of(&m_vk), issuer_pk_digest_of(&v_vk));
        assert_eq!(BlindedHumanitarianCredential::sign(LicenseCallerClass::NaturalPerson, [0; 32], 1, 200, [1; 32], &m_sk), Err(qualia_license::LicenseError::ZeroSubjectCommitment));
        let cred = BlindedHumanitarianCredential::sign(LicenseCallerClass::NaturalPerson, [9; 32], 1, 200, [1; 32], &m_sk).unwrap();
        let mut zero_subj = cred;
        zero_subj.subject_commitment = [0; 32];
        assert_eq!(evaluate_agent_obligation(P64AgentObligationClass::NaturalPerson, Some(&zero_subj), &[m_pin], 100, LeU128::from_u64(50)), Err(RemunerationError::InvalidExemptCredential));
        assert_eq!(evaluate_agent_obligation_with_nonce(P64AgentObligationClass::NaturalPerson, Some(&cred), &[0; 32], &[2; 32], &[m_pin], 100, LeU128::ZERO), Err(RemunerationError::ZeroNonce));
        assert_eq!(evaluate_agent_obligation_with_nonce(P64AgentObligationClass::NaturalPerson, Some(&cred), &[1; 32], &[0; 32], &[m_pin], 100, LeU128::ZERO), Err(RemunerationError::InvalidExemptCredential));
        let (_, b1) = evaluate_agent_obligation_with_nonce(P64AgentObligationClass::NaturalPerson, Some(&cred), &[1; 32], &[2; 32], &[m_pin], 100, LeU128::ZERO).unwrap();
        let (_, b2) = evaluate_agent_obligation_with_nonce(P64AgentObligationClass::NaturalPerson, Some(&cred), &[3; 32], &[2; 32], &[m_pin], 100, LeU128::ZERO).unwrap();
        assert_ne!(b1, b2);
        let (cart, a, b, ont) = ([0xC1; 32], [0xA1; 32], [0xB1; 32], 0x55AA_1234u64);
        let mut ledger = CartridgeRecoupmentLedger::<2, 4>::new(CartridgeLedgerConfig {
            cartridge_sha256: cart, initial_host_backbone_sha256: a, pool_weights_bps: [4_000, 2_000, 1_500, 2_500],
            host_tier: ComputeWeightTier::Mid4b12b, domain_ontology_qhash: ont, recoupment_cap_units: 1_000,
            thermodynamic_and_effort_floor_per_unit: LeU128::from_u64(10), commons_maintenance_rate_per_unit: LeU128::from_u64(1),
        }).unwrap();
        let acct = ledger.record_commercial_invocation_at_epoch([1; 32], 1, 10, 0, LeU128::from_u64(10), 10).unwrap();
        let bad_w = ContributionPoolWeights::new(5_000, 2_000, 1_500, 1_500).unwrap();
        assert_eq!(sign_invocation_receipt_from_ledger(&ledger, &acct, &bad_w, [1; 32], 10, 0, 10, ComputeWeightTier::Mid4b12b, &m_sk), Err(RemunerationError::CharterMismatch));
        let ok_w = ContributionPoolWeights::new(4_000, 2_000, 1_500, 2_500).unwrap();
        assert_eq!(sign_invocation_receipt_from_ledger(&ledger, &acct, &ok_w, [1; 32], 10, 0, 10, ComputeWeightTier::Compact08b2b, &m_sk), Err(RemunerationError::CharterMismatch));
        let rcpt = sign_invocation_receipt_from_ledger(&ledger, &acct, &ok_w, [1; 32], 10, 0, 10, ComputeWeightTier::Mid4b12b, &m_sk).unwrap();
        let dta = DoubleTaxAgreementRate { source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1_000, non_royalty_rwt_bps: 0, indirect_tax_b2c_bps: 1_000, has_treaty: true };
        assert_eq!(to_settlement_tax_plan_verified(&rcpt, &m_vk, &[], &dta, false), Err(RemunerationError::UntrustedReceiptIssuer));
        assert!(to_settlement_tax_plan_verified(&rcpt, &m_vk, &[m_pin], &dta, false).is_ok());
        ledger.record_commercial_invocation_at_epoch([2; 32], 1, 10, 0, LeU128::from_u64(10), 10).unwrap();
        assert_eq!(ledger.record_commercial_invocation_at_epoch([3; 32], 1, 10, 0, LeU128::from_u64(10), 10), Err(RemunerationError::SessionCapacityFull));
        ledger.record_commercial_invocation_at_epoch([3; 32], 1, 10, 0, LeU128::from_u64(10), 11).unwrap();
        assert!((ledger.session_nonce(&[1; 32]).is_none()) && ledger.session_nonce(&[3; 32]) == Some(1));
        let mj = 10 * MILLIJOULES_PER_KWH;
        let floor = compute_base_resource_floor_units(mj, 6_500, EnergySourceClass::TimeMatchedGridRenewable, 0, 0).unwrap();
        let mut er = TransactionMicroLedger {
            microledger_id: [0; 32], parent_accumulator_root: [1; 32], expended_millijoules: mj, exergy_recovered_bps: 6_500,
            energy_source_class: EnergySourceClass::TimeMatchedGridRenewable as u8, facet_status_mask: 0, coarse_bioregion_cb_usri: 1,
            base_resource_floor_units: LeU128::from_u128(floor), nominal_utility_units: LeU128::from_u128(floor),
            domain_ontology_qhash: ont, granular_cert_blake3: [0xE1; 32], attestation_epoch_tai64n: 10,
        };
        er.microledger_id = compute_microledger_id(&er);
        let e_att = SignedReforgeEnergyAttestation::sign(cart, b, er.microledger_id, floor as u64, &m_sk).unwrap();
        assert_eq!(SignedValidationEffortAttestation::sign(cart, b, er.microledger_id, 1, 0, &v_sk), Err(RemunerationError::InvalidValidationAttestation));
        let v_att = SignedValidationEffortAttestation::sign(cart, b, er.microledger_id, 1, 50, &v_sk).unwrap();
        let (m_pins, v_pins) = ([m_pin], [v_pin]);
        let same_role = ReforgeAttestationBundle { energy_attestation: &e_att, metering_authority_vk: &m_vk, pinned_metering_pk_digests: &m_pins, validation_attestation: &v_att, validator_vk: &m_vk, pinned_validator_pk_digests: &m_pins };
        assert_eq!(ledger.apply_host_reforge_delta(b, floor as u64, 50, 1, &er, &same_role), Err(RemunerationError::ValidatorEqualsMeteringAuthority));
        let ok_bundle = ReforgeAttestationBundle { energy_attestation: &e_att, metering_authority_vk: &m_vk, pinned_metering_pk_digests: &m_pins, validation_attestation: &v_att, validator_vk: &v_vk, pinned_validator_pk_digests: &v_pins };
        let mut bad_ont = er; bad_ont.domain_ontology_qhash = ont + 1; bad_ont.microledger_id = compute_microledger_id(&bad_ont);
        assert_eq!(ledger.apply_host_reforge_delta(b, floor as u64, 50, 1, &bad_ont, &ok_bundle), Err(RemunerationError::OntologyMismatch));
        ledger.apply_host_reforge_delta(b, floor as u64, 50, 1, &er, &ok_bundle).unwrap();
        assert_eq!(ledger.apply_host_reforge_delta(a, floor as u64, 50, 2, &er, &ok_bundle), Err(RemunerationError::HostBackboneReused));
    }
}
