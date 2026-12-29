// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Tier-3 CPU reference kernels and GPU-mirrored ABI structs paired with
//! `etalon-render/src/shaders/spectral_stokes_fdtd_4d.wgsl`.
//! Zero heap allocation on hot paths; fail-closed physics validation.

use bytemuck::{Pod, Zeroable};

pub const SS4D_DENOM_EPS: f32 = 1.0e-6;
pub const LAMBDA_MIN_NM: f32 = 380.0;
pub const LAMBDA_MAX_NM: f32 = 780.0;
pub const LAMBDA_SPAN_NM: f32 = 400.0;

/// Differential 4D temporal frame classification matching WGSL `I_FRAME`/`P_FRAME`/`B_FRAME`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Frame4dKind {
    IFrame = 0,
    PFrame = 1,
    BFrame = 2,
}

impl Frame4dKind {
    pub const fn from_u32(v: u32) -> Option<Self> {
        match v { 0 => Some(Self::IFrame), 1 => Some(Self::PFrame), 2 => Some(Self::BFrame), _ => None }
    }
}

/// Result of a 4D I/P/B temporal warp blend evaluation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tw4dIpbResult {
    pub color: [f32; 3], pub history_weight: f32, pub disocclusion: f32, pub frame_kind: Frame4dKind,
}

#[inline]
fn smoothstep_f32(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(SS4D_DENOM_EPS)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Depth consistency weight in `[0, 1]` matching `tw4d_depth_consistency`.
#[inline]
pub fn tw4d_depth_consistency(curr_depth: f32, reproj_depth: f32, rel_threshold: f32) -> f32 {
    if !curr_depth.is_finite() || !reproj_depth.is_finite() || !rel_threshold.is_finite() {
        return 0.0;
    }
    let scale = curr_depth.abs().max(reproj_depth.abs()).max(SS4D_DENOM_EPS);
    let rel_err = (curr_depth - reproj_depth).abs() / scale;
    let thresh = rel_threshold.max(SS4D_DENOM_EPS);
    (1.0 - smoothstep_f32(0.5 * thresh, thresh, rel_err)).clamp(0.0, 1.0)
}

/// Evaluates I/P/B temporal motion-vector reprojection and occlusion-aware blend.
#[allow(clippy::too_many_arguments)]
pub fn tw4d_eval_ipb_blend(
    frame_kind: Frame4dKind, curr_color: [f32; 3], prev_color: [f32; 3], next_color: [f32; 3],
    curr_depth: f32, prev_depth: f32, next_depth: f32, prev_uv_valid: bool, next_uv_valid: bool,
    depth_rel_thresh: f32, b_temporal_alpha: f32, p_history_weight: f32,
) -> Tw4dIpbResult {
    let sc = [curr_color[0].max(0.0), curr_color[1].max(0.0), curr_color[2].max(0.0)];
    if frame_kind == Frame4dKind::IFrame {
        return Tw4dIpbResult { color: sc, history_weight: 0.0, disocclusion: 0.0, frame_kind };
    }
    let c_prev = if prev_uv_valid { tw4d_depth_consistency(curr_depth, prev_depth, depth_rel_thresh) } else { 0.0 };
    let sp = [prev_color[0].max(0.0), prev_color[1].max(0.0), prev_color[2].max(0.0)];
    if frame_kind == Frame4dKind::PFrame {
        let w = p_history_weight.clamp(0.0, 0.98) * c_prev;
        let color = [sc[0] + (sp[0] - sc[0]) * w, sc[1] + (sp[1] - sc[1]) * w, sc[2] + (sp[2] - sc[2]) * w];
        return Tw4dIpbResult { color, history_weight: w, disocclusion: (1.0 - c_prev).clamp(0.0, 1.0), frame_kind };
    }
    let c_next = if next_uv_valid { tw4d_depth_consistency(curr_depth, next_depth, depth_rel_thresh) } else { 0.0 };
    let sn = [next_color[0].max(0.0), next_color[1].max(0.0), next_color[2].max(0.0)];
    let a = b_temporal_alpha.clamp(0.0, 1.0);
    let (wp, wn) = ((1.0 - a) * c_prev, a * c_next);
    let w_sum = wp + wn;
    if w_sum <= SS4D_DENOM_EPS {
        return Tw4dIpbResult { color: sc, history_weight: 0.0, disocclusion: 1.0, frame_kind };
    }
    let bidir = [(sp[0] * wp + sn[0] * wn) / w_sum, (sp[1] * wp + sn[1] * wn) / w_sum, (sp[2] * wp + sn[2] * wn) / w_sum];
    let conf = c_prev.max(c_next);
    let w = p_history_weight.clamp(0.0, 0.98) * conf;
    let color = [sc[0] + (bidir[0] - sc[0]) * w, sc[1] + (bidir[1] - sc[1]) * w, sc[2] + (bidir[2] - sc[2]) * w];
    Tw4dIpbResult { color, history_weight: w, disocclusion: (1.0 - conf).clamp(0.0, 1.0), frame_kind }
}

/// Stokes polarization vector `(I, Q, U, V)`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct StokesVec { pub i: f32, pub q: f32, pub u: f32, pub v: f32 }

impl StokesVec {
    #[inline] pub const fn new(i: f32, q: f32, u: f32, v: f32) -> Self { Self { i, q, u, v } }
    #[inline] pub const fn unpolarized(intensity: f32) -> Self { Self { i: intensity, q: 0.0, u: 0.0, v: 0.0 } }

    /// Physical realizability on the Poincare cone: `I >= 0` and `Q^2+U^2+V^2 <= I^2`.
    #[inline]
    pub fn is_physically_realizable(&self) -> bool {
        if !self.i.is_finite() || !self.q.is_finite() || !self.u.is_finite() || !self.v.is_finite() {
            return false;
        }
        if self.i.abs() > 1.0e18 || self.q.abs() > 1.0e18 || self.u.abs() > 1.0e18 || self.v.abs() > 1.0e18 {
            return false;
        }
        if self.i < 0.0 {
            return false;
        }
        let pol_sq = self.q * self.q + self.u * self.u + self.v * self.v;
        let i_sq = self.i * self.i;
        let tol = 1.0e-5 * i_sq + 1.0e-12;
        pol_sq <= i_sq + tol
    }

    /// Degree of polarization `sqrt(Q^2 + U^2 + V^2) / I` in `[0, 1]`.
    #[inline]
    pub fn degree_of_polarization(&self) -> f32 {
        if !self.i.is_finite() || self.i <= SS4D_DENOM_EPS {
            return 0.0;
        }
        let pol = (self.q * self.q + self.u * self.u + self.v * self.v).max(0.0).sqrt();
        (pol / self.i).clamp(0.0, 1.0)
    }

    /// Projects a drifted Stokes vector back onto the realizable Poincare cone.
    #[inline]
    pub fn clamp_realizable(&self) -> Self {
        let i_val = if self.i.is_finite() { self.i.max(0.0) } else { 0.0 };
        let q = if self.q.is_finite() { self.q } else { 0.0 };
        let u = if self.u.is_finite() { self.u } else { 0.0 };
        let v = if self.v.is_finite() { self.v } else { 0.0 };
        let pol = (q * q + u * u + v * v).max(0.0).sqrt();
        if i_val <= 0.0 || pol <= 0.0 || !pol.is_finite() {
            Self { i: i_val, q: 0.0, u: 0.0, v: 0.0 }
        } else if pol <= i_val {
            Self { i: i_val, q, u, v }
        } else {
            let s = i_val / pol;
            Self { i: i_val, q: q * s, u: u * s, v: v * s }
        }
    }
}

/// Row-major 4x4 Mueller polarization transform matrix (`s_out = M * s_in`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct MuellerMatrix4x4 { pub m: [[f32; 4]; 4] }

impl MuellerMatrix4x4 {
    #[inline]
    pub const fn identity() -> Self {
        Self { m: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]] }
    }

    #[inline]
    pub fn apply(&self, s: &StokesVec) -> StokesVec {
        let v = [s.i, s.q, s.u, s.v];
        let d = |r: &[f32; 4]| r[0] * v[0] + r[1] * v[1] + r[2] * v[2] + r[3] * v[3];
        StokesVec { i: d(&self.m[0]), q: d(&self.m[1]), u: d(&self.m[2]), v: d(&self.m[3]) }
    }

    pub fn multiply(&self, rhs: &Self) -> Self {
        let mut out = [[0.0f32; 4]; 4];
        for r in 0..4 {
            for c in 0..4 {
                out[r][c] = (0..4).fold(0.0, |acc, k| acc + self.m[r][k] * rhs.m[k][c]);
            }
        }
        Self { m: out }
    }
}

/// Ideal linear polarizer oriented at `angle_rad` from horizontal.
pub fn mueller_linear_polarizer(angle_rad: f32) -> MuellerMatrix4x4 {
    let (s, c) = (2.0 * angle_rad).sin_cos();
    MuellerMatrix4x4 {
        m: [[0.5, 0.5 * c, 0.5 * s, 0.0], [0.5 * c, 0.5 * c * c, 0.5 * c * s, 0.0],
            [0.5 * s, 0.5 * c * s, 0.5 * s * s, 0.0], [0.0; 4]],
    }
}

/// Ideal normal-incidence mirror Mueller matrix `diag(1, 1, -1, -1)`.
pub const fn mueller_ideal_mirror() -> MuellerMatrix4x4 {
    MuellerMatrix4x4 {
        m: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0], [0.0, 0.0, 0.0, -1.0]],
    }
}

/// Linear waveplate / retarder at fast-axis `angle_rad` with `retardance_rad`.
pub fn mueller_linear_retarder(angle_rad: f32, retardance_rad: f32) -> MuellerMatrix4x4 {
    let (s2, c2) = (2.0 * angle_rad).sin_cos();
    let (sd, cd) = retardance_rad.sin_cos();
    let c2s2 = c2 * s2 * (1.0 - cd);
    MuellerMatrix4x4 {
        m: [[1.0, 0.0, 0.0, 0.0], [0.0, c2 * c2 + s2 * s2 * cd, c2s2, -s2 * sd],
            [0.0, c2s2, s2 * s2 + c2 * c2 * cd, c2 * sd], [0.0, s2 * sd, -c2 * sd, cd]],
    }
}

/// Circular cross-section flexural rigidity `EI = E * (pi / 4) * r^4`.
#[inline]
pub fn flexural_rigidity_ei(youngs_modulus_pa: f32, radius_m: f32) -> f32 {
    let e = youngs_modulus_pa.max(0.0);
    let r = radius_m.max(0.0);
    let r2 = r * r;
    e * core::f32::consts::FRAC_PI_4 * r2 * r2
}

/// Total harmonic oscillator Hamiltonian `H(q, p) = p^2 / (2m) + 0.5 * k * q^2`.
#[inline]
pub fn hamiltonian_harmonic_energy(q: f32, p: f32, m: f32, k: f32) -> f32 {
    let m_safe = m.max(SS4D_DENOM_EPS);
    let k_safe = k.max(0.0);
    0.5 * (p * p) / m_safe + 0.5 * k_safe * (q * q)
}

/// Symplectic Stormer-Verlet (Kick-Drift-Kick) step preserving phase-space volume.
#[inline]
pub fn stormer_verlet_step(q: f32, p: f32, m: f32, k: f32, dt: f32) -> (f32, f32) {
    let m_safe = m.max(SS4D_DENOM_EPS);
    let k_safe = k.max(0.0);
    let p_half = p - 0.5 * dt * k_safe * q;
    let q_next = q + dt * (p_half / m_safe);
    let p_next = p_half - 0.5 * dt * k_safe * q_next;
    (q_next, p_next)
}

/// Classical wind-advected acoustic Doppler shift:
/// `f_obs = f_src * (c_eff + v_listener) / (c_eff - v_source)` where `c_eff = c_sound + wind_along_ray`.
/// Positive `v_listener` / `v_source` denote approaching motion. Fails closed on supersonic / invalid input.
pub fn acoustic_doppler_shift_hz(
    f_src: f32, c_sound: f32, wind_along_ray: f32, v_listener: f32, v_source: f32,
) -> Result<f32, &'static str> {
    if ![f_src, c_sound, wind_along_ray, v_listener, v_source].into_iter().all(f32::is_finite) {
        return Err("non-finite Doppler input");
    }
    if f_src < 0.0 || c_sound <= 0.0 {
        return Err("negative frequency or non-positive sound speed");
    }
    let c_eff = c_sound + wind_along_ray;
    if c_eff <= SS4D_DENOM_EPS {
        return Err("effective wind-advected sound speed is non-positive");
    }
    let denom = c_eff - v_source;
    if denom <= SS4D_DENOM_EPS {
        return Err("supersonic source or zero Doppler denominator");
    }
    let numer = c_eff + v_listener;
    if numer < 0.0 {
        return Err("listener receding faster than effective sound speed");
    }
    Ok(f_src * (numer / denom))
}

/// 4-band hero-wavelength sample stratified equidistantly across `380..=780 nm`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct HeroWavelengthSample4 {
    pub wavelengths_nm: [f32; 4],
}

impl HeroWavelengthSample4 {
    pub fn select_hero_wavelengths(u01: f32) -> Self {
        let wrap = |x: f32| x - x.floor();
        let base = if u01.is_finite() { wrap(u01) } else { 0.0 };
        Self {
            wavelengths_nm: [
                LAMBDA_MIN_NM + wrap(base) * LAMBDA_SPAN_NM,
                LAMBDA_MIN_NM + wrap(base + 0.25) * LAMBDA_SPAN_NM,
                LAMBDA_MIN_NM + wrap(base + 0.50) * LAMBDA_SPAN_NM,
                LAMBDA_MIN_NM + wrap(base + 0.75) * LAMBDA_SPAN_NM,
            ],
        }
    }

    pub fn mis_weights_all(pdfs: [f32; 4]) -> [f32; 4] {
        let p = [pdfs[0].max(0.0), pdfs[1].max(0.0), pdfs[2].max(0.0), pdfs[3].max(0.0)];
        let sum = p[0] + p[1] + p[2] + p[3];
        if !sum.is_finite() || sum <= SS4D_DENOM_EPS {
            return [0.0; 4];
        }
        [p[0] / sum, p[1] / sum, p[2] / sum, p[3] / sum]
    }

    pub fn mis_weight_hero(pdfs: [f32; 4]) -> f32 {
        Self::mis_weights_all(pdfs)[0]
    }
}

/// Exact Courant-Friedrichs-Lewy number `c_max * dt_s * sqrt(dims) / dx_m`.
pub fn fdtd_cfl_number(c_max: f32, dt_s: f32, dx_m: f32, dims: u32) -> Result<f32, &'static str> {
    if !c_max.is_finite() || !dt_s.is_finite() || !dx_m.is_finite() {
        return Err("non-finite CFL parameter");
    }
    if c_max < 0.0 || dt_s < 0.0 || dx_m <= 0.0 || dims == 0 {
        return Err("invalid CFL parameter domain");
    }
    Ok(c_max * dt_s * (dims as f32).sqrt() / dx_m)
}

/// Exact Courant-Friedrichs-Lewy stability check: `c_max * dt * sqrt(dims) / dx <= 1.0`.
/// Fails closed to `false` on invalid or non-finite parameters.
#[inline]
pub fn fdtd_cfl_stable(c_max: f32, dt_s: f32, dx_m: f32, dims: u32) -> bool {
    matches!(fdtd_cfl_number(c_max, dt_s, dx_m, dims), Ok(cfl) if cfl <= 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stokes_realizability_and_polarizer_attenuation() {
        let unpol = StokesVec::unpolarized(2.0);
        assert!(unpol.is_physically_realizable());
        assert!(unpol.degree_of_polarization().abs() < 1e-6);

        let unphysical = StokesVec::new(1.0, 0.8, 0.8, 0.0);
        assert!(!unphysical.is_physically_realizable());
        assert!(unphysical.clamp_realizable().is_physically_realizable());
        assert!(!StokesVec::new(-0.5, 0.0, 0.0, 0.0).is_physically_realizable());
        assert!(!StokesVec::new(0.001, 0.003, 0.0, 0.0).is_physically_realizable());
        assert!(!StokesVec::new(f32::INFINITY, 0.0, 0.0, 0.0).is_physically_realizable());
        assert_eq!(StokesVec::new(0.0, 0.5, 0.0, 0.0).clamp_realizable(), StokesVec::unpolarized(0.0));

        let h_pol = mueller_linear_polarizer(0.0);
        let out = h_pol.apply(&unpol);
        assert!((out.i - 0.5 * unpol.i).abs() < 1e-5);
        assert!((out.q - 0.5 * unpol.i).abs() < 1e-5);
        assert!((out.degree_of_polarization() - 1.0).abs() < 1e-5);

        // Crossed polarizers extinguish completely.
        let v_pol = mueller_linear_polarizer(core::f32::consts::FRAC_PI_2);
        let blocked = v_pol.apply(&out);
        assert!(blocked.i.abs() < 1e-5);

        // Mirror flips U and V handedness; quarter-wave converts linear to circular.
        let lin45 = StokesVec::new(1.0, 0.0, 1.0, 0.0);
        let refl = mueller_ideal_mirror().apply(&lin45);
        assert!((refl.u + 1.0).abs() < 1e-5);
        let qwp = mueller_linear_retarder(0.0, core::f32::consts::FRAC_PI_2);
        let circ = qwp.apply(&lin45);
        assert!(circ.is_physically_realizable());
        assert!((circ.v.abs() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn hamiltonian_stormer_verlet_energy_conservation_1000_steps() {
        let (m, k, dt) = (1.5_f32, 4.0_f32, 0.05_f32);
        let (mut q, mut p) = (1.0_f32, 0.25_f32);
        let e0 = hamiltonian_harmonic_energy(q, p, m, k);
        let mut max_rel_drift = 0.0_f32;
        for _ in 0..1_000 {
            (q, p) = stormer_verlet_step(q, p, m, k, dt);
            let e = hamiltonian_harmonic_energy(q, p, m, k);
            max_rel_drift = max_rel_drift.max((e - e0).abs() / e0);
        }
        assert!(max_rel_drift < 0.005, "excessive energy drift: {max_rel_drift}");
        // Verify EI ~ r^4 scaling.
        let ei1 = flexural_rigidity_ei(2.0e9, 0.01);
        let ei2 = flexural_rigidity_ei(2.0e9, 0.02);
        assert!(((ei2 / ei1) - 16.0).abs() < 1e-3);
    }

    #[test]
    fn acoustic_doppler_ordering_and_fail_closed_guards() {
        let f0 = 440.0_f32;
        let c = 343.0_f32;
        let approaching = acoustic_doppler_shift_hz(f0, c, 0.0, 0.0, 34.3).unwrap();
        let stationary = acoustic_doppler_shift_hz(f0, c, 0.0, 0.0, 0.0).unwrap();
        let receding = acoustic_doppler_shift_hz(f0, c, 0.0, 0.0, -34.3).unwrap();
        assert!(approaching > stationary && stationary > receding);
        assert!((stationary - f0).abs() < 1e-5);
        assert!(acoustic_doppler_shift_hz(f0, c, 0.0, 0.0, c).is_err());
        assert!(acoustic_doppler_shift_hz(f0, c, 0.0, 0.0, c + 50.0).is_err());
        assert!(acoustic_doppler_shift_hz(f0, c, -c, 0.0, 0.0).is_err());
        assert!(acoustic_doppler_shift_hz(f0, 0.0, 0.0, 0.0, 0.0).is_err());
        assert!(acoustic_doppler_shift_hz(f32::NAN, c, 0.0, 0.0, 0.0).is_err());
    }

    #[test]
    fn hero_wavelength_stratification_and_mis() {
        let hw = HeroWavelengthSample4::select_hero_wavelengths(0.3);
        for &lam in &hw.wavelengths_nm {
            assert!((LAMBDA_MIN_NM..=LAMBDA_MAX_NM).contains(&lam));
        }
        // Adjacent samples are spaced by 100 nm modulo 400 nm.
        for j in 0..3 {
            let d = (hw.wavelengths_nm[j + 1] - hw.wavelengths_nm[j] + LAMBDA_SPAN_NM) % LAMBDA_SPAN_NM;
            assert!((d - 100.0).abs() < 1e-4, "spacing {d}");
        }
        let weights = HeroWavelengthSample4::mis_weights_all([0.5, 0.25, 0.15, 0.10]);
        let sum: f32 = weights.iter().sum();
        assert!((sum - 1.0).abs() < 1e-6);
        assert!((HeroWavelengthSample4::mis_weight_hero([0.5, 0.25, 0.15, 0.10]) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn fdtd_cfl_stability_boundaries_and_ipb_blend() {
        assert!(fdtd_cfl_stable(343.0, 0.001, 1.0, 3));
        assert!(!fdtd_cfl_stable(343.0, 0.002, 1.0, 3));
        assert!(!fdtd_cfl_stable(343.0, 0.001, 0.0, 3));
        assert!(!fdtd_cfl_stable(343.0, 0.001, 1.0, 0));
        assert!(!fdtd_cfl_stable(f32::INFINITY, 0.001, 1.0, 3));

        let i_res = tw4d_eval_ipb_blend(
            Frame4dKind::IFrame, [1.0, 0.0, 0.0], [0.0; 3], [0.0; 3],
            1.0, 1.0, 1.0, true, true, 0.05, 0.5, 0.8,
        );
        assert_eq!(i_res.history_weight, 0.0);
        let b_res = tw4d_eval_ipb_blend(
            Frame4dKind::BFrame, [0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0],
            5.0, 5.0, 5.0, true, true, 0.05, 0.5, 0.9,
        );
        assert!(b_res.color[0] > 0.4 && b_res.color[2] > 0.4);
    }
}
