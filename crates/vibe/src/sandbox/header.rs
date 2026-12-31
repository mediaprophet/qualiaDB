// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Canonical Dublin Core (`dcterms:*`) and W3C PROV (`prov:*`) WGSL header codec
//! with strict Gregorian RFC 3339 calendar validation, duplicate-header evasion
//! defense across all WGSL §4.1 line breaks and block comments, and SHA-256 digests.

use crate::crypto::sha256_hex;
use crate::sandbox::hmc_limits::{
    check_text, is_wgsl_nl, verify_hmc_quota_inner, HmcExecutionQuota, MAX_SOURCE_BYTES,
};
use crate::sandbox::scanner::scan_shader_or_vibe_source_with_cost;
use crate::sandbox::HmcSandboxError;
use crate::spatial_styling::constant_time_eq;

const DC_PROV_KEYS: [&str; 6] = [
    "dcterms:title",
    "dcterms:creator",
    "dcterms:license",
    "prov:wasAttributedTo",
    "prov:wasGeneratedBy",
    "prov:generatedAtTime",
];

const RESERVED_KEYS_LOWER: [&str; 8] = [
    "dcterms:title",
    "dcterms:creator",
    "dcterms:license",
    "prov:wasattributedto",
    "prov:wasgeneratedby",
    "prov:generatedattime",
    "prov:digest",
    "prov:sourcedigest",
];

pub(crate) const MAX_CANONICAL_HEADER_BYTES: usize = 4_096;
const MAX_COMMENT_DEPTH: usize = 64;

/// Required Dublin Core (`dcterms:*`) and W3C PROV (`prov:*`) shader header metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DcProvHeader {
    pub title: String,
    pub creator: String,
    pub license: String,
    pub was_attributed_to: String,
    pub was_generated_by: String,
    pub generated_at_time: String,
}

impl DcProvHeader {
    /// Validate all required DC/PROV fields and reject control/comment-escape injections.
    pub fn validate(&self) -> Result<(), HmcSandboxError> {
        for (i, v) in self.values().into_iter().enumerate() {
            check_text(DC_PROV_KEYS[i], v, true)?;
        }
        if !is_valid_rfc3339(&self.generated_at_time) {
            return Err(HmcSandboxError::InvalidHeaderField {
                field: "prov:generatedAtTime",
                detail: "expected valid Gregorian RFC 3339 timestamp (YYYY-MM-DDTHH:MM:SS[Z|±HH:MM])".into(),
            });
        }
        Ok(())
    }

    fn values(&self) -> [&str; 6] {
        [
            &self.title,
            &self.creator,
            &self.license,
            &self.was_attributed_to,
            &self.was_generated_by,
            &self.generated_at_time,
        ]
    }
}

/// Emit a canonical Dublin Core + W3C PROV WGSL comment header with SHA-256 metadata digest.
pub fn emit_dc_prov_wgsl_header(header: &DcProvHeader) -> Result<String, HmcSandboxError> {
    header.validate()?;
    let mut body = String::new();
    for (k, v) in DC_PROV_KEYS.iter().zip(header.values()) {
        body.push_str(&format!("// {k}: {v}\n"));
    }
    body.push_str(&format!("// prov:digest: sha256:{}\n", sha256_hex(body.as_bytes())));
    Ok(body)
}

/// Scan WGSL/VibeScript source, enforce quota fail-closed, and prepend canonical DC/PROV headers.
pub fn attach_dc_prov_header(
    wgsl_source: &str,
    header: &DcProvHeader,
    quota: &HmcExecutionQuota,
) -> Result<String, HmcSandboxError> {
    quota.validate()?;
    if wgsl_source.len() > MAX_SOURCE_BYTES {
        return Err(HmcSandboxError::SourceTooLarge {
            bytes: wgsl_source.len(),
            limit: MAX_SOURCE_BYTES,
        });
    }
    reject_duplicate_header_lines(wgsl_source)?;
    let (summary, wc_cost) =
        scan_shader_or_vibe_source_with_cost(wgsl_source, &quota.container_id, header.clone())?;
    verify_hmc_quota_inner(quota, &summary, Some(wc_cost))?;
    let hdr = emit_dc_prov_wgsl_header(header)?;
    Ok(format!(
        "{hdr}// prov:sourceDigest: sha256:{}\n\n{wgsl_source}",
        sha256_hex(wgsl_source.as_bytes())
    ))
}

/// Parse and cryptographically verify a canonical DC/PROV WGSL header.
pub fn verify_dc_prov_wgsl_header(annotated_wgsl: &str) -> Result<DcProvHeader, HmcSandboxError> {
    if annotated_wgsl.len() > MAX_SOURCE_BYTES + MAX_CANONICAL_HEADER_BYTES {
        return Err(HmcSandboxError::SourceTooLarge {
            bytes: annotated_wgsl.len(),
            limit: MAX_SOURCE_BYTES + MAX_CANONICAL_HEADER_BYTES,
        });
    }
    let mal = |detail: String| HmcSandboxError::MalformedHeader { detail };
    let mut rem = annotated_wgsl;
    let mut canonical = String::new();
    let mut vals: [String; 6] = Default::default();
    for (idx, key) in DC_PROV_KEYS.iter().enumerate() {
        let end = rem.find('\n').ok_or_else(|| mal(format!("missing newline after `{key}`")))?;
        let line = &rem[..end];
        rem = &rem[end + 1..];
        let val = line
            .strip_prefix(&format!("// {key}: "))
            .ok_or_else(|| mal(format!("expected canonical `{key}` line")))?;
        check_text(key, val, true)?;
        vals[idx] = val.to_string();
        canonical.push_str(line);
        canonical.push('\n');
    }
    let d_end = rem.find('\n').ok_or_else(|| mal("missing prov:digest line".into()))?;
    let d_hex = rem[..d_end]
        .strip_prefix("// prov:digest: sha256:")
        .ok_or_else(|| mal("expected `// prov:digest: sha256:<hex>`".into()))?;
    rem = &rem[d_end + 1..];
    if !constant_time_eq(d_hex.as_bytes(), sha256_hex(canonical.as_bytes()).as_bytes()) {
        return Err(HmcSandboxError::DigestMismatch { field: "prov:digest" });
    }
    if !rem.is_empty() {
        let rest = rem
            .strip_prefix("// prov:sourceDigest: sha256:")
            .ok_or_else(|| mal("trailing content requires canonical `// prov:sourceDigest: sha256:<64-hex>\\n\\n`".into()))?;
        if rest.len() < 66 || &rest.as_bytes()[64..66] != b"\n\n" {
            return Err(mal("expected 64-hex `prov:sourceDigest` followed by exact `\\n\\n` separator".into()));
        }
        let src_hex = &rest.as_bytes()[..64];
        let body = &rest[66..];
        if body.len() > MAX_SOURCE_BYTES {
            return Err(HmcSandboxError::SourceTooLarge {
                bytes: body.len(),
                limit: MAX_SOURCE_BYTES,
            });
        }
        if !constant_time_eq(src_hex, sha256_hex(body.as_bytes()).as_bytes()) {
            return Err(HmcSandboxError::DigestMismatch { field: "prov:sourceDigest" });
        }
        reject_duplicate_header_lines(body)?;
    }
    let [title, creator, license, was_attributed_to, was_generated_by, generated_at_time] = vals;
    let header = DcProvHeader {
        title,
        creator,
        license,
        was_attributed_to,
        was_generated_by,
        generated_at_time,
    };
    header.validate()?;
    Ok(header)
}

fn has_reserved_header_key(comment: &str) -> bool {
    let lower = comment.trim_start().to_ascii_lowercase();
    for key in RESERVED_KEYS_LOWER {
        if let Some(rest) = lower.strip_prefix(key) {
            if rest.trim_start().starts_with(':') {
                return true;
            }
        }
    }
    false
}

/// Reject spoofed `dcterms:*`/`prov:*` comments even after whitespace, block comments,
/// arbitrary WGSL §4.1 line breaks, mixed casing, or spaces before `:`.
fn reject_duplicate_header_lines(body: &str) -> Result<(), HmcSandboxError> {
    let err = || HmcSandboxError::MalformedHeader {
        detail: "duplicate or spoofed DC/PROV header line or unterminated comment/string inside shader body".into(),
    };
    let mut chars = body.char_indices().peekable();
    let mut in_str: Option<char> = None;
    let mut block_stack: Vec<String> = Vec::new();
    while let Some((idx, ch)) = chars.next() {
        if let Some(q) = in_str {
            if ch == '\\' {
                chars.next();
            } else if ch == q {
                in_str = None;
            }
            continue;
        }
        if !block_stack.is_empty() {
            if ch == '/' && matches!(chars.peek(), Some((_, '*'))) {
                chars.next();
                if block_stack.len() >= MAX_COMMENT_DEPTH {
                    return Err(err());
                }
                block_stack.push(String::new());
            } else if ch == '*' && matches!(chars.peek(), Some((_, '/'))) {
                chars.next();
                let buf = block_stack.pop().ok_or_else(err)?;
                if buf.split(is_wgsl_nl).any(|seg| {
                    has_reserved_header_key(
                        seg.trim_start_matches(|c: char| c.is_whitespace() || c == '/' || c == '*'),
                    )
                }) {
                    return Err(err());
                }
            } else if let Some(top) = block_stack.last_mut() {
                top.push(ch);
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            in_str = Some(ch);
        } else if ch == '/' && matches!(chars.peek(), Some((_, '*'))) {
            chars.next();
            if block_stack.len() >= MAX_COMMENT_DEPTH {
                return Err(err());
            }
            block_stack.push(String::new());
        } else if ch == '/' && matches!(chars.peek(), Some((_, '/'))) {
            chars.next();
            let start = idx + 2;
            let mut end = body.len();
            while let Some((cidx, c)) = chars.next() {
                if is_wgsl_nl(c) {
                    if c == '\r' && matches!(chars.peek(), Some((_, '\n'))) {
                        chars.next();
                    }
                    end = cidx;
                    break;
                }
            }
            if has_reserved_header_key(&body[start..end]) {
                return Err(err());
            }
        }
    }
    if !block_stack.is_empty() || in_str.is_some() {
        return Err(err());
    }
    Ok(())
}

fn is_leap_year(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_valid_rfc3339(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 20
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
    {
        return false;
    }
    let parse_digits = |r: core::ops::Range<usize>| {
        let slice = &b[r];
        if !slice.iter().all(u8::is_ascii_digit) {
            return None;
        }
        std::str::from_utf8(slice).ok()?.parse::<u32>().ok()
    };
    let (Some(year), Some(mo), Some(d), Some(h), Some(mi), Some(sec)) = (
        parse_digits(0..4),
        parse_digits(5..7),
        parse_digits(8..10),
        parse_digits(11..13),
        parse_digits(14..16),
        parse_digits(17..19),
    ) else {
        return false;
    };
    let max_day = days_in_month(year, mo);
    // Reject sec == 60 outright so non-leap timestamps can never pass fail-open.
    if year == 0 || max_day == 0 || !(1..=max_day).contains(&d) || h > 23 || mi > 59 || sec >= 60 {
        return false;
    }
    let mut p = 19;
    if b.get(p) == Some(&b'.') {
        p += 1;
        let start = p;
        while p < b.len() && b[p].is_ascii_digit() {
            p += 1;
        }
        if p == start {
            return false;
        }
    }
    matches!(&b[p..], [b'Z'])
        || matches!(
            &b[p..],
            [b'+' | b'-', h0, h1, b':', m0, m1]
                if [h0, h1, m0, m1].iter().all(|c| c.is_ascii_digit())
                    && (h0 - b'0') * 10 + (h1 - b'0') <= 23
                    && (m0 - b'0') * 10 + (m1 - b'0') <= 59
        )
}
