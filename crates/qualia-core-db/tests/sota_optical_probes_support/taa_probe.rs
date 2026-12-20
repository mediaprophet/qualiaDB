//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-16 Probe 1: `taa_subpixel_convergence`.
//! Verifies 16-phase Halton (2, 3) sub-pixel jitter + 5-tap Jimenez Catmull-Rom TAA in linear
//! CIE 1931 XYZ + 3x3 variance clipping + single-pass AMD CAS sharpening + disocclusion rejection
//! against a 4x4 supersampled ground truth reference.

use super::probes::upload_scene;
use super::{srgb_u8_to_linear, write_rgba8_png, ProceduralScene};
use qualia_core_db::container_10d::MaterialRecord;
use qualia_core_db::render::gpu::{PortalGpu, RenderPassTrace};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use std::path::Path;

fn build_hf_checker_scene(include_occluder: bool) -> ProceduralScene {
    let mut scene = ProceduralScene::new();
    let mut white = MaterialRecord::legacy_default();
    white.base_color = [0.88, 0.88, 0.88, 1.0];
    white.roughness = 0.85;
    let m_white = scene.add_material(white);

    let mut dark = MaterialRecord::legacy_default();
    dark.base_color = [0.06, 0.07, 0.09, 1.0];
    dark.roughness = 0.85;
    let m_dark = scene.add_material(dark);

    let mut accent = MaterialRecord::legacy_default();
    accent.base_color = [0.85, 0.25, 0.14, 1.0];
    accent.roughness = 0.55;
    let m_accent = scene.add_material(accent);

    // High-frequency angled diagonal checkerboard strips so sub-pixel edges alias strongly at 1 spp.
    let grid = 22usize;
    let span = 3.2f32;
    let step = span / (grid as f32);
    let half = span * 0.5;
    for r in 0..grid {
        for c in 0..grid {
            let x0 = -half + (c as f32) * step;
            let x1 = x0 + step;
            let y0 = -half + (r as f32) * step;
            let y1 = y0 + step;
            let mat = if (r + c) % 2 == 0 { m_white } else { m_dark };
            // Slight Z slant across X/Y produces non-axis-aligned sub-pixel edges.
            let z = |x: f32, y: f32| -0.6 + 0.18 * x + 0.14 * y;
            scene.add_quad(
                [
                    [x0, y0, z(x0, y0)],
                    [x1, y0, z(x1, y0)],
                    [x1, y1, z(x1, y1)],
                    [x0, y1, z(x0, y1)],
                ],
                [-0.17, -0.13, 0.97],
                1.0,
                mat,
            );
        }
    }

    // Thin slanted diagonal wireframe bars for crisp CAS edge contrast.
    for k in -2..=2 {
        let offset = (k as f32) * 0.42;
        scene.add_quad(
            [
                [-1.3 + offset, -0.95, 0.15],
                [-1.24 + offset, -0.95, 0.15],
                [0.46 + offset, 0.95, 0.15],
                [0.40 + offset, 0.95, 0.15],
            ],
            [0.0, 0.0, 1.0],
            1.0,
            m_accent,
        );
    }

    if include_occluder {
        scene.add_box([0.0, 0.0, 0.95], [0.42, 0.42, 0.08], m_accent);
    }
    scene
}

fn capture_rgba8(gpu: &PortalGpu) -> Vec<u8> {
    let mut buf = vec![0u8; gpu.required_rgba8_bytes()];
    gpu.read_rgba8_into(&mut buf)
        .expect("read offscreen rgba8 for TAA probe");
    buf
}

fn downsample_4x4_linear(hr: &[u8], w: u32, h: u32) -> Vec<[f64; 3]> {
    let hw = w * 4;
    let mut out = vec![[0.0f64; 3]; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f64; 3];
            for sy in 0..4 {
                for sx in 0..4 {
                    let px = x * 4 + sx;
                    let py = y * 4 + sy;
                    let i = ((py * hw + px) * 4) as usize;
                    acc[0] += srgb_u8_to_linear(hr[i]);
                    acc[1] += srgb_u8_to_linear(hr[i + 1]);
                    acc[2] += srgb_u8_to_linear(hr[i + 2]);
                }
            }
            out[(y * w + x) as usize] = [acc[0] / 16.0, acc[1] / 16.0, acc[2] / 16.0];
        }
    }
    out
}

fn rgba8_to_linear_rgb(rgba: &[u8]) -> Vec<[f64; 3]> {
    rgba.chunks_exact(4)
        .map(|c| {
            [
                srgb_u8_to_linear(c[0]),
                srgb_u8_to_linear(c[1]),
                srgb_u8_to_linear(c[2]),
            ]
        })
        .collect()
}

fn interior_rmse(a: &[[f64; 3]], b: &[[f64; 3]], w: u32, h: u32, margin: u32) -> f64 {
    let mut sum_sq = 0.0f64;
    let mut count = 0u64;
    for y in margin..(h - margin) {
        for x in margin..(w - margin) {
            let i = (y * w + x) as usize;
            for c in 0..3 {
                let d = a[i][c] - b[i][c];
                sum_sq += d * d;
            }
            count += 3;
        }
    }
    (sum_sq / (count.max(1) as f64)).sqrt()
}

fn mean_luma(img: &[[f64; 3]], w: u32, h: u32, margin: u32) -> f64 {
    let mut sum = 0.0f64;
    let mut count = 0u64;
    for y in margin..(h - margin) {
        for x in margin..(w - margin) {
            let p = img[(y * w + x) as usize];
            sum += 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
            count += 1;
        }
    }
    sum / (count.max(1) as f64)
}

fn laplacian_sharpness(img: &[[f64; 3]], w: u32, h: u32, margin: u32) -> f64 {
    let lum = |x: u32, y: u32| -> f64 {
        let p = img[(y * w + x) as usize];
        0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
    };
    let mut sum = 0.0f64;
    let mut count = 0u64;
    for y in margin..(h - margin) {
        for x in margin..(w - margin) {
            let lap =
                (4.0 * lum(x, y) - lum(x - 1, y) - lum(x + 1, y) - lum(x, y - 1) - lum(x, y + 1))
                    .abs();
            sum += lap;
            count += 1;
        }
    }
    sum / (count.max(1) as f64)
}

fn cas_overshoot_stats(
    base: &[[f64; 3]],
    sharp: &[[f64; 3]],
    w: u32,
    h: u32,
    margin: u32,
) -> (f64, f64, f64) {
    let mut vals = Vec::new();
    for y in margin..(h - margin) {
        for x in margin..(w - margin) {
            let mut px_over = 0.0f64;
            for c in 0..3 {
                let mut mn = f64::INFINITY;
                let mut mx = f64::NEG_INFINITY;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = (x as i32 + dx) as u32;
                        let ny = (y as i32 + dy) as u32;
                        let v = base[(ny * w + nx) as usize][c];
                        mn = mn.min(v);
                        mx = mx.max(v);
                    }
                }
                let s = sharp[(y * w + x) as usize][c];
                px_over = px_over.max((s - mx).max(mn - s).max(0.0));
            }
            vals.push(px_over);
        }
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let mean = vals.iter().sum::<f64>() / (vals.len().max(1) as f64);
    let p99 = vals[(vals.len().saturating_sub(1) * 99) / 100];
    let max_v = vals.last().copied().unwrap_or(0.0);
    (p99, mean, max_v)
}

fn configure_taa_camera(gpu: &mut PortalGpu) {
    gpu.set_sky_preset(0);
    gpu.set_shadows_enabled(false);
    gpu.set_screen_space_ao_enabled(false);
    gpu.set_lighting(0.25, 0.45, 0.85, 2.2, 0.55);
    gpu.set_camera_target(0.18, 0.08, 3.05, 0.0, 0.0, 0.0);
}

pub fn run_taa_subpixel_convergence_probe(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, RenderPassTrace) {
    let telemetry = SystemTelemetry::default();
    let static_scene = build_hf_checker_scene(false);

    // 1. 4x4 supersampled linear ground truth reference.
    let mut gt_gpu = PortalGpu::new_offscreen(width * 4, height * 4, 0)
        .expect("4x4 supersampled ground-truth renderer");
    configure_taa_camera(&mut gt_gpu);
    upload_scene(&mut gt_gpu, &static_scene).expect("upload GT scene");
    gt_gpu
        .render_with_auto_temporal(0.0, &telemetry)
        .expect("render 4x4 GT frame");
    let gt_rgba = capture_rgba8(&gt_gpu);
    let gt_lin = downsample_4x4_linear(&gt_rgba, width, height);
    drop(gt_gpu);

    // 2. Native-resolution 1-spp unjittered single-frame baseline ("before").
    let mut gpu = PortalGpu::new_offscreen(width, height, 0).expect("TAA renderer");
    configure_taa_camera(&mut gpu);
    upload_scene(&mut gpu, &static_scene).expect("upload static TAA scene");
    gpu.configure_taa_post(false, 16, 1.35, 0.0, 3);
    let used_t0 = gpu
        .render_with_auto_temporal(0.0, &telemetry)
        .expect("render unjittered frame");
    assert!(
        used_t0,
        "auto temporal resolve must execute on Vulkan adapter"
    );
    let before_rgba = capture_rgba8(&gpu);
    write_rgba8_png(&out_dir.join("taa_before.png"), width, height, &before_rgba);
    let before_lin = rgba8_to_linear_rgb(&before_rgba);

    // 3. 16-phase Halton (2, 3) Catmull-Rom TAA convergence (CAS = 0.0).
    gpu.invalidate_temporal_history();
    gpu.configure_taa_post(true, 16, 1.45, 0.0, 3);
    for frame in 0..16u32 {
        let used = gpu
            .render_with_auto_temporal((frame as f32) * (1.0 / 60.0), &telemetry)
            .expect("render Halton TAA frame");
        assert!(used);
        assert!(gpu.last_encoder_count_per_frame() <= 2);
    }
    let converged_rgba = capture_rgba8(&gpu);
    write_rgba8_png(
        &out_dir.join("taa_converged.png"),
        width,
        height,
        &converged_rgba,
    );
    let converged_lin = rgba8_to_linear_rgb(&converged_rgba);

    // 4. Single-pass AMD CAS sharpening on the exact same 16-phase Halton state (exact A/B).
    gpu.invalidate_temporal_history();
    gpu.configure_taa_post(true, 16, 1.45, 0.0, 3);
    for frame in 0..15u32 {
        let _ = gpu
            .render_with_auto_temporal((frame as f32) * (1.0 / 60.0), &telemetry)
            .expect("render CAS A/B warmup frame");
    }
    gpu.configure_taa_post(true, 16, 1.45, 0.45, 3);
    let _ = gpu
        .render_with_auto_temporal(15.0 / 60.0, &telemetry)
        .expect("render CAS sharpened TAA frame");
    let cas_rgba = capture_rgba8(&gpu);
    write_rgba8_png(
        &out_dir.join("taa_cas_sharpened.png"),
        width,
        height,
        &cas_rgba,
    );
    let cas_lin = rgba8_to_linear_rgb(&cas_rgba);
    let trace = gpu.last_pass_trace().clone();

    let margin = 10u32.min(width / 8).min(height / 8);
    let rmse_before = interior_rmse(&before_lin, &gt_lin, width, height, margin);
    let rmse_taa = interior_rmse(&converged_lin, &gt_lin, width, height, margin);
    let rmse_reduction_pct = ((rmse_before - rmse_taa) / rmse_before.max(1.0e-6)) * 100.0;
    let luma_before = mean_luma(&before_lin, width, height, margin);
    let luma_gt = mean_luma(&gt_lin, width, height, margin);
    let luma_taa = mean_luma(&converged_lin, width, height, margin);
    let luma_drift_pct = ((luma_taa - luma_before).abs() / luma_before.max(1.0e-6)) * 100.0;
    let luma_drift_vs_gt_pct = ((luma_taa - luma_gt).abs() / luma_gt.max(1.0e-6)) * 100.0;

    let lap_conv = laplacian_sharpness(&converged_lin, width, height, margin);
    let lap_cas = laplacian_sharpness(&cas_lin, width, height, margin);
    let cas_sharpness_gain_pct = ((lap_cas - lap_conv) / lap_conv.max(1.0e-6)) * 100.0;
    let (cas_overshoot_p99, cas_overshoot_mean, cas_overshoot_max) =
        cas_overshoot_stats(&converged_lin, &cas_lin, width, height, margin);

    // 5. Disocclusion ghosting check: occlude center, converge, remove occluder, check after 2 frames
    // against a matching 2-frame unoccluded baseline (so 2-spp vs 16-spp bar edge variance is excluded).
    let occ_scene = build_hf_checker_scene(true);
    upload_scene(&mut gpu, &occ_scene).expect("upload occluded scene");
    gpu.invalidate_temporal_history();
    gpu.configure_taa_post(true, 16, 1.25, 0.0, 3);
    for frame in 0..4u32 {
        let _ = gpu
            .render_with_auto_temporal(1.0 + (frame as f32) / 60.0, &telemetry)
            .expect("render occluded warmup frame");
    }
    upload_scene(&mut gpu, &static_scene).expect("remove occluder");
    for frame in 0..2u32 {
        let _ = gpu
            .render_with_auto_temporal(1.1 + (frame as f32) / 60.0, &telemetry)
            .expect("render post-disocclusion frame");
    }
    let disocc_rgba = capture_rgba8(&gpu);
    write_rgba8_png(
        &out_dir.join("taa_disocclusion.png"),
        width,
        height,
        &disocc_rgba,
    );
    let disocc_lin = rgba8_to_linear_rgb(&disocc_rgba);

    // Matching 2-frame clean unoccluded reference at the exact same Halton phases (4, 5).
    gpu.invalidate_temporal_history();
    gpu.configure_taa_post(true, 16, 1.25, 0.0, 3);
    for frame in 0..4u32 {
        let _ = gpu
            .render_with_auto_temporal(1.0 + (frame as f32) / 60.0, &telemetry)
            .expect("advance clean ref Halton phases");
    }
    gpu.invalidate_temporal_history();
    for frame in 0..2u32 {
        let _ = gpu
            .render_with_auto_temporal(1.1 + (frame as f32) / 60.0, &telemetry)
            .expect("render clean 2-frame disocclusion reference");
    }
    let clean_2f_rgba = capture_rgba8(&gpu);
    let clean_2f_lin = rgba8_to_linear_rgb(&clean_2f_rgba);

    // Measure ghosting specifically inside the newly revealed center patch.
    let cx0 = width * 3 / 8;
    let cx1 = width * 5 / 8;
    let cy0 = height * 3 / 8;
    let cy1 = height * 5 / 8;
    let mut ghost_sum = 0.0f64;
    let mut ghost_n = 0u64;
    for y in cy0..cy1 {
        for x in cx0..cx1 {
            let i = (y * width + x) as usize;
            let dr =
                (disocc_lin[i][0] - clean_2f_lin[i][0]) - (disocc_lin[i][1] - clean_2f_lin[i][1]);
            ghost_sum += dr.abs();
            ghost_n += 1;
        }
    }
    let disocc_ghosting = ghost_sum / (ghost_n.max(1) as f64);

    assert!(
        trace
            .passes
            .iter()
            .any(|p| p.pass_name == "taa_resolve_pass"
                && p.draws > 0
                && p.bound_resources
                    .iter()
                    .any(|r| r == "history_catmull_rom_sampler")),
        "taa_resolve_pass with Catmull-Rom sampler missing from pass trace"
    );
    assert!(
        rmse_reduction_pct >= 40.0,
        "expected TAA static HF RMSE drop >= 40%, got {rmse_reduction_pct:.2}% (before={rmse_before:.4}, taa={rmse_taa:.4})"
    );
    assert!(
        luma_drift_pct < 1.0,
        "expected linear CIE XYZ luminance drift < 1.0%, got {luma_drift_pct:.3}% (vs_gt={luma_drift_vs_gt_pct:.3}%)"
    );
    assert!(
        cas_sharpness_gain_pct >= 10.0,
        "expected CAS Laplacian sharpness gain >= +10%, got {cas_sharpness_gain_pct:.2}%"
    );
    assert!(
        cas_overshoot_p99 <= 0.02 && cas_overshoot_mean <= 0.005,
        "expected CAS overshoot p99 <= 0.02 and mean <= 0.005, got p99={cas_overshoot_p99:.4}, mean={cas_overshoot_mean:.4}, max={cas_overshoot_max:.4}"
    );
    assert!(
        disocc_ghosting < 0.02,
        "expected disocclusion ghosting < 0.02 linear within 2 frames, got {disocc_ghosting:.4}"
    );
    assert!(gpu.fallback_counters().is_clean());

    let metrics = json!({
        "rmse_before_1spp": rmse_before,
        "rmse_taa_16phase": rmse_taa,
        "rmse_reduction_pct": rmse_reduction_pct,
        "luma_before_linear": luma_before,
        "luma_gt_linear": luma_gt,
        "luma_taa_linear": luma_taa,
        "luma_drift_pct": luma_drift_pct,
        "luma_drift_vs_gt_pct": luma_drift_vs_gt_pct,
        "laplacian_converged": lap_conv,
        "laplacian_cas": lap_cas,
        "cas_sharpness_gain_pct": cas_sharpness_gain_pct,
        "cas_overshoot_p99": cas_overshoot_p99,
        "cas_overshoot_mean": cas_overshoot_mean,
        "cas_overshoot_max": cas_overshoot_max,
        "disocclusion_ghosting_linear": disocc_ghosting,
        "encoder_count_per_frame": gpu.last_encoder_count_per_frame(),
    });
    (metrics, trace)
}
