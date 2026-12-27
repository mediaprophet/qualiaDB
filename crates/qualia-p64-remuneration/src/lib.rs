// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` P64 specialist cartridge ICESCR Art. 15(1)(a)-(c) / CESCR GC No. 17 remuneration,
//! 4-class contribution pool splitting, compute-normalized `U_p64 + U_q42` metering, finite
//! recoupment with incremental host re-forge deltas, and zero-prompt `ML-DSA-65` receipts.

#![no_std]
#![forbid(unsafe_code)]

pub mod attestation;
pub mod ledger;
pub mod receipt;

use core::mem::{align_of, size_of};
use qualia_license::{BlindedHumanitarianCredential, LicenseCallerClass, LicenseError};
use qualia_tax::TaxError;
use qualia_vault::{ct_eq_32, LeU128, BASIS_POINTS_ONE_HUNDRED_PCT};

pub use attestation::{
    ReforgeAttestationBundle, SignedReforgeEnergyAttestation, SignedValidationEffortAttestation,
    P64_ENERGY_ATTEST_MLDSA_CTX, P64_VALIDATION_ATTEST_MLDSA_CTX,
};
pub use ledger::{
    CartridgeLedgerConfig, CartridgeRecoupmentLedger, HostReforgeRecord,
    InvocationAccountingResult, LastInvocationProof, RecoupmentPhase, SessionNonceEntry,
};
pub use receipt::{
    issuer_pk_digest_of, sign_invocation_receipt, sign_invocation_receipt_from_ledger,
    sign_invocation_receipt_with_sunset, to_settlement_tax_plan_verified,
    verify_invocation_receipt_pinned, verify_invocation_receipt_pinned_with_sunset,
    InvocationReceiptDraft, P64InvocationReceipt, P64_RECEIPT_MLDSA_CTX,
    RECEIPT_FLAG_CAP_STRADDLED, RECEIPT_FLAG_EXEMPT_ZERO_FEE, RECEIPT_FLAG_HUMANITARIAN_ZERO_FEE,
    RECEIPT_FLAG_KNOWN_MASK, RECEIPT_FLAG_NON_COMMERCIAL_CIVIC, RECEIPT_FLAG_RECOUPED_SUNSET,
};

/// Transparent alias aligning with `qualia-license`'s pinned zero-cost credential type.
pub type BlindedExemptCredential = BlindedHumanitarianCredential;

/// Errors returned by P64 remuneration metering, ledger updates, receipts, and tax bridging.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RemunerationError {
    MissingExemptCredential,
    UntrustedCredentialIssuer,
    ExpiredCredential,
    InvalidExemptCredential,
    InvalidPoolWeightsSum { got: u32 },
    InvalidAlphaBps,
    InvalidComputeTier,
    InvalidRecoupmentPhase,
    InvalidReceiptFlags,
    NonZeroPadding,
    UntrustedReceiptIssuer,
    InvalidMlDsaSignature,
    PoolConservationMismatch,
    ExemptFeeViolation,
    ArithmeticOverflow,
    ZeroRecoupmentCap,
    MaintenanceRateExceedsFloor,
    BelowThermodynamicFloor { agreed: LeU128, floor: LeU128 },
    NonMonotonicSessionNonce { prev: u64, next: u64 },
    SessionCapacityFull,
    InvalidCartridgeDigest,
    ZeroNonce,
    UnknownSession,
    LedgerStateMismatch,
    MissingThresholdCertificate,
    InvalidThresholdCertificate,
    UntrustedMeteringAuthority,
    InvalidEnergyAttestation,
    UntrustedValidator,
    InvalidValidationAttestation,
    TaxEvaluation(TaxError),
    InvalidHostBackbone,
    SameHostBackbone,
    HostBackboneReused,
    NonMonotonicReforgeNonce { prev: u64, next: u64 },
    ReforgeCapacityFull,
    ZeroOrUnverifiedEnergyReceipt,
    CharterMismatch,
    NonMonotonicEpoch,
    ValidatorEqualsMeteringAuthority,
    OntologyMismatch,
}

/// Axiom 1 caller obligation class separating natural persons from commercial actors.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum P64AgentObligationClass {
    NaturalPerson = 1,
    NonCommercialCivicResearchEdu = 2,
    CommercialPersonaFicta = 3,
    OrganizationalAgent = 4,
}

impl P64AgentObligationClass {
    #[inline]
    pub const fn is_exempt(self) -> bool {
        matches!(
            self,
            Self::NaturalPerson | Self::NonCommercialCivicResearchEdu
        )
    }
}

/// Axiom 1 invocation metering decision carrying zero prompt telemetry.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AsymmetricInvocationDecision {
    pub exempt_zero_fee: bool,
    pub obligation_due: LeU128,
    pub receipt_flags: u16,
}

/// Enforces zero-fee access for natural persons and non-commercial civic/research/edu callers
/// presenting a pinned `ML-DSA-65` credential, while metering commercial callers.
pub fn evaluate_agent_obligation(
    caller: P64AgentObligationClass,
    credential: Option<&BlindedHumanitarianCredential>,
    trusted_issuer_pk_digests: &[[u8; 32]],
    now_epoch: u64,
    commercial_obligation: LeU128,
) -> Result<AsymmetricInvocationDecision, RemunerationError> {
    if !caller.is_exempt() {
        return Ok(AsymmetricInvocationDecision {
            exempt_zero_fee: false,
            obligation_due: commercial_obligation,
            receipt_flags: 0,
        });
    }
    let cred = credential.ok_or(RemunerationError::MissingExemptCredential)?;
    if ct_eq_32(&cred.subject_commitment, &[0u8; 32]) {
        return Err(RemunerationError::InvalidExemptCredential);
    }
    let class_ok = match caller {
        P64AgentObligationClass::NaturalPerson => matches!(
            cred.caller_class,
            LicenseCallerClass::NaturalPerson | LicenseCallerClass::ProtectedHumanitarianSubject
        ),
        P64AgentObligationClass::NonCommercialCivicResearchEdu => {
            cred.caller_class.is_zero_cost_exempt()
        }
        _ => false,
    };
    if !class_ok {
        return Err(RemunerationError::InvalidExemptCredential);
    }
    cred.verify_pinned(now_epoch, trusted_issuer_pk_digests)
        .map_err(|e| match e {
            LicenseError::UntrustedCredentialIssuer => RemunerationError::UntrustedCredentialIssuer,
            LicenseError::ExpiredCredential => RemunerationError::ExpiredCredential,
            _ => RemunerationError::InvalidExemptCredential,
        })?;
    let extra = if caller == P64AgentObligationClass::NonCommercialCivicResearchEdu {
        RECEIPT_FLAG_NON_COMMERCIAL_CIVIC
    } else {
        0
    };
    Ok(AsymmetricInvocationDecision {
        exempt_zero_fee: true,
        obligation_due: LeU128::ZERO,
        receipt_flags: RECEIPT_FLAG_EXEMPT_ZERO_FEE | extra,
    })
}

/// Freshness-bound variant verifying non-zero `subject_commitment`, `presentation_nonce`, and
/// `context_digest`, returning a domain-separated BLAKE3 binding digest derived from the
/// credential's unlinkable per-presentation token.
pub fn evaluate_agent_obligation_with_nonce(
    caller: P64AgentObligationClass,
    credential: Option<&BlindedHumanitarianCredential>,
    presentation_nonce: &[u8; 32],
    context_digest: &[u8; 32],
    trusted_issuer_pk_digests: &[[u8; 32]],
    now_epoch: u64,
    commercial_obligation: LeU128,
) -> Result<(AsymmetricInvocationDecision, [u8; 32]), RemunerationError> {
    let decision = evaluate_agent_obligation(
        caller, credential, trusted_issuer_pk_digests, now_epoch, commercial_obligation,
    )?;
    if !decision.exempt_zero_fee {
        return Ok((decision, [0u8; 32]));
    }
    if ct_eq_32(presentation_nonce, &[0u8; 32]) {
        return Err(RemunerationError::ZeroNonce);
    }
    if ct_eq_32(context_digest, &[0u8; 32]) {
        return Err(RemunerationError::InvalidExemptCredential);
    }
    let cred = credential.ok_or(RemunerationError::MissingExemptCredential)?;
    let pres_token = cred.derive_presentation_token(now_epoch, presentation_nonce);
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-p64-remuneration/exempt-presentation/v1\0");
    h.update(&pres_token);
    h.update(presentation_nonce);
    h.update(context_digest);
    h.update(&now_epoch.to_le_bytes());
    h.update(&[caller as u8]);
    Ok((decision, *h.finalize().as_bytes()))
}

/// Axiom 2 basis-point weights for the 4-class full-stack contribution pool (sum == `10_000`).
#[repr(C, align(4))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ContributionPoolWeights {
    pub knowledge_custodianship_bps: u32,
    pub empirical_field_sensor_bps: u32,
    pub vital_epistemic_attestation_bps: u32,
    pub thermodynamic_compute_forge_bps: u32,
}

impl ContributionPoolWeights {
    /// Constructs and validates weights summing to exactly `10_000` bps.
    pub fn new(
        knowledge_custodianship_bps: u32,
        empirical_field_sensor_bps: u32,
        vital_epistemic_attestation_bps: u32,
        thermodynamic_compute_forge_bps: u32,
    ) -> Result<Self, RemunerationError> {
        let w = Self {
            knowledge_custodianship_bps,
            empirical_field_sensor_bps,
            vital_epistemic_attestation_bps,
            thermodynamic_compute_forge_bps,
        };
        w.validate()?;
        Ok(w)
    }

    pub fn validate(&self) -> Result<(), RemunerationError> {
        let sum = self
            .knowledge_custodianship_bps
            .checked_add(self.empirical_field_sensor_bps)
            .and_then(|v| v.checked_add(self.vital_epistemic_attestation_bps))
            .and_then(|v| v.checked_add(self.thermodynamic_compute_forge_bps))
            .ok_or(RemunerationError::ArithmeticOverflow)?;
        if sum != BASIS_POINTS_ONE_HUNDRED_PCT {
            return Err(RemunerationError::InvalidPoolWeightsSum { got: sum });
        }
        Ok(())
    }
}

#[inline]
fn mul_bps_floor_checked(x: LeU128, bps: u32) -> Result<LeU128, RemunerationError> {
    let v = x.to_u128();
    let b = bps as u128;
    let d = BASIS_POINTS_ONE_HUNDRED_PCT as u128;
    let main = (v / d)
        .checked_mul(b)
        .ok_or(RemunerationError::ArithmeticOverflow)?;
    let rem = (v % d)
        .checked_mul(b)
        .ok_or(RemunerationError::ArithmeticOverflow)?
        / d;
    main.checked_add(rem)
        .map(LeU128::from_u128)
        .ok_or(RemunerationError::ArithmeticOverflow)
}

/// Splits `total` across `[knowledge, sensor, attestation, compute]` with zero-leakage residual
/// deterministically assigned to class `0` (`knowledge_custodianship`).
pub fn split_four_class_pool(
    total: LeU128,
    w: &ContributionPoolWeights,
) -> Result<[LeU128; 4], RemunerationError> {
    w.validate()?;
    let s1 = mul_bps_floor_checked(total, w.empirical_field_sensor_bps)?;
    let s2 = mul_bps_floor_checked(total, w.vital_epistemic_attestation_bps)?;
    let s3 = mul_bps_floor_checked(total, w.thermodynamic_compute_forge_bps)?;
    let tail = s1
        .checked_add(s2)
        .and_then(|v| v.checked_add(s3))
        .ok_or(RemunerationError::ArithmeticOverflow)?;
    let s0 = total
        .checked_sub(tail)
        .ok_or(RemunerationError::ArithmeticOverflow)?;
    Ok([s0, s1, s2, s3])
}

/// Axiom 3 compute-weight tier normalizing P64 specialist activations across model scales.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ComputeWeightTier {
    Micro100m500m = 1,
    Compact08b2b = 2,
    Mid4b12b = 3,
    Moe26b35bActive = 4,
}

impl ComputeWeightTier {
    #[inline]
    pub const fn weight(self) -> u64 {
        match self {
            Self::Micro100m500m => 1,
            Self::Compact08b2b => 4,
            Self::Mid4b12b => 16,
            Self::Moe26b35bActive => 32,
        }
    }

    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Micro100m500m),
            2 => Some(Self::Compact08b2b),
            3 => Some(Self::Mid4b12b),
            4 => Some(Self::Moe26b35bActive),
            _ => None,
        }
    }
}

/// Single specialist activation span contributing to `U_p64`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SpecialistActivationSpan {
    pub tokens_or_cues: u64,
    pub alpha_bps: u32,
    pub tier: ComputeWeightTier,
}

/// Computes `sum_k (tokens_or_cues_k * alpha_k_bps * w_compute_tier_k) / 10_000` with checked math.
pub fn compute_u_p64(spans: &[SpecialistActivationSpan]) -> Result<u64, RemunerationError> {
    let mut num = 0u128;
    for span in spans {
        if span.alpha_bps > BASIS_POINTS_ONE_HUNDRED_PCT {
            return Err(RemunerationError::InvalidAlphaBps);
        }
        let term = (span.tokens_or_cues as u128)
            .checked_mul(span.alpha_bps as u128)
            .and_then(|v| v.checked_mul(span.tier.weight() as u128))
            .ok_or(RemunerationError::ArithmeticOverflow)?;
        num = num
            .checked_add(term)
            .ok_or(RemunerationError::ArithmeticOverflow)?;
    }
    u64::try_from(num / (BASIS_POINTS_ONE_HUNDRED_PCT as u128))
        .map_err(|_| RemunerationError::ArithmeticOverflow)
}

/// Grounded `.q42` lineage citation counts contributing to `U_q42`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct Q42LineageUsage {
    pub nquins_resolved: u64,
    pub n3_rules_fired: u64,
    pub hmc_media_uris_cited: u64,
}

/// Integer per-unit weights mapping `.q42` lineage usage into `U_q42`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Q42LineageWeights {
    pub nquin_weight: u64,
    pub n3_rule_weight: u64,
    pub hmc_media_uri_weight: u64,
}

/// Computes checked integer `U_q42` over resolved `NQuin`s, fired N3 rules, and HMC media URIs.
pub fn compute_u_q42(
    usage: &Q42LineageUsage,
    weights: &Q42LineageWeights,
) -> Result<u64, RemunerationError> {
    let a = usage
        .nquins_resolved
        .checked_mul(weights.nquin_weight)
        .ok_or(RemunerationError::ArithmeticOverflow)?;
    let b = usage
        .n3_rules_fired
        .checked_mul(weights.n3_rule_weight)
        .ok_or(RemunerationError::ArithmeticOverflow)?;
    let c = usage
        .hmc_media_uris_cited
        .checked_mul(weights.hmc_media_uri_weight)
        .ok_or(RemunerationError::ArithmeticOverflow)?;
    a.checked_add(b)
        .and_then(|v| v.checked_add(c))
        .ok_or(RemunerationError::ArithmeticOverflow)
}

const _: () = {
    assert!(size_of::<ContributionPoolWeights>() == 16);
    assert!(align_of::<ContributionPoolWeights>() == 4);
};

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    #[test]
    fn axiom1_asymmetric_exemptions_and_pinned_rejections() {
        let (fid_sk, fid_vk) = VaultMasterSeed::from_bytes([0x11u8; 32])
            .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"fid");
        let trusted = [issuer_pk_digest_of(&fid_vk)];
        let np = BlindedHumanitarianCredential::sign(
            LicenseCallerClass::NaturalPerson, [0x22u8; 32], 10, 200, [0x33u8; 32], &fid_sk,
        ).unwrap();
        let civic = BlindedHumanitarianCredential::sign(
            LicenseCallerClass::HumanitarianCommons, [0x23u8; 32], 10, 200, [0x34u8; 32], &fid_sk,
        ).unwrap();
        let fee = LeU128::from_u64(5_000);

        let d_np = evaluate_agent_obligation(P64AgentObligationClass::NaturalPerson, Some(&np), &trusted, 100, fee).unwrap();
        assert_eq!((d_np.exempt_zero_fee, d_np.obligation_due, d_np.receipt_flags), (true, LeU128::ZERO, RECEIPT_FLAG_EXEMPT_ZERO_FEE));
        let d_civ = evaluate_agent_obligation(P64AgentObligationClass::NonCommercialCivicResearchEdu, Some(&civic), &trusted, 100, fee).unwrap();
        assert_eq!(d_civ.receipt_flags, RECEIPT_FLAG_EXEMPT_ZERO_FEE | RECEIPT_FLAG_NON_COMMERCIAL_CIVIC);
        assert_eq!(evaluate_agent_obligation(P64AgentObligationClass::NaturalPerson, None, &trusted, 100, fee), Err(RemunerationError::MissingExemptCredential));
        assert_eq!(evaluate_agent_obligation(P64AgentObligationClass::NaturalPerson, Some(&civic), &trusted, 100, fee), Err(RemunerationError::InvalidExemptCredential));
        assert_eq!(evaluate_agent_obligation(P64AgentObligationClass::NaturalPerson, Some(&np), &trusted, 201, fee), Err(RemunerationError::ExpiredCredential));
        assert_eq!(evaluate_agent_obligation(P64AgentObligationClass::NaturalPerson, Some(&np), &[], 100, fee), Err(RemunerationError::UntrustedCredentialIssuer));
        let d_comm = evaluate_agent_obligation(P64AgentObligationClass::CommercialPersonaFicta, None, &[], 100, fee).unwrap();
        let d_org = evaluate_agent_obligation(P64AgentObligationClass::OrganizationalAgent, Some(&np), &trusted, 100, fee).unwrap();
        assert_eq!((d_comm.exempt_zero_fee, d_comm.obligation_due), (false, fee));
        assert_eq!((d_org.exempt_zero_fee, d_org.obligation_due), (false, fee));
    }

    #[test]
    fn axiom2_four_class_pool_conservation_and_residual() {
        assert_eq!(ContributionPoolWeights::new(2_500, 2_500, 2_500, 2_499), Err(RemunerationError::InvalidPoolWeightsSum { got: 9_999 }));
        assert_eq!(ContributionPoolWeights::new(2_500, 2_500, 2_500, 2_501), Err(RemunerationError::InvalidPoolWeightsSum { got: 10_001 }));
        assert_eq!(ContributionPoolWeights::new(u32::MAX, 1, 0, 0), Err(RemunerationError::ArithmeticOverflow));
        let w = ContributionPoolWeights::new(3_333, 3_333, 1_667, 1_667).unwrap();
        for total in 0u64..=100 {
            let s = split_four_class_pool(LeU128::from_u64(total), &w).unwrap();
            assert_eq!(s[0].to_u128() + s[1].to_u128() + s[2].to_u128() + s[3].to_u128(), total as u128);
        }
        assert_eq!(split_four_class_pool(LeU128::from_u64(1), &w).unwrap().map(LeU128::to_u128), [1, 0, 0, 0]);
        let smax = split_four_class_pool(LeU128::from_u128(u128::MAX), &w).unwrap();
        assert_eq!(smax[0].to_u128() + smax[1].to_u128() + smax[2].to_u128() + smax[3].to_u128(), u128::MAX);
    }

    #[test]
    fn axiom3_compute_normalized_u_p64_and_u_q42() {
        assert_eq!(
            (ComputeWeightTier::Micro100m500m.weight(), ComputeWeightTier::Compact08b2b.weight(),
             ComputeWeightTier::Mid4b12b.weight(), ComputeWeightTier::Moe26b35bActive.weight()),
            (1, 4, 16, 32)
        );
        assert_eq!((ComputeWeightTier::from_u8(0), ComputeWeightTier::from_u8(5)), (None, None));
        let spans = [
            SpecialistActivationSpan { tokens_or_cues: 100, alpha_bps: 500, tier: ComputeWeightTier::Micro100m500m },
            SpecialistActivationSpan { tokens_or_cues: 10, alpha_bps: 5_000, tier: ComputeWeightTier::Moe26b35bActive },
            SpecialistActivationSpan { tokens_or_cues: 25, alpha_bps: 2_500, tier: ComputeWeightTier::Compact08b2b },
        ];
        // (50_000 + 1_600_000 + 250_000) / 10_000 = 190
        assert_eq!(compute_u_p64(&spans), Ok(190));
        assert_eq!(
            compute_u_p64(&[SpecialistActivationSpan { tokens_or_cues: 1, alpha_bps: 10_001, tier: ComputeWeightTier::Micro100m500m }]),
            Err(RemunerationError::InvalidAlphaBps)
        );
        let weights = Q42LineageWeights { nquin_weight: 2, n3_rule_weight: 7, hmc_media_uri_weight: 11 };
        assert_eq!(compute_u_q42(&Q42LineageUsage { nquins_resolved: 12, n3_rules_fired: 5, hmc_media_uris_cited: 3 }, &weights), Ok(92));
        assert_eq!(compute_u_q42(&Q42LineageUsage { nquins_resolved: u64::MAX, n3_rules_fired: 1, hmc_media_uris_cited: 0 }, &weights), Err(RemunerationError::ArithmeticOverflow));
    }
}
