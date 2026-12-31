// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Etalon GPU Vector Overlay & Curved SDF Label Atlas Pipeline (`vector_pipeline.rs` + `vector_overlay.wgsl`).
//!
//! Renders curved Earth-surface PMTiles/MVT roads, waterways, 2.5D extruded building footprints,
//! and hypsometric contours (`vs_vector_feature` / `fs_vector_feature`) alongside curve-following
//! MSDF/SDF glyph atlas labels (`vs_sdf_label` / `fs_sdf_label`).

use super::cdlod_pipeline::create_initialized_buffer;
pub use super::vector_types::{
    SdfGlyphInstanceGpu, VectorFeatureKind, VectorOverlayUniforms, VectorOverlayVertex,
    VectorPipelineConfig, VectorPipelineError, DEFAULT_MAX_SDF_GLYPHS, DEFAULT_MAX_VECTOR_INDICES,
    DEFAULT_MAX_VECTOR_VERTICES,
};
use crate::ui_msdf_text::{
    generate_procedural_msdf_atlas_into, MSDF_ATLAS_HEIGHT, MSDF_ATLAS_WIDTH,
};

use std::sync::{Mutex, OnceLock};

/// Embedded `prism`-validated WGSL source for curved vector geometry and MSDF/SDF labels.
pub const VECTOR_OVERLAY_WGSL: &str = include_str!("vector_overlay.wgsl");

const MAX_CACHED_MSDF_DEVICES: usize = 8;

/// Process-wide cached RGBA8 bytes for the procedural 96-glyph MSDF atlas.
pub fn cached_msdf_atlas_rgba8() -> &'static [u8] {
    static MSDF_ATLAS_BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    MSDF_ATLAS_BYTES
        .get_or_init(|| {
            let mut atlas_rgba8 = vec![0u8; MSDF_ATLAS_WIDTH * MSDF_ATLAS_HEIGHT * 4];
            let _ = generate_procedural_msdf_atlas_into(&mut atlas_rgba8);
            atlas_rgba8
        })
        .as_slice()
}

fn get_or_upload_msdf_atlas(
    device: &etalon::Device,
    queue: &etalon::Queue,
) -> (etalon::Texture, etalon::TextureView) {
    static MSDF_GPU_CACHE: OnceLock<
        Mutex<Vec<(etalon::Device, etalon::Texture, etalon::TextureView)>>,
    > = OnceLock::new();
    let cache = MSDF_GPU_CACHE.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut guard) = cache.lock() {
        if let Some(pos) = guard.iter().position(|(cached_dev, _, _)| cached_dev == device) {
            let entry = guard.remove(pos);
            let result = (entry.1.clone(), entry.2.clone());
            guard.push(entry);
            return result;
        }
    }

    let atlas_rgba8 = cached_msdf_atlas_rgba8();
    let texture = device.create_texture(&etalon::TextureDescriptor {
        label: Some("geo-viewport-procedural-msdf-atlas"),
        size: etalon::Extent3d {
            width: MSDF_ATLAS_WIDTH as u32,
            height: MSDF_ATLAS_HEIGHT as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format: etalon::TextureFormat::Rgba8Unorm,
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
        atlas_rgba8,
        etalon::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some((MSDF_ATLAS_WIDTH * 4) as u32),
            rows_per_image: Some(MSDF_ATLAS_HEIGHT as u32),
        },
        etalon::Extent3d {
            width: MSDF_ATLAS_WIDTH as u32,
            height: MSDF_ATLAS_HEIGHT as u32,
            depth_or_array_layers: 1,
        },
    );
    let view = texture.create_view(&etalon::TextureViewDescriptor::default());

    if let Ok(mut guard) = cache.lock() {
        if let Some(pos) = guard.iter().position(|(cached_dev, _, _)| cached_dev == device) {
            let entry = guard.remove(pos);
            let result = (entry.1.clone(), entry.2.clone());
            guard.push(entry);
            return result;
        }
        if guard.len() >= MAX_CACHED_MSDF_DEVICES {
            guard.remove(0);
        }
        guard.push((device.clone(), texture.clone(), view.clone()));
    }
    (texture, view)
}

/// Live Etalon GPU pipelines for curved PMTiles/MVT vector overlays and curve-following SDF labels.
pub struct VectorOverlayPipeline {
    pub feature_pipeline: etalon::RenderPipeline,
    pub label_pipeline: etalon::RenderPipeline,
    pub bind_group_layout: etalon::BindGroupLayout,
    pub uniform_buffer: etalon::Buffer,
    pub sdf_atlas_texture: etalon::Texture,
    pub sdf_atlas_view: etalon::TextureView,
    pub sdf_atlas_sampler: etalon::Sampler,
    pub bind_group: etalon::BindGroup,
    pub vertex_buffer: etalon::Buffer,
    pub index_buffer: etalon::Buffer,
    pub glyph_instance_buffer: etalon::Buffer,
    pub max_vertices: u32,
    pub max_indices: u32,
    pub max_glyphs: u32,
}

impl VectorOverlayPipeline {
    /// Compile [`VECTOR_OVERLAY_WGSL`], upload the procedural 96-glyph MSDF atlas, and allocate buffers.
    pub fn new(
        device: &etalon::Device,
        queue: &etalon::Queue,
        config: VectorPipelineConfig,
    ) -> Self {
        let max_vertices = config.max_vertices.max(64);
        let max_indices = config.max_indices.max(192);
        let max_glyphs = config.max_glyphs.max(32);

        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("geo-viewport-vector-overlay-shader"),
            source: etalon::ShaderSource::Wgsl(VECTOR_OVERLAY_WGSL.into()),
        });

        let bind_group_layout =
            device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
                label: Some("geo-viewport-vector-overlay-bgl"),
                entries: &[
                    etalon::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: etalon::ShaderStages::VERTEX_FRAGMENT,
                        ty: etalon::BindingType::Buffer {
                            ty: etalon::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: core::num::NonZeroU64::new(
                                core::mem::size_of::<VectorOverlayUniforms>() as u64,
                            ),
                        },
                        count: None,
                    },
                    etalon::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: etalon::ShaderStages::FRAGMENT,
                        ty: etalon::BindingType::Texture {
                            sample_type: etalon::TextureSampleType::Float { filterable: true },
                            view_dimension: etalon::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    etalon::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: etalon::ShaderStages::FRAGMENT,
                        ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("geo-viewport-vector-overlay-layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let depth_compare = if config.reverse_z {
            etalon::CompareFunction::GreaterEqual
        } else {
            etalon::CompareFunction::LessEqual
        };

        let feature_pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("geo-viewport-vector-feature-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("vs_vector_feature"),
                compilation_options: Default::default(),
                buffers: &[Some(etalon::VertexBufferLayout {
                    array_stride: core::mem::size_of::<VectorOverlayVertex>() as u64,
                    step_mode: etalon::VertexStepMode::Vertex,
                    attributes: &[
                        etalon::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: etalon::VertexFormat::Float32x3,
                        },
                        etalon::VertexAttribute {
                            offset: 12,
                            shader_location: 1,
                            format: etalon::VertexFormat::Uint32,
                        },
                        etalon::VertexAttribute {
                            offset: 16,
                            shader_location: 2,
                            format: etalon::VertexFormat::Float32x3,
                        },
                        etalon::VertexAttribute {
                            offset: 28,
                            shader_location: 3,
                            format: etalon::VertexFormat::Float32,
                        },
                        etalon::VertexAttribute {
                            offset: 32,
                            shader_location: 4,
                            format: etalon::VertexFormat::Float32x2,
                        },
                        etalon::VertexAttribute {
                            offset: 40,
                            shader_location: 5,
                            format: etalon::VertexFormat::Uint32,
                        },
                        etalon::VertexAttribute {
                            offset: 44,
                            shader_location: 6,
                            format: etalon::VertexFormat::Uint32,
                        },
                    ],
                })],
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("fs_vector_feature"),
                compilation_options: Default::default(),
                targets: &[Some(etalon::ColorTargetState {
                    format: config.color_format,
                    blend: Some(etalon::BlendState::ALPHA_BLENDING),
                    write_mask: etalon::ColorWrites::ALL,
                })],
            }),
            primitive: etalon::PrimitiveState {
                topology: etalon::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: etalon::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: etalon::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: config.depth_format.map(|format| etalon::DepthStencilState {
                format,
                depth_write_enabled: Some(true),
                depth_compare: Some(depth_compare),
                stencil: etalon::StencilState::default(),
                bias: etalon::DepthBiasState::default(),
            }),
            multisample: etalon::MultisampleState {
                count: config.sample_count.max(1),
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        let label_pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("geo-viewport-sdf-label-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("vs_sdf_label"),
                compilation_options: Default::default(),
                buffers: &[Some(etalon::VertexBufferLayout {
                    array_stride: core::mem::size_of::<SdfGlyphInstanceGpu>() as u64,
                    step_mode: etalon::VertexStepMode::Instance,
                    attributes: &[
                        etalon::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: etalon::VertexFormat::Float32x4,
                        },
                        etalon::VertexAttribute {
                            offset: 16,
                            shader_location: 1,
                            format: etalon::VertexFormat::Float32x4,
                        },
                        etalon::VertexAttribute {
                            offset: 32,
                            shader_location: 2,
                            format: etalon::VertexFormat::Uint32x4,
                        },
                    ],
                })],
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("fs_sdf_label"),
                compilation_options: Default::default(),
                targets: &[Some(etalon::ColorTargetState {
                    format: config.color_format,
                    blend: Some(etalon::BlendState::ALPHA_BLENDING),
                    write_mask: etalon::ColorWrites::ALL,
                })],
            }),
            primitive: etalon::PrimitiveState {
                topology: etalon::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: etalon::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: etalon::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: config.depth_format.map(|format| etalon::DepthStencilState {
                format,
                depth_write_enabled: Some(false),
                depth_compare: Some(etalon::CompareFunction::Always),
                stencil: etalon::StencilState::default(),
                bias: etalon::DepthBiasState::default(),
            }),
            multisample: etalon::MultisampleState {
                count: config.sample_count.max(1),
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        let (sdf_atlas_texture, sdf_atlas_view) = get_or_upload_msdf_atlas(device, queue);
        let sdf_atlas_sampler = device.create_sampler(&etalon::SamplerDescriptor {
            label: Some("geo-viewport-msdf-linear-sampler"),
            address_mode_u: etalon::AddressMode::ClampToEdge,
            address_mode_v: etalon::AddressMode::ClampToEdge,
            address_mode_w: etalon::AddressMode::ClampToEdge,
            mag_filter: etalon::FilterMode::Linear,
            min_filter: etalon::FilterMode::Linear,
            mipmap_filter: etalon::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let uniform_buffer = create_initialized_buffer(
            device,
            "geo-viewport-vector-overlay-uniforms",
            bytemuck::bytes_of(&VectorOverlayUniforms::default()),
            etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        );

        let bind_group = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("geo-viewport-vector-overlay-bg"),
            layout: &bind_group_layout,
            entries: &[
                etalon::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 1,
                    resource: etalon::BindingResource::TextureView(&sdf_atlas_view),
                },
                etalon::BindGroupEntry {
                    binding: 2,
                    resource: etalon::BindingResource::Sampler(&sdf_atlas_sampler),
                },
            ],
        });

        let vertex_buffer = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("geo-viewport-vector-vbo"),
            size: max_vertices as u64 * core::mem::size_of::<VectorOverlayVertex>() as u64,
            usage: etalon::BufferUsages::VERTEX | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let index_buffer = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("geo-viewport-vector-ibo"),
            size: max_indices as u64 * 4,
            usage: etalon::BufferUsages::INDEX | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let glyph_instance_buffer = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("geo-viewport-sdf-glyph-vbo"),
            size: max_glyphs as u64 * core::mem::size_of::<SdfGlyphInstanceGpu>() as u64,
            usage: etalon::BufferUsages::VERTEX | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            feature_pipeline,
            label_pipeline,
            bind_group_layout,
            uniform_buffer,
            sdf_atlas_texture,
            sdf_atlas_view,
            sdf_atlas_sampler,
            bind_group,
            vertex_buffer,
            index_buffer,
            glyph_instance_buffer,
            max_vertices,
            max_indices,
            max_glyphs,
        }
    }

    /// Write per-frame projection, curvature, zoom, and SDF halo parameters.
    pub fn write_uniforms(&self, queue: &etalon::Queue, uniforms: &VectorOverlayUniforms) {
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(uniforms));
    }

    /// Upload vector feature mesh geometry (roads, waterways, extruded buildings, contours).
    pub fn write_feature_mesh(
        &self,
        queue: &etalon::Queue,
        vertices: &[VectorOverlayVertex],
        indices: &[u32],
    ) -> Result<u32, VectorPipelineError> {
        if vertices.len() > self.max_vertices as usize {
            return Err(VectorPipelineError::VertexCapacityExceeded {
                requested: vertices.len(),
                capacity: self.max_vertices,
            });
        }
        if indices.len() > self.max_indices as usize {
            return Err(VectorPipelineError::IndexCapacityExceeded {
                requested: indices.len(),
                capacity: self.max_indices,
            });
        }
        if !vertices.is_empty() {
            queue.write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(vertices));
        }
        if !indices.is_empty() {
            queue.write_buffer(&self.index_buffer, 0, bytemuck::cast_slice(indices));
        }
        Ok(indices.len() as u32)
    }

    /// Upload curve-following MSDF/SDF glyph instances.
    pub fn write_sdf_glyphs(
        &self,
        queue: &etalon::Queue,
        glyphs: &[SdfGlyphInstanceGpu],
    ) -> Result<u32, VectorPipelineError> {
        if glyphs.len() > self.max_glyphs as usize {
            return Err(VectorPipelineError::GlyphCapacityExceeded {
                requested: glyphs.len(),
                capacity: self.max_glyphs,
            });
        }
        if !glyphs.is_empty() {
            queue.write_buffer(&self.glyph_instance_buffer, 0, bytemuck::cast_slice(glyphs));
        }
        Ok(glyphs.len() as u32)
    }

    /// Record draw commands for curved vector features and curve-following SDF labels.
    pub fn record_draw(
        &self,
        pass: &mut etalon::RenderPass<'_>,
        feature_index_count: u32,
        glyph_count: u32,
    ) {
        if feature_index_count > 0 {
            let count = feature_index_count.min(self.max_indices);
            pass.set_pipeline(&self.feature_pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.set_index_buffer(self.index_buffer.slice(..), etalon::IndexFormat::Uint32);
            pass.draw_indexed(0..count, 0, 0..1);
        }
        if glyph_count > 0 {
            let count = glyph_count.min(self.max_glyphs);
            pass.set_pipeline(&self.label_pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.glyph_instance_buffer.slice(..));
            pass.draw(0..6, 0..count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msdf_atlas_bytes_are_cached_in_oncelock() {
        let first = cached_msdf_atlas_rgba8();
        let second = cached_msdf_atlas_rgba8();
        assert_eq!(first.len(), MSDF_ATLAS_WIDTH * MSDF_ATLAS_HEIGHT * 4);
        assert_eq!(first.as_ptr(), second.as_ptr());
        assert!(first.iter().any(|&b| b != 0));
    }
}
