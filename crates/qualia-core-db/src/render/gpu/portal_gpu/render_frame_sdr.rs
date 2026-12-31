// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! SDR scene pass recording for PortalGpu.

use super::super::{ambient_draw_instances, PortalGpu};
use crate::container_10d::OpacityMode;
use crate::render::frame_graph::{CompiledSchedule, PassId};

impl PortalGpu {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record_sdr_scene_passes(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        view: &etalon::TextureView,
        temporal_scene_view: Option<&etalon::TextureView>,
        time: f32,
        aov_bypass: bool,
        emulated_storage_backend: bool,
        low_power_wasm_sdr: bool,
        schedule: &CompiledSchedule,
        trace_counts: &mut super::verification::FramePassCounts,
    ) {
        trace_counts.biome_grass_stats = if schedule.contains(PassId::BiomeGrassCompute) {
            self.record_biome_grass_compute_pass(encoder, time)
        } else {
            None
        };
        let scene_target = if aov_bypass || low_power_wasm_sdr {
            view.clone()
        } else {
            temporal_scene_view
                .cloned()
                .or_else(|| {
                    self.output_chain
                        .as_ref()
                        .map(|o| o.scene_view().clone())
                })
                .unwrap_or_else(|| view.clone())
        };
        let clear = if aov_bypass {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            self.clear_color
        };
        let use_msaa_foliage = schedule.contains(PassId::MsaaFoliageMask)
            && !emulated_storage_backend
            && !aov_bypass
            && self.mesh_has_mask_draws()
            && self
                .sota16
                .anvil_knobs
                .map_or(true, |k| k.profile.as_u8() >= 1);
        let need_water_split = schedule.contains(PassId::WaterSnapshot)
            && !aov_bypass
            && self.water.has_geometry()
            && self.water.snapshot_supported();
        let can_copy_offscreen = self.offscreen_texture.is_some()
            && temporal_scene_view.is_none()
            && (low_power_wasm_sdr || self.output_chain.is_none());
        let render_opaque_to_water_snap = need_water_split && !can_copy_offscreen;

        if render_opaque_to_water_snap {
            let _ = self.water.opaque_prepass_color_view(
                &self.device,
                self.width,
                self.height,
                self.color_format,
            );
        }
        if use_msaa_foliage {
            let _ = self.ensure_msaa_foliage_overlay(self.color_format);
        }

        // Step (a): Opaque (+ alpha-mask when 4x MSAA overlay is inactive) SDR scene pass.
        {
            let opaque_target = if render_opaque_to_water_snap {
                self.water
                    .opaque_prepass_color_view(
                        &self.device,
                        self.width,
                        self.height,
                        self.color_format,
                    )
                    .cloned()
                    .unwrap_or_else(|| scene_target.clone())
            } else {
                scene_target.clone()
            };
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("portal-phenomenal-pass-opaque"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: &opaque_target,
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
                        load: etalon::LoadOp::Clear(if self.camera_ext.reverse_z_infinite {
                            0.0
                        } else {
                            1.0
                        }),
                        store: etalon::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: None,
            });
            let rev_z = self.camera_ext.reverse_z_infinite;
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
                        rev_z,
                    ),
                );
            }
            if !aov_bypass && !emulated_storage_backend {
                if let Some(holo) = self.sota16.plenum_holo.as_ref() {
                    let (eye, _f, _u, _t) = crate::render::portal_camera_ext::effective_eye_forward_up_target(&self.camera, &self.camera_ext);
                    let vp = self.active_camera_uniform(false).view_projection;
                    if holo.record(&self.queue, &mut pass, vp, eye, self.camera.sun_dir, false, rev_z) {
                        trace_counts.holographic_drew = true;
                    }
                }
            }
            if let Some(slab) = self.indirect_slab.as_ref() {
                let (slab_op, slab_al) = slab.record(&mut pass, &self.mesh_frame_bind, false, rev_z);
                trace_counts.slab_opaque_draws =
                    trace_counts.slab_opaque_draws.saturating_add(slab_op);
                trace_counts.slab_alpha_draws =
                    trace_counts.slab_alpha_draws.saturating_add(slab_al);
            }
            if let Some(bg) = self.biome_grass.as_ref() {
                trace_counts.biome_grass_draws = trace_counts
                    .biome_grass_draws
                    .saturating_add(bg.record(&mut pass, &self.mesh_frame_bind, false, rev_z));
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
                            pass.set_pipeline(
                                self.mesh_pipeline.select_for_draw_depth(key.0, key.1, rev_z),
                            );
                            active_key = Some(key);
                        }
                        pass.set_bind_group(
                            2,
                            mesh.webgl2_material_bgs
                                .as_ref()
                                .map_or(&mesh.material_gpu.material_bind_groups[draw.material_index], |g| {
                                    &g.bind_groups[draw.material_index]
                                }),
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
            self.record_resident_slots_opaque(&mut pass, false, trace_counts);
        }

        // Step (a2): Dedicated 4x MSAA + alpha-to-coverage foliage mask pass (SHD-09).
        if use_msaa_foliage {
            let opaque_target = if render_opaque_to_water_snap {
                self.water
                    .opaque_prepass_color_view(
                        &self.device,
                        self.width,
                        self.height,
                        self.color_format,
                    )
                    .cloned()
                    .unwrap_or_else(|| scene_target.clone())
            } else {
                scene_target.clone()
            };
            self.record_msaa_foliage_mask_pass(encoder, &opaque_target, false, trace_counts);
        }

        // Step (b): Copy real opaque scene color + R32Float depth snapshot for water refraction (SHD-03).
        if need_water_split {
            let src_tex = if can_copy_offscreen {
                self.offscreen_texture.as_ref()
            } else {
                None
            };
            self.water.prepare_scene_snapshot(
                &self.device,
                &self.queue,
                encoder,
                self.width,
                self.height,
                self.color_format,
                src_tex,
                self.scene_depth.view(),
            );
        }

        // Step (c): Transparent meshes, water (binding real scene color + depth), holographic, projector, ambient.
        {
            let color_load = if render_opaque_to_water_snap {
                etalon::LoadOp::Clear(etalon::Color::BLACK)
            } else {
                etalon::LoadOp::Load
            };
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("portal-phenomenal-pass-post-opaque"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: &scene_target,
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
                self.water.record_opaque_color_blit(&mut pass, false);
            }
            if let Some(mesh) = self.mesh.as_ref() {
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
                            pass.set_pipeline(self.mesh_pipeline_blend.select_for_draw_depth(
                                draw.missing_material_maps,
                                true,
                                self.camera_ext.reverse_z_infinite,
                            ));
                            material_variant = Some(draw.missing_material_maps);
                        }
                        pass.set_bind_group(
                            2,
                            mesh.webgl2_material_bgs
                                .as_ref()
                                .map_or(&mesh.material_gpu.material_bind_groups[draw.material_index], |g| {
                                    &g.bind_groups[draw.material_index]
                                }),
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
            self.record_resident_slots_blend(&mut pass, false, trace_counts);
            if !aov_bypass {
                trace_counts.water_drew = self.water.record(
                    &mut pass,
                    &self.mesh_frame_bind,
                    &self.mesh_model_bind,
                    false,
                    self.camera_ext.reverse_z_infinite,
                );
                trace_counts.holographic_drew =
                    self.record_holographic(&mut pass, false) || trace_counts.holographic_drew;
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
                        time,
                        false,
                        self.camera_ext.reverse_z_infinite,
                    );
                }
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
        if let Some(slab) = self.indirect_slab.as_mut() {
            slab.mark_scene_depth_valid();
        }
        if schedule.contains(PassId::RefractionGlass)
            && !low_power_wasm_sdr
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
        if schedule.contains(PassId::VolumetricFogComposite)
            && !low_power_wasm_sdr
            && !aov_bypass
            && temporal_scene_view.is_none()
        {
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
}
