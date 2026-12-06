//! Pure-Rust RFC 8554 Leighton-Micali Hash-Based Signatures (LMS / LM-OTS, SHA-256).
//!
//! Supports `LMS_SHA256_M32_H5..H25` and `LMS_SHA256_M24_H5..H25` with
//! `LMOTS_SHA256_N32_W{1,2,4,8}` and `LMOTS_SHA256_N24_W{1,2,4,8}` for verification,
//! and deterministic seed-based signing for `LMS_SHA256_M32_H5` / `H10`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::crypto::network::errors::CryptoError;

pub const D_PBLC: [u8; 2] = [0x80, 0x80];
pub const D_MESG: [u8; 2] = [0x81, 0x81];
pub const D_LEAF: [u8; 2] = [0x82, 0x82];
pub const D_INTR: [u8; 2] = [0x83, 0x83];

pub const LMS_SHA256_M32_H5: u32 = 5;
pub const LMS_SHA256_M32_H10: u32 = 6;
pub const LMOTS_SHA256_N32_W8: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LmotsParams {
    pub typecode: u32,
    pub n: usize,
    pub w: usize,
    pub p: usize,
    pub ls: usize,
}

impl LmotsParams {
    pub fn from_typecode(tc: u32) -> Result<Self, CryptoError> {
        match tc {
            1 => Ok(Self { typecode: 1, n: 32, w: 1, p: 265, ls: 7 }),
            2 => Ok(Self { typecode: 2, n: 32, w: 2, p: 133, ls: 6 }),
            3 => Ok(Self { typecode: 3, n: 32, w: 4, p: 67, ls: 4 }),
            4 => Ok(Self { typecode: 4, n: 32, w: 8, p: 34, ls: 0 }),
            5 => Ok(Self { typecode: 5, n: 24, w: 1, p: 200, ls: 8 }),
            6 => Ok(Self { typecode: 6, n: 24, w: 2, p: 101, ls: 6 }),
            7 => Ok(Self { typecode: 7, n: 24, w: 4, p: 51, ls: 4 }),
            8 => Ok(Self { typecode: 8, n: 24, w: 8, p: 26, ls: 0 }),
            _ => Err(CryptoError::Unsupported),
        }
    }

    #[inline]
    pub const fn sig_len(self) -> usize {
        4 + self.n + self.p * self.n
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LmsParams {
    pub typecode: u32,
    pub m: usize,
    pub h: usize,
}

impl LmsParams {
    pub fn from_typecode(tc: u32) -> Result<Self, CryptoError> {
        match tc {
            5 => Ok(Self { typecode: 5, m: 32, h: 5 }),
            6 => Ok(Self { typecode: 6, m: 32, h: 10 }),
            7 => Ok(Self { typecode: 7, m: 32, h: 15 }),
            8 => Ok(Self { typecode: 8, m: 32, h: 20 }),
            9 => Ok(Self { typecode: 9, m: 32, h: 25 }),
            10 => Ok(Self { typecode: 10, m: 24, h: 5 }),
            11 => Ok(Self { typecode: 11, m: 24, h: 10 }),
            12 => Ok(Self { typecode: 12, m: 24, h: 15 }),
            13 => Ok(Self { typecode: 13, m: 24, h: 20 }),
            14 => Ok(Self { typecode: 14, m: 24, h: 25 }),
            _ => Err(CryptoError::Unsupported),
        }
    }

    #[inline]
    pub const fn max_leaves(self) -> u64 {
        1u64 << self.h
    }

    #[inline]
    pub const fn pk_len(self) -> usize {
        4 + 4 + 16 + self.m
    }
}

/// RFC 8554 §3.1.3 `coef(S, i, w)`: extracts the `i`-th `w`-bit coefficient from `s`.
#[inline]
fn coef(s: &[u8], i: usize, w: usize) -> usize {
    let per_byte = 8 / w;
    let byte = s[i / per_byte];
    let shift = 8 - w * ((i % per_byte) + 1);
    let mask = ((1u16 << w) - 1) as u8;
    ((byte >> shift) & mask) as usize
}

/// RFC 8554 §4.4 `cksm(Q)`: 16-bit Winternitz checksum over `q`.
fn checksum(q: &[u8], params: LmotsParams) -> u16 {
    let max_val = (1usize << params.w) - 1;
    let u = (8 * params.n) / params.w;
    let mut sum: u32 = 0;
    for i in 0..u {
        sum += (max_val - coef(q, i, params.w)) as u32;
    }
    ((sum << params.ls) & 0xFFFF) as u16
}

fn sha256_trunc(data_slices: &[&[u8]], m: usize, out: &mut [u8]) {
    let mut h = Sha256::new();
    for s in data_slices {
        h.update(s);
    }
    let digest = h.finalize();
    out[..m].copy_from_slice(&digest[..m]);
}

/// Derives RFC 8554 Appendix A per-chain OTS secret `x[i]` from `(I, q, i, seed)`.
fn derive_ots_secret(id: &[u8; 16], q: u32, i: u16, seed: &[u8; 32], m: usize, out: &mut [u8]) {
    sha256_trunc(
        &[id, &q.to_be_bytes(), &i.to_be_bytes(), &[0xFF], seed],
        m,
        out,
    );
}

/// Iterates LM-OTS hash chain from step `start` to `end` (exclusive).
fn chain_step(id: &[u8; 16], q: u32, i: u16, start: usize, end: usize, m: usize, buf: &mut [u8]) {
    let q_be = q.to_be_bytes();
    let i_be = i.to_be_bytes();
    let mut tmp = [0u8; 32];
    for j in start..end {
        sha256_trunc(&[id, &q_be, &i_be, &[j as u8], &buf[..m]], m, &mut tmp);
        buf[..m].copy_from_slice(&tmp[..m]);
    }
}

/// Computes the LM-OTS public key `K` for leaf `q`.
pub fn lmots_public_key(
    id: &[u8; 16],
    q: u32,
    seed: &[u8; 32],
    params: LmotsParams,
) -> [u8; 32] {
    let max_step = (1usize << params.w) - 1;
    let mut h = Sha256::new();
    h.update(id);
    h.update(q.to_be_bytes());
    h.update(D_PBLC);

    let mut chain = Zeroizing::new([0u8; 32]);
    for i in 0..params.p {
        derive_ots_secret(id, q, i as u16, seed, params.n, &mut chain[..]);
        chain_step(id, q, i as u16, 0, max_step, params.n, &mut chain[..]);
        h.update(&chain[..params.n]);
    }
    let digest = h.finalize();
    let mut out = [0u8; 32];
    out[..params.n].copy_from_slice(&digest[..params.n]);
    out
}

/// Builds the full LMS Merkle tree `T[1 .. 2^(h+1)]` (1-indexed; `T[0]` unused).
pub fn build_lms_tree(
    id: &[u8; 16],
    seed: &[u8; 32],
    lms: LmsParams,
    lmots: LmotsParams,
) -> Vec<[u8; 32]> {
    let leaves = 1usize << lms.h;
    let mut tree = vec![[0u8; 32]; 2 * leaves];
    for q in 0..leaves {
        let k = lmots_public_key(id, q as u32, seed, lmots);
        let r = (leaves + q) as u32;
        let mut node = [0u8; 32];
        sha256_trunc(&[id, &r.to_be_bytes(), &D_LEAF, &k[..lms.m]], lms.m, &mut node);
        tree[leaves + q] = node;
    }
    for r in (1..leaves).rev() {
        let mut node = [0u8; 32];
        let left = tree[2 * r];
        let right = tree[2 * r + 1];
        sha256_trunc(
            &[id, &(r as u32).to_be_bytes(), &D_INTR, &left[..lms.m], &right[..lms.m]],
            lms.m,
            &mut node,
        );
        tree[r] = node;
    }
    tree
}

/// Signs `message` at leaf index `q` using RFC 8554 LMS + LM-OTS, returning wire signature bytes.
pub fn lms_sign(
    id: &[u8; 16],
    seed: &[u8; 32],
    tree: &[[u8; 32]],
    q: u32,
    message: &[u8],
    lms: LmsParams,
    lmots: LmotsParams,
) -> Result<Vec<u8>, CryptoError> {
    if (q as u64) >= lms.max_leaves() {
        return Err(CryptoError::BudgetExhausted);
    }
    // Derive deterministic per-leaf salt C from (seed, I, q, message) so same leaf/msg is deterministic
    // while distinct leaves/messages get independent cryptographic randomness.
    let mut c_buf = [0u8; 32];
    sha256_trunc(
        &[b"qualia:lms:salt:v1", id, &q.to_be_bytes(), seed, message],
        lmots.n,
        &mut c_buf,
    );

    let mut q_hash = [0u8; 34];
    {
        let mut h = Sha256::new();
        h.update(id);
        h.update(q.to_be_bytes());
        h.update(D_MESG);
        h.update(&c_buf[..lmots.n]);
        h.update(message);
        let digest = h.finalize();
        q_hash[..lmots.n].copy_from_slice(&digest[..lmots.n]);
    }
    let ck = checksum(&q_hash[..lmots.n], lmots);
    q_hash[lmots.n..lmots.n + 2].copy_from_slice(&ck.to_be_bytes());

    let total_len = 4 + lmots.sig_len() + 4 + lms.h * lms.m;
    let mut sig = Vec::with_capacity(total_len);
    sig.extend_from_slice(&q.to_be_bytes());
    sig.extend_from_slice(&lmots.typecode.to_be_bytes());
    sig.extend_from_slice(&c_buf[..lmots.n]);

    let mut chain = Zeroizing::new([0u8; 32]);
    for i in 0..lmots.p {
        let a = coef(&q_hash[..lmots.n + 2], i, lmots.w);
        derive_ots_secret(id, q, i as u16, seed, lmots.n, &mut chain[..]);
        chain_step(id, q, i as u16, 0, a, lmots.n, &mut chain[..]);
        sig.extend_from_slice(&chain[..lmots.n]);
    }

    sig.extend_from_slice(&lms.typecode.to_be_bytes());
    let mut r = (1usize << lms.h) + (q as usize);
    for _ in 0..lms.h {
        let sibling = r ^ 1;
        sig.extend_from_slice(&tree[sibling][..lms.m]);
        r >>= 1;
    }
    Ok(sig)
}

/// Verifies an RFC 8554 LMS signature against parsed public key components in constant time.
pub fn lms_verify(
    pk_lms_type: u32,
    pk_lmots_type: u32,
    id: &[u8; 16],
    root: &[u8],
    message: &[u8],
    sig_bytes: &[u8],
) -> Result<(), CryptoError> {
    let lms = LmsParams::from_typecode(pk_lms_type)?;
    let lmots = LmotsParams::from_typecode(pk_lmots_type)?;
    if lms.m != lmots.n || root.len() != lms.m {
        return Err(CryptoError::Malformed);
    }

    let expected_len = 4 + lmots.sig_len() + 4 + lms.h * lms.m;
    if sig_bytes.len() < expected_len {
        return Err(CryptoError::Truncated);
    }
    if sig_bytes.len() != expected_len {
        return Err(CryptoError::Malformed);
    }

    let q = u32::from_be_bytes(sig_bytes[0..4].try_into().unwrap());
    if (q as u64) >= lms.max_leaves() {
        return Err(CryptoError::Unauthorized);
    }
    let sig_lmots_type = u32::from_be_bytes(sig_bytes[4..8].try_into().unwrap());
    if sig_lmots_type != pk_lmots_type {
        return Err(CryptoError::Unauthorized);
    }

    let c = &sig_bytes[8..8 + lmots.n];
    let y_start = 8 + lmots.n;
    let y_end = y_start + lmots.p * lmots.n;
    let sig_lms_type = u32::from_be_bytes(sig_bytes[y_end..y_end + 4].try_into().unwrap());
    if sig_lms_type != pk_lms_type {
        return Err(CryptoError::Unauthorized);
    }
    let path = &sig_bytes[y_end + 4..];

    // Step 1: Reconstruct Q || cksm(Q)
    let mut q_hash = [0u8; 34];
    {
        let mut h = Sha256::new();
        h.update(id);
        h.update(q.to_be_bytes());
        h.update(D_MESG);
        h.update(c);
        h.update(message);
        let digest = h.finalize();
        q_hash[..lmots.n].copy_from_slice(&digest[..lmots.n]);
    }
    let ck = checksum(&q_hash[..lmots.n], lmots);
    q_hash[lmots.n..lmots.n + 2].copy_from_slice(&ck.to_be_bytes());

    // Step 2: Complete LM-OTS chains to recover Kc
    let max_step = (1usize << lmots.w) - 1;
    let mut kc_hash = Sha256::new();
    kc_hash.update(id);
    kc_hash.update(q.to_be_bytes());
    kc_hash.update(D_PBLC);
    let mut chain = [0u8; 32];
    for i in 0..lmots.p {
        let a = coef(&q_hash[..lmots.n + 2], i, lmots.w);
        let off = y_start + i * lmots.n;
        chain[..lmots.n].copy_from_slice(&sig_bytes[off..off + lmots.n]);
        chain_step(id, q, i as u16, a, max_step, lmots.n, &mut chain);
        kc_hash.update(&chain[..lmots.n]);
    }
    let kc_digest = kc_hash.finalize();

    // Step 3: Walk Merkle authentication path to candidate root Tc
    let mut node_num = (1u64 << lms.h) + (q as u64);
    let mut tmp = [0u8; 32];
    sha256_trunc(
        &[id, &(node_num as u32).to_be_bytes(), &D_LEAF, &kc_digest[..lms.m]],
        lms.m,
        &mut tmp,
    );

    let mut next = [0u8; 32];
    for level in 0..lms.h {
        let sib = &path[level * lms.m..(level + 1) * lms.m];
        let parent = (node_num >> 1) as u32;
        if (node_num & 1) == 1 {
            sha256_trunc(&[id, &parent.to_be_bytes(), &D_INTR, sib, &tmp[..lms.m]], lms.m, &mut next);
        } else {
            sha256_trunc(&[id, &parent.to_be_bytes(), &D_INTR, &tmp[..lms.m], sib], lms.m, &mut next);
        }
        tmp[..lms.m].copy_from_slice(&next[..lms.m]);
        node_num >>= 1;
    }

    if bool::from(tmp[..lms.m].ct_eq(root)) {
        Ok(())
    } else {
        Err(CryptoError::Unauthorized)
    }
}
