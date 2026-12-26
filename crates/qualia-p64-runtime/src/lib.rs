// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` P64 runtime ABI, integer binary16/Q15 conversion, signed cartridge manifest
//! verification, zero-hidden-state symbolic bus framing, and ethology mob scheduling.

#![no_std]
#![forbid(unsafe_code)]

pub mod ethology;

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
pub use qualia_vault::{ct_eq_32, encode_mldsa65_vk, q_hash, LeU128, NQuin, ML_DSA_65_SIG_LEN};
pub use ethology::{
    interpolate_kinematic_60hz_q16, interpolate_kinematic_60hz_us_q16, isqrt_u128,
    BiomechanicalLimits, EthologyError, EthologyMobScheduler, Rational60HzClock,
    CUE_MAX_INTERVAL_MS, CUE_MIN_INTERVAL_MS, FRAME_PERIOD_60HZ_BASE_US, FRAME_PERIOD_60HZ_DEN,
    FRAME_PERIOD_60HZ_REM_NUM, KINEMATIC_TICK_MS, MAX_CUE_VALID_HORIZON_MS, MAX_LOD_TIER,
};

#[cfg(test)]
mod tests;

pub const P64_MANIFEST_MAGIC: [u8; 4] = *b"P64M";
pub const P64_MANIFEST_VERSION: u16 = 5;
pub const P64_MANIFEST_MLDSA_CTX: &[u8] = b"qualia-p64-runtime/cartridge-manifest/v5";
const P64_MANIFEST_DIGEST_DOMAIN: &[u8] = b"qualia-p64-runtime/manifest-digest/v5\0";
/// Nominal Matryoshka LoD 3 target (~15 MiB) and LoD 0 target (~300 MiB).
pub const MATRYOSHKA_LOD3_NOMINAL_BYTES: u64 = 15 * 1024 * 1024;
pub const MATRYOSHKA_LOD0_NOMINAL_BYTES: u64 = 300 * 1024 * 1024;
pub const P64_PAGE_ALIGN_BYTES: usize = hmc_kit::HMC_PAGE_ALIGN;
pub const SYMBOLIC_BUS_FRAME_BYTES: usize = 152;
pub const P64_MANIFEST_HEADER_BYTES: usize = 224;

/// Supported host model family architectures participating on the P64 symbolic bus.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum HostFamilyArch {
    Qwen4HybridGdnMoe = 1,
    Gemma4UnifiedMoe = 2,
    Qwen35CompactVlm = 3,
    QualiaMicroP64 = 4,
}
impl HostFamilyArch {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Qwen4HybridGdnMoe), 2 => Some(Self::Gemma4UnifiedMoe),
            3 => Some(Self::Qwen35CompactVlm), 4 => Some(Self::QualiaMicroP64), _ => None,
        }
    }
}

/// Cartridge execution modality distinguishing host-bound adapters from standalone cartridges.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum P64ExecutionModality { HostLoRaStack = 1, StandaloneOntology = 2, BehaviouralMicroModel = 3 }
impl P64ExecutionModality {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::HostLoRaStack), 2 => Some(Self::StandaloneOntology),
            3 => Some(Self::BehaviouralMicroModel), _ => None,
        }
    }
}

/// Canonical primitive operators declared by a P64 execution graph.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum P64PrimitiveOp {
    Gqa = 1, GatedDeltaNet = 2, SwiGluDense = 3, SwiGluMoe = 4,
    RmsNorm = 5, RopeNope = 6, MtpDraftHead = 7, VisionPatchProj = 8, AudioMelProj = 9,
}
impl P64PrimitiveOp {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Gqa), 2 => Some(Self::GatedDeltaNet), 3 => Some(Self::SwiGluDense),
            4 => Some(Self::SwiGluMoe), 5 => Some(Self::RmsNorm), 6 => Some(Self::RopeNope),
            7 => Some(Self::MtpDraftHead), 8 => Some(Self::VisionPatchProj),
            9 => Some(Self::AudioMelProj), _ => None,
        }
    }
}

/// Wire frame kinds carried across the zero-hidden-state `SymbolicBusFrame`.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum SymbolicFrameKind { NQuinAssertion = 1, VibeAstDiff = 2, EthologyCue = 3, CompositeBundle = 4 }
impl SymbolicFrameKind {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::NQuinAssertion), 2 => Some(Self::VibeAstDiff),
            3 => Some(Self::EthologyCue), 4 => Some(Self::CompositeBundle), _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum P64Error {
    InvalidMagic, UnsupportedVersion, NonZeroPadding, InvalidModality(u8), InvalidHostArch(u8),
    InvalidFrameKind(u8), InvalidHostBackboneFlag(u8), HostBackboneRequired,
    UnexpectedHostBackboneDigest, ZeroDigest, ZeroLodOffset, NonMonotonicLodOffsets,
    InvalidActiveParamTier(u8), InvalidFlags(u16), InvalidCueHorizon(u32), ZeroNQuinField,
    ZeroForgeEnergy, IssuerKeyMismatch, SigningFailed, InvalidSignature,
}

/// 64-byte cache-aligned per-individual state sharing one read-only `.p64` weight image.
#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct InstanceState64 {
    pub entity_nquin_id: u64,
    pub kinematic_regime: u16,
    pub active_lod_tier: u8,
    pub state_flags: u8,
    pub vigilance_arousal_f16: [u16; 4],
    pub physiological_state_f16: [u16; 6],
    pub recurrent_digest: [u8; 32],
}
impl InstanceState64 {
    pub const ZERO: Self = Self {
        entity_nquin_id: 0, kinematic_regime: 0, active_lod_tier: 0, state_flags: 0,
        vigilance_arousal_f16: [0; 4], physiological_state_f16: [0; 6], recurrent_digest: [0; 32],
    };
}
impl Default for InstanceState64 { fn default() -> Self { Self::ZERO } }

/// 64-byte cache-aligned async ethology cue (`locomotion_vector_q16`: `[vx, vy, turn, accel]`).
#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ActiveCue64 {
    pub source_entity_id: u64,
    pub valid_horizon_ms: u32,
    pub target_posture_id: u16,
    pub cue_flags: u16,
    pub acoustic_call_uri_hash: u64,
    pub locomotion_vector_q16: [i32; 4],
    pub reserved: [u8; 24],
}
impl ActiveCue64 {
    pub const ZERO: Self = Self {
        source_entity_id: 0, valid_horizon_ms: 0, target_posture_id: 0, cue_flags: 0,
        acoustic_call_uri_hash: 0, locomotion_vector_q16: [0; 4], reserved: [0; 24],
    };
    pub fn to_le_bytes(&self) -> [u8; 64] {
        let mut o = [0u8; 64];
        o[0..8].copy_from_slice(&self.source_entity_id.to_le_bytes()); o[8..12].copy_from_slice(&self.valid_horizon_ms.to_le_bytes());
        o[12..14].copy_from_slice(&self.target_posture_id.to_le_bytes()); o[14..16].copy_from_slice(&self.cue_flags.to_le_bytes());
        o[16..24].copy_from_slice(&self.acoustic_call_uri_hash.to_le_bytes());
        o[24..28].copy_from_slice(&self.locomotion_vector_q16[0].to_le_bytes()); o[28..32].copy_from_slice(&self.locomotion_vector_q16[1].to_le_bytes());
        o[32..36].copy_from_slice(&self.locomotion_vector_q16[2].to_le_bytes()); o[36..40].copy_from_slice(&self.locomotion_vector_q16[3].to_le_bytes());
        o[40..64].copy_from_slice(&self.reserved); o
    }
    pub fn from_le_bytes(b: &[u8; 64]) -> Self {
        let mut reserved = [0u8; 24]; reserved.copy_from_slice(&b[40..64]);
        Self { source_entity_id: r_u64(b, 0), valid_horizon_ms: r_u32(b, 8), target_posture_id: r_u16(b, 12),
            cue_flags: r_u16(b, 14), acoustic_call_uri_hash: r_u64(b, 16),
            locomotion_vector_q16: [r_i32(b, 24), r_i32(b, 28), r_i32(b, 32), r_i32(b, 36)], reserved }
    }
}
impl Default for ActiveCue64 { fn default() -> Self { Self::ZERO } }

#[inline] fn r_u16(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }
#[inline] fn r_u32(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
#[inline] fn r_i32(b: &[u8], o: usize) -> i32 { i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
#[inline] fn r_u64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3], b[o + 4], b[o + 5], b[o + 6], b[o + 7]])
}

/// Pure-integer unit-interval `Q15` (`0..=32_767`) to IEEE-754 binary16 (`u16`) conversion.
/// Negative inputs clamp to `+0.0` (`0x0000`); `32_767` rounds-to-even to `1.0` (`0x3C00`).
#[inline]
pub const fn q15_to_f16_bits(q15: i16) -> u16 {
    if q15 <= 0 { return 0x0000; }
    let u = q15 as u32;
    if u == 1 { return 0x0200; } // 2^-15 == subnormal 512 * 2^-24
    let msb = 31 - u.leading_zeros();
    let frac = u ^ (1u32 << msb);
    if msb <= 10 {
        ((msb << 10) | (frac << (10 - msb))) as u16
    } else {
        let shift = msb - 10;
        let mut mant = frac >> shift;
        let rem = frac & ((1u32 << shift) - 1);
        let half = 1u32 << (shift - 1);
        if rem > half || (rem == half && (mant & 1) == 1) { mant += 1; }
        let mut exp_field = msb;
        if mant == 1024 { mant = 0; exp_field += 1; }
        ((exp_field << 10) | mant) as u16
    }
}

/// Pure-integer IEEE-754 binary16 (`u16`) to clamped unit-interval `Q15` (`0..=32_767`).
/// Negative values, `-0.0`, and `NaN` clamp to `0`; values `>= 1.0` and `+inf` clamp to `32_767`.
#[inline]
pub const fn f16_bits_to_q15(bits: u16) -> i16 {
    if (bits & 0x8000) != 0 { return 0; }
    let exp = ((bits >> 10) & 0x1F) as i32;
    let mant = (bits & 0x03FF) as u32;
    if exp == 31 { return if mant != 0 { 0 } else { i16::MAX }; }
    if exp == 0 {
        let mut q = mant >> 9;
        let rem = mant & 0x1FF;
        if rem > 256 || (rem == 256 && (q & 1) == 1) { q += 1; }
        return q as i16;
    }
    if exp >= 15 { return i16::MAX; }
    let sig = 1024u32 | mant;
    if exp >= 10 {
        (sig << ((exp - 10) as u32)) as i16
    } else {
        let shift = (10 - exp) as u32;
        let mut q = sig >> shift;
        let rem = sig & ((1u32 << shift) - 1);
        let half = 1u32 << (shift - 1);
        if rem > half || (rem == half && (q & 1) == 1) { q += 1; }
        q as i16
    }
}

/// 224-byte `#[repr(C, align(8))]` signed manifest header for a v5 `.p64` cartridge.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct P64CartridgeManifestHeader {
    pub magic: [u8; 4], pub version: u16, pub modality: u8, pub host_arch: u8,
    pub has_host_backbone: u8, pub active_param_tier: u8, pub flags: u16, pub reserved0: u32,
    pub cartridge_uri_qhash: u64, pub cartridge_sha256: [u8; 32], pub host_backbone_sha256: [u8; 32],
    pub matryoshka_lod_offsets: [u64; 4], pub cbor_ld_knowledge_q42_sha256: [u8; 32],
    pub shacl_n3_rules_q42_sha256: [u8; 32], pub forge_energy_mwh: u64, pub issuer_pk_digest: [u8; 32],
}

impl P64CartridgeManifestHeader {
    /// Computes the canonical domain-separated BLAKE3 signing digest over all header fields.
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(P64_MANIFEST_DIGEST_DOMAIN); h.update(&self.magic); h.update(&self.version.to_le_bytes());
        h.update(&[self.modality, self.host_arch, self.has_host_backbone, self.active_param_tier]);
        h.update(&self.flags.to_le_bytes()); h.update(&self.reserved0.to_le_bytes());
        h.update(&self.cartridge_uri_qhash.to_le_bytes()); h.update(&self.cartridge_sha256); h.update(&self.host_backbone_sha256);
        for off in &self.matryoshka_lod_offsets { h.update(&off.to_le_bytes()); }
        h.update(&self.cbor_ld_knowledge_q42_sha256); h.update(&self.shacl_n3_rules_q42_sha256);
        h.update(&self.forge_energy_mwh.to_le_bytes()); h.update(&self.issuer_pk_digest);
        *h.finalize().as_bytes()
    }
}

fn validate_manifest_header(header: &P64CartridgeManifestHeader) -> Result<(), P64Error> {
    if header.magic != P64_MANIFEST_MAGIC { return Err(P64Error::InvalidMagic); }
    if header.version != P64_MANIFEST_VERSION { return Err(P64Error::UnsupportedVersion); }
    if header.flags != 0 { return Err(P64Error::InvalidFlags(header.flags)); }
    if header.reserved0 != 0 { return Err(P64Error::NonZeroPadding); }
    let modality = P64ExecutionModality::from_u8(header.modality).ok_or(P64Error::InvalidModality(header.modality))?;
    let arch = HostFamilyArch::from_u8(header.host_arch).ok_or(P64Error::InvalidHostArch(header.host_arch))?;
    if matches!((arch, modality), (HostFamilyArch::QualiaMicroP64, P64ExecutionModality::HostLoRaStack)) {
        return Err(P64Error::InvalidModality(header.modality));
    }
    if !(1..=4).contains(&header.active_param_tier) {
        return Err(P64Error::InvalidActiveParamTier(header.active_param_tier));
    }
    if header.has_host_backbone > 1 { return Err(P64Error::InvalidHostBackboneFlag(header.has_host_backbone)); }
    let zero32 = [0u8; 32];
    if ct_eq_32(&header.cartridge_sha256, &zero32)
        || ct_eq_32(&header.cbor_ld_knowledge_q42_sha256, &zero32)
        || ct_eq_32(&header.shacl_n3_rules_q42_sha256, &zero32)
        || ct_eq_32(&header.issuer_pk_digest, &zero32)
    {
        return Err(P64Error::ZeroDigest);
    }
    let digest_is_zero = ct_eq_32(&header.host_backbone_sha256, &zero32);
    match modality {
        P64ExecutionModality::HostLoRaStack => {
            if header.has_host_backbone != 1 || digest_is_zero { return Err(P64Error::HostBackboneRequired); }
        }
        P64ExecutionModality::StandaloneOntology | P64ExecutionModality::BehaviouralMicroModel => {
            if header.has_host_backbone != 0 || !digest_is_zero { return Err(P64Error::UnexpectedHostBackboneDigest); }
        }
    }
    let lod = header.matryoshka_lod_offsets;
    if lod[0] == 0 { return Err(P64Error::ZeroLodOffset); }
    if !(lod[0] <= lod[1] && lod[1] <= lod[2] && lod[2] <= lod[3]) {
        return Err(P64Error::NonMonotonicLodOffsets);
    }
    if header.forge_energy_mwh == 0 { return Err(P64Error::ZeroForgeEnergy); }
    Ok(())
}

/// Validates and deterministically signs a `P64CartridgeManifestHeader` with `ML-DSA-65`.
/// Requires `issuer_sk.verifying_key().encode() == issuer_vk.encode()` and pinned non-zero `issuer_pk_digest`.
pub fn sign_p64_cartridge_manifest(
    header: P64CartridgeManifestHeader,
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
    issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
) -> Result<(P64CartridgeManifestHeader, [u8; ML_DSA_65_SIG_LEN]), P64Error> {
    let sk_vk_bytes = encode_mldsa65_vk(&issuer_sk.verifying_key());
    let vk_bytes = encode_mldsa65_vk(issuer_vk);
    if sk_vk_bytes != vk_bytes { return Err(P64Error::IssuerKeyMismatch); }
    validate_manifest_header(&header)?;
    let pk_digest = *blake3::hash(&vk_bytes).as_bytes();
    if !ct_eq_32(&header.issuer_pk_digest, &pk_digest) { return Err(P64Error::IssuerKeyMismatch); }
    let sig = issuer_sk
        .sign_deterministic(&header.signing_digest(), P64_MANIFEST_MLDSA_CTX)
        .map_err(|_| P64Error::SigningFailed)?;
    let mut sig_bytes = [0u8; ML_DSA_65_SIG_LEN];
    sig_bytes.copy_from_slice(sig.encode().as_slice());
    Ok((header, sig_bytes))
}

/// Verifies header invariants, pinned issuer key digest, and `ML-DSA-65` signature.
pub fn verify_p64_cartridge_manifest(
    header: &P64CartridgeManifestHeader,
    sig_bytes: &[u8; ML_DSA_65_SIG_LEN],
    issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
    expected_issuer_pk_digest: &[u8; 32],
) -> Result<(), P64Error> {
    validate_manifest_header(header)?;
    let actual_pk_digest = *blake3::hash(&encode_mldsa65_vk(issuer_vk)).as_bytes();
    if ct_eq_32(expected_issuer_pk_digest, &[0u8; 32])
        || !ct_eq_32(&actual_pk_digest, expected_issuer_pk_digest)
        || !ct_eq_32(&header.issuer_pk_digest, expected_issuer_pk_digest)
    {
        return Err(P64Error::IssuerKeyMismatch);
    }
    let enc_sig = EncodedSignature::<MlDsa65>::try_from(sig_bytes.as_slice()).map_err(|_| P64Error::InvalidSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig).ok_or(P64Error::InvalidSignature)?;
    if !issuer_vk.verify_with_context(&header.signing_digest(), P64_MANIFEST_MLDSA_CTX, &sig) {
        return Err(P64Error::InvalidSignature);
    }
    Ok(())
}

/// 152-byte zero-hidden-state cross-host frame storing canonical LE bytes for `NQuin` and
/// `ActiveCue64` so wire layout stays `#[repr(C, align(8))]` with zero implicit padding.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SymbolicBusFrame {
    pub nquin_bytes: [u8; 48],
    pub vibe_ast_diff_digest: [u8; 32],
    pub cue_bytes: [u8; 64],
    pub source_host_arch: u8,
    pub target_host_arch: u8,
    pub frame_kind: u8,
    pub reserved_pad: [u8; 5],
}

impl SymbolicBusFrame {
    pub fn new(
        nquin: NQuin, vibe_ast_diff_digest: [u8; 32], cue: ActiveCue64,
        source_host_arch: HostFamilyArch, target_host_arch: HostFamilyArch, frame_kind: SymbolicFrameKind,
    ) -> Self {
        Self {
            nquin_bytes: encode_nquin_le(&nquin), vibe_ast_diff_digest, cue_bytes: cue.to_le_bytes(),
            source_host_arch: source_host_arch.as_u8(), target_host_arch: target_host_arch.as_u8(),
            frame_kind: frame_kind.as_u8(), reserved_pad: [0u8; 5],
        }
    }
    #[inline] pub fn decode_nquin(&self) -> NQuin { decode_nquin_le(&self.nquin_bytes) }
    #[inline] pub fn decode_cue(&self) -> ActiveCue64 { ActiveCue64::from_le_bytes(&self.cue_bytes) }
    pub fn validate(&self) -> Result<(), P64Error> {
        if self.reserved_pad != [0u8; 5] { return Err(P64Error::NonZeroPadding); }
        HostFamilyArch::from_u8(self.source_host_arch).ok_or(P64Error::InvalidHostArch(self.source_host_arch))?;
        HostFamilyArch::from_u8(self.target_host_arch).ok_or(P64Error::InvalidHostArch(self.target_host_arch))?;
        let kind = SymbolicFrameKind::from_u8(self.frame_kind).ok_or(P64Error::InvalidFrameKind(self.frame_kind))?;
        let cue = self.decode_cue();
        if cue.reserved != [0u8; 24] { return Err(P64Error::NonZeroPadding); }
        if matches!(kind, SymbolicFrameKind::EthologyCue | SymbolicFrameKind::CompositeBundle)
            && (cue.valid_horizon_ms == 0 || cue.valid_horizon_ms > MAX_CUE_VALID_HORIZON_MS)
        {
            return Err(P64Error::InvalidCueHorizon(cue.valid_horizon_ms));
        }
        if matches!(kind, SymbolicFrameKind::NQuinAssertion | SymbolicFrameKind::CompositeBundle) {
            let nq = self.decode_nquin();
            if nq.subject_id == 0 || nq.predicate_id == 0 || nq.object_id == 0 {
                return Err(P64Error::ZeroNQuinField);
            }
        }
        Ok(())
    }
    pub fn to_le_bytes(&self) -> [u8; SYMBOLIC_BUS_FRAME_BYTES] {
        let mut o = [0u8; SYMBOLIC_BUS_FRAME_BYTES];
        o[0..48].copy_from_slice(&self.nquin_bytes);
        o[48..80].copy_from_slice(&self.vibe_ast_diff_digest);
        o[80..144].copy_from_slice(&self.cue_bytes);
        o[144] = self.source_host_arch; o[145] = self.target_host_arch; o[146] = self.frame_kind;
        o[147..152].copy_from_slice(&self.reserved_pad); o
    }
    pub fn from_le_bytes(b: &[u8; SYMBOLIC_BUS_FRAME_BYTES]) -> Self {
        let (mut nquin_bytes, mut vibe_ast_diff_digest, mut cue_bytes, mut reserved_pad) =
            ([0u8; 48], [0u8; 32], [0u8; 64], [0u8; 5]);
        nquin_bytes.copy_from_slice(&b[0..48]); vibe_ast_diff_digest.copy_from_slice(&b[48..80]);
        cue_bytes.copy_from_slice(&b[80..144]); reserved_pad.copy_from_slice(&b[147..152]);
        Self { nquin_bytes, vibe_ast_diff_digest, cue_bytes,
            source_host_arch: b[144], target_host_arch: b[145], frame_kind: b[146], reserved_pad }
    }
}

pub fn encode_nquin_le(n: &NQuin) -> [u8; 48] {
    let mut o = [0u8; 48];
    o[0..8].copy_from_slice(&n.subject_id.to_le_bytes()); o[8..16].copy_from_slice(&n.predicate_id.to_le_bytes());
    o[16..24].copy_from_slice(&n.object_id.to_le_bytes()); o[24..32].copy_from_slice(&n.graph_context_id.to_le_bytes());
    o[32..40].copy_from_slice(&n.temporal_epoch.to_le_bytes()); o[40..48].copy_from_slice(&n.flags_and_tier.to_le_bytes()); o
}
pub fn decode_nquin_le(b: &[u8; 48]) -> NQuin {
    NQuin { subject_id: r_u64(b, 0), predicate_id: r_u64(b, 8), object_id: r_u64(b, 16),
        graph_context_id: r_u64(b, 24), temporal_epoch: r_u64(b, 32), flags_and_tier: r_u64(b, 40) }
}

const _: () = {
    assert!(size_of::<InstanceState64>() == 64 && align_of::<InstanceState64>() == 64);
    assert!(offset_of!(InstanceState64, entity_nquin_id) == 0 && offset_of!(InstanceState64, kinematic_regime) == 8 && offset_of!(InstanceState64, active_lod_tier) == 10 && offset_of!(InstanceState64, state_flags) == 11);
    assert!(offset_of!(InstanceState64, vigilance_arousal_f16) == 12 && offset_of!(InstanceState64, physiological_state_f16) == 20 && offset_of!(InstanceState64, recurrent_digest) == 32);
    assert!(size_of::<ActiveCue64>() == 64 && align_of::<ActiveCue64>() == 64);
    assert!(offset_of!(ActiveCue64, source_entity_id) == 0 && offset_of!(ActiveCue64, valid_horizon_ms) == 8 && offset_of!(ActiveCue64, target_posture_id) == 12 && offset_of!(ActiveCue64, cue_flags) == 14);
    assert!(offset_of!(ActiveCue64, acoustic_call_uri_hash) == 16 && offset_of!(ActiveCue64, locomotion_vector_q16) == 24 && offset_of!(ActiveCue64, reserved) == 40);
    assert!(size_of::<P64CartridgeManifestHeader>() == P64_MANIFEST_HEADER_BYTES && align_of::<P64CartridgeManifestHeader>() == 8);
    assert!(offset_of!(P64CartridgeManifestHeader, magic) == 0 && offset_of!(P64CartridgeManifestHeader, version) == 4 && offset_of!(P64CartridgeManifestHeader, modality) == 6 && offset_of!(P64CartridgeManifestHeader, host_arch) == 7);
    assert!(offset_of!(P64CartridgeManifestHeader, has_host_backbone) == 8 && offset_of!(P64CartridgeManifestHeader, active_param_tier) == 9 && offset_of!(P64CartridgeManifestHeader, flags) == 10 && offset_of!(P64CartridgeManifestHeader, reserved0) == 12);
    assert!(offset_of!(P64CartridgeManifestHeader, cartridge_uri_qhash) == 16 && offset_of!(P64CartridgeManifestHeader, cartridge_sha256) == 24 && offset_of!(P64CartridgeManifestHeader, host_backbone_sha256) == 56 && offset_of!(P64CartridgeManifestHeader, matryoshka_lod_offsets) == 88);
    assert!(offset_of!(P64CartridgeManifestHeader, cbor_ld_knowledge_q42_sha256) == 120 && offset_of!(P64CartridgeManifestHeader, shacl_n3_rules_q42_sha256) == 152 && offset_of!(P64CartridgeManifestHeader, forge_energy_mwh) == 184 && offset_of!(P64CartridgeManifestHeader, issuer_pk_digest) == 192);
    assert!(size_of::<SymbolicBusFrame>() == SYMBOLIC_BUS_FRAME_BYTES && align_of::<SymbolicBusFrame>() == 8);
    assert!(offset_of!(SymbolicBusFrame, nquin_bytes) == 0 && offset_of!(SymbolicBusFrame, vibe_ast_diff_digest) == 48 && offset_of!(SymbolicBusFrame, cue_bytes) == 80);
    assert!(offset_of!(SymbolicBusFrame, source_host_arch) == 144 && offset_of!(SymbolicBusFrame, target_host_arch) == 145 && offset_of!(SymbolicBusFrame, frame_kind) == 146 && offset_of!(SymbolicBusFrame, reserved_pad) == 147);
};

#[cfg(test)]
mod manifest_policy_tests {
    use super::*;
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    #[test]
    fn rejects_invalid_manifest_policy_and_bus_and_ethology() {
        let base = P64CartridgeManifestHeader {
            magic: P64_MANIFEST_MAGIC, version: P64_MANIFEST_VERSION, modality: 1, host_arch: 4,
            has_host_backbone: 1, active_param_tier: 3, flags: 0, reserved0: 0,
            cartridge_uri_qhash: q_hash("qualia://p64/invalid-combo/v5"), cartridge_sha256: [0x11; 32],
            host_backbone_sha256: [0x22; 32], matryoshka_lod_offsets: [16, 32, 64, 128],
            cbor_ld_knowledge_q42_sha256: [0x33; 32], shacl_n3_rules_q42_sha256: [0x44; 32],
            forge_energy_mwh: 100, issuer_pk_digest: [0x55; 32],
        };
        assert_eq!(validate_manifest_header(&base), Err(P64Error::InvalidModality(1)));
        let st = P64CartridgeManifestHeader { modality: 2, has_host_backbone: 0, host_backbone_sha256: [0; 32], ..base };
        assert_eq!(validate_manifest_header(&st), Ok(()));
        for z in [
            P64CartridgeManifestHeader { cartridge_sha256: [0; 32], ..st },
            P64CartridgeManifestHeader { cbor_ld_knowledge_q42_sha256: [0; 32], ..st },
            P64CartridgeManifestHeader { shacl_n3_rules_q42_sha256: [0; 32], ..st },
            P64CartridgeManifestHeader { issuer_pk_digest: [0; 32], ..st },
        ] { assert_eq!(validate_manifest_header(&z), Err(P64Error::ZeroDigest)); }
        assert_eq!(validate_manifest_header(&P64CartridgeManifestHeader { matryoshka_lod_offsets: [0, 32, 64, 128], ..st }), Err(P64Error::ZeroLodOffset));
        assert_eq!(validate_manifest_header(&P64CartridgeManifestHeader { has_host_backbone: 1, host_backbone_sha256: [0x22; 32], ..st }), Err(P64Error::UnexpectedHostBackboneDigest));
        assert_eq!(validate_manifest_header(&P64CartridgeManifestHeader { active_param_tier: 0, ..st }), Err(P64Error::InvalidActiveParamTier(0)));
        assert_eq!(validate_manifest_header(&P64CartridgeManifestHeader { active_param_tier: 5, ..st }), Err(P64Error::InvalidActiveParamTier(5)));
        assert_eq!(validate_manifest_header(&P64CartridgeManifestHeader { flags: 1, ..st }), Err(P64Error::InvalidFlags(1)));
        assert_eq!(validate_manifest_header(&P64CartridgeManifestHeader { forge_energy_mwh: 0, ..st }), Err(P64Error::ZeroForgeEnergy));
        let seed = VaultMasterSeed::from_bytes([0x42; 32]);
        let (sk, vk) = seed.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"iss");
        let (_, other_vk) = seed.derive_mldsa65_keypair(VaultBranch::MutualCredit, 1, b"oth");
        let pin = *blake3::hash(&encode_mldsa65_vk(&vk)).as_bytes();
        assert_eq!(sign_p64_cartridge_manifest(P64CartridgeManifestHeader { issuer_pk_digest: pin, ..st }, &sk, &other_vk), Err(P64Error::IssuerKeyMismatch));
        assert_eq!(sign_p64_cartridge_manifest(st, &sk, &vk), Err(P64Error::IssuerKeyMismatch));
        let nq = NQuin { subject_id: 1, predicate_id: 2, object_id: 3, graph_context_id: 4, temporal_epoch: 5, flags_and_tier: 0 };
        let cue = ActiveCue64 { source_entity_id: 1, valid_horizon_ms: 4_000, locomotion_vector_q16: [10_000, 0, 0, 0], ..ActiveCue64::ZERO };
        assert_eq!(SymbolicBusFrame::new(nq, [1; 32], ActiveCue64 { valid_horizon_ms: 0, ..cue }, HostFamilyArch::Qwen4HybridGdnMoe, HostFamilyArch::Gemma4UnifiedMoe, SymbolicFrameKind::EthologyCue).validate(), Err(P64Error::InvalidCueHorizon(0)));
        assert_eq!(SymbolicBusFrame::new(NQuin { object_id: 0, ..nq }, [1; 32], cue, HostFamilyArch::Qwen4HybridGdnMoe, HostFamilyArch::Gemma4UnifiedMoe, SymbolicFrameKind::CompositeBundle).validate(), Err(P64Error::ZeroNQuinField));
        let lim = BiomechanicalLimits { max_posture_id: 4, max_speed_q16: 100_000, max_turn_q16: 50_000, max_accel_q16: 50_000 };
        let mut mob = EthologyMobScheduler::<4, 4>::new([0x11; 32], lim).unwrap();
        assert_eq!(mob.spawn_individual(InstanceState64::ZERO), Err(EthologyError::InvalidEntityId));
        assert_eq!(mob.spawn_individual(InstanceState64 { entity_nquin_id: 1, vigilance_arousal_f16: [0x7C00, 0, 0, 0], ..InstanceState64::ZERO }), Err(EthologyError::InvalidF16State));
        mob.spawn_individual(InstanceState64 { entity_nquin_id: 1, ..InstanceState64::ZERO }).unwrap();
        mob.enqueue_async_cue(cue, 1_000).unwrap();
        assert_eq!(mob.drain_next_cue_to_individual_at(1_000), Ok(Some(0)));
        mob.enqueue_async_cue(cue, 3_000).unwrap();
        assert!((mob.current_kinematic_q16(0) == Some([5_000, 0, 0, 0])) && mob.clock().elapsed_us() >= 3_000_000);
        assert_eq!(mob.drain_next_cue_to_individual_at(6_950), Err(EthologyError::DeltaOutOfBounds));
    }
}
