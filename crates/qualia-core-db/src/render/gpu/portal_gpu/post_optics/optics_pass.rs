// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Compiled GPU runtime for `etalon_render::POST_OPTICS_WGSL`.
//!
//! Order: `MotionBlur -> DOF -> Bloom -> AutoExposure -> ColorGrade (3D LUT) -> CAS`.
//! Bindings (`@group(0) @binding(0..=6)`):
//!   0: `PostOpticsUniform` (96 B UBO)
//!   1: `hdr_scene` (filterable 2D float)
//!   2: `depth_tex` (non-filterable 2D float, integer `textureLoad`)
//!   3: `velocity_tex` (non-filterable 2D float, integer `textureLoad`)
//!   4: `bloom_tex` (filterable 2D float)
//!   5: `lut_3d` (filterable 3D float; `Rgba16Float` when supported)
//!   6: `linear_clamp_sampler` (filtering sampler)

#[allow(unused_imports)]
pub use super::depth_mode::{linearize_depth_m, with_depth_mode, PostOpticsDepthMode};
use crate::gpu_context::{global_vram_ledger, VramReservation, VramResourceClass};
use core::num::NonZeroU64;
use etalon::util::DeviceExt;
use etalon_render::{PostOpticsUniform, POST_OPTICS_WGSL};

/// Input views for one execution of `PostOpticsPassGpu`.
pub struct PostOpticsInputs<'a> {
    pub hdr_scene: &'a etalon::TextureView,
    pub depth_tex: Option<&'a etalon::TextureView>,
    pub velocity_tex: Option<&'a etalon::TextureView>,
    pub bloom_tex: Option<&'a etalon::TextureView>,
    pub lut_3d: Option<&'a etalon::TextureView>,
}

/// GPU pipeline owner for `etalon_render::POST_OPTICS_WGSL`.
pub struct PostOpticsPassGpu {
    layout: etalon::BindGroupLayout,
    pipeline: etalon::RenderPipeline,
    uniform_buf: etalon::Buffer,
    sampler: etalon::Sampler,
    _far_depth_std_tex: etalon::Texture,
    far_depth_std_view: etalon::TextureView,
    _far_depth_rev_tex: etalon::Texture,
    far_depth_rev_view: etalon::TextureView,
    _far_depth_linear_tex: etalon::Texture,
    far_depth_linear_view: etalon::TextureView,
    _zero_velocity_tex: etalon::Texture,
    zero_velocity_view: etalon::TextureView,
    _zero_bloom_tex: etalon::Texture,
    zero_bloom_view: etalon::TextureView,
    _identity_lut_tex: etalon::Texture,
    identity_lut_view: etalon::TextureView,
    _lut_reservation: VramReservation<'static>,
    target_format: etalon::TextureFormat,
}

impl PostOpticsPassGpu {
    pub fn new(
        device: &etalon::Device,
        queue: &etalon::Queue,
        target_format: etalon::TextureFormat,
    ) -> Result<Self, String> {
        let frag = etalon::ShaderStages::FRAGMENT;
        let ubo_size = NonZeroU64::new(core::mem::size_of::<PostOpticsUniform>() as u64)
            .expect("PostOpticsUniform is non-empty");
        let tex2d = |binding, filterable| etalon::BindGroupLayoutEntry {
            binding,
            visibility: frag,
            ty: etalon::BindingType::Texture {
                sample_type: etalon::TextureSampleType::Float { filterable },
                view_dimension: etalon::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-post-optics-layout"),
            entries: &[
                etalon::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: frag,
                    ty: etalon::BindingType::Buffer {
                        ty: etalon::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: Some(ubo_size),
                    },
                    count: None,
                },
                tex2d(1, true),
                tex2d(2, false),
                tex2d(3, false),
                tex2d(4, true),
                etalon::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: frag,
                    ty: etalon::BindingType::Texture {
                        sample_type: etalon::TextureSampleType::Float { filterable: true },
                        view_dimension: etalon::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: frag,
                    ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-post-optics-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-post-optics-shader"),
            source: etalon::ShaderSource::Wgsl(POST_OPTICS_WGSL.into()),
        });
        let pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("portal-post-optics-pipe"),
            layout: Some(&pl),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("vertex_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("fragment_main"),
                targets: &[Some(etalon::ColorTargetState {
                    format: target_format,
                    blend: None,
                    write_mask: etalon::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: etalon::PrimitiveState {
                topology: etalon::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: etalon::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let default_ubo = PostOpticsUniform::default_for_viewport(1, 1, 3);
        let uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-post-optics-ubo"),
            contents: bytemuck::bytes_of(&default_ubo),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let sampler = device.create_sampler(&etalon::SamplerDescriptor {
            label: Some("portal-post-optics-linear-clamp"),
            address_mode_u: etalon::AddressMode::ClampToEdge,
            address_mode_v: etalon::AddressMode::ClampToEdge,
            address_mode_w: etalon::AddressMode::ClampToEdge,
            mag_filter: etalon::FilterMode::Linear,
            min_filter: etalon::FilterMode::Linear,
            mipmap_filter: etalon::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let (far_depth_std_tex, far_depth_std_view) =
            create_scalar_depth_1x1_r32f(device, queue, "portal-post-optics-far-depth-std", 1.0);
        let (far_depth_rev_tex, far_depth_rev_view) =
            create_scalar_depth_1x1_r32f(device, queue, "portal-post-optics-far-depth-rev", 0.0);
        let (far_depth_linear_tex, far_depth_linear_view) =
            create_scalar_depth_1x1_r32f(device, queue, "portal-post-optics-far-depth-lin", 1.0e6);
        let (zero_velocity_tex, zero_velocity_view) =
            create_zero_1x1_rgba8(device, queue, "portal-post-optics-zero-vel");
        let (zero_bloom_tex, zero_bloom_view) =
            create_zero_1x1_rgba8(device, queue, "portal-post-optics-zero-bloom");
        let (identity_lut_tex, identity_lut_view, lut_reservation) =
            create_identity_lut_3d(device, queue, 8)?;
        Ok(Self {
            layout,
            pipeline,
            uniform_buf,
            sampler,
            _far_depth_std_tex: far_depth_std_tex,
            far_depth_std_view,
            _far_depth_rev_tex: far_depth_rev_tex,
            far_depth_rev_view,
            _far_depth_linear_tex: far_depth_linear_tex,
            far_depth_linear_view,
            _zero_velocity_tex: zero_velocity_tex,
            zero_velocity_view,
            _zero_bloom_tex: zero_bloom_tex,
            zero_bloom_view,
            _identity_lut_tex: identity_lut_tex,
            identity_lut_view,
            _lut_reservation: lut_reservation,
            target_format,
        })
    }

    pub fn target_format(&self) -> etalon::TextureFormat {
        self.target_format
    }

    /// Validates `uniform` and records the `post_optics.wgsl` fullscreen pass.
    pub fn record_post_optics_pass(
        &self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        uniform: &PostOpticsUniform,
        inputs: PostOpticsInputs<'_>,
        target_view: &etalon::TextureView,
    ) -> Result<(), String> {
        uniform
            .validate()
            .map_err(|e| format!("invalid PostOpticsUniform: {e:?}"))?;
        let mode = PostOpticsDepthMode::from_u32(uniform.flags_and_aov[3])
            .ok_or_else(|| format!("invalid post_optics depth_mode {}", uniform.flags_and_aov[3]))?;
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(uniform));
        let default_depth_view = match mode {
            PostOpticsDepthMode::StandardZ => &self.far_depth_std_view,
            PostOpticsDepthMode::ReverseZFinite | PostOpticsDepthMode::ReverseZInfinite => {
                &self.far_depth_rev_view
            }
            PostOpticsDepthMode::AlreadyLinear => &self.far_depth_linear_view,
        };
        let depth_view = inputs.depth_tex.unwrap_or(default_depth_view);
        let vel_view = inputs.velocity_tex.unwrap_or(&self.zero_velocity_view);
        let bloom_view = inputs.bloom_tex.unwrap_or(&self.zero_bloom_view);
        let lut_view = inputs.lut_3d.unwrap_or(&self.identity_lut_view);
        let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-post-optics-bind"),
            layout: &self.layout,
            entries: &[
                etalon::BindGroupEntry { binding: 0, resource: self.uniform_buf.as_entire_binding() },
                etalon::BindGroupEntry { binding: 1, resource: etalon::BindingResource::TextureView(inputs.hdr_scene) },
                etalon::BindGroupEntry { binding: 2, resource: etalon::BindingResource::TextureView(depth_view) },
                etalon::BindGroupEntry { binding: 3, resource: etalon::BindingResource::TextureView(vel_view) },
                etalon::BindGroupEntry { binding: 4, resource: etalon::BindingResource::TextureView(bloom_view) },
                etalon::BindGroupEntry { binding: 5, resource: etalon::BindingResource::TextureView(lut_view) },
                etalon::BindGroupEntry { binding: 6, resource: etalon::BindingResource::Sampler(&self.sampler) },
            ],
        });
        let mut rpass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
            label: Some("portal-post-optics-pass"),
            color_attachments: &[Some(etalon::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: etalon::Operations {
                    load: etalon::LoadOp::Clear(etalon::Color::BLACK),
                    store: etalon::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            multiview_mask: None,
            timestamp_writes: None,
        });
        rpass.set_pipeline(&self.pipeline);
        rpass.set_bind_group(0, &bg, &[]);
        rpass.draw(0..3, 0..1);
        Ok(())
    }
}

fn create_scalar_depth_1x1_r32f(
    device: &etalon::Device,
    queue: &etalon::Queue,
    label: &str,
    value: f32,
) -> (etalon::Texture, etalon::TextureView) {
    let size = etalon::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 };
    let tex = device.create_texture(&etalon::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format: etalon::TextureFormat::R32Float,
        usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        tex.as_image_copy(),
        bytemuck::bytes_of(&value),
        etalon::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
        size,
    );
    let view = tex.create_view(&etalon::TextureViewDescriptor::default());
    (tex, view)
}

fn create_zero_1x1_rgba8(
    device: &etalon::Device,
    queue: &etalon::Queue,
    label: &str,
) -> (etalon::Texture, etalon::TextureView) {
    let size = etalon::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 };
    let tex = device.create_texture(&etalon::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format: etalon::TextureFormat::Rgba8Unorm,
        usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        tex.as_image_copy(),
        &[0u8, 0, 0, 0],
        etalon::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
        size,
    );
    let view = tex.create_view(&etalon::TextureViewDescriptor::default());
    (tex, view)
}

fn create_identity_lut_3d(
    device: &etalon::Device,
    queue: &etalon::Queue,
    dim: u32,
) -> Result<(etalon::Texture, etalon::TextureView, VramReservation<'static>), String> {
    let use_f16 = super::super::super::probe_hdr_format(device);
    let format = if use_f16 {
        etalon::TextureFormat::Rgba16Float
    } else {
        etalon::TextureFormat::Rgba8Unorm
    };
    let bpp = if use_f16 { 8u64 } else { 4u64 };
    let bytes = u64::from(dim)
        .checked_mul(u64::from(dim))
        .and_then(|v| v.checked_mul(u64::from(dim)))
        .and_then(|v| v.checked_mul(bpp))
        .ok_or_else(|| "post-optics identity LUT size overflow".to_string())?;
    let reservation = global_vram_ledger()
        .try_reserve_graphics(VramResourceClass::FrameTarget, bytes)
        .map_err(|e| format!("post-optics identity LUT VRAM admission failed: {e}"))?;
    let denom = dim.saturating_sub(1).max(1) as f32;
    let raw_bytes: Vec<u8> = if use_f16 {
        // Rgba16Float avoids 8-bit Reinhard inverse `g/(1-g)` quantization spikes near 1.0.
        let mut vals = Vec::with_capacity((dim * dim * dim * 4) as usize);
        for b in 0..dim {
            for g in 0..dim {
                for r in 0..dim {
                    vals.push(half::f16::from_f32(r as f32 / denom).to_bits());
                    vals.push(half::f16::from_f32(g as f32 / denom).to_bits());
                    vals.push(half::f16::from_f32(b as f32 / denom).to_bits());
                    vals.push(half::f16::from_f32(1.0).to_bits());
                }
            }
        }
        bytemuck::cast_slice(&vals).to_vec()
    } else {
        let mut data = Vec::with_capacity((dim * dim * dim * 4) as usize);
        for b in 0..dim {
            for g in 0..dim {
                for r in 0..dim {
                    data.push(((r as f32 / denom) * 255.0).round() as u8);
                    data.push(((g as f32 / denom) * 255.0).round() as u8);
                    data.push(((b as f32 / denom) * 255.0).round() as u8);
                    data.push(255u8);
                }
            }
        }
        data
    };
    let size = etalon::Extent3d { width: dim, height: dim, depth_or_array_layers: dim };
    let tex = device.create_texture(&etalon::TextureDescriptor {
        label: Some("portal-post-optics-identity-lut"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: etalon::TextureDimension::D3,
        format,
        usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        tex.as_image_copy(),
        &raw_bytes,
        etalon::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(dim * bpp as u32),
            rows_per_image: Some(dim),
        },
        size,
    );
    let view = tex.create_view(&etalon::TextureViewDescriptor::default());
    Ok((tex, view, reservation))
}
