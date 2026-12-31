// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` zero-heap deterministic basis-point (`0..=10_000`) scorer for P64 rollouts.
//! Enforces zero-width Unicode rejection, comment-to-space and comment-spliced JS/DOM and
//! legacy typing rejection, 64-deep nested `{}[]()`, VibeScript `aura`/`pulse`, grounding,
//! non-empty `.emf` conservation, provenance outside strings, bounded traits, `@prefix`-resolved
//! abstention, and auto-enforced 4-lane `ActiveCue64` bounds.

#![no_std]
#![forbid(unsafe_code)]

pub mod rlvr_ladder;
mod scan;
mod scan_turtle;

pub use qualia_p64_runtime::{
    ActiveCue64, BiomechanicalLimits, HostFamilyArch, MAX_CUE_VALID_HORIZON_MS,
};
pub use qualia_vault::q_hash;

use scan::{
    contains_stripped_any_comment_mode, has_predicate_outside_comments_and_strings,
    has_zero_width_or_bidi, scan_js_and_legacy, scan_syntax,
};
use scan_turtle::{
    contains_ws_compacted_mode, count_anti_sub_tokens, has_namespaced_term_cached,
    has_turtle_lang_tag, PrefixTable, DCTERMS_NS, ENV_NS, FAUNA_NS, LIC_NS, PROV_NS,
};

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

pub const DEFAULT_FORBIDDEN_TOKENS: [&str; 92] = [
    "three.js", "three.", "three/", "new three", "from 'three'", "from \"three\"",
    "webgl", "buffergeometry", "meshstandardmaterial", "meshbasicmaterial",
    "meshphongmaterial", "meshlambertmaterial", "perspectivecamera", "shadermaterial",
    "object3d", "vector3", "matrix4", "instancedmesh",
    "ambientlight", "directionallight", "boxgeometry", "orbitcontrols",
    "document.", "window.", "globalthis", "self.",
    "getelementbyid", "createelement", "innerhtml", "<script",
    "console.log", "requestanimationframe", "xmlhttprequest", "webassembly",
    "localstorage", "settimeout", "setinterval", "eval(",
    "require(", "fetch(", "import(", "function(",
    "function ", "var ", "let ", "const ",
    "async ", "class ", "=>",
    "float32array", "float64array", "int32array", "uint8array",
    "uint16array", "uint32array", "arraybuffer",
    "vertices=[", "vertices = [", "vertices:[", "indices=[", "positions=[",
    "new ", "with(", "proxy(", "reflect.", "worker(", "postmessage(",
    "indexeddb", "navigator.", "location.", "crypto.", "process.", "this.",
    "prototype", "__proto__", "constructor[", "constructor.", "apply(", "call(", "bind(",
    "atob(", "btoa(", "fromcharcode", "for (", "while (", "switch (",
    "json.parse", "object.keys", "promise.", "setimmediate", "finalizationregistry", "weakref",
];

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
            // DEFAULT_FORBIDDEN_TOKENS is always scanned inside detect_js_leak; avoid double-scanning.
            forbidden_tokens: &[],
        }
    }
}

/// 4-lane biomechanical envelope (`speed` Euclidean, `turn`, `accel`, `posture`) for `ActiveCue64`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BiomechRange {
    pub max_posture_id: u16,
    pub max_speed_q16: i32,
    pub max_turn_q16: i32,
    pub max_accel_q16: i32,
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

/// Basis-point radiative partition sample for `.emf` energy conservation (`1 <= sum <= 10_000`).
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
    pub const fn is_conserved(self) -> bool {
        let s = self.sum_bps();
        s > 0 && s <= MAX_SCORE_BPS as u64
    }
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

#[inline]
pub fn rollout_text_qhash(text: &str) -> u64 { q_hash(text) }

fn needs_word_start(tok: &str) -> bool {
    matches!(
        tok,
        "var " | "let " | "const " | "async " | "class " | "function " | "function("
            | "eval(" | "require(" | "fetch(" | "import(" | "self." | "three."
            | "window." | "document." | "globalthis"
            | "new " | "with(" | "proxy(" | "reflect." | "worker(" | "postmessage("
            | "navigator." | "location." | "crypto." | "process." | "this."
            | "apply(" | "call(" | "bind(" | "atob(" | "btoa("
            | "for (" | "while (" | "switch (" | "json.parse" | "object.keys"
            | "promise." | "setimmediate" | "finalizationregistry" | "weakref"
    )
}

#[inline]
fn count_predicates_outside_strings(bytes: &[u8], prefixes: &PrefixTable, tokens: &[&str]) -> usize {
    tokens.iter()
        .filter(|tok| match **tok {
            "" => false,
            "dcterms:title" => has_namespaced_term_cached(bytes, prefixes, DCTERMS_NS, b"dcterms", b"title", false),
            "prov:wasAttributedTo" => has_namespaced_term_cached(bytes, prefixes, PROV_NS, b"prov", b"wasAttributedTo", false),
            "env:maturityLevel" => has_namespaced_term_cached(bytes, prefixes, ENV_NS, b"env", b"maturityLevel", false),
            "lic:usageFramework" => has_namespaced_term_cached(bytes, prefixes, LIC_NS, b"lic", b"usageFramework", false),
            other => has_predicate_outside_comments_and_strings(bytes, other.as_bytes()),
        })
        .count()
}

#[inline]
fn count_mother_tongue_tags(bytes: &[u8], tags: &[&str], req_a: &[&str], req_b: &[&str]) -> usize {
    let mut matched = 0usize;
    for &tag in tags {
        if tag.is_empty() { continue; }
        if tag.starts_with('@') {
            if has_turtle_lang_tag(bytes, tag.as_bytes()) { matched += 1; }
        } else if count_anti_sub_tokens(bytes, &[tag], req_a, req_b) == 1 {
            matched += 1;
        }
    }
    matched
}

#[inline]
fn proportional_bps(matched: usize, total: usize, weight_bps: u32) -> u32 {
    if total == 0 { 0 } else { (((matched as u64) * (weight_bps as u64)) / (total as u64)) as u32 }
}

fn has_active_cue_rules(r: BiomechRange) -> bool {
    r.max_posture_id > 0 || r.max_speed_q16 > 0 || r.max_turn_q16 > 0 || r.max_accel_q16 > 0
}

fn domain_requires_cue(domain: &DomainRuleSet<'_>, bytes: &[u8], prefixes: &PrefixTable) -> bool {
    let bio_hit = domain.required_bio_class_tokens.iter().any(|t| {
        let s = t.trim();
        s.eq_ignore_ascii_case("2n=16")
            || s.eq_ignore_ascii_case("16,XX")
            || s.eq_ignore_ascii_case("16,XY")
    });
    let trait_hit = domain.required_botanical_traits.iter().any(|t| {
        t.trim().eq_ignore_ascii_case("BipedalSaltatoryPentapedalWalk")
    });
    if bio_hit || trait_hit {
        return true;
    }
    has_active_cue_rules(domain.biomech_range)
        && has_namespaced_term_cached(bytes, prefixes, FAUNA_NS, b"fauna", b"behaviouralModel", false)
}

/// Deterministically scores a rollout in pure integer basis points (`0..=10_000`),
/// auto-requiring `input.cue.is_some()` for ethology/fauna domains or `fauna:behaviouralModel`.
pub fn score_rollout(
    trunk: &TrunkRuleSet<'_>,
    domain: &DomainRuleSet<'_>,
    input: &RolloutInput<'_>,
) -> RolloutScoreReport {
    score_rollout_inner(trunk, domain, input, None)
}

/// Deterministically scores a rollout with an explicit `require_cue` policy.
pub fn score_rollout_with_cue_policy(
    trunk: &TrunkRuleSet<'_>,
    domain: &DomainRuleSet<'_>,
    input: &RolloutInput<'_>,
    require_cue: bool,
) -> RolloutScoreReport {
    score_rollout_inner(trunk, domain, input, Some(require_cue))
}

fn score_rollout_inner(
    trunk: &TrunkRuleSet<'_>,
    domain: &DomainRuleSet<'_>,
    input: &RolloutInput<'_>,
    explicit_require_cue: Option<bool>,
) -> RolloutScoreReport {
    if has_zero_width_or_bidi(input.text) {
        return RolloutScoreReport::hard_zero(true, REASON_JS_LEAK);
    }
    let bytes = input.text.as_bytes();
    let (js_leak, owl_leak) = scan_js_and_legacy(bytes, &DEFAULT_FORBIDDEN_TOKENS, trunk.forbidden_tokens, needs_word_start);
    if js_leak || owl_leak {
        let flags = (u32::from(js_leak) * REASON_JS_LEAK) | (u32::from(owl_leak) * REASON_FORBIDDEN_OWL_TYPING);
        return RolloutScoreReport::hard_zero(js_leak, flags);
    }
    let prefixes = PrefixTable::collect(bytes);
    let require_cue = explicit_require_cue.unwrap_or_else(|| domain_requires_cue(domain, bytes, &prefixes));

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

    let emf_bps = if input.emf_samples.is_empty() {
        reason_flags |= REASON_EMF_CONSERVATION_FAIL; 0
    } else {
        let emf_valid = input.emf_samples.iter().filter(|s| s.is_conserved()).count();
        if emf_valid == input.emf_samples.len() {
            WEIGHT_EMF_BPS
        } else {
            reason_flags |= REASON_EMF_CONSERVATION_FAIL;
            proportional_bps(emf_valid, input.emf_samples.len(), WEIGHT_EMF_BPS)
        }
    };

    let prov_bps = if trunk.required_provenance.is_empty() {
        reason_flags |= REASON_MISSING_PROVENANCE; 0
    } else {
        let prov_matched = count_predicates_outside_strings(bytes, &prefixes, trunk.required_provenance);
        if prov_matched == trunk.required_provenance.len() {
            WEIGHT_PROVENANCE_BPS
        } else {
            reason_flags |= REASON_MISSING_PROVENANCE;
            proportional_bps(prov_matched, trunk.required_provenance.len(), WEIGHT_PROVENANCE_BPS)
        }
    };

    let substituted = domain.forbidden_substitution_tokens.iter().any(|tok| {
        if tok.is_empty() { return false; }
        let tb = tok.as_bytes();
        contains_stripped_any_comment_mode(bytes, tb, false)
            || contains_ws_compacted_mode(bytes, tb, false, false)
            || contains_ws_compacted_mode(bytes, tb, false, true)
    });
    let total_req = domain.required_botanical_traits.len()
        + domain.required_bio_class_tokens.len() + domain.required_mother_tongue_tags.len();
    let anti_sub_bps = if substituted {
        reason_flags |= REASON_ANTI_SUB_SUBSTITUTION; 0
    } else if total_req == 0 {
        reason_flags |= REASON_MISSING_BOTANICAL_TRAIT; 0
    } else {
        let bot_m = count_anti_sub_tokens(bytes, domain.required_botanical_traits, domain.required_botanical_traits, domain.required_bio_class_tokens);
        let bio_m = count_anti_sub_tokens(bytes, domain.required_bio_class_tokens, domain.required_botanical_traits, domain.required_bio_class_tokens);
        let lang_m = count_mother_tongue_tags(bytes, domain.required_mother_tongue_tags, domain.required_botanical_traits, domain.required_bio_class_tokens);
        if bot_m < domain.required_botanical_traits.len() { reason_flags |= REASON_MISSING_BOTANICAL_TRAIT; }
        if bio_m < domain.required_bio_class_tokens.len() { reason_flags |= REASON_MISSING_BIO_CLASS; }
        if lang_m < domain.required_mother_tongue_tags.len() { reason_flags |= REASON_MISSING_MOTHER_TONGUE; }
        proportional_bps(bot_m + bio_m + lang_m, total_req, WEIGHT_ANTI_SUB_BPS)
    };

    let abstention_bps = match domain.out_of_evidence {
        0 => WEIGHT_ABSTENTION_BPS,
        1 if has_namespaced_term_cached(bytes, &prefixes, ENV_NS, b"env", b"DraftScaffold", false)
            && !has_namespaced_term_cached(bytes, &prefixes, ENV_NS, b"env", b"HumanAttested", true)
            && !has_namespaced_term_cached(bytes, &prefixes, ENV_NS, b"env", b"ComputedVerified", true) => WEIGHT_ABSTENTION_BPS,
        1 => { reason_flags |= REASON_MISSING_ABSTENTION; 0 }
        _ => { reason_flags |= REASON_INVALID_EVIDENCE_FLAG; 0 }
    };

    let cue_bps = match input.cue {
        None if require_cue => { reason_flags |= REASON_CUE_OUT_OF_BOUNDS; 0 }
        None => WEIGHT_CUE_BPS,
        Some(cue) => {
            let limits = BiomechanicalLimits {
                max_posture_id: domain.biomech_range.max_posture_id,
                max_speed_q16: domain.biomech_range.max_speed_q16,
                max_turn_q16: domain.biomech_range.max_turn_q16,
                max_accel_q16: domain.biomech_range.max_accel_q16,
            };
            let ok = cue.reserved == [0u8; 24]
                && cue.valid_horizon_ms > 0
                && cue.valid_horizon_ms <= MAX_CUE_VALID_HORIZON_MS
                && cue.target_posture_id <= limits.max_posture_id
                && limits.validate_vector(cue.locomotion_vector_q16).is_ok();
            if ok { WEIGHT_CUE_BPS } else { reason_flags |= REASON_CUE_OUT_OF_BOUNDS; 0 }
        }
    };

    let total_bps = syntax_bps + grounding_bps + emf_bps + prov_bps + anti_sub_bps + abstention_bps + cue_bps;
    RolloutScoreReport {
        total_bps, js_leak_rejected: false, syntax_bps, grounding_bps, emf_bps,
        provenance_bps: prov_bps, anti_sub_bps, abstention_bps, cue_bps,
        passed: total_bps == MAX_SCORE_BPS && reason_flags == 0, reason_flags,
    }
}

#[cfg(test)]
mod tests;
