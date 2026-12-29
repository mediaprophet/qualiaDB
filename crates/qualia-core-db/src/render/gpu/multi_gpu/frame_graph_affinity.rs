// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Multi-GPU `FrameGraph` pass-affinity planner and cross-GPU timeline-semaphore barrier builder.

use core::fmt;
use std::collections::{BTreeMap, HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use super::super::cluster_sync::ClusterSyncPolicy;
use super::scheduler::OffloadTaskKind;
use super::MultiGpuError;
use crate::render::frame_graph::{FrameResourceId, MultiGpuAffinity, PassId, PassNode, QueueAffinity};

/// Explicit execution queue and GPU affinity tag assigned to one `FrameGraph` pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PassQueueAffinity {
    GraphicsGpu0,
    AsyncComputeGpu0,
    ExternalCudaInterop,
    SecondaryGpu1Compute,
}

impl PassQueueAffinity {
    pub const fn gpu_index(self) -> u32 {
        match self {
            Self::GraphicsGpu0 | Self::AsyncComputeGpu0 | Self::ExternalCudaInterop => 0,
            Self::SecondaryGpu1Compute => 1,
        }
    }

    pub const fn to_frame_graph_hints(self) -> (QueueAffinity, MultiGpuAffinity) {
        match self {
            Self::GraphicsGpu0 => (QueueAffinity::Graphics, MultiGpuAffinity::Primary),
            Self::AsyncComputeGpu0 => (QueueAffinity::AsyncCompute, MultiGpuAffinity::Primary),
            Self::ExternalCudaInterop => {
                (QueueAffinity::ExternalCudaInterop, MultiGpuAffinity::Primary)
            }
            Self::SecondaryGpu1Compute => {
                (QueueAffinity::AsyncCompute, MultiGpuAffinity::SecondaryCompute)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassAffinityAssignment {
    pub pass_id: PassId,
    pub gpu_index: u32,
    pub affinity: PassQueueAffinity,
    pub stage1_offload: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyncBarrierEdge {
    pub producer_pass: PassId,
    pub consumer_pass: PassId,
    pub producer_gpu: u32,
    pub consumer_gpu: u32,
    pub signal_val: u64,
    pub wait_val: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiGpuFramePlan {
    pub gpu_count: u32,
    pub has_cuda_interop: bool,
    pub assignments: Vec<PassAffinityAssignment>,
    pub sync_edges: Vec<SyncBarrierEdge>,
    pub execution_order: Vec<PassId>,
    pub timeline_high_water: BTreeMap<u32, u64>,
}

impl MultiGpuFramePlan {
    pub fn assignment_for(&self, pass_id: PassId) -> Option<&PassAffinityAssignment> {
        self.assignments.iter().find(|a| a.pass_id == pass_id)
    }

    pub fn sync_barrier_count(&self) -> usize { self.sync_edges.len() }

    pub const fn recommended_cluster_policy(&self) -> ClusterSyncPolicy {
        if self.gpu_count <= 1 { ClusterSyncPolicy::SoftPace } else { ClusterSyncPolicy::HeadlessTilePool }
    }

    pub fn apply_to_pass_nodes(&self, passes: &mut [PassNode]) {
        for pass in passes {
            if let Some(assigned) = self.assignment_for(pass.id) {
                let (queue, gpu) = assigned.affinity.to_frame_graph_hints();
                pass.queue_affinity = queue;
                pass.gpu_affinity = gpu;
            }
        }
    }

    pub fn offload_task_kinds(&self) -> Vec<OffloadTaskKind> {
        let mut tasks = Vec::new();
        for a in &self.assignments {
            if !a.stage1_offload { continue; }
            let kind = match a.pass_id {
                PassId::DdgiTrace
                | PassId::DdgiBlend
                | PassId::RtGi
                | PassId::VolumetricFogCompute
                | PassId::IblConvolve => OffloadTaskKind::DdgiProbeUpdate,
                PassId::SvtFeedback => OffloadTaskKind::SvtTileCook,
                PassId::MeshletCut | PassId::CohortDeform | PassId::BiomeGrassCompute => {
                    OffloadTaskKind::MeshletClusterCut
                }
                PassId::ThermalEmfSolve | PassId::WindField => {
                    OffloadTaskKind::PathTraceAccumulation
                }
                _ => OffloadTaskKind::PathTraceAccumulation,
            };
            if !tasks.contains(&kind) { tasks.push(kind); }
        }
        tasks
    }
}

/// Fail-closed error surface for multi-GPU `FrameGraph` affinity scheduling.
#[derive(Clone, Debug, PartialEq)]
pub enum FrameAffinityError {
    InvalidGpuCount,
    EmptyPassList,
    DuplicatePass(PassId),
    BackwardOrCyclicEdge {
        producer_pass: PassId,
        consumer_pass: PassId,
        producer_gpu: u32,
        consumer_gpu: u32,
    },
    NonMonotonicBarrier {
        gpu_index: u32,
        prev_signal: u64,
        attempted_signal: u64,
    },
    MultiGpu(MultiGpuError),
}

impl fmt::Display for FrameAffinityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGpuCount => write!(f, "gpu_count must be >= 1"),
            Self::EmptyPassList => write!(f, "frame graph pass list must be non-empty"),
            Self::DuplicatePass(id) => write!(f, "duplicate frame graph pass {id:?}"),
            Self::BackwardOrCyclicEdge {
                producer_pass,
                consumer_pass,
                producer_gpu,
                consumer_gpu,
            } => write!(
                f,
                "cyclic or backward cross-GPU dependency blocked: {producer_pass:?} (gpu {producer_gpu}) -> {consumer_pass:?} (gpu {consumer_gpu})"
            ),
            Self::NonMonotonicBarrier { gpu_index, prev_signal, attempted_signal } => write!(
                f,
                "non-monotonic timeline barrier on gpu {gpu_index}: {attempted_signal} <= {prev_signal}"
            ),
            Self::MultiGpu(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for FrameAffinityError {}

/// Returns `true` for stage-1 physics, thermal/combustion, volumetric, neural `.p64`, or GI passes.
pub fn is_stage1_offload_pass(pass: &PassNode) -> bool {
    matches!(
        pass.id,
        PassId::ThermalEmfSolve
            | PassId::WindField
            | PassId::CohortDeform
            | PassId::DdgiTrace
            | PassId::DdgiBlend
            | PassId::RtGi
            | PassId::VolumetricFogCompute
            | PassId::MeshletCut
            | PassId::BiomeGrassCompute
            | PassId::SvtFeedback
            | PassId::IblConvolve
    ) || pass.queue_affinity == QueueAffinity::ExternalCudaInterop
        || pass.gpu_affinity == MultiGpuAffinity::SecondaryCompute
}

fn select_pass_affinity(
    pass: &PassNode,
    gpu_count: u32,
    has_cuda_interop: bool,
) -> (PassQueueAffinity, u32, bool) {
    let stage1 = is_stage1_offload_pass(pass);
    if gpu_count <= 1 {
        if has_cuda_interop && stage1 {
            return (PassQueueAffinity::ExternalCudaInterop, 0, true);
        }
        let affinity = if stage1 || pass.queue_affinity == QueueAffinity::AsyncCompute {
            PassQueueAffinity::AsyncComputeGpu0
        } else {
            PassQueueAffinity::GraphicsGpu0
        };
        return (affinity, 0, stage1);
    }

    if pass.queue_affinity == QueueAffinity::ExternalCudaInterop && has_cuda_interop {
        let gpu = if pass.gpu_affinity == MultiGpuAffinity::SecondaryCompute { 1 } else { 0 };
        return (PassQueueAffinity::ExternalCudaInterop, gpu, true);
    }
    if stage1 {
        return (PassQueueAffinity::SecondaryGpu1Compute, 1, true);
    }
    let affinity = if pass.queue_affinity == QueueAffinity::AsyncCompute {
        PassQueueAffinity::AsyncComputeGpu0
    } else {
        PassQueueAffinity::GraphicsGpu0
    };
    (affinity, 0, false)
}

fn find_cycle_edge(
    adj: &[Vec<usize>],
    color: &mut [u8],
    node: usize,
) -> Option<(usize, usize)> {
    color[node] = 1;
    for &next in &adj[node] {
        match color[next] {
            1 => return Some((node, next)),
            0 => {
                if let Some(edge) = find_cycle_edge(adj, color, next) {
                    return Some(edge);
                }
            }
            _ => {}
        }
    }
    color[node] = 2;
    None
}

/// Assigns queue/GPU affinity tags to `passes`, rejects cyclic or backward cross-GPU edges
/// fail-closed, and emits strictly monotonic `SyncBarrierEdge` timeline-semaphore barriers.
pub fn assign_frame_graph_affinity(
    passes: &[PassNode],
    gpu_count: u32,
    has_cuda_interop: bool,
) -> Result<MultiGpuFramePlan, FrameAffinityError> {
    if gpu_count == 0 {
        return Err(FrameAffinityError::InvalidGpuCount);
    }
    if passes.is_empty() {
        return Err(FrameAffinityError::EmptyPassList);
    }

    let n = passes.len();
    let mut index_by_id: HashMap<PassId, usize> = HashMap::with_capacity(n);
    let mut writer_map: HashMap<FrameResourceId, Vec<usize>> = HashMap::new();
    let mut assignments = Vec::with_capacity(n);

    for (idx, pass) in passes.iter().enumerate() {
        if index_by_id.insert(pass.id, idx).is_some() {
            return Err(FrameAffinityError::DuplicatePass(pass.id));
        }
        let (affinity, gpu_index, stage1_offload) =
            select_pass_affinity(pass, gpu_count, has_cuda_interop);
        assignments.push(PassAffinityAssignment {
            pass_id: pass.id,
            gpu_index,
            affinity,
            stage1_offload,
        });
        for res in pass.writes[..pass.write_count].iter().flatten() {
            writer_map.entry(*res).or_default().push(idx);
        }
    }

    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut indegree = vec![0usize; n];
    let mut edge_seen = std::collections::HashSet::new();

    for (consumer_idx, pass) in passes.iter().enumerate() {
        for res in pass.reads[..pass.read_count].iter().flatten() {
            if let Some(writers) = writer_map.get(res) {
                for &producer_idx in writers {
                    if producer_idx == consumer_idx {
                        let a = assignments[producer_idx];
                        return Err(FrameAffinityError::BackwardOrCyclicEdge {
                            producer_pass: a.pass_id,
                            consumer_pass: a.pass_id,
                            producer_gpu: a.gpu_index,
                            consumer_gpu: a.gpu_index,
                        });
                    }
                    if edge_seen.insert((producer_idx, consumer_idx)) {
                        adj[producer_idx].push(consumer_idx);
                        indegree[consumer_idx] += 1;
                    }
                }
            }
        }
    }

    // Fail-closed cycle detection before emitting any sync barriers.
    let mut color = vec![0u8; n];
    for start in 0..n {
        if color[start] == 0 {
            if let Some((from, to)) = find_cycle_edge(&adj, &mut color, start) {
                return Err(FrameAffinityError::BackwardOrCyclicEdge {
                    producer_pass: assignments[from].pass_id,
                    consumer_pass: assignments[to].pass_id,
                    producer_gpu: assignments[from].gpu_index,
                    consumer_gpu: assignments[to].gpu_index,
                });
            }
        }
    }

    // Deterministic Kahn topological order.
    let mut ready: VecDeque<usize> = indegree
        .iter()
        .enumerate()
        .filter_map(|(i, &deg)| (deg == 0).then_some(i))
        .collect();
    let mut topo = Vec::with_capacity(n);
    while let Some(u) = ready.pop_front() {
        topo.push(u);
        for &v in &adj[u] {
            indegree[v] -= 1;
            if indegree[v] == 0 {
                ready.push_back(v);
            }
        }
    }

    let mut timeline_high_water: BTreeMap<u32, u64> = BTreeMap::new();
    let mut sync_edges = Vec::new();
    for &u in &topo {
        let prod = assignments[u];
        for &v in &adj[u] {
            let cons = assignments[v];
            if prod.gpu_index != cons.gpu_index || prod.affinity != cons.affinity {
                let prev = timeline_high_water.get(&prod.gpu_index).copied().unwrap_or(0);
                let next = prev.saturating_add(1);
                if next <= prev {
                    return Err(FrameAffinityError::NonMonotonicBarrier {
                        gpu_index: prod.gpu_index,
                        prev_signal: prev,
                        attempted_signal: next,
                    });
                }
                timeline_high_water.insert(prod.gpu_index, next);
                sync_edges.push(SyncBarrierEdge {
                    producer_pass: prod.pass_id,
                    consumer_pass: cons.pass_id,
                    producer_gpu: prod.gpu_index,
                    consumer_gpu: cons.gpu_index,
                    signal_val: next,
                    wait_val: next,
                });
            }
        }
    }

    let execution_order = topo.into_iter().map(|i| assignments[i].pass_id).collect();
    Ok(MultiGpuFramePlan {
        gpu_count,
        has_cuda_interop,
        assignments,
        sync_edges,
        execution_order,
        timeline_high_water,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dual_gpu_sample_passes() -> Vec<PassNode> {
        vec![
            PassNode::new(PassId::DepthPrepass).with_write(FrameResourceId::LinearDepth),
            PassNode::new(PassId::ThermalEmfSolve)
                .with_read(FrameResourceId::LinearDepth)
                .with_write(FrameResourceId::ThermalEmfField),
            PassNode::new(PassId::DdgiTrace)
                .with_read(FrameResourceId::LinearDepth)
                .with_write(FrameResourceId::DdgiIrradiance),
            PassNode::new(PassId::ForwardLighting)
                .with_read(FrameResourceId::ThermalEmfField)
                .with_read(FrameResourceId::DdgiIrradiance)
                .with_write(FrameResourceId::SceneColor),
        ]
    }

    #[test]
    fn dual_gpu_offloads_stage1_and_emits_monotonic_sync_edges() {
        let plan = assign_frame_graph_affinity(&dual_gpu_sample_passes(), 2, false).unwrap();
        assert_eq!(plan.assignment_for(PassId::DepthPrepass).unwrap().affinity, PassQueueAffinity::GraphicsGpu0);
        assert_eq!(plan.assignment_for(PassId::ThermalEmfSolve).unwrap().affinity, PassQueueAffinity::SecondaryGpu1Compute);
        assert_eq!(plan.assignment_for(PassId::DdgiTrace).unwrap().affinity, PassQueueAffinity::SecondaryGpu1Compute);
        assert_eq!(plan.assignment_for(PassId::ForwardLighting).unwrap().affinity, PassQueueAffinity::GraphicsGpu0);
        assert!(plan.sync_barrier_count() >= 3);
        assert_eq!(plan.recommended_cluster_policy(), ClusterSyncPolicy::HeadlessTilePool);
        assert_eq!(
            plan.offload_task_kinds(),
            vec![OffloadTaskKind::PathTraceAccumulation, OffloadTaskKind::DdgiProbeUpdate]
        );
        for edge in &plan.sync_edges {
            assert_eq!(edge.signal_val, edge.wait_val);
            assert_ne!(edge.producer_gpu, edge.consumer_gpu);
            assert_ne!(edge.producer_pass, edge.consumer_pass);
        }
    }

    #[test]
    fn single_gpu_collapses_cleanly_to_gpu0_with_zero_cross_gpu_barriers() {
        let plan = assign_frame_graph_affinity(&dual_gpu_sample_passes(), 1, false).unwrap();
        assert_eq!(
            plan.sync_edges.iter().filter(|e| e.producer_gpu != e.consumer_gpu).count(),
            0
        );
        assert_eq!(plan.sync_barrier_count(), 4);
        assert_eq!(plan.recommended_cluster_policy(), ClusterSyncPolicy::SoftPace);
        for a in &plan.assignments {
            assert_eq!(a.gpu_index, 0);
        }
        for e in &plan.sync_edges {
            assert_eq!((e.producer_gpu, e.consumer_gpu), (0, 0));
            assert_ne!(e.producer_pass, e.consumer_pass);
        }
        assert_eq!(plan.assignment_for(PassId::ThermalEmfSolve).unwrap().affinity, PassQueueAffinity::AsyncComputeGpu0);
        assert_eq!(plan.assignment_for(PassId::ForwardLighting).unwrap().affinity, PassQueueAffinity::GraphicsGpu0);
    }

    #[test]
    fn cuda_interop_routes_stage1_and_emits_boundary_syncs() {
        let plan = assign_frame_graph_affinity(&dual_gpu_sample_passes(), 1, true).unwrap();
        assert_eq!(plan.assignment_for(PassId::ThermalEmfSolve).unwrap().affinity, PassQueueAffinity::ExternalCudaInterop);
        assert_eq!(plan.assignment_for(PassId::DdgiTrace).unwrap().affinity, PassQueueAffinity::ExternalCudaInterop);
        assert!(plan.sync_barrier_count() >= 3);
        let mut nodes = dual_gpu_sample_passes();
        plan.apply_to_pass_nodes(&mut nodes);
        assert_eq!(nodes[1].queue_affinity, QueueAffinity::ExternalCudaInterop);
    }

    #[test]
    fn rejects_deadlocking_cross_gpu_cycle_and_invalid_inputs() {
        let cyclic = vec![
            PassNode::new(PassId::ThermalEmfSolve)
                .with_read(FrameResourceId::SceneColor)
                .with_write(FrameResourceId::ThermalEmfField),
            PassNode::new(PassId::ForwardLighting)
                .with_read(FrameResourceId::ThermalEmfField)
                .with_write(FrameResourceId::SceneColor),
        ];
        assert!(matches!(
            assign_frame_graph_affinity(&cyclic, 2, false),
            Err(FrameAffinityError::BackwardOrCyclicEdge { .. })
        ));
        assert_eq!(assign_frame_graph_affinity(&cyclic, 0, false), Err(FrameAffinityError::InvalidGpuCount));
        assert_eq!(assign_frame_graph_affinity(&[], 2, false), Err(FrameAffinityError::EmptyPassList));
        let dup = vec![PassNode::new(PassId::DepthPrepass), PassNode::new(PassId::DepthPrepass)];
        assert_eq!(assign_frame_graph_affinity(&dup, 2, false), Err(FrameAffinityError::DuplicatePass(PassId::DepthPrepass)));
    }
}
