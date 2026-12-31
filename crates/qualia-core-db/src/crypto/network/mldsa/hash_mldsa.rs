//! FIPS 204 HashML-DSA pre-hash signing and verification (`SHA-256`, `SHA-512`, `SHAKE128`, `SHAKE256`).

#[cfg(feature = "pqc-ml-dsa-44")]
use fips204::ml_dsa_44;
use fips204::{Ph, ml_dsa_65, ml_dsa_87};
use zeroize::Zeroizing;

use super::dispatch;
use super::validation::{is_all_zero, validate_s1_s2_bounds};
use super::variant::{
    MAX_ML_DSA_CTX_LEN, MlDsaPublicKey, MlDsaSecretKey, MlDsaSignature, MlDsaVariant, validate_ctx,
};
use crate::crypto::network::entropy::fill_os;
use crate::crypto::network::errors::CryptoError;
#[cfg(feature = "pqc-ml-dsa-44")]
use crate::crypto::network::types::{ML_DSA_44_PK_LEN, ML_DSA_44_SIG_LEN, ML_DSA_44_SK_LEN};
use crate::crypto::network::types::{
    ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN, ML_DSA_65_SK_LEN, ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN,
    ML_DSA_87_SK_LEN,
};

const OID_SHA256: [u8; 11] = [0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
const OID_SHA512: [u8; 11] = [0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x03];
const OID_SHAKE128: [u8; 11] = [0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x0B];
const OID_SHAKE256: [u8; 11] = [0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x0C];

const MAX_PREHASH_M_PRIME_LEN: usize = 2 + MAX_ML_DSA_CTX_LEN + 11 + 64;

/// Supported pre-hash algorithms for FIPS 204 `HashML-DSA`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HashMlDsaAlg {
    Sha256,
    Sha512,
    Shake128,
    Shake256,
}

impl HashMlDsaAlg {
    /// DER-encoded NIST CSOR hash algorithm OID (11 bytes).
    pub const fn oid(&self) -> &'static [u8; 11] {
        match self {
            Self::Sha256 => &OID_SHA256,
            Self::Sha512 => &OID_SHA512,
            Self::Shake128 => &OID_SHAKE128,
            Self::Shake256 => &OID_SHAKE256,
        }
    }

    /// Pre-hash digest length in bytes.
    pub const fn digest_len(&self) -> usize {
        match self {
            Self::Sha256 => 32,
            Self::Sha512 => 64,
            Self::Shake128 => 32,
            Self::Shake256 => 64,
        }
    }

    #[inline]
    const fn to_fips204_ph(self) -> Option<Ph> {
        match self {
            Self::Sha256 => Some(Ph::SHA256),
            Self::Sha512 => Some(Ph::SHA512),
            Self::Shake128 => Some(Ph::SHAKE128),
            Self::Shake256 => None,
        }
    }
}

/// Pure-Rust FIPS 202 SHAKE256 producing a 64-byte XOF digest (for `HashML-DSA` Algorithm 4/5).
pub(crate) fn shake256_64(msg: &[u8]) -> [u8; 64] {
    const RC: [u64; 24] = [
        0x0000_0000_0000_0001, 0x0000_0000_0000_8082, 0x8000_0000_0000_808a, 0x8000_0000_8000_8000,
        0x0000_0000_0000_808b, 0x0000_0000_8000_0001, 0x8000_0000_8000_8081, 0x8000_0000_0000_8009,
        0x0000_0000_0000_008a, 0x0000_0000_0000_0088, 0x0000_0000_8000_8009, 0x0000_0000_8000_000a,
        0x0000_0000_8000_808b, 0x8000_0000_0000_008b, 0x8000_0000_0000_8089, 0x8000_0000_0000_8003,
        0x8000_0000_0000_8002, 0x8000_0000_0000_0080, 0x0000_0000_0000_800a, 0x8000_0000_8000_000a,
        0x8000_0000_8000_8081, 0x8000_0000_0000_8080, 0x0000_0000_8000_0001, 0x8000_0000_8000_8008,
    ];
    const RHO: [u32; 24] = [
        1, 3, 6, 10, 15, 21, 28, 36, 45, 55, 2, 14, 27, 41, 56, 8, 25, 43, 62, 18, 39, 61, 20, 44,
    ];
    const PI: [usize; 24] = [
        10, 7, 11, 17, 18, 3, 5, 16, 8, 21, 24, 4, 15, 23, 19, 13, 12, 2, 20, 14, 22, 9, 6, 1,
    ];
    const RATE_BYTES: usize = 136;

    #[inline]
    fn f1600(a: &mut [u64; 25]) {
        for &rc in &RC {
            let mut c = [0u64; 5];
            for x in 0..5 {
                c[x] = a[x] ^ a[x + 5] ^ a[x + 10] ^ a[x + 15] ^ a[x + 20];
            }
            for x in 0..5 {
                let d = c[(x + 4) % 5] ^ c[(x + 1) % 5].rotate_left(1);
                for y in 0..5 {
                    a[x + 5 * y] ^= d;
                }
            }
            let mut current = a[1];
            for i in 0..24 {
                let next_idx = PI[i];
                let next = a[next_idx];
                a[next_idx] = current.rotate_left(RHO[i]);
                current = next;
            }
            for y in 0..5 {
                let row = [a[5 * y], a[5 * y + 1], a[5 * y + 2], a[5 * y + 3], a[5 * y + 4]];
                for x in 0..5 {
                    a[5 * y + x] = row[x] ^ ((!row[(x + 1) % 5]) & row[(x + 2) % 5]);
                }
            }
            a[0] ^= rc;
        }
    }

    let mut state = [0u64; 25];
    let mut chunks = msg.chunks_exact(RATE_BYTES);
    for block in &mut chunks {
        for (i, word) in block.chunks_exact(8).enumerate() {
            state[i] ^= u64::from_le_bytes([
                word[0], word[1], word[2], word[3], word[4], word[5], word[6], word[7],
            ]);
        }
        f1600(&mut state);
    }

    let rem = chunks.remainder();
    let mut last = [0u8; RATE_BYTES];
    last[..rem.len()].copy_from_slice(rem);
    last[rem.len()] ^= 0x1F;
    last[RATE_BYTES - 1] ^= 0x80;
    for (i, word) in last.chunks_exact(8).enumerate() {
        state[i] ^= u64::from_le_bytes([
            word[0], word[1], word[2], word[3], word[4], word[5], word[6], word[7],
        ]);
    }
    f1600(&mut state);

    let mut out = [0u8; 64];
    for (i, dst) in out.chunks_exact_mut(8).enumerate() {
        dst.copy_from_slice(&state[i].to_le_bytes());
    }
    out
}

fn format_shake256_m_prime(message: &[u8], ctx: &[u8], buf: &mut [u8; MAX_PREHASH_M_PRIME_LEN]) -> usize {
    buf[0] = 0x01;
    buf[1] = ctx.len() as u8;
    buf[2..2 + ctx.len()].copy_from_slice(ctx);
    let oid_off = 2 + ctx.len();
    buf[oid_off..oid_off + 11].copy_from_slice(&OID_SHAKE256);
    let digest = shake256_64(message);
    let phm_off = oid_off + 11;
    buf[phm_off..phm_off + 64].copy_from_slice(&digest);
    phm_off + 64
}

/// Hedged (OS RNG) `HashML-DSA` signing (`ctx.len() <= 255` enforced fail-closed).
pub fn hash_sign(
    sk: &MlDsaSecretKey,
    alg: HashMlDsaAlg,
    message: &[u8],
    ctx: &[u8],
) -> Result<MlDsaSignature, CryptoError> {
    validate_ctx(ctx)?;
    if is_all_zero(sk.as_bytes()) {
        return Err(CryptoError::Malformed);
    }
    validate_s1_s2_bounds(sk.variant(), sk.as_bytes())?;
    let Some(ph) = alg.to_fips204_ph() else {
        let mut rnd = Zeroizing::new([0u8; 32]);
        fill_os(&mut *rnd)?;
        return hash_sign_with_seed(sk, alg, message, ctx, &*rnd);
    };
    let mut sig = MlDsaSignature::zeroed(sk.variant());
    match sk.variant() {
        #[cfg(feature = "pqc-ml-dsa-44")]
        MlDsaVariant::MlDsa44 => {
            dispatch::sign_hash_os::<ml_dsa_44::PrivateKey, ML_DSA_44_SK_LEN, ML_DSA_44_SIG_LEN>(
                sk.as_bytes(),
                message,
                ctx,
                &ph,
                sig.as_bytes_mut(),
            )?;
        }
        #[cfg(not(feature = "pqc-ml-dsa-44"))]
        MlDsaVariant::MlDsa44 => return Err(CryptoError::Unsupported),
        MlDsaVariant::MlDsa65 => {
            dispatch::sign_hash_os::<ml_dsa_65::PrivateKey, ML_DSA_65_SK_LEN, ML_DSA_65_SIG_LEN>(
                sk.as_bytes(),
                message,
                ctx,
                &ph,
                sig.as_bytes_mut(),
            )?;
        }
        MlDsaVariant::MlDsa87 => {
            dispatch::sign_hash_os::<ml_dsa_87::PrivateKey, ML_DSA_87_SK_LEN, ML_DSA_87_SIG_LEN>(
                sk.as_bytes(),
                message,
                ctx,
                &ph,
                sig.as_bytes_mut(),
            )?;
        }
    }
    Ok(sig)
}

/// Deterministic (`rnd = [0u8; 32]`) `HashML-DSA` signing (`ctx.len() <= 255` enforced fail-closed).
#[inline]
pub fn hash_sign_deterministic(
    sk: &MlDsaSecretKey,
    alg: HashMlDsaAlg,
    message: &[u8],
    ctx: &[u8],
) -> Result<MlDsaSignature, CryptoError> {
    hash_sign_with_seed(sk, alg, message, ctx, &[0u8; 32])
}

/// Explicit-seed (`rnd`) `HashML-DSA` signing for KAT testing (`ctx.len() <= 255` enforced fail-closed).
pub fn hash_sign_with_seed(
    sk: &MlDsaSecretKey,
    alg: HashMlDsaAlg,
    message: &[u8],
    ctx: &[u8],
    rnd: &[u8; 32],
) -> Result<MlDsaSignature, CryptoError> {
    validate_ctx(ctx)?;
    if is_all_zero(sk.as_bytes()) {
        return Err(CryptoError::Malformed);
    }
    validate_s1_s2_bounds(sk.variant(), sk.as_bytes())?;
    let mut sig = MlDsaSignature::zeroed(sk.variant());
    if let Some(ph) = alg.to_fips204_ph() {
        match sk.variant() {
            #[cfg(feature = "pqc-ml-dsa-44")]
            MlDsaVariant::MlDsa44 => {
                dispatch::sign_hash_seed::<
                    ml_dsa_44::PrivateKey,
                    ML_DSA_44_SK_LEN,
                    ML_DSA_44_SIG_LEN,
                >(sk.as_bytes(), message, ctx, &ph, rnd, sig.as_bytes_mut())?;
            }
            #[cfg(not(feature = "pqc-ml-dsa-44"))]
            MlDsaVariant::MlDsa44 => return Err(CryptoError::Unsupported),
            MlDsaVariant::MlDsa65 => {
                dispatch::sign_hash_seed::<
                    ml_dsa_65::PrivateKey,
                    ML_DSA_65_SK_LEN,
                    ML_DSA_65_SIG_LEN,
                >(sk.as_bytes(), message, ctx, &ph, rnd, sig.as_bytes_mut())?;
            }
            MlDsaVariant::MlDsa87 => {
                dispatch::sign_hash_seed::<
                    ml_dsa_87::PrivateKey,
                    ML_DSA_87_SK_LEN,
                    ML_DSA_87_SIG_LEN,
                >(sk.as_bytes(), message, ctx, &ph, rnd, sig.as_bytes_mut())?;
            }
        }
        return Ok(sig);
    }

    let mut m_prime = [0u8; MAX_PREHASH_M_PRIME_LEN];
    let m_prime_len = format_shake256_m_prime(message, ctx, &mut m_prime);
    let m_prime_slice = &m_prime[..m_prime_len];
    match sk.variant() {
        #[cfg(feature = "pqc-ml-dsa-44")]
        MlDsaVariant::MlDsa44 => {
            dispatch::sign_shake256_44(sk.as_bytes(), m_prime_slice, rnd, sig.as_bytes_mut())?;
        }
        #[cfg(not(feature = "pqc-ml-dsa-44"))]
        MlDsaVariant::MlDsa44 => return Err(CryptoError::Unsupported),
        MlDsaVariant::MlDsa65 => {
            dispatch::sign_shake256_65(sk.as_bytes(), m_prime_slice, rnd, sig.as_bytes_mut())?;
        }
        MlDsaVariant::MlDsa87 => {
            dispatch::sign_shake256_87(sk.as_bytes(), m_prime_slice, rnd, sig.as_bytes_mut())?;
        }
    }
    Ok(sig)
}

/// `HashML-DSA` verification (`ctx.len() <= 255` and variant match enforced fail-closed).
pub fn hash_verify(
    pk: &MlDsaPublicKey,
    alg: HashMlDsaAlg,
    message: &[u8],
    ctx: &[u8],
    sig: &MlDsaSignature,
) -> Result<(), CryptoError> {
    validate_ctx(ctx)?;
    if pk.variant() != sig.variant() {
        return Err(CryptoError::Malformed);
    }

    let ok = if let Some(ph) = alg.to_fips204_ph() {
        match pk.variant() {
            #[cfg(feature = "pqc-ml-dsa-44")]
            MlDsaVariant::MlDsa44 => {
                dispatch::verify_hash_ph::<
                    ml_dsa_44::PublicKey,
                    ML_DSA_44_PK_LEN,
                    ML_DSA_44_SIG_LEN,
                >(pk.as_bytes(), message, ctx, &ph, sig.as_bytes())?
            }
            #[cfg(not(feature = "pqc-ml-dsa-44"))]
            MlDsaVariant::MlDsa44 => return Err(CryptoError::Unsupported),
            MlDsaVariant::MlDsa65 => {
                dispatch::verify_hash_ph::<
                    ml_dsa_65::PublicKey,
                    ML_DSA_65_PK_LEN,
                    ML_DSA_65_SIG_LEN,
                >(pk.as_bytes(), message, ctx, &ph, sig.as_bytes())?
            }
            MlDsaVariant::MlDsa87 => {
                dispatch::verify_hash_ph::<
                    ml_dsa_87::PublicKey,
                    ML_DSA_87_PK_LEN,
                    ML_DSA_87_SIG_LEN,
                >(pk.as_bytes(), message, ctx, &ph, sig.as_bytes())?
            }
        }
    } else {
        let mut m_prime = [0u8; MAX_PREHASH_M_PRIME_LEN];
        let m_prime_len = format_shake256_m_prime(message, ctx, &mut m_prime);
        let m_prime_slice = &m_prime[..m_prime_len];
        match pk.variant() {
            #[cfg(feature = "pqc-ml-dsa-44")]
            MlDsaVariant::MlDsa44 => {
                dispatch::verify_shake256_44(pk.as_bytes(), m_prime_slice, sig.as_bytes())?
            }
            #[cfg(not(feature = "pqc-ml-dsa-44"))]
            MlDsaVariant::MlDsa44 => return Err(CryptoError::Unsupported),
            MlDsaVariant::MlDsa65 => {
                dispatch::verify_shake256_65(pk.as_bytes(), m_prime_slice, sig.as_bytes())?
            }
            MlDsaVariant::MlDsa87 => {
                dispatch::verify_shake256_87(pk.as_bytes(), m_prime_slice, sig.as_bytes())?
            }
        }
    };

    if ok {
        Ok(())
    } else {
        Err(CryptoError::Unauthorized)
    }
}
