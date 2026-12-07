//! Post-Quantum Cryptographic Bindings for Visual, Physical, Biometric & EMF Anchors (`WP-ANCHOR-11`).
//!
//! Binds the §11.2 custody, safeguarding, biometric, archival, and selective-disclosure
//! workflows directly to QualiaDB's finalized post-quantum primitives:
//! - [`QecpAnchorCustodyEngine`]: `Ed25519 + ML-DSA-87` (`crypto::network::qecp`), `did:qi::qecp`,
//!   BLAKE3 blinded POS commitments, `sk_0_seed` retail QR genesis derivation, and 6-stage
//!   custody transition proofs (`PurchaseReceiptCredential`, `CustodyRelinquish`,
//!   `CustodyTransferCredential`).
//! - [`HpkePqChildCapsuleSealer`]: RFC 9180 PQ-HPKE (`X-Wing` / `ML-KEM-1024 + ChaCha20Poly1305`)
//!   offline child safeguarding payloads bound to `(epoch_id, anvil_np64_device_uuid)` AAD inside
//!   `<= 4096` byte NFC garment-button framing.
//! - [`QecpBioSealBinder`]: Cancelable LWE `BioSeal` commitments (`r_commit`, `morph_salt` hash,
//!   `controller_did:qi`, `context_id`) without ever accepting raw biometric templates.
//! - [`SlhDsaArchivalRootSealer`]: FIPS 205 `SLH-DSA` archival root profiles for multi-decade
//!   `.qar` (`QAR\0` v1) custody chains and live-call witness roots.
//! - [`PqSdAclWarrantyDiscloser`]: Merkle-salted `crypto::pq_sd` ACL s 100(4) selective
//!   disclosure proving `(supply_date, supplier_abn, batch_id)` while blinding `price_paid_cents`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use subtle::ConstantTimeEq;

use crate::crypto::network::errors::CryptoError;
use crate::did_qi::QiError;

pub mod archival;
pub mod bioseal;
pub mod custody;
pub mod custody_transitions;
pub mod hpke_capsule;
pub mod warranty_sd;

#[cfg(test)]
mod tests;

pub use archival::{
    BitemporalTimestamps, QarArchivalRootSeal, QarCustodyChainRootInput, QarLiveCallWitnessInput,
    SlhDsaArchivalRootSealer, MAX_CAUSAL_PHOTON_LOOP_MS, MIN_RPPG_LIVENESS_PAD_SCORE,
};
pub use bioseal::{
    BioSealCommitmentRequest, BoundBioSealCommitment, QecpBioSealBinder,
    RawTemplateExportForbidden,
};
pub use custody::{
    CustodyStage, GenesisSeed32, InMemoryQiStore, KeyRotationProof, PurchaseReceiptCredential,
    QecpAnchorCustodyEngine, ANCHOR_POS_COMMIT_DOMAIN, QECP_DOMAIN_BUYER_CLAIM,
    QECP_DOMAIN_GENESIS_ROTATE, QECP_DOMAIN_POS_RECEIPT,
};
pub use custody_transitions::{
    CustodyRelinquish, CustodyTransferCredential, CustodyTransferTarget,
    QECP_DOMAIN_CUSTODY_RELINQUISH, QECP_DOMAIN_P2P_TRANSFER, QECP_DOMAIN_RETAIL_RESEAL,
};
pub use hpke_capsule::{
    AnvilNp64DeviceUuid, HpkePqChildCapsuleSealer, SealedChildCapsule, NFC_BUTTON_MAX_BYTES,
    NFC_CAPSULE_MAX_BYTES, NFC_CAPSULE_MIN_BYTES, NFC_FRAME_MAGIC,
};
pub use warranty_sd::{
    AclReceiptCommitment, AclSection100Claims, GiftWarrantyPresentation,
    PqSdAclWarrantyDiscloser,
};

/// Fail-closed error surface across all PQC anchor bindings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnchorBindingError {
    Crypto(CryptoError),
    DidQi(QiError),
    InvalidInput(&'static str),
    InvalidSeed,
    InvalidSalt,
    CommitmentMismatch,
    PayloadTooLarge { size: usize, max: usize },
    MalformedFrame(&'static str),
    EpochMismatch,
    InvalidStageTransition,
    SignerMismatch,
    RawTemplateForbidden,
    MissingClaim(&'static str),
    Unauthorized(&'static str),
}

impl fmt::Display for AnchorBindingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Crypto(err) => write!(f, "crypto error: {err}"),
            Self::DidQi(err) => write!(f, "did:qi error: {}", err.token()),
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Self::InvalidSeed => write!(f, "invalid 32-byte seed (must be non-zero)"),
            Self::InvalidSalt => write!(f, "invalid 32-byte blinding salt (must be non-zero)"),
            Self::CommitmentMismatch => write!(f, "commitment verification mismatch"),
            Self::PayloadTooLarge { size, max } => {
                write!(f, "payload size {size} bytes exceeds maximum {max} bytes")
            }
            Self::MalformedFrame(msg) => write!(f, "malformed frame: {msg}"),
            Self::EpochMismatch => write!(f, "capsule epoch identifier mismatch"),
            Self::InvalidStageTransition => write!(f, "invalid 6-stage custody transition"),
            Self::SignerMismatch => write!(f, "signer identity or public key mismatch"),
            Self::RawTemplateForbidden => {
                write!(f, "raw biometric template export is strictly forbidden")
            }
            Self::MissingClaim(claim) => write!(f, "missing required disclosed claim '{claim}'"),
            Self::Unauthorized(msg) => write!(f, "unauthorized: {msg}"),
        }
    }
}

impl std::error::Error for AnchorBindingError {}

impl From<CryptoError> for AnchorBindingError {
    fn from(err: CryptoError) -> Self {
        Self::Crypto(err)
    }
}

impl From<QiError> for AnchorBindingError {
    fn from(err: QiError) -> Self {
        Self::DidQi(err)
    }
}

#[inline]
pub(crate) fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    bool::from(a.ct_eq(b))
}

#[inline]
pub(crate) fn is_all_zero_32(bytes: &[u8; 32]) -> bool {
    bool::from(bytes.ct_eq(&[0u8; 32]))
}

#[inline]
pub(crate) fn push_len_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(bytes);
}

#[inline]
pub(crate) fn push_len_str(out: &mut Vec<u8>, s: &str) {
    push_len_bytes(out, s.as_bytes());
}

pub(crate) fn validate_did_qi_str(did: &str) -> Result<crate::did_qi::DidQi, AnchorBindingError> {
    crate::did_qi::parse_did(did.as_bytes()).map_err(AnchorBindingError::DidQi)
}
