// Per-algorithm signature creation and verification dispatch.
use super::super::*;
use qualia_crypto::network::{
    mldsa::{self, MlDsaPublicKey, MlDsaSecretKey, MlDsaSignature as NetMlDsaSignature, MlDsaVariant},
    slh_dsa::{
        self, seal_archival_root, verify_archival_root, ArchivalSealHeader, SlhDsaPublicKey,
        SlhDsaSecretKey, SlhDsaSignature,
    },
    types::ML_DSA_44_SIG_LEN,
};
use zeroize::Zeroizing;

fn fiduciary_context() -> CryptoContext {
    CryptoContext {
        domain: "qualia.fiduciary".to_string(),
        purpose: "sign".to_string(),
        timestamp: 0,
        nonce: [0u8; 32],
    }
}

pub(super) fn dispatch_sign(
    private_key: &Key,
    data: &[u8],
) -> Result<Vec<u8>, CryptographicError> {
    match private_key.key_algorithm {
        KeyAlgorithm::MLDSA => {
            let ctx = fiduciary_context();
            let sig = MlDsaSigner::sign_with_secret(&private_key.key_data, data, &ctx).map_err(
                |e| CryptographicError::SignatureError(format!("ML-DSA sign failed: {e}")),
            )?;
            Ok(sig.sig_bytes)
        }
        KeyAlgorithm::MLDSA87 => {
            use qualia_crypto::network::types::{ML_DSA_87_SIG_LEN, ML_DSA_87_SK_LEN};
            let sk_arr = Zeroizing::new(
                <[u8; ML_DSA_87_SK_LEN]>::try_from(private_key.key_data.as_slice()).map_err(
                    |_| {
                        CryptographicError::InvalidKey(format!(
                            "ML-DSA-87 secret key must be {ML_DSA_87_SK_LEN} bytes"
                        ))
                    },
                )?,
            );
            let mut sig = [0u8; ML_DSA_87_SIG_LEN];
            qualia_crypto::network::mldsa87::sign(
                &sk_arr,
                data,
                b"qualia.fiduciary.v1",
                &mut sig,
            )
            .map_err(|e| {
                CryptographicError::SignatureError(format!("ML-DSA-87 sign failed: {e:?}"))
            })?;
            Ok(sig.to_vec())
        }
        KeyAlgorithm::MlDsa44 => {
            let sk = MlDsaSecretKey::try_from_slice(MlDsaVariant::MlDsa44, &private_key.key_data)
                .map_err(|e| {
                    CryptographicError::InvalidKey(format!("ML-DSA-44 secret key invalid: {e:?}"))
                })?;
            let sig = mldsa::sign_with_context(&sk, data, b"qualia.fiduciary.v1").map_err(|e| {
                CryptographicError::SignatureError(format!("ML-DSA-44 sign failed: {e:?}"))
            })?;
            Ok(sig.as_bytes().to_vec())
        }
        KeyAlgorithm::QECP => {
            use qualia_crypto::network::qecp::{
                sign_qecp87, QecpProof87, QecpSecretKey87, QECP_PROOF87_WIRE_LEN,
            };
            use qualia_crypto::network::types::ML_DSA_87_SK_LEN;
            if private_key.key_data.len() != ML_DSA_87_SK_LEN + 32 {
                return Err(CryptographicError::InvalidKey(format!(
                    "QECP secret key must be {} bytes",
                    ML_DSA_87_SK_LEN + 32
                )));
            }
            let mut mldsa87_sk = Zeroizing::new([0u8; ML_DSA_87_SK_LEN]);
            mldsa87_sk.copy_from_slice(&private_key.key_data[..ML_DSA_87_SK_LEN]);
            let mut ed25519_seed = Zeroizing::new([0u8; 32]);
            ed25519_seed.copy_from_slice(&private_key.key_data[ML_DSA_87_SK_LEN..]);
            let sk = QecpSecretKey87 {
                mldsa87_sk: *mldsa87_sk,
                ed25519_seed: *ed25519_seed,
            };
            let mut proof = QecpProof87::zeroed();
            sign_qecp87(&sk, data, b"qualia.qecp.v1", &mut proof).map_err(|e| {
                CryptographicError::SignatureError(format!("QECP sign failed: {e:?}"))
            })?;
            let mut wire = [0u8; QECP_PROOF87_WIRE_LEN];
            proof.encode_into(&mut wire);
            Ok(wire.to_vec())
        }
        alg if alg.as_slh_dsa_variant().is_some() => {
            let variant = alg.as_slh_dsa_variant().expect("checked Some");
            let sk = SlhDsaSecretKey::try_from_slice(variant, &private_key.key_data).map_err(
                |e| {
                    CryptographicError::InvalidKey(format!(
                        "{alg:?} secret key must be {} bytes ({e:?})",
                        variant.sk_len()
                    ))
                },
            )?;
            let sig = slh_dsa::sign_hedged(&sk, data, b"").map_err(|e| {
                CryptographicError::SignatureError(format!("{alg:?} sign failed: {e:?}"))
            })?;
            Ok(sig.into_bytes())
        }
        KeyAlgorithm::ECDSA => {
            #[cfg(feature = "interop-crypto")]
            {
                use qualia_crypto::fiduciary_crypto::InteropEcdsaSigner;
                let signer = InteropEcdsaSigner::from_secret_key(&private_key.key_data)
                    .map_err(|e| CryptographicError::SignatureError(e.to_string()))?;
                let sig = signer
                    .sign(data)
                    .map_err(|e| CryptographicError::SignatureError(e.to_string()))?;
                Ok(sig.sig_bytes)
            }
            #[cfg(not(feature = "interop-crypto"))]
            {
                Err(CryptographicError::UnsupportedAlgorithm(
                    "ECDSA requires interop-crypto feature".to_string(),
                ))
            }
        }
        KeyAlgorithm::RSA => {
            #[cfg(feature = "interop-crypto")]
            {
                use rsa::pkcs1v15::SigningKey;
                use rsa::sha2::Sha256;
                use rsa::signature::{SignatureEncoding, Signer};
                use rsa::{pkcs8::DecodePrivateKey, RsaPrivateKey};
                let priv_key = RsaPrivateKey::from_pkcs8_der(&private_key.key_data)
                    .map_err(|e| CryptographicError::SignatureError(e.to_string()))?;
                let signing_key = SigningKey::<Sha256>::new(priv_key);
                Ok(signing_key.sign(data).to_bytes().to_vec())
            }
            #[cfg(not(feature = "interop-crypto"))]
            {
                Err(CryptographicError::UnsupportedAlgorithm(
                    "RSA requires interop-crypto feature".to_string(),
                ))
            }
        }
        KeyAlgorithm::EdDSA => {
            let hash = compute_data_hash(data)?;
            sign_hash(private_key, &hash)
        }
        alg if alg.is_key_agreement() => Err(CryptographicError::UnsupportedAlgorithm(
            "key agreement keys cannot sign or verify".into(),
        )),
        KeyAlgorithm::AES
        | KeyAlgorithm::ChaCha20
        | KeyAlgorithm::SHA256
        | KeyAlgorithm::SHA512
        | KeyAlgorithm::BLAKE3 => Err(CryptographicError::UnsupportedAlgorithm(format!(
            "{:?} is a symmetric or hash algorithm and cannot sign digital signatures",
            private_key.key_algorithm
        ))),
        other => Err(CryptographicError::UnsupportedAlgorithm(format!(
            "{other:?} signing is not supported"
        ))),
    }
}

pub(super) fn dispatch_verify(
    public_key: &Key,
    signature: &Signature,
    data: &[u8],
) -> Result<bool, CryptographicError> {
    if public_key.key_algorithm.is_key_agreement() {
        return Err(CryptographicError::UnsupportedAlgorithm(
            "key agreement keys cannot sign or verify".into(),
        ));
    }
    if matches!(
        public_key.key_algorithm,
        KeyAlgorithm::AES
            | KeyAlgorithm::ChaCha20
            | KeyAlgorithm::SHA256
            | KeyAlgorithm::SHA512
            | KeyAlgorithm::BLAKE3
    ) {
        return Err(CryptographicError::UnsupportedAlgorithm(format!(
            "{:?} is a symmetric or hash algorithm and cannot verify digital signatures",
            public_key.key_algorithm
        )));
    }
    if public_key.key_algorithm != signature.algorithm {
        return Err(CryptographicError::InvalidKey(format!(
            "algorithm mismatch: public key is {:?}, signature is {:?}",
            public_key.key_algorithm, signature.algorithm
        )));
    }

    match public_key.key_algorithm {
        KeyAlgorithm::MLDSA => {
            let ctx = fiduciary_context();
            let sig = MlDsaSignature {
                sig_bytes: signature.signature.clone(),
            };
            MlDsaSigner::verify_with_public(&public_key.key_data, data, &sig, &ctx).map_err(|e| {
                CryptographicError::SignatureError(format!("ML-DSA verify failed: {e}"))
            })
        }
        KeyAlgorithm::MLDSA87 => {
            use qualia_crypto::network::types::{ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN};
            let pk_arr: [u8; ML_DSA_87_PK_LEN] =
                public_key.key_data.as_slice().try_into().map_err(|_| {
                    CryptographicError::InvalidKey(format!(
                        "ML-DSA-87 public key must be {ML_DSA_87_PK_LEN} bytes"
                    ))
                })?;
            if signature.signature.len() != ML_DSA_87_SIG_LEN {
                return Ok(false);
            }
            let mut sig_arr = [0u8; ML_DSA_87_SIG_LEN];
            sig_arr.copy_from_slice(&signature.signature);
            Ok(qualia_crypto::network::mldsa87::verify(
                &pk_arr,
                data,
                b"qualia.fiduciary.v1",
                &sig_arr,
            )
            .is_ok())
        }
        KeyAlgorithm::MlDsa44 => {
            let pk = MlDsaPublicKey::try_from_slice(MlDsaVariant::MlDsa44, &public_key.key_data)
                .map_err(|e| {
                    CryptographicError::InvalidKey(format!("ML-DSA-44 public key invalid: {e:?}"))
                })?;
            if signature.signature.len() != ML_DSA_44_SIG_LEN {
                return Ok(false);
            }
            let Ok(sig) =
                NetMlDsaSignature::try_from_slice(MlDsaVariant::MlDsa44, &signature.signature)
            else {
                return Ok(false);
            };
            Ok(mldsa::verify_with_context(&pk, data, b"qualia.fiduciary.v1", &sig).is_ok())
        }
        KeyAlgorithm::QECP => {
            use qualia_crypto::network::qecp::{verify_qecp87, QecpProof87, QecpPublicKey87};
            use qualia_crypto::network::types::ML_DSA_87_PK_LEN;
            if public_key.key_data.len() != ML_DSA_87_PK_LEN + 32 {
                return Err(CryptographicError::InvalidKey(format!(
                    "QECP public key must be {} bytes",
                    ML_DSA_87_PK_LEN + 32
                )));
            }
            let mut mldsa87_pk = [0u8; ML_DSA_87_PK_LEN];
            mldsa87_pk.copy_from_slice(&public_key.key_data[..ML_DSA_87_PK_LEN]);
            let mut ed25519_pk = [0u8; 32];
            ed25519_pk.copy_from_slice(&public_key.key_data[ML_DSA_87_PK_LEN..]);
            let pk = QecpPublicKey87 {
                mldsa87_pk,
                ed25519_pk,
            };
            Ok(match QecpProof87::decode_slice(&signature.signature) {
                Ok(proof) => verify_qecp87(&pk, data, b"qualia.qecp.v1", &proof).is_ok(),
                Err(_) => false,
            })
        }
        alg if alg.as_slh_dsa_variant().is_some() => {
            let variant = alg.as_slh_dsa_variant().expect("checked Some");
            let pk = SlhDsaPublicKey::try_from_slice(variant, &public_key.key_data).map_err(
                |e| {
                    CryptographicError::InvalidKey(format!(
                        "{alg:?} public key must be {} bytes ({e:?})",
                        variant.pk_len()
                    ))
                },
            )?;
            if signature.signature.len() != variant.sig_len() {
                return Ok(false);
            }
            Ok(slh_dsa::verify_slice(&pk, data, b"", &signature.signature).is_ok())
        }
        KeyAlgorithm::ECDSA => {
            #[cfg(feature = "interop-crypto")]
            {
                use qualia_crypto::fiduciary_crypto::{InteropEcdsaSignature, InteropEcdsaSigner};
                let signer = InteropEcdsaSigner::from_public_key(&public_key.key_data)
                    .map_err(|e| CryptographicError::SignatureError(e.to_string()))?;
                let sig = InteropEcdsaSignature {
                    sig_bytes: signature.signature.clone(),
                };
                signer
                    .verify(data, &sig)
                    .map_err(|e| CryptographicError::SignatureError(e.to_string()))
            }
            #[cfg(not(feature = "interop-crypto"))]
            {
                Err(CryptographicError::UnsupportedAlgorithm(
                    "ECDSA requires interop-crypto feature".to_string(),
                ))
            }
        }
        KeyAlgorithm::RSA => {
            #[cfg(feature = "interop-crypto")]
            {
                use rsa::pkcs1v15::{Signature as RsaSignature, VerifyingKey};
                use rsa::sha2::Sha256;
                use rsa::signature::Verifier;
                use rsa::{pkcs8::DecodePublicKey, RsaPublicKey};
                let pub_key = RsaPublicKey::from_public_key_der(&public_key.key_data)
                    .map_err(|e| CryptographicError::SignatureError(e.to_string()))?;
                let verifying_key = VerifyingKey::<Sha256>::new(pub_key);
                let sig = RsaSignature::try_from(signature.signature.as_slice())
                    .map_err(|e| CryptographicError::SignatureError(e.to_string()))?;
                Ok(verifying_key.verify(data, &sig).is_ok())
            }
            #[cfg(not(feature = "interop-crypto"))]
            {
                Err(CryptographicError::UnsupportedAlgorithm(
                    "RSA requires interop-crypto feature".to_string(),
                ))
            }
        }
        KeyAlgorithm::EdDSA => {
            let hash = compute_data_hash(data)?;
            verify_hash_signature(public_key, &signature.signature, &hash)
        }
        other => Err(CryptographicError::UnsupportedAlgorithm(format!(
            "{other:?} verification is not supported"
        ))),
    }
}

pub(super) fn dispatch_sign_archival_root(
    private_key: &Key,
    header: &ArchivalSealHeader,
) -> Result<Vec<u8>, CryptographicError> {
    let expected_variant = header.profile.variant();
    if private_key.key_algorithm.as_slh_dsa_variant() != Some(expected_variant) {
        return Err(CryptographicError::InvalidKey(format!(
            "archival profile {:?} requires SLH-DSA variant {:?}, got {:?}",
            header.profile, expected_variant, private_key.key_algorithm
        )));
    }
    let sk = SlhDsaSecretKey::try_from_slice(expected_variant, &private_key.key_data).map_err(
        |e| CryptographicError::InvalidKey(format!("invalid SLH-DSA archival key: {e:?}")),
    )?;
    let sig = seal_archival_root(&sk, header).map_err(|e| {
        CryptographicError::SignatureError(format!("archival root seal failed: {e:?}"))
    })?;
    Ok(sig.into_bytes())
}

pub(super) fn dispatch_verify_archival_root(
    public_key: &Key,
    header: &ArchivalSealHeader,
    signature: &Signature,
) -> Result<bool, CryptographicError> {
    let expected_variant = header.profile.variant();
    if public_key.key_algorithm.as_slh_dsa_variant() != Some(expected_variant)
        || signature.algorithm != public_key.key_algorithm
    {
        return Err(CryptographicError::InvalidKey(format!(
            "archival profile {:?} key/signature algorithm mismatch",
            header.profile
        )));
    }
    let pk = SlhDsaPublicKey::try_from_slice(expected_variant, &public_key.key_data).map_err(
        |e| CryptographicError::InvalidKey(format!("invalid SLH-DSA archival public key: {e:?}")),
    )?;
    let Ok(sig) = SlhDsaSignature::try_from_slice(expected_variant, &signature.signature) else {
        return Ok(false);
    };
    Ok(verify_archival_root(&pk, header, &sig).is_ok())
}

fn compute_data_hash(data: &[u8]) -> Result<Vec<u8>, CryptographicError> {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(data);
    Ok(hasher.finalize().to_vec())
}

fn sign_hash(private_key: &Key, hash: &[u8]) -> Result<Vec<u8>, CryptographicError> {
    use ed25519_dalek::{Signer, SigningKey};
    if private_key.key_data.len() < 32 {
        return Err(CryptographicError::InvalidKey(
            "Private key too short for signing".to_string(),
        ));
    }
    let mut seed = Zeroizing::new([0u8; 32]);
    seed.copy_from_slice(&private_key.key_data[..32]);
    let signing_key = SigningKey::from_bytes(&seed);
    let sig = signing_key.sign(hash);
    Ok(sig.to_bytes().to_vec())
}

fn verify_hash_signature(
    public_key: &Key,
    signature: &[u8],
    hash: &[u8],
) -> Result<bool, CryptographicError> {
    use ed25519_dalek::{Signature as EdSig, Verifier, VerifyingKey};
    if public_key.key_data.len() < 32 {
        return Err(CryptographicError::InvalidKey(
            "Public key too short for verification".to_string(),
        ));
    }
    let mut key_bytes = [0u8; 32];
    key_bytes.copy_from_slice(&public_key.key_data[..32]);
    let verifying_key = VerifyingKey::from_bytes(&key_bytes)
        .map_err(|e| CryptographicError::InvalidKey(e.to_string()))?;
    if signature.len() != 64 {
        return Ok(false);
    }
    let mut sig_bytes = [0u8; 64];
    sig_bytes.copy_from_slice(signature);
    let sig = EdSig::from_bytes(&sig_bytes);
    Ok(verifying_key.verify(hash, &sig).is_ok())
}
