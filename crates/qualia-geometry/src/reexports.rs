// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Public item re-exports for `qualia-geometry`.

pub use crate::advancing_front::{
    advancing_front_tetrahedralise_3d, advancing_front_triangulate_2d, FrontError, FrontOptions2d,
    FrontOptions3d, FrontResult2d, FrontResult3d,
};
pub use crate::alpha_shape::{
    alpha_shape_2d, alpha_shape_3d, alpha_shape_hash, max_triangles, AlphaEdge, AlphaShapeError,
    AlphaShapeReport, EdgeClass, TriangleClass,
};
pub use crate::anisotropic_remesh::{
    anisotropic_remesh, required_anisotropic_output_capacity, AnisotropicRemeshError,
    AnisotropicRemeshOptions, AnisotropicRemeshReport, FeatureEdge,
};
pub use crate::arrangement_3d::{
    build_arrangement_3d, radial_sort_around_edge, validate_arrangement, Arrangement3D,
    ArrangementError as Arrangement3DError, EdgeKey, Region, Shell,
};
pub use crate::arrangements::{dual_point_to_line, dual_round_trip, Line2};
pub use crate::benchmark_corpus::{
    compute_p10_corpus_baseline_hash, run_p10_corpus, CorpusReport, CORPUS_VERSION,
};
pub use crate::bentley_ottmann::{
    bentley_ottmann_intersections, brute_force_intersections, brute_force_red_blue_intersections,
    red_blue_intersections, SweepSegment,
};
pub use crate::boolean_2::{
    boolean_difference_area, boolean_intersection_area, boolean_union_area, point_in_or_on_polygon,
    point_in_polygon, polygon_area, polygon_signed_area, verify_area_conservation, BooleanError,
    BooleanOp,
};
pub use crate::boolean_3::{
    boolean_3, boolean_3_exact, boolean_3_with_kernel, required_triangles_3, required_vertices_3,
    Boolean3Error, Boolean3Op,
};
pub use crate::botanical_hulls::{
    asymmetric_hull_capacity, asymmetric_hull_into, extruded_hull_into, fit_asymmetric_hull,
    paraboloid_into, AsymmetricHullParams, BotanicalHullError,
};
pub use crate::box_join::{box_join_brute_force, box_join_bvh, BoxJoinError, BoxPair};
pub use crate::bvh::{
    build_bvh_recursive, query_closest, query_overlap, BvhError, BvhNode, BVH_NODE_SIZE,
    MAX_BVH_DEPTH,
};
pub use crate::calipers_enclosing_disk::{
    diameter_and_width, rotating_calipers, smallest_enclosing_disk, AntipodalPair, CalipersError,
    CalipersResult, Disk, EnclosingDisk,
};
pub use crate::canopy_radiation::{
    integrate_canopy_radiation, organ_surface_areas, periodize_id_depth_buffer,
    rasterize_orthographic_id_buffer, soc_sky_dome_16, solar_track_sources, CanopyRadiationError,
    CanopyRadiationReceipt, DirectionalSource, NO_ORGAN_ID,
};
pub use crate::cdt_retriangulation::{cdt_retriangulate_facet, CdtError};
pub use crate::chordal_axis_2d::{
    chordal_axis_transform_2d, is_acute_triangle_2d, prune_chordal_axis_spurs,
    pseudo_circumcenter_2d, CatTriangleKind, ChordalAxisError, ChordalSegment,
};
pub use crate::combinatorial_map::{
    darts_to_half_edges, half_edges_to_darts, validate_combinatorial_map, CMapError, Dart,
};
pub use crate::connectivity::{
    compute_connectivity, count_boundary_loops, euler_characteristic, genus_from_euler,
    label_components, ConnectivityError, ConnectivitySummary,
};
pub use crate::constrained_delaunay::{
    conforming_delaunay_2, constraint_edge_present, ConstrainedDelaunayError,
};
pub use crate::convex_decomposition::{
    convex_decomposition_hm, convex_decomposition_triangulation, is_convex_polygon,
    verify_convex_decomposition,
};
pub use crate::corefine_3d::{
    corefine_3d, count_shared_vertices, verify_refinement_preserves_triangles,
    CorefinementResult3D, Mesh3D as Mesh3DCorefine,
};
pub use crate::corpus_4::{
    corpus_hash, run_delaunay_corpus, run_full_corpus, run_incircle_corpus, run_orientation_corpus,
};
pub use crate::csg_section::{
    decode_csg_section, deserialize_expr, encode_csg_section, repair_mesh, serialize_expr,
    CsgSection, CsgSectionError, DecodedCsgSection, RepairReport as MeshRepairReport, CSG_MAGIC,
    CSG_TYPE_ARRANGEMENT, CSG_TYPE_EXPRESSION, CSG_TYPE_REPAIR_REPORT, CSG_VERSION,
};
pub use crate::csr_adjacency::{
    build_face_adjacency_csr, build_vertex_adjacency_csr, required_face_neighbours,
    required_face_offsets, required_vertex_neighbours, required_vertex_offsets, CsrError,
    CsrHeader, CsrSummary,
};
pub use crate::curve_skeleton::{contract_to_skeleton, extract_skeleton_graph, CurveSkeletonError};
pub use crate::ddg_operators::{
    boundary_of_boundary_is_zero, boundary_of_simplex, cotangent_laplacian, curvature_angle_defect,
    encode_ddg_operator_section, face_vector_areas, geodesic_distances_dijkstra,
    harmonic_parameterize_disk, heat_step, hodge_decomposition_summary, mean_curvature_flow_step,
    parallel_transport_angle, solve_poisson_jacobi, surface_area_gradient, vertex_normals,
    ChainTerm, CurvatureSample, DdgError, DdgReport, DdgSectionHeader, HodgeSummary, SparseEntry,
    DDG_SECTION_MAGIC, DDG_SECTION_VERSION,
};
pub use crate::decimate_3::{
    decimate_qem, decimate_qem_with_kernel, required_triangles, required_vertices, DecimateError,
    DecimateOptions, DecimateReport,
};
pub use crate::decimate_3_semantic::{
    compute_extended_collapse_cost, decimate_semantic_qem_3, decimate_semantic_qem_3_with_kernel,
    interpolate_semantic_attributes, SemanticDecimateWeights, SemanticVertexAttributes,
};
pub use crate::delaunay_2::{
    delaunay_triangulation_2, triangulation_hash, verify_delaunay, DelaunayError,
};
pub use crate::delaunay_3::{
    delaunay_tetrahedralization_3, delaunay_tetrahedralization_3_with_kernel,
    required_tetrahedra_3, tetrahedralization_hash, verify_delaunay_3,
    verify_delaunay_3_with_kernel, Delaunay3Error,
};
pub use crate::delaunay_refine::{
    delaunay_refine_2, verify_refined_mesh, RefineError, RefineOptions,
    RUPPERT_TERMINATION_BOUND_DEG,
};
pub use crate::determinism_corpus::compute_corpus_hash;
pub use crate::deterministic_geometry::{
    all_nearest_neighbours, beta_skeleton_graph, bichromatic_nearest_pair,
    build_batch_dynamic_kd_tree, conflict_graph_pairs, deterministic_pack_u32,
    deterministic_reduce_f64, deterministic_scan_u64, dynamic_kd_compact, dynamic_kd_delete,
    dynamic_kd_insert, dynamic_kd_nearest, euclidean_mst, external_memory_nearest_tiles,
    gabriel_graph, generate_spatial_points, greedy_spanner, knn_graph, list_rank_successors,
    nearest_pair, reproducible_benchmark_report, reservation_batch_hull_2d,
    seeded_incremental_order, smallest_enclosing_ball, tree_contract_roots, well_separated_pairs,
    BatchDynamicKdTree, BenchmarkReport, ConflictEdge, DeterministicGeometryError, DynamicKdRecord,
    EnclosingBall, NearestPair, SpatialGeneratorKind, WeightedEdge, WellSeparatedPair,
};
pub use crate::differential_growth::{
    differential_growth_step, edge_rest_lengths, split_stretched_edges, DifferentialGrowthError,
};
pub use crate::distance::{
    distance_2d, distance_3d, distance_sq_2d, distance_sq_3d, point_line_distance_sq_2d,
    point_segment_distance_2d, point_segment_distance_sq_2d, point_segment_distance_sq_3d,
    point_triangle_distance_sq_3d, ray_triangle_intersect_3d, segment_segment_intersect_2d, Aabb,
    RayTriangleHit, RayTriangleResult, SegmentIntersection2d,
};
pub use crate::dual_quaternion_skinning::{
    dqs_blend, dqs_skin_vertex, DualQuaternion, DualQuaternionError,
};
pub use crate::exact_arrangement::{
    build_exact_arrangement, max_coordinate_error, verify_euler, verify_general_position_counts,
    zone_traversal, ArrangementEdge, ArrangementError, ArrangementVertex, ExactArrangement,
    ExactLine2, ZoneTraversal,
};
pub use crate::exact_construct_3::checked as checked_exact_construct_3;
pub use crate::exact_construct_3::{
    construct_segment_plane_intersection_3, construct_segment_triangle_intersection_3,
    orient_3d_exact_3, segment_plane_parameter_sign, Exact3Error, ExactPoint3, ParameterSpan,
    TriangleContainment,
};
pub use crate::exact_kernel::{
    construct_segment_intersection, orientation_2_exact, ExactConstructionKernel, ExactPoint2,
};
pub use crate::expansion::{
    compress_expansion, expansion_sum, fast_two_sum, grow_expansion, negate_expansion,
    scalar_product, scalar_sum, scale_expansion, sign_of_expansion, two_diff, two_product, two_sum,
    ExpansionError, Sign, MAX_EXPANSION_INCIRCLE, MAX_EXPANSION_INSPHERE, MAX_EXPANSION_ORIENT2,
    MAX_EXPANSION_ORIENT3,
};
pub use crate::features::{
    encode_topology_features_10d, encode_topology_features_10d_with_connectivity, FeatureError,
};
pub use crate::fem_certificate::{
    build_fem_certificate, decode_fem_certificate, encode_fem_certificate, BoundaryMarker,
    FemCertificate, FemCertificateError, MaterialRegion, FEM_CERT_ENCODED_LEN, FEM_CERT_MAGIC,
    FEM_CERT_VERSION,
};
pub use crate::fixture_registry::{
    validate_records, FixtureOrigin, FixtureRecord, FixtureRegistry, FixtureRegistryError,
    LicenceKind, UsePermission, SEED_FIXTURES,
};
pub use crate::geometry_integration::{
    build_section_header, cancel_stream_at, closeout_summary, encode_section_header,
    plan_stream_chunks, renderer_descriptor, schema_descriptor, validate_conformance,
    validate_conformance_matrix, validate_operation_descriptor, GeometryBackendKind,
    GeometryCloseoutRecord, GeometryConformanceMatrixRow, GeometryConformanceRecord,
    GeometryEvidenceLevel, GeometryOperationDescriptor, GeometryRenderableDescriptor,
    GeometrySchemaDescriptor, GeometrySchemaKind, GeometrySectionHeader, GeometryStreamChunk,
    IntegrationError, GEOMETRY_SECTION_MAGIC,
};
pub use crate::geometry_workspace::{
    deterministic_partition, deterministic_reduce, Cancellation, GeometryWorkspace, WorkspaceError,
    DEFAULT_WORKSPACE_BUDGET,
};
pub use crate::half_plane_lp::{
    half_plane_intersection, linear_program_2d, HalfPlane, HalfPlaneIntersection, LpResult2d,
};
pub use crate::ham_sandwich::{
    centrepoint, directional_width, ham_sandwich_cut, tukey_depth, width, width_coreset,
    Centrepoint, HamSandwichCut, WidthCoreset,
};
pub use crate::heat_geodesics::{
    heat_geodesic_distances, heat_vs_dijkstra_max_deviation, HeatGeodesicError,
};
pub use crate::hull::{
    convex_hull_2, convex_hull_indices_2, convex_hull_indices_2_with_kernel, convex_hull_tensor_xy,
    convex_hull_tensor_xy_with_kernel, is_ccw_strongly_convex_2,
    is_ccw_strongly_convex_2_with_kernel, HullError,
};
pub use crate::hull_3::{convex_hull_3, convex_hull_3_with_kernel, required_hull_3_faces, Hull3Error};
pub use crate::incircle::incircle;
pub use crate::insphere::insphere;
pub use crate::isosurface::{isosurface_hash, marching_cubes, IsosurfaceError};
pub use crate::kd_tree::{
    build_kd_tree_3d, query_nearest_3d, query_radius_3d, KdNode, KdTreeError, KD_NODE_SIZE,
    MAX_KD_DEPTH,
};
pub use crate::kernel::{
    ConstructionKernel, ExactPoint2 as KernelExactPoint2, FilteredF64Kernel, GeometryKernel,
    Unsupported,
};
pub use crate::kirkpatrick::{KirkpatrickError, KirkpatrickHierarchy};
pub use crate::laplacian_3d::{
    cknn_laplacian_3d, cknn_laplacian_normalised_3d, verify_laplacian_properties, LaplacianError,
};
pub use crate::math_geometry::{
    barycentric_tetra, best_translation_registration, caratheodory_reduce_3d,
    convexity_certificate_polyline, cross_ratio_1d, curve_differential, frame_to_world,
    householder_reflect, hyperplane_eval, point_from_projective, project_points_to_plane,
    projective_from_point, quaternion_normalize, quaternion_slerp, quaternion_to_matrix,
    schur_complement_2x2, separating_plane_aabb, so3_exp, so3_log, solve_diagonal_quadratic,
    surface_patch_differential, world_to_frame, AffineFrame3, ConvexityCertificate,
    CurveDifferential, HomogeneousPoint3, Hyperplane3, MathGeometryError, QuadraticSolution,
    Quaternion, SeparatingPlane, SurfaceDifferential,
};
pub use crate::medial_axis_3d::{extract_medial_axis_3d, tet_circumcenter, MedialAxisError, MedialSample};
pub use crate::mesh_plane_slice::{slice_mesh_with_plane, MeshPlaneSliceError};
pub use crate::mesh_quality::{
    check_field_conformance_tet, check_field_conformance_tri, tet_mesh_quality_slice, tet_quality,
    tet_quality_points, tri_mesh_quality_2d, tri_quality, tri_quality_points, tri_signed_area_2d,
    AnisotropyField, FieldConformance, MeshQualityError, MetricTensor, SizeField,
    TetMeshQualityStats, TetQuality, TriMeshQualityStats, TriQuality,
};
pub use crate::minkowski_2::{
    minkowski_difference_2, minkowski_sum_2, minkowski_sum_brute_force, minkowski_sum_convex,
    minkowski_sum_non_convex, MinkowskiError,
};
pub use crate::mixed_cell_topology::{
    extract_boundary_faces, hex_to_tetrahedra, quad_to_triangles, tets_to_mixed,
    triangles_to_mixed, validate_mixed_cells, BoundaryFace, MixedCell, MixedTopologyError,
    MixedTopologyReport, CELL_KIND_HEX, CELL_KIND_QUAD, CELL_KIND_TETRA, CELL_KIND_TRIANGLE,
};
pub use crate::motion_planning::{
    belief_update_2d, configuration_obstacle_translate, continuous_segment_collision,
    coverage_lawnmower, feedback_vector, forward_kinematics_2d, interpolate_pose2, jacobian_2d,
    kinodynamic_propagate, multi_robot_conflict_free, normalize_pose, normalize_pose3,
    pursuit_step, rrt_plan, seeded_roadmap, segment_collision_free, time_parameterize_path,
    visibility_graph_path, BeliefState2, CollisionReport, Control2, Joint2, PlannedPath,
    PlanningError, PolygonObstacle, Pose2, Pose3, TimedPose2,
};
pub use crate::nary_boolean::{
    evaluate_expr, nary_boolean, BoolExpr, MeshInput, NaryBoolError, RegionMask, MAX_OPERANDS,
};
pub use crate::nary_csg::{
    corefine_2d, nary_csg, verify_pairwise_inclusion_exclusion, CorefinementResult2D, Mesh2D,
    NaryCsgError, NaryCsgResult, NaryOp, PolygonWithHoles as NaryPolygonWithHoles,
};
pub use crate::nurbs_fitting::{
    basis_functions, bspline_eval_knots, chord_length_parameterize,
    discretize_bspline_by_curvature, find_knot_span, fit_bspline_least_squares, nurbs_eval_knots,
    nurbs_patch_eval, NurbsFitError, MAX_SPLINE_DEGREE,
};
pub use crate::orient3d::orient_3d;
pub use crate::parametric_cad::{
    bezier_derivative_eval, bezier_eval, bspline_eval, bspline_insert_uniform_knot,
    budgeted_evolution_optimize, classify_trim_uv, continuity_between_curves, helical_lattice,
    latin_hypercube_samples, loft_profiles, nurbs_eval, offset_polyline, rbf_surrogate_predict,
    revolve_profile, sdf_compose, sdf_eval, shape_distance, tensor_surface_eval,
    tensor_surface_sample, tube_along_polyline, validate_parameters,
    vascular_lattice_adapter_notice, CadError, ContinuityReport, DomainAdapterNotice,
    NurbsControlPoint, OptimizationReport, ParameterConstraint, SdfOp, SdfPrimitive, ShapeDistance,
    SurfaceSample, SurrogatePrediction,
};
pub use crate::pbd_softbody::{pbd_step, PbdConstraint, PbdError, PbdReceipt};
pub use crate::point_cloud_diff_geom::{
    monge_jet_principal_curvatures_3d, orient_normals_riemannian_mst, pca_bounding_primitives_3d,
    smallest_enclosing_sphere_3d, weiszfeld_geometric_median_3d, EnclosingSphere3d,
    PcaBoundingPrimitives3d, PointCloudGeomError, PointCurvatureInfo,
};
pub use crate::point_location::{
    build_slab_map, locate_point, point_in_triangle, point_strictly_in_triangle,
    triangulation_to_subdivision, walk_locate, LocateResult, PointLocationError, SlabMap,
    SubdivisionEdge,
};
pub use crate::point_set_3d::{
    average_spacing_3d, cknn_graph_3d, cknn_hash, knn_all_brute_force_3d, knn_brute_force_3d,
    knn_hash, knn_search_3d, local_density_3d, mean_knn_distance_3d, remove_outliers_3d, CknnEdge,
    KnnEntry, PointSetError, MAX_K,
};
pub use crate::poisson_disk::{poisson_disk_2d, poisson_disk_3d, PoissonDiskError};
pub use crate::polygon_soup::{
    build_face_adjacency, count_flipped, filter_degenerate_faces, merge_vertices,
    orient_consistently, repair_polygon_soup, FaceAdjacencyEntry, RepairReport, SoupError,
};
pub use crate::polygon_validation::{
    canonicalize_polygon_with_holes, canonicalize_simple_polygon, repair_for,
    validate_polygon_with_holes, validate_pslg, validate_simple_polygon, PolygonWithHoles,
    PslgEdge, RepairSuggestion, ValidationIssue, ValidationReport,
};
pub use crate::power_diagram::{
    power_cell_vertex_2d, power_test_2d, power_test_2d_sign, regular_triangulation_2d,
    PowerDiagramError, WeightedSite2d,
};
pub use crate::primitives::{orientation_2, orientation_2_tensor_xy, Orientation, Point2, Point3};
pub use crate::quad_octree_mesh::{
    balance_octtree_2to1, balance_quadtree_2to1, build_octtree, build_quadtree, const_size_fn_3d,
    octtree_to_hexahedra, octtree_to_tetrahedra, quadtree_to_triangles, size_field_2d_fn,
    size_target_refiner_2d, size_target_refiner_3d, OctLeaf, OctMeshError, OctMeshOptions, OctNode,
    OctTree, QuadLeaf, QuadMeshError, QuadMeshOptions, QuadNode, QuadTree, OCT_MAX_LEVEL,
    QUAD_MAX_LEVEL,
};
pub use crate::range_reporting::{CuttingTree, Halfspace2, KdTree2, PartitionTree};
pub use crate::recon_section::{
    crc32c, decode_recon_section, encode_recon_section, recon_hash, DecodedRecon,
    ReconSectionError, RECON_HEADER_SIZE, RECON_MAGIC, RECON_TYPE_ALPHA_SHAPE_2D,
    RECON_TYPE_ALPHA_SHAPE_3D, RECON_TYPE_ISOSURFACE, RECON_TYPE_LAPLACIAN, RECON_TYPE_PERSISTENCE,
    RECON_VERSION,
};
pub use crate::reconstruct_3d::{poisson_reconstruct_3d, ReconstructionError};
pub use crate::remesh_3::{
    isotropic_remesh, isotropic_remesh_with_kernel, required_output_capacity, RemeshError,
    RemeshOptions, RemeshReport,
};
pub use crate::screened_poisson::{
    required_screened_poisson_capacity, screened_poisson_reconstruct_3d, ScreenedPoissonError,
    ScreenedPoissonOptions, ScreenedPoissonReport,
};
pub use crate::sdf_ops::{
    sdf_capsule, sdf_compose_smooth, sdf_metaballs, sdf_rounded_box, sdf_smooth_intersect,
    sdf_smooth_subtract, sdf_smooth_union, sdf_sphere, SdfOpsError,
};
pub use crate::segment_intersection_2::{
    classify_and_construct, classify_segment_intersection_2, line_segment_intersection_2,
    ray_segment_intersection_2, SegmentIntersectionClass, SegmentIntersectionResult, TJunctionSide,
};
pub use crate::simplify_snap::{
    simplify_coplanar_regions, snap_round_3d, SimplifyError, SimplifyOptions, SimplifyResult,
};
pub use crate::sos::orient_3d_sos;
pub use crate::space_colonization::{
    lateral_whorl_directions, space_colonization_3d, ColonizationError, SpaceColonizationConfig,
    SpaceColonizationReceipt, ROOT_PARENT,
};
pub use crate::sparse_voxel_octree::{Svo, SvoError, SvoNode, SvoRayHit, SVO_EMPTY};
pub use crate::spatial_order::{
    compact3_21, hilbert_decode_2d, hilbert_encode_2d, morton_decode_2d, morton_decode_3d,
    morton_encode_2d, morton_encode_3d, sort_by_hilbert_2d, sort_by_morton_2d,
    sort_by_morton_3d, SpatialOrderError, SpatialOrderHeader,
};
pub use crate::statistical_manifold::{
    fisher_distance, fisher_inner_product, kl_bregman_form, kl_divergence, neg_entropy,
    neg_entropy_grad, simplex_project, simplex_project_idempotent, validate_probability,
    StatManifoldError,
};
pub use crate::surface_mesh::{
    build_surface_mesh_maps, BoundaryLoopWalker, FaceLoopCirculator, OneRingCirculator,
    SurfaceMeshError, SurfaceMeshView,
};
pub use crate::surface_mesh_processing::{signed_volume, surface_area, MeshMeasureError};
pub use crate::tda::{
    alpha_filtration_2d, compute_persistence, persistence_hash, PersistencePair, Simplex, TdaError,
};
pub use crate::tet_quality_improve::{
    improve_tet_mesh, verify_improvement, TetImproveError, TetImproveObjective, TetImproveOptions,
    TetImproveResult,
};
pub use crate::topology::{
    build_triangle_half_edges, build_triangle_half_edges_budgeted, BudgetedTopologyError, required_edge_slots, EdgeSlot, HalfEdge, TopologyError,
    TopologySummary, INVALID_INDEX,
};
pub use crate::trapezoidal_map::{TmSegment, Trapezoid, TrapezoidalMap, TrapezoidalMapError};
pub use crate::tree_skeleton_3d::{
    carried_subtree_length, contract_points_anisotropic, pipe_model_radii,
    skeleton_from_root_distance_bins, smooth_skeleton_positions, TreeSkeletonError,
};
pub use crate::tri_tri_3::{
    required_self_intersection_pairs, self_intersecting_pairs, self_intersecting_pairs_with_kernel,
    tri_tri_intersect_3, tri_tri_intersect_3_exact, tri_tri_intersect_3_with_kernel,
    ExactTriTriSegment, TriPair, TriTriError, TriTriSegment,
};
pub use crate::triangulation_2::{
    triangulate_ear_clipping, triangulate_monotone, triangulate_polygon, verify_triangulation,
    Triangle,
};
pub use crate::triangulation_opt::{
    evaluate_objective, optimise_and_evaluate, optimise_triangulation, TriObjective,
    TriangulationOptError,
};
pub use crate::turtle_3d::{
    execute_turtle_3d, TurtleCmd, TurtleError, TurtleMeshReceipt, TurtleState, MAX_POLYGON_VERTS,
    MAX_RING_SLICES, MAX_TURTLE_STACK,
};
pub use crate::voronoi_2::{
    circumcenter, nearest_site_brute_force, nearest_site_via_delaunay, verify_voronoi_vertices,
    voronoi_diagram_2, voronoi_hash, VoronoiEdge, VoronoiError, VoronoiVertex,
};
pub use crate::voronoi_variants::{
    dist_point_to_segment, dist_sq, dist_sq_point_to_segment, FarthestEdge, FarthestVertex,
    FarthestVoronoi,
};
pub use crate::connectivity::{label_components_triangle_ordered, triangle_ordered_component_work, OrderedConnectivityError};
pub use crate::sdf_ops::sdf_smooth_union_stable;
