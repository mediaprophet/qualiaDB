//! 3-Stage `.q42` Ontological Physical Verifier (`ShEx → N3Logic → SHACL`/PROV/Isolation)
//! and coupled 5-container lowering (`.emf`, `.m64`, `.qac`, `.10d`, `.p64`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//! Protects the moral and material interests of the author (UDHR Art. 27(2), ICESCR Art. 15(1)(c))
//! while maintaining strictly zero-heap Tier-1 42 MiB Sentinel verification over `&[NQuin]`.

pub mod coord_frames;
pub mod hmc_isolation;
pub mod n3_specialize;
pub mod prov_dc_gate;
pub mod shex_hmc_gate;
pub mod si_units;

pub use coord_frames::{CoordFrame, CoordFrameError, FrameOp};
pub use hmc_isolation::{IsolationError, IsolationPolicy, IsolationSummary, HARD_MAX_RAYMARCH_STEPS};
pub use n3_specialize::{
    ComplexIor, CoupledPhysicsPlan, DispersionModel, EmfEvalMode, EmfLoweringPlan,
    Holo10dLoweringPlan, M64LoweringPlan, P64InlineMode, P64SurrogatePlan, QacLoweringPlan,
    SpecializeError, SpecializePolicy, SurrogateKind, CONTAINER_BIT_10D, CONTAINER_BIT_EMF,
    CONTAINER_BIT_M64, CONTAINER_BIT_P64, CONTAINER_BIT_QAC, HOLO_SECTION_KIND,
};
pub use prov_dc_gate::{ProvDcError, ProvDcSummary};
pub use shex_hmc_gate::{
    MembraneChannel, PortDirection, ShexGateError, ShexGateSummary, MAX_HMC_DEPTH,
};
pub use si_units::{SiUnitError, SiUnitVector, UnitBinaryOp};

use crate::foundation::frame_layout::{
    INLINE_TAG_BOOLEAN, INLINE_TAG_FLOAT, INLINE_TAG_INTEGER, INLINE_TAG_MASK, INLINE_VALUE_MASK,
    MSB_FLAG,
};
use crate::NQuin;

/// Fixed stack table capacity for `.hmc` capsules inside Tier-1 zero-heap verification.
pub const MAX_HMC_CAPSULES: usize = 32;
/// Fixed stack table capacity for unit/frame-checked compute nodes.
pub const MAX_TRACKED_NODES: usize = 64;

/// Canonical `q_hash` IRIs matching `core-ontologies/neuro-symbolic-shader-synthesis.n3`.
pub mod predicates {
    use crate::q_hash;

    pub const RDF_TYPE: u64 = q_hash("http://www.w3.org/1999/02/22-rdf-syntax-ns#type");
    pub const CLASS_HMC_CAPSULE: u64 = q_hash("https://ns.civics.au/qualiadb/neuro-symbolic-shader-synthesis#HmcCapsule");
    pub const CLASS_WIREFRAME_STUB: u64 = q_hash("https://ns.civics.au/qualiadb/neuro-symbolic-shader-synthesis#WireframeStub");
    pub const CLASS_MEMBRANE_PORT: u64 = q_hash("https://ns.civics.au/qualiadb/neuro-symbolic-shader-synthesis#MembranePort");
    pub const CLASS_EMF_BINDING: u64 = q_hash("https://ns.civics.au/qualiadb/neuro-symbolic-shader-synthesis#EmfFieldBinding");
    pub const CLASS_M64_BINDING: u64 = q_hash("https://ns.civics.au/qualiadb/neuro-symbolic-shader-synthesis#M64MatterBinding");
    pub const CLASS_QAC_BINDING: u64 = q_hash("https://ns.civics.au/qualiadb/neuro-symbolic-shader-synthesis#QacAcousticBinding");
    pub const CLASS_HOLO_10D_BINDING: u64 = q_hash("https://ns.civics.au/qualiadb/neuro-symbolic-shader-synthesis#Holo10dStreamBinding");
    pub const CLASS_P64_SURROGATE: u64 = q_hash("https://ns.civics.au/qualiadb/neuro-symbolic-shader-synthesis#P64SurrogateBinding");

    pub const CONTAINS_CAPSULE: u64 = q_hash("urn:qualia:ns3:containsCapsule");
    pub const HAS_MEMBRANE_PORT: u64 = q_hash("urn:qualia:ns3:hasMembranePort");
    pub const PORT_DIRECTION: u64 = q_hash("urn:qualia:ns3:portDirection");
    pub const PORT_CHANNEL: u64 = q_hash("urn:qualia:ns3:portChannel");
    pub const PORT_ALLOWED: u64 = q_hash("urn:qualia:ns3:portAllowed");
    pub const INJECTS_CHANNEL: u64 = q_hash("urn:qualia:ns3:injectsChannel");
    pub const CH_ACOUSTICS: u64 = q_hash("urn:qualia:ns3:ChannelAcoustics");
    pub const CH_AMBIENT_RADIANCE: u64 = q_hash("urn:qualia:ns3:ChannelAmbientRadiance");
    pub const CH_THERMAL_OFFSET: u64 = q_hash("urn:qualia:ns3:ChannelThermalOffset");
    pub const CH_MOISTURE_FILM: u64 = q_hash("urn:qualia:ns3:ChannelMoistureFilm");
    pub const CH_PRECIPITATION: u64 = q_hash("urn:qualia:ns3:ChannelPrecipitation");
    pub const CH_WIND_FIELD: u64 = q_hash("urn:qualia:ns3:ChannelWindField");
    pub const CH_GEOMETRY_PROXY: u64 = q_hash("urn:qualia:ns3:ChannelGeometryProxy");
    pub const CH_SPECTRAL_IRRADIANCE: u64 = q_hash("urn:qualia:ns3:ChannelSpectralIrradiance");

    pub const SI_UNIT: u64 = q_hash("urn:qualia:ns3:siUnit");
    pub const UNIT_OP: u64 = q_hash("urn:qualia:ns3:unitOp");
    pub const UNIT_LHS: u64 = q_hash("urn:qualia:ns3:unitLhs");
    pub const UNIT_RHS: u64 = q_hash("urn:qualia:ns3:unitRhs");
    pub const COORD_FRAME: u64 = q_hash("urn:qualia:ns3:coordFrame");
    pub const FRAME_OP: u64 = q_hash("urn:qualia:ns3:frameOp");
    pub const FRAME_LHS: u64 = q_hash("urn:qualia:ns3:frameLhs");
    pub const FRAME_RHS: u64 = q_hash("urn:qualia:ns3:frameRhs");
    pub const FRAME_TRANSFORM_TO: u64 = q_hash("urn:qualia:ns3:frameTransformTo");

    pub const DCTERMS_CREATOR: u64 = q_hash("http://purl.org/dc/terms/creator");
    pub const DCTERMS_LICENSE: u64 = q_hash("http://purl.org/dc/terms/license");
    pub const DCTERMS_SOURCE: u64 = q_hash("http://purl.org/dc/terms/source");
    pub const PROV_WAS_GENERATED_BY: u64 = q_hash("http://www.w3.org/ns/prov#wasGeneratedBy");
    pub const PROV_WAS_ATTRIBUTED_TO: u64 = q_hash("http://www.w3.org/ns/prov#wasAttributedTo");
    pub const PROV_WAS_DERIVED_FROM: u64 = q_hash("http://www.w3.org/ns/prov#wasDerivedFrom");
    pub const PROV_GENERATED_AT_TIME: u64 = q_hash("http://www.w3.org/ns/prov#generatedAtTime");
    pub const MODEL_CHECKPOINT_DIGEST: u64 = q_hash("urn:qualia:ns3:modelCheckpointDigest");

    pub const REQUESTS_SCENE_DEPTH: u64 = q_hash("urn:qualia:ns3:requestsSceneDepth");
    pub const REQUESTS_BUFFER: u64 = q_hash("urn:qualia:ns3:requestsBuffer");
    pub const BUFFER_SCENE_DEPTH: u64 = q_hash("urn:qualia:ns3:buffer:sceneDepth");
    pub const BUFFER_GLOBAL_FRAMEBUFFER: u64 = q_hash("urn:qualia:ns3:buffer:globalFramebuffer");
    pub const HAS_UNBOUNDED_LOOP: u64 = q_hash("urn:qualia:ns3:hasUnboundedLoop");
    pub const LOOP_BOUND: u64 = q_hash("urn:qualia:ns3:loopBound");
    pub const MAX_RAYMARCH_STEPS: u64 = q_hash("urn:qualia:ns3:maxRaymarchSteps");
    pub const INSTRUCTION_COUNT: u64 = q_hash("urn:qualia:ns3:instructionCount");
    pub const OVERRIDES_COLORIMETRIC: u64 = q_hash("urn:qualia:ns3:overridesColorimetric");
    pub const WORKING_COLOR_SPACE: u64 = q_hash("urn:qualia:ns3:workingColorSpace");
    pub const COLOR_SPACE_ACES_CG: u64 = q_hash("urn:qualia:ns3:colorSpace:ACEScg");
    pub const DISPLAY_TRANSFORM: u64 = q_hash("urn:qualia:ns3:displayTransform");
    pub const TRANSFORM_AGX: u64 = q_hash("urn:qualia:ns3:displayTransform:AgX");
    pub const PEAK_NITS: u64 = q_hash("urn:qualia:ns3:peakNits");

    pub const EMF_BAND_COUNT: u64 = q_hash("urn:qualia:ns3:emfBandCount");
    pub const EMF_WAVELENGTH_NM: u64 = q_hash("urn:qualia:ns3:emfWavelengthNm");
    pub const BANDWIDTH_NM: u64 = q_hash("urn:qualia:ns3:bandwidthNm");
    pub const IS_MONOCHROMATIC: u64 = q_hash("urn:qualia:ns3:isMonochromatic");
    pub const EMF_COHERENT_PHASE: u64 = q_hash("urn:qualia:ns3:emfCoherentPhase");
    pub const EMF_STOKES_S0: u64 = q_hash("urn:qualia:ns3:stokesS0");
    pub const EMF_STOKES_S1: u64 = q_hash("urn:qualia:ns3:stokesS1");
    pub const EMF_STOKES_S2: u64 = q_hash("urn:qualia:ns3:stokesS2");
    pub const EMF_STOKES_S3: u64 = q_hash("urn:qualia:ns3:stokesS3");
    pub const M64_SELLMEIER_B: u64 = q_hash("urn:qualia:ns3:sellmeierB");
    pub const M64_SELLMEIER_C: u64 = q_hash("urn:qualia:ns3:sellmeierC");
    pub const M64_CAUCHY_COEFF: u64 = q_hash("urn:qualia:ns3:cauchyCoeff");
    pub const M64_KAPPA: u64 = q_hash("urn:qualia:ns3:extinctionKappa");
    pub const M64_SOLAR_ABSORPTANCE: u64 = q_hash("urn:qualia:ns3:solarAbsorptance");
    pub const M64_THERMAL_COND: u64 = q_hash("urn:qualia:ns3:thermalConductivity");
    pub const M64_SPECIFIC_HEAT: u64 = q_hash("urn:qualia:ns3:specificHeat");
    pub const M64_DENSITY: u64 = q_hash("urn:qualia:ns3:matterDensityKgM3");
    pub const QAC_SOUND_SPEED: u64 = q_hash("urn:qualia:ns3:qacSoundSpeed");
    pub const QAC_IMPEDANCE: u64 = q_hash("urn:qualia:ns3:qacImpedance");
    pub const QAC_ABSORPTION_BANDS: u64 = q_hash("urn:qualia:ns3:qacAbsorptionBands");
    pub const QAC_IR_TAPS: u64 = q_hash("urn:qualia:ns3:qacImpulseResponseTaps");
    pub const HOLO_SECTION_KIND: u64 = q_hash("urn:qualia:ns3:holoSectionKind");
    pub const HOLO_SIMD_WIDTH: u64 = q_hash("urn:qualia:ns3:holoSimdSliceWidth");
    pub const HOLO_BIT_DEPTH: u64 = q_hash("urn:qualia:ns3:holoPackedBitDepth");
    pub const HOLO_DERIVATIVES: u64 = q_hash("urn:qualia:ns3:holoHighOrderDerivatives");
    pub const HOLO_STRAIN: u64 = q_hash("urn:qualia:ns3:holoStrainTensor");
    pub const HOLO_CURVATURE: u64 = q_hash("urn:qualia:ns3:holoCurvature");
    pub const HOLO_TRAJECTORY: u64 = q_hash("urn:qualia:ns3:holoPhaseSpaceTrajectory");
    pub const P64_SURROGATE_KIND: u64 = q_hash("urn:qualia:ns3:p64SurrogateKind");
    pub const P64_WEIGHT_BYTES: u64 = q_hash("urn:qualia:ns3:p64WeightBytes");
    pub const P64_INSTRUCTION_UNITS: u64 = q_hash("urn:qualia:ns3:p64InstructionUnits");
    pub const P64_LOW_RANK_R: u64 = q_hash("urn:qualia:ns3:p64LowRankR");
}

/// Construct a 48-byte `NQuin` with canonical 5-field XOR parity.
#[inline(always)]
pub const fn make_ns3_quin(s: u64, p: u64, o: u64, c: u64, m: u64) -> NQuin {
    NQuin {
        subject: s,
        predicate: p,
        object: o,
        context: c,
        metadata: m,
        parity: NQuin::calculate_parity(s, p, o, c, m),
    }
}

/// Encode an unsigned integer (`< 2^60`) using the canonical `INLINE_TAG_INTEGER` tag.
#[inline(always)]
pub const fn pack_int(value: u64) -> u64 {
    INLINE_TAG_INTEGER | (value & INLINE_VALUE_MASK)
}

/// Decode a canonical `INLINE_TAG_INTEGER` object value (rejecting MSB-set / other tags).
#[inline(always)]
pub const fn unpack_int(raw: u64) -> Option<u64> {
    if (raw & MSB_FLAG) == 0 && (raw & INLINE_TAG_MASK) == INLINE_TAG_INTEGER {
        Some(raw & INLINE_VALUE_MASK)
    } else {
        None
    }
}

/// Encode a boolean using the canonical `INLINE_TAG_BOOLEAN` tag.
#[inline(always)]
pub const fn pack_bool(value: bool) -> u64 {
    INLINE_TAG_BOOLEAN | (value as u64)
}

/// Decode a canonical `INLINE_TAG_BOOLEAN` object value (rejecting non-0/1 payloads).
#[inline(always)]
pub const fn unpack_bool(raw: u64) -> Option<bool> {
    if (raw & MSB_FLAG) == 0 && (raw & INLINE_TAG_MASK) == INLINE_TAG_BOOLEAN {
        match raw & INLINE_VALUE_MASK {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    } else {
        None
    }
}

/// Encode a finite `f32` using the canonical `INLINE_TAG_FLOAT` tag.
#[inline(always)]
pub fn pack_float(value: f32) -> u64 {
    crate::foundation::frame_layout::pack_float_object(value)
}

/// Decode a finite `f32` from a canonical `INLINE_TAG_FLOAT` object (rejects NaN/Inf/other tags).
#[inline(always)]
pub fn unpack_float(raw: u64) -> Option<f32> {
    if (raw & MSB_FLAG) == 0 && (raw & INLINE_TAG_MASK) == INLINE_TAG_FLOAT {
        let f = crate::foundation::frame_layout::unpack_float_object(raw);
        if f.is_finite() {
            return Some(f);
        }
    }
    None
}

/// Host policy context driving the 3-stage `.q42` ontological verifier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OntologicalVerifyContext {
    pub root_capsule_id: u64,
    pub max_cycle_depth: u8,
    pub max_raymarch_steps: u32,
    pub max_static_loop_bound: u32,
    pub max_hmc_instructions: u32,
    pub max_peak_nits: f32,
    pub narrowband_threshold_nm: f32,
    pub max_p64_weight_bytes: u32,
    pub max_p64_instruction_units: u32,
    pub require_checkpoint_digest: bool,
    pub strict_p64_inline_budget: bool,
}

impl Default for OntologicalVerifyContext {
    fn default() -> Self {
        Self {
            root_capsule_id: 0,
            max_cycle_depth: MAX_HMC_DEPTH,
            max_raymarch_steps: HARD_MAX_RAYMARCH_STEPS,
            max_static_loop_bound: 1024,
            max_hmc_instructions: 4096,
            max_peak_nits: 1000.0,
            narrowband_threshold_nm: 10.0,
            max_p64_weight_bytes: 65_536,
            max_p64_instruction_units: 2048,
            require_checkpoint_digest: false,
            strict_p64_inline_budget: true,
        }
    }
}

/// Verified plan emitted after all 3 stages succeed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VerifiedPhysicsPlan {
    pub verified_quin_count: usize,
    pub shex: ShexGateSummary,
    pub nodes_unit_checked: usize,
    pub nodes_frame_checked: usize,
    pub coupled_physics: CoupledPhysicsPlan,
    pub prov_dc: ProvDcSummary,
    pub isolation: IsolationSummary,
}

/// Structured fail-closed diagnostic returned by [`verify_graph_zero_heap`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OntologicalVerifyError {
    EmptyGraph,
    InvalidContext { reason: &'static str },
    ParityViolation { index: usize },
    Shex(ShexGateError),
    SiUnit(SiUnitError),
    CoordFrame(CoordFrameError),
    Specialize(SpecializeError),
    ProvDc(ProvDcError),
    Isolation(IsolationError),
}

/// Run the full 3-stage `.q42` verifier (`ShEx → N3Logic → SHACL/PROV/Isolation`) with zero heap
/// allocations and fail-closed canonical 5-field XOR parity enforcement.
pub fn verify_graph_zero_heap(
    quins: &[NQuin],
    ctx: &OntologicalVerifyContext,
) -> Result<VerifiedPhysicsPlan, OntologicalVerifyError> {
    if quins.is_empty() {
        return Err(OntologicalVerifyError::EmptyGraph);
    }
    if ctx.max_raymarch_steps == 0 || ctx.max_raymarch_steps > HARD_MAX_RAYMARCH_STEPS {
        return Err(OntologicalVerifyError::InvalidContext {
            reason: "max_raymarch_steps must be in 1..=31",
        });
    }
    if ctx.max_cycle_depth > MAX_HMC_DEPTH {
        return Err(OntologicalVerifyError::InvalidContext {
            reason: "max_cycle_depth exceeds MAX_HMC_DEPTH",
        });
    }
    if !ctx.max_peak_nits.is_finite()
        || ctx.max_peak_nits <= 0.0
        || !ctx.narrowband_threshold_nm.is_finite()
        || ctx.narrowband_threshold_nm < 0.0
    {
        return Err(OntologicalVerifyError::InvalidContext {
            reason: "invalid finite threshold in context",
        });
    }
    for (index, q) in quins.iter().enumerate() {
        if !q.verify_ecc_parity() {
            return Err(OntologicalVerifyError::ParityViolation { index });
        }
    }

    let shex = shex_hmc_gate::validate_shex_hmc_graph(quins, ctx.max_cycle_depth)
        .map_err(OntologicalVerifyError::Shex)?;
    let nodes_unit_checked = si_units::verify_si_units(quins).map_err(OntologicalVerifyError::SiUnit)?;
    let nodes_frame_checked =
        coord_frames::verify_coord_frames(quins).map_err(OntologicalVerifyError::CoordFrame)?;
    let coupled_physics = n3_specialize::specialize_coupled_physics(
        quins,
        &SpecializePolicy {
            narrowband_threshold_nm: ctx.narrowband_threshold_nm,
            max_p64_weight_bytes: ctx.max_p64_weight_bytes,
            max_p64_instruction_units: ctx.max_p64_instruction_units,
            strict_p64_inline_budget: ctx.strict_p64_inline_budget,
        },
    )
    .map_err(OntologicalVerifyError::Specialize)?;
    let prov_dc = prov_dc_gate::verify_prov_dc_gate(quins, ctx.require_checkpoint_digest)
        .map_err(OntologicalVerifyError::ProvDc)?;
    let isolation = hmc_isolation::verify_hmc_isolation(
        quins,
        &IsolationPolicy {
            root_capsule_id: ctx.root_capsule_id,
            max_raymarch_steps: ctx.max_raymarch_steps,
            max_static_loop_bound: ctx.max_static_loop_bound,
            max_hmc_instructions: ctx.max_hmc_instructions,
            max_peak_nits: ctx.max_peak_nits,
        },
    )
    .map_err(OntologicalVerifyError::Isolation)?;

    Ok(VerifiedPhysicsPlan {
        verified_quin_count: quins.len(),
        shex,
        nodes_unit_checked,
        nodes_frame_checked,
        coupled_physics,
        prov_dc,
        isolation,
    })
}

#[cfg(test)]
mod tests {
    use super::{make_ns3_quin as mq, predicates as P, *};
    use crate::specialized_libs::computational_geometry::allocation_counter::assert_zero_alloc;

    fn build_valid_coupled_graph() -> Vec<NQuin> {
        let (cap, ctx) = (1u64, 42u64);
        let rad = SiUnitVector::SPECTRAL_RADIANCE.pack_u64().unwrap();
        let ws = CoordFrame::WorldSpace.encode_object();
        vec![
            mq(cap, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, ctx, 0),
            mq(cap, P::DCTERMS_CREATOR, 0xA1, ctx, 0),
            mq(cap, P::DCTERMS_LICENSE, 0xA2, ctx, 0),
            mq(cap, P::DCTERMS_SOURCE, 0xA3, ctx, 0),
            mq(cap, P::PROV_WAS_GENERATED_BY, 0xA4, ctx, 0),
            mq(cap, P::PROV_WAS_ATTRIBUTED_TO, 0xA5, ctx, 0),
            mq(cap, P::PROV_WAS_DERIVED_FROM, 0xA6, ctx, 0),
            mq(cap, P::PROV_GENERATED_AT_TIME, pack_int(1_767_139_200), ctx, 0),
            mq(cap, P::HAS_MEMBRANE_PORT, 90, ctx, 0),
            mq(90, P::RDF_TYPE, P::CLASS_MEMBRANE_PORT, ctx, 0),
            mq(90, P::PORT_DIRECTION, pack_int(3), ctx, 0),
            mq(90, P::PORT_CHANNEL, P::CH_ACOUSTICS, ctx, 0),
            mq(90, P::PORT_ALLOWED, pack_bool(true), ctx, 0),
            mq(91, P::RDF_TYPE, P::CLASS_WIREFRAME_STUB, ctx, 0),
            mq(cap, P::CONTAINS_CAPSULE, 91, ctx, 0),
            mq(10, P::UNIT_OP, pack_int(UnitBinaryOp::Add as u64), ctx, 0),
            mq(10, P::UNIT_LHS, rad, ctx, 0), mq(10, P::UNIT_RHS, rad, ctx, 0), mq(10, P::SI_UNIT, rad, ctx, 0),
            mq(11, P::FRAME_OP, pack_int(FrameOp::Add as u64), ctx, 0),
            mq(11, P::FRAME_LHS, ws, ctx, 0), mq(11, P::FRAME_RHS, ws, ctx, 0), mq(11, P::COORD_FRAME, ws, ctx, 0),
            mq(20, P::RDF_TYPE, P::CLASS_EMF_BINDING, ctx, 0),
            mq(20, P::EMF_BAND_COUNT, pack_int(16), ctx, 0),
            mq(20, P::BANDWIDTH_NM, pack_float(280.0), ctx, 0),
            mq(20, P::EMF_COHERENT_PHASE, pack_bool(true), ctx, 0),
            mq(20, P::EMF_STOKES_S0, pack_float(1.0), ctx, 0),
            mq(20, P::EMF_STOKES_S1, pack_float(0.6), ctx, 0),
            mq(20, P::EMF_STOKES_S2, pack_float(0.0), ctx, 0),
            mq(20, P::EMF_STOKES_S3, pack_float(0.8), ctx, 0),
            mq(30, P::RDF_TYPE, P::CLASS_M64_BINDING, ctx, 0),
            mq(30, P::M64_SELLMEIER_B, pack_float(1.0396121), ctx, 0),
            mq(30, P::M64_SELLMEIER_B, pack_float(0.2317923), ctx, 1),
            mq(30, P::M64_SELLMEIER_B, pack_float(1.0104695), ctx, 2),
            mq(30, P::M64_SELLMEIER_C, pack_float(0.0060007), ctx, 0),
            mq(30, P::M64_SELLMEIER_C, pack_float(0.0200179), ctx, 1),
            mq(30, P::M64_SELLMEIER_C, pack_float(103.56065), ctx, 2),
            mq(30, P::M64_SOLAR_ABSORPTANCE, pack_float(0.35), ctx, 0),
            mq(30, P::M64_THERMAL_COND, pack_float(1.1), ctx, 0),
            mq(30, P::M64_SPECIFIC_HEAT, pack_float(858.0), ctx, 0),
            mq(30, P::M64_DENSITY, pack_float(2510.0), ctx, 0),
            mq(40, P::RDF_TYPE, P::CLASS_QAC_BINDING, ctx, 0),
            mq(40, P::QAC_SOUND_SPEED, pack_float(343.0), ctx, 0),
            mq(40, P::QAC_ABSORPTION_BANDS, pack_int(8), ctx, 0),
            mq(40, P::QAC_IR_TAPS, pack_int(256), ctx, 0),
            mq(50, P::RDF_TYPE, P::CLASS_HOLO_10D_BINDING, ctx, 0),
            mq(50, P::HOLO_SECTION_KIND, pack_int(HOLO_SECTION_KIND), ctx, 0),
            mq(50, P::HOLO_SIMD_WIDTH, pack_int(8), ctx, 0),
            mq(50, P::HOLO_BIT_DEPTH, pack_int(16), ctx, 0),
            mq(50, P::HOLO_DERIVATIVES, pack_bool(true), ctx, 0),
            mq(50, P::HOLO_STRAIN, pack_bool(true), ctx, 0),
            mq(50, P::HOLO_CURVATURE, pack_bool(true), ctx, 0),
            mq(50, P::HOLO_TRAJECTORY, pack_bool(true), ctx, 0),
            mq(60, P::RDF_TYPE, P::CLASS_P64_SURROGATE, ctx, 0),
            mq(60, P::MODEL_CHECKPOINT_DIGEST, 0xCAFE_BABE, ctx, 0),
            mq(60, P::P64_SURROGATE_KIND, pack_int(1), ctx, 0),
            mq(60, P::P64_WEIGHT_BYTES, pack_int(32_768), ctx, 0),
            mq(60, P::P64_INSTRUCTION_UNITS, pack_int(1024), ctx, 0),
            mq(60, P::P64_LOW_RANK_R, pack_int(8), ctx, 0),
            mq(cap, P::MAX_RAYMARCH_STEPS, pack_int(31), ctx, 0),
            mq(cap, P::LOOP_BOUND, pack_int(64), ctx, 0),
            mq(cap, P::INSTRUCTION_COUNT, pack_int(1024), ctx, 0),
            mq(cap, P::WORKING_COLOR_SPACE, P::COLOR_SPACE_ACES_CG, ctx, 0),
            mq(cap, P::DISPLAY_TRANSFORM, P::TRANSFORM_AGX, ctx, 0),
            mq(cap, P::PEAK_NITS, pack_float(800.0), ctx, 0),
        ]
    }

    #[test]
    fn full_coupled_graph_passes_zero_alloc_and_monochromatic_collapse() {
        assert_eq!(core::mem::size_of::<NQuin>(), 48);
        let graph = build_valid_coupled_graph();
        let ctx = OntologicalVerifyContext { root_capsule_id: 1, ..OntologicalVerifyContext::default() };
        let mut plan_out = None;
        assert_zero_alloc("ontological_verify::verify_graph_zero_heap", || {
            plan_out = Some(verify_graph_zero_heap(&graph, &ctx).expect("valid graph"));
        });
        let plan = plan_out.unwrap();
        assert_eq!(plan.coupled_physics.active_container_mask, 0b1_1111);
        assert_eq!(plan.shex.pruned_stubs, 1);
        assert!(plan.coupled_physics.m64.unwrap().unified_optical_thermal_pass);
        assert!(plan.coupled_physics.qac.unwrap().coupled_to_m64_density);
        assert_eq!(plan.coupled_physics.p64.unwrap().inline_mode, P64InlineMode::InlinedTier4);
        assert_eq!(plan.prov_dc.checkpoint_digests_verified, 1);
        let n = plan.coupled_physics.m64.unwrap().dispersion.unwrap().evaluate_complex_ior(587.6, 0.0).unwrap().n;
        assert!((n - 1.5168).abs() < 1e-3);

        let mut mono = graph;
        mono.push(mq(20, P::IS_MONOCHROMATIC, pack_bool(true), 42, 0));
        mono.push(mq(20, P::EMF_WAVELENGTH_NM, pack_float(532.0), 42, 0));
        let mp = verify_graph_zero_heap(&mono, &ctx).unwrap();
        assert!(mp.coupled_physics.monochromatic_collapsed);
        let emf = mp.coupled_physics.emf.unwrap();
        assert!(emf.stokes_collapsed_to_scalar && emf.saved_spectral_bands == 15);
        assert!(matches!(emf.mode, EmfEvalMode::MonochromaticScalar { .. }));
    }

    #[test]
    fn negative_gates_fail_closed() {
        let ctx = OntologicalVerifyContext::default();
        let mut g = build_valid_coupled_graph();
        g.push(mq(12, P::UNIT_OP, pack_int(UnitBinaryOp::Add as u64), 42, 0));
        g.push(mq(12, P::UNIT_LHS, SiUnitVector::SPECTRAL_RADIANCE.pack_u64().unwrap(), 42, 0));
        g.push(mq(12, P::UNIT_RHS, SiUnitVector::DIMENSIONLESS.pack_u64().unwrap(), 42, 0));
        assert!(matches!(verify_graph_zero_heap(&g, &ctx), Err(OntologicalVerifyError::SiUnit(_))));

        let mut g = build_valid_coupled_graph();
        g.push(mq(13, P::FRAME_OP, pack_int(FrameOp::Add as u64), 42, 0));
        g.push(mq(13, P::FRAME_LHS, CoordFrame::WorldSpace.encode_object(), 42, 0));
        g.push(mq(13, P::FRAME_RHS, CoordFrame::ViewSpace.encode_object(), 42, 0));
        assert!(matches!(verify_graph_zero_heap(&g, &ctx), Err(OntologicalVerifyError::CoordFrame(_))));

        let g: Vec<NQuin> = build_valid_coupled_graph().into_iter().filter(|q| q.predicate != P::DCTERMS_LICENSE).collect();
        assert!(matches!(verify_graph_zero_heap(&g, &ctx), Err(OntologicalVerifyError::ProvDc(_))));

        let mut g = build_valid_coupled_graph();
        g.push(mq(1, P::REQUESTS_SCENE_DEPTH, pack_bool(true), 42, 0));
        assert!(matches!(verify_graph_zero_heap(&g, &ctx), Err(OntologicalVerifyError::Isolation(IsolationError::SceneDepthForbidden { .. }))));

        let mut g = build_valid_coupled_graph();
        g[0].parity ^= 1;
        assert!(matches!(verify_graph_zero_heap(&g, &ctx), Err(OntologicalVerifyError::ParityViolation { index: 0 })));

        let mut g = build_valid_coupled_graph();
        g.push(mq(1, P::HAS_UNBOUNDED_LOOP, pack_bool(true), 42, 0));
        assert!(matches!(verify_graph_zero_heap(&g, &ctx), Err(OntologicalVerifyError::Isolation(IsolationError::UnboundedLoopForbidden { .. }))));

        let mut g = build_valid_coupled_graph();
        g.push(mq(1, P::MAX_RAYMARCH_STEPS, pack_int(32), 42, 0));
        assert!(matches!(verify_graph_zero_heap(&g, &ctx), Err(OntologicalVerifyError::Isolation(IsolationError::RaymarchStepCapExceeded { steps: 32, .. }))));
    }
}
