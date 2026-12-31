//! Typed FIPS 203 ML-KEM containers with ZeroizeOnDrop, redacted Debug,
//! and constant-time shared-secret equality.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use subtle::{Choice, ConstantTimeEq};
use zeroize::{Zeroize, ZeroizeOnDrop};

use super::variants;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::types::{
    AlgorithmSpec, ML_KEM_1024_CT_LEN, ML_KEM_1024_PK_LEN, ML_KEM_1024_SK_LEN, ML_KEM_512_CT_LEN,
    ML_KEM_512_PK_LEN, ML_KEM_512_SK_LEN, ML_KEM_768_CT_LEN, ML_KEM_768_PK_LEN,
    ML_KEM_768_SK_LEN, ML_KEM_SS_LEN,
};

/// FIPS 203 ML-KEM parameter set selector.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MlKemVariant {
    MlKem512 = 1,
    MlKem768 = 2,
    MlKem1024 = 3,
}

impl MlKemVariant {
    /// Encapsulation key length in bytes.
    #[inline]
    pub const fn pk_len(self) -> usize {
        match self {
            Self::MlKem512 => ML_KEM_512_PK_LEN,
            Self::MlKem768 => ML_KEM_768_PK_LEN,
            Self::MlKem1024 => ML_KEM_1024_PK_LEN,
        }
    }

    /// Decapsulation key length in bytes.
    #[inline]
    pub const fn sk_len(self) -> usize {
        match self {
            Self::MlKem512 => ML_KEM_512_SK_LEN,
            Self::MlKem768 => ML_KEM_768_SK_LEN,
            Self::MlKem1024 => ML_KEM_1024_SK_LEN,
        }
    }

    /// Ciphertext length in bytes.
    #[inline]
    pub const fn ct_len(self) -> usize {
        match self {
            Self::MlKem512 => ML_KEM_512_CT_LEN,
            Self::MlKem768 => ML_KEM_768_CT_LEN,
            Self::MlKem1024 => ML_KEM_1024_CT_LEN,
        }
    }

    /// Shared secret length in bytes (always 32).
    #[inline]
    pub const fn ss_len(self) -> usize {
        ML_KEM_SS_LEN
    }

    /// Canonical [`AlgorithmSpec`] entry for this parameter set.
    #[inline]
    pub const fn algorithm_spec(self) -> AlgorithmSpec {
        match self {
            Self::MlKem512 => AlgorithmSpec::ML_KEM_512,
            Self::MlKem768 => AlgorithmSpec::ML_KEM_768,
            Self::MlKem1024 => AlgorithmSpec::ML_KEM_1024,
        }
    }
}

macro_rules! define_kem_secret {
    (
        $name:ident,
        $label:literal,
        $pk_len:ident,
        $sk_len:ident,
        $ct_len:ident,
        $gen_fn:ident,
        $seed_fn:ident,
        $val_dk_fn:ident,
        $extract_ek_fn:ident,
        $dec_fn:ident
        $(, $(#[$seed_meta:meta])+ )?
    ) => {
        /// Fixed-size ML-KEM decapsulation key with automatic zeroization on drop.
        #[derive(Zeroize, ZeroizeOnDrop)]
        pub struct $name {
            bytes: [u8; $sk_len],
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!($label, "([REDACTED])"))
            }
        }

        impl ConstantTimeEq for $name {
            fn ct_eq(&self, other: &Self) -> Choice {
                self.bytes.ct_eq(&other.bytes)
            }
        }

        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool {
                bool::from(self.ct_eq(other))
            }
        }

        impl Eq for $name {}

        impl $name {
            /// Generates a keypair; returns `(secret, public)`.
            pub fn generate() -> Result<(Self, [u8; $pk_len]), CryptoError> {
                let (sk_bytes, pk_bytes) = variants::$gen_fn()?;
                Ok((Self { bytes: sk_bytes }, pk_bytes))
            }

            /// Deterministic FIPS 203 `ML-KEM.KeyGen_internal(d, z)`.
            $($(#[$seed_meta])+)?
            pub fn from_seed(d: &[u8; 32], z: &[u8; 32]) -> (Self, [u8; $pk_len]) {
                let (sk_bytes, pk_bytes) = variants::$seed_fn(d, z);
                (Self { bytes: sk_bytes }, pk_bytes)
            }

            /// Wraps a raw secret key array (preserved infallible legacy constructor).
            pub fn from_bytes(bytes: [u8; $sk_len]) -> Self {
                Self { bytes }
            }

            /// Validates length and FIPS 203 `DecapsKey` integrity (`ek` modulus + `H(ek)`).
            pub fn try_from_slice(bytes: &[u8]) -> Result<Self, CryptoError> {
                if bytes.len() < $sk_len {
                    return Err(CryptoError::Truncated);
                }
                if bytes.len() != $sk_len {
                    return Err(CryptoError::Malformed);
                }
                let mut arr = [0u8; $sk_len];
                arr.copy_from_slice(bytes);
                if let Err(err) = variants::$val_dk_fn(&arr) {
                    arr.zeroize();
                    return Err(err);
                }
                Ok(Self { bytes: arr })
            }

            /// Raw secret key bytes.
            pub fn as_bytes(&self) -> &[u8; $sk_len] {
                &self.bytes
            }

            /// Extracts and validates the embedded encapsulation key `ek` from `dk`.
            pub fn public_key(&self) -> Result<[u8; $pk_len], CryptoError> {
                variants::$extract_ek_fn(&self.bytes)
            }

            /// Decapsulates a ciphertext into a raw 32-byte shared secret.
            pub fn decapsulate(
                &self,
                ciphertext: &[u8; $ct_len],
            ) -> Result<[u8; ML_KEM_SS_LEN], CryptoError> {
                variants::$dec_fn(&self.bytes, ciphertext)
            }
        }
    };
}

define_kem_secret!(
    MlKem512Secret,
    "MlKem512Secret",
    ML_KEM_512_PK_LEN,
    ML_KEM_512_SK_LEN,
    ML_KEM_512_CT_LEN,
    generate_512,
    from_seed_512,
    validate_dk_512,
    extract_ek_512,
    decaps_512,
    #[cfg(feature = "pqc-ml-kem-512")]
);

define_kem_secret!(
    MlKem768Secret,
    "MlKem768Secret",
    ML_KEM_768_PK_LEN,
    ML_KEM_768_SK_LEN,
    ML_KEM_768_CT_LEN,
    generate_768,
    from_seed_768,
    validate_dk_768,
    extract_ek_768,
    decaps_768
);

define_kem_secret!(
    MlKem1024Secret,
    "MlKem1024Secret",
    ML_KEM_1024_PK_LEN,
    ML_KEM_1024_SK_LEN,
    ML_KEM_1024_CT_LEN,
    generate_1024,
    from_seed_1024,
    validate_dk_1024,
    extract_ek_1024,
    decaps_1024
);

/// Unified FIPS 203 encapsulation (public) key across ML-KEM-512/768/1024.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MlKemPublicKey {
    MlKem512([u8; ML_KEM_512_PK_LEN]),
    MlKem768([u8; ML_KEM_768_PK_LEN]),
    MlKem1024([u8; ML_KEM_1024_PK_LEN]),
}

impl MlKemPublicKey {
    /// Parses and validates an encapsulation key (exact length + FIPS 203 modulus check).
    pub fn from_slice(variant: MlKemVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        let expected = variant.pk_len();
        if bytes.len() < expected {
            return Err(CryptoError::Truncated);
        }
        if bytes.len() != expected {
            return Err(CryptoError::Malformed);
        }
        match variant {
            MlKemVariant::MlKem512 => {
                let mut arr = [0u8; ML_KEM_512_PK_LEN];
                arr.copy_from_slice(bytes);
                variants::validate_ek_512(&arr)?;
                Ok(Self::MlKem512(arr))
            }
            MlKemVariant::MlKem768 => {
                let mut arr = [0u8; ML_KEM_768_PK_LEN];
                arr.copy_from_slice(bytes);
                variants::validate_ek_768(&arr)?;
                Ok(Self::MlKem768(arr))
            }
            MlKemVariant::MlKem1024 => {
                let mut arr = [0u8; ML_KEM_1024_PK_LEN];
                arr.copy_from_slice(bytes);
                variants::validate_ek_1024(&arr)?;
                Ok(Self::MlKem1024(arr))
            }
        }
    }

    /// Alias for [`MlKemPublicKey::from_slice`].
    #[inline]
    pub fn from_bytes(variant: MlKemVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        Self::from_slice(variant, bytes)
    }

    /// Public key byte slice.
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::MlKem512(b) => b,
            Self::MlKem768(b) => b,
            Self::MlKem1024(b) => b,
        }
    }

    /// Parameter set variant.
    #[inline]
    pub const fn variant(&self) -> MlKemVariant {
        match self {
            Self::MlKem512(_) => MlKemVariant::MlKem512,
            Self::MlKem768(_) => MlKemVariant::MlKem768,
            Self::MlKem1024(_) => MlKemVariant::MlKem1024,
        }
    }
}

/// Unified FIPS 203 ciphertext across ML-KEM-512/768/1024.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MlKemCiphertext {
    MlKem512([u8; ML_KEM_512_CT_LEN]),
    MlKem768([u8; ML_KEM_768_CT_LEN]),
    MlKem1024([u8; ML_KEM_1024_CT_LEN]),
}

impl MlKemCiphertext {
    /// Parses a ciphertext with strict length checking (`Truncated` / `Malformed`).
    pub fn from_slice(variant: MlKemVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        let expected = variant.ct_len();
        if bytes.len() < expected {
            return Err(CryptoError::Truncated);
        }
        if bytes.len() != expected {
            return Err(CryptoError::Malformed);
        }
        match variant {
            MlKemVariant::MlKem512 => {
                let mut arr = [0u8; ML_KEM_512_CT_LEN];
                arr.copy_from_slice(bytes);
                variants::validate_ct_512(&arr)?;
                Ok(Self::MlKem512(arr))
            }
            MlKemVariant::MlKem768 => {
                let mut arr = [0u8; ML_KEM_768_CT_LEN];
                arr.copy_from_slice(bytes);
                variants::validate_ct_768(&arr)?;
                Ok(Self::MlKem768(arr))
            }
            MlKemVariant::MlKem1024 => {
                let mut arr = [0u8; ML_KEM_1024_CT_LEN];
                arr.copy_from_slice(bytes);
                variants::validate_ct_1024(&arr)?;
                Ok(Self::MlKem1024(arr))
            }
        }
    }

    /// Alias for [`MlKemCiphertext::from_slice`].
    #[inline]
    pub fn from_bytes(variant: MlKemVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        Self::from_slice(variant, bytes)
    }

    /// Ciphertext byte slice.
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::MlKem512(b) => b,
            Self::MlKem768(b) => b,
            Self::MlKem1024(b) => b,
        }
    }

    /// Parameter set variant.
    #[inline]
    pub const fn variant(&self) -> MlKemVariant {
        match self {
            Self::MlKem512(_) => MlKemVariant::MlKem512,
            Self::MlKem768(_) => MlKemVariant::MlKem768,
            Self::MlKem1024(_) => MlKemVariant::MlKem1024,
        }
    }
}

/// Zeroizing 32-byte ML-KEM shared secret with redacted `Debug` and constant-time equality.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct MlKemSharedSecret([u8; ML_KEM_SS_LEN]);

impl MlKemSharedSecret {
    #[inline]
    pub(super) const fn from_raw(bytes: [u8; ML_KEM_SS_LEN]) -> Self {
        Self(bytes)
    }

    /// Borrows the 32-byte shared secret.
    #[inline]
    pub fn as_bytes(&self) -> &[u8; ML_KEM_SS_LEN] {
        &self.0
    }

    /// Copies out the 32-byte shared secret.
    #[inline]
    pub fn to_bytes(&self) -> [u8; ML_KEM_SS_LEN] {
        self.0
    }
}

impl fmt::Debug for MlKemSharedSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MlKemSharedSecret([REDACTED])")
    }
}

impl ConstantTimeEq for MlKemSharedSecret {
    fn ct_eq(&self, other: &Self) -> Choice {
        self.0.ct_eq(&other.0)
    }
}

impl PartialEq for MlKemSharedSecret {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.ct_eq(other))
    }
}

impl Eq for MlKemSharedSecret {}

/// Unified FIPS 203 decapsulation (secret) key across ML-KEM-512/768/1024.
#[derive(Zeroize, ZeroizeOnDrop)]
pub enum MlKemSecretKey {
    MlKem512(MlKem512Secret),
    MlKem768(MlKem768Secret),
    MlKem1024(MlKem1024Secret),
}

impl fmt::Debug for MlKemSecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::MlKem512(_) => "MlKem512",
            Self::MlKem768(_) => "MlKem768",
            Self::MlKem1024(_) => "MlKem1024",
        };
        f.debug_tuple("MlKemSecretKey")
            .field(&label)
            .field(&"[REDACTED]")
            .finish()
    }
}

impl ConstantTimeEq for MlKemSecretKey {
    fn ct_eq(&self, other: &Self) -> Choice {
        match (self, other) {
            (Self::MlKem512(a), Self::MlKem512(b)) => a.ct_eq(b),
            (Self::MlKem768(a), Self::MlKem768(b)) => a.ct_eq(b),
            (Self::MlKem1024(a), Self::MlKem1024(b)) => a.ct_eq(b),
            _ => Choice::from(0u8),
        }
    }
}

impl PartialEq for MlKemSecretKey {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.ct_eq(other))
    }
}

impl Eq for MlKemSecretKey {}

impl MlKemSecretKey {
    /// Parameter set variant.
    #[inline]
    pub const fn variant(&self) -> MlKemVariant {
        match self {
            Self::MlKem512(_) => MlKemVariant::MlKem512,
            Self::MlKem768(_) => MlKemVariant::MlKem768,
            Self::MlKem1024(_) => MlKemVariant::MlKem1024,
        }
    }

    /// Raw decapsulation key bytes.
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::MlKem512(sk) => sk.as_bytes(),
            Self::MlKem768(sk) => sk.as_bytes(),
            Self::MlKem1024(sk) => sk.as_bytes(),
        }
    }

    /// Validates length and FIPS 203 `DecapsKey` integrity (`ek` modulus + `H(ek)`).
    pub fn try_from_slice(variant: MlKemVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        match variant {
            MlKemVariant::MlKem512 => MlKem512Secret::try_from_slice(bytes).map(Self::MlKem512),
            MlKemVariant::MlKem768 => MlKem768Secret::try_from_slice(bytes).map(Self::MlKem768),
            MlKemVariant::MlKem1024 => MlKem1024Secret::try_from_slice(bytes).map(Self::MlKem1024),
        }
    }

    /// Alias for [`MlKemSecretKey::try_from_slice`].
    #[inline]
    pub fn from_bytes(variant: MlKemVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        Self::try_from_slice(variant, bytes)
    }

    /// Extracts and validates the embedded encapsulation key `ek` from `dk`.
    pub fn public_key(&self) -> Result<MlKemPublicKey, CryptoError> {
        match self {
            Self::MlKem512(sk) => sk.public_key().map(MlKemPublicKey::MlKem512),
            Self::MlKem768(sk) => sk.public_key().map(MlKemPublicKey::MlKem768),
            Self::MlKem1024(sk) => sk.public_key().map(MlKemPublicKey::MlKem1024),
        }
    }

    /// Decapsulates a matching ciphertext into a zeroizing [`MlKemSharedSecret`].
    pub fn decapsulate(&self, ct: &MlKemCiphertext) -> Result<MlKemSharedSecret, CryptoError> {
        super::decapsulate_for(self, ct)
    }
}
