// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! CLI handlers for `score-rollout` and `pack-p64` (`224B` header + `3,309B` `ML-DSA-65` sig + weights).

#![forbid(unsafe_code)]

use std::{env, fs, io::{Read as _, Write as _}, path::Path};
use ml_dsa::{ExpandedSigningKey, MlDsa65};
use qualia_p64_runtime::{decode_nquin_le, q_hash, sign_p64_cartridge_manifest, verify_p64_cartridge_manifest, ActiveCue64, HostFamilyArch, P64CartridgeManifestHeader, P64ExecutionModality, ML_DSA_65_SIG_LEN, P64_MANIFEST_HEADER_BYTES, P64_MANIFEST_MAGIC, P64_MANIFEST_VERSION};
use qualia_p64_scorer::{score_rollout, BiomechRange, DomainRuleSet, EmfSampleBps, RolloutInput, RolloutScoreReport, TrunkRuleSet, DEFAULT_FORBIDDEN_TOKENS, DEFAULT_PROVENANCE_PREDICATES, REASON_ANTI_SUB_SUBSTITUTION, REASON_FORBIDDEN_OWL_TYPING, REASON_INVALID_EVIDENCE_FLAG, REASON_MISSING_ABSTENTION, REASON_MISSING_PREFIX, REASON_MISSING_VIBE_BLOCK, REASON_SYNTAX_UNBALANCED};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const SIGNED_P64_PREFIX_BYTES: usize = P64_MANIFEST_HEADER_BYTES + ML_DSA_65_SIG_LEN;
const DEFAULT_MAX_GROUND_GAP_MM: u32 = 50;
const MAX_DELIM_DEPTH: usize = 64;
const ALLOWED_SCHEMES: &[&str] = &["qualia://", "q42://", "hmc://", "https://ns.webcivics.net/"];
pub const SCHEMA_SCORE_ROLLOUT: &str = "qualia.p64.rollout_score/v1";

#[derive(Default, Deserialize)] #[serde(deny_unknown_fields)]
struct TrunkRulesFile { max_ground_gap_mm: Option<u32>, required_provenance: Option<Vec<String>>, forbidden_tokens: Option<Vec<String>> }
#[derive(Default, Deserialize)] #[serde(deny_unknown_fields)]
struct BiomechRangeFile { max_posture_id: u16, max_speed_q16: i32, max_turn_q16: Option<i32>, max_accel_q16: Option<i32> }
#[derive(Default, Deserialize)] #[serde(deny_unknown_fields)]
struct DomainRulesFile { #[serde(default)] required_botanical_traits: Vec<String>, #[serde(default)] required_bio_class_tokens: Vec<String>, #[serde(default)] required_mother_tongue_tags: Vec<String>, #[serde(default)] forbidden_substitution_tokens: Vec<String>, #[serde(default)] out_of_evidence: u8, max_posture_id: Option<u16>, max_speed_q16: Option<i32>, max_turn_q16: Option<i32>, max_accel_q16: Option<i32>, biomech_range: Option<BiomechRangeFile> }
#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct EmfSampleFile { albedo_bps: u32, absorptivity_bps: u32, transmissivity_bps: u32 }
#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct ActiveCueFile { #[serde(default)] source_entity_id: u64, valid_horizon_ms: u32, target_posture_id: u16, #[serde(default)] cue_flags: u16, #[serde(default)] acoustic_call_uri_hash: u64, locomotion_vector_q16: [i32; 4] }
#[derive(Deserialize)] #[serde(deny_unknown_fields)]
struct RolloutInputFile { text: String, #[serde(default)] aabb_min_y_mm: i32, #[serde(default)] terrain_y_mm: i32, #[serde(default)] emf_samples: Vec<EmfSampleFile>, cue: Option<ActiveCueFile> }
#[derive(Serialize)]
struct RolloutScoreJson { total_bps: u32, js_leak_rejected: bool, syntax_bps: u32, grounding_bps: u32, emf_bps: u32, provenance_bps: u32, anti_sub_bps: u32, abstention_bps: u32, cue_bps: u32, passed: bool, reason_flags: u32, report_digest_hex: String }
impl From<RolloutScoreReport> for RolloutScoreJson {
    fn from(r: RolloutScoreReport) -> Self { Self { total_bps: r.total_bps, js_leak_rejected: r.js_leak_rejected, syntax_bps: r.syntax_bps, grounding_bps: r.grounding_bps, emf_bps: r.emf_bps, provenance_bps: r.provenance_bps, anti_sub_bps: r.anti_sub_bps, abstention_bps: r.abstention_bps, cue_bps: r.cue_bps, passed: r.passed, reason_flags: r.reason_flags, report_digest_hex: hex::encode(r.report_digest()) } }
}
#[derive(Deserialize)]
struct ForgeRolloutRequest { domain_uri: String, host_profile: String, output_text: String, maturity: String, shacl_valid: bool, #[serde(default)] claims_human_attested: bool, #[serde(default)] u_p64: u64, #[serde(default)] u_q42: u64, #[serde(default)] aabb_min_y_mm: i32, #[serde(default)] terrain_y_mm: i32, #[serde(default)] emf_samples: Vec<EmfSampleFile>, cue: Option<ActiveCueFile>, domain_rules: Option<DomainRulesFile> }
#[derive(Deserialize)] #[serde(untagged)]
enum StdinScoreRequest { Envelope { trunk_rules: TrunkRulesFile, domain_rules: DomainRulesFile, input: RolloutInputFile }, Forge(ForgeRolloutRequest) }
#[derive(Serialize)]
struct ForgeRolloutResponse { schema: &'static str, domain_uri: String, host_profile: String, syntax_valid: bool, shacl_valid: bool, shacl_penalty_bps: u32, anti_substitution_ok: bool, abstention_ok: bool, passed: bool, score_bps: u32, u_p64: u64, u_q42: u64, total_bps: u32, js_leak_rejected: bool, syntax_bps: u32, grounding_bps: u32, emf_bps: u32, provenance_bps: u32, anti_sub_bps: u32, abstention_bps: u32, cue_bps: u32, reason_flags: u32, report_digest_hex: String }
/// Required v5 cartridge metadata digests, URI, parameter tier, and forge energy for `pack-p64`.
#[derive(Default, Clone, Copy, Debug)]
pub struct PackP64Metadata<'a> { pub knowledge_q42_sha256_hex: Option<&'a str>, pub rules_q42_sha256_hex: Option<&'a str>, pub forge_energy_mwh: Option<u64>, pub cartridge_uri: Option<&'a str>, pub param_tier: Option<u8> }
struct ParsedQ42Rules { trunk: TrunkRulesFile, domain: DomainRulesFile }

fn split_csv(raw: &str) -> Vec<String> { raw.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect() }
fn read_arr<const N: usize>(slice: &[u8]) -> [u8; N] { let mut o = [0u8; N]; o.copy_from_slice(slice); o }
fn sha256_bytes(data: &[u8]) -> [u8; 32] { Sha256::digest(data).into() }
fn scrub_bytes(b: &mut [u8]) { b.fill(0); core::hint::black_box(b); }
fn scrub_string(s: String) { let mut v = s.into_bytes(); scrub_bytes(&mut v); }
fn match_qhash_str(id: u64, table: &[&str]) -> Option<String> { table.iter().copied().find(|s| q_hash(s) == id).map(str::to_string) }
fn union_push(dst: &mut Vec<String>, items: impl IntoIterator<Item = String>) { for it in items { if !it.is_empty() && !dst.iter().any(|x| x.eq_ignore_ascii_case(&it)) { dst.push(it); } } }
fn min_pos_u16(a: Option<u16>, b: Option<u16>) -> Option<u16> { match (a.filter(|&v| v > 0), b.filter(|&v| v > 0)) { (Some(x), Some(y)) => Some(x.min(y)), (x, y) => x.or(y) } }
fn min_pos_i32(a: Option<i32>, b: Option<i32>) -> Option<i32> { match (a.filter(|&v| v > 0), b.filter(|&v| v > 0)) { (Some(x), Some(y)) => Some(x.min(y)), (x, y) => x.or(y) } }
fn int_after_key<T: std::str::FromStr>(s: &str, key: &str) -> Option<T> {
    let mut rest = s;
    while let Some(pos) = rest.find(key) {
        let before_ok = pos == 0 || !matches!(rest.as_bytes()[pos - 1], b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_');
        let after = &rest[pos + key.len()..];
        if before_ok && after.as_bytes().first().is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_') {
            let t = after.trim_start(); let t = t.strip_prefix('=').or_else(|| t.strip_prefix(':')).unwrap_or(t).trim_start();
            let end = t.bytes().enumerate().position(|(i, b)| !(b.is_ascii_digit() || (i == 0 && b == b'-'))).unwrap_or(t.len());
            return (!t[..end].is_empty() && &t[..end] != "-").then(|| t[..end].parse::<T>().ok()).flatten();
        }
        rest = after;
    }
    None
}
fn validate_safe_uri(uri: &str, label: &str, allow_https_ns: bool) -> Result<(), Box<dyn std::error::Error>> {
    let t = uri.trim();
    if t.is_empty() || t.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') || t.contains("..") { return Err(format!("invalid {label}: '{uri}'").into()); }
    if !ALLOWED_SCHEMES.iter().any(|s| (allow_https_ns || *s != "https://ns.webcivics.net/") && t.starts_with(s) && t.len() > s.len()) { return Err(format!("disallowed URI scheme for {label}: '{uri}'").into()); }
    Ok(())
}
fn is_hex_color(b: &[u8], idx: usize) -> bool {
    let mut j = idx + 1; while j < b.len() && b[j].is_ascii_hexdigit() { j += 1; }
    matches!(j - (idx + 1), 3 | 4 | 6 | 8) && (j == b.len() || !(b[j].is_ascii_alphanumeric() || b[j] == b'_'))
}
fn lex_vibe(raw: &str, mask_q: bool) -> String {
    let (b, mut out, mut i, mut in_s, mut in_ts, mut esc, mut in_iri) = (raw.as_bytes(), Vec::with_capacity(raw.len()), 0usize, false, false, false, false);
    let p = |o: &mut Vec<u8>, c: u8| o.push(if mask_q { b' ' } else { c });
    while i < b.len() {
        let c = b[i];
        if in_ts {
            if esc { p(&mut out, c); esc = false; } else if c == b'\\' { p(&mut out, c); esc = true; }
            else if c == b'"' && b.get(i + 1) == Some(&b'"') && b.get(i + 2) == Some(&b'"') { for _ in 0..3 { p(&mut out, b'"'); } in_ts = false; i += 3; continue; }
            else { p(&mut out, c); } i += 1; continue;
        }
        if in_s { p(&mut out, c); if esc { esc = false; } else if c == b'\\' { esc = true; } else if c == b'"' { in_s = false; } i += 1; continue; }
        if in_iri { p(&mut out, c); if c == b'>' || c.is_ascii_whitespace() { in_iri = false; } i += 1; continue; }
        if c == b'/' && (i == 0 || b[i - 1] != b':') {
            if b.get(i + 1) == Some(&b'/') { while i < b.len() && b[i] != b'\n' { i += 1; } out.push(b' '); continue; }
            if b.get(i + 1) == Some(&b'*') { i += 2; let mut d = 1usize; while i < b.len() && d > 0 { if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' { d += 1; i += 2; } else if i + 1 < b.len() && b[i] == b'*' && b[i + 1] == b'/' { d -= 1; i += 2; } else { i += 1; } } out.push(b' '); continue; }
        }
        if c == b'#' && !is_hex_color(b, i) { while i < b.len() && b[i] != b'\n' { i += 1; } out.push(b' '); continue; }
        if c == b'"' && b.get(i + 1) == Some(&b'"') && b.get(i + 2) == Some(&b'"') { in_ts = true; for _ in 0..3 { p(&mut out, b'"'); } i += 3; continue; }
        if c == b'"' { in_s = true; p(&mut out, c); } else if c == b'<' { in_iri = true; p(&mut out, c); } else { out.push(c); }
        i += 1;
    }
    String::from_utf8(out).unwrap_or_default()
}
fn parse_unit_bps_str(raw: &str) -> Option<u32> {
    let s = raw.trim(); if s.is_empty() || s.starts_with('-') { return None; }
    let (i_s, f_s) = s.split_once('.').unwrap_or((s, ""));
    if (i_s.is_empty() && f_s.is_empty()) || !i_s.bytes().all(|b| b.is_ascii_digit()) || !f_s.bytes().all(|b| b.is_ascii_digit()) { return None; }
    let (iv, mut fv, mut sc, fb) = (if i_s.is_empty() { 0u32 } else { i_s.parse().ok()? }, 0u32, 1_000u32, f_s.as_bytes());
    for &d in fb.iter().take(4) { fv += (d - b'0') as u32 * sc; sc /= 10; }
    if fb.get(4).is_some_and(|&d| d >= b'5') { fv += 1; }
    let bps = iv.checked_mul(10_000)?.checked_add(fv)?; (bps <= 10_000).then_some(bps)
}
fn is_pos_decimal(raw: &str) -> bool {
    let s = raw.trim(); if s.is_empty() || s.starts_with('-') { return false; }
    let (i_s, f_s) = s.split_once('.').unwrap_or((s, ""));
    i_s.bytes().all(|b| b.is_ascii_digit()) && f_s.bytes().all(|b| b.is_ascii_digit()) && (i_s.bytes().any(|b| b != b'0') || f_s.bytes().any(|b| b != b'0'))
}
fn validate_rollout_shacl_structure(output_text: &str, emf_samples: &[EmfSampleFile], req_flag: bool) -> bool {
    if !req_flag { return false; }
    let (clean, masked) = (lex_vibe(output_text, false), lex_vibe(output_text, true)); let low_m = masked.to_ascii_lowercase();
    if emf_samples.iter().any(|s| { let sum = s.albedo_bps as u64 + s.absorptivity_bps as u64 + s.transmissivity_bps as u64; sum == 0 || sum > 10_000 }) { return false; }
    for key in ["env:asseturi", "asseturi"] {
        let mut off = 0usize;
        while let Some(rel) = low_m[off..].find(key) {
            let p = off + rel; off = p + key.len();
            if p > 0 && matches!(low_m.as_bytes()[p - 1], b'a'..=b'z' | b'0'..=b'9' | b'_') { continue; }
            let after = clean[off..].trim_start().strip_prefix(':').unwrap_or(clean[off..].trim_start()).trim_start();
            if after.starts_with('"') { if !extract_quoted(after).first().is_some_and(|u| validate_safe_uri(u, "env:assetUri", true).is_ok()) { return false; } continue; }
            let val = if let Some(r) = after.strip_prefix('<') { r.split('>').next().unwrap_or("") } else { after.split(|c: char| c.is_whitespace() || matches!(c, ';' | '.' | ',')).next().unwrap_or("") };
            if validate_safe_uri(val, "env:assetUri", true).is_err() { return false; }
        }
    }
    for pred in ["dcterms:title", "prov:wasattributedto", "lic:usageframework"] {
        let mut off = 0usize;
        while let Some(rel) = low_m[off..].find(pred) {
            let p = off + rel; off = p + pred.len();
            if (p > 0 && matches!(low_m.as_bytes()[p - 1], b'a'..=b'z' | b'0'..=b'9' | b'_')) || low_m.as_bytes().get(off).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') { continue; }
            let after = clean[off..].trim_start();
            if after.starts_with('"') { if !extract_quoted(after).first().is_some_and(|v| !v.trim().is_empty()) { return false; } }
            else if let Some(r) = after.strip_prefix('<') { let Some(end) = r.find('>') else { return false }; if r[..end].trim().is_empty() || r[..end].contains("..") || r[..end].chars().any(|c| c.is_whitespace() || c.is_control()) { return false; } }
            else { let tok = after.split(|c: char| c.is_whitespace() || matches!(c, ';' | '.' | ',' | ']' | '}' | ')')).next().unwrap_or(""); if pred == "dcterms:title" || !tok.split_once(':').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && a.as_bytes()[0].is_ascii_alphabetic() && a.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')) && b.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))) { return false; } }
        }
    }
    let mut off = 0usize;
    while let Some(rel) = low_m[off..].find("env:emftensor") {
        let p = off + rel; off = p + "env:emftensor".len();
        if low_m.as_bytes().get(off).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') { continue; }
        let after = &clean[off..]; let (Some(o), Some(cl)) = (after.find('['), after.find(']')) else { return false }; if cl <= o { return false; }
        let nums: Vec<&str> = after[o + 1..cl].split(',').map(str::trim).collect(); if nums.len() < 8 { return false; }
        let (Some(a), Some(ab), Some(em), Some(tr)) = (parse_unit_bps_str(nums[0]), parse_unit_bps_str(nums[1]), parse_unit_bps_str(nums[2]), parse_unit_bps_str(nums[3])) else { return false };
        let sum = a as u64 + ab as u64 + tr as u64; if sum == 0 || sum > 10_000 || em == 0 || !nums[4..8].iter().all(|v| is_pos_decimal(v)) || !emf_samples.iter().any(|s| s.albedo_bps == a && s.absorptivity_bps == ab && s.transmissivity_bps == tr) { return false; }
    }
    !matches!((int_after_key::<i64>(&masked, "env:aabbMinYMm"), int_after_key::<i64>(&masked, "env:aabbMaxYMm")), (Some(mn), Some(mx)) if mn > mx)
}

struct N3Lex { in_s: bool, in_ts: bool, esc: bool, in_c: bool, in_iri: bool, stack: [u8; MAX_DELIM_DEPTH], sp: usize }
impl N3Lex {
    const fn new() -> Self { Self { in_s: false, in_ts: false, esc: false, in_c: false, in_iri: false, stack: [0; MAX_DELIM_DEPTH], sp: 0 } }
    const fn in_code(&self) -> bool { !self.in_s && !self.in_ts && !self.in_c && !self.in_iri }
    fn step(&mut self, s: &str, i: &mut usize, out: &mut String, strip_cmt: bool) -> Result<(), Box<dyn std::error::Error>> {
        let (bytes, b) = (s.as_bytes(), s.as_bytes()[*i]);
        if self.in_c { if b == b'\n' { self.in_c = false; out.push('\n'); } *i += 1; return Ok(()); }
        if self.in_ts { if self.esc { self.esc = false; } else if b == b'\\' { self.esc = true; } else if b == b'"' && bytes.get(*i + 1) == Some(&b'"') && bytes.get(*i + 2) == Some(&b'"') { self.in_ts = false; out.push_str("\"\"\""); *i += 3; return Ok(()); } }
        else if self.in_s { if self.esc { self.esc = false; } else if b == b'\\' { self.esc = true; } else if b == b'"' { self.in_s = false; } }
        else if self.in_iri { if b == b'>' || b.is_ascii_whitespace() { self.in_iri = false; } }
        else {
            if strip_cmt && b == b'#' { self.in_c = true; *i += 1; return Ok(()); }
            if b == b'"' && bytes.get(*i + 1) == Some(&b'"') && bytes.get(*i + 2) == Some(&b'"') { self.in_ts = true; out.push_str("\"\"\""); *i += 3; return Ok(()); }
            if b == b'"' { self.in_s = true; } else if b == b'<' { self.in_iri = true; }
            else if matches!(b, b'{' | b'[' | b'(') { if self.sp >= MAX_DELIM_DEPTH { return Err("delimiter nesting overflow".into()); } self.stack[self.sp] = match b { b'{' => b'}', b'[' => b']', _ => b')' }; self.sp += 1; }
            else if matches!(b, b'}' | b']' | b')') { if self.sp == 0 || self.stack[self.sp - 1] != b { return Err("unbalanced or crossed delimiter in .n3/.ttl rules".into()); } self.sp -= 1; }
        }
        let ch = s[*i..].chars().next().unwrap(); out.push(ch); *i += ch.len_utf8(); Ok(())
    }
}
fn strip_n3_comments_and_validate(raw: &str) -> Result<String, Box<dyn std::error::Error>> {
    if raw.trim().is_empty() { return Err("rules file is empty".into()); }
    let (mut lex, mut i, mut cleaned) = (N3Lex::new(), 0usize, String::with_capacity(raw.len()));
    while i < raw.len() { lex.step(raw, &mut i, &mut cleaned, true)?; }
    if lex.in_s || lex.in_ts || lex.in_iri || lex.sp != 0 { return Err("unclosed string, IRI, or delimiter in .n3/.ttl rules".into()); }
    let compact: String = cleaned.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    let ns_tok = ["o", "w", "l", ":"].concat();
    for bad in [format!("{ns_tok}thing"), format!("{ns_tok}class"), format!("{ns_tok}sameas"), ["/2002/07/o", "w", "l#"].concat()] { if compact.contains(&bad) { return Err(format!("forbidden legacy typing '{bad}' in rules").into()); } }
    let lb = cleaned.as_bytes();
    for pos in 0..lb.len().saturating_sub(2) {
        if (pos == 0 || !matches!(lb[pos - 1], b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_')) && lb[pos..pos + 3].eq_ignore_ascii_case(ns_tok[..3].as_bytes()) {
            let mut j = pos + 3; while j < lb.len() && lb[j].is_ascii_whitespace() { j += 1; }
            if lb.get(j) == Some(&b':') { return Err("forbidden legacy namespace prefix in rules".into()); }
        }
    }
    if !cleaned.lines().any(|l| l.trim_start().starts_with("@prefix")) { return Err(".n3/.ttl rules missing @prefix".into()); }
    Ok(cleaned)
}
fn split_n3_top_level(cleaned: &str, sep: u8) -> Vec<String> {
    let (mut out, mut cur, mut lex, mut i) = (Vec::new(), String::new(), N3Lex::new(), 0usize);
    while i < cleaned.len() {
        if lex.in_code() && lex.sp == 0 && cleaned.as_bytes()[i] == sep { let t = cur.trim(); if !t.is_empty() { out.push(t.to_string()); } cur.clear(); i += 1; continue; }
        let _ = lex.step(cleaned, &mut i, &mut cur, false);
    }
    let t = cur.trim(); if !t.is_empty() { out.push(t.to_string()); } out
}
fn extract_quoted(s: &str) -> Vec<String> {
    let (mut out, b, mut i) = (Vec::new(), s.as_bytes(), 0usize);
    while i < b.len() {
        if b[i] == b'"' {
            let tr = b.get(i + 1) == Some(&b'"') && b.get(i + 2) == Some(&b'"'); i += if tr { 3 } else { 1 }; let mut v = String::new();
            while i < b.len() {
                if b[i] == b'\\' && i + 1 < b.len() { let nx = b[i + 1]; match nx { b'"' => v.push('"'), b'\\' => v.push('\\'), b'n' => v.push('\n'), b't' => v.push('\t'), b'r' => v.push('\r'), _ => { v.push('\\'); v.push(nx as char); } } i += 2; continue; }
                if tr && b[i] == b'"' && b.get(i + 1) == Some(&b'"') && b.get(i + 2) == Some(&b'"') { i += 3; break; }
                if !tr && b[i] == b'"' { i += 1; break; }
                let ch = s[i..].chars().next().unwrap(); v.push(ch); i += ch.len_utf8();
            }
            out.push(v); continue;
        }
        i += s[i..].chars().next().unwrap().len_utf8();
    }
    out
}
fn extract_quoted_no_msg(clause: &str, after_pred: Option<&str>) -> Vec<String> {
    let start = match after_pred { Some(p) => match clause.find(p) { Some(idx) => &clause[idx + p.len()..], None => return Vec::new() }, None => clause };
    extract_quoted(&start[..lex_vibe(start, true).find("sh:message").unwrap_or(start.len())])
}
fn parse_n3_trunk_rules(raw: &str) -> Result<TrunkRulesFile, Box<dyn std::error::Error>> {
    let (cleaned, mut cfg, mut hits) = (strip_n3_comments_and_validate(raw)?, TrunkRulesFile::default(), 0usize);
    for stmt in split_n3_top_level(&cleaned, b'.') {
        if ["q42:NQuinProvenanceShape", "emf:RadiativeTensorShape", "vibe:DirectionRuleShape", "env:SceneNodeGroundingShape"].iter().any(|s| stmt.contains(s)) && stmt.split_whitespace().count() >= 3 { hits += 1; }
        for c in split_n3_top_level(&stmt, b';') {
            if let Some(n) = int_after_key::<u32>(&c, "maxGroundGapMm") { cfg.max_ground_gap_mm = Some(n); hits += 1; }
            if c.contains("requiredProvenance") { let q = extract_quoted_no_msg(&c, Some("requiredProvenance")); if !q.is_empty() { cfg.required_provenance = Some(q); hits += 1; } }
            if c.contains("forbiddenToken") { let q = extract_quoted_no_msg(&c, Some("forbiddenToken")); if !q.is_empty() { cfg.forbidden_tokens = Some(q); hits += 1; } }
        }
    }
    if hits == 0 { return Err("no recognized P64 trunk rules found in .n3/.ttl file".into()); } Ok(cfg)
}
fn parse_n3_domain_rules(raw: &str) -> Result<DomainRulesFile, Box<dyn std::error::Error>> {
    let (cleaned, mut cfg, mut hits) = (strip_n3_comments_and_validate(raw)?, DomainRulesFile::default(), 0usize);
    for stmt in split_n3_top_level(&cleaned, b'.') {
        let mut active = "";
        for c in split_n3_top_level(&stmt, b';') {
            if c.contains("bio:morphologyTrait") { active = "trait"; } else if c.contains("bio:biologicalClass") || c.contains("bio:karyotype") { active = "bio"; } else if c.contains("bio:taxonUri") { active = "taxon"; } else if c.contains("env:languageTag") { active = "lang"; }
            let vp = if c.contains("sh:hasValue") { Some("sh:hasValue") } else if c.contains("sh:in") { Some("sh:in") } else { None };
            if active == "trait" && vp.is_some() { let q = extract_quoted_no_msg(&c, vp); hits += q.len(); cfg.required_botanical_traits.extend(q); }
            else if active == "bio" && vp.is_some() { let q = extract_quoted_no_msg(&c, vp); hits += q.len(); cfg.required_bio_class_tokens.extend(q); }
            else if active == "lang" && c.contains('"') { let q = extract_quoted_no_msg(&c, None); hits += q.len(); cfg.required_mother_tongue_tags.extend(q); }
            else if active == "taxon" && (vp.is_some() || c.contains('<')) { hits += 1; }
            if c.contains("forbiddenSubstitution") { let q = extract_quoted_no_msg(&c, Some("forbiddenSubstitution")); hits += q.len(); cfg.forbidden_substitution_tokens.extend(q); }
            else if let Some(n) = int_after_key::<u8>(&c, "outOfEvidence") { cfg.out_of_evidence = n; hits += 1; }
            else if let Some(n) = int_after_key::<u16>(&c, "maxPostureId") { cfg.max_posture_id = Some(n); hits += 1; }
            else if let Some(n) = int_after_key::<i32>(&c, "maxSpeedQ16") { cfg.max_speed_q16 = Some(n); hits += 1; }
            else if let Some(n) = int_after_key::<i32>(&c, "maxTurnQ16") { cfg.max_turn_q16 = Some(n); hits += 1; }
            else if let Some(n) = int_after_key::<i32>(&c, "maxAccelQ16") { cfg.max_accel_q16 = Some(n); hits += 1; }
        }
    }
    if cfg.out_of_evidence > 1 { return Err("outOfEvidence in .n3/.ttl rules must be 0 or 1".into()); }
    if hits == 0 { return Err("no recognized P64 domain rules found in .n3/.ttl file".into()); } Ok(cfg)
}
fn parse_q42_rules(bytes: &[u8]) -> Result<ParsedQ42Rules, Box<dyn std::error::Error>> {
    if bytes.is_empty() || bytes.len() % 48 != 0 { return Err(format!(".q42 vault must be non-empty multiple of 48B (got {})", bytes.len()).into()); }
    const TRAITS: &[&str] = &["PendulousFalcateLanceolate", "DoubleSidedAlphaCutoutTranslucency", "SmoothRibboningMottled", "GlaucousFinish", "BipedalSaltatoryPentapedalWalk"];
    const BIOS: &[&str] = &["2n=22", "2n=16", "16,XX", "16,XY", "46,XX", "46,XY"];
    const SUBS: &[&str] = &["Pinaceae", "Pinus", "Conifer", "46,XX", "46,XY", "humanoid", "mannequin", "generic"];
    let (mut trunk, mut domain, mut hits) = (TrunkRulesFile::default(), DomainRulesFile::default(), 0usize);
    let (p_gap, p_ooe, p_pos, p_spd, p_trn, p_acc) = (q_hash("env:maxGroundGapMm"), q_hash("p64:outOfEvidence"), q_hash("p64:maxPostureId"), q_hash("p64:maxSpeedQ16"), q_hash("p64:maxTurnQ16"), q_hash("p64:maxAccelQ16"));
    let (p_tr, p_bio, p_kar, p_lang, p_sub, p_prov) = (q_hash("bio:morphologyTrait"), q_hash("bio:biologicalClass"), q_hash("bio:karyotype"), q_hash("env:languageTag"), q_hash("p64:forbiddenSubstitution"), q_hash("p64:requiredProvenance"));
    let markers = [q_hash("env:verifiedRule"), q_hash("p64:repairedShape"), q_hash("p64:parityViewSet"), q_hash("env:maturityLevel")];
    for chunk in bytes.chunks_exact(48) {
        let nq = decode_nquin_le(&read_arr::<48>(chunk)); if nq.subject_id == 0 && nq.predicate_id == 0 && nq.object_id == 0 { return Err(".q42 vault contains invalid all-zero NQuin".into()); }
        let (p, o) = (nq.predicate_id, nq.object_id);
        if p == p_gap { let v = u32::try_from(o).map_err(|_| "invalid maxGroundGapMm")?; if v > 1_000_000 { return Err("maxGroundGapMm out of bounds".into()); } trunk.max_ground_gap_mm = Some(v); hits += 1; }
        else if p == p_ooe { let v = u8::try_from(o).map_err(|_| "invalid outOfEvidence")?; if v > 1 { return Err("outOfEvidence must be 0 or 1".into()); } domain.out_of_evidence = v; hits += 1; }
        else if p == p_pos { domain.max_posture_id = Some(u16::try_from(o).map_err(|_| "invalid maxPostureId")?); hits += 1; }
        else if p == p_spd || p == p_trn || p == p_acc { let v = i32::try_from(o).map_err(|_| "invalid biomech bound")?; if v < 0 { return Err("negative biomech bound".into()); } if p == p_spd { domain.max_speed_q16 = Some(v); } else if p == p_trn { domain.max_turn_q16 = Some(v); } else { domain.max_accel_q16 = Some(v); } hits += 1; }
        else if p == p_tr { if let Some(s) = match_qhash_str(o, TRAITS) { domain.required_botanical_traits.push(s); hits += 1; } }
        else if p == p_bio || p == p_kar { if let Some(s) = match_qhash_str(o, BIOS) { domain.required_bio_class_tokens.push(s); hits += 1; } }
        else if p == p_lang { if let Some(s) = match_qhash_str(o, &["@en-AU"]) { domain.required_mother_tongue_tags.push(s); hits += 1; } }
        else if p == p_sub { if let Some(s) = match_qhash_str(o, SUBS) { domain.forbidden_substitution_tokens.push(s); hits += 1; } }
        else if p == p_prov { if let Some(s) = match_qhash_str(o, &DEFAULT_PROVENANCE_PREDICATES) { trunk.required_provenance.get_or_insert_with(Vec::new).push(s); hits += 1; } }
        else if markers.contains(&p) { hits += 1; }
    }
    if hits == 0 { return Err(".q42 vault contains zero recognized P64 rule NQuins".into()); } Ok(ParsedQ42Rules { trunk, domain })
}
fn parse_kv_strict(raw: &str) -> Result<Vec<(&str, &str)>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    for l in raw.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) { let Some((k, v)) = l.split_once('=') else { return Err(format!("invalid rule line (expected key=value): '{l}'").into()); }; out.push((k.trim(), v.trim())); }
    if out.is_empty() { return Err("empty key=value rule file".into()); } Ok(out)
}
fn parse_trunk_rules_path(path: &Path, bytes: &[u8]) -> Result<TrunkRulesFile, Box<dyn std::error::Error>> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase(); if ext == "q42" { return Ok(parse_q42_rules(bytes)?.trunk); }
    let raw = std::str::from_utf8(bytes).map_err(|_| "rules file is not valid UTF-8")?; if raw.trim().is_empty() { return Err("trunk rules file is empty".into()); }
    if ext == "n3" || ext == "ttl" || raw.trim_start().starts_with("@prefix") { return parse_n3_trunk_rules(raw); } if raw.trim_start().starts_with('{') || ext == "json" { return Ok(serde_json::from_str(raw)?); }
    let mut cfg = TrunkRulesFile::default(); for (k, v) in parse_kv_strict(raw)? { match k { "max_ground_gap_mm" => cfg.max_ground_gap_mm = Some(v.parse()?), "required_provenance" => cfg.required_provenance = Some(split_csv(v)), "forbidden_tokens" => cfg.forbidden_tokens = Some(split_csv(v)), _ => return Err(format!("unknown trunk rule key '{k}'").into()) } } Ok(cfg)
}
fn parse_domain_rules_path(path: &Path, bytes: &[u8]) -> Result<DomainRulesFile, Box<dyn std::error::Error>> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase(); if ext == "q42" { return Ok(parse_q42_rules(bytes)?.domain); }
    let raw = std::str::from_utf8(bytes).map_err(|_| "domain rules file is not valid UTF-8")?; if raw.trim().is_empty() { return Err("domain rules file is empty".into()); }
    if ext == "n3" || ext == "ttl" || raw.trim_start().starts_with("@prefix") { return parse_n3_domain_rules(raw); } if raw.trim_start().starts_with('{') || ext == "json" { return Ok(serde_json::from_str(raw)?); }
    let mut cfg = DomainRulesFile::default(); for (k, v) in parse_kv_strict(raw)? { match k { "required_botanical_traits" => cfg.required_botanical_traits = split_csv(v), "required_bio_class_tokens" => cfg.required_bio_class_tokens = split_csv(v), "required_mother_tongue_tags" => cfg.required_mother_tongue_tags = split_csv(v), "forbidden_substitution_tokens" => cfg.forbidden_substitution_tokens = split_csv(v), "out_of_evidence" => cfg.out_of_evidence = v.parse()?, "max_posture_id" => cfg.max_posture_id = Some(v.parse()?), "max_speed_q16" => cfg.max_speed_q16 = Some(v.parse()?), "max_turn_q16" => cfg.max_turn_q16 = Some(v.parse()?), "max_accel_q16" => cfg.max_accel_q16 = Some(v.parse()?), _ => return Err(format!("unknown domain rule key '{k}'").into()) } } Ok(cfg)
}
fn parse_rollout_input(raw: &str) -> Result<RolloutInputFile, Box<dyn std::error::Error>> { if raw.trim_start().starts_with('{') { Ok(serde_json::from_str(raw)?) } else { Ok(RolloutInputFile { text: raw.to_string(), aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: Vec::new(), cue: None }) } }
fn validate_maturity(m: &str) -> Result<u8, Box<dyn std::error::Error>> { match m { "env:DraftScaffold" => Ok(1), "env:ComputedVerified" | "env:HumanAttested" => Ok(0), _ => Err(format!("unknown maturity '{m}'").into()) } }
fn has_bounded_ci_token(text: &str, tok: &str) -> bool { let (tb, nb) = (text.as_bytes(), tok.as_bytes()); nb.len() <= tb.len() && (0..=(tb.len() - nb.len())).any(|i| tb[i..i + nb.len()].eq_ignore_ascii_case(nb) && (i == 0 || !(tb[i - 1].is_ascii_alphanumeric() || tb[i - 1] == b'_')) && (i + nb.len() == tb.len() || !(tb[i + nb.len()].is_ascii_alphanumeric() || tb[i + nb.len()] == b'_'))) }
fn resolve_domain_rules_by_uri(domain_uri: &str, maturity: &str, output_text: &str) -> Result<DomainRulesFile, Box<dyn std::error::Error>> {
    let (ooe, low) = (validate_maturity(maturity)?, domain_uri.to_ascii_lowercase());
    let (is_flora, is_macro, is_human) = (["alpine", "monaro", "eucalypt", "flora"].iter().any(|k| low.contains(k)), ["macropus", "ethology", "kangaroo"].iter().any(|k| low.contains(k)), ["human", "anatomy", "clinical"].iter().any(|k| low.contains(k)));
    if !(is_flora || is_macro || is_human) { return Err(format!("unknown domain_uri '{domain_uri}'; supply explicit domain_rules").into()); }
    let mut out = DomainRulesFile { required_mother_tongue_tags: vec!["@en-AU".into()], out_of_evidence: ooe, ..Default::default() };
    if is_flora { union_push(&mut out.required_botanical_traits, ["PendulousFalcateLanceolate", "DoubleSidedAlphaCutoutTranslucency", "SmoothRibboningMottled", "GlaucousFinish"].map(Into::into)); union_push(&mut out.required_bio_class_tokens, ["2n=22".into()]); union_push(&mut out.forbidden_substitution_tokens, ["Pinaceae", "Pinus", "Conifer", "humanoid", "mannequin"].map(Into::into)); }
    if is_macro { let kar = if has_bounded_ci_token(output_text, "16,XX") { "16,XX" } else if has_bounded_ci_token(output_text, "16,XY") { "16,XY" } else { "2n=16" }; union_push(&mut out.required_botanical_traits, ["BipedalSaltatoryPentapedalWalk".into()]); union_push(&mut out.required_bio_class_tokens, [kar.into()]); union_push(&mut out.forbidden_substitution_tokens, ["humanoid", "mannequin", "Pinaceae", "Pinus", "Conifer"].map(Into::into)); out.max_posture_id = Some(7); out.max_speed_q16 = Some(131_072); out.max_turn_q16 = Some(65_536); out.max_accel_q16 = Some(32_768); }
    if is_human { let kar = if has_bounded_ci_token(output_text, "46,XY") { "46,XY" } else { "46,XX" }; union_push(&mut out.required_bio_class_tokens, [kar.into()]); union_push(&mut out.forbidden_substitution_tokens, ["mannequin", "generic"].map(Into::into)); }
    if !is_flora { union_push(&mut out.forbidden_substitution_tokens, ["2n=22".into()]); } if !is_macro { union_push(&mut out.forbidden_substitution_tokens, ["2n=16", "16,XX", "16,XY"].map(Into::into)); } if !is_human { union_push(&mut out.forbidden_substitution_tokens, ["46,XX", "46,XY"].map(Into::into)); }
    Ok(out)
}
fn merge_domain_rules(mut out: DomainRulesFile, c: DomainRulesFile, ooe_flag: u8) -> Result<DomainRulesFile, Box<dyn std::error::Error>> {
    if c.out_of_evidence > 1 { return Err("out_of_evidence must be 0 or 1".into()); }
    let (cp, cs, ct, ca) = match c.biomech_range { Some(b) => (Some(b.max_posture_id), Some(b.max_speed_q16), b.max_turn_q16.or(Some(b.max_speed_q16)), b.max_accel_q16.or(Some(b.max_speed_q16))), None => (c.max_posture_id, c.max_speed_q16, c.max_turn_q16, c.max_accel_q16) };
    if [cs, ct, ca].into_iter().flatten().any(|v| v < 0) { return Err("negative biomech limit rejected".into()); }
    union_push(&mut out.required_botanical_traits, c.required_botanical_traits); union_push(&mut out.required_bio_class_tokens, c.required_bio_class_tokens);
    union_push(&mut out.required_mother_tongue_tags, c.required_mother_tongue_tags); union_push(&mut out.forbidden_substitution_tokens, c.forbidden_substitution_tokens);
    out.out_of_evidence = if ooe_flag == 1 { 1 } else { c.out_of_evidence.max(out.out_of_evidence) };
    out.max_posture_id = min_pos_u16(out.max_posture_id, cp); out.max_speed_q16 = min_pos_i32(out.max_speed_q16, cs); out.max_turn_q16 = min_pos_i32(out.max_turn_q16, ct); out.max_accel_q16 = min_pos_i32(out.max_accel_q16, ca); out.biomech_range = None;
    Ok(out)
}
fn evaluate_configs(t: &TrunkRulesFile, d: &DomainRulesFile, inp: &RolloutInputFile) -> RolloutScoreReport {
    let prov: Vec<&str> = t.required_provenance.as_ref().map(|v| v.iter().map(String::as_str).collect()).unwrap_or_else(|| DEFAULT_PROVENANCE_PREDICATES.to_vec());
    let forbid: Vec<&str> = t.forbidden_tokens.as_ref().map(|v| v.iter().map(String::as_str).collect()).unwrap_or_else(|| DEFAULT_FORBIDDEN_TOKENS.to_vec());
    let (bot, bio): (Vec<&str>, Vec<&str>) = (d.required_botanical_traits.iter().map(String::as_str).collect(), d.required_bio_class_tokens.iter().map(String::as_str).collect());
    let (lang, subs): (Vec<&str>, Vec<&str>) = (d.required_mother_tongue_tags.iter().map(String::as_str).collect(), d.forbidden_substitution_tokens.iter().map(String::as_str).collect());
    let biomech_range = match &d.biomech_range { Some(b) => BiomechRange { max_posture_id: b.max_posture_id, max_speed_q16: b.max_speed_q16, max_turn_q16: b.max_turn_q16.unwrap_or(b.max_speed_q16), max_accel_q16: b.max_accel_q16.unwrap_or(b.max_speed_q16) }, None => { let s = d.max_speed_q16.unwrap_or(0); BiomechRange { max_posture_id: d.max_posture_id.unwrap_or(0), max_speed_q16: s, max_turn_q16: d.max_turn_q16.unwrap_or(s), max_accel_q16: d.max_accel_q16.unwrap_or(s) } } };
    let emf: Vec<EmfSampleBps> = inp.emf_samples.iter().map(|s| EmfSampleBps { albedo_bps: s.albedo_bps, absorptivity_bps: s.absorptivity_bps, transmissivity_bps: s.transmissivity_bps }).collect();
    let cue = inp.cue.as_ref().map(|c| ActiveCue64 { source_entity_id: c.source_entity_id, valid_horizon_ms: c.valid_horizon_ms, target_posture_id: c.target_posture_id, cue_flags: c.cue_flags, acoustic_call_uri_hash: c.acoustic_call_uri_hash, locomotion_vector_q16: c.locomotion_vector_q16, reserved: [0u8; 24] });
    score_rollout(&TrunkRuleSet { max_ground_gap_mm: t.max_ground_gap_mm.unwrap_or(DEFAULT_MAX_GROUND_GAP_MM), required_provenance: &prov, forbidden_tokens: &forbid }, &DomainRuleSet { required_botanical_traits: &bot, required_bio_class_tokens: &bio, required_mother_tongue_tags: &lang, forbidden_substitution_tokens: &subs, out_of_evidence: d.out_of_evidence, biomech_range }, &RolloutInput { text: &inp.text, aabb_min_y_mm: inp.aabb_min_y_mm, terrain_y_mm: inp.terrain_y_mm, emf_samples: &emf, cue: cue.as_ref() })
}
pub fn score_rollout_to_json(t_path: &Path, d_path: &Path, inp_path: &Path) -> Result<String, Box<dyn std::error::Error>> { Ok(serde_json::to_string_pretty(&RolloutScoreJson::from(evaluate_configs(&parse_trunk_rules_path(t_path, &fs::read(t_path)?)?, &parse_domain_rules_path(d_path, &fs::read(d_path)?)?, &parse_rollout_input(&fs::read_to_string(inp_path)?)?)))?) }
pub fn score_rollout_stdin_json_str(raw: &str) -> Result<String, Box<dyn std::error::Error>> {
    match serde_json::from_str::<StdinScoreRequest>(raw)? {
        StdinScoreRequest::Envelope { trunk_rules, domain_rules, input } => { if input.text.trim().is_empty() || domain_rules.out_of_evidence > 1 { return Err("invalid envelope input or out_of_evidence".into()); } Ok(serde_json::to_string_pretty(&RolloutScoreJson::from(evaluate_configs(&trunk_rules, &domain_rules, &input)))?) }
        StdinScoreRequest::Forge(req) => {
            validate_safe_uri(&req.domain_uri, "domain_uri", true)?;
            if req.host_profile.trim().is_empty() || req.host_profile.chars().any(|c| c.is_whitespace() || c.is_control()) || req.output_text.trim().is_empty() { return Err("invalid host_profile or empty output_text".into()); }
            let ooe_flag = validate_maturity(&req.maturity)?;
            let d = match (resolve_domain_rules_by_uri(&req.domain_uri, &req.maturity, &req.output_text).ok(), req.domain_rules) {
                (Some(c), Some(x)) => merge_domain_rules(c, x, ooe_flag)?, (Some(c), None) => c,
                (None, Some(mut x)) => { if x.out_of_evidence > 1 { return Err("out_of_evidence must be 0 or 1".into()); } if ooe_flag == 1 { x.out_of_evidence = 1; } x }
                (None, None) => return Err(format!("unknown domain_uri '{}'; supply explicit domain_rules", req.domain_uri).into()),
            };
            let shacl_valid = validate_rollout_shacl_structure(&req.output_text, &req.emf_samples, req.shacl_valid);
            let r = evaluate_configs(&TrunkRulesFile::default(), &d, &RolloutInputFile { text: req.output_text, aabb_min_y_mm: req.aabb_min_y_mm, terrain_y_mm: req.terrain_y_mm, emf_samples: req.emf_samples, cue: req.cue });
            let syntax_valid = (r.reason_flags & (REASON_SYNTAX_UNBALANCED | REASON_MISSING_VIBE_BLOCK | REASON_MISSING_PREFIX | REASON_FORBIDDEN_OWL_TYPING)) == 0 && !r.js_leak_rejected;
            let anti_substitution_ok = !r.js_leak_rejected && (r.reason_flags & (REASON_FORBIDDEN_OWL_TYPING | REASON_ANTI_SUB_SUBSTITUTION)) == 0;
            let draft_conflict = req.maturity == "env:DraftScaffold" && req.claims_human_attested;
            let abstention_ok = (r.reason_flags & (REASON_MISSING_ABSTENTION | REASON_INVALID_EVIDENCE_FLAG)) == 0 && !draft_conflict;
            let (shacl_penalty_bps, score_bps) = if !shacl_valid { (r.total_bps, 0) } else if draft_conflict { (0, 0) } else { (0, r.total_bps) };
            Ok(serde_json::to_string_pretty(&ForgeRolloutResponse { schema: SCHEMA_SCORE_ROLLOUT, domain_uri: req.domain_uri, host_profile: req.host_profile, syntax_valid, shacl_valid, shacl_penalty_bps, anti_substitution_ok, abstention_ok, passed: r.passed && shacl_valid && syntax_valid && anti_substitution_ok && abstention_ok, score_bps, u_p64: req.u_p64, u_q42: req.u_q42, total_bps: score_bps, js_leak_rejected: r.js_leak_rejected, syntax_bps: r.syntax_bps, grounding_bps: r.grounding_bps, emf_bps: r.emf_bps, provenance_bps: r.provenance_bps, anti_sub_bps: r.anti_sub_bps, abstention_bps: r.abstention_bps, cue_bps: r.cue_bps, reason_flags: r.reason_flags, report_digest_hex: hex::encode(r.report_digest()) })?)
        }
    }
}
pub fn handle_score_rollout_stdin_json() -> Result<(), Box<dyn std::error::Error>> { let mut raw = String::new(); std::io::stdin().read_to_string(&mut raw)?; println!("{}", score_rollout_stdin_json_str(&raw)?); Ok(()) }
pub fn handle_score_rollout(t: &Path, d: &Path, inp: &Path) -> Result<(), Box<dyn std::error::Error>> { println!("{}", score_rollout_to_json(t, d, inp)?); Ok(()) }
fn parse_hex32(raw: &str, flag: &str) -> Result<[u8; 32], Box<dyn std::error::Error>> { let t = raw.trim(); let mut dec = hex::decode(t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).unwrap_or(t)).map_err(|e| format!("invalid {flag} hex: {e}"))?; if dec.len() != 32 { scrub_bytes(&mut dec); return Err(format!("{flag} must decode to 32 bytes (got {})", dec.len()).into()); } let arr = read_arr(&dec); scrub_bytes(&mut dec); Ok(arr) }
fn parse_req_hex32(opt: Option<&str>, flag: &str) -> Result<[u8; 32], Box<dyn std::error::Error>> { let d = parse_hex32(opt.ok_or_else(|| format!("{flag} is required"))?, flag)?; if d == [0u8; 32] { return Err(format!("{flag} must not be all-zero").into()); } Ok(d) }
fn load_seed(seed_hex_env: Option<&str>, seed_file: Option<&Path>) -> Result<[u8; 32], Box<dyn std::error::Error>> {
    let seed = match (seed_hex_env, seed_file) {
        (Some(_), Some(_)) => return Err("specify at most one of --seed-hex-env or --seed-file".into()),
        (Some(var), None) => { let val = env::var(var).map_err(|_| format!("env var '{var}' for --seed-hex-env is unset"))?; let res = parse_hex32(&val, "--seed-hex-env"); scrub_string(val); res? }
        (None, Some(path)) => {
            #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let mode = fs::metadata(path).map_err(|e| format!("failed to stat --seed-file '{}': {e}", path.display()))?.permissions().mode(); if (mode & 0o077) != 0 { return Err(format!("--seed-file '{}' must have restrictive permissions (mode & 0o077 == 0, got {:o})", path.display(), mode & 0o777).into()); } }
            let mut raw = fs::read(path).map_err(|e| format!("failed to read --seed-file '{}': {e}", path.display()))?;
            let res = if raw.len() == 32 { Ok(read_arr(&raw)) } else { std::str::from_utf8(&raw).map_err(|_| Box::<dyn std::error::Error>::from("--seed-file must be 32 raw bytes or 64 hex chars")).and_then(|s| parse_hex32(s, "--seed-file")) };
            scrub_bytes(&mut raw); res?
        }
        (None, None) => { let mut s = [0u8; 32]; getrandom::fill(&mut s).map_err(|e| format!("OS entropy failure: {e}"))?; s }
    };
    if seed == [0u8; 32] { return Err("ML-DSA-65 seed must not be all-zero".into()); } Ok(seed)
}
fn parse_matryoshka_lods(raw: &str) -> Result<[u64; 4], Box<dyn std::error::Error>> {
    let parts: Vec<&str> = raw.split(',').map(str::trim).collect(); if parts.len() != 4 { return Err(format!("--matryoshka-lods must have 4 offsets (got {})", parts.len()).into()); }
    let mut lods = [0u64; 4]; for (dst, s) in lods.iter_mut().zip(parts.iter()) { *dst = s.replace('_', "").parse::<u64>().map_err(|e| format!("invalid LoD '{s}': {e}"))?; }
    if lods[0] == 0 || !(lods[0] <= lods[1] && lods[1] <= lods[2] && lods[2] <= lods[3]) { return Err("--matryoshka-lods must be positive and monotonic (<=)".into()); } Ok(lods)
}
fn parse_host_arch(raw: &str) -> Result<HostFamilyArch, Box<dyn std::error::Error>> { let n: String = raw.trim().chars().filter(|c| !matches!(c, '-' | '_' | '.')).flat_map(char::to_lowercase).collect(); match n.as_str() { "1" | "qwen4" | "qwen4hybridgdnmoe" => Ok(HostFamilyArch::Qwen4HybridGdnMoe), "2" | "gemma4" | "gemma4unifiedmoe" => Ok(HostFamilyArch::Gemma4UnifiedMoe), "3" | "qwen35" | "qwen35compactvlm" => Ok(HostFamilyArch::Qwen35CompactVlm), "4" | "qualiamicro" | "qualiamicrop64" => Ok(HostFamilyArch::QualiaMicroP64), _ => Err(format!("unknown --host-arch '{raw}'").into()) } }
fn parse_modality(raw: &str) -> Result<P64ExecutionModality, Box<dyn std::error::Error>> { let n: String = raw.trim().chars().filter(|c| !matches!(c, '-' | '_')).flat_map(char::to_lowercase).collect(); match n.as_str() { "1" | "hostlora" | "hostlorastack" | "lora" => Ok(P64ExecutionModality::HostLoRaStack), "2" | "standalone" | "standaloneontology" => Ok(P64ExecutionModality::StandaloneOntology), "3" | "behavioural" | "behavioral" | "behaviouralmicromodel" | "behavioralmicromodel" | "micro" => Ok(P64ExecutionModality::BehaviouralMicroModel), _ => Err(format!("unknown --modality '{raw}'").into()) } }
pub fn encode_p64_header_le(h: &P64CartridgeManifestHeader) -> [u8; P64_MANIFEST_HEADER_BYTES] { let mut o = Vec::with_capacity(P64_MANIFEST_HEADER_BYTES); o.extend_from_slice(&h.magic); o.extend_from_slice(&h.version.to_le_bytes()); o.extend_from_slice(&[h.modality, h.host_arch, h.has_host_backbone, h.active_param_tier]); o.extend_from_slice(&h.flags.to_le_bytes()); o.extend_from_slice(&h.reserved0.to_le_bytes()); o.extend_from_slice(&h.cartridge_uri_qhash.to_le_bytes()); o.extend_from_slice(&h.cartridge_sha256); o.extend_from_slice(&h.host_backbone_sha256); for off in &h.matryoshka_lod_offsets { o.extend_from_slice(&off.to_le_bytes()); } o.extend_from_slice(&h.cbor_ld_knowledge_q42_sha256); o.extend_from_slice(&h.shacl_n3_rules_q42_sha256); o.extend_from_slice(&h.forge_energy_mwh.to_le_bytes()); o.extend_from_slice(&h.issuer_pk_digest); read_arr(&o) }
pub fn decode_p64_header_le(b: &[u8; P64_MANIFEST_HEADER_BYTES]) -> P64CartridgeManifestHeader { P64CartridgeManifestHeader { magic: read_arr(&b[0..4]), version: u16::from_le_bytes(read_arr(&b[4..6])), modality: b[6], host_arch: b[7], has_host_backbone: b[8], active_param_tier: b[9], flags: u16::from_le_bytes(read_arr(&b[10..12])), reserved0: u32::from_le_bytes(read_arr(&b[12..16])), cartridge_uri_qhash: u64::from_le_bytes(read_arr(&b[16..24])), cartridge_sha256: read_arr(&b[24..56]), host_backbone_sha256: read_arr(&b[56..88]), matryoshka_lod_offsets: [u64::from_le_bytes(read_arr(&b[88..96])), u64::from_le_bytes(read_arr(&b[96..104])), u64::from_le_bytes(read_arr(&b[104..112])), u64::from_le_bytes(read_arr(&b[112..120]))], cbor_ld_knowledge_q42_sha256: read_arr(&b[120..152]), shacl_n3_rules_q42_sha256: read_arr(&b[152..184]), forge_energy_mwh: u64::from_le_bytes(read_arr(&b[184..192])), issuer_pk_digest: read_arr(&b[192..224]) } }
fn write_atomic(output: &Path, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new(".")); fs::create_dir_all(parent)?;
    let mut nonce = [0u8; 8]; getrandom::fill(&mut nonce).map_err(|e| format!("OS entropy failure: {e}"))?;
    let tmp = parent.join(format!(".{}.{}.tmp", output.file_name().and_then(|n| n.to_str()).unwrap_or("cartridge.p64"), hex::encode(nonce)));
    let res = (|| -> Result<(), Box<dyn std::error::Error>> { let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?; f.write_all(bytes)?; f.sync_all()?; drop(f); fs::rename(&tmp, output)?; Ok(()) })();
    if res.is_err() { let _ = fs::remove_file(&tmp); } res
}
pub fn handle_pack_p64_with_metadata(input: &Path, output: &Path, matryoshka_lods: &str, host_arch: &str, modality: &str, host_sha256_hex: Option<&str>, seed_hex_env: Option<&str>, seed_file: Option<&Path>, metadata: PackP64Metadata<'_>) -> Result<String, Box<dyn std::error::Error>> {
    let weights = fs::read(input).map_err(|e| format!("failed to read '{}': {e}", input.display()))?;
    if weights.is_empty() || weights.iter().all(|&b| b == weights[0]) { return Err("input weights file must be non-empty and not uniform filler".into()); }
    let lods = parse_matryoshka_lods(matryoshka_lods)?; if lods[3] > weights.len() as u64 { return Err(format!("LoD L0 ({}) exceeds weights len ({})", lods[3], weights.len()).into()); }
    let (arch, mode) = (parse_host_arch(host_arch)?, parse_modality(modality)?);
    if matches!((arch, mode), (HostFamilyArch::QualiaMicroP64, P64ExecutionModality::HostLoRaStack)) { return Err("QualiaMicroP64 cannot use HostLoRaStack".into()); }
    let cartridge_uri = metadata.cartridge_uri.ok_or("--cartridge-uri is required")?; validate_safe_uri(cartridge_uri, "--cartridge-uri", false)?;
    let forge_energy_mwh = metadata.forge_energy_mwh.filter(|&e| e > 0).ok_or("--forge-energy-mwh must be > 0")?;
    let active_param_tier = metadata.param_tier.filter(|&t| (1..=4).contains(&t)).ok_or("--param-tier must be in 1..=4")?;
    let (has_host_backbone, host_backbone_sha256) = match host_sha256_hex { Some(h) => (1u8, parse_req_hex32(Some(h), "--host-sha256-hex")?), None => (0u8, [0u8; 32]) };
    let (cbor_ld_knowledge_q42_sha256, shacl_n3_rules_q42_sha256) = (parse_req_hex32(metadata.knowledge_q42_sha256_hex, "--knowledge-q42-sha256-hex")?, parse_req_hex32(metadata.rules_q42_sha256_hex, "--rules-q42-sha256-hex")?);
    let mut seed = load_seed(seed_hex_env, seed_file)?; let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&seed.into()); scrub_bytes(&mut seed); let vk = sk.verifying_key().clone();
    let hdr = P64CartridgeManifestHeader { magic: P64_MANIFEST_MAGIC, version: P64_MANIFEST_VERSION, modality: mode.as_u8(), host_arch: arch.as_u8(), has_host_backbone, active_param_tier, flags: 0, reserved0: 0, cartridge_uri_qhash: q_hash(cartridge_uri), cartridge_sha256: sha256_bytes(&weights), host_backbone_sha256, matryoshka_lod_offsets: lods, cbor_ld_knowledge_q42_sha256, shacl_n3_rules_q42_sha256, forge_energy_mwh, issuer_pk_digest: *blake3::hash(vk.encode().as_slice()).as_bytes() };
    let (signed, sig) = sign_p64_cartridge_manifest(hdr, &sk, &vk).map_err(|e| format!("P64 sign failed: {e:?}"))?;
    let mut packed = Vec::with_capacity(SIGNED_P64_PREFIX_BYTES + weights.len()); packed.extend_from_slice(&encode_p64_header_le(&signed)); packed.extend_from_slice(&sig); packed.extend_from_slice(&weights);
    let rt_hdr = decode_p64_header_le(&read_arr::<P64_MANIFEST_HEADER_BYTES>(&packed[..P64_MANIFEST_HEADER_BYTES])); let rt_sig = read_arr::<ML_DSA_65_SIG_LEN>(&packed[P64_MANIFEST_HEADER_BYTES..SIGNED_P64_PREFIX_BYTES]);
    verify_p64_cartridge_manifest(&rt_hdr, &rt_sig, &vk, &signed.issuer_pk_digest).map_err(|e| format!("P64 verify failed: {e:?}"))?;
    if sha256_bytes(&packed[SIGNED_P64_PREFIX_BYTES..]) != rt_hdr.cartridge_sha256 { return Err("P64 payload SHA-256 mismatch".into()); }
    write_atomic(output, &packed)?; let issuer_pk_digest_hex = hex::encode(signed.issuer_pk_digest);
    println!("{}", serde_json::json!({ "output": output.display().to_string(), "bytes": packed.len(), "tier": active_param_tier, "issuer_pk_digest_hex": issuer_pk_digest_hex })); Ok(issuer_pk_digest_hex)
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_p64_runtime::{encode_nquin_le, NQuin};
    const ROLLOUT_BODY: &str = "@prefix dcterms: <http://purl.org/dc/terms/> .\n@prefix prov: <http://www.w3.org/ns/prov#> .\n@prefix lic: <https://ns.webcivics.net/license#> .\n@prefix env: <https://ns.webcivics.net/qualia/environment#> .\n@prefix flora: <https://ns.webcivics.net/biosphere/flora#> .\n@prefix bio: <https://ns.webcivics.net/biosphere/biology#> .\naura AlpineRidgeClearing : env:MultiPhysicsEnvironment {\n  dcterms:title \"Alpine Ridge Clearing\"@en-AU ;\n  prov:wasAttributedTo <qualia://guild/alpine> ;\n  env:maturityLevel env:ComputedVerified ;\n  lic:usageFramework <https://github.com/mediaprophet/license> ;\n  flora:leafMorphology flora:PendulousFalcateLanceolate ;\n  flora:crownOpticalMode flora:DoubleSidedAlphaCutoutTranslucency ;\n  flora:barkMorphology flora:SmoothRibboningMottled ;\n  flora:surfaceFinish flora:GlaucousFinish ;\n  bio:karyotype \"2n=22\" ;\n}\n";

    #[test]
    fn n3_ttl_multiline_q42_and_r6d_hardening() {
        let dir = tempfile::tempdir().unwrap();
        let (t_n3, d_ttl, inp_json, inp_raw) = (dir.path().join("t.n3"), dir.path().join("d.ttl"), dir.path().join("r.json"), dir.path().join("r.vibe"));
        fs::write(&t_n3, "@prefix q42: <https://ns.webcivics.net/qualia/q42#> .\n@prefix p64: <https://ns.webcivics.net/qualia/p64#> .\nq42:shape-2\n  p64:maxGroundGapMm 50 . # inline comment\n").unwrap();
        assert_eq!(parse_n3_trunk_rules("@prefix q42: <https://ns.webcivics.net/qualia/q42#> .\n@prefix p64: <https://ns.webcivics.net/qualia/p64#> .\nq42:shape-2 p64:maxGroundGapMm 50 .").unwrap().max_ground_gap_mm, Some(50));
        assert!(parse_n3_trunk_rules("@prefix q42: <https://ns.webcivics.net/qualia/q42#> .\nq42:NQuinProvenanceShape .").is_err());
        assert_eq!(extract_quoted(r#"a "x\"y\\z" """m""n""""#), vec!["x\"y\\z", "m\"\"n"]);
        assert_eq!(extract_quoted_no_msg("sh:hasValue \"2n=22\" ; sh:message \"ignored\"", Some("sh:hasValue")), vec!["2n=22"]);
        fs::write(&d_ttl, "@prefix bio: <https://ns.webcivics.net/biosphere/biology#> .\n@prefix env: <https://ns.webcivics.net/qualia/environment#> .\nbio:a\n  sh:path bio:morphologyTrait ;\n  sh:hasValue \"PendulousFalcateLanceolate\" .\nbio:b\n  sh:path bio:karyotype ;\n  sh:hasValue \"2n=22\" ; sh:message \"46,XX\" .\nbio:c sh:path bio:taxonUri ; sh:hasValue <http://purl.obolibrary.org/obo/NCBITaxon_87675> .\nenv:l env:languageTag \"@en-AU\" .\n").unwrap();
        fs::write(&inp_json, serde_json::json!({"text": ROLLOUT_BODY, "aabb_min_y_mm": 10, "terrain_y_mm": 0, "emf_samples": [{"albedo_bps": 3000, "absorptivity_bps": 5000, "transmissivity_bps": 2000}]}).to_string()).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&score_rollout_to_json(&t_n3, &d_ttl, &inp_json).unwrap()).unwrap();
        assert_eq!((parsed["passed"].as_bool(), parsed["total_bps"].as_u64()), (Some(true), Some(10_000)));
        fs::write(&inp_raw, format!("# aabb_min_y_mm=0\n# terrain_y_mm=0\n# emf=3000,5000,2000\n{ROLLOUT_BODY}")).unwrap();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&score_rollout_to_json(&t_n3, &d_ttl, &inp_raw).unwrap()).unwrap()["emf_bps"].as_u64(), Some(0));
        assert!(strip_n3_comments_and_validate(&format!("@prefix x: <https://ns.webcivics.net/x#> .\nx:a x:b <http://www.w3.org/{}> .\n", ["2002/07/o", "wl#"].concat())).is_err());
        assert!(strip_n3_comments_and_validate(&format!("@prefix x: <https://ns.webcivics.net/x#> .\nx:a {} :Thing .\n", ["o", "w", "l"].join(" "))).is_err());
        let mut q42 = Vec::new();
        for (pred, obj) in [("env:maxGroundGapMm", 25u64), ("p64:outOfEvidence", 1), ("bio:karyotype", q_hash("2n=22")), ("bio:morphologyTrait", q_hash("GlaucousFinish"))] {
            q42.extend_from_slice(&encode_nquin_le(&NQuin { subject_id: 1, predicate_id: q_hash(pred), object_id: obj, graph_context_id: 3, temporal_epoch: 4, flags_and_tier: 1 }));
        }
        let pq = parse_q42_rules(&q42).unwrap();
        assert_eq!((pq.trunk.max_ground_gap_mm, pq.domain.out_of_evidence, pq.domain.required_bio_class_tokens, pq.domain.required_botanical_traits), (Some(25), 1, vec!["2n=22".into()], vec!["GlaucousFinish".into()]));
        assert!(parse_q42_rules(&[0u8; 48]).is_err() && parse_q42_rules(&[1u8; 10]).is_err());
        assert_eq!(parse_matryoshka_lods("128,128,256,512").unwrap(), [128, 128, 256, 512]);
    }

    #[test]
    fn stdin_json_cannot_weaken_domain_rules_checks_shacl_and_zeros_draft_conflict() {
        let flora_ok = serde_json::json!({"domain_uri":"qualia://domains/monaro-flora","host_profile":"qwen4-35b-a3b","output_text":ROLLOUT_BODY,"maturity":"env:ComputedVerified","shacl_valid":true,"emf_samples":[{"albedo_bps":3000,"absorptivity_bps":5000,"transmissivity_bps":2000}]}).to_string();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&score_rollout_stdin_json_str(&flora_ok).unwrap()).unwrap()["passed"].as_bool(), Some(true));
        let weakened = serde_json::json!({"domain_uri":"qualia://domains/monaro-flora","host_profile":"qwen4-35b-a3b","output_text":ROLLOUT_BODY.replace("GlaucousFinish", ""),"maturity":"env:ComputedVerified","shacl_valid":true,"emf_samples":[{"albedo_bps":3000,"absorptivity_bps":5000,"transmissivity_bps":2000}],"domain_rules":{"required_botanical_traits":[],"forbidden_substitution_tokens":[]}}).to_string();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&score_rollout_stdin_json_str(&weakened).unwrap()).unwrap()["passed"].as_bool(), Some(false));
        let bad_uri = serde_json::json!({"domain_uri":"qualia://domains/monaro-flora","host_profile":"qwen4-35b-a3b","output_text":format!("{ROLLOUT_BODY}\nenv:assetUri <qualia://assets/../evil.m64> ;"),"maturity":"env:ComputedVerified","shacl_valid":true,"emf_samples":[{"albedo_bps":3000,"absorptivity_bps":5000,"transmissivity_bps":2000}]}).to_string();
        let bad_uri_r: serde_json::Value = serde_json::from_str(&score_rollout_stdin_json_str(&bad_uri).unwrap()).unwrap();
        assert_eq!((bad_uri_r["shacl_valid"].as_bool(), bad_uri_r["score_bps"].as_u64()), (Some(false), Some(0)));
        let draft_conf = serde_json::json!({"domain_uri":"qualia://domains/monaro-flora","host_profile":"qwen4-35b-a3b","output_text":ROLLOUT_BODY.replace("ComputedVerified","DraftScaffold"),"maturity":"env:DraftScaffold","claims_human_attested":true,"shacl_valid":true,"emf_samples":[{"albedo_bps":3000,"absorptivity_bps":5000,"transmissivity_bps":2000}]}).to_string();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&score_rollout_stdin_json_str(&draft_conf).unwrap()).unwrap()["score_bps"].as_u64(), Some(0));
        let flora_46 = serde_json::json!({"domain_uri":"qualia://domains/monaro-flora","host_profile":"qwen4-35b-a3b","output_text":format!("{ROLLOUT_BODY}\nenv:note \"46,XX\" ;"),"maturity":"env:ComputedVerified","shacl_valid":true,"emf_samples":[{"albedo_bps":3000,"absorptivity_bps":5000,"transmissivity_bps":2000}]}).to_string();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&score_rollout_stdin_json_str(&flora_46).unwrap()).unwrap()["anti_substitution_ok"].as_bool(), Some(false));
        let h_ok = serde_json::json!({"domain_uri":"qualia://domains/clinical-human","host_profile":"qwen4-35b-a3b","output_text":ROLLOUT_BODY.replace("2n=22", "46,XY"),"maturity":"env:ComputedVerified","shacl_valid":true,"emf_samples":[{"albedo_bps":3000,"absorptivity_bps":5000,"transmissivity_bps":2000}]}).to_string();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&score_rollout_stdin_json_str(&h_ok).unwrap()).unwrap()["passed"].as_bool(), Some(true));
        assert!(score_rollout_stdin_json_str(&serde_json::json!({"domain_uri":"file:///etc/passwd","host_profile":"qwen4-35b-a3b","output_text":ROLLOUT_BODY,"maturity":"env:ComputedVerified","shacl_valid":true}).to_string()).is_err());
        let bad_emf: serde_json::Value = serde_json::from_str(&score_rollout_stdin_json_str(&serde_json::json!({"domain_uri":"qualia://domains/monaro-flora","host_profile":"qwen4-35b-a3b","output_text":format!("{ROLLOUT_BODY}\nenv:emfTensor [0.4, 0.4, 0.2, 0.2, 1, 1, 1, 1] ;"),"maturity":"env:ComputedVerified","shacl_valid":true,"emf_samples":[{"albedo_bps":3000,"absorptivity_bps":5000,"transmissivity_bps":2000}]}).to_string()).unwrap()).unwrap();
        assert_eq!((bad_emf["shacl_valid"].as_bool(), bad_emf["score_bps"].as_u64()), (Some(false), Some(0)));
        assert!(!validate_rollout_shacl_structure(&ROLLOUT_BODY.replace("\"Alpine Ridge Clearing\"@en-AU", ";"), &[EmfSampleFile{albedo_bps:3000,absorptivity_bps:5000,transmissivity_bps:2000}], true) && validate_rollout_shacl_structure(&format!("{ROLLOUT_BODY}\nenv:emfTensor [0.3, 0.5, 0.2, 0.2, 1, 1, 1, 1] ;"), &[EmfSampleFile{albedo_bps:3000,absorptivity_bps:5000,transmissivity_bps:2000}], true));
        let md = resolve_domain_rules_by_uri("qualia://domains/monaro-flora-and-macropus", "env:ComputedVerified", "2n=22 2n=16").unwrap();
        assert!(md.required_botanical_traits.contains(&"BipedalSaltatoryPentapedalWalk".into()) && md.required_botanical_traits.contains(&"GlaucousFinish".into()) && md.required_bio_class_tokens.contains(&"2n=22".into()) && md.required_bio_class_tokens.contains(&"2n=16".into()) && !md.forbidden_substitution_tokens.contains(&"2n=22".into()) && md.forbidden_substitution_tokens.contains(&"46,XX".into()));
    }

    #[test]
    fn pack_p64_seed_mode_zero_reject_atomic_uri_tier_and_energy() {
        let dir = tempfile::tempdir().unwrap(); let (w, fill, sf, zf, bad_mode) = (dir.path().join("w.bin"), dir.path().join("fill.bin"), dir.path().join("seed.bin"), dir.path().join("zero.bin"), dir.path().join("open.bin"));
        let pat: Vec<u8> = (0u32..1_024).map(|i| ((i.wrapping_mul(37).wrapping_add(13)) ^ (i >> 3)) as u8).collect();
        fs::write(&w, &pat).unwrap(); fs::write(&fill, vec![0x5Au8; 1_024]).unwrap(); fs::write(&sf, [0x22u8; 32]).unwrap(); fs::write(&zf, [0u8; 32]).unwrap(); fs::write(&bad_mode, [0x33u8; 32]).unwrap();
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt; fs::set_permissions(&sf, fs::Permissions::from_mode(0o600)).unwrap(); fs::set_permissions(&zf, fs::Permissions::from_mode(0o600)).unwrap(); fs::set_permissions(&bad_mode, fs::Permissions::from_mode(0o644)).unwrap(); }
        let (k, r, h) = (format!("0X{}", "cd".repeat(32)), format!("0x{}", "ef".repeat(32)), format!("0X{}", "ab".repeat(32)));
        let meta = PackP64Metadata { knowledge_q42_sha256_hex: Some(&k), rules_q42_sha256_hex: Some(&r), forge_energy_mwh: Some(420), cartridge_uri: Some("qualia://p64/alpine/v5"), param_tier: Some(4) };
        let out = dir.path().join("ok.p64");
        let pk_hex = handle_pack_p64_with_metadata(&w, &out, "128,256,512,1024", "Qwen4", "host-lora-stack", Some(&h), None, Some(&sf), meta).unwrap();
        let hdr = decode_p64_header_le(&read_arr::<P64_MANIFEST_HEADER_BYTES>(&fs::read(&out).unwrap()[..P64_MANIFEST_HEADER_BYTES]));
        assert_eq!((pk_hex.len(), hdr.active_param_tier, hdr.forge_energy_mwh, hdr.cartridge_uri_qhash, hex::encode(hdr.issuer_pk_digest)), (64, 4, 420, q_hash("qualia://p64/alpine/v5"), pk_hex));
        #[cfg(unix)]
        assert!(handle_pack_p64_with_metadata(&w, &dir.path().join("bm.p64"), "128,256,512,1024", "Qwen4", "standalone", None, None, Some(&bad_mode), meta).is_err());
        assert!(handle_pack_p64_with_metadata(&fill, &dir.path().join("uf.p64"), "128,256,512,1024", "Qwen4", "standalone", None, None, Some(&sf), meta).is_err());
        assert!(handle_pack_p64_with_metadata(&w, &dir.path().join("z1.p64"), "128,256,512,1024", "Qwen4", "standalone", None, None, Some(&zf), meta).is_err());
        assert!(handle_pack_p64_with_metadata(&w, &dir.path().join("z2.p64"), "128,256,512,1024", "Qwen4", "standalone", None, None, Some(&sf), PackP64Metadata { forge_energy_mwh: Some(0), ..meta }).is_err());
        assert!(handle_pack_p64_with_metadata(&w, &dir.path().join("z3.p64"), "128,256,512,1024", "Qwen4", "standalone", None, None, Some(&sf), PackP64Metadata { param_tier: Some(5), ..meta }).is_err());
        assert!(handle_pack_p64_with_metadata(&w, &dir.path().join("z4.p64"), "128,256,512,1024", "Qwen4", "standalone", None, None, Some(&sf), PackP64Metadata { cartridge_uri: None, ..meta }).is_err());
    }
}
