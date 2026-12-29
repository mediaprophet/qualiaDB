//! Per-adapter GPU residency isolation and multi-GPU execution strategy scheduler (`WP-SOTA-21`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Human-rights, fiduciary, guardianship, and human-agency vocabulary exclusively.
//! Zero hardcoded caps on adapter or display counts; naive AFR is disallowed fail-closed.

pub mod frame_graph_affinity;
pub mod residency;
pub mod scheduler;
#[cfg(test)]
mod tests;

use core::fmt;
use serde::{Deserialize, Serialize};

pub use residency::{
    AdapterScopedHandle, CrossAdapterFence, DeterministicStagingShare, ExternalSurfaceShare,
    GpuAdapterConfig, GpuResidencyContext, SharedImmutableMaster, SharedSurfaceDescriptor,
};
pub use scheduler::{
    CrossAdapterPresentReceipt, ExposureSummary40B, MultiGpuScheduler, OffloadEpochSnapshot,
    OffloadTaskKind, PerDisplayAssignment, SplitFrameTilePlan, OUT07_MULTI_FRUSTUM_MODE_U32,
};

/// Explicit intra-host multi-GPU execution strategy (wire-compatible with `anvil-core`).
///
/// Naive Alternate-Frame Rendering (AFR) is intentionally omitted and rejected fail-closed
/// by [`Self::parse_tag`] because it corrupts temporal TAA/GTAO/DDGI history and adds latency.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MultiGpuStrategy {
    #[default]
    PerDisplayAffinity = 0,
    CrossAdapterPresent = 1,
    SplitFrameTile = 2,
    HeterogeneousOffload = 3,
}

impl MultiGpuStrategy {
    pub const fn as_canonical_tag(self) -> &'static str {
        match self {
            Self::PerDisplayAffinity => "per-display-affinity",
            Self::CrossAdapterPresent => "cross-adapter-present",
            Self::SplitFrameTile => "split-frame-tile",
            Self::HeterogeneousOffload => "heterogeneous-offload",
        }
    }

    /// Parses a strategy tag fail-closed, rejecting any naive AFR variant.
    pub fn parse_tag(raw: &str) -> Result<Self, MultiGpuError> {
        let s = raw.trim();
        let afr_aliases = [
            "afr",
            "alternate_frame_rendering",
            "alternate-frame-rendering",
            "alternateframerendering",
            "naive_afr",
            "naive-afr",
        ];
        if afr_aliases.iter().any(|a| s.eq_ignore_ascii_case(a)) {
            return Err(MultiGpuError::NaiveAfrDisallowed);
        }
        if matches_ci(s, &["per-display-affinity", "per_display_affinity", "perdisplayaffinity"]) {
            Ok(Self::PerDisplayAffinity)
        } else if matches_ci(
            s,
            &["cross-adapter-present", "cross_adapter_present", "crossadapterpresent"],
        ) {
            Ok(Self::CrossAdapterPresent)
        } else if matches_ci(s, &["split-frame-tile", "split_frame_tile", "splitframetile"]) {
            Ok(Self::SplitFrameTile)
        } else if matches_ci(
            s,
            &["heterogeneous-offload", "heterogeneous_offload", "heterogeneousoffload"],
        ) {
            Ok(Self::HeterogeneousOffload)
        } else {
            Err(MultiGpuError::UnknownMultiGpuStrategy)
        }
    }
}

fn matches_ci(input: &str, candidates: &[&str]) -> bool {
    candidates.iter().any(|c| input.eq_ignore_ascii_case(c))
}

/// Fail-closed error surface for multi-GPU residency isolation and scheduling.
#[derive(Clone, Debug, PartialEq)]
pub enum MultiGpuError {
    NaiveAfrDisallowed,
    UnknownMultiGpuStrategy,
    CrossAdapterHandleLeak {
        handle_adapter_id: String,
        handle_adapter_index: u32,
        target_adapter_id: String,
        target_adapter_index: u32,
    },
    MasterIntegrityMismatch {
        expected_hex: String,
        actual_hex: String,
    },
    AdapterNotFound {
        adapter_index: u32,
    },
    DuplicateAdapter {
        adapter_id: String,
        adapter_index: u32,
    },
    EmptyAdapterSet,
    VramBudgetExceeded {
        adapter_id: String,
        requested_bytes: u64,
        available_bytes: u64,
    },
    TimelineNotMonotonic {
        adapter_id: String,
        current: u64,
        attempted: u64,
    },
    TimelineWaitUnsatisfied {
        required: u64,
        current: u64,
    },
    InvalidEmaGpuMs {
        adapter_id: String,
        ema_gpu_ms: f64,
    },
    InvalidSplitFrameExtent {
        width_px: u32,
        guard_band_px: u32,
        adapter_count: usize,
    },
    ExternalSurfaceMissing {
        surface_id: String,
    },
    ExternalSurfaceSizeMismatch {
        expected_bytes: usize,
        actual_bytes: usize,
    },
    OffloadEpochNotMonotonic {
        worker_adapter_index: u32,
        current_epoch: u64,
        attempted_epoch: u64,
    },
    InvalidDisplayRig {
        detail: &'static str,
    },
}

impl fmt::Display for MultiGpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NaiveAfrDisallowed => {
                write!(f, "naive Alternate-Frame Rendering (AFR) is disallowed fail-closed")
            }
            Self::UnknownMultiGpuStrategy => write!(f, "unknown multi-GPU strategy tag"),
            Self::CrossAdapterHandleLeak {
                handle_adapter_id,
                handle_adapter_index,
                target_adapter_id,
                target_adapter_index,
            } => write!(
                f,
                "cross-adapter handle leak blocked: handle belongs to {handle_adapter_id}#{handle_adapter_index}, attempted use on {target_adapter_id}#{target_adapter_index}"
            ),
            Self::MasterIntegrityMismatch { expected_hex, actual_hex } => {
                write!(f, "immutable master SHA-256 mismatch: expected {expected_hex}, got {actual_hex}")
            }
            Self::AdapterNotFound { adapter_index } => {
                write!(f, "adapter index #{adapter_index} not registered in scheduler")
            }
            Self::DuplicateAdapter { adapter_id, adapter_index } => {
                write!(f, "duplicate adapter registration {adapter_id}#{adapter_index}")
            }
            Self::EmptyAdapterSet => write!(f, "multi-GPU scheduler requires at least one adapter"),
            Self::VramBudgetExceeded { adapter_id, requested_bytes, available_bytes } => write!(
                f,
                "adapter `{adapter_id}` VRAM budget exceeded: requested {requested_bytes} B > available {available_bytes} B"
            ),
            Self::TimelineNotMonotonic { adapter_id, current, attempted } => write!(
                f,
                "adapter `{adapter_id}` timeline must advance monotonically ({attempted} <= {current})"
            ),
            Self::TimelineWaitUnsatisfied { required, current } => {
                write!(f, "timeline wait unsatisfied: required {required}, current {current}")
            }
            Self::InvalidEmaGpuMs { adapter_id, ema_gpu_ms } => {
                write!(f, "adapter `{adapter_id}` has invalid ema_gpu_ms {ema_gpu_ms}")
            }
            Self::InvalidSplitFrameExtent { width_px, guard_band_px, adapter_count } => write!(
                f,
                "invalid split-frame extent: width={width_px}, guard_band={guard_band_px}, adapters={adapter_count}"
            ),
            Self::ExternalSurfaceMissing { surface_id } => {
                write!(f, "external shared surface `{surface_id}` not found")
            }
            Self::ExternalSurfaceSizeMismatch { expected_bytes, actual_bytes } => write!(
                f,
                "external surface size mismatch: expected {expected_bytes} B, got {actual_bytes} B"
            ),
            Self::OffloadEpochNotMonotonic { worker_adapter_index, current_epoch, attempted_epoch } => {
                write!(
                    f,
                    "offload worker #{worker_adapter_index} epoch must advance monotonically ({attempted_epoch} <= {current_epoch})"
                )
            }
            Self::InvalidDisplayRig { detail } => write!(f, "invalid multi-GPU rig: {detail}"),
        }
    }
}

impl std::error::Error for MultiGpuError {}

/// Telemetry summary serialized into `render_pass_trace.json` for multi-GPU honesty audits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiGpuTelemetrySummary {
    pub strategy: String,
    pub adapter_count: usize,
    pub total_display_count: usize,
    pub master_sha256_hex: String,
    pub seam_safe_multi_display: bool,
    pub simulated_cross_adapter: bool,
    pub cross_adapter_handle_leaks: u64,
}
