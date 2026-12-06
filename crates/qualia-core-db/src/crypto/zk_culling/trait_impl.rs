//! `ZkBackend` trait adapter for Arkworks Groth16 (`crypto::zk_culling`), enabling
//! uniform caller code across classical Groth16 and transparent post-quantum `zk_pq`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use ark_bls12_381::Bls12_381;
use ark_groth16::ProvingKey;

use super::verifier::{prove_access, DeonticCrs, ZkAccessVerifier};
use super::ZkCullingError;
use crate::crypto::zk_trait::{ZkBackend, ZkDeonticStatement, ZkDeonticWitness};

/// Arkworks BLS12-381 Groth16 backend implementing the shared [`ZkBackend`] trait.
#[derive(Clone, Copy, Debug, Default)]
pub struct Groth16ZkBackend;

impl Groth16ZkBackend {
    #[inline]
    pub const fn new() -> Self {
        Self
    }
}

impl ZkBackend for Groth16ZkBackend {
    type ProvingKey = ProvingKey<Bls12_381>;
    type VerifyingKey = ZkAccessVerifier;
    type Statement = ZkDeonticStatement;
    type Witness = ZkDeonticWitness;
    type Proof = Vec<u8>;
    type Error = ZkCullingError;

    fn setup_params(&self) -> Result<(Self::ProvingKey, Self::VerifyingKey), Self::Error> {
        let crs = DeonticCrs::generate()?;
        let vk = crs.verifier();
        Ok((crs.pk, vk))
    }

    fn prove(
        &self,
        pk: &Self::ProvingKey,
        witness: &Self::Witness,
        statement: &Self::Statement,
    ) -> Result<Self::Proof, Self::Error> {
        prove_access(
            pk,
            &witness.inner,
            statement.policy_root,
            statement.current_time,
            statement.required_sensitivity as u64,
        )
    }

    fn verify(
        &self,
        vk: &Self::VerifyingKey,
        statement: &Self::Statement,
        proof: &Self::Proof,
    ) -> Result<bool, Self::Error> {
        vk.verify_access(
            proof,
            statement.policy_root,
            statement.current_time,
            statement.required_sensitivity as u64,
        )
    }
}
