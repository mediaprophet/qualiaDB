//! `WP-SOTA-22` Phase 2a: 2-Stage Hierarchical Kahan Exposure Lock (`GPU -> Host -> Coordinator`),
//! Fault-Isolated `ClusterSyncPolicy` (`StrictGenlock` / `SoftPace` / `HeadlessTilePool`),
//! `ClusterSyncCoordinator`, `ClusterSyncTelemetry`, and `< 1 LSB` Seam Gate.
//!
//! Zero hardcoded ceilings on host count (`K`), GPU count (`G`), display count (`N`), or tiles.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::packet::{
    is_zero_digest, validate_sun_and_camera, AuthenticatedSyncFrame, ClockSyncLadder,
    ClusterSyncError, ClusterSyncPolicy, FrameSyncPacket, QecpSyncSessionKey, SyncDispatchResult,
    FRAME_SYNC_PACKET_MAX_BYTES, FRAME_SYNC_VERSION, FRAME_SYNC_WIRE_BYTES,
};

/// Strict SOTA multi-frustum boundary gate (`<= 0.002` linear, strictly `< 1/255` = 1 LSB in 8-bit).
pub const SEAM_GATE_MAX_DELTA_LINEAR: f32 = 0.002;

/// Associative per-GPU or per-host luminance histogram summary for 2-stage exposure locking.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExposureHistogramSummary {
    pub log_luma_sum: f64,
    pub weight_sum: f64,
    pub min_log_luma: f32,
    pub max_log_luma: f32,
    pub sample_count: u64,
}

impl ExposureHistogramSummary {
    pub fn validate(&self) -> Result<(), ClusterSyncError> {
        let valid = self.log_luma_sum.is_finite()
            && self.weight_sum.is_finite()
            && self.weight_sum > 0.0
            && self.min_log_luma.is_finite()
            && self.max_log_luma.is_finite()
            && self.max_log_luma >= self.min_log_luma
            && self.sample_count > 0;
        if !valid { return Err(ClusterSyncError::InvalidExposureSummary); }
        Ok(())
    }
}

/// Rig-wide unified exposure lock broadcast by the Coordinator for `frame_id + 1`.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RigExposureLock {
    pub mean_log_luma: f64,
    pub rig_exposure_ev: f32,
    pub min_log_luma: f32,
    pub max_log_luma: f32,
    pub total_weight: f64,
    pub total_samples: u64,
}

#[inline]
fn kahan_add(sum: &mut f64, comp: &mut f64, val: f64) {
    let y = val - *comp;
    let t = *sum + y;
    *comp = (t - *sum) - y;
    *sum = t;
}

/// Stage 1 associative reduction (`GPU -> Host`) via Kahan compensated `f64` summation.
pub fn reduce_gpu_to_host(
    gpu_summaries: &[ExposureHistogramSummary],
) -> Result<ExposureHistogramSummary, ClusterSyncError> {
    if gpu_summaries.is_empty() { return Err(ClusterSyncError::EmptyExposureInput); }
    let (mut luma_sum, mut luma_c, mut weight_sum, mut weight_c) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    let (mut min_luma, mut max_luma, mut samples) = (f32::INFINITY, f32::NEG_INFINITY, 0_u64);
    for s in gpu_summaries {
        s.validate()?;
        kahan_add(&mut luma_sum, &mut luma_c, s.log_luma_sum);
        kahan_add(&mut weight_sum, &mut weight_c, s.weight_sum);
        min_luma = min_luma.min(s.min_log_luma);
        max_luma = max_luma.max(s.max_log_luma);
        samples = samples.checked_add(s.sample_count).ok_or(ClusterSyncError::SampleCountOverflow)?;
    }
    let merged = ExposureHistogramSummary {
        log_luma_sum: luma_sum,
        weight_sum,
        min_log_luma: min_luma,
        max_log_luma: max_luma,
        sample_count: samples,
    };
    merged.validate()?;
    Ok(merged)
}

/// Stage 2 associative reduction (`Host -> Coordinator`) locking unified rig exposure EV.
pub fn reduce_host_to_coordinator(
    host_summaries: &[ExposureHistogramSummary],
) -> Result<RigExposureLock, ClusterSyncError> {
    let merged = reduce_gpu_to_host(host_summaries)?;
    let mean_log_luma = merged.log_luma_sum / merged.weight_sum;
    let rig_exposure_ev = (-mean_log_luma) as f32;
    if !mean_log_luma.is_finite() || !rig_exposure_ev.is_finite() {
        return Err(ClusterSyncError::NonFiniteFloat);
    }
    Ok(RigExposureLock {
        mean_log_luma,
        rig_exposure_ev,
        min_log_luma: merged.min_log_luma,
        max_log_luma: merged.max_log_luma,
        total_weight: merged.weight_sum,
        total_samples: merged.sample_count,
    })
}

/// Worker node/GPU slot in a fault-isolated [`ClusterSyncPolicy::HeadlessTilePool`].
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TilePoolWorker {
    pub host_index: u32,
    pub adapter_index: u32,
    pub ema_gpu_ms: f64,
    pub online: bool,
}

/// Deterministic tile assignment emitted by [`assign_tiles_work_stealing_vec`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadlessTileAssignment {
    pub tile_id: u32,
    pub host_index: u32,
    pub adapter_index: u32,
    pub reassigned_from_drop: bool,
}

/// Deterministic work-stealing batch assigner weighted by `1.0 / ema_gpu_ms` (zero hardcoded caps).
pub fn assign_tiles_work_stealing_vec(
    tile_count: u32,
    workers: &[TilePoolWorker],
) -> Result<Vec<HeadlessTileAssignment>, ClusterSyncError> {
    if tile_count == 0 { return Err(ClusterSyncError::ZeroTiles); }
    let mut seen_slots: BTreeSet<(u32, u32)> = BTreeSet::new();
    let (mut online_count, mut any_dropped, mut total_inv) = (0usize, false, 0.0_f64);
    for w in workers {
        if !seen_slots.insert((w.host_index, w.adapter_index)) {
            return Err(ClusterSyncError::DuplicateWorkerSlot {
                host_index: w.host_index,
                adapter_index: w.adapter_index,
            });
        }
        if !w.online { any_dropped = true; continue; }
        let inv = if w.ema_gpu_ms.is_finite() && w.ema_gpu_ms > 0.0 { 1.0 / w.ema_gpu_ms } else { 0.0 };
        if !inv.is_finite() || inv <= 0.0 { return Err(ClusterSyncError::InvalidWorkerEmaMs); }
        total_inv += inv;
        online_count += 1;
    }
    if online_count == 0 { return Err(ClusterSyncError::NoOnlineWorkers); }
    if !total_inv.is_finite() || total_inv <= 0.0 { return Err(ClusterSyncError::InvalidWorkerEmaMs); }

    let mut out = Vec::with_capacity(tile_count as usize);
    let (mut seen_online, mut acc_weight, mut assigned) = (0usize, 0.0_f64, 0_u32);
    for w in workers.iter().filter(|w| w.online) {
        seen_online += 1;
        acc_weight += (1.0 / w.ema_gpu_ms) / total_inv;
        let target_end = if seen_online == online_count {
            tile_count
        } else {
            ((acc_weight * tile_count as f64 + 0.5) as u32).clamp(assigned, tile_count)
        };
        for tile_id in assigned..target_end {
            out.push(HeadlessTileAssignment {
                tile_id,
                host_index: w.host_index,
                adapter_index: w.adapter_index,
                reassigned_from_drop: any_dropped,
            });
        }
        assigned = target_end;
    }
    Ok(out)
}

/// Re-run work-stealing after a worker pool change and count tiles reassigned to a new owner.
pub fn assign_tiles_with_reassignment_count(
    tile_count: u32,
    workers: &[TilePoolWorker],
    previous: &[HeadlessTileAssignment],
) -> Result<(Vec<HeadlessTileAssignment>, u32), ClusterSyncError> {
    let next = assign_tiles_work_stealing_vec(tile_count, workers)?;
    let prev_map: BTreeMap<u32, (u32, u32)> =
        previous.iter().map(|a| (a.tile_id, (a.host_index, a.adapter_index))).collect();
    let mut reassigned = 0u32;
    for a in &next {
        if prev_map.get(&a.tile_id).is_some_and(|&prev| prev != (a.host_index, a.adapter_index)) {
            reassigned = reassigned.saturating_add(1);
        }
    }
    Ok((next, reassigned))
}

/// Fault-isolated frame presentation barrier decision under [`ClusterSyncPolicy`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PresentBarrierDecision {
    PresentAll,
    HoldLastCoherentFrame { missed_hosts: Vec<u32> },
    PresentPrimaryNonBlocking { lagging_hosts: Vec<u32> },
}

pub fn evaluate_present_barrier(
    policy: ClusterSyncPolicy,
    deadline_ms: f32,
    host_frame_times_ms: &[(u32, Option<f32>)],
) -> Result<PresentBarrierDecision, ClusterSyncError> {
    if !deadline_ms.is_finite() || deadline_ms <= 0.0 { return Err(ClusterSyncError::InvalidDeadlineMs); }
    let mut missed = Vec::new();
    for &(host_idx, elapsed_opt) in host_frame_times_ms {
        if !matches!(elapsed_opt, Some(ms) if ms.is_finite() && ms >= 0.0 && ms <= deadline_ms) {
            missed.push(host_idx);
        }
    }
    if missed.is_empty() { return Ok(PresentBarrierDecision::PresentAll); }
    match policy {
        ClusterSyncPolicy::StrictGenlock => Ok(PresentBarrierDecision::HoldLastCoherentFrame { missed_hosts: missed }),
        ClusterSyncPolicy::SoftPace | ClusterSyncPolicy::HeadlessTilePool => {
            Ok(PresentBarrierDecision::PresentPrimaryNonBlocking { lagging_hosts: missed })
        }
    }
}

/// Strict multi-frustum seam gate (`<= 0.002` linear and strictly `< 1 / 255` 8-bit LSB).
pub fn verify_seam_gate_lt_1_lsb(max_seam_delta_linear: f32) -> bool {
    max_seam_delta_linear.is_finite()
        && max_seam_delta_linear >= 0.0
        && max_seam_delta_linear <= SEAM_GATE_MAX_DELTA_LINEAR
        && max_seam_delta_linear < (1.0 / 255.0)
}

pub fn check_seam_gate(max_seam_delta_linear: f32) -> Result<f32, ClusterSyncError> {
    if !verify_seam_gate_lt_1_lsb(max_seam_delta_linear) { return Err(ClusterSyncError::SeamGateFailed); }
    Ok(max_seam_delta_linear * 255.0)
}

/// Telemetry record mirrored under `"cluster_sync"` in `render_pass_trace.json`.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClusterSyncTelemetry {
    pub host_count: u32,
    pub gpu_count: u32,
    pub display_count: u32,
    pub zero_net_fast_path: bool,
    pub sync_policy: ClusterSyncPolicy,
    pub clock_ladder: ClockSyncLadder,
    pub max_clock_skew_us: u32,
    pub frame_sync_bytes: u32,
    pub rig_exposure_ev: f32,
    pub max_seam_delta_lsb: f32,
    pub reassigned_tiles: u32,
}

impl ClusterSyncTelemetry {
    pub fn validate(&self) -> Result<(), ClusterSyncError> {
        let basic_ok = self.host_count > 0 && self.gpu_count > 0 && self.display_count > 0
            && (self.frame_sync_bytes as usize) <= FRAME_SYNC_PACKET_MAX_BYTES
            && self.rig_exposure_ev.is_finite()
            && self.max_seam_delta_lsb.is_finite()
            && self.max_seam_delta_lsb >= 0.0;
        let fast_ok = !self.zero_net_fast_path
            || (self.host_count == 1 && self.frame_sync_bytes == 0 && self.clock_ladder == ClockSyncLadder::LocalSwapGroup);
        let multi_ok = self.host_count <= 1
            || (!self.zero_net_fast_path && self.clock_ladder != ClockSyncLadder::LocalSwapGroup);
        if !(basic_ok && fast_ok && multi_ok) { return Err(ClusterSyncError::InvalidTelemetry); }
        Ok(())
    }

    pub fn passes_seam_gate(&self) -> bool {
        self.max_seam_delta_lsb.is_finite() && self.max_seam_delta_lsb >= 0.0 && self.max_seam_delta_lsb < 1.0
    }
}

/// Per-frame state inputs supplied to [`ClusterSyncCoordinator::dispatch_frame`].
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FrameSyncInputs {
    pub frame_index: u64,
    pub sim_time_ns: u64,
    pub ptp_epoch_ns: u64,
    pub sun_direction: [f32; 3],
    pub wind_seed: u64,
    pub camera_pose_pga: [f32; 8],
}

/// Stateful coordinator managing `K = 1` zero-net fast path vs `K > 1` QECP/CRY-02 cluster sync.
#[derive(Debug)]
pub struct ClusterSyncCoordinator {
    host_count: u32,
    gpu_count: u32,
    display_count: u32,
    sync_policy: ClusterSyncPolicy,
    clock_ladder: ClockSyncLadder,
    master_sha256: [u8; 32],
    session_key: Option<QecpSyncSessionKey>,
    rig_exposure_ev: f32,
    max_clock_skew_us: u32,
    max_seam_delta_lsb: f32,
    reassigned_tiles: u32,
    last_tile_assignments: Vec<HeadlessTileAssignment>,
}

impl ClusterSyncCoordinator {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        host_count: u32,
        gpu_count: u32,
        display_count: u32,
        sync_policy: ClusterSyncPolicy,
        hardware_genlock_available: bool,
        ptp_available: bool,
        master_sha256: [u8; 32],
        session_key: Option<QecpSyncSessionKey>,
    ) -> Result<Self, ClusterSyncError> {
        if host_count == 0 { return Err(ClusterSyncError::ZeroHostCount); }
        if gpu_count == 0 { return Err(ClusterSyncError::ZeroGpuCount); }
        if display_count == 0 { return Err(ClusterSyncError::ZeroDisplayCount); }
        if is_zero_digest(&master_sha256) { return Err(ClusterSyncError::ZeroMasterDigest); }
        let clock_ladder = ClockSyncLadder::select_strongest(host_count as usize, hardware_genlock_available, ptp_available);
        if host_count > 1 && session_key.is_none() { return Err(ClusterSyncError::MissingQecpSessionKey); }
        Ok(Self {
            host_count, gpu_count, display_count, sync_policy, clock_ladder, master_sha256, session_key,
            rig_exposure_ev: 0.0, max_clock_skew_us: 0, max_seam_delta_lsb: 0.0,
            reassigned_tiles: 0, last_tile_assignments: Vec::new(),
        })
    }

    pub const fn is_zero_net_fast_path(&self) -> bool { self.host_count == 1 }
    pub const fn clock_ladder(&self) -> ClockSyncLadder { self.clock_ladder }

    pub fn update_rig_exposure_two_stage(
        &mut self,
        per_host_gpu_summaries: &[&[ExposureHistogramSummary]],
    ) -> Result<RigExposureLock, ClusterSyncError> {
        if per_host_gpu_summaries.is_empty() { return Err(ClusterSyncError::EmptyExposureInput); }
        let mut host_summaries = Vec::with_capacity(per_host_gpu_summaries.len());
        for gpu_slice in per_host_gpu_summaries {
            host_summaries.push(reduce_gpu_to_host(gpu_slice)?);
        }
        let lock = reduce_host_to_coordinator(&host_summaries)?;
        self.rig_exposure_ev = lock.rig_exposure_ev;
        Ok(lock)
    }

    pub fn schedule_headless_tiles(
        &mut self,
        tile_count: u32,
        workers: &[TilePoolWorker],
    ) -> Result<Vec<HeadlessTileAssignment>, ClusterSyncError> {
        for w in workers {
            if w.host_index >= self.host_count {
                return Err(ClusterSyncError::InvalidHostIndex {
                    host_index: w.host_index,
                    host_count: self.host_count,
                });
            }
        }
        let (next, delta) = assign_tiles_with_reassignment_count(tile_count, workers, &self.last_tile_assignments)?;
        self.reassigned_tiles = self.reassigned_tiles.saturating_add(delta);
        self.last_tile_assignments = next.clone();
        Ok(next)
    }

    pub fn record_seam_delta_linear(&mut self, max_seam_delta_linear: f32) -> Result<f32, ClusterSyncError> {
        let lsb = check_seam_gate(max_seam_delta_linear)?;
        self.max_seam_delta_lsb = lsb;
        Ok(lsb)
    }

    pub fn record_clock_skew_us(&mut self, skew_us: u32) {
        self.max_clock_skew_us = self.max_clock_skew_us.max(skew_us);
    }

    pub fn dispatch_frame(&self, inputs: FrameSyncInputs) -> Result<SyncDispatchResult, ClusterSyncError> {
        validate_sun_and_camera(&inputs.sun_direction, &inputs.camera_pose_pga)?;
        if self.host_count == 1 {
            return Ok(SyncDispatchResult::ZeroNetLocal {
                frame_index: inputs.frame_index,
                sim_time_ns: inputs.sim_time_ns,
                rig_exposure_ev: self.rig_exposure_ev,
                master_sha256: self.master_sha256,
                frame_sync_bytes: 0,
                clock_ladder: ClockSyncLadder::LocalSwapGroup,
            });
        }
        let key = self.session_key.as_ref().ok_or(ClusterSyncError::MissingQecpSessionKey)?;
        let mut packet = FrameSyncPacket {
            version: FRAME_SYNC_VERSION,
            frame_index: inputs.frame_index,
            sim_time_ns: inputs.sim_time_ns,
            ptp_epoch_ns: inputs.ptp_epoch_ns,
            rig_exposure_ev: self.rig_exposure_ev,
            sun_direction: inputs.sun_direction,
            wind_seed: inputs.wind_seed,
            camera_pose_pga: inputs.camera_pose_pga,
            master_sha256: self.master_sha256,
            sync_policy: self.sync_policy,
            clock_ladder: self.clock_ladder,
            host_count: self.host_count,
            display_count: self.display_count,
            qecp_authenticated: true,
            crc32c: 0,
        };
        let envelope = AuthenticatedSyncFrame::seal(&packet, key)?;
        packet.crc32c = u32::from_le_bytes([
            envelope.packet_bytes[130], envelope.packet_bytes[131],
            envelope.packet_bytes[132], envelope.packet_bytes[133],
        ]);
        Ok(SyncDispatchResult::NetworkBroadcast {
            packet,
            envelope,
            frame_sync_bytes: FRAME_SYNC_WIRE_BYTES as u32,
        })
    }

    pub fn telemetry(&self) -> Result<ClusterSyncTelemetry, ClusterSyncError> {
        let t = ClusterSyncTelemetry {
            host_count: self.host_count,
            gpu_count: self.gpu_count,
            display_count: self.display_count,
            zero_net_fast_path: self.is_zero_net_fast_path(),
            sync_policy: self.sync_policy,
            clock_ladder: self.clock_ladder,
            max_clock_skew_us: self.max_clock_skew_us,
            frame_sync_bytes: if self.is_zero_net_fast_path() { 0 } else { FRAME_SYNC_WIRE_BYTES as u32 },
            rig_exposure_ev: self.rig_exposure_ev,
            max_seam_delta_lsb: self.max_seam_delta_lsb,
            reassigned_tiles: self.reassigned_tiles,
        };
        t.validate()?;
        Ok(t)
    }
}
