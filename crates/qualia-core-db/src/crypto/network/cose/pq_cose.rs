//! Post-Quantum COSE (`COSE_Sign1` and `COSE-HPKE`) envelopes over deterministic CBOR.
//!
//! Registers distinct negative IETF / Qualia COSE algorithm IDs for:
//! - `ML-DSA-44` (`-48`), `ML-DSA-65` (`-49`), `ML-DSA-87` (`-50`)
//! - `SLH-DSA-*` (`-51` .. `-62`)
//! - `QECP-65` (`-65065`), `QECP-87` (`-65087`)
//! - `COSE-HPKE` over `X-Wing` (`-65100`), `ML-KEM-768` (`-65101`), `ML-KEM-1024` (`-65102`)
//!
//! Classical-only COSE algorithm IDs (`-7`, `-8`, `-19`, `-35`, `-37`, `-257`) are
//! rejected fail-closed.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use super::pq_cose_cbor::{
    cbor_put_bytes, cbor_put_head, decode_protected_alg, encode_protected_alg,
    encode_sig_structure, StrictReader, COSE_SIGN1_TAG,
};
use crate::crypto::network::digest::shake256_xof;
use crate::crypto::network::dual_sign::{sign_dual, verify_dual, DualProof};
use crate::crypto::network::ed25519::public_from_seed as ed25519_public_from_seed;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::hpke_pq::HpkeKem;
use crate::crypto::network::mldsa::{
    self, MlDsaPublicKey, MlDsaSecretKey, MlDsaSignature, MlDsaVariant,
};
use crate::crypto::network::qecp::{
    sign_qecp87_deterministic, verify_qecp87, QecpProof87, QecpPublicKey87, QecpSecretKey87,
    QECP_PROOF87_WIRE_LEN,
};
use crate::crypto::network::slh_dsa::{
    self, SlhDsaPublicKey, SlhDsaSecretKey, SlhDsaSignature, SlhDsaVariant,
};
use crate::crypto::network::types::{
    ED25519_PK_LEN, ED25519_SIG_LEN, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN, ML_DSA_65_SK_LEN,
};

/// Registered PQ COSE algorithm identifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PqCoseAlg {
    MlDsa44,
    MlDsa65,
    MlDsa87,
    SlhDsaSha2_128s,
    SlhDsaSha2_128f,
    SlhDsaSha2_192s,
    SlhDsaSha2_192f,
    SlhDsaSha2_256s,
    SlhDsaSha2_256f,
    SlhDsaShake128s,
    SlhDsaShake128f,
    SlhDsaShake192s,
    SlhDsaShake192f,
    SlhDsaShake256s,
    SlhDsaShake256f,
    Qecp65,
    Qecp87,
    CoseHpkeXWing,
    CoseHpkeMlKem768,
    CoseHpkeMlKem1024,
}

impl PqCoseAlg {
    /// Registered negative COSE algorithm ID (never collides with classical ECDSA/EdDSA/RSA).
    #[inline]
    pub const fn cose_alg_id(self) -> i64 {
        match self {
            Self::MlDsa44 => -48,
            Self::MlDsa65 => -49,
            Self::MlDsa87 => -50,
            Self::SlhDsaSha2_128s => -51,
            Self::SlhDsaSha2_128f => -52,
            Self::SlhDsaSha2_192s => -53,
            Self::SlhDsaSha2_192f => -54,
            Self::SlhDsaSha2_256s => -55,
            Self::SlhDsaSha2_256f => -56,
            Self::SlhDsaShake128s => -57,
            Self::SlhDsaShake128f => -58,
            Self::SlhDsaShake192s => -59,
            Self::SlhDsaShake192f => -60,
            Self::SlhDsaShake256s => -61,
            Self::SlhDsaShake256f => -62,
            Self::Qecp65 => -65065,
            Self::Qecp87 => -65087,
            Self::CoseHpkeXWing => -65100,
            Self::CoseHpkeMlKem768 => -65101,
            Self::CoseHpkeMlKem1024 => -65102,
        }
    }

    /// Parses a PQ COSE algorithm ID, failing closed on classical-only and unregistered IDs.
    pub const fn from_cose_alg_id(id: i64) -> Result<Self, CryptoError> {
        match id {
            -48 => Ok(Self::MlDsa44),
            -49 => Ok(Self::MlDsa65),
            -50 => Ok(Self::MlDsa87),
            -51 => Ok(Self::SlhDsaSha2_128s),
            -52 => Ok(Self::SlhDsaSha2_128f),
            -53 => Ok(Self::SlhDsaSha2_192s),
            -54 => Ok(Self::SlhDsaSha2_192f),
            -55 => Ok(Self::SlhDsaSha2_256s),
            -56 => Ok(Self::SlhDsaSha2_256f),
            -57 => Ok(Self::SlhDsaShake128s),
            -58 => Ok(Self::SlhDsaShake128f),
            -59 => Ok(Self::SlhDsaShake192s),
            -60 => Ok(Self::SlhDsaShake192f),
            -61 => Ok(Self::SlhDsaShake256s),
            -62 => Ok(Self::SlhDsaShake256f),
            -65065 => Ok(Self::Qecp65),
            -65087 => Ok(Self::Qecp87),
            -65100 => Ok(Self::CoseHpkeXWing),
            -65101 => Ok(Self::CoseHpkeMlKem768),
            -65102 => Ok(Self::CoseHpkeMlKem1024),
            _ => Err(CryptoError::Unsupported),
        }
    }

    fn slh_variant(self) -> Option<SlhDsaVariant> {
        match self {
            Self::SlhDsaSha2_128s => Some(SlhDsaVariant::Sha2_128s),
            Self::SlhDsaSha2_128f => Some(SlhDsaVariant::Sha2_128f),
            Self::SlhDsaSha2_192s => Some(SlhDsaVariant::Sha2_192s),
            Self::SlhDsaSha2_192f => Some(SlhDsaVariant::Sha2_192f),
            Self::SlhDsaSha2_256s => Some(SlhDsaVariant::Sha2_256s),
            Self::SlhDsaSha2_256f => Some(SlhDsaVariant::Sha2_256f),
            Self::SlhDsaShake128s => Some(SlhDsaVariant::Shake128s),
            Self::SlhDsaShake128f => Some(SlhDsaVariant::Shake128f),
            Self::SlhDsaShake192s => Some(SlhDsaVariant::Shake192s),
            Self::SlhDsaShake192f => Some(SlhDsaVariant::Shake192f),
            Self::SlhDsaShake256s => Some(SlhDsaVariant::Shake256s),
            Self::SlhDsaShake256f => Some(SlhDsaVariant::Shake256f),
            _ => None,
        }
    }

    pub(super) fn hpke_kem(self) -> Result<HpkeKem, CryptoError> {
        match self {
            Self::CoseHpkeXWing => Ok(HpkeKem::XWing),
            Self::CoseHpkeMlKem768 => Ok(HpkeKem::MlKem768),
            Self::CoseHpkeMlKem1024 => Ok(HpkeKem::MlKem1024),
            _ => Err(CryptoError::Unsupported),
        }
    }
}

/// Zeroizing PQ COSE signing key container with redacted `Debug`.
pub enum PqCoseSigningKey {
    MlDsa(Box<MlDsaSecretKey>),
    SlhDsa(Box<SlhDsaSecretKey>),
    Qecp65 {
        mldsa65_sk: Box<[u8; ML_DSA_65_SK_LEN]>,
        ed25519_seed: [u8; 32],
    },
    Qecp87(Box<QecpSecretKey87>),
}

impl Zeroize for PqCoseSigningKey {
    fn zeroize(&mut self) {
        match self {
            Self::MlDsa(sk) => sk.zeroize(),
            Self::SlhDsa(sk) => sk.zeroize(),
            Self::Qecp65 {
                mldsa65_sk,
                ed25519_seed,
            } => {
                mldsa65_sk.zeroize();
                ed25519_seed.zeroize();
            }
            Self::Qecp87(sk) => {
                sk.mldsa87_sk.zeroize();
                sk.ed25519_seed.zeroize();
            }
        }
    }
}

impl ZeroizeOnDrop for PqCoseSigningKey {}

impl Drop for PqCoseSigningKey {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl fmt::Debug for PqCoseSigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PqCoseSigningKey([REDACTED])")
    }
}

/// Public verifying key container for PQ COSE_Sign1 envelopes.
#[derive(Clone, Debug)]
pub enum PqCoseVerifyingKey {
    MlDsa(Box<MlDsaPublicKey>),
    SlhDsa(Box<SlhDsaPublicKey>),
    Qecp65 {
        mldsa65_pk: Box<[u8; ML_DSA_65_PK_LEN]>,
        ed25519_pk: [u8; ED25519_PK_LEN],
    },
    Qecp87(Box<QecpPublicKey87>),
}

/// Verified PQ `COSE_Sign1` payload and algorithm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedPqCoseSign1 {
    pub alg: PqCoseAlg,
    pub payload: Vec<u8>,
}

/// Post-Quantum `COSE_Sign1` (RFC 9052 Tag 18) entry point.
pub struct PqCoseSign1;

impl PqCoseSign1 {
    /// Derives a deterministic signing/verifying keypair for `alg` from a 32-byte seed.
    pub fn keygen_from_seed(
        alg: PqCoseAlg,
        seed: &[u8; 32],
    ) -> Result<(PqCoseSigningKey, PqCoseVerifyingKey), CryptoError> {
        match alg {
            PqCoseAlg::MlDsa44 => {
                let (sk, pk) = mldsa::keygen_from_seed_variant(MlDsaVariant::MlDsa44, seed)?;
                Ok((
                    PqCoseSigningKey::MlDsa(Box::new(sk)),
                    PqCoseVerifyingKey::MlDsa(Box::new(pk)),
                ))
            }
            PqCoseAlg::MlDsa65 => {
                let (sk, pk) = mldsa::keygen_from_seed_variant(MlDsaVariant::MlDsa65, seed)?;
                Ok((
                    PqCoseSigningKey::MlDsa(Box::new(sk)),
                    PqCoseVerifyingKey::MlDsa(Box::new(pk)),
                ))
            }
            PqCoseAlg::MlDsa87 => {
                let (sk, pk) = mldsa::keygen_from_seed_variant(MlDsaVariant::MlDsa87, seed)?;
                Ok((
                    PqCoseSigningKey::MlDsa(Box::new(sk)),
                    PqCoseVerifyingKey::MlDsa(Box::new(pk)),
                ))
            }
            PqCoseAlg::Qecp65 => {
                let mut expanded = Zeroizing::new([0u8; 64]);
                shake256_xof(&[b"qualia:cose:qecp65:keygen", seed], &mut expanded[..]);
                let mut ml_seed = Zeroizing::new([0u8; 32]);
                let mut ed_seed = Zeroizing::new([0u8; 32]);
                ml_seed.copy_from_slice(&expanded[0..32]);
                ed_seed.copy_from_slice(&expanded[32..64]);
                let (sk_enum, pk_enum) =
                    mldsa::keygen_from_seed_variant(MlDsaVariant::MlDsa65, &ml_seed)?;
                let mut mldsa65_sk = Box::new([0u8; ML_DSA_65_SK_LEN]);
                mldsa65_sk.copy_from_slice(sk_enum.as_bytes());
                let mut mldsa65_pk = Box::new([0u8; ML_DSA_65_PK_LEN]);
                mldsa65_pk.copy_from_slice(pk_enum.as_bytes());
                let ed25519_pk = ed25519_public_from_seed(&ed_seed);
                Ok((
                    PqCoseSigningKey::Qecp65 {
                        mldsa65_sk,
                        ed25519_seed: *ed_seed,
                    },
                    PqCoseVerifyingKey::Qecp65 {
                        mldsa65_pk,
                        ed25519_pk,
                    },
                ))
            }
            PqCoseAlg::Qecp87 => {
                let (sk, pk) = QecpSecretKey87::derive_from_master_seed(seed, b"qualia:cose:qecp87");
                Ok((
                    PqCoseSigningKey::Qecp87(Box::new(sk)),
                    PqCoseVerifyingKey::Qecp87(Box::new(pk)),
                ))
            }
            other => {
                if let Some(variant) = other.slh_variant() {
                    let (sk, pk) = slh_dsa::keygen_from_master_seed(variant, seed)?;
                    Ok((
                        PqCoseSigningKey::SlhDsa(Box::new(sk)),
                        PqCoseVerifyingKey::SlhDsa(Box::new(pk)),
                    ))
                } else {
                    Err(CryptoError::Unsupported)
                }
            }
        }
    }

    /// Signs `payload` with `external_aad` under `alg`, emitting a tagged RFC 9052 `COSE_Sign1`.
    pub fn sign(
        alg: PqCoseAlg,
        sk: &PqCoseSigningKey,
        payload: &[u8],
        external_aad: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let protected = encode_protected_alg(alg);
        let to_be_signed = encode_sig_structure(&protected, external_aad, payload);
        let sig_bytes: Vec<u8> = match (alg, sk) {
            (PqCoseAlg::MlDsa44 | PqCoseAlg::MlDsa65 | PqCoseAlg::MlDsa87, PqCoseSigningKey::MlDsa(k)) => {
                let expected = match alg {
                    PqCoseAlg::MlDsa44 => MlDsaVariant::MlDsa44,
                    PqCoseAlg::MlDsa65 => MlDsaVariant::MlDsa65,
                    _ => MlDsaVariant::MlDsa87,
                };
                if k.variant() != expected {
                    return Err(CryptoError::Unauthorized);
                }
                mldsa::sign_deterministic(k, &to_be_signed, b"cose-sign1")?.as_bytes().to_vec()
            }
            (PqCoseAlg::Qecp65, PqCoseSigningKey::Qecp65 { mldsa65_sk, ed25519_seed }) => {
                let mut dual = DualProof {
                    mldsa_sig: [0u8; ML_DSA_65_SIG_LEN],
                    ed25519_sig: [0u8; ED25519_SIG_LEN],
                };
                sign_dual(mldsa65_sk, ed25519_seed, &to_be_signed, b"cose-qecp65", &mut dual)?;
                let mut out = Vec::with_capacity(ML_DSA_65_SIG_LEN + ED25519_SIG_LEN);
                out.extend_from_slice(&dual.mldsa_sig);
                out.extend_from_slice(&dual.ed25519_sig);
                out
            }
            (PqCoseAlg::Qecp87, PqCoseSigningKey::Qecp87(k)) => {
                let mut proof = QecpProof87::zeroed();
                sign_qecp87_deterministic(k, &to_be_signed, b"cose-qecp87", &mut proof)?;
                let mut wire = [0u8; QECP_PROOF87_WIRE_LEN];
                proof.encode_into(&mut wire);
                wire.to_vec()
            }
            (other, PqCoseSigningKey::SlhDsa(k)) => {
                let expected = other.slh_variant().ok_or(CryptoError::Unsupported)?;
                if k.variant() != expected {
                    return Err(CryptoError::Unauthorized);
                }
                slh_dsa::sign_deterministic(expected, k, &to_be_signed, b"cose-slh")?.as_bytes().to_vec()
            }
            _ => return Err(CryptoError::Unauthorized),
        };

        let mut env = Vec::with_capacity(16 + protected.len() + payload.len() + sig_bytes.len());
        cbor_put_head(&mut env, 6, COSE_SIGN1_TAG as u64);
        cbor_put_head(&mut env, 4, 4);
        cbor_put_bytes(&mut env, &protected);
        cbor_put_head(&mut env, 5, 0); // empty unprotected map
        cbor_put_bytes(&mut env, payload);
        cbor_put_bytes(&mut env, &sig_bytes);
        Ok(env)
    }

    /// Parses and verifies a tagged `COSE_Sign1` envelope fail-closed.
    pub fn verify(
        envelope: &[u8],
        pk: &PqCoseVerifyingKey,
        external_aad: &[u8],
    ) -> Result<VerifiedPqCoseSign1, CryptoError> {
        let mut r = StrictReader::new(envelope);
        r.expect_tag(COSE_SIGN1_TAG as u64)?;
        r.expect_array(4)?;
        let protected = r.read_bytes()?;
        r.expect_map(0)?;
        let payload = r.read_bytes()?;
        let sig_bytes = r.read_bytes()?;
        r.finish()?;

        let alg = decode_protected_alg(protected)?;
        let to_be_signed = encode_sig_structure(protected, external_aad, payload);

        match (alg, pk) {
            (PqCoseAlg::MlDsa44 | PqCoseAlg::MlDsa65 | PqCoseAlg::MlDsa87, PqCoseVerifyingKey::MlDsa(k)) => {
                let expected = match alg {
                    PqCoseAlg::MlDsa44 => MlDsaVariant::MlDsa44,
                    PqCoseAlg::MlDsa65 => MlDsaVariant::MlDsa65,
                    _ => MlDsaVariant::MlDsa87,
                };
                if k.variant() != expected {
                    return Err(CryptoError::Unauthorized);
                }
                let sig = MlDsaSignature::try_from_slice(expected, sig_bytes)?;
                mldsa::verify_with_context(k, &to_be_signed, b"cose-sign1", &sig)?;
            }
            (PqCoseAlg::Qecp65, PqCoseVerifyingKey::Qecp65 { mldsa65_pk, ed25519_pk }) => {
                if sig_bytes.len() != ML_DSA_65_SIG_LEN + ED25519_SIG_LEN {
                    return Err(CryptoError::Malformed);
                }
                let mut mldsa_sig = [0u8; ML_DSA_65_SIG_LEN];
                mldsa_sig.copy_from_slice(&sig_bytes[..ML_DSA_65_SIG_LEN]);
                let mut ed25519_sig = [0u8; ED25519_SIG_LEN];
                ed25519_sig.copy_from_slice(&sig_bytes[ML_DSA_65_SIG_LEN..]);
                let dual = DualProof {
                    mldsa_sig,
                    ed25519_sig,
                };
                verify_dual(mldsa65_pk, ed25519_pk, &to_be_signed, b"cose-qecp65", &dual)?;
            }
            (PqCoseAlg::Qecp87, PqCoseVerifyingKey::Qecp87(k)) => {
                let proof = QecpProof87::decode_slice(sig_bytes)?;
                verify_qecp87(k, &to_be_signed, b"cose-qecp87", &proof)?;
            }
            (other, PqCoseVerifyingKey::SlhDsa(k)) => {
                let expected = other.slh_variant().ok_or(CryptoError::Unsupported)?;
                if k.variant() != expected {
                    return Err(CryptoError::Unauthorized);
                }
                let sig = SlhDsaSignature::try_from_slice(expected, sig_bytes)?;
                slh_dsa::verify(expected, k, &to_be_signed, b"cose-slh", &sig)?;
            }
            _ => return Err(CryptoError::Unauthorized),
        }

        Ok(VerifiedPqCoseSign1 {
            alg,
            payload: payload.to_vec(),
        })
    }
}
