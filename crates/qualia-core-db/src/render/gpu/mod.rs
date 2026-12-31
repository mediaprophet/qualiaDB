//! Cross-platform WebGPU viewport for the Qualia renderer SDK.
//!
//! Phenomenal viewport: projector (depth write) → ambient → optional T2 Kawase bloom.

#[cfg(not(target_arch = "wasm32"))]
pub use etalon_render::vbd_spatial_filter;

pub mod five_band_substrate;
pub use etalon_render::biome_scatter::{
    deterministic_cell_hash, BiomeGrassStats, BiomeWindUniformGpu, EcotopeGpuPatchGpu,
    GrassBladeInstance, GrassScatterConfig, SlabCullCountersGpu, SlabCullInputGpu, SlabCullStats,
    SlabInstanceVertex, SlabShadingMode,
};
pub use etalon_render::spectral::matter64_emf::{
    ironbow_lwir_linear_rgb, planck_band_radiance_w_m2_sr_um, solve_thermal_emf_reference,
    solve_thermal_emf_rk4_continuous, validate_reciprocal_topology, validate_thermal_emf_inputs,
    EmfWaveState, Matter64Record, SpectralConservationError, SpectralOpticalBands,
    ThermalEnvUniform, ThermalNodeTopology, WaveMatterPreset, WavebandProfile,
    DEFAULT_AMBIENT_TEMP_K, STEFAN_BOLTZMANN_W_M2_K4, THERMAL_NODE_FLAG_COUPLED_NEIGHBOR,
    THERMAL_NODE_FLAG_EXPOSED_SURFACE, THERMAL_NODE_UNCOUPLED,
};
pub use etalon_render::terrain::{
    TerrainDecalGpu, TerrainLayerParamsGpu, TerrainLayerTextures, TerrainMaterialConfig,
    TerrainMeshInput, TerrainUniformGpu, TerrainVertex, MAX_TERRAIN_DECALS, MAX_TERRAIN_LAYERS,
};
pub use etalon_render::meshlet_dag::{
    cpu_select_meshlet_cut, euler_bernoulli_cantilever_deflection_m,
    euler_bernoulli_cantilever_state_m, euler_bernoulli_deformed_vertex_pos_m,
    meshlet_error_threshold_px_for_tier, meshlet_projection_scale, pack_meshlet_lod_tag,
    project_meshlet_error_px, validate_meshlet_clusters_monotonic, CohortDeformUniform,
    CohortDescriptor, CohortRestVertexGpu, CohortValidationError, MeshletClusterGpu,
    MeshletCutCountersGpu, MeshletCutUniform, MeshletValidationError,
    COHORT_FLAG_ACOUSTIC_EMITTER, COHORT_FLAG_THERMAL_ACTIVE, COHORT_FLAG_WIND_COUPLED,
    COHORT_KNOWN_FLAGS, MESHLET_ROOT_ERROR_SENTINEL,
};
pub use etalon_render::anvil_runtime::{
    validate_no_silent_downgrade, verify_monotonic_tier_progression, verify_tier_slice,
    AnvilAoMode, AnvilGiLadderTier, AnvilRuntimeError, AnvilRuntimeProfile, AnvilSsrMode,
    AnvilTraceSummary, EtalonTierKnobSet, OUTPUT_MODE_OUT01_REC2020_HDR,
    OUTPUT_MODE_OUT06_WEBGL2_ATLAS, OUTPUT_MODE_OUT07_MULTI_FRUSTUM_DISPLAY,
};
pub use etalon_render::output_adaptation::OutputAdaptationMode;
pub use etalon_render::output_adaptation_out07::{
    evaluate_out07_pixel_reference, validate_out07_shader_prism, MultiFrustumUniforms,
    OffAxisFrustum, Out07DisplayOetf, Out07Error, OA_MODE_OUT07_MULTI_FRUSTUM,
    OUT07_FLAG_APPLY_OVERSCAN_CROP, OUT07_FLAG_BYPASS_WARP_AND_BLEND,
    OUT07_FLAG_ENABLE_HARDING_POST, OUT07_FLAG_HAS_BEZEL_MASK, OUT07_FLAG_USE_LUT_3D,
    OUT07_FLAG_USE_WARP_MAP,
};
pub use etalon_render::verification_telemetry::{
    strict_no_fallback_enabled, AovOutputMode, PassTraceEntry, RenderFallbackCounters,
    RenderPassTrace,
};
pub mod cluster_sync;
pub mod multi_gpu;
pub mod visibility_cohorts;
pub use five_band_substrate::*;
pub use portal_gpu::cohort_deform::CohortDeformPassSummary;
pub use portal_gpu::indirect_slab::{SlabAssetInput, SlabInstanceInput, SLAB_REP_BREP};
pub use portal_gpu::meshlet_dag_gpu::MeshletCutPassSummary;
pub use portal_gpu::thermal_emf::ThermalEmfPassSummary;

mod ao;
mod atmosphere;
mod gpu_timing;
mod instance_group_upload;
mod instance_group_visibility;
mod instance_groups;
mod instance_stream;
mod instance_visibility;
mod material_draws;
mod material_pipelines;
mod material_textures;
mod material_webgl2;
mod materials;
mod picking;
pub use instance_stream::MeshInstanceUploadError;
mod texture_precomputed;
mod texture_residency;
pub use temporal_resolve_gpu::{
    TemporalProducerAvailability, TemporalProducerViews, TemporalResolveGpu, TemporalResolveInputs,
    TemporalSubmissionState,
};
pub use texture_mips::AlphaCoverageDiagnostics;
pub use texture_mips::TextureMipSemantic;
pub use texture_residency::{TextureColorSpace, TextureUploadError};
mod animated_upload;
pub mod holographic;
mod source_frame;
pub use holographic::{HolographicNodeGpu, HolographicPipelineGpu, HolographicPrimitive};
pub mod ibl_cubemap;
pub use ibl_cubemap::{
    cubemap_face_uv_to_direction, eval_procedural_sky_radiance_zero_heap,
    integrate_split_sum_brdf_zero_heap, IblCubemapGenerator, IblCubemapParams,
    IBL_CUBEMAP_CONVOLVE_WGSL,
};
pub mod indirect_cull;
pub use indirect_cull::{
    build_hzb_mip_chain_zero_heap, cull_and_select_lod_indirect_zero_heap,
    select_lod_tier_with_hysteresis, CullUniformsGpu, DrawIndexedIndirectCommand, HzbPyramidView,
    IndirectCullPipelineGpu, IndirectCullStreamCounts, InstanceCullDescriptor,
    RepresentationPolicy,
};
pub mod mesh_slab;
pub use etalon_render::lighting::GiQualityTier;
pub use mesh_slab::{
    AssetRepresentationKind, MeshSlabArenaDescriptor, MeshSlabArenaGpu, MeshSlabVertex,
    ProceduralSynthesisGpu, ResidentAssetEntry, SkinAttrVertex, SlabRange, SlabRangeAllocator,
    SubmeshSlice,
};
pub use portal_gpu::lighting_passes::{
    ClusterGridParamsGpu, ClusterLightMasksUniformGpu, ClusterLightPipelineGpu,
    DeferredSpectralResolvePipelineGpu, DielectricVolumeIopGpu, FoliageLodPipelineGpu,
    SceneLightGpu, SceneLightsUniformGpu, MAX_SCENE_LIGHTS,
};
pub use shadows::{
    camera_csm_4_sun_view_projections, compute_csm_4_splits_zero_heap, csm_cascade_blend_factor,
    Csm4ShadowUniform, ShadowAtlasAllocator, SpotPointShadowAtlasSlot, CSM_4_CASCADE_COUNT,
};
pub mod emf_cue_bridge;
pub mod botanical_impostor;
pub mod clouds_and_planar_refl;
pub mod cull_hierarchy;
pub mod emissive_v1;
pub mod frame_lock;
pub mod hydrology_expansion;
pub mod lod_stack;
pub mod astro_and_diag_lenses;
pub mod multiphysics_r4d;
pub mod p64_ntc_gs_h6;
pub mod procedural_instancing;
pub mod quantized_vertex;
pub mod softbody_crowds_r4e;
pub mod standalone_budget;
pub mod transport_4d_stokes;
pub mod weather_and_field_bus;
pub mod wesl_graph_runtime;
pub mod xr_vrs_projections;
pub mod emissive_v2_gi;
mod mesh_normals;
mod mesh_upload;
mod output_pass;
pub mod residency_budget;
mod scene_depth;
mod shadows;
mod sky;
mod temporal_producers_gpu;
mod temporal_resolve_gpu;
mod texture_mips;
mod water;
pub use frame_lock::*;

use crate::gpu_context::{
    ambient_draw_instances, global_vram_ledger, universe_orchestrator, ComputeUniverse,
    OperationalMode,
};
use crate::render::camera::CameraState;
use crate::render::pga::{motor_to_mat4_col, Motor};
use crate::render::physics::{Aabb, Joint};
use crate::render::telemetry::{
    AmbientUniforms, CameraUniform, ObserverStandpoint, ParticleInstance, SystemTelemetry,
};
use crate::tensor::buffer_export::{read_tensor_at, tensor_node_count, TENSOR_STRIDE};

use std::sync::Arc;

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
thread_local! {
    static PORTAL_GPU_INIT_ABORTED: std::cell::Cell<bool> = std::cell::Cell::new(false);
    static PORTAL_GPU_CANVAS_CLAIMED: std::cell::Cell<bool> = std::cell::Cell::new(false);
}

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
/// Resets portal-GPU init flags.
pub(crate) fn reset_portal_gpu_init_flags() {
    PORTAL_GPU_INIT_ABORTED.with(|c| c.set(false));
    PORTAL_GPU_CANVAS_CLAIMED.with(|c| c.set(false));
}

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
/// Aborts portal-GPU init.
pub(crate) fn abort_portal_gpu_init() {
    PORTAL_GPU_INIT_ABORTED.with(|c| c.set(true));
}

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
/// `true` when init was aborted.
pub(crate) fn portal_gpu_init_aborted() -> bool {
    PORTAL_GPU_INIT_ABORTED.with(|c| c.get())
}

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
/// `true` when the canvas is claimed.
pub(crate) fn portal_gpu_canvas_claimed() -> bool {
    PORTAL_GPU_CANVAS_CLAIMED.with(|c| c.get())
}

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
/// Marks the canvas claimed.
pub(crate) fn mark_portal_gpu_canvas_claimed() {
    PORTAL_GPU_CANVAS_CLAIMED.with(|c| c.set(true));
}

/// Static ambient SSBO capacity — draw count is throttled per `VramLedger` mode.
const MAX_AMBIENT_INSTANCES: usize = 50_000;

/// Creates `ao-prepass-camera-layout`.
pub(super) fn create_ao_prepass_camera_layout(device: &etalon::Device) -> etalon::BindGroupLayout {
    device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("qualia-ao-prepass-camera-layout"),
        entries: &[
            uniform_128_bind_entry(0, etalon::ShaderStages::VERTEX_FRAGMENT),
            uniform_128_bind_entry(1, etalon::ShaderStages::VERTEX_FRAGMENT),
            etalon::BindGroupLayoutEntry {
                binding: 2,
                visibility: etalon::ShaderStages::FRAGMENT,
                ty: etalon::BindingType::Buffer {
                    ty: etalon::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(
                        std::mem::size_of::<ao::AoUniform>() as u64,
                    ),
                },
                count: None,
            },
        ],
    })
}

/// Creates `ao-prepass-camera-bind`.
pub(super) fn create_ao_prepass_camera_bind(
    device: &etalon::Device,
    layout: &etalon::BindGroupLayout,
    camera: &etalon::Buffer,
    observer: &etalon::Buffer,
    ao: &etalon::Buffer,
) -> etalon::BindGroup {
    device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("qualia-ao-prepass-camera-and-uniform"),
        layout,
        entries: &[
            etalon::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            },
            etalon::BindGroupEntry {
                binding: 1,
                resource: observer.as_entire_binding(),
            },
            etalon::BindGroupEntry {
                binding: 2,
                resource: ao.as_entire_binding(),
            },
        ],
    })
}

/// Creates `mesh-frame-layout`. When `include_wind_grid_storage` is true (WebGPU/Native),
/// appends `@binding(18)` (`wind_grid_buf` `VERTEX` read-only storage buffer for foliage sway).
pub(super) fn create_mesh_frame_layout(
    device: &etalon::Device,
    include_wind_grid_storage: bool,
) -> etalon::BindGroupLayout {
    let uniform_entry = |binding, visibility, size| etalon::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: etalon::BindingType::Buffer {
            ty: etalon::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: std::num::NonZeroU64::new(size),
        },
        count: None,
    };
    let depth_array_entry = |binding| etalon::BindGroupLayoutEntry {
        binding,
        visibility: etalon::ShaderStages::FRAGMENT,
        ty: etalon::BindingType::Texture {
            sample_type: etalon::TextureSampleType::Depth,
            view_dimension: etalon::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    };
    let depth_texture_entry = |binding| etalon::BindGroupLayoutEntry {
        binding,
        visibility: etalon::ShaderStages::FRAGMENT,
        ty: etalon::BindingType::Texture {
            sample_type: etalon::TextureSampleType::Depth,
            view_dimension: etalon::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let float_texture_entry = |binding| etalon::BindGroupLayoutEntry {
        binding,
        visibility: etalon::ShaderStages::FRAGMENT,
        ty: etalon::BindingType::Texture {
            sample_type: etalon::TextureSampleType::Float { filterable: false },
            view_dimension: etalon::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let mut entries = vec![
        uniform_128_bind_entry(0, etalon::ShaderStages::VERTEX_FRAGMENT),
        uniform_128_bind_entry(1, etalon::ShaderStages::VERTEX_FRAGMENT),
        depth_array_entry(2),
        depth_texture_entry(3),
        etalon::BindGroupLayoutEntry {
            binding: 4,
            visibility: etalon::ShaderStages::FRAGMENT,
            ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Comparison),
            count: None,
        },
        uniform_entry(
            5,
            etalon::ShaderStages::VERTEX_FRAGMENT,
            std::mem::size_of::<shadows::Csm4ShadowUniform>() as u64,
        ),
        float_texture_entry(6),
        float_texture_entry(7),
        uniform_entry(
            8,
            etalon::ShaderStages::FRAGMENT,
            std::mem::size_of::<ao::AoUniform>() as u64,
        ),
        uniform_entry(
            9,
            etalon::ShaderStages::VERTEX_FRAGMENT,
            std::mem::size_of::<atmosphere::AtmosphereUniform>() as u64,
        ),
        etalon::BindGroupLayoutEntry {
            binding: 10,
            visibility: etalon::ShaderStages::FRAGMENT,
            ty: etalon::BindingType::Texture {
                sample_type: etalon::TextureSampleType::Float { filterable: true },
                view_dimension: etalon::TextureViewDimension::Cube,
                multisampled: false,
            },
            count: None,
        },
        etalon::BindGroupLayoutEntry {
            binding: 11,
            visibility: etalon::ShaderStages::FRAGMENT,
            ty: etalon::BindingType::Texture {
                sample_type: etalon::TextureSampleType::Float { filterable: true },
                view_dimension: etalon::TextureViewDimension::Cube,
                multisampled: false,
            },
            count: None,
        },
        etalon::BindGroupLayoutEntry {
            binding: 12,
            visibility: etalon::ShaderStages::FRAGMENT,
            ty: etalon::BindingType::Texture {
                sample_type: etalon::TextureSampleType::Float { filterable: true },
                view_dimension: etalon::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        etalon::BindGroupLayoutEntry {
            binding: 13,
            visibility: etalon::ShaderStages::FRAGMENT,
            ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
            count: None,
        },
        uniform_entry(
            14,
            etalon::ShaderStages::FRAGMENT,
            std::mem::size_of::<SceneLightsUniformGpu>() as u64,
        ),
        uniform_entry(
            15,
            etalon::ShaderStages::FRAGMENT,
            std::mem::size_of::<ClusterLightMasksUniformGpu>() as u64,
        ),
        uniform_entry(
            16,
            etalon::ShaderStages::FRAGMENT,
            std::mem::size_of::<shadows::LocalShadowAtlasUniform>() as u64,
        ),
        uniform_entry(
            17,
            etalon::ShaderStages::FRAGMENT,
            std::mem::size_of::<etalon_render::lighting::DdgiVolumeUniform>() as u64,
        ),
    ];
    if include_wind_grid_storage {
        entries.push(etalon::BindGroupLayoutEntry {
            binding: 18,
            visibility: etalon::ShaderStages::VERTEX,
            ty: etalon::BindingType::Buffer {
                ty: etalon::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: std::num::NonZeroU64::new(16),
            },
            count: None,
        });
    }
    device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-mesh-frame-lighting-layout"),
        entries: &entries,
    })
}

#[allow(clippy::too_many_arguments)]
/// Creates `mesh-frame-bind`.
pub(super) fn create_mesh_frame_bind(
    device: &etalon::Device,
    layout: &etalon::BindGroupLayout,
    camera: &etalon::Buffer,
    observer: &etalon::Buffer,
    csm_array_view: &etalon::TextureView,
    local_shadow_atlas_view: &etalon::TextureView,
    shadow_sampler: &etalon::Sampler,
    shadow_uniform: &etalon::Buffer,
    local_shadow_uniform: &etalon::Buffer,
    ao_view: &etalon::TextureView,
    ao_surface_view: &etalon::TextureView,
    ao_uniform: &etalon::Buffer,
    atmosphere_uniform: &etalon::Buffer,
    ibl: &IblCubemapGenerator,
    brdf_or_ddgi_view: &etalon::TextureView,
    cluster_lights: &ClusterLightPipelineGpu,
    ddgi_volume: &etalon::Buffer,
    wind_grid_buf: Option<&etalon::Buffer>,
) -> etalon::BindGroup {
    let mut entries = vec![
        etalon::BindGroupEntry {
            binding: 0,
            resource: camera.as_entire_binding(),
        },
        etalon::BindGroupEntry {
            binding: 1,
            resource: observer.as_entire_binding(),
        },
        etalon::BindGroupEntry {
            binding: 2,
            resource: etalon::BindingResource::TextureView(csm_array_view),
        },
        etalon::BindGroupEntry {
            binding: 3,
            resource: etalon::BindingResource::TextureView(local_shadow_atlas_view),
        },
        etalon::BindGroupEntry {
            binding: 4,
            resource: etalon::BindingResource::Sampler(shadow_sampler),
        },
        etalon::BindGroupEntry {
            binding: 5,
            resource: shadow_uniform.as_entire_binding(),
        },
        etalon::BindGroupEntry {
            binding: 6,
            resource: etalon::BindingResource::TextureView(ao_view),
        },
        etalon::BindGroupEntry {
            binding: 7,
            resource: etalon::BindingResource::TextureView(ao_surface_view),
        },
        etalon::BindGroupEntry {
            binding: 8,
            resource: ao_uniform.as_entire_binding(),
        },
        etalon::BindGroupEntry {
            binding: 9,
            resource: atmosphere_uniform.as_entire_binding(),
        },
        etalon::BindGroupEntry {
            binding: 10,
            resource: etalon::BindingResource::TextureView(&ibl.irradiance_cubemap_view),
        },
        etalon::BindGroupEntry {
            binding: 11,
            resource: etalon::BindingResource::TextureView(&ibl.specular_cubemap_view),
        },
        etalon::BindGroupEntry {
            binding: 12,
            resource: etalon::BindingResource::TextureView(brdf_or_ddgi_view),
        },
        etalon::BindGroupEntry {
            binding: 13,
            resource: etalon::BindingResource::Sampler(&ibl.sampler),
        },
        etalon::BindGroupEntry {
            binding: 14,
            resource: cluster_lights.scene_lights_buf.as_entire_binding(),
        },
        etalon::BindGroupEntry {
            binding: 15,
            resource: cluster_lights.cluster_masks_buf.as_entire_binding(),
        },
        etalon::BindGroupEntry {
            binding: 16,
            resource: local_shadow_uniform.as_entire_binding(),
        },
        etalon::BindGroupEntry {
            binding: 17,
            resource: ddgi_volume.as_entire_binding(),
        },
    ];
    if let Some(wind_buf) = wind_grid_buf {
        entries.push(etalon::BindGroupEntry {
            binding: 18,
            resource: wind_buf.as_entire_binding(),
        });
    }
    device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("portal-mesh-frame-lighting-bind"),
        layout,
        entries: &entries,
    })
}

/// `portal_fixed_buffer_bytes`.
pub(super) fn portal_fixed_buffer_bytes() -> Option<u64> {
    [
        std::mem::size_of::<AmbientUniforms>(),
        std::mem::size_of::<SystemTelemetry>(),
        std::mem::size_of::<CameraUniform>(),
        std::mem::size_of::<ObserverStandpoint>(),
        std::mem::size_of::<[[f32; 4]; 4]>(),
        std::mem::size_of::<crate::render::skeletal::SkinningPaletteUniform>(),
        std::mem::size_of::<shadows::Csm4ShadowUniform>(),
        std::mem::size_of::<shadows::LocalShadowAtlasUniform>(),
        (shadows::LOCAL_SHADOW_UNIFORM_STRIDE as usize) * shadows::MAX_LOCAL_SHADOW_SLOTS,
        std::mem::size_of::<ao::AoUniform>(),
    ]
    .into_iter()
    .try_fold(0u64, |total, size| total.checked_add(size as u64))
}
const HDR_FORMAT: etalon::TextureFormat = etalon::TextureFormat::Rgba16Float;
type BloomChain = etalon_render::bloom::BloomChain<crate::gpu_context::VramReservation<'static>>;
/// WebGPU phenomenal viewport — tensor projector + ambient particles.
/// GPU buffers for an imported triangle mesh (Phase 1.2). Positions are model-space `f32x3`
/// (already centred + scaled to the orbit frame by the caller); `index_count` is `triangles * 3`.
struct MeshGpu {
    buffers: etalon_render::mesh::MeshBuffers<crate::gpu_context::VramReservation<'static>>,
    material_gpu: materials::MaterialGpu,
    webgl2_material_bgs: Option<material_webgl2::WebGl2MaterialGpuSet>,
    material_records: Vec<crate::container_10d::MaterialRecord>,
    material_svt_bindings: Vec<([u8; 32], [f32; 4], [f32; 2])>,
    shadow_draws: Vec<materials::MaterialDraw>,
    receives_shadows: bool,
    // Cold-path source geometry retained so pose updates can refresh normals
    // without allocating or reading back the GPU buffers.
    cpu_positions: Vec<[f32; 3]>,
    cpu_indices: Vec<u32>,
    static_bounds: Option<Aabb>,
    normal_workspace: mesh_normals::MeshNormalWorkspace,
}

impl std::ops::Deref for MeshGpu {
    type Target = etalon_render::mesh::MeshBuffers<crate::gpu_context::VramReservation<'static>>;
    fn deref(&self) -> &Self::Target {
        &self.buffers
    }
}

fn default_gpu_tangent(normal: [f32; 3]) -> [f32; 4] {
    let axis = if normal[0].abs() < 0.8 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let cross = [
        normal[1] * axis[2] - normal[2] * axis[1],
        normal[2] * axis[0] - normal[0] * axis[2],
        normal[0] * axis[1] - normal[1] * axis[0],
    ];
    let length = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
    if length > f32::EPSILON {
        [cross[0] / length, cross[1] / length, cross[2] / length, 1.0]
    } else {
        [1.0, 0.0, 0.0, 1.0]
    }
}

pub struct PortalGpu {
    pass_timings: gpu_timing::PassTimings,
    device: Arc<etalon::Device>,
    queue: Arc<etalon::Queue>,
    device_lost: Arc<std::sync::atomic::AtomicBool>,
    surface: Option<etalon::Surface<'static>>,
    config: Option<etalon::SurfaceConfiguration>,
    offscreen_texture: Option<etalon::Texture>,
    /// Cached view of the offscreen texture — avoids `create_view` per frame.
    /// Invalidated (set to `None`) when the texture is recreated (resize).
    offscreen_view: Option<etalon::TextureView>,
    readback_buf: Option<etalon::Buffer>,
    readback_bytes_per_row: u32,
    _readback_staging_reservation: Option<crate::gpu_context::VramReservation<'static>>,
    color_format: etalon::TextureFormat,
    scene_depth: scene_depth::SceneDepthOwner,
    temporal_resolve: Option<temporal_resolve_gpu::TemporalResolveGpu>,
    temporal_producers: Option<temporal_producers_gpu::TemporalProducersGpu>,
    temporal_reset_pending: bool,
    previous_camera_view_projection: Option<crate::render::temporal_producers::Mat4ColumnMajor>,
    picking_texture: etalon::Texture,
    picking_view: etalon::TextureView,
    _frame_target_reservation: crate::gpu_context::VramReservation<'static>,
    _fixed_buffer_reservation: crate::gpu_context::VramReservation<'static>,
    picking_pipeline: etalon::RenderPipeline,
    mesh_picking_pipeline: portal_gpu::init_pipelines::LazyMeshPickingPipeline,
    pick_readback: etalon_render::picking_readback::PickingReadback<
        crate::gpu_context::VramReservation<'static>,
    >,
    pick_semantic_result: Option<crate::render::portal_load_10d::SemanticSurfacePick>,
    /// Values aligned with the cold source stream for partitioned section draws.
    pick_group_metadata: Vec<etalon_render::picking_readback::MeshPickMetadata>,
    pick_group_iris: std::collections::BTreeMap<u64, String>,
    ambient_pipeline: etalon::RenderPipeline,
    projector_pipeline: etalon::RenderPipeline,
    sky_pipeline: etalon::RenderPipeline,
    ambient_pipeline_hdr: Option<etalon::RenderPipeline>,
    projector_pipeline_hdr: Option<etalon::RenderPipeline>,
    sky_pipeline_hdr: Option<etalon::RenderPipeline>,
    mesh_pipeline: material_pipelines::MaterialPipelines,
    mesh_pipeline_blend: material_pipelines::MaterialPipelines,
    mesh_pipeline_hdr: Option<material_pipelines::MaterialPipelines>,
    mesh_pipeline_hdr_blend: Option<material_pipelines::MaterialPipelines>,
    mesh_material_layout: etalon::BindGroupLayout,
    webgl2_material_layout: Option<etalon::BindGroupLayout>,
    webgl2_rgba8_cache: std::collections::BTreeMap<[u8; 32], material_webgl2::WebGl2Rgba8Source>,
    mesh_texture_layout: etalon::BindGroupLayout,
    mesh_frame_layout: etalon::BindGroupLayout,
    mesh_frame_bind: etalon::BindGroup,
    ao_prepass_camera_layout: etalon::BindGroupLayout,
    ao_prepass_camera_bind: etalon::BindGroup,
    shadow_target: Option<shadows::ShadowTarget>,
    _shadow_fallback_array_texture: etalon::Texture,
    shadow_fallback_array_view: etalon::TextureView,
    shadow_fallback_d2_view: etalon::TextureView,
    shadow_enabled: bool,
    shadow_map_dirty: bool,
    shadow_uniform_buf: etalon::Buffer,
    shadow_uniform_bind: etalon::BindGroup,
    shadow_sampler: etalon::Sampler,
    shadow_uniform_cpu: shadows::Csm4ShadowUniform,
    shadow_pipelines: [etalon::RenderPipeline; shadows::CSM_4_CASCADE_COUNT],
    local_shadow_atlas_target: Option<shadows::LocalShadowAtlasTarget>,
    local_shadow_atlas_uniform_buf: etalon::Buffer,
    local_shadow_atlas_uniform_cpu: shadows::LocalShadowAtlasUniform,
    local_shadow_pass_uniform_buf: etalon::Buffer,
    local_shadow_pass_bind: etalon::BindGroup,
    local_shadow_pipeline: etalon::RenderPipeline,
    local_shadow_dirty: bool,
    local_shadow_mesh_generation: u64,
    mesh_model_layout: etalon::BindGroupLayout,
    mesh_instance_layout: etalon::BindGroupLayout,
    /// Complete source stream retained for shadow-caster correctness.
    mesh_instances: instance_stream::GpuInstanceStream,
    /// Camera-visible compact stream used by the forward and AO passes.
    visible_mesh_instances: instance_stream::GpuInstanceStream,
    /// Bounded CPU-side source/scratch storage. These vectors are allocated at renderer creation;
    /// camera-driven culling and compaction reuse them without frame-time heap growth.
    mesh_instance_source: Vec<crate::render::instance_culling::GpuInstanceRecord>,
    mesh_instance_groups: Vec<instance_groups::MeshInstanceGroup>,
    visible_instance_indices: Vec<u32>,
    visible_instance_scratch: Vec<crate::render::instance_culling::GpuInstanceRecord>,
    last_visibility_key: Option<([[f32; 4]; 4], [[f32; 4]; 4])>,
    ao_targets: Option<ao::AoTargets>,
    ao_uniform_buf: etalon::Buffer,
    atmosphere_uniform_buf: etalon::Buffer,
    ao_enabled: bool,
    ao_radius: f32,
    ao_strength: f32,
    ao_bias: f32,
    ao_sample_count: u32,
    ao_frame_index: u32,
    ao_prev_view_projection: Option<[[f32; 4]; 4]>,
    ao_history_valid: bool,
    ao_mesh_generation: u64,
    material_texture_defaults: material_textures::MaterialTextureDefaults,
    mip_generator: texture_mips::MipGenerator,
    resident_textures: texture_residency::ResidentTextureMap,
    mesh: Option<MeshGpu>,
    mesh_generation: u64,
    source_motion: crate::render::source_frame::SourceFrameState,
    water: water::WaterGpu,
    terrain: Option<Box<portal_gpu::terrain::TerrainGpu>>,
    indirect_slab: Option<Box<portal_gpu::indirect_slab::IndirectSlabGpu>>,
    biome_grass: Option<Box<portal_gpu::biome_scatter::BiomeGrassGpu>>,
    model_buf: etalon::Buffer,
    mesh_model_bind: etalon::BindGroup,
    skinning: portal_gpu::skinning::MeshSkinningGpu,
    svt: Option<Box<portal_gpu::svt::SvtRuntimeGpu>>,
    svt_tier: etalon_render::texture_codec::AnvilSvtTier,
    slab_hzb_occluders: Option<(Vec<[f32; 3]>, Vec<u32>)>,
    gi_ssr_enabled: bool,
    gi_multi_display_seam_safe: bool,
    meshlet_error_threshold_px: f32,
    pending_cohort_forcing: Option<([f32; 3], [f32; 3], f32, f32, f32)>,
    pending_cohort_phase_lag: Option<(bool, f32)>,
    artefact_joint: Option<Joint>,
    /// Sim-time at which the current joint was engaged; the joint is driven by *elapsed* time
    /// (`time − artefact_t0`), not absolute sim-time, so a slide/spin always starts from rest when
    /// armed (set lazily on the first frame after `set_artefact_joint`).
    artefact_t0: Option<f32>,
    mesh_base_aabb: Option<Aabb>,
    artefact_world: Option<Aabb>,
    last_admitted: Motor,
    last_refused: bool,
    bloom: Option<BloomChain>,
    output_chain: Option<output_pass::OutputChain>,
    bloom_policy_snapshot: bool,
    hdr_exposure_ev: f32,
    white_balance_gains: [f32; 3],
    ambient_bind_group_layout: etalon::BindGroupLayout,
    ambient_bind_group: etalon::BindGroup,
    projector_tensor_layout: etalon::BindGroupLayout,
    projector_camera_layout: etalon::BindGroupLayout,
    projector_camera_bind: etalon::BindGroup,
    projector_tensor_bind: Option<etalon::BindGroup>,
    holographic: Option<portal_gpu::holograph::RdfHolographGpu>,
    uniform_buf: etalon::Buffer,
    telemetry_buf: etalon::Buffer,
    camera_buf: etalon::Buffer,
    observer_buf: etalon::Buffer,
    camera: CameraState,
    camera_ext: crate::render::portal_camera_ext::ExtendedCameraSettings,
    anim_shadow_tick_counter: u32,
    base_organ_index_end: u32,
    ground_cutaway_opacity: f32,
    observer: ObserverStandpoint,
    particle_buf: etalon::Buffer,
    _particle_reservation: crate::gpu_context::VramReservation<'static>,
    tensor_raw_buf: Option<etalon::Buffer>,
    _tensor_field_reservation: Option<crate::gpu_context::VramReservation<'static>>,
    tensor_node_count: u32,
    /// Whether semantic Tensor10D nodes are projected as visible sprites.
    /// The tensor remains resident for picking when this is false.
    tensor_projection_enabled: bool,
    particle_count: u32,
    /// Whether the ambient particle field is drawn. **Off by default** and opt-in: the field is
    /// the tensor-node particle cloud (`generate_particles` / uploaded tensor); the mixer's
    /// "ambient" channel (or an explicit `set_ambient_enabled(true)`) turns it on. A Tensor10D
    /// upload never forces it — hosts that want the particle view enable it explicitly.
    ambient_enabled: bool,
    /// WebGPU compute dispatch state: pipeline cache + pending readback slot
    /// (plan §7.3 W6 — `Render.gpu_compute_dispatch` / `Render.gpu_compute_readback`).
    compute: compute::ComputeState,
    /// EMF 5D volumetric visualizer state (plan §7.3 W4).
    emf: emf_pipeline::EmfState,
    /// Pre-allocated uniform belt for zero-alloc buffer writes (VC3).
    /// Replaces per-frame `queue.write_buffer` calls (which each allocate
    /// a temporary staging buffer) with writes into a pre-mapped ring of
    /// staging buffers. Pool size 3 ensures the oldest buffer's copy has
    /// completed by the time we wrap around.
    uniform_belt: uniform_belt::UniformBelt,
    width: u32,
    height: u32,
    clear_color: [f64; 4],
    sky_enabled: bool,
    ibl_cubemap: IblCubemapGenerator,
    ibl_last_params: Option<IblCubemapParams>,
    cluster_lights: ClusterLightPipelineGpu,
    scene_lights: Vec<SceneLightGpu>,
    cluster_lights_dirty: bool,
    gi_ddgi: portal_gpu::gi_ddgi::DdgiRuntimeGpu,
    gi_reflections: Option<Box<portal_gpu::gi_reflections::GiReflectionsGpu>>,
    thermal_emf: Option<Box<portal_gpu::thermal_emf::ThermalEmfGpu>>,
    cohort_deform: Option<Box<portal_gpu::cohort_deform::CohortDeformGpu>>,
    meshlet_dag: Option<Box<portal_gpu::meshlet_dag_gpu::MeshletDagGpu>>,
    default_wind_grid_buf: etalon::Buffer,
    mesh_frame_has_wind_grid: bool,
    msaa_foliage_overlay: Option<portal_gpu::msaa_foliage::MsaaFoliageOverlay>,
    sota16: portal_gpu::sota16_bundle::Sota16PassesGpu,
    atmosphere_preset: crate::render::atmosphere::AtmospherePreset,
    fallback_counters: RenderFallbackCounters,
    last_pass_trace: RenderPassTrace,
    aov_output_mode: AovOutputMode,
}

impl PortalGpu {
    #[cfg(test)]
    /// Writes `data` to the uniform belt and unmaps.
    pub(crate) fn uniform_belt_write_and_unmap(&mut self, data: &[u8]) {
        self.uniform_belt.write_and_unmap(data);
    }
    #[cfg(test)]
    /// Records a belt copy.
    pub(crate) fn uniform_belt_record_copy(
        &self,
        encoder: &mut etalon::CommandEncoder,
        target: &etalon::Buffer,
        offset: etalon::BufferAddress,
    ) {
        self.uniform_belt.record_copy(encoder, target, offset);
    }
    #[cfg(test)]
    /// Advances the belt write head.
    pub(crate) fn uniform_belt_advance(&mut self) {
        self.uniform_belt.advance(&self.device);
    }
    #[cfg(test)]
    /// Uniform buffer for tests.
    pub(crate) fn uniform_buf_test(&self) -> etalon::Buffer {
        self.uniform_buf.clone()
    }

    /// Clamps `(width, height)` to `self.device.limits().max_texture_dimension_2d.max(1)` while
    /// preserving aspect ratio so high-DPI / ultrawide resizes never violate WebGPU texture limits.
    pub fn clamp_surface_extent(&self, width: u32, height: u32) -> (u32, u32) {
        let max_dim = self.device.limits().max_texture_dimension_2d.max(1);
        clamp_extent_preserving_aspect(width, height, max_dim)
    }

    /// Resizes to `width`×`height` (clamped to `max_texture_dimension_2d` preserving aspect ratio).
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(u32, u32), String> {
        self.pick_readback.invalidate(false);
        self.pick_semantic_result = None;
        if width == 0 || height == 0 {
            return Ok((self.width, self.height));
        }
        let (width, height) = self.clamp_surface_extent(width, height);
        if width == self.width && height == self.height {
            return Ok((self.width, self.height));
        }
        let offscreen = self.surface.is_none();
        let (width, height, frame_target_reservation, readback_staging_reservation) =
            reserve_view_resources(width, height, offscreen)?;
        let mut next_offscreen_texture = None;
        let mut next_offscreen_view = None;
        let mut next_readback_buf = None;
        let mut next_readback_bytes_per_row = self.readback_bytes_per_row;
        if offscreen {
            let texture = create_offscreen_texture(&self.device, self.color_format, width, height);
            next_offscreen_view =
                Some(texture.create_view(&etalon::TextureViewDescriptor::default()));
            next_offscreen_texture = Some(texture);
            next_readback_bytes_per_row = checked_padded_bytes_per_row(width)
                .ok_or_else(|| format!("readback row pitch overflow for width {width}"))?;
            next_readback_buf = Some(create_readback_buffer(
                &self.device,
                next_readback_bytes_per_row,
                height,
            ));
        }
        let temporal_was_enabled = self.temporal_resolve.take().is_some();
        self.temporal_producers.take();
        self.scene_depth.replace(&self.device, width, height);
        if temporal_was_enabled {
            let temporal_scene_format = if probe_hdr_format(&self.device) {
                HDR_FORMAT
            } else {
                self.color_format
            };
            self.temporal_resolve = temporal_resolve_gpu::TemporalResolveGpu::try_new(
                &self.device,
                width,
                height,
                temporal_scene_format,
                self.color_format,
            );
            self.temporal_producers = self.temporal_resolve.as_ref().and_then(|_| {
                temporal_producers_gpu::TemporalProducersGpu::try_new(
                    &self.device,
                    self.scene_depth.view(),
                    width,
                    height,
                )
            });
        }
        let (picking_texture, picking_view) = create_picking_texture(&self.device, width, height);
        if let (Some(surface), Some(config)) = (self.surface.as_ref(), self.config.as_mut()) {
            config.width = width;
            config.height = height;
            surface.configure(&self.device, config);
        }
        self.width = width;
        self.height = height;
        if offscreen {
            self.offscreen_texture = next_offscreen_texture;
            self.offscreen_view = next_offscreen_view;
            self.readback_bytes_per_row = next_readback_bytes_per_row;
            self.readback_buf = next_readback_buf;
            self._readback_staging_reservation = readback_staging_reservation;
        }
        self.picking_texture = picking_texture;
        self.picking_view = picking_view;
        self._frame_target_reservation = frame_target_reservation;
        self.temporal_reset_pending = true;
        self.previous_camera_view_projection = None;
        self.msaa_foliage_overlay = None;
        if let Some(slab) = self.indirect_slab.as_mut() {
            slab.invalidate_scene_depth();
        }
        self.rebuild_ao_resources();
        if let Some(gi_refl) = self.gi_reflections.as_mut() {
            gi_refl.resize(&self.device, width, height);
        }
        self.sync_bloom_targets();
        Ok((width, height))
    }

    pub(in crate::render::gpu) fn ensure_terrain(&mut self) -> &mut portal_gpu::terrain::TerrainGpu {
        if self.terrain.is_none() {
            let hdr_scene = self.ambient_pipeline_hdr.is_some()
                && self.projector_pipeline_hdr.is_some()
                && self.sky_pipeline_hdr.is_some()
                && self.mesh_pipeline_hdr.is_some();
            self.terrain = Some(Box::new(portal_gpu::terrain::TerrainGpu::new(
                &self.device,
                self.color_format,
                hdr_scene,
                &self.mesh_frame_layout,
                &self.mesh_model_layout,
                &self.shadow_uniform_layout(),
                &self.local_shadow_pass_layout(),
                &self.ao_prepass_camera_layout,
            )));
        }
        self.terrain.as_mut().expect("terrain initialized")
    }

    pub(in crate::render::gpu) fn ensure_indirect_slab(
        &mut self,
    ) -> &mut portal_gpu::indirect_slab::IndirectSlabGpu {
        if self.indirect_slab.is_none() {
            let hdr_scene = self.ambient_pipeline_hdr.is_some()
                && self.projector_pipeline_hdr.is_some()
                && self.sky_pipeline_hdr.is_some()
                && self.mesh_pipeline_hdr.is_some();
            let mut slab = Box::new(portal_gpu::indirect_slab::IndirectSlabGpu::new(
                &self.device,
                &self.queue,
                self.color_format,
                hdr_scene,
                &self.mesh_frame_layout,
                &self.shadow_uniform_layout(),
                &self.local_shadow_pass_layout(),
                &self.ao_prepass_camera_layout,
            ));
            if let Some((ref pos, ref idx)) = self.slab_hzb_occluders {
                slab.set_hzb_occluders(&self.device, pos, idx);
            }
            self.indirect_slab = Some(slab);
        }
        self.indirect_slab
            .as_mut()
            .expect("indirect_slab initialized")
    }

    pub(in crate::render::gpu) fn ensure_biome_grass(
        &mut self,
    ) -> &mut portal_gpu::biome_scatter::BiomeGrassGpu {
        if self.biome_grass.is_none() {
            let hdr_scene = self.ambient_pipeline_hdr.is_some()
                && self.projector_pipeline_hdr.is_some()
                && self.sky_pipeline_hdr.is_some()
                && self.mesh_pipeline_hdr.is_some();
            self.biome_grass = Some(Box::new(portal_gpu::biome_scatter::BiomeGrassGpu::new(
                &self.device,
                self.color_format,
                hdr_scene,
                &self.mesh_frame_layout,
                self.mesh_frame_has_wind_grid,
            )));
        }
        self.biome_grass
            .as_mut()
            .expect("biome_grass initialized")
    }

    pub(in crate::render::gpu) fn ensure_svt(&mut self) -> &mut portal_gpu::svt::SvtRuntimeGpu {
        if self.svt.is_none() {
            let mut svt = Box::new(portal_gpu::svt::SvtRuntimeGpu::new(
                &self.device,
                &self.camera_buf,
                &self.model_buf,
                &self.mesh_instance_layout,
                self.width,
                self.height,
            ));
            svt.set_tier(&self.device, self.svt_tier);
            self.svt = Some(svt);
        }
        self.svt.as_mut().expect("svt initialized")
    }

    pub(in crate::render::gpu) fn ensure_gi_reflections(
        &mut self,
    ) -> &mut portal_gpu::gi_reflections::GiReflectionsGpu {
        if self.gi_reflections.is_none() {
            let mut gi = Box::new(portal_gpu::gi_reflections::GiReflectionsGpu::new(
                &self.device,
                self.width,
                self.height,
                &self.mesh_frame_layout,
                &self.mesh_model_layout,
                &self.mesh_material_layout,
                &self.mesh_instance_layout,
            ));
            gi.set_ssr_enabled(self.gi_ssr_enabled);
            gi.set_multi_display_seam_safe(self.gi_multi_display_seam_safe);
            self.gi_reflections = Some(gi);
        }
        self.gi_reflections
            .as_mut()
            .expect("gi_reflections initialized")
    }

    pub(in crate::render::gpu) fn ensure_thermal_emf(
        &mut self,
    ) -> &mut portal_gpu::thermal_emf::ThermalEmfGpu {
        if self.thermal_emf.is_none() {
            self.thermal_emf = Some(Box::new(portal_gpu::thermal_emf::ThermalEmfGpu::new(
                &self.device,
            )));
        }
        self.thermal_emf
            .as_mut()
            .expect("thermal_emf initialized")
    }

    pub(in crate::render::gpu) fn ensure_cohort_deform(
        &mut self,
    ) -> &mut portal_gpu::cohort_deform::CohortDeformGpu {
        if self.cohort_deform.is_none() {
            let mut cd = Box::new(portal_gpu::cohort_deform::CohortDeformGpu::new(
                &self.device,
            ));
            if let Some((wl, tl, bl, ga, go)) = self.pending_cohort_forcing {
                cd.set_forcing(wl, tl, bl, ga, go);
            }
            if let Some((en, dt)) = self.pending_cohort_phase_lag {
                cd.set_wind_phase_lag(en, dt);
            }
            self.cohort_deform = Some(cd);
        }
        self.cohort_deform
            .as_mut()
            .expect("cohort_deform initialized")
    }

    pub(in crate::render::gpu) fn ensure_meshlet_dag(
        &mut self,
    ) -> &mut portal_gpu::meshlet_dag_gpu::MeshletDagGpu {
        if self.meshlet_dag.is_none() {
            self.meshlet_dag = Some(Box::new(portal_gpu::meshlet_dag_gpu::MeshletDagGpu::new(
                &self.device,
            )));
        }
        self.meshlet_dag
            .as_mut()
            .expect("meshlet_dag initialized")
    }

    fn shadow_uniform_layout(&self) -> etalon::BindGroupLayout {
        shadows::matrix_layout(&self.device)
    }

    fn local_shadow_pass_layout(&self) -> etalon::BindGroupLayout {
        shadows::local_shadow_matrix_layout(&self.device)
    }

    /// Reconcile the HDR bloom or portable SDR output chain with current budgets and policy.
    pub fn sync_bloom_targets(&mut self) {
        let bloom_wanted = portal_bloom_enabled() && probe_hdr_format(&self.device);
        if bloom_wanted {
            if let Some(ref bloom) = self.bloom {
                if bloom.hdr_extent() == (self.width, self.height) {
                    self.output_chain = None;
                    self.bloom_policy_snapshot = portal_bloom_enabled();
                    return;
                }
            }
        } else if let Some(ref output) = self.output_chain {
            if output.extent() == (self.width, self.height) {
                self.bloom = None;
                self.bloom_policy_snapshot = portal_bloom_enabled();
                return;
            }
        }

        // Release the alternate path before admitting the replacement. If the
        // preferred path does not fit, construct the SDR output path below.
        self.output_chain = None;
        if bloom_wanted {
            let mut bloom = create_bloom_chain(
                &self.device,
                self.width,
                self.height,
                self.color_format,
                self.hdr_exposure_ev,
            );
            if let Some(chain) = bloom.as_mut() {
                chain.white_balance_gains = self.white_balance_gains;
            }
            if let Some(ref chain) = bloom {
                let (hw, hh) = chain.hdr_extent();
                let (bw, bh) = chain.blur_extent();
                debug_assert_eq!(hw, self.width);
                debug_assert_eq!(hh, self.height);
                debug_assert_eq!(bw, (self.width / 2).max(1));
                debug_assert_eq!(bh, (self.height / 2).max(1));
                let _ = chain.texture_handles();
            }
            if bloom.is_some() {
                self.bloom = bloom;
                self.bloom_policy_snapshot = portal_bloom_enabled();
                return;
            }
        }

        self.bloom = None;
        let hdr_scene = self.ambient_pipeline_hdr.is_some()
            && self.projector_pipeline_hdr.is_some()
            && self.sky_pipeline_hdr.is_some()
            && self.mesh_pipeline_hdr.is_some();
        self.output_chain = output_pass::OutputChain::try_new(
            &self.device,
            self.width,
            self.height,
            if hdr_scene {
                HDR_FORMAT
            } else {
                self.color_format
            },
            self.color_format,
            self.hdr_exposure_ev,
            hdr_scene,
            self.white_balance_gains,
        );
        self.bloom_policy_snapshot = portal_bloom_enabled();
    }
}

// Phase 0.2a: render/gpu submodules (bloom post-pass, resource builders, particle field).
mod bloom;
mod compute;
mod debug_snapshot;
mod emf_pipeline;
#[cfg(target_arch = "wasm32")]
mod emf_present;
#[cfg(all(not(target_arch = "wasm32"), feature = "gpu-runtime"))]
mod native_device;
mod particles;
mod portal_gpu;
mod resources;
mod uniform_belt;

/// Maximum ordered material draws admitted for one resident mesh in the portable renderer.
pub const MAX_GPU_MATERIAL_DRAWS: usize = 65_536;

use bloom::*;
pub use compute::{ComputeBinding, ComputeBufferKind};
pub use emf_pipeline::{
    checked_field_bytes, checked_grid_cell_count, emf_cells_from_loaded,
    emf_field_cell_from_display, emf_field_cell_from_optical, emf_field_cell_from_record64,
    evaluate_display_slice_rgba8, full_spectrum_sigma_to_linear_rgb, EmfFieldCell, EmfPipeline,
    EmfPipelineDesc, EmfSliceUniform, EMF_VOLUMETRIC_WGSL,
};
pub use particles::particle_cap_for_mode;
pub use portal_gpu::post_optics::PostOpticsPassSummary;
pub use portal_gpu::refraction_glass::{
    GlassCameraUniformGpu, Mat5GlassUniformGpu, RefractionPassSummary, RefractiveGlassVertex,
};
pub use portal_gpu::volumetric_fog::VolumetricFogPassSummary;
pub use portal_gpu::wind_field::WindFieldPassSummary;
pub use portal_gpu::PORTAL_FOV_Y_RAD;
use particles::*;
use resources::*;

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "picking_tests.rs"]
mod picking_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "mesh_pixel_tests.rs"]
mod mesh_pixel_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "material_pixel_tests.rs"]
mod material_pixel_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "material_pixel_portal_tests.rs"]
mod material_pixel_portal_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "environment_probe_pixel_tests.rs"]
mod environment_probe_pixel_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "water_pixel_tests.rs"]
mod water_pixel_tests;
