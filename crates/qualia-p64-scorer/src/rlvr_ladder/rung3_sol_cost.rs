// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Rung 3 (μs-scale, static): Anvil-attested speed-of-light hardware cost model estimating
//! VGPR pressure / wave occupancy, SLM bank conflicts, 32–64 KB L1 I-cache thrashing, and
//! memory-stall ratios with zero GPU dispatch.

use super::{clamp_unit_f32, RungId, RungVerdict};

pub const PEN_SOL_INVALID_COUNTERS: u32 = 1 << 16;
pub const PEN_SOL_SLM_OVERFLOW: u32 = 1 << 17;
pub const PEN_SOL_VGPR_SPILL_CAP: u32 = 1 << 18;
pub const PEN_SOL_ICACHE_OVERFLOW: u32 = 1 << 19;

pub const DIAG_SOL_INVALID_COUNTERS: u32 = 0x3001;
pub const DIAG_SOL_SLM_OVERFLOW: u32 = 0x3002;
pub const DIAG_SOL_VGPR_SPILL_CAP: u32 = 0x3003;
pub const DIAG_SOL_ICACHE_OVERFLOW: u32 = 0x3004;

/// Static Anvil hardware envelope used to score kernel cost without GPU execution.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct AnvilCostProfile {
    pub vgprs_per_simd: u32,
    pub wave_size: u32,
    pub vgpr_alloc_granularity: u32,
    pub optimal_vgprs_per_thread: u32,
    pub max_waves_per_simd: u32,
    pub slm_banks: u32,
    pub slm_capacity_bytes: u32,
    /// Soft L1 instruction cache ceiling (typically 32 KB).
    pub icache_soft_bytes: u32,
    /// Critical L1 instruction cache ceiling (typically 64 KB).
    pub icache_critical_bytes: u32,
    /// Absolute fail-closed instruction footprint ceiling.
    pub icache_hard_fail_bytes: u32,
    /// Absolute fail-closed VGPR scratch spill ceiling in bytes per thread.
    pub max_vgpr_spill_bytes: u32,
}

impl AnvilCostProfile {
    /// RDNA-class baseline: 32-lane waves, 32 KiB SLM budget, 32–64 KiB L1 I-cache window.
    pub const fn rdna_default() -> Self {
        Self {
            vgprs_per_simd: 8_192,
            wave_size: 32,
            vgpr_alloc_granularity: 8,
            optimal_vgprs_per_thread: 40,
            max_waves_per_simd: 8,
            slm_banks: 32,
            slm_capacity_bytes: 32 * 1024,
            icache_soft_bytes: 32 * 1024,
            icache_critical_bytes: 64 * 1024,
            icache_hard_fail_bytes: 256 * 1024,
            max_vgpr_spill_bytes: 1_024,
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.vgprs_per_simd > 0
            && self.wave_size > 0
            && self.vgpr_alloc_granularity > 0
            && self.max_waves_per_simd > 0
            && self.slm_banks > 0
            && self.slm_capacity_bytes > 0
            && self.icache_soft_bytes > 0
            && self.icache_soft_bytes <= self.icache_critical_bytes
            && self.icache_critical_bytes <= self.icache_hard_fail_bytes
    }
}

/// Static compiler-emitted hardware cost counters for a candidate kernel.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct StaticCostCounters {
    pub estimated_vgprs: u32,
    pub vgpr_spill_bytes: u32,
    pub slm_bytes_used: u32,
    pub slm_bank_conflicts: u32,
    pub slm_accesses: u32,
    pub instruction_bytes: u32,
    pub global_mem_ops: u32,
    pub alu_ops: u32,
    pub uses_f16_packed: bool,
    pub subroutine_preserved: bool,
}

/// Detailed speed-of-light breakdown produced by [`evaluate_rung3_detailed`].
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SolCostBreakdown {
    pub verdict: RungVerdict,
    pub estimated_waves_per_simd: u32,
    pub occupancy_ratio: f32,
    pub vgpr_spill_penalty: f32,
    pub slm_conflict_score: f32,
    pub icache_penalty: f32,
    pub memory_stall_score: f32,
}

#[inline]
fn align_up_u32(val: u32, align: u32) -> u32 {
    if align <= 1 {
        return val;
    }
    let rem = val % align;
    if rem == 0 {
        val
    } else {
        val.saturating_add(align - rem)
    }
}

/// Evaluates Rung 3 speed-of-light cost and returns the full breakdown alongside the verdict.
pub fn evaluate_rung3_detailed(
    profile: &AnvilCostProfile,
    counters: &StaticCostCounters,
) -> SolCostBreakdown {
    let mut penalty_bits = 0u32;
    let mut first_diag = 0u32;
    let mut record = |bit: u32, diag: u32| {
        penalty_bits |= bit;
        if first_diag == 0 {
            first_diag = diag;
        }
    };

    if !profile.is_valid()
        || counters.estimated_vgprs == 0
        || (counters.alu_ops == 0 && counters.global_mem_ops == 0)
        || counters.slm_bank_conflicts > counters.slm_accesses
    {
        record(PEN_SOL_INVALID_COUNTERS, DIAG_SOL_INVALID_COUNTERS);
    }
    if counters.slm_bytes_used > profile.slm_capacity_bytes {
        record(PEN_SOL_SLM_OVERFLOW, DIAG_SOL_SLM_OVERFLOW);
    }
    if counters.vgpr_spill_bytes > profile.max_vgpr_spill_bytes {
        record(PEN_SOL_VGPR_SPILL_CAP, DIAG_SOL_VGPR_SPILL_CAP);
    }
    if counters.instruction_bytes > profile.icache_hard_fail_bytes {
        record(PEN_SOL_ICACHE_OVERFLOW, DIAG_SOL_ICACHE_OVERFLOW);
    }

    if penalty_bits != 0 {
        return SolCostBreakdown {
            verdict: RungVerdict::fail(RungId::Rung3SolCost, penalty_bits, first_diag, 0),
            estimated_waves_per_simd: 0,
            occupancy_ratio: 0.0,
            vgpr_spill_penalty: 1.0,
            slm_conflict_score: 1.0,
            icache_penalty: 1.0,
            memory_stall_score: 1.0,
        };
    }

    let aligned_vgprs = align_up_u32(counters.estimated_vgprs, profile.vgpr_alloc_granularity);
    let vgprs_per_wave = (aligned_vgprs as u64).saturating_mul(profile.wave_size as u64);
    let vgpr_waves = (profile.vgprs_per_simd as u64)
        .checked_div(vgprs_per_wave)
        .map_or(profile.max_waves_per_simd, |v| v as u32);
    let clamped_waves = vgpr_waves.clamp(1, profile.max_waves_per_simd);
    let occupancy_ratio = (clamped_waves as f32) / (profile.max_waves_per_simd as f32);

    // Smooth monotonic register pressure term breaks ties between equal-wave counts.
    let excess_vgprs = counters
        .estimated_vgprs
        .saturating_sub(profile.optimal_vgprs_per_thread) as f64;
    let pressure_term = excess_vgprs / (excess_vgprs + 64.0);
    let spill_ratio = (counters.vgpr_spill_bytes as f64) / ((counters.vgpr_spill_bytes as f64) + 32.0);
    let vgpr_spill_penalty = (0.75 * spill_ratio + 0.25 * pressure_term).clamp(0.0, 1.0) as f32;

    let slm_conflict_score = if counters.slm_accesses == 0 {
        0.0
    } else {
        let ratio = (counters.slm_bank_conflicts as f64) / (counters.slm_accesses as f64);
        ratio.clamp(0.0, 1.0) as f32
    };

    // Monotonic L1 I-cache penalty: zero <= 32 KB, gentle ramp 32..=64 KB, steep above 64 KB.
    let ib = counters.instruction_bytes as f64;
    let soft = profile.icache_soft_bytes as f64;
    let crit = profile.icache_critical_bytes as f64;
    let icache_penalty_f64 = if ib <= soft {
        0.0
    } else if ib <= crit {
        let span = (crit - soft).max(1.0);
        0.35 * ((ib - soft) / span)
    } else {
        let over = ib - crit;
        (0.35 + 0.65 * (over / (over + crit))).min(1.0)
    };
    let effective_icache_penalty = if counters.subroutine_preserved {
        icache_penalty_f64 * 0.90
    } else {
        icache_penalty_f64
    };
    let icache_penalty = effective_icache_penalty as f32;

    let total_ops = (counters.alu_ops as f64) + (counters.global_mem_ops as f64);
    let memory_stall_score = ((counters.global_mem_ops as f64) / total_ops).clamp(0.0, 1.0) as f32;

    // Combine normalized speed-of-light factors monotonically into (0.0, 1.0].
    let raw = 0.30 * (occupancy_ratio as f64)
        + 0.25 * (1.0 - vgpr_spill_penalty as f64)
        + 0.15 * (1.0 - slm_conflict_score as f64)
        + 0.20 * (1.0 - effective_icache_penalty)
        + 0.10 * (1.0 - memory_stall_score as f64);
    let bonus = if counters.uses_f16_packed { 0.02 } else { 0.0 };
    let score = clamp_unit_f32(((raw + bonus).max(0.001)) as f32);

    SolCostBreakdown {
        verdict: RungVerdict::pass(RungId::Rung3SolCost, score, 0),
        estimated_waves_per_simd: clamped_waves,
        occupancy_ratio,
        vgpr_spill_penalty,
        slm_conflict_score,
        icache_penalty,
        memory_stall_score,
    }
}

/// Executes deterministic μs-scale Rung 3 static speed-of-light scoring.
#[inline]
pub fn evaluate_rung3(profile: &AnvilCostProfile, counters: &StaticCostCounters) -> RungVerdict {
    evaluate_rung3_detailed(profile, counters).verdict
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_counters() -> StaticCostCounters {
        StaticCostCounters {
            estimated_vgprs: 40,
            vgpr_spill_bytes: 0,
            slm_bytes_used: 4 * 1024,
            slm_bank_conflicts: 0,
            slm_accesses: 64,
            instruction_bytes: 16 * 1024,
            global_mem_ops: 8,
            alu_ops: 128,
            uses_f16_packed: true,
            subroutine_preserved: true,
        }
    }

    #[test]
    fn rung3_occupancy_and_monotonic_penalties() {
        let profile = AnvilCostProfile::rdna_default();
        let b40 = evaluate_rung3_detailed(&profile, &base_counters());
        assert!(b40.verdict.passed && b40.estimated_waves_per_simd == 6);

        let b96 = evaluate_rung3_detailed(&profile, &StaticCostCounters { estimated_vgprs: 96, ..base_counters() });
        assert!(b96.verdict.passed && b96.estimated_waves_per_simd == 2 && b40.verdict.score > b96.verdict.score);

        // I-cache thrash monotonicity across 16 KB -> 48 KB -> 64 KB -> 96 KB -> 128 KB.
        let mut prev_ic = f32::INFINITY;
        for ib in [16 * 1024, 48 * 1024, 64 * 1024, 96 * 1024, 128 * 1024] {
            let cur = evaluate_rung3(&profile, &StaticCostCounters { instruction_bytes: ib, ..base_counters() });
            assert!(cur.passed && cur.score < prev_ic, "icache monotonicity broke at {ib}");
            prev_ic = cur.score;
        }

        // Subroutine preservation strictly improves oversized I-cache score.
        let inlined = evaluate_rung3(&profile, &StaticCostCounters { instruction_bytes: 96 * 1024, subroutine_preserved: false, ..base_counters() });
        let preserved = evaluate_rung3(&profile, &StaticCostCounters { instruction_bytes: 96 * 1024, subroutine_preserved: true, ..base_counters() });
        assert!(preserved.score > inlined.score);

        // VGPR spill monotonicity.
        let mut prev_sp = f32::INFINITY;
        for sp in [0, 16, 128, 512] {
            let cur = evaluate_rung3(&profile, &StaticCostCounters { vgpr_spill_bytes: sp, ..base_counters() });
            assert!(cur.passed && cur.score < prev_sp);
            prev_sp = cur.score;
        }

        // SLM bank-conflict and memory-stall monotonicity.
        let s_clean = evaluate_rung3(&profile, &base_counters()).score;
        let s_conflict = evaluate_rung3(&profile, &StaticCostCounters { slm_bank_conflicts: 32, ..base_counters() }).score;
        let s_mem = evaluate_rung3(&profile, &StaticCostCounters { global_mem_ops: 128, ..base_counters() }).score;
        assert!(s_clean > s_conflict && s_clean > s_mem);

        // Hard fail-closed bounds.
        assert_eq!(evaluate_rung3(&profile, &StaticCostCounters { slm_bytes_used: 40 * 1024, ..base_counters() }).diagnostic_code, DIAG_SOL_SLM_OVERFLOW);
        assert_eq!(evaluate_rung3(&profile, &StaticCostCounters { vgpr_spill_bytes: 2048, ..base_counters() }).diagnostic_code, DIAG_SOL_VGPR_SPILL_CAP);
        assert_eq!(evaluate_rung3(&profile, &StaticCostCounters { instruction_bytes: 512 * 1024, ..base_counters() }).diagnostic_code, DIAG_SOL_ICACHE_OVERFLOW);
        assert_eq!(evaluate_rung3(&profile, &StaticCostCounters { estimated_vgprs: 0, ..base_counters() }).diagnostic_code, DIAG_SOL_INVALID_COUNTERS);
    }
}
