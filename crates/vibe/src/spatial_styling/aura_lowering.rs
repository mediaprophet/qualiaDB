// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Coupled `aura`/`pulse` directive lowering to physical OpenPBR slab deltas,
//! `.emf` solar-sky radiometric locking, and Poet Two-Speed Live Polish outputs.
//!
//! - Moisture coupling lowers `surface.moisture = x` simultaneously into:
//!   (a) substrate pore darkening (Lekner-Dorf internal reflection),
//!   (b) `IOR ≈ 1.333` liquid dielectric top-coat,
//!   (c) micro-normal damping, and
//!   (d) increased heat capacity and evaporative cooling flux.
//! - Radiometric lock derives coherent sky radiance, Rayleigh/Mie aerosol mist,
//!   and Cox-Munk water reflection roughness from one shared `.emf` tensor.

use crate::crypto::sha256_bytes;
use crate::spatial_styling::openpbr_slabs::{OpenPbrError, OpenPbrSlabStack, RgbLinear};
use std::collections::BTreeMap;

/// Liquid water index of refraction at 20°C / 589 nm.
pub const WATER_IOR_20C: f32 = 1.333;
/// Liquid water specific heat capacity (J·kg⁻¹·K⁻¹).
pub const WATER_SPECIFIC_HEAT_J_KG_K: f32 = 4_184.0;
/// Characteristic evaporative cooling coefficient (W·m⁻²) at unit moisture and dryness.
pub const EVAPORATIVE_COOLING_COEFF_W_M2: f32 = 320.0;

/// Poet Two-Speed Live Polish lowering target (`NS-WP5` task 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolishSpeed {
    /// Live 60–120 Hz scrub target emitting flat Tier-1 uniform vectors (zero PSO recompile).
    Speed1LiveUniform,
    /// Sealed `.hmc` compaction target freezing constants for `NS-WP3` e-graph optimization.
    Speed2SealedCompaction,
}

/// 4-way physically coupled moisture result derived from `aura surface.moisture = x`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoistureCouplingResult {
    pub moisture: f32,
    pub updated_slab: OpenPbrSlabStack,
    pub pore_darkening_factor: f32,
    pub liquid_coat_ior: f32,
    pub liquid_coat_weight: f32,
    pub micro_normal_damping: f32,
    pub heat_capacity_multiplier: f32,
    pub evaporative_cooling_w_m2: f32,
}

/// Shared `.emf` solar-sky tensor locking sky, aerosol mist, and water roughness.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolarSkyTensor {
    pub sun_elevation_rad: f32,
    pub sun_azimuth_rad: f32,
    pub rayleigh_optical_depth: f32,
    pub mie_turbidity: f32,
    pub wind_speed_m_s: f32,
    pub cloud_fraction: f32,
    pub peak_nits_ceiling: f32,
}

/// Coherently locked radiometric state derived from a single [`SolarSkyTensor`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadiometricLockState {
    pub sky_zenith_radiance: [f32; 3],
    pub solar_direct_irradiance: [f32; 3],
    pub rayleigh_mist_extinction: f32,
    pub mie_aerosol_extinction: f32,
    pub water_reflection_roughness: f32,
    pub tensor_digest: [u8; 32],
}

/// High-level coupled `aura` / `pulse` directive lowered by `NS-WP5`.
#[derive(Debug, Clone, PartialEq)]
pub enum AuraDirective {
    SurfaceMoisture {
        moisture: f32,
        porosity: f32,
        relative_humidity: f32,
        base_heat_capacity_j_kg_k: f32,
    },
    RadiometricLock(SolarSkyTensor),
    PulseExcitation {
        topic: String,
        intensity: f32,
        duration_s: f32,
    },
}

/// Flat `std140`/`std430`-compatible Tier-1 uniform packet for 60–120 Hz live scrubbing.
#[derive(Debug, Clone, PartialEq)]
pub struct LoweredSpeed1Uniforms {
    pub target_tier: &'static str,
    pub recompile_required: bool,
    pub uniform_vec4s: Vec<[f32; 4]>,
    pub updated_slab: OpenPbrSlabStack,
    pub radiometric_lock: Option<RadiometricLockState>,
}

/// Frozen constant map emitted on `.hmc` seal for downstream `NS-WP3` e-graph compaction.
#[derive(Debug, Clone, PartialEq)]
pub struct LoweredSpeed2Sealed {
    pub egraph_compaction_ready: bool,
    pub frozen_constants: BTreeMap<String, f32>,
    pub canonical_sha256: [u8; 32],
    pub sealed_slab: OpenPbrSlabStack,
    pub radiometric_lock: Option<RadiometricLockState>,
}

/// Speed-tagged output from [`lower_aura_directives`].
#[derive(Debug, Clone, PartialEq)]
pub enum LoweredAuraOutput {
    Speed1(LoweredSpeed1Uniforms),
    Speed2(LoweredSpeed2Sealed),
}

/// Errors produced during fail-closed `aura`/`pulse` lowering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AuraLoweringError {
    NonFiniteInput(&'static str),
    UnitRangeViolated { field: &'static str, value: f32 },
    InvalidPositiveScalar { field: &'static str, value: f32 },
    InvalidSolarElevation(f32),
    NegativeParameter(&'static str),
    SlabError(OpenPbrError),
}

impl From<OpenPbrError> for AuraLoweringError {
    fn from(err: OpenPbrError) -> Self {
        Self::SlabError(err)
    }
}

fn check_unit(value: f32, field: &'static str) -> Result<(), AuraLoweringError> {
    if !value.is_finite() {
        return Err(AuraLoweringError::NonFiniteInput(field));
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(AuraLoweringError::UnitRangeViolated { field, value });
    }
    Ok(())
}

fn check_non_neg(value: f32, field: &'static str) -> Result<(), AuraLoweringError> {
    if !value.is_finite() {
        return Err(AuraLoweringError::NonFiniteInput(field));
    }
    if value < 0.0 {
        return Err(AuraLoweringError::NegativeParameter(field));
    }
    Ok(())
}

/// Lower `aura surface.moisture = x` into coupled optical, normal, and thermal deltas.
pub fn lower_moisture_coupling(
    base_slab: &OpenPbrSlabStack,
    moisture: f32,
    porosity: f32,
    relative_humidity: f32,
    base_heat_capacity_j_kg_k: f32,
) -> Result<MoistureCouplingResult, AuraLoweringError> {
    base_slab.validate_energy_conservation()?;
    check_unit(moisture, "moisture")?;
    check_unit(porosity, "porosity")?;
    check_unit(relative_humidity, "relative_humidity")?;
    if !base_heat_capacity_j_kg_k.is_finite() || base_heat_capacity_j_kg_k <= 0.0 {
        return Err(AuraLoweringError::InvalidPositiveScalar {
            field: "base_heat_capacity_j_kg_k",
            value: base_heat_capacity_j_kg_k,
        });
    }

    // (a) Porous substrate darkening via internal reflection in water-filled pores.
    let pore_darkening_factor = (1.0 - 0.55 * porosity * moisture).clamp(0.25, 1.0);
    // (b) Liquid dielectric top coat with water IOR ≈ 1.333.
    let liquid_coat_weight = moisture;
    let liquid_coat_ior = WATER_IOR_20C;
    // (c) Micro-normal damping as thin water film smooths surface micro-relief.
    let micro_normal_damping = (1.0 - 0.65 * moisture).clamp(0.15, 1.0);
    // (d) Volumetric heat-capacity increase and latent evaporative cooling flux.
    let effective_c = (base_heat_capacity_j_kg_k as f64)
        + (porosity as f64) * (moisture as f64) * (WATER_SPECIFIC_HEAT_J_KG_K as f64);
    let heat_capacity_multiplier = (effective_c / (base_heat_capacity_j_kg_k as f64)) as f32;
    if !heat_capacity_multiplier.is_finite() || heat_capacity_multiplier <= 0.0 {
        return Err(AuraLoweringError::NonFiniteInput("heat_capacity_multiplier"));
    }
    let evaporative_cooling_w_m2 =
        moisture * (1.0 - relative_humidity).max(0.0) * EVAPORATIVE_COOLING_COEFF_W_M2;

    let mut updated = *base_slab;
    updated.diffuse.color = RgbLinear([
        updated.diffuse.color.0[0] * pore_darkening_factor,
        updated.diffuse.color.0[1] * pore_darkening_factor,
        updated.diffuse.color.0[2] * pore_darkening_factor,
    ]);
    if moisture > 0.0 {
        updated.specular_coat.weight = updated.specular_coat.weight.max(liquid_coat_weight);
        updated.specular_coat.ior = liquid_coat_ior;
        updated.specular_coat.roughness =
            (updated.specular_coat.roughness * (1.0 - 0.85 * moisture)).clamp(0.02, 1.0);
        updated.specular_coat.darkening = (porosity * moisture).clamp(0.0, 1.0);
    }
    updated.micro_normal_scale = (updated.micro_normal_scale * micro_normal_damping).clamp(0.0, 1.0);
    updated.validate_energy_conservation()?;

    Ok(MoistureCouplingResult {
        moisture,
        updated_slab: updated,
        pore_darkening_factor,
        liquid_coat_ior,
        liquid_coat_weight,
        micro_normal_damping,
        heat_capacity_multiplier,
        evaporative_cooling_w_m2,
    })
}

/// Derive coherent sky, mist, and water reflection roughness from one `.emf` solar-sky tensor.
pub fn lower_radiometric_lock(
    tensor: &SolarSkyTensor,
) -> Result<RadiometricLockState, AuraLoweringError> {
    let half_pi = core::f32::consts::FRAC_PI_2;
    if !tensor.sun_elevation_rad.is_finite()
        || !(-half_pi..=half_pi).contains(&tensor.sun_elevation_rad)
    {
        return Err(AuraLoweringError::InvalidSolarElevation(tensor.sun_elevation_rad));
    }
    if !tensor.sun_azimuth_rad.is_finite() {
        return Err(AuraLoweringError::NonFiniteInput("sun_azimuth_rad"));
    }
    check_non_neg(tensor.rayleigh_optical_depth, "rayleigh_optical_depth")?;
    check_non_neg(tensor.mie_turbidity, "mie_turbidity")?;
    check_non_neg(tensor.wind_speed_m_s, "wind_speed_m_s")?;
    check_unit(tensor.cloud_fraction, "cloud_fraction")?;
    if !tensor.peak_nits_ceiling.is_finite() || tensor.peak_nits_ceiling <= 0.0 {
        return Err(AuraLoweringError::InvalidPositiveScalar {
            field: "peak_nits_ceiling",
            value: tensor.peak_nits_ceiling,
        });
    }

    let sin_el = tensor.sun_elevation_rad.sin();
    let daylight = sin_el.max(0.0);
    // Kasten-Young style bounded airmass proxy (avoid horizon singularity).
    let airmass = if daylight > 0.02 {
        (1.0 / (daylight + 0.05)).min(20.0)
    } else {
        20.0
    };

    let (daylight_f64, cloud_f64, ceiling_f64) = (daylight as f64, tensor.cloud_fraction as f64, tensor.peak_nits_ceiling as f64);
    let rayleigh_rgb = [0.45_f64, 1.00, 2.15].map(|w| (tensor.rayleigh_optical_depth as f64) * w);
    let mie_rgb = [0.04_f64, 0.05, 0.06].map(|w| (tensor.mie_turbidity as f64) * w);
    let base_solar = 100.0 * daylight_f64 * (1.0 - 0.72 * cloud_f64);
    let mut solar_direct_irradiance = [0.0f32; 3];
    let mut sky_zenith_radiance = [0.0f32; 3];
    for c in 0..3 {
        let tau = (rayleigh_rgb[c] + mie_rgb[c]) * (airmass as f64);
        let direct = (base_solar * (-tau).exp()).clamp(0.0, ceiling_f64) as f32;
        let ratio = if rayleigh_rgb[c].is_finite() { rayleigh_rgb[c] / (1.0 + rayleigh_rgb[c]) } else { 1.0 };
        let clear = 0.04 + 14.0 * daylight_f64 * ratio;
        let overcast = 0.04 + 10.0 * daylight_f64;
        let sky = (clear * (1.0 - cloud_f64) + overcast * cloud_f64).clamp(0.0, ceiling_f64) as f32;
        if !direct.is_finite() || !sky.is_finite() {
            return Err(AuraLoweringError::NonFiniteInput("radiometric_lock_output"));
        }
        solar_direct_irradiance[c] = direct;
        sky_zenith_radiance[c] = sky;
    }
    let rayleigh_mist_extinction = tensor.rayleigh_optical_depth * 0.00018;
    let mie_aerosol_extinction = tensor.mie_turbidity * 0.0012 * (1.0 + 0.6 * tensor.cloud_fraction);
    let slope_var = 0.003 + 0.00512 * tensor.wind_speed_m_s;
    let water_reflection_roughness = slope_var.sqrt().clamp(0.015, 0.45);
    if !rayleigh_mist_extinction.is_finite() || !mie_aerosol_extinction.is_finite() || !water_reflection_roughness.is_finite() {
        return Err(AuraLoweringError::NonFiniteInput("radiometric_lock_output"));
    }

    let mut digest_input = [0u8; 32];
    digest_input[0..4].copy_from_slice(&tensor.sun_elevation_rad.to_bits().to_be_bytes());
    digest_input[4..8].copy_from_slice(&tensor.sun_azimuth_rad.to_bits().to_be_bytes());
    digest_input[8..12].copy_from_slice(&tensor.rayleigh_optical_depth.to_bits().to_be_bytes());
    digest_input[12..16].copy_from_slice(&tensor.mie_turbidity.to_bits().to_be_bytes());
    digest_input[16..20].copy_from_slice(&tensor.wind_speed_m_s.to_bits().to_be_bytes());
    digest_input[20..24].copy_from_slice(&tensor.cloud_fraction.to_bits().to_be_bytes());
    digest_input[24..28].copy_from_slice(&tensor.peak_nits_ceiling.to_bits().to_be_bytes());
    digest_input[28..32].copy_from_slice(b"EMF1");

    Ok(RadiometricLockState {
        sky_zenith_radiance,
        solar_direct_irradiance,
        rayleigh_mist_extinction,
        mie_aerosol_extinction,
        water_reflection_roughness,
        tensor_digest: sha256_bytes(&digest_input),
    })
}

/// Lower a sequence of `aura`/`pulse` directives into either Speed-1 live uniforms or Speed-2 sealed constants.
pub fn lower_aura_directives(
    base_slab: &OpenPbrSlabStack,
    directives: &[AuraDirective],
    speed: PolishSpeed,
) -> Result<LoweredAuraOutput, AuraLoweringError> {
    let mut slab = *base_slab;
    slab.validate_energy_conservation()?;
    let mut lock: Option<RadiometricLockState> = None;
    let mut last_moisture: Option<MoistureCouplingResult> = None;
    let mut pulse_energy = 0.0f32;
    let mut frozen = BTreeMap::new();

    for d in directives {
        match d {
            AuraDirective::SurfaceMoisture {
                moisture,
                porosity,
                relative_humidity,
                base_heat_capacity_j_kg_k,
            } => {
                let m = lower_moisture_coupling(
                    &slab,
                    *moisture,
                    *porosity,
                    *relative_humidity,
                    *base_heat_capacity_j_kg_k,
                )?;
                slab = m.updated_slab;
                frozen.insert("moisture.value".into(), m.moisture);
                frozen.insert("moisture.pore_darkening".into(), m.pore_darkening_factor);
                frozen.insert("moisture.liquid_coat_ior".into(), m.liquid_coat_ior);
                frozen.insert("moisture.micro_normal_damping".into(), m.micro_normal_damping);
                frozen.insert("moisture.heat_capacity_mult".into(), m.heat_capacity_multiplier);
                frozen.insert("moisture.evap_cooling_w_m2".into(), m.evaporative_cooling_w_m2);
                last_moisture = Some(m);
            }
            AuraDirective::RadiometricLock(tensor) => {
                let state = lower_radiometric_lock(tensor)?;
                frozen.insert("emf.rayleigh_mist_ext".into(), state.rayleigh_mist_extinction);
                frozen.insert("emf.mie_aerosol_ext".into(), state.mie_aerosol_extinction);
                frozen.insert("emf.water_roughness".into(), state.water_reflection_roughness);
                lock = Some(state);
            }
            AuraDirective::PulseExcitation {
                topic,
                intensity,
                duration_s,
            } => {
                check_non_neg(*intensity, "pulse.intensity")?;
                check_non_neg(*duration_s, "pulse.duration_s")?;
                let next_pulse = pulse_energy + *intensity;
                if !next_pulse.is_finite() {
                    return Err(AuraLoweringError::NonFiniteInput("pulse.intensity_sum"));
                }
                pulse_energy = next_pulse;
                frozen.insert(format!("pulse.{topic}.intensity"), *intensity);
                frozen.insert(format!("pulse.{topic}.duration_s"), *duration_s);
            }
        }
    }

    match speed {
        PolishSpeed::Speed1LiveUniform => {
            let m = last_moisture;
            let l = lock.unwrap_or(RadiometricLockState {
                sky_zenith_radiance: [0.0; 3],
                solar_direct_irradiance: [0.0; 3],
                rayleigh_mist_extinction: 0.0,
                mie_aerosol_extinction: 0.0,
                water_reflection_roughness: slab.dielectric_base.roughness,
                tensor_digest: [0u8; 32],
            });
            let uniform_vec4s = vec![
                [
                    slab.diffuse.color.0[0],
                    slab.diffuse.color.0[1],
                    slab.diffuse.color.0[2],
                    slab.micro_normal_scale,
                ],
                [
                    slab.specular_coat.weight,
                    slab.specular_coat.ior,
                    slab.specular_coat.roughness,
                    m.map_or(1.0, |v| v.heat_capacity_multiplier),
                ],
                [
                    l.sky_zenith_radiance[0],
                    l.sky_zenith_radiance[1],
                    l.sky_zenith_radiance[2],
                    l.water_reflection_roughness,
                ],
                [
                    l.rayleigh_mist_extinction,
                    l.mie_aerosol_extinction,
                    m.map_or(0.0, |v| v.evaporative_cooling_w_m2),
                    pulse_energy,
                ],
            ];
            Ok(LoweredAuraOutput::Speed1(LoweredSpeed1Uniforms {
                target_tier: "tier1_uniform",
                recompile_required: false,
                uniform_vec4s,
                updated_slab: slab,
                radiometric_lock: lock,
            }))
        }
        PolishSpeed::Speed2SealedCompaction => {
            let mut hash_buf = Vec::with_capacity(frozen.len() * 24 + 32);
            for (k, v) in &frozen {
                hash_buf.extend_from_slice(&(k.len() as u32).to_be_bytes());
                hash_buf.extend_from_slice(k.as_bytes());
                hash_buf.extend_from_slice(&v.to_bits().to_be_bytes());
            }
            if let Some(l) = lock {
                hash_buf.extend_from_slice(&l.tensor_digest);
            }
            Ok(LoweredAuraOutput::Speed2(LoweredSpeed2Sealed {
                egraph_compaction_ready: true,
                frozen_constants: frozen,
                canonical_sha256: sha256_bytes(&hash_buf),
                sealed_slab: slab,
                radiometric_lock: lock,
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moisture_couples_all_four_physical_channels() {
        let dry = OpenPbrSlabStack::matte_stone();
        let wet = lower_moisture_coupling(&dry, 0.82, 0.65, 0.40, 840.0).unwrap();
        assert!(wet.pore_darkening_factor < 1.0);
        assert!(wet.updated_slab.diffuse.color.0[0] < dry.diffuse.color.0[0]);
        assert!((wet.liquid_coat_ior - 1.333).abs() < 1e-6);
        assert!((wet.liquid_coat_weight - 0.82).abs() < 1e-6);
        assert!(wet.micro_normal_damping < 1.0);
        assert!(wet.updated_slab.micro_normal_scale < dry.micro_normal_scale);
        assert!(wet.heat_capacity_multiplier > 1.0);
        assert!(wet.evaporative_cooling_w_m2 > 0.0);
        assert!(lower_moisture_coupling(&dry, 1.2, 0.5, 0.5, 840.0).is_err());
    }

    #[test]
    fn diurnal_emf_radiometric_lock_and_two_speed_lowering() {
        let noon = SolarSkyTensor {
            sun_elevation_rad: 1.1, sun_azimuth_rad: 0.3, rayleigh_optical_depth: 0.14,
            mie_turbidity: 2.0, wind_speed_m_s: 3.0, cloud_fraction: 0.1, peak_nits_ceiling: 1000.0,
        };
        let dusk = SolarSkyTensor { sun_elevation_rad: 0.08, wind_speed_m_s: 12.0, cloud_fraction: 0.6, ..noon };
        let l_noon = lower_radiometric_lock(&noon).unwrap();
        let l_dusk = lower_radiometric_lock(&dusk).unwrap();
        assert!(l_noon.solar_direct_irradiance[1] > l_dusk.solar_direct_irradiance[1]);
        assert!(l_dusk.water_reflection_roughness > l_noon.water_reflection_roughness);
        assert!(l_dusk.mie_aerosol_extinction > l_noon.mie_aerosol_extinction);
        assert_ne!(l_noon.tensor_digest, l_dusk.tensor_digest);
        let dirs = vec![AuraDirective::RadiometricLock(noon)];
        assert!(matches!(
            lower_aura_directives(&OpenPbrSlabStack::matte_stone(), &dirs, PolishSpeed::Speed1LiveUniform).unwrap(),
            LoweredAuraOutput::Speed1(u) if !u.recompile_required && u.uniform_vec4s.len() == 4
        ));
        assert!(matches!(
            lower_aura_directives(&OpenPbrSlabStack::matte_stone(), &dirs, PolishSpeed::Speed2SealedCompaction).unwrap(),
            LoweredAuraOutput::Speed2(s) if s.egraph_compaction_ready
        ));
    }

    #[test]
    fn overflow_and_zero_moisture_regressions() {
        let mut coated = OpenPbrSlabStack::matte_stone();
        coated.specular_coat.ior = 1.56;
        let zero = lower_moisture_coupling(&coated, 0.0, 0.5, 0.5, 840.0).unwrap();
        assert!((zero.updated_slab.specular_coat.ior - 1.56).abs() < 1e-6);
        assert!(matches!(
            lower_moisture_coupling(&coated, 0.5, 0.5, 0.5, 1e-38),
            Err(AuraLoweringError::NonFiniteInput("heat_capacity_multiplier"))
        ));
        let overflow_pulses = vec![
            AuraDirective::PulseExcitation { topic: "a".into(), intensity: f32::MAX, duration_s: 1.0 },
            AuraDirective::PulseExcitation { topic: "b".into(), intensity: f32::MAX, duration_s: 1.0 },
        ];
        assert!(matches!(
            lower_aura_directives(&coated, &overflow_pulses, PolishSpeed::Speed1LiveUniform),
            Err(AuraLoweringError::NonFiniteInput("pulse.intensity_sum"))
        ));
    }
}
