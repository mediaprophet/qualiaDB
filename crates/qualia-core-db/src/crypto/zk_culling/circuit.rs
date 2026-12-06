//! Full Groth16 R1CS circuit for deontic access control:
//! Merkle credential inclusion + temporal window (`not_before <= current_time <= not_after`)
//! + sensitivity clearance (`clearance_level >= required_sensitivity`).

use ark_bls12_381::Fr;
use ark_ff::{BigInteger, One, PrimeField, Zero};
use ark_relations::gr1cs::{
    ConstraintSynthesizer, ConstraintSystem, ConstraintSystemRef, LinearCombination,
    SynthesisError, Variable,
};

use super::merkle::{compute_policy_leaf, enforce_hash2, MerkleProof, MERKLE_DEPTH};
use super::ZkCullingError;

/// Bit-width for 64-bit unsigned temporal and sensitivity comparisons.
pub const RANGE_BITS: usize = 64;

/// Concrete private witness for [`DeonticAccessCircuit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeonticAccessWitness {
    pub user_did_commitment: Fr,
    pub role_id: Fr,
    pub action_permission: Fr,
    pub clearance_level: u64,
    pub not_before: u64,
    pub not_after: u64,
    pub merkle_siblings: [Fr; MERKLE_DEPTH],
    pub merkle_path_bits: [bool; MERKLE_DEPTH],
}

impl DeonticAccessWitness {
    /// Construct a witness directly from a credential tuple and a [`MerkleProof`].
    pub fn from_merkle_proof(
        user_did_commitment: Fr,
        role_id: Fr,
        action_permission: Fr,
        clearance_level: u64,
        not_before: u64,
        not_after: u64,
        proof: &MerkleProof,
    ) -> Self {
        Self {
            user_did_commitment,
            role_id,
            action_permission,
            clearance_level,
            not_before,
            not_after,
            merkle_siblings: proof.siblings,
            merkle_path_bits: proof.path_bits,
        }
    }

    /// Compute the Merkle leaf commitment represented by this witness.
    pub fn leaf(&self) -> Fr {
        compute_policy_leaf(
            self.user_did_commitment,
            self.role_id,
            self.action_permission,
            self.clearance_level,
            self.not_before,
            self.not_after,
        )
    }
}

/// Arkworks Groth16 R1CS circuit proving deontic policy credential inclusion,
/// temporal validity, and sensitivity clearance without revealing the holder's
/// DID commitment, role, action, or exact clearance/validity bounds.
#[derive(Clone, Debug)]
pub struct DeonticAccessCircuit {
    // Private witnesses
    pub user_did_commitment: Option<Fr>,
    pub role_id: Option<Fr>,
    pub action_permission: Option<Fr>,
    pub clearance_level: Option<u64>,
    pub not_before: Option<u64>,
    pub not_after: Option<u64>,
    pub merkle_siblings: [Option<Fr>; MERKLE_DEPTH],
    pub merkle_path_bits: [Option<bool>; MERKLE_DEPTH],
    // Public inputs (allocated in exact order: policy_root, current_time, required_sensitivity)
    pub policy_root: Option<Fr>,
    pub current_time: Option<u64>,
    pub required_sensitivity: Option<u64>,
}

impl DeonticAccessCircuit {
    /// Empty shape-only circuit for CRS parameter generation.
    pub fn blank() -> Self {
        Self {
            user_did_commitment: None,
            role_id: None,
            action_permission: None,
            clearance_level: None,
            not_before: None,
            not_after: None,
            merkle_siblings: [None; MERKLE_DEPTH],
            merkle_path_bits: [None; MERKLE_DEPTH],
            policy_root: None,
            current_time: None,
            required_sensitivity: None,
        }
    }

    /// Construct a fully populated circuit instance from witness and public inputs.
    pub fn new(
        witness: DeonticAccessWitness,
        policy_root: Fr,
        current_time: u64,
        required_sensitivity: u64,
    ) -> Self {
        Self {
            user_did_commitment: Some(witness.user_did_commitment),
            role_id: Some(witness.role_id),
            action_permission: Some(witness.action_permission),
            clearance_level: Some(witness.clearance_level),
            not_before: Some(witness.not_before),
            not_after: Some(witness.not_after),
            merkle_siblings: witness.merkle_siblings.map(Some),
            merkle_path_bits: witness.merkle_path_bits.map(Some),
            policy_root: Some(policy_root),
            current_time: Some(current_time),
            required_sensitivity: Some(required_sensitivity),
        }
    }

    /// Synthesize into a standalone constraint system and check whether all constraints
    /// are satisfied by the assigned witness and public inputs.
    pub fn is_satisfied(&self) -> Result<bool, ZkCullingError> {
        let cs = ConstraintSystem::<Fr>::new_ref();
        self.clone().generate_constraints(cs.clone())?;
        Ok(cs.is_satisfied()?)
    }

    /// Public inputs in the canonical circuit allocation order:
    /// `[policy_root, Fr::from(current_time), Fr::from(required_sensitivity)]`.
    pub fn public_inputs(&self) -> Option<[Fr; 3]> {
        Some([
            self.policy_root?,
            Fr::from(self.current_time?),
            Fr::from(self.required_sensitivity?),
        ])
    }
}

#[derive(Clone, Copy)]
struct U64Operand {
    val: Option<u64>,
    var: Variable,
}

fn enforce_u64_bits(
    cs: ConstraintSystemRef<Fr>,
    val: Option<Fr>,
    var: Variable,
) -> Result<(), SynthesisError> {
    let mut recomposition = LinearCombination::<Fr>::zero();
    let mut coeff = Fr::one();
    let two = Fr::from(2u64);

    for i in 0..RANGE_BITS {
        let bit_var = cs.new_witness_variable(|| {
            let field_val = val.ok_or(SynthesisError::AssignmentMissing)?;
            let bits = field_val.into_bigint().to_bits_le();
            if i < bits.len() && bits[i] {
                Ok(Fr::one())
            } else {
                Ok(Fr::zero())
            }
        })?;

        // Enforce bit ∈ {0, 1}.
        cs.enforce_r1cs_constraint(
            || LinearCombination::from(bit_var),
            || LinearCombination::from(bit_var),
            || LinearCombination::from(bit_var),
        )?;

        recomposition = recomposition + (coeff, bit_var);
        coeff *= two;
    }

    cs.enforce_r1cs_constraint(
        || recomposition,
        || LinearCombination::from(Variable::One),
        || LinearCombination::from(var),
    )?;

    Ok(())
}

/// Enforce `big >= small` for 64-bit operands via `diff = big - small ∈ [0, 2^64)`.
fn enforce_geq(
    cs: ConstraintSystemRef<Fr>,
    big: U64Operand,
    small: U64Operand,
) -> Result<(), SynthesisError> {
    let diff_val = match (big.val, small.val) {
        (Some(b), Some(s)) => Some(Fr::from(b) - Fr::from(s)),
        _ => None,
    };
    let diff_var = cs.new_witness_variable(|| diff_val.ok_or(SynthesisError::AssignmentMissing))?;

    // (small + diff) * 1 == big
    cs.enforce_r1cs_constraint(
        || LinearCombination::from(small.var) + diff_var,
        || LinearCombination::from(Variable::One),
        || LinearCombination::from(big.var),
    )?;

    enforce_u64_bits(cs, diff_val, diff_var)
}

impl ConstraintSynthesizer<Fr> for DeonticAccessCircuit {
    fn generate_constraints(self, cs: ConstraintSystemRef<Fr>) -> Result<(), SynthesisError> {
        // 1. Public inputs in exact order: policy_root, current_time, required_sensitivity.
        let root_var =
            cs.new_input_variable(|| self.policy_root.ok_or(SynthesisError::AssignmentMissing))?;
        let current_time_var = cs.new_input_variable(|| {
            self.current_time
                .map(Fr::from)
                .ok_or(SynthesisError::AssignmentMissing)
        })?;
        let req_sens_var = cs.new_input_variable(|| {
            self.required_sensitivity
                .map(Fr::from)
                .ok_or(SynthesisError::AssignmentMissing)
        })?;

        // 2. Private witness variables.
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
        let clearance_var = cs.new_witness_variable(|| {
            self.clearance_level
                .map(Fr::from)
                .ok_or(SynthesisError::AssignmentMissing)
        })?;
        let not_before_var = cs.new_witness_variable(|| {
            self.not_before
                .map(Fr::from)
                .ok_or(SynthesisError::AssignmentMissing)
        })?;
        let not_after_var = cs.new_witness_variable(|| {
            self.not_after
                .map(Fr::from)
                .ok_or(SynthesisError::AssignmentMissing)
        })?;

        // Constrain private numeric witness values to 64 bits so modular wrap-around is impossible.
        enforce_u64_bits(cs.clone(), self.clearance_level.map(Fr::from), clearance_var)?;
        enforce_u64_bits(cs.clone(), self.not_before.map(Fr::from), not_before_var)?;
        enforce_u64_bits(cs.clone(), self.not_after.map(Fr::from), not_after_var)?;

        // 3. Policy leaf commitment.
        let clearance_fr = self.clearance_level.map(Fr::from);
        let not_before_fr = self.not_before.map(Fr::from);
        let not_after_fr = self.not_after.map(Fr::from);

        let (h_did_role_var, h_did_role_val) = enforce_hash2(
            cs.clone(),
            did_var,
            role_var,
            self.user_did_commitment,
            self.role_id,
        )?;
        let (h_act_clr_var, h_act_clr_val) = enforce_hash2(
            cs.clone(),
            action_var,
            clearance_var,
            self.action_permission,
            clearance_fr,
        )?;
        let (h_left_var, h_left_val) = enforce_hash2(
            cs.clone(),
            h_did_role_var,
            h_act_clr_var,
            h_did_role_val,
            h_act_clr_val,
        )?;
        let (h_time_var, h_time_val) = enforce_hash2(
            cs.clone(),
            not_before_var,
            not_after_var,
            not_before_fr,
            not_after_fr,
        )?;
        let (mut cur_var, mut cur_val) =
            enforce_hash2(cs.clone(), h_left_var, h_time_var, h_left_val, h_time_val)?;

        // 4. Merkle inclusion path from leaf to policy_root.
        for level in 0..MERKLE_DEPTH {
            let sib_val = self.merkle_siblings[level];
            let sib_var =
                cs.new_witness_variable(|| sib_val.ok_or(SynthesisError::AssignmentMissing))?;

            let bit_bool = self.merkle_path_bits[level];
            let bit_fr = bit_bool.map(|b| if b { Fr::one() } else { Fr::zero() });
            let bit_var =
                cs.new_witness_variable(|| bit_fr.ok_or(SynthesisError::AssignmentMissing))?;

            // Enforce booleanity: bit * (bit - 1) == 0.
            cs.enforce_r1cs_constraint(
                || LinearCombination::from(bit_var),
                || LinearCombination::from(bit_var) - (Fr::one(), Variable::One),
                || LinearCombination::zero(),
            )?;

            // Algebraic swap:
            //   prod  = bit * (sib - cur)
            //   left  = cur + prod      = cur + bit * (sib - cur)
            //   right = sib - prod      = sib + bit * (cur - sib)
            let prod_val = match (bit_fr, sib_val, cur_val) {
                (Some(b), Some(s), Some(c)) => Some(b * (s - c)),
                _ => None,
            };
            let prod_var =
                cs.new_witness_variable(|| prod_val.ok_or(SynthesisError::AssignmentMissing))?;
            cs.enforce_r1cs_constraint(
                || LinearCombination::from(bit_var),
                || LinearCombination::from(sib_var) - cur_var,
                || LinearCombination::from(prod_var),
            )?;

            let left_val = match (cur_val, prod_val) {
                (Some(c), Some(p)) => Some(c + p),
                _ => None,
            };
            let left_var =
                cs.new_witness_variable(|| left_val.ok_or(SynthesisError::AssignmentMissing))?;
            cs.enforce_r1cs_constraint(
                || LinearCombination::from(cur_var) + prod_var,
                || LinearCombination::from(Variable::One),
                || LinearCombination::from(left_var),
            )?;

            let right_val = match (sib_val, prod_val) {
                (Some(s), Some(p)) => Some(s - p),
                _ => None,
            };
            let right_var =
                cs.new_witness_variable(|| right_val.ok_or(SynthesisError::AssignmentMissing))?;
            cs.enforce_r1cs_constraint(
                || LinearCombination::from(sib_var) - prod_var,
                || LinearCombination::from(Variable::One),
                || LinearCombination::from(right_var),
            )?;

            (cur_var, cur_val) =
                enforce_hash2(cs.clone(), left_var, right_var, left_val, right_val)?;
        }

        // Computed Merkle root must match public policy_root.
        cs.enforce_r1cs_constraint(
            || LinearCombination::from(cur_var),
            || LinearCombination::from(Variable::One),
            || LinearCombination::from(root_var),
        )?;

        // 5. Temporal validity: not_before <= current_time <= not_after.
        let current_time_op = U64Operand {
            val: self.current_time,
            var: current_time_var,
        };
        enforce_geq(
            cs.clone(),
            current_time_op,
            U64Operand {
                val: self.not_before,
                var: not_before_var,
            },
        )?;
        enforce_geq(
            cs.clone(),
            U64Operand {
                val: self.not_after,
                var: not_after_var,
            },
            current_time_op,
        )?;

        // 6. Sensitivity clearance: clearance_level >= required_sensitivity.
        enforce_geq(
            cs,
            U64Operand {
                val: self.clearance_level,
                var: clearance_var,
            },
            U64Operand {
                val: self.required_sensitivity,
                var: req_sens_var,
            },
        )?;

        Ok(())
    }
}
