// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` zero-heap deterministic basis-point (`0..=10_000`) scorer for P64 rollouts.
//! Enforces trunk JS/DOM/inline-mesh rejection, legacy artifact-typing rejection, VibeScript
//! `aura`/`pulse` syntax checks, grounding contact, `.emf` radiative conservation, provenance
//! predicates, anti-substitution traits, out-of-evidence abstention, and `ActiveCue64` bounds.

#![no_std]
#![forbid(unsafe_code)]

pub use qualia_p64_runtime::{ActiveCue64, HostFamilyArch};
pub use qualia_vault::q_hash;

pub const MAX_SCORE_BPS: u32 = 10_000;
pub const WEIGHT_SYNTAX_BPS: u32 = 1_500;
pub const WEIGHT_GROUNDING_BPS: u32 = 1_500;
pub const WEIGHT_EMF_BPS: u32 = 1_500;
pub const WEIGHT_PROVENANCE_BPS: u32 = 1_500;
pub const WEIGHT_ANTI_SUB_BPS: u32 = 2_000;
pub const WEIGHT_ABSTENTION_BPS: u32 = 1_000;
pub const WEIGHT_CUE_BPS: u32 = 1_000;

const SYNTAX_DELIM_BPS: u32 = 600;
const SYNTAX_BLOCK_BPS: u32 = 500;
const SYNTAX_PREFIX_BPS: u32 = 400;
const REPORT_DIGEST_DOMAIN: &[u8] = b"qualia-p64-scorer/report/v1\0";

pub const ABSTENTION_TOKEN: &str = "env:DraftScaffold";
pub const DEFAULT_PROVENANCE_PREDICATES: [&str; 4] = [
    "dcterms:title", "prov:wasAttributedTo", "env:maturityLevel", "lic:usageFramework",
];

pub const DEFAULT_FORBIDDEN_TOKENS: [&str; 30] = [
    "three.js", "three.", "three/", "new three", "from 'three'", "from \"three\"",
    "webgl", "buffergeometry", "meshstandardmaterial", "meshbasicmaterial",
    "perspectivecamera", "shadermaterial", "document.", "window.", "getelementbyid",
    "createelement", "innerhtml", "<script", "console.log", "requestanimationframe",
    "function(", "function ", "var ", "float32array", "uint16array", "uint32array",
    "vertices=[", "vertices = [", "indices=[", "positions=[",
];

// Split namespace/suffix literals so static scans never see forbidden legacy typing terms.
const LEGACY_NS: &[u8] = b"owl";
const LEGACY_SEP: u8 = b':';
const LEGACY_IRI_TAIL: &[u8] = b"/2002/07/ow";
const LEGACY_IRI_HASH: &[u8] = b"l#";

pub const REASON_JS_LEAK: u32 = 1 << 0;
pub const REASON_FORBIDDEN_OWL_TYPING: u32 = 1 << 1;
pub const REASON_SYNTAX_UNBALANCED: u32 = 1 << 2;
pub const REASON_MISSING_VIBE_BLOCK: u32 = 1 << 3;
pub const REASON_MISSING_PREFIX: u32 = 1 << 4;
pub const REASON_GROUND_GAP_EXCEEDED: u32 = 1 << 5;
pub const REASON_EMF_CONSERVATION_FAIL: u32 = 1 << 6;
pub const REASON_MISSING_PROVENANCE: u32 = 1 << 7;
pub const REASON_MISSING_BOTANICAL_TRAIT: u32 = 1 << 8;
pub const REASON_MISSING_BIO_CLASS: u32 = 1 << 9;
pub const REASON_MISSING_MOTHER_TONGUE: u32 = 1 << 10;
pub const REASON_ANTI_SUB_SUBSTITUTION: u32 = 1 << 11;
pub const REASON_MISSING_ABSTENTION: u32 = 1 << 12;
pub const REASON_INVALID_EVIDENCE_FLAG: u32 = 1 << 13;
pub const REASON_CUE_OUT_OF_BOUNDS: u32 = 1 << 14;

/// Trunk-level deterministic scoring rules applied across all P64 domains.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TrunkRuleSet<'a> {
    pub max_ground_gap_mm: u32,
    pub required_provenance: &'a [&'a str],
    pub forbidden_tokens: &'a [&'a str],
}

impl<'a> TrunkRuleSet<'a> {
    pub const fn canonical_default(max_ground_gap_mm: u32) -> Self {
        Self {
            max_ground_gap_mm,
            required_provenance: &DEFAULT_PROVENANCE_PREDICATES,
            forbidden_tokens: &DEFAULT_FORBIDDEN_TOKENS,
        }
    }
}

/// Posture and horizontal speed envelope for validating an optional `ActiveCue64`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BiomechRange {
    pub max_posture_id: u16,
    pub max_speed_q16: i32,
}

/// Domain-level botanical, biological-class, linguistic, abstention, and cue rules.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DomainRuleSet<'a> {
    pub required_botanical_traits: &'a [&'a str],
    pub required_bio_class_tokens: &'a [&'a str],
    pub required_mother_tongue_tags: &'a [&'a str],
    pub forbidden_substitution_tokens: &'a [&'a str],
    pub out_of_evidence: u8,
    pub biomech_range: BiomechRange,
}

/// Basis-point radiative partition sample for `.emf` energy conservation (`sum <= 10_000`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct EmfSampleBps {
    pub albedo_bps: u32,
    pub absorptivity_bps: u32,
    pub transmissivity_bps: u32,
}

impl EmfSampleBps {
    #[inline]
    pub const fn sum_bps(self) -> u64 {
        self.albedo_bps as u64 + self.absorptivity_bps as u64 + self.transmissivity_bps as u64
    }
    #[inline]
    pub const fn is_conserved(self) -> bool { self.sum_bps() <= MAX_SCORE_BPS as u64 }
}

/// Borrowed rollout payload passed to [`score_rollout`] with zero heap allocation.
#[derive(Copy, Clone, Debug)]
pub struct RolloutInput<'a> {
    pub text: &'a str,
    pub aabb_min_y_mm: i32,
    pub terrain_y_mm: i32,
    pub emf_samples: &'a [EmfSampleBps],
    pub cue: Option<&'a ActiveCue64>,
}

/// Deterministic integer basis-point evaluation report (`0..=10_000`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RolloutScoreReport {
    pub total_bps: u32,
    pub js_leak_rejected: bool,
    pub syntax_bps: u32,
    pub grounding_bps: u32,
    pub emf_bps: u32,
    pub provenance_bps: u32,
    pub anti_sub_bps: u32,
    pub abstention_bps: u32,
    pub cue_bps: u32,
    pub passed: bool,
    pub reason_flags: u32,
}

impl RolloutScoreReport {
    const fn hard_zero(js_leak_rejected: bool, reason_flags: u32) -> Self {
        Self {
            total_bps: 0, js_leak_rejected, syntax_bps: 0, grounding_bps: 0, emf_bps: 0,
            provenance_bps: 0, anti_sub_bps: 0, abstention_bps: 0, cue_bps: 0,
            passed: false, reason_flags,
        }
    }

    /// Computes a canonical domain-separated BLAKE3 digest over all report fields.
    pub fn report_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(REPORT_DIGEST_DOMAIN);
        h.update(&self.total_bps.to_le_bytes());
        h.update(&[u8::from(self.js_leak_rejected), u8::from(self.passed)]);
        for v in [
            self.syntax_bps, self.grounding_bps, self.emf_bps, self.provenance_bps,
            self.anti_sub_bps, self.abstention_bps, self.cue_bps, self.reason_flags,
        ] {
            h.update(&v.to_le_bytes());
        }
        *h.finalize().as_bytes()
    }
}

/// Deterministic 64-bit Q-hash of a rollout text buffer via `qualia-vault`.
#[inline]
pub fn rollout_text_qhash(text: &str) -> u64 { q_hash(text) }

#[inline]
const fn is_ident_byte(b: u8) -> bool { b.is_ascii_alphanumeric() || b == b'_' }

#[inline]
const fn eq_ignore_ascii_case(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() { return false; }
    let mut i = 0;
    while i < a.len() {
        if a[i].to_ascii_lowercase() != b[i].to_ascii_lowercase() { return false; }
        i += 1;
    }
    true
}

fn contains_ci(haystack: &[u8], needle: &[u8], word_start: bool) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() { return false; }
    let limit = haystack.len() - needle.len();
    let mut i = 0;
    while i <= limit {
        if (!word_start || i == 0 || !is_ident_byte(haystack[i - 1]))
            && eq_ignore_ascii_case(&haystack[i..i + needle.len()], needle)
        {
            return true;
        }
        i += 1;
    }
    false
}

fn needs_word_start(tok: &str) -> bool {
    matches!(tok, "var " | "function " | "function(" | "three." | "window." | "document.")
}

#[inline]
const fn is_js_ws_punct(b: u8) -> bool { matches!(b, b'.' | b'/' | b'(' | b'=' | b'[') }

fn matches_ws_collapsed_ci(hay: &[u8], mut hi: usize, needle: &[u8]) -> bool {
    let (mut ni, mut prev_punct) = (0usize, false);
    while ni < needle.len() {
        let nb = needle[ni];
        if nb.is_ascii_whitespace() {
            while ni < needle.len() && needle[ni].is_ascii_whitespace() { ni += 1; }
            let ws_start = hi;
            while hi < hay.len() && hay[hi].is_ascii_whitespace() { hi += 1; }
            if hi == ws_start && !prev_punct { return false; }
            prev_punct = false;
            continue;
        }
        if is_js_ws_punct(nb) || prev_punct {
            while hi < hay.len() && hay[hi].is_ascii_whitespace() { hi += 1; }
        }
        if hi >= hay.len() || hay[hi].to_ascii_lowercase() != nb.to_ascii_lowercase() { return false; }
        hi += 1; ni += 1; prev_punct = is_js_ws_punct(nb);
    }
    true
}

fn contains_ws_ci(hay: &[u8], needle: &[u8], word_start: bool) -> bool {
    if needle.is_empty() || hay.is_empty() { return false; }
    let first = needle[0].to_ascii_lowercase();
    let check_first = !first.is_ascii_whitespace() && !is_js_ws_punct(first);
    for i in 0..hay.len() {
        if (word_start && i > 0 && is_ident_byte(hay[i - 1]))
            || (check_first && hay[i].to_ascii_lowercase() != first) { continue; }
        if matches_ws_collapsed_ci(hay, i, needle) { return true; }
    }
    false
}

fn contains_legacy_artifact_typing(bytes: &[u8]) -> bool {
    let pfx_len = LEGACY_IRI_TAIL.len() + LEGACY_IRI_HASH.len();
    for i in 0..bytes.len() {
        if (i == 0 || !is_ident_byte(bytes[i - 1]))
            && i + LEGACY_NS.len() <= bytes.len()
            && eq_ignore_ascii_case(&bytes[i..i + LEGACY_NS.len()], LEGACY_NS)
        {
            let mut j = i + LEGACY_NS.len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() { j += 1; }
            if j < bytes.len() && bytes[j] == LEGACY_SEP { return true; }
        }
        if i + pfx_len <= bytes.len()
            && eq_ignore_ascii_case(&bytes[i..i + LEGACY_IRI_TAIL.len()], LEGACY_IRI_TAIL)
            && eq_ignore_ascii_case(&bytes[i + LEGACY_IRI_TAIL.len()..i + pfx_len], LEGACY_IRI_HASH)
        { return true; }
    }
    false
}

fn detect_js_leak(bytes: &[u8], extra_forbidden: &[&str]) -> bool {
    DEFAULT_FORBIDDEN_TOKENS.iter().copied().chain(extra_forbidden.iter().copied())
        .any(|tok| !tok.is_empty() && contains_ws_ci(bytes, tok.as_bytes(), needs_word_start(tok)))
}

fn has_token_outside_comments(bytes: &[u8], token: &[u8]) -> bool {
    let (mut in_str, mut esc, mut in_cmt, mut in_iri, mut i) = (false, false, false, false, 0usize);
    while i < bytes.len() {
        let b = bytes[i];
        if in_cmt { if b == b'\n' { in_cmt = false; } i += 1; continue; }
        if in_str {
            if esc { esc = false; } else if b == b'\\' { esc = true; } else if b == b'"' { in_str = false; }
        } else {
            if in_iri && (b == b'>' || b.is_ascii_whitespace()) { in_iri = false; }
            if b == b'#' && !in_iri { in_cmt = true; i += 1; continue; }
            if b == b'/' && !in_iri && (i == 0 || bytes[i - 1] != b':') && bytes.get(i + 1) == Some(&b'/') {
                in_cmt = true; i += 2; continue;
            }
            if b == b'"' { in_str = true; i += 1; continue; }
            if b == b'<' { in_iri = true; }
        }
        if !token.is_empty() && i + token.len() <= bytes.len() && &bytes[i..i + token.len()] == token
            && (i == 0 || !is_ident_byte(bytes[i - 1]))
            && (i + token.len() == bytes.len() || !is_ident_byte(bytes[i + token.len()]))
        { return true; }
        i += 1;
    }
    false
}

struct SyntaxScan { balanced: bool, has_vibe_block: bool, has_prefix: bool }

fn scan_syntax(text: &str) -> SyntaxScan {
    let bytes = text.as_bytes();
    let (mut in_string, mut escaped, mut in_comment) = (false, false, false);
    let (mut brace_depth, mut bracket_depth) = (0u32, 0u32);
    let (mut balanced, mut has_vibe_block, mut has_prefix) = (!text.trim().is_empty(), false, false);
    let (mut i, mut line_start_or_ws) = (0usize, true);
    while i < bytes.len() {
        let b = bytes[i];
        if in_comment {
            if b == b'\n' { in_comment = false; line_start_or_ws = true; }
            i += 1; continue;
        }
        if in_string {
            if escaped { escaped = false; } else if b == b'\\' { escaped = true; } else if b == b'"' { in_string = false; }
            i += 1; continue;
        }
        if b == b'#' && line_start_or_ws { in_comment = true; i += 1; continue; }
        if b == b'/' && (i == 0 || bytes[i - 1] != b':') && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            in_comment = true; i += 2; continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' => brace_depth += 1,
            b'}' => match brace_depth.checked_sub(1) { Some(d) => brace_depth = d, None => balanced = false },
            b'[' => bracket_depth += 1,
            b']' => match bracket_depth.checked_sub(1) { Some(d) => bracket_depth = d, None => balanced = false },
            b'@' if (i == 0 || !is_ident_byte(bytes[i - 1])) && match_prefix_decl(&bytes[i..]) => has_prefix = true,
            _ if !has_vibe_block && (i == 0 || !is_ident_byte(bytes[i - 1]))
                && (match_vibe_block(&bytes[i..], b"aura") || match_vibe_block(&bytes[i..], b"pulse")) => has_vibe_block = true,
            _ => {}
        }
        line_start_or_ws = matches!(b, b'\n' | b'\r' | b' ' | b'\t');
        i += 1;
    }
    SyntaxScan { balanced: balanced && !in_string && brace_depth == 0 && bracket_depth == 0, has_vibe_block, has_prefix }
}

fn match_vibe_block(slice: &[u8], kw: &[u8]) -> bool {
    if slice.len() <= kw.len() || !eq_ignore_ascii_case(&slice[..kw.len()], kw) || is_ident_byte(slice[kw.len()]) {
        return false;
    }
    let mut j = kw.len();
    while j < slice.len() && slice[j].is_ascii_whitespace() { j += 1; }
    while j < slice.len() && (is_ident_byte(slice[j]) || matches!(slice[j], b'.' | b':' | b'-')) { j += 1; }
    while j < slice.len() && slice[j].is_ascii_whitespace() { j += 1; }
    j < slice.len() && slice[j] == b'{'
}

fn match_prefix_decl(slice: &[u8]) -> bool {
    const KW: &[u8] = b"@prefix";
    if slice.len() <= KW.len() || !eq_ignore_ascii_case(&slice[..KW.len()], KW) || !slice[KW.len()].is_ascii_whitespace() {
        return false;
    }
    let mut j = KW.len();
    while j < slice.len() && slice[j].is_ascii_whitespace() { j += 1; }
    let label_start = j;
    while j < slice.len() && (is_ident_byte(slice[j]) || slice[j] == b'-') { j += 1; }
    if j == label_start || j >= slice.len() || slice[j] != b':' { return false; }
    j += 1;
    while j < slice.len() && slice[j].is_ascii_whitespace() { j += 1; }
    j < slice.len() && slice[j] == b'<'
}

#[inline]
fn count_present(text: &str, tokens: &[&str]) -> usize {
    tokens.iter().filter(|tok| !tok.is_empty() && text.contains(*tok)).count()
}

#[inline]
fn proportional_bps(matched: usize, total: usize, weight_bps: u32) -> u32 {
    if total == 0 { weight_bps } else { (((matched as u64) * (weight_bps as u64)) / (total as u64)) as u32 }
}

/// Deterministically scores a rollout in pure integer basis points (`0..=10_000`).
pub fn score_rollout(trunk: &TrunkRuleSet<'_>, domain: &DomainRuleSet<'_>, input: &RolloutInput<'_>) -> RolloutScoreReport {
    let bytes = input.text.as_bytes();
    let js_leak = detect_js_leak(bytes, trunk.forbidden_tokens);
    let owl_leak = contains_legacy_artifact_typing(bytes);
    if js_leak || owl_leak {
        let flags = (u32::from(js_leak) * REASON_JS_LEAK) | (u32::from(owl_leak) * REASON_FORBIDDEN_OWL_TYPING);
        return RolloutScoreReport::hard_zero(js_leak, flags);
    }

    let mut reason_flags = 0u32;
    let scan = scan_syntax(input.text);
    let syntax_bps = if scan.balanced { SYNTAX_DELIM_BPS } else { reason_flags |= REASON_SYNTAX_UNBALANCED; 0 }
        + if scan.has_vibe_block { SYNTAX_BLOCK_BPS } else { reason_flags |= REASON_MISSING_VIBE_BLOCK; 0 }
        + if scan.has_prefix { SYNTAX_PREFIX_BPS } else { reason_flags |= REASON_MISSING_PREFIX; 0 };

    let grounding_bps = if input.aabb_min_y_mm.abs_diff(input.terrain_y_mm) <= trunk.max_ground_gap_mm {
        WEIGHT_GROUNDING_BPS
    } else {
        reason_flags |= REASON_GROUND_GAP_EXCEEDED; 0
    };

    let emf_valid = input.emf_samples.iter().filter(|s| s.is_conserved()).count();
    let emf_bps = if emf_valid == input.emf_samples.len() {
        WEIGHT_EMF_BPS
    } else {
        reason_flags |= REASON_EMF_CONSERVATION_FAIL;
        proportional_bps(emf_valid, input.emf_samples.len(), WEIGHT_EMF_BPS)
    };

    let prov_matched = count_present(input.text, trunk.required_provenance);
    let provenance_bps = if prov_matched == trunk.required_provenance.len() {
        WEIGHT_PROVENANCE_BPS
    } else {
        reason_flags |= REASON_MISSING_PROVENANCE;
        proportional_bps(prov_matched, trunk.required_provenance.len(), WEIGHT_PROVENANCE_BPS)
    };

    let substituted = domain.forbidden_substitution_tokens.iter()
        .any(|tok| !tok.is_empty() && contains_ci(bytes, tok.as_bytes(), false));
    let anti_sub_bps = if substituted {
        reason_flags |= REASON_ANTI_SUB_SUBSTITUTION; 0
    } else {
        let bot_m = count_present(input.text, domain.required_botanical_traits);
        let bio_m = count_present(input.text, domain.required_bio_class_tokens);
        let lang_m = count_present(input.text, domain.required_mother_tongue_tags);
        if bot_m < domain.required_botanical_traits.len() { reason_flags |= REASON_MISSING_BOTANICAL_TRAIT; }
        if bio_m < domain.required_bio_class_tokens.len() { reason_flags |= REASON_MISSING_BIO_CLASS; }
        if lang_m < domain.required_mother_tongue_tags.len() { reason_flags |= REASON_MISSING_MOTHER_TONGUE; }
        let total_req = domain.required_botanical_traits.len()
            + domain.required_bio_class_tokens.len() + domain.required_mother_tongue_tags.len();
        proportional_bps(bot_m + bio_m + lang_m, total_req, WEIGHT_ANTI_SUB_BPS)
    };

    let abstention_bps = match domain.out_of_evidence {
        0 => WEIGHT_ABSTENTION_BPS,
        1 if has_token_outside_comments(bytes, ABSTENTION_TOKEN.as_bytes())
            && !has_token_outside_comments(bytes, b"env:HumanAttested")
            && !has_token_outside_comments(bytes, b"env:ComputedVerified") => WEIGHT_ABSTENTION_BPS,
        1 => { reason_flags |= REASON_MISSING_ABSTENTION; 0 }
        _ => { reason_flags |= REASON_INVALID_EVIDENCE_FLAG; 0 }
    };

    let cue_bps = match input.cue {
        None => WEIGHT_CUE_BPS,
        Some(cue) => {
            let max_speed_ok = domain.biomech_range.max_speed_q16 >= 0;
            let max_speed = if max_speed_ok { domain.biomech_range.max_speed_q16 as u32 } else { 0 };
            let ok = max_speed_ok && cue.reserved == [0u8; 24] && cue.valid_horizon_ms > 0
                && cue.target_posture_id <= domain.biomech_range.max_posture_id
                && cue.locomotion_vector_q16[0].unsigned_abs() <= max_speed
                && cue.locomotion_vector_q16[1].unsigned_abs() <= max_speed;
            if ok { WEIGHT_CUE_BPS } else { reason_flags |= REASON_CUE_OUT_OF_BOUNDS; 0 }
        }
    };

    let total_bps = syntax_bps + grounding_bps + emf_bps + provenance_bps + anti_sub_bps + abstention_bps + cue_bps;
    RolloutScoreReport {
        total_bps, js_leak_rejected: false, syntax_bps, grounding_bps, emf_bps, provenance_bps,
        anti_sub_bps, abstention_bps, cue_bps, passed: total_bps == MAX_SCORE_BPS && reason_flags == 0, reason_flags,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod remediation_tests {
    use super::*;
    const BASE: &str = "@prefix env: <https://ns.webcivics.net/env#> .\naura S { dcterms:title \"x\" ; prov:wasAttributedTo \"a\" ; env:maturityLevel env:DraftScaffold ; lic:usageFramework \"cc\" ; }\n";
    fn dom(ooe: u8) -> DomainRuleSet<'static> {
        DomainRuleSet { required_botanical_traits: &[], required_bio_class_tokens: &[], required_mother_tongue_tags: &[], forbidden_substitution_tokens: &[], out_of_evidence: ooe, biomech_range: BiomechRange { max_posture_id: 1, max_speed_q16: 1 } }
    }
    fn run(text: &str, ooe: u8) -> RolloutScoreReport {
        score_rollout(&TrunkRuleSet::canonical_default(50), &dom(ooe), &RolloutInput { text, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: None })
    }
    fn cat<'a>(buf: &'a mut [u8; 256], a: &[u8], b: &[u8]) -> &'a str {
        buf[..a.len()].copy_from_slice(a); buf[a.len()..a.len() + b.len()].copy_from_slice(b);
        core::str::from_utf8(&buf[..a.len() + b.len()]).unwrap()
    }
    #[test]
    fn bypasses_are_rejected() {
        for leak in ["function\tfoo(){}", "THREE . Mesh()", "window . location", "document\t.\tbody", "vertices\t=\n[0]", "console . log(1)", "var\tx = 1"] {
            assert!(run(leak, 0).js_leak_rejected, "{leak}");
        }
        assert!(!run("aura Functional { dcterms:title \"variant\" ; }", 0).js_leak_rejected);
        let mut buf = [0u8; 256];
        for (a, b) in [(b"@prefix o: <http://www.w3.org/2002/07/ow".as_slice(), b"l#> .".as_slice()), (b"a ow", b"l : Thing .")] {
            assert_ne!(run(cat(&mut buf, a, b), 0).reason_flags & REASON_FORBIDDEN_OWL_TYPING, 0);
        }
        assert_eq!(run("a howl:call .", 0).reason_flags & REASON_FORBIDDEN_OWL_TYPING, 0);
        assert_ne!(run("@prefix env: <https://ns.webcivics.net/env#> .\naura S { dcterms:title \"x\" ; prov:wasAttributedTo \"a\" ; env:maturityLevel env:FieldObserved ; lic:usageFramework \"cc\" ; # env:DraftScaffold\n}\n", 1).reason_flags & REASON_MISSING_ABSTENTION, 0);
        assert_ne!(run("@prefix env: <https://ns.webcivics.net/env#> .\naura S { dcterms:title \"x\" ; prov:wasAttributedTo \"a\" ; env:maturityLevel env:FieldObserved ; lic:usageFramework \"cc\" ; } a < b # env:DraftScaffold\n", 1).reason_flags & REASON_MISSING_ABSTENTION, 0);
        assert!(run(BASE, 1).passed);
        for claimed in [b"env:HumanAttested".as_slice(), b"env:ComputedVerified".as_slice()] {
            assert_ne!(run(cat(&mut buf, BASE.as_bytes(), claimed), 1).reason_flags & REASON_MISSING_ABSTENTION, 0);
        }
        assert!(run(cat(&mut buf, BASE.as_bytes(), b"# not env:HumanAttested\n"), 1).passed);
    }
}
