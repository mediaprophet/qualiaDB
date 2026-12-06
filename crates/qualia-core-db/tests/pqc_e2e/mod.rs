//! Shared opaque-box E2E test harness and module wiring for QualiaDB PQC.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

pub mod fips_primitives;
pub mod hybrid_handshake_hpke;
#[cfg(any(
    feature = "pqc-fndsa",
    feature = "pqc-hqc",
    feature = "pqc-stateful-hbs",
    feature = "pqc-alt"
))]
pub mod alt_pqc;
pub mod envelopes_threshold;
pub mod privacy_zk;
pub mod vectors_hardening_policy;
pub mod pairwise_matrix;
pub mod scenarios;

use sha2::{Digest, Sha256};

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
pub fn crypto_vectors_root() -> std::path::PathBuf {
    match std::env::var_os("PQC_CRYPTO_VECTORS_DIR") {
        Some(val) if !val.is_empty() => std::path::PathBuf::from(val),
        _ => std::path::PathBuf::from(r"C:\github\crypto"),
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
pub fn ensure_external_vectors_available() -> bool {
    let root = crypto_vectors_root();
    let acvp_dir = root
        .join("ACVP-Server-master")
        .join("gen-val")
        .join("json-files");
    let wycheproof_dir = root.join("wycheproof-main").join("testvectors_v1");

    if acvp_dir.is_dir() && wycheproof_dir.is_dir() {
        return true;
    }

    if std::env::var("PQC_ALLOW_MISSING_EXTERNAL_VECTORS").as_deref() == Ok("1") {
        return false;
    }

    panic!(
        "External PQC test vector directories missing under '{}': expected '{}' (dir={}) and '{}' (dir={}). Set PQC_CRYPTO_VECTORS_DIR or PQC_ALLOW_MISSING_EXTERNAL_VECTORS=1.",
        root.display(),
        acvp_dir.display(),
        acvp_dir.is_dir(),
        wycheproof_dir.display(),
        wycheproof_dir.is_dir(),
    );
}

#[cfg(not(target_arch = "wasm32"))]
fn read_json_file(path: &std::path::Path) -> serde_json::Value {
    let bytes = std::fs::read(path).unwrap_or_else(|err| {
        panic!("Failed to read JSON vector file '{}': {}", path.display(), err)
    });
    serde_json::from_slice(&bytes).unwrap_or_else(|err| {
        panic!(
            "Failed to parse JSON vector file '{}': {}",
            path.display(),
            err
        )
    })
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
pub fn load_acvp_pair(folder: &str) -> (serde_json::Value, serde_json::Value) {
    let base = crypto_vectors_root()
        .join("ACVP-Server-master")
        .join("gen-val")
        .join("json-files")
        .join(folder);
    let prompt = read_json_file(&base.join("prompt.json"));
    let expected = read_json_file(&base.join("expectedResults.json"));
    (prompt, expected)
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
pub fn load_wycheproof(filename: &str) -> serde_json::Value {
    let path = crypto_vectors_root()
        .join("wycheproof-main")
        .join("testvectors_v1")
        .join(filename);
    read_json_file(&path)
}

#[allow(dead_code)]
pub fn det_seed(tag: u64) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"qualia-pqc-e2e-seed-v1");
    hasher.update(tag.to_le_bytes());
    hasher.finalize().into()
}

#[allow(dead_code)]
pub fn det_bytes(tag: u64, len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    let mut counter: u64 = 0;
    while out.len() < len {
        let mut hasher = Sha256::new();
        hasher.update(b"qualia-pqc-e2e-bytes-v1");
        hasher.update(tag.to_le_bytes());
        hasher.update(counter.to_le_bytes());
        let block: [u8; 32] = hasher.finalize().into();
        let take = (len - out.len()).min(block.len());
        out.extend_from_slice(&block[..take]);
        counter += 1;
    }
    out
}

#[allow(dead_code)]
pub fn hex_decode(s: &str) -> Vec<u8> {
    hex::decode(s).unwrap_or_else(|err| panic!("Invalid hex input (len={}): {}", s.len(), err))
}

#[allow(dead_code)]
pub fn hex_encode(b: &[u8]) -> String {
    hex::encode(b)
}

#[allow(dead_code)]
pub fn assert_redacted_debug(debug_str: &str, secret_bytes: &[u8]) {
    if secret_bytes.len() < 8 {
        return;
    }
    let lower = hex::encode(secret_bytes);
    let upper = lower.to_ascii_uppercase();
    assert!(
        !debug_str.contains(&lower),
        "Debug output leaked full secret (lowercase hex)"
    );
    assert!(
        !debug_str.contains(&upper),
        "Debug output leaked full secret (uppercase hex)"
    );
    for offset in (0..=lower.len() - 16).step_by(2) {
        let win_lower = &lower[offset..offset + 16];
        let win_upper = &upper[offset..offset + 16];
        assert!(
            !debug_str.contains(win_lower),
            "Debug output leaked >=8-byte secret window (lowercase hex) at byte offset {}",
            offset / 2
        );
        assert!(
            !debug_str.contains(win_upper),
            "Debug output leaked >=8-byte secret window (uppercase hex) at byte offset {}",
            offset / 2
        );
    }
}

#[allow(dead_code)]
pub fn make_test_quin(
    subject: u64,
    predicate: u64,
    object: u64,
    context: u64,
    metadata: u64,
) -> qualia_core_db::NQuin {
    let mut quin = qualia_core_db::NQuin {
        subject,
        predicate,
        object,
        context,
        metadata,
        parity: 0,
    };
    quin.recalculate_parity();
    assert!(
        quin.verify_ecc_parity(),
        "NQuin ECC parity verification failed"
    );
    quin
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
pub fn sign_pair_for_test(
    binding: &qualia_core_db::crypto::network::cose::Binding<'_>,
    ml_sk: &qualia_core_db::crypto::network::mldsa::MlDsaSecretKey,
    ed_seed: &[u8; 32],
    out: &mut [u8],
) -> Result<usize, qualia_core_db::crypto::network::errors::CryptoError> {
    use ed25519_dalek::{Signer, SigningKey};
    use qualia_core_db::crypto::network::cose::{
        encode_binding, encode_pair, sig_structure_into, PairSignatures, ED25519,
        MAX_BINDING_BYTES, MAX_SIG_STRUCTURE_BYTES, ML_DSA_65,
    };
    use qualia_core_db::crypto::network::mldsa;
    use qualia_core_db::crypto::network::types::ML_DSA_65_SIG_LEN;

    let mut payload = [0u8; MAX_BINDING_BYTES];
    let n = encode_binding(binding, &mut payload)?;
    let mut sig_struct = [0u8; MAX_SIG_STRUCTURE_BYTES];
    let ml_len = sig_structure_into(
        ML_DSA_65,
        &binding.key_ids.ml_dsa_65,
        &payload[..n],
        &mut sig_struct,
    )?;
    let ml_sig = mldsa::sign_deterministic(ml_sk, &sig_struct[..ml_len], b"")?;
    let mut ml_arr = [0u8; ML_DSA_65_SIG_LEN];
    ml_arr.copy_from_slice(ml_sig.as_bytes());

    let ed_len = sig_structure_into(
        ED25519,
        &binding.key_ids.ed25519,
        &payload[..n],
        &mut sig_struct,
    )?;
    let ed_arr = SigningKey::from_bytes(ed_seed)
        .sign(&sig_struct[..ed_len])
        .to_bytes();

    let sigs = PairSignatures {
        ml_dsa_65: ml_arr,
        ed25519: ed_arr,
    };
    encode_pair(&payload[..n], &sigs, out)
}
