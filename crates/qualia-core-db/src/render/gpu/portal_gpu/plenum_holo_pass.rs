// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Live depth-interleaved (`@builtin(frag_depth)`) `HOLO 0x0306` `M64HoloRecord`
//! raymarch pass executing canonical `PLENUM_HOLO_RAYMARCH_WGSL` on WebGPU.

use etalon::util::DeviceExt;
use std::sync::atomic::{AtomicU64, Ordering};

const RECORD_STRIDE_BYTES: usize = 64;
const MAX_HOLO_SEGMENTS: usize = 64;
const BOX_INDICES: [u16; 36] = [
    0, 1, 2, 0, 2, 3,
    4, 6, 5, 4, 7, 6,
    0, 4, 5, 0, 5, 1,
    3, 2, 6, 3, 6, 7,
    0, 3, 7, 0, 7, 4,
    1, 5, 6, 1, 6, 2,
];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PlenumHoloParamsGpu {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    sun_dir: [f32; 4],
    harmonic_k: u32,
    max_steps: u32,
    segment_count: u32,
    _pad: u32,
}

const _: () = assert!(core::mem::size_of::<PlenumHoloParamsGpu>() == 176);

fn proxy_box_vertices(min_p: [f32; 3], max_p: [f32; 3]) -> [[f32; 3]; 8] {
    [
        [min_p[0], min_p[1], min_p[2]],
        [max_p[0], min_p[1], min_p[2]],
        [max_p[0], max_p[1], min_p[2]],
        [min_p[0], max_p[1], min_p[2]],
        [min_p[0], min_p[1], max_p[2]],
        [max_p[0], min_p[1], max_p[2]],
        [max_p[0], max_p[1], max_p[2]],
        [min_p[0], max_p[1], max_p[2]],
    ]
}

pub(crate) struct PlenumHoloRaymarchGpu {
    params_buf: etalon::Buffer,
    segments_buf: etalon::Buffer,
    bind_group: etalon::BindGroup,
    proxy_vbuf: etalon::Buffer,
    proxy_ibuf: etalon::Buffer,
    segment_count: u32,
    harmonic_k: u32,
    max_steps: u32,
    pipeline_sdr_std: etalon::RenderPipeline,
    pipeline_sdr_rev: etalon::RenderPipeline,
    pipeline_hdr_std: Option<etalon::RenderPipeline>,
    pipeline_hdr_rev: Option<etalon::RenderPipeline>,
    wgsl_hash: u64,
    draws_submitted: AtomicU64,
}

fn build_pipeline(
    device: &etalon::Device,
    layout: &etalon::PipelineLayout,
    shader: &etalon::ShaderModule,
    format: etalon::TextureFormat,
    rev_z: bool,
) -> etalon::RenderPipeline {
    let depth_compare = if rev_z {
        etalon::CompareFunction::GreaterEqual
    } else {
        etalon::CompareFunction::LessEqual
    };
    device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some("portal-plenum-holo-raymarch-pipeline"),
        layout: Some(layout),
        vertex: etalon::VertexState {
            module: shader,
            entry_point: Some("vs_holo_proxy"),
            compilation_options: Default::default(),
            buffers: &[Some(etalon::VertexBufferLayout {
                array_stride: 12,
                step_mode: etalon::VertexStepMode::Vertex,
                attributes: &[etalon::VertexAttribute {
                    format: etalon::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                }],
            })],
        },
        fragment: Some(etalon::FragmentState {
            module: shader,
            entry_point: Some("fs_holo_raymarch"),
            compilation_options: Default::default(),
            targets: &[Some(etalon::ColorTargetState {
                format,
                blend: None,
                write_mask: etalon::ColorWrites::ALL,
            })],
        }),
        primitive: etalon::PrimitiveState {
            topology: etalon::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(etalon::DepthStencilState {
            format: etalon::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(depth_compare),
            stencil: etalon::StencilState::default(),
            bias: etalon::DepthBiasState::default(),
        }),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl PlenumHoloRaymarchGpu {
    pub(crate) fn new(
        device: &etalon::Device,
        wgsl_src: &str,
        sdr_format: etalon::TextureFormat,
        hdr_format: Option<etalon::TextureFormat>,
    ) -> Result<Self, String> {
        if device.limits().max_storage_buffer_binding_size == 0 {
            return Err("plenum_holo_raymarch requires read-only storage buffers".into());
        }
        if wgsl_src.trim().is_empty() {
            return Err("empty plenum_holo_raymarch WGSL source".into());
        }
        let bind_group_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-plenum-holo-layout"),
            entries: &[
                etalon::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: etalon::ShaderStages::VERTEX_FRAGMENT,
                    ty: etalon::BindingType::Buffer {
                        ty: etalon::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: etalon::ShaderStages::FRAGMENT,
                    ty: etalon::BindingType::Buffer {
                        ty: etalon::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-plenum-holo-pl"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("plenum-holo-raymarch-wgsl"),
            source: etalon::ShaderSource::Wgsl(wgsl_src.into()),
        });
        let ident = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let params = PlenumHoloParamsGpu {
            view_proj: ident,
            inv_view_proj: ident,
            camera_pos: [0.0; 4],
            sun_dir: [0.6, 0.6, 0.5, 0.0],
            harmonic_k: 4,
            max_steps: 24,
            segment_count: 0,
            _pad: 0,
        };
        let params_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-plenum-holo-params"),
            contents: bytemuck::bytes_of(&params),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let segments_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-plenum-holo-segments"),
            size: (MAX_HOLO_SEGMENTS * RECORD_STRIDE_BYTES) as u64,
            usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-plenum-holo-bg"),
            layout: &bind_group_layout,
            entries: &[
                etalon::BindGroupEntry { binding: 0, resource: params_buf.as_entire_binding() },
                etalon::BindGroupEntry { binding: 1, resource: segments_buf.as_entire_binding() },
            ],
        });
        let verts = proxy_box_vertices([-0.5; 3], [0.5; 3]);
        let proxy_vbuf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-plenum-holo-proxy-v"),
            contents: bytemuck::cast_slice(&verts),
            usage: etalon::BufferUsages::VERTEX | etalon::BufferUsages::COPY_DST,
        });
        let proxy_ibuf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-plenum-holo-proxy-i"),
            contents: bytemuck::cast_slice(&BOX_INDICES),
            usage: etalon::BufferUsages::INDEX,
        });
        let pipeline_sdr_std = build_pipeline(device, &pl, &shader, sdr_format, false);
        let pipeline_sdr_rev = build_pipeline(device, &pl, &shader, sdr_format, true);
        let pipeline_hdr_std = hdr_format.map(|f| build_pipeline(device, &pl, &shader, f, false));
        let pipeline_hdr_rev = hdr_format.map(|f| build_pipeline(device, &pl, &shader, f, true));
        Ok(Self {
            params_buf,
            segments_buf,
            bind_group,
            proxy_vbuf,
            proxy_ibuf,
            segment_count: 0,
            harmonic_k: 4,
            max_steps: 24,
            pipeline_sdr_std,
            pipeline_sdr_rev,
            pipeline_hdr_std,
            pipeline_hdr_rev,
            wgsl_hash: crate::q_hash(wgsl_src),
            draws_submitted: AtomicU64::new(0),
        })
    }

    pub(crate) fn matches_wgsl(&self, wgsl_src: &str) -> bool {
        self.wgsl_hash == crate::q_hash(wgsl_src)
    }

    pub(crate) fn is_active(&self) -> bool {
        self.segment_count > 0
    }

    pub(crate) fn draws_submitted(&self) -> u64 {
        self.draws_submitted.load(Ordering::Relaxed)
    }

    pub(crate) fn update_records(
        &mut self,
        queue: &etalon::Queue,
        records_bytes: &[u8],
        proxy_bounds_min_max: [f32; 6],
        harmonic_k: u32,
        max_steps: u32,
    ) -> Result<u32, String> {
        if records_bytes.len() % RECORD_STRIDE_BYTES != 0 {
            return Err("M64HoloRecord buffer must be 64-byte aligned".into());
        }
        let count = (records_bytes.len() / RECORD_STRIDE_BYTES).min(MAX_HOLO_SEGMENTS);
        let used = count * RECORD_STRIDE_BYTES;
        if used > 0 {
            queue.write_buffer(&self.segments_buf, 0, &records_bytes[..used]);
            let verts = proxy_box_vertices(
                [proxy_bounds_min_max[0], proxy_bounds_min_max[1], proxy_bounds_min_max[2]],
                [proxy_bounds_min_max[3], proxy_bounds_min_max[4], proxy_bounds_min_max[5]],
            );
            queue.write_buffer(&self.proxy_vbuf, 0, bytemuck::cast_slice(&verts));
        }
        self.segment_count = count as u32;
        self.harmonic_k = harmonic_k.clamp(1, 12);
        self.max_steps = max_steps.clamp(4, 31);
        Ok(self.segment_count)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record(
        &self,
        queue: &etalon::Queue,
        pass: &mut etalon::RenderPass<'_>,
        view_proj: [[f32; 4]; 4],
        camera_pos: [f32; 3],
        sun_dir: [f32; 3],
        hdr: bool,
        rev_z: bool,
    ) -> bool {
        if self.segment_count == 0 {
            return false;
        }
        let params = PlenumHoloParamsGpu {
            view_proj,
            inv_view_proj: view_proj,
            camera_pos: [camera_pos[0], camera_pos[1], camera_pos[2], 1.0],
            sun_dir: [sun_dir[0], sun_dir[1], sun_dir[2], 0.0],
            harmonic_k: self.harmonic_k,
            max_steps: self.max_steps,
            segment_count: self.segment_count,
            _pad: 0,
        };
        queue.write_buffer(&self.params_buf, 0, bytemuck::bytes_of(&params));
        let pipe = match (hdr, rev_z) {
            (true, true) => self.pipeline_hdr_rev.as_ref().unwrap_or(&self.pipeline_sdr_rev),
            (true, false) => self.pipeline_hdr_std.as_ref().unwrap_or(&self.pipeline_sdr_std),
            (false, true) => &self.pipeline_sdr_rev,
            (false, false) => &self.pipeline_sdr_std,
        };
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.proxy_vbuf.slice(..));
        pass.set_index_buffer(self.proxy_ibuf.slice(..), etalon::IndexFormat::Uint16);
        pass.draw_indexed(0..36, 0, 0..1);
        self.draws_submitted.fetch_add(1, Ordering::Relaxed);
        true
    }
}

impl super::super::PortalGpu {
    pub(crate) fn set_plenum_holo_raymarch_pass(
        &mut self,
        wgsl_src: &str,
        records_bytes: &[u8],
        proxy_bounds_min_max: [f32; 6],
        harmonic_k: u32,
        max_steps: u32,
    ) -> Result<u32, String> {
        if self.device.limits().max_storage_buffer_binding_size == 0 {
            return Ok(0);
        }
        let need_new = self
            .sota16
            .plenum_holo
            .as_ref()
            .is_none_or(|p| !p.matches_wgsl(wgsl_src));
        if need_new {
            let created = PlenumHoloRaymarchGpu::new(
                &self.device,
                wgsl_src,
                self.color_format,
                self.bloom.as_ref().map(|_| super::super::HDR_FORMAT),
            )?;
            self.sota16.plenum_holo = Some(created);
        }
        if let Some(pass) = self.sota16.plenum_holo.as_mut() {
            return pass.update_records(
                &self.queue,
                records_bytes,
                proxy_bounds_min_max,
                harmonic_k,
                max_steps,
            );
        }
        Ok(0)
    }

    pub(crate) fn is_plenum_holo_active(&self) -> bool {
        self.sota16.plenum_holo.as_ref().is_some_and(|p| p.is_active())
    }
}
