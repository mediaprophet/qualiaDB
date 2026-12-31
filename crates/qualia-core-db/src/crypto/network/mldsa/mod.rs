//! FIPS 204 ML-DSA-44 / ML-DSA-65 / ML-DSA-87 and HashML-DSA adapters,
//! plus preserved legacy `mldsa` (ML-DSA-65) and `mldsa87` (ML-DSA-87) network modules.

mod dispatch;
pub mod hash_mldsa;
pub mod legacy;
pub mod mldsa87;
mod validation;
pub mod variant;

#[cfg(test)]
mod legacy_tests;
#[cfg(test)]
mod tests;

use crate::crypto::network::errors::CryptoError;

pub use hash_mldsa::{
    HashMlDsaAlg, hash_sign, hash_sign_deterministic, hash_sign_with_seed, hash_verify,
};
pub use legacy::{generate_keypair, sign, verify};
#[allow(deprecated)]
pub use variant::{
    MAX_ML_DSA_CTX_LEN, MlDsaPublicKey, MlDsaSecretKey, MlDsaSignature, MlDsaVariant, keygen,
    keygen_from_seed, sign_deterministic, sign_with_context, sign_with_seed, verify_with_context,
};

/// Variant-parameterized keygen alias returning `Result` (compatibility wrapper).
#[inline]
pub fn generate_keypair_variant(
    variant: MlDsaVariant,
) -> Result<(MlDsaSecretKey, MlDsaPublicKey), CryptoError> {
    keygen(variant)
}

/// Variant-parameterized deterministic seed keygen returning `Result` (compatibility wrapper).
#[inline]
pub fn keygen_from_seed_variant(
    variant: MlDsaVariant,
    xi: &[u8; 32],
) -> Result<(MlDsaSecretKey, MlDsaPublicKey), CryptoError> {
    #[cfg(not(feature = "pqc-ml-dsa-44"))]
    if variant == MlDsaVariant::MlDsa44 {
        return Err(CryptoError::Unsupported);
    }
    #[allow(deprecated)]
    Ok(keygen_from_seed(variant, xi))
}

/// Variant-checked hedged pure signing wrapper.
#[inline]
pub fn sign_variant_with_context(
    variant: MlDsaVariant,
    sk: &MlDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
) -> Result<MlDsaSignature, CryptoError> {
    if sk.variant() != variant {
        return Err(CryptoError::Malformed);
    }
    sign_with_context(sk, message, ctx)
}

/// Variant-checked deterministic pure signing wrapper.
#[inline]
pub fn sign_deterministic_with_context(
    variant: MlDsaVariant,
    sk: &MlDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
) -> Result<MlDsaSignature, CryptoError> {
    if sk.variant() != variant {
        return Err(CryptoError::Malformed);
    }
    sign_deterministic(sk, message, ctx)
}

/// Variant-checked pure verification wrapper.
#[inline]
pub fn verify_variant_with_context(
    variant: MlDsaVariant,
    pk: &MlDsaPublicKey,
    message: &[u8],
    ctx: &[u8],
    sig: &MlDsaSignature,
) -> Result<(), CryptoError> {
    if pk.variant() != variant || sig.variant() != variant {
        return Err(CryptoError::Malformed);
    }
    verify_with_context(pk, message, ctx, sig)
}

/// Variant-checked hedged `HashML-DSA` signing wrapper.
#[inline]
pub fn sign_prehash(
    variant: MlDsaVariant,
    alg: HashMlDsaAlg,
    sk: &MlDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
) -> Result<MlDsaSignature, CryptoError> {
    if sk.variant() != variant {
        return Err(CryptoError::Malformed);
    }
    hash_sign(sk, alg, message, ctx)
}

/// Variant-checked deterministic `HashML-DSA` signing wrapper.
#[inline]
pub fn sign_prehash_deterministic(
    variant: MlDsaVariant,
    alg: HashMlDsaAlg,
    sk: &MlDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
) -> Result<MlDsaSignature, CryptoError> {
    if sk.variant() != variant {
        return Err(CryptoError::Malformed);
    }
    hash_sign_deterministic(sk, alg, message, ctx)
}

/// Variant-checked `HashML-DSA` verification wrapper.
#[inline]
pub fn verify_prehash(
    variant: MlDsaVariant,
    alg: HashMlDsaAlg,
    pk: &MlDsaPublicKey,
    message: &[u8],
    ctx: &[u8],
    sig: &MlDsaSignature,
) -> Result<(), CryptoError> {
    if pk.variant() != variant || sig.variant() != variant {
        return Err(CryptoError::Malformed);
    }
    hash_verify(pk, alg, message, ctx, sig)
}

/// Alias for [`hash_sign_deterministic`].
#[inline]
pub fn sign_hash_deterministic(
    sk: &MlDsaSecretKey,
    alg: HashMlDsaAlg,
    message: &[u8],
    ctx: &[u8],
) -> Result<MlDsaSignature, CryptoError> {
    hash_sign_deterministic(sk, alg, message, ctx)
}

/// Alias for [`hash_verify`].
#[inline]
pub fn verify_hash(
    pk: &MlDsaPublicKey,
    alg: HashMlDsaAlg,
    message: &[u8],
    ctx: &[u8],
    sig: &MlDsaSignature,
) -> Result<(), CryptoError> {
    hash_verify(pk, alg, message, ctx, sig)
}

/// Pure ML-DSA signing with explicit `rnd` returning raw signature bytes (KAT wrapper).
#[inline]
pub fn sign_pure_with_rnd(
    sk: &MlDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
    rnd: &[u8; 32],
) -> Result<Vec<u8>, CryptoError> {
    Ok(sign_with_seed(sk, message, ctx, rnd)?.as_bytes().to_vec())
}

/// `HashML-DSA` signing with explicit `rnd` returning raw signature bytes (KAT wrapper).
#[inline]
pub fn sign_hash_ml_dsa_with_rnd(
    sk: &MlDsaSecretKey,
    alg: HashMlDsaAlg,
    message: &[u8],
    ctx: &[u8],
    rnd: &[u8; 32],
) -> Result<Vec<u8>, CryptoError> {
    Ok(hash_sign_with_seed(sk, alg, message, ctx, rnd)?.as_bytes().to_vec())
}

/// Pure ML-DSA verification from raw signature slice.
#[inline]
pub fn verify_pure(
    pk: &MlDsaPublicKey,
    message: &[u8],
    ctx: &[u8],
    sig: &[u8],
) -> Result<(), CryptoError> {
    let parsed_sig = MlDsaSignature::try_from_slice(pk.variant(), sig)?;
    verify_with_context(pk, message, ctx, &parsed_sig)
}

/// `HashML-DSA` verification from raw signature slice.
#[inline]
pub fn verify_hash_ml_dsa(
    pk: &MlDsaPublicKey,
    alg: HashMlDsaAlg,
    message: &[u8],
    ctx: &[u8],
    sig: &[u8],
) -> Result<(), CryptoError> {
    let parsed_sig = MlDsaSignature::try_from_slice(pk.variant(), sig)?;
    hash_verify(pk, alg, message, ctx, &parsed_sig)
}
