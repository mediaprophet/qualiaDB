// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Cohort flutter-energy to `.qac` procedural aero-acoustic synthesizer.
//!
//! Consumes 16-slot GPU foliar flutter kinetic energy readbacks (matching
//! `etalon_render::correlated_wind::FlutterEnergyReadbackGpu`) alongside local
//! wind speed, cohort diameter band, and `.m64` moisture/damping parameters to
//! synthesize deterministic, zero-heap `.qac` PCM audio frames.

use core::f32::consts::PI;
use core::fmt;

/// Number of foliar cohort energy slots in GPU readback (`etalon_render::correlated_wind`).
pub const FLUTTER_ENERGY_COHORT_SLOTS: usize = 16;

/// Microjoules per Joule conversion factor for GPU atomic readback parity.
pub const FLUTTER_ENERGY_UJ_PER_JOULE: f64 = 1_000_000.0;

/// Canonical Strouhal number for circular cylinder vortex shedding (`Re ~ 10^2..10^5`).
pub const STROUHAL_CYLINDER: f32 = 0.20;

/// Default serene peak ceiling (`-3.0 dBFS`, ITU-R BS.1770 serene hospitality default).
pub const DEFAULT_SERENE_CEILING_LINEAR: f32 = 0.707_945_76;

/// Default acoustic radiation efficiency mapping foliar flutter kinetic energy to `.qac` RMS.
pub const DEFAULT_RADIATION_EFFICIENCY: f32 = 0.15;

/// Fail-closed validation errors for aero-acoustic synthesis and propagation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AeroAcousticError {
    InvalidSampleRate,
    InvalidParameter(&'static str),
    NonFiniteInput(&'static str),
}

impl fmt::Display for AeroAcousticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "sample rate must be finite and > 0 Hz"),
            Self::InvalidParameter(name) => write!(f, "invalid aero-acoustic parameter: {name}"),
            Self::NonFiniteInput(name) => write!(f, "non-finite aero-acoustic input: {name}"),
        }
    }
}

impl std::error::Error for AeroAcousticError {}

/// Exact parity with `etalon_render::correlated_wind::flutter_energy_to_qac_rms`.
#[inline]
pub fn flutter_energy_to_qac_rms(energy_j: f64, radiation_efficiency: f64) -> f32 {
    if !energy_j.is_finite() || !radiation_efficiency.is_finite() {
        return 0.0;
    }
    (energy_j.max(0.0) * radiation_efficiency.max(0.0)).sqrt() as f32
}

/// Converts a 16-slot GPU microjoule readback array to Joules per cohort.
#[inline]
pub fn readback_uj_to_joules(
    cohort_energy_uj: &[u32; FLUTTER_ENERGY_COHORT_SLOTS],
) -> [f32; FLUTTER_ENERGY_COHORT_SLOTS] {
    let mut out = [0.0f32; FLUTTER_ENERGY_COHORT_SLOTS];
    let mut i = 0;
    while i < FLUTTER_ENERGY_COHORT_SLOTS {
        out[i] = (f64::from(cohort_energy_uj[i]) / FLUTTER_ENERGY_UJ_PER_JOULE) as f32;
        i += 1;
    }
    out
}

/// Computes the aeolian vortex-shedding tone frequency `f_s = St * u / d` (Hz).
#[inline]
pub fn aeolian_strouhal_hz(wind_speed_m_s: f32, diameter_m: f32) -> f32 {
    if !wind_speed_m_s.is_finite()
        || wind_speed_m_s <= 0.0
        || !diameter_m.is_finite()
        || diameter_m <= 0.0
    {
        return 0.0;
    }
    STROUHAL_CYLINDER * wind_speed_m_s / diameter_m
}

/// Per-block physical input frame from GPU wind/flutter readback and `.m64` matter state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CohortFlutterFrame {
    /// 16-slot GPU foliar flutter kinetic energy readback in Joules.
    pub cohort_energy_j: [f32; FLUTTER_ENERGY_COHORT_SLOTS],
    /// Local macro wind speed `u` in m/s (`>= 0`).
    pub wind_speed_m_s: f32,
    /// Minimum stem/branch diameter in cohort band (m, `> 0`).
    pub diameter_min_m: f32,
    /// Maximum stem/branch diameter in cohort band (m, `>= diameter_min_m`).
    pub diameter_max_m: f32,
    /// `.m64` moisture/turgor ratio: `0.0` (bone dry) ..= `1.0` (full turgor).
    pub moisture_turgor_ratio: f32,
    /// `.m64` mechanical damping loss factor `eta` (`>= 0.0`).
    pub damping_loss_factor: f32,
    /// `.m64` bulk acoustic velocity `c_bulk` in m/s (`> 0`).
    pub acoustic_velocity_bulk: f32,
    /// Acoustic radiation efficiency (`>= 0.0`).
    pub radiation_efficiency: f32,
}

impl Default for CohortFlutterFrame {
    fn default() -> Self {
        Self {
            cohort_energy_j: [0.0; FLUTTER_ENERGY_COHORT_SLOTS],
            wind_speed_m_s: 0.0,
            diameter_min_m: 0.008,
            diameter_max_m: 0.06,
            moisture_turgor_ratio: 0.5,
            damping_loss_factor: 0.04,
            acoustic_velocity_bulk: 1_500.0,
            radiation_efficiency: DEFAULT_RADIATION_EFFICIENCY,
        }
    }
}

impl CohortFlutterFrame {
    /// Constructs a frame directly from a 16-slot GPU `cohort_energy_uj` readback.
    #[allow(clippy::too_many_arguments)]
    pub fn from_readback_uj(
        cohort_energy_uj: &[u32; FLUTTER_ENERGY_COHORT_SLOTS],
        wind_speed_m_s: f32,
        diameter_min_m: f32,
        diameter_max_m: f32,
        moisture_turgor_ratio: f32,
        damping_loss_factor: f32,
        acoustic_velocity_bulk: f32,
    ) -> Self {
        Self {
            cohort_energy_j: readback_uj_to_joules(cohort_energy_uj),
            wind_speed_m_s,
            diameter_min_m,
            diameter_max_m,
            moisture_turgor_ratio,
            damping_loss_factor,
            acoustic_velocity_bulk,
            radiation_efficiency: DEFAULT_RADIATION_EFFICIENCY,
        }
    }

    /// Total foliar flutter kinetic energy across all 16 cohort slots (Joules).
    pub fn total_energy_j(&self) -> f64 {
        self.cohort_energy_j.iter().map(|&e| f64::from(e.max(0.0))).sum()
    }

    /// Fail-closed validation of all physical bounds.
    pub fn validate(&self) -> Result<(), AeroAcousticError> {
        for &e in &self.cohort_energy_j {
            if !e.is_finite() {
                return Err(AeroAcousticError::NonFiniteInput("cohort_energy_j"));
            }
            if e < 0.0 {
                return Err(AeroAcousticError::InvalidParameter("cohort_energy_j"));
            }
        }
        if !self.wind_speed_m_s.is_finite() {
            return Err(AeroAcousticError::NonFiniteInput("wind_speed_m_s"));
        }
        if self.wind_speed_m_s < 0.0 {
            return Err(AeroAcousticError::InvalidParameter("wind_speed_m_s"));
        }
        if !self.diameter_min_m.is_finite() || !self.diameter_max_m.is_finite() {
            return Err(AeroAcousticError::NonFiniteInput("diameter_band_m"));
        }
        if self.diameter_min_m <= 0.0 || self.diameter_max_m < self.diameter_min_m {
            return Err(AeroAcousticError::InvalidParameter("diameter_band_m"));
        }
        if !self.moisture_turgor_ratio.is_finite() {
            return Err(AeroAcousticError::NonFiniteInput("moisture_turgor_ratio"));
        }
        if !(0.0..=1.0).contains(&self.moisture_turgor_ratio) {
            return Err(AeroAcousticError::InvalidParameter("moisture_turgor_ratio"));
        }
        if !self.damping_loss_factor.is_finite() {
            return Err(AeroAcousticError::NonFiniteInput("damping_loss_factor"));
        }
        if self.damping_loss_factor < 0.0 {
            return Err(AeroAcousticError::InvalidParameter("damping_loss_factor"));
        }
        if !self.acoustic_velocity_bulk.is_finite() {
            return Err(AeroAcousticError::NonFiniteInput("acoustic_velocity_bulk"));
        }
        if self.acoustic_velocity_bulk <= 0.0 {
            return Err(AeroAcousticError::InvalidParameter("acoustic_velocity_bulk"));
        }
        if !self.radiation_efficiency.is_finite() {
            return Err(AeroAcousticError::NonFiniteInput("radiation_efficiency"));
        }
        if self.radiation_efficiency < 0.0 {
            return Err(AeroAcousticError::InvalidParameter("radiation_efficiency"));
        }
        Ok(())
    }
}

/// Telemetry returned by `FlutterQacSynthesizer::render_block`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlutterBlockStats {
    pub rms: f32,
    pub peak: f32,
    pub aeolian_freq_hz: f32,
    pub rustle_center_hz: f32,
    pub limiter_active: bool,
}

/// Deterministic zero-heap peak limiter enforcing serene SPP soft-ceiling defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SerenePeakLimiter {
    ceiling_linear: f32,
    knee_start: f32,
    envelope: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl SerenePeakLimiter {
    /// Creates a serene peak limiter with the given sample rate and linear ceiling `(0, 1]`.
    pub fn new(sample_rate_hz: f32, ceiling_linear: f32) -> Result<Self, AeroAcousticError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(AeroAcousticError::InvalidSampleRate);
        }
        if !ceiling_linear.is_finite() || ceiling_linear <= 0.0 || ceiling_linear > 1.0 {
            return Err(AeroAcousticError::InvalidParameter("ceiling_linear"));
        }
        let attack_s = 0.0005;
        let release_s = 0.080;
        let attack_coeff = (-1.0 / (attack_s * sample_rate_hz)).exp();
        let release_coeff = (-1.0 / (release_s * sample_rate_hz)).exp();
        Ok(Self {
            ceiling_linear,
            knee_start: ceiling_linear * 0.75,
            envelope: 0.0,
            attack_coeff,
            release_coeff,
        })
    }

    #[inline]
    pub fn ceiling_linear(&self) -> f32 {
        self.ceiling_linear
    }

    /// Processes a single sample, returning `(limited_sample, gain_reduction_active)`.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> (f32, bool) {
        if !input.is_finite() {
            return (0.0, true);
        }
        let abs_x = input.abs();
        let coeff = if abs_x > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = coeff * self.envelope + (1.0 - coeff) * abs_x;

        let mut active = false;
        let gain = if self.envelope > self.knee_start {
            active = true;
            self.knee_start / self.envelope
        } else {
            1.0
        };
        let scaled = input * gain;
        if scaled.abs() > self.knee_start {
            active = true;
        }
        // Smooth hyperbolic tangent saturation guarantees |y| <= ceiling_linear on any spike.
        let limited = self.ceiling_linear * (scaled / self.ceiling_linear).tanh();
        (limited, active)
    }
}

/// Deterministic XorShift64* PRNG (zero-heap).
#[derive(Clone, Copy, Debug)]
struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    fn new(seed: u64) -> Self {
        let state = if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed };
        Self { state }
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Returns a deterministic sample uniformly distributed in `[-1.0, 1.0]`.
    #[inline]
    fn next_bipolar(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        let unit = (bits as f32) * (1.0 / ((1u32 << 24) as f32));
        unit * 2.0 - 1.0
    }
}

/// Zero-heap Direct Form II Transposed biquad resonator / bandpass filter.
#[derive(Clone, Copy, Debug, Default)]
struct BiquadFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadFilter {
    fn configure_bandpass(&mut self, sample_rate_hz: f32, center_hz: f32, q: f32) {
        let nyquist = 0.48 * sample_rate_hz;
        let f = center_hz.clamp(10.0, nyquist.max(10.0));
        let q_safe = q.clamp(0.35, 60.0);
        let w0 = 2.0 * PI * f / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q_safe);
        let inv_a0 = 1.0 / (1.0 + alpha);

        // Constant 0 dB peak gain bandpass.
        self.b0 = alpha * inv_a0;
        self.b1 = 0.0;
        self.b2 = -alpha * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Deterministic, zero-heap-in-render-block `.qac` aero-acoustic synthesizer.
#[derive(Clone, Debug)]
pub struct FlutterQacSynthesizer {
    sample_rate_hz: f32,
    rng: DeterministicRng,
    rustle_bp_primary: BiquadFilter,
    rustle_bp_shimmer: BiquadFilter,
    creak_mode_0: BiquadFilter,
    creak_mode_1: BiquadFilter,
    aeolian_bp: BiquadFilter,
    aeolian_phase: f32,
    flutter_mod_phase: f32,
    creak_pulse_phase: f32,
    limiter: SerenePeakLimiter,
}

impl FlutterQacSynthesizer {
    /// Creates a new deterministic synthesizer with serene SPP peak-limiting defaults.
    pub fn new(sample_rate_hz: f32, seed: u64) -> Result<Self, AeroAcousticError> {
        let limiter = SerenePeakLimiter::new(sample_rate_hz, DEFAULT_SERENE_CEILING_LINEAR)?;
        Ok(Self {
            sample_rate_hz,
            rng: DeterministicRng::new(seed),
            rustle_bp_primary: BiquadFilter::default(),
            rustle_bp_shimmer: BiquadFilter::default(),
            creak_mode_0: BiquadFilter::default(),
            creak_mode_1: BiquadFilter::default(),
            aeolian_bp: BiquadFilter::default(),
            aeolian_phase: 0.0,
            flutter_mod_phase: 0.0,
            creak_pulse_phase: 0.0,
            limiter,
        })
    }

    /// Overrides the serene peak limiter linear ceiling `(0, 1]`.
    pub fn with_serene_ceiling(mut self, ceiling_linear: f32) -> Result<Self, AeroAcousticError> {
        self.limiter = SerenePeakLimiter::new(self.sample_rate_hz, ceiling_linear)?;
        Ok(self)
    }

    /// Synthesizes a mono `.qac` PCM block into `out` with zero heap allocations.
    pub fn render_block(
        &mut self,
        frame: &CohortFlutterFrame,
        out: &mut [f32],
    ) -> Result<FlutterBlockStats, AeroAcousticError> {
        frame.validate()?;
        if out.is_empty() {
            return Ok(FlutterBlockStats::default());
        }

        let total_energy_j = frame.total_energy_j();
        let u = frame.wind_speed_m_s;
        let dryness = 1.0 - frame.moisture_turgor_ratio;

        // Broadband leaf-on-leaf rustle center frequency shifts strongly upward as foliage dries.
        let rustle_center_hz = (900.0 + 4_100.0 * dryness + 75.0 * u.min(20.0))
            .clamp(400.0, 0.42 * self.sample_rate_hz);
        let shimmer_center_hz = (rustle_center_hz * 1.65).clamp(700.0, 0.46 * self.sample_rate_hz);
        let rustle_q = 0.85 + 0.65 * dryness;
        self.rustle_bp_primary
            .configure_bandpass(self.sample_rate_hz, rustle_center_hz, rustle_q);
        self.rustle_bp_shimmer
            .configure_bandpass(self.sample_rate_hz, shimmer_center_hz, rustle_q * 1.15);

        // Low-frequency branch creak modal resonators scaled by bulk velocity, diameter, and damping.
        let creak_f0 = (0.012 * frame.acoustic_velocity_bulk / frame.diameter_max_m.max(0.01))
            .clamp(55.0, 260.0);
        let creak_f1 = (creak_f0 * 2.17).clamp(110.0, 560.0);
        let creak_q = (1.0 / (2.0 * frame.damping_loss_factor.max(0.008))).clamp(4.0, 35.0);
        self.creak_mode_0
            .configure_bandpass(self.sample_rate_hz, creak_f0, creak_q);
        self.creak_mode_1
            .configure_bandpass(self.sample_rate_hz, creak_f1, creak_q * 0.85);

        // Aeolian vortex-shedding tone: f_s = St * u / d (St = 0.2).
        let d_eff = 0.5 * (frame.diameter_min_m + frame.diameter_max_m);
        let raw_aeolian_hz = aeolian_strouhal_hz(u, d_eff);
        let aeolian_hz = if raw_aeolian_hz > 0.0 {
            raw_aeolian_hz.clamp(20.0, 0.45 * self.sample_rate_hz)
        } else {
            0.0
        };
        if aeolian_hz > 0.0 {
            self.aeolian_bp
                .configure_bandpass(self.sample_rate_hz, aeolian_hz, 14.0);
        }

        // Compute physically grounded component gains (exact zero in calm air).
        let flutter_rms =
            flutter_energy_to_qac_rms(total_energy_j, f64::from(frame.radiation_efficiency));
        let shear_factor = u / (u + 2.5);
        let rustle_gain = if total_energy_j <= 1.0e-12 && u <= 1.0e-4 {
            0.0
        } else {
            (flutter_rms + 0.015 * shear_factor * u.sqrt()) * (0.45 + 0.55 * dryness)
        };

        // Slot dispersion modulates granular leaf flutter rate (Hz).
        let slot_centroid = weighted_cohort_centroid(&frame.cohort_energy_j);
        let mod_rate_hz = (3.5 + 1.2 * u + 4.0 * slot_centroid).clamp(2.0, 35.0);
        let mod_inc = 2.0 * PI * mod_rate_hz / self.sample_rate_hz;

        let bending_moment_proxy = u * u * (1.0 + total_energy_j as f32);
        let creak_gain = if u < 0.25 && total_energy_j < 1.0e-9 {
            0.0
        } else {
            (0.0025 * bending_moment_proxy.sqrt()).min(0.65)
        };
        let creak_rate_hz = (1.5 + 0.45 * u).clamp(1.0, 14.0);
        let creak_inc = creak_rate_hz / self.sample_rate_hz;

        let aeolian_gain = if aeolian_hz <= 0.0 || u <= 0.1 {
            0.0
        } else {
            (0.004 * u * u / (1.0 + 0.12 * u * u)).min(0.28)
        };
        let aeolian_inc = 2.0 * PI * aeolian_hz / self.sample_rate_hz;

        let mut sum_sq = 0.0f64;
        let mut peak = 0.0f32;
        let mut limiter_active = false;

        for sample_out in out.iter_mut() {
            let white = self.rng.next_bipolar();

            // 1. Broadband leaf-on-leaf rustle.
            self.flutter_mod_phase += mod_inc;
            if self.flutter_mod_phase >= 2.0 * PI {
                self.flutter_mod_phase -= 2.0 * PI;
            }
            let granular_env = 0.65 + 0.35 * self.flutter_mod_phase.sin();
            let rustle_in = white * rustle_gain * granular_env;
            let rustle_primary = self.rustle_bp_primary.process(rustle_in);
            let rustle_shimmer = self.rustle_bp_shimmer.process(rustle_in) * (0.25 + 0.75 * dryness);
            let rustle = rustle_primary + rustle_shimmer;

            // 2. Branch creak modal resonator (stick-slip impulse excitation).
            self.creak_pulse_phase += creak_inc;
            let creak_exc = if self.creak_pulse_phase >= 1.0 {
                self.creak_pulse_phase -= 1.0;
                white * creak_gain * 6.0
            } else {
                white * creak_gain * 0.08
            };
            let creak = self.creak_mode_0.process(creak_exc)
                + 0.45 * self.creak_mode_1.process(creak_exc);

            // 3. Aeolian vortex-shedding tone.
            let aeolian = if aeolian_gain > 0.0 {
                self.aeolian_phase += aeolian_inc;
                if self.aeolian_phase >= 2.0 * PI {
                    self.aeolian_phase -= 2.0 * PI;
                }
                let tonal = self.aeolian_phase.sin();
                let shed_noise = self.aeolian_bp.process(white);
                aeolian_gain * (0.55 * tonal + 0.45 * shed_noise)
            } else {
                0.0
            };

            let raw = rustle + creak + aeolian;
            let (limited, active) = self.limiter.process_sample(raw);
            if active {
                limiter_active = true;
            }
            *sample_out = limited;
            sum_sq += f64::from(limited) * f64::from(limited);
            peak = peak.max(limited.abs());
        }

        let rms = (sum_sq / out.len() as f64).sqrt() as f32;
        Ok(FlutterBlockStats {
            rms,
            peak,
            aeolian_freq_hz: aeolian_hz,
            rustle_center_hz,
            limiter_active,
        })
    }
}

fn weighted_cohort_centroid(cohort_energy_j: &[f32; FLUTTER_ENERGY_COHORT_SLOTS]) -> f32 {
    let mut num = 0.0f64;
    let mut den = 0.0f64;
    for (idx, &e) in cohort_energy_j.iter().enumerate() {
        let w = f64::from(e.max(0.0));
        num += w * (idx as f64) / ((FLUTTER_ENERGY_COHORT_SLOTS - 1) as f64);
        den += w;
    }
    if den <= 1.0e-12 {
        0.0
    } else {
        (num / den) as f32
    }
}
