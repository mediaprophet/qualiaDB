//! R1CS-friendly width-3 Poseidon algebraic 2-to-1 hash and depth-8 policy Merkle tree
//! over BLS12-381 `Fr`.
//!
//! Parameters (`t = 3`, `alpha = 5`, `R_F = 8`, `R_P = 57`) target 128-bit security over the
//! 255-bit BLS12-381 scalar field (`gcd(5, r - 1) == 1` so `x -> x^5` is bijective).
//! Round constants and the capacity domain tag `IV` are deterministically derived via SHA-256,
//! and the linear layer uses a `3x3` Cauchy MDS matrix `M[i][j] = (i + j + 3)^(-1) mod r`.

use std::sync::OnceLock;

use ark_bls12_381::Fr;
use ark_ff::{Field, PrimeField, Zero};
use ark_relations::gr1cs::{ConstraintSystemRef, LinearCombination, SynthesisError, Variable};
use sha2::{Digest, Sha256};

use super::ZkCullingError;

/// Fixed depth of the policy Merkle tree (`2^8 = 256` leaves per policy root).
pub const MERKLE_DEPTH: usize = 8;

/// Maximum number of leaves supported by [`PolicyMerkleTree`].
pub const MAX_MERKLE_LEAVES: usize = 1 << MERKLE_DEPTH;

/// Poseidon sponge state width (`rate = 2`, `capacity = 1`).
pub const POSEIDON_WIDTH: usize = 3;

/// Number of full S-box rounds (`4` before + `4` after partial rounds).
pub const POSEIDON_FULL_ROUNDS: usize = 8;

/// Number of partial S-box rounds (128-bit security for `t = 3`, `alpha = 5`, `log2(r) ≈ 255`).
pub const POSEIDON_PARTIAL_ROUNDS: usize = 57;

const TOTAL_ROUNDS: usize = POSEIDON_FULL_ROUNDS + POSEIDON_PARTIAL_ROUNDS;

struct PoseidonParams {
    iv: Fr,
    round_constants: [[Fr; POSEIDON_WIDTH]; TOTAL_ROUNDS],
    mds: [[Fr; POSEIDON_WIDTH]; POSEIDON_WIDTH],
}

static POSEIDON_PARAMS: OnceLock<PoseidonParams> = OnceLock::new();

fn derive_domain_fr(tag: &[u8], round: Option<u64>, lane: Option<u64>) -> Fr {
    let mut wide = [0u8; 64];
    for (block_idx, chunk) in wide.chunks_exact_mut(32).enumerate() {
        let mut hasher = Sha256::new();
        hasher.update(tag);
        if let Some(r) = round {
            hasher.update(r.to_le_bytes());
        }
        if let Some(l) = lane {
            hasher.update(l.to_le_bytes());
        }
        hasher.update([block_idx as u8]);
        chunk.copy_from_slice(&hasher.finalize());
    }
    Fr::from_le_bytes_mod_order(&wide)
}

fn poseidon_params() -> &'static PoseidonParams {
    POSEIDON_PARAMS.get_or_init(|| {
        let iv = derive_domain_fr(b"qualia:zk_culling:poseidon_iv:v1", None, None);

        let mut round_constants = [[Fr::zero(); POSEIDON_WIDTH]; TOTAL_ROUNDS];
        for (r, row) in round_constants.iter_mut().enumerate() {
            for (l, slot) in row.iter_mut().enumerate() {
                *slot = derive_domain_fr(
                    b"qualia:zk_culling:poseidon_rc:v1",
                    Some(r as u64),
                    Some(l as u64),
                );
            }
        }

        // Cauchy MDS matrix M[i][j] = 1 / (x_i + y_j) with x = [0, 1, 2], y = [3, 4, 5].
        let mut mds = [[Fr::zero(); POSEIDON_WIDTH]; POSEIDON_WIDTH];
        for i in 0..POSEIDON_WIDTH {
            for j in 0..POSEIDON_WIDTH {
                let denom = Fr::from((i + j + POSEIDON_WIDTH) as u64);
                mds[i][j] = denom.inverse().expect("Cauchy denominator is non-zero mod r");
            }
        }

        PoseidonParams {
            iv,
            round_constants,
            mds,
        }
    })
}

/// Expose the Cauchy MDS matrix (used in unit tests to verify all subdeterminants are non-zero).
#[cfg(test)]
pub(crate) fn mds_matrix() -> [[Fr; POSEIDON_WIDTH]; POSEIDON_WIDTH] {
    poseidon_params().mds
}

#[inline]
fn sbox5(x: Fr) -> Fr {
    let x2 = x.square();
    let x4 = x2.square();
    x4 * x
}

/// Collision-resistant algebraic 2-to-1 Poseidon hash over BLS12-381 `Fr`.
///
/// Evaluates the width-3 permutation on `[a, b, IV]` and returns `state[0]`.
pub fn hash2(a: Fr, b: Fr) -> Fr {
    let params = poseidon_params();
    let half_full = POSEIDON_FULL_ROUNDS / 2;
    let mut state = [a, b, params.iv];

    for r in 0..TOTAL_ROUNDS {
        for (lane, rc) in state.iter_mut().zip(params.round_constants[r].iter()) {
            *lane += rc;
        }

        let is_full = r < half_full || r >= half_full + POSEIDON_PARTIAL_ROUNDS;
        if is_full {
            for lane in &mut state {
                *lane = sbox5(*lane);
            }
        } else {
            state[0] = sbox5(state[0]);
        }

        let mut next = [Fr::zero(); POSEIDON_WIDTH];
        for (i, row) in params.mds.iter().enumerate() {
            let mut acc = Fr::zero();
            for (coeff, s) in row.iter().zip(state.iter()) {
                acc += *coeff * s;
            }
            next[i] = acc;
        }
        state = next;
    }

    state[0]
}

/// Compute the canonical policy credential Merkle leaf:
/// `hash2(hash2(hash2(did, role), hash2(action, clearance)), hash2(not_before, not_after))`.
pub fn compute_policy_leaf(
    user_did_commitment: Fr,
    role_id: Fr,
    action_permission: Fr,
    clearance_level: u64,
    not_before: u64,
    not_after: u64,
) -> Fr {
    let h_did_role = hash2(user_did_commitment, role_id);
    let h_action_clearance = hash2(action_permission, Fr::from(clearance_level));
    let h_left = hash2(h_did_role, h_action_clearance);
    let h_time = hash2(Fr::from(not_before), Fr::from(not_after));
    hash2(h_left, h_time)
}

fn enforce_sbox5(
    cs: ConstraintSystemRef<Fr>,
    x_lc: LinearCombination<Fr>,
    x_val: Option<Fr>,
) -> Result<(Variable, Option<Fr>), SynthesisError> {
    let x2_val = x_val.map(|v| v.square());
    let x2_var = cs.new_witness_variable(|| x2_val.ok_or(SynthesisError::AssignmentMissing))?;
    cs.enforce_r1cs_constraint(
        || x_lc.clone(),
        || x_lc.clone(),
        || LinearCombination::from(x2_var),
    )?;

    let x4_val = x2_val.map(|v| v.square());
    let x4_var = cs.new_witness_variable(|| x4_val.ok_or(SynthesisError::AssignmentMissing))?;
    cs.enforce_r1cs_constraint(
        || LinearCombination::from(x2_var),
        || LinearCombination::from(x2_var),
        || LinearCombination::from(x4_var),
    )?;

    let x5_val = match (x4_val, x_val) {
        (Some(v4), Some(v1)) => Some(v4 * v1),
        _ => None,
    };
    let x5_var = cs.new_witness_variable(|| x5_val.ok_or(SynthesisError::AssignmentMissing))?;
    cs.enforce_r1cs_constraint(
        || LinearCombination::from(x4_var),
        || x_lc,
        || LinearCombination::from(x5_var),
    )?;

    Ok((x5_var, x5_val))
}

/// R1CS gadget enforcing `out == hash2(a, b)` in the constraint system.
pub fn enforce_hash2(
    cs: ConstraintSystemRef<Fr>,
    a: Variable,
    b: Variable,
    a_val: Option<Fr>,
    b_val: Option<Fr>,
) -> Result<(Variable, Option<Fr>), SynthesisError> {
    let params = poseidon_params();
    let half_full = POSEIDON_FULL_ROUNDS / 2;

    let mut lcs = [
        LinearCombination::from(a),
        LinearCombination::from(b),
        LinearCombination::from((params.iv, Variable::One)),
    ];
    let mut vals = [a_val, b_val, Some(params.iv)];

    for r in 0..TOTAL_ROUNDS {
        for k in 0..POSEIDON_WIDTH {
            let rc = params.round_constants[r][k];
            lcs[k] = lcs[k].clone() + (rc, Variable::One);
            vals[k] = vals[k].map(|v| v + rc);
        }

        let is_full = r < half_full || r >= half_full + POSEIDON_PARTIAL_ROUNDS;
        if is_full {
            for k in 0..POSEIDON_WIDTH {
                let (v, fv) = enforce_sbox5(cs.clone(), lcs[k].clone(), vals[k])?;
                lcs[k] = LinearCombination::from(v);
                vals[k] = fv;
            }
        } else {
            let (v0, fv0) = enforce_sbox5(cs.clone(), lcs[0].clone(), vals[0])?;
            lcs[0] = LinearCombination::from(v0);
            vals[0] = fv0;
        }

        let mut next_lcs = [
            LinearCombination::zero(),
            LinearCombination::zero(),
            LinearCombination::zero(),
        ];
        let mut next_vals = [None; POSEIDON_WIDTH];

        for i in 0..POSEIDON_WIDTH {
            let mut lc_acc = LinearCombination::zero();
            let mut val_acc = Some(Fr::zero());
            for j in 0..POSEIDON_WIDTH {
                let coeff = params.mds[i][j];
                lc_acc = lc_acc + (&lcs[j] * coeff);
                val_acc = match (val_acc, vals[j]) {
                    (Some(acc), Some(v)) => Some(acc + coeff * v),
                    _ => None,
                };
            }
            next_lcs[i] = lc_acc;
            next_vals[i] = val_acc;
        }

        // Periodically condense partial-round linear combinations to keep R1CS rows bounded.
        if !is_full && (r + 1) % 16 == 0 {
            for k in 1..POSEIDON_WIDTH {
                let val_k = next_vals[k];
                let condensed =
                    cs.new_witness_variable(|| val_k.ok_or(SynthesisError::AssignmentMissing))?;
                cs.enforce_r1cs_constraint(
                    || next_lcs[k].clone(),
                    || LinearCombination::from(Variable::One),
                    || LinearCombination::from(condensed),
                )?;
                next_lcs[k] = LinearCombination::from(condensed);
            }
        }

        lcs = next_lcs;
        vals = next_vals;
    }

    let out_val = vals[0];
    let out_var = cs.new_witness_variable(|| out_val.ok_or(SynthesisError::AssignmentMissing))?;
    cs.enforce_r1cs_constraint(
        || lcs[0].clone(),
        || LinearCombination::from(Variable::One),
        || LinearCombination::from(out_var),
    )?;

    Ok((out_var, out_val))
}

/// Merkle authentication path of depth [`MERKLE_DEPTH`] from leaf to root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MerkleProof {
    /// Sibling hashes at each tree level from leaf (`0`) to root-adjacent (`MERKLE_DEPTH - 1`).
    pub siblings: [Fr; MERKLE_DEPTH],
    /// Position bits: `false` when the current node is the left child, `true` when right.
    pub path_bits: [bool; MERKLE_DEPTH],
}

impl MerkleProof {
    /// Recompute the Merkle root implied by `leaf` and this authentication path.
    pub fn compute_root(&self, leaf: Fr) -> Fr {
        let mut cur = leaf;
        for (sib, is_right) in self.siblings.iter().zip(self.path_bits.iter()) {
            let (left, right) = if *is_right { (sib, &cur) } else { (&cur, sib) };
            cur = hash2(*left, *right);
        }
        cur
    }

    /// Return `true` iff `leaf` hashes along this path to `expected_root`.
    pub fn verify(&self, leaf: Fr, expected_root: Fr) -> bool {
        self.compute_root(leaf) == expected_root
    }
}

/// Fixed-depth (`MERKLE_DEPTH = 8`, 256-leaf) Merkle accumulator for deontic policy roots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyMerkleTree {
    levels: Vec<Vec<Fr>>,
    leaf_count: usize,
}

impl PolicyMerkleTree {
    /// Build a policy Merkle tree from up to [`MAX_MERKLE_LEAVES`] leaves, padding
    /// unused slots with `Fr::zero()`. Fails if `leaves.len() > MAX_MERKLE_LEAVES`.
    pub fn try_new(leaves: &[Fr]) -> Result<Self, ZkCullingError> {
        if leaves.len() > MAX_MERKLE_LEAVES {
            return Err(ZkCullingError::InvalidMerkleInput(format!(
                "leaf count {} exceeds MAX_MERKLE_LEAVES ({})",
                leaves.len(),
                MAX_MERKLE_LEAVES
            )));
        }

        let mut levels = Vec::with_capacity(MERKLE_DEPTH + 1);
        let mut base = vec![Fr::zero(); MAX_MERKLE_LEAVES];
        base[..leaves.len()].copy_from_slice(leaves);
        levels.push(base);

        for depth in 0..MERKLE_DEPTH {
            let prev = &levels[depth];
            let mut next = Vec::with_capacity(prev.len() / 2);
            for pair in prev.chunks_exact(2) {
                next.push(hash2(pair[0], pair[1]));
            }
            levels.push(next);
        }

        Ok(Self {
            levels,
            leaf_count: leaves.len(),
        })
    }

    /// Build a policy Merkle tree from up to [`MAX_MERKLE_LEAVES`] leaves.
    ///
    /// # Panics
    /// Panics if `leaves.len() > MAX_MERKLE_LEAVES`. Use [`Self::try_new`] for fallible construction.
    pub fn new(leaves: &[Fr]) -> Self {
        Self::try_new(leaves).expect("PolicyMerkleTree leaf count must not exceed MAX_MERKLE_LEAVES")
    }

    /// Return the 255-bit BLS12-381 scalar Merkle root.
    pub fn root(&self) -> Fr {
        self.levels[MERKLE_DEPTH][0]
    }

    /// Number of explicitly populated leaves in this tree.
    pub fn leaf_count(&self) -> usize {
        self.leaf_count
    }

    /// Generate an inclusion proof for populated leaf `index`, or `None` if out of range.
    pub fn proof(&self, index: usize) -> Option<MerkleProof> {
        if index >= self.leaf_count {
            return None;
        }

        let mut siblings = [Fr::zero(); MERKLE_DEPTH];
        let mut path_bits = [false; MERKLE_DEPTH];
        let mut idx = index;

        for level in 0..MERKLE_DEPTH {
            let is_right = (idx & 1) == 1;
            path_bits[level] = is_right;
            siblings[level] = self.levels[level][idx ^ 1];
            idx >>= 1;
        }

        Some(MerkleProof {
            siblings,
            path_bits,
        })
    }
}
