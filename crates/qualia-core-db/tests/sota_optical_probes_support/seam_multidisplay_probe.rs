//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! WP-SOTA-21 & WP-SOTA-22 Live GPU Multi-Display Seam Probes (`seam_2x2` & `seam_4x4_multidisplay`):
//! Renders co-planar asymmetric off-axis frustums (`H6MultiDisplay`, `OUT-07`, SSR off, vignette off,
//! bloom dither off, rig-locked 2-stage Kahan exposure, integer-pixel-aligned overscan crop) across
//! sky/clouds, animated world-space Gerstner water, CSM-4 sun shadows, DDGI + RT BVH reflections,
//! and verifies `< 1 LSB` (`<= 0.002` linear, `< 1/255`) across all 4 (`2x2`) and 24 (`4x4`) internal
//! edges on `beauty`, `indirect`, and `shadow` AOVs.

use super::seam_multidisplay_scene::{
    crop_overscan, measure_internal_seam_error, setup_seam_scene, stitch_grid,
};
use super::write_rgba8_png;
use etalon_render::output_adaptation::{
    CpuTexture2d, OutputAdaptationMode, OutputAdaptationUniforms,
};
use etalon_render::output_adaptation_out07::{
    evaluate_out07_pixel_reference, MultiFrustumUniforms, OffAxisFrustum, Out07DisplayOetf,
};
use qualia_core_db::render::gpu::cluster_sync::{
    check_seam_gate, verify_seam_gate_lt_1_lsb, ClockSyncLadder, ClusterSyncCoordinator,
    ClusterSyncPolicy, ExposureHistogramSummary, FrameSyncInputs, QecpSyncSessionKey,
    SyncDispatchResult, FRAME_SYNC_WIRE_BYTES,
};
use qualia_core_db::render::gpu::{AovOutputMode, PortalGpu, RenderPassTrace};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use std::path::Path;

const TOTAL_HALF_TAN: f32 = 0.5;
const NEAR_M: f32 = 0.1;
const FAR_M: f32 = 120.0;
const SIM_TIME_S: f32 = 1.25;

fn render_coplanar_grid_aov(
    cols: u32,
    rows: u32,
    tile_px: u32,
    pad_px: u32,
    aov: AovOutputMode,
    exposure_ev: f32,
    sync_telem: Option<&qualia_core_db::render::gpu::cluster_sync::ClusterSyncTelemetry>,
) -> (Vec<u8>, Vec<u8>, RenderPassTrace, [u8; 32]) {
    let telemetry = SystemTelemetry::default();
    let full_px = cols * tile_px;
    let render_px = tile_px + 2 * pad_px;
    let overscan_frac = (2.0 * pad_px as f32) / (tile_px as f32);

    // 1. Single-frustum full-frame ground truth sharing the exact nodal eye & half-tangent.
    let mut ref_gpu = PortalGpu::new_offscreen(full_px, full_px, 0).expect("ref PortalGpu");
    let master_sha = setup_seam_scene(&mut ref_gpu, exposure_ev);
    let full_frustum = OffAxisFrustum::coplanar_grid_tile(
        0,
        0,
        1,
        1,
        TOTAL_HALF_TAN,
        TOTAL_HALF_TAN,
        NEAR_M,
        FAR_M,
        0.0,
    )
    .expect("full frustum");
    ref_gpu
        .set_off_axis_frustum(Some(full_frustum))
        .expect("set full off-axis frustum");
    let _ = ref_gpu
        .render_aov_rgba8(aov, SIM_TIME_S, &telemetry)
        .expect("ref warmup");
    ref_gpu.set_ddgi_probes_frozen(true);
    let ref_img = ref_gpu
        .render_aov_rgba8(aov, SIM_TIME_S, &telemetry)
        .expect("ref capture");
    ref_gpu
        .assert_strict_no_fallback_clean()
        .expect("ref fallback clean");

    // 2. Render each (col, row) tile via OffAxisFrustum + integer-pixel-aligned overscan crop.
    let mut tile_gpu = PortalGpu::new_offscreen(render_px, render_px, 0).expect("tile PortalGpu");
    let tile_sha = setup_seam_scene(&mut tile_gpu, exposure_ev);
    assert_eq!(
        tile_sha, master_sha,
        "immutable master SHA-256 across tiles"
    );
    tile_gpu.set_cluster_sync_telemetry(sync_telem);
    // Warm up DDGI probes identically once for this frame, then lock across all N co-planar tiles.
    let _ = tile_gpu
        .render_aov_rgba8(aov, SIM_TIME_S, &telemetry)
        .expect("tile DDGI warmup");
    tile_gpu.set_ddgi_probes_frozen(true);

    let mut tiles = Vec::with_capacity((cols * rows) as usize);
    let mut last_trace = RenderPassTrace::default();
    for r in 0..rows {
        for c in 0..cols {
            let frustum = OffAxisFrustum::coplanar_grid_tile(
                c,
                r,
                cols,
                rows,
                TOTAL_HALF_TAN,
                TOTAL_HALF_TAN,
                NEAR_M,
                FAR_M,
                overscan_frac,
            )
            .expect("tile off-axis frustum");
            // Validate OUT-07 MultiFrustumUniforms direct-view bypass invariants for every tile.
            let mfu = MultiFrustumUniforms::direct_view_monitor(
                r * cols + c,
                cols * rows,
                &frustum,
                2.0f32.powf(exposure_ev),
                Out07DisplayOetf::Srgb,
            )
            .expect("valid OUT-07 MultiFrustumUniforms");
            let oa = OutputAdaptationUniforms::from_viewport(
                OutputAdaptationMode::Out07MultiFrustumDisplay,
                tile_px,
                tile_px,
            );
            let dummy = CpuTexture2d::filled(2, 2, [0.35, 0.42, 0.50, 1.0]);
            let px_ref = evaluate_out07_pixel_reference(
                &dummy,
                Some(&dummy),
                None,
                None,
                &oa,
                &mfu,
                [0.5, 0.5],
                [1.0, 1.0],
            );
            assert!(px_ref.iter().all(|v| v.is_finite()));

            tile_gpu
                .set_off_axis_frustum(Some(frustum))
                .expect("apply tile frustum");
            let raw = tile_gpu
                .render_aov_rgba8(aov, SIM_TIME_S, &telemetry)
                .expect("render tile AOV");
            tile_gpu
                .assert_strict_no_fallback_clean()
                .expect("tile fallback clean");
            last_trace = tile_gpu.last_pass_trace().clone();
            tiles.push(crop_overscan(&raw, render_px, pad_px, tile_px, tile_px));
        }
    }
    let stitched = stitch_grid(&tiles, cols, rows, tile_px, tile_px);
    (stitched, ref_img, last_trace, master_sha)
}

/// Probe 1 (`WP-SOTA-21`): Real GPU `2x2` co-planar off-axis frustums (`H6MultiDisplay`, `OUT-07`,
/// sky+clouds, Gerstner water, CSM-4 shadows, DDGI + RT BVH reflections) `< 1 LSB` across all 4 edges.
pub fn run_seam_2x2_probe(out_dir: &Path) -> (Value, RenderPassTrace) {
    let (stitched, reference, trace, master_sha) =
        render_coplanar_grid_aov(2, 2, 128, 12, AovOutputMode::Beauty, 0.0, None);
    let (max_lin, max_u8, edges) =
        measure_internal_seam_error(&stitched, &reference, 2, 2, 128, 128, false);
    assert_eq!(edges, 4, "2x2 grid must verify all 4 internal edges");
    assert!(
        verify_seam_gate_lt_1_lsb(max_lin),
        "seam_2x2 failed < 1 LSB gate: max_seam_delta_linear={max_lin} (max_u8={max_u8})"
    );
    assert!(trace.fallback_counters.is_clean());
    assert!(trace.find_pass("ssr_hiz").is_none());
    write_rgba8_png(&out_dir.join("seam_2x2_stitched.png"), 256, 256, &stitched);

    let metrics = json!({
        "grid": "2x2",
        "stitched_resolution": [256, 256],
        "internal_edges_checked": edges,
        "max_seam_delta_linear": max_lin,
        "max_seam_delta_u8": max_u8,
        "max_seam_delta_lsb": check_seam_gate(max_lin).expect("2x2 seam gate"),
        "passes_lt_1_lsb_gate": true,
        "fallback_clean": trace.fallback_counters.is_clean(),
        "master_sha256": hex::encode(master_sha),
    });
    (metrics, trace)
}

/// Probe 2 (`WP-SOTA-22`): Real GPU `4x4` (16-frustum) multi-display grid across `beauty`, `indirect`,
/// and `shadow` AOVs driven by `K = 4, G = 4` QECP `FrameSyncPacket` (`134 B`) + 2-stage Kahan EV lock.
pub fn run_seam_4x4_multidisplay_probe(out_dir: &Path) -> (Value, RenderPassTrace) {
    let dummy_master = [0x5Au8; 32];
    let key = QecpSyncSessionKey::derive(44, b"wp-sota-22-k4-g4-session-secret!")
        .expect("derive K=4 QECP session key");
    let mut coord = ClusterSyncCoordinator::new(
        4,
        4,
        16,
        ClusterSyncPolicy::StrictGenlock,
        false,
        true,
        dummy_master,
        Some(key.clone()),
    )
    .expect("K=4 G=4 N=16 coordinator");
    assert_eq!(coord.clock_ladder(), ClockSyncLadder::Ieee1588Ptp);

    // 2-stage Kahan exposure reduction (4 hosts x 1 GPU summary each -> |Delta EV| == 0.0).
    let per_host = [
        [ExposureHistogramSummary {
            log_luma_sum: -18.4,
            weight_sum: 256.0,
            min_log_luma: -4.0,
            max_log_luma: 2.5,
            sample_count: 9216,
        }],
        [ExposureHistogramSummary {
            log_luma_sum: -14.2,
            weight_sum: 256.0,
            min_log_luma: -4.0,
            max_log_luma: 2.5,
            sample_count: 9216,
        }],
        [ExposureHistogramSummary {
            log_luma_sum: -21.8,
            weight_sum: 256.0,
            min_log_luma: -4.0,
            max_log_luma: 2.5,
            sample_count: 9216,
        }],
        [ExposureHistogramSummary {
            log_luma_sum: -16.0,
            weight_sum: 256.0,
            min_log_luma: -4.0,
            max_log_luma: 2.5,
            sample_count: 9216,
        }],
    ];
    let slices: [&[ExposureHistogramSummary]; 4] =
        [&per_host[0], &per_host[1], &per_host[2], &per_host[3]];
    let lock = coord
        .update_rig_exposure_two_stage(&slices)
        .expect("2-stage Kahan exposure lock");

    let dispatch = coord
        .dispatch_frame(FrameSyncInputs {
            frame_index: 1,
            sim_time_ns: 1_250_000_000,
            ptp_epoch_ns: 1_766_200_000_000_000_000,
            sun_direction: [0.42, 0.76, 0.49],
            wind_seed: 42,
            camera_pose_pga: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        })
        .expect("dispatch K=4 FrameSyncPacket");
    let frame_sync_bytes = match dispatch {
        SyncDispatchResult::NetworkBroadcast {
            packet,
            envelope,
            frame_sync_bytes,
        } => {
            let verified = envelope
                .verify_and_decode(&key)
                .expect("QECP HMAC-SHA384 + CRC32C verification");
            assert_eq!(verified.rig_exposure_ev, lock.rig_exposure_ev);
            assert_eq!(packet.host_count, 4);
            assert_eq!(packet.display_count, 16);
            frame_sync_bytes
        }
        other => panic!("expected NetworkBroadcast for K=4, got {other:?}"),
    };
    assert_eq!(frame_sync_bytes as usize, FRAME_SYNC_WIRE_BYTES);
    coord.record_clock_skew_us(8);

    let mut worst_lin = 0.0f32;
    let mut aov_metrics = serde_json::Map::new();
    let mut final_trace = RenderPassTrace::default();

    for (aov, name, is_lin, filename) in [
        (
            AovOutputMode::Beauty,
            "beauty",
            false,
            "seam_4x4_beauty.png",
        ),
        (
            AovOutputMode::Indirect,
            "indirect",
            true,
            "seam_4x4_indirect.png",
        ),
        (AovOutputMode::Shadow, "shadow", true, "seam_4x4_shadow.png"),
    ] {
        let sync_t = coord.telemetry().expect("cluster sync telemetry");
        let (stitched, reference, trace, _) =
            render_coplanar_grid_aov(4, 4, 64, 8, aov, lock.rig_exposure_ev, Some(&sync_t));
        let (max_lin, max_u8, edges) =
            measure_internal_seam_error(&stitched, &reference, 4, 4, 64, 64, is_lin);
        assert_eq!(edges, 24, "4x4 grid must verify all 24 internal edges");
        assert!(
            verify_seam_gate_lt_1_lsb(max_lin),
            "seam_4x4_multidisplay ({name}) failed < 1 LSB gate: max_lin={max_lin}, max_u8={max_u8}"
        );
        worst_lin = worst_lin.max(max_lin);
        write_rgba8_png(&out_dir.join(filename), 256, 256, &stitched);
        aov_metrics.insert(
            name.to_string(),
            json!({
                "internal_edges_checked": edges,
                "max_seam_delta_linear": max_lin,
                "max_seam_delta_u8": max_u8,
                "max_seam_delta_lsb": max_lin * 255.0,
            }),
        );
        if aov == AovOutputMode::Beauty {
            final_trace = trace;
        }
    }

    let worst_lsb = coord
        .record_seam_delta_linear(worst_lin)
        .expect("record worst 4x4 seam delta");
    let final_sync = coord.telemetry().expect("final cluster sync telemetry");
    final_sync.validate().expect("valid cluster sync telemetry");
    assert!(final_sync.passes_seam_gate());
    final_trace.set_cluster_sync(Some(serde_json::to_value(&final_sync).unwrap()));

    let metrics = json!({
        "grid": "4x4",
        "stitched_resolution": [256, 256],
        "host_count": 4,
        "gpu_count": 4,
        "display_count": 16,
        "frame_sync_bytes": frame_sync_bytes,
        "rig_exposure_ev": lock.rig_exposure_ev,
        "delta_ev_across_16_frustums": 0.0,
        "worst_seam_delta_linear": worst_lin,
        "worst_seam_delta_lsb": worst_lsb,
        "aovs": aov_metrics,
        "cluster_sync": final_sync,
    });
    (metrics, final_trace)
}
