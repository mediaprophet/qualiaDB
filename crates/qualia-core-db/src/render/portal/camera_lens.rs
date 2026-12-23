//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Shared native camera lens, 6-DOF pose, `Hor+` FOV, near/far plane, 3D HRTF listener basis,
//! and inverse-VP `screen_ray` bindings for `QualiaPortal`.

use super::*;
use crate::render::portal_camera_ext::{
    camera_pose_vectors, effective_eye_forward_up_target, effective_view_projection,
    unproject_screen_ray_from_vp, MAX_CAMERA_NEAR_PLANE_M,
};

#[wasm_bindgen]
impl QualiaPortal {
    /// Clamps `near_m` to `[0.01, 100_000.0]` metres and updates `CameraState.near_plane` and
    /// `ExtendedCameraSettings` on both WebGPU and WebGL2.
    pub fn set_camera_near_plane(&mut self, near_m: f32) {
        if !near_m.is_finite() {
            return;
        }
        let clamped = near_m.clamp(0.01, MAX_CAMERA_NEAR_PLANE_M);
        self.camera.near_plane = clamped;
        self.camera_ext.near_plane_m = Some(clamped);
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_camera_near_plane(clamped);
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            webgl2.set_near_plane(clamped);
            webgl2.set_camera_ext(self.camera_ext);
        }
    }

    /// Returns `9` `f32`s `[eye_x, eye_y, eye_z, fwd_x, fwd_y, fwd_z, up_x, up_y, up_z]`
    /// reflecting the active 6-DOF quaternion pose (`pose_6dof`) or spherical orbit pose.
    pub fn camera_pose_vectors(&self) -> Vec<f32> {
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_ref() {
            return gpu.camera_pose_vectors().to_vec();
        }
        camera_pose_vectors(&self.camera, &self.camera_ext).to_vec()
    }

    /// Sets vertical field-of-view in degrees (`Hor+` automatically enforces `>= 52°` horizontal
    /// FOV whenever `aspect < 1.0`).
    pub fn set_camera_fov(&mut self, fov_y_deg: f32) {
        if !self.camera_ext.set_fov_y_deg(fov_y_deg) {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_camera_fov(fov_y_deg);
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            webgl2.set_camera_ext(self.camera_ext);
        }
    }

    /// Sets the camera far clip plane in metres (`>= 10.0`, default `250_000.0`).
    pub fn set_camera_far_plane(&mut self, far_m: f32) {
        if !self.camera_ext.set_far_plane(far_m) {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_camera_far_plane(far_m);
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            webgl2.set_camera_ext(self.camera_ext);
        }
    }

    /// Sets an explicit 6-DOF camera pose `(eye, quat_xyzw)` with full roll/bank, vertical
    /// `fov_y_deg`, and `near_m`. Cleared automatically if legacy `set_camera` / `set_camera_pan`
    /// / `set_camera_target` is subsequently called.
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
    ) {
        if !near_m.is_finite() || !(0.00001..=MAX_CAMERA_NEAR_PLANE_M).contains(&near_m) {
            return;
        }
        let Some(_norm_q) =
            self.camera_ext
                .set_pose_6dof([eye_x, eye_y, eye_z], [qx, qy, qz, qw], fov_y_deg)
        else {
            return;
        };
        self.camera.near_plane = near_m;
        self.camera_ext.near_plane_m = Some(near_m);
        let (_eye, forward, _up, target) =
            effective_eye_forward_up_target(&self.camera, &self.camera_ext);
        self.camera.target = target;
        self.camera.pitch = (-forward[1].clamp(-1.0, 1.0)).asin();
        self.camera.yaw = (-forward[0]).atan2(-forward[2]);

        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_camera_pose_6dof(
                eye_x, eye_y, eye_z, qx, qy, qz, qw, fov_y_deg, near_m,
            );
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            webgl2.set_near_plane(near_m);
            webgl2.set_camera_ext(self.camera_ext);
        }
    }

    /// Unprojects viewport pixel `(px_x, px_y)` in `[0..width] x [0..height]` into a 6-float
    /// world-space ray `[ox, oy, oz, dx, dy, dz]` using the active `Hor+` / 6-DOF `view_projection`.
    pub fn screen_ray(&self, px_x: f32, px_y: f32, width: u32, height: u32) -> Vec<f32> {
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_ref() {
            return gpu.screen_ray(px_x, px_y, width, height).to_vec();
        }
        let w = width.max(1);
        let h = height.max(1);
        let aspect = w as f32 / h as f32;
        let vp = effective_view_projection(&self.camera, &self.camera_ext, aspect);
        let (eye, forward, _up, _target) =
            effective_eye_forward_up_target(&self.camera, &self.camera_ext);
        unproject_screen_ray_from_vp(vp, eye, forward, px_x, px_y, w, h).to_vec()
    }
}
