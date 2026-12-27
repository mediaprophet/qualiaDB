// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! WP-18 local fiscal assistant (`Branch 4` BAS/GST, `TR 2026/2` FTC, split `CARF`/`DCRR` switchover)
//! and WP-21 offline wearable sanctuary (`HDCW`) signed binary-record cartridge validator.

use std::collections::BTreeSet;
use std::fmt;
use ml_dsa::{EncodedSignature, EncodedVerifyingKey, ExpandedSigningKey, MlDsa65, Signature, VerifyingKey};
use serde::{Deserialize, Serialize};

pub const TAI64_UNIX_EPOCH_OFFSET: u64 = 4_611_686_018_427_387_914;
pub const FY2025_26_START_UNIX: u64 = 1_751_328_000;
pub const FY2025_26_END_UNIX: u64 = 1_782_863_999;
pub const FY2026_27_START_UNIX: u64 = 1_782_864_000;
pub const FY2026_27_END_UNIX: u64 = 1_814_399_999;
/// OECD `CARF` information-collection start epoch (`2027-01-01T00:00:00Z`).
pub const CARF_COLLECTION_START_UNIX: u64 = 1_798_761_600;
/// Australian `DCRR` commencement epoch (`2027-07-01T00:00:00Z`).
pub const DCRR_EFFECTIVE_UNIX: u64 = 1_814_400_000;
pub const BASIS_POINTS_100_PCT: u32 = 10_000;

#[inline] pub const fn fy2025_26_bounds() -> (u64, u64) { (FY2025_26_START_UNIX, FY2025_26_END_UNIX) }
#[inline] pub const fn fy2026_27_bounds() -> (u64, u64) { (FY2026_27_START_UNIX, FY2026_27_END_UNIX) }

pub const HDC_CARTRIDGE_MAGIC: [u8; 4] = *b"HDCW";
pub const HDC_CARTRIDGE_VERSION: u16 = 1;
pub const HDC_CARTRIDGE_MAX_BYTES: usize = 1_048_576;
pub const HDC_HEADER_LEN: usize = 16;
pub const HDC_OUTBOUND_PHI_FLAG_OFFSET: usize = 8;
pub const HDC_RECORD_LEN: usize = 16;
pub const HDC_MLDSA65_PK_LEN: usize = 1_952;
pub const HDC_MLDSA65_SIG_LEN: usize = 3_309;
pub const HDC_FOOTER_LEN: usize = 32 + HDC_MLDSA65_PK_LEN + HDC_MLDSA65_SIG_LEN;
pub const CTX_HDC_WEARABLE: &[u8] = b"wellfair:hdcw:v1";

const HDC_FOOTER_DOMAIN: &[u8] = b"wellfair/hdcw-footer/v1\0";
const PHI_FORBIDDEN_MARKERS: [&[u8]; 8] = [b"PHI:", b"SSN:", b"MRN:", b"MEDICARE:", b"DOB:", b"EMAIL:", b"{\"", b"\"phi\""];

#[inline]
fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 { diff |= a[i] ^ b[i]; }
    core::hint::black_box(diff) == 0
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FiscalAssistantError {
    EmptyEntryId, DuplicateEntryId(String), InvalidTimestamp, InvalidBasisPoints, ArithmeticOverflow,
    TruncatedCartridgeHeader, InvalidCartridgeMagic, UnsupportedCartridgeVersion(u16),
    NonZeroReservedHeader, InvalidClassCount, CartridgeTooLarge { len: usize, max: usize },
    OutboundPhiFlagSet(u8), InvalidBinaryRecordSchema, PhiMarkerDetected(String),
    InvalidFooterDigest, UntrustedCartridgeIssuer, InvalidCartridgeSignature,
}

impl fmt::Display for FiscalAssistantError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyEntryId => write!(f, "ledger entry_id must not be empty"),
            Self::DuplicateEntryId(id) => write!(f, "duplicate ledger entry_id: {id}"),
            Self::InvalidTimestamp => write!(f, "invalid Unix or TAI64N timestamp"),
            Self::InvalidBasisPoints => write!(f, "basis points exceed 10_000"),
            Self::ArithmeticOverflow => write!(f, "checked integer arithmetic overflow"),
            Self::TruncatedCartridgeHeader => write!(f, "HDCW shorter than header+footer"),
            Self::InvalidCartridgeMagic => write!(f, "invalid HDCW cartridge magic"),
            Self::UnsupportedCartridgeVersion(v) => write!(f, "unsupported HDCW version: {v}"),
            Self::NonZeroReservedHeader => write!(f, "non-zero HDCW reserved header bytes"),
            Self::InvalidClassCount => write!(f, "HDCW class_count must be >= 1"),
            Self::CartridgeTooLarge { len, max } => write!(f, "HDCW {len} bytes exceeds {max}"),
            Self::OutboundPhiFlagSet(flag) => write!(f, "non-zero outbound_phi_flag: 0x{flag:02x}"),
            Self::InvalidBinaryRecordSchema => write!(f, "invalid HDCW binary record schema"),
            Self::PhiMarkerDetected(m) => write!(f, "prohibited PHI/text blob detected: {m}"),
            Self::InvalidFooterDigest => write!(f, "HDCW BLAKE3 footer integrity mismatch"),
            Self::UntrustedCartridgeIssuer => write!(f, "HDCW issuer ML-DSA-65 key not pinned"),
            Self::InvalidCartridgeSignature => write!(f, "invalid HDCW ML-DSA-65 signature"),
        }
    }
}
impl std::error::Error for FiscalAssistantError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TimestampInput {
    UnixSeconds(u64),
    Tai64n { tai64_seconds: u64, nanos: u32, leap_seconds_offset: u32 },
}

impl TimestampInput {
    pub fn from_tai64n_bytes(bytes: &[u8; 12], leap_seconds_offset: u32) -> Result<Self, FiscalAssistantError> {
        let tai64_seconds = u64::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7]]);
        let nanos = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let ts = Self::Tai64n { tai64_seconds, nanos, leap_seconds_offset };
        let _ = ts.to_unix_seconds()?;
        Ok(ts)
    }
    pub fn to_unix_seconds(self) -> Result<u64, FiscalAssistantError> {
        match self {
            Self::UnixSeconds(secs) => Ok(secs),
            Self::Tai64n { tai64_seconds, nanos, leap_seconds_offset } => {
                if nanos >= 1_000_000_000 { return Err(FiscalAssistantError::InvalidTimestamp); }
                tai64_seconds.checked_sub(TAI64_UNIX_EPOCH_OFFSET)
                    .and_then(|s| s.checked_sub(u64::from(leap_seconds_offset)))
                    .ok_or(FiscalAssistantError::InvalidTimestamp)
            }
        }
    }
    pub fn is_carf_collection_active(self) -> Result<bool, FiscalAssistantError> { Ok(self.to_unix_seconds()? >= CARF_COLLECTION_START_UNIX) }
    pub fn is_dcrr_active(self) -> Result<bool, FiscalAssistantError> { Ok(self.to_unix_seconds()? >= DCRR_EFFECTIVE_UNIX) }
    pub fn is_fy2025_26(self) -> Result<bool, FiscalAssistantError> { let s = self.to_unix_seconds()?; Ok((FY2025_26_START_UNIX..=FY2025_26_END_UNIX).contains(&s)) }
    pub fn is_fy2026_27(self) -> Result<bool, FiscalAssistantError> { let s = self.to_unix_seconds()?; Ok((FY2026_27_START_UNIX..=FY2026_27_END_UNIX).contains(&s)) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FiscalBoundaryClass {
    NonTransferableProvenanceRecord,
    ClosedLoopUtilityAllocation,
    ReportableSettlementExchangeEvent,
}
impl FiscalBoundaryClass {
    #[inline] pub const fn is_reportable_rcasp(self) -> bool { matches!(self, Self::ReportableSettlementExchangeEvent) }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalFiscalLedgerEntry {
    pub entry_id: String, pub timestamp: TimestampInput, pub boundary_class: FiscalBoundaryClass,
    pub gross_cents: u64, pub branch4_gst_cents: u64, pub tr_2026_2_ftc_cents: u64,
}

/// Deterministic zero-telemetry summary with three buckets: `pre_carf`, `carf_only_h1_2027`,
/// and `carf_and_dcrr_post_july_2027`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalFiscalSummary {
    pub total_entries: u64, pub branch4_bas_gst_cents: u64, pub tr_2026_2_ftc_cents: u64,
    pub pre_carf_reportable_count: u64, pub pre_carf_reportable_cents: u64,
    pub carf_only_h1_2027_reportable_count: u64, pub carf_only_h1_2027_reportable_cents: u64,
    pub carf_and_dcrr_post_july_2027_reportable_count: u64, pub carf_and_dcrr_post_july_2027_reportable_cents: u64,
    pub excluded_non_transferable_count: u64, pub excluded_closed_loop_count: u64,
    pub excluded_non_reportable_cents: u64, pub telemetry_emitted: bool,
}

pub fn compute_bps_cents(amount_cents: u64, bps: u32) -> Result<u64, FiscalAssistantError> {
    if bps > BASIS_POINTS_100_PCT { return Err(FiscalAssistantError::InvalidBasisPoints); }
    let num = u128::from(amount_cents).checked_mul(u128::from(bps))
        .and_then(|v| v.checked_add(u128::from(BASIS_POINTS_100_PCT / 2)))
        .ok_or(FiscalAssistantError::ArithmeticOverflow)?;
    u64::try_from(num / u128::from(BASIS_POINTS_100_PCT)).map_err(|_| FiscalAssistantError::ArithmeticOverflow)
}

pub fn summarize_local_sphere_selfhood(entries: &[LocalFiscalLedgerEntry]) -> Result<LocalFiscalSummary, FiscalAssistantError> {
    let mut seen_ids = BTreeSet::new();
    let (mut branch4_bas_gst_cents, mut tr_2026_2_ftc_cents) = (0u64, 0u64);
    let (mut pre_c, mut pre_amt, mut h1_c, mut h1_amt, mut post_c, mut post_amt) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let (mut excl_nt, mut excl_cl, mut excl_cents) = (0u64, 0u64, 0u64);
    for entry in entries {
        if entry.entry_id.is_empty() { return Err(FiscalAssistantError::EmptyEntryId); }
        if !seen_ids.insert(entry.entry_id.as_str()) { return Err(FiscalAssistantError::DuplicateEntryId(entry.entry_id.clone())); }
        let unix_secs = entry.timestamp.to_unix_seconds()?;
        branch4_bas_gst_cents = branch4_bas_gst_cents.checked_add(entry.branch4_gst_cents).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
        tr_2026_2_ftc_cents = tr_2026_2_ftc_cents.checked_add(entry.tr_2026_2_ftc_cents).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
        match entry.boundary_class {
            FiscalBoundaryClass::NonTransferableProvenanceRecord => {
                excl_nt = excl_nt.checked_add(1).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
                excl_cents = excl_cents.checked_add(entry.gross_cents).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
            }
            FiscalBoundaryClass::ClosedLoopUtilityAllocation => {
                excl_cl = excl_cl.checked_add(1).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
                excl_cents = excl_cents.checked_add(entry.gross_cents).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
            }
            FiscalBoundaryClass::ReportableSettlementExchangeEvent if unix_secs >= DCRR_EFFECTIVE_UNIX => {
                post_c = post_c.checked_add(1).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
                post_amt = post_amt.checked_add(entry.gross_cents).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
            }
            FiscalBoundaryClass::ReportableSettlementExchangeEvent if unix_secs >= CARF_COLLECTION_START_UNIX => {
                h1_c = h1_c.checked_add(1).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
                h1_amt = h1_amt.checked_add(entry.gross_cents).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
            }
            FiscalBoundaryClass::ReportableSettlementExchangeEvent => {
                pre_c = pre_c.checked_add(1).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
                pre_amt = pre_amt.checked_add(entry.gross_cents).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
            }
        }
    }
    Ok(LocalFiscalSummary {
        total_entries: u64::try_from(entries.len()).map_err(|_| FiscalAssistantError::ArithmeticOverflow)?,
        branch4_bas_gst_cents, tr_2026_2_ftc_cents,
        pre_carf_reportable_count: pre_c, pre_carf_reportable_cents: pre_amt,
        carf_only_h1_2027_reportable_count: h1_c, carf_only_h1_2027_reportable_cents: h1_amt,
        carf_and_dcrr_post_july_2027_reportable_count: post_c, carf_and_dcrr_post_july_2027_reportable_cents: post_amt,
        excluded_non_transferable_count: excl_nt, excluded_closed_loop_count: excl_cl,
        excluded_non_reportable_cents: excl_cents, telemetry_emitted: false,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HdcCartridgeSummary {
    pub magic: [u8; 4], pub version: u16, pub class_count: u16, pub record_count: usize,
    pub total_bytes: usize, pub payload_bytes: usize, pub body_blake3: [u8; 32],
    pub issuer_pk_digest: [u8; 32], pub outbound_phi_zero: bool, pub offline_only: bool,
}

fn hdc_footer_signing_digest(body: &[u8], body_blake3: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(HDC_FOOTER_DOMAIN); h.update(body); h.update(body_blake3);
    *h.finalize().as_bytes()
}

fn has_ascii_or_utf16_marker(haystack: &[u8], needle: &[u8]) -> bool {
    if haystack.len() >= needle.len() && haystack.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle)) { return true; }
    let wide = needle.len() * 2;
    haystack.len() >= wide && haystack.windows(wide).any(|win| {
        needle.iter().enumerate().all(|(i, &b)| win[i * 2].eq_ignore_ascii_case(&b) && win[i * 2 + 1] == 0)
            || needle.iter().enumerate().all(|(i, &b)| win[i * 2] == 0 && win[i * 2 + 1].eq_ignore_ascii_case(&b))
    })
}

fn validate_typed_records(payload: &[u8], class_count: u16) -> Result<usize, FiscalAssistantError> {
    if payload.is_empty() || payload.len() % HDC_RECORD_LEN != 0 { return Err(FiscalAssistantError::InvalidBinaryRecordSchema); }
    if payload.starts_with(b"\xFF\xFE") || payload.starts_with(b"\xFE\xFF") || matches!(payload[0], b'{' | b'[' | b'"' | b'<') {
        return Err(FiscalAssistantError::PhiMarkerDetected("text/json/utf16_blob".into()));
    }
    for marker in PHI_FORBIDDEN_MARKERS {
        if has_ascii_or_utf16_marker(payload, marker) {
            return Err(FiscalAssistantError::PhiMarkerDetected(String::from_utf8_lossy(marker).into_owned()));
        }
    }
    let mut count = 0usize;
    for rec in payload.chunks_exact(HDC_RECORD_LEN) {
        let (tag, reserved, class_id) = (rec[0], rec[1], u16::from_le_bytes([rec[2], rec[3]]));
        if !matches!(tag, 0x01..=0x04) || reserved != 0 || class_id >= class_count { return Err(FiscalAssistantError::InvalidBinaryRecordSchema); }
        if tag == 0x04 && rec[5..16].iter().any(|&b| b != 0) { return Err(FiscalAssistantError::InvalidBinaryRecordSchema); }
        if rec[4..16].iter().filter(|&&b| (0x20..=0x7E).contains(&b)).count() >= 10 {
            return Err(FiscalAssistantError::PhiMarkerDetected("free_text_record".into()));
        }
        count += 1;
    }
    Ok(count)
}

/// Encodes and signs a WP-21 `HDCW` wearable cartridge with schema-typed records, `BLAKE3`, and `ML-DSA-65`.
pub fn encode_hdc_wearable_cartridge_signed(
    class_count: u16, records_payload: &[u8], signing_key: &ExpandedSigningKey<MlDsa65>,
) -> Result<Vec<u8>, FiscalAssistantError> {
    if class_count == 0 { return Err(FiscalAssistantError::InvalidClassCount); }
    let _ = validate_typed_records(records_payload, class_count)?;
    let total = HDC_HEADER_LEN.checked_add(records_payload.len()).and_then(|v| v.checked_add(HDC_FOOTER_LEN)).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
    if total > HDC_CARTRIDGE_MAX_BYTES { return Err(FiscalAssistantError::CartridgeTooLarge { len: total, max: HDC_CARTRIDGE_MAX_BYTES }); }
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&HDC_CARTRIDGE_MAGIC);
    out.extend_from_slice(&HDC_CARTRIDGE_VERSION.to_le_bytes());
    out.extend_from_slice(&class_count.to_le_bytes());
    out.push(0u8);
    out.extend_from_slice(&[0u8; HDC_HEADER_LEN - 9]);
    out.extend_from_slice(records_payload);
    let body_blake3 = *blake3::hash(&out).as_bytes();
    let sig_digest = hdc_footer_signing_digest(&out, &body_blake3);
    let sig = signing_key.sign_deterministic(&sig_digest, CTX_HDC_WEARABLE).map_err(|_| FiscalAssistantError::InvalidCartridgeSignature)?;
    out.extend_from_slice(&body_blake3);
    out.extend_from_slice(signing_key.verifying_key().encode().as_slice());
    out.extend_from_slice(sig.encode().as_slice());
    Ok(out)
}

/// Validates a WP-21 `HDCW` wearable cartridge (`<= 1 MiB`), enforcing `version == 1`, zero PHI flag,
/// zero `bytes[9..16]`, schema-typed binary records, `BLAKE3`, and pinned `ML-DSA-65` footer.
pub fn validate_hdc_wearable_cartridge(
    bytes: &[u8], trusted_issuer_pk_digests: &[[u8; 32]],
) -> Result<HdcCartridgeSummary, FiscalAssistantError> {
    if bytes.len() > HDC_CARTRIDGE_MAX_BYTES { return Err(FiscalAssistantError::CartridgeTooLarge { len: bytes.len(), max: HDC_CARTRIDGE_MAX_BYTES }); }
    if bytes.len() < HDC_HEADER_LEN + HDC_FOOTER_LEN { return Err(FiscalAssistantError::TruncatedCartridgeHeader); }
    if bytes[0..4] != HDC_CARTRIDGE_MAGIC { return Err(FiscalAssistantError::InvalidCartridgeMagic); }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != HDC_CARTRIDGE_VERSION { return Err(FiscalAssistantError::UnsupportedCartridgeVersion(version)); }
    let class_count = u16::from_le_bytes([bytes[6], bytes[7]]);
    if class_count == 0 { return Err(FiscalAssistantError::InvalidClassCount); }
    if bytes[HDC_OUTBOUND_PHI_FLAG_OFFSET] != 0 { return Err(FiscalAssistantError::OutboundPhiFlagSet(bytes[HDC_OUTBOUND_PHI_FLAG_OFFSET])); }
    if bytes[9..16] != [0u8; 7] { return Err(FiscalAssistantError::NonZeroReservedHeader); }
    let footer_start = bytes.len() - HDC_FOOTER_LEN;
    let (body, footer) = (&bytes[..footer_start], &bytes[footer_start..]);
    let record_count = validate_typed_records(&body[HDC_HEADER_LEN..], class_count)?;
    let mut stored_b3 = [0u8; 32]; stored_b3.copy_from_slice(&footer[0..32]);
    let computed_b3 = *blake3::hash(body).as_bytes();
    if !ct_eq_32(&stored_b3, &computed_b3) { return Err(FiscalAssistantError::InvalidFooterDigest); }
    let (pk_bytes, sig_bytes) = (&footer[32..32 + HDC_MLDSA65_PK_LEN], &footer[32 + HDC_MLDSA65_PK_LEN..HDC_FOOTER_LEN]);
    let issuer_pk_digest = *blake3::hash(pk_bytes).as_bytes();
    let mut pinned = false;
    for allow in trusted_issuer_pk_digests { if *allow != [0u8; 32] { pinned |= ct_eq_32(&issuer_pk_digest, allow); } }
    if !pinned { return Err(FiscalAssistantError::UntrustedCartridgeIssuer); }
    let enc_vk = EncodedVerifyingKey::<MlDsa65>::try_from(pk_bytes).map_err(|_| FiscalAssistantError::InvalidCartridgeSignature)?;
    let vk = VerifyingKey::<MlDsa65>::decode(&enc_vk);
    let enc_sig = EncodedSignature::<MlDsa65>::try_from(sig_bytes).map_err(|_| FiscalAssistantError::InvalidCartridgeSignature)?;
    let sig = Signature::<MlDsa65>::decode(&enc_sig).ok_or(FiscalAssistantError::InvalidCartridgeSignature)?;
    if !vk.verify_with_context(&hdc_footer_signing_digest(body, &computed_b3), CTX_HDC_WEARABLE, &sig) {
        return Err(FiscalAssistantError::InvalidCartridgeSignature);
    }
    Ok(HdcCartridgeSummary {
        magic: HDC_CARTRIDGE_MAGIC, version, class_count, record_count, total_bytes: bytes.len(),
        payload_bytes: body.len() - HDC_HEADER_LEN, body_blake3: computed_b3, issuer_pk_digest,
        outbound_phi_zero: true, offline_only: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_rec(tag: u8, class_id: u16, fill: u8) -> [u8; HDC_RECORD_LEN] {
        let mut r = [0u8; HDC_RECORD_LEN];
        r[0] = tag; r[2..4].copy_from_slice(&class_id.to_le_bytes()); r[4] = fill;
        if tag != 0x04 { r[5..16].fill(fill | 0x80); }
        r
    }

    #[test]
    fn split_carf_h1_2027_and_dcrr_july_2027_buckets_and_fy_bounds() {
        assert_eq!(fy2025_26_bounds(), (1_751_328_000, 1_782_863_999));
        assert_eq!(fy2026_27_bounds(), (1_782_864_000, 1_814_399_999));
        let entries = vec![
            LocalFiscalLedgerEntry { entry_id: "pre".into(), timestamp: TimestampInput::UnixSeconds(CARF_COLLECTION_START_UNIX - 1), boundary_class: FiscalBoundaryClass::ReportableSettlementExchangeEvent, gross_cents: 100, branch4_gst_cents: 10, tr_2026_2_ftc_cents: 0 },
            LocalFiscalLedgerEntry { entry_id: "h1".into(), timestamp: TimestampInput::UnixSeconds(CARF_COLLECTION_START_UNIX), boundary_class: FiscalBoundaryClass::ReportableSettlementExchangeEvent, gross_cents: 200, branch4_gst_cents: 20, tr_2026_2_ftc_cents: 5 },
            LocalFiscalLedgerEntry { entry_id: "post".into(), timestamp: TimestampInput::UnixSeconds(DCRR_EFFECTIVE_UNIX), boundary_class: FiscalBoundaryClass::ReportableSettlementExchangeEvent, gross_cents: 300, branch4_gst_cents: 30, tr_2026_2_ftc_cents: 10 },
            LocalFiscalLedgerEntry { entry_id: "cl".into(), timestamp: TimestampInput::UnixSeconds(FY2026_27_START_UNIX), boundary_class: FiscalBoundaryClass::ClosedLoopUtilityAllocation, gross_cents: 50, branch4_gst_cents: 0, tr_2026_2_ftc_cents: 0 },
        ];
        let s = summarize_local_sphere_selfhood(&entries).unwrap();
        assert_eq!((s.pre_carf_reportable_count, s.pre_carf_reportable_cents), (1, 100));
        assert_eq!((s.carf_only_h1_2027_reportable_count, s.carf_only_h1_2027_reportable_cents), (1, 200));
        assert_eq!((s.carf_and_dcrr_post_july_2027_reportable_count, s.carf_and_dcrr_post_july_2027_reportable_cents), (1, 300));
        assert_eq!(s.excluded_closed_loop_count, 1);
        assert!(TimestampInput::UnixSeconds(FY2026_27_START_UNIX).is_fy2026_27().unwrap() && !s.telemetry_emitted);
    }

    #[test]
    fn signed_hdcw_enforces_version_reserved_typed_records_and_mldsa65_pin() {
        let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&[0x42u8; 32].into());
        let pin = *blake3::hash(sk.verifying_key().encode().as_slice()).as_bytes();
        let cart = encode_hdc_wearable_cartridge_signed(2, &mk_rec(0x02, 0, 0xA5), &sk).unwrap();
        let sum = validate_hdc_wearable_cartridge(&cart, &[pin]).unwrap();
        assert_eq!((sum.version, sum.record_count, sum.outbound_phi_zero), (1, 1, true));
        assert_eq!(validate_hdc_wearable_cartridge(&cart, &[[0x99u8; 32]]), Err(FiscalAssistantError::UntrustedCartridgeIssuer));
        let mut bad_ver = cart.clone(); bad_ver[4] = 2;
        assert_eq!(validate_hdc_wearable_cartridge(&bad_ver, &[pin]), Err(FiscalAssistantError::UnsupportedCartridgeVersion(2)));
        let mut bad_res = cart.clone(); bad_res[12] = 1;
        assert_eq!(validate_hdc_wearable_cartridge(&bad_res, &[pin]), Err(FiscalAssistantError::NonZeroReservedHeader));
        let mut bad_sig = cart; let last = bad_sig.len() - 1; bad_sig[last] ^= 0x01;
        assert_eq!(validate_hdc_wearable_cartridge(&bad_sig, &[pin]), Err(FiscalAssistantError::InvalidCartridgeSignature));
        assert!(matches!(encode_hdc_wearable_cartridge_signed(2, b"{\"phi\":\"secret\"}", &sk), Err(FiscalAssistantError::PhiMarkerDetected(_))));
    }
}
