// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Pure computational geometry library for QualiaDB.
//!
//! Host-bound adapters touching `container_10d`, `render`, `wgsl_forge`, or
//! `allocation_counter` remain in
//! `qualia-core-db::specialized_libs::computational_geometry`, which
//! re-exports this crate with 100% path compatibility.

#[cfg(test)]
pub mod test_alloc;

/// P13.5 — Advancing-front surface (2-D) and volume (3-D) meshing with
/// deterministic shortest-edge/face-first ordering, self-crossing guards,
/// and typed obstructions.
pub mod advancing_front;
pub mod alpha_shape;
/// P13.8 - Anisotropic remeshing with crease/feature preservation and
/// BVH-pruned surface projection.
pub mod anisotropic_remesh;
/// P12.6 — Radial sort and Weiler 3-D arrangement model.
pub mod arrangement_3d;
/// P11.8 — Arrangements, point-line duality, and topological sweep.
pub mod arrangements;
/// P10.7 — Benchmark + adversarial corpus baseline (versioned corpora,
/// reproducible latency/allocation/hash reports).
pub mod benchmark_corpus;
/// P11.2 — Bentley-Ottmann sweep and output-sensitive red/blue intersection.
pub mod bentley_ottmann;
pub mod boolean_2;
pub mod boolean_3;
/// P20.2 — Botanical crown envelopes: 6-point asymmetric hull (Cescatti),
/// extruded-hull orthogonal silhouette intersection, paraboloid envelope.
pub mod botanical_hulls;
#[doc(hidden)]
pub mod box_join;
pub mod bvh;
/// P11.13 — Rotating calipers (diameter, width, antipodal pairs) and
/// smallest enclosing disk (Welzl randomized incremental, seeded determinism).
pub mod calipers_enclosing_disk;
/// P20.9 — Canopy radiative transfer: orthographic ID/depth rasterizer,
/// periodic wrapping, SOC dome / solar track, per-organ PAR·STAR·LAI.
pub mod canopy_radiation;
/// P12.4 — Per-facet exact constrained Delaunay re-triangulation.
pub mod cdt_retriangulation;
/// P20.7 — 2-D Chordal Axis Transform over CDT interior triangles
/// (termination / sleeve / junction classification + spur pruning).
pub mod chordal_axis_2d;
/// P8.4 — CkNN density → graph Laplacian → Laplace-Beltrami.
pub mod cknn_laplacian;
mod combinatorial_map;
mod connectivity;
pub mod constrained_delaunay;
/// Convex decomposition (Hertel-Mehlhorn + triangulation-only).
pub mod convex_decomposition;
/// P12.3 — Exact 3D mesh co-refinement (split meshes along intersection curves).
pub mod corefine_3d;
mod corpus_4;
/// P12.9 — CSG/arrangement .10d sections and repair operations.
pub mod csg_section;
mod csr_adjacency;
pub mod curve_skeleton;
/// P11.3 — DCEL subdivision, overlay, and full polygon-set boolean output
/// (union/intersection/difference/xor with boundary cycles + holes; Euler and
/// area identities).
pub mod dcel_overlay;
pub mod ddg_operators;
pub mod ddg_production;
mod decimate_3;
pub mod decimate_3_semantic;
pub mod delaunay_2;
pub mod delaunay_3;
/// P13.2 — Delaunay refinement for PSLGs with Steiner points (Ruppert).
pub mod delaunay_refine;
mod determinism_corpus;
pub mod deterministic_geometry;
pub mod differential_growth;
pub mod distance;
pub mod dual_quaternion_skinning;
/// P12.2 — Exact 2D arrangement with exact-construction intersection points.
pub mod exact_arrangement;
mod exact_construct_3;
mod exact_kernel;
#[doc(hidden)]
pub mod expansion;
mod features;
pub mod fem_certificate;
/// P10.6 — Independent oracle and fixture licence registry (origin, licence,
/// checksum, permitted use; rejects copyleft; textbook = invariant reference
/// only, no copied material).
pub mod fixture_registry;
pub mod geometry_integration;
/// P10.5 — Geometry workspace: caller-owned arenas with byte budgets,
/// deterministic partition/reduction order, and cancellation.
pub mod geometry_workspace;
pub mod production_contracts;
/// P8.7 — GPU acceleration + CPU oracle for P8 batches.
pub mod gpu_oracle;
/// P11.9 — Half-plane intersection (sort-and-intersect + deque) and 2-D
/// randomized incremental linear programming (Seidel) with seeded determinism
/// and feasible/infeasible/unbounded certificates.
pub mod half_plane_lp;
/// P11.14 — Ham-sandwich cuts, centrepoints, and directional-width coresets.
pub mod ham_sandwich;
pub mod heat_geodesics;
mod hull;
mod hull_3;
mod incircle;
mod insphere;
pub mod isosurface;
#[doc(hidden)]
pub mod kd_tree;
mod kernel;
/// P11.7 — Kirkpatrick hierarchy for guaranteed O(log n) point location
/// in triangulated planar subdivisions.
pub mod kirkpatrick;
mod laplacian_3d;
pub mod math_geometry;
pub mod medial_axis_3d;
/// Standalone caller-buffered triangle mesh / plane section segments.
pub mod mesh_plane_slice;
/// P13.1 — Mesh quality metrics (tri/tet min/max angle, radius-edge, aspect,
/// scaled Jacobian, dihedral) and isotropic size / anisotropic metric fields.
pub mod mesh_quality;
mod minkowski_2;
pub mod mixed_cell_topology;
pub mod motion_planning;
/// P12.7 — Arbitrary n-ary boolean-expression evaluator.
pub mod nary_boolean;
/// P12.1 — N-ary CSG operations on 2D polygons and 2D mesh co-refinement.
pub mod nary_csg;
/// P8.5 — Natural-neighbour interpolation (Sibson / Laplace weights).
pub mod natural_neighbour;
/// P8.6 — Nearest-neighbour inference query (radius + kNN).
pub mod nn_query;
/// P20.3 — Non-uniform B-spline/NURBS evaluation, chord-length
/// parameterization, least-squares curve fitting, curvature-adaptive
/// discretization.
pub mod nurbs_fitting;
mod orient3d;
pub mod parametric_cad;
pub mod pbd_softbody;
/// P8.2 — Persistent homology: deterministic reduction → barcode.
pub mod persistence;
/// P20.8 — Point-cloud differential geometry: Welzl miniball, PCA bounding
/// primitives, Weiszfeld median, Monge jet curvatures, MST normal orientation.
pub mod point_cloud_diff_geom;
/// P11.6 — Point location in planar subdivisions (walking + slab decomposition).
pub mod point_location;
mod point_set_3d;
pub mod poisson_disk;
pub mod polygon_soup;
/// P11.4 — Simple-polygon, polygon-with-holes, and PSLG validation.
pub mod polygon_validation;
pub mod power_diagram;
pub mod primitives;
/// P13.4 — Quadtree/octree balanced meshing (size-field refinement, 2:1
/// balance, conforming 2-D triangulation with hanging-node templates, 3-D
/// hex/tet extraction).
pub mod quad_octree_mesh;
/// P11.12 — Simplex/halfspace range reporting with partition and cutting trees.
pub mod range_reporting;
/// P11.10 — Interval, segment, hereditary segment, priority-search and range
/// trees.
pub mod range_trees;
mod recon_section;
mod reconstruct_3d;
mod remesh_3;
pub mod screened_poisson;
pub mod sdf_ops;
/// P11.1 — Robust segment/line/ray primitives and exact intersections.
pub mod segment_intersection_2;
/// P12.8 — Coplanar-region simplification and topology-preserving snap rounding.
pub mod simplify_snap;
/// P12.2 — Simulation of Simplicity for deterministic degeneracy resolution.
pub mod sos;
/// P20.5 — Seeded 3-D space colonization & graph colonization (Runions 2007)
/// with perception cones, kill radii, whorls, and latent buds.
pub mod space_colonization;
pub mod sparse_voxel_octree;
mod spatial_order;
/// P8.3 — Statistical manifold: Fisher metric + KL as Bregman divergence.
pub mod statistical_manifold;
mod surface_mesh;
mod surface_mesh_processing;
mod tda;
/// P13.7 — Tetrahedral quality improvement and sliver handling
/// (flip / smooth / insert / exude passes; domain + orientation preserved;
/// monotonic quality improvement).
pub mod tet_quality_improve;
#[doc(hidden)]
pub mod topology;
/// P11.6 gap — Trapezoidal map with randomized incremental point location
/// (search DAG, seeded determinism, O(log n) expected query).
pub mod trapezoidal_map;
/// P20.6 — Point-cloud tree skeletonization: geodesic root-distance quotient
/// bins (Xu 2007), Livny branch smoothing, pipe-model radii, anisotropic
/// contraction (Tagliasacchi 2009).
pub mod tree_skeleton_3d;
mod tri_tri_3;
/// P11.5 — Monotone partition, linear monotone triangulation, ear fallback.
pub mod triangulation_2;
/// P13.3 — Optimal fixed-vertex triangulation objectives (edge-flip hill-climbing).
pub mod triangulation_opt;
/// P20.4 — Stack-bounded 3-D L-system turtle with gravitropism/phototropism
/// bending and generalized-cylinder / polygon meshing.
pub mod turtle_3d;
mod voronoi_2;
/// P11.11 — Segment-site, farthest-site and higher-order Voronoi diagrams.
pub mod voronoi_variants;
/// P8.1 — VR / alpha filtration over Tensor10D point cloud.
pub mod vr_filtration;
#[cfg(test)]
mod exact_test_helper;
pub mod indexed_tetra_surface;
pub mod surface_topology_qualification;
pub mod tapered_branch_field;
pub mod branch_graph_surface;
/// Bounded geometric collar projection with fixed authored boundary bands.
pub mod smooth_junction;
/// Exact `f64` 3D half-space convex volume compiler and flood-fill enclosure verifier.
pub mod halfspace_convex_3d;

#[doc(hidden)]
pub mod reexports;
pub use reexports::*;

/// Versioned native geometry ABI. Increment only when public POD layouts or
/// caller-buffer contracts change.
pub const GEOMETRY_ABI_VERSION: u32 = 1;
