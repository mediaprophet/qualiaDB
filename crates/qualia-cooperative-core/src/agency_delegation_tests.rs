use super::*;
use crate::agency_domain::{agency_domain_taxonomy, ids as dom};
use crate::provenance::{AgentRef, JudgementProvenance};
use crate::trigger::{Attestation, Trigger, TriggerContext};

fn ctx(now: u32) -> TriggerContext {
    TriggerContext::at(now)
}

fn granted(domain: &str) -> AgencyDelegation {
    let mut d = AgencyDelegation::new("did:wf:alice", domain, "urn:un:hr:udhr", 100);
    d.consent = ConsentState::Granted;
    d
}

fn read_req(domain: &str) -> AccessRequest {
    AccessRequest {
        domain: domain.into(),
        data_class: "x".into(),
        action: "read".into(),
        sphere: Sphere::Personhood,
        jurisdiction: None,
        provenance: None,
    }
}

#[test]
fn permits_within_scope_when_valid_and_consented() {
    let tax = agency_domain_taxonomy();
    let d = granted(dom::PERSONAL_WELFARE);
    assert!(
        delegation_permits(&d, &tax, &read_req(dom::PERSONAL_WELFARE), &ctx(200)).is_permit()
    );
}

#[test]
fn denies_revoked_pending_withdrawn_expired_and_not_yet_valid() {
    let tax = agency_domain_taxonomy();
    let base = granted(dom::PERSONAL_WELFARE);
    let req = read_req(dom::PERSONAL_WELFARE);

    let mut revoked = base.clone();
    revoked.revoked = true;
    assert!(!delegation_permits(&revoked, &tax, &req, &ctx(200)).is_permit());

    let mut pending = base.clone();
    pending.consent = ConsentState::Pending;
    assert!(!delegation_permits(&pending, &tax, &req, &ctx(200)).is_permit());

    let mut withdrawn = base.clone();
    withdrawn.consent = ConsentState::Withdrawn;
    assert!(!delegation_permits(&withdrawn, &tax, &req, &ctx(200)).is_permit());

    let mut expiring = base.clone();
    expiring.valid_to_unix = Some(150);
    assert!(!delegation_permits(&expiring, &tax, &req, &ctx(200)).is_permit());

    // now < valid_from (100)
    assert!(!delegation_permits(&base, &tax, &req, &ctx(50)).is_permit());
}

#[test]
fn wrong_domain_is_denied() {
    let tax = agency_domain_taxonomy();
    let d = granted(dom::FINANCIAL);
    assert!(!delegation_permits(&d, &tax, &read_req(dom::MEDICAL), &ctx(200)).is_permit());
}

#[test]
fn trigger_gates_activation() {
    let tax = agency_domain_taxonomy();
    let mut d = granted(dom::MEDICAL);
    // Crisis: needs an ER-admission event AND 2 signed physician attestations.
    d.trigger = Some(Trigger::All(vec![
        Trigger::VerifiableEvent {
            event_id: "er".into(),
        },
        Trigger::HumanConsensus {
            required_capacity: Some("physician".into()),
            m: 2,
            n: 5,
        },
    ]));
    // A read on a consequential domain still needs the trigger active.
    let req = read_req(dom::MEDICAL);

    // Trigger inactive → deny.
    assert!(!delegation_permits(&d, &tax, &req, &ctx(200)).is_permit());

    // Trigger satisfied → the read is permitted (read is not a judgement, so no provenance needed).
    let active = ctx(200)
        .with_event("er")
        .with_attestation(Attestation::signed("physician"))
        .with_attestation(Attestation::signed("physician"));
    assert!(delegation_permits(&d, &tax, &req, &active).is_permit());
}

#[test]
fn selfhood_is_denied_without_explicit_grant() {
    let tax = agency_domain_taxonomy();
    let d = granted(dom::REPRODUCTIVE_BIOMETRIC_GENETIC);
    let mut req = read_req(dom::REPRODUCTIVE_BIOMETRIC_GENETIC);
    req.sphere = Sphere::Selfhood;
    // Default-deny.
    assert!(!delegation_permits(&d, &tax, &req, &ctx(200)).is_permit());

    // Only an explicit selfhood grant permits it.
    let mut explicit = d.clone();
    explicit
        .scope
        .push(("selfhood_grant".into(), "explicit".into()));
    assert!(delegation_permits(&explicit, &tax, &req, &ctx(200)).is_permit());
}

#[test]
fn consequential_judgement_requires_provenance_with_horizon() {
    let tax = agency_domain_taxonomy();
    let d = granted(dom::MEDICAL);
    let mut decide = read_req(dom::MEDICAL);
    decide.action = "decide".into();

    // A consequential judgement with no provenance is denied.
    assert!(!delegation_permits(&d, &tax, &decide, &ctx(200)).is_permit());

    // Provenance without a horizon is still denied.
    let mut no_horizon = decide.clone();
    no_horizon.provenance = Some(JudgementProvenance::new(AgentRef::natural_person("did:dr")));
    assert!(!delegation_permits(&d, &tax, &no_horizon, &ctx(200)).is_permit());

    // Provenance WITH a horizon is permitted.
    let mut with_horizon = decide.clone();
    with_horizon.provenance = Some(
        JudgementProvenance::new(AgentRef::natural_person("did:dr")).with_horizon("merkle:abc"),
    );
    assert!(delegation_permits(&d, &tax, &with_horizon, &ctx(200)).is_permit());
}

#[test]
fn jurisdiction_mismatch_denied_but_local_temporary_matches_its_own() {
    let tax = agency_domain_taxonomy();
    let mut d = granted(dom::MEDICAL);
    d.jurisdiction = Some("urn:jur:au-vic".into());
    let mut req = read_req(dom::MEDICAL);
    req.jurisdiction = Some("urn:jur:th".into());
    assert!(!delegation_permits(&d, &tax, &req, &ctx(200)).is_permit());

    // A LocalTemporary delegation in the foreign jurisdiction permits foreign requests.
    let mut local = granted(dom::MEDICAL);
    local.precedence = Precedence::LocalTemporary;
    local.jurisdiction = Some("urn:jur:th".into());
    assert!(delegation_permits(&local, &tax, &req, &ctx(200)).is_permit());
}

#[test]
fn envelope_kind_and_summary_round_trip() {
    let d = granted(dom::FINANCIAL);
    let env = build_agency_delegation_envelope(&d, "did:wf:alice", "did:wf:alice", 100);
    assert!(env.id.contains(":agency-delegation:"));
    assert_eq!(env.sensitivity, SensitivityClass::Restricted);
    let summary = agency_delegation_summary(&d);
    assert!(summary.contains(dom::FINANCIAL));
}

#[test]
fn full_json_round_trips_losslessly() {
    // The full-JSON form (stored as the journal summary) must reconstruct every field, not the
    // lossy projection.
    let mut d = granted(dom::MEDICAL);
    d.agent_dids = vec!["did:wf:carer".into()];
    d.scope = vec![("data_class".into(), "medication".into())];
    d.trigger = Some(Trigger::TemporalWindow {
        from_unix: 10,
        to_unix: Some(20),
    });
    d.transfer_schedule = vec![TransferStage {
        domain: dom::MEDICAL.into(),
        to_stage: ControlStage::CoSigned,
        trigger: Trigger::TemporalWindow {
            from_unix: 1_000,
            to_unix: None,
        },
    }];
    let json = agency_delegation_full_json(&d);
    let back = parse_agency_delegation(&json).expect("reconstructs");
    assert_eq!(d, back);
    // The lossy summary, by contrast, drops fields like the trigger and scope.
    assert!(!agency_delegation_summary(&d).contains("temporal_window"));
}

#[test]
fn developmental_transfer_stages_are_ordered_and_serde_round_trip() {
    let mut d = granted(dom::COMMUNICATION);
    d.transfer_schedule = vec![
        TransferStage {
            domain: dom::COMMUNICATION.into(),
            to_stage: ControlStage::CoSigned,
            trigger: Trigger::TemporalWindow {
                from_unix: 1_000,
                to_unix: None,
            },
        },
        TransferStage {
            domain: dom::COMMUNICATION.into(),
            to_stage: ControlStage::PrincipalSole,
            trigger: Trigger::TemporalWindow {
                from_unix: 2_000,
                to_unix: None,
            },
        },
    ];
    // Monotonic toward principal autonomy.
    assert!(d.transfer_schedule[0].to_stage < d.transfer_schedule[1].to_stage);
    let json = serde_json::to_string(&d).unwrap();
    let back: AgencyDelegation = serde_json::from_str(&json).unwrap();
    assert_eq!(d, back);
}
