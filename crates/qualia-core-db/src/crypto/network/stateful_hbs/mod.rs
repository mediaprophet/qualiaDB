//! Feature-gated Stateful Hash-Based Signatures (RFC 8554 LMS) with crash-safe
//! monotonic leaf-index persistence (fail-closed on rollback or OTS leaf exhaustion).
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

mod lms;
mod signer;
mod store;

#[cfg(test)]
mod tests;

pub use signer::{
    algorithm_spec, StatefulHbsPublicKey, StatefulHbsSignature, StatefulHbsSigner,
    StatefulHbsVariant,
};
#[cfg(not(target_arch = "wasm32"))]
pub use store::FileMonotonicLeafStore;
pub use store::MonotonicLeafStore;
