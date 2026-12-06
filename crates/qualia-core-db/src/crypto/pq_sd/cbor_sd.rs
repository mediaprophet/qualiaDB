//! Hash-based Merkle-salted PQ selective disclosure (`SD-CBOR-LD`) signed with
//! `ML-DSA-87` or `SLH-DSA` (`Sha2_128s` / `Sha2_256s`).
//!
//! Undisclosed claim values and salts never appear in holder presentations or CBOR-LD wire bytes.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

use super::primitives::{
    build_merkle_levels, keygen_sd_pair, merkle_branch, sign_sd_root, verify_merkle_branch,
    verify_sd_root, PqSdAlg, PqSdPublicKey, PqSdSecretKey,
};
use crate::crypto::network::errors::CryptoError;

const LEAF_DOMAIN: &str = "qualia:pq-sd:leaf:v1";
const PRES_BIND_DOMAIN: &str = "qualia:pq-sd:pres-bind:v1";

fn hash_claim_leaf(index: u32, key: &str, value: &str, salt: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new_derive_key(LEAF_DOMAIN);
    h.update(&index.to_be_bytes());
    h.update(&(key.len() as u32).to_be_bytes());
    h.update(key.as_bytes());
    h.update(&(value.len() as u32).to_be_bytes());
    h.update(value.as_bytes());
    h.update(salt);
    *h.finalize().as_bytes()
}

fn root_signing_payload(issuer: &str, id: &str, claim_count: u32, root: &[u8; 32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(issuer.len() + id.len() + 48);
    out.extend_from_slice(&(issuer.len() as u32).to_be_bytes());
    out.extend_from_slice(issuer.as_bytes());
    out.extend_from_slice(&(id.len() as u32).to_be_bytes());
    out.extend_from_slice(id.as_bytes());
    out.extend_from_slice(&claim_count.to_be_bytes());
    out.extend_from_slice(root);
    out
}

fn compute_pres_binding(
    root: &[u8; 32],
    nonce: &[u8],
    disclosed: &[DisclosedClaimEntry],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new_derive_key(PRES_BIND_DOMAIN);
    h.update(root);
    h.update(&(nonce.len() as u32).to_be_bytes());
    h.update(nonce);
    h.update(&(disclosed.len() as u32).to_be_bytes());
    for entry in disclosed {
        h.update(&entry.index.to_be_bytes());
        h.update(&(entry.key.len() as u32).to_be_bytes());
        h.update(entry.key.as_bytes());
        h.update(&(entry.value.len() as u32).to_be_bytes());
        h.update(entry.value.as_bytes());
        h.update(&entry.salt);
    }
    *h.finalize().as_bytes()
}

/// Issuer for PQ Merkle-salted `SD-CBOR-LD` credentials (redacted `Debug`, `ZeroizeOnDrop`).
pub struct SdCborLdIssuer {
    alg: PqSdAlg,
    sk: PqSdSecretKey,
    pk: PqSdPublicKey,
    salt_seed: [u8; 32],
}

impl Zeroize for SdCborLdIssuer {
    fn zeroize(&mut self) {
        self.sk.zeroize();
        self.salt_seed.zeroize();
    }
}

impl ZeroizeOnDrop for SdCborLdIssuer {}

impl Drop for SdCborLdIssuer {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl fmt::Debug for SdCborLdIssuer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SdCborLdIssuer")
            .field("alg", &self.alg)
            .field("secret", &"[REDACTED]")
            .finish()
    }
}

impl SdCborLdIssuer {
    /// Derives an `SD-CBOR-LD` issuer deterministically from a 32-byte seed.
    pub fn from_seed(alg: PqSdAlg, seed: &[u8; 32]) -> Result<Self, CryptoError> {
        let (sk, pk) = keygen_sd_pair(alg, seed)?;
        let mut sh = blake3::Hasher::new_derive_key("qualia:pq-sd:salt-seed:v1");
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

    /// Consumes issuer and returns `(alg, public_key)` helper pair.
    pub fn keypair(self) -> (PqSdAlg, PqSdPublicKey) {
        (self.alg, self.pk.clone())
    }

    /// Issues a Merkle-salted, PQ-signed `SD-CBOR-LD` credential over canonical sorted claims.
    pub fn issue(
        &self,
        issuer_did: &str,
        credential_id: &str,
        claims: &BTreeMap<String, String>,
    ) -> Result<SdCborLdCredential, CryptoError> {
        if claims.is_empty() {
            return Err(CryptoError::Malformed);
        }
        let mut entries = Vec::with_capacity(claims.len());
        let mut leaves = Vec::with_capacity(claims.len());
        for (i, (k, v)) in claims.iter().enumerate() {
            let mut sh = blake3::Hasher::new_derive_key("qualia:pq-sd:per-claim-salt:v1");
            sh.update(&self.salt_seed);
            sh.update(issuer_did.as_bytes());
            sh.update(credential_id.as_bytes());
            sh.update(&(i as u32).to_be_bytes());
            sh.update(k.as_bytes());
            let salt = *sh.finalize().as_bytes();
            let leaf = hash_claim_leaf(i as u32, k, v, &salt);
            entries.push((k.clone(), v.clone(), salt));
            leaves.push(leaf);
        }
        let levels = build_merkle_levels(&leaves);
        let merkle_root = levels.last().unwrap()[0];
        let payload = root_signing_payload(issuer_did, credential_id, claims.len() as u32, &merkle_root);
        let root_signature = sign_sd_root(self.alg, &self.sk, &payload)?;

        Ok(SdCborLdCredential {
            alg: self.alg,
            issuer: issuer_did.to_string(),
            id: credential_id.to_string(),
            entries,
            levels,
            merkle_root,
            root_signature,
        })
    }
}

/// Holder's full PQ selective-disclosure credential (retains per-claim salts locally).
#[derive(Clone)]
pub struct SdCborLdCredential {
    alg: PqSdAlg,
    issuer: String,
    id: String,
    entries: Vec<(String, String, [u8; 32])>,
    levels: Vec<Vec<[u8; 32]>>,
    merkle_root: [u8; 32],
    root_signature: Vec<u8>,
}

impl SdCborLdCredential {
    /// Verifies the issuer's PQ root signature before deriving presentations.
    pub fn verify_issuer_root(&self, issuer_pk: &PqSdPublicKey) -> Result<(), CryptoError> {
        let payload = root_signing_payload(
            &self.issuer,
            &self.id,
            self.entries.len() as u32,
            &self.merkle_root,
        );
        verify_sd_root(self.alg, issuer_pk, &payload, &self.root_signature)
    }

    /// Holder-side selective disclosure (no issuer secret key needed).
    /// Rejects duplicate claim names or unknown claim names fail-closed.
    pub fn disclose(
        &self,
        claim_names: &[&str],
        nonce: &[u8],
    ) -> Result<SdCborLdPresentation, CryptoError> {
        let mut seen = BTreeSet::new();
        let mut disclosed = Vec::with_capacity(claim_names.len());
        let mut disclosed_map = BTreeMap::new();
        for &name in claim_names {
            if !seen.insert(name) {
                return Err(CryptoError::Malformed);
            }
            let pos = self
                .entries
                .iter()
                .position(|(k, _, _)| k == name)
                .ok_or(CryptoError::Malformed)?;
            let (ref k, ref v, salt) = self.entries[pos];
            let branch = merkle_branch(&self.levels, pos);
            disclosed.push(DisclosedClaimEntry {
                index: pos as u32,
                key: k.clone(),
                value: v.clone(),
                salt,
                branch,
            });
            disclosed_map.insert(k.clone(), v.clone());
        }
        let nonce_binding = compute_pres_binding(&self.merkle_root, nonce, &disclosed);
        Ok(SdCborLdPresentation {
            alg: self.alg,
            issuer: self.issuer.clone(),
            id: self.id.clone(),
            total_claims: self.entries.len() as u32,
            merkle_root: self.merkle_root,
            root_signature: self.root_signature.clone(),
            disclosed,
            disclosed_map,
            nonce_binding,
        })
    }
}

#[derive(Clone, Debug)]
struct DisclosedClaimEntry {
    index: u32,
    key: String,
    value: String,
    salt: [u8; 32],
    branch: Vec<([u8; 32], bool)>,
}

/// Selective-disclosure presentation containing ONLY disclosed claims, their salts, and Merkle paths.
#[derive(Clone, Debug)]
pub struct SdCborLdPresentation {
    alg: PqSdAlg,
    issuer: String,
    id: String,
    total_claims: u32,
    merkle_root: [u8; 32],
    root_signature: Vec<u8>,
    disclosed: Vec<DisclosedClaimEntry>,
    disclosed_map: BTreeMap<String, String>,
    nonce_binding: [u8; 32],
}

impl SdCborLdPresentation {
    #[inline]
    pub fn disclosed_claims(&self) -> &BTreeMap<String, String> {
        &self.disclosed_map
    }

    /// Serializes the presentation into deterministic CBOR-LD wire bytes (undisclosed values never included).
    pub fn to_cbor_ld_bytes(&self) -> Result<Vec<u8>, CryptoError> {
        let mut out = Vec::with_capacity(256 + self.root_signature.len());
        out.extend_from_slice(b"SDCLD1");
        out.push(self.alg.alg_tag());
        out.extend_from_slice(&(self.issuer.len() as u32).to_be_bytes());
        out.extend_from_slice(self.issuer.as_bytes());
        out.extend_from_slice(&(self.id.len() as u32).to_be_bytes());
        out.extend_from_slice(self.id.as_bytes());
        out.extend_from_slice(&self.total_claims.to_be_bytes());
        out.extend_from_slice(&self.merkle_root);
        out.extend_from_slice(&self.nonce_binding);
        out.extend_from_slice(&(self.disclosed.len() as u32).to_be_bytes());
        for d in &self.disclosed {
            out.extend_from_slice(&d.index.to_be_bytes());
            out.extend_from_slice(&(d.key.len() as u32).to_be_bytes());
            out.extend_from_slice(d.key.as_bytes());
            out.extend_from_slice(&(d.value.len() as u32).to_be_bytes());
            out.extend_from_slice(d.value.as_bytes());
            out.extend_from_slice(&d.salt);
            out.extend_from_slice(&(d.branch.len() as u16).to_be_bytes());
            for &(sib, right) in &d.branch {
                out.push(u8::from(right));
                out.extend_from_slice(&sib);
            }
        }
        out.extend_from_slice(&(self.root_signature.len() as u32).to_be_bytes());
        out.extend_from_slice(&self.root_signature);
        Ok(out)
    }

    /// Verifies issuer PQ root signature, every disclosed claim's Merkle branch, and verifier nonce binding.
    pub fn verify(&self, issuer_pk: &PqSdPublicKey, nonce: &[u8]) -> Result<(), CryptoError> {
        let payload = root_signing_payload(&self.issuer, &self.id, self.total_claims, &self.merkle_root);
        verify_sd_root(self.alg, issuer_pk, &payload, &self.root_signature)?;

        let expected_bind = compute_pres_binding(&self.merkle_root, nonce, &self.disclosed);
        if !bool::from(expected_bind.ct_eq(&self.nonce_binding)) {
            return Err(CryptoError::Unauthorized);
        }

        let mut seen = BTreeSet::new();
        for entry in &self.disclosed {
            if entry.index >= self.total_claims || !seen.insert(entry.index) {
                return Err(CryptoError::Malformed);
            }
            let leaf = hash_claim_leaf(entry.index, &entry.key, &entry.value, &entry.salt);
            if !verify_merkle_branch(&leaf, &entry.branch, &self.merkle_root) {
                return Err(CryptoError::Unauthorized);
            }
        }
        Ok(())
    }

    /// Test helper: mutates a disclosed claim value to verify tamper detection.
    pub fn set_disclosed_claim_for_test(&mut self, key: &str, new_value: &str) {
        for e in &mut self.disclosed {
            if e.key == key {
                e.value = new_value.to_string();
            }
        }
        if let Some(v) = self.disclosed_map.get_mut(key) {
            *v = new_value.to_string();
        }
    }

    /// Test helper: corrupts per-claim salt at `pos`.
    pub fn corrupt_salt_for_test(&mut self, pos: usize) {
        if let Some(e) = self.disclosed.get_mut(pos) {
            e.salt[0] ^= 0x01;
        }
    }

    /// Test helper: corrupts Merkle authentication branch at `pos`.
    pub fn corrupt_merkle_branch_for_test(&mut self, pos: usize) {
        if let Some(e) = self.disclosed.get_mut(pos) {
            if let Some(node) = e.branch.first_mut() {
                node.0[0] ^= 0x01;
            }
        }
    }

    /// Test helper: corrupts root PQ signature.
    pub fn corrupt_root_signature_for_test(&mut self) {
        if let Some(b) = self.root_signature.first_mut() {
            *b ^= 0x01;
        }
    }
}
