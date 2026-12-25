//! Frame rendering execution, temporal resolve handoff, and presentation for PortalGpu.

use super::super::{
    ambient_draw_instances, create_picking_texture, output_pass, portal_bloom_enabled,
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
        let low_power_wasm_sdr = emulated_storage_backend
            || (cfg!(target_arch = "wasm32")
                && self
                    .sota16
                    .anvil_knobs
                    .is_some_and(|k| k.profile.as_u8() <= 1));

        self.update_mesh_instance_visibility();
        self.rebind_svt_materials_if_needed()?;
        let svt_feedback_pass = if !low_power_wasm_sdr
            && self.svt.as_ref().is_some_and(|s| s.has_registered_textures())
            && self.mesh.is_some()
        {
            // Flush camera/model uniform belt copies so the GPU feedback pass sees this frame's exact transforms.
            self.queue.submit(Some(encoder.finish()));
            let summary = self.run_svt_feedback_pass()?;
            encoder = self
                .sota16
                .encoder_guard
                .create_command_encoder(&self.device, "portal-viewport-post-svt-encoder")
                .map_err(|e| format!("encoder budget exceeded: {e:?}"))?;
            summary
        } else {
            None
        };
        let wind_field_pass = if low_power_wasm_sdr {
            None
        } else {
            self.sota16
                .wind_field
                .as_mut()
                .and_then(|wf| wf.record_pass(&self.queue, &mut encoder, time))
        };
        let cohort_deform_pass = if low_power_wasm_sdr {
            None
        } else {
            let wind_speed = self
                .sota16
                .wind_field
                .as_ref()
                .map_or(0.0, |wf| wf.wind_speed_m_s());
            self.cohort_deform.as_mut().and_then(|cd| {
                cd.record_pass(
                    &self.queue,
                    &mut encoder,
                    time,
                    wind_speed,
                    self.mesh_generation,
                )
            })
        };
        if cohort_deform_pass.is_some() {
            self.shadow_map_dirty = true;
        }
        let meshlet_cut_pass = if low_power_wasm_sdr {
            None
        } else {
            let (meshlet_eye, _fwd, _up, _tgt) =
                crate::render::portal_camera_ext::effective_eye_forward_up_target(
                    &self.camera,
                    &self.camera_ext,
                );
            self.meshlet_dag.as_mut().and_then(|md| {
                md.record_cut_pass(
                    &self.queue,
                    &mut encoder,
                    meshlet_eye,
                    self.height,
                    self.mesh_generation,
                )
            })
        };
        let ibl_convolve_dispatches = if emulated_storage_backend {
            None
        } else {
            self.record_ibl_cubemap_pass(&mut encoder)
        };
        let cluster_light_pass = if low_power_wasm_sdr {
            None
        } else {
            self.record_cluster_light_pass(&mut encoder)
        };
        let ddgi_gi_pass = if low_power_wasm_sdr {
            None
        } else {
            self.record_ddgi_gi_pass(&mut encoder)
        };
        let hzb_cull_stats = if low_power_wasm_sdr {
            None
        } else {
            self.record_hzb_indirect_cull_pass(&mut encoder, time)
        };
        let biome_grass_stats = if low_power_wasm_sdr {
            None
        } else {
            self.record_biome_grass_compute_pass(&mut encoder, time)
        };
        self.write_ao_uniform(&mut encoder);
        self.pass_timings.marker(&mut encoder, 0);
        let ao_prepass_draws = self.record_ao_pass(&mut encoder);
        self.pass_timings.marker(&mut encoder, 1);
        let sun_shadow_pass = self.record_sun_shadow_pass(&mut encoder);
        let local_shadow_atlas_pass = self.record_local_shadow_atlas_pass(&mut encoder);
        let shadow_view_for_fog = self
            .shadow_target
            .as_ref()
            .map(|t| &t.array_view)
            .unwrap_or(&self.shadow_fallback_array_view);
        let live_csm0_vp = if self.shadows_enabled() && self.shadow_target.is_some() {
            Some(self.shadow_uniform_cpu.light_view_projection[0])
        } else {
            None
        };
        let volumetric_fog_pass = self.sota16.volumetric_fog.as_mut().and_then(|vf| {
            vf.record_pass(
                &self.device,
                &self.queue,
                &mut encoder,
                shadow_view_for_fog,
                &self.shadow_sampler,
                live_csm0_vp,
            )
        });
        self.pass_timings.marker(&mut encoder, 2);
        let picking_draws = self.record_picking_pass(&mut encoder);
        self.pass_timings.marker(&mut encoder, 3);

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
        let temporal_scene_view = if aov_bypass || low_power_wasm_sdr {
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
        let mut trace_counts = super::verification::FramePassCounts {
            aov_mode,
            hdr_active: use_hdr_scene,
            svt_feedback_pass,
            ibl_convolve_dispatches,
            cluster_light_pass,
            ddgi_gi_pass,
            thermal_emf_pass,
            wind_field_pass,
            cohort_deform_pass,
            meshlet_cut_pass,
            hzb_cull_stats,
            biome_grass_stats,
            ao_prepass_draws,
            sun_shadow_pass,
            local_shadow_atlas_pass,
            volumetric_fog_pass,
            picking_draws,
            ..Default::default()
        };

        if use_hdr_scene {
            let scene_view = temporal_scene_view.as_ref().unwrap_or_else(|| {
                self.bloom
                    .as_ref()
                    .map(|bloom| &bloom.hdr_view)
                    .or_else(|| {
                        self.output_chain
                            .as_ref()
                            .map(output_pass::OutputChain::scene_view)
                    })
                    .unwrap_or(&view)
            });
            let ambient_hdr = self.ambient_pipeline_hdr.as_ref().expect("ambient hdr");
            let projector_hdr = self.projector_pipeline_hdr.as_ref().expect("projector hdr");
            let mesh_hdr = self.mesh_pipeline_hdr.as_ref();

            {
                let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                    label: Some("portal-hdr-scene"),
                    color_attachments: &[Some(etalon::RenderPassColorAttachment {
                        view: scene_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: etalon::Operations {
                            load: etalon::LoadOp::Clear(etalon::Color {
                                r: self.clear_color[0],
                                g: self.clear_color[1],
                                b: self.clear_color[2],
                                a: self.clear_color[3],
                            }),
                            store: etalon::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(etalon::RenderPassDepthStencilAttachment {
                        view: self.scene_depth.view(),
                        depth_ops: Some(etalon::Operations {
                            load: etalon::LoadOp::Clear(1.0),
                            store: etalon::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    occlusion_query_set: None,
                    multiview_mask: None,
                    timestamp_writes: None,
                });

                if self.sky_enabled {
                    pass.set_pipeline(
                        self.sky_pipeline_hdr
                            .as_ref()
                            .expect("HDR scene has an HDR sky pipeline"),
                    );
                    pass.set_bind_group(0, &self.projector_camera_bind, &[]);
                    pass.draw(0..3, 0..1);
                    trace_counts.sky_drew = true;
                }

                if let Some(terrain) = self.terrain.as_ref() {
                    trace_counts.terrain_draws = trace_counts.terrain_draws.saturating_add(
                        terrain.record(&mut pass, &self.mesh_frame_bind, &self.mesh_model_bind, true),
                    );
                }
                if let Some(slab) = self.indirect_slab.as_ref() {
                    let (slab_op, slab_al) = slab.record(&mut pass, &self.mesh_frame_bind, true);
                    trace_counts.slab_opaque_draws =
                        trace_counts.slab_opaque_draws.saturating_add(slab_op);
                    trace_counts.slab_alpha_draws =
                        trace_counts.slab_alpha_draws.saturating_add(slab_al);
                }
                if let Some(bg) = self.biome_grass.as_ref() {
                    trace_counts.biome_grass_draws = trace_counts
                        .biome_grass_draws
                        .saturating_add(bg.record(&mut pass, &self.mesh_frame_bind, true));
                }

                if let (Some(mesh), Some(mesh_pipe)) = (self.mesh.as_ref(), mesh_hdr) {
                    if let Some(md) = self
                        .meshlet_dag
                        .as_ref()
                        .filter(|md| md.is_active_for(self.mesh_generation))
                    {
                        let m_draws = md.record_draws(
                            &mut pass,
                            &self.mesh_frame_bind,
                            &self.mesh_model_bind,
                            mesh,
                            mesh_pipe,
                            self.mesh_generation,
                        );
                        trace_counts.mesh_opaque_draws =
                            trace_counts.mesh_opaque_draws.saturating_add(m_draws);
                    } else {
                        let mut material_variant = None;
                        pass.set_bind_group(0, &self.mesh_frame_bind, &[]);
                        pass.set_bind_group(1, &self.mesh_model_bind, &[]);
                        pass.set_bind_group(3, self.visible_mesh_instances.bind_group(), &[]);
                        pass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
                        pass.set_vertex_buffer(1, mesh.color_buf.slice(..));
                        pass.set_vertex_buffer(2, mesh.normal_buf.slice(..));
                        pass.set_vertex_buffer(3, mesh.tangent_buf.slice(..));
                        pass.set_vertex_buffer(4, mesh.uv_buf.slice(..));
                        pass.set_vertex_buffer(5, mesh.skin_morph_buf.slice(..));
                        pass.set_index_buffer(mesh.index_buf.slice(..), etalon::IndexFormat::Uint32);
                        for draw in &mesh.material_gpu.draws {
                            if draw.opacity_mode == crate::container_10d::OpacityMode::Blend {
                                continue;
                            }
                            if material_variant != Some(draw.missing_material_maps) {
                                pass.set_pipeline(mesh_pipe.select(draw.missing_material_maps));
                                material_variant = Some(draw.missing_material_maps);
                            }
                            pass.set_bind_group(
                                2,
                                &mesh.material_gpu.material_bind_groups[draw.material_index],
                                &[draw.material_offset],
                            );
                            for (indices, instances) in super::super::instance_groups::draw_ranges(
                                &self.mesh_instance_groups,
                                draw.first_index,
                                draw.index_count,
                                self.visible_mesh_instances.count(),
                                true,
                            ) {
                                pass.draw_indexed(indices, 0, instances);
                                trace_counts.mesh_opaque_draws =
                                    trace_counts.mesh_opaque_draws.saturating_add(1);
                            }
                        }
                    }
                    if let Some(blend_pipe) = self.mesh_pipeline_hdr_blend.as_ref() {
                        if !mesh.material_gpu.transparent_draw_order.is_empty() {
                            let mut material_variant = None;
                            for &draw_index in &mesh.material_gpu.transparent_draw_order {
                                let draw = &mesh.material_gpu.draws[draw_index];
                                if material_variant != Some(draw.missing_material_maps) {
                                    pass.set_pipeline(
                                        blend_pipe.select(draw.missing_material_maps),
                                    );
                                    material_variant = Some(draw.missing_material_maps);
                                }
                                pass.set_bind_group(
                                    2,
                                    &mesh.material_gpu.material_bind_groups[draw.material_index],
                                    &[draw.material_offset],
                                );
                                for (indices, instances) in
                                    super::super::instance_groups::draw_ranges(
                                        &self.mesh_instance_groups,
                                        draw.first_index,
                                        draw.index_count,
                                        self.visible_mesh_instances.count(),
                                        true,
                                    )
                                {
                                    pass.draw_indexed(indices, 0, instances);
                                    trace_counts.mesh_blend_draws =
                                        trace_counts.mesh_blend_draws.saturating_add(1);
                                }
                            }
                        }
                    }
                    trace_counts.water_drew = self.water.record(
                        &mut pass,
                        &self.mesh_frame_bind,
                        &self.mesh_model_bind,
                        true,
                    );
                } else {
                    trace_counts.water_drew = self.water.record(
                        &mut pass,
                        &self.mesh_frame_bind,
                        &self.mesh_model_bind,
                        true,
                    );
                }
                trace_counts.holographic_drew = self.record_holographic(&mut pass, true);

                if self.tensor_projection_enabled {
                    if let (Some(tensor_bind), count) =
                        (self.projector_tensor_bind.as_ref(), self.tensor_node_count)
                    {
                        if count > 0 {
                            pass.set_pipeline(projector_hdr);
                            pass.set_bind_group(0, &self.projector_camera_bind, &[]);
                            pass.set_bind_group(1, tensor_bind, &[]);
                            pass.draw(0..6, 0..count);
                            trace_counts.tensor_projector_draws =
                                trace_counts.tensor_projector_draws.saturating_add(1);
                        }
                    }
                }

                pass.set_pipeline(ambient_hdr);
                pass.set_bind_group(0, &self.ambient_bind_group, &[]);
                let ambient_draw = ambient_draw_instances(self.particle_count);
                if self.ambient_enabled && ambient_draw > 0 {
                    pass.draw(0..6, 0..ambient_draw);
                    trace_counts.ambient_particle_draws =
                        trace_counts.ambient_particle_draws.saturating_add(1);
                }
            }
            trace_counts.gi_reflections_pass = self.record_gi_reflections_pass(&mut encoder);
            if self
                .sota16
                .refraction_glass
                .as_ref()
                .is_some_and(|r| r.has_glass())
                && temporal_scene_view.is_none()
            {
                if let Some(bloom) = self.bloom.as_ref() {
                    let cam_u = super::refraction_glass::GlassCameraUniformGpu::from_camera_ext(
                        &self.camera,
                        &self.camera_ext,
                        self.width,
                        self.height,
                    );
                    let mip_cache = self.sota16.ensure_mip_downsample(&self.device);
                    let _ = mip_cache;
                    if let (Some(rg), Some(mc)) = (
                        self.sota16.refraction_glass.as_mut(),
                        self.sota16.mip_downsample.as_ref(),
                    ) {
                        trace_counts.refraction_pass = rg.record_pass(
                            &self.device,
                            &self.queue,
                            &mut encoder,
                            mc,
                            &bloom.hdr_texture,
                            &bloom.hdr_view,
                            self.scene_depth.view(),
                            &self.ibl_cubemap.brdf_lut_view,
                            cam_u,
                            true,
                        );
                    }
                }
            }
            if let (Some(bloom), Some(vf)) = (
                self.bloom.as_ref(),
                self.sota16.volumetric_fog.as_mut(),
            ) {
                let comp_draws = vf.record_composite(
                    &self.device,
                    &mut encoder,
                    self.scene_depth.view(),
                    &bloom.hdr_view,
                    true,
                );
                if let Some(vf_trace) = trace_counts.volumetric_fog_pass.as_mut() {
                    vf_trace.composite_draws = comp_draws;
                }
            }
        } else {
            let scene_target = if aov_bypass || low_power_wasm_sdr {
                &view
            } else {
                temporal_scene_view
                    .as_ref()
                    .or_else(|| {
                        self.output_chain
                            .as_ref()
                            .map(output_pass::OutputChain::scene_view)
                    })
                    .unwrap_or(&view)
            };
            let clear = if aov_bypass {
                [0.0, 0.0, 0.0, 1.0]
            } else {
                self.clear_color
            };
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("portal-phenomenal-pass"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: scene_target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: etalon::Operations {
                        load: etalon::LoadOp::Clear(etalon::Color {
                            r: clear[0],
                            g: clear[1],
                            b: clear[2],
                            a: clear[3],
                        }),
                        store: etalon::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(etalon::RenderPassDepthStencilAttachment {
                    view: self.scene_depth.view(),
                    depth_ops: Some(etalon::Operations {
                        load: etalon::LoadOp::Clear(1.0),
                        store: etalon::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: None,
            });

            if !aov_bypass && self.sky_enabled {
                pass.set_pipeline(&self.sky_pipeline);
                pass.set_bind_group(0, &self.projector_camera_bind, &[]);
                pass.draw(0..3, 0..1);
                trace_counts.sky_drew = true;
            }

            if let Some(terrain) = self.terrain.as_ref() {
                trace_counts.terrain_draws = trace_counts.terrain_draws.saturating_add(
                    terrain.record(
                        &mut pass,
                        &self.mesh_frame_bind,
                        &self.mesh_model_bind,
                        false,
                    ),
                );
            }
            if let Some(slab) = self.indirect_slab.as_ref() {
                let (slab_op, slab_al) = slab.record(&mut pass, &self.mesh_frame_bind, false);
                trace_counts.slab_opaque_draws =
                    trace_counts.slab_opaque_draws.saturating_add(slab_op);
                trace_counts.slab_alpha_draws =
                    trace_counts.slab_alpha_draws.saturating_add(slab_al);
            }
            if let Some(bg) = self.biome_grass.as_ref() {
                trace_counts.biome_grass_draws = trace_counts
                    .biome_grass_draws
                    .saturating_add(bg.record(&mut pass, &self.mesh_frame_bind, false));
            }

            if let Some(mesh) = self.mesh.as_ref() {
                if let Some(md) = self
                    .meshlet_dag
                    .as_ref()
                    .filter(|md| md.is_active_for(self.mesh_generation))
                {
                    let m_draws = md.record_draws(
                        &mut pass,
                        &self.mesh_frame_bind,
                        &self.mesh_model_bind,
                        mesh,
                        &self.mesh_pipeline,
                        self.mesh_generation,
                    );
                    trace_counts.mesh_opaque_draws =
                        trace_counts.mesh_opaque_draws.saturating_add(m_draws);
                } else {
                    let mut material_variant = None;
                    pass.set_bind_group(0, &self.mesh_frame_bind, &[]);
                    pass.set_bind_group(1, &self.mesh_model_bind, &[]);
                    pass.set_bind_group(3, self.visible_mesh_instances.bind_group(), &[]);
                    pass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
                    pass.set_vertex_buffer(1, mesh.color_buf.slice(..));
                    pass.set_vertex_buffer(2, mesh.normal_buf.slice(..));
                    pass.set_vertex_buffer(3, mesh.tangent_buf.slice(..));
                    pass.set_vertex_buffer(4, mesh.uv_buf.slice(..));
                    pass.set_vertex_buffer(5, mesh.skin_morph_buf.slice(..));
                    pass.set_index_buffer(mesh.index_buf.slice(..), etalon::IndexFormat::Uint32);
                    for draw in &mesh.material_gpu.draws {
                        if draw.opacity_mode == crate::container_10d::OpacityMode::Blend {
                            continue;
                        }
                        if material_variant != Some(draw.missing_material_maps) {
                            pass.set_pipeline(self.mesh_pipeline.select(draw.missing_material_maps));
                            material_variant = Some(draw.missing_material_maps);
                        }
                        pass.set_bind_group(
                            2,
                            &mesh.material_gpu.material_bind_groups[draw.material_index],
                            &[draw.material_offset],
                        );
                        for (indices, instances) in super::super::instance_groups::draw_ranges(
                            &self.mesh_instance_groups,
                            draw.first_index,
                            draw.index_count,
                            self.visible_mesh_instances.count(),
                            true,
                        ) {
                            pass.draw_indexed(indices, 0, instances);
                            trace_counts.mesh_opaque_draws =
                                trace_counts.mesh_opaque_draws.saturating_add(1);
                        }
                    }
                }
                if !mesh.material_gpu.transparent_draw_order.is_empty() {
                    let mut material_variant = None;
                    for &draw_index in &mesh.material_gpu.transparent_draw_order {
                        let draw = &mesh.material_gpu.draws[draw_index];
                        if material_variant != Some(draw.missing_material_maps) {
                            pass.set_pipeline(
                                self.mesh_pipeline_blend.select(draw.missing_material_maps),
                            );
                            material_variant = Some(draw.missing_material_maps);
                        }
                        pass.set_bind_group(
                            2,
                            &mesh.material_gpu.material_bind_groups[draw.material_index],
                            &[draw.material_offset],
                        );
                        for (indices, instances) in super::super::instance_groups::draw_ranges(
                            &self.mesh_instance_groups,
                            draw.first_index,
                            draw.index_count,
                            self.visible_mesh_instances.count(),
                            true,
                        ) {
                            pass.draw_indexed(indices, 0, instances);
                            trace_counts.mesh_blend_draws =
                                trace_counts.mesh_blend_draws.saturating_add(1);
                        }
                    }
                }
                if !aov_bypass {
                    trace_counts.water_drew = self.water.record(
                        &mut pass,
                        &self.mesh_frame_bind,
                        &self.mesh_model_bind,
                        false,
                    );
                }
            } else if !aov_bypass {
                trace_counts.water_drew = self.water.record(
                    &mut pass,
                    &self.mesh_frame_bind,
                    &self.mesh_model_bind,
                    false,
                );
            }
            if !aov_bypass {
                trace_counts.holographic_drew = self.record_holographic(&mut pass, false);

                if self.tensor_projection_enabled {
                    if let (Some(tensor_bind), count) =
                        (self.projector_tensor_bind.as_ref(), self.tensor_node_count)
                    {
                        if count > 0 {
                            pass.set_pipeline(&self.projector_pipeline);
                            pass.set_bind_group(0, &self.projector_camera_bind, &[]);
                            pass.set_bind_group(1, tensor_bind, &[]);
                            pass.draw(0..6, 0..count);
                            trace_counts.tensor_projector_draws =
                                trace_counts.tensor_projector_draws.saturating_add(1);
                        }
                    }
                }

                pass.set_pipeline(&self.ambient_pipeline);
                pass.set_bind_group(0, &self.ambient_bind_group, &[]);
                let raw_ambient = ambient_draw_instances(self.particle_count);
                let ambient_draw = if low_power_wasm_sdr {
                    raw_ambient.min(256)
                } else {
                    raw_ambient
                };
                if self.ambient_enabled && ambient_draw > 0 {
                    pass.draw(0..6, 0..ambient_draw);
                    trace_counts.ambient_particle_draws =
                        trace_counts.ambient_particle_draws.saturating_add(1);
                }
            }
        }

        if !low_power_wasm_sdr
            && !use_hdr_scene
            && !aov_bypass
            && self
                .sota16
                .refraction_glass
                .as_ref()
                .is_some_and(|r| r.has_glass())
            && temporal_scene_view.is_none()
        {
            if let Some(off_tex) = self.offscreen_texture.as_ref() {
                let cam_u = super::refraction_glass::GlassCameraUniformGpu::from_camera_ext(
                    &self.camera,
                    &self.camera_ext,
                    self.width,
                    self.height,
                );
                let _ = self.sota16.ensure_mip_downsample(&self.device);
                if let (Some(rg), Some(mc)) = (
                    self.sota16.refraction_glass.as_mut(),
                    self.sota16.mip_downsample.as_ref(),
                ) {
                    trace_counts.refraction_pass = rg.record_pass(
                        &self.device,
                        &self.queue,
                        &mut encoder,
                        mc,
                        off_tex,
                        &view,
                        self.scene_depth.view(),
                        &self.ibl_cubemap.brdf_lut_view,
                        cam_u,
                        false,
                    );
                }
            }
        }
        if !low_power_wasm_sdr && !use_hdr_scene && !aov_bypass && temporal_scene_view.is_none() {
            if let Some(vf) = self.sota16.volumetric_fog.as_mut() {
                let comp_draws = vf.record_composite(
                    &self.device,
                    &mut encoder,
                    self.scene_depth.view(),
                    &view,
                    false,
                );
                if let Some(vf_trace) = trace_counts.volumetric_fog_pass.as_mut() {
                    vf_trace.composite_draws = comp_draws;
                }
            }
        }

        self.pass_timings.marker(&mut encoder, 4);
        if !aov_bypass && !low_power_wasm_sdr {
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

        let oa_replaces_bloom =
            !aov_bypass && !temporal_recorded && use_hdr_scene && self.bloom.is_some()
                && self.sota16.post_optics.output_adapt_active();
        if !low_power_wasm_sdr && !temporal_recorded && !aov_bypass && !oa_replaces_bloom {
            if use_hdr_scene {
                if use_bloom {
                    run_bloom_passes(
                        &mut encoder,
                        self.bloom.as_ref().expect("active bloom chain"),
                        &self.queue,
                        &self.device,
                        &view,
                        self.clear_color,
                    );
                    trace_counts.bloom_executed = true;
                } else if let Some(output) = self.output_chain.as_ref() {
                    output.composite(&mut encoder, &view);
                    trace_counts.output_chain_executed = true;
                }
            } else if let Some(output) = self.output_chain.as_ref() {
                output.composite(&mut encoder, &view);
                trace_counts.output_chain_executed = true;
            }
        }

        if !aov_bypass && !low_power_wasm_sdr {
            let ae_dispatches = if let Some(b) = self.bloom.as_ref() {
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

    /// Record scheduled temporal output using internal renderer-owned motion vectors and reactive mask.
    pub fn record_scheduled_temporal_output_auto(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        target: &etalon::TextureView,
        schedule: crate::render::frame_graph::TemporalOutputSchedule,
    ) -> bool {
        let schedule = self.effective_temporal_schedule(schedule);
        if !schedule.is_valid() {
            return false;
        }
        let Some(temporal_extent) = self.temporal_resolve.as_ref().map(|owner| owner.extent())
        else {
            return false;
        };
        let extent = (self.width, self.height);
        if extent != temporal_extent || (schedule.reads_history && !self.temporal_history_valid()) {
            return false;
        }
        let Some(scene) = self.temporal_scene_color_view().cloned() else {
            return false;
        };
        let Some(temporal) = self.temporal_resolve.as_ref() else {
            return false;
        };
        if !temporal.scheduled_output_is_admissible(
            extent,
            schedule,
            self.hdr_exposure_ev,
            self.white_balance_gains,
        ) {
            return false;
        }
        let Some(temporal) = self.temporal_resolve.as_mut() else {
            return false;
        };
        let eff_near = self.camera_ext.effective_near_plane(&self.camera);
        let eff_far = self.camera_ext.far_plane.max(eff_near * 4.0 + 10.0);
        if !temporal.record_linear_depth_producer(
            &self.device,
            &self.queue,
            encoder,
            self.scene_depth.view(),
            eff_near,
            eff_far,
        ) {
            return false;
        }
        let current_linear_depth = temporal.linear_depth_view().clone();
        let Some(producers) = self.temporal_producers.as_ref() else {
            return false;
        };
        let inputs = temporal_resolve_gpu::TemporalResolveInputs {
            extent,
            current_scene: &scene,
            current_linear_depth: &current_linear_depth,
            motion_vectors: producers.motion_view(),
            reactive_mask: producers.reactive_view(),
        };
        let (taa_gamma, taa_cas, taa_jitter) = self.sota16.post_optics.taa_tuning();
        let Some(temporal) = self.temporal_resolve.as_mut() else {
            return false;
        };
        temporal.set_taa_tuning(taa_gamma, taa_cas, taa_jitter);
        let recorded = temporal.record_scheduled_output(
            &self.device,
            &self.queue,
            encoder,
            inputs,
            target,
            schedule,
            self.hdr_exposure_ev,
            self.white_balance_gains,
            self.color_format.has_srgb_suffix(),
        );
        if recorded {
            self.temporal_reset_pending = false;
        }
        recorded
    }

    /// Record scheduled temporal output using explicit producer views.
    pub fn record_scheduled_temporal_output_from_producers(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        producers: TemporalProducerViews<'_>,
        target: &etalon::TextureView,
        schedule: crate::render::frame_graph::TemporalOutputSchedule,
    ) -> bool {
        let schedule = self.effective_temporal_schedule(schedule);
        let has_motion = producers.motion_vectors.is_some();
        let has_reactive = producers.reactive_mask.is_some();
        if !schedule.is_valid() || !has_motion || !has_reactive {
            return false;
        }
        let Some(temporal_extent) = self.temporal_resolve.as_ref().map(|owner| owner.extent())
        else {
            return false;
        };
        if producers.extent != temporal_extent
            || (schedule.reads_history && !self.temporal_history_valid())
        {
            return false;
        }
        let Some(scene) = self.temporal_scene_color_view().cloned() else {
            return false;
        };
        let Some(temporal) = self.temporal_resolve.as_ref() else {
            return false;
        };
        if !temporal.scheduled_output_is_admissible(
            producers.extent,
            schedule,
            self.hdr_exposure_ev,
            self.white_balance_gains,
        ) {
            return false;
        }
        if producers.current_linear_depth.is_none() {
            let Some(temporal) = self.temporal_resolve.as_mut() else {
                return false;
            };
            let eff_near = self.camera_ext.effective_near_plane(&self.camera);
            let eff_far = self.camera_ext.far_plane.max(eff_near * 4.0 + 10.0);
            if !temporal.record_linear_depth_producer(
                &self.device,
                &self.queue,
                encoder,
                self.scene_depth.view(),
                eff_near,
                eff_far,
            ) {
                return false;
            }
        }
        let (taa_gamma, taa_cas, taa_jitter) = self.sota16.post_optics.taa_tuning();
        let Some(temporal) = self.temporal_resolve.as_mut() else {
            return false;
        };
        temporal.set_taa_tuning(taa_gamma, taa_cas, taa_jitter);
        let current_linear_depth = producers
            .current_linear_depth
            .cloned()
            .unwrap_or_else(|| temporal.linear_depth_view().clone());
        let motion_vectors = match producers.motion_vectors {
            Some(v) => v,
            None => return false,
        };
        let reactive_mask = match producers.reactive_mask {
            Some(v) => v,
            None => return false,
        };
        let inputs = temporal_resolve_gpu::TemporalResolveInputs {
            extent: producers.extent,
            current_scene: &scene,
            current_linear_depth: &current_linear_depth,
            motion_vectors,
            reactive_mask,
        };
        let recorded = temporal.record_scheduled_output(
            &self.device,
            &self.queue,
            encoder,
            inputs,
            target,
            schedule,
            self.hdr_exposure_ev,
            self.white_balance_gains,
            self.color_format.has_srgb_suffix(),
        );
        if recorded {
            self.temporal_reset_pending = false;
        }
        recorded
    }
}
