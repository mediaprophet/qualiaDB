//! Unit tests for `WP-SOTA-21` Phase 2b (`GpuResidencyContext` & `MultiGpuScheduler`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

fn sample_master() -> SharedImmutableMaster {
    SharedImmutableMaster::from_bytes(b"QBDL-immutable-master-chronicle-v1-seed".to_vec())
}

fn sample_dual_gpu_configs() -> Vec<GpuAdapterConfig> {
    vec![
        GpuAdapterConfig {
            adapter_index: 0,
            adapter_id: "gpu-0-dgpu-primary".into(),
            hardware_tier: 5,
            vram_budget_bytes: 16 * 1024 * 1024 * 1024,
            ema_gpu_ms: 4.0,
            attached_display_ids: vec!["disp-0".into(), "disp-1".into()],
            seam_safe_multi_display: true,
            simulated_cross_adapter: false,
        },
        GpuAdapterConfig {
            adapter_index: 1,
            adapter_id: "gpu-1-igpu-scanout".into(),
            hardware_tier: 3,
            vram_budget_bytes: 8 * 1024 * 1024 * 1024,
            ema_gpu_ms: 12.0,
            attached_display_ids: vec!["disp-2".into()],
            seam_safe_multi_display: true,
            simulated_cross_adapter: false,
        },
    ]
}

#[test]
fn multi_gpu_residency_and_strategy() {
    let master = sample_master();
    let initial_sha = master.master_sha256();
    let mut sched = MultiGpuScheduler::new(master.clone(), sample_dual_gpu_configs())
        .expect("construct dual-GPU scheduler");

    // 1. Fail-closed ban on naive AFR
    for forbidden in ["afr", "AFR", "alternate_frame_rendering", "alternate-frame-rendering", "naive_afr"] {
        assert_eq!(
            MultiGpuScheduler::parse_strategy_tag(forbidden),
            Err(MultiGpuError::NaiveAfrDisallowed)
        );
    }
    assert_eq!(
        MultiGpuScheduler::parse_strategy_tag("per-display-affinity").unwrap(),
        MultiGpuStrategy::PerDisplayAffinity
    );
    assert_eq!(
        MultiGpuScheduler::parse_strategy_tag("split-frame-tile").unwrap(),
        MultiGpuStrategy::SplitFrameTile
    );

    // 2. Hard cross-adapter handle isolation (CrossAdapterHandleLeak fails closed)
    let buf_gpu0 = sched
        .adapter_mut(0)
        .unwrap()
        .allocate_handle("hdr-color-target", 1024 * 1024, 0xCAFE_u32)
        .expect("allocate on adapter 0");
    assert_eq!(*sched.adapter(0).unwrap().verify_handle(&buf_gpu0).unwrap(), 0xCAFE);
    let leak_err = sched.adapter(1).unwrap().verify_handle(&buf_gpu0).unwrap_err();
    assert!(matches!(
        leak_err,
        MultiGpuError::CrossAdapterHandleLeak {
            handle_adapter_index: 0,
            target_adapter_index: 1,
            ..
        }
    ));
    assert_eq!(sched.adapter_mut(0).unwrap().release_handle(buf_gpu0).unwrap(), 0xCAFE);
    assert_eq!(sched.adapter(0).unwrap().vram_allocated_bytes, 0);

    // 3. Strategy 1: PerDisplayAffinity (zero cross-adapter pixel traffic, 40 B exposure sync)
    let affinity = sched.schedule_per_display_affinity().expect("per-display affinity");
    assert_eq!(affinity.len(), 3);
    assert!(affinity.iter().all(|a| a.cross_adapter_pixel_bytes == 0 && a.exposure_sync_bytes == 40));
    assert_eq!(affinity[0].adapter_index, 0);
    assert_eq!(affinity[2].adapter_index, 1);

    // 4. Strategy 2: CrossAdapterPresent with DeterministicStagingShare (simulated_cross_adapter == true)
    let mut staging = DeterministicStagingShare::new();
    let hdr_bytes = vec![0x42u8; 16 * 8 * 8]; // 16x8 Rgba16Float (8 B/px)
    let receipt = sched
        .execute_cross_adapter_present(&mut staging, "disp-2", 0, 1, 16, 8, 8, &hdr_bytes)
        .expect("cross-adapter present");
    assert!(receipt.simulated_cross_adapter);
    assert_eq!(receipt.out07_mode_discriminant, OUT07_MULTI_FRUSTUM_MODE_U32);
    assert_eq!(receipt.surface_byte_len, hdr_bytes.len());
    assert_eq!(receipt.timeline_value, 1);
    assert_eq!(staging.staged_surface_count(), 1);

    // 5. Strategy 3: SplitFrameTile (4 ms vs 12 ms -> exact 3:1 pixel split +/- 1 px & sum == width)
    let tiles = sched
        .schedule_split_frame_tiles(&[0, 1], 3_840, 32)
        .expect("split-frame tiles");
    assert_eq!(tiles.len(), 2);
    let sum_span: u32 = tiles.iter().map(|t| t.tile_span_px).sum();
    assert_eq!(sum_span, 3_840);
    assert!((tiles[0].tile_span_px as i32 - 2_880).abs() <= 1);
    assert!((tiles[1].tile_span_px as i32 - 960).abs() <= 1);
    assert_eq!(tiles[0].tile_origin_px, 0);
    assert_eq!(tiles[1].tile_origin_px, tiles[0].tile_span_px);
    assert_eq!(tiles[0].render_start_px, 0);
    assert_eq!(tiles[0].render_end_px, tiles[0].tile_span_px + 32);
    assert_eq!(tiles[1].render_start_px, tiles[1].tile_origin_px - 32);
    assert_eq!(tiles[1].composite_crop_left_px, 32);
    assert_eq!(tiles[1].render_end_px, 3_840);

    // 6. Strategy 4: HeterogeneousOffload monotonic epochs + non-stalling primary consumption
    let e1 = sched
        .publish_offload_epoch(1, OffloadTaskKind::DdgiProbeUpdate, 10, b"ddgi-probes-v10")
        .expect("publish epoch 10");
    let e2 = sched
        .publish_offload_epoch(1, OffloadTaskKind::DdgiProbeUpdate, 14, b"ddgi-probes-v14")
        .expect("publish epoch 14");
    assert!(e2.timeline_value > e1.timeline_value);
    assert_eq!(
        sched.consume_latest_offload_epoch(1, OffloadTaskKind::DdgiProbeUpdate, 12).map(|s| s.epoch),
        Some(10)
    );
    assert_eq!(
        sched.consume_latest_offload_epoch(1, OffloadTaskKind::DdgiProbeUpdate, 14).map(|s| s.epoch),
        Some(14)
    );
    assert!(sched.consume_latest_offload_epoch(1, OffloadTaskKind::DdgiProbeUpdate, 9).is_none());
    assert!(matches!(
        sched.publish_offload_epoch(1, OffloadTaskKind::DdgiProbeUpdate, 14, b"replay"),
        Err(MultiGpuError::OffloadEpochNotMonotonic { .. })
    ));

    // 7. Immutable Master SHA-256 bit-identity verified before and after
    assert_eq!(sched.verify_master_unchanged().unwrap(), initial_sha);
    let summary = sched.telemetry_summary(MultiGpuStrategy::CrossAdapterPresent, staging.is_simulated_cross_adapter());
    assert!(summary.simulated_cross_adapter);
    assert_eq!(summary.master_sha256_hex, master.master_sha256_hex());
    assert_eq!(summary.cross_adapter_handle_leaks, 0);
}

#[test]
fn vram_budget_timeline_fences_and_unbounded_topology_scaling() {
    let master = sample_master();

    // Build 16 adapters x 7 displays = 112 displays (proves zero hardcoded caps)
    let configs: Vec<GpuAdapterConfig> = (0..16u32)
        .map(|i| GpuAdapterConfig {
            adapter_index: i,
            adapter_id: format!("gpu-{i}"),
            hardware_tier: 5,
            vram_budget_bytes: 1_024,
            ema_gpu_ms: 4.0 + (i as f64),
            attached_display_ids: (0..7).map(|d| format!("disp-{i}-{d}")).collect(),
            seam_safe_multi_display: true,
            simulated_cross_adapter: false,
        })
        .collect();
    let mut sched = MultiGpuScheduler::new(master, configs).expect("16-GPU rig");
    assert_eq!(sched.schedule_per_display_affinity().unwrap().len(), 112);

    let all_ids: Vec<u32> = (0..16u32).collect();
    let tiles = sched.schedule_split_frame_tiles(&all_ids, 15_360, 64).expect("16-way split");
    assert_eq!(tiles.len(), 16);
    assert_eq!(tiles.iter().map(|t| t.tile_span_px).sum::<u32>(), 15_360);
    assert!(tiles[0].tile_span_px > tiles[15].tile_span_px);

    // VRAM budget fail-closed enforcement
    assert!(matches!(
        sched.adapter_mut(0).unwrap().allocate_handle("oversized", 2_048, ()),
        Err(MultiGpuError::VramBudgetExceeded { .. })
    ));

    // Duplicate adapter in split-frame tile list fails closed
    assert!(matches!(
        sched.schedule_split_frame_tiles(&[0, 0], 1_920, 16),
        Err(MultiGpuError::DuplicateAdapter { adapter_index: 0, .. })
    ));

    // Export size mismatch leaves source adapter timeline untouched
    let mut staging = DeterministicStagingShare::new();
    let t_before = sched.adapter(0).unwrap().timeline_value;
    assert!(matches!(
        sched.execute_cross_adapter_present(&mut staging, "disp-0-0", 0, 1, 8, 8, 8, &[0u8; 4]),
        Err(MultiGpuError::ExternalSurfaceSizeMismatch { expected_bytes: 512, actual_bytes: 4 })
    ));
    assert_eq!(sched.adapter(0).unwrap().timeline_value, t_before);
    assert_eq!(core::mem::size_of::<ExposureSummary40B>(), 40);

    // CrossAdapterFence monotonic signal & unsatisfied wait fail-closed
    let mut fence = CrossAdapterFence::new("f0", "gpu-0", 0);
    assert!(matches!(fence.wait(1), Err(MultiGpuError::TimelineWaitUnsatisfied { required: 1, current: 0 })));
    assert_eq!(fence.signal(5).unwrap(), 5);
    assert!(fence.wait(5).is_ok());
    assert!(matches!(fence.signal(5), Err(MultiGpuError::TimelineNotMonotonic { current: 5, attempted: 5, .. })));

    // import_surface rejects a fence belonging to a different signaling adapter
    let desc = SharedSurfaceDescriptor {
        surface_id: "surf-src-0".into(),
        source_adapter_index: 0,
        width_px: 2,
        height_px: 2,
        bytes_per_pixel: 4,
        timeline_value: 1,
        simulated_cross_adapter: true,
    };
    staging.export_surface(desc, &[0u8; 16]).expect("export valid staging surface");
    let mut wrong_fence = CrossAdapterFence::new("f-wrong", "gpu-1", 1);
    wrong_fence.signal(1).unwrap();
    assert!(matches!(
        staging.import_surface("surf-src-0", &wrong_fence, 1),
        Err(MultiGpuError::CrossAdapterHandleLeak { handle_adapter_index: 0, target_adapter_index: 1, .. })
    ));

    // Duplicate or empty attached_display_ids across adapters fail closed in MultiGpuScheduler::new
    let mut dup_cfgs = sample_dual_gpu_configs();
    dup_cfgs[1].attached_display_ids = vec!["disp-0".into()];
    assert!(matches!(
        MultiGpuScheduler::new(sample_master(), dup_cfgs),
        Err(MultiGpuError::InvalidDisplayRig { .. })
    ));
    let mut empty_cfgs = sample_dual_gpu_configs();
    empty_cfgs[0].attached_display_ids.push("   ".into());
    assert!(matches!(
        MultiGpuScheduler::new(sample_master(), empty_cfgs),
        Err(MultiGpuError::InvalidDisplayRig { .. })
    ));

    // Heterogeneous seam_safe_multi_display reports false unless ALL adapters are seam-safe
    let mut hetero_cfgs = sample_dual_gpu_configs();
    hetero_cfgs[1].seam_safe_multi_display = false;
    let hetero = MultiGpuScheduler::new(sample_master(), hetero_cfgs).unwrap();
    assert!(!hetero.telemetry_summary(MultiGpuStrategy::PerDisplayAffinity, false).seam_safe_multi_display);
}
