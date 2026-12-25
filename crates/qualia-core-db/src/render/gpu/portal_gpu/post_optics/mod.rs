//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-16 Optical Post-Stack Runtime:
//! - Halton (2, 3) sub-pixel TAA jitter + 3x3 variance clip gamma + tier-gated AMD CAS
//! - 256-bin GPU compute Auto-Exposure histogram (`auto_exposure_histogram.wgsl`)
//! - Output Adaptation (`output_adaptation_out01_06.wgsl`) with `ObserverLensUniform` (Modes 0..=5)
//!   and post-LUT `OUT-05` Harding `< 3.0 Hz` temporal flash regulation (`output_adapt.rs`).

mod output_adapt;

use super::super::PortalGpu;
use etalon::util::DeviceExt;
#[cfg(not(target_arch = "wasm32"))]
use etalon_render::ReadbackChannelKind;
use etalon_render::{
    cas_sharpness_for_tier, halton_jitter_2_3, AutoExposureSummaryGpu, AutoExposureUniform,
    ObserverLensMode, ObserverLensUniform, PostOpticsUniform, AUTO_EXPOSURE_HISTOGRAM_WGSL,
};
use output_adapt::OutputAdaptGpu;

/// Pass telemetry recorded into `RenderPassTrace` for `post_optics_pass`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PostOpticsPassSummary {
    pub draws: u64,
    pub auto_exposure_dispatches: u64,
    pub observer_lens_mode: u32,
    pub harding_active: bool,
}

pub(crate) struct PostOpticsRuntimeGpu {
    ae_layout: Option<etalon::BindGroupLayout>,
    ae_build_pipe: Option<etalon::ComputePipeline>,
    ae_reduce_pipe: Option<etalon::ComputePipeline>,
    ae_uniform_buf: etalon::Buffer,
    ae_hist_buf: etalon::Buffer,
    ae_summary_buf: etalon::Buffer,
    ae_uniform: AutoExposureUniform,
    ae_enabled: bool,
    po_uniform: PostOpticsUniform,
    oa: Option<OutputAdaptGpu>,
    anvil_output_mode: u32,
    taa_jitter_enabled: bool,
    taa_jitter_phases: u32,
    taa_frame_counter: u32,
    taa_variance_gamma: f32,
    taa_cas_sharpness: f32,
    last_summary: Option<PostOpticsPassSummary>,
}

impl PostOpticsRuntimeGpu {
    pub(crate) fn new(
        device: &etalon::Device,
        _queue: &etalon::Queue,
        width: u32,
        height: u32,
        _sdr_format: etalon::TextureFormat,
        _hdr_format: Option<etalon::TextureFormat>,
    ) -> Self {
        let compute_ok = device.limits().max_compute_workgroups_per_dimension > 0
            && device.limits().max_storage_buffers_per_shader_stage >= 2;
        let ae_uniform = AutoExposureUniform::default();
        let ae_uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-ae-uniform"),
            contents: bytemuck::bytes_of(&ae_uniform),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let ae_hist_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-ae-histogram-256"),
            size: 256 * 4,
            usage: if compute_ok {
                etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST
            } else {
                etalon::BufferUsages::COPY_DST
            },
            mapped_at_creation: false,
        });
        let ae_summary_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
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
            ae_layout: None,
            ae_build_pipe: None,
            ae_reduce_pipe: None,
            ae_uniform_buf,
            ae_hist_buf,
            ae_summary_buf,
            ae_uniform,
            ae_enabled: false,
            po_uniform: PostOpticsUniform::default_for_viewport(width, height, 3),
            oa: None,
            anvil_output_mode: 0,
            taa_jitter_enabled: false,
            taa_jitter_phases: 8,
            taa_frame_counter: 0,
            taa_variance_gamma: 1.35,
            taa_cas_sharpness: 0.0,
            last_summary: None,
        }
    }

    fn ensure_ae_pipelines(&mut self, device: &etalon::Device) {
        if self.ae_build_pipe.is_some() {
            return;
        }
        let compute_ok = device.limits().max_compute_workgroups_per_dimension > 0
            && device.limits().max_storage_buffers_per_shader_stage >= 2;
        if !compute_ok {
            return;
        }
        let cs = etalon::ShaderStages::COMPUTE;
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
                etalon::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: cs,
                    ty: etalon::BindingType::Buffer {
                        ty: etalon::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: cs,
                    ty: etalon::BindingType::Buffer {
                        ty: etalon::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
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
        let bp = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
            label: Some("portal-ae-build"),
            layout: Some(&pl),
            module: &sh,
            entry_point: Some("cs_build_histogram"),
            compilation_options: Default::default(),
            cache: None,
        });
        let rp = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
            label: Some("portal-ae-reduce"),
            layout: Some(&pl),
            module: &sh,
            entry_point: Some("cs_reduce_exposure"),
            compilation_options: Default::default(),
            cache: None,
        });
        self.ae_layout = Some(layout);
        self.ae_build_pipe = Some(bp);
        self.ae_reduce_pipe = Some(rp);
    }

    fn ensure_output_adapt(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        width: u32,
        height: u32,
        sdr_format: etalon::TextureFormat,
    ) -> &mut OutputAdaptGpu {
        let anvil_mode = self.anvil_output_mode;
        self.oa.get_or_insert_with(|| {
            let mut oa = OutputAdaptGpu::new(device, queue, width, height, sdr_format);
            oa.params.mode_flags[0] = anvil_mode;
            oa
        })
    }

    pub(crate) fn current_jitter_px(&self) -> [f32; 2] {
        if !self.taa_jitter_enabled {
            return [0.0, 0.0];
        }
        halton_jitter_2_3(self.taa_frame_counter, self.taa_jitter_phases).unwrap_or([0.0, 0.0])
    }

    pub(crate) fn advance_taa_frame(&mut self) {
        if self.taa_jitter_enabled {
            self.taa_frame_counter = self.taa_frame_counter.wrapping_add(1);
        }
    }

    pub(crate) fn apply_anvil_output_mode(&mut self, output_mode: u32, rig_locked_exposure: bool) {
        self.anvil_output_mode = output_mode;
        if let Some(oa) = self.oa.as_mut() {
            oa.params.mode_flags[0] = output_mode;
        }
        if rig_locked_exposure {
            self.ae_enabled = false;
        }
    }

    pub(crate) fn configure_taa_jitter(
        &mut self,
        enabled: bool,
        phase_count: u32,
        variance_gamma: f32,
        cas_sharpness: f32,
        tier_level: u8,
    ) {
        self.taa_jitter_enabled = enabled;
        self.taa_jitter_phases = if phase_count == 16 { 16 } else { 8 };
        self.taa_variance_gamma = variance_gamma.clamp(1.25, 1.5);
        self.taa_cas_sharpness = cas_sharpness_for_tier(cas_sharpness, tier_level);
        if !enabled {
            self.taa_frame_counter = 0;
        }
    }

    /// Returns `(variance_gamma, cas_sharpness, motion_unjitter_px)` for `TemporalResolveGpu`.
    /// Note: `PortalGpu::record_temporal_producers` computes motion vectors from unjittered
    /// view-projection matrices, so `motion_unjitter_px` is `[0.0, 0.0]`.
    pub(crate) fn taa_tuning(&self) -> (f32, f32, [f32; 2]) {
        (self.taa_variance_gamma, self.taa_cas_sharpness, [0.0, 0.0])
    }

    pub(crate) fn output_adapt_active(&self) -> bool {
        self.oa.as_ref().is_some_and(OutputAdaptGpu::is_active)
    }

    pub(crate) fn record_auto_exposure(
        &self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        hdr_view: &etalon::TextureView,
        width: u32,
        height: u32,
    ) -> u64 {
        if !self.ae_enabled {
            return 0;
        }
        let (Some(layout), Some(bp), Some(rp)) = (
            self.ae_layout.as_ref(),
            self.ae_build_pipe.as_ref(),
            self.ae_reduce_pipe.as_ref(),
        ) else {
            return 0;
        };
        queue.write_buffer(
            &self.ae_uniform_buf,
            0,
            bytemuck::bytes_of(&self.ae_uniform),
        );
        let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-ae-bind"),
            layout,
            entries: &[
                etalon::BindGroupEntry {
                    binding: 0,
                    resource: self.ae_uniform_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 1,
                    resource: etalon::BindingResource::TextureView(hdr_view),
                },
                etalon::BindGroupEntry {
                    binding: 2,
                    resource: self.ae_hist_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 3,
                    resource: self.ae_summary_buf.as_entire_binding(),
                },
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

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_output_adaptation(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        linear_hdr_src: Option<&etalon::TextureView>,
        target_tex: &etalon::Texture,
        target_view: &etalon::TextureView,
        aov_is_beauty: bool,
        ae_dispatches: u64,
    ) -> Option<PostOpticsPassSummary> {
        let _ = &self.po_uniform;
        if !aov_is_beauty {
            return None;
        }
        let (ran_oa, lens_mode, harding_active) = if let Some(oa) = self.oa.as_mut() {
            (
                oa.record(
                    device,
                    queue,
                    encoder,
                    linear_hdr_src,
                    target_tex,
                    target_view,
                ),
                oa.lens.mode,
                oa.harding_enabled,
            )
        } else {
            (false, ObserverLensMode::HumanPhotopic as u32, false)
        };
        if !ran_oa && ae_dispatches == 0 {
            return None;
        }
        let summary = PostOpticsPassSummary {
            draws: if ran_oa { 1 } else { 0 },
            auto_exposure_dispatches: ae_dispatches,
            observer_lens_mode: lens_mode,
            harding_active,
        };
        self.last_summary = Some(summary);
        Some(summary)
    }
}

impl PortalGpu {
    /// Configures Halton (2, 3) sub-pixel TAA jitter, 3x3 variance clip gamma, and AMD CAS sharpness.
    pub fn configure_taa_post(
        &mut self,
        jitter_enabled: bool,
        phase_count: u32,
        variance_gamma: f32,
        cas_sharpness: f32,
        tier_level: u8,
    ) {
        self.sota16.post_optics.configure_taa_jitter(
            jitter_enabled,
            phase_count,
            variance_gamma,
            cas_sharpness,
            tier_level,
        );
    }

    /// Configures `FaunaSensoriumProfile` / `AssistiveCrossSpectrumLens` (`ObserverLensUniform`)
    /// and optional post-LUT `OUT-05` Harding `< 3.0 Hz` temporal flash regulation.
    pub fn configure_observer_lens(
        &mut self,
        lens: ObserverLensUniform,
        harding_enabled: bool,
        dt_sec: f32,
        max_flash_hz: f32,
    ) -> Result<(), String> {
        lens.validate()
            .map_err(|e| format!("invalid ObserverLensUniform: {e:?}"))?;
        let enabled = lens.mode != ObserverLensMode::HumanPhotopic as u32
            || lens.stokes_display_params[3] > 1.0e-4;
        if !enabled && !harding_enabled && self.sota16.post_optics.oa.is_none() {
            return Ok(());
        }
        let oa = self.sota16.post_optics.ensure_output_adapt(
            &self.device,
            &self.queue,
            self.width,
            self.height,
            self.color_format,
        );
        oa.lens = lens;
        oa.enabled = enabled;
        oa.harding_enabled = harding_enabled;
        oa.params.harding_and_atlas_params[0] = dt_sec.max(1.0 / 240.0);
        oa.params.harding_and_atlas_params[1] = max_flash_hz.clamp(0.5, 2.95);
        Ok(())
    }

    /// Uploads packed auxiliary EMF channels (`R=UV, G=LWIR_norm, B=DoLP, A=AoLP_or_aux`) for
    /// GPU `ObserverLensUniform` rendering.
    pub fn upload_observer_lens_aux_rgba8(&mut self, rgba8: &[u8]) -> Result<(), String> {
        let oa = self.sota16.post_optics.ensure_output_adapt(
            &self.device,
            &self.queue,
            self.width,
            self.height,
            self.color_format,
        );
        oa.upload_aux_emf_rgba8(
            &self.device,
            &self.queue,
            self.width,
            self.height,
            self.color_format,
            rgba8,
        )
    }

    /// Resets the `OUT-05` Harding previous-frame history texture (e.g., on camera cut).
    pub fn reset_harding_history(&mut self) {
        if let Some(oa) = self.sota16.post_optics.oa.as_mut() {
            oa.reset_harding_history();
        }
    }

    /// Enables or disables the 256-bin compute auto-exposure histogram pass.
    pub fn set_auto_exposure_enabled(
        &mut self,
        enabled: bool,
        uniform: AutoExposureUniform,
    ) -> Result<(), String> {
        uniform
            .validate()
            .map_err(|e| format!("invalid AutoExposureUniform: {e:?}"))?;
        if enabled {
            self.sota16.post_optics.ensure_ae_pipelines(&self.device);
        }
        self.sota16.post_optics.ae_enabled = enabled;
        self.sota16.post_optics.ae_uniform = uniform;
        Ok(())
    }

    /// Reads back the 16-byte `AutoExposureSummaryGpu` strictly via `ReadbackStagingPool`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn readback_auto_exposure_summary(&mut self) -> Result<AutoExposureSummaryGpu, String> {
        let bytes = super::sota16_bundle::readback_compact_via_pool(
            &mut self.sota16.readback_pool,
            self.sota16.frame_index,
            &self.device,
            &self.queue,
            &self.sota16.post_optics.ae_summary_buf,
            0,
            16,
            ReadbackChannelKind::AutoExposureStats,
        )?;
        Ok(bytemuck::pod_read_unaligned(&bytes))
    }
}
