//! Per-variant `#[inline(never)]` FIPS 204 dispatch helpers.
//!
//! Isolating each parameter set into its own non-inlined stack frame prevents
//! unoptimized debug builds from reserving stack frames for all three ML-DSA
//! variants simultaneously in a caller's frame (avoiding 1 MiB Windows stack overflows).

use fips204::traits::{KeyGen, SerDes, Signer, Verifier};
#[cfg(feature = "pqc-ml-dsa-44")]
use fips204::ml_dsa_44;
use fips204::{Ph, ml_dsa_65, ml_dsa_87};
use zeroize::Zeroizing;

use crate::crypto::network::errors::CryptoError;
#[cfg(feature = "pqc-ml-dsa-44")]
use crate::crypto::network::types::{ML_DSA_44_PK_LEN, ML_DSA_44_SIG_LEN, ML_DSA_44_SK_LEN};
use crate::crypto::network::types::{
    ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN, ML_DSA_65_SK_LEN, ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN,
    ML_DSA_87_SK_LEN,
};

#[inline(never)]
pub(super) fn validate_sk_bytes<P, const SK_LEN: usize>(bytes: &[u8]) -> Result<(), CryptoError>
where
    P: SerDes<ByteArray = [u8; SK_LEN]>,
{
    let mut arr = Zeroizing::new([0u8; SK_LEN]);
    arr.copy_from_slice(bytes);
    let _sk = P::try_from_bytes(*arr).map_err(|_| CryptoError::Malformed)?;
    Ok(())
}

#[inline(never)]
pub(super) fn derive_pk<P, PK, const SK_LEN: usize, const PK_LEN: usize>(
    sk_bytes: &[u8],
    pk_out: &mut [u8],
) -> Result<(), CryptoError>
where
    P: SerDes<ByteArray = [u8; SK_LEN]> + Signer<PublicKey = PK>,
    PK: SerDes<ByteArray = [u8; PK_LEN]>,
{
    let mut arr = Zeroizing::new([0u8; SK_LEN]);
    arr.copy_from_slice(sk_bytes);
    let sk = P::try_from_bytes(*arr).map_err(|_| CryptoError::Malformed)?;
    let pk_raw = sk.get_public_key().into_bytes();
    pk_out.copy_from_slice(&pk_raw);
    Ok(())
}

#[inline(never)]
pub(super) fn validate_pk_bytes<PK, const PK_LEN: usize>(bytes: &[u8]) -> Result<(), CryptoError>
where
    PK: SerDes<ByteArray = [u8; PK_LEN]>,
{
    let mut arr = [0u8; PK_LEN];
    arr.copy_from_slice(bytes);
    let _pk = PK::try_from_bytes(arr).map_err(|_| CryptoError::Malformed)?;
    Ok(())
}

#[inline(never)]
pub(super) fn keygen_seed<KG, PK, SK, const PK_LEN: usize, const SK_LEN: usize>(
    xi: &[u8; 32],
    sk_out: &mut [u8],
    pk_out: &mut [u8],
) where
    KG: KeyGen<PublicKey = PK, PrivateKey = SK>,
    PK: SerDes<ByteArray = [u8; PK_LEN]>,
    SK: SerDes<ByteArray = [u8; SK_LEN]>,
{
    let (pk, sk) = KG::keygen_from_seed(xi);
    let sk_bytes = Zeroizing::new(sk.into_bytes());
    let pk_bytes = pk.into_bytes();
    sk_out.copy_from_slice(&*sk_bytes);
    pk_out.copy_from_slice(&pk_bytes);
}

#[inline(never)]
pub(super) fn sign_pure_os<P, const SK_LEN: usize, const SIG_LEN: usize>(
    sk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    sig_out: &mut [u8],
) -> Result<(), CryptoError>
where
    P: SerDes<ByteArray = [u8; SK_LEN]> + Signer<Signature = [u8; SIG_LEN]>,
{
    let arr = Zeroizing::new(<[u8; SK_LEN]>::try_from(sk_bytes).map_err(|_| CryptoError::Malformed)?);
    let parsed = P::try_from_bytes(*arr).map_err(|_| CryptoError::Malformed)?;
    let sig = parsed
        .try_sign(message, ctx)
        .map_err(|_| CryptoError::CryptoFailure)?;
    sig_out.copy_from_slice(&sig);
    Ok(())
}

#[inline(never)]
pub(super) fn sign_pure_seed<P, const SK_LEN: usize, const SIG_LEN: usize>(
    sk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    rnd: &[u8; 32],
    sig_out: &mut [u8],
) -> Result<(), CryptoError>
where
    P: SerDes<ByteArray = [u8; SK_LEN]> + Signer<Signature = [u8; SIG_LEN]>,
{
    let arr = Zeroizing::new(<[u8; SK_LEN]>::try_from(sk_bytes).map_err(|_| CryptoError::Malformed)?);
    let parsed = P::try_from_bytes(*arr).map_err(|_| CryptoError::Malformed)?;
    let sig = parsed
        .try_sign_with_seed(rnd, message, ctx)
        .map_err(|_| CryptoError::CryptoFailure)?;
    sig_out.copy_from_slice(&sig);
    Ok(())
}

#[inline(never)]
pub(super) fn verify_pure<PK, const PK_LEN: usize, const SIG_LEN: usize>(
    pk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    sig_bytes: &[u8],
) -> Result<bool, CryptoError>
where
    PK: SerDes<ByteArray = [u8; PK_LEN]> + Verifier<Signature = [u8; SIG_LEN]>,
{
    let pk_arr = <[u8; PK_LEN]>::try_from(pk_bytes).map_err(|_| CryptoError::Malformed)?;
    let sig_arr = <[u8; SIG_LEN]>::try_from(sig_bytes).map_err(|_| CryptoError::Malformed)?;
    let parsed = PK::try_from_bytes(pk_arr).map_err(|_| CryptoError::Malformed)?;
    Ok(parsed.verify(message, &sig_arr, ctx))
}

#[inline(never)]
pub(super) fn sign_hash_os<P, const SK_LEN: usize, const SIG_LEN: usize>(
    sk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    ph: &Ph,
    sig_out: &mut [u8],
) -> Result<(), CryptoError>
where
    P: SerDes<ByteArray = [u8; SK_LEN]> + Signer<Signature = [u8; SIG_LEN]>,
{
    let arr = Zeroizing::new(<[u8; SK_LEN]>::try_from(sk_bytes).map_err(|_| CryptoError::Malformed)?);
    let parsed = P::try_from_bytes(*arr).map_err(|_| CryptoError::Malformed)?;
    let sig = parsed
        .try_hash_sign(message, ctx, ph)
        .map_err(|_| CryptoError::CryptoFailure)?;
    sig_out.copy_from_slice(&sig);
    Ok(())
}

#[inline(never)]
pub(super) fn sign_hash_seed<P, const SK_LEN: usize, const SIG_LEN: usize>(
    sk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    ph: &Ph,
    rnd: &[u8; 32],
    sig_out: &mut [u8],
) -> Result<(), CryptoError>
where
    P: SerDes<ByteArray = [u8; SK_LEN]> + Signer<Signature = [u8; SIG_LEN]>,
{
    let arr = Zeroizing::new(<[u8; SK_LEN]>::try_from(sk_bytes).map_err(|_| CryptoError::Malformed)?);
    let parsed = P::try_from_bytes(*arr).map_err(|_| CryptoError::Malformed)?;
    let sig = parsed
        .try_hash_sign_with_seed(rnd, message, ctx, ph)
        .map_err(|_| CryptoError::CryptoFailure)?;
    sig_out.copy_from_slice(&sig);
    Ok(())
}

#[inline(never)]
pub(super) fn verify_hash_ph<PK, const PK_LEN: usize, const SIG_LEN: usize>(
    pk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    ph: &Ph,
    sig_bytes: &[u8],
) -> Result<bool, CryptoError>
where
    PK: SerDes<ByteArray = [u8; PK_LEN]> + Verifier<Signature = [u8; SIG_LEN]>,
{
    let pk_arr = <[u8; PK_LEN]>::try_from(pk_bytes).map_err(|_| CryptoError::Malformed)?;
    let sig_arr = <[u8; SIG_LEN]>::try_from(sig_bytes).map_err(|_| CryptoError::Malformed)?;
    let parsed = PK::try_from_bytes(pk_arr).map_err(|_| CryptoError::Malformed)?;
    Ok(parsed.hash_verify(message, &sig_arr, ctx, ph))
}

#[cfg(feature = "pqc-ml-dsa-44")]
#[inline(never)]
pub(super) fn sign_shake256_44(
    sk_bytes: &[u8],
    m_prime: &[u8],
    rnd: &[u8; 32],
    sig_out: &mut [u8],
) -> Result<(), CryptoError> {
    let arr = Zeroizing::new(<[u8; ML_DSA_44_SK_LEN]>::try_from(sk_bytes).map_err(|_| CryptoError::Malformed)?);
    let parsed = ml_dsa_44::PrivateKey::try_from_bytes(*arr).map_err(|_| CryptoError::Malformed)?;
    #[allow(deprecated)]
    let sig = ml_dsa_44::_internal_sign(&parsed, m_prime, &[], *rnd)
        .map_err(|_| CryptoError::CryptoFailure)?;
    sig_out.copy_from_slice(&sig);
    Ok(())
}

#[inline(never)]
pub(super) fn sign_shake256_65(
    sk_bytes: &[u8],
    m_prime: &[u8],
    rnd: &[u8; 32],
    sig_out: &mut [u8],
) -> Result<(), CryptoError> {
    let arr = Zeroizing::new(<[u8; ML_DSA_65_SK_LEN]>::try_from(sk_bytes).map_err(|_| CryptoError::Malformed)?);
    let parsed = ml_dsa_65::PrivateKey::try_from_bytes(*arr).map_err(|_| CryptoError::Malformed)?;
    #[allow(deprecated)]
    let sig = ml_dsa_65::_internal_sign(&parsed, m_prime, &[], *rnd)
        .map_err(|_| CryptoError::CryptoFailure)?;
    sig_out.copy_from_slice(&sig);
    Ok(())
}

#[inline(never)]
pub(super) fn sign_shake256_87(
    sk_bytes: &[u8],
    m_prime: &[u8],
    rnd: &[u8; 32],
    sig_out: &mut [u8],
) -> Result<(), CryptoError> {
    let arr = Zeroizing::new(<[u8; ML_DSA_87_SK_LEN]>::try_from(sk_bytes).map_err(|_| CryptoError::Malformed)?);
    let parsed = ml_dsa_87::PrivateKey::try_from_bytes(*arr).map_err(|_| CryptoError::Malformed)?;
    #[allow(deprecated)]
    let sig = ml_dsa_87::_internal_sign(&parsed, m_prime, &[], *rnd)
        .map_err(|_| CryptoError::CryptoFailure)?;
    sig_out.copy_from_slice(&sig);
    Ok(())
}

#[cfg(feature = "pqc-ml-dsa-44")]
#[inline(never)]
pub(super) fn verify_shake256_44(
    pk_bytes: &[u8],
    m_prime: &[u8],
    sig_bytes: &[u8],
) -> Result<bool, CryptoError> {
    let pk_arr = <[u8; ML_DSA_44_PK_LEN]>::try_from(pk_bytes).map_err(|_| CryptoError::Malformed)?;
    let sig_arr = <[u8; ML_DSA_44_SIG_LEN]>::try_from(sig_bytes).map_err(|_| CryptoError::Malformed)?;
    let parsed = ml_dsa_44::PublicKey::try_from_bytes(pk_arr).map_err(|_| CryptoError::Malformed)?;
    #[allow(deprecated)]
    Ok(ml_dsa_44::_internal_verify(&parsed, m_prime, &sig_arr, &[]))
}

#[inline(never)]
pub(super) fn verify_shake256_65(
    pk_bytes: &[u8],
    m_prime: &[u8],
    sig_bytes: &[u8],
) -> Result<bool, CryptoError> {
    let pk_arr = <[u8; ML_DSA_65_PK_LEN]>::try_from(pk_bytes).map_err(|_| CryptoError::Malformed)?;
    let sig_arr = <[u8; ML_DSA_65_SIG_LEN]>::try_from(sig_bytes).map_err(|_| CryptoError::Malformed)?;
    let parsed = ml_dsa_65::PublicKey::try_from_bytes(pk_arr).map_err(|_| CryptoError::Malformed)?;
    #[allow(deprecated)]
    Ok(ml_dsa_65::_internal_verify(&parsed, m_prime, &sig_arr, &[]))
}

#[inline(never)]
pub(super) fn verify_shake256_87(
    pk_bytes: &[u8],
    m_prime: &[u8],
    sig_bytes: &[u8],
) -> Result<bool, CryptoError> {
    let pk_arr = <[u8; ML_DSA_87_PK_LEN]>::try_from(pk_bytes).map_err(|_| CryptoError::Malformed)?;
    let sig_arr = <[u8; ML_DSA_87_SIG_LEN]>::try_from(sig_bytes).map_err(|_| CryptoError::Malformed)?;
    let parsed = ml_dsa_87::PublicKey::try_from_bytes(pk_arr).map_err(|_| CryptoError::Malformed)?;
    #[allow(deprecated)]
    Ok(ml_dsa_87::_internal_verify(&parsed, m_prime, &sig_arr, &[]))
}
