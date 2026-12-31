// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Live Ring-0 `30 cm` `.10d` + `.emf` spectral surface pass executing
//! `etalon_tile_emf_v1_1.wgsl` on WebGPU and WebGL2-compatible uniform layouts.

use etalon::util::DeviceExt;
use std::sync::atomic::{AtomicU64, Ordering};

const QUAD_VERTS_POS_NORM: [[f32; 6]; 4] = [
    [-0.15, 0.0, -0.15, 0.0, 1.0, 0.0],
    [0.15, 0.0, -0.15, 0.0, 1.0, 0.0],
    [-0.15, 0.0, 0.15, 0.0, 1.0, 0.0],
    [0.15, 0.0, 0.15, 0.0, 1.0, 0.0],
];
const QUAD_INDICES: [u16; 6] = [0, 2, 1, 1, 2, 3];
const SPECTRAL_TABLE_BYTES: usize = 16 * 64;
const INSTANCE_STRIDE_BYTES: usize = 64;
const MAX_RING0_INSTANCES: usize = 16_384;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Ring0CameraUniform {
    view_proj: [[f32; 4]; 4],
    camera_pos_enu: [f32; 3],
    time_s: f32,
    sun_dir_enu: [f32; 3],
    sun_irradiance_zenith: f32,
    ring_origin_enu: [f32; 2],
    ring_outer_radius_m: f32,
    cell_size_m: f32,
}

const _: () = assert!(core::mem::size_of::<Ring0CameraUniform>() == 112);

pub(crate) struct TileEmfRing0Gpu {
    bind_group_layout: etalon::BindGroupLayout,
    camera_buf: etalon::Buffer,
    spectral_buf: etalon::Buffer,
    bind_group: etalon::BindGroup,
    quad_vbuf: etalon::Buffer,
    quad_ibuf: etalon::Buffer,
    instance_buf: etalon::Buffer,
    instance_cap_bytes: usize,
    instance_count: u32,
    ring_origin_enu: [f32; 2],
    ring_outer_radius_m: f32,
    cell_size_m: f32,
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
        label: Some("portal-tile-emf-v1-1-pipeline"),
        layout: Some(layout),
        vertex: etalon::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[
                Some(etalon::VertexBufferLayout {
                    array_stride: 24,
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
                    ],
                }),
                Some(etalon::VertexBufferLayout {
                    array_stride: INSTANCE_STRIDE_BYTES as u64,
                    step_mode: etalon::VertexStepMode::Instance,
                    attributes: &[
                        etalon::VertexAttribute {
                            format: etalon::VertexFormat::Float32x4,
                            offset: 0,
                            shader_location: 2,
                        },
                        etalon::VertexAttribute {
                            format: etalon::VertexFormat::Float32x4,
                            offset: 16,
                            shader_location: 3,
                        },
                        etalon::VertexAttribute {
                            format: etalon::VertexFormat::Uint32,
                            offset: 32,
                            shader_location: 4,
                        },
                        etalon::VertexAttribute {
                            format: etalon::VertexFormat::Uint32,
                            offset: 36,
                            shader_location: 5,
                        },
                        etalon::VertexAttribute {
                            format: etalon::VertexFormat::Float32x4,
                            offset: 48,
                            shader_location: 6,
                        },
                    ],
                }),
            ],
        },
        fragment: Some(etalon::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(etalon::ColorTargetState {
                format,
                blend: Some(etalon::BlendState::ALPHA_BLENDING),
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
            depth_write_enabled: Some(false),
            depth_compare: Some(depth_compare),
            stencil: etalon::StencilState::default(),
            bias: etalon::DepthBiasState {
                constant: -1,
                slope_scale: -1.0,
                clamp: 0.0,
            },
        }),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl TileEmfRing0Gpu {
    pub(crate) fn new(
        device: &etalon::Device,
        wgsl_src: &str,
        sdr_format: etalon::TextureFormat,
        hdr_format: Option<etalon::TextureFormat>,
    ) -> Result<Self, String> {
        if wgsl_src.trim().is_empty() {
            return Err("empty etalon_tile_emf_v1_1 WGSL source".into());
        }
        let bind_group_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-tile-emf-ring0-layout"),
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
                        ty: etalon::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-tile-emf-ring0-pl"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("etalon-tile-emf-v1-1-wgsl"),
            source: etalon::ShaderSource::Wgsl(wgsl_src.into()),
        });
        let cam_init = Ring0CameraUniform {
            view_proj: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
            camera_pos_enu: [0.0; 3],
            time_s: 0.0,
            sun_dir_enu: [0.6, 0.6, 0.5],
            sun_irradiance_zenith: 1.0,
            ring_origin_enu: [0.0; 2],
            ring_outer_radius_m: 19.2,
            cell_size_m: 0.30,
        };
        let camera_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-tile-emf-ring0-cam"),
            contents: bytemuck::bytes_of(&cam_init),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let spectral_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-tile-emf-ring0-spectral"),
            contents: &[0u8; SPECTRAL_TABLE_BYTES],
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let bind_group = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-tile-emf-ring0-bg"),
            layout: &bind_group_layout,
            entries: &[
                etalon::BindGroupEntry { binding: 0, resource: camera_buf.as_entire_binding() },
                etalon::BindGroupEntry { binding: 1, resource: spectral_buf.as_entire_binding() },
            ],
        });
        let quad_vbuf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-tile-emf-ring0-quad-v"),
            contents: bytemuck::cast_slice(&QUAD_VERTS_POS_NORM),
            usage: etalon::BufferUsages::VERTEX,
        });
        let quad_ibuf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-tile-emf-ring0-quad-i"),
            contents: bytemuck::cast_slice(&QUAD_INDICES),
            usage: etalon::BufferUsages::INDEX,
        });
        let instance_cap_bytes = 256 * INSTANCE_STRIDE_BYTES;
        let instance_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-tile-emf-ring0-instances"),
            size: instance_cap_bytes as u64,
            usage: etalon::BufferUsages::VERTEX | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pipeline_sdr_std = build_pipeline(device, &pl, &shader, sdr_format, false);
        let pipeline_sdr_rev = build_pipeline(device, &pl, &shader, sdr_format, true);
        let pipeline_hdr_std = hdr_format.map(|f| build_pipeline(device, &pl, &shader, f, false));
        let pipeline_hdr_rev = hdr_format.map(|f| build_pipeline(device, &pl, &shader, f, true));
        Ok(Self {
            bind_group_layout,
            camera_buf,
            spectral_buf,
            bind_group,
            quad_vbuf,
            quad_ibuf,
            instance_buf,
            instance_cap_bytes,
            instance_count: 0,
            ring_origin_enu: [0.0; 2],
            ring_outer_radius_m: 19.2,
            cell_size_m: 0.30,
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
        let _ = &self.bind_group_layout;
        self.instance_count > 0
    }

    pub(crate) fn draws_submitted(&self) -> u64 {
        self.draws_submitted.load(Ordering::Relaxed)
    }

    pub(crate) fn update_instances(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        spectral_profiles_1024b: &[u8],
        instances_64b: &[u8],
        ring_origin_enu: [f32; 2],
        ring_outer_radius_m: f32,
        cell_size_m: f32,
    ) -> Result<u32, String> {
        if spectral_profiles_1024b.len() != SPECTRAL_TABLE_BYTES {
            return Err(format!("expected {SPECTRAL_TABLE_BYTES} B spectral table"));
        }
        if instances_64b.len() % INSTANCE_STRIDE_BYTES != 0 {
            return Err("tile_emf instance buffer must be 64-byte aligned".into());
        }
        let raw_count = instances_64b.len() / INSTANCE_STRIDE_BYTES;
        let count = raw_count.min(MAX_RING0_INSTANCES);
        let used_bytes = count * INSTANCE_STRIDE_BYTES;
        queue.write_buffer(&self.spectral_buf, 0, spectral_profiles_1024b);
        if used_bytes > self.instance_cap_bytes {
            let cap = used_bytes.next_power_of_two().max(INSTANCE_STRIDE_BYTES * 256);
            self.instance_buf = device.create_buffer(&etalon::BufferDescriptor {
                label: Some("portal-tile-emf-ring0-instances"),
                size: cap as u64,
                usage: etalon::BufferUsages::VERTEX | etalon::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.instance_cap_bytes = cap;
        }
        if used_bytes > 0 {
            queue.write_buffer(&self.instance_buf, 0, &instances_64b[..used_bytes]);
        }
        self.instance_count = count as u32;
        self.ring_origin_enu = ring_origin_enu;
        self.ring_outer_radius_m = ring_outer_radius_m.max(0.30);
        self.cell_size_m = cell_size_m.max(0.05);
        Ok(self.instance_count)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record(
        &self,
        queue: &etalon::Queue,
        pass: &mut etalon::RenderPass<'_>,
        view_proj: [[f32; 4]; 4],
        camera_pos_enu: [f32; 3],
        sun_dir_enu: [f32; 3],
        sun_irradiance: f32,
        time_s: f32,
        hdr: bool,
        rev_z: bool,
    ) -> bool {
        if self.instance_count == 0 {
            return false;
        }
        let u = Ring0CameraUniform {
            view_proj,
            camera_pos_enu,
            time_s,
            sun_dir_enu,
            sun_irradiance_zenith: sun_irradiance.max(0.05),
            ring_origin_enu: self.ring_origin_enu,
            ring_outer_radius_m: self.ring_outer_radius_m,
            cell_size_m: self.cell_size_m,
        };
        queue.write_buffer(&self.camera_buf, 0, bytemuck::bytes_of(&u));
        let pipe = match (hdr, rev_z) {
            (true, true) => self.pipeline_hdr_rev.as_ref().unwrap_or(&self.pipeline_sdr_rev),
            (true, false) => self.pipeline_hdr_std.as_ref().unwrap_or(&self.pipeline_sdr_std),
            (false, true) => &self.pipeline_sdr_rev,
            (false, false) => &self.pipeline_sdr_std,
        };
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.quad_vbuf.slice(..));
        pass.set_vertex_buffer(1, self.instance_buf.slice(..));
        pass.set_index_buffer(self.quad_ibuf.slice(..), etalon::IndexFormat::Uint16);
        pass.draw_indexed(0..6, 0, 0..self.instance_count);
        self.draws_submitted.fetch_add(1, Ordering::Relaxed);
        true
    }
}

impl super::super::PortalGpu {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn set_ring0_tile_emf_pass(
        &mut self,
        wgsl_src: &str,
        spectral_profiles_1024b: &[u8],
        instances_64b: &[u8],
        ring_origin_enu: [f32; 2],
        ring_outer_radius_m: f32,
        cell_size_m: f32,
    ) -> Result<u32, String> {
        let need_new = self
            .sota16
            .tile_emf_ring0
            .as_ref()
            .is_none_or(|p| !p.matches_wgsl(wgsl_src));
        if need_new {
            let created = TileEmfRing0Gpu::new(
                &self.device,
                wgsl_src,
                self.color_format,
                self.bloom.as_ref().map(|_| super::super::HDR_FORMAT),
            )?;
            self.sota16.tile_emf_ring0 = Some(created);
        }
        if let Some(pass) = self.sota16.tile_emf_ring0.as_mut() {
            return pass.update_instances(
                &self.device,
                &self.queue,
                spectral_profiles_1024b,
                instances_64b,
                ring_origin_enu,
                ring_outer_radius_m,
                cell_size_m,
            );
        }
        Ok(0)
    }

    pub(crate) fn is_tile_emf_ring0_active(&self) -> bool {
        self.sota16.tile_emf_ring0.as_ref().is_some_and(|p| p.is_active())
    }
}
