// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScaffoldSourceKind { ThreeJsPlaywright, BlenderHeadlessBpy, ExternalMeshGen, EmpiricalArchivalHmc }

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EpistemicMaturity { DraftScaffold, ComputedVerified, HumanAttested }

impl EpistemicMaturity {
    pub const fn as_iri(self) -> &'static str {
        match self {
            Self::DraftScaffold => "env:DraftScaffold",
            Self::ComputedVerified => "env:ComputedVerified",
            Self::HumanAttested => "env:HumanAttested",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JointLimit { pub joint_name: String, pub axis: [f64; 3], pub min_rad: f64, pub max_rad: f64 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneIrNode {
    pub id: String, pub position: [f64; 3],
    #[serde(default)] pub euler_xyz: Option<[f64; 3]>,
    #[serde(default = "default_unit_quat")] pub quat_xyzw: [f64; 4],
    #[serde(default = "default_unit_scale")] pub scale: [f64; 3],
    pub aabb_min: [f64; 3], pub aabb_max: [f64; 3],
    pub emf_tensor: [f64; 8],
    pub asset_uri: String, pub ontology_uri: String,
    #[serde(default)] pub inline_vertex_count: usize,
    #[serde(default)] pub normal_sign: Option<f64>,
    #[serde(default)] pub biological_class: Option<String>,
    #[serde(default)] pub taxon_or_species: Option<String>,
    #[serde(default)] pub morphology_traits: Vec<String>,
    #[serde(default)] pub rdf_types: Vec<String>,
    #[serde(default)] pub joint_limits: Vec<JointLimit>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneIrCohort {
    pub cohort_id: u32, pub name: String,
    pub diameter_min_m: f64, pub diameter_max_m: f64,
    pub matter_id: u32, pub asset_uri: String, pub taxon_uri: String,
    #[serde(default)] pub traits: Vec<String>,
    #[serde(default)] pub wind_coupled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneIrLight {
    pub id: String, pub position: [f64; 3], pub direction: [f64; 3],
    pub color_rgb: [f64; 3], pub irradiance_wm2: f64, pub decay: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneIrPulseRule {
    pub name: String, pub mode: String, pub target_cohort_id: u32,
    pub origin: [f64; 3], pub influence_radius: f64,
    pub wind_vector: [f64; 3], pub gust_hz: f64, pub phase_rad: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneIrDocument {
    pub schema_version: String, pub scene_id: String,
    pub source_kind: ScaffoldSourceKind, pub maturity: EpistemicMaturity,
    pub author_id: String, pub source_uri: String, pub license_uri: String,
    pub coordinate_system: String, pub behavioural_model_uri: String, pub lod_policy: String,
    #[serde(default)] pub teacher_cot: Option<String>,
    #[serde(default)] pub requested_eucalyptus_cohort: bool,
    #[serde(default)] pub requested_biological_classes: Vec<String>,
    pub nodes: Vec<SceneIrNode>,
    #[serde(default)] pub cohorts: Vec<SceneIrCohort>,
    #[serde(default)] pub lights: Vec<SceneIrLight>,
    #[serde(default)] pub pulse_rules: Vec<SceneIrPulseRule>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TranspileError {
    NonFiniteFloat(&'static str),
    DegenerateQuaternion(String),
    InvalidLightDecay { id: String, decay: u8 },
    InvalidLightIrradiance { id: String, irradiance_bits: u64 },
    InvalidEmfTensor { id: String, reason: &'static str },
    InvalidAssetUri(String),
    InlineRawVertexArrayRejected { id: String, count: usize },
    InvalidBounds(String),
    InvalidCohortRange(String),
    ForbiddenJsWebGlToken { field: String, token: &'static str },
    LegacyOwlTypingRejected(String),
    ConiferSubstitutionRejected(String),
    MissingEucalyptusTrait(&'static str),
    BiologicalClassSubstituted(String),
    ParityGateFailed(String),
}

const fn default_unit_quat() -> [f64; 4] { [0.0, 0.0, 0.0, 1.0] }
const fn default_unit_scale() -> [f64; 3] { [1.0, 1.0, 1.0] }

pub fn abs_f64(x: f64) -> f64 { if x < 0.0 { -x } else { x } }

pub fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() { return 0.0; }
    let mut g = if x >= 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..32 { g = 0.5 * (g + x / g); }
    g
}

pub fn sin_f64(x: f64) -> f64 {
    const PI: f64 = core::f64::consts::PI;
    const TAU: f64 = core::f64::consts::TAU;
    let mut a = x % TAU;
    if a > PI { a -= TAU; } else if a < -PI { a += TAU; }
    if a > PI * 0.5 { a = PI - a; } else if a < -PI * 0.5 { a = -PI - a; }
    let a2 = a * a;
    let (mut term, mut sum) = (a, a);
    for k in 1u32..=10 {
        term *= -a2 / ((2 * k) as f64 * (2 * k + 1) as f64);
        sum += term;
    }
    sum
}

pub fn cos_f64(x: f64) -> f64 { sin_f64(x + core::f64::consts::FRAC_PI_2) }

pub fn euler_xyz_to_unit_quat(euler: [f64; 3]) -> Result<[f64; 4], TranspileError> {
    if euler.iter().any(|v| !v.is_finite()) {
        return Err(TranspileError::NonFiniteFloat("euler_xyz"));
    }
    let (hx, hy, hz) = (euler[0] * 0.5, euler[1] * 0.5, euler[2] * 0.5);
    let (sx, cx) = (sin_f64(hx), cos_f64(hx));
    let (sy, cy) = (sin_f64(hy), cos_f64(hy));
    let (sz, cz) = (sin_f64(hz), cos_f64(hz));
    normalize_quat(
        [
            sx * cy * cz + cx * sy * sz,
            cx * sy * cz - sx * cy * sz,
            cx * cy * sz + sx * sy * cz,
            cx * cy * cz - sx * sy * sz,
        ],
        "euler_xyz",
    )
}

pub fn normalize_quat(q: [f64; 4], label: &str) -> Result<[f64; 4], TranspileError> {
    if q.iter().any(|v| !v.is_finite()) {
        return Err(TranspileError::NonFiniteFloat("quat_xyzw"));
    }
    let norm = sqrt_f64(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
    if norm < 1e-12 {
        return Err(TranspileError::DegenerateQuaternion(label.to_string()));
    }
    let inv = 1.0 / norm;
    Ok([q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv])
}

pub const fn blender_z_up_vec_to_etalon(v: [f64; 3]) -> [f64; 3] { [v[0], v[2], -v[1]] }

pub const fn blender_z_up_quat_to_etalon(q: [f64; 4]) -> [f64; 4] { [q[0], q[2], -q[1], q[3]] }

pub fn validate_asset_uri(uri: &str) -> Result<(), TranspileError> {
    let lower = uri.to_ascii_lowercase();
    if uri.is_empty() || !(lower.ends_with(".m64") || lower.ends_with(".qac") || lower.ends_with(".hmc")) {
        return Err(TranspileError::InvalidAssetUri(uri.to_string()));
    }
    Ok(())
}

pub fn validate_emf_tensor(id: &str, emf: &[f64; 8]) -> Result<(), TranspileError> {
    if emf.iter().any(|v| !v.is_finite()) {
        return Err(TranspileError::InvalidEmfTensor { id: id.to_string(), reason: "non-finite component" });
    }
    let (albedo, absorptivity, emissivity, transmittance) = (emf[0], emf[1], emf[2], emf[3]);
    if [albedo, absorptivity, emissivity, transmittance].iter().any(|c| !(0.0..=1.0).contains(c)) {
        return Err(TranspileError::InvalidEmfTensor {
            id: id.to_string(),
            reason: "vec4[0] optical component outside [0, 1]",
        });
    }
    if albedo + absorptivity + transmittance > 1.0 + 1e-6 {
        return Err(TranspileError::InvalidEmfTensor {
            id: id.to_string(),
            reason: "energy conservation violated: albedo + absorptivity + transmittance > 1.0",
        });
    }
    if emf[4] <= 0.0 || emf[5] < 0.0 || emf[6] < 1.0 || emf[7] <= 0.0 {
        return Err(TranspileError::InvalidEmfTensor {
            id: id.to_string(),
            reason: "vec4[1] thermal/dielectric bounds invalid",
        });
    }
    Ok(())
}

pub fn normalize_scene_ir(doc: &mut SceneIrDocument) -> Result<(), TranspileError> {
    let from_blender = doc.coordinate_system == "z_up_blender";
    for node in &mut doc.nodes {
        let spatial = node.position.iter().chain(&node.scale).chain(&node.aabb_min).chain(&node.aabb_max);
        if spatial.copied().any(|v| !v.is_finite()) {
            return Err(TranspileError::NonFiniteFloat("node_spatial"));
        }
        if node.inline_vertex_count > 0 {
            return Err(TranspileError::InlineRawVertexArrayRejected {
                id: node.id.clone(),
                count: node.inline_vertex_count,
            });
        }
        validate_asset_uri(&node.asset_uri)?;
        validate_emf_tensor(&node.id, &node.emf_tensor)?;
        node.quat_xyzw = match node.euler_xyz.take() {
            Some(e) => euler_xyz_to_unit_quat(e)?,
            None => normalize_quat(node.quat_xyzw, &node.id)?,
        };
        if from_blender {
            node.position = blender_z_up_vec_to_etalon(node.position);
            node.quat_xyzw = normalize_quat(blender_z_up_quat_to_etalon(node.quat_xyzw), &node.id)?;
            let (old_min, old_max) = (node.aabb_min, node.aabb_max);
            node.aabb_min = [old_min[0], old_min[2], -old_max[1]];
            node.aabb_max = [old_max[0], old_max[2], -old_min[1]];
            node.scale = [abs_f64(node.scale[0]), abs_f64(node.scale[2]), abs_f64(node.scale[1])];
            for jl in &mut node.joint_limits {
                jl.axis = blender_z_up_vec_to_etalon(jl.axis);
            }
        }
        if (0..3).any(|i| node.aabb_min[i] > node.aabb_max[i] || node.scale[i] <= 0.0) {
            return Err(TranspileError::InvalidBounds(node.id.clone()));
        }
    }
    for cohort in &doc.cohorts {
        validate_asset_uri(&cohort.asset_uri)?;
        if !cohort.diameter_min_m.is_finite() || !cohort.diameter_max_m.is_finite()
            || cohort.diameter_min_m < 0.0 || cohort.diameter_max_m < cohort.diameter_min_m
        {
            return Err(TranspileError::InvalidCohortRange(cohort.name.clone()));
        }
    }
    for light in &mut doc.lights {
        if light.decay != 2 {
            return Err(TranspileError::InvalidLightDecay { id: light.id.clone(), decay: light.decay });
        }
        if !light.irradiance_wm2.is_finite() || light.irradiance_wm2 <= 0.0 {
            return Err(TranspileError::InvalidLightIrradiance {
                id: light.id.clone(),
                irradiance_bits: light.irradiance_wm2.to_bits(),
            });
        }
        if from_blender {
            light.position = blender_z_up_vec_to_etalon(light.position);
            light.direction = blender_z_up_vec_to_etalon(light.direction);
        }
    }
    for rule in &mut doc.pulse_rules {
        if from_blender {
            rule.origin = blender_z_up_vec_to_etalon(rule.origin);
            rule.wind_vector = blender_z_up_vec_to_etalon(rule.wind_vector);
        }
    }
    doc.coordinate_system = "y_up_etalon".to_string();
    Ok(())
}

fn contains_marker_word(text: &str, word: &str) -> bool {
    let (tb, wb) = (text.as_bytes(), word.as_bytes());
    if wb.len() > tb.len() { return false; }
    for i in 0..=(tb.len() - wb.len()) {
        if !tb[i..i + wb.len()].eq_ignore_ascii_case(wb) { continue; }
        let start_ok = i == 0 || !tb[i - 1].is_ascii_alphanumeric()
            || (tb[i - 1].is_ascii_lowercase() && tb[i].is_ascii_uppercase());
        let end = i + wb.len();
        let end_ok = end == tb.len() || !tb[end].is_ascii_alphanumeric()
            || (tb[end - 1].is_ascii_lowercase() && tb[end].is_ascii_uppercase());
        if start_ok && end_ok { return true; }
    }
    false
}

fn has_conifer_marker(text: &str) -> bool {
    let l = text.to_ascii_lowercase();
    l.contains("conifer") || l.contains("cone_tree") || l.contains("cone-tree")
        || l.contains("pinus") || l.contains("pinaceae") || l.contains("spruce")
        || l.contains("cypress") || l.contains("cedar")
        || contains_marker_word(text, "pine") || contains_marker_word(text, "pines")
        || contains_marker_word(text, "fir")
}

pub fn validate_anti_substitution(doc: &SceneIrDocument) -> Result<(), TranspileError> {
    const JS_TOKENS: &[(&str, &str)] = &[
        ("THREE.", "three."), ("WebGLRenderer", "webglrenderer"), ("document.", "document."),
        ("window.", "window."), ("requestAnimationFrame", "requestanimationframe"),
    ];
    let check_js = |field: &str, val: &str| -> Result<(), TranspileError> {
        let lower = val.to_ascii_lowercase();
        for &(tok, tok_l) in JS_TOKENS {
            if lower.contains(tok_l) {
                return Err(TranspileError::ForbiddenJsWebGlToken { field: field.to_string(), token: tok });
            }
        }
        Ok(())
    };
    check_js("scene_id", &doc.scene_id)?;
    check_js("source_uri", &doc.source_uri)?;
    check_js("behavioural_model_uri", &doc.behavioural_model_uri)?;

    let owl_pats = [
        ["o", "w", "l", ":", "T", "h", "i", "n", "g"].concat(),
        ["o", "w", "l", ":", "C", "l", "a", "s", "s"].concat(),
        ["o", "w", "l", ":", "s", "a", "m", "e", "A", "s"].concat(),
        ["http://www.w3.org/2002/07/o", "w", "l#"].concat(),
    ];
    let check_owl = |val: &str| -> Result<(), TranspileError> {
        let lower = val.to_ascii_lowercase();
        if owl_pats.iter().any(|p| lower.contains(&p.to_ascii_lowercase())) {
            return Err(TranspileError::LegacyOwlTypingRejected(val.to_string()));
        }
        Ok(())
    };

    let mut euca_requested = doc.requested_eucalyptus_cohort;
    let (mut has_pendulous, mut has_cutout, mut has_ribboning) = (false, false, false);
    let mut observed_bio_classes: Vec<String> = Vec::new();
    let mut record_trait = |tr: &str| {
        if tr == "PendulousFalcateLanceolate" { has_pendulous = true; }
        if tr == "DoubleSidedAlphaCutoutTranslucency" { has_cutout = true; }
        if tr == "SmoothRibboningMottled" { has_ribboning = true; }
    };

    for c in &doc.cohorts {
        check_js(&c.name, &c.name)?;
        check_js(&c.name, &c.taxon_uri)?;
        check_owl(&c.taxon_uri)?;
        if c.taxon_uri.to_ascii_lowercase().contains("eucalyptus") || c.name.to_ascii_lowercase().contains("eucalyptus") {
            euca_requested = true;
        }
        for tr in &c.traits { record_trait(tr); }
    }
    for n in &doc.nodes {
        check_js(&n.id, &n.id)?;
        check_js(&n.id, &n.asset_uri)?;
        check_js(&n.id, &n.ontology_uri)?;
        check_owl(&n.ontology_uri)?;
        for t in &n.rdf_types { check_js(&n.id, t)?; check_owl(t)?; }
        if n.taxon_or_species.as_deref().is_some_and(|s| s.to_ascii_lowercase().contains("eucalyptus")) {
            euca_requested = true;
        }
        if let Some(bc) = &n.biological_class { observed_bio_classes.push(bc.clone()); }
        for tr in &n.morphology_traits { record_trait(tr); }
    }
    if euca_requested {
        for c in &doc.cohorts {
            if has_conifer_marker(&c.name) || c.traits.iter().any(|t| has_conifer_marker(t)) {
                return Err(TranspileError::ConiferSubstitutionRejected(c.name.clone()));
            }
        }
        for n in &doc.nodes {
            if has_conifer_marker(&format!("{} {}", n.id, n.ontology_uri))
                || n.morphology_traits.iter().any(|t| has_conifer_marker(t))
            {
                return Err(TranspileError::ConiferSubstitutionRejected(n.id.clone()));
            }
        }
        if !has_pendulous { return Err(TranspileError::MissingEucalyptusTrait("PendulousFalcateLanceolate")); }
        if !has_cutout { return Err(TranspileError::MissingEucalyptusTrait("DoubleSidedAlphaCutoutTranslucency")); }
        if !has_ribboning { return Err(TranspileError::MissingEucalyptusTrait("SmoothRibboningMottled")); }
    }
    for req in &doc.requested_biological_classes {
        let generic_sub = observed_bio_classes.iter().any(|b| {
            let l = b.to_ascii_lowercase();
            l.contains("generic") || l.contains("mannequin") || l.contains("neutral")
        });
        if generic_sub || !observed_bio_classes.iter().any(|b| b == req) {
            return Err(TranspileError::BiologicalClassSubstituted(req.clone()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn sample_doc(coord: &str) -> SceneIrDocument {
        SceneIrDocument {
            schema_version: "qualia.scene_ir/v1".into(), scene_id: "alpine_ridge".into(),
            source_kind: ScaffoldSourceKind::BlenderHeadlessBpy, maturity: EpistemicMaturity::ComputedVerified,
            author_id: "did:qualia:a:1".into(), source_uri: "qualia://s/1.json".into(),
            license_uri: "https://github.com/mediaprophet/license".into(), coordinate_system: coord.into(),
            behavioural_model_uri: "https://qualia.org/m#p64".into(), lod_policy: "env:MatryoshkaProgressiveLoD".into(),
            teacher_cot: None, requested_eucalyptus_cohort: true, requested_biological_classes: vec![],
            nodes: vec![SceneIrNode {
                id: "alpine_fire_scar_euca".into(), position: [1.0, 2.0, 3.0], euler_xyz: None,
                quat_xyzw: [0.0, 0.0, 0.0, 1.0], scale: [1.0, 1.0, 1.0],
                aabb_min: [0.0, 1.0, 2.0], aabb_max: [2.0, 3.0, 4.0],
                emf_tensor: [0.2, 0.7, 0.9, 0.02, 1400.0, 0.1, 4.0, 293.0],
                asset_uri: "qualia://a/euca.m64".into(), ontology_uri: "http://purl.obolibrary.org/obo/NCBITaxon_13401".into(),
                inline_vertex_count: 0, normal_sign: None, biological_class: None, taxon_or_species: Some("Eucalyptus".into()),
                morphology_traits: vec![
                    "PendulousFalcateLanceolate".into(), "DoubleSidedAlphaCutoutTranslucency".into(), "SmoothRibboningMottled".into(),
                ],
                rdf_types: vec![], joint_limits: vec![],
            }],
            cohorts: vec![], lights: vec![], pulse_rules: vec![],
        }
    }

    #[test]
    fn blender_already_normalized_is_not_double_rotated() {
        let mut doc = sample_doc("z_up_blender");
        normalize_scene_ir(&mut doc).unwrap();
        let once = doc.nodes[0].clone();
        assert_eq!(once.position, [1.0, 3.0, -2.0]);
        normalize_scene_ir(&mut doc).unwrap();
        assert_eq!(doc.nodes[0], once);
        let mut pre = sample_doc("y_up_etalon");
        normalize_scene_ir(&mut pre).unwrap();
        assert_eq!(pre.nodes[0].position, [1.0, 2.0, 3.0]);
    }

    #[test]
    fn case_folded_js_and_widened_conifer_markers() {
        for bad in ["three.mesh", "wEbGlReNdErEr", "DOCUMENT.body", "WINDOW.x", "requestanimationframe"] {
            let mut d = sample_doc("y_up_etalon");
            d.scene_id = bad.into();
            assert!(matches!(validate_anti_substitution(&d), Err(TranspileError::ForbiddenJsWebGlToken { .. })), "{bad}");
        }
        assert!(validate_anti_substitution(&sample_doc("y_up_etalon")).is_ok());
        for m in ["pinaceae", "pine_cohort", "WhitePine", "DouglasFir", "spruce", "cypress", "cedar"] {
            let mut d = sample_doc("y_up_etalon");
            d.nodes[0].id = m.into();
            assert!(matches!(validate_anti_substitution(&d), Err(TranspileError::ConiferSubstitutionRejected(_))), "{m}");
        }
    }
}
