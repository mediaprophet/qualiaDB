//! Pinned Groth16 CRS, compressed proof generation, and prepared-VK verifier
//! for the full deontic access circuit.

use ark_bls12_381::{Bls12_381, Fr};
use ark_groth16::{
    prepare_verifying_key, Groth16, PreparedVerifyingKey, Proof, ProvingKey, VerifyingKey,
};
use ark_serialize::{CanonicalDeserialize, CanonicalSerialize};
use ark_snark::SNARK;

use super::circuit::{DeonticAccessCircuit, DeonticAccessWitness};
use super::ZkCullingError;

const EXPECTED_PUBLIC_INPUTS: usize = 3;

/// Pinned Groth16 Common Reference String `(pk, vk)` for [`DeonticAccessCircuit`].
#[derive(Clone, Debug)]
pub struct DeonticCrs {
    pub pk: ProvingKey<Bls12_381>,
    pub vk: VerifyingKey<Bls12_381>,
}

impl DeonticCrs {
    /// Run circuit-specific Groth16 setup for [`DeonticAccessCircuit`].
    pub fn generate() -> Result<Self, ZkCullingError> {
        let mut rng = crate::zk_proofs::zk_secure_rng();
        let (pk, vk) =
            Groth16::<Bls12_381>::circuit_specific_setup(DeonticAccessCircuit::blank(), &mut rng)
                .map_err(|e| ZkCullingError::SetupFailed(e.to_string()))?;
        Ok(Self { pk, vk })
    }

    /// Serialize the proving key in canonical compressed form.
    pub fn pk_bytes(&self) -> Result<Vec<u8>, ZkCullingError> {
        let mut bytes = Vec::new();
        self.pk
            .serialize_compressed(&mut bytes)
            .map_err(|e| ZkCullingError::Serialization(e.to_string()))?;
        Ok(bytes)
    }

    /// Serialize the verifying key in canonical compressed form.
    pub fn vk_bytes(&self) -> Result<Vec<u8>, ZkCullingError> {
        let mut bytes = Vec::new();
        self.vk
            .serialize_compressed(&mut bytes)
            .map_err(|e| ZkCullingError::Serialization(e.to_string()))?;
        Ok(bytes)
    }

    /// Deserialize a pinned CRS from canonical compressed proving and verifying key bytes.
    pub fn from_bytes(pk_bytes: &[u8], vk_bytes: &[u8]) -> Result<Self, ZkCullingError> {
        let pk = ProvingKey::<Bls12_381>::deserialize_compressed(pk_bytes)
            .map_err(|e| ZkCullingError::Deserialization(e.to_string()))?;
        let vk = VerifyingKey::<Bls12_381>::deserialize_compressed(vk_bytes)
            .map_err(|e| ZkCullingError::Deserialization(e.to_string()))?;

        if vk.gamma_abc_g1.len() != EXPECTED_PUBLIC_INPUTS + 1 {
            return Err(ZkCullingError::InvalidKey(format!(
                "expected {} gamma_abc_g1 elements, got {}",
                EXPECTED_PUBLIC_INPUTS + 1,
                vk.gamma_abc_g1.len()
            )));
        }
        if pk.vk != vk {
            return Err(ZkCullingError::InvalidKey(
                "proving key verifying-key header does not match supplied verifying key"
                    .to_string(),
            ));
        }

        Ok(Self { pk, vk })
    }

    /// Construct a [`ZkAccessVerifier`] preloaded with this CRS's prepared verifying key.
    pub fn verifier(&self) -> ZkAccessVerifier {
        ZkAccessVerifier::from_verifying_key(self.vk.clone())
    }
}

/// Generate a compressed Groth16 proof for `witness` under `pk` and the public statement
/// `(policy_root, current_time, required_sensitivity)`.
///
/// Runs a full R1CS satisfiability pre-check before invoking `Groth16::prove` so that
/// unsatisfiable witnesses cleanly return `Err(ZkCullingError::UnsatisfiableConstraints)`
/// in both debug and release builds.
pub fn prove_access(
    pk: &ProvingKey<Bls12_381>,
    witness: &DeonticAccessWitness,
    policy_root: Fr,
    current_time: u64,
    required_sensitivity: u64,
) -> Result<Vec<u8>, ZkCullingError> {
    if pk.vk.gamma_abc_g1.len() != EXPECTED_PUBLIC_INPUTS + 1 {
        return Err(ZkCullingError::InvalidKey(format!(
            "expected proving key with {} public inputs, got {}",
            EXPECTED_PUBLIC_INPUTS,
            pk.vk.gamma_abc_g1.len().saturating_sub(1)
        )));
    }

    let circuit =
        DeonticAccessCircuit::new(witness.clone(), policy_root, current_time, required_sensitivity);

    if !circuit.is_satisfied()? {
        return Err(ZkCullingError::UnsatisfiableConstraints);
    }

    let mut rng = crate::zk_proofs::zk_secure_rng();
    let proof = Groth16::<Bls12_381>::prove(pk, circuit, &mut rng)
        .map_err(|e| ZkCullingError::ProvingFailed(e.to_string()))?;

    let mut proof_bytes = Vec::new();
    proof
        .serialize_compressed(&mut proof_bytes)
        .map_err(|e| ZkCullingError::Serialization(e.to_string()))?;
    Ok(proof_bytes)
}

/// Groth16 verifier for deontic ZK-culling proofs using a precomputed
/// [`PreparedVerifyingKey<Bls12_381>`].
///
/// Fails closed (`Err(ZkCullingError::VerifyingKeyNotLoaded)`) until a verifying key is loaded.
#[derive(Clone, Debug)]
pub struct ZkAccessVerifier {
    pvk: Option<PreparedVerifyingKey<Bls12_381>>,
}

impl ZkAccessVerifier {
    /// Create a fail-closed verifier with no verifying key loaded.
    pub fn new() -> Self {
        Self { pvk: None }
    }

    /// Create a verifier from a Groth16 verifying key, precomputing its [`PreparedVerifyingKey`].
    pub fn from_verifying_key(vk: VerifyingKey<Bls12_381>) -> Self {
        Self {
            pvk: Some(prepare_verifying_key(&vk)),
        }
    }

    /// Deserialize a canonical compressed verifying key and precompute its [`PreparedVerifyingKey`].
    pub fn from_verifying_key_bytes(bytes: &[u8]) -> Result<Self, ZkCullingError> {
        let vk = VerifyingKey::<Bls12_381>::deserialize_compressed(bytes)
            .map_err(|e| ZkCullingError::Deserialization(e.to_string()))?;
        if vk.gamma_abc_g1.len() != EXPECTED_PUBLIC_INPUTS + 1 {
            return Err(ZkCullingError::InvalidKey(format!(
                "expected {} gamma_abc_g1 elements, got {}",
                EXPECTED_PUBLIC_INPUTS + 1,
                vk.gamma_abc_g1.len()
            )));
        }
        Ok(Self::from_verifying_key(vk))
    }

    /// Load or replace the verifying key and precompute its [`PreparedVerifyingKey`].
    pub fn load_verifying_key(&mut self, vk: VerifyingKey<Bls12_381>) {
        self.pvk = Some(prepare_verifying_key(&vk));
    }

    /// Return `true` if a verifying key is currently loaded.
    pub fn has_verifying_key(&self) -> bool {
        self.pvk.is_some()
    }

    /// Verify compressed Groth16 `proof_bytes` against `(policy_root, current_time, required_sensitivity)`.
    ///
    /// Fails closed if no verifying key is loaded or if the verifying key's input count does
    /// not match the 3-input [`DeonticAccessCircuit`] statement.
    pub fn verify_access(
        &self,
        proof_bytes: &[u8],
        policy_root: Fr,
        current_time: u64,
        required_sensitivity: u64,
    ) -> Result<bool, ZkCullingError> {
        let pvk = self
            .pvk
            .as_ref()
            .ok_or(ZkCullingError::VerifyingKeyNotLoaded)?;

        if pvk.vk.gamma_abc_g1.len() != EXPECTED_PUBLIC_INPUTS + 1 {
            return Err(ZkCullingError::InvalidKey(format!(
                "verifying key expects {} public inputs, circuit supplies {}",
                pvk.vk.gamma_abc_g1.len().saturating_sub(1),
                EXPECTED_PUBLIC_INPUTS
            )));
        }

        let proof = Proof::<Bls12_381>::deserialize_compressed(proof_bytes)
            .map_err(|e| ZkCullingError::Deserialization(e.to_string()))?;

        let public_inputs = [
            policy_root,
            Fr::from(current_time),
            Fr::from(required_sensitivity),
        ];

        Groth16::<Bls12_381>::verify_with_processed_vk(pvk, &public_inputs, &proof)
            .map_err(|e| ZkCullingError::VerificationFailed(e.to_string()))
    }
}

impl Default for ZkAccessVerifier {
    fn default() -> Self {
        Self::new()
    }
}
