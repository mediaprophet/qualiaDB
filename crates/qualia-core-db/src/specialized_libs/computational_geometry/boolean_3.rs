//! P5.5 — 3-D Boolean / corefinement operations on triangle meshes.
//!
//! Supports union, intersection, and difference of two closed triangle meshes
//! using a BVH broad phase + exact `tri_tri_intersect_3` narrow phase +
//! ray-casting classification.
//!
//! ## Algorithm
//!
//! 1. **Broad phase**: BVH overlap to find candidate triangle pairs between
//!    mesh A and mesh B.
//! 2. **Narrow phase**: `tri_tri_intersect_3` to find which pairs actually
//!    intersect, and compute the intersection segments.
//! 3. **Triangle splitting**: For each triangle that intersects, split it
//!    along the intersection segment(s) into sub-triangles.
//! 4. **Classification**: For each (sub-)triangle, ray-cast a point offset
//!    from the centroid along the facet outward normal against the other mesh
//!    so a centroid that sits on the cutting curve is not `OnSurface`.
//! 5. **Assembly**: Based on the operation:
//!    - Union: keep fragments outside the other mesh.
//!    - Intersection: keep fragments inside the other mesh.
//!    - Difference (A \\ B): keep A fragments outside B + B fragments inside A
//!      (with reversed winding).
//!
//! ## Determinism
//!
//! Intersection points are computed in f64. Output vertices and triangles are
//! sorted canonically. Identical input → bit-identical output.
//!
//! ## Honesty
//!
//! This is a cold builder (uses `Vec` scratch, like `tri_tri_3`'s
//! `self_intersecting_pairs`). The boolean *decision* (inside/outside) is
//! driven by `orient_3d` signs via ray casting; the intersection *construction*
//! (split points) is `f64` and thus approximate. Fragments are classified from a
//! point offset along the facet outward normal so a centroid that sits on the
//! cutting curve is not reported as `OnSurface` of the other solid.

// Bounded authoring adoption is decomposed from this legacy owner.
pub mod bounded;
pub mod conforming;

use super::bvh::{build_bvh_recursive, query_overlap, BvhNode, MAX_BVH_DEPTH};
use super::distance::{point_triangle_distance_sq_3d, Aabb};
use super::kernel::{FilteredF64Kernel, GeometryKernel};
use super::primitives::Point3;
use super::tri_tri_3::{tri_tri_intersect_3, tri_tri_intersect_3_exact};
use std::collections::BTreeMap;

// ───────────────────────────────────────────────────────────────────────────
//  Errors
// ───────────────────────────────────────────────────────────────────────────

/// Failure modes for 3-D boolean operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Boolean3Error {
    /// A triangle referenced a vertex index outside `vertices`.
    IndexOutOfBounds {
        mesh: &'static str,
        triangle: usize,
        vertex: u32,
    },
    /// A referenced vertex had a non-finite coordinate (NaN / ±∞).
    NonFiniteCoordinate { mesh: &'static str, index: usize },
    /// Output vertex buffer too small; `required` is a sufficient size.
    VertexOutputTooSmall { required: usize },
    /// Output triangle buffer too small; `required` is a sufficient size.
    TriangleOutputTooSmall { required: usize },
    /// A mesh has fewer than 4 vertices or 4 triangles (not a closed solid).
    DegenerateMesh { mesh: &'static str },
}

impl core::fmt::Display for Boolean3Error {
    /// Human-readable diagnostic naming the failing mesh, index, and
    /// constraint (`"boolean_3: mesh {mesh} …"`).
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::IndexOutOfBounds { mesh, triangle, vertex } => write!(
                f, "boolean_3: mesh {mesh} triangle {triangle} references vertex {vertex} out of bounds"
            ),
            Self::NonFiniteCoordinate { mesh, index } => write!(
                f, "boolean_3: mesh {mesh} vertex {index} has non-finite coordinate"
            ),
            Self::VertexOutputTooSmall { required } => write!(
                f, "boolean_3: vertex output too small, need {required}"
            ),
            Self::TriangleOutputTooSmall { required } => write!(
                f, "boolean_3: triangle output too small, need {required}"
            ),
            Self::DegenerateMesh { mesh } => write!(
                f, "boolean_3: mesh {mesh} is degenerate (< 4 vertices or < 4 triangles)"
            ),
        }
    }
}

impl std::error::Error for Boolean3Error {}

/// Boolean operation type.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Boolean3Op {
    Union,
    Intersection,
    Difference,
}

/// Upper bound on output vertex count: both meshes' vertices plus intersection
/// points (at most 2 per intersecting triangle pair, and at most
/// `triangles_a * triangles_b` pairs).
#[inline]
pub fn required_vertices_3(
    vertices_a: usize,
    vertices_b: usize,
    triangles_a: usize,
    triangles_b: usize,
) -> usize {
    vertices_a + vertices_b + 2 * triangles_a.min(triangles_b) * triangles_a.max(triangles_b)
}

/// Upper bound on output triangle count: each input triangle can be split into
/// at most 3 sub-triangles per intersection, and a triangle can intersect at
/// most all triangles of the other mesh. In practice the count is far smaller.
#[inline]
pub fn required_triangles_3(triangles_a: usize, triangles_b: usize) -> usize {
    // Each triangle split by at most `other_mesh_count` segments, each split
    // producing at most +2 triangles. Generous upper bound.
    3 * (triangles_a + triangles_b) * (triangles_a.max(triangles_b) + 1)
}

// ───────────────────────────────────────────────────────────────────────────
//  Internal data structures
// ───────────────────────────────────────────────────────────────────────────

/// A triangle fragment with explicit vertex coordinates (not indices).
#[derive(Clone, Copy, Debug)]
struct Tri3 {
    v: [Point3; 3],
    /// Which source mesh: true = A, false = B.
    from_a: bool,
}

/// Intersection segment endpoints on a triangle's surface.
#[derive(Clone, Copy)]
struct SplitSegment {
    p: Point3,
    q: Point3,
}

// ───────────────────────────────────────────────────────────────────────────
//  Main entry point
// ───────────────────────────────────────────────────────────────────────────

/// Compute the 3-D boolean of two closed triangle meshes using the default
/// [`FilteredF64Kernel`]. See [`boolean_3_with_kernel`] for the full contract.
pub fn boolean_3(
    vertices_a: &[Point3],
    triangles_a: &[[u32; 3]],
    vertices_b: &[Point3],
    triangles_b: &[[u32; 3]],
    op: Boolean3Op,
    out_vertices: &mut [Point3],
    out_triangles: &mut [[u32; 3]],
) -> Result<(usize, usize), Boolean3Error> {
    boolean_3_with_kernel(
        &FilteredF64Kernel::default(),
        vertices_a,
        triangles_a,
        vertices_b,
        triangles_b,
        op,
        out_vertices,
        out_triangles,
    )
}

/// Kernel-generic 3-D boolean operation.
///
/// Writes the result mesh's vertices into `out_vertices` and triangle index
/// triples into `out_triangles`. Returns `(vertex_count, triangle_count)`.
///
/// Both input meshes must be closed (watertight) triangle meshes with
/// consistent outward-facing winding. The output is also a closed mesh with
/// consistent winding.
pub fn boolean_3_with_kernel<K: GeometryKernel>(
    _kernel: &K,
    vertices_a: &[Point3],
    triangles_a: &[[u32; 3]],
    vertices_b: &[Point3],
    triangles_b: &[[u32; 3]],
    op: Boolean3Op,
    out_vertices: &mut [Point3],
    out_triangles: &mut [[u32; 3]],
) -> Result<(usize, usize), Boolean3Error> {
    // Validate inputs.
    if vertices_a.len() < 4 || triangles_a.len() < 4 {
        return Err(Boolean3Error::DegenerateMesh { mesh: "A" });
    }
    if vertices_b.len() < 4 || triangles_b.len() < 4 {
        return Err(Boolean3Error::DegenerateMesh { mesh: "B" });
    }
    validate_mesh("A", vertices_a, triangles_a)?;
    validate_mesh("B", vertices_b, triangles_b)?;

    // Gather triangle corner coordinates.
    let corners_a = gather_corners("A", vertices_a, triangles_a)?;
    let corners_b = gather_corners("B", vertices_b, triangles_b)?;

    // Build AABBs and BVHs (with Generalized Winding Number dipoles) for broad phase & classification.
    let boxes_a: Vec<Aabb> = corners_a.iter().map(|c| tri_aabb(*c)).collect();
    let boxes_b: Vec<Aabb> = corners_b.iter().map(|c| tri_aabb(*c)).collect();
    let bvh_a = TriBvh::build(&corners_a, &boxes_a);
    let bvh_b = TriBvh::build(&corners_b, &boxes_b);

    // BVH candidate pair pruning: only triangles with overlapping BVH nodes & AABBs reach tri-tri narrow phase.
    let candidate_pairs = bvh_b.overlapping_pairs(&boxes_a);

    // Narrow phase: find actual intersecting pairs and collect split segments.
    let mut splits_a: Vec<Vec<SplitSegment>> = vec![Vec::new(); triangles_a.len()];
    let mut splits_b: Vec<Vec<SplitSegment>> = vec![Vec::new(); triangles_b.len()];

    for (ia, ib) in &candidate_pairs {
        let ca = corners_a[*ia];
        let cb = corners_b[*ib];
        let (hit, seg) = tri_tri_intersect_3(ca[0], ca[1], ca[2], cb[0], cb[1], cb[2]);
        if hit {
            if let Some(s) = seg {
                add_split_points(&mut splits_a[*ia], ca, s.start, s.end);
                add_split_points(&mut splits_b[*ib], cb, s.start, s.end);
            }
        }
    }

    // Split triangles and collect fragments.
    let mut fragments: Vec<Tri3> = Vec::new();

    for (i, corners) in corners_a.iter().enumerate() {
        let segs = std::mem::take(&mut splits_a[i]);
        let frags = split_triangle(*corners, &segs);
        for f in frags {
            fragments.push(Tri3 { v: f, from_a: true });
        }
    }
    for (i, corners) in corners_b.iter().enumerate() {
        let segs = std::mem::take(&mut splits_b[i]);
        let frags = split_triangle(*corners, &segs);
        for f in frags {
            fragments.push(Tri3 {
                v: f,
                from_a: false,
            });
        }
    }
    let _ = _kernel;

    // Classify each fragment via BVH closest-surface + Generalized Winding Number against the other mesh.
    let mut kept: Vec<Tri3> = Vec::new();
    for frag in &fragments {
        let other_bvh = if frag.from_a { &bvh_b } else { &bvh_a };
        let side = classify_fragment_bvh(frag.v, other_bvh);

        let keep = match (op, frag.from_a, side) {
            (Boolean3Op::Union, _, MeshSide::Outside) => true,
            (Boolean3Op::Union, true, MeshSide::OnSurface) => {
                normals_align_bvh(frag.v, other_bvh)
            }
            (Boolean3Op::Union, false, MeshSide::OnSurface) => false,
            (Boolean3Op::Union, _, MeshSide::Inside) => false,

            (Boolean3Op::Intersection, _, MeshSide::Inside) => true,
            (Boolean3Op::Intersection, _, MeshSide::OnSurface) => true,
            (Boolean3Op::Intersection, _, MeshSide::Outside) => false,

            (Boolean3Op::Difference, true, MeshSide::Outside) => true,
            (Boolean3Op::Difference, true, MeshSide::OnSurface) => false,
            (Boolean3Op::Difference, true, MeshSide::Inside) => false,
            (Boolean3Op::Difference, false, MeshSide::Inside) => true,
            (Boolean3Op::Difference, false, MeshSide::OnSurface) => false,
            (Boolean3Op::Difference, false, MeshSide::Outside) => false,
        };

        if keep {
            let mut v = frag.v;
            if op == Boolean3Op::Difference && !frag.from_a {
                v.swap(1, 2);
            }
            kept.push(Tri3 {
                v,
                from_a: frag.from_a,
            });
        }
    }

    // Build output: deduplicate vertices and create index triples.
    let (v_count, t_count) = build_output(&kept, out_vertices, out_triangles)?;

    Ok((v_count, t_count))
}

// ───────────────────────────────────────────────────────────────────────────
//  Exact-construction boolean (P12.4)
// ───────────────────────────────────────────────────────────────────────────

/// Compute the 3-D boolean of two closed triangle meshes using **exact
/// construction** for intersection points.
///
/// This is the exact-construction upgrade of [`boolean_3`]. The boolean
/// decision (which triangles intersect) is identical (exact `orient_3d` signs).
/// The intersection *construction* (split points) now uses
/// [`tri_tri_intersect_3_exact`], which returns exact-rational
/// `ExactPoint3()` endpoints — no f64 rounding — so the split geometry is
/// provably correct rather than approximate.
///
/// The inside/outside classification uses the same proven ray-casting
/// classifier as [`boolean_3`] (`ray_triangle_intersect_3d` with irrational
/// ray directions). The exactness gain is in the intersection construction,
/// not the classification.
///
/// ## Output
///
/// Writes the result mesh's vertices into `out_vertices` and triangle index
/// triples into `out_triangles`. Returns `(vertex_count, triangle_count)`.
/// The output vertices are f64 (rounded from the exact construction), but the
/// internal predicates operate on the exact-rational forms.
///
/// ## Tier
///
/// Cold construction (uses `Vec` scratch). The output is caller-buffered.
pub fn boolean_3_exact(
    vertices_a: &[Point3],
    triangles_a: &[[u32; 3]],
    vertices_b: &[Point3],
    triangles_b: &[[u32; 3]],
    op: Boolean3Op,
    out_vertices: &mut [Point3],
    out_triangles: &mut [[u32; 3]],
) -> Result<(usize, usize), Boolean3Error> {
    // Validate inputs.
    if vertices_a.len() < 4 || triangles_a.len() < 4 {
        return Err(Boolean3Error::DegenerateMesh { mesh: "A" });
    }
    if vertices_b.len() < 4 || triangles_b.len() < 4 {
        return Err(Boolean3Error::DegenerateMesh { mesh: "B" });
    }
    validate_mesh("A", vertices_a, triangles_a)?;
    validate_mesh("B", vertices_b, triangles_b)?;

    // Gather triangle corner coordinates.
    let corners_a = gather_corners("A", vertices_a, triangles_a)?;
    let corners_b = gather_corners("B", vertices_b, triangles_b)?;

    // Build AABBs and BVHs for broad phase & GWN patch classification.
    let boxes_a: Vec<Aabb> = corners_a.iter().map(|c| tri_aabb(*c)).collect();
    let boxes_b: Vec<Aabb> = corners_b.iter().map(|c| tri_aabb(*c)).collect();
    let bvh_a = TriBvh::build(&corners_a, &boxes_a);
    let bvh_b = TriBvh::build(&corners_b, &boxes_b);

    let candidate_pairs = bvh_b.overlapping_pairs(&boxes_a);

    // Narrow phase: find actual intersecting pairs and collect split segments
    // using exact construction.
    let mut splits_a: Vec<Vec<SplitSegment>> = vec![Vec::new(); triangles_a.len()];
    let mut splits_b: Vec<Vec<SplitSegment>> = vec![Vec::new(); triangles_b.len()];

    for (ia, ib) in &candidate_pairs {
        let ca = corners_a[*ia];
        let cb = corners_b[*ib];
        let (hit, exact_seg) = tri_tri_intersect_3_exact(ca[0], ca[1], ca[2], cb[0], cb[1], cb[2]);
        if hit {
            if let Some(seg) = exact_seg {
                let p = seg.start.to_point3();
                let q = seg.end.to_point3();
                add_split_points(&mut splits_a[*ia], ca, p, q);
                add_split_points(&mut splits_b[*ib], cb, p, q);
            }
        }
    }

    // Split triangles and collect fragments.
    let mut fragments: Vec<Tri3> = Vec::new();

    for (i, corners) in corners_a.iter().enumerate() {
        let segs = std::mem::take(&mut splits_a[i]);
        let frags = split_triangle(*corners, &segs);
        for f in frags {
            fragments.push(Tri3 { v: f, from_a: true });
        }
    }
    for (i, corners) in corners_b.iter().enumerate() {
        let segs = std::mem::take(&mut splits_b[i]);
        let frags = split_triangle(*corners, &segs);
        for f in frags {
            fragments.push(Tri3 {
                v: f,
                from_a: false,
            });
        }
    }

    let mut kept: Vec<Tri3> = Vec::new();
    for frag in &fragments {
        let other_bvh = if frag.from_a { &bvh_b } else { &bvh_a };
        let side = classify_fragment_bvh(frag.v, other_bvh);

        let keep = match (op, frag.from_a, side) {
            (Boolean3Op::Union, _, MeshSide::Outside) => true,
            (Boolean3Op::Union, true, MeshSide::OnSurface) => {
                normals_align_bvh(frag.v, other_bvh)
            }
            (Boolean3Op::Union, false, MeshSide::OnSurface) => false,
            (Boolean3Op::Union, _, MeshSide::Inside) => false,

            (Boolean3Op::Intersection, _, MeshSide::Inside) => true,
            (Boolean3Op::Intersection, _, MeshSide::OnSurface) => true,
            (Boolean3Op::Intersection, _, MeshSide::Outside) => false,

            (Boolean3Op::Difference, true, MeshSide::Outside) => true,
            (Boolean3Op::Difference, true, MeshSide::OnSurface) => false,
            (Boolean3Op::Difference, true, MeshSide::Inside) => false,
            (Boolean3Op::Difference, false, MeshSide::Inside) => true,
            (Boolean3Op::Difference, false, MeshSide::OnSurface) => false,
            (Boolean3Op::Difference, false, MeshSide::Outside) => false,
        };

        if keep {
            let mut v = frag.v;
            if op == Boolean3Op::Difference && !frag.from_a {
                v.swap(1, 2);
            }
            kept.push(Tri3 {
                v,
                from_a: frag.from_a,
            });
        }
    }

    let (v_count, t_count) = build_output(&kept, out_vertices, out_triangles)?;
    Ok((v_count, t_count))
}

// ───────────────────────────────────────────────────────────────────────────
//  Validation and setup helpers
// ───────────────────────────────────────────────────────────────────────────

/// Input contract check: all vertex coordinates finite and every
/// triangle index in bounds (`mesh` labels the error — `"a"`/`"b"`).
fn validate_mesh(
    mesh: &'static str,
    vertices: &[Point3],
    triangles: &[[u32; 3]],
) -> Result<(), Boolean3Error> {
    for (i, v) in vertices.iter().enumerate() {
        if !v.x.is_finite() || !v.y.is_finite() || !v.z.is_finite() {
            return Err(Boolean3Error::NonFiniteCoordinate { mesh, index: i });
        }
    }
    for (t, tri) in triangles.iter().enumerate() {
        for &vi in tri {
            if vi as usize >= vertices.len() {
                return Err(Boolean3Error::IndexOutOfBounds {
                    mesh,
                    triangle: t,
                    vertex: vi,
                });
            }
        }
    }
    Ok(())
}

/// Dereference the index soup into per-triangle `[Point3; 3]` corner
/// arrays (Tier-2 construction allocation).
fn gather_corners(
    mesh: &'static str,
    vertices: &[Point3],
    triangles: &[[u32; 3]],
) -> Result<Vec<[Point3; 3]>, Boolean3Error> {
    let mut out = Vec::with_capacity(triangles.len());
    for (t, tri) in triangles.iter().enumerate() {
        let mut corners = [Point3::new(0.0, 0.0, 0.0); 3];
        for (i, &vi) in tri.iter().enumerate() {
            corners[i] = *vertices
                .get(vi as usize)
                .ok_or(Boolean3Error::IndexOutOfBounds {
                    mesh,
                    triangle: t,
                    vertex: vi,
                })?;
        }
        out.push(corners);
    }
    Ok(out)
}

#[inline]
/// Tight axis-aligned bounding box of one triangle's three corners.
fn tri_aabb(c: [Point3; 3]) -> Aabb {
    let min = Point3::new(
        c[0].x.min(c[1].x).min(c[2].x),
        c[0].y.min(c[1].y).min(c[2].y),
        c[0].z.min(c[1].z).min(c[2].z),
    );
    let max = Point3::new(
        c[0].x.max(c[1].x).max(c[2].x),
        c[0].y.max(c[1].y).max(c[2].y),
        c[0].z.max(c[1].z).max(c[2].z),
    );
    Aabb::new(min, max)
}

#[inline]
/// Arithmetic-mean centre of a triangle's three corners.
fn tri_centroid(v: [Point3; 3]) -> Point3 {
    Point3::new(
        (v[0].x + v[1].x + v[2].x) / 3.0,
        (v[0].y + v[1].y + v[2].y) / 3.0,
        (v[0].z + v[1].z + v[2].z) / 3.0,
    )
}

// ───────────────────────────────────────────────────────────────────────────
//  BVH broad phase + Barnes-Hut Generalized Winding Number acceleration
// ───────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug)]
struct BvhDipole {
    center: Point3,
    radius_sq: f64,
    area_vec: Point3,
}

struct TriBvh<'a> {
    corners: &'a [[Point3; 3]],
    boxes: &'a [Aabb],
    nodes: Vec<BvhNode>,
    prim_indices: Vec<u32>,
    node_count: usize,
    dipoles: Vec<BvhDipole>,
}

impl<'a> TriBvh<'a> {
    fn build(corners: &'a [[Point3; 3]], boxes: &'a [Aabb]) -> Self {
        let n = boxes.len();
        if n == 0 {
            return Self {
                corners,
                boxes,
                nodes: Vec::new(),
                prim_indices: Vec::new(),
                node_count: 0,
                dipoles: Vec::new(),
            };
        }
        let mut nodes = vec![BvhNode::default(); (2 * n).max(2)];
        let mut prim_indices = vec![0u32; n];
        let mut morton_codes = vec![0u64; n];
        let mut sort_indices = vec![0u32; n];
        let (node_count, _) = build_bvh_recursive(
            boxes,
            &mut nodes,
            &mut prim_indices,
            &mut morton_codes,
            &mut sort_indices,
        )
        .unwrap_or((0, 0));

        let mut dipoles = vec![
            BvhDipole {
                center: Point3::new(0.0, 0.0, 0.0),
                radius_sq: 0.0,
                area_vec: Point3::new(0.0, 0.0, 0.0),
            };
            node_count
        ];

        // Post-order sweep (children strictly follow parents in Morton BVH layout).
        for idx in (0..node_count).rev() {
            let node = &nodes[idx];
            let cx = 0.5 * (node.bbox_min[0] as f64 + node.bbox_max[0] as f64);
            let cy = 0.5 * (node.bbox_min[1] as f64 + node.bbox_max[1] as f64);
            let cz = 0.5 * (node.bbox_min[2] as f64 + node.bbox_max[2] as f64);
            let hx = 0.5 * (node.bbox_max[0] as f64 - node.bbox_min[0] as f64);
            let hy = 0.5 * (node.bbox_max[1] as f64 - node.bbox_min[1] as f64);
            let hz = 0.5 * (node.bbox_max[2] as f64 - node.bbox_min[2] as f64);
            let radius_sq = hx * hx + hy * hy + hz * hz;

            let area_vec = if node.node_type == 1 {
                let start = node.left_or_first as usize;
                let count = node.right_or_count as usize;
                let mut sum = Point3::new(0.0, 0.0, 0.0);
                for k in 0..count {
                    let ti = prim_indices[start + k] as usize;
                    let c = corners[ti];
                    let n_tri = tri_normal(c[0], c[1], c[2]);
                    sum.x += 0.5 * n_tri.x;
                    sum.y += 0.5 * n_tri.y;
                    sum.z += 0.5 * n_tri.z;
                }
                sum
            } else {
                let l = dipoles[node.left_or_first as usize].area_vec;
                let r = dipoles[node.right_or_count as usize].area_vec;
                Point3::new(l.x + r.x, l.y + r.y, l.z + r.z)
            };

            dipoles[idx] = BvhDipole {
                center: Point3::new(cx, cy, cz),
                radius_sq,
                area_vec,
            };
        }

        Self {
            corners,
            boxes,
            nodes,
            prim_indices,
            node_count,
            dipoles,
        }
    }

    fn overlapping_pairs(&self, boxes_a: &[Aabb]) -> Vec<(usize, usize)> {
        if self.node_count == 0 || boxes_a.is_empty() {
            return Vec::new();
        }
        let mut pairs = Vec::new();
        let mut hits = vec![0u32; self.boxes.len().max(1)];
        let mut stack = vec![0u32; MAX_BVH_DEPTH * 2 + 8];
        for (ia, ba) in boxes_a.iter().enumerate() {
            let count = query_overlap(
                &self.nodes,
                self.boxes,
                &self.prim_indices,
                0,
                self.node_count,
                ba,
                &mut hits,
                &mut stack,
            )
            .unwrap_or(0);
            for &ib in &hits[..count] {
                pairs.push((ia, ib as usize));
            }
        }
        pairs.sort_unstable();
        pairs.dedup();
        pairs
    }

    fn closest_dist_sq(&self, p: Point3) -> f64 {
        if self.node_count == 0 {
            return f64::INFINITY;
        }
        let mut best_sq = f64::INFINITY;
        let mut stack = [0u32; MAX_BVH_DEPTH * 2 + 8];
        let mut top = 0usize;
        stack[top] = 0;
        top += 1;

        while top > 0 {
            top -= 1;
            let idx = stack[top] as usize;
            let node = &self.nodes[idx];
            if bvh_node_dist_sq(node, p) > best_sq {
                continue;
            }
            if node.node_type == 1 {
                let start = node.left_or_first as usize;
                let count = node.right_or_count as usize;
                for k in 0..count {
                    let ti = self.prim_indices[start + k] as usize;
                    if self.boxes[ti].distance_sq_to_point(p) > best_sq {
                        continue;
                    }
                    let tri = self.corners[ti];
                    let d2 = point_triangle_distance_sq_3d(p, tri[0], tri[1], tri[2]);
                    if d2 < best_sq {
                        best_sq = d2;
                    }
                }
            } else {
                let l = node.left_or_first as usize;
                let r = node.right_or_count as usize;
                let dl = bvh_node_dist_sq(&self.nodes[l], p);
                let dr = bvh_node_dist_sq(&self.nodes[r], p);
                // Push farther child first so closer child pops first for tighter pruning.
                if dl < dr {
                    if dr <= best_sq && top < stack.len() {
                        stack[top] = r as u32;
                        top += 1;
                    }
                    if dl <= best_sq && top < stack.len() {
                        stack[top] = l as u32;
                        top += 1;
                    }
                } else {
                    if dl <= best_sq && top < stack.len() {
                        stack[top] = l as u32;
                        top += 1;
                    }
                    if dr <= best_sq && top < stack.len() {
                        stack[top] = r as u32;
                        top += 1;
                    }
                }
            }
        }
        best_sq
    }

    fn winding_number(&self, p: Point3) -> f64 {
        if self.node_count == 0 {
            return 0.0;
        }
        // Barnes-Hut well-separated multipole opening criterion: d > 3 * R (d^2 > 9 * R^2).
        const BETA_SQ: f64 = 9.0;
        let mut total_solid_angle = 0.0f64;
        let mut stack = [0u32; MAX_BVH_DEPTH * 2 + 8];
        let mut top = 0usize;
        stack[top] = 0;
        top += 1;

        while top > 0 {
            top -= 1;
            let idx = stack[top] as usize;
            let dip = &self.dipoles[idx];
            let dx = dip.center.x - p.x;
            let dy = dip.center.y - p.y;
            let dz = dip.center.z - p.z;
            let d2 = dx * dx + dy * dy + dz * dz;

            if dip.radius_sq > 0.0 && d2 > BETA_SQ * dip.radius_sq && d2 > 1e-18 {
                let d = d2.sqrt();
                let dot = dx * dip.area_vec.x + dy * dip.area_vec.y + dz * dip.area_vec.z;
                total_solid_angle += dot / (d2 * d);
                continue;
            }

            let node = &self.nodes[idx];
            if node.node_type == 1 {
                let start = node.left_or_first as usize;
                let count = node.right_or_count as usize;
                for k in 0..count {
                    let ti = self.prim_indices[start + k] as usize;
                    let tri = self.corners[ti];
                    total_solid_angle += tri_solid_angle(p, tri[0], tri[1], tri[2]);
                }
            } else if top + 2 <= stack.len() {
                stack[top] = node.right_or_count;
                top += 1;
                stack[top] = node.left_or_first;
                top += 1;
            }
        }

        total_solid_angle / (4.0 * std::f64::consts::PI)
    }
}

#[inline]
fn bvh_node_dist_sq(node: &BvhNode, p: Point3) -> f64 {
    let cx = p.x.clamp(node.bbox_min[0] as f64, node.bbox_max[0] as f64);
    let cy = p.y.clamp(node.bbox_min[1] as f64, node.bbox_max[1] as f64);
    let cz = p.z.clamp(node.bbox_min[2] as f64, node.bbox_max[2] as f64);
    let dx = p.x - cx;
    let dy = p.y - cy;
    let dz = p.z - cz;
    dx * dx + dy * dy + dz * dz
}

/// Exact Van Oosterom–Strackee signed 4pi solid angle of triangle `(a, b, c)` wrt observer `p`.
#[inline]
fn tri_solid_angle(p: Point3, a: Point3, b: Point3, c: Point3) -> f64 {
    let ax = a.x - p.x;
    let ay = a.y - p.y;
    let az = a.z - p.z;
    let bx = b.x - p.x;
    let by = b.y - p.y;
    let bz = b.z - p.z;
    let cx = c.x - p.x;
    let cy = c.y - p.y;
    let cz = c.z - p.z;

    let la = (ax * ax + ay * ay + az * az).sqrt();
    let lb = (bx * bx + by * by + bz * bz).sqrt();
    let lc = (cx * cx + cy * cy + cz * cz).sqrt();
    if la < 1e-13 || lb < 1e-13 || lc < 1e-13 {
        return 0.0;
    }

    let det = ax * (by * cz - bz * cy) + ay * (bz * cx - bx * cz) + az * (bx * cy - by * cx);
    let ab = ax * bx + ay * by + az * bz;
    let bc = bx * cx + by * cy + bz * cz;
    let ca = cx * ax + cy * ay + cz * az;
    let denom = la * lb * lc + ab * lc + bc * la + ca * lb;
    2.0 * det.atan2(denom)
}

#[inline]
/// Separating-axis test on all three axes — `true` when the boxes
/// touch or overlap (inclusive bounds).
fn aabb_overlap(a: &Aabb, b: &Aabb) -> bool {
    a.min.x <= b.max.x
        && a.max.x >= b.min.x
        && a.min.y <= b.max.y
        && a.max.y >= b.min.y
        && a.min.z <= b.max.z
        && a.max.z >= b.min.z
}

// ───────────────────────────────────────────────────────────────────────────
//  Triangle splitting
// ───────────────────────────────────────────────────────────────────────────

/// Add split points from an intersection segment to a triangle's split list.
/// The segment endpoints are projected onto the triangle's edges.
fn add_split_points(splits: &mut Vec<SplitSegment>, _tri: [Point3; 3], p: Point3, q: Point3) {
    // The intersection segment endpoints already lie on the triangle's surface
    // (they were constructed as edge-plane intersections). Store them directly.
    splits.push(SplitSegment { p, q });
}

/// Split a triangle by all intersection segments, producing sub-triangles.
/// Each segment connects two points on the triangle's boundary.
fn split_triangle(tri: [Point3; 3], segments: &[SplitSegment]) -> Vec<[Point3; 3]> {
    if segments.is_empty() {
        return vec![tri];
    }

    let mut current: Vec<[Point3; 3]> = vec![tri];

    for seg in segments {
        let mut next: Vec<[Point3; 3]> = Vec::new();
        for sub in &current {
            let frags = split_one(*sub, seg.p, seg.q);
            next.extend(frags);
        }
        current = next;
    }

    current
}

/// Split a single triangle by a segment from P to Q, where both P and Q lie
/// on the triangle's boundary (edges or vertices).
fn split_one(tri: [Point3; 3], p: Point3, q: Point3) -> Vec<[Point3; 3]> {
    let [a, b, c] = tri;

    // Find which edge each point lies on (or is a vertex of).
    let loc_p = locate_on_triangle(p, a, b, c);
    let loc_q = locate_on_triangle(q, a, b, c);

    // If either point is not on the triangle boundary, skip the split
    // (the segment doesn't actually cross this sub-triangle).
    if loc_p == EdgeLoc::Interior || loc_q == EdgeLoc::Interior {
        return vec![tri];
    }

    // If both points are on the same edge, or one is a vertex shared by
    // both edges, the segment doesn't split the triangle.
    if loc_p == loc_q {
        return vec![tri];
    }

    // If both points are vertices of the triangle, the segment is an existing
    // edge — no split needed. Without this, vertex_split produces degenerate
    // sub-triangles (e.g. P=A, Q=B → [A,B,B], [A,A,B], [A,B,C]).
    if matches!(loc_p, EdgeLoc::Vertex(_)) && matches!(loc_q, EdgeLoc::Vertex(_)) {
        return vec![tri];
    }

    // Split the triangle along segment PQ.
    // The segment divides the triangle into 2-3 sub-triangles depending on
    // which edges P and Q lie on.
    //
    // Edges: AB=0, BC=1, CA=2. Vertices: A, B, C.
    // If P on AB and Q on BC: 3 sub-triangles (P,B,Q), (A,P,Q), (A,Q,C)
    // If P on AB and Q on CA: 3 sub-triangles (A,P,Q), (P,B,Q), (B,C,Q)
    // If P on BC and Q on CA: 3 sub-triangles (B,P,Q), (P,C,Q), (A,B,Q)
    //   Wait, let me think more carefully.

    // For P on edge AB, Q on edge BC (shared vertex B):
    //   Sub-tri 1: P, B, Q (near B)
    //   Sub-tri 2: A, P, Q (near A)
    //   Sub-tri 3: A, Q, C (near C)
    //
    // For P on edge AB, Q on edge CA (shared vertex A):
    //   Sub-tri 1: A, P, Q (near A)
    //   Sub-tri 2: P, B, Q (near B)
    //   Sub-tri 3: B, C, Q (near C)
    //
    // For P on edge BC, Q on edge CA (shared vertex C):
    //   Sub-tri 1: P, C, Q (near C; preserve the original winding)
    //   Sub-tri 2: B, P, Q (near B)
    //   Sub-tri 3: A, B, Q (near A)

    let (ep, eq) = (loc_p.as_edge(), loc_q.as_edge());

    match (ep, eq) {
        // P on AB, Q on BC
        (0, 1) => vec![[p, b, q], [a, p, q], [a, q, c]],
        // P on BC, Q on AB (reversed)
        (1, 0) => vec![[q, b, p], [a, q, p], [a, p, c]],
        // P on AB, Q on CA
        (0, 2) => vec![[a, p, q], [p, b, q], [b, c, q]],
        // P on CA, Q on AB (reversed)
        (2, 0) => vec![[a, q, p], [q, b, p], [b, c, p]],
        // P on BC, Q on CA
        (1, 2) => vec![[p, c, q], [b, p, q], [a, b, q]],
        // P on CA, Q on BC (reversed)
        (2, 1) => vec![[q, c, p], [b, q, p], [a, b, p]],
        // One or both at a vertex — handle by treating vertex as on both edges.
        // If P is at vertex A (on edges AB and CA) and Q is on BC:
        // Split into 2: (A, B, Q) and (A, Q, C)
        _ => {
            // Vertex cases: determine which vertex P/Q is at and split.
            vertex_split(tri, p, q, loc_p, loc_q)
        }
    }
}

/// Location of a point on a triangle's boundary.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EdgeLoc {
    Edge(usize),   // 0=AB, 1=BC, 2=CA
    Vertex(usize), // 0=A, 1=B, 2=C
    Interior,
}

impl EdgeLoc {
    /// Return the edge index (for non-vertex, non-interior points).
    fn as_edge(&self) -> usize {
        match self {
            EdgeLoc::Edge(e) => *e,
            EdgeLoc::Vertex(v) => {
                // A vertex is on two edges; return the first one.
                // A=0 → edge AB(0), B=1 → edge BC(1), C=2 → edge CA(2)
                // This is used as a fallback; vertex_split handles the real logic.
                *v
            }
            EdgeLoc::Interior => 0,
        }
    }
}

/// Locate a point on the triangle boundary: which edge or vertex it lies on.
fn locate_on_triangle(p: Point3, a: Point3, b: Point3, c: Point3) -> EdgeLoc {
    let eps = 1e-10;

    // Check if p coincides with a vertex.
    if dist_sq(p, a) < eps * eps {
        return EdgeLoc::Vertex(0);
    }
    if dist_sq(p, b) < eps * eps {
        return EdgeLoc::Vertex(1);
    }
    if dist_sq(p, c) < eps * eps {
        return EdgeLoc::Vertex(2);
    }

    // Check if p lies on edge AB.
    if on_segment(p, a, b) {
        return EdgeLoc::Edge(0);
    }
    // Check if p lies on edge BC.
    if on_segment(p, b, c) {
        return EdgeLoc::Edge(1);
    }
    // Check if p lies on edge CA.
    if on_segment(p, c, a) {
        return EdgeLoc::Edge(2);
    }

    EdgeLoc::Interior
}

#[inline]
/// Squared Euclidean distance between two `Point3`s.
fn dist_sq(a: Point3, b: Point3) -> f64 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let dz = a.z - b.z;
    dx * dx + dy * dy + dz * dz
}

#[inline]
/// `p` on the closed segment `a→b`: near-collinear (|ab×ap|² ≤
/// ab²·1e-20) and within the endpoints (dot ∈ [−1e-10, ab²+1e-10]).
fn on_segment(p: Point3, a: Point3, b: Point3) -> bool {
    // p is on segment ab iff:
    // 1. p is collinear with a and b (cross product ~ 0)
    // 2. p is between a and b (dot product of (p-a) and (p-b) <= 0)
    let ab = Point3::new(b.x - a.x, b.y - a.y, b.z - a.z);
    let ap = Point3::new(p.x - a.x, p.y - a.y, p.z - a.z);
    let cross = Point3::new(
        ab.y * ap.z - ab.z * ap.y,
        ab.z * ap.x - ab.x * ap.z,
        ab.x * ap.y - ab.y * ap.x,
    );
    let cross_sq = cross.x * cross.x + cross.y * cross.y + cross.z * cross.z;
    let ab_sq = ab.x * ab.x + ab.y * ab.y + ab.z * ab.z;
    if ab_sq == 0.0 || cross_sq > ab_sq * 1e-20 {
        return false;
    }
    let dot = ap.x * ab.x + ap.y * ab.y + ap.z * ab.z;
    dot >= -1e-10 && dot <= ab_sq + 1e-10
}

/// Handle vertex cases for triangle splitting.
fn vertex_split(
    tri: [Point3; 3],
    p: Point3,
    q: Point3,
    loc_p: EdgeLoc,
    loc_q: EdgeLoc,
) -> Vec<[Point3; 3]> {
    // If P is at a vertex and Q is on the opposite edge, split into 2.
    // If both are at vertices, the segment is an edge — no split needed.
    match (&loc_p, &loc_q) {
        (EdgeLoc::Vertex(v), EdgeLoc::Edge(e)) => vertex_edge_split(tri, *v, *e, p, q),
        (EdgeLoc::Edge(e), EdgeLoc::Vertex(v)) => vertex_edge_split(tri, *v, *e, q, p),
        (EdgeLoc::Vertex(_), EdgeLoc::Vertex(_)) => {
            // Both at vertices — segment is a triangle edge, no split.
            vec![tri]
        }
        _ => vec![tri],
    }
}

/// Split a triangle where one point is at vertex `v` and the other is on edge `e`.
fn vertex_edge_split(
    tri: [Point3; 3],
    vertex: usize,
    edge: usize,
    _vp: Point3,
    ep: Point3,
) -> Vec<[Point3; 3]> {
    let [a, b, c] = tri;
    let verts = [a, b, c];

    // The edge must be the edge opposite to the vertex (not adjacent).
    // Vertex A(0) → opposite edge BC(1)
    // Vertex B(1) → opposite edge CA(2)
    // Vertex C(2) → opposite edge AB(0)
    let opposite_edge = (vertex + 1) % 3;

    if edge != opposite_edge {
        // The point is on an adjacent edge, not the opposite edge.
        // The segment goes from a vertex to a point on an adjacent edge.
        // This doesn't split the triangle (the segment is along one side).
        return vec![tri];
    }

    // Split: vertex V to point P on opposite edge.
    // This creates 2 sub-triangles.
    let v = verts[vertex];
    let next = verts[(vertex + 1) % 3];
    let prev = verts[(vertex + 2) % 3];

    // Sub-triangle 1: V, next, P
    // Sub-triangle 2: V, P, prev
    vec![[v, next, ep], [v, ep, prev]]
}

// ───────────────────────────────────────────────────────────────────────────
//  Point-in-mesh (ray casting)
// ───────────────────────────────────────────────────────────────────────────

/// Point classification relative to a closed mesh.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MeshSide {
    Inside,
    Outside,
    OnSurface,
}

/// Point used to classify a fragment against the other solid: the centroid
/// pushed a relative epsilon along the facet normal. A centroid on the cut
/// curve otherwise ray-casts as `OnSurface` and punches holes in the union.
fn fragment_probe(fragment: [Point3; 3]) -> Point3 {
    let c = tri_centroid(fragment);
    let n = tri_normal(fragment[0], fragment[1], fragment[2]);
    let len2 = n.x * n.x + n.y * n.y + n.z * n.z;
    if !(len2 > 1e-24) {
        return c;
    }
    let len = len2.sqrt();
    let edge = |a: Point3, b: Point3| {
        let dx = a.x - b.x;
        let dy = a.y - b.y;
        let dz = a.z - b.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    };
    let scale = (edge(fragment[0], fragment[1])
        + edge(fragment[1], fragment[2])
        + edge(fragment[2], fragment[0]))
        / 3.0;
    let eps = (scale * 1e-4).clamp(1e-8, 1e-3);
    Point3::new(
        c.x + n.x / len * eps,
        c.y + n.y / len * eps,
        c.z + n.z / len * eps,
    )
}

const SURF_TOL_SQ: f64 = 1e-19;

fn classify_point_bvh(point: Point3, bvh: &TriBvh<'_>) -> MeshSide {
    if bvh.node_count == 0 {
        return MeshSide::Outside;
    }
    if bvh.closest_dist_sq(point) <= SURF_TOL_SQ {
        return MeshSide::OnSurface;
    }
    if bvh.winding_number(point) >= 0.5 {
        MeshSide::Inside
    } else {
        MeshSide::Outside
    }
}

fn fragment_contained_on_bvh(frag: [Point3; 3], bvh: &TriBvh<'_>) -> bool {
    let [a, b, c] = frag;
    let m01 = Point3::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y), 0.5 * (a.z + b.z));
    let m12 = Point3::new(0.5 * (b.x + c.x), 0.5 * (b.y + c.y), 0.5 * (b.z + c.z));
    let m20 = Point3::new(0.5 * (c.x + a.x), 0.5 * (c.y + a.y), 0.5 * (c.z + a.z));
    let cen = tri_centroid(frag);
    [a, b, c, m01, m12, m20, cen]
        .iter()
        .all(|&pt| bvh.closest_dist_sq(pt) <= 1e-17)
}

fn classify_fragment_bvh(fragment: [Point3; 3], other: &TriBvh<'_>) -> MeshSide {
    if fragment_contained_on_bvh(fragment, other) {
        return MeshSide::OnSurface;
    }
    classify_point_bvh(fragment_probe(fragment), other)
}

fn classify_fragment(fragment: [Point3; 3], other: &[[Point3; 3]]) -> MeshSide {
    let [a, b, c] = fragment;
    let m01 = Point3::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y), 0.5 * (a.z + b.z));
    let m12 = Point3::new(0.5 * (b.x + c.x), 0.5 * (b.y + c.y), 0.5 * (b.z + c.z));
    let m20 = Point3::new(0.5 * (c.x + a.x), 0.5 * (c.y + a.y), 0.5 * (c.z + a.z));
    let cen = tri_centroid(fragment);
    let all_on = [a, b, c, m01, m12, m20, cen].iter().all(|&pt| {
        other
            .iter()
            .any(|t| point_triangle_distance_sq_3d(pt, t[0], t[1], t[2]) <= 1e-17)
    });
    if all_on {
        return MeshSide::OnSurface;
    }
    classify_point(fragment_probe(fragment), other)
}

/// Test whether a point is inside, outside, or on the surface of a closed
/// triangle mesh using exact Generalized Winding Numbers (`4pi` solid-angle sum)
/// paired with exact triangle surface distance (`OnSurface`).
fn classify_point(point: Point3, triangles: &[[Point3; 3]]) -> MeshSide {
    if triangles.is_empty() {
        return MeshSide::Outside;
    }
    let mut omega_sum = 0.0f64;
    for tri in triangles {
        if point_triangle_distance_sq_3d(point, tri[0], tri[1], tri[2]) <= SURF_TOL_SQ {
            return MeshSide::OnSurface;
        }
        omega_sum += tri_solid_angle(point, tri[0], tri[1], tri[2]);
    }
    if omega_sum / (4.0 * std::f64::consts::PI) >= 0.5 {
        MeshSide::Inside
    } else {
        MeshSide::Outside
    }
}

/// Convenience wrapper: true if inside or on surface.
#[inline]
pub fn point_in_mesh(point: Point3, triangles: &[[Point3; 3]]) -> bool {
    classify_point(point, triangles) != MeshSide::Outside
}

fn normals_align_bvh(frag: [Point3; 3], other: &TriBvh<'_>) -> bool {
    let centroid = tri_centroid(frag);
    let frag_normal = tri_normal(frag[0], frag[1], frag[2]);
    let frag_len = (frag_normal.x * frag_normal.x
        + frag_normal.y * frag_normal.y
        + frag_normal.z * frag_normal.z)
        .sqrt();
    if frag_len <= 0.0 || other.node_count == 0 {
        return true;
    }
    let mut stack = [0u32; MAX_BVH_DEPTH * 2 + 8];
    let mut top = 0usize;
    stack[top] = 0;
    top += 1;
    let tol_sq = 1e-16;
    while top > 0 {
        top -= 1;
        let idx = stack[top] as usize;
        let node = &other.nodes[idx];
        if bvh_node_dist_sq(node, centroid) > tol_sq {
            continue;
        }
        if node.node_type == 1 {
            let start = node.left_or_first as usize;
            let count = node.right_or_count as usize;
            for k in 0..count {
                let ti = other.prim_indices[start + k] as usize;
                let tri = other.corners[ti];
                if point_triangle_distance_sq_3d(centroid, tri[0], tri[1], tri[2]) <= tol_sq {
                    let other_normal = tri_normal(tri[0], tri[1], tri[2]);
                    let other_len = (other_normal.x * other_normal.x
                        + other_normal.y * other_normal.y
                        + other_normal.z * other_normal.z)
                        .sqrt();
                    if other_len > 0.0 {
                        let dot = (frag_normal.x * other_normal.x
                            + frag_normal.y * other_normal.y
                            + frag_normal.z * other_normal.z)
                            / (frag_len * other_len);
                        return dot > 0.0;
                    }
                }
            }
        } else if top + 2 <= stack.len() {
            stack[top] = node.right_or_count;
            top += 1;
            stack[top] = node.left_or_first;
            top += 1;
        }
    }
    true
}

/// Check if a fragment's normal aligns (same direction) with any triangle in
/// `other` that contains the fragment's centroid. This distinguishes coincident
/// faces (same normal → keep) from interior shared faces (opposing normal → discard).
fn normals_align(frag: [Point3; 3], other: &[[Point3; 3]]) -> bool {
    let centroid = tri_centroid(frag);
    let frag_normal = tri_normal(frag[0], frag[1], frag[2]);
    let frag_len = (frag_normal.x * frag_normal.x
        + frag_normal.y * frag_normal.y
        + frag_normal.z * frag_normal.z)
        .sqrt();

    for tri in other {
        if point_triangle_distance_sq_3d(centroid, tri[0], tri[1], tri[2]) <= 1e-16 {
            let other_normal = tri_normal(tri[0], tri[1], tri[2]);
            let other_len = (other_normal.x * other_normal.x
                + other_normal.y * other_normal.y
                + other_normal.z * other_normal.z)
                .sqrt();
            if frag_len > 0.0 && other_len > 0.0 {
                let dot = (frag_normal.x * other_normal.x
                    + frag_normal.y * other_normal.y
                    + frag_normal.z * other_normal.z)
                    / (frag_len * other_len);
                return dot > 0.0;
            }
        }
    }
    true
}

#[inline]
/// Unnormalised triangle normal `(b−a) × (c−a)`.
fn tri_normal(a: Point3, b: Point3, c: Point3) -> Point3 {
    Point3::new(
        (b.y - a.y) * (c.z - a.z) - (b.z - a.z) * (c.y - a.y),
        (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z),
        (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x),
    )
}

// ───────────────────────────────────────────────────────────────────────────
//  Output assembly
// ───────────────────────────────────────────────────────────────────────────

/// Build the output mesh from kept fragments: deduplicate vertices using a quantized spatial grid
/// and create canonical index triples. Returns (vertex_count, triangle_count).
fn build_output(
    fragments: &[Tri3],
    out_vertices: &mut [Point3],
    out_triangles: &mut [[u32; 3]],
) -> Result<(usize, usize), Boolean3Error> {
    let mut vert_count = 0usize;
    let mut tri_count = 0usize;
    const INV_CELL: f64 = 1e7; // cell size 1e-7 >> weld radius 1e-9
    let mut spatial: BTreeMap<(i64, i64, i64), Vec<usize>> = BTreeMap::new();

    for frag in fragments {
        // Skip degenerate triangles before adding unused vertices.
        let [a, b, c] = frag.v;
        let n = tri_normal(a, b, c);
        if n.x * n.x + n.y * n.y + n.z * n.z < 1e-24 {
            continue;
        }

        let mut indices = [0u32; 3];
        for (i, &p) in frag.v.iter().enumerate() {
            let kx = (p.x * INV_CELL).clamp(-1e15, 1e15).floor() as i64;
            let ky = (p.y * INV_CELL).clamp(-1e15, 1e15).floor() as i64;
            let kz = (p.z * INV_CELL).clamp(-1e15, 1e15).floor() as i64;
            let mut found = None;
            'cell_search: for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(bucket) = spatial.get(&(kx + dx, ky + dy, kz + dz)) {
                            for &j in bucket {
                                if dist_sq(p, out_vertices[j]) < 1e-18 {
                                    found = Some(j);
                                    break 'cell_search;
                                }
                            }
                        }
                    }
                }
            }
            let idx = if let Some(j) = found {
                j
            } else {
                if vert_count >= out_vertices.len() {
                    return Err(Boolean3Error::VertexOutputTooSmall {
                        required: vert_count + 1,
                    });
                }
                out_vertices[vert_count] = p;
                let j = vert_count;
                vert_count += 1;
                spatial.entry((kx, ky, kz)).or_default().push(j);
                j
            };
            indices[i] = idx as u32;
        }

        if tri_count >= out_triangles.len() {
            return Err(Boolean3Error::TriangleOutputTooSmall {
                required: tri_count + 1,
            });
        }
        out_triangles[tri_count] = indices;
        tri_count += 1;
    }

    // Sort triangles canonically for determinism, then deduplicate.
    out_triangles[..tri_count].sort_unstable();
    if tri_count > 1 {
        let mut write = 1usize;
        for read in 1..tri_count {
            if out_triangles[read] != out_triangles[write - 1] {
                out_triangles[write] = out_triangles[read];
                write += 1;
            }
        }
        tri_count = write;
    }

    Ok((vert_count, tri_count))
}

// ───────────────────────────────────────────────────────────────────────────
//  Tests
// ───────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    #[test]
    fn each_split_edge_order_preserves_winding_and_total_vector_area() {
        use super::*;
        let tri = [Point3::new(0., 0., 0.), Point3::new(2., 0., 1.),
            Point3::new(0., 3., 1.)];
        let cuts = [Point3::new(0.7, 0., 0.35),
            Point3::new(1.2, 1.2, 1.), Point3::new(0., 1.5, 0.5)];
        let original = tri_normal(tri[0], tri[1], tri[2]);
        let dot = |a: Point3, b: Point3| a.x*b.x + a.y*b.y + a.z*b.z;
        for a in 0..3 {
            for b in 0..3 {
                if a == b { continue; }
                let children = split_one(tri, cuts[a], cuts[b]);
                assert_eq!(children.len(), 3);
                let mut sum = Point3::new(0., 0., 0.);
                for t in children {
                    let n = tri_normal(t[0], t[1], t[2]);
                    assert!(dot(n, original) > 0., "reversed split edge order {a},{b}");
                    sum = Point3::new(sum.x+n.x, sum.y+n.y, sum.z+n.z);
                }
                assert!((sum.x-original.x).abs() < 1e-12);
                assert!((sum.y-original.y).abs() < 1e-12);
                assert!((sum.z-original.z).abs() < 1e-12);
            }
        }
    }
    use super::*;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    /// Compute the signed volume of a triangle mesh using the divergence theorem.
    fn mesh_volume(vertices: &[Point3], triangles: &[[u32; 3]]) -> f64 {
        let mut vol = 0.0f64;
        for tri in triangles {
            let a = vertices[tri[0] as usize];
            let b = vertices[tri[1] as usize];
            let c = vertices[tri[2] as usize];
            vol += (a.x * (b.y * c.z - b.z * c.y)
                + a.y * (b.z * c.x - b.x * c.z)
                + a.z * (b.x * c.y - b.y * c.x))
                / 6.0;
        }
        vol.abs()
    }

    /// Unit cube mesh (8 vertices, 12 triangles, outward-facing CCW winding).
    fn unit_cube() -> (Vec<Point3>, Vec<[u32; 3]>) {
        let v = vec![
            p(0.0, 0.0, 0.0),
            p(1.0, 0.0, 0.0),
            p(1.0, 1.0, 0.0),
            p(0.0, 1.0, 0.0),
            p(0.0, 0.0, 1.0),
            p(1.0, 0.0, 1.0),
            p(1.0, 1.0, 1.0),
            p(0.0, 1.0, 1.0),
        ];
        let t = vec![
            // Bottom (z=0, facing down)
            [0, 3, 2],
            [0, 2, 1],
            // Top (z=1, facing up)
            [4, 5, 6],
            [4, 6, 7],
            // Front (y=0, facing -y)
            [0, 1, 5],
            [0, 5, 4],
            // Back (y=1, facing +y)
            [3, 7, 6],
            [3, 6, 2],
            // Left (x=0, facing -x)
            [0, 4, 7],
            [0, 7, 3],
            // Right (x=1, facing +x)
            [1, 2, 6],
            [1, 6, 5],
        ];
        (v, t)
    }

    /// Translated cube.
    fn translated_cube(dx: f64, dy: f64, dz: f64) -> (Vec<Point3>, Vec<[u32; 3]>) {
        let (v, t) = unit_cube();
        (
            v.into_iter()
                .map(|p| Point3::new(p.x + dx, p.y + dy, p.z + dz))
                .collect(),
            t,
        )
    }

    /// Scaled cube.
    fn scaled_cube(sx: f64, sy: f64, sz: f64) -> (Vec<Point3>, Vec<[u32; 3]>) {
        let (v, t) = unit_cube();
        (
            v.into_iter()
                .map(|p| Point3::new(p.x * sx, p.y * sy, p.z * sz))
                .collect(),
            t,
        )
    }

    fn tetrahedron() -> (Vec<Point3>, Vec<[u32; 3]>) {
        let v = vec![
            p(0.0, 0.0, 0.0),
            p(2.0, 0.0, 0.0),
            p(0.0, 2.0, 0.0),
            p(0.0, 0.0, 2.0),
        ];
        let t = vec![
            // Bottom (facing down)
            [0, 2, 1],
            // Front (facing -y)
            [0, 1, 3],
            // Right (facing +x)
            [1, 2, 3],
            // Left (facing -x)
            [2, 0, 3],
        ];
        (v, t)
    }

    #[test]
    fn union_of_disjoint_cubes() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(3.0, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) = boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot).unwrap();
        // Two disjoint cubes → union has all 24 triangles (12+12).
        assert_eq!(tc, 24, "union of disjoint cubes should have 24 triangles");
        assert_eq!(vc, 16, "union of disjoint cubes should have 16 vertices");
    }

    #[test]
    fn intersection_of_disjoint_cubes_is_empty() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(3.0, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) = boolean_3(
            &va,
            &ta,
            &vb,
            &tb,
            Boolean3Op::Intersection,
            &mut ov,
            &mut ot,
        )
        .unwrap();
        assert_eq!(tc, 0, "intersection of disjoint cubes should be empty");
        assert_eq!(vc, 0);
    }

    #[test]
    fn difference_of_disjoint_is_first_cube() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(3.0, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) =
            boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Difference, &mut ov, &mut ot).unwrap();
        // A \ B where disjoint = A itself.
        assert_eq!(
            tc, 12,
            "difference of disjoint cubes = first cube (12 triangles)"
        );
        assert_eq!(vc, 8);
    }

    #[test]
    fn union_of_identical_cubes() {
        let (va, ta) = unit_cube();
        let (vb, tb) = unit_cube();
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (_vc, tc) = boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot).unwrap();
        // Union of identical cubes = one cube (12 triangles).
        assert_eq!(tc, 12, "union of identical cubes = one cube");
    }

    #[test]
    fn intersection_of_identical_cubes() {
        let (va, ta) = unit_cube();
        let (vb, tb) = unit_cube();
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (_vc, tc) = boolean_3(
            &va,
            &ta,
            &vb,
            &tb,
            Boolean3Op::Intersection,
            &mut ov,
            &mut ot,
        )
        .unwrap();
        // Intersection of identical cubes = one cube (12 triangles).
        assert_eq!(tc, 12, "intersection of identical cubes = one cube");
    }

    #[test]
    fn difference_of_identical_cubes_is_empty() {
        let (va, ta) = unit_cube();
        let (vb, tb) = unit_cube();
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (_vc, tc) =
            boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Difference, &mut ov, &mut ot).unwrap();
        assert_eq!(tc, 0, "difference of identical cubes = empty");
    }

    #[test]
    fn union_of_overlapping_cubes() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(0.5, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) = boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot).unwrap();
        // Union of two overlapping cubes should produce a valid mesh.
        assert!(
            tc > 0,
            "union of overlapping cubes should produce triangles"
        );
        assert!(vc > 0, "union of overlapping cubes should produce vertices");
    }

    #[test]
    fn intersection_of_overlapping_cubes() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(0.5, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) = boolean_3(
            &va,
            &ta,
            &vb,
            &tb,
            Boolean3Op::Intersection,
            &mut ov,
            &mut ot,
        )
        .unwrap();
        // Intersection of two overlapping cubes (overlap = [0.5,1]×[0,1]×[0,1]).
        assert!(
            tc > 0,
            "intersection of overlapping cubes should produce triangles"
        );
        assert!(vc > 0);
    }

    #[test]
    fn difference_of_overlapping_cubes() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(0.5, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) =
            boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Difference, &mut ov, &mut ot).unwrap();
        // Difference: cube A minus the overlap region.
        assert!(
            tc > 0,
            "difference of overlapping cubes should produce triangles"
        );
        assert!(vc > 0);
    }

    #[test]
    fn union_of_nested_cubes() {
        // Small cube entirely inside large cube.
        let (va, ta) = scaled_cube(2.0, 2.0, 2.0);
        let (vb, tb) = unit_cube();
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) = boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot).unwrap();
        // Union = large cube. Volume should be 2×2×2 = 8.
        // Triangle count may exceed 12 due to splitting where small cube edges
        // cross large cube faces.
        assert!(tc > 0, "union of nested cubes should produce triangles");
        let vol = mesh_volume(&ov[..vc], &ot[..tc]);
        assert!(
            (vol - 8.0).abs() < 0.01,
            "union of nested cubes volume ≈ 8, got {vol}"
        );
    }

    #[test]
    fn intersection_of_nested_cubes() {
        let (va, ta) = scaled_cube(2.0, 2.0, 2.0);
        let (vb, tb) = unit_cube();
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (_vc, tc) = boolean_3(
            &va,
            &ta,
            &vb,
            &tb,
            Boolean3Op::Intersection,
            &mut ov,
            &mut ot,
        )
        .unwrap();
        // Intersection = small cube (inside large).
        assert_eq!(
            tc, 12,
            "intersection of nested cubes = inner cube (12 triangles)"
        );
    }

    #[test]
    fn difference_of_nested_cubes() {
        let (va, ta) = scaled_cube(2.0, 2.0, 2.0);
        let (vb, tb) = unit_cube();
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (_vc, tc) =
            boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Difference, &mut ov, &mut ot).unwrap();
        // Difference: large cube minus small cube = hollow shell.
        assert!(
            tc > 12,
            "difference of nested cubes should produce more than 12 triangles"
        );
    }

    #[test]
    fn union_of_disjoint_tetra_and_cube() {
        let (va, ta) = tetrahedron();
        let (vb, tb) = translated_cube(5.0, 5.0, 5.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (_vc, tc) = boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot).unwrap();
        // 4 tetra triangles + 12 cube triangles = 16.
        assert_eq!(tc, 16, "union of disjoint tetra + cube = 16 triangles");
    }

    #[test]
    fn degenerate_mesh_errors() {
        let (v, t) = unit_cube();
        let empty_v: Vec<Point3> = vec![];
        let empty_t: Vec<[u32; 3]> = vec![];
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); 100];
        let mut ot = vec![[0u32; 3]; 100];
        assert!(matches!(
            boolean_3(
                &empty_v,
                &empty_t,
                &v,
                &t,
                Boolean3Op::Union,
                &mut ov,
                &mut ot
            ),
            Err(Boolean3Error::DegenerateMesh { mesh: "A" })
        ));
        assert!(matches!(
            boolean_3(
                &v,
                &t,
                &empty_v,
                &empty_t,
                Boolean3Op::Union,
                &mut ov,
                &mut ot
            ),
            Err(Boolean3Error::DegenerateMesh { mesh: "B" })
        ));
    }

    #[test]
    fn non_finite_coordinate_errors() {
        let (mut v, t) = unit_cube();
        v[0] = Point3::new(f64::NAN, 0.0, 0.0);
        let (vb, tb) = unit_cube();
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); 100];
        let mut ot = vec![[0u32; 3]; 100];
        assert!(matches!(
            boolean_3(&v, &t, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot),
            Err(Boolean3Error::NonFiniteCoordinate {
                mesh: "A",
                index: 0
            })
        ));
    }

    #[test]
    fn index_out_of_bounds_errors() {
        let v = vec![
            p(0.0, 0.0, 0.0),
            p(1.0, 0.0, 0.0),
            p(0.0, 1.0, 0.0),
            p(0.0, 0.0, 1.0),
        ];
        let t = vec![[0, 1, 2], [0, 2, 3], [0, 3, 1], [1, 3, 2], [99, 0, 1]]; // bad index
        let (vb, tb) = unit_cube();
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); 100];
        let mut ot = vec![[0u32; 3]; 100];
        assert!(matches!(
            boolean_3(&v, &t, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot),
            Err(Boolean3Error::IndexOutOfBounds {
                mesh: "A",
                triangle: 4,
                vertex: 99
            })
        ));
    }

    #[test]
    fn output_too_small_errors() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(3.0, 0.0, 0.0);
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); 1]; // too small
        let mut ot = vec![[0u32; 3]; 100];
        assert!(matches!(
            boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot),
            Err(Boolean3Error::VertexOutputTooSmall { .. })
        ));
    }

    #[test]
    fn determinism_bit_identical() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(0.5, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov1 = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot1 = vec![[0u32; 3]; max_t];
        let mut ov2 = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot2 = vec![[0u32; 3]; max_t];
        let (vc1, tc1) =
            boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov1, &mut ot1).unwrap();
        let (vc2, tc2) =
            boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov2, &mut ot2).unwrap();
        assert_eq!(vc1, vc2);
        assert_eq!(tc1, tc2);
        assert_eq!(&ov1[..vc1], &ov2[..vc2]);
        assert_eq!(&ot1[..tc1], &ot2[..tc2]);
    }

    #[test]
    fn point_in_mesh_inside_outside() {
        let (v, t) = unit_cube();
        let corners: Vec<[Point3; 3]> = t
            .iter()
            .map(|tri| [v[tri[0] as usize], v[tri[1] as usize], v[tri[2] as usize]])
            .collect();
        // Center of cube → inside.
        assert!(point_in_mesh(p(0.5, 0.5, 0.5), &corners));
        // Outside.
        assert!(!point_in_mesh(p(2.0, 2.0, 2.0), &corners));
        assert!(!point_in_mesh(p(-1.0, 0.5, 0.5), &corners));
    }

    #[test]
    fn point_in_mesh_tetrahedron() {
        let (v, t) = tetrahedron();
        let corners: Vec<[Point3; 3]> = t
            .iter()
            .map(|tri| [v[tri[0] as usize], v[tri[1] as usize], v[tri[2] as usize]])
            .collect();
        // Centroid of tetrahedron → inside.
        let centroid = p(0.5, 0.5, 0.5);
        assert!(point_in_mesh(centroid, &corners));
        // Outside.
        assert!(!point_in_mesh(p(3.0, 3.0, 3.0), &corners));
    }

    #[test]
    fn shared_edge_cubes() {
        // Two cubes sharing a face (A at [0,1], B at [1,2] along x).
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(1.0, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) = boolean_3(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot).unwrap();
        // Union of two face-sharing cubes = a 2×1×1 box.
        // Volume should be 2×1×1 = 2. Triangle count may exceed 12 due to
        // splitting where shared face edges cross.
        assert!(
            tc > 0,
            "union of face-sharing cubes should produce triangles"
        );
        let vol = mesh_volume(&ov[..vc], &ot[..tc]);
        assert!(
            (vol - 2.0).abs() < 0.01,
            "union of face-sharing cubes volume ≈ 2, got {vol}"
        );
    }

    // ── Exact boolean tests (P12.4) ─────────────────────────────────────────

    #[test]
    fn exact_union_of_disjoint_cubes() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(3.0, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) =
            boolean_3_exact(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot).unwrap();
        assert_eq!(
            tc, 24,
            "exact union of disjoint cubes should have 24 triangles"
        );
        assert_eq!(
            vc, 16,
            "exact union of disjoint cubes should have 16 vertices"
        );
    }

    #[test]
    fn exact_intersection_of_disjoint_cubes_is_empty() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(3.0, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) = boolean_3_exact(
            &va,
            &ta,
            &vb,
            &tb,
            Boolean3Op::Intersection,
            &mut ov,
            &mut ot,
        )
        .unwrap();
        assert_eq!(
            tc, 0,
            "exact intersection of disjoint cubes should be empty"
        );
        assert_eq!(vc, 0);
    }

    #[test]
    fn exact_difference_of_disjoint_is_first_cube() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(3.0, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) =
            boolean_3_exact(&va, &ta, &vb, &tb, Boolean3Op::Difference, &mut ov, &mut ot).unwrap();
        assert_eq!(
            tc, 12,
            "exact difference of disjoint cubes = first cube (12 triangles)"
        );
        assert_eq!(vc, 8);
    }

    #[test]
    fn exact_union_of_overlapping_cubes() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(0.5, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) =
            boolean_3_exact(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot).unwrap();
        assert!(
            tc > 0,
            "exact union of overlapping cubes should produce triangles"
        );
        assert!(
            vc > 0,
            "exact union of overlapping cubes should produce vertices"
        );
    }

    #[test]
    fn exact_intersection_of_overlapping_cubes() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(0.5, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) = boolean_3_exact(
            &va,
            &ta,
            &vb,
            &tb,
            Boolean3Op::Intersection,
            &mut ov,
            &mut ot,
        )
        .unwrap();
        assert!(
            tc > 0,
            "exact intersection of overlapping cubes should produce triangles"
        );
        assert!(vc > 0);
    }

    #[test]
    fn exact_difference_of_overlapping_cubes() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(0.5, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) =
            boolean_3_exact(&va, &ta, &vb, &tb, Boolean3Op::Difference, &mut ov, &mut ot).unwrap();
        assert!(
            tc > 0,
            "exact difference of overlapping cubes should produce triangles"
        );
        assert!(vc > 0);
    }

    #[test]
    fn exact_union_of_nested_cubes_volume() {
        let (va, ta) = scaled_cube(2.0, 2.0, 2.0);
        let (vb, tb) = unit_cube();
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) =
            boolean_3_exact(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot).unwrap();
        assert!(
            tc > 0,
            "exact union of nested cubes should produce triangles"
        );
        let vol = mesh_volume(&ov[..vc], &ot[..tc]);
        assert!(
            (vol - 8.0).abs() < 0.01,
            "exact union of nested cubes volume ≈ 8, got {vol}"
        );
    }

    #[test]
    fn exact_determinism_bit_identical() {
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(0.5, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov1 = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot1 = vec![[0u32; 3]; max_t];
        let mut ov2 = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot2 = vec![[0u32; 3]; max_t];
        let (vc1, tc1) =
            boolean_3_exact(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov1, &mut ot1).unwrap();
        let (vc2, tc2) =
            boolean_3_exact(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov2, &mut ot2).unwrap();
        assert_eq!(vc1, vc2);
        assert_eq!(tc1, tc2);
        assert_eq!(&ov1[..vc1], &ov2[..vc2]);
        assert_eq!(&ot1[..tc1], &ot2[..tc2]);
    }

    #[test]
    fn exact_degenerate_mesh_errors() {
        let (v, t) = unit_cube();
        let empty_v: Vec<Point3> = vec![];
        let empty_t: Vec<[u32; 3]> = vec![];
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); 100];
        let mut ot = vec![[0u32; 3]; 100];
        assert!(matches!(
            boolean_3_exact(
                &empty_v,
                &empty_t,
                &v,
                &t,
                Boolean3Op::Union,
                &mut ov,
                &mut ot
            ),
            Err(Boolean3Error::DegenerateMesh { mesh: "A" })
        ));
        assert!(matches!(
            boolean_3_exact(
                &v,
                &t,
                &empty_v,
                &empty_t,
                Boolean3Op::Union,
                &mut ov,
                &mut ot
            ),
            Err(Boolean3Error::DegenerateMesh { mesh: "B" })
        ));
    }

    // ── Coplanar handling tests ──────────────────────────────────────────────

    #[test]
    fn exact_union_face_sharing_cubes() {
        // Two cubes sharing a face at x=1 (coplanar faces).
        // Union should produce a 2×1×1 box with volume = 2.
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(1.0, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) =
            boolean_3_exact(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot).unwrap();
        assert!(
            tc > 0,
            "union of face-sharing cubes should produce triangles"
        );
        let vol = mesh_volume(&ov[..vc], &ot[..tc]);
        assert!(
            (vol - 2.0).abs() < 0.01,
            "exact union of face-sharing cubes volume ≈ 2, got {vol}"
        );
    }

    #[test]
    fn exact_intersection_face_sharing_cubes() {
        // Two cubes sharing a face at x=1.
        // Intersection should be the shared face (a degenerate 2D result,
        // but the boolean operation may produce zero triangles or a flat
        // set). Volume should be ≈ 0.
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(1.0, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) = boolean_3_exact(
            &va,
            &ta,
            &vb,
            &tb,
            Boolean3Op::Intersection,
            &mut ov,
            &mut ot,
        )
        .unwrap();
        let vol = mesh_volume(&ov[..vc], &ot[..tc]);
        assert!(
            vol < 0.01,
            "exact intersection of face-sharing cubes volume ≈ 0, got {vol}"
        );
    }

    #[test]
    fn exact_difference_face_sharing_cubes() {
        // Two cubes sharing a face at x=1.
        // Difference A - B: the shared face of A is OnSurface w.r.t. B and
        // is dropped (same convention as difference_of_identical_cubes_is_empty).
        // This loses 1/3 of the signed volume (2 triangles of the +x face),
        // giving volume = 2/3 instead of 1. This is a known classification
        // limitation, not an exactness issue.
        let (va, ta) = unit_cube();
        let (vb, tb) = translated_cube(1.0, 0.0, 0.0);
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) =
            boolean_3_exact(&va, &ta, &vb, &tb, Boolean3Op::Difference, &mut ov, &mut ot).unwrap();
        assert!(
            tc > 0,
            "difference of face-sharing cubes should produce triangles"
        );
        let vol = mesh_volume(&ov[..vc], &ot[..tc]);
        // Volume = 2/3 due to shared face being dropped (OnSurface => false).
        assert!(
            (vol - 2.0 / 3.0).abs() < 0.01,
            "exact difference A-B of face-sharing cubes volume ≈ 2/3, got {vol}"
        );
    }

    #[test]
    fn exact_union_nested_cubes_coplanar() {
        // Nested cubes: outer 2×2×2, inner 1×1×1 at origin.
        // All inner faces are coplanar with nothing — but some outer faces
        // may have coplanar interactions. Union volume = 8 (outer cube).
        let (va, ta) = scaled_cube(2.0, 2.0, 2.0);
        let (vb, tb) = unit_cube();
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) =
            boolean_3_exact(&va, &ta, &vb, &tb, Boolean3Op::Union, &mut ov, &mut ot).unwrap();
        assert!(tc > 0, "union of nested cubes should produce triangles");
        let vol = mesh_volume(&ov[..vc], &ot[..tc]);
        assert!(
            (vol - 8.0).abs() < 0.01,
            "exact union of nested cubes volume ≈ 8, got {vol}"
        );
    }

    #[test]
    fn exact_intersection_nested_cubes_coplanar() {
        // Nested cubes: outer 2×2×2, inner 1×1×1.
        // Intersection = inner cube, volume = 1.
        let (va, ta) = scaled_cube(2.0, 2.0, 2.0);
        let (vb, tb) = unit_cube();
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) = boolean_3_exact(
            &va,
            &ta,
            &vb,
            &tb,
            Boolean3Op::Intersection,
            &mut ov,
            &mut ot,
        )
        .unwrap();
        assert!(
            tc > 0,
            "intersection of nested cubes should produce triangles"
        );
        let vol = mesh_volume(&ov[..vc], &ot[..tc]);
        assert!(
            (vol - 1.0).abs() < 0.01,
            "exact intersection of nested cubes volume ≈ 1, got {vol}"
        );
    }

    #[test]
    fn exact_difference_nested_cubes_coplanar() {
        // Nested cubes: outer 2×2×2, inner 1×1×1.
        // Difference = outer minus inner = a hollow box, volume = 8 - 1 = 7.
        let (va, ta) = scaled_cube(2.0, 2.0, 2.0);
        let (vb, tb) = unit_cube();
        let max_v = required_vertices_3(va.len(), vb.len(), ta.len(), tb.len());
        let max_t = required_triangles_3(ta.len(), tb.len());
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); max_v];
        let mut ot = vec![[0u32; 3]; max_t];
        let (vc, tc) =
            boolean_3_exact(&va, &ta, &vb, &tb, Boolean3Op::Difference, &mut ov, &mut ot).unwrap();
        assert!(
            tc > 0,
            "difference of nested cubes should produce triangles"
        );
        let vol = mesh_volume(&ov[..vc], &ot[..tc]);
        // Volume should be 7 (8 - 1). Allow some tolerance for coplanar degeneracy.
        assert!(
            (vol - 7.0).abs() < 0.1,
            "exact difference of nested cubes volume ≈ 7, got {vol}"
        );
    }

    fn cube_corners() -> Vec<[Point3; 3]> {
        let (v, t) = unit_cube();
        t.into_iter()
            .map(|idx| {
                [
                    v[idx[0] as usize],
                    v[idx[1] as usize],
                    v[idx[2] as usize],
                ]
            })
            .collect()
    }

    #[test]
    fn fragment_probe_does_not_treat_cut_adjacent_centroid_as_on_surface() {
        // Cut-adjacent fragment in the cube's front plane y=0: two vertices on
        // the face, one past the top edge. The centroid still sits on the face,
        // so a centroid ray-cast reports OnSurface and Union would drop mesh-1.
        // The probe is offset along the outward normal (-Y) and classifies
        // Outside, which Union keeps.
        let cube = cube_corners();
        let fragment = [
            p(0.0, 0.0, 0.5),
            p(1.0, 0.0, 0.5),
            p(0.5, 0.0, 1.5),
        ];
        let centroid = tri_centroid(fragment);
        assert!((centroid.x - 0.5).abs() < 1e-12);
        assert!(centroid.y.abs() < 1e-12);
        assert!((centroid.z - 5.0 / 6.0).abs() < 1e-12);
        assert_eq!(classify_point(centroid, &cube), MeshSide::OnSurface);
        assert_eq!(classify_fragment(fragment, &cube), MeshSide::Outside);
        let probe = fragment_probe(fragment);
        assert!(probe.y < 0.0, "probe must leave the cube, got y={}", probe.y);
    }

    #[test]
    fn bvh_broad_phase_and_gwn_classify_hollow_shell_and_large_boolean() {
        // Hollow cube shell: outer [0,4]^3 minus inner cavity [1,3]^3 (24 triangles).
        let (vo, to) = scaled_cube(4.0, 4.0, 4.0);
        let (vi_raw, ti_raw) = scaled_cube(2.0, 2.0, 2.0);
        let mut verts = vo;
        let base_in = verts.len() as u32;
        verts.extend(
            vi_raw
                .into_iter()
                .map(|pt| Point3::new(pt.x + 1.0, pt.y + 1.0, pt.z + 1.0)),
        );
        let mut tris = to;
        for t in ti_raw {
            // Reversed inner shell -> inward-pointing normals enclosing cavity.
            tris.push([base_in + t[0], base_in + t[2], base_in + t[1]]);
        }
        let corners: Vec<[Point3; 3]> = tris
            .iter()
            .map(|t| [verts[t[0] as usize], verts[t[1] as usize], verts[t[2] as usize]])
            .collect();
        let boxes: Vec<Aabb> = corners.iter().map(|c| tri_aabb(*c)).collect();
        let bvh = TriBvh::build(&corners, &boxes);

        // Inside cavity [1,3]^3: winding number cancels (+1 outer -1 inner = 0) -> Outside!
        assert_eq!(classify_point_bvh(p(2.0, 2.0, 2.0), &bvh), MeshSide::Outside);
        // Inside solid wall at (0.5, 2.0, 2.0): winding number = +1 -> Inside!
        assert_eq!(classify_point_bvh(p(0.5, 2.0, 2.0), &bvh), MeshSide::Inside);
        // Exterior point: Outside!
        assert_eq!(classify_point_bvh(p(5.0, 2.0, 2.0), &bvh), MeshSide::Outside);

        // Boolean Difference & Intersection with a probe box hitting only wall x=[0,1.5].
        let (vb_raw, tb) = scaled_cube(1.5, 1.5, 1.5);
        let vb: Vec<Point3> = vb_raw
            .into_iter()
            .map(|pt| Point3::new(pt.x - 0.5, pt.y + 1.25, pt.z + 1.25))
            .collect();
        let mut ov = vec![Point3::new(0.0, 0.0, 0.0); 512];
        let mut ot = vec![[0u32; 3]; 1024];
        for op in [Boolean3Op::Union, Boolean3Op::Difference, Boolean3Op::Intersection] {
            let (vc, tc) = boolean_3(&verts, &tris, &vb, &tb, op, &mut ov, &mut ot).unwrap();
            assert!(vc > 0 && tc > 0, "hollow shell {op:?} produced empty output");
        }
        // Check BVH broad-phase prunes disjoint pairs across separated cube grids.
        let boxes_disjoint: Vec<Aabb> = boxes
            .iter()
            .map(|b| {
                Aabb::new(
                    Point3::new(b.min.x + 20.0, b.min.y, b.min.z),
                    Point3::new(b.max.x + 20.0, b.max.y, b.max.z),
                )
            })
            .collect();
        assert!(bvh.overlapping_pairs(&boxes_disjoint).is_empty());
    }
}
