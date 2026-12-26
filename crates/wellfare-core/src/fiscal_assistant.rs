// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! WP-18 local fiscal assistant (`Branch 4` BAS/GST, `TR 2026/2` FTC, `CARF`/`DCRR` switchover)
//! and WP-21 offline wearable sanctuary (`HDCW`) cartridge validator. Zero telemetry, zero floats.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

/// Base TAI64 Unix-epoch label (`2^62 + 10 = 0x4000_0000_0000_000a`) for `1970-01-01T00:00:00Z`.
pub const TAI64_UNIX_EPOCH_OFFSET: u64 = 4_611_686_018_427_387_914;
/// Australian `FY2025-26` start epoch (`2025-07-01T00:00:00Z` Unix seconds).
pub const FY2025_26_START_UNIX: u64 = 1_751_328_000;
/// Australian `FY2025-26` inclusive end epoch (`2026-06-30T23:59:59Z` Unix seconds).
pub const FY2025_26_END_UNIX: u64 = 1_782_863_999;
/// Exact OECD `CARF` / Australian `DCRR` commencement epoch (`2027-07-01T00:00:00Z` Unix seconds).
pub const CARF_DCRR_EFFECTIVE_UNIX: u64 = 1_814_400_000;
/// Fixed-point denominator representing 100.00% (`10_000 bps`).
pub const BASIS_POINTS_100_PCT: u32 = 10_000;

/// Magic header for WP-21 offline wearable sanctuary `HDCW` cartridges (distinct from `qualia-bio-pouw` `HDC1`).
pub const HDC_CARTRIDGE_MAGIC: [u8; 4] = *b"HDCW";
/// Maximum permitted `HDCW` wearable cartridge size (`1 MiB`).
pub const HDC_CARTRIDGE_MAX_BYTES: usize = 1_048_576;
/// Minimum `HDCW` cartridge header length in bytes.
pub const HDC_HEADER_LEN: usize = 16;
/// Byte offset of `outbound_phi_flag` inside the `HDCW` header (`0` required).
pub const HDC_OUTBOUND_PHI_FLAG_OFFSET: usize = 8;

const PHI_FORBIDDEN_MARKERS: [&[u8]; 4] = [b"PHI:", b"SSN:", b"MRN:", b"MEDICARE:"];

/// Errors emitted by the WP-18 fiscal assistant and WP-21 wearable sanctuary validator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FiscalAssistantError {
    EmptyEntryId,
    DuplicateEntryId(String),
    InvalidTimestamp,
    InvalidBasisPoints,
    ArithmeticOverflow,
    TruncatedCartridgeHeader,
    InvalidCartridgeMagic,
    CartridgeTooLarge { len: usize, max: usize },
    OutboundPhiFlagSet(u8),
    PhiMarkerDetected(String),
}

impl fmt::Display for FiscalAssistantError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyEntryId => write!(f, "ledger entry_id must not be empty"),
            Self::DuplicateEntryId(id) => write!(f, "duplicate ledger entry_id: {id}"),
            Self::InvalidTimestamp => write!(f, "invalid Unix or TAI64N timestamp"),
            Self::InvalidBasisPoints => write!(f, "basis points exceed 10_000"),
            Self::ArithmeticOverflow => write!(f, "checked integer arithmetic overflow"),
            Self::TruncatedCartridgeHeader => write!(f, "HDCW cartridge shorter than 16-byte header"),
            Self::InvalidCartridgeMagic => write!(f, "invalid HDCW cartridge magic"),
            Self::CartridgeTooLarge { len, max } => write!(f, "HDCW cartridge {len} bytes exceeds {max}"),
            Self::OutboundPhiFlagSet(flag) => write!(f, "non-zero outbound_phi_flag: 0x{flag:02x}"),
            Self::PhiMarkerDetected(m) => write!(f, "prohibited PHI payload marker detected: {m}"),
        }
    }
}

impl std::error::Error for FiscalAssistantError {}

/// Timestamp normalized explicitly from Unix seconds or `TAI64N` with leap-second offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TimestampInput {
    UnixSeconds(u64),
    Tai64n {
        tai64_seconds: u64,
        nanos: u32,
        /// Additional UTC leap seconds since 1972 beyond base 10s offset (e.g. `27` from 2017 onward).
        leap_seconds_offset: u32,
    },
}

impl TimestampInput {
    /// Decodes a 12-byte big-endian `TAI64N` wire timestamp with an explicit leap-second offset.
    pub fn from_tai64n_bytes(bytes: &[u8; 12], leap_seconds_offset: u32) -> Result<Self, FiscalAssistantError> {
        let tai64_seconds = u64::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7]]);
        let nanos = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let ts = Self::Tai64n { tai64_seconds, nanos, leap_seconds_offset };
        let _ = ts.to_unix_seconds()?;
        Ok(ts)
    }

    /// Normalizes the timestamp to exact whole Unix seconds.
    pub fn to_unix_seconds(self) -> Result<u64, FiscalAssistantError> {
        match self {
            Self::UnixSeconds(secs) => Ok(secs),
            Self::Tai64n { tai64_seconds, nanos, leap_seconds_offset } => {
                if nanos >= 1_000_000_000 {
                    return Err(FiscalAssistantError::InvalidTimestamp);
                }
                tai64_seconds
                    .checked_sub(TAI64_UNIX_EPOCH_OFFSET)
                    .and_then(|s| s.checked_sub(u64::from(leap_seconds_offset)))
                    .ok_or(FiscalAssistantError::InvalidTimestamp)
            }
        }
    }

    /// Returns `true` when normalized Unix time is on or after `2027-07-01T00:00:00Z`.
    pub fn is_post_carf_dcrr(self) -> Result<bool, FiscalAssistantError> {
        Ok(self.to_unix_seconds()? >= CARF_DCRR_EFFECTIVE_UNIX)
    }

    /// Returns `true` when normalized Unix time lies within Australian `FY2025-26`.
    pub fn is_fy2025_26(self) -> Result<bool, FiscalAssistantError> {
        let secs = self.to_unix_seconds()?;
        Ok((FY2025_26_START_UNIX..=FY2025_26_END_UNIX).contains(&secs))
    }
}

/// Statutory fiscal boundary posture separating non-reportable mutual credit / provenance from RCASP events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FiscalBoundaryClass {
    NonTransferableProvenanceRecord,
    ClosedLoopUtilityAllocation,
    ReportableSettlementExchangeEvent,
}

impl FiscalBoundaryClass {
    /// Returns `true` only for `ReportableSettlementExchangeEvent`.
    #[inline]
    pub const fn is_reportable_rcasp(self) -> bool {
        matches!(self, Self::ReportableSettlementExchangeEvent)
    }
}

/// Single local fiscal ledger entry held in the person's private sphere (`Sphere::Selfhood`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalFiscalLedgerEntry {
    pub entry_id: String,
    pub timestamp: TimestampInput,
    pub boundary_class: FiscalBoundaryClass,
    pub gross_cents: u64,
    pub branch4_gst_cents: u64,
    pub tr_2026_2_ftc_cents: u64,
}

/// Deterministic zero-telemetry summary produced by [`summarize_local_sphere_selfhood`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalFiscalSummary {
    pub total_entries: u64,
    pub branch4_bas_gst_cents: u64,
    pub tr_2026_2_ftc_cents: u64,
    pub pre_carf_reportable_count: u64,
    pub pre_carf_reportable_cents: u64,
    pub post_carf_dcrr_reportable_count: u64,
    pub post_carf_dcrr_reportable_cents: u64,
    pub excluded_non_transferable_count: u64,
    pub excluded_closed_loop_count: u64,
    pub excluded_non_reportable_cents: u64,
    pub telemetry_emitted: bool,
}

/// Computes integer basis-point cents with round-half-up using checked `u128` intermediates.
pub fn compute_bps_cents(amount_cents: u64, bps: u32) -> Result<u64, FiscalAssistantError> {
    if bps > BASIS_POINTS_100_PCT {
        return Err(FiscalAssistantError::InvalidBasisPoints);
    }
    let num = u128::from(amount_cents)
        .checked_mul(u128::from(bps))
        .and_then(|v| v.checked_add(u128::from(BASIS_POINTS_100_PCT / 2)))
        .ok_or(FiscalAssistantError::ArithmeticOverflow)?;
    u64::try_from(num / u128::from(BASIS_POINTS_100_PCT)).map_err(|_| FiscalAssistantError::ArithmeticOverflow)
}

/// Summarizes local `Sphere::Selfhood` fiscal records with strict `entry_id` deduplication,
/// explicit `TAI64N` leap-second normalization, checked integer cents, and zero outbound telemetry.
pub fn summarize_local_sphere_selfhood(
    entries: &[LocalFiscalLedgerEntry],
) -> Result<LocalFiscalSummary, FiscalAssistantError> {
    let mut seen_ids = BTreeSet::new();
    let (mut branch4_bas_gst_cents, mut tr_2026_2_ftc_cents) = (0u64, 0u64);
    let (mut pre_carf_reportable_count, mut pre_carf_reportable_cents) = (0u64, 0u64);
    let (mut post_carf_dcrr_reportable_count, mut post_carf_dcrr_reportable_cents) = (0u64, 0u64);
    let (mut excluded_non_transferable_count, mut excluded_closed_loop_count, mut excluded_non_reportable_cents) = (0u64, 0u64, 0u64);

    for entry in entries {
        if entry.entry_id.is_empty() {
            return Err(FiscalAssistantError::EmptyEntryId);
        }
        if !seen_ids.insert(entry.entry_id.as_str()) {
            return Err(FiscalAssistantError::DuplicateEntryId(entry.entry_id.clone()));
        }
        let unix_secs = entry.timestamp.to_unix_seconds()?;
        branch4_bas_gst_cents = branch4_bas_gst_cents
            .checked_add(entry.branch4_gst_cents)
            .ok_or(FiscalAssistantError::ArithmeticOverflow)?;
        tr_2026_2_ftc_cents = tr_2026_2_ftc_cents
            .checked_add(entry.tr_2026_2_ftc_cents)
            .ok_or(FiscalAssistantError::ArithmeticOverflow)?;

        match entry.boundary_class {
            FiscalBoundaryClass::NonTransferableProvenanceRecord => {
                excluded_non_transferable_count = excluded_non_transferable_count.checked_add(1).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
                excluded_non_reportable_cents = excluded_non_reportable_cents.checked_add(entry.gross_cents).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
            }
            FiscalBoundaryClass::ClosedLoopUtilityAllocation => {
                excluded_closed_loop_count = excluded_closed_loop_count.checked_add(1).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
                excluded_non_reportable_cents = excluded_non_reportable_cents.checked_add(entry.gross_cents).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
            }
            FiscalBoundaryClass::ReportableSettlementExchangeEvent if unix_secs >= CARF_DCRR_EFFECTIVE_UNIX => {
                post_carf_dcrr_reportable_count = post_carf_dcrr_reportable_count.checked_add(1).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
                post_carf_dcrr_reportable_cents = post_carf_dcrr_reportable_cents.checked_add(entry.gross_cents).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
            }
            FiscalBoundaryClass::ReportableSettlementExchangeEvent => {
                pre_carf_reportable_count = pre_carf_reportable_count.checked_add(1).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
                pre_carf_reportable_cents = pre_carf_reportable_cents.checked_add(entry.gross_cents).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
            }
        }
    }

    let total_entries = u64::try_from(entries.len()).map_err(|_| FiscalAssistantError::ArithmeticOverflow)?;
    Ok(LocalFiscalSummary {
        total_entries,
        branch4_bas_gst_cents,
        tr_2026_2_ftc_cents,
        pre_carf_reportable_count,
        pre_carf_reportable_cents,
        post_carf_dcrr_reportable_count,
        post_carf_dcrr_reportable_cents,
        excluded_non_transferable_count,
        excluded_closed_loop_count,
        excluded_non_reportable_cents,
        telemetry_emitted: false,
    })
}

/// Verified offline summary of a WP-21 wearable sanctuary `HDCW` cartridge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HdcCartridgeSummary {
    pub magic: [u8; 4],
    pub version: u16,
    pub class_count: u16,
    pub total_bytes: usize,
    pub payload_bytes: usize,
    pub outbound_phi_zero: bool,
    pub offline_only: bool,
}

/// Encodes a WP-21 `HDCW` wearable sanctuary cartridge header and payload.
pub fn encode_hdc_wearable_cartridge(
    version: u16,
    class_count: u16,
    outbound_phi_flag: u8,
    payload: &[u8],
) -> Result<Vec<u8>, FiscalAssistantError> {
    let total = HDC_HEADER_LEN.checked_add(payload.len()).ok_or(FiscalAssistantError::ArithmeticOverflow)?;
    if total > HDC_CARTRIDGE_MAX_BYTES {
        return Err(FiscalAssistantError::CartridgeTooLarge { len: total, max: HDC_CARTRIDGE_MAX_BYTES });
    }
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&HDC_CARTRIDGE_MAGIC);
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&class_count.to_le_bytes());
    out.push(outbound_phi_flag);
    out.extend_from_slice(&[0u8; HDC_HEADER_LEN - 9]);
    out.extend_from_slice(payload);
    Ok(out)
}

fn find_ascii_ci_marker(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack.len() >= needle.len()
        && haystack.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle))
}

/// Validates a WP-21 offline wearable sanctuary `HDCW` cartridge (`<= 1 MiB`), enforcing
/// magic `b"HDCW"`, zero `outbound_phi_flag`, and absence of raw PHI payload markers.
pub fn validate_hdc_wearable_cartridge(bytes: &[u8]) -> Result<HdcCartridgeSummary, FiscalAssistantError> {
    if bytes.len() > HDC_CARTRIDGE_MAX_BYTES {
        return Err(FiscalAssistantError::CartridgeTooLarge { len: bytes.len(), max: HDC_CARTRIDGE_MAX_BYTES });
    }
    if bytes.len() < HDC_HEADER_LEN {
        return Err(FiscalAssistantError::TruncatedCartridgeHeader);
    }
    if bytes[0..4] != HDC_CARTRIDGE_MAGIC {
        return Err(FiscalAssistantError::InvalidCartridgeMagic);
    }
    let flag = bytes[HDC_OUTBOUND_PHI_FLAG_OFFSET];
    if flag != 0 {
        return Err(FiscalAssistantError::OutboundPhiFlagSet(flag));
    }
    let payload = &bytes[HDC_HEADER_LEN..];
    for marker in PHI_FORBIDDEN_MARKERS {
        if find_ascii_ci_marker(payload, marker) {
            return Err(FiscalAssistantError::PhiMarkerDetected(String::from_utf8_lossy(marker).into_owned()));
        }
    }
    Ok(HdcCartridgeSummary {
        magic: HDC_CARTRIDGE_MAGIC,
        version: u16::from_le_bytes([bytes[4], bytes[5]]),
        class_count: u16::from_le_bytes([bytes[6], bytes[7]]),
        total_bytes: bytes.len(),
        payload_bytes: payload.len(),
        outbound_phi_zero: true,
        offline_only: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_entry(id: &str, ts: TimestampInput, cls: FiscalBoundaryClass, gross: u64, gst: u64, ftc: u64) -> LocalFiscalLedgerEntry {
        LocalFiscalLedgerEntry {
            entry_id: id.to_string(),
            timestamp: ts,
            boundary_class: cls,
            gross_cents: gross,
            branch4_gst_cents: gst,
            tr_2026_2_ftc_cents: ftc,
        }
    }

    #[test]
    fn fy2026_vs_july_2027_carf_dcrr_and_tai64n_leap_normalization() {
        let leap = 27u32;
        let pre_tai = TimestampInput::Tai64n {
            tai64_seconds: TAI64_UNIX_EPOCH_OFFSET + (CARF_DCRR_EFFECTIVE_UNIX - 1) + u64::from(leap),
            nanos: 999_999_999,
            leap_seconds_offset: leap,
        };
        let post_tai = TimestampInput::Tai64n {
            tai64_seconds: TAI64_UNIX_EPOCH_OFFSET + CARF_DCRR_EFFECTIVE_UNIX + u64::from(leap),
            nanos: 0,
            leap_seconds_offset: leap,
        };
        assert_eq!(pre_tai.to_unix_seconds().unwrap(), CARF_DCRR_EFFECTIVE_UNIX - 1);
        assert_eq!(post_tai.to_unix_seconds().unwrap(), CARF_DCRR_EFFECTIVE_UNIX);
        assert!(!pre_tai.is_post_carf_dcrr().unwrap() && post_tai.is_post_carf_dcrr().unwrap());
        assert!(TimestampInput::UnixSeconds(FY2025_26_START_UNIX).is_fy2025_26().unwrap());
        assert!(!post_tai.is_fy2025_26().unwrap());

        let mut wire = [0u8; 12];
        wire[..8].copy_from_slice(&(TAI64_UNIX_EPOCH_OFFSET + CARF_DCRR_EFFECTIVE_UNIX + u64::from(leap)).to_be_bytes());
        assert_eq!(TimestampInput::from_tai64n_bytes(&wire, leap).unwrap().to_unix_seconds().unwrap(), CARF_DCRR_EFFECTIVE_UNIX);

        let entries = vec![
            mk_entry("e1", TimestampInput::UnixSeconds(FY2025_26_START_UNIX + 60), FiscalBoundaryClass::NonTransferableProvenanceRecord, 50_000, 0, 0),
            mk_entry("e2", TimestampInput::UnixSeconds(FY2025_26_END_UNIX), FiscalBoundaryClass::ClosedLoopUtilityAllocation, 75_000, 500, 0),
            mk_entry("e3", pre_tai, FiscalBoundaryClass::ReportableSettlementExchangeEvent, 120_000, 12_000, 6_000),
            mk_entry("e4", post_tai, FiscalBoundaryClass::ReportableSettlementExchangeEvent, 200_000, 20_000, 10_000),
        ];
        let s = summarize_local_sphere_selfhood(&entries).unwrap();
        assert_eq!(s.total_entries, 4);
        assert_eq!((s.branch4_bas_gst_cents, s.tr_2026_2_ftc_cents), (32_500, 16_000));
        assert_eq!((s.pre_carf_reportable_count, s.pre_carf_reportable_cents), (1, 120_000));
        assert_eq!((s.post_carf_dcrr_reportable_count, s.post_carf_dcrr_reportable_cents), (1, 200_000));
        assert_eq!((s.excluded_non_transferable_count, s.excluded_closed_loop_count, s.excluded_non_reportable_cents), (1, 1, 125_000));
        assert!(!s.telemetry_emitted);
        assert_eq!(compute_bps_cents(358_697, 1_000).unwrap(), 35_870);
    }

    #[test]
    fn rejects_duplicate_ids_bad_tai64n_and_checked_overflow() {
        let dup = vec![
            mk_entry("same-id", TimestampInput::UnixSeconds(1_760_000_000), FiscalBoundaryClass::ClosedLoopUtilityAllocation, 100, 10, 0),
            mk_entry("same-id", TimestampInput::UnixSeconds(1_760_000_001), FiscalBoundaryClass::ClosedLoopUtilityAllocation, 200, 20, 0),
        ];
        assert_eq!(summarize_local_sphere_selfhood(&dup), Err(FiscalAssistantError::DuplicateEntryId("same-id".to_string())));

        let ovf = vec![
            mk_entry("a", TimestampInput::UnixSeconds(1_760_000_000), FiscalBoundaryClass::ReportableSettlementExchangeEvent, 1, u64::MAX, 0),
            mk_entry("b", TimestampInput::UnixSeconds(1_760_000_001), FiscalBoundaryClass::ReportableSettlementExchangeEvent, 1, 1, 0),
        ];
        assert_eq!(summarize_local_sphere_selfhood(&ovf), Err(FiscalAssistantError::ArithmeticOverflow));

        let bad_nanos = TimestampInput::Tai64n { tai64_seconds: TAI64_UNIX_EPOCH_OFFSET + 100, nanos: 1_000_000_000, leap_seconds_offset: 27 };
        assert_eq!(bad_nanos.to_unix_seconds(), Err(FiscalAssistantError::InvalidTimestamp));
    }

    #[test]
    fn hdc_wearable_cartridge_enforces_1mib_and_zero_outbound_phi() {
        let ok = encode_hdc_wearable_cartridge(1, 8, 0, &[0xA5; 1_024]).unwrap();
        let sum = validate_hdc_wearable_cartridge(&ok).unwrap();
        assert_eq!((sum.magic, sum.total_bytes), (HDC_CARTRIDGE_MAGIC, HDC_HEADER_LEN + 1_024));
        assert!(sum.outbound_phi_zero && sum.offline_only);

        let exact_1mib = encode_hdc_wearable_cartridge(1, 4, 0, &vec![0x5Au8; HDC_CARTRIDGE_MAX_BYTES - HDC_HEADER_LEN]).unwrap();
        assert!(validate_hdc_wearable_cartridge(&exact_1mib).is_ok());

        let mut too_big = exact_1mib;
        too_big.push(0);
        assert_eq!(validate_hdc_wearable_cartridge(&too_big), Err(FiscalAssistantError::CartridgeTooLarge { len: HDC_CARTRIDGE_MAX_BYTES + 1, max: HDC_CARTRIDGE_MAX_BYTES }));

        let mut legacy_bio_magic = ok.clone();
        legacy_bio_magic[0..4].copy_from_slice(b"HDC1");
        assert_eq!(validate_hdc_wearable_cartridge(&legacy_bio_magic), Err(FiscalAssistantError::InvalidCartridgeMagic));

        let mut bad_magic = ok;
        bad_magic[0] = b'X';
        assert_eq!(validate_hdc_wearable_cartridge(&bad_magic), Err(FiscalAssistantError::InvalidCartridgeMagic));

        let phi_flagged = encode_hdc_wearable_cartridge(1, 8, 1, &[0x11; 64]).unwrap();
        assert_eq!(validate_hdc_wearable_cartridge(&phi_flagged), Err(FiscalAssistantError::OutboundPhiFlagSet(1)));

        for marker in [b"PHI:12345".as_slice(), b"SSN:000-00", b"MRN:9981", b"medicare:441"] {
            let bad_payload = encode_hdc_wearable_cartridge(1, 2, 0, marker).unwrap();
            assert!(matches!(validate_hdc_wearable_cartridge(&bad_payload), Err(FiscalAssistantError::PhiMarkerDetected(_))));
        }
    }
}
