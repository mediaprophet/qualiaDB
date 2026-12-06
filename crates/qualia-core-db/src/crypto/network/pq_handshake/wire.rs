//! Versioned wire frames and mutual QECP-87 proof wrapper for live CRY-02 handshakes.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::hybrid_kem::reject_weak_x25519_point;
use crate::crypto::network::kem::{MlKemPublicKey, MlKemVariant};
use crate::crypto::network::minima::{PROFILE_CLASSICAL, PROFILE_QPR_PQ_1};
use crate::crypto::network::qecp::{
    verify_qecp87, QecpProof87, QecpPublicKey87, QECP_PROOF87_WIRE_LEN,
};
use crate::crypto::network::types::{ML_KEM_768_CT_LEN, ML_KEM_768_PK_LEN, X25519_LEN};
use crate::net::qdnf::types::StrongDigest;

/// Wire version byte for CRY-02 live framed handshake shares.
pub const HANDSHAKE_WIRE_VERSION: u8 = 0x01;
/// Mutual QECP-87 proof domain separation context.
pub const HANDSHAKE_PROOF_CONTEXT: &[u8] = b"cry02-mutual-proof";

/// Framed initiator share length: `profile(1) || version(1) || ml_kem_768_pk(1184) || x25519_pk(32)`.
pub const FRAMED_INITIATOR_SHARE_LEN: usize = 2 + ML_KEM_768_PK_LEN + X25519_LEN;
/// Framed responder share length: `profile(1) || version(1) || ml_kem_768_ct(1088) || x25519_pk(32)`.
pub const FRAMED_RESPONDER_SHARE_LEN: usize = 2 + ML_KEM_768_CT_LEN + X25519_LEN;

fn validate_wire_prefix(profile_byte: u8, version_byte: u8) -> Result<(), CryptoError> {
    if profile_byte == PROFILE_CLASSICAL as u8 {
        return Err(CryptoError::Downgrade);
    }
    if profile_byte != PROFILE_QPR_PQ_1 as u8 {
        return Err(CryptoError::UnknownProfile);
    }
    if version_byte != HANDSHAKE_WIRE_VERSION {
        return Err(CryptoError::Unsupported);
    }
    Ok(())
}

/// Framed CRY-02 initiator key share (`profile || version || ml_kem_768_pk || x25519_pk`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandshakeInitiatorShare {
    pub ml_kem_pk: [u8; ML_KEM_768_PK_LEN],
    pub x25519_pk: [u8; X25519_LEN],
}

impl HandshakeInitiatorShare {
    /// Encodes into a framed byte vector with mandatory `qpr-pq-1` profile prefix.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(FRAMED_INITIATOR_SHARE_LEN);
        out.push(PROFILE_QPR_PQ_1 as u8);
        out.push(HANDSHAKE_WIRE_VERSION);
        out.extend_from_slice(&self.ml_kem_pk);
        out.extend_from_slice(&self.x25519_pk);
        out
    }

    /// Parses and validates a framed initiator share fail-closed.
    pub fn from_bytes(src: &[u8]) -> Result<Self, CryptoError> {
        if src.len() < 2 {
            return Err(CryptoError::Truncated);
        }
        validate_wire_prefix(src[0], src[1])?;
        if src.len() < FRAMED_INITIATOR_SHARE_LEN {
            return Err(CryptoError::Truncated);
        }
        if src.len() != FRAMED_INITIATOR_SHARE_LEN {
            return Err(CryptoError::Malformed);
        }
        let _ = MlKemPublicKey::from_slice(MlKemVariant::MlKem768, &src[2..2 + ML_KEM_768_PK_LEN])?;
        let mut ml_kem_pk = [0u8; ML_KEM_768_PK_LEN];
        ml_kem_pk.copy_from_slice(&src[2..2 + ML_KEM_768_PK_LEN]);
        let mut x25519_pk = [0u8; X25519_LEN];
        x25519_pk.copy_from_slice(&src[2 + ML_KEM_768_PK_LEN..]);
        reject_weak_x25519_point(&x25519_pk)?;
        Ok(Self {
            ml_kem_pk,
            x25519_pk,
        })
    }
}

/// Framed CRY-02 responder key share (`profile || version || ml_kem_768_ct || x25519_pk`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandshakeResponderShare {
    pub ml_kem_ct: [u8; ML_KEM_768_CT_LEN],
    pub x25519_pk: [u8; X25519_LEN],
}

impl HandshakeResponderShare {
    /// Framed responder shares carry an explicit 2-byte profile/version prefix.
    pub const fn has_version_prefix() -> bool {
        true
    }

    /// Encodes into a framed byte vector with mandatory `qpr-pq-1` profile prefix.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(FRAMED_RESPONDER_SHARE_LEN);
        out.push(PROFILE_QPR_PQ_1 as u8);
        out.push(HANDSHAKE_WIRE_VERSION);
        out.extend_from_slice(&self.ml_kem_ct);
        out.extend_from_slice(&self.x25519_pk);
        out
    }

    /// Parses and validates a framed responder share fail-closed.
    pub fn from_bytes(src: &[u8]) -> Result<Self, CryptoError> {
        if src.len() < 2 {
            return Err(CryptoError::Truncated);
        }
        validate_wire_prefix(src[0], src[1])?;
        if src.len() < FRAMED_RESPONDER_SHARE_LEN {
            return Err(CryptoError::Truncated);
        }
        if src.len() != FRAMED_RESPONDER_SHARE_LEN {
            return Err(CryptoError::Malformed);
        }
        let mut ml_kem_ct = [0u8; ML_KEM_768_CT_LEN];
        ml_kem_ct.copy_from_slice(&src[2..2 + ML_KEM_768_CT_LEN]);
        let mut x25519_pk = [0u8; X25519_LEN];
        x25519_pk.copy_from_slice(&src[2 + ML_KEM_768_CT_LEN..]);
        reject_weak_x25519_point(&x25519_pk)?;
        Ok(Self {
            ml_kem_ct,
            x25519_pk,
        })
    }
}

/// Mutual QECP-87 (`Ed25519 + ML-DSA-87`) handshake authentication proof bound to a transcript digest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandshakeProof {
    pub qecp: QecpProof87,
}

impl HandshakeProof {
    /// Encodes to the canonical `4,697`-byte QECP v1 wire proof (`QECP\x01\x87 || mldsa87 || ed25519`).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = [0u8; QECP_PROOF87_WIRE_LEN];
        self.qecp.encode_into(&mut out);
        out.to_vec()
    }

    /// Decodes a canonical `4,697`-byte QECP v1 wire proof fail-closed.
    pub fn from_bytes(src: &[u8]) -> Result<Self, CryptoError> {
        let qecp = QecpProof87::decode_slice(src)?;
        Ok(Self { qecp })
    }

    /// Verifies both ML-DSA-87 and Ed25519 signatures against `peer_pk` and `transcript_digest`.
    pub fn verify_against_transcript(
        &self,
        peer_pk: &QecpPublicKey87,
        transcript_digest: StrongDigest,
    ) -> bool {
        if transcript_digest == StrongDigest::ZERO {
            return false;
        }
        verify_qecp87(peer_pk, &transcript_digest.0, HANDSHAKE_PROOF_CONTEXT, &self.qecp).is_ok()
    }
}
