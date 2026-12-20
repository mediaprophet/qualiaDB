//! WP-SOTA-15 Scalable GI & Reflections Ladder Probe (`H2/H3` DDGI + Hi-Z SSR vs `H4/H5`
//! RT Reflections, RT Soft Shadows & RT Surfel GI + `H6` Multi-Display Seam-Safe SSR Suppression).

use super::gi_probe_scene::{build_cornell_box_scene, build_gi_ladder_scene};
use super::probes::upload_scene;
use super::{srgb_u8_to_linear, write_rgba8_png};
use qualia_core_db::render::gpu::{
    AovOutputMode, GiQualityTier, PortalGpu, RenderPassTrace, SceneLightGpu,
};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use std::path::Path;

fn mean_linear_rgb_rect(rgba: &[u8], width: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> [f64; 3] {
    let mut sum = [0.0f64; 3];
    let mut count = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * width + x) * 4) as usize;
            sum[0] += srgb_u8_to_linear(rgba[i]);
            sum[1] += srgb_u8_to_linear(rgba[i + 1]);
            sum[2] += srgb_u8_to_linear(rgba[i + 2]);
            count += 1;
        }
    }
    let inv = 1.0 / (count.max(1) as f64);
    [sum[0] * inv, sum[1] * inv, sum[2] * inv]
}

fn mean_abs_diff_rect(a: &[u8], b: &[u8], width: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> f64 {
    let mut sum = 0.0f64;
    let mut count = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * width + x) * 4) as usize;
            for c in 0..3 {
                sum += (srgb_u8_to_linear(a[i + c]) - srgb_u8_to_linear(b[i + c])).abs();
            }
            count += 3;
        }
    }
    sum / (count.max(1) as f64)
}

pub fn run_gi_reflections_ladder_probe(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, RenderPassTrace, RenderPassTrace) {
    let mut r = PortalGpu::new_offscreen(width, height, 0).expect("gi ladder renderer");
    r.set_clear_color(0.03, 0.04, 0.06, 1.0);
    r.set_sky_preset(0);
    r.set_lighting(0.45, 0.82, 0.52, 2.4, 0.25);
    r.set_shadows_enabled(true);
    r.set_screen_space_ao_enabled(true);
    r.set_scene_lights(&[SceneLightGpu::point(
        [0.0, 2.0, 0.8],
        8.0,
        [1.0, 0.98, 0.95],
        3.5,
    )]);
    r.set_camera_target(0.0, 0.24, 3.85, 0.0, -0.15, -0.2);

    let scene = build_gi_ladder_scene();
    upload_scene(&mut r, &scene).expect("upload gi ladder scene");
    let tel = SystemTelemetry::default();

    // 1. H2/H3 DDGI + Hi-Z SSR ON vs SSR OFF comparison.
    r.set_gi_quality_tier(GiQualityTier::H2H3DdgiSsr);
    r.set_ssr_enabled(false);
    let h3_no_ssr = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &tel)
        .expect("render H3 DDGI without SSR");

    r.set_ssr_enabled(true);
    let h3_ssr = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &tel)
        .expect("render H3 DDGI + Hi-Z SSR");
    let h3_trace = r.last_pass_trace().clone();
    write_rgba8_png(
        &out_dir.join("gi_h3_ddgi_ssr_beauty.png"),
        width,
        height,
        &h3_ssr,
    );

    assert!(
        h3_trace
            .find_pass("ddgi_trace")
            .is_some_and(|p| p.dispatches > 0)
            && h3_trace
                .find_pass("ddgi_blend")
                .is_some_and(|p| p.dispatches > 0),
        "H3 tier must dispatch live ddgi_trace & ddgi_blend: {:?}",
        h3_trace.passes
    );
    assert!(
        h3_trace
            .find_pass("hzb_depth_pyramid")
            .is_some_and(|p| p.dispatches > 0)
            && h3_trace
                .find_pass("ssr_hiz")
                .is_some_and(|p| p.dispatches > 0),
        "H3 tier must dispatch live hzb_depth_pyramid & ssr_hiz: {:?}",
        h3_trace.passes
    );

    // 2. H4/H5 Hardware RAY_QUERY (with deterministic GPU BVH compute fallback on llvmpipe).
    r.set_gi_quality_tier(GiQualityTier::H4H5HardwareRayQuery);
    let h5_rt = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &tel)
        .expect("render H5 RT Reflections/Soft Shadows/Surfel GI");
    let h5_trace = r.last_pass_trace().clone();
    write_rgba8_png(
        &out_dir.join("gi_h5_rt_surfel_beauty.png"),
        width,
        height,
        &h5_rt,
    );

    assert!(
        h5_trace
            .find_pass("ddgi_trace")
            .is_some_and(|p| p.dispatches > 0)
            && h5_trace
                .find_pass("ddgi_blend")
                .is_some_and(|p| p.dispatches > 0),
        "H5 tier must maintain live DDGI volume"
    );
    assert!(
        h5_trace
            .find_pass("rt_ray_query_gi")
            .is_some_and(|p| p.dispatches > 0)
            || h5_trace
                .find_pass("rt_bvh_gi")
                .is_some_and(|p| p.dispatches > 0),
        "H5 tier must dispatch rt_ray_query_gi or rt_bvh_gi: {:?}",
        h5_trace.passes
    );

    let h5_surfel_occupied_buckets = r
        .readback_rt_surfel_occupied_buckets()
        .expect("readback GPU RT surfel buckets");
    assert!(
        h5_surfel_occupied_buckets > 16,
        "H5 RT spatial-hash surfel cache must distribute across > 16 world buckets (got {h5_surfel_occupied_buckets})"
    );

    // 3. H6MultiDisplay seam-safe override MUST automatically disable screen-space SSR.
    r.set_gi_quality_tier(GiQualityTier::H2H3DdgiSsr);
    r.set_ssr_enabled(true);
    r.set_multi_display_seam_safe(true);
    r.render(0.0, &tel).expect("render H6 seam-safe frame");
    let seam_safe_trace = r.last_pass_trace().clone();
    let seam_safe_suppressed_ssr = seam_safe_trace.find_pass("ssr_hiz").is_none();
    assert!(
        seam_safe_suppressed_ssr,
        "H6MultiDisplay seam-safe mode must suppress ssr_hiz pass"
    );

    // Sample glossy floor regions directly beneath left crimson pillar & right emerald pillar.
    let fx_left = (width * 18 / 100, width * 30 / 100);
    let fx_right = (width * 70 / 100, width * 82 / 100);
    let fy_floor = (height * 74 / 100, height * 88 / 100);

    let ssr_floor_delta_left = mean_abs_diff_rect(
        &h3_ssr, &h3_no_ssr, width, fx_left.0, fy_floor.0, fx_left.1, fy_floor.1,
    );
    let ssr_floor_delta_right = mean_abs_diff_rect(
        &h3_ssr, &h3_no_ssr, width, fx_right.0, fy_floor.0, fx_right.1, fy_floor.1,
    );
    let ssr_floor_delta = ssr_floor_delta_left.max(ssr_floor_delta_right);
    let h3_left_rgb =
        mean_linear_rgb_rect(&h3_ssr, width, fx_left.0, fy_floor.0, fx_left.1, fy_floor.1);
    let h3_right_rgb = mean_linear_rgb_rect(
        &h3_ssr, width, fx_right.0, fy_floor.0, fx_right.1, fy_floor.1,
    );
    assert!(
        ssr_floor_delta > 0.01,
        "Hi-Z SSR must visibly reflect on-screen pillars onto glossy floor (delta={ssr_floor_delta:.4})"
    );
    assert!(
        h3_left_rgb[0] > h3_left_rgb[1] && h3_right_rgb[1] > h3_right_rgb[0],
        "Glossy floor SSR must reflect crimson on left ({h3_left_rgb:?}) and emerald on right ({h3_right_rgb:?})"
    );

    // Sample center chrome sphere (faces +Z toward off-screen cyan banner behind the camera).
    let sx0 = width * 44 / 100;
    let sx1 = width * 56 / 100;
    let sy0 = height * 44 / 100;
    let sy1 = height * 58 / 100;
    let h3_sphere_rgb = mean_linear_rgb_rect(&h3_ssr, width, sx0, sy0, sx1, sy1);
    let h5_sphere_rgb = mean_linear_rgb_rect(&h5_rt, width, sx0, sy0, sx1, sy1);
    let h3_cyan_excess = 0.5 * (h3_sphere_rgb[1] + h3_sphere_rgb[2]) - h3_sphere_rgb[0];
    let h5_cyan_excess = 0.5 * (h5_sphere_rgb[1] + h5_sphere_rgb[2]) - h5_sphere_rgb[0];
    let h5_offscreen_cyan_gain = h5_cyan_excess - h3_cyan_excess;
    assert!(
        h5_offscreen_cyan_gain > 0.05,
        "H5 RT reflections must reflect off-screen behind-camera cyan banner missed by SSR (h3={h3_sphere_rgb:?}, h5={h5_sphere_rgb:?}, gain={h5_offscreen_cyan_gain:.4})"
    );

    let h5_dark_ring_pixels = count_exact_black_pixels(&h5_rt);
    let h3_dark_ring_pixels = count_exact_black_pixels(&h3_ssr);
    assert_eq!(
        h5_dark_ring_pixels, 0,
        "gi_h5_rt_surfel_beauty.png must have zero exact (0, 0, 0) dark-ring pixels (got {h5_dark_ring_pixels})"
    );
    assert_eq!(
        h3_dark_ring_pixels, 0,
        "gi_h3_ddgi_ssr_beauty.png must have zero exact (0, 0, 0) dark-ring pixels (got {h3_dark_ring_pixels})"
    );

    let metrics = json!({
        "h3_image": "gi_h3_ddgi_ssr_beauty.png",
        "h5_image": "gi_h5_rt_surfel_beauty.png",
        "bvh_triangles": r.gi_bvh_triangle_count(),
        "hardware_ray_query_supported": r.hardware_ray_query_supported(),
        "h5_surfel_occupied_buckets": h5_surfel_occupied_buckets,
        "h3_dark_ring_pixels": h3_dark_ring_pixels,
        "h5_dark_ring_pixels": h5_dark_ring_pixels,
        "h3_ssr_floor_delta_linear": ssr_floor_delta,
        "h3_floor_left_crimson_rgb": h3_left_rgb,
        "h3_floor_right_emerald_rgb": h3_right_rgb,
        "h3_chrome_sphere_rgb": h3_sphere_rgb,
        "h5_chrome_sphere_rgb": h5_sphere_rgb,
        "h5_offscreen_cyan_reflection_gain": h5_offscreen_cyan_gain,
        "h6_seam_safe_suppressed_ssr": seam_safe_suppressed_ssr,
        "passes_gi_reflections_ladder_gate": ssr_floor_delta > 0.01 && h5_offscreen_cyan_gain > 0.05 && seam_safe_suppressed_ssr && h5_surfel_occupied_buckets > 16 && h5_dark_ring_pixels == 0 && h3_dark_ring_pixels == 0,
        "status": "pass_wp_sota_15"
    });
    (metrics, h3_trace, h5_trace)
}

fn count_exact_black_pixels(rgba: &[u8]) -> usize {
    rgba.chunks_exact(4)
        .filter(|px| px[0] == 0 && px[1] == 0 && px[2] == 0)
        .count()
}

fn count_back_wall_dark_outliers(rgba: &[u8], normal_aov: &[u8], width: u32, height: u32) -> usize {
    let mut dark = 0usize;
    let y0 = height * 25 / 100;
    let y1 = height * 75 / 100;
    let x0 = width * 25 / 100;
    let x1 = width * 75 / 100;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * width + x) * 4) as usize;
            let n = &normal_aov[i..i + 4];
            // Back wall normal is +Z -> encoded ~(128, 128, 255).
            if (105..=150).contains(&n[0]) && (105..=150).contains(&n[1]) && n[2] > 220 {
                if rgba[i] < 10 && rgba[i + 1] < 10 && rgba[i + 2] < 10 {
                    dark += 1;
                }
            }
        }
    }
    dark
}

fn measure_occluded_white_indirect(indirect: &[u8], normal_aov: &[u8]) -> (usize, [f64; 3]) {
    let mut sum = [0.0f64; 3];
    let mut count = 0usize;
    for i in (0..indirect.len()).step_by(4) {
        let n = &normal_aov[i..i + 4];
        if n[0] < 35 && (105..=150).contains(&n[1]) && (105..=150).contains(&n[2]) {
            sum[0] += f64::from(indirect[i]) / 255.0;
            sum[1] += f64::from(indirect[i + 1]) / 255.0;
            sum[2] += f64::from(indirect[i + 2]) / 255.0;
            count += 1;
        }
    }
    let inv = 1.0 / (count.max(1) as f64);
    (count, [sum[0] * inv, sum[1] * inv, sum[2] * inv])
}

pub fn run_cornell_ddgi_probe(out_dir: &Path, width: u32, height: u32) -> Value {
    let mut r = PortalGpu::new_offscreen(width, height, 0).expect("cornell ddgi renderer");
    r.set_clear_color(0.02, 0.02, 0.02, 1.0);
    // Pure neutral white lighting entering through open front + ceiling lamp (zero colored lights).
    r.set_lighting(0.62, 0.28, 0.73, 3.2, 0.08);
    r.set_scene_lights(&[SceneLightGpu::point(
        [0.0, 0.88, 0.05],
        4.5,
        [1.0, 1.0, 1.0],
        4.8,
    )]);
    r.set_shadows_enabled(true);
    r.set_screen_space_ao_enabled(true);
    r.set_gi_quality_tier(GiQualityTier::H2H3DdgiSsr);
    r.set_ssr_enabled(false);
    r.set_camera_target(0.0, 0.0, 3.2, 0.0, 0.0, -0.2);

    let tel = SystemTelemetry::default();

    // 1. Canonical Red Left Wall Cornell Box.
    let red_scene = build_cornell_box_scene([0.92, 0.04, 0.03], false);
    upload_scene(&mut r, &red_scene).expect("upload red cornell scene");
    let beauty = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &tel)
        .expect("render cornell beauty");
    let ddgi_trace = r.last_pass_trace().clone();
    assert!(
        ddgi_trace
            .find_pass("ddgi_trace")
            .is_some_and(|p| p.dispatches > 0)
            && ddgi_trace
                .find_pass("ddgi_blend")
                .is_some_and(|p| p.dispatches > 0),
        "cornell_gi must execute live ddgi_trace & ddgi_blend"
    );
    let indirect = r
        .render_aov_rgba8(AovOutputMode::Indirect, 0.0, &tel)
        .expect("render cornell indirect");
    let normal_aov = r
        .render_aov_rgba8(AovOutputMode::Normal, 0.0, &tel)
        .expect("render cornell normal");
    write_rgba8_png(&out_dir.join("cornell_gi.png"), width, height, &beauty);
    write_rgba8_png(
        &out_dir.join("cornell_gi_indirect.png"),
        width,
        height,
        &indirect,
    );

    let beauty_dark_outliers = count_back_wall_dark_outliers(&beauty, &normal_aov, width, height);
    let indirect_dark_outliers =
        count_back_wall_dark_outliers(&indirect, &normal_aov, width, height);
    assert_eq!(
        beauty_dark_outliers, 0,
        "cornell_gi.png must have zero isolated < 10 back-wall outlier pixels (got {beauty_dark_outliers})"
    );
    assert_eq!(
        indirect_dark_outliers, 0,
        "cornell_gi_indirect.png must have zero isolated < 10 back-wall outlier pixels (got {indirect_dark_outliers})"
    );

    let (sample_count, red_rgb) = measure_occluded_white_indirect(&indirect, &normal_aov);
    let mean_rg_delta = red_rgb[0] - red_rgb[1];
    assert!(
        sample_count > 100,
        "cornell_gi must sample occluded white wall"
    );
    assert!(
        mean_rg_delta > 0.04,
        "DDGI red color bleed on occluded white wall must exceed 0.04 (got {mean_rg_delta:.4}, rgb={red_rgb:?})"
    );

    // 2. A/B Physical Causality Test: swap ONLY left wall to emerald green -> indirect turns green!
    let green_scene = build_cornell_box_scene([0.04, 0.92, 0.05], false);
    upload_scene(&mut r, &green_scene).expect("upload green cornell scene");
    let green_ind = r
        .render_aov_rgba8(AovOutputMode::Indirect, 0.0, &tel)
        .expect("render green cornell indirect");
    let (_, green_rgb) = measure_occluded_white_indirect(&green_ind, &normal_aov);
    let green_minus_red = green_rgb[1] - green_rgb[0];
    assert!(
        green_minus_red > 0.04,
        "A/B green wall swap must flip DDGI indirect bounce to green (got {green_minus_red:.4}, rgb={green_rgb:?})"
    );

    // 3. Zero Wall Light-Leak Test: blazing exterior blue block behind closed right wall must NOT leak in.
    let leak_scene = build_cornell_box_scene([0.92, 0.04, 0.03], true);
    upload_scene(&mut r, &leak_scene).expect("upload leak test cornell scene");
    let leak_ind = r
        .render_aov_rgba8(AovOutputMode::Indirect, 0.0, &tel)
        .expect("render leak test indirect");
    let (_, leak_rgb) = measure_occluded_white_indirect(&leak_ind, &normal_aov);
    let exterior_blue_leak_delta = (leak_rgb[2] - red_rgb[2]).max(0.0);
    assert!(
        exterior_blue_leak_delta < 0.05,
        "Chebyshev DDGI visibility must prevent exterior behind-wall light leak (blue_leak={exterior_blue_leak_delta:.4}, base={red_rgb:?}, with_ext={leak_rgb:?})"
    );

    json!({
        "image": "cornell_gi.png",
        "indirect_image": "cornell_gi_indirect.png",
        "occluded_white_pixels": sample_count,
        "beauty_back_wall_dark_outliers": beauty_dark_outliers,
        "indirect_back_wall_dark_outliers": indirect_dark_outliers,
        "red_wall_indirect_rgb": red_rgb,
        "indirect_red_minus_green_linear_delta": mean_rg_delta,
        "ab_green_wall_indirect_rgb": green_rgb,
        "ab_green_minus_red_linear_delta": green_minus_red,
        "exterior_behind_wall_blue_leak_delta": exterior_blue_leak_delta,
        "sota_target_delta": 0.04,
        "meets_sota_gi_color_bleed_gate": mean_rg_delta > 0.04 && green_minus_red > 0.04 && exterior_blue_leak_delta < 0.05 && beauty_dark_outliers == 0 && indirect_dark_outliers == 0,
        "status": "pass_wp_sota_15"
    })
}
