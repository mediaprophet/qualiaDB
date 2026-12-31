// Ed25519-signed test authority fixture retaining the V2 author test semantics.
use crate::inference::inference_agent::governed::ActorPolicyScope;
#[cfg(not(target_arch = "wasm32"))]
use crate::inference::inference_agent::governed::{
    test_authority::{TestAdmissionSnapshot, TestAuthorityOwner, TestSubject, SESSION_CONTEXT},
    IdentifierSelection, InferenceAssociationHandle, InferenceAuthorityOwner,
    InferenceSessionHandle,
};
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn bind(
    owner: &TestAuthorityOwner,
    handle: &InferenceSessionHandle,
) -> InferenceAssociationHandle {
    owner
        .bind_inference_association_handle(
            handle,
            IdentifierSelection {
                value: "urn:actor:one",
                scheme: "urn",
                issuer: "issuer",
                project_id: "project",
                evidence_ref: "evidence",
            },
        )
        .unwrap()
}
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn actor(
    _path: &std::path::Path,
) -> (
    std::sync::Arc<TestAuthorityOwner>,
    InferenceSessionHandle,
    ActorPolicyScope,
) {
    use crate::crypto::network::ed25519;
    use qualia_cooperative_core::{authoring::*, projects::*};
    let controller = [72; 32];
    let snapshot = TestAdmissionSnapshot {
        sequence: 1,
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
        subjects: vec![TestSubject {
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
            admission_ref: "admitted".into(),
            valid_from_unix: 1,
            valid_until_unix: 4_000_000_000,
            revoked: false,
        }],
    };
    let owner = std::sync::Arc::new(TestAuthorityOwner::new(snapshot));
    let mut signature = [0; 64];
    let challenge = owner.begin_session("actor", 300).unwrap();
    ed25519::sign_with_context(
        &controller,
        challenge.message_digest(),
        SESSION_CONTEXT,
        &mut signature,
    )
    .unwrap();
    let handle = owner.complete_session(challenge, &signature).unwrap();
    let scope = ActorPolicyScope::from_evidence(bind(&owner, &handle).evidence());
    (owner, handle, scope)
}
