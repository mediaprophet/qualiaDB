//! Webizen AI Synth Story Bible, 5-Track Epistemic Proportionality, `QECP` Voice/Likeness Consent,
//! Binary `.q42` (`Q42RangeVolume` + `Q42LexMmap`) Volume Compiler, and `Sphere::Selfhood`
//! Sanctuary Taint Zero-Heap 42 MiB Prolog Sentinel Auditor.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub mod auditor;
pub mod q42_compiler;
pub mod qecp_consent;
pub mod types;

#[cfg(test)]
mod tests;

/// Embedded RDFS + N3Logic ontology (`core-ontologies/synth-story-bible.n3`).
pub const SYNTH_STORY_BIBLE_N3: &str =
    include_str!("../../../../core-ontologies/synth-story-bible.n3");

/// Embedded named SHACL shapes (`core-ontologies/synth-story-bible.shacl.n3`).
pub const SYNTH_STORY_BIBLE_SHACL_N3: &str =
    include_str!("../../../../core-ontologies/synth-story-bible.shacl.n3");

pub use auditor::{StoryProjectAuditInput, audit_story_bible_zero_heap};
pub use q42_compiler::{
    ConceptDagCompilerNode, STORY_BRANCH_A_GRAPH, STORY_BRANCH_B_GRAPH, StoryBibleCharacterEntry,
    StoryBibleLocationEntry, StoryBibleShotEntry, StoryBibleStyleEntry, StoryBibleVolumeSpec,
    StoryQ42VolumeReceipt, compile_concept_dag_to_q42_volume, compile_story_bible_to_q42_volume,
    verify_story_q42_volume,
};
pub use qecp_consent::{
    CONSENT_SCOPE_EXTERNAL_BURST, CONSENT_SCOPE_LIKENESS_RENDER, CONSENT_SCOPE_VOICE_SYNTHESIS,
    SIGNED_VOICE_CONSENT_WIRE_LEN, SignedVoiceConsentVaultEntry, VOICE_CONSENT_DOMAIN_CTX,
    VOICE_CONSENT_GRANT_WIRE_MAGIC, VoiceConsentGrant,
};
pub use types::{
    AudiencePresetKind, AudienceProportionalityClaim, CausalConceptNode, CharacterConsentClaim,
    EpistemicTrack, FLICKS_PER_SECOND, MAX_CONCEPT_DAG_NODES, SENTINEL_42MIB_BYTES,
    ShotAuditRecord, StoryBibleAuditVerdict, StoryBibleViolation, StoryLicenseRegime,
    StoryViolationCode, StyleEmfClaim, pack_story_shot_quins,
};
