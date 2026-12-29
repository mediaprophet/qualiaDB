// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WP-SOTA-16 / R1-B: Fullscreen GPU Froxel Volumetric Fog Composite Pass (`froxel_composite.wgsl`).
//! Enforces Reverse-Z-aware sky depth rejection (`REQ-RENDER-04`) and 2x2 depth-aware joint
//! bilateral upsampling to prevent fog silhouette halos.

use bytemuck::{Pod, Zeroable};
use etalon::util::DeviceExt;
use etalon_render::FROXEL_COMPOSITE_WGSL;

pub(crate) const COMPOSITE_FLAG_REVERSE_Z: u32 = 1 << 0;
pub(crate) const COMPOSITE_FLAG_BILATERAL_ENABLED: u32 = 1 << 1;

/// 32-byte GPU uniform matching `FroxelCompositeParams` at `@group(0) @binding(5)`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct FroxelCompositeParams {
    /// `[depth_sigma_m, sky_depth_epsilon, relative_depth_sigma, weight_epsilon]`.
    pub depth_params: [f32; 4],
    /// `[flags, filter_radius_px, reserved, reserved]`.
    pub flags_and_filter: [u32; 4],
}

const _: [(); 32] = [(); std::mem::size_of::<FroxelCompositeParams>()];
const _: [(); 16] = [(); std::mem::align_of::<FroxelCompositeParams>()];

impl Default for FroxelCompositeParams {
    fn default() -> Self {
        Self {
            depth_params: [2.0, 1.0e-5, 0.05, 1.0e-4],
            flags_and_filter: [COMPOSITE_FLAG_REVERSE_Z | COMPOSITE_FLAG_BILATERAL_ENABLED, 1, 0, 0],
        }
    }
}

impl FroxelCompositeParams {
    #[inline]
    pub(crate) fn with_depth_convention(reverse_z: bool, bilateral_enabled: bool) -> Self {
        let mut flags = 0u32;
        if reverse_z {
            flags |= COMPOSITE_FLAG_REVERSE_Z;
        }
        if bilateral_enabled {
            flags |= COMPOSITE_FLAG_BILATERAL_ENABLED;
        }
        Self {
            depth_params: [2.0, 1.0e-5, 0.05, 1.0e-4],
            flags_and_filter: [flags, 1, 0, 0],
        }
    }

    #[inline]
    pub(crate) const fn is_reverse_z(self) -> bool {
        (self.flags_and_filter[0] & COMPOSITE_FLAG_REVERSE_Z) != 0
    }

    #[inline]
    pub(crate) const fn is_bilateral_enabled(self) -> bool {
        (self.flags_and_filter[0] & COMPOSITE_FLAG_BILATERAL_ENABLED) != 0
    }
}

/// CPU mirror of `froxel_is_sky_depth` / `bilateral_is_sky`.
#[inline]
pub(crate) fn is_sky_depth(raw_depth: f32, reverse_z: bool, sky_eps: f32) -> bool {
    let eps = sky_eps.clamp(1.0e-6, 0.01);
    if reverse_z {
        raw_depth <= eps
    } else {
        raw_depth >= 1.0 - eps
    }
}

/// CPU mirror of Gaussian depth-aware bilateral edge-stopping weight.
#[inline]
pub(crate) fn bilateral_depth_weight(
    center_dist_m: f32,
    tap_dist_m: f32,
    abs_sigma_m: f32,
    rel_sigma: f32,
) -> f32 {
    let sigma = abs_sigma_m.max(1.0e-4) + center_dist_m.max(0.0) * rel_sigma.max(0.0);
    let diff = (tap_dist_m - center_dist_m).abs() / sigma;
    (-0.5 * diff * diff).exp()
}

/// CPU reference 2x2 Reverse-Z-safe joint bilateral upsampler matching `froxel_composite.wgsl`
/// and `bilateral_upsample.wgsl`, including sky-tap rejection and silhouette fallback.
#[allow(dead_code)]
pub(crate) fn bilateral_upsample_2x2_cpu(
    center_raw_depth: f32,
    center_dist_m: f32,
    taps: [([f32; 4], f32, f32, f32); 4], // (rgba, raw_depth, dist_m, spatial_weight)
    params: FroxelCompositeParams,
) -> [f32; 4] {
    let rev_z = params.is_reverse_z();
    let sky_eps = params.depth_params[1];
    if is_sky_depth(center_raw_depth, rev_z, sky_eps) {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let w_eps = params.depth_params[3].max(1.0e-6);
    let mut accum = [0.0f32; 4];
    let mut w_sum = 0.0f32;
    let mut best_diff = f32::INFINITY;
    let mut best_rgba = [0.0, 0.0, 0.0, 1.0];
    let mut any_valid = false;
    for (rgba, tap_raw, tap_dist, w_spatial) in taps {
        if is_sky_depth(tap_raw, rev_z, sky_eps) {
            continue;
        }
        let dz = (tap_dist - center_dist_m).abs();
        if !any_valid || dz < best_diff {
            best_diff = dz;
            best_rgba = rgba;
            any_valid = true;
        }
        let wd = bilateral_depth_weight(
            center_dist_m,
            tap_dist,
            params.depth_params[0],
            params.depth_params[2],
        );
        let w = w_spatial.max(1.0e-4) * wd;
        for c in 0..4 {
            accum[c] += rgba[c] * w;
        }
        w_sum += w;
    }
    if w_sum > w_eps {
        [accum[0] / w_sum, accum[1] / w_sum, accum[2] / w_sum, accum[3] / w_sum]
    } else if any_valid {
        best_rgba
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

pub(crate) struct FroxelCompositeGpu {
    layout: etalon::BindGroupLayout,
    hdr_pipeline: Option<etalon::RenderPipeline>,
    sdr_pipeline: etalon::RenderPipeline,
    depth_sampler: etalon::Sampler,
    params: FroxelCompositeParams,
    params_buf: etalon::Buffer,
}

impl FroxelCompositeGpu {
    pub(crate) fn new(
        device: &etalon::Device,
        sdr_format: etalon::TextureFormat,
        hdr_format: Option<etalon::TextureFormat>,
    ) -> Self {
        let fs = etalon::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-froxel-composite-layout"),
            entries: &[
                etalon::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: fs,
                    ty: etalon::BindingType::Buffer {
                        ty: etalon::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: fs,
                    ty: etalon::BindingType::Texture {
                        sample_type: etalon::TextureSampleType::Float { filterable: true },
                        view_dimension: etalon::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: fs,
                    ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: fs,
                    ty: etalon::BindingType::Texture {
                        sample_type: etalon::TextureSampleType::Depth,
                        view_dimension: etalon::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: fs,
                    ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::NonFiltering),
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: fs,
                    ty: etalon::BindingType::Buffer {
                        ty: etalon::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(
                            std::mem::size_of::<FroxelCompositeParams>() as u64,
                        ),
                    },
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-froxel-composite-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-froxel-composite-shader"),
            source: etalon::ShaderSource::Wgsl(FROXEL_COMPOSITE_WGSL.into()),
        });
        let blend = etalon::BlendState {
            color: etalon::BlendComponent {
                src_factor: etalon::BlendFactor::One,
                dst_factor: etalon::BlendFactor::SrcAlpha,
                operation: etalon::BlendOperation::Add,
            },
            alpha: etalon::BlendComponent {
                src_factor: etalon::BlendFactor::Zero,
                dst_factor: etalon::BlendFactor::One,
                operation: etalon::BlendOperation::Add,
            },
        };
        let make_pipe = |format: etalon::TextureFormat| {
            device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
                label: Some("portal-froxel-composite-pipeline"),
                layout: Some(&pl),
                vertex: etalon::VertexState {
                    module: &shader,
                    entry_point: Some("vs_froxel_composite"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(etalon::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_froxel_composite"),
                    compilation_options: Default::default(),
                    targets: &[Some(etalon::ColorTargetState {
                        format,
                        blend: Some(blend),
                        write_mask: etalon::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let sdr_pipeline = make_pipe(sdr_format);
        let hdr_pipeline = hdr_format.map(make_pipe);
        let depth_sampler = device.create_sampler(&etalon::SamplerDescriptor {
            label: Some("portal-froxel-depth-sampler"),
            address_mode_u: etalon::AddressMode::ClampToEdge,
            address_mode_v: etalon::AddressMode::ClampToEdge,
            mag_filter: etalon::FilterMode::Nearest,
            min_filter: etalon::FilterMode::Nearest,
            mipmap_filter: etalon::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let params = FroxelCompositeParams::default();
        let params_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-froxel-composite-params"),
            contents: bytemuck::bytes_of(&params),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        Self {
            layout,
            hdr_pipeline,
            sdr_pipeline,
            depth_sampler,
            params,
            params_buf,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn set_params(&mut self, queue: &etalon::Queue, params: FroxelCompositeParams) {
        self.params = params;
        queue.write_buffer(&self.params_buf, 0, bytemuck::bytes_of(&self.params));
    }

    #[allow(dead_code)]
    pub(crate) fn set_reverse_z(&mut self, queue: &etalon::Queue, reverse_z: bool) {
        if reverse_z {
            self.params.flags_and_filter[0] |= COMPOSITE_FLAG_REVERSE_Z;
        } else {
            self.params.flags_and_filter[0] &= !COMPOSITE_FLAG_REVERSE_Z;
        }
        queue.write_buffer(&self.params_buf, 0, bytemuck::bytes_of(&self.params));
    }

    #[allow(dead_code)]
    pub(crate) fn params(&self) -> FroxelCompositeParams {
        self.params
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record(
        &self,
        device: &etalon::Device,
        encoder: &mut etalon::CommandEncoder,
        uniform_buf: &etalon::Buffer,
        froxel_sampled_view: &etalon::TextureView,
        froxel_sampler: &etalon::Sampler,
        scene_depth_view: &etalon::TextureView,
        target_view: &etalon::TextureView,
        use_hdr_target: bool,
    ) -> u64 {
        let pipeline = if use_hdr_target {
            match self.hdr_pipeline.as_ref() {
                Some(p) => p,
                None => return 0,
            }
        } else {
            &self.sdr_pipeline
        };
        let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-froxel-composite-bg"),
            layout: &self.layout,
            entries: &[
                etalon::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() },
                etalon::BindGroupEntry {
                    binding: 1,
                    resource: etalon::BindingResource::TextureView(froxel_sampled_view),
                },
                etalon::BindGroupEntry {
                    binding: 2,
                    resource: etalon::BindingResource::Sampler(froxel_sampler),
                },
                etalon::BindGroupEntry {
                    binding: 3,
                    resource: etalon::BindingResource::TextureView(scene_depth_view),
                },
                etalon::BindGroupEntry {
                    binding: 4,
                    resource: etalon::BindingResource::Sampler(&self.depth_sampler),
                },
                etalon::BindGroupEntry { binding: 5, resource: self.params_buf.as_entire_binding() },
            ],
        });
        let mut rpass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
            label: Some("portal-froxel-volumetric-composite"),
            color_attachments: &[Some(etalon::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: etalon::Operations { load: etalon::LoadOp::Load, store: etalon::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rpass.set_pipeline(pipeline);
        rpass.set_bind_group(0, &bg, &[]);
        rpass.draw(0..3, 0..1);
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_z_and_standard_z_sky_depth_tests_match_req_render_04() {
        let p_rev = FroxelCompositeParams::default();
        assert!(p_rev.is_reverse_z());
        assert!(p_rev.is_bilateral_enabled());
        assert!(is_sky_depth(0.0, true, 1.0e-5));
        assert!(is_sky_depth(5.0e-6, true, 1.0e-5));
        assert!(!is_sky_depth(0.99999, true, 1.0e-5));
        assert!(!is_sky_depth(1.0, true, 1.0e-5));

        let p_std = FroxelCompositeParams::with_depth_convention(false, true);
        assert!(!p_std.is_reverse_z());
        assert!(is_sky_depth(1.0, false, 1.0e-5));
        assert!(is_sky_depth(0.999995, false, 1.0e-5));
        assert!(!is_sky_depth(0.0, false, 1.0e-5));
    }

    #[test]
    fn bilateral_edge_stopping_suppresses_background_and_sky_halos() {
        let params = FroxelCompositeParams::default();
        let w_same = bilateral_depth_weight(10.0, 10.2, 2.0, 0.05);
        let w_edge = bilateral_depth_weight(10.0, 120.0, 2.0, 0.05);
        assert!(w_same > 0.99);
        assert!(w_edge < 1.0e-6, "silhouette jump must kill bleed, got {w_edge}");

        // Foreground pixel at 5m surrounded by 1 sky tap, 2 far background taps, 1 matching tap.
        let out = bilateral_upsample_2x2_cpu(
            0.05,
            5.0,
            [
                ([1.0, 0.0, 0.0, 0.2], 0.0, 1000.0, 0.25),   // sky -> rejected
                ([0.0, 1.0, 0.0, 0.3], 0.002, 200.0, 0.25),  // far bg -> suppressed
                ([0.0, 0.0, 1.0, 0.4], 0.002, 180.0, 0.25),  // far bg -> suppressed
                ([0.2, 0.4, 0.6, 0.9], 0.049, 5.1, 0.25),    // matching fg -> kept
            ],
            params,
        );
        assert!((out[0] - 0.2).abs() < 1e-4 && (out[3] - 0.9).abs() < 1e-4, "out={out:?}");

        // Graceful fallback when ALL non-sky taps diverge sharply from center depth.
        let fb = bilateral_upsample_2x2_cpu(
            0.2,
            2.0,
            [
                ([0.9, 0.9, 0.9, 0.1], 0.001, 500.0, 0.25),
                ([0.3, 0.5, 0.7, 0.8], 0.02, 25.0, 0.25), // closest depth wins fallback
                ([0.8, 0.1, 0.1, 0.2], 0.001, 300.0, 0.25),
                ([0.0, 0.0, 0.0, 1.0], 0.0, 9999.0, 0.25),
            ],
            params,
        );
        assert_eq!(fb, [0.3, 0.5, 0.7, 0.8]);
    }
}
