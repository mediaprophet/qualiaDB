// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Multi-query `M31` FRI verifier checking round-0 leaf Merkle openings, Fiat-Shamir query
//! indices, 3-level pair Merkle paths, folding collinearity, and final commitment binding.

use qualia_vault::ct_eq_32;

use crate::fri::{
    compute_challenge_digest, derive_fri_alpha, derive_fri_pair_indices, final_layer_commitment,
    fold_ml_dsa_batch_fri, fri_eval_from_digest, initial_domain_size, merkle_node, pair_leaf,
    sig_leaf_hash, FriQueryWitness, FriRoundQuery, SigLeafOpening, StarkSignatureFoldProof,
    FRI_MAX_MERKLE_DEPTH, FRI_NUM_QUERIES, FRI_ROUNDS, MAX_FRI_BATCH,
};
use crate::{m31_add, m31_mul, PouwError, M31_PRIME};

/// Recomputes and verifies a [`StarkSignatureFoldProof`] against the full digest batch.
pub fn verify_ml_dsa_batch_fri(
    proof: &StarkSignatureFoldProof,
    sig_digests: &[[u8; 32]],
) -> Result<(), PouwError> {
    if *proof != fold_ml_dsa_batch_fri(sig_digests, proof.epoch)? {
        return Err(PouwError::InvalidStarkProof);
    }
    Ok(())
}

fn verify_sig_leaf(
    leaf: &SigLeafOpening,
    expected_idx: usize,
    batch_count: usize,
    epoch: u32,
    expected_eval: u32,
    sig_root: &[u8; 32],
) -> Result<(), PouwError> {
    if leaf.index as usize != expected_idx || (leaf.sibling_is_left >> FRI_ROUNDS) != 0 {
        return Err(PouwError::InvalidStarkProof);
    }
    let exp_eval = if expected_idx < batch_count {
        fri_eval_from_digest(epoch, expected_idx as u32, &leaf.digest)
    } else {
        if leaf.digest != [0u8; 32] {
            return Err(PouwError::InvalidStarkProof);
        }
        0
    };
    if exp_eval != expected_eval {
        return Err(PouwError::InvalidStarkProof);
    }
    let (mut node_idx, mut cur) = (expected_idx, sig_leaf_hash(expected_idx as u32, &leaf.digest));
    for lvl in 0..FRI_ROUNDS {
        let bit = (leaf.sibling_is_left >> lvl) & 1;
        if bit != (node_idx & 1) as u8 {
            return Err(PouwError::InvalidStarkProof);
        }
        cur = if bit == 1 {
            merkle_node(&leaf.sibling_path[lvl], &cur)
        } else {
            merkle_node(&cur, &leaf.sibling_path[lvl])
        };
        node_idx >>= 1;
    }
    if node_idx != 0 || !ct_eq_32(&cur, sig_root) {
        return Err(PouwError::InvalidStarkProof);
    }
    Ok(())
}

fn verify_single_query_rounds(
    proof: &StarkSignatureFoldProof,
    expected_pair0: usize,
    rounds: &[FriRoundQuery; FRI_ROUNDS],
) -> Result<(), PouwError> {
    for r in 0..FRI_ROUNDS {
        let q = &rounds[r];
        let (exp_dom, pair_count) = (MAX_FRI_BATCH >> r, (MAX_FRI_BATCH >> r) / 2);
        let exp_depth = pair_count.trailing_zeros() as usize;
        let exp_alpha = derive_fri_alpha(&proof.sig_merkle_root, &proof.fri_folding_roots[r], proof.epoch, r as u8);
        if q.round as usize != r
            || q.domain_size as usize != exp_dom
            || q.pair_index as usize >= pair_count
            || (r == 0 && q.pair_index as usize != expected_pair0)
            || q.sibling_len as usize != exp_depth
            || q.sibling_len as usize > FRI_MAX_MERKLE_DEPTH
            || (q.sibling_is_left >> q.sibling_len) != 0
            || q.even_m31 >= M31_PRIME
            || q.odd_m31 >= M31_PRIME
            || q.folded_m31 >= M31_PRIME
            || q.alpha_m31 != exp_alpha
            || q.folded_m31 != m31_add(q.even_m31, m31_mul(q.alpha_m31, q.odd_m31))
            || !ct_eq_32(&q.current_root, &proof.fri_folding_roots[r])
            || q.sibling_path[q.sibling_len as usize..].iter().any(|s| *s != [0u8; 32])
        {
            return Err(PouwError::InvalidStarkProof);
        }
        let exp_next = if r + 1 < FRI_ROUNDS {
            proof.fri_folding_roots[r + 1]
        } else {
            final_layer_commitment(proof.final_eval_m31, &proof.challenge_digest)
        };
        if !ct_eq_32(&q.next_root, &exp_next) {
            return Err(PouwError::InvalidStarkProof);
        }
        let (mut node_idx, mut cur) =
            (q.pair_index as usize, pair_leaf(q.pair_index as u32, q.even_m31, q.odd_m31));
        for lvl in 0..exp_depth {
            let bit = (q.sibling_is_left >> lvl) & 1;
            if bit != (node_idx & 1) as u8 {
                return Err(PouwError::InvalidStarkProof);
            }
            cur = if bit == 1 {
                merkle_node(&q.sibling_path[lvl], &cur)
            } else {
                merkle_node(&cur, &q.sibling_path[lvl])
            };
            node_idx >>= 1;
        }
        if node_idx != 0 || !ct_eq_32(&cur, &q.current_root) {
            return Err(PouwError::InvalidStarkProof);
        }
        if r > 0 {
            let prev = &rounds[r - 1];
            let linked = if (prev.pair_index & 1) == 0 { q.even_m31 } else { q.odd_m31 };
            if q.pair_index != prev.pair_index / 2 || prev.folded_m31 != linked {
                return Err(PouwError::InvalidStarkProof);
            }
        }
    }
    if rounds[FRI_ROUNDS - 1].folded_m31 != proof.final_eval_m31 {
        return Err(PouwError::InvalidStarkProof);
    }
    Ok(())
}

/// Verifies all `FRI_NUM_QUERIES` Fiat-Shamir queries and round-0 leaf Merkle bindings.
pub fn verify_fri_multi_query(
    proof: &StarkSignatureFoldProof,
    queries: &[FriQueryWitness; FRI_NUM_QUERIES],
) -> Result<(), PouwError> {
    let _ = initial_domain_size(proof.batch_count as usize)?;
    if proof.sig_merkle_root == [0u8; 32]
        || proof.final_eval_m31 >= M31_PRIME
        || proof.query_count as usize != FRI_NUM_QUERIES
        || proof._pad != 0
    {
        return Err(PouwError::InvalidStarkProof);
    }
    let exp_ch = compute_challenge_digest(
        proof.epoch,
        proof.batch_count,
        &proof.sig_merkle_root,
        &proof.fri_folding_roots,
        proof.final_eval_m31,
    );
    if !ct_eq_32(&proof.challenge_digest, &exp_ch) {
        return Err(PouwError::InvalidStarkProof);
    }
    let exp_pairs = derive_fri_pair_indices(
        &proof.sig_merkle_root,
        proof.batch_count,
        proof.epoch,
        &proof.fri_folding_roots[0],
        MAX_FRI_BATCH / 2,
    );
    for (qi, q) in queries.iter().enumerate() {
        verify_single_query_rounds(proof, exp_pairs[qi], &q.rounds)?;
        verify_sig_leaf(
            &q.even_leaf,
            2 * exp_pairs[qi],
            proof.batch_count as usize,
            proof.epoch,
            q.rounds[0].even_m31,
            &proof.sig_merkle_root,
        )?;
        verify_sig_leaf(
            &q.odd_leaf,
            2 * exp_pairs[qi] + 1,
            proof.batch_count as usize,
            proof.epoch,
            q.rounds[0].odd_m31,
            &proof.sig_merkle_root,
        )?;
    }
    Ok(())
}
