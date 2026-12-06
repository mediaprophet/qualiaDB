//! Opaque-box E2E tests for E2E-5:
//! - **F13**: Official NIST ACVP, Wycheproof v1, `CRY-02.12` vectors & adversarial malformed guards
//! - **F14**: Side-channel hardening (`Zeroize`/`ZeroizeOnDrop`, redacted `Debug`, constant-time
//!   comparisons) & Tier-1 zero-heap 48-byte `NQuin` sidecar handles and culling kernels
//! - **F15**: CNSA 2.0 policy (`AlgorithmSpec`, `MinimaCache`, `PinAuthority`), crypto-agility
//!   sunset epochs & WASM pure-logic parity
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use std::sync::OnceLock;

#[cfg(not(target_arch = "wasm32"))]
use std::collections::{BTreeSet, HashMap};

use zeroize::{Zeroize, ZeroizeOnDrop};

use qualia_core_db::crypto::network::aead::{decrypt_in_place, encrypt_in_place};
use qualia_core_db::crypto::network::authority::{AuthoritySource, PinAuthority, PinConfig};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::authority::{
    AuthorityReceipt, KeyRequest, LocalBootstrap, PinHandle,
};
use qualia_core_db::crypto::network::dual_sign::{
    cose_sign1_frozen, single_algorithm_is_enough, DualProof,
};
use qualia_core_db::crypto::network::ed25519::public_from_seed as ed25519_public_from_seed;
use qualia_core_db::crypto::network::errors::CryptoError;
use qualia_core_db::crypto::network::hpke_pq::{self, HpkeAead, HpkeKdf, HpkeKem, HpkeMode};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::hybrid_kem::reject_weak_x25519_point;
use qualia_core_db::crypto::network::hybrid_kem::{
    Cnsa2HybridKem, QecpKemRef, XWingPublicKey, XWingSecretKey,
};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::hybrid_kem::XWingCiphertext;
use qualia_core_db::crypto::network::kdf::{
    hkdf_sha384, hmac_sha384, hmac_sha384_verify, hybrid_shared_secret,
};
use qualia_core_db::crypto::network::kem::{
    self, MlKem1024Secret, MlKem512Secret, MlKem768Secret, MlKemSecretKey, MlKemSharedSecret,
    MlKemVariant,
};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::kem::{MlKemCiphertext, MlKemPublicKey};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::key_provider::ProviderGrant;
use qualia_core_db::crypto::network::malformed::{
    fail_closed_on_malformed, is_all_zero_ct, reject_all_zero_dh, reject_malformed_kem_ct,
    reject_noncanonical_share, reject_reordered_flight, reject_stripped_dual, reject_truncated,
    reject_unknown_critical,
};
use qualia_core_db::crypto::network::minima::{
    automatic_classical_retry, enforce_cnsa_2_0_policy, select_profile, MinimaCache, PeerMinima,
    MAX_CACHED_MINIMA, PROFILE_CLASSICAL, PROFILE_QPR_PQ_1,
};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::mldsa::{HashMlDsaAlg, MlDsaPublicKey};
use qualia_core_db::crypto::network::mldsa::{self, MlDsaSecretKey, MlDsaVariant};
use qualia_core_db::crypto::network::pq_handshake::{
    application_data_allowed, classical_only_authority_is_enough, decode_initiator_share,
    encode_initiator_share, ml_kem_then_x25519_secret_input, qlink_domain, qsession_domain,
    transition, INITIATOR_SHARE_WIRE_LEN,
};
use qualia_core_db::crypto::network::qecp::{
    encode_signed_bundle87, sign_qecp87_deterministic, verify_qecp87, verify_signed_bundle87,
    QecpProof87, QecpProofRef, QecpPublicKey87, QecpSecretKey87, QECP_BUNDLE87_WIRE_LEN,
    QECP_PROOF87_WIRE_LEN, QECP_SUITE_MLDSA65_ED25519, QECP_SUITE_MLDSA87_ED25519,
};
use qualia_core_db::crypto::network::share_encoding::{
    decode_responder_share, encode_responder_share, hybrid_ikm, responder_share_has_version_prefix,
    RESPONDER_SHARE_WIRE_LEN,
};
use qualia_core_db::crypto::network::slh_dsa::{self, SlhDsaSecretKey, SlhDsaVariant};
use qualia_core_db::crypto::network::threshold_pq::ThresholdShare;
use qualia_core_db::crypto::network::transcript::{Transcript, MAX_TRANSCRIPT};
use qualia_core_db::crypto::network::types::{
    AlgorithmSpec, KeyEpoch, KeyPurpose, NistSecurityLevel, AEAD_KEY_LEN, AEAD_NONCE_LEN,
    AEAD_TAG_LEN, ED25519_SIG_LEN, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN, ML_DSA_87_PK_LEN,
    ML_KEM_1024_PK_LEN, ML_KEM_768_CT_LEN, ML_KEM_768_PK_LEN, SHA384_LEN, X25519_LEN,
};
use qualia_core_db::crypto::network::x25519::X25519Secret;
#[cfg(feature = "pq-kem")]
use qualia_core_db::crypto::pq_kem_shim::{
    encapsulate as shim_encapsulate, generate_kyber768_keypair, KemSecretKey, KemSharedSecret,
};
use qualia_core_db::crypto::pq_sd::SdNQuin;
use qualia_core_db::crypto::zk_pq::{self, ZkPqBackend};
use qualia_core_db::net::qdnf::crypto::finished::{finished_mac, verify_finished};
use qualia_core_db::net::qdnf::crypto::handshake::{
    initiator_share, HandshakeState, FORBIDDEN_ZERO_RTT,
};
use qualia_core_db::net::qdnf::errors::QdnfError;
use qualia_core_db::net::qdnf::types::StrongDigest;
use qualia_core_db::NQuin;

#[cfg(feature = "zk-culling")]
use qualia_core_db::crypto::zk_culling::{
    compute_policy_leaf, cull_quins_by_clearance, cull_quins_public_only,
    cull_quins_with_zk_proof, prove_access, quin_sensitivity, DeonticAccessWitness, DeonticCrs,
    PolicyMerkleTree, ZkAccessVerifier, ZkCullingError, SENSITIVITY_CLASSIFIED,
    SENSITIVITY_RESTRICTED,
};

use super::{assert_redacted_debug, det_bytes, det_seed, hex_decode, make_test_quin};
#[cfg(not(target_arch = "wasm32"))]
use super::{ensure_external_vectors_available, load_acvp_pair, load_wycheproof};

// ============================================================================
// Shared JSON Vector Helpers & Tier-1 Zero-Heap Fixtures
// ============================================================================

#[cfg(not(target_arch = "wasm32"))]
fn acvp_test_groups(root: &serde_json::Value) -> &[serde_json::Value] {
    if let Some(groups) = root.get("testGroups").and_then(|v| v.as_array()) {
        return groups.as_slice();
    }
    if let Some(arr) = root.as_array() {
        for item in arr {
            if let Some(groups) = item.get("testGroups").and_then(|v| v.as_array()) {
                return groups.as_slice();
            }
        }
    }
    panic!("ACVP JSON missing 'testGroups' array");
}

#[cfg(not(target_arch = "wasm32"))]
fn acvp_expected_map<'a>(
    expected_root: &'a serde_json::Value,
) -> HashMap<u64, HashMap<u64, &'a serde_json::Value>> {
    let mut by_group = HashMap::new();
    for g in acvp_test_groups(expected_root) {
        let tg_id = g["tgId"].as_u64().expect("ACVP expected group missing tgId");
        let mut by_tc = HashMap::new();
        for t in g["tests"].as_array().expect("ACVP expected tests array") {
            let tc_id = t["tcId"].as_u64().expect("ACVP expected test missing tcId");
            by_tc.insert(tc_id, t);
        }
        by_group.insert(tg_id, by_tc);
    }
    by_group
}

#[cfg(not(target_arch = "wasm32"))]
fn map_ml_kem_variant(param_set: &str) -> MlKemVariant {
    match param_set {
        "ML-KEM-512" => MlKemVariant::MlKem512,
        "ML-KEM-768" => MlKemVariant::MlKem768,
        "ML-KEM-1024" => MlKemVariant::MlKem1024,
        other => panic!("Unexpected ML-KEM parameterSet: {other}"),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn map_ml_dsa_variant(param_set: &str) -> MlDsaVariant {
    match param_set {
        "ML-DSA-44" => MlDsaVariant::MlDsa44,
        "ML-DSA-65" => MlDsaVariant::MlDsa65,
        "ML-DSA-87" => MlDsaVariant::MlDsa87,
        other => panic!("Unexpected ML-DSA parameterSet: {other}"),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn map_hash_ml_dsa_alg(hash_alg: &str) -> Option<HashMlDsaAlg> {
    match hash_alg {
        "SHA2-256" => Some(HashMlDsaAlg::Sha256),
        "SHA2-512" => Some(HashMlDsaAlg::Sha512),
        "SHAKE-256" => Some(HashMlDsaAlg::Shake256),
        _ => None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn map_slh_dsa_variant(param_set: &str) -> SlhDsaVariant {
    match param_set {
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
        other => panic!("Unexpected SLH-DSA parameterSet: {other}"),
    }
}

fn assert_zeroize_on_drop<T: ZeroizeOnDrop>() {}
fn assert_zeroize<T: Zeroize>() {}

struct Tier1HotFixtures {
    qecp_pk: QecpPublicKey87,
    qecp_proof: QecpProof87,
    kem_ref: QecpKemRef,
    sd_nquin: SdNQuin,
    input_quins: [NQuin; 6],
    zk_pq_proof: Vec<u8>,
    zk_pq_root: [u8; 32],
    zk_pq_backend: ZkPqBackend,
}

static TIER1_FIXTURES: OnceLock<Tier1HotFixtures> = OnceLock::new();

fn tier1_fixtures() -> &'static Tier1HotFixtures {
    TIER1_FIXTURES.get_or_init(|| {
        let master = det_seed(0xF14_0001);
        let (sk, qecp_pk) = QecpSecretKey87::derive_from_master_seed(&master, b"tier1-hot");
        let mut qecp_proof = QecpProof87::zeroed();
        sign_qecp87_deterministic(&sk, b"tier1-payload", b"tier1-ctx", &mut qecp_proof)
            .expect("deterministic QECP87 sign");

        let xwing_seed = det_seed(0xF14_0002);
        let (_x_sk, x_pk) = XWingSecretKey::from_seed(&xwing_seed).unwrap();
        let eseed: [u8; 64] = det_bytes(0xF14_0003, 64).try_into().unwrap();
        let (ct, ss) = x_pk.encapsulate_deterministic(&eseed).unwrap();
        let kem_ref = QecpKemRef::from_xwing_exchange(7, &x_pk, &ct, &ss, 1_765_000_000);

        let claim_digest = det_seed(0xF14_0004);
        let sd_nquin = SdNQuin::new(11, claim_digest, 0b0101, 1_765_000_001);

        let input_quins = [
            make_test_quin(1, 0xA1, 0xAA, (0u64 << 56) | 0x11, 1),
            make_test_quin(2, 0xA2, 0xBB, (1u64 << 56) | 0x22, 2),
            make_test_quin(3, 0xA3, 0xCC, (2u64 << 56) | 0x33, 3),
            make_test_quin(4, 0xA4, 0xDD, (0u64 << 56) | 0x44, 4),
            make_test_quin(5, 0xA5, 0xEE, (1u64 << 56) | 0x55, 5),
            make_test_quin(6, 0xA6, 0xFF, (2u64 << 56) | 0x66, 6),
        ];

        let zk_pq_backend = ZkPqBackend::new_deterministic(det_seed(0xF14_0005));
        let (zk_pq_root, zk_pq_proof) = zk_pq_backend
            .prove_clearance_access(1, 1_000, 2_000, 1_500, 1)
            .expect("zk_pq proof generation");

        Tier1HotFixtures {
            qecp_pk,
            qecp_proof,
            kem_ref,
            sd_nquin,
            input_quins,
            zk_pq_proof,
            zk_pq_root,
            zk_pq_backend,
        }
    })
}

/// Pre-warms any lazy `OnceLock` fixtures outside the zero-heap measurement window.
pub fn prepare_tier1_zero_heap_fixtures() {
    let _ = tier1_fixtures();
}

/// Executes all Tier-1 zero-heap hot paths without performing any heap allocations.
///
/// Designed for both in-process verification (`f14_t1_*`) and isolated `#[global_allocator]`
/// measurement inside `tests/pqc_e2e_zero_heap.rs`.
pub fn exercise_tier1_zero_heap_hot_paths() {
    let fx = tier1_fixtures();

    let pref = QecpProofRef::from_verified_proof87(42, &fx.qecp_pk, &fx.qecp_proof, 1_765_000_000);
    let q_proof = pref.to_nquin(0x10_0001);
    assert!(q_proof.verify_ecc_parity());
    assert_ne!(q_proof.object & (1u64 << 63), 0);
    assert_eq!(
        q_proof.parity,
        NQuin::calculate_parity(
            q_proof.subject,
            q_proof.predicate,
            q_proof.object,
            q_proof.context,
            q_proof.metadata
        )
    );

    let q_kem = fx.kem_ref.to_nquin(0x10_0002);
    assert!(q_kem.verify_ecc_parity());
    assert_ne!(q_kem.object & (1u64 << 63), 0);

    let q_sd = fx.sd_nquin.to_nquin(0x10_0003);
    assert!(q_sd.verify_ecc_parity());
    assert_ne!(q_sd.object & (1u64 << 63), 0);

    #[cfg(feature = "zk-culling")]
    {
        let mut out_pub = [NQuin::default(); 6];
        let n_pub = cull_quins_public_only(&fx.input_quins, &mut out_pub);
        assert_eq!(n_pub, 2);
        assert!(out_pub[..n_pub].iter().all(|q| q.verify_ecc_parity()));

        let mut out_rest = [NQuin::default(); 6];
        let n_rest =
            cull_quins_by_clearance(&fx.input_quins, &mut out_rest, SENSITIVITY_RESTRICTED);
        assert_eq!(n_rest, 4);
        assert!(out_rest[..n_rest].iter().all(|q| q.verify_ecc_parity()));
    }

    let mut out_pq = [NQuin::default(); 6];
    let n_pq = zk_pq::cull_quins_zero_heap(&fx.input_quins, &mut out_pq, 1);
    assert_eq!(n_pq, 4);
    assert!(out_pq[..n_pq].iter().all(|q| q.verify_ecc_parity()));

    let mut out_gated = [NQuin::default(); 6];
    let n_gated = fx
        .zk_pq_backend
        .cull_quins_with_proof_zero_heap(
            &fx.zk_pq_proof,
            &fx.zk_pq_root,
            1_500,
            1,
            &fx.input_quins,
            &mut out_gated,
        )
        .expect("zk_pq zero-heap proof-gated culling");
    assert_eq!(n_gated, 4);
    assert!(out_gated[..n_gated].iter().all(|q| q.verify_ecc_parity()));
}

/// Exercises proof-gated `zk_culling::cull_quins_with_zk_proof` (Groth16) and `zk_pq`
/// culling end-to-end with pre-allocated output buffers.
pub fn exercise_zk_proof_gated_culling_end_to_end() {
    let fx = tier1_fixtures();
    #[cfg(feature = "zk-culling")]
    {
        use ark_bls12_381::Fr;
        let crs = DeonticCrs::generate().expect("DeonticCrs::generate");
        let verifier = crs.verifier();
        let did = Fr::from(0xA11CE_u64);
        let role = Fr::from(0xB01E_u64);
        let action = Fr::from(0xAC71_u64);
        let leaf0 = compute_policy_leaf(Fr::from(1u64), Fr::from(2u64), Fr::from(3u64), 0, 100, 200);
        let leaf1 = compute_policy_leaf(did, role, action, 1, 1_000, 2_000);
        let tree = PolicyMerkleTree::new(&[leaf0, leaf1]);
        let mp = tree.proof(1).expect("leaf 1 proof");
        let witness = DeonticAccessWitness::from_merkle_proof(
            did, role, action, 1, 1_000, 2_000, &mp,
        );
        let root = tree.root();
        let proof_bytes = prove_access(&crs.pk, &witness, root, 1_500, 1).expect("prove_access");

        let mut out = [NQuin::default(); 6];
        let count = cull_quins_with_zk_proof(
            &verifier,
            &proof_bytes,
            root,
            1_500,
            SENSITIVITY_RESTRICTED,
            &fx.input_quins,
            &mut out,
        )
        .expect("cull_quins_with_zk_proof");
        assert_eq!(count, 4);
        for q in &out[..count] {
            assert!(quin_sensitivity(q) <= SENSITIVITY_RESTRICTED);
            assert!(q.verify_ecc_parity());
        }
    }
    let _ = fx;
}

// ============================================================================
// F13: Official NIST ACVP, Wycheproof, CRY-02.12 Vectors & Adversarial Malformed
// ============================================================================

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn f13_t1_acvp_ml_kem_keygen_and_encap_decap_fips203() {
    if !ensure_external_vectors_available() {
        return;
    }

    let (kg_prompt, kg_expected) = load_acvp_pair("ML-KEM-keyGen-FIPS203");
    let kg_exp_map = acvp_expected_map(&kg_expected);
    let mut kg_count = 0usize;

    for group in acvp_test_groups(&kg_prompt) {
        let tg_id = group["tgId"].as_u64().unwrap();
        let variant = map_ml_kem_variant(group["parameterSet"].as_str().unwrap());
        let exp_tests = &kg_exp_map[&tg_id];

        for test in group["tests"].as_array().unwrap() {
            let tc_id = test["tcId"].as_u64().unwrap();
            let exp = exp_tests[&tc_id];
            let d: [u8; 32] = hex_decode(test["d"].as_str().unwrap()).try_into().unwrap();
            let z: [u8; 32] = hex_decode(test["z"].as_str().unwrap()).try_into().unwrap();

            let (dk, ek) = kem::keygen_from_seed(variant, &d, &z).expect("ACVP ML-KEM keygen");
            assert_eq!(ek.as_bytes(), hex_decode(exp["ek"].as_str().unwrap()).as_slice());
            assert_eq!(dk.as_bytes(), hex_decode(exp["dk"].as_str().unwrap()).as_slice());
            kg_count += 1;
        }
    }
    assert_eq!(kg_count, 75, "Expected all 75 ML-KEM-keyGen-FIPS203 vectors");

    let (ed_prompt, ed_expected) = load_acvp_pair("ML-KEM-encapDecap-FIPS203");
    let ed_exp_map = acvp_expected_map(&ed_expected);
    let mut ed_count = 0usize;

    for group in acvp_test_groups(&ed_prompt) {
        let tg_id = group["tgId"].as_u64().unwrap();
        let variant = map_ml_kem_variant(group["parameterSet"].as_str().unwrap());
        let func = group["function"].as_str().unwrap();
        let exp_tests = &ed_exp_map[&tg_id];

        for test in group["tests"].as_array().unwrap() {
            let tc_id = test["tcId"].as_u64().unwrap();
            let exp = exp_tests[&tc_id];

            match func {
                "encapsulation" => {
                    let ek_bytes = hex_decode(test["ek"].as_str().unwrap());
                    let m: [u8; 32] = hex_decode(test["m"].as_str().unwrap()).try_into().unwrap();
                    let pk = MlKemPublicKey::from_bytes(variant, &ek_bytes)
                        .expect("valid encaps key");
                    let (ss, ct) = kem::encapsulate_deterministic(variant, &pk, &m)
                        .expect("ACVP ML-KEM encaps");
                    assert_eq!(ct.as_bytes(), hex_decode(exp["c"].as_str().unwrap()).as_slice());
                    assert_eq!(ss.as_bytes(), hex_decode(exp["k"].as_str().unwrap()).as_slice());
                }
                "decapsulation" => {
                    let dk_bytes = hex_decode(test["dk"].as_str().unwrap());
                    let ct_bytes = hex_decode(test["c"].as_str().unwrap());
                    let sk = MlKemSecretKey::from_bytes(variant, &dk_bytes)
                        .expect("valid decaps key");
                    let ct = MlKemCiphertext::from_bytes(variant, &ct_bytes)
                        .expect("valid ciphertext");
                    let ss = sk.decapsulate(&ct).expect("ACVP ML-KEM decaps");
                    assert_eq!(ss.as_bytes(), hex_decode(exp["k"].as_str().unwrap()).as_slice());
                }
                "encapsulationKeyCheck" => {
                    let ek_bytes = hex_decode(test["ek"].as_str().unwrap());
                    let passed = exp["testPassed"].as_bool().unwrap();
                    assert_eq!(
                        MlKemPublicKey::from_bytes(variant, &ek_bytes).is_ok(),
                        passed,
                        "encapsulationKeyCheck mismatch tg={tg_id} tc={tc_id}"
                    );
                }
                "decapsulationKeyCheck" => {
                    let dk_bytes = hex_decode(test["dk"].as_str().unwrap());
                    let passed = exp["testPassed"].as_bool().unwrap();
                    assert_eq!(
                        MlKemSecretKey::from_bytes(variant, &dk_bytes).is_ok(),
                        passed,
                        "decapsulationKeyCheck mismatch tg={tg_id} tc={tc_id}"
                    );
                }
                other => panic!("Unexpected ML-KEM encapDecap function: {other}"),
            }
            ed_count += 1;
        }
    }
    assert_eq!(ed_count, 165, "Expected all 165 ML-KEM-encapDecap-FIPS203 vectors");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn f13_t1_acvp_ml_dsa_keygen_siggen_sigver_fips204() {
    if !ensure_external_vectors_available() {
        return;
    }

    let (kg_prompt, kg_expected) = load_acvp_pair("ML-DSA-keyGen-FIPS204");
    let kg_exp_map = acvp_expected_map(&kg_expected);
    let mut kg_count = 0usize;
    for group in acvp_test_groups(&kg_prompt) {
        let tg_id = group["tgId"].as_u64().unwrap();
        let variant = map_ml_dsa_variant(group["parameterSet"].as_str().unwrap());
        let exp_tests = &kg_exp_map[&tg_id];
        for test in group["tests"].as_array().unwrap() {
            let tc_id = test["tcId"].as_u64().unwrap();
            let exp = exp_tests[&tc_id];
            let seed: [u8; 32] = hex_decode(test["seed"].as_str().unwrap()).try_into().unwrap();
            let (sk, pk) = mldsa::keygen_from_seed(variant, &seed);
            assert_eq!(pk.as_bytes(), hex_decode(exp["pk"].as_str().unwrap()).as_slice());
            assert_eq!(sk.as_bytes(), hex_decode(exp["sk"].as_str().unwrap()).as_slice());
            kg_count += 1;
        }
    }
    assert_eq!(kg_count, 75, "Expected all 75 ML-DSA-keyGen-FIPS204 vectors");

    let (sg_prompt, sg_expected) = load_acvp_pair("ML-DSA-sigGen-FIPS204");
    let sg_exp_map = acvp_expected_map(&sg_expected);
    let mut sg_checked = 0usize;
    for group in acvp_test_groups(&sg_prompt) {
        if group["signatureInterface"].as_str() != Some("external") {
            continue;
        }
        let tg_id = group["tgId"].as_u64().unwrap();
        let variant = map_ml_dsa_variant(group["parameterSet"].as_str().unwrap());
        let deterministic = group["deterministic"].as_bool().unwrap();
        let pre_hash = group["preHash"].as_str().unwrap_or("pure");
        let exp_tests = &sg_exp_map[&tg_id];

        for test in group["tests"].as_array().unwrap() {
            let tc_id = test["tcId"].as_u64().unwrap();
            let exp = exp_tests[&tc_id];
            let sk_bytes = hex_decode(test["sk"].as_str().unwrap());
            let sk = MlDsaSecretKey::from_bytes(variant, &sk_bytes).expect("valid ML-DSA sk");
            let msg = hex_decode(test["message"].as_str().unwrap());
            let ctx = hex_decode(test["context"].as_str().unwrap_or(""));
            let rnd: [u8; 32] = if deterministic {
                [0u8; 32]
            } else {
                hex_decode(test["rnd"].as_str().unwrap()).try_into().unwrap()
            };

            let sig = match pre_hash {
                "pure" => mldsa::sign_pure_with_rnd(&sk, &msg, &ctx, &rnd)
                    .expect("ACVP ML-DSA pure sigGen"),
                "preHash" => {
                    let Some(alg) = map_hash_ml_dsa_alg(test["hashAlg"].as_str().unwrap_or(""))
                    else {
                        continue;
                    };
                    mldsa::sign_hash_ml_dsa_with_rnd(&sk, alg, &msg, &ctx, &rnd)
                        .expect("ACVP HashML-DSA sigGen")
                }
                _ => continue,
            };
            assert_eq!(sig, hex_decode(exp["signature"].as_str().unwrap()));
            sg_checked += 1;
        }
    }
    assert!(sg_checked > 0, "Expected non-zero ML-DSA-sigGen-FIPS204 checks");

    let (sv_prompt, sv_expected) = load_acvp_pair("ML-DSA-sigVer-FIPS204");
    let sv_exp_map = acvp_expected_map(&sv_expected);
    let mut sv_checked = 0usize;
    for group in acvp_test_groups(&sv_prompt) {
        if group["signatureInterface"].as_str() != Some("external") {
            continue;
        }
        let tg_id = group["tgId"].as_u64().unwrap();
        let variant = map_ml_dsa_variant(group["parameterSet"].as_str().unwrap());
        let pre_hash = group["preHash"].as_str().unwrap_or("pure");
        let exp_tests = &sv_exp_map[&tg_id];

        for test in group["tests"].as_array().unwrap() {
            let tc_id = test["tcId"].as_u64().unwrap();
            let exp = exp_tests[&tc_id];
            let passed = exp["testPassed"].as_bool().unwrap();
            let pk_bytes = hex_decode(test["pk"].as_str().unwrap());
            let msg = hex_decode(test["message"].as_str().unwrap());
            let ctx = hex_decode(test["context"].as_str().unwrap_or(""));
            let sig = hex_decode(test["signature"].as_str().unwrap());

            let pk = match MlDsaPublicKey::from_bytes(variant, &pk_bytes) {
                Ok(pk) => pk,
                Err(_) => {
                    assert!(!passed, "invalid pk cannot pass sigVer");
                    sv_checked += 1;
                    continue;
                }
            };

            let ok = match pre_hash {
                "pure" => mldsa::verify_pure(&pk, &msg, &ctx, &sig).is_ok(),
                "preHash" => {
                    let Some(alg) = map_hash_ml_dsa_alg(test["hashAlg"].as_str().unwrap_or(""))
                    else {
                        continue;
                    };
                    mldsa::verify_hash_ml_dsa(&pk, alg, &msg, &ctx, &sig).is_ok()
                }
                _ => continue,
            };
            assert_eq!(ok, passed, "ML-DSA sigVer mismatch tg={tg_id} tc={tc_id}");
            sv_checked += 1;
        }
    }
    assert!(sv_checked > 0, "Expected non-zero ML-DSA-sigVer-FIPS204 checks");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn f13_t1_acvp_slh_dsa_keygen_sigver_fips205_all_12_variants() {
    if !ensure_external_vectors_available() {
        return;
    }

    let (kg_prompt, kg_expected) = load_acvp_pair("SLH-DSA-keyGen-FIPS205");
    let kg_exp_map = acvp_expected_map(&kg_expected);
    let mut seen_kg = BTreeSet::new();

    for group in acvp_test_groups(&kg_prompt) {
        let tg_id = group["tgId"].as_u64().unwrap();
        let param = group["parameterSet"].as_str().unwrap();
        let variant = map_slh_dsa_variant(param);
        seen_kg.insert(param.to_string());
        let exp_tests = &kg_exp_map[&tg_id];

        for test in group["tests"].as_array().unwrap() {
            let tc_id = test["tcId"].as_u64().unwrap();
            let exp = exp_tests[&tc_id];
            let sk_seed = hex_decode(test["skSeed"].as_str().unwrap());
            let sk_prf = hex_decode(test["skPrf"].as_str().unwrap());
            let pk_seed = hex_decode(test["pkSeed"].as_str().unwrap());
            let (sk, pk) = slh_dsa::keygen_from_seeds(variant, &sk_seed, &sk_prf, &pk_seed)
                .expect("ACVP SLH-DSA keygen");
            assert_eq!(pk, hex_decode(exp["pk"].as_str().unwrap()));
            assert_eq!(sk.as_bytes(), hex_decode(exp["sk"].as_str().unwrap()).as_slice());
        }
    }
    assert_eq!(seen_kg.len(), 12, "Expected all 12 FIPS 205 parameter sets in keyGen");

    let (sv_prompt, sv_expected) = load_acvp_pair("SLH-DSA-sigVer-FIPS205");
    let sv_exp_map = acvp_expected_map(&sv_expected);
    let mut seen_sv = BTreeSet::new();

    for group in acvp_test_groups(&sv_prompt) {
        if group["signatureInterface"].as_str() != Some("external")
            || group["preHash"].as_str() != Some("pure")
        {
            continue;
        }
        let tg_id = group["tgId"].as_u64().unwrap();
        let param = group["parameterSet"].as_str().unwrap();
        let variant = map_slh_dsa_variant(param);
        seen_sv.insert(param.to_string());
        let exp_tests = &sv_exp_map[&tg_id];

        for test in group["tests"].as_array().unwrap() {
            let tc_id = test["tcId"].as_u64().unwrap();
            let exp = exp_tests[&tc_id];
            let passed = exp["testPassed"].as_bool().unwrap();
            let pk = hex_decode(test["pk"].as_str().unwrap());
            let msg = hex_decode(test["message"].as_str().unwrap());
            let ctx = hex_decode(test["context"].as_str().unwrap_or(""));
            let sig = hex_decode(test["signature"].as_str().unwrap());
            assert_eq!(
                slh_dsa::verify_pure(variant, &pk, &msg, &ctx, &sig).is_ok(),
                passed,
                "SLH-DSA sigVer mismatch {param} tg={tg_id} tc={tc_id}"
            );
        }
    }
    assert_eq!(seen_sv.len(), 12, "Expected all 12 FIPS 205 parameter sets in sigVer");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn f13_t1_acvp_xwing_and_wycheproof_pqc_valid_vectors() {
    if !ensure_external_vectors_available() {
        return;
    }

    let (xw_kg_prompt, xw_kg_exp) = load_acvp_pair("X-WING-keyGen-1.0");
    let xw_kg_map = acvp_expected_map(&xw_kg_exp);
    for group in acvp_test_groups(&xw_kg_prompt) {
        let tg_id = group["tgId"].as_u64().unwrap();
        let exp_tests = &xw_kg_map[&tg_id];
        for test in group["tests"].as_array().unwrap() {
            let tc_id = test["tcId"].as_u64().unwrap();
            let exp = exp_tests[&tc_id];
            let seed: [u8; 32] = hex_decode(test["seed"].as_str().unwrap()).try_into().unwrap();
            let (sk, pk) = XWingSecretKey::from_seed(&seed).unwrap();
            assert_eq!(pk.as_bytes(), hex_decode(exp["pk"].as_str().unwrap()).as_slice());
            assert_eq!(sk.seed_bytes(), hex_decode(exp["dk"].as_str().unwrap()).as_slice());
        }
    }

    let (xw_ed_prompt, xw_ed_exp) = load_acvp_pair("X-WING-encapDecap-1.0");
    let xw_ed_map = acvp_expected_map(&xw_ed_exp);
    for group in acvp_test_groups(&xw_ed_prompt) {
        let tg_id = group["tgId"].as_u64().unwrap();
        let func = group["function"].as_str().unwrap();
        let exp_tests = &xw_ed_map[&tg_id];
        for test in group["tests"].as_array().unwrap() {
            let tc_id = test["tcId"].as_u64().unwrap();
            let exp = exp_tests[&tc_id];
            match func {
                "encapsulation" => {
                    let pk = XWingPublicKey::from_bytes(&hex_decode(test["pk"].as_str().unwrap()))
                        .expect("valid X-Wing pk");
                    let eseed: [u8; 64] =
                        hex_decode(test["eseed"].as_str().unwrap()).try_into().unwrap();
                    let (ct, ss) = pk.encapsulate_deterministic(&eseed).unwrap();
                    assert_eq!(ct.as_bytes(), hex_decode(exp["ct"].as_str().unwrap()).as_slice());
                    assert_eq!(ss.as_bytes(), hex_decode(exp["ss"].as_str().unwrap()).as_slice());
                }
                "decapsulation" => {
                    let dk: [u8; 32] = hex_decode(test["dk"].as_str().unwrap()).try_into().unwrap();
                    let (sk, _) = XWingSecretKey::from_seed(&dk).unwrap();
                    let ct = XWingCiphertext::from_bytes(&hex_decode(test["ct"].as_str().unwrap()))
                        .expect("valid X-Wing ct");
                    let ss = sk.decapsulate(&ct).expect("X-Wing decaps");
                    assert_eq!(ss.as_bytes(), hex_decode(exp["ss"].as_str().unwrap()).as_slice());
                }
                other => panic!("Unexpected X-WING function: {other}"),
            }
        }
    }

    for (file, variant) in [
        ("mlkem_512_keygen_seed_test.json", MlKemVariant::MlKem512),
        ("mlkem_768_keygen_seed_test.json", MlKemVariant::MlKem768),
        ("mlkem_1024_keygen_seed_test.json", MlKemVariant::MlKem1024),
    ] {
        let wp = load_wycheproof(file);
        for g in wp["testGroups"].as_array().unwrap() {
            for t in g["tests"].as_array().unwrap() {
                if t["result"].as_str() != Some("valid") {
                    continue;
                }
                let seed = hex_decode(t["seed"].as_str().unwrap());
                let d: [u8; 32] = seed[..32].try_into().unwrap();
                let z: [u8; 32] = seed[32..64].try_into().unwrap();
                let (dk, ek) = kem::keygen_from_seed(variant, &d, &z).unwrap();
                assert_eq!(ek.as_bytes(), hex_decode(t["ek"].as_str().unwrap()).as_slice());
                assert_eq!(dk.as_bytes(), hex_decode(t["dk"].as_str().unwrap()).as_slice());
            }
        }
    }

    for (file, variant) in [
        ("mldsa_44_verify_test.json", MlDsaVariant::MlDsa44),
        ("mldsa_65_verify_test.json", MlDsaVariant::MlDsa65),
        ("mldsa_87_verify_test.json", MlDsaVariant::MlDsa87),
    ] {
        let wp = load_wycheproof(file);
        for g in wp["testGroups"].as_array().unwrap() {
            let pk_bytes = hex_decode(g["publicKey"].as_str().unwrap());
            let Ok(pk) = MlDsaPublicKey::from_bytes(variant, &pk_bytes) else {
                continue;
            };
            for t in g["tests"].as_array().unwrap() {
                if t["result"].as_str() != Some("valid") {
                    continue;
                }
                let flags: Vec<&str> = t["flags"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|f| f.as_str())
                    .collect();
                if flags.contains(&"Internal") {
                    continue;
                }
                let msg = hex_decode(t["msg"].as_str().unwrap());
                let ctx = hex_decode(t.get("ctx").and_then(|v| v.as_str()).unwrap_or(""));
                let sig = hex_decode(t["sig"].as_str().unwrap());
                assert!(
                    mldsa::verify_pure(&pk, &msg, &ctx, &sig).is_ok(),
                    "Valid Wycheproof {file} tcId={} rejected",
                    t["tcId"]
                );
            }
        }
    }

    for (file, hpke_kem) in [
        ("hpke_mlkem768_decrypt_test.json", HpkeKem::MlKem768),
        ("hpke_mlkem1024_decrypt_test.json", HpkeKem::MlKem1024),
    ] {
        let wp = load_wycheproof(file);
        for g in wp["testGroups"].as_array().unwrap() {
            let kdf = match g["kdf"].as_str().unwrap_or("") {
                "HKDF-SHA256" => HpkeKdf::HkdfSha256,
                "HKDF-SHA384" => HpkeKdf::HkdfSha384,
                _ => continue,
            };
            let aead = match g["aead"].as_str().unwrap_or("") {
                "ChaCha20Poly1305" => HpkeAead::ChaCha20Poly1305,
                "AES-256-GCM" => HpkeAead::Aes256Gcm,
                _ => continue,
            };
            for t in g["tests"].as_array().unwrap() {
                if t["result"].as_str() != Some("valid") {
                    continue;
                }
                let sk_r = hex_decode(t["skRm"].as_str().unwrap());
                let info = hex_decode(t["info"].as_str().unwrap());
                let aad = hex_decode(t["aad"].as_str().unwrap());
                let enc = hex_decode(t["enc"].as_str().unwrap());
                let ct = hex_decode(t["ct"].as_str().unwrap());
                let pt = hex_decode(t["pt"].as_str().unwrap());
                let sk_key = hpke_kem
                    .secret_from_seed_or_bytes(&sk_r)
                    .expect("Valid Wycheproof HPKE sk");
                let got = hpke_pq::open(
                    hpke_kem,
                    kdf,
                    aead,
                    &sk_key,
                    &enc,
                    &info,
                    &aad,
                    &ct,
                )
                .expect("Valid Wycheproof HPKE decrypt");
                assert_eq!(got, pt);
            }
        }
    }
}

#[test]
fn f13_t1_cry02_12_frozen_and_live_handshake_vectors() {
    // Frozen CRY-02.12 SHA-384 transcript, hybrid HKDF I2R, and HMAC-SHA-384 Finished vectors.
    let mut t = Transcript::new();
    t.append(b"suite", b"qpr-pq-1").unwrap();
    t.append(b"role", b"initiator").unwrap();
    let expected_transcript = hex_decode(
        "ee2f945dd01bbc31ae228d7c290e6e0af0565c340e9ce9aee937134108e830b1735ea4b105926b219c1ffbec2b448af5",
    );
    assert_eq!(t.digest().0.as_slice(), expected_transcript.as_slice());

    let kem_ss = [0x11u8; 32];
    let x_ss = [0x22u8; 32];
    let mut ikm = [0u8; 64];
    hybrid_ikm(&kem_ss, &x_ss, &mut ikm);
    let mut seq_check = [0u8; 64];
    ml_kem_then_x25519_secret_input(&kem_ss, &x_ss, &mut seq_check);
    assert_eq!(ikm, seq_check);

    let mut hybrid_i2r = [0u8; 32];
    hybrid_shared_secret(&kem_ss, &x_ss, b"qpr-pq-1/qlink/i2r", &mut hybrid_i2r).unwrap();
    let expected_hybrid_i2r =
        hex_decode("e4c3fcd4ce69a212c883d7114078ce410751cf110fb37d61ee618df833e1bea5");
    assert_eq!(hybrid_i2r.as_slice(), expected_hybrid_i2r.as_slice());

    let finished_secret = [0x42u8; AEAD_KEY_LEN];
    let fin = finished_mac(&finished_secret, &t.digest(), true).unwrap();
    let expected_fin = hex_decode(
        "5cde4e858f2da421619aa6b32ff7f2501cbd3eb67b690fbd69ca82c7d87da8711a77626b7f0abc02d78a71bc36cb58d9",
    );
    assert_eq!(fin.0.as_slice(), expected_fin.as_slice());
    verify_finished(&finished_secret, &t.digest(), true, &fin).unwrap();

    // Live CRY-02 share encoding + mutual QECP87 dual proofs bound to transcript.
    let (kem_sk, kem_pk) = MlKem768Secret::generate().unwrap();
    let x_init = X25519Secret::from_bytes(det_seed(0xC2_01));
    let x_resp = X25519Secret::from_bytes(det_seed(0xC2_02));
    let init_share = initiator_share(&det_seed(0xC2_01), &kem_pk).unwrap();
    assert_eq!(init_share.x25519_pk, x_init.public());

    let mut init_wire = [0u8; INITIATOR_SHARE_WIRE_LEN];
    assert_eq!(
        encode_initiator_share(&init_share, &mut init_wire).unwrap(),
        INITIATOR_SHARE_WIRE_LEN
    );
    let dec_init = decode_initiator_share(&init_wire).unwrap();

    let (ss_enc, kem_ct) = kem::encapsulate(&dec_init.ml_kem_pk).unwrap();
    let mut resp_wire = [0u8; RESPONDER_SHARE_WIRE_LEN];
    assert!(!responder_share_has_version_prefix());
    assert_eq!(
        encode_responder_share(&kem_ct, &x_resp.public(), &mut resp_wire).unwrap(),
        RESPONDER_SHARE_WIRE_LEN
    );
    let (dec_ct, dec_resp_x_pk) = decode_responder_share(&resp_wire).unwrap();
    let ss_dec = kem_sk.decapsulate(&dec_ct).unwrap();
    assert_eq!(ss_enc, ss_dec);
    assert_eq!(
        x_init.diffie_hellman(&dec_resp_x_pk).unwrap(),
        x_resp.diffie_hellman(&dec_init.x25519_pk).unwrap()
    );

    let (qecp_sk_i, qecp_pk_i) = QecpSecretKey87::derive_from_master_seed(&det_seed(0xC2_03), b"I");
    let (qecp_sk_r, qecp_pk_r) = QecpSecretKey87::derive_from_master_seed(&det_seed(0xC2_04), b"R");
    let mut live_t = Transcript::new();
    live_t.append(b"init", &init_wire).unwrap();
    live_t.append(b"resp", &resp_wire).unwrap();
    let td = live_t.digest();

    let mut proof_i = QecpProof87::zeroed();
    let mut proof_r = QecpProof87::zeroed();
    sign_qecp87_deterministic(&qecp_sk_i, &td.0, qlink_domain(), &mut proof_i).unwrap();
    sign_qecp87_deterministic(&qecp_sk_r, &td.0, qsession_domain(), &mut proof_r).unwrap();
    verify_qecp87(&qecp_pk_i, &td.0, qlink_domain(), &proof_i).unwrap();
    verify_qecp87(&qecp_pk_r, &td.0, qsession_domain(), &proof_r).unwrap();
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn f13_t1_wycheproof_hkdf_and_aead_valid_vectors() {
    if !ensure_external_vectors_available() {
        return;
    }

    let hkdf384 = load_wycheproof("hkdf_sha384_test.json");
    for g in hkdf384["testGroups"].as_array().unwrap() {
        for t in g["tests"].as_array().unwrap() {
            let ikm = hex_decode(t["ikm"].as_str().unwrap());
            let salt = hex_decode(t["salt"].as_str().unwrap());
            let info = hex_decode(t["info"].as_str().unwrap());
            let size = t["size"].as_u64().unwrap() as usize;
            let result = t["result"].as_str().unwrap();

            let mut okm = vec![0u8; size];
            let res = hkdf_sha384(Some(&salt), &ikm, &info, &mut okm);
            if result == "valid" && size > 0 {
                res.expect("valid Wycheproof HKDF-SHA384");
                assert_eq!(okm, hex_decode(t["okm"].as_str().unwrap()));
            } else if result == "invalid" {
                assert!(res.is_err(), "invalid HKDF-SHA384 size={size} must fail");
            }
        }
    }

    let cc = load_wycheproof("chacha20_poly1305_test.json");
    for g in cc["testGroups"].as_array().unwrap() {
        if g["ivSize"].as_u64() != Some(96)
            || g["keySize"].as_u64() != Some(256)
            || g["tagSize"].as_u64() != Some(128)
        {
            continue;
        }
        for t in g["tests"].as_array().unwrap() {
            let key: [u8; AEAD_KEY_LEN] =
                hex_decode(t["key"].as_str().unwrap()).try_into().unwrap();
            let iv_bytes = hex_decode(t["iv"].as_str().unwrap());
            let aad = hex_decode(t["aad"].as_str().unwrap());
            let msg = hex_decode(t["msg"].as_str().unwrap());
            let ct = hex_decode(t["ct"].as_str().unwrap());
            let tag_bytes = hex_decode(t["tag"].as_str().unwrap());
            if iv_bytes.len() != AEAD_NONCE_LEN || tag_bytes.len() != AEAD_TAG_LEN {
                continue;
            }
            let nonce: [u8; AEAD_NONCE_LEN] = iv_bytes.try_into().unwrap();
            let tag: [u8; AEAD_TAG_LEN] = tag_bytes.try_into().unwrap();

            match t["result"].as_str().unwrap() {
                "valid" => {
                    let mut buf = msg.clone();
                    let mut out_tag = [0u8; AEAD_TAG_LEN];
                    encrypt_in_place(&key, &nonce, &aad, &mut buf, &mut out_tag).unwrap();
                    assert_eq!(buf, ct);
                    assert_eq!(out_tag, tag);
                    decrypt_in_place(&key, &nonce, &aad, &mut buf, &tag).unwrap();
                    assert_eq!(buf, msg);
                }
                "invalid" => {
                    let mut buf = ct.clone();
                    assert_eq!(
                        decrypt_in_place(&key, &nonce, &aad, &mut buf, &tag),
                        Err(CryptoError::CryptoFailure)
                    );
                }
                _ => {}
            }
        }
    }

    let aes = load_wycheproof("aes_gcm_test.json");
    for g in aes["testGroups"].as_array().unwrap() {
        if g["keySize"].as_u64() != Some(256)
            || g["ivSize"].as_u64() != Some(96)
            || g["tagSize"].as_u64() != Some(128)
        {
            continue;
        }
        use aes_gcm::{aead::AeadInOut, Aes256Gcm, Key, KeyInit, Nonce, Tag};
        for t in g["tests"].as_array().unwrap() {
            let key_b = hex_decode(t["key"].as_str().unwrap());
            let iv_b = hex_decode(t["iv"].as_str().unwrap());
            let aad = hex_decode(t["aad"].as_str().unwrap());
            let msg = hex_decode(t["msg"].as_str().unwrap());
            let ct = hex_decode(t["ct"].as_str().unwrap());
            let tag_b = hex_decode(t["tag"].as_str().unwrap());
            if iv_b.len() != 12 || tag_b.len() != 16 {
                continue;
            }
            let cipher = Aes256Gcm::new(&Key::<Aes256Gcm>::try_from(key_b.as_slice()).unwrap());
            let nonce = Nonce::try_from(iv_b.as_slice()).unwrap();
            let tag = Tag::try_from(tag_b.as_slice()).unwrap();
            match t["result"].as_str().unwrap() {
                "valid" => {
                    let mut buf = msg.clone();
                    let got_tag = cipher
                        .encrypt_inout_detached(&nonce, &aad, buf.as_mut_slice().into())
                        .unwrap();
                    assert_eq!(buf, ct);
                    assert_eq!(got_tag.as_slice(), tag_b.as_slice());
                    cipher
                        .decrypt_inout_detached(&nonce, &aad, buf.as_mut_slice().into(), &tag)
                        .unwrap();
                    assert_eq!(buf, msg);
                }
                "invalid" => {
                    let mut buf = ct.clone();
                    assert!(cipher
                        .decrypt_inout_detached(&nonce, &aad, buf.as_mut_slice().into(), &tag)
                        .is_err());
                }
                _ => {}
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn f13_t2_wycheproof_x25519_and_hpke_low_order_acceptable_override_rejected() {
    if !ensure_external_vectors_available() {
        return;
    }

    // Critical security override: Wycheproof labels LowOrderPublic/ZeroSharedSecret as "acceptable"
    // under RFC 7748, but QualiaDB MUST reject ALL of them fail-closed.
    let wp_x = load_wycheproof("x25519_test.json");
    let mut overridden_count = 0usize;
    for g in wp_x["testGroups"].as_array().unwrap() {
        for t in g["tests"].as_array().unwrap() {
            let flags: Vec<&str> = t["flags"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|v| v.as_str())
                .collect();
            let is_low_order_or_zero =
                flags.contains(&"LowOrderPublic") || flags.contains(&"ZeroSharedSecret");
            if !is_low_order_or_zero {
                continue;
            }
            let priv_b = hex_decode(t["private"].as_str().unwrap());
            let pub_b = hex_decode(t["public"].as_str().unwrap());
            if priv_b.len() != 32 || pub_b.len() != 32 {
                continue;
            }
            let sk: [u8; 32] = priv_b.try_into().unwrap();
            let pk: [u8; 32] = pub_b.try_into().unwrap();
            let res = X25519Secret::from_bytes(sk).diffie_hellman(&pk);
            assert_eq!(
                res,
                Err(CryptoError::CryptoFailure),
                "LowOrderPublic/ZeroSharedSecret Wycheproof tcId={} MUST fail closed even if result={}",
                t["tcId"],
                t["result"]
            );
            assert!(
                reject_weak_x25519_point(&pk).is_err(),
                "hybrid_kem must reject weak X25519 point tcId={}",
                t["tcId"]
            );
            overridden_count += 1;
        }
    }
    assert!(
        overridden_count > 0,
        "Expected LowOrderPublic/ZeroSharedSecret cases in Wycheproof x25519_test.json"
    );

    let wp_hpke_x = load_wycheproof("hpke_x25519_decrypt_test.json");
    let mut hpke_weak_rejected = 0usize;
    for g in wp_hpke_x["testGroups"].as_array().unwrap() {
        let kdf = match g["kdf"].as_str().unwrap_or("") {
            "HKDF-SHA256" => HpkeKdf::HkdfSha256,
            "HKDF-SHA384" => HpkeKdf::HkdfSha384,
            _ => continue,
        };
        let aead = match g["aead"].as_str().unwrap_or("") {
            "ChaCha20Poly1305" => HpkeAead::ChaCha20Poly1305,
            "AES-256-GCM" => HpkeAead::Aes256Gcm,
            _ => continue,
        };
        for t in g["tests"].as_array().unwrap() {
            let flags: Vec<&str> = t["flags"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|v| v.as_str())
                .collect();
            let result = t["result"].as_str().unwrap();
            if result == "invalid"
                || flags.contains(&"SmallOrderEnc")
                || flags.contains(&"LowOrderPublic")
                || flags.contains(&"ZeroSharedSecret")
                || flags.contains(&"Twist")
            {
                let sk_r = hex_decode(t["skRm"].as_str().unwrap());
                let info = hex_decode(t["info"].as_str().unwrap());
                let aad = hex_decode(t["aad"].as_str().unwrap());
                let enc = hex_decode(t["enc"].as_str().unwrap());
                let ct = hex_decode(t["ct"].as_str().unwrap());
                let x25519_ok = if enc.len() == 32 && sk_r.len() == 32 {
                    let enc_arr: [u8; 32] = enc.as_slice().try_into().unwrap();
                    let sk_arr: [u8; 32] = sk_r.as_slice().try_into().unwrap();
                    reject_weak_x25519_point(&enc_arr)
                        .and_then(|()| X25519Secret::from_bytes(sk_arr).diffie_hellman(&enc_arr))
                        .and_then(|_| {
                            // Even for non-weak points with invalid tag/ct, PQ-HPKE rejects classical-only sk/enc
                            let sk = HpkeKem::XWing.secret_from_seed_or_bytes(&sk_r)?;
                            hpke_pq::open(HpkeKem::XWing, kdf, aead, &sk, &enc, &info, &aad, &ct)
                        })
                        .is_ok()
                } else {
                    false
                };
                assert!(
                    !x25519_ok,
                    "Weak/invalid hpke_x25519 tcId={} flags={flags:?} must fail closed",
                    t["tcId"]
                );
                hpke_weak_rejected += 1;
            }
        }
    }
    assert!(hpke_weak_rejected > 0);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn f13_t2_wycheproof_invalid_mlkem_and_mldsa_rejected() {
    if !ensure_external_vectors_available() {
        return;
    }

    let mut invalid_kem_checked = 0usize;
    for (file, variant) in [
        ("mlkem_512_encaps_test.json", MlKemVariant::MlKem512),
        ("mlkem_768_encaps_test.json", MlKemVariant::MlKem768),
        ("mlkem_1024_encaps_test.json", MlKemVariant::MlKem1024),
    ] {
        let wp = load_wycheproof(file);
        for g in wp["testGroups"].as_array().unwrap() {
            for t in g["tests"].as_array().unwrap() {
                if t["result"].as_str() != Some("invalid") {
                    continue;
                }
                let ek_b = hex_decode(t["ek"].as_str().unwrap());
                let m_b = hex_decode(t["m"].as_str().unwrap());
                let res = MlKemPublicKey::from_bytes(variant, &ek_b).and_then(|pk| {
                    let m: [u8; 32] = m_b.try_into().map_err(|_| CryptoError::Malformed)?;
                    kem::encapsulate_deterministic(variant, &pk, &m)
                });
                assert!(
                    res.is_err(),
                    "Invalid Wycheproof {file} tcId={} (flags={:?}) must fail closed",
                    t["tcId"],
                    t["flags"]
                );
                invalid_kem_checked += 1;
            }
        }
    }
    for (file, variant) in [
        ("mlkem_512_semi_expanded_decaps_test.json", MlKemVariant::MlKem512),
        ("mlkem_768_semi_expanded_decaps_test.json", MlKemVariant::MlKem768),
        ("mlkem_1024_semi_expanded_decaps_test.json", MlKemVariant::MlKem1024),
    ] {
        let wp = load_wycheproof(file);
        for g in wp["testGroups"].as_array().unwrap() {
            for t in g["tests"].as_array().unwrap() {
                if t["result"].as_str() != Some("invalid") {
                    continue;
                }
                let dk_b = hex_decode(t["dk"].as_str().unwrap());
                let ct_b = hex_decode(t["c"].as_str().unwrap());
                let res = MlKemSecretKey::from_bytes(variant, &dk_b).and_then(|sk| {
                    let ct = MlKemCiphertext::from_bytes(variant, &ct_b)?;
                    sk.decapsulate(&ct)
                });
                let expected_k = hex_decode(t.get("K").and_then(|v| v.as_str()).unwrap_or(""));
                let rejected_or_not_matching = match res {
                    Err(_) => true,
                    Ok(ss) => ss.as_bytes() != expected_k.as_slice(),
                };
                assert!(
                    rejected_or_not_matching,
                    "Invalid Wycheproof {file} tcId={} must reject or implicit-reject",
                    t["tcId"]
                );
                invalid_kem_checked += 1;
            }
        }
    }
    assert!(invalid_kem_checked > 0);

    let mut invalid_dsa_checked = 0usize;
    for (file, variant) in [
        ("mldsa_44_verify_test.json", MlDsaVariant::MlDsa44),
        ("mldsa_65_verify_test.json", MlDsaVariant::MlDsa65),
        ("mldsa_87_verify_test.json", MlDsaVariant::MlDsa87),
    ] {
        let wp = load_wycheproof(file);
        for g in wp["testGroups"].as_array().unwrap() {
            let pk_b = hex_decode(g["publicKey"].as_str().unwrap());
            for t in g["tests"].as_array().unwrap() {
                if t["result"].as_str() != Some("invalid") {
                    continue;
                }
                let msg = hex_decode(t["msg"].as_str().unwrap());
                let ctx = hex_decode(t.get("ctx").and_then(|v| v.as_str()).unwrap_or(""));
                let sig = hex_decode(t["sig"].as_str().unwrap());
                let verified = MlDsaPublicKey::from_bytes(variant, &pk_b)
                    .and_then(|pk| mldsa::verify_pure(&pk, &msg, &ctx, &sig))
                    .is_ok();
                assert!(
                    !verified,
                    "Invalid Wycheproof {file} tcId={} (flags={:?}) must be rejected",
                    t["tcId"],
                    t["flags"]
                );
                invalid_dsa_checked += 1;
            }
        }
    }
    assert!(invalid_dsa_checked > 0);
}

#[test]
fn f13_t2_malformed_wire_and_fsm_guard_suite() {
    assert!(fail_closed_on_malformed());
    assert_eq!(reject_truncated(0, 1), Err(CryptoError::Truncated));
    assert_eq!(
        reject_truncated(INITIATOR_SHARE_WIRE_LEN - 1, INITIATOR_SHARE_WIRE_LEN),
        Err(CryptoError::Truncated)
    );
    assert_eq!(reject_truncated(INITIATOR_SHARE_WIRE_LEN, INITIATOR_SHARE_WIRE_LEN), Ok(()));

    assert_eq!(
        reject_noncanonical_share(RESPONDER_SHARE_WIRE_LEN - 1, RESPONDER_SHARE_WIRE_LEN),
        Err(CryptoError::Malformed)
    );
    assert_eq!(
        reject_noncanonical_share(RESPONDER_SHARE_WIRE_LEN + 1, RESPONDER_SHARE_WIRE_LEN),
        Err(CryptoError::Malformed)
    );
    assert_eq!(
        reject_noncanonical_share(RESPONDER_SHARE_WIRE_LEN, RESPONDER_SHARE_WIRE_LEN),
        Ok(())
    );

    assert_eq!(reject_unknown_critical(0), Ok(()));
    assert_eq!(reject_unknown_critical(1), Err(CryptoError::CriticalExtension));
    assert_eq!(reject_unknown_critical(u16::MAX), Err(CryptoError::CriticalExtension));

    let mut proof = DualProof {
        mldsa_sig: [0u8; ML_DSA_65_SIG_LEN],
        ed25519_sig: [0u8; ED25519_SIG_LEN],
    };
    assert_eq!(reject_stripped_dual(&proof), Err(CryptoError::Unauthorized));
    proof.mldsa_sig[0] = 0x42;
    assert_eq!(reject_stripped_dual(&proof), Err(CryptoError::Unauthorized));
    proof.mldsa_sig[0] = 0x00;
    proof.ed25519_sig[0] = 0x42;
    assert_eq!(reject_stripped_dual(&proof), Err(CryptoError::Unauthorized));
    proof.mldsa_sig[0] = 0x42;
    assert_eq!(reject_stripped_dual(&proof), Ok(()));

    assert_eq!(reject_all_zero_dh(&[0u8; 32]), Err(CryptoError::CryptoFailure));
    assert_eq!(reject_malformed_kem_ct(ML_KEM_768_CT_LEN - 1), Err(CryptoError::Truncated));
    assert_eq!(reject_malformed_kem_ct(ML_KEM_768_CT_LEN + 1), Err(CryptoError::Malformed));
    assert_eq!(reject_malformed_kem_ct(ML_KEM_768_CT_LEN), Ok(()));

    assert!(FORBIDDEN_ZERO_RTT);
    assert!(!application_data_allowed(HandshakeState::Idle));
    assert!(!application_data_allowed(HandshakeState::Finished));
    assert!(application_data_allowed(HandshakeState::Traffic));
    assert_eq!(
        reject_reordered_flight(HandshakeState::Idle, HandshakeState::Traffic),
        Err(CryptoError::Downgrade)
    );
    assert_eq!(
        reject_reordered_flight(HandshakeState::Proofs, HandshakeState::Reachability),
        Err(CryptoError::Unauthorized)
    );
    assert_eq!(
        reject_reordered_flight(HandshakeState::Idle, HandshakeState::Idle),
        Err(CryptoError::Malformed)
    );
    assert_eq!(
        transition(HandshakeState::SharesExchanged, HandshakeState::Proofs),
        Err(CryptoError::Malformed)
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn f13_t2_missing_external_vector_dir_fails_closed() {
    // Must fail closed on missing ACVP / Wycheproof suites without mutating process env vars.
    let acvp_missing = std::panic::catch_unwind(|| {
        load_acvp_pair("NONEXISTENT-ACVP-SUITE-DOES-NOT-EXIST");
    });
    assert!(
        acvp_missing.is_err(),
        "Missing ACVP vector folder must panic fail-closed"
    );

    let wp_missing = std::panic::catch_unwind(|| {
        load_wycheproof("nonexistent_wycheproof_suite_does_not_exist.json");
    });
    assert!(
        wp_missing.is_err(),
        "Missing Wycheproof vector file must panic fail-closed"
    );
}

#[test]
fn f13_t2_corrupted_cry02_12_transcript_finished_and_swapped_shares_rejected() {
    let mut t1 = Transcript::new();
    t1.append(b"ab", b"cd").unwrap();
    let mut t2 = Transcript::new();
    t2.append(b"a", b"bcd").unwrap();
    assert_ne!(t1.digest(), t2.digest());

    let overflow = vec![0u8; MAX_TRANSCRIPT];
    assert_eq!(t1.append(b"too-big", &overflow), Err(CryptoError::Capacity));

    let secret = [0x42u8; AEAD_KEY_LEN];
    let digest = t1.digest();
    let mut tag = finished_mac(&secret, &digest, true).unwrap();
    assert_eq!(
        verify_finished(&secret, &digest, false, &tag),
        Err(CryptoError::CryptoFailure)
    );
    tag.0[0] ^= 0x01;
    assert_eq!(
        verify_finished(&secret, &digest, true, &tag),
        Err(CryptoError::CryptoFailure)
    );
    assert_eq!(
        finished_mac(&[0u8; AEAD_KEY_LEN], &digest, true),
        Err(CryptoError::CryptoFailure)
    );
    assert_eq!(
        finished_mac(&secret, &StrongDigest::ZERO, true),
        Err(CryptoError::CryptoFailure)
    );

    // Swapping initiator share and responder share wire encodings must fail closed.
    let init_wire = det_bytes(0xC2_10, INITIATOR_SHARE_WIRE_LEN);
    let resp_wire = det_bytes(0xC2_11, RESPONDER_SHARE_WIRE_LEN);
    assert_eq!(decode_responder_share(&init_wire), Err(CryptoError::Malformed));
    assert!(matches!(
        decode_initiator_share(&resp_wire),
        Err(CryptoError::Truncated)
    ));

    // Reversing (kem_ss, x25519_ss) produces different hybrid secret.
    let a = [0x11u8; 32];
    let b = [0x22u8; 32];
    let mut forward = [0u8; 32];
    let mut reversed = [0u8; 32];
    hybrid_shared_secret(&a, &b, qlink_domain(), &mut forward).unwrap();
    hybrid_shared_secret(&b, &a, qlink_domain(), &mut reversed).unwrap();
    assert_ne!(forward, reversed);
}

// ============================================================================
// F14: Side-Channel & Tier-1 Zero-Heap NQuin
// ============================================================================

#[test]
fn f14_t1_nquin_layout_and_topological_sidecar_handles() {
    assert_eq!(std::mem::size_of::<NQuin>(), 48);
    assert_eq!(std::mem::align_of::<NQuin>(), 16);

    let (sk, pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(0xF14_10), b"nquin");
    let mut proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(&sk, b"msg", b"ctx", &mut proof).unwrap();
    let pref = QecpProofRef::from_verified_proof87(99, &pk, &proof, 1_765_000_123);
    let q_proof = pref.to_nquin(0x42_0001);
    assert!(q_proof.verify_ecc_parity());
    assert_ne!(q_proof.object & (1u64 << 63), 0);
    assert_eq!(q_proof.subject & (1u64 << 63), 0);

    let (_x_sk, x_pk) = XWingSecretKey::from_seed(&det_seed(0xF14_11)).unwrap();
    let eseed12: [u8; 64] = det_bytes(0xF14_12, 64).try_into().unwrap();
    let (x_ct, x_ss) = x_pk.encapsulate_deterministic(&eseed12).unwrap();
    let kref = QecpKemRef::from_xwing_exchange(100, &x_pk, &x_ct, &x_ss, 1_765_000_124);
    let q_kem = kref.to_nquin(0x42_0002);
    assert!(q_kem.verify_ecc_parity());
    assert_ne!(q_kem.object & (1u64 << 63), 0);

    let sd = SdNQuin::new(101, det_seed(0xF14_13), 0b1010_0101, 1_765_000_125);
    let q_sd = sd.to_nquin(0x42_0003);
    assert!(q_sd.verify_ecc_parity());
    assert_ne!(q_sd.object & (1u64 << 63), 0);
}

#[test]
fn f14_t1_zeroize_clears_secret_material_across_pqc_containers() {
    assert_zeroize_on_drop::<MlKem512Secret>();
    assert_zeroize_on_drop::<MlKem768Secret>();
    assert_zeroize_on_drop::<MlKem1024Secret>();
    assert_zeroize_on_drop::<MlKemSecretKey>();
    assert_zeroize_on_drop::<MlKemSharedSecret>();
    assert_zeroize_on_drop::<MlDsaSecretKey>();
    assert_zeroize_on_drop::<SlhDsaSecretKey>();
    assert_zeroize_on_drop::<XWingSecretKey>();
    assert_zeroize_on_drop::<X25519Secret>();
    assert_zeroize_on_drop::<QecpSecretKey87>();
    assert_zeroize_on_drop::<ThresholdShare>();
    assert_zeroize::<NQuin>();

    #[cfg(feature = "pq-kem")]
    {
        assert_zeroize_on_drop::<KemSecretKey>();
        assert_zeroize_on_drop::<KemSharedSecret>();
        let (pk, mut sk) = generate_kyber768_keypair().unwrap();
        let (mut ss, _ct) = shim_encapsulate(&pk).unwrap();
        assert!(sk.as_bytes().iter().any(|&b| b != 0));
        sk.zeroize();
        ss.zeroize();
        assert!(sk.as_bytes().iter().all(|&b| b == 0));
        assert_eq!(ss.0, [0u8; 32]);
    }

    let (mut mlkem_sk, _mlkem_pk) =
        kem::keygen_from_seed(MlKemVariant::MlKem1024, &det_seed(0xF14_20), &det_seed(0xF14_21))
            .unwrap();
    mlkem_sk.zeroize();

    let (mut mldsa_sk, _) = mldsa::keygen_from_seed(MlDsaVariant::MlDsa87, &det_seed(0xF14_22));
    mldsa_sk.zeroize();

    let (mut x_sk, _) = XWingSecretKey::from_seed(&det_seed(0xF14_23)).unwrap();
    x_sk.zeroize();

    let mut q = make_test_quin(1, 2, 3, 4, 5);
    q.zeroize();
    assert_eq!(q, NQuin::default());
}

#[test]
fn f14_t1_redacted_debug_never_leaks_secret_bytes() {
    let (ml512, _) =
        kem::keygen_from_seed(MlKemVariant::MlKem512, &det_seed(0xF14_30), &det_seed(0xF14_31))
            .unwrap();
    let ml512_raw = ml512.as_bytes().to_vec();
    assert_redacted_debug(&format!("{ml512:?}"), &ml512_raw);

    let (ml1024, pk1024) =
        kem::keygen_from_seed(MlKemVariant::MlKem1024, &det_seed(0xF14_32), &det_seed(0xF14_33))
            .unwrap();
    let ml1024_raw = ml1024.as_bytes().to_vec();
    assert_redacted_debug(&format!("{ml1024:?}"), &ml1024_raw);

    let (ss, _) = kem::encapsulate_deterministic(
        MlKemVariant::MlKem1024,
        &pk1024,
        &det_seed(0xF14_34),
    )
    .unwrap();
    assert_redacted_debug(&format!("{ss:?}"), ss.as_bytes());

    let (dsa_sk, _) = mldsa::keygen_from_seed(MlDsaVariant::MlDsa65, &det_seed(0xF14_35));
    let dsa_raw = dsa_sk.as_bytes().to_vec();
    assert_redacted_debug(&format!("{dsa_sk:?}"), &dsa_raw);

    let (slh_sk, _) = slh_dsa::keygen_from_seeds(
        SlhDsaVariant::Sha2_128s,
        &det_bytes(0xF14_36, 16),
        &det_bytes(0xF14_37, 16),
        &det_bytes(0xF14_38, 16),
    )
    .unwrap();
    let slh_raw = slh_sk.as_bytes().to_vec();
    assert_redacted_debug(&format!("{slh_sk:?}"), &slh_raw);

    let x_seed = det_seed(0xF14_39);
    let (x_sk, x_pk) = XWingSecretKey::from_seed(&x_seed).unwrap();
    assert_redacted_debug(&format!("{x_sk:?}"), &x_seed);
    let eseed3a: [u8; 64] = det_bytes(0xF14_3A, 64).try_into().unwrap();
    let (_x_ct, x_ss) = x_pk.encapsulate_deterministic(&eseed3a).unwrap();
    assert_redacted_debug(&format!("{x_ss:?}"), x_ss.as_bytes());

    let (c_sk, c_pk) = Cnsa2HybridKem::keygen_from_seed(&det_seed(0xF14_3B)).unwrap();
    assert_redacted_debug(&format!("{c_sk:?}"), &det_seed(0xF14_3B));
    let eseed3c: [u8; 64] = det_bytes(0xF14_3C, 64).try_into().unwrap();
    let (_c_ct, c_ss) = Cnsa2HybridKem::encapsulate_deterministic(&c_pk, &eseed3c).unwrap();
    assert_redacted_debug(&format!("{c_ss:?}"), c_ss.as_bytes());

    let hpke_pk = HpkeKem::XWing.public_from_bytes(x_pk.as_bytes()).unwrap();
    let (_enc, hpke_ctx) = hpke_pq::setup_sender(
        HpkeKem::XWing,
        HpkeKdf::HkdfSha384,
        HpkeAead::ChaCha20Poly1305,
        &hpke_pk,
        b"hpke-redacted",
    )
    .unwrap();
    assert_redacted_debug(&format!("{hpke_ctx:?}"), x_ss.as_bytes());

    let (_gpk, shares) = qualia_core_db::crypto::network::threshold_pq::ThresholdDealer::deal_from_seed(
        &qualia_core_db::crypto::network::threshold_pq::ThresholdCustodyPolicy::new(2, 3, 1).unwrap(),
        &det_seed(0xF14_3D),
    )
    .unwrap();
    let share = &shares[0];
    assert_redacted_debug(&format!("{share:?}"), &det_seed(0xF14_3D));

    #[cfg(feature = "pq-kem")]
    {
        let (pk, sk) = generate_kyber768_keypair().unwrap();
        let (ss_shim, _) = shim_encapsulate(&pk).unwrap();
        assert_redacted_debug(&format!("{sk:?}"), sk.as_bytes());
        assert_redacted_debug(&format!("{ss_shim:?}"), &ss_shim.0);
    }
}

#[test]
fn f14_t1_constant_time_is_all_zero_and_secret_equality_consistency() {
    assert!(is_all_zero_ct(&[0u8; 32]));
    assert!(is_all_zero_ct(&[0u8; 64]));

    let mut near_zero_end = [0u8; 32];
    near_zero_end[31] = 1;
    assert!(!is_all_zero_ct(&near_zero_end));

    let mut near_zero_start = [0u8; 32];
    near_zero_start[0] = 1;
    assert!(!is_all_zero_ct(&near_zero_start));

    let (_, pk) =
        kem::keygen_from_seed(MlKemVariant::MlKem768, &det_seed(0xF14_40), &det_seed(0xF14_41))
            .unwrap();
    let (ss_a, _) =
        kem::encapsulate_deterministic(MlKemVariant::MlKem768, &pk, &det_seed(0xF14_42)).unwrap();
    let (ss_b, _) =
        kem::encapsulate_deterministic(MlKemVariant::MlKem768, &pk, &det_seed(0xF14_42)).unwrap();
    let (ss_c, _) =
        kem::encapsulate_deterministic(MlKemVariant::MlKem768, &pk, &det_seed(0xF14_43)).unwrap();
    assert_eq!(ss_a, ss_b);
    assert_ne!(ss_a, ss_c);

    let key = det_seed(0xF14_44);
    let mut tag = [0u8; 48];
    hmac_sha384(&key, b"ct-mac-data", &mut tag).unwrap();
    hmac_sha384_verify(&key, b"ct-mac-data", &tag).unwrap();
    for idx in [0usize, 23, 47] {
        let mut bad = tag;
        bad[idx] ^= 0x01;
        assert_eq!(
            hmac_sha384_verify(&key, b"ct-mac-data", &bad),
            Err(CryptoError::CryptoFailure)
        );
    }
}

#[test]
fn f14_t1_tier1_zero_heap_hot_paths_and_proof_gated_culling() {
    prepare_tier1_zero_heap_fixtures();
    exercise_tier1_zero_heap_hot_paths();
    exercise_zk_proof_gated_culling_end_to_end();
}

#[test]
fn f14_t2_nquin_single_bit_parity_corruption_across_all_fields() {
    let base = make_test_quin(0x1111_2222, 0x3333_4444, 0x5555_6666, 0x0100_0000_0000_0007, 0x88);
    assert!(base.verify_ecc_parity());

    for bit in [0u32, 31, 63] {
        let mask = 1u64 << bit;
        for field in 0..6 {
            let mut corrupted = base;
            match field {
                0 => corrupted.subject ^= mask,
                1 => corrupted.predicate ^= mask,
                2 => corrupted.object ^= mask,
                3 => corrupted.context ^= mask,
                4 => corrupted.metadata ^= mask,
                _ => corrupted.parity ^= mask,
            }
            assert!(
                !corrupted.verify_ecc_parity(),
                "Single-bit flip at field={field} bit={bit} must fail verify_ecc_parity"
            );
        }
    }
}

#[test]
fn f14_t2_sidecar_handles_reject_noncanonical_zeroed_truncated() {
    let valid_wire = vec![0u8; QECP_PROOF87_WIRE_LEN];
    assert_eq!(
        QecpProof87::decode_slice(&valid_wire[..QECP_PROOF87_WIRE_LEN - 1]),
        Err(CryptoError::Malformed)
    );
    let mut oversize = vec![0u8; QECP_PROOF87_WIRE_LEN + 1];
    oversize[..5].copy_from_slice(b"QECP\x01");
    oversize[5] = QECP_SUITE_MLDSA87_ED25519;
    assert_eq!(QecpProof87::decode_slice(&oversize), Err(CryptoError::Malformed));

    let mut wrong_suite = vec![0u8; QECP_PROOF87_WIRE_LEN];
    wrong_suite[..5].copy_from_slice(b"QECP\x01");
    wrong_suite[5] = QECP_SUITE_MLDSA65_ED25519;
    assert_eq!(QecpProof87::decode_slice(&wrong_suite), Err(CryptoError::Unsupported));

    let (_sk, pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(0xF14_50), b"neg");
    let mut bundle = [0u8; QECP_BUNDLE87_WIRE_LEN];
    encode_signed_bundle87(&pk, &QecpProof87::zeroed(), &mut bundle);
    assert_eq!(
        verify_signed_bundle87(&bundle[..QECP_BUNDLE87_WIRE_LEN - 1], b"m", b"c", None),
        Err(CryptoError::Malformed)
    );
    assert_eq!(
        verify_signed_bundle87(&bundle, b"m", b"c", None),
        Err(CryptoError::Unauthorized)
    );

    assert!(QecpKemRef::from_wire_bytes(&[]).is_err());
    assert!(QecpKemRef::from_wire_bytes(&[0u8; 48]).is_err());
    assert!(SdNQuin::from_bytes(&[]).is_err());
    assert!(SdNQuin::from_bytes(&[0u8; 48]).is_err());
}

#[test]
fn f14_t2_is_all_zero_single_nonzero_byte_and_empty_boundaries() {
    assert!(is_all_zero_ct(&[]));
    assert_eq!(reject_truncated(0, 0), Ok(()));
    assert_eq!(reject_truncated(0, 1), Err(CryptoError::Truncated));

    for len in [1usize, 16, 32, 64] {
        let zeros = vec![0u8; len];
        assert!(is_all_zero_ct(&zeros));
        for idx in [0usize, len / 2, len - 1] {
            let mut buf = zeros.clone();
            buf[idx] = 0x01;
            assert!(
                !is_all_zero_ct(&buf),
                "Single nonzero byte at idx={idx} len={len} must not read all-zero"
            );
        }
    }

    let mut dh_edge = [0u8; 32];
    dh_edge[31] = 1;
    assert_eq!(reject_all_zero_dh(&dh_edge), Ok(()));
    assert_eq!(reject_all_zero_dh(&[0u8; 32]), Err(CryptoError::CryptoFailure));
}

#[test]
fn f14_t2_zeroize_leaves_zero_residue_and_blocks_recovery() {
    let (mut sk, pk) =
        kem::keygen_from_seed(MlKemVariant::MlKem768, &det_seed(0xF14_60), &det_seed(0xF14_61))
            .unwrap();
    let orig_sk_bytes = sk.as_bytes().to_vec();
    let (ss_orig, ct) =
        kem::encapsulate_deterministic(MlKemVariant::MlKem768, &pk, &det_seed(0xF14_62)).unwrap();
    assert_eq!(sk.decapsulate(&ct).unwrap(), ss_orig);

    sk.zeroize();
    assert!(sk.as_bytes().iter().all(|&b| b == 0));
    assert_redacted_debug(&format!("{sk:?}"), &orig_sk_bytes);
    if let Ok(ss_after) = sk.decapsulate(&ct) {
        assert_ne!(
            ss_after, ss_orig,
            "Zeroized ML-KEM secret key must never recover original shared secret"
        );
    }

    #[cfg(feature = "pq-kem")]
    {
        let (shim_pk, mut shim_sk) = generate_kyber768_keypair().unwrap();
        let orig_shim = shim_sk.as_bytes().to_vec();
        let (mut shim_ss, _shim_ct) = shim_encapsulate(&shim_pk).unwrap();
        shim_sk.zeroize();
        shim_ss.zeroize();
        assert!(shim_sk.as_bytes().iter().all(|&b| b == 0));
        assert_eq!(shim_ss.0, [0u8; 32]);
        assert_redacted_debug(&format!("{shim_sk:?}"), &orig_shim);
    }
}

#[test]
fn f14_t2_cull_quins_with_zk_proof_small_buffer_and_tampered_proof_fail_closed() {
    let fx = tier1_fixtures();
    let sentinel = make_test_quin(0xDEAD, 0xBEEF, 0xCAFE, 0, 0);

    // 1. Tampered zk_pq proof leaves caller output buffer completely untouched.
    let mut bad_pq_proof = fx.zk_pq_proof.clone();
    bad_pq_proof[0] ^= 0xFF;
    let mut guarded = [sentinel; 6];
    assert!(fx
        .zk_pq_backend
        .cull_quins_with_proof_zero_heap(
            &bad_pq_proof,
            &fx.zk_pq_root,
            1_500,
            1,
            &fx.input_quins,
            &mut guarded,
        )
        .is_err());
    assert!(guarded.iter().all(|q| *q == sentinel));

    // 2. Undersized output buffer fails closed / stays strictly bounded without panic.
    let mut empty = [];
    let res_empty = fx.zk_pq_backend.cull_quins_with_proof_zero_heap(
        &fx.zk_pq_proof,
        &fx.zk_pq_root,
        1_500,
        1,
        &fx.input_quins,
        &mut empty,
    );
    if let Ok(written) = res_empty {
        assert_eq!(written, 0);
    }

    #[cfg(feature = "zk-culling")]
    {
        use ark_bls12_381::Fr;
        let crs = DeonticCrs::generate().unwrap();
        let verifier = crs.verifier();
        let did = Fr::from(0xA11CE_u64);
        let role = Fr::from(0xB01E_u64);
        let action = Fr::from(0xAC71_u64);
        let leaf = compute_policy_leaf(did, role, action, 1, 1_000, 2_000);
        let tree = PolicyMerkleTree::new(&[leaf]);
        let mp = tree.proof(0).unwrap();
        let witness = DeonticAccessWitness::from_merkle_proof(
            did, role, action, 1, 1_000, 2_000, &mp,
        );
        let root = tree.root();
        let proof = prove_access(&crs.pk, &witness, root, 1_500, 1).unwrap();

        let unloaded = ZkAccessVerifier::new();
        let mut out_unloaded = [sentinel; 6];
        assert_eq!(
            cull_quins_with_zk_proof(
                &unloaded,
                &proof,
                root,
                1_500,
                SENSITIVITY_RESTRICTED,
                &fx.input_quins,
                &mut out_unloaded,
            ),
            Err(ZkCullingError::VerifyingKeyNotLoaded)
        );
        assert!(out_unloaded.iter().all(|q| *q == sentinel));

        // Requesting higher clearance than proof authorizes fails closed without writing output.
        let mut out_denied = [sentinel; 6];
        assert_eq!(
            cull_quins_with_zk_proof(
                &verifier,
                &proof,
                root,
                1_500,
                SENSITIVITY_CLASSIFIED,
                &fx.input_quins,
                &mut out_denied,
            ),
            Err(ZkCullingError::AccessDenied)
        );
        assert!(out_denied.iter().all(|q| *q == sentinel));

        // Undersized output buffer (len=2 < matching=4) must never panic or corrupt parity.
        let mut small = [sentinel; 2];
        let written = cull_quins_with_zk_proof(
            &verifier,
            &proof,
            root,
            1_500,
            SENSITIVITY_RESTRICTED,
            &fx.input_quins,
            &mut small,
        )
        .unwrap();
        assert!(written <= small.len());
        assert!(small[..written].iter().all(|q| q.verify_ecc_parity()));
    }
}

// ============================================================================
// F15: CNSA 2.0 Policy, Crypto-Agility & WASM Parity
// ============================================================================

#[test]
fn f15_t1_algorithm_spec_nist_levels_cnsa2_and_dual_mandate() {
    assert!(!single_algorithm_is_enough());
    assert!(!classical_only_authority_is_enough());
    assert!(!automatic_classical_retry());
    assert!(!cose_sign1_frozen());
    assert!(!AlgorithmSpec::single_algorithm_is_enough());

    assert_eq!(AlgorithmSpec::SHA384.check(SHA384_LEN), Ok(()));
    assert_eq!(AlgorithmSpec::X25519.check(X25519_LEN), Ok(()));
    assert_eq!(AlgorithmSpec::ML_KEM_768.check(ML_KEM_768_PK_LEN), Ok(()));
    assert_eq!(AlgorithmSpec::ML_KEM_1024.check(ML_KEM_1024_PK_LEN), Ok(()));
    assert_eq!(AlgorithmSpec::ML_DSA_65.check(ML_DSA_65_PK_LEN), Ok(()));
    assert_eq!(AlgorithmSpec::ML_DSA_87.check(ML_DSA_87_PK_LEN), Ok(()));

    assert_eq!(AlgorithmSpec::ML_KEM_1024.nist_level(), NistSecurityLevel::L5);
    assert_eq!(AlgorithmSpec::ML_DSA_87.nist_level(), NistSecurityLevel::L5);
    assert_eq!(AlgorithmSpec::ML_KEM_768.nist_level(), NistSecurityLevel::L3);
    assert_eq!(AlgorithmSpec::ML_DSA_65.nist_level(), NistSecurityLevel::L3);
    assert_eq!(AlgorithmSpec::ML_KEM_512.nist_level(), NistSecurityLevel::L1);

    assert!(AlgorithmSpec::ML_KEM_1024.cnsa_2_0_compliant());
    assert!(AlgorithmSpec::ML_DSA_87.cnsa_2_0_compliant());
    assert!(AlgorithmSpec::SHA384.cnsa_2_0_compliant());
    assert!(AlgorithmSpec::CNSA2_HYBRID_KEM.cnsa_2_0_compliant());
    assert!(!AlgorithmSpec::X25519.cnsa_2_0_compliant());
}

#[test]
fn f15_t1_minima_cache_and_select_profile_admits_qpr_pq_1() {
    let mut cache = MinimaCache::new();
    let entry = PeerMinima {
        peer: 101,
        realm: 7,
        min_profile: PROFILE_QPR_PQ_1,
        revoked: false,
    };
    assert_eq!(cache.insert(entry), Ok(()));
    let fetched = cache.lookup(101, 7).expect("lookup inserted minima");
    assert_eq!(fetched, entry);
    assert_eq!(
        select_profile(&fetched, Some(PROFILE_QPR_PQ_1)),
        Ok(PROFILE_QPR_PQ_1)
    );

    // Updating an existing (peer, realm) overwrites in place.
    let updated = PeerMinima {
        peer: 101,
        realm: 7,
        min_profile: PROFILE_QPR_PQ_1,
        revoked: false,
    };
    assert_eq!(cache.insert(updated), Ok(()));
    assert!(!automatic_classical_retry());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn f15_t1_pin_authority_bootstrap_request_completion_and_rotation() {
    use qualia_core_db::crypto::network::cose;
    use qualia_core_db::specialized_libs::cryptographic_library::{
        AccessPolicy, AuthenticationMethod, CryptographicLibrary, KeyOperation as LibKeyOp,
        PairedSigningRequest, SecurityLevel, SigningAccess, SigningControl, TimeRestrictions,
    };

    let mut lib = CryptographicLibrary::new();
    lib.initialize().unwrap();
    let (ml1, ed1) = lib
        .generate_managed_signing_pair("ml1", "ed1", SecurityLevel::High)
        .unwrap();
    let (ml2, ed2) = lib
        .generate_managed_signing_pair("ml2", "ed2", SecurityLevel::High)
        .unwrap();

    for id in ["ml1_private", "ed1_private"] {
        lib.install_managed_signing_policy(AccessPolicy {
            policy_id: id.into(),
            key_id: id.into(),
            allowed_operations: vec![LibKeyOp::Sign],
            required_auth: vec![AuthenticationMethod::HardwareToken],
            time_restrictions: TimeRestrictions {
                allowed_hours: vec![],
                allowed_days: vec![],
                start_date: None,
                end_date: None,
            },
            ip_restrictions: vec![],
        });
    }

    let ml1_pk: [u8; ML_DSA_65_PK_LEN] = ml1.key_data.as_slice().try_into().unwrap();
    let ed1_pk: [u8; 32] = ed1.key_data.as_slice().try_into().unwrap();
    let ml2_pk: [u8; ML_DSA_65_PK_LEN] = ml2.key_data.as_slice().try_into().unwrap();
    let ed2_pk: [u8; 32] = ed2.key_data.as_slice().try_into().unwrap();

    let (mut auth, admin): (PinAuthority, LocalBootstrap) =
        PinAuthority::new_local_bootstrap().unwrap();
    let principal = StrongDigest([0x31; 48]);
    let epoch1 = KeyEpoch {
        purpose: KeyPurpose::ControllerSign,
        epoch: 1,
        controller: 9,
    };
    let keys1 = cose::PairedPublicKeys {
        ml_dsa_65: &ml1_pk,
        ed25519: &ed1_pk,
    };
    let key_ids1 = keys1.key_ids();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 1;
    let h1: PinHandle = auth
        .install_pin(
            &admin,
            PinConfig {
                principal,
                provider_epoch: epoch1,
                keys: keys1,
                purpose: b"publication",
                audience: b"reader",
                not_before_unix: now,
                expires_unix: now + 1_000,
            },
            now,
        )
        .unwrap();

    let desc = [0x42u8; 48];
    let binding = cose::Binding {
        descriptor_digest: &desc,
        key_ids: key_ids1,
        controller_epoch: 1,
        purpose: b"publication",
        audience: b"reader",
    };
    let grant = ProviderGrant {
        epoch: epoch1,
        cell_epoch: 5,
        authority_generation: 7,
        deadline_unix: now + 900,
        revoked: false,
    };
    let ctrl = SigningControl::new(7).unwrap();
    let clock = || now;
    let cap = lib
        .begin_paired_signing(
            PairedSigningRequest {
                ml_key_id: "ml1_private",
                ed_key_id: "ed1_private",
                ml_policy_id: "ml1_private",
                ed_policy_id: "ed1_private",
                binding,
                grant,
                access: SigningAccess {
                    authenticated_methods: &[AuthenticationMethod::HardwareToken],
                    ip_address: "local",
                },
            },
            &ctrl,
            &clock,
        )
        .unwrap();

    let mut wire = [0u8; cose::MAX_ENVELOPE_BYTES];
    let mut ws = cose::Workspace::new();
    let n = cose::sign_pair(&binding, cap, &mut ws, &mut wire).unwrap();

    let receipt: AuthorityReceipt = auth
        .verify_source(
            AuthoritySource::LocalPin(h1),
            &wire[..n],
            &binding,
            now,
            &mut ws,
        )
        .unwrap();
    assert_eq!(auth.recheck(&receipt, &desc, now), Ok(()));

    let op = auth
        .begin_key_operation(
            &receipt,
            &desc,
            KeyRequest {
                grant: &grant,
                current_provider_generation: 7,
                cell_epoch: 5,
                deadline_unix: now + 800,
            },
            now,
        )
        .unwrap();
    let comp = auth
        .complete_key_operation(&op, &grant, 7, 5, now + 1)
        .unwrap();
    assert_eq!(comp.principal(), principal);
    assert_eq!(comp.descriptor_digest(), &desc);

    let epoch2 = KeyEpoch {
        purpose: KeyPurpose::ControllerSign,
        epoch: 2,
        controller: 9,
    };
    let keys2 = cose::PairedPublicKeys {
        ml_dsa_65: &ml2_pk,
        ed25519: &ed2_pk,
    };
    let h2 = auth
        .rotate_pin(
            &admin,
            h1,
            PinConfig {
                principal,
                provider_epoch: epoch2,
                keys: keys2,
                purpose: b"publication",
                audience: b"reader",
                not_before_unix: now + 2,
                expires_unix: now + 2_000,
            },
            now + 2,
        )
        .unwrap();
    assert!(h2.generation().0 > h1.generation().0);
}

#[test]
fn f15_t1_sunset_epoch_active_and_grace_evaluation() {
    let active_epoch = 1_800_000_000u64;
    assert!(AlgorithmSpec::ML_KEM_1024.is_active_at_epoch(active_epoch));
    assert!(AlgorithmSpec::ML_DSA_87.is_active_at_epoch(active_epoch));
    assert!(AlgorithmSpec::SHA384.is_active_at_epoch(active_epoch));

    // Pre-sunset algorithm remains admitted strictly before sunset_epoch.
    if let Some(sunset) = AlgorithmSpec::ML_KEM_768.sunset_epoch() {
        assert!(AlgorithmSpec::ML_KEM_768.is_active_at_epoch(sunset.saturating_sub(1)));
    }
    assert!(enforce_cnsa_2_0_policy(&[AlgorithmSpec::ML_KEM_1024, AlgorithmSpec::ML_DSA_87]).is_ok());
}

#[test]
fn f15_t1_wasm_portable_pqc_pure_logic_parity() {
    // Runs identically on Native and wasm32-unknown-unknown with zero OS/filesystem access.
    let q = make_test_quin(0x10, 0x20, 0x30, 0x40, 0x50);
    assert!(q.verify_ecc_parity());

    let mut cache = MinimaCache::new();
    let pm = PeerMinima {
        peer: 1,
        realm: 2,
        min_profile: PROFILE_QPR_PQ_1,
        revoked: false,
    };
    cache.insert(pm).unwrap();
    assert_eq!(
        select_profile(&cache.lookup(1, 2).unwrap(), Some(PROFILE_QPR_PQ_1)),
        Ok(PROFILE_QPR_PQ_1)
    );

    let (kem_sk, kem_pk) =
        kem::keygen_from_seed(MlKemVariant::MlKem1024, &det_seed(0xF15_01), &det_seed(0xF15_02))
            .unwrap();
    let (ss_enc, ct) =
        kem::encapsulate_deterministic(MlKemVariant::MlKem1024, &kem_pk, &det_seed(0xF15_03))
            .unwrap();
    assert_eq!(kem_sk.decapsulate(&ct).unwrap(), ss_enc);

    let (qecp_sk, qecp_pk) =
        QecpSecretKey87::derive_from_master_seed(&det_seed(0xF15_04), b"wasm-parity");
    let mut proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(&qecp_sk, b"wasm-msg", b"wasm-ctx", &mut proof).unwrap();
    verify_qecp87(&qecp_pk, b"wasm-msg", b"wasm-ctx", &proof).unwrap();
    let pref = QecpProofRef::from_verified_proof87(1, &qecp_pk, &proof, 1_765_000_000);
    assert!(pref.to_nquin(0x55).verify_ecc_parity());

    let mut t = Transcript::new();
    t.append(b"wasm", b"parity").unwrap();
    let mut key = [0u8; AEAD_KEY_LEN];
    hybrid_shared_secret(ss_enc.as_bytes(), &det_seed(0xF15_05), qlink_domain(), &mut key).unwrap();
    let nonce = [0x09u8; AEAD_NONCE_LEN];
    let mut buf = *b"wasm-pqc-payload";
    let mut tag = [0u8; AEAD_TAG_LEN];
    encrypt_in_place(&key, &nonce, &t.digest().0, &mut buf, &mut tag).unwrap();
    decrypt_in_place(&key, &nonce, &t.digest().0, &mut buf, &tag).unwrap();
    assert_eq!(&buf, b"wasm-pqc-payload");
}

#[test]
fn f15_t2_classical_only_policy_and_profile_rejected_fail_closed() {
    let pq = PeerMinima {
        peer: 1,
        realm: 1,
        min_profile: PROFILE_QPR_PQ_1,
        revoked: false,
    };
    assert_eq!(
        select_profile(&pq, Some(PROFILE_CLASSICAL)),
        Err(CryptoError::Downgrade)
    );
    assert_eq!(select_profile(&pq, None), Err(CryptoError::Malformed));
    assert_eq!(
        select_profile(&pq, Some(99)),
        Err(CryptoError::UnknownProfile)
    );

    let classical_min = PeerMinima {
        peer: 2,
        realm: 1,
        min_profile: PROFILE_CLASSICAL,
        revoked: false,
    };
    assert_eq!(
        select_profile(&classical_min, Some(PROFILE_CLASSICAL)),
        Err(CryptoError::Downgrade)
    );
    assert_eq!(
        select_profile(&classical_min, Some(PROFILE_QPR_PQ_1)),
        Err(CryptoError::Downgrade)
    );

    assert!(enforce_cnsa_2_0_policy(&[AlgorithmSpec::X25519]).is_err());
    assert!(enforce_cnsa_2_0_policy(&[AlgorithmSpec::ML_DSA_87]).is_err());

    let (auth, _) = PinAuthority::new_local_bootstrap().unwrap();
    let mut ws = qualia_core_db::crypto::network::cose::Workspace::new();
    let dummy_binding = qualia_core_db::crypto::network::cose::Binding {
        descriptor_digest: &[0u8; 48],
        key_ids: qualia_core_db::crypto::network::cose::KeyIds {
            ml_dsa_65: [0u8; 48],
            ed25519: [0u8; 48],
        },
        controller_epoch: 1,
        purpose: b"p",
        audience: b"a",
    };
    assert_eq!(
        auth.verify_source(
            AuthoritySource::ClassicalDid(b"did:key:z6Mk"),
            &[0u8; 32],
            &dummy_binding,
            10,
            &mut ws
        )
        .err(),
        Some(CryptoError::Unauthorized)
    );
    assert_eq!(
        auth.verify_source(
            AuthoritySource::SignedControllerChain(b"chain"),
            &[0u8; 32],
            &dummy_binding,
            10,
            &mut ws
        )
        .err(),
        Some(CryptoError::Unsupported)
    );
}

#[test]
fn f15_t2_sunset_epoch_boundary_rejects_deprecated_algorithms() {
    let sunset = AlgorithmSpec::X25519
        .sunset_epoch()
        .expect("classical X25519 must define a sunset epoch");
    assert!(AlgorithmSpec::X25519.is_active_at_epoch(sunset.saturating_sub(1)));
    assert!(!AlgorithmSpec::X25519.is_active_at_epoch(sunset));
    assert!(!AlgorithmSpec::X25519.is_active_at_epoch(sunset.saturating_add(1)));

    assert!(AlgorithmSpec::X25519.check_at_epoch(X25519_LEN, sunset).is_err());
    assert!(AlgorithmSpec::X25519
        .check_at_epoch(X25519_LEN, sunset.saturating_add(100))
        .is_err());
}

#[test]
fn f15_t2_minima_cache_capacity_boundary_8_ok_9th_fails() {
    let mut cache = MinimaCache::new();
    for i in 0..MAX_CACHED_MINIMA as u64 {
        assert_eq!(
            cache.insert(PeerMinima {
                peer: i + 1,
                realm: 10,
                min_profile: PROFILE_QPR_PQ_1,
                revoked: false,
            }),
            Ok(())
        );
    }
    assert_eq!(
        cache.insert(PeerMinima {
            peer: 99,
            realm: 10,
            min_profile: PROFILE_QPR_PQ_1,
            revoked: false,
        }),
        Err(CryptoError::Capacity)
    );
    assert_eq!(cache.lookup(99, 10), Err(CryptoError::Unauthorized));
    assert_eq!(
        cache.insert(PeerMinima {
            peer: 1,
            realm: 10,
            min_profile: PROFILE_QPR_PQ_1,
            revoked: true,
        }),
        Ok(())
    );
    assert_eq!(
        select_profile(&cache.lookup(1, 10).unwrap(), Some(PROFILE_QPR_PQ_1)),
        Err(CryptoError::Revoked)
    );
}

#[test]
fn f15_t2_pin_authority_revoked_and_stale_rotation_rejected() {
    let revoked_minima = PeerMinima {
        peer: 7,
        realm: 8,
        min_profile: PROFILE_QPR_PQ_1,
        revoked: true,
    };
    assert_eq!(
        select_profile(&revoked_minima, Some(PROFILE_QPR_PQ_1)),
        Err(CryptoError::Revoked)
    );

    let (mut auth, admin) = PinAuthority::new_local_bootstrap().unwrap();
    let (_, ml_pk_1) = mldsa::generate_keypair().unwrap();
    let ed_pk_1 = ed25519_public_from_seed(&det_seed(0xF15_80));
    let (_, ml_pk_2) = mldsa::generate_keypair().unwrap();
    let ed_pk_2 = ed25519_public_from_seed(&det_seed(0xF15_81));
    let principal = StrongDigest([0x55; 48]);

    let h1 = auth
        .install_pin(
            &admin,
            PinConfig {
                principal,
                provider_epoch: KeyEpoch {
                    purpose: KeyPurpose::ControllerSign,
                    epoch: 1,
                    controller: 11,
                },
                keys: qualia_core_db::crypto::network::cose::PairedPublicKeys {
                    ml_dsa_65: &ml_pk_1,
                    ed25519: &ed_pk_1,
                },
                purpose: b"pub",
                audience: b"aud",
                not_before_unix: 10,
                expires_unix: 1_000,
            },
            10,
        )
        .unwrap();

    let h2 = auth
        .rotate_pin(
            &admin,
            h1,
            PinConfig {
                principal,
                provider_epoch: KeyEpoch {
                    purpose: KeyPurpose::ControllerSign,
                    epoch: 2,
                    controller: 11,
                },
                keys: qualia_core_db::crypto::network::cose::PairedPublicKeys {
                    ml_dsa_65: &ml_pk_2,
                    ed25519: &ed_pk_2,
                },
                purpose: b"pub",
                audience: b"aud",
                not_before_unix: 11,
                expires_unix: 2_000,
            },
            11,
        )
        .unwrap();

    // Old handle is stale after rotation.
    assert_eq!(auth.revoke_pin(&admin, h1), Err(CryptoError::StaleGeneration));

    // Revoking current handle succeeds; repeating or reusing revoked pin fails closed.
    auth.revoke_pin(&admin, h2).unwrap();
    let mut ws = qualia_core_db::crypto::network::cose::Workspace::new();
    let binding = qualia_core_db::crypto::network::cose::Binding {
        descriptor_digest: &[0u8; 48],
        key_ids: qualia_core_db::crypto::network::cose::PairedPublicKeys {
            ml_dsa_65: &ml_pk_2,
            ed25519: &ed_pk_2,
        }
        .key_ids(),
        controller_epoch: 2,
        purpose: b"pub",
        audience: b"aud",
    };
    assert_eq!(
        auth.verify_source(AuthoritySource::LocalPin(h2), &[0u8; 32], &binding, 12, &mut ws)
            .err(),
        Some(CryptoError::Revoked)
    );
}

#[test]
fn f15_t2_algorithm_spec_off_by_one_and_below_cnsa2_floor_rejected() {
    for (spec, valid_len) in [
        (AlgorithmSpec::SHA384, SHA384_LEN),
        (AlgorithmSpec::X25519, X25519_LEN),
        (AlgorithmSpec::ML_KEM_768, ML_KEM_768_PK_LEN),
        (AlgorithmSpec::ML_KEM_1024, ML_KEM_1024_PK_LEN),
        (AlgorithmSpec::ML_DSA_65, ML_DSA_65_PK_LEN),
        (AlgorithmSpec::ML_DSA_87, ML_DSA_87_PK_LEN),
    ] {
        assert_eq!(spec.check(0), Err(QdnfError::Range));
        assert_eq!(spec.check(valid_len - 1), Err(QdnfError::Range));
        assert_eq!(spec.check(valid_len + 1), Err(QdnfError::Range));
    }

    assert!(!AlgorithmSpec::ML_KEM_512.cnsa_2_0_compliant());
    assert!(!AlgorithmSpec::ML_KEM_768.cnsa_2_0_compliant());
    assert!(!AlgorithmSpec::ML_DSA_44.cnsa_2_0_compliant());
    assert!(!AlgorithmSpec::ML_DSA_65.cnsa_2_0_compliant());
    assert!(enforce_cnsa_2_0_policy(&[AlgorithmSpec::ML_KEM_768, AlgorithmSpec::ML_DSA_65]).is_err());
}
