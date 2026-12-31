// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-heap `#![no_std]` RLVR policy-gradient advantage estimators:
//! **GRPO** (Group Relative Policy Optimization) and **RLOO** (Reinforce Leave-One-Out).

use super::{sqrt_f64, LadderReport};

pub const DEFAULT_GRPO_EPS: f32 = 1e-6;

/// Summary statistics computed across a reward group in `f64`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct GroupStats {
    pub count: usize,
    pub mean: f64,
    pub std_dev: f64,
    pub zero_variance: bool,
}

/// Fail-closed validation errors returned by GRPO/RLOO slice adapters.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PolicyAdapterError {
    EmptyGroup,
    InsufficientGroupSize,
    LengthMismatch,
    NonFiniteReward,
    InvalidEpsilon,
}

/// Extracts scalar `total_reward` values from a slice of [`LadderReport`]s into a caller buffer.
pub fn extract_rewards(
    reports: &[LadderReport],
    out_rewards: &mut [f32],
) -> Result<usize, PolicyAdapterError> {
    if reports.is_empty() {
        return Err(PolicyAdapterError::EmptyGroup);
    }
    if reports.len() != out_rewards.len() {
        return Err(PolicyAdapterError::LengthMismatch);
    }
    for (dst, rep) in out_rewards.iter_mut().zip(reports.iter()) {
        if !rep.total_reward.is_finite() {
            return Err(PolicyAdapterError::NonFiniteReward);
        }
        *dst = rep.total_reward;
    }
    Ok(reports.len())
}

/// Computes GRPO advantages `(r_i - mean) / std` with [`DEFAULT_GRPO_EPS`] zero-variance guard.
///
/// When variance is at or below `eps`, every advantage is written as exact `0.0` (never `NaN`/`Inf`).
#[inline]
pub fn compute_grpo_advantages(
    rewards: &[f32],
    out_advantages: &mut [f32],
) -> Result<GroupStats, PolicyAdapterError> {
    compute_grpo_advantages_with_eps(rewards, out_advantages, DEFAULT_GRPO_EPS)
}

/// Computes GRPO advantages with an explicit finite non-negative variance epsilon threshold.
pub fn compute_grpo_advantages_with_eps(
    rewards: &[f32],
    out_advantages: &mut [f32],
    eps: f32,
) -> Result<GroupStats, PolicyAdapterError> {
    if !eps.is_finite() || eps < 0.0 {
        return Err(PolicyAdapterError::InvalidEpsilon);
    }
    if rewards.is_empty() {
        return Err(PolicyAdapterError::EmptyGroup);
    }
    if rewards.len() != out_advantages.len() {
        return Err(PolicyAdapterError::LengthMismatch);
    }

    let n = rewards.len();
    let mut sum = 0.0f64;
    for &r in rewards {
        if !r.is_finite() {
            return Err(PolicyAdapterError::NonFiniteReward);
        }
        sum += r as f64;
    }
    let mean = sum / (n as f64);

    let mut sq_sum = 0.0f64;
    for &r in rewards {
        let d = (r as f64) - mean;
        sq_sum += d * d;
    }
    let std_dev = sqrt_f64(sq_sum / (n as f64));
    if !mean.is_finite() || !std_dev.is_finite() {
        return Err(PolicyAdapterError::NonFiniteReward);
    }

    let zero_variance = n == 1 || std_dev <= (eps as f64);
    if zero_variance {
        for dst in out_advantages.iter_mut() {
            *dst = 0.0;
        }
    } else {
        for (dst, &r) in out_advantages.iter_mut().zip(rewards.iter()) {
            *dst = (((r as f64) - mean) / std_dev) as f32;
        }
    }

    Ok(GroupStats {
        count: n,
        mean,
        std_dev,
        zero_variance,
    })
}

/// Computes unbiased RLOO (Reinforce Leave-One-Out) advantages `r_i - mean_{j != i} r_j`.
///
/// Requires at least two rollouts in the group (`InsufficientGroupSize` otherwise).
pub fn compute_rloo_advantages(
    rewards: &[f32],
    out_advantages: &mut [f32],
) -> Result<GroupStats, PolicyAdapterError> {
    if rewards.is_empty() {
        return Err(PolicyAdapterError::EmptyGroup);
    }
    if rewards.len() < 2 {
        return Err(PolicyAdapterError::InsufficientGroupSize);
    }
    if rewards.len() != out_advantages.len() {
        return Err(PolicyAdapterError::LengthMismatch);
    }

    let n = rewards.len();
    let mut total = 0.0f64;
    for &r in rewards {
        if !r.is_finite() {
            return Err(PolicyAdapterError::NonFiniteReward);
        }
        total += r as f64;
    }
    let mean = total / (n as f64);
    let mut sq_sum = 0.0f64;
    for &r in rewards {
        let d = (r as f64) - mean;
        sq_sum += d * d;
    }
    let std_dev = sqrt_f64(sq_sum / (n as f64));
    if !total.is_finite() || !mean.is_finite() || !std_dev.is_finite() {
        return Err(PolicyAdapterError::NonFiniteReward);
    }

    let denom = (n - 1) as f64;
    for &r in rewards {
        let rf = r as f64;
        let adv = (rf - (total - rf) / denom) as f32;
        if !adv.is_finite() {
            return Err(PolicyAdapterError::NonFiniteReward);
        }
    }
    for (dst, &r) in out_advantages.iter_mut().zip(rewards.iter()) {
        let rf = r as f64;
        let leave_one_out_mean = (total - rf) / denom;
        *dst = (rf - leave_one_out_mean) as f32;
    }

    Ok(GroupStats {
        count: n,
        mean,
        std_dev,
        zero_variance: std_dev == 0.0,
    })
}

/// Zero-copy GRPO adapter reading `total_reward` directly from `&[LadderReport]`.
pub fn compute_grpo_from_reports(
    reports: &[LadderReport],
    out_advantages: &mut [f32],
) -> Result<GroupStats, PolicyAdapterError> {
    if reports.is_empty() {
        return Err(PolicyAdapterError::EmptyGroup);
    }
    if reports.len() != out_advantages.len() {
        return Err(PolicyAdapterError::LengthMismatch);
    }
    let n = reports.len();
    let mut sum = 0.0f64;
    for rep in reports {
        if !rep.total_reward.is_finite() {
            return Err(PolicyAdapterError::NonFiniteReward);
        }
        sum += rep.total_reward as f64;
    }
    let mean = sum / (n as f64);
    let mut sq_sum = 0.0f64;
    for rep in reports {
        let d = (rep.total_reward as f64) - mean;
        sq_sum += d * d;
    }
    let std_dev = sqrt_f64(sq_sum / (n as f64));
    if !mean.is_finite() || !std_dev.is_finite() {
        return Err(PolicyAdapterError::NonFiniteReward);
    }
    let zero_variance = n == 1 || std_dev <= (DEFAULT_GRPO_EPS as f64);
    if zero_variance {
        for dst in out_advantages.iter_mut() {
            *dst = 0.0;
        }
    } else {
        for (dst, rep) in out_advantages.iter_mut().zip(reports.iter()) {
            *dst = (((rep.total_reward as f64) - mean) / std_dev) as f32;
        }
    }
    Ok(GroupStats {
        count: n,
        mean,
        std_dev,
        zero_variance,
    })
}

/// Zero-copy RLOO adapter reading `total_reward` directly from `&[LadderReport]`.
pub fn compute_rloo_from_reports(
    reports: &[LadderReport],
    out_advantages: &mut [f32],
) -> Result<GroupStats, PolicyAdapterError> {
    if reports.is_empty() {
        return Err(PolicyAdapterError::EmptyGroup);
    }
    if reports.len() < 2 {
        return Err(PolicyAdapterError::InsufficientGroupSize);
    }
    if reports.len() != out_advantages.len() {
        return Err(PolicyAdapterError::LengthMismatch);
    }
    let n = reports.len();
    let mut total = 0.0f64;
    for rep in reports {
        if !rep.total_reward.is_finite() {
            return Err(PolicyAdapterError::NonFiniteReward);
        }
        total += rep.total_reward as f64;
    }
    let mean = total / (n as f64);
    let mut sq_sum = 0.0f64;
    for rep in reports {
        let d = (rep.total_reward as f64) - mean;
        sq_sum += d * d;
    }
    let std_dev = sqrt_f64(sq_sum / (n as f64));
    if !total.is_finite() || !mean.is_finite() || !std_dev.is_finite() {
        return Err(PolicyAdapterError::NonFiniteReward);
    }
    let denom = (n - 1) as f64;
    for rep in reports {
        let rf = rep.total_reward as f64;
        let adv = (rf - (total - rf) / denom) as f32;
        if !adv.is_finite() {
            return Err(PolicyAdapterError::NonFiniteReward);
        }
    }
    for (dst, rep) in out_advantages.iter_mut().zip(reports.iter()) {
        let rf = rep.total_reward as f64;
        *dst = (rf - (total - rf) / denom) as f32;
    }
    Ok(GroupStats {
        count: n,
        mean,
        std_dev,
        zero_variance: std_dev == 0.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grpo_and_rloo_identities_and_edge_cases() {
        let rewards = [-1.0f32, -0.5, 0.4, 0.9];
        let mut grpo = [0.0f32; 4];
        let stats = compute_grpo_advantages(&rewards, &mut grpo).unwrap();
        assert!(!stats.zero_variance && stats.count == 4);
        let sum_g: f32 = grpo.iter().sum();
        let var_g: f32 = grpo.iter().map(|a| a * a).sum::<f32>() / 4.0;
        assert!(sum_g.abs() < 1e-5, "grpo sum={sum_g}");
        assert!((var_g - 1.0).abs() < 1e-5, "grpo var={var_g}");

        // Zero-variance group & singleton return exact 0.0 without NaN/Inf.
        let flat = [0.75f32; 5];
        let mut adv_flat = [99.0f32; 5];
        let st_flat = compute_grpo_advantages(&flat, &mut adv_flat).unwrap();
        assert!(st_flat.zero_variance && adv_flat.iter().all(|&a| a == 0.0 && a.is_finite()));

        let mut single = [1.0f32];
        assert!(compute_grpo_advantages(&[0.3], &mut single).unwrap().zero_variance && single[0] == 0.0);

        // RLOO exact match against explicit leave-one-out mean.
        let mut rloo = [0.0f32; 4];
        let _ = compute_rloo_advantages(&rewards, &mut rloo).unwrap();
        let sum_r: f32 = rloo.iter().sum();
        assert!(sum_r.abs() < 1e-5, "rloo sum={sum_r}");
        for i in 0..4 {
            let mut others = 0.0f32;
            for (j, &rj) in rewards.iter().enumerate() {
                if i != j { others += rj; }
            }
            let expected = rewards[i] - others / 3.0;
            assert!((rloo[i] - expected).abs() < 1e-5);
        }

        // Error paths.
        assert_eq!(compute_grpo_advantages(&[], &mut []), Err(PolicyAdapterError::EmptyGroup));
        assert_eq!(compute_rloo_advantages(&[1.0], &mut [0.0]), Err(PolicyAdapterError::InsufficientGroupSize));
        assert_eq!(compute_grpo_advantages(&[1.0, 2.0], &mut [0.0]), Err(PolicyAdapterError::LengthMismatch));
        assert_eq!(compute_grpo_advantages(&[1.0, f32::NAN], &mut [0.0, 0.0]), Err(PolicyAdapterError::NonFiniteReward));
        assert_eq!(compute_rloo_advantages(&[1.0, f32::INFINITY], &mut [0.0, 0.0]), Err(PolicyAdapterError::NonFiniteReward));
        assert_eq!(compute_grpo_advantages_with_eps(&[1.0, 2.0], &mut [0.0, 0.0], -1.0), Err(PolicyAdapterError::InvalidEpsilon));

        // RLOO f32 overflow must fail closed without mutating out_advantages.
        for extreme in [[f32::MAX, -f32::MAX], [2.0e38, -2.0e38]] {
            let mut out = [12.5f32, -34.25f32];
            assert_eq!(compute_rloo_advantages(&extreme, &mut out), Err(PolicyAdapterError::NonFiniteReward));
            assert_eq!(out, [12.5f32, -34.25f32]);

            let skipped = super::super::RungVerdict::skipped(super::super::RungId::Rung1Shacl);
            let reps = [
                super::super::LadderReport { rungs: [skipped; 4], highest_rung_passed: 0, passed: false, total_reward: extreme[0], combined_penalty_bits: 0 },
                super::super::LadderReport { rungs: [skipped; 4], highest_rung_passed: 0, passed: false, total_reward: extreme[1], combined_penalty_bits: 0 },
            ];
            assert_eq!(compute_rloo_from_reports(&reps, &mut out), Err(PolicyAdapterError::NonFiniteReward));
            assert_eq!(out, [12.5f32, -34.25f32]);
        }
    }
}
