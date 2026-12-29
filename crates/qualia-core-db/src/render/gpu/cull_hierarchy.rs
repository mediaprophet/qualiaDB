// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! 3-level CPU cull hierarchy (chunk AABB -> instance sphere + optional HZB ->
//! meshlet normal-cone backface & sub-pixel) and flat WebGL2 CPU BVH frustum culler.

use core::ops::Range;

/// Independent camera/pass classification for culling decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CullViewKind {
    MainCamera,
    ShadowCascade(u8),
    PlanarReflection,
}

impl CullViewKind {
    /// Numeric view tag matching `instance_cull_indirect.wgsl` (`VIEW_*`).
    #[inline]
    pub const fn view_tag(self) -> u32 {
        match self {
            Self::MainCamera => 0,
            Self::ShadowCascade(_) => 1,
            Self::PlanarReflection => 2,
        }
    }
    /// Main-camera HZB depth is only valid for the main camera view.
    #[inline]
    pub const fn allows_hzb(self) -> bool {
        matches!(self, Self::MainCamera)
    }
}

/// Six normalized inward-pointing Gribb-Hartmann frustum planes (`n.p + d >= 0` is inside).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frustum6 {
    pub planes: [[f32; 4]; 6],
}

impl Frustum6 {
    /// Extracts 6 normalized planes from a column-major view-projection matrix
    /// using WebGPU `[0, 1]` clip-space Z (`Left, Right, Bottom, Top, Near, Far`).
    #[inline]
    pub fn from_view_proj(vp: [[f32; 4]; 4]) -> Self {
        let row = |r: usize| [vp[0][r], vp[1][r], vp[2][r], vp[3][r]];
        let (rx, ry, rz, rw) = (row(0), row(1), row(2), row(3));
        let add = |a: [f32; 4], b: [f32; 4]| [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]];
        let sub = |a: [f32; 4], b: [f32; 4]| [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]];
        let raw = [add(rw, rx), sub(rw, rx), add(rw, ry), sub(rw, ry), rz, sub(rw, rz)];
        let mut planes = [[0.0f32; 4]; 6];
        for i in 0..6 {
            let p = raw[i];
            let len_sq = p[0] * p[0] + p[1] * p[1] + p[2] * p[2];
            planes[i] = if len_sq > 1.0e-16 && len_sq.is_finite() && p[3].is_finite() {
                let inv = 1.0 / len_sq.sqrt();
                [p[0] * inv, p[1] * inv, p[2] * inv, p[3] * inv]
            } else {
                [0.0, 0.0, 1.0, f32::INFINITY]
            };
        }
        Self { planes }
    }

    /// Positive-vertex AABB-vs-frustum test. Non-finite or inverted bounds fail open.
    #[inline]
    pub fn intersects_aabb(&self, aabb_min: [f32; 3], aabb_max: [f32; 3]) -> bool {
        if !finite3(aabb_min) || !finite3(aabb_max)
            || aabb_min[0] > aabb_max[0] || aabb_min[1] > aabb_max[1] || aabb_min[2] > aabb_max[2]
        { return true; }
        for p in self.planes {
            let px = if p[0] >= 0.0 { aabb_max[0] } else { aabb_min[0] };
            let py = if p[1] >= 0.0 { aabb_max[1] } else { aabb_min[1] };
            let pz = if p[2] >= 0.0 { aabb_max[2] } else { aabb_min[2] };
            if p[0] * px + p[1] * py + p[2] * pz + p[3] < 0.0 { return false; }
        }
        true
    }

    /// Sphere-vs-frustum test. Non-finite bounds fail open.
    #[inline]
    pub fn intersects_sphere(&self, center: [f32; 3], radius: f32) -> bool {
        if !finite3(center) || !radius.is_finite() { return true; }
        let r = radius.max(0.0);
        for p in self.planes {
            if p[0] * center[0] + p[1] * center[1] + p[2] * center[2] + p[3] < -r { return false; }
        }
        true
    }
}

/// Level-1 coarse spatial chunk node referencing a contiguous slice of instances.
#[derive(Clone, Debug, PartialEq)]
pub struct ChunkCullNode {
    pub chunk_id: u32,
    pub aabb_min: [f32; 3],
    pub aabb_max: [f32; 3],
    pub instance_range: Range<usize>,
}

/// Level-2 instance bounding sphere referencing a contiguous slice of meshlets.
#[derive(Clone, Debug, PartialEq)]
pub struct CullInstance {
    pub center: [f32; 3],
    pub radius: f32,
    pub meshlet_range: Range<usize>,
}

/// Level-3 meshlet normal-cone and bounding-sphere metadata.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshletConeBounds {
    pub apex: [f32; 3],
    pub axis: [f32; 3],
    /// Sine of the normal-cone half-angle in `(0.0, 1.0)`.
    /// Values `<= 0.0`, `>= 1.0`, or non-finite disable cone backface culling.
    pub sin_half_angle_cutoff: f32,
    pub bounds_sphere_center: [f32; 3],
    pub bounds_sphere_radius: f32,
}

impl MeshletConeBounds {
    /// Returns `true` when every normal inside the cone and bounding sphere faces strictly away
    /// from `camera_pos`, matching `meshlet_cut.wgsl` (`sin(half_angle)` in `(0.0, 1.0)`).
    #[inline]
    pub fn is_cone_backface(&self, camera_pos: [f32; 3]) -> bool {
        let cutoff = self.sin_half_angle_cutoff;
        if !(cutoff.is_finite() && cutoff > 0.0 && cutoff < 1.0) { return false; }
        if !finite3(self.apex) || !finite3(self.axis) || !finite3(camera_pos)
            || !finite3(self.bounds_sphere_center) || !self.bounds_sphere_radius.is_finite()
        { return false; }
        let ax_len_sq = dot3(self.axis, self.axis);
        let to_apex = sub3(self.apex, camera_pos);
        let view_len_sq = dot3(to_apex, to_apex);
        if !(ax_len_sq > 1.0e-12 && view_len_sq > 1.0e-12) { return false; }
        let radius = self.bounds_sphere_radius.max(0.0);
        let dist = view_len_sq.sqrt();
        if dist <= radius + 1.0e-3 { return false; }
        let sin_slack = (radius / dist).clamp(0.0, 1.0);
        let effective_cutoff = cutoff + sin_slack;
        if !(effective_cutoff < 1.0) { return false; }
        dot3(self.axis, to_apex) / (ax_len_sq.sqrt() * dist) > effective_cutoff
    }

    /// Returns `true` when the conservative projected sphere diameter is below `min_px`.
    #[inline]
    pub fn is_subpixel(&self, camera_pos: [f32; 3], proj_scale: f32, min_px: f32) -> bool {
        if !(min_px > 0.0 && proj_scale > 0.0 && min_px.is_finite() && proj_scale.is_finite()) {
            return false;
        }
        let r = self.bounds_sphere_radius.max(0.0);
        let d_vec = sub3(self.bounds_sphere_center, camera_pos);
        let dist = dot3(d_vec, d_vec).sqrt();
        if !dist.is_finite() || dist <= r + 1.0e-3 {
            return false;
        }
        ((2.0 * r) / (dist - r)) * proj_scale < min_px
    }
}

/// Active view configuration passed into [`run_3level_cpu_cull`].
pub struct CullViewContext<'a> {
    pub kind: CullViewKind,
    pub frustum: Frustum6,
    pub camera_pos: [f32; 3],
    /// `0.5 * viewport_height_px / tan(0.5 * fov_y_rad)`.
    pub proj_scale: f32,
    pub min_subpixel_px: f32,
    /// Optional HZB predicate returning `true` when visible and `false` when occluded.
    pub hzb_visible: Option<&'a dyn Fn([f32; 3], f32) -> bool>,
}

/// Counters produced by the 3-level CPU cull hierarchy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CullHierarchyStats {
    pub chunks_tested: usize,
    pub chunks_visible: usize,
    pub chunks_culled: usize,
    pub instances_tested: usize,
    pub instances_visible: usize,
    pub instances_frustum_culled: usize,
    pub instances_hzb_culled: usize,
    pub meshlets_tested: usize,
    pub meshlets_visible: usize,
    pub meshlets_cone_culled: usize,
    pub meshlets_subpixel_culled: usize,
}

/// Runs Level 1 (chunk AABB frustum), Level 2 (instance sphere frustum + optional HZB),
/// and Level 3 (meshlet normal-cone backface + sub-pixel projected diameter).
pub fn run_3level_cpu_cull(
    view: &CullViewContext<'_>,
    chunks: &[ChunkCullNode],
    instances: &[CullInstance],
    meshlets: &[MeshletConeBounds],
) -> CullHierarchyStats {
    let mut stats = CullHierarchyStats::default();
    let allow_hzb = view.kind.allows_hzb();
    for chunk in chunks {
        stats.chunks_tested += 1;
        if !view.frustum.intersects_aabb(chunk.aabb_min, chunk.aabb_max) {
            stats.chunks_culled += 1;
            continue;
        }
        stats.chunks_visible += 1;
        let i_start = chunk.instance_range.start.min(instances.len());
        let i_end = chunk.instance_range.end.min(instances.len());
        for inst in &instances[i_start..i_end] {
            stats.instances_tested += 1;
            if !view.frustum.intersects_sphere(inst.center, inst.radius) {
                stats.instances_frustum_culled += 1;
                continue;
            }
            if allow_hzb {
                if let Some(hzb_ok) = view.hzb_visible {
                    if !hzb_ok(inst.center, inst.radius) {
                        stats.instances_hzb_culled += 1;
                        continue;
                    }
                }
            }
            stats.instances_visible += 1;
            let m_start = inst.meshlet_range.start.min(meshlets.len());
            let m_end = inst.meshlet_range.end.min(meshlets.len());
            for meshlet in &meshlets[m_start..m_end] {
                stats.meshlets_tested += 1;
                if meshlet.is_subpixel(view.camera_pos, view.proj_scale, view.min_subpixel_px) {
                    stats.meshlets_subpixel_culled += 1;
                } else if meshlet.is_cone_backface(view.camera_pos) {
                    stats.meshlets_cone_culled += 1;
                } else {
                    stats.meshlets_visible += 1;
                }
            }
        }
    }
    stats
}

const MAX_BVH_DEPTH: u32 = 48;
const BVH_LEAF_TARGET: usize = 4;
const BVH_STACK_CAP: usize = 64;

/// 32-byte cache-aligned flat BVH node (2 nodes per 64-byte cache line).
/// When `count == 0`, left child is `left_or_first` and right child is `left_or_first + 1`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatBvhNode {
    pub aabb_min: [f32; 3],
    pub left_or_first: u32,
    pub aabb_max: [f32; 3],
    pub count: u32,
}

const _: [(); 32] = [(); core::mem::size_of::<FlatBvhNode>()];

/// Contiguous linear BVH optimized for non-recursive WebGL2 CPU frustum culling.
#[derive(Clone, Debug, Default)]
pub struct FlatBvh {
    pub nodes: Vec<FlatBvhNode>,
    pub prim_indices: Vec<u32>,
    pub prim_aabbs: Vec<([f32; 3], [f32; 3])>,
}

/// Builds a flat BVH over world-space AABBs using an explicit iterative build stack.
pub fn build_flat_bvh(aabbs: &[([f32; 3], [f32; 3])]) -> FlatBvh {
    if aabbs.is_empty() {
        return FlatBvh::default();
    }
    let mut prim_indices: Vec<u32> = (0..aabbs.len() as u32).collect();
    let prim_aabbs = aabbs.to_vec();
    let mut nodes: Vec<FlatBvhNode> = Vec::with_capacity(aabbs.len() * 2);
    let (rmin, rmax) = compute_bounds(&prim_indices, &prim_aabbs);
    nodes.push(FlatBvhNode { aabb_min: rmin, left_or_first: 0, aabb_max: rmax, count: 0 });
    let mut work = vec![(0usize, 0usize, prim_indices.len(), 0u32)];
    while let Some((node_idx, start, end, depth)) = work.pop() {
        let len = end - start;
        if len <= BVH_LEAF_TARGET || depth >= MAX_BVH_DEPTH {
            nodes[node_idx].left_or_first = start as u32;
            nodes[node_idx].count = len as u32;
            continue;
        }
        let (n_min, n_max) = (nodes[node_idx].aabb_min, nodes[node_idx].aabb_max);
        let ext = sub3(n_max, n_min);
        let axis = if ext[1] > ext[0] && ext[1] >= ext[2] { 1 } else if ext[2] > ext[0] && ext[2] > ext[1] { 2 } else { 0 };
        let mid = start + len / 2;
        prim_indices[start..end].sort_unstable_by(|&a, &b| {
            let ca = (prim_aabbs[a as usize].0[axis] + prim_aabbs[a as usize].1[axis]) * 0.5;
            let cb = (prim_aabbs[b as usize].0[axis] + prim_aabbs[b as usize].1[axis]) * 0.5;
            ca.total_cmp(&cb)
        });
        let left_idx = nodes.len();
        let (l_min, l_max) = compute_bounds(&prim_indices[start..mid], &prim_aabbs);
        let (r_min, r_max) = compute_bounds(&prim_indices[mid..end], &prim_aabbs);
        nodes.push(FlatBvhNode { aabb_min: l_min, left_or_first: 0, aabb_max: l_max, count: 0 });
        nodes.push(FlatBvhNode { aabb_min: r_min, left_or_first: 0, aabb_max: r_max, count: 0 });
        nodes[node_idx].left_or_first = left_idx as u32;
        nodes[node_idx].count = 0;
        work.push((left_idx + 1, mid, end, depth + 1));
        work.push((left_idx, start, mid, depth + 1));
    }
    FlatBvh { nodes, prim_indices, prim_aabbs }
}

/// Traverses `bvh` iteratively with a fixed `[u32; 64]` stack (zero recursion, zero traversal alloc)
/// and appends every visible primitive index into `out_visible`.
/// Bounds errors or manual-tree stack overflow fail open via a conservative linear frustum scan.
pub fn cull_flat_bvh(bvh: &FlatBvh, frustum: &Frustum6, out_visible: &mut Vec<u32>) -> usize {
    if bvh.nodes.is_empty() { return 0; }
    let start_len = out_visible.len();
    let mut stack = [0u32; BVH_STACK_CAP];
    let mut sp = 1usize;
    stack[0] = 0;
    while sp > 0 {
        sp -= 1;
        let Some(&node) = bvh.nodes.get(stack[sp] as usize) else {
            return fail_open_all_prims(bvh, frustum, out_visible, start_len);
        };
        if !frustum.intersects_aabb(node.aabb_min, node.aabb_max) { continue; }
        if node.count > 0 {
            let first = node.left_or_first as usize;
            let Some(leaf_prims) = first
                .checked_add(node.count as usize)
                .and_then(|end| bvh.prim_indices.get(first..end))
            else {
                return fail_open_all_prims(bvh, frustum, out_visible, start_len);
            };
            for &prim in leaf_prims {
                let Some(&(pmin, pmax)) = bvh.prim_aabbs.get(prim as usize) else {
                    return fail_open_all_prims(bvh, frustum, out_visible, start_len);
                };
                if frustum.intersects_aabb(pmin, pmax) { out_visible.push(prim); }
            }
        } else {
            let left = node.left_or_first;
            let Some(right) = left.checked_add(1) else {
                return fail_open_all_prims(bvh, frustum, out_visible, start_len);
            };
            if (right as usize) >= bvh.nodes.len() || sp + 2 > BVH_STACK_CAP {
                return fail_open_all_prims(bvh, frustum, out_visible, start_len);
            }
            stack[sp] = right;
            stack[sp + 1] = left;
            sp += 2;
        }
    }
    out_visible.len() - start_len
}

fn fail_open_all_prims(bvh: &FlatBvh, frustum: &Frustum6, out_visible: &mut Vec<u32>, start_len: usize) -> usize {
    out_visible.truncate(start_len);
    for (i, &(pmin, pmax)) in bvh.prim_aabbs.iter().enumerate() {
        if frustum.intersects_aabb(pmin, pmax) { out_visible.push(i as u32); }
    }
    out_visible.len() - start_len
}

fn compute_bounds(indices: &[u32], aabbs: &[([f32; 3], [f32; 3])]) -> ([f32; 3], [f32; 3]) {
    let mut bmin = [f32::INFINITY; 3];
    let mut bmax = [f32::NEG_INFINITY; 3];
    for &idx in indices {
        let (mn, mx) = aabbs[idx as usize];
        bmin = [bmin[0].min(mn[0]), bmin[1].min(mn[1]), bmin[2].min(mn[2])];
        bmax = [bmax[0].max(mx[0]), bmax[1].max(mx[1]), bmax[2].max(mx[2])];
    }
    (bmin, bmax)
}

#[inline]
fn finite3(v: [f32; 3]) -> bool { v[0].is_finite() && v[1].is_finite() && v[2].is_finite() }
#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }

#[cfg(test)]
mod tests {
    use super::*;

    fn ortho_vp(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> [[f32; 4]; 4] {
        [
            [2.0 / (r - l), 0.0, 0.0, 0.0],
            [0.0, 2.0 / (t - b), 0.0, 0.0],
            [0.0, 0.0, -1.0 / (f - n), 0.0],
            [-(r + l) / (r - l), -(t + b) / (t - b), -n / (f - n), 1.0],
        ]
    }

    #[test]
    fn frustum_planes_normalize_and_classify() {
        let f = Frustum6::from_view_proj(ortho_vp(-10.0, 10.0, -10.0, 10.0, 1.0, 50.0));
        for p in f.planes {
            let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-5, "non-unit plane normal {len}");
        }
        assert!(f.intersects_sphere([0.0, 0.0, -10.0], 1.0));
        assert!(!f.intersects_sphere([25.0, 0.0, -10.0], 1.0));
        assert!(!f.intersects_aabb([-1.0, -1.0, -80.0], [1.0, 1.0, -60.0]));
    }

    #[test]
    fn three_level_cull_and_independent_views() {
        let frustum = Frustum6::from_view_proj(ortho_vp(-20.0, 20.0, -20.0, 20.0, 0.5, 100.0));
        let chunks = vec![
            ChunkCullNode { chunk_id: 0, aabb_min: [-5.0, -5.0, -20.0], aabb_max: [5.0, 5.0, -5.0], instance_range: 0..2 },
            ChunkCullNode { chunk_id: 1, aabb_min: [40.0, 0.0, -20.0], aabb_max: [50.0, 5.0, -5.0], instance_range: 2..3 },
        ];
        let instances = vec![
            CullInstance { center: [0.0, 0.0, -10.0], radius: 2.0, meshlet_range: 0..3 },
            CullInstance { center: [1.0, 0.0, -12.0], radius: 1.0, meshlet_range: 3..4 },
            CullInstance { center: [45.0, 0.0, -10.0], radius: 1.0, meshlet_range: 0..0 },
        ];
        let meshlets = vec![
            MeshletConeBounds { apex: [0.0, 0.0, -10.0], axis: [0.0, 0.0, 1.0], sin_half_angle_cutoff: 0.45, bounds_sphere_center: [0.0, 0.0, -10.0], bounds_sphere_radius: 1.0 },
            MeshletConeBounds { apex: [0.0, 0.0, -10.0], axis: [0.0, 0.0, -1.0], sin_half_angle_cutoff: 0.45, bounds_sphere_center: [0.0, 0.0, -10.0], bounds_sphere_radius: 1.0 },
            MeshletConeBounds { apex: [0.0, 0.0, -50.0], axis: [0.0, 0.0, 1.0], sin_half_angle_cutoff: 0.45, bounds_sphere_center: [0.0, 0.0, -50.0], bounds_sphere_radius: 0.005 },
            MeshletConeBounds { apex: [1.0, 0.0, -12.0], axis: [0.0, 0.0, 1.0], sin_half_angle_cutoff: 0.0, bounds_sphere_center: [1.0, 0.0, -12.0], bounds_sphere_radius: 1.0 },
        ];
        let occlude_second = |c: [f32; 3], _r: f32| c[0] < 0.5;
        let main_view = CullViewContext { kind: CullViewKind::MainCamera, frustum, camera_pos: [0.0; 3], proj_scale: 500.0, min_subpixel_px: 1.0, hzb_visible: Some(&occlude_second) };
        let ms = run_3level_cpu_cull(&main_view, &chunks, &instances, &meshlets);
        assert_eq!((ms.chunks_visible, ms.chunks_culled), (1, 1));
        assert_eq!((ms.instances_visible, ms.instances_hzb_culled), (1, 1));
        assert_eq!((ms.meshlets_visible, ms.meshlets_cone_culled, ms.meshlets_subpixel_culled), (1, 1, 1));
        let shadow_view = CullViewContext { kind: CullViewKind::ShadowCascade(0), frustum, camera_pos: [0.0; 3], proj_scale: 500.0, min_subpixel_px: 1.0, hzb_visible: Some(&occlude_second) };
        let ss = run_3level_cpu_cull(&shadow_view, &chunks, &instances, &meshlets);
        assert_eq!((ss.instances_visible, ss.instances_hzb_culled), (2, 0));
        assert_eq!(CullViewKind::PlanarReflection.view_tag(), 2);
        assert!(!CullViewKind::PlanarReflection.allows_hzb());
    }

    #[test]
    fn flat_bvh_matches_brute_force() {
        let mut aabbs = Vec::new();
        for gz in 0..8 {
            for gx in 0..16 {
                let (x, z) = ((gx as f32 - 8.0) * 4.0, -(gz as f32 * 5.0 + 2.0));
                aabbs.push(([x - 1.0, -1.0, z - 1.0], [x + 1.0, 1.0, z + 1.0]));
            }
        }
        let bvh = build_flat_bvh(&aabbs);
        let frustum = Frustum6::from_view_proj(ortho_vp(-12.0, 14.0, -5.0, 5.0, 3.0, 28.0));
        let mut bvh_vis = Vec::new();
        let count = cull_flat_bvh(&bvh, &frustum, &mut bvh_vis);
        bvh_vis.sort_unstable();
        let brute: Vec<u32> = aabbs.iter().enumerate()
            .filter(|(_, (mn, mx))| frustum.intersects_aabb(*mn, *mx))
            .map(|(i, _)| i as u32)
            .collect();
        assert_eq!(count, brute.len());
        assert_eq!(bvh_vis, brute);
    }

    #[test]
    fn cone_cull_sphere_slack_protects_rim_and_rejects_invalid_cutoffs() {
        let cam = [0.0; 3];
        let rim = MeshletConeBounds { apex: [0.0, 0.0, -10.0], axis: [0.8, 0.0, -0.6], sin_half_angle_cutoff: 0.5, bounds_sphere_center: [0.0, 0.0, -10.0], bounds_sphere_radius: 2.0 };
        assert!(!rim.is_cone_backface(cam));
        let back = MeshletConeBounds { axis: [0.0, 0.0, -1.0], ..rim };
        assert!(back.is_cone_backface(cam));
        for disabled in [-0.5, 0.0, 1.0, 1.2, f32::NAN] {
            assert!(!MeshletConeBounds { sin_half_angle_cutoff: disabled, ..back }.is_cone_backface(cam));
        }
        assert!(!MeshletConeBounds { sin_half_angle_cutoff: 0.85, ..back }.is_cone_backface(cam));
        assert!(!MeshletConeBounds { bounds_sphere_radius: 10.0, ..back }.is_cone_backface(cam));
    }

    #[test]
    fn flat_bvh_fails_open_on_stack_overflow_and_corrupt_leaf() {
        let frustum = Frustum6::from_view_proj(ortho_vp(-10.0, 10.0, -10.0, 10.0, 1.0, 50.0));
        let prim_aabbs = vec![([-1.0, -1.0, -5.0], [1.0, 1.0, -4.0])];
        let mut nodes = Vec::new();
        for i in 0..(BVH_STACK_CAP + 4) {
            nodes.push(FlatBvhNode { aabb_min: [-2.0, -2.0, -10.0], left_or_first: (i * 2 + 1) as u32, aabb_max: [2.0, 2.0, -2.0], count: 0 });
            if i > 0 { nodes.push(FlatBvhNode { aabb_min: [-2.0, -2.0, -10.0], left_or_first: 0, aabb_max: [2.0, 2.0, -2.0], count: 1 }); }
        }
        let deep = FlatBvh { nodes, prim_indices: vec![0], prim_aabbs: prim_aabbs.clone() };
        let mut vis = Vec::new();
        assert_eq!(cull_flat_bvh(&deep, &frustum, &mut vis), 1);
        assert_eq!(vis, vec![0]);
        let corrupt = FlatBvh { nodes: vec![FlatBvhNode { aabb_min: [-2.0, -2.0, -10.0], left_or_first: 5, aabb_max: [2.0, 2.0, -2.0], count: 2 }], prim_indices: vec![0], prim_aabbs };
        vis.clear();
        assert_eq!(cull_flat_bvh(&corrupt, &frustum, &mut vis), 1);
        assert_eq!(vis, vec![0]);
    }
}
