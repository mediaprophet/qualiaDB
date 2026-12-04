//! Static BVH (Bounding Volume Hierarchy) / AABB-tree builder and traversal.
//!
//! Provides a deterministic, caller-buffered BVH over 3D AABBs built by
//! Morton-code spatial sorting followed by a median split. (This is not a
//! Surface Area Heuristic build — no per-split surface-area cost is evaluated;
//! see `build_recursive`, which splits each range at its Morton-sorted median.
//! A true SAH build remains a possible future improvement.)
//! The tree is built once and queried many times — suitable for static scenes.
//!
//! ## Layout
//!
//! The BVH is stored as a flat array of nodes. Internal nodes store two child
//! indices; leaf nodes store a range of primitive indices. The node array is
//! `repr(C)` and POD for direct GPU staging.
//!
//! ## Determinism
//!
//! The builder sorts primitives by Morton code, then recursively partitions
//! each range at its median. Two builds from the same input produce
//! byte-identical node arrays.

use bytemuck::{Pod, Zeroable};
pub use etalon_sim::physics3d::quad_bvh64::{
    f16_to_f32, pack_quad_bvh64_leaf, round_f32_to_f16_neg_inf, round_f32_to_f16_pos_inf,
    unpack_quad_bvh64_leaf, QuadBvh64Node, QUAD_BVH64_EMPTY, QUAD_BVH64_LEAF_FLAG,
};

use super::distance::Aabb;
use super::geometry_workspace::{GeometryWorkspace, WorkspaceError};
use super::primitives::Point3;
use super::spatial_order::sort_by_morton_3d;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Errors raised by the BVH builder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BvhError {
    /// `nodes` buffer too small.
    NodeBufferTooSmall { required: usize },
    /// `prim_indices` buffer too small (needs `primitive_count` entries).
    IndexBufferTooSmall { required: usize },
    /// `morton_codes` buffer too small.
    CodeBufferTooSmall { required: usize },
    /// `sort_indices` buffer too small.
    SortBufferTooSmall { required: usize },
    /// A bounding box is invalid (min > max).
    InvalidAabb { index: usize },
}

// ---------------------------------------------------------------------------
// POD node
// ---------------------------------------------------------------------------

/// BVH node: 48 bytes, `repr(C)`, naturally aligned.
///
/// ```text
/// offset  size  field
/// 0       12    bbox_min:[f32;3]
/// 12      12    bbox_max:[f32;3]
/// 24      4     left_or_first:u32    (internal: left child index; leaf: first prim index)
/// 28      4     right_or_count:u32  (internal: right child index; leaf: prim count)
/// 32      4     parent:u32          (parent node index, or INVALID_INDEX)
/// 36      4     node_type:u32       (0 = internal, 1 = leaf)
/// ```
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct BvhNode {
    pub bbox_min: [f32; 3],
    pub bbox_max: [f32; 3],
    pub left_or_first: u32,
    pub right_or_count: u32,
    pub parent: u32,
    pub node_type: u32,
}

impl Default for BvhNode {
    fn default() -> Self {
        Self {
            bbox_min: [0.0; 3],
            bbox_max: [0.0; 3],
            left_or_first: 0,
            right_or_count: 0,
            parent: super::topology::INVALID_INDEX,
            node_type: 0,
        }
    }
}

/// Node size in bytes.
pub const BVH_NODE_SIZE: usize = 40;

/// Maximum BVH depth (bounded by 2^21 primitives → 21 levels).
pub const MAX_BVH_DEPTH: usize = 32;

/// Leaf size: maximum primitives per leaf before splitting.
const LEAF_SIZE: usize = 4;

impl From<super::spatial_order::SpatialOrderError> for BvhError {
    fn from(err: super::spatial_order::SpatialOrderError) -> Self {
        match err {
            super::spatial_order::SpatialOrderError::CodeBufferTooSmall { required } => {
                BvhError::CodeBufferTooSmall { required }
            }
            super::spatial_order::SpatialOrderError::IndexBufferTooSmall { required } => {
                BvhError::SortBufferTooSmall { required }
            }
            super::spatial_order::SpatialOrderError::NonFiniteCoordinate { index } => {
                BvhError::InvalidAabb { index }
            }
        }
    }
}

/// Recursive BVH build (simpler and correct).
///
/// Returns the node index and the number of nodes used.
fn build_recursive(
    primitives: &[Aabb],
    prim_indices: &mut [u32],
    start: usize,
    count: usize,
    nodes: &mut [BvhNode],
    next_node: &mut usize,
    parent: u32,
) -> usize {
    let node_idx = *next_node;
    *next_node += 1;

    // Compute bounding box.
    let mut bbox = Aabb::new(
        primitives[prim_indices[start] as usize].min,
        primitives[prim_indices[start] as usize].max,
    );
    for i in 1..count {
        let p_idx = prim_indices[start + i] as usize;
        bbox = bbox.union(&primitives[p_idx]);
    }

    if count <= LEAF_SIZE {
        nodes[node_idx] = BvhNode {
            bbox_min: [bbox.min.x as f32, bbox.min.y as f32, bbox.min.z as f32],
            bbox_max: [bbox.max.x as f32, bbox.max.y as f32, bbox.max.z as f32],
            left_or_first: start as u32,
            right_or_count: count as u32,
            parent,
            node_type: 1,
        };
        return 1;
    }

    // Internal node: split at median (Morton-sorted).
    let mid = start + count / 2;

    // Build left subtree first (gets node_idx + 1).
    let left_child = *next_node;
    let left_size = build_recursive(
        primitives,
        prim_indices,
        start,
        count / 2,
        nodes,
        next_node,
        node_idx as u32,
    );

    // Build right subtree.
    let right_child = *next_node;
    let right_size = build_recursive(
        primitives,
        prim_indices,
        mid,
        count - count / 2,
        nodes,
        next_node,
        node_idx as u32,
    );

    nodes[node_idx] = BvhNode {
        bbox_min: [bbox.min.x as f32, bbox.min.y as f32, bbox.min.z as f32],
        bbox_max: [bbox.max.x as f32, bbox.max.y as f32, bbox.max.z as f32],
        left_or_first: left_child as u32,
        right_or_count: right_child as u32,
        parent,
        node_type: 0,
    };

    1 + left_size + right_size
}

/// Build a BVH using the recursive builder (correct, deterministic).
///
/// Caller-supplied buffers:
/// - `nodes`: needs up to `2 * primitives.len()` entries.
/// - `prim_indices`: needs `primitives.len()` entries (reordered by Morton code).
/// - `morton_codes`: needs `primitives.len()` entries (scratch).
/// - `sort_indices`: needs `primitives.len()` entries (scratch).
///
/// Returns (node_count, root_index). Root is always 0.
pub fn build_bvh_recursive(
    primitives: &[Aabb],
    nodes: &mut [BvhNode],
    prim_indices: &mut [u32],
    morton_codes: &mut [u64],
    sort_indices: &mut [u32],
) -> Result<(usize, usize), BvhError> {
    let n = primitives.len();
    if n == 0 {
        return Ok((0, 0));
    }

    // Validate AABBs.
    for (i, aabb) in primitives.iter().enumerate() {
        if aabb.min.x > aabb.max.x || aabb.min.y > aabb.max.y || aabb.min.z > aabb.max.z {
            return Err(BvhError::InvalidAabb { index: i });
        }
    }

    if morton_codes.len() < n {
        return Err(BvhError::CodeBufferTooSmall { required: n });
    }
    if sort_indices.len() < n {
        return Err(BvhError::SortBufferTooSmall { required: n });
    }
    if prim_indices.len() < n {
        return Err(BvhError::IndexBufferTooSmall { required: n });
    }

    let max_nodes = 2 * n - 1;
    if nodes.len() < max_nodes {
        return Err(BvhError::NodeBufferTooSmall {
            required: max_nodes,
        });
    }

    // Compute centroids for Morton sorting.
    let centroids: Vec<[f64; 3]> = primitives
        .iter()
        .map(|aabb| {
            [
                0.5 * (aabb.min.x + aabb.max.x) as f64,
                0.5 * (aabb.min.y + aabb.max.y) as f64,
                0.5 * (aabb.min.z + aabb.max.z) as f64,
            ]
        })
        .collect();

    // Sort by Morton code.
    sort_by_morton_3d(&centroids, morton_codes, sort_indices)?;
    prim_indices[..n].copy_from_slice(&sort_indices[..n]);

    // Build recursively.
    let mut next_node = 0usize;
    let node_count = build_recursive(
        primitives,
        prim_indices,
        0,
        n,
        nodes,
        &mut next_node,
        super::topology::INVALID_INDEX,
    );

    Ok((node_count, 0))
}

// ---------------------------------------------------------------------------
// Traversal: query AABB overlap
// ---------------------------------------------------------------------------

/// Query the BVH for all primitives whose AABB overlaps `query_bbox`.
///
/// `out_indices` receives the primitive indices. Returns the count found.
/// `stack` is scratch space (needs `MAX_BVH_DEPTH` entries).
///
/// Zero-heap. Deterministic (traversal order is left-to-right).
pub fn query_overlap(
    nodes: &[BvhNode],
    primitives: &[Aabb],
    prim_indices: &[u32],
    root: usize,
    node_count: usize,
    query_bbox: &Aabb,
    out_indices: &mut [u32],
    stack: &mut [u32],
) -> Result<usize, BvhError> {
    if node_count == 0 {
        return Ok(0);
    }
    if stack.len() < MAX_BVH_DEPTH * 2 {
        return Err(BvhError::SortBufferTooSmall {
            required: MAX_BVH_DEPTH * 2,
        });
    }

    let mut out_count = 0;
    let mut stack_top = 0usize;
    stack[stack_top] = root as u32;
    stack_top += 1;

    while stack_top > 0 {
        stack_top -= 1;
        let node_idx = stack[stack_top] as usize;

        let node = &nodes[node_idx];
        let node_bbox = Aabb::new(
            crate::specialized_libs::computational_geometry::Point3::new(
                node.bbox_min[0] as f64,
                node.bbox_min[1] as f64,
                node.bbox_min[2] as f64,
            ),
            crate::specialized_libs::computational_geometry::Point3::new(
                node.bbox_max[0] as f64,
                node.bbox_max[1] as f64,
                node.bbox_max[2] as f64,
            ),
        );

        if !node_bbox.overlaps(query_bbox) {
            continue;
        }

        // Leaf: node_type == 1. Internal: node_type == 0.
        if node.node_type == 1 {
            // Leaf node: check each primitive's AABB.
            let start = node.left_or_first as usize;
            let count = node.right_or_count as usize;
            for i in 0..count {
                if out_count >= out_indices.len() {
                    return Ok(out_count);
                }
                let p_idx = prim_indices[start + i] as usize;
                if primitives[p_idx].overlaps(query_bbox) {
                    out_indices[out_count] = prim_indices[start + i];
                    out_count += 1;
                }
            }
        } else {
            // Internal node: push children.
            if stack_top + 2 > stack.len() {
                break;
            }
            stack[stack_top] = node.right_or_count; // right child
            stack_top += 1;
            stack[stack_top] = node.left_or_first; // left child
            stack_top += 1;
        }
    }

    Ok(out_count)
}

/// Query the BVH for the closest primitive to a point.
///
/// Uses distance pruning. Returns the primitive index and squared distance,
/// or `None` if the tree is empty.
///
/// `stack` needs `MAX_BVH_DEPTH * 2` entries.
pub fn query_closest(
    nodes: &[BvhNode],
    primitives: &[Aabb],
    prim_indices: &[u32],
    root: usize,
    node_count: usize,
    point: super::primitives::Point3,
    stack: &mut [u32],
) -> Result<Option<(u32, f64)>, BvhError> {
    if node_count == 0 {
        return Ok(None);
    }
    if stack.len() < MAX_BVH_DEPTH * 2 {
        return Err(BvhError::SortBufferTooSmall {
            required: MAX_BVH_DEPTH * 2,
        });
    }

    let mut best_idx: Option<u32> = None;
    let mut best_dist_sq = f64::INFINITY;

    let mut stack_top = 0usize;
    stack[stack_top] = root as u32;
    stack_top += 1;

    while stack_top > 0 {
        stack_top -= 1;
        let node_idx = stack[stack_top] as usize;
        let node = &nodes[node_idx];

        let node_bbox = Aabb::new(
            super::primitives::Point3::new(
                node.bbox_min[0] as f64,
                node.bbox_min[1] as f64,
                node.bbox_min[2] as f64,
            ),
            super::primitives::Point3::new(
                node.bbox_max[0] as f64,
                node.bbox_max[1] as f64,
                node.bbox_max[2] as f64,
            ),
        );

        // Prune: if node bbox is farther than best, skip.
        let node_dist_sq = node_bbox.distance_sq_to_point(point);
        if node_dist_sq > best_dist_sq {
            continue;
        }

        if node.node_type == 1 {
            // Leaf node.
            let start = node.left_or_first as usize;
            let count = node.right_or_count as usize;
            for i in 0..count {
                let p_idx = prim_indices[start + i] as usize;
                let dist_sq = primitives[p_idx].distance_sq_to_point(point);
                if dist_sq < best_dist_sq {
                    best_dist_sq = dist_sq;
                    best_idx = Some(prim_indices[start + i]);
                }
            }
        } else {
            // Internal: push both children.
            if stack_top + 2 > stack.len() {
                break;
            }
            stack[stack_top] = node.right_or_count;
            stack_top += 1;
            stack[stack_top] = node.left_or_first;
            stack_top += 1;
        }
    }

    Ok(best_idx.map(|idx| (idx, best_dist_sq)))
}

// ---------------------------------------------------------------------------
// Deterministic 12-bin SAH BVH & 64-Byte Quantized 4-Wide QuadBvh64
// ---------------------------------------------------------------------------

/// Number of Surface Area Heuristic (SAH) histogram bins evaluated along each axis.
pub const BVH_SAH_BINS: usize = 12;

/// Combined error returned by workspace-backed SAH BVH construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BvhWorkspaceError {
    Bvh(BvhError),
    Workspace(WorkspaceError),
}

impl From<BvhError> for BvhWorkspaceError {
    fn from(value: BvhError) -> Self {
        Self::Bvh(value)
    }
}

impl From<WorkspaceError> for BvhWorkspaceError {
    fn from(value: WorkspaceError) -> Self {
        Self::Workspace(value)
    }
}

#[inline]
const fn empty_aabb_f64() -> Aabb {
    Aabb {
        min: Point3 {
            x: f64::INFINITY,
            y: f64::INFINITY,
            z: f64::INFINITY,
        },
        max: Point3 {
            x: f64::NEG_INFINITY,
            y: f64::NEG_INFINITY,
            z: f64::NEG_INFINITY,
        },
    }
}

#[inline]
fn union_aabb_opt(cur: Option<Aabb>, next: &Aabb) -> Option<Aabb> {
    Some(match cur {
        Some(c) => c.union(next),
        None => *next,
    })
}

#[inline]
fn union_range_f64(primitives: &[Aabb], indices: &[u32]) -> Aabb {
    let mut b = primitives[indices[0] as usize];
    for &idx in &indices[1..] {
        b = b.union(&primitives[idx as usize]);
    }
    b
}

#[inline]
fn aabb_axis_centroid(aabb: &Aabb, axis: usize) -> f64 {
    match axis {
        0 => 0.5 * (aabb.min.x + aabb.max.x),
        1 => 0.5 * (aabb.min.y + aabb.max.y),
        _ => 0.5 * (aabb.min.z + aabb.max.z),
    }
}

/// Deterministic 12-bin SAH partitioning over `prim_indices[start..start + count]`.
/// Zero heap allocations: uses fixed stack histogram arrays only.
fn partition_sah_12bin_f64(
    primitives: &[Aabb],
    prim_indices: &mut [u32],
    start: usize,
    count: usize,
) -> (usize, Aabb, Aabb) {
    debug_assert!(count >= 2);
    let mut c_min = [f64::INFINITY; 3];
    let mut c_max = [f64::NEG_INFINITY; 3];
    for i in 0..count {
        let b = &primitives[prim_indices[start + i] as usize];
        let cx = 0.5 * (b.min.x + b.max.x);
        let cy = 0.5 * (b.min.y + b.max.y);
        let cz = 0.5 * (b.min.z + b.max.z);
        c_min[0] = c_min[0].min(cx);
        c_min[1] = c_min[1].min(cy);
        c_min[2] = c_min[2].min(cz);
        c_max[0] = c_max[0].max(cx);
        c_max[1] = c_max[1].max(cy);
        c_max[2] = c_max[2].max(cz);
    }

    let mut best_cost = f64::INFINITY;
    let mut best_axis = usize::MAX;
    let mut best_split = 0usize;
    let mut best_cmin = 0.0f64;
    let mut best_scale = 0.0f64;

    for axis in 0..3 {
        let extent = c_max[axis] - c_min[axis];
        if extent <= 1e-12 || !extent.is_finite() {
            continue;
        }
        let scale = (BVH_SAH_BINS as f64) / extent;
        let mut bin_box = [None; BVH_SAH_BINS];
        let mut bin_count = [0u32; BVH_SAH_BINS];

        for i in 0..count {
            let aabb = &primitives[prim_indices[start + i] as usize];
            let c = aabb_axis_centroid(aabb, axis);
            let bin = (((c - c_min[axis]) * scale) as isize).clamp(0, (BVH_SAH_BINS - 1) as isize)
                as usize;
            bin_box[bin] = union_aabb_opt(bin_box[bin], aabb);
            bin_count[bin] += 1;
        }

        let mut left_area = [0.0f64; BVH_SAH_BINS - 1];
        let mut left_cnt = [0u32; BVH_SAH_BINS - 1];
        let mut cur_box: Option<Aabb> = None;
        let mut cur_cnt = 0u32;
        for bi in 0..(BVH_SAH_BINS - 1) {
            if let Some(ref bx) = bin_box[bi] {
                cur_box = union_aabb_opt(cur_box, bx);
                cur_cnt += bin_count[bi];
            }
            left_area[bi] = cur_box.map_or(0.0, |b| b.surface_area());
            left_cnt[bi] = cur_cnt;
        }

        let mut right_area = [0.0f64; BVH_SAH_BINS - 1];
        let mut right_cnt = [0u32; BVH_SAH_BINS - 1];
        cur_box = None;
        cur_cnt = 0;
        for ri in (1..BVH_SAH_BINS).rev() {
            if let Some(ref bx) = bin_box[ri] {
                cur_box = union_aabb_opt(cur_box, bx);
                cur_cnt += bin_count[ri];
            }
            let si = ri - 1;
            right_area[si] = cur_box.map_or(0.0, |b| b.surface_area());
            right_cnt[si] = cur_cnt;
        }

        for si in 0..(BVH_SAH_BINS - 1) {
            if left_cnt[si] > 0 && right_cnt[si] > 0 {
                let cost = (left_cnt[si] as f64) * left_area[si]
                    + (right_cnt[si] as f64) * right_area[si];
                if cost < best_cost {
                    best_cost = cost;
                    best_axis = axis;
                    best_split = si;
                    best_cmin = c_min[axis];
                    best_scale = scale;
                }
            }
        }
    }

    let mut mid = if best_axis < 3 {
        let mut i = start;
        let mut j = start + count;
        while i < j {
            let c = aabb_axis_centroid(&primitives[prim_indices[i] as usize], best_axis);
            let bin = (((c - best_cmin) * best_scale) as isize)
                .clamp(0, (BVH_SAH_BINS - 1) as isize) as usize;
            if bin <= best_split {
                i += 1;
            } else {
                j -= 1;
                prim_indices.swap(i, j);
            }
        }
        i
    } else {
        start + count / 2
    };

    if mid <= start || mid >= start + count {
        mid = start + count / 2;
    }

    let left_box = union_range_f64(primitives, &prim_indices[start..mid]);
    let right_box = union_range_f64(primitives, &prim_indices[mid..start + count]);
    (mid, left_box, right_box)
}

fn validate_primitives_and_buffers_sah(
    primitives: &[Aabb],
    prim_indices: &mut [u32],
) -> Result<usize, BvhError> {
    let n = primitives.len();
    for (i, aabb) in primitives.iter().enumerate() {
        if !aabb.min.x.is_finite()
            || !aabb.min.y.is_finite()
            || !aabb.min.z.is_finite()
            || !aabb.max.x.is_finite()
            || !aabb.max.y.is_finite()
            || !aabb.max.z.is_finite()
            || aabb.min.x > aabb.max.x
            || aabb.min.y > aabb.max.y
            || aabb.min.z > aabb.max.z
        {
            return Err(BvhError::InvalidAabb { index: i });
        }
    }
    if prim_indices.len() < n {
        return Err(BvhError::IndexBufferTooSmall { required: n });
    }
    for (i, slot) in prim_indices[..n].iter_mut().enumerate() {
        *slot = i as u32;
    }
    Ok(n)
}

fn build_sah_recursive(
    primitives: &[Aabb],
    prim_indices: &mut [u32],
    start: usize,
    count: usize,
    bbox: Aabb,
    nodes: &mut [BvhNode],
    next_node: &mut usize,
    parent: u32,
    depth: usize,
) -> usize {
    let node_idx = *next_node;
    *next_node += 1;

    if count <= LEAF_SIZE || depth >= MAX_BVH_DEPTH - 1 {
        nodes[node_idx] = BvhNode {
            bbox_min: [bbox.min.x as f32, bbox.min.y as f32, bbox.min.z as f32],
            bbox_max: [bbox.max.x as f32, bbox.max.y as f32, bbox.max.z as f32],
            left_or_first: start as u32,
            right_or_count: count as u32,
            parent,
            node_type: 1,
        };
        return 1;
    }

    let (mid, left_box, right_box) = partition_sah_12bin_f64(primitives, prim_indices, start, count);
    let left_cnt = mid - start;
    let right_cnt = (start + count) - mid;

    let left_child = *next_node;
    let left_size = build_sah_recursive(
        primitives,
        prim_indices,
        start,
        left_cnt,
        left_box,
        nodes,
        next_node,
        node_idx as u32,
        depth + 1,
    );

    let right_child = *next_node;
    let right_size = build_sah_recursive(
        primitives,
        prim_indices,
        mid,
        right_cnt,
        right_box,
        nodes,
        next_node,
        node_idx as u32,
        depth + 1,
    );

    nodes[node_idx] = BvhNode {
        bbox_min: [bbox.min.x as f32, bbox.min.y as f32, bbox.min.z as f32],
        bbox_max: [bbox.max.x as f32, bbox.max.y as f32, bbox.max.z as f32],
        left_or_first: left_child as u32,
        right_or_count: right_child as u32,
        parent,
        node_type: 0,
    };

    1 + left_size + right_size
}

/// Deterministic 12-bin Surface Area Heuristic (SAH) BVH construction over caller-supplied slices
/// (`HotZeroHeap`: zero heap allocations).
///
/// Caller-supplied buffers:
/// - `nodes`: at least `2 * primitives.len() - 1` entries (when `primitives.len() > 0`).
/// - `prim_indices`: at least `primitives.len()` entries.
///
/// Returns `(node_count, root_index)` (`root_index` is always `0`).
pub fn build_bvh_sah(
    primitives: &[Aabb],
    nodes: &mut [BvhNode],
    prim_indices: &mut [u32],
) -> Result<(usize, usize), BvhError> {
    if primitives.is_empty() {
        return Ok((0, 0));
    }
    let n = validate_primitives_and_buffers_sah(primitives, prim_indices)?;
    let max_nodes = 2 * n - 1;
    if nodes.len() < max_nodes {
        return Err(BvhError::NodeBufferTooSmall {
            required: max_nodes,
        });
    }
    let root_box = union_range_f64(primitives, &prim_indices[..n]);
    let mut next_node = 0usize;
    let node_count = build_sah_recursive(
        primitives,
        prim_indices,
        0,
        n,
        root_box,
        nodes,
        &mut next_node,
        super::topology::INVALID_INDEX,
        0,
    );
    Ok((node_count, 0))
}

/// Workspace-governed wrapper around [`build_bvh_sah`] checking cancellation and memory admission
/// against `GeometryWorkspace` with zero heap allocation.
pub fn build_bvh_sah_with_workspace(
    primitives: &[Aabb],
    nodes: &mut [BvhNode],
    prim_indices: &mut [u32],
    workspace: &mut GeometryWorkspace<'_>,
) -> Result<(usize, usize), BvhWorkspaceError> {
    if workspace.is_cancelled() {
        return Err(BvhWorkspaceError::Workspace(WorkspaceError::Cancelled));
    }
    let input_bytes = primitives
        .len()
        .saturating_mul(std::mem::size_of::<Aabb>());
    workspace.admit_pass(input_bytes)?;
    Ok(build_bvh_sah(primitives, nodes, prim_indices)?)
}

/// Ray slab test against an axis-aligned bounding box in `f64` precision.
#[inline]
fn ray_aabb_f64(min: [f64; 3], max: [f64; 3], origin: Point3, dir: Point3, max_toi: f64) -> Option<f64> {
    let o = [origin.x, origin.y, origin.z];
    let d = [dir.x, dir.y, dir.z];
    let mut t_min = 0.0f64;
    let mut t_max = max_toi;
    for a in 0..3 {
        if d[a].abs() < 1e-12 {
            if o[a] < min[a] || o[a] > max[a] {
                return None;
            }
        } else {
            let inv_d = 1.0 / d[a];
            let mut t0 = (min[a] - o[a]) * inv_d;
            let mut t1 = (max[a] - o[a]) * inv_d;
            if t0 > t1 {
                core::mem::swap(&mut t0, &mut t1);
            }
            t_min = t_min.max(t0);
            t_max = t_max.min(t1);
            if t_min > t_max {
                return None;
            }
        }
    }
    Some(t_min)
}

/// Zero-heap BVH raycast query over [`BvhNode`] array returning hit candidate primitive indices.
pub fn raycast_bvh(
    nodes: &[BvhNode],
    primitives: &[Aabb],
    prim_indices: &[u32],
    root: usize,
    node_count: usize,
    origin: Point3,
    dir: Point3,
    max_toi: f64,
    out_indices: &mut [u32],
    stack: &mut [u32],
) -> Result<usize, BvhError> {
    if node_count == 0 {
        return Ok(0);
    }
    if stack.len() < MAX_BVH_DEPTH * 2 {
        return Err(BvhError::SortBufferTooSmall {
            required: MAX_BVH_DEPTH * 2,
        });
    }
    let mut out_count = 0usize;
    let mut top = 0usize;
    stack[top] = root as u32;
    top += 1;

    while top > 0 {
        top -= 1;
        let node = &nodes[stack[top] as usize];
        let bmin = [
            node.bbox_min[0] as f64,
            node.bbox_min[1] as f64,
            node.bbox_min[2] as f64,
        ];
        let bmax = [
            node.bbox_max[0] as f64,
            node.bbox_max[1] as f64,
            node.bbox_max[2] as f64,
        ];
        if ray_aabb_f64(bmin, bmax, origin, dir, max_toi).is_none() {
            continue;
        }
        if node.node_type == 1 {
            let start = node.left_or_first as usize;
            let count = node.right_or_count as usize;
            for i in 0..count {
                if out_count >= out_indices.len() {
                    return Ok(out_count);
                }
                let p_idx = prim_indices[start + i];
                let p = &primitives[p_idx as usize];
                if ray_aabb_f64(
                    [p.min.x, p.min.y, p.min.z],
                    [p.max.x, p.max.y, p.max.z],
                    origin,
                    dir,
                    max_toi,
                )
                .is_some()
                {
                    out_indices[out_count] = p_idx;
                    out_count += 1;
                }
            }
        } else if top + 2 <= stack.len() {
            stack[top] = node.right_or_count;
            top += 1;
            stack[top] = node.left_or_first;
            top += 1;
        }
    }
    Ok(out_count)
}

/// Quantizes an `f64` coordinate to IEEE-754 binary16 (`u16`) toward $-\infty$,
/// guaranteeing `f16_to_f32(out) as f64 <= x` for every finite `x`.
#[inline]
pub fn round_f64_to_f16_neg_inf(x: f64) -> u16 {
    if x.is_nan() || x == f64::NEG_INFINITY {
        return 0xFC00;
    }
    if x == f64::INFINITY {
        return 0x7C00;
    }
    let mut h = round_f32_to_f16_neg_inf(x as f32);
    while (f16_to_f32(h) as f64) > x {
        if x < 0.0 {
            h = h.saturating_add(1);
            if h >= 0xFC00 {
                return 0xFC00;
            }
        } else if h == 0 {
            h = 0x8001;
        } else {
            h -= 1;
        }
    }
    h
}

/// Quantizes an `f64` coordinate to IEEE-754 binary16 (`u16`) toward $+\infty$,
/// guaranteeing `f16_to_f32(out) as f64 >= x` for every finite `x`.
#[inline]
pub fn round_f64_to_f16_pos_inf(x: f64) -> u16 {
    if x.is_nan() || x == f64::INFINITY {
        return 0x7C00;
    }
    if x == f64::NEG_INFINITY {
        return 0xFC00;
    }
    let mut h = round_f32_to_f16_pos_inf(x as f32);
    while (f16_to_f32(h) as f64) < x {
        if x > 0.0 {
            h = h.saturating_add(1);
            if h >= 0x7C00 {
                return 0x7C00;
            }
        } else if (h & 0x7FFF) == 0 {
            h = 0x0001;
        } else {
            h -= 1;
        }
    }
    h
}

/// Builds a 4-wide quantized `QuadBvh64` over `primitives` using deterministic 12-bin SAH splitting
/// (`HotZeroHeap`: zero heap allocations).
///
/// Caller-supplied buffers:
/// - `nodes`: up to `primitives.len().max(1)` `QuadBvh64Node` entries.
/// - `prim_indices`: at least `primitives.len()` entries.
///
/// Returns `(node_count, root_index)` (`root_index` is always `0`).
pub fn build_quad_bvh64_sah(
    primitives: &[Aabb],
    nodes: &mut [QuadBvh64Node],
    prim_indices: &mut [u32],
) -> Result<(usize, usize), BvhError> {
    if primitives.is_empty() {
        return Ok((0, 0));
    }
    let n = validate_primitives_and_buffers_sah(primitives, prim_indices)?;
    if nodes.is_empty() {
        return Err(BvhError::NodeBufferTooSmall { required: n });
    }
    let root_box = union_range_f64(primitives, &prim_indices[..n]);
    let mut next_node = 0usize;
    let _ = build_quad64_node_recursive(
        primitives,
        prim_indices,
        0,
        n,
        root_box,
        nodes,
        &mut next_node,
        0,
    )?;
    Ok((next_node, 0))
}

#[allow(clippy::too_many_arguments)]
fn build_quad64_node_recursive(
    primitives: &[Aabb],
    prim_indices: &mut [u32],
    start: usize,
    count: usize,
    bbox: Aabb,
    nodes: &mut [QuadBvh64Node],
    next_node: &mut usize,
    depth: usize,
) -> Result<u32, BvhError> {
    if count == 0 {
        return Ok(QUAD_BVH64_EMPTY);
    }
    if (count <= LEAF_SIZE && depth > 0) || depth >= MAX_BVH_DEPTH - 2 {
        return Ok(pack_quad_bvh64_leaf(start, count.min(127)));
    }
    if *next_node >= nodes.len() {
        return Err(BvhError::NodeBufferTooSmall {
            required: *next_node + 1,
        });
    }

    let node_idx = *next_node;
    *next_node += 1;
    nodes[node_idx] = QuadBvh64Node::default();

    let mut slots: [(usize, usize, Aabb); 4] = [(0, 0, empty_aabb_f64()); 4];
    slots[0] = (start, count, bbox);
    let mut slot_count = 1usize;

    while slot_count < 4 {
        let mut best_slot = usize::MAX;
        let mut best_score = -1.0f64;
        for si in 0..slot_count {
            let (_, cnt, ref bx) = slots[si];
            if cnt > 1 && (cnt > LEAF_SIZE || depth == 0) {
                let score = bx.surface_area() * (cnt as f64);
                if score > best_score {
                    best_score = score;
                    best_slot = si;
                }
            }
        }
        if best_slot == usize::MAX {
            break;
        }
        let (s_start, s_cnt, _) = slots[best_slot];
        let (mid, l_box, r_box) = partition_sah_12bin_f64(primitives, prim_indices, s_start, s_cnt);
        slots[best_slot] = (s_start, mid - s_start, l_box);
        slots[slot_count] = (mid, (s_start + s_cnt) - mid, r_box);
        slot_count += 1;
    }

    for ci in 0..slot_count {
        let (c_start, c_cnt, c_box) = slots[ci];
        let tag = if c_cnt <= LEAF_SIZE {
            pack_quad_bvh64_leaf(c_start, c_cnt.min(127))
        } else {
            build_quad64_node_recursive(
                primitives,
                prim_indices,
                c_start,
                c_cnt,
                c_box,
                nodes,
                next_node,
                depth + 1,
            )?
        };
        nodes[node_idx].min_x[ci] = round_f64_to_f16_neg_inf(c_box.min.x);
        nodes[node_idx].min_y[ci] = round_f64_to_f16_neg_inf(c_box.min.y);
        nodes[node_idx].min_z[ci] = round_f64_to_f16_neg_inf(c_box.min.z);
        nodes[node_idx].max_x[ci] = round_f64_to_f16_pos_inf(c_box.max.x);
        nodes[node_idx].max_y[ci] = round_f64_to_f16_pos_inf(c_box.max.y);
        nodes[node_idx].max_z[ci] = round_f64_to_f16_pos_inf(c_box.max.z);
        nodes[node_idx].child_or_prim[ci] = tag;
    }

    Ok(node_idx as u32)
}

/// 4-wide SIMD ray slab query over a [`QuadBvh64Node`] array (`HotZeroHeap`: zero heap allocations).
pub fn raycast_quad_bvh64(
    nodes: &[QuadBvh64Node],
    primitives: &[Aabb],
    prim_indices: &[u32],
    root: usize,
    node_count: usize,
    origin: [f32; 3],
    dir: [f32; 3],
    max_toi: f32,
    out_indices: &mut [u32],
    stack: &mut [u32],
) -> Result<usize, BvhError> {
    if node_count == 0 {
        return Ok(0);
    }
    if stack.len() < MAX_BVH_DEPTH * 2 {
        return Err(BvhError::SortBufferTooSmall {
            required: MAX_BVH_DEPTH * 2,
        });
    }
    let mut out_count = 0usize;
    let mut top = 0usize;
    stack[top] = root as u32;
    top += 1;

    let orig_p = Point3::new(origin[0] as f64, origin[1] as f64, origin[2] as f64);
    let dir_p = Point3::new(dir[0] as f64, dir[1] as f64, dir[2] as f64);

    while top > 0 {
        top -= 1;
        let node = &nodes[stack[top] as usize];
        let (hits, t_enter) =
            etalon_sim::physics3d::quad_bvh64::simd_ray_aabb_4(node, origin, dir, max_toi);

        let mut order = [(0usize, 0.0f32); 4];
        let mut order_len = 0usize;
        for lane in 0..4 {
            if hits[lane] {
                order[order_len] = (lane, t_enter[lane]);
                order_len += 1;
            }
        }
        for i in 1..order_len {
            let key = order[i];
            let mut j = i;
            while j > 0 && order[j - 1].1 > key.1 {
                order[j] = order[j - 1];
                j -= 1;
            }
            order[j] = key;
        }

        for rev in (0..order_len).rev() {
            let lane = order[rev].0;
            let tag = node.child_or_prim[lane];
            if let Some((first, count)) = unpack_quad_bvh64_leaf(tag) {
                for i in 0..count {
                    if out_count >= out_indices.len() {
                        return Ok(out_count);
                    }
                    let p_idx = prim_indices[first + i];
                    let p = &primitives[p_idx as usize];
                    if ray_aabb_f64(
                        [p.min.x, p.min.y, p.min.z],
                        [p.max.x, p.max.y, p.max.z],
                        orig_p,
                        dir_p,
                        max_toi as f64,
                    )
                    .is_some()
                    {
                        out_indices[out_count] = p_idx;
                        out_count += 1;
                    }
                }
            } else if top < stack.len() {
                stack[top] = tag;
                top += 1;
            }
        }
    }

    Ok(out_count)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::super::primitives::Point3;
    use super::*;

    fn make_aabb(min: [f64; 3], max: [f64; 3]) -> Aabb {
        Aabb::new(
            Point3::new(min[0], min[1], min[2]),
            Point3::new(max[0], max[1], max[2]),
        )
    }

    fn unit_cubes() -> Vec<Aabb> {
        // 8 unit cubes in a 2×2×2 grid.
        let mut prims = Vec::new();
        for x in 0..2 {
            for y in 0..2 {
                for z in 0..2 {
                    let min = [x as f64, y as f64, z as f64];
                    let max = [(x + 1) as f64, (y + 1) as f64, (z + 1) as f64];
                    prims.push(make_aabb(min, max));
                }
            }
        }
        prims
    }

    #[test]
    fn bvh_node_is_pod_with_exact_size() {
        assert_eq!(std::mem::size_of::<BvhNode>(), BVH_NODE_SIZE);
        assert_eq!(std::mem::align_of::<BvhNode>(), 4);
    }

    #[test]
    fn build_bvh_8_cubes() {
        let prims = unit_cubes();
        let n = prims.len();
        let mut nodes = vec![BvhNode::default(); 2 * n];
        let mut prim_indices = vec![0u32; n];
        let mut morton_codes = vec![0u64; n];
        let mut sort_indices = vec![0u32; n];

        let (node_count, root) = build_bvh_recursive(
            &prims,
            &mut nodes,
            &mut prim_indices,
            &mut morton_codes,
            &mut sort_indices,
        )
        .unwrap();

        assert!(node_count > 0);
        assert_eq!(root, 0);
        // 8 prims with LEAF_SIZE=4: root + 2 leaves = 3 nodes.
        assert_eq!(node_count, 3);
    }

    #[test]
    fn build_bvh_deterministic() {
        let prims = unit_cubes();
        let n = prims.len();

        let mut nodes_a = vec![BvhNode::default(); 2 * n];
        let mut indices_a = vec![0u32; n];
        let mut codes_a = vec![0u64; n];
        let mut sort_a = vec![0u32; n];
        let (count_a, _) = build_bvh_recursive(
            &prims,
            &mut nodes_a,
            &mut indices_a,
            &mut codes_a,
            &mut sort_a,
        )
        .unwrap();

        let mut nodes_b = vec![BvhNode::default(); 2 * n];
        let mut indices_b = vec![0u32; n];
        let mut codes_b = vec![0u64; n];
        let mut sort_b = vec![0u32; n];
        let (count_b, _) = build_bvh_recursive(
            &prims,
            &mut nodes_b,
            &mut indices_b,
            &mut codes_b,
            &mut sort_b,
        )
        .unwrap();

        assert_eq!(count_a, count_b);
        assert_eq!(nodes_a[..count_a], nodes_b[..count_b]);
        assert_eq!(indices_a, indices_b);
    }

    #[test]
    fn query_overlap_finds_correct_primitives() {
        let prims = unit_cubes();
        let n = prims.len();
        let mut nodes = vec![BvhNode::default(); 2 * n];
        let mut prim_indices = vec![0u32; n];
        let mut morton_codes = vec![0u64; n];
        let mut sort_indices = vec![0u32; n];

        let (node_count, root) = build_bvh_recursive(
            &prims,
            &mut nodes,
            &mut prim_indices,
            &mut morton_codes,
            &mut sort_indices,
        )
        .unwrap();

        // Query: a box that covers only the (0,0,0) cube.
        let query = make_aabb([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]);
        let mut out = vec![0u32; n];
        let mut stack = vec![0u32; MAX_BVH_DEPTH * 2];
        let count = query_overlap(
            &nodes,
            &prims,
            &prim_indices,
            root,
            node_count,
            &query,
            &mut out,
            &mut stack,
        )
        .unwrap();

        assert_eq!(count, 1);
        // The found primitive should be the one at (0,0,0).
        let found_prim = prims[out[0] as usize];
        assert_eq!(found_prim.min, Point3::new(0.0, 0.0, 0.0));
    }

    #[test]
    fn query_overlap_all() {
        let prims = unit_cubes();
        let n = prims.len();
        let mut nodes = vec![BvhNode::default(); 2 * n];
        let mut prim_indices = vec![0u32; n];
        let mut morton_codes = vec![0u64; n];
        let mut sort_indices = vec![0u32; n];

        let (node_count, root) = build_bvh_recursive(
            &prims,
            &mut nodes,
            &mut prim_indices,
            &mut morton_codes,
            &mut sort_indices,
        )
        .unwrap();

        // Query: a box that covers everything.
        let query = make_aabb([-10.0, -10.0, -10.0], [10.0, 10.0, 10.0]);
        let mut out = vec![0u32; n];
        let mut stack = vec![0u32; MAX_BVH_DEPTH * 2];
        let count = query_overlap(
            &nodes,
            &prims,
            &prim_indices,
            root,
            node_count,
            &query,
            &mut out,
            &mut stack,
        )
        .unwrap();

        assert_eq!(count, n);
    }

    #[test]
    fn query_closest_finds_nearest() {
        let prims = unit_cubes();
        let n = prims.len();
        let mut nodes = vec![BvhNode::default(); 2 * n];
        let mut prim_indices = vec![0u32; n];
        let mut morton_codes = vec![0u64; n];
        let mut sort_indices = vec![0u32; n];

        let (node_count, root) = build_bvh_recursive(
            &prims,
            &mut nodes,
            &mut prim_indices,
            &mut morton_codes,
            &mut sort_indices,
        )
        .unwrap();

        let point = Point3::new(0.1, 0.1, 0.1);
        let mut stack = vec![0u32; MAX_BVH_DEPTH * 2];
        let result = query_closest(
            &nodes,
            &prims,
            &prim_indices,
            root,
            node_count,
            point,
            &mut stack,
        )
        .unwrap();

        assert!(result.is_some());
        let (idx, dist_sq) = result.unwrap();
        // The closest cube should be at (0,0,0).
        let prim = &prims[idx as usize];
        assert_eq!(prim.min, Point3::new(0.0, 0.0, 0.0));
        // Point is inside the cube, so distance is 0.
        assert!(dist_sq < 1e-12);
    }

    #[test]
    fn query_closest_outside() {
        let prims = unit_cubes();
        let n = prims.len();
        let mut nodes = vec![BvhNode::default(); 2 * n];
        let mut prim_indices = vec![0u32; n];
        let mut morton_codes = vec![0u64; n];
        let mut sort_indices = vec![0u32; n];

        let (node_count, root) = build_bvh_recursive(
            &prims,
            &mut nodes,
            &mut prim_indices,
            &mut morton_codes,
            &mut sort_indices,
        )
        .unwrap();

        // Point far from all cubes.
        let point = Point3::new(5.0, 5.0, 5.0);
        let mut stack = vec![0u32; MAX_BVH_DEPTH * 2];
        let result = query_closest(
            &nodes,
            &prims,
            &prim_indices,
            root,
            node_count,
            point,
            &mut stack,
        )
        .unwrap();

        assert!(result.is_some());
        let (_idx, dist_sq) = result.unwrap();
        // Closest cube is at (1,1,1), distance from (5,5,5) to (2,2,2) corner = sqrt(3*9)=sqrt(27)
        assert!((dist_sq - 27.0).abs() < 1e-10, "dist_sq={dist_sq}");
    }

    #[test]
    fn differential_vs_brute_force_overlap() {
        // Random-ish AABBs.
        let prims: Vec<Aabb> = (0..20)
            .map(|i| {
                let x = (i % 5) as f64;
                let y = ((i / 5) % 4) as f64;
                let z = (i / 20) as f64;
                make_aabb([x, y, z], [x + 0.8, y + 0.8, z + 0.8])
            })
            .collect();
        let n = prims.len();
        let mut nodes = vec![BvhNode::default(); 2 * n];
        let mut prim_indices = vec![0u32; n];
        let mut morton_codes = vec![0u64; n];
        let mut sort_indices = vec![0u32; n];

        let (node_count, root) = build_bvh_recursive(
            &prims,
            &mut nodes,
            &mut prim_indices,
            &mut morton_codes,
            &mut sort_indices,
        )
        .unwrap();

        let query = make_aabb([1.5, 1.5, 0.0], [3.5, 2.5, 1.0]);
        let mut bvh_out = vec![0u32; n];
        let mut stack = vec![0u32; MAX_BVH_DEPTH * 2];
        let bvh_count = query_overlap(
            &nodes,
            &prims,
            &prim_indices,
            root,
            node_count,
            &query,
            &mut bvh_out,
            &mut stack,
        )
        .unwrap();

        // Brute force.
        let mut brute_out: Vec<u32> = Vec::new();
        for (i, p) in prims.iter().enumerate() {
            if p.overlaps(&query) {
                brute_out.push(i as u32);
            }
        }

        // Compare as sets.
        let mut bvh_sorted: Vec<u32> = bvh_out[..bvh_count].to_vec();
        bvh_sorted.sort_unstable();
        let mut brute_sorted = brute_out.clone();
        brute_sorted.sort_unstable();
        assert_eq!(bvh_sorted, brute_sorted, "BVH and brute force must agree");
    }

    #[test]
    fn empty_bvh_returns_empty() {
        let prims: Vec<Aabb> = vec![];
        let mut nodes = vec![BvhNode::default(); 1];
        let mut prim_indices = vec![0u32; 1];
        let mut morton_codes = vec![0u64; 1];
        let mut sort_indices = vec![0u32; 1];

        let (node_count, _) = build_bvh_recursive(
            &prims,
            &mut nodes,
            &mut prim_indices,
            &mut morton_codes,
            &mut sort_indices,
        )
        .unwrap();

        assert_eq!(node_count, 0);
    }

    #[test]
    fn single_primitive_bvh() {
        let prims = vec![make_aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])];
        let n = prims.len();
        let mut nodes = vec![BvhNode::default(); 2 * n];
        let mut prim_indices = vec![0u32; n];
        let mut morton_codes = vec![0u64; n];
        let mut sort_indices = vec![0u32; n];

        let (node_count, root) = build_bvh_recursive(
            &prims,
            &mut nodes,
            &mut prim_indices,
            &mut morton_codes,
            &mut sort_indices,
        )
        .unwrap();

        assert_eq!(node_count, 1);
        let node = &nodes[root];
        assert_eq!(node.right_or_count, 1); // leaf with 1 primitive
    }

    #[test]
    fn build_bvh_sah_12bin_is_deterministic_zero_heap_and_matches_raycast() {
        let mut prims = Vec::new();
        for x in 0..4 {
            for y in 0..4 {
                for z in 0..2 {
                    let fx = x as f64 * 2.0;
                    let fy = y as f64 * 2.0;
                    let fz = z as f64 * 2.0;
                    prims.push(make_aabb([fx, fy, fz], [fx + 1.0, fy + 1.0, fz + 1.0]));
                }
            }
        }
        let n = prims.len();
        let mut nodes_a = vec![BvhNode::default(); 2 * n];
        let mut idx_a = vec![0u32; n];
        let mut nodes_b = vec![BvhNode::default(); 2 * n];
        let mut idx_b = vec![0u32; n];

        let (cnt_a, root_a) = build_bvh_sah(&prims, &mut nodes_a, &mut idx_a).unwrap();
        let (cnt_b, root_b) = build_bvh_sah(&prims, &mut nodes_b, &mut idx_b).unwrap();
        assert_eq!(cnt_a, cnt_b);
        assert_eq!(root_a, 0);
        assert_eq!(root_b, 0);
        assert_eq!(nodes_a[..cnt_a], nodes_b[..cnt_b]);
        assert_eq!(idx_a, idx_b);

        let mut stack = vec![0u32; MAX_BVH_DEPTH * 2];
        let mut out = vec![0u32; n];

        // HotZeroHeap verification: build_bvh_sah + raycast_bvh allocate zero bytes.
        super::super::allocation_counter::assert_zero_alloc("build_bvh_sah_and_raycast", || {
            let (cnt, root) = build_bvh_sah(&prims, &mut nodes_a, &mut idx_a).unwrap();
            let hits = raycast_bvh(
                &nodes_a,
                &prims,
                &idx_a,
                root,
                cnt,
                Point3::new(0.5, 0.5, -5.0),
                Point3::new(0.0, 0.0, 1.0),
                20.0,
                &mut out,
                &mut stack,
            )
            .unwrap();
            assert!(hits >= 2);
        });

        let hits = raycast_bvh(
            &nodes_a,
            &prims,
            &idx_a,
            root_a,
            cnt_a,
            Point3::new(0.5, 0.5, -5.0),
            Point3::new(0.0, 0.0, 1.0),
            20.0,
            &mut out,
            &mut stack,
        )
        .unwrap();
        let mut got: Vec<u32> = out[..hits].to_vec();
        got.sort_unstable();
        let mut expected = Vec::new();
        for (i, p) in prims.iter().enumerate() {
            if ray_aabb_f64(
                [p.min.x, p.min.y, p.min.z],
                [p.max.x, p.max.y, p.max.z],
                Point3::new(0.5, 0.5, -5.0),
                Point3::new(0.0, 0.0, 1.0),
                20.0,
            )
            .is_some()
            {
                expected.push(i as u32);
            }
        }
        assert_eq!(got, expected);
    }

    #[test]
    fn quad_bvh64_sah_64_byte_node_f16_containment_and_raycast() {
        assert_eq!(std::mem::size_of::<QuadBvh64Node>(), 64);
        assert_eq!(std::mem::align_of::<QuadBvh64Node>(), 64);

        let prims: Vec<Aabb> = (0..16)
            .map(|i| {
                let x = (i % 4) as f64 * 1.37 - 2.13;
                let y = (i / 4) as f64 * 1.19 + 0.07;
                make_aabb([x, y, -0.33], [x + 0.77, y + 0.89, 0.91])
            })
            .collect();
        let n = prims.len();
        let mut qnodes = vec![QuadBvh64Node::default(); n];
        let mut pidx = vec![0u32; n];
        let (qcnt, qroot) = build_quad_bvh64_sah(&prims, &mut qnodes, &mut pidx).unwrap();
        assert!(qcnt >= 1);

        // Verify directed-rounding f16 child bounds strictly contain all child f64 primitives.
        for node in &qnodes[..qcnt] {
            for lane in 0..4 {
                if let Some((first, count)) = unpack_quad_bvh64_leaf(node.child_or_prim[lane]) {
                    let lo_x = f16_to_f32(node.min_x[lane]) as f64;
                    let lo_y = f16_to_f32(node.min_y[lane]) as f64;
                    let lo_z = f16_to_f32(node.min_z[lane]) as f64;
                    let hi_x = f16_to_f32(node.max_x[lane]) as f64;
                    let hi_y = f16_to_f32(node.max_y[lane]) as f64;
                    let hi_z = f16_to_f32(node.max_z[lane]) as f64;
                    for &pid in &pidx[first..first + count] {
                        let p = &prims[pid as usize];
                        assert!(lo_x <= p.min.x && p.max.x <= hi_x);
                        assert!(lo_y <= p.min.y && p.max.y <= hi_y);
                        assert!(lo_z <= p.min.z && p.max.z <= hi_z);
                    }
                }
            }
        }

        let mut stack = vec![0u32; MAX_BVH_DEPTH * 2];
        let mut out = vec![0u32; n];
        let target_center = [
            0.5 * (prims[5].min.x + prims[5].max.x) as f32,
            0.5 * (prims[5].min.y + prims[5].max.y) as f32,
            -5.0f32,
        ];
        let hit_cnt = raycast_quad_bvh64(
            &qnodes,
            &prims,
            &pidx,
            qroot,
            qcnt,
            target_center,
            [0.0, 0.0, 1.0],
            20.0,
            &mut out,
            &mut stack,
        )
        .unwrap();
        assert!(out[..hit_cnt].contains(&5));
    }
}
