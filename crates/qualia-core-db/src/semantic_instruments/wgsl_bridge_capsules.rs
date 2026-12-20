//! Reference `qinst:SemanticInstrument` capsule specifications for `wgsl_bridge`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use super::manifest::{
    COLLECTABLE_FORMAT_VERSION, PC_PAYDOWN_POLICY_URI, QINST_SEMANTIC_INSTRUMENT_CLASS,
};
use super::wgsl_bridge::{
    DeterministicVector, HonestyInputDomain, HonestyInputRequirement, QinstCapsuleKind,
    QinstCapsuleSpec, WgslInstrumentEntrypoint, QINST_EULER_BERNOULLI_ENTRY,
    QINST_KIRCHHOFF_THERMAL_ENTRY, QINST_MONIN_OBUKHOV_ENTRY, STEFAN_BOLTZMANN_SIGMA,
};
use super::wgsl_bridge_shaders::{
    EULER_BERNOULLI_WESL, KIRCHHOFF_THERMAL_WESL, MONIN_OBUKHOV_WESL,
};

/// Returns the three canonical specialist `qinst:SemanticInstrument` reference capsules.
pub fn reference_qinst_capsules() -> Vec<QinstCapsuleSpec> {
    vec![
        euler_bernoulli_spec(),
        kirchhoff_thermal_spec(),
        monin_obukhov_spec(),
    ]
}

fn req(
    field: &str,
    domain: HonestyInputDomain,
    strictly_positive: bool,
    unit_interval: bool,
) -> HonestyInputRequirement {
    HonestyInputRequirement {
        field: field.into(),
        domain,
        strictly_positive,
        unit_interval,
    }
}

fn kv(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
    pairs.iter().map(|&(k, v)| (k.into(), v)).collect()
}

fn euler_bernoulli_spec() -> QinstCapsuleSpec {
    let (e, rho, eta, l, f): (f64, f64, f64, f64, f64) = (9.0e9, 720.0, 0.08, 1.5, 12.0);
    let (r1, r2) = (0.01_f64, 0.02_f64);
    let ei1 = e * (PI / 4.0) * r1.powi(4);
    let d1 = (f * l.powi(3)) / (3.0 * ei1);
    let uri = "https://ns.civics.au/qualiadb/semantic-instruments/euler-bernoulli-branch-sway";
    QinstCapsuleSpec {
        kind: QinstCapsuleKind::EulerBernoulliBranchSway,
        instrument_class: QINST_SEMANTIC_INSTRUMENT_CLASS.into(),
        instrument_uri: uri.into(),
        release_id: format!("{uri}/releases/1.0.0"),
        format_version: COLLECTABLE_FORMAT_VERSION.into(),
        entrypoint: WgslInstrumentEntrypoint {
            si_entry_point: QINST_EULER_BERNOULLI_ENTRY.into(),
            wesl_module_path: "qinst::mechanics::euler_bernoulli_branch_sway".into(),
            wgsl_entry_point: "euler_bernoulli_branch_sway_cs".into(),
            trait_or_phenomenon_uri:
                "https://ns.civics.au/qualiadb/phenomena#EulerBernoulliBranchCohortSway".into(),
        },
        odrl_policy_uri: PC_PAYDOWN_POLICY_URI.into(),
        prov_was_attributed_to: "https://ns.civics.au/agents/web-civics-biomechanics-steward"
            .into(),
        honesty_fail_closed: true,
        input_requirements: vec![
            req("youngs_modulus_pa", HonestyInputDomain::M64, true, false),
            req("mass_density_kg_m3", HonestyInputDomain::M64, true, false),
            req("damping_loss_factor", HonestyInputDomain::M64, false, false),
            req("radius_m", HonestyInputDomain::M64, true, false),
            req("length_m", HonestyInputDomain::M64, true, false),
            req("lateral_force_n", HonestyInputDomain::M64, false, false),
        ],
        wesl_source: EULER_BERNOULLI_WESL.into(),
        test_vectors: vec![
            DeterministicVector {
                name: "branch_r_10mm".into(),
                inputs: kv(&[
                    ("youngs_modulus_pa", e),
                    ("mass_density_kg_m3", rho),
                    ("damping_loss_factor", eta),
                    ("radius_m", r1),
                    ("length_m", l),
                    ("lateral_force_n", f),
                ]),
                expected_outputs: kv(&[("flexural_rigidity_ei_n_m2", ei1), ("tip_deflection_m", d1)]),
                tolerance: 1.0e-9,
            },
            DeterministicVector {
                name: "branch_r_20mm_16x_rigidity".into(),
                inputs: kv(&[
                    ("youngs_modulus_pa", e),
                    ("mass_density_kg_m3", rho),
                    ("damping_loss_factor", eta),
                    ("radius_m", r2),
                    ("length_m", l),
                    ("lateral_force_n", f),
                ]),
                expected_outputs: kv(&[
                    ("flexural_rigidity_ei_n_m2", ei1 * 16.0),
                    ("tip_deflection_m", d1 / 16.0),
                ]),
                tolerance: 1.0e-9,
            },
        ],
    }
}

fn kirchhoff_thermal_spec() -> QinstCapsuleSpec {
    let (rho_m, thick, cp, ts, tsky, e_inc): (f64, f64, f64, f64, f64, f64) =
        (7850.0, 0.001, 490.0, 300.0, 285.0, 1000.0);
    let cap = rho_m * thick * cp;
    let dt4 = ts.powi(4) - tsky.powi(4);
    let dt_black = (950.0 - 0.95 * STEFAN_BOLTZMANN_SIGMA * dt4) / cap;
    let dt_white = (180.0 - 0.93 * STEFAN_BOLTZMANN_SIGMA * dt4) / cap;
    let uri = "https://ns.civics.au/qualiadb/semantic-instruments/kirchhoff-radiative-thermal";
    QinstCapsuleSpec {
        kind: QinstCapsuleKind::KirchhoffRadiativeThermal,
        instrument_class: QINST_SEMANTIC_INSTRUMENT_CLASS.into(),
        instrument_uri: uri.into(),
        release_id: format!("{uri}/releases/1.0.0"),
        format_version: COLLECTABLE_FORMAT_VERSION.into(),
        entrypoint: WgslInstrumentEntrypoint {
            si_entry_point: QINST_KIRCHHOFF_THERMAL_ENTRY.into(),
            wesl_module_path: "qinst::radiative::kirchhoff_thermal_balance".into(),
            wgsl_entry_point: "kirchhoff_radiative_thermal_cs".into(),
            trait_or_phenomenon_uri:
                "https://ns.civics.au/qualiadb/phenomena#KirchhoffRadiativeThermalBalance".into(),
        },
        odrl_policy_uri: PC_PAYDOWN_POLICY_URI.into(),
        prov_was_attributed_to: "https://ns.civics.au/agents/web-civics-thermodynamics-steward"
            .into(),
        honesty_fail_closed: true,
        input_requirements: vec![
            req("mass_density_kg_m3", HonestyInputDomain::M64, true, false),
            req("thickness_m", HonestyInputDomain::M64, true, false),
            req("thermal_capacity_j_kg_k", HonestyInputDomain::M64, true, false),
            req("surface_temp_k", HonestyInputDomain::M64, true, false),
            req("thermal_emissivity_lwir", HonestyInputDomain::M64, false, true),
            req("reflectance_rho", HonestyInputDomain::Emf, false, true),
            req("transmittance_tau", HonestyInputDomain::Emf, false, true),
            req("solar_absorptance_alpha", HonestyInputDomain::Emf, false, true),
            req("incident_irradiance_w_m2", HonestyInputDomain::Emf, false, false),
            req("sky_temp_k", HonestyInputDomain::Emf, true, false),
        ],
        wesl_source: KIRCHHOFF_THERMAL_WESL.into(),
        test_vectors: vec![
            DeterministicVector {
                name: "carbon_black_1000w_m2".into(),
                inputs: kv(&[
                    ("mass_density_kg_m3", rho_m),
                    ("thickness_m", thick),
                    ("thermal_capacity_j_kg_k", cp),
                    ("surface_temp_k", ts),
                    ("thermal_emissivity_lwir", 0.95),
                    ("reflectance_rho", 0.05),
                    ("transmittance_tau", 0.0),
                    ("solar_absorptance_alpha", 0.95),
                    ("incident_irradiance_w_m2", e_inc),
                    ("sky_temp_k", tsky),
                ]),
                expected_outputs: kv(&[("absorbed_power_w_m2", 950.0), ("temp_rate_k_s", dt_black)]),
                tolerance: 1.0e-9,
            },
            DeterministicVector {
                name: "titanium_white_1000w_m2".into(),
                inputs: kv(&[
                    ("mass_density_kg_m3", rho_m),
                    ("thickness_m", thick),
                    ("thermal_capacity_j_kg_k", cp),
                    ("surface_temp_k", ts),
                    ("thermal_emissivity_lwir", 0.93),
                    ("reflectance_rho", 0.82),
                    ("transmittance_tau", 0.0),
                    ("solar_absorptance_alpha", 0.18),
                    ("incident_irradiance_w_m2", e_inc),
                    ("sky_temp_k", tsky),
                ]),
                expected_outputs: kv(&[("absorbed_power_w_m2", 180.0), ("temp_rate_k_s", dt_white)]),
                tolerance: 1.0e-9,
            },
        ],
    }
}

fn monin_obukhov_spec() -> QinstCapsuleSpec {
    let (rho_m, thick, cp, ts, ta, h0, ku): (f64, f64, f64, f64, f64, f64, f64) =
        (7850.0, 0.001, 490.0, 335.0, 298.15, 5.7, 3.8);
    let cap = rho_m * thick * cp;
    let hc_calm = h0;
    let hc_breeze = h0 + ku * 7.0_f64.powf(0.8);
    let uri = "https://ns.civics.au/qualiadb/semantic-instruments/monin-obukhov-convective-cooling";
    QinstCapsuleSpec {
        kind: QinstCapsuleKind::MoninObukhovConvectiveCooling,
        instrument_class: QINST_SEMANTIC_INSTRUMENT_CLASS.into(),
        instrument_uri: uri.into(),
        release_id: format!("{uri}/releases/1.0.0"),
        format_version: COLLECTABLE_FORMAT_VERSION.into(),
        entrypoint: WgslInstrumentEntrypoint {
            si_entry_point: QINST_MONIN_OBUKHOV_ENTRY.into(),
            wesl_module_path: "qinst::atmosphere::monin_obukhov_convection".into(),
            wgsl_entry_point: "monin_obukhov_convective_cooling_cs".into(),
            trait_or_phenomenon_uri:
                "https://ns.civics.au/qualiadb/phenomena#MoninObukhovForcedConvectiveCooling"
                    .into(),
        },
        odrl_policy_uri: PC_PAYDOWN_POLICY_URI.into(),
        prov_was_attributed_to:
            "https://ns.civics.au/agents/web-civics-atmospheric-physics-steward".into(),
        honesty_fail_closed: true,
        input_requirements: vec![
            req("mass_density_kg_m3", HonestyInputDomain::M64, true, false),
            req("thickness_m", HonestyInputDomain::M64, true, false),
            req("thermal_capacity_j_kg_k", HonestyInputDomain::M64, true, false),
            req("surface_temp_k", HonestyInputDomain::M64, true, false),
            req("ambient_temp_k", HonestyInputDomain::Emf, true, false),
            req("wind_speed_m_s", HonestyInputDomain::Emf, false, false),
            req("free_convection_h0", HonestyInputDomain::Emf, true, false),
            req("forced_convection_ku", HonestyInputDomain::Emf, false, false),
        ],
        wesl_source: MONIN_OBUKHOV_WESL.into(),
        test_vectors: vec![
            DeterministicVector {
                name: "calm_air_0_m_s".into(),
                inputs: kv(&[
                    ("mass_density_kg_m3", rho_m),
                    ("thickness_m", thick),
                    ("thermal_capacity_j_kg_k", cp),
                    ("surface_temp_k", ts),
                    ("ambient_temp_k", ta),
                    ("wind_speed_m_s", 0.0),
                    ("free_convection_h0", h0),
                    ("forced_convection_ku", ku),
                ]),
                expected_outputs: kv(&[
                    ("convective_coeff_w_m2_k", hc_calm),
                    ("temp_rate_k_s", -(hc_calm * (ts - ta)) / cap),
                ]),
                tolerance: 1.0e-9,
            },
            DeterministicVector {
                name: "breeze_7_m_s".into(),
                inputs: kv(&[
                    ("mass_density_kg_m3", rho_m),
                    ("thickness_m", thick),
                    ("thermal_capacity_j_kg_k", cp),
                    ("surface_temp_k", ts),
                    ("ambient_temp_k", ta),
                    ("wind_speed_m_s", 7.0),
                    ("free_convection_h0", h0),
                    ("forced_convection_ku", ku),
                ]),
                expected_outputs: kv(&[
                    ("convective_coeff_w_m2_k", hc_breeze),
                    ("temp_rate_k_s", -(hc_breeze * (ts - ta)) / cap),
                ]),
                tolerance: 1.0e-9,
            },
        ],
    }
}
