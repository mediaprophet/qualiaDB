// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! 256-bin compute Auto-Exposure histogram runtime for `PostOpticsRuntimeGpu`.

use etalon::util::DeviceExt;
use etalon_render::{
    AutoExposureSummaryGpu, AutoExposureUniform, AUTO_EXPOSURE_HISTOGRAM_WGSL,
};

pub(super) struct AutoExposureRuntimeGpu {
    layout: Option<etalon::BindGroupLayout>,
    build_pipe: Option<etalon::ComputePipeline>,
    reduce_pipe: Option<etalon::ComputePipeline>,
    uniform_buf: etalon::Buffer,
    hist_buf: etalon::Buffer,
    pub(super) summary_buf: etalon::Buffer,
    pub(super) uniform: AutoExposureUniform,
    pub(super) enabled: bool,
}

impl AutoExposureRuntimeGpu {
    pub(super) fn new(device: &etalon::Device) -> Self {
        let compute_ok = device.limits().max_compute_workgroups_per_dimension > 0
            && device.limits().max_storage_buffers_per_shader_stage >= 2;
        let uniform = AutoExposureUniform::default();
        let uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-ae-uniform"),
            contents: bytemuck::bytes_of(&uniform),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let hist_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-ae-histogram-256"),
            size: 256 * 4,
            usage: if compute_ok {
                etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST
            } else {
                etalon::BufferUsages::COPY_DST
            },
            mapped_at_creation: false,
        });
        let summary_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-ae-summary-16b"),
            contents: bytemuck::bytes_of(&AutoExposureSummaryGpu::default()),
            usage: if compute_ok {
                etalon::BufferUsages::STORAGE
                    | etalon::BufferUsages::COPY_DST
                    | etalon::BufferUsages::COPY_SRC
            } else {
                etalon::BufferUsages::COPY_DST | etalon::BufferUsages::COPY_SRC
            },
        });
        Self {
            layout: None,
            build_pipe: None,
            reduce_pipe: None,
            uniform_buf,
            hist_buf,
            summary_buf,
            uniform,
            enabled: false,
        }
    }

    pub(super) fn ensure_pipelines(&mut self, device: &etalon::Device) {
        if self.build_pipe.is_some()
            || device.limits().max_compute_workgroups_per_dimension == 0
            || device.limits().max_storage_buffers_per_shader_stage < 2
        {
            return;
        }
        let cs = etalon::ShaderStages::COMPUTE;
        let ssbo = |binding| etalon::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: etalon::BindingType::Buffer {
                ty: etalon::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-ae-layout"),
            entries: &[
                etalon::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: cs,
                    ty: etalon::BindingType::Buffer {
                        ty: etalon::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: cs,
                    ty: etalon::BindingType::Texture {
                        sample_type: etalon::TextureSampleType::Float { filterable: false },
                        view_dimension: etalon::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                ssbo(2),
                ssbo(3),
            ],
        });
        let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-ae-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let sh = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-ae-shader"),
            source: etalon::ShaderSource::Wgsl(AUTO_EXPOSURE_HISTOGRAM_WGSL.into()),
        });
        let mk = |label, entry| {
            device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                module: &sh,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        self.build_pipe = Some(mk("portal-ae-build", "cs_build_histogram"));
        self.reduce_pipe = Some(mk("portal-ae-reduce", "cs_reduce_exposure"));
        self.layout = Some(layout);
    }

    pub(super) fn record(
        &self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        hdr_view: &etalon::TextureView,
        width: u32,
        height: u32,
    ) -> u64 {
        if !self.enabled {
            return 0;
        }
        let (Some(layout), Some(bp), Some(rp)) = (
            self.layout.as_ref(),
            self.build_pipe.as_ref(),
            self.reduce_pipe.as_ref(),
        ) else {
            return 0;
        };
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&self.uniform));
        let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-ae-bind"),
            layout,
            entries: &[
                etalon::BindGroupEntry { binding: 0, resource: self.uniform_buf.as_entire_binding() },
                etalon::BindGroupEntry { binding: 1, resource: etalon::BindingResource::TextureView(hdr_view) },
                etalon::BindGroupEntry { binding: 2, resource: self.hist_buf.as_entire_binding() },
                etalon::BindGroupEntry { binding: 3, resource: self.summary_buf.as_entire_binding() },
            ],
        });
        let wx = width.div_ceil(16).max(1);
        let wy = height.div_ceil(16).max(1);
        {
            let mut cpass = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                label: Some("portal-auto-exposure-histogram"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(bp);
            cpass.set_bind_group(0, &bg, &[]);
            cpass.dispatch_workgroups(wx, wy, 1);
            cpass.set_pipeline(rp);
            cpass.set_bind_group(0, &bg, &[]);
            cpass.dispatch_workgroups(1, 1, 1);
        }
        u64::from(wx) * u64::from(wy) + 1
    }
}
