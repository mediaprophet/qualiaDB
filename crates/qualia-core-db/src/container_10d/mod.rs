//! `.10d` versioned container codecs and shared native/WASM SDK boundaries.
//!
//! Source includes v1/v2 headers, aligned section tables and CRC integrity;
//! quantized meshes, tensor nodes, provenance, materials, UV/frame streams,
//! typed MID2 payload references, morph/skeletal data and other specialized
//! sections. Presence of an API is not qualification of every combination,
//! consumer, target or scientific interpretation.
//!
//! Current numeric and typed-payload contracts are maintained in
//! `docs/manuals/standards/10d-container-format.md` and
//! `docs/manuals/standards/10d-typed-field-payloads.md`. Those companions identify
//! the exact native conformance cases and the limits of their evidence.
//!
//! Axis roles remain q/v/w selectors, x/y/z/t/alpha/sigma coordinates, and mu
//! a coordinate carrier. Metric completeness must reflect actual runtime math;
//! no source-only completeness or native/WASM parity claim follows here.
//! Legacy API/file names containing `identity` remain compatibility spellings;
//! identifiers, qualified referents and integrity digests retain distinct roles.

/// Packed `.10d` / graphics asset ring.
///
/// Distinct from the 42 MiB Q42 Sentinel (`SlgArena` / Prolog hot path). Graphics
/// assets needed a larger zero-heap ring, the same *kind* of exception as p64
/// LLM work (mmap of the whole model; process VRAM ledger defaults to 6 GiB).
/// This constant is the packed-container ceiling, not the GPU/produce envelope.
pub const GRAPHICS_ASSET_RING_BYTES: usize = 128 * 1024 * 1024;

pub mod archetype_ref_section;
pub mod axis_role;
pub mod conformance;
pub mod crc32c;
pub mod field_section;
pub mod header;
pub mod holographic_phase_section;
pub mod integrity;
/// Bounded integration of the v2 identity manifest with the versioned section envelope.
pub mod manifold_identity_container;
pub mod material_container;
pub mod material_m64_emf;
pub mod material_mat5;
pub mod material_mat6;
pub mod material_section;
mod material_section_codec;
pub use manifold_identity_container::{
    decode_container_manifold_identity, encode_container_with_manifold_identity,
    encode_container_with_manifold_identity_extensions, ManifoldContainerError,
};
pub mod corpus_envelope;
/// Version-2 manifold identity and typed scientific/presentation field manifest.
pub mod manifold_identity_v2;
pub mod mesh_section;
pub mod metric_check;
pub mod metric_trait_gate;
pub mod morph_section;
pub mod multiscale_strata_section;
pub mod node_section;
pub mod normal_section;
pub mod provenance_section;
pub mod qmsh_v2;
pub mod sdf_brick_section;
pub mod section;
pub mod skeletal_container;
/// Versioned rig, skin influence and motor clip records.
pub mod skeletal_section;
pub mod surface_reading;
pub mod texture_coordinate_container;
pub mod texture_coordinate_section;
/// Borrowed typed-field selection and existing-codec container readers.
pub mod typed_payloads;
// `topology_section` and `spatial_index_section` depend on
// `crate::specialized_libs::computational_geometry`, which is itself gated
// `#[cfg(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))]` at
// `lib.rs`. The slim `--features portal` WASM build (no `wasm-scientific`)
// configures `specialized_libs` out, so these two section modules must carry
// the same gate or the crate fails to compile for wasm32. Their only external
// consumers (`tool.rs`, `query_frontend.rs`) live inside `specialized_libs`
// and carry the same gate, so this is symmetric — no portal-path regression
// (the portal renderer upload path uses `mesh_section`, which has no
// `specialized_libs` dependency).
pub mod cluster_dag_section;
pub mod correspondence_section;
pub mod entity_ontology_section;
pub mod impostor_section;
pub mod meshlet_dag_v2;
pub mod procedural_synthesis;
pub mod spatial_index_section;
pub mod surfel_section;
pub mod topology_section;
pub mod voxel_section;

pub use cluster_dag_section::{
    cluster_dag_encoded_len, decode_cluster_dag_section, decode_oct16_normal,
    encode_cluster_dag_section, encode_oct16_normal, project_sphere_error_px,
    select_cut_clusters_zero_heap, ClusterDagMiniHeader, ClusterDagSectionError,
    MeshletClusterNode, CLUSTER_DAG_HEADER_SIZE, CLUSTER_DAG_SECTION_VERSION,
    FLAG_CDAG_CONE_CULLED, FLAG_CDAG_SEAM_LOCKED, MAGIC_CDAG, MAX_CLUSTER_DAG_NODES,
    MAX_MESHLET_TRIANGLES, MAX_MESHLET_VERTICES, MESHLET_CLUSTER_NODE_SIZE,
};
pub use meshlet_dag_v2::{
    attach_meshlet_dag_v2_section, build_watertight_mshl_v2_dag, decode_meshlet_dag_any,
    encode_mshl_v2_section, mshl_v2_encoded_len, read_meshlet_dag_v2_section,
    verify_cut_watertightness, CutWatertightReport, MshlV2Cluster, MshlV2ContainerError,
    MshlV2Dag, MshlV2Error, MshlV2Group, FLAG_MSHL_HAS_COHORTS, FLAG_MSHL_LOSSLESS_LOD0,
    FLAG_MSHL_SEAM_LOCKED, MAGIC_MSHL, MSHL_KNOWN_FLAGS, MSHL_NO_PARENT_GROUP,
    MSHL_ROOT_ERROR_SENTINEL, MSHL_V2_CLUSTER_SIZE, MSHL_V2_GROUP_SIZE, MSHL_V2_HEADER_SIZE,
    MSHL_V2_MAX_MESHLET_TRIS, MSHL_V2_MAX_MESHLET_VERTS, MSHL_V2_TARGET_MIN_TRIS, MSHL_VERSION_V1,
    MSHL_VERSION_V2,
};
pub use correspondence_section::{
    correspondence_encoded_len, decode_correspondence_section, deform_surface_vertices_zero_heap,
    encode_correspondence_section, CorrespondenceMiniHeader, CorrespondenceSectionError,
    VertexTetBinding, BARYCENTRIC_UNORM16_SUM, CORRESPONDENCE_HEADER_SIZE,
    CORRESPONDENCE_SECTION_VERSION, FLAG_FEMC_CONFORMING_BARYCENTRIC,
    FLAG_FEMC_HAS_NORMAL_ROTATION, MAGIC_FEMC, MAX_CORRESPONDENCE_BINDINGS,
    VERTEX_TET_BINDING_SIZE,
};
pub use voxel_section::*;

pub use archetype_ref_section::{
    decode_archetype_ref_record, decode_instance_batch_into, decode_instance_overrides_into,
    decode_instance_overrides_with_physiology_into, encode_archetype_ref_record,
    encode_instance_batch, encode_instance_overrides, encode_instance_overrides_with_physiology,
    instance_batch_encoded_len, instance_override_encoded_len, instance_override_v2_encoded_len,
    ArchetypeDigestAlg, ArchetypeRefError, ArchetypeRefRecord, ArchetypeTargetKind,
    InstanceBatchHeader, InstanceBatchRecord, InstanceOverrideHeader, PhysiologicalEmfOverride8,
    SsmInstanceCoeff, ARCHETYPE_REF_RECORD_SIZE, ARCHETYPE_REF_TAG, ARCHETYPE_REF_VERSION,
    INSTANCE_BATCH_HEADER_SIZE, INSTANCE_BATCH_RECORD_SIZE, INSTANCE_BATCH_TAG,
    INSTANCE_BATCH_VERSION, INSTANCE_OVERRIDE_HEADER_SIZE, INSTANCE_OVERRIDE_TAG,
    INSTANCE_OVERRIDE_VERSION, INSTANCE_OVERRIDE_VERSION_V2, MAX_INSTANCE_BATCH_RECORDS,
    MAX_INSTANCE_SSM_COEFFS, OVERRIDE_FLAG_BATCH_NODES, OVERRIDE_FLAG_COORDS_10D,
    OVERRIDE_FLAG_EONT_STATE, OVERRIDE_FLAG_MATERIAL_VARIANT, OVERRIDE_FLAG_MULTISCALE_STRATA,
    OVERRIDE_FLAG_PHYSIOLOGICAL_EMF, OVERRIDE_FLAG_PROC_SEED, OVERRIDE_FLAG_SSM_WEIGHTS,
    PHYSIOLOGICAL_EMF_OVERRIDE_SIZE, SSM_INSTANCE_COEFF_SIZE,
};
pub use axis_role::{
    AxisRole, AXIS_ORDER, COORDINATE_AXES, MU_AXIS, PROPOSED_AXIS_ROLES, SELECTOR_AXES,
};
pub use corpus_envelope::{
    cited_envelope_from_corpus, reference_envelope_for_species, BoundBasis, BoundCitation,
    CitedMetricEnvelope, P_BODY_HEIGHT, P_BODY_LENGTH, P_BODY_MASS, P_BODY_WIDTH, UNIT_KILOGRAM,
    UNIT_METRE,
};
pub use crc32c::{crc32c, crc32c_update};
pub use entity_ontology_section::{
    decode_developmental_keyframes_into, decode_entity_ontology_section_into,
    decode_personal_ontology_section_into, encode_developmental_keyframes,
    encode_entity_ontology_section, encode_personal_ontology_section, entity_ontology_encoded_len,
    personal_ontology_encoded_len, AffordanceBinaryRecord, DevelopmentalKeyframeRecord,
    EntityOntologyMiniHeader, EntityOntologySectionError, PersonalOntologyMiniHeader,
    PersonalOntologySectionError, AFFORDANCE_RECORD_SIZE, DEVELOPMENTAL_KEYFRAME_RECORD_SIZE,
    ENTITY_ONTOLOGY_MINI_HEADER_SIZE, ENTITY_ONTOLOGY_SECTION_VERSION, MAGIC_EONT, MAGIC_PONT,
    MAX_AFFORDANCES_PER_SECTION, MAX_DEVELOPMENTAL_KEYFRAMES, PERSONAL_ONTOLOGY_MINI_HEADER_SIZE,
    PERSONAL_ONTOLOGY_SECTION_VERSION,
};
pub use header::{
    Container10dHeader, HeaderParseError, FLAG_DEFAULT_DISPOSITION_REFUSE, HEADER_BYTE_SIZE,
    HEADER_VERSION, LEGACY_HEADER_VERSION, MAGIC_10D, MAX_SECTION_COUNT, SUPPORTED_HEADER_VERSIONS,
};
pub use holographic_phase_section::{
    decode_holographic_phase_section_into, encode_holographic_phase_section,
    evaluate_eulerian_streamline_and_drucker_prager_zero_heap,
    evaluate_hamiltonian_stationary_action_spline_zero_heap,
    evaluate_hyperbolic_mobius_morphogenesis_zero_heap, fit_m64_holo_record_from_mesh_zero_heap,
    fit_m64_holo_segments_from_mesh_zero_heap, holographic_phase_encoded_len,
    select_scale_space_harmonic_cutoff_zero_heap, EulerianWavefieldRecord, HolographicPhaseError,
    HolographicPhaseHeader, EULERIAN_WAVEFIELD_RECORD_SIZE, GOLDEN_ANGLE_RAD,
    HOLOGRAPHIC_MAX_RAYMARCH_STEPS, HOLOGRAPHIC_PHASE_HEADER_SIZE, HOLOGRAPHIC_PHASE_TAG,
    HOLOGRAPHIC_PHASE_VERSION, MAX_EULERIAN_WAVEFIELDS, MAX_FITTED_HOLO_SEGMENTS,
    MAX_HOLO_SEGMENTS,
};
pub use impostor_section::{
    align_up_impostor_64, decode_impostor_section, decode_impostor_section_v2,
    encode_impostor_section, encode_impostor_section_v2, hemi_octahedral_decode,
    hemi_octahedral_encode, impostor_plane_slice_v2, impostor_v2_encoded_len,
    is_impostor_plane_64b_aligned, sample_impostor_blend_weights, split_block_planes_8b_16b,
    unsplit_block_planes_8b_16b, ImpostorAtlasMiniHeader, ImpostorBlendSample, ImpostorBlockCodec,
    ImpostorPlaneDescriptorV2, ImpostorPlaneInputV2, ImpostorPlaneKind, ImpostorSectionError,
    ImpostorSectionV2Header, FLAG_DEPTH_IN_ALPHA, FLAG_HEMI_OCTAHEDRAL, FLAG_OCT32_NORMALS,
    FLAG_PBR_METALLIC_ROUGHNESS, IMPOSTOR_MINI_HEADER_SIZE, IMPOSTOR_PLANE_DESCRIPTOR_V2_SIZE,
    IMPOSTOR_PLANE_FLAG_DEFLATE, IMPOSTOR_PLANE_FLAG_NONE, IMPOSTOR_PLANE_FLAG_SPLIT_16B,
    IMPOSTOR_PLANE_FLAG_SPLIT_8B, IMPOSTOR_PLANE_FLAG_ZSTD, IMPOSTOR_SECTION_VERSION,
    IMPOSTOR_SECTION_VERSION_V2, IMPOSTOR_V2_HEADER_SIZE, KNOWN_IMPOSTOR_PLANE_FLAGS, MAGIC_IMPO,
    MAX_IMPOSTOR_PLANES_V2, QAP_IMPOSTOR_PLANE_ALIGN,
};
#[cfg(not(target_arch = "wasm32"))]
pub use impostor_section::{compress_split_blocks_zstd, decompress_split_blocks_zstd};
pub use integrity::{
    compute_whole_file_crc32c, seal_whole_file_crc32c, verify_whole_file_crc32c, IntegrityError,
};
pub use manifold_identity_v2::{
    decode_manifold_identity_v2, encode_manifold_identity_v2,
    encode_manifold_identity_v2_with_extensions, encoded_len as manifold_identity_v2_encoded_len,
    IntegrityIndexDigest, ManifestV2Error, ManifoldIdentityV2, StableEntityId, TypedFieldRecord,
    BUILTIN_FIELD_KINDS, BUILTIN_FIELD_KIND_NAMES, FIELD_KIND_ARCHETYPE_REF,
    FIELD_KIND_ELECTROMAGNETIC, FIELD_KIND_GEOMETRY_TOPOLOGY_COMPLEX,
    FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE, FIELD_KIND_INSTANCE_BATCH, FIELD_KIND_INSTANCE_OVERRIDES,
    FIELD_KIND_MORPH_TARGETS, FIELD_KIND_MULTISCALE_STRATA, FIELD_KIND_SCALAR, FIELD_KIND_SPECTRAL,
    FIELD_KIND_SURFACE_FRAMES, FIELD_KIND_SYMBOLIC_RDF_CBOR_LD, FIELD_KIND_TENSOR,
    FIELD_KIND_TEXTURE_VARIANT_HINTS, FIELD_KIND_VECTOR, MANIFOLD_IDENTITY_V2_AXIS_ORDER, MANIFOLD_IDENTITY_V2_FIELD_RECORD_SIZE,
    MANIFOLD_IDENTITY_V2_HEADER_SIZE, MANIFOLD_IDENTITY_V2_MAGIC, MANIFOLD_IDENTITY_V2_MAX_BYTES,
    MANIFOLD_IDENTITY_V2_MAX_FIELDS, MANIFOLD_IDENTITY_V2_VERSION,
};
pub use material_container::{
    attach_material_section, material_container_counts, read_material_section_into,
    MaterialContainerError,
};
pub use material_m64_emf::{
    decode_mat5_matter_emf_sidecar_into, encode_mat5_matter_emf_sidecar,
    mat5_matter_emf_encoded_len, material_record_from_wave_matter_preset, EmfWaveState,
    Mat5MatterEmfBinding, Mat5MatterEmfError, Matter64Record, SpectralConservationError,
    SpectralOpticalBands, WaveMatterPreset, WavebandProfile, MAGIC_MM64,
    MAT5_MATTER_EMF_BINDING_SIZE, MAT5_MATTER_EMF_HEADER_SIZE, MAT5_MATTER_EMF_VERSION,
    MAX_MAT5_MATTER_EMF_BINDINGS, MM64_FLAG_SOLAR_THERMAL_COUPLED, MM64_KNOWN_FLAGS,
};
pub use material_mat5::{
    encode_mat5_section, encoded_len_for_materials, encoded_len_mat5, MAGIC_MAT5,
    MAT5_FLAG_NORMAL_ALPHA_HEIGHT, MAT5_FLAG_OCCLUSION_RED_HEIGHT, MAT5_FLAG_THIN_WALLED,
    MAT5_KNOWN_FLAGS, MATERIAL_V5_EXTENSION_SIZE, MATERIAL_V5_RECORD_SIZE,
    MATERIAL_V5_SECTION_VERSION,
};
pub use material_mat6::{
    decode_mat6_section_into, encode_mat6_section, mat6_encoded_len, pack_emissive_role_and_unit,
    DecodedMat6Section, Mat6EmissiveRole, Mat6EmissiveUnit, Mat6MaterialHeader, Mat6MaterialInput,
    Mat6SectionError, Mat6SectionHeader, Mat6SlabKind, Mat6SlabRecord, MAGIC_MAT6,
    MATERIAL_V6_SECTION_VERSION, MAT6_COLD_CBLD_ABSENT, MAT6_COLD_CBLD_PRESENT,
    MAT6_EMISSIVE_KNOWN_BITS, MAT6_EMISSIVE_ROLE_MASK, MAT6_EMISSIVE_UNIT_MASK,
    MAT6_EMISSIVE_UNIT_SHIFT, MAT6_MATERIAL_HEADER_SIZE, MAT6_SECTION_HEADER_SIZE,
    MAT6_SLAB_FLAG_DOUBLE_SIDED, MAT6_SLAB_FLAG_EMISSIVE_ROLE_MASK,
    MAT6_SLAB_FLAG_EMISSIVE_ROLE_SHIFT, MAT6_SLAB_FLAG_THIN_WALLED, MAT6_SLAB_KNOWN_FLAGS,
    MAT6_SLAB_RECORD_SIZE, MAX_MAT6_MATERIALS, MAX_MAT6_SLABS_PER_MATERIAL,
};
pub use material_section::{
    decode_mat4_emf_companion_bindings_into, decode_material_section_into,
    encode_mat4_emf_companion_bindings, encode_material_section,
    encoded_len as material_section_encoded_len, mat4_emf_companion_encoded_len,
    material_section_counts, validate_material_bindings, Mat4EmfCompanionBinding, MaterialRecord,
    MaterialSectionError, OpacityMode, ShadingModel, SubmeshRange, TextureAddressMode,
    TextureFilterMode, TextureMinFilter, TextureSampler, TextureTransform,
    EPISTEMIC_CLASS_COUNTERFACTUAL, EPISTEMIC_CLASS_EMPIRICAL, EPISTEMIC_CLASS_FICTIONAL,
    EPISTEMIC_CLASS_HYPOTHESIS, EPISTEMIC_CLASS_MODEL_ESTIMATE, FLAG_MAT4_EMF_COMPANION_BOUND,
    FLAG_MAT4_SPECTRAL_BAND_GATED, MAGIC_MEMF, MAT4_EMF_COMPANION_BINDING_SIZE,
    MAT4_EMF_COMPANION_HEADER_SIZE, MAT4_EMF_COMPANION_VERSION, MATERIAL_RECORD_SIZE,
    MATERIAL_SECTION_HEADER_SIZE, MATERIAL_SECTION_VERSION, MATERIAL_V1_RECORD_SIZE, MAX_MATERIALS,
    MAX_SUBMESH_RANGES, SUBMESH_RANGE_SIZE, TEXTURE_SAMPLER_RECORD_SIZE,
};
pub use mesh_section::{
    decode_mesh_section, encode_mesh_section, parse_mesh_header, MeshMiniHeader, MeshSectionError,
    FLAG_U16_INDICES, MAX_TRIANGLE_COUNT, MAX_VERTEX_COUNT, MESH_MINI_HEADER_SIZE,
};
pub use metric_check::{
    proposed_metric_descriptor, verify_descriptor_against_reality, MetricBranchDescriptor,
    MetricCompletenessDescriptor, MetricDivergence, MetricKind, BOUNDARY_CLIQUE_BRANCH_INDEX,
    METRIC_BRANCH_COUNT,
};
pub use metric_trait_gate::{
    measure_aabb_extents_zero_heap, verify_fauna_vs_vehicle_scale_invariant_zero_heap,
    verify_metric_trait_bounds_zero_heap, MetricTraitEnvelope, MetricTraitGateViolation,
    ENVELOPE_AQUILA_AUDAX, ENVELOPE_CORYMBIA_APARRERINJA, ENVELOPE_FIELD_UTILITY_4WD,
    ENVELOPE_MACROPUS_GIGANTEUS, ENVELOPE_ORNITHORHYNCHUS_ANATINUS, ENVELOPE_VOMBATUS_URSINUS,
};
pub use morph_section::{
    apply_morph_targets_zero_heap, decode_morph_section_into, dequantize_morph_delta,
    encode_morph_section, morph_section_encoded_len, quantize_morph_delta, MorphSectionError,
    MorphSectionHeader, QuantizedMorphDelta, FLAG_MORPH_DENSE, FLAG_MORPH_HAS_NORMALS,
    FLAG_MORPH_HAS_TANGENTS, FLAG_MORPH_ONTOGENETIC_BIND, FLAG_MORPH_SPARSE, MAGIC_MRP1,
    MAX_MORPH_DELTAS, MAX_MORPH_TARGETS, MORPH_SECTION_HEADER_SIZE, MORPH_SECTION_VERSION,
    QUANTIZED_MORPH_DELTA_SIZE,
};
pub use multiscale_strata_section::{
    decode_multiscale_strata_section_into, decode_symbolic_rdf_cbor_ld,
    encode_multiscale_strata_section, encode_symbolic_rdf_cbor_ld, multiscale_strata_encoded_len,
    ComputationalStratumLevel, EmbodimentResolutionState, MultilingualLexicalTerm,
    MultiscaleStrataError, MultiscaleStrataHeader, NestedStratumNodeRecord, StratumConstituentKind,
    StratumInteractionRegime, SymbolicRdfCborLdPayload, MAX_NESTED_STRATUM_NODES,
    MAX_SYMBOLIC_CBOR_LD_BYTES, MULTISCALE_STRATA_HEADER_SIZE, MULTISCALE_STRATA_TAG,
    MULTISCALE_STRATA_VERSION, NESTED_STRATUM_NODE_SIZE, STRATUM_NO_PARENT,
    SYMBOLIC_CBOR_LD_HEADER_SIZE, SYMBOLIC_CBOR_LD_TAG, SYMBOLIC_CBOR_LD_VERSION,
};
pub use node_section::{
    parse_node_header, read_node, read_node_aos, read_node_soa, read_node_soa_lane,
    transpose_aos_to_soa, transpose_soa_to_aos, write_node_q_at, write_node_section_aos,
    write_node_section_soa, NodeMiniHeader, NodeSectionError, AXIS_COUNT, LAYOUT_AOS, LAYOUT_SOA,
    MAX_NODE_COUNT, NODE_MINI_HEADER_SIZE, TENSOR10D_SIZE,
};
pub use normal_section::{
    decode_mesh_frames, decode_mesh_frames_into, decode_mesh_frames_with_limits, decode_normals,
    decode_tangents, encode_mesh_frames, encode_normals, frame_encoded_len, inspect_mesh_frames,
    is_normal_section, MeshFrameDecodeLimits, MeshFrameLayout, MeshFrameStreams,
    NormalSectionError, MAX_NORMAL_COUNT, NORMAL_SECTION_HEADER_SIZE, NORMAL_SECTION_VERSION,
};
pub use procedural_synthesis::{
    decode_procedural_synthesis_section, encode_procedural_synthesis_section,
    evaluate_allometric_dimension, evaluate_log_spiral_2d, evaluate_pga_motor_oscillation,
    evaluate_smooth_minimum_sdf, evaluate_stress_cleavage_partition, evaluate_voronoi_cellular_f1,
    ProceduralSynthesisError, ProceduralSynthesisHeader, FLAG_ALLOMETRIC_GROWTH,
    FLAG_CELLULAR_VORONOI, FLAG_IMPLICIT_FILLET, FLAG_LOG_SPIRAL_ODE, FLAG_PGA_MOTOR_DYNAMICS,
    FLAG_STRESS_FRACTURE, MAGIC_PROC, PROCEDURAL_SYNTHESIS_HEADER_SIZE,
    PROCEDURAL_SYNTHESIS_SECTION_VERSION,
};
pub use provenance_section::{
    decode_provenance_section, encode_provenance_section, encoded_len as provenance_encoded_len,
    validate_provenance, ProvenanceMiniHeader, ProvenanceSectionError, ProvenanceSidecar,
    ProvenanceSidecarView, FLAG_HAS_VC, PROVENANCE_MAGIC, PROVENANCE_MINI_HEADER_SIZE,
    PROVENANCE_SECTION_VERSION,
};
pub use section::{
    encode_container, parse_section_table, AlignmentTier, SectionDescriptor, SectionInput,
    SectionTableError, SectionType, SECTION_DESCRIPTOR_SIZE,
};
#[cfg(any(
    not(target_arch = "wasm32"),
    feature = "portal",
    feature = "wasm-logic",
    feature = "wasm-scientific"
))]
pub use spatial_index_section::{
    decode_spatial_index_section, encode_spatial_index_section, DecodedSpatialIndex,
    SpatialIndexMiniHeader, SpatialIndexSectionError, SPATIAL_INDEX_MINI_HEADER_SIZE,
};
pub use surfel_section::{
    decode_octahedral_normal, decode_surfel_section, encode_octahedral_normal,
    encode_surfel_section, generate_surfel_from_cluster, SurfelBinaryRecord, SurfelSectionError,
    SurfelSectionMiniHeader, FLAG_SURFEL_GAUSSIAN_COVARIANCE, FLAG_SURFEL_HIERARCHICAL, MAGIC_SURF,
    SURFEL_MINI_HEADER_SIZE, SURFEL_RECORD_SIZE, SURFEL_SECTION_VERSION,
};
pub use texture_coordinate_container::{
    attach_texture_coordinate_section, read_texture_coordinate_section_into,
    TextureCoordinateContainerError,
};
pub use texture_coordinate_section::{
    decode_texture_coordinates_into, encode_texture_coordinate_section,
    texture_coordinate_section_count, TextureCoordinateSectionError,
    TEXTURE_COORDINATE_SECTION_HEADER_SIZE, TEXTURE_COORDINATE_SECTION_VERSION,
};
#[cfg(any(
    not(target_arch = "wasm32"),
    feature = "portal",
    feature = "wasm-logic",
    feature = "wasm-scientific"
))]
pub use topology_section::{
    decode_topology_section, encode_topology_section, TopologyMiniHeader, TopologySectionData,
    TopologySectionError, TOPOLOGY_MINI_HEADER_SIZE,
};
pub use typed_payloads::{
    inspect_container_mesh_frames, read_container_mesh_frames, read_container_mesh_frames_into,
    read_container_mesh_frames_with_limits, read_container_morph_targets_into,
    BoundInstanceOverride, InstanceOverrideIdentity, TypedPayload, TypedPayloadError,
    TypedPayloadResolver,
};

/// Versioned `.10d` container ABI. Increment only when public POD layouts or
/// caller-buffer contracts change. P0.1 sets this to 1; P0.2/P0.3 may raise it
/// when the section table + CRC lands.
pub const CONTAINER_10D_ABI_VERSION: u32 = 1;

// Explicit opaque retention is separate from strict typed section admission.
pub use section::{
    copy_opaque_container_into, inspect_opaque_container,
    replace_known_section_bytes_preserving_layout, OpaqueContainerView, OpaquePreservationBudget,
    OpaquePreservationError,
};
