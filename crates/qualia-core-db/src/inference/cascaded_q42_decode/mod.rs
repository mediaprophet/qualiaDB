// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Preserves moral and material interests of the author (UDHR Art. 27(2), ICESCR Art. 15(1)(c)).
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Dual-Phase Cascaded `.q42` Decoding (`NS-WP4`, Monograph §4.1).
//!
//! 1. **Phase 1 (`draft_parse`)**: unconstrained, single-pass parsing of compact `.q42` `NQuin` /
//!    VibeScript mutation drafts into isolated sub-graph ASTs (plus a zero-heap Tier-1 scanner).
//! 2. **Phase 2 (`shacl_repair`)**: localized grammar/SHACL repair invoked **strictly** on
//!    invalid sub-graphs — valid sibling sub-graphs are never re-decoded or repaired.
//!    Unrecoverable violations (SI-unit mismatch, untransformed frame mismatch, energy/conservation
//!    breach, `.hmc` membrane escape, or corrupted 5-field XOR parity) fail closed.
//! 3. **Compression metrics**: deterministic lexical token estimator and ratio measurement against
//!    canonical raw WGSL shader baselines (target Track 3 band: **10×–30×**).

pub mod draft_parse;
pub mod shacl_repair;

pub use draft_parse::{
    parse_draft_mutations, scan_draft_nquins, seal_nquin, BindOp, DraftMutationBatch,
    DraftScanError, DraftSubGraph, MutationStmt, RefFrame, SiUnits9, C_Q42_MUTATION_PLANE,
    DEFAULT_LOOP_BOUND, HARD_MAX_LOOP_BOUND, HARD_MAX_RAYMARCH_STEPS, P_Q42_CONSERVE,
    P_Q42_DEPTH_READ, P_Q42_ENERGY_RATIO, P_Q42_FRAME, P_Q42_LOOP_MAX, P_Q42_PARAM_PREFIX,
    P_Q42_STEPS, P_Q42_UNIT,
};
pub use shacl_repair::{
    inspect_subgraph, RepairAction, RepairedSubGraph, SubGraphRejection, ViolationKind,
};

use shacl_repair::{process_subgraph, SubGraphOutcome};
use crate::NQuin;

/// Full diagnostic output of Dual-Phase Cascaded `.q42` decoding.
#[derive(Debug, Clone, PartialEq)]
pub struct CascadedDecodeResult {
    /// Sub-graph IDs that passed Phase 1 directly and bypassed Phase 2 repair entirely.
    pub valid_untouched_subgraphs: Vec<String>,
    /// Sub-graph IDs repaired locally in Phase 2 together with applied repair actions.
    pub repaired_subgraphs: Vec<RepairedSubGraph>,
    /// Unrecoverable sub-graphs rejected fail-closed (empty when using [`decode_cascaded_strict`]).
    pub rejected_subgraphs: Vec<SubGraphRejection>,
    /// Exact count of Phase 2 localized repair invocations (`0` when all sub-graphs are valid).
    pub repair_invocations: usize,
    /// Invariant flag: cascaded decode never re-runs full-graph decode on valid siblings.
    pub full_graph_redecoded: bool,
    /// Canonical 48-byte `NQuin` records emitted from accepted sub-graphs (5-field XOR verified).
    pub nquins: Vec<NQuin>,
}

/// Fail-closed error returned by [`decode_cascaded_strict`] when any sub-graph has unrecoverable
/// violations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CascadedDecodeError {
    pub rejected: Vec<SubGraphRejection>,
}

impl core::fmt::Display for CascadedDecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "cascaded .q42 decode rejected {} sub-graph(s) fail-closed",
            self.rejected.len()
        )
    }
}

impl std::error::Error for CascadedDecodeError {}

/// Execute Dual-Phase Cascaded Decoding, returning partial accepted siblings alongside any
/// rejected sub-graphs so callers/RLVR graders can inspect localized diagnostics.
pub fn decode_cascaded(draft: &str) -> CascadedDecodeResult {
    let batch = parse_draft_mutations(draft);
    let mut valid_untouched_subgraphs = Vec::new();
    let mut repaired_subgraphs = Vec::new();
    let mut rejected_subgraphs = Vec::new();
    let mut repair_invocations = 0usize;
    let mut nquins = Vec::new();

    for sg in &batch.subgraphs {
        match process_subgraph(sg) {
            SubGraphOutcome::ValidUntouched { nquins: emitted } => {
                valid_untouched_subgraphs.push(sg.id.clone());
                nquins.extend(emitted);
            }
            SubGraphOutcome::Repaired {
                actions,
                nquins: emitted,
            } => {
                repair_invocations += 1;
                repaired_subgraphs.push(RepairedSubGraph {
                    subgraph_id: sg.id.clone(),
                    actions,
                });
                nquins.extend(emitted);
            }
            SubGraphOutcome::Rejected(rejection) => {
                repair_invocations += 1;
                rejected_subgraphs.push(rejection);
            }
        }
    }

    CascadedDecodeResult {
        valid_untouched_subgraphs,
        repaired_subgraphs,
        rejected_subgraphs,
        repair_invocations,
        full_graph_redecoded: false,
        nquins,
    }
}

/// Fail-closed Dual-Phase Cascaded Decoding: errors if any sub-graph fails Phase 2 validation.
pub fn decode_cascaded_strict(draft: &str) -> Result<CascadedDecodeResult, CascadedDecodeError> {
    let result = decode_cascaded(draft);
    if !result.rejected_subgraphs.is_empty() {
        return Err(CascadedDecodeError {
            rejected: result.rejected_subgraphs,
        });
    }
    Ok(result)
}

/// Byte and lexical-token compression summary comparing raw WGSL vs equivalent `.q42` mutation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressionMetrics {
    pub raw_wgsl_bytes: usize,
    pub q42_mutation_bytes: usize,
    pub raw_wgsl_tokens: usize,
    pub q42_mutation_tokens: usize,
    pub byte_ratio: f64,
    pub token_ratio: f64,
}

/// Deterministic BPE-approximate token count for WGSL shaders and `.q42` mutation specs.
///
/// Splits identifiers on `_`/camel-case boundaries (long runs chunked at 8 bytes), numeric
/// literals per run, and single punctuation operators as 1 token each.
pub fn estimate_token_count(source: &str) -> usize {
    let bytes = source.as_bytes();
    let mut i = 0usize;
    let mut tokens = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b.is_ascii_alphabetic() {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() && !(bytes[i].is_ascii_uppercase() && bytes[i - 1].is_ascii_lowercase())) {
                i += 1;
            }
            let len = i - start;
            tokens += (len + 7) / 8;
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.' || bytes[i] == b'u' || bytes[i] == b'f' || bytes[i] == b'x' || bytes[i] == b'e' || bytes[i] == b'E') {
                i += 1;
            }
            let len = i - start;
            tokens += (len + 3) / 4;
            continue;
        }
        tokens += 1;
        i += 1;
    }
    tokens
}

/// Compute byte and token compression metrics between raw WGSL and an equivalent `.q42` mutation.
pub fn measure_compression(raw_wgsl: &str, q42_mutation: &str) -> CompressionMetrics {
    let raw_wgsl_bytes = raw_wgsl.len();
    let q42_mutation_bytes = q42_mutation.len();
    let raw_wgsl_tokens = estimate_token_count(raw_wgsl);
    let q42_mutation_tokens = estimate_token_count(q42_mutation);
    let byte_ratio = if q42_mutation_bytes == 0 {
        0.0
    } else {
        raw_wgsl_bytes as f64 / q42_mutation_bytes as f64
    };
    let token_ratio = if q42_mutation_tokens == 0 {
        0.0
    } else {
        raw_wgsl_tokens as f64 / q42_mutation_tokens as f64
    };
    CompressionMetrics {
        raw_wgsl_bytes,
        q42_mutation_bytes,
        raw_wgsl_tokens,
        q42_mutation_tokens,
        byte_ratio,
        token_ratio,
    }
}

/// Return `estimated_tokens(raw_wgsl) / estimated_tokens(q42_mutation)`.
pub fn token_compression_ratio(raw_wgsl: &str, q42_mutation: &str) -> f64 {
    measure_compression(raw_wgsl, q42_mutation).token_ratio
}

#[cfg(test)]
mod tests;
