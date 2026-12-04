// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//! Exact `f64` 3D half-space convex volume compiler and bounded 3D flood-fill
//! topological enclosure leak-witness verifier (`ColdBounded`).
//!
//! All algorithms in this module are clean-room original native Rust built
//! directly on half-space polyhedral duality, 13-axis SAT conservative
//! voxelization, 6-connected breadth-first flood-fill with shortest-path
//! parent reconstruction, and opposing-ray continuous aperture probing.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, VecDeque};

use super::connectivity::{compute_connectivity, ConnectivitySummary};
use super::distance::{
    point_segment_distance_sq_3d, point_triangle_distance_sq_3d, ray_triangle_intersect_3d, Aabb,
    RayTriangleResult,
};
use super::primitives::Point3;
use super::surface_mesh_processing::{signed_volume, surface_area};
use super::topology::{build_triangle_half_edges, required_edge_slots, EdgeSlot, HalfEdge};

/// Oriented closed half-space $H = \{ \mathbf{x} \in \mathbb{R}^3 : \mathbf{n} \cdot \mathbf{x} \le d \}$.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HalfSpace3 {
    pub normal: [f64; 3],
    pub offset: f64,
}

impl HalfSpace3 {
    #[inline]
    pub const fn new(normal: [f64; 3], offset: f64) -> Self {
        Self { normal, offset }
    }

    /// Normalize the plane equation $(\mathbf{n}, d)$ by $\|\mathbf{n}\|_2$.
    pub fn normalized(self) -> Result<Self, HalfSpaceError> {
        if !self.normal.iter().all(|v| v.is_finite()) || !self.offset.is_finite() {
            return Err(HalfSpaceError::InvalidPlane);
        }
        let len = norm3(self.normal);
        if !len.is_finite() || len <= 1e-12 {
            return Err(HalfSpaceError::InvalidPlane);
        }
        let inv = 1.0 / len;
        Ok(Self {
            normal: [
                self.normal[0] * inv,
                self.normal[1] * inv,
                self.normal[2] * inv,
            ],
            offset: self.offset * inv,
        })
    }

    /// Evaluates signed distance $\mathbf{n} \cdot \mathbf{x} - d$ (assuming unit normal).
    #[inline]
    pub fn signed_distance(self, p: [f64; 3]) -> f64 {
        dot3(self.normal, p) - self.offset
    }
}

/// Bounded resource configuration for `f64` half-space compilation (`ColdBounded`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HalfSpaceBudget {
    pub world_bound_m: f64,
    pub epsilon_m: f64,
    pub max_planes: usize,
    pub max_vertices: usize,
    pub max_faces: usize,
    pub max_polygon_vertices: usize,
    /// When true, fails with `Unbounded` if any surviving vertex touches the initial world box.
    pub reject_unbounded: bool,
}

impl Default for HalfSpaceBudget {
    fn default() -> Self {
        Self {
            world_bound_m: 1e4,
            epsilon_m: 1e-9,
            max_planes: 256,
            max_vertices: 4096,
            max_faces: 2048,
            max_polygon_vertices: 16_384,
            reject_unbounded: false,
        }
    }
}

/// Failure modes for 3D half-space convex volume compilation and mirroring.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HalfSpaceError {
    NoPlanes,
    TooManyPlanes { got: usize, max: usize },
    InvalidPlane,
    InvalidBudget,
    EmptyIntersection,
    Unbounded,
    CapacityExceeded(&'static str),
    TopologyFailed(String),
}

impl core::fmt::Display for HalfSpaceError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NoPlanes => write!(f, "half-space intersection requires at least one plane"),
            Self::TooManyPlanes { got, max } => {
                write!(f, "half-space plane count {got} exceeds limit {max}")
            }
            Self::InvalidPlane => write!(f, "half-space plane has non-finite or zero normal"),
            Self::InvalidBudget => write!(f, "invalid half-space compiler budget"),
            Self::EmptyIntersection => write!(f, "half-space intersection is empty"),
            Self::Unbounded => {
                write!(f, "half-space intersection is unbounded within world box")
            }
            Self::CapacityExceeded(kind) => write!(f, "half-space buffer limit exceeded: {kind}"),
            Self::TopologyFailed(msg) => write!(f, "half-space topology check failed: {msg}"),
        }
    }
}

impl std::error::Error for HalfSpaceError {}

/// Sharp flat-shaded render mesh with world-space box/triplanar UVs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SplitRenderMesh {
    pub positions: Vec<[f64; 3]>,
    pub normals: Vec<[f64; 3]>,
    pub uvs: Vec<[f64; 2]>,
    pub triangles: Vec<[u32; 3]>,
}

/// Watertight `f64` convex polyhedron compiled from oriented half-spaces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConvexPolyhedron3D {
    pub vertices: Vec<[f64; 3]>,
    pub polygons: Vec<Vec<u32>>,
    pub face_planes: Vec<HalfSpace3>,
    pub triangles: Vec<[u32; 3]>,
    pub volume_m3: f64,
    pub surface_area_m2: f64,
    pub bounds_min: [f64; 3],
    pub bounds_max: [f64; 3],
    pub centroid: [f64; 3],
    pub euler_characteristic: i32,
    pub edge_count: u32,
    pub boundary_half_edges: u32,
    pub watertight: bool,
    pub touches_world_bound: bool,
}

impl ConvexPolyhedron3D {
    /// Expands convex polygons into crisp flat-shaded triangles with world-space box/triplanar UVs.
    pub fn to_split_render_mesh(&self, uv_scale: f64) -> SplitRenderMesh {
        let scale = if uv_scale.is_finite() && uv_scale > 0.0 {
            uv_scale
        } else {
            1.0
        };
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        let mut uvs = Vec::new();
        let mut triangles = Vec::new();

        for (face_idx, ring) in self.polygons.iter().enumerate() {
            if ring.len() < 3 {
                continue;
            }
            let normal = self.face_planes[face_idx].normal;
            let base = positions.len() as u32;
            for &vi in ring {
                let p = self.vertices[vi as usize];
                positions.push(p);
                normals.push(normal);
                uvs.push(triplanar_uv(p, normal, scale));
            }
            for k in 1..ring.len() - 1 {
                triangles.push([base, base + k as u32, base + (k as u32) + 1]);
            }
        }

        SplitRenderMesh {
            positions,
            normals,
            uvs,
            triangles,
        }
    }

    /// Returns true if point `p` satisfies every active face plane within `epsilon_m`.
    pub fn contains_point(&self, p: [f64; 3], epsilon_m: f64) -> bool {
        self.face_planes
            .iter()
            .all(|plane| plane.signed_distance(p) <= epsilon_m)
    }
}

#[derive(Debug, Clone)]
struct ClipFace {
    plane: HalfSpace3,
    ring: Vec<[f64; 3]>,
}

/// Compiles the intersection $\bigcap_i \{ \mathbf{x} \in \mathbb{R}^3 : \mathbf{n}_i \cdot \mathbf{x} \le d_i \}$
/// into a watertight outward-CCW `f64` convex polyhedron.
pub fn compile_halfspace_convex_3d(
    planes: &[HalfSpace3],
    budget: HalfSpaceBudget,
) -> Result<ConvexPolyhedron3D, HalfSpaceError> {
    if !budget.world_bound_m.is_finite()
        || budget.world_bound_m <= 1e-3
        || !budget.epsilon_m.is_finite()
        || budget.epsilon_m <= 0.0
    {
        return Err(HalfSpaceError::InvalidBudget);
    }
    if planes.is_empty() {
        return Err(HalfSpaceError::NoPlanes);
    }
    if planes.len() > budget.max_planes {
        return Err(HalfSpaceError::TooManyPlanes {
            got: planes.len(),
            max: budget.max_planes,
        });
    }

    let eps = budget.epsilon_m;
    let mut normalized = Vec::with_capacity(planes.len());
    for &p in planes {
        normalized.push(p.normalized()?);
    }

    // Canonical plane deduplication and opposite-half-space conflict check.
    let mut active_planes: Vec<HalfSpace3> = Vec::with_capacity(normalized.len());
    'outer: for plane in normalized {
        for existing in &mut active_planes {
            let align = dot3(existing.normal, plane.normal);
            if align >= 1.0 - 1e-10 {
                if plane.offset < existing.offset {
                    existing.offset = plane.offset;
                }
                continue 'outer;
            }
            if align <= -1.0 + 1e-10 && (existing.offset + plane.offset) <= eps {
                return Err(HalfSpaceError::EmptyIntersection);
            }
        }
        active_planes.push(plane);
    }

    let b = budget.world_bound_m;
    let mut faces = initial_world_box(b);

    for clip_plane in active_planes {
        let mut all_inside = true;
        let mut any_inside = false;
        for f in &faces {
            for &v in &f.ring {
                let sd = clip_plane.signed_distance(v);
                if sd > eps {
                    all_inside = false;
                }
                if sd <= eps {
                    any_inside = true;
                }
            }
        }
        if !any_inside {
            return Err(HalfSpaceError::EmptyIntersection);
        }
        if all_inside {
            continue;
        }

        let mut next_faces = Vec::with_capacity(faces.len() + 1);
        let mut cap_points: Vec<[f64; 3]> = Vec::new();
        let mut coplanar_kept = false;

        for face in &faces {
            let align = dot3(face.plane.normal, clip_plane.normal);
            if align >= 1.0 - 1e-10 && (face.plane.offset - clip_plane.offset).abs() <= eps {
                coplanar_kept = true;
            }
            if let Some(clipped) = clip_polygon_with_plane(&face.ring, clip_plane, eps, &mut cap_points) {
                next_faces.push(ClipFace {
                    plane: face.plane,
                    ring: clipped,
                });
            }
        }

        if !coplanar_kept {
            if let Some(cap_ring) = build_cap_polygon(clip_plane, &cap_points, eps) {
                next_faces.push(ClipFace {
                    plane: clip_plane,
                    ring: cap_ring,
                });
            }
        }

        if next_faces.is_empty() {
            return Err(HalfSpaceError::EmptyIntersection);
        }
        if next_faces.len() > budget.max_faces {
            return Err(HalfSpaceError::CapacityExceeded("faces"));
        }
        let total_ring_verts: usize = next_faces.iter().map(|f| f.ring.len()).sum();
        if total_ring_verts > budget.max_polygon_vertices {
            return Err(HalfSpaceError::CapacityExceeded("polygon vertices"));
        }
        faces = next_faces;
    }

    finalize_polyhedron(faces, &budget)
}

/// Mirrors a list of half-space inequalities across a mirror plane `mirror`.
pub fn mirror_halfspaces_across_plane(
    planes: &[HalfSpace3],
    mirror: HalfSpace3,
) -> Result<Vec<HalfSpace3>, HalfSpaceError> {
    let m = mirror.normalized()?;
    let mut out = Vec::with_capacity(planes.len());
    for &p in planes {
        let u = p.normalized()?;
        let ndotm = dot3(u.normal, m.normal);
        let normal = [
            u.normal[0] - 2.0 * ndotm * m.normal[0],
            u.normal[1] - 2.0 * ndotm * m.normal[1],
            u.normal[2] - 2.0 * ndotm * m.normal[2],
        ];
        let offset = u.offset - 2.0 * m.offset * ndotm;
        out.push(HalfSpace3 { normal, offset }.normalized()?);
    }
    Ok(out)
}

/// Mirrors an already-compiled convex polyhedron across `mirror`, reversing rings/windings
/// so the mirrored solid remains outward-CCW and watertight.
pub fn mirror_polyhedron_across_plane(
    poly: &ConvexPolyhedron3D,
    mirror: HalfSpace3,
) -> Result<ConvexPolyhedron3D, HalfSpaceError> {
    let m = mirror.normalized()?;
    let reflect_point = |p: [f64; 3]| -> [f64; 3] {
        let d = dot3(m.normal, p) - m.offset;
        [
            p[0] - 2.0 * d * m.normal[0],
            p[1] - 2.0 * d * m.normal[1],
            p[2] - 2.0 * d * m.normal[2],
        ]
    };

    let vertices: Vec<[f64; 3]> = poly.vertices.iter().copied().map(reflect_point).collect();
    let polygons: Vec<Vec<u32>> = poly
        .polygons
        .iter()
        .map(|ring| {
            let mut r = ring.clone();
            r.reverse();
            r
        })
        .collect();
    let face_planes = mirror_halfspaces_across_plane(&poly.face_planes, m)?;
    let triangles: Vec<[u32; 3]> = poly
        .triangles
        .iter()
        .map(|&[a, b, c]| [a, c, b])
        .collect();

    let (bounds_min, bounds_max, centroid) = compute_bounds_and_centroid(&vertices);
    let p3: Vec<Point3> = vertices
        .iter()
        .map(|&[x, y, z]| Point3::new(x, y, z))
        .collect();
    let volume_m3 = signed_volume(&p3, &triangles)
        .map_err(|e| HalfSpaceError::TopologyFailed(format!("{e:?}")))?;
    let surface_area_m2 = surface_area(&p3, &triangles)
        .map_err(|e| HalfSpaceError::TopologyFailed(format!("{e:?}")))?;

    Ok(ConvexPolyhedron3D {
        vertices,
        polygons,
        face_planes,
        triangles,
        volume_m3,
        surface_area_m2,
        bounds_min,
        bounds_max,
        centroid,
        euler_characteristic: poly.euler_characteristic,
        edge_count: poly.edge_count,
        boundary_half_edges: poly.boundary_half_edges,
        watertight: poly.watertight,
        touches_world_bound: poly.touches_world_bound,
    })
}

/// Computes world-space box/triplanar UVs per vertex using triangle face normals.
pub fn project_box_triplanar_uv(
    vertices: &[[f64; 3]],
    triangles: &[[u32; 3]],
    uv_scale: f64,
) -> Vec<[f64; 2]> {
    let scale = if uv_scale.is_finite() && uv_scale > 0.0 {
        uv_scale
    } else {
        1.0
    };
    let mut accum = vec![[0.0f64; 3]; vertices.len()];
    for &[ia, ib, ic] in triangles {
        let (Some(&a), Some(&b), Some(&c)) = (
            vertices.get(ia as usize),
            vertices.get(ib as usize),
            vertices.get(ic as usize),
        ) else {
            continue;
        };
        let n = cross3(sub3(b, a), sub3(c, a));
        for idx in [ia as usize, ib as usize, ic as usize] {
            accum[idx][0] += n[0];
            accum[idx][1] += n[1];
            accum[idx][2] += n[2];
        }
    }
    vertices
        .iter()
        .enumerate()
        .map(|(i, &p)| triplanar_uv(p, accum[i], scale))
        .collect()
}

/// Resource limits for 3D voxel flood-fill enclosure verification (`ColdBounded`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnclosureBudget {
    /// Target voxel edge length in meters (smaller resolves narrower gaps).
    pub voxel_size_m: f64,
    /// Padding layer thickness around the mesh AABB in voxels (minimum 2).
    pub padding_voxels: usize,
    /// Hard voxel buffer cap (`nx * ny * nz <= max_voxels`).
    pub max_voxels: usize,
    /// Maximum grid cells per coordinate axis.
    pub max_axis: usize,
}

impl Default for EnclosureBudget {
    fn default() -> Self {
        Self {
            voxel_size_m: 0.0625,
            padding_voxels: 2,
            max_voxels: 2_000_000,
            max_axis: 256,
        }
    }
}

/// Optional solid convex brush volume used alongside boundary triangles for solid-slab fill.
#[derive(Debug, Clone)]
pub struct SolidHalfSpaceVolume<'a> {
    pub planes: &'a [HalfSpace3],
    pub bounds_min: [f64; 3],
    pub bounds_max: [f64; 3],
}

/// Output of bounded 3D flood-fill topological enclosure verification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnclosureWitnessReport {
    pub sealed: bool,
    /// Empty when `sealed == true`; ordered interior-seed-to-exterior shortest 3D polyline otherwise.
    pub witness_polyline: Vec<[f64; 3]>,
    pub breach_coordinate: Option<[f64; 3]>,
    pub min_aperture_throat_width_m: Option<f64>,
    pub enclosed_voxel_count: usize,
    pub enclosed_volume_m3: f64,
    pub voxel_size_m: f64,
    pub grid_dims: [usize; 3],
    pub grid_origin_m: [f64; 3],
    pub bfs_hops_to_breach: Option<usize>,
}

/// Errors raised by bounded 3D enclosure flood-fill verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnclosureError {
    EmptyGeometry,
    NoSeeds,
    InvalidBudget,
    SeedOutOfBounds { seed_index: usize },
    SeedInsideSolid { seed_index: usize },
    GridTooLarge { voxels: usize, max_voxels: usize },
    AxisTooLarge { axis: usize, max_axis: usize },
}

impl core::fmt::Display for EnclosureError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyGeometry => write!(f, "enclosure verification requires non-empty geometry"),
            Self::NoSeeds => write!(f, "enclosure verification requires at least one interior seed"),
            Self::InvalidBudget => write!(f, "invalid enclosure flood-fill budget"),
            Self::SeedOutOfBounds { seed_index } => {
                write!(f, "interior seed {seed_index} lies outside bounded enclosure domain")
            }
            Self::SeedInsideSolid { seed_index } => {
                write!(f, "interior seed {seed_index} lies inside solid wall geometry")
            }
            Self::GridTooLarge { voxels, max_voxels } => {
                write!(f, "voxel grid {voxels} exceeds limit {max_voxels}")
            }
            Self::AxisTooLarge { axis, max_axis } => {
                write!(f, "voxel grid axis {axis} exceeds limit {max_axis}")
            }
        }
    }
}

impl std::error::Error for EnclosureError {}

/// Verifies enclosure of `seeds` inside `positions`/`triangles` (plus optional solid brush slabs)
/// via conservative 13-axis SAT solid voxelization and 6-connected BFS flood-fill.
///
/// If interior flood-fill reaches the padded exterior domain boundary through any aperture or seam,
/// returns `sealed = false` with an exact shortest 3D polyline witness path, continuous breach
/// coordinate, and minimum aperture throat width.
pub fn verify_enclosure_flood_fill(
    positions: &[[f64; 3]],
    triangles: &[[u32; 3]],
    solid_volumes: &[SolidHalfSpaceVolume<'_>],
    seeds: &[[f64; 3]],
    budget: EnclosureBudget,
) -> Result<EnclosureWitnessReport, EnclosureError> {
    if triangles.is_empty() && solid_volumes.is_empty() {
        return Err(EnclosureError::EmptyGeometry);
    }
    if seeds.is_empty() {
        return Err(EnclosureError::NoSeeds);
    }
    if !budget.voxel_size_m.is_finite()
        || budget.voxel_size_m <= 1e-5
        || budget.max_voxels == 0
        || budget.max_axis < 8
    {
        return Err(EnclosureError::InvalidBudget);
    }

    let mut geom_min = [f64::INFINITY; 3];
    let mut geom_max = [f64::NEG_INFINITY; 3];
    for &[ia, ib, ic] in triangles {
        for idx in [ia, ib, ic] {
            let p = *positions
                .get(idx as usize)
                .ok_or(EnclosureError::EmptyGeometry)?;
            if !p.iter().all(|v| v.is_finite()) {
                return Err(EnclosureError::EmptyGeometry);
            }
            for k in 0..3 {
                geom_min[k] = geom_min[k].min(p[k]);
                geom_max[k] = geom_max[k].max(p[k]);
            }
        }
    }
    for sv in solid_volumes {
        for k in 0..3 {
            geom_min[k] = geom_min[k].min(sv.bounds_min[k]);
            geom_max[k] = geom_max[k].max(sv.bounds_max[k]);
        }
    }
    for s in seeds {
        if !s.iter().all(|v| v.is_finite()) {
            return Err(EnclosureError::InvalidBudget);
        }
    }
    if !geom_min.iter().all(|v| v.is_finite()) || !geom_max.iter().all(|v| v.is_finite()) {
        return Err(EnclosureError::EmptyGeometry);
    }

    let h = budget.voxel_size_m;
    let pad = budget.padding_voxels.max(2);
    let origin = [
        geom_min[0] - (pad as f64) * h,
        geom_min[1] - (pad as f64) * h,
        geom_min[2] - (pad as f64) * h,
    ];
    let dims = [0, 1, 2].map(|k| {
        let span = (geom_max[k] - geom_min[k]).max(h) + 2.0 * (pad as f64) * h;
        ((span / h).ceil() as usize).max(pad * 2 + 2)
    });
    for &d in &dims {
        if d > budget.max_axis {
            return Err(EnclosureError::AxisTooLarge {
                axis: d,
                max_axis: budget.max_axis,
            });
        }
    }
    let total_voxels = dims[0]
        .checked_mul(dims[1])
        .and_then(|v| v.checked_mul(dims[2]))
        .ok_or(EnclosureError::GridTooLarge {
            voxels: usize::MAX,
            max_voxels: budget.max_voxels,
        })?;
    if total_voxels > budget.max_voxels {
        return Err(EnclosureError::GridTooLarge {
            voxels: total_voxels,
            max_voxels: budget.max_voxels,
        });
    }

    let (nx, ny, nz) = (dims[0], dims[1], dims[2]);
    let idx_of = |ix: usize, iy: usize, iz: usize| -> usize { (iz * ny + iy) * nx + ix };
    let center_of = |ix: usize, iy: usize, iz: usize| -> [f64; 3] {
        [
            origin[0] + (ix as f64 + 0.5) * h,
            origin[1] + (iy as f64 + 0.5) * h,
            origin[2] + (iz as f64 + 0.5) * h,
        ]
    };

    let mut solid = vec![false; total_voxels];
    let half_ext = 0.5 * h + 1e-9;

    // Conservative 13-axis SAT rasterization of all shell triangles.
    for &[ia, ib, ic] in triangles {
        let a = positions[ia as usize];
        let b = positions[ib as usize];
        let c = positions[ic as usize];
        let tmin = [
            a[0].min(b[0]).min(c[0]),
            a[1].min(b[1]).min(c[1]),
            a[2].min(b[2]).min(c[2]),
        ];
        let tmax = [
            a[0].max(b[0]).max(c[0]),
            a[1].max(b[1]).max(c[1]),
            a[2].max(b[2]).max(c[2]),
        ];
        let ix0 = (((tmin[0] - origin[0] - 1e-9) / h).floor().max(0.0) as usize).min(nx - 1);
        let ix1 = (((tmax[0] - origin[0] + 1e-9) / h).floor().max(0.0) as usize).min(nx - 1);
        let iy0 = (((tmin[1] - origin[1] - 1e-9) / h).floor().max(0.0) as usize).min(ny - 1);
        let iy1 = (((tmax[1] - origin[1] + 1e-9) / h).floor().max(0.0) as usize).min(ny - 1);
        let iz0 = (((tmin[2] - origin[2] - 1e-9) / h).floor().max(0.0) as usize).min(nz - 1);
        let iz1 = (((tmax[2] - origin[2] + 1e-9) / h).floor().max(0.0) as usize).min(nz - 1);

        for iz in iz0..=iz1 {
            let cz = origin[2] + (iz as f64 + 0.5) * h;
            for iy in iy0..=iy1 {
                let cy = origin[1] + (iy as f64 + 0.5) * h;
                for ix in ix0..=ix1 {
                    let id = idx_of(ix, iy, iz);
                    if solid[id] {
                        continue;
                    }
                    let cx = origin[0] + (ix as f64 + 0.5) * h;
                    if tri_overlaps_voxel_sat(a, b, c, [cx, cy, cz], [half_ext; 3]) {
                        solid[id] = true;
                    }
                }
            }
        }
    }

    // Optional solid brush interiors fill thick walls completely.
    for sv in solid_volumes {
        let ix0 = (((sv.bounds_min[0] - origin[0]) / h).floor().max(0.0) as usize).min(nx - 1);
        let ix1 = (((sv.bounds_max[0] - origin[0]) / h).ceil().max(0.0) as usize).min(nx - 1);
        let iy0 = (((sv.bounds_min[1] - origin[1]) / h).floor().max(0.0) as usize).min(ny - 1);
        let iy1 = (((sv.bounds_max[1] - origin[1]) / h).ceil().max(0.0) as usize).min(ny - 1);
        let iz0 = (((sv.bounds_min[2] - origin[2]) / h).floor().max(0.0) as usize).min(nz - 1);
        let iz1 = (((sv.bounds_max[2] - origin[2]) / h).ceil().max(0.0) as usize).min(nz - 1);
        for iz in iz0..=iz1 {
            let cz = origin[2] + (iz as f64 + 0.5) * h;
            for iy in iy0..=iy1 {
                let cy = origin[1] + (iy as f64 + 0.5) * h;
                for ix in ix0..=ix1 {
                    let id = idx_of(ix, iy, iz);
                    if solid[id] {
                        continue;
                    }
                    let c = [origin[0] + (ix as f64 + 0.5) * h, cy, cz];
                    if sv.planes.iter().all(|p| p.signed_distance(c) <= 1e-6) {
                        solid[id] = true;
                    }
                }
            }
        }
    }

    const UNVISITED: u32 = u32::MAX;
    const ROOT_PARENT: u32 = u32::MAX - 1;
    let mut parent = vec![UNVISITED; total_voxels];
    let mut dist_hops = vec![u32::MAX; total_voxels];
    let mut queue = VecDeque::new();
    let mut seed_coords_by_voxel: BTreeMap<usize, [f64; 3]> = BTreeMap::new();

    for (seed_index, &s) in seeds.iter().enumerate() {
        let fx = (s[0] - origin[0]) / h;
        let fy = (s[1] - origin[1]) / h;
        let fz = (s[2] - origin[2]) / h;
        if fx < 0.0 || fy < 0.0 || fz < 0.0 {
            return Err(EnclosureError::SeedOutOfBounds { seed_index });
        }
        let ix = fx.floor() as usize;
        let iy = fy.floor() as usize;
        let iz = fz.floor() as usize;
        if ix >= nx || iy >= ny || iz >= nz {
            return Err(EnclosureError::SeedOutOfBounds { seed_index });
        }
        let id = idx_of(ix, iy, iz);
        if solid[id] {
            return Err(EnclosureError::SeedInsideSolid { seed_index });
        }
        if parent[id] == UNVISITED {
            parent[id] = ROOT_PARENT;
            dist_hops[id] = 0;
            seed_coords_by_voxel.insert(id, s);
            queue.push_back(id);
        }
    }

    let mut exit_voxel: Option<usize> = None;
    let mut visited_count = 0usize;
    let dirs: [(isize, isize, isize); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];

    while let Some(cur) = queue.pop_front() {
        visited_count += 1;
        let cz = cur / (nx * ny);
        let rem = cur % (nx * ny);
        let cy = rem / nx;
        let cx = rem % nx;

        if cx == 0 || cx == nx - 1 || cy == 0 || cy == ny - 1 || cz == 0 || cz == nz - 1 {
            exit_voxel = Some(cur);
            break;
        }

        let next_d = dist_hops[cur] + 1;
        for (dx, dy, dz) in dirs {
            let nx_i = cx as isize + dx;
            let ny_i = cy as isize + dy;
            let nz_i = cz as isize + dz;
            if nx_i < 0
                || ny_i < 0
                || nz_i < 0
                || nx_i >= nx as isize
                || ny_i >= ny as isize
                || nz_i >= nz as isize
            {
                continue;
            }
            let nb = idx_of(nx_i as usize, ny_i as usize, nz_i as usize);
            if solid[nb] || parent[nb] != UNVISITED {
                continue;
            }
            parent[nb] = cur as u32;
            dist_hops[nb] = next_d;
            queue.push_back(nb);
        }
    }

    let Some(exit_id) = exit_voxel else {
        let vol = (visited_count as f64) * h * h * h;
        return Ok(EnclosureWitnessReport {
            sealed: true,
            witness_polyline: Vec::new(),
            breach_coordinate: None,
            min_aperture_throat_width_m: None,
            enclosed_voxel_count: visited_count,
            enclosed_volume_m3: vol,
            voxel_size_m: h,
            grid_dims: dims,
            grid_origin_m: origin,
            bfs_hops_to_breach: None,
        });
    };

    let hops = dist_hops[exit_id] as usize;
    let mut rev_voxels = Vec::new();
    let mut cursor = exit_id;
    loop {
        rev_voxels.push(cursor);
        let p = parent[cursor];
        if p == ROOT_PARENT || p == UNVISITED {
            break;
        }
        cursor = p as usize;
    }
    rev_voxels.reverse();

    let voxel_coords = |id: usize| -> [usize; 3] {
        let z = id / (nx * ny);
        let r = id % (nx * ny);
        [r % nx, r / nx, z]
    };

    // Conservative supercover 3D line-of-sight string pulling inside FREE voxels.
    let mut shortened: Vec<usize> = Vec::new();
    let mut anchor_idx = 0usize;
    shortened.push(rev_voxels[0]);
    while anchor_idx + 1 < rev_voxels.len() {
        let start_c = voxel_coords(rev_voxels[anchor_idx]);
        let mut furthest = anchor_idx + 1;
        for probe in (anchor_idx + 2..rev_voxels.len()).rev() {
            let end_c = voxel_coords(rev_voxels[probe]);
            if supercover_line_free(start_c, end_c, nx, ny, nz, &solid) {
                furthest = probe;
                break;
            }
        }
        shortened.push(rev_voxels[furthest]);
        anchor_idx = furthest;
    }

    let mut witness_polyline: Vec<[f64; 3]> = shortened
        .iter()
        .enumerate()
        .map(|(i, &vid)| {
            if i == 0 {
                if let Some(&exact_seed) = seed_coords_by_voxel.get(&vid) {
                    return exact_seed;
                }
            }
            let [ix, iy, iz] = voxel_coords(vid);
            center_of(ix, iy, iz)
        })
        .collect();
    if witness_polyline.len() == 1 {
        let [ix, iy, iz] = voxel_coords(exit_id);
        witness_polyline.push(center_of(ix, iy, iz));
    }

    let geom_aabb = Aabb::new(
        Point3::new(geom_min[0] - h, geom_min[1] - h, geom_min[2] - h),
        Point3::new(geom_max[0] + h, geom_max[1] + h, geom_max[2] + h),
    );
    let (breach_coordinate, min_aperture_throat_width_m) =
        estimate_breach_throat(&witness_polyline, positions, triangles, &geom_aabb, h);

    Ok(EnclosureWitnessReport {
        sealed: false,
        witness_polyline,
        breach_coordinate,
        min_aperture_throat_width_m,
        enclosed_voxel_count: 0,
        enclosed_volume_m3: 0.0,
        voxel_size_m: h,
        grid_dims: dims,
        grid_origin_m: origin,
        bfs_hops_to_breach: Some(hops),
    })
}

fn estimate_breach_throat(
    polyline: &[[f64; 3]],
    positions: &[[f64; 3]],
    triangles: &[[u32; 3]],
    geom_aabb: &Aabb,
    voxel_h: f64,
) -> (Option<[f64; 3]>, Option<f64>) {
    if polyline.len() < 2 || triangles.is_empty() {
        return (polyline.first().copied(), None);
    }

    let step = (voxel_h * 0.25).clamp(0.01, 0.05);
    let mut best_throat = f64::INFINITY;
    let mut best_coord: Option<[f64; 3]> = None;
    let mut fallback_min_dist = f64::INFINITY;
    let mut fallback_coord: Option<[f64; 3]> = None;

    for seg in polyline.windows(2) {
        let p0 = seg[0];
        let p1 = seg[1];
        let d = sub3(p1, p0);
        let seg_len = norm3(d);
        if seg_len <= 1e-12 {
            continue;
        }
        let tangent = [d[0] / seg_len, d[1] / seg_len, d[2] / seg_len];
        let (u, v) = plane_basis(tangent);
        let n_steps = ((seg_len / step).ceil() as usize).clamp(1, 512);

        for k in 0..=n_steps {
            let t = (k as f64) / (n_steps as f64);
            let q = [
                p0[0] + t * d[0],
                p0[1] + t * d[1],
                p0[2] + t * d[2],
            ];
            let qp = Point3::new(q[0], q[1], q[2]);
            if !geom_aabb.contains_point(qp) {
                continue;
            }

            let min_mesh_d = min_point_to_triangles_dist(qp, positions, triangles);
            if min_mesh_d < fallback_min_dist {
                fallback_min_dist = min_mesh_d;
                fallback_coord = Some(q);
            }

            // Probe 16 opposing directions in the cross-sectional plane orthogonal to travel.
            let mut local_best_span = f64::INFINITY;
            let mut local_centered = q;
            for r in 0..16 {
                let angle = std::f64::consts::PI * (r as f64) / 16.0;
                let (sa, ca) = angle.sin_cos();
                let dir = [
                    ca * u[0] + sa * v[0],
                    ca * u[1] + sa * v[1],
                    ca * u[2] + sa * v[2],
                ];
                let t_pos = ray_first_hit(q, dir, positions, triangles);
                let t_neg = ray_first_hit(q, [-dir[0], -dir[1], -dir[2]], positions, triangles);
                if let (Some(tp), Some(tn)) = (t_pos, t_neg) {
                    let span = tp + tn;
                    if span < local_best_span {
                        local_best_span = span;
                        let shift = 0.5 * (tp - tn);
                        local_centered = [
                            q[0] + shift * dir[0],
                            q[1] + shift * dir[1],
                            q[2] + shift * dir[2],
                        ];
                    }
                }
            }
            if local_best_span.is_finite() && local_best_span < best_throat {
                best_throat = local_best_span;
                best_coord = Some(local_centered);
            }
        }
    }

    if best_throat.is_finite() {
        (best_coord, Some(best_throat))
    } else if fallback_min_dist.is_finite() {
        (fallback_coord, Some(2.0 * fallback_min_dist))
    } else {
        (polyline.get(polyline.len() / 2).copied(), None)
    }
}

fn min_point_to_triangles_dist(p: Point3, positions: &[[f64; 3]], triangles: &[[u32; 3]]) -> f64 {
    let mut best_sq = f64::INFINITY;
    for &[ia, ib, ic] in triangles {
        let [a, b, c] = [ia, ib, ic].map(|i| {
            let v = positions[i as usize];
            Point3::new(v[0], v[1], v[2])
        });
        let d2 = point_triangle_distance_sq_3d(p, a, b, c);
        if d2 < best_sq {
            best_sq = d2;
        }
    }
    best_sq.sqrt()
}

fn ray_first_hit(
    origin: [f64; 3],
    dir: [f64; 3],
    positions: &[[f64; 3]],
    triangles: &[[u32; 3]],
) -> Option<f64> {
    let o = Point3::new(origin[0], origin[1], origin[2]);
    let d = Point3::new(dir[0], dir[1], dir[2]);
    let mut best_t = f64::INFINITY;
    for &[ia, ib, ic] in triangles {
        let [a, b, c] = [ia, ib, ic].map(|i| {
            let v = positions[i as usize];
            Point3::new(v[0], v[1], v[2])
        });
        if let RayTriangleResult::Hit(hit) = ray_triangle_intersect_3d(o, d, a, b, c) {
            if hit.t > 1e-6 && hit.t < best_t {
                best_t = hit.t;
            }
        }
    }
    best_t.is_finite().then_some(best_t)
}

fn supercover_line_free(
    a: [usize; 3],
    b: [usize; 3],
    nx: usize,
    ny: usize,
    nz: usize,
    solid: &[bool],
) -> bool {
    let idx_of = |x: usize, y: usize, z: usize| -> usize { (z * ny + y) * nx + x };
    if solid[idx_of(a[0], a[1], a[2])] || solid[idx_of(b[0], b[1], b[2])] {
        return false;
    }
    let dx = (b[0] as isize - a[0] as isize).abs();
    let dy = (b[1] as isize - a[1] as isize).abs();
    let dz = (b[2] as isize - a[2] as isize).abs();
    let steps = (dx.max(dy).max(dz) * 3).max(1) as usize;
    for s in 0..=steps {
        let u = (s as f64) / (steps as f64);
        for offset in [-0.25f64, 0.0, 0.25] {
            let t = (u + offset / (steps as f64)).clamp(0.0, 1.0);
            let px = (a[0] as f64 + 0.5) * (1.0 - t) + (b[0] as f64 + 0.5) * t;
            let py = (a[1] as f64 + 0.5) * (1.0 - t) + (b[1] as f64 + 0.5) * t;
            let pz = (a[2] as f64 + 0.5) * (1.0 - t) + (b[2] as f64 + 0.5) * t;
            for jz in [(pz - 1e-4).floor(), (pz + 1e-4).floor()] {
                for jy in [(py - 1e-4).floor(), (py + 1e-4).floor()] {
                    for jx in [(px - 1e-4).floor(), (px + 1e-4).floor()] {
                        if jx < 0.0 || jy < 0.0 || jz < 0.0 {
                            return false;
                        }
                        let (ix, iy, iz) = (jx as usize, jy as usize, jz as usize);
                        if ix >= nx || iy >= ny || iz >= nz || solid[idx_of(ix, iy, iz)] {
                            return false;
                        }
                    }
                }
            }
        }
    }
    true
}

/// 13-axis Separating Axis Theorem overlap check between triangle `(a, b, c)` and AABB `(center, ext)`.
fn tri_overlaps_voxel_sat(
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
    center: [f64; 3],
    ext: [f64; 3],
) -> bool {
    let v0 = sub3(a, center);
    let v1 = sub3(b, center);
    let v2 = sub3(c, center);

    for axis in 0..3 {
        let lo = v0[axis].min(v1[axis]).min(v2[axis]);
        let hi = v0[axis].max(v1[axis]).max(v2[axis]);
        if hi < -ext[axis] || lo > ext[axis] {
            return false;
        }
    }

    let f0 = sub3(v1, v0);
    let f1 = sub3(v2, v1);
    let f2 = sub3(v0, v2);

    let normal = cross3(f0, f1);
    let plane_r = ext[0] * normal[0].abs() + ext[1] * normal[1].abs() + ext[2] * normal[2].abs();
    let plane_d = dot3(normal, v0).abs();
    if plane_d > plane_r {
        return false;
    }

    let edges = [f0, f1, f2];
    for edge in edges {
        // e_x × edge = (0, -edge.z, edge.y)
        let ax0 = [0.0, -edge[2], edge[1]];
        if sat_axis_separated(ax0, v0, v1, v2, ext) {
            return false;
        }
        // e_y × edge = (edge.z, 0, -edge.x)
        let ax1 = [edge[2], 0.0, -edge[0]];
        if sat_axis_separated(ax1, v0, v1, v2, ext) {
            return false;
        }
        // e_z × edge = (-edge.y, edge.x, 0)
        let ax2 = [-edge[1], edge[0], 0.0];
        if sat_axis_separated(ax2, v0, v1, v2, ext) {
            return false;
        }
    }

    true
}

#[inline]
fn sat_axis_separated(
    axis: [f64; 3],
    v0: [f64; 3],
    v1: [f64; 3],
    v2: [f64; 3],
    ext: [f64; 3],
) -> bool {
    if dot3(axis, axis) < 1e-24 {
        return false;
    }
    let p0 = dot3(axis, v0);
    let p1 = dot3(axis, v1);
    let p2 = dot3(axis, v2);
    let r = ext[0] * axis[0].abs() + ext[1] * axis[1].abs() + ext[2] * axis[2].abs();
    let lo = p0.min(p1).min(p2);
    let hi = p0.max(p1).max(p2);
    lo > r || hi < -r
}

fn initial_world_box(b: f64) -> Vec<ClipFace> {
    let v = [
        [-b, -b, -b],
        [b, -b, -b],
        [b, b, -b],
        [-b, b, -b],
        [-b, -b, b],
        [b, -b, b],
        [b, b, b],
        [-b, b, b],
    ];
    vec![
        ClipFace {
            plane: HalfSpace3::new([1.0, 0.0, 0.0], b),
            ring: vec![v[1], v[2], v[6], v[5]],
        },
        ClipFace {
            plane: HalfSpace3::new([-1.0, 0.0, 0.0], b),
            ring: vec![v[4], v[7], v[3], v[0]],
        },
        ClipFace {
            plane: HalfSpace3::new([0.0, 1.0, 0.0], b),
            ring: vec![v[3], v[7], v[6], v[2]],
        },
        ClipFace {
            plane: HalfSpace3::new([0.0, -1.0, 0.0], b),
            ring: vec![v[0], v[1], v[5], v[4]],
        },
        ClipFace {
            plane: HalfSpace3::new([0.0, 0.0, 1.0], b),
            ring: vec![v[4], v[5], v[6], v[7]],
        },
        ClipFace {
            plane: HalfSpace3::new([0.0, 0.0, -1.0], b),
            ring: vec![v[0], v[3], v[2], v[1]],
        },
    ]
}

fn clip_polygon_with_plane(
    ring: &[[f64; 3]],
    plane: HalfSpace3,
    eps: f64,
    cap_points: &mut Vec<[f64; 3]>,
) -> Option<Vec<[f64; 3]>> {
    if ring.len() < 3 {
        return None;
    }
    let n = ring.len();
    let dists: Vec<f64> = ring.iter().map(|&p| plane.signed_distance(p)).collect();
    let mut out = Vec::with_capacity(n + 2);

    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (ring[i], ring[j]);
        let (sa, sb) = (dists[i], dists[j]);
        let in_a = sa <= eps;
        let in_b = sb <= eps;

        if in_a {
            out.push(a);
            if sa.abs() <= eps {
                cap_points.push(a);
            }
        }
        if in_a ^ in_b {
            let cut = canonical_edge_plane_intersection(a, sa, b, sb);
            out.push(cut);
            cap_points.push(cut);
        }
    }

    let cleaned = dedup_ring(&out, eps);
    if cleaned.len() < 3 || ring_area_sq(&cleaned) <= eps * eps * eps * eps {
        None
    } else {
        Some(cleaned)
    }
}

#[inline]
fn canonical_edge_plane_intersection(a: [f64; 3], sa: f64, b: [f64; 3], sb: f64) -> [f64; 3] {
    let (p0, s0, p1, s1) = if cmp_vec3(a, b) != Ordering::Greater {
        (a, sa, b, sb)
    } else {
        (b, sb, a, sa)
    };
    let denom = s0 - s1;
    let t = if denom.abs() > 1e-18 {
        (s0 / denom).clamp(0.0, 1.0)
    } else {
        0.5
    };
    [
        p0[0] + t * (p1[0] - p0[0]),
        p0[1] + t * (p1[1] - p0[1]),
        p0[2] + t * (p1[2] - p0[2]),
    ]
}

fn build_cap_polygon(
    plane: HalfSpace3,
    raw_points: &[[f64; 3]],
    eps: f64,
) -> Option<Vec<[f64; 3]>> {
    let eps2 = eps * eps;
    let mut unique: Vec<[f64; 3]> = Vec::new();
    for &p in raw_points {
        if !unique.iter().any(|&q| dist3_sq(p, q) <= eps2) {
            unique.push(p);
        }
    }
    if unique.len() < 3 {
        return None;
    }

    let mut center = [0.0; 3];
    for &p in &unique {
        center[0] += p[0];
        center[1] += p[1];
        center[2] += p[2];
    }
    let inv = 1.0 / (unique.len() as f64);
    center = [center[0] * inv, center[1] * inv, center[2] * inv];

    let (u, v) = plane_basis(plane.normal);
    let mut pts_2d: Vec<(usize, [f64; 2])> = unique
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let d = sub3(p, center);
            (i, [dot3(d, u), dot3(d, v)])
        })
        .collect();

    pts_2d.sort_by(|a, b| {
        a.1[0]
            .total_cmp(&b.1[0])
            .then_with(|| a.1[1].total_cmp(&b.1[1]))
    });

    let hull = andrew_convex_hull(&pts_2d, eps * 0.01);
    if hull.len() < 3 {
        return None;
    }
    let ring: Vec<[f64; 3]> = hull.into_iter().map(|idx| unique[idx]).collect();
    let cleaned = dedup_ring(&ring, eps);
    if cleaned.len() < 3 || ring_area_sq(&cleaned) <= eps2 * eps2 {
        None
    } else {
        Some(cleaned)
    }
}

fn andrew_convex_hull(sorted: &[(usize, [f64; 2])], cross_eps: f64) -> Vec<usize> {
    if sorted.len() < 3 {
        return Vec::new();
    }
    let cross2 = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| -> f64 {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut lower: Vec<(usize, [f64; 2])> = Vec::with_capacity(sorted.len());
    for &p in sorted {
        while lower.len() >= 2
            && cross2(lower[lower.len() - 2].1, lower[lower.len() - 1].1, p.1) <= cross_eps
        {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<(usize, [f64; 2])> = Vec::with_capacity(sorted.len());
    for &p in sorted.iter().rev() {
        while upper.len() >= 2
            && cross2(upper[upper.len() - 2].1, upper[upper.len() - 1].1, p.1) <= cross_eps
        {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower.into_iter().map(|(i, _)| i).collect()
}

fn finalize_polyhedron(
    faces: Vec<ClipFace>,
    budget: &HalfSpaceBudget,
) -> Result<ConvexPolyhedron3D, HalfSpaceError> {
    let eps = budget.epsilon_m;
    let eps2 = eps * eps;
    let bucket_size = (eps * 8.0).max(1e-7);

    let mut vertices: Vec<[f64; 3]> = Vec::new();
    let mut grid: BTreeMap<(i64, i64, i64), Vec<u32>> = BTreeMap::new();
    let mut polygons: Vec<Vec<u32>> = Vec::with_capacity(faces.len());
    let mut face_planes: Vec<HalfSpace3> = Vec::with_capacity(faces.len());

    let weld_vertex = |p: [f64; 3],
                       verts: &mut Vec<[f64; 3]>,
                       map: &mut BTreeMap<(i64, i64, i64), Vec<u32>>|
     -> Result<u32, HalfSpaceError> {
        let bx = (p[0] / bucket_size).floor() as i64;
        let by = (p[1] / bucket_size).floor() as i64;
        let bz = (p[2] / bucket_size).floor() as i64;
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if let Some(bucket) = map.get(&(bx + dx, by + dy, bz + dz)) {
                        for &idx in bucket {
                            if dist3_sq(verts[idx as usize], p) <= eps2 {
                                return Ok(idx);
                            }
                        }
                    }
                }
            }
        }
        if verts.len() >= budget.max_vertices {
            return Err(HalfSpaceError::CapacityExceeded("vertices"));
        }
        let id = verts.len() as u32;
        verts.push(p);
        map.entry((bx, by, bz)).or_default().push(id);
        Ok(id)
    };

    for f in faces {
        let mut ring_ids = Vec::with_capacity(f.ring.len());
        for p in f.ring {
            let id = weld_vertex(p, &mut vertices, &mut grid)?;
            if ring_ids.last().copied() != Some(id) {
                ring_ids.push(id);
            }
        }
        if ring_ids.len() > 1 && ring_ids.first() == ring_ids.last() {
            ring_ids.pop();
        }
        if ring_ids.len() >= 3 {
            polygons.push(ring_ids);
            face_planes.push(f.plane);
        }
    }

    if polygons.len() < 4 || vertices.len() < 4 {
        return Err(HalfSpaceError::EmptyIntersection);
    }

    // Conformal edge pass: split any edge that passes across an interior vertex from an adjacent face.
    let mut face_had_split = vec![false; polygons.len()];
    let vert_count_before_split = vertices.len();
    for ring_idx in 0..polygons.len() {
        let ring = &polygons[ring_idx];
        let mut rebuilt = Vec::with_capacity(ring.len());
        for e in 0..ring.len() {
            let va = ring[e];
            let vb = ring[(e + 1) % ring.len()];
            rebuilt.push(va);
            let pa = vertices[va as usize];
            let pb = vertices[vb as usize];
            let ab = sub3(pb, pa);
            let ab_len_sq = dot3(ab, ab);
            if ab_len_sq <= eps2 {
                continue;
            }
            let mut mids: Vec<(f64, u32)> = Vec::new();
            for (cand_i, &pc) in vertices[..vert_count_before_split].iter().enumerate() {
                let vc = cand_i as u32;
                if vc == va || vc == vb {
                    continue;
                }
                let t = dot3(sub3(pc, pa), ab) / ab_len_sq;
                if t > 1e-6 && t < 1.0 - 1e-6 {
                    let d2 = point_segment_distance_sq_3d(
                        Point3::new(pc[0], pc[1], pc[2]),
                        Point3::new(pa[0], pa[1], pa[2]),
                        Point3::new(pb[0], pb[1], pb[2]),
                    );
                    if d2 <= eps2 {
                        mids.push((t, vc));
                    }
                }
            }
            if !mids.is_empty() {
                mids.sort_by(|x, y| x.0.total_cmp(&y.0));
                face_had_split[ring_idx] = true;
                for (_, vc) in mids {
                    if rebuilt.last().copied() != Some(vc) {
                        rebuilt.push(vc);
                    }
                }
            }
        }
        polygons[ring_idx] = rebuilt;
    }

    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for (ring_idx, ring) in polygons.iter().enumerate() {
        if ring.len() < 3 {
            continue;
        }
        if face_had_split[ring_idx] {
            let mut c = [0.0; 3];
            for &vi in ring {
                let p = vertices[vi as usize];
                c[0] += p[0];
                c[1] += p[1];
                c[2] += p[2];
            }
            let inv = 1.0 / (ring.len() as f64);
            let center = [c[0] * inv, c[1] * inv, c[2] * inv];
            if vertices.len() >= budget.max_vertices {
                return Err(HalfSpaceError::CapacityExceeded("vertices"));
            }
            let c_idx = vertices.len() as u32;
            vertices.push(center);
            for k in 0..ring.len() {
                triangles.push([c_idx, ring[k], ring[(k + 1) % ring.len()]]);
            }
        } else {
            for k in 1..ring.len() - 1 {
                triangles.push([ring[0], ring[k], ring[k + 1]]);
            }
        }
    }

    if triangles.len() < 4 {
        return Err(HalfSpaceError::EmptyIntersection);
    }

    let bound_lim = budget.world_bound_m - 1e-4;
    let touches_world_bound = vertices
        .iter()
        .any(|p| p[0].abs() >= bound_lim || p[1].abs() >= bound_lim || p[2].abs() >= bound_lim);
    if budget.reject_unbounded && touches_world_bound {
        return Err(HalfSpaceError::Unbounded);
    }

    let p3: Vec<Point3> = vertices
        .iter()
        .map(|&[x, y, z]| Point3::new(x, y, z))
        .collect();
    let mut vol = signed_volume(&p3, &triangles)
        .map_err(|e| HalfSpaceError::TopologyFailed(format!("{e:?}")))?;
    if vol < 0.0 {
        for tri in &mut triangles {
            tri.swap(1, 2);
        }
        for ring in &mut polygons {
            ring.reverse();
        }
        vol = -vol;
    }
    if vol <= eps * eps * eps {
        return Err(HalfSpaceError::EmptyIntersection);
    }
    let area = surface_area(&p3, &triangles)
        .map_err(|e| HalfSpaceError::TopologyFailed(format!("{e:?}")))?;

    let mut edges = vec![HalfEdge::default(); triangles.len() * 3];
    let mut slots = vec![EdgeSlot::default(); required_edge_slots(triangles.len())];
    let topo = build_triangle_half_edges(vertices.len() as u32, &triangles, &mut edges, &mut slots)
        .map_err(|e| HalfSpaceError::TopologyFailed(format!("{e:?}")))?;
    let mut labels = vec![0u32; triangles.len()];
    let mut queue = vec![0u32; triangles.len()];
    let mut visited = vec![false; edges.len()];
    let conn: ConnectivitySummary = compute_connectivity(
        vertices.len() as u32,
        triangles.len() as u32,
        &edges,
        &mut labels,
        &mut queue,
        &mut visited,
    )
    .map_err(|e| HalfSpaceError::TopologyFailed(format!("{e:?}")))?;

    let (bounds_min, bounds_max, centroid) = compute_bounds_and_centroid(&vertices);

    Ok(ConvexPolyhedron3D {
        vertices,
        polygons,
        face_planes,
        triangles,
        volume_m3: vol,
        surface_area_m2: area,
        bounds_min,
        bounds_max,
        centroid,
        euler_characteristic: conn.euler_characteristic,
        edge_count: conn.edge_count,
        boundary_half_edges: topo.boundary_half_edges,
        watertight: topo.boundary_half_edges == 0 && conn.euler_characteristic == 2,
        touches_world_bound,
    })
}

fn compute_bounds_and_centroid(vertices: &[[f64; 3]]) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut sum = [0.0; 3];
    for &p in vertices {
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
            sum[k] += p[k];
        }
    }
    let inv = if vertices.is_empty() {
        0.0
    } else {
        1.0 / (vertices.len() as f64)
    };
    (min, max, [sum[0] * inv, sum[1] * inv, sum[2] * inv])
}

fn dedup_ring(ring: &[[f64; 3]], eps: f64) -> Vec<[f64; 3]> {
    let eps2 = eps * eps;
    let mut out: Vec<[f64; 3]> = Vec::with_capacity(ring.len());
    for &p in ring {
        if out.last().is_none_or(|&q| dist3_sq(p, q) > eps2) {
            out.push(p);
        }
    }
    while out.len() > 1 && dist3_sq(out[0], out[out.len() - 1]) <= eps2 {
        out.pop();
    }
    out
}

fn ring_area_sq(ring: &[[f64; 3]]) -> f64 {
    if ring.len() < 3 {
        return 0.0;
    }
    let mut n = [0.0; 3];
    for k in 1..ring.len() - 1 {
        let c = cross3(sub3(ring[k], ring[0]), sub3(ring[k + 1], ring[0]));
        n[0] += c[0];
        n[1] += c[1];
        n[2] += c[2];
    }
    0.25 * dot3(n, n)
}

#[inline]
fn triplanar_uv(p: [f64; 3], n: [f64; 3], scale: f64) -> [f64; 2] {
    let (ax, ay, az) = (n[0].abs(), n[1].abs(), n[2].abs());
    if ax >= ay && ax >= az {
        [p[2] * scale, p[1] * scale]
    } else if ay >= ax && ay >= az {
        [p[0] * scale, p[2] * scale]
    } else {
        [p[0] * scale, p[1] * scale]
    }
}

#[inline]
fn plane_basis(n: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let ref_axis = if n[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = normalize3(cross3(ref_axis, n));
    let v = cross3(n, u);
    (u, v)
}

#[inline]
fn cmp_vec3(a: [f64; 3], b: [f64; 3]) -> Ordering {
    a[0].total_cmp(&b[0])
        .then_with(|| a[1].total_cmp(&b[1]))
        .then_with(|| a[2].total_cmp(&b[2]))
}

#[inline]
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn norm3(a: [f64; 3]) -> f64 {
    dot3(a, a).sqrt()
}

#[inline]
fn normalize3(a: [f64; 3]) -> [f64; 3] {
    let l = norm3(a);
    if l > 1e-18 {
        [a[0] / l, a[1] / l, a[2] / l]
    } else {
        [1.0, 0.0, 0.0]
    }
}

#[inline]
fn dist3_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = sub3(a, b);
    dot3(d, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_planes(min: [f64; 3], max: [f64; 3]) -> [HalfSpace3; 6] {
        [
            HalfSpace3::new([1.0, 0.0, 0.0], max[0]),
            HalfSpace3::new([-1.0, 0.0, 0.0], -min[0]),
            HalfSpace3::new([0.0, 1.0, 0.0], max[1]),
            HalfSpace3::new([0.0, -1.0, 0.0], -min[1]),
            HalfSpace3::new([0.0, 0.0, 1.0], max[2]),
            HalfSpace3::new([0.0, 0.0, -1.0], -min[2]),
        ]
    }

    fn append_box_tris(
        positions: &mut Vec<[f64; 3]>,
        triangles: &mut Vec<[u32; 3]>,
        min: [f64; 3],
        max: [f64; 3],
    ) {
        let poly = compile_halfspace_convex_3d(&box_planes(min, max), HalfSpaceBudget::default())
            .expect("valid box");
        let base = positions.len() as u32;
        positions.extend_from_slice(&poly.vertices);
        for &[a, b, c] in &poly.triangles {
            triangles.push([base + a, base + b, base + c]);
        }
    }

    #[test]
    fn box_and_sloped_ramp_compile_watertight_with_euler_two() {
        let room_wall =
            compile_halfspace_convex_3d(&box_planes([0.0, 0.0, 0.0], [4.0, 3.0, 0.5]), HalfSpaceBudget::default())
                .unwrap();
        assert!(room_wall.watertight);
        assert_eq!(room_wall.euler_characteristic, 2);
        assert_eq!(room_wall.boundary_half_edges, 0);
        assert!((room_wall.volume_m3 - 6.0).abs() < 1e-9);
        assert!((room_wall.surface_area_m2 - (2.0 * (4.0 * 3.0 + 4.0 * 0.5 + 3.0 * 0.5))).abs() < 1e-9);

        // Ramp: x in [0, 4], y >= 0, z in [0, 2], sloped plane y <= 0.5 * x (i.e. (-0.5, 1, 0)·x <= 0).
        let ramp_planes = [
            HalfSpace3::new([-1.0, 0.0, 0.0], 0.0),
            HalfSpace3::new([1.0, 0.0, 0.0], 4.0),
            HalfSpace3::new([0.0, -1.0, 0.0], 0.0),
            HalfSpace3::new([0.0, 0.0, -1.0], 0.0),
            HalfSpace3::new([0.0, 0.0, 1.0], 2.0),
            HalfSpace3::new([-0.5, 1.0, 0.0], 0.0),
        ];
        let ramp = compile_halfspace_convex_3d(&ramp_planes, HalfSpaceBudget::default()).unwrap();
        assert!(ramp.watertight);
        assert_eq!(ramp.euler_characteristic, 2);
        assert_eq!(ramp.boundary_half_edges, 0);
        // Area of right-triangle profile = 0.5 * 4 * 2 = 4 m^2, extruded 2 m in Z -> 8 m^3.
        assert!((ramp.volume_m3 - 8.0).abs() < 1e-9);

        let split = ramp.to_split_render_mesh(0.5);
        assert_eq!(split.positions.len(), split.normals.len());
        assert_eq!(split.positions.len(), split.uvs.len());
        assert!(!split.triangles.is_empty());
    }

    #[test]
    fn symmetry_mirror_and_reject_empty_or_unbounded() {
        let half = box_planes([0.0, 0.0, 0.0], [2.0, 1.0, 1.0]);
        let mirror = HalfSpace3::new([1.0, 0.0, 0.0], 3.0);
        let mirrored_planes = mirror_halfspaces_across_plane(&half, mirror).unwrap();
        let mirrored = compile_halfspace_convex_3d(&mirrored_planes, HalfSpaceBudget::default()).unwrap();
        assert!(mirrored.watertight);
        assert_eq!(mirrored.euler_characteristic, 2);
        assert!((mirrored.bounds_min[0] - 4.0).abs() < 1e-9);
        assert!((mirrored.bounds_max[0] - 6.0).abs() < 1e-9);

        let poly = compile_halfspace_convex_3d(&half, HalfSpaceBudget::default()).unwrap();
        let poly_m = mirror_polyhedron_across_plane(&poly, mirror).unwrap();
        assert!((poly_m.volume_m3 - poly.volume_m3).abs() < 1e-9);
        assert!((poly_m.bounds_min[0] - 4.0).abs() < 1e-9);

        let empty = [
            HalfSpace3::new([1.0, 0.0, 0.0], 1.0),
            HalfSpace3::new([-1.0, 0.0, 0.0], -2.0),
        ];
        assert_eq!(
            compile_halfspace_convex_3d(&empty, HalfSpaceBudget::default()),
            Err(HalfSpaceError::EmptyIntersection)
        );

        let open = [
            HalfSpace3::new([-1.0, 0.0, 0.0], 0.0),
            HalfSpace3::new([0.0, -1.0, 0.0], 0.0),
        ];
        let mut strict = HalfSpaceBudget::default();
        strict.reject_unbounded = true;
        assert_eq!(
            compile_halfspace_convex_3d(&open, strict),
            Err(HalfSpaceError::Unbounded)
        );
    }

    #[test]
    fn sealed_room_passes_and_quarter_meter_gap_emits_shortest_witness() {
        let build_room = |gap_m: f64| -> (Vec<[f64; 3]>, Vec<[u32; 3]>) {
            let mut pos = Vec::new();
            let mut tris = Vec::new();
            // Interior air cavity: x in [0.2, 3.8], y in [0.2, 2.8], z in [0.2, 3.8]
            append_box_tris(&mut pos, &mut tris, [0.0, 0.0, 0.0], [4.0, 0.2, 4.0]); // Floor
            append_box_tris(&mut pos, &mut tris, [0.0, 2.8, 0.0], [4.0, 3.0, 4.0]); // Ceiling
            append_box_tris(&mut pos, &mut tris, [0.0, 0.2, 0.0], [4.0, 2.8, 0.2]); // North
            append_box_tris(&mut pos, &mut tris, [0.0, 0.2, 3.8], [4.0, 2.8, 4.0]); // South
            append_box_tris(&mut pos, &mut tris, [0.0, 0.2, 0.2], [0.2, 2.8, 3.8]); // West
            if gap_m <= 0.0 {
                append_box_tris(&mut pos, &mut tris, [3.8, 0.2, 0.2], [4.0, 2.8, 3.8]); // Sealed East
            } else {
                // Intentional full-height vertical gap centered at z = 2.0 on East wall
                let half_gap = 0.5 * gap_m;
                append_box_tris(&mut pos, &mut tris, [3.8, 0.2, 0.2], [4.0, 2.8, 2.0 - half_gap]);
                append_box_tris(&mut pos, &mut tris, [3.8, 0.2, 2.0 + half_gap], [4.0, 2.8, 3.8]);
            }
            (pos, tris)
        };

        let budget = EnclosureBudget {
            voxel_size_m: 0.08,
            ..EnclosureBudget::default()
        };

        let (sealed_pos, sealed_tris) = build_room(0.0);
        let ok = verify_enclosure_flood_fill(&sealed_pos, &sealed_tris, &[], &[[2.0, 1.5, 2.0]], budget)
            .unwrap();
        assert!(ok.sealed);
        assert!(ok.witness_polyline.is_empty());
        assert!(ok.enclosed_volume_m3 > 20.0);

        let (leak_pos, leak_tris) = build_room(0.25);
        let breach = verify_enclosure_flood_fill(&leak_pos, &leak_tris, &[], &[[2.0, 1.5, 2.0]], budget)
            .unwrap();
        assert!(!breach.sealed);
        assert!(breach.witness_polyline.len() >= 2);
        let bc = breach.breach_coordinate.expect("breach coordinate");
        assert!((bc[2] - 2.0).abs() < 0.2, "breach z should sit inside gap: {bc:?}");
        let throat = breach.min_aperture_throat_width_m.expect("throat width");
        assert!((throat - 0.25).abs() < 0.05, "expected ~0.25m gap, got {throat}");
    }
}
