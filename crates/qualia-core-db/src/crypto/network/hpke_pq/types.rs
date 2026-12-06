//! RFC 9180 HPKE cipher-suite identifiers, modes, and key containers for PQ/Hybrid KEMs.
//!
//! Supported KEMs:
//! - `X-Wing` (`ML-KEM-768 + X25519`, KEM ID `0x647a`)
//! - `ML-KEM-768` (KEM ID `0x0041`)
//! - `ML-KEM-1024` (KEM ID `0x0042`)
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::crypto::network::digest::shake256_xof;
use crate::crypto::network::entropy::fill_os;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::hybrid_kem::{
    reject_weak_x25519_point, XWingPublicKey, XWingSecretKey, XWING_CT_LEN, XWING_PK_LEN,
};
use crate::crypto::network::kem::{
    MlKem1024Secret, MlKem768Secret, MlKemPublicKey, MlKemVariant,
};
use crate::crypto::network::types::{
    ML_KEM_1024_CT_LEN, ML_KEM_1024_PK_LEN, ML_KEM_1024_SK_LEN, ML_KEM_768_CT_LEN,
    ML_KEM_768_PK_LEN, ML_KEM_768_SK_LEN, X25519_LEN,
};
use crate::crypto::network::x25519::X25519Secret;

/// RFC 9180 HPKE operational modes supported by QualiaDB.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HpkeMode {
    /// RFC 9180 Base mode (`0x00`): unauthenticated sender.
    Base = 0x00,
    /// RFC 9180 Auth mode (`0x02`): sender-authenticated encryption.
    Auth = 0x02,
}

/// Post-quantum / hybrid HPKE KEM identifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HpkeKem {
    /// IETF X-Wing (`ML-KEM-768 + X25519`), IANA KEM ID `0x647a`.
    XWing,
    /// NIST FIPS 203 `ML-KEM-768`, IANA KEM ID `0x0041`.
    MlKem768,
    /// NIST FIPS 203 `ML-KEM-1024` (CNSA 2.0), IANA KEM ID `0x0042`.
    MlKem1024,
}

impl HpkeKem {
    /// Two-byte big-endian IANA HPKE KEM identifier.
    #[inline]
    pub const fn kem_id(self) -> u16 {
        match self {
            Self::XWing => 0x647a,
            Self::MlKem768 => 0x0041,
            Self::MlKem1024 => 0x0042,
        }
    }

    /// Parses a KEM variant from its IANA HPKE KEM ID.
    #[inline]
    pub const fn from_kem_id(id: u16) -> Result<Self, CryptoError> {
        match id {
            0x647a => Ok(Self::XWing),
            0x0041 => Ok(Self::MlKem768),
            0x0042 => Ok(Self::MlKem1024),
            _ => Err(CryptoError::Unsupported),
        }
    }

    /// Encapsulated key (`enc`) byte length.
    #[inline]
    pub const fn n_enc(self) -> usize {
        match self {
            Self::XWing => XWING_CT_LEN,
            Self::MlKem768 => ML_KEM_768_CT_LEN,
            Self::MlKem1024 => ML_KEM_1024_CT_LEN,
        }
    }

    /// Public key byte length.
    #[inline]
    pub const fn n_pk(self) -> usize {
        match self {
            Self::XWing => XWING_PK_LEN,
            Self::MlKem768 => ML_KEM_768_PK_LEN,
            Self::MlKem1024 => ML_KEM_1024_PK_LEN,
        }
    }

    /// Generates a fresh keypair from OS entropy.
    pub fn generate_keypair(self) -> Result<(HpkeSecretKey, HpkePublicKey), CryptoError> {
        let mut seed = Zeroizing::new([0u8; 32]);
        fill_os(&mut seed[..])?;
        self.derive_keypair_from_seed(&seed)
    }

    /// Deterministically derives an HPKE keypair from a 32-byte seed.
    pub fn derive_keypair_from_seed(
        self,
        seed: &[u8; 32],
    ) -> Result<(HpkeSecretKey, HpkePublicKey), CryptoError> {
        match self {
            Self::XWing => {
                let (sk, pk) = XWingSecretKey::from_seed(seed)?;
                let mut expanded = Zeroizing::new([0u8; 96]);
                shake256_xof(&[seed], &mut expanded[..]);
                let mut auth_sk = [0u8; X25519_LEN];
                auth_sk.copy_from_slice(&expanded[64..96]);
                let auth_pk = pk.x25519_pk();
                Ok((
                    HpkeSecretKey {
                        inner: HpkeSecretInner::XWing(Box::new(sk)),
                        auth_dh_sk: Some(auth_sk),
                        pk_bytes: pk.as_bytes().to_vec(),
                    },
                    HpkePublicKey {
                        kem: self,
                        pk_bytes: pk.as_bytes().to_vec(),
                        auth_dh_pk: Some(auth_pk),
                    },
                ))
            }
            Self::MlKem768 => {
                let mut expanded = Zeroizing::new([0u8; 96]);
                shake256_xof(&[b"qualia:hpke-pq:mlkem768:keygen-v1", seed], &mut expanded[..]);
                let mut d = Zeroizing::new([0u8; 32]);
                let mut z = Zeroizing::new([0u8; 32]);
                let mut auth_sk = [0u8; X25519_LEN];
                d.copy_from_slice(&expanded[0..32]);
                z.copy_from_slice(&expanded[32..64]);
                auth_sk.copy_from_slice(&expanded[64..96]);
                let (sk, pk) = MlKem768Secret::from_seed(&d, &z);
                let auth_pk = X25519Secret::from_bytes(auth_sk).public();
                reject_weak_x25519_point(&auth_pk)?;
                Ok((
                    HpkeSecretKey {
                        inner: HpkeSecretInner::MlKem768(Box::new(sk)),
                        auth_dh_sk: Some(auth_sk),
                        pk_bytes: pk.to_vec(),
                    },
                    HpkePublicKey {
                        kem: self,
                        pk_bytes: pk.to_vec(),
                        auth_dh_pk: Some(auth_pk),
                    },
                ))
            }
            Self::MlKem1024 => {
                let mut expanded = Zeroizing::new([0u8; 96]);
                shake256_xof(&[b"qualia:hpke-pq:mlkem1024:keygen-v1", seed], &mut expanded[..]);
                let mut d = Zeroizing::new([0u8; 32]);
                let mut z = Zeroizing::new([0u8; 32]);
                let mut auth_sk = [0u8; X25519_LEN];
                d.copy_from_slice(&expanded[0..32]);
                z.copy_from_slice(&expanded[32..64]);
                auth_sk.copy_from_slice(&expanded[64..96]);
                let (sk, pk) = MlKem1024Secret::from_seed(&d, &z);
                let auth_pk = X25519Secret::from_bytes(auth_sk).public();
                reject_weak_x25519_point(&auth_pk)?;
                Ok((
                    HpkeSecretKey {
                        inner: HpkeSecretInner::MlKem1024(Box::new(sk)),
                        auth_dh_sk: Some(auth_sk),
                        pk_bytes: pk.to_vec(),
                    },
                    HpkePublicKey {
                        kem: self,
                        pk_bytes: pk.to_vec(),
                        auth_dh_pk: Some(auth_pk),
                    },
                ))
            }
        }
    }

    /// Parses a public key from raw KEM wire bytes (validates FIPS 203 modulus / X25519 point).
    pub fn public_from_bytes(self, bytes: &[u8]) -> Result<HpkePublicKey, CryptoError> {
        match self {
            Self::XWing => {
                let pk = XWingPublicKey::from_bytes(bytes)?;
                Ok(HpkePublicKey {
                    kem: self,
                    pk_bytes: pk.as_bytes().to_vec(),
                    auth_dh_pk: Some(pk.x25519_pk()),
                })
            }
            Self::MlKem768 => {
                let pk = MlKemPublicKey::from_slice(MlKemVariant::MlKem768, bytes)?;
                Ok(HpkePublicKey {
                    kem: self,
                    pk_bytes: pk.as_bytes().to_vec(),
                    auth_dh_pk: None,
                })
            }
            Self::MlKem1024 => {
                let pk = MlKemPublicKey::from_slice(MlKemVariant::MlKem1024, bytes)?;
                Ok(HpkePublicKey {
                    kem: self,
                    pk_bytes: pk.as_bytes().to_vec(),
                    auth_dh_pk: None,
                })
            }
        }
    }

    /// Parses a secret key from a seed (32 B X-Wing, 64 B ML-KEM `d || z`) or full decapsulation key bytes.
    /// Supports Wycheproof `skRm` vectors for ML-KEM-768 and ML-KEM-1024 directly.
    pub fn secret_from_seed_or_bytes(self, bytes: &[u8]) -> Result<HpkeSecretKey, CryptoError> {
        match self {
            Self::XWing => {
                if bytes.len() != 32 {
                    return Err(CryptoError::Malformed);
                }
                let seed: [u8; 32] = bytes.try_into().unwrap();
                let (sk, _) = self.derive_keypair_from_seed(&seed)?;
                Ok(sk)
            }
            Self::MlKem768 => {
                if bytes.len() == 64 {
                    let d: [u8; 32] = bytes[0..32].try_into().unwrap();
                    let z: [u8; 32] = bytes[32..64].try_into().unwrap();
                    let (sk, pk) = MlKem768Secret::from_seed(&d, &z);
                    Ok(HpkeSecretKey {
                        inner: HpkeSecretInner::MlKem768(Box::new(sk)),
                        auth_dh_sk: None,
                        pk_bytes: pk.to_vec(),
                    })
                } else if bytes.len() == ML_KEM_768_SK_LEN {
                    let sk = MlKem768Secret::try_from_slice(bytes)?;
                    let pk = sk.public_key()?;
                    Ok(HpkeSecretKey {
                        inner: HpkeSecretInner::MlKem768(Box::new(sk)),
                        auth_dh_sk: None,
                        pk_bytes: pk.to_vec(),
                    })
                } else {
                    Err(CryptoError::Malformed)
                }
            }
            Self::MlKem1024 => {
                if bytes.len() == 64 {
                    let d: [u8; 32] = bytes[0..32].try_into().unwrap();
                    let z: [u8; 32] = bytes[32..64].try_into().unwrap();
                    let (sk, pk) = MlKem1024Secret::from_seed(&d, &z);
                    Ok(HpkeSecretKey {
                        inner: HpkeSecretInner::MlKem1024(Box::new(sk)),
                        auth_dh_sk: None,
                        pk_bytes: pk.to_vec(),
                    })
                } else if bytes.len() == ML_KEM_1024_SK_LEN {
                    let sk = MlKem1024Secret::try_from_slice(bytes)?;
                    let pk = sk.public_key()?;
                    Ok(HpkeSecretKey {
                        inner: HpkeSecretInner::MlKem1024(Box::new(sk)),
                        auth_dh_sk: None,
                        pk_bytes: pk.to_vec(),
                    })
                } else {
                    Err(CryptoError::Malformed)
                }
            }
        }
    }
}

/// RFC 9180 HPKE KDF identifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HpkeKdf {
    /// HKDF-SHA256 (IANA KDF ID `0x0001`, `Nh = 32`).
    HkdfSha256,
    /// HKDF-SHA384 (IANA KDF ID `0x0002`, `Nh = 48`).
    HkdfSha384,
}

impl HpkeKdf {
    #[inline]
    pub const fn kdf_id(self) -> u16 {
        match self {
            Self::HkdfSha256 => 0x0001,
            Self::HkdfSha384 => 0x0002,
        }
    }

    #[inline]
    pub const fn n_h(self) -> usize {
        match self {
            Self::HkdfSha256 => 32,
            Self::HkdfSha384 => 48,
        }
    }
}

/// RFC 9180 HPKE AEAD identifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HpkeAead {
    /// AES-256-GCM (IANA AEAD ID `0x0002`, `Nk = 32, Nn = 12, Nt = 16`).
    Aes256Gcm,
    /// ChaCha20Poly1305 (IANA AEAD ID `0x0003`, `Nk = 32, Nn = 12, Nt = 16`).
    ChaCha20Poly1305,
}

impl HpkeAead {
    #[inline]
    pub const fn aead_id(self) -> u16 {
        match self {
            Self::Aes256Gcm => 0x0002,
            Self::ChaCha20Poly1305 => 0x0003,
        }
    }

    #[inline]
    pub const fn n_k(self) -> usize {
        32
    }

    #[inline]
    pub const fn n_n(self) -> usize {
        12
    }

    #[inline]
    pub const fn n_t(self) -> usize {
        16
    }
}

/// Public key container for PQ-HPKE (`X-Wing`, `ML-KEM-768`, `ML-KEM-1024`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HpkePublicKey {
    pub(crate) kem: HpkeKem,
    pub(crate) pk_bytes: Vec<u8>,
    pub(crate) auth_dh_pk: Option<[u8; X25519_LEN]>,
}

impl HpkePublicKey {
    #[inline]
    pub fn kem(&self) -> HpkeKem {
        self.kem
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.pk_bytes
    }
}

pub(crate) enum HpkeSecretInner {
    XWing(Box<XWingSecretKey>),
    MlKem768(Box<MlKem768Secret>),
    MlKem1024(Box<MlKem1024Secret>),
}

/// Zeroizing secret key container for PQ-HPKE with redacted `Debug`.
pub struct HpkeSecretKey {
    pub(crate) inner: HpkeSecretInner,
    pub(crate) auth_dh_sk: Option<[u8; X25519_LEN]>,
    pub(crate) pk_bytes: Vec<u8>,
}

impl HpkeSecretKey {
    #[inline]
    pub fn kem(&self) -> HpkeKem {
        match self.inner {
            HpkeSecretInner::XWing(_) => HpkeKem::XWing,
            HpkeSecretInner::MlKem768(_) => HpkeKem::MlKem768,
            HpkeSecretInner::MlKem1024(_) => HpkeKem::MlKem1024,
        }
    }

    /// Reconstructs the corresponding [`HpkePublicKey`].
    pub fn public_key(&self) -> HpkePublicKey {
        let auth_dh_pk = self
            .auth_dh_sk
            .map(|sk| X25519Secret::from_bytes(sk).public());
        HpkePublicKey {
            kem: self.kem(),
            pk_bytes: self.pk_bytes.clone(),
            auth_dh_pk,
        }
    }
}

impl Zeroize for HpkeSecretKey {
    fn zeroize(&mut self) {
        match &mut self.inner {
            HpkeSecretInner::XWing(sk) => sk.zeroize(),
            HpkeSecretInner::MlKem768(sk) => sk.zeroize(),
            HpkeSecretInner::MlKem1024(sk) => sk.zeroize(),
        }
        if let Some(ref mut dh) = self.auth_dh_sk {
            dh.zeroize();
        }
        self.pk_bytes.zeroize();
    }
}

impl ZeroizeOnDrop for HpkeSecretKey {}

impl Drop for HpkeSecretKey {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl fmt::Debug for HpkeSecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HpkeSecretKey")
            .field("kem", &self.kem())
            .field("secret", &"[REDACTED]")
            .finish()
    }
}
