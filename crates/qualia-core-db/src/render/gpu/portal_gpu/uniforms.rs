//! Per-frame uniform buffer writing and model pose updates for PortalGpu.

use super::super::{motor_to_mat4_col, shadows, PortalGpu};
use crate::render::pga::Motor;
use crate::render::physics::Admission;

impl PortalGpu {
    /// Writes `camera-uniform` (applying Halton (2, 3) sub-pixel TAA jitter when active).
    pub(super) fn write_camera_uniform(&mut self, encoder: &mut etalon::CommandEncoder, time: f32) {
        let mut uniform = self.active_camera_uniform(self.tensor_raw_buf.is_some());
        let jitter_px = self.sota16.post_optics.current_jitter_px();
        if jitter_px[0].abs() > 1.0e-7 || jitter_px[1].abs() > 1.0e-7 {
            // Left-multiply clip-space translation J * (P * V): clip.xy' = clip.xy + d_ndc * clip.w.
            let dx = (2.0 * jitter_px[0]) / (self.width.max(1) as f32);
            let dy = (-2.0 * jitter_px[1]) / (self.height.max(1) as f32);
            for col in 0..4 {
                let w_row = uniform.view_projection[col][3];
                uniform.view_projection[col][0] += dx * w_row;
                uniform.view_projection[col][1] += dy * w_row;
            }
        }
        uniform._padding[0] = time;
        // VC3: Use UniformBelt for zero-alloc buffer writes.
        let bytes = bytemuck::bytes_of(&uniform);
        self.uniform_belt.write_and_unmap(bytes);
        self.uniform_belt.record_copy(encoder, &self.camera_buf, 0);
        self.uniform_belt.advance(&self.device);
    }

    /// Writes the 96-byte `AtmosphereUniform` with live `CorrelatedWindField` extension.
    pub(super) fn sync_atmosphere_wind(&mut self, time: f32) {
        let wind_ext = self
            .sota16
            .wind_field
            .as_ref()
            .map(|wf| wf.atmosphere_extension(time))
            .unwrap_or_default();
        let atmo = super::super::atmosphere::AtmosphereUniform::from_profile(self.atmosphere_preset)
            .with_wind(wind_ext);
        self.queue
            .write_buffer(&self.atmosphere_uniform_buf, 0, bytemuck::bytes_of(&atmo));
    }

    /// Writes `observer-uniform`.
    pub(super) fn write_observer_uniform(&mut self, encoder: &mut etalon::CommandEncoder) {
        // VC3: Use UniformBelt for zero-alloc buffer writes.
        let mut observer = self.observer;
        observer._padding[1] = self.aov_output_mode.as_f32();
        let bytes = bytemuck::bytes_of(&observer);
        self.uniform_belt.write_and_unmap(bytes);
        self.uniform_belt
            .record_copy(encoder, &self.observer_buf, 0);
        self.uniform_belt.advance(&self.device);
    }

    /// Resolve this frame's per-artefact model transform: the joint pose at `time`, gated through
    /// the admission policy (refuse out-of-world → hold the last admitted pose), then write it.
    pub(super) fn update_model(&mut self, encoder: &mut etalon::CommandEncoder, time: f32) {
        let previous_motor = self.last_admitted;
        let proposed = match self.artefact_joint {
            // Drive by *elapsed* time since the joint was engaged, not absolute sim-time, so a slide
            // always starts from rest when armed (the t0 is latched on this first post-arm frame).
            Some(j) => {
                let t0 = *self.artefact_t0.get_or_insert(time);
                j.motor_at(time - t0)
            }
            None => Motor::identity(),
        };
        let motor = match (self.mesh_base_aabb, self.artefact_world) {
            (Some(base), Some(world)) => {
                match Admission::new(0.0, Some(world)).admit(&base, proposed, [1.0, 1.0, 1.0]) {
                    Ok(_) => {
                        self.last_refused = false;
                        self.last_admitted = proposed;
                        proposed
                    }
                    Err(_) => {
                        self.last_refused = true;
                        self.last_admitted // deterministic refusal: hold at the boundary
                    }
                }
            }
            _ => {
                self.last_refused = false;
                self.last_admitted = proposed;
                proposed
            }
        };
        if motor != previous_motor {
            self.shadow_map_dirty = true;
        }
        let model = motor_to_mat4_col(motor);
        // VC3: Use UniformBelt for zero-alloc buffer writes.
        let bytes = bytemuck::cast_slice(&model);
        self.uniform_belt.write_and_unmap(bytes);
        self.uniform_belt.record_copy(encoder, &self.model_buf, 0);
        self.uniform_belt.advance(&self.device);
    }

    /// Writes 4-cascade CSM sun shadow uniform and local spot/point shadow atlas uniforms.
    pub(super) fn write_shadow_uniform(&mut self, encoder: &mut etalon::CommandEncoder) {
        let has_mesh_casters = self
            .mesh
            .as_ref()
            .is_some_and(|mesh| mesh.receives_shadows && !mesh.shadow_draws.is_empty());
        let has_terrain_casters = self.terrain.as_ref().is_some_and(|t| t.has_geometry());
        let has_slab_casters = self.indirect_slab.as_ref().is_some_and(|s| s.has_geometry());
        let active = self.shadow_enabled
            && self.shadow_target.is_some()
            && self.camera.sun_intensity > 0.0
            && (has_mesh_casters || has_terrain_casters || has_slab_casters);
        let (resolution, active_cascades) = self
            .shadow_target
            .as_ref()
            .map_or((1, 2), |target| (target.resolution, target.active_cascades));
        let mut world_bounds = self
            .mesh_base_aabb
            .map(|bounds| bounds.transformed(self.last_admitted, [1.0; 3]));
        if let Some((tmin, tmax)) = self.terrain.as_ref().and_then(|t| t.bounds()) {
            let t_aabb = crate::render::physics::Aabb::new(tmin, tmax)
                .transformed(self.last_admitted, [1.0; 3]);
            world_bounds = Some(match world_bounds {
                Some(b) => crate::render::physics::Aabb::new(
                    [
                        b.min[0].min(t_aabb.min[0]),
                        b.min[1].min(t_aabb.min[1]),
                        b.min[2].min(t_aabb.min[2]),
                    ],
                    [
                        b.max[0].max(t_aabb.max[0]),
                        b.max[1].max(t_aabb.max[1]),
                        b.max[2].max(t_aabb.max[2]),
                    ],
                ),
                None => t_aabb,
            });
        }
        if let Some((smin, smax)) = self.indirect_slab.as_ref().and_then(|s| s.bounds()) {
            let s_aabb = crate::render::physics::Aabb::new(smin, smax);
            world_bounds = Some(match world_bounds {
                Some(b) => crate::render::physics::Aabb::new(
                    [
                        b.min[0].min(s_aabb.min[0]),
                        b.min[1].min(s_aabb.min[1]),
                        b.min[2].min(s_aabb.min[2]),
                    ],
                    [
                        b.max[0].max(s_aabb.max[0]),
                        b.max[1].max(s_aabb.max[1]),
                        b.max[2].max(s_aabb.max[2]),
                    ],
                ),
                None => s_aabb,
            });
        }
        let scene_center = world_bounds.map_or([0.0; 3], |bounds| bounds.center());
        let scene_extent = world_bounds.map_or([0.0; 3], |bounds| bounds.extent());
        let (eye, cam_fwd, _up, _tgt) =
            crate::render::portal_camera_ext::effective_eye_forward_up_target(
                &self.camera,
                &self.camera_ext,
            );
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let near = self.camera_ext.effective_near_plane(&self.camera).max(0.05);
        let far = if self.camera_ext.pose_6dof.is_some() {
            (near * 8.0).max(160.0)
        } else {
            (self.camera.zoom * 16.0).clamp(48.0, 220.0).max(near * 4.0)
        };
        let (light_view_projection, cascade_splits) =
            shadows::camera_csm_4_sun_view_projections_with_fov(
                self.camera.sun_dir,
                eye,
                cam_fwd,
                scene_center,
                scene_extent,
                aspect,
                near,
                far,
                0.65,
                self.camera_ext.effective_fov_y_rad(aspect),
                resolution,
            );
        let uniform = shadows::Csm4ShadowUniform {
            light_view_projection,
            cascade_splits,
            params: [
                if active { 1.0 } else { 0.0 },
                1.0 / resolution as f32,
                0.0015,
                0.12,
            ],
        };
        if uniform.light_view_projection != self.shadow_uniform_cpu.light_view_projection {
            self.shadow_map_dirty = true;
        }
        if uniform != self.shadow_uniform_cpu {
            self.uniform_belt
                .write_and_unmap(bytemuck::bytes_of(&uniform));
            self.uniform_belt
                .record_copy(encoder, &self.shadow_uniform_buf, 0);
            self.uniform_belt.advance(&self.device);
            self.shadow_uniform_cpu = uniform;
        }

        // Allocate local shadow atlas tiles for shadow-casting Spot (1 tile) and Point (6 tiles) lights.
        let (atlas_res, grid_dim) = self
            .local_shadow_atlas_target
            .as_ref()
            .map_or((1, 4), |target| (target.resolution, target.grid_dim));
        let mut allocator =
            shadows::ShadowAtlasAllocator::<{ shadows::MAX_LOCAL_SHADOW_SLOTS }>::new(
                atlas_res, grid_dim,
            );
        let local_shadows_active = self.shadow_enabled
            && self.local_shadow_atlas_target.is_some()
            && (has_mesh_casters || has_terrain_casters || has_slab_casters);
        if local_shadows_active {
            // Prioritize spotlights first (1 tile each), then shadow-casting point lights (6 tiles each).
            for (light_idx, light) in self.scene_lights.iter().enumerate() {
                if !light.casts_shadows() {
                    continue;
                }
                let ltype = light.direction_type[3].round() as u32;
                if ltype == 2 {
                    let vp = shadows::spot_light_view_projection(
                        [
                            light.position_radius[0],
                            light.position_radius[1],
                            light.position_radius[2],
                        ],
                        [
                            light.direction_type[0],
                            light.direction_type[1],
                            light.direction_type[2],
                        ],
                        light.shape_or_cone[1],
                        light.position_radius[3],
                    );
                    let _ = allocator.allocate_slot(vp, light_idx as u32, 0, 0.0012);
                }
            }
            for (light_idx, light) in self.scene_lights.iter().enumerate() {
                if !light.casts_shadows() {
                    continue;
                }
                let ltype = light.direction_type[3].round() as u32;
                if ltype == 1 && allocator.allocated_count + 6 <= shadows::MAX_LOCAL_SHADOW_SLOTS {
                    let pos = [
                        light.position_radius[0],
                        light.position_radius[1],
                        light.position_radius[2],
                    ];
                    let radius = light.position_radius[3];
                    for face in 0..6u32 {
                        let vp = shadows::point_light_face_view_projection(pos, face, radius);
                        let _ = allocator.allocate_slot(vp, light_idx as u32, face, 0.0015);
                    }
                }
            }
        }
        let pcss_enabled = if resolution >= 1024 {
            if self
                .gi_reflections
                .as_ref()
                .is_some_and(|g| g.is_multi_display_seam_safe())
                || self.gi_multi_display_seam_safe
            {
                2.0
            } else {
                1.0
            }
        } else {
            0.0
        };
        let local_uniform = shadows::LocalShadowAtlasUniform {
            atlas_params: [
                allocator.allocated_count as f32,
                1.0 / atlas_res as f32,
                1.75,
                0.015,
            ],
            sun_extra: [active_cascades as f32, 1.0, near, pcss_enabled],
            slots: allocator.slots,
        };
        if local_uniform.slots != self.local_shadow_atlas_uniform_cpu.slots
            || local_uniform.atlas_params[0] != self.local_shadow_atlas_uniform_cpu.atlas_params[0]
        {
            self.local_shadow_dirty = true;
        }
        if local_uniform != self.local_shadow_atlas_uniform_cpu {
            self.queue.write_buffer(
                &self.local_shadow_atlas_uniform_buf,
                0,
                bytemuck::bytes_of(&local_uniform),
            );
            // Populate dynamic-offset vertex uniforms for each allocated local shadow tile.
            for slot_idx in 0..allocator.allocated_count {
                let mut pass_u = shadows::Csm4ShadowUniform {
                    light_view_projection: [[[0.0; 4]; 4]; shadows::CSM_4_CASCADE_COUNT],
                    cascade_splits: [0.0; shadows::CSM_4_CASCADE_COUNT],
                    params: [1.0, 1.0 / atlas_res as f32, 0.0012, 0.0],
                };
                pass_u.light_view_projection[0] = allocator.slots[slot_idx].light_view_projection;
                self.queue.write_buffer(
                    &self.local_shadow_pass_uniform_buf,
                    (slot_idx as u64) * shadows::LOCAL_SHADOW_UNIFORM_STRIDE,
                    bytemuck::bytes_of(&pass_u),
                );
            }
            self.local_shadow_atlas_uniform_cpu = local_uniform;
        }
    }
}
