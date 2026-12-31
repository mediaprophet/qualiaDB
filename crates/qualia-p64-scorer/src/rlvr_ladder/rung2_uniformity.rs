// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Rung 2 (μs-scale): arena type integrity, WGSL Uniformity Lattice validation
//! (`Uniform < SubgroupUniform < Varying`), raymarch TDR step cap (`<= 31u`),
//! and `.hmc` container buffer / scene-depth isolation enforcement.

use super::{clamp_unit_f32, RungId, RungVerdict};

pub const DEFAULT_MAX_RAYMARCH_STEPS: u32 = 31;

pub const PEN_ARENA_TYPE_INVALID: u32 = 1 << 8;
pub const PEN_UNIFORMITY_VIOLATION: u32 = 1 << 9;
pub const PEN_TDR_CAP_EXCEEDED: u32 = 1 << 10;
pub const PEN_HMC_ISOLATION_ESCAPE: u32 = 1 << 11;

pub const DIAG_ARENA_TYPE_INVALID: u32 = 0x2001;
pub const DIAG_NON_UNIFORM_DERIVATIVE: u32 = 0x2002;
pub const DIAG_NON_UNIFORM_BARRIER: u32 = 0x2003;
pub const DIAG_VARYING_SUBGROUP_OP: u32 = 0x2004;
pub const DIAG_TDR_CAP_EXCEEDED: u32 = 0x2005;
pub const DIAG_HMC_SCENE_DEPTH_READ: u32 = 0x2006;
pub const DIAG_HMC_UNBOUNDED_INDEX: u32 = 0x2007;
pub const DIAG_HMC_CROSS_CONTAINER_BUFFER: u32 = 0x2008;
pub const DIAG_HMC_BUFFER_OOB: u32 = 0x2009;
pub const DIAG_HMC_UNAUTHORIZED_WRITE: u32 = 0x200A;

/// Canonical value types admitted inside the `etalon-forge` arena IR.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ArenaTypeKind {
    ScalarF32 = 0,
    ScalarF16 = 1,
    Vec2F32 = 2,
    Vec3F32 = 3,
    Vec4F32 = 4,
    Vec4F16 = 5,
    Mat4F32 = 6,
    Uint32 = 7,
    Bool = 8,
    TextureSampled = 9,
    Sampler = 10,
    Unknown = 255,
}

/// Arena typing summary emitted by `etalon-forge` prior to shader emission.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ArenaTypeSummary {
    pub declared_nodes: u32,
    pub max_arena_nodes: u32,
    pub primary_output: ArenaTypeKind,
    pub has_unresolved_type: bool,
    pub has_forbidden_type_cast: bool,
    pub has_nan_literal: bool,
    pub uses_f16: bool,
    pub device_supports_f16: bool,
}

/// Ordered WGSL Uniformity Lattice: `Uniform < SubgroupUniform < Varying`.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UniformityLevel {
    Uniform = 0,
    SubgroupUniform = 1,
    Varying = 2,
}

impl UniformityLevel {
    #[inline]
    pub const fn join(self, other: Self) -> Self {
        if (self as u8) >= (other as u8) {
            self
        } else {
            other
        }
    }
}

/// Uniformity-sensitive GPU operation checked against its enclosing control flow.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum DerivativeOpKind {
    Dpdx = 0,
    Dpdy = 1,
    Fwidth = 2,
    TextureSample = 3,
    TextureSampleGrad = 4,
    TextureSampleLevel = 5,
    WorkgroupBarrier = 6,
    SubgroupBallotOrBroadcast = 7,
}

/// Single control-flow uniformity observation from the IR analyzer.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct UniformityOp {
    pub kind: DerivativeOpKind,
    pub control_flow: UniformityLevel,
    /// Set when `dpdx`/`dpdy`/`textureSample` has already been hoisted/lowered to
    /// `textureSampleGrad` or `textureSampleLevel`.
    pub lowered_explicit_grad_or_level: bool,
}

/// Single buffer access descriptor scoped to an `.hmc` container membrane.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BufferAccess {
    pub target_container_hash: u64,
    pub byte_offset: u64,
    pub access_len: u64,
    pub buffer_capacity: u64,
    pub is_write: bool,
    pub writable_allowed: bool,
}

/// `.hmc` membrane isolation summary for a candidate kernel.
#[derive(Copy, Clone, Debug)]
pub struct HmcIsolationSummary<'a> {
    pub container_id_hash: u64,
    pub accesses_scene_depth: bool,
    pub allowed_scene_depth: bool,
    pub has_unbounded_buffer_index: bool,
    pub buffer_accesses: &'a [BufferAccess],
}

/// Input bundle evaluated by Rung 2.
#[derive(Copy, Clone, Debug)]
pub struct UniformityArtifact<'a> {
    pub arena: ArenaTypeSummary,
    pub uniformity_ops: &'a [UniformityOp],
    pub max_raymarch_steps: u32,
    pub has_unbounded_loop: bool,
    pub isolation: HmcIsolationSummary<'a>,
}

/// Policy limits enforced by Rung 2.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct UniformityConfig {
    pub max_raymarch_steps: u32,
    pub allow_scene_depth_default: bool,
}

impl Default for UniformityConfig {
    fn default() -> Self {
        Self {
            max_raymarch_steps: DEFAULT_MAX_RAYMARCH_STEPS,
            allow_scene_depth_default: false,
        }
    }
}

impl UniformityConfig {
    #[inline]
    pub const fn is_valid(&self) -> bool {
        self.max_raymarch_steps > 0 && self.max_raymarch_steps <= DEFAULT_MAX_RAYMARCH_STEPS
    }
}

/// Executes deterministic μs-scale Rung 2 arena typing, uniformity, TDR, and isolation checks.
pub fn evaluate_rung2(config: &UniformityConfig, artifact: &UniformityArtifact<'_>) -> RungVerdict {
    let mut penalty_bits = 0u32;
    let mut first_diag = 0u32;
    let mut record = |bit: u32, diag: u32| {
        penalty_bits |= bit;
        if first_diag == 0 {
            first_diag = diag;
        }
    };

    let arena = &artifact.arena;
    if arena.declared_nodes == 0
        || arena.declared_nodes > arena.max_arena_nodes
        || arena.primary_output == ArenaTypeKind::Unknown
        || arena.has_unresolved_type
        || arena.has_forbidden_type_cast
        || arena.has_nan_literal
        || (arena.uses_f16 && !arena.device_supports_f16)
    {
        record(PEN_ARENA_TYPE_INVALID, DIAG_ARENA_TYPE_INVALID);
    }

    let mut lowered_bonus_count = 0u32;
    for op in artifact.uniformity_ops {
        match op.kind {
            DerivativeOpKind::Dpdx
            | DerivativeOpKind::Dpdy
            | DerivativeOpKind::Fwidth
            | DerivativeOpKind::TextureSample => {
                if op.control_flow != UniformityLevel::Uniform
                    && !op.lowered_explicit_grad_or_level
                {
                    record(PEN_UNIFORMITY_VIOLATION, DIAG_NON_UNIFORM_DERIVATIVE);
                } else if op.lowered_explicit_grad_or_level {
                    lowered_bonus_count = lowered_bonus_count.saturating_add(1);
                }
            }
            DerivativeOpKind::TextureSampleGrad | DerivativeOpKind::TextureSampleLevel => {
                lowered_bonus_count = lowered_bonus_count.saturating_add(1);
            }
            DerivativeOpKind::WorkgroupBarrier => {
                if op.control_flow != UniformityLevel::Uniform {
                    record(PEN_UNIFORMITY_VIOLATION, DIAG_NON_UNIFORM_BARRIER);
                }
            }
            DerivativeOpKind::SubgroupBallotOrBroadcast => {
                if op.control_flow == UniformityLevel::Varying {
                    record(PEN_UNIFORMITY_VIOLATION, DIAG_VARYING_SUBGROUP_OP);
                }
            }
        }
    }

    if !config.is_valid()
        || artifact.has_unbounded_loop
        || artifact.max_raymarch_steps > config.max_raymarch_steps
    {
        record(PEN_TDR_CAP_EXCEEDED, DIAG_TDR_CAP_EXCEEDED);
    }

    let iso = &artifact.isolation;
    let scene_depth_permitted = iso.allowed_scene_depth || config.allow_scene_depth_default;
    if iso.accesses_scene_depth && !scene_depth_permitted {
        record(PEN_HMC_ISOLATION_ESCAPE, DIAG_HMC_SCENE_DEPTH_READ);
    }
    if iso.has_unbounded_buffer_index {
        record(PEN_HMC_ISOLATION_ESCAPE, DIAG_HMC_UNBOUNDED_INDEX);
    }
    for acc in iso.buffer_accesses {
        if iso.container_id_hash == 0 || acc.target_container_hash != iso.container_id_hash {
            record(PEN_HMC_ISOLATION_ESCAPE, DIAG_HMC_CROSS_CONTAINER_BUFFER);
        }
        let end = acc.byte_offset.checked_add(acc.access_len);
        if end.is_none_or(|e| e > acc.buffer_capacity) {
            record(PEN_HMC_ISOLATION_ESCAPE, DIAG_HMC_BUFFER_OOB);
        }
        if acc.is_write && !acc.writable_allowed {
            record(PEN_HMC_ISOLATION_ESCAPE, DIAG_HMC_UNAUTHORIZED_WRITE);
        }
    }

    if penalty_bits != 0 {
        return RungVerdict::fail(RungId::Rung2Uniformity, penalty_bits, first_diag, 0);
    }

    let step_ratio = (artifact.max_raymarch_steps as f32) / (config.max_raymarch_steps as f32);
    let step_headroom = (1.0 - step_ratio).clamp(0.0, 1.0);
    let lowering_credit = if lowered_bonus_count > 0 { 0.05 } else { 0.0 };
    let score = clamp_unit_f32(0.80 + 0.15 * step_headroom + lowering_credit);
    RungVerdict::pass(RungId::Rung2Uniformity, score, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_uniformity<'a>(ops: &'a [UniformityOp], access: &'a [BufferAccess]) -> UniformityArtifact<'a> {
        UniformityArtifact {
            arena: ArenaTypeSummary {
                declared_nodes: 64,
                max_arena_nodes: 256,
                primary_output: ArenaTypeKind::Vec4F32,
                has_unresolved_type: false,
                has_forbidden_type_cast: false,
                has_nan_literal: false,
                uses_f16: true,
                device_supports_f16: true,
            },
            uniformity_ops: ops,
            max_raymarch_steps: 31,
            has_unbounded_loop: false,
            isolation: HmcIsolationSummary {
                container_id_hash: 0xABCD_1234,
                accesses_scene_depth: false,
                allowed_scene_depth: false,
                has_unbounded_buffer_index: false,
                buffer_accesses: access,
            },
        }
    }

    #[test]
    fn rung2_passes_valid_and_rejects_uniformity_tdr_and_isolation_violations() {
        let cfg = UniformityConfig::default();
        let good_ops = [
            UniformityOp { kind: DerivativeOpKind::TextureSample, control_flow: UniformityLevel::Uniform, lowered_explicit_grad_or_level: false },
            UniformityOp { kind: DerivativeOpKind::TextureSample, control_flow: UniformityLevel::Varying, lowered_explicit_grad_or_level: true },
            UniformityOp { kind: DerivativeOpKind::TextureSampleGrad, control_flow: UniformityLevel::Varying, lowered_explicit_grad_or_level: true },
            UniformityOp { kind: DerivativeOpKind::SubgroupBallotOrBroadcast, control_flow: UniformityLevel::SubgroupUniform, lowered_explicit_grad_or_level: false },
        ];
        let good_acc = [BufferAccess { target_container_hash: 0xABCD_1234, byte_offset: 64, access_len: 128, buffer_capacity: 1024, is_write: false, writable_allowed: false }];
        assert!(evaluate_rung2(&cfg, &valid_uniformity(&good_ops, &good_acc)).passed);
        assert_eq!(UniformityLevel::Uniform.join(UniformityLevel::Varying), UniformityLevel::Varying);

        let bad_tex = [UniformityOp { kind: DerivativeOpKind::TextureSample, control_flow: UniformityLevel::Varying, lowered_explicit_grad_or_level: false }];
        let r_tex = evaluate_rung2(&cfg, &valid_uniformity(&bad_tex, &good_acc));
        assert!(!r_tex.passed && (r_tex.penalty_bits & PEN_UNIFORMITY_VIOLATION) != 0 && r_tex.diagnostic_code == DIAG_NON_UNIFORM_DERIVATIVE);

        let bad_bar = [UniformityOp { kind: DerivativeOpKind::WorkgroupBarrier, control_flow: UniformityLevel::SubgroupUniform, lowered_explicit_grad_or_level: false }];
        assert_eq!(evaluate_rung2(&cfg, &valid_uniformity(&bad_bar, &good_acc)).diagnostic_code, DIAG_NON_UNIFORM_BARRIER);

        let bad_sg = [UniformityOp { kind: DerivativeOpKind::SubgroupBallotOrBroadcast, control_flow: UniformityLevel::Varying, lowered_explicit_grad_or_level: false }];
        assert_eq!(evaluate_rung2(&cfg, &valid_uniformity(&bad_sg, &good_acc)).diagnostic_code, DIAG_VARYING_SUBGROUP_OP);

        let mut bad_tdr = valid_uniformity(&good_ops, &good_acc);
        bad_tdr.max_raymarch_steps = 32;
        assert_eq!(evaluate_rung2(&cfg, &bad_tdr).diagnostic_code, DIAG_TDR_CAP_EXCEEDED);

        let mut bad_depth = valid_uniformity(&good_ops, &good_acc);
        bad_depth.isolation.accesses_scene_depth = true;
        assert_eq!(evaluate_rung2(&cfg, &bad_depth).diagnostic_code, DIAG_HMC_SCENE_DEPTH_READ);

        let rogue_buf = [BufferAccess { target_container_hash: 0xDEAD_BEEF, byte_offset: 0, access_len: 16, buffer_capacity: 64, is_write: false, writable_allowed: false }];
        assert_eq!(evaluate_rung2(&cfg, &valid_uniformity(&good_ops, &rogue_buf)).diagnostic_code, DIAG_HMC_CROSS_CONTAINER_BUFFER);

        let oob_buf = [BufferAccess { target_container_hash: 0xABCD_1234, byte_offset: u64::MAX - 4, access_len: 16, buffer_capacity: u64::MAX, is_write: false, writable_allowed: false }];
        assert_eq!(evaluate_rung2(&cfg, &valid_uniformity(&good_ops, &oob_buf)).diagnostic_code, DIAG_HMC_BUFFER_OOB);

        let wr_buf = [BufferAccess { target_container_hash: 0xABCD_1234, byte_offset: 0, access_len: 16, buffer_capacity: 64, is_write: true, writable_allowed: false }];
        assert_eq!(evaluate_rung2(&cfg, &valid_uniformity(&good_ops, &wr_buf)).diagnostic_code, DIAG_HMC_UNAUTHORIZED_WRITE);

        let mut bad_arena = valid_uniformity(&good_ops, &good_acc);
        bad_arena.arena.device_supports_f16 = false;
        assert!((evaluate_rung2(&cfg, &bad_arena).penalty_bits & PEN_ARENA_TYPE_INVALID) != 0);
    }
}
