// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Dynamic weather state (rime/glaze ice accretion with melt hysteresis, ~30,000 K
//! dielectric lightning with OUT-05/reduced-motion flash clamping, delayed `.qac`
//! thunder propagation), bounded visual/audio/thermal `FrameFieldBus`, and
//! 128-byte `PhysicalLensOpticsUniformGpu` matching `weather_oit_optics.wgsl`.

use bytemuck::{Pod, Zeroable};

pub const SOUND_SPEED_M_S: f32 = 343.0;
pub const LIGHTNING_PLASMA_TEMP_K: f32 = 30_000.0;
pub const MAX_SAFE_FLASH_HZ: f32 = 2.95;
pub const REDUCED_MOTION_FLASH_HZ: f32 = 1.0;
pub const MAX_RIME_THICKNESS_MM: f32 = 120.0;
pub const MELT_HYSTERESIS_THRESHOLD_C: f32 = 0.5;
pub const MAX_THUNDER_ECHO_TAPS: usize = 8;
pub const FIELD_BUS_MAX_EVENTS: usize = 64;

const RIME_ACCRETION_COEFF_MM_S: f32 = 0.12;
const RIME_MELT_COEFF_MM_S: f32 = 0.004;
const RIME_SUBLIMATION_COEFF_MM_S: f32 = 0.0005;
const FIRE_THERMAL_COUPLING_K_PER_W: f32 = 1.0e-4;

#[inline]
fn sanitize_f32(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

#[inline]
fn sanitize_vec3(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    [
        sanitize_f32(v[0], fallback[0]),
        sanitize_f32(v[1], fallback[1]),
        sanitize_f32(v[2], fallback[2]),
    ]
}

/// Asymmetric rime/glaze ice accretion below `0 C` with slower latent-heat melt
/// hysteresis above `0 C`. Returns clamped thickness in millimetres.
pub fn step_rime_ice_accretion(
    thickness_mm: f32,
    air_temp_c: f32,
    wind_speed_m_s: f32,
    humidity: f32,
    dt_s: f32,
) -> f32 {
    let cur = sanitize_f32(thickness_mm, 0.0).clamp(0.0, MAX_RIME_THICKNESS_MM);
    let dt = sanitize_f32(dt_s, 0.0);
    if dt <= 0.0 {
        return cur;
    }
    let temp = sanitize_f32(air_temp_c, 0.0);
    let wind = sanitize_f32(wind_speed_m_s, 0.0).clamp(0.0, 80.0);
    let rh = sanitize_f32(humidity, 0.0).clamp(0.0, 1.0);

    let delta_mm = if temp < 0.0 && rh > 0.35 {
        let subcool = (-temp).min(15.0) / 10.0;
        let wind_factor = 0.25 + 0.75 * (wind / 10.0).min(3.0);
        let moisture = (rh - 0.35) / 0.65;
        RIME_ACCRETION_COEFF_MM_S * subcool * wind_factor * moisture * dt
    } else if temp > 0.0 {
        // Latent-heat hysteresis deadband slows thaw near 0 C and keeps melt slower than accretion.
        let above_lag = (temp - MELT_HYSTERESIS_THRESHOLD_C).max(0.0);
        let deadband = temp.min(MELT_HYSTERESIS_THRESHOLD_C);
        let melt_rate = RIME_MELT_COEFF_MM_S * above_lag * (1.0 + 0.04 * wind)
            + RIME_SUBLIMATION_COEFF_MM_S * deadband;
        -melt_rate * dt
    } else {
        0.0
    };
    (cur + delta_mm).clamp(0.0, MAX_RIME_THICKNESS_MM)
}

/// Persistent surface rime/glaze ice state driving shader frost sheen and Fresnel coat.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RimeIceState {
    pub thickness_mm: f32,
    pub glaze_fraction: f32,
    pub frost_sheen: f32,
    pub melt_active: bool,
}

impl RimeIceState {
    pub fn step(&mut self, air_temp_c: f32, wind_speed_m_s: f32, humidity: f32, dt_s: f32) {
        let prev = self.thickness_mm;
        let next = step_rime_ice_accretion(prev, air_temp_c, wind_speed_m_s, humidity, dt_s);
        let temp = sanitize_f32(air_temp_c, 0.0);
        let cover = (1.0 - (-next * 0.35).exp()).clamp(0.0, 1.0);
        let rime_ratio = ((-temp + 1.0) / 8.0).clamp(0.0, 1.0);
        self.thickness_mm = next;
        self.glaze_fraction = cover * (1.0 - rime_ratio);
        self.frost_sheen = cover * rime_ratio;
        self.melt_active = next < prev && temp > 0.0;
    }
}

/// Dielectric lightning discharge event (~30,000 K plasma) with mandatory flash clamping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightningStrikeEvent {
    pub pos_m: [f32; 3],
    pub peak_temp_k: f32,
    pub peak_intensity_j: f32,
    pub emissive_flash_hz: f32,
    pub prefers_reduced_motion: bool,
}

impl LightningStrikeEvent {
    pub fn new(
        pos_m: [f32; 3],
        peak_temp_k: f32,
        peak_intensity_j: f32,
        requested_flash_hz: f32,
        prefers_reduced_motion: bool,
    ) -> Self {
        let temp = if peak_temp_k.is_finite() && peak_temp_k > 0.0 {
            peak_temp_k.clamp(10_000.0, 50_000.0)
        } else {
            LIGHTNING_PLASMA_TEMP_K
        };
        let cap = if prefers_reduced_motion { REDUCED_MOTION_FLASH_HZ } else { MAX_SAFE_FLASH_HZ };
        Self {
            pos_m: sanitize_vec3(pos_m, [0.0; 3]),
            peak_temp_k: temp,
            peak_intensity_j: sanitize_f32(peak_intensity_j, 0.0).max(0.0),
            emissive_flash_hz: sanitize_f32(requested_flash_hz, 0.0).clamp(0.0, cap),
            prefers_reduced_motion,
        }
    }

    pub fn effective_flash_hz(&self) -> f32 {
        let cap = if self.prefers_reduced_motion { REDUCED_MOTION_FLASH_HZ } else { MAX_SAFE_FLASH_HZ };
        sanitize_f32(self.emissive_flash_hz, 0.0).clamp(0.0, cap)
    }
}

/// Scheduled `.qac` thunder arrival or terrain reflection cue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThunderCue {
    pub delay_s: f32,
    pub gain: f32,
    pub lowpass_hz: f32,
    pub source_pos_m: [f32; 3],
    pub is_echo: bool,
}

/// Computes direct thunder arrival delay (`d / 343.0`) and attenuated echo taps.
pub fn compute_thunder_cues(
    strike: &LightningStrikeEvent,
    listener_pos_m: [f32; 3],
    terrain_echo_distances_m: &[f32],
) -> Vec<ThunderCue> {
    let sp = sanitize_vec3(strike.pos_m, [0.0; 3]);
    let lp = sanitize_vec3(listener_pos_m, [0.0; 3]);
    let (dx, dy, dz) = (sp[0] - lp[0], sp[1] - lp[1], sp[2] - lp[2]);
    let direct_dist_m = (dx * dx + dy * dy + dz * dz).sqrt();
    let direct_gain = (1.0 / (1.0 + direct_dist_m * 0.001)).clamp(0.0, 1.0);
    let direct_lp_hz = (1800.0 / (1.0 + direct_dist_m * 0.0012)).clamp(140.0, 1800.0);

    let mut cues = Vec::with_capacity(1 + terrain_echo_distances_m.len().min(MAX_THUNDER_ECHO_TAPS));
    cues.push(ThunderCue {
        delay_s: direct_dist_m / SOUND_SPEED_M_S,
        gain: direct_gain,
        lowpass_hz: direct_lp_hz,
        source_pos_m: sp,
        is_echo: false,
    });
    let mut echo_dists: Vec<f32> = terrain_echo_distances_m
        .iter()
        .copied()
        .filter(|d| d.is_finite() && *d > direct_dist_m)
        .collect();
    echo_dists.sort_by(|a, b| a.total_cmp(b));
    let echoes = echo_dists
        .into_iter()
        .take(MAX_THUNDER_ECHO_TAPS)
        .map(|echo_d| ThunderCue {
            delay_s: echo_d / SOUND_SPEED_M_S,
            gain: ((direct_gain * 0.45) / (1.0 + (echo_d - direct_dist_m) / 1200.0)).clamp(0.0, 1.0),
            lowpass_hz: (1200.0 / (1.0 + echo_d * 0.0018)).clamp(110.0, 1200.0),
            source_pos_m: sp,
            is_echo: true,
        });
    cues.extend(echoes);
    cues
}

/// Cross-domain events linking visuals, `.qac` audio, `.emf`, and `.m64` thermal flux.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldBusEvent {
    ThunderArrival { delay_s: f32, gain: f32, lowpass_hz: f32, is_echo: bool },
    CanopyFlutter { world_pos_m: [f32; 3], wind_speed_m_s: f32, acoustic_gain: f32 },
    RapidsRoar { world_pos_m: [f32; 3], flow_speed_m_s: f32, acoustic_gain: f32 },
    FireCrackle { world_pos_m: [f32; 3], intensity: f32, thermal_power_w: f32 },
    RadiativeThermalFlux { world_pos_m: [f32; 3], flux_w_m2: f32, delta_temp_k: f32 },
}

/// Zero-heap bounded per-frame event ring (`<= 64` events/frame).
#[derive(Clone, Debug)]
pub struct FrameFieldBus {
    slots: [Option<FieldBusEvent>; FIELD_BUS_MAX_EVENTS],
    len: usize,
    dropped_count: usize,
}

impl Default for FrameFieldBus {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameFieldBus {
    pub const fn new() -> Self {
        Self { slots: [None; FIELD_BUS_MAX_EVENTS], len: 0, dropped_count: 0 }
    }

    pub fn clear(&mut self) {
        self.slots = [None; FIELD_BUS_MAX_EVENTS];
        self.len = 0;
        self.dropped_count = 0;
    }

    pub fn push(&mut self, event: FieldBusEvent) -> bool {
        if self.len >= FIELD_BUS_MAX_EVENTS {
            self.dropped_count += 1;
            return false;
        }
        self.slots[self.len] = Some(event);
        self.len += 1;
        true
    }

    pub fn push_thunder_cues(&mut self, cues: &[ThunderCue]) -> usize {
        cues.iter()
            .filter(|c| {
                self.push(FieldBusEvent::ThunderArrival {
                    delay_s: c.delay_s,
                    gain: c.gain,
                    lowpass_hz: c.lowpass_hz,
                    is_echo: c.is_echo,
                })
            })
            .count()
    }

    pub fn len(&self) -> usize { self.len }
    pub fn is_empty(&self) -> bool { self.len == 0 }
    pub fn dropped_count(&self) -> usize { self.dropped_count }
    pub fn iter(&self) -> impl Iterator<Item = &FieldBusEvent> {
        self.slots[..self.len].iter().filter_map(|e| e.as_ref())
    }

    pub fn audio_cue_count(&self) -> usize {
        self.iter()
            .filter(|e| !matches!(e, FieldBusEvent::RadiativeThermalFlux { .. }))
            .count()
    }

    /// Aggregates `.m64` delta-T contribution from radiative flux and fire crackle events.
    pub fn total_thermal_delta_k(&self) -> f32 {
        self.iter().fold(0.0f32, |acc, ev| match *ev {
            FieldBusEvent::RadiativeThermalFlux { delta_temp_k, .. } => {
                acc + sanitize_f32(delta_temp_k, 0.0)
            }
            FieldBusEvent::FireCrackle { thermal_power_w, .. } => {
                acc + sanitize_f32(thermal_power_w, 0.0).max(0.0) * FIRE_THERMAL_COUPLING_K_PER_W
            }
            _ => acc,
        })
    }
}

/// Selectable tonemapper matching `WO_TONEMAP_*` in `weather_oit_optics.wgsl`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(u32)]
pub enum TonemapMode {
    #[default]
    KhronosPbrNeutral = 0,
    AgX = 1,
    Aces20 = 2,
}

/// 128-byte uniform layout matching `PhysicalLensOpticsUniform` in `weather_oit_optics.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct PhysicalLensOpticsUniformGpu {
    pub exposure_and_lux: [f32; 4],        // [exposure_mul, ambient_lux, focal_length_mm, f_stop]
    pub flare_and_ca: [f32; 4],            // [starburst, anamorphic_flare, lateral_ca_px, long_ca_px]
    pub vignette_halation_grain: [f32; 4], // [vignette, halation, sensor_grain, dither_strength]
    pub purkinje_and_blades: [f32; 4],     // [purkinje, aperture_blades, sensor_half_diag_mm, flare_thr]
    pub cdl_slope: [f32; 4],               // [slope_r, slope_g, slope_b, saturation]
    pub cdl_offset: [f32; 4],              // [offset_r, offset_g, offset_b, oklab_hue_shift_rad]
    pub cdl_power: [f32; 4],               // [power_r, power_g, power_b, oklab_chroma_scale]
    pub mode_flags: [u32; 4],              // [scientific_mode, tonemap_mode, frame_seed, is_srgb]
}

const _: () = assert!(core::mem::size_of::<PhysicalLensOpticsUniformGpu>() == 128);

impl Default for PhysicalLensOpticsUniformGpu {
    fn default() -> Self {
        Self {
            exposure_and_lux: [1.0, 1000.0, 35.0, 2.8],
            flare_and_ca: [0.25, 0.15, 0.6, 0.25],
            vignette_halation_grain: [0.35, 0.2, 0.015, 0.5],
            purkinje_and_blades: [0.65, 7.0, 21.63, 2.0],
            cdl_slope: [1.0, 1.0, 1.0, 1.0],
            cdl_offset: [0.0; 4],
            cdl_power: [1.0, 1.0, 1.0, 1.0],
            mode_flags: [0, TonemapMode::AgX as u32, 0, 1],
        }
    }
}

/// Sanitizes lens uniforms and enforces strict scientific-mode bypass: zeroes all
/// artistic imperfections, Purkinje shift, and grading, forcing `KhronosPbrNeutral`.
pub fn enforce_scientific_mode_bypass(
    mut u: PhysicalLensOpticsUniformGpu,
    scientific_mode: bool,
) -> PhysicalLensOpticsUniformGpu {
    u.exposure_and_lux[0] = sanitize_f32(u.exposure_and_lux[0], 1.0).clamp(1.0e-5, 1.0e4);
    u.exposure_and_lux[1] = sanitize_f32(u.exposure_and_lux[1], 100.0).max(1.0e-4);
    u.exposure_and_lux[2] = sanitize_f32(u.exposure_and_lux[2], 35.0).clamp(1.0, 800.0);
    u.exposure_and_lux[3] = sanitize_f32(u.exposure_and_lux[3], 2.8).clamp(0.7, 64.0);

    if scientific_mode {
        u.flare_and_ca = [0.0; 4];
        u.vignette_halation_grain = [0.0; 4];
        u.purkinje_and_blades[0] = 0.0;
        u.cdl_slope = [1.0; 4];
        u.cdl_offset = [0.0; 4];
        u.cdl_power = [1.0; 4];
        u.mode_flags[0] = 1;
        u.mode_flags[1] = TonemapMode::KhronosPbrNeutral as u32;
        return u;
    }
    u.flare_and_ca[0] = sanitize_f32(u.flare_and_ca[0], 0.0).clamp(0.0, 2.0);
    u.flare_and_ca[1] = sanitize_f32(u.flare_and_ca[1], 0.0).clamp(0.0, 2.0);
    u.flare_and_ca[2] = sanitize_f32(u.flare_and_ca[2], 0.0).clamp(0.0, 12.0);
    u.flare_and_ca[3] = sanitize_f32(u.flare_and_ca[3], 0.0).clamp(0.0, 8.0);
    u.vignette_halation_grain[0] = sanitize_f32(u.vignette_halation_grain[0], 0.0).clamp(0.0, 1.0);
    u.vignette_halation_grain[1] = sanitize_f32(u.vignette_halation_grain[1], 0.0).clamp(0.0, 1.0);
    u.vignette_halation_grain[2] = sanitize_f32(u.vignette_halation_grain[2], 0.0).clamp(0.0, 0.25);
    u.vignette_halation_grain[3] = sanitize_f32(u.vignette_halation_grain[3], 0.0).clamp(0.0, 4.0);
    u.purkinje_and_blades[0] = sanitize_f32(u.purkinje_and_blades[0], 0.0).clamp(0.0, 1.0);
    u.purkinje_and_blades[1] = sanitize_f32(u.purkinje_and_blades[1], 7.0).clamp(3.0, 12.0);
    u.purkinje_and_blades[2] = sanitize_f32(u.purkinje_and_blades[2], 21.63).clamp(1.0, 100.0);
    u.purkinje_and_blades[3] = sanitize_f32(u.purkinje_and_blades[3], 2.0).max(0.1);
    u.cdl_slope = [
        sanitize_f32(u.cdl_slope[0], 1.0).max(0.0),
        sanitize_f32(u.cdl_slope[1], 1.0).max(0.0),
        sanitize_f32(u.cdl_slope[2], 1.0).max(0.0),
        sanitize_f32(u.cdl_slope[3], 1.0).max(0.0),
    ];
    u.cdl_offset = [
        sanitize_f32(u.cdl_offset[0], 0.0),
        sanitize_f32(u.cdl_offset[1], 0.0),
        sanitize_f32(u.cdl_offset[2], 0.0),
        sanitize_f32(u.cdl_offset[3], 0.0),
    ];
    u.cdl_power = [
        sanitize_f32(u.cdl_power[0], 1.0).clamp(0.1, 8.0),
        sanitize_f32(u.cdl_power[1], 1.0).clamp(0.1, 8.0),
        sanitize_f32(u.cdl_power[2], 1.0).clamp(0.1, 8.0),
        sanitize_f32(u.cdl_power[3], 1.0).max(0.0),
    ];
    u.mode_flags[0] = 0;
    if u.mode_flags[1] > TonemapMode::Aces20 as u32 {
        u.mode_flags[1] = TonemapMode::KhronosPbrNeutral as u32;
    }
    u
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rime_accretion_and_melt_hysteresis() {
        let mut state = RimeIceState::default();
        state.step(-5.0, 10.0, 1.0, 10.0);
        let accreted = state.thickness_mm;
        assert!(accreted > 0.5 && !state.melt_active);

        let near_zero_loss = accreted - step_rime_ice_accretion(accreted, 0.2, 10.0, 1.0, 10.0);
        state.step(5.0, 10.0, 1.0, 10.0);
        let symmetric_loss = accreted - state.thickness_mm;
        assert!(state.melt_active && symmetric_loss > near_zero_loss && symmetric_loss < accreted);
        assert_eq!(step_rime_ice_accretion(2.0, -5.0, 10.0, 1.0, f32::NAN), 2.0);
    }

    #[test]
    fn lightning_temp_and_flash_rate_clamps() {
        let normal = LightningStrikeEvent::new([0.0, 50.0, 0.0], 0.0, 1.0e9, 12.0, false);
        assert_eq!(normal.peak_temp_k, 30_000.0);
        assert_eq!(normal.effective_flash_hz(), MAX_SAFE_FLASH_HZ);

        let reduced = LightningStrikeEvent::new([0.0, 50.0, 0.0], 30_000.0, 1.0e9, 2.9, true);
        assert_eq!(reduced.effective_flash_hz(), REDUCED_MOTION_FLASH_HZ);
    }

    #[test]
    fn thunder_delay_matches_speed_of_sound_and_sorts_echoes() {
        let strike = LightningStrikeEvent::new([343.0, 0.0, 0.0], 30_000.0, 1.0e9, 1.0, false);
        let cues = compute_thunder_cues(&strike, [0.0; 3], &[1029.0, 686.0, -5.0, f32::NAN]);
        assert_eq!(cues.len(), 3);
        assert!(!cues[0].is_echo && (cues[0].delay_s - 1.0).abs() < 1.0e-5);
        assert!(cues[1].is_echo && (cues[1].delay_s - 2.0).abs() < 1.0e-5 && cues[1].gain < cues[0].gain);
        assert!(cues[2].is_echo && (cues[2].delay_s - 3.0).abs() < 1.0e-5 && cues[2].gain < cues[1].gain);

        let unsorted = [
            5000.0, 4800.0, 4600.0, 4400.0, 4200.0, 4000.0, 3800.0, 3600.0,
            700.0, 500.0, f32::INFINITY, -10.0, 900.0,
        ];
        let sorted = compute_thunder_cues(&strike, [0.0; 3], &unsorted);
        assert_eq!(sorted.len(), 1 + MAX_THUNDER_ECHO_TAPS);
        assert!((sorted[1].delay_s - 500.0 / SOUND_SPEED_M_S).abs() < 1.0e-5);
        assert!((sorted[2].delay_s - 700.0 / SOUND_SPEED_M_S).abs() < 1.0e-5);
        assert!((sorted[3].delay_s - 900.0 / SOUND_SPEED_M_S).abs() < 1.0e-5);
        assert!(sorted.windows(2).all(|w| w[0].delay_s <= w[1].delay_s));
    }

    #[test]
    fn field_bus_bounds_overflow_and_accumulates_thermal_flux() {
        let mut bus = FrameFieldBus::new();
        for i in 0..70 {
            let ok = bus.push(FieldBusEvent::RadiativeThermalFlux {
                world_pos_m: [i as f32, 0.0, 0.0],
                flux_w_m2: 100.0,
                delta_temp_k: 0.25,
            });
            assert_eq!(ok, i < FIELD_BUS_MAX_EVENTS);
        }
        assert_eq!(bus.len(), FIELD_BUS_MAX_EVENTS);
        assert_eq!(bus.dropped_count(), 6);
        assert!((bus.total_thermal_delta_k() - 16.0).abs() < 1.0e-4);
    }

    #[test]
    fn scientific_mode_zeroes_lens_imperfections_and_forces_pbr_neutral() {
        let mut u = PhysicalLensOpticsUniformGpu::default();
        u.exposure_and_lux[0] = f32::NAN;
        u.cdl_slope = [1.4, 0.8, 1.2, 1.5];
        u.cdl_offset = [0.1, -0.05, 0.02, 0.4];
        u.cdl_power = [1.1, 0.9, 1.3, 1.25];
        u.mode_flags[1] = TonemapMode::Aces20 as u32;

        let sci = enforce_scientific_mode_bypass(u, true);
        assert_eq!(sci.exposure_and_lux[0], 1.0);
        assert_eq!(sci.flare_and_ca, [0.0; 4]);
        assert_eq!(sci.vignette_halation_grain, [0.0; 4]);
        assert_eq!(sci.purkinje_and_blades[0], 0.0);
        assert_eq!((sci.cdl_slope, sci.cdl_offset, sci.cdl_power), ([1.0; 4], [0.0; 4], [1.0; 4]));
        assert_eq!(sci.mode_flags[0], 1);
        assert_eq!(sci.mode_flags[1], TonemapMode::KhronosPbrNeutral as u32);

        let mut bad = PhysicalLensOpticsUniformGpu::default();
        bad.cdl_slope = [f32::NAN, f32::INFINITY, -2.0, f32::NEG_INFINITY];
        bad.cdl_offset = [f32::NAN, f32::INFINITY, -0.1, f32::NEG_INFINITY];
        bad.cdl_power = [f32::NAN, 99.0, 0.01, f32::INFINITY];
        let cleaned = enforce_scientific_mode_bypass(bad, false);
        assert_eq!(cleaned.cdl_slope, [1.0, 1.0, 0.0, 1.0]);
        assert_eq!(cleaned.cdl_offset, [0.0, 0.0, -0.1, 0.0]);
        assert_eq!(cleaned.cdl_power, [1.0, 8.0, 0.1, 1.0]);
    }
}
