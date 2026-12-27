// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Etalon GPU CDLOD Quadtree Terrain Pipeline (`cdlod_pipeline.rs` + `cdlod_terrain.wgsl`).
//!
//! Compiles `cdlod_terrain.wgsl`, allocates shared unit-patch + crack-free skirt buffers,
//! uploads `.f32` (`R32Float`) DEM heightfield textures, and records instanced draws.

pub use super::cdlod_math::{
    build_cdlod_unit_patch_mesh, compute_curved_earth_drop_cpu,
    evaluate_cdlod_vertex_world_rel_cpu, max_adjacent_dem_seam_delta_m,
    prepare_cdlod_nodes_floating_origin_f64, sample_dem_bilinear_cpu, CdlodFrameUniforms,
    CdlodNodeInstanceGpu, CdlodPatchVertex, CdlodPipelineConfig, CdlodPipelineError,
    DEFAULT_CDLOD_PATCH_SUBDIVISIONS, DEFAULT_MAX_CDLOD_INSTANCES, MIN_CDLOD_SKIRT_DROP_M,
};

/// Embedded `prism`-validated WGSL source for the GPU CDLOD terrain pipeline.
pub const CDLOD_TERRAIN_WGSL: &str = include_str!("cdlod_terrain.wgsl");

/// Resident `.f32` (`R32Float`) DEM heightfield texture and view bound into [`CdlodTerrainPipeline`].
pub struct DemHeightTexture {
    pub texture: etalon::Texture,
    pub view: etalon::TextureView,
    pub width: u32,
    pub height: u32,
}

/// Live Etalon GPU pipeline for CDLOD quadtree terrain patches with crack-free vertical skirts.
pub struct CdlodTerrainPipeline {
    pub pipeline: etalon::RenderPipeline,
    pub bind_group_layout: etalon::BindGroupLayout,
    pub frame_uniform_buffer: etalon::Buffer,
    pub patch_vertex_buffer: etalon::Buffer,
    pub patch_index_buffer: etalon::Buffer,
    pub patch_index_count: u32,
    pub instance_buffer: etalon::Buffer,
    pub max_instances: u32,
    pub grid_subdivisions: u32,
}

impl CdlodTerrainPipeline {
    /// Compile [`CDLOD_TERRAIN_WGSL`] and allocate the shared unit-patch + skirt mesh and instance buffer.
    pub fn new(
        device: &etalon::Device,
        config: CdlodPipelineConfig,
    ) -> Result<Self, CdlodPipelineError> {
        let (patch_verts, patch_indices) = build_cdlod_unit_patch_mesh(config.grid_subdivisions)?;
        let max_instances = config.max_instances.max(1);

        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("geo-viewport-cdlod-terrain-shader"),
            source: etalon::ShaderSource::Wgsl(CDLOD_TERRAIN_WGSL.into()),
        });

        let bind_group_layout =
            device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
                label: Some("geo-viewport-cdlod-terrain-bgl"),
                entries: &[
                    etalon::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: etalon::ShaderStages::VERTEX_FRAGMENT,
                        ty: etalon::BindingType::Buffer {
                            ty: etalon::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: core::num::NonZeroU64::new(
                                core::mem::size_of::<CdlodFrameUniforms>() as u64,
                            ),
                        },
                        count: None,
                    },
                    etalon::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: etalon::ShaderStages::VERTEX_FRAGMENT,
                        ty: etalon::BindingType::Texture {
                            sample_type: etalon::TextureSampleType::Float { filterable: false },
                            view_dimension: etalon::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });

        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("geo-viewport-cdlod-terrain-layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let depth_stencil = config.depth_format.map(|format| etalon::DepthStencilState {
            format,
            depth_write_enabled: Some(true),
            depth_compare: Some(if config.reverse_z {
                etalon::CompareFunction::GreaterEqual
            } else {
                etalon::CompareFunction::LessEqual
            }),
            stencil: etalon::StencilState::default(),
            bias: etalon::DepthBiasState::default(),
        });

        let pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("geo-viewport-cdlod-terrain-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("vs_cdlod_terrain"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(etalon::VertexBufferLayout {
                        array_stride: core::mem::size_of::<CdlodPatchVertex>() as u64,
                        step_mode: etalon::VertexStepMode::Vertex,
                        attributes: &[
                            etalon::VertexAttribute {
                                offset: 0,
                                shader_location: 0,
                                format: etalon::VertexFormat::Float32x2,
                            },
                            etalon::VertexAttribute {
                                offset: 8,
                                shader_location: 1,
                                format: etalon::VertexFormat::Float32x2,
                            },
                            etalon::VertexAttribute {
                                offset: 16,
                                shader_location: 2,
                                format: etalon::VertexFormat::Float32x2,
                            },
                        ],
                    }),
                    Some(etalon::VertexBufferLayout {
                        array_stride: core::mem::size_of::<CdlodNodeInstanceGpu>() as u64,
                        step_mode: etalon::VertexStepMode::Instance,
                        attributes: &[
                            etalon::VertexAttribute {
                                offset: 0,
                                shader_location: 3,
                                format: etalon::VertexFormat::Float32x4,
                            },
                            etalon::VertexAttribute {
                                offset: 16,
                                shader_location: 4,
                                format: etalon::VertexFormat::Float32x4,
                            },
                            etalon::VertexAttribute {
                                offset: 32,
                                shader_location: 5,
                                format: etalon::VertexFormat::Float32x4,
                            },
                            etalon::VertexAttribute {
                                offset: 48,
                                shader_location: 6,
                                format: etalon::VertexFormat::Float32x4,
                            },
                        ],
                    }),
                ],
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("fs_cdlod_terrain"),
                compilation_options: Default::default(),
                targets: &[Some(etalon::ColorTargetState {
                    format: config.color_format,
                    blend: None,
                    write_mask: etalon::ColorWrites::ALL,
                })],
            }),
            primitive: etalon::PrimitiveState {
                topology: etalon::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: etalon::FrontFace::Ccw,
                cull_mode: Some(etalon::Face::Back),
                unclipped_depth: false,
                polygon_mode: etalon::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil,
            multisample: etalon::MultisampleState {
                count: config.sample_count.max(1),
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        let frame_uniform_buffer = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("geo-viewport-cdlod-frame-uniforms"),
            size: core::mem::size_of::<CdlodFrameUniforms>() as u64,
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let patch_vertex_buffer = create_initialized_buffer(
            device,
            "geo-viewport-cdlod-patch-vbo",
            bytemuck::cast_slice(&patch_verts),
            etalon::BufferUsages::VERTEX,
        );
        let patch_index_buffer = create_initialized_buffer(
            device,
            "geo-viewport-cdlod-patch-ibo",
            bytemuck::cast_slice(&patch_indices),
            etalon::BufferUsages::INDEX,
        );
        let instance_buffer = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("geo-viewport-cdlod-instance-vbo"),
            size: max_instances as u64 * core::mem::size_of::<CdlodNodeInstanceGpu>() as u64,
            usage: etalon::BufferUsages::VERTEX | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Ok(Self {
            pipeline,
            bind_group_layout,
            frame_uniform_buffer,
            patch_vertex_buffer,
            patch_index_buffer,
            patch_index_count: patch_indices.len() as u32,
            instance_buffer,
            max_instances,
            grid_subdivisions: config.grid_subdivisions,
        })
    }

    /// Upload a validated `.f32` DEM heightfield slice into an `R32Float` 2D GPU texture.
    pub fn upload_f32_dem_texture(
        device: &etalon::Device,
        queue: &etalon::Queue,
        label: Option<&str>,
        width: u32,
        height: u32,
        elevations_m: &[f32],
    ) -> Result<DemHeightTexture, CdlodPipelineError> {
        let expected = (width as usize).checked_mul(height as usize);
        if width == 0 || height == 0 || expected != Some(elevations_m.len()) {
            return Err(CdlodPipelineError::InvalidDemDimensions {
                width,
                height,
                len: elevations_m.len(),
            });
        }
        for (index, sample) in elevations_m.iter().enumerate() {
            if !sample.is_finite() {
                return Err(CdlodPipelineError::NonFiniteDemSample { index });
            }
        }

        let texture = device.create_texture(&etalon::TextureDescriptor {
            label,
            size: etalon::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::R32Float,
            usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        queue.write_texture(
            etalon::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: etalon::Origin3d::ZERO,
                aspect: etalon::TextureAspect::All,
            },
            bytemuck::cast_slice(elevations_m),
            etalon::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            etalon::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&etalon::TextureViewDescriptor::default());
        Ok(DemHeightTexture {
            texture,
            view,
            width,
            height,
        })
    }

    /// Create a bind group pairing [`Self::frame_uniform_buffer`] with a resident [`DemHeightTexture`].
    pub fn create_dem_bind_group(
        &self,
        device: &etalon::Device,
        dem_texture: &DemHeightTexture,
    ) -> etalon::BindGroup {
        device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("geo-viewport-cdlod-dem-bg"),
            layout: &self.bind_group_layout,
            entries: &[
                etalon::BindGroupEntry {
                    binding: 0,
                    resource: self.frame_uniform_buffer.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 1,
                    resource: etalon::BindingResource::TextureView(&dem_texture.view),
                },
            ],
        })
    }

    /// Write per-frame camera, sun, curvature, and SLGA cutaway uniforms.
    pub fn write_frame_uniforms(&self, queue: &etalon::Queue, uniforms: &CdlodFrameUniforms) {
        queue.write_buffer(&self.frame_uniform_buffer, 0, bytemuck::bytes_of(uniforms));
    }

    /// Upload active CDLOD quadtree node instances for the current frame.
    pub fn write_node_instances(
        &self,
        queue: &etalon::Queue,
        instances: &[CdlodNodeInstanceGpu],
    ) -> Result<u32, CdlodPipelineError> {
        if instances.len() > self.max_instances as usize {
            return Err(CdlodPipelineError::InstanceCapacityExceeded {
                requested: instances.len(),
                capacity: self.max_instances,
            });
        }
        if !instances.is_empty() {
            queue.write_buffer(&self.instance_buffer, 0, bytemuck::cast_slice(instances));
        }
        Ok(instances.len() as u32)
    }

    /// Record indexed-instanced CDLOD terrain patch draw commands into `pass`.
    pub fn record_draw(
        &self,
        pass: &mut etalon::RenderPass<'_>,
        dem_bind_group: &etalon::BindGroup,
        instance_count: u32,
    ) {
        if instance_count == 0 {
            return;
        }
        let clamped = instance_count.min(self.max_instances);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, dem_bind_group, &[]);
        pass.set_vertex_buffer(0, self.patch_vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        pass.set_index_buffer(self.patch_index_buffer.slice(..), etalon::IndexFormat::Uint32);
        pass.draw_indexed(0..self.patch_index_count, 0, 0..clamped);
    }
}

pub(crate) fn create_initialized_buffer(
    device: &etalon::Device,
    label: &str,
    bytes: &[u8],
    usage: etalon::BufferUsages,
) -> etalon::Buffer {
    let aligned_size = ((bytes.len().max(4) + 3) & !3) as u64;
    let buffer = device.create_buffer(&etalon::BufferDescriptor {
        label: Some(label),
        size: aligned_size,
        usage,
        mapped_at_creation: true,
    });
    buffer
        .slice(..bytes.len() as u64)
        .get_mapped_range_mut()
        .expect("buffer mapped at creation")
        .copy_from_slice(bytes);
    buffer.unmap();
    buffer
}
