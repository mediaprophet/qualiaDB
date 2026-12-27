// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt::Write as _;
use qualia_vault::{q_hash, NQuin};

use crate::fixed_micro::Micro;
use crate::scene_ir::{
    is_botanical_node, is_invisible_or_non_ascii_ws, owl_patterns, validate_asset_uri,
    EpistemicMaturity, SceneIrDocument, SceneIrNode, TranspileError,
};

pub const GRAPH_CONTEXT_SYNTH_TRANSPILE: &str = "urn:qualia:graph:synth-transpile:p64";
const COPYRIGHT_LINE: &str = "// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).";

pub fn sanitize_ident(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' { out.push(ch); } else { out.push('_'); }
    }
    if out.is_empty() || out.as_bytes()[0].is_ascii_digit() {
        format!("n_{out}")
    } else {
        out
    }
}

fn escape_vibe_str(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => { let _ = write!(out, "\\u{:04x}", c as u32); }
            _ => out.push(ch),
        }
    }
    out
}

fn escape_vibe_iri(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'<' | b'>' | b'"' | b'\\' | b' ' | 0x00..=0x1F | 0x7F => {
                let _ = write!(out, "%{b:02X}");
            }
            _ => out.push(b as char),
        }
    }
    out
}

fn is_valid_lod_policy(raw: &str) -> bool {
    if raw.is_empty() || raw.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '\\') {
        return false;
    }
    if let Some(inner) = raw.strip_prefix('<').and_then(|s| s.strip_suffix('>')) {
        return !inner.is_empty() && !inner.contains('<') && !inner.contains('>') && inner.contains(':');
    }
    let Some((prefix, local)) = raw.split_once(':') else { return false };
    !prefix.is_empty()
        && !local.is_empty()
        && !local.contains(':')
        && prefix.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        && local.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
}

fn replace_ascii_ci(input: &str, needle: &str, repl: &str) -> String {
    if needle.is_empty() || needle.len() > input.len() { return input.to_string(); }
    let (ib, nb) = (input.as_bytes(), needle.as_bytes());
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < ib.len() {
        if i + nb.len() <= ib.len() && ib[i..i + nb.len()].eq_ignore_ascii_case(nb) {
            out.push_str(repl);
            i += nb.len();
        } else {
            let ch = input[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn escape_think_tags(text: &str) -> String {
    let t = replace_ascii_ci(text, "</think", "&lt;/think");
    replace_ascii_ci(&t, "<think", "&lt;think")
}

pub fn strip_legacy_web_terms(text: &str) -> String {
    const REPLACEMENTS: &[(&str, &str)] = &[
        ("Three.js", "Etalon/VibeScript"), ("ThreeJS", "Etalon/VibeScript"), ("THREE.", "Etalon."),
        ("WebGLRenderer", "EtalonRenderer"), ("WebGL", "EtalonWGSL"),
        ("Object3D", "SceneNode"), ("Vector3", "Vec3Micro"), ("Matrix4", "Transform4"),
        ("InstancedMesh", "CohortRef"), ("AmbientLight", "IrradianceField"),
        ("DirectionalLight", "SolarEmitter"), ("BoxGeometry", "BoundsBox"), ("OrbitControls", "CameraRig"),
        ("MeshStandardMaterial", "EmfMaterial"), ("MeshBasicMaterial", "EmfMaterial"),
        ("MeshPhongMaterial", "EmfMaterial"), ("MeshLambertMaterial", "EmfMaterial"),
        ("ShaderMaterial", "EtalonMaterial"), ("BufferGeometry", "HmcManifoldRef"),
        ("PerspectiveCamera", "EtalonCamera"), ("requestAnimationFrame", "pulse.schedule"),
        ("XMLHttpRequest", "host.fetch"), ("WebAssembly", "NativeRuntime"),
        ("localStorage", "VaultStore"), ("setTimeout", "pulse.delay"), ("setInterval", "pulse.repeat"),
        ("getElementById", "sheaf.lookup"), ("createElement", "sheaf.node"), ("innerHTML", "sheaf.content"),
        ("document.", "sheaf."), ("window.", "host."), ("globalThis", "host"), ("self.", "node."),
        ("console.log", "trace.emit"), ("<script", "[removed-script"),
        ("Float32Array", "QuantSlice"), ("Float64Array", "MicroSlice"),
        ("Int32Array", "I32Slice"), ("Uint8Array", "U8Slice"),
        ("Uint16Array", "U16Slice"), ("Uint32Array", "U32Slice"), ("ArrayBuffer", "ArenaBuffer"),
        ("require(", "bind("), ("fetch(", "load("), ("import(", "bind("),
        ("function(", "fn_op("), ("function ", "fn_op "), ("eval(", "resolve("),
        ("var ", "binding "), ("let ", "binding "), ("const ", "binding "),
        ("async ", "deferred "), ("class ", "archetype "),
        ("vertices=[", "manifold_ref=["), ("vertices = [", "manifold_ref=["),
        ("vertices:[", "manifold_ref:["), ("indices=[", "topology_ref=["),
        ("positions=[", "coords_ref=["),
        ("=>", "->"), ("</think", "&lt;/think"), ("<think", "&lt;think"),
    ];
    let mut out: String = text.chars().filter(|c| !is_invisible_or_non_ascii_ws(*c)).collect();
    for &(needle, repl) in REPLACEMENTS {
        out = replace_ascii_ci(&out, needle, repl);
    }
    for pat in owl_patterns() {
        out = replace_ascii_ci(&out, &pat, "rdfs:Resource");
    }
    out
}

fn node_aura_type(node: &SceneIrNode) -> &'static str {
    let sp = node.taxon_or_species.as_deref().unwrap_or("").to_ascii_lowercase();
    if sp.contains("eucalyptus") {
        "flora:EucalyptusPaucifloraCohort"
    } else if sp.contains("macropus") {
        "fauna:MacropusGiganteusCohort"
    } else if sp.contains("homo sapiens") {
        "bio:HomoSapiensSubject"
    } else {
        "env:SpatialEntity"
    }
}

fn fmt_vec3(v: [Micro; 3]) -> String {
    format!("[ {}, {}, {} ]", v[0].fmt_fixed(6), v[1].fmt_fixed(6), v[2].fmt_fixed(6))
}

/// Emits canonical v5 VibeScript with copyright header, `@prefix` block, all 4 provenance
/// predicates, species traits, `cohort`, `aura Name : Type`, and `pulse Name -> Target`.
pub fn emit_vibescript(doc: &SceneIrDocument) -> Result<String, TranspileError> {
    if doc.behavioural_model_uri.trim().is_empty() {
        return Err(TranspileError::InvalidAssetUri("empty behavioural_model_uri".to_string()));
    }
    validate_asset_uri(&doc.behavioural_model_uri)?;
    let lod_policy = if doc.lod_policy.is_empty() {
        "env:MatryoshkaProgressiveLoD"
    } else if is_valid_lod_policy(&doc.lod_policy) {
        doc.lod_policy.as_str()
    } else {
        return Err(TranspileError::InvalidAssetUri(format!("invalid lod_policy: {}", doc.lod_policy)));
    };

    let mut out = String::with_capacity(4096);
    let scene_ident = sanitize_ident(&doc.scene_id);
    let _ = writeln!(out, "{COPYRIGHT_LINE}");
    let _ = writeln!(out);
    let _ = writeln!(out, "@prefix env:     <https://ns.webcivics.net/qualia/environment#> .");
    let _ = writeln!(out, "@prefix flora:   <https://ns.webcivics.net/biosphere/flora#> .");
    let _ = writeln!(out, "@prefix fauna:   <https://ns.webcivics.net/biosphere/fauna#> .");
    let _ = writeln!(out, "@prefix bio:     <https://ns.webcivics.net/biosphere/biology#> .");
    let _ = writeln!(out, "@prefix dcterms: <http://purl.org/dc/terms/> .");
    let _ = writeln!(out, "@prefix prov:    <http://www.w3.org/ns/prov#> .");
    let _ = writeln!(out, "@prefix lic:     <https://ns.webcivics.net/license#> .");
    let _ = writeln!(out);

    let lang_tag = match doc.language_tag.as_deref() {
        None => "en-AU",
        Some(raw) => {
            let trimmed = raw.strip_prefix('@').unwrap_or(raw);
            if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                return Err(TranspileError::InvalidAssetUri(format!("invalid language_tag: {raw}")));
            }
            trimmed
        }
    };
    let _ = writeln!(out, "aura {scene_ident} : env:MultiPhysicsEnvironment {{");
    let _ = writeln!(out, "    dcterms:title \"{}\"@{} ;", escape_vibe_str(&doc.scene_id), lang_tag);
    let _ = writeln!(out, "    prov:wasAttributedTo <{}> ;", escape_vibe_iri(&doc.author_id));
    let _ = writeln!(out, "    dcterms:source <{}> ;", escape_vibe_iri(&doc.source_uri));
    let _ = writeln!(out, "    env:maturityLevel {} ;", doc.maturity.as_iri());
    let _ = writeln!(out, "    lic:usageFramework <{}> ;", escape_vibe_iri(&doc.license_uri));
    let _ = writeln!(out, "    fauna:behaviouralModel <{}> ;", escape_vibe_iri(&doc.behavioural_model_uri));
    let _ = writeln!(out, "    fauna:lodPolicy {lod_policy} ;");

    for node in &doc.nodes {
        let nid = sanitize_ident(&node.id);
        let ntype = node_aura_type(node);
        let e = node.emf_tensor;
        let trait_pred = if is_botanical_node(node) { "flora:morphologyTrait" } else { "bio:morphologyTrait" };
        let _ = writeln!(out, "    aura {nid} : {ntype} {{");
        let _ = writeln!(out, "        env:matterContainer <{}> ;", escape_vibe_iri(&node.asset_uri));
        let _ = writeln!(out, "        env:ontologyUri <{}> ;", escape_vibe_iri(&node.ontology_uri));
        let _ = writeln!(out, "        env:position {} ;", fmt_vec3(node.position));
        let _ = writeln!(
            out, "        env:transformQuat [ {}, {}, {}, {} ] ;",
            node.quat_xyzw[0].fmt_fixed(6), node.quat_xyzw[1].fmt_fixed(6),
            node.quat_xyzw[2].fmt_fixed(6), node.quat_xyzw[3].fmt_fixed(6)
        );
        let _ = writeln!(out, "        env:scale {} ;", fmt_vec3(node.scale));
        let _ = writeln!(out, "        env:aabbMin {} ;", fmt_vec3(node.aabb_min));
        let _ = writeln!(out, "        env:aabbMax {} ;", fmt_vec3(node.aabb_max));
        let _ = writeln!(
            out, "        env:emfTensor [ {}, {}, {}, {}, {}, {}, {}, {} ] ;",
            e[0].fmt_fixed(6), e[1].fmt_fixed(6), e[2].fmt_fixed(6), e[3].fmt_fixed(6),
            e[4].fmt_fixed(6), e[5].fmt_fixed(6), e[6].fmt_fixed(6), e[7].fmt_fixed(6)
        );
        if let Some(sp) = &node.taxon_or_species {
            let _ = writeln!(out, "        env:taxon \"{}\" ;", escape_vibe_str(sp));
        }
        if let Some(bc) = &node.biological_class {
            let _ = writeln!(out, "        bio:biologicalClass \"{}\" ;", escape_vibe_str(bc));
        }
        for tr in &node.morphology_traits {
            let _ = writeln!(out, "        {trait_pred} \"{}\" ;", escape_vibe_str(tr));
        }
        let _ = writeln!(out, "    }}");
    }

    for cohort in &doc.cohorts {
        let ident = sanitize_ident(&cohort.name);
        let _ = writeln!(out, "    cohort {ident} {{");
        let _ = writeln!(out, "        cohort_id: {} ;", cohort.cohort_id);
        let _ = writeln!(out, "        diameter_min_m: {} ;", cohort.diameter_min_m.fmt_fixed(6));
        let _ = writeln!(out, "        diameter_max_m: {} ;", cohort.diameter_max_m.fmt_fixed(6));
        let _ = writeln!(out, "        matter_id: {} ;", cohort.matter_id);
        let _ = writeln!(out, "        asset_uri: <{}> ;", escape_vibe_iri(&cohort.asset_uri));
        let _ = writeln!(out, "        taxon_uri: <{}> ;", escape_vibe_iri(&cohort.taxon_uri));
        let _ = writeln!(out, "        wind_coupled: {} ;", cohort.wind_coupled);
        for tr in &cohort.traits {
            let _ = writeln!(out, "        trait: \"{}\" ;", escape_vibe_str(tr));
        }
        let _ = writeln!(out, "    }}");
    }

    for l in &doc.lights {
        let lid = sanitize_ident(&l.id);
        let _ = writeln!(
            out,
            "    aura {lid} : env:RadiometricEmitter {{ env:position {} ; env:solarIrradianceWm2 {} ; env:decay {} ; }}",
            fmt_vec3(l.position), l.irradiance_wm2.fmt_fixed(6), l.decay
        );
    }
    let _ = writeln!(out, "}}");

    if doc.pulse_rules.is_empty() {
        let _ = writeln!(out, "pulse CanopyAmbient -> {scene_ident} {{");
        let _ = writeln!(out, "    on env:WindVectorSample(gust_hz: 0.25) {{");
        let _ = writeln!(out, "        direct {scene_ident}.cohort(\"default\") -> sway(phase_rad: 0.0) ;");
        let _ = writeln!(out, "    }}");
        let _ = writeln!(out, "}}");
    } else {
        for rule in &doc.pulse_rules {
            let ident = sanitize_ident(&rule.name);
            let target_cohort = doc.cohorts.iter()
                .find(|c| c.cohort_id == rule.target_cohort_id)
                .map(|c| sanitize_ident(&c.name))
                .unwrap_or_else(|| scene_ident.clone());
            if rule.mode == "aura" {
                let _ = writeln!(out, "aura {ident}Field : env:DirectionField {{");
                let _ = writeln!(out, "    env:origin {} ;", fmt_vec3(rule.origin));
                let _ = writeln!(out, "    env:influenceRadiusM {} ;", rule.influence_radius.fmt_fixed(6));
                let _ = writeln!(out, "}}");
            }
            let _ = writeln!(out, "pulse {ident} -> {scene_ident} {{");
            let _ = writeln!(
                out, "    on env:WindVectorSample(gust_hz: {}, radius_m: {}) {{",
                rule.gust_hz.fmt_fixed(6), rule.influence_radius.fmt_fixed(6)
            );
            let _ = writeln!(
                out, "        direct {target_cohort}.cohort(\"id:{}\") -> sway(phase_rad: {}) ;",
                rule.target_cohort_id, rule.phase_rad.fmt_fixed(6)
            );
            let _ = writeln!(out, "    }}");
            let _ = writeln!(out, "}}");
        }
    }
    Ok(out)
}

pub fn emit_provenance_nquins(doc: &SceneIrDocument, temporal_epoch: u64) -> Vec<NQuin> {
    let subject_iri = format!("urn:qualia:scene:{}", doc.scene_id);
    let subject_id = q_hash(&subject_iri);
    let graph_context_id = q_hash(GRAPH_CONTEXT_SYNTH_TRANSPILE);
    let tier_bits: u64 = match doc.maturity {
        EpistemicMaturity::DraftScaffold => 1 << 16,
        EpistemicMaturity::ComputedVerified => 2 << 16,
        EpistemicMaturity::HumanAttested => 3 << 16,
    };
    let shacl_flags: u64 = match doc.maturity {
        EpistemicMaturity::DraftScaffold => 0x0000,
        EpistemicMaturity::ComputedVerified | EpistemicMaturity::HumanAttested => 0x000F,
    };
    let pairs = [
        ("dcterms:title", doc.scene_id.as_str()),
        ("prov:wasAttributedTo", doc.author_id.as_str()),
        ("env:maturityLevel", doc.maturity.as_iri()),
        ("lic:usageFramework", doc.license_uri.as_str()),
    ];
    let mut out = Vec::with_capacity(pairs.len());
    for (idx, (pred, obj)) in pairs.iter().enumerate() {
        let tag = ((idx as u64 + 1) & 0xFFFF_FFFF) << 32;
        out.push(NQuin {
            subject_id, predicate_id: q_hash(pred), object_id: q_hash(obj),
            graph_context_id, temporal_epoch, flags_and_tier: shacl_flags | tier_bits | tag,
        });
    }
    out
}

pub fn rewrite_teacher_think_trace(doc: &SceneIrDocument) -> String {
    let (mut g_min, mut g_max) = ([Micro::MAX; 3], [Micro::MIN; 3]);
    for n in &doc.nodes {
        for i in 0..3 {
            if n.aabb_min[i] < g_min[i] { g_min[i] = n.aabb_min[i]; }
            if n.aabb_max[i] > g_max[i] { g_max[i] = n.aabb_max[i]; }
        }
    }
    if doc.nodes.is_empty() { g_min = [Micro::ZERO; 3]; g_max = [Micro::ZERO; 3]; }
    let mut out = String::with_capacity(1024);
    let _ = writeln!(out, "<think>");
    let _ = writeln!(
        out,
        "Scene `{}` normalized to Etalon Y-up canonical frame; AABB bounds min=[{}, {}, {}], max=[{}, {}, {}].",
        escape_think_tags(&doc.scene_id),
        g_min[0].fmt_fixed(3), g_min[1].fmt_fixed(3), g_min[2].fmt_fixed(3),
        g_max[0].fmt_fixed(3), g_max[1].fmt_fixed(3), g_max[2].fmt_fixed(3)
    );
    for n in &doc.nodes {
        let e = n.emf_tensor;
        let rad_sum = e[0].saturating_add(e[1]).saturating_add(e[3]);
        let _ = writeln!(
            out,
            "Node `{}` ontology=<{}> .emf radiative_balance(albedo={}, absorptivity={}, transmittance={}, sum={}, emissivity={}, cp={} J/kgK).",
            escape_think_tags(&n.id), escape_vibe_iri(&n.ontology_uri),
            e[0].fmt_fixed(3), e[1].fmt_fixed(3), e[3].fmt_fixed(3),
            rad_sum.fmt_fixed(3), e[2].fmt_fixed(3), e[4].fmt_fixed(1)
        );
    }
    let _ = writeln!(
        out, "Ontological bindings: fauna:behaviouralModel <{}>, fauna:lodPolicy {}, maturity={}.",
        escape_vibe_iri(&doc.behavioural_model_uri),
        escape_think_tags(&doc.lod_policy), doc.maturity.as_iri()
    );
    for c in &doc.cohorts {
        let _ = writeln!(out, "VibeScript cohort `{}` id={} taxon=<{}>.", sanitize_ident(&c.name), c.cohort_id, escape_vibe_iri(&c.taxon_uri));
    }
    for r in &doc.pulse_rules {
        let _ = writeln!(out, "VibeScript pulse `{}` -> `{}` target_cohort={}.", sanitize_ident(&r.name), sanitize_ident(&doc.scene_id), r.target_cohort_id);
    }
    if let Some(cot) = &doc.teacher_cot {
        let _ = writeln!(out, "Teacher reasoning (Etalon-native): {}", strip_legacy_web_terms(cot));
    }
    let _ = writeln!(out, "</think>");
    out
}
