// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Canonical RFC 8949 §4.2 CBOR-LD `PROV-O` withholding certificate codec and Tier-B `.hmc` v1.1
//! `FiscalSeal` minting/verification bound to `AnchorDomain::FiscalSeal` using canonical stream ID `0x22`.

use hmc_kit::{
    verify_tier_a_10d, verify_tier_b_hmc, write_tier_a_10d, write_tier_b_hmc, HmcError,
    HmcStreamInput, TenDV2Header, MAGIC_10D_V2, SEC_HOLO, STREAM_ID_CREST_MANIFOLD_10D,
    STREAM_ID_CREST_SPECTRA_EMF, TEN_D_FLAG_CALM_REDUCED_MOTION, TIER_A_10D_MAX_BYTES,
    TIER_B_HMC_CREST_MAX_BYTES,
};
use ml_dsa::{ExpandedSigningKey, MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use qualia_token_media::{derive_anchor128, verify_anchor128, Anchor128, AnchorDomain, AnchorError, CrestPreset};
use qualia_vault::{
    ct_eq_32, encode_mldsa65_vk, CanonicalCborReader, CanonicalCborWriter, LeU128,
    SettlementRailMode, BASIS_POINTS_ONE_HUNDRED_PCT,
};

use crate::{
    EscrowState, RemittanceEndpoint, SettlementOutputSplit, TaxEscrowInstruction, TaxVaultError,
    ESCROW_FLAG_DUAL_LEG_BROKERED, ESCROW_FLAG_PLAN_EXEMPT, ESCROW_KNOWN_FLAGS_MASK,
    QL42_OP_RETURN_LEN, SPLIT_FLAG_CONSERVED_70_20_10, SPLIT_FLAG_DUAL_LEG_BROKERED,
    SPLIT_FLAG_EXEMPT_ZERO_RWT,
};

/// Canonical `.hmc` stream ID (`0x22`) storing the `FiscalCertificate` CBOR-LD manifest
/// (distinct from `0x20` `STREAM_ID_TOKEN_SEMANTICS_Q42` `NQuin` stream).
pub const STREAM_ID_FISCAL_CERT_CBOR_LD: u8 = STREAM_ID_CREST_SPECTRA_EMF;
pub const FISCAL_CERT_CBOR_MAX_BYTES: usize = 1_024;
pub const FISCAL_CERT_KEY_COUNT: usize = 21;
pub const FISCAL_CERT_CONTEXT_IRI: &str = "https://ns.civics.au/qualiadb/tax-prov/v1";
pub const FISCAL_CERT_TYPE_IRI: &str = "qtax:WithholdingCert";
pub const FISCAL_TEN_D_MAX_WGSL_STEPS: u16 = 128;
pub const FISCAL_TEN_D_MAX_LIPSCHITZ_Q8_8: u16 = 256;

/// Exact 21-key RFC 8949 §4.2.1 bytewise-sorted CBOR-LD schema allowlist (`(len, utf8_bytes)`).
pub const FISCAL_CERT_SCHEMA_KEYS: [&str; FISCAL_CERT_KEY_COUNT] = [
    "ep", "st", "dst", "flg", "gst", "net", "rwt", "src", "ancr", "auth", "coop", "core", "plan",
    "ql42", "rail", "type", "endpt", "gstBp", "rwtBp", "author", "@context",
];

/// State machine for `FiscalSeal` cryptographic branch transitions (`q=0 -> q=1` or `q=0 -> q=2`).
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum FiscalSealState { TaxEscrowed = 0, RemittedAndSettled = 1, TreatyOrHumanitarianExempt = 2 }
impl FiscalSealState {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v { 0 => Some(Self::TaxEscrowed), 1 => Some(Self::RemittedAndSettled), 2 => Some(Self::TreatyOrHumanitarianExempt), _ => None }
    }
    #[inline] pub const fn can_transition_to(self, next: Self) -> bool {
        matches!((self, next), (Self::TaxEscrowed, Self::RemittedAndSettled) | (Self::TaxEscrowed, Self::TreatyOrHumanitarianExempt))
    }
}

#[inline]
pub const fn seal_state_from_escrow(state: EscrowState) -> FiscalSealState {
    match state {
        EscrowState::Escrowed | EscrowState::Adjusted => FiscalSealState::TaxEscrowed,
        EscrowState::Remitted => FiscalSealState::RemittedAndSettled,
        EscrowState::Exempt => FiscalSealState::TreatyOrHumanitarianExempt,
    }
}

/// Decoded 21-field `PROV-O` Withholding & Apportionment Certificate.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FiscalCertificate {
    pub epoch: u64, pub state: FiscalSealState, pub source_iso3166: u16, pub destination_iso3166: u16,
    pub flags: u8, pub rail_mode: SettlementRailMode, pub applied_withholding_bps: u16, pub applied_indirect_tax_bps: u16,
    pub plan_digest: [u8; 32], pub ql42_anchor_digest: [u8; 32], pub endpoint: RemittanceEndpoint,
    pub escrowed_rwt_units: LeU128, pub escrowed_gst_units: LeU128, pub net_distributable_units: LeU128,
    pub split: SettlementOutputSplit, pub anchor: Anchor128,
}

#[derive(Copy, Clone, Debug)]
pub struct FiscalSealMintInput<'a> {
    pub instruction: &'a TaxEscrowInstruction, pub split: &'a SettlementOutputSplit,
    pub ql42_anchor_digest: [u8; 32], pub source_iso3166: u16, pub destination_iso3166: u16,
    pub applied_withholding_bps: u16, pub applied_indirect_tax_bps: u16,
    pub state: FiscalSealState, pub optional_ten_d: Option<&'a [u8]>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct VerifiedFiscalSeal {
    pub cert: FiscalCertificate, pub has_ten_d: bool, pub issuer_pk_digest: [u8; 32],
    pub container_blake3: [u8; 32], pub container_len: usize,
}

fn validate_cert_invariants(cert: &FiscalCertificate) -> Result<(), TaxVaultError> {
    if (cert.flags & !ESCROW_KNOWN_FLAGS_MASK) != 0 { return Err(TaxVaultError::InvalidFlags); }
    if !cert.endpoint.is_valid() { return Err(TaxVaultError::InvalidEndpoint); }
    if cert.ql42_anchor_digest == [0u8; 32] { return Err(TaxVaultError::InvalidCertValue); }
    if u32::from(cert.applied_withholding_bps) > BASIS_POINTS_ONE_HUNDRED_PCT
        || u32::from(cert.applied_indirect_tax_bps) > BASIS_POINTS_ONE_HUNDRED_PCT
    { return Err(TaxVaultError::InvalidCertValue); }
    let exempt_flag = (cert.flags & ESCROW_FLAG_PLAN_EXEMPT) != 0;
    if exempt_flag != (cert.state == FiscalSealState::TreatyOrHumanitarianExempt) {
        return Err(TaxVaultError::InvalidCertValue);
    }
    if cert.state == FiscalSealState::TreatyOrHumanitarianExempt
        && (cert.escrowed_rwt_units != LeU128::ZERO || cert.escrowed_gst_units != LeU128::ZERO)
    { return Err(TaxVaultError::InvalidCertValue); }
    if !cert.split.verify_conservation(cert.net_distributable_units) { return Err(TaxVaultError::ConservationMismatch); }
    verify_anchor128(&cert.anchor, AnchorDomain::FiscalSeal)?;
    let expected = derive_anchor128(AnchorDomain::FiscalSeal, &cert.plan_digest, CrestPreset::FiscalEscrowSeal.ontology_qhash(), cert.state.as_u8());
    if cert.anchor.to_bytes() != expected.to_bytes() { return Err(TaxVaultError::Anchor(AnchorError::ParityCheckFailed)); }
    Ok(())
}

fn validate_ten_d_bounds(ten_d: &[u8], expected_qhash: u64) -> Result<(), TaxVaultError> {
    if ten_d.len() > TIER_A_10D_MAX_BYTES { return Err(TaxVaultError::SealSizeLimitExceeded); }
    let hdr = verify_tier_a_10d(ten_d)?;
    if hdr.ontology_qhash != expected_qhash { return Err(TaxVaultError::OntologyQhashMismatch); }
    if hdr.max_wgsl_steps > FISCAL_TEN_D_MAX_WGSL_STEPS || hdr.lipschitz_q8_8 > FISCAL_TEN_D_MAX_LIPSCHITZ_Q8_8 {
        return Err(TaxVaultError::Hmc(HmcError::WgslBoundsExceeded));
    }
    Ok(())
}

/// Encodes `cert` as deterministic RFC 8949 §4.2 CBOR-LD into a fixed stack buffer (zero heap).
pub fn encode_fiscal_cert_cbor(cert: &FiscalCertificate, out: &mut [u8; FISCAL_CERT_CBOR_MAX_BYTES]) -> Result<usize, TaxVaultError> {
    validate_cert_invariants(cert)?;
    let mut w = CanonicalCborWriter::new(out.as_mut_slice());
    w.write_cbor_ld_tag()?;
    w.write_map_len(FISCAL_CERT_KEY_COUNT)?;
    let mut prev = None;
    w.write_sorted_tstr_key(&mut prev, "ep")?; w.write_uint(cert.epoch)?;
    w.write_sorted_tstr_key(&mut prev, "st")?; w.write_uint(cert.state.as_u8() as u64)?;
    w.write_sorted_tstr_key(&mut prev, "dst")?; w.write_uint(cert.destination_iso3166 as u64)?;
    w.write_sorted_tstr_key(&mut prev, "flg")?; w.write_uint(cert.flags as u64)?;
    w.write_sorted_tstr_key(&mut prev, "gst")?; w.write_bstr(&cert.escrowed_gst_units.0)?;
    w.write_sorted_tstr_key(&mut prev, "net")?; w.write_bstr(&cert.net_distributable_units.0)?;
    w.write_sorted_tstr_key(&mut prev, "rwt")?; w.write_bstr(&cert.escrowed_rwt_units.0)?;
    w.write_sorted_tstr_key(&mut prev, "src")?; w.write_uint(cert.source_iso3166 as u64)?;
    w.write_sorted_tstr_key(&mut prev, "ancr")?; w.write_bstr(&cert.anchor.to_bytes())?;
    w.write_sorted_tstr_key(&mut prev, "auth")?; w.write_bstr(&cert.endpoint.authority_jurisdiction_code)?;
    w.write_sorted_tstr_key(&mut prev, "coop")?; w.write_bstr(&cert.split.coop_reserve_units.0)?;
    w.write_sorted_tstr_key(&mut prev, "core")?; w.write_bstr(&cert.split.core_q42_units.0)?;
    w.write_sorted_tstr_key(&mut prev, "plan")?; w.write_bstr(&cert.plan_digest)?;
    w.write_sorted_tstr_key(&mut prev, "ql42")?; w.write_bstr(&cert.ql42_anchor_digest)?;
    w.write_sorted_tstr_key(&mut prev, "rail")?; w.write_uint(cert.rail_mode.as_u8() as u64)?;
    w.write_sorted_tstr_key(&mut prev, "type")?; w.write_tstr(FISCAL_CERT_TYPE_IRI)?;
    w.write_sorted_tstr_key(&mut prev, "endpt")?; w.write_bstr(&cert.endpoint.endpoint_commitment)?;
    w.write_sorted_tstr_key(&mut prev, "gstBp")?; w.write_uint(cert.applied_indirect_tax_bps as u64)?;
    w.write_sorted_tstr_key(&mut prev, "rwtBp")?; w.write_uint(cert.applied_withholding_bps as u64)?;
    w.write_sorted_tstr_key(&mut prev, "author")?; w.write_bstr(&cert.split.author_units.0)?;
    w.write_sorted_tstr_key(&mut prev, "@context")?; w.write_tstr(FISCAL_CERT_CONTEXT_IRI)?;
    Ok(w.try_finish()?.len())
}

fn read_bstr_n<const N: usize>(r: &mut CanonicalCborReader<'_>) -> Result<[u8; N], TaxVaultError> {
    <[u8; N]>::try_from(r.read_bstr()?).map_err(|_| TaxVaultError::InvalidCertValue)
}
fn read_u16_cbor(r: &mut CanonicalCborReader<'_>) -> Result<u16, TaxVaultError> {
    u16::try_from(r.read_uint()?).map_err(|_| TaxVaultError::InvalidCertValue)
}

/// Strictly decodes and validates a 21-key canonical CBOR-LD `PROV-O` certificate.
pub fn decode_and_verify_fiscal_cert_cbor(bytes: &[u8]) -> Result<FiscalCertificate, TaxVaultError> {
    let mut r = CanonicalCborReader::new(bytes);
    r.expect_cbor_ld_tag()?;
    if r.read_map_len()? != FISCAL_CERT_KEY_COUNT { return Err(TaxVaultError::InvalidCertSchemaKey); }
    let mut prev = None;
    let (mut epoch, mut state, mut dst, mut flags, mut src) = (0u64, FiscalSealState::TaxEscrowed, 0u16, 0u8, 0u16);
    let (mut gst, mut net, mut rwt) = (LeU128::ZERO, LeU128::ZERO, LeU128::ZERO);
    let (mut anchor, mut auth, mut coop, mut core_q42) = ([0u8; 16], [0u8; 8], LeU128::ZERO, LeU128::ZERO);
    let (mut plan, mut ql42, mut rail, mut endpt) = ([0u8; 32], [0u8; 32], SettlementRailMode::NativeCovenantEscrow, [0u8; 32]);
    let (mut gst_bp, mut rwt_bp, mut author) = (0u16, 0u16, LeU128::ZERO);
    for &expected in &FISCAL_CERT_SCHEMA_KEYS {
        let key = r.read_sorted_tstr_key(&mut prev)?;
        if key != expected { return Err(TaxVaultError::InvalidCertSchemaKey); }
        match key {
            "ep" => epoch = r.read_uint()?,
            "st" => state = FiscalSealState::from_u8(u8::try_from(r.read_uint()?).map_err(|_| TaxVaultError::InvalidCertValue)?).ok_or(TaxVaultError::InvalidCertValue)?,
            "dst" => dst = read_u16_cbor(&mut r)?,
            "flg" => flags = u8::try_from(r.read_uint()?).map_err(|_| TaxVaultError::InvalidCertValue)?,
            "gst" => gst = LeU128(read_bstr_n::<16>(&mut r)?),
            "net" => net = LeU128(read_bstr_n::<16>(&mut r)?),
            "rwt" => rwt = LeU128(read_bstr_n::<16>(&mut r)?),
            "src" => src = read_u16_cbor(&mut r)?,
            "ancr" => anchor = read_bstr_n::<16>(&mut r)?,
            "auth" => auth = read_bstr_n::<8>(&mut r)?,
            "coop" => coop = LeU128(read_bstr_n::<16>(&mut r)?),
            "core" => core_q42 = LeU128(read_bstr_n::<16>(&mut r)?),
            "plan" => plan = read_bstr_n::<32>(&mut r)?,
            "ql42" => ql42 = read_bstr_n::<32>(&mut r)?,
            "rail" => rail = SettlementRailMode::from_u8(u8::try_from(r.read_uint()?).map_err(|_| TaxVaultError::InvalidCertValue)?).ok_or(TaxVaultError::InvalidRailMode)?,
            "type" => if r.read_tstr()? != FISCAL_CERT_TYPE_IRI { return Err(TaxVaultError::InvalidCertValue); },
            "endpt" => endpt = read_bstr_n::<32>(&mut r)?,
            "gstBp" => gst_bp = read_u16_cbor(&mut r)?,
            "rwtBp" => rwt_bp = read_u16_cbor(&mut r)?,
            "author" => author = LeU128(read_bstr_n::<16>(&mut r)?),
            "@context" => if r.read_tstr()? != FISCAL_CERT_CONTEXT_IRI { return Err(TaxVaultError::InvalidCertValue); },
            _ => return Err(TaxVaultError::InvalidCertSchemaKey),
        }
    }
    r.finish()?;
    let split_flags = SPLIT_FLAG_CONSERVED_70_20_10
        | if state == FiscalSealState::TreatyOrHumanitarianExempt { SPLIT_FLAG_EXEMPT_ZERO_RWT } else { 0 }
        | if (flags & ESCROW_FLAG_DUAL_LEG_BROKERED) != 0 { SPLIT_FLAG_DUAL_LEG_BROKERED } else { 0 };
    let cert = FiscalCertificate {
        epoch, state, source_iso3166: src, destination_iso3166: dst, flags, rail_mode: rail,
        applied_withholding_bps: rwt_bp, applied_indirect_tax_bps: gst_bp,
        plan_digest: plan, ql42_anchor_digest: ql42,
        endpoint: RemittanceEndpoint { authority_jurisdiction_code: auth, endpoint_commitment: endpt },
        escrowed_rwt_units: rwt, escrowed_gst_units: gst, net_distributable_units: net,
        split: SettlementOutputSplit { author_units: author, core_q42_units: core_q42, coop_reserve_units: coop, split_flags, reserved_pad: [0u8; 4] },
        anchor: Anchor128::from_bytes(&anchor),
    };
    validate_cert_invariants(&cert)?;
    Ok(cert)
}

/// Builds an optional Tier-A `.10d` v2 manifold payload bound to `CrestPreset::FiscalEscrowSeal`.
pub fn build_fiscal_seal_tier_a_10d(payload: &[u8], out: &mut [u8]) -> Result<usize, TaxVaultError> {
    let hdr = TenDV2Header {
        magic: MAGIC_10D_V2, version: 2, flags: TEN_D_FLAG_CALM_REDUCED_MOTION, section_tag: SEC_HOLO,
        max_wgsl_steps: 64, lipschitz_q8_8: 256, attractor_count: 3, branch_count: 3,
        payload_len: 0, reserved_pad: 0, ontology_qhash: CrestPreset::FiscalEscrowSeal.ontology_qhash(),
        payload_blake3: [0u8; 32],
    };
    Ok(write_tier_a_10d(hdr, payload, out)?)
}

/// Mints a Tier-B `.hmc` v1.1 `FiscalSeal` (`<= 65_536 B`) storing CBOR-LD in stream `0x22` + optional `.10d`.
/// Enforces `seal_state_from_escrow(input.instruction.escrow_state) == input.state`.
pub fn mint_fiscal_seal_hmc(
    input: &FiscalSealMintInput<'_>, issuer_sk: &ExpandedSigningKey<MlDsa65>,
    issuer_vk: &MlDsaVerifyingKey<MlDsa65>, out: &mut [u8],
) -> Result<(usize, FiscalCertificate), TaxVaultError> {
    let instr = input.instruction;
    if instr.reserved_pad != [0u8; 12] { return Err(TaxVaultError::NonZeroPadding); }
    if usize::from(instr.ql42_op_return_len) != QL42_OP_RETURN_LEN { return Err(TaxVaultError::InvalidCertValue); }
    let esc_state = EscrowState::from_u8(instr.escrow_state).ok_or(TaxVaultError::InvalidEscrowState)?;
    if seal_state_from_escrow(esc_state) != input.state { return Err(TaxVaultError::SealStateMismatch); }
    let rail_mode = SettlementRailMode::from_u8(instr.rail_mode).ok_or(TaxVaultError::InvalidRailMode)?;
    let qhash = CrestPreset::FiscalEscrowSeal.ontology_qhash();
    let cert = FiscalCertificate {
        epoch: instr.epoch, state: input.state,
        source_iso3166: input.source_iso3166, destination_iso3166: input.destination_iso3166,
        flags: instr.flags, rail_mode, applied_withholding_bps: input.applied_withholding_bps,
        applied_indirect_tax_bps: input.applied_indirect_tax_bps, plan_digest: instr.plan_digest,
        ql42_anchor_digest: input.ql42_anchor_digest, endpoint: instr.endpoint,
        escrowed_rwt_units: instr.escrowed_rwt_units, escrowed_gst_units: instr.escrowed_gst_units,
        net_distributable_units: instr.net_distributable_units, split: *input.split,
        anchor: derive_anchor128(AnchorDomain::FiscalSeal, &instr.plan_digest, qhash, input.state.as_u8()),
    };
    let mut cbor_buf = [0u8; FISCAL_CERT_CBOR_MAX_BYTES];
    let cbor_len = encode_fiscal_cert_cbor(&cert, &mut cbor_buf)?;
    let mut streams = [
        HmcStreamInput { stream_id: STREAM_ID_FISCAL_CERT_CBOR_LD, codec: 0, flags: 0, stride_bytes: 0, payload: &cbor_buf[..cbor_len] },
        HmcStreamInput { stream_id: STREAM_ID_CREST_MANIFOLD_10D, codec: 0, flags: 0, stride_bytes: 0, payload: &[] },
    ];
    let count = if let Some(ten_d) = input.optional_ten_d {
        validate_ten_d_bounds(ten_d, qhash)?;
        streams[1].payload = ten_d; 2
    } else { 1 };
    let written = write_tier_b_hmc(&streams[..count], qhash, 0, issuer_sk, issuer_vk, out)?;
    if written > TIER_B_HMC_CREST_MAX_BYTES { return Err(TaxVaultError::SealSizeLimitExceeded); }
    Ok((written, cert))
}

/// Verifies a Tier-B `.hmc` v1.1 `FiscalSeal` against a pinned `ML-DSA-65` issuer key digest,
/// reading CBOR-LD strictly from stream `0x22` and validating `.10d` `max_wgsl_steps <= 128 && lipschitz_q8_8 <= 256`.
pub fn verify_fiscal_seal_hmc(
    bytes: &[u8], issuer_vk: &MlDsaVerifyingKey<MlDsa65>, trusted_issuer_pk_digests: &[[u8; 32]],
) -> Result<VerifiedFiscalSeal, TaxVaultError> {
    if bytes.len() > TIER_B_HMC_CREST_MAX_BYTES { return Err(TaxVaultError::SealSizeLimitExceeded); }
    let vk_digest = *blake3::hash(&encode_mldsa65_vk(issuer_vk)).as_bytes();
    let mut pinned = false;
    for t in trusted_issuer_pk_digests { pinned |= ct_eq_32(&vk_digest, t); }
    if !pinned { return Err(TaxVaultError::UntrustedSealIssuer); }
    let verified = verify_tier_b_hmc(bytes, issuer_vk)?;
    if verified.has_bio_brick { return Err(TaxVaultError::UnexpectedBioBrick); }
    let qhash = CrestPreset::FiscalEscrowSeal.ontology_qhash();
    if verified.header.ontology_qhash != qhash { return Err(TaxVaultError::OntologyQhashMismatch); }
    let cbor = verified.chunk_payload(bytes, STREAM_ID_FISCAL_CERT_CBOR_LD).ok_or(TaxVaultError::InvalidCertSchemaKey)?;
    let cert = decode_and_verify_fiscal_cert_cbor(cbor)?;
    let has_ten_d = match verified.chunk_payload(bytes, STREAM_ID_CREST_MANIFOLD_10D) {
        Some(ten_d) => { validate_ten_d_bounds(ten_d, qhash)?; true }
        None => false,
    };
    Ok(VerifiedFiscalSeal { cert, has_ten_d, issuer_pk_digest: vk_digest, container_blake3: *blake3::hash(bytes).as_bytes(), container_len: bytes.len() })
}

/// Verifies a `FiscalSeal` transition (`q=0 -> q=1` or `q=0 -> q=2`) across two `.hmc` seals,
/// checking `flags`, `applied_withholding_bps`, `applied_indirect_tax_bps`, and refreshed `ql42_anchor_digest`.
pub fn verify_fiscal_seal_transition(
    prev_hmc: &[u8], next_hmc: &[u8], issuer_vk: &MlDsaVerifyingKey<MlDsa65>, trusted_issuer_pk_digests: &[[u8; 32]],
) -> Result<(VerifiedFiscalSeal, VerifiedFiscalSeal), TaxVaultError> {
    let prev = verify_fiscal_seal_hmc(prev_hmc, issuer_vk, trusted_issuer_pk_digests)?;
    let next = verify_fiscal_seal_hmc(next_hmc, issuer_vk, trusted_issuer_pk_digests)?;
    if !prev.cert.state.can_transition_to(next.cert.state) { return Err(TaxVaultError::InvalidSealTransition); }
    if next.cert.epoch < prev.cert.epoch { return Err(TaxVaultError::InvalidEpoch); }
    if ct_eq_32(&prev.cert.ql42_anchor_digest, &next.cert.ql42_anchor_digest) {
        return Err(TaxVaultError::SealPlanMismatch);
    }
    let same = ct_eq_32(&prev.cert.plan_digest, &next.cert.plan_digest)
        && prev.cert.endpoint.matches(&next.cert.endpoint)
        && prev.cert.source_iso3166 == next.cert.source_iso3166
        && prev.cert.destination_iso3166 == next.cert.destination_iso3166
        && prev.cert.rail_mode == next.cert.rail_mode
        && prev.cert.net_distributable_units == next.cert.net_distributable_units
        && prev.cert.split.author_units == next.cert.split.author_units
        && prev.cert.split.core_q42_units == next.cert.split.core_q42_units
        && prev.cert.split.coop_reserve_units == next.cert.split.coop_reserve_units;
    if !same { return Err(TaxVaultError::SealPlanMismatch); }
    match next.cert.state {
        FiscalSealState::RemittedAndSettled => {
            if prev.cert.flags != next.cert.flags
                || prev.cert.applied_withholding_bps != next.cert.applied_withholding_bps
                || prev.cert.applied_indirect_tax_bps != next.cert.applied_indirect_tax_bps
                || prev.cert.escrowed_rwt_units != next.cert.escrowed_rwt_units
                || prev.cert.escrowed_gst_units != next.cert.escrowed_gst_units
            {
                return Err(TaxVaultError::SealPlanMismatch);
            }
        }
        FiscalSealState::TreatyOrHumanitarianExempt => {
            if (prev.cert.flags & !ESCROW_FLAG_PLAN_EXEMPT) != (next.cert.flags & !ESCROW_FLAG_PLAN_EXEMPT)
                || next.cert.applied_withholding_bps != 0
                || next.cert.applied_indirect_tax_bps != 0
            {
                return Err(TaxVaultError::SealPlanMismatch);
            }
        }
        FiscalSealState::TaxEscrowed => return Err(TaxVaultError::InvalidSealTransition),
    }
    Ok((prev, next))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{build_ql42_op_return, ql42_anchor_digest, settlement_plan_from_dual_leg, Branch4FiscalEscrowVault, RemittanceReceiptProof, CTX_BRANCH4_REMITTANCE};
    use qualia_tax::evaluate_dual_leg_brokered_settlement;
    use qualia_vault::{VaultBranch, VaultMasterSeed, ML_DSA_65_SIG_LEN};

    fn mint_pair() -> (ExpandedSigningKey<MlDsa65>, MlDsaVerifyingKey<MlDsa65>, [u8; 32]) {
        let (sk, vk) = VaultMasterSeed::from_bytes([0x66u8; 32]).derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 5, b"seal-issuer");
        let pin = *blake3::hash(&encode_mldsa65_vk(&vk)).as_bytes();
        (sk, vk, pin)
    }

    #[test]
    fn seal_enforces_state_match_stream_0x22_ten_d_bounds_and_transition_continuity() {
        let (sk, vk, pin) = mint_pair();
        let (r_sk, r_vk) = VaultMasterSeed::from_bytes([0x77u8; 32]).derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 9, b"remit");
        let r_pk = encode_mldsa65_vk(&r_vk);
        let r_pin = *blake3::hash(&r_pk).as_bytes();
        let res = evaluate_dual_leg_brokered_settlement(LeU128::from_u64(3_586_965), 150, 4_000, 1_000, 1_000, false).unwrap();
        let bd = settlement_plan_from_dual_leg(&res, [0x88; 32], 36, 840, 1_000, 1_000, 500).unwrap();
        let mut vault = Branch4FiscalEscrowVault::<4, 4>::new();
        let ep = RemittanceEndpoint { authority_jurisdiction_code: *b"AU-ATO\0\0", endpoint_commitment: [0xA7; 32] };
        vault.pin_endpoint(ep).unwrap(); vault.pin_remittance_signer(r_pin).unwrap();
        let rec0 = *vault.escrow_settlement_plan(&bd.plan, ep, SettlementRailMode::NativeCovenantEscrow).unwrap();
        let mut h0 = [0u8; 32_768];
        // Mismatched escrow state rejected
        assert_eq!(mint_fiscal_seal_hmc(&FiscalSealMintInput {
            instruction: &rec0.instruction, split: &rec0.split, ql42_anchor_digest: rec0.ql42_anchor_digest,
            source_iso3166: 36, destination_iso3166: 840, applied_withholding_bps: 1_000,
            applied_indirect_tax_bps: 1_000, state: FiscalSealState::RemittedAndSettled, optional_ten_d: None,
        }, &sk, &vk, &mut h0).unwrap_err(), TaxVaultError::SealStateMismatch);
        let mut ten_d = [0u8; 512];
        let td_len = build_fiscal_seal_tier_a_10d(&[0x3E; 96], &mut ten_d).unwrap();
        let (l0, _) = mint_fiscal_seal_hmc(&FiscalSealMintInput {
            instruction: &rec0.instruction, split: &rec0.split, ql42_anchor_digest: rec0.ql42_anchor_digest,
            source_iso3166: 36, destination_iso3166: 840, applied_withholding_bps: 1_000,
            applied_indirect_tax_bps: 1_000, state: FiscalSealState::TaxEscrowed, optional_ten_d: Some(&ten_d[..td_len]),
        }, &sk, &vk, &mut h0).unwrap();
        let verified_hmc = verify_tier_b_hmc(&h0[..l0], &vk).unwrap();
        assert!(verified_hmc.chunk_payload(&h0[..l0], STREAM_ID_FISCAL_CERT_CBOR_LD).is_some());
        assert!(verified_hmc.chunk_payload(&h0[..l0], hmc_kit::STREAM_ID_TOKEN_SEMANTICS_Q42).is_none());

        let rdig = crate::remittance_receipt_digest(&rec0.instruction.plan_digest, &ep, rec0.instruction.escrowed_rwt_units, rec0.instruction.escrowed_gst_units, 600, &[0xB1; 32]);
        let rsig = r_sk.sign_deterministic(&rdig, CTX_BRANCH4_REMITTANCE).unwrap();
        let mut rs = [0u8; ML_DSA_65_SIG_LEN]; rs.copy_from_slice(rsig.encode().as_slice());
        let proof = RemittanceReceiptProof { bank_receipt_ref: [0xB1; 32], attestation: crate::ItcOffsetCosign { signer_pk_digest: r_pin, signer_pk: r_pk, signature: rs } };
        let rec1 = *vault.remit_to_endpoint(&rec0.instruction.plan_digest, &ep, 600, &proof).unwrap();
        let mut h1 = [0u8; 32_768];
        let (l1, _) = mint_fiscal_seal_hmc(&FiscalSealMintInput {
            instruction: &rec1.instruction, split: &rec1.split, ql42_anchor_digest: rec1.ql42_anchor_digest,
            source_iso3166: 36, destination_iso3166: 840, applied_withholding_bps: 1_000,
            applied_indirect_tax_bps: 1_000, state: seal_state_from_escrow(EscrowState::Remitted), optional_ten_d: None,
        }, &sk, &vk, &mut h1).unwrap();
        assert!(verify_fiscal_seal_transition(&h0[..l0], &h1[..l1], &vk, &[pin]).is_ok());

        // Stale ql42 anchor digest or tampered bps rejected
        let mut h_bad = [0u8; 32_768];
        let (l_bad, _) = mint_fiscal_seal_hmc(&FiscalSealMintInput {
            instruction: &rec1.instruction, split: &rec1.split, ql42_anchor_digest: rec0.ql42_anchor_digest,
            source_iso3166: 36, destination_iso3166: 840, applied_withholding_bps: 1_000,
            applied_indirect_tax_bps: 1_000, state: FiscalSealState::RemittedAndSettled, optional_ten_d: None,
        }, &sk, &vk, &mut h_bad).unwrap();
        assert_eq!(verify_fiscal_seal_transition(&h0[..l0], &h_bad[..l_bad], &vk, &[pin]), Err(TaxVaultError::SealPlanMismatch));
        let (l_bps, _) = mint_fiscal_seal_hmc(&FiscalSealMintInput {
            instruction: &rec1.instruction, split: &rec1.split, ql42_anchor_digest: rec1.ql42_anchor_digest,
            source_iso3166: 36, destination_iso3166: 840, applied_withholding_bps: 500,
            applied_indirect_tax_bps: 1_000, state: FiscalSealState::RemittedAndSettled, optional_ten_d: None,
        }, &sk, &vk, &mut h_bad).unwrap();
        assert_eq!(verify_fiscal_seal_transition(&h0[..l0], &h_bad[..l_bps], &vk, &[pin]), Err(TaxVaultError::SealPlanMismatch));

        // Exempt transition
        let mut ex = rec0.instruction;
        ex.escrowed_rwt_units = LeU128::ZERO; ex.escrowed_gst_units = LeU128::ZERO;
        ex.escrow_state = EscrowState::Exempt.as_u8(); ex.flags |= ESCROW_FLAG_PLAN_EXEMPT; ex.epoch = 650;
        let ex_ql42 = ql42_anchor_digest(&build_ql42_op_return(&ex, &rec0.split));
        let mut h2 = [0u8; 32_768];
        let (l2, _) = mint_fiscal_seal_hmc(&FiscalSealMintInput {
            instruction: &ex, split: &rec0.split, ql42_anchor_digest: ex_ql42,
            source_iso3166: 36, destination_iso3166: 840, applied_withholding_bps: 0,
            applied_indirect_tax_bps: 0, state: FiscalSealState::TreatyOrHumanitarianExempt, optional_ten_d: None,
        }, &sk, &vk, &mut h2).unwrap();
        assert!(verify_fiscal_seal_transition(&h0[..l0], &h2[..l2], &vk, &[pin]).is_ok());

        // Invalid .10d WGSL bounds rejected by verify_fiscal_seal_hmc
        let bad_hdr = TenDV2Header {
            magic: MAGIC_10D_V2, version: 2, flags: TEN_D_FLAG_CALM_REDUCED_MOTION, section_tag: SEC_HOLO,
            max_wgsl_steps: 129, lipschitz_q8_8: 256, attractor_count: 1, branch_count: 1,
            payload_len: 64, reserved_pad: 0, ontology_qhash: CrestPreset::FiscalEscrowSeal.ontology_qhash(),
            payload_blake3: *blake3::hash(&[]).as_bytes(),
        };
        let bad_10d = bad_hdr.to_le_bytes();
        let mut cbor = [0u8; FISCAL_CERT_CBOR_MAX_BYTES];
        let (_, cert0) = mint_fiscal_seal_hmc(&FiscalSealMintInput {
            instruction: &rec0.instruction, split: &rec0.split, ql42_anchor_digest: rec0.ql42_anchor_digest,
            source_iso3166: 36, destination_iso3166: 840, applied_withholding_bps: 1_000,
            applied_indirect_tax_bps: 1_000, state: FiscalSealState::TaxEscrowed, optional_ten_d: None,
        }, &sk, &vk, &mut h_bad).unwrap();
        let clen = encode_fiscal_cert_cbor(&cert0, &mut cbor).unwrap();
        let bad_streams = [
            HmcStreamInput { stream_id: STREAM_ID_FISCAL_CERT_CBOR_LD, codec: 0, flags: 0, stride_bytes: 0, payload: &cbor[..clen] },
            HmcStreamInput { stream_id: STREAM_ID_CREST_MANIFOLD_10D, codec: 0, flags: 0, stride_bytes: 0, payload: &bad_10d },
        ];
        let blen = write_tier_b_hmc(&bad_streams, CrestPreset::FiscalEscrowSeal.ontology_qhash(), 0, &sk, &vk, &mut h_bad).unwrap();
        assert_eq!(verify_fiscal_seal_hmc(&h_bad[..blen], &vk, &[pin]), Err(TaxVaultError::Hmc(HmcError::WgslBoundsExceeded)));
    }

    #[test]
    fn treaty_rwt_refund_conserves_ex_gst_and_replay_evicts_finalized() {
        use crate::{adjustment_signing_digest, itc_offset_signing_digest, ItcOffsetCosign, TaxEscrowAdjustment, CTX_BRANCH4_ADJUSTMENT, CTX_BRANCH4_ITC_OFFSET};
        use qualia_tax::{evaluate_tr_2026_2_settlement, DoubleTaxAgreementRate};
        let cs = |seed: u8, ctx: &[u8], d: &[u8; 32]| {
            let (sk, vk) = VaultMasterSeed::from_bytes([seed; 32]).derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 1, b"r5");
            let pk = encode_mldsa65_vk(&vk); let pin = *blake3::hash(&pk).as_bytes();
            let mut signature = [0u8; ML_DSA_65_SIG_LEN]; signature.copy_from_slice(sk.sign_deterministic(d, ctx).unwrap().encode().as_slice());
            (ItcOffsetCosign { signer_pk_digest: pin, signer_pk: pk, signature }, pin)
        };
        let dta = DoubleTaxAgreementRate { source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1_000, non_royalty_rwt_bps: 0, indirect_tax_b2c_bps: 1_000, has_treaty: true };
        let (p1, p2) = (evaluate_tr_2026_2_settlement(LeU128::from_u64(100), LeU128::ZERO, &dta, false, [0x42; 32], 10).unwrap(), evaluate_tr_2026_2_settlement(LeU128::from_u64(100), LeU128::ZERO, &dta, false, [0x43; 32], 10).unwrap());
        let mut v = Branch4FiscalEscrowVault::<4, 1>::new(); let ep = RemittanceEndpoint { authority_jurisdiction_code: *b"AU-ATO\0\0", endpoint_commitment: [0xA7; 32] };
        v.pin_endpoint(ep).unwrap();
        let pd = v.escrow_settlement_plan(&p1, ep, SettlementRailMode::CooperativeFiatReserve).unwrap().instruction.plan_digest;
        let pd2 = v.escrow_settlement_plan(&p2, ep, SettlementRailMode::CooperativeFiatReserve).unwrap().instruction.plan_digest;
        let adj = TaxEscrowAdjustment { adjustment_id: [1; 32], plan_digest: pd, credit_note_digest: [2; 32], refund_rwt_units: LeU128::from_u64(10), refund_gst_units: LeU128::ZERO, adjustment_epoch: 11, reason_code: 1, reserved_pad: [0; 7] };
        let ad = adjustment_signing_digest(&adj, 1); let ((fa, pa), (fb, pb)) = (cs(1, CTX_BRANCH4_ADJUSTMENT, &ad), cs(2, CTX_BRANCH4_ADJUSTMENT, &ad));
        v.pin_adjustment_signer(pa).unwrap(); v.pin_adjustment_signer(pb).unwrap();
        let r = v.apply_adjustment(&adj, 1, &fa, &fb).unwrap();
        assert_eq!((r.instruction.net_distributable_units, r.instruction.escrowed_rwt_units, r.instruction.escrowed_gst_units), (LeU128::from_u64(100), LeU128::ZERO, LeU128::from_u64(10)));
        assert_eq!((r.split.author_units, r.split.core_q42_units, r.split.coop_reserve_units), (LeU128::from_u64(70), LeU128::from_u64(20), LeU128::from_u64(10)));
        let d1 = itc_offset_signing_digest(&pd, LeU128::ZERO, LeU128::from_u64(10), 11, &[3; 32]); let ((sa1, ipa), (sb1, ipb)) = (cs(3, CTX_BRANCH4_ITC_OFFSET, &d1), cs(4, CTX_BRANCH4_ITC_OFFSET, &d1));
        v.pin_itc_signer(ipa).unwrap(); v.pin_itc_signer(ipb).unwrap();
        assert_eq!(v.settle_itc_offset(&pd, LeU128::ZERO, LeU128::from_u64(10), [3; 32], 11, &sa1, &sb1).unwrap().instruction.escrow_state, EscrowState::Remitted.as_u8());
        let d2s = itc_offset_signing_digest(&pd2, LeU128::ZERO, LeU128::from_u64(5), 11, &[4; 32]); let ((sa2, _), (sb2, _)) = (cs(3, CTX_BRANCH4_ITC_OFFSET, &d2s), cs(4, CTX_BRANCH4_ITC_OFFSET, &d2s));
        assert_eq!(v.settle_itc_offset(&pd2, LeU128::ZERO, LeU128::from_u64(5), [4; 32], 11, &sa2, &sb2), Err(TaxVaultError::ReplayRingFull));
        let d2n = itc_offset_signing_digest(&pd2, LeU128::ZERO, LeU128::from_u64(5), 12, &[4; 32]); let ((sa3, _), (sb3, _)) = (cs(3, CTX_BRANCH4_ITC_OFFSET, &d2n), cs(4, CTX_BRANCH4_ITC_OFFSET, &d2n));
        assert!(v.settle_itc_offset(&pd2, LeU128::ZERO, LeU128::from_u64(5), [4; 32], 12, &sa3, &sb3).is_ok());
    }
}
