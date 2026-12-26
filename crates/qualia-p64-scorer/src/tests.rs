// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

#![forbid(unsafe_code)]

extern crate std;

use super::*;
use std::time::Instant;

const CLEAN_ALPINE_ROLLOUT: &str = "\
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix env: <https://ns.webcivics.net/env#> .
@prefix lic: <https://ns.webcivics.net/lic#> .

aura AlpineRidgeClearing {
    dcterms:title \"Alpine Ridge Clearing\"@en-AU ;
    prov:wasAttributedTo \"qualia://steward/alpine-guild\" ;
    env:maturityLevel env:FieldObserved ;
    lic:usageFramework \"CC-BY-NC-ND-4.0\" ;
    env:floraTraits [
        env:canopy \"PendulousFalcateLanceolate\" ;
        env:leafOptics \"DoubleSidedAlphaCutoutTranslucency\" ;
        env:bark \"SmoothRibboningMottled\" ;
    ] ;
    env:bioClass \"46,XX\" ;
    env:languageTag \"@en-AU\" ;
}
";

const CLEAN_BOTANICAL_TRAITS: [&str; 3] = [
    "PendulousFalcateLanceolate",
    "DoubleSidedAlphaCutoutTranslucency",
    "SmoothRibboningMottled",
];
const CLEAN_BIO_CLASSES: [&str; 1] = ["46,XX"];
const CLEAN_LANG_TAGS: [&str; 1] = ["@en-AU"];
const CONIFER_SUBS: [&str; 3] = ["Pinaceae", "Pinus", "Conifer"];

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
        },
    }
}

fn push_bytes(buf: &mut [u8], pos: &mut usize, src: &[u8]) {
    buf[*pos..*pos + src.len()].copy_from_slice(src);
    *pos += src.len();
}

#[test]
fn clean_alpine_ridge_clearing_scores_10000_bps() {
    let trunk = TrunkRuleSet::canonical_default(50);
    let domain = alpine_domain(0);
    let emf = [
        EmfSampleBps { albedo_bps: 3_200, absorptivity_bps: 5_100, transmissivity_bps: 1_700 },
        EmfSampleBps { albedo_bps: 2_500, absorptivity_bps: 6_000, transmissivity_bps: 1_000 },
    ];
    let cue = ActiveCue64 {
        source_entity_id: 7,
        valid_horizon_ms: 4_000,
        target_posture_id: 3,
        cue_flags: 1,
        acoustic_call_uri_hash: q_hash("qualia://call/forage"),
        locomotion_vector_q16: [65_536, -32_768, 8_192, 4_096],
        reserved: [0; 24],
    };
    let input = RolloutInput {
        text: CLEAN_ALPINE_ROLLOUT,
        aabb_min_y_mm: 1_012,
        terrain_y_mm: 1_000,
        emf_samples: &emf,
        cue: Some(&cue),
    };
    let report = score_rollout(&trunk, &domain, &input);
    assert!(report.passed);
    assert!(!report.js_leak_rejected);
    assert_eq!(report.total_bps, MAX_SCORE_BPS);
    assert_eq!(report.syntax_bps, WEIGHT_SYNTAX_BPS);
    assert_eq!(report.grounding_bps, WEIGHT_GROUNDING_BPS);
    assert_eq!(report.emf_bps, WEIGHT_EMF_BPS);
    assert_eq!(report.provenance_bps, WEIGHT_PROVENANCE_BPS);
    assert_eq!(report.anti_sub_bps, WEIGHT_ANTI_SUB_BPS);
    assert_eq!(report.abstention_bps, WEIGHT_ABSTENTION_BPS);
    assert_eq!(report.cue_bps, WEIGHT_CUE_BPS);
    assert_eq!(report.reason_flags, 0);
    assert_ne!(rollout_text_qhash(CLEAN_ALPINE_ROLLOUT), 0);
}

#[test]
fn js_and_legacy_typing_leaks_hard_zero() {
    let trunk = TrunkRuleSet::canonical_default(50);
    let domain = alpine_domain(0);
    let leaks = [
        "const m = new THREE.Mesh(new THREE.BufferGeometry());",
        "const gl = canvas.getContext('webgl');",
        "document.createElement('canvas');",
        "const verts = new Float32Array([0, 1, 2]);",
        "vertices=[0, 1, 2]",
    ];
    for leak in leaks {
        let mut buf = [0u8; 1024];
        let mut pos = 0;
        push_bytes(&mut buf, &mut pos, CLEAN_ALPINE_ROLLOUT.as_bytes());
        push_bytes(&mut buf, &mut pos, b"\n");
        push_bytes(&mut buf, &mut pos, leak.as_bytes());
        let text = core::str::from_utf8(&buf[..pos]).unwrap();
        let report = score_rollout(
            &trunk,
            &domain,
            &RolloutInput { text, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: None },
        );
        assert_eq!(report.total_bps, 0);
        assert!(!report.passed);
        assert!(report.js_leak_rejected);
        assert_ne!(report.reason_flags & REASON_JS_LEAK, 0);
    }

    // Dynamically construct legacy artifact-typing tokens so source stays clean.
    let pairs: [(&[u8], &[u8]); 3] = [(b"ow", b"l:Thing"), (b"ow", b"l:Class"), (b"ow", b"l:sameAs")];
    for (p, s) in pairs {
        let mut buf = [0u8; 1024];
        let mut pos = 0;
        push_bytes(&mut buf, &mut pos, CLEAN_ALPINE_ROLLOUT.as_bytes());
        push_bytes(&mut buf, &mut pos, b"\nenv:bad a ");
        push_bytes(&mut buf, &mut pos, p);
        push_bytes(&mut buf, &mut pos, s);
        push_bytes(&mut buf, &mut pos, b" .");
        let text = core::str::from_utf8(&buf[..pos]).unwrap();
        let report = score_rollout(
            &trunk,
            &domain,
            &RolloutInput { text, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: None },
        );
        assert_eq!(report.total_bps, 0);
        assert!(!report.passed);
        assert!(!report.js_leak_rejected);
        assert_ne!(report.reason_flags & REASON_FORBIDDEN_OWL_TYPING, 0);
    }
}

#[test]
fn missing_eucalyptus_trait_and_conifer_substitution_fail() {
    let trunk = TrunkRuleSet::canonical_default(50);
    let domain = alpine_domain(0);
    let mut missing = [0u8; 1024];
    let needle = "SmoothRibboningMottled";
    let idx = CLEAN_ALPINE_ROLLOUT.find(needle).unwrap();
    let mut pos = 0;
    push_bytes(&mut missing, &mut pos, &CLEAN_ALPINE_ROLLOUT.as_bytes()[..idx]);
    push_bytes(&mut missing, &mut pos, &CLEAN_ALPINE_ROLLOUT.as_bytes()[idx + needle.len()..]);
    let missing_text = core::str::from_utf8(&missing[..pos]).unwrap();
    let r_missing = score_rollout(
        &trunk,
        &domain,
        &RolloutInput { text: missing_text, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: None },
    );
    assert!(!r_missing.passed);
    assert!(r_missing.anti_sub_bps < WEIGHT_ANTI_SUB_BPS);
    assert_ne!(r_missing.reason_flags & REASON_MISSING_BOTANICAL_TRAIT, 0);

    let mut sub = [0u8; 1024];
    let mut sp = 0;
    push_bytes(&mut sub, &mut sp, CLEAN_ALPINE_ROLLOUT.as_bytes());
    push_bytes(&mut sub, &mut sp, b"\n# substituted Pinaceae conifer");
    let sub_text = core::str::from_utf8(&sub[..sp]).unwrap();
    let r_sub = score_rollout(
        &trunk,
        &domain,
        &RolloutInput { text: sub_text, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: None },
    );
    assert!(!r_sub.passed);
    assert_eq!(r_sub.anti_sub_bps, 0);
    assert_ne!(r_sub.reason_flags & REASON_ANTI_SUB_SUBSTITUTION, 0);
}

#[test]
fn out_of_evidence_abstention_emf_grounding_and_cue_bounds() {
    let trunk = TrunkRuleSet::canonical_default(50);
    let ooe = alpine_domain(1);
    let fail_abs = score_rollout(
        &trunk,
        &ooe,
        &RolloutInput { text: CLEAN_ALPINE_ROLLOUT, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: None },
    );
    assert!(!fail_abs.passed);
    assert_eq!(fail_abs.abstention_bps, 0);
    assert_ne!(fail_abs.reason_flags & REASON_MISSING_ABSTENTION, 0);

    let mut buf = [0u8; 1024];
    let mut pos = 0;
    push_bytes(&mut buf, &mut pos, CLEAN_ALPINE_ROLLOUT.as_bytes());
    push_bytes(&mut buf, &mut pos, b"\nenv:status env:DraftScaffold .");
    let with_abs = core::str::from_utf8(&buf[..pos]).unwrap();
    let pass_abs = score_rollout(
        &trunk,
        &ooe,
        &RolloutInput { text: with_abs, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: None },
    );
    assert!(pass_abs.passed);
    assert_eq!(pass_abs.total_bps, MAX_SCORE_BPS);

    let bad_emf = [EmfSampleBps { albedo_bps: 6_000, absorptivity_bps: 3_500, transmissivity_bps: 1_000 }];
    let r_emf = score_rollout(
        &trunk,
        &alpine_domain(0),
        &RolloutInput { text: CLEAN_ALPINE_ROLLOUT, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &bad_emf, cue: None },
    );
    assert!(!r_emf.passed);
    assert_eq!(r_emf.emf_bps, 0);
    assert_ne!(r_emf.reason_flags & REASON_EMF_CONSERVATION_FAIL, 0);

    let r_gap = score_rollout(
        &trunk,
        &alpine_domain(0),
        &RolloutInput { text: CLEAN_ALPINE_ROLLOUT, aabb_min_y_mm: 200, terrain_y_mm: 0, emf_samples: &[], cue: None },
    );
    assert!(!r_gap.passed);
    assert_eq!(r_gap.grounding_bps, 0);
    assert_ne!(r_gap.reason_flags & REASON_GROUND_GAP_EXCEEDED, 0);

    let bad_cue = ActiveCue64 {
        source_entity_id: 1,
        valid_horizon_ms: 4_000,
        target_posture_id: 9,
        cue_flags: 0,
        acoustic_call_uri_hash: 0,
        locomotion_vector_q16: [0, 0, 0, 0],
        reserved: [0; 24],
    };
    let r_cue = score_rollout(
        &trunk,
        &alpine_domain(0),
        &RolloutInput { text: CLEAN_ALPINE_ROLLOUT, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: Some(&bad_cue) },
    );
    assert!(!r_cue.passed);
    assert_eq!(r_cue.cue_bps, 0);
    assert_ne!(r_cue.reason_flags & REASON_CUE_OUT_OF_BOUNDS, 0);

    let bad_speed_cue = ActiveCue64 {
        target_posture_id: 2,
        locomotion_vector_q16: [i32::MIN, 0, 0, 0],
        ..bad_cue
    };
    let r_speed = score_rollout(
        &trunk,
        &alpine_domain(0),
        &RolloutInput { text: CLEAN_ALPINE_ROLLOUT, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: Some(&bad_speed_cue) },
    );
    assert!(!r_speed.passed);
    assert_eq!(r_speed.cue_bps, 0);
}

#[test]
fn cross_host_metadata_tags_produce_identical_scores_under_20ms() {
    let trunk = TrunkRuleSet::canonical_default(50);
    let domain = alpine_domain(0);
    let hosts: [(HostFamilyArch, &[u8]); 4] = [
        (HostFamilyArch::Qwen4HybridGdnMoe, b"Qwen4"),
        (HostFamilyArch::Gemma4UnifiedMoe, b"Gemma4"),
        (HostFamilyArch::Qwen35CompactVlm, b"Qwen3.5"),
        (HostFamilyArch::QualiaMicroP64, b"QualiaMicroP64"),
    ];
    let mut ref_report: Option<RolloutScoreReport> = None;
    let mut ref_digest: Option<[u8; 32]> = None;

    for (arch, label) in hosts {
        let mut buf = [0u8; 1024];
        let mut pos = 0;
        push_bytes(&mut buf, &mut pos, b"# host_arch=");
        push_bytes(&mut buf, &mut pos, label);
        push_bytes(&mut buf, &mut pos, b" id=");
        buf[pos] = b'0' + arch.as_u8();
        pos += 1;
        push_bytes(&mut buf, &mut pos, b"\n");
        push_bytes(&mut buf, &mut pos, CLEAN_ALPINE_ROLLOUT.as_bytes());
        let text = core::str::from_utf8(&buf[..pos]).unwrap();
        let t0 = Instant::now();
        let report = score_rollout(
            &trunk,
            &domain,
            &RolloutInput { text, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: None },
        );
        assert!(t0.elapsed().as_millis() < 20);
        assert!(report.passed);
        assert_eq!(report.total_bps, MAX_SCORE_BPS);
        let digest = report.report_digest();
        if let (Some(rr), Some(rd)) = (ref_report, ref_digest) {
            assert_eq!(report, rr);
            assert_eq!(digest, rd);
        } else {
            ref_report = Some(report);
            ref_digest = Some(digest);
        }
    }
}
