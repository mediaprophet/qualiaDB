//! Transparent Post-Quantum Deontic Culling Backend (`PqZkBackend`) implementing
//! [`crate::crypto::zk_trait::ZkBackend`] and Tier-1 zero-heap `NQuin` filtering.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use subtle::ConstantTimeEq;

use super::stark::{gl_add, prove_stark, verify_stark_zero_heap, GOLDILOCKS_P, TRACE_LEN};
use crate::crypto::network::entropy::fill_os;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::zk_trait::ZkBackend;
use crate::NQuin;

const DEONTIC_DOMAIN: &[u8] = b"qualia:zk-pq:deontic-culling:v1";
const POLICY_LEAF_DOMAIN: &str = "qualia:zk-pq:policy-leaf:v1";
const POLICY_NODE_DOMAIN: &str = "qualia:zk-pq:policy-node:v1";

/// Transparent proving parameters (zero trusted setup — derived deterministically from public seed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PqZkProvingKey {
    pub vk_id: [u8; 32],
}

/// Transparent verifying parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PqZkVerifyingKey {
    pub vk_id: [u8; 32],
}

/// Public statement for PQ deontic access control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PqDeonticStatement {
    pub policy_root: [u8; 32],
    pub current_time: u64,
    pub required_sensitivity: u8,
}

/// Merkle authentication proof over BLAKE3 policy leaves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PqMerkleProof {
    pub siblings: Vec<([u8; 32], bool)>,
}

/// Private witness for PQ deontic access control.
#[derive(Clone, Debug)]
pub struct PqDeonticWitness {
    pub agent_did: u64,
    pub role: u64,
    pub action: u64,
    pub clearance: u8,
    pub not_before: u64,
    pub not_after: u64,
    pub merkle_proof: PqMerkleProof,
}

impl PqDeonticWitness {
    /// Computes the BLAKE3 policy leaf commitment for `(did, role, action, clearance, not_before, not_after)`.
    pub fn leaf_commitment(
        agent_did: u64,
        role: u64,
        action: u64,
        clearance: u8,
        not_before: u64,
        not_after: u64,
    ) -> [u8; 32] {
        let mut h = blake3::Hasher::new_derive_key(POLICY_LEAF_DOMAIN);
        h.update(&agent_did.to_le_bytes());
        h.update(&role.to_le_bytes());
        h.update(&action.to_le_bytes());
        h.update(&[clearance]);
        h.update(&not_before.to_le_bytes());
        h.update(&not_after.to_le_bytes());
        *h.finalize().as_bytes()
    }

    pub fn new(
        agent_did: u64,
        role: u64,
        action: u64,
        clearance: u8,
        not_before: u64,
        not_after: u64,
        merkle_proof: PqMerkleProof,
    ) -> Self {
        Self {
            agent_did,
            role,
            action,
            clearance,
            not_before,
            not_after,
            merkle_proof,
        }
    }
}

fn hash_policy_node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new_derive_key(POLICY_NODE_DOMAIN);
    h.update(left);
    h.update(right);
    *h.finalize().as_bytes()
}

fn verify_policy_merkle(leaf: &[u8; 32], proof: &PqMerkleProof, expected_root: &[u8; 32]) -> bool {
    let mut cur = *leaf;
    for &(sib, sib_is_right) in &proof.siblings {
        cur = if sib_is_right {
            hash_policy_node(&cur, &sib)
        } else {
            hash_policy_node(&sib, &cur)
        };
    }
    bool::from(cur.ct_eq(expected_root))
}

fn statement_public_inputs(stmt: &PqDeonticStatement) -> [u64; 6] {
    let r0 = u64::from_le_bytes(stmt.policy_root[0..8].try_into().unwrap()) % GOLDILOCKS_P;
    let r1 = u64::from_le_bytes(stmt.policy_root[8..16].try_into().unwrap()) % GOLDILOCKS_P;
    let r2 = u64::from_le_bytes(stmt.policy_root[16..24].try_into().unwrap()) % GOLDILOCKS_P;
    let r3 = u64::from_le_bytes(stmt.policy_root[24..32].try_into().unwrap()) % GOLDILOCKS_P;
    [
        r0,
        r1,
        r2,
        r3,
        stmt.current_time % GOLDILOCKS_P,
        stmt.required_sensitivity as u64,
    ]
}

/// Transparent post-quantum hash-based FRI/STARK backend for deontic culling.
#[derive(Clone, Debug)]
pub struct PqZkBackend {
    vk_id: [u8; 32],
    deterministic_seed: Option<[u8; 32]>,
}

/// Alias for [`PqZkBackend`] used by hardening and E2E tests.
pub type ZkPqBackend = PqZkBackend;

impl Default for PqZkBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl PqZkBackend {
    /// Creates a transparent PQ ZK backend (zero trusted setup).
    pub fn new() -> Self {
        let vk_id = *blake3::Hasher::new_derive_key("qualia:zk-pq:transparent-vk:v1")
            .finalize()
            .as_bytes();
        Self {
            vk_id,
            deterministic_seed: None,
        }
    }

    /// Creates a deterministic transparent PQ ZK backend for reproducible tests/fixtures.
    pub fn new_deterministic(seed: [u8; 32]) -> Self {
        let mut h = blake3::Hasher::new_derive_key("qualia:zk-pq:transparent-vk:det:v1");
        h.update(&seed);
        Self {
            vk_id: *h.finalize().as_bytes(),
            deterministic_seed: Some(seed),
        }
    }

    /// Builds a BLAKE3 policy Merkle tree over `leaves` and returns `(root, proof_for_index)`.
    pub fn build_policy_merkle(
        leaves: &[[u8; 32]],
        leaf_index: usize,
    ) -> Result<([u8; 32], PqMerkleProof), CryptoError> {
        if leaves.is_empty() || leaf_index >= leaves.len() {
            return Err(CryptoError::Range);
        }
        let size = leaves.len().next_power_of_two();
        let pad = *blake3::Hasher::new_derive_key("qualia:zk-pq:policy-pad:v1")
            .finalize()
            .as_bytes();
        let mut cur = Vec::with_capacity(size);
        cur.extend_from_slice(leaves);
        while cur.len() < size {
            cur.push(pad);
        }
        let mut levels = vec![cur];
        while levels.last().unwrap().len() > 1 {
            let prev = levels.last().unwrap();
            let mut next = Vec::with_capacity(prev.len() / 2);
            for pair in prev.chunks_exact(2) {
                next.push(hash_policy_node(&pair[0], &pair[1]));
            }
            levels.push(next);
        }
        let root = levels.last().unwrap()[0];
        let mut siblings = Vec::with_capacity(levels.len() - 1);
        let mut idx = leaf_index;
        for level in &levels[..levels.len() - 1] {
            siblings.push((level[idx ^ 1], (idx & 1) == 0));
            idx >>= 1;
        }
        Ok((root, PqMerkleProof { siblings }))
    }

    /// Convenience helper building a single-leaf policy Merkle root and proving deontic access.
    pub fn prove_clearance_access(
        &self,
        clearance: u8,
        not_before: u64,
        not_after: u64,
        current_time: u64,
        required_sensitivity: u8,
    ) -> Result<([u8; 32], Vec<u8>), CryptoError> {
        let leaf = PqDeonticWitness::leaf_commitment(1, 2, 3, clearance, not_before, not_after);
        let (root, mp) = Self::build_policy_merkle(&[leaf], 0)?;
        let witness = PqDeonticWitness::new(1, 2, 3, clearance, not_before, not_after, mp);
        let stmt = PqDeonticStatement {
            policy_root: root,
            current_time,
            required_sensitivity,
        };
        let (pk, _) = self.setup_params()?;
        let proof = self.prove(&pk, &witness, &stmt)?;
        Ok((root, proof))
    }

    /// Proof-gated `NQuin` sensitivity culling using an explicit [`PqZkVerifyingKey`].
    /// Fails closed leaving `out` untouched if proof verification fails.
    #[allow(clippy::too_many_arguments)]
    pub fn cull_quins_with_proof(
        &self,
        vk: &PqZkVerifyingKey,
        proof: &[u8],
        policy_root: [u8; 32],
        current_time: u64,
        required_sensitivity: u8,
        input: &[NQuin],
        out: &mut [NQuin],
    ) -> Result<usize, CryptoError> {
        let stmt = PqDeonticStatement {
            policy_root,
            current_time,
            required_sensitivity,
        };
        let pub_inputs = statement_public_inputs(&stmt);
        if !verify_stark_zero_heap(proof, DEONTIC_DOMAIN, &vk.vk_id, &pub_inputs) {
            return Err(CryptoError::Unauthorized);
        }
        Ok(filter_quins_zero_heap(input, out, required_sensitivity))
    }

    /// Tier-1 **zero-heap** proof verification + `NQuin` sensitivity culling kernel.
    /// Leaves `out` completely untouched on proof failure.
    pub fn cull_quins_with_proof_zero_heap(
        &self,
        proof: &[u8],
        policy_root: &[u8; 32],
        current_time: u64,
        required_sensitivity: u8,
        input: &[NQuin],
        out: &mut [NQuin],
    ) -> Result<usize, CryptoError> {
        let stmt = PqDeonticStatement {
            policy_root: *policy_root,
            current_time,
            required_sensitivity,
        };
        let pub_inputs = statement_public_inputs(&stmt);
        if !verify_stark_zero_heap(proof, DEONTIC_DOMAIN, &self.vk_id, &pub_inputs) {
            return Err(CryptoError::Unauthorized);
        }
        Ok(filter_quins_zero_heap(input, out, required_sensitivity))
    }
}

/// Tier-1 **zero-heap** `NQuin` sensitivity culling kernel (filters quins with sensitivity <= `max_sensitivity`).
#[inline]
pub fn cull_quins_zero_heap(input: &[NQuin], out: &mut [NQuin], max_sensitivity: u8) -> usize {
    filter_quins_zero_heap(input, out, max_sensitivity)
}

#[inline]
fn filter_quins_zero_heap(input: &[NQuin], out: &mut [NQuin], max_sensitivity: u8) -> usize {
    let mut written = 0usize;
    for q in input {
        if q.get_sensitivity_byte() <= max_sensitivity {
            if written >= out.len() {
                break;
            }
            out[written] = *q;
            written += 1;
        }
    }
    written
}

impl ZkBackend for PqZkBackend {
    type ProvingKey = PqZkProvingKey;
    type VerifyingKey = PqZkVerifyingKey;
    type Statement = PqDeonticStatement;
    type Witness = PqDeonticWitness;
    type Proof = Vec<u8>;
    type Error = CryptoError;

    fn setup_params(&self) -> Result<(Self::ProvingKey, Self::VerifyingKey), Self::Error> {
        Ok((
            PqZkProvingKey { vk_id: self.vk_id },
            PqZkVerifyingKey { vk_id: self.vk_id },
        ))
    }

    fn prove(
        &self,
        pk: &Self::ProvingKey,
        witness: &Self::Witness,
        statement: &Self::Statement,
    ) -> Result<Self::Proof, Self::Error> {
        // Enforce all deontic access constraints fail-closed BEFORE trace synthesis.
        if witness.clearance < statement.required_sensitivity {
            return Err(CryptoError::Unauthorized);
        }
        if statement.current_time < witness.not_before || statement.current_time > witness.not_after {
            return Err(CryptoError::Unauthorized);
        }
        let leaf = PqDeonticWitness::leaf_commitment(
            witness.agent_did,
            witness.role,
            witness.action,
            witness.clearance,
            witness.not_before,
            witness.not_after,
        );
        if !verify_policy_merkle(&leaf, &witness.merkle_proof, &statement.policy_root) {
            return Err(CryptoError::Unauthorized);
        }

        let diff_lo = statement.current_time - witness.not_before;
        let diff_hi = witness.not_after - statement.current_time;
        let diff_clr = (witness.clearance - statement.required_sensitivity) as u64;

        let pub_inputs = statement_public_inputs(statement);
        let mut trace = [0u64; TRACE_LEN];
        trace[0] = pub_inputs[0];
        trace[1] = pub_inputs[1];
        trace[2] = pub_inputs[2];
        trace[3] = pub_inputs[3];
        trace[4] = pub_inputs[4];
        trace[5] = pub_inputs[5];
        trace[6] = witness.agent_did % GOLDILOCKS_P;
        trace[7] = witness.role % GOLDILOCKS_P;
        trace[8] = witness.action % GOLDILOCKS_P;
        trace[9] = diff_lo % GOLDILOCKS_P;
        trace[10] = diff_hi % GOLDILOCKS_P;
        trace[11] = diff_clr;
        trace[12] = gl_add(witness.not_before % GOLDILOCKS_P, diff_lo % GOLDILOCKS_P);
        trace[13] = gl_add(statement.current_time % GOLDILOCKS_P, diff_hi % GOLDILOCKS_P);

        let mut blinding = [0u8; 32];
        if let Some(seed) = self.deterministic_seed {
            let mut h = blake3::Hasher::new_derive_key("qualia:zk-pq:deontic-blind:v1");
            h.update(&seed);
            h.update(&leaf);
            blinding = *h.finalize().as_bytes();
        } else {
            fill_os(&mut blinding)?;
        }

        Ok(prove_stark(
            DEONTIC_DOMAIN,
            &pk.vk_id,
            &pub_inputs,
            &trace,
            &blinding,
        ))
    }

    fn verify(
        &self,
        vk: &Self::VerifyingKey,
        statement: &Self::Statement,
        proof: &Self::Proof,
    ) -> Result<bool, Self::Error> {
        let pub_inputs = statement_public_inputs(statement);
        Ok(verify_stark_zero_heap(
            proof,
            DEONTIC_DOMAIN,
            &vk.vk_id,
            &pub_inputs,
        ))
    }
}
