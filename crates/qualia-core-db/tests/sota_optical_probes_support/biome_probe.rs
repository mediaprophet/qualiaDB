//! WP-SOTA-10 Outdoor Australian River-Valley Biome Scatter, 2-Phase HZB Indirect Culling &
//! Multi-LOD Showcase Probe.
//!
//! Combines every Phase 1-2 upgrade into one live production frame:
//! - `terrain.wgsl` multi-layer splatting + sheer granite triplanar cliff + wet shoreline + decals
//! - `water.wgsl` reflective river with cubemap IBL
//! - `foliage_lod.wgsl::biome_grass_scatter_indirect` -> GPU `STORAGE|VERTEX` + `STORAGE|INDIRECT`
//!   -> `pass.draw_indexed_indirect` curved Bézier grass blades
//! - `MeshSlabArenaGpu` + `SlabIndirectCullGpu` (2-phase HZB + frustum + 4-tier LOD) ->
//!   `pass.draw_indexed_indirect` hosting branching eucalyptus trunks, crisp alpha-tested
//!   double-sided leaf cards, Band 2 parallax impostors, Band 3 SGGX far-horizon crowns,
//!   riverbank boulders & fallen logs.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::path::Path;

use qualia_core_db::render::gpu::{
    AovOutputMode, BiomeWindUniformGpu, GrassScatterConfig, PortalGpu, RenderPassTrace,
    TerrainDecalGpu, TerrainMaterialConfig, TerrainMeshInput,
};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};

use super::biome_probe_assets::{
    build_eucalyptus_canopy_asset, build_eucalyptus_trunk_asset, build_fallen_timber_asset,
    build_riverbank_boulder_asset, build_slab_texture_layers, build_valley_terrain_scatter_grid,
    valley_normal, SLAB_TEX_DIM,
};
use super::terrain_probe_textures::{
    build_layer_textures, build_splat_map, valley_height, WATER_LEVEL_Y,
};
use super::{non_black_pixel_fraction, write_rgba8_png};

pub fn run_biome_scatter_hzb_probe(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, RenderPassTrace) {
    let mut r = PortalGpu::new_offscreen(width, height, 0).expect("biome scatter renderer");
    r.set_sky_preset(0);
    r.set_lighting(-0.56, 0.72, 0.41, 2.50, 0.42);
    r.set_shadows_enabled(true);
    r.set_screen_space_ao_enabled(true);
    r.set_screen_space_ao(0.85, 0.85, 0.018);
    r.set_screen_space_ao_sample_count(12);
    // Sweeping valley vista framing hero LOD0 eucalyptus canopies, Band 2 parallax impostors,
    // cobalt-blue Band 3 SGGX cliff-ridge crowns, grounded boulders & logs, GPU-scattered grass,
    // reflective river, and sheer granite cliff.
    r.set_camera_target(-0.30, 0.22, 8.6, -0.15, 1.85, -0.75);

    let min_xz = [-5.0, -5.0];
    let max_xz = [5.0, 5.0];
    let terrain_mesh = TerrainMeshInput::from_heightfield(96, 96, min_xz, max_xz, valley_height)
        .expect("valley heightfield");
    let layer_textures = build_layer_textures();
    let splat_rgba = build_splat_map(64, min_xz, max_xz);

    let mut cfg = TerrainMaterialConfig::default();
    cfg.layer_count = 4;
    cfg.height_blend_depth = 0.14;
    cfg.cliff_slope_start_deg = 32.0;
    cfg.cliff_slope_end_deg = 52.0;
    cfg.cliff_layer_index = 2;
    cfg.water_level_y = WATER_LEVEL_Y;
    cfg.wet_band_height = 0.72;
    cfg.wetness_enabled = true;
    cfg.wet_albedo_scale = 0.44;
    cfg.wet_roughness = 0.13;
    cfg.triplanar_sharpness = 4.5;
    cfg.layers[0].scale_and_height = [0.65, 1.0, 0.0, 0.0];
    cfg.layers[1].scale_and_height = [0.85, 1.25, 0.06, 0.25];
    cfg.layers[2].scale_and_height = [0.60, 1.30, 0.08, 1.0];
    cfg.layers[3].scale_and_height = [0.70, 0.90, -0.04, 0.0];

    r.upload_terrain(&terrain_mesh, &cfg, &layer_textures, &splat_rgba, (64, 64))
        .expect("upload valley terrain");

    // Reflective river surface.
    r.set_water_surface([0.05, 0.17, 0.30], 0.88, 0.018, 1.3);
    r.set_water_quality(2);
    let water_pos = [
        [-1.8, WATER_LEVEL_Y, -5.0],
        [2.4, WATER_LEVEL_Y, -5.0],
        [2.4, WATER_LEVEL_Y, 5.0],
        [-1.8, WATER_LEVEL_Y, 5.0],
    ];
    let water_idx = [0u32, 1, 2, 0, 2, 3];
    r.upload_water_geometry(&water_pos, &water_idx)
        .expect("upload valley river water");

    // Root-soil skirts under hero eucalyptus trees & mossy riverbank tracks.
    let decals = [
        TerrainDecalGpu::disk(
            [-2.65, valley_height(-2.65, 0.95), 0.95],
            0.95,
            0.75,
            [0.065, 0.052, 0.036],
            0.90,
            0.92,
            0.35,
            0.40,
        ),
        TerrainDecalGpu::disk(
            [-3.45, valley_height(-3.45, -1.65), -1.65],
            1.05,
            0.80,
            [0.060, 0.050, 0.034],
            0.88,
            0.90,
            0.35,
            0.42,
        ),
    ];
    r.set_terrain_decals(&decals);

    // Upload 4-layer slab textures (bark, granite, alpha-tested eucalyptus leaf sprig, Band 2 impostor).
    let (albedos, normals) = build_slab_texture_layers();
    let albedo_refs: Vec<&[u8]> = albedos.iter().map(Vec::as_slice).collect();
    let normal_refs: Vec<&[u8]> = normals.iter().map(Vec::as_slice).collect();
    r.set_slab_textures(&albedo_refs, &normal_refs, SLAB_TEX_DIM, SLAB_TEX_DIM)
        .expect("upload slab texture array");

    // Upload 4 distinct multi-LOD assets into one shared MeshSlabArenaGpu (zero CPU merging!).
    let trunk_slot = r
        .upload_slab_mesh(&build_eucalyptus_trunk_asset())
        .expect("upload trunk asset");
    let canopy_slot = r
        .upload_slab_mesh(&build_eucalyptus_canopy_asset())
        .expect("upload canopy asset");
    let boulder_slot = r
        .upload_slab_mesh(&build_riverbank_boulder_asset())
        .expect("upload boulder asset");
    let timber_slot = r
        .upload_slab_mesh(&build_fallen_timber_asset())
        .expect("upload timber asset");

    r.set_slab_lod_thresholds_px([72.0, 46.0, 28.0]);
    let wind = BiomeWindUniformGpu {
        wind_dir_speed: [0.85, 0.0, 0.52, 1.65],
        time_and_params: [0.45, 0.35, 1.35, 0.0],
    };
    r.set_slab_wind(wind);

    let instances = super::biome_probe_textures::build_river_valley_slab_instances(
        trunk_slot,
        canopy_slot,
        boulder_slot,
        timber_slot,
    );
    r.set_slab_instances(&instances);

    // 100% GPU-driven terrain-grounded Bézier grass scatter (zero CPU blade pre-generation!).
    let scatter_grid = build_valley_terrain_scatter_grid(96, min_xz, max_xz);
    let grass_cfg = GrassScatterConfig {
        water_level_y: WATER_LEVEL_Y,
        water_margin_y: 0.16,
        min_normal_y: 0.80,
        cell_size_m: 0.32,
        min_height_m: 0.16,
        max_height_m: 0.40,
        density_threshold: 0.22,
        max_blades_per_cell: 14.0,
        min_half_width_m: 0.013,
        max_half_width_m: 0.024,
        min_lean: 0.26,
        max_lean: 0.58,
        root_sink_m: 0.015,
    };
    r.set_biome_grass_scatter(&scatter_grid, (96, 96), min_xz, max_xz, grass_cfg, wind)
        .expect("configure GPU biome grass scatter");

    // Render Beauty FIRST so RenderPassTrace captures every Phase 1-2 pass in one live frame!
    let beauty = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.45, &SystemTelemetry::default())
        .expect("render biome scatter beauty");
    let trace = r.last_pass_trace().clone();

    // Real GPU readback of slab cull counters AND every GPU-emitted grass blade!
    let cull_stats = r
        .readback_slab_cull_stats()
        .expect("readback GPU slab cull counters");
    let (gpu_blade_count, gpu_blades) = r
        .readback_biome_grass_instances()
        .expect("readback GPU-scattered grass blades");
    let grass_stats = r.last_biome_grass_stats();

    // Independent non-tautological audit of EVERY GPU-written grass blade against analytic valley geometry!
    assert!(
        gpu_blade_count > 1_000,
        "GPU grass scatter must emit >1000 grounded blades, got {gpu_blade_count}"
    );
    assert_eq!(
        gpu_blades.len(),
        gpu_blade_count as usize,
        "GPU blade buffer readback length must match DrawIndexedIndirectCommand::instance_count"
    );
    let mut underwater_blades = 0usize;
    let mut cliff_blades = 0usize;
    let mut max_ground_error_m = 0.0f32;
    for blade in &gpu_blades {
        let bx = blade.root_height[0];
        let by = blade.root_height[1] + grass_cfg.root_sink_m;
        let bz = blade.root_height[2];
        let true_h = valley_height(bx, bz);
        let true_n = valley_normal(bx, bz);
        max_ground_error_m = max_ground_error_m.max((by - true_h).abs());
        if true_h <= WATER_LEVEL_Y + 0.05 {
            underwater_blades += 1;
        }
        if true_n[1] < 0.72 {
            cliff_blades += 1;
        }
    }
    assert_eq!(
        underwater_blades, 0,
        "GPU grass scatter emitted {underwater_blades} blades underwater"
    );
    assert_eq!(
        cliff_blades, 0,
        "GPU grass scatter emitted {cliff_blades} blades on sheer granite cliffs"
    );
    assert!(
        max_ground_error_m < 0.12,
        "GPU grass blade terrain grounding error {max_ground_error_m:.4} m exceeds 0.12 m"
    );

    let lod_heatmap = r
        .render_aov_rgba8(AovOutputMode::LodHeatmap, 0.45, &SystemTelemetry::default())
        .expect("render biome scatter lod_heatmap");
    let shadow_aov = r
        .render_aov_rgba8(AovOutputMode::Shadow, 0.45, &SystemTelemetry::default())
        .expect("render biome scatter shadow");

    write_rgba8_png(
        &out_dir.join("biome_scatter_beauty.png"),
        width,
        height,
        &beauty,
    );
    write_rgba8_png(
        &out_dir.join("biome_scatter_lod_heatmap.png"),
        width,
        height,
        &lod_heatmap,
    );
    write_rgba8_png(
        &out_dir.join("biome_scatter_shadow.png"),
        width,
        height,
        &shadow_aov,
    );

    // Strict WP-SOTA-10 pass-trace & GPU indirect culling assertions.
    assert!(trace.strict_no_fallback);
    assert!(trace.fallback_counters.is_clean());
    assert!(trace.ibl_cubemap_bound);
    assert_eq!(trace.active_tonemap, "agx");
    assert!(
        trace
            .find_pass("ibl_cubemap_convolve")
            .is_some_and(|p| p.dispatches == 6),
        "ibl_cubemap_convolve must execute 6 dispatches"
    );
    assert!(
        trace
            .find_pass("hzb_indirect_cull")
            .is_some_and(|p| p.pipeline == "qualia_slab_cull_indirect_wgsl" && p.dispatches > 0),
        "hzb_indirect_cull must execute GPU slab indirect cull compute shader"
    );
    assert!(
        trace.find_pass("biome_foliage_grass").is_some_and(|p| {
            p.pipeline == "portal-biome-grass-indirect-hdr" && p.draws > 0 && p.dispatches > 0
        }),
        "biome_foliage_grass must execute GPU compute scatter and indirect blade draw"
    );
    assert!(
        trace
            .find_pass("terrain_splat")
            .is_some_and(|p| p.draws > 0),
        "terrain_splat must execute with draws > 0"
    );
    assert!(
        trace
            .find_pass("slab_mesh_opaque")
            .is_some_and(|p| p.draws > 0),
        "slab_mesh_opaque must execute indirect draws"
    );
    assert!(
        trace
            .find_pass("slab_mesh_alpha_mask")
            .is_some_and(|p| p.draws > 0),
        "slab_mesh_alpha_mask must execute indirect draws"
    );
    assert!(
        trace.find_pass("water").is_some_and(|p| p.draws > 0),
        "water must execute with draws > 0"
    );
    assert!(
        trace
            .find_pass("sun_shadow_csm4")
            .is_some_and(|p| p.draws > 0),
        "sun_shadow_csm4 must execute with draws > 0"
    );
    assert!(
        trace
            .find_pass("ao_temporal_denoise")
            .is_some_and(|p| p.draws > 0),
        "ao_temporal_denoise must execute with draws > 0"
    );
    assert!(cull_stats.used_gpu_compute);
    assert!(cull_stats.visible_instances > 0);
    assert!(cull_stats.culled_instances() > 0);
    assert_eq!(
        cull_stats.frustum_culled, 6,
        "GPU frustum cull must reject the 6 behind-camera instances"
    );
    assert_eq!(
        cull_stats.hzb_occluded, 4,
        "GPU 2-phase HZB cull must reject the 4 cliff-occluded instances: {cull_stats:?}"
    );
    assert!(
        cull_stats.lod_counts[0] > 0
            && cull_stats.lod_counts[2] > 0
            && cull_stats.lod_counts[3] > 0,
        "GPU LOD selection must produce LOD0, Band 2 Impostor, and Band 3 SGGX: {:?}",
        cull_stats.lod_counts
    );

    let beauty_coverage = non_black_pixel_fraction(&beauty);
    assert!(
        beauty_coverage > 0.90,
        "biome scatter beauty frame should cover viewport"
    );

    let metrics = json!({
        "status": "pass_wp_sota_10",
        "viewport": [width, height],
        "beauty_non_black_fraction": beauty_coverage,
        "slab_cull_stats": {
            "source": "gpu_counters_buf_readback",
            "total_instances": cull_stats.total_instances,
            "visible_instances": cull_stats.visible_instances,
            "culled_instances": cull_stats.culled_instances(),
            "frustum_culled": cull_stats.frustum_culled,
            "hzb_occluded": cull_stats.hzb_occluded,
            "subpixel_culled": cull_stats.subpixel_culled,
            "visible_groups": cull_stats.visible_groups,
            "lod_counts": cull_stats.lod_counts,
            "gpu_dispatches": cull_stats.gpu_dispatches,
            "used_gpu_compute": cull_stats.used_gpu_compute,
        },
        "biome_grass_stats": {
            "source": "gpu_indirect_and_blade_buf_readback",
            "scatter_cells": grass_stats.patch_count,
            "blade_count": gpu_blade_count,
            "gpu_dispatches": grass_stats.gpu_dispatches,
            "used_gpu_compute": grass_stats.used_gpu_compute,
            "underwater_blades": underwater_blades,
            "cliff_blades": cliff_blades,
            "max_ground_error_m": max_ground_error_m,
        },
        "outputs": [
            "biome_scatter_beauty.png",
            "biome_scatter_lod_heatmap.png",
            "biome_scatter_shadow.png",
        ]
    });
    (metrics, trace)
}
