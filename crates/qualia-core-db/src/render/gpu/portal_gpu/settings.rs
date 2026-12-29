// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Viewport state settings, camera transforms, lighting presets, and temporal resolve configuration.

use super::super::{
    ao, output_pass, temporal_resolve_gpu, PortalGpu, SceneLightGpu, TemporalProducerAvailability,
    TemporalSubmissionState,
};
use crate::render::atmosphere::AtmospherePreset;
use crate::render::camera::CameraState;
use crate::render::pga::Motor;
use crate::render::physics::{Aabb, Joint};
use crate::render::telemetry::ObserverStandpoint;

/// Parses chunks of 12 `f32`s `[pos_x, pos_y, pos_z, range_m, color_r, color_g, color_b,
/// intensity, dir_x, dir_y, dir_z, cone_cos]` (`cone_cos <= 0.0` = point; `> 0.0` = spot).
pub(crate) fn parse_packed_scene_lights(lights_f32: &[f32]) -> Vec<SceneLightGpu> {
    let mut out = Vec::with_capacity((lights_f32.len() / 12).min(super::super::MAX_SCENE_LIGHTS));
    for chunk in lights_f32.chunks_exact(12) {
        if out.len() >= super::super::MAX_SCENE_LIGHTS {
            break;
        }
        if chunk.iter().any(|v| !v.is_finite()) {
            continue;
        }
        let pos = [chunk[0], chunk[1], chunk[2]];
        let range_m = chunk[3];
        let color = [chunk[4], chunk[5], chunk[6]];
        let intensity = chunk[7];
        let dir = [chunk[8], chunk[9], chunk[10]];
        let cone_cos = chunk[11];
        if range_m <= 0.0 || intensity <= 0.0 {
            continue;
        }
        let light = if cone_cos <= 0.0 {
            SceneLightGpu::point(pos, range_m, color, intensity)
        } else {
            let cos_outer = cone_cos.clamp(0.01, 0.9995);
            let outer_rad = cos_outer.acos().clamp(0.03, std::f32::consts::FRAC_PI_2);
            let inner_rad = (outer_rad * 0.72).clamp(0.01, (outer_rad - 0.005).max(0.01));
            SceneLightGpu::spot(pos, dir, range_m, inner_rad, outer_rad, color, intensity)
        };
        out.push(light);
    }
    out
}

impl PortalGpu {
    /// `true` after the GPU device has been reported lost (atomic flag).
    pub fn is_device_lost(&self) -> bool {
        self.device_lost.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Enable/disable the ambient particle field draw. Off by default and opt-in: a plain
    /// mesh/anatomy view (or a game scene) has no use for the particle cloud; a Tensor10D
    /// upload keeps it off and the mixer's "ambient" channel (or an explicit call) enables it.
    pub fn set_ambient_enabled(&mut self, on: bool) {
        self.ambient_enabled = on;
    }

    /// Show or hide semantic tensor sprites without releasing their pick data.
    pub fn set_tensor_projection_enabled(&mut self, on: bool) {
        self.tensor_projection_enabled = on;
    }

    /// Enable the budgeted half-resolution temporal GTAO + bent-normal + contact-shadow pass.
    pub fn set_screen_space_ao_enabled(&mut self, enabled: bool) {
        if self.ao_enabled != enabled {
            self.ao_enabled = enabled;
            self.ao_history_valid = false;
        }
    }

    /// Configure the indirect-visibility radius and strength in world units and normalized range.
    pub fn set_screen_space_ao(&mut self, radius: f32, strength: f32, bias: f32) {
        self.ao_radius = radius.clamp(0.05, 2.0);
        self.ao_strength = strength.clamp(0.0, 1.0);
        self.ao_bias = bias.clamp(0.0, 0.2);
        self.ao_history_valid = false;
    }

    /// Set the bounded GTAO quality tier; 4 is low-cost (2Ã—3 slices), 8 default (3Ã—4), 12 quality (4Ã—5).
    pub fn set_screen_space_ao_sample_count(&mut self, samples: u32) {
        self.ao_sample_count = if samples <= 4 {
            4
        } else if samples <= 8 {
            8
        } else {
            12
        };
        self.ao_history_valid = false;
    }

    /// `true` when SSAO targets were allocated â€” the half-res AO pass can run.
    pub fn screen_space_ao_available(&self) -> bool {
        self.ao_targets.is_some()
    }

    /// Whether the SSAO pass is enabled (only meaningful when available).
    pub fn screen_space_ao_enabled(&self) -> bool {
        self.ao_enabled
    }

    /// Half-resolution AO target extent, or `None` when SSAO is unavailable.
    pub fn screen_space_ao_resolution(&self) -> Option<(u32, u32)> {
        self.ao_targets.as_ref().map(ao::AoTargets::extent)
    }

    /// Drive the loaded mesh by a kinematic joint (Phase 2). `None` freezes it at identity.
    pub fn set_artefact_joint(&mut self, joint: Option<Joint>) {
        self.artefact_joint = joint;
        self.artefact_t0 = None; // re-engage from rest: the slide/spin starts at elapsed t = 0
        self.last_admitted = Motor::identity();
        self.last_refused = false;
        self.shadow_map_dirty = true;
    }

    /// Constrain the artefact to a world bound; a joint pose that would leave it is refused
    /// (the artefact holds at the last admitted pose). `None` = unconstrained.
    pub fn set_artefact_world(&mut self, world: Option<Aabb>) {
        self.artefact_world = world;
    }

    /// Whether last frame's proposed joint pose was deterministically refused (clamped at the bound).
    pub fn artefact_refused(&self) -> bool {
        self.last_refused
    }

    /// Enable or disable 4-cascade CSM sun shadows and local shadow atlas passes.
    pub fn set_shadows_enabled(&mut self, enabled: bool) {
        if enabled && !self.shadow_enabled {
            self.shadow_map_dirty = true;
            self.local_shadow_dirty = true;
        }
        self.shadow_enabled = enabled;
    }

    /// Whether the shadow-map pass is enabled.
    pub fn shadows_enabled(&self) -> bool {
        self.shadow_enabled && self.shadow_target.is_some()
    }

    /// Configured sun shadow-map cascade resolution, or `None` when shadows are off.
    pub fn shadow_resolution(&self) -> Option<u32> {
        self.shadow_target.as_ref().map(|target| target.resolution)
    }

    /// Active CSM cascade count (`4` on desktop H2â€“H3; degrades cleanly to `2` under tight VRAM).
    pub fn shadow_cascade_count(&self) -> usize {
        self.shadow_target
            .as_ref()
            .map_or(0, |target| target.active_cascades)
    }

    /// Local spot/point shadow atlas resolution, or `None` when unavailable.
    pub fn local_shadow_atlas_resolution(&self) -> Option<u32> {
        self.local_shadow_atlas_target
            .as_ref()
            .map(|target| target.resolution)
    }

    /// Sets yaw/pitch/zoom, preserving target/near-plane/lighting, clearing 6-DOF override, then clamps and flags a temporal-history reset.
    pub fn set_camera(&mut self, yaw: f32, pitch: f32, zoom: f32) {
        let had_6dof = self.camera_ext.pose_6dof.take().is_some();
        let previous = self.camera;
        let current_target = self.camera.target;
        let sun_dir = self.camera.sun_dir;
        let sun_intensity = self.camera.sun_intensity;
        let ambient_intensity = self.camera.ambient_intensity;
        self.camera = CameraState {
            near_plane: self.camera.near_plane,
            yaw,
            pitch,
            zoom,
            target: current_target,
            sun_dir,
            sun_intensity,
            ambient_intensity,
        }
        .clamped();
        if had_6dof || self.camera != previous {
            self.pick_readback.invalidate(true);
            self.pick_semantic_result = None;
        }
        self.temporal_reset_pending = true;
    }
    /// Sets the near plane in metres (`[1e-5, 100_000.0]`); `false` when non-finite or out of range.
    pub fn set_camera_near_plane(&mut self, near: f32) -> bool {
        if !near.is_finite()
            || !(0.00001..=crate::render::portal_camera_ext::MAX_CAMERA_NEAR_PLANE_M)
                .contains(&near)
        {
            return false;
        }
        let prev_eff = self.camera_ext.effective_near_plane(&self.camera);
        self.camera.near_plane = near;
        self.camera_ext.near_plane_m = Some(near);
        if (near - prev_eff).abs() > 1.0e-6 {
            self.pick_readback.invalidate(true);
            self.pick_semantic_result = None;
            self.invalidate_temporal_history();
        }
        true
    }

    /// Moves the camera look-at target, clears 6-DOF override, and flags a temporal-history reset.
    pub fn set_camera_pan(&mut self, target_x: f32, target_y: f32, target_z: f32) {
        let had_6dof = self.camera_ext.pose_6dof.take().is_some();
        if had_6dof || self.camera.target != [target_x, target_y, target_z] {
            self.pick_readback.invalidate(true);
            self.pick_semantic_result = None;
        }
        self.camera.target = [target_x, target_y, target_z];
        self.temporal_reset_pending = true;
    }

    /// Replaces camera yaw/pitch/zoom/target, clearing 6-DOF override, preserving near-plane and lighting; result is clamped.
    pub fn set_camera_target(
        &mut self,
        yaw: f32,
        pitch: f32,
        zoom: f32,
        target_x: f32,
        target_y: f32,
        target_z: f32,
    ) {
        let had_6dof = self.camera_ext.pose_6dof.take().is_some();
        let previous = self.camera;
        let sun_dir = self.camera.sun_dir;
        let sun_intensity = self.camera.sun_intensity;
        let ambient_intensity = self.camera.ambient_intensity;
        self.camera = CameraState {
            yaw,
            pitch,
            zoom,
            target: [target_x, target_y, target_z],
            near_plane: self.camera.near_plane,
            sun_dir,
            sun_intensity,
            ambient_intensity,
        }
        .clamped();
        if had_6dof || self.camera != previous {
            self.pick_readback.invalidate(true);
            self.pick_semantic_result = None;
        }
        self.temporal_reset_pending = true;
    }

    /// Sets vertical field-of-view in degrees (`Hor+` automatically enforces `>= 52Â°` horizontal FOV when `aspect < 1.0`).
    pub fn set_camera_fov(&mut self, fov_y_deg: f32) -> bool {
        let prev = self.camera_ext.fov_y_deg;
        if !self.camera_ext.set_fov_y_deg(fov_y_deg) {
            return false;
        }
        if (self.camera_ext.fov_y_deg - prev).abs() > 1.0e-5 {
            self.pick_readback.invalidate(true);
            self.pick_semantic_result = None;
            self.temporal_reset_pending = true;
        }
        true
    }

    /// Sets the camera far clip plane in metres (`>= 10.0`, default `250_000.0`).
    pub fn set_camera_far_plane(&mut self, far_m: f32) -> bool {
        let prev = self.camera_ext.far_plane;
        if !self.camera_ext.set_far_plane(far_m) {
            return false;
        }
        if (self.camera_ext.far_plane - prev).abs() > 1.0e-3 {
            self.pick_readback.invalidate(true);
            self.pick_semantic_result = None;
            self.temporal_reset_pending = true;
        }
        true
    }

    /// Sets an explicit 6-DOF camera pose `(eye, unit_quat_xyzw)`, vertical `fov_y_deg`, and `near_m`.
    #[allow(clippy::too_many_arguments)]
    pub fn set_camera_pose_6dof(
        &mut self,
        eye_x: f32,
        eye_y: f32,
        eye_z: f32,
        qx: f32,
        qy: f32,
        qz: f32,
        qw: f32,
        fov_y_deg: f32,
        near_m: f32,
    ) -> bool {
        if !near_m.is_finite()
            || !(0.00001..=crate::render::portal_camera_ext::MAX_CAMERA_NEAR_PLANE_M)
                .contains(&near_m)
        {
            return false;
        }
        let prev_ext = self.camera_ext;
        let prev_near = self.camera_ext.effective_near_plane(&self.camera);
        let Some(_q) =
            self.camera_ext
                .set_pose_6dof([eye_x, eye_y, eye_z], [qx, qy, qz, qw], fov_y_deg)
        else {
            return false;
        };
        self.camera.near_plane = near_m;
        self.camera_ext.near_plane_m = Some(near_m);
        if self.camera_ext != prev_ext || (near_m - prev_near).abs() > 1.0e-6 {
            self.pick_readback.invalidate(true);
            self.pick_semantic_result = None;
            self.temporal_reset_pending = true;
        }
        true
    }

    /// Returns `[eye_x, eye_y, eye_z, fwd_x, fwd_y, fwd_z, up_x, up_y, up_z]` for the active
    /// 6-DOF pose (`pose_6dof`) or spherical orbit pose.
    pub fn camera_pose_vectors(&self) -> [f32; 9] {
        crate::render::portal_camera_ext::camera_pose_vectors(&self.camera, &self.camera_ext)
    }

    /// Current extended camera settings (`Hor+` FOV, far plane, 6-DOF pose).
    pub fn camera_ext(&self) -> crate::render::portal_camera_ext::ExtendedCameraSettings {
        self.camera_ext
    }

    /// Replaces extended camera settings atomically (used during pending GPU adoption).
    pub fn set_camera_ext(
        &mut self,
        ext: crate::render::portal_camera_ext::ExtendedCameraSettings,
    ) {
        if self.camera_ext != ext {
            self.camera_ext = ext;
            self.pick_readback.invalidate(true);
            self.pick_semantic_result = None;
            self.temporal_reset_pending = true;
        }
    }

    /// Enables or disables Reverse-Z infinite far-plane projection (`near -> 1.0`, `inf -> 0.0`,
    /// `CompareFunction::GreaterEqual`, depth clear `0.0`).
    pub fn set_reverse_z_infinite(&mut self, enabled: bool) -> bool {
        if self.camera_ext.reverse_z_infinite != enabled {
            self.camera_ext.reverse_z_infinite = enabled;
            self.pick_readback.invalidate(true);
            self.pick_semantic_result = None;
            self.temporal_reset_pending = true;
        }
        self.camera_ext.reverse_z_infinite
    }

    /// Returns `true` when Reverse-Z infinite far-plane projection is active on `PortalGpu`.
    pub fn is_reverse_z_infinite(&self) -> bool {
        self.camera_ext.reverse_z_infinite
    }

    /// Unprojects viewport pixel `(px_x, px_y)` in `[0..width] x [0..height]` into a world-space
    /// ray `[ox, oy, oz, dx, dy, dz]` using the active `Hor+` / 6-DOF `view_projection` matrix.
    pub fn screen_ray(&self, px_x: f32, px_y: f32, width: u32, height: u32) -> [f32; 6] {
        let w = if width > 0 { width } else { self.width.max(1) };
        let h = if height > 0 { height } else { self.height.max(1) };
        let aspect = w as f32 / h.max(1) as f32;
        let vp = if let Some(frustum) = self.sota16.off_axis_frustum {
            if let Ok(proj) = frustum.build_off_axis_projection_matrix() {
                let view = crate::render::portal_camera_ext::effective_view_matrix(
                    &self.camera,
                    &self.camera_ext,
                );
                crate::render::camera::mat4_mul_col(proj, view)
            } else {
                crate::render::portal_camera_ext::effective_view_projection(
                    &self.camera,
                    &self.camera_ext,
                    aspect,
                )
            }
        } else {
            crate::render::portal_camera_ext::effective_view_projection(
                &self.camera,
                &self.camera_ext,
                aspect,
            )
        };
        let (eye, forward, _up, _target) =
            crate::render::portal_camera_ext::effective_eye_forward_up_target(
                &self.camera,
                &self.camera_ext,
            );
        crate::render::portal_camera_ext::unproject_screen_ray_from_vp_with_reverse_z(
            vp,
            eye,
            forward,
            px_x,
            px_y,
            w,
            h,
            self.camera_ext.reverse_z_infinite && self.sota16.off_axis_frustum.is_none(),
        )
    }

    /// Sets the clear color and disables the sky preset.
    pub fn set_clear_color(&mut self, r: f64, g: f64, b: f64, a: f64) {
        self.clear_color = [r, g, b, a];
        self.sky_enabled = false;
    }

    /// Current RGBA clear color.
    pub fn clear_color(&self) -> [f64; 4] {
        self.clear_color
    }

    /// Updates sun direction/intensity and ambient intensity, clamped to valid ranges.
    pub fn set_lighting(
        &mut self,
        sun_x: f32,
        sun_y: f32,
        sun_z: f32,
        sun_intensity: f32,
        ambient_intensity: f32,
    ) {
        self.camera.sun_dir = [sun_x, sun_y, sun_z];
        self.camera.sun_intensity = sun_intensity;
        self.camera.ambient_intensity = ambient_intensity;
    }

    /// Replaces the active clustered multi-light list (up to `MAX_SCENE_LIGHTS = 128` lights).
    pub fn set_scene_lights(&mut self, lights: &[super::super::SceneLightGpu]) {
        let cap = lights.len().min(super::super::MAX_SCENE_LIGHTS);
        self.scene_lights.clear();
        self.scene_lights.extend_from_slice(&lights[..cap]);
        self.cluster_lights_dirty = true;
        self.local_shadow_dirty = true;
        self.temporal_reset_pending = true;
    }

    /// Parses packed 12-float light chunks `[pos_x, pos_y, pos_z, range_m, color_r, color_g,
    /// color_b, intensity, dir_x, dir_y, dir_z, cone_cos]` (`cone_cos <= 0.0` = point light;
    /// `cone_cos > 0.0` = spot light along `dir`) into `SceneLightGpu` records for `cluster_light.wgsl`.
    pub fn set_scene_lights_packed(&mut self, lights_f32: &[f32]) {
        let parsed = parse_packed_scene_lights(lights_f32);
        if parsed.is_empty() {
            self.clear_scene_lights();
        } else {
            self.set_scene_lights(&parsed);
        }
    }

    /// Clears all active clustered local/area lights (restoring single-sun outdoor defaults).
    pub fn clear_scene_lights(&mut self) {
        if !self.scene_lights.is_empty() {
            self.scene_lights.clear();
            self.cluster_lights_dirty = true;
            self.local_shadow_dirty = true;
            self.temporal_reset_pending = true;
        }
    }

    /// Returns the number of currently active clustered scene lights.
    pub fn scene_light_count(&self) -> usize {
        self.scene_lights.len()
    }

    /// Records the index-buffer boundary (`0 .. end_index`) of base terrain organ `0` for
    /// Rhizosphere X-Ray ground cutaway translucency.
    pub fn set_base_organ_index_end(&mut self, end_index: u32) {
        if self.base_organ_index_end != end_index {
            self.base_organ_index_end = end_index;
            if self.ground_cutaway_opacity < 0.99 {
                self.apply_ground_cutaway_to_resident_mesh();
            }
        }
    }

    /// Modulates base terrain organ (`0 .. base_organ_index_end`) draw alpha and blend mode
    /// (`opacity` clamped to `[0.15, 1.0]`, translucent when `< 0.99`) so underground rhizosphere
    /// root geometry renders cleanly through the semi-translucent ground on GPU.
    pub fn set_ground_cutaway_opacity(&mut self, opacity: f32) {
        if !opacity.is_finite() {
            return;
        }
        let clamped = opacity.clamp(0.15, 1.0);
        if (self.ground_cutaway_opacity - clamped).abs() <= 1.0e-4 {
            return;
        }
        self.ground_cutaway_opacity = clamped;
        self.apply_ground_cutaway_to_resident_mesh();
    }

    /// Current clamped Rhizosphere X-Ray ground cutaway opacity (`[0.15, 1.0]`).
    pub fn ground_cutaway_opacity(&self) -> f32 {
        self.ground_cutaway_opacity
    }

    pub(in crate::render::gpu) fn apply_ground_cutaway_to_resident_mesh(&mut self) {
        let Some(mesh) = self.mesh.as_mut() else {
            return;
        };
        if mesh.material_records.is_empty() || mesh.material_gpu.draws.is_empty() {
            return;
        }
        let cutaway_end = if self.base_organ_index_end > 0 {
            self.base_organ_index_end
        } else {
            let d0 = &mesh.material_gpu.draws[0];
            d0.first_index.saturating_add(d0.index_count)
        };
        if cutaway_end == 0 {
            return;
        }
        let opacity = self.ground_cutaway_opacity.clamp(0.15, 1.0);
        let translucent = opacity < 0.99;

        for draw in &mut mesh.material_gpu.draws {
            if draw.first_index >= cutaway_end {
                continue;
            }
            let Some(rec) = mesh.material_records.get(draw.material_index) else {
                continue;
            };
            let mut u = super::super::materials::MaterialUniform::from(rec);
            if translucent {
                draw.opacity_mode = crate::container_10d::OpacityMode::Blend;
                u.base_color[3] = (u.base_color[3] * opacity).clamp(0.15, 1.0);
                u.coverage[0] = 2;
            } else {
                draw.opacity_mode = rec.opacity_mode;
            }
            self.queue.write_buffer(
                &mesh.material_gpu._uniform_buffer,
                u64::from(draw.material_offset),
                bytemuck::bytes_of(&u),
            );
        }

        mesh.material_gpu.transparent_draw_order.clear();
        mesh.shadow_draws.clear();
        for (idx, draw) in mesh.material_gpu.draws.iter().enumerate() {
            if draw.opacity_mode == crate::container_10d::OpacityMode::Blend {
                mesh.material_gpu.transparent_draw_order.push(idx);
            } else if mesh
                .material_records
                .get(draw.material_index)
                .is_some_and(|m| m.casts_shadow)
            {
                mesh.shadow_draws.push(*draw);
            }
        }
        self.shadow_map_dirty = true;
        self.temporal_reset_pending = true;
    }

    /// Selects a procedural sky preset by index.
    pub fn set_sky_preset(&mut self, preset: u32) {
        let profile = AtmospherePreset::from_id(preset);
        self.clear_color = profile.clear_rgba.map(f64::from);
        self.sky_enabled = true;
        self.camera.sun_dir = profile.sun_direction;
        self.camera.sun_intensity = profile.sun_radiance;
        self.camera.ambient_intensity = profile.ambient_irradiance;
        self.set_atmosphere_preset(preset);
    }

    /// Apply only the shared atmospheric fog profile, leaving the selected clear/sky mode intact.
    pub fn set_atmosphere_preset(&mut self, preset: u32) {
        self.atmosphere_preset = AtmospherePreset::from_id(preset);
        self.sync_atmosphere_wind(0.0);
    }
    /// Packs the holographic selection index into observer padding for cinema WGSL.
    pub fn set_holograph_selected(&mut self, selected: i32) {
        self.observer._padding[0] = selected as f32;
    }

    /// Sets the observer standpoint used by telemetry/temporal views.
    pub fn set_standpoint(&mut self, observer: ObserverStandpoint) {
        self.observer = observer;
    }

    /// Current observer standpoint.
    pub fn observer_standpoint(&self) -> ObserverStandpoint {
        self.observer
    }

    /// Copy of the current camera state.
    pub fn camera_state(&self) -> CameraState {
        self.camera
    }

    /// Configured surface/depth size. The swapchain texture follows the canvas backing store,
    /// so callers compare this to `canvas.width()/height()` and `resize()` on divergence â€”
    /// otherwise color and depth attachments mismatch and the render pass fails validation.
    pub fn surface_size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Access the shared GPU device (test/diagnostic helper).
    pub fn device(&self) -> &etalon::Device {
        &self.device
    }

    /// Access the shared GPU queue (test/diagnostic helper).
    pub fn queue(&self) -> &etalon::Queue {
        &self.queue
    }

    /// Optional renderer-owned temporal resolve. It is absent when the device
    /// cannot admit the bounded history targets; callers must preserve the
    /// existing output path in that case.
    pub fn temporal_resolve_gpu(&self) -> Option<&temporal_resolve_gpu::TemporalResolveGpu> {
        self.temporal_resolve.as_ref()
    }

    /// Mutable temporal owner for hosts that have real linear-depth,
    /// motion-vector, and reactive-mask producer views to submit.
    pub fn temporal_resolve_gpu_mut(
        &mut self,
    ) -> Option<&mut temporal_resolve_gpu::TemporalResolveGpu> {
        self.temporal_resolve.as_mut()
    }

    /// The renderer-owned scene-colour attachment that can be sampled by temporal resolve.
    ///
    /// The direct surface/offscreen target is not assumed to be texture-bindable. The bloom HDR
    /// target or the SDR output-chain scene target is therefore the only concrete scene producer
    /// exposed here.
    pub fn temporal_scene_color_view(&self) -> Option<&etalon::TextureView> {
        self.bloom
            .as_ref()
            .map(|bloom| &bloom.hdr_view)
            .or_else(|| {
                self.output_chain
                    .as_ref()
                    .map(output_pass::OutputChain::scene_view)
            })
    }

    /// Report producer ownership before a host attempts a temporal submission.
    ///
    /// The temporal owner converts `SceneDepthOwner` into a renderer-owned linear-depth colour
    /// target. Motion vectors and reactive masks remain unavailable until a real producer is
    /// supplied by the host.
    pub fn temporal_producer_availability(&self) -> TemporalProducerAvailability {
        TemporalProducerAvailability {
            scene_color: self.temporal_scene_color_view().is_some(),
            linear_depth: self.temporal_resolve.is_some(),
            motion_vectors: false,
            reactive_mask: false,
        }
    }

    /// Whether the engine owns internal temporal producers (motion vectors and reactive mask).
    pub fn internal_temporal_producers_available(&self) -> bool {
        self.temporal_producers.is_some()
    }

    /// Whether the renderer-owned temporal history currently contains a published frame.
    pub fn temporal_history_valid(&self) -> bool {
        self.temporal_resolve
            .as_ref()
            .is_some_and(temporal_resolve_gpu::TemporalResolveGpu::history_valid)
    }

    /// State of the current renderer-owned temporal command handoff.
    pub fn temporal_submission_state(&self) -> TemporalSubmissionState {
        self.temporal_resolve
            .as_ref()
            .map_or(TemporalSubmissionState::Idle, |temporal| {
                temporal.submission_state()
            })
    }

    /// Whether the next admitted temporal frame must start without previous history.
    pub fn temporal_reset_pending(&self) -> bool {
        self.temporal_reset_pending
    }

    /// Drop temporal history after a camera cut, seek, or host-owned discontinuity.
    pub fn invalidate_temporal_history(&mut self) {
        self.temporal_reset_pending = true;
        self.previous_camera_view_projection = None;
        if let Some(temporal) = self.temporal_resolve.as_mut() {
            temporal.invalidate_history();
        }
    }

    /// Current camera view-projection matrix (column-major).
    pub fn current_camera_view_projection(
        &self,
    ) -> crate::render::temporal_producers::Mat4ColumnMajor {
        let raw = self.active_camera_uniform(false).view_projection;
        crate::render::temporal_producers::Mat4ColumnMajor::from_cols(raw)
    }

    /// Previous frame's camera view-projection matrix, if history is valid.
    pub fn previous_camera_view_projection(
        &self,
    ) -> Option<crate::render::temporal_producers::Mat4ColumnMajor> {
        self.previous_camera_view_projection
    }

    /// Motion-vector texture view when temporal producers are allocated.
    pub fn temporal_motion_view(&self) -> Option<&etalon::TextureView> {
        self.temporal_producers.as_ref().map(|p| p.motion_view())
    }

    /// Reactive-mask texture view when temporal producers are allocated.
    pub fn temporal_reactive_view(&self) -> Option<&etalon::TextureView> {
        self.temporal_producers.as_ref().map(|p| p.reactive_view())
    }

    /// Records the temporal producer passes into `encoder`: inverse current view-projection (identity fallback), previous VP, and per-layer reactive weights (water 0.8, ambient 0.5).
    pub fn record_temporal_producers(&mut self, encoder: &mut etalon::CommandEncoder) {
        if let Some(ref producers) = self.temporal_producers {
            let inv_curr = self
                .current_camera_view_projection()
                .inverse()
                .map(|m| m.cols)
                .unwrap_or(crate::render::temporal_producers::Mat4ColumnMajor::IDENTITY.cols);
            let prev = self
                .previous_camera_view_projection
                .unwrap_or_else(|| self.current_camera_view_projection())
                .cols;
            let reactive_weights = [
                0.0,
                if self.water.has_geometry() { 0.8 } else { 0.0 },
                if self.ambient_enabled { 0.5 } else { 0.0 },
                0.0,
            ];
            producers.record_producers(encoder, &self.queue, inv_curr, prev, reactive_weights);
        }
    }

    /// Effective `temporal-schedule`.
    pub(super) fn effective_temporal_schedule(
        &self,
        schedule: crate::render::frame_graph::TemporalOutputSchedule,
    ) -> crate::render::frame_graph::TemporalOutputSchedule {
        if self.temporal_reset_pending && schedule.enabled {
            schedule.with_reset_history()
        } else {
            schedule
        }
    }

    /// Record a scheduled temporal output using real host producer views.
    ///
    /// `PortalGpu::render` intentionally does not fabricate motion vectors, reactive masks, or
    /// linear-depth views. Hosts that own those attachments call this seam with their command
    /// encoder before submission. It records resolve â†’ history publication â†’ final output and
    /// returns `false` without recording when the optional owner is unavailable or the schedule
    /// is not a complete temporal handoff.
    pub fn record_scheduled_temporal_output(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        inputs: temporal_resolve_gpu::TemporalResolveInputs<'_, '_>,
        target: &etalon::TextureView,
        schedule: crate::render::frame_graph::TemporalOutputSchedule,
    ) -> bool {
        let schedule = self.effective_temporal_schedule(schedule);
        let Some(temporal) = self.temporal_resolve.as_mut() else {
            return false;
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
