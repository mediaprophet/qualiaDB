// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Tier-3 astronomical ephemeris (low-order VSOP87/NOAA solar & ELP2000-82 lunar),
//! Hapke lunar regolith reflectance, 4D aurora spectral altitude curves, and
//! CVD-safe diagnostic lens palettes matching `astro_aurora_diag_lenses.wgsl`.

use core::f64::consts::PI as PI_F64;

pub const J2000_JD: f64 = 2_451_545.0;
pub const UNIX_EPOCH_JD: f64 = 2_440_587.5;
pub const SECONDS_PER_DAY: f64 = 86_400.0;
pub const AU_KM: f64 = 149_597_870.7;

pub const HAPKE_DEFAULT_B0: f32 = 1.0;
pub const HAPKE_DEFAULT_H: f32 = 0.06;
pub const HAPKE_DEFAULT_HG_G: f32 = -0.25;

const EPS_F32: f32 = 1.0e-6;

/// CVD-safe Okabe-Ito 8-swatch palette in linear sRGB.
/// Order: black, orange, sky blue, bluish green, yellow, blue, vermilion, reddish purple.
pub const OKABE_ITO_LINEAR_RGB: [[f32; 3]; 8] = [
    [0.000, 0.000, 0.000], [0.791, 0.347, 0.000], [0.093, 0.456, 0.815], [0.000, 0.342, 0.171],
    [0.871, 0.776, 0.054], [0.000, 0.168, 0.445], [0.665, 0.112, 0.000], [0.604, 0.191, 0.386],
];

/// Geocentric equatorial solar and lunar ephemeris at a UT Julian Date.
/// `moon_phase_angle_rad` follows the Hapke convention: `0.0` = Full Moon, `pi` = New Moon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunMoonEphemeris {
    pub sun_ra_rad: f64,
    pub sun_dec_rad: f64,
    pub sun_distance_au: f64,
    pub moon_ra_rad: f64,
    pub moon_dec_rad: f64,
    pub moon_distance_km: f64,
    pub moon_phase_angle_rad: f64,
    pub moon_illumination_fraction: f64,
}

/// Technical and diagnostic viewport lenses (`AAD_LENS_*` in `astro_aurora_diag_lenses.wgsl`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DiagnosticLensKind {
    #[default]
    None = 0,
    Wireframe = 1,
    Hlr = 2,
    CrossSectionHatch = 3,
    NdviFoliar = 4,
    StructuralStress = 5,
    EpistemicMaturity = 6,
}

impl DiagnosticLensKind {
    pub const fn gpu_code(self) -> u32 { self as u32 }

    pub const fn from_gpu_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::None),
            1 => Some(Self::Wireframe),
            2 => Some(Self::Hlr),
            3 => Some(Self::CrossSectionHatch),
            4 => Some(Self::NdviFoliar),
            5 => Some(Self::StructuralStress),
            6 => Some(Self::EpistemicMaturity),
            _ => None,
        }
    }

    /// Returns a CVD-safe Okabe-Ito accent color (linear sRGB) for UI legends/overlays.
    pub const fn cvd_accent_rgb(self) -> [f32; 3] {
        match self {
            Self::None => OKABE_ITO_LINEAR_RGB[0],
            Self::Wireframe => OKABE_ITO_LINEAR_RGB[2],
            Self::Hlr => OKABE_ITO_LINEAR_RGB[5],
            Self::CrossSectionHatch => OKABE_ITO_LINEAR_RGB[1],
            Self::NdviFoliar => OKABE_ITO_LINEAR_RGB[3],
            Self::StructuralStress => OKABE_ITO_LINEAR_RGB[6],
            Self::EpistemicMaturity => OKABE_ITO_LINEAR_RGB[7],
        }
    }
}

/// Provenance maturity grades rendered by the epistemic diagnostic lens.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EpistemicMaturityKind {
    Empirical = 0,
    ModelEstimate = 1,
    Hypothesis = 2,
    Counterfactual = 3,
    Fictional = 4,
}

impl EpistemicMaturityKind {
    pub const fn gpu_code(self) -> u32 { self as u32 }

    /// Returns the Okabe-Ito CVD-safe linear sRGB swatch matching `aad_epistemic_maturity_color`.
    pub const fn cvd_palette_rgb(self) -> [f32; 3] {
        match self {
            Self::Empirical => OKABE_ITO_LINEAR_RGB[3],
            Self::ModelEstimate => OKABE_ITO_LINEAR_RGB[5],
            Self::Hypothesis => OKABE_ITO_LINEAR_RGB[1],
            Self::Counterfactual => OKABE_ITO_LINEAR_RGB[7],
            Self::Fictional => OKABE_ITO_LINEAR_RGB[4],
        }
    }

    pub const fn default_opacity(self) -> f32 {
        match self {
            Self::Empirical => 1.0,
            Self::ModelEstimate => 0.85,
            Self::Hypothesis => 0.65,
            Self::Counterfactual => 0.50,
            Self::Fictional => 0.38,
        }
    }
}

#[inline]
pub const fn okabe_ito_color(index: usize) -> [f32; 3] { OKABE_ITO_LINEAR_RGB[index & 7] }

#[inline]
fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let s = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, a[2] + (b[2] - a[2]) * s]
}

#[inline]
fn smoothstep_f32(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(EPS_F32)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Perceptually uniform CVD-safe viridis ramp (linear sRGB) matching `aad_viridis_ramp`.
pub fn viridis_ramp(t_in: f32) -> [f32; 3] {
    if !t_in.is_finite() {
        return [0.060, 0.002, 0.104];
    }
    let stops = [
        [0.060, 0.002, 0.104], [0.050, 0.095, 0.258], [0.015, 0.258, 0.268],
        [0.088, 0.448, 0.162], [0.425, 0.655, 0.042], [0.985, 0.812, 0.018],
    ];
    let scaled = t_in.clamp(0.0, 1.0) * 5.0;
    let idx = (scaled.floor() as usize).min(4);
    lerp_rgb(stops[idx], stops[idx + 1], scaled - idx as f32)
}

/// Maps normalized NDVI (`[-1.0, 1.0]`) onto the CVD-safe Okabe-Ito/viridis ramp.
pub fn ndvi_to_cvd_rgb(ndvi: f32) -> [f32; 3] {
    let v = if ndvi.is_finite() { ndvi.clamp(-1.0, 1.0) } else { 0.0 };
    if v < 0.0 {
        lerp_rgb(OKABE_ITO_LINEAR_RGB[5], OKABE_ITO_LINEAR_RGB[1], smoothstep_f32(-0.6, 0.0, v))
    } else if v < 0.2 {
        lerp_rgb(OKABE_ITO_LINEAR_RGB[1], viridis_ramp(0.25), smoothstep_f32(0.0, 0.2, v))
    } else {
        viridis_ramp(0.25 + 0.75 * ((v - 0.2) / 0.8).clamp(0.0, 1.0))
    }
}

/// Maps von Mises stress relative to yield strength via viridis + Okabe-Ito warning colors.
pub fn von_mises_stress_rgb(stress_pa: f32, yield_pa: f32) -> [f32; 3] {
    if !stress_pa.is_finite() || !yield_pa.is_finite() || yield_pa <= 0.0 {
        return OKABE_ITO_LINEAR_RGB[0];
    }
    let util = stress_pa.max(0.0) / yield_pa.max(EPS_F32);
    if util <= 0.85 {
        viridis_ramp(util / 0.85)
    } else {
        lerp_rgb(OKABE_ITO_LINEAR_RGB[6], OKABE_ITO_LINEAR_RGB[7], smoothstep_f32(0.85, 1.15, util))
    }
}

/// Normalized Difference Vegetation Index `(nir - red) / (nir + red)`, clamped to `[-1.0, 1.0]`.
/// Returns `0.0` on non-finite inputs or near-zero denominators.
pub fn compute_ndvi(nir: f32, red: f32) -> f32 {
    if !nir.is_finite() || !red.is_finite() {
        return 0.0;
    }
    let denom = nir + red;
    if denom.abs() <= EPS_F32 {
        return 0.0;
    }
    ((nir - red) / denom).clamp(-1.0, 1.0)
}

/// Converts Unix timestamp seconds (UTC) into Julian Date (UT).
/// Returns `NaN` for non-finite inputs to fail closed without substituting an epoch.
#[inline]
pub fn julian_date_from_unix_s(unix_s: f64) -> f64 {
    if !unix_s.is_finite() { f64::NAN } else { UNIX_EPOCH_JD + unix_s / SECONDS_PER_DAY }
}

#[inline]
fn wrap_deg_360(deg: f64) -> f64 { deg.rem_euclid(360.0) }

#[inline]
fn wrap_rad_2pi(rad: f64) -> f64 { rad.rem_euclid(2.0 * PI_F64) }

/// Low-order VSOP87/NOAA solar and ELP2000-82 lunar geocentric equatorial ephemeris.
pub fn compute_sun_moon_equatorial(jd_ut: f64) -> SunMoonEphemeris {
    let t = (jd_ut - J2000_JD) / 36_525.0;
    let t2 = t * t;
    let t3 = t2 * t;

    // Solar mean elements (NOAA / Meeus Ch. 25, VSOP87 low-order truncation)
    let l0_deg = wrap_deg_360(280.46646 + 36_000.76983 * t + 0.0003032 * t2);
    let m_rad = wrap_deg_360(357.52911 + 35_999.05029 * t - 0.0001537 * t2).to_radians();
    let ecc = 0.016708634 - 0.000042037 * t - 0.0000001267 * t2;
    let c_deg = (1.914602 - 0.004817 * t - 0.000014 * t2) * m_rad.sin()
        + (0.019993 - 0.000101 * t) * (2.0 * m_rad).sin()
        + 0.000289 * (3.0 * m_rad).sin();

    let nu_rad = m_rad + c_deg.to_radians();
    let sun_distance_au = (1.000001018 * (1.0 - ecc * ecc)) / (1.0 + ecc * nu_rad.cos());
    let omega_rad = wrap_deg_360(125.04 - 1934.136 * t).to_radians();
    let sun_lambda_rad = (l0_deg + c_deg - 0.00569 - 0.00478 * omega_rad.sin()).to_radians();
    let eps0_deg = 23.439291111 - (46.8150 * t + 0.00059 * t2 - 0.001813 * t3) / 3600.0;
    let eps_rad = (eps0_deg + 0.00256 * omega_rad.cos()).to_radians();

    let sun_ra_rad = wrap_rad_2pi((eps_rad.cos() * sun_lambda_rad.sin()).atan2(sun_lambda_rad.cos()));
    let sun_dec_rad = (eps_rad.sin() * sun_lambda_rad.sin()).clamp(-1.0, 1.0).asin();

    // Lunar mean elements (Meeus Ch. 47 / low-order ELP2000-82)
    let l_prime = wrap_deg_360(218.3164477 + 481_267.88123421 * t);
    let d_rad = wrap_deg_360(297.8501921 + 445_267.1114034 * t).to_radians();
    let ms_rad = wrap_deg_360(357.5291092 + 35_999.0502909 * t).to_radians();
    let mm_rad = wrap_deg_360(134.9633964 + 477_198.8675055 * t).to_radians();
    let f_rad = wrap_deg_360(93.2720950 + 483_202.0175233 * t).to_radians();

    let mlon = (l_prime
        + 6.288774 * mm_rad.sin()
        + 1.274027 * (2.0 * d_rad - mm_rad).sin()
        + 0.658314 * (2.0 * d_rad).sin()
        + 0.213618 * (2.0 * mm_rad).sin()
        - 0.185116 * ms_rad.sin()
        - 0.114332 * (2.0 * f_rad).sin())
    .to_radians();
    let mlat = (5.128122 * f_rad.sin()
        + 0.280602 * (mm_rad + f_rad).sin()
        + 0.277693 * (mm_rad - f_rad).sin()
        + 0.173237 * (2.0 * d_rad - f_rad).sin()
        + 0.055413 * (2.0 * d_rad - mm_rad + f_rad).sin())
    .to_radians();
    let moon_distance_km = 385_000.56
        - 20_905.355 * mm_rad.cos()
        - 3_699.111 * (2.0 * d_rad - mm_rad).cos()
        - 2_955.968 * (2.0 * d_rad).cos()
        - 569.925 * (2.0 * mm_rad).cos();

    let moon_dec_rad = (mlat.sin() * eps_rad.cos() + mlat.cos() * eps_rad.sin() * mlon.sin())
        .clamp(-1.0, 1.0)
        .asin();
    let moon_ra_rad = wrap_rad_2pi(
        (mlat.cos() * eps_rad.cos() * mlon.sin() - mlat.sin() * eps_rad.sin())
            .atan2(mlat.cos() * mlon.cos()),
    );

    // Geocentric elongation -> selenocentric phase angle (0 = Full, pi = New)
    let psi = (sun_dec_rad.sin() * moon_dec_rad.sin()
        + sun_dec_rad.cos() * moon_dec_rad.cos() * (moon_ra_rad - sun_ra_rad).cos())
    .clamp(-1.0, 1.0)
    .acos();
    let sun_dist_km = sun_distance_au * AU_KM;
    let moon_phase_angle_rad = (sun_dist_km * psi.sin())
        .atan2(moon_distance_km - sun_dist_km * psi.cos())
        .clamp(0.0, PI_F64);
    let moon_illumination_fraction = (0.5 * (1.0 + moon_phase_angle_rad.cos())).clamp(0.0, 1.0);

    SunMoonEphemeris {
        sun_ra_rad, sun_dec_rad, sun_distance_au,
        moon_ra_rad, moon_dec_rad, moon_distance_km,
        moon_phase_angle_rad, moon_illumination_fraction,
    }
}

/// Hapke lunar regolith bidirectional reflectance with explicit opposition surge and HG parameters.
/// Matches `aad_hapke_lunar_reflectance` in `astro_aurora_diag_lenses.wgsl`.
pub fn hapke_lunar_reflectance_with_params(
    mu0: f32, mu: f32, phase_rad: f32, single_scatter_albedo: f32,
    b0: f32, h_surge: f32, hg_asymmetry: f32,
) -> f32 {
    if !mu0.is_finite() || !mu.is_finite() || !phase_rad.is_finite()
        || !single_scatter_albedo.is_finite() || mu0 <= 0.0 || mu <= 0.0
    {
        return 0.0;
    }
    let m0 = mu0.clamp(0.0, 1.0);
    let m = mu.clamp(0.0, 1.0);
    let w = single_scatter_albedo.clamp(0.0, 0.9999);
    let g = phase_rad.abs().clamp(0.0, core::f32::consts::PI - 1.0e-3);
    let b = if b0.is_finite() { b0.max(0.0) } else { HAPKE_DEFAULT_B0 };
    let h = if h_surge.is_finite() { h_surge.max(1.0e-4) } else { HAPKE_DEFAULT_H };
    let xi = if hg_asymmetry.is_finite() { hg_asymmetry.clamp(-0.95, 0.95) } else { HAPKE_DEFAULT_HG_G };

    let lommel_seeliger = m0 / (m0 + m).max(EPS_F32);
    let surge = b / (1.0 + (g * 0.5).tan() / h);
    let p_g = (1.0 - xi * xi) / (1.0 + xi * xi + 2.0 * xi * g.cos()).max(EPS_F32).powf(1.5);
    let gamma = (1.0 - w).max(0.0).sqrt();
    let h0 = (1.0 + 2.0 * m0) / (1.0 + 2.0 * m0 * gamma).max(EPS_F32);
    let h1 = (1.0 + 2.0 * m) / (1.0 + 2.0 * m * gamma).max(EPS_F32);
    let bracket = ((1.0 + surge) * p_g + h0 * h1 - 1.0).max(0.0);
    (w / (4.0 * core::f32::consts::PI)) * lommel_seeliger * bracket
}

/// Hapke lunar regolith bidirectional reflectance using canonical lunar defaults.
#[inline]
pub fn hapke_lunar_reflectance(mu0: f32, mu: f32, phase_rad: f32, single_scatter_albedo: f32) -> f32 {
    hapke_lunar_reflectance_with_params(
        mu0, mu, phase_rad, single_scatter_albedo,
        HAPKE_DEFAULT_B0, HAPKE_DEFAULT_H, HAPKE_DEFAULT_HG_G,
    )
}

#[inline]
fn asym_gaussian(x: f32, center: f32, sigma_low: f32, sigma_high: f32) -> f32 {
    let d = x - center;
    let z = d / if d < 0.0 { sigma_low } else { sigma_high }.max(EPS_F32);
    (-(z * z)).exp()
}

/// Physical 4D auroral emission RGB across altitude (km) and geomagnetic Kp index `[0, 9]`:
/// `557.7 nm` `[OI]` green (~112 km), `630.0 nm` `[OI]` red (~255 km), `427.8 nm` `N2+` violet (~96 km).
pub fn aurora_emission_rgb(altitude_km: f32, solar_kp_index: f32) -> [f32; 3] {
    if !altitude_km.is_finite() || !solar_kp_index.is_finite()
        || altitude_km <= 0.0 || solar_kp_index <= 0.0
    {
        return [0.0; 3];
    }
    let kp_norm = solar_kp_index.clamp(0.0, 9.0) / 9.0;
    let act_gain = 0.25 + 1.75 * kp_norm;
    let oi_5577 = asym_gaussian(altitude_km, 112.0, 12.0, 26.0) * (0.65 + 0.85 * kp_norm);
    let oi_6300 = asym_gaussian(altitude_km, 255.0, 34.0, 58.0) * (0.35 + 1.25 * kp_norm);
    let n2_4278 = asym_gaussian(altitude_km, 96.0, 8.0, 16.0) * (0.15 + 1.15 * kp_norm * kp_norm);
    [
        (0.14 * oi_5577 + 0.95 * oi_6300 + 0.34 * n2_4278) * act_gain,
        (0.96 * oi_5577 + 0.14 * oi_6300 + 0.12 * n2_4278) * act_gain,
        (0.28 * oi_5577 + 0.08 * oi_6300 + 0.98 * n2_4278) * act_gain,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn j2000_and_unix_julian_dates_are_exact() {
        assert!((julian_date_from_unix_s(946_728_000.0) - J2000_JD).abs() < 1.0e-9);
        assert!((julian_date_from_unix_s(0.0) - UNIX_EPOCH_JD).abs() < 1.0e-9);
        assert!((julian_date_from_unix_s(-86_400.0) - (UNIX_EPOCH_JD - 1.0)).abs() < 1.0e-9);
        assert!(julian_date_from_unix_s(f64::NAN).is_nan());
        assert!(julian_date_from_unix_s(f64::INFINITY).is_nan());
    }

    #[test]
    fn solar_declination_matches_equinoxes_and_solstices() {
        let mar_eq = compute_sun_moon_equatorial(julian_date_from_unix_s(1_710_903_960.0));
        let jun_sol = compute_sun_moon_equatorial(julian_date_from_unix_s(1_718_916_660.0));
        let sep_eq = compute_sun_moon_equatorial(julian_date_from_unix_s(1_727_009_040.0));
        let dec_sol = compute_sun_moon_equatorial(julian_date_from_unix_s(1_734_772_800.0));

        assert!(mar_eq.sun_dec_rad.to_degrees().abs() < 0.5);
        assert!((jun_sol.sun_dec_rad.to_degrees() - 23.44).abs() < 0.25);
        assert!(sep_eq.sun_dec_rad.to_degrees().abs() < 0.5);
        assert!((dec_sol.sun_dec_rad.to_degrees() + 23.44).abs() < 0.25);
        assert!(jun_sol.sun_distance_au > mar_eq.sun_distance_au);
        assert!((0.98..=1.02).contains(&dec_sol.sun_distance_au));

        // Jan 11 2024 New Moon vs Jan 25 2024 Full Moon
        let new_m = compute_sun_moon_equatorial(julian_date_from_unix_s(1_704_974_220.0));
        let full_m = compute_sun_moon_equatorial(julian_date_from_unix_s(1_706_205_240.0));
        assert!(new_m.moon_illumination_fraction < 0.02);
        assert!(full_m.moon_illumination_fraction > 0.98);
        assert!((350_000.0..=410_000.0).contains(&full_m.moon_distance_km));
    }

    #[test]
    fn ndvi_bounds_and_zero_sum_guard() {
        assert_eq!(compute_ndvi(0.0, 0.0), 0.0);
        assert_eq!(compute_ndvi(-0.5, 0.5), 0.0);
        assert_eq!(compute_ndvi(f32::NAN, 0.2), 0.0);
        assert!((compute_ndvi(0.8, 0.2) - 0.6).abs() < 1.0e-6);
        assert_eq!(compute_ndvi(1.2, -0.2), 1.0);
        assert_eq!(compute_ndvi(-0.2, 1.2), -1.0);
    }

    #[test]
    fn hapke_opposition_surge_brightens_at_zero_phase() {
        let full = hapke_lunar_reflectance(0.8, 0.8, 0.0, 0.12);
        let small_phase = hapke_lunar_reflectance(0.8, 0.8, 0.08, 0.12);
        let quarter = hapke_lunar_reflectance(0.8, 0.8, core::f32::consts::FRAC_PI_2, 0.12);
        assert!(full > small_phase && small_phase > quarter && quarter > 0.0);
        assert_eq!(hapke_lunar_reflectance(0.0, 0.8, 0.0, 0.12), 0.0);
        assert_eq!(hapke_lunar_reflectance(0.8, -0.1, 0.0, 0.12), 0.0);
    }

    #[test]
    fn aurora_separates_green_and_red_altitudes() {
        let green_band = aurora_emission_rgb(112.0, 5.0);
        let red_band = aurora_emission_rgb(255.0, 5.0);
        assert!(green_band[1] > green_band[0] && green_band[1] > green_band[2]);
        assert!(red_band[0] > red_band[1] && red_band[0] > red_band[2]);
        assert_eq!(aurora_emission_rgb(112.0, 0.0), [0.0; 3]);
        assert_eq!(aurora_emission_rgb(-10.0, 4.0), [0.0; 3]);
    }

    #[test]
    fn diagnostic_lenses_and_cvd_palette_roundtrip() {
        for code in 0..=6u32 {
            let lens = DiagnosticLensKind::from_gpu_code(code).unwrap();
            assert_eq!(lens.gpu_code(), code);
        }
        assert_eq!(DiagnosticLensKind::from_gpu_code(99), None);
        assert_eq!(EpistemicMaturityKind::Empirical.cvd_palette_rgb(), okabe_ito_color(3));
        assert!(ndvi_to_cvd_rgb(0.85)[1] > ndvi_to_cvd_rgb(-0.4)[1]);
        assert!(von_mises_stress_rgb(1.2e6, 1.0e6)[0] > von_mises_stress_rgb(0.1e6, 1.0e6)[0]);
    }
}
