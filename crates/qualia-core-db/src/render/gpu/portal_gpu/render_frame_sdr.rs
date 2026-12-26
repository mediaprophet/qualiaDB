//! SDR scene pass recording and scheduled temporal output methods for PortalGpu.

use super::super::{
    ambient_draw_instances, output_pass, temporal_resolve_gpu, PortalGpu, TemporalProducerViews,
};

impl PortalGpu {
    pub(super) fn record_sdr_scene_passes(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        view: &etalon::TextureView,
        temporal_scene_view: Option<&etalon::TextureView>,
        aov_bypass: bool,
        low_power_wasm_sdr: bool,
        trace_counts: &mut super::verification::FramePassCounts,
    ) {
        {
            let scene_target = if aov_bypass || low_power_wasm_sdr {
                view
            } else {
                temporal_scene_view
                    .or_else(|| {
                        self.output_chain
                            .as_ref()
                            .map(output_pass::OutputChain::scene_view)
                    })
                    .unwrap_or(view)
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
                        encoder,
                        mc,
                        off_tex,
                        view,
                        self.scene_depth.view(),
                        &self.ibl_cubemap.brdf_lut_view,
                        cam_u,
                        false,
                    );
                }
            }
        }
        if !low_power_wasm_sdr && !aov_bypass && temporal_scene_view.is_none() {
            if let Some(vf) = self.sota16.volumetric_fog.as_mut() {
                let comp_draws = vf.record_composite(
                    &self.device,
                    encoder,
                    self.scene_depth.view(),
                    view,
                    false,
                );
                if let Some(vf_trace) = trace_counts.volumetric_fog_pass.as_mut() {
                    vf_trace.composite_draws = comp_draws;
                }
            }
        }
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
