//! Frame rendering execution, temporal resolve handoff, and presentation for PortalGpu.

use super::super::{
    create_picking_texture, output_pass, portal_bloom_enabled,
    reserve_view_resources, run_bloom_passes, temporal_resolve_gpu, AmbientUniforms, PortalGpu,
    TemporalProducerViews,
};
use crate::render::telemetry::SystemTelemetry;

impl PortalGpu {
    /// Renders the frame.
    pub fn render(&mut self, time: f32, telemetry: &SystemTelemetry) -> Result<(), String> {
        self.render_internal(time, telemetry, None).map(|_| ())
    }

    /// Render one frame and submit temporal output when all real host producers are available.
    ///
    /// Scene colour and linear depth remain renderer-owned. The host supplies genuine motion
    /// vectors and a reactive mask; an optional host linear-depth view remains accepted for API
    /// compatibility. If the schedule or any producer is unavailable, this method renders the
    /// ordinary output path and returns `Ok(false)`; no synthetic motion/reactive data is created.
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
        // Create the command encoder first — the uniform belt records copy
        // commands into it, so it must exist before any uniform writes.
        let mut encoder = self
            .sota16
            .encoder_guard
            .create_command_encoder(&self.device, "portal-viewport-encoder")
            .map_err(|e| format!("encoder budget exceeded: {e:?}"))?;

        // VC3: Write all per-frame uniforms through the pre-allocated
        // uniform belt (zero-alloc after warmup). Each write:
        // 1. Get mapped view from belt
        // 2. Copy uniform data into it
        // 3. Drop view (unmaps buffer)
        // 4. Record copy command into encoder
        // 5. Advance belt to next slot (re-maps oldest slot)
        let uniforms = AmbientUniforms {
            time,
            view_width: self.width as f32,
            view_height: self.height as f32,
            _padding: 0.0,
        };
        {
            let bytes = bytemuck::bytes_of(&uniforms);
            self.uniform_belt.write_and_unmap(bytes);
        }
        self.uniform_belt
            .record_copy(&mut encoder, &self.uniform_buf, 0);
        self.uniform_belt.advance(&self.device);

        {
            let bytes = bytemuck::bytes_of(telemetry);
            self.uniform_belt.write_and_unmap(bytes);
        }
        self.uniform_belt
            .record_copy(&mut encoder, &self.telemetry_buf, 0);
        self.uniform_belt.advance(&self.device);

        self.write_camera_uniform(&mut encoder, time);
        self.sync_atmosphere_wind(time);
        self.water.set_time(time);
        self.water.set_viewport(self.width, self.height);
        self.water.flush_auxiliary_uniforms(&self.queue);
        self.water
            .write_uniform(&mut self.uniform_belt, &mut encoder);
        self.uniform_belt.advance(&self.device);
        self.write_observer_uniform(&mut encoder);
        self.update_model(&mut encoder, time);
        self.sort_transparent_draws();
        self.write_shadow_uniform(&mut encoder);

        // A browser target acquires a swapchain frame; a native/headless target keeps a reusable
        // COPY_SRC texture. The draw graph below is identical for both.
        let surface_frame = if let Some(surface) = self.surface.as_ref() {
            match surface.get_current_texture() {
                etalon::CurrentSurfaceTexture::Success(t)
                | etalon::CurrentSurfaceTexture::Suboptimal(t) => Some(t),
                other => return Err(format!("surface frame unavailable: {other:?}")),
            }
        } else {
            None
        };

        // On the web backend the swapchain texture tracks the canvas backing store, which can
        // diverge from the size our depth/picking/bloom targets were built at (device-pixel ratio,
        // layout settle, a ResizeObserver resizing in CSS pixels without a matching `resize()`).
        // A depth attachment whose dimensions don't match the colour attachment fails render-pass
        // validation, the whole frame is dropped, and the viewport stays black. Reconcile every
        // attachment to the *actual* acquired texture before recording any pass.
        if let Some(frame) = surface_frame.as_ref() {
            let (fw, fh) = self.clamp_surface_extent(frame.texture.width(), frame.texture.height());
            if fw > 0 && fh > 0 && (fw, fh) != (self.width, self.height) {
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
                self.write_camera_uniform(&mut encoder, time);
            }
        }

        let view = if let Some(frame) = surface_frame.as_ref() {
            // Surface textures are acquired per-frame; we must create a view.
            // (Offscreen views are cached — see below.)
            frame
                .texture
                .create_view(&etalon::TextureViewDescriptor::default())
        } else {
            // VC3: Use cached offscreen view instead of create_view per frame.
            self.offscreen_view
                .clone()
                .or_else(|| {
                    // Lazily create the view if it was invalidated (e.g. resize).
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
                && self
                    .sota16
                    .anvil_knobs
                    .is_some_and(|k| k.profile.as_u8() == 0));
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
        self.record_compute_prepasses(
            &mut encoder,
            time,
            use_cpu_ibl_fallback,
            low_power_wasm_sdr,
            &mut trace_counts,
        )?;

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
        let mut temporal_recorded = false;
        let thermal_emf_pass = self
            .thermal_emf
            .as_mut()
            .and_then(|t| t.take_pending_trace());
        trace_counts.aov_mode = aov_mode;
        trace_counts.hdr_active = use_hdr_scene;
        trace_counts.thermal_emf_pass = thermal_emf_pass;

        if use_hdr_scene {
            self.record_hdr_scene_passes(
                &mut encoder,
                &view,
                temporal_scene_view.as_ref(),
                emulated_storage_backend,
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
                &mut trace_counts,
            );
        }

        self.pass_timings.marker(&mut encoder, 4);
        if !aov_bypass && !low_power_wasm_sdr && sdr_policy.allows_compute_passes() {
            if let Some((schedule, host_producers)) = temporal {
                self.record_temporal_producers(&mut encoder);
                if let Some(producers) = host_producers {
                    temporal_recorded = self.record_scheduled_temporal_output_from_producers(
                        &mut encoder,
                        producers,
                        &view,
                        schedule,
                    );
                } else {
                    temporal_recorded =
                        self.record_scheduled_temporal_output_auto(&mut encoder, &view, schedule);
                }
                if temporal_recorded {
                    self.temporal_reset_pending = false;
                }
            }
        }
        trace_counts.temporal_recorded = temporal_recorded;

        let oa_replaces_bloom = !aov_bypass
            && !temporal_recorded
            && use_hdr_scene
            && self.bloom.is_some()
            && self.sota16.post_optics.output_adapt_active();
        if should_execute_bloom(
            use_hdr_scene && use_bloom,
            low_power_wasm_sdr,
            aov_bypass,
            oa_replaces_bloom,
            temporal_recorded,
        ) {
            if let Some(bloom) = self.bloom.as_ref() {
                if temporal_recorded {
                    // Forward active temporal look profile (`temporal_output.wgsl` currently runs
                    // default `cie_xyz_space_mode = 0.0` AgX Punchy unless wide-gamut CIE XYZ is
                    // enabled) into bloom's tonemap curve, and skip overwriting if wide-gamut is active.
                    let temporal_cie_xyz_mode = 0.0f32;
                    if let Some(resolved_curve) =
                        resolve_temporal_bloom_tonemap(temporal_cie_xyz_mode, bloom.tonemap_curve)
                    {
                        let src_hdr = self
                            .temporal_resolve
                            .as_ref()
                            .map(|t| t.resolved_view())
                            .unwrap_or(&bloom.hdr_view);
                        run_bloom_passes_from_view_with_curve(
                            &mut encoder,
                            bloom,
                            &self.queue,
                            &self.device,
                            src_hdr,
                            &view,
                            self.clear_color,
                            resolved_curve,
                        );
                        trace_counts.bloom_executed = true;
                    }
                } else {
                    run_bloom_passes(
                        &mut encoder,
                        bloom,
                        &self.queue,
                        &self.device,
                        &view,
                        self.clear_color,
                    );
                    trace_counts.bloom_executed = true;
                }
            }
        } else if !low_power_wasm_sdr && !temporal_recorded && !aov_bypass && !oa_replaces_bloom {
            if let Some(output) = self.output_chain.as_ref() {
                output.composite(&mut encoder, &view);
                trace_counts.output_chain_executed = true;
            }
        }

        if !aov_bypass && !low_power_wasm_sdr {
            let ae_dispatches = if sdr_policy.allows_compute_passes() {
                if let Some(b) = self.bloom.as_ref() {
                    self.sota16.post_optics.record_auto_exposure(
                        &self.device,
                        &self.queue,
                        &mut encoder,
                        &b.hdr_view,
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
                self.bloom.as_ref().map(|b| &b.hdr_view)
            } else {
                None
            };
            let target_tex_ref = surface_frame
                .as_ref()
                .map(|f| &f.texture)
                .or(self.offscreen_texture.as_ref());
            if let Some(target_tex) = target_tex_ref {
                trace_counts.post_optics_pass = self.sota16.post_optics.record_output_adaptation(
                    &self.device,
                    &self.queue,
                    &mut encoder,
                    linear_hdr_src,
                    target_tex,
                    &view,
                    true,
                    ae_dispatches,
                );
            }
        }

        self.pass_timings.marker(&mut encoder, 5);
        self.record_pick_copy(&mut encoder);
        self.pass_timings.resolve(&mut encoder);

        // VC3: Submit the command buffer. The uniform belt's copy commands
        // are already recorded in the encoder. The belt's advance() calls
        // have already re-mapped the oldest slots for the next frame.
        let submission = self.queue.submit(std::iter::once(encoder.finish()));
        #[cfg(not(target_arch = "wasm32"))]
        if submission.is_none() {
            return Err(
                "frame rendering: native queue rejected the command submission".to_string(),
            );
        }
        #[cfg(target_arch = "wasm32")]
        let _ = submission;

        if let Some(frame) = surface_frame {
            // wgpu 30: SurfaceTexture::present() removed → Queue::present(frame).
            self.queue.present(frame);
        }
        self.previous_camera_view_projection = Some(self.current_camera_view_projection());
        self.sota16.post_optics.advance_taa_frame();
        trace_counts.encoder_count_per_frame = self.sota16.encoder_guard.encoder_count_per_frame();
        self.commit_pass_trace(trace_counts)?;
        Ok(temporal_recorded)
    }
}

pub(crate) use super::render_frame_bloom::{
    low_power_sdr_feature_policy, resolve_temporal_bloom_tonemap, should_execute_bloom,
};
use super::render_frame_bloom::run_bloom_passes_from_view_with_curve;
