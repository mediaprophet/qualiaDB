// Per-algorithm keypair generation and public-key derivation dispatch.
use super::super::super::*;
use super::metrics::GenerationAlgorithm;
use super::x25519;
use qualia_crypto::network::{
    kem::{self, MlKemSecretKey, MlKemVariant},
    mldsa::{self, MlDsaSecretKey, MlDsaVariant},
    slh_dsa::{self, SlhDsaSecretKey},
};
use zeroize::Zeroizing;

#[inline(never)]
pub(super) fn generate_algorithm_key_data(
    algorithm: &GenerationAlgorithm,
    _security_level: SecurityLevel,
) -> Result<Vec<u8>, CryptographicError> {
    match algorithm.algorithm {
        KeyAlgorithm::MLDSA => generate_mldsa65(),
        KeyAlgorithm::MLDSA87 => generate_mldsa87(),
        KeyAlgorithm::MlDsa44 => generate_mldsa44(),
        KeyAlgorithm::QECP => generate_qecp(),
        KeyAlgorithm::Kyber => generate_legacy_ml_kem_768(),
        KeyAlgorithm::MLKEM1024 => generate_legacy_ml_kem_1024(),
        KeyAlgorithm::NTRU => generate_legacy_ml_kem_512(),
        KeyAlgorithm::MlKem512 => generate_ml_kem(MlKemVariant::MlKem512),
        KeyAlgorithm::MlKem768 => generate_ml_kem(MlKemVariant::MlKem768),
        KeyAlgorithm::MlKem1024 => generate_ml_kem(MlKemVariant::MlKem1024),
        alg if alg.as_slh_dsa_variant().is_some() => {
            generate_slh_dsa(alg.as_slh_dsa_variant().expect("checked Some"))
        }
        KeyAlgorithm::RSA => {
            #[cfg(feature = "interop-crypto")]
            {
                use rsa::{pkcs8::EncodePrivateKey, rand_core::OsRng, RsaPrivateKey};
                let mut rng = OsRng;
                let priv_key = RsaPrivateKey::new(&mut rng, 2048)
                    .map_err(|e| CryptographicError::SignatureError(e.to_string()))?;
                Ok(priv_key
                    .to_pkcs8_der()
                    .map_err(|e| CryptographicError::SignatureError(e.to_string()))?
                    .as_bytes()
                    .to_vec())
            }
            #[cfg(not(feature = "interop-crypto"))]
            {
                Err(CryptographicError::UnsupportedAlgorithm(
                    "RSA requires interop-crypto feature".to_string(),
                ))
            }
        }
        KeyAlgorithm::ECDSA => {
            #[cfg(feature = "interop-crypto")]
            {
                use qualia_crypto::fiduciary_crypto::InteropEcdsaSigner;
                let signer = InteropEcdsaSigner::generate()
                    .map_err(|e| CryptographicError::SignatureError(e.to_string()))?;
                signer
                    .export_secret_key()
                    .map_err(|e| CryptographicError::SignatureError(e.to_string()))
            }
            #[cfg(not(feature = "interop-crypto"))]
            {
                Err(CryptographicError::UnsupportedAlgorithm(
                    "ECDSA requires interop-crypto feature".to_string(),
                ))
            }
        }
        KeyAlgorithm::AES | KeyAlgorithm::ChaCha20 | KeyAlgorithm::EdDSA => {
            Ok(rand::random::<[u8; 32]>().to_vec())
        }
        KeyAlgorithm::X25519 => x25519::generate(),
        other => Err(CryptographicError::UnsupportedAlgorithm(format!(
            "{other:?} key generation not implemented"
        ))),
    }
}

#[inline(never)]
fn generate_mldsa65() -> Result<Vec<u8>, CryptographicError> {
    let (priv_k, _pub_k) = MlDsaSigner::generate_keypair()
        .map_err(|e| CryptographicError::SignatureError(format!("ML-DSA keygen failed: {e}")))?;
    Ok(priv_k.sk_bytes)
}

#[inline(never)]
fn generate_mldsa87() -> Result<Vec<u8>, CryptographicError> {
    let (sk, _pk) = qualia_crypto::network::mldsa87::generate_keypair()
        .map_err(|e| CryptographicError::SignatureError(format!("ML-DSA-87 keygen failed: {e:?}")))?;
    Ok(sk.to_vec())
}

#[inline(never)]
fn generate_mldsa44() -> Result<Vec<u8>, CryptographicError> {
    let (sk, _pk) = mldsa::keygen(MlDsaVariant::MlDsa44)
        .map_err(|e| CryptographicError::SignatureError(format!("ML-DSA-44 keygen failed: {e:?}")))?;
    Ok(sk.as_bytes().to_vec())
}

#[inline(never)]
fn generate_qecp() -> Result<Vec<u8>, CryptographicError> {
    let (sk, _pk) = qualia_crypto::network::qecp::QecpSecretKey87::generate()
        .map_err(|e| CryptographicError::SignatureError(format!("QECP keygen failed: {e:?}")))?;
    let mut out = Vec::with_capacity(sk.mldsa87_sk.len() + 32);
    out.extend_from_slice(&sk.mldsa87_sk);
    out.extend_from_slice(&sk.ed25519_seed);
    Ok(out)
}

#[inline(never)]
fn generate_slh_dsa(variant: slh_dsa::SlhDsaVariant) -> Result<Vec<u8>, CryptographicError> {
    let (sk, _pk) = slh_dsa::keygen(variant)
        .map_err(|e| CryptographicError::SignatureError(format!("SLH-DSA keygen failed: {e:?}")))?;
    Ok(sk.as_bytes().to_vec())
}

#[inline(never)]
fn generate_legacy_ml_kem_768() -> Result<Vec<u8>, CryptographicError> {
    use fips203::ml_kem_768;
    use fips203::traits::{KeyGen, SerDes};
    let (_ek, dk) =
        ml_kem_768::KG::try_keygen().map_err(|e| CryptographicError::SignatureError(e.to_string()))?;
    Ok(dk.into_bytes().to_vec())
}

#[inline(never)]
fn generate_legacy_ml_kem_1024() -> Result<Vec<u8>, CryptographicError> {
    use fips203::ml_kem_1024;
    use fips203::traits::{KeyGen, SerDes};
    let (_ek, dk) = ml_kem_1024::KG::try_keygen()
        .map_err(|e| CryptographicError::SignatureError(e.to_string()))?;
    Ok(dk.into_bytes().to_vec())
}

#[inline(never)]
fn generate_legacy_ml_kem_512() -> Result<Vec<u8>, CryptographicError> {
    #[cfg(feature = "pqc-ml-kem-512")]
    {
        use fips203::ml_kem_512;
        use fips203::traits::{KeyGen, SerDes};
        let (_ek, dk) =
            ml_kem_512::KG::try_keygen().map_err(|e| CryptographicError::SignatureError(e.to_string()))?;
        Ok(dk.into_bytes().to_vec())
    }
    #[cfg(not(feature = "pqc-ml-kem-512"))]
    {
        Err(CryptographicError::UnsupportedAlgorithm(
            "NTRU / ML-KEM-512 requires pqc-ml-kem-512 feature".to_string(),
        ))
    }
}

pub(super) fn derive_public_key_data(private_key: &Key) -> Result<Vec<u8>, CryptographicError> {
    match private_key.key_algorithm {
        KeyAlgorithm::MLDSA => {
            use fips204::ml_dsa_65;
            use fips204::traits::{SerDes, Signer};
            let sk_arr = Zeroizing::new(
                <[u8; ml_dsa_65::SK_LEN]>::try_from(private_key.key_data.as_slice()).map_err(
                    |_| {
                        CryptographicError::InvalidKey(format!(
                            "ML-DSA secret key must be {} bytes",
                            ml_dsa_65::SK_LEN
                        ))
                    },
                )?,
            );
            let sk = ml_dsa_65::PrivateKey::try_from_bytes(*sk_arr)
                .map_err(|e| CryptographicError::InvalidKey(e.to_string()))?;
            Ok(sk.get_public_key().into_bytes().to_vec())
        }
        KeyAlgorithm::MLDSA87 => {
            use qualia_crypto::network::types::ML_DSA_87_SK_LEN;
            let sk_arr = Zeroizing::new(
                <[u8; ML_DSA_87_SK_LEN]>::try_from(private_key.key_data.as_slice()).map_err(
                    |_| {
                        CryptographicError::InvalidKey(format!(
                            "ML-DSA-87 secret key must be {ML_DSA_87_SK_LEN} bytes"
                        ))
                    },
                )?,
            );
            let pk = qualia_crypto::network::mldsa87::public_from_secret(&sk_arr)
                .map_err(|e| CryptographicError::InvalidKey(format!("{e:?}")))?;
            Ok(pk.to_vec())
        }
        KeyAlgorithm::MlDsa44 => {
            let sk = MlDsaSecretKey::try_from_slice(MlDsaVariant::MlDsa44, &private_key.key_data)
                .map_err(|e| CryptographicError::InvalidKey(format!("ML-DSA-44 key invalid: {e:?}")))?;
            Ok(sk.public_key().as_bytes().to_vec())
        }
        KeyAlgorithm::QECP => {
            use qualia_crypto::network::types::ML_DSA_87_SK_LEN;
            if private_key.key_data.len() != ML_DSA_87_SK_LEN + 32 {
                return Err(CryptographicError::InvalidKey(format!(
                    "QECP secret key must be {} bytes",
                    ML_DSA_87_SK_LEN + 32
                )));
            }
            let mut mldsa_sk = Zeroizing::new([0u8; ML_DSA_87_SK_LEN]);
            mldsa_sk.copy_from_slice(&private_key.key_data[..ML_DSA_87_SK_LEN]);
            let mut ed_seed = Zeroizing::new([0u8; 32]);
            ed_seed.copy_from_slice(&private_key.key_data[ML_DSA_87_SK_LEN..]);
            let mldsa_pk = qualia_crypto::network::mldsa87::public_from_secret(&mldsa_sk)
                .map_err(|e| CryptographicError::InvalidKey(format!("{e:?}")))?;
            let ed_pk = qualia_crypto::network::ed25519::public_from_seed(&ed_seed);
            let mut out = Vec::with_capacity(mldsa_pk.len() + 32);
            out.extend_from_slice(&mldsa_pk);
            out.extend_from_slice(&ed_pk);
            Ok(out)
        }
        KeyAlgorithm::Kyber => {
            use fips203::ml_kem_768;
            const K: usize = 3;
            let len_dk_pke = 384 * K;
            if private_key.key_data.len() != ml_kem_768::DK_LEN {
                return Err(CryptographicError::InvalidKey(format!(
                    "Kyber decaps key must be {} bytes",
                    ml_kem_768::DK_LEN
                )));
            }
            Ok(private_key.key_data[len_dk_pke..len_dk_pke + ml_kem_768::EK_LEN].to_vec())
        }
        KeyAlgorithm::MLKEM1024 => {
            use fips203::ml_kem_1024;
            const K: usize = 4;
            let len_dk_pke = 384 * K;
            if private_key.key_data.len() != ml_kem_1024::DK_LEN {
                return Err(CryptographicError::InvalidKey(format!(
                    "ML-KEM-1024 decaps key must be {} bytes",
                    ml_kem_1024::DK_LEN
                )));
            }
            Ok(private_key.key_data[len_dk_pke..len_dk_pke + ml_kem_1024::EK_LEN].to_vec())
        }
        KeyAlgorithm::NTRU => {
            #[cfg(feature = "pqc-ml-kem-512")]
            {
                use fips203::ml_kem_512;
                const K: usize = 2;
                let len_dk_pke = 384 * K;
                if private_key.key_data.len() != ml_kem_512::DK_LEN {
                    return Err(CryptographicError::InvalidKey(format!(
                        "NTRU decaps key must be {} bytes",
                        ml_kem_512::DK_LEN
                    )));
                }
                Ok(private_key.key_data[len_dk_pke..len_dk_pke + ml_kem_512::EK_LEN].to_vec())
            }
            #[cfg(not(feature = "pqc-ml-kem-512"))]
            {
                Err(CryptographicError::UnsupportedAlgorithm(
                    "NTRU / ML-KEM-512 requires pqc-ml-kem-512 feature".to_string(),
                ))
            }
        }
        KeyAlgorithm::MlKem512 => derive_ml_kem_pk(MlKemVariant::MlKem512, &private_key.key_data),
        KeyAlgorithm::MlKem768 => derive_ml_kem_pk(MlKemVariant::MlKem768, &private_key.key_data),
        KeyAlgorithm::MlKem1024 => derive_ml_kem_pk(MlKemVariant::MlKem1024, &private_key.key_data),
        alg if alg.as_slh_dsa_variant().is_some() => {
            let variant = alg.as_slh_dsa_variant().expect("checked Some");
            let sk = SlhDsaSecretKey::try_from_slice(variant, &private_key.key_data)
                .map_err(|e| CryptographicError::InvalidKey(format!("SLH-DSA key invalid: {e:?}")))?;
            Ok(sk.public_key().as_bytes().to_vec())
        }
        KeyAlgorithm::RSA => {
            #[cfg(feature = "interop-crypto")]
            {
                use rsa::{
                    pkcs8::{DecodePrivateKey, EncodePublicKey},
                    RsaPrivateKey, RsaPublicKey,
                };
                let priv_key = RsaPrivateKey::from_pkcs8_der(&private_key.key_data)
                    .map_err(|e| CryptographicError::InvalidKey(e.to_string()))?;
                let pub_key = RsaPublicKey::from(&priv_key);
                Ok(pub_key
                    .to_public_key_der()
                    .map_err(|e| CryptographicError::InvalidKey(e.to_string()))?
                    .to_vec())
            }
            #[cfg(not(feature = "interop-crypto"))]
            {
                Err(CryptographicError::UnsupportedAlgorithm(
                    "RSA requires interop-crypto feature".to_string(),
                ))
            }
        }
        KeyAlgorithm::ECDSA => {
            #[cfg(feature = "interop-crypto")]
            {
                use qualia_crypto::fiduciary_crypto::InteropEcdsaSigner;
                let signer = InteropEcdsaSigner::from_secret_key(&private_key.key_data)
                    .map_err(|e| CryptographicError::InvalidKey(e.to_string()))?;
                Ok(signer
                    .public_key()
                    .ok_or_else(|| {
                        CryptographicError::InvalidKey("ECDSA public key missing".to_string())
                    })?
                    .to_vec())
            }
            #[cfg(not(feature = "interop-crypto"))]
            {
                Err(CryptographicError::UnsupportedAlgorithm(
                    "ECDSA requires interop-crypto feature".to_string(),
                ))
            }
        }
        KeyAlgorithm::EdDSA => {
            use ed25519_dalek::SigningKey;
            if private_key.key_data.len() < 32 {
                return Err(CryptographicError::InvalidKey(
                    "Private key too short".to_string(),
                ));
            }
            let mut seed = Zeroizing::new([0u8; 32]);
            seed.copy_from_slice(&private_key.key_data[..32]);
            let signing_key = SigningKey::from_bytes(&seed);
            Ok(signing_key.verifying_key().to_bytes().to_vec())
        }
        KeyAlgorithm::X25519 => x25519::public(&private_key.key_data),
        other => Err(CryptographicError::UnsupportedAlgorithm(format!(
            "{other:?} public key derivation not supported"
        ))),
    }
}

fn generate_ml_kem(variant: MlKemVariant) -> Result<Vec<u8>, CryptographicError> {
    let (sk, _pk) = kem::generate_keypair(variant).map_err(|e| {
        CryptographicError::SignatureError(format!("ML-KEM keygen failed: {e:?}"))
    })?;
    Ok(sk.as_bytes().to_vec())
}

fn derive_ml_kem_pk(variant: MlKemVariant, sk_bytes: &[u8]) -> Result<Vec<u8>, CryptographicError> {
    let sk = MlKemSecretKey::try_from_slice(variant, sk_bytes)
        .map_err(|e| CryptographicError::InvalidKey(format!("ML-KEM key invalid: {e:?}")))?;
    let pk = sk
        .public_key()
        .map_err(|e| CryptographicError::InvalidKey(format!("ML-KEM public key invalid: {e:?}")))?;
    Ok(pk.as_bytes().to_vec())
}
