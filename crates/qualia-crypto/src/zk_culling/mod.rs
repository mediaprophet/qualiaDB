//! Full Arkworks Groth16 Deontic ZK-Culling Engine.
//!
//! Provides:
//! - [`merkle`]: R1CS-friendly width-3 Poseidon algebraic 2-to-1 hash and depth-8 policy Merkle tree.
//! - [`circuit`]: [`DeonticAccessCircuit`] proving Merkle policy membership, temporal validity
//!   (`not_before <= current_time <= not_after`), and sensitivity clearance
//!   (`clearance_level >= required_sensitivity`) in BLS12-381 Groth16 R1CS.
//! - [`verifier`]: Pinned [`DeonticCrs`], [`prove_access`], and [`ZkAccessVerifier`] with
//!   precomputed [`ark_groth16::PreparedVerifyingKey`] failing closed when uninitialized.
//! - [`filter`]: Tier-1 zero-heap [`NQuin`](qualia_core_types::NQuin) sensitivity culling kernels and
//!   proof-gated [`cull_quins_with_zk_proof`].

#![cfg(feature = "zk-culling")]

use core::fmt;

pub mod circuit;
pub mod filter;
pub mod merkle;
pub mod trait_impl;
pub mod verifier;

#[cfg(test)]
mod tests;

pub use circuit::{DeonticAccessCircuit, DeonticAccessWitness, RANGE_BITS};
pub use filter::{
    cull_quins_by_clearance, cull_quins_public_only, cull_quins_with_zk_proof, quin_sensitivity,
    SENSITIVITY_CLASSIFIED, SENSITIVITY_PUBLIC, SENSITIVITY_RESTRICTED,
};
pub use merkle::{
    compute_policy_leaf, enforce_hash2, hash2, MerkleProof, PolicyMerkleTree, MAX_MERKLE_LEAVES,
    MERKLE_DEPTH, POSEIDON_FULL_ROUNDS, POSEIDON_PARTIAL_ROUNDS, POSEIDON_WIDTH,
};
pub use trait_impl::Groth16ZkBackend;
pub use verifier::{prove_access, DeonticCrs, ZkAccessVerifier};

/// Errors produced by the deontic ZK-culling engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZkCullingError {
    /// Failed during R1CS constraint synthesis.
    Synthesis(String),
    /// Witness does not satisfy the circuit constraints (false statement).
    UnsatisfiableConstraints,
    /// Failed during Groth16 circuit-specific CRS setup.
    SetupFailed(String),
    /// Failed during Groth16 proof generation.
    ProvingFailed(String),
    /// Groth16 verification encountered an internal error.
    VerificationFailed(String),
    /// Serialization error for keys or proofs.
    Serialization(String),
    /// Deserialization error for keys or proofs.
    Deserialization(String),
    /// Verifier has no loaded verifying key (fail-closed).
    VerifyingKeyNotLoaded,
    /// Loaded verifying or proving key does not match this circuit shape.
    InvalidKey(String),
    /// Proof verified as false for the supplied public statement.
    AccessDenied,
    /// Invalid Merkle tree or proof input.
    InvalidMerkleInput(String),
}

impl fmt::Display for ZkCullingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Synthesis(msg) => write!(f, "R1CS synthesis error: {msg}"),
            Self::UnsatisfiableConstraints => {
                write!(f, "witness does not satisfy deontic access constraints")
            }
            Self::SetupFailed(msg) => write!(f, "Groth16 CRS setup failed: {msg}"),
            Self::ProvingFailed(msg) => write!(f, "Groth16 proving failed: {msg}"),
            Self::VerificationFailed(msg) => write!(f, "Groth16 verification failed: {msg}"),
            Self::Serialization(msg) => write!(f, "serialization failed: {msg}"),
            Self::Deserialization(msg) => write!(f, "deserialization failed: {msg}"),
            Self::VerifyingKeyNotLoaded => write!(f, "verifying key not loaded (fail-closed)"),
            Self::InvalidKey(msg) => write!(f, "invalid Groth16 key: {msg}"),
            Self::AccessDenied => write!(f, "deontic ZK proof rejected"),
            Self::InvalidMerkleInput(msg) => write!(f, "invalid Merkle input: {msg}"),
        }
    }
}

impl std::error::Error for ZkCullingError {}

impl From<ark_relations::gr1cs::SynthesisError> for ZkCullingError {
    fn from(err: ark_relations::gr1cs::SynthesisError) -> Self {
        Self::Synthesis(err.to_string())
    }
}
