// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! GPU compute Hierarchical-Z (HZB) depth mip pyramid builder (`indirect_slab_hzb.rs`).
//!
//! Replaces the legacy CPU software triangle rasterizer (`rasterize_hzb_triangles`) with a
//! 100% GPU compute mip pyramid (`cs_hzb_from_depth` + `cs_hzb_reduce_mip`) performing
//! conservative Reverse-Z min / Standard-Z max depth reduction directly from `scene_depth`
//! (or a GPU depth-only occluder prepass on frame 0 before `scene_depth` has been populated).

use bytemuck::{Pod, Zeroable};
use etalon::util::DeviceExt;

#[path = "indirect_slab_hzb_shaders.rs"]
mod shaders;
use shaders::{HZB_FROM_DEPTH_WGSL, HZB_OCCLUDER_DEPTH_WGSL, HZB_REDUCE_MIP_WGSL};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct HzbReduceParamsGpu {
    src_dims: [u32; 2],
    dst_dims: [u32; 2],
    reverse_z: u32,
    _pad: [u32; 3],
}

const HZB_PARAM_STRIDE: u64 = 256;
const MAX_HZB_MIPS: usize = 8;

struct GpuOccluderMesh {
    vertex_buf: etalon::Buffer,
    index_buf: etalon::Buffer,
    index_count: u32,
}

/// Pure GPU compute HZB depth mip pyramid builder (`R32Float` storage pyramid -> `dst_hzb_tex`).
pub(super) struct GpuHzbPyramidBuilder {
    base_dim: u32,
    mip_count: u32,
    from_depth_bgl: etalon::BindGroupLayout,
    from_depth_pipeline: etalon::ComputePipeline,
    reduce_mip_bgl: etalon::BindGroupLayout,
    reduce_mip_pipeline: etalon::ComputePipeline,
    params_ring_buf: etalon::Buffer,
    pyramid_tex: etalon::Texture,
    mip_views: Vec<etalon::TextureView>,
    occluder_pipeline: etalon::RenderPipeline,
    occluder_uniform_buf: etalon::Buffer,
    occluder_bind: etalon::BindGroup,
    _occluder_depth_tex: etalon::Texture,
    occluder_depth_view: etalon::TextureView,
    occluder_mesh: Option<GpuOccluderMesh>,
}

impl GpuHzbPyramidBuilder {
    pub(super) fn try_new(device: &etalon::Device, base_dim: u32) -> Option<Self> {
        let limits = device.limits();
        if limits.max_compute_workgroups_per_dimension == 0
            || limits.max_storage_textures_per_shader_stage == 0
        {
            return None;
        }
        let dim = base_dim.max(16).next_power_of_two();
        let mip_count = (dim.ilog2() + 1).min(MAX_HZB_MIPS as u32);
        let cs = etalon::ShaderStages::COMPUTE;
        let param_entry = etalon::BindGroupLayoutEntry {
            binding: 0,
            visibility: cs,
            ty: etalon::BindingType::Buffer {
                ty: etalon::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: std::num::NonZeroU64::new(
                    std::mem::size_of::<HzbReduceParamsGpu>() as u64,
                ),
            },
            count: None,
        };
        let dst_entry = etalon::BindGroupLayoutEntry {
            binding: 2,
            visibility: cs,
            ty: etalon::BindingType::StorageTexture {
                access: etalon::StorageTextureAccess::WriteOnly,
                format: etalon::TextureFormat::R32Float,
                view_dimension: etalon::TextureViewDimension::D2,
            },
            count: None,
        };
        let from_depth_bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-hzb-from-depth-bgl"),
            entries: &[
                param_entry,
                etalon::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: cs,
                    ty: etalon::BindingType::Texture {
                        sample_type: etalon::TextureSampleType::Depth,
                        view_dimension: etalon::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                dst_entry,
            ],
        });
        let reduce_mip_bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-hzb-reduce-mip-bgl"),
            entries: &[
                param_entry,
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
                dst_entry,
            ],
        });
        let from_depth_pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-hzb-from-depth-pl"),
            bind_group_layouts: &[Some(&from_depth_bgl)],
            immediate_size: 0,
        });
        let reduce_mip_pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-hzb-reduce-mip-pl"),
            bind_group_layouts: &[Some(&reduce_mip_bgl)],
            immediate_size: 0,
        });
        let from_depth_sh = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-hzb-from-depth-wgsl"),
            source: etalon::ShaderSource::Wgsl(HZB_FROM_DEPTH_WGSL.into()),
        });
        let reduce_mip_sh = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-hzb-reduce-mip-wgsl"),
            source: etalon::ShaderSource::Wgsl(HZB_REDUCE_MIP_WGSL.into()),
        });
        let from_depth_pipeline =
            device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
                label: Some("portal-hzb-from-depth-pipe"),
                layout: Some(&from_depth_pl),
                module: &from_depth_sh,
                entry_point: Some("cs_hzb_from_depth"),
                compilation_options: Default::default(),
                cache: None,
            });
        let reduce_mip_pipeline =
            device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
                label: Some("portal-hzb-reduce-mip-pipe"),
                layout: Some(&reduce_mip_pl),
                module: &reduce_mip_sh,
                entry_point: Some("cs_hzb_reduce_mip"),
                compilation_options: Default::default(),
                cache: None,
            });
        let params_ring_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-hzb-reduce-params-ring"),
            size: HZB_PARAM_STRIDE * (MAX_HZB_MIPS as u64),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pyramid_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-hzb-gpu-storage-pyramid"),
            size: etalon::Extent3d {
                width: dim,
                height: dim,
                depth_or_array_layers: 1,
            },
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::R32Float,
            usage: etalon::TextureUsages::STORAGE_BINDING
                | etalon::TextureUsages::TEXTURE_BINDING
                | etalon::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mip_views = (0..mip_count)
            .map(|m| {
                pyramid_tex.create_view(&etalon::TextureViewDescriptor {
                    base_mip_level: m,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();

        let occ_bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-hzb-occluder-bgl"),
            entries: &[etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: etalon::ShaderStages::VERTEX,
                ty: etalon::BindingType::Buffer {
                    ty: etalon::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(64),
                },
                count: None,
            }],
        });
        let occ_pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-hzb-occluder-pl"),
            bind_group_layouts: &[Some(&occ_bgl)],
            immediate_size: 0,
        });
        let occ_sh = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-hzb-occluder-wgsl"),
            source: etalon::ShaderSource::Wgsl(HZB_OCCLUDER_DEPTH_WGSL.into()),
        });
        const POS_ATTR: [etalon::VertexAttribute; 1] = [etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x3,
            offset: 0,
            shader_location: 0,
        }];
        let occluder_pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("portal-hzb-occluder-depth-pipe"),
            layout: Some(&occ_pl),
            vertex: etalon::VertexState {
                module: &occ_sh,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(etalon::VertexBufferLayout {
                    array_stride: 12,
                    step_mode: etalon::VertexStepMode::Vertex,
                    attributes: &POS_ATTR,
                })],
            },
            fragment: None,
            primitive: etalon::PrimitiveState {
                topology: etalon::PrimitiveTopology::TriangleList,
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
        });
        let identity = [
            [1.0f32, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let occluder_uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-hzb-occluder-vp"),
            contents: bytemuck::cast_slice(&identity),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let occluder_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-hzb-occluder-bg"),
            layout: &occ_bgl,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: occluder_uniform_buf.as_entire_binding(),
            }],
        });
        let occluder_depth_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-hzb-occluder-depth"),
            size: etalon::Extent3d {
                width: dim,
                height: dim,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::Depth32Float,
            usage: etalon::TextureUsages::RENDER_ATTACHMENT
                | etalon::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let occluder_depth_view =
            occluder_depth_tex.create_view(&etalon::TextureViewDescriptor::default());

        Some(Self {
            base_dim: dim,
            mip_count,
            from_depth_bgl,
            from_depth_pipeline,
            reduce_mip_bgl,
            reduce_mip_pipeline,
            params_ring_buf,
            pyramid_tex,
            mip_views,
            occluder_pipeline,
            occluder_uniform_buf,
            occluder_bind,
            _occluder_depth_tex: occluder_depth_tex,
            occluder_depth_view,
            occluder_mesh: None,
        })
    }

    pub(super) fn mip_count(&self) -> u32 {
        self.mip_count
    }

    pub(super) fn upload_occluder_mesh(
        &mut self,
        device: &etalon::Device,
        positions: &[[f32; 3]],
        indices: &[u32],
    ) {
        if positions.is_empty() || indices.len() < 3 {
            self.occluder_mesh = None;
            return;
        }
        let vertex_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-hzb-occluder-vb"),
            contents: bytemuck::cast_slice(positions),
            usage: etalon::BufferUsages::VERTEX,
        });
        let index_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-hzb-occluder-ib"),
            contents: bytemuck::cast_slice(indices),
            usage: etalon::BufferUsages::INDEX,
        });
        self.occluder_mesh = Some(GpuOccluderMesh {
            vertex_buf,
            index_buf,
            index_count: (indices.len() - (indices.len() % 3)) as u32,
        });
    }

    pub(super) fn clear_occluder_mesh(&mut self) {
        self.occluder_mesh = None;
    }

    /// Dispatches GPU compute depth mip pyramid generation from either `scene_depth_view`
    /// (previous frame's authoritative GPU depth) or the frame-0 GPU depth-only occluder prepass,
    /// then copies every mip on-GPU into `dst_hzb_tex`. Zero CPU rasterization.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record_build_pyramid(
        &self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        scene_depth_view: Option<&etalon::TextureView>,
        scene_depth_extent: (u32, u32),
        view_proj: [[f32; 4]; 4],
        dst_hzb_tex: &etalon::Texture,
        reverse_z: bool,
    ) -> bool {
        let (depth_view, src_dims) = if let Some(sv) = scene_depth_view {
            (sv, [scene_depth_extent.0.max(1), scene_depth_extent.1.max(1)])
        } else if let Some(mesh) = self.occluder_mesh.as_ref() {
            queue.write_buffer(&self.occluder_uniform_buf, 0, bytemuck::cast_slice(&view_proj));
            let mut rpass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("portal-hzb-gpu-occluder-depth-prepass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(etalon::RenderPassDepthStencilAttachment {
                    view: &self.occluder_depth_view,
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
            rpass.set_pipeline(&self.occluder_pipeline);
            rpass.set_bind_group(0, &self.occluder_bind, &[]);
            rpass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
            rpass.set_index_buffer(mesh.index_buf.slice(..), etalon::IndexFormat::Uint32);
            rpass.draw_indexed(0..mesh.index_count, 0, 0..1);
            (&self.occluder_depth_view, [self.base_dim, self.base_dim])
        } else {
            return false;
        };

        let mut staged = vec![0u8; (HZB_PARAM_STRIDE as usize) * (self.mip_count as usize)];
        let rev_u32 = u32::from(reverse_z);
        for mip in 0..self.mip_count {
            let (s_dims, d_dims) = if mip == 0 {
                (src_dims, [self.base_dim, self.base_dim])
            } else {
                let prev = (self.base_dim >> (mip - 1)).max(1);
                let cur = (self.base_dim >> mip).max(1);
                ([prev, prev], [cur, cur])
            };
            let p = HzbReduceParamsGpu {
                src_dims: s_dims,
                dst_dims: d_dims,
                reverse_z: rev_u32,
                _pad: [0; 3],
            };
            let off = (mip as usize) * (HZB_PARAM_STRIDE as usize);
            staged[off..off + std::mem::size_of::<HzbReduceParamsGpu>()]
                .copy_from_slice(bytemuck::bytes_of(&p));
        }
        queue.write_buffer(&self.params_ring_buf, 0, &staged);

        let p_size = std::num::NonZeroU64::new(std::mem::size_of::<HzbReduceParamsGpu>() as u64);
        let bg0 = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-hzb-from-depth-bg"),
            layout: &self.from_depth_bgl,
            entries: &[
                etalon::BindGroupEntry {
                    binding: 0,
                    resource: etalon::BindingResource::Buffer(etalon::BufferBinding {
                        buffer: &self.params_ring_buf,
                        offset: 0,
                        size: p_size,
                    }),
                },
                etalon::BindGroupEntry {
                    binding: 1,
                    resource: etalon::BindingResource::TextureView(depth_view),
                },
                etalon::BindGroupEntry {
                    binding: 2,
                    resource: etalon::BindingResource::TextureView(&self.mip_views[0]),
                },
            ],
        });
        {
            let mut cpass = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                label: Some("portal-hzb-mip0-from-depth"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(&self.from_depth_pipeline);
            cpass.set_bind_group(0, &bg0, &[]);
            let g = self.base_dim.div_ceil(8);
            cpass.dispatch_workgroups(g, g, 1);
        }

        for mip in 1..self.mip_count {
            let dim = (self.base_dim >> mip).max(1);
            let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
                label: Some("portal-hzb-reduce-mip-bg"),
                layout: &self.reduce_mip_bgl,
                entries: &[
                    etalon::BindGroupEntry {
                        binding: 0,
                        resource: etalon::BindingResource::Buffer(etalon::BufferBinding {
                            buffer: &self.params_ring_buf,
                            offset: u64::from(mip) * HZB_PARAM_STRIDE,
                            size: p_size,
                        }),
                    },
                    etalon::BindGroupEntry {
                        binding: 1,
                        resource: etalon::BindingResource::TextureView(
                            &self.mip_views[(mip - 1) as usize],
                        ),
                    },
                    etalon::BindGroupEntry {
                        binding: 2,
                        resource: etalon::BindingResource::TextureView(
                            &self.mip_views[mip as usize],
                        ),
                    },
                ],
            });
            let mut cpass = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                label: Some("portal-hzb-reduce-mip"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(&self.reduce_mip_pipeline);
            cpass.set_bind_group(0, &bg, &[]);
            let g = dim.div_ceil(8).max(1);
            cpass.dispatch_workgroups(g, g, 1);
        }

        for mip in 0..self.mip_count {
            let dim = (self.base_dim >> mip).max(1);
            encoder.copy_texture_to_texture(
                etalon::TexelCopyTextureInfo {
                    texture: &self.pyramid_tex,
                    mip_level: mip,
                    origin: etalon::Origin3d::ZERO,
                    aspect: etalon::TextureAspect::All,
                },
                etalon::TexelCopyTextureInfo {
                    texture: dst_hzb_tex,
                    mip_level: mip,
                    origin: etalon::Origin3d::ZERO,
                    aspect: etalon::TextureAspect::All,
                },
                etalon::Extent3d {
                    width: dim,
                    height: dim,
                    depth_or_array_layers: 1,
                },
            );
        }
        true
    }
}
