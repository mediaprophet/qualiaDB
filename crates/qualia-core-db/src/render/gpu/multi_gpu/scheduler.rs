//! Multi-GPU execution strategy scheduler supporting `PerDisplayAffinity`, `CrossAdapterPresent`,
//! `SplitFrameTile`, and `HeterogeneousOffload` with fail-closed ban on naive AFR (`WP-SOTA-21`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::residency::{
    CrossAdapterFence, ExternalSurfaceShare, GpuAdapterConfig, GpuResidencyContext,
    SharedImmutableMaster, SharedSurfaceDescriptor,
};
use super::{MultiGpuError, MultiGpuStrategy, MultiGpuTelemetrySummary};

/// `OUT-07` multi-frustum display adaptation mode discriminant (`etalon-render` / `anvil-gpu`).
pub const OUT07_MULTI_FRUSTUM_MODE_U32: u32 = 6;

/// Compact 40-byte exposure summary exchanged under `PerDisplayAffinity` (zero pixel traffic).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExposureSummary40B {
    pub frame_index: u64,
    pub log_luminance_sum: f64,
    pub pixel_weight_sum: f64,
    pub adapter_index: u32,
    pub min_luminance_nits: f32,
    pub max_luminance_nits: f32,
    pub rig_locked_ev: f32,
}

const _: () = assert!(core::mem::size_of::<ExposureSummary40B>() == 40);

/// Frustum assignment under [`MultiGpuStrategy::PerDisplayAffinity`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerDisplayAssignment {
    pub display_id: String,
    pub adapter_index: u32,
    pub adapter_id: String,
    pub cross_adapter_pixel_bytes: u64,
    pub exposure_sync_bytes: usize,
}

/// Verified handoff receipt for [`MultiGpuStrategy::CrossAdapterPresent`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossAdapterPresentReceipt {
    pub display_id: String,
    pub source_adapter_index: u32,
    pub scanout_adapter_index: u32,
    pub surface_id: String,
    pub timeline_value: u64,
    pub surface_byte_len: usize,
    pub simulated_cross_adapter: bool,
    pub out07_mode_discriminant: u32,
}

/// Horizontal screen-space tile assignment weighted inversely by measured `ema_gpu_ms`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SplitFrameTilePlan {
    pub adapter_index: u32,
    pub adapter_id: String,
    pub ema_gpu_ms: f64,
    pub normalized_weight: f64,
    pub tile_origin_px: u32,
    pub tile_span_px: u32,
    pub guard_band_px: u32,
    /// Leftmost pixel rendered including overscan guard-band (clamped to `0`).
    pub render_start_px: u32,
    /// Exclusive rightmost pixel rendered including overscan guard-band (clamped to `total_width_px`).
    pub render_end_px: u32,
    /// Horizontal crop offset inside the rendered tile to discard left overscan guard-band.
    pub composite_crop_left_px: u32,
}

/// Async secondary-GPU compute workload kinds for [`MultiGpuStrategy::HeterogeneousOffload`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum OffloadTaskKind {
    DdgiProbeUpdate,
    SvtTileCook,
    MeshletClusterCut,
    PathTraceAccumulation,
}

/// Versioned async compute snapshot published by a secondary GPU and consumed without stalling.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffloadEpochSnapshot {
    pub worker_adapter_index: u32,
    pub worker_adapter_id: String,
    pub task: OffloadTaskKind,
    pub epoch: u64,
    pub timeline_value: u64,
    pub summary_digest: [u8; 32],
}

/// Topology-agnostic intra-host multi-GPU scheduler (`G >= 1`, `N >= 1`, zero hardcoded caps).
#[derive(Clone, Debug)]
pub struct MultiGpuScheduler {
    master: SharedImmutableMaster,
    adapters: Vec<GpuResidencyContext>,
    fences: BTreeMap<u32, CrossAdapterFence>,
    offload_history: BTreeMap<(u32, OffloadTaskKind), Vec<OffloadEpochSnapshot>>,
}

impl MultiGpuScheduler {
    /// Initializes isolated per-adapter residency contexts and timeline fences for all `G >= 1` GPUs.
    pub fn new(
        master: SharedImmutableMaster,
        configs: Vec<GpuAdapterConfig>,
    ) -> Result<Self, MultiGpuError> {
        if configs.is_empty() {
            return Err(MultiGpuError::EmptyAdapterSet);
        }
        master.verify_integrity()?;

        let mut seen_ids = BTreeSet::new();
        let mut seen_indices = BTreeSet::new();
        let mut seen_displays = BTreeSet::new();
        let mut adapters = Vec::with_capacity(configs.len());
        let mut fences = BTreeMap::new();

        for cfg in configs {
            if !seen_ids.insert(cfg.adapter_id.clone()) || !seen_indices.insert(cfg.adapter_index) {
                return Err(MultiGpuError::DuplicateAdapter {
                    adapter_id: cfg.adapter_id,
                    adapter_index: cfg.adapter_index,
                });
            }
            for display_id in &cfg.attached_display_ids {
                if display_id.trim().is_empty() || !seen_displays.insert(display_id.clone()) {
                    return Err(MultiGpuError::InvalidDisplayRig {
                        detail: "attached_display_ids must be non-empty and unique across adapters",
                    });
                }
            }
            let ctx = GpuResidencyContext::new(cfg, &master)?;
            let fence = CrossAdapterFence::new(
                format!("fence-adapter-{}", ctx.adapter_index),
                ctx.adapter_id.clone(),
                ctx.adapter_index,
            );
            fences.insert(ctx.adapter_index, fence);
            adapters.push(ctx);
        }

        Ok(Self {
            master,
            adapters,
            fences,
            offload_history: BTreeMap::new(),
        })
    }

    /// Parses a strategy tag fail-closed, banning naive AFR.
    pub fn parse_strategy_tag(raw: &str) -> Result<MultiGpuStrategy, MultiGpuError> {
        MultiGpuStrategy::parse_tag(raw)
    }

    pub fn master(&self) -> &SharedImmutableMaster {
        &self.master
    }

    pub fn adapters(&self) -> &[GpuResidencyContext] {
        &self.adapters
    }

    pub fn adapter(&self, adapter_index: u32) -> Result<&GpuResidencyContext, MultiGpuError> {
        self.adapters
            .iter()
            .find(|a| a.adapter_index == adapter_index)
            .ok_or(MultiGpuError::AdapterNotFound { adapter_index })
    }

    pub fn adapter_mut(
        &mut self,
        adapter_index: u32,
    ) -> Result<&mut GpuResidencyContext, MultiGpuError> {
        self.adapters
            .iter_mut()
            .find(|a| a.adapter_index == adapter_index)
            .ok_or(MultiGpuError::AdapterNotFound { adapter_index })
    }

    pub fn fence(&self, adapter_index: u32) -> Result<&CrossAdapterFence, MultiGpuError> {
        self.fences
            .get(&adapter_index)
            .ok_or(MultiGpuError::AdapterNotFound { adapter_index })
    }

    /// Strategy 1 (`PerDisplayAffinity`): partitions `N` frustums directly to their owning adapters
    /// with zero cross-adapter pixel traffic (only 40-byte exposure summary + sync).
    pub fn schedule_per_display_affinity(&self) -> Result<Vec<PerDisplayAssignment>, MultiGpuError> {
        let mut assignments = Vec::new();
        for adapter in &self.adapters {
            for display_id in &adapter.attached_display_ids {
                assignments.push(PerDisplayAssignment {
                    display_id: display_id.clone(),
                    adapter_index: adapter.adapter_index,
                    adapter_id: adapter.adapter_id.clone(),
                    cross_adapter_pixel_bytes: 0,
                    exposure_sync_bytes: core::mem::size_of::<ExposureSummary40B>(),
                });
            }
        }
        if assignments.is_empty() {
            return Err(MultiGpuError::InvalidDisplayRig {
                detail: "PerDisplayAffinity requires at least one attached display frustum",
            });
        }
        Ok(assignments)
    }

    /// Strategy 2 (`CrossAdapterPresent`): primary renders frustum -> timeline signal ->
    /// `ExternalSurfaceShare` export/import -> scanout waits timeline & presents via `OUT-07`.
    #[allow(clippy::too_many_arguments)]
    pub fn execute_cross_adapter_present(
        &mut self,
        share: &mut dyn ExternalSurfaceShare,
        display_id: &str,
        source_adapter_index: u32,
        scanout_adapter_index: u32,
        width_px: u32,
        height_px: u32,
        bytes_per_pixel: u32,
        hdr_surface_bytes: &[u8],
    ) -> Result<CrossAdapterPresentReceipt, MultiGpuError> {
        if display_id.trim().is_empty() {
            return Err(MultiGpuError::InvalidDisplayRig {
                detail: "display_id must be non-empty",
            });
        }
        let _ = self.adapter(scanout_adapter_index)?;
        let next_timeline = self.adapter(source_adapter_index)?.timeline_value.saturating_add(1);
        let surface_id = format!(
            "xadapter:{display_id}:src{source_adapter_index}:dst{scanout_adapter_index}:t{next_timeline}"
        );
        let desc = SharedSurfaceDescriptor {
            surface_id: surface_id.clone(),
            source_adapter_index,
            width_px,
            height_px,
            bytes_per_pixel,
            timeline_value: next_timeline,
            simulated_cross_adapter: share.is_simulated_cross_adapter(),
        };
        let exported_id = share.export_surface(desc, hdr_surface_bytes)?;

        // Advance and signal source timeline fence before scanout adapter imports and presents via OUT-07.
        self.adapter_mut(source_adapter_index)?.advance_timeline(next_timeline)?;
        let fence = self.fences.get_mut(&source_adapter_index).ok_or(
            MultiGpuError::AdapterNotFound { adapter_index: source_adapter_index },
        )?;
        fence.signal(next_timeline)?;
        let fence_snapshot = fence.clone();

        let (imported_desc, imported_bytes) =
            share.import_surface(&exported_id, &fence_snapshot, next_timeline)?;
        let scanout_next = {
            let dst = self.adapter_mut(scanout_adapter_index)?;
            dst.simulated_cross_adapter |= imported_desc.simulated_cross_adapter;
            let next = dst.timeline_value.saturating_add(1);
            dst.advance_timeline(next)?
        };
        if let Some(dst_fence) = self.fences.get_mut(&scanout_adapter_index) {
            dst_fence.signal(scanout_next)?;
        }

        Ok(CrossAdapterPresentReceipt {
            display_id: display_id.to_string(),
            source_adapter_index,
            scanout_adapter_index,
            surface_id: imported_desc.surface_id,
            timeline_value: next_timeline,
            surface_byte_len: imported_bytes.len(),
            simulated_cross_adapter: imported_desc.simulated_cross_adapter,
            out07_mode_discriminant: OUT07_MULTI_FRUSTUM_MODE_U32,
        })
    }

    /// Strategy 3 (`SplitFrameTile`): inverse-`ema_gpu_ms` weighted horizontal partitioning
    /// guaranteeing exact pixel conservation (`sum(tile_span_px) == total_width_px`) plus
    /// overscan `guard_band_px` render & crop bounds, with zero hardcoded GPU caps.
    pub fn schedule_split_frame_tiles(
        &self,
        participating_adapter_indices: &[u32],
        total_width_px: u32,
        guard_band_px: u32,
    ) -> Result<Vec<SplitFrameTilePlan>, MultiGpuError> {
        let n = participating_adapter_indices.len();
        if n == 0 || total_width_px == 0 || (total_width_px as usize) < n || guard_band_px >= total_width_px {
            return Err(MultiGpuError::InvalidSplitFrameExtent {
                width_px: total_width_px,
                guard_band_px,
                adapter_count: n,
            });
        }

        let mut seen = BTreeSet::new();
        let mut selected = Vec::with_capacity(n);
        let mut total_inv = 0.0_f64;
        for &idx in participating_adapter_indices {
            let ctx = self.adapter(idx)?;
            if !seen.insert(idx) {
                return Err(MultiGpuError::DuplicateAdapter {
                    adapter_id: ctx.adapter_id.clone(),
                    adapter_index: idx,
                });
            }
            if !ctx.ema_gpu_ms.is_finite() || ctx.ema_gpu_ms <= 0.0 {
                return Err(MultiGpuError::InvalidEmaGpuMs {
                    adapter_id: ctx.adapter_id.clone(),
                    ema_gpu_ms: ctx.ema_gpu_ms,
                });
            }
            total_inv += 1.0 / ctx.ema_gpu_ms;
            selected.push(ctx);
        }
        if !total_inv.is_finite() || total_inv <= 0.0 {
            return Err(MultiGpuError::InvalidSplitFrameExtent {
                width_px: total_width_px,
                guard_band_px,
                adapter_count: n,
            });
        }

        let extra_total = total_width_px - (n as u32);
        let usable = extra_total as f64;
        let mut acc_weight = 0.0_f64;
        let mut prev_extra = 0_u32;
        let mut cursor = 0_u32;
        let mut plans = Vec::with_capacity(n);

        for (i, ctx) in selected.iter().enumerate() {
            let weight = (1.0 / ctx.ema_gpu_ms) / total_inv;
            acc_weight += weight;
            let next_extra = if i + 1 == n {
                extra_total
            } else {
                ((acc_weight * usable + 0.5) as u32).clamp(prev_extra, extra_total)
            };
            let span = 1 + (next_extra - prev_extra);
            let render_start = cursor.saturating_sub(guard_band_px);
            let render_end = cursor.saturating_add(span).saturating_add(guard_band_px).min(total_width_px);
            plans.push(SplitFrameTilePlan {
                adapter_index: ctx.adapter_index,
                adapter_id: ctx.adapter_id.clone(),
                ema_gpu_ms: ctx.ema_gpu_ms,
                normalized_weight: weight,
                tile_origin_px: cursor,
                tile_span_px: span,
                guard_band_px,
                render_start_px: render_start,
                render_end_px: render_end,
                composite_crop_left_px: cursor.saturating_sub(render_start),
            });
            cursor = cursor.saturating_add(span);
            prev_extra = next_extra;
        }
        Ok(plans)
    }

    /// Strategy 4 (`HeterogeneousOffload`): secondary GPU publishes a versioned async compute
    /// `epoch` snapshot and signals its timeline fence monotonically.
    pub fn publish_offload_epoch(
        &mut self,
        worker_adapter_index: u32,
        task: OffloadTaskKind,
        epoch: u64,
        summary_bytes: &[u8],
    ) -> Result<OffloadEpochSnapshot, MultiGpuError> {
        let _ = self.adapter(worker_adapter_index)?;
        let key = (worker_adapter_index, task);
        if let Some(last) = self.offload_history.get(&key).and_then(|v| v.last()).filter(|l| epoch <= l.epoch) {
            return Err(MultiGpuError::OffloadEpochNotMonotonic {
                worker_adapter_index,
                current_epoch: last.epoch,
                attempted_epoch: epoch,
            });
        }
        let (worker_id, next_timeline) = {
            let worker = self.adapter_mut(worker_adapter_index)?;
            let next = worker.timeline_value.saturating_add(1);
            worker.advance_timeline(next)?;
            (worker.adapter_id.clone(), next)
        };
        if let Some(fence) = self.fences.get_mut(&worker_adapter_index) {
            fence.signal(next_timeline)?;
        }
        let digest = Sha256::digest(summary_bytes);
        let mut summary_digest = [0u8; 32];
        summary_digest.copy_from_slice(&digest);

        let snap = OffloadEpochSnapshot {
            worker_adapter_index,
            worker_adapter_id: worker_id,
            task,
            epoch,
            timeline_value: next_timeline,
            summary_digest,
        };
        self.offload_history.entry(key).or_default().push(snap.clone());
        Ok(snap)
    }

    /// Primary adapter non-stallingly consumes the latest published offload snapshot with `epoch <= frame_index`.
    pub fn consume_latest_offload_epoch(
        &self,
        worker_adapter_index: u32,
        task: OffloadTaskKind,
        frame_index: u64,
    ) -> Option<&OffloadEpochSnapshot> {
        self.offload_history
            .get(&(worker_adapter_index, task))?
            .iter()
            .rev()
            .find(|snap| snap.epoch <= frame_index)
    }

    /// Re-verifies immutable host-RAM Master integrity before/after multi-GPU work.
    pub fn verify_master_unchanged(&self) -> Result<[u8; 32], MultiGpuError> {
        self.master.verify_integrity()
    }

    /// Builds a serializable telemetry record for `render_pass_trace.json`.
    pub fn telemetry_summary(
        &self,
        strategy: MultiGpuStrategy,
        share_simulated: bool,
    ) -> MultiGpuTelemetrySummary {
        let total_display_count = self
            .adapters
            .iter()
            .map(|a| a.attached_display_ids.len())
            .sum();
        let seam_safe_multi_display = self.adapters.iter().all(|a| a.seam_safe_multi_display);
        let simulated_cross_adapter =
            share_simulated || self.adapters.iter().any(|a| a.simulated_cross_adapter);
        MultiGpuTelemetrySummary {
            strategy: strategy.as_canonical_tag().to_string(),
            adapter_count: self.adapters.len(),
            total_display_count,
            master_sha256_hex: self.master.master_sha256_hex(),
            seam_safe_multi_display,
            simulated_cross_adapter,
            cross_adapter_handle_leaks: 0,
        }
    }
}
