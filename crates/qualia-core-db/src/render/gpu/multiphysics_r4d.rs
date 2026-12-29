// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! R4-D closed-loop `thermal_emf` radiative-to-thermal feedback and CPU reference
//! kernels matching `orographic_geology_pyro.wgsl`. Zero heap allocation on hot paths.

use bytemuck::{Pod, Zeroable};

pub const STEFAN_BOLTZMANN_W_M2_K4: f32 = 5.670_374_4e-8;
pub const GRAVITY_M_S2: f32 = 9.806_65;
pub const PLANCK_C1: f32 = 1.191_043e8;
pub const PLANCK_C2: f32 = 14_387.769;
pub const PLANCK_MIN_TEMP_K: f32 = 1_000.0;
pub const PLANCK_MAX_TEMP_K: f32 = 6_000.0;
pub const PYRO_IGNITION_TEMP_K: f32 = 573.0;
pub const PYRO_CHAR_TEMP_K: f32 = 700.0;
pub const LWIR_CENTER_WAVELENGTH_UM: f32 = 10.5;
pub const CONSERVATION_EPS: f32 = 1.0e-5;

/// Solid-fuel pyrolysis char state machine matching `OGP_PYRO_*` in WGSL.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PyrolysisState {
    MoistureDry = 0,
    Outgas = 1,
    IncandescentChar = 2,
    Ash = 3,
}

impl PyrolysisState {
    pub const fn from_u32(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::MoistureDry),
            1 => Some(Self::Outgas),
            2 => Some(Self::IncandescentChar),
            3 => Some(Self::Ash),
            _ => None,
        }
    }
}

/// Kirchhoff spectral energy partition satisfying `rho + tau + alpha == 1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpticalEnergyPartition {
    pub rho: f32,
    pub tau: f32,
    pub alpha: f32,
}

impl OpticalEnergyPartition {
    #[inline]
    pub fn kirchhoff_absorptivity(rho: f32, tau: f32) -> f32 {
        (1.0 - rho.max(0.0) - tau.max(0.0)).clamp(0.0, 1.0)
    }

    pub fn from_rho_tau(rho: f32, tau: f32) -> Result<Self, &'static str> {
        if !rho.is_finite() || !tau.is_finite() {
            return Err("non-finite optical reflectance or transmittance");
        }
        if rho < 0.0 || tau < 0.0 {
            return Err("negative optical reflectance or transmittance");
        }
        if rho + tau > 1.0 + CONSERVATION_EPS {
            return Err("kirchhoff violation: rho + tau exceeds 1.0");
        }
        let r = rho.min(1.0);
        let t = tau.min(1.0 - r);
        Ok(Self { rho: r, tau: t, alpha: Self::kirchhoff_absorptivity(r, t) })
    }

    #[inline]
    pub fn total(&self) -> f32 { self.rho + self.tau + self.alpha }

    #[inline]
    pub fn is_conserved(&self, tol: f32) -> bool { (self.total() - 1.0).abs() <= tol }
}

/// 48-byte GPU/CPU mirror of `PyroThermalCell` in `orographic_geology_pyro.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct PyroThermalCellGpu {
    pub temp_k: f32,
    pub moisture: f32,
    pub fuel_mass: f32,
    pub char_fraction: f32,
    pub ash_fraction: f32,
    pub heat_capacity_j_kg_k: f32,
    pub emissivity_lwir: f32,
    pub pyro_state: u32,
    pub rho_refl: f32,
    pub tau_trans: f32,
    pub incident_flux_w_m2: f32,
    pub ember_intensity: f32,
}

const _: () = assert!(core::mem::size_of::<PyroThermalCellGpu>() == 48);

/// Result of one closed-loop `thermal_emf` radiative-to-thermal feedback step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThermalFeedbackStepResult {
    pub cell: PyroThermalCellGpu,
    pub delta_temp_k: f32,
    pub lwir_radiance_w_m2_sr_um: f32,
    pub buoyancy_updraft_m_s: f32,
    pub net_flux_w_m2: f32,
    pub optical_partition: OpticalEnergyPartition,
}

#[inline]
fn pow4_f32(x: f32) -> f32 {
    let s = x * x;
    s * s
}

#[inline]
fn safe_norm2(v: [f32; 2], fallback: [f32; 2]) -> [f32; 2] {
    let len2 = v[0] * v[0] + v[1] * v[1];
    if len2 <= 1.0e-10 || !len2.is_finite() {
        return fallback;
    }
    let inv = 1.0 / len2.sqrt();
    [v[0] * inv, v[1] * inv]
}

/// Integer PCG32 hash matching `ogp_pcg32` (zero trig/fract hashing).
#[inline]
pub fn pcg32_hash(state_in: u32) -> u32 {
    let state = state_in.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let shift = (state >> 28).wrapping_add(4);
    let word = ((state >> shift) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

/// Logarithmic boundary-layer vertical shear `u(z) = u_ref * ln(max(z/z0, 1)) / ln(z_ref/z0)`.
pub fn log_vertical_shear_speed(u_ref: f32, z_m: f32, z_ref_m: f32, z0_m: f32) -> f32 {
    if !u_ref.is_finite() || !z_m.is_finite() || !z_ref_m.is_finite() || !z0_m.is_finite() {
        return 0.0;
    }
    let z0 = z0_m.max(1.0e-4);
    let z_ratio = (z_m / z0).max(1.0);
    let ref_ratio = (z_ref_m / z0).max(1.0001);
    u_ref * (z_ratio.ln().max(0.0) / ref_ratio.ln().max(1.0e-6)).clamp(0.0, 3.0)
}

/// Venturi ridge speedup `1.0 + ridge_gain * max(slope_dot, 0.0)`.
pub fn venturi_ridge_speedup(slope_grad_xz: [f32; 2], wind_dir_xz: [f32; 2], ridge_gain: f32) -> f32 {
    let u_hat = safe_norm2(wind_dir_xz, [1.0, 0.0]);
    let slope_dot = slope_grad_xz[0] * u_hat[0] + slope_grad_xz[1] * u_hat[1];
    if !slope_dot.is_finite() || !ridge_gain.is_finite() {
        return 1.0;
    }
    (1.0 + ridge_gain.max(0.0) * slope_dot.max(0.0)).clamp(1.0, 4.0)
}

/// Orographic snow-line elevation with hemisphere-aware solar-aspect shift.
/// Convention: `+Z` = South, `-Z` = North. Equator-facing slopes carry a higher snow-line.
pub fn orographic_snow_line_m(
    base_snow_line_m: f32,
    aspect_shift_m: f32,
    normal_xz: [f32; 2],
    latitude_rad: f32,
    wind_dir_xz: [f32; 2],
    wind_drift_m: f32,
) -> f32 {
    let hemi_sign = if latitude_rad >= 0.0 { 1.0 } else { -1.0 };
    let n_len = (normal_xz[0] * normal_xz[0] + normal_xz[1] * normal_xz[1]).sqrt();
    let aspect_dot = if n_len > 1.0e-4 { (normal_xz[1] / n_len) * hemi_sign } else { 0.0 };
    let u_hat = safe_norm2(wind_dir_xz, [1.0, 0.0]);
    let windward_dot = -(normal_xz[0] * u_hat[0] + normal_xz[1] * u_hat[1]);
    let solar_shift = aspect_shift_m.max(0.0) * aspect_dot * n_len.clamp(0.0, 1.0);
    (base_snow_line_m + solar_shift - wind_drift_m * windward_dot).max(0.0)
}

/// Planck spectral radiance `[W / (m^2 sr um)]` for `T >= 50 K`.
pub fn planck_band_radiance(wavelength_um: f32, temp_k: f32) -> f32 {
    if !wavelength_um.is_finite() || !temp_k.is_finite() {
        return 0.0;
    }
    let lam = wavelength_um.max(0.05);
    let exponent = (PLANCK_C2 / (lam * temp_k.max(50.0))).min(80.0);
    let denom = exponent.exp() - 1.0;
    if denom <= 1.0e-12 {
        return 0.0;
    }
    let lam2 = lam * lam;
    PLANCK_C1 / (lam2 * lam2 * lam * denom)
}

/// Planck blackbody radiance clamped to the incandescent range `1000..=6000 K`.
pub fn planck_blackbody_radiance_clamped(wavelength_um: f32, temp_k: f32) -> f32 {
    planck_band_radiance(wavelength_um, temp_k.clamp(PLANCK_MIN_TEMP_K, PLANCK_MAX_TEMP_K))
}

/// Boussinesq free thermal buoyancy updraft fed into `wind_field`.
pub fn boussinesq_buoyancy_updraft(surface_temp_k: f32, ambient_temp_k: f32, plume_height_m: f32) -> f32 {
    if !surface_temp_k.is_finite() || !ambient_temp_k.is_finite() || !plume_height_m.is_finite() {
        return 0.0;
    }
    let dt_pos = (surface_temp_k - ambient_temp_k).max(0.0);
    let ta_safe = ambient_temp_k.clamp(150.0, 400.0);
    ((GRAVITY_M_S2 * dt_pos * plume_height_m.max(0.0)) / ta_safe).max(0.0).sqrt()
}

/// Pure radiative heating step:
/// `delta_T = (alpha * q_in - eps * sigma * (T^4 - T_amb^4)) * dt / (mass * c_p)`.
pub fn radiative_delta_t_k(
    alpha: f32,
    q_in_w_m2: f32,
    emissivity: f32,
    temp_k: f32,
    ambient_temp_k: f32,
    dt_s: f32,
    mass_kg: f32,
    c_p_j_kg_k: f32,
) -> f32 {
    let q_in = alpha.clamp(0.0, 1.0) * q_in_w_m2.max(0.0);
    let q_out = emissivity.clamp(0.0, 1.0)
        * STEFAN_BOLTZMANN_W_M2_K4
        * (pow4_f32(temp_k.max(1.0)) - pow4_f32(ambient_temp_k.max(1.0)));
    let thermal_mass = (mass_kg.max(1.0e-4) * c_p_j_kg_k.max(1.0)).max(1.0e-4);
    ((q_in - q_out) * dt_s.max(0.0)) / thermal_mass
}

/// Closed-loop `thermal_emf` radiative-to-thermal feedback step feeding directly
/// into LWIR radiance, `wind_field` buoyancy velocity, and pyrolysis state machine.
pub fn step_thermal_emf_pyrolysis_cell(
    mut cell: PyroThermalCellGpu,
    ambient_temp_k: f32,
    wind_speed_m_s: f32,
    plume_height_m: f32,
    dt_s: f32,
) -> Result<ThermalFeedbackStepResult, &'static str> {
    if !cell.temp_k.is_finite() || !ambient_temp_k.is_finite() || !wind_speed_m_s.is_finite()
        || !plume_height_m.is_finite() || !dt_s.is_finite()
        || !cell.heat_capacity_j_kg_k.is_finite() || !cell.incident_flux_w_m2.is_finite()
    {
        return Err("non-finite input in thermal_emf pyrolysis feedback");
    }
    if dt_s < 0.0 {
        return Err("negative timestep dt_s");
    }
    if cell.heat_capacity_j_kg_k <= 0.0 {
        return Err("heat capacity must be strictly positive");
    }
    let mut state = PyrolysisState::from_u32(cell.pyro_state).ok_or("invalid pyrolysis state code")?;
    let optical = OpticalEnergyPartition::from_rho_tau(cell.rho_refl, cell.tau_trans)?;
    let eps = cell.emissivity_lwir.clamp(0.05, 1.0);
    let t_amb = ambient_temp_k.clamp(100.0, 500.0);
    let wind = wind_speed_m_s.max(0.0);
    let (mut moist, mut fuel) = (cell.moisture.clamp(0.0, 1.0), cell.fuel_mass.max(0.0));
    let (mut char_f, mut ash_f) = (cell.char_fraction.clamp(0.0, 1.0), cell.ash_fraction.clamp(0.0, 1.0));
    let mut q_exo = 0.0f32;

    match state {
        PyrolysisState::MoistureDry => {
            if cell.temp_k >= 373.0 && moist > 0.0 {
                moist -= ((cell.temp_k - 363.0) * 0.0025 * dt_s).clamp(0.0, moist);
            }
            if moist <= 0.02 && cell.temp_k >= PYRO_IGNITION_TEMP_K {
                state = PyrolysisState::Outgas;
            }
        }
        PyrolysisState::Outgas => {
            let rate = (0.18 * (1.0 + 0.06 * wind) * dt_s).clamp(0.0, 0.4);
            char_f = (char_f + rate).clamp(0.0, 1.0);
            fuel = (fuel - rate * 0.35).max(0.0);
            q_exo = 18_000.0 * (1.0 + 0.04 * wind);
            if char_f >= 0.45 && cell.temp_k >= PYRO_CHAR_TEMP_K {
                state = PyrolysisState::IncandescentChar;
            }
        }
        PyrolysisState::IncandescentChar => {
            let ox_rate = (0.12 * (1.0 + 0.08 * wind) * dt_s).clamp(0.0, 0.35);
            ash_f = (ash_f + ox_rate).clamp(0.0, 1.0);
            char_f = (char_f + ox_rate * 0.3).clamp(0.0, 1.0);
            fuel = (fuel - ox_rate * 0.55).max(0.0);
            q_exo = 11_000.0 * (1.0 - ash_f).max(0.05);
            if fuel <= 0.02 || ash_f >= 0.92 {
                state = PyrolysisState::Ash;
            }
        }
        PyrolysisState::Ash => {}
    }

    let eff_mass = fuel.max(0.08);
    let cp = cell.heat_capacity_j_kg_k.max(100.0);
    let therm_mass = (eff_mass * cp).max(10.0);
    let q_in = optical.alpha * cell.incident_flux_w_m2.max(0.0) + q_exo;
    let q_rad_out = eps * STEFAN_BOLTZMANN_W_M2_K4 * (pow4_f32(cell.temp_k.max(1.0)) - pow4_f32(t_amb));
    let q_conv = (5.7 + 3.8 * wind) * (cell.temp_k - t_amb);
    let net_flux = q_in - q_rad_out - q_conv;
    let delta_t_raw = (net_flux * dt_s) / therm_mass;
    let t_next = if net_flux < 0.0 && cell.temp_k > t_amb && q_in <= 0.0 {
        (cell.temp_k + delta_t_raw).max(t_amb).min(PLANCK_MAX_TEMP_K)
    } else {
        (cell.temp_k + delta_t_raw).clamp(50.0, PLANCK_MAX_TEMP_K)
    };
    let delta_temp_k = t_next - cell.temp_k;
    cell.temp_k = t_next;
    cell.moisture = moist;
    cell.fuel_mass = fuel;
    cell.char_fraction = char_f;
    cell.ash_fraction = ash_f;
    cell.pyro_state = state as u32;
    cell.ember_intensity = if matches!(state, PyrolysisState::Outgas | PyrolysisState::IncandescentChar) {
        ((t_next - PYRO_IGNITION_TEMP_K) / 900.0).clamp(0.0, 1.0)
    } else {
        0.0
    };

    Ok(ThermalFeedbackStepResult {
        cell,
        delta_temp_k,
        lwir_radiance_w_m2_sr_um: planck_band_radiance(LWIR_CENTER_WAVELENGTH_UM, t_next) * eps,
        buoyancy_updraft_m_s: boussinesq_buoyancy_updraft(t_next, t_amb, plume_height_m),
        net_flux_w_m2: net_flux,
        optical_partition: optical,
    })
}

/// CPU reference hydraulic (stream-power) + thermal (talus creep) cell update.
#[allow(clippy::too_many_arguments)]
pub fn step_erosion_cell_cpu(
    height_m: f32,
    neighbors: [f32; 4],
    flow_accum: f32,
    water_depth_m: f32,
    talus_depth_m: f32,
    dx_m: f32,
    dt_s: f32,
    stream_power_k: f32,
    repose_tan: f32,
    talus_creep_rate: f32,
) -> (f32, f32) {
    let dx = dx_m.max(1.0e-3);
    let gx = (neighbors[1] - neighbors[0]) / (2.0 * dx);
    let gz = (neighbors[3] - neighbors[2]) / (2.0 * dx);
    let slope_mag = (gx * gx + gz * gz).max(0.0).sqrt();
    let area = (flow_accum + water_depth_m.max(0.0) * dx * dx).max(dx * dx);
    let incision = stream_power_k.max(0.0) * area.powf(0.5) * slope_mag.max(1.0e-5) * dt_s.max(0.0);
    let h_min = neighbors.into_iter().fold(f32::INFINITY, f32::min);
    let drop_tan = (height_m - h_min) / dx;
    let repose = repose_tan.max(0.1);
    let talus_loss = if drop_tan > repose { (drop_tan - repose) * dx * talus_creep_rate.clamp(0.0, 0.5) } else { 0.0 };
    (height_m - incision - talus_loss, (talus_depth_m - talus_loss * 0.5).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_cell(temp_k: f32, flux: f32) -> PyroThermalCellGpu {
        PyroThermalCellGpu {
            temp_k, moisture: 0.0, fuel_mass: 1.0, char_fraction: 0.0, ash_fraction: 0.0,
            heat_capacity_j_kg_k: 1200.0, emissivity_lwir: 0.92,
            pyro_state: PyrolysisState::MoistureDry as u32,
            rho_refl: 0.15, tau_trans: 0.05, incident_flux_w_m2: flux, ember_intensity: 0.0,
        }
    }

    #[test]
    fn venturi_speedup_and_log_shear_are_monotonic() {
        assert_eq!(venturi_ridge_speedup([0.0, 0.0], [1.0, 0.0], 0.8), 1.0);
        assert_eq!(venturi_ridge_speedup([-0.5, 0.0], [1.0, 0.0], 0.8), 1.0);
        let s1 = venturi_ridge_speedup([0.2, 0.0], [1.0, 0.0], 0.8);
        let s2 = venturi_ridge_speedup([0.6, 0.0], [1.0, 0.0], 0.8);
        assert!(s2 > s1 && s1 > 1.0);
        let u0 = log_vertical_shear_speed(10.0, 0.05, 10.0, 0.1);
        let u1 = log_vertical_shear_speed(10.0, 2.0, 10.0, 0.1);
        let u_ref = log_vertical_shear_speed(10.0, 10.0, 10.0, 0.1);
        let u_hi = log_vertical_shear_speed(10.0, 30.0, 10.0, 0.1);
        assert_eq!(u0, 0.0);
        assert!((u_ref - 10.0).abs() < 1.0e-4 && u1 > u0 && u_ref > u1 && u_hi > u_ref);
    }

    #[test]
    fn kirchhoff_energy_conservation_and_fail_closed() {
        let p = OpticalEnergyPartition::from_rho_tau(0.25, 0.15).expect("valid partition");
        assert!((p.alpha - 0.60).abs() < 1.0e-6 && p.is_conserved(1.0e-6));
        assert!(OpticalEnergyPartition::from_rho_tau(0.7, 0.5).is_err());
        assert!(OpticalEnergyPartition::from_rho_tau(-0.1, 0.2).is_err());
        assert!(OpticalEnergyPartition::from_rho_tau(f32::NAN, 0.1).is_err());
    }

    #[test]
    fn thermal_emf_cools_toward_ambient_and_heats_above_ignition() {
        let cooled = step_thermal_emf_pyrolysis_cell(sample_cell(500.0, 0.0), 293.15, 2.0, 10.0, 1.0).expect("cool");
        assert!(cooled.delta_temp_k < 0.0 && cooled.cell.temp_k >= 293.15);
        let mut cold = sample_cell(300.0, 90_000.0);
        let mut entered_outgas = false;
        let mut last = step_thermal_emf_pyrolysis_cell(cold, 293.15, 3.0, 12.0, 0.5).expect("heat");
        for _ in 0..16 {
            cold = last.cell;
            last = step_thermal_emf_pyrolysis_cell(cold, 293.15, 3.0, 12.0, 0.5).expect("heat");
            entered_outgas |= last.cell.pyro_state == PyrolysisState::Outgas as u32;
        }
        assert!(entered_outgas && last.cell.temp_k >= PYRO_IGNITION_TEMP_K);
        assert!(last.buoyancy_updraft_m_s > 0.0 && last.lwir_radiance_w_m2_sr_um > 0.0);
    }

    #[test]
    fn pyrolysis_state_progression_dry_outgas_char_ash() {
        let mut cell = sample_cell(590.0, 120_000.0);
        let mut seen = [true, false, false, false];
        for _ in 0..80 {
            cell = step_thermal_emf_pyrolysis_cell(cell, 293.15, 5.0, 15.0, 0.5).expect("step").cell;
            seen[cell.pyro_state as usize] = true;
            if cell.pyro_state == PyrolysisState::Ash as u32 {
                cell.incident_flux_w_m2 = 0.0;
                break;
            }
        }
        assert_eq!(seen, [true, true, true, true]);
        assert_eq!(cell.pyro_state, PyrolysisState::Ash as u32);
        assert!(step_thermal_emf_pyrolysis_cell(cell, 293.15, 4.0, 15.0, 1.0).expect("cool").delta_temp_k < 0.0);
    }

    #[test]
    fn snow_line_solar_aspect_shift_equator_facing_higher() {
        let nh_s = orographic_snow_line_m(2200.0, 350.0, [0.0, 0.6], 0.78, [1.0, 0.0], 0.0);
        let nh_n = orographic_snow_line_m(2200.0, 350.0, [0.0, -0.6], 0.78, [1.0, 0.0], 0.0);
        assert!(nh_s > nh_n);
        let sh_n = orographic_snow_line_m(2200.0, 350.0, [0.0, -0.6], -0.62, [1.0, 0.0], 0.0);
        let sh_s = orographic_snow_line_m(2200.0, 350.0, [0.0, 0.6], -0.62, [1.0, 0.0], 0.0);
        assert!(sh_n > sh_s);
    }

    #[test]
    fn cooling_no_overshoot_and_unified_therm_mass_floor() {
        let mut cell = sample_cell(500.0, 100.0);
        cell.rho_refl = 0.8;
        cell.tau_trans = 0.2;
        cell.fuel_mass = 0.0;
        cell.heat_capacity_j_kg_k = 50.0;
        let clamped = step_thermal_emf_pyrolysis_cell(cell, 293.15, 2.0, 10.0, 100.0).expect("no overshoot");
        assert_eq!(clamped.cell.temp_k, 293.15);
        let one_step = step_thermal_emf_pyrolysis_cell(cell, 293.15, 2.0, 10.0, 0.01).expect("floor mass");
        assert!((one_step.delta_temp_k - (one_step.net_flux_w_m2 * 0.01) / 10.0).abs() < 1.0e-5);
    }

    #[test]
    fn fail_closed_validation_and_erosion_reference() {
        let mut bad = sample_cell(300.0, 0.0);
        bad.pyro_state = 99;
        assert!(step_thermal_emf_pyrolysis_cell(bad, 293.15, 1.0, 10.0, 1.0).is_err());
        assert!(step_thermal_emf_pyrolysis_cell(sample_cell(300.0, 0.0), 293.15, 1.0, 10.0, -1.0).is_err());
        let (h_next, talus_next) = step_erosion_cell_cpu(10.0, [10.0, 10.0, 10.0, 2.0], 4.0, 0.2, 1.0, 2.0, 0.5, 0.02, 0.7, 0.2);
        assert!(h_next < 10.0 && talus_next < 1.0);
    }
}
