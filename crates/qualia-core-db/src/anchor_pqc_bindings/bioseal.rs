//! QECP (`Ed25519 + ML-DSA-87`) Cancelable `BioSeal` Commitment Binder.
//!
//! Binds ISO/IEC 24745 cancelable LWE `BioSeal` commitments (`r_commit`, `morph_salt` hash,
//! `controller_did:qi`, `context_id`) using dual post-quantum QECP signatures without ever
//! accepting, storing, or exporting raw biometric templates (`natural-order-biometrics.shacl.n3`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use zeroize::Zeroize;

use super::{is_all_zero_32, push_len_str, validate_did_qi_str, AnchorBindingError};
use crate::crypto::network::qecp::{
    sign_qecp87_deterministic, verify_qecp87, QecpProof87, QecpPublicKey87, QecpSecretKey87,
};

const QECP_BIOSEAL_CONTEXT: &[u8] = b"qualia:bioseal:qecp-bind:v1";

/// Type-level proof enforcing `wellfair:rawTemplateExportPermitted = false`.
///
/// The private field guarantees no caller can construct a `true` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawTemplateExportForbidden {
    _seal: (),
}

impl RawTemplateExportForbidden {
    pub const PERMITTED: bool = false;

    pub const fn forbidden() -> Self {
        Self { _seal: () }
    }

    pub const fn is_permitted(self) -> bool {
        false
    }

    /// Fails closed if any caller requests `rawTemplateExportPermitted == true`.
    pub fn reject_if_permitted(permitted: bool) -> Result<Self, AnchorBindingError> {
        if permitted {
            return Err(AnchorBindingError::RawTemplateForbidden);
        }
        Ok(Self::forbidden())
    }
}

impl Default for RawTemplateExportForbidden {
    fn default() -> Self {
        Self::forbidden()
    }
}

/// Cancelable `BioSeal` commitment metadata (zero raw biometric templates).
#[derive(Debug, Clone, Copy)]
pub struct BioSealCommitmentRequest<'a> {
    pub controller_did: &'a str,
    pub relationship_peer_did: &'a str,
    pub context_id: &'a str,
    pub r_commit: [u8; 32],
    pub morph_salt_hash: [u8; 32],
    pub helper_digest: [u8; 32],
    pub raw_template_export_permitted: RawTemplateExportForbidden,
}

/// QECP-attested cancelable LWE `BioSeal` binding record (contains zero raw biometrics or raw salt).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundBioSealCommitment {
    pub controller_did: String,
    pub relationship_peer_did: String,
    pub context_id: String,
    pub r_commit: [u8; 32],
    pub morph_salt_hash: [u8; 32],
    pub helper_digest: [u8; 32],
    pub raw_template_export_permitted: RawTemplateExportForbidden,
    pub controller_pk: QecpPublicKey87,
    pub proof: QecpProof87,
}

/// QECP (`Ed25519 + ML-DSA-87`) binder for relationship-salted cancelable `BioSeal` commitments.
#[derive(Debug, Default, Clone, Copy)]
pub struct QecpBioSealBinder;

impl QecpBioSealBinder {
    /// Computes a domain-separated one-way BLAKE3 hash of a relationship `morph_salt`.
    pub fn hash_morph_salt(morph_salt: &[u8; 32]) -> Result<[u8; 32], AnchorBindingError> {
        if is_all_zero_32(morph_salt) {
            return Err(AnchorBindingError::InvalidSalt);
        }
        let mut h = blake3::Hasher::new_derive_key("qualia:bioseal:morph-salt-hash:v1");
        h.update(morph_salt);
        Ok(*h.finalize().as_bytes())
    }

    /// Computes a context- and peer-bound one-way `morph_salt` hash for cross-context unlinkability.
    pub fn hash_morph_salt_for_context(
        morph_salt: &[u8; 32],
        relationship_peer_did: &str,
        context_id: &str,
    ) -> Result<[u8; 32], AnchorBindingError> {
        if is_all_zero_32(morph_salt) {
            return Err(AnchorBindingError::InvalidSalt);
        }
        if relationship_peer_did.trim().is_empty() || context_id.trim().is_empty() {
            return Err(AnchorBindingError::InvalidInput(
                "relationship_peer_did and context_id cannot be empty",
            ));
        }
        let mut h = blake3::Hasher::new_derive_key("qualia:bioseal:context-salt-hash:v1");
        h.update(&(relationship_peer_did.len() as u32).to_be_bytes());
        h.update(relationship_peer_did.as_bytes());
        h.update(&(context_id.len() as u32).to_be_bytes());
        h.update(context_id.as_bytes());
        h.update(morph_salt);
        Ok(*h.finalize().as_bytes())
    }

    /// Binds `(r_commit, morph_salt_hash, controller_did:qi, context_id)` under QECP
    /// (`Ed25519 + ML-DSA-87`) without ever accepting raw biometric templates.
    pub fn bind_commitment(
        &self,
        controller_sk: &QecpSecretKey87,
        req: &BioSealCommitmentRequest<'_>,
    ) -> Result<BoundBioSealCommitment, AnchorBindingError> {
        validate_did_qi_str(req.controller_did)?;
        if req.relationship_peer_did.trim().is_empty() || req.context_id.trim().is_empty() {
            return Err(AnchorBindingError::InvalidInput(
                "relationship_peer_did and context_id cannot be empty",
            ));
        }
        if is_all_zero_32(&req.r_commit)
            || is_all_zero_32(&req.morph_salt_hash)
            || is_all_zero_32(&req.helper_digest)
        {
            return Err(AnchorBindingError::InvalidInput(
                "r_commit, morph_salt_hash, and helper_digest must be non-zero",
            ));
        }
        let controller_pk = controller_sk.public_key()?;
        let digest = bioseal_binding_digest(
            req.controller_did,
            req.relationship_peer_did,
            req.context_id,
            &req.r_commit,
            &req.morph_salt_hash,
            &req.helper_digest,
            &controller_pk,
        );
        let mut proof = QecpProof87::zeroed();
        sign_qecp87_deterministic(controller_sk, &digest, QECP_BIOSEAL_CONTEXT, &mut proof)?;
        Ok(BoundBioSealCommitment {
            controller_did: req.controller_did.to_string(),
            relationship_peer_did: req.relationship_peer_did.to_string(),
            context_id: req.context_id.to_string(),
            r_commit: req.r_commit,
            morph_salt_hash: req.morph_salt_hash,
            helper_digest: req.helper_digest,
            raw_template_export_permitted: req.raw_template_export_permitted,
            controller_pk,
            proof,
        })
    }

    /// Verifies a QECP-attested `BoundBioSealCommitment` fail-closed.
    pub fn verify_binding(
        &self,
        bound: &BoundBioSealCommitment,
        expected_controller_pk: Option<&QecpPublicKey87>,
    ) -> Result<(), AnchorBindingError> {
        validate_did_qi_str(&bound.controller_did)?;
        if bound.relationship_peer_did.trim().is_empty() || bound.context_id.trim().is_empty() {
            return Err(AnchorBindingError::InvalidInput(
                "relationship_peer_did and context_id cannot be empty",
            ));
        }
        if is_all_zero_32(&bound.r_commit)
            || is_all_zero_32(&bound.morph_salt_hash)
            || is_all_zero_32(&bound.helper_digest)
        {
            return Err(AnchorBindingError::InvalidInput(
                "r_commit, morph_salt_hash, and helper_digest must be non-zero",
            ));
        }
        if let Some(pin) = expected_controller_pk {
            if &bound.controller_pk != pin {
                return Err(AnchorBindingError::SignerMismatch);
            }
        }
        let digest = bioseal_binding_digest(
            &bound.controller_did,
            &bound.relationship_peer_did,
            &bound.context_id,
            &bound.r_commit,
            &bound.morph_salt_hash,
            &bound.helper_digest,
            &bound.controller_pk,
        );
        verify_qecp87(
            &bound.controller_pk,
            &digest,
            QECP_BIOSEAL_CONTEXT,
            &bound.proof,
        )?;
        Ok(())
    }

    /// Derives an unlinkable per-relationship verification tag from the fuzzy-extracted
    /// secret `R` (never raw biometric features), `morph_salt`, and live challenge nonce.
    pub fn derive_relationship_tag(
        &self,
        controller_did: &str,
        relationship_peer_did: &str,
        context_id: &str,
        morph_salt: &[u8; 32],
        reproduced_r: &[u8; 32],
        challenge_nonce: &[u8; 32],
    ) -> Result<[u8; 32], AnchorBindingError> {
        validate_did_qi_str(controller_did)?;
        if relationship_peer_did.trim().is_empty() || context_id.trim().is_empty() {
            return Err(AnchorBindingError::InvalidInput(
                "relationship_peer_did and context_id cannot be empty",
            ));
        }
        if is_all_zero_32(morph_salt)
            || is_all_zero_32(reproduced_r)
            || is_all_zero_32(challenge_nonce)
        {
            return Err(AnchorBindingError::InvalidInput(
                "morph_salt, reproduced_r, and challenge_nonce must be non-zero",
            ));
        }
        let mut buf = Vec::with_capacity(
            128 + controller_did.len() + relationship_peer_did.len() + context_id.len(),
        );
        push_len_str(&mut buf, controller_did);
        push_len_str(&mut buf, relationship_peer_did);
        push_len_str(&mut buf, context_id);
        buf.extend_from_slice(morph_salt);
        buf.extend_from_slice(reproduced_r);
        buf.extend_from_slice(challenge_nonce);
        let mut h = blake3::Hasher::new_derive_key("qualia:bioseal:relationship-tag:v1");
        h.update(&buf);
        buf.zeroize();
        Ok(*h.finalize().as_bytes())
    }
}

fn bioseal_binding_digest(
    controller_did: &str,
    relationship_peer_did: &str,
    context_id: &str,
    r_commit: &[u8; 32],
    morph_salt_hash: &[u8; 32],
    helper_digest: &[u8; 32],
    controller_pk: &QecpPublicKey87,
) -> [u8; 32] {
    let mut buf = Vec::with_capacity(256);
    push_len_str(&mut buf, controller_did);
    push_len_str(&mut buf, relationship_peer_did);
    push_len_str(&mut buf, context_id);
    buf.extend_from_slice(r_commit);
    buf.extend_from_slice(morph_salt_hash);
    buf.extend_from_slice(helper_digest);
    buf.extend_from_slice(&controller_pk.fingerprint32());
    buf.push(u8::from(RawTemplateExportForbidden::PERMITTED));
    let mut h = blake3::Hasher::new_derive_key("qualia:bioseal:binding-digest:v1");
    h.update(&buf);
    *h.finalize().as_bytes()
}
