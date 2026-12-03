//! User-organised relational directory ontology types, guardianship regimes, exit persistence,
//! Semantic Instruments, Personal Ontology concepts, and readiness types (`WP-NP-04`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Curation status of a directory category or starter suggestion (`dir:curationStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CurationStatus {
    /// Machine-proposed optional starter suggestion awaiting user curation (`dir:Proposed`).
    #[default]
    Proposed,
    /// User-attested or user-authored concept (`dir:Attested`).
    Attested,
    /// Dismissed or merged away by the user.
    Dismissed,
}

/// Optional Layer-1 starter suggestion (always mutable, dismissible, renameable, never locked).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StarterSuggestion {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub curation_status: CurationStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merged_into: Option<String>,
}

/// Seeds the 9 optional Layer-1 starter suggestions from `directory.n3` (`dir:Proposed`).
pub fn default_starter_suggestions() -> Vec<StarterSuggestion> {
    let mk = |id: &str, label: &str, kind: &str| StarterSuggestion {
        id: id.into(),
        label: label.into(),
        kind: kind.into(),
        curation_status: CurationStatus::Proposed,
        merged_into: None,
    };
    vec![
        mk("people", "People", "people"),
        mk("health", "Health practitioners", "health"),
        mk("cooperative", "Cooperative", "cooperative"),
        mk("organizations", "Organizations", "organization"),
        mk("agents", "Agents", "agent"),
        mk("family-friends", "Family & friends", "personal"),
        mk("places-ecosystems", "Places & ecosystems", "place_ecosystem"),
        mk("devices-apparatus", "Devices & apparatus", "device_apparatus"),
        mk("projects-topics", "Projects & civics topics", "project_topic"),
    ]
}

/// Paired apparatus subtype (`qtop:ArtefactOrApparatusEntity`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApparatusKind {
    PhonePocketCosigner,
    WebizenHostAppliance,
    IotNode,
}

/// Cooperative work scope subtype (`WorkScopeKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkScopeKind {
    DefinedProject,
    GroupWork,
    TopicOrServicePatternInquiry,
}

/// Top-level `qtop:Entity` / `values:Agent` classification for a directory subject.
/// Living beings and human relations use `rdfs:Class` + SHACL and NEVER `owl:Thing`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "subject_kind", rename_all = "snake_case")]
pub enum DirectorySubjectKind {
    NaturalPerson,
    LegalOrganization {
        #[serde(default)]
        controlling_mind_dids: Vec<String>,
    },
    SoftwareAgentInstrument {
        directing_principal_dids: Vec<String>,
        #[serde(default)]
        entity_contexts: Vec<String>,
    },
    PlaceOrEcosystem {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bioregion_or_country: Option<String>,
    },
    PairedDeviceOrApparatus {
        apparatus_kind: ApparatusKind,
    },
    ProjectOrCivicsTopic {
        scope_kind: WorkScopeKind,
    },
    ExpressiveWorkOrAgreement {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        work_uri: Option<String>,
    },
}

impl DirectorySubjectKind {
    /// Canonical RDFS class IRI from `top-level-entity-agent-guardianship.n3`.
    pub const fn rdf_class_iri(&self) -> &'static str {
        match self {
            Self::NaturalPerson => "https://ns.webcivics.net/values/NaturalPerson",
            Self::LegalOrganization { .. } => "https://ns.webcivics.net/values/LegalPerson",
            Self::SoftwareAgentInstrument { .. } => "https://ns.webcivics.net/agent/software",
            Self::PlaceOrEcosystem { .. } => "https://ns.webcivics.net/top/PlaceOrEcosystemEntity",
            Self::PairedDeviceOrApparatus { .. } => {
                "https://ns.webcivics.net/top/ArtefactOrApparatusEntity"
            }
            Self::ProjectOrCivicsTopic { .. } => "https://ns.webcivics.net/top/CooperativeEntity",
            Self::ExpressiveWorkOrAgreement { .. } => {
                "https://ns.webcivics.net/top/ExpressiveOrKnowledgeWork"
            }
        }
    }

    /// True strictly for `values:NaturalPerson` (inherent human dignity).
    pub const fn inherent_dignity(&self) -> bool {
        matches!(self, Self::NaturalPerson)
    }

    /// Validates SHACL structural invariants for this subject (e.g. `agent:software` principal).
    pub fn validate(&self, subject_did: &str) -> Result<(), String> {
        if subject_did.trim().is_empty() {
            return Err("Directory subject DID cannot be empty".into());
        }
        if let Self::SoftwareAgentInstrument { directing_principal_dids, .. } = self {
            let valid_count = directing_principal_dids
                .iter()
                .filter(|d| !d.trim().is_empty() && d.as_str() != subject_did)
                .count();
            if valid_count == 0 {
                return Err(format!(
                    "AccountabilityVacuumFlag: agent:software '{subject_did}' requires >= 1 distinct directing principal"
                ));
            }
        }
        Ok(())
    }
}

/// Four disjoint `grd:GuardianshipRelation` regimes (`top-level-entity-agent-guardianship.n3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardianshipRegimeKind {
    HumanSupportedAgency,
    EcologicalAndCulturalCustodianship,
    CollectiveFiduciaryStewardship,
    InstrumentalApparatus,
}

impl GuardianshipRegimeKind {
    /// Canonical RDFS class IRI.
    pub const fn rdf_class_iri(self) -> &'static str {
        match self {
            Self::HumanSupportedAgency => {
                "https://ns.webcivics.net/guardianship/HumanSupportedAgencyGuardianship"
            }
            Self::EcologicalAndCulturalCustodianship => {
                "https://ns.webcivics.net/guardianship/EcologicalAndCulturalCustodianship"
            }
            Self::CollectiveFiduciaryStewardship => {
                "https://ns.webcivics.net/guardianship/CollectiveFiduciaryStewardship"
            }
            Self::InstrumentalApparatus => {
                "https://ns.webcivics.net/guardianship/InstrumentalApparatusGuardianship"
            }
        }
    }
}

/// Monotonic developmental or delegation control stage (`grd:ControlStage`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ControlStage {
    GuardianSole,
    #[default]
    CoSigned,
    PrincipalSole,
}

/// Guardianship, custodianship, fiduciary stewardship, or apparatus accountability relation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardianshipBinding {
    pub relation_id: String,
    pub regime: GuardianshipRegimeKind,
    pub guardian_dids: Vec<String>,
    pub subject_did: String,
    pub authority_basis: String,
    pub quorum_threshold: u8,
    pub control_stage: ControlStage,
    pub active: bool,
}

/// Differentiated exit persistence class (`spc:PersistenceClass` in `social-permissive-commons.n3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExitPersistenceClass {
    RelationGatedCapability,
    ThirdPartyAnchoredObligation,
    CoOwnedRecord,
    ArtifactAttachedRule,
}

impl ExitPersistenceClass {
    /// Canonical RDFS class IRI.
    pub const fn rdf_class_iri(self) -> &'static str {
        match self {
            Self::RelationGatedCapability => {
                "https://ns.webcivics.net/social-permissive-commons/RelationGatedCapability"
            }
            Self::ThirdPartyAnchoredObligation => {
                "https://ns.webcivics.net/social-permissive-commons/ThirdPartyAnchoredObligation"
            }
            Self::CoOwnedRecord => "https://ns.webcivics.net/social-permissive-commons/CoOwnedRecord",
            Self::ArtifactAttachedRule => {
                "https://ns.webcivics.net/social-permissive-commons/ArtifactAttachedRule"
            }
        }
    }
}

/// A shared holding governed by differentiated persistence upon relation exit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedHoldingRecord {
    pub holding_id: String,
    pub relation_id: String,
    pub label: String,
    pub persistence_class: ExitPersistenceClass,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchored_to_third_party_did: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attached_rule_iri: Option<String>,
    pub active: bool,
    pub preserved_on_exit: bool,
}

/// Summary returned by `terminate_relation` verifying differentiated persistence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationExitReceipt {
    pub relation_id: String,
    pub revoked_capabilities: usize,
    pub preserved_third_party_obligations: usize,
    pub preserved_co_owned_records: usize,
    pub preserved_artifact_rules: usize,
}

/// Two-category pairwise connection ceremony (`Turn 1E`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ceremony", rename_all = "snake_case")]
pub enum ConnectionCeremonyKind {
    StrangerZeroPriorHistory { discovery_channel: String },
    ClaimedPriorConnection {
        claimed_context: String,
        corroborating_digest_hex: String,
        verified_against_sanctuary: bool,
    },
}

/// Contextual pairwise `did:qi` enumerated identity with KD-20 noisy-OR `< 1.0` guard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumeratedIdentity {
    pub pairwise_did: String,
    pub context_label: String,
    /// Independent corroboration signal weights in basis points (`0..10_000`).
    pub signal_weights_bps: Vec<u32>,
}

impl EnumeratedIdentity {
    /// Computes KD-20 noisy-OR confidence in integer basis points (`0..=9_999`, strictly `< 1.0`).
    pub fn noisy_or_bps(&self) -> Result<u32, String> {
        if !self.pairwise_did.starts_with("did:qi:") && !self.pairwise_did.starts_with("did:") {
            return Err("EnumeratedIdentity requires a valid contextual did:qi identifier".into());
        }
        let mut complement: u128 = 10_000;
        for &w in &self.signal_weights_bps {
            if w >= 10_000 {
                return Err(
                    "KD-20 noisy-OR guard violated: signal weight must stay strictly < 1.0 (10000 bps)"
                        .into(),
                );
            }
            complement = (complement * (10_000u128 - u128::from(w)) + 5_000) / 10_000;
        }
        if !self.signal_weights_bps.is_empty() && complement == 0 {
            complement = 1;
        }
        Ok((10_000u128 - complement) as u32)
    }
}

/// Offline store-and-forward relay mode for asynchronous peer delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StoreAndForwardRelay {
    #[default]
    DirectPeer,
    HomeHostAppliance,
    PocketCosignerMobile,
}

/// Recorded pairwise ceremony linking a `did:qi` peer/entity and relay transport.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairwiseConnectionRecord {
    pub connection_id: String,
    pub target_did: String,
    pub enumerated_identity: EnumeratedIdentity,
    pub ceremony: ConnectionCeremonyKind,
    pub relay: StoreAndForwardRelay,
    pub active: bool,
}

/// Offline store-and-forward envelope queued for a relay when a peer is unreachable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedRelayEnvelope {
    pub envelope_id: String,
    pub recipient_did: String,
    pub relay: StoreAndForwardRelay,
    pub payload_digest_hex: String,
    pub delivered: bool,
}

/// Mounted `si:SemanticInstrument` pack (`collect != activate`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MountedSemanticInstrument {
    pub instrument_iri: String,
    pub title: String,
    pub version: String,
    pub collected: bool,
    pub active: bool,
    pub concept_iris: Vec<String>,
    pub shacl_shape_iris: Vec<String>,
    pub n3_rules: Vec<String>,
    pub historical_entry_ids: Vec<String>,
}

/// User-authored Layer-2 Personal Ontology concept with multilingual UTF-8 labels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonalOntologyConcept {
    pub concept_iri: String,
    pub labels: BTreeMap<String, String>,
    pub broader_iris: Vec<String>,
    pub facet_tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n3_lens_rule: Option<String>,
}

/// Active Sanctuary Principal record (`values:NaturalPerson` for human selfhood).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SanctuaryPrincipalRecord {
    pub principal_did: String,
    pub display_name: String,
    pub is_natural_person: bool,
    pub active: bool,
    pub personal_stewardship_scope_attested: bool,
}

/// Unified Layer-0/Layer-2 directory entry spanning `qtop:Entity` and `values:Agent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserOrganisedEntry {
    pub did: String,
    pub display_name: String,
    pub subject_kind: DirectorySubjectKind,
    pub categories: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enumerated_identity: Option<EnumeratedIdentity>,
    #[serde(default)]
    pub relay: StoreAndForwardRelay,
    pub verification_status: String,
    pub active: bool,
}

/// Receipt emitted by `DirectoryAssetReadinessGate` before non-scratch asset creation (`Turn 1D`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryAssetReadinessReceipt {
    pub permitted: bool,
    pub ephemeral_scratch: bool,
    pub principal_did: Option<String>,
    pub resolved_scope_id: Option<String>,
    pub active_relation_count: usize,
    pub active_scope_count: usize,
    pub message: String,
    pub receipt_quin_hash: u64,
}
