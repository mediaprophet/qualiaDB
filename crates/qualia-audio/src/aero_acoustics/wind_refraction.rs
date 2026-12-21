// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Downwind/upwind atmospheric acoustic refraction & Doppler shift across
//! infrasound (`< 20 Hz`), audible (`20 Hz–20 kHz`), and ultrasound (`> 20 kHz`)
//! wavebands for `.qac` spatial propagation.

use super::flutter_synth::AeroAcousticError;

/// Lower boundary of the human audible acoustic band (Hz).
pub const INFRASOUND_UPPER_HZ: f32 = 20.0;

/// Upper boundary of the human audible acoustic band (Hz).
pub const AUDIBLE_UPPER_HZ: f32 = 20_000.0;

/// Acoustic waveband classification for `.qac` mechanical pressure propagation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcousticWaveband {
    /// Mechanical pressure waves below 20 Hz (atmospheric gravity/vortex waves, heavy thunder).
    Infrasound,
    /// Human audible range (20 Hz ..= 20 kHz).
    Audible,
    /// Mechanical pressure waves above 20 kHz (chiropteran echolocation, micro-fracture).
    Ultrasound,
}

/// Classifies a positive acoustic frequency into its physical mechanical waveband.
pub fn classify_acoustic_waveband(freq_hz: f32) -> Result<AcousticWaveband, AeroAcousticError> {
    if !freq_hz.is_finite() {
        return Err(AeroAcousticError::NonFiniteInput("freq_hz"));
    }
    if freq_hz <= 0.0 {
        return Err(AeroAcousticError::InvalidParameter("freq_hz"));
    }
    if freq_hz < INFRASOUND_UPPER_HZ {
        Ok(AcousticWaveband::Infrasound)
    } else if freq_hz <= AUDIBLE_UPPER_HZ {
        Ok(AcousticWaveband::Audible)
    } else {
        Ok(AcousticWaveband::Ultrasound)
    }
}

/// Atmospheric temperature, humidity, wind, and vertical gradient profile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtmosphericAcousticProfile {
    /// Ambient air temperature in Kelvin (`[150, 400]`).
    pub ambient_temp_k: f32,
    /// Relative humidity in `[0.0, 1.0]`.
    pub relative_humidity: f32,
    /// Macro wind velocity vector `[ux, uy, uz]` in m/s.
    pub wind_vector_m_s: [f32; 3],
    /// Vertical wind speed gradient `du/dz` in `s^-1` (positive = wind strengthens with altitude).
    pub wind_shear_s_inv: f32,
    /// Vertical temperature gradient `dT/dz` in `K/m` (negative = standard daytime lapse, positive = inversion).
    pub temp_lapse_k_per_m: f32,
}

impl Default for AtmosphericAcousticProfile {
    fn default() -> Self {
        Self {
            ambient_temp_k: 293.15,
            relative_humidity: 0.50,
            wind_vector_m_s: [0.0, 0.0, 0.0],
            wind_shear_s_inv: 0.08,
            temp_lapse_k_per_m: -0.0065,
        }
    }
}

impl AtmosphericAcousticProfile {
    /// Fail-closed validation of atmospheric acoustic parameters.
    pub fn validate(&self) -> Result<(), AeroAcousticError> {
        if !self.ambient_temp_k.is_finite() {
            return Err(AeroAcousticError::NonFiniteInput("ambient_temp_k"));
        }
        if !(150.0..=400.0).contains(&self.ambient_temp_k) {
            return Err(AeroAcousticError::InvalidParameter("ambient_temp_k"));
        }
        if !self.relative_humidity.is_finite() {
            return Err(AeroAcousticError::NonFiniteInput("relative_humidity"));
        }
        if !(0.0..=1.0).contains(&self.relative_humidity) {
            return Err(AeroAcousticError::InvalidParameter("relative_humidity"));
        }
        if !self.wind_vector_m_s.iter().all(|v| v.is_finite()) {
            return Err(AeroAcousticError::NonFiniteInput("wind_vector_m_s"));
        }
        if !self.wind_shear_s_inv.is_finite() {
            return Err(AeroAcousticError::NonFiniteInput("wind_shear_s_inv"));
        }
        if !self.temp_lapse_k_per_m.is_finite() {
            return Err(AeroAcousticError::NonFiniteInput("temp_lapse_k_per_m"));
        }
        Ok(())
    }

    /// Thermodynamic speed of sound in air `c(T, RH)` (m/s).
    #[inline]
    pub fn speed_of_sound_m_s(&self) -> f32 {
        let dry_c = 20.05 * self.ambient_temp_k.clamp(150.0, 400.0).sqrt();
        // Moist air is slightly less dense than dry air (~+0.16% at 100% RH, 20 C).
        dry_c * (1.0 + 0.0016 * self.relative_humidity.clamp(0.0, 1.0))
    }
}

/// Output of atmospheric refraction and Doppler evaluation for a `.qac` path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RefractionResult {
    pub waveband: AcousticWaveband,
    pub distance_m: f32,
    pub observed_freq_hz: f32,
    pub doppler_ratio: f32,
    pub effective_sound_speed_m_s: f32,
    /// Vertical effective sound speed gradient `dc_eff/dz` (`s^-1`).
    pub vertical_gradient_s_inv: f32,
    /// `true` when rays curve downward (downwind or thermal inversion), `false` for upward shadow.
    pub downward_refraction: bool,
    /// Refractive excess attenuation in dB (`>= 0` for upwind shadow zone, `<= 0` for downwind focusing).
    pub refraction_attenuation_db: f32,
    /// Frequency- and humidity-dependent atmospheric molecular absorption in dB (`>= 0`).
    pub atmospheric_absorption_db: f32,
    /// Combined refractive + absorption linear amplitude gain.
    pub total_gain_linear: f32,
}

/// Computes classical acoustic Doppler shift `f_obs = f_0 * (c + v_l) / (c - v_s)`.
///
/// Positive `source_vel_along_ray_m_s` means the source moves toward the listener.
/// Positive `listener_vel_along_ray_m_s` means the listener moves toward the source.
pub fn doppler_shift_hz(
    source_freq_hz: f32,
    sound_speed_m_s: f32,
    source_vel_along_ray_m_s: f32,
    listener_vel_along_ray_m_s: f32,
) -> Result<f32, AeroAcousticError> {
    if !source_freq_hz.is_finite()
        || !sound_speed_m_s.is_finite()
        || !source_vel_along_ray_m_s.is_finite()
        || !listener_vel_along_ray_m_s.is_finite()
    {
        return Err(AeroAcousticError::NonFiniteInput("doppler_shift_hz"));
    }
    if source_freq_hz <= 0.0 || sound_speed_m_s <= 0.0 {
        return Err(AeroAcousticError::InvalidParameter("doppler_shift_hz"));
    }
    let denom = sound_speed_m_s - source_vel_along_ray_m_s;
    let numer = sound_speed_m_s + listener_vel_along_ray_m_s;
    if denom <= 1.0e-3 || numer <= 1.0e-3 {
        return Err(AeroAcousticError::InvalidParameter("supersonic_doppler"));
    }
    Ok(source_freq_hz * (numer / denom))
}

/// Evaluates downwind/upwind refraction, Doppler shift, and waveband absorption for a `.qac` ray.
pub fn evaluate_wind_refraction(
    profile: &AtmosphericAcousticProfile,
    source_pos_m: [f32; 3],
    listener_pos_m: [f32; 3],
    source_vel_m_s: [f32; 3],
    listener_vel_m_s: [f32; 3],
    source_freq_hz: f32,
) -> Result<RefractionResult, AeroAcousticError> {
    profile.validate()?;
    let waveband = classify_acoustic_waveband(source_freq_hz)?;
    if !source_pos_m.iter().all(|v| v.is_finite())
        || !listener_pos_m.iter().all(|v| v.is_finite())
        || !source_vel_m_s.iter().all(|v| v.is_finite())
        || !listener_vel_m_s.iter().all(|v| v.is_finite())
    {
        return Err(AeroAcousticError::NonFiniteInput("kinematics"));
    }

    let dx = [
        listener_pos_m[0] - source_pos_m[0],
        listener_pos_m[1] - source_pos_m[1],
        listener_pos_m[2] - source_pos_m[2],
    ];
    let dist = (dx[0] * dx[0] + dx[1] * dx[1] + dx[2] * dx[2]).sqrt();
    let k_hat = if dist > 1.0e-6 {
        [dx[0] / dist, dx[1] / dist, dx[2] / dist]
    } else {
        [1.0, 0.0, 0.0]
    };

    let c0 = profile.speed_of_sound_m_s();
    let wind_along = dot3(profile.wind_vector_m_s, k_hat);
    let wind_speed = vec3_len(profile.wind_vector_m_s);
    let wind_cos = if wind_speed > 1.0e-6 {
        (wind_along / wind_speed).clamp(-1.0, 1.0)
    } else {
        0.0
    };

    let c_eff = (c0 + wind_along).max(50.0);
    // Effective vertical sound speed gradient dc_eff/dz = (c0 / (2*T)) * dT/dz + (du/dz) * cos(theta).
    let thermal_grad = (c0 / (2.0 * profile.ambient_temp_k)) * profile.temp_lapse_k_per_m;
    let wind_grad = profile.wind_shear_s_inv * wind_cos;
    let vertical_gradient_s_inv = thermal_grad + wind_grad;
    let downward_refraction = vertical_gradient_s_inv >= 0.0;

    // Velocity components along the source -> listener propagation ray.
    let v_source_toward = dot3(source_vel_m_s, k_hat);
    let v_listener_toward = -dot3(listener_vel_m_s, k_hat);
    let observed_freq_hz = doppler_shift_hz(source_freq_hz, c_eff, v_source_toward, v_listener_toward)?;
    let doppler_ratio = observed_freq_hz / source_freq_hz;

    // Upwind shadow zone attenuation increases with upward curvature, distance, and frequency.
    // Downwind / inversion refraction bends rays downward, preserving energy (mild focusing <= 3 dB).
    let freq_weight = match waveband {
        AcousticWaveband::Infrasound => 0.15,
        AcousticWaveband::Audible => (observed_freq_hz / 1_000.0).sqrt().clamp(0.35, 3.0),
        AcousticWaveband::Ultrasound => 3.5,
    };
    let refraction_attenuation_db = if downward_refraction {
        let focus = (vertical_gradient_s_inv * dist * 0.18).min(3.0);
        -focus
    } else {
        let shadow_strength = (-vertical_gradient_s_inv) * dist * 0.08 * freq_weight;
        shadow_strength.min(30.0)
    };

    // ISO 9613-1 inspired molecular + classical absorption proxy (dB/m).
    let alpha_db_per_m = atmospheric_absorption_db_per_m(
        observed_freq_hz,
        profile.ambient_temp_k,
        profile.relative_humidity,
    );
    let atmospheric_absorption_db = (alpha_db_per_m * dist).min(120.0);

    let total_loss_db = refraction_attenuation_db + atmospheric_absorption_db;
    let total_gain_linear = 10.0f32.powf(-total_loss_db / 20.0).clamp(0.0, 2.0);

    Ok(RefractionResult {
        waveband,
        distance_m: dist,
        observed_freq_hz,
        doppler_ratio,
        effective_sound_speed_m_s: c_eff,
        vertical_gradient_s_inv,
        downward_refraction,
        refraction_attenuation_db,
        atmospheric_absorption_db,
        total_gain_linear,
    })
}

/// Frequency- and humidity-dependent atmospheric absorption coefficient in dB/m.
fn atmospheric_absorption_db_per_m(freq_hz: f32, temp_k: f32, relative_humidity: f32) -> f32 {
    let f = f64::from(freq_hz.max(1.0e-3));
    let t_ratio = f64::from(temp_k) / 293.15;
    let rh = f64::from(relative_humidity.clamp(0.01, 1.0));

    // Classical + rotational attenuation (~ f^2) plus O2/N2 vibrational relaxation proxy.
    let f2 = f * f;
    let classical = 1.84e-11 * t_ratio.sqrt();
    let f_ro = 24.0 + 4.04e4 * rh * (0.02 + rh) / (0.391 + rh);
    let f_rn = t_ratio.powf(-0.5) * (9.0 + 280.0 * rh * (-4.17 * (t_ratio.powf(-1.0 / 3.0) - 1.0)).exp());
    let vib_o2 = 0.01275 * (-2239.1 / f64::from(temp_k)).exp() / (f_ro + f2 / f_ro);
    let vib_n2 = 0.1068 * (-3352.0 / f64::from(temp_k)).exp() / (f_rn + f2 / f_rn);

    let alpha_db_m = 8.686 * f2 * (classical + t_ratio.powf(-2.5) * (vib_o2 + vib_n2));
    alpha_db_m.max(0.0) as f32
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn vec3_len(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
