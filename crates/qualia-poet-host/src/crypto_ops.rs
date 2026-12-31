//! Post-Quantum & Classical Cryptographic Host Operations for VibeScript (`crypto.*`).
//!
//! Extracted from `poet_host/mod.rs` per `AGENTS.md` §0-B (<500 lines) to support:
//! - `"QECP"` / `"ED25519+ML-DSA-87"`: CNSA 2.0 hybrid `Ed25519 + ML-DSA-87` (`QecpProof87`)
//! - `"ML-DSA-87"`: NIST FIPS 204 Category 5 lattice signature
//! - `"ML-DSA-65"` / `"ML-DSA"`: NIST FIPS 204 Category 3 lattice signature
//! - `"Ed25519"` / `"EdDSA"`: Classical 64-byte Ed25519 signature

use qualia_core_db::crypto::network::qecp::{
    sign_qecp87, verify_qecp87, QecpProof87, QecpPublicKey87, QecpSecretKey87,
    QECP_PROOF87_WIRE_LEN,
};
use qualia_core_db::crypto::network::types::{
    ED25519_PK_LEN, ED25519_SIG_LEN, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN, ML_DSA_87_PK_LEN,
    ML_DSA_87_SIG_LEN,
};
use vibe::{Diagnostic, Span, Value};

use super::PoetSnapshot;

const VIBE_CRYPTO_CTX: &[u8] = b"poet.vibe.crypto.v1";
const VIBE_QECP_DERIVE_DOMAIN: &[u8] = b"poet.vibe.crypto.qecp.v1";

impl PoetSnapshot {
    /// `crypto.sign` — signs `data` with key identified by `key_id` (`key:qecp:*`,
    /// `key:mldsa87:*`, `key:mldsa65:*`, or `key:ed25519:*` / legacy Ed25519 ids).
    pub(super) fn crypto_sign_impl(
        &mut self,
        key_id: &str,
        data: &str,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let seed = *self.key_vault.get(key_id).ok_or_else(|| {
            Diagnostic::new(
                vibe::DiagCode::E702,
                span,
                format!("crypto.sign: key '{key_id}' not found in key vault"),
            )
        })?;

        if key_id.starts_with("key:qecp:") {
            let (sk, _pk) = QecpSecretKey87::derive_from_master_seed(&seed, VIBE_QECP_DERIVE_DOMAIN);
            let mut proof = QecpProof87::zeroed();
            sign_qecp87(&sk, data.as_bytes(), VIBE_CRYPTO_CTX, &mut proof).map_err(|e| {
                Diagnostic::new(
                    vibe::DiagCode::E100,
                    span,
                    format!("crypto.sign: QECP signing failed: {e:?}"),
                )
            })?;
            let mut wire = [0u8; QECP_PROOF87_WIRE_LEN];
            proof.encode_into(&mut wire);
            Ok(Value::String(vibe::crypto::to_hex(&wire)))
        } else if key_id.starts_with("key:mldsa87:") {
            let (sk, _pk) = qualia_core_db::crypto::network::mldsa87::keygen_from_seed(&seed);
            let mut sig = [0u8; ML_DSA_87_SIG_LEN];
            qualia_core_db::crypto::network::mldsa87::sign(&sk, data.as_bytes(), VIBE_CRYPTO_CTX, &mut sig)
                .map_err(|e| {
                    Diagnostic::new(
                        vibe::DiagCode::E100,
                        span,
                        format!("crypto.sign: ML-DSA-87 signing failed: {e:?}"),
                    )
                })?;
            Ok(Value::String(vibe::crypto::to_hex(&sig)))
        } else if key_id.starts_with("key:mldsa65:") {
            use fips204::ml_dsa_65;
            use fips204::traits::{KeyGen, SerDes};
            let (_pk, sk) = ml_dsa_65::KG::keygen_from_seed(&seed);
            let sk_bytes = sk.into_bytes();
            let mut sig = [0u8; ML_DSA_65_SIG_LEN];
            qualia_core_db::crypto::network::mldsa::sign(
                &sk_bytes,
                data.as_bytes(),
                VIBE_CRYPTO_CTX,
                &mut sig,
            )
            .map_err(|e| {
                Diagnostic::new(
                    vibe::DiagCode::E100,
                    span,
                    format!("crypto.sign: ML-DSA-65 signing failed: {e:?}"),
                )
            })?;
            Ok(Value::String(vibe::crypto::to_hex(&sig)))
        } else {
            use ed25519_dalek::Signer;
            let signing_key = ed25519_dalek::SigningKey::from_bytes(&seed);
            let signature = signing_key.sign(data.as_bytes());
            Ok(Value::String(vibe::crypto::to_hex(&signature.to_bytes())))
        }
    }

    /// `crypto.verify` — verifies `data` against `signature_hex` using `key_id` or raw public key hex
    /// across `QECP` (`Ed25519 + ML-DSA-87`), `ML-DSA-87`, `ML-DSA-65`, and `Ed25519`.
    pub(super) fn crypto_verify_impl(
        &mut self,
        key_id: &str,
        data: &str,
        signature_hex: &str,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let sig_bytes = vibe::crypto::from_hex(signature_hex).ok_or_else(|| {
            Diagnostic::new(
                vibe::DiagCode::E100,
                span,
                "crypto.verify: invalid signature hex",
            )
        })?;

        if let Some(seed) = self.key_vault.get(key_id).copied() {
            if key_id.starts_with("key:qecp:") {
                let (_sk, pk) =
                    QecpSecretKey87::derive_from_master_seed(&seed, VIBE_QECP_DERIVE_DOMAIN);
                let valid = match QecpProof87::decode_slice(&sig_bytes) {
                    Ok(proof) => verify_qecp87(&pk, data.as_bytes(), VIBE_CRYPTO_CTX, &proof).is_ok(),
                    Err(_) => false,
                };
                return Ok(Value::Bool(valid));
            } else if key_id.starts_with("key:mldsa87:") {
                let (_sk, pk) = qualia_core_db::crypto::network::mldsa87::keygen_from_seed(&seed);
                let Ok(sig_arr) = <[u8; ML_DSA_87_SIG_LEN]>::try_from(sig_bytes.as_slice()) else {
                    return Ok(Value::Bool(false));
                };
                let valid = qualia_core_db::crypto::network::mldsa87::verify(
                    &pk,
                    data.as_bytes(),
                    VIBE_CRYPTO_CTX,
                    &sig_arr,
                )
                .is_ok();
                return Ok(Value::Bool(valid));
            } else if key_id.starts_with("key:mldsa65:") {
                use fips204::ml_dsa_65;
                use fips204::traits::{KeyGen, SerDes};
                let (pk, _sk) = ml_dsa_65::KG::keygen_from_seed(&seed);
                let pk_bytes = pk.into_bytes();
                let Ok(sig_arr) = <[u8; ML_DSA_65_SIG_LEN]>::try_from(sig_bytes.as_slice()) else {
                    return Ok(Value::Bool(false));
                };
                let valid = qualia_core_db::crypto::network::mldsa::verify(
                    &pk_bytes,
                    data.as_bytes(),
                    VIBE_CRYPTO_CTX,
                    &sig_arr,
                )
                .is_ok();
                return Ok(Value::Bool(valid));
            } else {
                use ed25519_dalek::Verifier;
                let vk = ed25519_dalek::SigningKey::from_bytes(&seed).verifying_key();
                let sig_arr: [u8; ED25519_SIG_LEN] = sig_bytes.try_into().map_err(|_| {
                    Diagnostic::new(
                        vibe::DiagCode::E100,
                        span,
                        "crypto.verify: signature must be 64 bytes",
                    )
                })?;
                let sig = ed25519_dalek::Signature::from_bytes(&sig_arr);
                return Ok(Value::Bool(vk.verify(data.as_bytes(), &sig).is_ok()));
            }
        }

        // Raw public-key hex verification dispatched by exact public-key byte length
        let vk_bytes = vibe::crypto::from_hex(key_id).ok_or_else(|| {
            Diagnostic::new(
                vibe::DiagCode::E702,
                span,
                format!("crypto.verify: unknown key id or invalid hex '{key_id}'"),
            )
        })?;

        match vk_bytes.len() {
            len if len == ML_DSA_87_PK_LEN + ED25519_PK_LEN => {
                let mut mldsa87_pk = [0u8; ML_DSA_87_PK_LEN];
                mldsa87_pk.copy_from_slice(&vk_bytes[..ML_DSA_87_PK_LEN]);
                let mut ed25519_pk = [0u8; ED25519_PK_LEN];
                ed25519_pk.copy_from_slice(&vk_bytes[ML_DSA_87_PK_LEN..]);
                let pk = QecpPublicKey87 {
                    mldsa87_pk,
                    ed25519_pk,
                };
                let valid = match QecpProof87::decode_slice(&sig_bytes) {
                    Ok(proof) => verify_qecp87(&pk, data.as_bytes(), VIBE_CRYPTO_CTX, &proof).is_ok(),
                    Err(_) => false,
                };
                Ok(Value::Bool(valid))
            }
            ML_DSA_87_PK_LEN => {
                let mut pk = [0u8; ML_DSA_87_PK_LEN];
                pk.copy_from_slice(&vk_bytes);
                let Ok(sig_arr) = <[u8; ML_DSA_87_SIG_LEN]>::try_from(sig_bytes.as_slice()) else {
                    return Ok(Value::Bool(false));
                };
                Ok(Value::Bool(
                    qualia_core_db::crypto::network::mldsa87::verify(
                        &pk,
                        data.as_bytes(),
                        VIBE_CRYPTO_CTX,
                        &sig_arr,
                    )
                    .is_ok(),
                ))
            }
            ML_DSA_65_PK_LEN => {
                let mut pk = [0u8; ML_DSA_65_PK_LEN];
                pk.copy_from_slice(&vk_bytes);
                let Ok(sig_arr) = <[u8; ML_DSA_65_SIG_LEN]>::try_from(sig_bytes.as_slice()) else {
                    return Ok(Value::Bool(false));
                };
                Ok(Value::Bool(
                    qualia_core_db::crypto::network::mldsa::verify(
                        &pk,
                        data.as_bytes(),
                        VIBE_CRYPTO_CTX,
                        &sig_arr,
                    )
                    .is_ok(),
                ))
            }
            ED25519_PK_LEN => {
                use ed25519_dalek::Verifier;
                let mut vk_arr = [0u8; ED25519_PK_LEN];
                vk_arr.copy_from_slice(&vk_bytes);
                let vk = ed25519_dalek::VerifyingKey::from_bytes(&vk_arr).map_err(|e| {
                    Diagnostic::new(
                        vibe::DiagCode::E100,
                        span,
                        format!("crypto.verify: invalid verifying key: {e}"),
                    )
                })?;
                let sig_arr: [u8; ED25519_SIG_LEN] = sig_bytes.try_into().map_err(|_| {
                    Diagnostic::new(
                        vibe::DiagCode::E100,
                        span,
                        "crypto.verify: signature must be 64 bytes",
                    )
                })?;
                let sig = ed25519_dalek::Signature::from_bytes(&sig_arr);
                Ok(Value::Bool(vk.verify(data.as_bytes(), &sig).is_ok()))
            }
            _ => Err(Diagnostic::new(
                vibe::DiagCode::E100,
                span,
                "crypto.verify: verifying key must be 32 (Ed25519), 1952 (ML-DSA-65), 2592 (ML-DSA-87), or 2624 (QECP) bytes",
            )),
        }
    }

    /// `crypto.generate_key` — generates a `QECP` (`Ed25519+ML-DSA-87`), `ML-DSA-87`,
    /// `ML-DSA-65`, or `Ed25519` keypair and registers its 32-byte seed in the vault.
    pub(super) fn crypto_generate_key_impl(
        &mut self,
        algorithm: &str,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let mut seed = [0u8; 32];
        if let Err(e) = getrandom::fill(&mut seed) {
            return Err(Diagnostic::new(
                vibe::DiagCode::E100,
                span,
                format!("crypto.generate_key: OS entropy failed: {e}"),
            ));
        }

        let algo_upper = algorithm.trim().to_ascii_uppercase();
        let (key_id, pk_hex, canonical_alg) = match algo_upper.as_str() {
            "QECP" | "ED25519+ML-DSA-87" | "ML-DSA-87+ED25519" => {
                let (_sk, pk) =
                    QecpSecretKey87::derive_from_master_seed(&seed, VIBE_QECP_DERIVE_DOMAIN);
                let mut pk_bytes = Vec::with_capacity(ML_DSA_87_PK_LEN + ED25519_PK_LEN);
                pk_bytes.extend_from_slice(&pk.mldsa87_pk);
                pk_bytes.extend_from_slice(&pk.ed25519_pk);
                (
                    format!("key:qecp:{}", self.key_vault.len()),
                    vibe::crypto::to_hex(&pk_bytes),
                    "QECP",
                )
            }
            "ML-DSA-87" | "MLDSA87" => {
                let (_sk, pk) = qualia_core_db::crypto::network::mldsa87::keygen_from_seed(&seed);
                (
                    format!("key:mldsa87:{}", self.key_vault.len()),
                    vibe::crypto::to_hex(&pk),
                    "ML-DSA-87",
                )
            }
            "ML-DSA-65" | "ML-DSA" | "MLDSA65" | "MLDSA" => {
                use fips204::ml_dsa_65;
                use fips204::traits::{KeyGen, SerDes};
                let (pk, _sk) = ml_dsa_65::KG::keygen_from_seed(&seed);
                (
                    format!("key:mldsa65:{}", self.key_vault.len()),
                    vibe::crypto::to_hex(&pk.into_bytes()),
                    "ML-DSA-65",
                )
            }
            "ED25519" | "EDDSA" => {
                let signing_key = ed25519_dalek::SigningKey::from_bytes(&seed);
                let verifying_key = signing_key.verifying_key();
                (
                    format!("key:ed25519:{}", self.key_vault.len()),
                    vibe::crypto::to_hex(verifying_key.as_bytes()),
                    "Ed25519",
                )
            }
            _ => {
                return Err(Diagnostic::new(
                    vibe::DiagCode::E100,
                    span,
                    format!(
                        "crypto.generate_key: unsupported algorithm '{algorithm}', expected 'QECP', 'ML-DSA-87', 'ML-DSA-65', or 'Ed25519'"
                    ),
                ));
            }
        };

        self.key_vault.insert(key_id.clone(), seed);
        let mut record = std::collections::BTreeMap::new();
        record.insert("key_id".to_string(), Value::String(key_id));
        record.insert("public_key".to_string(), Value::String(pk_hex));
        record.insert("algorithm".to_string(), Value::String(canonical_alg.to_string()));
        Ok(Value::Record(record))
    }
}
