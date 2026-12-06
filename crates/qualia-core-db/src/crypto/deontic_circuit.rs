// ── Deontic Access Circuit (arkworks) ──────────────────────────────────────
//! Groth16 circuit for zero-knowledge proof verification.
//!
//! Retains the legacy 2-input [`DeonticAccessCircuit`] / [`ZkAccessVerifier`] API used by
//! `specialized_libs::cryptographic_library::proofs` while adding key-loading methods and
//! re-exporting the full Merkle + temporal-window + clearance ZK-culling engine from
//! [`crate::crypto::zk_culling`].

#[cfg(feature = "zk-culling")]
use ark_bls12_381::{Bls12_381, Fr};
#[cfg(feature = "zk-culling")]
use ark_groth16::{
    prepare_verifying_key, Groth16, PreparedVerifyingKey, Proof, ProvingKey, VerifyingKey,
};
#[cfg(feature = "zk-culling")]
use ark_relations::gr1cs::{
    ConstraintSynthesizer, ConstraintSystemRef, LinearCombination, SynthesisError, Variable,
};
#[cfg(feature = "zk-culling")]
use ark_serialize::CanonicalDeserialize;
#[cfg(feature = "zk-culling")]
use ark_snark::SNARK;

#[cfg(feature = "zk-culling")]
pub use crate::crypto::zk_culling::{
    compute_policy_leaf, cull_quins_by_clearance, cull_quins_public_only, cull_quins_with_zk_proof,
    hash2, prove_access, quin_sensitivity, DeonticAccessCircuit as FullDeonticAccessCircuit,
    DeonticAccessWitness, DeonticCrs, MerkleProof, PolicyMerkleTree,
    ZkAccessVerifier as ZkCullingVerifier, ZkCullingError, MAX_MERKLE_LEAVES, MERKLE_DEPTH,
    SENSITIVITY_CLASSIFIED, SENSITIVITY_PUBLIC, SENSITIVITY_RESTRICTED,
};

#[cfg(feature = "zk-culling")]
#[derive(Clone)]
pub struct DeonticAccessCircuit {
    pub user_did_commitment: Option<Fr>,
    pub role_id: Option<Fr>,
    pub action_permission: Option<Fr>,
    pub policy_root: Option<Fr>,
    pub temporal_constraint: Option<Fr>,
}

#[cfg(feature = "zk-culling")]
impl ConstraintSynthesizer<Fr> for DeonticAccessCircuit {
    fn generate_constraints(self, cs: ConstraintSystemRef<Fr>) -> Result<(), SynthesisError> {
        let did_var = cs.new_witness_variable(|| {
            self.user_did_commitment
                .ok_or(SynthesisError::AssignmentMissing)
        })?;
        let role_var =
            cs.new_witness_variable(|| self.role_id.ok_or(SynthesisError::AssignmentMissing))?;
        let action_var = cs.new_witness_variable(|| {
            self.action_permission
                .ok_or(SynthesisError::AssignmentMissing)
        })?;
        let root_var =
            cs.new_input_variable(|| self.policy_root.ok_or(SynthesisError::AssignmentMissing))?;
        let time_var = cs.new_input_variable(|| {
            self.temporal_constraint
                .ok_or(SynthesisError::AssignmentMissing)
        })?;

        // Legacy additive access commitment retained for existing `deontic_access` callers;
        // full Merkle inclusion + temporal window + clearance range checks live in
        // `crate::crypto::zk_culling::DeonticAccessCircuit` (`FullDeonticAccessCircuit`).
        cs.enforce_r1cs_constraint(
            || LinearCombination::from(did_var) + role_var + action_var,
            || LinearCombination::from(Variable::One),
            || LinearCombination::from(root_var),
        )?;
        let _ = time_var;
        Ok(())
    }
}

#[cfg(feature = "zk-culling")]
pub struct ZkAccessVerifier {
    prepared_vk: Option<PreparedVerifyingKey<Bls12_381>>,
}

#[cfg(feature = "zk-culling")]
impl ZkAccessVerifier {
    /// Create a verifier with no key loaded — verification fails closed
    /// until a verifying key is attached.
    pub fn new() -> Self {
        Self { prepared_vk: None }
    }

    /// Create a verifier from a Groth16 verifying key, precomputing its prepared verifying key.
    pub fn from_verifying_key(vk: VerifyingKey<Bls12_381>) -> Self {
        Self {
            prepared_vk: Some(prepare_verifying_key(&vk)),
        }
    }

    /// Load or replace the verifying key on this verifier.
    pub fn load_verifying_key(&mut self, vk: VerifyingKey<Bls12_381>) {
        self.prepared_vk = Some(prepare_verifying_key(&vk));
    }

    /// Deserialize a verifying key from canonical compressed (or uncompressed legacy) bytes.
    pub fn from_verifying_key_bytes(
        bytes: &[u8],
    ) -> Result<Self, crate::fiduciary_crypto::MlDsaError> {
        let vk = VerifyingKey::<Bls12_381>::deserialize_compressed(bytes)
            .or_else(|_| VerifyingKey::<Bls12_381>::deserialize_uncompressed(bytes))
            .map_err(|e| {
                crate::fiduciary_crypto::MlDsaError::SignatureVerificationFailed(e.to_string())
            })?;
        Ok(Self::from_verifying_key(vk))
    }

    /// Verify a Groth16 proof (uncompressed bytes) against `public_inputs`.
    /// Fails closed with `SignatureVerificationFailed` when no verifying
    /// key is loaded.
    pub fn verify_access(
        &self,
        proof: &[u8],
        public_inputs: &[Fr],
    ) -> Result<bool, crate::fiduciary_crypto::MlDsaError> {
        if let Some(ref pvk) = self.prepared_vk {
            if pvk.vk.gamma_abc_g1.len() != public_inputs.len() + 1 {
                return Err(
                    crate::fiduciary_crypto::MlDsaError::SignatureVerificationFailed(format!(
                        "Expected {} public inputs, got {}",
                        pvk.vk.gamma_abc_g1.len().saturating_sub(1),
                        public_inputs.len()
                    )),
                );
            }
            let parsed_proof =
                Proof::<Bls12_381>::deserialize_uncompressed(&mut &*proof).map_err(|e| {
                    crate::fiduciary_crypto::MlDsaError::SignatureVerificationFailed(e.to_string())
                })?;
            Groth16::<Bls12_381>::verify_with_processed_vk(pvk, public_inputs, &parsed_proof)
                .map_err(|e| {
                    crate::fiduciary_crypto::MlDsaError::SignatureVerificationFailed(e.to_string())
                })
        } else {
            Err(
                crate::fiduciary_crypto::MlDsaError::SignatureVerificationFailed(
                    "Verifying key not loaded".to_string(),
                ),
            )
        }
    }
}

#[cfg(feature = "zk-culling")]
impl Default for ZkAccessVerifier {
    fn default() -> Self {
        Self::new()
    }
}

/// Run the Groth16 circuit-specific trusted setup for
/// `DeonticAccessCircuit` over BLS12-381, returning the (proving key,
/// verifying key) pair.
#[cfg(feature = "zk-culling")]
pub fn generate_deontic_crs() -> Result<(ProvingKey<Bls12_381>, VerifyingKey<Bls12_381>), String> {
    let circuit = DeonticAccessCircuit {
        user_did_commitment: None,
        role_id: None,
        action_permission: None,
        policy_root: None,
        temporal_constraint: None,
    };
    let mut rng = crate::zk_proofs::zk_secure_rng();
    Groth16::<Bls12_381>::circuit_specific_setup(circuit, &mut rng)
        .map_err(|e| format!("Failed to generate parameters: {e}"))
}

#[cfg(test)]
#[cfg(feature = "zk-culling")]
mod tests {
    use super::*;
    use ark_serialize::CanonicalSerialize;

    #[test]
    fn test_circuit_setup() {
        assert!(generate_deontic_crs().is_ok());
    }

    #[test]
    fn test_deontic_proof_roundtrip_and_soundness() {
        use ark_ff::UniformRand;
        let mut rng = crate::zk_proofs::zk_secure_rng();
        let (pk, vk) = generate_deontic_crs().unwrap();

        // A satisfying credential: did + role + action == policy_root.
        let did = Fr::rand(&mut rng);
        let role = Fr::rand(&mut rng);
        let action = Fr::rand(&mut rng);
        let policy_root = did + role + action;
        let temporal = Fr::from(1_700_000_000u64);

        let circuit = DeonticAccessCircuit {
            user_did_commitment: Some(did),
            role_id: Some(role),
            action_permission: Some(action),
            policy_root: Some(policy_root),
            temporal_constraint: Some(temporal),
        };
        let proof = Groth16::<Bls12_381>::prove(&pk, circuit, &mut rng).unwrap();

        // Valid: the public inputs match the proven relation.
        assert!(
            Groth16::<Bls12_381>::verify(&vk, &[policy_root, temporal], &proof).unwrap(),
            "a satisfying deontic access proof must verify"
        );

        // Soundness: a falsified policy_root must be rejected.
        assert!(
            !Groth16::<Bls12_381>::verify(&vk, &[policy_root + Fr::from(1u64), temporal], &proof)
                .unwrap(),
            "the proof must NOT verify against a falsified policy_root"
        );

        // Legacy ZkAccessVerifier key-loading & fail-closed checks.
        let mut proof_bytes = Vec::new();
        proof.serialize_uncompressed(&mut proof_bytes).unwrap();

        let mut verifier = ZkAccessVerifier::new();
        assert!(verifier
            .verify_access(&proof_bytes, &[policy_root, temporal])
            .is_err());

        verifier.load_verifying_key(vk.clone());
        assert!(verifier
            .verify_access(&proof_bytes, &[policy_root, temporal])
            .unwrap());
        assert!(!verifier
            .verify_access(&proof_bytes, &[policy_root + Fr::from(1u64), temporal])
            .unwrap());

        let mut vk_bytes = Vec::new();
        vk.serialize_compressed(&mut vk_bytes).unwrap();
        let bytes_verifier = ZkAccessVerifier::from_verifying_key_bytes(&vk_bytes).unwrap();
        assert!(bytes_verifier
            .verify_access(&proof_bytes, &[policy_root, temporal])
            .unwrap());
    }
}
