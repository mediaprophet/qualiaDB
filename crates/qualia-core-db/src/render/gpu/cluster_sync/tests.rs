//! `WP-SOTA-22` Phase 2a unit & scaling verification tests.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use std::collections::BTreeSet;

use super::*;

fn sample_master_sha256() -> [u8; 32] {
    let mut sha = [0u8; 32];
    for (i, b) in sha.iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(7).wrapping_add(0x21);
    }
    sha
}

fn sample_inputs(frame_index: u64) -> FrameSyncInputs {
    FrameSyncInputs {
        frame_index,
        sim_time_ns: 1_000_000_000 + frame_index * 16_666_667,
        ptp_epoch_ns: 1_760_000_000_000_000_000 + frame_index * 16_666_667,
        sun_direction: [0.35, 0.85, 0.39],
        wind_seed: 0x00C0_FFEE_0000_0000 ^ frame_index,
        camera_pose_pga: [1.0, 0.0, 0.0, 0.0, 0.0, 1.5, -4.0, 0.0],
    }
}

fn sample_session_key(session_id: u64) -> QecpSyncSessionKey {
    QecpSyncSessionKey::derive(session_id, b"qpr-pq-1-cry02-cluster-sync-secret-32b").unwrap()
}

#[test]
fn multi_gpu_and_networked_topology_scaling() {
    let master_sha = sample_master_sha256();
    let key = sample_session_key(42);

    // 1. Zero hardcoded caps across N = 1, 2, 3, 6, 16, 100, 128 frustums and K = 1..=8 x G = 1..=4.
    let scaling_cases: &[(u32, u32, u32, bool, bool)] = &[
        (1, 1, 1, false, false),
        (1, 1, 2, false, false),
        (1, 2, 3, false, false),
        (1, 2, 6, false, false),
        (2, 2, 16, true, true),
        (4, 3, 100, false, true),
        (8, 4, 128, false, false),
    ];

    for &(k_hosts, g_per_host, n_displays, has_genlock, has_ptp) in scaling_cases {
        let total_gpus = k_hosts * g_per_host;
        let maybe_key = if k_hosts > 1 { Some(key.clone()) } else { None };
        let mut coord = ClusterSyncCoordinator::new(
            k_hosts,
            total_gpus,
            n_displays,
            ClusterSyncPolicy::HeadlessTilePool,
            has_genlock,
            has_ptp,
            master_sha,
            maybe_key,
        )
        .unwrap();

        let dispatch = coord.dispatch_frame(sample_inputs(7)).unwrap();
        let telem = coord.telemetry().unwrap();
        assert_eq!(telem.host_count, k_hosts);
        assert_eq!(telem.gpu_count, total_gpus);
        assert_eq!(telem.display_count, n_displays);

        if k_hosts == 1 {
            assert!(coord.is_zero_net_fast_path());
            assert!(telem.zero_net_fast_path);
            assert_eq!(telem.frame_sync_bytes, 0);
            assert_eq!(telem.clock_ladder, ClockSyncLadder::LocalSwapGroup);
            assert!(matches!(
                dispatch,
                SyncDispatchResult::ZeroNetLocal {
                    frame_sync_bytes: 0,
                    clock_ladder: ClockSyncLadder::LocalSwapGroup,
                    ..
                }
            ));
        } else {
            assert!(!coord.is_zero_net_fast_path());
            assert!(!telem.zero_net_fast_path);
            assert_eq!(telem.frame_sync_bytes, FRAME_SYNC_WIRE_BYTES as u32);
            assert_ne!(telem.clock_ladder, ClockSyncLadder::LocalSwapGroup);
            let SyncDispatchResult::NetworkBroadcast {
                packet,
                envelope,
                frame_sync_bytes,
            } = dispatch
            else {
                panic!("expected NetworkBroadcast for K={k_hosts}");
            };
            assert_eq!(frame_sync_bytes, 134);
            assert_eq!(&envelope.packet_bytes[0..4], &FRAME_SYNC_MAGIC);
            assert!(packet.qecp_authenticated);
            assert_eq!(packet.master_sha256, master_sha);
            let wire = envelope.to_wire_bytes();
            let parsed_env = AuthenticatedSyncFrame::from_wire_bytes(&wire).unwrap();
            let decoded = parsed_env.verify_and_decode(&key).unwrap();
            assert_eq!(decoded, packet);
        }

        // Build K * G heterogeneous workers and assign N tiles with zero gaps/duplicates.
        let mut workers = Vec::with_capacity(total_gpus as usize);
        for h in 0..k_hosts {
            for g in 0..g_per_host {
                workers.push(TilePoolWorker {
                    host_index: h,
                    adapter_index: g,
                    ema_gpu_ms: 4.0 + f64::from((h + g) % 5) * 1.5,
                    online: true,
                });
            }
        }
        let initial = coord.schedule_headless_tiles(n_displays, &workers).unwrap();
        assert_eq!(initial.len(), n_displays as usize);
        let tile_ids: BTreeSet<u32> = initial.iter().map(|a| a.tile_id).collect();
        assert_eq!(tile_ids.len(), n_displays as usize);
        assert_eq!(*tile_ids.first().unwrap(), 0);
        assert_eq!(*tile_ids.last().unwrap(), n_displays - 1);

        // Simulate host drop on K > 1 rigs: 100% of tiles reassigned to surviving hosts.
        if k_hosts > 1 {
            let dropped_host = k_hosts - 1;
            for w in &mut workers {
                if w.host_index == dropped_host {
                    w.online = false;
                }
            }
            let after_drop = coord.schedule_headless_tiles(n_displays, &workers).unwrap();
            assert_eq!(after_drop.len(), n_displays as usize);
            assert!(after_drop.iter().all(|a| a.host_index != dropped_host));
            assert!(after_drop.iter().all(|a| a.reassigned_from_drop));
            let post_ids: BTreeSet<u32> = after_drop.iter().map(|a| a.tile_id).collect();
            assert_eq!(post_ids.len(), n_displays as usize);
            assert!(coord.telemetry().unwrap().reassigned_tiles > 0);
        }
    }

    // 2. Kahan 2-stage exposure reduction permutation invariance (< 1e-6 EV across orderings).
    let raw_summaries: Vec<ExposureHistogramSummary> = (0..32u64)
        .map(|i| {
            let weight = if i % 4 == 0 { 1.0e6 } else { 1.0 + (i as f64) * 0.13 };
            let mean = -2.5 + (i as f64) * 0.17;
            ExposureHistogramSummary {
                log_luma_sum: mean * weight,
                weight_sum: weight,
                min_log_luma: -4.0,
                max_log_luma: 4.0,
                sample_count: 1024 + i,
            }
        })
        .collect();
    let reversed: Vec<ExposureHistogramSummary> = raw_summaries.iter().copied().rev().collect();
    let mut interleaved = Vec::with_capacity(raw_summaries.len());
    for i in 0..(raw_summaries.len() / 2) {
        interleaved.push(raw_summaries[i]);
        interleaved.push(raw_summaries[raw_summaries.len() - 1 - i]);
    }
    let lock_fwd = reduce_host_to_coordinator(&[
        reduce_gpu_to_host(&raw_summaries[..16]).unwrap(),
        reduce_gpu_to_host(&raw_summaries[16..]).unwrap(),
    ])
    .unwrap();
    let lock_rev = reduce_host_to_coordinator(&[
        reduce_gpu_to_host(&reversed[..16]).unwrap(),
        reduce_gpu_to_host(&reversed[16..]).unwrap(),
    ])
    .unwrap();
    let lock_mix = reduce_host_to_coordinator(&[
        reduce_gpu_to_host(&interleaved[..8]).unwrap(),
        reduce_gpu_to_host(&interleaved[8..24]).unwrap(),
        reduce_gpu_to_host(&interleaved[24..]).unwrap(),
    ])
    .unwrap();
    assert!((lock_fwd.rig_exposure_ev - lock_rev.rig_exposure_ev).abs() < 1.0e-6);
    assert!((lock_fwd.rig_exposure_ev - lock_mix.rig_exposure_ev).abs() < 1.0e-6);
    assert_eq!(lock_fwd.total_samples, lock_mix.total_samples);
}

#[test]
fn fail_closed_security_tamper_and_policy_checks() {
    let master_sha = sample_master_sha256();
    let key = sample_session_key(99);
    let wrong_key = sample_session_key(99 + 1);
    let wrong_secret = QecpSyncSessionKey::derive(99, b"different-qlink-shared-secret-bytes").unwrap();

    // K > 1 without QECP session key is rejected fail-closed.
    assert_eq!(
        ClusterSyncCoordinator::new(
            2, 2, 4, ClusterSyncPolicy::SoftPace, true, true, master_sha, None
        )
        .unwrap_err(),
        ClusterSyncError::MissingQecpSessionKey
    );

    // Build a valid K=4 broadcast packet & envelope.
    let mut coord = ClusterSyncCoordinator::new(
        4, 8, 16, ClusterSyncPolicy::StrictGenlock, true, true, master_sha, Some(key.clone()),
    )
    .unwrap();
    let lock = coord
        .update_rig_exposure_two_stage(&[
            &[ExposureHistogramSummary {
                log_luma_sum: -1.2 * 500.0,
                weight_sum: 500.0,
                min_log_luma: -3.0,
                max_log_luma: 1.0,
                sample_count: 500,
            }],
            &[ExposureHistogramSummary {
                log_luma_sum: -0.8 * 500.0,
                weight_sum: 500.0,
                min_log_luma: -2.0,
                max_log_luma: 2.0,
                sample_count: 500,
            }],
        ])
        .unwrap();
    assert!((lock.rig_exposure_ev - 1.0).abs() < 1.0e-5);

    let SyncDispatchResult::NetworkBroadcast { packet, envelope, .. } =
        coord.dispatch_frame(sample_inputs(12)).unwrap()
    else {
        panic!("expected NetworkBroadcast");
    };

    // Tampered CRC32C rejected.
    let mut bad_crc = envelope.packet_bytes;
    bad_crc[130] ^= 0xFF;
    assert_eq!(FrameSyncPacket::decode_bytes(&bad_crc).unwrap_err(), ClusterSyncError::ChecksumMismatch);

    // Tampered QECP MAC rejected.
    let mut bad_mac = envelope.clone();
    bad_mac.mac_sha384[0] ^= 0x01;
    assert_eq!(bad_mac.verify_and_decode(&key).unwrap_err(), ClusterSyncError::AuthenticationFailed);

    // Wrong session ID or wrong QLink secret rejected.
    assert!(matches!(
        envelope.verify_and_decode(&wrong_key),
        Err(ClusterSyncError::SessionIdMismatch { .. })
    ));
    assert_eq!(
        envelope.verify_and_decode(&wrong_secret).unwrap_err(),
        ClusterSyncError::AuthenticationFailed
    );

    // Unauthenticated K > 1 packet rejected.
    let mut unauth = packet;
    unauth.qecp_authenticated = false;
    assert_eq!(unauth.validate().unwrap_err(), ClusterSyncError::UnauthenticatedNetworkPacket);
    assert_eq!(
        AuthenticatedSyncFrame::seal(&unauth, &key).unwrap_err(),
        ClusterSyncError::UnauthenticatedNetworkPacket
    );

    // LocalSwapGroup on K > 1 rejected.
    let mut bad_ladder = packet;
    bad_ladder.clock_ladder = ClockSyncLadder::LocalSwapGroup;
    assert_eq!(
        bad_ladder.validate().unwrap_err(),
        ClusterSyncError::LocalSwapGroupAcrossNetworkedHosts
    );

    // Packet > 2048 B rejected.
    let oversized = vec![0u8; FRAME_SYNC_PACKET_MAX_BYTES + 1];
    assert!(matches!(
        FrameSyncPacket::decode_bytes(&oversized),
        Err(ClusterSyncError::PacketTooLarge { .. })
    ));

    // Zero master digest and empty session secret rejected.
    let mut zero_master = packet;
    zero_master.master_sha256 = [0u8; 32];
    assert_eq!(zero_master.validate().unwrap_err(), ClusterSyncError::ZeroMasterDigest);
    assert_eq!(QecpSyncSessionKey::derive(1, &[0u8; 32]).unwrap_err(), ClusterSyncError::EmptySessionSecret);

    // Duplicate workers & all-offline workers rejected.
    let dup_workers = [
        TilePoolWorker { host_index: 0, adapter_index: 0, ema_gpu_ms: 8.0, online: true },
        TilePoolWorker { host_index: 0, adapter_index: 0, ema_gpu_ms: 8.0, online: true },
    ];
    assert!(matches!(
        assign_tiles_work_stealing_vec(4, &dup_workers),
        Err(ClusterSyncError::DuplicateWorkerSlot { .. })
    ));
    let all_offline = [TilePoolWorker { host_index: 0, adapter_index: 0, ema_gpu_ms: 8.0, online: false }];
    assert_eq!(
        assign_tiles_work_stealing_vec(4, &all_offline).unwrap_err(),
        ClusterSyncError::NoOnlineWorkers
    );
    let mut scrubbed_key = key.clone();
    zeroize::Zeroize::zeroize(&mut scrubbed_key);
    assert_eq!(
        AuthenticatedSyncFrame::seal(&packet, &scrubbed_key).unwrap_err(),
        ClusterSyncError::EmptySessionSecret
    );
    assert_eq!(
        envelope.verify_and_decode(&scrubbed_key).unwrap_err(),
        ClusterSyncError::EmptySessionSecret
    );
}

#[test]
fn clock_ladder_barrier_policies_seam_gate_and_telemetry_json() {
    assert_eq!(ClockSyncLadder::select_strongest(1, true, true), ClockSyncLadder::LocalSwapGroup);
    assert_eq!(ClockSyncLadder::select_strongest(4, true, true), ClockSyncLadder::HardwareGenlock);
    assert_eq!(ClockSyncLadder::select_strongest(4, false, true), ClockSyncLadder::Ieee1588Ptp);
    assert_eq!(ClockSyncLadder::select_strongest(4, false, false), ClockSyncLadder::SoftPaceLan);

    // StrictGenlock holds last coherent frame on missed/negative deadline; SoftPace never stalls primary.
    let times = [(0, Some(7.5)), (1, Some(22.0)), (2, None), (3, Some(-1.0))];
    assert_eq!(
        evaluate_present_barrier(ClusterSyncPolicy::StrictGenlock, 16.0, &times).unwrap(),
        PresentBarrierDecision::HoldLastCoherentFrame { missed_hosts: vec![1, 2, 3] }
    );
    assert_eq!(
        evaluate_present_barrier(ClusterSyncPolicy::SoftPace, 16.0, &times).unwrap(),
        PresentBarrierDecision::PresentPrimaryNonBlocking { lagging_hosts: vec![1, 2, 3] }
    );
    assert_eq!(
        evaluate_present_barrier(ClusterSyncPolicy::StrictGenlock, 16.0, &[(0, Some(8.0))]).unwrap(),
        PresentBarrierDecision::PresentAll
    );

    // Strict < 1 LSB seam gate (<= 0.002 linear and < 1/255).
    assert!(verify_seam_gate_lt_1_lsb(0.0));
    assert!(verify_seam_gate_lt_1_lsb(0.002));
    assert!(!verify_seam_gate_lt_1_lsb(0.0021));
    assert!(!verify_seam_gate_lt_1_lsb(1.0 / 255.0));
    assert!(!verify_seam_gate_lt_1_lsb(f32::NAN));
    assert!(check_seam_gate(0.0015).unwrap() < 1.0);
    assert_eq!(check_seam_gate(0.003).unwrap_err(), ClusterSyncError::SeamGateFailed);

    // Telemetry JSON round-trip for render_pass_trace.json `"cluster_sync"`.
    let mut coord = ClusterSyncCoordinator::new(
        2, 4, 16, ClusterSyncPolicy::SoftPace, false, true, sample_master_sha256(), Some(sample_session_key(7)),
    )
    .unwrap();
    coord.record_clock_skew_us(38);
    coord.record_seam_delta_linear(0.001).unwrap();
    let telem = coord.telemetry().unwrap();
    assert!(telem.passes_seam_gate());
    let json = serde_json::to_string(&telem).unwrap();
    let parsed: ClusterSyncTelemetry = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, telem);
}
