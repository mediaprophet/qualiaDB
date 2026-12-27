// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Bounded `#![no_std]` 4-round `M31` FRI degree-halving commitment and multi-query prover
//! over real `ML-DSA-65` `(vk, ctx, msg, sig)` batch items.

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{EncodedSignature, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{decode_mldsa65_vk, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN};
use shake::digest::{ExtendableOutput, Update, XofReader};
use shake::Shake256;

use crate::{b3, b3_m31, m31_add, m31_mul, PouwError};

/// Maximum `ML-DSA-65` signatures per bounded FRI batch (`2^FRI_ROUNDS = 16`).
pub const MAX_FRI_BATCH: usize = 16;
/// Pairwise degree-halving FRI folding rounds in [`StarkSignatureFoldProof`].
pub const FRI_ROUNDS: usize = 4;
/// Maximum Merkle sibling depth for round-0 pair commitments (`log2(MAX_FRI_BATCH / 2) = 3`).
pub const FRI_MAX_MERKLE_DEPTH: usize = FRI_ROUNDS - 1;
/// Number of distinct Fiat-Shamir round-0 pair queries opened and leaf-verified per proof.
pub const FRI_NUM_QUERIES: usize = 4;

const _: () = {
    assert!(MAX_FRI_BATCH == (1 << FRI_ROUNDS));
    assert!(FRI_MAX_MERKLE_DEPTH == 3);
    assert!(FRI_NUM_QUERIES <= (MAX_FRI_BATCH / 2));
};

/// Bounded `#![no_std]` 4-round `M31` FRI degree-halving commitment over verified
/// `ML-DSA-65` batch digests (`n0 = 16`, zero heap, uniform `#[repr(C, align(8))]` ABI).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct StarkSignatureFoldProof {
    pub batch_count: u32,
    pub epoch: u32,
    pub sig_merkle_root: [u8; 32],
    pub fri_folding_roots: [[u8; 32]; FRI_ROUNDS],
    pub final_eval_m31: u32,
    pub query_count: u16,
    pub _pad: u16,
    pub challenge_digest: [u8; 32],
}
const _: () = {
    assert!(size_of::<StarkSignatureFoldProof>() == 208 && align_of::<StarkSignatureFoldProof>() == 8);
    assert!(offset_of!(StarkSignatureFoldProof, batch_count) == 0);
    assert!(offset_of!(StarkSignatureFoldProof, epoch) == 4);
    assert!(offset_of!(StarkSignatureFoldProof, sig_merkle_root) == 8);
    assert!(offset_of!(StarkSignatureFoldProof, fri_folding_roots) == 40);
    assert!(offset_of!(StarkSignatureFoldProof, final_eval_m31) == 168);
    assert!(offset_of!(StarkSignatureFoldProof, query_count) == 172);
    assert!(offset_of!(StarkSignatureFoldProof, _pad) == 174);
    assert!(offset_of!(StarkSignatureFoldProof, challenge_digest) == 176);
};

/// Single-round succinct Merkle opening and pairwise `M31` fold witness (`sibling_path` exact 3 levels).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FriRoundQuery {
    pub round: u8,
    pub pair_index: u16,
    pub domain_size: u16,
    pub alpha_m31: u32,
    pub even_m31: u32,
    pub odd_m31: u32,
    pub folded_m31: u32,
    pub current_root: [u8; 32],
    pub next_root: [u8; 32],
    pub sibling_path: [[u8; 32]; FRI_MAX_MERKLE_DEPTH],
    pub sibling_len: u8,
    pub sibling_is_left: u8,
}

/// Merkle opening binding a round-0 leaf digest back to `sig_merkle_root`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SigLeafOpening {
    pub index: u16,
    pub digest: [u8; 32],
    pub sibling_path: [[u8; 32]; FRI_ROUNDS],
    pub sibling_is_left: u8,
}

/// Complete multi-query opening combining round-0 leaf openings with 4-round FRI folding proofs.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FriQueryWitness {
    pub even_leaf: SigLeafOpening,
    pub odd_leaf: SigLeafOpening,
    pub rounds: [FriRoundQuery; FRI_ROUNDS],
}

/// Real `ML-DSA-65` `(verifying_key, context, message, signature)` batch entry.
#[derive(Copy, Clone, Debug)]
pub struct MlDsa65BatchItem<'a> {
    pub verifying_key_bytes: &'a [u8; ML_DSA_65_PK_LEN],
    pub context: &'a [u8],
    pub message: &'a [u8],
    pub signature_bytes: &'a [u8; ML_DSA_65_SIG_LEN],
}

pub use crate::fri_verify::{verify_fri_multi_query, verify_ml_dsa_batch_fri};

pub(crate) fn initial_domain_size(count: usize) -> Result<usize, PouwError> {
    if count == 0 {
        return Err(PouwError::InvalidDimensions);
    }
    if count > MAX_FRI_BATCH {
        return Err(PouwError::BatchTooLarge);
    }
    Ok(MAX_FRI_BATCH)
}

#[inline]
pub(crate) fn merkle_node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    b3(&[b"qualia-pouw/fri-node/v1\0", left, right])
}

#[inline]
pub(crate) fn sig_leaf_hash(idx: u32, digest: &[u8; 32]) -> [u8; 32] {
    b3(&[b"qualia-pouw/fri-sig-leaf/v1\0", &idx.to_le_bytes(), digest])
}

#[inline]
pub(crate) fn pair_leaf(idx: u32, even: u32, odd: u32) -> [u8; 32] {
    b3(&[b"qualia-pouw/fri-pair/v1\0", &idx.to_le_bytes(), &even.to_le_bytes(), &odd.to_le_bytes()])
}

#[inline]
pub(crate) fn fri_eval_from_digest(epoch: u32, idx: u32, digest: &[u8; 32]) -> u32 {
    b3_m31(&[b"qualia-pouw/fri-eval/v1\0", &epoch.to_le_bytes(), &idx.to_le_bytes(), digest])
}

#[inline]
pub(crate) fn derive_fri_alpha(sig_root: &[u8; 32], layer_root: &[u8; 32], epoch: u32, round: u8) -> u32 {
    b3_m31(&[b"qualia-pouw/fri-alpha/v1\0", sig_root, layer_root, &epoch.to_le_bytes(), &[round]])
}

#[inline]
pub(crate) fn final_layer_commitment(final_eval_m31: u32, challenge_digest: &[u8; 32]) -> [u8; 32] {
    b3(&[b"qualia-pouw/fri-final/v1\0", &final_eval_m31.to_le_bytes(), challenge_digest])
}

/// Computes the domain-separated binding digest over `(vk, context, message, signature)`.
pub fn mldsa65_batch_item_digest(item: &MlDsa65BatchItem<'_>) -> [u8; 32] {
    b3(&[
        b"qualia-pouw/mldsa65-item/v1\0",
        item.verifying_key_bytes,
        &(item.context.len() as u32).to_le_bytes(),
        item.context,
        &(item.message.len() as u64).to_le_bytes(),
        item.message,
        item.signature_bytes,
    ])
}

/// Derives `FRI_NUM_QUERIES` distinct Fiat-Shamir round-0 pair indices via unbiased `SHAKE-256`.
pub fn derive_fri_pair_indices(
    sig_merkle_root: &[u8; 32],
    batch_count: u32,
    epoch: u32,
    round0_root: &[u8; 32],
    pair_count: usize,
) -> [usize; FRI_NUM_QUERIES] {
    let mut out = [0usize; FRI_NUM_QUERIES];
    if pair_count == 0 {
        return out;
    }
    let mut h = Shake256::default();
    h.update(b"qualia-pouw/fri-pair-idx-multi/v2\0");
    h.update(sig_merkle_root);
    h.update(&batch_count.to_le_bytes());
    h.update(&epoch.to_le_bytes());
    h.update(round0_root);
    let mut reader = h.finalize_xof();
    let mut buf = [0u8; 8];
    let pc = pair_count as u64;
    let limit = u64::MAX - (u64::MAX % pc);
    let mut filled = 0usize;
    while filled < FRI_NUM_QUERIES {
        reader.read(&mut buf);
        let val = u64::from_le_bytes(buf);
        if val >= limit {
            continue;
        }
        let cand = (val % pc) as usize;
        if filled < pair_count && out[..filled].contains(&cand) {
            continue;
        }
        out[filled] = cand;
        filled += 1;
    }
    out
}

/// Backwards-compatible helper returning the primary unbiased Fiat-Shamir pair index.
pub fn derive_fri_pair_index(
    sig_merkle_root: &[u8; 32],
    batch_count: u32,
    round_idx: u8,
    round_root: &[u8; 32],
    pair_count: usize,
) -> usize {
    if round_idx == 0 {
        return derive_fri_pair_indices(sig_merkle_root, batch_count, 0, round_root, pair_count)[0];
    }
    if pair_count == 0 {
        return 0;
    }
    let mut h = Shake256::default();
    h.update(b"qualia-pouw/fri-pair-idx/v2\0");
    h.update(sig_merkle_root);
    h.update(&batch_count.to_le_bytes());
    h.update(&[round_idx]);
    h.update(round_root);
    let (mut buf, pc, mut reader) = ([0u8; 8], pair_count as u64, h.finalize_xof());
    let limit = u64::MAX - (u64::MAX % pc);
    loop {
        reader.read(&mut buf);
        let val = u64::from_le_bytes(buf);
        if val < limit {
            return (val % pc) as usize;
        }
    }
}

fn compute_sig_merkle_root(sig_digests: &[[u8; 32]], domain_size: usize) -> [u8; 32] {
    let mut nodes = [[0u8; 32]; MAX_FRI_BATCH];
    for (i, slot) in nodes.iter_mut().take(domain_size).enumerate() {
        let leaf = if i < sig_digests.len() { &sig_digests[i] } else { &[0u8; 32] };
        *slot = sig_leaf_hash(i as u32, leaf);
    }
    let mut width = domain_size;
    while width > 1 {
        for i in 0..(width / 2) {
            nodes[i] = merkle_node(&nodes[2 * i], &nodes[2 * i + 1]);
        }
        width /= 2;
    }
    nodes[0]
}

fn open_sig_leaf(sig_digests: &[[u8; 32]], index: usize) -> SigLeafOpening {
    let mut nodes = [[0u8; 32]; MAX_FRI_BATCH];
    for (i, slot) in nodes.iter_mut().enumerate() {
        let leaf = if i < sig_digests.len() { &sig_digests[i] } else { &[0u8; 32] };
        *slot = sig_leaf_hash(i as u32, leaf);
    }
    let digest = if index < sig_digests.len() { sig_digests[index] } else { [0u8; 32] };
    let mut sibling_path = [[0u8; 32]; FRI_ROUNDS];
    let (mut width, mut idx, mut lvl, mut is_left) = (MAX_FRI_BATCH, index, 0usize, 0u8);
    while width > 1 {
        sibling_path[lvl] = nodes[idx ^ 1];
        if (idx & 1) == 1 {
            is_left |= 1u8 << lvl;
        }
        idx >>= 1;
        for i in 0..(width / 2) {
            nodes[i] = merkle_node(&nodes[2 * i], &nodes[2 * i + 1]);
        }
        width /= 2;
        lvl += 1;
    }
    SigLeafOpening { index: index as u16, digest, sibling_path, sibling_is_left: is_left }
}

pub fn compute_challenge_digest(
    epoch: u32,
    batch_count: u32,
    sig_root: &[u8; 32],
    roots: &[[u8; 32]; FRI_ROUNDS],
    final_eval: u32,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-pouw/fri-challenge/v2\0");
    h.update(&epoch.to_le_bytes());
    h.update(&batch_count.to_le_bytes());
    h.update(sig_root);
    for root in roots {
        h.update(root);
    }
    h.update(&final_eval.to_le_bytes());
    *h.finalize().as_bytes()
}

fn pair_merkle_root_and_path(
    evals: &[u32],
    open_pair: Option<usize>,
    path_out: &mut [[u8; 32]; FRI_MAX_MERKLE_DEPTH],
) -> ([u8; 32], usize, u8) {
    let (mut width, mut nodes) = (evals.len() / 2, [[0u8; 32]; MAX_FRI_BATCH / 2]);
    for p in 0..width {
        nodes[p] = pair_leaf(p as u32, evals[2 * p], evals[2 * p + 1]);
    }
    *path_out = [[0u8; 32]; FRI_MAX_MERKLE_DEPTH];
    let (mut idx, mut level, mut is_left) = (open_pair.unwrap_or(0), 0usize, 0u8);
    while width > 1 {
        if open_pair.is_some() {
            path_out[level] = nodes[idx ^ 1];
            if (idx & 1) == 1 {
                is_left |= 1u8 << level;
            }
            idx >>= 1;
        }
        for p in 0..(width / 2) {
            nodes[p] = merkle_node(&nodes[2 * p], &nodes[2 * p + 1]);
        }
        width /= 2;
        level += 1;
    }
    (nodes[0], level, is_left)
}

fn fold_fri_internal(
    sig_digests: &[[u8; 32]],
    epoch: u32,
    open_pair: Option<usize>,
) -> Result<(StarkSignatureFoldProof, [FriRoundQuery; FRI_ROUNDS]), PouwError> {
    let n0 = initial_domain_size(sig_digests.len())?;
    if open_pair.is_some_and(|p| p >= n0 / 2) {
        return Err(PouwError::InvalidStarkProof);
    }
    let sig_merkle_root = compute_sig_merkle_root(sig_digests, n0);
    let mut evals = [0u32; MAX_FRI_BATCH];
    for (i, d) in sig_digests.iter().enumerate() {
        evals[i] = fri_eval_from_digest(epoch, i as u32, d);
    }
    let zero_q = FriRoundQuery {
        round: 0, pair_index: 0, domain_size: 0, alpha_m31: 0, even_m31: 0, odd_m31: 0,
        folded_m31: 0, current_root: [0u8; 32], next_root: [0u8; 32],
        sibling_path: [[0u8; 32]; FRI_MAX_MERKLE_DEPTH], sibling_len: 0, sibling_is_left: 0,
    };
    let (mut roots, mut queries, mut path) =
        ([[0u8; 32]; FRI_ROUNDS], [zero_q; FRI_ROUNDS], [[0u8; 32]; FRI_MAX_MERKLE_DEPTH]);
    let (mut cur_len, mut cur_pair) = (n0, open_pair);
    for r in 0..FRI_ROUNDS {
        let (root, sib_len, is_left) = pair_merkle_root_and_path(&evals[..cur_len], cur_pair, &mut path);
        roots[r] = root;
        let alpha = derive_fri_alpha(&sig_merkle_root, &root, epoch, r as u8);
        if let Some(p) = cur_pair {
            let (even, odd) = (evals[2 * p], evals[2 * p + 1]);
            queries[r] = FriRoundQuery {
                round: r as u8, pair_index: p as u16, domain_size: cur_len as u16, alpha_m31: alpha,
                even_m31: even, odd_m31: odd, folded_m31: m31_add(even, m31_mul(alpha, odd)),
                current_root: root, next_root: [0u8; 32], sibling_path: path,
                sibling_len: sib_len as u8, sibling_is_left: is_left,
            };
            cur_pair = Some(p / 2);
        }
        for p in 0..(cur_len / 2) {
            evals[p] = m31_add(evals[2 * p], m31_mul(alpha, evals[2 * p + 1]));
        }
        cur_len /= 2;
    }
    let final_eval_m31 = evals[0];
    let challenge_digest = compute_challenge_digest(epoch, sig_digests.len() as u32, &sig_merkle_root, &roots, final_eval_m31);
    if open_pair.is_some() {
        for r in 0..(FRI_ROUNDS - 1) {
            queries[r].next_root = roots[r + 1];
        }
        queries[FRI_ROUNDS - 1].next_root = final_layer_commitment(final_eval_m31, &challenge_digest);
    }
    Ok((
        StarkSignatureFoldProof {
            batch_count: sig_digests.len() as u32, epoch, sig_merkle_root, fri_folding_roots: roots,
            final_eval_m31, query_count: FRI_NUM_QUERIES as u16, _pad: 0, challenge_digest,
        },
        queries,
    ))
}

/// Folds `1..=MAX_FRI_BATCH` pre-verified `ML-DSA-65` item digests via 4-round `M31` FRI.
pub fn fold_ml_dsa_batch_fri(sig_digests: &[[u8; 32]], epoch: u32) -> Result<StarkSignatureFoldProof, PouwError> {
    Ok(fold_fri_internal(sig_digests, epoch, None)?.0)
}

/// Opens all `FRI_NUM_QUERIES` Fiat-Shamir queries with round-0 leaf Merkle openings.
pub fn open_fri_multi_query(
    sig_digests: &[[u8; 32]],
    epoch: u32,
) -> Result<(StarkSignatureFoldProof, [FriQueryWitness; FRI_NUM_QUERIES]), PouwError> {
    let proof = fold_ml_dsa_batch_fri(sig_digests, epoch)?;
    let pair_indices = derive_fri_pair_indices(
        &proof.sig_merkle_root, proof.batch_count, epoch, &proof.fri_folding_roots[0], MAX_FRI_BATCH / 2,
    );
    let zero_leaf = SigLeafOpening { index: 0, digest: [0u8; 32], sibling_path: [[0u8; 32]; FRI_ROUNDS], sibling_is_left: 0 };
    let zero_round = FriRoundQuery {
        round: 0, pair_index: 0, domain_size: 0, alpha_m31: 0, even_m31: 0, odd_m31: 0, folded_m31: 0,
        current_root: [0u8; 32], next_root: [0u8; 32],
        sibling_path: [[0u8; 32]; FRI_MAX_MERKLE_DEPTH], sibling_len: 0, sibling_is_left: 0,
    };
    let mut out = [FriQueryWitness { even_leaf: zero_leaf, odd_leaf: zero_leaf, rounds: [zero_round; FRI_ROUNDS] }; FRI_NUM_QUERIES];
    for (qi, &pair_idx) in pair_indices.iter().enumerate() {
        let (_, rounds) = fold_fri_internal(sig_digests, epoch, Some(pair_idx))?;
        out[qi] = FriQueryWitness {
            even_leaf: open_sig_leaf(sig_digests, 2 * pair_idx),
            odd_leaf: open_sig_leaf(sig_digests, 2 * pair_idx + 1),
            rounds,
        };
    }
    Ok((proof, out))
}

/// Verifies real `ML-DSA-65` `(vk, ctx, msg, sig)` tuples and folds them into a multi-query FRI proof.
pub fn fold_and_verify_mldsa65_batch(
    items: &[MlDsa65BatchItem<'_>],
    epoch: u32,
) -> Result<(StarkSignatureFoldProof, [FriQueryWitness; FRI_NUM_QUERIES]), PouwError> {
    let _ = initial_domain_size(items.len())?;
    let mut digests = [[0u8; 32]; MAX_FRI_BATCH];
    for (i, item) in items.iter().enumerate() {
        let vk = decode_mldsa65_vk(item.verifying_key_bytes).map_err(|_| PouwError::InvalidMlDsaSignature)?;
        let enc = EncodedSignature::<MlDsa65>::try_from(item.signature_bytes.as_slice())
            .map_err(|_| PouwError::InvalidMlDsaSignature)?;
        let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(PouwError::InvalidMlDsaSignature)?;
        if !vk.verify_with_context(item.message, item.context, &sig) {
            return Err(PouwError::InvalidMlDsaSignature);
        }
        digests[i] = mldsa65_batch_item_digest(item);
    }
    open_fri_multi_query(&digests[..items.len()], epoch)
}
