// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Deterministic `#![no_std]` 4-Rung RLVR reward ladder for neuro-symbolic shader and kernel
//! synthesis with fail-fast short-circuiting and `GRPO`/`RLOO` policy-gradient adapters.

pub mod policy_hooks;
pub mod rung1_shacl;
pub mod rung2_uniformity;
pub mod rung3_sol_cost;
pub mod rung4_oracle;

pub use policy_hooks::{
    compute_grpo_advantages, compute_grpo_advantages_with_eps, compute_grpo_from_reports,
    compute_rloo_advantages, compute_rloo_from_reports, extract_rewards, GroupStats,
    PolicyAdapterError, DEFAULT_GRPO_EPS,
};
pub use rung1_shacl::{
    evaluate_rung1, CoordinateFrame, FluxSample, FrameBinding, MetadataPresence, ShaclArtifact,
    ShaclConfig, SiDimension, UnitCheck, UnitOp,
};
pub use rung2_uniformity::{
    evaluate_rung2, ArenaTypeKind, ArenaTypeSummary, BufferAccess, DerivativeOpKind,
    HmcIsolationSummary, UniformityArtifact, UniformityConfig, UniformityLevel, UniformityOp,
};
pub use rung3_sol_cost::{
    evaluate_rung3, evaluate_rung3_detailed, AnvilCostProfile, SolCostBreakdown,
    StaticCostCounters,
};
pub use rung4_oracle::{evaluate_rung4, OracleConfig, OracleEvaluation, ReciprocityPair};

const LADDER_DIGEST_DOMAIN: &[u8] = b"qualia-p64-scorer/rlvr-ladder/v1\0";

pub const DIAG_OK: u32 = 0;
pub const DIAG_SKIPPED_SHORT_CIRCUIT: u32 = 0xFFFF_0001;
pub const DIAG_INVALID_CONFIG: u32 = 0xFFFF_0002;
pub const DIAG_ORACLE_ABSENT_OPTIONAL: u32 = 0xFFFF_0003;

/// Identifier for one rung of the deterministic 4-rung RLVR verification ladder.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RungId {
    Rung1Shacl = 1,
    Rung2Uniformity = 2,
    Rung3SolCost = 3,
    Rung4Oracle = 4,
}

/// Structured outcome emitted by a single ladder rung.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct RungVerdict {
    pub rung: RungId,
    pub passed: bool,
    pub score: f32,
    pub penalty_bits: u32,
    pub diagnostic_code: u32,
    pub elapsed_ns: u64,
}

impl RungVerdict {
    #[inline]
    pub(crate) const fn skipped(rung: RungId) -> Self {
        Self {
            rung,
            passed: false,
            score: 0.0,
            penalty_bits: 0,
            diagnostic_code: DIAG_SKIPPED_SHORT_CIRCUIT,
            elapsed_ns: 0,
        }
    }

    #[inline]
    pub(crate) const fn pass(rung: RungId, score: f32, elapsed_ns: u64) -> Self {
        Self {
            rung,
            passed: true,
            score,
            penalty_bits: 0,
            diagnostic_code: DIAG_OK,
            elapsed_ns,
        }
    }

    #[inline]
    pub(crate) const fn fail(
        rung: RungId,
        penalty_bits: u32,
        diagnostic_code: u32,
        elapsed_ns: u64,
    ) -> Self {
        Self {
            rung,
            passed: false,
            score: 0.0,
            penalty_bits,
            diagnostic_code,
            elapsed_ns,
        }
    }
}

/// Configuration for the 4-rung deterministic RLVR reward ladder.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct RewardLadderConfig {
    pub shacl: ShaclConfig,
    pub uniformity: UniformityConfig,
    pub sol_cost: AnvilCostProfile,
    pub oracle: OracleConfig,
    pub require_oracle: bool,
    pub weights: [f32; 4],
    pub rung1_fail_penalty: f32,
    pub rung2_fail_penalty: f32,
    pub rung3_fail_penalty: f32,
    pub rung4_fail_penalty: f32,
}

impl Default for RewardLadderConfig {
    fn default() -> Self {
        Self {
            shacl: ShaclConfig::default(),
            uniformity: UniformityConfig::default(),
            sol_cost: AnvilCostProfile::rdna_default(),
            oracle: OracleConfig::default(),
            require_oracle: false,
            weights: [0.25, 0.25, 0.25, 0.25],
            rung1_fail_penalty: -1.0,
            rung2_fail_penalty: -0.5,
            rung3_fail_penalty: -0.25,
            rung4_fail_penalty: 0.0,
        }
    }
}

impl RewardLadderConfig {
    pub fn is_valid(&self) -> bool {
        let w_012 = (self.weights[0] as f64) + (self.weights[1] as f64) + (self.weights[2] as f64);
        let w_all = w_012 + (self.weights[3] as f64);
        let weights_ok = self.weights.iter().all(|&w| w.is_finite() && w >= 0.0)
            && w_012.is_finite()
            && w_012 > 0.0
            && w_all.is_finite()
            && w_all > 0.0;
        let penalties_ok = self.rung1_fail_penalty.is_finite()
            && self.rung2_fail_penalty.is_finite()
            && self.rung3_fail_penalty.is_finite()
            && self.rung4_fail_penalty.is_finite()
            && self.rung1_fail_penalty < self.rung2_fail_penalty
            && self.rung2_fail_penalty < self.rung3_fail_penalty
            && self.rung3_fail_penalty < self.rung4_fail_penalty
            && self.rung4_fail_penalty <= 0.0;
        weights_ok
            && penalties_ok
            && self.shacl.is_valid()
            && self.uniformity.is_valid()
            && self.sol_cost.is_valid()
            && self.oracle.is_valid()
    }
}

/// Borrowed candidate artifact evaluated across all four deterministic rungs.
#[derive(Copy, Clone, Debug)]
pub struct CandidateArtifact<'a> {
    pub shacl: ShaclArtifact<'a>,
    pub uniformity: UniformityArtifact<'a>,
    pub hardware: StaticCostCounters,
    pub oracle: Option<OracleEvaluation<'a>>,
}

/// Complete report emitted by [`evaluate_ladder`] / [`evaluate_ladder_with_clock`].
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LadderReport {
    pub rungs: [RungVerdict; 4],
    pub highest_rung_passed: u8,
    pub passed: bool,
    pub total_reward: f32,
    pub combined_penalty_bits: u32,
}

impl LadderReport {
    #[inline]
    pub const fn rung(&self, id: RungId) -> &RungVerdict {
        &self.rungs[(id as usize) - 1]
    }

    /// Canonical BLAKE3 digest over deterministic verdict fields (excluding wall-clock `elapsed_ns`).
    pub fn canonical_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(LADDER_DIGEST_DOMAIN);
        h.update(&[self.highest_rung_passed, u8::from(self.passed)]);
        h.update(&canonical_f32_bits(self.total_reward).to_le_bytes());
        h.update(&self.combined_penalty_bits.to_le_bytes());
        for rv in &self.rungs {
            h.update(&[rv.rung as u8, u8::from(rv.passed)]);
            h.update(&canonical_f32_bits(rv.score).to_le_bytes());
            h.update(&rv.penalty_bits.to_le_bytes());
            h.update(&rv.diagnostic_code.to_le_bytes());
        }
        *h.finalize().as_bytes()
    }
}

#[inline]
pub(crate) fn canonical_f32_bits(v: f32) -> u32 {
    if v == 0.0 {
        0.0f32.to_bits()
    } else if v.is_nan() {
        f32::NAN.to_bits()
    } else {
        v.to_bits()
    }
}

/// Pure `#![no_std]` IEEE-754 square root using bit-seeded Newton-Raphson iterations.
/// Returns `NaN` for negative or `NaN` inputs, `+inf` for `+inf`, and preserves signed zero.
pub(crate) fn sqrt_f64(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 || x.is_infinite() {
        return x;
    }
    // Scale subnormal inputs into normal range so the exponent-halving seed is well-formed.
    let (v, scale) = if x < 2.225_073_858_507_201_4e-308 {
        (x * 1.801_439_850_948_198_4e16, 7.450_580_596_923_828e-9)
    } else {
        (x, 1.0)
    };
    let seed_bits = (v.to_bits() >> 1) + 0x1FF8_0000_0000_0000;
    let mut y = f64::from_bits(seed_bits);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + v / y);
        i += 1;
    }
    y * scale
}

#[inline]
pub(crate) fn clamp_unit_f32(v: f32) -> f32 {
    if !v.is_finite() || v <= 0.0 {
        0.0
    } else if v >= 1.0 {
        1.0
    } else {
        v
    }
}

/// Evaluates all 4 rungs deterministically with zero wall-clock reads (`elapsed_ns == 0`).
pub fn evaluate_ladder(
    config: &RewardLadderConfig,
    candidate: &CandidateArtifact<'_>,
) -> LadderReport {
    evaluate_ladder_with_clock(config, candidate, || 0)
}

/// Evaluates all 4 rungs with fail-fast short-circuiting, recording per-rung durations from `now_ns`.
///
/// An invalid Rung 1 immediately short-circuits Rungs 2–4 so malformed candidates never receive
/// Rung 3 speed-of-light or Rung 4 oracle reward.
pub fn evaluate_ladder_with_clock<F: FnMut() -> u64>(
    config: &RewardLadderConfig,
    candidate: &CandidateArtifact<'_>,
    mut now_ns: F,
) -> LadderReport {
    let mut rungs = [
        RungVerdict::skipped(RungId::Rung1Shacl),
        RungVerdict::skipped(RungId::Rung2Uniformity),
        RungVerdict::skipped(RungId::Rung3SolCost),
        RungVerdict::skipped(RungId::Rung4Oracle),
    ];

    if !config.is_valid() {
        rungs[0] = RungVerdict::fail(RungId::Rung1Shacl, u32::MAX, DIAG_INVALID_CONFIG, 0);
        let fallback_penalty = if config.rung1_fail_penalty.is_finite() && config.rung1_fail_penalty <= 0.0 {
            config.rung1_fail_penalty
        } else {
            -1.0
        };
        return LadderReport {
            rungs,
            highest_rung_passed: 0,
            passed: false,
            total_reward: fallback_penalty,
            combined_penalty_bits: rungs[0].penalty_bits,
        };
    }

    let t0 = now_ns();
    let mut v1 = evaluate_rung1(&config.shacl, &candidate.shacl);
    v1.elapsed_ns = now_ns().saturating_sub(t0);
    rungs[0] = v1;
    if !v1.passed {
        return LadderReport {
            rungs,
            highest_rung_passed: 0,
            passed: false,
            total_reward: config.rung1_fail_penalty,
            combined_penalty_bits: v1.penalty_bits,
        };
    }

    let t1 = now_ns();
    let mut v2 = evaluate_rung2(&config.uniformity, &candidate.uniformity);
    v2.elapsed_ns = now_ns().saturating_sub(t1);
    rungs[1] = v2;
    if !v2.passed {
        return LadderReport {
            rungs,
            highest_rung_passed: 1,
            passed: false,
            total_reward: config.rung2_fail_penalty,
            combined_penalty_bits: v2.penalty_bits,
        };
    }

    let t2 = now_ns();
    let mut v3 = evaluate_rung3(&config.sol_cost, &candidate.hardware);
    v3.elapsed_ns = now_ns().saturating_sub(t2);
    rungs[2] = v3;
    if !v3.passed {
        return LadderReport {
            rungs,
            highest_rung_passed: 2,
            passed: false,
            total_reward: config.rung3_fail_penalty,
            combined_penalty_bits: v3.penalty_bits,
        };
    }

    let t3 = now_ns();
    let (v4, oracle_active) = match &candidate.oracle {
        Some(oracle) => (evaluate_rung4(&config.oracle, oracle), true),
        None if config.require_oracle => (
            RungVerdict::fail(
                RungId::Rung4Oracle,
                rung4_oracle::PEN_ORACLE_MISSING,
                rung4_oracle::DIAG_ORACLE_MISSING,
                0,
            ),
            true,
        ),
        None => (
            RungVerdict {
                rung: RungId::Rung4Oracle,
                passed: true,
                score: 0.0,
                penalty_bits: 0,
                diagnostic_code: DIAG_ORACLE_ABSENT_OPTIONAL,
                elapsed_ns: 0,
            },
            false,
        ),
    };
    let mut v4 = v4;
    v4.elapsed_ns = now_ns().saturating_sub(t3);
    rungs[3] = v4;

    if !v4.passed {
        return LadderReport {
            rungs,
            highest_rung_passed: 3,
            passed: false,
            total_reward: config.rung4_fail_penalty,
            combined_penalty_bits: v4.penalty_bits,
        };
    }

    let w = config.weights;
    let active_weight = if oracle_active {
        (w[0] as f64) + (w[1] as f64) + (w[2] as f64) + (w[3] as f64)
    } else {
        (w[0] as f64) + (w[1] as f64) + (w[2] as f64)
    };
    let weighted_sum = (w[0] as f64) * (v1.score as f64)
        + (w[1] as f64) * (v2.score as f64)
        + (w[2] as f64) * (v3.score as f64)
        + if oracle_active {
            (w[3] as f64) * (v4.score as f64)
        } else {
            0.0
        };
    let total_reward = if active_weight.is_finite() && active_weight > 0.0 && weighted_sum.is_finite() {
        clamp_unit_f32((weighted_sum / active_weight) as f32)
    } else {
        0.0
    };

    LadderReport {
        rungs,
        highest_rung_passed: if oracle_active { 4 } else { 3 },
        passed: true,
        total_reward,
        combined_penalty_bits: 0,
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::time::Instant;

    fn sample_candidate() -> CandidateArtifact<'static> {
        static UNITS: [UnitCheck; 1] = [UnitCheck { lhs: SiDimension::RADIANCE, rhs: SiDimension::RADIANCE, op: UnitOp::AddOrAssign, expected_result: Some(SiDimension::RADIANCE) }];
        static FRAMES: [FrameBinding; 1] = [FrameBinding { lhs: CoordinateFrame::WorldSpace, rhs: CoordinateFrame::WorldSpace, has_explicit_transform: false }];
        static FLUX: [FluxSample; 1] = [FluxSample { incident_flux: 4.0, outgoing_flux: 3.2 }];
        static OPS: [UniformityOp; 1] = [UniformityOp { kind: DerivativeOpKind::TextureSampleGrad, control_flow: UniformityLevel::Varying, lowered_explicit_grad_or_level: true }];
        static BUFS: [BufferAccess; 1] = [BufferAccess { target_container_hash: 0x42, byte_offset: 0, access_len: 64, buffer_capacity: 256, is_write: false, writable_allowed: false }];
        static REF_V: [f32; 3] = [0.2, 0.5, 0.8];
        static CAND_V: [f32; 3] = [0.201, 0.499, 0.802];
        static PAIRS: [ReciprocityPair; 1] = [ReciprocityPair { f_in_to_out: 0.3, f_out_to_in: 0.3 }];
        static ALB: [f32; 1] = [0.82];
        CandidateArtifact {
            shacl: ShaclArtifact { unit_checks: &UNITS, frame_bindings: &FRAMES, flux_samples: &FLUX, metadata: MetadataPresence { has_dcterms_title: true, has_dcterms_license: true, has_prov_was_attributed_to: true, has_prov_was_generated_by: true }, source_text: None },
            uniformity: UniformityArtifact { arena: ArenaTypeSummary { declared_nodes: 32, max_arena_nodes: 128, primary_output: ArenaTypeKind::Vec4F32, has_unresolved_type: false, has_forbidden_type_cast: false, has_nan_literal: false, uses_f16: true, device_supports_f16: true }, uniformity_ops: &OPS, max_raymarch_steps: 24, has_unbounded_loop: false, isolation: HmcIsolationSummary { container_id_hash: 0x42, accesses_scene_depth: false, allowed_scene_depth: false, has_unbounded_buffer_index: false, buffer_accesses: &BUFS } },
            hardware: StaticCostCounters { estimated_vgprs: 40, vgpr_spill_bytes: 0, slm_bytes_used: 4096, slm_bank_conflicts: 0, slm_accesses: 32, instruction_bytes: 16 * 1024, global_mem_ops: 4, alu_ops: 64, uses_f16_packed: true, subroutine_preserved: true },
            oracle: Some(OracleEvaluation { reference_values: &REF_V, candidate_values: &CAND_V, reciprocity_pairs: &PAIRS, directional_albedo_samples: &ALB }),
        }
    }

    #[test]
    fn ladder_short_circuits_orders_penalties_and_hits_sub_ms_determinism() {
        let cfg = RewardLadderConfig::default();
        let good = sample_candidate();
        let (mut r1_bad, mut r2_bad, mut r3_bad, mut r4_bad) = (good, good, good, good);
        r1_bad.shacl.metadata.has_dcterms_title = false;
        r2_bad.uniformity.max_raymarch_steps = 32;
        r3_bad.hardware.slm_bytes_used = 64 * 1024;
        r4_bad.oracle = Some(OracleEvaluation { reference_values: &[0.2], candidate_values: &[f32::NAN], reciprocity_pairs: &[], directional_albedo_samples: &[0.5] });

        let (rep_ok, rep_1, rep_2, rep_3, rep_4) = (evaluate_ladder(&cfg, &good), evaluate_ladder(&cfg, &r1_bad), evaluate_ladder(&cfg, &r2_bad), evaluate_ladder(&cfg, &r3_bad), evaluate_ladder(&cfg, &r4_bad));
        assert!(rep_ok.passed && rep_ok.highest_rung_passed == 4 && rep_ok.total_reward > 0.0);
        assert!(!rep_1.passed && rep_1.rungs[2].score == 0.0 && rep_1.rungs[3].score == 0.0);
        assert_eq!((rep_1.rungs[2].diagnostic_code, rep_1.rungs[3].diagnostic_code), (DIAG_SKIPPED_SHORT_CIRCUIT, DIAG_SKIPPED_SHORT_CIRCUIT));
        assert!(rep_1.total_reward < rep_2.total_reward && rep_2.total_reward < rep_3.total_reward && rep_3.total_reward < rep_4.total_reward && rep_4.total_reward < rep_ok.total_reward);

        let reports = [rep_1, rep_2, rep_3, rep_ok];
        let mut extracted = [0.0f32; 4];
        extract_rewards(&reports, &mut extracted).unwrap();
        let (mut g_s, mut g_r, mut l_s, mut l_r) = ([0.0f32; 4], [0.0f32; 4], [0.0f32; 4], [0.0f32; 4]);
        compute_grpo_advantages(&extracted, &mut g_s).unwrap();
        compute_grpo_from_reports(&reports, &mut g_r).unwrap();
        compute_rloo_advantages(&extracted, &mut l_s).unwrap();
        compute_rloo_from_reports(&reports, &mut l_r).unwrap();
        assert_eq!((g_s, l_s), (g_r, l_r));

        let mut no_oracle = good;
        no_oracle.oracle = None;
        assert!(evaluate_ladder(&cfg, &no_oracle).passed && evaluate_ladder(&cfg, &no_oracle).highest_rung_passed == 3);
        let req_cfg = RewardLadderConfig { require_oracle: true, ..cfg };
        assert_eq!(evaluate_ladder(&req_cfg, &no_oracle).rung(RungId::Rung4Oracle).diagnostic_code, rung4_oracle::DIAG_ORACLE_MISSING);
        let bad_cfg = RewardLadderConfig { weights: [f32::NAN, 0.25, 0.25, 0.25], ..cfg };
        assert_eq!(evaluate_ladder(&bad_cfg, &good).rung(RungId::Rung1Shacl).diagnostic_code, DIAG_INVALID_CONFIG);
        let pos_r4 = RewardLadderConfig { rung4_fail_penalty: 0.01, ..cfg };
        assert!(!pos_r4.is_valid() && evaluate_ladder(&pos_r4, &good).rung(RungId::Rung1Shacl).diagnostic_code == DIAG_INVALID_CONFIG);
        let eq_pen = [
            RewardLadderConfig { rung1_fail_penalty: -0.5, rung2_fail_penalty: -0.5, ..cfg },
            RewardLadderConfig { rung2_fail_penalty: -0.25, rung3_fail_penalty: -0.25, ..cfg },
            RewardLadderConfig { rung3_fail_penalty: 0.0, rung4_fail_penalty: 0.0, ..cfg },
        ];
        for c in eq_pen {
            assert!(!c.is_valid() && evaluate_ladder(&c, &good).rung(RungId::Rung1Shacl).diagnostic_code == DIAG_INVALID_CONFIG);
        }
        let inf_w = RewardLadderConfig { weights: [f32::INFINITY, 1.0, 0.0, 0.0], ..cfg };
        assert!(!inf_w.is_valid() && evaluate_ladder(&inf_w, &good).rung(RungId::Rung1Shacl).diagnostic_code == DIAG_INVALID_CONFIG);
        let max_w = RewardLadderConfig { weights: [f32::MAX, f32::MAX, 0.0, 0.0], ..cfg };
        let half_w = RewardLadderConfig { weights: [0.5, 0.5, 0.0, 0.0], ..cfg };
        let rep_max = evaluate_ladder(&max_w, &good);
        let rep_half = evaluate_ladder(&half_w, &good);
        assert!(max_w.is_valid() && rep_max.passed && rep_max.total_reward.is_finite() && rep_max.total_reward > 0.0);
        assert!((rep_max.total_reward - rep_half.total_reward).abs() < 1e-6);

        assert!(sqrt_f64(-1.0).is_nan() && sqrt_f64(f64::NAN).is_nan() && sqrt_f64(f64::INFINITY).is_infinite());
        assert_eq!((sqrt_f64(0.0).to_bits(), sqrt_f64(-0.0).to_bits()), (0.0f64.to_bits(), (-0.0f64).to_bits()));
        for &v in &[1e-320f64, 1e-12, 0.25, 2.0, 9.0, 1e150] {
            let r = sqrt_f64(v);
            assert!(((r * r) - v).abs() <= v * 1e-14, "sqrt_f64({v})={r}");
        }

        let (ref_dig, ref_rew) = (evaluate_ladder(&cfg, &no_oracle).canonical_digest(), evaluate_ladder(&cfg, &no_oracle).total_reward.to_bits());
        let mut samples_ns = [0u64; 1000];
        let start = Instant::now();
        for slot in samples_ns.iter_mut() {
            let t0 = Instant::now();
            let rep = evaluate_ladder_with_clock(&cfg, &no_oracle, || start.elapsed().as_nanos() as u64);
            *slot = t0.elapsed().as_nanos() as u64;
            assert_eq!((rep.canonical_digest(), rep.total_reward.to_bits()), (ref_dig, ref_rew));
        }
        samples_ns.sort_unstable();
        let (avg_ns, median_ns) = (samples_ns.iter().sum::<u64>() / 1000, samples_ns[500]);
        std::println!("rlvr_rungs_1_3_latency: median={}ns avg={}ns max={}ns", median_ns, avg_ns, samples_ns[999]);
        assert!(median_ns < 1_000_000 && avg_ns < 1_000_000, "rungs 1-3 too slow: median={median_ns}ns avg={avg_ns}ns");
    }
}
