//! WP-SOTA-12 8-Ball MAT5 Extended Optical BSDF & World-Scale Micro-Detail Look-Dev Probe.
//!
//! Renders a 4x2 studio shader-ball gallery showcasing all MAT5 optical layers side-by-side:
//!   Top row:    Clearcoat Carmine | Subsurface Amber Wax | Velvet Sheen | Thin-Film Iridescent Oxide
//!   Bottom row: Anisotropic Brass | Emerald Volume Glass | Thin-Walled Crystal | POM + Micro-Detail Stone

use super::mat5_probe_scene::{build_mat5_gallery_scene, BALLS, BALL_COUNT, SPHERE_RADIUS};
use super::probes::upload_scene;
use super::{linear_luminance_from_srgb, srgb_u8_to_linear, write_rgba8_png};
use qualia_core_db::container_10d::{
    attach_material_section, read_material_section_into, MaterialRecord, SubmeshRange,
};
use qualia_core_db::render::camera::CameraState;
use qualia_core_db::render::gpu::{AovOutputMode, PortalGpu, RenderPassTrace, SceneLightGpu};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use std::path::Path;

const STUDIO_YAW: f32 = 0.0;
const STUDIO_PITCH: f32 = 0.13;
const STUDIO_ZOOM: f32 = 6.25;
const STUDIO_TARGET: [f32; 3] = [0.0, 1.20, 0.02];

fn project_world_to_pixel(point: [f32; 3], width: u32, height: u32) -> (f32, f32) {
    let cam = CameraState {
        yaw: STUDIO_YAW,
        pitch: STUDIO_PITCH,
        zoom: STUDIO_ZOOM,
        target: STUDIO_TARGET,
        ..CameraState::default()
    }
    .clamped();
    let vp = cam.view_projection(width as f32 / height as f32);
    let p = [point[0], point[1], point[2], 1.0];
    let mut clip = [0.0f32; 4];
    for row in 0..4 {
        clip[row] = vp[0][row] * p[0] + vp[1][row] * p[1] + vp[2][row] * p[2] + vp[3][row] * p[3];
    }
    let ndc_x = clip[0] / clip[3];
    let ndc_y = clip[1] / clip[3];
    (
        (ndc_x * 0.5 + 0.5) * width as f32,
        (0.5 - ndc_y * 0.5) * height as f32,
    )
}

struct DiscStats {
    mean_luma: f64,
    peak_luma: f64,
    mean_rgb: [f64; 3],
    core_luma: f64,
    core_rgb: [f64; 3],
    rim_luma: f64,
    rim_rgb: [f64; 3],
    shadow_half_rgb: [f64; 3],
    spec_aspect_ratio: f64,
    pixel_count: usize,
}

fn rgb_chromaticity_l1_shift(a: [f64; 3], b: [f64; 3]) -> f64 {
    let sa = (a[0] + a[1] + a[2]).max(1e-6);
    let sb = (b[0] + b[1] + b[2]).max(1e-6);
    (0..3).map(|c| (a[c] / sa - b[c] / sb).abs()).sum()
}

fn measure_ball_disc(
    rgba: &[u8],
    width: u32,
    height: u32,
    cx: f32,
    cy: f32,
    radius_px: f32,
) -> DiscStats {
    let x0 = ((cx - radius_px).floor().max(0.0)) as u32;
    let x1 = ((cx + radius_px).ceil().min((width - 1) as f32)) as u32;
    let y0 = ((cy - radius_px).floor().max(0.0)) as u32;
    let y1 = ((cy + radius_px).ceil().min((height - 1) as f32)) as u32;

    let (mut luma_sum, mut peak_luma, mut rgb_sum, mut count) = (0.0, 0.0f64, [0.0f64; 3], 0usize);
    let (mut core_sum, mut core_rgb, mut core_n) = (0.0, [0.0f64; 3], 0usize);
    let (mut rim_sum, mut rim_rgb, mut rim_n) = (0.0, [0.0f64; 3], 0usize);
    let (mut shadow_rgb, mut shadow_n) = ([0.0f64; 3], 0usize);
    let mut bright_pts: Vec<(f64, f64, f64)> = Vec::new();
    let r_lim = radius_px * 0.93;

    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > r_lim {
                continue;
            }
            let norm_r = dist / radius_px;
            let p = &rgba[((y * width + x) * 4) as usize..][..4];
            let luma = linear_luminance_from_srgb(p);
            let r = srgb_u8_to_linear(p[0]);
            let g = srgb_u8_to_linear(p[1]);
            let b = srgb_u8_to_linear(p[2]);
            luma_sum += luma;
            peak_luma = peak_luma.max(luma);
            rgb_sum[0] += r;
            rgb_sum[1] += g;
            rgb_sum[2] += b;
            count += 1;

            if norm_r <= 0.35 {
                core_sum += luma;
                core_rgb[0] += r;
                core_rgb[1] += g;
                core_rgb[2] += b;
                core_n += 1;
            } else if (0.72..=0.91).contains(&norm_r) {
                rim_sum += luma;
                rim_rgb[0] += r;
                rim_rgb[1] += g;
                rim_rgb[2] += b;
                rim_n += 1;
            }
            if dx > radius_px * 0.10 && dy > radius_px * 0.05 && norm_r <= 0.80 {
                shadow_rgb[0] += r;
                shadow_rgb[1] += g;
                shadow_rgb[2] += b;
                shadow_n += 1;
            }
            bright_pts.push((dx as f64, dy as f64, luma));
        }
    }

    let threshold = peak_luma * 0.62;
    let (mut w_sum, mut mx, mut my) = (0.0, 0.0, 0.0);
    for &(dx, dy, l) in &bright_pts {
        if l >= threshold {
            let w = (l - threshold + 1e-4).powi(2);
            w_sum += w;
            mx += dx * w;
            my += dy * w;
        }
    }
    let spec_aspect_ratio = if w_sum > 1e-9 {
        mx /= w_sum;
        my /= w_sum;
        let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
        for &(dx, dy, l) in &bright_pts {
            if l >= threshold {
                let w = (l - threshold + 1e-4).powi(2);
                let (ex, ey) = (dx - mx, dy - my);
                sxx += ex * ex * w;
                syy += ey * ey * w;
                sxy += ex * ey * w;
            }
        }
        sxx /= w_sum;
        syy /= w_sum;
        sxy /= w_sum;
        let tr = sxx + syy;
        let disc = ((sxx - syy).powi(2) + 4.0 * sxy * sxy).sqrt();
        ((0.5 * (tr + disc)).max(1e-6) / (0.5 * (tr - disc)).max(1e-6)).sqrt()
    } else {
        1.0
    };

    let inv_c = 1.0 / count.max(1) as f64;
    let inv_k = 1.0 / core_n.max(1) as f64;
    let inv_r = 1.0 / rim_n.max(1) as f64;
    let inv_s = 1.0 / shadow_n.max(1) as f64;
    DiscStats {
        mean_luma: luma_sum * inv_c,
        peak_luma,
        mean_rgb: [rgb_sum[0] * inv_c, rgb_sum[1] * inv_c, rgb_sum[2] * inv_c],
        core_luma: core_sum * inv_k,
        core_rgb: [
            core_rgb[0] * inv_k,
            core_rgb[1] * inv_k,
            core_rgb[2] * inv_k,
        ],
        rim_luma: rim_sum * inv_r,
        rim_rgb: [rim_rgb[0] * inv_r, rim_rgb[1] * inv_r, rim_rgb[2] * inv_r],
        shadow_half_rgb: [
            shadow_rgb[0] * inv_s,
            shadow_rgb[1] * inv_s,
            shadow_rgb[2] * inv_s,
        ],
        spec_aspect_ratio,
        pixel_count: count,
    }
}

fn measure_disc_rgba_delta(
    a: &[u8],
    b: &[u8],
    width: u32,
    height: u32,
    cx: f32,
    cy: f32,
    radius_px: f32,
) -> f64 {
    let x0 = ((cx - radius_px).floor().max(0.0)) as u32;
    let x1 = ((cx + radius_px).ceil().min((width - 1) as f32)) as u32;
    let y0 = ((cy - radius_px).floor().max(0.0)) as u32;
    let y1 = ((cy + radius_px).ceil().min((height - 1) as f32)) as u32;
    let (mut sum, mut n, r_lim) = (0.0f64, 0usize, radius_px * 0.88);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            if (dx * dx + dy * dy).sqrt() > r_lim {
                continue;
            }
            let idx = ((y * width + x) * 4) as usize;
            for c in 0..3 {
                sum += (a[idx + c].abs_diff(b[idx + c]) as f64) / 255.0;
            }
            n += 3;
        }
    }
    if n > 0 {
        sum / n as f64
    } else {
        0.0
    }
}

fn configure_studio_renderer(renderer: &mut PortalGpu) {
    renderer.set_sky_preset(0);
    renderer.set_lighting(-0.52, 0.72, 0.56, 2.35, 0.36);
    renderer.set_shadows_enabled(true);
    renderer.set_screen_space_ao_enabled(true);
    renderer.set_screen_space_ao(0.75, 0.85, 0.02);
    renderer.set_camera_target(
        STUDIO_YAW,
        STUDIO_PITCH,
        STUDIO_ZOOM,
        STUDIO_TARGET[0],
        STUDIO_TARGET[1],
        STUDIO_TARGET[2],
    );
    let rim_light = SceneLightGpu::point([0.15, 2.35, -2.20], 13.0, [1.0, 0.88, 0.72], 24.0);
    let fill_light = SceneLightGpu::point([3.8, 2.1, 2.8], 15.0, [0.85, 0.92, 1.0], 8.5);
    renderer.set_scene_lights(&[rim_light, fill_light]);
}

/// Runs the WP-SOTA-12 8-Ball MAT5 Optical BSDF & Micro-Detail look-dev gallery probe.
pub fn run_mat5_optical_layers_probe(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, RenderPassTrace) {
    let mut renderer = PortalGpu::new_offscreen(width, height, 0).expect("MAT5 gallery renderer");
    configure_studio_renderer(&mut renderer);
    let (scene, mats) = build_mat5_gallery_scene(&mut renderer, true);

    // Round-trip all 8 MAT5 materials through a real .10d MAT5 container before rendering.
    let probe_mesh = qualia_core_db::render::assets::Mesh {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        triangles: vec![[0, 1, 2]],
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 0.0],
    };
    let container = qualia_core_db::render::compile_10d::compile_mesh_to_10d(&probe_mesh)
        .expect("compile probe base .10d");
    let test_ranges = [SubmeshRange {
        first_index: 0,
        index_count: 3,
        material_id: mats[0].id,
        semantic_id: 1,
    }];
    let mut sorted_mats = mats.to_vec();
    sorted_mats.sort_by_key(|m| m.id);
    let sealed_mat5 = attach_material_section(&container, &sorted_mats, &test_ranges, 3)
        .expect("attach MAT5 section");
    let mut decoded_mats = vec![MaterialRecord::legacy_default(); BALL_COUNT];
    let mut decoded_ranges = test_ranges;
    read_material_section_into(&sealed_mat5, 3, &mut decoded_mats, &mut decoded_ranges)
        .expect("decode MAT5 section");
    assert_eq!(
        decoded_mats, sorted_mats,
        "MAT5 container round-trip mismatch"
    );

    upload_scene(&mut renderer, &scene).expect("upload MAT5 gallery scene");

    let beauty = renderer
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &SystemTelemetry::default())
        .expect("render MAT5 beauty");
    let trace = renderer.last_pass_trace().clone();
    let albedo = renderer
        .render_aov_rgba8(AovOutputMode::Albedo, 0.0, &SystemTelemetry::default())
        .expect("render MAT5 albedo");
    let normal = renderer
        .render_aov_rgba8(AovOutputMode::Normal, 0.0, &SystemTelemetry::default())
        .expect("render MAT5 normal");
    let orm = renderer
        .render_aov_rgba8(AovOutputMode::Orm, 0.0, &SystemTelemetry::default())
        .expect("render MAT5 orm");

    write_rgba8_png(
        &out_dir.join("mat5_optical_gallery.png"),
        width,
        height,
        &beauty,
    );
    write_rgba8_png(
        &out_dir.join("mat5_optical_albedo.png"),
        width,
        height,
        &albedo,
    );
    write_rgba8_png(
        &out_dir.join("mat5_optical_normal.png"),
        width,
        height,
        &normal,
    );
    write_rgba8_png(&out_dir.join("mat5_optical_orm.png"), width, height, &orm);

    let mut centres = [(0.0f32, 0.0f32, 0.0f32); BALL_COUNT];
    for (i, ball) in BALLS.iter().enumerate() {
        let (cx, cy) = project_world_to_pixel(ball.center, width, height);
        let (ex, _) = project_world_to_pixel(
            [
                ball.center[0] + SPHERE_RADIUS,
                ball.center[1],
                ball.center[2],
            ],
            width,
            height,
        );
        centres[i] = (cx, cy, (ex - cx).abs().max(16.0));
    }
    let stats: Vec<DiscStats> = centres
        .iter()
        .map(|&(cx, cy, r)| measure_ball_disc(&beauty, width, height, cx, cy, r))
        .collect();

    // True A/B POM + micro-detail comparison (normal_alpha_height = false, height_scale = 0 baseline)
    let mut base_renderer =
        PortalGpu::new_offscreen(width, height, 0).expect("POM baseline renderer");
    configure_studio_renderer(&mut base_renderer);
    let (base_scene, _) = build_mat5_gallery_scene(&mut base_renderer, false);
    upload_scene(&mut base_renderer, &base_scene).expect("upload POM baseline scene");
    let base_beauty = base_renderer
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &SystemTelemetry::default())
        .expect("render POM baseline beauty");
    let base_normal = base_renderer
        .render_aov_rgba8(AovOutputMode::Normal, 0.0, &SystemTelemetry::default())
        .expect("render POM baseline normal");

    let (pom_cx, pom_cy, pom_r) = centres[7];
    let pom_beauty_delta =
        measure_disc_rgba_delta(&beauty, &base_beauty, width, height, pom_cx, pom_cy, pom_r);
    let pom_normal_delta =
        measure_disc_rgba_delta(&normal, &base_normal, width, height, pom_cx, pom_cy, pom_r);

    let (coat, sss, sheen, film) = (&stats[0], &stats[1], &stats[2], &stats[3]);
    let (aniso, trans, thin, pom) = (&stats[4], &stats[5], &stats[6], &stats[7]);

    let coat_peak_ratio = coat.peak_luma / coat.mean_luma.max(1e-4);
    let sss_shadow_warmth = sss.shadow_half_rgb[0] / sss.shadow_half_rgb[2].max(1e-4);
    let sheen_rim_lift = sheen.rim_luma / sheen.core_luma.max(1e-4);
    let film_chroma_shift = rgb_chromaticity_l1_shift(film.core_rgb, film.rim_rgb);
    let aniso_aspect = aniso.spec_aspect_ratio;
    let trans_green_ratio = trans.mean_rgb[1] / trans.mean_rgb[0].max(1e-4);
    let thin_green_ratio = thin.mean_rgb[1] / thin.mean_rgb[0].max(1e-4);

    assert!(trace.strict_no_fallback && trace.fallback_counters.is_clean());
    assert!(trace.ibl_cubemap_bound);
    assert!(trace.find_pass("mesh_opaque").is_some_and(|p| p.draws > 0));
    assert!(
        coat.peak_luma > 0.45 && coat_peak_ratio > 2.0 && coat.mean_rgb[0] > coat.mean_rgb[1] * 2.0,
        "Clearcoat ball failed: peak={} ratio={}",
        coat.peak_luma,
        coat_peak_ratio
    );
    assert!(
        sss_shadow_warmth > 1.75 && sss.shadow_half_rgb[0] > 0.025 && sss.mean_luma < 0.45,
        "Subsurface wax failed energy-conserving warmth check: warmth={} shadow_r={} mean_luma={}",
        sss_shadow_warmth,
        sss.shadow_half_rgb[0],
        sss.mean_luma
    );
    assert!(
        sheen_rim_lift > 1.25 && sheen.rim_rgb[2] > sheen.rim_rgb[0],
        "Velvet sheen ball failed grazing rim lift: lift={} rim_rgb={:?}",
        sheen_rim_lift,
        sheen.rim_rgb
    );
    assert!(
        film_chroma_shift > 0.05 && film.peak_luma > 0.30,
        "Thin-film iridescence ball failed angular chromatic shift: shift={} core={:?} rim={:?}",
        film_chroma_shift,
        film.core_rgb,
        film.rim_rgb
    );
    assert!(
        aniso_aspect > 1.30 && aniso.peak_luma > 0.45,
        "Anisotropic brass ball failed stretched ribbon check: aspect={} peak={}",
        aniso_aspect,
        aniso.peak_luma
    );
    assert!(
        trans.mean_luma > 0.08 && trans_green_ratio > 1.30 && trans.peak_luma > 0.40,
        "Emerald glass failed Beer-Lambert absorption: luma={} green_ratio={} peak={}",
        trans.mean_luma,
        trans_green_ratio,
        trans.peak_luma
    );
    assert!(
        thin.mean_luma > 0.12 && trans_green_ratio > thin_green_ratio * 1.25,
        "Thin-walled crystal failed zero-absorption check vs emerald: thin_g={} emerald_g={}",
        thin_green_ratio,
        trans_green_ratio
    );
    assert!(
        pom_beauty_delta > 0.015 && pom_normal_delta > 0.02 && pom.pixel_count > 100,
        "POM + micro-detail failed A/B relief shift: beauty_delta={} normal_delta={}",
        pom_beauty_delta,
        pom_normal_delta
    );

    let metrics = json!({
        "status": "pass_wp_sota_12",
        "gallery_dimensions": [width, height],
        "gallery_ball_count": BALL_COUNT,
        "mat5_container_roundtrip_verified": true,
        "clearcoat_lacquer": {
            "mean_luma": coat.mean_luma,
            "peak_luma": coat.peak_luma,
            "peak_to_mean_ratio": coat_peak_ratio,
        },
        "subsurface_wax": {
            "mean_luma": sss.mean_luma,
            "shadow_half_rgb": sss.shadow_half_rgb,
            "shadow_red_to_blue_warmth": sss_shadow_warmth,
        },
        "sheen_velvet": {
            "core_luma": sheen.core_luma,
            "rim_luma": sheen.rim_luma,
            "rim_to_core_lift": sheen_rim_lift,
            "rim_rgb": sheen.rim_rgb,
        },
        "thin_film_iridescence": {
            "core_rgb": film.core_rgb,
            "rim_rgb": film.rim_rgb,
            "core_to_rim_chromaticity_l1_shift": film_chroma_shift,
            "peak_luma": film.peak_luma,
        },
        "anisotropy_brass": {
            "mean_luma": aniso.mean_luma,
            "peak_luma": aniso.peak_luma,
            "specular_aspect_ratio": aniso_aspect,
        },
        "transmission_emerald": {
            "mean_luma": trans.mean_luma,
            "peak_luma": trans.peak_luma,
            "green_to_red_beer_lambert_ratio": trans_green_ratio,
        },
        "thin_walled_crystal": {
            "mean_luma": thin.mean_luma,
            "peak_luma": thin.peak_luma,
            "green_to_red_ratio_zero_absorption": thin_green_ratio,
        },
        "pom_microdetail_stone": {
            "mean_luma": pom.mean_luma,
            "ab_beauty_delta_vs_zero_height": pom_beauty_delta,
            "ab_normal_delta_vs_zero_height": pom_normal_delta,
        },
        "strict_no_fallback": trace.strict_no_fallback,
        "fallback_counters_clean": trace.fallback_counters.is_clean(),
    });
    (metrics, trace)
}
