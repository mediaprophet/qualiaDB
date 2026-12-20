//! Pipeline and bind-group-layout builders for `GiReflectionsGpu` (`WP-SOTA-15`).

use crate::render::skeletal::GpuSkinMorphVertex;
use etalon_render::shaders::{GI_GBUF_WGSL, HZB_DEPTH_WGSL, RT_BVH_GI_WGSL, SSR_HIZ_WGSL};

pub(super) fn build_gbuf_pipeline(
    device: &etalon::Device,
    frame_layout: &etalon::BindGroupLayout,
    model_layout: &etalon::BindGroupLayout,
    material_layout: &etalon::BindGroupLayout,
    instance_layout: &etalon::BindGroupLayout,
) -> etalon::RenderPipeline {
    let module = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some("portal-gi-gbuf-shader"),
        source: etalon::ShaderSource::Wgsl(GI_GBUF_WGSL.into()),
    });
    let layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
        label: Some("portal-gi-gbuf-pl"),
        bind_group_layouts: &[
            Some(frame_layout),
            Some(model_layout),
            Some(material_layout),
            Some(instance_layout),
        ],
        immediate_size: 0,
    });
    let pos_attr = [etalon::VertexAttribute {
        format: etalon::VertexFormat::Float32x3,
        offset: 0,
        shader_location: 0,
    }];
    let norm_attr = [etalon::VertexAttribute {
        format: etalon::VertexFormat::Float32x3,
        offset: 0,
        shader_location: 1,
    }];
    let uv_attr = [etalon::VertexAttribute {
        format: etalon::VertexFormat::Float32x2,
        offset: 0,
        shader_location: 2,
    }];
    let buffers = [
        Some(etalon::VertexBufferLayout {
            array_stride: 12,
            step_mode: etalon::VertexStepMode::Vertex,
            attributes: &pos_attr,
        }),
        Some(etalon::VertexBufferLayout {
            array_stride: 12,
            step_mode: etalon::VertexStepMode::Vertex,
            attributes: &norm_attr,
        }),
        Some(etalon::VertexBufferLayout {
            array_stride: 8,
            step_mode: etalon::VertexStepMode::Vertex,
            attributes: &uv_attr,
        }),
        Some(etalon::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuSkinMorphVertex>() as u64,
            step_mode: etalon::VertexStepMode::Vertex,
            attributes: &GpuSkinMorphVertex::ATTRS_FULL,
        }),
    ];
    device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some("portal-gi-gbuf-pipeline"),
        layout: Some(&layout),
        vertex: etalon::VertexState {
            module: &module,
            entry_point: Some("vertex_main"),
            buffers: &buffers,
            compilation_options: Default::default(),
        },
        fragment: Some(etalon::FragmentState {
            module: &module,
            entry_point: Some("fragment_main"),
            targets: &[Some(etalon::ColorTargetState {
                format: etalon::TextureFormat::Rgba16Float,
                blend: None,
                write_mask: etalon::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: etalon::PrimitiveState::default(),
        depth_stencil: Some(etalon::DepthStencilState {
            format: etalon::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(etalon::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn build_hzb_pipelines(
    device: &etalon::Device,
) -> (
    etalon::BindGroupLayout,
    etalon::ComputePipeline,
    etalon::BindGroupLayout,
    etalon::ComputePipeline,
) {
    let cs = etalon::ShaderStages::COMPUTE;
    let module = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some("portal-hzb-depth-shader"),
        source: etalon::ShaderSource::Wgsl(HZB_DEPTH_WGSL.into()),
    });
    let copy_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-hzb-copy-layout"),
        entries: &[
            etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: cs,
                ty: etalon::BindingType::Texture {
                    sample_type: etalon::TextureSampleType::Depth,
                    view_dimension: etalon::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            storage_tex_entry(1, cs, etalon::TextureFormat::R32Float),
        ],
    });
    let copy_pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
        label: Some("portal-hzb-copy-pl"),
        bind_group_layouts: &[Some(&copy_layout)],
        immediate_size: 0,
    });
    let copy_pipe = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
        label: Some("portal-hzb-copy-pipeline"),
        layout: Some(&copy_pl),
        module: &module,
        entry_point: Some("cs_hzb_copy"),
        compilation_options: Default::default(),
        cache: None,
    });
    let down_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-hzb-down-layout"),
        entries: &[
            storage_tex_entry(1, cs, etalon::TextureFormat::R32Float),
            tex_entry(2, cs, etalon::TextureViewDimension::D2, false),
        ],
    });
    let down_pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
        label: Some("portal-hzb-down-pl"),
        bind_group_layouts: &[Some(&down_layout)],
        immediate_size: 0,
    });
    let down_pipe = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
        label: Some("portal-hzb-down-pipeline"),
        layout: Some(&down_pl),
        module: &module,
        entry_point: Some("cs_hzb_downsample"),
        compilation_options: Default::default(),
        cache: None,
    });
    (copy_layout, copy_pipe, down_layout, down_pipe)
}

pub(super) fn build_ssr_pipeline(
    device: &etalon::Device,
) -> (etalon::BindGroupLayout, etalon::ComputePipeline) {
    let cs = etalon::ShaderStages::COMPUTE;
    let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-ssr-hiz-layout"),
        entries: &[
            buf_entry(0, cs, etalon::BufferBindingType::Uniform),
            tex_entry(1, cs, etalon::TextureViewDimension::D2, true),
            tex_entry(2, cs, etalon::TextureViewDimension::D2, false),
            tex_entry(3, cs, etalon::TextureViewDimension::D2, false),
            tex_entry(4, cs, etalon::TextureViewDimension::Cube, true),
            tex_entry(5, cs, etalon::TextureViewDimension::D2, true),
            etalon::BindGroupLayoutEntry {
                binding: 6,
                visibility: cs,
                ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                count: None,
            },
            storage_tex_entry(7, cs, etalon::TextureFormat::Rgba16Float),
        ],
    });
    let module = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some("portal-ssr-hiz-shader"),
        source: etalon::ShaderSource::Wgsl(SSR_HIZ_WGSL.into()),
    });
    let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
        label: Some("portal-ssr-hiz-pl"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipe = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
        label: Some("portal-ssr-hiz-pipeline"),
        layout: Some(&pl),
        module: &module,
        entry_point: Some("cs_ssr_hiz"),
        compilation_options: Default::default(),
        cache: None,
    });
    (layout, pipe)
}

pub(super) fn build_rt_bvh_pipeline(
    device: &etalon::Device,
) -> (etalon::BindGroupLayout, etalon::ComputePipeline) {
    let cs = etalon::ShaderStages::COMPUTE;
    let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-rt-bvh-gi-layout"),
        entries: &[
            buf_entry(0, cs, etalon::BufferBindingType::Uniform),
            tex_entry(1, cs, etalon::TextureViewDimension::D2, false),
            tex_entry(2, cs, etalon::TextureViewDimension::D2, false),
            tex_entry(3, cs, etalon::TextureViewDimension::D2, false),
            buf_entry(
                4,
                cs,
                etalon::BufferBindingType::Storage { read_only: true },
            ),
            buf_entry(
                5,
                cs,
                etalon::BufferBindingType::Storage { read_only: true },
            ),
            tex_entry(6, cs, etalon::TextureViewDimension::Cube, true),
            etalon::BindGroupLayoutEntry {
                binding: 7,
                visibility: cs,
                ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                count: None,
            },
            buf_entry(8, cs, etalon::BufferBindingType::Uniform),
            buf_entry(
                9,
                cs,
                etalon::BufferBindingType::Storage { read_only: false },
            ),
            storage_tex_entry(10, cs, etalon::TextureFormat::Rgba16Float),
        ],
    });
    let module = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some("portal-rt-bvh-gi-shader"),
        source: etalon::ShaderSource::Wgsl(RT_BVH_GI_WGSL.into()),
    });
    let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
        label: Some("portal-rt-bvh-gi-pl"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipe = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
        label: Some("portal-rt-bvh-gi-pipeline"),
        layout: Some(&pl),
        module: &module,
        entry_point: Some("cs_rt_bvh_gi"),
        compilation_options: Default::default(),
        cache: None,
    });
    (layout, pipe)
}

fn buf_entry(
    binding: u32,
    visibility: etalon::ShaderStages,
    ty: etalon::BufferBindingType,
) -> etalon::BindGroupLayoutEntry {
    etalon::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: etalon::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn tex_entry(
    binding: u32,
    visibility: etalon::ShaderStages,
    view_dimension: etalon::TextureViewDimension,
    filterable: bool,
) -> etalon::BindGroupLayoutEntry {
    etalon::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: etalon::BindingType::Texture {
            sample_type: etalon::TextureSampleType::Float { filterable },
            view_dimension,
            multisampled: false,
        },
        count: None,
    }
}

fn storage_tex_entry(
    binding: u32,
    visibility: etalon::ShaderStages,
    format: etalon::TextureFormat,
) -> etalon::BindGroupLayoutEntry {
    etalon::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: etalon::BindingType::StorageTexture {
            access: etalon::StorageTextureAccess::WriteOnly,
            format,
            view_dimension: etalon::TextureViewDimension::D2,
        },
        count: None,
    }
}

const MAX_HZB_MIPS: u32 = 8;

pub(super) struct GiScreenTargets {
    pub width: u32,
    pub height: u32,
    _gbuf_tex: etalon::Texture,
    pub gbuf_view: etalon::TextureView,
    _hzb_tex: etalon::Texture,
    pub hzb_full_view: etalon::TextureView,
    pub hzb_mip_views: Vec<etalon::TextureView>,
    pub scene_copy_tex: etalon::Texture,
    pub scene_copy_view: etalon::TextureView,
    pub hdr_out_tex: etalon::Texture,
    pub hdr_out_view: etalon::TextureView,
}

impl GiScreenTargets {
    pub(super) fn new(device: &etalon::Device, width: u32, height: u32) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        let mip_count = (w.max(h).ilog2() + 1).min(MAX_HZB_MIPS);
        let gbuf_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-gi-gbuf"),
            size: etalon::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::Rgba16Float,
            usage: etalon::TextureUsages::RENDER_ATTACHMENT
                | etalon::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let gbuf_view = gbuf_tex.create_view(&etalon::TextureViewDescriptor::default());

        let hzb_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-gi-hzb-pyramid"),
            size: etalon::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::R32Float,
            usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
        });
        let hzb_full_view = hzb_tex.create_view(&etalon::TextureViewDescriptor::default());
        let mut hzb_mip_views = Vec::with_capacity(mip_count as usize);
        for mip in 0..mip_count {
            hzb_mip_views.push(hzb_tex.create_view(&etalon::TextureViewDescriptor {
                base_mip_level: mip,
                mip_level_count: Some(1),
                ..Default::default()
            }));
        }

        let scene_copy_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-gi-scene-color-copy"),
            size: etalon::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::Rgba16Float,
            usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let scene_copy_view = scene_copy_tex.create_view(&etalon::TextureViewDescriptor::default());

        let hdr_out_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-gi-hdr-out"),
            size: etalon::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::Rgba16Float,
            usage: etalon::TextureUsages::STORAGE_BINDING | etalon::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let hdr_out_view = hdr_out_tex.create_view(&etalon::TextureViewDescriptor::default());

        Self {
            width: w,
            height: h,
            _gbuf_tex: gbuf_tex,
            gbuf_view,
            _hzb_tex: hzb_tex,
            hzb_full_view,
            hzb_mip_views,
            scene_copy_tex,
            scene_copy_view,
            hdr_out_tex,
            hdr_out_view,
        }
    }
}

pub(super) fn invert_mat4(m: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut a = [[0.0f64; 8]; 4];
    for r in 0..4 {
        for c in 0..4 {
            a[r][c] = f64::from(m[c][r]);
        }
        a[r][r + 4] = 1.0;
    }
    for col in 0..4 {
        let mut piv = col;
        for r in (col + 1)..4 {
            if a[r][col].abs() > a[piv][col].abs() {
                piv = r;
            }
        }
        if a[piv][col].abs() < 1e-12 {
            return [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ];
        }
        a.swap(col, piv);
        let d = a[col][col];
        for j in 0..8 {
            a[col][j] /= d;
        }
        for r in 0..4 {
            if r != col {
                let f = a[r][col];
                for j in 0..8 {
                    a[r][j] -= f * a[col][j];
                }
            }
        }
    }
    let mut out = [[0.0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            out[c][r] = a[r][c + 4] as f32;
        }
    }
    out
}
