// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Frame rendering execution, temporal resolve handoff, and presentation for PortalGpu.

#[path = "render_frame_post.rs"]
mod render_frame_post;

use super::super::{
    create_picking_texture, output_pass, portal_bloom_enabled, reserve_view_resources,
    temporal_resolve_gpu, AmbientUniforms, PortalGpu, TemporalProducerViews,
};
use crate::render::telemetry::SystemTelemetry;
use render_frame_post::PostStackArgs;

impl PortalGpu {
    /// Renders the frame.
    pub fn render(&mut self, time: f32, telemetry: &SystemTelemetry) -> Result<(), String> {
        self.render_internal(time, telemetry, None).map(|_| ())
    }

    /// Render one frame and submit temporal output when all real host producers are available.
    pub fn render_with_temporal(
        &mut self,
        time: f32,
        telemetry: &SystemTelemetry,
        schedule: crate::render::frame_graph::TemporalOutputSchedule,
        producers: TemporalProducerViews<'_>,
    ) -> Result<bool, String> {
        let has_producers = producers.has_required_host_producers();
        let availability = producers.availability(self.temporal_scene_color_view().is_some());
        let renderer_owns_linear_depth = self.temporal_resolve.is_some();
        let eligible = schedule.is_valid()
            && producers.extent == (self.width, self.height)
            && availability.scene_color
            && has_producers
            && (availability.linear_depth || renderer_owns_linear_depth);
        if !eligible {
            return self.render_internal(time, telemetry, None).map(|_| false);
        }
        let schedule = self.effective_temporal_schedule(schedule);
        self.render_internal(time, telemetry, Some((schedule, Some(producers))))
    }

    /// Render one frame with automatic temporal history accumulation using renderer-owned
    /// motion vectors and reactive mask producers.
    pub fn render_with_auto_temporal(
        &mut self,
        time: f32,
        telemetry: &SystemTelemetry,
    ) -> Result<bool, String> {
        if self.temporal_producers.is_none() || self.temporal_resolve.is_none() {
            return self.render_internal(time, telemetry, None).map(|_| false);
        }
        let schedule = crate::render::frame_graph::TemporalOutputSchedule {
            enabled: true,
            reset_history: self.temporal_reset_pending,
            reads_history: !self.temporal_reset_pending && self.temporal_history_valid(),
            publish_history: true,
            final_output: true,
        };
        let schedule = self.effective_temporal_schedule(schedule);
        self.render_internal(time, telemetry, Some((schedule, None)))
    }

    /// `render_internal`.
    pub(super) fn render_internal(
        &mut self,
        time: f32,
        telemetry: &SystemTelemetry,
        temporal: Option<(
            crate::render::frame_graph::TemporalOutputSchedule,
            Option<TemporalProducerViews<'_>>,
        )>,
    ) -> Result<bool, String> {
        if super::super::strict_no_fallback_enabled() && !self.fallback_counters.is_clean() {
            return Err(format!(
                "ETALON_STRICT_NO_FALLBACK: aborting render with non-zero fallback counters (neutral_texture_fallbacks={}, dropped_materials={}, strided_decimations={}, swallowed_gpu_errors={}, missing_digests={:?})",
                self.fallback_counters.neutral_texture_fallbacks,
                self.fallback_counters.dropped_materials,
                self.fallback_counters.strided_decimations,
                self.fallback_counters.swallowed_gpu_errors,
                self.fallback_counters.missing_sha256_digests,
            ));
        }
        self.pass_timings.begin_frame();
        self.sota16.begin_frame();
        if portal_bloom_enabled() != self.bloom_policy_snapshot {
            self.sync_bloom_targets();
        }
        let mut encoder = self
            .sota16
            .encoder_guard
            .create_command_encoder(&self.device, "portal-viewport-encoder")
            .map_err(|e| format!("encoder budget exceeded: {e:?}"))?;

        let uniforms = AmbientUniforms {
            time,
            view_width: self.width as f32,
            view_height: self.height as f32,
            _padding: 0.0,
        };
        self.uniform_belt.write_and_unmap(bytemuck::bytes_of(&uniforms));
        self.uniform_belt.record_copy(&mut encoder, &self.uniform_buf, 0);
        self.uniform_belt.advance(&self.device);

        self.uniform_belt.write_and_unmap(bytemuck::bytes_of(telemetry));
        self.uniform_belt.record_copy(&mut encoder, &self.telemetry_buf, 0);
        self.uniform_belt.advance(&self.device);

        self.write_camera_uniform(&mut encoder, time);
        self.sync_atmosphere_wind(time);
        self.water.set_time(time);
        self.water.set_viewport(self.width, self.height);
        self.water.flush_auxiliary_uniforms(&self.queue);
        self.water.write_uniform(&mut self.uniform_belt, &mut encoder);
        self.uniform_belt.advance(&self.device);
        self.write_observer_uniform(&mut encoder);
        self.update_model(&mut encoder, time);
        self.sort_transparent_draws();
        self.write_shadow_uniform(&mut encoder);

        let surface_frame = if let Some(surface) = self.surface.as_ref() {
            match surface.get_current_texture() {
                etalon::CurrentSurfaceTexture::Success(t)
                | etalon::CurrentSurfaceTexture::Suboptimal(t) => Some(t),
                other => return Err(format!("surface frame unavailable: {other:?}")),
            }
        } else {
            None
        };

        if let Some(frame) = surface_frame.as_ref() {
            let (fw, fh) = self.clamp_surface_extent(frame.texture.width(), frame.texture.height());
            if fw > 0 && fh > 0 && (fw, fh) != (self.width, self.height) {
                self.reconcile_surface_resize(&mut encoder, fw, fh, time)?;
            }
        }

        let view = if let Some(frame) = surface_frame.as_ref() {
            frame.texture.create_view(&etalon::TextureViewDescriptor::default())
        } else {
            self.offscreen_view
                .clone()
                .or_else(|| {
                    let v = self
                        .offscreen_texture
                        .as_ref()?
                        .create_view(&etalon::TextureViewDescriptor::default());
                    self.offscreen_view = Some(v.clone());
                    Some(v)
                })
                .ok_or_else(|| "renderer has no output target".to_string())?
        };

        let emulated_storage_backend = self.device.limits().max_storage_buffer_binding_size == 0;
        let compute_supported = self.device.limits().max_compute_workgroups_per_dimension > 0;
        let low_power_wasm_sdr = emulated_storage_backend
            || (cfg!(target_arch = "wasm32")
                && self.sota16.anvil_knobs.is_some_and(|k| k.profile.as_u8() == 0));
        let sdr_policy = low_power_sdr_feature_policy(
            self.color_format,
            emulated_storage_backend,
            compute_supported,
        );
        if low_power_wasm_sdr && !sdr_policy.core_pbr_contract_intact() {
            return Err("REQ-RENDER-02: low-power SDR policy violated core PBR contract".to_string());
        }
        let use_cpu_ibl_fallback = emulated_storage_backend || sdr_policy.ibl_cpu_fallback;
        if let Some(bloom) = self.bloom.as_mut() {
            bloom.surface_is_srgb = !sdr_policy.requires_explicit_srgb_encode();
        }

        let mut trace_counts = super::verification::FramePassCounts::default();
        let aov_mode = self.aov_output_mode;
        let aov_bypass = aov_mode != super::super::AovOutputMode::Beauty;
        let use_bloom = !aov_bypass && !low_power_wasm_sdr && self.hdr_exposure_available();
        let holograph_only = self.holographic.is_some()
            && self.mesh.is_none()
            && !self.terrain.as_ref().is_some_and(|t| t.has_geometry())
            && !self.indirect_slab.as_ref().is_some_and(|s| s.has_geometry())
            && !self.biome_grass.as_ref().is_some_and(|b| b.has_geometry());
        let use_hdr_scene = !aov_bypass
            && !low_power_wasm_sdr
            && !holograph_only
            && (use_bloom
                || self
                    .output_chain
                    .as_ref()
                    .is_some_and(output_pass::OutputChain::uses_hdr_scene));
        let temporal_scene_view =
            if aov_bypass || low_power_wasm_sdr || !sdr_policy.allows_compute_passes() {
                None
            } else {
                temporal
                    .as_ref()
                    .and_then(|_| self.temporal_scene_color_view().cloned())
            };
        let frame_schedule = self
            .compile_active_frame_graph(
                emulated_storage_backend,
                compute_supported,
                low_power_wasm_sdr,
                aov_bypass,
                use_hdr_scene,
                use_bloom,
                temporal_scene_view.is_some(),
            )
            .map_err(|e| format!("frame graph compile failed: {e:?}"))?;
        let _frame_graph_summary = frame_schedule.summary();
        use crate::render::frame_graph::PassId;
        self.record_compute_prepasses(
            &mut encoder,
            time,
            use_cpu_ibl_fallback,
            low_power_wasm_sdr,
            &frame_schedule,
            &mut trace_counts,
        )?;
        let mut temporal_recorded = false;
        trace_counts.aov_mode = aov_mode;
        trace_counts.hdr_active = use_hdr_scene;
        trace_counts.thermal_emf_pass = self.thermal_emf.as_mut().and_then(|t| t.take_pending_trace());

        if use_hdr_scene {
            self.record_hdr_scene_passes(
                &mut encoder,
                &view,
                temporal_scene_view.as_ref(),
                emulated_storage_backend,
                &frame_schedule,
                &mut trace_counts,
            );
        } else {
            self.record_sdr_scene_passes(
                &mut encoder,
                &view,
                temporal_scene_view.as_ref(),
                time,
                aov_bypass,
                emulated_storage_backend,
                low_power_wasm_sdr,
                &frame_schedule,
                &mut trace_counts,
            );
        }

        self.pass_timings.marker(&mut encoder, 4);
        if frame_schedule.contains(PassId::TemporalResolve)
            && !aov_bypass
            && !low_power_wasm_sdr
            && sdr_policy.allows_compute_passes()
        {
            if let Some((schedule, host_producers)) = temporal {
                self.record_temporal_producers(&mut encoder);
                temporal_recorded = if let Some(producers) = host_producers {
                    self.record_scheduled_temporal_output_from_producers(
                        &mut encoder,
                        producers,
                        &view,
                        schedule,
                    )
                } else {
                    self.record_scheduled_temporal_output_auto(&mut encoder, &view, schedule)
                };
                if temporal_recorded {
                    self.temporal_reset_pending = false;
                }
            }
        }
        trace_counts.temporal_recorded = temporal_recorded;

        let target_tex_ref = surface_frame.as_ref().map(|f| &f.texture);
        self.record_post_stack_passes(
            &mut encoder,
            PostStackArgs {
                view: &view,
                target_tex: target_tex_ref,
                frame_schedule: &frame_schedule,
                sdr_policy,
                use_hdr_scene,
                use_bloom,
                aov_bypass,
                low_power_wasm_sdr,
                temporal_recorded,
                has_temporal_scene_view: temporal_scene_view.is_some(),
            },
            &mut trace_counts,
        )?;

        self.pass_timings.marker(&mut encoder, 5);
        self.record_pick_copy(&mut encoder);
        self.pass_timings.resolve(&mut encoder);

        let submission = self.queue.submit(std::iter::once(encoder.finish()));
        self.sota16.post_optics.arm_pending_harding_readback();
        #[cfg(not(target_arch = "wasm32"))]
        if submission.is_none() {
            return Err("frame rendering: native queue rejected the command submission".to_string());
        }
        #[cfg(target_arch = "wasm32")]
        let _ = submission;

        if let Some(frame) = surface_frame {
            self.queue.present(frame);
        }
        self.previous_camera_view_projection = Some(self.current_camera_view_projection());
        self.sota16.post_optics.advance_taa_frame();
        trace_counts.encoder_count_per_frame = self.sota16.encoder_guard.encoder_count_per_frame();
        self.commit_pass_trace(trace_counts)?;
        Ok(temporal_recorded)
    }

    fn reconcile_surface_resize(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        fw: u32,
        fh: u32,
        time: f32,
    ) -> Result<(), String> {
        let (_, _, frame_target_reservation, _) = reserve_view_resources(fw, fh, false)?;
        let temporal_was_enabled = self.temporal_resolve.take().is_some();
        self.temporal_producers.take();
        self.pick_readback.invalidate(false);
        self.pick_semantic_result = None;
        self.scene_depth.replace(&self.device, fw, fh);
        if temporal_was_enabled {
            let temporal_scene_format = if super::super::probe_hdr_format(&self.device) {
                super::super::HDR_FORMAT
            } else {
                self.color_format
            };
            self.temporal_resolve = temporal_resolve_gpu::TemporalResolveGpu::try_new(
                &self.device,
                fw,
                fh,
                temporal_scene_format,
                self.color_format,
            );
            self.temporal_producers = self.temporal_resolve.as_ref().and_then(|_| {
                super::super::temporal_producers_gpu::TemporalProducersGpu::try_new(
                    &self.device,
                    self.scene_depth.view(),
                    fw,
                    fh,
                )
            });
        }
        let (picking_texture, picking_view) = create_picking_texture(&self.device, fw, fh);
        self.width = fw;
        self.height = fh;
        if let Some(config) = self.config.as_mut() {
            config.width = fw;
            config.height = fh;
        }
        self.picking_texture = picking_texture;
        self.picking_view = picking_view;
        self._frame_target_reservation = frame_target_reservation;
        self.temporal_reset_pending = true;
        self.rebuild_ao_resources();
        if let Some(gi_refl) = self.gi_reflections.as_mut() {
            gi_refl.resize(&self.device, fw, fh);
        }
        self.sync_bloom_targets();
        self.write_camera_uniform(encoder, time);
        Ok(())
    }
}

pub(crate) use super::render_frame_bloom::low_power_sdr_feature_policy;
#[allow(unused_imports)]
pub(crate) use super::render_frame_bloom::{resolve_temporal_bloom_tonemap, should_execute_bloom};
