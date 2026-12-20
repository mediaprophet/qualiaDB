//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! Pipeline and bind-group layout constructors for the dedicated `refraction_glass.wgsl` pass.

use super::refraction_glass::RefractiveGlassVertex;
use etalon_render::REFRACTION_GLASS_WGSL;

pub(super) struct RefractionGlassPipelines {
    pub cam_layout: etalon::BindGroupLayout,
    pub mat_layout: etalon::BindGroupLayout,
    pub model_layout: etalon::BindGroupLayout,
    pub pipeline_hdr: Option<etalon::RenderPipeline>,
    pub pipeline_sdr: etalon::RenderPipeline,
}

pub(super) fn build_refraction_glass_pipelines(
    device: &etalon::Device,
    sdr_format: etalon::TextureFormat,
    hdr_format: Option<etalon::TextureFormat>,
) -> RefractionGlassPipelines {
    let vf = etalon::ShaderStages::VERTEX_FRAGMENT;
    let frag = etalon::ShaderStages::FRAGMENT;
    let ubo = |binding, vis| etalon::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: etalon::BindingType::Buffer {
            ty: etalon::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let tex = |binding, filterable| etalon::BindGroupLayoutEntry {
        binding,
        visibility: frag,
        ty: etalon::BindingType::Texture {
            sample_type: etalon::TextureSampleType::Float { filterable },
            view_dimension: etalon::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let samp = |binding| etalon::BindGroupLayoutEntry {
        binding,
        visibility: frag,
        ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
        count: None,
    };
    let cam_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-refraction-cam-layout"),
        entries: &[ubo(0, vf)],
    });
    let mat_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-refraction-mat-layout"),
        entries: &[
            ubo(0, frag),
            tex(1, true),
            tex(2, false),
            tex(3, true),
            tex(4, true),
            samp(5),
            samp(6),
        ],
    });
    let model_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-refraction-model-layout"),
        entries: &[ubo(0, etalon::ShaderStages::VERTEX)],
    });
    let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some("portal-refraction-glass-shader"),
        source: etalon::ShaderSource::Wgsl(REFRACTION_GLASS_WGSL.into()),
    });
    let build_pipe = |fmt: etalon::TextureFormat| {
        let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-refraction-glass-pl"),
            bind_group_layouts: &[Some(&cam_layout), Some(&mat_layout), Some(&model_layout)],
            immediate_size: 0,
        });
        device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("portal-refraction-glass-pipeline"),
            layout: Some(&pl),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("vertex_main"),
                compilation_options: Default::default(),
                buffers: &[Some(etalon::VertexBufferLayout {
                    array_stride: std::mem::size_of::<RefractiveGlassVertex>() as u64,
                    step_mode: etalon::VertexStepMode::Vertex,
                    attributes: &[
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
                            format: etalon::VertexFormat::Float32x4,
                            offset: 24,
                            shader_location: 2,
                        },
                        etalon::VertexAttribute {
                            format: etalon::VertexFormat::Float32x2,
                            offset: 40,
                            shader_location: 3,
                        },
                    ],
                })],
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("fragment_main"),
                compilation_options: Default::default(),
                targets: &[Some(etalon::ColorTargetState {
                    format: fmt,
                    blend: None,
                    write_mask: etalon::ColorWrites::ALL,
                })],
            }),
            primitive: etalon::PrimitiveState {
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
        })
    };
    let pipeline_sdr = build_pipe(sdr_format);
    let pipeline_hdr = hdr_format.map(build_pipe);
    RefractionGlassPipelines {
        cam_layout,
        mat_layout,
        model_layout,
        pipeline_hdr,
        pipeline_sdr,
    }
}
