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

/// Exact `4x4` column-major matrix inversion (`f64` cofactors to eliminate catastrophic cancellation
/// across large far-plane ratios).
pub fn invert_mat4_col_f64(m: [[f32; 4]; 4]) -> Option<[[f32; 4]; 4]> {
    let mut a = [0.0_f64; 16];
    for c in 0..4 {
        for r in 0..4 {
            let v = f64::from(m[c][r]);
            if !v.is_finite() {
                return None;
            }
            a[c * 4 + r] = v;
        }
    }
    let s0 = a[0] * a[5] - a[4] * a[1];
    let s1 = a[0] * a[6] - a[4] * a[2];
    let s2 = a[0] * a[7] - a[4] * a[3];
    let s3 = a[1] * a[6] - a[5] * a[2];
    let s4 = a[1] * a[7] - a[5] * a[3];
    let s5 = a[2] * a[7] - a[6] * a[3];

    let c5 = a[10] * a[15] - a[14] * a[11];
    let c4 = a[9] * a[15] - a[13] * a[11];
    let c3 = a[9] * a[14] - a[13] * a[10];
    let c2 = a[8] * a[15] - a[12] * a[11];
    let c1 = a[8] * a[14] - a[12] * a[10];
    let c0 = a[8] * a[13] - a[12] * a[9];

    let det = s0 * c5 - s1 * c4 + s2 * c3 + s3 * c2 - s4 * c1 + s5 * c0;
    if !det.is_finite() || det.abs() < 1.0e-18 {
        return None;
    }
    let inv_det = 1.0 / det;
    let inv = [
        [
            ((a[5] * c5 - a[6] * c4 + a[7] * c3) * inv_det) as f32,
            ((-a[1] * c5 + a[2] * c4 - a[3] * c3) * inv_det) as f32,
            ((a[13] * s5 - a[14] * s4 + a[15] * s3) * inv_det) as f32,
            ((-a[9] * s5 + a[10] * s4 - a[11] * s3) * inv_det) as f32,
        ],
        [
            ((-a[4] * c5 + a[6] * c2 - a[7] * c1) * inv_det) as f32,
            ((a[0] * c5 - a[2] * c2 + a[3] * c1) * inv_det) as f32,
            ((-a[12] * s5 + a[14] * s2 - a[15] * s1) * inv_det) as f32,
            ((a[8] * s5 - a[10] * s2 + a[11] * s1) * inv_det) as f32,
        ],
        [
            ((a[4] * c4 - a[5] * c2 + a[7] * c0) * inv_det) as f32,
            ((-a[0] * c4 + a[1] * c2 - a[3] * c0) * inv_det) as f32,
            ((a[12] * s4 - a[13] * s2 + a[15] * s0) * inv_det) as f32,
            ((-a[8] * s4 + a[9] * s2 - a[11] * s0) * inv_det) as f32,
        ],
        [
            ((-a[4] * c3 + a[5] * c1 - a[6] * c0) * inv_det) as f32,
            ((a[0] * c3 - a[1] * c1 + a[2] * c0) * inv_det) as f32,
            ((-a[12] * s3 + a[13] * s1 - a[14] * s0) * inv_det) as f32,
            ((a[8] * s3 - a[9] * s1 + a[10] * s0) * inv_det) as f32,
        ],
    ];
    Some(inv)
}

#[inline]
fn unproject_point(inv_vp: [[f32; 4]; 4], ndc: [f32; 3]) -> Option<[f32; 3]> {
    let mut clip = [0.0_f64; 4];
    let p = [f64::from(ndc[0]), f64::from(ndc[1]), f64::from(ndc[2]), 1.0];
    for r in 0..4 {
        clip[r] = f64::from(inv_vp[0][r]) * p[0]
            + f64::from(inv_vp[1][r]) * p[1]
            + f64::from(inv_vp[2][r]) * p[2]
            + f64::from(inv_vp[3][r]) * p[3];
    }
    if !clip[3].is_finite() || clip[3].abs() < 1.0e-12 {
        return None;
    }
    let inv_w = 1.0 / clip[3];
    Some([
        (clip[0] * inv_w) as f32,
        (clip[1] * inv_w) as f32,
        (clip[2] * inv_w) as f32,
    ])
}

/// Unprojects viewport pixel `(px_x, px_y)` in `[0..width] x [0..height]` into a world-space ray
/// `[ox, oy, oz, dx, dy, dz]` using the exact active `view_projection` matrix.
pub fn unproject_screen_ray_from_vp(
    view_projection: [[f32; 4]; 4],
    fallback_eye: [f32; 3],
    fallback_forward: [f32; 3],
    px_x: f32,
    px_y: f32,
    width: u32,
    height: u32,
) -> [f32; 6] {
    unproject_screen_ray_from_vp_with_reverse_z(
        view_projection,
        fallback_eye,
        fallback_forward,
        px_x,
        px_y,
        width,
        height,
        false,
    )
}

/// Unprojects viewport pixel `(px_x, px_y)` into `[ox, oy, oz, dx, dy, dz]`, selecting NDC depth
/// planes `(1.0 -> 0.5)` when `reverse_z_infinite` is active or `(0.0 -> 0.5)` for standard `[0, 1]`.
#[allow(clippy::too_many_arguments)]
pub fn unproject_screen_ray_from_vp_with_reverse_z(
    view_projection: [[f32; 4]; 4],
    fallback_eye: [f32; 3],
    fallback_forward: [f32; 3],
    px_x: f32,
    px_y: f32,
    width: u32,
    height: u32,
    reverse_z_infinite: bool,
) -> [f32; 6] {
    let w = width.max(1) as f32;
    let h = height.max(1) as f32;
    let sx = if px_x.is_finite() { px_x } else { 0.5 * w };
    let sy = if px_y.is_finite() { px_y } else { 0.5 * h };
    let ndc_x = (2.0 * sx / w) - 1.0;
    let ndc_y = 1.0 - (2.0 * sy / h);
    let z_near = if reverse_z_infinite { 1.0 } else { 0.0 };

    if let Some(inv_vp) = invert_mat4_col_f64(view_projection) {
        if let (Some(p_near), Some(p_mid)) = (
            unproject_point(inv_vp, [ndc_x, ndc_y, z_near]),
            unproject_point(inv_vp, [ndc_x, ndc_y, 0.5]),
        ) {
            let raw = [
                p_mid[0] - p_near[0],
                p_mid[1] - p_near[1],
                p_mid[2] - p_near[2],
            ];
            let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt();
            if len.is_finite() && len > 1.0e-8 {
                let inv = 1.0 / len;
                return [
                    p_near[0],
                    p_near[1],
                    p_near[2],
                    raw[0] * inv,
                    raw[1] * inv,
                    raw[2] * inv,
                ];
            }
        }
    }
    [
        fallback_eye[0],
        fallback_eye[1],
        fallback_eye[2],
        fallback_forward[0],
        fallback_forward[1],
        fallback_forward[2],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hor_plus_preserves_52_deg_horizontal_fov_on_portrait_mobile() {
        let aspect_portrait = 360.0_f32 / 800.0;
        let tan_y = compute_hor_plus_tan_half_fov_y(45.0, 52.0, aspect_portrait);
        let horiz_fov_deg = 2.0 * (tan_y * aspect_portrait).atan().to_degrees();
        assert!(
            (horiz_fov_deg - 52.0).abs() < 0.05,
            "expected >= 52 deg portrait horizontal FOV, got {horiz_fov_deg}"
        );

        let aspect_desktop = 16.0_f32 / 9.0;
        let tan_y_desktop = compute_hor_plus_tan_half_fov_y(45.0, 52.0, aspect_desktop);
        assert!((tan_y_desktop - (22.5_f32.to_radians()).tan()).abs() < 1.0e-5);
    }

    #[test]
    fn pose_6dof_camera_pose_vectors_near_plane_and_screen_ray_align() {
        let cam = CameraState::default();
        let mut ext = ExtendedCameraSettings::default();
        let half_roll = 0.5 * 30.0_f32.to_radians();
        let q = [0.0, 0.0, half_roll.sin(), half_roll.cos()];
        ext.set_pose_6dof([10.0, 2.0, -4.0], q, 60.0)
            .expect("valid unit quaternion");
        assert_eq!(ext.set_near_plane_m(25_000.0, 0.01), Some(25_000.0));
        assert!((ext.effective_near_plane(&cam) - 25_000.0).abs() < 1.0e-3);

        let vecs = camera_pose_vectors(&cam, &ext);
        assert_eq!(&vecs[0..3], &[10.0, 2.0, -4.0]);
        assert!((vecs[5] + 1.0).abs() < 1.0e-5);
        assert!((vecs[6] + 0.5).abs() < 1.0e-4, "30 deg roll tilts +Y up toward -X: {vecs:?}");

        let vp = effective_view_projection(&cam, &ext, 360.0 / 800.0);
        let (eye, fwd, _up, _tgt) = effective_eye_forward_up_target(&cam, &ext);
        let ray = unproject_screen_ray_from_vp(vp, eye, fwd, 180.0, 400.0, 360, 800);
        assert!((ray[3]).abs() < 1.0e-4);
        assert!((ray[4]).abs() < 1.0e-4);
        assert!((ray[5] + 1.0).abs() < 1.0e-4, "center ray must point down -Z: {ray:?}");
    }

    #[test]
    fn reverse_z_infinite_maps_near_to_one_lunar_positive_and_unprojects_ray() {
        let cam = CameraState::default();
        let mut ext = ExtendedCameraSettings::default();
        ext.set_pose_6dof([0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], 60.0)
            .expect("identity quat");
        ext.set_near_plane_m(0.1, 0.01);
        ext.reverse_z_infinite = true;

        let vp = effective_view_projection(&cam, &ext, 16.0 / 9.0);
        // View-space z = -near -> clip_z = near, clip_w = near -> ndc_z = 1.0
        let clip_z_near = vp[2][2] * (-0.1) + vp[3][2];
        let clip_w_near = vp[2][3] * (-0.1) + vp[3][3];
        assert!((clip_z_near / clip_w_near - 1.0).abs() < 1e-6);

        // Lunar distance (384,400 km = 3.844e8 m) stays strictly > 0.0 in f32
        let clip_z_moon = vp[2][2] * (-3.844e8_f32) + vp[3][2];
        let clip_w_moon = vp[2][3] * (-3.844e8_f32) + vp[3][3];
        assert!(clip_z_moon / clip_w_moon > 0.0);

        let ray = unproject_screen_ray_from_vp_with_reverse_z(
            vp,
            [0.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
            640.0,
            360.0,
            1280,
            720,
            true,
        );
        assert!(ray[3].abs() < 1e-4 && ray[4].abs() < 1e-4 && (ray[5] + 1.0).abs() < 1e-4);
    }
}
