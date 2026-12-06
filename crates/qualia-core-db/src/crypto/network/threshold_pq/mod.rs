//! M-of-N Post-Quantum Threshold Key Custody (`threshold_pq`).
//!
//! Combines verifiable Shamir/Feldman key splitting with QECP-87 (`ML-DSA-87 + Ed25519`)
//! partial signing, `key_provider` grant enforcement, and 48-byte `NQuin` ratification
//! tokens for `SuspendedTransactionQueue` (`crdt.rs`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

mod dealer;
mod types;

#[cfg(test)]
mod tests;

pub use dealer::ThresholdDealer;
pub use types::{
    ThresholdCustodyPolicy, ThresholdGroupPublicKey, ThresholdPartialSig, ThresholdShare,
    ThresholdShareCommitment, ThresholdShareSecret, MAX_THRESHOLD_N,
};
