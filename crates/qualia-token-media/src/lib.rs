// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Semantic Token Crest descriptors, `CrestPreset` catalog, `Anchor128`, and 3-of-N DA verification.

#![no_std]
#![forbid(unsafe_code)]

pub mod anchor128;
pub mod sparql_registry;
pub mod vibe_crest_studio;

pub use anchor128::{
    derive_anchor128, rs_parity_encode, rs_verify_codeword, verify_anchor128, Anchor128,
    AnchorDomain, AnchorError,
};
pub use sparql_registry::{
    check_public_esg_cohort_gate, filter_public_esg_cohorts, format_geosparql11_observatory_query,
    format_sparql12_registry_query, validate_registry_entry, CommonsTokenRegistryEntry,
    RegistryError, StackQueryBuffer, MIN_PUBLIC_COHORT_SIZE, REGISTRY_FLAG_PUBLIC_ESG_COHORT,
    REGISTRY_FLAG_RECOUPED_COMMONS, REGISTRY_FLAG_TREATY_EXEMPT, REGISTRY_FLAG_ZERO_PHI,
};
pub use vibe_crest_studio::{
    compile_vibe_crest_to_tier_a, is_valid_branch_transition, transition_crest_ref_branch_q,
    transition_vibe_crest_state, verify_vibe_crest_anchor, CompiledCrestResult, CrestPhaseState,
    StudioError, VibeCrestMetaBlock, VibeCrestSpec,
};

use core::mem::{align_of, offset_of, size_of};
use hmc_kit::{
    verify_tier_a_10d, verify_tier_b_hmc, HmcError, STREAM_ID_CREST_MANIFOLD_10D,
    TIER_A_10D_MAX_BYTES,
};
use ml_dsa::{EncodedSignature, MlDsa65, Signature as MlDsaSignature, VerifyingKey as MlDsaVerifyingKey};
use qualia_vault::{
    ct_eq_32, decode_mldsa65_vk, encode_mldsa65_vk, q_hash, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

pub const CONTAINER_FORMAT_10D_V2: u8 = 0x01;
pub const CONTAINER_FORMAT_HMC_V1_1: u8 = 0x02;

pub const ACCESS_FLAG_QAC_CHIME: u8 = 1 << 0;
pub const ACCESS_FLAG_CALM_REDUCED_MOTION: u8 = 1 << 1;
pub const ACCESS_FLAG_ANCHOR128_OPTICAL: u8 = 1 << 2;

pub const MAX_WGSL_STEPS_H0: u16 = 24;
pub const MAX_WGSL_STEPS_H1_H3: u16 = 64;
pub const MAX_WGSL_STEPS_H4_H5: u16 = 128;
pub const MAX_LIPSCHITZ_Q8_8: u16 = 256;

pub const MIN_DA_CUSTODY_MIRRORS: u8 = 3;
pub const DA_CUSTODY_MLDSA_CTX: &[u8] = b"qualia-token-media/da-custody/v1";

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TokenMediaError {
    NonZeroPadding,
    CalmMotionFlagRequired,
    ContainerLengthMismatch,
    ContainerDigestMismatch,
    UnsupportedContainerFormat,
    OntologyQhashMismatch,
    MissingIssuerKey,
    IssuerKeyDigestMismatch,
    WgslBoundsExceeded,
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
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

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

    #[inline]
    pub fn ontology_qhash(self) -> u64 {
        q_hash(self.ontology_iri())
    }

    #[inline]
    pub const fn default_anchor_domain(self) -> AnchorDomain {
        match self {
            Self::FiscalEscrowSeal => AnchorDomain::FiscalSeal,
            Self::GuildPatronageEmblem => AnchorDomain::GuildPatronage,
            _ => AnchorDomain::DidQ42,
        }
    }
}

pub fn derive_inline_sdf_thumb(preset: CrestPreset, ontology_qhash: u64, branch_q: u8) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-token-media/inline-sdf-thumb-64/v1\0");
    h.update(&[preset.as_u8(), branch_q]);
    h.update(&ontology_qhash.to_le_bytes());
    let mut out = *h.finalize().as_bytes();
    out[0] = preset.as_u8();
    out[1] = branch_q;
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DaMirrorAttestation {
    pub mirror_id: [u8; 32],
    pub shard_index: u8,
    pub mirror_pk: [u8; ML_DSA_65_PK_LEN],
    pub signature: [u8; ML_DSA_65_SIG_LEN],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DaCustodyReceipt<'a> {
    pub container_blake3: [u8; 32],
    pub threshold_k: u8,
    pub total_shards_m: u8,
    pub issued_epoch: u64,
    pub attestations: &'a [DaMirrorAttestation],
}

pub fn da_custody_signing_message(
    container_blake3: &[u8; 32],
    threshold_k: u8,
    total_shards_m: u8,
    issued_epoch: u64,
    mirror_id: &[u8; 32],
    shard_index: u8,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-token-media/da-custody-msg/v1\0");
    h.update(container_blake3);
    h.update(&[threshold_k, total_shards_m, shard_index]);
    h.update(&issued_epoch.to_le_bytes());
    h.update(mirror_id);
    *h.finalize().as_bytes()
}

fn verify_da_custody_receipt_inner(
    receipt: &DaCustodyReceipt<'_>,
    expected_container_blake3: &[u8; 32],
    trusted_mirror_pk_digests: Option<&[[u8; 32]]>,
) -> Result<(), TokenMediaError> {
    if !ct_eq_32(&receipt.container_blake3, expected_container_blake3) {
        return Err(TokenMediaError::DaContainerDigestMismatch);
    }
    if receipt.threshold_k < MIN_DA_CUSTODY_MIRRORS || receipt.threshold_k > receipt.total_shards_m {
        return Err(TokenMediaError::InvalidDaThresholdBounds);
    }
    if receipt.attestations.len() < usize::from(receipt.threshold_k) {
        return Err(TokenMediaError::InsufficientDaThreshold);
    }
    for (i, att) in receipt.attestations.iter().enumerate() {
        if att.shard_index >= receipt.total_shards_m {
            return Err(TokenMediaError::InvalidShardIndex);
        }
        for prev in &receipt.attestations[..i] {
            if ct_eq_32(&att.mirror_id, &prev.mirror_id) {
                return Err(TokenMediaError::DuplicateMirrorId);
            }
            if att.mirror_pk == prev.mirror_pk {
                return Err(TokenMediaError::DuplicateMirrorPublicKey);
            }
            if att.shard_index == prev.shard_index {
                return Err(TokenMediaError::DuplicateShardIndex);
            }
        }
        let pk_digest = *blake3::hash(&att.mirror_pk).as_bytes();
        if !ct_eq_32(&att.mirror_id, &pk_digest) {
            return Err(TokenMediaError::MirrorIdKeyMismatch);
        }
        if let Some(pins) = trusted_mirror_pk_digests {
            let mut trusted = false;
            for pin in pins {
                trusted |= ct_eq_32(pin, &pk_digest);
            }
            if !trusted {
                return Err(TokenMediaError::UntrustedMirrorPublicKey);
            }
        }
        let vk = decode_mldsa65_vk(&att.mirror_pk).map_err(|_| TokenMediaError::InvalidMirrorPublicKey)?;
        let enc_sig = EncodedSignature::<MlDsa65>::try_from(att.signature.as_slice())
            .map_err(|_| TokenMediaError::InvalidMirrorSignature)?;
        let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig).ok_or(TokenMediaError::InvalidMirrorSignature)?;
        let msg = da_custody_signing_message(
            &receipt.container_blake3,
            receipt.threshold_k,
            receipt.total_shards_m,
            receipt.issued_epoch,
            &att.mirror_id,
            att.shard_index,
        );
        if !vk.verify_with_context(&msg, DA_CUSTODY_MLDSA_CTX, &sig) {
            return Err(TokenMediaError::InvalidMirrorSignature);
        }
    }
    Ok(())
}

pub fn verify_da_custody_receipt(
    receipt: &DaCustodyReceipt<'_>,
    expected_container_blake3: &[u8; 32],
) -> Result<(), TokenMediaError> {
    verify_da_custody_receipt_inner(receipt, expected_container_blake3, None)
}

pub fn verify_da_custody_receipt_pinned(
    receipt: &DaCustodyReceipt<'_>,
    expected_container_blake3: &[u8; 32],
    trusted_mirror_pk_digests: &[[u8; 32]],
) -> Result<(), TokenMediaError> {
    verify_da_custody_receipt_inner(receipt, expected_container_blake3, Some(trusted_mirror_pk_digests))
}

pub fn validate_semantic_token_crest(
    crest_ref: &SemanticTokenCrestRef,
    container_bytes: &[u8],
    issuer_vk: Option<&MlDsaVerifyingKey<MlDsa65>>,
    da_receipt: Option<&DaCustodyReceipt<'_>>,
) -> Result<(), TokenMediaError> {
    if crest_ref.reserved_pad != 0 {
        return Err(TokenMediaError::NonZeroPadding);
    }
    if (crest_ref.accessibility_flags & ACCESS_FLAG_CALM_REDUCED_MOTION) == 0 {
        return Err(TokenMediaError::CalmMotionFlagRequired);
    }
    let decl_len = usize::try_from(crest_ref.container_byte_len).map_err(|_| TokenMediaError::ContainerLengthMismatch)?;
    if decl_len != container_bytes.len() {
        return Err(TokenMediaError::ContainerLengthMismatch);
    }
    let actual_blake3 = *blake3::hash(container_bytes).as_bytes();
    if !ct_eq_32(&crest_ref.crest_container_blake3, &actual_blake3) {
        return Err(TokenMediaError::ContainerDigestMismatch);
    }
    match crest_ref.container_format {
        CONTAINER_FORMAT_10D_V2 => {
            if container_bytes.len() > TIER_A_10D_MAX_BYTES {
                return Err(TokenMediaError::Hmc(HmcError::SizeLimitExceeded));
            }
            let hdr = verify_tier_a_10d(container_bytes)?;
            if hdr.max_wgsl_steps > MAX_WGSL_STEPS_H4_H5 || hdr.lipschitz_q8_8 > MAX_LIPSCHITZ_Q8_8 {
                return Err(TokenMediaError::WgslBoundsExceeded);
            }
            if hdr.ontology_qhash != crest_ref.token_ontology_qhash {
                return Err(TokenMediaError::OntologyQhashMismatch);
            }
        }
        CONTAINER_FORMAT_HMC_V1_1 => {
            let vk = issuer_vk.ok_or(TokenMediaError::MissingIssuerKey)?;
            let verified = verify_tier_b_hmc(container_bytes, vk)?;
            let expected_vk_digest = *blake3::hash(&encode_mldsa65_vk(vk)).as_bytes();
            if !ct_eq_32(&verified.header.issuer_pk_digest, &expected_vk_digest) {
                return Err(TokenMediaError::IssuerKeyDigestMismatch);
            }
            if verified.header.ontology_qhash != crest_ref.token_ontology_qhash {
                return Err(TokenMediaError::OntologyQhashMismatch);
            }
            if let Some(ten_d_slice) = verified.chunk_payload(container_bytes, STREAM_ID_CREST_MANIFOLD_10D) {
                let ten_d_hdr = verify_tier_a_10d(ten_d_slice)?;
                if ten_d_hdr.max_wgsl_steps > MAX_WGSL_STEPS_H4_H5 || ten_d_hdr.lipschitz_q8_8 > MAX_LIPSCHITZ_Q8_8 {
                    return Err(TokenMediaError::WgslBoundsExceeded);
                }
            }
        }
        _ => return Err(TokenMediaError::UnsupportedContainerFormat),
    }
    if let Some(receipt) = da_receipt {
        verify_da_custody_receipt(receipt, &crest_ref.crest_container_blake3)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hmc_kit::{
        write_tier_a_10d, write_tier_b_hmc, HmcStreamInput, TenDV2Header, MAGIC_10D_V2, SEC_HOLO,
        STREAM_ID_BIO_POCKET_OR_QUBO_M64, STREAM_ID_TOKEN_SEMANTICS_Q42, TEN_D_FLAG_CALM_REDUCED_MOTION,
    };
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    fn make_attestation(seed_byte: u8, sub_idx: u64, shard_index: u8, container: &[u8; 32], k: u8, m: u8) -> DaMirrorAttestation {
        let master = VaultMasterSeed::from_bytes([seed_byte; 32]);
        let (sk, vk) = master.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, sub_idx, b"da-mirror");
        let mirror_pk = encode_mldsa65_vk(&vk);
        let mirror_id = *blake3::hash(&mirror_pk).as_bytes();
        let msg = da_custody_signing_message(container, k, m, 42, &mirror_id, shard_index);
        let sig = sk.sign_deterministic(&msg, DA_CUSTODY_MLDSA_CTX).unwrap();
        let mut signature = [0u8; ML_DSA_65_SIG_LEN];
        signature.copy_from_slice(sig.encode().as_slice());
        DaMirrorAttestation { mirror_id, shard_index, mirror_pk, signature }
    }

    #[test]
    fn anchor_domain_isolation_and_rs_parity() {
        let subj = [0x9Au8; 32];
        let qhash = CrestPreset::OpenMedicineHelix.ontology_qhash();
        let a1 = derive_anchor128(AnchorDomain::DidQ42, &subj, qhash, 0);
        let a2 = derive_anchor128(AnchorDomain::DidQi, &subj, qhash, 0);
        let a3 = derive_anchor128(AnchorDomain::FiscalSeal, &subj, qhash, 0);
        let a4 = derive_anchor128(AnchorDomain::GuildPatronage, &subj, qhash, 0);
        assert_ne!(a1.payload, a2.payload);
        assert_ne!(a1.payload, a3.payload);
        assert_ne!(a1.payload, a4.payload);
        assert!(verify_anchor128(&a1, AnchorDomain::DidQ42).is_ok());
        assert_eq!(verify_anchor128(&a1, AnchorDomain::DidQi), Err(AnchorError::DomainMismatch));
        assert_eq!(verify_anchor128(&a4, AnchorDomain::FiscalSeal), Err(AnchorError::DomainMismatch));
        let mut tampered = a1;
        tampered.payload[5] ^= 0x01;
        assert_eq!(verify_anchor128(&tampered, AnchorDomain::DidQ42), Err(AnchorError::ParityCheckFailed));
    }

    #[test]
    fn open_medicine_helix_and_tier_a_b_validation() {
        let qhash = CrestPreset::OpenMedicineHelix.ontology_qhash();
        assert_eq!(CrestPreset::from_u8(0x05), Some(CrestPreset::OpenMedicineHelix));
        assert_eq!(CrestPreset::from_u8(0x06), Some(CrestPreset::GuildPatronageEmblem));

        let mut ten_d_buf = [0u8; 512];
        let ten_d_hdr = TenDV2Header {
            magic: MAGIC_10D_V2, version: 2, flags: TEN_D_FLAG_CALM_REDUCED_MOTION,
            section_tag: SEC_HOLO, max_wgsl_steps: 128, lipschitz_q8_8: 256,
            attractor_count: 6, branch_count: 3, payload_len: 0, reserved_pad: 0,
            ontology_qhash: qhash, payload_blake3: [0u8; 32],
        };
        let ten_d_len = write_tier_a_10d(ten_d_hdr, &[0x7E; 64], &mut ten_d_buf).unwrap();
        let ten_d_slice = &ten_d_buf[..ten_d_len];
        let crest_a = SemanticTokenCrestRef {
            token_ontology_qhash: qhash,
            crest_container_blake3: *blake3::hash(ten_d_slice).as_bytes(),
            inline_sdf_thumb_64: derive_inline_sdf_thumb(CrestPreset::OpenMedicineHelix, qhash, 0),
            container_byte_len: ten_d_len as u32,
            container_format: CONTAINER_FORMAT_10D_V2,
            active_branch_q: 0,
            hardware_min_profile: 0,
            accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION | ACCESS_FLAG_ANCHOR128_OPTICAL,
            qdnf_locator_hint: 0x05,
            reserved_pad: 0,
        };
        assert!(validate_semantic_token_crest(&crest_a, ten_d_slice, None, None).is_ok());

        let (sk, vk) = VaultMasterSeed::from_bytes([0x11; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 2, b"issuer");
        let (_, wrong_vk) = VaultMasterSeed::from_bytes([0x12; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 2, b"issuer");
        let mut hmc_buf = [0u8; 24_576];
        let streams = [
            HmcStreamInput { stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42, codec: 0, flags: 0, stride_bytes: 48, payload: &[0x42; 96] },
            HmcStreamInput { stream_id: STREAM_ID_CREST_MANIFOLD_10D, codec: 0, flags: 0, stride_bytes: 0, payload: ten_d_slice },
            HmcStreamInput { stream_id: STREAM_ID_BIO_POCKET_OR_QUBO_M64, codec: 0, flags: 0, stride_bytes: 2, payload: &[0x1B; 4096] },
        ];
        let hmc_len = write_tier_b_hmc(&streams, qhash, 0, &sk, &vk, &mut hmc_buf).unwrap();
        let hmc_slice = &hmc_buf[..hmc_len];
        let hmc_hash = *blake3::hash(hmc_slice).as_bytes();
        let crest_b = SemanticTokenCrestRef {
            token_ontology_qhash: qhash,
            crest_container_blake3: hmc_hash,
            inline_sdf_thumb_64: derive_inline_sdf_thumb(CrestPreset::OpenMedicineHelix, qhash, 1),
            container_byte_len: hmc_len as u32,
            container_format: CONTAINER_FORMAT_HMC_V1_1,
            active_branch_q: 1,
            hardware_min_profile: 0,
            accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION | ACCESS_FLAG_QAC_CHIME | ACCESS_FLAG_ANCHOR128_OPTICAL,
            qdnf_locator_hint: 0x0501,
            reserved_pad: 0,
        };
        assert!(validate_semantic_token_crest(&crest_b, hmc_slice, Some(&vk), None).is_ok());
        assert_eq!(
            validate_semantic_token_crest(&crest_b, hmc_slice, Some(&wrong_vk), None),
            Err(TokenMediaError::Hmc(HmcError::IssuerKeyMismatch))
        );
    }

    #[test]
    fn da_custody_rejects_duplicate_mirror_pk_and_accepts_3_of_5() {
        let root = [0xABu8; 32];
        let a0 = make_attestation(0x21, 1, 0, &root, 3, 5);
        let a1 = make_attestation(0x22, 2, 1, &root, 3, 5);
        let a2 = make_attestation(0x23, 3, 2, &root, 3, 5);
        let ok_atts = [a0.clone(), a1.clone(), a2.clone()];
        let ok_rcpt = DaCustodyReceipt { container_blake3: root, threshold_k: 3, total_shards_m: 5, issued_epoch: 42, attestations: &ok_atts };
        assert!(verify_da_custody_receipt(&ok_rcpt, &root).is_ok());
        assert!(verify_da_custody_receipt_pinned(&ok_rcpt, &root, &[a0.mirror_id, a1.mirror_id, a2.mirror_id]).is_ok());
        assert_eq!(verify_da_custody_receipt_pinned(&ok_rcpt, &root, &[a0.mirror_id, a1.mirror_id]), Err(TokenMediaError::UntrustedMirrorPublicKey));
        assert_eq!(verify_da_custody_receipt_pinned(&ok_rcpt, &root, &[]), Err(TokenMediaError::UntrustedMirrorPublicKey));

        let mut bad_id = a2;
        bad_id.mirror_id[0] ^= 0x01;
        let bad_id_atts = [a0.clone(), a1.clone(), bad_id];
        let bad_id_rcpt = DaCustodyReceipt { container_blake3: root, threshold_k: 3, total_shards_m: 5, issued_epoch: 42, attestations: &bad_id_atts };
        assert_eq!(verify_da_custody_receipt(&bad_id_rcpt, &root), Err(TokenMediaError::MirrorIdKeyMismatch));

        let mut dup_pk = a0.clone();
        dup_pk.mirror_id = [0xFE; 32];
        dup_pk.shard_index = 4;
        let dup_atts = [a0, a1, dup_pk];
        let bad_rcpt = DaCustodyReceipt { container_blake3: root, threshold_k: 3, total_shards_m: 5, issued_epoch: 42, attestations: &dup_atts };
        assert_eq!(verify_da_custody_receipt(&bad_rcpt, &root), Err(TokenMediaError::DuplicateMirrorPublicKey));
    }
}
