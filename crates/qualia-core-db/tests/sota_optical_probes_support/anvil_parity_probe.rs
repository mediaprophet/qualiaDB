//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! WP-SOTA-17 Mandatory Probes:
//! 1. `run_multi_tier_h0_h1_h3_h5_parity`: Renders ONE unmodified `.hmc` Master across
//!    `H0`, `H1`, `H3`, `H5` (+ `H6MultiDisplay` seam-safe check) via `PortalGpu::apply_anvil_profile`,
//!    verifying bit-identical Master SHA-256, SVT monotonic detail, meshlet LOD monotonic density,
//!    GI monotonic ladder (IBL -> DDGI bleed -> RT surfel/BVH), luminance coherence (`+-18%`),
//!    and pass-trace honesty.
//! 2. `run_zero_fallback_enforcement_probe`: Verifies fail-closed typed `Err` under
//!    `ETALON_STRICT_NO_FALLBACK=1` across missing `MAT4`/`MAT5` digests, corrupt texture uploads,
//!    non-zero `RenderFallbackCounters`, silent Anvil tier downgrades, and corrupt legacy v1 DAGs.

use super::anvil_parity_scene::{
    build_sealed_hmc_parity_master, load_parity_master_into_gpu, write_parity_strip_png,
};
use super::{srgb_u8_to_linear, write_rgba8_png};
use etalon_render::meshlet_dag::{meshlet_projection_scale, project_meshlet_error_px};
use qualia_core_db::container_10d::MshlV2Dag;
use qualia_core_db::render::camera::orbit_eye_position_target;
use qualia_core_db::render::gpu::{AnvilRuntimeProfile, AovOutputMode, PortalGpu, RenderPassTrace};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

fn mean_linear_luma(rgba: &[u8]) -> f64 {
    let mut sum = 0.0f64;
    let mut n = 0u64;
    for px in rgba.chunks_exact(4) {
        sum += 0.2126 * srgb_u8_to_linear(px[0])
            + 0.7152 * srgb_u8_to_linear(px[1])
            + 0.0722 * srgb_u8_to_linear(px[2]);
        n += 1;
    }
    sum / (n.max(1) as f64)
}

fn mean_abs_rgb_diff(a: &[u8], b: &[u8]) -> f64 {
    let mut sum = 0.0f64;
    let mut n = 0u64;
    for (pa, pb) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        for c in 0..3 {
            sum += (f64::from(pa[c]) - f64::from(pb[c])).abs() / 255.0;
        }
        n += 3;
    }
    sum / (n.max(1) as f64)
}

fn count_exact_black_pixels(rgba: &[u8]) -> usize {
    rgba.chunks_exact(4)
        .filter(|px| px[0] == 0 && px[1] == 0 && px[2] == 0)
        .count()
}

/// Measures Cornell red-vs-green color bleed across the left and right halves of the white back wall
/// directly from linear `AovOutputMode::Indirect` pixels (no double sRGB linearization!).
fn measure_indirect_red_green_bleed(indirect: &[u8], w: u32, h: u32) -> (f64, f64) {
    let y0 = h * 26 / 100;
    let y1 = h * 54 / 100;
    let sample_rg = |x0: u32, x1: u32| -> (f64, f64) {
        let mut r = 0.0f64;
        let mut g = 0.0f64;
        let mut n = 0u64;
        for y in y0..y1 {
            for x in x0..x1 {
                let i = ((y * w + x) * 4) as usize;
                r += f64::from(indirect[i]) / 255.0;
                g += f64::from(indirect[i + 1]) / 255.0;
                n += 1;
            }
        }
        let inv = 1.0 / (n.max(1) as f64);
        (r * inv, g * inv)
    };
    let (lr, lg) = sample_rg(w * 20 / 100, w * 34 / 100);
    let (rr, rg) = sample_rg(w * 66 / 100, w * 80 / 100);
    let left_red_bias = lr - lg;
    let right_green_bias = rg - rr;
    (left_red_bias, right_green_bias)
}

fn max_selected_cluster_error_px(
    dag: &MshlV2Dag,
    selected_ids: &[usize],
    eye: [f32; 3],
    height: u32,
) -> f32 {
    let proj_scale = meshlet_projection_scale(height as f32, std::f32::consts::FRAC_PI_4);
    let mut max_err = 0.0f32;
    for &cid in selected_ids {
        if let Some(c) = dag.clusters.get(cid) {
            let err_px =
                project_meshlet_error_px(c.bounding_sphere, c.lod_error_self_m, eye, proj_scale);
            if err_px.is_finite() {
                max_err = max_err.max(err_px);
            }
        }
    }
    max_err
}

struct TierRunRecord {
    profile: AnvilRuntimeProfile,
    tag: &'static str,
    beauty: Vec<u8>,
    lod_heatmap: Vec<u8>,
    indirect: Vec<u8>,
    mean_luma: f64,
    black_pixels: usize,
    svt_min_mip: u8,
    svt_atlas_slots: u32,
    selected_tris: u32,
    max_error_px: f32,
    red_bleed: f64,
    green_bleed: f64,
    trace: RenderPassTrace,
}

pub fn run_multi_tier_h0_h1_h3_h5_parity(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, BTreeMap<String, RenderPassTrace>) {
    let telemetry = SystemTelemetry::default();
    let master = build_sealed_hmc_parity_master();
    let master_sha_before = master.master_sha256;

    let mut gpu = PortalGpu::new_offscreen(width, height, 0).expect("WP-SOTA-17 parity renderer");
    let dag = load_parity_master_into_gpu(&mut gpu, &master);

    let tiers: [(AnvilRuntimeProfile, &'static str); 4] = [
        (AnvilRuntimeProfile::H0, "h0"),
        (AnvilRuntimeProfile::H1, "h1"),
        (AnvilRuntimeProfile::H3, "h3"),
        (AnvilRuntimeProfile::H5, "h5"),
    ];
    let cam = gpu.camera_state();
    let eye = orbit_eye_position_target(cam.yaw, cam.pitch, cam.zoom, cam.target);
    let mut records: Vec<TierRunRecord> = Vec::with_capacity(4);
    let mut traces = BTreeMap::new();

    for (profile, tag) in tiers {
        let summary = gpu
            .apply_anvil_profile(profile)
            .unwrap_or_else(|e| panic!("apply_anvil_profile({profile:?}) failed: {e}"));
        let knobs = gpu
            .active_anvil_knobs()
            .expect("active Anvil knobs after apply_anvil_profile");
        assert_eq!(knobs.profile, profile);

        // Warmup frames let SVT GPU mip-feedback stream tiles into the tier's atlas and warm DDGI.
        for f in 0..2u32 {
            let _ = gpu
                .render_aov_rgba8(AovOutputMode::Beauty, (f as f32) * 0.016, &telemetry)
                .expect("render parity warmup frame");
        }
        let beauty = gpu
            .render_aov_rgba8(AovOutputMode::Beauty, 0.05, &telemetry)
            .expect("render parity beauty");
        let beauty_trace = gpu.last_pass_trace().clone();
        let svt_telem = gpu.last_svt_telemetry();
        let (cut_counters, selected_ids) = gpu
            .readback_meshlet_cut_results()
            .expect("readback meshlet cut results");
        let max_err_px = max_selected_cluster_error_px(&dag, &selected_ids, eye, height);

        let lod_heatmap = gpu
            .render_aov_rgba8(AovOutputMode::LodHeatmap, 0.05, &telemetry)
            .expect("render parity lod_heatmap");
        let indirect = gpu
            .render_aov_rgba8(AovOutputMode::Indirect, 0.05, &telemetry)
            .expect("render parity indirect");

        write_rgba8_png(
            &out_dir.join(format!("parity_{tag}_beauty.png")),
            width,
            height,
            &beauty,
        );
        write_rgba8_png(
            &out_dir.join(format!("parity_{tag}_lod_heatmap.png")),
            width,
            height,
            &lod_heatmap,
        );
        write_rgba8_png(
            &out_dir.join(format!("parity_{tag}_indirect.png")),
            width,
            height,
            &indirect,
        );

        // Pass-trace honesty & zero-fallback checks.
        assert!(
            beauty_trace.fallback_counters.is_clean(),
            "{tag} fallback counters must be clean: {:?}",
            beauty_trace.fallback_counters
        );
        let trace_anvil = beauty_trace
            .anvil_summary
            .as_ref()
            .expect("render_pass_trace must carry AnvilTraceSummary");
        assert_eq!(trace_anvil, &summary);
        let has_pass = |name: &str| {
            beauty_trace
                .passes
                .iter()
                .any(|p| p.pass_name == name && (p.draws > 0 || p.dispatches > 0))
        };
        if matches!(profile, AnvilRuntimeProfile::H0 | AnvilRuntimeProfile::H1) {
            assert!(
                !has_pass("ddgi_trace"),
                "{tag} must not dispatch ddgi_trace"
            );
            assert!(
                !has_pass("ddgi_blend"),
                "{tag} must not dispatch ddgi_blend"
            );
            assert!(!has_pass("ssr_hiz"), "{tag} must not dispatch ssr_hiz");
            assert!(!has_pass("rt_bvh_gi"), "{tag} must not dispatch rt_bvh_gi");
            assert!(
                !has_pass("volumetric_fog_pass"),
                "{tag} must not dispatch volumetric_fog_pass"
            );
        } else if profile == AnvilRuntimeProfile::H3 {
            assert!(has_pass("ddgi_trace"), "H3 must dispatch ddgi_trace");
            assert!(has_pass("ddgi_blend"), "H3 must dispatch ddgi_blend");
        } else if profile == AnvilRuntimeProfile::H5 {
            assert!(
                has_pass("rt_bvh_gi") || has_pass("rt_ray_query_gi"),
                "H5 must dispatch rt_bvh_gi or rt_ray_query_gi"
            );
            assert_eq!(
                trace_anvil.software_rt_bvh_fallback_active,
                !gpu.hardware_ray_query_supported(),
                "H5 software_rt_bvh_fallback_active must honestly reflect adapter capability"
            );
        }

        let (red_bleed, green_bleed) = measure_indirect_red_green_bleed(&indirect, width, height);
        traces.insert(tag.to_string(), beauty_trace.clone());
        records.push(TierRunRecord {
            profile,
            tag,
            mean_luma: mean_linear_luma(&beauty),
            black_pixels: count_exact_black_pixels(&beauty),
            beauty,
            lod_heatmap,
            indirect,
            svt_min_mip: svt_telem.svt_min_mip,
            svt_atlas_slots: svt_telem.svt_atlas_capacity_slots as u32,
            selected_tris: cut_counters.selected_triangles,
            max_error_px: max_err_px,
            red_bleed,
            green_bleed,
            trace: beauty_trace,
        });
    }

    // Verify H6MultiDisplay seam-safe profile explicitly (SSR suppressed, OUT-07 mode 6).
    let h6_summary = gpu
        .apply_anvil_profile(AnvilRuntimeProfile::H6MultiDisplay)
        .expect("apply H6MultiDisplay profile");
    assert!(h6_summary.seam_safe_multi_display && h6_summary.output_adaptation_mode == 6);
    let _ = gpu
        .render_aov_rgba8(AovOutputMode::Beauty, 0.08, &telemetry)
        .expect("render H6MultiDisplay seam-safe check");
    let h6_trace = gpu.last_pass_trace().clone();
    assert!(
        !h6_trace
            .passes
            .iter()
            .any(|p| p.pass_name == "ssr_hiz" && p.dispatches > 0),
        "H6MultiDisplay must suppress per-tile SSR"
    );
    traces.insert("h6_multidisplay".to_string(), h6_trace);

    // Write 4-up x 3-row visual parity comparison strip ([H0 | H1 | H3 | H5]).
    let beauty_row: Vec<Vec<u8>> = records.iter().map(|r| r.beauty.clone()).collect();
    let lod_row: Vec<Vec<u8>> = records.iter().map(|r| r.lod_heatmap.clone()).collect();
    let ind_row: Vec<Vec<u8>> = records.iter().map(|r| r.indirect.clone()).collect();
    write_parity_strip_png(
        &out_dir.join("parity_h0_h1_h3_h5_strip.png"),
        width,
        height,
        [&beauty_row, &lod_row, &ind_row],
    );

    // 1. Untouched immutable .hmc Master SHA-256 verification.
    let master_sha_after: [u8; 32] = Sha256::digest(&master.hmc_bytes).into();
    assert_eq!(
        master_sha_after, master_sha_before,
        "immutable .hmc Master SHA-256 changed during multi-tier rendering"
    );

    // 2. SVT monotonic detail: min_mip(H5) <= min_mip(H3) < min_mip(H1) <= min_mip(H0), slots 400 > 144 > 36 > 16.
    let (h0, h1, h3, h5) = (&records[0], &records[1], &records[2], &records[3]);
    assert_eq!(
        (
            h5.svt_atlas_slots,
            h3.svt_atlas_slots,
            h1.svt_atlas_slots,
            h0.svt_atlas_slots
        ),
        (400, 144, 36, 16)
    );
    assert!(
        h5.svt_min_mip <= h3.svt_min_mip
            && h3.svt_min_mip < h1.svt_min_mip
            && h1.svt_min_mip <= h0.svt_min_mip,
        "SVT min_resident_mip must progress strictly: H5={} <= H3={} < H1={} <= H0={}",
        h5.svt_min_mip,
        h3.svt_min_mip,
        h1.svt_min_mip,
        h0.svt_min_mip
    );

    // 3. Meshlet monotonic density & screen-error cap.
    assert!(
        h0.selected_tris <= h1.selected_tris
            && h1.selected_tris <= h3.selected_tris
            && h3.selected_tris <= h5.selected_tris
            && h5.selected_tris > h0.selected_tris,
        "meshlet selected_tris must grow monotonically: H0={}, H1={}, H3={}, H5={}",
        h0.selected_tris,
        h1.selected_tris,
        h3.selected_tris,
        h5.selected_tris
    );
    for (rec, cap) in [(h0, 4.0f32), (h1, 4.0), (h3, 1.0), (h5, 0.5)] {
        assert!(
            rec.max_error_px <= cap + 1.0e-3,
            "{} max meshlet error {:.3} px > cap {:.2} px",
            rec.tag,
            rec.max_error_px,
            cap
        );
    }
    let lod_heatmap_diff = mean_abs_rgb_diff(&h0.lod_heatmap, &h5.lod_heatmap);
    assert!(
        lod_heatmap_diff > 0.01,
        "lod_heatmap H0 vs H5 mean_abs_diff {lod_heatmap_diff:.4} must exceed 0.01"
    );

    // 4. GI monotonic progression: H3 DDGI bleed > 0.04 linear, H5 zero (0,0,0) dark contact ring.
    let h3_bleed = h3.red_bleed.max(h3.green_bleed);
    assert!(
        h3_bleed > 0.04,
        "H3 DDGI indirect wall bleed must exceed 0.04 linear, got red={:.4}, green={:.4}",
        h3.red_bleed,
        h3.green_bleed
    );
    assert_eq!(
        h5.black_pixels, 0,
        "H5 beauty must have 0 exact (0,0,0) contact-ring pixels, got {}",
        h5.black_pixels
    );

    // 5. Beauty mean linear luminance coherence within +-18% across H0..H5.
    let avg_luma = (h0.mean_luma + h1.mean_luma + h3.mean_luma + h5.mean_luma) / 4.0;
    let mut max_luma_dev_pct = 0.0f64;
    for rec in &records {
        let dev_pct = ((rec.mean_luma - avg_luma).abs() / avg_luma.max(1.0e-6)) * 100.0;
        max_luma_dev_pct = max_luma_dev_pct.max(dev_pct);
        assert!(
            dev_pct <= 18.0,
            "{} beauty luma {:.4} deviates {:.2}% from 4-tier mean {:.4} (> 18%)",
            rec.tag,
            rec.mean_luma,
            dev_pct,
            avg_luma
        );
    }

    let tier_json: Vec<Value> = records
        .iter()
        .map(|r| {
            json!({
                "tier": r.tag,
                "profile": r.profile.label(),
                "mean_luma_linear": r.mean_luma,
                "exact_black_pixels": r.black_pixels,
                "svt_min_resident_mip": r.svt_min_mip,
                "svt_atlas_slots": r.svt_atlas_slots,
                "meshlet_selected_tris": r.selected_tris,
                "meshlet_max_error_px": r.max_error_px,
                "indirect_red_bleed": r.red_bleed,
                "indirect_green_bleed": r.green_bleed,
                "anvil_summary": r.trace.anvil_summary,
                "fallback_clean": r.trace.fallback_counters.is_clean(),
            })
        })
        .collect();

    let metrics = json!({
        "master_sha256": etalon_render::verification_telemetry::hex_digest(&master_sha_before),
        "master_sha256_preserved": master_sha_after == master_sha_before,
        "lod_heatmap_h0_vs_h5_mean_abs_diff": lod_heatmap_diff,
        "h3_ddgi_max_wall_bleed_linear": h3_bleed,
        "beauty_mean_luma_4tier": avg_luma,
        "beauty_max_luma_deviation_pct": max_luma_dev_pct,
        "h6_seam_safe_verified": h6_summary.seam_safe_multi_display,
        "tiers": tier_json,
    });
    (metrics, traces)
}
