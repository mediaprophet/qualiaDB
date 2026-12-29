// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Honest per-frame capability resolution telemetry (`ENF-08`).
//!
//! Every requested capability IRI yields exactly one deterministic `CapabilityResolutionEntry`
//! (`Resolved`, `Fallback`, or `Pruned`) with an explicit reason — zero silent drops.

use etalon_render::anvil_runtime::AnvilRuntimeProfile;
use serde::{Deserialize, Serialize};

/// Deterministic resolution outcome for a single requested rendering capability IRI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ResolutionOutcome {
    /// Requested capability satisfied directly on the active runtime hardware/tier.
    Resolved,
    /// Requested capability degraded through an explicit fallback chain to `resolved_iri`.
    Fallback,
    /// Requested capability could not run and had no usable fallback (or was unknown/cyclic).
    Pruned,
}

/// Resolution receipt for one requested capability IRI (`ENF-08`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityResolutionEntry {
    pub requested_iri: String,
    pub outcome: ResolutionOutcome,
    pub resolved_iri: Option<String>,
    pub fallback_depth: u8,
    pub reason: String,
}

/// Honest, deterministic resolution report covering an entire frame or stylesheet request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityResolutionReport {
    pub active_tier: AnvilRuntimeProfile,
    pub has_compute: bool,
    pub has_storage_textures: bool,
    pub has_ray_query: bool,
    pub entries: Vec<CapabilityResolutionEntry>,
    pub resolved_count: usize,
    pub fallback_count: usize,
    pub pruned_count: usize,
}

impl CapabilityResolutionReport {
    pub fn new(
        active_tier: AnvilRuntimeProfile,
        has_compute: bool,
        has_storage_textures: bool,
        has_ray_query: bool,
    ) -> Self {
        Self {
            active_tier,
            has_compute,
            has_storage_textures,
            has_ray_query,
            entries: Vec::new(),
            resolved_count: 0,
            fallback_count: 0,
            pruned_count: 0,
        }
    }

    pub fn push(&mut self, entry: CapabilityResolutionEntry) {
        match entry.outcome {
            ResolutionOutcome::Resolved => self.resolved_count += 1,
            ResolutionOutcome::Fallback => self.fallback_count += 1,
            ResolutionOutcome::Pruned => self.pruned_count += 1,
        }
        self.entries.push(entry);
    }

    /// Lookup the resolution entry for a specific requested IRI.
    pub fn find(&self, requested_iri: &str) -> Option<&CapabilityResolutionEntry> {
        self.entries.iter().find(|e| e.requested_iri == requested_iri)
    }

    /// Returns true when every requested capability resolved directly or via fallback.
    pub fn all_satisfied(&self) -> bool {
        self.pruned_count == 0
    }

    /// Verifies the ENF-08 zero-silent-drop accounting invariant.
    pub fn is_accounting_consistent(&self) -> bool {
        self.resolved_count + self.fallback_count + self.pruned_count == self.entries.len()
    }
}
