// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Test-only `InferenceAuthorityOwner` preserving real Ed25519 challenge-response,
//! incarnation checks, session revocation, and membership expiry inside `qualia-core-db`
//! without depending on `qualia-poet-host`.

#![cfg(not(target_arch = "wasm32"))]

use super::{
    AssociationRevalidator, IdentifierSelection, InferenceAssociationError,
    InferenceAssociationEvidence, InferenceAssociationHandle, InferenceAssociationToken,
    InferenceAuthorityOwner, InferenceSessionHandle, InferenceSessionToken,
};
use crate::crypto::network::{ed25519, entropy::fill_os};
use qualia_cooperative_core::{
    authoring::{AuthoringLimits, IdentifierAssociationEvidence, PrincipalKind},
    projects::{Project, ProjectMembership},
};
use sha2::{Digest, Sha256};
use std::{
    any::Any,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

pub(in crate::inference::inference_agent) const ADMISSION_CONTEXT: &[u8] =
    b"qualia:test-authority:admission:v1";
pub(in crate::inference::inference_agent) const SESSION_CONTEXT: &[u8] =
    b"qualia:test-authority:session:v1";

#[derive(Clone)]
pub(in crate::inference::inference_agent) struct TestSubject {
    pub subject: String,
    pub kind: PrincipalKind,
    pub controller_public_key: [u8; 32],
    pub membership: ProjectMembership,
    pub identifiers: Vec<IdentifierAssociationEvidence>,
    pub admission_ref: String,
    pub valid_from_unix: u64,
    pub valid_until_unix: u64,
    pub revoked: bool,
}

#[derive(Clone)]
pub(in crate::inference::inference_agent) struct TestAdmissionSnapshot {
    pub sequence: u64,
    pub project: Project,
    pub valid_from_unix: u64,
    pub valid_until_unix: u64,
    pub revoked: bool,
    pub subjects: Vec<TestSubject>,
}

struct TestSession {
    nonce: [u8; 32],
    subject: String,
    expires_at: u64,
}

struct TestPending {
    nonce: [u8; 32],
    digest: [u8; 32],
    subject: String,
    expires_at: u64,
}

pub(in crate::inference::inference_agent) struct TestSessionChallenge {
    nonce: [u8; 32],
    digest: [u8; 32],
}

impl TestSessionChallenge {
    pub fn message_digest(&self) -> &[u8; 32] {
        &self.digest
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TestSessionToken {
    owner: [u8; 32],
    nonce: [u8; 32],
}

impl InferenceSessionToken for TestSessionToken {
    fn clone_box(&self) -> Box<dyn InferenceSessionToken> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct TestAssociationToken {
    owner: [u8; 32],
    session: TestSessionToken,
    identifier_index: usize,
    evidence: InferenceAssociationEvidence,
}

impl InferenceAssociationToken for TestAssociationToken {
    fn evidence(&self) -> InferenceAssociationEvidence {
        self.evidence
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct TestState {
    snapshot: TestAdmissionSnapshot,
    admission_digest: [u8; 32],
    generation: u64,
    sessions: Vec<TestSession>,
    pending: Vec<TestPending>,
}

pub(in crate::inference::inference_agent) struct TestAuthorityOwner {
    incarnation: [u8; 32],
    state: Mutex<TestState>,
}

impl TestAuthorityOwner {
    pub fn new(snapshot: TestAdmissionSnapshot) -> Self {
        let mut incarnation = [0u8; 32];
        fill_os(&mut incarnation).expect("test authority entropy");
        let admission_digest = snapshot_digest(&snapshot);
        Self {
            incarnation,
            state: Mutex::new(TestState {
                snapshot,
                admission_digest,
                generation: 1,
                sessions: Vec::new(),
                pending: Vec::new(),
            }),
        }
    }

    pub fn begin_session(&self, subject: &str, lifetime_secs: u64) -> Result<TestSessionChallenge, String> {
        let now = clock().map_err(|e| format!("{e:?}"))?;
        let mut nonce = [0u8; 32];
        fill_os(&mut nonce).map_err(|e| format!("{e:?}"))?;
        let mut h = Sha256::new();
        h.update(SESSION_CONTEXT);
        h.update(self.incarnation);
        h.update(nonce);
        text(&mut h, subject);
        let digest: [u8; 32] = h.finalize().into();
        let mut state = self.state.lock().map_err(|_| "poisoned")?;
        state.pending.push(TestPending {
            nonce,
            digest,
            subject: subject.to_owned(),
            expires_at: now.saturating_add(lifetime_secs),
        });
        Ok(TestSessionChallenge { nonce, digest })
    }

    pub fn complete_session(
        &self,
        challenge: TestSessionChallenge,
        signature: &[u8; 64],
    ) -> Result<InferenceSessionHandle, String> {
        let now = clock().map_err(|e| format!("{e:?}"))?;
        let mut state = self.state.lock().map_err(|_| "poisoned")?;
        let pos = state
            .pending
            .iter()
            .position(|p| p.nonce == challenge.nonce && p.digest == challenge.digest)
            .ok_or("unknown challenge")?;
        let pending = state.pending.remove(pos);
        if now >= pending.expires_at {
            return Err("challenge expired".into());
        }
        let subject = state
            .snapshot
            .subjects
            .iter()
            .find(|s| s.subject == pending.subject)
            .ok_or("unknown subject")?;
        ed25519::verify_with_context(
            &subject.controller_public_key,
            &pending.digest,
            SESSION_CONTEXT,
            signature,
        )
        .map_err(|_| "invalid session signature".to_string())?;
        let mut nonce = [0u8; 32];
        fill_os(&mut nonce).map_err(|e| format!("{e:?}"))?;
        state.sessions.push(TestSession {
            nonce,
            subject: pending.subject,
            expires_at: pending.expires_at,
        });
        Ok(InferenceSessionHandle::new(TestSessionToken {
            owner: self.incarnation,
            nonce,
        }))
    }

    pub fn disconnect(&self, handle: &InferenceSessionHandle) -> Result<(), String> {
        let token = handle
            .downcast_ref::<TestSessionToken>()
            .ok_or("foreign session token")?;
        if token.owner != self.incarnation {
            return Err("wrong authority owner".into());
        }
        let mut state = self.state.lock().map_err(|_| "poisoned")?;
        state.sessions.retain(|s| s.nonce != token.nonce);
        Ok(())
    }

    pub fn publication_is_current(&self, handle: &InferenceSessionHandle, generation: u64) -> bool {
        let Some(token) = handle.downcast_ref::<TestSessionToken>() else {
            return false;
        };
        let Ok(now) = clock() else {
            return false;
        };
        self.state.try_lock().is_ok_and(|state| {
            state.generation == generation
                && self
                    .authenticated_subject(&state, token, now)
                    .is_ok_and(|subject| {
                        !subject.revoked
                            && live(now, subject.valid_from_unix, subject.valid_until_unix)
                            && subject.identifiers.iter().any(|i| {
                                i.value == subject.membership.member_did
                                    && i.project_id == state.snapshot.project.id
                                    && live(now, i.valid_from_unix, i.valid_until_unix)
                            })
                    })
        })
    }

    fn authenticated_subject<'a>(
        &self,
        state: &'a TestState,
        token: &TestSessionToken,
        now: u64,
    ) -> Result<&'a TestSubject, InferenceAssociationError> {
        if token.owner != self.incarnation
            || state.snapshot.revoked
            || !live(now, state.snapshot.valid_from_unix, state.snapshot.valid_until_unix)
        {
            return Err(InferenceAssociationError::Authentication);
        }
        let session = state
            .sessions
            .iter()
            .find(|s| s.nonce == token.nonce)
            .ok_or(InferenceAssociationError::Authentication)?;
        if now >= session.expires_at {
            return Err(InferenceAssociationError::Authentication);
        }
        state
            .snapshot
            .subjects
            .iter()
            .find(|s| s.subject == session.subject)
            .ok_or(InferenceAssociationError::Authentication)
    }
}

struct TestGuard<'a> {
    owner: &'a TestAuthorityOwner,
    state: &'a TestState,
    association: &'a TestAssociationToken,
}

impl AssociationRevalidator for TestGuard<'_> {
    fn revalidate_current(&self) -> Result<InferenceAssociationEvidence, InferenceAssociationError> {
        if self.association.owner != self.owner.incarnation
            || self.association.evidence.authority_generation != self.state.generation
            || self.association.evidence.admission_digest != self.state.admission_digest
        {
            return Err(InferenceAssociationError::Stale);
        }
        let now = clock()?;
        let subject = self
            .owner
            .authenticated_subject(self.state, &self.association.session, now)?;
        let current = checked_evidence(self.state, subject, self.association.identifier_index, now)?;
        if current != self.association.evidence {
            return Err(InferenceAssociationError::Stale);
        }
        Ok(current)
    }
}

impl InferenceAuthorityOwner for TestAuthorityOwner {
    fn bind_inference_association_handle(
        &self,
        session: &InferenceSessionHandle,
        selection: IdentifierSelection<'_>,
    ) -> Result<InferenceAssociationHandle, InferenceAssociationError> {
        let token = session
            .downcast_ref::<TestSessionToken>()
            .ok_or(InferenceAssociationError::Authentication)?;
        let limits = AuthoringLimits::default();
        if [
            selection.value,
            selection.scheme,
            selection.issuer,
            selection.project_id,
            selection.evidence_ref,
        ]
        .iter()
        .any(|s| s.is_empty() || s.len() > limits.max_text_bytes)
        {
            return Err(InferenceAssociationError::Capacity);
        }
        let state = self
            .state
            .lock()
            .map_err(|_| InferenceAssociationError::Poisoned)?;
        let now = clock()?;
        let subject = self.authenticated_subject(&state, token, now)?;
        let mut matched = None;
        for (index, id) in subject.identifiers.iter().enumerate() {
            if id.value == selection.value
                && id.scheme == selection.scheme
                && id.issuer == selection.issuer
                && id.project_id == selection.project_id
                && id.evidence_ref == selection.evidence_ref
            {
                if matched.replace(index).is_some() {
                    return Err(InferenceAssociationError::Scope);
                }
            }
        }
        let identifier_index = matched.ok_or(InferenceAssociationError::Scope)?;
        let evidence = checked_evidence(&state, subject, identifier_index, now)?;
        Ok(InferenceAssociationHandle::new(TestAssociationToken {
            owner: self.incarnation,
            session: token.clone(),
            identifier_index,
            evidence,
        }))
    }

    fn with_inference_association_guard_dyn(
        &self,
        association: &InferenceAssociationHandle,
        operation: &mut dyn FnMut(&dyn AssociationRevalidator),
    ) -> Result<(), InferenceAssociationError> {
        let token = association
            .downcast_ref::<TestAssociationToken>()
            .ok_or(InferenceAssociationError::Authentication)?;
        let state = self
            .state
            .lock()
            .map_err(|_| InferenceAssociationError::Poisoned)?;
        let view = TestGuard {
            owner: self,
            state: &state,
            association: token,
        };
        operation(&view);
        Ok(())
    }
}

fn live(now: u64, from: u64, until: u64) -> bool {
    now >= from && now < until
}

fn clock() -> Result<u64, InferenceAssociationError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|t| t.as_secs())
        .map_err(|_| InferenceAssociationError::Clock)
}

fn text(h: &mut Sha256, s: &str) {
    h.update((s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn snapshot_digest(snapshot: &TestAdmissionSnapshot) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(ADMISSION_CONTEXT);
    h.update(snapshot.sequence.to_le_bytes());
    text(&mut h, &snapshot.project.id);
    for s in &snapshot.subjects {
        text(&mut h, &s.subject);
        h.update(s.controller_public_key);
        for id in &s.identifiers {
            h.update(identifier_digest(id));
        }
    }
    h.finalize().into()
}

fn identifier_digest(id: &IdentifierAssociationEvidence) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"qualia:inference:selected-identifier:v1\0");
    for s in [
        &id.value,
        &id.scheme,
        &id.issuer,
        &id.project_id,
        &id.evidence_ref,
    ] {
        text(&mut h, s);
    }
    h.update(id.valid_from_unix.to_le_bytes());
    h.update(id.valid_until_unix.to_le_bytes());
    h.finalize().into()
}

fn checked_evidence(
    state: &TestState,
    subject: &TestSubject,
    index: usize,
    now: u64,
) -> Result<InferenceAssociationEvidence, InferenceAssociationError> {
    let snapshot = &state.snapshot;
    let id = subject
        .identifiers
        .get(index)
        .ok_or(InferenceAssociationError::Scope)?;
    if subject.revoked
        || !live(now, subject.valid_from_unix, subject.valid_until_unix)
        || id.project_id != snapshot.project.id
        || subject.membership.project_id != snapshot.project.id
        || !live(now, id.valid_from_unix, id.valid_until_unix)
        || u64::try_from(subject.membership.agreed_at().to_unix_secs()).map_or(true, |v| v > now)
        || !subject.identifiers.iter().any(|i| {
            i.value == subject.membership.member_did
                && i.project_id == snapshot.project.id
                && live(now, i.valid_from_unix, i.valid_until_unix)
        })
    {
        return Err(InferenceAssociationError::Scope);
    }
    let mut project = Sha256::new();
    project.update(b"qualia:inference:project:v1\0");
    text(&mut project, &snapshot.project.id);
    let selected = identifier_digest(id);
    let mut h = Sha256::new();
    h.update(b"qualia:inference:subject-association:v1\0");
    for s in [
        &subject.subject,
        &subject.admission_ref,
        &subject.membership.id,
        &subject.membership.member_did,
    ] {
        text(&mut h, s);
    }
    h.update([match subject.kind {
        PrincipalKind::Human => 0,
        PrincipalKind::SoftwareAgent => 1,
        PrincipalKind::Organization => 2,
    }]);
    h.update(subject.controller_public_key);
    h.update(selected);
    h.update(state.admission_digest);
    let valid_until = subject
        .valid_until_unix
        .min(id.valid_until_unix)
        .min(snapshot.valid_until_unix);
    h.update(valid_until.to_le_bytes());
    Ok(InferenceAssociationEvidence {
        subject: crate::q_hash(&subject.subject),
        kind: subject.kind,
        controller: subject.controller_public_key,
        project_digest: project.finalize().into(),
        selected_identifier_digest: selected,
        association_digest: h.finalize().into(),
        admission_digest: state.admission_digest,
        admission_sequence: snapshot.sequence,
        authority_generation: state.generation,
        valid_until,
    })
}
