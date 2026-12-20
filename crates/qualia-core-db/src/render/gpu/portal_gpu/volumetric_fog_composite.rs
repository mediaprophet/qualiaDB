//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-16: Fullscreen GPU Froxel Volumetric Fog Composite Pass (`froxel_composite.wgsl`).
//! Samples the integrated 3D `Rgba16Float` froxel volume and hardware-blends
//! `scattered_rgb + scene_rgb * transmittance` onto the active HDR or SDR scene target.

use etalon_render::FROXEL_COMPOSITE_WGSL;

pub(crate) struct FroxelCompositeGpu {
    layout: etalon::BindGroupLayout,
    hdr_pipeline: Option<etalon::RenderPipeline>,
    sdr_pipeline: etalon::RenderPipeline,
    depth_sampler: etalon::Sampler,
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
        Self {
            layout,
            hdr_pipeline,
            sdr_pipeline,
            depth_sampler,
        }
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
                etalon::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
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
            ],
        });
        let mut rpass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
            label: Some("portal-froxel-volumetric-composite"),
            color_attachments: &[Some(etalon::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: etalon::Operations {
                    load: etalon::LoadOp::Load,
                    store: etalon::StoreOp::Store,
                },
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
