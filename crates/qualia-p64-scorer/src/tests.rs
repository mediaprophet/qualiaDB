// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

#![forbid(unsafe_code)]

extern crate std;

use super::*;
use std::time::Instant;

const CLEAN_ALPINE_ROLLOUT: &str = "\
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix env: <https://ns.webcivics.net/qualia/environment#> .
@prefix lic: <https://ns.webcivics.net/license#> .

aura AlpineRidgeClearing : env:MultiPhysicsEnvironment {
    dcterms:title \"Alpine Ridge Clearing\"@en-AU ;
    prov:wasAttributedTo <qualia://steward/alpine-guild> ;
    env:maturityLevel env:ComputedVerified ;
    lic:usageFramework <https://github.com/mediaprophet/license> ;
    env:tint #2a4f3c ;
    env:accent #abc ;
    env:floraTraits [
        env:canopy \"PendulousFalcateLanceolate\" ;
        env:leafOptics \"DoubleSidedAlphaCutoutTranslucency\" ;
        env:bark \"SmoothRibboningMottled\" ;
        env:finish \"GlaucousFinish\" ;
    ] ;
    env:bioClass \"2n=22\" ;
    env:languageTag \"@en-AU\" ;
}
pulse GustFront -> AlpineRidgeClearing {
    on env:WindVectorSample(azimuth_deg: 265, speed_ms: 6) {
        direct AlpineRidgeClearing.cohort(\"branch\") -> sway(phase: 1) ;
    }
}
";

const CLEAN_BOTANICAL_TRAITS: [&str; 4] = [
    "PendulousFalcateLanceolate",
    "DoubleSidedAlphaCutoutTranslucency",
    "SmoothRibboningMottled",
    "GlaucousFinish",
];
const CLEAN_BIO_CLASSES: [&str; 1] = ["2n=22"];
const CLEAN_LANG_TAGS: [&str; 1] = ["@en-AU"];
const CONIFER_SUBS: [&str; 3] = ["Pinaceae", "Pinus", "Conifer"];
const CLEAN_EMF: [EmfSampleBps; 2] = [
    EmfSampleBps { albedo_bps: 3_200, absorptivity_bps: 5_100, transmissivity_bps: 1_700 },
    EmfSampleBps { albedo_bps: 2_500, absorptivity_bps: 6_000, transmissivity_bps: 1_000 },
];

fn alpine_domain(out_of_evidence: u8) -> DomainRuleSet<'static> {
    DomainRuleSet {
        required_botanical_traits: &CLEAN_BOTANICAL_TRAITS,
        required_bio_class_tokens: &CLEAN_BIO_CLASSES,
        required_mother_tongue_tags: &CLEAN_LANG_TAGS,
        forbidden_substitution_tokens: &CONIFER_SUBS,
        out_of_evidence,
        biomech_range: BiomechRange {
            max_posture_id: 7,
            max_speed_q16: 131_072,
            max_turn_q16: 65_536,
            max_accel_q16: 32_768,
        },
    }
}

#[test]
fn clean_alpine_ridge_clearing_scores_10000_bps() {
    let trunk = TrunkRuleSet::canonical_default(50);
    let domain = alpine_domain(0);
    let cue = ActiveCue64 {
        source_entity_id: 7, valid_horizon_ms: 4_000, target_posture_id: 3, cue_flags: 1,
        acoustic_call_uri_hash: q_hash("qualia://call/forage"),
        locomotion_vector_q16: [65_536, -32_768, 8_192, 4_096], reserved: [0; 24],
    };
    let report = score_rollout(&trunk, &domain, &RolloutInput {
        text: CLEAN_ALPINE_ROLLOUT, aabb_min_y_mm: 1_012, terrain_y_mm: 1_000,
        emf_samples: &CLEAN_EMF, cue: Some(&cue),
    });
    assert!(report.passed && !report.js_leak_rejected && report.total_bps == MAX_SCORE_BPS && report.reason_flags == 0);
}

#[test]
fn comment_stripping_splicing_zero_width_and_delimiter_stack() {
    let trunk = TrunkRuleSet::canonical_default(50);
    let domain = alpine_domain(0);
    let color_line = "\
@prefix env: <https://ns.webcivics.net/qualia/environment#> .
aura S : env:X {
    dcterms:title \"x\"@en-AU ;
    prov:wasAttributedTo <qualia://steward/a> ;
    env:maturityLevel env:DraftScaffold ;
    lic:usageFramework <https://github.com/mediaprophet/license> ;
    env:c #ff00aa ;
    env:canopy \"PendulousFalcateLanceolate\" ;
    env:leafOptics \"DoubleSidedAlphaCutoutTranslucency\" ;
    env:bark \"SmoothRibboningMottled\" ;
    env:finish \"GlaucousFinish\" ;
    env:bioClass \"2n=22\" ;
    env:tag \"@en-AU\" ;
    env:ref <https://example.org/item(1)> ;
}
";
    let ok = score_rollout(&trunk, &domain, &RolloutInput {
        text: color_line, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None,
    });
    assert!(ok.passed && ok.total_bps == MAX_SCORE_BPS);

    // JS tokens inside // and /* */ comments are stripped (no false hard-zero).
    let commented_js = std::format!("// THREE.Mesh WebGLRenderer\n/* window.document. */\n{CLEAN_ALPINE_ROLLOUT}");
    let ok_cmt = score_rollout(&trunk, &domain, &RolloutInput {
        text: &commented_js, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None,
    });
    assert!(ok_cmt.passed && !ok_cmt.js_leak_rejected);

    // Comment-spliced JS, legacy typing, IRI, and conifer substitution MUST all fail.
    for split_js in ["THR/*x*/EE.Mesh();", "ev/*x*/al(1)", "win/*x*/dow.open()", "ver/*x*/tices : [1,2]"] {
        let txt = std::format!("{CLEAN_ALPINE_ROLLOUT}\n{split_js}");
        let r = score_rollout(&trunk, &domain, &RolloutInput { text: &txt, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
        assert!(r.js_leak_rejected && r.total_bps == 0, "missed {split_js}");
    }
    for split_owl in [
        ["ow/*x*/l", ":Thing"].concat(),
        ["ow", "l:/*x*/Class"].concat(),
        ["/2002/07/ow", "l/*x*/#"].concat(),
    ] {
        let txt = std::format!("{CLEAN_ALPINE_ROLLOUT}\nenv:bad a {split_owl} .");
        let r = score_rollout(&trunk, &domain, &RolloutInput { text: &txt, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
        assert!(!r.js_leak_rejected && r.total_bps == 0 && (r.reason_flags & REASON_FORBIDDEN_OWL_TYPING) != 0, "missed {split_owl}");
    }
    let split_sub = std::format!("{CLEAN_ALPINE_ROLLOUT}\nenv:t Pin/*x*/us .");
    let r_sub = score_rollout(&trunk, &domain, &RolloutInput { text: &split_sub, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!r_sub.passed && (r_sub.reason_flags & REASON_ANTI_SUB_SUBSTITUTION) != 0);

    // Zero-width / bidi Unicode characters hard-zero.
    for ch in ['\u{200B}', '\u{202E}', '\u{2060}', '\u{FEFF}', '\u{00AD}'] {
        let txt = std::format!("{CLEAN_ALPINE_ROLLOUT}{ch}");
        let r = score_rollout(&trunk, &domain, &RolloutInput { text: &txt, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
        assert!(r.js_leak_rejected && r.total_bps == 0 && (r.reason_flags & REASON_JS_LEAK) != 0);
    }

    // Crossed delimiters `([)]` and incomplete `@prefix` fail syntax.
    let crossed = std::format!("{CLEAN_ALPINE_ROLLOUT}\nenv:x ([)] .");
    let r_cross = score_rollout(&trunk, &domain, &RolloutInput { text: &crossed, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!r_cross.passed && (r_cross.reason_flags & REASON_SYNTAX_UNBALANCED) != 0);

    for bad_prefix in [
        "@prefix env: <https://ns.webcivics.net/qualia/environment#>\naura A { dcterms:title \"x\" ; prov:wasAttributedTo <a> ; env:maturityLevel env:DraftScaffold ; lic:usageFramework <b> ; }",
        "@prefix env: <> .\naura A { dcterms:title \"x\" ; prov:wasAttributedTo <a> ; env:maturityLevel env:DraftScaffold ; lic:usageFramework <b> ; }",
        "@prefix env: <https://ns.webcivics.net/qualia/environment# .\naura A { dcterms:title \"x\" ; prov:wasAttributedTo <a> ; env:maturityLevel env:DraftScaffold ; lic:usageFramework <b> ; }",
    ] {
        let r_pre = score_rollout(&trunk, &domain, &RolloutInput { text: bad_prefix, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
        assert!((r_pre.reason_flags & REASON_MISSING_PREFIX) != 0, "accepted bad prefix: {bad_prefix}");
    }
}

#[test]
fn provenance_string_stuffing_and_strict_token_boundaries() {
    let trunk = TrunkRuleSet::canonical_default(50);
    let domain = alpine_domain(0);

    // Provenance predicates inside quoted strings or triple-quoted strings MUST NOT score.
    let stuffed = "\
@prefix env: <https://ns.webcivics.net/qualia/environment#> .
aura Stuffed {
    env:note \"dcterms:title prov:wasAttributedTo env:maturityLevel lic:usageFramework\" ;
    env:long \"\"\"dcterms:title prov:wasAttributedTo env:maturityLevel lic:usageFramework\"\"\" ;
    env:canopy \"PendulousFalcateLanceolate\" ;
    env:leafOptics \"DoubleSidedAlphaCutoutTranslucency\" ;
    env:bark \"SmoothRibboningMottled\" ;
    env:finish \"GlaucousFinish\" ;
    env:bioClass \"2n=22\" ;
    env:tag \"@en-AU\" ;
}
";
    let r_stuff = score_rollout(&trunk, &domain, &RolloutInput { text: stuffed, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!r_stuff.passed && r_stuff.provenance_bps == 0 && (r_stuff.reason_flags & REASON_MISSING_PROVENANCE) != 0);

    // Strict token boundaries reject partial/extended spoofs.
    let spoof = CLEAN_ALPINE_ROLLOUT
        .replace("2n=22", "2n=220")
        .replace("@en-AU", "@en-AU-fake")
        .replace("PendulousFalcateLanceolate", "notPendulousFalcateLanceolate");
    let r_spoof = score_rollout(&trunk, &domain, &RolloutInput { text: &spoof, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!r_spoof.passed);
    assert!((r_spoof.reason_flags & REASON_MISSING_BIO_CLASS) != 0);
    assert!((r_spoof.reason_flags & REASON_MISSING_MOTHER_TONGUE) != 0);
    assert!((r_spoof.reason_flags & REASON_MISSING_BOTANICAL_TRAIT) != 0);
}

#[test]
fn expanded_js_tokens_legacy_typing_and_non_empty_emf_traits() {
    let trunk = TrunkRuleSet::canonical_default(50);
    let domain = alpine_domain(0);
    for leak in [
        "const m = new THREE.Mesh();", "let x = 1;", "async function f(){}", "class Foo {}",
        "new Object3D()", "new Vector3()", "new InstancedMesh()", "new OrbitControls()",
        "new Float64Array(4)", "new Int32Array(4)", "new Uint8Array(4)", "new ArrayBuffer(8)",
        "globalThis.x", "self.postMessage(1)", "require('fs')", "fetch('x')", "import('y')",
        "new XMLHttpRequest()", "WebAssembly.instantiate()", "localStorage.getItem('k')",
        "setTimeout(f,1)", "setInterval(f,1)", "cb => cb", "vertices:[0,1]",
    ] {
        let text = std::format!("{CLEAN_ALPINE_ROLLOUT}\n{leak}");
        let r = score_rollout(&trunk, &domain, &RolloutInput { text: &text, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
        assert!(r.js_leak_rejected && r.total_bps == 0, "missed {leak}");
    }
    let r_no_emf = score_rollout(&trunk, &domain, &RolloutInput { text: CLEAN_ALPINE_ROLLOUT, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: None });
    assert!(!r_no_emf.passed && r_no_emf.emf_bps == 0 && (r_no_emf.reason_flags & REASON_EMF_CONSERVATION_FAIL) != 0);

    let empty_dom = DomainRuleSet { required_botanical_traits: &[], required_bio_class_tokens: &[], required_mother_tongue_tags: &[], ..domain };
    let r_no_traits = score_rollout(&trunk, &empty_dom, &RolloutInput { text: CLEAN_ALPINE_ROLLOUT, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!r_no_traits.passed && r_no_traits.anti_sub_bps == 0 && (r_no_traits.reason_flags & REASON_MISSING_BOTANICAL_TRAIT) != 0);
}

#[test]
fn aliased_abstention_auto_cue_policy_and_cross_host_determinism() {
    let trunk = TrunkRuleSet::canonical_default(50);
    let ooe = alpine_domain(1);

    // Aliased @prefix e: resolves DraftScaffold, ComputedVerified, HumanAttested, and split comments.
    let aliased_draft = CLEAN_ALPINE_ROLLOUT
        .replace("@prefix env: <https://ns.webcivics.net/qualia/environment#> .", "@prefix e: <https://ns.webcivics.net/qualia/environment#> .")
        .replace("env:", "e:")
        .replace("e:ComputedVerified", "e:DraftScaffold");
    let ok_alias = score_rollout(&trunk, &ooe, &RolloutInput { text: &aliased_draft, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(ok_alias.passed && ok_alias.total_bps == MAX_SCORE_BPS);

    let aliased_split_human = std::format!("{aliased_draft}\ne:level e:Human/*x*/Attested .");
    let bad_alias = score_rollout(&trunk, &ooe, &RolloutInput { text: &aliased_split_human, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!bad_alias.passed && (bad_alias.reason_flags & REASON_MISSING_ABSTENTION) != 0);

    // Rebinding env: to an evil IRI must NOT satisfy DraftScaffold abstention.
    let rebound_env = CLEAN_ALPINE_ROLLOUT
        .replace("https://ns.webcivics.net/qualia/environment#", "https://evil.example/env#")
        .replace("env:ComputedVerified", "env:DraftScaffold");
    let bad_rebind = score_rollout(&trunk, &ooe, &RolloutInput { text: &rebound_env, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!bad_rebind.passed && (bad_rebind.reason_flags & REASON_MISSING_ABSTENTION) != 0);

    // Fauna domain (`2n=16` + `BipedalSaltatoryPentapedalWalk`) auto-requires cue.
    let roo_dom = DomainRuleSet {
        required_botanical_traits: &["BipedalSaltatoryPentapedalWalk"],
        required_bio_class_tokens: &["2n=16"],
        ..alpine_domain(0)
    };
    let roo_text = CLEAN_ALPINE_ROLLOUT
        .replace("2n=22", "2n=16")
        .replace("PendulousFalcateLanceolate", "BipedalSaltatoryPentapedalWalk");
    let missing_cue = score_rollout(&trunk, &roo_dom, &RolloutInput { text: &roo_text, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!missing_cue.passed && missing_cue.cue_bps == 0 && (missing_cue.reason_flags & REASON_CUE_OUT_OF_BOUNDS) != 0);

    // Explicit require_cue=true rejects None even on botanical domain; fauna:behaviouralModel triggers auto-cue.
    let explicit_req = score_rollout_with_cue_policy(&trunk, &alpine_domain(0), &RolloutInput { text: CLEAN_ALPINE_ROLLOUT, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None }, true);
    assert!(!explicit_req.passed && explicit_req.cue_bps == 0 && (explicit_req.reason_flags & REASON_CUE_OUT_OF_BOUNDS) != 0);

    let with_model = std::format!("{CLEAN_ALPINE_ROLLOUT}\nfauna:behaviouralModel <q42://cartridges/ethology/v1.hmc#p64> .");
    let missing_model_cue = score_rollout(&trunk, &alpine_domain(0), &RolloutInput { text: &with_model, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!missing_model_cue.passed && missing_model_cue.cue_bps == 0);

    let base_cue = ActiveCue64 {
        source_entity_id: 1, valid_horizon_ms: 4_000, target_posture_id: 2,
        cue_flags: 0, acoustic_call_uri_hash: 0, locomotion_vector_q16: [0, 0, 0, 0], reserved: [0; 24],
    };
    let mut ref_res: Option<(RolloutScoreReport, [u8; 32])> = None;
    for (arch, label) in [(HostFamilyArch::Qwen4HybridGdnMoe, "Qwen4"), (HostFamilyArch::Gemma4UnifiedMoe, "Gemma4")] {
        let text = std::format!("# host_arch={label} id={}\n{CLEAN_ALPINE_ROLLOUT}", arch.as_u8());
        let t0 = Instant::now();
        let rep = score_rollout(&trunk, &alpine_domain(0), &RolloutInput { text: &text, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: Some(&base_cue) });
        assert!(t0.elapsed().as_millis() < 20 && rep.passed && rep.total_bps == MAX_SCORE_BPS);
        let dig = rep.report_digest();
        if let Some((pr, pd)) = ref_res { assert_eq!((rep, dig), (pr, pd)); } else { ref_res = Some((rep, dig)); }
    }
}

#[test]
fn round2_qname_hash_unicode_stuffing_prefix_and_compaction_bypasses() {
    let trunk = TrunkRuleSet::canonical_default(50);
    let domain = alpine_domain(0);
    let ooe = alpine_domain(1);

    // MAJOR #1: spaced and contiguous JS declaration/label patterns must hard-zero; valid Turtle QNames pass.
    for js_lbl in [
        "{ f: function g() {} }", "lbl: let y = 2;", "{ k: class C {} }", "{ k: async f() {} }",
        "case 1: const z = 2;", "a: var x = 1;",
        "{ f:function g() {} }", "lbl:let y = 2;", "{ k:class C {} }", "{ k:async f() {} }",
        "case:const z = 2;", "a:var x = 1;", "a:new Foo()",
    ] {
        let txt = std::format!("{CLEAN_ALPINE_ROLLOUT}\n{js_lbl}");
        let r = score_rollout(&trunk, &domain, &RolloutInput { text: &txt, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
        assert!(r.js_leak_rejected && r.total_bps == 0, "missed {js_lbl}");
    }
    let valid_qname = std::format!("{CLEAN_ALPINE_ROLLOUT}\nenv:class \"Mammalia\" ;\nenv:class bio:Mammal ;\nenv:note \"renew platform without\" ;");
    assert!(score_rollout(&trunk, &domain, &RolloutInput { text: &valid_qname, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None }).passed);

    // MAJOR #2: `#` comment immediately after `"` or `>` strips to end-of-line (even hex-like).
    let hash_after_quote = "\
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix env: <https://ns.webcivics.net/qualia/environment#> .
@prefix lic: <https://ns.webcivics.net/license#> .
aura H : env:X {
    dcterms:title \"x\"# env:maturityLevel env:DraftScaffold ;
    prov:wasAttributedTo <did:a># GlaucousFinish ;
    lic:usageFramework <https://github.com/mediaprophet/license> ;
    env:canopy \"PendulousFalcateLanceolate\" ;
    env:leafOptics \"DoubleSidedAlphaCutoutTranslucency\" ;
    env:bark \"SmoothRibboningMottled\" ;
    env:bioClass \"2n=22\" ;
    env:tag \"x\"#abc ;
}";
    let r_hash = score_rollout(&trunk, &ooe, &RolloutInput { text: hash_after_quote, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!r_hash.passed && (r_hash.reason_flags & REASON_MISSING_PROVENANCE) != 0);
    assert!((r_hash.reason_flags & REASON_MISSING_ABSTENTION) != 0 && (r_hash.reason_flags & REASON_MISSING_BOTANICAL_TRAIT) != 0);

    // MAJOR #3: expanded invisible/format/tag/non-ASCII-whitespace chars hard-zero.
    for ch in ['\u{034F}', '\u{061C}', '\u{115F}', '\u{1160}', '\u{180E}', '\u{3164}', '\u{FE0F}', '\u{FFA0}', '\u{E0001}', '\u{00A0}', '\u{1680}', '\u{2000}', '\u{2028}', '\u{2029}', '\u{202F}', '\u{205F}', '\u{3000}'] {
        let txt = std::format!("{CLEAN_ALPINE_ROLLOUT}{ch}");
        let r = score_rollout(&trunk, &domain, &RolloutInput { text: &txt, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
        assert!(r.js_leak_rejected && r.total_bps == 0, "missed U+{:04X}", ch as u32);
    }

    // MAJOR #4: `@lang` must follow closing `"`; catch-all predicates and multi-token string stuffing rejected.
    let no_real_lang = CLEAN_ALPINE_ROLLOUT.replace("\"@en-AU ;", "\" ;").replace("\"Alpine Ridge Clearing\"@en-AU", "\"Alpine Ridge Clearing\"");
    let r_lang = score_rollout(&trunk, &domain, &RolloutInput { text: &no_real_lang, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!r_lang.passed && (r_lang.reason_flags & REASON_MISSING_MOTHER_TONGUE) != 0);
    let stuffed_traits = CLEAN_ALPINE_ROLLOUT
        .replace("env:canopy \"PendulousFalcateLanceolate\" ;", "env:canopy \"PendulousFalcateLanceolate GlaucousFinish\" ;")
        .replace("env:finish \"GlaucousFinish\" ;", "");
    assert!((score_rollout(&trunk, &domain, &RolloutInput { text: &stuffed_traits, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None }).reason_flags & REASON_MISSING_BOTANICAL_TRAIT) != 0);
    let catchall_trait = CLEAN_ALPINE_ROLLOUT.replace("env:finish \"GlaucousFinish\" ;", "env:note \"GlaucousFinish\" ;");
    assert!((score_rollout(&trunk, &domain, &RolloutInput { text: &catchall_trait, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None }).reason_flags & REASON_MISSING_BOTANICAL_TRAIT) != 0);

    // MAJOR #5 & MINOR #6: SPARQL PREFIX, empty `:`, commented prefix, aliased provenance, unclosed IRI, nested prefix.
    let sparql_empty = CLEAN_ALPINE_ROLLOUT
        .replace("@prefix dcterms: <http://purl.org/dc/terms/> .", "PREFIX dc: <http://purl.org/dc/terms/>")
        .replace("@prefix prov: <http://www.w3.org/ns/prov#> .", "PREFIX p: <http://www.w3.org/ns/prov#>")
        .replace("@prefix env: <https://ns.webcivics.net/qualia/environment#> .", "@prefix /*c*/ : <https://ns.webcivics.net/qualia/environment#> .")
        .replace("@prefix lic: <https://ns.webcivics.net/license#> .", "PREFIX l: <https://ns.webcivics.net/license#>")
        .replace("dcterms:", "dc:").replace("prov:", "p:").replace("env:", ":").replace("lic:", "l:")
        .replace(":ComputedVerified", ":DraftScaffold");
    let r_sp = score_rollout(&trunk, &ooe, &RolloutInput { text: &sparql_empty, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(r_sp.passed && r_sp.total_bps == MAX_SCORE_BPS, "flags={:#x}", r_sp.reason_flags);

    let unclosed_iri = std::format!("{CLEAN_ALPINE_ROLLOUT}\nenv:bad <https://example.org/unclosed");
    assert!((score_rollout(&trunk, &domain, &RolloutInput { text: &unclosed_iri, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None }).reason_flags & REASON_SYNTAX_UNBALANCED) != 0);
    let nested_pre = "aura N { @prefix env: <https://ns.webcivics.net/qualia/environment#> . dcterms:title \"x\"@en-AU ; prov:wasAttributedTo <a> ; env:maturityLevel env:DraftScaffold ; lic:usageFramework <b> ; }";
    assert!((score_rollout(&trunk, &domain, &RolloutInput { text: nested_pre, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None }).reason_flags & REASON_MISSING_PREFIX) != 0);

    // MAJOR #6: whitespace-compacted forbidden substitutions.
    let sub_dom = DomainRuleSet { forbidden_substitution_tokens: &["46,XX", "46,XY", "2n=24"], ..domain };
    for s in ["\"46, XX\"", "\"46 , XY\"", "\"2n = 24\""] {
        let txt = std::format!("{CLEAN_ALPINE_ROLLOUT}\nenv:alt {s} ;");
        let r = score_rollout(&trunk, &sub_dom, &RolloutInput { text: &txt, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
        assert!((r.reason_flags & REASON_ANTI_SUB_SUBSTITUTION) != 0, "missed {s}");
    }

    // Expanded JS/DOM token list.
    for tok in [
        "new Foo()", "with(x)", "Proxy(x)", "Reflect.get", "Worker('a')", "postMessage(1)",
        "indexedDB", "navigator.ua", "location.href", "crypto.subtle", "process.env", "this.x",
        "prototype", "__proto__", "constructor['a']", "for (i=0;i<1;i++)", "while (1)", "switch (x)",
        "JSON.parse(s)", "Object.keys(o)", "Promise.resolve()", "setImmediate(f)", "FinalizationRegistry", "WeakRef",
    ] {
        let txt = std::format!("{CLEAN_ALPINE_ROLLOUT}\n{tok}");
        let r = score_rollout(&trunk, &domain, &RolloutInput { text: &txt, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
        assert!(r.js_leak_rejected && r.total_bps == 0, "missed {tok}");
    }
}

#[test]
fn round3_qname_nested_comments_vibe_and_call_tokens() {
    let trunk = TrunkRuleSet::canonical_default(50);
    let domain = alpine_domain(0);
    let ooe = alpine_domain(1);

    for js_leak in [
        "a:var x, y;", "a:const x, y = 1;", "a:class C extends B {}", "a:class C implements I {}",
        "a:new Foo.Bar()", "a:class C ext/*x*/ends B {}", "atob('AA==')", "btoa('x')",
        "fn.apply(null, args)", "fn.call(null)", "fn.bind(null)", "String.fromCharCode(65)",
        "x.constructor.prototype", "constructor.constructor",
    ] {
        let txt = std::format!("{CLEAN_ALPINE_ROLLOUT}\n{js_leak}");
        let r = score_rollout(&trunk, &domain, &RolloutInput { text: &txt, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
        assert!(r.js_leak_rejected && r.total_bps == 0, "missed {js_leak}");
    }

    // Word-start guards prevent false positives inside valid words.
    let valid_words = std::format!("{CLEAN_ALPINE_ROLLOUT}\nenv:check (recall(1) unapply(2) unbind(3)) .");
    assert!(score_rollout(&trunk, &domain, &RolloutInput { text: &valid_words, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None }).passed);

    // Nested block comment closes only at matching outer `*/` (without depth tracking, DraftScaffold leaks out).
    let nested_hidden = std::format!("{}\n/* outer /* inner */ env:DraftScaffold */", CLEAN_ALPINE_ROLLOUT.replace("env:ComputedVerified", "env:Pending"));
    let r_hidden = score_rollout(&trunk, &ooe, &RolloutInput { text: &nested_hidden, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!r_hidden.passed && (r_hidden.reason_flags & REASON_MISSING_ABSTENTION) != 0 && (r_hidden.reason_flags & REASON_SYNTAX_UNBALANCED) == 0);

    let nested_unclosed = std::format!("{CLEAN_ALPINE_ROLLOUT}\n/* outer /* inner */");
    let r_unclosed = score_rollout(&trunk, &domain, &RolloutInput { text: &nested_unclosed, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(!r_unclosed.passed && (r_unclosed.reason_flags & REASON_SYNTAX_UNBALANCED) != 0);

    // Comment-stripped `match_vibe_block` handles inline block comments inside aura headers.
    let commented_aura = CLEAN_ALPINE_ROLLOUT.replace(
        "aura AlpineRidgeClearing : env:MultiPhysicsEnvironment {",
        "aura /* lead */ AlpineRidgeClearing /* mid */ : env:MultiPhysicsEnvironment {",
    );
    let r_aura = score_rollout(&trunk, &domain, &RolloutInput { text: &commented_aura, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None });
    assert!(r_aura.passed && r_aura.total_bps == MAX_SCORE_BPS);

    // `aura` header commented out or broken by comment-hidden `{` must not satisfy block check.
    let fake_aura = "@prefix env: <https://ns.webcivics.net/qualia/environment#> .\naura X // {\nenv:a 1 .";
    assert!((scan_syntax(fake_aura).has_vibe_block) == false);
}

fn ref_is_hex_color(bytes: &[u8], idx: usize) -> bool {
    let mut j = idx + 1;
    while j < bytes.len() && bytes[j].is_ascii_hexdigit() { j += 1; }
    matches!(j - (idx + 1), 3 | 4 | 6 | 8) && (j == bytes.len() || !(bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_'))
}

fn ref_looks_iri(bytes: &[u8], lt: usize) -> bool {
    if lt > 0 && (bytes[lt - 1].is_ascii_alphanumeric() || bytes[lt - 1] == b'_') { return false; }
    let Some(&f) = bytes.get(lt + 1) else { return false };
    if matches!(f, b'/' | b'#') { return true; }
    if !f.is_ascii_alphabetic() { return false; }
    bytes[lt + 2..].iter().take_while(|&&c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.'))
        .count()
        .checked_add(lt + 2)
        .is_some_and(|p| bytes.get(p) == Some(&b':'))
}

/// Independent comment-stripping materializer (does NOT call `scan::next_code_byte*` or `scan_indexed`).
fn ref_strip(bytes: &[u8], splice: bool) -> std::vec::Vec<u8> {
    let mut out = std::vec::Vec::with_capacity(bytes.len());
    let (mut i, mut depth, mut line_cmt, mut in_str, mut in_tri, mut esc, mut in_iri) = (0usize, 0usize, false, false, false, false, false);
    let (mut prev_delim, mut prev_qg) = (true, false);
    while i < bytes.len() {
        let b = bytes[i];
        if line_cmt { i += 1; if b == b'\n' { line_cmt = false; prev_delim = true; prev_qg = false; out.push(b'\n'); } continue; }
        if depth > 0 {
            if b == b'/' && bytes.get(i + 1) == Some(&b'*') { depth += 1; i += 2; continue; }
            if b == b'*' && bytes.get(i + 1) == Some(&b'/') { depth -= 1; i += 2; if depth == 0 && !splice { prev_delim = true; prev_qg = false; out.push(b' '); } continue; }
            i += 1; continue;
        }
        if in_tri {
            if esc { esc = false; out.push(b); i += 1; continue; }
            if b == b'\\' { esc = true; out.push(b); i += 1; continue; }
            if b == b'"' && bytes.get(i + 1) == Some(&b'"') && bytes.get(i + 2) == Some(&b'"') { in_tri = false; i += 3; prev_delim = true; prev_qg = true; out.push(b'"'); continue; }
            out.push(b); i += 1; continue;
        }
        if in_str {
            i += 1; out.push(b);
            if esc { esc = false; } else if b == b'\\' { esc = true; } else if b == b'"' { in_str = false; prev_delim = true; prev_qg = true; }
            continue;
        }
        if in_iri && (b == b'>' || b.is_ascii_whitespace()) {
            in_iri = false;
        }
        if !in_iri && b == b'/' {
            if bytes.get(i + 1) == Some(&b'*') { depth = 1; i += 2; continue; }
            if bytes.get(i + 1) == Some(&b'/') && (i == 0 || bytes[i - 1] != b':') { line_cmt = true; i += 2; if !splice { prev_delim = true; prev_qg = false; out.push(b' '); } continue; }
        }
        if !in_iri && b == b'#' && (prev_qg || (prev_delim && !ref_is_hex_color(bytes, i))) {
            line_cmt = true; i += 1; if !splice { prev_delim = true; prev_qg = false; out.push(b' '); } continue;
        }
        if b == b'"' {
            if bytes.get(i + 1) == Some(&b'"') && bytes.get(i + 2) == Some(&b'"') { in_tri = true; i += 3; prev_delim = false; prev_qg = false; out.push(b'"'); continue; }
            in_str = true;
        } else if b == b'<' && ref_looks_iri(bytes, i) { in_iri = true; }
        prev_delim = b.is_ascii_whitespace() || matches!(b, b';' | b'.' | b',' | b'(' | b')' | b'[' | b']' | b'{' | b'}' | b'"' | b'>');
        prev_qg = b == b'"' || b == b'>';
        out.push(b); i += 1;
    }
    out
}

fn ref_match_at(s: &[u8], mut p: usize, needle: &[u8]) -> Option<usize> {
    let (mut ni, mut prev_punct) = (0usize, false);
    while ni < needle.len() {
        let nb = needle[ni];
        if nb.is_ascii_whitespace() {
            while ni < needle.len() && needle[ni].is_ascii_whitespace() { ni += 1; }
            let start = p;
            while p < s.len() && s[p].is_ascii_whitespace() { p += 1; }
            if p == start && !prev_punct { return None; }
            prev_punct = false; continue;
        }
        let punct = matches!(nb, b'.' | b'/' | b'(' | b'=' | b'[' | b':');
        if punct || prev_punct { while p < s.len() && s[p].is_ascii_whitespace() { p += 1; } }
        let &hb = s.get(p)?;
        if !hb.eq_ignore_ascii_case(&nb) { return None; }
        p += 1; ni += 1; prev_punct = punct;
    }
    Some(p)
}

fn ref_qname_decl(s: &[u8], mut p: usize) -> bool {
    while p < s.len() && s[p].is_ascii_whitespace() { p += 1; }
    let Some(&f) = s.get(p) else { return false };
    if f == b'(' { return true; }
    if !(f.is_ascii_alphabetic() || f == b'_') { return false; }
    p += 1;
    while p < s.len() && (s[p].is_ascii_alphanumeric() || s[p] == b'_') { p += 1; }
    while p < s.len() && s[p].is_ascii_whitespace() { p += 1; }
    if matches!(s.get(p), Some(b'(' | b'=' | b'{' | b';' | b',' | b'.')) { return true; }
    let Some(&kf) = s.get(p).filter(|c| c.is_ascii_alphabetic() || **c == b'_') else { return false };
    let st = p; p += 1;
    while p < s.len() && (s[p].is_ascii_alphanumeric() || s[p] == b'_') { p += 1; }
    let _ = kf;
    s[st..p].eq_ignore_ascii_case(b"extends") || s[st..p].eq_ignore_ascii_case(b"implements")
}

fn ref_scan_js_and_legacy(bytes: &[u8], defaults: &[&str], extras: &[&str]) -> (bool, bool) {
    let (mut js, mut owl) = (false, false);
    for splice in [false, true] {
        let s = ref_strip(bytes, splice);
        let (mut prev_ident, mut prev_colon, mut cur_id) = (false, false, std::vec::Vec::new());
        let mut colon_id: std::vec::Vec<u8> = std::vec::Vec::new();
        for p in 0..s.len() {
            let b = s[p];
            if !prev_ident && s[p..].len() >= 4 && s[p..p + 3].eq_ignore_ascii_case(b"owl") {
                let mut q = p + 3;
                while q < s.len() && s[q].is_ascii_whitespace() { q += 1; }
                if s.get(q) == Some(&b':') { owl = true; }
            }
            if s[p..].len() >= 13 && s[p..p + 13].eq_ignore_ascii_case(b"/2002/07/owl#") { owl = true; }
            for &tok in defaults.iter().chain(extras.iter()) {
                if tok.is_empty() || (needs_word_start(tok) && prev_ident) { continue; }
                let tb = tok.as_bytes();
                if let Some(end) = ref_match_at(&s, p, tb) {
                    let class_ok = tb != b"class " || !matches!(s[end..].iter().find(|c| !c.is_ascii_whitespace()), None | Some(b'.' | b';' | b',' | b']' | b'}' | b')'));
                    let colon_ok = !colon_id.is_empty() && colon_id.len() <= 16 && (colon_id[0].is_ascii_alphabetic() || colon_id[0] == b'_');
                    let qname_ex = tb.ends_with(b" ") && prev_colon && colon_ok && !colon_id.eq_ignore_ascii_case(b"case") && !colon_id.eq_ignore_ascii_case(b"default");
                    if class_ok && (!qname_ex || ref_qname_decl(&s, end)) { js = true; }
                }
            }
            if b == b':' { prev_colon = true; colon_id = core::mem::take(&mut cur_id); prev_ident = false; }
            else {
                prev_colon = false; colon_id.clear();
                if b.is_ascii_alphanumeric() || b == b'_' { cur_id.push(b); prev_ident = true; } else { cur_id.clear(); prev_ident = false; }
            }
        }
    }
    (js, owl)
}

#[test]
fn opt_qdb_10g_single_pass_parity_overflow_and_prefix_cache() {
    let extras: [&str; 3] = ["  badtok", "\u{03bb}bad", ".class "];
    let samples = [
        CLEAN_ALPINE_ROLLOUT,
        "// THREE.Mesh\n/* outer /* inner */ */ env:note \"safe\"#cmt ;",
        "env:ref <did:x>#abc ; env:color #2a4f3c ;",
        "env:arrow => 1",
        "env:arrow = /*c*/ > 1",
        "a:var x = 1;",
        "a:class C ext/*x*/ends B {}",
        "env:check (recall(1) unapply(2) unbind(3)) .",
        "env:bad a ow/*x*/l:Thing .",
        "THR/*x*/EE.Mesh(); ow/*y*/l:Class",
        "env:ws   badtok .",
        "env:utf8 \u{03bb}bad .",
        "env: .class Foo",
        "env:/*x*/.class Foo",
        "env:.class Foo",
    ];
    for s in samples {
        let bytes = s.as_bytes();
        let got = scan::scan_js_and_legacy(bytes, &DEFAULT_FORBIDDEN_TOKENS, &extras, needs_word_start);
        let want = ref_scan_js_and_legacy(bytes, &DEFAULT_FORBIDDEN_TOKENS, &extras);
        assert_eq!(got, want, "independent parity mismatch on {s:?}");
    }

    // Verify PrefixTable::saw_comment tracking (hex colors are NOT comments).
    assert!(!scan_turtle::PrefixTable::collect(b"@prefix e: <https://x#> .\ne:c #2a4f3c ;").saw_comment());
    assert!(scan_turtle::PrefixTable::collect(b"// c\n@prefix e: <https://x#> .").saw_comment());
    assert!(scan_turtle::PrefixTable::collect(b"/* c */ @prefix e: <https://x#> .").saw_comment());
    assert!(scan_turtle::PrefixTable::collect(b"e:t \"x\"#abc ;").saw_comment());
    assert!(scan_turtle::PrefixTable::collect(b"e:t <did:a>#abc ;").saw_comment());

    // Overflow (> 128 indexed patterns) MUST still catch extra forbidden tokens past the table cap.
    let mut extra = ["__dummy__"; 45];
    extra[44] = "forbidden_tail_token";
    let hit = std::format!("{CLEAN_ALPINE_ROLLOUT}\nenv:x forbidden_tail_token .");
    let trunk_ov = TrunkRuleSet { forbidden_tokens: &extra, ..TrunkRuleSet::canonical_default(50) };
    let r_ov = score_rollout(&trunk_ov, &alpine_domain(0), &RolloutInput {
        text: &hit, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None,
    });
    assert!(r_ov.js_leak_rejected && r_ov.total_bps == 0);

    // PrefixTable overflow (> 16 @prefix declarations) falls back cleanly without dropping bindings.
    let mut many_prefixes = std::string::String::new();
    for idx in 0..18 {
        many_prefixes.push_str(&std::format!("@prefix p{idx}: <https://example.org/p{idx}#> .\n"));
    }
    many_prefixes.push_str(CLEAN_ALPINE_ROLLOUT);
    let r_many = score_rollout(&TrunkRuleSet::canonical_default(50), &alpine_domain(0), &RolloutInput {
        text: &many_prefixes, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &CLEAN_EMF, cue: None,
    });
    assert!(r_many.passed && r_many.total_bps == MAX_SCORE_BPS);
}
