//! Coupled 5-container N3Logic specialization (`.emf`, `.m64`, `.qac`, `.10d`, `.p64`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//! Zero-heap Stage 2 specialization enforcing Stokes admissibility, monochromatic collapse,
//! Sellmeier/Cauchy complex IOR dispersion, acoustic density coupling, `HOLO 0x0306` SIMD slice
//! unpacking metadata, and Tier-4 `.p64` L1 I-cache/weight budgets.

use crate::NQuin;

use super::{predicates as P, unpack_bool, unpack_float, unpack_int};

/// Holographic 10D v2 section kind (`HOLO = 0x0306`).
pub const HOLO_SECTION_KIND: u64 = 0x0306;
pub const CONTAINER_BIT_EMF: u8 = 1 << 0;
pub const CONTAINER_BIT_M64: u8 = 1 << 1;
pub const CONTAINER_BIT_QAC: u8 = 1 << 2;
pub const CONTAINER_BIT_10D: u8 = 1 << 3;
pub const CONTAINER_BIT_P64: u8 = 1 << 4;

/// Complex index of refraction `n(λ) + i·κ(λ)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComplexIor {
    pub n: f64,
    pub kappa: f64,
}

/// Optical dispersion law carried by a `.m64` matter binding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DispersionModel {
    /// Three-term Sellmeier law: `n²(λ_μm) = 1 + Σ B_j λ² / (λ² - C_j)`.
    Sellmeier { b: [f64; 3], c_um2: [f64; 3] },
    /// Cauchy polynomial: `n(λ_μm) = A + B/λ² + C/λ⁴`.
    Cauchy { a: f64, b_um2: f64, c_um4: f64 },
}

impl DispersionModel {
    /// Evaluate real and imaginary index of refraction at `wavelength_nm` (with optional `kappa`).
    pub fn evaluate_complex_ior(self, wavelength_nm: f64, kappa: f64) -> Result<ComplexIor, SpecializeError> {
        if !wavelength_nm.is_finite() || wavelength_nm <= 0.0 || !kappa.is_finite() || kappa < 0.0 {
            return Err(SpecializeError::InvalidDispersionParameters);
        }
        let lam_um = wavelength_nm * 1.0e-3;
        let lam2 = lam_um * lam_um;
        let n = match self {
            Self::Sellmeier { b, c_um2 } => {
                let mut n2 = 1.0_f64;
                for j in 0..3 {
                    if !b[j].is_finite() || !c_um2[j].is_finite() {
                        return Err(SpecializeError::InvalidDispersionParameters);
                    }
                    let denom = lam2 - c_um2[j];
                    if denom.abs() <= 1.0e-12 {
                        return Err(SpecializeError::DispersionSingularity);
                    }
                    n2 += (b[j] * lam2) / denom;
                }
                if !n2.is_finite() || n2 < 0.0 {
                    return Err(SpecializeError::InvalidDispersionParameters);
                }
                n2.sqrt()
            }
            Self::Cauchy { a, b_um2, c_um4 } => {
                if !a.is_finite() || !b_um2.is_finite() || !c_um4.is_finite() {
                    return Err(SpecializeError::InvalidDispersionParameters);
                }
                let n_val = a + b_um2 / lam2 + c_um4 / (lam2 * lam2);
                if !n_val.is_finite() || n_val < 0.0 {
                    return Err(SpecializeError::InvalidDispersionParameters);
                }
                n_val
            }
        };
        Ok(ComplexIor { n, kappa })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EmfEvalMode {
    SpectralStokes { band_count: u16, coherent_phase: bool },
    MonochromaticScalar { wavelength_nm: f32, scalar_radiance: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmfLoweringPlan {
    pub mode: EmfEvalMode,
    pub stokes_sample: [f32; 4],
    pub stokes_collapsed_to_scalar: bool,
    pub saved_spectral_bands: u16,
    pub bandwidth_nm: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct M64LoweringPlan {
    pub dispersion: Option<DispersionModel>,
    pub kappa_base: f32,
    pub solar_absorptance: f32,
    pub thermal_conductivity_w_mk: f32,
    pub specific_heat_j_kgk: f32,
    pub density_kg_m3: f32,
    pub unified_optical_thermal_pass: bool,
}

impl M64LoweringPlan {
    /// Compute absorbed solar heat flux `α · E_incident` (`W·m⁻²`).
    pub fn absorbed_solar_heat_flux(&self, incident_irradiance_w_m2: f64) -> Result<f64, SpecializeError> {
        if !incident_irradiance_w_m2.is_finite()
            || incident_irradiance_w_m2 < 0.0
            || !(0.0..=1.0).contains(&self.solar_absorptance)
        {
            return Err(SpecializeError::InvalidThermalParameters);
        }
        Ok(f64::from(self.solar_absorptance) * incident_irradiance_w_m2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QacLoweringPlan {
    pub sound_speed_m_s: f32,
    pub boundary_impedance_rayl: f32,
    pub absorption_band_count: u16,
    pub impulse_response_taps: u32,
    pub coupled_to_m64_density: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Holo10dLoweringPlan {
    pub section_kind: u64,
    pub simd_slice_width: u16,
    pub packed_bit_depth: u8,
    pub has_high_order_derivatives: bool,
    pub has_strain_tensor: bool,
    pub has_curvature: bool,
    pub has_phase_space_trajectory: bool,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurrogateKind { VolumetricTransmittance = 1, HighFreqBrdfLobe = 2, CoupledOperator = 3 }

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum P64InlineMode { InlinedTier4 = 1, SubroutineFallbackTier2 = 2 }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct P64SurrogatePlan {
    pub kind: SurrogateKind,
    pub weight_bytes: u32,
    pub instruction_units: u32,
    pub low_rank_r: u16,
    pub inline_mode: P64InlineMode,
    pub inlining_inhibited: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpecializePolicy {
    pub narrowband_threshold_nm: f32,
    pub max_p64_weight_bytes: u32,
    pub max_p64_instruction_units: u32,
    pub strict_p64_inline_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CoupledPhysicsPlan {
    pub active_container_mask: u8,
    pub monochromatic_collapsed: bool,
    pub emf: Option<EmfLoweringPlan>,
    pub m64: Option<M64LoweringPlan>,
    pub qac: Option<QacLoweringPlan>,
    pub holo_10d: Option<Holo10dLoweringPlan>,
    pub p64: Option<P64SurrogatePlan>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecializeError {
    MalformedValue { predicate: u64 },
    UnphysicalStokesVector,
    InvalidDispersionParameters,
    DispersionSingularity,
    InvalidThermalParameters,
    InvalidAcousticParameters,
    InvalidHoloSectionKind { actual: u64 },
    InvalidSimdSliceLayout { width: u16, bit_depth: u8 },
    P64WeightBudgetExceeded { weight_bytes: u32, max_bytes: u32 },
    P64InstructionBudgetExceeded { units: u32, max_units: u32 },
}

fn req_f(raw: u64, pred: u64) -> Result<f32, SpecializeError> {
    unpack_float(raw).ok_or(SpecializeError::MalformedValue { predicate: pred })
}
fn req_u32(raw: u64, pred: u64) -> Result<u32, SpecializeError> {
    let v = unpack_int(raw).ok_or(SpecializeError::MalformedValue { predicate: pred })?;
    u32::try_from(v).map_err(|_| SpecializeError::MalformedValue { predicate: pred })
}
fn req_u16(raw: u64, pred: u64) -> Result<u16, SpecializeError> {
    u16::try_from(req_u32(raw, pred)?).map_err(|_| SpecializeError::MalformedValue { predicate: pred })
}
fn req_u8(raw: u64, pred: u64) -> Result<u8, SpecializeError> {
    u8::try_from(req_u32(raw, pred)?).map_err(|_| SpecializeError::MalformedValue { predicate: pred })
}
fn req_b(raw: u64, pred: u64) -> Result<bool, SpecializeError> {
    unpack_bool(raw).ok_or(SpecializeError::MalformedValue { predicate: pred })
}
fn req_coeff_idx(meta: u64, pred: u64) -> Result<usize, SpecializeError> {
    if meta <= 2 { Ok(meta as usize) } else { Err(SpecializeError::MalformedValue { predicate: pred }) }
}

/// Lower and validate coupled `.emf`, `.m64`, `.qac`, `.10d`, and `.p64` descriptors zero-heap.
pub fn specialize_coupled_physics(
    quins: &[NQuin],
    policy: &SpecializePolicy,
) -> Result<CoupledPhysicsPlan, SpecializeError> {
    let (mut emf_on, mut band_count, mut wavelength_nm, mut bandwidth_nm) = (false, 16u16, 550.0f32, 300.0f32);
    let (mut is_mono, mut coherent_phase, mut stokes) = (false, false, [1.0f32, 0.0, 0.0, 0.0]);
    let (mut m64_on, mut has_sell, mut has_cauchy) = (false, false, false);
    let (mut sell_b, mut sell_c, mut cauchy) = ([0.0f64; 3], [0.0f64; 3], [0.0f64; 3]);
    let (mut kappa, mut absorptance, mut therm_k, mut c_p, mut rho) = (0.0f32, 0.0f32, 1.0f32, 800.0f32, 2500.0f32);
    let (mut qac_on, mut sound_speed, mut impedance, mut abs_bands, mut ir_taps) = (false, 343.0f32, 0.0f32, 0u16, 0u32);
    let (mut holo_on, mut holo_kind, mut simd_w, mut bit_d) = (false, 0u64, 8u16, 16u8);
    let (mut h_deriv, mut h_strain, mut h_curv, mut h_traj) = (false, false, false, false);
    let (mut p64_on, mut p64_kind, mut p64_bytes, mut p64_units, mut p64_rank) = (false, 1u8, 0u32, 0u32, 0u16);

    for q in quins {
        let p = q.predicate;
        match p {
            P::RDF_TYPE => match q.object {
                P::CLASS_EMF_BINDING => emf_on = true,
                P::CLASS_M64_BINDING => m64_on = true,
                P::CLASS_QAC_BINDING => qac_on = true,
                P::CLASS_HOLO_10D_BINDING => holo_on = true,
                P::CLASS_P64_SURROGATE => p64_on = true,
                _ => {}
            },
            P::EMF_BAND_COUNT => { emf_on = true; band_count = req_u16(q.object, p)?; }
            P::EMF_WAVELENGTH_NM => { emf_on = true; wavelength_nm = req_f(q.object, p)?; }
            P::BANDWIDTH_NM => { emf_on = true; bandwidth_nm = req_f(q.object, p)?; }
            P::IS_MONOCHROMATIC => { emf_on = true; is_mono = req_b(q.object, p)?; }
            P::EMF_COHERENT_PHASE => { emf_on = true; coherent_phase = req_b(q.object, p)?; }
            P::EMF_STOKES_S0 => { emf_on = true; stokes[0] = req_f(q.object, p)?; }
            P::EMF_STOKES_S1 => { emf_on = true; stokes[1] = req_f(q.object, p)?; }
            P::EMF_STOKES_S2 => { emf_on = true; stokes[2] = req_f(q.object, p)?; }
            P::EMF_STOKES_S3 => { emf_on = true; stokes[3] = req_f(q.object, p)?; }
            P::M64_SELLMEIER_B => { m64_on = true; has_sell = true; sell_b[req_coeff_idx(q.metadata, p)?] = f64::from(req_f(q.object, p)?); }
            P::M64_SELLMEIER_C => { m64_on = true; has_sell = true; sell_c[req_coeff_idx(q.metadata, p)?] = f64::from(req_f(q.object, p)?); }
            P::M64_CAUCHY_COEFF => { m64_on = true; has_cauchy = true; cauchy[req_coeff_idx(q.metadata, p)?] = f64::from(req_f(q.object, p)?); }
            P::M64_KAPPA => { m64_on = true; kappa = req_f(q.object, p)?; }
            P::M64_SOLAR_ABSORPTANCE => { m64_on = true; absorptance = req_f(q.object, p)?; }
            P::M64_THERMAL_COND => { m64_on = true; therm_k = req_f(q.object, p)?; }
            P::M64_SPECIFIC_HEAT => { m64_on = true; c_p = req_f(q.object, p)?; }
            P::M64_DENSITY => { m64_on = true; rho = req_f(q.object, p)?; }
            P::QAC_SOUND_SPEED => { qac_on = true; sound_speed = req_f(q.object, p)?; }
            P::QAC_IMPEDANCE => { qac_on = true; impedance = req_f(q.object, p)?; }
            P::QAC_ABSORPTION_BANDS => { qac_on = true; abs_bands = req_u16(q.object, p)?; }
            P::QAC_IR_TAPS => { qac_on = true; ir_taps = req_u32(q.object, p)?; }
            P::HOLO_SECTION_KIND => { holo_on = true; holo_kind = unpack_int(q.object).unwrap_or(q.object); }
            P::HOLO_SIMD_WIDTH => { holo_on = true; simd_w = req_u16(q.object, p)?; }
            P::HOLO_BIT_DEPTH => { holo_on = true; bit_d = req_u8(q.object, p)?; }
            P::HOLO_DERIVATIVES => { holo_on = true; h_deriv = req_b(q.object, p)?; }
            P::HOLO_STRAIN => { holo_on = true; h_strain = req_b(q.object, p)?; }
            P::HOLO_CURVATURE => { holo_on = true; h_curv = req_b(q.object, p)?; }
            P::HOLO_TRAJECTORY => { holo_on = true; h_traj = req_b(q.object, p)?; }
            P::P64_SURROGATE_KIND => { p64_on = true; p64_kind = req_u8(q.object, p)?; }
            P::P64_WEIGHT_BYTES => { p64_on = true; p64_bytes = req_u32(q.object, p)?; }
            P::P64_INSTRUCTION_UNITS => { p64_on = true; p64_units = req_u32(q.object, p)?; }
            P::P64_LOW_RANK_R => { p64_on = true; p64_rank = req_u16(q.object, p)?; }
            _ => {}
        }
    }

    let mut plan = CoupledPhysicsPlan::default();
    if emf_on {
        let [s0, s1, s2, s3] = stokes;
        let pol_sq = s1 * s1 + s2 * s2 + s3 * s3;
        if s0 < 0.0 || !pol_sq.is_finite() || pol_sq > s0 * s0 + 1.0e-4 || bandwidth_nm < 0.0 {
            return Err(SpecializeError::UnphysicalStokesVector);
        }
        let collapse = is_mono || bandwidth_nm <= policy.narrowband_threshold_nm || band_count <= 1;
        let mode = if collapse {
            EmfEvalMode::MonochromaticScalar { wavelength_nm, scalar_radiance: s0 }
        } else {
            EmfEvalMode::SpectralStokes { band_count, coherent_phase }
        };
        plan.monochromatic_collapsed = collapse;
        plan.active_container_mask |= CONTAINER_BIT_EMF;
        plan.emf = Some(EmfLoweringPlan {
            mode,
            stokes_sample: stokes,
            stokes_collapsed_to_scalar: collapse,
            saved_spectral_bands: if collapse { band_count.saturating_sub(1) } else { 0 },
            bandwidth_nm,
        });
    }
    if m64_on {
        if !(0.0..=1.0).contains(&absorptance) || therm_k <= 0.0 || c_p <= 0.0 || rho <= 0.0 || kappa < 0.0 {
            return Err(SpecializeError::InvalidThermalParameters);
        }
        let dispersion = if has_sell {
            let d = DispersionModel::Sellmeier { b: sell_b, c_um2: sell_c };
            let _ = d.evaluate_complex_ior(589.3, f64::from(kappa))?;
            Some(d)
        } else if has_cauchy {
            let d = DispersionModel::Cauchy { a: cauchy[0], b_um2: cauchy[1], c_um4: cauchy[2] };
            let _ = d.evaluate_complex_ior(589.3, f64::from(kappa))?;
            Some(d)
        } else {
            None
        };
        plan.active_container_mask |= CONTAINER_BIT_M64;
        plan.m64 = Some(M64LoweringPlan {
            dispersion,
            kappa_base: kappa,
            solar_absorptance: absorptance,
            thermal_conductivity_w_mk: therm_k,
            specific_heat_j_kgk: c_p,
            density_kg_m3: rho,
            unified_optical_thermal_pass: dispersion.is_some() && absorptance > 0.0,
        });
    }
    if qac_on {
        if sound_speed <= 0.0 {
            return Err(SpecializeError::InvalidAcousticParameters);
        }
        let (boundary_impedance_rayl, coupled_to_m64_density) = match plan.m64 {
            Some(ref m) => (m.density_kg_m3 * sound_speed, true),
            None if impedance > 0.0 => (impedance, false),
            None => return Err(SpecializeError::InvalidAcousticParameters),
        };
        plan.active_container_mask |= CONTAINER_BIT_QAC;
        plan.qac = Some(QacLoweringPlan {
            sound_speed_m_s: sound_speed,
            boundary_impedance_rayl,
            absorption_band_count: abs_bands,
            impulse_response_taps: ir_taps,
            coupled_to_m64_density,
        });
    }
    if holo_on {
        if holo_kind != HOLO_SECTION_KIND {
            return Err(SpecializeError::InvalidHoloSectionKind { actual: holo_kind });
        }
        if !matches!(simd_w, 1 | 4 | 8 | 16 | 32) || !matches!(bit_d, 8 | 10 | 12 | 16 | 32) {
            return Err(SpecializeError::InvalidSimdSliceLayout { width: simd_w, bit_depth: bit_d });
        }
        plan.active_container_mask |= CONTAINER_BIT_10D;
        plan.holo_10d = Some(Holo10dLoweringPlan {
            section_kind: holo_kind, simd_slice_width: simd_w, packed_bit_depth: bit_d,
            has_high_order_derivatives: h_deriv, has_strain_tensor: h_strain,
            has_curvature: h_curv, has_phase_space_trajectory: h_traj,
        });
    }
    if p64_on {
        let kind = match p64_kind {
            1 => SurrogateKind::VolumetricTransmittance,
            2 => SurrogateKind::HighFreqBrdfLobe,
            3 => SurrogateKind::CoupledOperator,
            _ => return Err(SpecializeError::MalformedValue { predicate: P::P64_SURROGATE_KIND }),
        };
        let (over_w, over_i) = (p64_bytes > policy.max_p64_weight_bytes, p64_units > policy.max_p64_instruction_units);
        if policy.strict_p64_inline_budget && over_w {
            return Err(SpecializeError::P64WeightBudgetExceeded { weight_bytes: p64_bytes, max_bytes: policy.max_p64_weight_bytes });
        }
        if policy.strict_p64_inline_budget && over_i {
            return Err(SpecializeError::P64InstructionBudgetExceeded { units: p64_units, max_units: policy.max_p64_instruction_units });
        }
        let inhibited = over_w || over_i;
        plan.active_container_mask |= CONTAINER_BIT_P64;
        plan.p64 = Some(P64SurrogatePlan {
            kind, weight_bytes: p64_bytes, instruction_units: p64_units, low_rank_r: p64_rank,
            inline_mode: if inhibited { P64InlineMode::SubroutineFallbackTier2 } else { P64InlineMode::InlinedTier4 },
            inlining_inhibited: inhibited,
        });
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sellmeier_bk7_and_cauchy_dispersion_sanity() {
        let bk7 = DispersionModel::Sellmeier {
            b: [1.03961212, 0.231792344, 1.01046945],
            c_um2: [0.00600069867, 0.0200179144, 103.560653],
        };
        assert!((bk7.evaluate_complex_ior(587.6, 0.0).unwrap().n - 1.5168).abs() < 1e-3);
        let cauchy = DispersionModel::Cauchy { a: 1.5046, b_um2: 0.0042, c_um4: 0.0 };
        let c = cauchy.evaluate_complex_ior(587.6, 0.01).unwrap();
        assert!((c.n - 1.5168).abs() < 2e-3 && (c.kappa - 0.01).abs() < 1e-9);
        assert!(bk7.evaluate_complex_ior(-10.0, 0.0).is_err());
    }
}
