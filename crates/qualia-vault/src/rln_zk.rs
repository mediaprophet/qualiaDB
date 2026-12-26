// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Post-quantum 3-party ZKBoo (MPC-in-the-Head) zero-knowledge opening proofs for RLN `M31`
//! shares over `GF(M31_PRIME)` and `BLAKE3` (`R = 219`, `(2/3)^219 < 2^{-128}` PQ soundness).

use core::mem::{align_of, offset_of, size_of};
use zeroize::Zeroize;

use crate::abi::M31_PRIME;
use crate::ct_eq_32;
use crate::rln::{m31_add, m31_inv, m31_mul, m31_sub, RlnShare};
use crate::rln_zk_circuit::{
    build_public_outputs, commit_view, decode_anchor_32, derive_blinding_keys,
    derive_session_words, derive_slot_words, encode_anchor_32, eval_c0_state_raw,
    eval_c1_state_raw, eval_three_party, eval_two_party, sample_party_tape, ANCHOR_C0_TAG,
    ANCHOR_C1_TAG, RLN_ZK_MULTS, RLN_ZK_OUT_LEN, RLN_ZK_WITNESS_LEN,
};

/// ZKBoo repetition count achieving `(2/3)^219 < 2^{-128}` post-quantum soundness.
pub const RLN_ZK_ROUNDS: usize = 219;
/// Encoded byte length of a single [`RlnZkRound`] (`3 * 32 + (7 + 434) * 4 = 1_860`).
pub const RLN_ZK_ROUND_LEN: usize = 96 + (RLN_ZK_WITNESS_LEN + RLN_ZK_MULTS) * 4;
/// Encoded byte length of [`RlnZkLinearProof`] (`3 * 32 + 219 * 1_860 = 407_436`).
pub const RLN_ZK_PROOF_LEN: usize = 96 + RLN_ZK_ROUNDS * RLN_ZK_ROUND_LEN;

/// Single opened 2-party ZKBoo view transcript for the 434-gate Poseidon-M31 RLN circuit.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RlnZkRound {
    /// 256-bit seed of opened party `e`.
    pub seed_a: [u8; 32],
    /// 256-bit seed of opened party `(e + 1) mod 3`.
    pub seed_b: [u8; 32],
    /// Binding `BLAKE3` view commitment of unopened party `(e + 2) mod 3`.
    pub h_unopened: [u8; 32],
    /// Additive share of party `2` when `e in {1, 2}`; strictly `[0; 7]` when `e == 0`.
    pub p2_input: [u32; RLN_ZK_WITNESS_LEN],
    /// Multiplication gate output wires for opened party `(e + 1) mod 3`.
    pub view_b_mults: [u32; RLN_ZK_MULTS],
}

impl RlnZkRound {
    /// Zero-initialized round placeholder for in-place proof generation.
    pub const EMPTY: Self = Self {
        seed_a: [0u8; 32],
        seed_b: [0u8; 32],
        h_unopened: [0u8; 32],
        p2_input: [0u32; RLN_ZK_WITNESS_LEN],
        view_b_mults: [0u32; RLN_ZK_MULTS],
    };
}

/// Post-quantum ZKBoo proof binding `(c0, c1, session_context, epoch_slot, x, y)` in `GF(M31_PRIME)`.
///
/// Proves knowledge of `w = (a0, a0_inv, k0, k1, k2, k3, a1_inv)` satisfying:
/// 1. `a0 * a0_inv = 1 mod M31_PRIME` (`1 <= a0 < M31_PRIME`),
/// 2. `c0` encodes `poseidon4_24_dm([a0 + s0, k0 + s1, k1 + s2, k2 + s3], k)`,
/// 3. `st_slope = poseidon4_24_dm([a0 + slot0, k0 + slot1, k1 + slot2, k2 + slot3], k)`, `a1 = st_slope[0]`,
/// 4. `a1 * a1_inv = 1 mod M31_PRIME` (`1 <= a1 < M31_PRIME`),
/// 5. `c1` encodes `poseidon4_24_dm([a1, st_slope[1] + k1, st_slope[2] + k2, st_slope[3] + k3], k)`,
/// 6. `y = a0 + x * a1 mod M31_PRIME`.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RlnZkLinearProof {
    /// Session-re-randomized canonical 32-byte identity anchor `c0`.
    pub c0: [u8; 32],
    /// Deterministic hiding canonical 32-byte per-slot commitment `c1`.
    pub c1: [u8; 32],
    /// Fiat-Shamir `BLAKE3` challenge digest selecting `e_r in {0, 1, 2}` for all 219 rounds.
    pub challenge_digest: [u8; 32],
    /// Opened ZKBoo view transcripts for all 219 independent rounds.
    pub rounds: [RlnZkRound; RLN_ZK_ROUNDS],
}

impl RlnZkLinearProof {
    /// Zero-initialized proof placeholder for in-place generation without extra stack copies.
    pub const EMPTY: Self = Self {
        c0: [0u8; 32],
        c1: [0u8; 32],
        challenge_digest: [0u8; 32],
        rounds: [RlnZkRound::EMPTY; RLN_ZK_ROUNDS],
    };
}

impl Default for RlnZkLinearProof {
    fn default() -> Self {
        Self::EMPTY
    }
}

const _: () = {
    assert!(size_of::<RlnZkRound>() == RLN_ZK_ROUND_LEN);
    assert!(align_of::<RlnZkRound>() == 4);
    assert!(offset_of!(RlnZkRound, seed_a) == 0);
    assert!(offset_of!(RlnZkRound, seed_b) == 32);
    assert!(offset_of!(RlnZkRound, h_unopened) == 64);
    assert!(offset_of!(RlnZkRound, p2_input) == 96);
    assert!(offset_of!(RlnZkRound, view_b_mults) == 124);
    assert!(size_of::<RlnZkLinearProof>() == RLN_ZK_PROOF_LEN);
    assert!(align_of::<RlnZkLinearProof>() == 4);
    assert!(offset_of!(RlnZkLinearProof, c0) == 0);
    assert!(offset_of!(RlnZkLinearProof, c1) == 32);
    assert!(offset_of!(RlnZkLinearProof, challenge_digest) == 64);
    assert!(offset_of!(RlnZkLinearProof, rounds) == 96);
};

/// Computes the session-re-randomized 32-byte `c0` anchor for `a0 in 1..M31_PRIME`.
///
/// Distinct `session_context` values produce cryptographically unlinkable `c0` anchors.
pub fn compute_rln_session_c0_anchor(
    a0: u32,
    entity_blinding_salt: &[u8; 32],
    session_context: &[u8; 32],
) -> Option<[u8; 32]> {
    if a0 == 0 || a0 >= M31_PRIME {
        return None;
    }
    let st_c0 = eval_c0_state_raw(a0, entity_blinding_salt, session_context);
    Some(encode_anchor_32(ANCHOR_C0_TAG, st_c0))
}

/// Computes the default-context (`[0u8; 32]`) 32-byte `c0` anchor for `a0 in 1..M31_PRIME`.
pub fn compute_rln_c0_anchor(a0: u32, entity_blinding_salt: &[u8; 32]) -> Option<[u8; 32]> {
    compute_rln_session_c0_anchor(a0, entity_blinding_salt, &[0u8; 32])
}

/// Computes the deterministic hiding 32-byte per-slot commitment `c1` for `(a0, salt, epoch_slot)`.
///
/// Returns `None` if `a0` or the derived slot slope `a1` falls outside `1..M31_PRIME`.
pub fn compute_rln_c1_commitment(
    a0: u32,
    entity_blinding_salt: &[u8; 32],
    epoch_slot: u32,
) -> Option<[u8; 32]> {
    if a0 == 0 || a0 >= M31_PRIME {
        return None;
    }
    let (st_slope, st_c1) = eval_c1_state_raw(a0, entity_blinding_salt, epoch_slot);
    if st_slope[0] == 0 {
        return None;
    }
    Some(encode_anchor_32(ANCHOR_C1_TAG, st_c1))
}

fn init_fs_hasher(
    c0: &[u8; 32],
    c1: &[u8; 32],
    session_context: &[u8; 32],
    share: &RlnShare,
) -> blake3::Hasher {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-vault/rln-zkboo-fs/v2\0");
    h.update(c0);
    h.update(c1);
    h.update(session_context);
    h.update(&share.epoch_slot.to_le_bytes());
    h.update(&share.x.to_le_bytes());
    h.update(&share.y.to_le_bytes());
    h
}

fn absorb_round_fs(
    fs: &mut blake3::Hasher,
    hs: &[[u8; 32]; 3],
    outs: &[[u32; RLN_ZK_OUT_LEN]; 3],
) {
    let mut buf = [0u8; 96 + 3 * RLN_ZK_OUT_LEN * 4];
    buf[0..32].copy_from_slice(&hs[0]);
    buf[32..64].copy_from_slice(&hs[1]);
    buf[64..96].copy_from_slice(&hs[2]);
    let mut pos = 96usize;
    for party_out in outs {
        for &word in party_out {
            buf[pos..pos + 4].copy_from_slice(&word.to_le_bytes());
            pos += 4;
        }
    }
    fs.update(&buf);
}

fn derive_challenges(challenge_digest: &[u8; 32]) -> [u8; RLN_ZK_ROUNDS] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-vault/rln-zkboo-chal/v2\0");
    h.update(challenge_digest);
    let mut xof = h.finalize_xof();
    let mut buf = [0u8; 256];
    xof.fill(&mut buf);
    let mut pos = 0usize;
    let mut challenges = [0u8; RLN_ZK_ROUNDS];
    for slot in &mut challenges {
        loop {
            let b = if pos < buf.len() {
                let v = buf[pos];
                pos += 1;
                v
            } else {
                let mut extra = [0u8; 1];
                xof.fill(&mut extra);
                extra[0]
            };
            // 255 = 85 * 3 gives exact zero-bias sampling in {0, 1, 2}.
            if b < 255 {
                *slot = b % 3;
                break;
            }
        }
    }
    challenges
}

fn derive_round_seeds(seed_root: &[u8; 32], round_idx: usize) -> [[u8; 32]; 3] {
    let r_le = (round_idx as u16).to_le_bytes();
    let mut out = [[0u8; 32]; 3];
    for (p, slot) in out.iter_mut().enumerate() {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-vault/rln-zkboo-seed/v2\0");
        h.update(seed_root);
        h.update(&r_le);
        h.update(&[p as u8]);
        *slot = *h.finalize().as_bytes();
    }
    out
}

/// Writes a session-bound post-quantum ZKBoo RLN opening proof directly into `out`.
///
/// Avoids copying `RlnZkLinearProof` (`407_436` bytes) across the stack in hot paths.
pub fn create_rln_zk_proof_for_session_into(
    a0: u32,
    share: &RlnShare,
    entity_blinding_salt: &[u8; 32],
    session_context: &[u8; 32],
    commitment_salt: &[u8; 32],
    out: &mut RlnZkLinearProof,
) -> Option<()> {
    if a0 == 0 || a0 >= M31_PRIME || share.x == 0 || share.x >= M31_PRIME || share.y >= M31_PRIME {
        return None;
    }
    let a0_inv = m31_inv(a0)?;
    let (st_slope, st_c1) = eval_c1_state_raw(a0, entity_blinding_salt, share.epoch_slot);
    let a1 = st_slope[0];
    if a1 == 0 {
        return None;
    }
    if m31_add(a0, m31_mul(a1, share.x)) != share.y {
        return None;
    }
    let a1_inv = m31_inv(a1)?;

    let mut k = derive_blinding_keys(entity_blinding_salt);
    let mut w = [a0, a0_inv, k[0], k[1], k[2], k[3], a1_inv];
    k.zeroize();

    let st_c0 = eval_c0_state_raw(a0, entity_blinding_salt, session_context);
    let c0 = encode_anchor_32(ANCHOR_C0_TAG, st_c0);
    let c1 = encode_anchor_32(ANCHOR_C1_TAG, st_c1);
    let session_words = derive_session_words(session_context);
    let slot_words = derive_slot_words(share.epoch_slot);
    let public_out = build_public_outputs(st_c0, st_c1, share);

    let mut root_h = blake3::Hasher::new();
    root_h.update(b"qualia-vault/rln-zkboo-root/v2\0");
    root_h.update(&a0.to_le_bytes());
    root_h.update(entity_blinding_salt);
    root_h.update(commitment_salt);
    root_h.update(session_context);
    root_h.update(&share.epoch_slot.to_le_bytes());
    root_h.update(&share.x.to_le_bytes());
    root_h.update(&share.y.to_le_bytes());
    let mut seed_root = *root_h.finalize().as_bytes();

    let mut h_all = [[[0u8; 32]; 3]; RLN_ZK_ROUNDS];
    let mut fs = init_fs_hasher(&c0, &c1, session_context, share);
    let mut w_shares = [[0u32; RLN_ZK_WITNESS_LEN]; 3];
    let mut tapes = [[0u32; RLN_ZK_MULTS]; 3];
    let mut mults = [[0u32; RLN_ZK_MULTS]; 3];
    let mut outs = [[0u32; RLN_ZK_OUT_LEN]; 3];

    for (r, h_round) in h_all.iter_mut().enumerate() {
        let mut seeds = derive_round_seeds(&seed_root, r);
        sample_party_tape(&seeds[0], 0, &mut w_shares[0], &mut tapes[0]);
        sample_party_tape(&seeds[1], 1, &mut w_shares[1], &mut tapes[1]);
        sample_party_tape(&seeds[2], 2, &mut w_shares[2], &mut tapes[2]);
        for i in 0..RLN_ZK_WITNESS_LEN {
            w_shares[2][i] = m31_sub(w[i], m31_add(w_shares[0][i], w_shares[1][i]));
        }
        eval_three_party(&w_shares, &tapes, &session_words, &slot_words, share.x, &mut mults, &mut outs);
        for j in 0..RLN_ZK_OUT_LEN {
            debug_assert_eq!(m31_add(m31_add(outs[0][j], outs[1][j]), outs[2][j]), public_out[j]);
        }
        h_round[0] = commit_view(r, 0, &seeds[0], None, &mults[0]);
        h_round[1] = commit_view(r, 1, &seeds[1], None, &mults[1]);
        h_round[2] = commit_view(r, 2, &seeds[2], Some(&w_shares[2]), &mults[2]);
        absorb_round_fs(&mut fs, h_round, &outs);
        seeds.zeroize();
    }

    let challenge_digest = *fs.finalize().as_bytes();
    let challenges = derive_challenges(&challenge_digest);
    out.c0 = c0;
    out.c1 = c1;
    out.challenge_digest = challenge_digest;

    for (r, (&e_u8, h_round)) in challenges.iter().zip(h_all.iter()).enumerate() {
        let e = e_u8 as usize;
        let e_next = (e + 1) % 3;
        let e_unopened = (e + 2) % 3;
        let mut seeds = derive_round_seeds(&seed_root, r);
        sample_party_tape(&seeds[0], 0, &mut w_shares[0], &mut tapes[0]);
        sample_party_tape(&seeds[1], 1, &mut w_shares[1], &mut tapes[1]);
        sample_party_tape(&seeds[2], 2, &mut w_shares[2], &mut tapes[2]);
        for i in 0..RLN_ZK_WITNESS_LEN {
            w_shares[2][i] = m31_sub(w[i], m31_add(w_shares[0][i], w_shares[1][i]));
        }
        eval_three_party(&w_shares, &tapes, &session_words, &slot_words, share.x, &mut mults, &mut outs);
        out.rounds[r] = RlnZkRound {
            seed_a: seeds[e],
            seed_b: seeds[e_next],
            h_unopened: h_round[e_unopened],
            p2_input: if e == 0 { [0u32; RLN_ZK_WITNESS_LEN] } else { w_shares[2] },
            view_b_mults: mults[e_next],
        };
        seeds.zeroize();
    }

    w.zeroize();
    seed_root.zeroize();
    w_shares.zeroize();
    tapes.zeroize();
    mults.zeroize();
    outs.zeroize();
    h_all.zeroize();
    Some(())
}

/// Generates a session-bound post-quantum ZKBoo RLN opening proof.
pub fn create_rln_zk_proof_for_session(
    a0: u32,
    share: &RlnShare,
    entity_blinding_salt: &[u8; 32],
    session_context: &[u8; 32],
    commitment_salt: &[u8; 32],
) -> Option<RlnZkLinearProof> {
    let mut proof = RlnZkLinearProof::EMPTY;
    create_rln_zk_proof_for_session_into(
        a0,
        share,
        entity_blinding_salt,
        session_context,
        commitment_salt,
        &mut proof,
    )?;
    Some(proof)
}

/// Generates a default-context (`[0u8; 32]`) post-quantum ZKBoo RLN opening proof.
pub fn create_rln_zk_proof(
    a0: u32,
    share: &RlnShare,
    entity_blinding_salt: &[u8; 32],
    commitment_salt: &[u8; 32],
) -> Option<RlnZkLinearProof> {
    create_rln_zk_proof_for_session(a0, share, entity_blinding_salt, &[0u8; 32], commitment_salt)
}

/// Verifies a session-bound post-quantum ZKBoo RLN opening proof against `expected_c0_anchor`.
pub fn verify_rln_zk_proof_for_session(
    proof: &RlnZkLinearProof,
    share: &RlnShare,
    expected_c0_anchor: &[u8; 32],
    session_context: &[u8; 32],
) -> bool {
    if share.x == 0 || share.x >= M31_PRIME || share.y >= M31_PRIME {
        return false;
    }
    if !ct_eq_32(&proof.c0, expected_c0_anchor) {
        return false;
    }
    let c0_words = match decode_anchor_32(ANCHOR_C0_TAG, &proof.c0) {
        Some(w) => w,
        None => return false,
    };
    let c1_words = match decode_anchor_32(ANCHOR_C1_TAG, &proof.c1) {
        Some(w) => w,
        None => return false,
    };

    let session_words = derive_session_words(session_context);
    let slot_words = derive_slot_words(share.epoch_slot);
    let public_out = build_public_outputs(c0_words, c1_words, share);
    let challenges = derive_challenges(&proof.challenge_digest);
    let mut fs = init_fs_hasher(&proof.c0, &proof.c1, session_context, share);

    let mut wa = [0u32; RLN_ZK_WITNESS_LEN];
    let mut wb = [0u32; RLN_ZK_WITNESS_LEN];
    let mut ta = [0u32; RLN_ZK_MULTS];
    let mut tb = [0u32; RLN_ZK_MULTS];
    let mut mults_a = [0u32; RLN_ZK_MULTS];
    let mut outs = [[0u32; RLN_ZK_OUT_LEN]; 2];
    let mut out_c = [0u32; RLN_ZK_OUT_LEN];

    for (r, (&e, round)) in challenges.iter().zip(proof.rounds.iter()).enumerate() {
        if round.view_b_mults.iter().any(|&v| v >= M31_PRIME) {
            return false;
        }
        if e == 0 {
            if round.p2_input != [0u32; RLN_ZK_WITNESS_LEN] {
                return false;
            }
        } else if round.p2_input.iter().any(|&v| v >= M31_PRIME) {
            return false;
        }

        let e_next = (e + 1) % 3;
        sample_party_tape(&round.seed_a, e, &mut wa, &mut ta);
        sample_party_tape(&round.seed_b, e_next, &mut wb, &mut tb);
        if e == 1 {
            wb = round.p2_input;
        } else if e == 2 {
            wa = round.p2_input;
        }

        eval_two_party(
            e,
            &[wa, wb],
            &[ta, tb],
            &round.view_b_mults,
            &session_words,
            &slot_words,
            share.x,
            &mut mults_a,
            &mut outs,
        );
        for j in 0..RLN_ZK_OUT_LEN {
            out_c[j] = m31_sub(public_out[j], m31_add(outs[0][j], outs[1][j]));
        }

        let ha = commit_view(
            r,
            e,
            &round.seed_a,
            if e == 2 { Some(&round.p2_input) } else { None },
            &mults_a,
        );
        let hb = commit_view(
            r,
            e_next,
            &round.seed_b,
            if e_next == 2 { Some(&round.p2_input) } else { None },
            &round.view_b_mults,
        );
        let hc = round.h_unopened;
        let (hs, os) = match e {
            0 => ([ha, hb, hc], [outs[0], outs[1], out_c]),
            1 => ([hc, ha, hb], [out_c, outs[0], outs[1]]),
            _ => ([hb, hc, ha], [outs[1], out_c, outs[0]]),
        };
        absorb_round_fs(&mut fs, &hs, &os);
    }

    let computed = *fs.finalize().as_bytes();
    ct_eq_32(&computed, &proof.challenge_digest)
}

/// Verifies a default-context (`[0u8; 32]`) post-quantum ZKBoo RLN opening proof.
pub fn verify_rln_zk_proof(
    proof: &RlnZkLinearProof,
    share: &RlnShare,
    expected_c0_anchor: &[u8; 32],
) -> bool {
    verify_rln_zk_proof_for_session(proof, share, expected_c0_anchor, &[0u8; 32])
}
