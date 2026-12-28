//! Multi-layer height-blended terrain splatting, triplanar cliff projection, shoreline wetness,
//! and projected world-space decals GPU state and `PortalGpu` public API (`WP-SOTA-09`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon::util::DeviceExt;
use etalon_render::shaders::{TERRAIN_AO_PREPASS_WGSL, TERRAIN_SHADOW_WGSL, TERRAIN_WGSL};
use etalon_render::terrain::{
    TerrainDecalGpu, TerrainLayerTextures, TerrainMaterialConfig, TerrainMeshInput,
    TerrainUniformGpu, MAX_TERRAIN_DECALS,
};

use super::super::{shadows, PortalGpu, HDR_FORMAT};
use super::terrain_textures::{
    create_terrain_ao_prepass_pipeline, create_terrain_material_layout, create_terrain_pipeline,
    create_terrain_pipeline_with_depth, create_terrain_samplers, create_terrain_shadow_pipeline,
    upload_texture_2d_array,
};

const MAX_TERRAIN_VERTICES: usize = 1_048_576;
const MAX_TERRAIN_INDICES: usize = 3_145_728;

pub(in crate::render::gpu) struct TerrainGpu {
    pipeline_sdr: etalon::RenderPipeline,
    pipeline_hdr: Option<etalon::RenderPipeline>,
    pipeline_sdr_rev_z: etalon::RenderPipeline,
    pipeline_hdr_rev_z: Option<etalon::RenderPipeline>,
    shadow_pipelines: [etalon::RenderPipeline; shadows::CSM_4_CASCADE_COUNT],
    local_shadow_pipeline: etalon::RenderPipeline,
    ao_prepass_pipeline: etalon::RenderPipeline,
    material_layout: etalon::BindGroupLayout,
    repeat_sampler: etalon::Sampler,
    splat_sampler: etalon::Sampler,
    uniform_buf: etalon::Buffer,
    material_bind: Option<etalon::BindGroup>,
    _albedo_tex: Option<etalon::Texture>,
    _normal_tex: Option<etalon::Texture>,
    _orm_tex: Option<etalon::Texture>,
    _splat_tex: Option<etalon::Texture>,
    vertex_buf: Option<etalon::Buffer>,
    index_buf: Option<etalon::Buffer>,
    index_count: u32,
    bounds: Option<([f32; 3], [f32; 3])>,
    config: TerrainMaterialConfig,
    decals: Vec<TerrainDecalGpu>,
    generation: u64,
}

impl TerrainGpu {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::render::gpu) fn new(
        device: &etalon::Device,
        color_format: etalon::TextureFormat,
        hdr_enabled: bool,
        mesh_frame_layout: &etalon::BindGroupLayout,
        mesh_model_layout: &etalon::BindGroupLayout,
        shadow_uniform_layout: &etalon::BindGroupLayout,
        local_shadow_pass_layout: &etalon::BindGroupLayout,
        ao_prepass_camera_layout: &etalon::BindGroupLayout,
    ) -> Self {
        let material_layout = create_terrain_material_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-terrain-pipeline-layout"),
            bind_group_layouts: &[
                Some(mesh_frame_layout),
                Some(mesh_model_layout),
                Some(&material_layout),
            ],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-terrain-wgsl"),
            source: etalon::ShaderSource::Wgsl(TERRAIN_WGSL.into()),
        });
        let pipeline_sdr = create_terrain_pipeline(
            device,
            &pipeline_layout,
            &shader,
            color_format,
            "portal-terrain-sdr",
        );
        let pipeline_hdr = hdr_enabled.then(|| {
            create_terrain_pipeline(
                device,
                &pipeline_layout,
                &shader,
                HDR_FORMAT,
                "portal-terrain-hdr",
            )
        });
        let pipeline_sdr_rev_z = create_terrain_pipeline_with_depth(
            device,
            &pipeline_layout,
            &shader,
            color_format,
            "portal-terrain-sdr-rev-z",
            Some(etalon::CompareFunction::GreaterEqual),
        );
        let pipeline_hdr_rev_z = hdr_enabled.then(|| {
            create_terrain_pipeline_with_depth(
                device,
                &pipeline_layout,
                &shader,
                HDR_FORMAT,
                "portal-terrain-hdr-rev-z",
                Some(etalon::CompareFunction::GreaterEqual),
            )
        });

        let shadow_module = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-terrain-shadow-wgsl"),
            source: etalon::ShaderSource::Wgsl(TERRAIN_SHADOW_WGSL.into()),
        });
        let shadow_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-terrain-shadow-layout"),
            bind_group_layouts: &[Some(shadow_uniform_layout), Some(mesh_model_layout)],
            immediate_size: 0,
        });
        let shadow_pipelines = std::array::from_fn(|cascade| {
            create_terrain_shadow_pipeline(
                device,
                &shadow_layout,
                &shadow_module,
                cascade,
                &format!("portal-terrain-csm-cascade-{cascade}"),
            )
        });
        let local_shadow_layout =
            device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
                label: Some("portal-terrain-local-shadow-layout"),
                bind_group_layouts: &[Some(local_shadow_pass_layout), Some(mesh_model_layout)],
                immediate_size: 0,
            });
        let local_shadow_pipeline = create_terrain_shadow_pipeline(
            device,
            &local_shadow_layout,
            &shadow_module,
            0,
            "portal-terrain-local-shadow",
        );

        let ao_module = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-terrain-ao-prepass-wgsl"),
            source: etalon::ShaderSource::Wgsl(TERRAIN_AO_PREPASS_WGSL.into()),
        });
        let ao_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-terrain-ao-prepass-layout"),
            bind_group_layouts: &[Some(ao_prepass_camera_layout), Some(mesh_model_layout)],
            immediate_size: 0,
        });
        let ao_prepass_pipeline =
            create_terrain_ao_prepass_pipeline(device, &ao_layout, &ao_module);

        let (repeat_sampler, splat_sampler) = create_terrain_samplers(device);
        let default_uniform = TerrainUniformGpu::default();
        let uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-terrain-uniform-buf"),
            contents: bytemuck::bytes_of(&default_uniform),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });

        Self {
            pipeline_sdr,
            pipeline_hdr,
            pipeline_sdr_rev_z,
            pipeline_hdr_rev_z,
            shadow_pipelines,
            local_shadow_pipeline,
            ao_prepass_pipeline,
            material_layout,
            repeat_sampler,
            splat_sampler,
            uniform_buf,
            material_bind: None,
            _albedo_tex: None,
            _normal_tex: None,
            _orm_tex: None,
            _splat_tex: None,
            vertex_buf: None,
            index_buf: None,
            index_count: 0,
            bounds: None,
            config: TerrainMaterialConfig::default(),
            decals: Vec::new(),
            generation: 0,
        }
    }

    pub(in crate::render::gpu) fn has_geometry(&self) -> bool {
        self.index_count > 0
            && self.vertex_buf.is_some()
            && self.index_buf.is_some()
            && self.material_bind.is_some()
    }

    pub(in crate::render::gpu) fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        self.bounds
    }

    pub(in crate::render::gpu) fn decal_count(&self) -> usize {
        self.decals.len()
    }

    pub(in crate::render::gpu) fn generation(&self) -> u64 {
        self.generation
    }

    pub(in crate::render::gpu) fn record(
        &self,
        pass: &mut etalon::RenderPass<'_>,
        frame_bind: &etalon::BindGroup,
        model_bind: &etalon::BindGroup,
        hdr: bool,
        reverse_z: bool,
    ) -> u64 {
        let (Some(vb), Some(ib), Some(mat_bind)) = (
            self.vertex_buf.as_ref(),
            self.index_buf.as_ref(),
            self.material_bind.as_ref(),
        ) else {
            return 0;
        };
        if self.index_count == 0 {
            return 0;
        }
        let pipeline = match (hdr, reverse_z) {
            (true, true) => self
                .pipeline_hdr_rev_z
                .as_ref()
                .unwrap_or(&self.pipeline_sdr_rev_z),
            (false, true) => &self.pipeline_sdr_rev_z,
            (true, false) => self.pipeline_hdr.as_ref().unwrap_or(&self.pipeline_sdr),
            (false, false) => &self.pipeline_sdr,
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, frame_bind, &[]);
        pass.set_bind_group(1, model_bind, &[]);
        pass.set_bind_group(2, mat_bind, &[]);
        pass.set_vertex_buffer(0, vb.slice(..));
        pass.set_index_buffer(ib.slice(..), etalon::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
        1
    }

    pub(in crate::render::gpu) fn record_shadow_cascade(
        &self,
        cascade: usize,
        pass: &mut etalon::RenderPass<'_>,
        shadow_uniform_bind: &etalon::BindGroup,
        model_bind: &etalon::BindGroup,
    ) -> u64 {
        let (Some(vb), Some(ib)) = (self.vertex_buf.as_ref(), self.index_buf.as_ref()) else {
            return 0;
        };
        if self.index_count == 0 || cascade >= self.shadow_pipelines.len() {
            return 0;
        }
        pass.set_pipeline(&self.shadow_pipelines[cascade]);
        pass.set_bind_group(0, shadow_uniform_bind, &[]);
        pass.set_bind_group(1, model_bind, &[]);
        pass.set_vertex_buffer(0, vb.slice(..));
        pass.set_index_buffer(ib.slice(..), etalon::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
        1
    }

    pub(in crate::render::gpu) fn record_local_shadow(
        &self,
        pass: &mut etalon::RenderPass<'_>,
        local_shadow_bind: &etalon::BindGroup,
        dyn_offset: u32,
        model_bind: &etalon::BindGroup,
    ) -> u64 {
        let (Some(vb), Some(ib)) = (self.vertex_buf.as_ref(), self.index_buf.as_ref()) else {
            return 0;
        };
        if self.index_count == 0 {
            return 0;
        }
        pass.set_pipeline(&self.local_shadow_pipeline);
        pass.set_bind_group(0, local_shadow_bind, &[dyn_offset]);
        pass.set_bind_group(1, model_bind, &[]);
        pass.set_vertex_buffer(0, vb.slice(..));
        pass.set_index_buffer(ib.slice(..), etalon::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
        1
    }

    pub(in crate::render::gpu) fn record_ao_prepass(
        &self,
        pass: &mut etalon::RenderPass<'_>,
        ao_camera_bind: &etalon::BindGroup,
        model_bind: &etalon::BindGroup,
    ) -> u64 {
        let (Some(vb), Some(ib)) = (self.vertex_buf.as_ref(), self.index_buf.as_ref()) else {
            return 0;
        };
        if self.index_count == 0 {
            return 0;
        }
        pass.set_pipeline(&self.ao_prepass_pipeline);
        pass.set_bind_group(0, ao_camera_bind, &[]);
        pass.set_bind_group(1, model_bind, &[]);
        pass.set_vertex_buffer(0, vb.slice(..));
        pass.set_index_buffer(ib.slice(..), etalon::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
        1
    }

    fn flush_uniform(&self, queue: &etalon::Queue) {
        let (bmin, bmax) = self.bounds.unwrap_or(([0.0; 3], [1.0; 3]));
        let uniform = self.config.to_uniform(bmin, bmax, &self.decals);
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniform));
    }
}

impl PortalGpu {
    /// Uploads a multi-layer height-blended terrain mesh, layer PBR texture arrays (up to 8 layers),
    /// and 4-channel (1-layer) or 8-channel (2-layer) RGBA8 splat map.
    pub fn upload_terrain(
        &mut self,
        mesh: &TerrainMeshInput,
        config: &TerrainMaterialConfig,
        layer_textures: &TerrainLayerTextures,
        splat_rgba8: &[u8],
        splat_dim: (u32, u32),
    ) -> Result<u32, String> {
        if mesh.vertices.is_empty() || mesh.indices.len() < 3 || mesh.indices.len() % 3 != 0 {
            return Err("terrain mesh requires non-empty triangle list".into());
        }
        if mesh.vertices.len() > MAX_TERRAIN_VERTICES || mesh.indices.len() > MAX_TERRAIN_INDICES {
            return Err("terrain mesh exceeds bounded vertex/index limits".into());
        }
        if mesh
            .indices
            .iter()
            .any(|&idx| (idx as usize) >= mesh.vertices.len())
        {
            return Err("terrain mesh index out of range".into());
        }
        let layer_count = layer_textures.validate()?;
        let (sw, sh) = splat_dim;
        if sw == 0 || sh == 0 {
            return Err("terrain splat dimensions must be non-zero".into());
        }
        let one_layer_bytes = (sw as usize)
            .checked_mul(sh as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| "terrain splat byte size overflow".to_string())?;
        let splat_layers = if splat_rgba8.len() == one_layer_bytes {
            vec![splat_rgba8.to_vec(), vec![0u8; one_layer_bytes]]
        } else if splat_rgba8.len() == one_layer_bytes * 2 {
            vec![
                splat_rgba8[..one_layer_bytes].to_vec(),
                splat_rgba8[one_layer_bytes..].to_vec(),
            ]
        } else {
            return Err(format!(
                "terrain splat bytes {} must equal 4-channel ({}) or 8-channel ({})",
                splat_rgba8.len(),
                one_layer_bytes,
                one_layer_bytes * 2
            ));
        };

        let (albedo_tex, albedo_view) = upload_texture_2d_array(
            &self.device,
            &self.queue,
            "portal-terrain-albedo-height-array",
            layer_textures.width,
            layer_textures.height,
            etalon::TextureFormat::Rgba8UnormSrgb,
            &layer_textures.albedo_height_rgba8,
            true,
            false,
        );
        let (normal_tex, normal_view) = upload_texture_2d_array(
            &self.device,
            &self.queue,
            "portal-terrain-normal-array",
            layer_textures.width,
            layer_textures.height,
            etalon::TextureFormat::Rgba8Unorm,
            &layer_textures.normal_rgba8,
            true,
            true,
        );
        let (orm_tex, orm_view) = upload_texture_2d_array(
            &self.device,
            &self.queue,
            "portal-terrain-orm-array",
            layer_textures.width,
            layer_textures.height,
            etalon::TextureFormat::Rgba8Unorm,
            &layer_textures.orm_rgba8,
            true,
            false,
        );
        let (splat_tex, splat_view) = upload_texture_2d_array(
            &self.device,
            &self.queue,
            "portal-terrain-splat-array",
            sw,
            sh,
            etalon::TextureFormat::Rgba8Unorm,
            &splat_layers,
            false,
            false,
        );

        let vertex_buf = self
            .device
            .create_buffer_init(&etalon::util::BufferInitDescriptor {
                label: Some("portal-terrain-vertex-buf"),
                contents: bytemuck::cast_slice(&mesh.vertices),
                usage: etalon::BufferUsages::VERTEX,
            });
        let index_buf = self
            .device
            .create_buffer_init(&etalon::util::BufferInitDescriptor {
                label: Some("portal-terrain-index-buf"),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: etalon::BufferUsages::INDEX,
            });

        self.ensure_terrain();
        let material_bind = {
            let terrain = self.terrain.as_ref().expect("terrain initialized");
            self.device.create_bind_group(&etalon::BindGroupDescriptor {
                label: Some("portal-terrain-material-bind"),
                layout: &terrain.material_layout,
                entries: &[
                    etalon::BindGroupEntry {
                        binding: 0,
                        resource: terrain.uniform_buf.as_entire_binding(),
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
                        resource: etalon::BindingResource::TextureView(&orm_view),
                    },
                    etalon::BindGroupEntry {
                        binding: 4,
                        resource: etalon::BindingResource::TextureView(&splat_view),
                    },
                    etalon::BindGroupEntry {
                        binding: 5,
                        resource: etalon::BindingResource::Sampler(&terrain.repeat_sampler),
                    },
                    etalon::BindGroupEntry {
                        binding: 6,
                        resource: etalon::BindingResource::Sampler(&terrain.splat_sampler),
                    },
                ],
            })
        };

        let mut cfg = config.clone();
        cfg.layer_count = layer_count;
        let index_count = {
            let terrain = self.terrain.as_mut().expect("terrain initialized");
            terrain.config = cfg;
            terrain.bounds = mesh.bounds();
            terrain._albedo_tex = Some(albedo_tex);
            terrain._normal_tex = Some(normal_tex);
            terrain._orm_tex = Some(orm_tex);
            terrain._splat_tex = Some(splat_tex);
            terrain.material_bind = Some(material_bind);
            terrain.vertex_buf = Some(vertex_buf);
            terrain.index_buf = Some(index_buf);
            terrain.index_count = mesh.indices.len() as u32;
            terrain.generation = terrain.generation.wrapping_add(1);
            terrain.flush_uniform(&self.queue);
            terrain.index_count
        };
        let occluder_positions: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| v.position).collect();
        if let Some(slab) = self.indirect_slab.as_mut() {
            slab.set_hzb_occluders(&self.device, &occluder_positions, &mesh.indices);
        } else {
            self.slab_hzb_occluders = Some((occluder_positions, mesh.indices.clone()));
        }
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
        self.ao_history_valid = false;
        Ok(index_count / 3)
    }

    /// Updates projected world-space terrain decals (up to `MAX_TERRAIN_DECALS = 16`).
    pub fn set_terrain_decals(&mut self, decals: &[TerrainDecalGpu]) {
        if let Some(terrain) = self.terrain.as_mut() {
            terrain.decals = decals.iter().copied().take(MAX_TERRAIN_DECALS).collect();
            terrain.flush_uniform(&self.queue);
        }
    }

    /// Clears any resident terrain mesh, textures, and decals from this viewport.
    pub fn clear_terrain(&mut self) {
        if let Some(terrain) = self.terrain.as_mut() {
            terrain.vertex_buf = None;
            terrain.index_buf = None;
            terrain.index_count = 0;
            terrain.material_bind = None;
            terrain._albedo_tex = None;
            terrain._normal_tex = None;
            terrain._orm_tex = None;
            terrain._splat_tex = None;
            terrain.bounds = None;
            terrain.decals.clear();
            terrain.generation = terrain.generation.wrapping_add(1);
        }
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
        self.ao_history_valid = false;
    }

    /// Returns `true` when multi-layer terrain geometry is uploaded and active.
    pub fn has_terrain(&self) -> bool {
        self.terrain.as_ref().is_some_and(|t| t.has_geometry())
    }
}
