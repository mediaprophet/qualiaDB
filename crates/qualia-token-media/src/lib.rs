// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Semantic Token Crest descriptors, `CrestPreset` catalog, `Anchor128`, and pinned DA custody.

#![no_std]
#![forbid(unsafe_code)]

pub mod anchor128;
pub mod da_custody;
pub mod inline_sdf_thumb;
pub mod observatory_nquin;
pub mod sparql_registry;
pub mod vibe_crest_studio;

pub use anchor128::{
    derive_anchor128, rs_correct_single_error, rs_parity_encode, rs_syndromes, rs_verify_codeword,
    verify_anchor128, verify_and_repair_anchor128, Anchor128, AnchorDomain, AnchorError,
};
pub use da_custody::{
    da_custody_signing_message, verify_da_custody_receipt_pinned, DaCustodyReceipt,
    DaMirrorAttestation, DA_CUSTODY_MLDSA_CTX, MIN_DA_CUSTODY_MIRRORS,
};
pub use inline_sdf_thumb::{
    decode_inline_sdf_thumb, derive_inline_sdf_thumb, DecodedInlineSdfThumb,
    INLINE_SDF_HARMONIC_COUNT, RELIEF_FLAG_CALM_BIT, RELIEF_MODE_ACTIVE_SHEEN,
    RELIEF_MODE_ARCHIVED_MATTE, RELIEF_MODE_MATTED_RELIEF, THUMB_SHAPE_DOUBLE_RIPPLE,
    THUMB_SHAPE_HELIX_CROSS, THUMB_SHAPE_INNER_RING,
};
pub use observatory_nquin::{
    encode_registry_entry_nquins, execute_observatory_nquin_query, q_hash_cell, q_hash_token,
    ObservatoryMatch, ObservatoryQuery, ENTRY_NQUIN_COUNT,
};
pub use sparql_registry::{
    check_public_esg_cohort_gate, filter_public_esg_cohorts, format_geosparql11_observatory_query,
    format_sparql12_registry_query, validate_registry_entry, CommonsTokenRegistryEntry,
    RegistryError, StackQueryBuffer, MAX_ENERGY_CLASS, MAX_TRANCHE_CODE, MIN_ENERGY_CLASS,
    MIN_PUBLIC_COHORT_SIZE, REGISTRY_FLAG_PUBLIC_ESG_COHORT, REGISTRY_FLAG_RECOUPED_COMMONS,
    REGISTRY_FLAG_TREATY_EXEMPT, REGISTRY_FLAG_ZERO_PHI, REGISTRY_KNOWN_FLAGS_MASK,
};
pub use vibe_crest_studio::{
    branch_transition_signing_message, compile_vibe_crest_to_tier_a, derive_hardware_min_profile,
    is_valid_branch_transition, transition_crest_ref_branch_q, transition_vibe_crest_state,
    verify_branch_transition_auth, verify_vibe_crest_anchor, BranchTransitionAuth,
    CompiledCrestResult, CrestPhaseState, StudioError, VibeCrestMetaBlock, VibeCrestSpec,
    BRANCH_TRANSITION_MLDSA_CTX, VIBE_CREST_META_MAGIC,
};

use core::mem::{align_of, offset_of, size_of};
use hmc_kit::{
    verify_tier_a_10d, verify_tier_b_hmc, HmcError, VerifiedHmc, STREAM_ID_BIO_POCKET_OR_QUBO_M64,
    STREAM_ID_CREST_MANIFOLD_10D, STREAM_ID_TOKEN_SEMANTICS_Q42, TIER_A_10D_MAX_BYTES,
    TIER_B_HMC_CREST_MAX_BYTES,
};
use ml_dsa::{MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use qualia_vault::{ct_eq_32, encode_mldsa65_vk, q_hash, SLG_ARENA_MAX_BYTES};

use crate::da_custody::is_digest_pinned;

pub const CONTAINER_FORMAT_10D_V2: u8 = 0x01;
pub const CONTAINER_FORMAT_HMC_V1_1: u8 = 0x02;

pub const ACCESS_FLAG_QAC_CHIME: u8 = 1 << 0;
pub const ACCESS_FLAG_CALM_REDUCED_MOTION: u8 = 1 << 1;
pub const ACCESS_FLAG_ANCHOR128_OPTICAL: u8 = 1 << 2;

pub const MAX_BRANCH_Q_STATE: u8 = 3;
pub const MAX_HW_PROFILE: u8 = 5;
pub const MAX_WGSL_STEPS_H0: u16 = 1;
pub const MAX_WGSL_STEPS_H1: u16 = 24;
pub const MAX_WGSL_STEPS_H2: u16 = 64;
pub const MAX_WGSL_STEPS_H3_H5: u16 = 128;
pub const MAX_LIPSCHITZ_Q8_8: u16 = 256;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TokenMediaError {
    NonZeroPadding,
    CalmMotionFlagRequired,
    InvalidBranchState,
    InvalidHardwareProfile,
    ContainerLengthMismatch,
    ContainerDigestMismatch,
    UnsupportedContainerFormat,
    OntologyQhashMismatch,
    MissingIssuerKey,
    UntrustedIssuerPublicKey,
    IssuerKeyDigestMismatch,
    WgslBoundsExceeded,
    UnexpectedBioBrick,
    MissingBioBrick,
    MissingRequiredStream(u8),
    Hmc(HmcError),
    Anchor(AnchorError),
    InsufficientDaThreshold,
    InvalidDaThresholdBounds,
    InvalidShardIndex,
    DuplicateMirrorId,
    DuplicateMirrorPublicKey,
    DuplicateShardIndex,
    InvalidMirrorPublicKey,
    InvalidMirrorSignature,
    DaContainerDigestMismatch,
    MirrorIdKeyMismatch,
    UntrustedMirrorPublicKey,
    StaleDaCustodyReceipt,
    FutureDaCustodyReceipt,
}

impl From<HmcError> for TokenMediaError {
    fn from(e: HmcError) -> Self {
        Self::Hmc(e)
    }
}

impl From<AnchorError> for TokenMediaError {
    fn from(e: AnchorError) -> Self {
        Self::Anchor(e)
    }
}

/// Compact 96-byte Semantic Token Media Descriptor embedded in `qualia-snow` DAG vertices.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SemanticTokenCrestRef {
    pub token_ontology_qhash: u64,
    pub crest_container_blake3: [u8; 32],
    pub inline_sdf_thumb_64: [u8; 32],
    pub container_byte_len: u32,
    pub container_format: u8,
    pub active_branch_q: u8,
    pub hardware_min_profile: u8,
    pub accessibility_flags: u8,
    pub qdnf_locator_hint: u64,
    pub reserved_pad: u64,
}

const _: () = {
    assert!(size_of::<SemanticTokenCrestRef>() == 96 && align_of::<SemanticTokenCrestRef>() == 8);
    assert!(offset_of!(SemanticTokenCrestRef, token_ontology_qhash) == 0);
    assert!(offset_of!(SemanticTokenCrestRef, crest_container_blake3) == 8);
    assert!(offset_of!(SemanticTokenCrestRef, inline_sdf_thumb_64) == 40);
    assert!(offset_of!(SemanticTokenCrestRef, container_byte_len) == 72);
    assert!(offset_of!(SemanticTokenCrestRef, container_format) == 76);
    assert!(offset_of!(SemanticTokenCrestRef, active_branch_q) == 77);
    assert!(offset_of!(SemanticTokenCrestRef, hardware_min_profile) == 78);
    assert!(offset_of!(SemanticTokenCrestRef, accessibility_flags) == 79);
    assert!(offset_of!(SemanticTokenCrestRef, qdnf_locator_hint) == 80);
    assert!(offset_of!(SemanticTokenCrestRef, reserved_pad) == 88);
};

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CrestPreset {
    SoftwareRecoupmentMedallion = 0x01,
    EsgContributionCrystal = 0x02,
    BioregionalStewardshipRipple = 0x03,
    FiscalEscrowSeal = 0x04,
    OpenMedicineHelix = 0x05,
    GuildPatronageEmblem = 0x06,
}

impl CrestPreset {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline]
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            0x01 => Some(Self::SoftwareRecoupmentMedallion),
            0x02 => Some(Self::EsgContributionCrystal),
            0x03 => Some(Self::BioregionalStewardshipRipple),
            0x04 => Some(Self::FiscalEscrowSeal),
            0x05 => Some(Self::OpenMedicineHelix),
            0x06 => Some(Self::GuildPatronageEmblem),
            _ => None,
        }
    }
    #[inline]
    pub const fn ontology_iri(self) -> &'static str {
        match self {
            Self::SoftwareRecoupmentMedallion => "https://ns.civics.au/qualiadb/tokens#SoftwareRecoupmentMedallion",
            Self::EsgContributionCrystal => "https://ns.civics.au/qualiadb/tokens#EsgContributionCrystal",
            Self::BioregionalStewardshipRipple => "https://ns.civics.au/qualiadb/tokens#BioregionalStewardshipRipple",
            Self::FiscalEscrowSeal => "https://ns.civics.au/qualiadb/tokens#FiscalEscrowSeal",
            Self::OpenMedicineHelix => "https://ns.civics.au/qualiadb/tokens#OpenMedicineHelix",
            Self::GuildPatronageEmblem => "https://ns.civics.au/qualiadb/tokens#GuildPatronageEmblem",
        }
    }
    #[inline] pub fn ontology_qhash(self) -> u64 { q_hash(self.ontology_iri()) }
    #[inline]
    pub const fn default_anchor_domain(self) -> AnchorDomain {
        match self {
            Self::FiscalEscrowSeal => AnchorDomain::FiscalSeal,
            Self::GuildPatronageEmblem => AnchorDomain::GuildPatronage,
            _ => AnchorDomain::DidQ42,
        }
    }
}

/// Returns the bounded WGSL step cap for hardware profile `0..=5`
/// (`H0 = 1`, `H1 = 24`, `H2 = 64`, `H3..=H5 = 128`).
#[inline]
pub const fn max_wgsl_steps_for_hw_profile(hw_profile: u8) -> Result<u16, TokenMediaError> {
    match hw_profile {
        0 => Ok(MAX_WGSL_STEPS_H0),
        1 => Ok(MAX_WGSL_STEPS_H1),
        2 => Ok(MAX_WGSL_STEPS_H2),
        3..=5 => Ok(MAX_WGSL_STEPS_H3_H5),
        _ => Err(TokenMediaError::InvalidHardwareProfile),
    }
}

fn check_crest_ref_envelope(crest_ref: &SemanticTokenCrestRef, container_bytes: &[u8]) -> Result<u16, TokenMediaError> {
    if crest_ref.reserved_pad != 0 {
        return Err(TokenMediaError::NonZeroPadding);
    }
    if (crest_ref.accessibility_flags & ACCESS_FLAG_CALM_REDUCED_MOTION) == 0 {
        return Err(TokenMediaError::CalmMotionFlagRequired);
    }
    if crest_ref.active_branch_q > MAX_BRANCH_Q_STATE {
        return Err(TokenMediaError::InvalidBranchState);
    }
    let step_cap = max_wgsl_steps_for_hw_profile(crest_ref.hardware_min_profile)?;
    let decl_len = usize::try_from(crest_ref.container_byte_len).map_err(|_| TokenMediaError::ContainerLengthMismatch)?;
    if decl_len != container_bytes.len() {
        return Err(TokenMediaError::ContainerLengthMismatch);
    }
    let actual_blake3 = *blake3::hash(container_bytes).as_bytes();
    if !ct_eq_32(&crest_ref.crest_container_blake3, &actual_blake3) {
        return Err(TokenMediaError::ContainerDigestMismatch);
    }
    Ok(step_cap)
}

pub(crate) fn validate_tier_a_crest_local(
    crest_ref: &SemanticTokenCrestRef,
    container_bytes: &[u8],
) -> Result<(), TokenMediaError> {
    let step_cap = check_crest_ref_envelope(crest_ref, container_bytes)?;
    if crest_ref.container_format != CONTAINER_FORMAT_10D_V2 {
        return Err(TokenMediaError::UnsupportedContainerFormat);
    }
    if container_bytes.len() > TIER_A_10D_MAX_BYTES {
        return Err(TokenMediaError::Hmc(HmcError::SizeLimitExceeded));
    }
    let hdr = verify_tier_a_10d(container_bytes)?;
    if hdr.max_wgsl_steps > step_cap || hdr.lipschitz_q8_8 > MAX_LIPSCHITZ_Q8_8 {
        return Err(TokenMediaError::WgslBoundsExceeded);
    }
    if hdr.ontology_qhash != crest_ref.token_ontology_qhash {
        return Err(TokenMediaError::OntologyQhashMismatch);
    }
    Ok(())
}

/// Validates a visual Semantic Token Crest (`.10d` v2 `<= 16 KiB` or `.hmc` v1.1 `<= 64 KiB`).
///
/// Unconditionally rejects bio-brick (`0x26`) payloads, requires pinned issuer keys for Tier-B,
/// enforces required `0x20` + `0x21` streams in Tier-B crests, and requires a pinned `3-of-N`
/// `DaCustodyReceipt` (empty pin lists fail closed).
pub fn validate_semantic_token_crest(
    crest_ref: &SemanticTokenCrestRef,
    container_bytes: &[u8],
    issuer_vk: Option<&MlDsaVerifyingKey<MlDsa65>>,
    trusted_issuer_pk_digests: &[[u8; 32]],
    da_receipt: &DaCustodyReceipt<'_>,
    trusted_mirror_pk_digests: &[[u8; 32]],
    now_epoch: u64,
    max_age_secs: u64,
) -> Result<(), TokenMediaError> {
    let step_cap = check_crest_ref_envelope(crest_ref, container_bytes)?;
    match crest_ref.container_format {
        CONTAINER_FORMAT_10D_V2 => {
            if container_bytes.len() > TIER_A_10D_MAX_BYTES {
                return Err(TokenMediaError::Hmc(HmcError::SizeLimitExceeded));
            }
            let hdr = verify_tier_a_10d(container_bytes)?;
            if hdr.max_wgsl_steps > step_cap || hdr.lipschitz_q8_8 > MAX_LIPSCHITZ_Q8_8 {
                return Err(TokenMediaError::WgslBoundsExceeded);
            }
            if hdr.ontology_qhash != crest_ref.token_ontology_qhash {
                return Err(TokenMediaError::OntologyQhashMismatch);
            }
        }
        CONTAINER_FORMAT_HMC_V1_1 => {
            if container_bytes.len() > TIER_B_HMC_CREST_MAX_BYTES {
                return Err(TokenMediaError::Hmc(HmcError::SizeLimitExceeded));
            }
            let vk = issuer_vk.ok_or(TokenMediaError::MissingIssuerKey)?;
            let vk_digest = *blake3::hash(&encode_mldsa65_vk(vk)).as_bytes();
            if !is_digest_pinned(&vk_digest, trusted_issuer_pk_digests) {
                return Err(TokenMediaError::UntrustedIssuerPublicKey);
            }
            let verified = verify_tier_b_hmc(container_bytes, vk)?;
            if !ct_eq_32(&verified.header.issuer_pk_digest, &vk_digest) {
                return Err(TokenMediaError::IssuerKeyDigestMismatch);
            }
            if verified.has_bio_brick
                || verified.chunk_payload(container_bytes, STREAM_ID_BIO_POCKET_OR_QUBO_M64).is_some()
            {
                return Err(TokenMediaError::UnexpectedBioBrick);
            }
            if verified.header.ontology_qhash != crest_ref.token_ontology_qhash {
                return Err(TokenMediaError::OntologyQhashMismatch);
            }
            let sem = verified
                .chunk_payload(container_bytes, STREAM_ID_TOKEN_SEMANTICS_Q42)
                .ok_or(TokenMediaError::MissingRequiredStream(STREAM_ID_TOKEN_SEMANTICS_Q42))?;
            if sem.is_empty() {
                return Err(TokenMediaError::MissingRequiredStream(STREAM_ID_TOKEN_SEMANTICS_Q42));
            }
            let ten_d_slice = verified
                .chunk_payload(container_bytes, STREAM_ID_CREST_MANIFOLD_10D)
                .ok_or(TokenMediaError::MissingRequiredStream(STREAM_ID_CREST_MANIFOLD_10D))?;
            let ten_d_hdr = verify_tier_a_10d(ten_d_slice)?;
            if ten_d_hdr.max_wgsl_steps > step_cap || ten_d_hdr.lipschitz_q8_8 > MAX_LIPSCHITZ_Q8_8 {
                return Err(TokenMediaError::WgslBoundsExceeded);
            }
            if ten_d_hdr.ontology_qhash != crest_ref.token_ontology_qhash {
                return Err(TokenMediaError::OntologyQhashMismatch);
            }
        }
        _ => return Err(TokenMediaError::UnsupportedContainerFormat),
    }
    verify_da_custody_receipt_pinned(
        da_receipt,
        &crest_ref.crest_container_blake3,
        trusted_mirror_pk_digests,
        now_epoch,
        max_age_secs,
    )?;
    Ok(())
}

/// Validates a companion Tier-B `.hmc` v1.1 bio-brick (`0x26`, up to 42 MiB arena cap),
/// keeping large molecular/QUBO payloads strictly disjoint from `<= 64 KiB` visual token crests.
#[allow(clippy::too_many_arguments)]
pub fn validate_bio_brick_hmc(
    crest_ref: &SemanticTokenCrestRef,
    container_bytes: &[u8],
    issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
    trusted_issuer_pk_digests: &[[u8; 32]],
    da_receipt: &DaCustodyReceipt<'_>,
    trusted_mirror_pk_digests: &[[u8; 32]],
    now_epoch: u64,
    max_age_secs: u64,
) -> Result<VerifiedHmc, TokenMediaError> {
    let step_cap = check_crest_ref_envelope(crest_ref, container_bytes)?;
    if crest_ref.container_format != CONTAINER_FORMAT_HMC_V1_1 {
        return Err(TokenMediaError::UnsupportedContainerFormat);
    }
    if container_bytes.len() > SLG_ARENA_MAX_BYTES {
        return Err(TokenMediaError::Hmc(HmcError::SizeLimitExceeded));
    }
    let vk_digest = *blake3::hash(&encode_mldsa65_vk(issuer_vk)).as_bytes();
    if !is_digest_pinned(&vk_digest, trusted_issuer_pk_digests) {
        return Err(TokenMediaError::UntrustedIssuerPublicKey);
    }
    let verified = verify_tier_b_hmc(container_bytes, issuer_vk)?;
    if !ct_eq_32(&verified.header.issuer_pk_digest, &vk_digest) {
        return Err(TokenMediaError::IssuerKeyDigestMismatch);
    }
    if !verified.has_bio_brick
        || verified.chunk_payload(container_bytes, STREAM_ID_BIO_POCKET_OR_QUBO_M64).is_none()
    {
        return Err(TokenMediaError::MissingBioBrick);
    }
    if verified.header.ontology_qhash != crest_ref.token_ontology_qhash {
        return Err(TokenMediaError::OntologyQhashMismatch);
    }
    if let Some(ten_d_slice) = verified.chunk_payload(container_bytes, STREAM_ID_CREST_MANIFOLD_10D) {
        let ten_d_hdr = verify_tier_a_10d(ten_d_slice)?;
        if ten_d_hdr.max_wgsl_steps > step_cap || ten_d_hdr.lipschitz_q8_8 > MAX_LIPSCHITZ_Q8_8 {
            return Err(TokenMediaError::WgslBoundsExceeded);
        }
        if ten_d_hdr.ontology_qhash != crest_ref.token_ontology_qhash {
            return Err(TokenMediaError::OntologyQhashMismatch);
        }
    }
    verify_da_custody_receipt_pinned(
        da_receipt,
        &crest_ref.crest_container_blake3,
        trusted_mirror_pk_digests,
        now_epoch,
        max_age_secs,
    )?;
    Ok(verified)
}

#[cfg(test)]
mod tests;
