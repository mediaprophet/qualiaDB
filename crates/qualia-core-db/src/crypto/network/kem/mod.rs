//! FIPS 203 ML-KEM adapter (ML-KEM-512, ML-KEM-768, ML-KEM-1024).
//! Named ML-KEM on the wire, not historical Kyber.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

mod types;
mod variants;

#[cfg(test)]
mod tests;

pub use types::{
    MlKem1024Secret, MlKem512Secret, MlKem768Secret, MlKemCiphertext, MlKemPublicKey,
    MlKemSecretKey, MlKemSharedSecret, MlKemVariant,
};

use super::errors::CryptoError;
use super::types::{ML_KEM_768_PK_LEN, ML_KEM_768_CT_LEN, ML_KEM_SS_LEN};

/// Legacy preserved ML-KEM-768 encapsulation against a raw public key; returns `(ss, ct)`.
pub fn encapsulate(
    public: &[u8; ML_KEM_768_PK_LEN],
) -> Result<([u8; ML_KEM_SS_LEN], [u8; ML_KEM_768_CT_LEN]), CryptoError> {
    variants::encaps_768(public)
}

/// Generates an ML-KEM keypair for the given parameter set.
pub fn generate_keypair(
    variant: MlKemVariant,
) -> Result<(MlKemSecretKey, MlKemPublicKey), CryptoError> {
    match variant {
        MlKemVariant::MlKem512 => {
            let (sk, pk) = MlKem512Secret::generate()?;
            Ok((MlKemSecretKey::MlKem512(sk), MlKemPublicKey::MlKem512(pk)))
        }
        MlKemVariant::MlKem768 => {
            let (sk, pk) = MlKem768Secret::generate()?;
            Ok((MlKemSecretKey::MlKem768(sk), MlKemPublicKey::MlKem768(pk)))
        }
        MlKemVariant::MlKem1024 => {
            let (sk, pk) = MlKem1024Secret::generate()?;
            Ok((
                MlKemSecretKey::MlKem1024(sk),
                MlKemPublicKey::MlKem1024(pk),
            ))
        }
    }
}

/// Alias for [`generate_keypair`].
#[inline]
pub fn generate_keypair_variant(
    variant: MlKemVariant,
) -> Result<(MlKemSecretKey, MlKemPublicKey), CryptoError> {
    generate_keypair(variant)
}

/// Deterministic FIPS 203 `ML-KEM.KeyGen_internal(d, z)` entry point for KAT testing.
pub fn keygen_from_seed(
    variant: MlKemVariant,
    d: &[u8; 32],
    z: &[u8; 32],
) -> Result<(MlKemSecretKey, MlKemPublicKey), CryptoError> {
    match variant {
        #[cfg(feature = "pqc-ml-kem-512")]
        MlKemVariant::MlKem512 => {
            let (sk, pk) = MlKem512Secret::from_seed(d, z);
            Ok((MlKemSecretKey::MlKem512(sk), MlKemPublicKey::MlKem512(pk)))
        }
        #[cfg(not(feature = "pqc-ml-kem-512"))]
        MlKemVariant::MlKem512 => Err(CryptoError::Unsupported),
        MlKemVariant::MlKem768 => {
            let (sk, pk) = MlKem768Secret::from_seed(d, z);
            Ok((MlKemSecretKey::MlKem768(sk), MlKemPublicKey::MlKem768(pk)))
        }
        MlKemVariant::MlKem1024 => {
            let (sk, pk) = MlKem1024Secret::from_seed(d, z);
            Ok((
                MlKemSecretKey::MlKem1024(sk),
                MlKemPublicKey::MlKem1024(pk),
            ))
        }
    }
}

/// Encapsulates a shared secret against a typed [`MlKemPublicKey`].
pub fn encapsulate_for(
    public: &MlKemPublicKey,
) -> Result<(MlKemSharedSecret, MlKemCiphertext), CryptoError> {
    match public {
        MlKemPublicKey::MlKem512(pk) => {
            let (ss, ct) = variants::encaps_512(pk)?;
            Ok((
                MlKemSharedSecret::from_raw(ss),
                MlKemCiphertext::MlKem512(ct),
            ))
        }
        MlKemPublicKey::MlKem768(pk) => {
            let (ss, ct) = variants::encaps_768(pk)?;
            Ok((
                MlKemSharedSecret::from_raw(ss),
                MlKemCiphertext::MlKem768(ct),
            ))
        }
        MlKemPublicKey::MlKem1024(pk) => {
            let (ss, ct) = variants::encaps_1024(pk)?;
            Ok((
                MlKemSharedSecret::from_raw(ss),
                MlKemCiphertext::MlKem1024(ct),
            ))
        }
    }
}

/// Alias for [`encapsulate_for`].
#[inline]
pub fn encapsulate_variant(
    public: &MlKemPublicKey,
) -> Result<(MlKemSharedSecret, MlKemCiphertext), CryptoError> {
    encapsulate_for(public)
}

/// Deterministic FIPS 203 `ML-KEM.Encaps_internal(ek, m)` entry point for KAT testing.
/// Fails closed with [`CryptoError::Malformed`] if `public.variant() != variant`.
pub fn encapsulate_deterministic(
    variant: MlKemVariant,
    public: &MlKemPublicKey,
    m: &[u8; 32],
) -> Result<(MlKemSharedSecret, MlKemCiphertext), CryptoError> {
    if public.variant() != variant {
        return Err(CryptoError::Malformed);
    }
    encapsulate_deterministic_for(public, m)
}

/// Deterministic FIPS 203 `ML-KEM.Encaps_internal(ek, m)` inferring variant from `public`.
pub fn encapsulate_deterministic_for(
    public: &MlKemPublicKey,
    m: &[u8; 32],
) -> Result<(MlKemSharedSecret, MlKemCiphertext), CryptoError> {
    match public {
        MlKemPublicKey::MlKem512(pk) => {
            let (ss, ct) = variants::encaps_det_512(pk, m)?;
            Ok((
                MlKemSharedSecret::from_raw(ss),
                MlKemCiphertext::MlKem512(ct),
            ))
        }
        MlKemPublicKey::MlKem768(pk) => {
            let (ss, ct) = variants::encaps_det_768(pk, m)?;
            Ok((
                MlKemSharedSecret::from_raw(ss),
                MlKemCiphertext::MlKem768(ct),
            ))
        }
        MlKemPublicKey::MlKem1024(pk) => {
            let (ss, ct) = variants::encaps_det_1024(pk, m)?;
            Ok((
                MlKemSharedSecret::from_raw(ss),
                MlKemCiphertext::MlKem1024(ct),
            ))
        }
    }
}

/// Decapsulates a typed [`MlKemCiphertext`] with a matching [`MlKemSecretKey`].
/// Rejects cross-variant pairs fail-closed with [`CryptoError::Malformed`].
pub fn decapsulate_for(
    secret: &MlKemSecretKey,
    ct: &MlKemCiphertext,
) -> Result<MlKemSharedSecret, CryptoError> {
    match (secret, ct) {
        (MlKemSecretKey::MlKem512(sk), MlKemCiphertext::MlKem512(c)) => {
            sk.decapsulate(c).map(MlKemSharedSecret::from_raw)
        }
        (MlKemSecretKey::MlKem768(sk), MlKemCiphertext::MlKem768(c)) => {
            sk.decapsulate(c).map(MlKemSharedSecret::from_raw)
        }
        (MlKemSecretKey::MlKem1024(sk), MlKemCiphertext::MlKem1024(c)) => {
            sk.decapsulate(c).map(MlKemSharedSecret::from_raw)
        }
        _ => Err(CryptoError::Malformed),
    }
}

/// Alias for [`decapsulate_for`].
#[inline]
pub fn decapsulate_variant(
    secret: &MlKemSecretKey,
    ct: &MlKemCiphertext,
) -> Result<MlKemSharedSecret, CryptoError> {
    decapsulate_for(secret, ct)
}
