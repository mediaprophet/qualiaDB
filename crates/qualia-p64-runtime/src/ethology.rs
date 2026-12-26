// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Shared-weight ethology mob scheduler enforcing `0.1–0.5 Hz` async cues, biomechanical limits,
//! `LoD 3 <-> LoD 0` continuity, and decoupled `60 Hz` integer `Q16.16` kinematic blending.

use crate::{ActiveCue64, InstanceState64};

/// Minimum interval (`0.5 Hz` ceiling) and maximum interval (`0.1 Hz` refresh floor).
pub const CUE_MIN_INTERVAL_MS: u32 = 2_000;
pub const CUE_MAX_INTERVAL_MS: u32 = 10_000;
/// Nominal `60 Hz` kinematic tick duration in ms and highest Matryoshka LoD index (`0..=3`).
pub const KINEMATIC_TICK_MS: u32 = 16;
pub const MAX_LOD_TIER: u8 = 3;

/// Per-species biomechanical envelope constraining postures and `Q16.16` locomotion vectors.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BiomechanicalLimits {
    pub max_posture_id: u16,
    pub max_speed_q16: i32,
    pub max_turn_q16: i32,
    pub max_accel_q16: i32,
}

impl BiomechanicalLimits {
    #[inline]
    pub const fn is_valid(self) -> bool {
        self.max_speed_q16 >= 0 && self.max_turn_q16 >= 0 && self.max_accel_q16 >= 0
    }
    /// Validates `[vx, vy, turn_rate, accel]` component-wise without overflow on `i32::MIN`.
    #[inline]
    pub const fn validate_vector(self, v: [i32; 4]) -> Result<(), EthologyError> {
        if !self.is_valid() { return Err(EthologyError::InvalidLimits); }
        let (ms, mt, ma) = (self.max_speed_q16 as u32, self.max_turn_q16 as u32, self.max_accel_q16 as u32);
        if v[0].unsigned_abs() > ms || v[1].unsigned_abs() > ms
            || v[2].unsigned_abs() > mt || v[3].unsigned_abs() > ma
        {
            return Err(EthologyError::LocomotionOutOfBounds);
        }
        Ok(())
    }
    #[inline]
    pub const fn clamp_vector(self, v: [i32; 4]) -> [i32; 4] {
        [
            clamp_sym(v[0], self.max_speed_q16), clamp_sym(v[1], self.max_speed_q16),
            clamp_sym(v[2], self.max_turn_q16), clamp_sym(v[3], self.max_accel_q16),
        ]
    }
}

#[inline]
const fn clamp_sym(val: i32, limit: i32) -> i32 {
    if limit <= 0 { 0 } else if val > limit { limit } else if val < -limit { -limit } else { val }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EthologyError {
    IndividualTableFull, InvalidIndividualIndex, DuplicateEntityId, UnknownEntityId,
    InvalidLodTier(u8), InvalidLimits, InvalidPostureId { posture_id: u16, max_posture_id: u16 },
    LocomotionOutOfBounds, ZeroValidHorizon, NonZeroCueReserved,
    CueRateViolation { elapsed_ms: u64, min_interval_ms: u32 }, CueRingFull,
}

#[inline]
const fn lerp_lane_q16(cur: i32, tgt: i32, step_ms: u32, total_ms: u32) -> i32 {
    // Intermediate i128 avoids overflow across the full i32::MIN..=i32::MAX span.
    let (c, t) = (cur as i128, tgt as i128);
    (c + ((t - c) * (step_ms as i128)) / (total_ms as i128)) as i32
}

/// Pure-integer `Q16.16` linear blend decoupled from neural inference ticks.
#[inline]
pub const fn interpolate_kinematic_60hz_q16(
    current: [i32; 4], target: [i32; 4], blend_step_ms: u32, total_blend_ms: u32,
) -> [i32; 4] {
    if total_blend_ms == 0 || blend_step_ms >= total_blend_ms { return target; }
    if blend_step_ms == 0 { return current; }
    [
        lerp_lane_q16(current[0], target[0], blend_step_ms, total_blend_ms),
        lerp_lane_q16(current[1], target[1], blend_step_ms, total_blend_ms),
        lerp_lane_q16(current[2], target[2], blend_step_ms, total_blend_ms),
        lerp_lane_q16(current[3], target[3], blend_step_ms, total_blend_ms),
    ]
}

/// Zero-heap scheduler sharing one read-only species `.p64` weight handle across up to
/// `MAX_INDIVIDUALS` cache-aligned `InstanceState64` slots and a fixed `CUE_RING` FIFO queue.
pub struct EthologyMobScheduler<const MAX_INDIVIDUALS: usize = 256, const CUE_RING: usize = 64> {
    species_cartridge_sha256: [u8; 32],
    limits: BiomechanicalLimits,
    individuals: [InstanceState64; MAX_INDIVIDUALS],
    last_cue_ms: [Option<u64>; MAX_INDIVIDUALS],
    blend_start_q16: [[i32; 4]; MAX_INDIVIDUALS],
    current_kinematic_q16: [[i32; 4]; MAX_INDIVIDUALS],
    target_kinematic_q16: [[i32; 4]; MAX_INDIVIDUALS],
    blend_elapsed_ms: [u32; MAX_INDIVIDUALS],
    blend_total_ms: [u32; MAX_INDIVIDUALS],
    active_count: usize,
    cue_ring: [ActiveCue64; CUE_RING],
    cue_head: usize,
    cue_tail: usize,
    cue_len: usize,
}

impl<const MAX_INDIVIDUALS: usize, const CUE_RING: usize>
    EthologyMobScheduler<MAX_INDIVIDUALS, CUE_RING>
{
    pub fn new(species_cartridge_sha256: [u8; 32], limits: BiomechanicalLimits) -> Result<Self, EthologyError> {
        if !limits.is_valid() { return Err(EthologyError::InvalidLimits); }
        Ok(Self {
            species_cartridge_sha256, limits,
            individuals: [InstanceState64::ZERO; MAX_INDIVIDUALS],
            last_cue_ms: [None; MAX_INDIVIDUALS],
            blend_start_q16: [[0; 4]; MAX_INDIVIDUALS],
            current_kinematic_q16: [[0; 4]; MAX_INDIVIDUALS],
            target_kinematic_q16: [[0; 4]; MAX_INDIVIDUALS],
            blend_elapsed_ms: [0; MAX_INDIVIDUALS],
            blend_total_ms: [0; MAX_INDIVIDUALS],
            active_count: 0, cue_ring: [ActiveCue64::ZERO; CUE_RING],
            cue_head: 0, cue_tail: 0, cue_len: 0,
        })
    }
    #[inline] pub const fn species_cartridge_sha256(&self) -> &[u8; 32] { &self.species_cartridge_sha256 }
    #[inline] pub const fn limits(&self) -> BiomechanicalLimits { self.limits }
    #[inline] pub const fn active_count(&self) -> usize { self.active_count }
    #[inline] pub const fn queued_cues(&self) -> usize { self.cue_len }
    #[inline] pub fn individual(&self, idx: usize) -> Option<&InstanceState64> {
        (idx < self.active_count).then(|| &self.individuals[idx])
    }
    #[inline] pub fn current_kinematic_q16(&self, idx: usize) -> Option<[i32; 4]> {
        (idx < self.active_count).then(|| self.current_kinematic_q16[idx])
    }
    #[inline] pub fn target_kinematic_q16(&self, idx: usize) -> Option<[i32; 4]> {
        (idx < self.active_count).then(|| self.target_kinematic_q16[idx])
    }
    pub fn find_individual(&self, entity_nquin_id: u64) -> Option<usize> {
        let mut i = 0;
        while i < self.active_count {
            if self.individuals[i].entity_nquin_id == entity_nquin_id { return Some(i); }
            i += 1;
        }
        None
    }
    pub fn spawn_individual(&mut self, state: InstanceState64) -> Result<usize, EthologyError> {
        if self.active_count >= MAX_INDIVIDUALS { return Err(EthologyError::IndividualTableFull); }
        if state.active_lod_tier > MAX_LOD_TIER { return Err(EthologyError::InvalidLodTier(state.active_lod_tier)); }
        if self.find_individual(state.entity_nquin_id).is_some() { return Err(EthologyError::DuplicateEntityId); }
        let idx = self.active_count;
        self.individuals[idx] = state;
        self.individuals[idx].kinematic_regime = state.kinematic_regime.min(self.limits.max_posture_id);
        self.active_count += 1;
        Ok(idx)
    }
    /// Returns `true` when an individual has no prior cue or reached the `0.1 Hz` refresh floor.
    pub fn needs_refresh_cue(&self, idx: usize, now_ms: u64) -> bool {
        if idx >= self.active_count { return false; }
        match self.last_cue_ms[idx] {
            None => true,
            Some(prev) => now_ms.saturating_sub(prev) >= CUE_MAX_INTERVAL_MS as u64,
        }
    }
    /// Admits an async cue obeying posture, `Q16.16` bounds, horizon, and `<= 0.5 Hz` rate.
    pub fn enqueue_async_cue(&mut self, cue: ActiveCue64, now_ms: u64) -> Result<(), EthologyError> {
        if cue.reserved != [0u8; 24] { return Err(EthologyError::NonZeroCueReserved); }
        if cue.valid_horizon_ms == 0 { return Err(EthologyError::ZeroValidHorizon); }
        if cue.target_posture_id > self.limits.max_posture_id {
            return Err(EthologyError::InvalidPostureId {
                posture_id: cue.target_posture_id, max_posture_id: self.limits.max_posture_id,
            });
        }
        self.limits.validate_vector(cue.locomotion_vector_q16)?;
        let idx = self.find_individual(cue.source_entity_id).ok_or(EthologyError::UnknownEntityId)?;
        if CUE_RING == 0 || self.cue_len >= CUE_RING { return Err(EthologyError::CueRingFull); }
        if let Some(prev_ms) = self.last_cue_ms[idx] {
            let elapsed_ms = now_ms.saturating_sub(prev_ms);
            if elapsed_ms < CUE_MIN_INTERVAL_MS as u64 {
                return Err(EthologyError::CueRateViolation { elapsed_ms, min_interval_ms: CUE_MIN_INTERVAL_MS });
            }
        }
        self.cue_ring[self.cue_tail] = cue;
        self.cue_tail = (self.cue_tail + 1) % CUE_RING;
        self.cue_len += 1;
        self.last_cue_ms[idx] = Some(now_ms);
        Ok(())
    }
    pub fn pop_cue(&mut self) -> Option<ActiveCue64> {
        if self.cue_len == 0 { return None; }
        let cue = self.cue_ring[self.cue_head];
        self.cue_head = (self.cue_head + 1) % CUE_RING;
        self.cue_len -= 1;
        Some(cue)
    }
    pub fn drain_next_cue_to_individual(&mut self) -> Option<usize> {
        let cue = self.pop_cue()?;
        let idx = self.find_individual(cue.source_entity_id)?;
        self.individuals[idx].kinematic_regime = cue.target_posture_id;
        self.blend_start_q16[idx] = self.current_kinematic_q16[idx];
        self.target_kinematic_q16[idx] = cue.locomotion_vector_q16;
        self.blend_elapsed_ms[idx] = 0;
        self.blend_total_ms[idx] = cue.valid_horizon_ms;
        Some(idx)
    }
    /// Transitions `LoD 3 <-> LoD 0`, preserving `recurrent_digest`, `vigilance_arousal_f16`,
    /// and biomechanical bounds.
    pub fn apply_lod_transition(&mut self, idx: usize, next_lod_tier: u8) -> Result<(), EthologyError> {
        if idx >= self.active_count { return Err(EthologyError::InvalidIndividualIndex); }
        if next_lod_tier > MAX_LOD_TIER { return Err(EthologyError::InvalidLodTier(next_lod_tier)); }
        let saved_digest = self.individuals[idx].recurrent_digest;
        let saved_vigilance = self.individuals[idx].vigilance_arousal_f16;
        self.individuals[idx].active_lod_tier = next_lod_tier;
        self.individuals[idx].kinematic_regime = self.individuals[idx].kinematic_regime.min(self.limits.max_posture_id);
        self.individuals[idx].recurrent_digest = saved_digest;
        self.individuals[idx].vigilance_arousal_f16 = saved_vigilance;
        self.blend_start_q16[idx] = self.limits.clamp_vector(self.blend_start_q16[idx]);
        self.current_kinematic_q16[idx] = self.limits.clamp_vector(self.current_kinematic_q16[idx]);
        self.target_kinematic_q16[idx] = self.limits.clamp_vector(self.target_kinematic_q16[idx]);
        Ok(())
    }
    /// Advances linear `Q16.16` kinematic blending for all active individuals by `dt_ms`.
    pub fn step_kinematics_60hz(&mut self, dt_ms: u32) {
        let mut i = 0;
        while i < self.active_count {
            let total = self.blend_total_ms[i];
            if total > 0 {
                let elapsed = self.blend_elapsed_ms[i].saturating_add(dt_ms).min(total);
                self.blend_elapsed_ms[i] = elapsed;
                let blended = interpolate_kinematic_60hz_q16(
                    self.blend_start_q16[i], self.target_kinematic_q16[i], elapsed, total,
                );
                self.current_kinematic_q16[i] = self.limits.clamp_vector(blended);
            }
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        f16_bits_to_q15, q15_to_f16_bits, q_hash, sign_p64_cartridge_manifest,
        verify_p64_cartridge_manifest, HostFamilyArch, NQuin, P64CartridgeManifestHeader,
        P64Error, P64ExecutionModality, P64PrimitiveOp, SymbolicBusFrame, SymbolicFrameKind,
        MATRYOSHKA_LOD0_NOMINAL_BYTES, MATRYOSHKA_LOD3_NOMINAL_BYTES, P64_MANIFEST_MAGIC,
        P64_MANIFEST_VERSION,
    };
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    fn sample_manifest(modality: P64ExecutionModality, arch: HostFamilyArch) -> P64CartridgeManifestHeader {
        let has_backbone = u8::from(modality == P64ExecutionModality::HostLoRaStack);
        let backbone_sha = if has_backbone == 1 { [0x5Au8; 32] } else { [0u8; 32] };
        P64CartridgeManifestHeader {
            magic: P64_MANIFEST_MAGIC, version: P64_MANIFEST_VERSION,
            modality: modality.as_u8(), host_arch: arch.as_u8(),
            has_host_backbone: has_backbone, active_param_tier: 3, flags: 0, reserved0: 0,
            cartridge_uri_qhash: q_hash("qualia://p64/macropus-rufus/v5"),
            cartridge_sha256: [0x11; 32], host_backbone_sha256: backbone_sha,
            matryoshka_lod_offsets: [
                MATRYOSHKA_LOD3_NOMINAL_BYTES, 48 * 1024 * 1024,
                128 * 1024 * 1024, MATRYOSHKA_LOD0_NOMINAL_BYTES,
            ],
            cbor_ld_knowledge_q42_sha256: [0x22; 32], shacl_n3_rules_q42_sha256: [0x33; 32],
            forge_energy_mwh: 420, issuer_pk_digest: [0; 32],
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
            let (signed, sig) = sign_p64_cartridge_manifest(sample_manifest(modality, arch), &sk, &vk).unwrap();
            let pin = signed.issuer_pk_digest;
            verify_p64_cartridge_manifest(&signed, &sig, &vk, &pin).unwrap();
            assert_eq!(verify_p64_cartridge_manifest(&signed, &sig, &other_vk, &pin), Err(P64Error::IssuerKeyMismatch));
            let mut tampered = signed; tampered.forge_energy_mwh += 1;
            assert_eq!(verify_p64_cartridge_manifest(&tampered, &sig, &vk, &pin), Err(P64Error::InvalidSignature));
            let mut bad_sig = sig; bad_sig[0] ^= 0x01;
            assert_eq!(verify_p64_cartridge_manifest(&signed, &bad_sig, &vk, &pin), Err(P64Error::InvalidSignature));
        }
        let mut m = sample_manifest(P64ExecutionModality::BehaviouralMicroModel, HostFamilyArch::QualiaMicroP64);
        m.host_backbone_sha256 = [0xAA; 32];
        assert_eq!(sign_p64_cartridge_manifest(m, &sk, &vk), Err(P64Error::UnexpectedHostBackboneDigest));
        m.has_host_backbone = 1; m.host_backbone_sha256 = [0; 32];
        assert_eq!(sign_p64_cartridge_manifest(m, &sk, &vk), Err(P64Error::HostBackboneRequired));
        let mut h = sample_manifest(P64ExecutionModality::HostLoRaStack, HostFamilyArch::Gemma4UnifiedMoe);
        h.has_host_backbone = 0; h.host_backbone_sha256 = [0; 32];
        assert_eq!(sign_p64_cartridge_manifest(h, &sk, &vk), Err(P64Error::HostBackboneRequired));
        let mut b = sample_manifest(P64ExecutionModality::StandaloneOntology, HostFamilyArch::QualiaMicroP64);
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
    fn mob_256_individuals_cadence_lod_continuity_and_60hz_blend() {
        let limits = BiomechanicalLimits {
            max_posture_id: 7, max_speed_q16: 131_072, max_turn_q16: 65_536, max_accel_q16: 32_768,
        };
        let mut mob = EthologyMobScheduler::<256, 64>::new([0x88; 32], limits).unwrap();
        assert_eq!(mob.species_cartridge_sha256(), &[0x88; 32]);
        for id in 0u64..256 {
            let st = InstanceState64 {
                entity_nquin_id: id + 1, kinematic_regime: (id % 4) as u16, active_lod_tier: 3,
                state_flags: 1, vigilance_arousal_f16: [q15_to_f16_bits(16_384), 0, 0, 0],
                physiological_state_f16: [0; 6], recurrent_digest: [id as u8; 32],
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
        assert_eq!(mob.enqueue_async_cue(ActiveCue64 { reserved: [1; 24], ..cue }, 1_000), Err(EthologyError::NonZeroCueReserved));

        mob.enqueue_async_cue(cue, 1_000).unwrap();
        assert_eq!(mob.enqueue_async_cue(cue, 2_500),
            Err(EthologyError::CueRateViolation { elapsed_ms: 1_500, min_interval_ms: CUE_MIN_INTERVAL_MS }));
        assert!(!mob.needs_refresh_cue(0, 10_999) && mob.needs_refresh_cue(0, 11_000));
        assert_eq!(mob.drain_next_cue_to_individual(), Some(0));
        mob.enqueue_async_cue(cue, 3_000).unwrap(); // exact 2,000 ms (0.5 Hz) boundary allowed
        assert_eq!(mob.queued_cues(), 1);
        for _ in 0..125 { mob.step_kinematics_60hz(KINEMATIC_TICK_MS); } // 125 * 16 ms == 2,000 ms
        assert_eq!(mob.current_kinematic_q16(0).unwrap(), [32_768, 0, 8_192, 4_096]);
        let (d0, v0) = (mob.individual(0).unwrap().recurrent_digest, mob.individual(0).unwrap().vigilance_arousal_f16);
        mob.apply_lod_transition(0, 0).unwrap();
        mob.apply_lod_transition(0, 3).unwrap();
        assert_eq!((mob.individual(0).unwrap().recurrent_digest, mob.individual(0).unwrap().vigilance_arousal_f16), (d0, v0));
        assert_eq!(mob.apply_lod_transition(0, 4), Err(EthologyError::InvalidLodTier(4)));
        assert_eq!(interpolate_kinematic_60hz_q16([i32::MIN, 0, 0, 0], [i32::MAX, 100, -100, 16], 1, 2), [-1, 50, -50, 8]);

        let mut tiny = EthologyMobScheduler::<2, 1>::new([0x12; 32], limits).unwrap();
        tiny.spawn_individual(InstanceState64 { entity_nquin_id: 7, ..InstanceState64::ZERO }).unwrap();
        assert_eq!(tiny.spawn_individual(InstanceState64 { entity_nquin_id: 7, ..InstanceState64::ZERO }), Err(EthologyError::DuplicateEntityId));
        tiny.spawn_individual(InstanceState64 { entity_nquin_id: 8, ..InstanceState64::ZERO }).unwrap();
        tiny.enqueue_async_cue(ActiveCue64 { source_entity_id: 7, ..cue }, 0).unwrap();
        assert_eq!(tiny.enqueue_async_cue(ActiveCue64 { source_entity_id: 8, ..cue }, 0), Err(EthologyError::CueRingFull));
    }
}
