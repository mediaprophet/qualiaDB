// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Canonical temporal GPU producer pipelines and per-pixel reactive mask producer.

pub use etalon_render::temporal_producers::*;

use bytemuck::{Pod, Zeroable};
use core::num::NonZeroU64;
use etalon_render::temporal::TEMPORAL_REACTIVE_WGSL;

/// Output format for the per-pixel reactive mask (`.r` reactivity, `.g` diegetic isolation, `.b` disocclusion).
pub const PER_PIXEL_REACTIVE_FORMAT: etalon::TextureFormat = etalon::TextureFormat::Rgba8Unorm;

/// Surface-class bitmask flags consumed by `temporal_reactive_per_pixel_fs`.
pub const SURFACE_CLASS_WATER: u32 = 1 << 0;
pub const SURFACE_CLASS_ALPHA_CUTOUT_FOLIAGE: u32 = 1 << 1;
pub const SURFACE_CLASS_ANIMATED_EMISSIVE: u32 = 1 << 2;
pub const SURFACE_CLASS_DECAL: u32 = 1 << 3;
pub const SURFACE_CLASS_PARTICLE: u32 = 1 << 4;
pub const SURFACE_CLASS_DIEGETIC_QUAD: u32 = 1 << 5;
pub const SURFACE_CLASS_KNOWN_MASK: u32 = SURFACE_CLASS_WATER
    | SURFACE_CLASS_ALPHA_CUTOUT_FOLIAGE
    | SURFACE_CLASS_ANIMATED_EMISSIVE
    | SURFACE_CLASS_DECAL
    | SURFACE_CLASS_PARTICLE
    | SURFACE_CLASS_DIEGETIC_QUAD;

/// Frozen 64-byte uniform matching `ReactiveExtParams` in `temporal_reactive.wgsl`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct ReactiveExtParamsGpu {
    /// x: water, y: alpha_cutout_foliage, z: animated_emissive, w: decal.
    pub class_weights_a: [f32; 4],
    /// x: particle, y: diegetic_quad, z: luma_delta_scale, w: velocity_boost_scale.
    pub class_weights_b: [f32; 4],
    /// x: vel_grad_px_thresh, y: luma_rel_thresh, z: width, w: height.
    pub thresholds: [f32; 4],
    /// x: has_prev_hdr (0|1), yzw: reserved.
    pub flags: [u32; 4],
}

const _: [(); 64] = [(); core::mem::size_of::<ReactiveExtParamsGpu>()];
const _: [(); 16] = [(); core::mem::align_of::<ReactiveExtParamsGpu>()];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReactiveConfigError {
    NonFiniteWeight,
    WeightOutOfRange,
    InvalidThreshold,
    InvalidViewport,
}

impl ReactiveExtParamsGpu {
    pub fn default_for_viewport(width: u32, height: u32, has_prev_hdr: bool) -> Self {
        Self {
            class_weights_a: [0.72, 0.85, 0.65, 0.55],
            class_weights_b: [0.95, 1.0, 0.90, 0.85],
            thresholds: [1.5, 0.25, width.max(1) as f32, height.max(1) as f32],
            flags: [u32::from(has_prev_hdr), 0, 0, 0],
        }
    }

    pub fn validate(&self) -> Result<(), ReactiveConfigError> {
        let finite = self.class_weights_a.iter().all(|v| v.is_finite())
            && self.class_weights_b.iter().all(|v| v.is_finite())
            && self.thresholds.iter().all(|v| v.is_finite());
        if !finite {
            return Err(ReactiveConfigError::NonFiniteWeight);
        }
        let unit = [
            self.class_weights_a[0], self.class_weights_a[1],
            self.class_weights_a[2], self.class_weights_a[3],
            self.class_weights_b[0], self.class_weights_b[1],
        ];
        if unit.iter().any(|w| !(0.0..=1.0).contains(w))
            || self.class_weights_b[2] < 0.0
            || self.class_weights_b[3] < 0.0
        {
            return Err(ReactiveConfigError::WeightOutOfRange);
        }
        if self.thresholds[0] <= 0.0 || self.thresholds[1] <= 0.0 {
            return Err(ReactiveConfigError::InvalidThreshold);
        }
        if self.thresholds[2] < 1.0 || self.thresholds[3] < 1.0 {
            return Err(ReactiveConfigError::InvalidViewport);
        }
        Ok(())
    }
}

/// CPU input matching one pixel evaluated by `temporal_reactive_per_pixel_fs`.
#[derive(Clone, Copy, Debug)]
pub struct ReactivePixelInput {
    pub base_weight: f32,
    pub class_flags: u32,
    pub center_motion_uv: [f32; 2],
    pub neighbor_motions_uv: [[f32; 2]; 8],
    pub current_hdr_rgb: [f32; 3],
    pub previous_hdr_rgb: Option<[f32; 3]>,
    pub prev_uv_in_bounds: bool,
}

/// Normalized per-pixel reactive mask output (`Rgba8Unorm` channels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReactiveMaskOutput {
    pub reactivity: f32,
    pub diegetic_isolation: f32,
    pub disocclusion_confidence: f32,
}

#[inline]
fn rec709_luma(rgb: [f32; 3]) -> f32 {
    0.2126 * rgb[0].max(0.0) + 0.7152 * rgb[1].max(0.0) + 0.0722 * rgb[2].max(0.0)
}

/// Deterministic CPU reference matching `temporal_reactive_per_pixel_fs` in `temporal_reactive.wgsl`.
pub fn evaluate_reactive_pixel_cpu(
    ext: &ReactiveExtParamsGpu,
    input: &ReactivePixelInput,
) -> ReactiveMaskOutput {
    let dims = [ext.thresholds[2].max(1.0), ext.thresholds[3].max(1.0)];
    let mut reactivity = input.base_weight.clamp(0.0, 1.0);
    let cls = input.class_flags;
    let pairs = [
        (SURFACE_CLASS_WATER, ext.class_weights_a[0]),
        (SURFACE_CLASS_ALPHA_CUTOUT_FOLIAGE, ext.class_weights_a[1]),
        (SURFACE_CLASS_ANIMATED_EMISSIVE, ext.class_weights_a[2]),
        (SURFACE_CLASS_DECAL, ext.class_weights_a[3]),
        (SURFACE_CLASS_PARTICLE, ext.class_weights_b[0]),
    ];
    for (flag, w) in pairs {
        if (cls & flag) != 0 {
            reactivity = reactivity.max(w.clamp(0.0, 1.0));
        }
    }
    let is_diegetic = (cls & SURFACE_CLASS_DIEGETIC_QUAD) != 0;
    let diegetic_isolation = if is_diegetic {
        reactivity = reactivity.max(ext.class_weights_b[1].clamp(0.0, 1.0));
        1.0
    } else {
        0.0
    };

    let mut disocclusion;
    let mv = input.center_motion_uv;
    if mv[0].is_finite() && mv[1].is_finite() {
        let speed_px = ((mv[0] * dims[0]).powi(2) + (mv[1] * dims[1]).powi(2)).sqrt();
        let mut max_grad_px = 0.0f32;
        for nmv in &input.neighbor_motions_uv {
            if nmv[0].is_finite() && nmv[1].is_finite() {
                let (gx, gy) = ((nmv[0] - mv[0]) * dims[0], (nmv[1] - mv[1]) * dims[1]);
                max_grad_px = max_grad_px.max((gx * gx + gy * gy).sqrt());
            }
        }
        let grad_thresh = ext.thresholds[0].max(0.25);
        let grad_term = ((max_grad_px - grad_thresh) / (grad_thresh * 3.0)).clamp(0.0, 1.0);
        let speed_term = (speed_px / (grad_thresh * 8.0)).clamp(0.0, 1.0);
        disocclusion = grad_term.max(speed_term * 0.6).clamp(0.0, 1.0);
        reactivity = reactivity.max((disocclusion * ext.class_weights_b[3].max(0.0)).clamp(0.0, 1.0));
    } else {
        disocclusion = 1.0;
        reactivity = 1.0;
    }

    if ext.flags[0] != 0 {
        if !input.prev_uv_in_bounds {
            disocclusion = 1.0;
            reactivity = 1.0;
        } else if let Some(prev_rgb) = input.previous_hdr_rgb {
            let (l_curr, l_prev) = (rec709_luma(input.current_hdr_rgb), rec709_luma(prev_rgb));
            if l_curr.is_finite() && l_prev.is_finite() {
                let rel_delta = (l_curr - l_prev).abs() / l_curr.max(l_prev).max(0.05);
                let luma_thresh = ext.thresholds[1].max(0.01);
                let rej = ((rel_delta - luma_thresh) / (1.0 - luma_thresh).max(0.1)).clamp(0.0, 1.0);
                reactivity = reactivity.max((rej * ext.class_weights_b[2].max(0.0)).clamp(0.0, 1.0));
                disocclusion = disocclusion.max(rej * 0.5);
            } else {
                disocclusion = 1.0;
                reactivity = 1.0;
            }
        }
    }

    ReactiveMaskOutput {
        reactivity: reactivity.clamp(0.0, 1.0),
        diegetic_isolation,
        disocclusion_confidence: disocclusion.clamp(0.0, 1.0),
    }
}

/// GPU producer compiling `temporal_reactive_per_pixel_fs` into an `Rgba8Unorm` reactive mask.
pub struct PerPixelReactiveProducerGpu {
    group1_layout: etalon::BindGroupLayout,
    pipeline: etalon::RenderPipeline,
    base_params_buf: etalon::Buffer,
    ext_params_buf: etalon::Buffer,
    group0_bind: etalon::BindGroup,
    target_texture: etalon::Texture,
    target_view: etalon::TextureView,
    width: u32,
    height: u32,
}

impl PerPixelReactiveProducerGpu {
    pub fn try_new(device: &etalon::Device, width: u32, height: u32) -> Option<Self> {
        let (width, height) = (width.max(1), height.max(1));
        let (target_texture, target_view) = create_rgba_reactive_target(device, width, height);
        let frag = etalon::ShaderStages::FRAGMENT;
        let base_size = NonZeroU64::new(core::mem::size_of::<ReactiveParamsGpu>() as u64)?;
        let ext_size = NonZeroU64::new(core::mem::size_of::<ReactiveExtParamsGpu>() as u64)?;
        let ubo_entry = |binding, size| etalon::BindGroupLayoutEntry {
            binding,
            visibility: frag,
            ty: etalon::BindingType::Buffer {
                ty: etalon::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: Some(size),
            },
            count: None,
        };
        let tex_entry = |binding, sample_type| etalon::BindGroupLayoutEntry {
            binding,
            visibility: frag,
            ty: etalon::BindingType::Texture {
                sample_type,
                view_dimension: etalon::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let nf_float = etalon::TextureSampleType::Float { filterable: false };
        let group0_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("temporal-reactive-per-pixel-g0"),
            entries: &[ubo_entry(0, base_size)],
        });
        let group1_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("temporal-reactive-per-pixel-g1"),
            entries: &[
                tex_entry(0, etalon::TextureSampleType::Uint),
                tex_entry(1, nf_float),
                tex_entry(2, nf_float),
                tex_entry(3, nf_float),
                ubo_entry(4, ext_size),
            ],
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("temporal-reactive-per-pixel-shader"),
            source: etalon::ShaderSource::Wgsl(TEMPORAL_REACTIVE_WGSL.into()),
        });
        let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("temporal-reactive-per-pixel-pl"),
            bind_group_layouts: &[Some(&group0_layout), Some(&group1_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("temporal-reactive-per-pixel-pipe"),
            layout: Some(&pl),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("temporal_reactive_vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("temporal_reactive_per_pixel_fs"),
                targets: &[Some(etalon::ColorTargetState {
                    format: PER_PIXEL_REACTIVE_FORMAT,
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
        let base_params_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("temporal-reactive-per-pixel-base-ubo"),
            size: base_size.get(),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ext_params_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("temporal-reactive-per-pixel-ext-ubo"),
            size: ext_size.get(),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group0_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("temporal-reactive-per-pixel-g0-bind"),
            layout: &group0_layout,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: base_params_buf.as_entire_binding(),
            }],
        });
        Some(Self {
            group1_layout,
            pipeline,
            base_params_buf,
            ext_params_buf,
            group0_bind,
            target_texture,
            target_view,
            width,
            height,
        })
    }

    pub fn resize(&mut self, device: &etalon::Device, width: u32, height: u32) {
        let (w, h) = (width.max(1), height.max(1));
        if self.width == w && self.height == h {
            return;
        }
        let (tex, view) = create_rgba_reactive_target(device, w, h);
        self.target_texture = tex;
        self.target_view = view;
        self.width = w;
        self.height = h;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        base_weights: [f32; 4],
        ext_params: &ReactiveExtParamsGpu,
        surface_class_view: &etalon::TextureView,
        motion_view: &etalon::TextureView,
        current_hdr_view: &etalon::TextureView,
        previous_hdr_view: &etalon::TextureView,
    ) -> Result<(), ReactiveConfigError> {
        ext_params.validate()?;
        queue.write_buffer(&self.base_params_buf, 0, bytemuck::bytes_of(&ReactiveParamsGpu { weights: base_weights }));
        queue.write_buffer(&self.ext_params_buf, 0, bytemuck::bytes_of(ext_params));
        let group1_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("temporal-reactive-per-pixel-g1-bind"),
            layout: &self.group1_layout,
            entries: &[
                etalon::BindGroupEntry { binding: 0, resource: etalon::BindingResource::TextureView(surface_class_view) },
                etalon::BindGroupEntry { binding: 1, resource: etalon::BindingResource::TextureView(motion_view) },
                etalon::BindGroupEntry { binding: 2, resource: etalon::BindingResource::TextureView(current_hdr_view) },
                etalon::BindGroupEntry { binding: 3, resource: etalon::BindingResource::TextureView(previous_hdr_view) },
                etalon::BindGroupEntry { binding: 4, resource: self.ext_params_buf.as_entire_binding() },
            ],
        });
        let mut rpass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
            label: Some("temporal-reactive-per-pixel-pass"),
            color_attachments: &[Some(etalon::RenderPassColorAttachment {
                view: &self.target_view,
                depth_slice: None,
                resolve_target: None,
                ops: etalon::Operations { load: etalon::LoadOp::Clear(etalon::Color::TRANSPARENT), store: etalon::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            multiview_mask: None,
            timestamp_writes: None,
        });
        rpass.set_pipeline(&self.pipeline);
        rpass.set_bind_group(0, &self.group0_bind, &[]);
        rpass.set_bind_group(1, &group1_bind, &[]);
        rpass.draw(0..3, 0..1);
        Ok(())
    }

    pub fn reactive_view(&self) -> &etalon::TextureView { &self.target_view }
    pub fn extent(&self) -> (u32, u32) { (self.width, self.height) }
}

fn create_rgba_reactive_target(
    device: &etalon::Device,
    width: u32,
    height: u32,
) -> (etalon::Texture, etalon::TextureView) {
    let tex = device.create_texture(&etalon::TextureDescriptor {
        label: Some("temporal-reactive-mask-rgba8"),
        size: etalon::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format: PER_PIXEL_REACTIVE_FORMAT,
        usage: etalon::TextureUsages::RENDER_ATTACHMENT | etalon::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = tex.create_view(&etalon::TextureViewDescriptor::default());
    (tex, view)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_input() -> ReactivePixelInput {
        ReactivePixelInput {
            base_weight: 0.05,
            class_flags: 0,
            center_motion_uv: [0.0, 0.0],
            neighbor_motions_uv: [[0.0, 0.0]; 8],
            current_hdr_rgb: [0.2, 0.2, 0.2],
            previous_hdr_rgb: Some([0.2, 0.2, 0.2]),
            prev_uv_in_bounds: true,
        }
    }

    #[test]
    fn surface_classes_exceed_opaque_baseline_and_diegetic_isolates() {
        let ext = ReactiveExtParamsGpu::default_for_viewport(1280, 720, true);
        assert!(ext.validate().is_ok());
        let opaque = evaluate_reactive_pixel_cpu(&ext, &base_input());
        assert!((opaque.reactivity - 0.05).abs() < 1e-6);
        assert_eq!(opaque.diegetic_isolation, 0.0);

        for flag in [
            SURFACE_CLASS_WATER, SURFACE_CLASS_ALPHA_CUTOUT_FOLIAGE,
            SURFACE_CLASS_ANIMATED_EMISSIVE, SURFACE_CLASS_DECAL,
            SURFACE_CLASS_PARTICLE, SURFACE_CLASS_DIEGETIC_QUAD,
        ] {
            let mut inp = base_input();
            inp.class_flags = flag;
            let out = evaluate_reactive_pixel_cpu(&ext, &inp);
            assert!(out.reactivity > opaque.reactivity, "flag {flag} must exceed opaque");
            assert!((0.0..=1.0).contains(&out.reactivity));
            assert_eq!(out.diegetic_isolation, if flag == SURFACE_CLASS_DIEGETIC_QUAD { 1.0 } else { 0.0 });
        }
    }

    #[test]
    fn velocity_gradient_and_luma_delta_trigger_rejection() {
        let ext = ReactiveExtParamsGpu::default_for_viewport(1000, 1000, true);
        let mut vel = base_input();
        vel.neighbor_motions_uv[0] = [0.008, 0.0];
        let out_vel = evaluate_reactive_pixel_cpu(&ext, &vel);
        assert!(out_vel.disocclusion_confidence > 0.5 && out_vel.reactivity > 0.4);

        let mut luma = base_input();
        luma.current_hdr_rgb = [1.0, 1.0, 1.0];
        luma.previous_hdr_rgb = Some([0.05, 0.05, 0.05]);
        let out_luma = evaluate_reactive_pixel_cpu(&ext, &luma);
        assert!(out_luma.reactivity > 0.7 && out_luma.disocclusion_confidence > 0.3);

        let mut oob = base_input();
        oob.prev_uv_in_bounds = false;
        let out_oob = evaluate_reactive_pixel_cpu(&ext, &oob);
        assert_eq!((out_oob.reactivity, out_oob.disocclusion_confidence), (1.0, 1.0));
    }

    #[test]
    fn config_validation_fails_closed() {
        let mut bad = ReactiveExtParamsGpu::default_for_viewport(640, 480, true);
        bad.class_weights_a[0] = 1.5;
        assert_eq!(bad.validate(), Err(ReactiveConfigError::WeightOutOfRange));
        bad = ReactiveExtParamsGpu::default_for_viewport(640, 480, true);
        bad.thresholds[0] = f32::NAN;
        assert_eq!(bad.validate(), Err(ReactiveConfigError::NonFiniteWeight));
    }

    #[cfg(any(feature = "wgsl-forge", feature = "webgl2"))]
    #[test]
    fn temporal_reactive_wgsl_validates_with_prism_and_abi() {
        let module = prism::front::wgsl::parse_str(TEMPORAL_REACTIVE_WGSL).expect("WGSL parse");
        prism::valid::Validator::new(
            prism::valid::ValidationFlags::all(),
            prism::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("WGSL validation");
        let saw_ext = module.types.iter().any(|(_, ty)| {
            ty.name.as_deref() == Some("ReactiveExtParams")
                && matches!(ty.inner, prism::TypeInner::Struct { span, .. } if span as usize == core::mem::size_of::<ReactiveExtParamsGpu>())
        });
        assert!(saw_ext);
    }
}
