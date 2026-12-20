//! `qinst:SemanticInstrument` bridge to `etalon-wgsl-forge` WESL linking and Prism validation.
//!
//! Binds `si:EntryPoint` to Prism-validated WESL/WGSL compute kernels using APIs present in
//! pinned `etalon-wgsl-forge` (`WeslModuleRegistry`, `certify::validate_wgsl`, and
//! `layout_verifier::verify_wgsl_struct_layout` under `gpu-runtime`), enforces fail-closed
//! `si:HonestyPolicy`, verifies deterministic `si:TestManifest` vectors, and records
//! `odrl:hasPolicy` (`PC-PAYDOWN-1.0`) and `prov:wasAttributedTo` on execution reports.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use etalon_wgsl_forge::wesl_linker::WeslModuleRegistry;
use serde::{Deserialize, Serialize};

use super::errors::InstrumentError;
pub use super::wgsl_bridge_capsules::reference_qinst_capsules;
use super::wgsl_bridge_shaders::{FROZEN_ABI_MODULE_PATH, FROZEN_ABI_WGSL};

/// Stefan-Boltzmann constant in W / (m^2 * K^4).
pub const STEFAN_BOLTZMANN_SIGMA: f64 = 5.670_374_419e-8;
const CANTILEVER_BETA1_L_SQ: f64 = 3.516_015_268_5;

pub const QINST_EULER_BERNOULLI_ENTRY: &str = "qinst.euler_bernoulli.branch_sway";
pub const QINST_KIRCHHOFF_THERMAL_ENTRY: &str = "qinst.kirchhoff.radiative_thermal";
pub const QINST_MONIN_OBUKHOV_ENTRY: &str = "qinst.monin_obukhov.convective_cooling";

/// Binding from an `si:EntryPoint` to a Prism-validated WESL/WGSL compute entry point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WgslInstrumentEntrypoint {
    pub si_entry_point: String,
    pub wesl_module_path: String,
    pub wgsl_entry_point: String,
    pub trait_or_phenomenon_uri: String,
}

/// Reconciliation Bridge §1.2 type alias for [`WgslInstrumentEntrypoint`].
pub type WeglInstrumentEntrypoint = WgslInstrumentEntrypoint;

/// Physical domain of a required fail-closed input constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HonestyInputDomain {
    M64,
    Emf,
}

/// Fail-closed `si:HonestyPolicy` requirement for one `.m64` or `.emf` input parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HonestyInputRequirement {
    pub field: String,
    pub domain: HonestyInputDomain,
    pub strictly_positive: bool,
    pub unit_interval: bool,
}

/// Deterministic `si:TestManifest` vector verified against the capsule's physical formula.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeterministicVector {
    pub name: String,
    pub inputs: BTreeMap<String, f64>,
    pub expected_outputs: BTreeMap<String, f64>,
    pub tolerance: f64,
}

/// Supported specialist `qinst:SemanticInstrument` reference physics capsules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QinstCapsuleKind {
    EulerBernoulliBranchSway,
    KirchhoffRadiativeThermal,
    MoninObukhovConvectiveCooling,
}

/// Complete specification of a `qinst:SemanticInstrument` WESL/WGSL capsule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QinstCapsuleSpec {
    pub kind: QinstCapsuleKind,
    pub instrument_class: String,
    pub instrument_uri: String,
    pub release_id: String,
    pub format_version: String,
    pub entrypoint: WgslInstrumentEntrypoint,
    pub odrl_policy_uri: String,
    pub prov_was_attributed_to: String,
    pub honesty_fail_closed: bool,
    pub input_requirements: Vec<HonestyInputRequirement>,
    pub wesl_source: String,
    pub test_vectors: Vec<DeterministicVector>,
}

/// Result of linking and Prism-validating a `qinst:` WESL/WGSL capsule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WgslValidationSummary {
    pub linked_source_hash: String,
    pub entry_points: Vec<String>,
    pub prism_validated: bool,
    pub prism_status: String,
}

/// Durable execution report emitted by a `qinst:SemanticInstrument` evaluation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QinstExecutionReport {
    pub instrument_class: String,
    pub instrument_uri: String,
    pub release_id: String,
    pub si_entry_point: String,
    pub wesl_module_path: String,
    pub wgsl_entry_point: String,
    pub linked_source_hash: String,
    pub prism_validated: bool,
    pub prism_status: String,
    pub odrl_policy_uri: String,
    pub prov_was_attributed_to: String,
    pub vectors_verified: usize,
    pub outputs: BTreeMap<String, f64>,
}

/// Returns true if `entry_point` matches a registered `qinst:` WESL/WGSL entry point.
pub fn is_qinst_wgsl_entry_point(entry_point: &str) -> bool {
    qinst_capsule_by_entry_point(entry_point).is_some()
}

/// Looks up a reference `qinst:` capsule by its `si:EntryPoint` name.
pub fn qinst_capsule_by_entry_point(entry_point: &str) -> Option<QinstCapsuleSpec> {
    reference_qinst_capsules()
        .into_iter()
        .find(|spec| spec.entrypoint.si_entry_point == entry_point)
}

/// Looks up a reference `qinst:` capsule by its release ID or instrument URI.
pub fn qinst_capsule_by_release_or_uri(id: &str) -> Option<QinstCapsuleSpec> {
    reference_qinst_capsules()
        .into_iter()
        .find(|spec| spec.release_id == id || spec.instrument_uri == id)
}

/// Links the capsule WESL via `WeslModuleRegistry` and runs Prism WGSL validation under `gpu-runtime`.
pub fn validate_qinst_capsule_wgsl(
    spec: &QinstCapsuleSpec,
) -> Result<WgslValidationSummary, InstrumentError> {
    if spec.odrl_policy_uri.trim().is_empty() {
        return Err(InstrumentError::MissingField("odrl_policy_uri"));
    }
    if spec.prov_was_attributed_to.trim().is_empty() {
        return Err(InstrumentError::MissingField("prov_was_attributed_to"));
    }
    if !spec.honesty_fail_closed {
        return Err(InstrumentError::Canonical(
            "qinst:SemanticInstrument must enforce fail-closed si:HonestyPolicy".into(),
        ));
    }

    let mut registry = WeslModuleRegistry::new();
    registry
        .register(FROZEN_ABI_MODULE_PATH, FROZEN_ABI_WGSL)
        .map_err(|e| InstrumentError::Canonical(format!("wesl abi register: {e}")))?;
    let flags = BTreeMap::new();
    let linked = registry
        .link_source(&spec.entrypoint.wesl_module_path, &spec.wesl_source, &flags)
        .map_err(|e| InstrumentError::Canonical(format!("wesl link: {e}")))?;

    #[cfg(feature = "gpu-runtime")]
    {
        let report = etalon_wgsl_forge::certify::validate_wgsl(&linked.wgsl)
            .map_err(|e| InstrumentError::Canonical(format!("prism wgsl validate: {e}")))?;
        if !report.prism_validated {
            return Err(InstrumentError::Canonical(
                "prism validation did not run under gpu-runtime".into(),
            ));
        }
        if !report
            .entry_points
            .iter()
            .any(|ep| ep == &spec.entrypoint.wgsl_entry_point)
        {
            return Err(InstrumentError::UnknownEntryPoint);
        }
        Ok(WgslValidationSummary {
            linked_source_hash: linked.source_hash,
            entry_points: report.entry_points,
            prism_validated: true,
            prism_status: "prism-validated".into(),
        })
    }

    #[cfg(not(feature = "gpu-runtime"))]
    {
        Ok(WgslValidationSummary {
            linked_source_hash: linked.source_hash,
            entry_points: vec![spec.entrypoint.wgsl_entry_point.clone()],
            prism_validated: false,
            prism_status: "prism-validate-disabled-non-gpu-profile".into(),
        })
    }
}

/// Fail-closed `si:HonestyPolicy` enforcement: rejects missing, non-finite, or out-of-bounds inputs.
pub fn enforce_honesty_inputs(
    spec: &QinstCapsuleSpec,
    inputs: &BTreeMap<String, f64>,
) -> Result<(), InstrumentError> {
    for req in &spec.input_requirements {
        let Some(&val) = inputs.get(&req.field) else {
            return Err(InstrumentError::MissingInput);
        };
        if !val.is_finite() {
            return Err(InstrumentError::Canonical(format!(
                "honesty fail-closed: non-finite input `{}`",
                req.field
            )));
        }
        if req.strictly_positive && val <= 0.0 {
            return Err(InstrumentError::Canonical(format!(
                "honesty fail-closed: `{}` must be > 0 (got {val})",
                req.field
            )));
        }
        if !req.strictly_positive && val < 0.0 {
            return Err(InstrumentError::Canonical(format!(
                "honesty fail-closed: `{}` must be >= 0 (got {val})",
                req.field
            )));
        }
        if req.unit_interval && !(0.0..=1.0).contains(&val) {
            return Err(InstrumentError::Canonical(format!(
                "honesty fail-closed: `{}` must lie in [0, 1] (got {val})",
                req.field
            )));
        }
    }
    Ok(())
}

/// Evaluates the deterministic physics oracle for `spec` with fail-closed physical bounds.
pub fn evaluate_qinst_oracle(
    spec: &QinstCapsuleSpec,
    inputs: &BTreeMap<String, f64>,
) -> Result<BTreeMap<String, f64>, InstrumentError> {
    enforce_honesty_inputs(spec, inputs)?;
    match spec.kind {
        QinstCapsuleKind::EulerBernoulliBranchSway => {
            let e = inputs["youngs_modulus_pa"];
            let rho = inputs["mass_density_kg_m3"];
            let eta = inputs["damping_loss_factor"];
            let r = inputs["radius_m"];
            let l = inputs["length_m"];
            let force = inputs["lateral_force_n"];

            let inertia = (PI / 4.0) * r.powi(4);
            let ei = e * inertia;
            let delta = (force * l.powi(3)) / (3.0 * ei);
            let omega_0 = (CANTILEVER_BETA1_L_SQ / (l * l)) * (ei / (rho * PI * r * r)).sqrt();
            let phase_lag = eta.atan2(1.0);

            Ok(kv(&[
                ("second_moment_i_m4", inertia),
                ("flexural_rigidity_ei_n_m2", ei),
                ("tip_deflection_m", delta),
                ("fundamental_omega_rad_s", omega_0),
                ("phase_lag_rad", phase_lag),
            ]))
        }
        QinstCapsuleKind::KirchhoffRadiativeThermal => {
            let rho_mass = inputs["mass_density_kg_m3"];
            let thickness = inputs["thickness_m"];
            let c_p = inputs["thermal_capacity_j_kg_k"];
            let t_s = inputs["surface_temp_k"];
            let eps_lwir = inputs["thermal_emissivity_lwir"];
            let rho_opt = inputs["reflectance_rho"];
            let tau_opt = inputs["transmittance_tau"];
            let alpha_solar = inputs["solar_absorptance_alpha"];
            let e_inc = inputs["incident_irradiance_w_m2"];
            let t_sky = inputs["sky_temp_k"];

            let sum = rho_opt + tau_opt + alpha_solar;
            if (sum - 1.0).abs() > 1.0e-5 {
                return Err(InstrumentError::Canonical(format!(
                    "honesty fail-closed: rho + tau + alpha = {sum} != 1.0"
                )));
            }
            let p_abs = alpha_solar * e_inc;
            let p_em = eps_lwir * STEFAN_BOLTZMANN_SIGMA * (t_s.powi(4) - t_sky.powi(4));
            let net_flux = p_abs - p_em;
            let dt_dt = net_flux / (rho_mass * thickness * c_p);

            Ok(kv(&[
                ("absorbed_power_w_m2", p_abs),
                ("lwir_emission_w_m2", p_em),
                ("net_radiative_flux_w_m2", net_flux),
                ("temp_rate_k_s", dt_dt),
            ]))
        }
        QinstCapsuleKind::MoninObukhovConvectiveCooling => {
            let rho_mass = inputs["mass_density_kg_m3"];
            let thickness = inputs["thickness_m"];
            let c_p = inputs["thermal_capacity_j_kg_k"];
            let t_s = inputs["surface_temp_k"];
            let t_a = inputs["ambient_temp_k"];
            let u = inputs["wind_speed_m_s"];
            let h_0 = inputs["free_convection_h0"];
            let k_u = inputs["forced_convection_ku"];

            let h_c = h_0 + k_u * u.powf(0.8);
            let sensible_h = h_c * (t_s - t_a);
            let dt_dt = -sensible_h / (rho_mass * thickness * c_p);

            Ok(kv(&[
                ("convective_coeff_w_m2_k", h_c),
                ("sensible_heat_flux_w_m2", sensible_h),
                ("temp_rate_k_s", dt_dt),
            ]))
        }
    }
}

/// Verifies every deterministic `si:TestManifest` vector declared on `spec`.
pub fn verify_qinst_test_manifest(spec: &QinstCapsuleSpec) -> Result<usize, InstrumentError> {
    if spec.test_vectors.is_empty() {
        return Err(InstrumentError::Canonical(
            "qinst:SemanticInstrument requires at least one deterministic test vector".into(),
        ));
    }
    for vector in &spec.test_vectors {
        let actual = evaluate_qinst_oracle(spec, &vector.inputs)?;
        for (k, &expected) in &vector.expected_outputs {
            let Some(&got) = actual.get(k) else {
                return Err(InstrumentError::Canonical(format!(
                    "test vector `{}` missing output `{k}`",
                    vector.name
                )));
            };
            if !got.is_finite() || (got - expected).abs() > vector.tolerance {
                return Err(InstrumentError::Canonical(format!(
                    "test vector `{}` mismatch on `{k}`: expected {expected}, got {got}",
                    vector.name
                )));
            }
        }
    }
    Ok(spec.test_vectors.len())
}

/// Executes a specialist `qinst:` capsule end-to-end (governance + WESL/Prism + test manifest + oracle).
pub fn execute_qinst_capsule(
    spec: &QinstCapsuleSpec,
    inputs: &BTreeMap<String, f64>,
) -> Result<QinstExecutionReport, InstrumentError> {
    let validation = validate_qinst_capsule_wgsl(spec)?;
    let vectors_verified = verify_qinst_test_manifest(spec)?;
    let outputs = evaluate_qinst_oracle(spec, inputs)?;

    Ok(QinstExecutionReport {
        instrument_class: spec.instrument_class.clone(),
        instrument_uri: spec.instrument_uri.clone(),
        release_id: spec.release_id.clone(),
        si_entry_point: spec.entrypoint.si_entry_point.clone(),
        wesl_module_path: spec.entrypoint.wesl_module_path.clone(),
        wgsl_entry_point: spec.entrypoint.wgsl_entry_point.clone(),
        linked_source_hash: validation.linked_source_hash,
        prism_validated: validation.prism_validated,
        prism_status: validation.prism_status,
        odrl_policy_uri: spec.odrl_policy_uri.clone(),
        prov_was_attributed_to: spec.prov_was_attributed_to.clone(),
        vectors_verified,
        outputs,
    })
}

/// Runner dispatch helper parsing JSON input parameters and evaluating the matched `qinst:` entry point.
pub fn execute_qinst_entry_bytes(
    entry_point: &str,
    input_bytes: &[u8],
) -> Result<QinstExecutionReport, InstrumentError> {
    let spec = qinst_capsule_by_entry_point(entry_point).ok_or(InstrumentError::UnknownEntryPoint)?;
    let inputs: BTreeMap<String, f64> = serde_json::from_slice(input_bytes)
        .map_err(|e| InstrumentError::Canonical(format!("invalid qinst JSON input: {e}")))?;
    execute_qinst_capsule(&spec, &inputs)
}

fn kv(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
    pairs.iter().map(|&(k, v)| (k.into(), v)).collect()
}
