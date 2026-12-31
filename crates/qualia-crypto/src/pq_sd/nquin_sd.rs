//! Hash-based PQ selective disclosure over 48-byte `NQuin` facts (`SD-NQuin`)
//! plus zero-heap 48-byte `SdNQuin` sidecar handle for `SlgArena`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

use super::primitives::{
    build_merkle_levels, keygen_sd_pair, merkle_branch, sign_sd_root, verify_merkle_branch,
    verify_sd_root, PqSdAlg, PqSdPublicKey, PqSdSecretKey,
};
use crate::network::errors::CryptoError;
use qualia_core_types::NQuin;

const NQUIN_LEAF_DOMAIN: &str = "qualia:pq-sd:nquin-leaf:v1";
const NQUIN_PRES_DOMAIN: &str = "qualia:pq-sd:nquin-pres:v1";
const SD_NQUIN_MAGIC_SUITE: u8 = 0x5D;

/// 48-byte zero-heap selective-disclosure sidecar handle (`#[repr(C)]`) for `SlgArena`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SdNQuin {
    pub root_lo: u64,
    pub root_hi: u64,
    pub sidecar_slot_ptr: u64,
    pub disclosure_mask: u64,
    pub suite_timestamp: u64,
    pub parity: u64,
}

const _: () = assert!(core::mem::size_of::<SdNQuin>() == 48);

impl SdNQuin {
    #[inline]
    fn compute_parity(a: u64, b: u64, c: u64, d: u64, e: u64) -> u64 {
        a ^ b ^ c ^ d ^ e
    }

    /// Constructs a zero-heap 48-byte `SdNQuin` sidecar handle from a Merkle root digest.
    #[inline]
    pub fn new(
        sidecar_slot: u64,
        root_digest: [u8; 32],
        disclosure_mask: u64,
        issued_at_unix: u32,
    ) -> Self {
        let root_lo = u64::from_le_bytes(root_digest[0..8].try_into().unwrap());
        let root_hi = u64::from_le_bytes(root_digest[8..16].try_into().unwrap());
        let sidecar_slot_ptr = (sidecar_slot & 0x7FFF_FFFF_FFFF_FFFF) | (1u64 << 63);
        let suite_timestamp = ((SD_NQUIN_MAGIC_SUITE as u64) << 56) | (issued_at_unix as u64);
        let parity = Self::compute_parity(
            root_lo,
            root_hi,
            sidecar_slot_ptr,
            disclosure_mask,
            suite_timestamp,
        );
        Self {
            root_lo,
            root_hi,
            sidecar_slot_ptr,
            disclosure_mask,
            suite_timestamp,
            parity,
        }
    }

    /// Packs into a single parity-valid 48-byte `NQuin` with `MSB=1` topological pointer (zero heap).
    #[inline]
    pub fn to_nquin(&self, predicate_opcode: u64) -> NQuin {
        let subject = self.root_lo & 0x7FFF_FFFF_FFFF_FFFF;
        let predicate = predicate_opcode;
        let object = self.sidecar_slot_ptr;
        let context = self.root_hi & 0x00FF_FFFF_FFFF_FFFF;
        let metadata = self.suite_timestamp & 0x1FFF_FFFF_FFFF_FFFF;
        let parity = NQuin::calculate_parity(subject, predicate, object, context, metadata);
        NQuin {
            subject,
            predicate,
            object,
            context,
            metadata,
            parity,
        }
    }

    /// Serializes into a canonical 48-byte array (zero heap).
    pub fn to_bytes(&self) -> [u8; 48] {
        let mut out = [0u8; 48];
        out[0..8].copy_from_slice(&self.root_lo.to_le_bytes());
        out[8..16].copy_from_slice(&self.root_hi.to_le_bytes());
        out[16..24].copy_from_slice(&self.sidecar_slot_ptr.to_le_bytes());
        out[24..32].copy_from_slice(&self.disclosure_mask.to_le_bytes());
        out[32..40].copy_from_slice(&self.suite_timestamp.to_le_bytes());
        out[40..48].copy_from_slice(&self.parity.to_le_bytes());
        out
    }

    /// Parses and validates a 48-byte `SdNQuin` handle fail-closed.
    pub fn from_bytes(src: &[u8]) -> Result<Self, CryptoError> {
        if src.len() < 48 {
            return Err(CryptoError::Truncated);
        }
        if src.len() != 48 {
            return Err(CryptoError::Malformed);
        }
        let root_lo = u64::from_le_bytes(src[0..8].try_into().unwrap());
        let root_hi = u64::from_le_bytes(src[8..16].try_into().unwrap());
        let sidecar_slot_ptr = u64::from_le_bytes(src[16..24].try_into().unwrap());
        let disclosure_mask = u64::from_le_bytes(src[24..32].try_into().unwrap());
        let suite_timestamp = u64::from_le_bytes(src[32..40].try_into().unwrap());
        let parity = u64::from_le_bytes(src[40..48].try_into().unwrap());

        if (suite_timestamp >> 56) as u8 != SD_NQUIN_MAGIC_SUITE {
            return Err(CryptoError::Unsupported);
        }
        if (sidecar_slot_ptr & (1u64 << 63)) == 0 || (root_lo == 0 && root_hi == 0) {
            return Err(CryptoError::Malformed);
        }
        let expected = Self::compute_parity(
            root_lo,
            root_hi,
            sidecar_slot_ptr,
            disclosure_mask,
            suite_timestamp,
        );
        if parity != expected {
            return Err(CryptoError::Malformed);
        }
        Ok(Self {
            root_lo,
            root_hi,
            sidecar_slot_ptr,
            disclosure_mask,
            suite_timestamp,
            parity,
        })
    }
}

fn hash_nquin_leaf(index: u32, q: &NQuin, salt: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new_derive_key(NQUIN_LEAF_DOMAIN);
    h.update(&index.to_be_bytes());
    h.update(&q.subject.to_le_bytes());
    h.update(&q.predicate.to_le_bytes());
    h.update(&q.object.to_le_bytes());
    h.update(&q.context.to_le_bytes());
    h.update(&q.metadata.to_le_bytes());
    h.update(&q.parity.to_le_bytes());
    h.update(salt);
    *h.finalize().as_bytes()
}

fn nquin_root_payload(count: u32, root: &[u8; 32]) -> [u8; 36] {
    let mut out = [0u8; 36];
    out[0..4].copy_from_slice(&count.to_be_bytes());
    out[4..36].copy_from_slice(root);
    out
}

fn nquin_pres_binding(
    root: &[u8; 32],
    nonce: &[u8],
    revealed: &[(u32, NQuin, [u8; 32], Vec<([u8; 32], bool)>)],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new_derive_key(NQUIN_PRES_DOMAIN);
    h.update(root);
    h.update(&(nonce.len() as u32).to_be_bytes());
    h.update(nonce);
    h.update(&(revealed.len() as u32).to_be_bytes());
    for (idx, q, salt, _) in revealed {
        h.update(&idx.to_be_bytes());
        h.update(&q.subject.to_le_bytes());
        h.update(&q.object.to_le_bytes());
        h.update(salt);
    }
    *h.finalize().as_bytes()
}

/// Issuer for PQ selectively disclosable `NQuin` bundles (`SD-NQuin`).
pub struct SdNQuinIssuer {
    alg: PqSdAlg,
    sk: PqSdSecretKey,
    pk: PqSdPublicKey,
    salt_seed: [u8; 32],
}

impl Zeroize for SdNQuinIssuer {
    fn zeroize(&mut self) {
        self.sk.zeroize();
        self.salt_seed.zeroize();
    }
}

impl ZeroizeOnDrop for SdNQuinIssuer {}

impl Drop for SdNQuinIssuer {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl fmt::Debug for SdNQuinIssuer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SdNQuinIssuer")
            .field("alg", &self.alg)
            .field("secret", &"[REDACTED]")
            .finish()
    }
}

impl SdNQuinIssuer {
    pub fn from_seed(alg: PqSdAlg, seed: &[u8; 32]) -> Result<Self, CryptoError> {
        let (sk, pk) = keygen_sd_pair(alg, seed)?;
        let mut sh = blake3::Hasher::new_derive_key("qualia:pq-sd:nquin-salt:v1");
        sh.update(&[alg.alg_tag()]);
        sh.update(seed);
        let salt_seed = *sh.finalize().as_bytes();
        Ok(Self {
            alg,
            sk,
            pk,
            salt_seed,
        })
    }

    pub fn public_key(&self) -> PqSdPublicKey {
        self.pk.clone()
    }

    /// Commits a slice of `NQuin` facts into a salted Merkle tree signed with `alg`.
    pub fn issue(&self, quins: &[NQuin]) -> Result<SdNQuinCredential, CryptoError> {
        if quins.is_empty() {
            return Err(CryptoError::Malformed);
        }
        let mut salts = Vec::with_capacity(quins.len());
        let mut leaves = Vec::with_capacity(quins.len());
        for (i, q) in quins.iter().enumerate() {
            if !q.verify_ecc_parity() {
                return Err(CryptoError::Malformed);
            }
            let mut sh = blake3::Hasher::new_derive_key("qualia:pq-sd:nquin-item-salt:v1");
            sh.update(&self.salt_seed);
            sh.update(&(i as u32).to_be_bytes());
            sh.update(&q.parity.to_le_bytes());
            let salt = *sh.finalize().as_bytes();
            leaves.push(hash_nquin_leaf(i as u32, q, &salt));
            salts.push(salt);
        }
        let levels = build_merkle_levels(&leaves);
        let merkle_root = levels.last().unwrap()[0];
        let payload = nquin_root_payload(quins.len() as u32, &merkle_root);
        let root_signature = sign_sd_root(self.alg, &self.sk, &payload)?;

        Ok(SdNQuinCredential {
            alg: self.alg,
            quins: quins.to_vec(),
            salts,
            levels,
            merkle_root,
            root_signature,
        })
    }
}

/// Holder's `SD-NQuin` credential capable of producing zero-issuer-interaction selective reveals.
#[derive(Clone)]
pub struct SdNQuinCredential {
    alg: PqSdAlg,
    quins: Vec<NQuin>,
    salts: Vec<[u8; 32]>,
    levels: Vec<Vec<[u8; 32]>>,
    merkle_root: [u8; 32],
    root_signature: Vec<u8>,
}

impl SdNQuinCredential {
    /// Packs the Merkle root commitment into a single 48-byte parity-valid `NQuin` handle.
    pub fn to_nquin_handle(&self, predicate_opcode: u64) -> NQuin {
        let handle = SdNQuin::new(
            self.quins.len() as u64,
            self.merkle_root,
            0,
            self.alg.alg_tag() as u32,
        );
        handle.to_nquin(predicate_opcode)
    }

    /// Selectively reveals strictly ascending, duplicate-free, in-bounds `indices`.
    pub fn disclose_indices(
        &self,
        indices: &[usize],
        nonce: &[u8],
    ) -> Result<SdNQuinPresentation, CryptoError> {
        let mut prev: Option<usize> = None;
        let mut revealed = Vec::with_capacity(indices.len());
        let mut disclosed_quins = Vec::with_capacity(indices.len());
        for &idx in indices {
            if idx >= self.quins.len() {
                return Err(CryptoError::Range);
            }
            if let Some(p) = prev {
                if idx <= p {
                    return Err(CryptoError::Malformed);
                }
            }
            prev = Some(idx);
            let q = self.quins[idx];
            let salt = self.salts[idx];
            let branch = merkle_branch(&self.levels, idx);
            revealed.push((idx as u32, q, salt, branch));
            disclosed_quins.push(q);
        }
        let nonce_binding = nquin_pres_binding(&self.merkle_root, nonce, &revealed);
        Ok(SdNQuinPresentation {
            alg: self.alg,
            total_quins: self.quins.len() as u32,
            merkle_root: self.merkle_root,
            root_signature: self.root_signature.clone(),
            revealed,
            disclosed_quins,
            nonce_binding,
        })
    }
}

/// Selective-disclosure presentation over a subset of `NQuin` facts.
#[derive(Clone, Debug)]
pub struct SdNQuinPresentation {
    alg: PqSdAlg,
    total_quins: u32,
    merkle_root: [u8; 32],
    root_signature: Vec<u8>,
    revealed: Vec<(u32, NQuin, [u8; 32], Vec<([u8; 32], bool)>)>,
    disclosed_quins: Vec<NQuin>,
    nonce_binding: [u8; 32],
}

impl SdNQuinPresentation {
    #[inline]
    pub fn disclosed_quins(&self) -> &[NQuin] {
        &self.disclosed_quins
    }

    /// Verifies issuer PQ root signature, 48-byte `root_handle` binding, ECC parity, Merkle paths, and nonce.
    pub fn verify(
        &self,
        issuer_pk: &PqSdPublicKey,
        root_handle: &NQuin,
        nonce: &[u8],
    ) -> Result<(), CryptoError> {
        if !root_handle.verify_ecc_parity() {
            return Err(CryptoError::Malformed);
        }
        let expected_handle = SdNQuin::new(
            self.total_quins as u64,
            self.merkle_root,
            0,
            self.alg.alg_tag() as u32,
        )
        .to_nquin(root_handle.predicate);
        if *root_handle != expected_handle {
            return Err(CryptoError::Unauthorized);
        }
        let payload = nquin_root_payload(self.total_quins, &self.merkle_root);
        verify_sd_root(self.alg, issuer_pk, &payload, &self.root_signature)?;

        let expected_bind = nquin_pres_binding(&self.merkle_root, nonce, &self.revealed);
        if !bool::from(expected_bind.ct_eq(&self.nonce_binding)) {
            return Err(CryptoError::Unauthorized);
        }

        let mut prev: Option<u32> = None;
        for (idx, q, salt, branch) in &self.revealed {
            if *idx >= self.total_quins || !q.verify_ecc_parity() {
                return Err(CryptoError::Malformed);
            }
            if let Some(p) = prev {
                if *idx <= p {
                    return Err(CryptoError::Malformed);
                }
            }
            prev = Some(*idx);
            let leaf = hash_nquin_leaf(*idx, q, salt);
            if !verify_merkle_branch(&leaf, branch, &self.merkle_root) {
                return Err(CryptoError::Unauthorized);
            }
        }
        Ok(())
    }

    /// Test helper: mutates a revealed `NQuin` to verify tamper detection.
    pub fn corrupt_revealed_quin_for_test(&mut self, pos: usize) {
        if let Some(item) = self.revealed.get_mut(pos) {
            item.1.object ^= 1;
            item.1.recalculate_parity();
        }
        if let Some(q) = self.disclosed_quins.get_mut(pos) {
            q.object ^= 1;
            q.recalculate_parity();
        }
    }
}
