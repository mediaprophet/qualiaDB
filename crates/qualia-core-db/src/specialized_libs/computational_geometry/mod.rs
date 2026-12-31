// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Native computational geometry for QualiaDB.
//!
//! A clean-room Rust implementation of the core computational-geometry algorithm
//! families, built directly on the QualiaDB engine (10-D tensor, `.10d`
//! container, `wgpu`/Forge, WASM, renderer). The functionality-specification
//! reference is de Berg, Cheong, van Kreveld & Overmars, *Computational
//! Geometry: Algorithms and Applications* (3rd ed.) — used as a public,
//! textbook description of the algorithms and their correctness properties, not
//! a source of code. Algorithms are expressed in Rust over caller-owned slices
//! so the same implementation runs in the native engine and browser/WASM
//! builds. Geometry is not renderer-only: the topology types are graph
//! structures usable by the query, reasoning, simulation, and 10-D manifold
//! layers.

//! Pure computational geometry modules live in `qualia-geometry` and are
//! re-exported here with 100% path compatibility alongside host-bound
//! adapters (`authoring`, `attribute_transfer`, `capability_manifests`,
//! `decoded_error_ledger`, `gpu`, `gpu_3d`, `hard_cap_sweep`,
//! `physical_authority`, `production_lifecycle`, `production_runtime`,
//! `query_frontend`, `sweep_extrusion`, `tool`, `uv_atlas`, `wheel_panel`,
//! and test-only `allocation_counter`).

pub use qualia_geometry::reexports::*;
pub use qualia_geometry::GEOMETRY_ABI_VERSION;

pub use qualia_geometry::{
    advancing_front, alpha_shape, anisotropic_remesh, arrangement_3d, arrangements, benchmark_corpus,
    bentley_ottmann, boolean_2, boolean_3, botanical_hulls, branch_graph_surface, bvh,
    calipers_enclosing_disk, canopy_radiation, cdt_retriangulation, chordal_axis_2d, cknn_laplacian,
    constrained_delaunay, convex_decomposition, corefine_3d, csg_section, curve_skeleton,
    dcel_overlay, ddg_operators, ddg_production, decimate_3_semantic, delaunay_2, delaunay_3,
    delaunay_refine, deterministic_geometry, differential_growth, distance, dual_quaternion_skinning,
    exact_arrangement, fem_certificate, fixture_registry, geometry_integration, geometry_workspace,
    gpu_oracle, half_plane_lp, halfspace_convex_3d, ham_sandwich, heat_geodesics, indexed_tetra_surface,
    isosurface, kirkpatrick, math_geometry, medial_axis_3d, mesh_plane_slice, mesh_quality,
    mixed_cell_topology, motion_planning, nary_boolean, nary_csg, natural_neighbour, nn_query,
    nurbs_fitting, parametric_cad, pbd_softbody, persistence, point_cloud_diff_geom, point_location,
    poisson_disk, polygon_soup, polygon_validation, power_diagram, primitives, production_contracts,
    quad_octree_mesh, range_reporting, range_trees, screened_poisson, sdf_ops, segment_intersection_2,
    simplify_snap, smooth_junction, sos, space_colonization, sparse_voxel_octree, statistical_manifold,
    surface_topology_qualification, tapered_branch_field, tet_quality_improve, trapezoidal_map,
    tree_skeleton_3d, triangulation_2, triangulation_opt, turtle_3d, voronoi_variants,
    vr_filtration,
};

use qualia_geometry::{box_join, expansion, kd_tree, topology};

/// P10.3 — Allocation counter for zero-heap hot-path verification (test-only).
#[cfg(test)]
pub mod allocation_counter;
/// P9.5 — Authoring ergonomics: primitives, transforms, scene graph, .10d export.
pub mod authoring;
/// P9.4 — qapp/MCP capability manifests (per-op resource limits; backends).
pub mod capability_manifests;
pub mod decoded_error_ledger;
pub mod attribute_transfer;
pub mod physical_authority;
pub mod production_lifecycle;
pub mod production_runtime;
pub mod gpu;
pub mod gpu_3d;
pub mod query_frontend;
/// P20.1 — Rotation-minimizing (Bishop / double-reflection) sweep frames,
/// generalized profile extrusion with per-station scale+twist, swung surfaces,
/// frustum/cone primitives, taper and IFS deformation.
pub mod sweep_extrusion;
/// Optional caller-buffered capped sweep derivative with hard cap normals.
pub mod hard_cap_sweep;
mod tool;
pub mod uv_atlas;
pub mod wheel_panel;

pub use gpu::{
    emit_geometry_wgsl, evaluate_orientation_batch_f32, GeometryGpuError, GeometryGpuKernel,
    GeometryGpuSchedule, GPU_ORIENTATION_UNCERTAIN,
};
pub use gpu::{
    evaluate_aabb_overlap_batch_f32, gpu_candidate_box_join, merge_aabb_overlap_results,
    GPU_OVERLAP_NO, GPU_OVERLAP_UNCERTAIN, GPU_OVERLAP_YES,
};
pub use gpu_3d::{
    evaluate_point_in_tetra_batch_f32, gpu_filter_point_in_tetra_f32, point_in_tetra_wgsl,
    Gpu3dError, POINT_IN_TETRA_BOUNDARY, POINT_IN_TETRA_INSIDE, POINT_IN_TETRA_OUTSIDE,
    POINT_IN_TETRA_STRIDE, POINT_IN_TETRA_UNCERTAIN,
};
pub use query_frontend::{QueryFrontendError, QueryStats, SpatialIndexQuery};
pub use sweep_extrusion::{
    compute_bishop_frames, deform_taper_in_place, expand_ifs_points, extrude_profile_along_path,
    frustum_into, swung_surface, ExtrusionStation, SweepError,
};
pub use tool::{execute_geometry_tool_json, GeometryToolError};
