// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Dedicated `4×` MSAA + `alpha_to_coverage_enabled: true` foliage overlay pass (`SHD-09`).
//!
//! Seeds `4×` MSAA depth from single-sample `scene_depth` so opaque geometry occludes foliage
//! accurately, renders `OpacityMode::Mask` foliage draws with `count = 4` + alpha-to-coverage
//! resolving into a single-sample premultiplied buffer, then composites color and resolves
//! min-depth back into the authoritative single-sample `scene_target` + `scene_depth`.

const MSAA_DEPTH_SEED_WGSL: &str = r#"
@group(0) @binding(0) var src_depth: texture_depth_2d;

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vid << 1u) & 2u);
    let y = f32(vid & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @builtin(frag_depth) f32 {
    let dims = vec2<i32>(textureDimensions(src_depth, 0));
    let px = clamp(vec2<i32>(pos.xy), vec2<i32>(0), max(dims - vec2<i32>(1), vec2<i32>(0)));
    return textureLoad(src_depth, px, 0);
}
"#;

const MSAA_FOLIAGE_COMPOSITE_WGSL: &str = r#"
override REVERSE_Z: f32 = 0.0;
@group(0) @binding(0) var resolved_color: texture_2d<f32>;
@group(0) @binding(1) var msaa_depth: texture_depth_multisampled_2d;

struct FragOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vid << 1u) & 2u);
    let y = f32(vid & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> FragOut {
    let dims = vec2<i32>(textureDimensions(resolved_color, 0));
    let px = clamp(vec2<i32>(pos.xy), vec2<i32>(0), max(dims - vec2<i32>(1), vec2<i32>(0)));
    let col = textureLoad(resolved_color, px, 0);
    if (col.a <= 0.001) {
        discard;
    }
    let d0 = textureLoad(msaa_depth, px, 0);
    let d1 = textureLoad(msaa_depth, px, 1);
    let d2 = textureLoad(msaa_depth, px, 2);
    let d3 = textureLoad(msaa_depth, px, 3);
    let d_min = min(min(d0, d1), min(d2, d3));
    let d_max = max(max(d0, d1), max(d2, d3));
    return FragOut(col, select(d_min, d_max, REVERSE_Z > 0.5));
}
"#;

pub(in crate::render::gpu) struct MsaaFoliageOverlay {
    width: u32,
    height: u32,
    color_format: etalon::TextureFormat,
    _msaa_color_tex: etalon::Texture,
    msaa_color_view: etalon::TextureView,
    _resolved_color_tex: etalon::Texture,
    resolved_color_view: etalon::TextureView,
    _msaa_depth_tex: etalon::Texture,
    msaa_depth_view: etalon::TextureView,
    depth_seed_bgl: etalon::BindGroupLayout,
    depth_seed_pipeline: etalon::RenderPipeline,
    composite_pipeline: etalon::RenderPipeline,
    composite_pipeline_rev_z: etalon::RenderPipeline,
    composite_bind: etalon::BindGroup,
}

impl MsaaFoliageOverlay {
    pub(in crate::render::gpu) fn new(
        device: &etalon::Device,
        width: u32,
        height: u32,
        color_format: etalon::TextureFormat,
    ) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        let extent = etalon::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let msaa_color_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-msaa4-foliage-color"),
            size: extent,
            mip_level_count: 1,
            sample_count: 4,
            dimension: etalon::TextureDimension::D2,
            format: color_format,
            usage: etalon::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let msaa_color_view = msaa_color_tex.create_view(&Default::default());
        let resolved_color_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-msaa4-foliage-resolved"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: color_format,
            usage: etalon::TextureUsages::RENDER_ATTACHMENT
                | etalon::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let resolved_color_view = resolved_color_tex.create_view(&Default::default());
        let msaa_depth_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-msaa4-foliage-depth"),
            size: extent,
            mip_level_count: 1,
            sample_count: 4,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::Depth32Float,
            usage: etalon::TextureUsages::RENDER_ATTACHMENT
                | etalon::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let msaa_depth_view = msaa_depth_tex.create_view(&Default::default());

        let depth_seed_bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-msaa4-depth-seed-bgl"),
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
        let depth_seed_pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-msaa4-depth-seed-pl"),
            bind_group_layouts: &[Some(&depth_seed_bgl)],
            immediate_size: 0,
        });
        let seed_sh = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-msaa4-depth-seed-wgsl"),
            source: etalon::ShaderSource::Wgsl(MSAA_DEPTH_SEED_WGSL.into()),
        });
        let depth_seed_pipeline =
            device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
                label: Some("portal-msaa4-depth-seed-pipe"),
                layout: Some(&depth_seed_pl),
                vertex: etalon::VertexState {
                    module: &seed_sh,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(etalon::FragmentState {
                    module: &seed_sh,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[],
                }),
                primitive: etalon::PrimitiveState::default(),
                depth_stencil: Some(etalon::DepthStencilState {
                    format: etalon::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(etalon::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: etalon::MultisampleState {
                    count: 4,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            });

        let composite_bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-msaa4-composite-bgl"),
            entries: &[
                etalon::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: etalon::ShaderStages::FRAGMENT,
                    ty: etalon::BindingType::Texture {
                        sample_type: etalon::TextureSampleType::Float { filterable: false },
                        view_dimension: etalon::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: etalon::ShaderStages::FRAGMENT,
                    ty: etalon::BindingType::Texture {
                        sample_type: etalon::TextureSampleType::Depth,
                        view_dimension: etalon::TextureViewDimension::D2,
                        multisampled: true,
                    },
                    count: None,
                },
            ],
        });
        let composite_pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-msaa4-composite-pl"),
            bind_group_layouts: &[Some(&composite_bgl)],
            immediate_size: 0,
        });
        let comp_sh = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-msaa4-composite-wgsl"),
            source: etalon::ShaderSource::Wgsl(MSAA_FOLIAGE_COMPOSITE_WGSL.into()),
        });
        let make_composite = |label: &str, rev_z: bool| {
            let constants = [("REVERSE_Z", if rev_z { 1.0 } else { 0.0 })];
            device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&composite_pl),
                vertex: etalon::VertexState {
                    module: &comp_sh,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(etalon::FragmentState {
                    module: &comp_sh,
                    entry_point: Some("fs_main"),
                    compilation_options: etalon::PipelineCompilationOptions {
                        constants: &constants,
                        ..Default::default()
                    },
                    targets: &[Some(etalon::ColorTargetState {
                        format: color_format,
                        blend: Some(etalon::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: etalon::ColorWrites::ALL,
                    })],
                }),
                primitive: etalon::PrimitiveState::default(),
                depth_stencil: Some(etalon::DepthStencilState {
                    format: etalon::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(if rev_z {
                        etalon::CompareFunction::GreaterEqual
                    } else {
                        etalon::CompareFunction::LessEqual
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: etalon::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let composite_pipeline = make_composite("portal-msaa4-composite-pipe", false);
        let composite_pipeline_rev_z = make_composite("portal-msaa4-composite-pipe-rev-z", true);
        let composite_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-msaa4-composite-bind"),
            layout: &composite_bgl,
            entries: &[
                etalon::BindGroupEntry { binding: 0, resource: etalon::BindingResource::TextureView(&resolved_color_view) },
                etalon::BindGroupEntry { binding: 1, resource: etalon::BindingResource::TextureView(&msaa_depth_view) },
            ],
        });

        Self {
            width: w,
            height: h,
            color_format,
            _msaa_color_tex: msaa_color_tex,
            msaa_color_view,
            _resolved_color_tex: resolved_color_tex,
            resolved_color_view,
            _msaa_depth_tex: msaa_depth_tex,
            msaa_depth_view,
            depth_seed_bgl,
            depth_seed_pipeline,
            composite_pipeline,
            composite_pipeline_rev_z,
            composite_bind,
        }
    }

    pub(in crate::render::gpu) fn matches(
        &self,
        width: u32,
        height: u32,
        color_format: etalon::TextureFormat,
    ) -> bool {
        self.width == width.max(1)
            && self.height == height.max(1)
            && self.color_format == color_format
    }

    pub(in crate::render::gpu) fn seed_msaa_depth(
        &self,
        device: &etalon::Device,
        encoder: &mut etalon::CommandEncoder,
        scene_depth_view: &etalon::TextureView,
        reverse_z: bool,
    ) {
        let seed_bg = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-msaa4-depth-seed-bg"),
            layout: &self.depth_seed_bgl,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: etalon::BindingResource::TextureView(scene_depth_view),
            }],
        });
        let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
            label: Some("portal-msaa4-foliage-depth-seed"),
            color_attachments: &[],
            depth_stencil_attachment: Some(etalon::RenderPassDepthStencilAttachment {
                view: &self.msaa_depth_view,
                depth_ops: Some(etalon::Operations {
                    load: etalon::LoadOp::Clear(if reverse_z { 0.0 } else { 1.0 }),
                    store: etalon::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            multiview_mask: None,
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.depth_seed_pipeline);
        pass.set_bind_group(0, &seed_bg, &[]);
        pass.draw(0..3, 0..1);
    }

    pub(in crate::render::gpu) fn msaa_color_view(&self) -> &etalon::TextureView {
        &self.msaa_color_view
    }

    pub(in crate::render::gpu) fn resolved_color_view(&self) -> &etalon::TextureView {
        &self.resolved_color_view
    }

    pub(in crate::render::gpu) fn msaa_depth_view(&self) -> &etalon::TextureView {
        &self.msaa_depth_view
    }

    pub(in crate::render::gpu) fn record_composite<'a>(
        &'a self,
        encoder: &mut etalon::CommandEncoder,
        target_view: &etalon::TextureView,
        scene_depth_view: &etalon::TextureView,
        reverse_z: bool,
    ) {
        let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
            label: Some("portal-msaa4-foliage-composite"),
            color_attachments: &[Some(etalon::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: etalon::Operations {
                    load: etalon::LoadOp::Load,
                    store: etalon::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(etalon::RenderPassDepthStencilAttachment {
                view: scene_depth_view,
                depth_ops: Some(etalon::Operations {
                    load: etalon::LoadOp::Load,
                    store: etalon::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            multiview_mask: None,
            timestamp_writes: None,
        });
        pass.set_pipeline(if reverse_z {
            &self.composite_pipeline_rev_z
        } else {
            &self.composite_pipeline
        });
        pass.set_bind_group(0, &self.composite_bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl super::super::PortalGpu {
    /// Records the dedicated `4×` MSAA + `alpha_to_coverage_enabled: true` pass for all
    /// `OpacityMode::Mask` foliage draws, then composites color and resolved depth onto `target_view`.
    pub(super) fn record_msaa_foliage_mask_pass(
        &self,
        encoder: &mut etalon::CommandEncoder,
        target_view: &etalon::TextureView,
        hdr: bool,
        trace_counts: &mut super::verification::FramePassCounts,
    ) {
        let mesh_pipe = if hdr {
            match self.mesh_pipeline_hdr.as_ref() {
                Some(p) => p,
                None => return,
            }
        } else {
            &self.mesh_pipeline
        };
        let (Some(overlay), Some(mesh)) = (self.msaa_foliage_overlay.as_ref(), self.mesh.as_ref())
        else {
            return;
        };
        let rev_z = self.camera_ext.reverse_z_infinite;
        overlay.seed_msaa_depth(&self.device, encoder, self.scene_depth.view(), rev_z);
        {
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some(if hdr {
                    "portal-hdr-msaa4-foliage-mask"
                } else {
                    "portal-sdr-msaa4-foliage-mask"
                }),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: overlay.msaa_color_view(),
                    depth_slice: None,
                    resolve_target: Some(overlay.resolved_color_view()),
                    ops: etalon::Operations {
                        load: etalon::LoadOp::Clear(etalon::Color::TRANSPARENT),
                        store: etalon::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(etalon::RenderPassDepthStencilAttachment {
                    view: overlay.msaa_depth_view(),
                    depth_ops: Some(etalon::Operations {
                        load: etalon::LoadOp::Load,
                        store: etalon::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: None,
            });
            let mut active_key: Option<(bool, bool)> = None;
            pass.set_bind_group(0, &self.mesh_frame_bind, &[]);
            pass.set_bind_group(1, &self.mesh_model_bind, &[]);
            pass.set_bind_group(3, self.visible_mesh_instances.bind_group(), &[]);
            pass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
            pass.set_vertex_buffer(1, mesh.color_buf.slice(..));
            pass.set_vertex_buffer(2, mesh.normal_buf.slice(..));
            pass.set_vertex_buffer(3, mesh.tangent_buf.slice(..));
            pass.set_vertex_buffer(4, mesh.uv_buf.slice(..));
            pass.set_vertex_buffer(5, mesh.skin_morph_buf.slice(..));
            pass.set_index_buffer(mesh.index_buf.slice(..), etalon::IndexFormat::Uint32);
            for draw in &mesh.material_gpu.draws {
                if draw.opacity_mode != crate::container_10d::OpacityMode::Mask {
                    continue;
                }
                let key = (draw.missing_material_maps, draw.double_sided);
                if active_key != Some(key) {
                    pass.set_pipeline(mesh_pipe.select_mask_msaa4_a2c_depth(key.0, key.1, rev_z));
                    active_key = Some(key);
                }
                pass.set_bind_group(
                    2,
                    &mesh.material_gpu.material_bind_groups[draw.material_index],
                    &[draw.material_offset],
                );
                for (indices, instances) in super::super::instance_groups::draw_ranges(
                    &self.mesh_instance_groups,
                    draw.first_index,
                    draw.index_count,
                    self.visible_mesh_instances.count(),
                    true,
                ) {
                    pass.draw_indexed(indices, 0, instances);
                    trace_counts.mesh_opaque_draws =
                        trace_counts.mesh_opaque_draws.saturating_add(1);
                }
            }
        }
        overlay.record_composite(encoder, target_view, self.scene_depth.view(), rev_z);
    }
}

#[cfg(all(test, any(feature = "wgsl-forge", feature = "webgl2")))]
mod tests {
    use super::{MSAA_DEPTH_SEED_WGSL, MSAA_FOLIAGE_COMPOSITE_WGSL};

    #[test]
    fn msaa_foliage_shaders_pass_prism_validation() {
        for (label, src) in [
            ("MSAA_DEPTH_SEED_WGSL", MSAA_DEPTH_SEED_WGSL),
            ("MSAA_FOLIAGE_COMPOSITE_WGSL", MSAA_FOLIAGE_COMPOSITE_WGSL),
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
