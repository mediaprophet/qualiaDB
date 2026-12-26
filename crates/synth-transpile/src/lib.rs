// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Three.js / Blender SceneIR normalizer, anti-substitution validator,
//! canonical VibeScript/NQuin emitter, and zero-float `64x64` 4-view parity gate.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod fixed_micro;
pub mod parity_gate;
pub mod parity_raster;
pub mod scene_ir;
pub mod vibe_emit;

use alloc::string::String;
use alloc::vec::Vec;
use qualia_vault::NQuin;

pub use fixed_micro::{parse_decimal_micro, Micro, ParseMicroError, MICRO_SCALE};
pub use parity_gate::{
    build_camera_rig, compare_view_buffers, render_4_views, render_4_views_fixed,
    run_4_view_parity_gate, transient_solar_heating_delta_mk, verify_thermal_response_sanity,
    FixedCameraRig, FixedNode, ParityReport, ParityView, ViewFrameBuffer, ViewParityMetrics,
    ALL_PARITY_VIEWS, MIN_DEPTH_IOU_BPS, MIN_MS_SSIM_BPS, MIN_SILHOUETTE_IOU_BPS,
    PARITY_RASTER_SIDE,
};
pub use scene_ir::{
    blender_z_up_quat_to_etalon, blender_z_up_vec_to_etalon, euler_xyz_to_unit_quat,
    normalize_quat, normalize_scene_ir, validate_anti_substitution, validate_asset_uri,
    validate_emf_tensor, EpistemicMaturity, JointLimit, ScaffoldSourceKind, SceneIrCohort,
    SceneIrDocument, SceneIrLight, SceneIrNode, SceneIrPulseRule, TranspileError,
};
pub use vibe_emit::{
    emit_provenance_nquins, emit_vibescript, rewrite_teacher_think_trace, sanitize_ident,
    strip_legacy_web_terms, GRAPH_CONTEXT_SYNTH_TRANSPILE,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranspileOutput {
    pub vibescript: String,
    pub provenance_nquins: Vec<NQuin>,
    pub think_trace: String,
}

pub fn transpile_scene_ir(
    doc: &mut SceneIrDocument,
    temporal_epoch: u64,
) -> Result<TranspileOutput, TranspileError> {
    normalize_scene_ir(doc)?;
    validate_anti_substitution(doc)?;
    let vibescript = emit_vibescript(doc)?;
    let provenance_nquins = emit_provenance_nquins(doc, temporal_epoch);
    let think_trace = rewrite_teacher_think_trace(doc);
    Ok(TranspileOutput { vibescript, provenance_nquins, think_trace })
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::size_of;

    fn sample_json(bio_class: &str) -> String {
        alloc::format!(
            r#"{{
            "schema_version":"qualia.scene_ir/v1","scene_id":"alpine_ridge_eucalypt_01",
            "source_kind":"ThreeJsPlaywright","maturity":"DraftScaffold",
            "author_id":"did:qualia:person:tim","source_uri":"qualia://scaffolds/alpine_ridge_01.json",
            "license_uri":"https://github.com/mediaprophet/license","coordinate_system":"y_up_etalon",
            "behavioural_model_uri":"q42://cartridges/ethology/alpine_v1.hmc#p64",
            "lod_policy":"env:MatryoshkaProgressiveLoD",
            "teacher_cot":"Normalized canopy manifold to Etalon Y-up frame with </think> escaped safely.",
            "requested_eucalyptus_cohort":true,"requested_biological_classes":["{bio_class}"],
            "nodes":[{{
                "id":"euca_canopy_hero","position":[0.0,2.0,0.0],"euler_xyz":[0.1,0.4,0.0],
                "scale":[1.0,1.0,1.0],"aabb_min":[-1.5,0.5,-1.5],"aabb_max":[1.5,3.5,1.5],
                "emf_tensor":[0.22,0.70,0.91,0.03,1.48e3,0.16,4.1,294.0],
                "asset_uri":"q42://hmc/flora/au/eucalyptus_pauciflora.hmc#m64",
                "ontology_uri":"http://purl.obolibrary.org/obo/NCBITaxon_87675",
                "biological_class":"{bio_class}","taxon_or_species":"Eucalyptus pauciflora",
                "morphology_traits":["PendulousFalcateLanceolate","DoubleSidedAlphaCutoutTranslucency","SmoothRibboningMottled","GlaucousFinish"],
                "rdf_types":["biosphere:AngiospermTree"]
            }}],
            "cohorts":[{{
                "cohort_id":2,"name":"snow_gum_canopy","diameter_min_m":0.015,"diameter_max_m":0.060,
                "matter_id":4,"asset_uri":"q42://hmc/flora/au/snow_gum_canopy.m64#instances",
                "taxon_uri":"http://purl.obolibrary.org/obo/NCBITaxon_87675",
                "traits":["PendulousFalcateLanceolate","GlaucousFinish"],"wind_coupled":true
            }}],
            "lights":[{{"id":"solar_key","position":[10.0,20.0,10.0],"direction":[-0.4,-0.8,-0.4],"color_rgb":[1.0,0.97,0.92],"irradiance_wm2":950.0,"decay":2}}],
            "pulse_rules":[
                {{"name":"ridge_breeze","mode":"aura","target_cohort_id":2,"origin":[0.0,3.0,0.0],"influence_radius":35.0,"wind_vector":[3.2,0.1,0.4],"gust_hz":0.65,"phase_rad":0.0}},
                {{"name":"gust_front","mode":"pulse","target_cohort_id":2,"origin":[2.0,3.0,0.0],"influence_radius":18.0,"wind_vector":[6.0,0.2,1.0],"gust_hz":1.4,"phase_rad":1.57}}
            ]
        }}"#
        )
    }

    #[test]
    fn micro_json_parsing_rounding_and_trig() {
        assert_eq!(parse_decimal_micro("0.1234565"), Ok(Micro(123_457)));
        assert_eq!(parse_decimal_micro("-1.48e3"), Ok(Micro(-1_480_000_000)));
        assert_eq!(parse_decimal_micro("+0.0000005"), Ok(Micro(1)));
        assert!(parse_decimal_micro("NaN").is_err() && parse_decimal_micro("Infinity").is_err() && parse_decimal_micro("1e30").is_err());
        let rt: Micro = serde_json::from_str(&serde_json::to_string(&Micro(1_250_500)).unwrap()).unwrap();
        let rt_str: Micro = serde_json::from_str("\"1.250500\"").unwrap();
        let rt_int: Micro = serde_json::from_str("42").unwrap();
        assert_eq!((rt, rt_str, rt_int), (Micro(1_250_500), Micro(1_250_500), Micro::from_int(42)));
        assert!(serde_json::from_str::<Micro>("\"NaN\"").is_err());
        assert_eq!(Micro::ZERO.sin_micro(), Micro::ZERO);
        assert_eq!(Micro::ZERO.cos_micro(), Micro::ONE);
        assert!((Micro::FRAC_PI_2.sin_micro().0 - MICRO_SCALE).abs() <= 2);
        assert!(Micro::FRAC_PI_2.cos_micro().0.abs() <= 2);
        assert_eq!(Micro::from_int(2).sqrt_micro(), Micro(1_414_213));
    }

    #[test]
    fn end_to_end_canonical_vibescript_uri_emf_and_think_escaping() {
        for frag in ["#m64", "#p64", "#instances", "#state64", "#profile"] {
            assert!(validate_asset_uri(&alloc::format!("q42://hmc/a/asset.hmc{frag}")).is_ok());
        }
        for bad_uri in ["q42://hmc/a/asset.hmc#bogus", "file:///etc/a.hmc", "q42://hmc/../a.hmc", "http://evil.org/a.hmc"] {
            assert!(validate_asset_uri(bad_uri).is_err(), "accepted {bad_uri}");
        }
        // Exact radiative conservation (zero 1e-6 slack).
        let over_emf = [Micro(500_000), Micro(500_000), Micro(500_000), Micro(1), Micro::from_int(1000), Micro::ZERO, Micro::ONE, Micro::from_int(293)];
        assert!(validate_emf_tensor("t", &over_emf).is_err());

        let mut doc: SceneIrDocument = serde_json::from_str(&sample_json("2n=22")).expect("valid SceneIR JSON");
        let mut reference = doc.clone();
        normalize_scene_ir(&mut reference).unwrap();
        let out = transpile_scene_ir(&mut doc, 1_766_700_000).expect("transpile succeeds");

        assert!(out.vibescript.starts_with("// Copyright (c) 2026 Timothy Charles Holborn."));
        assert!(out.vibescript.contains("fauna:behaviouralModel <q42://cartridges/ethology/alpine_v1.hmc#p64>"));
        assert!(out.vibescript.contains("flora:morphologyTrait \"GlaucousFinish\""));
        assert_eq!(out.provenance_nquins.len(), 4);
        assert!(out.provenance_nquins.iter().all(|nq| (nq.flags_and_tier & 0xFFFF) == 0));
        assert_eq!(size_of::<NQuin>(), 48);
        assert!(out.think_trace.starts_with("<think>") && out.think_trace.trim_end().ends_with("</think>"));
        assert_eq!(out.think_trace.matches("</think>").count(), 1);
        for bad in ["THREE.", "WebGLRenderer", "document.", "requestAnimationFrame", "function(", "=>"] {
            assert!(!out.think_trace.contains(bad) && !out.vibescript.contains(bad), "leaked {bad}");
        }
        assert!(run_4_view_parity_gate(&reference, &doc).expect("4-view parity passes").all_passed);
    }

    #[test]
    fn rejects_substitutions_compact_owl_lod_injection_and_js_tokens() {
        let bad_euca: SceneIrDocument = serde_json::from_str(&sample_json("46,XX")).unwrap();
        assert!(matches!(validate_anti_substitution(&bad_euca), Err(TranspileError::BiologicalClassSubstituted(_))));

        let mut bad_js: SceneIrDocument = serde_json::from_str(&sample_json("2n=22")).unwrap();
        bad_js.pulse_rules[0].name = "cb => x".into();
        assert!(matches!(validate_anti_substitution(&bad_js), Err(TranspileError::ForbiddenJsWebGlToken { .. })));

        let mut owl_bad: SceneIrDocument = serde_json::from_str(&sample_json("2n=22")).unwrap();
        owl_bad.nodes[0].rdf_types.push(["o w", "l : T h i n g"].concat());
        assert!(matches!(validate_anti_substitution(&owl_bad), Err(TranspileError::LegacyOwlTypingRejected(_))));

        let mut cot_owl: SceneIrDocument = serde_json::from_str(&sample_json("2n=22")).unwrap();
        cot_owl.teacher_cot = Some(["/2002/07/ow", " l#"].concat());
        assert!(matches!(validate_anti_substitution(&cot_owl), Err(TranspileError::LegacyOwlTypingRejected(_))));

        let mut bad_lod: SceneIrDocument = serde_json::from_str(&sample_json("2n=22")).unwrap();
        bad_lod.lod_policy = "env:X ; evil:Y".into();
        assert!(emit_vibescript(&bad_lod).is_err());

        let mut doc: SceneIrDocument = serde_json::from_str(&sample_json("2n=22")).unwrap();
        doc.coordinate_system = "z_up_blender".into();
        normalize_scene_ir(&mut doc).unwrap();
        let once = doc.nodes[0].clone();
        normalize_scene_ir(&mut doc).unwrap();
        assert_eq!(doc.nodes[0], once);

        let mut roo = doc.clone();
        roo.requested_eucalyptus_cohort = false;
        roo.requested_biological_classes = alloc::vec!["16,XX".into()];
        roo.cohorts.clear();
        roo.nodes[0].taxon_or_species = Some("Macropus giganteus".into());
        roo.nodes[0].ontology_uri = "http://purl.obolibrary.org/obo/NCBITaxon_9317".into();
        roo.nodes[0].rdf_types = alloc::vec!["biosphere:MarsupialMammal".into()];
        roo.nodes[0].biological_class = Some("16,XX".into());
        roo.nodes[0].morphology_traits = alloc::vec!["BipedalSaltatoryPentapedalWalk".into()];
        assert!(validate_anti_substitution(&roo).is_ok());
        assert!(emit_vibescript(&roo).unwrap().contains("bio:morphologyTrait \"BipedalSaltatoryPentapedalWalk\""));

        roo.nodes[0].morphology_traits.push("46,XY".into());
        assert!(matches!(validate_anti_substitution(&roo), Err(TranspileError::BiologicalClassSubstituted(_))));

        // Round-2: fail-closed teacher_cot (JS, tab-normalized JS, invisible Unicode) and None bio class.
        for bad_cot in ["Loaded THREE.Mesh()", "function\tx() {}", "clean\u{200B}text", "clean\u{3000}ws"] {
            let mut c: SceneIrDocument = serde_json::from_str(&sample_json("2n=22")).unwrap();
            c.teacher_cot = Some(bad_cot.into());
            assert!(matches!(validate_anti_substitution(&c), Err(TranspileError::ForbiddenJsWebGlToken { .. })), "missed {bad_cot:?}");
        }
        let mut no_euca_cls: SceneIrDocument = serde_json::from_str(&sample_json("2n=22")).unwrap();
        no_euca_cls.nodes[0].biological_class = None;
        assert!(matches!(validate_anti_substitution(&no_euca_cls), Err(TranspileError::BiologicalClassSubstituted(_))));
        let mut no_roo_cls = roo.clone();
        no_roo_cls.nodes[0].morphology_traits.pop();
        no_roo_cls.nodes[0].biological_class = None;
        assert!(matches!(validate_anti_substitution(&no_roo_cls), Err(TranspileError::BiologicalClassSubstituted(_))));
        let scrubbed = strip_legacy_web_terms("var a=1; let b=2; const c=3; async fn f(){} class X{} vertices=[1] indices=[2] positions=[3]");
        for banned in ["var ", "let ", "const ", "async ", "class ", "vertices=[", "indices=[", "positions=["] {
            assert!(!scrubbed.contains(banned), "unscrubbed {banned}");
        }
        let mut custom_lang: SceneIrDocument = serde_json::from_str(&sample_json("2n=22")).unwrap();
        custom_lang.language_tag = Some("@en-NZ".into());
        let vs_nz = emit_vibescript(&custom_lang).unwrap();
        assert!(vs_nz.contains("\"alpine_ridge_eucalypt_01\"@en-NZ ;") && !vs_nz.contains("@en-AU"));
    }
}
