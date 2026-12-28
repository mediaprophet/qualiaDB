//! Pipeline constructors, vertex layouts, and 2D-array texture upload helpers for `IndirectSlabGpu` (`WP-SOTA-10`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::biome_scatter::{BiomeWindUniformGpu, SlabInstanceVertex};
use etalon_render::mesh_slab::MeshSlabVertex;

use super::super::depth_stencil_state;

pub(super) fn slab_vertex_layout() -> etalon::VertexBufferLayout<'static> {
    const ATTRS: [etalon::VertexAttribute; 4] = [
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 0,
            shader_location: 0,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 16,
            shader_location: 1,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 32,
            shader_location: 2,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 48,
            shader_location: 3,
        },
    ];
    etalon::VertexBufferLayout {
        array_stride: std::mem::size_of::<MeshSlabVertex>() as u64,
        step_mode: etalon::VertexStepMode::Vertex,
        attributes: &ATTRS,
    }
}

pub(super) fn slab_instance_layout() -> etalon::VertexBufferLayout<'static> {
    const ATTRS: [etalon::VertexAttribute; 6] = [
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 0,
            shader_location: 4,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 16,
            shader_location: 5,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 32,
            shader_location: 6,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 48,
            shader_location: 7,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 64,
            shader_location: 8,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 80,
            shader_location: 9,
        },
    ];
    etalon::VertexBufferLayout {
        array_stride: std::mem::size_of::<SlabInstanceVertex>() as u64,
        step_mode: etalon::VertexStepMode::Instance,
        attributes: &ATTRS,
    }
}

pub(super) fn create_slab_material_layout(device: &etalon::Device) -> etalon::BindGroupLayout {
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
    device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-slab-material-layout"),
        entries: &[
            etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: etalon::ShaderStages::VERTEX_FRAGMENT,
                ty: etalon::BindingType::Buffer {
                    ty: etalon::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: etalon::BufferSize::new(
                        std::mem::size_of::<BiomeWindUniformGpu>() as u64,
                    ),
                },
                count: None,
            },
            array_tex(1),
            array_tex(2),
            etalon::BindGroupLayoutEntry {
                binding: 3,
                visibility: etalon::ShaderStages::FRAGMENT,
                ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

pub(super) fn create_slab_render_pipeline(
    device: &etalon::Device,
    layout: &etalon::PipelineLayout,
    module: &etalon::ShaderModule,
    format: etalon::TextureFormat,
    cull_back: bool,
    label: &str,
) -> etalon::RenderPipeline {
    create_slab_render_pipeline_with_depth(device, layout, module, format, cull_back, label, false)
}

pub(super) fn create_slab_render_pipeline_with_depth(
    device: &etalon::Device,
    layout: &etalon::PipelineLayout,
    module: &etalon::ShaderModule,
    format: etalon::TextureFormat,
    cull_back: bool,
    label: &str,
    reverse_z: bool,
) -> etalon::RenderPipeline {
    let mut ds = depth_stencil_state(etalon::TextureFormat::Depth32Float);
    if reverse_z {
        ds.depth_compare = Some(etalon::CompareFunction::GreaterEqual);
    }
    device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: etalon::VertexState {
            module,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[Some(slab_vertex_layout()), Some(slab_instance_layout())],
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
            cull_mode: if cull_back {
                Some(etalon::Face::Back)
            } else {
                None
            },
            ..Default::default()
        },
        depth_stencil: Some(ds),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn create_slab_shadow_pipeline(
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
            buffers: &[Some(slab_vertex_layout()), Some(slab_instance_layout())],
        },
        fragment: Some(etalon::FragmentState {
            module,
            entry_point: Some("shadow_fragment_main"),
            compilation_options: Default::default(),
            targets: &[],
        }),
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

pub(super) fn create_slab_ao_prepass_pipeline(
    device: &etalon::Device,
    layout: &etalon::PipelineLayout,
    module: &etalon::ShaderModule,
) -> etalon::RenderPipeline {
    device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some("portal-slab-ao-prepass"),
        layout: Some(layout),
        vertex: etalon::VertexState {
            module,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[Some(slab_vertex_layout()), Some(slab_instance_layout())],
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

pub(super) fn upload_slab_array_texture(
    device: &etalon::Device,
    queue: &etalon::Queue,
    layers: &[&[u8]],
    width: u32,
    height: u32,
    format: etalon::TextureFormat,
    label: &str,
) -> Result<(etalon::Texture, etalon::TextureView), String> {
    if layers.is_empty() || width == 0 || height == 0 {
        return Err(format!("{label}: empty texture array or zero extent"));
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| format!("{label}: dimension overflow"))?;
    for (i, layer) in layers.iter().enumerate() {
        if layer.len() != expected {
            return Err(format!(
                "{label}: layer {i} has {} bytes, expected {expected}",
                layer.len()
            ));
        }
    }
    let layer_count = layers.len() as u32;
    let tex = device.create_texture(&etalon::TextureDescriptor {
        label: Some(label),
        size: etalon::Extent3d {
            width,
            height,
            depth_or_array_layers: layer_count.max(2),
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format,
        usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for layer_idx in 0..layer_count.max(2) {
        let src = layers[(layer_idx as usize).min(layers.len() - 1)];
        queue.write_texture(
            etalon::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: etalon::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer_idx,
                },
                aspect: etalon::TextureAspect::All,
            },
            src,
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
    }
    let view = tex.create_view(&etalon::TextureViewDescriptor {
        dimension: Some(etalon::TextureViewDimension::D2Array),
        ..Default::default()
    });
    Ok((tex, view))
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn readback_gpu_bytes(
    device: &etalon::Device,
    queue: &etalon::Queue,
    src: &etalon::Buffer,
    byte_len: u64,
    label: &str,
) -> Result<Vec<u8>, String> {
    if byte_len == 0 {
        return Ok(Vec::new());
    }
    let staging = device.create_buffer(&etalon::BufferDescriptor {
        label: Some(label),
        size: byte_len,
        usage: etalon::BufferUsages::COPY_DST | etalon::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&etalon::CommandEncoderDescriptor {
        label: Some(label),
    });
    enc.copy_buffer_to_buffer(src, 0, &staging, 0, byte_len);
    queue.submit(Some(enc.finish()));
    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(etalon::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = device.poll(etalon::PollType::wait_indefinitely());
    rx.recv()
        .map_err(|_| format!("{label}: readback channel closed"))?
        .map_err(|e| format!("{label}: map_async failed: {e:?}"))?;
    let view = slice
        .get_mapped_range()
        .map_err(|e| format!("{label}: get_mapped_range failed: {e:?}"))?;
    let out = view[..byte_len as usize].to_vec();
    drop(view);
    staging.unmap();
    Ok(out)
}
