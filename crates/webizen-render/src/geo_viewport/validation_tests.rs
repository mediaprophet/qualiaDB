// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for `webizen_render::geo_viewport` GPU pipelines:
//! 1. `prism` `ValidationFlags::all()` + `Capabilities::all()` + SPIR-V + struct span
//!    validation on all 3 new WGSL shaders (`cdlod_terrain.wgsl`, `vector_overlay.wgsl`,
//!    `atmosphere_limb.wgsl`), plus WebGL2 GLSL ES 300 emission checks.
//! 2. CDLOD morph continuity, crack-free vertical skirt alignment, seam delta, and
//!    `f64 -> f32` floating-origin precision checks.
//! 3. Curved Earth-surface projection, MVT tile decoding, polyline/building builders,
//!    and SDF label packing checks.
//! 4. Rayleigh/Mie/Ozone atmosphere optical depth, horizon limb, and orbital (`M0`)
//!    to ground (`M2`) scaling checks.

use super::cdlod_pipeline::{
    build_cdlod_unit_patch_mesh, compute_curved_earth_drop_cpu,
    evaluate_cdlod_vertex_world_rel_cpu, max_adjacent_dem_seam_delta_m,
    prepare_cdlod_nodes_floating_origin_f64, CdlodFrameUniforms, CdlodNodeInstanceGpu,
    CdlodPipelineError, CDLOD_TERRAIN_WGSL,
};
use super::geo_tessellation_capped::{CdlodNodeSpec, StrokeJoinCapStyle};
use super::limb_pipeline::{
    evaluate_limb_optical_depth_cpu, evaluate_ozone_density_cpu, AtmosphereLimbUniforms,
    ATMOSPHERE_LIMB_WGSL,
};
use super::mvt_pmtiles_curved_labels::layout_glyphs_along_centerline;
use super::sky_atmosphere_limb::AtmosphereParams;
use super::vector_builders::{
    build_curved_building_extrusion_mesh, build_curved_polyline_overlay_mesh,
    mvt_tile_point_to_wgs84, pack_curved_glyph_quads_to_sdf_instances,
    project_wgs84_to_floating_enu_f32,
};
use super::vector_pipeline::{
    SdfGlyphInstanceGpu, VectorFeatureKind, VectorOverlayUniforms, VectorOverlayVertex,
    VECTOR_OVERLAY_WGSL,
};

fn assert_wgsl_valid_prism_and_spirv(
    label: &str,
    wgsl_source: &str,
    expected_entries: &[(&str, prism::ShaderStage)],
    expected_uniform_struct: (&str, u32),
) {
    let module = prism::front::wgsl::parse_str(wgsl_source)
        .unwrap_or_else(|e| panic!("{label} WGSL parse failed:\n{}", e.emit_to_string(wgsl_source)));
    let info = prism::valid::Validator::new(
        prism::valid::ValidationFlags::all(),
        prism::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{label} prism ValidationFlags::all() failed: {e:?}"));

    let spv = prism::back::spv::write_vec(
        &module,
        &info,
        &prism::back::spv::Options::default(),
        None,
    )
    .unwrap_or_else(|e| panic!("{label} SPIR-V emission failed: {e}"));
    assert_eq!(
        spv.first().copied(),
        Some(0x0723_0203),
        "{label} SPIR-V missing magic word"
    );

    let (struct_name, expected_span) = expected_uniform_struct;
    let found_span = module.types.iter().find_map(|(_, ty)| {
        if ty.name.as_deref() == Some(struct_name) {
            if let prism::TypeInner::Struct { span, .. } = ty.inner {
                return Some(span);
            }
        }
        None
    });
    assert_eq!(
        found_span,
        Some(expected_span),
        "{label} WGSL struct `{struct_name}` byte span mismatch"
    );

    for &(entry_name, stage) in expected_entries {
        let ep_found = module
            .entry_points
            .iter()
            .any(|ep| ep.name == entry_name && ep.stage == stage);
        assert!(ep_found, "{label} missing entry point `{entry_name}`");

        let glsl = etalon_render::prism_webgl2::bridge::compile_wgsl_to_glsl_es300(
            wgsl_source,
            entry_name,
            stage,
        )
        .unwrap_or_else(|e| {
            panic!("{label} entry `{entry_name}` WebGL2 GLSL ES 300 emission failed: {e}")
        });
        assert!(
            glsl.source.starts_with("#version 300 es"),
            "{label} entry `{entry_name}` missing #version 300 es header"
        );
    }
}

#[test]
fn cdlod_terrain_wgsl_passes_prism_spirv_and_webgl2() {
    assert_wgsl_valid_prism_and_spirv(
        "cdlod_terrain.wgsl",
        CDLOD_TERRAIN_WGSL,
        &[
            ("vs_cdlod_terrain", prism::ShaderStage::Vertex),
            ("fs_cdlod_terrain", prism::ShaderStage::Fragment),
        ],
        (
            "CdlodFrameUniforms",
            core::mem::size_of::<CdlodFrameUniforms>() as u32,
        ),
    );
}

#[test]
fn vector_overlay_wgsl_passes_prism_spirv_and_webgl2() {
    assert_wgsl_valid_prism_and_spirv(
        "vector_overlay.wgsl",
        VECTOR_OVERLAY_WGSL,
        &[
            ("vs_vector_feature", prism::ShaderStage::Vertex),
            ("fs_vector_feature", prism::ShaderStage::Fragment),
            ("vs_sdf_label", prism::ShaderStage::Vertex),
            ("fs_sdf_label", prism::ShaderStage::Fragment),
        ],
        (
            "VectorOverlayUniforms",
            core::mem::size_of::<VectorOverlayUniforms>() as u32,
        ),
    );
}

#[test]
fn atmosphere_limb_wgsl_passes_prism_spirv_and_webgl2() {
    assert_wgsl_valid_prism_and_spirv(
        "atmosphere_limb.wgsl",
        ATMOSPHERE_LIMB_WGSL,
        &[
            ("vs_atmosphere_limb", prism::ShaderStage::Vertex),
            ("fs_atmosphere_limb", prism::ShaderStage::Fragment),
        ],
        (
            "AtmosphereLimbUniforms",
            core::mem::size_of::<AtmosphereLimbUniforms>() as u32,
        ),
    );
}

#[test]
fn cdlod_patch_rejects_odd_or_tiny_subdivisions() {
    assert!(matches!(
        build_cdlod_unit_patch_mesh(0),
        Err(CdlodPipelineError::InvalidSubdivisions(0))
    ));
    assert!(matches!(
        build_cdlod_unit_patch_mesh(1),
        Err(CdlodPipelineError::InvalidSubdivisions(1))
    ));
    assert!(matches!(
        build_cdlod_unit_patch_mesh(5),
        Err(CdlodPipelineError::InvalidSubdivisions(5))
    ));
}

#[test]
fn cdlod_morph_and_skirt_continuity_across_range() {
    let subdiv = 8u32;
    let (verts, indices) = build_cdlod_unit_patch_mesh(subdiv).unwrap();
    let side = (subdiv + 1) as usize;
    assert_eq!(verts.len(), side * side + 4 * side);
    assert_eq!(indices.len(), ((subdiv * subdiv + 4 * subdiv) * 6) as usize);

    // 5x5 sloping DEM
    let mut dem = [0.0_f32; 25];
    for y in 0..5 {
        for x in 0..5 {
            dem[y * 5 + x] = 450.0 + x as f32 * 12.5 + y as f32 * 8.0;
        }
    }

    let inst = CdlodNodeInstanceGpu {
        rel_origin_and_size: [0.0, 0.0, 0.0, 256.0],
        dem_uv_rect: [0.0, 0.0, 1.0, 1.0],
        morph_skirt_lod: [100.0, 300.0, 4.0, 2.0],
        elevation_and_layer: [1.0, 0.0, 64.0, 0.4],
    };
    let mut frame = CdlodFrameUniforms::default();
    frame.grid_and_flags = [1.0 / subdiv as f32, 0.82, 1.0, 0.0];

    // Verify monotonic odd-vertex morphing into parent even vertex as morph_k goes 0 -> 1
    let odd_idx = side + 1; // (ix=1, iy=1) -> odd parity (1, 1)
    let even_parent_idx = 0; // (ix=0, iy=0)
    let odd_v = verts[odd_idx];
    let even_v = verts[even_parent_idx];
    assert_eq!(odd_v.morph_parity, [1.0, 1.0]);

    let mut direct_inst = inst;
    direct_inst.morph_skirt_lod[1] = 0.0; // direct morph_factor mode
    direct_inst.morph_skirt_lod[0] = 0.0;
    let (p0, k0) = evaluate_cdlod_vertex_world_rel_cpu(&odd_v, &direct_inst, &frame, &dem, 5, 5);
    assert_eq!(k0, 0.0);

    direct_inst.morph_skirt_lod[0] = 0.5;
    let (p_mid, k_mid) =
        evaluate_cdlod_vertex_world_rel_cpu(&odd_v, &direct_inst, &frame, &dem, 5, 5);
    assert!((k_mid - 0.5).abs() < 1e-6);

    direct_inst.morph_skirt_lod[0] = 1.0;
    let (p1, k1) = evaluate_cdlod_vertex_world_rel_cpu(&odd_v, &direct_inst, &frame, &dem, 5, 5);
    let (p_parent, _) =
        evaluate_cdlod_vertex_world_rel_cpu(&even_v, &direct_inst, &frame, &dem, 5, 5);
    assert_eq!(k1, 1.0);
    for axis in 0..3 {
        assert!(
            (p1[axis] - p_parent[axis]).abs() < 1e-4,
            "morphed odd vertex must snap onto even parent on axis {axis}"
        );
    }
    // Midpoint position lies monotonically between unmorphed and snapped positions
    assert!(p_mid[0] < p0[0] && p_mid[0] > p1[0]);
    assert!(p_mid[2] < p0[2] && p_mid[2] > p1[2]);

    // Verify every skirt bottom vertex tracks its exact top border vertex XZ and drops by skirt_drop_m
    let skirt_drop = direct_inst.morph_skirt_lod[2];
    let south_top_start = 0usize;
    let south_bot_start = side * side;
    for step in 0..side {
        let top_v = verts[south_top_start + step];
        let bot_v = verts[south_bot_start + step];
        let (pt, _) = evaluate_cdlod_vertex_world_rel_cpu(&top_v, &direct_inst, &frame, &dem, 5, 5);
        let (pb, _) = evaluate_cdlod_vertex_world_rel_cpu(&bot_v, &direct_inst, &frame, &dem, 5, 5);
        assert!((pt[0] - pb[0]).abs() < 1e-5, "skirt X crack at step {step}");
        assert!((pt[2] - pb[2]).abs() < 1e-5, "skirt Z crack at step {step}");
        assert!(
            ((pt[1] - pb[1]) - skirt_drop).abs() < 1e-4,
            "skirt drop mismatch at step {step}"
        );
    }
}

#[test]
fn cdlod_floating_origin_and_dem_seam_check() {
    let nodes = [
        CdlodNodeSpec {
            min_xy: [0.0, 0.0],
            size_m: 500.0,
            lod_level: 1,
            morph_factor: 0.25,
        },
        CdlodNodeSpec {
            min_xy: [500.0, 0.0],
            size_m: 500.0,
            lod_level: 1,
            morph_factor: 0.75,
        },
    ];
    let instances = prepare_cdlod_nodes_floating_origin_f64(
        &nodes,
        [52_000.0, 104_000.0],
        1000.0,
        [52_128.0, 468.5, 104_128.0],
        0.2,
        10.0,
    );
    assert_eq!(instances.len(), 2);
    assert!((instances[0].rel_origin_and_size[0] - (-128.0)).abs() < 1e-4);
    assert!((instances[0].rel_origin_and_size[1] - (-468.5)).abs() < 1e-4);
    assert!((instances[1].rel_origin_and_size[0] - 372.0).abs() < 1e-4);
    // Skirt enforced >= MIN_CDLOD_SKIRT_DROP_M (1.5 m)
    assert!(instances[0].morph_skirt_lod[2] >= 1.5);

    let west_dem = [100.0_f32, 101.0, 102.0, 103.0];
    let east_dem = [101.02_f32, 102.0, 103.03, 104.0];
    let seam = max_adjacent_dem_seam_delta_m(&west_dem, &east_dem, 2, true).unwrap();
    assert!(seam < 0.05, "adjacent seam delta {seam} >= 0.05 m");
}

#[test]
fn curved_earth_projection_vector_builders_and_sdf_labels() {
    // MVT center of zoom 0 tile is (0 deg, 0 deg)
    let (lat0, lon0) = mvt_tile_point_to_wgs84(0, 0, 0, 4096, 2048.0, 2048.0);
    assert!(lat0.abs() < 1e-6 && lon0.abs() < 1e-6);

    // 10 km away curved Earth drop matches d^2 / (2R) to < 0.1 mm
    let r = 6_371_008.8_f32;
    let d = 10_000.0_f32;
    let drop = compute_curved_earth_drop_cpu(d * d, r);
    let expected = -(d * d) / (2.0 * r);
    assert!((drop - expected).abs() < 1e-3, "drop={drop}, expected={expected}");

    let p_flat = project_wgs84_to_floating_enu_f32(
        -35.3219 + 0.09,
        148.9394,
        468.5,
        -35.3219,
        148.9394,
        468.5,
        [0.0, 0.0, 0.0],
        false,
    );
    let p_curved = project_wgs84_to_floating_enu_f32(
        -35.3219 + 0.09,
        148.9394,
        468.5,
        -35.3219,
        148.9394,
        468.5,
        [0.0, 0.0, 0.0],
        true,
    );
    assert!(p_curved[1] < p_flat[1] - 5.0, "10 km north must curve downward");

    // Road polyline mesh
    let (road_v, road_i) = build_curved_polyline_overlay_mesh(
        &[[0.0, 0.0, 0.0], [20.0, 1.0, 0.0], [40.0, 2.0, 15.0]],
        3.5,
        StrokeJoinCapStyle::MiterCapped { miter_limit: 2.0 },
        VectorFeatureKind::Road,
        0.04,
        [52, 54, 58, 255],
        [180, 180, 175, 255],
        65_536,
    )
    .unwrap();
    assert!(!road_v.is_empty() && !road_i.is_empty());
    assert_eq!(core::mem::size_of::<VectorOverlayVertex>(), 48);

    // 2.5D extruded building footprint
    let footprint = [[0.0, 0.0], [10.0, 0.0], [10.0, 8.0], [0.0, 8.0]];
    let (b_verts, b_idx) = build_curved_building_extrusion_mesh(
        &footprint,
        10.0,
        6.5,
        0.02,
        [140, 130, 120, 255],
        [190, 185, 175, 255],
        65_536,
    )
    .unwrap();
    assert_eq!(b_verts.len(), 4 + 16);
    assert_eq!(b_idx.len(), 6 + 24);
    assert!(b_verts.iter().any(|v| (v.rel_pos_m[1] - 16.5).abs() < 1e-4));

    // Curved SDF label instance packing
    let quads = layout_glyphs_along_centerline(
        &[[0.0, 0.0], [40.0, 4.0], [80.0, 12.0]],
        "COTTER",
        10.0,
        12.0,
        core::f32::consts::FRAC_PI_4,
        0xFFFF_FFFF,
        16_384,
    )
    .unwrap();
    let glyphs = pack_curved_glyph_quads_to_sdf_instances(&quads, [0, 0, 0, 220]);
    assert_eq!(glyphs.len(), 6);
    assert_eq!(core::mem::size_of::<SdfGlyphInstanceGpu>(), 48);
}

#[test]
fn atmosphere_limb_optical_depth_ozone_and_orbital_to_ground_scaling() {
    let params = AtmosphereParams {
        planet_radius_m: 6_371_008.8,
        atmosphere_top_m: 100_000.0,
        rayleigh_scale_h_m: 8_000.0,
        mie_scale_h_m: 1_200.0,
        beta_rayleigh: [5.802e-6, 13.558e-6, 33.100e-6],
        mie_g: 0.76,
        beta_mie: [21.0e-6, 21.0e-6, 21.0e-6],
        sun_intensity: 20.0,
        sun_dir: [0.35, 0.72, 0.60],
        ozone_peak_h_m: 25_000.0,
    };
    let identity = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    // Ozone peaks cleanly at 25 km and vanishes outside [10 km, 40 km]
    assert!((evaluate_ozone_density_cpu(25_000.0, 25_000.0, 15_000.0) - 1.0).abs() < 1e-6);
    assert_eq!(evaluate_ozone_density_cpu(0.0, 25_000.0, 15_000.0), 0.0);
    assert_eq!(evaluate_ozone_density_cpu(45_000.0, 25_000.0, 15_000.0), 0.0);

    // Ground (M2 = 10 m): horizon optical depth strictly exceeds zenith optical depth,
    // and blue extinction strictly exceeds red extinction (Rayleigh lambda^-4 law).
    let ground = AtmosphereLimbUniforms::from_atmosphere_params(&params, 10.0, identity, 24, 6);
    let (tau_zenith, trans_zenith) =
        evaluate_limb_optical_depth_cpu(&ground, [0.0, 1.0, 0.0], 150_000.0);
    let (tau_horizon, trans_horizon) =
        evaluate_limb_optical_depth_cpu(&ground, [1.0, 0.02, 0.0], 500_000.0);
    assert!(tau_zenith[2] > tau_zenith[0], "Rayleigh zenith blue tau > red tau");
    assert!(
        tau_horizon[0] > tau_zenith[0] * 4.0,
        "horizon optical depth must strongly exceed zenith"
    );
    assert!(trans_zenith[0] > trans_horizon[0]);

    // Orbital (M0 = 400 km): ray tangent to atmosphere has non-zero limb depth;
    // ray pointing straight up to deep space has zero optical depth.
    let orbit = AtmosphereLimbUniforms::from_atmosphere_params(&params, 400_000.0, identity, 24, 6);
    let (tau_space, trans_space) =
        evaluate_limb_optical_depth_cpu(&orbit, [0.0, 1.0, 0.0], 1_000_000.0);
    assert_eq!(tau_space, [0.0, 0.0, 0.0]);
    assert_eq!(trans_space, [1.0, 1.0, 1.0]);

    // Grazing chord tangent below 6371+100 km from 400 km altitude intersects atmosphere limb
    let limb_dir = [0.946, -0.324, 0.0];
    let (tau_limb, trans_limb) =
        evaluate_limb_optical_depth_cpu(&orbit, limb_dir, 4_000_000.0);
    assert!(tau_limb[2] > 0.05 && trans_limb[2] < 1.0);
}
