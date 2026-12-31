//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Extended camera state for `PortalGpu`, `QualiaPortal`, and `AnatomyWebGl2`:
//! - Aspect-adaptive `Hor+` vertical FOV preserving `>= min_horiz_fov_deg` (`52°` default) on
//!   portrait viewports (`aspect < 1.0`).
//! - Configurable near plane (`[0.01, 100_000.0] m`) and far plane (`250_000.0 m` default)
//!   independent of `CameraState::clamped()`'s `10.0 m` orbit cap and `ao_depth`'s LUT constant.
//! - True 6-DOF camera pose `(eye_xyz, quat_xyzw)` with full roll/bank and zero gimbal lock.
//! - Orthonormal `[eye, forward, up]` 9-float pose vector query for 3D HRTF `AudioListener`.
//! - Exact inverse `view_projection` screen-to-world ray unprojection (`[ox, oy, oz, dx, dy, dz]`).

use crate::render::camera::{
    look_at_rh, mat4_mul_col, orbit_eye_position_target, orbit_forward, perspective_rh_zo,
    CameraState,
};
use crate::render::telemetry::CameraUniform;

pub const DEFAULT_CAMERA_FOV_Y_DEG: f32 = 45.0;
pub const DEFAULT_CAMERA_MIN_HORIZ_FOV_DEG: f32 = 52.0;
pub const DEFAULT_CAMERA_FAR_PLANE: f32 = 250_000.0;
pub const MAX_CAMERA_NEAR_PLANE_M: f32 = 100_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExtendedCameraSettings {
    pub fov_y_deg: f32,
    pub min_horiz_fov_deg: f32,
    pub far_plane: f32,
    pub near_plane_m: Option<f32>,
    pub pose_6dof: Option<([f32; 3], [f32; 4])>,
    pub reverse_z_infinite: bool,
}

impl Default for ExtendedCameraSettings {
    fn default() -> Self {
        Self {
            fov_y_deg: DEFAULT_CAMERA_FOV_Y_DEG,
            min_horiz_fov_deg: DEFAULT_CAMERA_MIN_HORIZ_FOV_DEG,
            far_plane: DEFAULT_CAMERA_FAR_PLANE,
            near_plane_m: None,
            pose_6dof: None,
            reverse_z_infinite: false,
        }
    }
}

impl ExtendedCameraSettings {
    #[inline]
    pub fn clear_6dof(&mut self) {
        self.pose_6dof = None;
    }

    #[inline]
    pub fn set_fov_y_deg(&mut self, fov_y_deg: f32) -> bool {
        if !fov_y_deg.is_finite() {
            return false;
        }
        self.fov_y_deg = fov_y_deg.clamp(10.0, 120.0);
        true
    }

    #[inline]
    pub fn set_near_plane_m(&mut self, near_m: f32, min_m: f32) -> Option<f32> {
        if !near_m.is_finite() {
            return None;
        }
        let clamped = near_m.clamp(min_m.max(0.00001), MAX_CAMERA_NEAR_PLANE_M);
        self.near_plane_m = Some(clamped);
        Some(clamped)
    }

    #[inline]
    pub fn effective_near_plane(&self, camera: &CameraState) -> f32 {
        if let Some(near) = self.near_plane_m {
            if near.is_finite() {
                return near.clamp(0.00001, MAX_CAMERA_NEAR_PLANE_M);
            }
        }
        if camera.near_plane.is_finite() {
            camera.near_plane.clamp(0.00001, MAX_CAMERA_NEAR_PLANE_M)
        } else {
            0.05
        }
    }

    #[inline]
    pub fn set_far_plane(&mut self, far_m: f32) -> bool {
        if far_m.is_infinite() && far_m.is_sign_positive() {
            self.far_plane = 1.0e9;
            return true;
        }
        if !far_m.is_finite() || far_m < 10.0 {
            return false;
        }
        self.far_plane = far_m.clamp(10.0, 1.0e9);
        true
    }

    #[inline]
    pub fn set_pose_6dof(
        &mut self,
        eye: [f32; 3],
        quat_xyzw: [f32; 4],
        fov_y_deg: f32,
    ) -> Option<[f32; 4]> {
        if eye.iter().any(|v| !v.is_finite()) || !fov_y_deg.is_finite() {
            return None;
        }
        let q = normalize_quat(quat_xyzw)?;
        self.fov_y_deg = fov_y_deg.clamp(10.0, 120.0);
        self.pose_6dof = Some((eye, q));
        Some(q)
    }

    #[inline]
    pub fn effective_tan_half_fov_y(&self, aspect: f32) -> f32 {
        compute_hor_plus_tan_half_fov_y(self.fov_y_deg, self.min_horiz_fov_deg, aspect)
    }

    #[inline]
    pub fn effective_fov_y_rad(&self, aspect: f32) -> f32 {
        2.0 * self.effective_tan_half_fov_y(aspect).atan()
    }
}

/// Computes `tan(fov_y / 2)` enforcing `Hor+` minimum horizontal FOV whenever `aspect < 1.0`.
#[inline]
pub fn compute_hor_plus_tan_half_fov_y(
    fov_y_deg: f32,
    min_horiz_fov_deg: f32,
    aspect: f32,
) -> f32 {
    let safe_fov_y = if fov_y_deg.is_finite() {
        fov_y_deg.clamp(10.0, 120.0)
    } else {
        DEFAULT_CAMERA_FOV_Y_DEG
    };
    let base_tan_y = (0.5 * safe_fov_y.to_radians()).tan();
    let safe_aspect = if aspect.is_finite() {
        aspect.max(0.05)
    } else {
        1.0
    };
    if safe_aspect < 1.0 {
        let safe_min_x = if min_horiz_fov_deg.is_finite() {
            min_horiz_fov_deg.clamp(15.0, 140.0)
        } else {
            DEFAULT_CAMERA_MIN_HORIZ_FOV_DEG
        };
        let hor_plus_tan_y = (0.5 * safe_min_x.to_radians()).tan() / safe_aspect;
        let max_tan_y = (0.5 * 115.0_f32.to_radians()).tan();
        base_tan_y.max(hor_plus_tan_y).min(max_tan_y)
    } else {
        base_tan_y
    }
}

#[inline]
pub fn normalize_quat(q: [f32; 4]) -> Option<[f32; 4]> {
    if q.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let len2 = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
    if !len2.is_finite() || len2 <= 1.0e-12 {
        return None;
    }
    let inv = 1.0 / len2.sqrt();
    Some([q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv])
}

#[inline]
pub fn quat_rotate_vec3(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let [qx, qy, qz, qw] = q;
    let tx = 2.0 * (qy * v[2] - qz * v[1]);
    let ty = 2.0 * (qz * v[0] - qx * v[2]);
    let tz = 2.0 * (qx * v[1] - qy * v[0]);
    [
        v[0] + qw * tx + (qy * tz - qz * ty),
        v[1] + qw * ty + (qz * tx - qx * tz),
        v[2] + qw * tz + (qx * ty - qy * tx),
    ]
}

/// Returns world-space `(right, up, forward)` unit vectors for right-handed camera quaternion `q`
/// (identity quaternion looks along `-Z` with `+Y` up and `+X` right).
#[inline]
pub fn quat_basis_rh(q: [f32; 4]) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let right = quat_rotate_vec3(q, [1.0, 0.0, 0.0]);
    let up = quat_rotate_vec3(q, [0.0, 1.0, 0.0]);
    let back = quat_rotate_vec3(q, [0.0, 0.0, 1.0]);
    (right, up, [-back[0], -back[1], -back[2]])
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn normalize3_or(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let l2 = dot3(v, v);
    if l2.is_finite() && l2 > 1.0e-12 {
        let inv = 1.0 / l2.sqrt();
        [v[0] * inv, v[1] * inv, v[2] * inv]
    } else {
        fallback
    }
}

#[inline]
pub fn quat_view_matrix_rh(eye: [f32; 3], q: [f32; 4]) -> [[f32; 4]; 4] {
    let right = quat_rotate_vec3(q, [1.0, 0.0, 0.0]);
    let up = quat_rotate_vec3(q, [0.0, 1.0, 0.0]);
    let back = quat_rotate_vec3(q, [0.0, 0.0, 1.0]);
    [
        [right[0], up[0], back[0], 0.0],
        [right[1], up[1], back[1], 0.0],
        [right[2], up[2], back[2], 0.0],
        [-dot3(right, eye), -dot3(up, eye), -dot3(back, eye), 1.0],
    ]
}

/// Resolves orthonormal `(eye, forward, up, target)` from either the active 6-DOF pose or
/// spherical orbit state.
#[inline]
pub fn effective_eye_forward_up_target(
    camera: &CameraState,
    ext: &ExtendedCameraSettings,
) -> ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) {
    if let Some((eye, q)) = ext.pose_6dof {
        let (_right, up, forward) = quat_basis_rh(q);
        let fwd = normalize3_or(forward, [0.0, 0.0, -1.0]);
        let ortho_up = normalize3_or(up, [0.0, 1.0, 0.0]);
        let target = [eye[0] + fwd[0], eye[1] + fwd[1], eye[2] + fwd[2]];
        (eye, fwd, ortho_up, target)
    } else {
        let state = camera.clamped();
        let eye = orbit_eye_position_target(state.yaw, state.pitch, state.zoom, state.target);
        let forward = normalize3_or(orbit_forward(state.yaw, state.pitch), [0.0, 0.0, -1.0]);
        let world_up = if forward[1].abs() > 0.999 {
            [0.0, 0.0, 1.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let right = normalize3_or(cross3(forward, world_up), [1.0, 0.0, 0.0]);
        let up = normalize3_or(cross3(right, forward), [0.0, 1.0, 0.0]);
        (eye, forward, up, state.target)
    }
}

/// Returns `[eye_x, eye_y, eye_z, fwd_x, fwd_y, fwd_z, up_x, up_y, up_z]` reflecting the active
/// 6-DOF pose (`pose_6dof`) or spherical orbit pose.
#[inline]
pub fn camera_pose_vectors(camera: &CameraState, ext: &ExtendedCameraSettings) -> [f32; 9] {
    let (eye, fwd, up, _target) = effective_eye_forward_up_target(camera, ext);
    [
        eye[0], eye[1], eye[2], fwd[0], fwd[1], fwd[2], up[0], up[1], up[2],
    ]
}

#[inline]
pub fn effective_view_matrix(
    camera: &CameraState,
    ext: &ExtendedCameraSettings,
) -> [[f32; 4]; 4] {
    if let Some((eye, q)) = ext.pose_6dof {
        quat_view_matrix_rh(eye, q)
    } else {
        let state = camera.clamped();
        let eye = orbit_eye_position_target(state.yaw, state.pitch, state.zoom, state.target);
        look_at_rh(eye, state.target, [0.0, 1.0, 0.0])
    }
}

/// Right-handed Reverse-Z infinite far-plane perspective matrix (`near -> 1.0`, `inf -> 0.0`)
/// matching WebGPU `[0, 1]` NDC and WebGL2 `EXT_clip_control` `ZERO_TO_ONE_EXT`.
#[inline]
pub fn reverse_z_infinite_perspective_rh(
    tan_half_fov_y: f32,
    aspect: f32,
    near: f32,
) -> [[f32; 4]; 4] {
    let f = 1.0 / tan_half_fov_y.max(1.0e-4);
    let a = aspect.max(0.05);
    let n = near.max(1.0e-5);
    [
        [f / a, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, 0.0, -1.0],
        [0.0, 0.0, n, 0.0],
    ]
}

#[inline]
pub fn effective_view_projection(
    camera: &CameraState,
    ext: &ExtendedCameraSettings,
    aspect: f32,
) -> [[f32; 4]; 4] {
    let view = effective_view_matrix(camera, ext);
    let near = ext.effective_near_plane(camera);
    let far = ext.far_plane.max(near * 4.0 + 10.0);
    let tan_half_fov = ext.effective_tan_half_fov_y(aspect);
    let proj = if ext.reverse_z_infinite {
        reverse_z_infinite_perspective_rh(tan_half_fov, aspect.max(0.05), near)
    } else {
        perspective_rh_zo(tan_half_fov, aspect.max(0.05), near, far)
    };
    mat4_mul_col(proj, view)
}

#[inline]
pub fn effective_camera_uniform(
    camera: &CameraState,
    ext: &ExtendedCameraSettings,
    aspect: f32,
    tensor_mode: bool,
) -> CameraUniform {
    let state = camera.clamped();
    let (eye, forward, _up, target) = effective_eye_forward_up_target(camera, ext);
    let (yaw, pitch, zoom) = if ext.pose_6dof.is_some() {
        let fy = forward[1].clamp(-1.0, 1.0);
        let pitch_est = (-fy).asin();
        let yaw_est = (-forward[0]).atan2(-forward[2]);
        (yaw_est, pitch_est, 1.0)
    } else {
        (state.yaw, state.pitch, state.zoom)
    };
    let mut padding = [0.0_f32; 12];
    padding[1] = eye[0];
    padding[2] = eye[1];
    padding[3] = eye[2];
    padding[4] = target[0];
    padding[5] = target[1];
    padding[6] = target[2];
    padding[7] = camera.sun_dir[0];
    padding[8] = camera.sun_dir[1];
    padding[9] = camera.sun_dir[2];
    padding[10] = camera.sun_intensity;
    padding[11] = camera.ambient_intensity;
    CameraUniform {
        view_projection: effective_view_projection(camera, ext, aspect),
        yaw,
        pitch,
        zoom,
        tensor_mode: u32::from(tensor_mode),
        _padding: padding,
    }
}

#[path = "portal_camera_ray.rs"]
mod ray;
pub use ray::{
    invert_mat4_col_f64, unproject_screen_ray_from_vp,
    unproject_screen_ray_from_vp_with_reverse_z,
};

#[cfg(test)]
#[path = "portal_camera_ext_tests.rs"]
mod tests;
