// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! End-to-end verification that `NativeAuthority` satisfies
//! `qualia_core_db::inference::inference_agent::governed::InferenceAuthorityOwner`
//! across admission, live revalidation, and session disconnect revocation.

#![cfg(not(target_arch = "wasm32"))]

use ed25519_dalek::SigningKey;
use qualia_cooperative_core::{
    authoring::{DocumentRevision, IdentifierAssociationEvidence, PrincipalKind},
    projects::{Project, ProjectMembership, ProjectRole},
};
use qualia_core_db::{
    crypto::network::ed25519,
    inference::inference_agent::governed::{
        ActorPolicyScope, DigestScope, InferenceAdmission, NativePolicyHost, PolicyError,
        PolicyList, PolicyRules, TokenProposal, TrustedPolicyIdentity, INFERENCE_POLICY_AUDIENCE,
        POLICY_COLD_BUDGET_BYTES,
    },
    NQuin,
};
use qualia_poet_host::native_authority::{
    admission_digest, inference::IdentifierSelection, AdmissionSnapshot, NativeAuthority,
    SignedAdmission, SubjectAdmission, TrustedProject, ADMISSION_CONTEXT, SESSION_CONTEXT,
};
use std::sync::Arc;

fn open_real_authority(dir: &std::path::Path) -> (Arc<NativeAuthority>, [u8; 32]) {
    let issuer = [71u8; 32];
    let controller = [72u8; 32];
    let snapshot = AdmissionSnapshot {
        version: 1,
        sequence: 1,
        issuer_identifier: "issuer".into(),
        project: Project {
            id: "project".into(),
            name: "test".into(),
            description: String::new(),
            licensing_ontologies: vec![],
            created_at_unix: 1,
            created_at_instant: None,
        },
        valid_from_unix: 1,
        valid_until_unix: 4_000_000_000,
        revoked: false,
        package_reviews: vec![],
        subjects: vec![SubjectAdmission {
            subject: "actor".into(),
            kind: PrincipalKind::Human,
            controller_public_key: ed25519::public_from_seed(&controller),
            membership: ProjectMembership {
                id: "membership".into(),
                project_id: "project".into(),
                member_did: "urn:actor:one".into(),
                role: ProjectRole::Contributor,
                agreed_at_unix: 1,
                agreed_at_instant: None,
            },
            identifiers: vec![IdentifierAssociationEvidence {
                value: "urn:actor:one".into(),
                scheme: "urn".into(),
                issuer: "issuer".into(),
                project_id: "project".into(),
                evidence_ref: "evidence".into(),
                valid_from_unix: 1,
                valid_until_unix: 4_000_000_000,
            }],
            reviews: vec![],
            admission_ref: "admitted".into(),
            valid_from_unix: 1,
            valid_until_unix: 4_000_000_000,
            revoked: false,
        }],
    };
    let digest = admission_digest(&snapshot, 1024 * 1024).unwrap();
    let mut signature = [0u8; 64];
    ed25519::sign_with_context(&issuer, &digest, ADMISSION_CONTEXT, &mut signature).unwrap();
    let owner = Arc::new(
        NativeAuthority::open(
            dir,
            TrustedProject {
                project_id: "project".into(),
                issuer_identifier: "issuer".into(),
                public_key: ed25519::public_from_seed(&issuer),
            },
            SignedAdmission {
                snapshot,
                signature: signature.to_vec(),
            },
            DocumentRevision {
                project_id: "project".into(),
                document_id: "document".into(),
                source_id: "source".into(),
                revision: 1,
                source_digest: [1; 32],
                author_subject: Some("actor".into()),
            },
            1024 * 1024,
            256,
        )
        .unwrap(),
    );
    (owner, controller)
}

#[test]
fn native_authority_drives_governed_policy_host_and_revokes_on_disconnect() {
    let dir = tempfile::tempdir().unwrap();
    let auth_dir = dir.path().join("native-auth");
    let policy_dir = dir.path().join("policy");
    let policy_auth_dir = dir.path().join("policy-auth");
    std::fs::create_dir_all(&auth_dir).unwrap();
    std::fs::create_dir_all(&policy_dir).unwrap();
    std::fs::create_dir_all(&policy_auth_dir).unwrap();

    let (owner, controller) = open_real_authority(&auth_dir);
    let challenge = owner.begin_session("actor", 300).unwrap();
    let mut signature = [0u8; 64];
    ed25519::sign_with_context(
        &controller,
        challenge.message_digest(),
        SESSION_CONTEXT,
        &mut signature,
    )
    .unwrap();
    let handle = owner.complete_session(challenge, &signature).unwrap();
    let assoc = owner
        .bind_inference_association(
            &handle,
            IdentifierSelection {
                value: "urn:actor:one",
                scheme: "urn",
                issuer: "issuer",
                project_id: "project",
                evidence_ref: "evidence",
            },
        )
        .unwrap();
    let scope = ActorPolicyScope::from_evidence(assoc.evidence());

    let installer = SigningKey::from_bytes(&[19u8; 32]);
    let trust = TrustedPolicyIdentity::from_host_configuration(
        installer.verifying_key().to_bytes(),
        scope.subject,
        INFERENCE_POLICY_AUDIENCE,
        1,
    )
    .unwrap();
    let mut host = NativePolicyHost::open(
        &policy_dir,
        &policy_auth_dir,
        trust,
        POLICY_COLD_BUDGET_BYTES,
    )
    .unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let rules = PolicyRules {
        actors: PolicyList::from_vec(vec![scope]).unwrap(),
        model: DigestScope::Exact([2; 32]),
        request: DigestScope::Exact([1; 32]),
        graph_scopes: PolicyList::from_vec(vec![9]).unwrap(),
        program: PolicyList::default(),
        norms: PolicyList::default(),
        facts: PolicyList::default(),
        epistemic: PolicyList::default(),
        trace: PolicyList::default(),
        required_claim: 0,
        temporal_invariant: 0,
        non_derogable: true,
    };
    host.install(
        &installer,
        rules,
        now - 1,
        now + 120,
        now,
        0,
        POLICY_COLD_BUDGET_BYTES,
    )
    .unwrap();

    let admission = InferenceAdmission {
        request_digest: [1; 32],
        model_digest: [2; 32],
        model_generation: 1,
        device_id: 7,
        device_generation: 1,
        graph_scope: 9,
        first_position: 0,
        instrumentation: etalon_inference_contract::Instrumentation::default(),
    };
    let mut session = host
        .admit(
            &installer,
            admission,
            POLICY_COLD_BUDGET_BYTES,
            Arc::clone(&owner)
                as Arc<
                    dyn qualia_core_db::inference::inference_agent::governed::InferenceAuthorityOwner,
                >,
            assoc.into(),
        )
        .unwrap();

    let mut obs = NQuin {
        subject: scope.subject,
        predicate: 23,
        object: 31,
        context: 9,
        metadata: 0,
        parity: 0,
    };
    obs.recalculate_parity();
    let proposal = TokenProposal {
        token: 42,
        position: 0,
        logit: 1.0,
        observation: obs,
    };
    let decision = session.prepare(proposal).unwrap();
    let mut accepted = None;
    session.accept_into(&decision, &mut accepted).unwrap();
    assert_eq!(accepted.unwrap().proposal.token, 42);

    owner.disconnect(&handle).unwrap();
    let second_proposal = TokenProposal {
        token: 43,
        position: 1,
        logit: 1.0,
        observation: obs,
    };
    match session.prepare(second_proposal) {
        Err(err) => assert_eq!(err, PolicyError::Revoked),
        Ok(_) => panic!("revoked session must fail closed"),
    }
}
