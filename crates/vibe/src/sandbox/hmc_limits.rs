// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Compile-time `.hmc` execution quota types, identifier/buffer guards, and
//! conservative worst-case nested-loop verification.

use crate::sandbox::{DcProvHeader, HmcSandboxError};
use crate::unicode_ident::is_bidi_control;
use std::collections::BTreeSet;

pub const HARD_MAX_STATIC_LOOP_BOUND: u32 = 16_384;
pub const HARD_MAX_INSTRUCTIONS: u32 = 1_000_000;
pub const HARD_MAX_NESTING_DEPTH: u32 = 32;
pub const HARD_MAX_WORKGROUP_BYTES: u32 = 65_536;
pub const MAX_ALLOWED_BUFFERS: usize = 128;
pub const MAX_HEADER_VALUE_LEN: usize = 512;
pub const MAX_SOURCE_BYTES: usize = 4 * 1024 * 1024;
pub(crate) const SCENE_EXTERNAL_OWNER: &str = "scene::external";

/// Compile-time resource and isolation ceilings for an `.hmc` container shader/script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HmcExecutionQuota {
    pub max_static_loop_bound: u32,
    pub max_instructions: u32,
    pub max_nesting_depth: u32,
    pub max_workgroup_bytes: u32,
    pub allowed_buffers: BTreeSet<String>,
    pub container_id: String,
}

impl HmcExecutionQuota {
    /// Enforce hard finite non-zero ceilings and clean container/buffer identifiers.
    pub fn validate(&self) -> Result<(), HmcSandboxError> {
        check_text("container_id", &self.container_id, false)?;
        for (field, val, max) in [
            ("max_static_loop_bound", self.max_static_loop_bound, HARD_MAX_STATIC_LOOP_BOUND),
            ("max_instructions", self.max_instructions, HARD_MAX_INSTRUCTIONS),
            ("max_nesting_depth", self.max_nesting_depth, HARD_MAX_NESTING_DEPTH),
            ("max_workgroup_bytes", self.max_workgroup_bytes, HARD_MAX_WORKGROUP_BYTES),
        ] {
            if val == 0 || val > max {
                return Err(HmcSandboxError::InvalidQuota {
                    field,
                    detail: format!("must be in 1..={max}"),
                });
            }
        }
        if self.allowed_buffers.len() > MAX_ALLOWED_BUFFERS {
            return Err(HmcSandboxError::InvalidQuota {
                field: "allowed_buffers",
                detail: format!("exceeds {MAX_ALLOWED_BUFFERS}"),
            });
        }
        for buf in &self.allowed_buffers {
            check_text("allowed_buffers", buf, false)?;
            if is_forbidden_buffer_name(buf) {
                return Err(HmcSandboxError::ForbiddenSceneBufferEscape {
                    buffer: buf.clone(),
                });
            }
        }
        Ok(())
    }
}

/// Access mode requested for a container-scoped buffer or storage-texture binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HmcBufferAccessMode {
    Read,
    Write,
    ReadWrite,
}

/// Buffer or resource binding declared inside an `.hmc` shader or VibeScript module.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HmcBufferAccess {
    pub buffer_name: String,
    pub owner_container_id: String,
    pub mode: HmcBufferAccessMode,
}

/// Static iteration bound record for a loop construct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HmcLoopBound {
    pub label: String,
    pub static_bound: Option<u32>,
    pub shape_derived: bool,
}

/// Verified static summary of an `.hmc` shader or VibeScript kernel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HmcProgramSummary {
    pub container_id: String,
    pub instructions: u32,
    /// Inter-procedural DAG worst-case instruction estimate populated by `scan_shader_or_vibe_source`.
    pub worst_case_instructions: Option<u32>,
    pub nesting_depth: u32,
    pub workgroup_bytes: u32,
    pub loops: Vec<HmcLoopBound>,
    pub buffer_accesses: Vec<HmcBufferAccess>,
    pub prov_header: DcProvHeader,
}

/// Verify an `.hmc` program summary against its execution quota (fail-closed).
pub fn verify_hmc_quota(
    quota: &HmcExecutionQuota,
    program: &HmcProgramSummary,
) -> Result<(), HmcSandboxError> {
    verify_hmc_quota_inner(quota, program, None)
}

pub(crate) fn verify_hmc_quota_inner(
    quota: &HmcExecutionQuota,
    program: &HmcProgramSummary,
    scanned_wc_cost: Option<u32>,
) -> Result<(), HmcSandboxError> {
    quota.validate()?;
    check_text("container_id", &program.container_id, false)?;
    if program.container_id != quota.container_id {
        return Err(HmcSandboxError::ContainerIdMismatch {
            expected: quota.container_id.clone(),
            actual: program.container_id.clone(),
        });
    }
    program.prov_header.validate()?;
    if program.nesting_depth > quota.max_nesting_depth {
        return Err(HmcSandboxError::NestingDepthExceeded {
            depth: program.nesting_depth,
            limit: quota.max_nesting_depth,
        });
    }
    if !program.loops.is_empty() && program.nesting_depth == 0 {
        return Err(HmcSandboxError::InvalidSummary {
            detail: "non-empty loops require nesting_depth >= 1".into(),
        });
    }
    if program.workgroup_bytes > quota.max_workgroup_bytes {
        return Err(HmcSandboxError::WorkgroupLimitExceeded {
            bytes: program.workgroup_bytes,
            limit: quota.max_workgroup_bytes,
        });
    }
    if program.instructions > quota.max_instructions {
        return Err(HmcSandboxError::InstructionLimitExceeded {
            estimated: program.instructions,
            limit: quota.max_instructions,
        });
    }
    let mut bounds = Vec::with_capacity(program.loops.len());
    for lp in &program.loops {
        let bound = lp.static_bound.ok_or_else(|| HmcSandboxError::UnboundedLoop {
            label: lp.label.clone(),
        })?;
        if bound == 0 {
            return Err(HmcSandboxError::ZeroLoopBound {
                label: lp.label.clone(),
            });
        }
        if bound > quota.max_static_loop_bound {
            return Err(HmcSandboxError::LoopBoundExceeded {
                label: lp.label.clone(),
                bound,
                limit: quota.max_static_loop_bound,
            });
        }
        bounds.push(bound);
    }
    let estimated = if let Some(wc) = scanned_wc_cost.or(program.worst_case_instructions) {
        if wc < program.instructions || bounds.iter().any(|&b| wc < b) {
            return Err(HmcSandboxError::InvalidSummary {
                detail: "worst_case_instructions must be >= instructions and every loop bound".into(),
            });
        }
        wc
    } else {
        // Sort descending and sum products of `nesting_depth`-sized chunks for a conservative multiplier.
        bounds.sort_unstable_by(|a, b| b.cmp(a));
        let loop_iters: u32 = if bounds.is_empty() {
            1
        } else {
            let chunk_size = (program.nesting_depth as usize).max(1);
            bounds
                .chunks(chunk_size)
                .try_fold(0u32, |sum, chunk| {
                    let prod = chunk.iter().try_fold(1u32, |p, &b| p.checked_mul(b))?;
                    sum.checked_add(prod)
                })
                .ok_or(HmcSandboxError::InstructionOverflow)?
        };
        program
            .instructions
            .checked_mul(loop_iters.max(1))
            .ok_or(HmcSandboxError::InstructionOverflow)?
    };
    if estimated > quota.max_instructions {
        return Err(HmcSandboxError::InstructionLimitExceeded {
            estimated,
            limit: quota.max_instructions,
        });
    }
    for acc in &program.buffer_accesses {
        check_text("buffer_name", &acc.buffer_name, false)?;
        check_text("owner_container_id", &acc.owner_container_id, false)?;
        if is_forbidden_buffer_name(&acc.buffer_name)
            || acc.owner_container_id == SCENE_EXTERNAL_OWNER
        {
            return Err(HmcSandboxError::ForbiddenSceneBufferEscape {
                buffer: acc.buffer_name.clone(),
            });
        }
        if acc.owner_container_id != quota.container_id {
            return Err(HmcSandboxError::OutOfContainerBufferAccess {
                buffer: acc.buffer_name.clone(),
                owner: acc.owner_container_id.clone(),
                expected_container: quota.container_id.clone(),
            });
        }
        if !quota.allowed_buffers.contains(&acc.buffer_name) {
            return Err(HmcSandboxError::DisallowedBufferAccess {
                buffer: acc.buffer_name.clone(),
            });
        }
    }
    Ok(())
}

pub(crate) fn is_wgsl_nl(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{000B}' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
    )
}

pub(crate) fn check_text(
    field: &'static str,
    val: &str,
    is_header: bool,
) -> Result<(), HmcSandboxError> {
    if val.trim().is_empty() || val.len() > MAX_HEADER_VALUE_LEN {
        let detail = format!("must be 1..={MAX_HEADER_VALUE_LEN} bytes");
        return Err(if is_header {
            HmcSandboxError::InvalidHeaderField { field, detail }
        } else {
            HmcSandboxError::InvalidQuota { field, detail }
        });
    }
    let bad_ctrl = val
        .chars()
        .any(|c| c.is_control() || is_bidi_control(c) || c == '\u{2028}' || c == '\u{2029}');
    if bad_ctrl || (is_header && (val.contains("/*") || val.contains("*/"))) {
        return Err(HmcSandboxError::HeaderInjectionDetected { field });
    }
    Ok(())
}

pub(crate) fn is_forbidden_buffer_name(name: &str) -> bool {
    let l = name.trim().to_ascii_lowercase();
    matches!(
        l.as_str(),
        "scene_depth"
            | "scene.depth"
            | "scene-depth"
            | "global_depth"
            | "host_depth"
            | "parent_depth"
            | "external_depth"
            | "framebuffer_depth"
            | "zbuffer_global"
            | "depth_buffer"
            | "depth_tap"
            | "foreign_buffer"
            | "foreign_read"
            | "parent_buffer"
            | "scene_color"
            | "swapchain"
    ) || ["scene::", "host::", "parent::", "foreign::"]
        .iter()
        .any(|p| l.starts_with(p))
}
