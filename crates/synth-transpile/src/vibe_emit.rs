// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt::Write as _;
use qualia_vault::{q_hash, NQuin};

use crate::scene_ir::{EpistemicMaturity, SceneIrDocument, TranspileError};

pub const GRAPH_CONTEXT_SYNTH_TRANSPILE: &str = "urn:qualia:graph:synth-transpile:p64";

pub fn sanitize_ident(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.as_bytes()[0].is_ascii_digit() {
        format!("n_{out}")
    } else {
        out
    }
}

pub fn strip_legacy_web_terms(text: &str) -> String {
    const REPLACEMENTS: &[(&str, &str)] = &[
        ("THREE.", "Etalon."),
        ("Three.js", "Etalon/VibeScript"),
        ("ThreeJS", "Etalon/VibeScript"),
        ("three.js", "Etalon/VibeScript"),
        ("WebGLRenderer", "EtalonRenderer"),
        ("WebGL", "EtalonWGSL"),
        ("webgl", "EtalonWGSL"),
        ("requestAnimationFrame", "pulse.schedule"),
        ("document.", "sheaf."),
        ("window.", "host."),
        ("ShaderMaterial", "EtalonMaterial"),
        ("BufferGeometry", "HmcManifoldRef"),
        ("PerspectiveCamera", "EtalonCamera"),
    ];
    let mut out = text.to_string();
    for &(needle, repl) in REPLACEMENTS {
        out = out.replace(needle, repl);
    }
    out
}

pub fn emit_vibescript(doc: &SceneIrDocument) -> Result<String, TranspileError> {
    let mut out = String::with_capacity(2048);
    let model_uri = if doc.behavioural_model_uri.is_empty() {
        "https://qualia.org/models/AlpineRidgeClearing#p64"
    } else {
        doc.behavioural_model_uri.as_str()
    };
    let lod_policy = if doc.lod_policy.is_empty() {
        "env:MatryoshkaProgressiveLoD"
    } else {
        doc.lod_policy.as_str()
    };

    let _ = writeln!(out, "// Transpiled VibeScript — Scene `{}` (AlpineRidgeClearing convention)", doc.scene_id);
    let _ = writeln!(out, "import \"vibe:0.3/nquin\" as nquin;");
    let _ = writeln!(out, "requires [capability(\"capability.invoke\"), capability(\"pulse.publish\")];");
    let _ = writeln!(out, "// fauna:behaviouralModel <{model_uri}>");
    let _ = writeln!(out, "// fauna:lodPolicy {lod_policy}");
    let _ = writeln!(out, "let scene_ontology_bindings = {{");
    let _ = writeln!(out, "    \"fauna:behaviouralModel\": \"<{model_uri}>\",");
    let _ = writeln!(out, "    \"fauna:lodPolicy\": \"{lod_policy}\",");
    let _ = writeln!(out, "    \"env:maturityLevel\": \"{}\"", doc.maturity.as_iri());
    let _ = writeln!(out, "}};");

    for cohort in &doc.cohorts {
        let ident = sanitize_ident(&cohort.name);
        let _ = writeln!(out, "cohort {ident} {{");
        let _ = writeln!(out, "    cohort_id: {},", cohort.cohort_id);
        let _ = writeln!(out, "    diameter_min_m: {:.6},", cohort.diameter_min_m);
        let _ = writeln!(out, "    diameter_max_m: {:.6},", cohort.diameter_max_m);
        let _ = writeln!(out, "    matter_id: {},", cohort.matter_id);
        let _ = writeln!(out, "    asset_uri: \"{}\",", cohort.asset_uri);
        let _ = writeln!(out, "    taxon_uri: \"{}\",", cohort.taxon_uri);
        let _ = writeln!(out, "    wind_coupled: {},", cohort.wind_coupled);
        let _ = writeln!(out, "}}");
    }

    for rule in &doc.pulse_rules {
        let ident = sanitize_ident(&rule.name);
        let mode = if rule.mode == "pulse" { "pulse" } else { "aura" };
        let _ = writeln!(out, "direction {mode} {ident} {{");
        let _ = writeln!(out, "    origin: [{:.6}, {:.6}, {:.6}],", rule.origin[0], rule.origin[1], rule.origin[2]);
        let _ = writeln!(out, "    influence_radius: {:.6},", rule.influence_radius);
        let _ = writeln!(
            out,
            "    wind_vector: [{:.6}, {:.6}, {:.6}],",
            rule.wind_vector[0], rule.wind_vector[1], rule.wind_vector[2]
        );
        let _ = writeln!(out, "    gust_hz: {:.6},", rule.gust_hz);
        let _ = writeln!(out, "    phase_rad: {:.6},", rule.phase_rad);
        let _ = writeln!(out, "    target_cohort_id: {},", rule.target_cohort_id);
        let _ = writeln!(out, "}}");
    }

    if doc.pulse_rules.is_empty() {
        let _ = writeln!(out, "direction aura canopy_ambient {{");
        let _ = writeln!(out, "    origin: [0.000000, 1.000000, 0.000000],");
        let _ = writeln!(out, "    influence_radius: 32.000000,");
        let _ = writeln!(out, "    target_cohort_id: 0,");
        let _ = writeln!(out, "}}");
    }

    let _ = writeln!(out, "let etalon_nodes = [");
    for node in &doc.nodes {
        let _ = writeln!(out, "    {{");
        let _ = writeln!(out, "        id: \"{}\",", node.id);
        let _ = writeln!(out, "        asset_uri: \"{}\",", node.asset_uri);
        let _ = writeln!(out, "        ontology_uri: \"{}\",", node.ontology_uri);
        let _ = writeln!(out, "        position: [{:.6}, {:.6}, {:.6}],", node.position[0], node.position[1], node.position[2]);
        let _ = writeln!(
            out,
            "        quat_xyzw: [{:.6}, {:.6}, {:.6}, {:.6}],",
            node.quat_xyzw[0], node.quat_xyzw[1], node.quat_xyzw[2], node.quat_xyzw[3]
        );
        let _ = writeln!(out, "        scale: [{:.6}, {:.6}, {:.6}],", node.scale[0], node.scale[1], node.scale[2]);
        let _ = writeln!(
            out,
            "        aabb_min: [{:.6}, {:.6}, {:.6}], aabb_max: [{:.6}, {:.6}, {:.6}],",
            node.aabb_min[0], node.aabb_min[1], node.aabb_min[2],
            node.aabb_max[0], node.aabb_max[1], node.aabb_max[2]
        );
        let e = node.emf_tensor;
        let _ = writeln!(
            out,
            "        emf_vec4_0: [{:.6}, {:.6}, {:.6}, {:.6}], emf_vec4_1: [{:.6}, {:.6}, {:.6}, {:.6}]",
            e[0], e[1], e[2], e[3], e[4], e[5], e[6], e[7]
        );
        let _ = writeln!(out, "    }},");
    }
    let _ = writeln!(out, "];");

    let _ = writeln!(out, "let etalon_lights = [");
    for l in &doc.lights {
        let _ = writeln!(
            out,
            "    {{ id: \"{}\", position: [{:.6}, {:.6}, {:.6}], irradiance_wm2: {:.6}, decay: {} }},",
            l.id, l.position[0], l.position[1], l.position[2], l.irradiance_wm2, l.decay
        );
    }
    let _ = writeln!(out, "];");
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
    let shacl_flags: u64 = 0x000F;
    let pairs = [
        ("dcterms:source", doc.source_uri.as_str()),
        ("prov:wasAttributedTo", doc.author_id.as_str()),
        ("env:maturityLevel", doc.maturity.as_iri()),
        ("lic:usageFramework", doc.license_uri.as_str()),
    ];
    let mut out = Vec::with_capacity(pairs.len());
    for (idx, (pred, obj)) in pairs.iter().enumerate() {
        let tag = ((idx as u64 + 1) & 0xFFFF_FFFF) << 32;
        out.push(NQuin {
            subject_id,
            predicate_id: q_hash(pred),
            object_id: q_hash(obj),
            graph_context_id,
            temporal_epoch,
            flags_and_tier: shacl_flags | tier_bits | tag,
        });
    }
    out
}

pub fn rewrite_teacher_think_trace(doc: &SceneIrDocument) -> String {
    let (mut g_min, mut g_max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for n in &doc.nodes {
        for i in 0..3 {
            if n.aabb_min[i] < g_min[i] { g_min[i] = n.aabb_min[i]; }
            if n.aabb_max[i] > g_max[i] { g_max[i] = n.aabb_max[i]; }
        }
    }
    if doc.nodes.is_empty() {
        g_min = [0.0, 0.0, 0.0];
        g_max = [0.0, 0.0, 0.0];
    }

    let mut out = String::with_capacity(1024);
    let _ = writeln!(out, "<think>");
    let _ = writeln!(
        out,
        "Scene `{}` normalized to Etalon Y-up canonical frame; AABB bounds min=[{:.3}, {:.3}, {:.3}], max=[{:.3}, {:.3}, {:.3}].",
        doc.scene_id, g_min[0], g_min[1], g_min[2], g_max[0], g_max[1], g_max[2]
    );
    for n in &doc.nodes {
        let e = n.emf_tensor;
        let rad_sum = e[0] + e[1] + e[3];
        let _ = writeln!(
            out,
            "Node `{}` ontology=<{}> .emf radiative_balance(albedo={:.3}, absorptivity={:.3}, transmittance={:.3}, sum={:.3}, emissivity={:.3}, cp={:.1} J/kgK).",
            n.id, n.ontology_uri, e[0], e[1], e[3], rad_sum, e[2], e[4]
        );
    }
    let model_uri = if doc.behavioural_model_uri.is_empty() {
        "https://qualia.org/models/AlpineRidgeClearing#p64"
    } else {
        doc.behavioural_model_uri.as_str()
    };
    let _ = writeln!(
        out,
        "Ontological bindings: fauna:behaviouralModel <{model_uri}>, fauna:lodPolicy {}, maturity={}.",
        if doc.lod_policy.is_empty() { "env:MatryoshkaProgressiveLoD" } else { doc.lod_policy.as_str() },
        doc.maturity.as_iri()
    );
    for c in &doc.cohorts {
        let _ = writeln!(out, "VibeScript cohort `{}` id={} taxon=<{}>.", sanitize_ident(&c.name), c.cohort_id, c.taxon_uri);
    }
    for r in &doc.pulse_rules {
        let mode = if r.mode == "pulse" { "pulse" } else { "aura" };
        let _ = writeln!(out, "VibeScript direction {mode} `{}` target_cohort={}.", sanitize_ident(&r.name), r.target_cohort_id);
    }
    if let Some(cot) = &doc.teacher_cot {
        let rewritten = strip_legacy_web_terms(cot);
        let _ = writeln!(out, "Teacher reasoning (Etalon-native): {rewritten}");
    }
    let _ = writeln!(out, "</think>");
    out
}
