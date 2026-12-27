// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use alloc::format;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::fixed_micro::{Micro, MICRO_SCALE};
pub use crate::parity_raster::{
    build_camera_rig, compare_view_buffers, render_4_views_fixed,
    transient_solar_heating_delta_mk, FixedCameraRig, FixedNode, ParityView, ViewFrameBuffer,
    ViewParityMetrics, ALL_PARITY_VIEWS, MIN_DEPTH_IOU_BPS, MIN_MS_SSIM_BPS,
    MIN_SILHOUETTE_IOU_BPS, PARITY_RASTER_SIDE, Q16_ONE,
};
use crate::scene_ir::{SceneIrDocument, SceneIrNode, TranspileError};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParityReport {
    pub views: Vec<ViewParityMetrics>,
    pub thermal_sanity_passed: bool,
    pub all_passed: bool,
}

fn node_is_foliage(n: &SceneIrNode) -> bool {
    let idl = n.id.to_ascii_lowercase();
    let uril = n.asset_uri.to_ascii_lowercase();
    idl.contains("canopy") || idl.contains("leaf") || idl.contains("foliage")
        || uril.contains("leaf") || uril.contains("canopy")
        || n.morphology_traits.iter().any(|t| t == "DoubleSidedAlphaCutoutTranslucency")
}

fn node_to_fixed(n: &SceneIrNode) -> FixedNode {
    let c = [
        n.aabb_min[0].saturating_add(n.aabb_max[0]).div_i64(2).to_q16(),
        n.aabb_min[1].saturating_add(n.aabb_max[1]).div_i64(2).to_q16(),
        n.aabb_min[2].saturating_add(n.aabb_max[2]).div_i64(2).to_q16(),
    ];
    let h = [
        n.aabb_max[0].saturating_sub(n.aabb_min[0]).div_i64(2).to_q16().max(Q16_ONE / 20),
        n.aabb_max[1].saturating_sub(n.aabb_min[1]).div_i64(2).to_q16().max(Q16_ONE / 20),
        n.aabb_max[2].saturating_sub(n.aabb_min[2]).div_i64(2).to_q16().max(Q16_ONE / 20),
    ];
    let is_foliage_cutout = node_is_foliage(n);
    let cutout_active = n.morphology_traits.iter().any(|t| t == "DoubleSidedAlphaCutoutTranslucency");
    FixedNode {
        center_q16: c,
        half_extents_q16: h,
        quat_q16: [
            n.quat_xyzw[0].to_q16(), n.quat_xyzw[1].to_q16(),
            n.quat_xyzw[2].to_q16(), n.quat_xyzw[3].to_q16(),
        ],
        normal_sign: if n.normal_sign.unwrap_or(Micro::ONE).0 < 0 { -1 } else { 1 },
        albedo_bps: n.emf_tensor[0].to_bps_rounded(),
        absorptivity_bps: n.emf_tensor[1].to_bps_rounded(),
        emissivity_bps: n.emf_tensor[2].to_bps_rounded(),
        transmittance_bps: n.emf_tensor[3].to_bps_rounded(),
        specific_heat_j_kg_k: n.emf_tensor[4].to_int_rounded().max(0),
        is_foliage_cutout,
        cutout_active,
    }
}

fn scene_sun_dir_q16(doc: &SceneIrDocument) -> [i64; 3] {
    match doc.lights.first() {
        Some(l) => [l.direction[0].neg().to_q16(), l.direction[1].neg().to_q16(), l.direction[2].neg().to_q16()],
        None => [(Q16_ONE * 45) / 100, (Q16_ONE * 80) / 100, (Q16_ONE * 40) / 100],
    }
}

pub fn render_4_views(doc: &SceneIrDocument, side: usize) -> Vec<ViewFrameBuffer> {
    let fixed: Vec<FixedNode> = doc.nodes.iter().map(node_to_fixed).collect();
    let rig = build_camera_rig(&fixed, scene_sun_dir_q16(doc));
    render_4_views_fixed(&fixed, &rig, side)
}

pub fn verify_thermal_response_sanity(doc: &SceneIrDocument) -> Result<(), TranspileError> {
    if doc.nodes.is_empty() {
        return Err(TranspileError::ParityGateFailed("empty scene rejected by thermal gate".into()));
    }
    let irr_wm2 = doc.lights.iter().map(|l| l.irradiance_wm2.to_int_rounded().max(0)).max().unwrap_or(1_000).max(1_000);
    let fixed: Vec<FixedNode> = doc.nodes.iter().map(node_to_fixed).collect();
    let mut non_vacuous_checks = 0usize;
    for (n, f) in doc.nodes.iter().zip(fixed.iter()) {
        let e = n.emf_tensor;
        if [e[0], e[1], e[2], e[3]].iter().any(|c| c.0 < 0 || c.0 > MICRO_SCALE) {
            return Err(TranspileError::InvalidEmfTensor { id: n.id.clone(), reason: "optical component out of [0, 1]" });
        }
        let rad_sum_micro = e[0].0 as i128 + e[1].0 as i128 + e[3].0 as i128;
        if rad_sum_micro <= 0 || rad_sum_micro > MICRO_SCALE as i128 || f.specific_heat_j_kg_k <= 0 {
            return Err(TranspileError::InvalidEmfTensor { id: n.id.clone(), reason: "thermal bounds invalid" });
        }
        if f.transmittance_bps < 1_000 && f.albedo_bps >= 7_000 && f.absorptivity_bps > 3_000 {
            return Err(TranspileError::InvalidEmfTensor { id: n.id.clone(), reason: "high-albedo over-absorptive" });
        }
        if f.transmittance_bps < 1_000 && f.albedo_bps <= 2_500 && f.absorptivity_bps < 3_500 {
            return Err(TranspileError::InvalidEmfTensor { id: n.id.clone(), reason: "dark surface inverted absorptivity" });
        }
        if f.absorptivity_bps >= 100 {
            let dt = transient_solar_heating_delta_mk(f, irr_wm2);
            let half_abs = FixedNode { absorptivity_bps: f.absorptivity_bps / 2, ..f.clone() };
            let dt_half = transient_solar_heating_delta_mk(&half_abs, irr_wm2);
            if dt <= 0 || dt <= dt_half {
                return Err(TranspileError::ParityGateFailed(format!("non-monotone solar heating on {}", n.id)));
            }
            non_vacuous_checks += 1;
        }
    }
    if non_vacuous_checks == 0 {
        return Err(TranspileError::ParityGateFailed("vacuous thermal scene has zero absorptive nodes".into()));
    }
    for (dn, df) in doc.nodes.iter().zip(fixed.iter()).filter(|(_, f)| f.albedo_bps <= 3_000 && f.transmittance_bps < 1_000) {
        let dark_dt = transient_solar_heating_delta_mk(df, irr_wm2);
        for (bn, bf) in doc.nodes.iter().zip(fixed.iter()).filter(|(_, f)| f.albedo_bps >= 6_500 && f.transmittance_bps < 1_000) {
            let bright_dt = transient_solar_heating_delta_mk(bf, irr_wm2);
            if dark_dt <= bright_dt {
                return Err(TranspileError::ParityGateFailed(format!(
                    "inverted transient thermal response: {} ({dark_dt} mK) <= {} ({bright_dt} mK)", dn.id, bn.id
                )));
            }
        }
    }
    Ok(())
}

/// Runs the zero-float `64x64` 4-view parity gate sharing the reference camera rig across
/// both scenes, rejecting empty silhouettes, inverted normals on either buffer, broken cutouts,
/// axis flips, and vacuous or inverted `.emf` transient heating.
pub fn run_4_view_parity_gate(
    reference: &SceneIrDocument,
    candidate: &SceneIrDocument,
) -> Result<ParityReport, TranspileError> {
    if reference.nodes.is_empty() || candidate.nodes.is_empty() {
        return Err(TranspileError::ParityGateFailed("empty scene silhouette rejected".into()));
    }
    let ref_fixed: Vec<FixedNode> = reference.nodes.iter().map(node_to_fixed).collect();
    let cand_fixed: Vec<FixedNode> = candidate.nodes.iter().map(node_to_fixed).collect();
    let rig = build_camera_rig(&ref_fixed, scene_sun_dir_q16(reference));
    let ref_views = render_4_views_fixed(&ref_fixed, &rig, PARITY_RASTER_SIDE);
    let cand_views = render_4_views_fixed(&cand_fixed, &rig, PARITY_RASTER_SIDE);
    let views: Vec<ViewParityMetrics> = ref_views.iter().zip(cand_views.iter()).map(|(a, b)| compare_view_buffers(a, b)).collect();
    let thermal_ok = verify_thermal_response_sanity(candidate).is_ok();
    let all_passed = thermal_ok && views.iter().all(|v| v.passed);
    let report = ParityReport { views, thermal_sanity_passed: thermal_ok, all_passed };
    if !report.all_passed {
        return Err(TranspileError::ParityGateFailed("4-view zero-float parity or thermal sanity failed".into()));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;
    use alloc::vec;
    use crate::scene_ir::{normalize_scene_ir, validate_anti_substitution, EpistemicMaturity, ScaffoldSourceKind, SceneIrCohort, SceneIrLight, SceneIrPulseRule};

    const fn m(v: i64) -> Micro { Micro::from_micro(v) }

    fn make_node(
        id: String, p: [Micro; 3], euler: Option<[Micro; 3]>, quat: [Micro; 4],
        mn: [Micro; 3], mx: [Micro; 3], emf: [Micro; 8], uri: &str,
        bio: Option<&str>, sp: Option<&str>, tr: Vec<String>,
    ) -> SceneIrNode {
        SceneIrNode {
            id, position: p, euler_xyz: euler, quat_xyzw: quat,
            scale: [Micro::ONE, Micro::ONE, Micro::ONE], aabb_min: mn, aabb_max: mx, emf_tensor: emf,
            asset_uri: uri.into(),
            ontology_uri: if bio.is_some() {
                "http://purl.obolibrary.org/obo/NCBITaxon_13401".into()
            } else {
                "http://purl.obolibrary.org/obo/ENVO_01000253".into()
            },
            inline_vertex_count: 0, normal_sign: None, biological_class: bio.map(Into::into),
            taxon_or_species: sp.map(Into::into), morphology_traits: tr,
            rdf_types: if bio.is_some() {
                vec!["biosphere:AngiospermTree".into()]
            } else {
                vec!["env:GeologicalOutcrop".into()]
            },
            joint_limits: vec![],
        }
    }

    fn make_scene_pair(idx: usize) -> (SceneIrDocument, SceneIrDocument) {
        let bx = m(((idx as i64) + 1) * 250_000);
        let by = m(-500_000 - ((idx as i64) % 5) * 100_000);
        let bz = m(1_500_000 + ((idx as i64) % 4) * 200_000);
        let r = m(800_000);
        let angle = m((idx as i64) * 110_000);
        let half = angle.div_i64(2);
        let (s, c) = (half.sin_micro(), half.cos_micro());
        let (euler, target_quat) = match idx % 3 {
            0 => ([Micro::ZERO, Micro::ZERO, angle], [Micro::ZERO, s, Micro::ZERO, c]),
            1 => ([angle, Micro::ZERO, Micro::ZERO], [s, Micro::ZERO, Micro::ZERO, c]),
            _ => ([Micro::ZERO, angle, Micro::ZERO], [Micro::ZERO, Micro::ZERO, s.neg(), c]),
        };
        let target_quat = crate::scene_ir::normalize_quat(target_quat, "target").unwrap();
        let dx = m(2_200_000);
        let euca_emf = [m(180_000), m(740_000), m(920_000), m(20_000), m(1_450_000_000), m(140_000), m(4_200_000), m(293_150_000)];
        let qtz_emf = [m(780_000), m(150_000), m(850_000), m(10_000), m(790_000_000), m(1_400_000), m(3_800_000), m(293_150_000)];
        let traits = vec!["PendulousFalcateLanceolate".into(), "DoubleSidedAlphaCutoutTranslucency".into(), "SmoothRibboningMottled".into(), "GlaucousFinish".into()];
        let cohort = vec![SceneIrCohort {
            cohort_id: 2, name: "canopy_foliage".into(), diameter_min_m: m(12_000), diameter_max_m: m(55_000),
            matter_id: 7, asset_uri: "q42://hmc/flora/au/eucalyptus_leaf.m64#instances".into(),
            taxon_uri: "http://purl.obolibrary.org/obo/NCBITaxon_13401".into(),
            traits: vec!["PendulousFalcateLanceolate".into(), "GlaucousFinish".into()], wind_coupled: true,
        }];
        let src = SceneIrDocument {
            schema_version: "qualia.scene_ir/v1".into(), scene_id: format!("ref_scene_{idx:02}"),
            source_kind: ScaffoldSourceKind::BlenderHeadlessBpy, maturity: EpistemicMaturity::ComputedVerified,
            author_id: "did:qualia:author:01".into(), source_uri: format!("qualia://scaffolds/ref_{idx:02}.hmc"),
            license_uri: "https://github.com/mediaprophet/license".into(), coordinate_system: "z_up_blender".into(),
            behavioural_model_uri: "q42://cartridges/ethology/alpine_v1.hmc#p64".into(),
            lod_policy: "env:MatryoshkaProgressiveLoD".into(), teacher_cot: None, language_tag: None,
            requested_eucalyptus_cohort: true, requested_biological_classes: vec!["2n=22".into()],
            nodes: vec![
                make_node(format!("euca_canopy_{idx}"), [bx, by, bz], Some(euler), [Micro::ZERO, Micro::ZERO, Micro::ZERO, Micro::ONE],
                    [bx.saturating_sub(r), by.saturating_sub(r), bz.saturating_sub(r)],
                    [bx.saturating_add(r), by.saturating_add(r), bz.saturating_add(r)],
                    euca_emf, "q42://hmc/flora/au/eucalyptus_regnans.hmc#m64", Some("2n=22"), Some("Eucalyptus regnans"), traits.clone()),
                make_node(format!("quartz_{idx}"), [bx.saturating_add(dx), by, bz], Some(euler), [Micro::ZERO, Micro::ZERO, Micro::ZERO, Micro::ONE],
                    [bx.saturating_add(dx).saturating_sub(r), by.saturating_sub(r), bz.saturating_sub(r)],
                    [bx.saturating_add(dx).saturating_add(r), by.saturating_add(r), bz.saturating_add(r)],
                    qtz_emf, "q42://hmc/geology/quartz_ridge.hmc#m64", None, None, vec![]),
            ],
            cohorts: cohort.clone(),
            lights: vec![SceneIrLight { id: "sun_0".into(), position: [m(12_000_000), m(-10_000_000), m(24_000_000)], direction: [m(-400_000), m(350_000), m(-850_000)], color_rgb: [Micro::ONE, m(980_000), m(950_000)], irradiance_wm2: m(980_000_000), decay: 2 }],
            pulse_rules: vec![SceneIrPulseRule { name: "ridge_breeze".into(), mode: "aura".into(), target_cohort_id: 2, origin: [Micro::ZERO, Micro::ZERO, m(4_000_000)], influence_radius: m(40_000_000), wind_vector: [m(2_500_000), m(-500_000), Micro::ZERO], gust_hz: m(800_000), phase_rad: Micro::ZERO }],
        };
        let (ey, ez) = (bz, by.neg());
        let target = SceneIrDocument {
            coordinate_system: "y_up_etalon".into(),
            nodes: vec![
                make_node(format!("euca_canopy_{idx}"), [bx, ey, ez], None, target_quat,
                    [bx.saturating_sub(r), ey.saturating_sub(r), ez.saturating_sub(r)],
                    [bx.saturating_add(r), ey.saturating_add(r), ez.saturating_add(r)],
                    euca_emf, "q42://hmc/flora/au/eucalyptus_regnans.hmc#m64", Some("2n=22"), Some("Eucalyptus regnans"), traits),
                make_node(format!("quartz_{idx}"), [bx.saturating_add(dx), ey, ez], None, target_quat,
                    [bx.saturating_add(dx).saturating_sub(r), ey.saturating_sub(r), ez.saturating_sub(r)],
                    [bx.saturating_add(dx).saturating_add(r), ey.saturating_add(r), ez.saturating_add(r)],
                    qtz_emf, "q42://hmc/geology/quartz_ridge.hmc#m64", None, None, vec![]),
            ],
            cohorts: cohort,
            lights: vec![SceneIrLight { id: "sun_0".into(), position: [m(12_000_000), m(24_000_000), m(10_000_000)], direction: [m(-400_000), m(-850_000), m(-350_000)], color_rgb: [Micro::ONE, m(980_000), m(950_000)], irradiance_wm2: m(980_000_000), decay: 2 }],
            pulse_rules: vec![SceneIrPulseRule { name: "ridge_breeze".into(), mode: "aura".into(), target_cohort_id: 2, origin: [Micro::ZERO, m(4_000_000), Micro::ZERO], influence_radius: m(40_000_000), wind_vector: [m(2_500_000), Micro::ZERO, m(500_000)], gust_hz: m(800_000), phase_rad: Micro::ZERO }],
            ..src.clone()
        };
        (src, target)
    }

    #[test]
    fn benchmark_all_50_reference_scenes_pass_zero_float_64x64_parity() {
        for idx in 0..50 {
            let (mut src, target) = make_scene_pair(idx);
            normalize_scene_ir(&mut src).expect("normalize Blender Z-up Euler-XYZ");
            validate_anti_substitution(&src).expect("anti-sub");
            let rep = run_4_view_parity_gate(&target, &src).expect("independent Etalon Y-up parity");
            assert!(rep.all_passed && rep.thermal_sanity_passed && rep.views.len() == 4);
            assert!(rep.views.iter().all(|v| v.passed && v.ms_ssim_bps >= 9_900 && v.silhouette_iou_bps >= 9_990 && v.depth_iou_bps >= 9_990 && v.ref_foreground_pixels > 0), "idx={idx} views={:?}", rep.views);
        }
        // Negative: conifer-perturbed cohort taxon_uri MUST be rejected.
        let (mut conifer, _) = make_scene_pair(3);
        normalize_scene_ir(&mut conifer).unwrap();
        conifer.cohorts[0].taxon_uri = "https://ns.webcivics.net/biosphere/pinus_radiata".into();
        assert!(matches!(validate_anti_substitution(&conifer), Err(TranspileError::ConiferSubstitutionRejected(_))));
    }

    #[test]
    fn negative_axis_flip_inverted_normal_broken_cutout_thermal_and_empty() {
        let (mut base, target) = make_scene_pair(1);
        normalize_scene_ir(&mut base).unwrap();

        let mut flipped = base.clone();
        flipped.nodes[0].quat_xyzw = [Micro::ZERO, m(500_000), Micro::ZERO, m(866_025)];
        assert!(run_4_view_parity_gate(&target, &flipped).is_err());

        // Inverted normals on BOTH candidate AND reference buffer MUST fail.
        let mut bad_cand_nrm = base.clone();
        for n in &mut bad_cand_nrm.nodes { n.normal_sign = Some(Micro::ONE.neg()); }
        assert!(run_4_view_parity_gate(&target, &bad_cand_nrm).is_err());
        assert!(run_4_view_parity_gate(&bad_cand_nrm, &base).is_err());

        let mut broken_cutout = base.clone();
        broken_cutout.nodes[0].morphology_traits.retain(|t| t != "DoubleSidedAlphaCutoutTranslucency");
        assert!(run_4_view_parity_gate(&target, &broken_cutout).is_err());

        let mut bad_thermal = base.clone();
        bad_thermal.nodes[0].emf_tensor = [m(150_000), m(100_000), m(900_000), Micro::ZERO, m(1_450_000_000), m(140_000), m(4_200_000), m(293_150_000)];
        assert!(verify_thermal_response_sanity(&bad_thermal).is_err());

        // Single pure-mirror node MUST fail non-vacuous thermal check.
        let mut vacuous = base.clone();
        vacuous.nodes.truncate(1);
        vacuous.nodes[0].emf_tensor = [Micro::ONE, Micro::ZERO, Micro::ZERO, Micro::ZERO, m(1_000_000_000), Micro::ZERO, Micro::ONE, m(293_150_000)];
        assert!(verify_thermal_response_sanity(&vacuous).is_err());

        let mut empty = base.clone();
        empty.nodes.clear();
        assert!(run_4_view_parity_gate(&empty, &empty).is_err());
    }
}
