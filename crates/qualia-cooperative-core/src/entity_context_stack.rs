//! Multi-principal + institutional/jurisdictional `Entity` context stack for `AgencyDelegation`.
//!
//! Grounds `values:NaturalPerson` (inherent human dignity), `values:LegalPerson`,
//! `values:ArtificialAgent` (`agent:software`), and institutional/jurisdictional `Entity`
//! context frames (`School`, `Business`, `ClinicalOrWelfareService`, `Cooperative`,
//! `Jurisdiction`, `HouseholdSanctuary`, `CustomEntity`).

use serde::{Deserialize, Serialize};

use crate::agency_delegation::AccessDecision;
pub use crate::entity_context_eval::evaluate_composed_entity_delegation;
use crate::record::{q_hash_str, NQuin, SensitivityClass};

/// Paraconsistent contradiction opcode aligned with `modalities/paraconsistent.rs` (`0x30`).
pub const OP_CONTRADICTION: u8 = 0x30;
/// Defeasible override opcode when higher `binding_weight` governs a conflicting lower norm.
pub const OP_DEFEASIBLE_OVERRIDE: u8 = 0x13;

/// Role held by each bound principal in a composed `AgencyDelegation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PrincipalRoleKind {
    #[default]
    PrimaryNaturalPerson,
    SupportedWardPrincipal,
    CoStewardNaturalPerson,
    InstructingFiduciary,
    RepresentedLegalPerson,
}

impl PrincipalRoleKind {
    /// True when the bound principal is a living human (`values:NaturalPerson`), never a legal fiction.
    pub const fn is_natural_person(self) -> bool {
        !matches!(self, Self::RepresentedLegalPerson)
    }

    /// Canonical RDFS class IRI in `values.n3`.
    pub const fn rdf_class_iri(self) -> &'static str {
        match self {
            Self::RepresentedLegalPerson => "https://ns.webcivics.net/values/LegalPerson",
            _ => "https://ns.webcivics.net/values/NaturalPerson",
        }
    }
}

/// Binding between a `did:qi` / DID principal and their role in the active session or delegation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PrincipalBinding {
    pub principal_did: String,
    #[serde(default)]
    pub role: PrincipalRoleKind,
}

impl PrincipalBinding {
    /// Construct a new `PrincipalBinding`.
    pub fn new(principal_did: impl Into<String>, role: PrincipalRoleKind) -> Self {
        Self {
            principal_did: principal_did.into(),
            role,
        }
    }

    /// Zero-heap compilation into 48-byte `NQuin`s.
    pub fn compile_to_quins(&self, delegation_id: &str, out: &mut [NQuin]) -> usize {
        if out.is_empty() {
            return 0;
        }
        let s = q_hash_str(&self.principal_did);
        let ctx = q_hash_str(delegation_id);
        let meta = SensitivityClass::Restricted.to_metadata_mask();
        let mut written = 0;
        for (p, o) in [
            (
                q_hash_str("http://www.w3.org/1999/02/22-rdf-syntax-ns#type"),
                q_hash_str(self.role.rdf_class_iri()),
            ),
            (
                q_hash_str("https://ns.webcivics.net/values/principal"),
                q_hash_str(delegation_id),
            ),
        ] {
            if written >= out.len() {
                break;
            }
            out[written] = NQuin::new(s, p, o, ctx, meta);
            written += 1;
        }
        written
    }
}

/// Institutional, sanctuary, or jurisdictional frame kind attached to an `AgencyDelegation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EntityContextKind {
    School,
    Business,
    ClinicalOrWelfareService,
    Cooperative,
    Jurisdiction,
    HouseholdSanctuary,
    #[default]
    CustomEntity,
}

impl EntityContextKind {
    /// Canonical RDFS class IRI in `top-level-entity-agent-guardianship.n3` / `jurisdiction.n3`.
    pub const fn rdf_class_iri(self) -> &'static str {
        match self {
            Self::School => "https://ns.webcivics.net/values/School",
            Self::Business => "https://ns.webcivics.net/values/Business",
            Self::ClinicalOrWelfareService => {
                "https://ns.webcivics.net/values/ClinicalOrWelfareService"
            }
            Self::Cooperative => "https://ns.webcivics.net/values/Cooperative",
            Self::Jurisdiction => "https://ns.webcivics.net/jurisdiction/Jurisdiction",
            Self::HouseholdSanctuary => "https://ns.webcivics.net/values/HouseholdSanctuary",
            Self::CustomEntity => "https://ns.webcivics.net/values/Entity",
        }
    }
}

/// Compositional institutional or jurisdictional context bound to an `AgencyDelegation`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct EntityContextBinding {
    pub entity_id: String,
    #[serde(default)]
    pub kind: EntityContextKind,
    #[serde(default)]
    pub attached_instrument_ids: Vec<String>,
    pub binding_weight: u8,
    #[serde(default)]
    pub requires_corporate_commons_recovery: bool,
    #[serde(default)]
    pub forbids_commercial_profiling: bool,
    #[serde(default)]
    pub non_derogable_human_rights_floor: bool,
}

impl EntityContextBinding {
    /// Convenience constructor for a School educational & child-safety context.
    pub fn school(entity_id: impl Into<String>, binding_weight: u8) -> Self {
        Self {
            entity_id: entity_id.into(),
            kind: EntityContextKind::School,
            attached_instrument_ids: vec!["urn:un:hr:crc".into()],
            binding_weight,
            requires_corporate_commons_recovery: false,
            forbids_commercial_profiling: true,
            non_derogable_human_rights_floor: true,
        }
    }

    /// Convenience constructor for a Business commercial context.
    pub fn business(entity_id: impl Into<String>, binding_weight: u8) -> Self {
        Self {
            entity_id: entity_id.into(),
            kind: EntityContextKind::Business,
            attached_instrument_ids: vec!["urn:pc:regime:corporate-recovery".into()],
            binding_weight,
            requires_corporate_commons_recovery: true,
            forbids_commercial_profiling: false,
            non_derogable_human_rights_floor: false,
        }
    }

    /// Convenience constructor for a Household Sanctuary context.
    pub fn household_sanctuary(entity_id: impl Into<String>, binding_weight: u8) -> Self {
        Self {
            entity_id: entity_id.into(),
            kind: EntityContextKind::HouseholdSanctuary,
            attached_instrument_ids: vec!["urn:un:hr:udhr".into()],
            binding_weight,
            requires_corporate_commons_recovery: false,
            forbids_commercial_profiling: true,
            non_derogable_human_rights_floor: true,
        }
    }

    /// Convenience constructor for a Jurisdiction context.
    pub fn jurisdiction(
        entity_id: impl Into<String>,
        binding_weight: u8,
        forbids_commercial_profiling: bool,
    ) -> Self {
        Self {
            entity_id: entity_id.into(),
            kind: EntityContextKind::Jurisdiction,
            attached_instrument_ids: Vec::new(),
            binding_weight,
            requires_corporate_commons_recovery: false,
            forbids_commercial_profiling,
            non_derogable_human_rights_floor: true,
        }
    }

    /// Zero-heap compilation of this context binding into 48-byte `NQuin`s.
    pub fn compile_to_quins(&self, delegation_id: &str, out: &mut [NQuin]) -> usize {
        let s = q_hash_str(&self.entity_id);
        let ctx = q_hash_str(delegation_id);
        let meta = SensitivityClass::Restricted.to_metadata_mask();
        let mut written = 0;
        let triples = [
            (
                q_hash_str("http://www.w3.org/1999/02/22-rdf-syntax-ns#type"),
                q_hash_str(self.kind.rdf_class_iri()),
            ),
            (
                q_hash_str("https://ns.webcivics.net/modal-juncture/bindingWeight"),
                self.binding_weight as u64,
            ),
            (
                q_hash_str("https://ns.webcivics.net/values/requiresCorporateCommonsRecovery"),
                u64::from(self.requires_corporate_commons_recovery),
            ),
            (
                q_hash_str("https://ns.webcivics.net/values/forbidsCommercialProfiling"),
                u64::from(self.forbids_commercial_profiling),
            ),
            (
                q_hash_str("https://ns.webcivics.net/values/nonDerogableHumanRightsFloor"),
                u64::from(self.non_derogable_human_rights_floor),
            ),
        ];
        for (p, o) in triples {
            if written >= out.len() {
                break;
            }
            out[written] = NQuin::new(s, p, o, ctx, meta);
            written += 1;
        }
        written
    }
}

/// Deontic polarity of a contextual duty assertion on a norm topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DutyPolarity {
    #[default]
    Permit,
    Obligate,
    Forbid,
}

impl DutyPolarity {
    pub(crate) const fn conflicts_with(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Forbid, Self::Obligate | Self::Permit)
                | (Self::Obligate | Self::Permit, Self::Forbid)
        )
    }
}

/// Explicit duty assertion scoped to a specific attached entity id and topic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityDutyAssertion {
    pub entity_id: String,
    pub topic: String,
    pub polarity: DutyPolarity,
}

/// Runtime operation attributes supplied when evaluating a composed entity delegation stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ComposedOperationContext {
    #[serde(default)]
    pub actor_is_software_agent: bool,
    #[serde(default)]
    pub acting_as_employee_session: bool,
    #[serde(default)]
    pub attempts_commercial_profiling: bool,
    #[serde(default)]
    pub attempts_remedy_stripping: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub duty_assertions: Vec<EntityDutyAssertion>,
}

/// Paraconsistent hold raised when two equal-weight `EntityContextBinding`s impose
/// incompatible duties (`OP_CONTRADICTION = 0x30`), routed to human review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParaconsistentConflictHold {
    pub conflicting_entities: Vec<String>,
    pub reason: String,
    pub opcode: u8,
    pub requires_human_review: bool,
}

impl ParaconsistentConflictHold {
    /// Construct a contradiction hold carrying `OP_CONTRADICTION = 0x30` and human review flag.
    pub fn new(conflicting_entities: Vec<String>, reason: impl Into<String>) -> Self {
        Self {
            conflicting_entities,
            reason: reason.into(),
            opcode: OP_CONTRADICTION,
            requires_human_review: true,
        }
    }

    /// Zero-heap compilation of the paraconsistent hold into 48-byte `NQuin`s with `OP_CONTRADICTION` (`0x30`).
    pub fn compile_to_quins(&self, delegation_id: &str, out: &mut [NQuin]) -> usize {
        if out.is_empty() {
            return 0;
        }
        let ctx = q_hash_str("q42:isolated") ^ q_hash_str(delegation_id);
        let meta = SensitivityClass::Restricted.to_metadata_mask();
        let pred_contradiction =
            ((q_hash_str("https://ns.webcivics.net/values/paraconsistentConflict") << 8)
                & !(1u64 << 63))
                | (self.opcode as u64);
        let mut written = 0;
        for entity_id in &self.conflicting_entities {
            if written >= out.len() {
                break;
            }
            out[written] = NQuin::new(
                q_hash_str(entity_id),
                pred_contradiction,
                q_hash_str(&self.reason),
                ctx,
                meta,
            );
            written += 1;
        }
        if written < out.len() && self.requires_human_review {
            out[written] = NQuin::new(
                q_hash_str(delegation_id),
                q_hash_str("https://ns.webcivics.net/values/requiresHumanReview"),
                1,
                ctx,
                meta,
            );
            written += 1;
        }
        written
    }
}

/// Top-level outcome of composed multi-principal + entity-context delegation evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComposedAccessOutcome {
    Permitted,
    Denied,
    HeldParaconsistentConflict,
}

/// Deterministic decision produced by [`evaluate_composed_entity_delegation`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComposedDelegationDecision {
    pub outcome: ComposedAccessOutcome,
    pub base_decision: AccessDecision,
    pub corporate_commons_recovery_required: bool,
    pub commercial_profiling_forbidden: bool,
    pub non_derogable_human_rights_floor_active: bool,
    pub remedy_stripping_blocked: bool,
    pub acting_principals: Vec<PrincipalBinding>,
    pub effective_jurisdictions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paraconsistent_hold: Option<ParaconsistentConflictHold>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applied_reasons: Vec<String>,
}

impl ComposedDelegationDecision {
    /// True only when the composed evaluation explicitly permitted the operation.
    pub const fn is_permitted(&self) -> bool {
        matches!(self.outcome, ComposedAccessOutcome::Permitted)
    }
}

#[cfg(test)]
#[path = "entity_context_stack_tests.rs"]
mod tests;
