//! Opaque-box E2E tests for E2E-1:
//! - F1: FIPS 203 ML-KEM 512/768/1024 + `pq_kem_shim`
//! - F2: FIPS 204 ML-DSA 44/65/87 + HashML-DSA
//! - F3: FIPS 205 SLH-DSA (12 variants) + ArchivalRootProfile + `cryptographic_library`
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use qualia_core_db::crypto::network::errors::CryptoError;
use qualia_core_db::crypto::network::kem::{
    self, MlKem1024Secret, MlKem512Secret, MlKem768Secret, MlKemCiphertext, MlKemPublicKey,
    MlKemSecretKey, MlKemSharedSecret, MlKemVariant,
};
use qualia_core_db::crypto::network::mldsa::{
    self, HashMlDsaAlg, MlDsaPublicKey, MlDsaSecretKey, MlDsaSignature, MlDsaVariant,
};
use qualia_core_db::crypto::network::mldsa87;
use qualia_core_db::crypto::network::slh_dsa::{
    self, ArchivalRootProfile, HashSlhDsaAlg, SlhDsaPublicKey, SlhDsaSecretKey, SlhDsaSignature,
    SlhDsaVariant,
};
use qualia_core_db::crypto::network::types::{
    ML_DSA_65_SIG_LEN, ML_DSA_87_SIG_LEN, ML_KEM_1024_CT_LEN, ML_KEM_1024_PK_LEN,
    ML_KEM_1024_SK_LEN, ML_KEM_768_CT_LEN, ML_KEM_768_PK_LEN, ML_KEM_768_SK_LEN, ML_KEM_SS_LEN,
};
#[cfg(feature = "pq-kem")]
use qualia_core_db::crypto::pq_kem_shim::{
    self, KemCiphertext, KemError, KemPublicKey, KemSecretKey, KemSharedSecret, KemVariant,
    PostQuantumSerialize,
};
use qualia_core_db::specialized_libs::cryptographic_library::{
    CryptographicLibrary, KeyAlgorithm, KeyGenerator, KeyManager, KeyType, SecurityLevel,
    SignatureEngine,
};
use zeroize::Zeroize;

use super::{assert_redacted_debug, det_bytes, det_seed};
#[cfg(not(target_arch = "wasm32"))]
use super::{ensure_external_vectors_available, hex_decode, load_acvp_pair, load_wycheproof};

const ML_KEM_512_PK_LEN: usize = 800;
const ML_KEM_512_SK_LEN: usize = 1632;
const ML_KEM_512_CT_LEN: usize = 768;

const ML_DSA_44_PK_LEN: usize = 1312;
const ML_DSA_44_SK_LEN: usize = 2560;
const ML_DSA_44_SIG_LEN: usize = 2420;
const ML_DSA_65_PK_LEN: usize = 1952;
const ML_DSA_65_SK_LEN: usize = 4032;
const ML_DSA_87_PK_LEN: usize = 2592;
const ML_DSA_87_SK_LEN: usize = 4896;

const ALL_SLH_VARIANTS: [SlhDsaVariant; 12] = [
    SlhDsaVariant::Sha2_128s,
    SlhDsaVariant::Sha2_128f,
    SlhDsaVariant::Sha2_192s,
    SlhDsaVariant::Sha2_192f,
    SlhDsaVariant::Sha2_256s,
    SlhDsaVariant::Sha2_256f,
    SlhDsaVariant::Shake128s,
    SlhDsaVariant::Shake128f,
    SlhDsaVariant::Shake192s,
    SlhDsaVariant::Shake192f,
    SlhDsaVariant::Shake256s,
    SlhDsaVariant::Shake256f,
];

fn kem_lens(variant: MlKemVariant) -> (usize, usize, usize) {
    match variant {
        MlKemVariant::MlKem512 => (ML_KEM_512_PK_LEN, ML_KEM_512_SK_LEN, ML_KEM_512_CT_LEN),
        MlKemVariant::MlKem768 => (ML_KEM_768_PK_LEN, ML_KEM_768_SK_LEN, ML_KEM_768_CT_LEN),
        MlKemVariant::MlKem1024 => (ML_KEM_1024_PK_LEN, ML_KEM_1024_SK_LEN, ML_KEM_1024_CT_LEN),
    }
}

fn dsa_lens(variant: MlDsaVariant) -> (usize, usize, usize) {
    match variant {
        MlDsaVariant::MlDsa44 => (ML_DSA_44_PK_LEN, ML_DSA_44_SK_LEN, ML_DSA_44_SIG_LEN),
        MlDsaVariant::MlDsa65 => (ML_DSA_65_PK_LEN, ML_DSA_65_SK_LEN, ML_DSA_65_SIG_LEN),
        MlDsaVariant::MlDsa87 => (ML_DSA_87_PK_LEN, ML_DSA_87_SK_LEN, ML_DSA_87_SIG_LEN),
    }
}

fn slh_lens(variant: SlhDsaVariant) -> (usize, usize, usize) {
    match variant {
        SlhDsaVariant::Sha2_128s | SlhDsaVariant::Shake128s => (32, 64, 7_856),
        SlhDsaVariant::Sha2_128f | SlhDsaVariant::Shake128f => (32, 64, 17_088),
        SlhDsaVariant::Sha2_192s | SlhDsaVariant::Shake192s => (48, 96, 16_224),
        SlhDsaVariant::Sha2_192f | SlhDsaVariant::Shake192f => (48, 96, 35_664),
        SlhDsaVariant::Sha2_256s | SlhDsaVariant::Shake256s => (64, 128, 29_792),
        SlhDsaVariant::Sha2_256f | SlhDsaVariant::Shake256f => (64, 128, 49_856),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn acvp_expected_test<'a>(
    expected_root: &'a serde_json::Value,
    tg_id: i64,
    tc_id: i64,
) -> &'a serde_json::Value {
    let groups = expected_root["testGroups"]
        .as_array()
        .expect("ACVP expectedResults missing testGroups");
    let group = groups
        .iter()
        .find(|g| g["tgId"].as_i64() == Some(tg_id))
        .expect("ACVP tgId not found in expectedResults");
    group["tests"]
        .as_array()
        .expect("ACVP expected group missing tests")
        .iter()
        .find(|t| t["tcId"].as_i64() == Some(tc_id))
        .expect("ACVP tcId not found in expectedResults")
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_acvp_hash_alg_mldsa(name: &str) -> Option<HashMlDsaAlg> {
    match name {
        "SHA2-256" => Some(HashMlDsaAlg::Sha256),
        "SHA2-512" => Some(HashMlDsaAlg::Sha512),
        "SHAKE-256" => Some(HashMlDsaAlg::Shake256),
        _ => None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_acvp_hash_alg_slh(name: &str) -> Option<HashSlhDsaAlg> {
    match name {
        "SHA2-256" => Some(HashSlhDsaAlg::Sha256),
        "SHA2-512" => Some(HashSlhDsaAlg::Sha512),
        "SHAKE-256" => Some(HashSlhDsaAlg::Shake256),
        _ => None,
    }
}

// ============================================================================
// F1: FIPS 203 ML-KEM 512 / 768 / 1024 + pq_kem_shim
// ============================================================================

#[test]
fn f1_t1_ml_kem_all_variants_keygen_encaps_decaps_roundtrip() {
    for variant in [
        MlKemVariant::MlKem512,
        MlKemVariant::MlKem768,
        MlKemVariant::MlKem1024,
    ] {
        let (exp_pk, exp_sk, exp_ct) = kem_lens(variant);
        let (sk, pk) = kem::generate_keypair_variant(variant).expect("keygen");
        assert_eq!(pk.as_bytes().len(), exp_pk);
        assert_eq!(sk.as_bytes().len(), exp_sk);

        let (ss_enc, ct) = kem::encapsulate_variant(&pk).expect("encapsulate");
        assert_eq!(ct.as_bytes().len(), exp_ct);
        assert_eq!(ss_enc.as_bytes().len(), ML_KEM_SS_LEN);
        assert!(ss_enc.as_bytes().iter().any(|&b| b != 0));

        let ss_dec = kem::decapsulate_variant(&sk, &ct).expect("decapsulate");
        assert_eq!(ss_enc, ss_dec);
        assert_eq!(ss_enc.as_bytes(), ss_dec.as_bytes());
    }
}

#[test]
fn f1_t1_ml_kem_deterministic_kat_and_acvp_fips203() {
    let d = det_seed(101);
    let z = det_seed(102);
    let m = det_seed(103);

    for variant in [
        MlKemVariant::MlKem512,
        MlKemVariant::MlKem768,
        MlKemVariant::MlKem1024,
    ] {
        let (sk1, pk1) = kem::keygen_from_seed(variant, &d, &z).expect("kat keygen 1");
        let (sk2, pk2) = kem::keygen_from_seed(variant, &d, &z).expect("kat keygen 2");
        assert_eq!(pk1.as_bytes(), pk2.as_bytes());
        assert_eq!(sk1.as_bytes(), sk2.as_bytes());

        let (ss1, ct1) = kem::encapsulate_deterministic(variant, &pk1, &m).expect("kat encaps 1");
        let (ss2, ct2) = kem::encapsulate_deterministic(variant, &pk2, &m).expect("kat encaps 2");
        assert_eq!(ct1.as_bytes(), ct2.as_bytes());
        assert_eq!(ss1.as_bytes(), ss2.as_bytes());

        let ss_dec = kem::decapsulate_variant(&sk1, &ct1).expect("kat decaps");
        assert_eq!(ss1, ss_dec);
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        if !ensure_external_vectors_available() {
            return;
        }
        let (kg_prompt, kg_exp) = load_acvp_pair("ML-KEM-keyGen-FIPS203");
        for group in kg_prompt["testGroups"].as_array().unwrap() {
            let tg_id = group["tgId"].as_i64().unwrap();
            let variant = match group["parameterSet"].as_str().unwrap() {
                "ML-KEM-512" => MlKemVariant::MlKem512,
                "ML-KEM-768" => MlKemVariant::MlKem768,
                "ML-KEM-1024" => MlKemVariant::MlKem1024,
                other => panic!("unexpected ML-KEM parameterSet: {other}"),
            };
            for tc in group["tests"].as_array().unwrap().iter().take(3) {
                let tc_id = tc["tcId"].as_i64().unwrap();
                let exp = acvp_expected_test(&kg_exp, tg_id, tc_id);
                let d_bytes: [u8; 32] = hex_decode(tc["d"].as_str().unwrap()).try_into().unwrap();
                let z_bytes: [u8; 32] = hex_decode(tc["z"].as_str().unwrap()).try_into().unwrap();
                let (sk, pk) = kem::keygen_from_seed(variant, &d_bytes, &z_bytes).unwrap();
                assert_eq!(pk.as_bytes(), hex_decode(exp["ek"].as_str().unwrap()).as_slice());
                assert_eq!(sk.as_bytes(), hex_decode(exp["dk"].as_str().unwrap()).as_slice());
            }
        }

        let (ed_prompt, ed_exp) = load_acvp_pair("ML-KEM-encapDecap-FIPS203");
        for group in ed_prompt["testGroups"].as_array().unwrap() {
            let tg_id = group["tgId"].as_i64().unwrap();
            let variant = match group["parameterSet"].as_str().unwrap() {
                "ML-KEM-512" => MlKemVariant::MlKem512,
                "ML-KEM-768" => MlKemVariant::MlKem768,
                "ML-KEM-1024" => MlKemVariant::MlKem1024,
                _ => continue,
            };
            match group["function"].as_str().unwrap() {
                "encapsulation" => {
                    for tc in group["tests"].as_array().unwrap().iter().take(3) {
                        let tc_id = tc["tcId"].as_i64().unwrap();
                        let exp = acvp_expected_test(&ed_exp, tg_id, tc_id);
                        let ek_raw = hex_decode(tc["ek"].as_str().unwrap());
                        let m_raw: [u8; 32] = hex_decode(tc["m"].as_str().unwrap()).try_into().unwrap();
                        let pk = MlKemPublicKey::from_bytes(variant, &ek_raw).unwrap();
                        let (ss, ct) = kem::encapsulate_deterministic(variant, &pk, &m_raw).unwrap();
                        assert_eq!(ct.as_bytes(), hex_decode(exp["c"].as_str().unwrap()).as_slice());
                        assert_eq!(ss.as_bytes(), hex_decode(exp["k"].as_str().unwrap()).as_slice());
                    }
                }
                "decapsulation" => {
                    for tc in group["tests"].as_array().unwrap().iter().take(3) {
                        let tc_id = tc["tcId"].as_i64().unwrap();
                        let exp = acvp_expected_test(&ed_exp, tg_id, tc_id);
                        let dk_raw = hex_decode(tc["dk"].as_str().unwrap());
                        let ct_raw = hex_decode(tc["c"].as_str().unwrap());
                        let sk = MlKemSecretKey::from_bytes(variant, &dk_raw).unwrap();
                        let ct = MlKemCiphertext::from_bytes(variant, &ct_raw).unwrap();
                        let ss = kem::decapsulate_variant(&sk, &ct).unwrap();
                        assert_eq!(ss.as_bytes(), hex_decode(exp["k"].as_str().unwrap()).as_slice());
                    }
                }
                _ => {}
            }
        }
    }
}

#[test]
fn f1_t1_ml_kem_preserved_legacy_api_exact_behavior() {
    let (sk, pk) = MlKem768Secret::generate().expect("legacy ML-KEM-768 keygen");
    let (ss_enc, ct) = kem::encapsulate(&pk).expect("legacy ML-KEM-768 encaps");
    let ss_dec = sk.decapsulate(&ct).expect("legacy ML-KEM-768 decaps");
    assert_eq!(ss_enc, ss_dec);

    let (sk512, pk512) = MlKem512Secret::generate().expect("ML-KEM-512 keygen");
    let (ss512_enc, ct512) =
        kem::encapsulate_deterministic(MlKemVariant::MlKem512, &MlKemPublicKey::from_bytes(MlKemVariant::MlKem512, &pk512).unwrap(), &det_seed(111))
            .unwrap();
    let ct512_arr: [u8; ML_KEM_512_CT_LEN] = ct512.as_bytes().try_into().unwrap();
    let ss512_dec = sk512.decapsulate(&ct512_arr).expect("ML-KEM-512 decaps");
    assert_eq!(ss512_enc.as_bytes(), &ss512_dec);

    let (sk1024, pk1024) = MlKem1024Secret::generate().expect("ML-KEM-1024 keygen");
    let (ss1024_enc, ct1024) =
        kem::encapsulate_deterministic(MlKemVariant::MlKem1024, &MlKemPublicKey::from_bytes(MlKemVariant::MlKem1024, &pk1024).unwrap(), &det_seed(112))
            .unwrap();
    let ct1024_arr: [u8; ML_KEM_1024_CT_LEN] = ct1024.as_bytes().try_into().unwrap();
    let ss1024_dec = sk1024.decapsulate(&ct1024_arr).expect("ML-KEM-1024 decaps");
    assert_eq!(ss1024_enc.as_bytes(), &ss1024_dec);
}

#[cfg(feature = "pq-kem")]
#[test]
fn f1_t1_pq_kem_shim_canonical_aliases_and_kyber_compat() {
    assert_eq!(KemVariant::MlKem512, KemVariant::Kyber512);
    assert_eq!(KemVariant::MlKem768, KemVariant::Kyber768);
    assert_eq!(KemVariant::MlKem1024, KemVariant::Kyber1024);

    let (pk768, sk768) = pq_kem_shim::generate_kyber768_keypair().expect("kyber768 keypair");
    let (ss_enc, ct768) = pq_kem_shim::encapsulate(&pk768).expect("shim encaps");
    let ss_dec = pq_kem_shim::decapsulate(&sk768, &ct768).expect("shim decaps");
    assert_eq!(ss_enc, ss_dec);

    let pk_rt = KemPublicKey::from_fixed_bytes(KemVariant::MlKem768, pk768.to_fixed_bytes()).unwrap();
    let sk_rt = KemSecretKey::from_fixed_bytes(KemVariant::MlKem768, sk768.to_fixed_bytes()).unwrap();
    let ct_rt = KemCiphertext::from_fixed_bytes(KemVariant::MlKem768, ct768.to_fixed_bytes()).unwrap();
    assert_eq!(pk_rt, pk768);
    assert_eq!(sk_rt, sk768);
    assert_eq!(ct_rt, ct768);

    for (ml_var, ky_var) in [
        (MlKemVariant::MlKem512, KemVariant::MlKem512),
        (MlKemVariant::MlKem1024, KemVariant::MlKem1024),
    ] {
        let (sk_net, pk_net) = kem::keygen_from_seed(ml_var, &det_seed(120), &det_seed(121)).unwrap();
        let shim_pk = KemPublicKey::from_bytes(ky_var, pk_net.as_bytes()).unwrap();
        let shim_sk = KemSecretKey::from_bytes(ky_var, sk_net.as_bytes()).unwrap();
        let (ss_s, ct_s) = pq_kem_shim::encapsulate(&shim_pk).unwrap();
        let ss_d = pq_kem_shim::decapsulate(&shim_sk, &ct_s).unwrap();
        assert_eq!(ss_s, ss_d);
    }
}

#[test]
fn f1_t1_ml_kem_zeroize_and_redacted_debug() {
    let mut sk512 = MlKem512Secret::from_bytes([0xA1u8; ML_KEM_512_SK_LEN]);
    let mut sk768 = MlKem768Secret::from_bytes([0xB2u8; ML_KEM_768_SK_LEN]);
    let mut sk1024 = MlKem1024Secret::from_bytes([0xC3u8; ML_KEM_1024_SK_LEN]);

    assert_redacted_debug(&format!("{sk512:?}"), &[0xA1u8; 32]);
    assert_redacted_debug(&format!("{sk768:?}"), &[0xB2u8; 32]);
    assert_redacted_debug(&format!("{sk1024:?}"), &[0xC3u8; 32]);

    sk512.zeroize();
    sk768.zeroize();
    sk1024.zeroize();

    let (sk_var, pk_var) = kem::keygen_from_seed(MlKemVariant::MlKem768, &det_seed(130), &det_seed(131)).unwrap();
    let (mut ss_var, _ct_var) = kem::encapsulate_variant(&pk_var).unwrap();
    assert_redacted_debug(&format!("{sk_var:?}"), sk_var.as_bytes());
    assert_redacted_debug(&format!("{ss_var:?}"), ss_var.as_bytes());
    let mut sk_var = sk_var;
    sk_var.zeroize();
    assert!(sk_var.as_bytes().iter().all(|&b| b == 0));
    ss_var.zeroize();
    assert!(ss_var.as_bytes().iter().all(|&b| b == 0));

    #[cfg(feature = "pq-kem")]
    {
        let (pk, mut sk) = pq_kem_shim::generate_kyber768_keypair().unwrap();
        let (mut ss, _ct) = pq_kem_shim::encapsulate(&pk).unwrap();
        assert_redacted_debug(&format!("{sk:?}"), sk.as_bytes());
        assert_redacted_debug(&format!("{ss:?}"), &ss.0);
        sk.zeroize();
        ss.zeroize();
        assert!(sk.as_bytes().iter().all(|&b| b == 0));
        assert!(ss.0.iter().all(|&b| b == 0));
    }
}

#[test]
fn f1_t2_ml_kem_corrupted_ciphertext_implicit_rejection() {
    for variant in [
        MlKemVariant::MlKem512,
        MlKemVariant::MlKem768,
        MlKemVariant::MlKem1024,
    ] {
        let (sk, pk) = kem::keygen_from_seed(variant, &det_seed(140), &det_seed(141)).unwrap();
        let (ss_enc, ct) = kem::encapsulate_variant(&pk).unwrap();
        let raw = ct.as_bytes();
        for offset in [0, raw.len() / 2, raw.len() - 1] {
            let mut tampered = raw.to_vec();
            tampered[offset] ^= 0x01;
            let ct_bad = MlKemCiphertext::from_bytes(variant, &tampered).unwrap();
            let ss_bad = kem::decapsulate_variant(&sk, &ct_bad).expect("implicit rejection returns pseudorandom secret");
            assert_ne!(ss_bad.as_bytes(), ss_enc.as_bytes());
            assert!(ss_bad.as_bytes().iter().any(|&b| b != 0));
        }
    }
}

#[test]
fn f1_t2_ml_kem_wrong_secret_key_and_cross_variant_rejection() {
    let (sk512, pk512) = kem::keygen_from_seed(MlKemVariant::MlKem512, &det_seed(150), &det_seed(151)).unwrap();
    let (sk768, pk768) = kem::keygen_from_seed(MlKemVariant::MlKem768, &det_seed(152), &det_seed(153)).unwrap();
    let (sk768_other, _) = kem::keygen_from_seed(MlKemVariant::MlKem768, &det_seed(154), &det_seed(155)).unwrap();
    let (sk1024, pk1024) = kem::keygen_from_seed(MlKemVariant::MlKem1024, &det_seed(156), &det_seed(157)).unwrap();

    let (ss512, ct512) = kem::encapsulate_variant(&pk512).unwrap();
    let (ss768, ct768) = kem::encapsulate_variant(&pk768).unwrap();
    let (ss1024, ct1024) = kem::encapsulate_variant(&pk1024).unwrap();

    // Wrong same-variant secret key yields implicit rejection != ss768
    let ss_wrong = kem::decapsulate_variant(&sk768_other, &ct768).unwrap();
    assert_ne!(ss_wrong.as_bytes(), ss768.as_bytes());

    // Cross-variant pairs fail closed
    assert!(kem::decapsulate_variant(&sk512, &ct768).is_err());
    assert!(kem::decapsulate_variant(&sk512, &ct1024).is_err());
    assert!(kem::decapsulate_variant(&sk768, &ct512).is_err());
    assert!(kem::decapsulate_variant(&sk768, &ct1024).is_err());
    assert!(kem::decapsulate_variant(&sk1024, &ct512).is_err());
    assert!(kem::decapsulate_variant(&sk1024, &ct768).is_err());
    let _ = (ss512, ss1024);

    #[cfg(feature = "pq-kem")]
    {
        let shim_sk512 = KemSecretKey::from_bytes(KemVariant::MlKem512, sk512.as_bytes()).unwrap();
        let shim_ct768 = KemCiphertext::from_bytes(KemVariant::MlKem768, ct768.as_bytes()).unwrap();
        assert!(matches!(
            pq_kem_shim::decapsulate(&shim_sk512, &shim_ct768),
            Err(KemError::InvalidVariant)
        ));
    }
}

#[test]
fn f1_t2_ml_kem_truncated_oversized_ek_ct_and_acvp_ek_check() {
    for variant in [
        MlKemVariant::MlKem512,
        MlKemVariant::MlKem768,
        MlKemVariant::MlKem1024,
    ] {
        let (pk_len, _sk_len, ct_len) = kem_lens(variant);
        let (_sk, pk) = kem::keygen_from_seed(variant, &det_seed(160), &det_seed(161)).unwrap();
        let (_ss, ct) = kem::encapsulate_variant(&pk).unwrap();

        let pk_bytes = pk.as_bytes();
        let ct_bytes = ct.as_bytes();
        assert!(MlKemPublicKey::from_bytes(variant, &[]).is_err());
        assert!(MlKemPublicKey::from_bytes(variant, &pk_bytes[..pk_len - 1]).is_err());
        let mut pk_over = pk_bytes.to_vec();
        pk_over.push(0x00);
        assert!(MlKemPublicKey::from_bytes(variant, &pk_over).is_err());

        assert!(MlKemCiphertext::from_bytes(variant, &[]).is_err());
        assert!(MlKemCiphertext::from_bytes(variant, &ct_bytes[..ct_len - 1]).is_err());
        let mut ct_over = ct_bytes.to_vec();
        ct_over.push(0xFF);
        assert!(MlKemCiphertext::from_bytes(variant, &ct_over).is_err());

        // Non-canonical 12-bit coefficient >= q (0xFF) modulus overflow rejection
        let invalid_ek = vec![0xFFu8; pk_len];
        let ek_res = MlKemPublicKey::from_bytes(variant, &invalid_ek)
            .and_then(|bad_pk| kem::encapsulate_variant(&bad_pk));
        assert!(ek_res.is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        if !ensure_external_vectors_available() {
            return;
        }
        let (prompt, exp_root) = load_acvp_pair("ML-KEM-encapDecap-FIPS203");
        for group in prompt["testGroups"].as_array().unwrap() {
            if group["function"].as_str() != Some("encapsulationKeyCheck") {
                continue;
            }
            let tg_id = group["tgId"].as_i64().unwrap();
            let variant = match group["parameterSet"].as_str().unwrap() {
                "ML-KEM-512" => MlKemVariant::MlKem512,
                "ML-KEM-768" => MlKemVariant::MlKem768,
                "ML-KEM-1024" => MlKemVariant::MlKem1024,
                _ => continue,
            };
            for tc in group["tests"].as_array().unwrap() {
                let tc_id = tc["tcId"].as_i64().unwrap();
                let expected_pass = acvp_expected_test(&exp_root, tg_id, tc_id)["testPassed"]
                    .as_bool()
                    .unwrap();
                let ek = hex_decode(tc["ek"].as_str().unwrap());
                let ok = MlKemPublicKey::from_bytes(variant, &ek)
                    .and_then(|k| kem::encapsulate_variant(&k))
                    .is_ok();
                assert_eq!(ok, expected_pass, "ACVP ekCheck failed tg={tg_id} tc={tc_id}");
            }
        }

        for (file, variant) in [
            ("mlkem_512_encaps_test.json", MlKemVariant::MlKem512),
            ("mlkem_768_encaps_test.json", MlKemVariant::MlKem768),
            ("mlkem_1024_encaps_test.json", MlKemVariant::MlKem1024),
        ] {
            let wp = load_wycheproof(file);
            for g in wp["testGroups"].as_array().unwrap() {
                for tc in g["tests"].as_array().unwrap() {
                    if tc["result"].as_str() != Some("invalid") {
                        continue;
                    }
                    let ek = hex_decode(tc["ek"].as_str().unwrap());
                    let m: [u8; 32] = hex_decode(tc["m"].as_str().unwrap()).try_into().unwrap();
                    let ok = MlKemPublicKey::from_bytes(variant, &ek)
                        .and_then(|k| kem::encapsulate_deterministic(variant, &k, &m))
                        .is_ok();
                    assert!(!ok, "Wycheproof invalid encaps accepted in {file}");
                }
            }
        }
    }
}

#[test]
fn f1_t2_ml_kem_corrupted_dk_digest_length_and_acvp_wycheproof_dk_check() {
    for variant in [
        MlKemVariant::MlKem512,
        MlKemVariant::MlKem768,
        MlKemVariant::MlKem1024,
    ] {
        let (_pk_len, sk_len, _ct_len) = kem_lens(variant);
        let (sk, pk) = kem::keygen_from_seed(variant, &det_seed(170), &det_seed(171)).unwrap();
        let (_ss, ct) = kem::encapsulate_variant(&pk).unwrap();

        let sk_raw = sk.as_bytes();
        assert!(MlKemSecretKey::from_bytes(variant, &sk_raw[..sk_len - 1]).is_err());
        let mut sk_over = sk_raw.to_vec();
        sk_over.push(0xAA);
        assert!(MlKemSecretKey::from_bytes(variant, &sk_over).is_err());

        // Corrupt H(ek) embedded at sk[sk_len - 64 .. sk_len - 32]
        let mut sk_bad_hash = sk_raw.to_vec();
        sk_bad_hash[sk_len - 40] ^= 0x55;
        let dec_res = MlKemSecretKey::from_bytes(variant, &sk_bad_hash)
            .and_then(|bad_sk| kem::decapsulate_variant(&bad_sk, &ct));
        assert!(dec_res.is_err(), "corrupted DK digest must fail closed");
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        if !ensure_external_vectors_available() {
            return;
        }
        let (prompt, exp_root) = load_acvp_pair("ML-KEM-encapDecap-FIPS203");
        for group in prompt["testGroups"].as_array().unwrap() {
            if group["function"].as_str() != Some("decapsulationKeyCheck") {
                continue;
            }
            let tg_id = group["tgId"].as_i64().unwrap();
            let variant = match group["parameterSet"].as_str().unwrap() {
                "ML-KEM-512" => MlKemVariant::MlKem512,
                "ML-KEM-768" => MlKemVariant::MlKem768,
                "ML-KEM-1024" => MlKemVariant::MlKem1024,
                _ => continue,
            };
            for tc in group["tests"].as_array().unwrap() {
                let tc_id = tc["tcId"].as_i64().unwrap();
                let expected_pass = acvp_expected_test(&exp_root, tg_id, tc_id)["testPassed"]
                    .as_bool()
                    .unwrap();
                let dk = hex_decode(tc["dk"].as_str().unwrap());
                let ok = MlKemSecretKey::from_bytes(variant, &dk).is_ok();
                assert_eq!(ok, expected_pass, "ACVP dkCheck failed tg={tg_id} tc={tc_id}");
            }
        }

        let wp = load_wycheproof("mlkem_768_semi_expanded_decaps_test.json");
        for g in wp["testGroups"].as_array().unwrap() {
            for tc in g["tests"].as_array().unwrap() {
                let dk = hex_decode(tc["dk"].as_str().unwrap());
                let c = hex_decode(tc["c"].as_str().unwrap());
                let res = MlKemSecretKey::from_bytes(MlKemVariant::MlKem768, &dk).and_then(|sk| {
                    let ct = MlKemCiphertext::from_bytes(MlKemVariant::MlKem768, &c)?;
                    kem::decapsulate_variant(&sk, &ct)
                });
                match tc["result"].as_str().unwrap() {
                    "valid" => {
                        let ss = res.expect("Wycheproof valid semi-expanded decaps");
                        assert_eq!(ss.as_bytes(), hex_decode(tc["K"].as_str().unwrap()).as_slice());
                    }
                    "invalid" => assert!(res.is_err(), "Wycheproof invalid semi-expanded decaps accepted"),
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn f1_t2_ml_kem_distinct_seeds_produce_distinct_outputs_never_zero() {
    let d1 = det_seed(180);
    let d2 = det_seed(181);
    let z1 = det_seed(182);
    let z2 = det_seed(183);
    let m1 = det_seed(184);
    let m2 = det_seed(185);

    for variant in [
        MlKemVariant::MlKem512,
        MlKemVariant::MlKem768,
        MlKemVariant::MlKem1024,
    ] {
        let (sk_a, pk_a) = kem::keygen_from_seed(variant, &d1, &z1).unwrap();
        let (_sk_b, pk_b) = kem::keygen_from_seed(variant, &d2, &z1).unwrap();
        let (sk_c, pk_c) = kem::keygen_from_seed(variant, &d1, &z2).unwrap();
        assert_ne!(pk_a.as_bytes(), pk_b.as_bytes());
        assert_ne!(sk_a.as_bytes(), sk_c.as_bytes());
        let _ = pk_c;

        let (ss1, ct1) = kem::encapsulate_deterministic(variant, &pk_a, &m1).unwrap();
        let (ss2, ct2) = kem::encapsulate_deterministic(variant, &pk_a, &m2).unwrap();
        assert_ne!(ct1.as_bytes(), ct2.as_bytes());
        assert_ne!(ss1.as_bytes(), ss2.as_bytes());
        assert_ne!(ss1.as_bytes(), &[0u8; 32]);
        assert_ne!(ss2.as_bytes(), &[0u8; 32]);
    }
}

#[cfg(feature = "pq-kem")]
#[test]
fn f1_t2_pq_kem_shim_truncated_oversized_and_bad_modulus() {
    assert!(matches!(
        KemCiphertext::from_bytes(KemVariant::MlKem512, &[0u8; 767]),
        Err(KemError::InvalidLength { expected: 768, actual: 767 })
    ));
    assert!(matches!(
        KemPublicKey::from_bytes(KemVariant::MlKem768, &[0u8; 1185]),
        Err(KemError::InvalidLength { expected: 1184, actual: 1185 })
    ));
    assert!(matches!(
        KemSecretKey::from_bytes(KemVariant::MlKem1024, &[0u8; 100]),
        Err(KemError::InvalidLength { expected: 3168, actual: 100 })
    ));
    assert!(KemPublicKey::from_fixed_bytes(KemVariant::Kyber768, &[]).is_err());

    let bad_pk = KemPublicKey::from_bytes(KemVariant::MlKem768, &[0xFFu8; ML_KEM_768_PK_LEN]).unwrap();
    assert!(pq_kem_shim::encapsulate(&bad_pk).is_err());
}

// ============================================================================
// F2: FIPS 204 ML-DSA 44 / 65 / 87 + HashML-DSA
// ============================================================================

#[test]
fn f2_t1_ml_dsa_all_variants_keygen_sign_verify_roundtrip() {
    let msg = det_bytes(201, 256);
    let ctx = b"qualia-e2e-mldsa";

    for variant in [
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let (exp_pk, exp_sk, exp_sig) = dsa_lens(variant);
        let (sk, pk) = mldsa::generate_keypair_variant(variant).expect("mldsa keygen");
        assert_eq!(pk.as_bytes().len(), exp_pk);
        assert_eq!(sk.as_bytes().len(), exp_sk);

        let sig_hedged = mldsa::sign_variant_with_context(variant, &sk, &msg, ctx).expect("hedged sign");
        assert_eq!(sig_hedged.as_bytes().len(), exp_sig);
        mldsa::verify_variant_with_context(variant, &pk, &msg, ctx, &sig_hedged).expect("hedged verify");

        let sig_det = mldsa::sign_deterministic_with_context(variant, &sk, &msg, ctx).expect("det sign");
        assert_eq!(sig_det.as_bytes().len(), exp_sig);
        mldsa::verify_variant_with_context(variant, &pk, &msg, ctx, &sig_det).expect("det verify");
    }
}

#[test]
fn f2_t1_hash_ml_dsa_prehash_oid_all_variants_and_algs() {
    let msg = det_bytes(210, 512);
    let ctx = b"qualia-hash-mldsa";

    for variant in [
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let (sk, pk) = mldsa::keygen_from_seed_variant(variant, &det_seed(211)).expect("seed keygen");
        for alg in [
            HashMlDsaAlg::Sha256,
            HashMlDsaAlg::Sha512,
            HashMlDsaAlg::Shake256,
        ] {
            let sig = mldsa::sign_prehash_deterministic(variant, alg, &sk, &msg, ctx)
                .expect("prehash det sign");
            mldsa::verify_prehash(variant, alg, &pk, &msg, ctx, &sig).expect("prehash verify");

            let sig_hedged = mldsa::sign_prehash(variant, alg, &sk, &msg, ctx).expect("prehash sign");
            mldsa::verify_prehash(variant, alg, &pk, &msg, ctx, &sig_hedged)
                .expect("prehash hedged verify");
        }
    }
}

#[test]
fn f2_t1_ml_dsa_context_strings_empty_standard_and_255_max() {
    let msg = b"fips204-context-boundary-payload";
    let max_ctx = [0xA5u8; 255];

    for variant in [
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let (sk, pk) = mldsa::keygen_from_seed_variant(variant, &det_seed(220)).unwrap();
        for ctx in [b"".as_slice(), b"qualia-ctx".as_slice(), max_ctx.as_slice()] {
            let sig = mldsa::sign_deterministic_with_context(variant, &sk, msg, ctx).unwrap();
            mldsa::verify_variant_with_context(variant, &pk, msg, ctx, &sig).unwrap();

            let ph_sig =
                mldsa::sign_prehash_deterministic(variant, HashMlDsaAlg::Sha256, &sk, msg, ctx)
                    .unwrap();
            mldsa::verify_prehash(variant, HashMlDsaAlg::Sha256, &pk, msg, ctx, &ph_sig).unwrap();
        }
    }
}

#[test]
fn f2_t1_ml_dsa_deterministic_vs_hedged_and_acvp_fips204() {
    let seed = det_seed(230);
    let msg = b"reproducible-vs-hedged";
    let ctx = b"ctx";

    for variant in [
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let (sk, pk) = mldsa::keygen_from_seed_variant(variant, &seed).unwrap();
        let det1 = mldsa::sign_deterministic_with_context(variant, &sk, msg, ctx).unwrap();
        let det2 = mldsa::sign_deterministic_with_context(variant, &sk, msg, ctx).unwrap();
        assert_eq!(det1.as_bytes(), det2.as_bytes());

        let hedged1 = mldsa::sign_variant_with_context(variant, &sk, msg, ctx).unwrap();
        let hedged2 = mldsa::sign_variant_with_context(variant, &sk, msg, ctx).unwrap();
        assert_ne!(hedged1.as_bytes(), hedged2.as_bytes());
        mldsa::verify_variant_with_context(variant, &pk, msg, ctx, &hedged1).unwrap();
        mldsa::verify_variant_with_context(variant, &pk, msg, ctx, &hedged2).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        if !ensure_external_vectors_available() {
            return;
        }
        let (kg_prompt, kg_exp) = load_acvp_pair("ML-DSA-keyGen-FIPS204");
        for group in kg_prompt["testGroups"].as_array().unwrap() {
            let tg_id = group["tgId"].as_i64().unwrap();
            let variant = match group["parameterSet"].as_str().unwrap() {
                "ML-DSA-44" => MlDsaVariant::MlDsa44,
                "ML-DSA-65" => MlDsaVariant::MlDsa65,
                "ML-DSA-87" => MlDsaVariant::MlDsa87,
                _ => continue,
            };
            for tc in group["tests"].as_array().unwrap().iter().take(2) {
                let tc_id = tc["tcId"].as_i64().unwrap();
                let exp = acvp_expected_test(&kg_exp, tg_id, tc_id);
                let s: [u8; 32] = hex_decode(tc["seed"].as_str().unwrap()).try_into().unwrap();
                let (sk, pk) = mldsa::keygen_from_seed_variant(variant, &s).unwrap();
                assert_eq!(pk.as_bytes(), hex_decode(exp["pk"].as_str().unwrap()).as_slice());
                assert_eq!(sk.as_bytes(), hex_decode(exp["sk"].as_str().unwrap()).as_slice());
            }
        }

        let (sg_prompt, sg_exp) = load_acvp_pair("ML-DSA-sigGen-FIPS204");
        for group in sg_prompt["testGroups"].as_array().unwrap() {
            if group["deterministic"].as_bool() != Some(true)
                || group["signatureInterface"].as_str() != Some("external")
            {
                continue;
            }
            let tg_id = group["tgId"].as_i64().unwrap();
            let variant = match group["parameterSet"].as_str().unwrap() {
                "ML-DSA-44" => MlDsaVariant::MlDsa44,
                "ML-DSA-65" => MlDsaVariant::MlDsa65,
                "ML-DSA-87" => MlDsaVariant::MlDsa87,
                _ => continue,
            };
            let pre_hash = group["preHash"].as_str().unwrap();
            for tc in group["tests"].as_array().unwrap().iter().take(2) {
                let tc_id = tc["tcId"].as_i64().unwrap();
                let exp = acvp_expected_test(&sg_exp, tg_id, tc_id);
                let sk_raw = hex_decode(tc["sk"].as_str().unwrap());
                let msg_raw = hex_decode(tc["message"].as_str().unwrap());
                let ctx_raw = tc["context"].as_str().map(hex_decode).unwrap_or_default();
                let sk = MlDsaSecretKey::from_bytes(variant, &sk_raw).unwrap();
                if pre_hash == "pure" {
                    let sig = mldsa::sign_deterministic_with_context(variant, &sk, &msg_raw, &ctx_raw).unwrap();
                    assert_eq!(sig.as_bytes(), hex_decode(exp["signature"].as_str().unwrap()).as_slice());
                } else if let Some(alg) = tc["hashAlg"].as_str().and_then(parse_acvp_hash_alg_mldsa) {
                    let sig = mldsa::sign_prehash_deterministic(variant, alg, &sk, &msg_raw, &ctx_raw).unwrap();
                    assert_eq!(sig.as_bytes(), hex_decode(exp["signature"].as_str().unwrap()).as_slice());
                }
            }
        }

        let (sv_prompt, sv_exp) = load_acvp_pair("ML-DSA-sigVer-FIPS204");
        for group in sv_prompt["testGroups"].as_array().unwrap() {
            if group["signatureInterface"].as_str() != Some("external") {
                continue;
            }
            let tg_id = group["tgId"].as_i64().unwrap();
            let variant = match group["parameterSet"].as_str().unwrap() {
                "ML-DSA-44" => MlDsaVariant::MlDsa44,
                "ML-DSA-65" => MlDsaVariant::MlDsa65,
                "ML-DSA-87" => MlDsaVariant::MlDsa87,
                _ => continue,
            };
            let pre_hash = group["preHash"].as_str().unwrap();
            for tc in group["tests"].as_array().unwrap().iter().take(4) {
                let tc_id = tc["tcId"].as_i64().unwrap();
                let expected_pass = acvp_expected_test(&sv_exp, tg_id, tc_id)["testPassed"]
                    .as_bool()
                    .unwrap();
                let pk_raw = hex_decode(tc["pk"].as_str().unwrap());
                let msg_raw = hex_decode(tc["message"].as_str().unwrap());
                let ctx_raw = tc["context"].as_str().map(hex_decode).unwrap_or_default();
                let sig_raw = hex_decode(tc["signature"].as_str().unwrap());
                let res = MlDsaPublicKey::from_bytes(variant, &pk_raw).and_then(|pk| {
                    let sig = MlDsaSignature::from_bytes(variant, &sig_raw)?;
                    if pre_hash == "pure" {
                        mldsa::verify_variant_with_context(variant, &pk, &msg_raw, &ctx_raw, &sig)
                    } else if let Some(alg) = tc["hashAlg"].as_str().and_then(parse_acvp_hash_alg_mldsa) {
                        mldsa::verify_prehash(variant, alg, &pk, &msg_raw, &ctx_raw, &sig)
                    } else {
                        return Ok(());
                    }
                });
                if pre_hash == "pure" || tc["hashAlg"].as_str().and_then(parse_acvp_hash_alg_mldsa).is_some() {
                    assert_eq!(res.is_ok(), expected_pass, "ACVP sigVer tg={tg_id} tc={tc_id}");
                }
            }
        }
    }
}

#[test]
fn f2_t1_ml_dsa_preserved_legacy_exports_and_secret_zeroize_debug() {
    let (sk65, pk65) = mldsa::generate_keypair().expect("legacy mldsa-65 keygen");
    let mut sig65 = [0u8; ML_DSA_65_SIG_LEN];
    mldsa::sign(&sk65, b"legacy-65-msg", b"qlink", &mut sig65).unwrap();
    assert!(mldsa::verify(&pk65, b"legacy-65-msg", b"qlink", &sig65).is_ok());
    assert_eq!(
        mldsa::verify(&pk65, b"legacy-65-msg", b"qsession", &sig65),
        Err(CryptoError::Unauthorized)
    );

    let (sk87, pk87) = mldsa87::keygen_from_seed(&det_seed(240));
    assert_eq!(mldsa87::public_from_secret(&sk87).unwrap(), pk87);
    let mut sig87_a = [0u8; ML_DSA_87_SIG_LEN];
    let mut sig87_b = [0u8; ML_DSA_87_SIG_LEN];
    mldsa87::sign_deterministic(&sk87, b"legacy-87-msg", b"ctx87", &mut sig87_a).unwrap();
    mldsa87::sign(&sk87, b"legacy-87-msg", b"ctx87", &mut sig87_b).unwrap();
    assert!(mldsa87::verify(&pk87, b"legacy-87-msg", b"ctx87", &sig87_a).is_ok());
    assert!(mldsa87::verify(&pk87, b"legacy-87-msg", b"ctx87", &sig87_b).is_ok());

    for variant in [
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let (mut sk, _pk) = mldsa::keygen_from_seed_variant(variant, &det_seed(241)).unwrap();
        assert_redacted_debug(&format!("{sk:?}"), sk.as_bytes());
        sk.zeroize();
        assert!(sk.as_bytes().iter().all(|&b| b == 0));
    }
}

#[test]
fn f2_t2_ml_dsa_context_256_bytes_rejected_fail_closed() {
    let valid_ctx = [0xA5u8; 255];
    let over_ctx = [0xA5u8; 256];

    for variant in [
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let (sk, pk) = mldsa::keygen_from_seed_variant(variant, &det_seed(250)).unwrap();
        let valid_sig = mldsa::sign_deterministic_with_context(variant, &sk, b"msg", &valid_ctx).unwrap();

        assert!(mldsa::sign_variant_with_context(variant, &sk, b"msg", &over_ctx).is_err());
        assert!(mldsa::sign_deterministic_with_context(variant, &sk, b"msg", &over_ctx).is_err());
        assert!(mldsa::verify_variant_with_context(variant, &pk, b"msg", &over_ctx, &valid_sig).is_err());

        let valid_ph = mldsa::sign_prehash_deterministic(variant, HashMlDsaAlg::Sha256, &sk, b"msg", &valid_ctx).unwrap();
        assert!(mldsa::sign_prehash(variant, HashMlDsaAlg::Sha256, &sk, b"msg", &over_ctx).is_err());
        assert!(mldsa::verify_prehash(variant, HashMlDsaAlg::Sha256, &pk, b"msg", &over_ctx, &valid_ph).is_err());
    }
}

#[test]
fn f2_t2_ml_dsa_context_mismatch_and_hash_oid_confusion_rejected() {
    let (sk, pk) = mldsa::keygen_from_seed_variant(MlDsaVariant::MlDsa65, &det_seed(260)).unwrap();
    let msg = b"domain-and-oid-separation";

    let pure_sig = mldsa::sign_deterministic_with_context(MlDsaVariant::MlDsa65, &sk, msg, b"ctx-a").unwrap();
    assert!(mldsa::verify_variant_with_context(MlDsaVariant::MlDsa65, &pk, msg, b"ctx-b", &pure_sig).is_err());
    assert!(mldsa::verify_variant_with_context(MlDsaVariant::MlDsa65, &pk, msg, b"", &pure_sig).is_err());
    assert!(mldsa::verify_prehash(MlDsaVariant::MlDsa65, HashMlDsaAlg::Sha256, &pk, msg, b"ctx-a", &pure_sig).is_err());

    let ph_sha256 =
        mldsa::sign_prehash_deterministic(MlDsaVariant::MlDsa65, HashMlDsaAlg::Sha256, &sk, msg, b"ctx-a")
            .unwrap();
    assert!(mldsa::verify_prehash(MlDsaVariant::MlDsa65, HashMlDsaAlg::Sha512, &pk, msg, b"ctx-a", &ph_sha256).is_err());
    assert!(mldsa::verify_prehash(MlDsaVariant::MlDsa65, HashMlDsaAlg::Shake256, &pk, msg, b"ctx-a", &ph_sha256).is_err());
    assert!(mldsa::verify_prehash(MlDsaVariant::MlDsa65, HashMlDsaAlg::Sha256, &pk, msg, b"ctx-b", &ph_sha256).is_err());
    assert!(mldsa::verify_variant_with_context(MlDsaVariant::MlDsa65, &pk, msg, b"ctx-a", &ph_sha256).is_err());
}

#[test]
fn f2_t2_ml_dsa_tampered_msg_sig_truncated_and_trailing_bytes_rejected() {
    for variant in [
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let (pk_len, _sk_len, sig_len) = dsa_lens(variant);
        let (sk, pk) = mldsa::keygen_from_seed_variant(variant, &det_seed(270)).unwrap();
        let msg = b"tamper-check-payload";
        let sig = mldsa::sign_deterministic_with_context(variant, &sk, msg, b"ctx").unwrap();

        let mut bad_msg = msg.to_vec();
        bad_msg[3] ^= 0x01;
        assert!(mldsa::verify_variant_with_context(variant, &pk, &bad_msg, b"ctx", &sig).is_err());

        let sig_raw = sig.as_bytes();
        let mut bad_sig_bytes = sig_raw.to_vec();
        bad_sig_bytes[sig_len / 2] ^= 0x80;
        if let Ok(bad_sig) = MlDsaSignature::from_bytes(variant, &bad_sig_bytes) {
            assert!(mldsa::verify_variant_with_context(variant, &pk, msg, b"ctx", &bad_sig).is_err());
        }

        assert!(MlDsaSignature::from_bytes(variant, &[]).is_err());
        assert!(MlDsaSignature::from_bytes(variant, &sig_raw[..sig_len - 1]).is_err());
        let mut sig_over = sig_raw.to_vec();
        sig_over.push(0x00);
        assert!(MlDsaSignature::from_bytes(variant, &sig_over).is_err());

        let pk_raw = pk.as_bytes();
        assert!(MlDsaPublicKey::from_bytes(variant, &pk_raw[..pk_len - 1]).is_err());
        let mut pk_over = pk_raw.to_vec();
        pk_over.push(0x00);
        assert!(MlDsaPublicKey::from_bytes(variant, &pk_over).is_err());
    }
}

#[test]
fn f2_t2_ml_dsa_wrong_pk_and_cross_variant_rejection() {
    let (sk44, pk44) = mldsa::keygen_from_seed_variant(MlDsaVariant::MlDsa44, &det_seed(280)).unwrap();
    let (sk65, pk65) = mldsa::keygen_from_seed_variant(MlDsaVariant::MlDsa65, &det_seed(281)).unwrap();
    let (_sk65_other, pk65_other) =
        mldsa::keygen_from_seed_variant(MlDsaVariant::MlDsa65, &det_seed(282)).unwrap();
    let (sk87, pk87) = mldsa::keygen_from_seed_variant(MlDsaVariant::MlDsa87, &det_seed(283)).unwrap();

    let sig44 = mldsa::sign_deterministic_with_context(MlDsaVariant::MlDsa44, &sk44, b"x", b"c").unwrap();
    let sig65 = mldsa::sign_deterministic_with_context(MlDsaVariant::MlDsa65, &sk65, b"x", b"c").unwrap();
    let sig87 = mldsa::sign_deterministic_with_context(MlDsaVariant::MlDsa87, &sk87, b"x", b"c").unwrap();

    assert!(mldsa::verify_variant_with_context(MlDsaVariant::MlDsa65, &pk65_other, b"x", b"c", &sig65).is_err());
    assert!(mldsa::verify_variant_with_context(MlDsaVariant::MlDsa44, &pk65, b"x", b"c", &sig44).is_err());
    assert!(mldsa::verify_variant_with_context(MlDsaVariant::MlDsa65, &pk87, b"x", b"c", &sig65).is_err());
    assert!(mldsa::verify_variant_with_context(MlDsaVariant::MlDsa87, &pk44, b"x", b"c", &sig87).is_err());
    assert!(mldsa::verify_variant_with_context(MlDsaVariant::MlDsa65, &pk65, b"x", b"c", &sig44).is_err());
}

#[test]
fn f2_t2_ml_dsa_empty_and_64kib_message_plus_wycheproof_invalid() {
    let big_msg = det_bytes(290, 64 * 1024);
    for variant in [
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let (sk, pk) = mldsa::keygen_from_seed_variant(variant, &det_seed(291)).unwrap();
        let sig_empty = mldsa::sign_deterministic_with_context(variant, &sk, b"", b"").unwrap();
        mldsa::verify_variant_with_context(variant, &pk, b"", b"", &sig_empty).unwrap();

        let sig_big = mldsa::sign_deterministic_with_context(variant, &sk, &big_msg, b"64k").unwrap();
        mldsa::verify_variant_with_context(variant, &pk, &big_msg, b"64k", &sig_big).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        if !ensure_external_vectors_available() {
            return;
        }
        for (file, variant) in [
            ("mldsa_44_verify_test.json", MlDsaVariant::MlDsa44),
            ("mldsa_65_verify_test.json", MlDsaVariant::MlDsa65),
            ("mldsa_87_verify_test.json", MlDsaVariant::MlDsa87),
        ] {
            let wp = load_wycheproof(file);
            for group in wp["testGroups"].as_array().unwrap() {
                let pk_raw = hex_decode(group["publicKey"].as_str().unwrap());
                for tc in group["tests"].as_array().unwrap() {
                    if tc["result"].as_str() != Some("invalid") {
                        continue;
                    }
                    let msg = hex_decode(tc["msg"].as_str().unwrap());
                    let ctx = tc["ctx"].as_str().map(hex_decode).unwrap_or_default();
                    let sig_raw = hex_decode(tc["sig"].as_str().unwrap());
                    let ok = MlDsaPublicKey::from_bytes(variant, &pk_raw)
                        .and_then(|pk| {
                            let sig = MlDsaSignature::from_bytes(variant, &sig_raw)?;
                            mldsa::verify_variant_with_context(variant, &pk, &msg, &ctx, &sig)
                        })
                        .is_ok();
                    assert!(!ok, "Wycheproof invalid sig accepted in {file} tc={}", tc["tcId"]);
                }
            }
        }
    }
}

#[test]
fn f2_t2_ml_dsa_invalid_secret_key_bytes_rejected() {
    for variant in [
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let (_pk_len, sk_len, _sig_len) = dsa_lens(variant);
        assert!(MlDsaSecretKey::from_bytes(variant, &[]).is_err());
        assert!(MlDsaSecretKey::from_bytes(variant, &vec![0u8; sk_len - 1]).is_err());
        assert!(MlDsaSecretKey::from_bytes(variant, &vec![0u8; sk_len + 1]).is_err());
    }
}

// ============================================================================
// F3: FIPS 205 SLH-DSA (12 Variants) + Archival + cryptographic_library
// ============================================================================

#[test]
fn f3_t1_slh_dsa_all_12_variants_pure_sign_verify() {
    let msg = b"fips205-all-12-parameter-sets";
    let ctx = b"qualia-slh-pure";

    for variant in ALL_SLH_VARIANTS {
        let (exp_pk, exp_sk, exp_sig) = slh_lens(variant);
        let (sk, pk) = slh_dsa::generate_keypair(variant).expect("slh-dsa keygen");
        assert_eq!(pk.as_bytes().len(), exp_pk);
        assert_eq!(sk.as_bytes().len(), exp_sk);

        let sig = slh_dsa::sign_deterministic(variant, &sk, msg, ctx).expect("slh-dsa det sign");
        assert_eq!(sig.as_bytes().len(), exp_sig);
        slh_dsa::verify(variant, &pk, msg, ctx, &sig).expect("slh-dsa verify");
    }
}

#[test]
fn f3_t1_hash_slh_dsa_prehash_with_context_sha2_and_shake() {
    let msg = det_bytes(310, 384);
    let max_ctx = [0x5Cu8; 255];

    for variant in [
        SlhDsaVariant::Sha2_128f,
        SlhDsaVariant::Sha2_192f,
        SlhDsaVariant::Sha2_256f,
        SlhDsaVariant::Shake128f,
        SlhDsaVariant::Shake192f,
        SlhDsaVariant::Shake256f,
    ] {
        let (sk, pk) = slh_dsa::generate_keypair(variant).unwrap();
        for alg in [
            HashSlhDsaAlg::Sha256,
            HashSlhDsaAlg::Sha512,
            HashSlhDsaAlg::Shake256,
        ] {
            for ctx in [b"qualia-prehash-ctx".as_slice(), max_ctx.as_slice()] {
                let sig = slh_dsa::sign_prehash_deterministic(variant, alg, &sk, &msg, ctx)
                    .expect("hash-slh-dsa det sign");
                slh_dsa::verify_prehash(variant, alg, &pk, &msg, ctx, &sig)
                    .expect("hash-slh-dsa verify");
            }
        }
    }
}

#[test]
fn f3_t1_slh_dsa_deterministic_kat_and_acvp_fips205() {
    let s1 = det_seed(320);
    let s2 = det_seed(321);
    let s3 = det_seed(322);
    let (sk1, pk1) = slh_dsa::keygen_from_seed(SlhDsaVariant::Shake128f, &s1[..16], &s2[..16], &s3[..16]).unwrap();
    let (sk2, pk2) = slh_dsa::keygen_from_seed(SlhDsaVariant::Shake128f, &s1[..16], &s2[..16], &s3[..16]).unwrap();
    assert_eq!(pk1.as_bytes(), pk2.as_bytes());
    assert_eq!(sk1.as_bytes(), sk2.as_bytes());

    let sig1 = slh_dsa::sign_deterministic(SlhDsaVariant::Shake128f, &sk1, b"kat", b"ctx").unwrap();
    let sig2 = slh_dsa::sign_deterministic(SlhDsaVariant::Shake128f, &sk2, b"kat", b"ctx").unwrap();
    assert_eq!(sig1.as_bytes(), sig2.as_bytes());
    slh_dsa::verify(SlhDsaVariant::Shake128f, &pk1, b"kat", b"ctx", &sig1).unwrap();

    #[cfg(not(target_arch = "wasm32"))]
    {
        if !ensure_external_vectors_available() {
            return;
        }
        let (kg_prompt, kg_exp) = load_acvp_pair("SLH-DSA-keyGen-FIPS205");
        for group in kg_prompt["testGroups"].as_array().unwrap() {
            let tg_id = group["tgId"].as_i64().unwrap();
            let variant = match group["parameterSet"].as_str().unwrap() {
                "SLH-DSA-SHA2-128s" => SlhDsaVariant::Sha2_128s,
                "SLH-DSA-SHA2-128f" => SlhDsaVariant::Sha2_128f,
                "SLH-DSA-SHA2-192s" => SlhDsaVariant::Sha2_192s,
                "SLH-DSA-SHA2-192f" => SlhDsaVariant::Sha2_192f,
                "SLH-DSA-SHA2-256s" => SlhDsaVariant::Sha2_256s,
                "SLH-DSA-SHA2-256f" => SlhDsaVariant::Sha2_256f,
                "SLH-DSA-SHAKE-128s" => SlhDsaVariant::Shake128s,
                "SLH-DSA-SHAKE-128f" => SlhDsaVariant::Shake128f,
                "SLH-DSA-SHAKE-192s" => SlhDsaVariant::Shake192s,
                "SLH-DSA-SHAKE-192f" => SlhDsaVariant::Shake192f,
                "SLH-DSA-SHAKE-256s" => SlhDsaVariant::Shake256s,
                "SLH-DSA-SHAKE-256f" => SlhDsaVariant::Shake256f,
                other => panic!("unexpected SLH-DSA parameterSet: {other}"),
            };
            let tc = &group["tests"].as_array().unwrap()[0];
            let tc_id = tc["tcId"].as_i64().unwrap();
            let exp = acvp_expected_test(&kg_exp, tg_id, tc_id);
            let sk_seed = hex_decode(tc["skSeed"].as_str().unwrap());
            let sk_prf = hex_decode(tc["skPrf"].as_str().unwrap());
            let pk_seed = hex_decode(tc["pkSeed"].as_str().unwrap());
            let (sk, pk) = slh_dsa::keygen_from_seed(variant, &sk_seed, &sk_prf, &pk_seed).unwrap();
            assert_eq!(pk.as_bytes(), hex_decode(exp["pk"].as_str().unwrap()).as_slice());
            assert_eq!(sk.as_bytes(), hex_decode(exp["sk"].as_str().unwrap()).as_slice());
        }

        let (sg_prompt, sg_exp) = load_acvp_pair("SLH-DSA-sigGen-FIPS205");
        for group in sg_prompt["testGroups"].as_array().unwrap() {
            if group["deterministic"].as_bool() != Some(true)
                || group["signatureInterface"].as_str() != Some("external")
            {
                continue;
            }
            let variant = match group["parameterSet"].as_str().unwrap() {
                "SLH-DSA-SHA2-128f" => SlhDsaVariant::Sha2_128f,
                "SLH-DSA-SHAKE-128f" => SlhDsaVariant::Shake128f,
                _ => continue,
            };
            let tg_id = group["tgId"].as_i64().unwrap();
            let pre_hash = group["preHash"].as_str().unwrap();
            let tc = &group["tests"].as_array().unwrap()[0];
            let tc_id = tc["tcId"].as_i64().unwrap();
            let exp = acvp_expected_test(&sg_exp, tg_id, tc_id);
            let sk = SlhDsaSecretKey::from_bytes(variant, &hex_decode(tc["sk"].as_str().unwrap())).unwrap();
            let msg = hex_decode(tc["message"].as_str().unwrap());
            let ctx = tc["context"].as_str().map(hex_decode).unwrap_or_default();
            if pre_hash == "pure" {
                let sig = slh_dsa::sign_deterministic(variant, &sk, &msg, &ctx).unwrap();
                assert_eq!(sig.as_bytes(), hex_decode(exp["signature"].as_str().unwrap()).as_slice());
            } else if let Some(alg) = tc["hashAlg"].as_str().and_then(parse_acvp_hash_alg_slh) {
                let sig = slh_dsa::sign_prehash_deterministic(variant, alg, &sk, &msg, &ctx).unwrap();
                assert_eq!(sig.as_bytes(), hex_decode(exp["signature"].as_str().unwrap()).as_slice());
            }
        }

        let (sv_prompt, sv_exp) = load_acvp_pair("SLH-DSA-sigVer-FIPS205");
        for group in sv_prompt["testGroups"].as_array().unwrap() {
            if group["signatureInterface"].as_str() != Some("external")
                || group["preHash"].as_str() != Some("pure")
            {
                continue;
            }
            let variant = match group["parameterSet"].as_str().unwrap() {
                "SLH-DSA-SHA2-128f" => SlhDsaVariant::Sha2_128f,
                "SLH-DSA-SHAKE-128f" => SlhDsaVariant::Shake128f,
                _ => continue,
            };
            let tg_id = group["tgId"].as_i64().unwrap();
            for tc in group["tests"].as_array().unwrap().iter().take(4) {
                let tc_id = tc["tcId"].as_i64().unwrap();
                let expected_pass = acvp_expected_test(&sv_exp, tg_id, tc_id)["testPassed"]
                    .as_bool()
                    .unwrap();
                let pk_raw = hex_decode(tc["pk"].as_str().unwrap());
                let msg = hex_decode(tc["message"].as_str().unwrap());
                let ctx = tc["context"].as_str().map(hex_decode).unwrap_or_default();
                let sig_raw = hex_decode(tc["signature"].as_str().unwrap());
                let ok = SlhDsaPublicKey::from_bytes(variant, &pk_raw)
                    .and_then(|pk| {
                        let sig = SlhDsaSignature::from_bytes(variant, &sig_raw)?;
                        slh_dsa::verify(variant, &pk, &msg, &ctx, &sig)
                    })
                    .is_ok();
                assert_eq!(ok, expected_pass, "ACVP SLH-DSA sigVer tg={tg_id} tc={tc_id}");
            }
        }
    }
}

#[test]
fn f3_t1_slh_dsa_archival_root_profile_lifecycle_and_zeroize() {
    let (mut sk, pk) = ArchivalRootProfile::generate_keypair().expect("archival keygen");
    let manifest_digest = det_bytes(330, 128);
    let sig = ArchivalRootProfile::sign(&sk, &manifest_digest, b"qar-v1-archive").expect("archival sign");
    ArchivalRootProfile::verify(&pk, &manifest_digest, b"qar-v1-archive", &sig).expect("archival verify");

    assert_redacted_debug(&format!("{sk:?}"), sk.as_bytes());
    sk.zeroize();
    assert!(sk.as_bytes().iter().all(|&b| b == 0));
}

#[test]
fn f3_t1_cryptographic_library_legacy_and_canonical_variants() {
    let mut lib = CryptographicLibrary::new();
    lib.initialize().unwrap();
    let (_priv_k, pub_k) = lib
        .generate_mldsa_key_pair("e2e_lib".to_string(), SecurityLevel::High)
        .unwrap()
        .result;
    let sig_res = lib.sign_data("e2e_lib_private", b"lib-payload").unwrap().result;
    assert!(lib.verify_signature(&pub_k.key_id, &sig_res, b"lib-payload").unwrap().result);

    let mut km = KeyManager::new();
    km.initialize().unwrap();
    let mut se = SignatureEngine::new();
    se.initialize().unwrap();

    // Preserved legacy + new canonical signing variants
    for alg in [
        KeyAlgorithm::MLDSA,
        KeyAlgorithm::MLDSA87,
        KeyAlgorithm::QECP,
        KeyAlgorithm::SPHINCS,
        KeyAlgorithm::MlDsa44,
        KeyAlgorithm::SlhDsaSha2_128f,
        KeyAlgorithm::SlhDsaShake128f,
        KeyAlgorithm::SlhDsaShake256s,
    ] {
        let (sk, pk) = km
            .generate_key_pair(
                format!("key_{alg:?}"),
                KeyType::Private,
                alg,
                SecurityLevel::Critical,
            )
            .unwrap();
        let sig = se.sign_data(&sk, b"cryptographic-library-e2e").unwrap();
        assert!(se.verify_signature(&pk, &sig, b"cryptographic-library-e2e").unwrap());
    }

    // Preserved legacy + canonical KEM keypair generation & public key derivation
    let mut kg = KeyGenerator::new();
    kg.initialize().unwrap();
    for (kem_alg, exp_sk_len, exp_pk_len) in [
        (KeyAlgorithm::Kyber, ML_KEM_768_SK_LEN, ML_KEM_768_PK_LEN),
        (KeyAlgorithm::MLKEM1024, ML_KEM_1024_SK_LEN, ML_KEM_1024_PK_LEN),
        (KeyAlgorithm::NTRU, ML_KEM_512_SK_LEN, ML_KEM_512_PK_LEN),
        (KeyAlgorithm::MlKem512, ML_KEM_512_SK_LEN, ML_KEM_512_PK_LEN),
        (KeyAlgorithm::MlKem768, ML_KEM_768_SK_LEN, ML_KEM_768_PK_LEN),
        (KeyAlgorithm::MlKem1024, ML_KEM_1024_SK_LEN, ML_KEM_1024_PK_LEN),
    ] {
        let sk = kg
            .generate_key(
                format!("kem_{kem_alg:?}"),
                KeyType::Private,
                kem_alg,
                SecurityLevel::High,
            )
            .unwrap();
        assert_eq!(sk.key_data.len(), exp_sk_len);
        let pk = kg.derive_public_key(&sk, format!("kem_pub_{kem_alg:?}")).unwrap();
        assert_eq!(pk.key_data.len(), exp_pk_len);
    }
}

#[test]
fn f3_t2_slh_dsa_context_over_255_bytes_rejected() {
    let over_ctx = [0x33u8; 256];
    let (sk, pk) = slh_dsa::generate_keypair(SlhDsaVariant::Sha2_128f).unwrap();
    let valid_sig = slh_dsa::sign_deterministic(SlhDsaVariant::Sha2_128f, &sk, b"m", b"ok").unwrap();

    assert!(slh_dsa::sign(SlhDsaVariant::Sha2_128f, &sk, b"m", &over_ctx).is_err());
    assert!(slh_dsa::sign_deterministic(SlhDsaVariant::Sha2_128f, &sk, b"m", &over_ctx).is_err());
    assert!(slh_dsa::verify(SlhDsaVariant::Sha2_128f, &pk, b"m", &over_ctx, &valid_sig).is_err());

    let valid_ph = slh_dsa::sign_prehash_deterministic(
        SlhDsaVariant::Sha2_128f,
        HashSlhDsaAlg::Sha256,
        &sk,
        b"m",
        b"ok",
    )
    .unwrap();
    assert!(
        slh_dsa::sign_prehash(SlhDsaVariant::Sha2_128f, HashSlhDsaAlg::Sha256, &sk, b"m", &over_ctx)
            .is_err()
    );
    assert!(
        slh_dsa::verify_prehash(
            SlhDsaVariant::Sha2_128f,
            HashSlhDsaAlg::Sha256,
            &pk,
            b"m",
            &over_ctx,
            &valid_ph,
        )
        .is_err()
    );
}

#[test]
fn f3_t2_slh_dsa_pure_vs_prehash_and_sha2_vs_shake_confusion_rejected() {
    let (sk_sha2, pk_sha2) = slh_dsa::generate_keypair(SlhDsaVariant::Sha2_128f).unwrap();
    let (_sk_shake, pk_shake) = slh_dsa::generate_keypair(SlhDsaVariant::Shake128f).unwrap();

    let pure_sig = slh_dsa::sign_deterministic(SlhDsaVariant::Sha2_128f, &sk_sha2, b"msg", b"ctx").unwrap();
    assert!(
        slh_dsa::verify_prehash(
            SlhDsaVariant::Sha2_128f,
            HashSlhDsaAlg::Sha256,
            &pk_sha2,
            b"msg",
            b"ctx",
            &pure_sig,
        )
        .is_err()
    );
    assert!(slh_dsa::verify(SlhDsaVariant::Shake128f, &pk_shake, b"msg", b"ctx", &pure_sig).is_err());

    let ph_sig = slh_dsa::sign_prehash_deterministic(
        SlhDsaVariant::Sha2_128f,
        HashSlhDsaAlg::Sha256,
        &sk_sha2,
        b"msg",
        b"ctx",
    )
    .unwrap();
    assert!(slh_dsa::verify(SlhDsaVariant::Sha2_128f, &pk_sha2, b"msg", b"ctx", &ph_sig).is_err());
    assert!(
        slh_dsa::verify_prehash(
            SlhDsaVariant::Sha2_128f,
            HashSlhDsaAlg::Sha512,
            &pk_sha2,
            b"msg",
            b"ctx",
            &ph_sig,
        )
        .is_err()
    );
}

#[test]
fn f3_t2_slh_dsa_tampered_msg_sig_and_truncated_oversized_rejected() {
    let variant = SlhDsaVariant::Shake128f;
    let (_pk_len, _sk_len, sig_len) = slh_lens(variant);
    let (sk, pk) = slh_dsa::generate_keypair(variant).unwrap();
    let sig = slh_dsa::sign_deterministic(variant, &sk, b"authentic", b"ctx").unwrap();

    assert!(slh_dsa::verify(variant, &pk, b"tampered!", b"ctx", &sig).is_err());

    let raw = sig.as_bytes();
    let mut flipped = raw.to_vec();
    flipped[sig_len / 3] ^= 0x01;
    let bad_sig = SlhDsaSignature::from_bytes(variant, &flipped).unwrap();
    assert!(slh_dsa::verify(variant, &pk, b"authentic", b"ctx", &bad_sig).is_err());

    assert!(SlhDsaSignature::from_bytes(variant, &raw[..sig_len - 1]).is_err());
    let mut over = raw.to_vec();
    over.push(0x99);
    assert!(SlhDsaSignature::from_bytes(variant, &over).is_err());
}

#[test]
fn f3_t2_signature_engine_rejects_mismatched_alg_wrong_key_and_empty_key() {
    let mut km = KeyManager::new();
    km.initialize().unwrap();
    let mut se = SignatureEngine::new();
    se.initialize().unwrap();

    let (sk_slh, pk_slh) = km
        .generate_key_pair(
            "slh_test".to_string(),
            KeyType::Private,
            KeyAlgorithm::SlhDsaShake128f,
            SecurityLevel::Critical,
        )
        .unwrap();
    let sig_slh = se.sign_data(&sk_slh, b"doc").unwrap();

    // Algorithm mismatch in public key (claiming SPHINCS for Shake128f key/sig)
    let mut wrong_alg_pk = pk_slh.clone();
    wrong_alg_pk.key_algorithm = KeyAlgorithm::SPHINCS;
    assert!(se.verify_signature(&wrong_alg_pk, &sig_slh, b"doc").is_err());

    // Wrong key bytes of valid length fail verification
    let (_sk_other, pk_other) = km
        .generate_key_pair(
            "slh_other".to_string(),
            KeyType::Private,
            KeyAlgorithm::SlhDsaShake128f,
            SecurityLevel::Critical,
        )
        .unwrap();
    assert!(!se.verify_signature(&pk_other, &sig_slh, b"doc").unwrap());

    // Empty / corrupted key material fails closed
    let mut empty_pk = pk_slh;
    empty_pk.key_data.clear();
    assert!(se.verify_signature(&empty_pk, &sig_slh, b"doc").is_err());

    // KEM / symmetric keys must never sign or verify
    let mut kg = KeyGenerator::new();
    kg.initialize().unwrap();
    let kem_key = kg
        .generate_key(
            "kem_forbid".to_string(),
            KeyType::Private,
            KeyAlgorithm::MlKem768,
            SecurityLevel::High,
        )
        .unwrap();
    assert!(se.sign_data(&kem_key, b"forbidden").is_err());
}

#[test]
fn f3_t2_archival_root_profile_empty_msg_and_context_boundary_255_vs_256() {
    let (sk, pk) = ArchivalRootProfile::generate_keypair().unwrap();
    let (_sk_other, pk_other) = ArchivalRootProfile::generate_keypair().unwrap();

    let ctx_255 = [0x7Eu8; 255];
    let ctx_256 = [0x7Eu8; 256];

    let sig_empty = ArchivalRootProfile::sign(&sk, b"", &ctx_255).unwrap();
    ArchivalRootProfile::verify(&pk, b"", &ctx_255, &sig_empty).unwrap();

    assert!(ArchivalRootProfile::verify(&pk_other, b"", &ctx_255, &sig_empty).is_err());
    assert!(ArchivalRootProfile::verify(&pk, b"non-empty", &ctx_255, &sig_empty).is_err());
    assert!(ArchivalRootProfile::sign(&sk, b"", &ctx_256).is_err());
    assert!(ArchivalRootProfile::verify(&pk, b"", &ctx_256, &sig_empty).is_err());
}
