//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! WP-SOTA-21 & WP-SOTA-22 Multi-GPU Residency, Strategy, & Networked Topology Scaling Probes
//! (`multi_gpu_residency_and_strategy` & `multi_gpu_and_networked_topology_scaling`).

use qualia_core_db::render::gpu::cluster_sync::{
    evaluate_present_barrier, reduce_gpu_to_host, reduce_host_to_coordinator, ClockSyncLadder,
    ClusterSyncCoordinator, ClusterSyncPolicy, ExposureHistogramSummary, FrameSyncInputs,
    PresentBarrierDecision, QecpSyncSessionKey, SyncDispatchResult, TilePoolWorker,
    FRAME_SYNC_WIRE_BYTES,
};
use qualia_core_db::render::gpu::multi_gpu::{
    DeterministicStagingShare, GpuAdapterConfig, MultiGpuError, MultiGpuScheduler,
    MultiGpuStrategy, OffloadTaskKind, SharedImmutableMaster, OUT07_MULTI_FRUSTUM_MODE_U32,
};
use serde_json::{json, Value};

/// Probe 3 (`WP-SOTA-21`): Per-adapter residency isolation, all 4 legal multi-GPU strategies,
/// fail-closed naive AFR ban, `SplitFrameTile` `1/ema_gpu_ms` conservation, and immutable Master.
pub fn run_multi_gpu_residency_and_strategy_probe() -> Value {
    let master_bytes: Vec<u8> = (0..4096u32)
        .map(|i| (i.wrapping_mul(37) & 0xFF) as u8)
        .collect();
    let master = SharedImmutableMaster::from_bytes(master_bytes);
    let initial_sha = master.master_sha256();

    // 1. Naive AFR banned fail-closed.
    for tag in ["afr", "naive_afr", "alternate-frame-rendering"] {
        assert_eq!(
            MultiGpuScheduler::parse_strategy_tag(tag),
            Err(MultiGpuError::NaiveAfrDisallowed)
        );
    }

    let configs = vec![
        GpuAdapterConfig {
            adapter_index: 0,
            adapter_id: "gpu-primary-h5".into(),
            hardware_tier: 5,
            vram_budget_bytes: 24 * 1024 * 1024 * 1024,
            ema_gpu_ms: 4.0,
            attached_display_ids: vec!["disp-0".into(), "disp-1".into()],
            seam_safe_multi_display: true,
            simulated_cross_adapter: false,
        },
        GpuAdapterConfig {
            adapter_index: 1,
            adapter_id: "gpu-secondary-h3".into(),
            hardware_tier: 3,
            vram_budget_bytes: 12 * 1024 * 1024 * 1024,
            ema_gpu_ms: 12.0,
            attached_display_ids: vec!["disp-2".into()],
            seam_safe_multi_display: true,
            simulated_cross_adapter: true,
        },
    ];
    let mut sched = MultiGpuScheduler::new(master, configs).expect("multi-GPU scheduler");

    // 2. Hard cross-adapter handle isolation: handle minted on adapter #0 fails closed on #1.
    let handle0 = sched
        .adapter_mut(0)
        .unwrap()
        .allocate_handle("svt-atlas-0", 4096, 0xCAFE_u64)
        .expect("allocate adapter 0 handle");
    assert!(handle0.borrow_for(sched.adapter(0).unwrap()).is_ok());
    assert!(matches!(
        handle0.borrow_for(sched.adapter(1).unwrap()),
        Err(MultiGpuError::CrossAdapterHandleLeak { .. })
    ));

    // 3. PerDisplayAffinity: zero cross-adapter pixel traffic, 40 B exposure sync.
    let affinity = sched
        .schedule_per_display_affinity()
        .expect("PerDisplayAffinity");
    assert_eq!(affinity.len(), 3);
    assert!(affinity
        .iter()
        .all(|a| a.cross_adapter_pixel_bytes == 0 && a.exposure_sync_bytes == 40));

    // 4. CrossAdapterPresent: primary -> timeline fence -> DeterministicStagingShare -> scanout OUT-07.
    let mut share = DeterministicStagingShare::new();
    let hdr_bytes = vec![0x3Cu8; 16 * 16 * 8];
    let receipt = sched
        .execute_cross_adapter_present(&mut share, "disp-2", 0, 1, 16, 16, 8, &hdr_bytes)
        .expect("CrossAdapterPresent");
    assert!(receipt.simulated_cross_adapter);
    assert_eq!(
        receipt.out07_mode_discriminant,
        OUT07_MULTI_FRUSTUM_MODE_U32
    );
    assert_eq!(receipt.surface_byte_len, hdr_bytes.len());

    // 5. SplitFrameTile: 1/4ms vs 1/12ms => 3:1 ratio within +-1 px, sum(span) == width.
    let width = 3840u32;
    let plans = sched
        .schedule_split_frame_tiles(&[0, 1], width, 16)
        .expect("SplitFrameTile");
    let sum_span: u32 = plans.iter().map(|p| p.tile_span_px).sum();
    assert_eq!(sum_span, width);
    assert!((plans[0].tile_span_px as i32 - 2880).abs() <= 1);
    assert!((plans[1].tile_span_px as i32 - 960).abs() <= 1);

    // 6. HeterogeneousOffload: monotonic versioned epoch snapshots.
    let snap = sched
        .publish_offload_epoch(
            1,
            OffloadTaskKind::DdgiProbeUpdate,
            10,
            b"ddgi-probes-epoch-10",
        )
        .expect("publish offload epoch");
    assert_eq!(
        sched
            .consume_latest_offload_epoch(1, OffloadTaskKind::DdgiProbeUpdate, 12)
            .unwrap()
            .epoch,
        10
    );
    assert!(matches!(
        sched.publish_offload_epoch(1, OffloadTaskKind::DdgiProbeUpdate, 10, b"dup"),
        Err(MultiGpuError::OffloadEpochNotMonotonic { .. })
    ));

    // 7. Immutable Master SHA-256 preserved.
    let final_sha = sched.verify_master_unchanged().expect("master unchanged");
    assert_eq!(final_sha, initial_sha);
    let summary = sched.telemetry_summary(MultiGpuStrategy::SplitFrameTile, true);

    json!({
        "naive_afr_disallowed": true,
        "cross_adapter_handle_leak_blocked": true,
        "per_display_affinity_displays": affinity.len(),
        "cross_adapter_present_out07_mode": receipt.out07_mode_discriminant,
        "cross_adapter_present_simulated": receipt.simulated_cross_adapter,
        "split_frame_width_px": width,
        "split_frame_spans_px": [plans[0].tile_span_px, plans[1].tile_span_px],
        "split_frame_ratio_exact_within_1px": true,
        "heterogeneous_offload_epoch": snap.epoch,
        "master_sha256_preserved": true,
        "telemetry": summary,
    })
}

/// Probe 4 (`WP-SOTA-22`): Topology scaling across `N = 1, 2, 3, 6, 16, 100, 128` frustums with
/// zero hardcoded caps, `K = 1` zero-net vs `K > 1` QECP+CRC32C, node dropout 100% tile reassignment,
/// and Kahan exposure permutation invariance `< 1e-6` EV.
pub fn run_multi_gpu_and_networked_topology_scaling_probe() -> Value {
    let master_sha = [0xA7u8; 32];
    let key = QecpSyncSessionKey::derive(22, b"wp-sota-22-scale-key-32bytes-0001")
        .expect("derive QECP sync session key");
    let frustum_counts = [1u32, 2, 3, 6, 16, 100, 128];

    // 1. K = 1 zero-net fast path across single and multi-display counts (zero sockets, 0 sync bytes).
    let coord_k1 = ClusterSyncCoordinator::new(
        1,
        2,
        6,
        ClusterSyncPolicy::SoftPace,
        false,
        false,
        master_sha,
        None,
    )
    .expect("K=1 coordinator");
    assert!(coord_k1.is_zero_net_fast_path());
    assert_eq!(coord_k1.clock_ladder(), ClockSyncLadder::LocalSwapGroup);
    let k1_dispatch = coord_k1
        .dispatch_frame(FrameSyncInputs {
            frame_index: 1,
            sim_time_ns: 16_666_667,
            ptp_epoch_ns: 0,
            sun_direction: [0.0, 1.0, 0.0],
            wind_seed: 7,
            camera_pose_pga: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        })
        .expect("K=1 zero-net dispatch");
    assert!(matches!(
        k1_dispatch,
        SyncDispatchResult::ZeroNetLocal {
            frame_sync_bytes: 0,
            clock_ladder: ClockSyncLadder::LocalSwapGroup,
            ..
        }
    ));

    // 2. Zero hardcoded caps across N = 1, 2, 3, 6, 16, 100, 128 frustums (K > 1 QECP + CRC32C).
    let mut verified_counts = Vec::new();
    for &n in &frustum_counts {
        let k = (n.div_ceil(8)).max(2);
        let coord = ClusterSyncCoordinator::new(
            k,
            2,
            n,
            ClusterSyncPolicy::HeadlessTilePool,
            false,
            true,
            master_sha,
            Some(key.clone()),
        )
        .expect("scale coordinator");
        let res = coord
            .dispatch_frame(FrameSyncInputs {
                frame_index: u64::from(n),
                sim_time_ns: u64::from(n) * 16_000_000,
                ptp_epoch_ns: 1_766_200_000_000_000_000,
                sun_direction: [0.3, 0.9, 0.3],
                wind_seed: u64::from(n),
                camera_pose_pga: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            })
            .expect("K>1 broadcast");
        match res {
            SyncDispatchResult::NetworkBroadcast {
                mut envelope,
                frame_sync_bytes,
                ..
            } => {
                assert_eq!(frame_sync_bytes as usize, FRAME_SYNC_WIRE_BYTES);
                let dec = envelope.verify_and_decode(&key).expect("valid QECP+CRC32C");
                assert_eq!(dec.display_count, n);
                // Tamper bit must fail closed (HMAC-SHA384 / CRC32C rejection).
                envelope.packet_bytes[16] ^= 0x01;
                assert!(envelope.verify_and_decode(&key).is_err());
            }
            _ => panic!("expected NetworkBroadcast for K={k}"),
        }
        verified_counts.push(n);
    }

    // 3. Node dropout fault isolation: 100% of dropped host's tiles reassigned in HeadlessTilePool.
    let mut pool_coord = ClusterSyncCoordinator::new(
        4,
        2,
        128,
        ClusterSyncPolicy::HeadlessTilePool,
        false,
        true,
        master_sha,
        Some(key.clone()),
    )
    .expect("pool coordinator");
    let mut workers: Vec<TilePoolWorker> = (0..4u32)
        .map(|h| TilePoolWorker {
            host_index: h,
            adapter_index: 0,
            ema_gpu_ms: 4.0 + f64::from(h),
            online: true,
        })
        .collect();
    let before = pool_coord
        .schedule_headless_tiles(128, &workers)
        .expect("initial 128-tile schedule");
    let dropped_before = before.iter().filter(|a| a.host_index == 2).count();
    assert!(dropped_before > 0);
    workers[2].online = false;
    let after = pool_coord
        .schedule_headless_tiles(128, &workers)
        .expect("post-dropout 128-tile schedule");
    assert_eq!(after.len(), 128);
    assert!(after.iter().all(|a| a.host_index != 2));
    assert!(after.iter().all(|a| a.reassigned_from_drop));

    // Present barrier distinguishes StrictGenlock vs SoftPace on lagging host.
    let barrier_strict = evaluate_present_barrier(
        ClusterSyncPolicy::StrictGenlock,
        16.6,
        &[(0, Some(8.0)), (1, None)],
    )
    .expect("strict barrier");
    let barrier_soft = evaluate_present_barrier(
        ClusterSyncPolicy::SoftPace,
        16.6,
        &[(0, Some(8.0)), (1, None)],
    )
    .expect("soft barrier");
    assert!(matches!(
        barrier_strict,
        PresentBarrierDecision::HoldLastCoherentFrame { .. }
    ));
    assert!(matches!(
        barrier_soft,
        PresentBarrierDecision::PresentPrimaryNonBlocking { .. }
    ));

    // 4. Kahan 2-stage exposure permutation invariance < 1e-6 EV across 128 tiles.
    let samples: Vec<ExposureHistogramSummary> = (0..128u32)
        .map(|i| ExposureHistogramSummary {
            log_luma_sum: -0.35 * f64::from(i % 11) + 0.0012345 * f64::from(i),
            weight_sum: 64.0 + f64::from(i % 7),
            min_log_luma: -6.0,
            max_log_luma: 4.0,
            sample_count: 1024,
        })
        .collect();
    let rev_samples: Vec<ExposureHistogramSummary> = samples.iter().copied().rev().collect();
    let fwd_lock = reduce_host_to_coordinator(&[
        reduce_gpu_to_host(&samples[..64]).unwrap(),
        reduce_gpu_to_host(&samples[64..]).unwrap(),
    ])
    .unwrap();
    let rev_lock = reduce_host_to_coordinator(&[
        reduce_gpu_to_host(&rev_samples[..64]).unwrap(),
        reduce_gpu_to_host(&rev_samples[64..]).unwrap(),
    ])
    .unwrap();
    let perm_delta_ev = (fwd_lock.rig_exposure_ev - rev_lock.rig_exposure_ev).abs();
    assert!(
        perm_delta_ev < 1.0e-6,
        "Kahan permutation delta {perm_delta_ev} >= 1e-6 EV"
    );

    json!({
        "frustum_counts_verified": verified_counts,
        "k1_zero_net_fast_path": true,
        "k1_frame_sync_bytes": 0,
        "k_gt_1_frame_sync_bytes": FRAME_SYNC_WIRE_BYTES,
        "qecp_tamper_rejected": true,
        "dropout_reassigned_tiles_from_host2": dropped_before,
        "dropout_reassignment_pct": 100.0,
        "strict_genlock_holds_coherent_frame": true,
        "soft_pace_non_blocking": true,
        "kahan_exposure_permutation_delta_ev": perm_delta_ev,
    })
}
