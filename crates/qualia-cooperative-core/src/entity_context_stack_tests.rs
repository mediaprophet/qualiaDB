use super::*;
use crate::agency_delegation::{AccessRequest, AgencyDelegation, ConsentState};
use crate::agency_domain::{agency_domain_taxonomy, ids as dom};
use crate::taxonomy::Sphere;
use crate::trigger::TriggerContext;

fn base_delegation(domain: &str) -> AgencyDelegation {
    let mut d = AgencyDelegation::new("did:qi:alice", domain, "urn:un:hr:udhr", 100);
    d.consent = ConsentState::Granted;
    d.agent_dids.push("did:qi:agent:synth-helper".into());
    d
}

fn read_req(domain: &str) -> AccessRequest {
    AccessRequest {
        domain: domain.into(),
        data_class: "educational_work".into(),
        action: "read".into(),
        sphere: Sphere::Personhood,
        jurisdiction: None,
        provenance: None,
    }
}

#[test]
fn business_context_propagates_corporate_commons_recovery_through_software_and_employee_sessions() {
    let tax = agency_domain_taxonomy();
    let mut d = base_delegation(dom::AI_PROXY);
    d.additional_principals.push(PrincipalBinding::new(
        "did:qi:acme-pty-ltd",
        PrincipalRoleKind::RepresentedLegalPerson,
    ));
    d.entity_contexts
        .push(EntityContextBinding::business("entity:acme-business", 150));

    let op_ctx = ComposedOperationContext {
        actor_is_software_agent: true,
        acting_as_employee_session: true,
        attempts_commercial_profiling: false,
        attempts_remedy_stripping: false,
        duty_assertions: Vec::new(),
    };

    let decision = evaluate_composed_entity_delegation(
        &d,
        &tax,
        &read_req(dom::AI_PROXY),
        &TriggerContext::at(200),
        &op_ctx,
    );
    assert!(decision.is_permitted());
    assert!(decision.corporate_commons_recovery_required);
    assert_eq!(decision.acting_principals.len(), 2);
}

#[test]
fn school_household_sanctuary_and_jurisdiction_block_remedy_stripping_and_commercial_profiling() {
    let tax = agency_domain_taxonomy();
    let mut d = base_delegation(dom::EDUCATION_TRAINING);
    d.additional_principals.push(PrincipalBinding::new(
        "did:qi:student-maya",
        PrincipalRoleKind::SupportedWardPrincipal,
    ));
    d.additional_principals.push(PrincipalBinding::new(
        "did:qi:teacher-sam",
        PrincipalRoleKind::InstructingFiduciary,
    ));
    d.entity_contexts
        .push(EntityContextBinding::school("entity:melbourne-high", 200));
    d.entity_contexts.push(EntityContextBinding::household_sanctuary(
        "entity:maya-home",
        210,
    ));
    d.entity_contexts.push(EntityContextBinding::jurisdiction(
        "jur:AU-VIC",
        220,
        true,
    ));

    // Normal educational read with zero profiling/remedy-stripping succeeds cleanly.
    let safe_op = ComposedOperationContext::default();
    let safe_res = evaluate_composed_entity_delegation(
        &d,
        &tax,
        &read_req(dom::EDUCATION_TRAINING),
        &TriggerContext::at(200),
        &safe_op,
    );
    assert!(safe_res.is_permitted());
    assert!(safe_res.commercial_profiling_forbidden);
    assert!(safe_res.non_derogable_human_rights_floor_active);
    assert_eq!(safe_res.effective_jurisdictions, vec!["jur:AU-VIC"]);

    // Commercial profiling attempt is blocked even if a higher-weight Business context is added!
    d.entity_contexts.push(EntityContextBinding {
        entity_id: "entity:adtech-vendor".into(),
        kind: EntityContextKind::Business,
        attached_instrument_ids: vec!["permit:commercial_profiling".into()],
        binding_weight: 250,
        requires_corporate_commons_recovery: true,
        forbids_commercial_profiling: false,
        non_derogable_human_rights_floor: false,
    });
    let profiling_op = ComposedOperationContext {
        attempts_commercial_profiling: true,
        ..Default::default()
    };
    let prof_res = evaluate_composed_entity_delegation(
        &d,
        &tax,
        &read_req(dom::EDUCATION_TRAINING),
        &TriggerContext::at(200),
        &profiling_op,
    );
    assert_eq!(prof_res.outcome, ComposedAccessOutcome::Denied);
    assert!(!prof_res.is_permitted());

    // RemedyStripping attempt is blocked by the non-derogable human-rights floor.
    let remedy_strip_op = ComposedOperationContext {
        attempts_remedy_stripping: true,
        ..Default::default()
    };
    let strip_res = evaluate_composed_entity_delegation(
        &d,
        &tax,
        &read_req(dom::EDUCATION_TRAINING),
        &TriggerContext::at(200),
        &remedy_strip_op,
    );
    assert_eq!(strip_res.outcome, ComposedAccessOutcome::Denied);
    assert!(strip_res.remedy_stripping_blocked);
}

#[test]
fn equal_binding_weight_incompatible_duties_emit_paraconsistent_conflict_hold_0x30() {
    let tax = agency_domain_taxonomy();
    let mut d = base_delegation(dom::PERSONAL_WELFARE);
    d.entity_contexts.push(EntityContextBinding {
        entity_id: "entity:clinic-a".into(),
        kind: EntityContextKind::ClinicalOrWelfareService,
        attached_instrument_ids: vec!["obligate:share_care_summary".into()],
        binding_weight: 180,
        requires_corporate_commons_recovery: false,
        forbids_commercial_profiling: true,
        non_derogable_human_rights_floor: true,
    });
    d.entity_contexts.push(EntityContextBinding {
        entity_id: "entity:sanctuary-home".into(),
        kind: EntityContextKind::HouseholdSanctuary,
        attached_instrument_ids: vec!["forbid:share_care_summary".into()],
        binding_weight: 180,
        requires_corporate_commons_recovery: false,
        forbids_commercial_profiling: true,
        non_derogable_human_rights_floor: true,
    });

    let decision = evaluate_composed_entity_delegation(
        &d,
        &tax,
        &read_req(dom::PERSONAL_WELFARE),
        &TriggerContext::at(200),
        &ComposedOperationContext::default(),
    );
    assert_eq!(
        decision.outcome,
        ComposedAccessOutcome::HeldParaconsistentConflict
    );
    assert!(!decision.is_permitted());
    let hold = decision
        .paraconsistent_hold
        .expect("equal-weight conflict must emit ParaconsistentConflictHold");
    assert_eq!(hold.opcode, OP_CONTRADICTION);
    assert_eq!(hold.opcode, 0x30);
    assert!(hold.requires_human_review);
    assert_eq!(
        hold.conflicting_entities,
        vec!["entity:clinic-a", "entity:sanctuary-home"]
    );

    // Zero-heap Quin compilation emits OP_CONTRADICTION (0x30) + requiresHumanReview.
    let mut quins = [NQuin::default(); 8];
    let n = hold.compile_to_quins(&d.id, &mut quins);
    assert_eq!(n, 3);
    assert_eq!((quins[0].predicate & 0xFF) as u8, 0x30);
}

#[test]
fn higher_binding_weight_resolves_non_floor_conflict_via_defeasible_override() {
    let tax = agency_domain_taxonomy();
    let mut d = base_delegation(dom::COMMUNICATION);
    d.entity_contexts.push(EntityContextBinding {
        entity_id: "entity:coop-guild".into(),
        kind: EntityContextKind::Cooperative,
        attached_instrument_ids: vec!["forbid:auto_archive".into()],
        binding_weight: 210,
        requires_corporate_commons_recovery: false,
        forbids_commercial_profiling: true,
        non_derogable_human_rights_floor: false,
    });
    d.entity_contexts.push(EntityContextBinding {
        entity_id: "entity:custom-workspace".into(),
        kind: EntityContextKind::CustomEntity,
        attached_instrument_ids: vec!["permit:auto_archive".into()],
        binding_weight: 120,
        requires_corporate_commons_recovery: false,
        forbids_commercial_profiling: false,
        non_derogable_human_rights_floor: false,
    });

    let decision = evaluate_composed_entity_delegation(
        &d,
        &tax,
        &read_req(dom::COMMUNICATION),
        &TriggerContext::at(200),
        &ComposedOperationContext::default(),
    );
    assert!(decision.is_permitted());
    assert!(decision.paraconsistent_hold.is_none());
    assert!(decision
        .applied_reasons
        .iter()
        .any(|r| r.contains("OP_DEFEASIBLE_OVERRIDE")));
}

#[test]
fn software_agent_without_natural_person_principal_is_denied() {
    let tax = agency_domain_taxonomy();
    let mut d = AgencyDelegation::new("", dom::AI_PROXY, "urn:un:hr:udhr", 100);
    d.consent = ConsentState::Granted;
    d.additional_principals.push(PrincipalBinding::new(
        "did:qi:shell-corp",
        PrincipalRoleKind::RepresentedLegalPerson,
    ));

    let op_ctx = ComposedOperationContext {
        actor_is_software_agent: true,
        ..Default::default()
    };
    let decision = evaluate_composed_entity_delegation(
        &d,
        &tax,
        &read_req(dom::AI_PROXY),
        &TriggerContext::at(200),
        &op_ctx,
    );
    assert_eq!(decision.outcome, ComposedAccessOutcome::Denied);
}

#[test]
fn legacy_agency_delegation_json_deserializes_with_empty_context_stacks() {
    let legacy_json = r#"{
        "id": "del-legacy-1",
        "principal_did": "did:wf:alice",
        "agent_dids": ["did:wf:bob"],
        "domain": "urn:qualia:agency-domain:welfare:personal_welfare",
        "values_anchor": "urn:un:hr:udhr",
        "valid_from_unix": 100,
        "consent": "granted"
    }"#;
    let parsed = crate::agency_delegation::parse_agency_delegation(legacy_json)
        .expect("legacy JSON must deserialize cleanly");
    assert!(parsed.additional_principals.is_empty());
    assert!(parsed.entity_contexts.is_empty());
    assert_eq!(parsed.principal_did, "did:wf:alice");
}
