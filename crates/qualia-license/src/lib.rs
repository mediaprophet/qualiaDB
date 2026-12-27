// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` humanitarian ICT license gate, pinned `ML-DSA-65` credentials, and finite recoupment.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod credential;
pub mod quorum_cert;
pub mod recoupment;

#[cfg(test)]
mod tests;

use core::mem::{align_of, offset_of, size_of};
pub use credential::{
    compute_presentation_token_digest, create_presentation_token, verify_presentation_token,
    BlindedHumanitarianCredential, HumanitarianPresentationToken, CREDENTIAL_MLDSA_CTX,
};
use k256::schnorr::VerifyingKey as SchnorrVerifyingKey;
use ml_dsa::{MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use qualia_juris::EntityClass;
use qualia_vault::{
    ct_eq_32, encode_mldsa65_vk, verify_hybrid_voucher, HybridChannelVoucher, LeU128,
    ScopedVelocityEnvelope, DOMAIN_MASK_SOFTWARE_METERING, M31_PRIME,
};
pub use quorum_cert::{
    bind_envelope_and_artifact, gate_subject_digest, sign_steward_ticket_attestation,
    sunset_subject_digest, verify_threshold_certificate, vertex_subject_digest,
    StewardTicketAttestation, ThresholdRecoupmentCertificate,
};
#[cfg(feature = "alloc")]
pub use recoupment::AllocRecoupmentTracker;
pub use recoupment::{
    compute_health_commons_pharma_fee, compute_recoupment_splits, validate_recoupment_cap,
    ChannelHighWater, RecoupmentCap, RecoupmentDeltaVertex, RecoupmentSplit, RecoupmentTracker,
    HEALTH_COMMONS_MAX_PHARMA_FEE_BPS, MAX_CERT_EPOCH_SKEW, MAX_TRACKED_CHANNELS,
    ROLLING_WINDOW_24H_SECS, SPLIT_COOP_OR_HEALTH_RESERVE_BPS, SPLIT_CORE_OR_UPSTREAM_SOLVER_BPS,
    SPLIT_PRIMARY_OR_WET_LAB_BPS,
};

/// Domain-separated BLAKE3 commitment binding `(entity_class, schnorr_vk, mldsa_vk, blinding_salt)`.
pub fn compute_entity_key_commitment(
    entity_class: u8,
    schnorr_vk: &SchnorrVerifyingKey,
    mldsa_vk: &MlDsaVerifyingKey<MlDsa65>,
    blinding_salt: &[u8; 32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-license/entity-key-commit/v1\0");
    h.update(&[entity_class]);
    h.update(schnorr_vk.to_bytes().as_slice());
    h.update(&encode_mldsa65_vk(mldsa_vk));
    h.update(blinding_salt);
    *h.finalize().as_bytes()
}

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
        matches!(
            self,
            Self::NaturalPerson | Self::ProtectedHumanitarianSubject | Self::HumanitarianCommons
        )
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
pub enum LicenseProfile {
    StandardFiniteRecoupment = 0x01,
    HealthCommonsOpenMedicine = 0x02,
}

impl LicenseProfile {
    #[inline]
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            0x01 => Some(Self::StandardFiniteRecoupment),
            0x02 => Some(Self::HealthCommonsOpenMedicine),
            _ => None,
        }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum RuntimeLicensePhase {
    ActiveCostRecovery = 0x01,
    RecoupedCommonsMaintenance = 0x02,
}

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
    DeniedInvalidThresholdCertificate = 0x15,
    DeniedInvalidProfile = 0x16,
    DeniedUnpinnedEntityKeys = 0x17,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LicenseError {
    UntrustedCredentialIssuer,
    InvalidCredentialKey,
    InvalidCredentialSignature,
    ExpiredCredential,
    InvalidCallerClassForCredential,
    ZeroSubjectCommitment,
    InvalidPresentationToken,
    InvalidEpochWindow,
    InvalidVertexId,
    DuplicateVertexId,
    NonMonotonicSequenceNonce,
    NonMonotonicEpoch,
    ReplayTrackerCapacityFull,
    EmptyChannelBuffer,
    ArtifactMismatch,
    InvalidArtifactOrPolicy,
    ArithmeticOverflow,
    ExcessivePharmaFeeBps,
    InvalidProfile,
    NonZeroPadding,
    ZeroRecoupmentCap,
    ZeroDeltaUnits,
    PerpetualFeesProhibited,
    InvalidEnvelope,
    VoucherDeltaMismatch,
    VelocityLimitExceeded,
    InvalidThresholdCertificate,
    MissingPrincipalGrounding,
    UnpinnedEntityKeys,
}

#[derive(Copy, Clone, Debug)]
pub struct LicenseGateRequest<'a> {
    pub artifact_merkle_root: [u8; 32],
    pub caller_class: LicenseCallerClass,
    pub profile: LicenseProfile,
    pub max_pharma_fee_bps: u32,
    pub current_phase: RuntimeLicensePhase,
    pub now_epoch: u64,
    pub min_finality_epoch: u64,
    pub key_binding_salt: [u8; 32],
    pub requested_units: LeU128,
    pub remaining_cap_units: LeU128,
    pub automated_agent_principal_commitment: Option<[u8; 32]>,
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
    req: &LicenseGateRequest<'_>,
    outcome: LicenseGateOutcome,
    metered_units_due: LeU128,
    remaining_cap_units: LeU128,
    runtime_phase: RuntimeLicensePhase,
    zero_cost_unlocked: bool,
) -> LicenseGateDecision {
    LicenseGateDecision {
        artifact_merkle_root: req.artifact_merkle_root,
        metered_units_due,
        remaining_cap_units,
        outcome: outcome as u8,
        caller_class: req.caller_class as u8,
        profile: req.profile as u8,
        runtime_phase: runtime_phase as u8,
        zero_cost_unlocked: u8::from(zero_cost_unlocked),
        _reserved_pad: [0u8; 3],
    }
}

/// Internal structural license gate helper; never accepts uncertified sunset claims.
#[allow(dead_code)]
pub(crate) fn evaluate_license_gate(req: &LicenseGateRequest<'_>) -> LicenseGateDecision {
    if req.profile == LicenseProfile::HealthCommonsOpenMedicine
        && req.max_pharma_fee_bps > HEALTH_COMMONS_MAX_PHARMA_FEE_BPS
    {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidProfile, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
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
    if req.current_phase == RuntimeLicensePhase::RecoupedCommonsMaintenance || req.remaining_cap_units == LeU128::ZERO {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidThresholdCertificate, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    }
    let Some(env) = req.velocity_envelope else {
        return gate_decision(req, LicenseGateOutcome::DeniedMissingCommercialEnvelope, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    };
    if !env.is_active_at(req.now_epoch)
        || !env.is_domain_allowed(DOMAIN_MASK_SOFTWARE_METERING)
        || ct_eq_32(&env.entity_class_commitment, &[0u8; 32])
        || ct_eq_32(&env.authority_tree_proof_root, &[0u8; 32])
        || !env.max_units_per_24h.ge(req.requested_units)
        || !req.requested_units.gt(LeU128::ZERO)
    {
        return gate_decision(req, LicenseGateOutcome::DeniedEnvelopeScopeOrExpiry, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    }
    if req.caller_class == LicenseCallerClass::AutomatedAgent {
        let grounded = matches!(
            req.automated_agent_principal_commitment,
            Some(p) if !ct_eq_32(&p, &[0u8; 32]) && ct_eq_32(&p, &env.entity_class_commitment)
        );
        if !grounded {
            return gate_decision(req, LicenseGateOutcome::DeniedEnvelopeScopeOrExpiry, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
        }
    }
    let Some(voucher) = req.channel_voucher else {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidVoucher, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    };
    let expected_bind = bind_envelope_and_artifact(&env.envelope_id, &req.artifact_merkle_root);
    if voucher._trailing_padding != [0u8; 3]
        || voucher.rln_y_m31() >= M31_PRIME
        || !ct_eq_32(&voucher.envelope_or_policy_hash, &expected_bind)
        || !voucher.cumulative_units.ge(req.requested_units)
    {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidVoucher, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    }
    let due = if req.requested_units.gt(req.remaining_cap_units) { req.remaining_cap_units } else { req.requested_units };
    let rem = req.remaining_cap_units.saturating_sub(due);
    let next_phase = if rem == LeU128::ZERO { RuntimeLicensePhase::RecoupedCommonsMaintenance } else { RuntimeLicensePhase::ActiveCostRecovery };
    gate_decision(req, LicenseGateOutcome::PermittedActiveMetering, due, rem, next_phase, false)
}

/// Verified license gate enforcing hybrid voucher signatures, domain-separated
/// `(envelope_id, artifact_merkle_root)` binding, `AutomatedAgent` principal grounding,
/// rolling 24h velocity + monotonic nonce replay tracking, and `>= 14/20` `qualia-snow`
/// `ThresholdRecoupmentCertificate` finality for both commercial metering and sunset claims.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_license_gate_verified(
    req: &LicenseGateRequest<'_>,
    schnorr_vk: Option<&SchnorrVerifyingKey>,
    mldsa_vk: Option<&MlDsaVerifyingKey<MlDsa65>>,
    threshold_cert: Option<&ThresholdRecoupmentCertificate<'_>>,
    trusted_quorum_pk_digests: &[[u8; 32]],
    tracker: Option<&mut RecoupmentTracker<'_>>,
) -> LicenseGateDecision {
    if req.profile == LicenseProfile::HealthCommonsOpenMedicine
        && req.max_pharma_fee_bps > HEALTH_COMMONS_MAX_PHARMA_FEE_BPS
    {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidProfile, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    }
    if req.caller_class.is_zero_cost_exempt() {
        return evaluate_license_gate(req);
    }
    let Some(t) = tracker else {
        let code = if req.current_phase == RuntimeLicensePhase::RecoupedCommonsMaintenance
            || req.remaining_cap_units == LeU128::ZERO
        {
            LicenseGateOutcome::DeniedInvalidThresholdCertificate
        } else {
            LicenseGateOutcome::DeniedInvalidVoucher
        };
        return gate_decision(req, code, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    };
    if !ct_eq_32(&t.cap.artifact_merkle_root, &req.artifact_merkle_root)
        || t.cap.profile != req.profile as u8
        || req.max_pharma_fee_bps > t.cap.max_pharma_fee_bps
    {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidProfile, LeU128::ZERO, t.remaining_cap_units(), t.phase, false);
    }
    if req.min_finality_epoch == 0 || req.min_finality_epoch > req.now_epoch || req.now_epoch == u64::MAX {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidThresholdCertificate, LeU128::ZERO, t.remaining_cap_units(), t.phase, false);
    }
    if req.current_phase == RuntimeLicensePhase::RecoupedCommonsMaintenance
        || req.remaining_cap_units == LeU128::ZERO
        || t.phase == RuntimeLicensePhase::RecoupedCommonsMaintenance
    {
        if !t.is_recouped() {
            return gate_decision(req, LicenseGateOutcome::DeniedInvalidThresholdCertificate, LeU128::ZERO, t.remaining_cap_units(), t.phase, false);
        }
        let Some(cert) = threshold_cert else {
            return gate_decision(req, LicenseGateOutcome::DeniedInvalidThresholdCertificate, LeU128::ZERO, LeU128::ZERO, t.phase, false);
        };
        if cert.cap_micro_units != t.cap.cap_micro_units
            || !cert.cap_micro_units.gt(LeU128::ZERO)
            || ct_eq_32(&cert.final_vertex_id, &[0u8; 32])
        {
            return gate_decision(req, LicenseGateOutcome::DeniedInvalidThresholdCertificate, LeU128::ZERO, LeU128::ZERO, t.phase, false);
        }
        let expected_subj = sunset_subject_digest(&req.artifact_merkle_root, t.cap.cap_micro_units, &cert.final_vertex_id);
        return match verify_threshold_certificate(
            cert, &req.artifact_merkle_root, &expected_subj, req.min_finality_epoch, req.now_epoch, trusted_quorum_pk_digests,
        ) {
            Ok(_) => gate_decision(req, LicenseGateOutcome::PermittedRecoupedCommons, LeU128::ZERO, LeU128::ZERO, RuntimeLicensePhase::RecoupedCommonsMaintenance, true),
            Err(_) => gate_decision(req, LicenseGateOutcome::DeniedInvalidThresholdCertificate, LeU128::ZERO, LeU128::ZERO, t.phase, false),
        };
    }
    let auth_rem = t.remaining_cap_units();
    let Some(env) = req.velocity_envelope else {
        return gate_decision(req, LicenseGateOutcome::DeniedMissingCommercialEnvelope, LeU128::ZERO, auth_rem, t.phase, false);
    };
    if !env.is_active_at(req.now_epoch)
        || !env.is_domain_allowed(DOMAIN_MASK_SOFTWARE_METERING)
        || ct_eq_32(&env.entity_class_commitment, &[0u8; 32])
        || ct_eq_32(&env.authority_tree_proof_root, &[0u8; 32])
        || !req.requested_units.gt(LeU128::ZERO)
    {
        return gate_decision(req, LicenseGateOutcome::DeniedEnvelopeScopeOrExpiry, LeU128::ZERO, auth_rem, t.phase, false);
    }
    if req.caller_class == LicenseCallerClass::AutomatedAgent {
        let grounded = matches!(
            req.automated_agent_principal_commitment,
            Some(p) if !ct_eq_32(&p, &[0u8; 32]) && ct_eq_32(&p, &env.entity_class_commitment)
        );
        if !grounded {
            return gate_decision(req, LicenseGateOutcome::DeniedEnvelopeScopeOrExpiry, LeU128::ZERO, auth_rem, t.phase, false);
        }
    }
    let (Some(voucher), Some(s_vk), Some(m_vk)) = (req.channel_voucher, schnorr_vk, mldsa_vk) else {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidVoucher, LeU128::ZERO, auth_rem, t.phase, false);
    };
    let expected_key_commit = compute_entity_key_commitment(req.caller_class as u8, s_vk, m_vk, &req.key_binding_salt);
    if !ct_eq_32(&env.entity_class_commitment, &expected_key_commit) {
        return gate_decision(req, LicenseGateOutcome::DeniedUnpinnedEntityKeys, LeU128::ZERO, auth_rem, t.phase, false);
    }
    let expected_bind = bind_envelope_and_artifact(&env.envelope_id, &req.artifact_merkle_root);
    if !ct_eq_32(&voucher.envelope_or_policy_hash, &expected_bind)
        || verify_hybrid_voucher(voucher, s_vk, m_vk).is_err()
    {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidVoucher, LeU128::ZERO, auth_rem, t.phase, false);
    }
    let voucher_digest = voucher.signing_digest();
    let next_ch = match recoupment::check_and_next_channel_state(
        t.channel_state(&voucher.channel_id), &voucher.channel_id, &voucher_digest,
        voucher.sequence_nonce, voucher.cumulative_units, req.requested_units,
        req.now_epoch, env.max_units_per_24h,
    ) {
        Ok(ch) => ch,
        Err(LicenseError::VelocityLimitExceeded) => {
            return gate_decision(req, LicenseGateOutcome::DeniedEnvelopeScopeOrExpiry, LeU128::ZERO, auth_rem, t.phase, false);
        }
        Err(_) => {
            return gate_decision(req, LicenseGateOutcome::DeniedInvalidVoucher, LeU128::ZERO, auth_rem, t.phase, false);
        }
    };
    let Some(cert) = threshold_cert else {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidThresholdCertificate, LeU128::ZERO, auth_rem, t.phase, false);
    };
    let expected_subj = gate_subject_digest(&req.artifact_merkle_root, &voucher_digest, req.requested_units);
    let cert_digest = match verify_threshold_certificate(
        cert, &req.artifact_merkle_root, &expected_subj, req.min_finality_epoch, req.now_epoch, trusted_quorum_pk_digests,
    ) {
        Ok(d) => d,
        Err(_) => {
            return gate_decision(req, LicenseGateOutcome::DeniedInvalidThresholdCertificate, LeU128::ZERO, auth_rem, t.phase, false);
        }
    };
    if t.upsert_channel(next_ch).is_err() {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidVoucher, LeU128::ZERO, auth_rem, t.phase, false);
    }
    let due = if req.requested_units.gt(auth_rem) { auth_rem } else { req.requested_units };
    let rem = auth_rem.saturating_sub(due);
    t.cumulative_recouped = if rem == LeU128::ZERO {
        t.phase = RuntimeLicensePhase::RecoupedCommonsMaintenance;
        t.threshold_certificate_digest = cert_digest;
        t.cap.cap_micro_units
    } else {
        t.cumulative_recouped.checked_add(due).unwrap_or(t.cap.cap_micro_units)
    };
    t.accepted_vertices = t.accepted_vertices.saturating_add(1);
    gate_decision(req, LicenseGateOutcome::PermittedActiveMetering, due, rem, t.phase, false)
}

/// Verified license gate requiring a freshness-bound, single-use [`HumanitarianPresentationToken`]
/// for zero-cost exempt classes (`NaturalPerson`, `ProtectedHumanitarianSubject`, `HumanitarianCommons`).
#[allow(clippy::too_many_arguments)]
pub fn evaluate_license_gate_with_presentation_token(
    req: &LicenseGateRequest<'_>,
    presentation_token: Option<&HumanitarianPresentationToken>,
    expected_context_digest: &[u8; 32],
    max_token_age_secs: u64,
    seen_nonces: &mut [[u8; 32]],
    seen_count: &mut usize,
    schnorr_vk: Option<&SchnorrVerifyingKey>,
    mldsa_vk: Option<&MlDsaVerifyingKey<MlDsa65>>,
    threshold_cert: Option<&ThresholdRecoupmentCertificate<'_>>,
    trusted_quorum_pk_digests: &[[u8; 32]],
    tracker: Option<&mut RecoupmentTracker<'_>>,
) -> LicenseGateDecision {
    if req.profile == LicenseProfile::HealthCommonsOpenMedicine
        && req.max_pharma_fee_bps > HEALTH_COMMONS_MAX_PHARMA_FEE_BPS
    {
        return gate_decision(req, LicenseGateOutcome::DeniedInvalidProfile, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    }
    if !req.caller_class.is_zero_cost_exempt() {
        return evaluate_license_gate_verified(req, schnorr_vk, mldsa_vk, threshold_cert, trusted_quorum_pk_digests, tracker);
    }
    let Some(tok) = presentation_token else {
        return gate_decision(req, LicenseGateOutcome::DeniedUntrustedOrInvalidCredential, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    };
    if tok.credential.caller_class != req.caller_class
        || req.credential.is_some_and(|c| !ct_eq_32(&c.signing_digest(), &tok.credential.signing_digest()))
    {
        return gate_decision(req, LicenseGateOutcome::DeniedUntrustedOrInvalidCredential, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    }
    match verify_presentation_token(tok, expected_context_digest, req.now_epoch, max_token_age_secs, req.trusted_issuer_pk_digests) {
        Ok(()) => {}
        Err(LicenseError::ExpiredCredential) => {
            return gate_decision(req, LicenseGateOutcome::DeniedExpiredCredential, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
        }
        Err(_) => {
            return gate_decision(req, LicenseGateOutcome::DeniedUntrustedOrInvalidCredential, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
        }
    }
    let count = *seen_count;
    if count >= seen_nonces.len() || seen_nonces[..count].iter().any(|n| ct_eq_32(n, &tok.presentation_nonce)) {
        return gate_decision(req, LicenseGateOutcome::DeniedUntrustedOrInvalidCredential, LeU128::ZERO, req.remaining_cap_units, req.current_phase, false);
    }
    seen_nonces[count] = tok.presentation_nonce;
    *seen_count = count + 1;
    gate_decision(req, LicenseGateOutcome::PermittedZeroCostOffline, LeU128::ZERO, req.remaining_cap_units, req.current_phase, true)
}

const _: () = {
    assert!(size_of::<LicenseGateDecision>() == 72 && align_of::<LicenseGateDecision>() == 8);
    assert!(offset_of!(LicenseGateDecision, metered_units_due) == 32 && offset_of!(LicenseGateDecision, remaining_cap_units) == 48);
    assert!(offset_of!(LicenseGateDecision, outcome) == 64 && offset_of!(LicenseGateDecision, _reserved_pad) == 69);
};
