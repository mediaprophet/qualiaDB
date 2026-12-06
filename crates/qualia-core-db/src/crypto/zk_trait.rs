//! Backend-agnostic Zero-Knowledge proof traits shared across classical pairing-based
//! (`crypto::zk_culling` Groth16, `crypto::zk_predicates`) and transparent post-quantum
//! (`crypto::zk_pq` FRI/STARK) backends.
//!
//! Allows deontic culling and range/threshold predicates to migrate seamlessly off
//! BLS12-381 pairings without modifying callers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

/// Uniform zero-knowledge proof backend interface (setup, prove, verify).
pub trait ZkBackend {
    type ProvingKey;
    type VerifyingKey;
    type Statement;
    type Witness;
    type Proof;
    type Error: core::fmt::Debug;

    /// Generates (or derives transparently) proving and verifying parameters.
    fn setup_params(&self) -> Result<(Self::ProvingKey, Self::VerifyingKey), Self::Error>;

    /// Proves that `witness` satisfies `statement`, failing closed if unsatisfiable.
    fn prove(
        &self,
        pk: &Self::ProvingKey,
        witness: &Self::Witness,
        statement: &Self::Statement,
    ) -> Result<Self::Proof, Self::Error>;

    /// Verifies `proof` against `vk` and public `statement`.
    fn verify(
        &self,
        vk: &Self::VerifyingKey,
        statement: &Self::Statement,
        proof: &Self::Proof,
    ) -> Result<bool, Self::Error>;
}

/// Convenience prover sub-trait automatically implemented for every [`ZkBackend`].
pub trait ZkProver: ZkBackend {
    fn prove_statement(
        &self,
        pk: &Self::ProvingKey,
        witness: &Self::Witness,
        statement: &Self::Statement,
    ) -> Result<Self::Proof, Self::Error> {
        self.prove(pk, witness, statement)
    }
}

impl<B: ZkBackend> ZkProver for B {}

/// Convenience verifier sub-trait automatically implemented for every [`ZkBackend`].
pub trait ZkVerifier: ZkBackend {
    fn verify_statement(
        &self,
        vk: &Self::VerifyingKey,
        statement: &Self::Statement,
        proof: &Self::Proof,
    ) -> Result<bool, Self::Error> {
        self.verify(vk, statement, proof)
    }
}

impl<B: ZkBackend> ZkVerifier for B {}

/// Public threshold predicate statement: secret `value >= threshold`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZkThresholdStatement {
    pub threshold: u64,
}

/// Public range predicate statement: secret `lo <= value <= hi`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZkRangeStatement {
    pub lo: u64,
    pub hi: u64,
}

/// Backend-agnostic ZK predicate (threshold & range) interface.
pub trait ZkPredicateBackend {
    type Proof;
    type Error: core::fmt::Debug;

    /// Proves private `value >= stmt.threshold`. Fails closed when `value < stmt.threshold`.
    fn prove_threshold(
        &self,
        value: u64,
        stmt: ZkThresholdStatement,
    ) -> Result<Self::Proof, Self::Error>;

    /// Verifies a threshold proof against public `stmt`.
    fn verify_threshold(&self, proof: &Self::Proof, stmt: ZkThresholdStatement) -> bool;

    /// Proves private `stmt.lo <= value <= stmt.hi`. Fails closed when outside bounds or `lo > hi`.
    fn prove_range(&self, value: u64, stmt: ZkRangeStatement) -> Result<Self::Proof, Self::Error>;

    /// Verifies a range proof against public `stmt`.
    fn verify_range(&self, proof: &Self::Proof, stmt: ZkRangeStatement) -> bool;
}

/// Groth16-compatible public deontic statement when `zk-culling` is enabled.
#[cfg(feature = "zk-culling")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZkDeonticStatement {
    pub policy_root: ark_bls12_381::Fr,
    pub current_time: u64,
    pub required_sensitivity: u8,
}

/// Groth16-compatible private deontic witness wrapper when `zk-culling` is enabled.
#[cfg(feature = "zk-culling")]
#[derive(Clone)]
pub struct ZkDeonticWitness {
    pub inner: crate::crypto::zk_culling::DeonticAccessWitness,
}

#[cfg(feature = "zk-culling")]
impl From<crate::crypto::zk_culling::DeonticAccessWitness> for ZkDeonticWitness {
    fn from(inner: crate::crypto::zk_culling::DeonticAccessWitness) -> Self {
        Self { inner }
    }
}
