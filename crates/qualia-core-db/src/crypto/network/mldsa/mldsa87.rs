//! ML-DSA-87 (NIST FIPS 204 Category 5 / CNSA 2.0) zero-heap adapter with
//! length-delimited SHA-384 network context.

use fips204::ml_dsa_87;
use sha2::{Digest, Sha384};
use zeroize::Zeroizing;

use super::dispatch;
use super::validation::{is_all_zero, validate_s1_s2_bounds};
use super::variant::MlDsaVariant;
use crate::crypto::network::entropy::fill_os;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::types::{ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN, ML_DSA_87_SK_LEN};

const NETWORK_CTX_LABEL_87: &[u8] = b"QDNF-MLDSA87-CTX-V1";

/// ML-DSA-87 OS-CSPRNG keypair generation.
#[inline(never)]
pub fn generate_keypair() -> Result<([u8; ML_DSA_87_SK_LEN], [u8; ML_DSA_87_PK_LEN]), CryptoError> {
    let mut xi = Zeroizing::new([0u8; 32]);
    fill_os(&mut *xi)?;
    let mut out = ([0u8; ML_DSA_87_SK_LEN], [0u8; ML_DSA_87_PK_LEN]);
    dispatch::keygen_seed::<
        ml_dsa_87::KG,
        ml_dsa_87::PublicKey,
        ml_dsa_87::PrivateKey,
        ML_DSA_87_PK_LEN,
        ML_DSA_87_SK_LEN,
    >(&*xi, &mut out.0, &mut out.1);
    Ok(out)
}

/// Deterministic ML-DSA-87 keypair derivation from a 32-byte FIPS 204 `xi` seed.
#[inline(never)]
pub fn keygen_from_seed(
    xi: &[u8; 32],
) -> ([u8; ML_DSA_87_SK_LEN], [u8; ML_DSA_87_PK_LEN]) {
    let mut out = ([0u8; ML_DSA_87_SK_LEN], [0u8; ML_DSA_87_PK_LEN]);
    dispatch::keygen_seed::<
        ml_dsa_87::KG,
        ml_dsa_87::PublicKey,
        ml_dsa_87::PrivateKey,
        ML_DSA_87_PK_LEN,
        ML_DSA_87_SK_LEN,
    >(xi, &mut out.0, &mut out.1);
    out
}

/// Derive the ML-DSA-87 public key bytes from a serialized secret key.
#[inline(never)]
pub fn public_from_secret(
    secret: &[u8; ML_DSA_87_SK_LEN],
) -> Result<[u8; ML_DSA_87_PK_LEN], CryptoError> {
    if is_all_zero(secret) {
        return Err(CryptoError::Malformed);
    }
    validate_s1_s2_bounds(MlDsaVariant::MlDsa87, secret)?;
    let mut pk = [0u8; ML_DSA_87_PK_LEN];
    dispatch::derive_pk::<
        ml_dsa_87::PrivateKey,
        ml_dsa_87::PublicKey,
        ML_DSA_87_SK_LEN,
        ML_DSA_87_PK_LEN,
    >(secret, &mut pk)?;
    Ok(pk)
}

/// Compress a length-delimited context into a 48-byte FIPS-204 context (`<= 255` bytes).
fn network_ctx(context: &[u8]) -> [u8; 48] {
    let mut hasher = Sha384::new();
    hasher.update(&(NETWORK_CTX_LABEL_87.len() as u16).to_be_bytes());
    hasher.update(NETWORK_CTX_LABEL_87);
    hasher.update(&(context.len() as u32).to_be_bytes());
    hasher.update(context);
    let out = hasher.finalize();
    let mut ctx = [0u8; 48];
    ctx.copy_from_slice(&out);
    ctx
}

/// ML-DSA-87 sign over `message` + length-delimited `context`.
#[inline(never)]
pub fn sign(
    secret: &[u8; ML_DSA_87_SK_LEN],
    message: &[u8],
    context: &[u8],
    sig_out: &mut [u8; ML_DSA_87_SIG_LEN],
) -> Result<(), CryptoError> {
    if is_all_zero(secret) {
        return Err(CryptoError::Malformed);
    }
    validate_s1_s2_bounds(MlDsaVariant::MlDsa87, secret)?;
    let ctx = network_ctx(context);
    dispatch::sign_pure_os::<ml_dsa_87::PrivateKey, ML_DSA_87_SK_LEN, ML_DSA_87_SIG_LEN>(
        secret, message, &ctx, sig_out,
    )
}

/// Deterministic ML-DSA-87 sign (`rnd = [0u8; 32]`) for reproducible build & container proofs.
#[inline(never)]
pub fn sign_deterministic(
    secret: &[u8; ML_DSA_87_SK_LEN],
    message: &[u8],
    context: &[u8],
    sig_out: &mut [u8; ML_DSA_87_SIG_LEN],
) -> Result<(), CryptoError> {
    if is_all_zero(secret) {
        return Err(CryptoError::Malformed);
    }
    validate_s1_s2_bounds(MlDsaVariant::MlDsa87, secret)?;
    let ctx = network_ctx(context);
    dispatch::sign_pure_seed::<ml_dsa_87::PrivateKey, ML_DSA_87_SK_LEN, ML_DSA_87_SIG_LEN>(
        secret,
        message,
        &ctx,
        &[0u8; 32],
        sig_out,
    )
}

/// ML-DSA-87 verify; fails closed on invalid public key or tampered signature.
#[inline(never)]
pub fn verify(
    public: &[u8; ML_DSA_87_PK_LEN],
    message: &[u8],
    context: &[u8],
    signature: &[u8; ML_DSA_87_SIG_LEN],
) -> Result<(), CryptoError> {
    let ctx = network_ctx(context);
    let ok = dispatch::verify_pure::<ml_dsa_87::PublicKey, ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN>(
        public, message, &ctx, signature,
    )?;
    if ok {
        Ok(())
    } else {
        Err(CryptoError::Unauthorized)
    }
}
