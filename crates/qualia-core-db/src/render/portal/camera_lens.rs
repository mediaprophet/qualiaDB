use super::*;
use crate::render::portal_camera_ext::{
    effective_eye_forward_up_target, effective_view_projection, unproject_screen_ray_from_vp,
};

#[wasm_bindgen]
impl QualiaPortal {
    /// Shared native lens state for hardware rendering and CPU picking.
    pub fn set_camera_near_plane(&mut self, near: f32) -> Result<(), JsValue> {
        if !near.is_finite() || !(0.00001..=1.0).contains(&near) {
            return Err(JsValue::from_str(
                "camera near plane outside admitted range",
            ));
        }
        self.camera.near_plane = near;
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_camera_near_plane(near);
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            webgl2.set_near_plane(near);
        }
        Ok(())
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
        if !near_m.is_finite() || !(0.00001..=1_000.0).contains(&near_m) {
            return;
        }
        let Some(_norm_q) =
            self.camera_ext
                .set_pose_6dof([eye_x, eye_y, eye_z], [qx, qy, qz, qw], fov_y_deg)
        else {
            return;
        };
        self.camera.near_plane = near_m;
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
