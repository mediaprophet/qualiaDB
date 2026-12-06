//! CNSA 2.0 Hybrid KEM (`ML-KEM-1024 + X25519`).
//!
//! Domain-separated from X-Wing with SHA3-256 combiner over
//! `(ss_mlkem1024 || ss_x25519 || ct_x25519 || pk_x25519 || label)` and
//! fail-closed rejection of low-order / all-zero X25519 points and secrets.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use sha3::{Digest, Sha3_256};
use subtle::{Choice, ConstantTimeEq};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use super::x25519_guard::{reject_all_zero_secret, reject_weak_x25519_point};
use crate::crypto::network::digest::shake256_xof;
use crate::crypto::network::entropy::fill_os;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::kem::{
    self, MlKem1024Secret, MlKemCiphertext, MlKemPublicKey, MlKemVariant,
};
use crate::crypto::network::types::{
    ML_KEM_1024_CT_LEN, ML_KEM_1024_PK_LEN, ML_KEM_SS_LEN, X25519_LEN,
};
use crate::crypto::network::x25519::X25519Secret;

/// Domain-separated label for CNSA 2.0 `ML-KEM-1024 + X25519` combiner.
pub const CNSA2_HYBRID_LABEL: &[u8] = b"QUALIA-CNSA2-MLKEM1024-X25519-V1";
const CNSA2_KEYGEN_DOMAIN: &[u8] = b"qualia:cnsa2-hybrid-kem-v1:keygen";
const CNSA2_ESEED_DOMAIN: &[u8] = b"qualia:cnsa2-hybrid-kem-v1:eseed";

/// CNSA 2.0 hybrid public key wire length: `ML-KEM-1024 PK (1568) || X25519 PK (32) = 1600`.
pub const CNSA2_PK_LEN: usize = ML_KEM_1024_PK_LEN + X25519_LEN;

/// CNSA 2.0 hybrid ciphertext wire length: `ML-KEM-1024 CT (1568) || X25519 CT (32) = 1600`.
pub const CNSA2_CT_LEN: usize = ML_KEM_1024_CT_LEN + X25519_LEN;

/// CNSA 2.0 hybrid shared secret length (32 bytes).
pub const CNSA2_SS_LEN: usize = 32;

/// CNSA 2.0 hybrid KEM public key (`ML-KEM-1024 || X25519`, 1,600 bytes).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cnsa2PublicKey {
    bytes: [u8; CNSA2_PK_LEN],
}

impl Cnsa2PublicKey {
    /// Parses and validates a CNSA 2.0 hybrid public key.
    pub fn from_bytes(src: &[u8]) -> Result<Self, CryptoError> {
        if src.len() < CNSA2_PK_LEN {
            return Err(CryptoError::Truncated);
        }
        if src.len() != CNSA2_PK_LEN {
            return Err(CryptoError::Malformed);
        }
        let _ = MlKemPublicKey::from_slice(MlKemVariant::MlKem1024, &src[..ML_KEM_1024_PK_LEN])?;
        let mut pk_x = [0u8; X25519_LEN];
        pk_x.copy_from_slice(&src[ML_KEM_1024_PK_LEN..]);
        reject_weak_x25519_point(&pk_x)?;

        let mut bytes = [0u8; CNSA2_PK_LEN];
        bytes.copy_from_slice(src);
        Ok(Self { bytes })
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8; CNSA2_PK_LEN] {
        &self.bytes
    }

    #[inline]
    pub fn to_bytes(&self) -> [u8; CNSA2_PK_LEN] {
        self.bytes
    }

    #[inline]
    pub fn ml_kem_pk(&self) -> &[u8] {
        &self.bytes[..ML_KEM_1024_PK_LEN]
    }

    #[inline]
    pub fn x25519_pk(&self) -> [u8; X25519_LEN] {
        let mut out = [0u8; X25519_LEN];
        out.copy_from_slice(&self.bytes[ML_KEM_1024_PK_LEN..]);
        out
    }
}

/// CNSA 2.0 hybrid KEM ciphertext (`ML-KEM-1024 CT || X25519 CT`, 1,600 bytes).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cnsa2Ciphertext {
    bytes: [u8; CNSA2_CT_LEN],
}

impl Cnsa2Ciphertext {
    /// Parses and validates a CNSA 2.0 hybrid ciphertext.
    pub fn from_bytes(src: &[u8]) -> Result<Self, CryptoError> {
        if src.len() < CNSA2_CT_LEN {
            return Err(CryptoError::Truncated);
        }
        if src.len() != CNSA2_CT_LEN {
            return Err(CryptoError::Malformed);
        }
        let mut ct_x = [0u8; X25519_LEN];
        ct_x.copy_from_slice(&src[ML_KEM_1024_CT_LEN..]);
        reject_weak_x25519_point(&ct_x)?;

        let mut bytes = [0u8; CNSA2_CT_LEN];
        bytes.copy_from_slice(src);
        Ok(Self { bytes })
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8; CNSA2_CT_LEN] {
        &self.bytes
    }

    #[inline]
    pub fn to_bytes(&self) -> [u8; CNSA2_CT_LEN] {
        self.bytes
    }
}

/// Zeroizing 32-byte CNSA 2.0 hybrid shared secret with constant-time equality.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct Cnsa2SharedSecret {
    bytes: [u8; CNSA2_SS_LEN],
}

impl Cnsa2SharedSecret {
    pub fn from_nonzero_bytes(bytes: &[u8; CNSA2_SS_LEN]) -> Result<Self, CryptoError> {
        reject_all_zero_secret(bytes)?;
        Ok(Self { bytes: *bytes })
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8; CNSA2_SS_LEN] {
        &self.bytes
    }
}

impl fmt::Debug for Cnsa2SharedSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Cnsa2SharedSecret([REDACTED])")
    }
}

impl ConstantTimeEq for Cnsa2SharedSecret {
    fn ct_eq(&self, other: &Self) -> Choice {
        self.bytes.ct_eq(&other.bytes)
    }
}

impl PartialEq for Cnsa2SharedSecret {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.ct_eq(other))
    }
}

impl Eq for Cnsa2SharedSecret {}

/// CNSA 2.0 hybrid KEM decapsulation key (zeroized on drop, redacted `Debug`).
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct Cnsa2SecretKey {
    seed: [u8; 32],
    ml_kem_sk: MlKem1024Secret,
    x25519_sk: [u8; X25519_LEN],
    pk_bytes: [u8; CNSA2_PK_LEN],
}

impl fmt::Debug for Cnsa2SecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Cnsa2SecretKey([REDACTED])")
    }
}

impl ConstantTimeEq for Cnsa2SecretKey {
    fn ct_eq(&self, other: &Self) -> Choice {
        self.seed.ct_eq(&other.seed)
            & self.ml_kem_sk.ct_eq(&other.ml_kem_sk)
            & self.x25519_sk.ct_eq(&other.x25519_sk)
    }
}

impl PartialEq for Cnsa2SecretKey {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.ct_eq(other))
    }
}

impl Eq for Cnsa2SecretKey {}

impl Cnsa2SecretKey {
    #[inline]
    pub fn seed_bytes(&self) -> &[u8; 32] {
        &self.seed
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.seed
    }

    #[inline]
    pub fn public_key(&self) -> Cnsa2PublicKey {
        Cnsa2PublicKey {
            bytes: self.pk_bytes,
        }
    }

    pub fn decapsulate(&self, ct: &Cnsa2Ciphertext) -> Result<Cnsa2SharedSecret, CryptoError> {
        cnsa2_decapsulate(self, ct)
    }
}

/// Namespace entry point for CNSA 2.0 `ML-KEM-1024 + X25519` hybrid KEM operations.
pub struct Cnsa2HybridKem;

impl Cnsa2HybridKem {
    /// Generates a fresh CNSA 2.0 hybrid keypair from OS CSPRNG.
    pub fn generate() -> Result<(Cnsa2SecretKey, Cnsa2PublicKey), CryptoError> {
        let mut seed = Zeroizing::new([0u8; 32]);
        fill_os(&mut seed[..])?;
        Self::from_seed(&seed)
    }

    /// Deterministically derives a CNSA 2.0 hybrid keypair from a 32-byte seed.
    pub fn from_seed(seed: &[u8; 32]) -> Result<(Cnsa2SecretKey, Cnsa2PublicKey), CryptoError> {
        let mut expanded = Zeroizing::new([0u8; 96]);
        shake256_xof(&[CNSA2_KEYGEN_DOMAIN, seed], &mut expanded[..]);

        let mut d = Zeroizing::new([0u8; 32]);
        let mut z = Zeroizing::new([0u8; 32]);
        let mut sk_x = Zeroizing::new([0u8; 32]);
        d.copy_from_slice(&expanded[0..32]);
        z.copy_from_slice(&expanded[32..64]);
        sk_x.copy_from_slice(&expanded[64..96]);

        let (ml_kem_sk, pk_m) = MlKem1024Secret::from_seed(&d, &z);
        let pk_x = X25519Secret::from_bytes(*sk_x).public();
        reject_weak_x25519_point(&pk_x)?;

        let mut pk_bytes = [0u8; CNSA2_PK_LEN];
        pk_bytes[..ML_KEM_1024_PK_LEN].copy_from_slice(&pk_m);
        pk_bytes[ML_KEM_1024_PK_LEN..].copy_from_slice(&pk_x);

        let pk = Cnsa2PublicKey { bytes: pk_bytes };
        let sk = Cnsa2SecretKey {
            seed: *seed,
            ml_kem_sk,
            x25519_sk: *sk_x,
            pk_bytes,
        };
        Ok((sk, pk))
    }

    /// Alias for [`Self::from_seed`].
    #[inline]
    pub fn keygen_from_seed(
        seed: &[u8; 32],
    ) -> Result<(Cnsa2SecretKey, Cnsa2PublicKey), CryptoError> {
        Self::from_seed(seed)
    }

    /// Randomized encapsulation against a CNSA 2.0 hybrid public key.
    #[inline]
    pub fn encapsulate(
        pk: &Cnsa2PublicKey,
    ) -> Result<(Cnsa2Ciphertext, Cnsa2SharedSecret), CryptoError> {
        cnsa2_encapsulate(pk)
    }

    /// Deterministic encapsulation from a 32-byte or 64-byte seed.
    pub fn encapsulate_deterministic(
        pk: &Cnsa2PublicKey,
        seed: &[u8],
    ) -> Result<(Cnsa2Ciphertext, Cnsa2SharedSecret), CryptoError> {
        if seed.len() == 64 {
            let mut eseed = Zeroizing::new([0u8; 64]);
            eseed.copy_from_slice(seed);
            cnsa2_encapsulate_deterministic(pk, &eseed)
        } else if seed.len() == 32 {
            let mut eseed = Zeroizing::new([0u8; 64]);
            shake256_xof(&[CNSA2_ESEED_DOMAIN, seed], &mut eseed[..]);
            cnsa2_encapsulate_deterministic(pk, &eseed)
        } else {
            Err(CryptoError::Malformed)
        }
    }

    /// Decapsulates a CNSA 2.0 hybrid ciphertext.
    #[inline]
    pub fn decapsulate(
        sk: &Cnsa2SecretKey,
        ct: &Cnsa2Ciphertext,
    ) -> Result<Cnsa2SharedSecret, CryptoError> {
        cnsa2_decapsulate(sk, ct)
    }
}

fn cnsa2_combiner(
    ss_m: &[u8; ML_KEM_SS_LEN],
    ss_x: &[u8; X25519_LEN],
    ct_x: &[u8; X25519_LEN],
    pk_x: &[u8; X25519_LEN],
) -> Result<Cnsa2SharedSecret, CryptoError> {
    reject_all_zero_secret(ss_x)?;
    let mut hasher = Sha3_256::new();
    hasher.update(ss_m);
    hasher.update(ss_x);
    hasher.update(ct_x);
    hasher.update(pk_x);
    hasher.update(CNSA2_HYBRID_LABEL);
    let mut out = Zeroizing::new([0u8; CNSA2_SS_LEN]);
    out.copy_from_slice(&hasher.finalize());
    Cnsa2SharedSecret::from_nonzero_bytes(&out)
}

/// Randomized CNSA 2.0 hybrid KEM encapsulation.
pub fn cnsa2_encapsulate(
    pk: &Cnsa2PublicKey,
) -> Result<(Cnsa2Ciphertext, Cnsa2SharedSecret), CryptoError> {
    let mut eseed = Zeroizing::new([0u8; 64]);
    fill_os(&mut eseed[..])?;
    cnsa2_encapsulate_deterministic(pk, &eseed)
}

/// Deterministic CNSA 2.0 hybrid KEM encapsulation (`eseed = m || ek_X`).
pub fn cnsa2_encapsulate_deterministic(
    pk: &Cnsa2PublicKey,
    eseed: &[u8; 64],
) -> Result<(Cnsa2Ciphertext, Cnsa2SharedSecret), CryptoError> {
    let pk_x = pk.x25519_pk();
    reject_weak_x25519_point(&pk_x)?;

    let ml_pk = MlKemPublicKey::from_slice(MlKemVariant::MlKem1024, pk.ml_kem_pk())?;
    let mut m = Zeroizing::new([0u8; 32]);
    let mut ek_x = Zeroizing::new([0u8; 32]);
    m.copy_from_slice(&eseed[0..32]);
    ek_x.copy_from_slice(&eseed[32..64]);

    let (ss_m, ct_m_enum) = kem::encapsulate_deterministic(MlKemVariant::MlKem1024, &ml_pk, &m)?;
    let ct_m = match ct_m_enum {
        MlKemCiphertext::MlKem1024(c) => c,
        _ => return Err(CryptoError::Malformed),
    };

    let x_sec = X25519Secret::from_bytes(*ek_x);
    let ct_x = x_sec.public();
    reject_weak_x25519_point(&ct_x)?;
    let ss_x = Zeroizing::new(x_sec.diffie_hellman(&pk_x)?);

    let ss = cnsa2_combiner(ss_m.as_bytes(), &ss_x, &ct_x, &pk_x)?;

    let mut ct_bytes = [0u8; CNSA2_CT_LEN];
    ct_bytes[..ML_KEM_1024_CT_LEN].copy_from_slice(&ct_m);
    ct_bytes[ML_KEM_1024_CT_LEN..].copy_from_slice(&ct_x);

    Ok((Cnsa2Ciphertext { bytes: ct_bytes }, ss))
}

/// CNSA 2.0 hybrid KEM decapsulation.
pub fn cnsa2_decapsulate(
    sk: &Cnsa2SecretKey,
    ct: &Cnsa2Ciphertext,
) -> Result<Cnsa2SharedSecret, CryptoError> {
    let mut ct_m = [0u8; ML_KEM_1024_CT_LEN];
    ct_m.copy_from_slice(&ct.bytes[..ML_KEM_1024_CT_LEN]);
    let mut ct_x = [0u8; X25519_LEN];
    ct_x.copy_from_slice(&ct.bytes[ML_KEM_1024_CT_LEN..]);
    reject_weak_x25519_point(&ct_x)?;

    let mut pk_x = [0u8; X25519_LEN];
    pk_x.copy_from_slice(&sk.pk_bytes[ML_KEM_1024_PK_LEN..]);
    reject_weak_x25519_point(&pk_x)?;

    let ss_m = Zeroizing::new(sk.ml_kem_sk.decapsulate(&ct_m)?);
    let x_sec = X25519Secret::from_bytes(sk.x25519_sk);
    let ss_x = Zeroizing::new(x_sec.diffie_hellman(&ct_x)?);

    cnsa2_combiner(&ss_m, &ss_x, &ct_x, &pk_x)
}
