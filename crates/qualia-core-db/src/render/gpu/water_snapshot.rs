// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Post-opaque color + depth snapshot textures and fullscreen copy helpers for `WaterGpu` (`SHD-03`).
//!
//! Splits frame rendering cleanly into:
//! 1. Opaque + alpha-mask scene pass
//! 2. Copy opaque scene color (`width × height`) + copy authoritative depth into `R32Float`
//! 3. Water pass binding those real textures with `viewport[3] = 1.0` (never `1×1` dummies).

use super::*;

pub(super) const WATER_DEPTH_COPY_WGSL: &str = r#"
@group(0) @binding(0) var src_depth: texture_depth_2d;

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vid << 1u) & 2u);
    let y = f32(vid & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(src_depth, 0));
    let px = clamp(vec2<i32>(pos.xy), vec2<i32>(0), max(dims - vec2<i32>(1), vec2<i32>(0)));
    let d = textureLoad(src_depth, px, 0);
    return vec4<f32>(d, 0.0, 0.0, 1.0);
}
"#;

pub(super) const WATER_COLOR_BLIT_WGSL: &str = r#"
@group(0) @binding(0) var src_color: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vid << 1u) & 2u);
    let y = f32(vid & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(src_color, 0));
    let px = clamp(vec2<i32>(pos.xy), vec2<i32>(0), max(dims - vec2<i32>(1), vec2<i32>(0)));
    return textureLoad(src_color, px, 0);
}
"#;

pub(super) struct WaterSnapshotPipelines {
    depth_copy_bgl: etalon::BindGroupLayout,
    depth_copy_pipeline: etalon::RenderPipeline,
    color_blit_bgl: etalon::BindGroupLayout,
    color_blit_sdr_pipeline: etalon::RenderPipeline,
    color_blit_hdr_pipeline: Option<etalon::RenderPipeline>,
}

impl WaterSnapshotPipelines {
    pub(super) fn new(
        device: &etalon::Device,
        sdr_format: etalon::TextureFormat,
        hdr_supported: bool,
    ) -> Self {
        let depth_copy_bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("qualia-water-depth-copy-bgl"),
            entries: &[etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: etalon::ShaderStages::FRAGMENT,
                ty: etalon::BindingType::Texture {
                    sample_type: etalon::TextureSampleType::Depth,
                    view_dimension: etalon::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let depth_copy_pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("qualia-water-depth-copy-pl"),
            bind_group_layouts: &[Some(&depth_copy_bgl)],
            immediate_size: 0,
        });
        let depth_shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("qualia-water-depth-copy-wgsl"),
            source: etalon::ShaderSource::Wgsl(WATER_DEPTH_COPY_WGSL.into()),
        });
        let depth_copy_pipeline =
            device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
                label: Some("qualia-water-depth-copy-pipeline"),
                layout: Some(&depth_copy_pl),
                vertex: etalon::VertexState {
                    module: &depth_shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(etalon::FragmentState {
                    module: &depth_shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(etalon::ColorTargetState {
                        format: etalon::TextureFormat::R32Float,
                        blend: None,
                        write_mask: etalon::ColorWrites::ALL,
                    })],
                }),
                primitive: etalon::PrimitiveState::default(),
                depth_stencil: None,
                multisample: etalon::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });

        let color_blit_bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("qualia-water-color-blit-bgl"),
            entries: &[etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: etalon::ShaderStages::FRAGMENT,
                ty: etalon::BindingType::Texture {
                    sample_type: etalon::TextureSampleType::Float { filterable: false },
                    view_dimension: etalon::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let color_blit_pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("qualia-water-color-blit-pl"),
            bind_group_layouts: &[Some(&color_blit_bgl)],
            immediate_size: 0,
        });
        let blit_shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("qualia-water-color-blit-wgsl"),
            source: etalon::ShaderSource::Wgsl(WATER_COLOR_BLIT_WGSL.into()),
        });
        let make_blit = |fmt: etalon::TextureFormat, label: &str| {
            device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&color_blit_pl),
                vertex: etalon::VertexState {
                    module: &blit_shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(etalon::FragmentState {
                    module: &blit_shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(etalon::ColorTargetState {
                        format: fmt,
                        blend: None,
                        write_mask: etalon::ColorWrites::ALL,
                    })],
                }),
                primitive: etalon::PrimitiveState::default(),
                depth_stencil: Some(etalon::DepthStencilState {
                    format: etalon::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(etalon::CompareFunction::Always),
                    stencil: etalon::StencilState::default(),
                    bias: etalon::DepthBiasState::default(),
                }),
                multisample: etalon::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let color_blit_sdr_pipeline = make_blit(sdr_format, "qualia-water-color-blit-sdr-pipeline");
        let color_blit_hdr_pipeline = hdr_supported
            .then(|| make_blit(etalon::TextureFormat::Rgba16Float, "qualia-water-color-blit-hdr-pipeline"));

        Self {
            depth_copy_bgl,
            depth_copy_pipeline,
            color_blit_bgl,
            color_blit_sdr_pipeline,
            color_blit_hdr_pipeline,
        }
    }
}

pub(super) struct WaterSceneSnapshot {
    pub(super) color_tex: etalon::Texture,
    pub(super) color_view: etalon::TextureView,
    pub(super) _depth_tex: etalon::Texture,
    pub(super) depth_view: etalon::TextureView,
    pub(super) color_blit_bind: etalon::BindGroup,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) color_format: etalon::TextureFormat,
}

impl WaterGpu {
    pub(super) fn build_uniform_bind(
        &self,
        device: &etalon::Device,
        opaque_color_view: &etalon::TextureView,
        scene_depth_view: &etalon::TextureView,
    ) -> etalon::BindGroup {
        use etalon::BindGroupEntry as E;
        device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("qualia-water-uniform-bind"),
            layout: &self.uniform_layout,
            entries: &[
                E { binding: 0, resource: self.uniform_buf.as_entire_binding() },
                E { binding: 1, resource: self.env_buf.as_entire_binding() },
                E { binding: 2, resource: self.dynamics_buf.as_entire_binding() },
                E { binding: 3, resource: etalon::BindingResource::TextureView(opaque_color_view) },
                E { binding: 4, resource: etalon::BindingResource::TextureView(scene_depth_view) },
                E { binding: 5, resource: etalon::BindingResource::Sampler(&self.refract_sampler) },
            ],
        })
    }

    pub(super) fn ensure_scene_snapshot(
        &mut self,
        device: &etalon::Device,
        width: u32,
        height: u32,
        color_format: etalon::TextureFormat,
    ) -> Option<&WaterSceneSnapshot> {
        let pipes = self.snapshot_pipelines.as_ref()?;
        let w = width.max(1);
        let h = height.max(1);
        let needs_rebuild = !self
            .scene_snapshot
            .as_ref()
            .is_some_and(|s| s.width == w && s.height == h && s.color_format == color_format);
        if needs_rebuild {
            let color_tex = device.create_texture(&etalon::TextureDescriptor {
                label: Some("qualia-water-opaque-scene-copy"),
                size: etalon::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: etalon::TextureDimension::D2,
                format: color_format,
                usage: etalon::TextureUsages::RENDER_ATTACHMENT
                    | etalon::TextureUsages::TEXTURE_BINDING
                    | etalon::TextureUsages::COPY_DST
                    | etalon::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let color_view = color_tex.create_view(&etalon::TextureViewDescriptor::default());
            let depth_tex = device.create_texture(&etalon::TextureDescriptor {
                label: Some("qualia-water-scene-depth-r32f-copy"),
                size: etalon::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: etalon::TextureDimension::D2,
                format: etalon::TextureFormat::R32Float,
                usage: etalon::TextureUsages::RENDER_ATTACHMENT
                    | etalon::TextureUsages::TEXTURE_BINDING
                    | etalon::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let depth_view = depth_tex.create_view(&etalon::TextureViewDescriptor::default());
            let color_blit_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
                label: Some("qualia-water-color-blit-bind"),
                layout: &pipes.color_blit_bgl,
                entries: &[etalon::BindGroupEntry {
                    binding: 0,
                    resource: etalon::BindingResource::TextureView(&color_view),
                }],
            });
            self.uniform_bind = self.build_uniform_bind(device, &color_view, &depth_view);
            self.scene_copy_extent = (w, h);
            self.uniform.viewport[3] = if self.seam_safe_refraction_disabled {
                0.0
            } else {
                1.0
            };
            self.scene_snapshot = Some(WaterSceneSnapshot {
                color_tex,
                color_view,
                _depth_tex: depth_tex,
                depth_view,
                color_blit_bind,
                width: w,
                height: h,
                color_format,
            });
        }
        self.scene_snapshot.as_ref()
    }

    /// Returns a render-attachment view for the opaque pre-water pass when the final SDR target
    /// (e.g. browser swapchain) does not carry `COPY_SRC`.
    pub(in crate::render::gpu) fn opaque_prepass_color_view(
        &mut self,
        device: &etalon::Device,
        width: u32,
        height: u32,
        color_format: etalon::TextureFormat,
    ) -> Option<&etalon::TextureView> {
        self.ensure_scene_snapshot(device, width, height, color_format)
            .map(|s| &s.color_view)
    }

    /// Copies opaque scene color (when `src_opaque_color` is provided) and authoritative scene
    /// depth into the water pass's real refraction/bathymetry snapshot textures, rebinding
    /// `@binding(3)` / `@binding(4)` and setting `viewport[3] = 1.0`.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::render::gpu) fn prepare_scene_snapshot(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        width: u32,
        height: u32,
        color_format: etalon::TextureFormat,
        src_opaque_color: Option<&etalon::Texture>,
        scene_depth_view: &etalon::TextureView,
    ) {
        let w = width.max(1);
        let h = height.max(1);
        if self.ensure_scene_snapshot(device, w, h, color_format).is_none() {
            return;
        }
        let Some(pipes) = self.snapshot_pipelines.as_ref() else {
            return;
        };
        let Some(snap) = self.scene_snapshot.as_ref() else {
            return;
        };
        if let Some(src_color) = src_opaque_color {
            encoder.copy_texture_to_texture(
                etalon::TexelCopyTextureInfo {
                    texture: src_color,
                    mip_level: 0,
                    origin: etalon::Origin3d::ZERO,
                    aspect: etalon::TextureAspect::All,
                },
                etalon::TexelCopyTextureInfo {
                    texture: &snap.color_tex,
                    mip_level: 0,
                    origin: etalon::Origin3d::ZERO,
                    aspect: etalon::TextureAspect::All,
                },
                etalon::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
        let depth_bg = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("qualia-water-depth-copy-bg"),
            layout: &pipes.depth_copy_bgl,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: etalon::BindingResource::TextureView(scene_depth_view),
            }],
        });
        {
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("qualia-water-depth-copy-pass"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: &snap.depth_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: etalon::Operations {
                        load: etalon::LoadOp::Clear(etalon::Color {
                            r: 1.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        }),
                        store: etalon::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipes.depth_copy_pipeline);
            pass.set_bind_group(0, &depth_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        self.uniform.viewport[0] = w as f32;
        self.uniform.viewport[1] = h as f32;
        self.uniform.viewport[3] = if self.seam_safe_refraction_disabled {
            0.0
        } else {
            1.0
        };
        let uniform = self.uniform;
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniform));
    }

    /// Blits the opaque scene snapshot into the target at the start of the post-opaque water
    /// pass (used when the scene target lacks `COPY_SRC`, e.g. SDR swapchain or `OutputChain`).
    pub(in crate::render::gpu) fn record_opaque_color_blit<'a>(
        &'a self,
        pass: &mut etalon::RenderPass<'a>,
        hdr: bool,
    ) {
        if let (Some(snap), Some(pipes)) = (
            self.scene_snapshot.as_ref(),
            self.snapshot_pipelines.as_ref(),
        ) {
            let pipe = if hdr {
                pipes
                    .color_blit_hdr_pipeline
                    .as_ref()
                    .unwrap_or(&pipes.color_blit_sdr_pipeline)
            } else {
                &pipes.color_blit_sdr_pipeline
            };
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &snap.color_blit_bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Attaches explicit real scene color & depth copy views to the water bind group and enables
    /// refraction (`viewport[3] = 1.0`) whenever both dimensions exceed `1×1`.
    #[allow(dead_code)]
    pub(in crate::render::gpu) fn attach_scene_copy_views(
        &mut self,
        device: &etalon::Device,
        color_view: &etalon::TextureView,
        depth_view: &etalon::TextureView,
        extent: (u32, u32),
    ) {
        self.uniform_bind = self.build_uniform_bind(device, color_view, depth_view);
        self.scene_copy_extent = extent;
        self.uniform.viewport[0] = extent.0.max(1) as f32;
        self.uniform.viewport[1] = extent.1.max(1) as f32;
        self.uniform.viewport[3] =
            if !self.seam_safe_refraction_disabled && extent.0 > 1 && extent.1 > 1 {
                1.0
            } else {
                0.0
            };
    }

    /// Returns `true` when non-dummy (`> 1×1`) opaque scene color and depth textures are bound.
    #[inline]
    pub(in crate::render::gpu) fn has_real_scene_copy(&self) -> bool {
        self.scene_copy_extent.0 > 1 && self.scene_copy_extent.1 > 1
    }

    /// Returns the extent `(width, height)` of the currently bound refraction scene textures.
    #[inline]
    #[allow(dead_code)]
    pub(in crate::render::gpu) fn scene_copy_extent(&self) -> (u32, u32) {
        self.scene_copy_extent
    }

    /// Returns the active `viewport[3]` refraction enable flag (`1.0` when live scene copy attached).
    #[inline]
    #[allow(dead_code)]
    pub(in crate::render::gpu) fn refraction_viewport_flag(&self) -> f32 {
        if self.seam_safe_refraction_disabled {
            0.0
        } else {
            self.uniform.viewport[3]
        }
    }
}

#[cfg(all(test, any(feature = "wgsl-forge", feature = "webgl2")))]
mod snapshot_shader_tests {
    use super::{WATER_COLOR_BLIT_WGSL, WATER_DEPTH_COPY_WGSL};

    #[test]
    fn water_snapshot_shaders_pass_prism_validation() {
        for (label, src) in [
            ("WATER_DEPTH_COPY_WGSL", WATER_DEPTH_COPY_WGSL),
            ("WATER_COLOR_BLIT_WGSL", WATER_COLOR_BLIT_WGSL),
        ] {
            let module = prism::front::wgsl::parse_str(src)
                .unwrap_or_else(|e| panic!("{label} parse failed: {e:?}"));
            prism::valid::Validator::new(
                prism::valid::ValidationFlags::all(),
                prism::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{label} validate failed: {e:?}"));
        }
    }
}
