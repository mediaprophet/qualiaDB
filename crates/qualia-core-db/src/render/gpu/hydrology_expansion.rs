// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Hydrology expansion GPU ABI types and CPU reference kernels.
//! Mirrors `hydrology_fft_surf.wgsl` and `camera_waterline_meniscus.wgsl`.

use bytemuck::{Pod, Zeroable};

pub const HYDRO_PI: f32 = core::f32::consts::PI;
pub const HYDRO_G_M_S2: f32 = 9.80665;
pub const HYDRO_POW_EPS: f32 = 1.0e-6;
pub const HYDRO_DIV_EPS: f32 = 1.0e-6;

pub const CAUSTIC_IOR_R: f32 = 1.331;
pub const CAUSTIC_IOR_G: f32 = 1.334;
pub const CAUSTIC_IOR_B: f32 = 1.340;
pub const CAUSTIC_LAMBDA_NM: [f32; 3] = [650.0, 532.0, 450.0];

pub const DEFAULT_SWASH_SOAK_TAU_S: f32 = 0.25;

pub const MENISCUS_FLAG_ENABLED: u32 = 1 << 0;
pub const MENISCUS_FLAG_SNELL_WINDOW: u32 = 1 << 1;
pub const MENISCUS_FLAG_LENS_DROPLETS: u32 = 1 << 2;

/// Single FFT cascade wavelength band descriptor.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct OceanCascadeBand {
    pub patch_size_m: f32,
    pub min_wavelength_m: f32,
    pub max_wavelength_m: f32,
    pub wind_speed_m_s: f32,
    pub fetch_m: f32,
    pub water_depth_m: f32,
    pub amplitude_scale: f32,
    pub choppiness: f32,
}

/// 3-cascade ocean FFT parameters: `[swell, mid_chop, capillary_ripples]`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct OceanCascadeParams {
    pub wind_dir: [f32; 2],
    pub time_s: f32,
    pub cascade_count: u32,
    pub bands: [OceanCascadeBand; 3],
}

impl OceanCascadeParams {
    /// Builds canonical 3-cascade wavelength bands (swell, mid-chop, capillary ripples).
    pub fn default_three_cascade(
        wind_dir: [f32; 2],
        wind_speed_m_s: f32,
        fetch_m: f32,
        water_depth_m: f32,
    ) -> Self {
        let band = |patch_size_m, min_wl, max_wl, amp, chop| OceanCascadeBand {
            patch_size_m,
            min_wavelength_m: min_wl,
            max_wavelength_m: max_wl,
            wind_speed_m_s,
            fetch_m,
            water_depth_m,
            amplitude_scale: amp,
            choppiness: chop,
        };
        Self {
            wind_dir: safe_normalize2(wind_dir),
            time_s: 0.0,
            cascade_count: 3,
            bands: [
                band(256.0, 12.0, 512.0, 1.0, 1.15),
                band(48.0, 1.2, 12.0, 0.85, 0.95),
                band(6.0, 0.015, 1.2, 0.55, 0.65),
            ],
        }
    }
}

/// Aerated Froude hydraulic jump state derived from upstream velocity and depth.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct HydraulicJumpState {
    pub speed_m_s: f32,
    pub depth_m: f32,
    pub froude: f32,
    pub conjugate_depth_ratio: f32,
    pub conjugate_depth_m: f32,
    pub head_loss_m: f32,
    pub aeration_foam: f32,
    pub supercritical_mask: f32,
}

impl HydraulicJumpState {
    /// Evaluates hydraulic jump metrics from flow speed (m/s) and upstream depth (m).
    pub fn from_flow(speed_m_s: f32, depth_m: f32) -> Self {
        let h1 = depth_m.max(1.0e-5);
        let v = speed_m_s.max(0.0);
        let fr = v / (HYDRO_G_M_S2 * h1).max(HYDRO_POW_EPS).sqrt();
        let ratio = belanger_conjugate_depth_ratio(fr);
        let h2 = h1 * ratio;
        let head_loss_m = if fr > 1.0 {
            let dh = (h2 - h1).max(0.0);
            (dh * dh * dh) / (4.0 * h1 * h2).max(HYDRO_DIV_EPS)
        } else {
            0.0
        };
        Self {
            speed_m_s: v,
            depth_m: h1,
            froude: fr,
            conjugate_depth_ratio: ratio,
            conjugate_depth_m: h2,
            head_loss_m,
            aeration_foam: hydraulic_jump_aeration(fr),
            supercritical_mask: if fr > 1.0 { 1.0 } else { 0.0 },
        }
    }
}

/// Tributary confluence sediment plume parameters (CASE-2 turbid clay + tannin CDOM).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct ConfluencePlumeParams {
    pub clay_absorption_rgb: [f32; 3],
    pub clay_concentration_g_l: f32,
    pub clay_scatter_rgb: [f32; 3],
    pub tannin_cdom_440: f32,
    pub tannin_slope_nm_inv: f32,
    pub mixing_width_m: f32,
    pub shear_turb_amp: f32,
    pub path_length_m: f32,
    pub sun_radiance_rgb: [f32; 3],
    pub plume_seed: u32,
}

impl ConfluencePlumeParams {
    /// Beer-Lambert transmittance `[R, G, B]` at plume mix factor `mix_t` (`0` = tannin, `1` = clay).
    pub fn transmittance_rgb(&self, mix_t: f32, path_len_m: f32) -> [f32; 3] {
        let t = mix_t.clamp(0.0, 1.0);
        let path = path_len_m.max(0.0);
        let pure_water_a = [0.35_f32, 0.06, 0.018];
        let pure_water_b = [0.008_f32, 0.012, 0.025];
        let clay_scale = self.clay_concentration_g_l.max(0.0);
        let cdom_0 = self.tannin_cdom_440.max(0.0);
        let slope = self.tannin_slope_nm_inv.max(0.0);
        let mut out = [0.0_f32; 3];
        for i in 0..3 {
            let cdom_a = cdom_0 * (-slope * (CAUSTIC_LAMBDA_NM[i] - 440.0)).exp();
            let clay_a = self.clay_absorption_rgb[i].max(0.0) * clay_scale;
            let clay_b = self.clay_scatter_rgb[i].max(0.0) * clay_scale;
            let a_tot = lerp(pure_water_a[i] + cdom_a, pure_water_a[i] + clay_a, t);
            let b_tot = lerp(pure_water_b[i], clay_b, t);
            out[i] = (-(a_tot + b_tot).max(1.0e-5) * path).exp();
        }
        out
    }
}

/// GPU uniform mirroring `WaterlineMeniscusUniform` in `camera_waterline_meniscus.wgsl` (96 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct WaterlineMeniscusUniformGpu {
    pub wave_plane: [f32; 4],
    pub wave_dynamics: [f32; 4],
    pub underwater_optics: [f32; 4],
    pub water_scatter_tint: [f32; 4],
    pub droplets: [f32; 4],
    pub control: [u32; 4],
}

impl WaterlineMeniscusUniformGpu {
    /// Constructs default split wet/dry meniscus parameters with Snell window and droplets on.
    pub fn new(water_height_ndc: f32, roll_slope: f32, time_s: f32, aspect_ratio: f32) -> Self {
        Self {
            wave_plane: [water_height_ndc, roll_slope, 0.035, 1.8],
            wave_dynamics: [time_s, 1.6, 0.032, aspect_ratio.max(0.25)],
            underwater_optics: [0.42, 0.14, 0.09, 0.85],
            water_scatter_tint: [0.04, 0.19, 0.24, 0.018],
            droplets: [0.0, 0.0, 1.0, 1.0],
            control: [
                0x57A7_E219,
                MENISCUS_FLAG_ENABLED | MENISCUS_FLAG_SNELL_WINDOW | MENISCUS_FLAG_LENS_DROPLETS,
                0,
                0,
            ],
        }
    }
}

const _: () = {
    assert!(core::mem::size_of::<OceanCascadeBand>() == 32);
    assert!(core::mem::size_of::<OceanCascadeParams>() == 112);
    assert!(core::mem::size_of::<HydraulicJumpState>() == 32);
    assert!(core::mem::size_of::<ConfluencePlumeParams>() == 64);
    assert!(core::mem::size_of::<WaterlineMeniscusUniformGpu>() == 96);
};

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn safe_pow(base: f32, exponent: f32) -> f32 {
    base.max(HYDRO_POW_EPS).powf(exponent)
}

#[inline]
fn safe_normalize2(v: [f32; 2]) -> [f32; 2] {
    let len = (v[0] * v[0] + v[1] * v[1]).max(0.0).sqrt();
    if len <= HYDRO_DIV_EPS {
        [1.0, 0.0]
    } else {
        [v[0] / len, v[1] / len]
    }
}

#[inline]
fn safe_tanh(x: f32) -> f32 {
    let xc = x.clamp(-18.0, 18.0);
    let e2 = (2.0 * xc).exp();
    (e2 - 1.0) / (e2 + 1.0).max(HYDRO_DIV_EPS)
}

/// Deterministic integer PCG32 step matching `hydro_pcg32` / `meniscus_pcg32`.
#[inline]
pub fn hydro_pcg32(state_in: u32) -> u32 {
    let state = state_in.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

/// Kitaigorodskii / TMA depth attenuation factor `Phi(omega_h)`.
#[inline]
pub fn tma_kitaigorodskii_factor(omega: f32, water_depth_m: f32) -> f32 {
    let depth = water_depth_m.max(0.0);
    let omega_h = omega.max(0.0) * (depth / HYDRO_G_M_S2).max(0.0).sqrt();
    if omega_h <= 1.0 {
        0.5 * omega_h * omega_h
    } else if omega_h < 2.0 {
        let t = 2.0 - omega_h;
        1.0 - 0.5 * t * t
    } else {
        1.0
    }
}

/// CPU reference for JONSWAP / TMA depth-limited 2D wavenumber energy `S(k_vec)`.
pub fn jonswap_tma_energy(
    k_vec: [f32; 2],
    wind_dir: [f32; 2],
    wind_speed_m_s: f32,
    fetch_m: f32,
    water_depth_m: f32,
) -> f32 {
    let k = (k_vec[0] * k_vec[0] + k_vec[1] * k_vec[1]).max(0.0).sqrt();
    if k <= HYDRO_DIV_EPS || wind_speed_m_s <= 1.0e-4 || fetch_m <= 1.0e-3 || water_depth_m <= 1.0e-4 {
        return 0.0;
    }

    let u10 = wind_speed_m_s.max(1.0e-3);
    let f_hat = (HYDRO_G_M_S2 * fetch_m / (u10 * u10).max(1.0e-4)).clamp(10.0, 1.0e6);
    let alpha_j = 0.076 * safe_pow(f_hat, -0.22);
    let omega_p = 22.0 * (HYDRO_G_M_S2 / u10) * safe_pow(f_hat, -0.33);

    let kh = k * water_depth_m;
    let th = safe_tanh(kh);
    let ch = kh.clamp(0.0, 18.0).cosh();
    let sech2 = 1.0 / (ch * ch).max(1.0);

    let omega = (HYDRO_G_M_S2 * k * th.max(1.0e-6)).max(1.0e-12).sqrt();
    let sigma = if omega <= omega_p { 0.07 } else { 0.09 };
    let diff = omega - omega_p;
    let denom_s = (2.0 * sigma * sigma * omega_p * omega_p).max(1.0e-8);
    let r_exp = (-(diff * diff) / denom_s).clamp(-60.0, 0.0).exp();
    let peak_enh = safe_pow(3.3, r_exp);

    let ratio = omega_p / omega.max(1.0e-5);
    let ratio2 = ratio * ratio;
    let ratio4 = (ratio2 * ratio2).min(64.0);
    let pm_exp = (-1.25 * ratio4).exp();
    let omega5 = safe_pow(omega, 5.0).max(1.0e-12);
    let s_jonswap_omega = (alpha_j * HYDRO_G_M_S2 * HYDRO_G_M_S2 / omega5) * pm_exp * peak_enh;

    let phi_tma = tma_kitaigorodskii_factor(omega, water_depth_m);
    let dw_dk = HYDRO_G_M_S2 * (th + kh * sech2) / (2.0 * omega).max(1.0e-5);
    let jacobian = dw_dk / k.max(HYDRO_DIV_EPS);

    let k_hat = [k_vec[0] / k, k_vec[1] / k];
    let w_hat = safe_normalize2(wind_dir);
    let cos_t = (k_hat[0] * w_hat[0] + k_hat[1] * w_hat[1]).clamp(-1.0, 1.0);
    let upwind = if cos_t > 0.0 { 1.0 } else { 0.05 };
    let dir_spread = (2.0 / HYDRO_PI) * upwind * (cos_t * cos_t + 0.02);

    let capillary_damp = (-k * k * 1.0e-6).exp();
    (s_jonswap_omega * phi_tma * jacobian * dir_spread * capillary_damp).max(0.0)
}

/// Belanger conjugate depth ratio `h2 / h1 = 0.5 * (sqrt(1 + 8 * Fr^2) - 1)`.
#[inline]
pub fn belanger_conjugate_depth_ratio(froude: f32) -> f32 {
    let fr = froude.max(0.0);
    0.5 * ((1.0 + 8.0 * fr * fr).max(0.0).sqrt() - 1.0)
}

/// Hydraulic jump aeration foam fraction: strictly `0.0` for `Fr <= 1.0`, monotonic for `Fr > 1.0`.
#[inline]
pub fn hydraulic_jump_aeration(froude: f32) -> f32 {
    if froude <= 1.0 {
        return 0.0;
    }
    let ratio = belanger_conjugate_depth_ratio(froude);
    let dh = (ratio - 1.0).max(0.0);
    let head_loss_norm = (dh * dh * dh) / (4.0 * ratio).max(HYDRO_DIV_EPS);
    (1.0 - (-0.85 * head_loss_norm - 0.35 * dh).exp()).clamp(0.0, 1.0)
}

/// Porous sand swash moisture hysteresis step: fast soak when submerged, slow drain when exposed.
#[inline]
pub fn porosity_swash_step(wetness: f32, submerged: bool, dt_s: f32, drain_tau_s: f32) -> f32 {
    let w = wetness.clamp(0.0, 1.0);
    let dt = dt_s.max(0.0);
    let tau_d = drain_tau_s.max(1.0e-4);
    let tau_s = DEFAULT_SWASH_SOAK_TAU_S.min(tau_d * 0.1).max(1.0e-4);
    if submerged {
        let alpha = 1.0 - (-dt / tau_s).exp();
        lerp(w, 1.0, alpha).clamp(0.0, 1.0)
    } else {
        let alpha = 1.0 - (-dt / tau_d).exp();
        lerp(w, 0.0, alpha).clamp(0.0, 1.0)
    }
}

/// Dispersive RGB caustic refractive indices matching `hydrology_fft_surf.wgsl`.
#[inline]
pub const fn dispersive_caustic_ior_rgb() -> [f32; 3] {
    [CAUSTIC_IOR_R, CAUSTIC_IOR_G, CAUSTIC_IOR_B]
}

/// Signed vertical distance from screen UV to dynamic wave plane (positive above water, negative underwater).
#[inline]
pub fn waterline_meniscus_signed_dist(uv: [f32; 2], u: &WaterlineMeniscusUniformGpu) -> f32 {
    let cx = uv[0] - 0.5;
    let h0 = 0.5 - u.wave_plane[0];
    let roll = u.wave_plane[1] * cx;
    let amp = u.wave_plane[2];
    let freq = u.wave_plane[3].max(0.1);
    let phase = cx * freq * 2.0 * HYDRO_PI - u.wave_dynamics[0] * u.wave_dynamics[1];
    let primary = phase.sin();
    let ripple = 0.28 * (phase * 2.31 + 1.45).sin() + 0.11 * (phase * 4.17 - 0.8).cos();
    let wave_y = h0 - roll - amp * (primary + ripple);
    wave_y - uv[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn belanger_identity_holds() {
        assert!((belanger_conjugate_depth_ratio(1.0) - 1.0).abs() < 1.0e-6);
        for &fr in &[0.25_f32, 0.8, 1.0, 1.5, 2.75, 5.0, 12.0] {
            let r = belanger_conjugate_depth_ratio(fr);
            let lhs = r * (r + 1.0);
            let rhs = 2.0 * fr * fr;
            assert!((lhs - rhs).abs() < 1.0e-3 * rhs.max(1.0), "fr={fr} lhs={lhs} rhs={rhs}");
        }
        assert_eq!(belanger_conjugate_depth_ratio(-2.0), 0.0);
    }

    #[test]
    fn hydraulic_jump_aeration_subcritical_zero_and_supercritical_monotonic() {
        for &fr in &[-1.0_f32, 0.0, 0.3, 0.85, 0.9999, 1.0] {
            assert_eq!(hydraulic_jump_aeration(fr), 0.0, "expected zero aeration at Fr={fr}");
        }
        let samples = [1.05_f32, 1.25, 1.6, 2.2, 3.5, 6.0, 10.0];
        let mut prev = 0.0_f32;
        for &fr in &samples {
            let a = hydraulic_jump_aeration(fr);
            assert!(a > prev && a <= 1.0, "non-monotonic at Fr={fr}: {a} <= {prev}");
            let state = HydraulicJumpState::from_flow(fr * (HYDRO_G_M_S2 * 0.5).sqrt(), 0.5);
            assert_eq!(state.supercritical_mask, 1.0);
            assert!(state.conjugate_depth_m > state.depth_m);
            assert!(state.head_loss_m > 0.0);
            prev = a;
        }
    }

    #[test]
    fn tma_depth_damps_swell_relative_to_deep_jonswap() {
        let k_swell = [0.06_f32, 0.01];
        let wind_dir = [1.0_f32, 0.0];
        let e_shallow = jonswap_tma_energy(k_swell, wind_dir, 18.0, 120_000.0, 6.0);
        let e_mid = jonswap_tma_energy(k_swell, wind_dir, 18.0, 120_000.0, 18.0);
        let e_deep = jonswap_tma_energy(k_swell, wind_dir, 18.0, 120_000.0, 4_000.0);
        assert!(e_deep > e_mid && e_mid > e_shallow && e_shallow > 0.0);
        assert_eq!(jonswap_tma_energy([0.0, 0.0], wind_dir, 18.0, 120_000.0, 100.0), 0.0);
        assert_eq!(jonswap_tma_energy(k_swell, wind_dir, 0.0, 120_000.0, 100.0), 0.0);
    }

    #[test]
    fn porous_sand_hysteresis_soaks_faster_than_drains() {
        let dt = 0.5;
        let drain_tau = 8.0;
        let soaked = porosity_swash_step(0.0, true, dt, drain_tau);
        let drained_delta = 1.0 - porosity_swash_step(1.0, false, dt, drain_tau);
        assert!(soaked > drained_delta * 4.0, "soaked={soaked} drained_delta={drained_delta}");
        assert!((0.0..=1.0).contains(&soaked));
        assert_eq!(porosity_swash_step(1.5, true, 1.0, 5.0), 1.0);
        assert_eq!(porosity_swash_step(-0.2, false, 1.0, 5.0), 0.0);
    }

    #[test]
    fn dispersive_caustic_iors_are_strictly_ordered() {
        let [r, g, b] = dispersive_caustic_ior_rgb();
        assert_eq!([r, g, b], [1.331, 1.334, 1.340]);
        assert!(r < g && g < b);
    }

    #[test]
    fn meniscus_signed_distance_and_plume_transmittance_behave() {
        let mut u = WaterlineMeniscusUniformGpu::new(0.0, 0.0, 0.0, 16.0 / 9.0);
        u.wave_plane[2] = 0.0;
        assert!(waterline_meniscus_signed_dist([0.5, 0.1], &u) > 0.0);
        assert!(waterline_meniscus_signed_dist([0.5, 0.9], &u) < 0.0);
        assert!(waterline_meniscus_signed_dist([0.5, 0.5], &u).abs() < 1.0e-6);
        u.wave_plane[1] = 0.4;
        assert!(waterline_meniscus_signed_dist([0.1, 0.5], &u) > 0.0);
        assert!(waterline_meniscus_signed_dist([0.9, 0.5], &u) < 0.0);

        let plume = ConfluencePlumeParams {
            clay_absorption_rgb: [0.3, 0.85, 1.8],
            clay_concentration_g_l: 0.6,
            clay_scatter_rgb: [1.4, 1.1, 0.6],
            tannin_cdom_440: 1.5,
            tannin_slope_nm_inv: 0.014,
            mixing_width_m: 3.0,
            shear_turb_amp: 0.25,
            path_length_m: 1.5,
            sun_radiance_rgb: [3.0, 2.8, 2.4],
            plume_seed: 42,
        };
        let t_tannin = plume.transmittance_rgb(0.0, 1.0);
        let t_clay_deep = plume.transmittance_rgb(1.0, 3.0);
        assert!(t_tannin[0] > t_tannin[2]);
        assert!(t_clay_deep[0] < t_tannin[0]);

        let cascades = OceanCascadeParams::default_three_cascade([1.0, 0.5], 12.0, 25_000.0, 40.0);
        assert_eq!(cascades.cascade_count, 3);
        assert!(cascades.bands[0].max_wavelength_m > cascades.bands[1].max_wavelength_m);
        assert!(cascades.bands[1].max_wavelength_m > cascades.bands[2].max_wavelength_m);
    }
}
