//! Post-Quantum W3C Data Integrity Proof Suites (`MlDsaSignature2024`,
//! `QecpHybridSignature2026`, `SlhDsaArchivalSignature2026`) over deterministic CBOR-LD.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use zeroize::{Zeroize, ZeroizeOnDrop};

use super::codecs::{CborLdCodec, CredentialCodec};
use super::{Credential, Proof, VcError};
use crate::crypto::fiduciary_crypto::MlDsaSignature;
use crate::crypto::network::mldsa::{
    self, MlDsaPublicKey, MlDsaSecretKey, MlDsaSignature as NetMlDsaSig, MlDsaVariant,
};
use crate::crypto::network::qecp::{
    sign_qecp87_deterministic, verify_qecp87, QecpProof87, QecpPublicKey87, QecpSecretKey87,
    QECP_PROOF87_WIRE_LEN,
};
use crate::crypto::network::slh_dsa::{
    self, SlhDsaPublicKey, SlhDsaSecretKey, SlhDsaSignature, SlhDsaVariant,
};

const DI_CONTEXT_MLDSA: &[u8] = b"w3c-di:MlDsaSignature2024";
const DI_CONTEXT_QECP: &[u8] = b"w3c-di:QecpHybridSignature2026";
const DI_CONTEXT_SLH: &[u8] = b"w3c-di:SlhDsaArchivalSignature2026";

/// Supported post-quantum W3C Data Integrity proof suites.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PqProofSuite {
    /// FIPS 204 ML-DSA-87 W3C Data Integrity suite (`MlDsaSignature2024`).
    MlDsaSignature2024,
    /// CNSA 2.0 Hybrid `Ed25519 + ML-DSA-87` W3C Data Integrity suite (`QecpHybridSignature2026`).
    QecpHybridSignature2026,
    /// FIPS 205 SLH-DSA archival W3C Data Integrity suite (`SlhDsaArchivalSignature2026`).
    SlhDsaArchivalSignature2026,
}

impl PqProofSuite {
    /// Canonical W3C `proof.type` label.
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MlDsaSignature2024 => "MlDsaSignature2024",
            Self::QecpHybridSignature2026 => "QecpHybridSignature2026",
            Self::SlhDsaArchivalSignature2026 => "SlhDsaArchivalSignature2026",
        }
    }
}

enum RuntimeKeys {
    MlDsa87(Box<MlDsaSecretKey>, Box<MlDsaPublicKey>),
    Qecp87(Box<QecpSecretKey87>, Box<QecpPublicKey87>),
    SlhDsa(Box<SlhDsaSecretKey>, Box<SlhDsaPublicKey>),
}

/// Post-Quantum W3C Data Integrity runtime (zeroized on drop, redacted `Debug`).
pub struct PqDataIntegrityRuntime {
    suite: PqProofSuite,
    keys: RuntimeKeys,
}

impl Zeroize for PqDataIntegrityRuntime {
    fn zeroize(&mut self) {
        match &mut self.keys {
            RuntimeKeys::MlDsa87(sk, _) => sk.zeroize(),
            RuntimeKeys::Qecp87(sk, _) => {
                sk.mldsa87_sk.zeroize();
                sk.ed25519_seed.zeroize();
            }
            RuntimeKeys::SlhDsa(sk, _) => sk.zeroize(),
        }
    }
}

impl ZeroizeOnDrop for PqDataIntegrityRuntime {}

impl Drop for PqDataIntegrityRuntime {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl fmt::Debug for PqDataIntegrityRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PqDataIntegrityRuntime")
            .field("suite", &self.suite)
            .field("secret", &"[REDACTED]")
            .finish()
    }
}

fn canonical_payload_bytes(cred: &Credential, suite: PqProofSuite) -> Result<Vec<u8>, VcError> {
    let mut bare = cred.clone();
    bare.proof = None;
    let body = CborLdCodec
        .encode(&bare)
        .map_err(|e| VcError::SerializationError(format!("{e:?}")))?;
    let mut out = Vec::with_capacity(suite.as_str().len() + 4 + body.len());
    out.extend_from_slice(&(suite.as_str().len() as u32).to_be_bytes());
    out.extend_from_slice(suite.as_str().as_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

fn parse_rfc3339_unix(s: &str) -> Result<u64, VcError> {
    let dt = chrono::DateTime::parse_from_rfc3339(s)
        .map_err(|e| VcError::SerializationError(format!("invalid expirationDate: {e}")))?;
    u64::try_from(dt.timestamp())
        .map_err(|_| VcError::SerializationError("negative timestamp".into()))
}

impl PqDataIntegrityRuntime {
    /// Derives a deterministic PQ Data Integrity runtime for `suite` from a 32-byte seed.
    pub fn from_seed(suite: PqProofSuite, seed: &[u8; 32]) -> Result<Self, VcError> {
        let keys = match suite {
            PqProofSuite::MlDsaSignature2024 => {
                let (sk, pk) = mldsa::keygen_from_seed(MlDsaVariant::MlDsa87, seed);
                RuntimeKeys::MlDsa87(Box::new(sk), Box::new(pk))
            }
            PqProofSuite::QecpHybridSignature2026 => {
                let (sk, pk) = QecpSecretKey87::derive_from_master_seed(seed, DI_CONTEXT_QECP);
                RuntimeKeys::Qecp87(Box::new(sk), Box::new(pk))
            }
            PqProofSuite::SlhDsaArchivalSignature2026 => {
                let (sk, pk) = slh_dsa::keygen_from_master_seed(SlhDsaVariant::Sha2_128s, seed)
                    .map_err(|e| VcError::CryptoError(format!("{e:?}")))?;
                RuntimeKeys::SlhDsa(Box::new(sk), Box::new(pk))
            }
        };
        Ok(Self { suite, keys })
    }

    #[inline]
    pub fn suite(&self) -> PqProofSuite {
        self.suite
    }

    /// Canonicalizes `credential` via deterministic CBOR-LD, signs it with this PQ suite,
    /// and attaches a W3C Data Integrity [`Proof`].
    pub fn issue(
        &self,
        mut credential: Credential,
        verification_method: Option<&str>,
    ) -> Result<Credential, VcError> {
        credential.proof = None;
        let payload = canonical_payload_bytes(&credential, self.suite)?;
        let sig_bytes: Vec<u8> = match &self.keys {
            RuntimeKeys::MlDsa87(sk, _) => {
                let sig = mldsa::sign_deterministic(sk, &payload, DI_CONTEXT_MLDSA)
                    .map_err(|e| VcError::CryptoError(format!("{e:?}")))?;
                sig.as_bytes().to_vec()
            }
            RuntimeKeys::Qecp87(sk, _) => {
                let mut proof = QecpProof87::zeroed();
                sign_qecp87_deterministic(sk, &payload, DI_CONTEXT_QECP, &mut proof)
                    .map_err(|e| VcError::CryptoError(format!("{e:?}")))?;
                let mut wire = [0u8; QECP_PROOF87_WIRE_LEN];
                proof.encode_into(&mut wire);
                wire.to_vec()
            }
            RuntimeKeys::SlhDsa(sk, _) => {
                let sig = slh_dsa::sign_deterministic(sk.variant(), sk, &payload, DI_CONTEXT_SLH)
                    .map_err(|e| VcError::CryptoError(format!("{e:?}")))?;
                sig.as_bytes().to_vec()
            }
        };

        credential.proof = Some(Proof {
            proof_type: self.suite.as_str().to_string(),
            created: "2026-12-01T00:00:00Z".to_string(),
            verification_method: verification_method.unwrap_or("default").to_string(),
            proof_purpose: "assertionMethod".to_string(),
            proof_value: MlDsaSignature { sig_bytes },
        });
        Ok(credential)
    }

    /// Verifies a credential's PQ Data Integrity proof fail-closed (missing proof, suite
    /// mismatch / classical downgrade, tampered claims, or invalid signature all fail).
    pub fn verify_credential(&self, credential: &Credential) -> Result<bool, VcError> {
        let proof = credential.proof.as_ref().ok_or(VcError::MissingProof)?;
        if proof.proof_type != self.suite.as_str() {
            return Err(VcError::VerificationFailed);
        }
        let payload = canonical_payload_bytes(credential, self.suite)?;
        let sig_bytes = &proof.proof_value.sig_bytes;

        let ok = match &self.keys {
            RuntimeKeys::MlDsa87(_, pk) => {
                let parsed = NetMlDsaSig::try_from_slice(MlDsaVariant::MlDsa87, sig_bytes)
                    .map_err(|_| VcError::VerificationFailed)?;
                mldsa::verify_with_context(pk, &payload, DI_CONTEXT_MLDSA, &parsed).is_ok()
            }
            RuntimeKeys::Qecp87(_, pk) => {
                let parsed = QecpProof87::decode_slice(sig_bytes)
                    .map_err(|_| VcError::VerificationFailed)?;
                verify_qecp87(pk, &payload, DI_CONTEXT_QECP, &parsed).is_ok()
            }
            RuntimeKeys::SlhDsa(_, pk) => {
                let parsed = SlhDsaSignature::try_from_slice(pk.variant(), sig_bytes)
                    .map_err(|_| VcError::VerificationFailed)?;
                slh_dsa::verify(pk.variant(), pk, &payload, DI_CONTEXT_SLH, &parsed).is_ok()
            }
        };
        if !ok {
            return Err(VcError::VerificationFailed);
        }
        Ok(true)
    }

    /// Verifies the credential's PQ signature AND enforces `expirationDate` against `now_unix`.
    pub fn verify_credential_at(
        &self,
        credential: &Credential,
        now_unix: u64,
    ) -> Result<bool, VcError> {
        self.verify_credential(credential)?;
        if let Some(exp_str) = credential.credential_subject.get("expirationDate") {
            let exp_unix = parse_rfc3339_unix(exp_str)?;
            if now_unix >= exp_unix {
                return Err(VcError::VerificationFailed);
            }
        }
        Ok(true)
    }
}

/// Signs a credential with an arbitrary [`SlhDsaSecretKey`] under `SlhDsaArchivalSignature2026`.
pub fn sign_slh_dsa_archival_2026(
    credential: &Credential,
    sk: &SlhDsaSecretKey,
    verification_method: &str,
) -> Result<Credential, VcError> {
    let mut out = credential.clone();
    out.proof = None;
    let payload = canonical_payload_bytes(&out, PqProofSuite::SlhDsaArchivalSignature2026)?;
    let sig = slh_dsa::sign_deterministic(sk.variant(), sk, &payload, DI_CONTEXT_SLH)
        .map_err(|e| VcError::CryptoError(format!("{e:?}")))?;
    out.proof = Some(Proof {
        proof_type: PqProofSuite::SlhDsaArchivalSignature2026
            .as_str()
            .to_string(),
        created: "2026-12-06T00:00:00Z".to_string(),
        verification_method: verification_method.to_string(),
        proof_purpose: "assertionMethod".to_string(),
        proof_value: MlDsaSignature {
            sig_bytes: sig.as_bytes().to_vec(),
        },
    });
    Ok(out)
}

/// Verifies a `SlhDsaArchivalSignature2026` credential against `pk`.
pub fn verify_slh_dsa_archival_2026(
    credential: &Credential,
    pk: &SlhDsaPublicKey,
) -> Result<bool, VcError> {
    let proof = credential.proof.as_ref().ok_or(VcError::MissingProof)?;
    if proof.proof_type != PqProofSuite::SlhDsaArchivalSignature2026.as_str() {
        return Err(VcError::VerificationFailed);
    }
    let payload = canonical_payload_bytes(credential, PqProofSuite::SlhDsaArchivalSignature2026)?;
    let sig = SlhDsaSignature::try_from_slice(pk.variant(), &proof.proof_value.sig_bytes)
        .map_err(|_| VcError::VerificationFailed)?;
    slh_dsa::verify(pk.variant(), pk, &payload, DI_CONTEXT_SLH, &sig)
        .map_err(|_| VcError::VerificationFailed)?;
    Ok(true)
}
