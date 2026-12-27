// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;
use crate::ethology::{isqrt_u128, Rational60HzClock, FRAME_PERIOD_60HZ_DEN, MAX_CUE_VALID_HORIZON_MS};
use qualia_vault::{VaultBranch, VaultMasterSeed};

fn sample_manifest_for(modality: P64ExecutionModality, arch: HostFamilyArch, vk: &MlDsaVerifyingKey<MlDsa65>) -> P64CartridgeManifestHeader {
    let has_backbone = u8::from(modality == P64ExecutionModality::HostLoRaStack);
    let backbone_sha = if has_backbone == 1 { [0x5Au8; 32] } else { [0u8; 32] };
    P64CartridgeManifestHeader {
        magic: P64_MANIFEST_MAGIC, version: P64_MANIFEST_VERSION,
        modality: modality.as_u8(), host_arch: arch.as_u8(),
        has_host_backbone: has_backbone, active_param_tier: 4, flags: 0, reserved0: 0,
        cartridge_uri_qhash: q_hash("qualia://p64/macropus-rufus/v5"),
        cartridge_sha256: [0x11; 32], host_backbone_sha256: backbone_sha,
        matryoshka_lod_offsets: [
            MATRYOSHKA_LOD3_NOMINAL_BYTES, 48 * 1024 * 1024,
            128 * 1024 * 1024, MATRYOSHKA_LOD0_NOMINAL_BYTES,
        ],
        cbor_ld_knowledge_q42_sha256: [0x22; 32], shacl_n3_rules_q42_sha256: [0x33; 32],
        forge_energy_mwh: 420, issuer_pk_digest: *blake3::hash(vk.encode().as_slice()).as_bytes(),
    }
}

#[test]
fn f16_q15_integer_roundtrips_and_clamps() {
    assert_eq!((q15_to_f16_bits(-10), q15_to_f16_bits(0), q15_to_f16_bits(1)), (0, 0, 0x0200));
    assert_eq!((q15_to_f16_bits(16_384), q15_to_f16_bits(32_767)), (0x3800, 0x3C00));
    assert_eq!((f16_bits_to_q15(0x8000), f16_bits_to_q15(0xBC00), f16_bits_to_q15(0x7E00)), (0, 0, 0));
    assert_eq!((f16_bits_to_q15(0x7C00), f16_bits_to_q15(0xFC00)), (i16::MAX, 0));
    for q in 0i16..=i16::MAX {
        let rt = f16_bits_to_q15(q15_to_f16_bits(q));
        assert!(rt >= 0 && q.abs_diff(rt) <= 8);
        if q <= 2_048 || q % 16 == 0 { assert_eq!(rt, q); }
    }
    assert_eq!(P64PrimitiveOp::from_u8(9), Some(P64PrimitiveOp::AudioMelProj));
    assert_eq!(P64PrimitiveOp::from_u8(0), None);
}

#[test]
fn manifest_sign_verify_and_policy_rejections() {
    let seed = VaultMasterSeed::from_bytes([0x64; 32]);
    let (sk, vk) = seed.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 5, b"p64-issuer");
    let (_, other_vk) = seed.derive_mldsa65_keypair(VaultBranch::MutualCredit, 5, b"other");
    for (modality, arch) in [
        (P64ExecutionModality::HostLoRaStack, HostFamilyArch::Qwen4HybridGdnMoe),
        (P64ExecutionModality::StandaloneOntology, HostFamilyArch::QualiaMicroP64),
        (P64ExecutionModality::BehaviouralMicroModel, HostFamilyArch::QualiaMicroP64),
    ] {
        let (signed, sig) = sign_p64_cartridge_manifest(sample_manifest_for(modality, arch, &vk), &sk, &vk).unwrap();
        let pin = signed.issuer_pk_digest;
        verify_p64_cartridge_manifest(&signed, &sig, &vk, &pin).unwrap();
        assert_eq!(verify_p64_cartridge_manifest(&signed, &sig, &other_vk, &pin), Err(P64Error::IssuerKeyMismatch));
        let mut tampered = signed; tampered.forge_energy_mwh += 1;
        assert_eq!(verify_p64_cartridge_manifest(&tampered, &sig, &vk, &pin), Err(P64Error::InvalidSignature));
        let mut bad_sig = sig; bad_sig[0] ^= 0x01;
        assert_eq!(verify_p64_cartridge_manifest(&signed, &bad_sig, &vk, &pin), Err(P64Error::InvalidSignature));
    }
    let mut m = sample_manifest_for(P64ExecutionModality::BehaviouralMicroModel, HostFamilyArch::QualiaMicroP64, &vk);
    m.host_backbone_sha256 = [0xAA; 32];
    assert_eq!(sign_p64_cartridge_manifest(m, &sk, &vk), Err(P64Error::UnexpectedHostBackboneDigest));
    let mut h = sample_manifest_for(P64ExecutionModality::HostLoRaStack, HostFamilyArch::Gemma4UnifiedMoe, &vk);
    h.host_backbone_sha256 = [0; 32];
    assert_eq!(sign_p64_cartridge_manifest(h, &sk, &vk), Err(P64Error::HostBackboneRequired));
    h.has_host_backbone = 0; h.host_backbone_sha256 = [0; 32];
    assert_eq!(sign_p64_cartridge_manifest(h, &sk, &vk), Err(P64Error::HostBackboneRequired));
    let mut b = sample_manifest_for(P64ExecutionModality::StandaloneOntology, HostFamilyArch::QualiaMicroP64, &vk);
    b.magic = *b"BAD!"; assert_eq!(sign_p64_cartridge_manifest(b, &sk, &vk), Err(P64Error::InvalidMagic));
    b.magic = P64_MANIFEST_MAGIC; b.version = 4;
    assert_eq!(sign_p64_cartridge_manifest(b, &sk, &vk), Err(P64Error::UnsupportedVersion));
    b.version = P64_MANIFEST_VERSION; b.reserved0 = 1;
    assert_eq!(sign_p64_cartridge_manifest(b, &sk, &vk), Err(P64Error::NonZeroPadding));
    b.reserved0 = 0; b.matryoshka_lod_offsets = [20, 10, 30, 40];
    assert_eq!(sign_p64_cartridge_manifest(b, &sk, &vk), Err(P64Error::NonMonotonicLodOffsets));
}

#[test]
fn symbolic_bus_cross_host_interop_and_rejections() {
    let nquin = NQuin { subject_id: 101, predicate_id: 202, object_id: 303,
        graph_context_id: 404, temporal_epoch: 505, flags_and_tier: 606 };
    let cue = ActiveCue64 {
        source_entity_id: 1, valid_horizon_ms: 4_000, target_posture_id: 3, cue_flags: 1,
        acoustic_call_uri_hash: q_hash("qualia://call/alarm"),
        locomotion_vector_q16: [65_536, 0, 16_384, 8_192], reserved: [0; 24],
    };
    let frame = SymbolicBusFrame::new(
        nquin, [0x77; 32], cue, HostFamilyArch::Gemma4UnifiedMoe,
        HostFamilyArch::Qwen4HybridGdnMoe, SymbolicFrameKind::CompositeBundle,
    );
    let rx = SymbolicBusFrame::from_le_bytes(&frame.to_le_bytes());
    rx.validate().unwrap();
    assert_eq!((rx.decode_nquin(), rx.decode_cue()), (nquin, cue));
    let hop = SymbolicBusFrame::new(
        rx.decode_nquin(), rx.vibe_ast_diff_digest, rx.decode_cue(),
        HostFamilyArch::Qwen4HybridGdnMoe, HostFamilyArch::QualiaMicroP64, SymbolicFrameKind::EthologyCue,
    );
    hop.validate().unwrap();
    let mut bad = rx; bad.reserved_pad[4] = 1;
    assert_eq!(bad.validate(), Err(P64Error::NonZeroPadding));
    let mut bad_arch = rx; bad_arch.source_host_arch = 99;
    assert_eq!(bad_arch.validate(), Err(P64Error::InvalidHostArch(99)));
    let mut bad_kind = rx; bad_kind.frame_kind = 0;
    assert_eq!(bad_kind.validate(), Err(P64Error::InvalidFrameKind(0)));
    let mut bad_cue = rx; bad_cue.cue_bytes[63] = 1;
    assert_eq!(bad_cue.validate(), Err(P64Error::NonZeroPadding));
}

#[test]
fn mob_256_individuals_cadence_lod_prefetch_and_60hz_blend() {
    let limits = BiomechanicalLimits {
        max_posture_id: 7, max_speed_q16: 131_072, max_turn_q16: 65_536, max_accel_q16: 32_768,
    };
    let mut mob = EthologyMobScheduler::<256, 64>::new([0x88; 32], limits).unwrap();
    assert_eq!(mob.species_cartridge_sha256(), &[0x88; 32]);
    for id in 0u64..256 {
        let st = InstanceState64 {
            entity_nquin_id: id + 1, kinematic_regime: (id % 4) as u16, active_lod_tier: 3,
            state_flags: 1, vigilance_arousal_f16: [q15_to_f16_bits(16_384), 0, 0, 0],
            physiological_state_f16: [q15_to_f16_bits(8_192), 0, 0, 0, 0, 0],
            recurrent_digest: [id as u8; 32],
        };
        assert_eq!(mob.spawn_individual(st).unwrap(), id as usize);
    }
    assert_eq!(mob.spawn_individual(InstanceState64 { entity_nquin_id: 1, ..InstanceState64::ZERO }), Err(EthologyError::IndividualTableFull));
    let cue = ActiveCue64 {
        source_entity_id: 1, valid_horizon_ms: 4_000, target_posture_id: 3, cue_flags: 1,
        acoustic_call_uri_hash: q_hash("qualia://call/forage"),
        locomotion_vector_q16: [65_536, 0, 16_384, 8_192], reserved: [0; 24],
    };
    assert_eq!(mob.enqueue_async_cue(ActiveCue64 { target_posture_id: 9, ..cue }, 1_000),
        Err(EthologyError::InvalidPostureId { posture_id: 9, max_posture_id: 7 }));
    assert_eq!(mob.enqueue_async_cue(ActiveCue64 { locomotion_vector_q16: [i32::MIN, 0, 0, 0], ..cue }, 1_000),
        Err(EthologyError::LocomotionOutOfBounds));
    assert_eq!(mob.enqueue_async_cue(ActiveCue64 { valid_horizon_ms: 0, ..cue }, 1_000), Err(EthologyError::ZeroValidHorizon));
    assert_eq!(mob.enqueue_async_cue(ActiveCue64 { valid_horizon_ms: MAX_CUE_VALID_HORIZON_MS + 1, ..cue }, 1_000),
        Err(EthologyError::ValidHorizonExceeded { horizon_ms: 30_001, max_horizon_ms: MAX_CUE_VALID_HORIZON_MS }));
    assert_eq!(mob.enqueue_async_cue(ActiveCue64 { reserved: [1; 24], ..cue }, 1_000), Err(EthologyError::NonZeroCueReserved));

    mob.enqueue_async_cue(cue, 1_000).unwrap();
    assert_eq!(mob.enqueue_async_cue(cue, 2_500),
        Err(EthologyError::CueRateViolation { elapsed_ms: 1_500, min_interval_ms: CUE_MIN_INTERVAL_MS }));
    assert!(!mob.needs_refresh_cue(0, 10_999) && mob.needs_refresh_cue(0, 11_000));
    assert_eq!(mob.drain_next_cue_to_individual(), Ok(Some(0)));
    mob.enqueue_async_cue(cue, 3_000).unwrap();
    assert_eq!(mob.queued_cues(), 1);
    for _ in 0..125 { mob.step_kinematics_60hz(KINEMATIC_TICK_MS); }
    assert_eq!(mob.current_kinematic_q16(0).unwrap(), [65_536, 0, 16_384, 8_192]);
    let (d0, v0, p0) = (
        mob.individual(0).unwrap().recurrent_digest,
        mob.individual(0).unwrap().vigilance_arousal_f16,
        mob.individual(0).unwrap().physiological_state_f16,
    );
    // Promotion without prefetch fails closed.
    assert_eq!(
        mob.apply_lod_transition(0, 0),
        Err(EthologyError::LodNotPrefetched { individual_idx: 0, requested_lod: 0, prefetched_lod: 3 })
    );
    mob.mark_lod_prefetched(0, 0).unwrap();
    mob.apply_lod_transition(0, 0).unwrap();
    mob.apply_lod_transition(0, 3).unwrap();
    assert_eq!(
        (mob.individual(0).unwrap().recurrent_digest, mob.individual(0).unwrap().vigilance_arousal_f16, mob.individual(0).unwrap().physiological_state_f16),
        (d0, v0, p0)
    );
    // Demoting resets prefetch readiness, so re-promotion requires prefetch again.
    assert_eq!(
        mob.apply_lod_transition(0, 1),
        Err(EthologyError::LodNotPrefetched { individual_idx: 0, requested_lod: 1, prefetched_lod: 3 })
    );
    assert_eq!(mob.apply_lod_transition(0, 4), Err(EthologyError::InvalidLodTier(4)));
    assert_eq!(interpolate_kinematic_60hz_q16([i32::MIN, 0, 0, 0], [i32::MAX, 100, -100, 16], 1, 2), [-1, 50, -50, 8]);
}

#[test]
fn remediation_rejects_posture_euclidean_delta_expiry_and_exact_60hz_clock() {
    let limits = BiomechanicalLimits {
        max_posture_id: 5, max_speed_q16: 100_000, max_turn_q16: 20_000, max_accel_q16: 30_000,
    };
    assert_eq!(isqrt_u128(10_000_000_000), 100_000);
    // Diagonal (80k, 80k) passes component-wise <= 100k, MUST fail Euclidean sqrt(1.28e10) > 100k.
    assert_eq!(limits.validate_vector([80_000, 80_000, 0, 0]), Err(EthologyError::LocomotionOutOfBounds));
    let clamped = limits.clamp_vector([80_000, 80_000, 0, 0]);
    assert!(limits.validate_vector(clamped).is_ok());
    // Sudden jump (90k, 0) in 1s exceeds max_accel 30k/s.
    assert_eq!(limits.validate_step_delta([0, 0, 0, 0], [90_000, 0, 0, 0], 1_000), Err(EthologyError::DeltaOutOfBounds));
    // Sudden turn jump 25k in 1s exceeds max_turn 20k/s.
    assert_eq!(limits.validate_step_delta([0, 0, 0, 0], [0, 0, 25_000, 0], 1_000), Err(EthologyError::DeltaOutOfBounds));

    let mut tiny = EthologyMobScheduler::<4, 2>::new([0x12; 32], limits).unwrap();
    assert_eq!(
        tiny.spawn_individual(InstanceState64 { entity_nquin_id: 9, kinematic_regime: 6, ..InstanceState64::ZERO }),
        Err(EthologyError::InvalidPostureId { posture_id: 6, max_posture_id: 5 })
    );
    tiny.spawn_individual(InstanceState64 { entity_nquin_id: 7, active_lod_tier: 3, ..InstanceState64::ZERO }).unwrap();
    let cue = ActiveCue64 {
        source_entity_id: 7, valid_horizon_ms: 2_000, target_posture_id: 2, cue_flags: 0,
        acoustic_call_uri_hash: 0, locomotion_vector_q16: [40_000, 0, 10_000, 5_000], reserved: [0; 24],
    };
    tiny.enqueue_async_cue(cue, 1_000).unwrap();
    // Expiry enforcement: issued at 1_000, horizon 2_000 => expires 3_000; draining at 3_001 fails.
    assert_eq!(
        tiny.drain_next_cue_to_individual_at(3_001),
        Err(EthologyError::CueExpired { now_ms: 3_001, expires_ms: 3_000 })
    );
    // Exact 60 Hz rational accumulator: 60 ticks == 1_000_000 us EXACTLY, zero drift.
    let mut clk = Rational60HzClock::new();
    for _ in 0..FRAME_PERIOD_60HZ_DEN { clk.next_tick_us(); }
    assert_eq!((clk.elapsed_us(), clk.remainder_num(), clk.tick_count()), (1_000_000, 0, 60));
    tiny.enqueue_async_cue(cue, 4_000).unwrap();
    assert_eq!(tiny.drain_next_cue_to_individual_at(4_000), Ok(Some(0)));
    for _ in 0..60 { tiny.step_kinematics_60hz_tick(); }
    assert_eq!(tiny.clock().elapsed_us(), 5_000_000);
    assert_eq!(tiny.current_kinematic_q16(0).unwrap(), [20_000, 0, 5_000, 2_500]);
    // Exact expiry at 9_000 (issued at 7_000, horizon 2_000) fails closed.
    tiny.enqueue_async_cue(cue, 7_000).unwrap();
    assert_eq!(tiny.drain_next_cue_to_individual_at(9_000), Err(EthologyError::CueExpired { now_ms: 9_000, expires_ms: 9_000 }));
    // Global monotonic clock rejects backward timestamps even for a different entity (last committed is 7_000 ms).
    tiny.spawn_individual(InstanceState64 { entity_nquin_id: 8, active_lod_tier: 3, ..InstanceState64::ZERO }).unwrap();
    let other_cue = ActiveCue64 { source_entity_id: 8, ..cue };
    assert_eq!(tiny.enqueue_async_cue(other_cue, 6_999), Err(EthologyError::ClockRegression { now_ms: 6_999, last_clock_ms: 7_000 }));
    assert_eq!(tiny.drain_next_cue_to_individual_at(6_999), Err(EthologyError::ClockRegression { now_ms: 6_999, last_clock_ms: 7_000 }));
}
