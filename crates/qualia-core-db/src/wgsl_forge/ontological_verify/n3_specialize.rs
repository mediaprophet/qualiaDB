//! Coupled 5-container N3Logic specialization (`.emf`, `.m64`, `.qac`, `.10d`, `.p64`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//! Zero-heap per-subject Stage 2 specialization rejecting conflicting duplicates, untyped `.p64`,
//! unphysical Stokes vectors, non-finite impedance, and per-surrogate/aggregate budget overflows.

use crate::NQuin;

use super::{predicates as P, unpack_bool, unpack_float, unpack_int};

pub const HOLO_SECTION_KIND: u64 = 0x0306;
pub const MAX_SPEC_SUBJECTS: usize = 8;
pub const CONTAINER_BIT_EMF: u8 = 1 << 0;
pub const CONTAINER_BIT_M64: u8 = 1 << 1;
pub const CONTAINER_BIT_QAC: u8 = 1 << 2;
pub const CONTAINER_BIT_10D: u8 = 1 << 3;
pub const CONTAINER_BIT_P64: u8 = 1 << 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComplexIor { pub n: f64, pub kappa: f64 }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DispersionModel {
    Sellmeier { b: [f64; 3], c_um2: [f64; 3] },
    Cauchy { a: f64, b_um2: f64, c_um4: f64 },
}

impl DispersionModel {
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
                if !n2.is_finite() || n2 < 0.0 { return Err(SpecializeError::InvalidDispersionParameters); }
                n2.sqrt()
            }
            Self::Cauchy { a, b_um2, c_um4 } => {
                if !a.is_finite() || !b_um2.is_finite() || !c_um4.is_finite() {
                    return Err(SpecializeError::InvalidDispersionParameters);
                }
                let n_val = a + b_um2 / lam2 + c_um4 / (lam2 * lam2);
                if !n_val.is_finite() || n_val < 0.0 { return Err(SpecializeError::InvalidDispersionParameters); }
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
    pub fn absorbed_solar_heat_flux(&self, incident_irradiance_w_m2: f64) -> Result<f64, SpecializeError> {
        if !incident_irradiance_w_m2.is_finite() || incident_irradiance_w_m2 < 0.0 || !(0.0..=1.0).contains(&self.solar_absorptance) {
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
    ConflictingDeclaration { subject: u64, predicate: u64 },
    MissingContainerType { subject: u64, predicate: u64 },
    SubjectTableFull { kind: &'static str, capacity: usize },
    InvalidSpectralParameters,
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

#[derive(Clone, Copy, Default)]
struct EmfSubj { id: u64, bands: Option<u16>, lam: Option<f32>, bw: Option<f32>, mono: Option<bool>, coh: Option<bool>, s: [Option<f32>; 4] }
#[derive(Clone, Copy, Default)]
struct M64Subj { id: u64, sb: [Option<f32>; 3], sc: [Option<f32>; 3], cc: [Option<f32>; 3], kappa: Option<f32>, alpha: Option<f32>, k: Option<f32>, cp: Option<f32>, rho: Option<f32> }
#[derive(Clone, Copy, Default)]
struct QacSubj { id: u64, c: Option<f32>, z: Option<f32>, bands: Option<u16>, taps: Option<u32> }
#[derive(Clone, Copy, Default)]
struct HoloSubj { id: u64, kind: Option<u64>, w: Option<u16>, bd: Option<u8>, d: Option<bool>, st: Option<bool>, cv: Option<bool>, tr: Option<bool> }
#[derive(Clone, Copy, Default)]
struct P64Subj { id: u64, typed: bool, kind: Option<u8>, bytes: Option<u32>, units: Option<u32>, rank: Option<u16>, first_pred: u64 }

trait HasId: Copy + Default { fn id(&self) -> u64; fn set_id(&mut self, id: u64); }
impl HasId for EmfSubj { fn id(&self) -> u64 { self.id } fn set_id(&mut self, id: u64) { self.id = id; } }
impl HasId for M64Subj { fn id(&self) -> u64 { self.id } fn set_id(&mut self, id: u64) { self.id = id; } }
impl HasId for QacSubj { fn id(&self) -> u64 { self.id } fn set_id(&mut self, id: u64) { self.id = id; } }
impl HasId for HoloSubj { fn id(&self) -> u64 { self.id } fn set_id(&mut self, id: u64) { self.id = id; } }
impl HasId for P64Subj { fn id(&self) -> u64 { self.id } fn set_id(&mut self, id: u64) { self.id = id; } }

fn slot_for<T: HasId>(tbl: &mut [T; MAX_SPEC_SUBJECTS], len: &mut usize, id: u64, kind: &'static str) -> Result<usize, SpecializeError> {
    if let Some(i) = (0..*len).find(|&i| tbl[i].id() == id) { return Ok(i); }
    if *len >= MAX_SPEC_SUBJECTS { return Err(SpecializeError::SubjectTableFull { kind, capacity: MAX_SPEC_SUBJECTS }); }
    let i = *len;
    tbl[i] = T::default();
    tbl[i].set_id(id);
    *len += 1;
    Ok(i)
}
fn set_once<T: Copy + PartialEq>(slot: &mut Option<T>, val: T, subject: u64, predicate: u64) -> Result<(), SpecializeError> {
    match *slot {
        Some(prev) if prev != val => Err(SpecializeError::ConflictingDeclaration { subject, predicate }),
        _ => { *slot = Some(val); Ok(()) }
    }
}
fn set_f(slot: &mut Option<f32>, raw: u64, s: u64, p: u64) -> Result<(), SpecializeError> {
    set_once(slot, unpack_float(raw).ok_or(SpecializeError::MalformedValue { predicate: p })?, s, p)
}
fn set_b(slot: &mut Option<bool>, raw: u64, s: u64, p: u64) -> Result<(), SpecializeError> {
    set_once(slot, unpack_bool(raw).ok_or(SpecializeError::MalformedValue { predicate: p })?, s, p)
}
fn req_u32(raw: u64, p: u64) -> Result<u32, SpecializeError> {
    u32::try_from(unpack_int(raw).ok_or(SpecializeError::MalformedValue { predicate: p })?)
        .map_err(|_| SpecializeError::MalformedValue { predicate: p })
}
fn set_u32(slot: &mut Option<u32>, raw: u64, s: u64, p: u64) -> Result<(), SpecializeError> { set_once(slot, req_u32(raw, p)?, s, p) }
fn set_u16(slot: &mut Option<u16>, raw: u64, s: u64, p: u64) -> Result<(), SpecializeError> {
    set_once(slot, u16::try_from(req_u32(raw, p)?).map_err(|_| SpecializeError::MalformedValue { predicate: p })?, s, p)
}
fn set_u8(slot: &mut Option<u8>, raw: u64, s: u64, p: u64) -> Result<(), SpecializeError> {
    set_once(slot, u8::try_from(req_u32(raw, p)?).map_err(|_| SpecializeError::MalformedValue { predicate: p })?, s, p)
}

/// Lower and validate coupled `.emf`, `.m64`, `.qac`, `.10d`, and `.p64` descriptors per subject.
pub fn specialize_coupled_physics(quins: &[NQuin], policy: &SpecializePolicy) -> Result<CoupledPhysicsPlan, SpecializeError> {
    if !policy.narrowband_threshold_nm.is_finite() || policy.narrowband_threshold_nm < 0.0 {
        return Err(SpecializeError::InvalidSpectralParameters);
    }
    let (mut emfs, mut elen) = ([EmfSubj::default(); MAX_SPEC_SUBJECTS], 0usize);
    let (mut m64s, mut mlen) = ([M64Subj::default(); MAX_SPEC_SUBJECTS], 0usize);
    let (mut qacs, mut qlen) = ([QacSubj::default(); MAX_SPEC_SUBJECTS], 0usize);
    let (mut holos, mut hlen) = ([HoloSubj::default(); MAX_SPEC_SUBJECTS], 0usize);
    let (mut p64s, mut plen) = ([P64Subj::default(); MAX_SPEC_SUBJECTS], 0usize);

    for q in quins {
        let (s, p, o) = (q.subject, q.predicate, q.object);
        match p {
            P::RDF_TYPE => match o {
                P::CLASS_EMF_BINDING => { slot_for(&mut emfs, &mut elen, s, "emf")?; }
                P::CLASS_M64_BINDING => { slot_for(&mut m64s, &mut mlen, s, "m64")?; }
                P::CLASS_QAC_BINDING => { slot_for(&mut qacs, &mut qlen, s, "qac")?; }
                P::CLASS_HOLO_10D_BINDING => { slot_for(&mut holos, &mut hlen, s, "10d")?; }
                P::CLASS_P64_SURROGATE => { let i = slot_for(&mut p64s, &mut plen, s, "p64")?; p64s[i].typed = true; }
                _ => {}
            },
            P::EMF_BAND_COUNT => { let i = slot_for(&mut emfs, &mut elen, s, "emf")?; set_u16(&mut emfs[i].bands, o, s, p)?; }
            P::EMF_WAVELENGTH_NM => { let i = slot_for(&mut emfs, &mut elen, s, "emf")?; set_f(&mut emfs[i].lam, o, s, p)?; }
            P::BANDWIDTH_NM => { let i = slot_for(&mut emfs, &mut elen, s, "emf")?; set_f(&mut emfs[i].bw, o, s, p)?; }
            P::IS_MONOCHROMATIC => { let i = slot_for(&mut emfs, &mut elen, s, "emf")?; set_b(&mut emfs[i].mono, o, s, p)?; }
            P::EMF_COHERENT_PHASE => { let i = slot_for(&mut emfs, &mut elen, s, "emf")?; set_b(&mut emfs[i].coh, o, s, p)?; }
            P::EMF_STOKES_S0 => { let i = slot_for(&mut emfs, &mut elen, s, "emf")?; set_f(&mut emfs[i].s[0], o, s, p)?; }
            P::EMF_STOKES_S1 => { let i = slot_for(&mut emfs, &mut elen, s, "emf")?; set_f(&mut emfs[i].s[1], o, s, p)?; }
            P::EMF_STOKES_S2 => { let i = slot_for(&mut emfs, &mut elen, s, "emf")?; set_f(&mut emfs[i].s[2], o, s, p)?; }
            P::EMF_STOKES_S3 => { let i = slot_for(&mut emfs, &mut elen, s, "emf")?; set_f(&mut emfs[i].s[3], o, s, p)?; }
            P::M64_SELLMEIER_B0 => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].sb[0], o, s, p)?; }
            P::M64_SELLMEIER_B1 => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].sb[1], o, s, p)?; }
            P::M64_SELLMEIER_B2 => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].sb[2], o, s, p)?; }
            P::M64_SELLMEIER_C0 => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].sc[0], o, s, p)?; }
            P::M64_SELLMEIER_C1 => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].sc[1], o, s, p)?; }
            P::M64_SELLMEIER_C2 => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].sc[2], o, s, p)?; }
            P::M64_CAUCHY_C0 => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].cc[0], o, s, p)?; }
            P::M64_CAUCHY_C1 => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].cc[1], o, s, p)?; }
            P::M64_CAUCHY_C2 => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].cc[2], o, s, p)?; }
            P::M64_KAPPA => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].kappa, o, s, p)?; }
            P::M64_SOLAR_ABSORPTANCE => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].alpha, o, s, p)?; }
            P::M64_THERMAL_COND => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].k, o, s, p)?; }
            P::M64_SPECIFIC_HEAT => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].cp, o, s, p)?; }
            P::M64_DENSITY => { let i = slot_for(&mut m64s, &mut mlen, s, "m64")?; set_f(&mut m64s[i].rho, o, s, p)?; }
            P::QAC_SOUND_SPEED => { let i = slot_for(&mut qacs, &mut qlen, s, "qac")?; set_f(&mut qacs[i].c, o, s, p)?; }
            P::QAC_IMPEDANCE => { let i = slot_for(&mut qacs, &mut qlen, s, "qac")?; set_f(&mut qacs[i].z, o, s, p)?; }
            P::QAC_ABSORPTION_BANDS => { let i = slot_for(&mut qacs, &mut qlen, s, "qac")?; set_u16(&mut qacs[i].bands, o, s, p)?; }
            P::QAC_IR_TAPS => { let i = slot_for(&mut qacs, &mut qlen, s, "qac")?; set_u32(&mut qacs[i].taps, o, s, p)?; }
            P::HOLO_SECTION_KIND => { let i = slot_for(&mut holos, &mut hlen, s, "10d")?; set_once(&mut holos[i].kind, unpack_int(o).unwrap_or(o), s, p)?; }
            P::HOLO_SIMD_WIDTH => { let i = slot_for(&mut holos, &mut hlen, s, "10d")?; set_u16(&mut holos[i].w, o, s, p)?; }
            P::HOLO_BIT_DEPTH => { let i = slot_for(&mut holos, &mut hlen, s, "10d")?; set_u8(&mut holos[i].bd, o, s, p)?; }
            P::HOLO_DERIVATIVES => { let i = slot_for(&mut holos, &mut hlen, s, "10d")?; set_b(&mut holos[i].d, o, s, p)?; }
            P::HOLO_STRAIN => { let i = slot_for(&mut holos, &mut hlen, s, "10d")?; set_b(&mut holos[i].st, o, s, p)?; }
            P::HOLO_CURVATURE => { let i = slot_for(&mut holos, &mut hlen, s, "10d")?; set_b(&mut holos[i].cv, o, s, p)?; }
            P::HOLO_TRAJECTORY => { let i = slot_for(&mut holos, &mut hlen, s, "10d")?; set_b(&mut holos[i].tr, o, s, p)?; }
            P::P64_SURROGATE_KIND => { let i = slot_for(&mut p64s, &mut plen, s, "p64")?; if p64s[i].first_pred == 0 { p64s[i].first_pred = p; } set_u8(&mut p64s[i].kind, o, s, p)?; }
            P::P64_WEIGHT_BYTES => { let i = slot_for(&mut p64s, &mut plen, s, "p64")?; if p64s[i].first_pred == 0 { p64s[i].first_pred = p; } set_u32(&mut p64s[i].bytes, o, s, p)?; }
            P::P64_INSTRUCTION_UNITS => { let i = slot_for(&mut p64s, &mut plen, s, "p64")?; if p64s[i].first_pred == 0 { p64s[i].first_pred = p; } set_u32(&mut p64s[i].units, o, s, p)?; }
            P::P64_LOW_RANK_R => { let i = slot_for(&mut p64s, &mut plen, s, "p64")?; if p64s[i].first_pred == 0 { p64s[i].first_pred = p; } set_u16(&mut p64s[i].rank, o, s, p)?; }
            _ => {}
        }
    }

    let mut plan = CoupledPhysicsPlan::default();
    let mut active_wavelengths = [589.3_f64; MAX_SPEC_SUBJECTS];
    let mut wl_count = 0usize;

    for e in &emfs[..elen] {
        let bands = e.bands.unwrap_or(16);
        let lam = e.lam.unwrap_or(589.3);
        let bw = e.bw.unwrap_or(300.0);
        if bands == 0 || !lam.is_finite() || lam <= 0.0 || !bw.is_finite() || bw < 0.0 {
            return Err(SpecializeError::InvalidSpectralParameters);
        }
        let stokes = [e.s[0].unwrap_or(1.0), e.s[1].unwrap_or(0.0), e.s[2].unwrap_or(0.0), e.s[3].unwrap_or(0.0)];
        let (s0, s1, s2, s3) = (f64::from(stokes[0]), f64::from(stokes[1]), f64::from(stokes[2]), f64::from(stokes[3]));
        let pol_sq = s1 * s1 + s2 * s2 + s3 * s3;
        let stokes_ok = s0.is_finite() && s0 >= 0.0 && pol_sq.is_finite()
            && if s0 == 0.0 { s1 == 0.0 && s2 == 0.0 && s3 == 0.0 } else { pol_sq <= s0 * s0 * (1.0 + 1.0e-5) };
        if !stokes_ok { return Err(SpecializeError::UnphysicalStokesVector); }
        let collapse = e.mono.unwrap_or(false) || bw <= policy.narrowband_threshold_nm || bands <= 1;
        let mode = if collapse { EmfEvalMode::MonochromaticScalar { wavelength_nm: lam, scalar_radiance: stokes[0] } }
                   else { EmfEvalMode::SpectralStokes { band_count: bands, coherent_phase: e.coh.unwrap_or(false) } };
        active_wavelengths[wl_count] = f64::from(lam);
        wl_count += 1;
        plan.monochromatic_collapsed |= collapse;
        plan.active_container_mask |= CONTAINER_BIT_EMF;
        if plan.emf.is_none() {
            plan.emf = Some(EmfLoweringPlan {
                mode, stokes_sample: stokes, stokes_collapsed_to_scalar: collapse,
                saved_spectral_bands: if collapse { bands.saturating_sub(1) } else { 0 }, bandwidth_nm: bw,
            });
        }
    }
    let eval_wls = if wl_count > 0 { &active_wavelengths[..wl_count] } else { &[589.3_f64][..] };

    for m in &m64s[..mlen] {
        let (alpha, therm_k, c_p, rho, kappa) = (m.alpha.unwrap_or(0.0), m.k.unwrap_or(1.0), m.cp.unwrap_or(800.0), m.rho.unwrap_or(2500.0), m.kappa.unwrap_or(0.0));
        if !(0.0..=1.0).contains(&alpha) || therm_k <= 0.0 || c_p <= 0.0 || rho <= 0.0 || kappa < 0.0 {
            return Err(SpecializeError::InvalidThermalParameters);
        }
        let has_s = m.sb.iter().chain(m.sc.iter()).any(Option::is_some);
        let has_c = m.cc.iter().any(Option::is_some);
        if has_s && has_c { return Err(SpecializeError::InvalidDispersionParameters); }
        let dispersion = if has_s {
            let d = DispersionModel::Sellmeier { b: m.sb.map(|x| f64::from(x.unwrap_or(0.0))), c_um2: m.sc.map(|x| f64::from(x.unwrap_or(0.0))) };
            for &wl in eval_wls { let _ = d.evaluate_complex_ior(wl, f64::from(kappa))?; }
            Some(d)
        } else if has_c {
            let d = DispersionModel::Cauchy { a: f64::from(m.cc[0].unwrap_or(0.0)), b_um2: f64::from(m.cc[1].unwrap_or(0.0)), c_um4: f64::from(m.cc[2].unwrap_or(0.0)) };
            for &wl in eval_wls { let _ = d.evaluate_complex_ior(wl, f64::from(kappa))?; }
            Some(d)
        } else { None };
        plan.active_container_mask |= CONTAINER_BIT_M64;
        if plan.m64.is_none() {
            plan.m64 = Some(M64LoweringPlan { dispersion, kappa_base: kappa, solar_absorptance: alpha, thermal_conductivity_w_mk: therm_k, specific_heat_j_kgk: c_p, density_kg_m3: rho, unified_optical_thermal_pass: dispersion.is_some() && alpha > 0.0 });
        }
    }

    for q in &qacs[..qlen] {
        let c = q.c.unwrap_or(343.0);
        if !c.is_finite() || c <= 0.0 { return Err(SpecializeError::InvalidAcousticParameters); }
        if let Some(zv) = q.z {
            if !zv.is_finite() || zv <= 0.0 { return Err(SpecializeError::InvalidAcousticParameters); }
        }
        let (z, coupled) = match plan.m64 {
            Some(ref m) => (m.density_kg_m3 * c, true),
            None => match q.z { Some(zv) => (zv, false), None => return Err(SpecializeError::InvalidAcousticParameters) },
        };
        if !z.is_finite() || z <= 0.0 { return Err(SpecializeError::InvalidAcousticParameters); }
        plan.active_container_mask |= CONTAINER_BIT_QAC;
        if plan.qac.is_none() {
            plan.qac = Some(QacLoweringPlan { sound_speed_m_s: c, boundary_impedance_rayl: z, absorption_band_count: q.bands.unwrap_or(0), impulse_response_taps: q.taps.unwrap_or(0), coupled_to_m64_density: coupled });
        }
    }

    for h in &holos[..hlen] {
        let kind = h.kind.unwrap_or(0);
        let (w, bd) = (h.w.unwrap_or(8), h.bd.unwrap_or(16));
        if kind != HOLO_SECTION_KIND { return Err(SpecializeError::InvalidHoloSectionKind { actual: kind }); }
        if !matches!(w, 1 | 4 | 8 | 16 | 32) || !matches!(bd, 8 | 10 | 12 | 16 | 32) {
            return Err(SpecializeError::InvalidSimdSliceLayout { width: w, bit_depth: bd });
        }
        plan.active_container_mask |= CONTAINER_BIT_10D;
        if plan.holo_10d.is_none() {
            plan.holo_10d = Some(Holo10dLoweringPlan { section_kind: kind, simd_slice_width: w, packed_bit_depth: bd, has_high_order_derivatives: h.d.unwrap_or(false), has_strain_tensor: h.st.unwrap_or(false), has_curvature: h.cv.unwrap_or(false), has_phase_space_trajectory: h.tr.unwrap_or(false) });
        }
    }

    let (mut total_bytes, mut total_units, mut any_inhibited) = (0u32, 0u32, false);
    for p in &p64s[..plen] {
        if !p.typed { return Err(SpecializeError::MissingContainerType { subject: p.id, predicate: p.first_pred }); }
        let kind = match p.kind.unwrap_or(1) {
            1 => SurrogateKind::VolumetricTransmittance,
            2 => SurrogateKind::HighFreqBrdfLobe,
            3 => SurrogateKind::CoupledOperator,
            _ => return Err(SpecializeError::MalformedValue { predicate: P::P64_SURROGATE_KIND }),
        };
        let (wb, iu) = (p.bytes.unwrap_or(0), p.units.unwrap_or(0));
        total_bytes = total_bytes.checked_add(wb).ok_or(SpecializeError::P64WeightBudgetExceeded { weight_bytes: u32::MAX, max_bytes: policy.max_p64_weight_bytes })?;
        total_units = total_units.checked_add(iu).ok_or(SpecializeError::P64InstructionBudgetExceeded { units: u32::MAX, max_units: policy.max_p64_instruction_units })?;
        let over_w = wb > policy.max_p64_weight_bytes || total_bytes > policy.max_p64_weight_bytes;
        let over_i = iu > policy.max_p64_instruction_units || total_units > policy.max_p64_instruction_units;
        if policy.strict_p64_inline_budget && over_w { return Err(SpecializeError::P64WeightBudgetExceeded { weight_bytes: total_bytes.max(wb), max_bytes: policy.max_p64_weight_bytes }); }
        if policy.strict_p64_inline_budget && over_i { return Err(SpecializeError::P64InstructionBudgetExceeded { units: total_units.max(iu), max_units: policy.max_p64_instruction_units }); }
        any_inhibited |= over_w || over_i;
        plan.active_container_mask |= CONTAINER_BIT_P64;
        plan.p64 = Some(P64SurrogatePlan {
            kind, weight_bytes: total_bytes, instruction_units: total_units, low_rank_r: p.rank.unwrap_or(0),
            inline_mode: if any_inhibited { P64InlineMode::SubroutineFallbackTier2 } else { P64InlineMode::InlinedTier4 },
            inlining_inhibited: any_inhibited,
        });
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wgsl_forge::ontological_verify::{make_ns3_quin as mq, pack_float, pack_int};

    fn pol() -> SpecializePolicy {
        SpecializePolicy { narrowband_threshold_nm: 10.0, max_p64_weight_bytes: 65_536, max_p64_instruction_units: 2048, strict_p64_inline_budget: true }
    }

    #[test]
    fn sellmeier_bk7_cauchy_and_round2_regressions() {
        let bk7 = DispersionModel::Sellmeier { b: [1.03961212, 0.231792344, 1.01046945], c_um2: [0.00600069867, 0.0200179144, 103.560653] };
        assert!((bk7.evaluate_complex_ior(587.6, 0.0).unwrap().n - 1.5168).abs() < 1e-3);
        let c = (DispersionModel::Cauchy { a: 1.5046, b_um2: 0.0042, c_um4: 0.0 }).evaluate_complex_ior(587.6, 0.01).unwrap();
        assert!((c.n - 1.5168).abs() < 2e-3 && (c.kappa - 0.01).abs() < 1e-9);

        // Zero-intensity nonzero polarization Stokes [0.0, 0.009, 0.0, 0.0] MUST fail closed.
        let bad_stokes = [mq(1, P::RDF_TYPE, P::CLASS_EMF_BINDING, 1, 0), mq(1, P::EMF_STOKES_S0, pack_float(0.0), 1, 0), mq(1, P::EMF_STOKES_S1, pack_float(0.009), 1, 0)];
        assert!(matches!(specialize_coupled_physics(&bad_stokes, &pol()), Err(SpecializeError::UnphysicalStokesVector)));

        // Non-finite acoustic impedance (rho * c overflow) rejected.
        let bad_z = [mq(1, P::RDF_TYPE, P::CLASS_M64_BINDING, 1, 0), mq(1, P::M64_DENSITY, pack_float(f32::MAX), 1, 0), mq(2, P::RDF_TYPE, P::CLASS_QAC_BINDING, 1, 0), mq(2, P::QAC_SOUND_SPEED, pack_float(2.0), 1, 0)];
        assert!(matches!(specialize_coupled_physics(&bad_z, &pol()), Err(SpecializeError::InvalidAcousticParameters)));

        // Dual-subject aggregate .p64 budget exceeded (40k + 40k > 64k).
        let dual_p64 = [
            mq(1, P::RDF_TYPE, P::CLASS_P64_SURROGATE, 1, 0), mq(1, P::P64_WEIGHT_BYTES, pack_int(40_000), 1, 0),
            mq(2, P::RDF_TYPE, P::CLASS_P64_SURROGATE, 1, 0), mq(2, P::P64_WEIGHT_BYTES, pack_int(40_000), 1, 0),
        ];
        assert!(matches!(specialize_coupled_physics(&dual_p64, &pol()), Err(SpecializeError::P64WeightBudgetExceeded { .. })));

        // Untyped .p64 rejected & dual-subject bad HOLO 0x0306 caught.
        assert!(matches!(specialize_coupled_physics(&[mq(5, P::P64_WEIGHT_BYTES, pack_int(128), 1, 0)], &pol()), Err(SpecializeError::MissingContainerType { subject: 5, .. })));
        let dual_holo = [
            mq(1, P::RDF_TYPE, P::CLASS_HOLO_10D_BINDING, 1, 0), mq(1, P::HOLO_SECTION_KIND, pack_int(HOLO_SECTION_KIND), 1, 0),
            mq(2, P::RDF_TYPE, P::CLASS_HOLO_10D_BINDING, 1, 0), mq(2, P::HOLO_SECTION_KIND, pack_int(0x0305), 1, 0),
        ];
        assert!(matches!(specialize_coupled_physics(&dual_holo, &pol()), Err(SpecializeError::InvalidHoloSectionKind { actual: 0x0305 })));

        // Dual-subject bad Stokes caught + active .emf wavelength validates Sellmeier resonance.
        let dual_emf = [
            mq(1, P::RDF_TYPE, P::CLASS_EMF_BINDING, 1, 0), mq(1, P::EMF_STOKES_S0, pack_float(1.0), 1, 0),
            mq(2, P::RDF_TYPE, P::CLASS_EMF_BINDING, 1, 0), mq(2, P::EMF_STOKES_S0, pack_float(1.0), 1, 0), mq(2, P::EMF_STOKES_S1, pack_float(1.5), 1, 0),
        ];
        assert!(matches!(specialize_coupled_physics(&dual_emf, &pol()), Err(SpecializeError::UnphysicalStokesVector)));

        let res_wl = [
            mq(1, P::RDF_TYPE, P::CLASS_EMF_BINDING, 1, 0), mq(1, P::EMF_WAVELENGTH_NM, pack_float(1000.0), 1, 0),
            mq(2, P::RDF_TYPE, P::CLASS_M64_BINDING, 1, 0), mq(2, P::M64_SELLMEIER_B0, pack_float(1.0), 1, 0x2000_0000_0000_0042), mq(2, P::M64_SELLMEIER_C0, pack_float(1.0), 1, 0x4000_0000_0000_0099),
        ];
        assert!(matches!(specialize_coupled_physics(&res_wl, &pol()), Err(SpecializeError::DispersionSingularity)));

        // Round 3: sub-f32-underflow Stokes vectors rejected in f64 precision.
        for (s0, s1) in [(0.0_f32, 1.0e-25_f32), (1.0e-25_f32, 1.0e-24_f32)] {
            let sub = [mq(1, P::RDF_TYPE, P::CLASS_EMF_BINDING, 1, 0), mq(1, P::EMF_STOKES_S0, pack_float(s0), 1, 0), mq(1, P::EMF_STOKES_S1, pack_float(s1), 1, 0)];
            assert!(matches!(specialize_coupled_physics(&sub, &pol()), Err(SpecializeError::UnphysicalStokesVector)));
        }

        // Round 3: explicit invalid QAC_IMPEDANCE rejected even when .m64 is present.
        for bad_imp in [-10.0_f32, 0.0_f32] {
            let q = [
                mq(1, P::RDF_TYPE, P::CLASS_M64_BINDING, 1, 0), mq(1, P::M64_DENSITY, pack_float(2500.0), 1, 0),
                mq(2, P::RDF_TYPE, P::CLASS_QAC_BINDING, 1, 0), mq(2, P::QAC_SOUND_SPEED, pack_float(343.0), 1, 0),
                mq(2, P::QAC_IMPEDANCE, pack_float(bad_imp), 1, 0),
            ];
            assert!(matches!(specialize_coupled_physics(&q, &pol()), Err(SpecializeError::InvalidAcousticParameters)));
        }

        let mut nan_bw = pol();
        nan_bw.narrowband_threshold_nm = f32::NAN;
        assert!(matches!(specialize_coupled_physics(&[], &nan_bw), Err(SpecializeError::InvalidSpectralParameters)));
    }
}
