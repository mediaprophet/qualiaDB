// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Signed 4 KiB-aligned `SemanticInstrumentCartridge` compiler, canonical CBOR-LD codec,
//! lightweight Turtle parser, and pinned FIPS 204 `ML-DSA-65` fiduciary verification.

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{
    ct_eq_32, decode_mldsa65_vk, encode_mldsa65_vk, CanonicalCborReader, CanonicalCborWriter,
    CborError, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

use crate::{bps_valid, BasisPoints, CarfDcrrPosture, TaxError, CARF_COLLECTION_START_EPOCH, DCRR_EFFECTIVE_EPOCH};

pub const INSTRUMENT_MAGIC: [u8; 8] = *b"QINST42\0";
pub const INSTRUMENT_VERSION: u16 = 1;
pub const MAX_WITNESS_SLOTS: usize = 4;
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
    pub fiduciary_pk_digest: [u8; 32], pub signature_digest: [u8; 32], pub attestation_digest: [u8; 32],
    pub attested_epoch: u64, pub witness_flags: u32, pub _reserved_pad: u32,
}

impl FiduciaryWitnessSlot {
    pub const EMPTY: Self = Self {
        fiduciary_pk_digest: [0u8; 32], signature_digest: [0u8; 32],
        attestation_digest: [0u8; 32], attested_epoch: 0, witness_flags: 0, _reserved_pad: 0,
    };
    #[inline] pub fn is_empty(&self) -> bool { *self == Self::EMPTY }
}

/// 4,096-byte page-aligned signed `.q42` semantic tax instrument cartridge.
#[repr(C, align(4096))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SemanticInstrumentCartridge {
    pub magic: [u8; 8], pub version: u16, pub source_iso3166: u16, pub residence_iso3166: u16,
    pub royalty_cap_bps_u16: u16, pub gst_b2c_bps_u16: u16, pub carf_posture: u8, pub witness_count: u8,
    pub flags: u32, pub effective_from_epoch: u64, pub effective_until_epoch: u64,
    pub legislative_uri_digest: [u8; 32], pub fiscal_crest_digest: [u8; 32], pub payload_merkle_root: [u8; 32],
    pub cbor_ld_len: u32, pub _reserved_hdr: u32,
    pub witnesses: [FiduciaryWitnessSlot; MAX_WITNESS_SLOTS],
    pub cbor_ld_payload: [u8; CARTRIDGE_CBOR_CAPACITY],
}

impl SemanticInstrumentCartridge {
    /// Computes the BLAKE3 digest signed by every fiduciary `ML-DSA-65` witness.
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-tax/instrument-signing/v1\0");
        h.update(&self.magic); h.update(&self.version.to_le_bytes());
        h.update(&self.source_iso3166.to_le_bytes()); h.update(&self.residence_iso3166.to_le_bytes());
        h.update(&self.royalty_cap_bps_u16.to_le_bytes()); h.update(&self.gst_b2c_bps_u16.to_le_bytes());
        h.update(&[self.carf_posture]); h.update(&self.flags.to_le_bytes());
        h.update(&self.effective_from_epoch.to_le_bytes()); h.update(&self.effective_until_epoch.to_le_bytes());
        h.update(&self.legislative_uri_digest); h.update(&self.fiscal_crest_digest);
        h.update(&self.payload_merkle_root); h.update(&self.cbor_ld_len.to_le_bytes());
        *h.finalize().as_bytes()
    }
    #[inline] pub const fn royalty_cap_bps(&self) -> BasisPoints { self.royalty_cap_bps_u16 as BasisPoints }
    #[inline] pub const fn gst_b2c_bps(&self) -> BasisPoints { self.gst_b2c_bps_u16 as BasisPoints }
    #[inline] pub const fn is_active_at(&self, epoch: u64) -> bool { self.effective_from_epoch <= epoch && epoch <= self.effective_until_epoch }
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
    pub source_iso3166: u16, pub residence_iso3166: u16,
    pub royalty_cap_bps: BasisPoints, pub gst_b2c_bps: BasisPoints,
    pub carf_posture: CarfDcrrPosture, pub flags: u32,
    pub effective_from_epoch: u64, pub effective_until_epoch: u64,
    pub legislative_uri_digest: [u8; 32], pub fiscal_crest_digest: [u8; 32],
}

fn compute_attestation_digest(signing_digest: &[u8; 32], pk_digest: &[u8; 32], sig_digest: &[u8; 32], attested_epoch: u64) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-tax/witness-attestation/v1\0"); h.update(signing_digest);
    h.update(pk_digest); h.update(sig_digest); h.update(&attested_epoch.to_le_bytes());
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

/// Validates header invariants, reserved bits, zero trailing bytes, BLAKE3 root,
/// strict RFC 8949 §4.2 sorted-key CBOR-LD payload parity, and witness slot commitments.
pub fn verify_cartridge_core(cartridge: &SemanticInstrumentCartridge) -> Result<(), TaxError> {
    if cartridge.magic != INSTRUMENT_MAGIC || cartridge.version != INSTRUMENT_VERSION { return Err(TaxError::InvalidMagicOrVersion); }
    if cartridge._reserved_hdr != 0 || (cartridge.flags & !INSTRUMENT_KNOWN_FLAGS_MASK) != 0 { return Err(TaxError::NonZeroReservedFlags); }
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
            if ct_eq_32(&cartridge.witnesses[j].fiduciary_pk_digest, &slot.fiduciary_pk_digest) { return Err(TaxError::DuplicateFiduciaryWitness); }
        }
    }
    if cartridge.witnesses[count..].iter().any(|s| !s.is_empty()) { return Err(TaxError::TrailingBytes); }
    Ok(())
}

/// Compiles an unsigned 4 KiB-aligned `SemanticInstrumentCartridge` with canonical CBOR-LD payload.
pub fn compile_instrument_cartridge(spec: &InstrumentSpec) -> Result<SemanticInstrumentCartridge, TaxError> {
    if (spec.flags & !INSTRUMENT_KNOWN_FLAGS_MASK) != 0 { return Err(TaxError::NonZeroReservedFlags); }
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

/// Compiles and signs a `SemanticInstrumentCartridge` using a fiduciary `ML-DSA-65` expanded key.
pub fn compile_and_sign_instrument_cartridge(
    spec: &InstrumentSpec, sk: &ExpandedSigningKey<MlDsa65>, attested_epoch: u64,
) -> Result<(SemanticInstrumentCartridge, FiduciaryMlDsaWitness), TaxError> {
    let mut cartridge = compile_instrument_cartridge(spec)?;
    let witness = sign_cartridge_mldsa_witness(&cartridge, sk)?;
    attach_mldsa_witness(&mut cartridge, &witness, attested_epoch)?;
    Ok((cartridge, witness))
}

fn strip_ttl(raw: &str) -> &str { raw.trim().trim_end_matches(|c| c == '.' || c == ';' || c == ',').trim() }

fn parse_turtle_u64(raw: &str) -> Result<u64, TaxError> {
    let t = strip_ttl(raw);
    let num = if let Some(rest) = t.strip_prefix('"') { &rest[..rest.find('"').ok_or(TaxError::InvalidTurtleSchema)?] } else { t };
    if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) { return Err(TaxError::IntegerOutOfRange); }
    num.parse::<u64>().map_err(|_| TaxError::IntegerOutOfRange)
}

fn parse_turtle_u16(raw: &str) -> Result<u16, TaxError> { u16::try_from(parse_turtle_u64(raw)?).map_err(|_| TaxError::IntegerOutOfRange) }

fn parse_turtle_bps(raw: &str) -> Result<BasisPoints, TaxError> {
    let v = u32::try_from(parse_turtle_u64(raw)?).map_err(|_| TaxError::IntegerOutOfRange)?;
    if bps_valid(v) { Ok(v) } else { Err(TaxError::IntegerOutOfRange) }
}

/// Parses a `#![no_std]` Turtle instrument definition with checked integer conversion and temporal bounds.
pub fn compile_instrument_turtle_with_interval(
    turtle: &str, effective_from_epoch: u64, effective_until_epoch: u64, fiscal_crest_digest: [u8; 32],
) -> Result<SemanticInstrumentCartridge, TaxError> {
    let (mut src, mut dst, mut rwt, mut gst, mut leg) = (None, None, None, None, None);
    let mut posture = CarfDcrrPosture::NonTransferableProvenanceRecord;
    let mut flags = if effective_from_epoch >= CARF_COLLECTION_START_EPOCH { INSTRUMENT_FLAG_CARF_ACTIVE } else { 0 };
    if effective_from_epoch >= DCRR_EFFECTIVE_EPOCH { flags |= INSTRUMENT_FLAG_DCRR_ACTIVE; }
    for line in turtle.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with("@prefix") { continue; }
        let Some((pred, rest)) = t.split_once(char::is_whitespace) else { continue; };
        match pred {
            "qtax:sourceState" => src = Some(parse_turtle_u16(rest)?),
            "qtax:residenceState" => dst = Some(parse_turtle_u16(rest)?),
            "qtax:royaltyCapBasisPoints" => rwt = Some(parse_turtle_bps(rest)?),
            "qtax:indirectTaxB2cBasisPoints" => gst = Some(parse_turtle_bps(rest)?),
            "qinst:treatyInForce" => match strip_ttl(rest) {
                "true" => flags |= INSTRUMENT_FLAG_TREATY_IN_FORCE,
                "false" => flags &= !INSTRUMENT_FLAG_TREATY_IN_FORCE,
                _ => return Err(TaxError::InvalidTurtleSchema),
            },
            "qinst:authoritativeLegislationUri" => {
                let inner = strip_ttl(rest).strip_prefix('<').and_then(|s| s.strip_suffix('>')).ok_or(TaxError::InvalidTurtleSchema)?;
                if inner.is_empty() { return Err(TaxError::InvalidTurtleSchema); }
                leg = Some(*blake3::hash(inner.as_bytes()).as_bytes());
            }
            "qtax:carfPosture" => {
                let v = strip_ttl(rest);
                posture = match v {
                    "qtax:NonTransferableProvenanceRecord" => CarfDcrrPosture::NonTransferableProvenanceRecord,
                    "qtax:ClosedLoopUtilityAllocation" => CarfDcrrPosture::ClosedLoopUtilityAllocation,
                    "qtax:ReportableSettlementExchangeEvent" => CarfDcrrPosture::ReportableSettlementExchangeEvent,
                    "qtax:RoutedUnderCrs" => CarfDcrrPosture::RoutedUnderCrs,
                    "qtax:PeerTransferNoRcasp" => CarfDcrrPosture::PeerTransferNoRcasp,
                    _ => CarfDcrrPosture::from_u8(u8::try_from(parse_turtle_u64(v)?).map_err(|_| TaxError::IntegerOutOfRange)?).ok_or(TaxError::InvalidTurtleSchema)?,
                };
            }
            _ => {}
        }
    }
    compile_instrument_cartridge(&InstrumentSpec {
        source_iso3166: src.ok_or(TaxError::InvalidTurtleSchema)?, residence_iso3166: dst.ok_or(TaxError::InvalidTurtleSchema)?,
        royalty_cap_bps: rwt.ok_or(TaxError::InvalidTurtleSchema)?, gst_b2c_bps: gst.ok_or(TaxError::InvalidTurtleSchema)?,
        carf_posture: posture, flags, effective_from_epoch, effective_until_epoch,
        legislative_uri_digest: leg.ok_or(TaxError::InvalidTurtleSchema)?, fiscal_crest_digest,
    })
}

/// Parses a Turtle instrument definition, compiles its canonical CBOR-LD page, and signs it with `ML-DSA-65`.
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
    for t in trusted { ok |= ct_eq_32(digest, t); }
    ok
}

/// Verifies cartridge integrity, temporal validity, and pinned witness-slot digests against `trusted_fiduciary_pk_digests`.
pub fn verify_instrument_cartridge(
    cartridge: &SemanticInstrumentCartridge, eval_epoch: u64, trusted_fiduciary_pk_digests: &[[u8; 32]], min_witnesses: usize,
) -> Result<(), TaxError> {
    verify_cartridge_core(cartridge)?;
    if !cartridge.is_active_at(eval_epoch) { return Err(TaxError::InstrumentExpiredOrInactive); }
    let required = min_witnesses.max(1);
    let mut count = 0usize;
    for slot in &cartridge.witnesses[..cartridge.witness_count as usize] {
        if !is_pinned(&slot.fiduciary_pk_digest, trusted_fiduciary_pk_digests) { return Err(TaxError::UntrustedFiduciaryWitness); }
        count += 1;
    }
    if count < required { Err(TaxError::InsufficientFiduciaryWitnesses) } else { Ok(()) }
}

/// Verifies a cartridge plus full detached FIPS 204 `ML-DSA-65` signatures pinned to trusted fiduciary key digests.
pub fn verify_instrument_cartridge_mldsa(
    cartridge: &SemanticInstrumentCartridge, eval_epoch: u64, trusted_fiduciary_pk_digests: &[[u8; 32]],
    witnesses: &[FiduciaryMlDsaWitness], min_witnesses: usize,
) -> Result<(), TaxError> {
    verify_instrument_cartridge(cartridge, eval_epoch, trusted_fiduciary_pk_digests, min_witnesses)?;
    let (digest, slot_count) = (cartridge.signing_digest(), cartridge.witness_count as usize);
    let mut matched = [false; MAX_WITNESS_SLOTS];
    for w in witnesses {
        let (pk_digest, sig_digest) = verify_mldsa_detached(&digest, w)?;
        if !is_pinned(&pk_digest, trusted_fiduciary_pk_digests) { return Err(TaxError::UntrustedFiduciaryWitness); }
        let idx = (0..slot_count).find(|&i| ct_eq_32(&cartridge.witnesses[i].fiduciary_pk_digest, &pk_digest) && ct_eq_32(&cartridge.witnesses[i].signature_digest, &sig_digest)).ok_or(TaxError::InvalidMlDsaKeyOrSignature)?;
        if matched[idx] { return Err(TaxError::DuplicateFiduciaryWitness); }
        matched[idx] = true;
    }
    if matched.iter().filter(|&&m| m).count() < min_witnesses.max(1) { Err(TaxError::InsufficientFiduciaryWitnesses) } else { Ok(()) }
}

/// Selects the active verified instrument for `(source_iso3166, residence_iso3166)` at `eval_epoch`.
pub fn select_active_instrument<'a>(
    cartridges: &'a [SemanticInstrumentCartridge], eval_epoch: u64, source_iso3166: u16, residence_iso3166: u16,
    trusted_fiduciary_pk_digests: &[[u8; 32]], min_witnesses: usize,
) -> Result<&'a SemanticInstrumentCartridge, TaxError> {
    if cartridges.is_empty() { return Err(TaxError::EmptyInstrumentSet); }
    let mut best: Option<&'a SemanticInstrumentCartridge> = None;
    for c in cartridges {
        if c.source_iso3166 != source_iso3166 || c.residence_iso3166 != residence_iso3166 { continue; }
        if verify_instrument_cartridge(c, eval_epoch, trusted_fiduciary_pk_digests, min_witnesses).is_err() { continue; }
        best = match best {
            None => Some(c),
            Some(p) if (c.effective_from_epoch, c.effective_until_epoch) > (p.effective_from_epoch, p.effective_until_epoch) => Some(c),
            Some(p) => Some(p),
        };
    }
    best.ok_or(TaxError::NoActiveInstrument)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FY2026_TTL: &str = "qinst:authoritativeLegislationUri <https://www.legislation.gov.au/F2026L00001> ;\nqtax:sourceState 36 ;\nqtax:residenceState 840 ;\nqtax:royaltyCapBasisPoints 1000 ;\nqtax:indirectTaxB2cBasisPoints 1000 ;\nqinst:treatyInForce true ;\nqtax:carfPosture qtax:ClosedLoopUtilityAllocation .";
    const DCRR_2027_TTL: &str = "qinst:authoritativeLegislationUri <https://www.legislation.gov.au/F2027L00701> ;\nqtax:sourceState \"36\"^^xsd:unsignedShort ;\nqtax:residenceState \"840\"^^xsd:unsignedShort ;\nqtax:royaltyCapBasisPoints 500 ;\nqtax:indirectTaxB2cBasisPoints 1000 ;\nqinst:treatyInForce true ;\nqtax:carfPosture qtax:ReportableSettlementExchangeEvent .";

    fn key_and_pin(seed: [u8; 32]) -> (ExpandedSigningKey<MlDsa65>, [u8; 32]) {
        let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&seed.into());
        let vk = sk.verifying_key().clone();
        (sk, *blake3::hash(&encode_mldsa65_vk(&vk)).as_bytes())
    }

    #[test]
    fn fy2026_vs_july_2027_carf_switch_and_mldsa_roundtrip() {
        let ((sk1, pin1), (sk2, pin2)) = (key_and_pin([0x11u8; 32]), key_and_pin([0x22u8; 32]));
        let (c26, w26) = compile_and_sign_instrument_turtle(FY2026_TTL, 1_767_225_600, DCRR_EFFECTIVE_EPOCH - 1, [0x5Au8; 32], &sk1, 1_767_225_600).unwrap();
        let (c27, w27) = compile_and_sign_instrument_turtle(DCRR_2027_TTL, DCRR_EFFECTIVE_EPOCH, DCRR_EFFECTIVE_EPOCH + 31_536_000, [0xA5u8; 32], &sk2, DCRR_EFFECTIVE_EPOCH).unwrap();
        let trusted = [pin1, pin2];
        assert_eq!(c26.flags & INSTRUMENT_FLAG_DCRR_ACTIVE, 0);
        assert_ne!(c27.flags & (INSTRUMENT_FLAG_CARF_ACTIVE | INSTRUMENT_FLAG_DCRR_ACTIVE), 0);
        verify_instrument_cartridge_mldsa(&c26, 1_780_000_000, &trusted, &[w26], 1).unwrap();
        verify_instrument_cartridge_mldsa(&c27, DCRR_EFFECTIVE_EPOCH + 100, &trusted, &[w27], 1).unwrap();
        let all = [c26, c27];
        assert_eq!(select_active_instrument(&all, 1_780_000_000, 36, 840, &trusted, 1).unwrap().royalty_cap_bps(), 1_000);
        assert_eq!(select_active_instrument(&all, DCRR_EFFECTIVE_EPOCH + 100, 36, 840, &trusted, 1).unwrap().royalty_cap_bps(), 500);
    }

    #[test]
    fn rejects_untrusted_forged_tampered_duplicate_reserved_trailing_and_oob_turtle() {
        let ((sk_ok, pin_ok), (sk_bad, _)) = (key_and_pin([0x33u8; 32]), key_and_pin([0x44u8; 32]));
        let spec = InstrumentSpec {
            source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1_000, gst_b2c_bps: 1_000,
            carf_posture: CarfDcrrPosture::ReportableSettlementExchangeEvent, flags: INSTRUMENT_FLAG_TREATY_IN_FORCE,
            effective_from_epoch: 100, effective_until_epoch: 500, legislative_uri_digest: [0x12u8; 32], fiscal_crest_digest: [0x34u8; 32],
        };
        let (mut cart, w_ok) = compile_and_sign_instrument_cartridge(&spec, &sk_ok, 100).unwrap();
        assert_eq!(verify_instrument_cartridge_mldsa(&cart, 200, &[[0x99u8; 32]], &[w_ok.clone()], 1), Err(TaxError::UntrustedFiduciaryWitness));
        assert_eq!(attach_mldsa_witness(&mut cart, &w_ok, 101), Err(TaxError::DuplicateFiduciaryWitness));
        let mut bad_sig = w_ok; bad_sig.signature[0] ^= 0x01;
        assert_eq!(verify_instrument_cartridge_mldsa(&cart, 200, &[pin_ok], &[bad_sig], 1), Err(TaxError::InvalidMlDsaKeyOrSignature));
        let mut bad_seal = cart; bad_seal.fiscal_crest_digest[0] ^= 0xFF;
        assert_eq!(verify_instrument_cartridge(&bad_seal, 200, &[pin_ok], 1), Err(TaxError::InvalidSealDigest));
        let mut bad_flag = cart; bad_flag.flags |= 1 << 31;
        assert_eq!(verify_instrument_cartridge(&bad_flag, 200, &[pin_ok], 1), Err(TaxError::NonZeroReservedFlags));
        let mut bad_trail = cart; bad_trail.cbor_ld_payload[bad_trail.cbor_ld_len as usize] = 0xFF;
        assert_eq!(verify_instrument_cartridge(&bad_trail, 200, &[pin_ok], 1), Err(TaxError::TrailingBytes));
        let (u_cart, u_w) = compile_and_sign_instrument_cartridge(&spec, &sk_bad, 100).unwrap();
        assert_eq!(verify_instrument_cartridge_mldsa(&u_cart, 200, &[pin_ok], &[u_w], 1), Err(TaxError::UntrustedFiduciaryWitness));
        let mut bad_cbor = compile_instrument_cartridge(&spec).unwrap();
        bad_cbor.cbor_ld_payload[10..13].copy_from_slice(b"car");
        bad_cbor.payload_merkle_root = *blake3::hash(&bad_cbor.cbor_ld_payload[..bad_cbor.cbor_ld_len as usize]).as_bytes();
        assert_eq!(verify_cartridge_core(&bad_cbor), Err(TaxError::UnsortedOrDuplicateCborKey));
        let oob = "qinst:authoritativeLegislationUri <https://x> ;\nqtax:sourceState 70000 ;\nqtax:residenceState 840 ;\nqtax:royaltyCapBasisPoints 1000 ;\nqtax:indirectTaxB2cBasisPoints 1000 .";
        assert_eq!(compile_instrument_turtle_with_interval(oob, 1, 2, [0u8; 32]), Err(TaxError::IntegerOutOfRange));
    }
}
