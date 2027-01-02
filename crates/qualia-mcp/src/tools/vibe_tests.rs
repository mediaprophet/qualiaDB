// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Unit tests for `qualia-mcp` VibeScript host guards and schema hardening.

use super::*;

#[test]
fn vibe_invoke_rejects_all_studio_qualia_and_hypermedia_namespaces_with_wrong_execution_host() {
    for id in [
        "hypermedia.locus.construct",
        "hypermedia.radiance.encode_rgba_png",
        "qualia.species.assemble_corpus",
        "qualia.openworld.build_terrain",
        "qualia.biosphere.canopy_allometry",
        "qualia.anatomy.validate_cavity",
        "qualia.container.seal_10d",
        "qualia.physics.xpbd_step",
        "qualia.quantum.vqe_step",
        "qualia.geospatial.reproject",
        "qualia.compute.dispatch_grid",
        "qualia.sensing.rppg_trace",
        "qualia.fabrication.toolpath_gcode",
        "qualia.chronicle.sample_timeline",
        "qualia.radiance.grade_color",
        "qualia.manifold.extrude",
        "qualia.kinetics.solve_ik",
        "qualia.surface.synthesize_maps",
        "qualia.acoustics.synthesize_tone",
        "qualia.electromagnetics.solve_fdtd",
    ] {
        let req = serde_json::json!({ "id": id, "args": {} }).to_string();
        let raw = vibe_invoke(req.as_bytes()).expect("vibe_invoke returns structured JSON");
        let parsed: Value = serde_json::from_str(&raw).expect("valid JSON");
        assert_eq!(parsed["status"], "error", "expected error for {id}");
        assert_eq!(parsed["id"], id);
        assert_eq!(parsed["error"]["code"], "wrong_execution_host");
        assert_eq!(parsed["production_tool"], "synth_produce_present");
    }
}

#[test]
fn vibe_eval_detects_studio_capability_invoke_statically_and_dynamically() {
    // 1. Static literal capability.invoke without requires clause still directs to synth_produce_present.
    let static_src = r#"
let h = capability.invoke("qualia.anatomy.validate_cavity", {});
"#;
    let req1 = serde_json::json!({ "source": static_src }).to_string();
    let out1: Value =
        serde_json::from_str(&vibe_eval(req1.as_bytes()).expect("static guard")).unwrap();
    assert_eq!(out1["status"], "error");
    assert_eq!(out1["id"], "qualia.anatomy.validate_cavity");
    assert_eq!(out1["error"]["code"], "wrong_execution_host");
    assert_eq!(out1["production_tool"], "synth_produce_present");

    // 2. Dynamic runtime capability.invoke (interpolated ID) is caught from PoetSnapshot diagnostic.
    let dynamic_src = r#"
requires [ capability("capability.invoke") ];
let ns_part = "qualia.physics";
let op = f"{ns_part}.xpbd_step";
let h = capability.invoke(op, {});
"#;
    let req2 = serde_json::json!({ "source": dynamic_src }).to_string();
    let out2: Value =
        serde_json::from_str(&vibe_eval(req2.as_bytes()).expect("runtime guard")).unwrap();
    assert_eq!(out2["status"], "error");
    assert_eq!(out2["id"], "qualia.physics.xpbd_step");
    assert_eq!(out2["error"]["code"], "wrong_execution_host");
    assert_eq!(out2["production_tool"], "synth_produce_present");
}

#[test]
fn vibe_tools_enforce_additional_properties_false_in_schema_and_runtime() {
    for name in [
        "vibe_check",
        "vibe_compile",
        "vibe_format",
        "vibe_invoke",
        "vibe_eval",
        "vibe_catalog",
    ] {
        let desc = crate::registry::stable_mcp_tools()
            .iter()
            .find(|t| t.name == name)
            .unwrap_or_else(|| panic!("missing tool {name}"));
        let schema: Value = serde_json::from_str(desc.input_schema).expect("valid schema JSON");
        assert_eq!(
            schema["additionalProperties"],
            Value::Bool(false),
            "{name} must declare additionalProperties: false"
        );
    }

    let sdk_desc = crate::registry::stable_mcp_tools()
        .iter()
        .find(|t| t.name == "etalon_vibe_sdk")
        .expect("etalon_vibe_sdk");
    assert!(
        sdk_desc.description.contains("46 descriptors"),
        "expected 46 descriptors in: {}",
        sdk_desc.description
    );

    assert_eq!(
        vibe_check(br#"{"source":"let x = 1;","extra":true}"#),
        Err(McpSystemError::InvalidParameters)
    );
    assert_eq!(
        vibe_compile(br#"{"source":"let x = 1;","extra":true}"#),
        Err(McpSystemError::InvalidParameters)
    );
    assert_eq!(
        vibe_format(br#"{"source":"let x = 1;","extra":true}"#),
        Err(McpSystemError::InvalidParameters)
    );
    assert_eq!(
        vibe_invoke(br#"{"id":"CapabilityDiscovery","extra":true}"#),
        Err(McpSystemError::InvalidParameters)
    );
    assert_eq!(
        vibe_eval(br#"{"source":"let x = 1;","extra":true}"#),
        Err(McpSystemError::InvalidParameters)
    );
    assert_eq!(
        vibe_catalog(br#"{"prefix":"math","extra":true}"#),
        Err(McpSystemError::InvalidParameters)
    );
}
