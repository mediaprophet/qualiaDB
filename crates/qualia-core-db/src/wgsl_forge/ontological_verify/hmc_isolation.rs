//! `.hmc` container security & isolation gate.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//! Blocks untrusted `.hmc` requests for scene depth buffers, out-of-scope buffers (never trusting
//! `NQuin.context`), unbounded loops, raymarch step counts `>= 32`, instruction-budget exhaustion,
//! and `ACEScg`/`AgX` colorimetric contract overrides.

use crate::NQuin;

use super::{predicates as P, unpack_bool, unpack_float, unpack_int};

/// Hard TDR cap enforced across all `.hmc` raymarch shaders (`< 32`, i.e., `<= 31`).
pub const HARD_MAX_RAYMARCH_STEPS: u32 = 31;

/// Isolation policy parameters supplied by the host verifier context.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IsolationPolicy<'a> {
    pub root_capsule_id: u64,
    pub max_raymarch_steps: u32,
    pub max_static_loop_bound: u32,
    pub max_hmc_instructions: u32,
    pub max_peak_nits: f32,
    /// Explicit host-authorized buffer allowlist (never derived from untrusted `NQuin.context`).
    pub allowed_buffers: &'a [u64],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IsolationSummary {
    pub buffer_requests_checked: usize,
    pub loop_bounds_checked: usize,
    pub max_observed_raymarch_steps: u32,
    pub max_observed_instructions: u32,
    pub colorimetric_contracts_verified: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsolationError {
    InvalidPolicy { reason: &'static str },
    SceneDepthForbidden { subject: u64 },
    OutOfScopeBufferForbidden { subject: u64, target_buffer: u64 },
    UnboundedLoopForbidden { subject: u64 },
    LoopBoundExceeded { subject: u64, bound: u32, max_bound: u32 },
    RaymarchStepCapExceeded { subject: u64, steps: u32, max_steps: u32 },
    InstructionBudgetExceeded { subject: u64, count: u32, max_count: u32 },
    ColorimetricOverrideForbidden { subject: u64 },
    InvalidColorimetricContract { subject: u64, predicate: u64 },
    PeakNitsExceeded { subject: u64, peak_nits_bits: u32 },
    MalformedBoolean { subject: u64, predicate: u64 },
    MalformedInteger { subject: u64, predicate: u64 },
    MalformedFloat { subject: u64, predicate: u64 },
}

/// Verify `.hmc` container isolation invariants over `&[NQuin]` with zero heap allocation.
pub fn verify_hmc_isolation(
    quins: &[NQuin],
    policy: &IsolationPolicy<'_>,
) -> Result<IsolationSummary, IsolationError> {
    if !policy.max_peak_nits.is_finite() || policy.max_peak_nits <= 0.0 {
        return Err(IsolationError::InvalidPolicy { reason: "max_peak_nits must be finite and > 0" });
    }
    if policy.max_raymarch_steps == 0 {
        return Err(IsolationError::InvalidPolicy { reason: "max_raymarch_steps must be > 0" });
    }
    let effective_raymarch_cap = policy.max_raymarch_steps.min(HARD_MAX_RAYMARCH_STEPS);
    let mut summary = IsolationSummary::default();

    for q in quins {
        match q.predicate {
            P::REQUESTS_SCENE_DEPTH => {
                let req = unpack_bool(q.object).ok_or(IsolationError::MalformedBoolean { subject: q.subject, predicate: q.predicate })?;
                if req {
                    return Err(IsolationError::SceneDepthForbidden { subject: q.subject });
                }
            }
            P::REQUESTS_BUFFER => {
                summary.buffer_requests_checked += 1;
                if q.object == 0 || q.object == P::BUFFER_SCENE_DEPTH || q.object == P::BUFFER_GLOBAL_FRAMEBUFFER {
                    return Err(IsolationError::SceneDepthForbidden { subject: q.subject });
                }
                let allowed = q.object == q.subject || policy.allowed_buffers.contains(&q.object);
                if !allowed {
                    return Err(IsolationError::OutOfScopeBufferForbidden { subject: q.subject, target_buffer: q.object });
                }
            }
            P::HAS_UNBOUNDED_LOOP => {
                let unbounded = unpack_bool(q.object).ok_or(IsolationError::MalformedBoolean { subject: q.subject, predicate: q.predicate })?;
                if unbounded {
                    return Err(IsolationError::UnboundedLoopForbidden { subject: q.subject });
                }
            }
            P::LOOP_BOUND => {
                let b64 = unpack_int(q.object).ok_or(IsolationError::MalformedInteger { subject: q.subject, predicate: q.predicate })?;
                let bound = u32::try_from(b64).map_err(|_| IsolationError::LoopBoundExceeded {
                    subject: q.subject, bound: u32::MAX, max_bound: policy.max_static_loop_bound,
                })?;
                if bound == 0 || bound > policy.max_static_loop_bound {
                    return Err(IsolationError::LoopBoundExceeded { subject: q.subject, bound, max_bound: policy.max_static_loop_bound });
                }
                summary.loop_bounds_checked += 1;
            }
            P::MAX_RAYMARCH_STEPS => {
                let s64 = unpack_int(q.object).ok_or(IsolationError::MalformedInteger { subject: q.subject, predicate: q.predicate })?;
                let steps = u32::try_from(s64).map_err(|_| IsolationError::RaymarchStepCapExceeded {
                    subject: q.subject, steps: u32::MAX, max_steps: effective_raymarch_cap,
                })?;
                if steps == 0 || steps > effective_raymarch_cap {
                    return Err(IsolationError::RaymarchStepCapExceeded { subject: q.subject, steps, max_steps: effective_raymarch_cap });
                }
                summary.max_observed_raymarch_steps = summary.max_observed_raymarch_steps.max(steps);
            }
            P::INSTRUCTION_COUNT => {
                let c64 = unpack_int(q.object).ok_or(IsolationError::MalformedInteger { subject: q.subject, predicate: q.predicate })?;
                let count = u32::try_from(c64).map_err(|_| IsolationError::InstructionBudgetExceeded {
                    subject: q.subject, count: u32::MAX, max_count: policy.max_hmc_instructions,
                })?;
                if count > policy.max_hmc_instructions {
                    return Err(IsolationError::InstructionBudgetExceeded { subject: q.subject, count, max_count: policy.max_hmc_instructions });
                }
                summary.max_observed_instructions = summary.max_observed_instructions.max(count);
            }
            P::OVERRIDES_COLORIMETRIC => {
                let over = unpack_bool(q.object).ok_or(IsolationError::MalformedBoolean { subject: q.subject, predicate: q.predicate })?;
                if over {
                    return Err(IsolationError::ColorimetricOverrideForbidden { subject: q.subject });
                }
            }
            P::WORKING_COLOR_SPACE => {
                if q.object != P::COLOR_SPACE_ACES_CG {
                    return Err(IsolationError::InvalidColorimetricContract { subject: q.subject, predicate: q.predicate });
                }
                summary.colorimetric_contracts_verified += 1;
            }
            P::DISPLAY_TRANSFORM => {
                if q.object != P::TRANSFORM_AGX {
                    return Err(IsolationError::InvalidColorimetricContract { subject: q.subject, predicate: q.predicate });
                }
                summary.colorimetric_contracts_verified += 1;
            }
            P::PEAK_NITS => {
                let nits = unpack_float(q.object).ok_or(IsolationError::MalformedFloat { subject: q.subject, predicate: q.predicate })?;
                if nits <= 0.0 || nits > policy.max_peak_nits {
                    return Err(IsolationError::PeakNitsExceeded { subject: q.subject, peak_nits_bits: nits.to_bits() });
                }
            }
            _ => {}
        }
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wgsl_forge::ontological_verify::{make_ns3_quin as mq, pack_bool, pack_float, pack_int};

    fn policy<'a>(allowed_buffers: &'a [u64]) -> IsolationPolicy<'a> {
        IsolationPolicy {
            root_capsule_id: 1,
            max_raymarch_steps: 31,
            max_static_loop_bound: 1024,
            max_hmc_instructions: 4096,
            max_peak_nits: 1000.0,
            allowed_buffers,
        }
    }

    #[test]
    fn blocks_depth_context_buffer_escape_nan_policy_and_color_override() {
        let p = policy(&[0xBEEF]);
        assert!(matches!(verify_hmc_isolation(&[mq(2, P::REQUESTS_SCENE_DEPTH, pack_bool(true), 2, 0)], &p), Err(IsolationError::SceneDepthForbidden { subject: 2 })));
        // Untrusted q.context matching q.object MUST NOT grant buffer access!
        assert!(matches!(verify_hmc_isolation(&[mq(2, P::REQUESTS_BUFFER, 0xDEAD, 0xDEAD, 0)], &p), Err(IsolationError::OutOfScopeBufferForbidden { subject: 2, target_buffer: 0xDEAD })));
        // Host allowlist & self-owned buffer succeed.
        assert!(verify_hmc_isolation(&[mq(2, P::REQUESTS_BUFFER, 2, 999, 0), mq(2, P::REQUESTS_BUFFER, 0xBEEF, 999, 0)], &p).is_ok());

        let mut nan_p = policy(&[]);
        nan_p.max_peak_nits = f32::NAN;
        assert!(matches!(verify_hmc_isolation(&[mq(1, P::PEAK_NITS, pack_float(100.0), 1, 0)], &nan_p), Err(IsolationError::InvalidPolicy { .. })));

        assert!(matches!(verify_hmc_isolation(&[mq(2, P::HAS_UNBOUNDED_LOOP, pack_bool(true), 2, 0)], &p), Err(IsolationError::UnboundedLoopForbidden { subject: 2 })));
        assert!(matches!(verify_hmc_isolation(&[mq(2, P::MAX_RAYMARCH_STEPS, pack_int(32), 2, 0)], &p), Err(IsolationError::RaymarchStepCapExceeded { subject: 2, steps: 32, max_steps: 31 })));
        assert!(matches!(verify_hmc_isolation(&[mq(2, P::OVERRIDES_COLORIMETRIC, pack_bool(true), 2, 0)], &p), Err(IsolationError::ColorimetricOverrideForbidden { subject: 2 })));
    }
}
