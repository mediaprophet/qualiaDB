// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! 3D/4D Volumetric Clouds ABI (`volumetric_clouds_4d.wgsl`), hardware-tier sizing
//! consuming `ResolutionScale`, and Lengyel oblique-near-plane planar reflections
//! (`planar_reflection.wgsl`) for WebGPU `[0, 1]` clip-space Z.

use bytemuck::{Pod, Zeroable};
use core::f32::consts::PI;
use core::mem::{align_of, size_of};
use etalon_render::frame_quality::frame_graph::ResolutionScale;

pub const CLOUDS_FLAG_REVERSE_Z: u32 = 1 << 0;
pub const CLOUDS_FLAG_INFINITE_FAR: u32 = 1 << 1;
pub const CLOUDS_FLAG_TEMPORAL_REPROJECT: u32 = 1 << 2;
pub const CLOUDS_FLAG_HAS_HISTORY: u32 = 1 << 3;
pub const PLANAR_FLAG_REVERSE_Z: u32 = 1 << 0;
pub const PLANAR_FLAG_INFINITE_FAR: u32 = 1 << 1;
pub const PLANAR_FLAG_USE_DEPTH_FADE: u32 = 1 << 2;
pub const PLANAR_FLAG_ENABLED: u32 = 1 << 3;
pub const PLANAR_FLAG_NORMALS_UNORM: u32 = 1 << 4;

/// GPU uniform matching `VolumetricCloudsUniform` in `volumetric_clouds_4d.wgsl` (272 bytes).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct VolumetricCloudsUniformGpu {
    pub inv_view_proj: [[f32; 4]; 4],
    pub prev_view_proj: [[f32; 4]; 4],
    pub camera_pos_time: [f32; 4],
    pub sun_dir_intensity: [f32; 4],
    pub sun_color_coverage: [f32; 4],
    pub sky_ambient_density: [f32; 4],
    pub wind_vel_shear: [f32; 4],
    pub layer_alt_params: [f32; 4],
    pub phase_params: [f32; 4],
    pub ray_march_params: [f32; 4],
    pub flags_and_steps: [u32; 4],
}
const _: () = assert!(size_of::<VolumetricCloudsUniformGpu>() == 272);
const _: () = assert!(align_of::<VolumetricCloudsUniformGpu>() == 16);

/// GPU uniform matching `PlanarReflectionUniform` in `planar_reflection.wgsl` (208 bytes).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct PlanarReflectionUniformGpu {
    pub mirror_view_proj: [[f32; 4]; 4],
    pub inv_view_proj: [[f32; 4]; 4],
    pub plane_normal_d: [f32; 4],
    pub camera_pos_rough: [f32; 4],
    pub distort_fresnel: [f32; 4],
    pub depth_params: [f32; 4],
    pub viewport_flags: [u32; 4],
}
const _: () = assert!(size_of::<PlanarReflectionUniformGpu>() == 208);
const _: () = assert!(align_of::<PlanarReflectionUniformGpu>() == 16);

/// Hardware tier ladder (`H0..H6`) for volumetric clouds resolution and step budgets.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CloudsHardwareTier { H0 = 0, H1 = 1, H2 = 2, H3 = 3, H4 = 4, H5 = 5, H6 = 6 }

/// Resolved volumetric cloud pass configuration for a hardware tier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CloudsTierConfig {
    pub tier: CloudsHardwareTier,
    pub enabled: bool,
    pub bypass_to_2d: bool,
    pub resolution_scale: Option<ResolutionScale>,
    pub primary_steps: u32,
    pub light_steps: u32,
    pub temporal_history_blend: f32,
}

impl CloudsTierConfig {
    #[inline]
    pub const fn scaled_target_extent(self, width: u32, height: u32) -> Option<(u32, u32)> {
        match self.resolution_scale {
            Some(scale) => Some(scale.scaled_extent(width, height)),
            None => None,
        }
    }
}

/// `H0/H1` bypass to 2D clouds, `H2` quarter-res, `H3..H6` half-res via `ResolutionScale`.
#[inline]
pub const fn clouds_tier_config(tier: CloudsHardwareTier) -> CloudsTierConfig {
    match tier {
        CloudsHardwareTier::H0 | CloudsHardwareTier::H1 => CloudsTierConfig {
            tier, enabled: false, bypass_to_2d: true, resolution_scale: None,
            primary_steps: 0, light_steps: 0, temporal_history_blend: 0.0,
        },
        CloudsHardwareTier::H2 => CloudsTierConfig {
            tier, enabled: true, bypass_to_2d: false, resolution_scale: Some(ResolutionScale::Quarter),
            primary_steps: 24, light_steps: 4, temporal_history_blend: 0.88,
        },
        CloudsHardwareTier::H3 => CloudsTierConfig {
            tier, enabled: true, bypass_to_2d: false, resolution_scale: Some(ResolutionScale::Half),
            primary_steps: 40, light_steps: 6, temporal_history_blend: 0.85,
        },
        CloudsHardwareTier::H4 => CloudsTierConfig {
            tier, enabled: true, bypass_to_2d: false, resolution_scale: Some(ResolutionScale::Half),
            primary_steps: 56, light_steps: 6, temporal_history_blend: 0.85,
        },
        CloudsHardwareTier::H5 | CloudsHardwareTier::H6 => CloudsTierConfig {
            tier, enabled: true, bypass_to_2d: false, resolution_scale: Some(ResolutionScale::Half),
            primary_steps: 64, light_steps: 8, temporal_history_blend: 0.82,
        },
    }
}

/// Errors returned by planar mirror / oblique projection builders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanarReflectionError {
    NonFiniteInput,
    DegeneratePlaneNormal,
    SingularCameraMatrix,
    CameraOnPlane,
    DegenerateClipPlane,
}

/// Complete column-major mirror camera transform bundle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MirrorCameraMatrices {
    pub reflection_matrix: [[f32; 4]; 4],
    pub mirror_view: [[f32; 4]; 4],
    pub oblique_proj: [[f32; 4]; 4],
    pub mirror_view_proj: [[f32; 4]; 4],
    pub reflected_camera_pos: [f32; 3],
}

#[inline]
fn sanitize_f32(x: f32, fallback: f32) -> f32 {
    if x.is_finite() && x.abs() < 1.0e20 { x } else { fallback }
}

/// Pure CPU reference matching WGSL `hg_single`.
#[inline]
pub fn hg_single_cpu(cos_theta: f32, g_in: f32) -> f32 {
    let g = sanitize_f32(g_in, 0.0).clamp(-0.95, 0.95);
    let ct = sanitize_f32(cos_theta, 0.0).clamp(-1.0, 1.0);
    let g2 = g * g;
    let denom = (1.0 + g2 - 2.0 * g * ct).max(1.0e-6);
    (1.0 - g2) / (4.0 * PI * denom.powf(1.5))
}

/// Pure CPU reference matching WGSL `hg_dual_lobe`.
#[inline]
pub fn hg_dual_lobe_cpu(cos_theta: f32, g_fwd: f32, g_back: f32, blend: f32) -> f32 {
    let w = sanitize_f32(blend, 0.5).clamp(0.0, 1.0);
    let back = hg_single_cpu(cos_theta, g_back);
    back + (hg_single_cpu(cos_theta, g_fwd) - back) * w
}

/// Pure CPU reference matching WGSL `beer_powder` (monotonic `T(d2) <= T(d1)`).
#[inline]
pub fn beer_powder_cpu(optical_depth: f32, cos_theta: f32, powder_strength: f32) -> f32 {
    let tau = sanitize_f32(optical_depth, 0.0).max(0.0);
    let ct = sanitize_f32(cos_theta, 0.0).clamp(-1.0, 1.0);
    let p = sanitize_f32(powder_strength, 0.30).clamp(0.0, 1.0 / 3.0)
        * (1.0 - (0.5 + 0.5 * ct).clamp(0.0, 1.0));
    ((-tau).exp() * (1.0 - p * (-2.0 * tau).exp())).clamp(0.0, 1.0)
}

/// Pure CPU reference matching WGSL `clouds_multi_scatter` (4 energy-conserving octaves).
pub fn clouds_multi_scatter_cpu(
    light_optical_depth: f32, cos_theta: f32, g_fwd: f32, g_back: f32,
    lobe_blend: f32, powder_strength: f32,
) -> f32 {
    let tau = sanitize_f32(light_optical_depth, 0.0).max(0.0);
    let (mut scatter, mut norm, mut a, mut b, mut c) = (0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32);
    for _ in 0..4 {
        scatter += a * hg_dual_lobe_cpu(cos_theta, g_fwd * c, g_back * c, lobe_blend)
            * beer_powder_cpu(tau * b, cos_theta, powder_strength);
        norm += a;
        a *= 0.5;
        b *= 0.5;
        c *= 0.5;
    }
    scatter / norm.max(1.0e-6)
}

fn mat4_mul(a: [[f32; 4]; 4], b: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 { out[c][r] = (0..4).map(|k| a[k][r] * b[c][k]).sum(); }
    }
    out
}

fn mat4_transpose(m: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 { out[c][r] = m[r][c]; }
    }
    out
}

fn mat4_mul_vec4(m: [[f32; 4]; 4], v: [f32; 4]) -> [f32; 4] {
    [
        m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2] + m[3][0] * v[3],
        m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2] + m[3][1] * v[3],
        m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2] + m[3][2] * v[3],
        m[0][3] * v[0] + m[1][3] * v[1] + m[2][3] * v[2] + m[3][3] * v[3],
    ]
}

fn mat4_is_finite(m: [[f32; 4]; 4]) -> bool { m.iter().flatten().all(|x| x.is_finite()) }

fn mat4_inverse(m: [[f32; 4]; 4]) -> Option<[[f32; 4]; 4]> {
    if !mat4_is_finite(m) { return None; }
    let mut aug = [[0.0f64; 8]; 4];
    for r in 0..4 {
        for c in 0..4 { aug[r][c] = m[c][r] as f64; }
        aug[r][4 + r] = 1.0;
    }
    for col in 0..4 {
        let mut pivot_row = col;
        let mut best = aug[col][col].abs();
        for r in (col + 1)..4 {
            let v = aug[r][col].abs();
            if v > best { best = v; pivot_row = r; }
        }
        if best < 1.0e-12 { return None; }
        if pivot_row != col { aug.swap(pivot_row, col); }
        let inv_p = 1.0 / aug[col][col];
        for k in 0..8 { aug[col][k] *= inv_p; }
        for r in 0..4 {
            if r != col {
                let factor = aug[r][col];
                for k in 0..8 { aug[r][k] -= factor * aug[col][k]; }
            }
        }
    }
    let mut out = [[0.0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            let v = aug[r][4 + c] as f32;
            if !v.is_finite() { return None; }
            out[c][r] = v;
        }
    }
    Some(out)
}

fn normalize_plane(n: [f32; 3], d: f32) -> Result<([f32; 3], f32), PlanarReflectionError> {
    if !d.is_finite() || !n.iter().all(|v| v.is_finite()) {
        return Err(PlanarReflectionError::NonFiniteInput);
    }
    let len2 = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
    if len2 <= 1.0e-12 { return Err(PlanarReflectionError::DegeneratePlaneNormal); }
    let inv = 1.0 / len2.sqrt();
    Ok(([n[0] * inv, n[1] * inv, n[2] * inv], d * inv))
}

/// Column-major Householder reflection matrix across `n.p + d = 0`.
pub fn planar_reflection_matrix(n: [f32; 3], d: f32) -> Result<[[f32; 4]; 4], PlanarReflectionError> {
    let (n, d) = normalize_plane(n, d)?;
    let (nx, ny, nz) = (n[0], n[1], n[2]);
    Ok([
        [1.0 - 2.0 * nx * nx, -2.0 * ny * nx, -2.0 * nz * nx, 0.0],
        [-2.0 * nx * ny, 1.0 - 2.0 * ny * ny, -2.0 * nz * ny, 0.0],
        [-2.0 * nx * nz, -2.0 * ny * nz, 1.0 - 2.0 * nz * nz, 0.0],
        [-2.0 * d * nx, -2.0 * d * ny, -2.0 * d * nz, 1.0],
    ])
}

/// Reflects a world-space point across `n.p + d = 0`.
pub fn reflect_point_across_plane(p: [f32; 3], n: [f32; 3], d: f32) -> Result<[f32; 3], PlanarReflectionError> {
    if !p.iter().all(|v| v.is_finite()) { return Err(PlanarReflectionError::NonFiniteInput); }
    let (n, d) = normalize_plane(n, d)?;
    let dist = n[0] * p[0] + n[1] * p[1] + n[2] * p[2] + d;
    Ok([p[0] - 2.0 * dist * n[0], p[1] - 2.0 * dist * n[1], p[2] - 2.0 * dist * n[2]])
}

/// Lengyel oblique near-plane projection for standard-Z WebGPU `[0, 1]` clip-space (near=0, far=1).
/// Modifies row 2 so `clip_plane_view` maps to `z_ndc == 0.0` and far corner stays at `1.0`.
/// Requires a standard-Z projection and positive clip-plane polarity (`denom > 1.0e-6`, `scale > 0.0`);
/// reverse-Z or inverted-polarity planes fail closed with `DegenerateClipPlane`.
pub fn lengyel_oblique_projection_webgpu_z01(
    cam_proj: [[f32; 4]; 4], clip_plane_view: [f32; 4],
) -> Result<[[f32; 4]; 4], PlanarReflectionError> {
    if !clip_plane_view.iter().all(|v| v.is_finite()) {
        return Err(PlanarReflectionError::NonFiniteInput);
    }
    let proj_inv = mat4_inverse(cam_proj).ok_or(PlanarReflectionError::SingularCameraMatrix)?;
    let sgn = |x: f32| if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { 0.0 };
    let q_view = mat4_mul_vec4(proj_inv, [sgn(clip_plane_view[0]), sgn(clip_plane_view[1]), 1.0, 1.0]);
    let denom = (0..4).map(|i| clip_plane_view[i] * q_view[i]).sum::<f32>();
    if denom <= 1.0e-6 || !denom.is_finite() {
        return Err(PlanarReflectionError::DegenerateClipPlane);
    }
    let row3_dot_q = (0..4).map(|c| cam_proj[c][3] * q_view[c]).sum::<f32>();
    let scale = row3_dot_q / denom;
    if scale <= 0.0 || !scale.is_finite() {
        return Err(PlanarReflectionError::DegenerateClipPlane);
    }
    let mut out = cam_proj;
    for c in 0..4 { out[c][2] = clip_plane_view[c] * scale; }
    if !mat4_is_finite(out) { return Err(PlanarReflectionError::DegenerateClipPlane); }
    Ok(out)
}

/// Builds the full mirror camera bundle (det(R) = -1, so mirror passes invert face culling).
pub fn build_mirror_camera_matrices(
    cam_view: [[f32; 4]; 4], cam_proj: [[f32; 4]; 4], plane_normal: [f32; 3], plane_d: f32,
) -> Result<MirrorCameraMatrices, PlanarReflectionError> {
    let (mut n, mut d) = normalize_plane(plane_normal, plane_d)?;
    let cam_view_inv = mat4_inverse(cam_view).ok_or(PlanarReflectionError::SingularCameraMatrix)?;
    let cam_pos = [cam_view_inv[3][0], cam_view_inv[3][1], cam_view_inv[3][2]];
    let cam_side = n[0] * cam_pos[0] + n[1] * cam_pos[1] + n[2] * cam_pos[2] + d;
    if cam_side.abs() < 1.0e-4 { return Err(PlanarReflectionError::CameraOnPlane); }
    if cam_side < 0.0 { n = [-n[0], -n[1], -n[2]]; d = -d; }
    let refl = planar_reflection_matrix(n, d)?;
    let mirror_view = mat4_mul(cam_view, refl);
    let mirror_view_inv_t = mat4_transpose(mat4_mul(refl, cam_view_inv));
    let clip_plane_view = mat4_mul_vec4(mirror_view_inv_t, [n[0], n[1], n[2], d]);
    let oblique_proj = lengyel_oblique_projection_webgpu_z01(cam_proj, clip_plane_view)?;
    let mirror_view_proj = mat4_mul(oblique_proj, mirror_view);
    let reflected_camera_pos = reflect_point_across_plane(cam_pos, n, d)?;
    Ok(MirrorCameraMatrices {
        reflection_matrix: refl, mirror_view, oblique_proj, mirror_view_proj, reflected_camera_pos,
    })
}

/// Column-major mirror `view_projection` with WebGPU `[0, 1]` oblique near plane.
#[inline]
pub fn build_mirror_view_proj(
    cam_view: [[f32; 4]; 4], cam_proj: [[f32; 4]; 4], plane_normal: [f32; 3], plane_d: f32,
) -> Result<[[f32; 4]; 4], PlanarReflectionError> {
    Ok(build_mirror_camera_matrices(cam_view, cam_proj, plane_normal, plane_d)?.mirror_view_proj)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_view(eye: [f32; 3]) -> [[f32; 4]; 4] {
        [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [-eye[0], -eye[1], -eye[2], 1.0]]
    }

    fn test_proj_z01(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> [[f32; 4]; 4] {
        let f = 1.0 / (0.5 * fov_y_rad).tan();
        [
            [f / aspect, 0.0, 0.0, 0.0], [0.0, f, 0.0, 0.0],
            [0.0, 0.0, far / (near - far), -1.0], [0.0, 0.0, (far * near) / (near - far), 0.0],
        ]
    }

    #[test]
    fn beer_powder_is_monotonically_decaying_and_bounded() {
        for ct in [-1.0f32, -0.5, 0.0, 0.5, 1.0] {
            let mut prev = beer_powder_cpu(0.0, ct, 0.30);
            assert!((0.0..=1.0).contains(&prev));
            for i in 1..=200 {
                let cur = beer_powder_cpu(i as f32 * 0.05, ct, 0.30);
                assert!(cur <= prev + 1.0e-6 && (0.0..=1.0).contains(&cur));
                prev = cur;
            }
        }
        assert!(beer_powder_cpu(f32::NAN, 0.0, 0.30).is_finite());
    }

    #[test]
    fn dual_lobe_hg_positive_and_integrates_to_one() {
        let n = 4096;
        let mut integral = 0.0f64;
        for i in 0..n {
            let ct = -1.0 + 2.0 * (i as f32 + 0.5) / n as f32;
            let p = hg_dual_lobe_cpu(ct, 0.72, -0.30, 0.65);
            assert!(p > 0.0 && p.is_finite());
            integral += p as f64 * (2.0 / n as f64);
        }
        assert!((integral * 2.0 * core::f64::consts::PI - 1.0).abs() < 1.0e-3);
        let ms = clouds_multi_scatter_cpu(1.5, 0.8, 0.72, -0.30, 0.65, 0.30);
        assert!(ms > 0.0 && ms.is_finite());
    }

    #[test]
    fn clouds_tier_config_scales_via_resolution_scale() {
        for t in [CloudsHardwareTier::H0, CloudsHardwareTier::H1] {
            let c = clouds_tier_config(t);
            assert!(!c.enabled && c.bypass_to_2d && c.scaled_target_extent(1920, 1080).is_none());
        }
        let h2 = clouds_tier_config(CloudsHardwareTier::H2);
        assert_eq!(h2.resolution_scale, Some(ResolutionScale::Quarter));
        assert_eq!(h2.scaled_target_extent(1920, 1080), Some((480, 270)));
        for t in [CloudsHardwareTier::H3, CloudsHardwareTier::H4, CloudsHardwareTier::H5, CloudsHardwareTier::H6] {
            let c = clouds_tier_config(t);
            assert_eq!(c.resolution_scale, Some(ResolutionScale::Half));
            assert_eq!(c.scaled_target_extent(1920, 1080), Some((960, 540)));
        }
    }

    #[test]
    fn mirror_view_proj_maps_plane_to_zero_z_and_reflects_camera() {
        let v = test_view([2.0, 5.0, 3.0]);
        let p = test_proj_z01(60.0f32.to_radians(), 16.0 / 9.0, 0.1, 500.0);
        let mats = build_mirror_camera_matrices(v, p, [0.0, 1.0, 0.0], -2.0).unwrap();
        assert!((mats.reflected_camera_pos[0] - 2.0).abs() < 1.0e-5);
        assert!((mats.reflected_camera_pos[1] - (-1.0)).abs() < 1.0e-5);
        assert!((mats.reflected_camera_pos[2] - 3.0).abs() < 1.0e-5);
        let vp = build_mirror_view_proj(v, p, [0.0, 1.0, 0.0], -2.0).unwrap();
        assert_eq!(vp, mats.mirror_view_proj);
        for pt in [[0.0, 2.0, -10.0, 1.0], [5.0, 2.0, -25.0, 1.0], [-4.0, 2.0, -40.0, 1.0]] {
            let c = mat4_mul_vec4(vp, pt);
            assert!(c[3] > 0.0 && (c[2] / c[3]).abs() < 1.0e-5);
        }
        let above = mat4_mul_vec4(vp, [2.0, 6.0, -20.0, 1.0]);
        let below = mat4_mul_vec4(vp, [2.0, -1.0, -20.0, 1.0]);
        assert!(above[2] / above[3] > 0.0 && above[2] / above[3] <= 1.0);
        assert!(below[2] / below[3] < 0.0);
    }

    #[test]
    fn mirror_builder_tilted_plane_and_fail_closed() {
        let v = test_view([0.0, 5.0, 0.0]);
        let p = test_proj_z01(60.0f32.to_radians(), 1.0, 0.1, 200.0);
        let inv_s2 = core::f32::consts::FRAC_1_SQRT_2;
        let mats = build_mirror_camera_matrices(v, p, [inv_s2, inv_s2, 0.0], 0.0).unwrap();
        assert!((mats.reflected_camera_pos[0] + 5.0).abs() < 1.0e-4);
        assert!(mats.reflected_camera_pos[1].abs() < 1.0e-4);
        let c = mat4_mul_vec4(mats.mirror_view_proj, [3.0, -3.0, -20.0, 1.0]);
        assert!(c[3] > 0.0 && (c[2] / c[3]).abs() < 1.0e-4);
        assert_eq!(build_mirror_view_proj(v, p, [0.0; 3], 0.0), Err(PlanarReflectionError::DegeneratePlaneNormal));
        assert_eq!(build_mirror_view_proj(v, p, [0.0, f32::NAN, 0.0], 0.0), Err(PlanarReflectionError::NonFiniteInput));
        assert_eq!(build_mirror_view_proj(v, p, [0.0, 1.0, 0.0], -5.0), Err(PlanarReflectionError::CameraOnPlane));
        assert_eq!(build_mirror_view_proj([[0.0; 4]; 4], p, [0.0, 1.0, 0.0], 0.0), Err(PlanarReflectionError::SingularCameraMatrix));
    }

    #[test]
    fn lengyel_oblique_rejects_negative_denom_polarity_flip() {
        let p = test_proj_z01(60.0f32.to_radians(), 1.0, 0.1, 200.0);
        // With q_view = (0, 0, -far, 1), dot([0, 0, 1, 0], q_view) = -far < 0.
        assert_eq!(
            lengyel_oblique_projection_webgpu_z01(p, [0.0, 0.0, 1.0, 0.0]),
            Err(PlanarReflectionError::DegenerateClipPlane)
        );
        // Plane offset pushing far corner behind clip plane also yields denom < 0.
        assert_eq!(
            lengyel_oblique_projection_webgpu_z01(p, [0.0, 1.0, 0.0, -1000.0]),
            Err(PlanarReflectionError::DegenerateClipPlane)
        );
    }
}
