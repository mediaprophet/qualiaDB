// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Compute prepasses and HDR scene pass recording for PortalGpu.

use super::super::{ambient_draw_instances, PortalGpu, HDR_FORMAT};
use crate::container_10d::OpacityMode;
use crate::render::frame_graph::{CompiledSchedule, PassId};

impl PortalGpu {
    pub(super) fn record_compute_prepasses(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        time: f32,
        emulated_storage_backend: bool,
        _low_power_wasm_sdr: bool,
        schedule: &CompiledSchedule,
        trace_counts: &mut super::verification::FramePassCounts,
    ) -> Result<(), String> {
        let compute_supported = self.device.limits().max_compute_workgroups_per_dimension > 0;
        self.update_mesh_instance_visibility();
        self.rebind_svt_materials_if_needed()?;
        trace_counts.svt_feedback_pass = if schedule.contains(PassId::SvtFeedback)
            && self
                .svt
                .as_ref()
                .is_some_and(|s| s.has_registered_textures())
            && self.mesh.is_some()
        {
            let prev_encoder = std::mem::replace(
                encoder,
                self.sota16
                    .encoder_guard
                    .create_command_encoder(&self.device, "portal-viewport-post-svt-encoder")
                    .map_err(|e| format!("encoder budget exceeded: {e:?}"))?,
            );
            self.queue.submit(Some(prev_encoder.finish()));
            self.run_svt_feedback_pass()?
        } else {
            None
        };
        trace_counts.wind_field_pass = (compute_supported && schedule.contains(PassId::WindField))
            .then(|| self.sota16.wind_field.as_mut().and_then(|wf| wf.record_pass(&self.queue, encoder, time)))
            .flatten();
        let wind_snapshot = self.sota16.wind_field.as_ref().map(|wf| wf.active_advection_snapshot(time));
        trace_counts.cohort_deform_pass = (compute_supported && schedule.contains(PassId::CohortDeform))
            .then(|| {
                let wind_speed = self.sota16.wind_field.as_ref().map_or(0.0, |wf| wf.wind_speed_m_s());
                self.cohort_deform.as_mut().and_then(|cd| {
                    if let Some(w) = wind_snapshot { cd.sync_from_wind_snapshot(w); }
                    cd.record_pass(&self.queue, encoder, time, wind_speed, self.mesh_generation)
                })
            })
            .flatten();
        if trace_counts.cohort_deform_pass.is_some() { self.mark_dynamic_shadow_dirty(); }
        trace_counts.meshlet_cut_pass = (compute_supported && schedule.contains(PassId::MeshletCut))
            .then(|| {
                let (meshlet_eye, _fwd, _up, _tgt) = crate::render::portal_camera_ext::effective_eye_forward_up_target(&self.camera, &self.camera_ext);
                self.meshlet_dag.as_mut().and_then(|md| md.record_cut_pass(&self.queue, encoder, meshlet_eye, self.height, self.mesh_generation))
            })
            .flatten();
        // SHD-05: Always populate IBL cubemaps (GPU compute or CPU fallback on WebGL2/emulated storage).
        trace_counts.ibl_convolve_dispatches =
            self.record_ibl_cubemap_pass(encoder, emulated_storage_backend);
        // REQ-RENDER-02: Local lights, HZB/frustum cull, grass, and shadows stay active on low-power SDR.
        trace_counts.cluster_light_pass = self.record_cluster_light_pass(encoder);
        trace_counts.ddgi_gi_pass = (compute_supported && schedule.contains(PassId::DdgiTrace)).then(|| self.record_ddgi_gi_pass(encoder)).flatten();
        trace_counts.hzb_cull_stats = schedule.contains(PassId::HzbIndirectCull).then(|| self.record_hzb_indirect_cull_pass(encoder, time)).flatten();
        trace_counts.biome_grass_stats = schedule.contains(PassId::BiomeGrassCompute).then(|| self.record_biome_grass_compute_pass(encoder, time)).flatten();
        self.write_ao_uniform(encoder);
        self.pass_timings.marker(encoder, 0);
        trace_counts.ao_prepass_draws = schedule.contains(PassId::AoCompute).then(|| self.record_ao_pass(encoder)).flatten();
        self.pass_timings.marker(encoder, 1);
        trace_counts.sun_shadow_pass = schedule.contains(PassId::ShadowCascade(0)).then(|| self.record_sun_shadow_pass(encoder)).flatten();
        trace_counts.local_shadow_atlas_pass = schedule.contains(PassId::LocalShadowAtlas).then(|| self.record_local_shadow_atlas_pass(encoder)).flatten();
        let shadow_view_for_fog = self.shadow_target.as_ref().map(|t| &t.array_view).unwrap_or(&self.shadow_fallback_array_view);
        let live_csm0_vp = (self.shadows_enabled() && self.shadow_target.is_some()).then(|| self.shadow_uniform_cpu.light_view_projection[0]);
        let (fog_eye, ..) = crate::render::portal_camera_ext::effective_eye_forward_up_target(&self.camera, &self.camera_ext);
        let fog_near = self.camera_ext.effective_near_plane(&self.camera).max(0.05);
        let fog_inv_vp = super::gi_reflections_pipelines::invert_mat4(self.active_camera_uniform(self.tensor_raw_buf.is_some()).view_projection);
        trace_counts.volumetric_fog_pass = schedule.contains(PassId::VolumetricFogCompute)
            .then(|| self.sota16.volumetric_fog.as_mut().and_then(|vf| {
                vf.sync_camera(fog_inv_vp, fog_eye, fog_near);
                vf.record_pass(&self.device, &self.queue, encoder, shadow_view_for_fog, &self.shadow_sampler, live_csm0_vp, wind_snapshot)
            }))
            .flatten();
        self.pass_timings.marker(encoder, 2);
        trace_counts.picking_draws = schedule.contains(PassId::SemanticPicking).then(|| self.record_picking_pass(encoder)).flatten();
        self.pass_timings.marker(encoder, 3);
        Ok(())
    }

    pub(super) fn record_hdr_scene_passes(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        view: &etalon::TextureView,
        temporal_scene_view: Option<&etalon::TextureView>,
        emulated_storage_backend: bool,
        schedule: &CompiledSchedule,
        trace_counts: &mut super::verification::FramePassCounts,
    ) {
        let use_msaa_foliage = schedule.contains(PassId::MsaaFoliageMask)
            && !emulated_storage_backend
            && self.mesh_has_mask_draws()
            && self
                .sota16
                .anvil_knobs
                .map_or(true, |k| k.profile.as_u8() >= 1);
        let need_water_split = schedule.contains(PassId::WaterSnapshot)
            && self.water.has_geometry()
            && self.water.snapshot_supported();
        let can_copy_hdr_tex = self.bloom.is_some() && temporal_scene_view.is_none();
        let render_opaque_to_water_snap = need_water_split && !can_copy_hdr_tex;

        if render_opaque_to_water_snap {
            let _ = self
                .water
                .opaque_prepass_color_view(&self.device, self.width, self.height, HDR_FORMAT);
        }
        if use_msaa_foliage {
            let _ = self.ensure_msaa_foliage_overlay(HDR_FORMAT);
        }

        let scene_view = temporal_scene_view
            .cloned()
            .or_else(|| self.bloom.as_ref().map(|b| b.hdr_view.clone()))
            .or_else(|| {
                self.output_chain
                    .as_ref()
                    .map(|o| o.scene_view().clone())
            })
            .unwrap_or_else(|| view.clone());

        // Step (a): Opaque (+ alpha-mask when 4x MSAA overlay is inactive) scene pass.
        {
            let opaque_target = if render_opaque_to_water_snap {
                self.water
                    .opaque_prepass_color_view(&self.device, self.width, self.height, HDR_FORMAT)
                    .cloned()
                    .unwrap_or_else(|| scene_view.clone())
            } else {
                scene_view.clone()
            };
            let rev_z = self.camera_ext.reverse_z_infinite;
            let mesh_hdr = self.mesh_pipeline_hdr.as_ref();
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("portal-hdr-scene-opaque"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: &opaque_target,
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
                        load: etalon::LoadOp::Clear(if rev_z { 0.0 } else { 1.0 }),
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
                    terrain.record(
                        &mut pass,
                        &self.mesh_frame_bind,
                        &self.mesh_model_bind,
                        true,
                        rev_z,
                    ),
                );
            }
            if let Some(holo) = self.sota16.plenum_holo.as_ref() {
                let (eye, _f, _u, _t) = crate::render::portal_camera_ext::effective_eye_forward_up_target(&self.camera, &self.camera_ext);
                let vp = self.active_camera_uniform(false).view_projection;
                if holo.record(&self.queue, &mut pass, vp, eye, self.camera.sun_dir, true, rev_z) {
                    trace_counts.holographic_drew = true;
                }
            }
            if let Some(slab) = self.indirect_slab.as_ref() {
                let (slab_op, slab_al) = slab.record(&mut pass, &self.mesh_frame_bind, true, rev_z);
                trace_counts.slab_opaque_draws =
                    trace_counts.slab_opaque_draws.saturating_add(slab_op);
                trace_counts.slab_alpha_draws =
                    trace_counts.slab_alpha_draws.saturating_add(slab_al);
            }
            if let Some(bg) = self.biome_grass.as_ref() {
                trace_counts.biome_grass_draws = trace_counts
                    .biome_grass_draws
                    .saturating_add(bg.record(&mut pass, &self.mesh_frame_bind, true, rev_z));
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
                    let mut active_key: Option<(bool, bool)> = None;
                    pass.set_bind_group(0, &self.mesh_frame_bind, &[]);
                    pass.set_bind_group(1, &self.mesh_model_bind, &[]);
                    pass.set_bind_group(3, self.visible_mesh_instances.bind_group(), &[]);
                    pass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
                    pass.set_vertex_buffer(1, mesh.color_buf.slice(..));
                    pass.set_vertex_buffer(2, mesh.normal_buf.slice(..));
                    pass.set_vertex_buffer(3, mesh.tangent_buf.slice(..));
                    pass.set_vertex_buffer(4, mesh.uv_buf.slice(..));
                    pass.set_vertex_buffer(5, mesh.skin_morph_buf.slice(..));
                    pass.set_index_buffer(mesh.index_buf.slice(..), mesh.index_format);
                    for draw in &mesh.material_gpu.draws {
                        if draw.opacity_mode == OpacityMode::Blend
                            || (use_msaa_foliage && draw.opacity_mode == OpacityMode::Mask)
                        {
                            continue;
                        }
                        let key = (draw.missing_material_maps, draw.double_sided);
                        if active_key != Some(key) {
                            pass.set_pipeline(mesh_pipe.select_for_draw_depth(key.0, key.1, rev_z));
                            active_key = Some(key);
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
            }
            self.record_resident_slots_opaque(&mut pass, true, trace_counts);
        }

        // Step (a2): Dedicated 4x MSAA + alpha-to-coverage foliage mask pass (SHD-09).
        if use_msaa_foliage {
            let opaque_target = if render_opaque_to_water_snap {
                self.water
                    .opaque_prepass_color_view(&self.device, self.width, self.height, HDR_FORMAT)
                    .cloned()
                    .unwrap_or_else(|| scene_view.clone())
            } else {
                scene_view.clone()
            };
            self.record_msaa_foliage_mask_pass(encoder, &opaque_target, true, trace_counts);
        }

        // Step (b): Copy real opaque scene color + R32Float depth snapshot for water refraction (SHD-03).
        if need_water_split {
            let src_tex = if can_copy_hdr_tex {
                self.bloom.as_ref().map(|b| &b.hdr_texture)
            } else {
                None
            };
            self.water.prepare_scene_snapshot(
                &self.device,
                &self.queue,
                encoder,
                self.width,
                self.height,
                HDR_FORMAT,
                src_tex,
                self.scene_depth.view(),
            );
        }

        // Step (c): Transparent meshes, water (binding real scene color + depth), holographic, projector, ambient.
        {
            let ambient_hdr = self.ambient_pipeline_hdr.as_ref().expect("ambient hdr");
            let projector_hdr = self.projector_pipeline_hdr.as_ref().expect("projector hdr");
            let color_load = if render_opaque_to_water_snap {
                etalon::LoadOp::Clear(etalon::Color::BLACK)
            } else {
                etalon::LoadOp::Load
            };
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("portal-hdr-scene-post-opaque"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: &scene_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: etalon::Operations {
                        load: color_load,
                        store: etalon::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(etalon::RenderPassDepthStencilAttachment {
                    view: self.scene_depth.view(),
                    depth_ops: Some(etalon::Operations {
                        load: etalon::LoadOp::Load,
                        store: etalon::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: None,
            });
            if render_opaque_to_water_snap {
                self.water.record_opaque_color_blit(&mut pass, true);
            }
            if let (Some(mesh), Some(blend_pipe)) =
                (self.mesh.as_ref(), self.mesh_pipeline_hdr_blend.as_ref())
            {
                if !mesh.material_gpu.transparent_draw_order.is_empty() {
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
                    pass.set_index_buffer(mesh.index_buf.slice(..), mesh.index_format);
                    for &draw_index in &mesh.material_gpu.transparent_draw_order {
                        let draw = &mesh.material_gpu.draws[draw_index];
                        if material_variant != Some(draw.missing_material_maps) {
                            pass.set_pipeline(blend_pipe.select_for_draw_depth(
                                draw.missing_material_maps,
                                true,
                                self.camera_ext.reverse_z_infinite,
                            ));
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
            }
            self.record_resident_slots_blend(&mut pass, true, trace_counts);
            trace_counts.water_drew = self.water.record(
                &mut pass,
                &self.mesh_frame_bind,
                &self.mesh_model_bind,
                true,
                self.camera_ext.reverse_z_infinite,
            );
            trace_counts.holographic_drew =
                self.record_holographic(&mut pass, true) || trace_counts.holographic_drew;
            if let Some(tile_emf) = self.sota16.tile_emf_ring0.as_ref() {
                let (eye, _f, _u, _t) = crate::render::portal_camera_ext::effective_eye_forward_up_target(&self.camera, &self.camera_ext);
                let vp = self.active_camera_uniform(false).view_projection;
                let _ = tile_emf.record(
                    &self.queue,
                    &mut pass,
                    vp,
                    eye,
                    self.camera.sun_dir,
                    self.camera.sun_intensity,
                    0.0,
                    true,
                    self.camera_ext.reverse_z_infinite,
                );
            }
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
        if let Some(slab) = self.indirect_slab.as_mut() {
            slab.mark_scene_depth_valid();
        }
        trace_counts.gi_reflections_pass = if schedule.contains(PassId::GiGBuffer) {
            self.record_gi_reflections_pass(encoder)
        } else {
            None
        };
        if schedule.contains(PassId::RefractionGlass)
            && self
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
        if schedule.contains(PassId::VolumetricFogComposite) {
            if let Some(vf) = self.sota16.volumetric_fog.as_mut() {
                let comp_draws = vf.record_composite(
                    &self.device,
                    encoder,
                    self.scene_depth.view(),
                    &scene_view,
                    true,
                );
                if let Some(vf_trace) = trace_counts.volumetric_fog_pass.as_mut() {
                    vf_trace.composite_draws = comp_draws;
                }
            }
        }
    }
}
