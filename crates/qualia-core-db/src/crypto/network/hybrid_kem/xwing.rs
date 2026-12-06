//! IETF X-Wing (`ML-KEM-768 + X25519`) hybrid post-quantum KEM.
//!
//! Follows `draft-connolly-cfrg-xwing-kem`:
//! - `expand_dk(seed)` via `SHAKE256(seed, 96)` -> `(d, z, sk_X)`
//! - `Combiner(ss_M, ss_X, ct_X, pk_X) = SHA3-256(ss_M || ss_X || ct_X || pk_X || label)`
//! - `label = 0x5c2e2f2f5e5c` (`\.//^\`)
//! - Fail-closed rejection of low-order / all-zero X25519 points and shared secrets.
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
    self, MlKem768Secret, MlKemCiphertext, MlKemPublicKey, MlKemVariant,
};
use crate::crypto::network::types::{
    ML_KEM_768_CT_LEN, ML_KEM_768_PK_LEN, ML_KEM_SS_LEN, X25519_LEN,
};
use crate::crypto::network::x25519::X25519Secret;

/// IETF X-Wing combiner label: `\.//^\` (`0x5c 0x2e 0x2f 0x2f 0x5e 0x5c`).
pub const XWING_LABEL: [u8; 6] = [0x5c, 0x2e, 0x2f, 0x2f, 0x5e, 0x5c];

/// X-Wing public key wire length: `ML-KEM-768 PK (1184) || X25519 PK (32) = 1216`.
pub const XWING_PK_LEN: usize = ML_KEM_768_PK_LEN + X25519_LEN;

/// X-Wing ciphertext wire length: `ML-KEM-768 CT (1088) || X25519 CT (32) = 1120`.
pub const XWING_CT_LEN: usize = ML_KEM_768_CT_LEN + X25519_LEN;

/// X-Wing seed / compact decapsulation key length (32 bytes).
pub const XWING_SEED_LEN: usize = 32;

/// X-Wing shared secret length (32 bytes).
pub const XWING_SS_LEN: usize = 32;

/// X-Wing public key (`pk_M || pk_X`, 1,216 bytes).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct XWingPublicKey {
    bytes: [u8; XWING_PK_LEN],
}

impl XWingPublicKey {
    /// Parses and validates an X-Wing public key (`ML-KEM-768` modulus + non-weak `X25519`).
    pub fn from_bytes(src: &[u8]) -> Result<Self, CryptoError> {
        if src.len() < XWING_PK_LEN {
            return Err(CryptoError::Truncated);
        }
        if src.len() != XWING_PK_LEN {
            return Err(CryptoError::Malformed);
        }
        // Validate ML-KEM-768 encapsulation key modulus (FIPS 203).
        let _ = MlKemPublicKey::from_slice(MlKemVariant::MlKem768, &src[..ML_KEM_768_PK_LEN])?;
        // Validate X25519 peer point fail-closed.
        let mut pk_x = [0u8; X25519_LEN];
        pk_x.copy_from_slice(&src[ML_KEM_768_PK_LEN..]);
        reject_weak_x25519_point(&pk_x)?;

        let mut bytes = [0u8; XWING_PK_LEN];
        bytes.copy_from_slice(src);
        Ok(Self { bytes })
    }

    /// Raw 1,216-byte wire representation (`pk_M || pk_X`).
    #[inline]
    pub fn as_bytes(&self) -> &[u8; XWING_PK_LEN] {
        &self.bytes
    }

    /// Copies wire bytes into a `Vec<u8>`.
    #[inline]
    pub fn to_bytes(&self) -> [u8; XWING_PK_LEN] {
        self.bytes
    }

    /// ML-KEM-768 encapsulation key half (1,184 bytes).
    #[inline]
    pub fn ml_kem_pk(&self) -> &[u8] {
        &self.bytes[..ML_KEM_768_PK_LEN]
    }

    /// X25519 public key half (32 bytes).
    #[inline]
    pub fn x25519_pk(&self) -> [u8; X25519_LEN] {
        let mut out = [0u8; X25519_LEN];
        out.copy_from_slice(&self.bytes[ML_KEM_768_PK_LEN..]);
        out
    }

    /// Randomized encapsulation against this X-Wing public key.
    pub fn encapsulate(&self) -> Result<(XWingCiphertext, XWingSharedSecret), CryptoError> {
        xwing_encapsulate(self)
    }

    /// Deterministic encapsulation.
    /// Accepts either a 64-byte IETF/ACVP `eseed` (`m || ek_X`) or a 32-byte seed
    /// expanded via `SHAKE256("qualia:xwing:eseed32" || seed)`.
    pub fn encapsulate_deterministic(
        &self,
        seed: &[u8],
    ) -> Result<(XWingCiphertext, XWingSharedSecret), CryptoError> {
        if seed.len() == 64 {
            let mut eseed = Zeroizing::new([0u8; 64]);
            eseed.copy_from_slice(seed);
            xwing_encapsulate_deterministic(self, &eseed)
        } else if seed.len() == 32 {
            let mut eseed = Zeroizing::new([0u8; 64]);
            shake256_xof(&[b"qualia:xwing:eseed32", seed], &mut eseed[..]);
            xwing_encapsulate_deterministic(self, &eseed)
        } else {
            Err(CryptoError::Malformed)
        }
    }
}

/// X-Wing ciphertext (`ct_M || ct_X`, 1,120 bytes).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct XWingCiphertext {
    bytes: [u8; XWING_CT_LEN],
}

impl XWingCiphertext {
    /// Parses and validates an X-Wing ciphertext (exact length + non-weak `ct_X`).
    pub fn from_bytes(src: &[u8]) -> Result<Self, CryptoError> {
        if src.len() < XWING_CT_LEN {
            return Err(CryptoError::Truncated);
        }
        if src.len() != XWING_CT_LEN {
            return Err(CryptoError::Malformed);
        }
        let mut ct_x = [0u8; X25519_LEN];
        ct_x.copy_from_slice(&src[ML_KEM_768_CT_LEN..]);
        reject_weak_x25519_point(&ct_x)?;

        let mut bytes = [0u8; XWING_CT_LEN];
        bytes.copy_from_slice(src);
        Ok(Self { bytes })
    }

    /// Raw 1,120-byte wire representation (`ct_M || ct_X`).
    #[inline]
    pub fn as_bytes(&self) -> &[u8; XWING_CT_LEN] {
        &self.bytes
    }

    /// Returns a copy of the 1,120-byte wire array.
    #[inline]
    pub fn to_bytes(&self) -> [u8; XWING_CT_LEN] {
        self.bytes
    }
}

/// Zeroizing 32-byte X-Wing shared secret with constant-time equality and redacted `Debug`.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct XWingSharedSecret {
    bytes: [u8; XWING_SS_LEN],
}

impl XWingSharedSecret {
    /// Wraps a 32-byte shared secret, rejecting all-zero secrets fail-closed.
    pub fn from_nonzero_bytes(bytes: &[u8; XWING_SS_LEN]) -> Result<Self, CryptoError> {
        reject_all_zero_secret(bytes)?;
        Ok(Self { bytes: *bytes })
    }

    /// Raw 32-byte shared secret slice.
    #[inline]
    pub fn as_bytes(&self) -> &[u8; XWING_SS_LEN] {
        &self.bytes
    }
}

impl fmt::Debug for XWingSharedSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("XWingSharedSecret([REDACTED])")
    }
}

impl ConstantTimeEq for XWingSharedSecret {
    fn ct_eq(&self, other: &Self) -> Choice {
        self.bytes.ct_eq(&other.bytes)
    }
}

impl PartialEq for XWingSharedSecret {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.ct_eq(other))
    }
}

impl Eq for XWingSharedSecret {}

/// X-Wing decapsulation key holding the 32-byte seed and expanded key material.
/// Zeroized automatically on drop; `Debug` is redacted.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct XWingSecretKey {
    seed: [u8; XWING_SEED_LEN],
    ml_kem_sk: MlKem768Secret,
    x25519_sk: [u8; X25519_LEN],
    pk_bytes: [u8; XWING_PK_LEN],
}

impl fmt::Debug for XWingSecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("XWingSecretKey([REDACTED])")
    }
}

impl ConstantTimeEq for XWingSecretKey {
    fn ct_eq(&self, other: &Self) -> Choice {
        self.seed.ct_eq(&other.seed)
            & self.ml_kem_sk.ct_eq(&other.ml_kem_sk)
            & self.x25519_sk.ct_eq(&other.x25519_sk)
    }
}

impl PartialEq for XWingSecretKey {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.ct_eq(other))
    }
}

impl Eq for XWingSecretKey {}

impl XWingSecretKey {
    /// Generates a fresh X-Wing keypair from OS CSPRNG.
    pub fn generate() -> Result<(Self, XWingPublicKey), CryptoError> {
        let mut seed = Zeroizing::new([0u8; XWING_SEED_LEN]);
        fill_os(&mut seed[..])?;
        Self::from_seed(&seed)
    }

    /// Deterministic IETF X-Wing `KeyGen_derand(seed)` via `SHAKE256(seed, 96)`.
    pub fn from_seed(seed: &[u8; XWING_SEED_LEN]) -> Result<(Self, XWingPublicKey), CryptoError> {
        let mut expanded = Zeroizing::new([0u8; 96]);
        shake256_xof(&[seed], &mut expanded[..]);

        let mut d = Zeroizing::new([0u8; 32]);
        let mut z = Zeroizing::new([0u8; 32]);
        let mut sk_x = Zeroizing::new([0u8; 32]);
        d.copy_from_slice(&expanded[0..32]);
        z.copy_from_slice(&expanded[32..64]);
        sk_x.copy_from_slice(&expanded[64..96]);

        let (ml_kem_sk, pk_m) = MlKem768Secret::from_seed(&d, &z);
        let pk_x = X25519Secret::from_bytes(*sk_x).public();
        reject_weak_x25519_point(&pk_x)?;

        let mut pk_bytes = [0u8; XWING_PK_LEN];
        pk_bytes[..ML_KEM_768_PK_LEN].copy_from_slice(&pk_m);
        pk_bytes[ML_KEM_768_PK_LEN..].copy_from_slice(&pk_x);

        let pk = XWingPublicKey { bytes: pk_bytes };
        let sk = Self {
            seed: *seed,
            ml_kem_sk,
            x25519_sk: *sk_x,
            pk_bytes,
        };
        Ok((sk, pk))
    }

    /// Validates an X25519 peer public key / ciphertext point fail-closed.
    #[inline]
    pub fn validate_x25519_peer(point: &[u8; X25519_LEN]) -> Result<(), CryptoError> {
        reject_weak_x25519_point(point)
    }

    /// Compact 32-byte X-Wing decapsulation key seed (`dk`).
    #[inline]
    pub fn seed_bytes(&self) -> &[u8; XWING_SEED_LEN] {
        &self.seed
    }

    /// Alias for [`Self::seed_bytes`].
    #[inline]
    pub fn as_bytes(&self) -> &[u8; XWING_SEED_LEN] {
        &self.seed
    }

    /// Reconstructs the matching [`XWingPublicKey`].
    #[inline]
    pub fn public_key(&self) -> XWingPublicKey {
        XWingPublicKey {
            bytes: self.pk_bytes,
        }
    }

    /// Decapsulates an [`XWingCiphertext`] into a 32-byte [`XWingSharedSecret`].
    pub fn decapsulate(&self, ct: &XWingCiphertext) -> Result<XWingSharedSecret, CryptoError> {
        xwing_decapsulate(self, ct)
    }
}

/// IETF X-Wing combiner: `SHA3-256(ss_M || ss_X || ct_X || pk_X || XWING_LABEL)`.
fn xwing_combiner(
    ss_m: &[u8; ML_KEM_SS_LEN],
    ss_x: &[u8; X25519_LEN],
    ct_x: &[u8; X25519_LEN],
    pk_x: &[u8; X25519_LEN],
) -> Result<XWingSharedSecret, CryptoError> {
    reject_all_zero_secret(ss_x)?;
    let mut hasher = Sha3_256::new();
    hasher.update(ss_m);
    hasher.update(ss_x);
    hasher.update(ct_x);
    hasher.update(pk_x);
    hasher.update(XWING_LABEL);
    let mut out = Zeroizing::new([0u8; XWING_SS_LEN]);
    out.copy_from_slice(&hasher.finalize());
    XWingSharedSecret::from_nonzero_bytes(&out)
}

/// Randomized IETF X-Wing encapsulation against `pk`.
pub fn xwing_encapsulate(
    pk: &XWingPublicKey,
) -> Result<(XWingCiphertext, XWingSharedSecret), CryptoError> {
    let mut eseed = Zeroizing::new([0u8; 64]);
    fill_os(&mut eseed[..])?;
    xwing_encapsulate_deterministic(pk, &eseed)
}

/// Deterministic IETF X-Wing `Encaps_derand(pk, eseed)` (`eseed = m || ek_X`).
pub fn xwing_encapsulate_deterministic(
    pk: &XWingPublicKey,
    eseed: &[u8; 64],
) -> Result<(XWingCiphertext, XWingSharedSecret), CryptoError> {
    let pk_x = pk.x25519_pk();
    reject_weak_x25519_point(&pk_x)?;

    let ml_pk = MlKemPublicKey::from_slice(MlKemVariant::MlKem768, pk.ml_kem_pk())?;
    let mut m = Zeroizing::new([0u8; 32]);
    let mut ek_x = Zeroizing::new([0u8; 32]);
    m.copy_from_slice(&eseed[0..32]);
    ek_x.copy_from_slice(&eseed[32..64]);

    let (ss_m, ct_m_enum) = kem::encapsulate_deterministic(MlKemVariant::MlKem768, &ml_pk, &m)?;
    let ct_m = match ct_m_enum {
        MlKemCiphertext::MlKem768(c) => c,
        _ => return Err(CryptoError::Malformed),
    };

    let x_sec = X25519Secret::from_bytes(*ek_x);
    let ct_x = x_sec.public();
    reject_weak_x25519_point(&ct_x)?;
    let ss_x = Zeroizing::new(x_sec.diffie_hellman(&pk_x)?);

    let ss = xwing_combiner(ss_m.as_bytes(), &ss_x, &ct_x, &pk_x)?;

    let mut ct_bytes = [0u8; XWING_CT_LEN];
    ct_bytes[..ML_KEM_768_CT_LEN].copy_from_slice(&ct_m);
    ct_bytes[ML_KEM_768_CT_LEN..].copy_from_slice(&ct_x);

    Ok((XWingCiphertext { bytes: ct_bytes }, ss))
}

/// IETF X-Wing decapsulation.
pub fn xwing_decapsulate(
    sk: &XWingSecretKey,
    ct: &XWingCiphertext,
) -> Result<XWingSharedSecret, CryptoError> {
    let mut ct_m = [0u8; ML_KEM_768_CT_LEN];
    ct_m.copy_from_slice(&ct.bytes[..ML_KEM_768_CT_LEN]);
    let mut ct_x = [0u8; X25519_LEN];
    ct_x.copy_from_slice(&ct.bytes[ML_KEM_768_CT_LEN..]);
    reject_weak_x25519_point(&ct_x)?;

    let mut pk_x = [0u8; X25519_LEN];
    pk_x.copy_from_slice(&sk.pk_bytes[ML_KEM_768_PK_LEN..]);
    reject_weak_x25519_point(&pk_x)?;

    let ss_m = Zeroizing::new(sk.ml_kem_sk.decapsulate(&ct_m)?);
    let x_sec = X25519Secret::from_bytes(sk.x25519_sk);
    let ss_x = Zeroizing::new(x_sec.diffie_hellman(&ct_x)?);

    xwing_combiner(&ss_m, &ss_x, &ct_x, &pk_x)
}
