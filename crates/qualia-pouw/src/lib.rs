// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Proof of Useful Work primitives over `M31 = 2^31 - 1`: tiled low-rank blinded
//! `M31` GEMM via `anvil_core::simd::m31::dot_m31`, epoch-bound 5-round `SHAKE-256` Freivalds
//! verification, multi-query `M31` FRI over real `ML-DSA-65` batches, optional Plonky3 Circle
//! STARK, `aserti3-2d` smoothing, and canonical AERMP power scheduling.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

use anvil_core::simd::m31::dot_m31;
use anvil_core::{add_m31, mul_m31, reduce_m31_u32, sub_m31, M31};
use qualia_vault::{ct_eq_32, NQuin};
use shake::digest::{ExtendableOutput, Update, XofReader};
use shake::Shake256;

pub mod fri;
mod fri_verify;
pub mod scheduler;
#[cfg(feature = "stark-p3")]
pub mod stark_m31;

pub use fri::{
    compute_challenge_digest, derive_fri_pair_index, derive_fri_pair_indices,
    fold_and_verify_mldsa65_batch, fold_ml_dsa_batch_fri, mldsa65_batch_item_digest,
    open_fri_multi_query, verify_fri_multi_query, verify_ml_dsa_batch_fri, FriQueryWitness,
    FriRoundQuery, MlDsa65BatchItem, SigLeafOpening, StarkSignatureFoldProof,
    FRI_MAX_MERKLE_DEPTH, FRI_NUM_QUERIES, FRI_ROUNDS, MAX_FRI_BATCH,
};
pub use scheduler::{
    aserti3_2d_next_target, select_pouw_power_mode, PowerSchedulerMode, THERMAL_TANK_CUTOFF_MC,
};

/// Mersenne prime field modulus `M31 = 2^31 - 1`.
pub const M31_PRIME: u32 = 0x7FFF_FFFF;
/// Low-rank blinding factor `r` for `(A + U * V) * B mod M31`.
pub const BLIND_RANK_R: usize = 4;
/// L1-friendly tile edge used by [`blinded_m31_gemm_with_nquin_hook`].
pub const GEMM_TILE: usize = 32;
/// Independent `SHAKE-256` Freivalds projection rounds (`(1/M31)^5 < 2^-155`).
pub const FREIVALDS_ROUNDS: u8 = 5;
/// Unbiased rejection bound for mapping `u64` XOF output into `[0, M31_PRIME)`.
const M31_REJECT_LIMIT: u64 = u64::MAX - (u64::MAX % (M31_PRIME as u64));

const _: () = {
    assert!(M31_PRIME == M31);
    assert!(M31_REJECT_LIMIT % (M31_PRIME as u64) == 0);
};

/// Errors emitted by PoUW linear-algebra, Freivalds, FRI, and STARK verification routines.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PouwError {
    InvalidDimensions,
    InvalidBlindingFactors,
    InvalidTranscriptRoot,
    FreivaldsRejected,
    InvalidStarkProof,
    InvalidMlDsaSignature,
    BatchTooLarge,
    ArithmeticOverflow,
    NonCanonicalFieldElement,
}

/// Optional interleaved `.q42` `NQuin` lookup hook invoked per computed `(row, col, val)` cell.
pub trait NQuinLookupHook {
    fn on_cell(&mut self, row: usize, col: usize, value_m31: u32) -> Option<NQuin>;
}

#[inline]
pub const fn m31_add(a: u32, b: u32) -> u32 {
    add_m31(a, b)
}
#[inline]
pub const fn m31_sub(a: u32, b: u32) -> u32 {
    sub_m31(a, b)
}
#[inline]
pub const fn m31_mul(a: u32, b: u32) -> u32 {
    mul_m31(a, b)
}

fn check_gemm_dims(dim: usize) -> Result<(usize, usize), PouwError> {
    if dim == 0 {
        return Err(PouwError::InvalidDimensions);
    }
    Ok((
        dim.checked_mul(dim).ok_or(PouwError::ArithmeticOverflow)?,
        dim.checked_mul(BLIND_RANK_R).ok_or(PouwError::ArithmeticOverflow)?,
    ))
}

pub(crate) fn b3(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    for p in parts {
        h.update(p);
    }
    *h.finalize().as_bytes()
}

/// Unbiased rejection sampling from a `SHAKE-256` XOF stream into `[0, M31_PRIME)`.
#[inline]
pub fn sample_m31_unbiased(reader: &mut impl XofReader) -> u32 {
    let mut buf = [0u8; 8];
    loop {
        reader.read(&mut buf);
        let val = u64::from_le_bytes(buf);
        if val < M31_REJECT_LIMIT {
            return (val % (M31_PRIME as u64)) as u32;
        }
    }
}

/// Unbiased `BLAKE3` XOF rejection sampling into `[0, M31_PRIME)`.
pub(crate) fn b3_m31(parts: &[&[u8]]) -> u32 {
    let mut h = blake3::Hasher::new();
    for p in parts {
        h.update(p);
    }
    let mut xof = h.finalize_xof();
    let mut buf = [0u8; 8];
    loop {
        xof.fill(&mut buf);
        let val = u64::from_le_bytes(buf);
        if val < M31_REJECT_LIMIT {
            return (val % (M31_PRIME as u64)) as u32;
        }
    }
}

fn init_blinding_xof(seed: &[u8; 32], dim: usize) -> impl XofReader {
    let mut h = Shake256::default();
    h.update(b"qualia-pouw/low-rank-blind/v2\0");
    h.update(seed);
    h.update(&(dim as u64).to_le_bytes());
    h.update(&(BLIND_RANK_R as u64).to_le_bytes());
    h.finalize_xof()
}

/// Expands `seed` into rank-`BLIND_RANK_R` factors `U (dim x r)` and `V (r x dim)` using
/// unbiased `SHAKE-256` rejection sampling in `O(dim)` time and zero heap allocation.
pub fn expand_low_rank_blinding(
    seed: &[u8; 32],
    dim: usize,
    u_out: &mut [u32],
    v_out: &mut [u32],
) -> Result<(), PouwError> {
    let (_, uv_len) = check_gemm_dims(dim)?;
    if u_out.len() != uv_len || v_out.len() != uv_len {
        return Err(PouwError::InvalidDimensions);
    }
    let mut reader = init_blinding_xof(seed, dim);
    for slot in u_out.iter_mut().chain(v_out.iter_mut()) {
        *slot = sample_m31_unbiased(&mut reader);
    }
    Ok(())
}

/// Computes `C_blind = (A + U * V) * B mod M31` tiled over `anvil_core::simd::m31::dot_m31`
/// with an optional interleaved `.q42` [`NQuinLookupHook`].
pub fn blinded_m31_gemm_with_nquin_hook(
    a: &[u32],
    b: &[u32],
    u: &[u32],
    v: &[u32],
    dim: usize,
    c_blind_out: &mut [u32],
    mut hook: Option<&mut dyn NQuinLookupHook>,
) -> Result<(), PouwError> {
    let (n2, uv_len) = check_gemm_dims(dim)?;
    if a.len() != n2 || b.len() != n2 || c_blind_out.len() != n2 || u.len() != uv_len || v.len() != uv_len {
        return Err(PouwError::InvalidDimensions);
    }
    c_blind_out.fill(0);
    let mut a_tile = [0u32; GEMM_TILE];
    let mut b_tile = [0u32; GEMM_TILE];

    for i in 0..dim {
        let u_row = &u[i * BLIND_RANK_R..(i + 1) * BLIND_RANK_R];
        let a_row = &a[i * dim..(i + 1) * dim];
        for j0 in (0..dim).step_by(GEMM_TILE) {
            let j_end = (j0 + GEMM_TILE).min(dim);
            for j in j0..j_end {
                let mut acc = 0u32;
                for k0 in (0..dim).step_by(GEMM_TILE) {
                    let k_len = (k0 + GEMM_TILE).min(dim) - k0;
                    for t in 0..k_len {
                        let k = k0 + t;
                        let uv_ik = (0..BLIND_RANK_R)
                            .fold(0u32, |s, r| m31_add(s, m31_mul(u_row[r], v[r * dim + k])));
                        a_tile[t] = m31_add(a_row[k], uv_ik);
                        b_tile[t] = b[k * dim + j];
                    }
                    acc = m31_add(acc, dot_m31(&a_tile[..k_len], &b_tile[..k_len]));
                }
                c_blind_out[i * dim + j] = acc;
                if let Some(ref mut h) = hook {
                    let _ = h.on_cell(i, j, acc);
                }
            }
        }
    }
    Ok(())
}

/// Computes `C_blind = (A + U * V) * B mod M31` tiled over `anvil_core::simd::m31::dot_m31`.
pub fn blinded_m31_gemm(
    a: &[u32],
    b: &[u32],
    u: &[u32],
    v: &[u32],
    dim: usize,
    c_blind_out: &mut [u32],
) -> Result<(), PouwError> {
    blinded_m31_gemm_with_nquin_hook(a, b, u, v, dim, c_blind_out, None)
}

/// Recovers clean `C = C_blind - U * (V * B) mod M31` in `O(dim^2 * r)` time using caller scratch.
pub fn unblind_m31_gemm(
    c_blind: &[u32],
    b: &[u32],
    u: &[u32],
    v: &[u32],
    dim: usize,
    c_clean_out: &mut [u32],
    vb_scratch: &mut [u32],
) -> Result<(), PouwError> {
    let (n2, uv_len) = check_gemm_dims(dim)?;
    if c_blind.len() != n2 || b.len() != n2 || c_clean_out.len() != n2 || u.len() != uv_len || v.len() != uv_len || vb_scratch.len() != uv_len {
        return Err(PouwError::InvalidDimensions);
    }
    vb_scratch.fill(0);
    for r in 0..BLIND_RANK_R {
        let (v_row, vb_row) = (&v[r * dim..(r + 1) * dim], &mut vb_scratch[r * dim..(r + 1) * dim]);
        for k in 0..dim {
            let v_rk = reduce_m31_u32(v_row[k]);
            if v_rk == 0 {
                continue;
            }
            let b_row = &b[k * dim..(k + 1) * dim];
            for j in 0..dim {
                vb_row[j] = m31_add(vb_row[j], m31_mul(v_rk, b_row[j]));
            }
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

/// Computes the canonical `BLAKE3` transcript root binding `(epoch_seed, dim, a, b, u, v, c_blind)`.
pub fn compute_freivalds_transcript_root(
    epoch_seed: &[u8; 32],
    dim: usize,
    a: &[u32],
    b: &[u32],
    u: &[u32],
    v: &[u32],
    c_blind: &[u32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-pouw/freivalds-root/v2\0");
    h.update(epoch_seed);
    h.update(&(dim as u64).to_le_bytes());
    for (tag, slice) in [(b'A', a), (b'B', b), (b'U', u), (b'V', v), (b'C', c_blind)] {
        h.update(&[tag]);
        h.update(&(slice.len() as u64).to_le_bytes());
        for &val in slice {
            h.update(&val.to_le_bytes());
        }
    }
    *h.finalize().as_bytes()
}

/// Verifies `u, v == expand_low_rank_blinding(epoch_seed, dim)`, full `(a, b, u, v, c_blind)`
/// transcript commitment, and 5-round unbiased `SHAKE-256` Freivalds projection via `dot_m31`.
#[allow(clippy::too_many_arguments)]
pub fn verify_freivalds_m31(
    a: &[u32],
    b: &[u32],
    c_blind: &[u32],
    u: &[u32],
    v: &[u32],
    dim: usize,
    epoch_seed: &[u8; 32],
    transcript_root: &[u8; 32],
    scratch_r: &mut [u32],
    scratch_br: &mut [u32],
    scratch_vr: &mut [u32],
    scratch_cr: &mut [u32],
) -> Result<(), PouwError> {
    let (n2, uv_len) = check_gemm_dims(dim)?;
    if a.len() != n2 || b.len() != n2 || c_blind.len() != n2 || u.len() != uv_len || v.len() != uv_len
        || scratch_r.len() != dim || scratch_br.len() != dim || scratch_vr.len() != BLIND_RANK_R || scratch_cr.len() != dim
    {
        return Err(PouwError::InvalidDimensions);
    }
    if a.iter().chain(b.iter()).chain(c_blind.iter()).chain(u.iter()).chain(v.iter()).any(|&x| x >= M31_PRIME) {
        return Err(PouwError::NonCanonicalFieldElement);
    }
    let mut blind_reader = init_blinding_xof(epoch_seed, dim);
    let mut diff = 0u32;
    for &got in u.iter().chain(v.iter()) {
        diff |= got ^ sample_m31_unbiased(&mut blind_reader);
    }
    if core::hint::black_box(diff) != 0 {
        return Err(PouwError::InvalidBlindingFactors);
    }
    let expected_root = compute_freivalds_transcript_root(epoch_seed, dim, a, b, u, v, c_blind);
    if !ct_eq_32(transcript_root, &expected_root) {
        return Err(PouwError::InvalidTranscriptRoot);
    }
    for round in 0u8..FREIVALDS_ROUNDS {
        let mut h = Shake256::default();
        h.update(b"qualia-pouw/freivalds-r/v2\0");
        h.update(epoch_seed);
        h.update(transcript_root);
        h.update(&[round]);
        let mut reader = h.finalize_xof();
        for slot in scratch_r.iter_mut() {
            *slot = sample_m31_unbiased(&mut reader);
        }
        for k in 0..dim {
            scratch_br[k] = dot_m31(&b[k * dim..(k + 1) * dim], scratch_r);
        }
        for r in 0..BLIND_RANK_R {
            scratch_vr[r] = dot_m31(&v[r * dim..(r + 1) * dim], scratch_br);
        }
        for i in 0..dim {
            scratch_cr[i] = dot_m31(&c_blind[i * dim..(i + 1) * dim], scratch_r);
        }
        for i in 0..dim {
            let rhs = m31_add(
                dot_m31(&a[i * dim..(i + 1) * dim], scratch_br),
                dot_m31(&u[i * BLIND_RANK_R..(i + 1) * BLIND_RANK_R], scratch_vr),
            );
            if reduce_m31_u32(scratch_cr[i]) != rhs {
                return Err(PouwError::FreivaldsRejected);
            }
        }
    }
    Ok(())
}

/// Cross-checks pairwise `M31` folding (`even + alpha * odd`) against Plonky3's `Mersenne31`.
#[cfg(feature = "alloc")]
pub fn verify_plonky3_m31_fold_equivalence(evals: &[u32], alpha: u32, expected_folded: &[u32]) -> bool {
    use p3_mersenne_31::Mersenne31;
    if evals.is_empty() || (evals.len() & 1) != 0 || expected_folded.len() != evals.len() / 2 {
        return false;
    }
    if alpha >= M31_PRIME || evals.iter().chain(expected_folded.iter()).any(|&x| x >= M31_PRIME) {
        return false;
    }
    let a = Mersenne31::new(alpha);
    evals.chunks_exact(2).zip(expected_folded.iter()).all(|(p, &exp)| {
        Mersenne31::new(reduce_m31_u32(p[0])) + a * Mersenne31::new(reduce_m31_u32(p[1]))
            == Mersenne31::new(reduce_m31_u32(exp))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ml_dsa::ExpandedSigningKey;
    use qualia_vault::{encode_mldsa65_vk, ML_DSA_65_SIG_LEN};

    struct CountHook(usize);
    impl NQuinLookupHook for CountHook {
        fn on_cell(&mut self, _row: usize, _col: usize, _val: u32) -> Option<NQuin> {
            self.0 += 1;
            None
        }
    }

    #[test]
    fn blinded_gemm_tiled_hook_and_epoch_bound_freivalds() {
        const D: usize = 36;
        let seed = [0x42u8; 32];
        let (mut a, mut b, mut cb, mut cc, mut cr) =
            ([0u32; D * D], [0u32; D * D], [0u32; D * D], [0u32; D * D], [0u32; D * D]);
        let (mut u, mut v, mut vb) =
            ([0u32; D * BLIND_RANK_R], [0u32; D * BLIND_RANK_R], [0u32; D * BLIND_RANK_R]);
        for i in 0..D * D {
            a[i] = ((i as u32) * 37 + 11) % M31_PRIME;
            b[i] = ((i as u32) * 53 + 7) % M31_PRIME;
        }
        expand_low_rank_blinding(&seed, D, &mut u, &mut v).unwrap();
        let mut hook = CountHook(0);
        blinded_m31_gemm_with_nquin_hook(&a, &b, &u, &v, D, &mut cb, Some(&mut hook)).unwrap();
        assert_eq!(hook.0, D * D);
        unblind_m31_gemm(&cb, &b, &u, &v, D, &mut cc, &mut vb).unwrap();
        for i in 0..D {
            for j in 0..D {
                cr[i * D + j] = (0..D).fold(0u32, |acc, k| m31_add(acc, m31_mul(a[i * D + k], b[k * D + j])));
            }
        }
        assert_eq!(cc, cr);
        let root = compute_freivalds_transcript_root(&seed, D, &a, &b, &u, &v, &cb);
        let (mut sr, mut sbr, mut svr, mut scr) = ([0u32; D], [0u32; D], [0u32; BLIND_RANK_R], [0u32; D]);
        verify_freivalds_m31(&a, &b, &cb, &u, &v, D, &seed, &root, &mut sr, &mut sbr, &mut svr, &mut scr).unwrap();

        let zeros_uv = [0u32; D * BLIND_RANK_R];
        let zero_root = compute_freivalds_transcript_root(&seed, D, &a, &b, &zeros_uv, &zeros_uv, &cb);
        assert_eq!(
            verify_freivalds_m31(&a, &b, &cb, &zeros_uv, &zeros_uv, D, &seed, &zero_root, &mut sr, &mut sbr, &mut svr, &mut scr),
            Err(PouwError::InvalidBlindingFactors)
        );
        let mut bad_a = a;
        bad_a[0] = m31_add(bad_a[0], 1);
        assert_eq!(
            verify_freivalds_m31(&bad_a, &b, &cb, &u, &v, D, &seed, &root, &mut sr, &mut sbr, &mut svr, &mut scr),
            Err(PouwError::InvalidTranscriptRoot)
        );
        let mut bad_c = cb;
        bad_c[5] ^= 1;
        let bad_c_root = compute_freivalds_transcript_root(&seed, D, &a, &b, &u, &v, &bad_c);
        assert_eq!(
            verify_freivalds_m31(&a, &b, &bad_c, &u, &v, D, &seed, &bad_c_root, &mut sr, &mut sbr, &mut svr, &mut scr),
            Err(PouwError::FreivaldsRejected)
        );
        let mut unred_a = a;
        unred_a[0] = M31_PRIME;
        let unred_root = compute_freivalds_transcript_root(&seed, D, &unred_a, &b, &u, &v, &cb);
        assert_eq!(
            verify_freivalds_m31(&unred_a, &b, &cb, &u, &v, D, &seed, &unred_root, &mut sr, &mut sbr, &mut svr, &mut scr),
            Err(PouwError::NonCanonicalFieldElement)
        );
        let mut unred_u = u; unred_u[0] = M31_PRIME;
        assert_eq!(
            verify_freivalds_m31(&a, &b, &cb, &unred_u, &v, D, &seed, &root, &mut sr, &mut sbr, &mut svr, &mut scr),
            Err(PouwError::NonCanonicalFieldElement)
        );
    }

    #[test]
    fn fri_multi_query_and_real_mldsa65_batch_verify() {
        let mut pks = [[0u8; qualia_vault::ML_DSA_65_PK_LEN]; 3];
        let mut sigs = [[0u8; ML_DSA_65_SIG_LEN]; 3];
        let msgs: [&[u8]; 3] = [b"tx-0", b"tx-1", b"tx-2"];
        let ctx = b"qualia:pouw:fri-batch:v2";
        for i in 0..3 {
            let sk = ExpandedSigningKey::<ml_dsa::MlDsa65>::from_seed(&[0x10 + i as u8; 32].into());
            pks[i] = encode_mldsa65_vk(&sk.verifying_key().clone());
            let sig = sk.sign_deterministic(msgs[i], ctx).unwrap();
            sigs[i].copy_from_slice(sig.encode().as_slice());
        }
        let items: [MlDsa65BatchItem<'_>; 3] = core::array::from_fn(|i| MlDsa65BatchItem {
            verifying_key_bytes: &pks[i], context: ctx, message: msgs[i], signature_bytes: &sigs[i],
        });
        let (proof, qs) = fold_and_verify_mldsa65_batch(&items, 7).unwrap();
        verify_fri_multi_query(&proof, &qs).unwrap();

        let mut bad_qs = qs;
        bad_qs[0].even_leaf.digest[0] ^= 1;
        assert_eq!(verify_fri_multi_query(&proof, &bad_qs), Err(PouwError::InvalidStarkProof));

        let mut bad_sig = sigs[1];
        bad_sig[0] ^= 0xFF;
        let bad_items = [items[0], MlDsa65BatchItem { signature_bytes: &bad_sig, ..items[1] }, items[2]];
        assert_eq!(fold_and_verify_mldsa65_batch(&bad_items, 7), Err(PouwError::InvalidMlDsaSignature));
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn plonky3_m31_fold_equivalence_check() {
        let evals = [1u32, 2, M31_PRIME - 1, 5, 123_456, 789_012, 0, M31_PRIME - 1];
        let alpha = 42_001u32;
        let mut folded = [0u32; 4];
        for i in 0..4 {
            folded[i] = m31_add(evals[2 * i], m31_mul(alpha, evals[2 * i + 1]));
        }
        assert!(verify_plonky3_m31_fold_equivalence(&evals, alpha, &folded));
        folded[2] = m31_add(folded[2], 1);
        assert!(!verify_plonky3_m31_fold_equivalence(&evals, alpha, &folded));
        let mut unred_evals = evals; unred_evals[6] = M31_PRIME;
        assert!(!verify_plonky3_m31_fold_equivalence(&unred_evals, alpha, &[m31_add(evals[0], m31_mul(alpha, evals[1])), m31_add(evals[2], m31_mul(alpha, evals[3])), m31_add(evals[4], m31_mul(alpha, evals[5])), m31_add(evals[6], m31_mul(alpha, evals[7]))]));
        assert!(!verify_plonky3_m31_fold_equivalence(&evals, M31_PRIME, &folded));
    }
}
