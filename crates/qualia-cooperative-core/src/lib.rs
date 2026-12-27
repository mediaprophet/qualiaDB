//! Transport-neutral cooperative domain.
//!
//! Numeric and merge discipline: money in signed integer minor units, effort in
//! integer minutes, records merge by stable id before aggregation, and corrections append
//! superseding records rather than mutating signed history.

#![recursion_limit = "256"]

pub mod authoring;
pub mod bootstrapping_and_scopes;
pub mod contextual_assertion;
pub mod contextual_evidence;
pub mod contribution_lifecycle;
pub mod entity_context_eval;
pub mod entity_context_stack;
pub mod finance;
pub mod foundational_tranche;
pub mod projects;
pub mod record;
pub mod work_graph;

pub mod agency_delegation;
pub mod agency_domain;
pub mod authority_type;
pub mod provenance;
pub mod qapp_package;
pub mod reserve_clearing;
pub mod taxonomy;
pub mod trigger;
pub mod work_item;

pub use bootstrapping_and_scopes::*;
pub use contextual_assertion::*;
pub use contribution_lifecycle::*;
pub use entity_context_stack::*;
pub use finance::*;
pub use foundational_tranche::*;
pub use projects::*;
pub use record::{
    DurationBridge, EpistemicStatus, EvidenceType, InstantBridge, NQuin, RecordEnvelope,
    SensitivityClass,
};
pub use work_graph::*;
