//! Per-variant `#[inline(never)]` FIPS 205 dispatch helpers.
//!
//! Isolating each parameter set into its own non-inlined stack frame prevents
//! debug builds from reserving stack slots for all 12 `SIG_LEN` arrays (up to
//! 49,856 bytes each) simultaneously in the caller's frame.

use core::num::NonZeroU32;

use fips205::traits::{SerDes, Signer, Verifier};
use fips205::Ph;
use zeroize::Zeroizing;

use super::super::errors::CryptoError;

struct SeededAddrndRng<'a> {
    addrnd: &'a [u8],
    used: bool,
}

impl fips204::RngCore for SeededAddrndRng<'_> {
    fn next_u32(&mut self) -> u32 {
        0
    }

    fn next_u64(&mut self) -> u64 {
        0
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        if self.try_fill_bytes(dest).is_err() {
            dest.fill(0);
        }
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), fips204::RngError> {
        if self.used || dest.len() != self.addrnd.len() {
            return Err(fips204::RngError::from(
                NonZeroU32::new(1).expect("1 is non-zero"),
            ));
        }
        dest.copy_from_slice(self.addrnd);
        self.used = true;
        Ok(())
    }
}

impl fips204::CryptoRng for SeededAddrndRng<'_> {}

#[inline(never)]
pub(super) fn sign_pure_default<P, const SK_LEN: usize, const SIG_LEN: usize>(
    sk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    hedged: bool,
    out: &mut [u8],
) -> Result<(), CryptoError>
where
    P: SerDes<ByteArray = [u8; SK_LEN]> + Signer<Signature = [u8; SIG_LEN]>,
{
    let mut sk_arr = Zeroizing::new([0u8; SK_LEN]);
    sk_arr.copy_from_slice(sk_bytes);
    let priv_k = P::try_from_bytes(&*sk_arr).map_err(|_| CryptoError::CryptoFailure)?;
    let sig = priv_k
        .try_sign(message, ctx, hedged)
        .map_err(|_| CryptoError::CryptoFailure)?;
    out[..SIG_LEN].copy_from_slice(&sig);
    Ok(())
}

#[inline(never)]
pub(super) fn sign_pure_with_rng<P, const SK_LEN: usize, const SIG_LEN: usize>(
    sk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    addrnd: &[u8],
    out: &mut [u8],
) -> Result<(), CryptoError>
where
    P: SerDes<ByteArray = [u8; SK_LEN]> + Signer<Signature = [u8; SIG_LEN]>,
{
    let mut rng = SeededAddrndRng {
        addrnd,
        used: false,
    };
    let mut sk_arr = Zeroizing::new([0u8; SK_LEN]);
    sk_arr.copy_from_slice(sk_bytes);
    let priv_k = P::try_from_bytes(&*sk_arr).map_err(|_| CryptoError::CryptoFailure)?;
    let sig = priv_k
        .try_sign_with_rng(&mut rng, message, ctx, true)
        .map_err(|_| CryptoError::CryptoFailure)?;
    out[..SIG_LEN].copy_from_slice(&sig);
    Ok(())
}

#[inline(never)]
pub(super) fn verify_pure_slice<K, const PK_LEN: usize, const SIG_LEN: usize>(
    pk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    sig: &[u8],
) -> Result<bool, CryptoError>
where
    K: SerDes<ByteArray = [u8; PK_LEN]> + Verifier<Signature = [u8; SIG_LEN]>,
{
    let mut pk_arr = [0u8; PK_LEN];
    pk_arr.copy_from_slice(pk_bytes);
    let pub_k = K::try_from_bytes(&pk_arr).map_err(|_| CryptoError::CryptoFailure)?;
    let sig_arr: &[u8; SIG_LEN] = sig.try_into().map_err(|_| CryptoError::Malformed)?;
    Ok(pub_k.verify(message, sig_arr, ctx))
}

#[inline(never)]
pub(super) fn sign_hash_default<P, const SK_LEN: usize, const SIG_LEN: usize>(
    sk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    ph: &Ph,
    hedged: bool,
    out: &mut [u8],
) -> Result<(), CryptoError>
where
    P: SerDes<ByteArray = [u8; SK_LEN]> + Signer<Signature = [u8; SIG_LEN]>,
{
    let mut sk_arr = Zeroizing::new([0u8; SK_LEN]);
    sk_arr.copy_from_slice(sk_bytes);
    let priv_k = P::try_from_bytes(&*sk_arr).map_err(|_| CryptoError::CryptoFailure)?;
    let sig = priv_k
        .try_hash_sign(message, ctx, ph, hedged)
        .map_err(|_| CryptoError::CryptoFailure)?;
    out[..SIG_LEN].copy_from_slice(&sig);
    Ok(())
}

#[inline(never)]
pub(super) fn sign_hash_with_rng<P, const SK_LEN: usize, const SIG_LEN: usize>(
    sk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    ph: &Ph,
    addrnd: &[u8],
    out: &mut [u8],
) -> Result<(), CryptoError>
where
    P: SerDes<ByteArray = [u8; SK_LEN]> + Signer<Signature = [u8; SIG_LEN]>,
{
    let mut rng = SeededAddrndRng {
        addrnd,
        used: false,
    };
    let mut sk_arr = Zeroizing::new([0u8; SK_LEN]);
    sk_arr.copy_from_slice(sk_bytes);
    let priv_k = P::try_from_bytes(&*sk_arr).map_err(|_| CryptoError::CryptoFailure)?;
    let sig = priv_k
        .try_hash_sign_with_rng(&mut rng, message, ctx, ph, true)
        .map_err(|_| CryptoError::CryptoFailure)?;
    out[..SIG_LEN].copy_from_slice(&sig);
    Ok(())
}

#[inline(never)]
pub(super) fn verify_hash_slice<K, const PK_LEN: usize, const SIG_LEN: usize>(
    pk_bytes: &[u8],
    message: &[u8],
    ctx: &[u8],
    ph: &Ph,
    sig: &[u8],
) -> Result<bool, CryptoError>
where
    K: SerDes<ByteArray = [u8; PK_LEN]> + Verifier<Signature = [u8; SIG_LEN]>,
{
    let mut pk_arr = [0u8; PK_LEN];
    pk_arr.copy_from_slice(pk_bytes);
    let pub_k = K::try_from_bytes(&pk_arr).map_err(|_| CryptoError::CryptoFailure)?;
    let sig_arr: &[u8; SIG_LEN] = sig.try_into().map_err(|_| CryptoError::Malformed)?;
    Ok(pub_k.hash_verify(message, sig_arr, ctx, ph))
}

#[allow(deprecated)]
#[inline(never)]
pub(super) fn sign_raw_kat<P, const SK_LEN: usize, const SIG_LEN: usize>(
    sk_bytes: &[u8],
    m: &[u8],
    addrnd: Option<&[u8]>,
    out: &mut [u8],
) -> Result<(), CryptoError>
where
    P: SerDes<ByteArray = [u8; SK_LEN]> + Signer<Signature = [u8; SIG_LEN]>,
{
    let (hedged, mut rng) = match addrnd {
        Some(r) => (true, SeededAddrndRng { addrnd: r, used: false }),
        None => (false, SeededAddrndRng { addrnd: &[], used: true }),
    };
    let mut sk_arr = Zeroizing::new([0u8; SK_LEN]);
    sk_arr.copy_from_slice(sk_bytes);
    let priv_k = P::try_from_bytes(&*sk_arr).map_err(|_| CryptoError::CryptoFailure)?;
    let sig = priv_k
        ._test_only_raw_sign(&mut rng, m, hedged)
        .map_err(|_| CryptoError::CryptoFailure)?;
    out[..SIG_LEN].copy_from_slice(&sig);
    Ok(())
}

#[allow(deprecated)]
#[inline(never)]
pub(super) fn verify_raw_kat<K, const PK_LEN: usize, const SIG_LEN: usize>(
    pk_bytes: &[u8],
    m: &[u8],
    sig: &[u8],
) -> Result<bool, CryptoError>
where
    K: SerDes<ByteArray = [u8; PK_LEN]> + Verifier<Signature = [u8; SIG_LEN]>,
{
    let mut pk_arr = [0u8; PK_LEN];
    pk_arr.copy_from_slice(pk_bytes);
    let pub_k = K::try_from_bytes(&pk_arr).map_err(|_| CryptoError::CryptoFailure)?;
    let sig_arr: &[u8; SIG_LEN] = sig.try_into().map_err(|_| CryptoError::Malformed)?;
    pub_k
        ._test_only_raw_verify(m, sig_arr)
        .map_err(|_| CryptoError::CryptoFailure)
}
