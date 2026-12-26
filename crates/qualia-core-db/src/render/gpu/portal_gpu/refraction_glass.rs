//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-16 Dedicated `MAT5` Transmissive Glass Refraction Pass (`refraction_glass.wgsl`).
//! Runs strictly after opaque HDR scene rendering by snapshotting `opaque_scene_copy` (with
//! cached in-encoder mip chain) and `scene_depth`, keeping `mesh.wgsl` strictly at `14/14`
//! WebGL2 TUs (`refraction_glass` uses `4/14` TUs).

use super::super::PortalGpu;
use super::refraction_glass_pipelines::build_refraction_glass_pipelines;
use super::sota16_bundle::MipDownsampleCache;
use etalon::util::DeviceExt;

/// Vertex record for dedicated `refraction_glass.wgsl` transmissive meshes (`48 B`).
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct RefractiveGlassVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
}

/// `GlassCameraUniform` matching `refraction_glass.wgsl` (`192 B`).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GlassCameraUniformGpu {
    pub view_projection: [[f32; 4]; 4],
    pub view: [[f32; 4]; 4],
    pub eye_and_near: [f32; 4],
    pub viewport_and_far: [f32; 4],
    pub sun_dir_radiance: [f32; 4],
    pub sky_ambient_mips: [f32; 4],
}

/// `Mat5GlassUniform` matching `refraction_glass.wgsl` (`80 B`).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Mat5GlassUniformGpu {
    pub base_color_transmission: [f32; 4],
    pub ior_rough_thick_thin: [f32; 4],
    pub attenuation_color_dist: [f32; 4],
    pub clearcoat_and_film: [f32; 4],
    pub normal_and_uv_scale: [f32; 4],
}

/// Pass telemetry recorded into `RenderPassTrace` for `refraction_pass`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RefractionPassSummary {
    pub draws: u64,
    pub mip_levels: u32,
}

struct GlassMeshBuffers {
    vertex_buf: etalon::Buffer,
    index_buf: etalon::Buffer,
    index_count: u32,
    mat_buf: etalon::Buffer,
    _model_buf: etalon::Buffer,
    model_bind: etalon::BindGroup,
}

struct RefractionTargets {
    width: u32,
    height: u32,
    format: etalon::TextureFormat,
    mip_count: u32,
    opaque_copy_tex: etalon::Texture,
    opaque_copy_view: etalon::TextureView,
    _depth_snap_tex: etalon::Texture,
    depth_snap_view: etalon::TextureView,
}

pub(crate) struct RefractionGlassGpu {
    mat_layout: etalon::BindGroupLayout,
    model_layout: etalon::BindGroupLayout,
    pipeline_hdr: Option<etalon::RenderPipeline>,
    pipeline_sdr: etalon::RenderPipeline,
    cam_buf: etalon::Buffer,
    cam_bind: etalon::BindGroup,
    linear_clamp: etalon::Sampler,
    linear_repeat: etalon::Sampler,
    default_normal_view: etalon::TextureView,
    targets: Option<RefractionTargets>,
    mesh: Option<GlassMeshBuffers>,
    last_summary: Option<RefractionPassSummary>,
}

impl RefractionGlassGpu {
    pub(crate) fn new(
        device: &etalon::Device,
        queue: &etalon::Queue,
        sdr_format: etalon::TextureFormat,
        hdr_format: Option<etalon::TextureFormat>,
    ) -> Self {
        let pipes = build_refraction_glass_pipelines(device, sdr_format, hdr_format);
        let cam_layout = pipes.cam_layout;
        let mat_layout = pipes.mat_layout;
        let model_layout = pipes.model_layout;
        let pipeline_sdr = pipes.pipeline_sdr;
        let pipeline_hdr = pipes.pipeline_hdr;
        let cam_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-refraction-cam-buf"),
            size: std::mem::size_of::<GlassCameraUniformGpu>() as u64,
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let cam_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-refraction-cam-bind"),
            layout: &cam_layout,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: cam_buf.as_entire_binding(),
            }],
        });
        let mk_samp = |label, mode| {
            device.create_sampler(&etalon::SamplerDescriptor {
                label: Some(label),
                address_mode_u: mode,
                address_mode_v: mode,
                address_mode_w: mode,
                mag_filter: etalon::FilterMode::Linear,
                min_filter: etalon::FilterMode::Linear,
                mipmap_filter: etalon::MipmapFilterMode::Linear,
                anisotropy_clamp: 16,
                ..Default::default()
            })
        };
        let linear_clamp = mk_samp(
            "portal-refraction-linear-clamp",
            etalon::AddressMode::ClampToEdge,
        );
        let linear_repeat = mk_samp(
            "portal-refraction-linear-repeat",
            etalon::AddressMode::Repeat,
        );
        let norm_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-refraction-flat-normal"),
            size: etalon::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::Rgba8Unorm,
            usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            norm_tex.as_image_copy(),
            &[128u8, 128, 255, 255],
            etalon::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            etalon::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let default_normal_view = norm_tex.create_view(&etalon::TextureViewDescriptor::default());
        Self {
            mat_layout,
            model_layout,
            pipeline_hdr,
            pipeline_sdr,
            cam_buf,
            cam_bind,
            linear_clamp,
            linear_repeat,
            default_normal_view,
            targets: None,
            mesh: None,
            last_summary: None,
        }
    }

    pub(crate) fn has_glass(&self) -> bool {
        self.mesh.is_some()
    }

    pub(crate) fn clear(&mut self) {
        self.mesh = None;
        self.last_summary = None;
    }

    pub(crate) fn set_mesh(
        &mut self,
        device: &etalon::Device,
        vertices: &[RefractiveGlassVertex],
        indices: &[u32],
        material: Mat5GlassUniformGpu,
        model: [[f32; 4]; 4],
    ) -> Result<(), String> {
        if vertices.is_empty() || indices.is_empty() {
            return Err("refractive glass mesh must be non-empty".into());
        }
        let vertex_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-refraction-glass-verts"),
            contents: bytemuck::cast_slice(vertices),
            usage: etalon::BufferUsages::VERTEX,
        });
        let index_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-refraction-glass-indices"),
            contents: bytemuck::cast_slice(indices),
            usage: etalon::BufferUsages::INDEX,
        });
        let mat_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-refraction-glass-mat"),
            contents: bytemuck::bytes_of(&material),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let model_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-refraction-glass-model"),
            contents: bytemuck::cast_slice(&model),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let model_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-refraction-glass-model-bind"),
            layout: &self.model_layout,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: model_buf.as_entire_binding(),
            }],
        });
        self.mesh = Some(GlassMeshBuffers {
            vertex_buf,
            index_buf,
            index_count: indices.len() as u32,
            mat_buf,
            _model_buf: model_buf,
            model_bind,
        });
        Ok(())
    }

    fn ensure_targets(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        width: u32,
        height: u32,
        format: etalon::TextureFormat,
    ) {
        if self
            .targets
            .as_ref()
            .is_some_and(|t| t.width == width && t.height == height && t.format == format)
        {
            return;
        }
        let mip_count = (width.max(height).max(1).ilog2() + 1).min(5).max(1);
        let opaque_copy_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-refraction-opaque-scene-copy"),
            size: etalon::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format,
            usage: etalon::TextureUsages::COPY_DST
                | etalon::TextureUsages::TEXTURE_BINDING
                | etalon::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let opaque_copy_view =
            opaque_copy_tex.create_view(&etalon::TextureViewDescriptor::default());
        let depth_snap_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-refraction-depth-snap"),
            size: etalon::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::R32Float,
            usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            depth_snap_tex.as_image_copy(),
            bytemuck::bytes_of(&1.0f32),
            etalon::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            etalon::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let depth_snap_view = depth_snap_tex.create_view(&etalon::TextureViewDescriptor::default());
        self.targets = Some(RefractionTargets {
            width,
            height,
            format,
            mip_count,
            opaque_copy_tex,
            opaque_copy_view,
            _depth_snap_tex: depth_snap_tex,
            depth_snap_view,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_pass(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        mip_cache: &MipDownsampleCache,
        scene_tex: &etalon::Texture,
        scene_view: &etalon::TextureView,
        scene_depth_view: &etalon::TextureView,
        brdf_lut_view: &etalon::TextureView,
        cam_uniform: GlassCameraUniformGpu,
        is_hdr: bool,
    ) -> Option<RefractionPassSummary> {
        if self.mesh.is_none() {
            return None;
        }
        let w = scene_tex.width();
        let h = scene_tex.height();
        let fmt = scene_tex.format();
        self.ensure_targets(device, queue, w, h, fmt);
        let targets = self.targets.as_ref()?;
        let mesh = self.mesh.as_ref()?;

        encoder.copy_texture_to_texture(
            scene_tex.as_image_copy(),
            targets.opaque_copy_tex.as_image_copy(),
            etalon::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        if targets.mip_count > 1 {
            mip_cache.record_mip_chain(
                device,
                encoder,
                &targets.opaque_copy_tex,
                fmt,
                targets.mip_count,
                &self.linear_clamp,
            );
        }

        let mut cam_u = cam_uniform;
        cam_u.sky_ambient_mips[3] = (targets.mip_count.saturating_sub(1)) as f32;
        queue.write_buffer(&self.cam_buf, 0, bytemuck::bytes_of(&cam_u));

        let mat_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-refraction-mat-bind"),
            layout: &self.mat_layout,
            entries: &[
                etalon::BindGroupEntry {
                    binding: 0,
                    resource: mesh.mat_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 1,
                    resource: etalon::BindingResource::TextureView(&targets.opaque_copy_view),
                },
                etalon::BindGroupEntry {
                    binding: 2,
                    resource: etalon::BindingResource::TextureView(&targets.depth_snap_view),
                },
                etalon::BindGroupEntry {
                    binding: 3,
                    resource: etalon::BindingResource::TextureView(&self.default_normal_view),
                },
                etalon::BindGroupEntry {
                    binding: 4,
                    resource: etalon::BindingResource::TextureView(brdf_lut_view),
                },
                etalon::BindGroupEntry {
                    binding: 5,
                    resource: etalon::BindingResource::Sampler(&self.linear_clamp),
                },
                etalon::BindGroupEntry {
                    binding: 6,
                    resource: etalon::BindingResource::Sampler(&self.linear_repeat),
                },
            ],
        });
        let pipeline = if is_hdr {
            self.pipeline_hdr.as_ref().unwrap_or(&self.pipeline_sdr)
        } else {
            &self.pipeline_sdr
        };
        {
            let mut rpass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("portal-refraction-glass-pass"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: scene_view,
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
            rpass.set_pipeline(pipeline);
            rpass.set_bind_group(0, &self.cam_bind, &[]);
            rpass.set_bind_group(1, &mat_bind, &[]);
            rpass.set_bind_group(2, &mesh.model_bind, &[]);
            rpass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
            rpass.set_index_buffer(mesh.index_buf.slice(..), etalon::IndexFormat::Uint32);
            rpass.draw_indexed(0..mesh.index_count, 0, 0..1);
        }
        let summary = RefractionPassSummary {
            draws: 1,
            mip_levels: targets.mip_count,
        };
        self.last_summary = Some(summary);
        Some(summary)
    }
}

impl PortalGpu {
    /// Registers a `MAT5` transmissive glass mesh rendered through the dedicated `4/14` TU
    /// `refraction_glass.wgsl` pass immediately after the opaque scene snapshot.
    pub fn set_refractive_glass_mesh(
        &mut self,
        vertices: &[RefractiveGlassVertex],
        indices: &[u32],
        material: Mat5GlassUniformGpu,
        model: [[f32; 4]; 4],
    ) -> Result<(), String> {
        let rg = self
            .sota16
            .ensure_refraction_glass(&self.device, &self.queue);
        rg.set_mesh(&self.device, vertices, indices, material, model)
    }

    /// Clears the active `MAT5` refractive glass mesh.
    pub fn clear_refractive_glass(&mut self) {
        if let Some(rg) = self.sota16.refraction_glass.as_mut() {
            rg.clear();
        }
    }
}
