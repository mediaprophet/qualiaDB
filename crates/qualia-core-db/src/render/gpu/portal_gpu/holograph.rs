// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WebGPU holographic RDF pass on PortalGpu (desktop upgrade over WebGL2).
//! Cinema look lives in QualiaDB `docs/shaders/rdf-holograph.wgsl` — etalon
//! `holographic.wgsl` stays lockstep and is not mutated here.

use etalon::util::DeviceExt;

use super::super::{PortalGpu, HDR_FORMAT};
use crate::render::gpu::holographic::HolographicNodeGpu;

const CINEMA_RDF_WGSL: &str = include_str!("../../../../../../docs/shaders/rdf-holograph.wgsl");

pub struct RdfHolographGpu {
    pipeline_sdr: etalon::RenderPipeline,
    pipeline_hdr: etalon::RenderPipeline,
    pipeline_sdr_rev_z: etalon::RenderPipeline,
    pipeline_hdr_rev_z: etalon::RenderPipeline,
    node_buf: etalon::Buffer,
    node_bind: etalon::BindGroup,
    count: u32,
}

fn create_node_storage_layout(device: &etalon::Device) -> etalon::BindGroupLayout {
    device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("qualia-rdf-holographic-node-storage-layout"),
        entries: &[etalon::BindGroupLayoutEntry {
            binding: 0,
            visibility: etalon::ShaderStages::VERTEX_FRAGMENT,
            ty: etalon::BindingType::Buffer {
                ty: etalon::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

fn pipeline_for_format(
    device: &etalon::Device,
    camera_layout: &etalon::BindGroupLayout,
    node_layout: &etalon::BindGroupLayout,
    format: etalon::TextureFormat,
    depth_compare: etalon::CompareFunction,
) -> etalon::RenderPipeline {
    let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some("qualia-rdf-cinema-wgsl"),
        source: etalon::ShaderSource::Wgsl(CINEMA_RDF_WGSL.into()),
    });
    let layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
        label: Some("qualia-rdf-holographic-pipeline-layout"),
        bind_group_layouts: &[Some(camera_layout), Some(node_layout)],
        immediate_size: 0,
    });
    let glass = etalon::BlendState {
        color: etalon::BlendComponent {
            src_factor: etalon::BlendFactor::SrcAlpha,
            dst_factor: etalon::BlendFactor::OneMinusSrcAlpha,
            operation: etalon::BlendOperation::Add,
        },
        alpha: etalon::BlendComponent {
            src_factor: etalon::BlendFactor::One,
            dst_factor: etalon::BlendFactor::OneMinusSrcAlpha,
            operation: etalon::BlendOperation::Add,
        },
    };
    device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some("qualia-rdf-cinema-pipeline"),
        layout: Some(&layout),
        vertex: etalon::VertexState {
            module: &shader,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(etalon::FragmentState {
            module: &shader,
            entry_point: Some("fragment_main"),
            compilation_options: Default::default(),
            targets: &[Some(etalon::ColorTargetState {
                format,
                blend: Some(glass),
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
            bias: etalon::DepthBiasState::default(),
        }),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl PortalGpu {
    /// Uploads 96-byte holographic nodes into the WebGPU SSBO theatre.
    pub fn upload_holographic_nodes(
        &mut self,
        nodes: &[HolographicNodeGpu],
    ) -> Result<u32, String> {
        if nodes.is_empty() {
            self.holographic = None;
            return Ok(0);
        }
        let bytes: &[u8] = bytemuck::cast_slice(nodes);
        let node_storage_layout = create_node_storage_layout(&self.device);
        let pipeline_sdr = pipeline_for_format(
            &self.device,
            &self.projector_camera_layout,
            &node_storage_layout,
            self.color_format,
            etalon::CompareFunction::LessEqual,
        );
        let pipeline_hdr = pipeline_for_format(
            &self.device,
            &self.projector_camera_layout,
            &node_storage_layout,
            HDR_FORMAT,
            etalon::CompareFunction::LessEqual,
        );
        let pipeline_sdr_rev_z = pipeline_for_format(
            &self.device,
            &self.projector_camera_layout,
            &node_storage_layout,
            self.color_format,
            etalon::CompareFunction::GreaterEqual,
        );
        let pipeline_hdr_rev_z = pipeline_for_format(
            &self.device,
            &self.projector_camera_layout,
            &node_storage_layout,
            HDR_FORMAT,
            etalon::CompareFunction::GreaterEqual,
        );
        let node_buf = self
            .device
            .create_buffer_init(&etalon::util::BufferInitDescriptor {
                label: Some("portal-rdf-holograph-nodes"),
                contents: bytes,
                usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
            });
        let node_bind = self.device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-rdf-holograph-nodes-bind"),
            layout: &node_storage_layout,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: node_buf.as_entire_binding(),
            }],
        });
        let count = u32::try_from(nodes.len()).map_err(|_| "holograph node count exceeds u32")?;
        self.holographic = Some(RdfHolographGpu {
            pipeline_sdr,
            pipeline_hdr,
            pipeline_sdr_rev_z,
            pipeline_hdr_rev_z,
            node_buf,
            node_bind,
            count,
        });
        Ok(count)
    }

    /// Records the holographic RDF pass into an open scene render pass.
    pub(super) fn record_holographic<'a>(
        &'a self,
        pass: &mut etalon::RenderPass<'a>,
        hdr: bool,
    ) -> bool {
        let Some(h) = self.holographic.as_ref() else {
            return false;
        };
        if h.count == 0 {
            return false;
        }
        let pipeline = match (hdr, self.camera_ext.reverse_z_infinite) {
            (true, true) => &h.pipeline_hdr_rev_z,
            (false, true) => &h.pipeline_sdr_rev_z,
            (true, false) => &h.pipeline_hdr,
            (false, false) => &h.pipeline_sdr,
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.projector_camera_bind, &[]);
        pass.set_bind_group(1, &h.node_bind, &[]);
        pass.draw(0..36, 0..h.count);
        let _ = &h.node_buf;
        true
    }
}
