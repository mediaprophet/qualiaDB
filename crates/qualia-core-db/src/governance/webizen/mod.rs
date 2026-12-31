//! Webizen VM — the Rights-Ontology governance gate over LLM/graph operations.
//!
//! Library-ized from the former `webizen.rs` (pure code motion, no behaviour change):
//! * `arena`     — the 42MB zero-allocation SLG tabling arena + N3 rule firing.
//! * `opcode`    — the `SlgOpcode` WAM instruction set.
//! * `vm`        — `VmFrame`, the VM helpers, and `execute_vm_frame`.
//! * `agreement` — agreement DIDs + the personhood-category-error guard.
//!
//! The full public surface is re-exported here, so every external path
//! (`crate::governance::webizen::<Item>`) resolves exactly as before.

use crate::domains::financial::tax_schema::TaxRuleSchema;
use crate::modalities::logic::deontic::{
    compile_norm_quin, evaluate_deontic_contract, harvest_defeater_fingerprints,
    norm_has_active_defeater, DeonticStatus, DeonticVerdict, DEFEATER_BIT, MAX_DEFEATER_SLOTS,
    OP_PERMIT,
};
use crate::modalities::spatio_temporal;
use crate::modalities::temporal_ltl::{self, LtlFormula};
use crate::modalities::{
    abductive, argumentation, asp, ctl, defeasible, dialectical, dl, epistemic, fuzzy, linear,
    manifold, modal, paraconsistent, probabilistic,
};
use crate::NQuin;

macro_rules! vm_log {
    ($($arg:tt)*) => {
        if cfg!(feature = "vm_tracing") {
            println!($($arg)*);
        }
    };
}

// 42 MiB = 44,040,192 bytes Sentinel ceiling
const SLG_ARENA_SIZE: usize = 42 * 1024 * 1024;
const QUIN_SIZE: usize = 48;
/// Cache-line-aligned slot wrapping a canonical 48-byte `NQuin` (+16 B pad) to
/// prevent 48 B / 64 B cache-line straddling on random hash probes.
const SLOT_SIZE: usize = 64;
/// Power-of-two slot count inside the 42 MiB Sentinel ceiling:
/// 524,288 × 64 B = 33,554,432 B (32 MiB).
const MAX_SLOTS: usize = 1 << 19; // 524,288 slots
const SLOT_MASK: usize = MAX_SLOTS - 1;

const _: () = assert!(MAX_SLOTS.is_power_of_two());
const _: () = assert!(MAX_SLOTS * SLOT_SIZE <= SLG_ARENA_SIZE);
const _: () = assert!(core::mem::size_of::<NQuin>() == QUIN_SIZE);

use crate::modalities::logic::n3_compiler::{
    compile_rule_to_zero_heap, CompiledRule, CompiledTerm, CompiledTriple,
};
use crate::modalities::logic::n3_parser::Rule;

/// Power-of-two recent-write ring used for bounded active-fact snapshots.
const RECENT_SLOT_RING: usize = 512;
const RECENT_RING_MASK: usize = RECENT_SLOT_RING - 1;
const _: () = assert!(RECENT_SLOT_RING.is_power_of_two());

// ── Guard-rule grounding (forward chaining) bounds ──────────────────────────────
/// Max distinct variables bound per guard rule (premise + conclusion).
const MAX_RULE_VARS: usize = 16;
/// Max conclusion triples staged across one `fire_guard_rules` pass.
const MAX_GUARD_CONCLUSIONS: usize = 256;
/// Recursion-depth ceiling for the premise join (premise triple count).
const MAX_PREMISE_DEPTH: usize = 16;
/// Max forward-chaining rounds (fixpoint cap) for `fire_guard_rules`.
const MAX_FIXPOINT_ROUNDS: usize = 16;

pub mod agreement;
mod arena;
mod arena_admit;
mod clinical_native;
mod opcode;
mod vm;

#[cfg(test)]
mod tests;

pub use agreement::*;
pub use arena::*;
pub use arena_admit::*;
pub use opcode::*;
pub use vm::*;
