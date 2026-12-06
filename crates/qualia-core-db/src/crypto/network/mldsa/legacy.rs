//! Legacy ML-DSA-65 adapter with length-delimited SHA-384 network context.
//!
//! Historical fiduciary_crypto context hashing concatenates domain and purpose
//! without lengths. This adapter uses an unambiguous length-delimited context
//! so old signatures cannot silently acquire the new interpretation.

use fips204::ml_dsa_65;
use sha2::{Digest, Sha384};
use zeroize::Zeroizing;

use super::dispatch;
use super::validation::{is_all_zero, validate_s1_s2_bounds};
use super::variant::MlDsaVariant;
use crate::crypto::network::entropy::fill_os;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::types::{ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN, ML_DSA_65_SK_LEN};

const NETWORK_CTX_LABEL: &[u8] = b"QDNF-MLDSA-CTX-V1";

/// ML-DSA-65 keypair generation.
#[inline(never)]
pub fn generate_keypair() -> Result<([u8; ML_DSA_65_SK_LEN], [u8; ML_DSA_65_PK_LEN]), CryptoError> {
    let mut xi = Zeroizing::new([0u8; 32]);
    fill_os(&mut *xi)?;
    let mut sk = [0u8; ML_DSA_65_SK_LEN];
    let mut pk = [0u8; ML_DSA_65_PK_LEN];
    dispatch::keygen_seed::<
        ml_dsa_65::KG,
        ml_dsa_65::PublicKey,
        ml_dsa_65::PrivateKey,
        ML_DSA_65_PK_LEN,
        ML_DSA_65_SK_LEN,
    >(&*xi, &mut sk, &mut pk);
    Ok((sk, pk))
}

/// Compress a length-delimited context into a FIPS-204 ctx (<= 255 bytes).
fn network_ctx(context: &[u8]) -> [u8; 48] {
    let mut hasher = Sha384::new();
    hasher.update(&(NETWORK_CTX_LABEL.len() as u16).to_be_bytes());
    hasher.update(NETWORK_CTX_LABEL);
    hasher.update(&(context.len() as u32).to_be_bytes());
    hasher.update(context);
    let out = hasher.finalize();
    let mut ctx = [0u8; 48];
    ctx.copy_from_slice(&out);
    ctx
}

/// ML-DSA-65 sign over message+context.
#[inline(never)]
pub fn sign(
    secret: &[u8; ML_DSA_65_SK_LEN],
    message: &[u8],
    context: &[u8],
    sig_out: &mut [u8; ML_DSA_65_SIG_LEN],
) -> Result<(), CryptoError> {
    if is_all_zero(secret) {
        return Err(CryptoError::Malformed);
    }
    validate_s1_s2_bounds(MlDsaVariant::MlDsa65, secret)?;
    let ctx = network_ctx(context);
    dispatch::sign_pure_os::<ml_dsa_65::PrivateKey, ML_DSA_65_SK_LEN, ML_DSA_65_SIG_LEN>(
        secret, message, &ctx, sig_out,
    )
}

/// ML-DSA-65 verify; fails closed on bad signature.
#[inline(never)]
pub fn verify(
    public: &[u8; ML_DSA_65_PK_LEN],
    message: &[u8],
    context: &[u8],
    signature: &[u8; ML_DSA_65_SIG_LEN],
) -> Result<(), CryptoError> {
    let ctx = network_ctx(context);
    let ok = dispatch::verify_pure::<ml_dsa_65::PublicKey, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN>(
        public, message, &ctx, signature,
    )?;
    if ok {
        Ok(())
    } else {
        Err(CryptoError::Unauthorized)
    }
}
