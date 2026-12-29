// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! CPU mirrors and math contracts for Tier-3 VRS/VRRT, foveated rendering,
//! asymmetric stereo projection, 6-DoF asynchronous frame warp (ATW/PTW),
//! and fulldome / equirectangular / plenoptic quilt projections.
//! Paired with `etalon-render/src/shaders/xr_vrs_projections.wgsl`.

const PI: f32 = 3.141_592_7;
const TAU: f32 = 6.283_185_5;
const INV_PI: f32 = 0.318_309_87;
const INV_TAU: f32 = 0.159_154_94;
const DEG_TO_RAD: f32 = 0.017_453_292;
const EPS: f32 = 1.0e-6;
const NORM_EPS: f32 = 1.0e-10;
const FOVEA_REF_RADIUS: f32 = 0.5;
const FOVEA_MAX_STRENGTH: f32 = 8.0;

#[inline]
fn safe_atan2(y: f32, x: f32) -> f32 {
    if x.abs() < 1.0e-7 && y.abs() < 1.0e-7 { 0.0 } else { y.atan2(x) }
}

#[inline]
fn safe_normalize3(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let m2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if !m2.is_finite() || m2 <= NORM_EPS || m2 >= 1.0e20 {
        return fallback;
    }
    let inv = 1.0 / m2.sqrt();
    [v[0] * inv, v[1] * inv, v[2] * inv]
}

#[inline]
fn mul_mat4_vec4(m: &[[f32; 4]; 4], v: [f32; 4]) -> [f32; 4] {
    [
        m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2] + m[3][0] * v[3],
        m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2] + m[3][1] * v[3],
        m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2] + m[3][2] * v[3],
        m[0][3] * v[0] + m[1][3] * v[1] + m[2][3] * v[2] + m[3][3] * v[3],
    ]
}

#[inline]
fn mul_mat4(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    [mul_mat4_vec4(a, b[0]), mul_mat4_vec4(a, b[1]), mul_mat4_vec4(a, b[2]), mul_mat4_vec4(a, b[3])]
}

#[inline]
fn mat4_identity() -> [[f32; 4]; 4] {
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

fn invert_rigid_transform(m: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let (tx, ty, tz) = (m[3][0], m[3][1], m[3][2]);
    let (r00, r01, r02) = (m[0][0], m[0][1], m[0][2]);
    let (r10, r11, r12) = (m[1][0], m[1][1], m[1][2]);
    let (r20, r21, r22) = (m[2][0], m[2][1], m[2][2]);
    [
        [r00, r10, r20, 0.0],
        [r01, r11, r21, 0.0],
        [r02, r12, r22, 0.0],
        [
            -(r00 * tx + r01 * ty + r02 * tz),
            -(r10 * tx + r11 * ty + r12 * tz),
            -(r20 * tx + r21 * ty + r22 * tz),
            1.0,
        ],
    ]
}

fn invert_perspective_proj(p: &[[f32; 4]; 4]) -> Result<[[f32; 4]; 4], &'static str> {
    let (a, b, c, d, e, f, g) = (p[0][0], p[1][1], p[2][0], p[2][1], p[2][2], p[3][2], p[3][0]);
    if a.abs() <= EPS || b.abs() <= EPS || f.abs() <= EPS {
        return Err("degenerate projection matrix cannot be inverted");
    }
    Ok([
        [1.0 / a, 0.0, 0.0, 0.0],
        [0.0, 1.0 / b, 0.0, 0.0],
        [-g / (a * f), 0.0, 0.0, 1.0 / f],
        [(c - (g * e) / f) / a, d / b, -1.0, e / f],
    ])
}

/// Variable-rate shading tile granularity matching `XVP_RATE_*` in WGSL.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum ShadingRate { #[default] R1x1 = 0, R1x2 = 1, R2x2 = 2, R4x4 = 3 }

impl ShadingRate {
    pub const fn as_u32(self) -> u32 { self as u32 }
    pub const fn from_u32(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::R1x1), 1 => Some(Self::R1x2),
            2 => Some(Self::R2x2), 3 => Some(Self::R4x4),
            _ => None,
        }
    }
}

/// Threshold parameters for VRS/VRRT shading-rate tier selection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VrsTileParams {
    pub fovea_deg: f32,
    pub mid_deg: f32,
    pub far_deg: f32,
    pub edge_contrast: f32,
    pub med_contrast: f32,
    pub low_contrast: f32,
    pub fast_motion_px: f32,
    pub very_fast_motion_px: f32,
    pub tier_max: ShadingRate,
}

impl Default for VrsTileParams {
    fn default() -> Self {
        Self {
            fovea_deg: 10.0, mid_deg: 22.0, far_deg: 38.0,
            edge_contrast: 0.12, med_contrast: 0.05, low_contrast: 0.025,
            fast_motion_px: 8.0, very_fast_motion_px: 20.0, tier_max: ShadingRate::R4x4,
        }
    }
}

/// CPU mirror of `vrs_select_tile_rate_params`. Preserves `R1x1` on fovea, edges, and NaN.
pub fn select_vrs_tile_rate(
    luma_contrast: f32, motion_px: f32, gaze_eccentricity_deg: f32, params: &VrsTileParams,
) -> ShadingRate {
    let cap = params.tier_max.as_u32().min(3);
    if cap == 0
        || !(gaze_eccentricity_deg > params.fovea_deg)
        || !(luma_contrast < params.edge_contrast)
        || !motion_px.is_finite()
        || !(motion_px >= 0.0)
    {
        return ShadingRate::R1x1;
    }
    let fast_m = motion_px >= params.fast_motion_px;
    let vfast_m = motion_px >= params.very_fast_motion_px;
    let rate = if gaze_eccentricity_deg > params.far_deg {
        if luma_contrast < params.low_contrast || vfast_m { 3 }
        else if luma_contrast < params.med_contrast || fast_m { 2 } else { 1 }
    } else if gaze_eccentricity_deg > params.mid_deg {
        if luma_contrast < params.low_contrast && fast_m { 3 }
        else if luma_contrast < params.med_contrast || fast_m { 2 } else { 1 }
    } else if luma_contrast < params.low_contrast && vfast_m { 2 }
    else if luma_contrast < params.med_contrast || fast_m { 1 } else { 0 };
    ShadingRate::from_u32(rate.min(cap)).unwrap_or(ShadingRate::R1x1)
}

/// Stereo eye identifier for asymmetric off-axis projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StereoEye { Left, Right }

/// Column-major WebGPU `[0, 1]` Z projection matrix paired with horizontal IPD eye offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoProjection { pub matrix: [[f32; 4]; 4], pub eye_offset_x_m: f32 }

/// Builds an asymmetric WebGPU `[0, 1]` clip-space Z stereo projection matrix with IPD offset.
/// `fov_tan_l_r_t_b` is `[left_tan, right_tan, top_tan, bottom_tan]` (OpenXR signed tangents).
///
/// Head-space projection: `-eye_offset_x_m` is baked into `matrix[3][0]`, so callers
/// must NOT also subtract `eye_offset_x_m` in the view matrix.
pub fn build_asymmetric_stereo_proj(
    ipd_m: f32, eye: StereoEye, fov_tan_l_r_t_b: [f32; 4], near_m: f32, far_m: f32,
) -> Result<StereoProjection, &'static str> {
    let [left_tan, right_tan, top_tan, bottom_tan] = fov_tan_l_r_t_b;
    if !ipd_m.is_finite() || ipd_m < 0.0 {
        return Err("ipd_m must be finite and >= 0");
    }
    if !near_m.is_finite() || !far_m.is_finite() || near_m <= 0.0 || far_m <= near_m {
        return Err("invalid clip planes: require 0 < near_m < far_m");
    }
    if !fov_tan_l_r_t_b.iter().all(|v| v.is_finite())
        || right_tan <= left_tan || top_tan <= bottom_tan
    {
        return Err("invalid frustum tangents: require left < right and bottom < top");
    }
    let (rl, tb) = (right_tan - left_tan, top_tan - bottom_tan);
    let eye_offset_x_m = match eye { StereoEye::Left => -0.5 * ipd_m, StereoEye::Right => 0.5 * ipd_m };
    let matrix = [
        [2.0 / rl, 0.0, 0.0, 0.0],
        [0.0, 2.0 / tb, 0.0, 0.0],
        [(right_tan + left_tan) / rl, (top_tan + bottom_tan) / tb, -far_m / (far_m - near_m), -1.0],
        [-(2.0 / rl) * eye_offset_x_m, 0.0, -(far_m * near_m) / (far_m - near_m), 0.0],
    ];
    Ok(StereoProjection { matrix, eye_offset_x_m })
}

/// Radial foveation warp configuration matching `foveated_uv_remap`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoveationConfig { pub gaze_uv: [f32; 2], pub strength: f32 }

impl Default for FoveationConfig {
    fn default() -> Self { Self { gaze_uv: [0.5, 0.5], strength: 1.5 } }
}

/// CPU mirror of `foveated_uv_remap` (screen UV -> warped render UV).
pub fn foveated_uv_remap(uv: [f32; 2], cfg: &FoveationConfig) -> [f32; 2] {
    let k = cfg.strength.clamp(0.0, FOVEA_MAX_STRENGTH);
    let (dx, dy) = (uv[0] - cfg.gaze_uv[0], uv[1] - cfg.gaze_uv[1]);
    let r = (dx * dx + dy * dy).max(0.0).sqrt();
    if r <= EPS || k <= EPS { return uv; }
    let s = r / FOVEA_REF_RADIUS;
    let wr = if s <= 1.0 {
        FOVEA_REF_RADIUS * (((1.0 + k) * s) / (1.0 + k * s).max(1.0))
    } else {
        FOVEA_REF_RADIUS + (r - FOVEA_REF_RADIUS) / (1.0 + k).max(1.0)
    };
    let scale = wr / r.max(EPS);
    [cfg.gaze_uv[0] + dx * scale, cfg.gaze_uv[1] + dy * scale]
}

/// CPU mirror of `foveated_inv_uv_remap` (warped render UV -> screen UV).
pub fn foveated_inv_uv_remap(warped_uv: [f32; 2], cfg: &FoveationConfig) -> [f32; 2] {
    let k = cfg.strength.clamp(0.0, FOVEA_MAX_STRENGTH);
    let (dx, dy) = (warped_uv[0] - cfg.gaze_uv[0], warped_uv[1] - cfg.gaze_uv[1]);
    let wr = (dx * dx + dy * dy).max(0.0).sqrt();
    if wr <= EPS || k <= EPS { return warped_uv; }
    let t = wr / FOVEA_REF_RADIUS;
    let r = if t <= 1.0 {
        FOVEA_REF_RADIUS * (t / (1.0 + k * (1.0 - t)).max(1.0))
    } else {
        FOVEA_REF_RADIUS + (wr - FOVEA_REF_RADIUS) * (1.0 + k)
    };
    let scale = r / wr.max(EPS);
    [cfg.gaze_uv[0] + dx * scale, cfg.gaze_uv[1] + dy * scale]
}

/// Evaluates round-trip Euclidean UV error for `foveated_uv_remap` / `foveated_inv_uv_remap`.
pub fn foveated_remap_roundtrip_check(uv: [f32; 2], cfg: &FoveationConfig) -> f32 {
    let back = foveated_inv_uv_remap(foveated_uv_remap(uv, cfg), cfg);
    ((back[0] - uv[0]).powi(2) + (back[1] - uv[1]).powi(2)).sqrt()
}

/// Plenoptic quilt light-field atlas layout descriptor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuiltLayout { pub cols: u32, pub rows: u32, pub total_views: u32, pub fov_deg: f32 }

impl QuiltLayout {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.cols == 0 || self.rows == 0 || self.total_views == 0 {
            return Err("quilt cols, rows, and total_views must be > 0");
        }
        if self.total_views > self.cols.saturating_mul(self.rows) {
            return Err("quilt total_views exceeds cols * rows capacity");
        }
        if !self.fov_deg.is_finite() || self.fov_deg <= 0.0 || self.fov_deg >= 162.0 {
            return Err("quilt fov_deg must be finite and in (0, 162)");
        }
        Ok(())
    }

    /// CPU mirror of `proj_quilt_tile_uv`.
    pub fn tile_uv(&self, local_uv: [f32; 2], view_index: u32) -> [f32; 2] {
        let (c, r) = (self.cols.max(1), self.rows.max(1));
        let idx = view_index.min(c * r - 1);
        [
            ((idx % c) as f32 + local_uv[0].clamp(0.0, 1.0)) / c as f32,
            ((idx / c) as f32 + local_uv[1].clamp(0.0, 1.0)) / r as f32,
        ]
    }

    /// Returns `(camera_offset_x_m, frustum_shift_x)` for `view_index`.
    pub fn quilt_view_camera_offset(
        &self, view_index: u32, focal_distance: f32,
    ) -> Result<[f32; 2], &'static str> {
        self.validate()?;
        if !focal_distance.is_finite() || focal_distance <= EPS {
            return Err("focal_distance must be finite and > 0");
        }
        if view_index >= self.total_views {
            return Err("view_index out of bounds for quilt layout");
        }
        if self.total_views <= 1 { return Ok([0.0, 0.0]); }
        let u_sym = (view_index as f32 / (self.total_views - 1) as f32) * 2.0 - 1.0;
        let half_cone = (self.fov_deg * DEG_TO_RAD).clamp(0.0, PI * 0.9) * 0.5;
        let cam_offset_x = focal_distance * (u_sym * half_cone).tan();
        Ok([cam_offset_x, -cam_offset_x / focal_distance])
    }
}

/// CPU mirror of `proj_equirect_to_dir` and `proj_dir_to_equirect`, returning `(dir, uv_back, err)`.
pub fn equirect_dir_roundtrip(uv: [f32; 2]) -> ([f32; 3], [f32; 2], f32) {
    let lon = (uv[0].clamp(0.0, 1.0) - 0.5) * TAU;
    let lat = (0.5 - uv[1].clamp(0.0, 1.0)) * PI;
    let cl = lat.cos();
    let dir = safe_normalize3([cl * lon.sin(), lat.sin(), cl * lon.cos()], [0.0, 0.0, 1.0]);
    let lon2 = safe_atan2(dir[0], dir[2]);
    let lat2 = dir[1].clamp(-1.0, 1.0).asin();
    let back = [(lon2 * INV_TAU + 0.5).clamp(0.0, 1.0), (0.5 - lat2 * INV_PI).clamp(0.0, 1.0)];
    let err = ((back[0] - uv[0]).powi(2) + (back[1] - uv[1]).powi(2)).sqrt();
    (dir, back, err)
}

/// CPU mirror of `proj_fulldome_to_dir` and `proj_dir_to_fulldome`, returning `(dir, uv_back, err)`.
pub fn fulldome_dir_roundtrip(uv: [f32; 2], fov_deg: f32) -> ([f32; 3], [f32; 2], f32) {
    let half_fov = (fov_deg * DEG_TO_RAD).clamp(0.01, TAU) * 0.5;
    let (px, py) = ((uv[0] - 0.5) * 2.0, (uv[1] - 0.5) * 2.0);
    let r = (px * px + py * py).max(0.0).sqrt();
    let dir = if r <= EPS {
        [0.0, 1.0, 0.0]
    } else {
        let theta = r.min(1.0) * half_fov;
        let (inv_r, st) = (1.0 / r.max(EPS), theta.sin());
        safe_normalize3([px * inv_r * st, theta.cos(), py * inv_r * st], [0.0, 1.0, 0.0])
    };
    let xz = (dir[0] * dir[0] + dir[2] * dir[2]).max(0.0).sqrt();
    let theta2 = safe_atan2(xz, dir[1].clamp(-1.0, 1.0));
    let back = if xz <= EPS {
        if dir[1] < 0.0 {
            [0.5 + 0.5 * (theta2 / half_fov.max(EPS)).min(1.0), 0.5]
        } else {
            [0.5, 0.5]
        }
    } else {
        let s = (theta2 / half_fov.max(EPS)) / xz.max(EPS);
        [dir[0] * s * 0.5 + 0.5, dir[2] * s * 0.5 + 0.5]
    };
    let err = ((back[0] - uv[0]).powi(2) + (back[1] - uv[1]).powi(2)).sqrt();
    (dir, back, err)
}

/// CPU mirror of `asw_reproject_6dof_uv`. Returns `(reproj_uv, in_bounds)`.
pub fn asw_reproject_6dof_check(
    uv: [f32; 2], linear_depth: f32, proj_render: &[[f32; 4]; 4], proj_display: &[[f32; 4]; 4],
    pose_render: &[[f32; 4]; 4], pose_display: &[[f32; 4]; 4],
) -> Result<([f32; 2], bool), &'static str> {
    if !linear_depth.is_finite() || linear_depth <= 0.0 {
        return Err("linear_depth must be finite and > 0");
    }
    let inv_proj_r = invert_perspective_proj(proj_render)?;
    let r2d = mul_mat4(&invert_rigid_transform(pose_display), pose_render);
    let (ndc_x, ndc_y) = (uv[0] * 2.0 - 1.0, 1.0 - uv[1] * 2.0);
    let near_h = mul_mat4_vec4(&inv_proj_r, [ndc_x, ndc_y, 0.0, 1.0]);
    let far_h = mul_mat4_vec4(&inv_proj_r, [ndc_x, ndc_y, 1.0, 1.0]);
    if near_h[3].abs() <= EPS || far_h[3].abs() <= EPS { return Ok((uv, false)); }
    let p_near = [near_h[0] / near_h[3], near_h[1] / near_h[3], near_h[2] / near_h[3]];
    let p_far = [far_h[0] / far_h[3], far_h[1] / far_h[3], far_h[2] / far_h[3]];
    let dz = p_far[2] - p_near[2];
    if dz.abs() <= EPS { return Ok((uv, false)); }
    let t = (-linear_depth.max(1.0e-4) - p_near[2]) / dz;
    let pos_r = [
        p_near[0] + (p_far[0] - p_near[0]) * t,
        p_near[1] + (p_far[1] - p_near[1]) * t,
        p_near[2] + dz * t,
        1.0,
    ];
    let pos_d = mul_mat4_vec4(&r2d, pos_r);
    let clip_d = mul_mat4_vec4(proj_display, [pos_d[0], pos_d[1], pos_d[2], 1.0]);
    if clip_d[3] <= EPS { return Ok((uv, false)); }
    let out = [(clip_d[0] / clip_d[3]) * 0.5 + 0.5, 0.5 - (clip_d[1] / clip_d[3]) * 0.5];
    let valid = out[0] >= 0.0 && out[0] <= 1.0 && out[1] >= 0.0 && out[1] <= 1.0;
    Ok((out, valid))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vrs_preserves_1x1_in_fovea_and_high_contrast_edges() {
        let p = VrsTileParams::default();
        assert_eq!(select_vrs_tile_rate(0.0, 25.0, 5.0, &p), ShadingRate::R1x1);
        assert_eq!(select_vrs_tile_rate(0.25, 30.0, 50.0, &p), ShadingRate::R1x1);
        assert_eq!(select_vrs_tile_rate(f32::NAN, 10.0, 40.0, &p), ShadingRate::R1x1);
        assert_eq!(select_vrs_tile_rate(0.01, f32::NAN, 40.0, &p), ShadingRate::R1x1);
        assert_eq!(select_vrs_tile_rate(0.01, 10.0, f32::NAN, &p), ShadingRate::R1x1);
        assert_eq!(select_vrs_tile_rate(0.03, 0.0, 16.0, &p), ShadingRate::R1x2);
        assert_eq!(select_vrs_tile_rate(0.03, 0.0, 30.0, &p), ShadingRate::R2x2);
        assert_eq!(select_vrs_tile_rate(0.01, 0.0, 45.0, &p), ShadingRate::R4x4);
        assert_eq!(select_vrs_tile_rate(0.01, 30.0, 45.0, &VrsTileParams { tier_max: ShadingRate::R2x2, ..p }), ShadingRate::R2x2);
    }

    #[test]
    fn foveated_remap_roundtrip_and_center_preservation() {
        let cfg = FoveationConfig { gaze_uv: [0.5, 0.5], strength: 2.0 };
        assert_eq!(foveated_uv_remap([0.5, 0.5], &cfg), [0.5, 0.5]);
        for uv in [[0.52, 0.48], [0.25, 0.75], [0.05, 0.95], [0.5, 0.0]] {
            assert!(foveated_remap_roundtrip_check(uv, &cfg) < 1.0e-5, "uv={uv:?}");
        }
        assert_eq!(foveated_uv_remap([0.8, 0.2], &FoveationConfig { gaze_uv: [0.3, 0.7], strength: 0.0 }), [0.8, 0.2]);
    }

    #[test]
    fn equirectangular_and_fulldome_roundtrip_under_1e5() {
        for uv in [[0.15, 0.2], [0.5, 0.5], [0.83, 0.72], [0.37, 0.91]] {
            let (d, _, err) = equirect_dir_roundtrip(uv);
            assert!(((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() - 1.0).abs() < 1.0e-5 && err < 1.0e-5);
        }
        for fov in [180.0f32, 210.0f32] {
            for uv in [[0.5, 0.5], [0.501, 0.5], [0.75, 0.35], [0.2, 0.75]] {
                let (d, _, err) = fulldome_dir_roundtrip(uv, fov);
                assert!(((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() - 1.0).abs() < 1.0e-5 && err < 1.0e-5);
            }
        }
    }

    #[test]
    fn asymmetric_stereo_ipd_symmetry_and_validation() {
        let l = build_asymmetric_stereo_proj(0.064, StereoEye::Left, [-1.0, 0.85, 0.9, -0.9], 0.1, 100.0).unwrap();
        let r = build_asymmetric_stereo_proj(0.064, StereoEye::Right, [-0.85, 1.0, 0.9, -0.9], 0.1, 100.0).unwrap();
        assert!((l.eye_offset_x_m + r.eye_offset_x_m).abs() < 1.0e-6 && l.eye_offset_x_m < 0.0 && r.eye_offset_x_m > 0.0);
        assert!((l.matrix[3][0] + r.matrix[3][0]).abs() < 1.0e-6 && (l.matrix[2][0] + r.matrix[2][0]).abs() < 1.0e-6);
        let z_near = mul_mat4_vec4(&l.matrix, [l.eye_offset_x_m, 0.0, -0.1, 1.0]);
        let z_far = mul_mat4_vec4(&l.matrix, [l.eye_offset_x_m, 0.0, -100.0, 1.0]);
        assert!((z_near[2] / z_near[3]).abs() < 1.0e-5 && (z_far[2] / z_far[3] - 1.0).abs() < 1.0e-5);
        assert!(build_asymmetric_stereo_proj(-0.01, StereoEye::Left, [-1.0, 1.0, 1.0, -1.0], 0.1, 10.0).is_err());
        assert!(build_asymmetric_stereo_proj(0.064, StereoEye::Left, [-1.0, 1.0, 1.0, -1.0], 10.0, 1.0).is_err());
    }

    #[test]
    fn quilt_view_offsets_and_bounds() {
        let q = QuiltLayout { cols: 8, rows: 6, total_views: 48, fov_deg: 40.0 };
        q.validate().unwrap();
        let (first, last) = (q.quilt_view_camera_offset(0, 2.0).unwrap(), q.quilt_view_camera_offset(47, 2.0).unwrap());
        assert!((first[0] + last[0]).abs() < 1.0e-5 && (first[1] + last[1]).abs() < 1.0e-5);
        let mid = QuiltLayout { cols: 5, rows: 9, total_views: 45, fov_deg: 40.0 }.quilt_view_camera_offset(22, 2.0).unwrap();
        assert!(mid[0].abs() < 1.0e-6 && mid[1].abs() < 1.0e-6);
        assert_eq!(q.tile_uv([0.5, 0.5], 0), [0.5 / 8.0, 0.5 / 6.0]);
        assert!(q.quilt_view_camera_offset(48, 2.0).is_err());
    }

    #[test]
    fn asw_reproject_6dof_identity_and_translation_parallax() {
        let proj = build_asymmetric_stereo_proj(0.064, StereoEye::Left, [-1.0, 0.85, 0.9, -0.9], 0.1, 200.0).unwrap().matrix;
        let pose = mat4_identity();
        let (out, ok) = asw_reproject_6dof_check([0.32, 0.68], 5.0, &proj, &proj, &pose, &pose).unwrap();
        assert!(ok && (out[0] - 0.32).abs() < 1.0e-5 && (out[1] - 0.68).abs() < 1.0e-5);
        let mut shifted = mat4_identity();
        shifted[3][0] = 0.25;
        let (p_out, p_ok) = asw_reproject_6dof_check([0.5, 0.5], 5.0, &proj, &proj, &pose, &shifted).unwrap();
        assert!(p_ok && p_out[0] < 0.5);
        assert!(asw_reproject_6dof_check([0.5, 0.5], 0.0, &proj, &proj, &pose, &pose).is_err());
    }
}
