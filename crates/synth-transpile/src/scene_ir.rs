// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::fixed_micro::{Micro, MICRO_SCALE};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScaffoldSourceKind { ThreeJsPlaywright, BlenderHeadlessBpy, ExternalMeshGen, EmpiricalArchivalHmc }

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EpistemicMaturity { DraftScaffold, ComputedVerified, HumanAttested }

impl EpistemicMaturity {
    pub const fn as_iri(self) -> &'static str {
        match self { Self::DraftScaffold => "env:DraftScaffold", Self::ComputedVerified => "env:ComputedVerified", Self::HumanAttested => "env:HumanAttested" }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JointLimit { pub joint_name: String, pub axis: [Micro; 3], pub min_rad: Micro, pub max_rad: Micro }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneIrNode {
    pub id: String, pub position: [Micro; 3],
    #[serde(default)] pub euler_xyz: Option<[Micro; 3]>,
    #[serde(default = "default_unit_quat")] pub quat_xyzw: [Micro; 4],
    #[serde(default = "default_unit_scale")] pub scale: [Micro; 3],
    pub aabb_min: [Micro; 3], pub aabb_max: [Micro; 3], pub emf_tensor: [Micro; 8],
    pub asset_uri: String, pub ontology_uri: String,
    #[serde(default)] pub inline_vertex_count: usize,
    #[serde(default)] pub normal_sign: Option<Micro>,
    #[serde(default)] pub biological_class: Option<String>,
    #[serde(default)] pub taxon_or_species: Option<String>,
    #[serde(default)] pub morphology_traits: Vec<String>,
    #[serde(default)] pub rdf_types: Vec<String>,
    #[serde(default)] pub joint_limits: Vec<JointLimit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneIrCohort {
    pub cohort_id: u32, pub name: String, pub diameter_min_m: Micro, pub diameter_max_m: Micro,
    pub matter_id: u32, pub asset_uri: String, pub taxon_uri: String,
    #[serde(default)] pub traits: Vec<String>, #[serde(default)] pub wind_coupled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneIrLight {
    pub id: String, pub position: [Micro; 3], pub direction: [Micro; 3],
    pub color_rgb: [Micro; 3], pub irradiance_wm2: Micro, pub decay: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneIrPulseRule {
    pub name: String, pub mode: String, pub target_cohort_id: u32,
    pub origin: [Micro; 3], pub influence_radius: Micro,
    pub wind_vector: [Micro; 3], pub gust_hz: Micro, pub phase_rad: Micro,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneIrDocument {
    pub schema_version: String, pub scene_id: String,
    pub source_kind: ScaffoldSourceKind, pub maturity: EpistemicMaturity,
    pub author_id: String, pub source_uri: String, pub license_uri: String,
    pub coordinate_system: String, pub behavioural_model_uri: String, pub lod_policy: String,
    #[serde(default)] pub teacher_cot: Option<String>,
    #[serde(default)] pub language_tag: Option<String>,
    #[serde(default)] pub requested_eucalyptus_cohort: bool,
    #[serde(default)] pub requested_biological_classes: Vec<String>,
    pub nodes: Vec<SceneIrNode>,
    #[serde(default)] pub cohorts: Vec<SceneIrCohort>,
    #[serde(default)] pub lights: Vec<SceneIrLight>,
    #[serde(default)] pub pulse_rules: Vec<SceneIrPulseRule>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TranspileError {
    InvalidNumericValue(&'static str), DegenerateQuaternion(String),
    InvalidLightDecay { id: String, decay: u8 },
    InvalidLightIrradiance { id: String, irradiance_micro: i64 },
    InvalidEmfTensor { id: String, reason: &'static str },
    InvalidAssetUri(String), InlineRawVertexArrayRejected { id: String, count: usize },
    InvalidBounds(String), InvalidCohortRange(String),
    ForbiddenJsWebGlToken { field: String, token: &'static str },
    LegacyOwlTypingRejected(String), ConiferSubstitutionRejected(String),
    MissingEucalyptusTrait(&'static str),
    MissingSpeciesTrait { species: &'static str, trait_name: &'static str },
    BiologicalClassSubstituted(String), ParityGateFailed(String),
}

const CANONICAL_FRAGMENTS: &[&str] = &["m64", "p64", "instances", "state64", "profile"];
const ALLOWED_URI_SCHEMES: &[&str] = &["qualia://", "q42://", "hmc://", "https://ns.webcivics.net/"];
const fn default_unit_quat() -> [Micro; 4] { [Micro::ZERO, Micro::ZERO, Micro::ZERO, Micro::ONE] }
const fn default_unit_scale() -> [Micro; 3] { [Micro::ONE, Micro::ONE, Micro::ONE] }

#[inline]
const fn mul3_micro(a: Micro, b: Micro, c: Micro) -> i128 {
    let p = (a.0 as i128) * (b.0 as i128) * (c.0 as i128);
    let den = (MICRO_SCALE as i128) * (MICRO_SCALE as i128);
    let q = (p.unsigned_abs() + (den as u128) / 2) / (den as u128);
    if p < 0 { -(q as i128) } else { q as i128 }
}

pub fn euler_xyz_to_unit_quat(euler: [Micro; 3]) -> Result<[Micro; 4], TranspileError> {
    let (hx, hy, hz) = (euler[0].div_i64(2), euler[1].div_i64(2), euler[2].div_i64(2));
    let ((sx, cx), (sy, cy), (sz, cz)) = ((hx.sin_micro(), hx.cos_micro()), (hy.sin_micro(), hy.cos_micro()), (hz.sin_micro(), hz.cos_micro()));
    normalize_quat([
        Micro((mul3_micro(sx, cy, cz) + mul3_micro(cx, sy, sz)) as i64),
        Micro((mul3_micro(cx, sy, cz) - mul3_micro(sx, cy, sz)) as i64),
        Micro((mul3_micro(cx, cy, sz) + mul3_micro(sx, sy, cz)) as i64),
        Micro((mul3_micro(cx, cy, cz) - mul3_micro(sx, sy, sz)) as i64),
    ], "euler_xyz")
}

pub fn normalize_quat(q: [Micro; 4], label: &str) -> Result<[Micro; 4], TranspileError> {
    let mut sq = 0i128;
    for v in q {
        let c = v.0 as i128;
        let term = c.checked_mul(c).ok_or(TranspileError::InvalidNumericValue("quat_xyzw"))?;
        sq = sq.checked_add(term).ok_or(TranspileError::InvalidNumericValue("quat_xyzw"))?;
    }
    let norm = Micro::isqrt_i128(sq);
    if norm == 0 { return Err(TranspileError::DegenerateQuaternion(label.to_string())); }
    let scale = |v: Micro| -> Micro {
        let n = (v.0 as i128) * (MICRO_SCALE as i128);
        let qv = (n.unsigned_abs() + (norm as u128) / 2) / (norm as u128);
        Micro(if n < 0 { -(qv as i64) } else { qv as i64 })
    };
    Ok([scale(q[0]), scale(q[1]), scale(q[2]), scale(q[3])])
}

pub const fn blender_z_up_vec_to_etalon(v: [Micro; 3]) -> [Micro; 3] { [v[0], v[2], v[1].neg()] }
pub const fn blender_z_up_quat_to_etalon(q: [Micro; 4]) -> [Micro; 4] { [q[0], q[2], q[1].neg(), q[3]] }

/// Accepts only `qualia://`, `q42://`, `hmc://`, or `https://ns.webcivics.net/` URIs with
/// zero traversal (`..`), zero whitespace/control chars, `.m64`/`.qac`/`.hmc` suffix, and
/// optional canonical fragment (`#m64`, `#p64`, `#instances`, `#state64`, `#profile`).
pub fn validate_asset_uri(uri: &str) -> Result<(), TranspileError> {
    if uri.is_empty() || uri.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') || uri.contains("..") {
        return Err(TranspileError::InvalidAssetUri(uri.to_string()));
    }
    let Some(scheme) = ALLOWED_URI_SCHEMES.iter().find(|s| uri.starts_with(*s)) else {
        return Err(TranspileError::InvalidAssetUri(uri.to_string()));
    };
    let rest = &uri[scheme.len()..];
    if rest.is_empty() { return Err(TranspileError::InvalidAssetUri(uri.to_string())); }
    let base = match rest.split_once('#') {
        Some((b, f)) => {
            if f.contains('#') || !CANONICAL_FRAGMENTS.contains(&f) { return Err(TranspileError::InvalidAssetUri(uri.to_string())); }
            b
        }
        None => rest,
    };
    let lower = base.to_ascii_lowercase();
    if !(lower.ends_with(".m64") || lower.ends_with(".qac") || lower.ends_with(".hmc")) {
        return Err(TranspileError::InvalidAssetUri(uri.to_string()));
    }
    Ok(())
}

/// Enforces exact `Micro` radiative conservation: `1 <= albedo + absorptivity + transmittance <= 1_000_000`.
pub fn validate_emf_tensor(id: &str, emf: &[Micro; 8]) -> Result<(), TranspileError> {
    let (albedo, absorptivity, emissivity, transmittance) = (emf[0], emf[1], emf[2], emf[3]);
    if [albedo, absorptivity, emissivity, transmittance].iter().any(|c| c.0 < 0 || c.0 > MICRO_SCALE) {
        return Err(TranspileError::InvalidEmfTensor { id: id.to_string(), reason: "vec4[0] optical component outside [0, 1]" });
    }
    let sum = albedo.0 as i128 + absorptivity.0 as i128 + transmittance.0 as i128;
    if sum <= 0 || sum > MICRO_SCALE as i128 {
        return Err(TranspileError::InvalidEmfTensor { id: id.to_string(), reason: "radiative energy conservation violated" });
    }
    if emf[4].0 <= 0 || emf[5].0 < 0 || emf[6].0 < MICRO_SCALE || emf[7].0 <= 0 {
        return Err(TranspileError::InvalidEmfTensor { id: id.to_string(), reason: "vec4[1] thermal/dielectric bounds invalid" });
    }
    Ok(())
}

pub fn normalize_scene_ir(doc: &mut SceneIrDocument) -> Result<(), TranspileError> {
    let from_blender = doc.coordinate_system == "z_up_blender";
    for node in &mut doc.nodes {
        if node.inline_vertex_count > 0 { return Err(TranspileError::InlineRawVertexArrayRejected { id: node.id.clone(), count: node.inline_vertex_count }); }
        if matches!(node.normal_sign, Some(ns) if ns.0 == 0) { return Err(TranspileError::InvalidNumericValue("normal_sign")); }
        validate_asset_uri(&node.asset_uri)?;
        validate_emf_tensor(&node.id, &node.emf_tensor)?;
        node.quat_xyzw = match node.euler_xyz.take() { Some(e) => euler_xyz_to_unit_quat(e)?, None => normalize_quat(node.quat_xyzw, &node.id)? };
        if from_blender {
            node.position = blender_z_up_vec_to_etalon(node.position);
            node.quat_xyzw = normalize_quat(blender_z_up_quat_to_etalon(node.quat_xyzw), &node.id)?;
            let (old_min, old_max) = (node.aabb_min, node.aabb_max);
            node.aabb_min = [old_min[0], old_min[2], old_max[1].neg()];
            node.aabb_max = [old_max[0], old_max[2], old_min[1].neg()];
            node.scale = [node.scale[0].abs(), node.scale[2].abs(), node.scale[1].abs()];
            for jl in &mut node.joint_limits { jl.axis = blender_z_up_vec_to_etalon(jl.axis); }
        }
        if (0..3).any(|i| node.aabb_min[i] > node.aabb_max[i] || node.scale[i].0 <= 0) { return Err(TranspileError::InvalidBounds(node.id.clone())); }
    }
    for c in &doc.cohorts {
        validate_asset_uri(&c.asset_uri)?;
        if c.diameter_min_m.0 < 0 || c.diameter_max_m < c.diameter_min_m { return Err(TranspileError::InvalidCohortRange(c.name.clone())); }
    }
    for l in &mut doc.lights {
        if l.decay != 2 { return Err(TranspileError::InvalidLightDecay { id: l.id.clone(), decay: l.decay }); }
        if l.irradiance_wm2.0 <= 0 { return Err(TranspileError::InvalidLightIrradiance { id: l.id.clone(), irradiance_micro: l.irradiance_wm2.0 }); }
        if from_blender { l.position = blender_z_up_vec_to_etalon(l.position); l.direction = blender_z_up_vec_to_etalon(l.direction); }
    }
    if from_blender {
        for r in &mut doc.pulse_rules { r.origin = blender_z_up_vec_to_etalon(r.origin); r.wind_vector = blender_z_up_vec_to_etalon(r.wind_vector); }
    }
    doc.coordinate_system = "y_up_etalon".to_string();
    Ok(())
}

fn contains_marker_word(text: &str, word: &str) -> bool {
    let (tb, wb) = (text.as_bytes(), word.as_bytes());
    if wb.len() > tb.len() { return false; }
    for i in 0..=(tb.len() - wb.len()) {
        if !tb[i..i + wb.len()].eq_ignore_ascii_case(wb) { continue; }
        let start_ok = i == 0 || !tb[i - 1].is_ascii_alphanumeric() || (tb[i - 1].is_ascii_lowercase() && tb[i].is_ascii_uppercase());
        let end = i + wb.len();
        let end_ok = end == tb.len() || !tb[end].is_ascii_alphanumeric() || (tb[end - 1].is_ascii_lowercase() && tb[end].is_ascii_uppercase());
        if start_ok && end_ok { return true; }
    }
    false
}

fn has_conifer_marker(text: &str) -> bool {
    let l = text.to_ascii_lowercase();
    l.contains("conifer") || l.contains("cone_tree") || l.contains("cone-tree")
        || l.contains("pinus") || l.contains("pinaceae") || l.contains("spruce")
        || l.contains("cypress") || l.contains("cedar")
        || contains_marker_word(text, "pine") || contains_marker_word(text, "pines") || contains_marker_word(text, "fir")
}

fn is_human_node(n: &SceneIrNode) -> bool {
    let (sp, onto) = (n.taxon_or_species.as_deref().unwrap_or("").to_ascii_lowercase(), n.ontology_uri.to_ascii_lowercase());
    sp.contains("homo sapiens") || sp.contains("human") || onto.contains("ncbitaxon_9606") || onto.contains("homo_sapiens")
}
fn is_eucalyptus_node(n: &SceneIrNode) -> bool {
    let (sp, onto) = (n.taxon_or_species.as_deref().unwrap_or("").to_ascii_lowercase(), n.ontology_uri.to_ascii_lowercase());
    sp.contains("eucalyptus") || onto.contains("ncbitaxon_87675") || onto.contains("ncbitaxon_13401") || n.id.to_ascii_lowercase().contains("eucalyptus")
}
fn is_macropus_node(n: &SceneIrNode) -> bool {
    let (sp, onto) = (n.taxon_or_species.as_deref().unwrap_or("").to_ascii_lowercase(), n.ontology_uri.to_ascii_lowercase());
    sp.contains("macropus") || sp.contains("kangaroo") || onto.contains("ncbitaxon_9317") || n.id.to_ascii_lowercase().contains("macropus")
}
pub(crate) fn is_botanical_node(n: &SceneIrNode) -> bool {
    is_eucalyptus_node(n) || n.rdf_types.iter().any(|t| {
        let l = t.to_ascii_lowercase();
        l.contains("flora") || l.contains("angiosperm") || l.contains("plant") || l.contains("tree") || l.contains("botan")
    })
}
pub(crate) fn is_invisible_or_non_ascii_ws(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{180E}'
        | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
        | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}'
        | '\u{E0000}'..='\u{E007F}'
        | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}'
        | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}
pub(crate) fn compact_ascii_lower(s: &str) -> String { s.chars().filter(|c| !c.is_ascii_whitespace()).map(|c| c.to_ascii_lowercase()).collect() }
fn normalize_ascii_ws_lower(s: &str) -> String { s.chars().map(|c| if c.is_ascii_whitespace() { ' ' } else { c.to_ascii_lowercase() }).collect() }
pub(crate) fn owl_patterns() -> [String; 4] {
    [["o","w","l",":","t","h","i","n","g"].concat(), ["o","w","l",":","c","l","a","s","s"].concat(), ["o","w","l",":","s","a","m","e","a","s"].concat(), ["/2002/07/o","w","l#"].concat()]
}
fn has_word_start_ci(hay: &str, needle: &str) -> bool {
    let (hb, nb) = (hay.as_bytes(), needle.as_bytes());
    nb.len() <= hb.len() && (0..=(hb.len() - nb.len())).any(|i| &hb[i..i + nb.len()] == nb && (i == 0 || !(hb[i - 1].is_ascii_alphanumeric() || hb[i - 1] == b'_')))
}
fn has_human_karyotype(s: &str) -> bool { let n = compact_ascii_lower(s); n.contains("46,xx") || n.contains("46,xy") }

pub fn validate_anti_substitution(doc: &SceneIrDocument) -> Result<(), TranspileError> {
    const JS_TOKENS: &[(&str, &str, bool)] = &[
        ("THREE.", "three.", true), ("WebGLRenderer", "webglrenderer", false), ("WebGL", "webgl", false),
        ("Object3D", "object3d", false), ("Vector3", "vector3", false), ("Matrix4", "matrix4", false),
        ("InstancedMesh", "instancedmesh", false), ("AmbientLight", "ambientlight", false), ("DirectionalLight", "directionallight", false),
        ("BoxGeometry", "boxgeometry", false), ("MeshStandardMaterial", "meshstandardmaterial", false), ("MeshBasicMaterial", "meshbasicmaterial", false),
        ("MeshPhongMaterial", "meshphongmaterial", false), ("MeshLambertMaterial", "meshlambertmaterial", false), ("PerspectiveCamera", "perspectivecamera", false),
        ("OrbitControls", "orbitcontrols", false), ("BufferGeometry", "buffergeometry", false), ("ShaderMaterial", "shadermaterial", false),
        ("document.", "document.", true), ("window.", "window.", true), ("globalThis", "globalthis", true), ("self.", "self.", true),
        ("getElementById", "getelementbyid", false), ("createElement", "createelement", false), ("innerHTML", "innerhtml", false),
        ("requestAnimationFrame", "requestanimationframe", false), ("XMLHttpRequest", "xmlhttprequest", false), ("WebAssembly", "webassembly", false),
        ("localStorage", "localstorage", false), ("setTimeout", "settimeout", false), ("setInterval", "setinterval", false),
        ("function(", "function(", true), ("function ", "function ", true), ("var ", "var ", true), ("let ", "let ", true),
        ("const ", "const ", true), ("async ", "async ", true), ("class ", "class ", true), ("=>", "=>", false),
        ("<script", "<script", false), ("console.log", "console.log", false), ("eval(", "eval(", true), ("require(", "require(", true),
        ("fetch(", "fetch(", true), ("import(", "import(", true), ("Float32Array", "float32array", false), ("Float64Array", "float64array", false),
        ("Int32Array", "int32array", false), ("Uint8Array", "uint8array", false), ("Uint16Array", "uint16array", false),
        ("Uint32Array", "uint32array", false), ("ArrayBuffer", "arraybuffer", false), ("vertices:[", "vertices:[", false),
        ("vertices=[", "vertices=[", false), ("indices=[", "indices=[", false), ("positions=[", "positions=[", false),
    ];
    let owl_pats = owl_patterns();
    let check_owl = |val: &str| -> Result<(), TranspileError> {
        let compact = compact_ascii_lower(val);
        if owl_pats.iter().any(|p| compact.contains(p.as_str())) { return Err(TranspileError::LegacyOwlTypingRejected(val.to_string())); }
        Ok(())
    };
    let check_str = |field: &str, val: &str| -> Result<(), TranspileError> {
        if val.chars().any(is_invisible_or_non_ascii_ws) {
            return Err(TranspileError::ForbiddenJsWebGlToken { field: field.to_string(), token: "invisible_unicode" });
        }
        let (norm_ws, compact) = (normalize_ascii_ws_lower(val), compact_ascii_lower(val));
        for &(tok, tok_l, ws) in JS_TOKENS {
            if if ws { has_word_start_ci(&norm_ws, tok_l) } else { norm_ws.contains(tok_l) || compact.contains(tok_l) } {
                return Err(TranspileError::ForbiddenJsWebGlToken { field: field.to_string(), token: tok });
            }
        }
        check_owl(val)
    };
    if let Some(cot) = &doc.teacher_cot { check_str("teacher_cot", cot)?; }
    if let Some(lt) = &doc.language_tag { check_str("language_tag", lt)?; }
    for (f, v) in [
        ("schema_version", doc.schema_version.as_str()), ("scene_id", &doc.scene_id), ("author_id", &doc.author_id),
        ("source_uri", &doc.source_uri), ("license_uri", &doc.license_uri), ("coordinate_system", &doc.coordinate_system),
        ("behavioural_model_uri", &doc.behavioural_model_uri), ("lod_policy", &doc.lod_policy),
    ] { check_str(f, v)?; }
    for req in &doc.requested_biological_classes { check_str("requested_biological_classes", req)?; }
    for l in &doc.lights { check_str("light.id", &l.id)?; }
    for r in &doc.pulse_rules { check_str("pulse_rule.name", &r.name)?; check_str("pulse_rule.mode", &r.mode)?; }

    let (mut euca_requested, mut has_pendulous, mut has_cutout, mut has_ribboning, mut has_glaucous) = (doc.requested_eucalyptus_cohort, false, false, false, false);
    let mut observed: Vec<(String, bool)> = Vec::new();
    let mut record_trait = |tr: &str| {
        let l = tr.to_ascii_lowercase();
        if l.contains("pendulous") && l.contains("falcate") { has_pendulous = true; }
        if tr == "DoubleSidedAlphaCutoutTranslucency" { has_cutout = true; }
        if l.contains("ribboning") { has_ribboning = true; }
        if l.contains("glaucous") { has_glaucous = true; }
    };
    for c in &doc.cohorts {
        for (f, v) in [("cohort.name", c.name.as_str()), ("cohort.asset_uri", &c.asset_uri), ("cohort.taxon_uri", &c.taxon_uri)] { check_str(f, v)?; }
        let is_euca_c = c.taxon_uri.to_ascii_lowercase().contains("eucalyptus") || c.name.to_ascii_lowercase().contains("eucalyptus")
            || c.taxon_uri.to_ascii_lowercase().contains("ncbitaxon_87675") || c.taxon_uri.to_ascii_lowercase().contains("ncbitaxon_13401");
        if is_euca_c { euca_requested = true; }
        for tr in &c.traits {
            check_str("cohort.trait", tr)?;
            if is_euca_c && has_human_karyotype(tr) { return Err(TranspileError::BiologicalClassSubstituted(tr.clone())); }
            record_trait(tr);
        }
    }
    for n in &doc.nodes {
        for (f, v) in [("node.id", n.id.as_str()), ("node.asset_uri", &n.asset_uri), ("node.ontology_uri", &n.ontology_uri)] { check_str(f, v)?; }
        if let Some(sp) = &n.taxon_or_species { check_str("node.taxon_or_species", sp)?; }
        for t in &n.rdf_types { check_str("node.rdf_type", t)?; }
        for jl in &n.joint_limits { check_str("node.joint_name", &jl.joint_name)?; }
        let (human, euca, macro_k, bot) = (is_human_node(n), is_eucalyptus_node(n), is_macropus_node(n), is_botanical_node(n));
        if euca { euca_requested = true; }
        for tr in &n.morphology_traits {
            check_str("node.morphology_trait", tr)?;
            if (bot || macro_k) && has_human_karyotype(tr) { return Err(TranspileError::BiologicalClassSubstituted(format!("{}:{tr}", n.id))); }
            record_trait(tr);
        }
        if euca && n.biological_class.as_deref().map(compact_ascii_lower).as_deref() != Some("2n=22") {
            return Err(TranspileError::BiologicalClassSubstituted(format!("{}:missing_or_invalid_euca_class", n.id)));
        }
        if macro_k && !matches!(n.biological_class.as_deref().map(compact_ascii_lower).as_deref(), Some("2n=16" | "16,xx" | "16,xy")) {
            return Err(TranspileError::BiologicalClassSubstituted(format!("{}:missing_or_invalid_macropus_class", n.id)));
        }
        if let Some(bc) = &n.biological_class {
            check_str("node.biological_class", bc)?;
            let norm = compact_ascii_lower(bc);
            if norm.contains("generic") || norm.contains("mannequin") || norm.contains("neutral") { return Err(TranspileError::BiologicalClassSubstituted(bc.clone())); }
            if (norm == "46,xx" || norm == "46,xy") && (!human || bot || macro_k) { return Err(TranspileError::BiologicalClassSubstituted(format!("{}:{bc}", n.id))); }
            observed.push((bc.clone(), human));
        }
        if macro_k {
            let nl = format!("{} {}", n.id, n.morphology_traits.join(" ")).to_ascii_lowercase();
            if nl.contains("mannequin") || nl.contains("humanoid") || nl.contains("biped_robot") { return Err(TranspileError::BiologicalClassSubstituted(n.id.clone())); }
            if !n.morphology_traits.iter().any(|t| t == "BipedalSaltatoryPentapedalWalk") {
                return Err(TranspileError::MissingSpeciesTrait { species: "Macropus giganteus", trait_name: "BipedalSaltatoryPentapedalWalk" });
            }
        }
    }
    if euca_requested {
        for c in &doc.cohorts {
            if has_conifer_marker(&c.name) || has_conifer_marker(&c.taxon_uri) || has_conifer_marker(&c.asset_uri) || c.traits.iter().any(|t| has_conifer_marker(t)) {
                return Err(TranspileError::ConiferSubstitutionRejected(c.name.clone()));
            }
        }
        for n in &doc.nodes {
            let sp = n.taxon_or_species.as_deref().unwrap_or("");
            if has_conifer_marker(&format!("{} {} {} {sp}", n.id, n.ontology_uri, n.asset_uri)) || n.morphology_traits.iter().any(|t| has_conifer_marker(t)) {
                return Err(TranspileError::ConiferSubstitutionRejected(n.id.clone()));
            }
        }
        if !has_pendulous { return Err(TranspileError::MissingEucalyptusTrait("PendulousFalcateLanceolate")); }
        if !has_cutout { return Err(TranspileError::MissingEucalyptusTrait("DoubleSidedAlphaCutoutTranslucency")); }
        if !has_ribboning { return Err(TranspileError::MissingEucalyptusTrait("SmoothRibboningMottled")); }
        if !has_glaucous { return Err(TranspileError::MissingEucalyptusTrait("GlaucousFinish")); }
    }
    for req in &doc.requested_biological_classes {
        let rn = compact_ascii_lower(req);
        let ok = if rn == "46,xx" || rn == "46,xy" { observed.iter().any(|(b, h)| *h && compact_ascii_lower(b) == rn) }
            else { observed.iter().any(|(b, _)| compact_ascii_lower(b) == rn) };
        if !ok { return Err(TranspileError::BiologicalClassSubstituted(req.clone())); }
    }
    Ok(())
}
