// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` humanitarian ICT license gate, pinned `ML-DSA-65` credentials, and finite recoupment.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

use core::mem::{align_of, offset_of, size_of};
use k256::schnorr::VerifyingKey as SchnorrVerifyingKey;
use ml_dsa::{EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature, VerifyingKey as MlDsaVerifyingKey};
use qualia_juris::EntityClass;
use qualia_vault::{
    compute_70_20_10_split_u128, ct_eq_32, decode_mldsa65_vk, encode_mldsa65_vk,
    verify_hybrid_voucher, HybridChannelVoucher, LeU128, ScopedVelocityEnvelope,
    DOMAIN_MASK_SOFTWARE_METERING, M31_PRIME, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

pub const CREDENTIAL_MLDSA_CTX: &[u8] = b"qualia-license/blinded-humanitarian-cred/v1";
pub const HEALTH_COMMONS_MAX_PHARMA_FEE_BPS: u32 = 500;
pub const SPLIT_PRIMARY_OR_WET_LAB_BPS: u32 = 7_000;
pub const SPLIT_CORE_OR_UPSTREAM_SOLVER_BPS: u32 = 2_000;
pub const SPLIT_COOP_OR_HEALTH_RESERVE_BPS: u32 = 1_000;
pub const MAX_TRACKED_VERTICES: usize = 64;
pub const MAX_TRACKED_CHANNELS: usize = 64;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum LicenseCallerClass {
    NaturalPerson = 0x01,
    ProtectedHumanitarianSubject = 0x02,
    HumanitarianCommons = 0x03,
    CommercialEntity = 0x04,
    AutomatedAgent = 0x05,
}

impl LicenseCallerClass {
    #[inline]
    pub const fn is_zero_cost_exempt(self) -> bool {
        matches!(self, Self::NaturalPerson | Self::ProtectedHumanitarianSubject | Self::HumanitarianCommons)
    }

    #[inline]
    pub const fn to_juris_entity_class(self) -> EntityClass {
        match self {
            Self::NaturalPerson | Self::ProtectedHumanitarianSubject => EntityClass::NaturalPerson,
            Self::HumanitarianCommons => EntityClass::PersonaFictaFiduciary,
            Self::CommercialEntity => EntityClass::PersonaFictaCommercial,
            Self::AutomatedAgent => EntityClass::AutomatedAgent,
        }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum LicenseProfile { StandardFiniteRecoupment = 0x01, HealthCommonsOpenMedicine = 0x02 }

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum RuntimeLicensePhase { ActiveCostRecovery = 0x01, RecoupedCommonsMaintenance = 0x02 }

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum LicenseGateOutcome {
    PermittedZeroCostOffline = 0x01,
    PermittedActiveMetering = 0x02,
    PermittedRecoupedCommons = 0x03,
    DeniedUntrustedOrInvalidCredential = 0x10,
    DeniedExpiredCredential = 0x11,
    DeniedMissingCommercialEnvelope = 0x12,
    DeniedEnvelopeScopeOrExpiry = 0x13,
    DeniedInvalidVoucher = 0x14,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LicenseError {
    UntrustedCredentialIssuer, InvalidCredentialKey, InvalidCredentialSignature, ExpiredCredential,
    InvalidCallerClassForCredential, InvalidVertexId, DuplicateVertexId, NonMonotonicSequenceNonce,
    ReplayTrackerCapacityFull, ArtifactMismatch, ArithmeticOverflow, ExcessivePharmaFeeBps,
    ZeroRecoupmentCap, PerpetualFeesProhibited,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BlindedHumanitarianCredential {
    pub caller_class: LicenseCallerClass,
    pub subject_commitment: [u8; 32],
    pub issued_epoch: u64,
    pub expiry_epoch: u64,
    pub blinding_salt: [u8; 32],
    pub issuer_pk: [u8; ML_DSA_65_PK_LEN],
    pub signature: [u8; ML_DSA_65_SIG_LEN],
}

impl BlindedHumanitarianCredential {
    #[inline]
    pub fn issuer_pk_digest(&self) -> [u8; 32] {
        *blake3::hash(&self.issuer_pk).as_bytes()
    }

    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-license/cred-digest/v1\0");
        for bytes in [&[self.caller_class as u8][..], &self.subject_commitment, &self.issued_epoch.to_le_bytes(), &self.expiry_epoch.to_le_bytes(), &self.blinding_salt, &self.issuer_pk] { h.update(bytes); }
        *h.finalize().as_bytes()
    }

    pub fn sign(
        caller_class: LicenseCallerClass,
        subject_commitment: [u8; 32],
        issued_epoch: u64,
        expiry_epoch: u64,
        blinding_salt: [u8; 32],
        issuer_sk: &ExpandedSigningKey<MlDsa65>,
    ) -> Result<Self, LicenseError> {
        if !caller_class.is_zero_cost_exempt() {
            return Err(LicenseError::InvalidCallerClassForCredential);
        }
        let mut cred = Self {
            caller_class, subject_commitment, issued_epoch, expiry_epoch, blinding_salt,
            issuer_pk: encode_mldsa65_vk(&issuer_sk.verifying_key()),
            signature: [0u8; ML_DSA_65_SIG_LEN],
        };
        let digest = cred.signing_digest();
        let sig = issuer_sk.sign_deterministic(&digest, CREDENTIAL_MLDSA_CTX).map_err(|_| LicenseError::InvalidCredentialSignature)?;
        cred.signature.copy_from_slice(sig.encode().as_slice());
        Ok(cred)
    }

    pub fn verify(&self, now_epoch: u64) -> Result<(), LicenseError> {
        if !self.caller_class.is_zero_cost_exempt() { return Err(LicenseError::InvalidCallerClassForCredential); }
        if now_epoch < self.issued_epoch || now_epoch > self.expiry_epoch { return Err(LicenseError::ExpiredCredential); }
        let vk = decode_mldsa65_vk(&self.issuer_pk).map_err(|_| LicenseError::InvalidCredentialKey)?;
        let enc_sig = EncodedSignature::<MlDsa65>::try_from(self.signature.as_slice()).map_err(|_| LicenseError::InvalidCredentialSignature)?;
        let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig).ok_or(LicenseError::InvalidCredentialSignature)?;
        if !vk.verify_with_context(&self.signing_digest(), CREDENTIAL_MLDSA_CTX, &sig) { return Err(LicenseError::InvalidCredentialSignature); }
        Ok(())
    }

    pub fn verify_pinned(&self, now_epoch: u64, trusted_issuer_pk_digests: &[[u8; 32]]) -> Result<(), LicenseError> {
        let pk_digest = self.issuer_pk_digest();
        let mut trusted = false;
        for pinned in trusted_issuer_pk_digests { trusted |= ct_eq_32(&pk_digest, pinned); }
        if !trusted { return Err(LicenseError::UntrustedCredentialIssuer); }
        self.verify(now_epoch)
    }
}

#[derive(Copy, Clone, Debug)]
pub struct LicenseGateRequest<'a> {
    pub artifact_merkle_root: [u8; 32],
    pub caller_class: LicenseCallerClass,
    pub profile: LicenseProfile,
    pub current_phase: RuntimeLicensePhase,
    pub now_epoch: u64,
    pub requested_units: LeU128,
    pub remaining_cap_units: LeU128,
    pub credential: Option<&'a BlindedHumanitarianCredential>,
    pub trusted_issuer_pk_digests: &'a [[u8; 32]],
    pub velocity_envelope: Option<&'a ScopedVelocityEnvelope>,
    pub channel_voucher: Option<&'a HybridChannelVoucher>,
}

/// 72-byte zero-copy license gate decision (`align(8)` across x86_64, aarch64, wasm32).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LicenseGateDecision {
    pub artifact_merkle_root: [u8; 32],
    pub metered_units_due: LeU128,
    pub remaining_cap_units: LeU128,
    pub outcome: u8,
    pub caller_class: u8,
    pub profile: u8,
    pub runtime_phase: u8,
    pub zero_cost_unlocked: u8,
    pub _reserved_pad: [u8; 3],
}

fn gate_decision(
    req: &LicenseGateRequest<'_>, outcome: LicenseGateOutcome, metered_units_due: LeU128,
    remaining_cap_units: LeU128, runtime_phase: RuntimeLicensePhase, zero_cost_unlocked: bool,
) -> LicenseGateDecision {
    LicenseGateDecision {
        artifact_merkle_root: req.artifact_merkle_root, metered_units_due, remaining_cap_units,
        outcome: outcome as u8, caller_class: req.caller_class as u8, profile: req.profile as u8,
        runtime_phase: runtime_phase as u8, zero_cost_unlocked: u8::from(zero_cost_unlocked), _reserved_pad: [0u8; 3],
    }
}

/// Structural license gate helper (checks voucher layout/binding without verifying signatures).
/// For cryptographically verified commercial unlocks, use [`evaluate_license_gate_verified`].
pub fn evaluate_license_gate(req: &LicenseGateRequest<'_>) -> LicenseGateDecision {
    if req.current_phase == RuntimeLicensePhase::RecoupedCommonsMaintenance || req.remaining_cap_units == LeU128::ZERO {
        return gate_decision(req, LicenseGateOutcome::PermittedRecoupedCommons, LeU128::ZERO, LeU128::ZERO, RuntimeLicensePhase::RecoupedCommonsMaintenance, true);
    }
    if req.caller_class.is_zero_cost_exempt() {
        let Some(cred) = req.credential else {
            return gate_decision(req, LicenseGateOutcome::DeniedUntrustedOrInvalidCredential, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
        };
        if cred.caller_class != req.caller_class {
            return gate_decision(req, LicenseGateOutcome::DeniedUntrustedOrInvalidCredential, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
        }
        return match cred.verify_pinned(req.now_epoch, req.trusted_issuer_pk_digests) {
            Ok(()) => gate_decision(req, LicenseGateOutcome::PermittedZeroCostOffline, LeU128::ZERO, req.remaining_cap_units, req.current_phase, true),
            Err(LicenseError::ExpiredCredential) => gate_decision(req, LicenseGateOutcome::DeniedExpiredCredential, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false),
            Err(_) => gate_decision(req, LicenseGateOutcome::DeniedUntrustedOrInvalidCredential, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false),
        };
    }
    let Some(env) = req.velocity_envelope else {
        return gate_decision(req, LicenseGateOutcome::DeniedMissingCommercialEnvelope, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    };
    if !env.is_active_at(req.now_epoch) || !env.is_domain_allowed(DOMAIN_MASK_SOFTWARE_METERING) || !env.max_units_per_24h.ge(req.requested_units) {
        return gate_decision(req, LicenseGateOutcome::DeniedEnvelopeScopeOrExpiry, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    }
    let Some(voucher) = req.channel_voucher else {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidVoucher, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    };
    let policy_match = ct_eq_32(&voucher.envelope_or_policy_hash, &env.envelope_id) || ct_eq_32(&voucher.envelope_or_policy_hash, &req.artifact_merkle_root);
    if voucher._trailing_padding != [0u8; 3] || voucher.rln_y_m31() >= M31_PRIME || !policy_match || !voucher.cumulative_units.ge(req.requested_units) {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidVoucher, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    }
    let due = if req.requested_units.gt(req.remaining_cap_units) { req.remaining_cap_units } else { req.requested_units };
    let rem = req.remaining_cap_units.saturating_sub(due);
    let next_phase = if rem == LeU128::ZERO { RuntimeLicensePhase::RecoupedCommonsMaintenance } else { RuntimeLicensePhase::ActiveCostRecovery };
    gate_decision(req, LicenseGateOutcome::PermittedActiveMetering, due, rem, next_phase, false)
}

/// Verified license gate invoking `qualia_vault::verify_hybrid_voucher` for commercial unlocks.
pub fn evaluate_license_gate_verified(
    req: &LicenseGateRequest<'_>,
    schnorr_vk: Option<&SchnorrVerifyingKey>,
    mldsa_vk: Option<&MlDsaVerifyingKey<MlDsa65>>,
) -> LicenseGateDecision {
    let dec = evaluate_license_gate(req);
    if dec.outcome != LicenseGateOutcome::PermittedActiveMetering as u8 { return dec; }
    let (Some(voucher), Some(s_vk), Some(m_vk)) = (req.channel_voucher, schnorr_vk, mldsa_vk) else {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidVoucher, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    };
    if verify_hybrid_voucher(voucher, s_vk, m_vk).is_err() {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidVoucher, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    }
    dec
}

/// 64-byte deterministic 70/20/10 recoupment distribution (`align(8)`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RecoupmentSplit {
    pub gross_units: LeU128,
    pub primary_or_wet_lab_units: LeU128,
    pub core_deps_or_upstream_solver_units: LeU128,
    pub coop_or_community_health_reserve_units: LeU128,
}

#[inline]
pub fn compute_recoupment_splits(gross_units: LeU128) -> Result<RecoupmentSplit, LicenseError> {
    let (primary, core, coop) = compute_70_20_10_split_u128(gross_units).ok_or(LicenseError::ArithmeticOverflow)?;
    Ok(RecoupmentSplit { gross_units, primary_or_wet_lab_units: primary, core_deps_or_upstream_solver_units: core, coop_or_community_health_reserve_units: coop })
}

pub fn compute_health_commons_pharma_fee(gross_pharma_proceeds: LeU128, fee_bps: u32) -> Result<RecoupmentSplit, LicenseError> {
    if fee_bps > HEALTH_COMMONS_MAX_PHARMA_FEE_BPS { return Err(LicenseError::ExcessivePharmaFeeBps); }
    compute_recoupment_splits(gross_pharma_proceeds.mul_bps_round_half_up(fee_bps).ok_or(LicenseError::ArithmeticOverflow)?)
}

/// 96-byte finite recoupment ceiling descriptor (`align(8)`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RecoupmentCap {
    pub artifact_merkle_root: [u8; 32],
    pub policy_digest: [u8; 32],
    pub cap_micro_units: LeU128,
    pub max_pharma_fee_bps: u32,
    pub profile: u8,
    pub perpetual_fees_prohibited: u8,
    pub _reserved_pad: [u8; 10],
}

/// 160-byte `qualia-snow` recoupment flush vertex (`align(8)`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RecoupmentDeltaVertex {
    pub vertex_id: [u8; 32],
    pub artifact_merkle_root: [u8; 32],
    pub channel_id: [u8; 32],
    pub voucher_digest: [u8; 32],
    pub delta_micro_units: LeU128,
    pub sequence_nonce: u64,
    pub epoch: u64,
}

impl RecoupmentDeltaVertex {
    pub fn compute_vertex_id(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-license/recoupment-delta-vertex/v1\0");
        for bytes in [&self.artifact_merkle_root[..], &self.channel_id, &self.voucher_digest, &self.delta_micro_units.0, &self.sequence_nonce.to_le_bytes(), &self.epoch.to_le_bytes()] { h.update(bytes); }
        *h.finalize().as_bytes()
    }

    pub fn new(artifact_merkle_root: [u8; 32], channel_id: [u8; 32], voucher_digest: [u8; 32], delta_micro_units: LeU128, sequence_nonce: u64, epoch: u64) -> Self {
        let mut v = Self { vertex_id: [0u8; 32], artifact_merkle_root, channel_id, voucher_digest, delta_micro_units, sequence_nonce, epoch };
        v.vertex_id = v.compute_vertex_id();
        v
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RecoupmentTracker {
    pub cap: RecoupmentCap,
    pub cumulative_recouped: LeU128,
    pub phase: RuntimeLicensePhase,
    pub accepted_vertices: u64,
    pub threshold_certificate_digest: [u8; 32],
    pub seen_vertex_ids: [[u8; 32]; MAX_TRACKED_VERTICES],
    pub seen_vertex_count: usize,
    pub channel_nonces: [([u8; 32], u64); MAX_TRACKED_CHANNELS],
    pub channel_nonce_count: usize,
}

impl RecoupmentTracker {
    pub fn new(cap: RecoupmentCap) -> Result<Self, LicenseError> {
        if !cap.cap_micro_units.gt(LeU128::ZERO) { return Err(LicenseError::ZeroRecoupmentCap); }
        if cap.perpetual_fees_prohibited != 1 { return Err(LicenseError::PerpetualFeesProhibited); }
        if cap.profile == LicenseProfile::HealthCommonsOpenMedicine as u8 && cap.max_pharma_fee_bps > HEALTH_COMMONS_MAX_PHARMA_FEE_BPS {
            return Err(LicenseError::ExcessivePharmaFeeBps);
        }
        Ok(Self {
            cap, cumulative_recouped: LeU128::ZERO, phase: RuntimeLicensePhase::ActiveCostRecovery,
            accepted_vertices: 0, threshold_certificate_digest: [0u8; 32],
            seen_vertex_ids: [[0u8; 32]; MAX_TRACKED_VERTICES], seen_vertex_count: 0,
            channel_nonces: [([0u8; 32], 0u64); MAX_TRACKED_CHANNELS], channel_nonce_count: 0,
        })
    }

    #[inline]
    pub fn remaining_cap_units(&self) -> LeU128 {
        if self.phase == RuntimeLicensePhase::RecoupedCommonsMaintenance { LeU128::ZERO } else { self.cap.cap_micro_units.saturating_sub(self.cumulative_recouped) }
    }

    pub fn submit_delta_vertex(&mut self, vertex: &RecoupmentDeltaVertex) -> Result<RuntimeLicensePhase, LicenseError> {
        if !ct_eq_32(&vertex.artifact_merkle_root, &self.cap.artifact_merkle_root) { return Err(LicenseError::ArtifactMismatch); }
        if !ct_eq_32(&vertex.vertex_id, &vertex.compute_vertex_id()) { return Err(LicenseError::InvalidVertexId); }
        if self.seen_vertex_ids[..self.seen_vertex_count].iter().any(|seen| ct_eq_32(seen, &vertex.vertex_id)) {
            return Err(LicenseError::DuplicateVertexId);
        }
        let ch_idx = self.channel_nonces[..self.channel_nonce_count].iter().position(|(ch, _)| ct_eq_32(ch, &vertex.channel_id));
        if let Some(idx) = ch_idx {
            if vertex.sequence_nonce <= self.channel_nonces[idx].1 { return Err(LicenseError::NonMonotonicSequenceNonce); }
        }
        if self.phase == RuntimeLicensePhase::RecoupedCommonsMaintenance { return Ok(RuntimeLicensePhase::RecoupedCommonsMaintenance); }
        if self.seen_vertex_count >= MAX_TRACKED_VERTICES || (ch_idx.is_none() && self.channel_nonce_count >= MAX_TRACKED_CHANNELS) {
            return Err(LicenseError::ReplayTrackerCapacityFull);
        }
        let next_total = self.cumulative_recouped.checked_add(vertex.delta_micro_units).ok_or(LicenseError::ArithmeticOverflow)?;
        self.seen_vertex_ids[self.seen_vertex_count] = vertex.vertex_id;
        self.seen_vertex_count += 1;
        match ch_idx {
            Some(idx) => self.channel_nonces[idx].1 = vertex.sequence_nonce,
            None => { self.channel_nonces[self.channel_nonce_count] = (vertex.channel_id, vertex.sequence_nonce); self.channel_nonce_count += 1; }
        }
        if next_total.ge(self.cap.cap_micro_units) {
            self.cumulative_recouped = self.cap.cap_micro_units;
            self.phase = RuntimeLicensePhase::RecoupedCommonsMaintenance;
            let mut h = blake3::Hasher::new();
            h.update(b"qualia-license/threshold-recoupment-cert/v1\0");
            h.update(&self.cap.artifact_merkle_root);
            h.update(&self.cap.cap_micro_units.0);
            h.update(&vertex.vertex_id);
            self.threshold_certificate_digest = *h.finalize().as_bytes();
        } else {
            self.cumulative_recouped = next_total;
        }
        self.accepted_vertices += 1;
        Ok(self.phase)
    }
}

const _: () = {
    assert!(size_of::<LicenseGateDecision>() == 72 && align_of::<LicenseGateDecision>() == 8);
    assert!(offset_of!(LicenseGateDecision, metered_units_due) == 32 && offset_of!(LicenseGateDecision, remaining_cap_units) == 48);
    assert!(offset_of!(LicenseGateDecision, outcome) == 64 && offset_of!(LicenseGateDecision, _reserved_pad) == 69);
    assert!(size_of::<RecoupmentSplit>() == 64 && align_of::<RecoupmentSplit>() == 8);
    assert!(size_of::<RecoupmentCap>() == 96 && align_of::<RecoupmentCap>() == 8);
    assert!(offset_of!(RecoupmentCap, cap_micro_units) == 64 && offset_of!(RecoupmentCap, _reserved_pad) == 86);
    assert!(size_of::<RecoupmentDeltaVertex>() == 160 && align_of::<RecoupmentDeltaVertex>() == 8);
    assert!(offset_of!(RecoupmentDeltaVertex, delta_micro_units) == 128);
};

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::{sign_hybrid_voucher, VaultBranch, VaultMasterSeed};

    #[test]
    fn pinned_humanitarian_credential_and_untrusted_rejection() {
        let fid = VaultMasterSeed::from_bytes([0x11u8; 32]);
        let (fid_sk, fid_vk) = fid.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"fid");
        let trusted = [*blake3::hash(&encode_mldsa65_vk(&fid_vk)).as_bytes()];
        let cred = BlindedHumanitarianCredential::sign(LicenseCallerClass::NaturalPerson, [0x22u8; 32], 10, 200, [0x33u8; 32], &fid_sk).unwrap();
        assert_eq!(cred.verify_pinned(100, &trusted), Ok(()));
        let req = LicenseGateRequest { artifact_merkle_root: [0xAAu8; 32], caller_class: LicenseCallerClass::NaturalPerson, profile: LicenseProfile::StandardFiniteRecoupment, current_phase: RuntimeLicensePhase::ActiveCostRecovery, now_epoch: 100, requested_units: LeU128::from_u64(5_000), remaining_cap_units: LeU128::from_u64(100_000), credential: Some(&cred), trusted_issuer_pk_digests: &trusted, velocity_envelope: None, channel_voucher: None };
        let ok_dec = evaluate_license_gate(&req);
        assert_eq!((ok_dec.outcome, ok_dec.metered_units_due, ok_dec.zero_cost_unlocked), (LicenseGateOutcome::PermittedZeroCostOffline as u8, LeU128::ZERO, 1));
        assert_eq!(req.caller_class.to_juris_entity_class(), EntityClass::NaturalPerson);
        let (rogue_sk, _) = VaultMasterSeed::from_bytes([0x99u8; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 0, b"self");
        let self_signed = BlindedHumanitarianCredential::sign(LicenseCallerClass::NaturalPerson, [0x44u8; 32], 10, 200, [0x55u8; 32], &rogue_sk).unwrap();
        assert_eq!(self_signed.verify(100), Ok(()));
        assert_eq!(self_signed.verify_pinned(100, &trusted), Err(LicenseError::UntrustedCredentialIssuer));
        assert_eq!(self_signed.verify_pinned(100, &[]), Err(LicenseError::UntrustedCredentialIssuer));
        let denied = evaluate_license_gate(&LicenseGateRequest { credential: Some(&self_signed), ..req });
        assert_eq!((denied.outcome, denied.zero_cost_unlocked), (LicenseGateOutcome::DeniedUntrustedOrInvalidCredential as u8, 0));
    }

    #[test]
    fn commercial_envelope_gate_and_auto_sunset() {
        let corp = VaultMasterSeed::from_bytes([0x77u8; 32]);
        let s_sk = corp.derive_schnorr_key(VaultBranch::CommercialContracts, 1, b"lic");
        let s_vk = *s_sk.verifying_key();
        let (m_sk, m_vk) = corp.derive_mldsa65_keypair(VaultBranch::CommercialContracts, 1, b"lic");
        let slash = corp.derive_rln_slash_key(VaultBranch::CommercialContracts, 1, b"lic");
        let env = ScopedVelocityEnvelope { envelope_id: [0x51u8; 32], entity_class_commitment: [0x52u8; 32], allowed_domain_mask: DOMAIN_MASK_SOFTWARE_METERING, max_units_per_24h: LeU128::from_u64(10_000), expiry_epoch: 500, authority_tree_proof_root: [0x53u8; 32] };
        let voucher = sign_hybrid_voucher([0x61u8; 32], env.envelope_id, LeU128::from_u64(2_500), 1, 4, slash, [0x62u8; 32], &s_sk, &m_sk).unwrap();
        let base_req = LicenseGateRequest { artifact_merkle_root: [0xBBu8; 32], caller_class: LicenseCallerClass::CommercialEntity, profile: LicenseProfile::StandardFiniteRecoupment, current_phase: RuntimeLicensePhase::ActiveCostRecovery, now_epoch: 100, requested_units: LeU128::from_u64(2_500), remaining_cap_units: LeU128::from_u64(4_000), credential: None, trusted_issuer_pk_digests: &[], velocity_envelope: Some(&env), channel_voucher: Some(&voucher) };
        assert_eq!(evaluate_license_gate(&LicenseGateRequest { velocity_envelope: None, ..base_req }).outcome, LicenseGateOutcome::DeniedMissingCommercialEnvelope as u8);
        let metered = evaluate_license_gate(&base_req);
        assert_eq!((metered.outcome, metered.metered_units_due, metered.remaining_cap_units), (LicenseGateOutcome::PermittedActiveMetering as u8, LeU128::from_u64(2_500), LeU128::from_u64(1_500)));
        assert_eq!(evaluate_license_gate_verified(&base_req, Some(&s_vk), Some(&m_vk)), metered);
        assert_eq!(evaluate_license_gate_verified(&base_req, None, Some(&m_vk)).outcome, LicenseGateOutcome::DeniedInvalidVoucher as u8);
        let mut bad_m = voucher; bad_m.ml_dsa_65_sig[0] ^= 1;
        assert_eq!(evaluate_license_gate_verified(&LicenseGateRequest { channel_voucher: Some(&bad_m), ..base_req }, Some(&s_vk), Some(&m_vk)).outcome, LicenseGateOutcome::DeniedInvalidVoucher as u8);
        let mut bad_s = voucher; bad_s.schnorr_sig_64[0] ^= 1;
        assert_eq!(evaluate_license_gate_verified(&LicenseGateRequest { channel_voucher: Some(&bad_s), ..base_req }, Some(&s_vk), Some(&m_vk)).outcome, LicenseGateOutcome::DeniedInvalidVoucher as u8);

        let cap = RecoupmentCap { artifact_merkle_root: [0xBBu8; 32], policy_digest: [0xCCu8; 32], cap_micro_units: LeU128::from_u64(4_000), max_pharma_fee_bps: 500, profile: LicenseProfile::HealthCommonsOpenMedicine as u8, perpetual_fees_prohibited: 1, _reserved_pad: [0u8; 10] };
        let mut tracker = RecoupmentTracker::new(cap).unwrap();
        let v1 = RecoupmentDeltaVertex::new([0xBBu8; 32], [0x61u8; 32], voucher.signing_digest(), LeU128::from_u64(2_500), 1, 100);
        let mut tampered = v1;
        tampered.delta_micro_units = LeU128::from_u64(9_999);
        assert_eq!(tracker.submit_delta_vertex(&tampered), Err(LicenseError::InvalidVertexId));
        assert_eq!(tracker.submit_delta_vertex(&v1), Ok(RuntimeLicensePhase::ActiveCostRecovery));
        assert_eq!(tracker.submit_delta_vertex(&v1), Err(LicenseError::DuplicateVertexId));
        let stale = RecoupmentDeltaVertex::new([0xBBu8; 32], [0x61u8; 32], voucher.signing_digest(), LeU128::from_u64(10), 1, 102);
        assert_eq!(tracker.submit_delta_vertex(&stale), Err(LicenseError::NonMonotonicSequenceNonce));
        let v2 = RecoupmentDeltaVertex::new([0xBBu8; 32], [0x61u8; 32], voucher.signing_digest(), LeU128::from_u64(1_500), 2, 101);
        assert_eq!(tracker.submit_delta_vertex(&v2), Ok(RuntimeLicensePhase::RecoupedCommonsMaintenance));
        assert_eq!(tracker.submit_delta_vertex(&v2), Err(LicenseError::DuplicateVertexId));
        assert_eq!(tracker.remaining_cap_units(), LeU128::ZERO);
        let mut cap_t = RecoupmentTracker::new(RecoupmentCap { cap_micro_units: LeU128::from_u64(1_000_000), ..cap }).unwrap();
        for i in 0..MAX_TRACKED_VERTICES {
            let vi = RecoupmentDeltaVertex::new([0xBBu8; 32], [0x61u8; 32], [i as u8; 32], LeU128::from_u64(1), i as u64 + 1, 200);
            assert_eq!(cap_t.submit_delta_vertex(&vi), Ok(RuntimeLicensePhase::ActiveCostRecovery));
        }
        let overflow_v = RecoupmentDeltaVertex::new([0xBBu8; 32], [0x61u8; 32], [0xFE; 32], LeU128::from_u64(1), 99, 201);
        assert_eq!(cap_t.submit_delta_vertex(&overflow_v), Err(LicenseError::ReplayTrackerCapacityFull));

        let sunset = evaluate_license_gate(&LicenseGateRequest { current_phase: tracker.phase, remaining_cap_units: tracker.remaining_cap_units(), ..base_req });
        assert_eq!((sunset.outcome, sunset.metered_units_due, sunset.zero_cost_unlocked), (LicenseGateOutcome::PermittedRecoupedCommons as u8, LeU128::ZERO, 1));
    }

    #[test]
    fn sheet5_open_medicine_250k_split_and_pharma_cap() {
        let split = compute_recoupment_splits(LeU128::from_u64(250_000)).unwrap();
        assert_eq!((split.primary_or_wet_lab_units, split.core_deps_or_upstream_solver_units, split.coop_or_community_health_reserve_units), (LeU128::from_u64(175_000), LeU128::from_u64(50_000), LeU128::from_u64(25_000)));
        assert_eq!(compute_health_commons_pharma_fee(LeU128::from_u64(5_000_000), 500), Ok(split));
        assert_eq!(compute_health_commons_pharma_fee(LeU128::from_u64(5_000_000), 501), Err(LicenseError::ExcessivePharmaFeeBps));
    }
}
