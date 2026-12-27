// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Shared-weight ethology mob scheduler enforcing `0.1–0.5 Hz` async cues, Euclidean + delta
//! biomechanical limits, cue horizon/expiry, LoD prefetch readiness, and drift-free `60 Hz`
//! rational-remainder `Q16.16` kinematic blending.

use crate::{ActiveCue64, InstanceState64};

/// Minimum interval (`0.5 Hz` ceiling) and maximum interval (`0.1 Hz` refresh floor).
pub const CUE_MIN_INTERVAL_MS: u32 = 2_000;
pub const CUE_MAX_INTERVAL_MS: u32 = 10_000;
/// Maximum allowed validity horizon for an async cue (`30_000 ms`).
pub const MAX_CUE_VALID_HORIZON_MS: u32 = 30_000;
/// Nominal integer `60 Hz` kinematic tick duration in ms and highest Matryoshka LoD index (`0..=3`).
pub const KINEMATIC_TICK_MS: u32 = 16;
pub const MAX_LOD_TIER: u8 = 3;
/// Exact rational `60 Hz` frame period: `1_000_000 / 60 = 16_666 + 40/60` microseconds.
pub const FRAME_PERIOD_60HZ_BASE_US: u64 = 16_666;
pub const FRAME_PERIOD_60HZ_REM_NUM: u32 = 40;
pub const FRAME_PERIOD_60HZ_DEN: u32 = 60;

/// Integer rational remainder-carrying `60 Hz` clock (`60` ticks == exactly `1_000_000 us`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct Rational60HzClock {
    elapsed_us: u64,
    rem_num: u32,
    tick_count: u64,
}

impl Rational60HzClock {
    #[inline]
    pub const fn new() -> Self {
        Self { elapsed_us: 0, rem_num: 0, tick_count: 0 }
    }
    #[inline]
    pub const fn elapsed_us(self) -> u64 { self.elapsed_us }
    #[inline]
    pub const fn tick_count(self) -> u64 { self.tick_count }
    #[inline]
    pub const fn remainder_num(self) -> u32 { self.rem_num }

    /// Advances exactly one `1/60 s` tick and returns the tick duration (`16_666` or `16_667 us`).
    #[inline]
    pub fn next_tick_us(&mut self) -> u64 {
        let mut dt_us = FRAME_PERIOD_60HZ_BASE_US;
        self.rem_num += FRAME_PERIOD_60HZ_REM_NUM;
        if self.rem_num >= FRAME_PERIOD_60HZ_DEN {
            self.rem_num -= FRAME_PERIOD_60HZ_DEN;
            dt_us += 1;
        }
        self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
        self.tick_count = self.tick_count.saturating_add(1);
        dt_us
    }

    /// Advances the clock monotonically to at least `target_us` (O(1) per whole second).
    pub fn advance_to_us(&mut self, target_us: u64) {
        if target_us <= self.elapsed_us { return; }
        let full_secs = (target_us - self.elapsed_us) / 1_000_000;
        self.elapsed_us = self.elapsed_us.saturating_add(full_secs.saturating_mul(1_000_000));
        self.tick_count = self.tick_count.saturating_add(full_secs.saturating_mul(FRAME_PERIOD_60HZ_DEN as u64));
        while self.elapsed_us < target_us && self.elapsed_us < u64::MAX {
            self.next_tick_us();
        }
    }
}

/// Pure-integer floor square root over `u128`.
#[inline]
pub const fn isqrt_u128(n: u128) -> u128 {
    if n < 2 { return n; }
    let mut bit = 1u128 << ((127 - n.leading_zeros()) & !1);
    let mut rem = n;
    let mut res = 0u128;
    while bit != 0 {
        if rem >= res + bit {
            rem -= res + bit;
            res = (res >> 1) + bit;
        } else {
            res >>= 1;
        }
        bit >>= 2;
    }
    res
}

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

    /// Validates `[vx, vy, turn_rate, accel]` enforcing Euclidean horizontal speed
    /// (`vx^2 + vy^2 <= max_speed^2`) and scalar bounds without overflow on `i32::MIN`.
    #[inline]
    pub const fn validate_vector(self, v: [i32; 4]) -> Result<(), EthologyError> {
        if !self.is_valid() { return Err(EthologyError::InvalidLimits); }
        let (ms, mt, ma) = (self.max_speed_q16 as u32, self.max_turn_q16 as u32, self.max_accel_q16 as u32);
        if v[2].unsigned_abs() > mt || v[3].unsigned_abs() > ma {
            return Err(EthologyError::LocomotionOutOfBounds);
        }
        let vx = v[0].unsigned_abs() as u128;
        let vy = v[1].unsigned_abs() as u128;
        let ms128 = ms as u128;
        if vx * vx + vy * vy > ms128 * ms128 {
            return Err(EthologyError::LocomotionOutOfBounds);
        }
        Ok(())
    }

    /// Enforces horizontal acceleration and turn-rate/accel delta bounds across `dt_ms`.
    #[inline]
    pub const fn validate_step_delta(
        self,
        prev: [i32; 4],
        next: [i32; 4],
        dt_ms: u32,
    ) -> Result<(), EthologyError> {
        if !self.is_valid() { return Err(EthologyError::InvalidLimits); }
        if dt_ms == 0 { return Err(EthologyError::ZeroValidHorizon); }
        let dvx = (next[0] as i128 - prev[0] as i128).unsigned_abs();
        let dvy = (next[1] as i128 - prev[1] as i128).unsigned_abs();
        let dturn = (next[2] as i128 - prev[2] as i128).unsigned_abs();
        let daccel = (next[3] as i128 - prev[3] as i128).unsigned_abs();
        let dt = dt_ms as u128;
        let ma = self.max_accel_q16 as u128;
        let mt = self.max_turn_q16 as u128;
        let dv_sq = match (dvx.checked_mul(dvx), dvy.checked_mul(dvy)) {
            (Some(a), Some(b)) => match a.checked_add(b) { Some(s) => s, None => return Err(EthologyError::DeltaOutOfBounds) },
            _ => return Err(EthologyError::DeltaOutOfBounds),
        };
        let ma_dt = match ma.checked_mul(dt) { Some(v) => v, None => return Err(EthologyError::DeltaOutOfBounds) };
        let lhs = match dv_sq.checked_mul(1_000_000) { Some(v) => v, None => return Err(EthologyError::DeltaOutOfBounds) };
        let rhs = match ma_dt.checked_mul(ma_dt) { Some(v) => v, None => return Err(EthologyError::DeltaOutOfBounds) };
        if lhs > rhs { return Err(EthologyError::DeltaOutOfBounds); }
        let turn_lhs = match dturn.checked_mul(1_000) { Some(v) => v, None => return Err(EthologyError::DeltaOutOfBounds) };
        let turn_rhs = match mt.checked_mul(dt) { Some(v) => v, None => return Err(EthologyError::DeltaOutOfBounds) };
        let acc_lhs = match daccel.checked_mul(1_000) { Some(v) => v, None => return Err(EthologyError::DeltaOutOfBounds) };
        if turn_lhs > turn_rhs || acc_lhs > ma_dt { return Err(EthologyError::DeltaOutOfBounds); }
        Ok(())
    }

    #[inline]
    pub const fn clamp_vector(self, v: [i32; 4]) -> [i32; 4] {
        let mut vx = clamp_sym(v[0], self.max_speed_q16);
        let mut vy = clamp_sym(v[1], self.max_speed_q16);
        if self.max_speed_q16 > 0 {
            let ms = self.max_speed_q16 as u128;
            let mag_sq = (vx.unsigned_abs() as u128) * (vx.unsigned_abs() as u128)
                + (vy.unsigned_abs() as u128) * (vy.unsigned_abs() as u128);
            if mag_sq > ms * ms {
                let mag = isqrt_u128(mag_sq);
                let denom = if mag == 0 { 1 } else { mag + 1 };
                vx = ((vx as i128 * ms as i128) / denom as i128) as i32;
                vy = ((vy as i128 * ms as i128) / denom as i128) as i32;
            }
        }
        [vx, vy, clamp_sym(v[2], self.max_turn_q16), clamp_sym(v[3], self.max_accel_q16)]
    }
}

#[inline]
const fn clamp_sym(val: i32, limit: i32) -> i32 {
    if limit <= 0 { 0 } else if val > limit { limit } else if val < -limit { -limit } else { val }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EthologyError {
    IndividualTableFull, InvalidIndividualIndex, InvalidEntityId, InvalidF16State, DuplicateEntityId,
    UnknownEntityId, InvalidLodTier(u8), InvalidLimits,
    InvalidPostureId { posture_id: u16, max_posture_id: u16 },
    LocomotionOutOfBounds, DeltaOutOfBounds, ZeroValidHorizon,
    ValidHorizonExceeded { horizon_ms: u32, max_horizon_ms: u32 },
    CueExpired { now_ms: u64, expires_ms: u64 },
    LodNotPrefetched { individual_idx: usize, requested_lod: u8, prefetched_lod: u8 },
    NonZeroCueReserved,
    CueRateViolation { elapsed_ms: u64, min_interval_ms: u32 }, CueRingFull,
    ClockRegression { now_ms: u64, last_clock_ms: u64 },
}

#[inline]
const fn is_f16_nan_or_inf(bits: u16) -> bool { (bits & 0x7C00) == 0x7C00 }

#[inline]
const fn lerp_lane_q16_u64(cur: i32, tgt: i32, step: u64, total: u64) -> i32 {
    let (c, t) = (cur as i128, tgt as i128);
    (c + ((t - c) * (step as i128)) / (total as i128)) as i32
}

/// Pure-integer `Q16.16` linear blend (microsecond resolution) decoupled from neural ticks.
#[inline]
pub const fn interpolate_kinematic_60hz_us_q16(
    current: [i32; 4], target: [i32; 4], blend_step_us: u64, total_blend_us: u64,
) -> [i32; 4] {
    if total_blend_us == 0 || blend_step_us >= total_blend_us { return target; }
    if blend_step_us == 0 { return current; }
    [
        lerp_lane_q16_u64(current[0], target[0], blend_step_us, total_blend_us),
        lerp_lane_q16_u64(current[1], target[1], blend_step_us, total_blend_us),
        lerp_lane_q16_u64(current[2], target[2], blend_step_us, total_blend_us),
        lerp_lane_q16_u64(current[3], target[3], blend_step_us, total_blend_us),
    ]
}

/// Pure-integer `Q16.16` linear blend (millisecond resolution) decoupled from neural ticks.
#[inline]
pub const fn interpolate_kinematic_60hz_q16(
    current: [i32; 4], target: [i32; 4], blend_step_ms: u32, total_blend_ms: u32,
) -> [i32; 4] {
    interpolate_kinematic_60hz_us_q16(current, target, blend_step_ms as u64, total_blend_ms as u64)
}

/// Zero-heap scheduler sharing one read-only species `.p64` weight handle across up to
/// `MAX_INDIVIDUALS` cache-aligned `InstanceState64` slots and a fixed `CUE_RING` FIFO queue.
pub struct EthologyMobScheduler<const MAX_INDIVIDUALS: usize = 256, const CUE_RING: usize = 64> {
    species_cartridge_sha256: [u8; 32],
    limits: BiomechanicalLimits,
    individuals: [InstanceState64; MAX_INDIVIDUALS],
    prefetched_lod_tier: [u8; MAX_INDIVIDUALS],
    last_cue_ms: [Option<u64>; MAX_INDIVIDUALS],
    blend_start_q16: [[i32; 4]; MAX_INDIVIDUALS],
    current_kinematic_q16: [[i32; 4]; MAX_INDIVIDUALS],
    target_kinematic_q16: [[i32; 4]; MAX_INDIVIDUALS],
    blend_elapsed_us: [u64; MAX_INDIVIDUALS],
    blend_total_us: [u64; MAX_INDIVIDUALS],
    active_count: usize,
    cue_ring: [ActiveCue64; CUE_RING],
    cue_issued_ms: [u64; CUE_RING],
    cue_head: usize,
    cue_tail: usize,
    cue_len: usize,
    clock: Rational60HzClock,
    sim_clock_ms: u64, sim_clock_rem_us: u32, last_global_clock_ms: u64,
}

impl<const MAX_INDIVIDUALS: usize, const CUE_RING: usize>
    EthologyMobScheduler<MAX_INDIVIDUALS, CUE_RING>
{
    pub fn new(species_cartridge_sha256: [u8; 32], limits: BiomechanicalLimits) -> Result<Self, EthologyError> {
        if !limits.is_valid() { return Err(EthologyError::InvalidLimits); }
        Ok(Self {
            species_cartridge_sha256, limits,
            individuals: [InstanceState64::ZERO; MAX_INDIVIDUALS],
            prefetched_lod_tier: [MAX_LOD_TIER; MAX_INDIVIDUALS],
            last_cue_ms: [None; MAX_INDIVIDUALS],
            blend_start_q16: [[0; 4]; MAX_INDIVIDUALS],
            current_kinematic_q16: [[0; 4]; MAX_INDIVIDUALS],
            target_kinematic_q16: [[0; 4]; MAX_INDIVIDUALS],
            blend_elapsed_us: [0; MAX_INDIVIDUALS],
            blend_total_us: [0; MAX_INDIVIDUALS],
            active_count: 0,
            cue_ring: [ActiveCue64::ZERO; CUE_RING],
            cue_issued_ms: [0; CUE_RING],
            cue_head: 0, cue_tail: 0, cue_len: 0,
            clock: Rational60HzClock::new(),
            sim_clock_ms: 0, sim_clock_rem_us: 0, last_global_clock_ms: 0,
        })
    }
    #[inline] pub const fn species_cartridge_sha256(&self) -> &[u8; 32] { &self.species_cartridge_sha256 }
    #[inline] pub const fn limits(&self) -> BiomechanicalLimits { self.limits }
    #[inline] pub const fn active_count(&self) -> usize { self.active_count }
    #[inline] pub const fn queued_cues(&self) -> usize { self.cue_len }
    #[inline] pub const fn clock(&self) -> Rational60HzClock { self.clock }
    #[inline] pub const fn sim_clock_ms(&self) -> u64 { self.sim_clock_ms }
    #[inline] pub const fn last_global_clock_ms(&self) -> u64 { self.last_global_clock_ms }
    #[inline] pub fn individual(&self, idx: usize) -> Option<&InstanceState64> {
        (idx < self.active_count).then(|| &self.individuals[idx])
    }
    #[inline] pub fn prefetched_lod_tier(&self, idx: usize) -> Option<u8> {
        (idx < self.active_count).then(|| self.prefetched_lod_tier[idx])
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
        if state.entity_nquin_id == 0 { return Err(EthologyError::InvalidEntityId); }
        if state.vigilance_arousal_f16.iter().chain(state.physiological_state_f16.iter()).any(|&b| is_f16_nan_or_inf(b)) {
            return Err(EthologyError::InvalidF16State);
        }
        if state.active_lod_tier > MAX_LOD_TIER { return Err(EthologyError::InvalidLodTier(state.active_lod_tier)); }
        if state.kinematic_regime > self.limits.max_posture_id {
            return Err(EthologyError::InvalidPostureId {
                posture_id: state.kinematic_regime, max_posture_id: self.limits.max_posture_id,
            });
        }
        if self.find_individual(state.entity_nquin_id).is_some() { return Err(EthologyError::DuplicateEntityId); }
        let idx = self.active_count;
        self.individuals[idx] = state;
        self.prefetched_lod_tier[idx] = state.active_lod_tier;
        self.active_count += 1;
        Ok(idx)
    }

    pub fn needs_refresh_cue(&self, idx: usize, now_ms: u64) -> bool {
        if idx >= self.active_count { return false; }
        match self.last_cue_ms[idx] {
            None => true,
            Some(prev) => now_ms.saturating_sub(prev) >= CUE_MAX_INTERVAL_MS as u64,
        }
    }

    fn validate_cue_envelope(&self, cue: &ActiveCue64) -> Result<(), EthologyError> {
        if cue.reserved != [0u8; 24] { return Err(EthologyError::NonZeroCueReserved); }
        if cue.valid_horizon_ms == 0 { return Err(EthologyError::ZeroValidHorizon); }
        if cue.valid_horizon_ms > MAX_CUE_VALID_HORIZON_MS {
            return Err(EthologyError::ValidHorizonExceeded {
                horizon_ms: cue.valid_horizon_ms, max_horizon_ms: MAX_CUE_VALID_HORIZON_MS,
            });
        }
        if cue.target_posture_id > self.limits.max_posture_id {
            return Err(EthologyError::InvalidPostureId {
                posture_id: cue.target_posture_id, max_posture_id: self.limits.max_posture_id,
            });
        }
        self.limits.validate_vector(cue.locomotion_vector_q16)
    }

    /// Admits an async cue obeying posture, Euclidean speed, accel/turn delta, horizon, monotonic clock, and `<= 0.5 Hz`.
    pub fn enqueue_async_cue(&mut self, cue: ActiveCue64, now_ms: u64) -> Result<(), EthologyError> {
        self.validate_cue_envelope(&cue)?;
        if now_ms < self.last_global_clock_ms {
            return Err(EthologyError::ClockRegression { now_ms, last_clock_ms: self.last_global_clock_ms });
        }
        let idx = self.find_individual(cue.source_entity_id).ok_or(EthologyError::UnknownEntityId)?;
        if CUE_RING == 0 || self.cue_len >= CUE_RING { return Err(EthologyError::CueRingFull); }
        if let Some(prev_ms) = self.last_cue_ms[idx] {
            let elapsed_ms = now_ms.saturating_sub(prev_ms);
            if elapsed_ms < CUE_MIN_INTERVAL_MS as u64 {
                return Err(EthologyError::CueRateViolation { elapsed_ms, min_interval_ms: CUE_MIN_INTERVAL_MS });
            }
        }
        let target_us = now_ms.saturating_mul(1_000);
        let cur_us = self.sim_clock_ms.saturating_mul(1_000).saturating_add(self.sim_clock_rem_us as u64);
        let dt_us = target_us.saturating_sub(cur_us);
        let projected_cur = if dt_us > 0 && self.blend_total_us[idx] > 0 {
            let elapsed = self.blend_elapsed_us[idx].saturating_add(dt_us).min(self.blend_total_us[idx]);
            self.limits.clamp_vector(interpolate_kinematic_60hz_us_q16(
                self.blend_start_q16[idx], self.target_kinematic_q16[idx], elapsed, self.blend_total_us[idx],
            ))
        } else { self.current_kinematic_q16[idx] };
        self.limits.validate_step_delta(projected_cur, cue.locomotion_vector_q16, cue.valid_horizon_ms)?;
        if dt_us > 0 { self.clock.advance_to_us(target_us); self.advance_blends_us(dt_us); }
        self.cue_ring[self.cue_tail] = cue;
        self.cue_issued_ms[self.cue_tail] = now_ms;
        self.cue_tail = (self.cue_tail + 1) % CUE_RING;
        self.cue_len += 1;
        self.last_cue_ms[idx] = Some(now_ms);
        self.last_global_clock_ms = now_ms;
        Ok(())
    }

    pub fn pop_cue_with_issued(&mut self) -> Option<(ActiveCue64, u64)> {
        if self.cue_len == 0 { return None; }
        let cue = self.cue_ring[self.cue_head];
        let issued_ms = self.cue_issued_ms[self.cue_head];
        self.cue_head = (self.cue_head + 1) % CUE_RING;
        self.cue_len -= 1;
        Some((cue, issued_ms))
    }

    pub fn pop_cue(&mut self) -> Option<ActiveCue64> {
        self.pop_cue_with_issued().map(|(c, _)| c)
    }

    /// Validates monotonic clock, expiry, remaining horizon, posture, and deltas.
    pub fn drain_next_cue_to_individual_at(&mut self, now_ms: u64) -> Result<Option<usize>, EthologyError> {
        if now_ms < self.last_global_clock_ms {
            return Err(EthologyError::ClockRegression { now_ms, last_clock_ms: self.last_global_clock_ms });
        }
        let Some((cue, issued_ms)) = self.pop_cue_with_issued() else { return Ok(None); };
        self.validate_cue_envelope(&cue)?;
        let expires_ms = issued_ms.saturating_add(cue.valid_horizon_ms as u64);
        if now_ms < issued_ms || now_ms >= expires_ms {
            return Err(EthologyError::CueExpired { now_ms, expires_ms });
        }
        let remaining_ms = (cue.valid_horizon_ms as u64).saturating_sub(now_ms.saturating_sub(issued_ms)) as u32;
        if remaining_ms == 0 { return Err(EthologyError::CueExpired { now_ms, expires_ms }); }
        let idx = self.find_individual(cue.source_entity_id).ok_or(EthologyError::UnknownEntityId)?;
        self.limits.validate_step_delta(self.current_kinematic_q16[idx], cue.locomotion_vector_q16, remaining_ms)?;
        self.individuals[idx].kinematic_regime = cue.target_posture_id;
        self.blend_start_q16[idx] = self.current_kinematic_q16[idx];
        self.target_kinematic_q16[idx] = cue.locomotion_vector_q16;
        self.blend_elapsed_us[idx] = 0; self.blend_total_us[idx] = (remaining_ms as u64) * 1_000;
        self.last_global_clock_ms = now_ms;
        Ok(Some(idx))
    }

    pub fn drain_next_cue_to_individual(&mut self) -> Result<Option<usize>, EthologyError> {
        self.drain_next_cue_to_individual_at(self.sim_clock_ms)
    }

    /// Marks `ready_lod_tier` (and coarser tiers) prefetched and resident for `idx`.
    pub fn mark_lod_prefetched(&mut self, idx: usize, ready_lod_tier: u8) -> Result<(), EthologyError> {
        if idx >= self.active_count { return Err(EthologyError::InvalidIndividualIndex); }
        if ready_lod_tier > MAX_LOD_TIER { return Err(EthologyError::InvalidLodTier(ready_lod_tier)); }
        self.prefetched_lod_tier[idx] = self.prefetched_lod_tier[idx].min(ready_lod_tier);
        Ok(())
    }

    /// Transitions `LoD 3 <-> LoD 0`, enforcing prefetch readiness on promotion and preserving
    /// `recurrent_digest`, `vigilance_arousal_f16`, and `physiological_state_f16`.
    pub fn apply_lod_transition(&mut self, idx: usize, next_lod_tier: u8) -> Result<(), EthologyError> {
        if idx >= self.active_count { return Err(EthologyError::InvalidIndividualIndex); }
        if next_lod_tier > MAX_LOD_TIER { return Err(EthologyError::InvalidLodTier(next_lod_tier)); }
        let cur_posture = self.individuals[idx].kinematic_regime;
        if cur_posture > self.limits.max_posture_id {
            return Err(EthologyError::InvalidPostureId {
                posture_id: cur_posture, max_posture_id: self.limits.max_posture_id,
            });
        }
        let cur_lod = self.individuals[idx].active_lod_tier;
        if next_lod_tier < cur_lod && next_lod_tier < self.prefetched_lod_tier[idx] {
            return Err(EthologyError::LodNotPrefetched {
                individual_idx: idx, requested_lod: next_lod_tier, prefetched_lod: self.prefetched_lod_tier[idx],
            });
        }
        let saved_digest = self.individuals[idx].recurrent_digest;
        let saved_vigilance = self.individuals[idx].vigilance_arousal_f16;
        let saved_phys = self.individuals[idx].physiological_state_f16;
        self.individuals[idx].active_lod_tier = next_lod_tier;
        self.prefetched_lod_tier[idx] = next_lod_tier;
        self.individuals[idx].recurrent_digest = saved_digest;
        self.individuals[idx].vigilance_arousal_f16 = saved_vigilance;
        self.individuals[idx].physiological_state_f16 = saved_phys;
        self.blend_start_q16[idx] = self.limits.clamp_vector(self.blend_start_q16[idx]);
        self.current_kinematic_q16[idx] = self.limits.clamp_vector(self.current_kinematic_q16[idx]);
        self.target_kinematic_q16[idx] = self.limits.clamp_vector(self.target_kinematic_q16[idx]);
        Ok(())
    }

    fn advance_blends_us(&mut self, dt_us: u64) {
        let total_rem = self.sim_clock_rem_us as u64 + dt_us;
        self.sim_clock_ms = self.sim_clock_ms.saturating_add(total_rem / 1_000);
        self.sim_clock_rem_us = (total_rem % 1_000) as u32;
        let mut i = 0;
        while i < self.active_count {
            let total = self.blend_total_us[i];
            if total > 0 {
                let elapsed = self.blend_elapsed_us[i].saturating_add(dt_us).min(total);
                self.blend_elapsed_us[i] = elapsed;
                let blended = interpolate_kinematic_60hz_us_q16(
                    self.blend_start_q16[i], self.target_kinematic_q16[i], elapsed, total,
                );
                self.current_kinematic_q16[i] = self.limits.clamp_vector(blended);
            }
            i += 1;
        }
    }

    /// Advances exactly one drift-free rational `1/60 s` tick (`16_666 us` + `40/60` remainder).
    pub fn step_kinematics_60hz_tick(&mut self) -> u64 {
        let dt_us = self.clock.next_tick_us();
        self.advance_blends_us(dt_us);
        dt_us
    }

    /// Advances linear `Q16.16` kinematic blending for all active individuals by `dt_ms`.
    pub fn step_kinematics_60hz(&mut self, dt_ms: u32) {
        self.advance_blends_us((dt_ms as u64) * 1_000);
    }
}
