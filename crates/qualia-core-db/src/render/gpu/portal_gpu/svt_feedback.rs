//! GPU pipeline, dynamic-offset feedback pass, tier-scaled dual physical page atlases, and
//! mipmapped `Rgba8Unorm` indirection page-table helpers for WP-SOTA-13 Sparse Virtual Texturing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use bytemuck::{Pod, Zeroable};
#[cfg(not(target_arch = "wasm32"))]
use etalon_render::texture_codec::decode_gpu_feedback_rgba16u;
use etalon_render::texture_codec::{SvtFeedbackRequest, SvtPyramidSpec};

pub(super) const SVT_FEEDBACK_UNIFORM_STRIDE: u64 = 256;
pub(super) const SVT_MAX_FEEDBACK_DRAWS: usize = 256;

#[repr(C, align(256))]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct SvtFeedbackUniformGpu {
    pub virtual_dims_and_scale: [f32; 4],
    pub ids_and_limits: [u32; 4],
    pub uv_offset_scale: [f32; 4],
    pub uv_rotation: [f32; 4],
    _pad: [u32; 48],
}

const _: [(); SVT_FEEDBACK_UNIFORM_STRIDE as usize] =
    [(); std::mem::size_of::<SvtFeedbackUniformGpu>()];

impl SvtFeedbackUniformGpu {
    pub fn from_spec(
        spec: &SvtPyramidSpec,
        vtex_id: u16,
        inv_scale: f32,
        uv_offset_scale: [f32; 4],
        uv_rotation: [f32; 4],
    ) -> Self {
        Self {
            virtual_dims_and_scale: [
                spec.virtual_width as f32,
                spec.virtual_height as f32,
                spec.tile_size as f32,
                inv_scale,
            ],
            ids_and_limits: [
                u32::from(vtex_id),
                u32::from(spec.mip_count.saturating_sub(1)),
                u32::from(spec.udim_cols),
                u32::from(spec.udim_rows),
            ],
            uv_offset_scale,
            uv_rotation,
            _pad: [0; 48],
        }
    }
}

pub(super) struct SvtFeedbackPipelineBundle {
    pub pipeline: etalon::RenderPipeline,
    pub camera_bind: etalon::BindGroup,
    pub model_bind: etalon::BindGroup,
    pub dynamic_uniform_buf: etalon::Buffer,
    pub dynamic_uniform_bind: etalon::BindGroup,
}

pub(super) fn create_feedback_pipeline(
    device: &etalon::Device,
    camera_buf: &etalon::Buffer,
    model_buf: &etalon::Buffer,
    mesh_instance_layout: &etalon::BindGroupLayout,
) -> SvtFeedbackPipelineBundle {
    let uniform_entry = |visibility, size, dynamic| etalon::BindGroupLayoutEntry {
        binding: 0,
        visibility,
        ty: etalon::BindingType::Buffer {
            ty: etalon::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: std::num::NonZeroU64::new(size),
        },
        count: None,
    };
    let camera_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("svt-feedback-camera-layout"),
        entries: &[uniform_entry(etalon::ShaderStages::VERTEX, 128, false)],
    });
    let model_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("svt-feedback-model-layout"),
        entries: &[uniform_entry(etalon::ShaderStages::VERTEX, 64, false)],
    });
    let material_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("svt-feedback-material-dynamic-layout"),
        entries: &[uniform_entry(
            etalon::ShaderStages::VERTEX_FRAGMENT,
            SVT_FEEDBACK_UNIFORM_STRIDE,
            true,
        )],
    });
    let camera_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("svt-feedback-camera-bind"),
        layout: &camera_layout,
        entries: &[etalon::BindGroupEntry {
            binding: 0,
            resource: camera_buf.as_entire_binding(),
        }],
    });
    let model_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("svt-feedback-model-bind"),
        layout: &model_layout,
        entries: &[etalon::BindGroupEntry {
            binding: 0,
            resource: model_buf.as_entire_binding(),
        }],
    });
    let dynamic_uniform_buf = device.create_buffer(&etalon::BufferDescriptor {
        label: Some("svt-feedback-dynamic-uniform-ring"),
        size: SVT_FEEDBACK_UNIFORM_STRIDE * (SVT_MAX_FEEDBACK_DRAWS as u64),
        usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let dynamic_uniform_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("svt-feedback-dynamic-uniform-bind"),
        layout: &material_layout,
        entries: &[etalon::BindGroupEntry {
            binding: 0,
            resource: etalon::BindingResource::Buffer(etalon::BufferBinding {
                buffer: &dynamic_uniform_buf,
                offset: 0,
                size: std::num::NonZeroU64::new(SVT_FEEDBACK_UNIFORM_STRIDE),
            }),
        }],
    });

    let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some("svt-mip-feedback-shader"),
        source: etalon::ShaderSource::Wgsl(etalon_render::shaders::SVT_FEEDBACK_WGSL.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
        label: Some("svt-feedback-pipeline-layout"),
        bind_group_layouts: &[
            Some(&camera_layout),
            Some(&model_layout),
            Some(&material_layout),
            Some(mesh_instance_layout),
        ],
        immediate_size: 0,
    });
    let pos_attrs = [etalon::VertexAttribute {
        offset: 0,
        shader_location: 0,
        format: etalon::VertexFormat::Float32x3,
    }];
    let uv_attrs = [etalon::VertexAttribute {
        offset: 0,
        shader_location: 1,
        format: etalon::VertexFormat::Float32x2,
    }];
    let pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some("svt-mip-feedback-pipeline"),
        layout: Some(&pipeline_layout),
        vertex: etalon::VertexState {
            module: &shader,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[
                Some(etalon::VertexBufferLayout {
                    array_stride: 12,
                    step_mode: etalon::VertexStepMode::Vertex,
                    attributes: &pos_attrs,
                }),
                Some(etalon::VertexBufferLayout {
                    array_stride: 8,
                    step_mode: etalon::VertexStepMode::Vertex,
                    attributes: &uv_attrs,
                }),
            ],
        },
        fragment: Some(etalon::FragmentState {
            module: &shader,
            entry_point: Some("fragment_main"),
            compilation_options: Default::default(),
            targets: &[Some(etalon::ColorTargetState {
                format: etalon::TextureFormat::Rgba16Uint,
                blend: None,
                write_mask: etalon::ColorWrites::ALL,
            })],
        }),
        primitive: etalon::PrimitiveState {
            topology: etalon::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(etalon::DepthStencilState {
            format: etalon::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(etalon::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    SvtFeedbackPipelineBundle {
        pipeline,
        camera_bind,
        model_bind,
        dynamic_uniform_buf,
        dynamic_uniform_bind,
    }
}

pub(super) fn create_feedback_targets(
    device: &etalon::Device,
    width: u32,
    height: u32,
) -> (
    etalon::Texture,
    etalon::TextureView,
    etalon::TextureView,
    etalon::Buffer,
    (u32, u32),
    u32,
) {
    let fb_w = (width / 4).max(16);
    let fb_h = (height / 4).max(16);
    let color = device.create_texture(&etalon::TextureDescriptor {
        label: Some("svt-feedback-rgba16u"),
        size: etalon::Extent3d {
            width: fb_w,
            height: fb_h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format: etalon::TextureFormat::Rgba16Uint,
        usage: etalon::TextureUsages::RENDER_ATTACHMENT | etalon::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let color_view = color.create_view(&Default::default());
    let depth = device.create_texture(&etalon::TextureDescriptor {
        label: Some("svt-feedback-depth"),
        size: etalon::Extent3d {
            width: fb_w,
            height: fb_h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format: etalon::TextureFormat::Depth32Float,
        usage: etalon::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let depth_view = depth.create_view(&Default::default());
    let unpadded = fb_w * 8;
    let bpr = (unpadded + 255) & !255;
    let readback = device.create_buffer(&etalon::BufferDescriptor {
        label: Some("svt-feedback-readback"),
        size: u64::from(bpr) * u64::from(fb_h),
        usage: etalon::BufferUsages::COPY_DST | etalon::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    (color, color_view, depth_view, readback, (fb_w, fb_h), bpr)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn readback_feedback_requests(
    device: &etalon::Device,
    buf: &etalon::Buffer,
    width: u32,
    height: u32,
    row_stride: usize,
) -> Result<Vec<SvtFeedbackRequest>, String> {
    let slice = buf.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(etalon::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = device.poll(etalon::PollType::wait_indefinitely());
    rx.recv()
        .map_err(|_| "svt feedback map channel closed".to_string())?
        .map_err(|e| format!("svt feedback map failed: {e:?}"))?;
    let requests = {
        let mapped = slice
            .get_mapped_range()
            .map_err(|e| format!("svt feedback mapped range failed: {e:?}"))?;
        decode_gpu_feedback_rgba16u(&mapped, width, height, row_stride)
    };
    buf.unmap();
    Ok(requests)
}

#[cfg(target_arch = "wasm32")]
pub(super) fn readback_feedback_requests(
    _device: &etalon::Device,
    _buf: &etalon::Buffer,
    _width: u32,
    _height: u32,
    _row_stride: usize,
) -> Result<Vec<SvtFeedbackRequest>, String> {
    Ok(Vec::new())
}

pub(super) struct FeedbackDrawItem {
    pub uniform: SvtFeedbackUniformGpu,
    pub first_index: u32,
    pub index_count: u32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn submit_feedback_render_pass(
    device: &etalon::Device,
    queue: &etalon::Queue,
    pipeline: &etalon::RenderPipeline,
    camera_bind: &etalon::BindGroup,
    model_bind: &etalon::BindGroup,
    dynamic_uniform_buf: &etalon::Buffer,
    dynamic_uniform_bind: &etalon::BindGroup,
    instances_bind: &etalon::BindGroup,
    instance_count: u32,
    color_tex: &etalon::Texture,
    color_view: &etalon::TextureView,
    depth_view: &etalon::TextureView,
    readback_buf: &etalon::Buffer,
    fb_extent: (u32, u32),
    fb_bpr: u32,
    vertex_buf: &etalon::Buffer,
    uv_buf: &etalon::Buffer,
    index_buf: &etalon::Buffer,
    items: &[FeedbackDrawItem],
) -> u64 {
    let draw_len = items.len().min(SVT_MAX_FEEDBACK_DRAWS);
    if draw_len == 0 || instance_count == 0 {
        return 0;
    }
    // Pre-write all per-draw uniforms once BEFORE recording the render pass (no overwrite races!).
    let mut staged = Vec::with_capacity(draw_len);
    for item in &items[..draw_len] {
        staged.push(item.uniform);
    }
    queue.write_buffer(dynamic_uniform_buf, 0, bytemuck::cast_slice(&staged));

    let mut encoder = device.create_command_encoder(&etalon::CommandEncoderDescriptor {
        label: Some("svt-mip-feedback-encoder"),
    });
    {
        let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
            label: Some("svt-mip-feedback-pass"),
            color_attachments: &[Some(etalon::RenderPassColorAttachment {
                view: color_view,
                depth_slice: None,
                resolve_target: None,
                ops: etalon::Operations {
                    load: etalon::LoadOp::Clear(etalon::Color::TRANSPARENT),
                    store: etalon::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(etalon::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(etalon::Operations {
                    load: etalon::LoadOp::Clear(1.0),
                    store: etalon::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            multiview_mask: None,
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera_bind, &[]);
        pass.set_bind_group(1, model_bind, &[]);
        pass.set_bind_group(3, instances_bind, &[]);
        pass.set_vertex_buffer(0, vertex_buf.slice(..));
        pass.set_vertex_buffer(1, uv_buf.slice(..));
        pass.set_index_buffer(index_buf.slice(..), etalon::IndexFormat::Uint32);
        for (idx, item) in items[..draw_len].iter().enumerate() {
            let dyn_off = (idx as u32) * (SVT_FEEDBACK_UNIFORM_STRIDE as u32);
            pass.set_bind_group(2, dynamic_uniform_bind, &[dyn_off]);
            pass.draw_indexed(
                item.first_index..item.first_index + item.index_count,
                0,
                0..instance_count,
            );
        }
    }
    encoder.copy_texture_to_buffer(
        etalon::TexelCopyTextureInfo {
            texture: color_tex,
            mip_level: 0,
            origin: etalon::Origin3d::ZERO,
            aspect: etalon::TextureAspect::All,
        },
        etalon::TexelCopyBufferInfo {
            buffer: readback_buf,
            layout: etalon::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(fb_bpr),
                rows_per_image: Some(fb_extent.1),
            },
        },
        etalon::Extent3d {
            width: fb_extent.0,
            height: fb_extent.1,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    draw_len as u64
}
