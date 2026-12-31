//! Shared PQ selective-disclosure signing and Merkle tree primitives (`SD-CBOR-LD` & `SD-NQuin`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::mldsa::{
    self, MlDsaPublicKey, MlDsaSecretKey, MlDsaSignature, MlDsaVariant,
};
use crate::crypto::network::slh_dsa::{
    self, SlhDsaPublicKey, SlhDsaSecretKey, SlhDsaSignature, SlhDsaVariant,
};

const NODE_DOMAIN: &str = "qualia:pq-sd:node:v1";
const ROOT_SIG_CTX: &[u8] = b"qualia:pq-sd:root-sig:v1";

/// Supported PQ root-signature algorithms for selective-disclosure credentials.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PqSdAlg {
    MlDsa87,
    SlhDsaSha2_128s,
    SlhDsaSha2_256s,
}

impl PqSdAlg {
    pub(crate) fn alg_tag(self) -> u8 {
        match self {
            Self::MlDsa87 => 1,
            Self::SlhDsaSha2_128s => 2,
            Self::SlhDsaSha2_256s => 3,
        }
    }
}

/// Public verifying key for a PQ selective-disclosure issuer.
#[derive(Clone, Debug)]
pub enum PqSdPublicKey {
    MlDsa87(Box<MlDsaPublicKey>),
    SlhDsa(Box<SlhDsaPublicKey>),
}

/// Zeroizing secret signing key for a PQ selective-disclosure issuer.
pub(crate) enum PqSdSecretKey {
    MlDsa87(Box<MlDsaSecretKey>),
    SlhDsa(Box<SlhDsaSecretKey>),
}

impl Zeroize for PqSdSecretKey {
    fn zeroize(&mut self) {
        match self {
            Self::MlDsa87(sk) => sk.zeroize(),
            Self::SlhDsa(sk) => sk.zeroize(),
        }
    }
}

impl ZeroizeOnDrop for PqSdSecretKey {}

impl Drop for PqSdSecretKey {
    fn drop(&mut self) {
        self.zeroize();
    }
}

pub(crate) fn keygen_sd_pair(
    alg: PqSdAlg,
    seed: &[u8; 32],
) -> Result<(PqSdSecretKey, PqSdPublicKey), CryptoError> {
    match alg {
        PqSdAlg::MlDsa87 => {
            let (sk, pk) = mldsa::keygen_from_seed_variant(MlDsaVariant::MlDsa87, seed)?;
            Ok((
                PqSdSecretKey::MlDsa87(Box::new(sk)),
                PqSdPublicKey::MlDsa87(Box::new(pk)),
            ))
        }
        PqSdAlg::SlhDsaSha2_128s => {
            let (sk, pk) = slh_dsa::keygen_from_master_seed(SlhDsaVariant::Sha2_128s, seed)?;
            Ok((
                PqSdSecretKey::SlhDsa(Box::new(sk)),
                PqSdPublicKey::SlhDsa(Box::new(pk)),
            ))
        }
        PqSdAlg::SlhDsaSha2_256s => {
            let (sk, pk) = slh_dsa::keygen_from_master_seed(SlhDsaVariant::Sha2_256s, seed)?;
            Ok((
                PqSdSecretKey::SlhDsa(Box::new(sk)),
                PqSdPublicKey::SlhDsa(Box::new(pk)),
            ))
        }
    }
}

pub(crate) fn sign_sd_root(
    alg: PqSdAlg,
    sk: &PqSdSecretKey,
    msg: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    match (alg, sk) {
        (PqSdAlg::MlDsa87, PqSdSecretKey::MlDsa87(k)) => {
            Ok(mldsa::sign_deterministic(k, msg, ROOT_SIG_CTX)?.as_bytes().to_vec())
        }
        (PqSdAlg::SlhDsaSha2_128s | PqSdAlg::SlhDsaSha2_256s, PqSdSecretKey::SlhDsa(k)) => {
            Ok(slh_dsa::sign_deterministic(k.variant(), k, msg, ROOT_SIG_CTX)?.as_bytes().to_vec())
        }
        _ => Err(CryptoError::Unauthorized),
    }
}

pub(crate) fn verify_sd_root(
    alg: PqSdAlg,
    pk: &PqSdPublicKey,
    msg: &[u8],
    sig: &[u8],
) -> Result<(), CryptoError> {
    match (alg, pk) {
        (PqSdAlg::MlDsa87, PqSdPublicKey::MlDsa87(k)) => {
            let parsed = MlDsaSignature::try_from_slice(MlDsaVariant::MlDsa87, sig)?;
            mldsa::verify_with_context(k, msg, ROOT_SIG_CTX, &parsed)
        }
        (PqSdAlg::SlhDsaSha2_128s, PqSdPublicKey::SlhDsa(k)) => {
            let parsed = SlhDsaSignature::try_from_slice(SlhDsaVariant::Sha2_128s, sig)?;
            slh_dsa::verify(SlhDsaVariant::Sha2_128s, k, msg, ROOT_SIG_CTX, &parsed)
        }
        (PqSdAlg::SlhDsaSha2_256s, PqSdPublicKey::SlhDsa(k)) => {
            let parsed = SlhDsaSignature::try_from_slice(SlhDsaVariant::Sha2_256s, sig)?;
            slh_dsa::verify(SlhDsaVariant::Sha2_256s, k, msg, ROOT_SIG_CTX, &parsed)
        }
        _ => Err(CryptoError::Unauthorized),
    }
}

pub(crate) fn hash_merkle_node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new_derive_key(NODE_DOMAIN);
    h.update(left);
    h.update(right);
    *h.finalize().as_bytes()
}

pub(crate) fn build_merkle_levels(leaves: &[[u8; 32]]) -> Vec<Vec<[u8; 32]>> {
    if leaves.is_empty() {
        return vec![vec![[0u8; 32]]];
    }
    let mut size = leaves.len().next_power_of_two();
    if size == 0 {
        size = 1;
    }
    let mut cur = Vec::with_capacity(size);
    cur.extend_from_slice(leaves);
    let pad = *blake3::Hasher::new_derive_key("qualia:pq-sd:empty-leaf:v1")
        .finalize()
        .as_bytes();
    while cur.len() < size {
        cur.push(pad);
    }
    let mut levels = vec![cur];
    while levels.last().unwrap().len() > 1 {
        let prev = levels.last().unwrap();
        let mut next = Vec::with_capacity(prev.len() / 2);
        for pair in prev.chunks_exact(2) {
            next.push(hash_merkle_node(&pair[0], &pair[1]));
        }
        levels.push(next);
    }
    levels
}

pub(crate) fn merkle_branch(levels: &[Vec<[u8; 32]>], index: usize) -> Vec<([u8; 32], bool)> {
    let mut idx = index;
    let mut branch = Vec::with_capacity(levels.len().saturating_sub(1));
    for level in &levels[..levels.len().saturating_sub(1)] {
        let sib_idx = idx ^ 1;
        let is_right_sibling = (idx & 1) == 0;
        branch.push((level[sib_idx], is_right_sibling));
        idx >>= 1;
    }
    branch
}

pub(crate) fn verify_merkle_branch(
    leaf: &[u8; 32],
    branch: &[([u8; 32], bool)],
    expected_root: &[u8; 32],
) -> bool {
    let mut cur = *leaf;
    for &(sib, sib_is_right) in branch {
        cur = if sib_is_right {
            hash_merkle_node(&cur, &sib)
        } else {
            hash_merkle_node(&sib, &cur)
        };
    }
    bool::from(cur.ct_eq(expected_root))
}
