// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Three.js / Blender SceneIR normalizer, anti-substitution validator,
//! VibeScript/NQuin emitter, and 4-view Etalon parity gate.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod parity_gate;
pub mod scene_ir;
pub mod vibe_emit;

use alloc::string::String;
use alloc::vec::Vec;
use qualia_vault::NQuin;

pub use parity_gate::{
    compare_view_buffers, render_4_views, run_4_view_parity_gate, thermal_heating_rate,
    verify_thermal_response_sanity, ParityReport, ParityView, ViewFrameBuffer, ViewParityMetrics,
    ALL_PARITY_VIEWS, MIN_DEPTH_IOU, MIN_MS_SSIM, MIN_SILHOUETTE_IOU,
};
pub use scene_ir::{
    abs_f64, blender_z_up_quat_to_etalon, blender_z_up_vec_to_etalon, cos_f64,
    euler_xyz_to_unit_quat, normalize_quat, normalize_scene_ir, sin_f64, sqrt_f64,
    validate_anti_substitution, validate_asset_uri, validate_emf_tensor, EpistemicMaturity,
    JointLimit, ScaffoldSourceKind, SceneIrCohort, SceneIrDocument, SceneIrLight, SceneIrNode,
    SceneIrPulseRule, TranspileError,
};
pub use vibe_emit::{
    emit_provenance_nquins, emit_vibescript, rewrite_teacher_think_trace, sanitize_ident,
    strip_legacy_web_terms, GRAPH_CONTEXT_SYNTH_TRANSPILE,
};

#[derive(Clone, Debug, PartialEq)]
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
    Ok(TranspileOutput {
        vibescript,
        provenance_nquins,
        think_trace,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::size_of;

    #[test]
    fn end_to_end_threejs_to_vibescript_nquin_think_and_parity() {
        let json = r#"{
            "schema_version":"qualia.scene_ir/v1","scene_id":"alpine_ridge_eucalypt_01",
            "source_kind":"ThreeJsPlaywright","maturity":"DraftScaffold",
            "author_id":"did:qualia:person:tim","source_uri":"qualia://scaffolds/alpine_ridge_01.json",
            "license_uri":"https://github.com/mediaprophet/license","coordinate_system":"y_up_etalon",
            "behavioural_model_uri":"https://qualia.org/models/AlpineRidgeClearing#p64",
            "lod_policy":"env:MatryoshkaProgressiveLoD",
            "teacher_cot":"Loaded THREE.Mesh via WebGLRenderer inside document.body and requestAnimationFrame loop.",
            "requested_eucalyptus_cohort":true,"requested_biological_classes":["46,XY"],
            "nodes":[{
                "id":"euca_canopy_hero","position":[0.0,2.0,0.0],"euler_xyz":[0.1,0.4,0.0],
                "scale":[1.0,1.0,1.0],"aabb_min":[-1.5,0.5,-1.5],"aabb_max":[1.5,3.5,1.5],
                "emf_tensor":[0.22,0.70,0.91,0.03,1480.0,0.16,4.1,294.0],
                "asset_uri":"qualia://assets/eucalyptus_pauciflora.m64",
                "ontology_uri":"http://purl.obolibrary.org/obo/NCBITaxon_87675",
                "biological_class":"46,XY","taxon_or_species":"Eucalyptus pauciflora",
                "morphology_traits":["PendulousFalcateLanceolate","DoubleSidedAlphaCutoutTranslucency","SmoothRibboningMottled"],
                "rdf_types":["biosphere:AngiospermTree"]
            }],
            "cohorts":[{
                "cohort_id":2,"name":"snow_gum_canopy","diameter_min_m":0.015,"diameter_max_m":0.060,
                "matter_id":4,"asset_uri":"qualia://assets/snow_gum_canopy.m64",
                "taxon_uri":"http://purl.obolibrary.org/obo/NCBITaxon_87675",
                "traits":["PendulousFalcateLanceolate"],"wind_coupled":true
            }],
            "lights":[{"id":"solar_key","position":[10.0,20.0,10.0],"direction":[-0.4,-0.8,-0.4],"color_rgb":[1.0,0.97,0.92],"irradiance_wm2":950.0,"decay":2}],
            "pulse_rules":[
                {"name":"ridge_breeze","mode":"aura","target_cohort_id":2,"origin":[0.0,3.0,0.0],"influence_radius":35.0,"wind_vector":[3.2,0.1,0.4],"gust_hz":0.65,"phase_rad":0.0},
                {"name":"gust_front","mode":"pulse","target_cohort_id":2,"origin":[2.0,3.0,0.0],"influence_radius":18.0,"wind_vector":[6.0,0.2,1.0],"gust_hz":1.4,"phase_rad":1.57}
            ]
        }"#;

        let mut doc: SceneIrDocument = serde_json::from_str(json).expect("valid SceneIR JSON");
        let mut reference = doc.clone();
        normalize_scene_ir(&mut reference).unwrap();
        let out = transpile_scene_ir(&mut doc, 1_766_700_000).expect("transpile succeeds");

        assert!(out.vibescript.contains("direction aura ridge_breeze"));
        assert!(out.vibescript.contains("direction pulse gust_front"));
        assert!(out.vibescript.contains("fauna:behaviouralModel <https://qualia.org/models/AlpineRidgeClearing#p64>"));
        assert!(out.vibescript.contains("fauna:lodPolicy env:MatryoshkaProgressiveLoD"));
        assert_eq!(out.provenance_nquins.len(), 4);
        assert_eq!(size_of::<NQuin>(), 48);
        assert!(out.think_trace.starts_with("<think>") && out.think_trace.trim_end().ends_with("</think>"));
        for bad in ["THREE.", "WebGLRenderer", "document.", "requestAnimationFrame"] {
            assert!(!out.think_trace.contains(bad));
        }
        assert!(run_4_view_parity_gate(&reference, &doc).expect("4-view parity passes").all_passed);

        let mut owl_bad = doc.clone();
        owl_bad.nodes[0].rdf_types.push(["o", "w", "l", ":", "T", "h", "i", "n", "g"].concat());
        assert!(matches!(validate_anti_substitution(&owl_bad), Err(TranspileError::LegacyOwlTypingRejected(_))));
    }
}
