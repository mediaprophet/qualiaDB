// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Tier-3 astronomical ephemeris (VSOP87/NOAA solar, ELP2000-82 lunar, and 14-body Standish/JPL
//! Keplerian Solar System propagation), Hapke lunar regolith reflectance, 4D aurora spectral
//! altitude curves, and CVD-safe diagnostic lens palettes matching `astro_aurora_diag_lenses.wgsl`.

use core::f64::consts::PI as PI_F64;

pub const J2000_JD: f64 = 2_451_545.0;
pub const UNIX_EPOCH_JD: f64 = 2_440_587.5;
pub const SECONDS_PER_DAY: f64 = 86_400.0;
pub const AU_KM: f64 = 149_597_870.7;
pub const AU_M: f64 = 149_597_870_700.0;
pub const EARTH_MEAN_RADIUS_M: f64 = 6_371_010.0;
const J2000_OBLIQUITY_RAD: f64 = 23.439_291_111 * (PI_F64 / 180.0);
const MARS_OBLIQUITY_RAD: f64 = 25.19 * (PI_F64 / 180.0);

pub const HAPKE_DEFAULT_B0: f32 = 1.0;
pub const HAPKE_DEFAULT_H: f32 = 0.06;
pub const HAPKE_DEFAULT_HG_G: f32 = -0.25;
const EPS_F32: f32 = 1.0e-6;

/// CVD-safe Okabe-Ito 8-swatch palette in linear sRGB.
pub const OKABE_ITO_LINEAR_RGB: [[f32; 3]; 8] = [
    [0.000, 0.000, 0.000], [0.791, 0.347, 0.000], [0.093, 0.456, 0.815], [0.000, 0.342, 0.171],
    [0.871, 0.776, 0.054], [0.000, 0.168, 0.445], [0.665, 0.112, 0.000], [0.604, 0.191, 0.386],
];

/// Geocentric equatorial solar and lunar ephemeris at a UT Julian Date (`0.0` = Full, `pi` = New).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunMoonEphemeris {
    pub sun_ra_rad: f64, pub sun_dec_rad: f64, pub sun_distance_au: f64,
    pub moon_ra_rad: f64, pub moon_dec_rad: f64, pub moon_distance_km: f64,
    pub moon_phase_angle_rad: f64, pub moon_illumination_fraction: f64,
}

/// Canonical 14 Solar System bodies propagated in heliocentric ICRF (J2000).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SolarSystemBody {
    Sun, Mercury, Venus, Earth, Moon, Mars, Phobos, Deimos,
    Ceres, Jupiter, Saturn, Uranus, Neptune, Pluto,
}

impl SolarSystemBody {
    pub const ALL: [Self; 14] = [
        Self::Sun, Self::Mercury, Self::Venus, Self::Earth, Self::Moon, Self::Mars,
        Self::Phobos, Self::Deimos, Self::Ceres, Self::Jupiter, Self::Saturn,
        Self::Uranus, Self::Neptune, Self::Pluto,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Sun => "Sun", Self::Mercury => "Mercury", Self::Venus => "Venus", Self::Earth => "Earth",
            Self::Moon => "Moon", Self::Mars => "Mars", Self::Phobos => "Phobos", Self::Deimos => "Deimos",
            Self::Ceres => "Ceres", Self::Jupiter => "Jupiter", Self::Saturn => "Saturn",
            Self::Uranus => "Uranus", Self::Neptune => "Neptune", Self::Pluto => "Pluto",
        }
    }
    pub const fn jpl_id(self) -> &'static str {
        match self {
            Self::Sun => "10", Self::Mercury => "199", Self::Venus => "299", Self::Earth => "399",
            Self::Moon => "301", Self::Mars => "499", Self::Phobos => "401", Self::Deimos => "402",
            Self::Ceres => "1;", Self::Jupiter => "599", Self::Saturn => "699",
            Self::Uranus => "799", Self::Neptune => "899", Self::Pluto => "999",
        }
    }
    pub const fn radius_m(self) -> f64 {
        match self {
            Self::Sun => 695_700_000.0, Self::Mercury => 2_439_400.0, Self::Venus => 6_051_840.0,
            Self::Earth => EARTH_MEAN_RADIUS_M, Self::Moon => 1_737_400.0, Self::Mars => 3_389_920.0,
            Self::Phobos => 11_266.7, Self::Deimos => 6_200.0, Self::Ceres => 469_700.0,
            Self::Jupiter => 69_911_000.0, Self::Saturn => 58_232_000.0,
            Self::Uranus => 25_362_000.0, Self::Neptune => 24_622_000.0, Self::Pluto => 1_188_300.0,
        }
    }
}

/// Standish/JPL J2000 Keplerian elements and secular rates per Julian century (36,525 days).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeplerElementsJ2000 {
    pub a_au: f64, pub a_dot: f64, pub e: f64, pub e_dot: f64,
    pub i_deg: f64, pub i_dot: f64, pub l_deg: f64, pub l_dot: f64,
    pub w_bar_deg: f64, pub w_bar_dot: f64, pub omega_deg: f64, pub omega_dot: f64,
}

/// Heliocentric ICRF (J2000) ephemeris state for a Solar System body at a UT Julian Date.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyEphemerisState {
    pub body: SolarSystemBody, pub position_icrf_m: [f64; 3],
    pub heliocentric_distance_au: f64, pub radius_m: f64,
}

const fn ke(
    a_au: f64, a_dot: f64, e: f64, e_dot: f64, i_deg: f64, i_dot: f64,
    l_deg: f64, l_dot: f64, w_bar_deg: f64, w_bar_dot: f64, omega_deg: f64, omega_dot: f64,
) -> KeplerElementsJ2000 {
    KeplerElementsJ2000 { a_au, a_dot, e, e_dot, i_deg, i_dot, l_deg, l_dot, w_bar_deg, w_bar_dot, omega_deg, omega_dot }
}

/// NASA/JPL Standish Table 1 (1800–2050 AD) elements; `Ceres` (NASA Asteroid Fact Sheet),
/// `Phobos`/`Deimos` (NASA Mars Fact Sheet, relative to Mars). `None` for `Sun` and `Moon` (ELP2000-82).
pub const fn kepler_elements_j2000(body: SolarSystemBody) -> Option<KeplerElementsJ2000> {
    let el = match body {
        SolarSystemBody::Sun | SolarSystemBody::Moon => return None,
        SolarSystemBody::Mercury => ke(0.387_099_27, 0.000_000_37, 0.205_635_93, 0.000_019_06, 7.004_979_02, -0.005_947_49, 252.250_323_50, 149_472.674_111_75, 77.457_796_28, 0.160_476_89, 48.330_765_93, -0.125_340_81),
        SolarSystemBody::Venus => ke(0.723_335_66, 0.000_003_90, 0.006_776_72, -0.000_041_07, 3.394_676_05, -0.000_788_90, 181.979_099_50, 58_517.815_387_29, 131.602_467_18, 0.002_683_29, 76.679_842_55, -0.277_694_18),
        SolarSystemBody::Earth => ke(1.000_002_61, 0.000_005_62, 0.016_711_23, -0.000_043_92, -0.000_015_31, -0.012_946_68, 100.464_571_66, 35_999.372_449_81, 102.937_681_93, 0.323_273_64, 0.0, 0.0),
        SolarSystemBody::Mars => ke(1.523_710_34, 0.000_018_47, 0.093_394_10, 0.000_078_82, 1.849_691_42, -0.008_131_31, -4.553_432_05, 19_140.302_684_99, -23.943_629_59, 0.444_410_88, 49.559_538_91, -0.292_573_43),
        SolarSystemBody::Phobos => ke(9_378_000.0 / AU_M, 0.0, 0.0151, 0.0, 1.08, 0.0, 210.0, 360.0 * (36_525.0 / 0.318_910_23), 150.0, 0.0, 0.0, 0.0),
        SolarSystemBody::Deimos => ke(23_459_000.0 / AU_M, 0.0, 0.0005, 0.0, 1.79, 0.0, 45.0, 360.0 * (36_525.0 / 1.262_440_7), 260.0, 0.0, 0.0, 0.0),
        SolarSystemBody::Ceres => ke(2.7675, 0.0, 0.07582, 0.0, 10.593, 0.0, 249.891, 7_819.60, 153.902, 0.0, 80.305, 0.0),
        SolarSystemBody::Jupiter => ke(5.202_887_00, -0.000_116_07, 0.048_386_24, -0.000_132_53, 1.304_396_95, -0.001_837_14, 34.396_440_51, 3_034.746_127_75, 14.728_479_83, 0.212_526_68, 100.473_909_09, 0.204_691_06),
        SolarSystemBody::Saturn => ke(9.536_675_94, -0.001_250_60, 0.053_861_79, -0.000_509_91, 2.485_991_87, 0.001_936_09, 49.954_244_23, 1_222.493_622_01, 92.598_878_31, -0.418_972_16, 113.662_424_48, -0.288_677_94),
        SolarSystemBody::Uranus => ke(19.189_164_64, -0.001_961_76, 0.047_257_44, -0.000_043_97, 0.772_637_83, -0.002_429_39, 313.238_104_51, 428.482_027_85, 170.954_276_30, 0.408_052_81, 74.016_925_03, 0.042_405_89),
        SolarSystemBody::Neptune => ke(30.069_922_76, 0.000_262_91, 0.008_590_48, 0.000_051_05, 1.770_043_47, 0.000_353_72, -55.120_029_69, 218.459_453_25, 44.964_762_27, -0.322_414_64, 131.784_225_74, -0.005_086_64),
        SolarSystemBody::Pluto => ke(39.482_116_75, -0.000_315_96, 0.248_827_30, 0.000_051_70, 17.140_012_06, 0.000_048_18, 238.929_038_33, 145.207_805_15, 224.068_916_29, -0.040_629_42, 110.303_936_84, -0.011_834_82),
    };
    Some(el)
}

/// Solves Kepler's equation `M = E - e sin(E)` using Newton-Raphson iteration.
pub fn solve_kepler_eccentric_anomaly(mean_anom_rad: f64, ecc: f64) -> f64 {
    let m = (mean_anom_rad + PI_F64).rem_euclid(2.0 * PI_F64) - PI_F64;
    let e_clamped = ecc.clamp(0.0, 0.99);
    let mut ea = m + e_clamped * m.sin();
    for _ in 0..12 {
        let delta = (ea - e_clamped * ea.sin() - m) / (1.0 - e_clamped * ea.cos()).max(1.0e-12);
        ea -= delta;
        if delta.abs() < 1.0e-12 { break; }
    }
    ea
}

fn kepler_ecliptic_m(el: KeplerElementsJ2000, t_centuries: f64) -> [f64; 3] {
    let a = (el.a_au + el.a_dot * t_centuries) * AU_M;
    let e = (el.e + el.e_dot * t_centuries).clamp(0.0, 0.99);
    let inc = (el.i_deg + el.i_dot * t_centuries).to_radians();
    let l = el.l_deg + el.l_dot * t_centuries;
    let w_bar = el.w_bar_deg + el.w_bar_dot * t_centuries;
    let om = (el.omega_deg + el.omega_dot * t_centuries).to_radians();
    let w = (w_bar - (el.omega_deg + el.omega_dot * t_centuries)).to_radians();
    let ea = solve_kepler_eccentric_anomaly((l - w_bar).to_radians(), e);
    let xp = a * (ea.cos() - e);
    let yp = a * (1.0 - e * e).sqrt() * ea.sin();
    let (cw, sw, co, so, ci, si) = (w.cos(), w.sin(), om.cos(), om.sin(), inc.cos(), inc.sin());
    [
        (cw * co - sw * so * ci) * xp + (-sw * co - cw * so * ci) * yp,
        (cw * so + sw * co * ci) * xp + (-sw * so + cw * co * ci) * yp,
        (sw * si) * xp + (cw * si) * yp,
    ]
}

#[inline]
fn rotate_x_rad(v: [f64; 3], angle_rad: f64) -> [f64; 3] {
    let (c, s) = (angle_rad.cos(), angle_rad.sin());
    [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c]
}

/// Propagates any of the 14 Solar System bodies to heliocentric ICRF (J2000) metres at `jd_ut`.
/// Fails closed returning `[NaN; 3]` for non-finite `jd_ut`.
pub fn propagate_body_icrf_m(body: SolarSystemBody, jd_ut: f64) -> [f64; 3] {
    if !jd_ut.is_finite() { return [f64::NAN; 3]; }
    let t = (jd_ut - J2000_JD) / 36_525.0;
    match body {
        SolarSystemBody::Sun => [0.0, 0.0, 0.0],
        SolarSystemBody::Moon => {
            let earth = propagate_body_icrf_m(SolarSystemBody::Earth, jd_ut);
            let eph = compute_sun_moon_equatorial(jd_ut);
            let d_m = eph.moon_distance_km * 1_000.0;
            let (sd, cd) = eph.moon_dec_rad.sin_cos();
            let (sr, cr) = eph.moon_ra_rad.sin_cos();
            [earth[0] + d_m * cd * cr, earth[1] + d_m * cd * sr, earth[2] + d_m * sd]
        }
        SolarSystemBody::Phobos | SolarSystemBody::Deimos => {
            let mars = propagate_body_icrf_m(SolarSystemBody::Mars, jd_ut);
            let local_ecl = rotate_x_rad(kepler_ecliptic_m(kepler_elements_j2000(body).unwrap(), t), MARS_OBLIQUITY_RAD);
            let rel = rotate_x_rad(local_ecl, J2000_OBLIQUITY_RAD);
            [mars[0] + rel[0], mars[1] + rel[1], mars[2] + rel[2]]
        }
        _ => rotate_x_rad(kepler_ecliptic_m(kepler_elements_j2000(body).unwrap(), t), J2000_OBLIQUITY_RAD),
    }
}

/// Computes heliocentric ICRF (J2000) ephemeris states for all 14 Solar System bodies at `jd_ut`.
pub fn compute_solar_system_ephemeris(jd_ut: f64) -> [BodyEphemerisState; 14] {
    let mut out = [BodyEphemerisState {
        body: SolarSystemBody::Sun, position_icrf_m: [0.0; 3],
        heliocentric_distance_au: 0.0, radius_m: 0.0,
    }; 14];
    for (i, body) in SolarSystemBody::ALL.iter().copied().enumerate() {
        let pos = propagate_body_icrf_m(body, jd_ut);
        let dist_au = (pos[0] * pos[0] + pos[1] * pos[1] + pos[2] * pos[2]).sqrt() / AU_M;
        out[i] = BodyEphemerisState { body, position_icrf_m: pos, heliocentric_distance_au: dist_au, radius_m: body.radius_m() };
    }
    out
}

/// Technical and diagnostic viewport lenses (`AAD_LENS_*` in `astro_aurora_diag_lenses.wgsl`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DiagnosticLensKind {
    #[default]
    None = 0, Wireframe = 1, Hlr = 2, CrossSectionHatch = 3,
    NdviFoliar = 4, StructuralStress = 5, EpistemicMaturity = 6,
}

impl DiagnosticLensKind {
    pub const fn gpu_code(self) -> u32 { self as u32 }
    pub const fn from_gpu_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::None), 1 => Some(Self::Wireframe), 2 => Some(Self::Hlr),
            3 => Some(Self::CrossSectionHatch), 4 => Some(Self::NdviFoliar),
            5 => Some(Self::StructuralStress), 6 => Some(Self::EpistemicMaturity), _ => None,
        }
    }
    pub const fn cvd_accent_rgb(self) -> [f32; 3] {
        match self {
            Self::None => OKABE_ITO_LINEAR_RGB[0], Self::Wireframe => OKABE_ITO_LINEAR_RGB[2],
            Self::Hlr => OKABE_ITO_LINEAR_RGB[5], Self::CrossSectionHatch => OKABE_ITO_LINEAR_RGB[1],
            Self::NdviFoliar => OKABE_ITO_LINEAR_RGB[3], Self::StructuralStress => OKABE_ITO_LINEAR_RGB[6],
            Self::EpistemicMaturity => OKABE_ITO_LINEAR_RGB[7],
        }
    }
}

/// Provenance maturity grades rendered by the epistemic diagnostic lens.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EpistemicMaturityKind {
    Empirical = 0, ModelEstimate = 1, Hypothesis = 2, Counterfactual = 3, Fictional = 4,
}

impl EpistemicMaturityKind {
    pub const fn gpu_code(self) -> u32 { self as u32 }
    pub const fn cvd_palette_rgb(self) -> [f32; 3] {
        match self {
            Self::Empirical => OKABE_ITO_LINEAR_RGB[3], Self::ModelEstimate => OKABE_ITO_LINEAR_RGB[5],
            Self::Hypothesis => OKABE_ITO_LINEAR_RGB[1], Self::Counterfactual => OKABE_ITO_LINEAR_RGB[7],
            Self::Fictional => OKABE_ITO_LINEAR_RGB[4],
        }
    }
    pub const fn default_opacity(self) -> f32 {
        match self {
            Self::Empirical => 1.0, Self::ModelEstimate => 0.85,
            Self::Hypothesis => 0.65, Self::Counterfactual => 0.50, Self::Fictional => 0.38,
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
    if !t_in.is_finite() { return [0.060, 0.002, 0.104]; }
    let stops = [
        [0.060, 0.002, 0.104], [0.050, 0.095, 0.258], [0.015, 0.258, 0.268],
        [0.088, 0.448, 0.162], [0.425, 0.655, 0.042], [0.985, 0.812, 0.018],
    ];
    let scaled = t_in.clamp(0.0, 1.0) * 5.0;
    let idx = (scaled.floor() as usize).min(4);
    lerp_rgb(stops[idx], stops[idx + 1], scaled - idx as f32)
}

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

pub fn von_mises_stress_rgb(stress_pa: f32, yield_pa: f32) -> [f32; 3] {
    if !stress_pa.is_finite() || !yield_pa.is_finite() || yield_pa <= 0.0 { return OKABE_ITO_LINEAR_RGB[0]; }
    let util = stress_pa.max(0.0) / yield_pa.max(EPS_F32);
    if util <= 0.85 { viridis_ramp(util / 0.85) }
    else { lerp_rgb(OKABE_ITO_LINEAR_RGB[6], OKABE_ITO_LINEAR_RGB[7], smoothstep_f32(0.85, 1.15, util)) }
}

pub fn compute_ndvi(nir: f32, red: f32) -> f32 {
    if !nir.is_finite() || !red.is_finite() { return 0.0; }
    let denom = nir + red;
    if denom.abs() <= EPS_F32 { 0.0 } else { ((nir - red) / denom).clamp(-1.0, 1.0) }
}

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
    let (t2, t3) = (t * t, t * t * t);
    let l0_deg = wrap_deg_360(280.46646 + 36_000.76983 * t + 0.0003032 * t2);
    let m_rad = wrap_deg_360(357.52911 + 35_999.05029 * t - 0.0001537 * t2).to_radians();
    let ecc = 0.016708634 - 0.000042037 * t - 0.0000001267 * t2;
    let c_deg = (1.914602 - 0.004817 * t - 0.000014 * t2) * m_rad.sin()
        + (0.019993 - 0.000101 * t) * (2.0 * m_rad).sin() + 0.000289 * (3.0 * m_rad).sin();
    let nu_rad = m_rad + c_deg.to_radians();
    let sun_distance_au = (1.000001018 * (1.0 - ecc * ecc)) / (1.0 + ecc * nu_rad.cos());
    let omega_rad = wrap_deg_360(125.04 - 1934.136 * t).to_radians();
    let sun_lambda_rad = (l0_deg + c_deg - 0.00569 - 0.00478 * omega_rad.sin()).to_radians();
    let eps0_deg = 23.439291111 - (46.8150 * t + 0.00059 * t2 - 0.001813 * t3) / 3600.0;
    let eps_rad = (eps0_deg + 0.00256 * omega_rad.cos()).to_radians();
    let sun_ra_rad = wrap_rad_2pi((eps_rad.cos() * sun_lambda_rad.sin()).atan2(sun_lambda_rad.cos()));
    let sun_dec_rad = (eps_rad.sin() * sun_lambda_rad.sin()).clamp(-1.0, 1.0).asin();

    let l_prime = wrap_deg_360(218.3164477 + 481_267.88123421 * t);
    let d_rad = wrap_deg_360(297.8501921 + 445_267.1114034 * t).to_radians();
    let ms_rad = wrap_deg_360(357.5291092 + 35_999.0502909 * t).to_radians();
    let mm_rad = wrap_deg_360(134.9633964 + 477_198.8675055 * t).to_radians();
    let f_rad = wrap_deg_360(93.2720950 + 483_202.0175233 * t).to_radians();
    let mlon = (l_prime + 6.288774 * mm_rad.sin() + 1.274027 * (2.0 * d_rad - mm_rad).sin()
        + 0.658314 * (2.0 * d_rad).sin() + 0.213618 * (2.0 * mm_rad).sin()
        - 0.185116 * ms_rad.sin() - 0.114332 * (2.0 * f_rad).sin()).to_radians();
    let mlat = (5.128122 * f_rad.sin() + 0.280602 * (mm_rad + f_rad).sin()
        + 0.277693 * (mm_rad - f_rad).sin() + 0.173237 * (2.0 * d_rad - f_rad).sin()
        + 0.055413 * (2.0 * d_rad - mm_rad + f_rad).sin()).to_radians();
    let moon_distance_km = 385_000.56 - 20_905.355 * mm_rad.cos()
        - 3_699.111 * (2.0 * d_rad - mm_rad).cos() - 2_955.968 * (2.0 * d_rad).cos()
        - 569.925 * (2.0 * mm_rad).cos();
    let moon_dec_rad = (mlat.sin() * eps_rad.cos() + mlat.cos() * eps_rad.sin() * mlon.sin()).clamp(-1.0, 1.0).asin();
    let moon_ra_rad = wrap_rad_2pi((mlat.cos() * eps_rad.cos() * mlon.sin() - mlat.sin() * eps_rad.sin()).atan2(mlat.cos() * mlon.cos()));
    let psi = (sun_dec_rad.sin() * moon_dec_rad.sin() + sun_dec_rad.cos() * moon_dec_rad.cos() * (moon_ra_rad - sun_ra_rad).cos()).clamp(-1.0, 1.0).acos();
    let sun_dist_km = sun_distance_au * AU_KM;
    let moon_phase_angle_rad = (sun_dist_km * psi.sin()).atan2(moon_distance_km - sun_dist_km * psi.cos()).clamp(0.0, PI_F64);
    let moon_illumination_fraction = (0.5 * (1.0 + moon_phase_angle_rad.cos())).clamp(0.0, 1.0);
    SunMoonEphemeris {
        sun_ra_rad, sun_dec_rad, sun_distance_au, moon_ra_rad, moon_dec_rad,
        moon_distance_km, moon_phase_angle_rad, moon_illumination_fraction,
    }
}

/// Hapke lunar regolith bidirectional reflectance matching `aad_hapke_lunar_reflectance`.
pub fn hapke_lunar_reflectance_with_params(
    mu0: f32, mu: f32, phase_rad: f32, single_scatter_albedo: f32,
    b0: f32, h_surge: f32, hg_asymmetry: f32,
) -> f32 {
    if !mu0.is_finite() || !mu.is_finite() || !phase_rad.is_finite()
        || !single_scatter_albedo.is_finite() || mu0 <= 0.0 || mu <= 0.0 { return 0.0; }
    let (m0, m) = (mu0.clamp(0.0, 1.0), mu.clamp(0.0, 1.0));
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
    (w / (4.0 * core::f32::consts::PI)) * lommel_seeliger * ((1.0 + surge) * p_g + h0 * h1 - 1.0).max(0.0)
}

#[inline]
pub fn hapke_lunar_reflectance(mu0: f32, mu: f32, phase_rad: f32, single_scatter_albedo: f32) -> f32 {
    hapke_lunar_reflectance_with_params(mu0, mu, phase_rad, single_scatter_albedo, HAPKE_DEFAULT_B0, HAPKE_DEFAULT_H, HAPKE_DEFAULT_HG_G)
}

#[inline]
fn asym_gaussian(x: f32, center: f32, sigma_low: f32, sigma_high: f32) -> f32 {
    let d = x - center;
    let z = d / if d < 0.0 { sigma_low } else { sigma_high }.max(EPS_F32);
    (-(z * z)).exp()
}

/// Physical 4D auroral emission RGB across altitude (km) and geomagnetic Kp index `[0, 9]`.
pub fn aurora_emission_rgb(altitude_km: f32, solar_kp_index: f32) -> [f32; 3] {
    if !altitude_km.is_finite() || !solar_kp_index.is_finite() || altitude_km <= 0.0 || solar_kp_index <= 0.0 {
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
    fn solar_system_14_body_j2000_ephemeris_sanity() {
        let states = compute_solar_system_ephemeris(J2000_JD);
        assert_eq!(states.len(), 14);
        assert!(states.iter().all(|s| s.position_icrf_m.iter().all(|c| c.is_finite())));
        let get = |b: SolarSystemBody| states.iter().find(|s| s.body == b).unwrap();
        let dm = |a: [f64; 3], b: [f64; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        assert_eq!(get(SolarSystemBody::Sun).position_icrf_m, [0.0; 3]);
        assert!((0.30..=0.47).contains(&get(SolarSystemBody::Mercury).heliocentric_distance_au));
        assert!((0.71..=0.73).contains(&get(SolarSystemBody::Venus).heliocentric_distance_au));
        assert!((0.98..=1.02).contains(&get(SolarSystemBody::Earth).heliocentric_distance_au));
        assert!((356_000.0..=407_000.0).contains(&(dm(get(SolarSystemBody::Moon).position_icrf_m, get(SolarSystemBody::Earth).position_icrf_m) / 1_000.0)));
        assert!((1.38..=1.67).contains(&get(SolarSystemBody::Mars).heliocentric_distance_au));
        assert!((9_200.0..=9_600.0).contains(&(dm(get(SolarSystemBody::Phobos).position_icrf_m, get(SolarSystemBody::Mars).position_icrf_m) / 1_000.0)));
        assert!((23_300.0..=23_600.0).contains(&(dm(get(SolarSystemBody::Deimos).position_icrf_m, get(SolarSystemBody::Mars).position_icrf_m) / 1_000.0)));
        assert!((2.55..=2.99).contains(&get(SolarSystemBody::Ceres).heliocentric_distance_au));
        assert!((4.95..=5.46).contains(&get(SolarSystemBody::Jupiter).heliocentric_distance_au));
        assert!((9.00..=10.10).contains(&get(SolarSystemBody::Saturn).heliocentric_distance_au));
        assert!((18.2..=20.2).contains(&get(SolarSystemBody::Uranus).heliocentric_distance_au));
        assert!((29.7..=30.4).contains(&get(SolarSystemBody::Neptune).heliocentric_distance_au));
        assert!((29.5..=49.5).contains(&get(SolarSystemBody::Pluto).heliocentric_distance_au));
        let earth_q = propagate_body_icrf_m(SolarSystemBody::Earth, J2000_JD + 91.3125);
        assert!(dm(get(SolarSystemBody::Earth).position_icrf_m, earth_q) / AU_M > 1.3);
        assert!(propagate_body_icrf_m(SolarSystemBody::Mars, f64::NAN)[0].is_nan());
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
        let new_m = compute_sun_moon_equatorial(julian_date_from_unix_s(1_704_974_220.0));
        let full_m = compute_sun_moon_equatorial(julian_date_from_unix_s(1_706_205_240.0));
        assert!(new_m.moon_illumination_fraction < 0.02);
        assert!(full_m.moon_illumination_fraction > 0.98);
        assert!((350_000.0..=410_000.0).contains(&full_m.moon_distance_km));
    }

    #[test]
    fn ndvi_hapke_aurora_and_cvd_lenses() {
        assert_eq!(compute_ndvi(0.0, 0.0), 0.0);
        assert_eq!(compute_ndvi(f32::NAN, 0.2), 0.0);
        assert!((compute_ndvi(0.8, 0.2) - 0.6).abs() < 1.0e-6);
        assert_eq!(compute_ndvi(1.2, -0.2), 1.0);
        let full = hapke_lunar_reflectance(0.8, 0.8, 0.0, 0.12);
        let small = hapke_lunar_reflectance(0.8, 0.8, 0.08, 0.12);
        let quarter = hapke_lunar_reflectance(0.8, 0.8, core::f32::consts::FRAC_PI_2, 0.12);
        assert!(full > small && small > quarter && quarter > 0.0);
        assert_eq!(hapke_lunar_reflectance(0.0, 0.8, 0.0, 0.12), 0.0);
        let green = aurora_emission_rgb(112.0, 5.0);
        let red = aurora_emission_rgb(255.0, 5.0);
        assert!(green[1] > green[0] && green[1] > green[2]);
        assert!(red[0] > red[1] && red[0] > red[2]);
        assert_eq!(aurora_emission_rgb(112.0, 0.0), [0.0; 3]);
        for code in 0..=6u32 {
            assert_eq!(DiagnosticLensKind::from_gpu_code(code).unwrap().gpu_code(), code);
        }
        assert_eq!(DiagnosticLensKind::from_gpu_code(99), None);
        assert_eq!(EpistemicMaturityKind::Empirical.cvd_palette_rgb(), okabe_ito_color(3));
        assert!(ndvi_to_cvd_rgb(0.85)[1] > ndvi_to_cvd_rgb(-0.4)[1]);
        assert!(von_mises_stress_rgb(1.2e6, 1.0e6)[0] > von_mises_stress_rgb(0.1e6, 1.0e6)[0]);
    }
}
