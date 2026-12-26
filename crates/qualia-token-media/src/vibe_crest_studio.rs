// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` VibeScript Crest Studio compiler, `q=0..3` phase transition guard, and `Anchor128` verifier.

use core::mem::{align_of, offset_of, size_of};
use hmc_kit::{
    write_tier_a_10d, HmcError, TenDV2Header, MAGIC_10D_V2, SEC_HOLO, SEC_SDFB,
    TEN_D_FLAG_CALM_REDUCED_MOTION, TIER_A_10D_MAX_BYTES,
};

use crate::{
    derive_anchor128, derive_inline_sdf_thumb, validate_semantic_token_crest, verify_anchor128,
    Anchor128, AnchorDomain, AnchorError, CrestPreset, SemanticTokenCrestRef, TokenMediaError,
    ACCESS_FLAG_ANCHOR128_OPTICAL, ACCESS_FLAG_CALM_REDUCED_MOTION, CONTAINER_FORMAT_10D_V2,
    MAX_LIPSCHITZ_Q8_8, MAX_WGSL_STEPS_H4_H5,
};

pub const VIBE_CREST_META_MAGIC: [u8; 4] = *b"Q42V";
pub const MAX_BRANCH_Q: u8 = 3;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CrestPhaseState {
    BranchQ0 = 0,
    BranchQ1 = 1,
    BranchQ2 = 2,
    BranchQ3 = 3,
}

impl CrestPhaseState {
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[inline]
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::BranchQ0),
            1 => Some(Self::BranchQ1),
            2 => Some(Self::BranchQ2),
            3 => Some(Self::BranchQ3),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StudioError {
    InvalidPhaseState,
    InvalidStateTransition,
    CalmMotionFlagRequired,
    WgslBoundsExceeded,
    UnsupportedSectionTag,
    PayloadTooLarge,
    AnchorVerificationFailed,
    Anchor(AnchorError),
    Hmc(HmcError),
    TokenMedia(TokenMediaError),
}

impl From<AnchorError> for StudioError {
    fn from(e: AnchorError) -> Self {
        Self::Anchor(e)
    }
}

impl From<HmcError> for StudioError {
    fn from(e: HmcError) -> Self {
        Self::Hmc(e)
    }
}

impl From<TokenMediaError> for StudioError {
    fn from(e: TokenMediaError) -> Self {
        Self::TokenMedia(e)
    }
}

/// Authored VibeScript crest parameters mapped to fixed-point `#![no_std]` Tier-A `.10d` synthesis.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct VibeCrestSpec {
    pub preset: CrestPreset,
    pub anchor_domain: AnchorDomain,
    pub subject_digest: [u8; 32],
    pub branch_q: u8,
    pub section_tag: u16,
    pub max_wgsl_steps: u16,
    pub lipschitz_q8_8: u16,
    pub attractor_count: u8,
    pub branch_count: u8,
    pub accessibility_flags: u8,
    pub spectral_band_q16: [u16; 4],
    pub qdnf_locator_hint: u64,
    pub vibe_source_digest: [u8; 32],
}

/// 64-byte deterministic Tier-A `.10d` fallback payload encoding `Q42EMF64` fixed-point bands and `Anchor128`.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct VibeCrestMetaBlock {
    pub magic: [u8; 4],
    pub preset_code: u8,
    pub branch_q: u8,
    pub anchor_domain: u8,
    pub reserved_pad: u8,
    pub spectral_band_q16: [u16; 4],
    pub anchor_codeword: [u8; 16],
    pub vibe_source_digest: [u8; 32],
}

const _: () = {
    assert!(size_of::<VibeCrestMetaBlock>() == 64 && align_of::<VibeCrestMetaBlock>() == 8);
    assert!(offset_of!(VibeCrestMetaBlock, magic) == 0);
    assert!(offset_of!(VibeCrestMetaBlock, preset_code) == 4);
    assert!(offset_of!(VibeCrestMetaBlock, spectral_band_q16) == 8);
    assert!(offset_of!(VibeCrestMetaBlock, anchor_codeword) == 16);
    assert!(offset_of!(VibeCrestMetaBlock, vibe_source_digest) == 32);
};

impl VibeCrestMetaBlock {
    pub fn to_le_bytes(&self) -> [u8; 64] {
        let mut o = [0u8; 64];
        o[0..4].copy_from_slice(&self.magic);
        o[4] = self.preset_code;
        o[5] = self.branch_q;
        o[6] = self.anchor_domain;
        o[7] = self.reserved_pad;
        for (i, band) in self.spectral_band_q16.iter().enumerate() {
            let start = 8 + i * 2;
            o[start..start + 2].copy_from_slice(&band.to_le_bytes());
        }
        o[16..32].copy_from_slice(&self.anchor_codeword);
        o[32..64].copy_from_slice(&self.vibe_source_digest);
        o
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CompiledCrestResult {
    pub crest_ref: SemanticTokenCrestRef,
    pub anchor: Anchor128,
    pub container_len: usize,
}

#[inline]
pub const fn is_valid_branch_transition(from_q: u8, to_q: u8) -> bool {
    from_q <= MAX_BRANCH_Q && to_q <= MAX_BRANCH_Q && to_q > from_q
}

pub fn compile_vibe_crest_to_tier_a(
    spec: &VibeCrestSpec,
    manifold_payload: &[u8],
    out: &mut [u8],
) -> Result<CompiledCrestResult, StudioError> {
    if spec.branch_q > MAX_BRANCH_Q {
        return Err(StudioError::InvalidPhaseState);
    }
    if (spec.accessibility_flags & ACCESS_FLAG_CALM_REDUCED_MOTION) == 0 {
        return Err(StudioError::CalmMotionFlagRequired);
    }
    if spec.section_tag != SEC_HOLO && spec.section_tag != SEC_SDFB {
        return Err(StudioError::UnsupportedSectionTag);
    }
    if spec.max_wgsl_steps > MAX_WGSL_STEPS_H4_H5 || spec.lipschitz_q8_8 > MAX_LIPSCHITZ_Q8_8 {
        return Err(StudioError::WgslBoundsExceeded);
    }
    if 64usize.saturating_add(manifold_payload.len()) > TIER_A_10D_MAX_BYTES {
        return Err(StudioError::PayloadTooLarge);
    }

    let qhash = spec.preset.ontology_qhash();
    let anchor = derive_anchor128(spec.anchor_domain, &spec.subject_digest, qhash, spec.branch_q);

    let meta_block = VibeCrestMetaBlock {
        magic: VIBE_CREST_META_MAGIC,
        preset_code: spec.preset.as_u8(),
        branch_q: spec.branch_q,
        anchor_domain: spec.anchor_domain.as_u8(),
        reserved_pad: 0,
        spectral_band_q16: spec.spectral_band_q16,
        anchor_codeword: anchor.to_bytes(),
        vibe_source_digest: spec.vibe_source_digest,
    };
    let meta_bytes = meta_block.to_le_bytes();
    let payload: &[u8] = if manifold_payload.is_empty() {
        &meta_bytes
    } else {
        manifold_payload
    };

    let hdr = TenDV2Header {
        magic: MAGIC_10D_V2,
        version: 2,
        flags: TEN_D_FLAG_CALM_REDUCED_MOTION,
        section_tag: spec.section_tag,
        max_wgsl_steps: spec.max_wgsl_steps,
        lipschitz_q8_8: spec.lipschitz_q8_8,
        attractor_count: spec.attractor_count,
        branch_count: spec.branch_count,
        payload_len: 0,
        reserved_pad: 0,
        ontology_qhash: qhash,
        payload_blake3: [0u8; 32],
    };
    let container_len = write_tier_a_10d(hdr, payload, out)?;
    let container_blake3 = *blake3::hash(&out[..container_len]).as_bytes();

    let crest_ref = SemanticTokenCrestRef {
        token_ontology_qhash: qhash,
        crest_container_blake3: container_blake3,
        inline_sdf_thumb_64: derive_inline_sdf_thumb(spec.preset, qhash, spec.branch_q),
        container_byte_len: u32::try_from(container_len).map_err(|_| StudioError::PayloadTooLarge)?,
        container_format: CONTAINER_FORMAT_10D_V2,
        active_branch_q: spec.branch_q,
        hardware_min_profile: 0,
        accessibility_flags: spec.accessibility_flags | ACCESS_FLAG_ANCHOR128_OPTICAL,
        qdnf_locator_hint: spec.qdnf_locator_hint,
        reserved_pad: 0,
    };

    validate_semantic_token_crest(&crest_ref, &out[..container_len], None, None)?;
    Ok(CompiledCrestResult {
        crest_ref,
        anchor,
        container_len,
    })
}

pub fn transition_vibe_crest_state(
    spec: &mut VibeCrestSpec,
    target_q: u8,
    manifold_payload: &[u8],
    out: &mut [u8],
) -> Result<CompiledCrestResult, StudioError> {
    if target_q > MAX_BRANCH_Q || spec.branch_q > MAX_BRANCH_Q {
        return Err(StudioError::InvalidPhaseState);
    }
    if !is_valid_branch_transition(spec.branch_q, target_q) {
        return Err(StudioError::InvalidStateTransition);
    }
    let prev_q = spec.branch_q;
    spec.branch_q = target_q;
    match compile_vibe_crest_to_tier_a(spec, manifold_payload, out) {
        Ok(res) => Ok(res),
        Err(err) => {
            spec.branch_q = prev_q;
            Err(err)
        }
    }
}

pub fn transition_crest_ref_branch_q(
    crest_ref: &mut SemanticTokenCrestRef,
    preset: CrestPreset,
    target_q: u8,
) -> Result<(), StudioError> {
    if target_q > MAX_BRANCH_Q || crest_ref.active_branch_q > MAX_BRANCH_Q {
        return Err(StudioError::InvalidPhaseState);
    }
    if !is_valid_branch_transition(crest_ref.active_branch_q, target_q) {
        return Err(StudioError::InvalidStateTransition);
    }
    crest_ref.active_branch_q = target_q;
    crest_ref.inline_sdf_thumb_64 =
        derive_inline_sdf_thumb(preset, crest_ref.token_ontology_qhash, target_q);
    Ok(())
}

pub fn verify_vibe_crest_anchor(anchor: &Anchor128, spec: &VibeCrestSpec) -> Result<(), StudioError> {
    if spec.branch_q > MAX_BRANCH_Q {
        return Err(StudioError::InvalidPhaseState);
    }
    verify_anchor128(anchor, spec.anchor_domain)?;
    let expected = derive_anchor128(
        spec.anchor_domain,
        &spec.subject_digest,
        spec.preset.ontology_qhash(),
        spec.branch_q,
    );
    if anchor.to_bytes() != expected.to_bytes() {
        return Err(StudioError::AnchorVerificationFailed);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_spec(preset: CrestPreset, domain: AnchorDomain) -> VibeCrestSpec {
        VibeCrestSpec {
            preset,
            anchor_domain: domain,
            subject_digest: [0x5Au8; 32],
            branch_q: 0,
            section_tag: SEC_HOLO,
            max_wgsl_steps: 64,
            lipschitz_q8_8: 256,
            attractor_count: 4,
            branch_count: 4,
            accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION | ACCESS_FLAG_ANCHOR128_OPTICAL,
            spectral_band_q16: [4850, 5200, 5900, 6500],
            qdnf_locator_hint: 0x0100,
            vibe_source_digest: [0x33u8; 32],
        }
    }

    #[test]
    fn studio_compile_transition_q0_to_q2_and_anchor_verify() {
        let mut spec = sample_spec(CrestPreset::SoftwareRecoupmentMedallion, AnchorDomain::DidQ42);
        let mut buf = [0u8; 512];
        let compiled_q0 = compile_vibe_crest_to_tier_a(&spec, &[], &mut buf).unwrap();
        assert!(compiled_q0.container_len <= TIER_A_10D_MAX_BYTES);
        assert_eq!(compiled_q0.crest_ref.active_branch_q, 0);
        assert!(verify_vibe_crest_anchor(&compiled_q0.anchor, &spec).is_ok());

        let compiled_q2 = transition_vibe_crest_state(&mut spec, 2, &[], &mut buf).unwrap();
        assert_eq!(compiled_q2.crest_ref.active_branch_q, 2);
        assert_ne!(compiled_q0.anchor.to_bytes(), compiled_q2.anchor.to_bytes());
        assert!(verify_vibe_crest_anchor(&compiled_q2.anchor, &spec).is_ok());

        // Reject backward transition q=2 -> q=0 and self-transition q=2 -> q=2 and out-of-range q=4
        assert_eq!(
            transition_vibe_crest_state(&mut spec, 0, &[], &mut buf),
            Err(StudioError::InvalidStateTransition)
        );
        assert_eq!(
            transition_vibe_crest_state(&mut spec, 2, &[], &mut buf),
            Err(StudioError::InvalidStateTransition)
        );
        assert_eq!(
            transition_vibe_crest_state(&mut spec, 4, &[], &mut buf),
            Err(StudioError::InvalidPhaseState)
        );
        assert_eq!(spec.branch_q, 2);
    }

    #[test]
    fn studio_rejects_oversize_payload_and_tampered_anchor() {
        let spec = sample_spec(CrestPreset::FiscalEscrowSeal, AnchorDomain::FiscalSeal);
        let mut buf = [0u8; TIER_A_10D_MAX_BYTES + 128];
        let oversized = [0xAAu8; TIER_A_10D_MAX_BYTES];
        assert_eq!(
            compile_vibe_crest_to_tier_a(&spec, &oversized, &mut buf),
            Err(StudioError::PayloadTooLarge)
        );

        let compiled = compile_vibe_crest_to_tier_a(&spec, &[0x7Eu8; 128], &mut buf).unwrap();
        assert!(compiled.container_len <= TIER_A_10D_MAX_BYTES);
        let mut tampered_anchor = compiled.anchor;
        tampered_anchor.payload[3] ^= 0x01;
        assert_eq!(
            verify_vibe_crest_anchor(&tampered_anchor, &spec),
            Err(StudioError::Anchor(AnchorError::ParityCheckFailed))
        );
    }
}
