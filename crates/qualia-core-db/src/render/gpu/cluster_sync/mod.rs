//! `WP-SOTA-22` Phase 2a: Multi-Host & Multi-GPU Cluster Synchronization (`K = 1` Zero-Net Fast
//! Path, `K > 1` QECP/CRY-02 `FrameSyncPacket` Coordinator, 2-Stage Kahan Exposure Lock,
//! Fault-Isolated `HeadlessTilePool`, and `< 1 LSB` Seam Gate).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

pub mod coordinator;
pub mod packet;

#[cfg(test)]
mod tests;

pub use coordinator::{
    assign_tiles_with_reassignment_count, assign_tiles_work_stealing_vec, check_seam_gate,
    evaluate_present_barrier, reduce_gpu_to_host, reduce_host_to_coordinator,
    verify_seam_gate_lt_1_lsb, ClusterSyncCoordinator, ClusterSyncTelemetry,
    ExposureHistogramSummary, FrameSyncInputs, HeadlessTileAssignment, PresentBarrierDecision,
    RigExposureLock, TilePoolWorker, SEAM_GATE_MAX_DELTA_LINEAR,
};
pub use packet::{
    compute_crc32c, is_zero_digest, AuthenticatedSyncFrame, ClockSyncLadder, ClusterSyncError,
    ClusterSyncPolicy, FrameSyncPacket, QecpSyncSessionKey, SyncDispatchResult,
    AUTHENTICATED_SYNC_FRAME_BYTES, FRAME_SYNC_MAGIC, FRAME_SYNC_PACKET_MAX_BYTES,
    FRAME_SYNC_VERSION, FRAME_SYNC_WIRE_BYTES,
};
