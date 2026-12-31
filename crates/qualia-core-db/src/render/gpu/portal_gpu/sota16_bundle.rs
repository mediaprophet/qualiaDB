//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-16 Unified Pass Bundle (`Sota16PassesGpu`): owns `WindFieldGpu`, `VolumetricFogGpu`,
//! `RefractionGlassGpu`, `PostOpticsRuntimeGpu`, cached in-encoder mip downsampler, persistent
//! 3-slot `ReadbackStagingPool` (`<= 64 KiB` total, zero per-frame `create_buffer`), and
//! `FrameEncoderBudgetGuard` (`<= 2` command encoders per frame).

use super::super::PortalGpu;
use super::plenum_holo_pass::PlenumHoloRaymarchGpu;
use super::post_optics::PostOpticsRuntimeGpu;
use super::refraction_glass::RefractionGlassGpu;
use super::tile_emf_ring0::TileEmfRing0Gpu;
use super::volumetric_fog::VolumetricFogGpu;
use super::wind_field::WindFieldGpu;
#[cfg(not(target_arch = "wasm32"))]
use etalon_render::ReadbackChannelKind;
use etalon_render::{
    FrameEncoderBudgetGuard, ReadbackPoolConfig, ReadbackPoolTelemetry, ReadbackStagingPool,
};

const BOX_DOWNSAMPLE_WGSL: &str = r#"
@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_samp: sampler;
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) vid: u32) -> VsOut {
    let x = f32((vid << 1u) & 2u);
    let y = f32(vid & 2u);
    return VsOut(vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0), vec2<f32>(x, y));
}
@fragment fn fs(v: VsOut) -> @location(0) vec4<f32> {
    return textureSampleLevel(src_tex, src_samp, clamp(v.uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
}
"#;

pub(crate) struct MipDownsampleCache {
    layout: etalon::BindGroupLayout,
    sdr_format: etalon::TextureFormat,
    sdr_pipe: etalon::RenderPipeline,
    hdr_format: Option<etalon::TextureFormat>,
    hdr_pipe: Option<etalon::RenderPipeline>,
}

impl MipDownsampleCache {
    fn new(
        device: &etalon::Device,
        sdr_format: etalon::TextureFormat,
        hdr_format: Option<etalon::TextureFormat>,
    ) -> Self {
        let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-refraction-mip-layout"),
            entries: &[
                etalon::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: etalon::ShaderStages::FRAGMENT,
                    ty: etalon::BindingType::Texture {
                        sample_type: etalon::TextureSampleType::Float { filterable: true },
                        view_dimension: etalon::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: etalon::ShaderStages::FRAGMENT,
                    ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-refraction-mip-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let sh = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-refraction-mip-shader"),
            source: etalon::ShaderSource::Wgsl(BOX_DOWNSAMPLE_WGSL.into()),
        });
        let mk = |fmt: etalon::TextureFormat| {
            device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
                label: Some("portal-refraction-mip-pipe"),
                layout: Some(&pl),
                vertex: etalon::VertexState {
                    module: &sh,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(etalon::FragmentState {
                    module: &sh,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(etalon::ColorTargetState {
                        format: fmt,
                        blend: None,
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
        Self {
            layout,
            sdr_format,
            sdr_pipe: mk(sdr_format),
            hdr_format,
            hdr_pipe: hdr_format.map(mk),
        }
    }

    pub(super) fn record_mip_chain(
        &self,
        device: &etalon::Device,
        encoder: &mut etalon::CommandEncoder,
        texture: &etalon::Texture,
        format: etalon::TextureFormat,
        mip_count: u32,
        sampler: &etalon::Sampler,
    ) {
        let pipe = if self.hdr_format == Some(format) {
            self.hdr_pipe.as_ref().unwrap_or(&self.sdr_pipe)
        } else if format == self.sdr_format {
            &self.sdr_pipe
        } else {
            return;
        };
        for mip in 1..mip_count {
            let src_v = texture.create_view(&etalon::TextureViewDescriptor {
                base_mip_level: mip - 1,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let dst_v = texture.create_view(&etalon::TextureViewDescriptor {
                base_mip_level: mip,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
                label: Some("portal-refraction-mip-bg"),
                layout: &self.layout,
                entries: &[
                    etalon::BindGroupEntry {
                        binding: 0,
                        resource: etalon::BindingResource::TextureView(&src_v),
                    },
                    etalon::BindGroupEntry {
                        binding: 1,
                        resource: etalon::BindingResource::Sampler(sampler),
                    },
                ],
            });
            let mut rpass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("portal-refraction-mip-pass"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: &dst_v,
                    depth_slice: None,
                    resolve_target: None,
                    ops: etalon::Operations {
                        load: etalon::LoadOp::Clear(etalon::Color::BLACK),
                        store: etalon::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: None,
            });
            rpass.set_pipeline(pipe);
            rpass.set_bind_group(0, &bg, &[]);
            rpass.draw(0..3, 0..1);
        }
    }
}

pub(crate) struct Sota16PassesGpu {
    pub(crate) sdr_format: etalon::TextureFormat,
    pub(crate) hdr_format: Option<etalon::TextureFormat>,
    pub(crate) wind_field: Option<WindFieldGpu>,
    pub(crate) volumetric_fog: Option<VolumetricFogGpu>,
    pub(crate) refraction_glass: Option<RefractionGlassGpu>,
    pub(crate) mip_downsample: Option<MipDownsampleCache>,
    pub(crate) tile_emf_ring0: Option<TileEmfRing0Gpu>,
    pub(crate) plenum_holo: Option<PlenumHoloRaymarchGpu>,
    pub(crate) post_optics: PostOpticsRuntimeGpu,
    pub(crate) readback_pool: ReadbackStagingPool,
    pub(crate) encoder_guard: FrameEncoderBudgetGuard,
    pub(crate) frame_index: u64,
    pub(crate) anvil_knobs: Option<etalon_render::EtalonTierKnobSet>,
    pub(crate) anvil_summary: Option<etalon_render::AnvilTraceSummary>,
    pub(crate) off_axis_frustum: Option<etalon_render::OffAxisFrustum>,
    pub(crate) cluster_sync_telemetry: Option<serde_json::Value>,
}

impl Sota16PassesGpu {
    pub(crate) fn new(
        device: &etalon::Device,
        queue: &etalon::Queue,
        width: u32,
        height: u32,
        sdr_format: etalon::TextureFormat,
        hdr_format: Option<etalon::TextureFormat>,
    ) -> Self {
        // 3 persistent slots x 20 KiB = 60 KiB <= 64 KiB budget ceiling.
        let readback_pool = ReadbackStagingPool::new(
            device,
            ReadbackPoolConfig {
                slot_capacity_bytes: 20 * 1024,
            },
        )
        .expect("60 KiB 3-slot ReadbackStagingPool must fit under 64 KiB ceiling");
        Self {
            sdr_format,
            hdr_format,
            wind_field: None,
            volumetric_fog: None,
            refraction_glass: None,
            mip_downsample: None,
            tile_emf_ring0: None,
            plenum_holo: None,
            post_optics: PostOpticsRuntimeGpu::new(
                device, queue, width, height, sdr_format, hdr_format,
            ),
            readback_pool,
            encoder_guard: FrameEncoderBudgetGuard::new(),
            frame_index: 0,
            anvil_knobs: None,
            anvil_summary: None,
            off_axis_frustum: None,
            cluster_sync_telemetry: None,
        }
    }

    pub(crate) fn ensure_wind_field(&mut self, device: &etalon::Device) -> &mut WindFieldGpu {
        self.wind_field
            .get_or_insert_with(|| WindFieldGpu::new(device))
    }

    pub(crate) fn ensure_volumetric_fog(
        &mut self,
        device: &etalon::Device,
    ) -> &mut VolumetricFogGpu {
        let sdr = self.sdr_format;
        let hdr = self.hdr_format;
        self.volumetric_fog
            .get_or_insert_with(|| VolumetricFogGpu::new(device, sdr, hdr))
    }

    pub(crate) fn ensure_refraction_glass(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
    ) -> &mut RefractionGlassGpu {
        let sdr = self.sdr_format;
        let hdr = self.hdr_format;
        self.refraction_glass
            .get_or_insert_with(|| RefractionGlassGpu::new(device, queue, sdr, hdr))
    }

    pub(crate) fn ensure_mip_downsample(
        &mut self,
        device: &etalon::Device,
    ) -> &mut MipDownsampleCache {
        let sdr = self.sdr_format;
        let hdr = self.hdr_format;
        self.mip_downsample
            .get_or_insert_with(|| MipDownsampleCache::new(device, sdr, hdr))
    }

    pub(crate) fn begin_frame(&mut self) {
        self.frame_index = self.frame_index.saturating_add(1);
        self.encoder_guard.begin_frame(self.frame_index);
    }

    /// Copies a compact GPU reduction (`<= 20 KiB`) through the persistent 3-slot
    /// `ReadbackStagingPool` (zero per-frame `create_buffer`, rejects full-frame readbacks).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn readback_compact_blocking(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        src_buf: &etalon::Buffer,
        src_offset: u64,
        byte_len: u64,
        channel: ReadbackChannelKind,
    ) -> Result<Vec<u8>, String> {
        let mut enc = device.create_command_encoder(&etalon::CommandEncoderDescriptor {
            label: Some("portal-compact-pool-readback"),
        });
        let slot = self
            .readback_pool
            .record_copy_from_gpu(
                &mut enc,
                src_buf,
                src_offset,
                byte_len,
                self.frame_index,
                channel,
            )
            .map_err(|e| format!("ReadbackStagingPool rejected copy: {e:?}"))?;
        queue.submit(Some(enc.finish()));
        finish_pool_slot_blocking(device, &mut self.readback_pool, slot, byte_len)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn readback_froxel_column(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        x: u32,
        y: u32,
    ) -> Result<Vec<[f32; 4]>, String> {
        self.volumetric_fog
            .as_ref()
            .ok_or_else(|| "froxel volumetric fog not allocated".to_string())?
            .readback_column(
                device,
                queue,
                &mut self.readback_pool,
                self.frame_index,
                x,
                y,
            )
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn finish_pool_slot_blocking(
    device: &etalon::Device,
    pool: &mut ReadbackStagingPool,
    slot: usize,
    byte_len: u64,
) -> Result<Vec<u8>, String> {
    pool.ring_mut()
        .mark_mapping_pending(slot)
        .map_err(|e| format!("pool transition error: {e:?}"))?;
    let buf = pool
        .slot_buffer(slot)
        .map_err(|e| format!("pool slot buffer error: {e:?}"))?;
    let slice = buf.slice(0..byte_len);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(etalon::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    let _ = device.poll(etalon::PollType::wait_indefinitely());
    match rx
        .recv()
        .map_err(|e| format!("pool readback channel closed: {e}"))?
    {
        Ok(()) => {
            let view = slice
                .get_mapped_range()
                .map_err(|e| format!("pool readback mapped range error: {e:?}"))?;
            let bytes = view.to_vec();
            drop(view);
            buf.unmap();
            pool.ring_mut()
                .mark_ready(slot)
                .map_err(|e| format!("pool mark_ready error: {e:?}"))?;
            let _ = pool
                .ring_mut()
                .release_slot(slot)
                .map_err(|e| format!("pool release error: {e:?}"))?;
            Ok(bytes)
        }
        Err(e) => {
            let _ = pool.ring_mut().abort_slot(slot);
            Err(format!("pool map_async failed: {e:?}"))
        }
    }
}

impl PortalGpu {
    /// Returns live `ReadbackStagingPool` telemetry (`total_pool_bytes <= 64 KiB`,
    /// `buffer_allocations_after_warmup == 0`).
    pub fn readback_pool_telemetry(&self) -> ReadbackPoolTelemetry {
        self.sota16.readback_pool.telemetry()
    }

    /// Returns the recorded `encoder_count_per_frame` for the last rendered frame (`<= 2`).
    pub fn last_encoder_count_per_frame(&self) -> u32 {
        self.sota16.encoder_guard.encoder_count_per_frame()
    }
}

impl super::refraction_glass::GlassCameraUniformGpu {
    #[allow(dead_code)]
    pub(crate) fn from_camera(
        cam: &crate::render::camera::CameraState,
        width: u32,
        height: u32,
    ) -> Self {
        Self::from_camera_ext(
            cam,
            &crate::render::portal_camera_ext::ExtendedCameraSettings::default(),
            width,
            height,
        )
    }

    pub(crate) fn from_camera_ext(
        cam: &crate::render::camera::CameraState,
        ext: &crate::render::portal_camera_ext::ExtendedCameraSettings,
        width: u32,
        height: u32,
    ) -> Self {
        let aspect = width as f32 / height.max(1) as f32;
        let vp = crate::render::portal_camera_ext::effective_view_projection(cam, ext, aspect);
        let view = crate::render::portal_camera_ext::effective_view_matrix(cam, ext);
        let (eye, _fwd, _up, _tgt) =
            crate::render::portal_camera_ext::effective_eye_forward_up_target(cam, ext);
        let sun = cam.sun_dir;
        let eff_near = ext.effective_near_plane(cam);
        let eff_far = ext.far_plane.max(eff_near * 4.0 + 10.0);
        Self {
            view_projection: vp,
            view,
            eye_and_near: [eye[0], eye[1], eye[2], eff_near],
            viewport_and_far: [
                width as f32,
                height as f32,
                1.0 / (width.max(1) as f32),
                eff_far,
            ],
            sun_dir_radiance: [sun[0], sun[1], sun[2], cam.sun_intensity.max(0.5)],
            sky_ambient_mips: [0.35, 0.45, 0.62, 4.0],
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn readback_compact_via_pool(
    pool: &mut ReadbackStagingPool,
    frame_index: u64,
    device: &etalon::Device,
    queue: &etalon::Queue,
    src_buf: &etalon::Buffer,
    src_offset: u64,
    byte_len: u64,
    channel: ReadbackChannelKind,
) -> Result<Vec<u8>, String> {
    let mut enc = device.create_command_encoder(&etalon::CommandEncoderDescriptor {
        label: Some("portal-compact-pool-readback"),
    });
    let slot = pool
        .record_copy_from_gpu(
            &mut enc,
            src_buf,
            src_offset,
            byte_len,
            frame_index,
            channel,
        )
        .map_err(|e| format!("ReadbackStagingPool rejected copy: {e:?}"))?;
    queue.submit(Some(enc.finish()));
    finish_pool_slot_blocking(device, pool, slot, byte_len)
}
