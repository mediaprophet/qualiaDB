//! QECP (`Ed25519 + ML-DSA-87`) & `did:qi::qecp` Anchor Custody Engine.
//!
//! Implements blinded POS commitment airlocks, deterministic 32-byte `sk_0_seed`
//! retail QR genesis key derivation (`ZeroizeOnDrop`), `did:qi` QECP CRUD, and
//! Stage 4 POS receipt / key-rotation proofs.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use std::collections::BTreeMap;
use zeroize::{Zeroize, ZeroizeOnDrop};

use super::{ct_eq_32, is_all_zero_32, push_len_str, validate_did_qi_str, AnchorBindingError};
use crate::crypto::network::qecp::{
    sign_qecp87_deterministic, verify_qecp87, QecpProof87, QecpProofRef, QecpPublicKey87,
    QecpSecretKey87,
};
use crate::did_qi::qecp::{create_qecp, deactivate_qecp, read_qecp, update_qecp};
use crate::did_qi::{format_did, DidQi, QiDocument, QiError, QiStore, MAX_DID_TEXT};
use crate::NQuin;

/// Canonical domain separator for Checkout Privacy Airlock commitments:
/// `c_i = BLAKE3("ANCHOR-POS-COMMIT-V1\0" || anchor_bytes || salt_i)`.
pub const ANCHOR_POS_COMMIT_DOMAIN: &[u8] = b"ANCHOR-POS-COMMIT-V1\0";

pub(crate) const GENESIS_KEYGEN_DOMAIN: &[u8] = b"qualia:anchor:genesis-sk0:v1";

pub const QECP_DOMAIN_POS_RECEIPT: &[u8] = b"qualia:anchor:pos-receipt:v1";
pub const QECP_DOMAIN_GENESIS_ROTATE: &[u8] = b"qualia:anchor:genesis-rotate:v1";
pub const QECP_DOMAIN_BUYER_CLAIM: &[u8] = b"qualia:anchor:buyer-claim:v1";

/// Deterministic 32-byte retail QR genesis seed (`sk_0_seed`) with zeroization on drop
/// and redacted `Debug` formatting.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct GenesisSeed32 {
    bytes: [u8; 32],
}

impl fmt::Debug for GenesisSeed32 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GenesisSeed32([REDACTED])")
    }
}

impl GenesisSeed32 {
    /// Constructs a validated non-zero 32-byte genesis seed.
    pub fn from_bytes(bytes: [u8; 32]) -> Result<Self, AnchorBindingError> {
        if is_all_zero_32(&bytes) {
            return Err(AnchorBindingError::InvalidSeed);
        }
        Ok(Self { bytes })
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.bytes
    }
}

pub(crate) struct MutSeedZeroizeGuard<'a>(pub &'a mut [u8; 32]);
impl Drop for MutSeedZeroizeGuard<'_> {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

/// Six-stage physical anchor custody lifecycle states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustodyStage {
    Dormant,
    InTransit,
    RetailStock,
    Active,
    RetailReSealEscrow,
    Rebound,
    BearerClaimable,
}

impl CustodyStage {
    /// Fail-closed check for valid stage transitions across the 6-stage FSM.
    pub const fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Dormant, Self::InTransit)
                | (Self::InTransit, Self::RetailStock)
                | (Self::RetailStock, Self::Active)
                | (Self::Active, Self::RetailReSealEscrow)
                | (Self::RetailReSealEscrow, Self::RetailStock)
                | (Self::Active, Self::Rebound)
                | (Self::Rebound, Self::Rebound)
                | (Self::Active, Self::BearerClaimable)
                | (Self::Rebound, Self::BearerClaimable)
                | (Self::BearerClaimable, Self::Active)
        )
    }
}

/// In-memory `QiStore` implementation for QECP-protected `did:qi` documents.
#[derive(Default, Debug, Clone)]
pub struct InMemoryQiStore {
    records: BTreeMap<[u8; 32], (u64, Vec<u8>)>,
}

impl QiStore for InMemoryQiStore {
    fn put(&mut self, id: &DidQi, generation: u64, payload: &[u8]) -> Result<(), QiError> {
        self.records.insert(id.0, (generation, payload.to_vec()));
        Ok(())
    }

    fn get(&self, id: &DidQi, out: &mut [u8]) -> Result<(u64, usize), QiError> {
        let (gen, bytes) = self.records.get(&id.0).ok_or(QiError::NotFound)?;
        if out.len() < bytes.len() {
            return Err(QiError::BufferTooSmall);
        }
        out[..bytes.len()].copy_from_slice(bytes);
        Ok((*gen, bytes.len()))
    }
}

/// Stage 4 POS checkout credential signed strictly over blinded `c_i` and `carton_sub_root`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchaseReceiptCredential {
    pub receipt_id: String,
    pub sale_commitment_c_i: [u8; 32],
    pub carton_sub_root: [u8; 32],
    pub pos_did: String,
    pub untp_passport_uri: String,
    pub issued_at_unix: u64,
    pub pos_pk: QecpPublicKey87,
    pub pos_proof: QecpProof87,
}

/// Stage 4 genesis-to-active-vault key rotation proof (`pk_0 -> pk_1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRotationProof {
    pub item_id: String,
    pub sale_commitment_c_i: [u8; 32],
    pub genesis_pk_0: QecpPublicKey87,
    pub buyer_did: String,
    pub buyer_pk_1: QecpPublicKey87,
    pub rotated_at_unix: u64,
    pub genesis_rotation_proof: QecpProof87,
    pub buyer_claim_proof: QecpProof87,
}

/// Production QECP (`Ed25519 + ML-DSA-87`) + `did:qi::qecp` engine for physical anchor custody.
#[derive(Debug, Default, Clone, Copy)]
pub struct QecpAnchorCustodyEngine;

impl QecpAnchorCustodyEngine {
    /// Computes the blinded outer commitment:
    /// `c_i = BLAKE3("ANCHOR-POS-COMMIT-V1\0" || anchor_bytes || salt_i)`.
    pub fn commit_anchor(
        anchor_bytes: &[u8],
        salt_i: &[u8; 32],
    ) -> Result<[u8; 32], AnchorBindingError> {
        if anchor_bytes.is_empty() {
            return Err(AnchorBindingError::InvalidInput(
                "anchor_bytes cannot be empty",
            ));
        }
        if is_all_zero_32(salt_i) {
            return Err(AnchorBindingError::InvalidSalt);
        }
        let mut hasher = blake3::Hasher::new();
        hasher.update(ANCHOR_POS_COMMIT_DOMAIN);
        hasher.update(anchor_bytes);
        hasher.update(salt_i);
        Ok(*hasher.finalize().as_bytes())
    }

    /// Constant-time verification of `c_i` against `anchor_bytes` and `salt_i`.
    pub fn verify_anchor_commitment(
        anchor_bytes: &[u8],
        salt_i: &[u8; 32],
        expected_c_i: &[u8; 32],
    ) -> Result<(), AnchorBindingError> {
        let computed = Self::commit_anchor(anchor_bytes, salt_i)?;
        if !ct_eq_32(&computed, expected_c_i) {
            return Err(AnchorBindingError::CommitmentMismatch);
        }
        Ok(())
    }

    /// Deterministically derives the retail QR genesis `QECP` (`Ed25519 + ML-DSA-87`) keypair
    /// from a 32-byte `sk_0_seed`.
    pub fn derive_genesis_keypair(
        seed: &GenesisSeed32,
    ) -> Result<(QecpSecretKey87, QecpPublicKey87), AnchorBindingError> {
        Ok(QecpSecretKey87::derive_from_master_seed(
            seed.as_bytes(),
            GENESIS_KEYGEN_DOMAIN,
        ))
    }

    /// One-shot genesis derivation that always zeroizes the caller's mutable `sk_0_seed` buffer
    /// on return or error.
    pub fn consume_genesis_seed_keypair(
        sk_0_seed: &mut [u8; 32],
    ) -> Result<(QecpSecretKey87, QecpPublicKey87), AnchorBindingError> {
        let guard = MutSeedZeroizeGuard(sk_0_seed);
        if is_all_zero_32(guard.0) {
            return Err(AnchorBindingError::InvalidSeed);
        }
        Ok(QecpSecretKey87::derive_from_master_seed(
            guard.0,
            GENESIS_KEYGEN_DOMAIN,
        ))
    }

    /// Creates a QECP (`Ed25519 + ML-DSA-87`) `did:qi` controller document and returns `(DidQi, did:qi:z...)`.
    pub fn create_controller_did<S: QiStore>(
        store: &mut S,
        controller: &QecpSecretKey87,
        doc: &QiDocument,
    ) -> Result<(DidQi, String), AnchorBindingError> {
        let id = create_qecp(store, controller, doc)?;
        let did_str = Self::format_did_string(&id)?;
        Ok((id, did_str))
    }

    /// Reads and cryptographically verifies both `Ed25519` and `ML-DSA-87` signatures on a `did:qi` record.
    pub fn read_controller_did<S: QiStore>(
        store: &S,
        did_str: &str,
    ) -> Result<(DidQi, u64, QiDocument, QecpPublicKey87), AnchorBindingError> {
        let id = validate_did_qi_str(did_str)?;
        let mut doc = QiDocument::empty();
        let (gen, pk) = read_qecp(store, &id, &mut doc)?;
        Ok((id, gen, doc, pk))
    }

    /// Updates a QECP-protected `did:qi` controller document.
    pub fn update_controller_did<S: QiStore>(
        store: &mut S,
        controller: &QecpSecretKey87,
        did_str: &str,
        doc: &QiDocument,
    ) -> Result<u64, AnchorBindingError> {
        let id = validate_did_qi_str(did_str)?;
        Ok(update_qecp(store, controller, &id, doc)?)
    }

    /// Deactivates (tombstones) a QECP-protected `did:qi` controller document.
    pub fn deactivate_controller_did<S: QiStore>(
        store: &mut S,
        controller: &QecpSecretKey87,
        did_str: &str,
    ) -> Result<u64, AnchorBindingError> {
        let id = validate_did_qi_str(did_str)?;
        Ok(deactivate_qecp(store, controller, &id)?)
    }

    /// Formats a `DidQi` digest into canonical `did:qi:z<base58btc>` text.
    pub fn format_did_string(id: &DidQi) -> Result<String, AnchorBindingError> {
        let mut buf = [0u8; MAX_DID_TEXT];
        let n = format_did(id, &mut buf)?;
        let s = core::str::from_utf8(&buf[..n])
            .map_err(|_| AnchorBindingError::InvalidInput("non-UTF8 did:qi output"))?;
        Ok(s.to_string())
    }

    /// Signs a 32-byte canonical transcript digest with QECP (`Ed25519 + ML-DSA-87`).
    pub fn sign_transition_digest(
        secret: &QecpSecretKey87,
        context: &[u8],
        transcript_digest: &[u8; 32],
    ) -> Result<QecpProof87, AnchorBindingError> {
        if context.len() > 255 {
            return Err(AnchorBindingError::InvalidInput(
                "QECP context exceeds 255 bytes",
            ));
        }
        let mut proof = QecpProof87::zeroed();
        sign_qecp87_deterministic(secret, transcript_digest, context, &mut proof)?;
        Ok(proof)
    }

    /// Verifies both `Ed25519` and `ML-DSA-87` halves over a 32-byte transcript digest fail-closed.
    pub fn verify_transition_digest(
        public: &QecpPublicKey87,
        context: &[u8],
        transcript_digest: &[u8; 32],
        proof: &QecpProof87,
    ) -> Result<(), AnchorBindingError> {
        if context.len() > 255 {
            return Err(AnchorBindingError::InvalidInput(
                "QECP context exceeds 255 bytes",
            ));
        }
        verify_qecp87(public, transcript_digest, context, proof)?;
        Ok(())
    }

    /// Issues a Stage 4 POS `PurchaseReceiptCredential` over blinded `c_i` only (Checkout Privacy Airlock).
    pub fn issue_purchase_receipt(
        pos_sk: &QecpSecretKey87,
        pos_did: &str,
        receipt_id: &str,
        sale_commitment_c_i: [u8; 32],
        carton_sub_root: [u8; 32],
        untp_passport_uri: &str,
        issued_at_unix: u64,
    ) -> Result<PurchaseReceiptCredential, AnchorBindingError> {
        validate_did_qi_str(pos_did)?;
        if receipt_id.trim().is_empty() || untp_passport_uri.trim().is_empty() {
            return Err(AnchorBindingError::InvalidInput(
                "receipt_id and untp_passport_uri cannot be empty",
            ));
        }
        if is_all_zero_32(&sale_commitment_c_i) || is_all_zero_32(&carton_sub_root) {
            return Err(AnchorBindingError::InvalidInput(
                "sale_commitment_c_i and carton_sub_root must be non-zero",
            ));
        }
        let pos_pk = pos_sk.public_key()?;
        let digest = purchase_receipt_digest(
            receipt_id,
            &sale_commitment_c_i,
            &carton_sub_root,
            pos_did,
            untp_passport_uri,
            issued_at_unix,
        );
        let pos_proof = Self::sign_transition_digest(pos_sk, QECP_DOMAIN_POS_RECEIPT, &digest)?;
        Ok(PurchaseReceiptCredential {
            receipt_id: receipt_id.to_string(),
            sale_commitment_c_i,
            carton_sub_root,
            pos_did: pos_did.to_string(),
            untp_passport_uri: untp_passport_uri.to_string(),
            issued_at_unix,
            pos_pk,
            pos_proof,
        })
    }

    /// Verifies a Stage 4 `PurchaseReceiptCredential` fail-closed.
    pub fn verify_purchase_receipt(
        cred: &PurchaseReceiptCredential,
        expected_pos_pk: Option<&QecpPublicKey87>,
    ) -> Result<(), AnchorBindingError> {
        validate_did_qi_str(&cred.pos_did)?;
        if let Some(pin) = expected_pos_pk {
            if &cred.pos_pk != pin {
                return Err(AnchorBindingError::SignerMismatch);
            }
        }
        let digest = purchase_receipt_digest(
            &cred.receipt_id,
            &cred.sale_commitment_c_i,
            &cred.carton_sub_root,
            &cred.pos_did,
            &cred.untp_passport_uri,
            cred.issued_at_unix,
        );
        Self::verify_transition_digest(
            &cred.pos_pk,
            QECP_DOMAIN_POS_RECEIPT,
            &digest,
            &cred.pos_proof,
        )
    }

    /// Executes Stage 4 key rotation (`pk_0 -> pk_1`) and volatile-zeroizes `sk_0_seed`.
    pub fn rotate_genesis_to_active_vault(
        item_id: &str,
        sale_commitment_c_i: [u8; 32],
        sk_0_seed: &mut [u8; 32],
        buyer_did: &str,
        buyer_sk: &QecpSecretKey87,
        rotated_at_unix: u64,
    ) -> Result<KeyRotationProof, AnchorBindingError> {
        if item_id.trim().is_empty() || is_all_zero_32(&sale_commitment_c_i) {
            sk_0_seed.zeroize();
            return Err(AnchorBindingError::InvalidInput(
                "item_id and sale_commitment_c_i must be valid",
            ));
        }
        validate_did_qi_str(buyer_did)?;
        let (genesis_sk, genesis_pk_0) = Self::consume_genesis_seed_keypair(sk_0_seed)?;
        let buyer_pk_1 = buyer_sk.public_key()?;
        let digest = key_rotation_digest(
            item_id,
            &sale_commitment_c_i,
            &genesis_pk_0,
            buyer_did,
            &buyer_pk_1,
            rotated_at_unix,
        );
        let genesis_rotation_proof =
            Self::sign_transition_digest(&genesis_sk, QECP_DOMAIN_GENESIS_ROTATE, &digest)?;
        let buyer_claim_proof =
            Self::sign_transition_digest(buyer_sk, QECP_DOMAIN_BUYER_CLAIM, &digest)?;
        Ok(KeyRotationProof {
            item_id: item_id.to_string(),
            sale_commitment_c_i,
            genesis_pk_0,
            buyer_did: buyer_did.to_string(),
            buyer_pk_1,
            rotated_at_unix,
            genesis_rotation_proof,
            buyer_claim_proof,
        })
    }

    /// Verifies both the genesis `pk_0` signature and buyer `pk_1` co-signature on rotation.
    pub fn verify_key_rotation(
        rot: &KeyRotationProof,
        expected_genesis_pk: Option<&QecpPublicKey87>,
        expected_buyer_pk: Option<&QecpPublicKey87>,
    ) -> Result<(), AnchorBindingError> {
        validate_did_qi_str(&rot.buyer_did)?;
        if let Some(pin) = expected_genesis_pk {
            if &rot.genesis_pk_0 != pin {
                return Err(AnchorBindingError::SignerMismatch);
            }
        }
        if let Some(pin) = expected_buyer_pk {
            if &rot.buyer_pk_1 != pin {
                return Err(AnchorBindingError::SignerMismatch);
            }
        }
        let digest = key_rotation_digest(
            &rot.item_id,
            &rot.sale_commitment_c_i,
            &rot.genesis_pk_0,
            &rot.buyer_did,
            &rot.buyer_pk_1,
            rot.rotated_at_unix,
        );
        Self::verify_transition_digest(
            &rot.genesis_pk_0,
            QECP_DOMAIN_GENESIS_ROTATE,
            &digest,
            &rot.genesis_rotation_proof,
        )?;
        Self::verify_transition_digest(
            &rot.buyer_pk_1,
            QECP_DOMAIN_BUYER_CLAIM,
            &digest,
            &rot.buyer_claim_proof,
        )
    }

    /// Packs a verified `QecpProof87` into a single 48-byte parity-valid `NQuin` for `SlgArena`.
    pub fn to_sentinel_nquin_ref(
        sidecar_slot: u64,
        public: &QecpPublicKey87,
        proof: &QecpProof87,
        predicate_opcode: u64,
        verified_at_unix: u32,
    ) -> NQuin {
        QecpProofRef::from_verified_proof87(sidecar_slot, public, proof, verified_at_unix)
            .to_nquin(predicate_opcode)
    }
}

fn purchase_receipt_digest(
    receipt_id: &str,
    sale_commitment_c_i: &[u8; 32],
    carton_sub_root: &[u8; 32],
    pos_did: &str,
    untp_passport_uri: &str,
    issued_at_unix: u64,
) -> [u8; 32] {
    let mut buf = Vec::with_capacity(256);
    push_len_str(&mut buf, receipt_id);
    buf.extend_from_slice(sale_commitment_c_i);
    buf.extend_from_slice(carton_sub_root);
    push_len_str(&mut buf, pos_did);
    push_len_str(&mut buf, untp_passport_uri);
    buf.extend_from_slice(&issued_at_unix.to_le_bytes());
    let mut h = blake3::Hasher::new_derive_key("qualia:anchor:pos-receipt-digest:v1");
    h.update(&buf);
    *h.finalize().as_bytes()
}

fn key_rotation_digest(
    item_id: &str,
    sale_commitment_c_i: &[u8; 32],
    genesis_pk_0: &QecpPublicKey87,
    buyer_did: &str,
    buyer_pk_1: &QecpPublicKey87,
    rotated_at_unix: u64,
) -> [u8; 32] {
    let mut buf = Vec::with_capacity(256);
    push_len_str(&mut buf, item_id);
    buf.extend_from_slice(sale_commitment_c_i);
    buf.extend_from_slice(&genesis_pk_0.fingerprint32());
    push_len_str(&mut buf, buyer_did);
    buf.extend_from_slice(&buyer_pk_1.fingerprint32());
    buf.extend_from_slice(&rotated_at_unix.to_le_bytes());
    let mut h = blake3::Hasher::new_derive_key("qualia:anchor:key-rotation-digest:v1");
    h.update(&buf);
    *h.finalize().as_bytes()
}
