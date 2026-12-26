// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Signed 4 KiB-aligned `SemanticInstrumentCartridge` compiler, canonical CBOR-LD codec,
//! dynamic `eval_epoch` CARF/DCRR classification, and detached multi-fiduciary `ML-DSA-65` verification.

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{
    ct_eq_32, decode_mldsa65_vk, encode_mldsa65_vk, CanonicalCborReader, CanonicalCborWriter,
    CborError, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

use crate::turtle_parser::parse_instrument_turtle;
use crate::{
    bps_valid, iso3166_valid, BasisPoints, CarfDcrrPosture, TaxError,
    CARF_COLLECTION_START_EPOCH, DCRR_EFFECTIVE_EPOCH,
};

pub const INSTRUMENT_MAGIC: [u8; 8] = *b"QINST42\0";
pub const INSTRUMENT_VERSION: u16 = 1;
pub const MAX_WITNESS_SLOTS: usize = 4;
pub const MIN_INSTRUMENT_FIDUCIARY_WITNESSES: usize = 2;
pub const CARTRIDGE_CBOR_CAPACITY: usize = 3_504;
pub const CTX_SEMANTIC_INSTRUMENT: &[u8] = b"qualia:tax:semantic-instrument:v1";

pub const INSTRUMENT_FLAG_CARF_ACTIVE: u32 = 1 << 0;
pub const INSTRUMENT_FLAG_DCRR_ACTIVE: u32 = 1 << 1;
pub const INSTRUMENT_FLAG_TREATY_IN_FORCE: u32 = 1 << 2;
pub const INSTRUMENT_KNOWN_FLAGS_MASK: u32 =
    INSTRUMENT_FLAG_CARF_ACTIVE | INSTRUMENT_FLAG_DCRR_ACTIVE | INSTRUMENT_FLAG_TREATY_IN_FORCE;
pub const WITNESS_FLAG_MLDSA65: u32 = 1 << 0;

/// Detached FIPS 204 `ML-DSA-65` public key and signature verifying a cartridge witness slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiduciaryMlDsaWitness {
    pub fiduciary_public_key: [u8; ML_DSA_65_PK_LEN],
    pub signature: [u8; ML_DSA_65_SIG_LEN],
}

/// 112-byte pinned cryptographic commitment to a single fiduciary `ML-DSA-65` witness.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct FiduciaryWitnessSlot {
    pub fiduciary_pk_digest: [u8; 32],
    pub signature_digest: [u8; 32],
    pub attestation_digest: [u8; 32],
    pub attested_epoch: u64,
    pub witness_flags: u32,
    pub _reserved_pad: u32,
}

impl FiduciaryWitnessSlot {
    pub const EMPTY: Self = Self {
        fiduciary_pk_digest: [0u8; 32],
        signature_digest: [0u8; 32],
        attestation_digest: [0u8; 32],
        attested_epoch: 0,
        witness_flags: 0,
        _reserved_pad: 0,
    };
    #[inline]
    pub fn is_empty(&self) -> bool {
        *self == Self::EMPTY
    }
}

/// Dynamic CARF/DCRR regime status evaluated at `eval_epoch`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ActiveInstrumentStatus {
    pub effective_flags: u32,
    pub carf_active: bool,
    pub dcrr_active: bool,
    pub verified_witnesses: usize,
}

/// Returns regime flag bits active at `eval_epoch` (`CARF >= 2027-01-01`, `DCRR >= 2027-07-01`).
#[inline]
pub const fn active_regime_flags_at(eval_epoch: u64) -> u32 {
    let carf = if eval_epoch >= CARF_COLLECTION_START_EPOCH { INSTRUMENT_FLAG_CARF_ACTIVE } else { 0 };
    let dcrr = if eval_epoch >= DCRR_EFFECTIVE_EPOCH { INSTRUMENT_FLAG_DCRR_ACTIVE } else { 0 };
    carf | dcrr
}

/// 4,096-byte page-aligned signed `.q42` semantic tax instrument cartridge.
#[repr(C, align(4096))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SemanticInstrumentCartridge {
    pub magic: [u8; 8],
    pub version: u16,
    pub source_iso3166: u16,
    pub residence_iso3166: u16,
    pub royalty_cap_bps_u16: u16,
    pub gst_b2c_bps_u16: u16,
    pub carf_posture: u8,
    pub witness_count: u8,
    pub flags: u32,
    pub effective_from_epoch: u64,
    pub effective_until_epoch: u64,
    pub legislative_uri_digest: [u8; 32],
    pub fiscal_crest_digest: [u8; 32],
    pub payload_merkle_root: [u8; 32],
    pub cbor_ld_len: u32,
    pub _reserved_hdr: u32,
    pub witnesses: [FiduciaryWitnessSlot; MAX_WITNESS_SLOTS],
    pub cbor_ld_payload: [u8; CARTRIDGE_CBOR_CAPACITY],
}

impl SemanticInstrumentCartridge {
    /// Computes the BLAKE3 digest signed by every fiduciary `ML-DSA-65` witness.
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-tax/instrument-signing/v1\0");
        h.update(&self.magic);
        h.update(&self.version.to_le_bytes());
        h.update(&self.source_iso3166.to_le_bytes());
        h.update(&self.residence_iso3166.to_le_bytes());
        h.update(&self.royalty_cap_bps_u16.to_le_bytes());
        h.update(&self.gst_b2c_bps_u16.to_le_bytes());
        h.update(&[self.carf_posture]);
        h.update(&self.flags.to_le_bytes());
        h.update(&self.effective_from_epoch.to_le_bytes());
        h.update(&self.effective_until_epoch.to_le_bytes());
        h.update(&self.legislative_uri_digest);
        h.update(&self.fiscal_crest_digest);
        h.update(&self.payload_merkle_root);
        h.update(&self.cbor_ld_len.to_le_bytes());
        *h.finalize().as_bytes()
    }
    #[inline] pub const fn royalty_cap_bps(&self) -> BasisPoints { self.royalty_cap_bps_u16 as BasisPoints }
    #[inline] pub const fn gst_b2c_bps(&self) -> BasisPoints { self.gst_b2c_bps_u16 as BasisPoints }
    #[inline] pub const fn is_active_at(&self, epoch: u64) -> bool { self.effective_from_epoch <= epoch && epoch <= self.effective_until_epoch }
    /// Computes effective flags dynamically at `eval_epoch` rather than freezing at `effective_from_epoch`.
    #[inline]
    pub const fn effective_flags_at(&self, eval_epoch: u64) -> u32 {
        (self.flags & !(INSTRUMENT_FLAG_CARF_ACTIVE | INSTRUMENT_FLAG_DCRR_ACTIVE))
            | active_regime_flags_at(eval_epoch)
    }
}

const _: () = {
    assert!(size_of::<FiduciaryWitnessSlot>() == 112 && align_of::<FiduciaryWitnessSlot>() == 8);
    assert!(offset_of!(FiduciaryWitnessSlot, fiduciary_pk_digest) == 0 && offset_of!(FiduciaryWitnessSlot, signature_digest) == 32);
    assert!(offset_of!(FiduciaryWitnessSlot, attestation_digest) == 64 && offset_of!(FiduciaryWitnessSlot, attested_epoch) == 96);
    assert!(offset_of!(FiduciaryWitnessSlot, witness_flags) == 104 && offset_of!(FiduciaryWitnessSlot, _reserved_pad) == 108);
    assert!(size_of::<SemanticInstrumentCartridge>() == 4_096 && align_of::<SemanticInstrumentCartridge>() == 4_096);
    assert!(offset_of!(SemanticInstrumentCartridge, magic) == 0 && offset_of!(SemanticInstrumentCartridge, version) == 8);
    assert!(offset_of!(SemanticInstrumentCartridge, source_iso3166) == 10 && offset_of!(SemanticInstrumentCartridge, residence_iso3166) == 12);
    assert!(offset_of!(SemanticInstrumentCartridge, royalty_cap_bps_u16) == 14 && offset_of!(SemanticInstrumentCartridge, gst_b2c_bps_u16) == 16);
    assert!(offset_of!(SemanticInstrumentCartridge, carf_posture) == 18 && offset_of!(SemanticInstrumentCartridge, witness_count) == 19);
    assert!(offset_of!(SemanticInstrumentCartridge, flags) == 20 && offset_of!(SemanticInstrumentCartridge, effective_from_epoch) == 24);
    assert!(offset_of!(SemanticInstrumentCartridge, effective_until_epoch) == 32 && offset_of!(SemanticInstrumentCartridge, legislative_uri_digest) == 40);
    assert!(offset_of!(SemanticInstrumentCartridge, fiscal_crest_digest) == 72 && offset_of!(SemanticInstrumentCartridge, payload_merkle_root) == 104);
    assert!(offset_of!(SemanticInstrumentCartridge, cbor_ld_len) == 136 && offset_of!(SemanticInstrumentCartridge, _reserved_hdr) == 140);
    assert!(offset_of!(SemanticInstrumentCartridge, witnesses) == 144 && offset_of!(SemanticInstrumentCartridge, cbor_ld_payload) == 592);
};

/// Declarative parameters compiled into a signed `SemanticInstrumentCartridge`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct InstrumentSpec {
    pub source_iso3166: u16,
    pub residence_iso3166: u16,
    pub royalty_cap_bps: BasisPoints,
    pub gst_b2c_bps: BasisPoints,
    pub carf_posture: CarfDcrrPosture,
    pub flags: u32,
    pub effective_from_epoch: u64,
    pub effective_until_epoch: u64,
    pub legislative_uri_digest: [u8; 32],
    pub fiscal_crest_digest: [u8; 32],
}

fn compute_attestation_digest(signing_digest: &[u8; 32], pk_digest: &[u8; 32], sig_digest: &[u8; 32], attested_epoch: u64) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-tax/witness-attestation/v1\0");
    h.update(signing_digest);
    h.update(pk_digest);
    h.update(sig_digest);
    h.update(&attested_epoch.to_le_bytes());
    *h.finalize().as_bytes()
}

fn map_cbor_err(err: CborError) -> TaxError {
    match err {
        CborError::UnsortedOrDuplicateKey => TaxError::UnsortedOrDuplicateCborKey,
        CborError::TrailingBytes => TaxError::TrailingBytes,
        _ => TaxError::InvalidCborLd,
    }
}

fn put_cbor_u64<'k>(w: &mut CanonicalCborWriter<'_>, prev: &mut Option<&'k str>, k: &'k str, v: u64) -> Result<(), TaxError> {
    w.write_sorted_tstr_key(prev, k).map_err(map_cbor_err)?;
    w.write_uint(v).map_err(map_cbor_err)
}

fn encode_canonical_cbor_ld(spec: &InstrumentSpec, buf: &mut [u8; CARTRIDGE_CBOR_CAPACITY]) -> Result<usize, TaxError> {
    let mut w = CanonicalCborWriter::new(buf.as_mut_slice());
    w.write_cbor_ld_tag().map_err(map_cbor_err)?;
    w.write_map_len(10).map_err(map_cbor_err)?;
    let mut prev = None;
    put_cbor_u64(&mut w, &mut prev, "car", spec.carf_posture.as_u8() as u64)?;
    put_cbor_u64(&mut w, &mut prev, "dst", spec.residence_iso3166 as u64)?;
    put_cbor_u64(&mut w, &mut prev, "flg", spec.flags as u64)?;
    put_cbor_u64(&mut w, &mut prev, "gst", spec.gst_b2c_bps as u64)?;
    put_cbor_u64(&mut w, &mut prev, "rwt", spec.royalty_cap_bps as u64)?;
    put_cbor_u64(&mut w, &mut prev, "src", spec.source_iso3166 as u64)?;
    put_cbor_u64(&mut w, &mut prev, "from", spec.effective_from_epoch)?;
    w.write_sorted_tstr_key(&mut prev, "seal").map_err(map_cbor_err)?;
    w.write_bstr(&spec.fiscal_crest_digest).map_err(map_cbor_err)?;
    put_cbor_u64(&mut w, &mut prev, "until", spec.effective_until_epoch)?;
    w.write_sorted_tstr_key(&mut prev, "legUri").map_err(map_cbor_err)?;
    w.write_bstr(&spec.legislative_uri_digest).map_err(map_cbor_err)?;
    Ok(w.len())
}

fn verify_mldsa_detached(signing_digest: &[u8; 32], witness: &FiduciaryMlDsaWitness) -> Result<([u8; 32], [u8; 32]), TaxError> {
    let vk = decode_mldsa65_vk(&witness.fiduciary_public_key).map_err(|_| TaxError::InvalidMlDsaKeyOrSignature)?;
    let enc_sig = EncodedSignature::<MlDsa65>::try_from(witness.signature.as_slice()).map_err(|_| TaxError::InvalidMlDsaKeyOrSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig).ok_or(TaxError::InvalidMlDsaKeyOrSignature)?;
    if !vk.verify_with_context(signing_digest, CTX_SEMANTIC_INSTRUMENT, &sig) {
        return Err(TaxError::InvalidMlDsaKeyOrSignature);
    }
    Ok((*blake3::hash(&witness.fiduciary_public_key).as_bytes(), *blake3::hash(&witness.signature).as_bytes()))
}

fn read_bstr_32(r: &mut CanonicalCborReader<'_>) -> Result<[u8; 32], TaxError> {
    <[u8; 32]>::try_from(r.read_bstr().map_err(map_cbor_err)?).map_err(|_| TaxError::InvalidSealDigest)
}

fn expect_cbor_u64<'a>(r: &mut CanonicalCborReader<'a>, prev: &mut Option<&'a str>, k: &str, v: u64) -> Result<(), TaxError> {
    if r.read_sorted_tstr_key(prev).map_err(map_cbor_err)? != k || r.read_uint().map_err(map_cbor_err)? != v {
        return Err(TaxError::InvalidCborLd);
    }
    Ok(())
}

/// Validates header invariants, non-zero ISO-3166/seal/URI digests, reserved bits, zero trailing bytes,
/// BLAKE3 payload root, RFC 8949 §4.2 sorted-key CBOR-LD parity, and witness slot commitments.
pub fn verify_cartridge_core(cartridge: &SemanticInstrumentCartridge) -> Result<(), TaxError> {
    if cartridge.magic != INSTRUMENT_MAGIC || cartridge.version != INSTRUMENT_VERSION { return Err(TaxError::InvalidMagicOrVersion); }
    if cartridge._reserved_hdr != 0 || (cartridge.flags & !INSTRUMENT_KNOWN_FLAGS_MASK) != 0 { return Err(TaxError::NonZeroReservedFlags); }
    if !iso3166_valid(cartridge.source_iso3166) || !iso3166_valid(cartridge.residence_iso3166) { return Err(TaxError::InvalidJurisdictionCode); }
    if cartridge.fiscal_crest_digest == [0u8; 32] || cartridge.legislative_uri_digest == [0u8; 32] { return Err(TaxError::InvalidSealDigest); }
    if !bps_valid(cartridge.royalty_cap_bps()) || !bps_valid(cartridge.gst_b2c_bps()) { return Err(TaxError::InvalidBasisPoints); }
    if CarfDcrrPosture::from_u8(cartridge.carf_posture).is_none() { return Err(TaxError::InvalidCartridge); }
    if cartridge.effective_from_epoch > cartridge.effective_until_epoch { return Err(TaxError::InstrumentExpiredOrInactive); }
    let cbor_len = usize::try_from(cartridge.cbor_ld_len).map_err(|_| TaxError::InvalidCborLd)?;
    if cbor_len > CARTRIDGE_CBOR_CAPACITY { return Err(TaxError::InvalidCborLd); }
    if cartridge.cbor_ld_payload[cbor_len..].iter().any(|&b| b != 0) { return Err(TaxError::TrailingBytes); }
    let payload = &cartridge.cbor_ld_payload[..cbor_len];
    if !ct_eq_32(&cartridge.payload_merkle_root, blake3::hash(payload).as_bytes()) { return Err(TaxError::InvalidSealDigest); }

    let mut r = CanonicalCborReader::new(payload);
    r.expect_cbor_ld_tag().map_err(map_cbor_err)?;
    if r.read_map_len().map_err(map_cbor_err)? != 10 { return Err(TaxError::InvalidCborLd); }
    let mut prev = None;
    expect_cbor_u64(&mut r, &mut prev, "car", cartridge.carf_posture as u64)?;
    expect_cbor_u64(&mut r, &mut prev, "dst", cartridge.residence_iso3166 as u64)?;
    expect_cbor_u64(&mut r, &mut prev, "flg", cartridge.flags as u64)?;
    expect_cbor_u64(&mut r, &mut prev, "gst", cartridge.gst_b2c_bps_u16 as u64)?;
    expect_cbor_u64(&mut r, &mut prev, "rwt", cartridge.royalty_cap_bps_u16 as u64)?;
    expect_cbor_u64(&mut r, &mut prev, "src", cartridge.source_iso3166 as u64)?;
    expect_cbor_u64(&mut r, &mut prev, "from", cartridge.effective_from_epoch)?;
    if r.read_sorted_tstr_key(&mut prev).map_err(map_cbor_err)? != "seal" { return Err(TaxError::InvalidCborLd); }
    if !ct_eq_32(&read_bstr_32(&mut r)?, &cartridge.fiscal_crest_digest) { return Err(TaxError::InvalidSealDigest); }
    expect_cbor_u64(&mut r, &mut prev, "until", cartridge.effective_until_epoch)?;
    if r.read_sorted_tstr_key(&mut prev).map_err(map_cbor_err)? != "legUri" { return Err(TaxError::InvalidCborLd); }
    if !ct_eq_32(&read_bstr_32(&mut r)?, &cartridge.legislative_uri_digest) { return Err(TaxError::InvalidSealDigest); }
    r.finish().map_err(map_cbor_err)?;

    let count = cartridge.witness_count as usize;
    if count > MAX_WITNESS_SLOTS { return Err(TaxError::InvalidCartridge); }
    let digest = cartridge.signing_digest();
    for i in 0..count {
        let slot = &cartridge.witnesses[i];
        if slot._reserved_pad != 0 || (slot.witness_flags & !WITNESS_FLAG_MLDSA65) != 0 { return Err(TaxError::NonZeroReservedFlags); }
        if slot.fiduciary_pk_digest == [0u8; 32] || slot.signature_digest == [0u8; 32] { return Err(TaxError::InvalidCartridge); }
        let att = compute_attestation_digest(&digest, &slot.fiduciary_pk_digest, &slot.signature_digest, slot.attested_epoch);
        if !ct_eq_32(&slot.attestation_digest, &att) { return Err(TaxError::InvalidSealDigest); }
        for j in 0..i {
            if ct_eq_32(&cartridge.witnesses[j].fiduciary_pk_digest, &slot.fiduciary_pk_digest) {
                return Err(TaxError::DuplicateFiduciaryWitness);
            }
        }
    }
    if cartridge.witnesses[count..].iter().any(|s| !s.is_empty()) { return Err(TaxError::TrailingBytes); }
    Ok(())
}

/// Compiles an unsigned 4 KiB-aligned `SemanticInstrumentCartridge`, failing closed on zero crest or ISO-3166 codes.
pub fn compile_instrument_cartridge(spec: &InstrumentSpec) -> Result<SemanticInstrumentCartridge, TaxError> {
    if (spec.flags & !INSTRUMENT_KNOWN_FLAGS_MASK) != 0 { return Err(TaxError::NonZeroReservedFlags); }
    if !iso3166_valid(spec.source_iso3166) || !iso3166_valid(spec.residence_iso3166) { return Err(TaxError::InvalidJurisdictionCode); }
    if spec.fiscal_crest_digest == [0u8; 32] || spec.legislative_uri_digest == [0u8; 32] { return Err(TaxError::InvalidSealDigest); }
    if !bps_valid(spec.royalty_cap_bps) || !bps_valid(spec.gst_b2c_bps) { return Err(TaxError::InvalidBasisPoints); }
    if spec.effective_from_epoch > spec.effective_until_epoch { return Err(TaxError::InstrumentExpiredOrInactive); }
    let mut cbor_ld_payload = [0u8; CARTRIDGE_CBOR_CAPACITY];
    let cbor_len = encode_canonical_cbor_ld(spec, &mut cbor_ld_payload)?;
    let payload_merkle_root = *blake3::hash(&cbor_ld_payload[..cbor_len]).as_bytes();
    Ok(SemanticInstrumentCartridge {
        magic: INSTRUMENT_MAGIC, version: INSTRUMENT_VERSION,
        source_iso3166: spec.source_iso3166, residence_iso3166: spec.residence_iso3166,
        royalty_cap_bps_u16: spec.royalty_cap_bps as u16, gst_b2c_bps_u16: spec.gst_b2c_bps as u16,
        carf_posture: spec.carf_posture.as_u8(), witness_count: 0, flags: spec.flags,
        effective_from_epoch: spec.effective_from_epoch, effective_until_epoch: spec.effective_until_epoch,
        legislative_uri_digest: spec.legislative_uri_digest, fiscal_crest_digest: spec.fiscal_crest_digest,
        payload_merkle_root, cbor_ld_len: cbor_len as u32, _reserved_hdr: 0,
        witnesses: [FiduciaryWitnessSlot::EMPTY; MAX_WITNESS_SLOTS], cbor_ld_payload,
    })
}

/// Deterministically signs a cartridge with FIPS 204 `ML-DSA-65` and returns a detached witness.
pub fn sign_cartridge_mldsa_witness(cartridge: &SemanticInstrumentCartridge, sk: &ExpandedSigningKey<MlDsa65>) -> Result<FiduciaryMlDsaWitness, TaxError> {
    let sig = sk.sign_deterministic(&cartridge.signing_digest(), CTX_SEMANTIC_INSTRUMENT).map_err(|_| TaxError::InvalidMlDsaKeyOrSignature)?;
    let mut signature = [0u8; ML_DSA_65_SIG_LEN];
    signature.copy_from_slice(sig.encode().as_slice());
    let vk = sk.verifying_key().clone();
    Ok(FiduciaryMlDsaWitness { fiduciary_public_key: encode_mldsa65_vk(&vk), signature })
}

/// Verifies and pins a detached `ML-DSA-65` witness commitment into the next free cartridge slot.
pub fn attach_mldsa_witness(cartridge: &mut SemanticInstrumentCartridge, witness: &FiduciaryMlDsaWitness, attested_epoch: u64) -> Result<[u8; 32], TaxError> {
    verify_cartridge_core(cartridge)?;
    let idx = cartridge.witness_count as usize;
    if idx >= MAX_WITNESS_SLOTS { return Err(TaxError::InvalidCartridge); }
    let digest = cartridge.signing_digest();
    let (pk_digest, sig_digest) = verify_mldsa_detached(&digest, witness)?;
    if cartridge.witnesses[..idx].iter().any(|p| ct_eq_32(&p.fiduciary_pk_digest, &pk_digest)) {
        return Err(TaxError::DuplicateFiduciaryWitness);
    }
    cartridge.witnesses[idx] = FiduciaryWitnessSlot {
        fiduciary_pk_digest: pk_digest, signature_digest: sig_digest,
        attestation_digest: compute_attestation_digest(&digest, &pk_digest, &sig_digest, attested_epoch),
        attested_epoch, witness_flags: WITNESS_FLAG_MLDSA65, _reserved_pad: 0,
    };
    cartridge.witness_count += 1;
    Ok(pk_digest)
}

/// Compiles and signs a `SemanticInstrumentCartridge` with one fiduciary key (attach additional witnesses via [`attach_mldsa_witness`]).
pub fn compile_and_sign_instrument_cartridge(
    spec: &InstrumentSpec, sk: &ExpandedSigningKey<MlDsa65>, attested_epoch: u64,
) -> Result<(SemanticInstrumentCartridge, FiduciaryMlDsaWitness), TaxError> {
    let mut cartridge = compile_instrument_cartridge(spec)?;
    let witness = sign_cartridge_mldsa_witness(&cartridge, sk)?;
    attach_mldsa_witness(&mut cartridge, &witness, attested_epoch)?;
    Ok((cartridge, witness))
}

/// Parses a strict Turtle instrument definition and compiles its canonical CBOR-LD page.
pub fn compile_instrument_turtle_with_interval(
    turtle: &str, effective_from_epoch: u64, effective_until_epoch: u64, fiscal_crest_digest: [u8; 32],
) -> Result<SemanticInstrumentCartridge, TaxError> {
    let parsed = parse_instrument_turtle(turtle)?;
    let flags = active_regime_flags_at(effective_from_epoch)
        | if parsed.treaty_in_force { INSTRUMENT_FLAG_TREATY_IN_FORCE } else { 0 };
    compile_instrument_cartridge(&InstrumentSpec {
        source_iso3166: parsed.source_iso3166,
        residence_iso3166: parsed.residence_iso3166,
        royalty_cap_bps: parsed.royalty_cap_bps,
        gst_b2c_bps: parsed.gst_b2c_bps,
        carf_posture: parsed.carf_posture,
        flags,
        effective_from_epoch,
        effective_until_epoch,
        legislative_uri_digest: parsed.legislative_uri_digest,
        fiscal_crest_digest,
    })
}

/// Parses a strict Turtle instrument definition, compiles it, and attaches a fiduciary `ML-DSA-65` witness.
pub fn compile_and_sign_instrument_turtle(
    turtle: &str, effective_from_epoch: u64, effective_until_epoch: u64, fiscal_crest_digest: [u8; 32],
    sk: &ExpandedSigningKey<MlDsa65>, attested_epoch: u64,
) -> Result<(SemanticInstrumentCartridge, FiduciaryMlDsaWitness), TaxError> {
    let mut cartridge = compile_instrument_turtle_with_interval(turtle, effective_from_epoch, effective_until_epoch, fiscal_crest_digest)?;
    let witness = sign_cartridge_mldsa_witness(&cartridge, sk)?;
    attach_mldsa_witness(&mut cartridge, &witness, attested_epoch)?;
    Ok((cartridge, witness))
}

fn is_pinned(digest: &[u8; 32], trusted: &[[u8; 32]]) -> bool {
    let mut ok = false;
    for t in trusted {
        if *t != [0u8; 32] {
            ok |= ct_eq_32(digest, t);
        }
    }
    ok
}

/// Verifies cartridge integrity, temporal validity, explicit quorum (`1..=MAX_WITNESS_SLOTS`) of
/// detached pinned `ML-DSA-65` fiduciary witnesses, and evaluates CARF/DCRR dynamically at `eval_epoch`.
pub fn verify_instrument_cartridge_mldsa(
    cartridge: &SemanticInstrumentCartridge, eval_epoch: u64, trusted_fiduciary_pk_digests: &[[u8; 32]],
    witnesses: &[FiduciaryMlDsaWitness], min_witnesses: usize,
) -> Result<ActiveInstrumentStatus, TaxError> {
    verify_cartridge_core(cartridge)?;
    if !cartridge.is_active_at(eval_epoch) { return Err(TaxError::InstrumentExpiredOrInactive); }
    let required = min_witnesses.max(1);
    if required > MAX_WITNESS_SLOTS { return Err(TaxError::InsufficientFiduciaryWitnesses); }
    let slot_count = cartridge.witness_count as usize;
    for slot in &cartridge.witnesses[..slot_count] {
        if !is_pinned(&slot.fiduciary_pk_digest, trusted_fiduciary_pk_digests) {
            return Err(TaxError::UntrustedFiduciaryWitness);
        }
    }
    let digest = cartridge.signing_digest();
    let mut matched = [false; MAX_WITNESS_SLOTS];
    for w in witnesses {
        let (pk_digest, sig_digest) = verify_mldsa_detached(&digest, w)?;
        if !is_pinned(&pk_digest, trusted_fiduciary_pk_digests) { return Err(TaxError::UntrustedFiduciaryWitness); }
        let idx = (0..slot_count)
            .find(|&i| ct_eq_32(&cartridge.witnesses[i].fiduciary_pk_digest, &pk_digest) && ct_eq_32(&cartridge.witnesses[i].signature_digest, &sig_digest))
            .ok_or(TaxError::InvalidMlDsaKeyOrSignature)?;
        if matched[idx] { return Err(TaxError::DuplicateFiduciaryWitness); }
        matched[idx] = true;
    }
    let verified_witnesses = matched.iter().filter(|&&m| m).count();
    if verified_witnesses < required { return Err(TaxError::InsufficientFiduciaryWitnesses); }
    let effective_flags = cartridge.effective_flags_at(eval_epoch);
    Ok(ActiveInstrumentStatus {
        effective_flags,
        carf_active: (effective_flags & INSTRUMENT_FLAG_CARF_ACTIVE) != 0,
        dcrr_active: (effective_flags & INSTRUMENT_FLAG_DCRR_ACTIVE) != 0,
        verified_witnesses,
    })
}

/// Default fail-closed verification requiring `>= MIN_INSTRUMENT_FIDUCIARY_WITNESSES` (2) detached
/// pinned `ML-DSA-65` signatures and returning dynamic CARF/DCRR status at `eval_epoch`.
pub fn verify_instrument_cartridge(
    cartridge: &SemanticInstrumentCartridge, eval_epoch: u64,
    trusted_fiduciary_pk_digests: &[[u8; 32]], witnesses: &[FiduciaryMlDsaWitness],
) -> Result<ActiveInstrumentStatus, TaxError> {
    verify_instrument_cartridge_mldsa(cartridge, eval_epoch, trusted_fiduciary_pk_digests, witnesses, MIN_INSTRUMENT_FIDUCIARY_WITNESSES)
}

/// Selects the active verified instrument for `(source_iso3166, residence_iso3166)` at `eval_epoch`,
/// verifying detached `ML-DSA-65` multi-fiduciary signatures (defaults to `>= 2` when `min_witnesses == 0`).
pub fn select_active_instrument<'a>(
    cartridges: &'a [(&'a SemanticInstrumentCartridge, &'a [FiduciaryMlDsaWitness])],
    eval_epoch: u64, source_iso3166: u16, residence_iso3166: u16,
    trusted_fiduciary_pk_digests: &[[u8; 32]], min_witnesses: usize,
) -> Result<(&'a SemanticInstrumentCartridge, ActiveInstrumentStatus), TaxError> {
    if cartridges.is_empty() { return Err(TaxError::EmptyInstrumentSet); }
    let required = if min_witnesses == 0 { MIN_INSTRUMENT_FIDUCIARY_WITNESSES } else { min_witnesses };
    let mut best: Option<(&'a SemanticInstrumentCartridge, ActiveInstrumentStatus)> = None;
    for &(c, ws) in cartridges {
        if c.source_iso3166 != source_iso3166 || c.residence_iso3166 != residence_iso3166 { continue; }
        let Ok(status) = verify_instrument_cartridge_mldsa(c, eval_epoch, trusted_fiduciary_pk_digests, ws, required) else { continue };
        best = match best {
            None => Some((c, status)),
            Some((p, _)) if (c.effective_from_epoch, c.effective_until_epoch) > (p.effective_from_epoch, p.effective_until_epoch) => Some((c, status)),
            Some(prev) => Some(prev),
        };
    }
    best.ok_or(TaxError::NoActiveInstrument)
}

#[cfg(test)]
#[path = "instrument_tests.rs"]
mod tests;
