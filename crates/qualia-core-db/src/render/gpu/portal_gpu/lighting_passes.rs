//! Ambient occlusion, cascaded sun shadows, and transparent draw sorting for PortalGpu.

use super::super::{ao, create_mesh_frame_bind, motor_to_mat4_col, shadows, PortalGpu};

impl PortalGpu {
    /// `sort_transparent_draws`.
    pub(super) fn sort_transparent_draws(&mut self) {
        let Some(mesh) = self.mesh.as_mut() else {
            return;
        };
        let eye = crate::render::camera::orbit_eye_position_target(
            self.camera.yaw,
            self.camera.pitch,
            self.camera.zoom,
            self.camera.target,
        );
        let forward = crate::render::camera::orbit_forward(self.camera.yaw, self.camera.pitch);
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

    /// `record_sun_shadow_pass`.
    pub(super) fn record_sun_shadow_pass(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
    ) -> Option<u64> {
        let (Some(target), Some(mesh)) = (self.shadow_target.as_ref(), self.mesh.as_ref()) else {
            return None;
        };
        if !self.shadow_enabled
            || !mesh.receives_shadows
            || mesh.shadow_draws.is_empty()
            || self.camera.sun_intensity <= 0.0
            || !self.shadow_map_dirty
        {
            return None;
        }
        let mut total_draws = 0u64;
        etalon_render::shadows::record_cascades(encoder, &target.views, |cascade, pass| {
            pass.set_pipeline(&self.shadow_pipelines[cascade]);
            pass.set_bind_group(0, &self.shadow_uniform_bind, &[]);
            pass.set_bind_group(1, &self.mesh_model_bind, &[]);
            pass.set_bind_group(3, self.mesh_instances.bind_group(), &[]);
            pass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
            pass.set_vertex_buffer(1, mesh.color_buf.slice(..));
            pass.set_vertex_buffer(2, mesh.uv_buf.slice(..));
            pass.set_index_buffer(mesh.index_buf.slice(..), etalon::IndexFormat::Uint32);
            let cascade_matrix = self.shadow_uniform_cpu.light_view_projection[cascade];
            let model_matrix = motor_to_mat4_col(self.last_admitted);
            for draw in &mesh.shadow_draws {
                if self.mesh_instances.count() == 1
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
        });
        self.shadow_map_dirty = false;
        Some(total_draws)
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
        let shadow_views = self
            .shadow_target
            .as_ref()
            .map(|target| [&target.views[0], &target.views[1]])
            .unwrap_or([self.scene_depth.view(), self.scene_depth.view()]);
        self.mesh_frame_bind = create_mesh_frame_bind(
            &self.device,
            &self.mesh_frame_layout,
            &self.camera_buf,
            &self.observer_buf,
            shadow_views,
            &self.shadow_sampler,
            &self.shadow_uniform_buf,
            ao_view,
            packed_surface_view,
            &self.ao_uniform_buf,
            &self.atmosphere_uniform_buf,
            &self.ibl_cubemap,
            &self.cluster_lights,
        );
        self.ao_targets = targets;
    }

    /// Convolves the diffuse irradiance and 5-mip GGX specular cubemaps whenever sun or sky parameters change.
    pub(super) fn record_ibl_cubemap_pass(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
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
        let dispatches =
            self.ibl_cubemap
                .dispatch_convolve(&self.device, &self.queue, encoder, &params);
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
        let cam = self.camera.clamped();
        let eye = crate::render::camera::orbit_eye_position_target(
            cam.yaw, cam.pitch, cam.zoom, cam.target,
        );
        let view_matrix =
            etalon_render::spatial_math::camera::look_at_rh(eye, cam.target, [0.0, 1.0, 0.0]);
        let dispatches = self.cluster_lights.dispatch_cull(
            &self.queue,
            encoder,
            self.width,
            self.height,
            cam.near_plane,
            etalon_render::spatial_math::camera::CAMERA_FAR_PLANE,
            etalon_render::spatial_math::camera::CAMERA_TAN_HALF_FOV,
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

    /// Writes `ao-uniform`.
    pub(super) fn write_ao_uniform(&mut self, encoder: &mut etalon::CommandEncoder) {
        let camera = self
            .camera
            .to_uniform(self.width as f32 / self.height.max(1) as f32, false);
        let enabled = self.ao_enabled && self.ao_targets.is_some() && self.mesh.is_some();
        let uniform = ao::make_uniform(
            self.width,
            self.height,
            [camera._padding[1], camera._padding[2], camera._padding[3]],
            crate::render::camera::orbit_forward(camera.yaw, camera.pitch),
            self.ao_radius,
            self.ao_strength,
            self.ao_bias,
            self.ao_sample_count,
            enabled,
        );
        self.uniform_belt
            .write_and_unmap(bytemuck::bytes_of(&uniform));
        self.uniform_belt
            .record_copy(encoder, &self.ao_uniform_buf, 0);
        self.uniform_belt.advance(&self.device);
    }

    /// `record_ao_pass`.
    pub(super) fn record_ao_pass(&self, encoder: &mut etalon::CommandEncoder) -> Option<u64> {
        if self.ao_enabled {
            if let (Some(targets), Some(mesh)) = (self.ao_targets.as_ref(), self.mesh.as_ref()) {
                return Some(targets.record(
                    encoder,
                    mesh,
                    &self.ao_prepass_camera_bind,
                    &self.mesh_model_bind,
                    self.visible_mesh_instances.bind_group(),
                    self.visible_mesh_instances.count(),
                    &self.mesh_instance_groups,
                ));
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
