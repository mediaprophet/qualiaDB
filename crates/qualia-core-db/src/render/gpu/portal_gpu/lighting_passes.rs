// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Ambient occlusion, split-cached cascaded sun shadows, and transparent draw sorting for PortalGpu.

#[path = "shadow_cache/mod.rs"]
pub(in crate::render::gpu) mod shadow_cache;

use super::super::{ao, create_mesh_frame_bind, motor_to_mat4_col, shadows, MeshGpu, PortalGpu};

fn draw_mesh_shadow_cascade<'a>(
    pass: &mut etalon::RenderPass<'a>,
    cascade: usize,
    shadow_pipeline: &'a etalon::RenderPipeline,
    shadow_uniform_bind: &'a etalon::BindGroup,
    mesh_model_bind: &'a etalon::BindGroup,
    mesh_instances: &'a super::super::instance_stream::GpuInstanceStream,
    mesh_instance_groups: &'a [super::super::instance_groups::MeshInstanceGroup],
    mesh: &'a MeshGpu,
    index_buf: &'a etalon::Buffer,
    index_format: etalon::IndexFormat,
    cascade_matrix: [[f32; 4]; 4],
    model_matrix: [[f32; 4]; 4],
    skip_frustum_cull: bool,
) -> u64 {
    let mut draws = 0u64;
    let _ = cascade;
    pass.set_pipeline(shadow_pipeline);
    pass.set_bind_group(0, shadow_uniform_bind, &[]);
    pass.set_bind_group(1, mesh_model_bind, &[]);
    pass.set_bind_group(3, mesh_instances.bind_group(), &[]);
    pass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
    pass.set_vertex_buffer(1, mesh.color_buf.slice(..));
    pass.set_vertex_buffer(2, mesh.uv_buf.slice(..));
    pass.set_vertex_buffer(3, mesh.skin_morph_buf.slice(..));
    pass.set_index_buffer(index_buf.slice(..), index_format);
    for draw in &mesh.shadow_draws {
        if mesh_instances.count() == 1
            && !skip_frustum_cull
            && shadows::aabb_outside_shadow_clip(
                draw.bounds_min,
                draw.bounds_max,
                cascade_matrix,
                model_matrix,
            )
        {
            continue;
        }
        pass.set_bind_group(
            2,
            &mesh.material_gpu.material_bind_groups[draw.material_index],
            &[draw.material_offset],
        );
        for (indices, instances) in super::super::instance_groups::draw_ranges(
            mesh_instance_groups,
            draw.first_index,
            draw.index_count,
            mesh_instances.count(),
            false,
        ) {
            pass.draw_indexed(indices, 0, instances);
            draws = draws.saturating_add(1);
        }
    }
    draws
}

impl PortalGpu {
    /// Marks only the dynamic shadow layer dirty (wind cohorts, skeletal skinning, moving props)
    /// without invalidating cached static terrain/building/slab shadow cascades.
    pub(in crate::render::gpu) fn mark_dynamic_shadow_dirty(&mut self) {
        if let Some(target) = self.shadow_target.as_mut() {
            target.split_cache.mark_dynamic_dirty();
        }
    }

    /// Invalidates all static shadow cache layers (terrain, static slab, or static mesh change).
    pub(in crate::render::gpu) fn mark_static_shadow_dirty(&mut self) {
        if let Some(target) = self.shadow_target.as_mut() {
            target.split_cache.mark_static_scene_changed();
        }
        self.shadow_map_dirty = true;
    }

    /// `sort_transparent_draws`.
    pub(super) fn sort_transparent_draws(&mut self) {
        let Some(mesh) = self.mesh.as_mut() else {
            return;
        };
        let (eye, forward, _up, _tgt) =
            crate::render::portal_camera_ext::effective_eye_forward_up_target(
                &self.camera,
                &self.camera_ext,
            );
        let model = motor_to_mat4_col(self.last_admitted);
        let draws = &mut mesh.material_gpu.draws;
        for &index in &mesh.material_gpu.transparent_draw_order {
            let draw = &mut draws[index];
            let point = draw.center;
            let world = [
                model[0][0] * point[0]
                    + model[1][0] * point[1]
                    + model[2][0] * point[2]
                    + model[3][0],
                model[0][1] * point[0]
                    + model[1][1] * point[1]
                    + model[2][1] * point[2]
                    + model[3][1],
                model[0][2] * point[0]
                    + model[1][2] * point[1]
                    + model[2][2] * point[2]
                    + model[3][2],
            ];
            let to_center = [world[0] - eye[0], world[1] - eye[1], world[2] - eye[2]];
            draw.sort_depth =
                to_center[0] * forward[0] + to_center[1] * forward[1] + to_center[2] * forward[2];
        }
        mesh.material_gpu
            .transparent_draw_order
            .sort_by(|left, right| {
                draws[*right]
                    .sort_depth
                    .total_cmp(&draws[*left].sort_depth)
                    .then_with(|| left.cmp(right))
            });
    }

    /// Records split static/dynamic 4-cascade CSM sun shadow depth passes (`0..active_cascades`)
    /// with texel-snapped cascade staggering (`C0=1, C1=2, C2=4, C3=8`) and native `u16` indices.
    /// Returns `(draws, cascades, resolution)` when any cascade rendered or copied.
    pub(super) fn record_sun_shadow_pass(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
    ) -> Option<(u64, usize, u32)> {
        let has_mesh = self
            .mesh
            .as_ref()
            .is_some_and(|mesh| mesh.receives_shadows && !mesh.shadow_draws.is_empty());
        let has_terrain = self.terrain.as_ref().is_some_and(|t| t.has_geometry());
        let has_slab = self.indirect_slab.as_ref().is_some_and(|s| s.has_geometry());
        if !self.shadow_enabled
            || (!has_mesh && !has_terrain && !has_slab)
            || self.camera.sun_intensity <= 0.0
        {
            return None;
        }
        let mesh_is_dynamic = self.skinning.is_active()
            || self.cohort_deform.as_ref().is_some_and(|cd| cd.is_active())
            || self.artefact_joint.is_some();
        let terrain_gen = self.terrain.as_ref().map_or(0, |t| t.generation());
        let slab_gen = self.indirect_slab.as_ref().map_or(0, |s| s.generation());
        let cohort_gen = self
            .cohort_deform
            .as_ref()
            .map_or(0, |cd| cd.deform_generation());
        let model_matrix = motor_to_mat4_col(self.last_admitted);
        let model_motor_bits: [u64; 8] = bytemuck::cast(model_matrix);
        let (eye, _fwd, _up, _tgt) =
            crate::render::portal_camera_ext::effective_eye_forward_up_target(
                &self.camera,
                &self.camera_ext,
            );
        let inputs_base = (
            self.camera.sun_dir,
            self.shadow_uniform_cpu.cascade_splits,
            eye,
            self.shadow_uniform_cpu.light_view_projection,
        );
        let (active_cascades, resolution, copy_supported, plan) = {
            let target = self.shadow_target.as_mut()?;
            target.split_cache.observe_scene_state(
                terrain_gen,
                slab_gen,
                self.mesh_generation,
                self.mesh_instances.count() as usize,
                cohort_gen,
                model_motor_bits,
                mesh_is_dynamic,
            );
            let active_cascades = target
                .active_cascades
                .clamp(1, shadows::CSM_4_CASCADE_COUNT);
            let inputs = shadow_cache::ShadowFrameInputs {
                sun_dir: inputs_base.0,
                resolution: target.resolution,
                active_cascades,
                splits: inputs_base.1,
                camera_anchor: inputs_base.2,
                light_vps: inputs_base.3,
                static_copy_supported: target.static_cache_copy_supported,
            };
            let plan = target.split_cache.plan_frame(&inputs);
            (
                active_cascades,
                target.resolution,
                target.static_cache_copy_supported,
                plan,
            )
        };
        if !plan.any_work() {
            self.shadow_map_dirty = false;
            return None;
        }
        const LABELS_STATIC: [&str; 4] = [
            "portal-sun-shadow-static-csm-0",
            "portal-sun-shadow-static-csm-1",
            "portal-sun-shadow-static-csm-2",
            "portal-sun-shadow-static-csm-3",
        ];
        const LABELS_DYN: [&str; 4] = [
            "portal-sun-shadow-dyn-csm-0",
            "portal-sun-shadow-dyn-csm-1",
            "portal-sun-shadow-dyn-csm-2",
            "portal-sun-shadow-dyn-csm-3",
        ];
        let mut total_draws = 0u64;
        {
            let target = self.shadow_target.as_ref()?;
            let use_split_cache = copy_supported && target.static_views.is_some();
            for cascade in 0..active_cascades {
                let cplan = plan.cascades[cascade];
                if !cplan.needs_any_work() {
                    continue;
                }
                let cascade_matrix = self.shadow_uniform_cpu.light_view_projection[cascade];
                if use_split_cache {
                    let static_views = target.static_views.as_ref().expect("checked");
                    if cplan.rebuild_static {
                        let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                            label: Some(LABELS_STATIC[cascade.min(3)]),
                            color_attachments: &[],
                            depth_stencil_attachment: Some(
                                etalon::RenderPassDepthStencilAttachment {
                                    view: &static_views[cascade],
                                    depth_ops: Some(etalon::Operations {
                                        load: etalon::LoadOp::Clear(1.0),
                                        store: etalon::StoreOp::Store,
                                    }),
                                    stencil_ops: None,
                                },
                            ),
                            occlusion_query_set: None,
                            multiview_mask: None,
                            timestamp_writes: None,
                        });
                        if has_mesh && !mesh_is_dynamic {
                            if let Some(mesh) = self.mesh.as_ref() {
                                total_draws = total_draws.saturating_add(draw_mesh_shadow_cascade(
                                    &mut pass,
                                    cascade,
                                    &self.shadow_pipelines[cascade],
                                    &self.shadow_uniform_bind,
                                    &self.mesh_model_bind,
                                    &self.mesh_instances,
                                    &self.mesh_instance_groups,
                                    mesh,
                                    &mesh.index_buf,
                                    mesh.index_format,
                                    cascade_matrix,
                                    model_matrix,
                                    false,
                                ));
                            }
                        }
                        if has_terrain {
                            if let Some(terrain) = self.terrain.as_ref() {
                                total_draws = total_draws.saturating_add(
                                    terrain.record_shadow_cascade(
                                        cascade,
                                        &mut pass,
                                        &self.shadow_uniform_bind,
                                        &self.mesh_model_bind,
                                    ),
                                );
                            }
                        }
                        if has_slab {
                            if let Some(slab) = self.indirect_slab.as_ref() {
                                total_draws = total_draws.saturating_add(
                                    slab.record_shadow_cascade(
                                        cascade,
                                        &mut pass,
                                        &self.shadow_uniform_bind,
                                    ),
                                );
                            }
                        }
                    }
                    if cplan.composite_static_copy {
                        let copied = target.copy_static_layer_to_active(encoder, cascade);
                        debug_assert!(copied, "static->active shadow layer copy failed");
                    }
                    if cplan.render_dynamic && has_mesh && mesh_is_dynamic {
                        let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                            label: Some(LABELS_DYN[cascade.min(3)]),
                            color_attachments: &[],
                            depth_stencil_attachment: Some(
                                etalon::RenderPassDepthStencilAttachment {
                                    view: &target.views[cascade],
                                    depth_ops: Some(etalon::Operations {
                                        load: etalon::LoadOp::Load,
                                        store: etalon::StoreOp::Store,
                                    }),
                                    stencil_ops: None,
                                },
                            ),
                            occlusion_query_set: None,
                            multiview_mask: None,
                            timestamp_writes: None,
                        });
                        if let Some(mesh) = self.mesh.as_ref() {
                            total_draws = total_draws.saturating_add(draw_mesh_shadow_cascade(
                                &mut pass,
                                cascade,
                                &self.shadow_pipelines[cascade],
                                &self.shadow_uniform_bind,
                                &self.mesh_model_bind,
                                &self.mesh_instances,
                                &self.mesh_instance_groups,
                                mesh,
                                &mesh.index_buf,
                                mesh.index_format,
                                cascade_matrix,
                                model_matrix,
                                self.skinning.is_active(),
                            ));
                        }
                    }
                } else {
                    // GLES/WebGL2 fallback (no Depth32Float t2t copy in etalon-hal/src/gles/queue.rs:808):
                    // still respects sun-angle hysteresis, static scene generation, and stagger cadence.
                    let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                        label: Some(LABELS_STATIC[cascade.min(3)]),
                        color_attachments: &[],
                        depth_stencil_attachment: Some(etalon::RenderPassDepthStencilAttachment {
                            view: &target.views[cascade],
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
                    if has_mesh {
                        if let Some(mesh) = self.mesh.as_ref() {
                            total_draws = total_draws.saturating_add(draw_mesh_shadow_cascade(
                                &mut pass,
                                cascade,
                                &self.shadow_pipelines[cascade],
                                &self.shadow_uniform_bind,
                                &self.mesh_model_bind,
                                &self.mesh_instances,
                                &self.mesh_instance_groups,
                                mesh,
                                &mesh.index_buf,
                                mesh.index_format,
                                cascade_matrix,
                                model_matrix,
                                self.skinning.is_active(),
                            ));
                        }
                    }
                    if has_terrain {
                        if let Some(terrain) = self.terrain.as_ref() {
                            total_draws = total_draws.saturating_add(terrain.record_shadow_cascade(
                                cascade,
                                &mut pass,
                                &self.shadow_uniform_bind,
                                &self.mesh_model_bind,
                            ));
                        }
                    }
                    if has_slab {
                        if let Some(slab) = self.indirect_slab.as_ref() {
                            total_draws = total_draws.saturating_add(slab.record_shadow_cascade(
                                cascade,
                                &mut pass,
                                &self.shadow_uniform_bind,
                            ));
                        }
                    }
                }
            }
        }
        if let Some(target) = self.shadow_target.as_mut() {
            target.split_cache.commit_plan(&plan);
        }
        self.shadow_map_dirty = false;
        Some((total_draws, active_cascades, resolution))
    }

    /// Records the local spot/point shadow atlas depth pass into allocated viewport tiles.
    /// Returns `Some((draws, active_slots, atlas_resolution))` when rendered.
    pub(super) fn record_local_shadow_atlas_pass(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
    ) -> Option<(u64, usize, u32)> {
        let atlas = self.local_shadow_atlas_target.as_ref()?;
        let has_mesh = self
            .mesh
            .as_ref()
            .is_some_and(|mesh| mesh.receives_shadows && !mesh.shadow_draws.is_empty());
        let has_terrain = self.terrain.as_ref().is_some_and(|t| t.has_geometry());
        let has_slab = self.indirect_slab.as_ref().is_some_and(|s| s.has_geometry());
        let slot_count = (self.local_shadow_atlas_uniform_cpu.atlas_params[0].round() as usize)
            .min(shadows::MAX_LOCAL_SHADOW_SLOTS);
        if !self.shadow_enabled || (!has_mesh && !has_terrain && !has_slab) || slot_count == 0 {
            return None;
        }
        let dirty =
            self.local_shadow_dirty || self.local_shadow_mesh_generation != self.mesh_generation;
        if !dirty {
            return None;
        }
        let resolution = atlas.resolution;
        let tile_size = (resolution / atlas.grid_dim.max(1)).max(1);
        let model_matrix = motor_to_mat4_col(self.last_admitted);
        let mut total_draws = 0u64;
        {
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("portal-local-shadow-atlas-depth-pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(etalon::RenderPassDepthStencilAttachment {
                    view: &atlas.view,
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
            for slot_idx in 0..slot_count {
                let slot = self.local_shadow_atlas_uniform_cpu.slots[slot_idx];
                let gx = (slot_idx as u32) % atlas.grid_dim.max(1);
                let gy = (slot_idx as u32) / atlas.grid_dim.max(1);
                let vx = gx * tile_size;
                let vy = gy * tile_size;
                pass.set_viewport(
                    vx as f32,
                    vy as f32,
                    tile_size as f32,
                    tile_size as f32,
                    0.0,
                    1.0,
                );
                pass.set_scissor_rect(vx, vy, tile_size, tile_size);
                let dyn_offset = (slot_idx as u32) * (shadows::LOCAL_SHADOW_UNIFORM_STRIDE as u32);
                if has_mesh {
                    if let Some(mesh) = self.mesh.as_ref() {
                        pass.set_pipeline(&self.local_shadow_pipeline);
                        pass.set_bind_group(0, &self.local_shadow_pass_bind, &[dyn_offset]);
                        pass.set_bind_group(1, &self.mesh_model_bind, &[]);
                        pass.set_bind_group(3, self.mesh_instances.bind_group(), &[]);
                        pass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
                        pass.set_vertex_buffer(1, mesh.color_buf.slice(..));
                        pass.set_vertex_buffer(2, mesh.uv_buf.slice(..));
                        pass.set_vertex_buffer(3, mesh.skin_morph_buf.slice(..));
                        pass.set_index_buffer(mesh.index_buf.slice(..), mesh.index_format);
                        for draw in &mesh.shadow_draws {
                            if self.mesh_instances.count() == 1
                                && !self.skinning.is_active()
                                && shadows::aabb_outside_shadow_clip(
                                    draw.bounds_min,
                                    draw.bounds_max,
                                    slot.light_view_projection,
                                    model_matrix,
                                )
                            {
                                continue;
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
                                self.mesh_instances.count(),
                                false,
                            ) {
                                pass.draw_indexed(indices, 0, instances);
                                total_draws = total_draws.saturating_add(1);
                            }
                        }
                    }
                }
                if has_terrain {
                    if let Some(terrain) = self.terrain.as_ref() {
                        total_draws = total_draws.saturating_add(terrain.record_local_shadow(
                            &mut pass,
                            &self.local_shadow_pass_bind,
                            dyn_offset,
                            &self.mesh_model_bind,
                        ));
                    }
                }
                if has_slab {
                    if let Some(slab) = self.indirect_slab.as_ref() {
                        total_draws = total_draws.saturating_add(slab.record_local_shadow(
                            &mut pass,
                            &self.local_shadow_pass_bind,
                            dyn_offset,
                        ));
                    }
                }
            }
        }
        self.local_shadow_dirty = false;
        self.local_shadow_mesh_generation = self.mesh_generation;
        Some((total_draws, slot_count, resolution))
    }

    /// `rebuild_ao_resources`.
    pub(in crate::render::gpu) fn rebuild_ao_resources(&mut self) {
        // Release old extents before admission so a resize can reuse their reserved bytes.
        self.ao_targets = None;
        let targets = ao::AoTargets::try_new(
            &self.device,
            self.width,
            self.height,
            &self.ao_prepass_camera_layout,
            &self.mesh_model_layout,
            &self.mesh_instance_layout,
            &self.mesh_material_layout,
            &self.mesh_texture_layout,
            &self.ao_uniform_buf,
        );
        let (ao_view, packed_surface_view) = targets
            .as_ref()
            .map(|resources| (resources.ao_view(), resources.normal_view()))
            .unwrap_or((
                self.material_texture_defaults.view(3),
                self.material_texture_defaults.view(1),
            ));
        let csm_array_view = self
            .shadow_target
            .as_ref()
            .map(|target| &target.array_view)
            .unwrap_or(&self.shadow_fallback_array_view);
        let local_shadow_atlas_view = self
            .local_shadow_atlas_target
            .as_ref()
            .map(|target| &target.view)
            .unwrap_or(&self.shadow_fallback_d2_view);
        let brdf_or_ddgi_view = self
            .gi_ddgi
            .active_brdf_or_ddgi_view(&self.ibl_cubemap.brdf_lut_view);
        let wind_grid_buf = self.mesh_frame_has_wind_grid.then(|| {
            self.sota16
                .wind_field
                .as_ref()
                .and_then(|wf| wf.wind_grid_buffer())
                .unwrap_or(&self.default_wind_grid_buf)
        });
        self.mesh_frame_bind = create_mesh_frame_bind(
            &self.device,
            &self.mesh_frame_layout,
            &self.camera_buf,
            &self.observer_buf,
            csm_array_view,
            local_shadow_atlas_view,
            &self.shadow_sampler,
            &self.shadow_uniform_buf,
            &self.local_shadow_atlas_uniform_buf,
            ao_view,
            packed_surface_view,
            &self.ao_uniform_buf,
            &self.atmosphere_uniform_buf,
            &self.ibl_cubemap,
            brdf_or_ddgi_view,
            &self.cluster_lights,
            self.gi_ddgi.volume_buffer(),
            wind_grid_buf,
        );
        self.ao_targets = targets;
        self.ao_history_valid = false;
        self.ao_prev_view_projection = None;
    }

    /// Rebuilds `@group(0)` (`mesh_frame_bind`) without recreating AO targets (e.g. when
    /// `CorrelatedWindField` allocates or clears its live 3D `wind_grid_buf` at `@binding(18)`).
    pub(super) fn rebind_mesh_frame_bind(&mut self) {
        let (ao_view, packed_surface_view) = self
            .ao_targets
            .as_ref()
            .map(|t| (t.ao_view(), t.normal_view()))
            .unwrap_or((
                self.material_texture_defaults.view(3),
                self.material_texture_defaults.view(1),
            ));
        let csm_array_view = self
            .shadow_target
            .as_ref()
            .map(|t| &t.array_view)
            .unwrap_or(&self.shadow_fallback_array_view);
        let local_shadow_atlas_view = self
            .local_shadow_atlas_target
            .as_ref()
            .map(|t| &t.view)
            .unwrap_or(&self.shadow_fallback_d2_view);
        let brdf_or_ddgi_view = self
            .gi_ddgi
            .active_brdf_or_ddgi_view(&self.ibl_cubemap.brdf_lut_view);
        let wind_grid_buf = self.mesh_frame_has_wind_grid.then(|| {
            self.sota16
                .wind_field
                .as_ref()
                .and_then(|wf| wf.wind_grid_buffer())
                .unwrap_or(&self.default_wind_grid_buf)
        });
        self.mesh_frame_bind = create_mesh_frame_bind(
            &self.device,
            &self.mesh_frame_layout,
            &self.camera_buf,
            &self.observer_buf,
            csm_array_view,
            local_shadow_atlas_view,
            &self.shadow_sampler,
            &self.shadow_uniform_buf,
            &self.local_shadow_atlas_uniform_buf,
            ao_view,
            packed_surface_view,
            &self.ao_uniform_buf,
            &self.atmosphere_uniform_buf,
            &self.ibl_cubemap,
            brdf_or_ddgi_view,
            &self.cluster_lights,
            self.gi_ddgi.volume_buffer(),
            wind_grid_buf,
        );
    }

    /// Convolves the diffuse irradiance and 5-mip GGX specular cubemaps whenever sun or sky
    /// parameters change. Uses `upload_cubemaps_cpu_fallback` on WebGL2/emulated-storage
    /// adapters (`SHD-05`) so PBR IBL reflections and diffuse irradiance are never black.
    pub(super) fn record_ibl_cubemap_pass(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        emulated_storage_backend: bool,
    ) -> Option<u64> {
        let params = super::super::IblCubemapParams::from_scene_lighting(
            self.camera.sun_dir,
            self.camera.sun_intensity,
            self.camera.ambient_intensity,
            self.sky_enabled,
        );
        if self.ibl_last_params == Some(params) {
            return None;
        }
        let dispatches = if emulated_storage_backend || !self.ibl_cubemap.supports_compute() {
            self.ibl_cubemap
                .upload_cubemaps_cpu_fallback(&self.queue, &params);
            0
        } else {
            self.ibl_cubemap
                .dispatch_convolve(&self.device, &self.queue, encoder, &params)
        };
        self.ibl_last_params = Some(params);
        Some(dispatches)
    }

    /// Uploads scene lights and executes 3D frustum cluster light culling (GPU compute or CPU fallback).
    pub(super) fn record_cluster_light_pass(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
    ) -> Option<(u64, usize)> {
        if self.scene_lights.is_empty() && !self.cluster_lights_dirty {
            return None;
        }
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let view_matrix = crate::render::portal_camera_ext::effective_view_matrix(
            &self.camera,
            &self.camera_ext,
        );
        let base_tan_half_fov = self.camera_ext.effective_tan_half_fov_y(aspect);
        let tan_half_fov = self
            .sota16
            .off_axis_frustum
            .and_then(|f| f.effective_tangents().ok())
            .map(|[lt, rt, bt, tt]| {
                lt.abs()
                    .max(rt.abs())
                    .max(bt.abs())
                    .max(tt.abs())
                    .max(base_tan_half_fov)
            })
            .unwrap_or(base_tan_half_fov);
        let eff_near = self.camera_ext.effective_near_plane(&self.camera);
        let eff_far = self.camera_ext.far_plane.max(eff_near * 4.0 + 10.0);
        let dispatches = self.cluster_lights.dispatch_cull(
            &self.queue,
            encoder,
            self.width,
            self.height,
            eff_near,
            eff_far,
            tan_half_fov,
            view_matrix,
            &self.scene_lights,
        );
        self.cluster_lights_dirty = false;
        let count = self.scene_lights.len();
        if count > 0 {
            Some((dispatches, count))
        } else {
            None
        }
    }

    /// Runs GPU compute HZB occlusion + 6-plane frustum indirect culling for `MeshSlabArenaGpu` instances.
    pub(super) fn record_hzb_indirect_cull_pass(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        time: f32,
    ) -> Option<super::super::SlabCullStats> {
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let cam_u = self.active_camera_uniform(false);
        let (eye, _fwd, _up, _tgt) =
            crate::render::portal_camera_ext::effective_eye_forward_up_target(
                &self.camera,
                &self.camera_ext,
            );
        let view_matrix = crate::render::portal_camera_ext::effective_view_matrix(
            &self.camera,
            &self.camera_ext,
        );
        let depth_view = self.scene_depth.view();
        let depth_ext = self.scene_depth.extent();
        self.indirect_slab.as_mut()?.run_cull(
            &self.device,
            &self.queue,
            encoder,
            cam_u.view_projection,
            view_matrix,
            eye,
            self.width,
            self.height,
            self.camera_ext.effective_tan_half_fov_y(aspect),
            time,
            depth_view,
            depth_ext,
        )
    }

    /// Dispatches `foliage_lod.wgsl` compute generation for GPU-scattered Bézier grass blades.
    pub(super) fn record_biome_grass_compute_pass(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        time: f32,
    ) -> Option<super::super::BiomeGrassStats> {
        let cam_u = self.active_camera_uniform(false);
        let (eye, _fwd, _up, _tgt) =
            crate::render::portal_camera_ext::effective_eye_forward_up_target(
                &self.camera,
                &self.camera_ext,
            );
        let wind_snapshot = self
            .sota16
            .wind_field
            .as_ref()
            .map(|wf| wf.active_advection_snapshot(time));
        self.biome_grass.as_mut()?.dispatch_compute(
            &self.queue,
            encoder,
            eye,
            cam_u.view_projection,
            (self.width, self.height),
            time,
            wind_snapshot,
        )
    }

    /// Writes temporal GTAO + bent-normal + screen-space contact-shadow uniform.
    pub(super) fn write_ao_uniform(&mut self, encoder: &mut etalon::CommandEncoder) {
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let camera = self.active_camera_uniform(false);
        let (eye, forward, up, _tgt) =
            crate::render::portal_camera_ext::effective_eye_forward_up_target(
                &self.camera,
                &self.camera_ext,
            );
        let has_scene_geom = self.mesh.is_some()
            || self.terrain.as_ref().is_some_and(|t| t.has_geometry())
            || self.indirect_slab.as_ref().is_some_and(|s| s.has_geometry());
        let enabled = self.ao_enabled && self.ao_targets.is_some() && has_scene_geom;
        let geom_generation = self
            .mesh_generation
            .wrapping_add(
                self.terrain
                    .as_ref()
                    .map_or(0, |t| t.generation())
                    .wrapping_mul(0x9E37_79B9_7F4A_7C15),
            )
            .wrapping_add(
                self.indirect_slab
                    .as_ref()
                    .map_or(0, |s| s.generation())
                    .wrapping_mul(0xBF58_476D_1CE4_E5B9),
            );
        let mesh_changed = self.ao_mesh_generation != geom_generation;
        let can_blend_history = enabled
            && self.ao_history_valid
            && !mesh_changed
            && self.ao_prev_view_projection.is_some();
        let prev_vp = self
            .ao_prev_view_projection
            .unwrap_or(camera.view_projection);
        let temporal_blend = if can_blend_history { 0.80 } else { 0.0 };
        let contact_strength = if self.shadow_enabled && self.camera.sun_intensity > 0.0 {
            1.0
        } else {
            0.0
        };
        let uniform = ao::make_uniform_with_fov_and_up(
            self.width,
            self.height,
            eye,
            forward,
            up,
            self.camera_ext.effective_tan_half_fov_y(aspect),
            self.ao_radius,
            self.ao_strength,
            self.ao_bias,
            self.ao_sample_count,
            enabled,
        )
        .with_temporal_and_sun(
            self.camera.sun_dir,
            contact_strength,
            self.ao_frame_index,
            temporal_blend,
            prev_vp,
        );
        self.uniform_belt
            .write_and_unmap(bytemuck::bytes_of(&uniform));
        self.uniform_belt
            .record_copy(encoder, &self.ao_uniform_buf, 0);
        self.uniform_belt.advance(&self.device);

        self.ao_prev_view_projection = Some(camera.view_projection);
        self.ao_mesh_generation = geom_generation;
        if enabled {
            self.ao_frame_index = self.ao_frame_index.wrapping_add(1);
            self.ao_history_valid = true;
        } else {
            self.ao_history_valid = false;
        }
    }

    /// `record_ao_pass`.
    pub(super) fn record_ao_pass(&self, encoder: &mut etalon::CommandEncoder) -> Option<u64> {
        if self.ao_enabled {
            let terrain_opt = self.terrain.as_deref().filter(|t| t.has_geometry());
            let slab_opt = self.indirect_slab.as_deref().filter(|s| s.has_geometry());
            if let Some(targets) = self.ao_targets.as_ref() {
                if self.mesh.is_some() || terrain_opt.is_some() || slab_opt.is_some() {
                    return Some(targets.record(
                        encoder,
                        self.mesh.as_ref(),
                        terrain_opt,
                        slab_opt,
                        &self.ao_prepass_camera_bind,
                        &self.mesh_model_bind,
                        self.visible_mesh_instances.bind_group(),
                        self.visible_mesh_instances.count(),
                        &self.mesh_instance_groups,
                    ));
                }
            }
        }
        None
    }
}

pub use etalon_render::lighting::{
    ClusterGridParamsGpu, ClusterLightMasksUniformGpu, ClusterLightPipelineGpu,
    DeferredSpectralResolvePipelineGpu, DielectricVolumeIopGpu, FoliageLodPipelineGpu,
    SceneLightGpu, SceneLightsUniformGpu, MAX_SCENE_LIGHTS,
};
