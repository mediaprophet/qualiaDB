//! Feature-gated HQC (HQC-128 / HQC-192 / HQC-256, NIST FIPS 207) code-based backup KEM.
//!
//! Provides non-lattice cryptographic diversity for defense-in-depth alongside ML-KEM.
//! Enforces `Zeroize` + `ZeroizeOnDrop`, redacted `Debug`, constant-time equality,
//! and fail-closed rejection of all-zero keys and malformed wire inputs.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use hqc_kem::{hqc128, hqc192, hqc256};
use subtle::{Choice, ConstantTimeEq};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::crypto::network::entropy::fill_os;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::types::AlgorithmSpec;

/// NIST FIPS 207 HQC parameter set selector.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HqcVariant {
    Hqc128 = 1,
    Hqc192 = 3,
    Hqc256 = 5,
}

impl HqcVariant {
    #[inline]
    pub const fn pk_len(self) -> usize {
        match self {
            Self::Hqc128 => hqc128::PUBLIC_KEY_SIZE,
            Self::Hqc192 => hqc192::PUBLIC_KEY_SIZE,
            Self::Hqc256 => hqc256::PUBLIC_KEY_SIZE,
        }
    }

    #[inline]
    pub const fn sk_len(self) -> usize {
        match self {
            Self::Hqc128 => hqc128::SECRET_KEY_SIZE,
            Self::Hqc192 => hqc192::SECRET_KEY_SIZE,
            Self::Hqc256 => hqc256::SECRET_KEY_SIZE,
        }
    }

    #[inline]
    pub const fn ct_len(self) -> usize {
        match self {
            Self::Hqc128 => hqc128::CIPHERTEXT_SIZE,
            Self::Hqc192 => hqc192::CIPHERTEXT_SIZE,
            Self::Hqc256 => hqc256::CIPHERTEXT_SIZE,
        }
    }

    #[inline]
    pub const fn algorithm_spec(self) -> AlgorithmSpec {
        algorithm_spec(self)
    }
}

/// Canonical [`AlgorithmSpec`] registration for HQC variants.
#[inline]
pub const fn algorithm_spec(variant: HqcVariant) -> AlgorithmSpec {
    match variant {
        HqcVariant::Hqc128 => AlgorithmSpec::HQC_128,
        HqcVariant::Hqc192 => AlgorithmSpec::HQC_192,
        HqcVariant::Hqc256 => AlgorithmSpec::HQC_256,
    }
}

fn is_all_zero_slice(bytes: &[u8]) -> bool {
    let mut acc = 0u8;
    for &b in bytes {
        acc |= b;
    }
    acc == 0
}

/// HQC encapsulation (public) key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HqcPublicKey {
    variant: HqcVariant,
    bytes: Vec<u8>,
}

impl HqcPublicKey {
    /// Parses an HQC public key, rejecting wrong lengths and all-zero keys fail-closed.
    pub fn from_bytes(variant: HqcVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        let expected = variant.pk_len();
        if bytes.len() < expected {
            return Err(CryptoError::Truncated);
        }
        if bytes.len() != expected {
            return Err(CryptoError::Malformed);
        }
        if is_all_zero_slice(bytes) {
            return Err(CryptoError::Malformed);
        }
        Ok(Self {
            variant,
            bytes: bytes.to_vec(),
        })
    }

    #[inline]
    pub fn variant(&self) -> HqcVariant {
        self.variant
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Encapsulates a fresh shared secret against this HQC public key using OS entropy.
    pub fn encapsulate(&self) -> Result<(HqcCiphertext, HqcSharedSecret), CryptoError> {
        if is_all_zero_slice(&self.bytes) {
            return Err(CryptoError::Malformed);
        }
        let mut salt = Zeroizing::new([0u8; 16]);
        fill_os(&mut salt[..])?;
        match self.variant {
            HqcVariant::Hqc128 => {
                let ek = hqc128::EncapsulationKey::try_from(self.bytes.as_slice())
                    .map_err(|_| CryptoError::Malformed)?;
                let mut msg = Zeroizing::new([0u8; hqc128::MESSAGE_SIZE]);
                fill_os(&mut msg[..])?;
                let (ct, ss) = ek
                    .encapsulate_deterministic(&msg[..], &salt)
                    .map_err(|_| CryptoError::CryptoFailure)?;
                Ok((
                    HqcCiphertext {
                        variant: self.variant,
                        bytes: ct.as_ref().to_vec(),
                    },
                    HqcSharedSecret::from_raw(ss.as_ref())?,
                ))
            }
            HqcVariant::Hqc192 => {
                let ek = hqc192::EncapsulationKey::try_from(self.bytes.as_slice())
                    .map_err(|_| CryptoError::Malformed)?;
                let mut msg = Zeroizing::new([0u8; hqc192::MESSAGE_SIZE]);
                fill_os(&mut msg[..])?;
                let (ct, ss) = ek
                    .encapsulate_deterministic(&msg[..], &salt)
                    .map_err(|_| CryptoError::CryptoFailure)?;
                Ok((
                    HqcCiphertext {
                        variant: self.variant,
                        bytes: ct.as_ref().to_vec(),
                    },
                    HqcSharedSecret::from_raw(ss.as_ref())?,
                ))
            }
            HqcVariant::Hqc256 => {
                let ek = hqc256::EncapsulationKey::try_from(self.bytes.as_slice())
                    .map_err(|_| CryptoError::Malformed)?;
                let mut msg = Zeroizing::new([0u8; hqc256::MESSAGE_SIZE]);
                fill_os(&mut msg[..])?;
                let (ct, ss) = ek
                    .encapsulate_deterministic(&msg[..], &salt)
                    .map_err(|_| CryptoError::CryptoFailure)?;
                Ok((
                    HqcCiphertext {
                        variant: self.variant,
                        bytes: ct.as_ref().to_vec(),
                    },
                    HqcSharedSecret::from_raw(ss.as_ref())?,
                ))
            }
        }
    }
}

/// HQC ciphertext.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HqcCiphertext {
    variant: HqcVariant,
    bytes: Vec<u8>,
}

impl HqcCiphertext {
    /// Parses an HQC ciphertext fail-closed on length mismatch.
    pub fn from_bytes(variant: HqcVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        let expected = variant.ct_len();
        if bytes.len() < expected {
            return Err(CryptoError::Truncated);
        }
        if bytes.len() != expected {
            return Err(CryptoError::Malformed);
        }
        Ok(Self {
            variant,
            bytes: bytes.to_vec(),
        })
    }

    #[inline]
    pub fn variant(&self) -> HqcVariant {
        self.variant
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Zeroizing HQC shared secret with constant-time equality and redacted `Debug`.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct HqcSharedSecret {
    bytes: [u8; 32],
}

impl HqcSharedSecret {
    fn from_raw(raw: &[u8]) -> Result<Self, CryptoError> {
        if raw.len() != 32 || is_all_zero_slice(raw) {
            return Err(CryptoError::CryptoFailure);
        }
        let mut bytes = [0u8; 32];
        bytes.copy_from_slice(raw);
        Ok(Self { bytes })
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.bytes
    }
}

impl fmt::Debug for HqcSharedSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HqcSharedSecret([REDACTED])")
    }
}

impl ConstantTimeEq for HqcSharedSecret {
    fn ct_eq(&self, other: &Self) -> Choice {
        self.bytes.ct_eq(&other.bytes)
    }
}

impl PartialEq for HqcSharedSecret {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.ct_eq(other))
    }
}

impl Eq for HqcSharedSecret {}

/// Zeroizing HQC decapsulation (secret) key with redacted `Debug`.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct HqcSecretKey {
    #[zeroize(skip)]
    variant: HqcVariant,
    bytes: Vec<u8>,
}

impl fmt::Debug for HqcSecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HqcSecretKey")
            .field("variant", &self.variant)
            .field("secret", &"[REDACTED]")
            .finish()
    }
}

impl ConstantTimeEq for HqcSecretKey {
    fn ct_eq(&self, other: &Self) -> Choice {
        Choice::from(u8::from(self.variant == other.variant)) & self.bytes.ct_eq(&other.bytes)
    }
}

impl PartialEq for HqcSecretKey {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.ct_eq(other))
    }
}

impl Eq for HqcSecretKey {}

impl HqcSecretKey {
    /// Generates a fresh HQC keypair from OS entropy.
    pub fn generate(variant: HqcVariant) -> Result<(Self, HqcPublicKey), CryptoError> {
        let mut seed = Zeroizing::new([0u8; 32]);
        fill_os(&mut seed[..])?;
        Self::from_seed(variant, &seed)
    }

    /// Deterministically derives an HQC keypair from a 32-byte seed.
    pub fn from_seed(
        variant: HqcVariant,
        seed: &[u8; 32],
    ) -> Result<(Self, HqcPublicKey), CryptoError> {
        let (ek_bytes, dk_bytes) = match variant {
            HqcVariant::Hqc128 => {
                let (ek, dk) = hqc128::generate_key_deterministic(seed);
                (ek.as_ref().to_vec(), dk.as_ref().to_vec())
            }
            HqcVariant::Hqc192 => {
                let (ek, dk) = hqc192::generate_key_deterministic(seed);
                (ek.as_ref().to_vec(), dk.as_ref().to_vec())
            }
            HqcVariant::Hqc256 => {
                let (ek, dk) = hqc256::generate_key_deterministic(seed);
                (ek.as_ref().to_vec(), dk.as_ref().to_vec())
            }
        };
        Ok((
            Self {
                variant,
                bytes: dk_bytes,
            },
            HqcPublicKey {
                variant,
                bytes: ek_bytes,
            },
        ))
    }

    /// Parses a serialized HQC secret key fail-closed on length mismatch or all-zero bytes.
    pub fn from_bytes(variant: HqcVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        let expected = variant.sk_len();
        if bytes.len() < expected {
            return Err(CryptoError::Truncated);
        }
        if bytes.len() != expected {
            return Err(CryptoError::Malformed);
        }
        if is_all_zero_slice(bytes) {
            return Err(CryptoError::Malformed);
        }
        match variant {
            HqcVariant::Hqc128 => {
                let _ = hqc128::DecapsulationKey::try_from(bytes)
                    .map_err(|_| CryptoError::Malformed)?;
            }
            HqcVariant::Hqc192 => {
                let _ = hqc192::DecapsulationKey::try_from(bytes)
                    .map_err(|_| CryptoError::Malformed)?;
            }
            HqcVariant::Hqc256 => {
                let _ = hqc256::DecapsulationKey::try_from(bytes)
                    .map_err(|_| CryptoError::Malformed)?;
            }
        }
        Ok(Self {
            variant,
            bytes: bytes.to_vec(),
        })
    }

    #[inline]
    pub fn variant(&self) -> HqcVariant {
        self.variant
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Decapsulates an [`HqcCiphertext`]; rejects cross-variant mismatches fail-closed.
    pub fn decapsulate(&self, ct: &HqcCiphertext) -> Result<HqcSharedSecret, CryptoError> {
        if ct.variant != self.variant {
            return Err(CryptoError::Malformed);
        }
        match self.variant {
            HqcVariant::Hqc128 => {
                let dk = hqc128::DecapsulationKey::try_from(self.bytes.as_slice())
                    .map_err(|_| CryptoError::Malformed)?;
                let c = hqc128::Ciphertext::try_from(ct.bytes.as_slice())
                    .map_err(|_| CryptoError::Malformed)?;
                HqcSharedSecret::from_raw(dk.decapsulate(&c).as_ref())
            }
            HqcVariant::Hqc192 => {
                let dk = hqc192::DecapsulationKey::try_from(self.bytes.as_slice())
                    .map_err(|_| CryptoError::Malformed)?;
                let c = hqc192::Ciphertext::try_from(ct.bytes.as_slice())
                    .map_err(|_| CryptoError::Malformed)?;
                HqcSharedSecret::from_raw(dk.decapsulate(&c).as_ref())
            }
            HqcVariant::Hqc256 => {
                let dk = hqc256::DecapsulationKey::try_from(self.bytes.as_slice())
                    .map_err(|_| CryptoError::Malformed)?;
                let c = hqc256::Ciphertext::try_from(ct.bytes.as_slice())
                    .map_err(|_| CryptoError::Malformed)?;
                HqcSharedSecret::from_raw(dk.decapsulate(&c).as_ref())
            }
        }
    }
}
