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
    pipeline: etalon::RenderPipeline,
    pipeline_hdr: Option<etalon::RenderPipeline>,
    uniform_buf: etalon::Buffer,
    env_buf: etalon::Buffer,
    dynamics_buf: etalon::Buffer,
    uniform_bind: etalon::BindGroup,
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
                etalon::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 1,
                    resource: env_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 2,
                    resource: dynamics_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 3,
                    resource: etalon::BindingResource::TextureView(&refract_fallback_view),
                },
                etalon::BindGroupEntry {
                    binding: 4,
                    resource: etalon::BindingResource::TextureView(&refract_depth_view),
                },
                etalon::BindGroupEntry {
                    binding: 5,
                    resource: etalon::BindingResource::Sampler(&refract_sampler),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("qualia-water-pipeline-layout"),
            bind_group_layouts: &[
                Some(mesh_frame_layout),
                Some(mesh_model_layout),
                Some(&layout),
            ],
            immediate_size: 0,
        });
        let vertex_layout = etalon::VertexBufferLayout {
            array_stride: std::mem::size_of::<WaterVertex>() as u64,
            step_mode: etalon::VertexStepMode::Vertex,
            attributes: &[
                etalon::VertexAttribute {
                    format: etalon::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                etalon::VertexAttribute {
                    format: etalon::VertexFormat::Float32x2,
                    offset: 12,
                    shader_location: 1,
                },
                etalon::VertexAttribute {
                    format: etalon::VertexFormat::Float32x2,
                    offset: 20,
                    shader_location: 2,
                },
            ],
        };
        let pipeline = |target_format| {
            device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
                label: Some("qualia-water-pipeline"),
                layout: Some(&pipeline_layout),
                vertex: etalon::VertexState {
                    module: &shader,
                    entry_point: Some("vertex_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(vertex_layout.clone())],
                },
                fragment: Some(etalon::FragmentState {
                    module: &shader,
                    entry_point: Some("fragment_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(colour_target(target_format))],
                }),
                primitive: etalon::PrimitiveState {
                    topology: etalon::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(depth_stencil_state_read_only()),
                multisample: etalon::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipeline_hdr = hdr_supported.then(|| pipeline(etalon::TextureFormat::Rgba16Float));
        Self {
            pipeline: pipeline(format),
            pipeline_hdr,
            uniform_buf,
            env_buf,
            dynamics_buf,
            uniform_bind,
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

    /// Sets `viewport`.
    pub(super) fn set_viewport(&mut self, width: u32, height: u32) {
        self.uniform.viewport[0] = width.max(1) as f32;
        self.uniform.viewport[1] = height.max(1) as f32;
    }

    /// `true` when `geometry` present.
    pub(super) fn has_geometry(&self) -> bool {
        self.index_count > 0
    }

    pub(super) fn debug_snapshot(&self) -> serde_json::Value {
        serde_json::json!({
            "has_geometry": self.has_geometry(),
            "index_count": self.index_count,
            "colour_alpha": self.uniform.colour_alpha,
            "hdr_pipeline": self.pipeline_hdr.is_some(),
            "vertex_buffer": self.vertex_buf.is_some(),
            "index_buffer": self.index_buf.is_some(),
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
        if self.seam_safe_refraction_disabled {
            uniform.viewport[3] = 0.0;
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

    /// `replace_geometry`.
    pub(super) fn replace_geometry(
        &mut self,
        device: &etalon::Device,
        positions: &[[f32; 3]],
        indices: &[u32],
    ) -> Result<(), String> {
        self.replace_geometry_with_budget(device, positions, indices, u64::MAX)
    }

    /// `replace_geometry_with_budget`.
    pub(super) fn replace_geometry_with_budget(
        &mut self,
        device: &etalon::Device,
        positions: &[[f32; 3]],
        indices: &[u32],
        max_bytes: u64,
    ) -> Result<(), String> {
        if positions.is_empty() || indices.is_empty() {
            self.clear_geometry();
            return Ok(());
        }
        let (bytes, key) = geometry_admission(positions, indices, max_bytes)?;
        if self.geometry_key == Some(key)
            && self.index_count == u32::try_from(indices.len()).unwrap_or(u32::MAX)
        {
            return Ok(());
        }
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for position in positions {
            min[0] = min[0].min(position[0]);
            min[1] = min[1].min(position[2]);
            max[0] = max[0].max(position[0]);
            max[1] = max[1].max(position[2]);
        }
        let span = [
            (max[0] - min[0]).max(f32::EPSILON),
            (max[1] - min[1]).max(f32::EPSILON),
        ];
        let mut shore = vec![0.0; positions.len()];
        let mut edges = vec![0; indices.len() + positions.len()];
        let mut shore_scale = vec![0.0; positions.len()];
        use crate::render::water_surface::{
            shore_distance_accelerated_into, shore_topology_into, spatial_working_bytes,
            ShoreSpatialScratch,
        };
        use etalon_render::water_surface::{Aabb, BvhNode, Point3};
        let topology = shore_topology_into(positions, indices, &mut edges)
            .map_err(|error| format!("water shoreline topology: {error:?}"))?;
        let boundary = topology.boundary_edges();
        let node_capacity = boundary * 2 - 1;
        let working = positions.len() as u64 * 56
            + indices.len() as u64 * 12
            + spatial_working_bytes(boundary)
                .ok_or_else(|| "water spatial budget overflow".to_owned())? as u64;
        if working > 42 * 1024 * 1024 {
            return Err("water spatial upload pass exceeds 42 MiB".into());
        }
        let zero = Aabb::new(Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 0.0, 0.0));
        let mut bounds = vec![zero; boundary];
        let mut nodes = vec![BvhNode::default(); node_capacity];
        let mut order = vec![0; boundary];
        let mut morton = vec![0; boundary];
        let mut sorting = vec![0; boundary];
        let mut components = vec![0; node_capacity];
        let shoreline = shore_distance_accelerated_into(
            positions,
            &topology,
            &mut shore,
            &mut shore_scale,
            ShoreSpatialScratch {
                bounds: &mut bounds,
                nodes: &mut nodes,
                primitive_order: &mut order,
                morton: &mut morton,
                sort_order: &mut sorting,
                node_components: &mut components,
            },
        )
        .map_err(|error| format!("water spatial shoreline: {error:?}"))?;
        let vertices: Vec<WaterVertex> = positions
            .iter()
            .zip(shore.iter().zip(&shore_scale))
            .map(|(position, (shore, shore_scale))| WaterVertex {
                position: *position,
                uv: [
                    (position[0] - min[0]) / span[0],
                    (position[2] - min[1]) / span[1],
                ],
                shore_distance: *shore,
                shore_scale: *shore_scale,
            })
            .collect();
        let reservation = global_vram_ledger()
            .try_reserve_graphics(VramResourceClass::Geometry, bytes)
            .map_err(|error| format!("HMC water geometry admission failed: {error}"))?;
        let vertex_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("qualia-water-vertices"),
            contents: bytemuck::cast_slice(&vertices),
            usage: etalon::BufferUsages::VERTEX,
        });
        let index_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("qualia-water-indices"),
            contents: bytemuck::cast_slice(indices),
            usage: etalon::BufferUsages::INDEX,
        });
        self.vertex_buf = Some(vertex_buf);
        if self.uniform.wave[3] < etalon_render::water_surface::FLOW_ANGLE_BIAS {
            self.uniform.wave[3] = (shoreline.max_distance * 0.22).clamp(0.0001, 0.008);
        }
        self.uniform.viewport[3] = shoreline.max_distance;
        self.index_buf = Some(index_buf);
        self.index_count =
            u32::try_from(indices.len()).map_err(|_| "water index count overflow")?;
        self.geometry_key = Some(key);
        self.geometry_bytes = bytes;
        self.shoreline_edges = shoreline.boundary_edges as u32;
        self.shoreline_evaluations = shoreline.segment_evaluations;
        self.shoreline_working_bytes = working;
        self.geometry_generation = self.geometry_generation.wrapping_add(1);
        self._geometry_reservation = Some(reservation);
        Ok(())
    }

    fn clear_geometry(&mut self) {
        self.vertex_buf = None;
        self.index_buf = None;
        self.index_count = 0;
        self.geometry_key = None;
        self.geometry_bytes = 0;
        self.shoreline_edges = 0;
        self.shoreline_evaluations = 0;
        self.shoreline_working_bytes = 0;
        self.geometry_generation = self.geometry_generation.wrapping_add(1);
        self._geometry_reservation = None;
    }

    /// `record`.
    pub(super) fn record<'a>(
        &'a self,
        pass: &mut etalon::RenderPass<'a>,
        mesh_frame_bind: &'a etalon::BindGroup,
        mesh_model_bind: &'a etalon::BindGroup,
        hdr: bool,
    ) -> bool {
        let (Some(vertex_buf), Some(index_buf)) =
            (self.vertex_buf.as_ref(), self.index_buf.as_ref())
        else {
            return false;
        };
        pass.set_pipeline(if hdr {
            self.pipeline_hdr.as_ref().unwrap_or(&self.pipeline)
        } else {
            &self.pipeline
        });
        pass.set_bind_group(0, mesh_frame_bind, &[]);
        pass.set_bind_group(1, mesh_model_bind, &[]);
        pass.set_bind_group(2, &self.uniform_bind, &[]);
        pass.set_vertex_buffer(0, vertex_buf.slice(..));
        pass.set_index_buffer(index_buf.slice(..), etalon::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
        true
    }
}

impl PortalGpu {
    /// Uploads water mesh buffers.
    pub fn upload_water_geometry(
        &mut self,
        positions: &[[f32; 3]],
        indices: &[u32],
    ) -> Result<(), String> {
        self.water
            .replace_geometry(&self.device, positions, indices)
    }

    /// Upload persistent water geometry with an explicit admission ceiling.
    /// The previous geometry remains live if validation or budget admission fails.
    pub fn upload_water_geometry_with_budget(
        &mut self,
        positions: &[[f32; 3]],
        indices: &[u32],
        max_bytes: u64,
    ) -> Result<(), String> {
        self.water
            .replace_geometry_with_budget(&self.device, positions, indices, max_bytes)
    }

    /// Drops water geometry.
    pub fn clear_water_geometry(&mut self) {
        let _ = self.water.replace_geometry(&self.device, &[], &[]);
    }

    /// Sets the water surface parameters.
    pub fn set_water_surface(
        &mut self,
        colour: [f32; 3],
        alpha: f32,
        wave_amplitude: f32,
        wave_frequency: f32,
    ) {
        self.water.uniform.colour_alpha = [
            if colour[0].is_finite() {
                colour[0].max(0.0)
            } else {
                0.0
            },
            if colour[1].is_finite() {
                colour[1].max(0.0)
            } else {
                0.0
            },
            if colour[2].is_finite() {
                colour[2].max(0.0)
            } else {
                0.0
            },
            if alpha.is_finite() {
                alpha.clamp(0.0, 1.0)
            } else {
                0.0
            },
        ];
        self.water.uniform.wave[1] = if wave_amplitude.is_finite() {
            wave_amplitude.max(0.0)
        } else {
            0.0
        };
        self.water.uniform.wave[2] = if wave_frequency.is_finite() {
            wave_frequency.max(0.0)
        } else {
            0.0
        };
    }

    /// Select bounded water shading without allocating or rebuilding resources.
    pub fn set_water_quality(&mut self, tier: u32) {
        use etalon_render::water_surface::{
            decode_quality_and_regime, encode_quality_and_regime, AquaQualityTier, AquaRegime,
        };
        let (_, regime) = decode_quality_and_regime(self.water.uniform.quality[0])
            .unwrap_or((AquaQualityTier::Balanced, AquaRegime::Auto));
        let (tier_u32, reflection, foam, shore) = match tier {
            WATER_QUALITY_CINEMATIC => (WATER_QUALITY_CINEMATIC, 0.55, 0.85, 1.0),
            WATER_QUALITY_BALANCED => (WATER_QUALITY_BALANCED, 0.35, 0.60, 0.70),
            _ => (WATER_QUALITY_LOWER, 0.0, 0.25, 0.35),
        };
        let q_tier = AquaQualityTier::from_u32(tier_u32);
        if regime == AquaRegime::Auto {
            self.water.uniform.quality = [tier_u32 as f32, reflection, foam, shore];
        } else {
            let preset = regime.surface_preset();
            let (r_scale, f_scale, s_scale) = q_tier.factors();
            self.water.uniform.quality = [
                encode_quality_and_regime(q_tier, regime),
                (preset.reflection * r_scale).clamp(0.0, 1.0),
                (preset.foam * f_scale).clamp(0.0, 1.0),
                (preset.shore_response * s_scale).clamp(0.0, 1.0),
            ];
        }
    }

    /// Applies an [`etalon_render::water_surface::AquaRegime`] preset (creeks, rivers, running water,
    /// rushing water, rapids, waves, ocean water, surf, or underwater) with an optional flow direction.
    pub fn set_water_regime(
        &mut self,
        regime: etalon_render::water_surface::AquaRegime,
        flow_angle_rad: Option<f32>,
    ) {
        use etalon_render::water_surface::{
            decode_quality_and_regime, AquaQualityTier, FLOW_ANGLE_BIAS,
        };
        let (q_tier, _) = decode_quality_and_regime(self.water.uniform.quality[0])
            .unwrap_or((AquaQualityTier::Balanced, regime));
        if let Ok(built) = regime.build_uniform(q_tier, flow_angle_rad) {
            self.water.uniform.colour_alpha = built.colour_alpha;
            self.water.uniform.wave[1] = built.wave[1];
            self.water.uniform.wave[2] = built.wave[2];
            if flow_angle_rad.is_some() || self.water.uniform.wave[3] >= FLOW_ANGLE_BIAS {
                self.water.uniform.wave[3] = built.wave[3];
            }
            self.water.uniform.quality = built.quality;
            self.water.env_uniform =
                etalon_render::water_surface::AquaEnvironmentUniform::for_regime(regime);
            self.water.env_dirty = true;
        }
    }

    /// Sets the EMF dispersive, CASE-2 bio-geo-optical, weather, and surface-film water environment.
    pub fn set_water_environment(
        &mut self,
        env: etalon_render::water_surface::AquaEnvironmentUniform,
    ) {
        self.water.env_uniform = env;
        self.water.env_dirty = true;
    }

    /// Returns the active EMF and CASE-2 water environment uniform.
    pub fn water_environment(&self) -> &etalon_render::water_surface::AquaEnvironmentUniform {
        &self.water.env_uniform
    }

    /// Replaces the bounded analytic river/coastal obstacle list (boulders, submerged rocks, bridge piers, weirs).
    pub fn set_water_obstacles(
        &mut self,
        obstacles: &[etalon_render::water_surface::AquaObstacle],
    ) {
        self.water.dynamics_uniform.set_obstacles(obstacles);
        self.water.dynamics_dirty = true;
    }

    /// Clears analytic water obstacles.
    pub fn clear_water_obstacles(&mut self) {
        self.water.dynamics_uniform.set_obstacles(&[]);
        self.water.dynamics_dirty = true;
    }

    /// Replaces the bounded dynamic entity wake & radial splash emitters.
    pub fn set_water_wakes(&mut self, wakes: &[etalon_render::water_surface::AquaWake]) {
        self.water.dynamics_uniform.set_wakes(wakes);
        self.water.dynamics_dirty = true;
    }

    /// Clears dynamic water wakes.
    pub fn clear_water_wakes(&mut self) {
        self.water.dynamics_uniform.set_wakes(&[]);
        self.water.dynamics_dirty = true;
    }

    /// Configures the EMF observer spectrum band and Stokes linear polarization analyzer on the water surface.
    pub fn set_water_emf_band(
        &mut self,
        band: etalon_render::water_surface::EmfSpectrumBand,
        stokes_polarizer_gain: f32,
        analyzer_angle_rad: f32,
    ) -> Result<(), etalon_render::water_surface::AquaConfigError> {
        self.water.env_uniform = self.water.env_uniform.with_emf_band(
            band,
            stokes_polarizer_gain,
            analyzer_angle_rad,
        )?;
        self.water.env_dirty = true;
        Ok(())
    }

    /// Configures raindrop capillary impact ripples and travelling wind-gust catspaws.
    pub fn set_water_weather(
        &mut self,
        rain_intensity: f32,
        wind_speed_m_s: f32,
        wind_gustiness: f32,
        wind_angle_rad: f32,
    ) -> Result<(), etalon_render::water_surface::AquaConfigError> {
        self.water.env_uniform = self.water.env_uniform.with_weather(
            rain_intensity,
            wind_speed_m_s,
            wind_gustiness,
            wind_angle_rad,
        )?;
        self.water.env_dirty = true;
        Ok(())
    }

    /// Configures slope-driven cascade/waterfall acceleration and plunge-pool boil parameters.
    pub fn set_water_cascade(
        &mut self,
        cascade_gain: f32,
        plunge_pool_y: f32,
        plunge_pool_radius_m: f32,
    ) -> Result<(), etalon_render::water_surface::AquaConfigError> {
        self.water.env_uniform = self.water.env_uniform.with_cascade(
            cascade_gain,
            plunge_pool_y,
            plunge_pool_radius_m,
        )?;
        self.water.env_dirty = true;
        Ok(())
    }

    /// Returns the active [`etalon_render::water_surface::AquaRegime`].
    pub fn water_regime(&self) -> etalon_render::water_surface::AquaRegime {
        etalon_render::water_surface::decode_quality_and_regime(self.water.uniform.quality[0])
            .map(|(_, regime)| regime)
            .unwrap_or(etalon_render::water_surface::AquaRegime::Auto)
    }

    #[allow(dead_code)]
    /// `PortalGpu::water_geometry_state`.
    pub fn water_geometry_state(&self) -> (u64, u64, u32) {
        (
            self.water.geometry_generation,
            self.water.geometry_bytes,
            self.water.index_count / 3,
        )
    }
    /// Shoreline state `(count, lo, hi)`.
    pub fn water_shoreline_state(&self) -> (u32, u64, u64) {
        (
            self.water.shoreline_edges,
            self.water.shoreline_evaluations,
            self.water.shoreline_working_bytes,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{geometry_admission, geometry_key, WATER_QUALITY_BALANCED, WATER_QUALITY_LOWER};

    #[test]
    fn finite_geometry_is_admitted_and_keyed_deterministically() {
        let positions = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let indices = [0, 1, 2];
        let (bytes, key) = geometry_admission(&positions, &indices, 1024).unwrap();
        assert_eq!(
            bytes,
            3 * std::mem::size_of::<super::WaterVertex>() as u64 + 12
        );
        assert_eq!(key, geometry_key(&positions, &indices));
    }

    #[test]
    fn invalid_geometry_fails_before_gpu_admission() {
        let positions = [[0.0, f32::NAN, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        assert!(geometry_admission(&positions, &[0, 1, 2], 1024).is_err());
        assert!(geometry_admission(&[[0.0, 0.0, 0.0]], &[0, 1, 0], 1024).is_err());
    }

    #[test]
    fn quality_tier_values_remain_explicit_lower_and_balanced() {
        assert_eq!(WATER_QUALITY_LOWER, 0);
        assert_eq!(WATER_QUALITY_BALANCED, 1);
    }
}
