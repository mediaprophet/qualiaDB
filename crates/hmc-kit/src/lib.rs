// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` zero-copy `.10d` v2 and `.hmc` v1.1 micro-crest and `.m64` bio-brick framing.

#![no_std]
#![forbid(unsafe_code)]

pub mod merkle;

pub use merkle::{
    compute_chunk_inclusion_proof, compute_merkle_root, verify_chunk_header_inclusion,
    verify_chunk_inclusion_proof, ChunkInclusionProof, MerkleProofStep, MAX_MERKLE_DEPTH,
    MAX_MERKLE_LEAVES, MERKLE_SIDE_LEFT, MERKLE_SIDE_RIGHT,
};

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use qualia_vault::{ct_eq_32, encode_mldsa65_vk, ML_DSA_65_SIG_LEN, SLG_ARENA_MAX_BYTES};

pub const MAGIC_10D_V2: [u8; 4] = *b"10d\0";
pub const MAGIC_HMC1: [u8; 4] = *b"HMC1";
pub const MAGIC_HMCC: [u8; 4] = *b"HMCC";
pub const MAGIC_MERKLE_FOOTER: [u8; 4] = *b"HMF1";
pub const SEC_HOLO: u16 = 0x0306;
pub const SEC_SDFB: u16 = 0x0307;
pub const HMC_PAGE_ALIGN: usize = 4_096;
pub const TIER_A_10D_MAX_BYTES: usize = 16_384;
pub const TIER_B_HMC_CREST_MAX_BYTES: usize = 65_536;
pub const BIO_BRICK_M64_MAX_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_HMC_CHUNKS: usize = 16;
pub const HMC_FOOTER_PAYLOAD_LEN: usize = 72 + ML_DSA_65_SIG_LEN;
pub const MAX_TEN_D_WGSL_STEPS: u16 = 128;
pub const MAX_TEN_D_LIPSCHITZ_Q8_8: u16 = 256;
pub const STREAM_ID_TOKEN_SEMANTICS_Q42: u8 = 0x20;
pub const STREAM_ID_CREST_MANIFOLD_10D: u8 = 0x21;
pub const STREAM_ID_CREST_SPECTRA_EMF: u8 = 0x22;
pub const STREAM_ID_CREST_MATTER_M64: u8 = 0x23;
pub const STREAM_ID_CREST_CHIME_QAC: u8 = 0x24;
pub const STREAM_ID_BIO_POCKET_OR_QUBO_M64: u8 = 0x26;
pub const STREAM_ID_MERKLE_FOOTER: u8 = 0xFF;
pub const HMC_FLAG_PAGE_ALIGN_4096: u16 = 0x0001;
pub const HMC_FLAG_BIO_BRICK_M64: u16 = 0x0002;
pub const HMC_KNOWN_HDR_FLAGS_MASK: u16 = HMC_FLAG_PAGE_ALIGN_4096 | HMC_FLAG_BIO_BRICK_M64;
pub const HMC_KNOWN_CHUNK_FLAGS_MASK: u16 = HMC_FLAG_PAGE_ALIGN_4096;
pub const TEN_D_FLAG_CALM_REDUCED_MOTION: u16 = 0x0001;
pub const TEN_D_KNOWN_FLAGS_MASK: u16 = TEN_D_FLAG_CALM_REDUCED_MOTION;
pub const HMC_MERKLE_FOOTER_CTX: &[u8] = b"qualia-hmc-kit/merkle-footer/v1";

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HmcError {
    BufferTooSmall, InvalidMagic, UnsupportedVersion, UnsupportedFlags, NonZeroPadding,
    UnsupportedSectionTag, SizeLimitExceeded, LengthMismatch, UnalignedOffset, IntegerOverflow,
    OverlappingChunks, UnhashedGap, UnsupportedStreamId(u8), DuplicateStreamId(u8),
    EmptyChunkList, TooManyChunks, DuplicateFooter, MissingFooter, FooterNotLast,
    DigestMismatch, IssuerKeyMismatch, SigningFailed, InvalidSignature, BioBrickSizeInvalid,
    WgslBoundsExceeded, InvalidProof,
}

#[inline] fn r_u16(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }
#[inline] fn r_u32(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
#[inline] fn r_u64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3], b[o + 4], b[o + 5], b[o + 6], b[o + 7]])
}
#[inline] fn r_arr32(b: &[u8], o: usize) -> [u8; 32] { let mut a = [0u8; 32]; a.copy_from_slice(&b[o..o + 32]); a }

/// 64-byte Tier-A `.10d` v2 container header.
///
/// Note on wire compatibility: `payload_len` records the **total container byte length**
/// (`total_byte_len = 64 + payload.len()`), including this 64-byte header.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TenDV2Header {
    pub magic: [u8; 4], pub version: u16, pub flags: u16, pub section_tag: u16,
    pub max_wgsl_steps: u16, pub lipschitz_q8_8: u16, pub attractor_count: u8, pub branch_count: u8,
    /// Total container byte length (`total_byte_len = 64 + payload.len()`), not body-only length.
    pub payload_len: u32, pub reserved_pad: u32, pub ontology_qhash: u64, pub payload_blake3: [u8; 32],
}

impl TenDV2Header {
    pub fn to_le_bytes(&self) -> [u8; 64] {
        let mut o = [0u8; 64];
        o[0..4].copy_from_slice(&self.magic);
        o[4..6].copy_from_slice(&self.version.to_le_bytes());
        o[6..8].copy_from_slice(&self.flags.to_le_bytes());
        o[8..10].copy_from_slice(&self.section_tag.to_le_bytes());
        o[10..12].copy_from_slice(&self.max_wgsl_steps.to_le_bytes());
        o[12..14].copy_from_slice(&self.lipschitz_q8_8.to_le_bytes());
        o[14] = self.attractor_count; o[15] = self.branch_count;
        o[16..20].copy_from_slice(&self.payload_len.to_le_bytes());
        o[20..24].copy_from_slice(&self.reserved_pad.to_le_bytes());
        o[24..32].copy_from_slice(&self.ontology_qhash.to_le_bytes());
        o[32..64].copy_from_slice(&self.payload_blake3);
        o
    }
    pub fn from_le_bytes(b: &[u8; 64]) -> Self {
        Self {
            magic: [b[0], b[1], b[2], b[3]], version: r_u16(b, 4), flags: r_u16(b, 6),
            section_tag: r_u16(b, 8), max_wgsl_steps: r_u16(b, 10), lipschitz_q8_8: r_u16(b, 12),
            attractor_count: b[14], branch_count: b[15], payload_len: r_u32(b, 16),
            reserved_pad: r_u32(b, 20), ontology_qhash: r_u64(b, 24), payload_blake3: r_arr32(b, 32),
        }
    }
    pub fn try_from_slice(s: &[u8]) -> Result<Self, HmcError> {
        let a: &[u8; 64] = s.get(..64).and_then(|x| x.try_into().ok()).ok_or(HmcError::BufferTooSmall)?;
        Ok(Self::from_le_bytes(a))
    }
}

#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Hmc1Header {
    pub magic: [u8; 4], pub version_major: u16, pub version_minor: u16, pub flags: u16,
    pub chunk_count: u16, pub page_align: u32, pub chunk_table_offset: u64, pub total_len: u64,
    pub merkle_root: [u8; 32], pub issuer_pk_digest: [u8; 32], pub ontology_qhash: u64, pub reserved: [u8; 24],
}

impl Hmc1Header {
    pub fn to_le_bytes(&self) -> [u8; 128] {
        let mut o = [0u8; 128];
        o[0..4].copy_from_slice(&self.magic);
        o[4..6].copy_from_slice(&self.version_major.to_le_bytes());
        o[6..8].copy_from_slice(&self.version_minor.to_le_bytes());
        o[8..10].copy_from_slice(&self.flags.to_le_bytes());
        o[10..12].copy_from_slice(&self.chunk_count.to_le_bytes());
        o[12..16].copy_from_slice(&self.page_align.to_le_bytes());
        o[16..24].copy_from_slice(&self.chunk_table_offset.to_le_bytes());
        o[24..32].copy_from_slice(&self.total_len.to_le_bytes());
        o[32..64].copy_from_slice(&self.merkle_root);
        o[64..96].copy_from_slice(&self.issuer_pk_digest);
        o[96..104].copy_from_slice(&self.ontology_qhash.to_le_bytes());
        o[104..128].copy_from_slice(&self.reserved);
        o
    }
    pub fn from_le_bytes(b: &[u8; 128]) -> Self {
        let mut reserved = [0u8; 24];
        reserved.copy_from_slice(&b[104..128]);
        Self {
            magic: [b[0], b[1], b[2], b[3]], version_major: r_u16(b, 4), version_minor: r_u16(b, 6),
            flags: r_u16(b, 8), chunk_count: r_u16(b, 10), page_align: r_u32(b, 12),
            chunk_table_offset: r_u64(b, 16), total_len: r_u64(b, 24), merkle_root: r_arr32(b, 32),
            issuer_pk_digest: r_arr32(b, 64), ontology_qhash: r_u64(b, 96), reserved,
        }
    }
    pub fn try_from_slice(s: &[u8]) -> Result<Self, HmcError> {
        let a: &[u8; 128] = s.get(..128).and_then(|x| x.try_into().ok()).ok_or(HmcError::BufferTooSmall)?;
        Ok(Self::from_le_bytes(a))
    }
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-hmc-kit/hmc1-sig/v1\0");
        h.update(&self.version_major.to_le_bytes());
        h.update(&self.version_minor.to_le_bytes());
        h.update(&self.flags.to_le_bytes());
        h.update(&self.chunk_count.to_le_bytes());
        h.update(&self.page_align.to_le_bytes());
        h.update(&self.total_len.to_le_bytes());
        h.update(&self.ontology_qhash.to_le_bytes());
        h.update(&self.merkle_root);
        h.update(&self.issuer_pk_digest);
        *h.finalize().as_bytes()
    }
}

#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HmccChunkHeader {
    pub magic: [u8; 4], pub stream_id: u8, pub codec: u8, pub flags: u16,
    pub payload_offset: u64, pub payload_len: u64, pub stride_bytes: u32, pub reserved_pad: u32,
    pub blake3_hash: [u8; 32],
}

impl HmccChunkHeader {
    pub fn to_le_bytes(&self) -> [u8; 64] {
        let mut o = [0u8; 64];
        o[0..4].copy_from_slice(&self.magic);
        o[4] = self.stream_id; o[5] = self.codec;
        o[6..8].copy_from_slice(&self.flags.to_le_bytes());
        o[8..16].copy_from_slice(&self.payload_offset.to_le_bytes());
        o[16..24].copy_from_slice(&self.payload_len.to_le_bytes());
        o[24..28].copy_from_slice(&self.stride_bytes.to_le_bytes());
        o[28..32].copy_from_slice(&self.reserved_pad.to_le_bytes());
        o[32..64].copy_from_slice(&self.blake3_hash);
        o
    }
    pub fn from_le_bytes(b: &[u8; 64]) -> Self {
        Self {
            magic: [b[0], b[1], b[2], b[3]], stream_id: b[4], codec: b[5], flags: r_u16(b, 6),
            payload_offset: r_u64(b, 8), payload_len: r_u64(b, 16), stride_bytes: r_u32(b, 24),
            reserved_pad: r_u32(b, 28), blake3_hash: r_arr32(b, 32),
        }
    }
    pub fn try_from_slice(s: &[u8]) -> Result<Self, HmcError> {
        let a: &[u8; 64] = s.get(..64).and_then(|x| x.try_into().ok()).ok_or(HmcError::BufferTooSmall)?;
        Ok(Self::from_le_bytes(a))
    }
}

const _: () = {
    assert!(size_of::<TenDV2Header>() == 64 && align_of::<TenDV2Header>() == 8);
    assert!(offset_of!(TenDV2Header, ontology_qhash) == 24 && offset_of!(TenDV2Header, payload_blake3) == 32);
    assert!(size_of::<Hmc1Header>() == 128 && align_of::<Hmc1Header>() == 8);
    assert!(offset_of!(Hmc1Header, merkle_root) == 32 && offset_of!(Hmc1Header, issuer_pk_digest) == 64);
    assert!(size_of::<HmccChunkHeader>() == 64 && align_of::<HmccChunkHeader>() == 8);
    assert!(offset_of!(HmccChunkHeader, payload_offset) == 8 && offset_of!(HmccChunkHeader, blake3_hash) == 32);
};

#[derive(Copy, Clone, Debug)]
pub struct HmcStreamInput<'a> {
    pub stream_id: u8, pub codec: u8, pub flags: u16, pub stride_bytes: u32, pub payload: &'a [u8],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct VerifiedHmc {
    pub header: Hmc1Header, pub chunks: [Option<HmccChunkHeader>; MAX_HMC_CHUNKS],
    pub chunk_count: usize, pub has_bio_brick: bool,
}

impl VerifiedHmc {
    pub fn chunk_payload<'a>(&self, container: &'a [u8], stream_id: u8) -> Option<&'a [u8]> {
        for slot in self.chunks.iter().take(self.chunk_count) {
            if let Some(ch) = slot {
                if ch.stream_id == stream_id {
                    let start = usize::try_from(ch.payload_offset).ok()?;
                    let len = usize::try_from(ch.payload_len).ok()?;
                    return container.get(start..start.checked_add(len)?);
                }
            }
        }
        None
    }
}

#[inline] pub const fn is_allowed_non_footer_stream(id: u8) -> bool { matches!(id, 0x20..=0x24 | 0x26) }
#[inline] fn align_up_4096(n: usize) -> Result<usize, HmcError> {
    n.checked_add(HMC_PAGE_ALIGN - 1).map(|v| v & !(HMC_PAGE_ALIGN - 1)).ok_or(HmcError::IntegerOverflow)
}

pub fn write_tier_a_10d(mut header: TenDV2Header, payload: &[u8], out: &mut [u8]) -> Result<usize, HmcError> {
    let total_byte_len = 64usize.checked_add(payload.len()).ok_or(HmcError::IntegerOverflow)?;
    if total_byte_len > TIER_A_10D_MAX_BYTES { return Err(HmcError::SizeLimitExceeded); }
    if out.len() < total_byte_len { return Err(HmcError::BufferTooSmall); }
    if header.version != 2 { return Err(HmcError::UnsupportedVersion); }
    if (header.flags & !TEN_D_KNOWN_FLAGS_MASK) != 0 { return Err(HmcError::UnsupportedFlags); }
    if header.reserved_pad != 0 { return Err(HmcError::NonZeroPadding); }
    if header.section_tag != SEC_HOLO && header.section_tag != SEC_SDFB { return Err(HmcError::UnsupportedSectionTag); }
    if header.max_wgsl_steps > MAX_TEN_D_WGSL_STEPS || header.lipschitz_q8_8 > MAX_TEN_D_LIPSCHITZ_Q8_8 {
        return Err(HmcError::WgslBoundsExceeded);
    }
    header.magic = MAGIC_10D_V2;
    header.payload_len = u32::try_from(total_byte_len).map_err(|_| HmcError::IntegerOverflow)?;
    header.payload_blake3 = *blake3::hash(payload).as_bytes();
    out[..64].copy_from_slice(&header.to_le_bytes());
    out[64..total_byte_len].copy_from_slice(payload);
    Ok(total_byte_len)
}

pub fn verify_tier_a_10d(bytes: &[u8]) -> Result<TenDV2Header, HmcError> {
    if bytes.len() < 64 { return Err(HmcError::BufferTooSmall); }
    if bytes.len() > TIER_A_10D_MAX_BYTES { return Err(HmcError::SizeLimitExceeded); }
    let hdr = TenDV2Header::try_from_slice(bytes)?;
    if hdr.magic != MAGIC_10D_V2 { return Err(HmcError::InvalidMagic); }
    if hdr.version != 2 { return Err(HmcError::UnsupportedVersion); }
    if (hdr.flags & !TEN_D_KNOWN_FLAGS_MASK) != 0 { return Err(HmcError::UnsupportedFlags); }
    if hdr.reserved_pad != 0 { return Err(HmcError::NonZeroPadding); }
    if hdr.section_tag != SEC_HOLO && hdr.section_tag != SEC_SDFB { return Err(HmcError::UnsupportedSectionTag); }
    if hdr.max_wgsl_steps > MAX_TEN_D_WGSL_STEPS || hdr.lipschitz_q8_8 > MAX_TEN_D_LIPSCHITZ_Q8_8 {
        return Err(HmcError::WgslBoundsExceeded);
    }
    if usize::try_from(hdr.payload_len).map_err(|_| HmcError::IntegerOverflow)? != bytes.len() {
        return Err(HmcError::LengthMismatch);
    }
    if !ct_eq_32(&hdr.payload_blake3, blake3::hash(&bytes[64..]).as_bytes()) { return Err(HmcError::DigestMismatch); }
    Ok(hdr)
}

pub fn write_tier_b_hmc(
    streams: &[HmcStreamInput<'_>], ontology_qhash: u64, extra_flags: u16,
    issuer_sk: &ExpandedSigningKey<MlDsa65>, issuer_vk: &MlDsaVerifyingKey<MlDsa65>, out: &mut [u8],
) -> Result<usize, HmcError> {
    if streams.is_empty() { return Err(HmcError::EmptyChunkList); }
    if (extra_flags & !HMC_KNOWN_HDR_FLAGS_MASK) != 0 { return Err(HmcError::UnsupportedFlags); }
    let total_chunks = streams.len().checked_add(1).ok_or(HmcError::TooManyChunks)?;
    if total_chunks > MAX_HMC_CHUNKS { return Err(HmcError::TooManyChunks); }
    let issuer_pk_digest = *blake3::hash(&encode_mldsa65_vk(issuer_vk)).as_bytes();
    let sk_vk_digest = *blake3::hash(&encode_mldsa65_vk(&issuer_sk.verifying_key())).as_bytes();
    if !ct_eq_32(&sk_vk_digest, &issuer_pk_digest) { return Err(HmcError::IssuerKeyMismatch); }
    let mut has_bio_brick = false;
    let table_end = 128usize.checked_add(total_chunks * 64).ok_or(HmcError::IntegerOverflow)?;
    let mut cursor = align_up_4096(table_end)?;
    let mut data_hdrs = [HmccChunkHeader {
        magic: MAGIC_HMCC, stream_id: 0, codec: 0, flags: 0, payload_offset: 0, payload_len: 0,
        stride_bytes: 0, reserved_pad: 0, blake3_hash: [0u8; 32],
    }; MAX_HMC_CHUNKS];
    for (i, s) in streams.iter().enumerate() {
        if !is_allowed_non_footer_stream(s.stream_id) { return Err(HmcError::UnsupportedStreamId(s.stream_id)); }
        if (s.flags & !HMC_KNOWN_CHUNK_FLAGS_MASK) != 0 { return Err(HmcError::UnsupportedFlags); }
        for prev in &data_hdrs[..i] {
            if prev.stream_id == s.stream_id { return Err(HmcError::DuplicateStreamId(s.stream_id)); }
        }
        if s.stream_id == STREAM_ID_BIO_POCKET_OR_QUBO_M64 {
            if s.payload.is_empty() || s.payload.len() > BIO_BRICK_M64_MAX_BYTES { return Err(HmcError::BioBrickSizeInvalid); }
            has_bio_brick = true;
        }
        let end = cursor.checked_add(s.payload.len()).ok_or(HmcError::IntegerOverflow)?;
        data_hdrs[i] = HmccChunkHeader {
            magic: MAGIC_HMCC, stream_id: s.stream_id, codec: s.codec, flags: s.flags | HMC_FLAG_PAGE_ALIGN_4096,
            payload_offset: cursor as u64, payload_len: s.payload.len() as u64,
            stride_bytes: s.stride_bytes, reserved_pad: 0, blake3_hash: *blake3::hash(s.payload).as_bytes(),
        };
        cursor = align_up_4096(end)?;
    }
    if (extra_flags & HMC_FLAG_BIO_BRICK_M64) != 0 && !has_bio_brick { return Err(HmcError::UnsupportedFlags); }
    let footer_offset = cursor;
    let total_len = footer_offset.checked_add(HMC_FOOTER_PAYLOAD_LEN).ok_or(HmcError::IntegerOverflow)?;
    let max_limit = if has_bio_brick { SLG_ARENA_MAX_BYTES } else { TIER_B_HMC_CREST_MAX_BYTES };
    if total_len > max_limit { return Err(HmcError::SizeLimitExceeded); }
    if out.len() < total_len { return Err(HmcError::BufferTooSmall); }
    out[..total_len].fill(0);
    let data_count = streams.len();
    let merkle_root = compute_merkle_root(&data_hdrs[..data_count]);
    let flags = extra_flags | HMC_FLAG_PAGE_ALIGN_4096 | if has_bio_brick { HMC_FLAG_BIO_BRICK_M64 } else { 0 };
    let hdr = Hmc1Header {
        magic: MAGIC_HMC1, version_major: 1, version_minor: 1, flags, chunk_count: total_chunks as u16,
        page_align: HMC_PAGE_ALIGN as u32, chunk_table_offset: 128, total_len: total_len as u64,
        merkle_root, issuer_pk_digest, ontology_qhash, reserved: [0u8; 24],
    };
    let sig = issuer_sk.sign_deterministic(&hdr.signing_digest(), HMC_MERKLE_FOOTER_CTX).map_err(|_| HmcError::SigningFailed)?;
    let mut footer_buf = [0u8; HMC_FOOTER_PAYLOAD_LEN];
    footer_buf[0..4].copy_from_slice(&MAGIC_MERKLE_FOOTER);
    footer_buf[4..6].copy_from_slice(&(data_count as u16).to_le_bytes());
    footer_buf[8..40].copy_from_slice(&merkle_root);
    footer_buf[40..72].copy_from_slice(&issuer_pk_digest);
    footer_buf[72..HMC_FOOTER_PAYLOAD_LEN].copy_from_slice(sig.encode().as_slice());
    let footer_hdr = HmccChunkHeader {
        magic: MAGIC_HMCC, stream_id: STREAM_ID_MERKLE_FOOTER, codec: 0, flags: HMC_FLAG_PAGE_ALIGN_4096,
        payload_offset: footer_offset as u64, payload_len: HMC_FOOTER_PAYLOAD_LEN as u64,
        stride_bytes: 0, reserved_pad: 0, blake3_hash: *blake3::hash(&footer_buf).as_bytes(),
    };
    out[..128].copy_from_slice(&hdr.to_le_bytes());
    for (i, s) in streams.iter().enumerate() {
        out[128 + i * 64..128 + (i + 1) * 64].copy_from_slice(&data_hdrs[i].to_le_bytes());
        let poff = data_hdrs[i].payload_offset as usize;
        out[poff..poff + s.payload.len()].copy_from_slice(s.payload);
    }
    out[128 + data_count * 64..128 + (data_count + 1) * 64].copy_from_slice(&footer_hdr.to_le_bytes());
    out[footer_offset..total_len].copy_from_slice(&footer_buf);
    Ok(total_len)
}

pub fn verify_tier_b_hmc(bytes: &[u8], issuer_vk: &MlDsaVerifyingKey<MlDsa65>) -> Result<VerifiedHmc, HmcError> {
    let hdr = Hmc1Header::try_from_slice(bytes)?;
    if hdr.magic != MAGIC_HMC1 { return Err(HmcError::InvalidMagic); }
    if hdr.version_major != 1 || hdr.version_minor != 1 { return Err(HmcError::UnsupportedVersion); }
    if (hdr.flags & !HMC_KNOWN_HDR_FLAGS_MASK) != 0 || (hdr.flags & HMC_FLAG_PAGE_ALIGN_4096) == 0 {
        return Err(HmcError::UnsupportedFlags);
    }
    if hdr.page_align != HMC_PAGE_ALIGN as u32 { return Err(HmcError::UnalignedOffset); }
    if hdr.reserved != [0u8; 24] { return Err(HmcError::NonZeroPadding); }
    if usize::try_from(hdr.total_len).map_err(|_| HmcError::IntegerOverflow)? != bytes.len() { return Err(HmcError::LengthMismatch); }
    let chunk_count = usize::from(hdr.chunk_count);
    if chunk_count == 0 || chunk_count > MAX_HMC_CHUNKS { return Err(HmcError::TooManyChunks); }
    let table_off = usize::try_from(hdr.chunk_table_offset).map_err(|_| HmcError::IntegerOverflow)?;
    let table_end = table_off.checked_add(chunk_count.checked_mul(64).ok_or(HmcError::IntegerOverflow)?).ok_or(HmcError::IntegerOverflow)?;
    if table_off != 128 || table_end > bytes.len() { return Err(HmcError::LengthMismatch); }
    let mut data_hdrs = [HmccChunkHeader {
        magic: [0; 4], stream_id: 0, codec: 0, flags: 0, payload_offset: 0, payload_len: 0,
        stride_bytes: 0, reserved_pad: 0, blake3_hash: [0; 32],
    }; MAX_HMC_CHUNKS];
    let mut all_chunks: [Option<HmccChunkHeader>; MAX_HMC_CHUNKS] = [None; MAX_HMC_CHUNKS];
    let (mut data_count, mut footer, mut footer_index, mut has_bio_brick, mut prev_end) =
        (0usize, None, None, false, table_end);
    for i in 0..chunk_count {
        let ch = HmccChunkHeader::try_from_slice(&bytes[table_off + i * 64..])?;
        if ch.magic != MAGIC_HMCC { return Err(HmcError::InvalidMagic); }
        if (ch.flags & !HMC_KNOWN_CHUNK_FLAGS_MASK) != 0 || (ch.flags & HMC_FLAG_PAGE_ALIGN_4096) == 0 {
            return Err(HmcError::UnsupportedFlags);
        }
        if ch.reserved_pad != 0 { return Err(HmcError::NonZeroPadding); }
        let poff = usize::try_from(ch.payload_offset).map_err(|_| HmcError::IntegerOverflow)?;
        let plen = usize::try_from(ch.payload_len).map_err(|_| HmcError::IntegerOverflow)?;
        let pend = poff.checked_add(plen).ok_or(HmcError::IntegerOverflow)?;
        if poff % HMC_PAGE_ALIGN != 0 { return Err(HmcError::UnalignedOffset); }
        if ch.stream_id == STREAM_ID_MERKLE_FOOTER {
            if footer.is_some() { return Err(HmcError::DuplicateFooter); }
            footer = Some((poff, pend));
            footer_index = Some(i);
        } else if is_allowed_non_footer_stream(ch.stream_id) {
            for prev in &data_hdrs[..data_count] {
                if prev.stream_id == ch.stream_id { return Err(HmcError::DuplicateStreamId(ch.stream_id)); }
            }
            if ch.stream_id == STREAM_ID_BIO_POCKET_OR_QUBO_M64 {
                if plen == 0 || plen > BIO_BRICK_M64_MAX_BYTES { return Err(HmcError::BioBrickSizeInvalid); }
                has_bio_brick = true;
            }
            data_hdrs[data_count] = ch;
            data_count += 1;
        } else {
            return Err(HmcError::UnsupportedStreamId(ch.stream_id));
        }
        if poff < prev_end || pend > bytes.len() { return Err(HmcError::OverlappingChunks); }
        if poff != align_up_4096(prev_end)? { return Err(HmcError::UnhashedGap); }
        if bytes[prev_end..poff].iter().any(|&b| b != 0) { return Err(HmcError::NonZeroPadding); }
        prev_end = pend;
        if !ct_eq_32(&ch.blake3_hash, blake3::hash(&bytes[poff..pend]).as_bytes()) { return Err(HmcError::DigestMismatch); }
        all_chunks[i] = Some(ch);
    }
    if data_count == 0 { return Err(HmcError::EmptyChunkList); }
    let (foff, fend) = footer.ok_or(HmcError::MissingFooter)?;
    if footer_index != Some(chunk_count - 1) { return Err(HmcError::FooterNotLast); }
    if fend != bytes.len() { return Err(HmcError::UnhashedGap); }
    if has_bio_brick != ((hdr.flags & HMC_FLAG_BIO_BRICK_M64) != 0) { return Err(HmcError::UnsupportedFlags); }
    let max_limit = if has_bio_brick { SLG_ARENA_MAX_BYTES } else { TIER_B_HMC_CREST_MAX_BYTES };
    if bytes.len() > max_limit { return Err(HmcError::SizeLimitExceeded); }
    if !ct_eq_32(&hdr.merkle_root, &compute_merkle_root(&data_hdrs[..data_count])) { return Err(HmcError::DigestMismatch); }
    let fbuf = &bytes[foff..fend];
    if fbuf.len() != HMC_FOOTER_PAYLOAD_LEN { return Err(HmcError::LengthMismatch); }
    if fbuf[0..4] != MAGIC_MERKLE_FOOTER { return Err(HmcError::InvalidMagic); }
    if fbuf[6..8] != [0, 0] { return Err(HmcError::NonZeroPadding); }
    let fmerkle: &[u8; 32] = fbuf[8..40].try_into().map_err(|_| HmcError::DigestMismatch)?;
    let fissuer: &[u8; 32] = fbuf[40..72].try_into().map_err(|_| HmcError::DigestMismatch)?;
    if u16::from_le_bytes([fbuf[4], fbuf[5]]) as usize != data_count
        || !ct_eq_32(fmerkle, &hdr.merkle_root)
        || !ct_eq_32(fissuer, &hdr.issuer_pk_digest)
    { return Err(HmcError::DigestMismatch); }
    if !ct_eq_32(&hdr.issuer_pk_digest, blake3::hash(&encode_mldsa65_vk(issuer_vk)).as_bytes()) {
        return Err(HmcError::IssuerKeyMismatch);
    }
    let enc_sig = EncodedSignature::<MlDsa65>::try_from(&fbuf[72..HMC_FOOTER_PAYLOAD_LEN]).map_err(|_| HmcError::InvalidSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig).ok_or(HmcError::InvalidSignature)?;
    if !issuer_vk.verify_with_context(&hdr.signing_digest(), HMC_MERKLE_FOOTER_CTX, &sig) { return Err(HmcError::InvalidSignature); }
    Ok(VerifiedHmc { header: hdr, chunks: all_chunks, chunk_count, has_bio_brick })
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod r5_tests {
    use super::*;
    #[test]
    fn rejects_unknown_ten_d_header_flags() {
        let mut hdr = TenDV2Header {
            magic: MAGIC_10D_V2, version: 2, flags: TEN_D_FLAG_CALM_REDUCED_MOTION, section_tag: SEC_HOLO,
            max_wgsl_steps: 24, lipschitz_q8_8: 128, attractor_count: 1, branch_count: 1,
            payload_len: 0, reserved_pad: 0, ontology_qhash: 1, payload_blake3: [0; 32],
        };
        let mut buf = [0u8; 128];
        let n = write_tier_a_10d(hdr, &[0xAA; 16], &mut buf).unwrap();
        assert!(verify_tier_a_10d(&buf[..n]).is_ok());
        for bad_flag in [0x0002u16, 0x8000, 0xFFFF] {
            hdr.flags = bad_flag;
            assert_eq!(write_tier_a_10d(hdr, &[0xAA; 16], &mut buf), Err(HmcError::UnsupportedFlags));
            let mut raw = buf;
            raw[6..8].copy_from_slice(&bad_flag.to_le_bytes());
            assert_eq!(verify_tier_a_10d(&raw[..n]), Err(HmcError::UnsupportedFlags));
        }
    }
}
