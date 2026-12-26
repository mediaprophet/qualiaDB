// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Proof of Useful Work primitives over `M31 = 2^31 - 1`: low-rank blinded
//! `M31` GEMM, 2-round `SHAKE-256` Freivalds verification via `anvil_core::dot_m31`, bounded
//! 4-round `M31` FRI degree-halving commitment over pre-verified `ML-DSA-65` digests, optional
//! Plonky3 `Mersenne31` equivalence check, `aserti3-2d` smoothing, and AERMP power scheduling.

#![no_std]
#![forbid(unsafe_code)]

use core::mem::{align_of, offset_of, size_of};
use anvil_core::{add_m31, dot_m31, mul_m31, reduce_m31_u32, reduce_m31_u64, sub_m31, M31};
use shake::digest::{ExtendableOutput, Update, XofReader};
use shake::Shake256;

pub mod scheduler;
pub use scheduler::{aserti3_2d_next_target, select_pouw_power_mode, PouwPowerMode};

/// Mersenne prime field modulus `M31 = 2^31 - 1`.
pub const M31_PRIME: u32 = 0x7FFF_FFFF;
/// Low-rank blinding factor `r` for `(A + U * V) * B mod M31`.
pub const BLIND_RANK_R: usize = 4;
/// Maximum pre-verified `ML-DSA-65` signature digests per bounded FRI batch (`2^FRI_ROUNDS = 16`).
pub const MAX_FRI_BATCH: usize = 16;
/// Pairwise degree-halving FRI folding rounds in [`StarkSignatureFoldProof`].
pub const FRI_ROUNDS: usize = 4;
const _: () = { assert!(M31_PRIME == M31); assert!(MAX_FRI_BATCH == (1 << FRI_ROUNDS)); };

/// Errors emitted by PoUW linear-algebra, Freivalds, and FRI verification routines.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PouwError {
    InvalidDimensions,
    InvalidTranscriptRoot,
    FreivaldsRejected,
    InvalidStarkProof,
    BatchTooLarge,
    ArithmeticOverflow,
}

/// Bounded `#![no_std]` 4-round `M31` FRI degree-halving commitment over pre-verified
/// `ML-DSA-65` signature digests (`n0 = 16`, zero heap, uniform `#[repr(C, align(8))]` ABI).
/// Every folding round `0..4` is committed and checked directly against `final_eval_m31`.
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
    assert!(offset_of!(StarkSignatureFoldProof, batch_count) == 0 && offset_of!(StarkSignatureFoldProof, epoch) == 4);
    assert!(offset_of!(StarkSignatureFoldProof, sig_merkle_root) == 8 && offset_of!(StarkSignatureFoldProof, fri_folding_roots) == 40);
    assert!(offset_of!(StarkSignatureFoldProof, final_eval_m31) == 168 && offset_of!(StarkSignatureFoldProof, query_count) == 172);
    assert!(offset_of!(StarkSignatureFoldProof, _pad) == 174 && offset_of!(StarkSignatureFoldProof, challenge_digest) == 176);
};

/// Single-round succinct Merkle opening and pairwise `M31` fold witness for spot-checking.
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
    pub sibling_path: [[u8; 32]; 6],
    pub sibling_len: u8,
    pub sibling_is_left: u8,
}

#[inline] pub const fn m31_add(a: u32, b: u32) -> u32 { add_m31(a, b) }
#[inline] pub const fn m31_sub(a: u32, b: u32) -> u32 { sub_m31(a, b) }
#[inline] pub const fn m31_mul(a: u32, b: u32) -> u32 { mul_m31(a, b) }

#[inline]
fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 { diff |= core::hint::black_box(a[i] ^ b[i]); }
    core::hint::black_box(diff) == 0
}

fn check_gemm_dims(dim: usize) -> Result<(usize, usize), PouwError> {
    if dim == 0 { return Err(PouwError::InvalidDimensions); }
    Ok((dim.checked_mul(dim).ok_or(PouwError::ArithmeticOverflow)?, dim.checked_mul(BLIND_RANK_R).ok_or(PouwError::ArithmeticOverflow)?))
}

fn b3(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    for p in parts { h.update(p); }
    *h.finalize().as_bytes()
}

fn b3_m31(parts: &[&[u8]]) -> u32 {
    let b = b3(parts);
    reduce_m31_u64(u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
}

/// Expands `seed` into rank-`BLIND_RANK_R` factors `U (dim x r)` and `V (r x dim)` via one
/// streaming `SHAKE-256` XOF reader in `O(dim)` time and zero heap allocations.
pub fn expand_low_rank_blinding(seed: &[u8; 32], dim: usize, u_out: &mut [u32], v_out: &mut [u32]) -> Result<(), PouwError> {
    let (_, uv_len) = check_gemm_dims(dim)?;
    if u_out.len() != uv_len || v_out.len() != uv_len { return Err(PouwError::InvalidDimensions); }
    let mut h = Shake256::default();
    h.update(b"qualia-pouw/low-rank-blind/v1\0");
    h.update(seed);
    h.update(&(dim as u64).to_le_bytes());
    h.update(&(BLIND_RANK_R as u64).to_le_bytes());
    let (mut reader, mut buf) = (h.finalize_xof(), [0u8; 8]);
    for slot in u_out.iter_mut().chain(v_out.iter_mut()) {
        reader.read(&mut buf);
        *slot = reduce_m31_u64(u64::from_le_bytes(buf));
    }
    Ok(())
}

/// Computes `C_blind = (A + U * V) * B mod M31` in row-major order without heap allocation.
pub fn blinded_m31_gemm(a: &[u32], b: &[u32], u: &[u32], v: &[u32], dim: usize, c_blind_out: &mut [u32]) -> Result<(), PouwError> {
    let (n2, uv_len) = check_gemm_dims(dim)?;
    if a.len() != n2 || b.len() != n2 || c_blind_out.len() != n2 || u.len() != uv_len || v.len() != uv_len {
        return Err(PouwError::InvalidDimensions);
    }
    c_blind_out.fill(0);
    for i in 0..dim {
        let (u_row, a_row) = (&u[i * BLIND_RANK_R..(i + 1) * BLIND_RANK_R], &a[i * dim..(i + 1) * dim]);
        let c_row = &mut c_blind_out[i * dim..(i + 1) * dim];
        for k in 0..dim {
            let uv_ik = (0..BLIND_RANK_R).fold(0u32, |acc, r| m31_add(acc, m31_mul(u_row[r], v[r * dim + k])));
            let a_blind_ik = m31_add(a_row[k], uv_ik);
            if a_blind_ik == 0 { continue; }
            let b_row = &b[k * dim..(k + 1) * dim];
            for j in 0..dim { c_row[j] = m31_add(c_row[j], m31_mul(a_blind_ik, b_row[j])); }
        }
    }
    Ok(())
}

/// Recovers clean `C = C_blind - U * (V * B) mod M31` in `O(dim^2 * r)` time using caller scratch.
pub fn unblind_m31_gemm(c_blind: &[u32], b: &[u32], u: &[u32], v: &[u32], dim: usize, c_clean_out: &mut [u32], vb_scratch: &mut [u32]) -> Result<(), PouwError> {
    let (n2, uv_len) = check_gemm_dims(dim)?;
    if c_blind.len() != n2 || b.len() != n2 || c_clean_out.len() != n2 || u.len() != uv_len || v.len() != uv_len || vb_scratch.len() != uv_len {
        return Err(PouwError::InvalidDimensions);
    }
    vb_scratch.fill(0);
    for r in 0..BLIND_RANK_R {
        let (v_row, vb_row) = (&v[r * dim..(r + 1) * dim], &mut vb_scratch[r * dim..(r + 1) * dim]);
        for k in 0..dim {
            let v_rk = reduce_m31_u32(v_row[k]);
            if v_rk == 0 { continue; }
            let b_row = &b[k * dim..(k + 1) * dim];
            for j in 0..dim { vb_row[j] = m31_add(vb_row[j], m31_mul(v_rk, b_row[j])); }
        }
    }
    for i in 0..dim {
        let (u_row, cb_row) = (&u[i * BLIND_RANK_R..(i + 1) * BLIND_RANK_R], &c_blind[i * dim..(i + 1) * dim]);
        let cc_row = &mut c_clean_out[i * dim..(i + 1) * dim];
        for j in 0..dim {
            let corr = (0..BLIND_RANK_R).fold(0u32, |acc, r| m31_add(acc, m31_mul(u_row[r], vb_scratch[r * dim + j])));
            cc_row[j] = m31_sub(cb_row[j], corr);
        }
    }
    Ok(())
}

/// Computes the canonical `BLAKE3` transcript root over `(epoch_seed, dim, c_blind)`.
pub fn compute_freivalds_transcript_root(epoch_seed: &[u8; 32], dim: usize, c_blind: &[u32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-pouw/freivalds-root/v1\0");
    h.update(epoch_seed);
    h.update(&(dim as u64).to_le_bytes());
    for &val in c_blind { h.update(&val.to_le_bytes()); }
    *h.finalize().as_bytes()
}

/// Verifies `C_blind == (A + U * V) * B mod M31` via transcript check and 2-round `SHAKE-256`
/// Fiat-Shamir Freivalds projection powered by `anvil_core::dot_m31`.
#[allow(clippy::too_many_arguments)]
pub fn verify_freivalds_m31(
    a: &[u32], b: &[u32], c_blind: &[u32], u: &[u32], v: &[u32], dim: usize,
    epoch_seed: &[u8; 32], transcript_root: &[u8; 32],
    scratch_r: &mut [u32], scratch_br: &mut [u32], scratch_vr: &mut [u32], scratch_cr: &mut [u32],
) -> Result<(), PouwError> {
    let (n2, uv_len) = check_gemm_dims(dim)?;
    if a.len() != n2 || b.len() != n2 || c_blind.len() != n2 || u.len() != uv_len || v.len() != uv_len
        || scratch_r.len() != dim || scratch_br.len() != dim || scratch_vr.len() != BLIND_RANK_R || scratch_cr.len() != dim
    { return Err(PouwError::InvalidDimensions); }
    if !ct_eq_32(transcript_root, &compute_freivalds_transcript_root(epoch_seed, dim, c_blind)) {
        return Err(PouwError::InvalidTranscriptRoot);
    }
    let mut buf = [0u8; 8];
    for round in 0u8..2u8 {
        let mut h = Shake256::default();
        h.update(b"qualia-pouw/freivalds-r/v1\0");
        h.update(epoch_seed);
        h.update(transcript_root);
        h.update(&[round]);
        let mut reader = h.finalize_xof();
        for slot in scratch_r.iter_mut() { reader.read(&mut buf); *slot = reduce_m31_u64(u64::from_le_bytes(buf)); }
        for k in 0..dim { scratch_br[k] = dot_m31(&b[k * dim..(k + 1) * dim], scratch_r); }
        for r in 0..BLIND_RANK_R { scratch_vr[r] = dot_m31(&v[r * dim..(r + 1) * dim], scratch_br); }
        for i in 0..dim { scratch_cr[i] = dot_m31(&c_blind[i * dim..(i + 1) * dim], scratch_r); }
        for i in 0..dim {
            let rhs = m31_add(dot_m31(&a[i * dim..(i + 1) * dim], scratch_br), dot_m31(&u[i * BLIND_RANK_R..(i + 1) * BLIND_RANK_R], scratch_vr));
            if reduce_m31_u32(scratch_cr[i]) != rhs { return Err(PouwError::FreivaldsRejected); }
        }
    }
    Ok(())
}

fn initial_domain_size(count: usize) -> Result<usize, PouwError> {
    if count == 0 { return Err(PouwError::InvalidDimensions); }
    if count > (1 << FRI_ROUNDS) { return Err(PouwError::BatchTooLarge); }
    Ok(1 << FRI_ROUNDS)
}

#[inline] fn merkle_node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] { b3(&[b"qualia-pouw/fri-node/v1\0", left, right]) }
#[inline] fn pair_leaf(idx: u32, even: u32, odd: u32) -> [u8; 32] { b3(&[b"qualia-pouw/fri-pair/v1\0", &idx.to_le_bytes(), &even.to_le_bytes(), &odd.to_le_bytes()]) }
#[inline] fn derive_fri_alpha(sig_root: &[u8; 32], layer_root: &[u8; 32], epoch: u32, round: u8) -> u32 { b3_m31(&[b"qualia-pouw/fri-alpha/v1\0", sig_root, layer_root, &epoch.to_le_bytes(), &[round]]) }
#[inline] fn final_layer_commitment(final_eval_m31: u32, challenge_digest: &[u8; 32]) -> [u8; 32] { b3(&[b"qualia-pouw/fri-final/v1\0", &final_eval_m31.to_le_bytes(), challenge_digest]) }

/// Derives the Fiat-Shamir `pair_index` from `SHAKE-256` over `(sig_merkle_root, batch_count, round_idx, round_root)`.
pub fn derive_fri_pair_index(sig_merkle_root: &[u8; 32], batch_count: u32, round_idx: u8, round_root: &[u8; 32], pair_count: usize) -> usize {
    if pair_count == 0 { return 0; }
    let mut h = Shake256::default();
    h.update(b"qualia-pouw/fri-pair-idx/v1\0");
    h.update(sig_merkle_root);
    h.update(&batch_count.to_le_bytes());
    h.update(&[round_idx]);
    h.update(round_root);
    let mut buf = [0u8; 8];
    h.finalize_xof().read(&mut buf);
    (u64::from_le_bytes(buf) as usize) % pair_count
}

fn compute_sig_merkle_root(sig_digests: &[[u8; 32]], domain_size: usize) -> [u8; 32] {
    let mut nodes = [[0u8; 32]; MAX_FRI_BATCH];
    for (i, slot) in nodes.iter_mut().take(domain_size).enumerate() {
        let leaf = if i < sig_digests.len() { &sig_digests[i] } else { &[0u8; 32] };
        *slot = b3(&[b"qualia-pouw/fri-sig-leaf/v1\0", &(i as u32).to_le_bytes(), leaf]);
    }
    let mut width = domain_size;
    while width > 1 {
        for i in 0..(width / 2) { nodes[i] = merkle_node(&nodes[2 * i], &nodes[2 * i + 1]); }
        width /= 2;
    }
    nodes[0]
}

fn compute_challenge_digest(epoch: u32, batch_count: u32, sig_root: &[u8; 32], roots: &[[u8; 32]; FRI_ROUNDS], final_eval: u32) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-pouw/fri-challenge/v1\0");
    h.update(&epoch.to_le_bytes());
    h.update(&batch_count.to_le_bytes());
    h.update(sig_root);
    for root in roots { h.update(root); }
    h.update(&final_eval.to_le_bytes());
    *h.finalize().as_bytes()
}

fn pair_merkle_root_and_path(evals: &[u32], open_pair: Option<usize>, path_out: &mut [[u8; 32]; 6]) -> ([u8; 32], usize, u8) {
    let (mut width, mut nodes) = (evals.len() / 2, [[0u8; 32]; MAX_FRI_BATCH / 2]);
    for p in 0..width { nodes[p] = pair_leaf(p as u32, evals[2 * p], evals[2 * p + 1]); }
    *path_out = [[0u8; 32]; 6];
    let (mut idx, mut level, mut is_left) = (open_pair.unwrap_or(0), 0usize, 0u8);
    while width > 1 {
        if open_pair.is_some() {
            path_out[level] = nodes[idx ^ 1];
            if (idx & 1) == 1 { is_left |= 1u8 << level; }
            idx >>= 1;
        }
        for p in 0..(width / 2) { nodes[p] = merkle_node(&nodes[2 * p], &nodes[2 * p + 1]); }
        width /= 2;
        level += 1;
    }
    (nodes[0], level, is_left)
}

fn fold_layer_in_place(evals: &mut [u32], len: usize, alpha: u32) -> usize {
    for p in 0..(len / 2) { evals[p] = m31_add(evals[2 * p], m31_mul(alpha, evals[2 * p + 1])); }
    len / 2
}

fn fold_fri_internal(sig_digests: &[[u8; 32]], epoch: u32, open_pair: Option<usize>) -> Result<(StarkSignatureFoldProof, [FriRoundQuery; FRI_ROUNDS]), PouwError> {
    let n0 = initial_domain_size(sig_digests.len())?;
    if open_pair.is_some_and(|p| p >= n0 / 2) { return Err(PouwError::InvalidStarkProof); }
    let sig_merkle_root = compute_sig_merkle_root(sig_digests, n0);
    let mut evals = [0u32; MAX_FRI_BATCH];
    for (i, d) in sig_digests.iter().enumerate() {
        evals[i] = b3_m31(&[b"qualia-pouw/fri-eval/v1\0", &epoch.to_le_bytes(), &(i as u32).to_le_bytes(), d]);
    }
    let zero_q = FriRoundQuery {
        round: 0, pair_index: 0, domain_size: 0, alpha_m31: 0, even_m31: 0, odd_m31: 0, folded_m31: 0,
        current_root: [0u8; 32], next_root: [0u8; 32], sibling_path: [[0u8; 32]; 6], sibling_len: 0, sibling_is_left: 0,
    };
    let (mut roots, mut queries, mut path) = ([[0u8; 32]; FRI_ROUNDS], [zero_q; FRI_ROUNDS], [[0u8; 32]; 6]);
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
                current_root: root, next_root: [0u8; 32], sibling_path: path, sibling_len: sib_len as u8, sibling_is_left: is_left,
            };
            cur_pair = Some(p / 2);
        }
        cur_len = fold_layer_in_place(&mut evals, cur_len, alpha);
    }
    debug_assert_eq!(cur_len, 1);
    let final_eval_m31 = evals[0];
    let challenge_digest = compute_challenge_digest(epoch, sig_digests.len() as u32, &sig_merkle_root, &roots, final_eval_m31);
    if open_pair.is_some() {
        for r in 0..(FRI_ROUNDS - 1) { queries[r].next_root = roots[r + 1]; }
        queries[FRI_ROUNDS - 1].next_root = final_layer_commitment(final_eval_m31, &challenge_digest);
    }
    Ok((StarkSignatureFoldProof {
        batch_count: sig_digests.len() as u32, epoch, sig_merkle_root, fri_folding_roots: roots,
        final_eval_m31, query_count: FRI_ROUNDS as u16, _pad: 0, challenge_digest,
    }, queries))
}

/// Folds `1..=MAX_FRI_BATCH` pre-verified `ML-DSA-65` signature digests via 4-round `M31` FRI.
pub fn fold_ml_dsa_batch_fri(sig_digests: &[[u8; 32]], epoch: u32) -> Result<StarkSignatureFoldProof, PouwError> {
    Ok(fold_fri_internal(sig_digests, epoch, None)?.0)
}

/// Recomputes and verifies a [`StarkSignatureFoldProof`] against the full digest batch.
pub fn verify_ml_dsa_batch_fri(proof: &StarkSignatureFoldProof, sig_digests: &[[u8; 32]]) -> Result<(), PouwError> {
    if *proof != fold_ml_dsa_batch_fri(sig_digests, proof.epoch)? { return Err(PouwError::InvalidStarkProof); }
    Ok(())
}

/// Opens a 4-round succinct Merkle + folding spot-check witness for `pair_index`.
pub fn open_fri_spot_check(sig_digests: &[[u8; 32]], epoch: u32, pair_index: usize) -> Result<[FriRoundQuery; FRI_ROUNDS], PouwError> {
    Ok(fold_fri_internal(sig_digests, epoch, Some(pair_index))?.1)
}

/// Verifies 4-round FRI Merkle openings, Fiat-Shamir `pair_index`, folding collinearity,
/// cross-round consistency, challenge binding, and final commitment without reading `sig_digests`.
pub fn verify_fri_spot_check(proof: &StarkSignatureFoldProof, queries: &[FriRoundQuery; FRI_ROUNDS]) -> Result<(), PouwError> {
    let n0 = initial_domain_size(proof.batch_count as usize)?;
    if n0 != (1 << FRI_ROUNDS) || proof.sig_merkle_root == [0u8; 32]
        || proof.final_eval_m31 >= M31_PRIME || proof.query_count as usize != FRI_ROUNDS || proof._pad != 0
    {
        return Err(PouwError::InvalidStarkProof);
    }
    let exp_ch = compute_challenge_digest(proof.epoch, proof.batch_count, &proof.sig_merkle_root, &proof.fri_folding_roots, proof.final_eval_m31);
    if !ct_eq_32(&proof.challenge_digest, &exp_ch) { return Err(PouwError::InvalidStarkProof); }
    let fs_pair0 = derive_fri_pair_index(&proof.sig_merkle_root, proof.batch_count, 0, &proof.fri_folding_roots[0], n0 / 2);
    for r in 0..FRI_ROUNDS {
        let q = &queries[r];
        let (exp_dom, pair_count) = (n0 >> r, (n0 >> r) / 2);
        let exp_depth = pair_count.trailing_zeros() as usize;
        let exp_alpha = derive_fri_alpha(&proof.sig_merkle_root, &proof.fri_folding_roots[r], proof.epoch, r as u8);
        if q.round as usize != r || q.domain_size as usize != exp_dom || q.pair_index as usize >= pair_count
            || (r == 0 && q.pair_index as usize != fs_pair0)
            || q.sibling_len as usize != exp_depth || q.sibling_len > 6 || (q.sibling_is_left >> q.sibling_len) != 0
            || q.even_m31 >= M31_PRIME || q.odd_m31 >= M31_PRIME || q.folded_m31 >= M31_PRIME
            || q.alpha_m31 != exp_alpha || q.folded_m31 != m31_add(q.even_m31, m31_mul(q.alpha_m31, q.odd_m31))
            || !ct_eq_32(&q.current_root, &proof.fri_folding_roots[r])
            || q.sibling_path[q.sibling_len as usize..].iter().any(|s| *s != [0u8; 32])
        { return Err(PouwError::InvalidStarkProof); }
        let exp_next = if r + 1 < FRI_ROUNDS { proof.fri_folding_roots[r + 1] } else { final_layer_commitment(proof.final_eval_m31, &proof.challenge_digest) };
        if !ct_eq_32(&q.next_root, &exp_next) { return Err(PouwError::InvalidStarkProof); }
        let (mut node_idx, mut cur) = (q.pair_index as usize, pair_leaf(q.pair_index as u32, q.even_m31, q.odd_m31));
        for lvl in 0..exp_depth {
            let bit = (q.sibling_is_left >> lvl) & 1;
            if bit != (node_idx & 1) as u8 { return Err(PouwError::InvalidStarkProof); }
            cur = if bit == 1 { merkle_node(&q.sibling_path[lvl], &cur) } else { merkle_node(&cur, &q.sibling_path[lvl]) };
            node_idx >>= 1;
        }
        if node_idx != 0 || !ct_eq_32(&cur, &q.current_root) { return Err(PouwError::InvalidStarkProof); }
        if r > 0 {
            let prev = &queries[r - 1];
            let linked = if (prev.pair_index & 1) == 0 { q.even_m31 } else { q.odd_m31 };
            if q.pair_index != prev.pair_index / 2 || prev.folded_m31 != linked { return Err(PouwError::InvalidStarkProof); }
        }
    }
    if queries[FRI_ROUNDS - 1].folded_m31 != proof.final_eval_m31 { return Err(PouwError::InvalidStarkProof); }
    Ok(())
}

/// Verifies a 4-round FRI spot-check and binds `sig_merkle_root` and round-0 leaf evals to `sig_digests`.
pub fn verify_fri_spot_check_with_digests(
    proof: &StarkSignatureFoldProof, queries: &[FriRoundQuery; FRI_ROUNDS], sig_digests: &[[u8; 32]],
) -> Result<(), PouwError> {
    if sig_digests.len() != proof.batch_count as usize { return Err(PouwError::InvalidStarkProof); }
    let n0 = initial_domain_size(sig_digests.len())?;
    if !ct_eq_32(&proof.sig_merkle_root, &compute_sig_merkle_root(sig_digests, n0)) { return Err(PouwError::InvalidStarkProof); }
    verify_fri_spot_check(proof, queries)?;
    let p0 = queries[0].pair_index as usize;
    let eval_at = |i: usize| if i < sig_digests.len() { b3_m31(&[b"qualia-pouw/fri-eval/v1\0", &proof.epoch.to_le_bytes(), &(i as u32).to_le_bytes(), &sig_digests[i]]) } else { 0 };
    if queries[0].even_m31 != eval_at(2 * p0) || queries[0].odd_m31 != eval_at(2 * p0 + 1) { return Err(PouwError::InvalidStarkProof); }
    Ok(())
}

/// Cross-checks pairwise `M31` folding (`even + alpha * odd`) against Plonky3's `Mersenne31`.
#[cfg(feature = "alloc")]
pub fn verify_plonky3_m31_fold_equivalence(evals: &[u32], alpha: u32, expected_folded: &[u32]) -> bool {
    use p3_mersenne_31::Mersenne31;
    if evals.is_empty() || (evals.len() & 1) != 0 || expected_folded.len() != evals.len() / 2 { return false; }
    let a = Mersenne31::new(reduce_m31_u32(alpha));
    evals.chunks_exact(2).zip(expected_folded.iter()).all(|(p, &exp)| {
        Mersenne31::new(reduce_m31_u32(p[0])) + a * Mersenne31::new(reduce_m31_u32(p[1])) == Mersenne31::new(reduce_m31_u32(exp))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blinded_gemm_unblind_and_freivalds_reject_tampers() {
        const D: usize = 8;
        let seed = [0x42u8; 32];
        let (mut a, mut b, mut cb, mut cc, mut cr) = ([0u32; D * D], [0u32; D * D], [0u32; D * D], [0u32; D * D], [0u32; D * D]);
        let (mut u, mut v, mut vb) = ([0u32; D * BLIND_RANK_R], [0u32; D * BLIND_RANK_R], [0u32; D * BLIND_RANK_R]);
        for i in 0..D * D { a[i] = ((i as u32) * 37 + 11) % M31_PRIME; b[i] = ((i as u32) * 53 + 7) % M31_PRIME; }
        a[0] = M31_PRIME - 1; b[0] = M31_PRIME - 3;
        expand_low_rank_blinding(&seed, D, &mut u, &mut v).unwrap();
        blinded_m31_gemm(&a, &b, &u, &v, D, &mut cb).unwrap();
        unblind_m31_gemm(&cb, &b, &u, &v, D, &mut cc, &mut vb).unwrap();
        for i in 0..D { for j in 0..D { cr[i * D + j] = (0..D).fold(0u32, |acc, k| m31_add(acc, m31_mul(a[i * D + k], b[k * D + j]))); } }
        assert_eq!(cc, cr);
        let root = compute_freivalds_transcript_root(&seed, D, &cb);
        let (mut sr, mut sbr, mut svr, mut scr) = ([0u32; D], [0u32; D], [0u32; BLIND_RANK_R], [0u32; D]);
        verify_freivalds_m31(&a, &b, &cb, &u, &v, D, &seed, &root, &mut sr, &mut sbr, &mut svr, &mut scr).unwrap();
        let mut bad = cb; bad[13] ^= 1;
        assert_eq!(verify_freivalds_m31(&a, &b, &bad, &u, &v, D, &seed, &root, &mut sr, &mut sbr, &mut svr, &mut scr), Err(PouwError::InvalidTranscriptRoot));
        let bad_root = compute_freivalds_transcript_root(&seed, D, &bad);
        assert_eq!(verify_freivalds_m31(&a, &b, &bad, &u, &v, D, &seed, &bad_root, &mut sr, &mut sbr, &mut svr, &mut scr), Err(PouwError::FreivaldsRejected));
        assert_eq!(verify_freivalds_m31(&a, &b, &cb, &u, &v, D, &seed, &root, &mut sr[..D - 1], &mut sbr, &mut svr, &mut scr), Err(PouwError::InvalidDimensions));
    }

    #[test]
    fn fri_fold_and_spot_check_bounded_domain() {
        let mut sigs = [[0u8; 32]; 20];
        for (i, slot) in sigs.iter_mut().enumerate() { *slot = *blake3::hash(&(i as u32).to_le_bytes()).as_bytes(); }
        assert_eq!(fold_ml_dsa_batch_fri(&[], 1), Err(PouwError::InvalidDimensions));
        assert_eq!(fold_ml_dsa_batch_fri(&[[0u8; 32]; MAX_FRI_BATCH + 1], 1), Err(PouwError::BatchTooLarge));
        assert_eq!(fold_ml_dsa_batch_fri(&sigs[..20], 7), Err(PouwError::BatchTooLarge));
        for count in [5usize, 12usize, 16usize] {
            let proof = fold_ml_dsa_batch_fri(&sigs[..count], 7).unwrap();
            verify_ml_dsa_batch_fri(&proof, &sigs[..count]).unwrap();
            let fs_idx = derive_fri_pair_index(&proof.sig_merkle_root, proof.batch_count, 0, &proof.fri_folding_roots[0], 8);
            let q = open_fri_spot_check(&sigs[..count], 7, fs_idx).unwrap();
            verify_fri_spot_check(&proof, &q).unwrap();
            verify_fri_spot_check_with_digests(&proof, &q, &sigs[..count]).unwrap();
            let forged_q = open_fri_spot_check(&sigs[..count], 7, (fs_idx + 1) % 8).unwrap();
            assert_eq!(verify_fri_spot_check(&proof, &forged_q), Err(PouwError::InvalidStarkProof));
            let mut bad_q = q; bad_q[1].even_m31 = m31_add(bad_q[1].even_m31, 1);
            assert_eq!(verify_fri_spot_check(&proof, &bad_q), Err(PouwError::InvalidStarkProof));
            let mut bad_p = proof; bad_p.final_eval_m31 = m31_add(bad_p.final_eval_m31, 1);
            assert_eq!(verify_ml_dsa_batch_fri(&bad_p, &sigs[..count]), Err(PouwError::InvalidStarkProof));
            assert_eq!(verify_fri_spot_check(&bad_p, &q), Err(PouwError::InvalidStarkProof));
            bad_p.challenge_digest = compute_challenge_digest(bad_p.epoch, bad_p.batch_count, &bad_p.sig_merkle_root, &bad_p.fri_folding_roots, bad_p.final_eval_m31);
            assert_eq!(verify_fri_spot_check(&bad_p, &q), Err(PouwError::InvalidStarkProof));
            let mut zero_root = proof; zero_root.sig_merkle_root = [0u8; 32];
            zero_root.challenge_digest = compute_challenge_digest(zero_root.epoch, zero_root.batch_count, &zero_root.sig_merkle_root, &zero_root.fri_folding_roots, zero_root.final_eval_m31);
            assert_eq!(verify_fri_spot_check(&zero_root, &q), Err(PouwError::InvalidStarkProof));
            let mut bad_sigs = sigs; bad_sigs[0][0] ^= 1;
            assert_eq!(verify_fri_spot_check_with_digests(&proof, &q, &bad_sigs[..count]), Err(PouwError::InvalidStarkProof));
        }
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn plonky3_m31_fold_equivalence_check() {
        let evals = [1u32, 2, M31_PRIME - 1, 5, 123_456, 789_012, 0, M31_PRIME - 1];
        let alpha = 42_001u32;
        let mut folded = [0u32; 4];
        for i in 0..4 { folded[i] = m31_add(evals[2 * i], m31_mul(alpha, evals[2 * i + 1])); }
        assert!(verify_plonky3_m31_fold_equivalence(&evals, alpha, &folded));
        folded[2] = m31_add(folded[2], 1);
        assert!(!verify_plonky3_m31_fold_equivalence(&evals, alpha, &folded));
    }
}
