// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Post-optics, bloom, output-chain, auto-exposure, and output-adaptation pass recording.

use super::super::super::{run_bloom_passes, PortalGpu};
use super::super::post_optics::{self, PostOpticsDepthMode, PostOpticsInputs};
use super::super::render_frame_bloom::{
    resolve_temporal_bloom_tonemap, run_bloom_passes_from_view_with_curve, should_execute_bloom,
    LowPowerSdrFeaturePolicy,
};
use super::super::verification::FramePassCounts;
use crate::render::frame_graph::{CompiledSchedule, PassId};

pub(super) struct PostStackArgs<'a> {
    pub(super) view: &'a etalon::TextureView,
    pub(super) target_tex: Option<&'a etalon::Texture>,
    pub(super) frame_schedule: &'a CompiledSchedule,
    pub(super) sdr_policy: LowPowerSdrFeaturePolicy,
    pub(super) use_hdr_scene: bool,
    pub(super) use_bloom: bool,
    pub(super) aov_bypass: bool,
    pub(super) low_power_wasm_sdr: bool,
    pub(super) temporal_recorded: bool,
    pub(super) has_temporal_scene_view: bool,
}

impl PortalGpu {
    fn handle_post_optics_error(&mut self, context: &str, err: String) -> Result<(), String> {
        let msg = format!("{context}: {err}");
        if super::super::super::strict_no_fallback_enabled() {
            return Err(format!("ETALON_STRICT_NO_FALLBACK: {msg}"));
        }
        self.fallback_counters.swallowed_gpu_errors =
            self.fallback_counters.swallowed_gpu_errors.saturating_add(1);
        log::warn!("{msg}");
        Ok(())
    }

    pub(super) fn record_post_stack_passes(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        args: PostStackArgs<'_>,
        trace_counts: &mut FramePassCounts,
    ) -> Result<(), String> {
        let optics_hdr_override = self.try_record_post_optics_hdr(encoder, &args)?;

        let oa_replaces_bloom = !args.aov_bypass
            && !args.temporal_recorded
            && args.use_hdr_scene
            && self.bloom.is_some()
            && self.sota16.post_optics.output_adapt_active();

        if args.frame_schedule.contains(PassId::BloomComposite)
            && should_execute_bloom(
                args.use_hdr_scene && args.use_bloom,
                args.low_power_wasm_sdr,
                args.aov_bypass,
                oa_replaces_bloom,
                args.temporal_recorded,
            )
        {
            self.record_bloom_composite(
                encoder,
                args.view,
                args.temporal_recorded,
                optics_hdr_override.as_ref(),
                trace_counts,
            );
        } else if (args.frame_schedule.contains(PassId::OutputChainComposite)
            || (!args.temporal_recorded && args.has_temporal_scene_view))
            && !args.low_power_wasm_sdr
            && !args.temporal_recorded
            && !args.aov_bypass
            && !oa_replaces_bloom
        {
            if let Some(output) = self.output_chain.as_ref() {
                output.composite(encoder, args.view);
                trace_counts.output_chain_executed = true;
            }
        }

        if args.frame_schedule.contains(PassId::PostOptics)
            && !args.aov_bypass
            && !args.low_power_wasm_sdr
        {
            self.record_output_adapt_and_ae(
                encoder,
                args.view,
                args.target_tex,
                args.sdr_policy,
                oa_replaces_bloom,
                optics_hdr_override.as_ref(),
                trace_counts,
            );
        }
        Ok(())
    }

    fn try_record_post_optics_hdr(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        args: &PostStackArgs<'_>,
    ) -> Result<Option<etalon::TextureView>, String> {
        if !args.frame_schedule.contains(PassId::PostOptics)
            || !args.use_hdr_scene
            || args.aov_bypass
            || args.low_power_wasm_sdr
            || !self.sota16.post_optics.is_optics_active()
        {
            return Ok(None);
        }
        let src_hdr = if args.temporal_recorded {
            self.temporal_resolve
                .as_ref()
                .map(|t| t.resolved_view().clone())
        } else {
            None
        }
        .or_else(|| self.bloom.as_ref().map(|b| b.hdr_view.clone()));
        let Some(src_hdr_view) = src_hdr else {
            return Ok(None);
        };
        let dst_hdr_view = match self.sota16.post_optics.ensure_optics_hdr_view(
            &self.device,
            self.width,
            self.height,
            super::super::super::HDR_FORMAT,
        ) {
            Ok(v) => v,
            Err(e) => {
                self.handle_post_optics_error("post-optics HDR target unavailable", e)?;
                return Ok(None);
            }
        };
        // Only supply temporal linear depth and velocity when produced for this frame.
        let depth_view = if args.temporal_recorded {
            self.temporal_resolve
                .as_ref()
                .map(|t| t.linear_depth_view().clone())
        } else {
            None
        };
        let vel_view = if args.temporal_recorded {
            self.temporal_producers
                .as_ref()
                .map(|tp| tp.motion_view().clone())
        } else {
            None
        };
        let mut u = self.sota16.post_optics.current_optics_uniform();
        if depth_view.is_some() {
            u = post_optics::with_depth_mode(u, PostOpticsDepthMode::AlreadyLinear);
        }
        let res = self.record_post_optics_pass(
            encoder,
            &u,
            PostOpticsInputs {
                hdr_scene: &src_hdr_view,
                depth_tex: depth_view.as_ref(),
                velocity_tex: vel_view.as_ref(),
                bloom_tex: None,
                lut_3d: None,
            },
            super::super::super::HDR_FORMAT,
            &dst_hdr_view,
        );
        match res {
            Ok(()) => Ok(Some(dst_hdr_view)),
            Err(e) => {
                self.handle_post_optics_error("post-optics pass failed", e)?;
                Ok(None)
            }
        }
    }

    fn record_bloom_composite(
        &self,
        encoder: &mut etalon::CommandEncoder,
        view: &etalon::TextureView,
        temporal_recorded: bool,
        optics_hdr_override: Option<&etalon::TextureView>,
        trace_counts: &mut FramePassCounts,
    ) {
        let Some(bloom) = self.bloom.as_ref() else {
            return;
        };
        if let Some(opt_hdr) = optics_hdr_override {
            let curve = if temporal_recorded {
                resolve_temporal_bloom_tonemap(0.0f32, bloom.tonemap_curve)
            } else {
                Some(bloom.tonemap_curve)
            };
            if let Some(resolved_curve) = curve {
                run_bloom_passes_from_view_with_curve(
                    encoder,
                    bloom,
                    &self.queue,
                    &self.device,
                    opt_hdr,
                    view,
                    self.clear_color,
                    resolved_curve,
                );
                trace_counts.bloom_executed = true;
            }
        } else if temporal_recorded {
            // Forward active temporal look profile (`cie_xyz_space_mode = 0.0` AgX Punchy).
            if let Some(resolved_curve) =
                resolve_temporal_bloom_tonemap(0.0f32, bloom.tonemap_curve)
            {
                let src_hdr = self
                    .temporal_resolve
                    .as_ref()
                    .map(|t| t.resolved_view())
                    .unwrap_or(&bloom.hdr_view);
                run_bloom_passes_from_view_with_curve(
                    encoder,
                    bloom,
                    &self.queue,
                    &self.device,
                    src_hdr,
                    view,
                    self.clear_color,
                    resolved_curve,
                );
                trace_counts.bloom_executed = true;
            }
        } else {
            run_bloom_passes(
                encoder,
                bloom,
                &self.queue,
                &self.device,
                view,
                self.clear_color,
            );
            trace_counts.bloom_executed = true;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn record_output_adapt_and_ae(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        view: &etalon::TextureView,
        target_tex_ref: Option<&etalon::Texture>,
        sdr_policy: LowPowerSdrFeaturePolicy,
        oa_replaces_bloom: bool,
        optics_hdr_override: Option<&etalon::TextureView>,
        trace_counts: &mut FramePassCounts,
    ) {
        let ae_dispatches = if sdr_policy.allows_compute_passes() {
            if let Some(b) = self.bloom.as_ref() {
                self.sota16.post_optics.record_auto_exposure(
                    &self.device,
                    &self.queue,
                    encoder,
                    optics_hdr_override.unwrap_or(&b.hdr_view),
                    self.width,
                    self.height,
                )
            } else {
                0
            }
        } else {
            0
        };
        let linear_hdr_src = if oa_replaces_bloom {
            optics_hdr_override.or_else(|| self.bloom.as_ref().map(|b| &b.hdr_view))
        } else {
            None
        };
        if let Some(target_tex) = target_tex_ref.or(self.offscreen_texture.as_ref()) {
            trace_counts.post_optics_pass = self.sota16.post_optics.record_output_adaptation(
                &self.device,
                &self.queue,
                encoder,
                linear_hdr_src,
                target_tex,
                view,
                true,
                ae_dispatches,
            );
        }
        if optics_hdr_override.is_some() {
            let mut summary = trace_counts.post_optics_pass.unwrap_or_default();
            summary.draws = summary.draws.saturating_add(1);
            trace_counts.post_optics_pass = Some(summary);
        }
    }
}
