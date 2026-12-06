//! Transparent Post-Quantum Zero-Knowledge Backend (`crypto::zk_pq`).
//!
//! Hash-based Goldilocks FRI/STARK proof system (zero trusted setup, zero pairings)
//! implementing the shared [`crate::crypto::zk_trait::ZkBackend`] and
//! [`crate::crypto::zk_trait::ZkPredicateBackend`] traits, plus a Tier-1 zero-heap
//! `NQuin` deontic culling kernel.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

mod deontic;
mod predicates;
mod stark;

#[cfg(test)]
mod tests;

pub use deontic::{
    cull_quins_zero_heap, PqDeonticStatement, PqDeonticWitness, PqMerkleProof, PqZkBackend,
    PqZkProvingKey, PqZkVerifyingKey, ZkPqBackend,
};
pub use predicates::{PqPredicateBackend, PqPredicateProof};
pub use stark::{PQ_STARK_PROOF_LEN, verify_stark_zero_heap};
