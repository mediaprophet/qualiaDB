//! Multi-asset `MeshSlabArenaGpu` residency and GPU-driven 2-phase HZB `SlabIndirectCullGpu`
//! owner and `draw_indexed_indirect` pass recorders for `PortalGpu` (`WP-SOTA-10`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon::util::DeviceExt;
use etalon_render::biome_scatter::{
    BiomeWindUniformGpu, SlabCullInputGpu, SlabCullStats, SlabIndirectCullGpu, SlabInstanceVertex,
};
use etalon_render::indirect_cull::{
    DrawIndexedIndirectCommand, InstanceCullDescriptor, RepresentationPolicy,
    DEFAULT_LOD_THRESHOLDS_PX,
};
use etalon_render::mesh_slab::{MeshSlabVertex, REP_KIND_MESH_BREP};
use etalon_render::shaders::{SLAB_AO_PREPASS_WGSL, SLAB_MESH_WGSL, SLAB_SHADOW_WGSL};

use super::super::{mesh_slab::MeshSlabArenaGpu, shadows, HDR_FORMAT};
use super::indirect_slab_pipelines::{
    create_slab_ao_prepass_pipeline, create_slab_material_layout, create_slab_render_pipeline,
    create_slab_shadow_pipeline, upload_slab_array_texture,
};

pub(super) const HZB_BASE_DIM: u32 = 64;
pub(super) const MAX_SLAB_INSTANCES: usize = 4_096;

/// Helper constant re-export for LOD slice construction.
pub const SLAB_REP_BREP: u32 = REP_KIND_MESH_BREP;

/// Multi-LOD asset upload descriptor for [`super::super::PortalGpu::upload_slab_mesh`].
#[derive(Clone, Debug)]
pub struct SlabAssetInput {
    pub asset_id: u32,
    pub vertices: Vec<MeshSlabVertex>,
    pub lod_indices: [Vec<u32>; 4],
    pub lod_rep_kinds: [u32; 4],
    pub bounding_sphere: [f32; 4],
}

/// Per-instance placement descriptor for [`super::super::PortalGpu::set_slab_instances`].
#[derive(Clone, Copy, Debug)]
pub struct SlabInstanceInput {
    pub asset_slot: u32,
    pub transform: SlabInstanceVertex,
    pub local_bounding_radius: f32,
    pub rep_policy: RepresentationPolicy,
    pub alpha_tested: bool,
    pub alpha_salience: f32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SlabDrawBatch {
    pub first_index: u32,
    pub index_count: u32,
    pub base_vertex: i32,
    pub first_instance: u32,
    pub instance_count: u32,
}

pub(in crate::render::gpu) struct IndirectSlabGpu {
    pub(super) arena: Option<Box<MeshSlabArenaGpu>>,
    pub(super) cull_pipeline: Option<SlabIndirectCullGpu>,
    pub(super) opaque_sdr: etalon::RenderPipeline,
    pub(super) opaque_hdr: Option<etalon::RenderPipeline>,
    pub(super) alpha_sdr: etalon::RenderPipeline,
    pub(super) alpha_hdr: Option<etalon::RenderPipeline>,
    pub(super) opaque_sdr_rev_z: etalon::RenderPipeline,
    pub(super) opaque_hdr_rev_z: Option<etalon::RenderPipeline>,
    pub(super) alpha_sdr_rev_z: etalon::RenderPipeline,
    pub(super) alpha_hdr_rev_z: Option<etalon::RenderPipeline>,
    pub(super) shadow_pipelines: [etalon::RenderPipeline; shadows::CSM_4_CASCADE_COUNT],
    pub(super) local_shadow_pipeline: etalon::RenderPipeline,
    pub(super) ao_prepass_pipeline: etalon::RenderPipeline,
    pub(super) material_layout: etalon::BindGroupLayout,
    pub(super) sampler: etalon::Sampler,
    pub(super) wind_buf: etalon::Buffer,
    pub(super) material_bind: etalon::BindGroup,
    pub(super) _albedo_tex: etalon::Texture,
    pub(super) _normal_tex: etalon::Texture,
    pub(super) instance_buf: etalon::Buffer,
    pub(super) shadow_instance_buf: etalon::Buffer,
    pub(super) shadow_draw_cmds_buf: etalon::Buffer,
    pub(super) instances: Vec<SlabInstanceInput>,
    pub(super) cull_inputs: Vec<SlabCullInputGpu>,
    pub(super) cull_descriptors: Vec<InstanceCullDescriptor>,
    pub(super) visible_opaque: Vec<SlabDrawBatch>,
    pub(super) visible_alpha: Vec<SlabDrawBatch>,
    pub(super) shadow_batches: Vec<SlabDrawBatch>,
    pub(super) gpu_active_slots: u32,
    pub(super) gpu_has_alpha_candidates: bool,
    pub(super) hzb_builder: Option<super::indirect_slab_hzb::GpuHzbPyramidBuilder>,
    pub(super) has_valid_gpu_depth: bool,
    pub(super) wind_uniform: BiomeWindUniformGpu,
    pub(super) lod_thresholds_px: [f32; 3],
    pub(super) last_stats: SlabCullStats,
    pub(super) bounds: Option<([f32; 3], [f32; 3])>,
    pub(super) generation: u64,
}

impl IndirectSlabGpu {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::render::gpu) fn new(
        device: &etalon::Device,
        queue: &etalon::Queue,
        color_format: etalon::TextureFormat,
        hdr_enabled: bool,
        mesh_frame_layout: &etalon::BindGroupLayout,
        shadow_uniform_layout: &etalon::BindGroupLayout,
        local_shadow_pass_layout: &etalon::BindGroupLayout,
        ao_prepass_camera_layout: &etalon::BindGroupLayout,
    ) -> Self {
        let material_layout = create_slab_material_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-slab-pipeline-layout"),
            bind_group_layouts: &[Some(mesh_frame_layout), Some(&material_layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-slab-mesh-wgsl"),
            source: etalon::ShaderSource::Wgsl(SLAB_MESH_WGSL.into()),
        });
        let opaque_sdr = create_slab_render_pipeline(device, &pipeline_layout, &shader, color_format, true, "portal-slab-opaque-sdr");
        let opaque_hdr = hdr_enabled.then(|| create_slab_render_pipeline(device, &pipeline_layout, &shader, HDR_FORMAT, true, "portal-slab-opaque-hdr"));
        let alpha_sdr = create_slab_render_pipeline(device, &pipeline_layout, &shader, color_format, false, "portal-slab-alpha-sdr");
        let alpha_hdr = hdr_enabled.then(|| create_slab_render_pipeline(device, &pipeline_layout, &shader, HDR_FORMAT, false, "portal-slab-alpha-hdr"));
        let opaque_sdr_rev_z = super::indirect_slab_pipelines::create_slab_render_pipeline_with_depth(device, &pipeline_layout, &shader, color_format, true, "portal-slab-opaque-sdr-rev-z", true);
        let opaque_hdr_rev_z = hdr_enabled.then(|| super::indirect_slab_pipelines::create_slab_render_pipeline_with_depth(device, &pipeline_layout, &shader, HDR_FORMAT, true, "portal-slab-opaque-hdr-rev-z", true));
        let alpha_sdr_rev_z = super::indirect_slab_pipelines::create_slab_render_pipeline_with_depth(device, &pipeline_layout, &shader, color_format, false, "portal-slab-alpha-sdr-rev-z", true);
        let alpha_hdr_rev_z = hdr_enabled.then(|| super::indirect_slab_pipelines::create_slab_render_pipeline_with_depth(device, &pipeline_layout, &shader, HDR_FORMAT, false, "portal-slab-alpha-hdr-rev-z", true));

        let shadow_mod = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-slab-shadow-wgsl"),
            source: etalon::ShaderSource::Wgsl(SLAB_SHADOW_WGSL.into()),
        });
        let shadow_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-slab-shadow-layout"),
            bind_group_layouts: &[Some(shadow_uniform_layout), Some(&material_layout)],
            immediate_size: 0,
        });
        let shadow_pipelines = std::array::from_fn(|c| {
            create_slab_shadow_pipeline(
                device,
                &shadow_layout,
                &shadow_mod,
                c,
                &format!("portal-slab-csm-{c}"),
            )
        });
        let local_shadow_layout =
            device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
                label: Some("portal-slab-local-shadow-layout"),
                bind_group_layouts: &[Some(local_shadow_pass_layout), Some(&material_layout)],
                immediate_size: 0,
            });
        let local_shadow_pipeline = create_slab_shadow_pipeline(
            device,
            &local_shadow_layout,
            &shadow_mod,
            0,
            "portal-slab-local-shadow",
        );

        let ao_mod = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-slab-ao-prepass-wgsl"),
            source: etalon::ShaderSource::Wgsl(SLAB_AO_PREPASS_WGSL.into()),
        });
        let ao_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-slab-ao-prepass-layout"),
            bind_group_layouts: &[Some(ao_prepass_camera_layout), Some(&material_layout)],
            immediate_size: 0,
        });
        let ao_prepass_pipeline = create_slab_ao_prepass_pipeline(device, &ao_layout, &ao_mod);

        let sampler = device.create_sampler(&etalon::SamplerDescriptor {
            label: Some("portal-slab-sampler"),
            address_mode_u: etalon::AddressMode::Repeat,
            address_mode_v: etalon::AddressMode::Repeat,
            address_mode_w: etalon::AddressMode::ClampToEdge,
            mag_filter: etalon::FilterMode::Linear,
            min_filter: etalon::FilterMode::Linear,
            mipmap_filter: etalon::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        let wind_uniform = BiomeWindUniformGpu::default();
        let wind_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-slab-wind-buf"),
            contents: bytemuck::bytes_of(&wind_uniform),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let white = [255u8; 4];
        let flat_n = [128u8, 128, 255, 255];
        let (albedo_tex, albedo_view) = upload_slab_array_texture(
            device,
            queue,
            &[&white, &white],
            1,
            1,
            etalon::TextureFormat::Rgba8UnormSrgb,
            "portal-slab-albedo-default",
        )
        .expect("1x1 default slab albedo");
        let (normal_tex, normal_view) = upload_slab_array_texture(
            device,
            queue,
            &[&flat_n, &flat_n],
            1,
            1,
            etalon::TextureFormat::Rgba8Unorm,
            "portal-slab-normal-default",
        )
        .expect("1x1 default slab normal");
        let material_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-slab-material-bind"),
            layout: &material_layout,
            entries: &[
                etalon::BindGroupEntry {
                    binding: 0,
                    resource: wind_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 1,
                    resource: etalon::BindingResource::TextureView(&albedo_view),
                },
                etalon::BindGroupEntry {
                    binding: 2,
                    resource: etalon::BindingResource::TextureView(&normal_view),
                },
                etalon::BindGroupEntry {
                    binding: 3,
                    resource: etalon::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let cull_pipeline =
            SlabIndirectCullGpu::try_new(device, MAX_SLAB_INSTANCES as u32, HZB_BASE_DIM);
        let hzb_builder = cull_pipeline
            .as_ref()
            .and_then(|_| super::indirect_slab_hzb::GpuHzbPyramidBuilder::try_new(device, HZB_BASE_DIM));
        let inst_bytes = (MAX_SLAB_INSTANCES * std::mem::size_of::<SlabInstanceVertex>()) as u64;
        let instance_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-slab-cpu-fallback-instances"),
            size: inst_bytes,
            usage: etalon::BufferUsages::VERTEX | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_instance_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-slab-shadow-instances"),
            size: inst_bytes,
            usage: etalon::BufferUsages::VERTEX | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let indirect_usage = if cull_pipeline.is_some() {
            etalon::BufferUsages::INDIRECT | etalon::BufferUsages::COPY_DST
        } else {
            etalon::BufferUsages::COPY_DST
        };
        let shadow_draw_cmds_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-slab-shadow-draw-indirect"),
            size: (MAX_SLAB_INSTANCES * std::mem::size_of::<DrawIndexedIndirectCommand>()) as u64,
            usage: indirect_usage,
            mapped_at_creation: false,
        });

        Self {
            arena: None,
            cull_pipeline,
            opaque_sdr,
            opaque_hdr,
            alpha_sdr,
            alpha_hdr,
            opaque_sdr_rev_z,
            opaque_hdr_rev_z,
            alpha_sdr_rev_z,
            alpha_hdr_rev_z,
            shadow_pipelines,
            local_shadow_pipeline,
            ao_prepass_pipeline,
            material_layout,
            sampler,
            wind_buf,
            material_bind,
            _albedo_tex: albedo_tex,
            _normal_tex: normal_tex,
            instance_buf,
            shadow_instance_buf,
            shadow_draw_cmds_buf,
            instances: Vec::new(),
            cull_inputs: Vec::new(),
            cull_descriptors: Vec::new(),
            visible_opaque: Vec::new(),
            visible_alpha: Vec::new(),
            shadow_batches: Vec::new(),
            gpu_active_slots: 0,
            gpu_has_alpha_candidates: false,
            hzb_builder,
            has_valid_gpu_depth: false,
            wind_uniform,
            lod_thresholds_px: DEFAULT_LOD_THRESHOLDS_PX,
            last_stats: SlabCullStats::default(),
            bounds: None,
            generation: 0,
        }
    }

    pub(in crate::render::gpu) fn mark_scene_depth_valid(&mut self) {
        self.has_valid_gpu_depth = true;
    }

    pub(in crate::render::gpu) fn invalidate_scene_depth(&mut self) {
        self.has_valid_gpu_depth = false;
    }

    pub(in crate::render::gpu) fn has_geometry(&self) -> bool {
        self.arena.is_some() && !self.instances.is_empty()
    }

    pub(in crate::render::gpu) fn generation(&self) -> u64 {
        self.generation
    }

    pub(in crate::render::gpu) fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        self.bounds
    }

    pub(in crate::render::gpu) fn last_stats(&self) -> SlabCullStats {
        self.last_stats
    }
}
