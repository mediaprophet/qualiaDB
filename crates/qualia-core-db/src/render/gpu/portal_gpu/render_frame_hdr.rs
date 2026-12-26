//! Compute prepasses and HDR scene pass recording for PortalGpu.

use super::super::{ambient_draw_instances, output_pass, PortalGpu};

impl PortalGpu {
    pub(super) fn record_compute_prepasses(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        time: f32,
        emulated_storage_backend: bool,
        low_power_wasm_sdr: bool,
        trace_counts: &mut super::verification::FramePassCounts,
    ) -> Result<(), String> {
        self.update_mesh_instance_visibility();
        self.rebind_svt_materials_if_needed()?;
        trace_counts.svt_feedback_pass = if !low_power_wasm_sdr
            && self.svt.as_ref().is_some_and(|s| s.has_registered_textures())
            && self.mesh.is_some()
        {
            // Flush camera/model uniform belt copies so the GPU feedback pass sees this frame's exact transforms.
            let prev_encoder = std::mem::replace(
                encoder,
                self.sota16
                    .encoder_guard
                    .create_command_encoder(&self.device, "portal-viewport-post-svt-encoder")
                    .map_err(|e| format!("encoder budget exceeded: {e:?}"))?,
            );
            self.queue.submit(Some(prev_encoder.finish()));
            let summary = self.run_svt_feedback_pass()?;
            summary
        } else {
            None
        };
        trace_counts.wind_field_pass = if low_power_wasm_sdr {
            None
        } else {
            self.sota16
                .wind_field
                .as_mut()
                .and_then(|wf| wf.record_pass(&self.queue, encoder, time))
        };
        trace_counts.cohort_deform_pass = if low_power_wasm_sdr {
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
                    encoder,
                    time,
                    wind_speed,
                    self.mesh_generation,
                )
            })
        };
        if trace_counts.cohort_deform_pass.is_some() {
            self.shadow_map_dirty = true;
        }
        trace_counts.meshlet_cut_pass = if low_power_wasm_sdr {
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
                    encoder,
                    meshlet_eye,
                    self.height,
                    self.mesh_generation,
                )
            })
        };
        trace_counts.ibl_convolve_dispatches = if emulated_storage_backend {
            None
        } else {
            self.record_ibl_cubemap_pass(encoder)
        };
        trace_counts.cluster_light_pass = if low_power_wasm_sdr {
            None
        } else {
            self.record_cluster_light_pass(encoder)
        };
        trace_counts.ddgi_gi_pass = if low_power_wasm_sdr {
            None
        } else {
            self.record_ddgi_gi_pass(encoder)
        };
        trace_counts.hzb_cull_stats = if low_power_wasm_sdr {
            None
        } else {
            self.record_hzb_indirect_cull_pass(encoder, time)
        };
        trace_counts.biome_grass_stats = if low_power_wasm_sdr {
            None
        } else {
            self.record_biome_grass_compute_pass(encoder, time)
        };
        self.write_ao_uniform(encoder);
        self.pass_timings.marker(encoder, 0);
        trace_counts.ao_prepass_draws = self.record_ao_pass(encoder);
        self.pass_timings.marker(encoder, 1);
        trace_counts.sun_shadow_pass = self.record_sun_shadow_pass(encoder);
        trace_counts.local_shadow_atlas_pass = self.record_local_shadow_atlas_pass(encoder);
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
        trace_counts.volumetric_fog_pass = self.sota16.volumetric_fog.as_mut().and_then(|vf| {
            vf.record_pass(
                &self.device,
                &self.queue,
                encoder,
                shadow_view_for_fog,
                &self.shadow_sampler,
                live_csm0_vp,
            )
        });
        self.pass_timings.marker(encoder, 2);
        trace_counts.picking_draws = self.record_picking_pass(encoder);
        self.pass_timings.marker(encoder, 3);

        Ok(())
    }

    pub(super) fn record_hdr_scene_passes(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        view: &etalon::TextureView,
        temporal_scene_view: Option<&etalon::TextureView>,
        trace_counts: &mut super::verification::FramePassCounts,
    ) {
            let ambient_hdr = self.ambient_pipeline_hdr.as_ref().expect("ambient hdr");
            let projector_hdr = self.projector_pipeline_hdr.as_ref().expect("projector hdr");
            let mesh_hdr = self.mesh_pipeline_hdr.as_ref();

            {
                let scene_view = temporal_scene_view.unwrap_or_else(|| {
                    self.bloom
                        .as_ref()
                        .map(|bloom| &bloom.hdr_view)
                        .or_else(|| {
                            self.output_chain
                                .as_ref()
                                .map(output_pass::OutputChain::scene_view)
                        })
                        .unwrap_or(view)
                });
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
            trace_counts.gi_reflections_pass = self.record_gi_reflections_pass(encoder);
            if self
                .sota16
                .refraction_glass
                .as_ref()
                .is_some_and(|r| r.has_glass())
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
                            encoder,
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
            if let Some(vf) = self.sota16.volumetric_fog.as_mut() {
                let fog_scene_view = temporal_scene_view.unwrap_or_else(|| {
                    self.bloom
                        .as_ref()
                        .map(|bloom| &bloom.hdr_view)
                        .or_else(|| {
                            self.output_chain
                                .as_ref()
                                .map(output_pass::OutputChain::scene_view)
                        })
                        .unwrap_or(view)
                });
                let comp_draws = vf.record_composite(
                    &self.device,
                    encoder,
                    self.scene_depth.view(),
                    fog_scene_view,
                    true,
                );
                if let Some(vf_trace) = trace_counts.volumetric_fog_pass.as_mut() {
                    vf_trace.composite_draws = comp_draws;
                }
            }
    }
}
