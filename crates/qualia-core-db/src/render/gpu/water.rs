// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Persistent HMC water geometry and depth-owned transparent rendering.

use super::{depth_stencil_state_read_only, PortalGpu};
use crate::gpu_context::{global_vram_ledger, VramReservation, VramResourceClass};
use crate::render::gpu::uniform_belt::UniformBelt;
use crate::shaders::viewport::WATER_WGSL;
use bytemuck::{Pod, Zeroable};
use etalon::util::DeviceExt;

pub(super) const MAX_WATER_VERTICES: usize = 1_048_576;
pub(super) const MAX_WATER_INDICES: usize = 3_145_728;

/// Water quality tiers are deliberately numeric because the value crosses the
/// existing uniform ABI without adding another bind group or per-frame resource.
pub(super) const WATER_QUALITY_LOWER: u32 = 0;
pub(super) const WATER_QUALITY_BALANCED: u32 = 1;
pub(super) const WATER_QUALITY_CINEMATIC: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WaterUniform {
    colour_alpha: [f32; 4],
    wave: [f32; 4],
    quality: [f32; 4], // tier, reflection, foam, shore response
    viewport: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WaterVertex {
    position: [f32; 3],
    uv: [f32; 2],
    shore_distance: f32,
    shore_scale: f32,
}

pub(super) struct WaterGpu {
    hdr_supported: bool,
    // [hdr: 0|1][reverse_z: 0|1]
    pipelines: [[std::sync::OnceLock<etalon::RenderPipeline>; 2]; 2],
    builder: std::sync::Arc<dyn Fn(bool, bool) -> etalon::RenderPipeline + Send + Sync>,
    uniform_layout: etalon::BindGroupLayout,
    refract_sampler: etalon::Sampler,
    uniform_buf: etalon::Buffer,
    env_buf: etalon::Buffer,
    dynamics_buf: etalon::Buffer,
    uniform_bind: etalon::BindGroup,
    snapshot_pipelines: Option<water_snapshot::WaterSnapshotPipelines>,
    scene_snapshot: Option<water_snapshot::WaterSceneSnapshot>,
    scene_copy_extent: (u32, u32),
    uniform: WaterUniform,
    env_uniform: etalon_render::water_surface::AquaEnvironmentUniform,
    env_dirty: bool,
    dynamics_uniform: etalon_render::water_surface::AquaDynamicsUniform,
    dynamics_dirty: bool,
    vertex_buf: Option<etalon::Buffer>,
    index_buf: Option<etalon::Buffer>,
    index_count: u32,
    geometry_key: Option<u64>,
    geometry_bytes: u64,
    geometry_generation: u64,
    shoreline_edges: u32,
    shoreline_evaluations: u64,
    shoreline_working_bytes: u64,
    seam_safe_refraction_disabled: bool,
    _geometry_reservation: Option<VramReservation<'static>>,
}

fn geometry_key(positions: &[[f32; 3]], indices: &[u32]) -> u64 {
    // FNV-1a is sufficient for the cache key: the upload path still validates
    // every element, and a collision only costs a harmless skipped rebuild.
    let mut key = 0xcbf29ce484222325u64;
    for byte in bytemuck::cast_slice::<[f32; 3], u8>(positions)
        .iter()
        .chain(bytemuck::cast_slice::<u32, u8>(indices).iter())
    {
        key ^= u64::from(*byte);
        key = key.wrapping_mul(0x100000001b3);
    }
    key ^ ((positions.len() as u64) << 32) ^ indices.len() as u64
}

fn geometry_admission(
    positions: &[[f32; 3]],
    indices: &[u32],
    max_bytes: u64,
) -> Result<(u64, u64), String> {
    if positions.is_empty() || indices.is_empty() {
        return Ok((0, 0));
    }
    if positions.len() > MAX_WATER_VERTICES
        || indices.len() > MAX_WATER_INDICES
        || indices.len() % 3 != 0
        || indices
            .iter()
            .any(|&index| index as usize >= positions.len())
        || positions
            .iter()
            .any(|position| position.iter().any(|value| !value.is_finite()))
    {
        return Err("HMC water geometry exceeds bounded or finite-input contract".into());
    }
    let bytes = (positions.len() as u64)
        .checked_mul(std::mem::size_of::<WaterVertex>() as u64)
        .and_then(|value| {
            value
                .checked_add((indices.len() as u64).checked_mul(std::mem::size_of::<u32>() as u64)?)
        })
        .ok_or_else(|| "HMC water geometry byte size overflow".to_string())?;
    if bytes > max_bytes {
        return Err(format!(
            "HMC water geometry exceeds admission budget: {bytes} > {max_bytes} bytes"
        ));
    }
    // Include caller geometry, shoreline scratch/attributes and packed GPU
    // vertices in the cold upload pass, before allocating any of them.
    let working = positions.len() as u64 * 56 + indices.len() as u64 * 12;
    if working > 42 * 1024 * 1024 {
        return Err("water upload pass exceeds 42 MiB execution budget".into());
    }
    Ok((bytes, geometry_key(positions, indices)))
}

fn colour_target(format: etalon::TextureFormat) -> etalon::ColorTargetState {
    etalon::ColorTargetState {
        format,
        blend: Some(etalon::BlendState {
            color: etalon::BlendComponent {
                src_factor: etalon::BlendFactor::SrcAlpha,
                dst_factor: etalon::BlendFactor::OneMinusSrcAlpha,
                operation: etalon::BlendOperation::Add,
            },
            alpha: etalon::BlendComponent {
                src_factor: etalon::BlendFactor::One,
                dst_factor: etalon::BlendFactor::OneMinusSrcAlpha,
                operation: etalon::BlendOperation::Add,
            },
        }),
        write_mask: etalon::ColorWrites::ALL,
    }
}

impl WaterGpu {
    /// Creates with the given state.
    pub(super) fn new(
        device: &etalon::Device,
        mesh_frame_layout: &etalon::BindGroupLayout,
        mesh_model_layout: &etalon::BindGroupLayout,
        format: etalon::TextureFormat,
        hdr_supported: bool,
        snapshot_supported: bool,
    ) -> Self {
        let uniform = WaterUniform {
            colour_alpha: [0.08, 0.34, 0.52, 0.72],
            wave: [0.0, 0.025, 2.0, 0.08],
            quality: [WATER_QUALITY_BALANCED as f32, 0.35, 0.60, 0.70],
            viewport: [1.0, 1.0, 0.0005, 0.0],
        };
        let uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("qualia-water-frame-uniform"),
            contents: bytemuck::bytes_of(&uniform),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let env_uniform = etalon_render::water_surface::AquaEnvironmentUniform::default();
        let env_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("qualia-water-emf-environment-uniform"),
            contents: bytemuck::bytes_of(&env_uniform),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let dynamics_uniform = etalon_render::water_surface::AquaDynamicsUniform::default();
        let dynamics_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("qualia-water-dynamics-uniform"),
            contents: bytemuck::bytes_of(&dynamics_uniform),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let uniform_entry = |binding, size| etalon::BindGroupLayoutEntry {
            binding,
            visibility: etalon::ShaderStages::VERTEX_FRAGMENT,
            ty: etalon::BindingType::Buffer {
                ty: etalon::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: std::num::NonZeroU64::new(size),
            },
            count: None,
        };
        let frag = etalon::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("qualia-water-uniform-layout"),
            entries: &[
                uniform_entry(0, std::mem::size_of::<WaterUniform>() as u64),
                uniform_entry(
                    1,
                    std::mem::size_of::<etalon_render::water_surface::AquaEnvironmentUniform>()
                        as u64,
                ),
                uniform_entry(
                    2,
                    std::mem::size_of::<etalon_render::water_surface::AquaDynamicsUniform>() as u64,
                ),
                etalon::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: frag,
                    ty: etalon::BindingType::Texture {
                        sample_type: etalon::TextureSampleType::Float { filterable: true },
                        view_dimension: etalon::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: frag,
                    ty: etalon::BindingType::Texture {
                        sample_type: etalon::TextureSampleType::Float { filterable: false },
                        view_dimension: etalon::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: frag,
                    ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("qualia-water"),
            source: etalon::ShaderSource::Wgsl(WATER_WGSL.into()),
        });
        let refract_fallback_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("qualia-water-refract-fallback"),
            size: etalon::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::Rgba8Unorm,
            usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let refract_fallback_view =
            refract_fallback_tex.create_view(&etalon::TextureViewDescriptor::default());
        let refract_depth_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("qualia-water-depth-fallback"),
            size: etalon::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::R32Float,
            usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let refract_depth_view =
            refract_depth_tex.create_view(&etalon::TextureViewDescriptor::default());
        let refract_sampler = device.create_sampler(&etalon::SamplerDescriptor {
            label: Some("qualia-water-refract-sampler"),
            address_mode_u: etalon::AddressMode::ClampToEdge,
            address_mode_v: etalon::AddressMode::ClampToEdge,
            address_mode_w: etalon::AddressMode::ClampToEdge,
            mag_filter: etalon::FilterMode::Linear,
            min_filter: etalon::FilterMode::Linear,
            mipmap_filter: etalon::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let uniform_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("qualia-water-uniform-bind"),
            layout: &layout,
            entries: &[
                etalon::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() },
                etalon::BindGroupEntry { binding: 1, resource: env_buf.as_entire_binding() },
                etalon::BindGroupEntry { binding: 2, resource: dynamics_buf.as_entire_binding() },
                etalon::BindGroupEntry { binding: 3, resource: etalon::BindingResource::TextureView(&refract_fallback_view) },
                etalon::BindGroupEntry { binding: 4, resource: etalon::BindingResource::TextureView(&refract_depth_view) },
                etalon::BindGroupEntry { binding: 5, resource: etalon::BindingResource::Sampler(&refract_sampler) },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("qualia-water-pipeline-layout"),
            bind_group_layouts: &[Some(mesh_frame_layout), Some(mesh_model_layout), Some(&layout)],
            immediate_size: 0,
        });
        let vertex_layout = etalon::VertexBufferLayout {
            array_stride: std::mem::size_of::<WaterVertex>() as u64,
            step_mode: etalon::VertexStepMode::Vertex,
            attributes: &[
                etalon::VertexAttribute { format: etalon::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
                etalon::VertexAttribute { format: etalon::VertexFormat::Float32x2, offset: 12, shader_location: 1 },
                etalon::VertexAttribute { format: etalon::VertexFormat::Float32x2, offset: 20, shader_location: 2 },
            ],
        };
        let pipe_device = device.clone();
        let pipe_layout = pipeline_layout;
        let pipe_shader = shader;
        let pipe_vertex_layout = vertex_layout;
        let builder: std::sync::Arc<
            dyn Fn(bool, bool) -> etalon::RenderPipeline + Send + Sync,
        > = std::sync::Arc::new(move |hdr: bool, reverse_z: bool| {
            let target_format = if hdr {
                etalon::TextureFormat::Rgba16Float
            } else {
                format
            };
            let encode_srgb = if target_format != etalon::TextureFormat::Rgba16Float
                && !target_format.has_srgb_suffix()
            {
                1.0
            } else {
                0.0
            };
            let frag_constants = [("u_encode_srgb", encode_srgb)];
            let mut ds = depth_stencil_state_read_only();
            if reverse_z {
                ds.depth_compare = Some(etalon::CompareFunction::GreaterEqual);
            }
            pipe_device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
                label: Some(match (hdr, reverse_z) {
                    (true, true) => "qualia-water-pipeline-hdr-rev-z",
                    (true, false) => "qualia-water-pipeline-hdr",
                    (false, true) => "qualia-water-pipeline-rev-z",
                    (false, false) => "qualia-water-pipeline",
                }),
                layout: Some(&pipe_layout),
                vertex: etalon::VertexState {
                    module: &pipe_shader,
                    entry_point: Some("vertex_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(pipe_vertex_layout.clone())],
                },
                fragment: Some(etalon::FragmentState {
                    module: &pipe_shader,
                    entry_point: Some("fragment_main"),
                    compilation_options: etalon::PipelineCompilationOptions {
                        constants: &frag_constants,
                        ..Default::default()
                    },
                    targets: &[Some(colour_target(target_format))],
                }),
                primitive: etalon::PrimitiveState {
                    topology: etalon::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(ds),
                multisample: etalon::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        let pipelines: [[std::sync::OnceLock<etalon::RenderPipeline>; 2]; 2] = Default::default();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = pipelines[0][0].get_or_init(|| (builder)(false, false));
            if hdr_supported {
                let _ = pipelines[1][0].get_or_init(|| (builder)(true, false));
            }
        }
        let snapshot_pipelines = snapshot_supported
            .then(|| water_snapshot::WaterSnapshotPipelines::new(device, format, hdr_supported));
        Self {
            hdr_supported,
            pipelines,
            builder,
            uniform_layout: layout,
            refract_sampler,
            uniform_buf,
            env_buf,
            dynamics_buf,
            uniform_bind,
            snapshot_pipelines,
            scene_snapshot: None,
            scene_copy_extent: (1, 1),
            uniform,
            env_uniform,
            env_dirty: false,
            dynamics_uniform,
            dynamics_dirty: false,
            vertex_buf: None,
            index_buf: None,
            index_count: 0,
            geometry_key: None,
            geometry_bytes: 0,
            geometry_generation: 0,
            shoreline_edges: 0,
            shoreline_evaluations: 0,
            shoreline_working_bytes: 0,
            seam_safe_refraction_disabled: false,
            _geometry_reservation: None,
        }
    }

    /// Disables viewport-UV-scaled screen-space underwater refraction under `H6MultiDisplay`.
    pub(super) fn set_seam_safe_refraction_disabled(&mut self, disabled: bool) {
        self.seam_safe_refraction_disabled = disabled;
    }

    /// `true` when post-opaque depth-copy / color-snapshot pipelines are compiled (disabled on WebGL2).
    pub(in crate::render::gpu) fn snapshot_supported(&self) -> bool {
        self.snapshot_pipelines.is_some()
    }

    /// Sets `viewport`.
    pub(super) fn set_viewport(&mut self, width: u32, height: u32) {
        self.uniform.viewport[0] = width.max(1) as f32;
        self.uniform.viewport[1] = height.max(1) as f32;
    }

    /// `true` when `geometry` present.
    pub(super) fn has_geometry(&self) -> bool {
        self.index_count > 0
    }

    /// Selects the SDR/HDR and standard/Reverse-Z water pipeline lazily.
    pub(super) fn select_pipeline(&self, hdr: bool, reverse_z: bool) -> &etalon::RenderPipeline {
        let use_hdr = hdr && self.hdr_supported;
        self.pipelines[usize::from(use_hdr)][usize::from(reverse_z)]
            .get_or_init(|| (self.builder)(use_hdr, reverse_z))
    }

    pub(super) fn debug_snapshot(&self) -> serde_json::Value {
        serde_json::json!({
            "has_geometry": self.has_geometry(),
            "index_count": self.index_count,
            "colour_alpha": self.uniform.colour_alpha,
            "hdr_pipeline": self.hdr_supported,
            "vertex_buffer": self.vertex_buf.is_some(),
            "index_buffer": self.index_buf.is_some(),
            "has_real_scene_copy": self.has_real_scene_copy(),
            "scene_copy_extent": [self.scene_copy_extent.0, self.scene_copy_extent.1],
            "refraction_enabled": self.refraction_viewport_flag() > 0.5,
        })
    }

    /// Sets `time`.
    pub(super) fn set_time(&mut self, time: f32) {
        self.uniform.wave[0] = time;
    }

    /// Writes `uniform`.
    pub(super) fn write_uniform(
        &self,
        belt: &mut UniformBelt,
        encoder: &mut etalon::CommandEncoder,
    ) {
        let mut uniform = self.uniform;
        if self.seam_safe_refraction_disabled || !self.has_real_scene_copy() {
            uniform.viewport[3] = 0.0;
        } else {
            uniform.viewport[3] = 1.0;
        }
        belt.write_and_unmap(bytemuck::bytes_of(&uniform));
        belt.record_copy(encoder, &self.uniform_buf, 0);
        // The caller advances the shared belt after this copy, keeping all
        // frame-owned writes in one preallocated ring.
    }

    pub(super) fn flush_auxiliary_uniforms(&mut self, queue: &etalon::Queue) {
        if self.env_dirty {
            queue.write_buffer(&self.env_buf, 0, bytemuck::bytes_of(&self.env_uniform));
            self.env_dirty = false;
        }
        if self.dynamics_dirty {
            queue.write_buffer(
                &self.dynamics_buf,
                0,
                bytemuck::bytes_of(&self.dynamics_uniform),
            );
            self.dynamics_dirty = false;
        }
    }
}

#[path = "water_geometry.rs"]
mod water_geometry;
#[path = "water_snapshot.rs"]
mod water_snapshot;
