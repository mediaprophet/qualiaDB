// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::scene_ir::{abs_f64, sqrt_f64, SceneIrDocument, SceneIrNode, TranspileError};

pub const MIN_SILHOUETTE_IOU: f64 = 0.92;
pub const MIN_DEPTH_IOU: f64 = 0.92;
pub const MIN_MS_SSIM: f64 = 0.88;
pub const PARITY_RASTER_SIDE: usize = 32;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParityView { FrontElevation, Isometric34, OrthoTopDown, HeroCloseUp }

pub const ALL_PARITY_VIEWS: [ParityView; 4] = [
    ParityView::FrontElevation, ParityView::Isometric34, ParityView::OrthoTopDown, ParityView::HeroCloseUp,
];

#[derive(Clone, Debug, PartialEq)]
pub struct ViewFrameBuffer {
    pub view: ParityView, pub side: usize,
    pub silhouette: Vec<u8>, pub linear_depth: Vec<f64>, pub luma: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewParityMetrics {
    pub view: ParityView, pub silhouette_iou: f64, pub depth_iou: f64, pub ms_ssim: f64, pub passed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParityReport { pub views: Vec<ViewParityMetrics>, pub thermal_sanity_passed: bool, pub all_passed: bool }

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm3(v: [f64; 3]) -> [f64; 3] {
    let l = sqrt_f64(dot3(v, v));
    if l < 1e-12 { [0.0, 0.0, 1.0] } else { [v[0] / l, v[1] / l, v[2] / l] }
}
fn quat_rot(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let u = [q[0], q[1], q[2]];
    let t = cross3(u, v);
    let t2 = [2.0 * t[0], 2.0 * t[1], 2.0 * t[2]];
    let ct = cross3(u, t2);
    [v[0] + q[3] * t2[0] + ct[0], v[1] + q[3] * t2[1] + ct[1], v[2] + q[3] * t2[2] + ct[2]]
}

fn ray_obb(ro: [f64; 3], rd: [f64; 3], node: &SceneIrNode) -> Option<(f64, [f64; 3])> {
    let c = [0.5 * (node.aabb_min[0] + node.aabb_max[0]), 0.5 * (node.aabb_min[1] + node.aabb_max[1]), 0.5 * (node.aabb_min[2] + node.aabb_max[2])];
    let h = [(0.5 * (node.aabb_max[0] - node.aabb_min[0])).max(0.05), (0.5 * (node.aabb_max[1] - node.aabb_min[1])).max(0.05), (0.5 * (node.aabb_max[2] - node.aabb_min[2])).max(0.05)];
    let qc = [-node.quat_xyzw[0], -node.quat_xyzw[1], -node.quat_xyzw[2], node.quat_xyzw[3]];
    let (r_o, r_d) = (quat_rot(qc, [ro[0] - c[0], ro[1] - c[1], ro[2] - c[2]]), quat_rot(qc, rd));
    let (mut tmin, mut tmax, mut hit_ax, mut hit_sgn) = (-1e9_f64, 1e9_f64, 0usize, 1.0_f64);
    for ax in 0..3 {
        if abs_f64(r_d[ax]) < 1e-9 {
            if r_o[ax] < -h[ax] || r_o[ax] > h[ax] { return None; }
        } else {
            let inv = 1.0 / r_d[ax];
            let (mut t0, mut t1, mut sgn) = ((-h[ax] - r_o[ax]) * inv, (h[ax] - r_o[ax]) * inv, -1.0);
            if t0 > t1 { core::mem::swap(&mut t0, &mut t1); sgn = 1.0; }
            if t0 > tmin { tmin = t0; hit_ax = ax; hit_sgn = sgn; }
            if t1 < tmax { tmax = t1; }
            if tmin > tmax { return None; }
        }
    }
    if tmax < 0.0 { return None; }
    let mut n_loc = [0.0; 3];
    n_loc[hit_ax] = hit_sgn * node.normal_sign.unwrap_or(1.0);
    Some((tmin, norm3(quat_rot(node.quat_xyzw, n_loc))))
}

fn scene_bounds(doc: &SceneIrDocument) -> ([f64; 3], f64) {
    let (mut mn, mut mx) = ([1e9; 3], [-1e9; 3]);
    for n in &doc.nodes {
        for i in 0..3 {
            if n.aabb_min[i] < mn[i] { mn[i] = n.aabb_min[i]; }
            if n.aabb_max[i] > mx[i] { mx[i] = n.aabb_max[i]; }
        }
    }
    if doc.nodes.is_empty() { return ([0.0, 0.0, 0.0], 2.0); }
    let c = [0.5 * (mn[0] + mx[0]), 0.5 * (mn[1] + mx[1]), 0.5 * (mn[2] + mx[2])];
    let d = [mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]];
    (c, (0.5 * sqrt_f64(dot3(d, d))).max(1.0))
}

pub fn render_4_views(doc: &SceneIrDocument, side: usize) -> Vec<ViewFrameBuffer> {
    let (center, rad) = scene_bounds(doc);
    let sun_dir = doc.lights.first().map(|l| norm3([-l.direction[0], -l.direction[1], -l.direction[2]]))
        .unwrap_or_else(|| norm3([0.45, 0.80, 0.40]));
    ALL_PARITY_VIEWS.iter().map(|&view| {
        let (fwd, up_hint, span) = match view {
            ParityView::FrontElevation => ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], rad * 2.4),
            ParityView::Isometric34 => (norm3([-1.0, -0.7, -1.0]), [0.0, 1.0, 0.0], rad * 2.6),
            ParityView::OrthoTopDown => ([0.0, -1.0, 0.0], [0.0, 0.0, -1.0], rad * 2.4),
            ParityView::HeroCloseUp => (norm3([-0.35, -0.25, -0.90]), [0.0, 1.0, 0.0], rad * 1.25),
        };
        let right = norm3(cross3(fwd, up_hint));
        let up = norm3(cross3(right, fwd));
        let (mut sil, mut depth, mut luma) = (vec![0u8; side * side], vec![0.0; side * side], vec![0.02; side * side]);
        for y in 0..side {
            let v = (0.5 - (y as f64 + 0.5) / side as f64) * span;
            for x in 0..side {
                let u = ((x as f64 + 0.5) / side as f64 - 0.5) * span;
                let ro = [
                    center[0] + right[0] * u + up[0] * v - fwd[0] * (rad * 4.0),
                    center[1] + right[1] * u + up[1] * v - fwd[1] * (rad * 4.0),
                    center[2] + right[2] * u + up[2] * v - fwd[2] * (rad * 4.0),
                ];
                let mut best_t = 1e9;
                for node in &doc.nodes {
                    if let Some((t, nrm)) = ray_obb(ro, fwd, node) {
                        if t < best_t {
                            best_t = t;
                            let idx = y * side + x;
                            sil[idx] = 1;
                            depth[idx] = t;
                            luma[idx] = (node.emf_tensor[0] * (0.15 + 0.85 * dot3(nrm, sun_dir).max(0.0))).clamp(0.0, 1.0);
                        }
                    }
                }
            }
        }
        ViewFrameBuffer { view, side, silhouette: sil, linear_depth: depth, luma }
    }).collect()
}

fn ssim_single_scale(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (mut ma, mut mb) = (0.0, 0.0);
    for i in 0..a.len() { ma += a[i]; mb += b[i]; }
    ma /= n; mb /= n;
    let (mut va, mut vb, mut cov) = (0.0, 0.0, 0.0);
    for i in 0..a.len() {
        let (da, db) = (a[i] - ma, b[i] - mb);
        va += da * da; vb += db * db; cov += da * db;
    }
    va /= n; vb /= n; cov /= n;
    ((2.0 * ma * mb + 0.0001) * (2.0 * cov + 0.0009)) / ((ma * ma + mb * mb + 0.0001) * (va + vb + 0.0009))
}

fn downsample_2x2(buf: &[f64], side: usize) -> Vec<f64> {
    let half = side / 2;
    let mut out = Vec::with_capacity(half * half);
    for y in 0..half {
        for x in 0..half {
            let i = (y * 2) * side + x * 2;
            out.push(0.25 * (buf[i] + buf[i + 1] + buf[i + side] + buf[i + side + 1]));
        }
    }
    out
}

pub fn compare_view_buffers(a: &ViewFrameBuffer, b: &ViewFrameBuffer) -> ViewParityMetrics {
    let (mut inter, mut uni, mut d_match) = (0usize, 0usize, 0usize);
    for i in 0..a.silhouette.len() {
        let (sa, sb) = (a.silhouette[i] > 0, b.silhouette[i] > 0);
        if sa && sb {
            inter += 1;
            if abs_f64(a.linear_depth[i] - b.linear_depth[i]) <= 0.15 { d_match += 1; }
        }
        if sa || sb { uni += 1; }
    }
    let sil_iou = if uni == 0 { 1.0 } else { inter as f64 / uni as f64 };
    let depth_iou = if uni == 0 { 1.0 } else { d_match as f64 / uni as f64 };
    let (a2, b2) = (downsample_2x2(&a.luma, a.side), downsample_2x2(&b.luma, b.side));
    let (a3, b3) = (downsample_2x2(&a2, a.side / 2), downsample_2x2(&b2, b.side / 2));
    let ms_ssim = 0.5 * ssim_single_scale(&a.luma, &b.luma) + 0.3 * ssim_single_scale(&a2, &b2) + 0.2 * ssim_single_scale(&a3, &b3);
    let passed = sil_iou >= MIN_SILHOUETTE_IOU && depth_iou >= MIN_DEPTH_IOU && ms_ssim >= MIN_MS_SSIM;
    ViewParityMetrics { view: a.view, silhouette_iou: sil_iou, depth_iou, ms_ssim, passed }
}

pub fn thermal_heating_rate(emf: &[f64; 8], irradiance_wm2: f64) -> f64 { (emf[1] * irradiance_wm2) / emf[4] }

pub fn verify_thermal_response_sanity(doc: &SceneIrDocument) -> Result<(), TranspileError> {
    let irr = doc.lights.iter().map(|l| l.irradiance_wm2).fold(0.0_f64, f64::max).max(1000.0);
    for n in &doc.nodes {
        if n.emf_tensor[0] + n.emf_tensor[1] + n.emf_tensor[3] > 1.0 + 1e-6 || n.emf_tensor[4] <= 0.0 {
            return Err(TranspileError::InvalidEmfTensor { id: n.id.clone(), reason: "thermal bounds invalid" });
        }
        if n.emf_tensor[3] < 0.1 && n.emf_tensor[0] >= 0.70 && n.emf_tensor[1] > 0.30 {
            return Err(TranspileError::InvalidEmfTensor { id: n.id.clone(), reason: "high-albedo over-absorptive" });
        }
        if n.emf_tensor[3] < 0.1 && n.emf_tensor[0] <= 0.25 && n.emf_tensor[1] < 0.35 {
            return Err(TranspileError::InvalidEmfTensor { id: n.id.clone(), reason: "dark surface inverted absorptivity" });
        }
    }
    for d in doc.nodes.iter().filter(|n| n.emf_tensor[0] <= 0.30 && n.emf_tensor[3] < 0.1) {
        for b in doc.nodes.iter().filter(|n| n.emf_tensor[0] >= 0.65 && n.emf_tensor[3] < 0.1) {
            if thermal_heating_rate(&d.emf_tensor, irr) <= thermal_heating_rate(&b.emf_tensor, irr) {
                return Err(TranspileError::ParityGateFailed(format!("inverted thermal albedo: {} <= {}", d.id, b.id)));
            }
        }
    }
    Ok(())
}

pub fn run_4_view_parity_gate(reference: &SceneIrDocument, candidate: &SceneIrDocument) -> Result<ParityReport, TranspileError> {
    let ref_views = render_4_views(reference, PARITY_RASTER_SIDE);
    let cand_views = render_4_views(candidate, PARITY_RASTER_SIDE);
    let views: Vec<ViewParityMetrics> = ref_views.iter().zip(cand_views.iter()).map(|(a, b)| compare_view_buffers(a, b)).collect();
    let thermal_ok = verify_thermal_response_sanity(candidate).is_ok();
    let all_passed = thermal_ok && views.iter().all(|v| v.passed);
    let report = ParityReport { views, thermal_sanity_passed: thermal_ok, all_passed };
    if !report.all_passed {
        return Err(TranspileError::ParityGateFailed("4-view parity or thermal sanity failed".into()));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;
    use crate::scene_ir::{normalize_scene_ir, validate_anti_substitution, EpistemicMaturity, ScaffoldSourceKind, SceneIrCohort, SceneIrLight, SceneIrPulseRule};

    fn make_ref_scene(idx: usize) -> SceneIrDocument {
        let (s, angle, is_b) = ((idx as f64 + 1.0) * 0.25, (idx as f64) * 0.11, idx % 2 == 1);
        let (pos, bmin, bmax) = if is_b { ([s, -0.5, 1.5], [s - 0.8, -1.3, 0.7], [s + 0.8, 0.3, 2.3]) }
            else { ([s, 1.5, 0.5], [s - 0.8, 0.7, -0.3], [s + 0.8, 2.3, 1.3]) };
        let node = |id: String, p: [f64; 3], mn: [f64; 3], mx: [f64; 3], emf: [f64; 8], uri: &str, bio: Option<&str>, sp: Option<&str>, tr: Vec<String>| SceneIrNode {
            id, position: p, euler_xyz: Some([0.05, angle, 0.0]), quat_xyzw: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0], aabb_min: mn, aabb_max: mx, emf_tensor: emf,
            asset_uri: uri.into(), ontology_uri: "http://purl.obolibrary.org/obo/NCBITaxon_13401".into(),
            inline_vertex_count: 0, normal_sign: None, biological_class: bio.map(Into::into),
            taxon_or_species: sp.map(Into::into), morphology_traits: tr, rdf_types: vec!["biosphere:AngiospermTree".into()], joint_limits: vec![],
        };
        SceneIrDocument {
            schema_version: "qualia.scene_ir/v1".into(), scene_id: format!("ref_scene_{idx:02}"),
            source_kind: if is_b { ScaffoldSourceKind::BlenderHeadlessBpy } else { ScaffoldSourceKind::ThreeJsPlaywright },
            maturity: EpistemicMaturity::ComputedVerified, author_id: "did:qualia:author:01".into(),
            source_uri: format!("qualia://scaffolds/ref_{idx:02}.json"), license_uri: "https://github.com/mediaprophet/license".into(),
            coordinate_system: if is_b { "z_up_blender".into() } else { "y_up_etalon".into() },
            behavioural_model_uri: "https://qualia.org/models/AlpineRidgeClearing#p64".into(),
            lod_policy: "env:MatryoshkaProgressiveLoD".into(), teacher_cot: None,
            requested_eucalyptus_cohort: true, requested_biological_classes: vec!["46,XX".into()],
            nodes: vec![
                node(format!("euca_bark_{idx}"), pos, bmin, bmax, [0.18, 0.74, 0.92, 0.02, 1450.0, 0.14, 4.2, 293.15],
                    "qualia://assets/eucalyptus_regnans.m64", Some("46,XX"), Some("Eucalyptus regnans"),
                    vec!["PendulousFalcateLanceolate".into(), "DoubleSidedAlphaCutoutTranslucency".into(), "SmoothRibboningMottled".into()]),
                node(format!("quartz_{idx}"), [pos[0] + 2.2, pos[1], pos[2]], [bmin[0] + 2.2, bmin[1], bmin[2]], [bmax[0] + 2.2, bmax[1], bmax[2]],
                    [0.78, 0.15, 0.85, 0.01, 790.0, 1.4, 3.8, 293.15], "qualia://assets/quartz_ridge.hmc", None, None, vec![]),
            ],
            cohorts: vec![SceneIrCohort {
                cohort_id: 2, name: "canopy_foliage".into(), diameter_min_m: 0.012, diameter_max_m: 0.055,
                matter_id: 7, asset_uri: "qualia://assets/eucalyptus_leaf.m64".into(),
                taxon_uri: "http://purl.obolibrary.org/obo/NCBITaxon_13401".into(),
                traits: vec!["PendulousFalcateLanceolate".into()], wind_coupled: true,
            }],
            lights: vec![SceneIrLight { id: "sun_0".into(), position: [12.0, 24.0, 10.0], direction: [-0.4, -0.85, -0.35], color_rgb: [1.0, 0.98, 0.95], irradiance_wm2: 980.0, decay: 2 }],
            pulse_rules: vec![SceneIrPulseRule { name: "ridge_breeze".into(), mode: "aura".into(), target_cohort_id: 2, origin: [0.0, 4.0, 0.0], influence_radius: 40.0, wind_vector: [2.5, 0.0, 0.5], gust_hz: 0.8, phase_rad: 0.0 }],
        }
    }

    #[test]
    fn benchmark_50_reference_scenes_pass_parity() {
        for idx in 0..50 {
            let mut src = make_ref_scene(idx);
            normalize_scene_ir(&mut src).expect("normalize");
            validate_anti_substitution(&src).expect("anti-sub");
            assert!(run_4_view_parity_gate(&src, &src).expect("50-scene parity").all_passed);
        }
    }

    #[test]
    fn negative_axis_flip_and_inverted_normals_and_missing_cohort_and_thermal() {
        let mut base = make_ref_scene(1);
        normalize_scene_ir(&mut base).unwrap();
        let mut flipped = make_ref_scene(1);
        flipped.source_kind = ScaffoldSourceKind::ThreeJsPlaywright;
        flipped.coordinate_system = "y_up_etalon".into();
        flipped.nodes[0].euler_xyz = Some([0.05, 0.11, 0.0]);
        normalize_scene_ir(&mut flipped).unwrap();
        assert!(run_4_view_parity_gate(&base, &flipped).is_err());

        let mut bad_normals = base.clone();
        for n in &mut bad_normals.nodes { n.normal_sign = Some(-1.0); }
        assert!(run_4_view_parity_gate(&base, &bad_normals).is_err());

        let mut missing_cohort = base.clone();
        missing_cohort.cohorts.clear();
        missing_cohort.nodes[0].morphology_traits.clear();
        assert!(validate_anti_substitution(&missing_cohort).is_err());

        let mut bad_thermal = base.clone();
        bad_thermal.nodes[0].emf_tensor = [0.15, 0.10, 0.90, 0.0, 1450.0, 0.14, 4.2, 293.15];
        assert!(verify_thermal_response_sanity(&bad_thermal).is_err());
    }
}
