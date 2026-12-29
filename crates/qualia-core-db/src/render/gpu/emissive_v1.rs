// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Emissive Lighting v1 (H0-H3): QUDT nits/Kelvin/spectral conversion,
//! photosensitivity-clamped curves, 80-byte `LtcAreaEmitterGpu` records matching
//! `SceneLight` (`5 x vec4<f32>`), and bounded extraction with `AppearanceOnly` default.

use bytemuck::{Pod, Zeroable};

pub const EV100_WHITE_NITS: f32 = 100.0;
pub const CIE_PHOTOPIC_KM_LM_PER_W: f32 = 683.0;
pub const MIN_BLACKBODY_KELVIN: f32 = 1_000.0;
pub const MAX_BLACKBODY_KELVIN: f32 = 20_000.0;
pub const MAX_SAFE_STROBE_HZ: f32 = 2.95;
pub const MAX_REDUCED_MOTION_HZ: f32 = 1.0;
pub const LTC_AUTO_DEMOTE_FLUX_THRESHOLD: f32 = 0.05;
pub const LTC_CAP_H0: usize = 2;
pub const LTC_CAP_H1: usize = 3;
pub const LTC_CAP_H2: usize = 4;
pub const LTC_CAP_H3_PLUS: usize = 12;
pub const LIGHT_TYPE_LTC_RECT: f32 = 3.0;
pub const LIGHT_TYPE_LTC_DISK: f32 = 4.0;
pub const LIGHT_TYPE_LTC_TUBE: f32 = 6.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum EmissiveUnit {
    Nits,
    Kelvin,
    SpectralEmf,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum EmissiveRoleV1 {
    #[default]
    AppearanceOnly = 0,
    DirectLtc = 1,
    GiOnly = 2,
    FullCoupled = 3,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum EmissiveShapeKind {
    Rect = 0,
    Disk = 1,
    Tube = 2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum EmissiveCurveKind {
    Constant,
    FireFlicker,
    Pulse,
    LightningDecay,
    BioluminescentWave,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum EmissiveHardwareTier {
    #[default]
    H0,
    H1,
    H2,
    H3Plus,
}

impl EmissiveHardwareTier {
    pub const fn max_ltc_emitters(self) -> usize {
        match self {
            Self::H0 => LTC_CAP_H0,
            Self::H1 => LTC_CAP_H1,
            Self::H2 => LTC_CAP_H2,
            Self::H3Plus => LTC_CAP_H3_PLUS,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EmissiveValidationError {
    NonFiniteValue,
    NegativeValue,
    InvalidTintRgb,
    KelvinOutOfRange,
}

/// 80-byte (`5 x vec4<f32>`) GPU record matching `SceneLight` in `terrain.wgsl`/`mesh.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct LtcAreaEmitterGpu {
    pub position_radius: [f32; 4],
    pub color_intensity: [f32; 4],
    pub direction_type: [f32; 4],
    pub shape_or_cone: [f32; 4],
    pub area_bitangent_height: [f32; 4],
}

const _: [(); 80] = [(); std::mem::size_of::<LtcAreaEmitterGpu>()];

impl LtcAreaEmitterGpu {
    pub fn as_scene_light_words(&self) -> [[f32; 4]; 5] {
        [
            self.position_radius,
            self.color_intensity,
            self.direction_type,
            self.shape_or_cone,
            self.area_bitangent_height,
        ]
    }
}

/// 64-byte (`4 x vec4<f32>`) emissive card routed to DDGI probe updates.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct DdgiEmissiveCard {
    pub center_area: [f32; 4],
    pub normal_radius: [f32; 4],
    pub radiance_power: [f32; 4],
    pub shape_meta: [f32; 4],
}

const _: [(); 64] = [(); std::mem::size_of::<DdgiEmissiveCard>()];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmissiveSubmeshCandidate {
    pub center: [f32; 3],
    pub normal: [f32; 3],
    pub tangent_u: [f32; 3],
    pub half_width: f32,
    pub half_height: f32,
    pub influence_radius: f32,
    pub camera_distance_m: f32,
    pub shape: EmissiveShapeKind,
    pub role: EmissiveRoleV1,
    pub unit: EmissiveUnit,
    pub value: f32,
    pub tint_rgb: [f32; 3],
    pub curve: EmissiveCurveKind,
    pub curve_hz: f32,
    pub time_s: f32,
}

impl Default for EmissiveSubmeshCandidate {
    fn default() -> Self {
        Self {
            center: [0.0; 3],
            normal: [0.0, -1.0, 0.0],
            tangent_u: [1.0, 0.0, 0.0],
            half_width: 0.5,
            half_height: 0.5,
            influence_radius: 8.0,
            camera_distance_m: 4.0,
            shape: EmissiveShapeKind::Rect,
            role: EmissiveRoleV1::AppearanceOnly,
            unit: EmissiveUnit::Nits,
            value: 100.0,
            tint_rgb: [1.0; 3],
            curve: EmissiveCurveKind::Constant,
            curve_hz: 0.5,
            time_s: 0.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmissiveExtractionReport {
    pub tier: EmissiveHardwareTier,
    pub ltc_cap: usize,
    pub total_candidates: usize,
    pub skipped_appearance_only: usize,
    pub auto_demoted_low_flux: usize,
    pub demoted_invalid: usize,
    pub capped_to_ddgi: usize,
    pub gi_only_cards: usize,
    pub ddgi_cards: Vec<DdgiEmissiveCard>,
}

/// Planckian locus fit across `1000..=20000 K` -> luminance-normalized linear RGB.
pub fn kelvin_to_linear_rgb(temp_k: f32) -> [f32; 3] {
    if !temp_k.is_finite() || temp_k <= 0.0 {
        return [0.0; 3];
    }
    let t = temp_k.clamp(MIN_BLACKBODY_KELVIN, MAX_BLACKBODY_KELVIN);
    let ts = t.max(1667.0);
    let (it, it2, it3) = (1.0 / ts, 1.0 / (ts * ts), 1.0 / (ts * ts * ts));
    let x = if ts <= 4000.0 {
        -0.266_123_9e9 * it3 - 0.234_358_9e6 * it2 + 0.877_695_6e3 * it + 0.179_910
    } else {
        -3.025_846_9e9 * it3 + 2.107_037_9e6 * it2 + 0.222_634_7e3 * it + 0.240_390
    };
    let (x2, x3) = (x * x, x * x * x);
    let y = if ts <= 2222.0 {
        -1.106_381_4 * x3 - 1.348_110_20 * x2 + 2.185_558_32 * x - 0.202_196_83
    } else if ts <= 4000.0 {
        -0.954_947_6 * x3 - 1.374_185_93 * x2 + 2.091_370_15 * x - 0.167_488_67
    } else {
        3.081_758_0 * x3 - 5.873_386_70 * x2 + 3.751_129_97 * x - 0.370_014_83
    }
    .max(1.0e-4);
    let (bx, bz) = (x / y, (1.0 - x - y) / y);
    let kang = normalize_luma([
        (3.2406 * bx - 1.5372 - 0.4986 * bz).max(0.0),
        (-0.9689 * bx + 1.8758 + 0.0415 * bz).max(0.0),
        (0.0557 * bx - 0.2040 + 1.0570 * bz).max(0.0),
    ]);
    if t >= 1667.0 {
        return kang;
    }
    let wl = [0.645_f32, 0.545_f32, 0.455_f32];
    let mut pr = [0.0_f32; 3];
    for i in 0..3 {
        let bt = 1.0 / ((14_387.77 / (wl[i] * t)).clamp(0.05, 40.0).exp() - 1.0).max(1.0e-6);
        let br = 1.0 / ((14_387.77 / (wl[i] * 6504.0)).clamp(0.05, 40.0).exp() - 1.0).max(1.0e-6);
        pr[i] = (bt / br.max(1.0e-6)).max(0.0);
    }
    let pl = normalize_luma(pr);
    let u = ((t - MIN_BLACKBODY_KELVIN) / (1667.0 - MIN_BLACKBODY_KELVIN)).clamp(0.0, 1.0);
    let s = u * u * (3.0 - 2.0 * u);
    [pl[0] + (kang[0] - pl[0]) * s, pl[1] + (kang[1] - pl[1]) * s, pl[2] + (kang[2] - pl[2]) * s]
}

/// Checked QUDT emission conversion to linear EV100 scene radiance.
pub fn try_qudt_emission_to_ev100_radiance(
    unit: EmissiveUnit,
    value: f32,
    tint_rgb: [f32; 3],
) -> Result<[f32; 3], EmissiveValidationError> {
    if !value.is_finite() {
        return Err(EmissiveValidationError::NonFiniteValue);
    }
    if value < 0.0 {
        return Err(EmissiveValidationError::NegativeValue);
    }
    if tint_rgb.iter().any(|c| !c.is_finite() || *c < 0.0) {
        return Err(EmissiveValidationError::InvalidTintRgb);
    }
    match unit {
        EmissiveUnit::Nits => {
            let s = value / EV100_WHITE_NITS;
            Ok([tint_rgb[0] * s, tint_rgb[1] * s, tint_rgb[2] * s])
        }
        EmissiveUnit::Kelvin => {
            if !(MIN_BLACKBODY_KELVIN..=MAX_BLACKBODY_KELVIN).contains(&value) {
                return Err(EmissiveValidationError::KelvinOutOfRange);
            }
            let bb = kelvin_to_linear_rgb(value);
            Ok([bb[0] * tint_rgb[0], bb[1] * tint_rgb[1], bb[2] * tint_rgb[2]])
        }
        EmissiveUnit::SpectralEmf => {
            let s = value * (CIE_PHOTOPIC_KM_LM_PER_W / (std::f32::consts::PI * EV100_WHITE_NITS));
            Ok([tint_rgb[0] * s, tint_rgb[1] * s, tint_rgb[2] * s])
        }
    }
}

/// Converts QUDT emission parameters to EV100 radiance, failing closed to `[0.0; 3]`.
pub fn qudt_emission_to_ev100_radiance(unit: EmissiveUnit, value: f32, tint_rgb: [f32; 3]) -> [f32; 3] {
    try_qudt_emission_to_ev100_radiance(unit, value, tint_rgb).unwrap_or([0.0; 3])
}

/// Deterministic curve clamped to `OUT-05` (`<= 2.95 Hz`) and `reduced_motion` (`<= 1.0 Hz`).
pub fn eval_emissive_curve(kind: EmissiveCurveKind, time_s: f32, base_hz: f32, reduced_motion: bool) -> f32 {
    if !time_s.is_finite() || !base_hz.is_finite() || base_hz <= 0.0 {
        return 1.0;
    }
    let t = time_s.max(0.0);
    let hz = base_hz.clamp(0.0, if reduced_motion { MAX_REDUCED_MOTION_HZ } else { MAX_SAFE_STROBE_HZ });
    let w = std::f32::consts::TAU * hz;
    match kind {
        EmissiveCurveKind::Constant => 1.0,
        EmissiveCurveKind::FireFlicker => {
            let v = (0.72 + 0.16 * (w * t).sin() + 0.08 * (2.13 * w * t + 1.1).sin() + 0.04 * (3.07 * w * t + 2.4).cos()).clamp(0.35, 1.0);
            if reduced_motion { 0.85 + 0.15 * v } else { v }
        }
        EmissiveCurveKind::Pulse => {
            let wave = 0.5 + 0.5 * (w * t).cos();
            if reduced_motion { 0.55 + 0.45 * wave } else { 0.25 + 0.75 * wave }
        }
        EmissiveCurveKind::LightningDecay => {
            let p = (t * hz).fract();
            let v = ((p / 0.03).clamp(0.0, 1.0) * (-6.0 * (p - 0.03).max(0.0)).exp()).clamp(0.0, 1.0);
            if reduced_motion { 0.4 + 0.6 * v } else { v }
        }
        EmissiveCurveKind::BioluminescentWave => {
            let s = 0.5 + 0.5 * (w * t).sin();
            (0.35 + 0.65 * s * s).clamp(0.0, 1.0)
        }
    }
}

/// Extracts capped LTC area emitters and DDGI cards with `AppearanceOnly` default,
/// `2/3/4` LTC caps on `H0/H1/H2`, and `L * A / d^2 < 0.05` automatic demotion.
pub fn extract_ltc_emitters_from_submeshes(
    candidates: &[EmissiveSubmeshCandidate],
    tier: EmissiveHardwareTier,
    reduced_motion: bool,
) -> (Vec<LtcAreaEmitterGpu>, EmissiveExtractionReport) {
    let ltc_cap = tier.max_ltc_emitters();
    let mut report = EmissiveExtractionReport {
        tier,
        ltc_cap,
        total_candidates: candidates.len(),
        ..Default::default()
    };
    let mut scored = Vec::new();
    for (idx, c) in candidates.iter().enumerate() {
        if c.role == EmissiveRoleV1::AppearanceOnly {
            report.skipped_appearance_only += 1;
            continue;
        }
        let geom_ok = is_finite3(c.center) && is_finite3(c.normal) && is_finite3(c.tangent_u)
            && c.half_width.is_finite() && c.half_height.is_finite()
            && c.influence_radius.is_finite() && c.camera_distance_m.is_finite()
            && c.half_width > 0.0 && c.half_height > 0.0 && c.influence_radius > 0.0;
        if !geom_ok {
            report.demoted_invalid += 1;
            continue;
        }
        let Ok(base) = try_qudt_emission_to_ev100_radiance(c.unit, c.value, c.tint_rgb) else {
            report.demoted_invalid += 1;
            continue;
        };
        let cm = eval_emissive_curve(c.curve, c.time_s, c.curve_hz, reduced_motion);
        let rad = [base[0] * cm, base[1] * cm, base[2] * cm];
        let lum = luminance(rad);
        if lum <= 1.0e-6 {
            report.demoted_invalid += 1;
            continue;
        }
        let area = match c.shape {
            EmissiveShapeKind::Rect => 4.0 * c.half_width * c.half_height,
            EmissiveShapeKind::Disk => std::f32::consts::PI * c.half_width * c.half_width,
            EmissiveShapeKind::Tube => 4.0 * std::f32::consts::PI * c.half_width * c.half_height,
        };
        let flux = lum * area;
        let d = c.camera_distance_m.max(0.5);
        let metric = flux / (d * d);
        let n = normalize3(c.normal, [0.0, -1.0, 0.0]);
        let u = ortho_tangent(n, c.tangent_u);
        let v = normalize3(cross3(n, u), [0.0, 0.0, 1.0]);
        let card = DdgiEmissiveCard {
            center_area: [c.center[0], c.center[1], c.center[2], area],
            normal_radius: [n[0], n[1], n[2], c.influence_radius.max(0.1)],
            radiance_power: [rad[0], rad[1], rad[2], flux],
            shape_meta: [c.shape as u32 as f32, c.half_width, c.half_height, c.role as u32 as f32],
        };
        if c.role == EmissiveRoleV1::GiOnly {
            report.gi_only_cards += 1;
            report.ddgi_cards.push(card);
            continue;
        }
        if metric < LTC_AUTO_DEMOTE_FLUX_THRESHOLD {
            report.auto_demoted_low_flux += 1;
            if c.role == EmissiveRoleV1::FullCoupled {
                report.ddgi_cards.push(card);
            }
            continue;
        }
        let ltype = match c.shape {
            EmissiveShapeKind::Rect => LIGHT_TYPE_LTC_RECT,
            EmissiveShapeKind::Disk => LIGHT_TYPE_LTC_DISK,
            EmissiveShapeKind::Tube => LIGHT_TYPE_LTC_TUBE,
        };
        let gpu = LtcAreaEmitterGpu {
            position_radius: [c.center[0], c.center[1], c.center[2], c.influence_radius.max(0.1)],
            color_intensity: [rad[0] / lum, rad[1] / lum, rad[2] / lum, lum],
            direction_type: [n[0], n[1], n[2], ltype],
            shape_or_cone: [u[0], u[1], u[2], c.half_width.max(0.02)],
            area_bitangent_height: [v[0], v[1], v[2], c.half_height.max(0.02)],
        };
        scored.push((metric, idx, gpu, card, c.role == EmissiveRoleV1::FullCoupled));
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut out = Vec::with_capacity(scored.len().min(ltc_cap));
    for (rank, (_, _, gpu, card, full)) in scored.into_iter().enumerate() {
        if rank < ltc_cap {
            out.push(gpu);
            if full {
                report.ddgi_cards.push(card);
            }
        } else {
            report.capped_to_ddgi += 1;
            report.ddgi_cards.push(card);
        }
    }
    (out, report)
}

fn luminance(rgb: [f32; 3]) -> f32 { 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2] }
fn normalize_luma(rgb: [f32; 3]) -> [f32; 3] { let l = luminance(rgb).max(1.0e-4); [rgb[0] / l, rgb[1] / l, rgb[2] / l] }
fn is_finite3(v: [f32; 3]) -> bool { v[0].is_finite() && v[1].is_finite() && v[2].is_finite() }
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn normalize3(v: [f32; 3], fb: [f32; 3]) -> [f32; 3] {
    let m2 = dot3(v, v);
    if m2 > 1.0e-10 && m2.is_finite() { let inv = m2.sqrt().recip(); [v[0] * inv, v[1] * inv, v[2] * inv] } else { fb }
}
fn ortho_tangent(n: [f32; 3], u: [f32; 3]) -> [f32; 3] {
    let d = dot3(u, n);
    let fb = if n[0].abs() > 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    normalize3([u[0] - n[0] * d, u[1] - n[1] * d, u[2] - n[2] * d], normalize3(cross3(fb, n), [1.0, 0.0, 0.0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_only_default_skipped() {
        assert_eq!(EmissiveRoleV1::default(), EmissiveRoleV1::AppearanceOnly);
        let (ltc, r) = extract_ltc_emitters_from_submeshes(&[EmissiveSubmeshCandidate::default()], EmissiveHardwareTier::H2, false);
        assert!(ltc.is_empty() && r.skipped_appearance_only == 1 && r.ddgi_cards.is_empty());
    }

    #[test]
    fn h0_h1_h2_caps_and_ddgi_routing() {
        let cands: Vec<_> = (0..6).map(|i| EmissiveSubmeshCandidate {
            role: if i == 5 { EmissiveRoleV1::FullCoupled } else { EmissiveRoleV1::DirectLtc },
            value: 400.0 + i as f32 * 100.0,
            camera_distance_m: 2.0,
            shape: match i % 3 { 0 => EmissiveShapeKind::Rect, 1 => EmissiveShapeKind::Disk, _ => EmissiveShapeKind::Tube },
            ..Default::default()
        }).collect();
        for (tier, cap) in [(EmissiveHardwareTier::H0, 2), (EmissiveHardwareTier::H1, 3), (EmissiveHardwareTier::H2, 4)] {
            let (ltc, r) = extract_ltc_emitters_from_submeshes(&cands, tier, false);
            assert_eq!(ltc.len(), cap);
            assert_eq!(r.capped_to_ddgi, cands.len() - cap);
            assert_eq!(r.ddgi_cards.len(), cands.len() - cap + 1);
        }
        let gi = EmissiveSubmeshCandidate { role: EmissiveRoleV1::GiOnly, value: 300.0, ..Default::default() };
        let (ltc, r) = extract_ltc_emitters_from_submeshes(&[gi], EmissiveHardwareTier::H0, false);
        assert!(ltc.is_empty() && r.gi_only_cards == 1 && r.ddgi_cards.len() == 1);
    }

    #[test]
    fn kelvin_chromaticity_and_fail_closed_validation() {
        let warm = qudt_emission_to_ev100_radiance(EmissiveUnit::Kelvin, 1800.0, [1.0; 3]);
        let cool = qudt_emission_to_ev100_radiance(EmissiveUnit::Kelvin, 12000.0, [1.0; 3]);
        assert!(warm[0] > warm[2] && cool[2] > cool[0]);
        assert!(qudt_emission_to_ev100_radiance(EmissiveUnit::SpectralEmf, 2.0, [1.0; 3])[0] > 0.0);
        for bad in [f32::NAN, f32::INFINITY, -1.0] {
            assert_eq!(qudt_emission_to_ev100_radiance(EmissiveUnit::Nits, bad, [1.0; 3]), [0.0; 3]);
        }
        assert_eq!(qudt_emission_to_ev100_radiance(EmissiveUnit::Kelvin, 500.0, [1.0; 3]), [0.0; 3]);
    }

    #[test]
    fn curve_out05_reduced_motion_and_layout() {
        assert_eq!(std::mem::size_of::<LtcAreaEmitterGpu>(), 80);
        assert_eq!(std::mem::size_of::<DdgiEmissiveCard>(), 64);
        assert_eq!(eval_emissive_curve(EmissiveCurveKind::Constant, 3.0, 2.0, false), 1.0);
        assert_eq!(eval_emissive_curve(EmissiveCurveKind::Pulse, 0.25, 25.0, false), eval_emissive_curve(EmissiveCurveKind::Pulse, 0.25, MAX_SAFE_STROBE_HZ, false));
        assert_eq!(eval_emissive_curve(EmissiveCurveKind::LightningDecay, 0.25, 12.0, true), eval_emissive_curve(EmissiveCurveKind::LightningDecay, 0.25, MAX_REDUCED_MOTION_HZ, true));
        assert!((0.0..=1.0).contains(&eval_emissive_curve(EmissiveCurveKind::FireFlicker, 1.3, 1.2, false)));
        assert!((0.0..=1.0).contains(&eval_emissive_curve(EmissiveCurveKind::BioluminescentWave, 0.7, 0.8, false)));
        let dim = EmissiveSubmeshCandidate { role: EmissiveRoleV1::DirectLtc, value: 10.0, half_width: 0.1, half_height: 0.1, camera_distance_m: 10.0, ..Default::default() };
        let (ltc, r) = extract_ltc_emitters_from_submeshes(&[dim], EmissiveHardwareTier::H2, false);
        assert!(ltc.is_empty() && r.auto_demoted_low_flux == 1);
    }
}
