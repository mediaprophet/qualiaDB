//! Compute pipeline, bind-group, and warmup-schedule helpers for `DdgiRuntimeGpu` (`WP-SOTA-15`).

use etalon_render::lighting::{DdgiGridConfig, DdgiTraceParamsGpu, DdgiVolumeUniform};
use etalon_render::shaders::{DDGI_BLEND_WGSL, DDGI_TRACE_WGSL};

/// 8 rotated 128-ray Fibonacci hemisphere passes (1,024 rays/probe) on native warmup so flat walls
/// converge glass-smooth with zero angular variance blotching. On `wasm32`, run 1 pass per frame
/// to converge progressively without stalling single-threaded browser frame budgets.
#[cfg(not(target_arch = "wasm32"))]
pub(super) const DDGI_WARMUP_ITERS: usize = 8;
#[cfg(target_arch = "wasm32")]
pub(super) const DDGI_WARMUP_ITERS: usize = 1;

pub(super) fn build_trace_pipeline(
    device: &etalon::Device,
) -> (etalon::BindGroupLayout, etalon::ComputePipeline) {
    let cs = etalon::ShaderStages::COMPUTE;
    let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-ddgi-trace-layout"),
        entries: &[
            buf_entry(0, cs, etalon::BufferBindingType::Uniform),
            buf_entry(1, cs, etalon::BufferBindingType::Uniform),
            buf_entry(
                2,
                cs,
                etalon::BufferBindingType::Storage { read_only: true },
            ),
            buf_entry(
                3,
                cs,
                etalon::BufferBindingType::Storage { read_only: true },
            ),
            tex_entry(4, cs, etalon::TextureViewDimension::D2, true),
            tex_entry(5, cs, etalon::TextureViewDimension::Cube, true),
            etalon::BindGroupLayoutEntry {
                binding: 6,
                visibility: cs,
                ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                count: None,
            },
            buf_entry(7, cs, etalon::BufferBindingType::Uniform),
            buf_entry(
                8,
                cs,
                etalon::BufferBindingType::Storage { read_only: false },
            ),
        ],
    });
    let module = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some("portal-ddgi-trace-shader"),
        source: etalon::ShaderSource::Wgsl(DDGI_TRACE_WGSL.into()),
    });
    let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
        label: Some("portal-ddgi-trace-pl"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipe = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
        label: Some("portal-ddgi-trace-pipeline"),
        layout: Some(&pl),
        module: &module,
        entry_point: Some("cs_ddgi_trace"),
        compilation_options: Default::default(),
        cache: None,
    });
    (layout, pipe)
}

pub(super) fn build_blend_pipelines(
    device: &etalon::Device,
) -> (
    etalon::BindGroupLayout,
    etalon::ComputePipeline,
    etalon::ComputePipeline,
) {
    let cs = etalon::ShaderStages::COMPUTE;
    let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-ddgi-blend-layout"),
        entries: &[
            buf_entry(0, cs, etalon::BufferBindingType::Uniform),
            buf_entry(1, cs, etalon::BufferBindingType::Uniform),
            buf_entry(
                2,
                cs,
                etalon::BufferBindingType::Storage { read_only: true },
            ),
            tex_entry(3, cs, etalon::TextureViewDimension::D2, true),
            etalon::BindGroupLayoutEntry {
                binding: 4,
                visibility: cs,
                ty: etalon::BindingType::StorageTexture {
                    access: etalon::StorageTextureAccess::WriteOnly,
                    format: etalon::TextureFormat::Rgba16Float,
                    view_dimension: etalon::TextureViewDimension::D2,
                },
                count: None,
            },
        ],
    });
    let module = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some("portal-ddgi-blend-shader"),
        source: etalon::ShaderSource::Wgsl(DDGI_BLEND_WGSL.into()),
    });
    let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
        label: Some("portal-ddgi-blend-pl"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let irr = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
        label: Some("portal-ddgi-blend-irradiance"),
        layout: Some(&pl),
        module: &module,
        entry_point: Some("cs_blend_irradiance"),
        compilation_options: Default::default(),
        cache: None,
    });
    let vis = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
        label: Some("portal-ddgi-blend-visibility"),
        layout: Some(&pl),
        module: &module,
        entry_point: Some("cs_blend_visibility"),
        compilation_options: Default::default(),
        cache: None,
    });
    (layout, irr, vis)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn create_ddgi_trace_bg(
    device: &etalon::Device,
    layout: &etalon::BindGroupLayout,
    ddgi_volume_buf: &etalon::Buffer,
    trace_params_buf: &etalon::Buffer,
    bvh_nodes_buf: &etalon::Buffer,
    bvh_tris_buf: &etalon::Buffer,
    prev_view: &etalon::TextureView,
    ibl_irradiance_view: &etalon::TextureView,
    ibl_sampler: &etalon::Sampler,
    scene_lights_buf: &etalon::Buffer,
    ray_results_buf: &etalon::Buffer,
) -> etalon::BindGroup {
    device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("portal-ddgi-trace-bg"),
        layout,
        entries: &[
            etalon::BindGroupEntry {
                binding: 0,
                resource: ddgi_volume_buf.as_entire_binding(),
            },
            etalon::BindGroupEntry {
                binding: 1,
                resource: trace_params_buf.as_entire_binding(),
            },
            etalon::BindGroupEntry {
                binding: 2,
                resource: bvh_nodes_buf.as_entire_binding(),
            },
            etalon::BindGroupEntry {
                binding: 3,
                resource: bvh_tris_buf.as_entire_binding(),
            },
            etalon::BindGroupEntry {
                binding: 4,
                resource: etalon::BindingResource::TextureView(prev_view),
            },
            etalon::BindGroupEntry {
                binding: 5,
                resource: etalon::BindingResource::TextureView(ibl_irradiance_view),
            },
            etalon::BindGroupEntry {
                binding: 6,
                resource: etalon::BindingResource::Sampler(ibl_sampler),
            },
            etalon::BindGroupEntry {
                binding: 7,
                resource: scene_lights_buf.as_entire_binding(),
            },
            etalon::BindGroupEntry {
                binding: 8,
                resource: ray_results_buf.as_entire_binding(),
            },
        ],
    })
}

pub(super) fn create_ddgi_blend_bg(
    device: &etalon::Device,
    layout: &etalon::BindGroupLayout,
    ddgi_volume_buf: &etalon::Buffer,
    trace_params_buf: &etalon::Buffer,
    ray_results_buf: &etalon::Buffer,
    prev_view: &etalon::TextureView,
    out_view: &etalon::TextureView,
) -> etalon::BindGroup {
    device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("portal-ddgi-blend-bg"),
        layout,
        entries: &[
            etalon::BindGroupEntry {
                binding: 0,
                resource: ddgi_volume_buf.as_entire_binding(),
            },
            etalon::BindGroupEntry {
                binding: 1,
                resource: trace_params_buf.as_entire_binding(),
            },
            etalon::BindGroupEntry {
                binding: 2,
                resource: ray_results_buf.as_entire_binding(),
            },
            etalon::BindGroupEntry {
                binding: 3,
                resource: etalon::BindingResource::TextureView(prev_view),
            },
            etalon::BindGroupEntry {
                binding: 4,
                resource: etalon::BindingResource::TextureView(out_view),
            },
        ],
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_ddgi_warmup_uniforms(
    cfg: DdgiGridConfig,
    scene_min: [f32; 3],
    scene_max: [f32; 3],
    frame_index: u32,
    bvh_node_count: u32,
    bvh_tri_count: u32,
    sun_dir: [f32; 3],
    sun_intensity: f32,
    ambient_intensity: f32,
    sky_enabled: bool,
    scene_light_count: u32,
) -> (
    usize,
    [DdgiVolumeUniform; DDGI_WARMUP_ITERS],
    [DdgiTraceParamsGpu; DDGI_WARMUP_ITERS],
) {
    use bytemuck::Zeroable;
    let iters = if frame_index == 0 {
        DDGI_WARMUP_ITERS
    } else {
        1
    };
    let mut vol = [DdgiVolumeUniform::disabled(cfg); DDGI_WARMUP_ITERS];
    let mut tr = [DdgiTraceParamsGpu::zeroed(); DDGI_WARMUP_ITERS];
    for step in 0..iters {
        // Equal-weight cumulative mean (step / (step + 1)) across all 8 warmup rotations.
        let hyst = if frame_index == 0 {
            (step as f32) / ((step + 1) as f32)
        } else {
            0.85
        };
        let prev_valid = u32::from(!(frame_index == 0 && step == 0));
        vol[step] =
            DdgiVolumeUniform::fit_scene_bounds(cfg, scene_min, scene_max, prev_valid, hyst);
        tr[step] = DdgiTraceParamsGpu {
            sun_dir_intensity: [sun_dir[0], sun_dir[1], sun_dir[2], sun_intensity],
            sky_color_enabled: [0.02, 0.025, 0.035, if sky_enabled { 1.0 } else { 0.0 }],
            counts: [
                bvh_node_count,
                bvh_tri_count,
                etalon_render::lighting::DDGI_RAYS_PER_PROBE,
                frame_index.wrapping_add(step as u32),
            ],
            lighting: [0.68, ambient_intensity, scene_light_count as f32, 0.0],
        };
    }
    (iters, vol, tr)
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
