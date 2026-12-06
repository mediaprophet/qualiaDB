//! Stateful Hash-Based Signature (RFC 8554 LMS) signer, verifier, and wire types.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, ZeroizeOnDrop};

use super::lms::{
    build_lms_tree, lms_sign, lms_verify, LmotsParams, LmsParams, LMOTS_SHA256_N32_W8,
    LMS_SHA256_M32_H10, LMS_SHA256_M32_H5,
};
use super::store::MonotonicLeafStore;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::types::AlgorithmSpec;

/// Supported stateful hash-based signature parameter sets (RFC 8554 LMS-SHA256).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatefulHbsVariant {
    /// `LMS_SHA256_M32_H5` + `LMOTS_SHA256_N32_W8` (32 OTS leaves).
    LmsSha256H5 = 5,
    /// `LMS_SHA256_M32_H10` + `LMOTS_SHA256_N32_W8` (1,024 OTS leaves).
    LmsSha256H10 = 6,
}

impl StatefulHbsVariant {
    #[inline]
    pub const fn lms_typecode(self) -> u32 {
        match self {
            Self::LmsSha256H5 => LMS_SHA256_M32_H5,
            Self::LmsSha256H10 => LMS_SHA256_M32_H10,
        }
    }

    #[inline]
    pub const fn lmots_typecode(self) -> u32 {
        LMOTS_SHA256_N32_W8
    }

    /// Maximum number of one-time signatures supported by this tree height (`2^H`).
    #[inline]
    pub const fn max_leaves(self) -> u64 {
        match self {
            Self::LmsSha256H5 => 32,
            Self::LmsSha256H10 => 1024,
        }
    }

    /// Canonical [`AlgorithmSpec`] entry for stateful HBS.
    #[inline]
    pub const fn algorithm_spec(self) -> AlgorithmSpec {
        algorithm_spec(self)
    }
}

/// Canonical [`AlgorithmSpec`] registration for stateful HBS.
#[inline]
pub const fn algorithm_spec(_variant: StatefulHbsVariant) -> AlgorithmSpec {
    AlgorithmSpec::STATEFUL_HBS
}

/// RFC 8554 LMS public key (`u32be(lms_type) || u32be(lmots_type) || I(16) || T[1](m)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatefulHbsPublicKey {
    lms_type: u32,
    lmots_type: u32,
    id: [u8; 16],
    root: Vec<u8>,
    wire: Vec<u8>,
}

impl StatefulHbsPublicKey {
    /// Parses an RFC 8554 LMS public key (supports SHA-256 M32/M24 parameter sets).
    /// Returns [`CryptoError::Unsupported`] for unsupported type codes (e.g., SHAKE/non-SHA256).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, CryptoError> {
        if bytes.len() < 24 {
            return Err(CryptoError::Truncated);
        }
        let lms_type = u32::from_be_bytes(bytes[0..4].try_into().unwrap());
        let lmots_type = u32::from_be_bytes(bytes[4..8].try_into().unwrap());
        let lms = LmsParams::from_typecode(lms_type)?;
        let lmots = LmotsParams::from_typecode(lmots_type)?;
        if lms.m != lmots.n {
            return Err(CryptoError::Malformed);
        }
        let expected_len = lms.pk_len();
        if bytes.len() < expected_len {
            return Err(CryptoError::Truncated);
        }
        if bytes.len() != expected_len {
            return Err(CryptoError::Malformed);
        }
        let mut id = [0u8; 16];
        id.copy_from_slice(&bytes[8..24]);
        let root = bytes[24..].to_vec();
        Ok(Self {
            lms_type,
            lmots_type,
            id,
            root,
            wire: bytes.to_vec(),
        })
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.wire
    }

    /// Verifies an RFC 8554 LMS signature against this static root public key.
    pub fn verify(&self, message: &[u8], signature: &StatefulHbsSignature) -> Result<(), CryptoError> {
        lms_verify(
            self.lms_type,
            self.lmots_type,
            &self.id,
            &self.root,
            message,
            &signature.bytes,
        )
    }
}

/// RFC 8554 LMS signature (`u32be(q) || lmots_sig || u32be(lms_type) || auth_path`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatefulHbsSignature {
    leaf_index: u64,
    bytes: Vec<u8>,
}

impl StatefulHbsSignature {
    /// Parses and validates structural framing of an RFC 8554 LMS signature fail-closed.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, CryptoError> {
        if bytes.len() < 12 {
            return Err(CryptoError::Truncated);
        }
        let q = u32::from_be_bytes(bytes[0..4].try_into().unwrap());
        let lmots_type = u32::from_be_bytes(bytes[4..8].try_into().unwrap());
        let lmots = LmotsParams::from_typecode(lmots_type)?;
        let lms_type_off = 4 + lmots.sig_len();
        if bytes.len() < lms_type_off + 4 {
            return Err(CryptoError::Truncated);
        }
        let lms_type = u32::from_be_bytes(bytes[lms_type_off..lms_type_off + 4].try_into().unwrap());
        let lms = LmsParams::from_typecode(lms_type)?;
        if lms.m != lmots.n {
            return Err(CryptoError::Malformed);
        }
        let expected_len = lms_type_off + 4 + lms.h * lms.m;
        if bytes.len() < expected_len {
            return Err(CryptoError::Truncated);
        }
        if bytes.len() != expected_len {
            return Err(CryptoError::Malformed);
        }
        if (q as u64) >= lms.max_leaves() {
            return Err(CryptoError::Malformed);
        }
        Ok(Self {
            leaf_index: q as u64,
            bytes: bytes.to_vec(),
        })
    }

    #[inline]
    pub fn leaf_index(&self) -> u64 {
        self.leaf_index
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Crash-safe monotonic RFC 8554 LMS signer backed by a [`MonotonicLeafStore`].
/// Zeroizes secret seed on drop and redacts `Debug`.
pub struct StatefulHbsSigner<S: MonotonicLeafStore> {
    variant: StatefulHbsVariant,
    seed: [u8; 32],
    id: [u8; 16],
    tree: Vec<[u8; 32]>,
    pk: StatefulHbsPublicKey,
    expected_min_index: u64,
    store: S,
}

impl<S: MonotonicLeafStore> Zeroize for StatefulHbsSigner<S> {
    fn zeroize(&mut self) {
        self.seed.zeroize();
        self.id.zeroize();
        for node in &mut self.tree {
            node.zeroize();
        }
    }
}

impl<S: MonotonicLeafStore> ZeroizeOnDrop for StatefulHbsSigner<S> {}

impl<S: MonotonicLeafStore> Drop for StatefulHbsSigner<S> {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl<S: MonotonicLeafStore> fmt::Debug for StatefulHbsSigner<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StatefulHbsSigner")
            .field("variant", &self.variant)
            .field("expected_min_index", &self.expected_min_index)
            .field("seed", &"[REDACTED]")
            .finish()
    }
}

impl<S: MonotonicLeafStore> StatefulHbsSigner<S> {
    fn derive_id(variant: StatefulHbsVariant, seed: &[u8; 32]) -> [u8; 16] {
        let mut h = Sha256::new();
        h.update(b"qualia:stateful-hbs:tree-id:v1");
        h.update(variant.lms_typecode().to_be_bytes());
        h.update(seed);
        let d = h.finalize();
        let mut id = [0u8; 16];
        id.copy_from_slice(&d[0..16]);
        id
    }

    /// Creates a fresh signer from `seed` and `store` (requiring `store.current_index() >= 0`).
    pub fn from_seed(
        variant: StatefulHbsVariant,
        seed: &[u8; 32],
        store: S,
    ) -> Result<(Self, StatefulHbsPublicKey), CryptoError> {
        Self::load_with_store(variant, seed, 0, store)
    }

    /// Loads an existing stateful signer, enforcing monotonic rollback check
    /// (`store.current_index() >= expected_min_index`) fail-closed.
    pub fn load_with_store(
        variant: StatefulHbsVariant,
        seed: &[u8; 32],
        expected_min_index: u64,
        store: S,
    ) -> Result<(Self, StatefulHbsPublicKey), CryptoError> {
        let current = store.current_index()?;
        if current < expected_min_index {
            return Err(CryptoError::StaleGeneration);
        }
        if current > variant.max_leaves() {
            return Err(CryptoError::BudgetExhausted);
        }
        let lms = LmsParams::from_typecode(variant.lms_typecode())?;
        let lmots = LmotsParams::from_typecode(variant.lmots_typecode())?;
        let id = Self::derive_id(variant, seed);
        let tree = build_lms_tree(&id, seed, lms, lmots);
        let root = tree[1][..lms.m].to_vec();

        let mut wire = Vec::with_capacity(lms.pk_len());
        wire.extend_from_slice(&lms.typecode.to_be_bytes());
        wire.extend_from_slice(&lmots.typecode.to_be_bytes());
        wire.extend_from_slice(&id);
        wire.extend_from_slice(&root);

        let pk = StatefulHbsPublicKey {
            lms_type: lms.typecode,
            lmots_type: lmots.typecode,
            id,
            root,
            wire,
        };
        let signer = Self {
            variant,
            seed: *seed,
            id,
            tree,
            pk: pk.clone(),
            expected_min_index: current,
            store,
        };
        Ok((signer, pk))
    }

    #[inline]
    pub fn public_key(&self) -> &StatefulHbsPublicKey {
        &self.pk
    }

    #[inline]
    pub fn next_leaf_index(&self) -> Result<u64, CryptoError> {
        self.store.current_index()
    }

    #[inline]
    pub fn remaining_leaves(&self) -> Result<u64, CryptoError> {
        let cur = self.store.current_index()?;
        Ok(self.variant.max_leaves().saturating_sub(cur))
    }

    /// Consumes the signer and returns its underlying store (secret seed is zeroized).
    pub fn into_store(mut self) -> S {
        self.zeroize();
        // SAFETY: We move `store` out while suppressing `Drop` after manual zeroization.
        let md = core::mem::ManuallyDrop::new(self);
        unsafe { core::ptr::read(&md.store) }
    }

    /// Atomically reserves the next OTS leaf index in durable storage BEFORE signing.
    /// Fails closed on rollback (`StaleGeneration`) or exhaustion (`BudgetExhausted`).
    pub fn sign(&mut self, message: &[u8]) -> Result<StatefulHbsSignature, CryptoError> {
        let max_leaves = self.variant.max_leaves();
        let reserved = self
            .store
            .reserve_next_index(self.expected_min_index, max_leaves)?;
        self.expected_min_index = reserved
            .checked_add(1)
            .ok_or(CryptoError::BudgetExhausted)?;

        let lms = LmsParams::from_typecode(self.variant.lms_typecode())?;
        let lmots = LmotsParams::from_typecode(self.variant.lmots_typecode())?;
        let sig_bytes = lms_sign(
            &self.id,
            &self.seed,
            &self.tree,
            reserved as u32,
            message,
            lms,
            lmots,
        )?;
        Ok(StatefulHbsSignature {
            leaf_index: reserved,
            bytes: sig_bytes,
        })
    }
}
