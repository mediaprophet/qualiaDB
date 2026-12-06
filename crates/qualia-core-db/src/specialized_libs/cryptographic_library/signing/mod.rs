// Part of the cryptographic_library module (split from the former mod.rs monolith
// per CLAUDE.md §11 — pure code motion, no behaviour change).

mod dispatch;
mod engine;
mod storage;

#[cfg(test)]
mod archival_tests;

pub use engine::*;
pub use storage::*;
