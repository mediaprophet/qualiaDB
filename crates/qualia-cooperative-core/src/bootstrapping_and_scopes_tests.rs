use super::*;
use crate::contribution_lifecycle::{
    LifecycleObligation, ObligationStatus, SettlementAllocation, TransitionDecision,
};

#[test]
fn work_scope_defaults_to_defined_project_and_supports_civics_homelessness_inquiry() {
    let default_scope: WorkScopeKind = serde_json::from_str(r#"{"scope_kind":"defined_project"}"#)
        .expect("defined_project deserializes");
    assert_eq!(default_scope, WorkScopeKind::DefinedProject);
    assert_eq!(WorkScopeKind::default(), WorkScopeKind::DefinedProject);

    let inquiry = WorkScopeKind::TopicOrServicePatternInquiry {
        target_statute_or_service_uri: Some("urn:civics:au:housing-support-pattern".into()),
        contested_institutional_claims: vec![
            "Agency asserts zero waitlist overflow".into(),
            "Lived-experience audit shows 14-month delay".into(),
        ],
        poet_wellfair_evidence_refs: vec![
            "urn:poet:cml:housing-brief-01".into(),
            "urn:wellfair:six-vector:inquiry-09".into(),
        ],
    };
    assert!(inquiry.is_civics_inquiry());

    let mut quins = [NQuin::default(); 6];
    let n = inquiry.compile_to_quins("scope-homelessness-1", &mut quins);
    assert_eq!(n, 4);
    assert_ne!(quins[0].parity, 0);
}

#[test]
fn dual_licensing_regimes_enforce_natural_person_exemptions_roi_caps_and_fairness_review() {
    let regime_a = LicensingRegimeProfile::SelfExtinguishingCommonsProfile {
        roi_multiplier_bps: 25_000, // 2.5x
        transitioned_to_commons: false,
    };
    assert!(regime_a.validate().is_ok());
    assert!(!regime_a.allows_ongoing_commercial_fees());
    assert_eq!(regime_a.natural_person_fee_cents(99_900), 0);
    assert_eq!(
        regime_a.legal_person_obligation_cap_cents(100_000).unwrap(),
        250_000
    );

    // 10.5x exceeds 10x cap -> fails closed.
    let over_cap = LicensingRegimeProfile::SelfExtinguishingCommonsProfile {
        roi_multiplier_bps: 105_000,
        transitioned_to_commons: false,
    };
    assert!(over_cap.validate().is_err());

    // Regime B disallowed unless fairness_rights_review_passed == true.
    let unreviewed_b = LicensingRegimeProfile::OngoingCommercialRoyaltyProfile {
        fairness_rights_review_passed: false,
        royalty_rate_bps: 500,
        natural_person_humanitarian_exempt: true,
    };
    assert!(unreviewed_b.validate().is_err());
    assert!(!unreviewed_b.allows_ongoing_commercial_fees());

    let reviewed_b = LicensingRegimeProfile::OngoingCommercialRoyaltyProfile {
        fairness_rights_review_passed: true,
        royalty_rate_bps: 500,
        natural_person_humanitarian_exempt: true,
    };
    assert!(reviewed_b.validate().is_ok());
    assert!(reviewed_b.allows_ongoing_commercial_fees());
}

#[test]
fn my_agents_supply_record_preserves_principal_authorship_and_includes_unemployed_rd_in_cost_base() {
    let shipped = ContractedAgentSupplyRecord {
        id: "sup-1".into(),
        project_id: "proj-synth-1".into(),
        principal_natural_person_did: "did:qi:timothy".into(),
        agent_software_id: "agent:software:codex".into(),
        supply_provider_entity_id: "entity:colab-ultra".into(),
        token_or_subscription_expense_cents: 12_000,
        energy_millijoules: 4_500_000,
        compute_seconds: 900,
        qar_construct_lineage_digests: vec!["qar:sha256:release-v1".into()],
        employed_in_release: true,
        recorded_at_unix: 1_700_000_100,
    };
    let exploratory_unemployed = ContractedAgentSupplyRecord {
        id: "sup-2".into(),
        project_id: "proj-synth-1".into(),
        principal_natural_person_did: "did:qi:timothy".into(),
        agent_software_id: "agent:software:grok".into(),
        supply_provider_entity_id: "entity:llm-api-vendor".into(),
        token_or_subscription_expense_cents: 8_500,
        energy_millijoules: 2_100_000,
        compute_seconds: 420,
        qar_construct_lineage_digests: vec!["qar:sha256:dead-end-experiment".into()],
        employed_in_release: false,
        recorded_at_unix: 1_700_000_200,
    };

    assert!(shipped.validate().is_ok());
    assert!(exploratory_unemployed.validate().is_ok());
    assert_eq!(shipped.sole_moral_rights_principal_did(), "did:qi:timothy");

    let cost_base = accumulate_agent_supply_cost_base_cents(&[shipped.clone(), exploratory_unemployed]);
    assert_eq!(cost_base, 20_500);

    let mut quins = [NQuin::default(); 12];
    let written = shipped.compile_to_quins(&mut quins);
    assert_eq!(written, 9);
}

#[test]
fn foundational_tranche_enforces_single_counting_bankers_rounding_and_pool_funded_not_paid() {
    let mut tranche = FoundationalBootstrappingTranche {
        tranche_id: "tranche-webizen-foundational-2010-2026".into(),
        title: "Decades of WebCivics, QualiaDB, Etalon, Aether, Synth & WellFair".into(),
        predecessor_repositories: vec![
            "WebCivics".into(),
            "qualiaDB".into(),
            "etalon".into(),
            "Aether".into(),
        ],
        valued_historical_effort_cents: 90_000_00,
        valued_equipment_and_subscription_cents: 10_000_00,
        beneficiary_shares_bps: vec![
            ("did:qi:timothy".into(), 7_500),
            ("did:qi:collab-1".into(), 2_500),
        ],
        settled_by_legal_persons_cents: 0,
        disbursed_to_beneficiaries_cents: 0,
    };

    assert_eq!(tranche.total_obligation_cents(), 10_000_000);
    assert!(tranche.validate_shares().is_ok());
    let payouts = tranche.allocate_beneficiary_payouts_cents(10_000_000).unwrap();
    assert_eq!(payouts[0], ("did:qi:timothy".to_string(), 7_500_000));
    assert_eq!(payouts[1], ("did:qi:collab-1".to_string(), 2_500_000));

    // $0 charge for NaturalPerson humanitarian/personal users.
    assert_eq!(
        tranche.quote_licensee_charge_cents(
            TrancheLicenseeKind::NaturalPersonPersonalOrHumanitarian,
            50_000
        ),
        0
    );
    assert!(tranche
        .record_legal_person_settlement(
            TrancheLicenseeKind::NaturalPersonPersonalOrHumanitarian,
            1_000
        )
        .is_err());

    // Single counting across two dependent projects referencing the same tranche.
    let single = single_counted_obligation_cents(&[tranche.clone(), tranche.clone()]);
    assert_eq!(single, 10_000_000);

    // LegalPerson funds 100% of the pool, yet disbursed == 0 -> NOT ready (`Pool Funded != Contributor Paid`).
    let paid_in = tranche
        .record_legal_person_settlement(TrancheLicenseeKind::LegalPersonCommercial, 10_000_000)
        .unwrap();
    assert_eq!(paid_in, 10_000_000);
    assert!(!tranche.is_ready_for_commons_transition());

    // Partial disbursement -> still NOT ready.
    tranche.record_beneficiary_disbursement(7_500_000).unwrap();
    assert!(!tranche.is_ready_for_commons_transition());

    // Full disbursement -> ready for Stage 9 transition!
    tranche.record_beneficiary_disbursement(2_500_000).unwrap();
    assert!(tranche.is_ready_for_commons_transition());

    let td = TransitionDecision {
        id: "td-foundational-1".into(),
        project_id: "proj-webizen".into(),
        target_licence_uri: "https://ns.webcivics.net/permissive-commons/Discharged".into(),
        authorised_steward_did: "did:qi:timothy".into(),
        steward_is_human: true,
        pool_funded_cents: 10_000_000,
        total_obligation_cents: 10_000_000,
        settled_contributor_cents: 10_000_000,
        unresolved_material_challenges: 0,
        dependencies_compatible: true,
        decided_at_unix: 1_700_500_000,
    };
    let ob = LifecycleObligation {
        id: "ob-1".into(),
        project_id: "proj-webizen".into(),
        beneficiary_did: "did:qi:timothy".into(),
        agreement_id: None,
        acceptance_id: None,
        valuation_id: None,
        principal_cents: 1_000,
        settled_cents: 1_000,
        outstanding_cents: 0,
        status: ObligationStatus::Satisfied,
        waiver_terms: None,
        waived_by_did: None,
        created_at_unix: 1_700_000_000,
    };
    let alloc = SettlementAllocation {
        id: "alloc-1".into(),
        project_id: "proj-webizen".into(),
        obligation_id: "ob-1".into(),
        beneficiary_did: "did:qi:timothy".into(),
        allocated_cents: 1_000,
        currency: "AUD".into(),
        source_pool_id: "pool-1".into(),
        beneficiary_receipt_hash: Some(0x1234),
        settled_at_unix: 1_700_100_000,
    };
    let res = td.evaluate_with_regime_and_tranches(
        &[ob],
        &[alloc],
        &LicensingRegimeProfile::default(),
        &[tranche],
    );
    assert!(res.is_ready());
}
