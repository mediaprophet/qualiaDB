//! Unit tests for `qinst:SemanticInstrument` manifest v1.0.0 upgrade, `wgsl_bridge`,
//! Prism WGSL validation, runner dispatch, and fail-closed `si:HonestyPolicy`.

use super::category::ContentCategory;
use super::errors::InstrumentError;
use super::execution::{preflight, run_entry, RunOutcome, RunRequest};
use super::manifest::{
    is_supported_format_version, InstrumentManifest, QinstSpecializationMetadata,
    COLLECTABLE_FORMAT_VERSION, LEGACY_COLLECTABLE_FORMAT_VERSION, PC_PAYDOWN_POLICY_URI,
    QINST_SEMANTIC_INSTRUMENT_CLASS,
};
use super::resolve::{DependencyLock, InstalledRelease, LocalRegistry};
use super::wgsl_bridge::{
    execute_qinst_capsule, qinst_capsule_by_entry_point, reference_qinst_capsules,
    validate_qinst_capsule_wgsl, verify_qinst_test_manifest, QinstExecutionReport,
    WeglInstrumentEntrypoint, QINST_EULER_BERNOULLI_ENTRY, QINST_KIRCHHOFF_THERMAL_ENTRY,
    QINST_MONIN_OBUKHOV_ENTRY,
};

fn base_manifest(format_version: &str) -> InstrumentManifest {
    InstrumentManifest {
        format_version: format_version.into(),
        instrument_id: "https://ns.civics.au/qualiadb/semantic-instruments/kirchhoff".into(),
        release_id: "https://ns.civics.au/qualiadb/semantic-instruments/kirchhoff/releases/1.0.0"
            .into(),
        version: "1.0.0".into(),
        name: "Kirchhoff Radiative-Thermal Balance".into(),
        purpose: "physics-capsule".into(),
        content_category: ContentCategory::Reference,
        prohibited_interpretation: "unverified-clinical-claim".into(),
        domain: "https://ns.civics.au/qualiadb/phenomena#KirchhoffRadiativeThermalBalance".into(),
        ontology_reference: "https://ns.civics.au/qualiadb/semantic-instruments#".into(),
        entry_point: QINST_KIRCHHOFF_THERMAL_ENTRY.into(),
        citation: "https://ns.civics.au/citations/kirchhoff-law".into(),
        honesty_notice:
            "Reference pack. Specialist physics instrument; fails closed on missing .m64/.emf inputs."
                .into(),
        incomplete_input: "refused".into(),
        result_kind: "physics-claim".into(),
        licence: PC_PAYDOWN_POLICY_URI.into(),
        authored_by: "https://ns.civics.au/agents/web-civics-thermodynamics-steward".into(),
        accessible_text: "Kirchhoff Radiative-Thermal Balance specialist instrument".into(),
        visual_media_type: "application/vnd.qualia.10d".into(),
        content_digest: String::new(),
        extra: Default::default(),
    }
}

#[test]
fn manifest_version_1_0_0_and_legacy_compat_with_qinst_metadata_roundtrip() {
    assert_eq!(COLLECTABLE_FORMAT_VERSION, "1.0.0");
    assert_eq!(LEGACY_COLLECTABLE_FORMAT_VERSION, "0.1.0-demo");
    assert!(is_supported_format_version(COLLECTABLE_FORMAT_VERSION));
    assert!(is_supported_format_version(LEGACY_COLLECTABLE_FORMAT_VERSION));

    let legacy = base_manifest(LEGACY_COLLECTABLE_FORMAT_VERSION);
    assert!(legacy.validate().is_ok());

    let meta = QinstSpecializationMetadata {
        specializes_si: true,
        instrument_class: QINST_SEMANTIC_INSTRUMENT_CLASS.into(),
        wgsl_entry_point: Some("kirchhoff_radiative_thermal_cs".into()),
        wesl_module_path: Some("qinst::radiative::kirchhoff_thermal_balance".into()),
        governs_trait_or_phenomenon: Some(
            "https://ns.civics.au/qualiadb/phenomena#KirchhoffRadiativeThermalBalance".into(),
        ),
        odrl_policy_uri: Some(PC_PAYDOWN_POLICY_URI.into()),
        prov_was_attributed_to: Some(
            "https://ns.civics.au/agents/web-civics-thermodynamics-steward".into(),
        ),
    };
    let manifest = base_manifest(COLLECTABLE_FORMAT_VERSION).with_qinst_metadata(&meta);
    assert!(manifest.validate().is_ok());

    let json = serde_json::to_string(&manifest).unwrap();
    let decoded: InstrumentManifest = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded.qinst_metadata(), meta);
    assert!(decoded.specializes_si());
    assert_eq!(decoded.odrl_policy_uri(), Some(PC_PAYDOWN_POLICY_URI));

    // Reject qinst manifest missing odrl_policy_uri or prov_was_attributed_to.
    let mut bad_meta = meta.clone();
    bad_meta.odrl_policy_uri = None;
    let bad_manifest = base_manifest(COLLECTABLE_FORMAT_VERSION).with_qinst_metadata(&bad_meta);
    assert_eq!(
        bad_manifest.validate(),
        Err(InstrumentError::MissingField("odrl_policy_uri"))
    );
}

#[test]
fn all_three_reference_qinst_capsules_validate_and_pass_deterministic_vectors() {
    let capsules = reference_qinst_capsules();
    assert_eq!(capsules.len(), 3);

    for spec in &capsules {
        let ep: &WeglInstrumentEntrypoint = &spec.entrypoint;
        assert!(!ep.wgsl_entry_point.is_empty());
        let summary = validate_qinst_capsule_wgsl(spec).expect("WESL/WGSL must validate");
        assert!(!summary.linked_source_hash.is_empty());
        #[cfg(feature = "gpu-runtime")]
        {
            assert!(summary.prism_validated);
            assert!(summary
                .entry_points
                .iter()
                .any(|name| name == &spec.entrypoint.wgsl_entry_point));
        }

        let passed = verify_qinst_test_manifest(spec).expect("all deterministic vectors must pass");
        assert_eq!(passed, spec.test_vectors.len());
        assert!(passed >= 2);

        let report = execute_qinst_capsule(spec, &spec.test_vectors[0].inputs)
            .expect("capsule execution must succeed");
        assert_eq!(report.odrl_policy_uri, PC_PAYDOWN_POLICY_URI);
        assert!(!report.prov_was_attributed_to.is_empty());
        assert_eq!(report.vectors_verified, spec.test_vectors.len());
    }
}

#[test]
fn honesty_policy_fails_closed_on_missing_or_invalid_m64_emf_inputs() {
    // Missing .m64 input on Euler-Bernoulli.
    let eb = qinst_capsule_by_entry_point(QINST_EULER_BERNOULLI_ENTRY).unwrap();
    let mut missing_m64 = eb.test_vectors[0].inputs.clone();
    missing_m64.remove("youngs_modulus_pa");
    assert_eq!(
        execute_qinst_capsule(&eb, &missing_m64),
        Err(InstrumentError::MissingInput)
    );

    // Missing .emf input and energy conservation violation on Kirchhoff.
    let kr = qinst_capsule_by_entry_point(QINST_KIRCHHOFF_THERMAL_ENTRY).unwrap();
    let mut missing_emf = kr.test_vectors[0].inputs.clone();
    missing_emf.remove("solar_absorptance_alpha");
    assert_eq!(
        execute_qinst_capsule(&kr, &missing_emf),
        Err(InstrumentError::MissingInput)
    );
    let mut unconserved = kr.test_vectors[0].inputs.clone();
    unconserved.insert("reflectance_rho".into(), 0.70);
    unconserved.insert("transmittance_tau".into(), 0.10);
    unconserved.insert("solar_absorptance_alpha".into(), 0.50);
    assert!(matches!(
        execute_qinst_capsule(&kr, &unconserved),
        Err(InstrumentError::Canonical(_))
    ));

    // Negative wind speed and NaN on Monin-Obukhov.
    let mo = qinst_capsule_by_entry_point(QINST_MONIN_OBUKHOV_ENTRY).unwrap();
    let mut neg_wind = mo.test_vectors[0].inputs.clone();
    neg_wind.insert("wind_speed_m_s".into(), -3.0);
    assert!(matches!(
        execute_qinst_capsule(&mo, &neg_wind),
        Err(InstrumentError::Canonical(_))
    ));
    let mut nan_wind = mo.test_vectors[0].inputs.clone();
    nan_wind.insert("wind_speed_m_s".into(), f64::NAN);
    assert!(matches!(
        execute_qinst_capsule(&mo, &nan_wind),
        Err(InstrumentError::Canonical(_))
    ));

    // Missing ODRL policy / prov attribution fails closed.
    let mut no_policy = eb.clone();
    no_policy.odrl_policy_uri.clear();
    assert_eq!(
        validate_qinst_capsule_wgsl(&no_policy),
        Err(InstrumentError::MissingField("odrl_policy_uri"))
    );
    let mut no_attr = eb.clone();
    no_attr.prov_was_attributed_to.clear();
    assert_eq!(
        validate_qinst_capsule_wgsl(&no_attr),
        Err(InstrumentError::MissingField("prov_was_attributed_to"))
    );
}

#[test]
fn runner_dispatches_qinst_wgsl_entries_and_refuses_incomplete_inputs() {
    let spec = qinst_capsule_by_entry_point(QINST_KIRCHHOFF_THERMAL_ENTRY).unwrap();
    let release = spec.release_id.clone();

    let mut registry = LocalRegistry::new();
    registry
        .install(InstalledRelease {
            release_id: release.clone(),
            content_digest:
                "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc".into(),
            lock: DependencyLock {
                release_id: release.clone(),
                entries: Vec::new(),
            },
            closed: true,
        })
        .unwrap();

    let black_input = serde_json::to_vec(&spec.test_vectors[0].inputs).unwrap();
    let req = RunRequest {
        release_id: &release,
        entry_point: QINST_KIRCHHOFF_THERMAL_ENTRY,
        input: &black_input,
        now: 100,
        cancelled: false,
        max_input_bytes: 4096,
        max_steps: 16,
        parent_receipt: None,
    };
    let installed = preflight(&registry, &req).unwrap();
    match run_entry(&registry, installed, &req) {
        RunOutcome::Completed { receipt } => {
            assert_eq!(receipt.entry_point, QINST_KIRCHHOFF_THERMAL_ENTRY);
            assert_eq!(receipt.outcome, "completed");
            assert!(receipt.output_commitment.starts_with("sha256:"));
        }
        _ => panic!("expected Completed for valid Kirchhoff black panel input"),
    }

    // Also verify black vs white heating ratio via direct report.
    let black_report: QinstExecutionReport =
        execute_qinst_capsule(&spec, &spec.test_vectors[0].inputs).unwrap();
    let white_report: QinstExecutionReport =
        execute_qinst_capsule(&spec, &spec.test_vectors[1].inputs).unwrap();
    assert!(black_report.outputs["temp_rate_k_s"] > white_report.outputs["temp_rate_k_s"] * 8.0);

    // Missing required .emf input through runner must be Refused fail-closed.
    let mut bad_inputs = spec.test_vectors[0].inputs.clone();
    bad_inputs.remove("reflectance_rho");
    let bad_bytes = serde_json::to_vec(&bad_inputs).unwrap();
    let bad_req = RunRequest {
        release_id: &release,
        entry_point: QINST_KIRCHHOFF_THERMAL_ENTRY,
        input: &bad_bytes,
        now: 100,
        cancelled: false,
        max_input_bytes: 4096,
        max_steps: 16,
        parent_receipt: None,
    };
    match run_entry(&registry, installed, &bad_req) {
        RunOutcome::Refused { error } => assert_eq!(error, InstrumentError::MissingInput),
        _ => panic!("expected Refused on missing .emf input"),
    }
}
