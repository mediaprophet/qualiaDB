// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Output Adaptation (`output_adaptation_out01_06.wgsl`) runtime:
//! executes `ObserverLensUniform` (Modes 0..=5), 3D LUT color grading, and post-LUT
//! `OUT-05` Harding `< 3.0 Hz` temporal flash regulation directly on GPU (`4/14` WebGL2 TUs).

use crate::gpu_context::{global_vram_ledger, VramReservation, VramResourceClass};
use etalon::util::DeviceExt;
use etalon_render::output_adaptation::{
    OutputAdaptationMode, OutputAdaptationUniforms, OutputTonemapCurve, OUTPUT_ADAPTATION_WGSL,
    OUTPUT_FLAG_ENABLE_DITHER,
};
use etalon_render::{ObserverLensMode, ObserverLensUniform};

struct OutputAdaptTargets {
    width: u32,
    height: u32,
    format: etalon::TextureFormat,
    prev_tex: etalon::Texture,
    prev_view: etalon::TextureView,
    scratch_tex: etalon::Texture,
    scratch_view: etalon::TextureView,
    aux_tex: etalon::Texture,
    aux_view: etalon::TextureView,
    _reservation: VramReservation<'static>,
    has_prev: bool,
}

pub(super) struct OutputAdaptGpu {
    layout: etalon::BindGroupLayout,
    pipe: etalon::RenderPipeline,
    params_buf: etalon::Buffer,
    lens_buf: etalon::Buffer,
    _lut_tex: etalon::Texture,
    lut_view: etalon::TextureView,
    _lut_reservation: VramReservation<'static>,
    sampler: etalon::Sampler,
    targets: Option<OutputAdaptTargets>,
    pub(super) params: OutputAdaptationUniforms,
    pub(super) lens: ObserverLensUniform,
    pub(super) enabled: bool,
    pub(super) harding_enabled: bool,
    pub(super) harding_readback: Option<super::harding_readback::HardingReadbackGpu>,
    frame_counter: u32,
}

impl OutputAdaptGpu {
    pub(super) fn new(
        device: &etalon::Device,
        queue: &etalon::Queue,
        width: u32,
        height: u32,
        sdr_format: etalon::TextureFormat,
    ) -> Result<Self, String> {
        let frag = etalon::ShaderStages::FRAGMENT;
        let tex2d = |binding| etalon::BindGroupLayoutEntry {
            binding,
            visibility: frag,
            ty: etalon::BindingType::Texture {
                sample_type: etalon::TextureSampleType::Float { filterable: true },
                view_dimension: etalon::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let tex3d = |binding| etalon::BindGroupLayoutEntry {
            binding,
            visibility: frag,
            ty: etalon::BindingType::Texture {
                sample_type: etalon::TextureSampleType::Float { filterable: true },
                view_dimension: etalon::TextureViewDimension::D3,
                multisampled: false,
            },
            count: None,
        };
        let ubo = |binding| etalon::BindGroupLayoutEntry {
            binding,
            visibility: frag,
            ty: etalon::BindingType::Buffer {
                ty: etalon::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let samp = etalon::BindGroupLayoutEntry {
            binding: 0,
            visibility: frag,
            ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
            count: None,
        };
        let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-output-adapt-layout"),
            entries: &[samp, tex2d(1), tex2d(2), ubo(3), ubo(5), tex2d(6), tex3d(7)],
        });
        let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-output-adapt-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-output-adapt-shader"),
            source: etalon::ShaderSource::Wgsl(OUTPUT_ADAPTATION_WGSL.into()),
        });
        let pipe = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("portal-output-adapt-pipe"),
            layout: Some(&pl),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("vs_output_adaptation"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("fs_output_adaptation"),
                compilation_options: Default::default(),
                targets: &[Some(etalon::ColorTargetState {
                    format: sdr_format,
                    blend: None,
                    write_mask: etalon::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let params = OutputAdaptationUniforms::from_viewport(
            OutputAdaptationMode::Out01Rec2020Hdr,
            width,
            height,
        )
        .with_color_flags(OUTPUT_FLAG_ENABLE_DITHER)
        .with_tonemap(OutputTonemapCurve::Agx);
        let lens = ObserverLensUniform::for_mode(ObserverLensMode::HumanPhotopic);
        let params_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-oa-params"),
            contents: bytemuck::bytes_of(&params),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let lens_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-oa-observer-lens"),
            contents: bytemuck::bytes_of(&lens),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let (lut_tex, lut_view, lut_reservation) = create_identity_lut_3d(device, queue, 8)?;
        let sampler = device.create_sampler(&etalon::SamplerDescriptor {
            label: Some("portal-oa-linear-clamp"),
            address_mode_u: etalon::AddressMode::ClampToEdge,
            address_mode_v: etalon::AddressMode::ClampToEdge,
            address_mode_w: etalon::AddressMode::ClampToEdge,
            mag_filter: etalon::FilterMode::Linear,
            min_filter: etalon::FilterMode::Linear,
            mipmap_filter: etalon::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        Ok(Self {
            layout,
            pipe,
            params_buf,
            lens_buf,
            _lut_tex: lut_tex,
            lut_view,
            _lut_reservation: lut_reservation,
            sampler,
            targets: None,
            params,
            lens,
            enabled: false,
            harding_enabled: false,
            harding_readback: None,
            frame_counter: 0,
        })
    }

    pub(super) fn is_active(&self) -> bool {
        self.enabled || self.harding_enabled
    }

    pub(super) fn reset_harding_history(&mut self) {
        if let Some(t) = self.targets.as_mut() {
            t.has_prev = false;
        }
    }

    fn ensure_targets(
        &mut self,
        device: &etalon::Device,
        width: u32,
        height: u32,
        format: etalon::TextureFormat,
    ) -> Result<(), String> {
        if self
            .targets
            .as_ref()
            .is_some_and(|t| t.width == width && t.height == height && t.format == format)
        {
            return Ok(());
        }
        // Release previous reservation before admitting resized targets.
        self.targets = None;
        let bpp = u64::from(format.block_copy_size(None).unwrap_or(8));
        let pixels = u64::from(width)
            .checked_mul(u64::from(height))
            .ok_or_else(|| "output_adapt target pixel count overflow".to_string())?;
        let target_bytes = pixels
            .checked_mul(bpp.saturating_mul(2).saturating_add(4))
            .ok_or_else(|| "output_adapt target byte size overflow".to_string())?;
        let reservation = global_vram_ledger()
            .try_reserve_graphics(VramResourceClass::FrameTarget, target_bytes)
            .map_err(|e| format!("output_adapt target VRAM admission failed: {e}"))?;
        let mk = |label, fmt| {
            device.create_texture(&etalon::TextureDescriptor {
                label: Some(label),
                size: etalon::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: etalon::TextureDimension::D2,
                format: fmt,
                usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let prev_tex = mk("portal-oa-prev-frame", format);
        let prev_view = prev_tex.create_view(&etalon::TextureViewDescriptor::default());
        let scratch_tex = mk("portal-oa-src-copy", format);
        let scratch_view = scratch_tex.create_view(&etalon::TextureViewDescriptor::default());
        let aux_tex = mk("portal-oa-aux-emf", etalon::TextureFormat::Rgba8Unorm);
        let aux_view = aux_tex.create_view(&etalon::TextureViewDescriptor::default());
        self.targets = Some(OutputAdaptTargets {
            width,
            height,
            format,
            prev_tex,
            prev_view,
            scratch_tex,
            scratch_view,
            aux_tex,
            aux_view,
            _reservation: reservation,
            has_prev: false,
        });
        Ok(())
    }

    pub(super) fn upload_aux_emf_rgba8(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        width: u32,
        height: u32,
        format: etalon::TextureFormat,
        rgba8: &[u8],
    ) -> Result<(), String> {
        let expected = (width as usize) * (height as usize) * 4;
        if rgba8.len() != expected {
            return Err(format!("aux EMF buffer len {} != expected {expected}", rgba8.len()));
        }
        self.ensure_targets(device, width, height, format)?;
        if let Some(t) = self.targets.as_ref() {
            queue.write_texture(
                t.aux_tex.as_image_copy(),
                rgba8,
                etalon::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 4),
                    rows_per_image: Some(height),
                },
                etalon::Extent3d { width, height, depth_or_array_layers: 1 },
            );
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        linear_hdr_src: Option<&etalon::TextureView>,
        target_tex: &etalon::Texture,
        target_view: &etalon::TextureView,
    ) -> bool {
        if !self.is_active() {
            return false;
        }
        let w = target_tex.width();
        let h = target_tex.height();
        let fmt = target_tex.format();
        if let Err(err) = self.ensure_targets(device, w, h, fmt) {
            log::warn!("output_adapt target allocation refused: {err}");
            return false;
        }
        let Some(targets) = self.targets.as_mut() else {
            return false;
        };
        let ext = etalon::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let can_copy_target = target_tex.usage().contains(etalon::TextureUsages::COPY_SRC);
        let (src_view, tonemap_curve) = if let Some(hdr_v) = linear_hdr_src {
            let curve = if self.lens.mode == ObserverLensMode::HumanPhotopic as u32 {
                OutputTonemapCurve::Agx
            } else {
                OutputTonemapCurve::Bypass
            };
            (hdr_v, curve)
        } else if can_copy_target {
            encoder.copy_texture_to_texture(target_tex.as_image_copy(), targets.scratch_tex.as_image_copy(), ext);
            (&targets.scratch_view, OutputTonemapCurve::Bypass)
        } else {
            return false;
        };
        if !targets.has_prev && can_copy_target {
            encoder.copy_texture_to_texture(target_tex.as_image_copy(), targets.prev_tex.as_image_copy(), ext);
        }
        let requested_mode = OutputAdaptationMode::from_u32(self.params.mode_flags[0]);
        let mode = match requested_mode {
            Some(OutputAdaptationMode::Out06WebGl2Atlas) => OutputAdaptationMode::Out06WebGl2Atlas,
            Some(OutputAdaptationMode::Out07MultiFrustumDisplay) => OutputAdaptationMode::Out07MultiFrustumDisplay,
            _ if self.harding_enabled && targets.has_prev => OutputAdaptationMode::Out05HardingTemporal,
            _ => OutputAdaptationMode::Out01Rec2020Hdr,
        };
        self.frame_counter = self.frame_counter.wrapping_add(1);
        self.params = self.params.with_tonemap(tonemap_curve);
        self.params.mode_flags[0] = mode.as_u32();
        self.params.exposure_dither_nits_frame[3] = self.frame_counter as f32;
        self.params.viewport_px_inv = [w as f32, h as f32, 1.0 / (w.max(1) as f32), 1.0 / (h.max(1) as f32)];
        queue.write_buffer(&self.params_buf, 0, bytemuck::bytes_of(&self.params));
        queue.write_buffer(&self.lens_buf, 0, bytemuck::bytes_of(&self.lens));
        let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-oa-bind"),
            layout: &self.layout,
            entries: &[
                etalon::BindGroupEntry { binding: 0, resource: etalon::BindingResource::Sampler(&self.sampler) },
                etalon::BindGroupEntry { binding: 1, resource: etalon::BindingResource::TextureView(src_view) },
                etalon::BindGroupEntry { binding: 2, resource: etalon::BindingResource::TextureView(&targets.prev_view) },
                etalon::BindGroupEntry { binding: 3, resource: self.params_buf.as_entire_binding() },
                etalon::BindGroupEntry { binding: 5, resource: self.lens_buf.as_entire_binding() },
                etalon::BindGroupEntry { binding: 6, resource: etalon::BindingResource::TextureView(&targets.aux_view) },
                etalon::BindGroupEntry { binding: 7, resource: etalon::BindingResource::TextureView(&self.lut_view) },
            ],
        });
        {
            let mut rpass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("portal-output-adaptation-out01-06"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: etalon::Operations { load: etalon::LoadOp::Clear(etalon::Color::BLACK), store: etalon::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: None,
            });
            rpass.set_pipeline(&self.pipe);
            rpass.set_bind_group(0, &bg, &[]);
            rpass.draw(0..3, 0..1);
        }
        if self.harding_enabled {
            let hr = self
                .harding_readback
                .get_or_insert_with(|| super::harding_readback::HardingReadbackGpu::new(device));
            hr.record_downsample_and_copy(device, encoder, src_view, &self.sampler);
        }
        if can_copy_target {
            encoder.copy_texture_to_texture(target_tex.as_image_copy(), targets.prev_tex.as_image_copy(), ext);
            targets.has_prev = true;
        }
        true
    }

    pub(super) fn arm_harding_after_submit(&mut self) {
        if let Some(hr) = self.harding_readback.as_mut() {
            hr.arm_after_submit();
        }
    }

    pub(super) fn poll_harding_16x16_rgba8(&mut self, device: &etalon::Device) -> Option<Vec<u8>> {
        self.harding_enabled = true;
        self.harding_readback
            .as_mut()
            .and_then(|hr| hr.poll_latest_rgba8(device))
    }
}

fn create_identity_lut_3d(
    device: &etalon::Device,
    queue: &etalon::Queue,
    dim: u32,
) -> Result<(etalon::Texture, etalon::TextureView, VramReservation<'static>), String> {
    let bytes = u64::from(dim)
        .checked_mul(u64::from(dim))
        .and_then(|v| v.checked_mul(u64::from(dim)))
        .and_then(|v| v.checked_mul(4))
        .ok_or_else(|| "output_adapt LUT size overflow".to_string())?;
    let reservation = global_vram_ledger()
        .try_reserve_graphics(VramResourceClass::FrameTarget, bytes)
        .map_err(|e| format!("output_adapt LUT VRAM admission failed: {e}"))?;
    let mut data = Vec::with_capacity((dim * dim * dim * 4) as usize);
    let denom = dim.saturating_sub(1).max(1) as f32;
    for b in 0..dim {
        for g in 0..dim {
            for r in 0..dim {
                data.push(((r as f32 / denom) * 255.0).round() as u8);
                data.push(((g as f32 / denom) * 255.0).round() as u8);
                data.push(((b as f32 / denom) * 255.0).round() as u8);
                data.push(255u8);
            }
        }
    }
    let size = etalon::Extent3d { width: dim, height: dim, depth_or_array_layers: dim };
    let tex = device.create_texture(&etalon::TextureDescriptor {
        label: Some("portal-lut-3d-identity"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: etalon::TextureDimension::D3,
        format: etalon::TextureFormat::Rgba8Unorm,
        usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        tex.as_image_copy(),
        &data,
        etalon::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(dim * 4), rows_per_image: Some(dim) },
        size,
    );
    let view = tex.create_view(&etalon::TextureViewDescriptor::default());
    Ok((tex, view, reservation))
}
