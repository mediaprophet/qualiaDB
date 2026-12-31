//! FIPS 205 (SLH-DSA) pure + HashSLH-DSA signing, verification, and KAT hooks.

use super::super::errors::CryptoError;
#[cfg(feature = "pqc-slh-dsa")]
use super::dispatch::{
    sign_hash_default, sign_hash_with_rng, sign_pure_default, sign_pure_with_rng, sign_raw_kat,
    verify_hash_slice, verify_pure_slice, verify_raw_kat,
};
use super::keys::{
    SlhDsaPublicKey, SlhDsaSecretKey, SlhDsaSignature, SLH_DSA_MAX_CTX_LEN,
};
use super::variant::{HashSlhDsaAlg, SlhDsaVariant};

#[inline]
fn validate_ctx(ctx: &[u8]) -> Result<(), CryptoError> {
    if ctx.len() > SLH_DSA_MAX_CTX_LEN {
        return Err(CryptoError::Range);
    }
    Ok(())
}

#[inline]
fn is_all_zero(bytes: &[u8]) -> bool {
    use subtle::ConstantTimeEq;
    let acc = bytes.iter().fold(0u8, |acc, &b| acc | b);
    bool::from(acc.ct_eq(&0u8))
}

#[inline]
fn check_variant_match(expected: SlhDsaVariant, actual: SlhDsaVariant) -> Result<(), CryptoError> {
    if expected != actual {
        return Err(CryptoError::Malformed);
    }
    Ok(())
}

/// Pure SLH-DSA hedged signing (`ctx.len() <= 255`).
pub fn sign(
    variant: SlhDsaVariant,
    sk: &SlhDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
) -> Result<SlhDsaSignature, CryptoError> {
    check_variant_match(variant, sk.variant())?;
    sign_hedged(sk, message, ctx)
}

/// Pure SLH-DSA hedged signing using the secret key's variant.
pub fn sign_hedged(
    sk: &SlhDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
) -> Result<SlhDsaSignature, CryptoError> {
    sign_with_mode(sk, message, ctx, true)
}

/// Pure SLH-DSA deterministic signing (`hedged = false`, `ctx.len() <= 255`).
pub fn sign_deterministic(
    variant: SlhDsaVariant,
    sk: &SlhDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
) -> Result<SlhDsaSignature, CryptoError> {
    check_variant_match(variant, sk.variant())?;
    sign_with_mode(sk, message, ctx, false)
}

/// Pure SLH-DSA signing with explicit `hedged` toggle.
pub fn sign_with_mode(
    sk: &SlhDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
    hedged: bool,
) -> Result<SlhDsaSignature, CryptoError> {
    let mut out = vec![0u8; sk.variant.sig_len()];
    let written = sign_into(sk, message, ctx, hedged, &mut out)?;
    debug_assert_eq!(written, out.len());
    Ok(SlhDsaSignature {
        variant: sk.variant,
        bytes: out,
    })
}

/// Caller-buffered pure SLH-DSA signing into `out`.
pub fn sign_into(
    sk: &SlhDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
    hedged: bool,
    out: &mut [u8],
) -> Result<usize, CryptoError> {
    validate_ctx(ctx)?;
    if is_all_zero(sk.as_bytes()) {
        return Err(CryptoError::Malformed);
    }
    let sig_len = sk.variant.sig_len();
    if out.len() < sig_len {
        return Err(CryptoError::Capacity);
    }
    #[cfg(feature = "pqc-slh-dsa")]
    {
        with_slh_variant!(sk.variant, m => {
            sign_pure_default::<m::PrivateKey, { m::SK_LEN }, { m::SIG_LEN }>(
                sk.as_bytes(),
                message,
                ctx,
                hedged,
                out,
            )?;
        });
        Ok(sig_len)
    }
    #[cfg(not(feature = "pqc-slh-dsa"))]
    {
        let _ = (message, hedged, sig_len);
        Err(CryptoError::Unsupported)
    }
}

/// Pure SLH-DSA KAT signing with explicit `addrnd` of length `sk.variant().n()`.
pub fn sign_with_addrnd(
    sk: &SlhDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
    addrnd: &[u8],
) -> Result<SlhDsaSignature, CryptoError> {
    validate_ctx(ctx)?;
    if is_all_zero(sk.as_bytes()) {
        return Err(CryptoError::Malformed);
    }
    if addrnd.len() != sk.variant.n() {
        return Err(CryptoError::Range);
    }
    #[cfg(feature = "pqc-slh-dsa")]
    {
        let mut out = vec![0u8; sk.variant.sig_len()];
        with_slh_variant!(sk.variant, m => {
            sign_pure_with_rng::<m::PrivateKey, { m::SK_LEN }, { m::SIG_LEN }>(
                sk.as_bytes(),
                message,
                ctx,
                addrnd,
                &mut out,
            )?;
        });
        Ok(SlhDsaSignature {
            variant: sk.variant,
            bytes: out,
        })
    }
    #[cfg(not(feature = "pqc-slh-dsa"))]
    {
        let _ = message;
        Err(CryptoError::Unsupported)
    }
}

/// Verifies a pure SLH-DSA signature fail-closed against `variant`.
pub fn verify(
    variant: SlhDsaVariant,
    pk: &SlhDsaPublicKey,
    message: &[u8],
    ctx: &[u8],
    sig: &SlhDsaSignature,
) -> Result<(), CryptoError> {
    check_variant_match(variant, pk.variant())?;
    check_variant_match(variant, sig.variant())?;
    verify_slice(pk, message, ctx, sig.as_bytes())
}

/// Verifies a pure SLH-DSA signature slice fail-closed.
pub fn verify_slice(
    pk: &SlhDsaPublicKey,
    message: &[u8],
    ctx: &[u8],
    sig: &[u8],
) -> Result<(), CryptoError> {
    validate_ctx(ctx)?;
    let expected = pk.variant.sig_len();
    if sig.len() < expected {
        return Err(CryptoError::Truncated);
    }
    if sig.len() > expected {
        return Err(CryptoError::Malformed);
    }
    #[cfg(feature = "pqc-slh-dsa")]
    {
        let ok = with_slh_variant!(pk.variant, m => {
            verify_pure_slice::<m::PublicKey, { m::PK_LEN }, { m::SIG_LEN }>(
                pk.as_bytes(),
                message,
                ctx,
                sig,
            )?
        });
        if ok {
            Ok(())
        } else {
            Err(CryptoError::Unauthorized)
        }
    }
    #[cfg(not(feature = "pqc-slh-dsa"))]
    {
        let _ = message;
        Err(CryptoError::Unsupported)
    }
}

/// Parses raw public key and signature slices and verifies pure SLH-DSA fail-closed.
pub fn verify_pure(
    variant: SlhDsaVariant,
    pk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    sig_bytes: &[u8],
) -> Result<(), CryptoError> {
    let pk = SlhDsaPublicKey::try_from_slice(variant, pk_bytes)?;
    verify_slice(&pk, message, ctx, sig_bytes)
}

/// `HashSLH-DSA` hedged signing (`ctx.len() <= 255`).
pub fn sign_prehash(
    variant: SlhDsaVariant,
    alg: HashSlhDsaAlg,
    sk: &SlhDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
) -> Result<SlhDsaSignature, CryptoError> {
    check_variant_match(variant, sk.variant())?;
    hash_sign(sk, message, ctx, alg, true)
}

/// `HashSLH-DSA` deterministic signing (`hedged = false`, `ctx.len() <= 255`).
pub fn sign_prehash_deterministic(
    variant: SlhDsaVariant,
    alg: HashSlhDsaAlg,
    sk: &SlhDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
) -> Result<SlhDsaSignature, CryptoError> {
    check_variant_match(variant, sk.variant())?;
    hash_sign(sk, message, ctx, alg, false)
}

/// `HashSLH-DSA` signing with explicit `hedged` toggle.
pub fn hash_sign(
    sk: &SlhDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
    alg: HashSlhDsaAlg,
    hedged: bool,
) -> Result<SlhDsaSignature, CryptoError> {
    let mut out = vec![0u8; sk.variant.sig_len()];
    let written = hash_sign_into(sk, message, ctx, alg, hedged, &mut out)?;
    debug_assert_eq!(written, out.len());
    Ok(SlhDsaSignature {
        variant: sk.variant,
        bytes: out,
    })
}

/// Deterministic `HashSLH-DSA` signing (`hedged = false`).
pub fn hash_sign_deterministic(
    sk: &SlhDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
    alg: HashSlhDsaAlg,
) -> Result<SlhDsaSignature, CryptoError> {
    hash_sign(sk, message, ctx, alg, false)
}

/// Caller-buffered `HashSLH-DSA` signing into `out`.
pub fn hash_sign_into(
    sk: &SlhDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
    alg: HashSlhDsaAlg,
    hedged: bool,
    out: &mut [u8],
) -> Result<usize, CryptoError> {
    validate_ctx(ctx)?;
    if is_all_zero(sk.as_bytes()) {
        return Err(CryptoError::Malformed);
    }
    let sig_len = sk.variant.sig_len();
    if out.len() < sig_len {
        return Err(CryptoError::Capacity);
    }
    #[cfg(feature = "pqc-slh-dsa")]
    {
        let ph = alg.to_fips205();
        with_slh_variant!(sk.variant, m => {
            sign_hash_default::<m::PrivateKey, { m::SK_LEN }, { m::SIG_LEN }>(
                sk.as_bytes(),
                message,
                ctx,
                &ph,
                hedged,
                out,
            )?;
        });
        Ok(sig_len)
    }
    #[cfg(not(feature = "pqc-slh-dsa"))]
    {
        let _ = (message, alg, hedged, sig_len);
        Err(CryptoError::Unsupported)
    }
}

/// `HashSLH-DSA` KAT signing with explicit `addrnd` of length `sk.variant().n()`.
pub fn hash_sign_with_addrnd(
    sk: &SlhDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
    alg: HashSlhDsaAlg,
    addrnd: &[u8],
) -> Result<SlhDsaSignature, CryptoError> {
    validate_ctx(ctx)?;
    if is_all_zero(sk.as_bytes()) {
        return Err(CryptoError::Malformed);
    }
    if addrnd.len() != sk.variant.n() {
        return Err(CryptoError::Range);
    }
    #[cfg(feature = "pqc-slh-dsa")]
    {
        let ph = alg.to_fips205();
        let mut out = vec![0u8; sk.variant.sig_len()];
        with_slh_variant!(sk.variant, m => {
            sign_hash_with_rng::<m::PrivateKey, { m::SK_LEN }, { m::SIG_LEN }>(
                sk.as_bytes(),
                message,
                ctx,
                &ph,
                addrnd,
                &mut out,
            )?;
        });
        Ok(SlhDsaSignature {
            variant: sk.variant,
            bytes: out,
        })
    }
    #[cfg(not(feature = "pqc-slh-dsa"))]
    {
        let _ = (message, alg);
        Err(CryptoError::Unsupported)
    }
}

/// Verifies a `HashSLH-DSA` signature fail-closed against `variant`.
pub fn verify_prehash(
    variant: SlhDsaVariant,
    alg: HashSlhDsaAlg,
    pk: &SlhDsaPublicKey,
    message: &[u8],
    ctx: &[u8],
    sig: &SlhDsaSignature,
) -> Result<(), CryptoError> {
    check_variant_match(variant, pk.variant())?;
    check_variant_match(variant, sig.variant())?;
    hash_verify_slice(pk, message, ctx, alg, sig.as_bytes())
}

/// Verifies a `HashSLH-DSA` signature using the public key's variant.
pub fn hash_verify(
    pk: &SlhDsaPublicKey,
    message: &[u8],
    ctx: &[u8],
    alg: HashSlhDsaAlg,
    sig: &SlhDsaSignature,
) -> Result<(), CryptoError> {
    check_variant_match(pk.variant(), sig.variant())?;
    hash_verify_slice(pk, message, ctx, alg, sig.as_bytes())
}

/// Verifies a `HashSLH-DSA` signature slice fail-closed.
pub fn hash_verify_slice(
    pk: &SlhDsaPublicKey,
    message: &[u8],
    ctx: &[u8],
    alg: HashSlhDsaAlg,
    sig: &[u8],
) -> Result<(), CryptoError> {
    validate_ctx(ctx)?;
    let expected = pk.variant.sig_len();
    if sig.len() < expected {
        return Err(CryptoError::Truncated);
    }
    if sig.len() > expected {
        return Err(CryptoError::Malformed);
    }
    #[cfg(feature = "pqc-slh-dsa")]
    {
        let ph = alg.to_fips205();
        let ok = with_slh_variant!(pk.variant, m => {
            verify_hash_slice::<m::PublicKey, { m::PK_LEN }, { m::SIG_LEN }>(
                pk.as_bytes(),
                message,
                ctx,
                &ph,
                sig,
            )?
        });
        if ok {
            Ok(())
        } else {
            Err(CryptoError::Unauthorized)
        }
    }
    #[cfg(not(feature = "pqc-slh-dsa"))]
    {
        let _ = (message, alg);
        Err(CryptoError::Unsupported)
    }
}

/// Raw internal FIPS 205 Algorithm 19 signing for ACVP internal-interface KATs.
pub fn raw_sign_for_kat(
    sk: &SlhDsaSecretKey,
    m: &[u8],
    addrnd: Option<&[u8]>,
) -> Result<SlhDsaSignature, CryptoError> {
    if is_all_zero(sk.as_bytes()) {
        return Err(CryptoError::Malformed);
    }
    if let Some(r) = addrnd {
        if r.len() != sk.variant.n() {
            return Err(CryptoError::Range);
        }
    }
    #[cfg(feature = "pqc-slh-dsa")]
    {
        let mut out = vec![0u8; sk.variant.sig_len()];
        with_slh_variant!(sk.variant, m_mod => {
            sign_raw_kat::<m_mod::PrivateKey, { m_mod::SK_LEN }, { m_mod::SIG_LEN }>(
                sk.as_bytes(),
                m,
                addrnd,
                &mut out,
            )?;
        });
        Ok(SlhDsaSignature {
            variant: sk.variant,
            bytes: out,
        })
    }
    #[cfg(not(feature = "pqc-slh-dsa"))]
    {
        let _ = m;
        Err(CryptoError::Unsupported)
    }
}

/// Raw internal FIPS 205 Algorithm 20 verification for ACVP internal-interface KATs.
pub fn raw_verify_for_kat(
    pk: &SlhDsaPublicKey,
    m: &[u8],
    sig: &[u8],
) -> Result<(), CryptoError> {
    let expected = pk.variant.sig_len();
    if sig.len() < expected {
        return Err(CryptoError::Truncated);
    }
    if sig.len() > expected {
        return Err(CryptoError::Malformed);
    }
    #[cfg(feature = "pqc-slh-dsa")]
    {
        let ok = with_slh_variant!(pk.variant, m_mod => {
            verify_raw_kat::<m_mod::PublicKey, { m_mod::PK_LEN }, { m_mod::SIG_LEN }>(
                pk.as_bytes(),
                m,
                sig,
            )?
        });
        if ok {
            Ok(())
        } else {
            Err(CryptoError::Unauthorized)
        }
    }
    #[cfg(not(feature = "pqc-slh-dsa"))]
    {
        let _ = m;
        Err(CryptoError::Unsupported)
    }
}
