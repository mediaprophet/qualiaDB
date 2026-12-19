//! WP-SOTA-09 Multi-Layer Height-Blended Terrain Splatting, Triplanar Cliff & Decals Probe.

use std::path::Path;

use qualia_core_db::render::gpu::{
    AovOutputMode, PortalGpu, RenderPassTrace, TerrainDecalGpu, TerrainMaterialConfig,
    TerrainMeshInput,
};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};

use super::terrain_probe_textures::{
    build_layer_textures, build_splat_map, valley_height, WATER_LEVEL_Y,
};
use super::write_rgba8_png;

pub fn run_terrain_triplanar_probe(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, RenderPassTrace) {
    let mut r = PortalGpu::new_offscreen(width, height, 0).expect("terrain triplanar renderer");
    r.set_sky_preset(0);
    r.set_lighting(-0.62, 0.68, 0.39, 2.35, 0.38);
    r.set_shadows_enabled(true);
    r.set_screen_space_ao_enabled(true);
    r.set_screen_space_ao(0.85, 0.90, 0.018);
    r.set_screen_space_ao_sample_count(12);
    r.set_camera_target(-0.34, 0.44, 6.2, -0.15, 0.72, -0.10);

    let min_xz = [-5.0, -5.0];
    let max_xz = [5.0, 5.0];
    let mesh = TerrainMeshInput::from_heightfield(96, 96, min_xz, max_xz, valley_height)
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

    r.upload_terrain(&mesh, &cfg, &layer_textures, &splat_rgba, (64, 64))
        .expect("upload valley terrain");

    // Canonical water.wgsl river channel meeting the glistening wet shoreline band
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

    // Apply 2 projected world-space decals before the first live Beauty frame so RenderPassTrace
    // captures ibl_cubemap_convolve + ao_prepass + ao_generate + ao_temporal_denoise +
    // sun_shadow_csm4 + sky + terrain_splat + water + bloom in one production frame.
    let decals = [
        TerrainDecalGpu::disk(
            [-2.55, valley_height(-2.55, 0.35), 0.35],
            0.85,
            0.65,
            [0.055, 0.085, 0.035],
            0.90,
            0.92,
            0.30,
            0.35,
        ),
        TerrainDecalGpu::oriented_box(
            [-1.30, valley_height(-1.30, 1.05), 1.05],
            [0.48, 1.05],
            0.85,
            0.28,
            [0.045, 0.038, 0.030],
            0.92,
            0.10,
            0.90,
            0.25,
        ),
    ];
    r.set_terrain_decals(&decals);

    let beauty = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.25, &SystemTelemetry::default())
        .expect("render terrain beauty");
    let trace = r.last_pass_trace().clone();
    let albedo = r
        .render_aov_rgba8(AovOutputMode::Albedo, 0.25, &SystemTelemetry::default())
        .expect("render terrain albedo");
    let normal = r
        .render_aov_rgba8(AovOutputMode::Normal, 0.25, &SystemTelemetry::default())
        .expect("render terrain normal");
    let orm = r
        .render_aov_rgba8(AovOutputMode::Orm, 0.25, &SystemTelemetry::default())
        .expect("render terrain orm");

    // In-memory baseline without decals to verify exact decal albedo & roughness deltas
    r.set_terrain_decals(&[]);
    let albedo_no_decals = r
        .render_aov_rgba8(AovOutputMode::Albedo, 0.25, &SystemTelemetry::default())
        .expect("render baseline terrain albedo");
    let orm_no_decals = r
        .render_aov_rgba8(AovOutputMode::Orm, 0.25, &SystemTelemetry::default())
        .expect("render baseline terrain orm");

    write_rgba8_png(
        &out_dir.join("terrain_triplanar.png"),
        width,
        height,
        &beauty,
    );
    write_rgba8_png(
        &out_dir.join("terrain_triplanar_albedo.png"),
        width,
        height,
        &albedo,
    );
    write_rgba8_png(
        &out_dir.join("terrain_triplanar_normal.png"),
        width,
        height,
        &normal,
    );
    write_rgba8_png(
        &out_dir.join("terrain_triplanar_orm.png"),
        width,
        height,
        &orm,
    );

    // 1. Live pass-trace verification
    let terrain_pass = trace
        .find_pass("terrain_splat")
        .expect("terrain_splat pass must appear in render_pass_trace.json");
    assert!(terrain_pass.draws > 0);
    assert!(
        trace.find_pass("water").is_some(),
        "valley river water pass must execute"
    );
    assert!(
        trace
            .find_pass("sun_shadow_csm4")
            .is_some_and(|p| p.draws > 0),
        "terrain must participate in sun_shadow_csm4"
    );
    assert!(
        trace.find_pass("ao_prepass").is_some_and(|p| p.draws > 0)
            && trace
                .find_pass("ao_temporal_denoise")
                .is_some_and(|p| p.draws > 0),
        "terrain must participate in GTAO prepass & temporal denoise"
    );
    assert!(trace.strict_no_fallback && trace.fallback_counters.is_clean());

    // 2. Steep cliff (> 55 deg, normal.y < 0.57) triplanar horizontal + vertical detail check
    let mut cliff_pixels = 0usize;
    let mut cliff_h_grad_sum = 0.0f64;
    let mut cliff_v_grad_sum = 0.0f64;
    let luma_at = |buf: &[u8], x: u32, y: u32| -> f64 {
        let i = ((y * width + x) * 4) as usize;
        0.2126 * f64::from(buf[i]) / 255.0
            + 0.7152 * f64::from(buf[i + 1]) / 255.0
            + 0.0722 * f64::from(buf[i + 2]) / 255.0
    };
    let is_steep_cliff = |x: u32, y: u32| -> bool {
        let i = ((y * width + x) * 4) as usize;
        if normal[i] == 0 && normal[i + 1] == 0 && normal[i + 2] == 0 {
            return false;
        }
        let ny = (f64::from(normal[i + 1]) / 255.0) * 2.0 - 1.0;
        let nx = (f64::from(normal[i]) / 255.0) * 2.0 - 1.0;
        ny < 0.57 && ny > -0.25 && nx < -0.35
    };
    for y in 1..(height - 1) {
        for x in 1..(width - 1) {
            if is_steep_cliff(x, y) && is_steep_cliff(x + 1, y) && is_steep_cliff(x, y + 1) {
                let c = luma_at(&albedo, x, y);
                cliff_h_grad_sum += (luma_at(&albedo, x + 1, y) - c).abs();
                cliff_v_grad_sum += (luma_at(&albedo, x, y + 1) - c).abs();
                cliff_pixels += 1;
            }
        }
    }
    let cliff_h_grad = cliff_h_grad_sum / cliff_pixels.max(1) as f64;
    let cliff_v_grad = cliff_v_grad_sum / cliff_pixels.max(1) as f64;
    let cliff_aniso_ratio =
        cliff_h_grad.min(cliff_v_grad) / cliff_h_grad.max(cliff_v_grad).max(1e-6);

    // 3. Shoreline wetness verification via ORM roughness (G channel) + Albedo darkening
    let mut wet_rough_sum = 0.0f64;
    let mut wet_albedo_sum = 0.0f64;
    let mut wet_count = 0usize;
    let mut dry_rough_sum = 0.0f64;
    let mut dry_albedo_sum = 0.0f64;
    let mut dry_count = 0usize;
    for y in 0..height {
        for x in 0..width {
            let i = ((y * width + x) * 4) as usize;
            if orm_no_decals[i] == 0 && orm_no_decals[i + 1] == 0 {
                continue;
            }
            let ny = (f64::from(normal[i + 1]) / 255.0) * 2.0 - 1.0;
            if ny < 0.65 {
                continue;
            }
            let rough = f64::from(orm_no_decals[i + 1]) / 255.0;
            let lum = luma_at(&albedo_no_decals, x, y);
            if rough < 0.42 {
                wet_rough_sum += rough;
                wet_albedo_sum += lum;
                wet_count += 1;
            } else if rough > 0.75 {
                dry_rough_sum += rough;
                dry_albedo_sum += lum;
                dry_count += 1;
            }
        }
    }
    let wet_rough_mean = wet_rough_sum / wet_count.max(1) as f64;
    let dry_rough_mean = dry_rough_sum / dry_count.max(1) as f64;
    let wet_albedo_mean = wet_albedo_sum / wet_count.max(1) as f64;
    let dry_albedo_mean = dry_albedo_sum / dry_count.max(1) as f64;

    // 4. Projected world-space decal verification (exact delta vs no-decal render)
    let mut decal_pixels = 0usize;
    let mut decal_albedo_delta_sum = 0.0f64;
    let mut max_puddle_rough_drop = 0.0f64;
    for y in 0..height {
        for x in 0..width {
            let i = ((y * width + x) * 4) as usize;
            let dr = (f64::from(albedo[i]) - f64::from(albedo_no_decals[i])).abs() / 255.0;
            let dg = (f64::from(albedo[i + 1]) - f64::from(albedo_no_decals[i + 1])).abs() / 255.0;
            let db = (f64::from(albedo[i + 2]) - f64::from(albedo_no_decals[i + 2])).abs() / 255.0;
            let d_alb = (dr + dg + db) / 3.0;
            let rough_drop = (f64::from(orm_no_decals[i + 1]) - f64::from(orm[i + 1])) / 255.0;
            if d_alb > 0.03 || rough_drop > 0.10 {
                decal_pixels += 1;
                decal_albedo_delta_sum += d_alb;
                if rough_drop > max_puddle_rough_drop {
                    max_puddle_rough_drop = rough_drop;
                }
            }
        }
    }
    let decal_mean_albedo_delta = decal_albedo_delta_sum / decal_pixels.max(1) as f64;

    assert!(
        cliff_pixels >= 1200
            && cliff_h_grad > 0.005
            && cliff_v_grad > 0.005
            && cliff_aniso_ratio > 0.35,
        "steep cliff must display crisp unstretched 2D triplanar detail: px={cliff_pixels} h_grad={cliff_h_grad:.5} v_grad={cliff_v_grad:.5} ratio={cliff_aniso_ratio:.3}"
    );
    assert!(
        wet_count >= 500
            && dry_count >= 1500
            && wet_rough_mean < dry_rough_mean - 0.35
            && wet_albedo_mean < dry_albedo_mean * 0.78,
        "shoreline wetness must visibly darken albedo & lower roughness: wet_px={wet_count} dry_px={dry_count} wet_r={wet_rough_mean:.3} dry_r={dry_rough_mean:.3} wet_alb={wet_albedo_mean:.3} dry_alb={dry_albedo_mean:.3}"
    );
    assert!(
        decal_pixels >= 400 && decal_mean_albedo_delta > 0.05 && max_puddle_rough_drop > 0.35,
        "projected decals must modify terrain albedo & puddle roughness: px={decal_pixels} mean_alb_delta={decal_mean_albedo_delta:.4} max_rough_drop={max_puddle_rough_drop:.3}"
    );

    let metrics = json!({
        "image": "terrain_triplanar.png",
        "albedo_image": "terrain_triplanar_albedo.png",
        "normal_image": "terrain_triplanar_normal.png",
        "orm_image": "terrain_triplanar_orm.png",
        "terrain_splat_draws": terrain_pass.draws,
        "active_tonemap": trace.active_tonemap,
        "hdr_active": trace.hdr_active,
        "strict_no_fallback": trace.strict_no_fallback,
        "steep_cliff_triplanar": {
            "cliff_pixels": cliff_pixels,
            "horizontal_grad": cliff_h_grad,
            "vertical_grad": cliff_v_grad,
            "isotropy_ratio": cliff_aniso_ratio
        },
        "shoreline_wetness": {
            "wet_pixels": wet_count,
            "dry_pixels": dry_count,
            "wet_roughness_mean": wet_rough_mean,
            "dry_roughness_mean": dry_rough_mean,
            "wet_albedo_luma_mean": wet_albedo_mean,
            "dry_albedo_luma_mean": dry_albedo_mean
        },
        "projected_decals": {
            "decal_count": decals.len(),
            "modified_pixels": decal_pixels,
            "mean_albedo_delta": decal_mean_albedo_delta,
            "max_puddle_roughness_drop": max_puddle_rough_drop
        },
        "meets_sota_terrain_triplanar_gate": true,
        "status": "pass_wp_sota_09"
    });
    (metrics, trace)
}
