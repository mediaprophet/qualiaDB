//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! WP-SOTA-17 Probe 2 (`zero_fallback_enforcement`):
//! Verifies fail-closed typed `Err` under `ETALON_STRICT_NO_FALLBACK=1` across every failure
//! class (missing `MAT4`/`MAT5` texture digest, corrupt texture upload, silent Anvil tier
//! downgrades across GI/SVT/meshlet/AO/H6 seam-safety, dirty `RenderFallbackCounters`, and
//! legacy v1 meshlet DAG without v2 geometry streams), plus clean pass on positive control.

use qualia_core_db::container_10d::{
    MaterialRecord, MshlV2Dag, OpacityMode, SubmeshRange, MSHL_VERSION_V1,
};
use qualia_core_db::render::gpu::{
    AnvilAoMode, AnvilGiLadderTier, AnvilRuntimeError, AnvilRuntimeProfile, AnvilSsrMode, PortalGpu,
};
use qualia_core_db::render::portal_load_10d::{
    upload_load_10d_to_gpu_with_textures, Load10dGpuBuffers,
};
use serde_json::{json, Value};

pub fn run_zero_fallback_enforcement_probe(width: u32, height: u32) -> Value {
    let mut gpu = PortalGpu::new_offscreen(width, height, 0).expect("strict probe renderer");
    let positions = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let colors = [[1.0f32; 4]; 3];
    let normals = [[0.0f32, 0.0, 1.0]; 3];
    let uvs = [[0.0f32, 0.0], [1.0, 0.0], [0.0, 1.0]];
    let indices = [0u32, 1, 2];

    // Failure class 1: Missing MAT5 SHA-256 texture digest must fail closed under strict mode.
    let mut bad_mat = MaterialRecord::legacy_default();
    bad_mat.id = 1;
    bad_mat.base_color_texture = [0xAB; 32];
    bad_mat.clearcoat_weight = 0.5;
    bad_mat.opacity_mode = OpacityMode::Opaque;
    let ranges = [SubmeshRange {
        first_index: 0,
        index_count: 3,
        material_id: 1,
        semantic_id: 1,
    }];
    let missing_digest_err = gpu
        .upload_mesh_colored_with_frames_and_materials_and_uv0(
            &positions,
            &colors,
            Some(&normals),
            None,
            Some(&uvs),
            &indices,
            &[bad_mat],
            &ranges,
        )
        .expect_err(
            "missing MAT5 texture digest must fail closed under ETALON_STRICT_NO_FALLBACK=1",
        );
    assert!(
        missing_digest_err.contains("abababab"),
        "error must name missing hex digest: {missing_digest_err}"
    );

    // Failure class 2: Corrupt/unresolved texture bytes passed to upload_load_10d_to_gpu_with_textures.
    let mut load = Load10dGpuBuffers {
        positions: positions.to_vec(),
        colors: colors.to_vec(),
        uv0: Some(uvs.to_vec()),
        normals: Some(normals.to_vec()),
        tangents: None,
        indices: indices.to_vec(),
        materials: vec![bad_mat],
        ranges: ranges.to_vec(),
        provenance_mu: 0.0,
        governance_refused: false,
        field_representation: "mesh",
        holo_segment_count: 0,
        active_harmonic_order: 0,
        vertex_count: 3,
        triangle_count: 1,
        impostor: None,
    };
    let bad_tex_bytes: [&[u8]; 1] = [b"NOT_A_VALID_IMAGE_OR_KTX2"];
    let bad_upload_err = upload_load_10d_to_gpu_with_textures(&mut gpu, &load, &bad_tex_bytes)
        .expect_err("corrupt texture upload must fail closed under strict mode");

    // Failure class 3: Silent Anvil tier downgrades rejected with typed AnvilRuntimeError.
    let req_h3 = AnvilRuntimeProfile::H3.knobs();
    let mut bad_gi = req_h3;
    bad_gi.gi_quality_tier = AnvilGiLadderTier::H0H1IblOnly;
    let gi_err = gpu
        .apply_anvil_knobs_with_strict(req_h3, bad_gi, true)
        .expect_err("silent H3 -> H0H1IblOnly GI downgrade must fail closed");
    assert!(matches!(
        gi_err,
        AnvilRuntimeError::SilentGiDowngrade { .. }
    ));

    let mut bad_svt = req_h3;
    bad_svt.svt_min_allowed_mip = 5;
    assert!(matches!(
        gpu.apply_anvil_knobs_with_strict(req_h3, bad_svt, true),
        Err(AnvilRuntimeError::SilentPipelineDowngrade {
            subsystem: "svt_residency",
            ..
        })
    ));

    let mut bad_mesh = req_h3;
    bad_mesh.meshlet_error_threshold_px = 4.0;
    assert!(matches!(
        gpu.apply_anvil_knobs_with_strict(req_h3, bad_mesh, true),
        Err(AnvilRuntimeError::SilentPipelineDowngrade {
            subsystem: "meshlet_lod",
            ..
        })
    ));

    let mut bad_ao = req_h3;
    bad_ao.ao_mode = AnvilAoMode::Off;
    assert!(matches!(
        gpu.apply_anvil_knobs_with_strict(req_h3, bad_ao, true),
        Err(AnvilRuntimeError::SilentPipelineDowngrade {
            subsystem: "ao",
            ..
        })
    ));

    let req_h6 = AnvilRuntimeProfile::H6MultiDisplay.knobs();
    let mut bad_h6 = req_h6;
    bad_h6.ssr_mode = AnvilSsrMode::FullRes;
    assert!(matches!(
        gpu.apply_anvil_knobs_with_strict(req_h6, bad_h6, true),
        Err(AnvilRuntimeError::H6SeamSafetyViolation { .. })
    ));

    // Failure class 4: Non-zero RenderFallbackCounters detected fail-closed.
    assert!(
        gpu.assert_strict_no_fallback_clean().is_err(),
        "dirty fallback counters after injected missing digest must fail closed"
    );

    // Failure class 5: Legacy v1 meshlet DAG without v2 geometry streams rejected fail-closed.
    let mut good_mat = MaterialRecord::legacy_default();
    good_mat.id = 1;
    good_mat.clearcoat_weight = 0.25;
    load.materials = vec![good_mat];
    gpu.reset_fallback_counters();
    upload_load_10d_to_gpu_with_textures(&mut gpu, &load, &[])
        .expect("positive control upload must succeed");
    let legacy_dag = MshlV2Dag {
        version: MSHL_VERSION_V1,
        flags: 0,
        master_vertex_count: 0,
        master_triangle_count: 0,
        cohort_count: 0,
        max_lod_level: 0,
        groups: Vec::new(),
        clusters: Vec::new(),
        vertex_indices: Vec::new(),
        triangle_micro_indices: Vec::new(),
    };
    let legacy_dag_err = gpu
        .configure_meshlet_dag(&legacy_dag, 3)
        .expect_err("legacy v1 meshlet DAG without v2 geometry streams must fail closed");

    // Positive control: clean H3 profile + clean fallback counters pass cleanly.
    let ok_summary = gpu
        .apply_anvil_profile(AnvilRuntimeProfile::H3)
        .expect("positive control H3 profile must succeed");
    gpu.assert_strict_no_fallback_clean()
        .expect("positive control fallback counters must be clean");

    json!({
        "missing_mat5_digest_rejected": true,
        "corrupt_texture_upload_rejected": !bad_upload_err.is_empty(),
        "silent_gi_downgrade_rejected": true,
        "silent_svt_downgrade_rejected": true,
        "silent_meshlet_downgrade_rejected": true,
        "silent_ao_downgrade_rejected": true,
        "h6_seam_safety_violation_rejected": true,
        "dirty_fallback_counters_rejected": true,
        "legacy_v1_dag_rejected": !legacy_dag_err.is_empty(),
        "positive_control_profile": ok_summary.anvil_profile,
        "positive_control_fallback_clean": gpu.fallback_counters().is_clean(),
    })
}
