//! Terrain pipeline constructors and mipmapped 2D-array texture upload helpers (`WP-SOTA-09`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::terrain::TerrainVertex;

use super::super::depth_stencil_state;

pub(super) fn terrain_vertex_layout() -> etalon::VertexBufferLayout<'static> {
    const ATTRS: [etalon::VertexAttribute; 3] = [
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x3,
            offset: 0,
            shader_location: 0,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x3,
            offset: 12,
            shader_location: 1,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x2,
            offset: 24,
            shader_location: 2,
        },
    ];
    etalon::VertexBufferLayout {
        array_stride: std::mem::size_of::<TerrainVertex>() as u64,
        step_mode: etalon::VertexStepMode::Vertex,
        attributes: &ATTRS,
    }
}

pub(super) fn create_terrain_pipeline(
    device: &etalon::Device,
    layout: &etalon::PipelineLayout,
    module: &etalon::ShaderModule,
    format: etalon::TextureFormat,
    label: &str,
) -> etalon::RenderPipeline {
    create_terrain_pipeline_with_depth(device, layout, module, format, label, None)
}

pub(super) fn create_terrain_pipeline_with_depth(
    device: &etalon::Device,
    layout: &etalon::PipelineLayout,
    module: &etalon::ShaderModule,
    format: etalon::TextureFormat,
    label: &str,
    depth_compare_override: Option<etalon::CompareFunction>,
) -> etalon::RenderPipeline {
    let mut ds = depth_stencil_state(etalon::TextureFormat::Depth32Float);
    if let Some(cmp) = depth_compare_override {
        ds.depth_compare = Some(cmp);
    }
    device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: etalon::VertexState {
            module,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[Some(terrain_vertex_layout())],
        },
        fragment: Some(etalon::FragmentState {
            module,
            entry_point: Some("fragment_main"),
            compilation_options: Default::default(),
            targets: &[Some(etalon::ColorTargetState {
                format,
                blend: None,
                write_mask: etalon::ColorWrites::ALL,
            })],
        }),
        primitive: etalon::PrimitiveState {
            topology: etalon::PrimitiveTopology::TriangleList,
            front_face: etalon::FrontFace::Ccw,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(ds),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn create_terrain_shadow_pipeline(
    device: &etalon::Device,
    layout: &etalon::PipelineLayout,
    module: &etalon::ShaderModule,
    cascade_index: usize,
    label: &str,
) -> etalon::RenderPipeline {
    let constants = [("SHADOW_CASCADE", cascade_index as f64)];
    device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: etalon::VertexState {
            module,
            entry_point: Some("shadow_vertex_main"),
            compilation_options: etalon::PipelineCompilationOptions {
                constants: &constants,
                zero_initialize_workgroup_memory: true,
            },
            buffers: &[Some(terrain_vertex_layout())],
        },
        fragment: None,
        primitive: etalon::PrimitiveState {
            topology: etalon::PrimitiveTopology::TriangleList,
            front_face: etalon::FrontFace::Ccw,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(etalon::DepthStencilState {
            format: etalon::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(etalon::CompareFunction::LessEqual),
            stencil: etalon::StencilState::default(),
            bias: etalon::DepthBiasState {
                constant: 2,
                slope_scale: 2.0,
                clamp: 0.0,
            },
        }),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn create_terrain_ao_prepass_pipeline(
    device: &etalon::Device,
    layout: &etalon::PipelineLayout,
    module: &etalon::ShaderModule,
) -> etalon::RenderPipeline {
    device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some("portal-terrain-ao-prepass"),
        layout: Some(layout),
        vertex: etalon::VertexState {
            module,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[Some(terrain_vertex_layout())],
        },
        fragment: Some(etalon::FragmentState {
            module,
            entry_point: Some("fragment_main"),
            compilation_options: Default::default(),
            targets: &[Some(etalon::ColorTargetState {
                format: etalon::TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: etalon::ColorWrites::ALL,
            })],
        }),
        primitive: etalon::PrimitiveState {
            topology: etalon::PrimitiveTopology::TriangleList,
            front_face: etalon::FrontFace::Ccw,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(depth_stencil_state(etalon::TextureFormat::Depth32Float)),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn create_terrain_material_layout(device: &etalon::Device) -> etalon::BindGroupLayout {
    let array_tex = |binding: u32| etalon::BindGroupLayoutEntry {
        binding,
        visibility: etalon::ShaderStages::FRAGMENT,
        ty: etalon::BindingType::Texture {
            sample_type: etalon::TextureSampleType::Float { filterable: true },
            view_dimension: etalon::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    };
    let sampler_entry = |binding: u32| etalon::BindGroupLayoutEntry {
        binding,
        visibility: etalon::ShaderStages::FRAGMENT,
        ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
        count: None,
    };
    device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-terrain-material-layout"),
        entries: &[
            etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: etalon::ShaderStages::FRAGMENT,
                ty: etalon::BindingType::Buffer {
                    ty: etalon::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: etalon::BufferSize::new(std::mem::size_of::<
                        etalon_render::terrain::TerrainUniformGpu,
                    >() as u64),
                },
                count: None,
            },
            array_tex(1),
            array_tex(2),
            array_tex(3),
            array_tex(4),
            sampler_entry(5),
            sampler_entry(6),
        ],
    })
}

pub(super) fn create_terrain_samplers(
    device: &etalon::Device,
) -> (etalon::Sampler, etalon::Sampler) {
    let repeat_sampler = device.create_sampler(&etalon::SamplerDescriptor {
        label: Some("portal-terrain-repeat-sampler"),
        address_mode_u: etalon::AddressMode::Repeat,
        address_mode_v: etalon::AddressMode::Repeat,
        address_mode_w: etalon::AddressMode::ClampToEdge,
        mag_filter: etalon::FilterMode::Linear,
        min_filter: etalon::FilterMode::Linear,
        mipmap_filter: etalon::MipmapFilterMode::Linear,
        anisotropy_clamp: 16,
        ..Default::default()
    });
    let splat_sampler = device.create_sampler(&etalon::SamplerDescriptor {
        label: Some("portal-terrain-splat-sampler"),
        address_mode_u: etalon::AddressMode::ClampToEdge,
        address_mode_v: etalon::AddressMode::ClampToEdge,
        address_mode_w: etalon::AddressMode::ClampToEdge,
        mag_filter: etalon::FilterMode::Linear,
        min_filter: etalon::FilterMode::Linear,
        mipmap_filter: etalon::MipmapFilterMode::Nearest,
        ..Default::default()
    });
    (repeat_sampler, splat_sampler)
}

#[inline]
fn srgb_u8_to_linear(v: u8) -> f32 {
    let s = f32::from(v) / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb_u8(l: f32) -> u8 {
    let c = l.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn downsample_rgba8_box(
    src: &[u8],
    w: u32,
    h: u32,
    renormalize_normal: bool,
) -> (Vec<u8>, u32, u32) {
    let nw = (w / 2).max(1);
    let nh = (h / 2).max(1);
    let mut dst = vec![0u8; (nw as usize) * (nh as usize) * 4];
    for y in 0..nh {
        let sy0 = (y * 2).min(h - 1);
        let sy1 = (y * 2 + 1).min(h - 1);
        for x in 0..nw {
            let sx0 = (x * 2).min(w - 1);
            let sx1 = (x * 2 + 1).min(w - 1);
            let idxs = [
                ((sy0 * w + sx0) * 4) as usize,
                ((sy0 * w + sx1) * 4) as usize,
                ((sy1 * w + sx0) * 4) as usize,
                ((sy1 * w + sx1) * 4) as usize,
            ];
            let out = ((y * nw + x) * 4) as usize;
            if renormalize_normal {
                let mut nx = 0.0f32;
                let mut ny = 0.0f32;
                let mut nz = 0.0f32;
                for i in idxs {
                    nx += (f32::from(src[i]) / 255.0) * 2.0 - 1.0;
                    ny += (f32::from(src[i + 1]) / 255.0) * 2.0 - 1.0;
                    nz += (f32::from(src[i + 2]) / 255.0) * 2.0 - 1.0;
                }
                let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
                dst[out] = ((nx * inv * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                dst[out + 1] = ((ny * inv * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                dst[out + 2] = ((nz * inv * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                dst[out + 3] = 255;
            } else {
                for c in 0..3 {
                    let sum: f32 = idxs.iter().map(|&i| srgb_u8_to_linear(src[i + c])).sum();
                    dst[out + c] = linear_to_srgb_u8(sum * 0.25);
                }
                let sum_a: u32 = idxs.iter().map(|&i| u32::from(src[i + 3])).sum();
                dst[out + 3] = ((sum_a + 2) / 4) as u8;
            }
        }
    }
    (dst, nw, nh)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn upload_texture_2d_array(
    device: &etalon::Device,
    queue: &etalon::Queue,
    label: &str,
    width: u32,
    height: u32,
    format: etalon::TextureFormat,
    layers: &[Vec<u8>],
    generate_mips: bool,
    renormalize_normals: bool,
) -> (etalon::Texture, etalon::TextureView) {
    let layer_count = layers.len() as u32;
    let mip_level_count = if generate_mips && width.is_power_of_two() && height.is_power_of_two() {
        width.max(height).trailing_zeros() + 1
    } else {
        1
    };
    let texture = device.create_texture(&etalon::TextureDescriptor {
        label: Some(label),
        size: etalon::Extent3d {
            width,
            height,
            depth_or_array_layers: layer_count.max(1),
        },
        mip_level_count,
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format,
        usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer_idx, base_pixels) in layers.iter().enumerate() {
        let mut cur_w = width;
        let mut cur_h = height;
        let mut cur_bytes = base_pixels.clone();
        for mip in 0..mip_level_count {
            queue.write_texture(
                etalon::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip,
                    origin: etalon::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer_idx as u32,
                    },
                    aspect: etalon::TextureAspect::All,
                },
                &cur_bytes,
                etalon::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(cur_w * 4),
                    rows_per_image: Some(cur_h),
                },
                etalon::Extent3d {
                    width: cur_w,
                    height: cur_h,
                    depth_or_array_layers: 1,
                },
            );
            if mip + 1 < mip_level_count {
                let (next_bytes, nw, nh) =
                    downsample_rgba8_box(&cur_bytes, cur_w, cur_h, renormalize_normals);
                cur_bytes = next_bytes;
                cur_w = nw;
                cur_h = nh;
            }
        }
    }
    let view = texture.create_view(&etalon::TextureViewDescriptor {
        label: Some(label),
        dimension: Some(etalon::TextureViewDimension::D2Array),
        ..Default::default()
    });
    (texture, view)
}
