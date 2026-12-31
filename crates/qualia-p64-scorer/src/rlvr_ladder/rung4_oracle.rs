// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Rung 4: analytical reference kernel comparison and energy-reciprocity oracle alignment
//! (Helmholtz reciprocity `|f(i,o) - f(o,i)|`, directional albedo `<= 1.0`, finite RMSE and
//! max-abs-error scoring). Rejects `NaN`/`Inf` fail-closed.

use super::{clamp_unit_f32, sqrt_f64, RungId, RungVerdict};

pub const PEN_ORACLE_LEN_MISMATCH: u32 = 1 << 24;
pub const PEN_ORACLE_NON_FINITE: u32 = 1 << 25;
pub const PEN_ORACLE_ALBEDO_VIOLATION: u32 = 1 << 26;
pub const PEN_ORACLE_RECIPROCITY_FAIL: u32 = 1 << 27;
pub const PEN_ORACLE_NEGATIVE_RADIANCE: u32 = 1 << 28;
pub const PEN_ORACLE_RESIDUAL_EXCEEDED: u32 = 1 << 29;
pub const PEN_ORACLE_MISSING: u32 = 1 << 30;

pub const DIAG_ORACLE_LEN_MISMATCH: u32 = 0x4001;
pub const DIAG_ORACLE_NON_FINITE: u32 = 0x4002;
pub const DIAG_ORACLE_ALBEDO_VIOLATION: u32 = 0x4003;
pub const DIAG_ORACLE_RECIPROCITY_FAIL: u32 = 0x4004;
pub const DIAG_ORACLE_NEGATIVE_RADIANCE: u32 = 0x4005;
pub const DIAG_ORACLE_RESIDUAL_EXCEEDED: u32 = 0x4006;
pub const DIAG_ORACLE_MISSING: u32 = 0x4007;

/// Bidirectional BSDF pair evaluated for Helmholtz reciprocity `|f(i,o) - f(o,i)|`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ReciprocityPair {
    pub f_in_to_out: f32,
    pub f_out_to_in: f32,
}

/// Borrowed analytical oracle comparison samples.
#[derive(Copy, Clone, Debug)]
pub struct OracleEvaluation<'a> {
    pub reference_values: &'a [f32],
    pub candidate_values: &'a [f32],
    pub reciprocity_pairs: &'a [ReciprocityPair],
    pub directional_albedo_samples: &'a [f32],
}

/// Threshold configuration for Rung 4 oracle verification.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct OracleConfig {
    pub max_reciprocity_err: f32,
    pub max_directional_albedo: f32,
    pub max_rmse: f32,
    pub max_abs_err: f32,
}

impl Default for OracleConfig {
    fn default() -> Self {
        Self {
            max_reciprocity_err: 1e-4,
            max_directional_albedo: 1.0,
            max_rmse: 0.05,
            max_abs_err: 0.15,
        }
    }
}

impl OracleConfig {
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.max_reciprocity_err.is_finite()
            && self.max_reciprocity_err >= 0.0
            && self.max_directional_albedo.is_finite()
            && self.max_directional_albedo > 0.0
            && self.max_directional_albedo <= 1.0
            && self.max_rmse.is_finite()
            && self.max_rmse >= 0.0
            && self.max_abs_err.is_finite()
            && self.max_abs_err >= 0.0
    }
}

/// Evaluates candidate values against an analytical reference, reciprocity pairs, and albedo cap.
pub fn evaluate_rung4(config: &OracleConfig, eval: &OracleEvaluation<'_>) -> RungVerdict {
    let mut penalty_bits = 0u32;
    let mut first_diag = 0u32;
    let mut record = |bit: u32, diag: u32| {
        penalty_bits |= bit;
        if first_diag == 0 {
            first_diag = diag;
        }
    };

    if !config.is_valid() {
        return RungVerdict::fail(
            RungId::Rung4Oracle,
            PEN_ORACLE_NON_FINITE,
            DIAG_ORACLE_NON_FINITE,
            0,
        );
    }

    let n = eval.reference_values.len();
    if n == 0 || n != eval.candidate_values.len() {
        record(PEN_ORACLE_LEN_MISMATCH, DIAG_ORACLE_LEN_MISMATCH);
    }

    let mut sq_err_sum = 0.0f64;
    let mut max_abs_err = 0.0f64;
    let shared_len = n.min(eval.candidate_values.len());
    for idx in 0..shared_len {
        let r = eval.reference_values[idx];
        let c = eval.candidate_values[idx];
        if !r.is_finite() || !c.is_finite() {
            record(PEN_ORACLE_NON_FINITE, DIAG_ORACLE_NON_FINITE);
            continue;
        }
        let diff = (c as f64 - r as f64).abs();
        if !diff.is_finite() {
            record(PEN_ORACLE_NON_FINITE, DIAG_ORACLE_NON_FINITE);
            continue;
        }
        sq_err_sum += diff * diff;
        if diff > max_abs_err {
            max_abs_err = diff;
        }
    }

    let mut max_recip_err = 0.0f64;
    for pair in eval.reciprocity_pairs {
        let a = pair.f_in_to_out;
        let b = pair.f_out_to_in;
        if !a.is_finite() || !b.is_finite() {
            record(PEN_ORACLE_NON_FINITE, DIAG_ORACLE_NON_FINITE);
            continue;
        }
        if a < 0.0 || b < 0.0 {
            record(PEN_ORACLE_NEGATIVE_RADIANCE, DIAG_ORACLE_NEGATIVE_RADIANCE);
            continue;
        }
        let err = (a as f64 - b as f64).abs();
        if err > max_recip_err {
            max_recip_err = err;
        }
        if err > config.max_reciprocity_err as f64 {
            record(PEN_ORACLE_RECIPROCITY_FAIL, DIAG_ORACLE_RECIPROCITY_FAIL);
        }
    }

    for &alb in eval.directional_albedo_samples {
        if !alb.is_finite() {
            record(PEN_ORACLE_NON_FINITE, DIAG_ORACLE_NON_FINITE);
        } else if alb < 0.0 || alb > config.max_directional_albedo {
            record(PEN_ORACLE_ALBEDO_VIOLATION, DIAG_ORACLE_ALBEDO_VIOLATION);
        }
    }

    let rmse = if shared_len > 0 && sq_err_sum.is_finite() {
        sqrt_f64(sq_err_sum / (shared_len as f64))
    } else {
        f64::NAN
    };
    if !rmse.is_finite() || !max_abs_err.is_finite() {
        record(PEN_ORACLE_NON_FINITE, DIAG_ORACLE_NON_FINITE);
    } else if rmse > config.max_rmse as f64 || max_abs_err > config.max_abs_err as f64 {
        record(PEN_ORACLE_RESIDUAL_EXCEEDED, DIAG_ORACLE_RESIDUAL_EXCEEDED);
    }

    if penalty_bits != 0 {
        return RungVerdict::fail(RungId::Rung4Oracle, penalty_bits, first_diag, 0);
    }

    let normalized_err = 8.0 * rmse + 2.0 * max_abs_err + 10.0 * max_recip_err;
    let score = clamp_unit_f32((1.0 / (1.0 + normalized_err)) as f32);
    RungVerdict::pass(RungId::Rung4Oracle, score, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rung4_exact_match_and_fail_closed_checks() {
        let cfg = OracleConfig::default();
        let ref_vals = [0.2f32, 0.5, 0.8];
        let pairs = [ReciprocityPair { f_in_to_out: 0.31, f_out_to_in: 0.31 }];
        let albedos = [0.4f32, 0.99];
        let exact = evaluate_rung4(&cfg, &OracleEvaluation {
            reference_values: &ref_vals,
            candidate_values: &ref_vals,
            reciprocity_pairs: &pairs,
            directional_albedo_samples: &albedos,
        });
        assert!(exact.passed && (exact.score - 1.0).abs() < 1e-6);

        let nan_eval = evaluate_rung4(&cfg, &OracleEvaluation {
            reference_values: &ref_vals,
            candidate_values: &[0.2, f32::NAN, 0.8],
            reciprocity_pairs: &pairs,
            directional_albedo_samples: &albedos,
        });
        assert!(!nan_eval.passed && (nan_eval.penalty_bits & PEN_ORACLE_NON_FINITE) != 0);

        let inf_eval = evaluate_rung4(&cfg, &OracleEvaluation {
            reference_values: &ref_vals,
            candidate_values: &ref_vals,
            reciprocity_pairs: &[ReciprocityPair { f_in_to_out: f32::INFINITY, f_out_to_in: 0.1 }],
            directional_albedo_samples: &albedos,
        });
        assert!(!inf_eval.passed && (inf_eval.penalty_bits & PEN_ORACLE_NON_FINITE) != 0);

        let bad_alb = evaluate_rung4(&cfg, &OracleEvaluation {
            reference_values: &ref_vals,
            candidate_values: &ref_vals,
            reciprocity_pairs: &pairs,
            directional_albedo_samples: &[1.0001],
        });
        assert!(!bad_alb.passed && (bad_alb.penalty_bits & PEN_ORACLE_ALBEDO_VIOLATION) != 0);

        let bad_rec = evaluate_rung4(&cfg, &OracleEvaluation {
            reference_values: &ref_vals,
            candidate_values: &ref_vals,
            reciprocity_pairs: &[ReciprocityPair { f_in_to_out: 0.5, f_out_to_in: 0.2 }],
            directional_albedo_samples: &albedos,
        });
        assert!(!bad_rec.passed && (bad_rec.penalty_bits & PEN_ORACLE_RECIPROCITY_FAIL) != 0);

        let neg_bsdf = evaluate_rung4(&cfg, &OracleEvaluation {
            reference_values: &ref_vals,
            candidate_values: &ref_vals,
            reciprocity_pairs: &[ReciprocityPair { f_in_to_out: -0.01, f_out_to_in: -0.01 }],
            directional_albedo_samples: &albedos,
        });
        assert!(!neg_bsdf.passed && (neg_bsdf.penalty_bits & PEN_ORACLE_NEGATIVE_RADIANCE) != 0);

        let bad_rmse = evaluate_rung4(&cfg, &OracleEvaluation {
            reference_values: &ref_vals,
            candidate_values: &[0.9, 0.9, 0.9],
            reciprocity_pairs: &pairs,
            directional_albedo_samples: &albedos,
        });
        assert!(!bad_rmse.passed && (bad_rmse.penalty_bits & PEN_ORACLE_RESIDUAL_EXCEEDED) != 0);

        let bad_len = evaluate_rung4(&cfg, &OracleEvaluation {
            reference_values: &ref_vals,
            candidate_values: &[0.2, 0.5],
            reciprocity_pairs: &pairs,
            directional_albedo_samples: &albedos,
        });
        assert_eq!(bad_len.diagnostic_code, DIAG_ORACLE_LEN_MISMATCH);
    }
}
