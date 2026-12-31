// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Optical Post-Stack Runtime: Halton (2,3) TAA jitter, 256-bin Auto-Exposure histogram,
//! `post_optics.wgsl` (`optics_pass.rs`), Diegetic/MSDF split (`diegetic_msdf.rs`), and
//! Output Adaptation (`output_adapt.rs`).

mod auto_exposure;
pub mod depth_mode;
pub mod diegetic_msdf;
mod harding_readback;
pub mod optics_pass;
mod output_adapt;

use super::super::PortalGpu;
use crate::gpu_context::{global_vram_ledger, VramReservation, VramResourceClass};
use auto_exposure::AutoExposureRuntimeGpu;
#[allow(unused_imports)]
pub use depth_mode::{linearize_depth_m, with_depth_mode, PostOpticsDepthMode};
#[allow(unused_imports)]
pub use diegetic_msdf::{DiegeticMsdfError, DiegeticMsdfPassSplit, DiegeticQuadLayer, MsdfOverlayLayer};
#[cfg(not(target_arch = "wasm32"))]
use etalon_render::ReadbackChannelKind;
use etalon_render::{
    cas_sharpness_for_tier, halton_jitter_2_3, AutoExposureSummaryGpu, AutoExposureUniform,
    ObserverLensMode, ObserverLensUniform, PostOpticsUniform,
};
pub use optics_pass::{PostOpticsInputs, PostOpticsPassGpu};
use output_adapt::OutputAdaptGpu;

/// Pass telemetry recorded into `RenderPassTrace` for `post_optics_pass`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PostOpticsPassSummary {
    pub draws: u64,
    pub auto_exposure_dispatches: u64,
    pub observer_lens_mode: u32,
    pub harding_active: bool,
}

type OpticsHdrTarget = (
    u32,
    u32,
    etalon::TextureFormat,
    etalon::Texture,
    etalon::TextureView,
    VramReservation<'static>,
);

pub(crate) struct PostOpticsRuntimeGpu {
    ae: AutoExposureRuntimeGpu,
    po_uniform: PostOpticsUniform,
    optics_enabled: bool,
    optics_hdr_tex: Option<OpticsHdrTarget>,
    optics_pass: Option<PostOpticsPassGpu>,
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
        Self {
            ae: AutoExposureRuntimeGpu::new(device),
            po_uniform: PostOpticsUniform::default_for_viewport(width, height, 3),
            optics_enabled: false,
            optics_hdr_tex: None,
            optics_pass: None,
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

    fn ensure_output_adapt(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        width: u32,
        height: u32,
        sdr_format: etalon::TextureFormat,
    ) -> Result<&mut OutputAdaptGpu, String> {
        if self.oa.is_none() {
            let mut oa = OutputAdaptGpu::new(device, queue, width, height, sdr_format)?;
            oa.params.mode_flags[0] = self.anvil_output_mode;
            self.oa = Some(oa);
        }
        Ok(self.oa.as_mut().expect("output_adapt initialized"))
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
            self.ae.enabled = false;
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
    pub(crate) fn taa_tuning(&self) -> (f32, f32, [f32; 2]) {
        (self.taa_variance_gamma, self.taa_cas_sharpness, [0.0, 0.0])
    }

    pub(crate) fn output_adapt_active(&self) -> bool {
        self.oa.as_ref().is_some_and(OutputAdaptGpu::is_active)
    }

    pub(crate) fn is_optics_active(&self) -> bool {
        self.optics_enabled && self.po_uniform.flags_and_aov[0] != 0
    }

    pub(crate) fn ensure_optics_hdr_view(
        &mut self,
        device: &etalon::Device,
        width: u32,
        height: u32,
        format: etalon::TextureFormat,
    ) -> Result<etalon::TextureView, String> {
        let (w, h) = (width.max(1), height.max(1));
        let recreate = self
            .optics_hdr_tex
            .as_ref()
            .is_none_or(|(tw, th, tf, _, _, _)| *tw != w || *th != h || *tf != format);
        if recreate {
            // Release prior reservation before reserving the resized target.
            self.optics_hdr_tex = None;
            let bpp = u64::from(format.block_copy_size(None).unwrap_or(8));
            let bytes = u64::from(w)
                .checked_mul(u64::from(h))
                .and_then(|px| px.checked_mul(bpp))
                .ok_or_else(|| "post-optics HDR target size overflow".to_string())?;
            let reservation = global_vram_ledger()
                .try_reserve_graphics(VramResourceClass::FrameTarget, bytes)
                .map_err(|e| format!("post-optics HDR target VRAM admission failed: {e}"))?;
            let tex = device.create_texture(&etalon::TextureDescriptor {
                label: Some("portal-post-optics-hdr-target"),
                size: etalon::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: etalon::TextureDimension::D2,
                format,
                usage: etalon::TextureUsages::RENDER_ATTACHMENT | etalon::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = tex.create_view(&etalon::TextureViewDescriptor::default());
            self.optics_hdr_tex = Some((w, h, format, tex, view, reservation));
        }
        Ok(self.optics_hdr_tex.as_ref().expect("optics hdr target").4.clone())
    }

    pub(crate) fn current_optics_uniform(&self) -> PostOpticsUniform {
        self.po_uniform
    }

    pub(crate) fn ensure_optics_pass(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        target_format: etalon::TextureFormat,
    ) -> Result<&PostOpticsPassGpu, String> {
        let rebuild = self
            .optics_pass
            .as_ref()
            .is_none_or(|p| p.target_format() != target_format);
        if rebuild {
            self.optics_pass = Some(PostOpticsPassGpu::new(device, queue, target_format)?);
        }
        Ok(self.optics_pass.as_ref().expect("optics pass initialized"))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_post_optics_pass(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        uniform: &PostOpticsUniform,
        inputs: PostOpticsInputs<'_>,
        target_format: etalon::TextureFormat,
        target_view: &etalon::TextureView,
    ) -> Result<(), String> {
        self.po_uniform = *uniform;
        let pass = self.ensure_optics_pass(device, queue, target_format)?;
        pass.record_post_optics_pass(device, queue, encoder, uniform, inputs, target_view)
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
        self.ae.record(device, queue, encoder, hdr_view, width, height)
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
        if !aov_is_beauty {
            return None;
        }
        let (ran_oa, lens_mode, harding_active) = if let Some(oa) = self.oa.as_mut() {
            (oa.record(device, queue, encoder, linear_hdr_src, target_tex, target_view), oa.lens.mode, oa.harding_enabled)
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

    pub(crate) fn arm_pending_harding_readback(&mut self) {
        if let Some(oa) = self.oa.as_mut() {
            oa.arm_harding_after_submit();
        }
    }
}

impl PortalGpu {
    /// Configures `post_optics.wgsl` (`MotionBlur -> DOF -> Bloom -> AutoExposure -> 3D LUT -> CAS`).
    pub fn configure_post_optics(&mut self, enabled: bool, uniform: PostOpticsUniform) -> Result<(), String> {
        uniform.validate().map_err(|e| format!("invalid PostOpticsUniform: {e:?}"))?;
        self.sota16.post_optics.optics_enabled = enabled;
        self.sota16.post_optics.po_uniform = uniform;
        if enabled {
            self.sota16.post_optics.ensure_optics_pass(&self.device, &self.queue, super::super::HDR_FORMAT)?;
        }
        Ok(())
    }

    /// Records `post_optics.wgsl`, preserving `PostOpticsDepthMode::AlreadyLinear` when supplied.
    #[allow(clippy::too_many_arguments)]
    pub fn record_post_optics_pass(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        uniform: &PostOpticsUniform,
        inputs: PostOpticsInputs<'_>,
        target_format: etalon::TextureFormat,
        target_view: &etalon::TextureView,
    ) -> Result<(), String> {
        let tuned = if uniform.flags_and_aov[3] == PostOpticsDepthMode::AlreadyLinear.as_u32() {
            *uniform
        } else {
            with_depth_mode(*uniform, PostOpticsDepthMode::from_reverse_z_infinite(self.camera_ext.reverse_z_infinite))
        };
        self.sota16.post_optics.record_post_optics_pass(&self.device, &self.queue, encoder, &tuned, inputs, target_format, target_view)
    }

    /// Configures Halton (2, 3) sub-pixel TAA jitter, 3x3 variance clip gamma, and AMD CAS sharpness.
    pub fn configure_taa_post(&mut self, jitter_enabled: bool, phase_count: u32, variance_gamma: f32, cas_sharpness: f32, tier_level: u8) {
        self.sota16.post_optics.configure_taa_jitter(jitter_enabled, phase_count, variance_gamma, cas_sharpness, tier_level);
    }

    /// Configures `ObserverLensUniform` and optional post-LUT `OUT-05` Harding `< 3.0 Hz` regulation.
    pub fn configure_observer_lens(&mut self, lens: ObserverLensUniform, harding_enabled: bool, dt_sec: f32, max_flash_hz: f32) -> Result<(), String> {
        lens.validate().map_err(|e| format!("invalid ObserverLensUniform: {e:?}"))?;
        let enabled = lens.mode != ObserverLensMode::HumanPhotopic as u32 || lens.stokes_display_params[3] > 1.0e-4;
        if !enabled && !harding_enabled && self.sota16.post_optics.oa.is_none() {
            return Ok(());
        }
        let oa = self.sota16.post_optics.ensure_output_adapt(&self.device, &self.queue, self.width, self.height, self.color_format)?;
        oa.lens = lens;
        oa.enabled = enabled;
        oa.harding_enabled = harding_enabled;
        oa.params.harding_and_atlas_params[0] = dt_sec.max(1.0 / 240.0);
        oa.params.harding_and_atlas_params[1] = max_flash_hz.clamp(0.5, 2.95);
        Ok(())
    }

    /// Uploads packed auxiliary EMF channels (`R=UV, G=LWIR_norm, B=DoLP, A=AoLP_or_aux`).
    pub fn upload_observer_lens_aux_rgba8(&mut self, rgba8: &[u8]) -> Result<(), String> {
        let oa = self.sota16.post_optics.ensure_output_adapt(&self.device, &self.queue, self.width, self.height, self.color_format)?;
        oa.upload_aux_emf_rgba8(&self.device, &self.queue, self.width, self.height, self.color_format, rgba8)
    }

    /// Resets the `OUT-05` Harding previous-frame history texture (e.g., on camera cut).
    pub fn reset_harding_history(&mut self) {
        if let Some(oa) = self.sota16.post_optics.oa.as_mut() {
            oa.reset_harding_history();
        }
    }

    /// Enables or disables the 256-bin compute auto-exposure histogram pass.
    pub fn set_auto_exposure_enabled(&mut self, enabled: bool, uniform: AutoExposureUniform) -> Result<(), String> {
        uniform.validate().map_err(|e| format!("invalid AutoExposureUniform: {e:?}"))?;
        if enabled {
            self.sota16.post_optics.ae.ensure_pipelines(&self.device);
        }
        self.sota16.post_optics.ae.enabled = enabled;
        self.sota16.post_optics.ae.uniform = uniform;
        Ok(())
    }

    /// Reads back the 16-byte `AutoExposureSummaryGpu` strictly via `ReadbackStagingPool`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn readback_auto_exposure_summary(&mut self) -> Result<AutoExposureSummaryGpu, String> {
        let bytes = super::sota16_bundle::readback_compact_via_pool(
            &mut self.sota16.readback_pool, self.sota16.frame_index, &self.device, &self.queue,
            &self.sota16.post_optics.ae.summary_buf, 0, 16, ReadbackChannelKind::AutoExposureStats,
        )?;
        Ok(bytemuck::pod_read_unaligned(&bytes))
    }

    /// Selects ACES Filmic (`true`) or AgX (`false`) on the active bloom tonemapping chain.
    pub fn set_tonemap_curve_aces(&mut self, enabled: bool) {
        if let Some(bloom) = self.bloom.as_mut() {
            bloom.tonemap_curve = if enabled {
                etalon_render::output_adaptation::OutputTonemapCurve::AcesFilmic
            } else {
                etalon_render::output_adaptation::OutputTonemapCurve::Agx
            };
        }
    }

    /// Sets bounded emissive bloom composite strength (`[0.0, 2.0]`) when HDR bloom is allocated.
    pub fn set_emissive_bloom_strength(&mut self, strength: f32) {
        if strength.is_finite() {
            if let Some(bloom) = self.bloom.as_mut() {
                bloom.bloom_strength = strength.clamp(0.0, 2.0);
            }
        }
    }

    /// Non-blocking poll for the latest completed `16x16` RGBA8 (`1,024 B`) GPU Harding readback.
    /// Returns `None` cleanly if no GPU frame readback has completed yet.
    pub fn poll_harding_16x16_rgba8(&mut self) -> Option<Vec<u8>> {
        if self.sota16.post_optics.oa.is_none() {
            if let Ok(oa) = self.sota16.post_optics.ensure_output_adapt(
                &self.device, &self.queue, self.width, self.height, self.color_format,
            ) {
                oa.harding_enabled = true;
            }
        }
        self.sota16
            .post_optics
            .oa
            .as_mut()
            .and_then(|oa| oa.poll_harding_16x16_rgba8(&self.device))
    }
}
