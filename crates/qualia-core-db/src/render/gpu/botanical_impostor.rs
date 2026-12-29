// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! CPU/GPU contracts and reference kernels for botanical optics (Loop-Blinn cutouts,
//! diameter-cohort `EI ~ r^4` wind sway) and octahedral impostor runtime shading.
//! Mirrors `etalon-render/src/shaders/botanical_optics.wgsl` and `octahedral_impostor.wgsl`.

use bytemuck::{Pod, Zeroable};

pub const AIR_DENSITY_KG_M3: f32 = 1.225;
pub const DEFAULT_WIND_DRAG_COEFF: f32 = 1.2;
pub const IMPOSTOR_HYSTERESIS_FRAC: f32 = 0.08;
pub const MIN_IMPOSTOR_HYSTERESIS_HALF_BAND_M: f32 = 0.5;
pub const IMPOSTOR_FLAG_HEMI_OCT: u32 = 1 << 0;
pub const IMPOSTOR_FLAG_ALPHA_CUTOUT: u32 = 1 << 1;
pub const IMPOSTOR_FLAG_PREV_IMPOSTOR: u32 = 1 << 2;
pub const IMPOSTOR_FLAG_TWOSIDED_NORMAL: u32 = 1 << 3;
const PI_F32: f32 = core::f32::consts::PI;

/// 96-byte GPU species optics uniform matching `BotanicalSpeciesParams` in WGSL.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct BotanicalSpeciesParamsGpu {
    pub leaf_optics: [f32; 4],
    pub wax_and_bark: [f32; 4],
    pub wax_tint_rough: [f32; 4],
    pub root_flare_params: [f32; 4],
    pub wind_biomechanics: [f32; 4],
    pub leaf_transmittance_and_peel: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<BotanicalSpeciesParamsGpu>() == 96);
const _: () = assert!(core::mem::align_of::<BotanicalSpeciesParamsGpu>() == 4);

impl Default for BotanicalSpeciesParamsGpu {
    fn default() -> Self {
        Self {
            leaf_optics: [0.85, 0.95, 0.35, 0.0],
            wax_and_bark: [0.42, 0.045, 0.65, 16.0],
            wax_tint_rough: [0.56, 0.67, 0.72, 0.38],
            root_flare_params: [1.2, 2.2, 5.0, 0.18],
            wind_biomechanics: [1.1e10, 0.08, DEFAULT_WIND_DRAG_COEFF, 1.0],
            leaf_transmittance_and_peel: [0.45, 0.58, 0.24, 12.0],
        }
    }
}

/// 80-byte GPU impostor uniform matching `OctahedralImpostorUniform` in WGSL.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct OctahedralImpostorUniformGpu {
    pub impostor_center_radius: [f32; 4],
    pub camera_pos_dist: [f32; 4],
    pub sun_dir_intensity: [f32; 4],
    pub lod_and_parallax: [f32; 4],
    pub atlas_params: [u32; 4],
}

const _: () = assert!(core::mem::size_of::<OctahedralImpostorUniformGpu>() == 80);
const _: () = assert!(core::mem::align_of::<OctahedralImpostorUniformGpu>() == 4);

impl Default for OctahedralImpostorUniformGpu {
    fn default() -> Self {
        Self {
            impostor_center_radius: [0.0, 0.0, 0.0, 1.0],
            camera_pos_dist: [0.0, 0.0, 100.0, 100.0],
            sun_dir_intensity: [0.0, 1.0, 0.0, 1.0],
            lod_and_parallax: [60.0, 4.8, 0.08, 1.0],
            atlas_params: [8, IMPOSTOR_FLAG_HEMI_OCT | IMPOSTOR_FLAG_ALPHA_CUTOUT, 0, 0],
        }
    }
}

/// Three neighboring octahedral atlas cells and normalized barycentric weights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OctahedralTriFrames {
    pub cells: [[u32; 2]; 3],
    pub weights: [f32; 3],
}

impl OctahedralTriFrames {
    #[inline]
    pub fn cell_uv_origin(self, index: usize, grid_dim: u32) -> [f32; 2] {
        let denom = grid_dim.max(1) as f32;
        let c = self.cells[index.min(2)];
        [c[0] as f32 / denom, c[1] as f32 / denom]
    }
}

#[inline]
fn safe_normalize3(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let len_sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if !len_sq.is_finite() || len_sq <= 1.0e-12 {
        return fallback;
    }
    let inv = len_sq.sqrt().recip();
    [v[0] * inv, v[1] * inv, v[2] * inv]
}

/// Stateless PCG-RXS-M-XS 32-bit hash matching WGSL `bot_pcg32` / `oct_pcg32`.
#[inline]
pub fn pcg32_botanical(input: u32) -> u32 {
    let state = input.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28).wrapping_add(4))) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

/// Register-packed 4x4 integer blue-noise threshold matching `octahedral_impostor.wgsl`.
#[inline]
pub fn blue_noise_4x4_threshold(px: u32, py: u32, frame_index: u32, instance_seed: u32) -> f32 {
    let x = (px.wrapping_add(pcg32_botanical(instance_seed) & 3)) & 3;
    let y = (py.wrapping_add(pcg32_botanical(instance_seed ^ 0x9E37_79B1) & 3)) & 3;
    let idx = y * 4 + x;
    let packed = if idx >= 8 { 0x5D7F_91B3u32 } else { 0x6E4C_A280u32 };
    let base_rank = (packed >> ((idx & 7) * 4)) & 15;
    let scramble = pcg32_botanical(frame_index ^ instance_seed.wrapping_mul(0x85EB_CA77)) & 15;
    ((base_rank ^ scramble) as f32 + 0.5) * 0.0625
}

/// Loop-Blinn quadratic Bezier implicit function `u*u - v` (`<= 0.0` is inside).
#[inline]
pub fn loop_blinn_bezier_implicit(u: f32, v: f32) -> f32 {
    u * u - v
}

/// Returns `true` when `(u, v)` lies inside or on the Loop-Blinn quadratic Bezier curve.
#[inline]
pub fn loop_blinn_bezier_inside(u: f32, v: f32) -> bool {
    u.is_finite() && v.is_finite() && loop_blinn_bezier_implicit(u, v) <= 0.0
}

/// Solid circular cross-section flexural rigidity `EI = E * pi * r^4 / 4` (N*m^2).
#[inline]
pub fn cohort_flexural_rigidity(radius_m: f32, youngs_modulus_pa: f32) -> f32 {
    if !radius_m.is_finite() || !youngs_modulus_pa.is_finite() || radius_m <= 0.0 || youngs_modulus_pa <= 0.0 {
        return 0.0;
    }
    let r2 = radius_m * radius_m;
    youngs_modulus_pa * (PI_F32 * r2 * r2 * 0.25)
}

/// Euler-Bernoulli cantilever tip sway amplitude (m) under uniform wind drag.
#[inline]
pub fn wind_sway_amplitude_with_drag_m(
    wind_speed_m_s: f32,
    radius_m: f32,
    length_m: f32,
    youngs_modulus_pa: f32,
    drag_coeff: f32,
) -> f32 {
    if !wind_speed_m_s.is_finite()
        || !radius_m.is_finite()
        || !length_m.is_finite()
        || !youngs_modulus_pa.is_finite()
        || !drag_coeff.is_finite()
        || length_m <= 0.0
        || drag_coeff <= 0.0
    {
        return 0.0;
    }
    let v = wind_speed_m_s.abs();
    let ei = cohort_flexural_rigidity(radius_m, youngs_modulus_pa);
    if v <= 0.0 || ei <= 1.0e-12 {
        return 0.0;
    }
    let q = AIR_DENSITY_KG_M3 * drag_coeff * radius_m * v * v;
    let l2 = length_m * length_m;
    let raw = (q * l2 * l2) / (8.0 * ei);
    if raw.is_finite() { raw.clamp(0.0, length_m) } else { length_m }
}

/// Convenience wrapper using `DEFAULT_WIND_DRAG_COEFF` (`1.2`).
#[inline]
pub fn wind_sway_amplitude_m(wind_speed_m_s: f32, radius_m: f32, length_m: f32, youngs_modulus_pa: f32) -> f32 {
    wind_sway_amplitude_with_drag_m(wind_speed_m_s, radius_m, length_m, youngs_modulus_pa, DEFAULT_WIND_DRAG_COEFF)
}

/// Hysteresis LOD switch with explicit half-deadband width (m). Returns `(is_impostor, blend)`.
#[inline]
pub fn impostor_hysteresis_lod_blend_with_band(
    dist_m: f32,
    switch_dist_m: f32,
    half_band_m: f32,
    prev_is_impostor: bool,
) -> (bool, f32) {
    if !switch_dist_m.is_finite() || switch_dist_m <= 0.0 || dist_m.is_nan() {
        return (false, 0.0);
    }
    if dist_m.is_infinite() {
        return if dist_m.is_sign_positive() { (true, 1.0) } else { (false, 0.0) };
    }
    let hb = if half_band_m.is_finite() {
        half_band_m.max(0.0)
    } else {
        (switch_dist_m * IMPOSTOR_HYSTERESIS_FRAC).max(MIN_IMPOSTOR_HYSTERESIS_HALF_BAND_M)
    };
    let exit_dist = (switch_dist_m - hb).max(0.0);
    let enter_dist = switch_dist_m + hb;
    let is_impostor = if prev_is_impostor { dist_m > exit_dist } else { dist_m >= enter_dist };
    let u = ((dist_m - exit_dist) / (enter_dist - exit_dist).max(1.0e-4)).clamp(0.0, 1.0);
    (is_impostor, u * u * (3.0 - 2.0 * u))
}

/// Hysteresis LOD switch using default symmetric deadband around `switch_dist_m`.
#[inline]
pub fn impostor_hysteresis_lod_blend(dist_m: f32, switch_dist_m: f32, prev_is_impostor: bool) -> (bool, f32) {
    let hb = if switch_dist_m.is_finite() && switch_dist_m > 0.0 {
        (switch_dist_m * IMPOSTOR_HYSTERESIS_FRAC).max(MIN_IMPOSTOR_HYSTERESIS_HALF_BAND_M)
    } else {
        0.0
    };
    impostor_hysteresis_lod_blend_with_band(dist_m, switch_dist_m, hb, prev_is_impostor)
}

/// Hemi-octahedral encoding (Y-up upper hemisphere -> `[0, 1]^2`), matches WGSL `oct_encode_hemi`.
#[inline]
pub fn encode_hemi_octahedron(dir: [f32; 3]) -> [f32; 2] {
    let d0 = safe_normalize3(dir, [0.0, 1.0, 0.0]);
    let dh = safe_normalize3([d0[0], d0[1].max(0.0), d0[2]], [0.0, 1.0, 0.0]);
    let l1 = (dh[0].abs() + dh[1] + dh[2].abs()).max(1.0e-6);
    let px = dh[0] / l1;
    let pz = dh[2] / l1;
    [((px + pz) * 0.5 + 0.5).clamp(0.0, 1.0), ((px - pz) * 0.5 + 0.5).clamp(0.0, 1.0)]
}

/// Hemi-octahedral decoding (`[0, 1]^2` -> Y-up unit vector), matches WGSL `oct_decode_hemi`.
#[inline]
pub fn decode_hemi_octahedron(uv: [f32; 2]) -> [f32; 3] {
    let sx = (if uv[0].is_finite() { uv[0].clamp(0.0, 1.0) } else { 0.5 }) * 2.0 - 1.0;
    let sy = (if uv[1].is_finite() { uv[1].clamp(0.0, 1.0) } else { 0.5 }) * 2.0 - 1.0;
    let px = (sx + sy) * 0.5;
    let pz = (sx - sy) * 0.5;
    let py = (1.0 - px.abs() - pz.abs()).max(0.0);
    safe_normalize3([px, py, pz], [0.0, 1.0, 0.0])
}

/// Selects 3 hemi-octahedral atlas frames and barycentric weights summing to `1.0`.
#[inline]
pub fn select_oct_atlas_tri_frames(dir: [f32; 3], grid_dim: u32) -> OctahedralTriFrames {
    if grid_dim <= 1 {
        return OctahedralTriFrames { cells: [[0, 0], [0, 0], [0, 0]], weights: [1.0, 0.0, 0.0] };
    }
    let g_max = grid_dim - 1;
    let uv = encode_hemi_octahedron(dir);
    let gx = (uv[0] * g_max as f32).clamp(0.0, g_max as f32);
    let gy = (uv[1] * g_max as f32).clamp(0.0, g_max as f32);
    let x0 = (gx.floor() as u32).min(g_max - 1);
    let y0 = (gy.floor() as u32).min(g_max - 1);
    let fx = (gx - x0 as f32).clamp(0.0, 1.0);
    let fy = (gy - y0 as f32).clamp(0.0, 1.0);
    if fx >= fy {
        OctahedralTriFrames {
            cells: [[x0, y0], [x0 + 1, y0], [x0 + 1, y0 + 1]],
            weights: [1.0 - fx, fx - fy, fy],
        }
    } else {
        OctahedralTriFrames {
            cells: [[x0, y0], [x0, y0 + 1], [x0 + 1, y0 + 1]],
            weights: [1.0 - fy, fy - fx, fx],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_struct_sizes_and_defaults() {
        assert_eq!(core::mem::size_of::<BotanicalSpeciesParamsGpu>(), 96);
        assert_eq!(core::mem::size_of::<OctahedralImpostorUniformGpu>(), 80);
        assert_eq!(bytemuck::bytes_of(&BotanicalSpeciesParamsGpu::default()).len(), 96);
        assert_eq!(bytemuck::bytes_of(&OctahedralImpostorUniformGpu::default()).len(), 80);
    }

    #[test]
    fn rigidity_scales_with_radius_fourth_power() {
        let e = 1.1e10_f32;
        let ratio = cohort_flexural_rigidity(0.10, e) / cohort_flexural_rigidity(0.05, e);
        assert!((ratio - 16.0).abs() < 1.0e-4, "expected 16x EI, got {ratio}");
        assert_eq!(cohort_flexural_rigidity(0.0, e), 0.0);
        assert_eq!(cohort_flexural_rigidity(-0.1, e), 0.0);
        assert_eq!(cohort_flexural_rigidity(f32::NAN, e), 0.0);
        assert_eq!(cohort_flexural_rigidity(0.1, 0.0), 0.0);
    }

    #[test]
    fn wind_sway_amplitude_physical_scaling_and_guards() {
        let e = 1.1e10_f32;
        let trunk = wind_sway_amplitude_m(10.0, 0.25, 8.0, e);
        let branch = wind_sway_amplitude_m(10.0, 0.03, 2.5, e);
        let twig = wind_sway_amplitude_m(10.0, 0.003, 0.6, e);
        assert!(trunk > 0.0 && trunk < branch && branch < twig && twig <= 0.6);
        assert!((wind_sway_amplitude_m(20.0, 0.25, 8.0, e) / trunk - 4.0).abs() < 1.0e-3);
        assert_eq!(wind_sway_amplitude_m(0.0, 0.1, 2.0, e), 0.0);
        assert_eq!(wind_sway_amplitude_m(10.0, 0.0, 2.0, e), 0.0);
        assert_eq!(wind_sway_amplitude_m(f32::NAN, 0.1, 2.0, e), 0.0);
    }

    #[test]
    fn loop_blinn_implicit_curve_accuracy() {
        assert!(loop_blinn_bezier_inside(0.0, 0.0));
        assert!(loop_blinn_bezier_inside(0.5, 0.25));
        assert!(loop_blinn_bezier_inside(0.5, 0.5));
        assert!(loop_blinn_bezier_inside(-0.5, 0.5));
        assert!(loop_blinn_bezier_inside(1.0, 1.0));
        assert!(!loop_blinn_bezier_inside(0.5, 0.24));
        assert!(!loop_blinn_bezier_inside(1.0, 0.5));
        assert!(!loop_blinn_bezier_inside(f32::NAN, 0.5));
        assert!(!loop_blinn_bezier_inside(0.5, f32::INFINITY));
        assert!(loop_blinn_bezier_implicit(0.5, 0.25).abs() < 1.0e-7);
    }

    #[test]
    fn hemi_octahedron_round_trip_within_1e4() {
        for s in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]] {
            let dec = decode_hemi_octahedron(encode_hemi_octahedron(s));
            let err = ((dec[0] - s[0]).powi(2) + (dec[1] - s[1]).powi(2) + (dec[2] - s[2]).powi(2)).sqrt();
            assert!(err < 1.0e-4, "cardinal err {err} for {s:?}");
        }
        let golden = PI_F32 * (3.0 - 5.0_f32.sqrt());
        for i in 0..256usize {
            let y = (i as f32 + 0.5) / 256.0;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let theta = golden * i as f32;
            let dir = [r * theta.cos(), y, r * theta.sin()];
            let uv = encode_hemi_octahedron(dir);
            assert!((0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]));
            let dec = decode_hemi_octahedron(uv);
            let err = ((dec[0] - dir[0]).powi(2) + (dec[1] - dir[1]).powi(2) + (dec[2] - dir[2]).powi(2)).sqrt();
            assert!(err < 1.0e-4, "round-trip err {err} for {dir:?}");
        }
        assert!((decode_hemi_octahedron(encode_hemi_octahedron([0.0, 0.0, 0.0]))[1] - 1.0).abs() < 1.0e-6);
        assert!((decode_hemi_octahedron([f32::NAN, f32::NAN])[1] - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn oct_tri_frames_barycentric_weights_sum_to_one() {
        for grid_dim in [2u32, 4, 8, 12, 16] {
            for ix in 0..9 {
                for iz in 0..9 {
                    let tri = select_oct_atlas_tri_frames([(ix as f32 - 4.0) * 0.35, 0.65, (iz as f32 - 4.0) * 0.35], grid_dim);
                    let sum = tri.weights[0] + tri.weights[1] + tri.weights[2];
                    assert!((sum - 1.0).abs() < 1.0e-5, "sum={sum} grid={grid_dim}");
                    for i in 0..3 {
                        assert!(tri.weights[i] >= -1.0e-6 && tri.weights[i] <= 1.0 + 1.0e-6);
                        assert!(tri.cells[i][0] < grid_dim && tri.cells[i][1] < grid_dim);
                    }
                }
            }
        }
        assert_eq!(select_oct_atlas_tri_frames([0.2, 0.9, -0.3], 1).weights, [1.0, 0.0, 0.0]);
    }

    #[test]
    fn impostor_hysteresis_deadband_prevents_popping() {
        let sw = 50.0_f32;
        assert_eq!(impostor_hysteresis_lod_blend(40.0, sw, false), (false, 0.0));
        assert_eq!(impostor_hysteresis_lod_blend(40.0, sw, true), (false, 0.0));
        assert_eq!(impostor_hysteresis_lod_blend(60.0, sw, false), (true, 1.0));
        assert_eq!(impostor_hysteresis_lod_blend(60.0, sw, true), (true, 1.0));
        let (st_mesh, w_mesh) = impostor_hysteresis_lod_blend(50.0, sw, false);
        let (st_imp, w_imp) = impostor_hysteresis_lod_blend(50.0, sw, true);
        assert!(!st_mesh && st_imp);
        assert!((w_mesh - 0.5).abs() < 1.0e-5 && (w_imp - 0.5).abs() < 1.0e-5);
        assert_eq!(impostor_hysteresis_lod_blend(f32::NAN, sw, true), (false, 0.0));
        assert_eq!(impostor_hysteresis_lod_blend(10.0, 0.0, true), (false, 0.0));
    }

    #[test]
    fn blue_noise_4x4_is_bijective_and_bounded() {
        let mut seen = [false; 16];
        for y in 0..4u32 {
            for x in 0..4u32 {
                let t = blue_noise_4x4_threshold(x, y, 7, 42);
                assert!(t > 0.0 && t < 1.0);
                let rank = (t * 16.0 - 0.5).round() as usize;
                assert!(rank < 16 && !seen[rank]);
                seen[rank] = true;
            }
        }
    }
}
