//! `AgencyDelegation` — the integrating record for **supported agency** (ADR §7–§10).
//!
//! Binds a principal to their agent(s) for a *domain of agency*, under an [`AuthorityProfile`]
//! (modality × trigger × accountability), gated by a [`Trigger`], anchored to a shared-values
//! credential (default UN-HR / UNCRC), scoped by ABAC attributes + jurisdiction + precedence
//! (the backpacker case: family Primary, a local housemate LocalTemporary), with validity,
//! consent, revocation, an evidence-chain reference, and — for the child-maturation case — a
//! monotonic developmental transfer schedule.
//!
//! [`delegation_permits`] is the fail-closed ABAC evaluator. Two invariants are load-bearing:
//! **selfhood is never delegated by default** (a Selfhood-sphere request is denied unless the
//! delegation carries an explicit selfhood grant), and **consequential-domain judgements require
//! declared provenance + an epistemic horizon**.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::record::{EpistemicStatus, EvidenceType, RecordEnvelope, SensitivityClass};

use crate::agency_domain::is_consequential;
use crate::authority_type::AuthorityProfile;
use crate::entity_context_stack::{
    evaluate_composed_entity_delegation, ComposedDelegationDecision, ComposedOperationContext,
    EntityContextBinding, PrincipalBinding,
};
use crate::provenance::JudgementProvenance;
use crate::taxonomy::{Sphere, Taxonomy, TermId};
use crate::trigger::{evaluate as evaluate_trigger, Trigger, TriggerContext};

/// Precedence among agents/delegations. The backpacker case: family back home is `Primary`, a
/// local housemate who can help in an emergency is `LocalTemporary`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Precedence {
    #[default]
    Primary,
    Secondary,
    LocalTemporary,
}

/// Consent state of the principal. Fail-closed: `Pending` is not effective.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConsentState {
    #[default]
    Pending,
    Granted,
    Withdrawn,
    /// The delegation's origination doesn't require the principal's consent (e.g. adjudicated).
    NotRequired,
}

impl ConsentState {
    fn is_effective(self) -> bool {
        matches!(self, ConsentState::Granted | ConsentState::NotRequired)
    }
}

/// Control stage of a domain under a developmental (child-maturation) transfer. Monotonic:
/// authority only ever flows toward the principal (ADR §7.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlStage {
    GuardianSole,
    CoSigned,
    PrincipalSole,
}

/// One monotonic transfer step: at `trigger` (age milestone / capacity attestation / the child's
/// declarative claim), `domain` advances to `to_stage`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferStage {
    pub domain: TermId,
    pub to_stage: ControlStage,
    pub trigger: Trigger,
}

/// A supported-agency delegation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgencyDelegation {
    pub id: String,
    pub principal_did: String,
    pub agent_dids: Vec<String>,
    /// The domain of agency this delegation covers (an `agency_domain` term id).
    pub domain: TermId,
    #[serde(default)]
    pub authority: AuthorityProfile,
    /// When the authority activates. `None` = active whenever consent + validity hold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<Trigger>,
    /// Shared-values credential anchor (a credential/instrument id). REQUIRED (ADR decision;
    /// default UN-HR / UNCRC), so no delegation is values-unanchored.
    pub values_anchor: String,
    /// ABAC scope attributes, e.g. ("data_class","medication"), ("action","read"),
    /// ("purpose","emergency-care"), ("selfhood_grant","explicit").
    #[serde(default)]
    pub scope: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jurisdiction: Option<TermId>,
    #[serde(default)]
    pub precedence: Precedence,
    pub valid_from_unix: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_to_unix: Option<u32>,
    #[serde(default)]
    pub consent: ConsentState,
    #[serde(default)]
    pub revoked: bool,
    /// Evidence-chain reference (a provenance / receipt record id).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_ref: Option<String>,
    /// Developmental transfer schedule (empty unless a developmental/scaffolding delegation).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transfer_schedule: Vec<TransferStage>,
    /// Additional co-situated principals (e.g. parent/guardian, student, instructing fiduciary, legal entity).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_principals: Vec<PrincipalBinding>,
    /// Compositional institutional and jurisdictional entity contexts attached to this delegation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entity_contexts: Vec<EntityContextBinding>,
}

impl AgencyDelegation {
    /// Creates a new instance.
    pub fn new(
        principal_did: impl Into<String>,
        domain: impl Into<TermId>,
        values_anchor: impl Into<String>,
        valid_from_unix: u32,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            principal_did: principal_did.into(),
            agent_dids: Vec::new(),
            domain: domain.into(),
            authority: AuthorityProfile::default(),
            trigger: None,
            values_anchor: values_anchor.into(),
            scope: Vec::new(),
            jurisdiction: None,
            precedence: Precedence::Primary,
            valid_from_unix,
            valid_to_unix: None,
            consent: ConsentState::Pending,
            revoked: false,
            evidence_ref: None,
            transfer_schedule: Vec::new(),
            additional_principals: Vec::new(),
            entity_contexts: Vec::new(),
        }
    }

    /// Attach an additional co-situated principal binding.
    pub fn with_additional_principal(mut self, binding: PrincipalBinding) -> Self {
        self.additional_principals.push(binding);
        self
    }

    /// Attach an institutional or jurisdictional entity context binding.
    pub fn with_entity_context(mut self, context: EntityContextBinding) -> Self {
        self.entity_contexts.push(context);
        self
    }

    /// Evaluate ABAC alongside the multi-principal + institutional/jurisdictional entity context stack.
    pub fn evaluate_composed(
        &self,
        domains: &Taxonomy,
        request: &AccessRequest,
        trigger_ctx: &TriggerContext,
        op_ctx: &ComposedOperationContext,
    ) -> ComposedDelegationDecision {
        evaluate_composed_entity_delegation(self, domains, request, trigger_ctx, op_ctx)
    }

    fn scope_has(&self, key: &str, value: &str) -> bool {
        self.scope.iter().any(|(k, v)| k == key && v == value)
    }
}

/// `agency-delegation-record` ID.
pub fn agency_delegation_record_id(uuid: &str) -> String {
    format!("urn:qualia:agency-delegation:{uuid}")
}

/// Builds agency-delegation-envelope.
pub fn build_agency_delegation_envelope(
    delegation: &AgencyDelegation,
    owner_did: &str,
    author_did: &str,
    asserted_unix: u32,
) -> RecordEnvelope {
    RecordEnvelope {
        id: agency_delegation_record_id(&delegation.id),
        owner_did: owner_did.to_string(),
        author_did: author_did.to_string(),
        proxy_did: None,
        epistemic_status: EpistemicStatus::Asserted,
        evidence_type: EvidenceType::SelfReported,
        sensitivity: SensitivityClass::Restricted,
        asserted_time_unix: asserted_unix,
        asserted_instant: None,
        valid_time_start_unix: Some(delegation.valid_from_unix),
        valid_time_start_instant: None,
        valid_time_end_unix: delegation.valid_to_unix,
        valid_time_end_instant: None,
        predecessor_id: None,
        blob_hash: None,
        tombstone: false,
    }
}

/// Agency-delegation summary.
pub fn agency_delegation_summary(delegation: &AgencyDelegation) -> String {
    serde_json::json!({
        "id": delegation.id,
        "principal_did": delegation.principal_did,
        "agent_dids": delegation.agent_dids,
        "domain": delegation.domain,
        "precedence": delegation.precedence,
        "consent": delegation.consent,
        "revoked": delegation.revoked,
        "jurisdiction": delegation.jurisdiction,
    })
    .to_string()
}

/// The **lossless** JSON of a delegation — every field. Stored as the journal record's summary so
/// the full delegation (authority, trigger, scope, transfer schedule, …) reconstructs on read; the
/// lossy [`agency_delegation_summary`] is for compact projections only.
pub fn agency_delegation_full_json(delegation: &AgencyDelegation) -> String {
    serde_json::to_string(delegation).unwrap_or_default()
}

/// Reconstruct a delegation from its lossless JSON (as stored by [`agency_delegation_full_json`]).
pub fn parse_agency_delegation(json: &str) -> Option<AgencyDelegation> {
    serde_json::from_str(json).ok()
}

// ---------------------------------------------------------------------------
// ABAC evaluation
// ---------------------------------------------------------------------------

/// A request to act under a delegation. `provenance` carries the declared judgement provenance
/// (required for consequential-domain judgements).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessRequest {
    pub domain: TermId,
    #[serde(default)]
    pub data_class: String,
    /// "read" | "write" | "decide" — write/decide are *judgements* for the consequential rule.
    pub action: String,
    #[serde(default)]
    pub sphere: Sphere,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jurisdiction: Option<TermId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<JudgementProvenance>,
}

impl AccessRequest {
    fn is_judgement(&self) -> bool {
        matches!(self.action.as_str(), "write" | "decide")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessDecision {
    Permit,
    Deny(String),
}

impl AccessDecision {
    /// `true` when permit.
    pub fn is_permit(&self) -> bool {
        matches!(self, AccessDecision::Permit)
    }
}

/// Fail-closed, bounded, deterministic ABAC. Order matters: revocation → consent → validity →
/// trigger → domain → **selfhood default-deny** → **consequential-provenance** → jurisdiction.
pub fn delegation_permits(
    delegation: &AgencyDelegation,
    domains: &Taxonomy,
    request: &AccessRequest,
    ctx: &TriggerContext,
) -> AccessDecision {
    if delegation.revoked {
        return AccessDecision::Deny("delegation revoked".into());
    }
    if !delegation.consent.is_effective() {
        return AccessDecision::Deny(format!("consent not effective ({:?})", delegation.consent));
    }
    if ctx.now_unix < delegation.valid_from_unix {
        return AccessDecision::Deny("delegation not yet valid".into());
    }
    if let Some(end) = delegation.valid_to_unix {
        if ctx.now_unix > end {
            return AccessDecision::Deny("delegation expired".into());
        }
    }
    if let Some(trigger) = &delegation.trigger {
        if !evaluate_trigger(trigger, ctx) {
            return AccessDecision::Deny("delegation trigger is not active".into());
        }
    }
    if request.domain != delegation.domain {
        return AccessDecision::Deny(format!(
            "delegation does not cover domain '{}'",
            request.domain
        ));
    }
    // Selfhood is never delegated by default. A selfhood-sphere request is denied unless the
    // delegation carries an explicit selfhood grant (ADR §7 invariant).
    if request.sphere == Sphere::Selfhood && !delegation.scope_has("selfhood_grant", "explicit") {
        return AccessDecision::Deny(
            "selfhood is not delegable without an explicit selfhood grant".into(),
        );
    }
    // Consequential-domain judgements require declared provenance + an epistemic horizon.
    if request.is_judgement() && is_consequential(domains, &request.domain) {
        match &request.provenance {
            Some(p) if p.epistemic_horizon.is_some() => {}
            _ => return AccessDecision::Deny(
                "consequential judgement requires declared provenance with an epistemic horizon"
                    .into(),
            ),
        }
    }
    // Jurisdiction, if both are specified, must match (the backpacker case: a LocalTemporary
    // delegation in the foreign jurisdiction permits foreign-jurisdiction requests).
    if let (Some(dj), Some(rj)) = (&delegation.jurisdiction, &request.jurisdiction) {
        if dj != rj {
            return AccessDecision::Deny("jurisdiction mismatch".into());
        }
    }
    AccessDecision::Permit
}

#[cfg(test)]
#[path = "agency_delegation_tests.rs"]
mod tests;
