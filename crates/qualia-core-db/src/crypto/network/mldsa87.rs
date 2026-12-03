//! ML-DSA-87 (NIST FIPS 204 Category 5 / CNSA 2.0) zero-heap adapter with
//! length-delimited SHA-384 network context.

use fips204::ml_dsa_87;
use fips204::traits::{KeyGen, SerDes, Signer, Verifier};
use sha2::{Digest, Sha384};

use super::errors::CryptoError;
use super::types::{ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN, ML_DSA_87_SK_LEN};

const NETWORK_CTX_LABEL_87: &[u8] = b"QDNF-MLDSA87-CTX-V1";

/// ML-DSA-87 OS-CSPRNG keypair generation.
pub fn generate_keypair() -> Result<([u8; ML_DSA_87_SK_LEN], [u8; ML_DSA_87_PK_LEN]), CryptoError> {
    let (pk, sk) = ml_dsa_87::try_keygen().map_err(|_| CryptoError::CryptoFailure)?;
    Ok((sk.into_bytes(), pk.into_bytes()))
}

/// Deterministic ML-DSA-87 keypair derivation from a 32-byte FIPS 204 `xi` seed.
pub fn keygen_from_seed(
    xi: &[u8; 32],
) -> ([u8; ML_DSA_87_SK_LEN], [u8; ML_DSA_87_PK_LEN]) {
    let (pk, sk) = ml_dsa_87::KG::keygen_from_seed(xi);
    (sk.into_bytes(), pk.into_bytes())
}

/// Derive the ML-DSA-87 public key bytes from a serialized secret key.
pub fn public_from_secret(
    secret: &[u8; ML_DSA_87_SK_LEN],
) -> Result<[u8; ML_DSA_87_PK_LEN], CryptoError> {
    let sk =
        ml_dsa_87::PrivateKey::try_from_bytes(*secret).map_err(|_| CryptoError::CryptoFailure)?;
    Ok(sk.get_public_key().into_bytes())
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
pub fn sign(
    secret: &[u8; ML_DSA_87_SK_LEN],
    message: &[u8],
    context: &[u8],
    sig_out: &mut [u8; ML_DSA_87_SIG_LEN],
) -> Result<(), CryptoError> {
    let sk =
        ml_dsa_87::PrivateKey::try_from_bytes(*secret).map_err(|_| CryptoError::CryptoFailure)?;
    let ctx = network_ctx(context);
    let sig = sk
        .try_sign(message, &ctx)
        .map_err(|_| CryptoError::CryptoFailure)?;
    sig_out.copy_from_slice(&sig);
    Ok(())
}

/// Deterministic ML-DSA-87 sign (`rnd = [0u8; 32]`) for reproducible build & container proofs.
pub fn sign_deterministic(
    secret: &[u8; ML_DSA_87_SK_LEN],
    message: &[u8],
    context: &[u8],
    sig_out: &mut [u8; ML_DSA_87_SIG_LEN],
) -> Result<(), CryptoError> {
    let sk =
        ml_dsa_87::PrivateKey::try_from_bytes(*secret).map_err(|_| CryptoError::CryptoFailure)?;
    let ctx = network_ctx(context);
    let sig = sk
        .try_sign_with_seed(&[0u8; 32], message, &ctx)
        .map_err(|_| CryptoError::CryptoFailure)?;
    sig_out.copy_from_slice(&sig);
    Ok(())
}

/// ML-DSA-87 verify; fails closed on invalid public key or tampered signature.
pub fn verify(
    public: &[u8; ML_DSA_87_PK_LEN],
    message: &[u8],
    context: &[u8],
    signature: &[u8; ML_DSA_87_SIG_LEN],
) -> Result<(), CryptoError> {
    let pk =
        ml_dsa_87::PublicKey::try_from_bytes(*public).map_err(|_| CryptoError::CryptoFailure)?;
    let ctx = network_ctx(context);
    if pk.verify(message, signature, &ctx) {
        Ok(())
    } else {
        Err(CryptoError::Unauthorized)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mldsa87_keygen_sign_verify_and_tamper_rejection() {
        let (sk, pk) = keygen_from_seed(&[0x42; 32]);
        let mut sig = [0u8; ML_DSA_87_SIG_LEN];
        sign_deterministic(&sk, b"qecp-cnsa2-payload", b"qap-v1", &mut sig).unwrap();
        assert!(verify(&pk, b"qecp-cnsa2-payload", b"qap-v1", &sig).is_ok());
        assert_eq!(
            verify(&pk, b"qecp-cnsa2-payload", b"wrong-ctx", &sig),
            Err(CryptoError::Unauthorized)
        );
        sig[17] ^= 0x01;
        assert_eq!(
            verify(&pk, b"qecp-cnsa2-payload", b"qap-v1", &sig),
            Err(CryptoError::Unauthorized)
        );
    }
}
