//! WP-SOTA-06 Multi-Light Clustered Forward + LTC Area Light Optical Probe.

use std::path::Path;

use qualia_core_db::container_10d::MaterialRecord;
use qualia_core_db::render::gpu::{AovOutputMode, PortalGpu, RenderPassTrace, SceneLightGpu};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};

use super::probes::upload_scene;
use super::{write_rgba8_png, ProceduralScene};

fn sample_region_rgb_stats(
    rgba: &[u8],
    w: u32,
    h: u32,
    x0_f: f32,
    x1_f: f32,
    y0_f: f32,
    y1_f: f32,
) -> ([f64; 3], f64, f64) {
    let x0 = ((x0_f * w as f32).round() as u32).min(w.saturating_sub(1));
    let x1 = ((x1_f * w as f32).round() as u32).min(w);
    let y0 = ((y0_f * h as f32).round() as u32).min(h.saturating_sub(1));
    let y1 = ((y1_f * h as f32).round() as u32).min(h);
    let mut sum = [0.0f64; 3];
    let mut max_luma = 0.0f64;
    let mut count = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let idx = ((y * w + x) * 4) as usize;
            let r = f64::from(rgba[idx]) / 255.0;
            let g = f64::from(rgba[idx + 1]) / 255.0;
            let b = f64::from(rgba[idx + 2]) / 255.0;
            sum[0] += r;
            sum[1] += g;
            sum[2] += b;
            let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            max_luma = max_luma.max(luma);
            count += 1;
        }
    }
    let denom = count.max(1) as f64;
    let mean = [sum[0] / denom, sum[1] / denom, sum[2] / denom];
    let mean_luma = 0.2126 * mean[0] + 0.7152 * mean[1] + 0.0722 * mean[2];
    (mean, mean_luma, max_luma)
}

pub fn run_multi_light_cluster_probe(out_dir: &Path, w: u32, h: u32) -> (Value, RenderPassTrace) {
    let mut renderer = PortalGpu::new_offscreen(w, h, 0).expect("multi-light cluster renderer");
    renderer.set_sky_preset(0);
    // Dim dusk directional sun + low ambient so clustered local + LTC area lights dominate clearly.
    renderer.set_lighting(0.25, 0.22, 0.94, 0.06, 0.04);
    renderer.set_shadows_enabled(true);
    renderer.set_screen_space_ao_enabled(true);
    renderer.set_screen_space_ao(0.75, 0.85, 0.02);
    renderer.set_camera_target(0.0, 0.34, 4.35, 0.0, 0.42, -0.35);

    let mut scene = ProceduralScene::new();

    // Satin-glossy dark slate studio floor (roughness 0.14 so LTC rect highlight is crisp & rectangular)
    let mut floor_mat = MaterialRecord::legacy_default();
    floor_mat.base_color = [0.38, 0.40, 0.44, 1.0];
    floor_mat.metallic = 0.22;
    floor_mat.roughness = 0.14;
    let floor_id = scene.add_material(floor_mat);
    scene.add_quad(
        [
            [-6.0, 0.0, 6.0],
            [6.0, 0.0, 6.0],
            [6.0, 0.0, -5.0],
            [-6.0, 0.0, -5.0],
        ],
        [0.0, 1.0, 0.0],
        1.0,
        floor_id,
    );

    // Matte studio cyclorama back wall
    let mut wall_mat = MaterialRecord::legacy_default();
    wall_mat.base_color = [0.46, 0.48, 0.52, 1.0];
    wall_mat.metallic = 0.0;
    wall_mat.roughness = 0.85;
    let wall_id = scene.add_material(wall_mat);
    scene.add_quad(
        [
            [-6.0, 0.0, -2.85],
            [6.0, 0.0, -2.85],
            [6.0, 4.5, -2.85],
            [-6.0, 4.5, -2.85],
        ],
        [0.0, 0.0, 1.0],
        1.0,
        wall_id,
    );

    // Matte neutral pedestals on left (amber point) and right (cyan spot)
    let mut pillar_mat = MaterialRecord::legacy_default();
    pillar_mat.base_color = [0.78, 0.78, 0.78, 1.0];
    pillar_mat.metallic = 0.02;
    pillar_mat.roughness = 0.78;
    let pillar_id = scene.add_material(pillar_mat);
    scene.add_box([-1.85, 0.42, -0.35], [0.32, 0.42, 0.32], pillar_id);
    scene.add_box([1.85, 0.42, -0.35], [0.32, 0.42, 0.32], pillar_id);

    // Center-back polished chrome-satin sphere catching all 3 colored lights + LTC rect specular
    let mut sphere_mat = MaterialRecord::legacy_default();
    sphere_mat.base_color = [0.92, 0.93, 0.95, 1.0];
    sphere_mat.metallic = 0.92;
    sphere_mat.roughness = 0.09;
    let sphere_id = scene.add_material(sphere_mat);
    scene.add_uv_sphere([0.0, 0.56, -0.85], 0.52, 24, 36, sphere_id);

    // Visible emissive softbox frame matching the Rect LTC Area Light (placed 0.06m behind emitting plane)
    let mut softbox_mat = MaterialRecord::legacy_default();
    softbox_mat.base_color = [0.1, 0.1, 0.1, 1.0];
    softbox_mat.emissive = [2.6, 1.15, 2.35];
    softbox_mat.metallic = 0.0;
    softbox_mat.roughness = 0.9;
    let softbox_id = scene.add_material(softbox_mat);
    scene.add_quad(
        [
            [-0.85, 1.06, -2.28],
            [0.85, 1.06, -2.28],
            [0.85, 1.78, -2.28],
            [-0.85, 1.78, -2.28],
        ],
        [0.0, 0.0, 1.0],
        1.0,
        softbox_id,
    );

    upload_scene(&mut renderer, &scene).expect("upload multi-light studio scene");

    let lights = [
        // 0: Warm Amber Point Light (left side)
        SceneLightGpu::point([-1.95, 1.18, 0.35], 4.2, [1.0, 0.48, 0.10], 11.5),
        // 1: Cool Cyan Focused Spot Light (angled across right pedestal to cast a local shadow atlas shadow on the floor behind it!)
        SceneLightGpu::spot(
            [2.45, 2.05, 0.85],
            [-0.36, -0.78, -0.51],
            6.5,
            15.0f32.to_radians(),
            26.0f32.to_radians(),
            [0.08, 0.90, 1.0],
            28.0,
        )
        .with_shadows(true),
        // 2: Magenta-White Rectangular LTC Area Light (center-back panel reflecting on glossy floor & sphere)
        SceneLightGpu::area_rect(
            [0.0, 1.42, -2.22],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            0.85,
            0.36,
            8.0,
            [1.0, 0.42, 0.90],
            4.5,
        ),
    ];
    renderer.set_scene_lights(&lights);
    assert_eq!(renderer.scene_light_count(), 3);

    let beauty = renderer
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &SystemTelemetry::default())
        .expect("render multi_light_cluster beauty");
    let trace = renderer.last_pass_trace().clone();
    write_rgba8_png(&out_dir.join("multi_light_cluster.png"), w, h, &beauty);

    // Render an unshadowed local-spot reference on the same renderer to quantify exact cast shadow darkening.
    let mut lights_no_local_shadow = lights;
    lights_no_local_shadow[1] = lights_no_local_shadow[1].with_shadows(false);
    renderer.set_scene_lights(&lights_no_local_shadow);
    let beauty_no_spot_shadow = renderer
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &SystemTelemetry::default())
        .expect("render multi_light_cluster unshadowed spot reference");

    // Verify pass trace: cluster_light_cull, sun_shadow_csm4, and local_shadow_atlas executed cleanly.
    let cull_pass = trace
        .find_pass("cluster_light_cull")
        .expect("cluster_light_cull pass must be recorded in RenderPassTrace");
    assert!(
        cull_pass.dispatches > 0,
        "cluster_light_cull must execute GPU compute dispatches (> 0), got {}",
        cull_pass.dispatches
    );
    assert!(
        cull_pass
            .bound_resources
            .iter()
            .any(|r| r == "scene_lights:3"),
        "cluster_light_cull must bind 3 scene lights: {:?}",
        cull_pass.bound_resources
    );
    let csm_pass = trace
        .find_pass("sun_shadow_csm4")
        .expect("sun_shadow_csm4 pass must be recorded in RenderPassTrace");
    assert!(
        csm_pass.draws > 0 && csm_pass.bound_resources.iter().any(|r| r == "cascades:4"),
        "sun_shadow_csm4 must execute with 4 cascades: {csm_pass:?}"
    );
    let local_atlas_pass = trace
        .find_pass("local_shadow_atlas")
        .expect("local_shadow_atlas pass must be recorded in RenderPassTrace");
    assert!(
        local_atlas_pass.draws > 0
            && local_atlas_pass
                .bound_resources
                .iter()
                .any(|r| r == "slots:1"),
        "local_shadow_atlas must execute with >= 1 active slot and draws > 0: {local_atlas_pass:?}"
    );
    assert!(trace.strict_no_fallback);
    assert!(trace.fallback_counters.is_clean());
    assert_eq!(trace.active_tonemap, "agx");

    // Measure optical separation across the 3 distinct colored light zones:
    let (amber_rgb, amber_luma, amber_max) =
        sample_region_rgb_stats(&beauty, w, h, 0.08, 0.28, 0.56, 0.80);
    let (cyan_rgb, cyan_luma, cyan_max) =
        sample_region_rgb_stats(&beauty, w, h, 0.72, 0.92, 0.56, 0.80);
    let (ltc_rgb, ltc_luma, ltc_max) =
        sample_region_rgb_stats(&beauty, w, h, 0.40, 0.60, 0.65, 0.75);
    let (_dark_rgb, dark_luma, _) = sample_region_rgb_stats(&beauty, w, h, 0.01, 0.08, 0.04, 0.14);

    // Measure pixels darkened by the spotlight's local shadow behind the right pedestal vs unshadowed reference.
    let mut spot_shadowed_pixels = 0u64;
    let mut spot_shadow_luma_sum = 0.0f64;
    let mut spot_unshadowed_luma_sum = 0.0f64;
    let sx0 = ((0.52 * w as f32) as u32).min(w);
    let sx1 = ((0.92 * w as f32) as u32).min(w);
    let sy0 = ((0.42 * h as f32) as u32).min(h);
    let sy1 = ((0.82 * h as f32) as u32).min(h);
    for y in sy0..sy1 {
        for x in sx0..sx1 {
            let idx = ((y * w + x) * 4) as usize;
            let l_sh = (0.2126 * f64::from(beauty[idx])
                + 0.7152 * f64::from(beauty[idx + 1])
                + 0.0722 * f64::from(beauty[idx + 2]))
                / 255.0;
            let l_un = (0.2126 * f64::from(beauty_no_spot_shadow[idx])
                + 0.7152 * f64::from(beauty_no_spot_shadow[idx + 1])
                + 0.0722 * f64::from(beauty_no_spot_shadow[idx + 2]))
                / 255.0;
            if l_un - l_sh > 0.05 {
                spot_shadowed_pixels += 1;
                spot_shadow_luma_sum += l_sh;
                spot_unshadowed_luma_sum += l_un;
            }
        }
    }
    let spot_shadow_mean = spot_shadow_luma_sum / (spot_shadowed_pixels.max(1) as f64);
    let spot_unshadowed_mean = spot_unshadowed_luma_sum / (spot_shadowed_pixels.max(1) as f64);
    let spot_shadow_ratio = if spot_unshadowed_mean > 1e-6 {
        spot_shadow_mean / spot_unshadowed_mean
    } else {
        1.0
    };

    assert!(
        amber_rgb[0] > amber_rgb[2] * 1.35 && amber_luma > dark_luma + 0.06,
        "warm amber point zone must be amber-dominant and lit: rgb={amber_rgb:?} luma={amber_luma:.4} dark={dark_luma:.4}"
    );
    assert!(
        cyan_rgb[2] > cyan_rgb[0] * 1.45 && cyan_luma > dark_luma + 0.06,
        "cool cyan spot cone zone must be cyan-dominant and lit: rgb={cyan_rgb:?} luma={cyan_luma:.4} dark={dark_luma:.4}"
    );
    assert!(
        ltc_max > 0.50 && ltc_rgb[0] > ltc_rgb[1] * 1.20 && ltc_rgb[2] > ltc_rgb[1] * 1.15,
        "center glossy floor must show magenta-white LTC rectangular specular highlight: rgb={ltc_rgb:?} max_luma={ltc_max:.4}"
    );
    assert!(
        spot_shadowed_pixels >= 120 && spot_shadow_ratio < 0.75,
        "spotlight must cast a visible local shadow behind right pedestal: pixels={spot_shadowed_pixels} ratio={spot_shadow_ratio:.3} sh={spot_shadow_mean:.3} un={spot_unshadowed_mean:.3}"
    );

    let metrics = json!({
        "cluster_light_cull_dispatches": cull_pass.dispatches,
        "sun_shadow_csm4_draws": csm_pass.draws,
        "local_shadow_atlas_draws": local_atlas_pass.draws,
        "local_shadow_atlas_resolution": renderer.local_shadow_atlas_resolution().unwrap_or(0),
        "scene_light_count": lights.len(),
        "active_tonemap": trace.active_tonemap,
        "hdr_active": trace.hdr_active,
        "strict_no_fallback": trace.strict_no_fallback,
        "amber_point_zone": { "mean_rgb": amber_rgb, "mean_luma": amber_luma, "max_luma": amber_max },
        "cyan_spot_zone": { "mean_rgb": cyan_rgb, "mean_luma": cyan_luma, "max_luma": cyan_max },
        "ltc_area_rect_reflection_zone": { "mean_rgb": ltc_rgb, "mean_luma": ltc_luma, "max_luma": ltc_max },
        "local_spot_shadow_cast": {
            "shadowed_pixels": spot_shadowed_pixels,
            "shadowed_mean_luma": spot_shadow_mean,
            "unshadowed_ref_mean_luma": spot_unshadowed_mean,
            "shadow_to_lit_ratio": spot_shadow_ratio,
        },
        "unlit_corner_luma": dark_luma,
        "meets_sota_clustered_multi_light_gate": true,
        "meets_sota_local_shadow_atlas_gate": spot_shadowed_pixels >= 120 && spot_shadow_ratio < 0.75,
        "status": "pass_wp_sota_07",
    });
    (metrics, trace)
}
