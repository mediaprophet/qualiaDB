// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` VibeScript Crest Studio compiler, `q=0..3` authenticated phase transition guard,
//! preserved `VibeCrestMetaBlock`, and `Anchor128` verifier.

use core::mem::{align_of, offset_of, size_of};
use hmc_kit::{
    verify_tier_a_10d, write_tier_a_10d, HmcError, TenDV2Header, MAGIC_10D_V2, SEC_HOLO, SEC_SDFB,
    TEN_D_FLAG_CALM_REDUCED_MOTION, TIER_A_10D_MAX_BYTES,
};
use ml_dsa::{EncodedSignature, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{decode_mldsa65_vk, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN};

use crate::da_custody::is_digest_pinned;
use crate::{
    derive_anchor128, derive_inline_sdf_thumb, validate_tier_a_crest_local, verify_anchor128,
    Anchor128, AnchorDomain, AnchorError, CrestPreset, SemanticTokenCrestRef, TokenMediaError,
    ACCESS_FLAG_ANCHOR128_OPTICAL, ACCESS_FLAG_CALM_REDUCED_MOTION, CONTAINER_FORMAT_10D_V2,
    MAX_LIPSCHITZ_Q8_8, MAX_WGSL_STEPS_H0, MAX_WGSL_STEPS_H1, MAX_WGSL_STEPS_H2,
    MAX_WGSL_STEPS_H3_H5,
};

pub const VIBE_CREST_META_MAGIC: [u8; 4] = *b"Q42V";
pub const VIBE_CREST_META_LEN: usize = 64;
pub const MAX_BRANCH_Q: u8 = 3;
pub const BRANCH_TRANSITION_MLDSA_CTX: &[u8] = b"qualia-token-media/branch-transition/v1";

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CrestPhaseState {
    BranchQ0 = 0,
    BranchQ1 = 1,
    BranchQ2 = 2,
    BranchQ3 = 3,
}

impl CrestPhaseState {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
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
    UnsupportedContainerFormat,
    PayloadTooLarge,
    AnchorVerificationFailed,
    UnauthorizedTransition,
    TransitionContainerMismatch,
    Anchor(AnchorError),
    Hmc(HmcError),
    TokenMedia(TokenMediaError),
}

impl From<AnchorError> for StudioError {
    fn from(e: AnchorError) -> Self { Self::Anchor(e) }
}
impl From<HmcError> for StudioError {
    fn from(e: HmcError) -> Self { Self::Hmc(e) }
}
impl From<TokenMediaError> for StudioError {
    fn from(e: TokenMediaError) -> Self { Self::TokenMedia(e) }
}

/// Pinned `ML-DSA-65` authorization proof required to transition a crest to a higher `q` branch.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BranchTransitionAuth<'a> {
    pub authority_pk: &'a [u8; ML_DSA_65_PK_LEN],
    pub signature: &'a [u8; ML_DSA_65_SIG_LEN],
    pub trusted_authority_pk_digests: &'a [[u8; 32]],
    pub epoch: u64,
}

/// Domain-separated digest signed by the authority key for a `from_q -> to_q` re-sealing transition.
pub fn branch_transition_signing_message(
    ontology_qhash: u64,
    prev_container_blake3: &[u8; 32],
    next_container_blake3: &[u8; 32],
    from_q: u8,
    to_q: u8,
    epoch: u64,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-token-media/branch-transition-msg/v1\0");
    h.update(&ontology_qhash.to_le_bytes());
    h.update(prev_container_blake3);
    h.update(next_container_blake3);
    h.update(&[from_q, to_q]);
    h.update(&epoch.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Verifies a pinned `ML-DSA-65` transition proof (empty pin lists fail closed).
pub fn verify_branch_transition_auth(
    auth: &BranchTransitionAuth<'_>,
    ontology_qhash: u64,
    prev_container_blake3: &[u8; 32],
    next_container_blake3: &[u8; 32],
    from_q: u8,
    to_q: u8,
) -> Result<(), StudioError> {
    let pk_digest = *blake3::hash(auth.authority_pk).as_bytes();
    if !is_digest_pinned(&pk_digest, auth.trusted_authority_pk_digests) {
        return Err(StudioError::UnauthorizedTransition);
    }
    let vk = decode_mldsa65_vk(auth.authority_pk).map_err(|_| StudioError::UnauthorizedTransition)?;
    let enc_sig = EncodedSignature::<MlDsa65>::try_from(auth.signature.as_slice())
        .map_err(|_| StudioError::UnauthorizedTransition)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig).ok_or(StudioError::UnauthorizedTransition)?;
    let msg = branch_transition_signing_message(
        ontology_qhash,
        prev_container_blake3,
        next_container_blake3,
        from_q,
        to_q,
        auth.epoch,
    );
    if !vk.verify_with_context(&msg, BRANCH_TRANSITION_MLDSA_CTX, &sig) {
        return Err(StudioError::UnauthorizedTransition);
    }
    Ok(())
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

/// 64-byte deterministic Tier-A `.10d` metadata block preserving `Q42EMF64` bands and `Anchor128`.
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
    assert!(size_of::<VibeCrestMetaBlock>() == VIBE_CREST_META_LEN && align_of::<VibeCrestMetaBlock>() == 8);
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

    pub fn try_from_slice(s: &[u8]) -> Option<Self> {
        let b: &[u8; 64] = s.get(..64)?.try_into().ok()?;
        let magic = [b[0], b[1], b[2], b[3]];
        if magic != VIBE_CREST_META_MAGIC || b[7] != 0 {
            return None;
        }
        let mut spectral_band_q16 = [0u16; 4];
        for (i, slot) in spectral_band_q16.iter_mut().enumerate() {
            let o = 8 + i * 2;
            *slot = u16::from_le_bytes([b[o], b[o + 1]]);
        }
        let mut anchor_codeword = [0u8; 16];
        anchor_codeword.copy_from_slice(&b[16..32]);
        let mut vibe_source_digest = [0u8; 32];
        vibe_source_digest.copy_from_slice(&b[32..64]);
        Some(Self {
            magic, preset_code: b[4], branch_q: b[5], anchor_domain: b[6], reserved_pad: b[7],
            spectral_band_q16, anchor_codeword, vibe_source_digest,
        })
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

/// Derives the minimum `AnvilHwProfile` (`0`, `1`, `2`, or `3`) capable of evaluating `max_wgsl_steps`.
///
/// Unified step caps: `H0 <= 1`, `H1 <= 24`, `H2 <= 64`, `H3..=H5 <= 128`.
#[inline]
pub const fn derive_hardware_min_profile(max_wgsl_steps: u16) -> Result<u8, StudioError> {
    if max_wgsl_steps <= MAX_WGSL_STEPS_H0 {
        Ok(0)
    } else if max_wgsl_steps <= MAX_WGSL_STEPS_H1 {
        Ok(1)
    } else if max_wgsl_steps <= MAX_WGSL_STEPS_H2 {
        Ok(2)
    } else if max_wgsl_steps <= MAX_WGSL_STEPS_H3_H5 {
        Ok(3)
    } else {
        Err(StudioError::WgslBoundsExceeded)
    }
}

/// Compiles a VibeScript crest specification to a Tier-A `.10d` v2 container, always preserving
/// the 64-byte [`VibeCrestMetaBlock`] (`Anchor128` + spectral bands) ahead of `manifold_payload`.
///
/// Note: Local compilation performs structural Tier-A checks; admission requires calling
/// [`crate::validate_semantic_token_crest`] with a pinned `3-of-N` `DaCustodyReceipt`.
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
    if spec.lipschitz_q8_8 > MAX_LIPSCHITZ_Q8_8 {
        return Err(StudioError::WgslBoundsExceeded);
    }
    let hardware_min_profile = derive_hardware_min_profile(spec.max_wgsl_steps)?;
    let combined_payload_len = VIBE_CREST_META_LEN
        .checked_add(manifold_payload.len())
        .ok_or(StudioError::PayloadTooLarge)?;
    if 64usize.checked_add(combined_payload_len).ok_or(StudioError::PayloadTooLarge)?
        > TIER_A_10D_MAX_BYTES
    {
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
    let mut combined = [0u8; TIER_A_10D_MAX_BYTES];
    combined[..VIBE_CREST_META_LEN].copy_from_slice(&meta_block.to_le_bytes());
    combined[VIBE_CREST_META_LEN..combined_payload_len].copy_from_slice(manifold_payload);

    let hdr = TenDV2Header {
        magic: MAGIC_10D_V2, version: 2, flags: TEN_D_FLAG_CALM_REDUCED_MOTION,
        section_tag: spec.section_tag, max_wgsl_steps: spec.max_wgsl_steps,
        lipschitz_q8_8: spec.lipschitz_q8_8, attractor_count: spec.attractor_count,
        branch_count: spec.branch_count, payload_len: 0, reserved_pad: 0,
        ontology_qhash: qhash, payload_blake3: [0u8; 32],
    };
    let container_len = write_tier_a_10d(hdr, &combined[..combined_payload_len], out)?;
    let container_blake3 = *blake3::hash(&out[..container_len]).as_bytes();
    let crest_ref = SemanticTokenCrestRef {
        token_ontology_qhash: qhash,
        crest_container_blake3: container_blake3,
        inline_sdf_thumb_64: derive_inline_sdf_thumb(spec.preset, qhash, spec.branch_q),
        container_byte_len: u32::try_from(container_len).map_err(|_| StudioError::PayloadTooLarge)?,
        container_format: CONTAINER_FORMAT_10D_V2,
        active_branch_q: spec.branch_q,
        hardware_min_profile,
        accessibility_flags: spec.accessibility_flags | ACCESS_FLAG_ANCHOR128_OPTICAL,
        qdnf_locator_hint: spec.qdnf_locator_hint,
        reserved_pad: 0,
    };
    validate_tier_a_crest_local(&crest_ref, &out[..container_len])?;
    Ok(CompiledCrestResult { crest_ref, anchor, container_len })
}

/// Transitions `spec` forward to `target_q`, re-compiles `.10d` v2, and requires a pinned
/// `ML-DSA-65` authorization signature binding `prev_container_blake3 -> next_container_blake3`.
pub fn transition_vibe_crest_state(
    spec: &mut VibeCrestSpec,
    target_q: u8,
    prev_container_blake3: &[u8; 32],
    manifold_payload: &[u8],
    auth: &BranchTransitionAuth<'_>,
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
    let res = match compile_vibe_crest_to_tier_a(spec, manifold_payload, out) {
        Ok(r) => r,
        Err(err) => {
            spec.branch_q = prev_q;
            return Err(err);
        }
    };
    if let Err(err) = verify_branch_transition_auth(
        auth,
        res.crest_ref.token_ontology_qhash,
        prev_container_blake3,
        &res.crest_ref.crest_container_blake3,
        prev_q,
        target_q,
    ) {
        out[..res.container_len].fill(0);
        spec.branch_q = prev_q;
        return Err(err);
    }
    Ok(res)
}

/// Re-seals `crest_ref` onto `new_container_bytes` for a forward `q` branch transition only after
/// verifying structural bounds, metadata branch consistency, and a pinned `ML-DSA-65` auth proof.
pub fn transition_crest_ref_branch_q(
    crest_ref: &mut SemanticTokenCrestRef,
    preset: CrestPreset,
    target_q: u8,
    new_container_bytes: &[u8],
    auth: &BranchTransitionAuth<'_>,
) -> Result<(), StudioError> {
    if target_q > MAX_BRANCH_Q || crest_ref.active_branch_q > MAX_BRANCH_Q {
        return Err(StudioError::InvalidPhaseState);
    }
    if !is_valid_branch_transition(crest_ref.active_branch_q, target_q) {
        return Err(StudioError::InvalidStateTransition);
    }
    if crest_ref.container_format != CONTAINER_FORMAT_10D_V2 {
        return Err(StudioError::UnsupportedContainerFormat);
    }
    if preset.ontology_qhash() != crest_ref.token_ontology_qhash {
        return Err(StudioError::TransitionContainerMismatch);
    }
    let hdr = verify_tier_a_10d(new_container_bytes)?;
    if hdr.ontology_qhash != crest_ref.token_ontology_qhash {
        return Err(StudioError::TransitionContainerMismatch);
    }
    let next_hw_min = derive_hardware_min_profile(hdr.max_wgsl_steps)?;
    if hdr.lipschitz_q8_8 > MAX_LIPSCHITZ_Q8_8 {
        return Err(StudioError::WgslBoundsExceeded);
    }
    if let Some(meta) = VibeCrestMetaBlock::try_from_slice(&new_container_bytes[64..]) {
        if meta.preset_code != preset.as_u8() || meta.branch_q != target_q {
            return Err(StudioError::TransitionContainerMismatch);
        }
        let anchor_domain = AnchorDomain::from_u8(meta.anchor_domain)
            .ok_or(StudioError::AnchorVerificationFailed)?;
        let anchor = Anchor128::from_bytes(&meta.anchor_codeword);
        verify_anchor128(&anchor, anchor_domain)?;
    } else {
        return Err(StudioError::TransitionContainerMismatch);
    }
    let next_blake3 = *blake3::hash(new_container_bytes).as_bytes();
    verify_branch_transition_auth(
        auth,
        crest_ref.token_ontology_qhash,
        &crest_ref.crest_container_blake3,
        &next_blake3,
        crest_ref.active_branch_q,
        target_q,
    )?;
    crest_ref.active_branch_q = target_q;
    crest_ref.crest_container_blake3 = next_blake3;
    crest_ref.container_byte_len =
        u32::try_from(new_container_bytes.len()).map_err(|_| StudioError::PayloadTooLarge)?;
    crest_ref.hardware_min_profile = next_hw_min;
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
    use qualia_vault::{encode_mldsa65_vk, VaultBranch, VaultMasterSeed};

    #[test]
    fn transition_crest_ref_rejects_corrupted_anchor128_and_aligns_hw_caps() {
        assert_eq!(derive_hardware_min_profile(1), Ok(0));
        assert_eq!(derive_hardware_min_profile(24), Ok(1));
        assert_eq!(derive_hardware_min_profile(64), Ok(2));
        assert_eq!(derive_hardware_min_profile(128), Ok(3));
        assert_eq!(derive_hardware_min_profile(129), Err(StudioError::WgslBoundsExceeded));

        let spec0 = VibeCrestSpec {
            preset: CrestPreset::FiscalEscrowSeal, anchor_domain: AnchorDomain::FiscalSeal,
            subject_digest: [0x22; 32], branch_q: 0, section_tag: SEC_HOLO, max_wgsl_steps: 24,
            lipschitz_q8_8: 256, attractor_count: 2, branch_count: 2,
            accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION,
            spectral_band_q16: [4800, 5200, 5600, 6000], qdnf_locator_hint: 7, vibe_source_digest: [0x11; 32],
        };
        let mut buf0 = [0u8; 512];
        let mut c0 = compile_vibe_crest_to_tier_a(&spec0, &[0x55; 32], &mut buf0).unwrap();
        assert_eq!(c0.crest_ref.hardware_min_profile, 1);

        let mut bad_meta = VibeCrestMetaBlock::try_from_slice(&buf0[64..c0.container_len]).unwrap();
        bad_meta.branch_q = 1;
        bad_meta.anchor_codeword[3] ^= 0xFF;
        let mut bad_payload = [0u8; 96];
        bad_payload[..64].copy_from_slice(&bad_meta.to_le_bytes());
        bad_payload[64..].copy_from_slice(&[0x55; 32]);
        let mut buf1 = [0u8; 512];
        let hdr1 = TenDV2Header {
            magic: MAGIC_10D_V2, version: 2, flags: TEN_D_FLAG_CALM_REDUCED_MOTION,
            section_tag: SEC_HOLO, max_wgsl_steps: 24, lipschitz_q8_8: 256,
            attractor_count: 2, branch_count: 2, payload_len: 0, reserved_pad: 0,
            ontology_qhash: c0.crest_ref.token_ontology_qhash, payload_blake3: [0u8; 32],
        };
        let len1 = write_tier_a_10d(hdr1, &bad_payload, &mut buf1).unwrap();
        let next_b3 = *blake3::hash(&buf1[..len1]).as_bytes();
        let (sk, vk) = VaultMasterSeed::from_bytes([0x44; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"t");
        let pk = encode_mldsa65_vk(&vk);
        let pin = *blake3::hash(&pk).as_bytes();
        let msg = branch_transition_signing_message(c0.crest_ref.token_ontology_qhash, &c0.crest_ref.crest_container_blake3, &next_b3, 0, 1, 9);
        let sig = sk.sign_deterministic(&msg, BRANCH_TRANSITION_MLDSA_CTX).unwrap();
        let mut sig_b = [0u8; ML_DSA_65_SIG_LEN];
        sig_b.copy_from_slice(sig.encode().as_slice());
        let auth = BranchTransitionAuth { authority_pk: &pk, signature: &sig_b, trusted_authority_pk_digests: &[pin], epoch: 9 };
        let res = transition_crest_ref_branch_q(&mut c0.crest_ref, CrestPreset::FiscalEscrowSeal, 1, &buf1[..len1], &auth);
        assert_eq!(res, Err(StudioError::Anchor(AnchorError::ParityCheckFailed)));
    }
}
