//! Webizen AI Synth Story Bible, 5-Track Epistemic Proportionality, `QECP` Voice/Likeness Consent,
//! and `Sphere::Selfhood` Sanctuary Taint Zero-Heap 42 MiB Prolog Sentinel Auditor.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub mod auditor;
pub mod types;

#[cfg(test)]
mod tests;

/// Embedded RDFS + N3Logic ontology (`core-ontologies/synth-story-bible.n3`).
pub const SYNTH_STORY_BIBLE_N3: &str =
    include_str!("../../../../core-ontologies/synth-story-bible.n3");

/// Embedded named SHACL shapes (`core-ontologies/synth-story-bible.shacl.n3`).
pub const SYNTH_STORY_BIBLE_SHACL_N3: &str =
    include_str!("../../../../core-ontologies/synth-story-bible.shacl.n3");

pub use auditor::{audit_story_bible_zero_heap, StoryProjectAuditInput};
pub use types::{
    pack_story_shot_quins, AudiencePresetKind, AudienceProportionalityClaim, CausalConceptNode,
    CharacterConsentClaim, EpistemicTrack, ShotAuditRecord, StoryBibleAuditVerdict,
    StoryBibleViolation, StoryLicenseRegime, StoryViolationCode, StyleEmfClaim, FLICKS_PER_SECOND,
    MAX_CONCEPT_DAG_NODES, SENTINEL_42MIB_BYTES,
};
