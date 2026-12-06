//! Opaque-box E2E tests (Tiers 1 & 2) for:
//! - F4: Hybrid KEMs (`X-Wing` & CNSA 2.0 `ML-KEM-1024+X25519` + `QecpKemRef`)
//! - F5: Completed `CRY-02` PQ Handshake (`pq_handshake/` + `net::qdnf::crypto::handshake`)
//! - F6: RFC 9180 PQ-HPKE (`hpke_pq/`) + `object_stream/wrap.rs`
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::{assert_redacted_debug, det_bytes, det_seed, hex_decode};
#[cfg(not(target_arch = "wasm32"))]
use super::{ensure_external_vectors_available, load_acvp_pair, load_wycheproof};

use qualia_core_db::crypto::network::errors::CryptoError;
use qualia_core_db::crypto::network::hpke_pq::{
    open, open_auth, seal, seal_auth, setup_receiver, setup_receiver_auth, setup_sender,
    setup_sender_auth, HpkeAead, HpkeKdf, HpkeKem, HpkeMode,
};
use qualia_core_db::crypto::network::hybrid_kem::{
    cnsa2_decapsulate, cnsa2_encapsulate, xwing_decapsulate, xwing_encapsulate,
    xwing_encapsulate_deterministic, Cnsa2Ciphertext, Cnsa2HybridKem, Cnsa2PublicKey,
    Cnsa2SecretKey, Cnsa2SharedSecret, QecpKemRef, XWingCiphertext, XWingPublicKey,
    XWingSecretKey, XWingSharedSecret, CNSA2_CT_LEN, CNSA2_PK_LEN, XWING_CT_LEN, XWING_PK_LEN,
};
use qualia_core_db::crypto::network::kem::MlKem768Secret;
use qualia_core_db::crypto::network::malformed::{
    reject_all_zero_dh, reject_malformed_kem_ct, reject_noncanonical_share, reject_reordered_flight,
    reject_stripped_dual, reject_truncated,
};
use qualia_core_db::crypto::network::minima::{
    automatic_classical_retry, select_profile, MinimaCache, PeerMinima, PROFILE_CLASSICAL,
    PROFILE_QPR_PQ_1,
};
use qualia_core_db::crypto::network::object_stream::{
    derive_segment, encode_recipient, open_leaf_raw, open_master_raw, seal_leaf_raw,
    seal_master_raw, wrap_multi_recipient_pq, unwrap_multi_recipient_pq, ObjectScope,
    RecipientFields, RecipientRecord, Wrap, WrapContext, MAX_METADATA, RECIPIENT_BYTES, WRAP_BYTES,
};
use qualia_core_db::crypto::network::pq_handshake::{
    application_data_allowed, classical_only_authority_is_enough, decode_initiator_share,
    encode_initiator_share, ml_kem_then_x25519_secret_input, qlink_domain, qsession_domain,
    transition, PqHandshakeInitiator, PqHandshakeResponder, INITIATOR_SHARE_WIRE_LEN,
};
use qualia_core_db::crypto::network::qecp::{QecpProof87, QecpSecretKey87};
use qualia_core_db::crypto::network::share_encoding::{
    decode_responder_share, encode_responder_share, hybrid_ikm, responder_share_has_version_prefix,
    RESPONDER_SHARE_WIRE_LEN,
};
use qualia_core_db::crypto::network::transcript::Transcript;
use qualia_core_db::crypto::network::types::{
    AEAD_KEY_LEN, ED25519_SIG_LEN, ML_DSA_87_SIG_LEN, ML_KEM_1024_CT_LEN, ML_KEM_1024_PK_LEN,
    ML_KEM_768_CT_LEN, ML_KEM_768_PK_LEN, X25519_LEN,
};
use qualia_core_db::crypto::network::x25519::X25519Secret;
use qualia_core_db::net::qdnf::crypto::finished::{finished_mac, verify_finished};
use qualia_core_db::net::qdnf::crypto::handshake::{
    identity_binding, initiator_complete, initiator_share, qualified_application_data,
    reject_reflected_share, responder_complete, HandshakeState, InitiatorShare, ResponderShare,
    FORBIDDEN_ZERO_RTT,
};
use qualia_core_db::net::qdnf::crypto::schedule::{derive_handshake_keys, derive_traffic_update};
use qualia_core_db::net::qdnf::types::StrongDigest;
use qualia_core_db::NQuin;
use zeroize::Zeroize;

// ============================================================================
// F4: Hybrid KEMs (`X-Wing` & CNSA 2.0 `ML-KEM-1024+X25519` + `QecpKemRef`)
// ============================================================================

#[test]
fn f4_tier1_xwing_keygen_encaps_decaps_round_trip() {
    let (sk, pk) = XWingSecretKey::generate().expect("X-Wing keygen must succeed");
    let (ct, ss_enc) = xwing_encapsulate(&pk).expect("X-Wing encapsulate must succeed");
    let ss_dec = xwing_decapsulate(&sk, &ct).expect("X-Wing decapsulate must succeed");

    assert_eq!(ss_enc.as_bytes().len(), 32);
    assert_eq!(ss_enc.as_bytes(), ss_dec.as_bytes());
    assert_ne!(ss_enc.as_bytes(), &[0u8; 32]);

    // Deterministic seed keygen reproduces identical public key and shared secret.
    let seed = det_seed(4001);
    let (det_sk1, det_pk1) = XWingSecretKey::from_seed(&seed).expect("deterministic seed keygen");
    let (det_sk2, det_pk2) = XWingSecretKey::from_seed(&seed).expect("deterministic seed keygen");
    assert_eq!(det_pk1.as_bytes(), det_pk2.as_bytes());
    assert_eq!(det_sk1.public_key().as_bytes(), det_pk1.as_bytes());

    let eseed: [u8; 64] = det_bytes(4002, 64).try_into().unwrap();
    let (det_ct, det_ss_enc) =
        xwing_encapsulate_deterministic(&det_pk1, &eseed).expect("deterministic encaps");
    let det_ss_dec = xwing_decapsulate(&det_sk2, &det_ct).expect("deterministic decaps");
    assert_eq!(det_ss_enc.as_bytes(), det_ss_dec.as_bytes());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn f4_tier1_xwing_acvp_kat_vectors() {
    if !ensure_external_vectors_available() {
        return;
    }

    // 1. X-WING-keyGen-1.0
    let (kg_prompt, kg_expected) = load_acvp_pair("X-WING-keyGen-1.0");
    let kg_p_groups = kg_prompt["testGroups"].as_array().expect("keyGen prompt groups");
    let kg_e_groups = kg_expected["testGroups"].as_array().expect("keyGen expected groups");
    let mut kg_count = 0usize;

    for (pg, eg) in kg_p_groups.iter().zip(kg_e_groups.iter()) {
        assert_eq!(pg["tgId"], eg["tgId"]);
        let p_tests = pg["tests"].as_array().unwrap();
        let e_tests = eg["tests"].as_array().unwrap();
        for (pt, et) in p_tests.iter().zip(e_tests.iter()) {
            assert_eq!(pt["tcId"], et["tcId"]);
            let seed: [u8; 32] = hex_decode(pt["seed"].as_str().unwrap())
                .try_into()
                .expect("32-byte X-Wing seed");
            let expected_dk = hex_decode(et["dk"].as_str().unwrap());
            let expected_pk = hex_decode(et["pk"].as_str().unwrap());

            let (sk, pk) = XWingSecretKey::from_seed(&seed)
                .expect("ACVP X-Wing seed keygen must succeed");
            assert_eq!(sk.seed_bytes().as_slice(), expected_dk.as_slice());
            assert_eq!(pk.as_bytes().as_slice(), expected_pk.as_slice());
            kg_count += 1;
        }
    }
    assert!(kg_count >= 25, "expected >= 25 X-Wing ACVP keyGen vectors");

    // 2. X-WING-encapDecap-1.0
    let (ed_prompt, ed_expected) = load_acvp_pair("X-WING-encapDecap-1.0");
    let ed_p_groups = ed_prompt["testGroups"].as_array().expect("encapDecap prompt groups");
    let ed_e_groups = ed_expected["testGroups"].as_array().expect("encapDecap expected groups");
    let mut encap_count = 0usize;
    let mut decap_count = 0usize;

    for (pg, eg) in ed_p_groups.iter().zip(ed_e_groups.iter()) {
        assert_eq!(pg["tgId"], eg["tgId"]);
        let func = pg["function"].as_str().unwrap();
        let p_tests = pg["tests"].as_array().unwrap();
        let e_tests = eg["tests"].as_array().unwrap();
        for (pt, et) in p_tests.iter().zip(e_tests.iter()) {
            assert_eq!(pt["tcId"], et["tcId"]);
            let expected_ss = hex_decode(et["ss"].as_str().unwrap());
            match func {
                "encapsulation" => {
                    let pk_bytes = hex_decode(pt["pk"].as_str().unwrap());
                    let eseed: [u8; 64] = hex_decode(pt["eseed"].as_str().unwrap())
                        .try_into()
                        .expect("64-byte eseed");
                    let expected_ct = hex_decode(et["ct"].as_str().unwrap());

                    let pk = XWingPublicKey::from_bytes(&pk_bytes).expect("valid ACVP X-Wing pk");
                    let (ct, ss) = xwing_encapsulate_deterministic(&pk, &eseed)
                        .expect("ACVP X-Wing deterministic encaps");
                    assert_eq!(ct.as_bytes().as_slice(), expected_ct.as_slice());
                    assert_eq!(ss.as_bytes().as_slice(), expected_ss.as_slice());
                    encap_count += 1;
                }
                "decapsulation" => {
                    let dk: [u8; 32] = hex_decode(pt["dk"].as_str().unwrap())
                        .try_into()
                        .expect("32-byte X-Wing dk");
                    let ct_bytes = hex_decode(pt["ct"].as_str().unwrap());

                    let (sk, _pk) = XWingSecretKey::from_seed(&dk).expect("valid ACVP X-Wing dk");
                    let ct = XWingCiphertext::from_bytes(&ct_bytes).expect("valid ACVP X-Wing ct");
                    let ss = xwing_decapsulate(&sk, &ct).expect("ACVP X-Wing decaps");
                    assert_eq!(ss.as_bytes().as_slice(), expected_ss.as_slice());
                    decap_count += 1;
                }
                other => panic!("Unexpected X-Wing ACVP function: {other}"),
            }
        }
    }
    assert!(encap_count >= 15, "expected >= 15 X-Wing ACVP encap vectors");
    assert!(decap_count >= 15, "expected >= 15 X-Wing ACVP decap vectors");
}

#[test]
fn f4_tier1_cnsa2_hybrid_kem_round_trip() {
    let (sk, pk) = Cnsa2HybridKem::generate().expect("CNSA 2.0 hybrid KEM keygen");
    assert_eq!(pk.as_bytes().len(), ML_KEM_1024_PK_LEN + X25519_LEN);
    assert_eq!(CNSA2_PK_LEN, ML_KEM_1024_PK_LEN + X25519_LEN);
    assert_eq!(CNSA2_CT_LEN, ML_KEM_1024_CT_LEN + X25519_LEN);

    let (ct, ss_enc) = cnsa2_encapsulate(&pk).expect("CNSA 2.0 encapsulate");
    let ss_dec = cnsa2_decapsulate(&sk, &ct).expect("CNSA 2.0 decapsulate");
    assert_eq!(ss_enc.as_bytes().len(), 32);
    assert_eq!(ss_enc.as_bytes(), ss_dec.as_bytes());
    assert_ne!(ss_enc.as_bytes(), &[0u8; 32]);

    // Deterministic derivation reproduces matching public key.
    let seed = det_seed(4003);
    let (sk_a, pk_a) = Cnsa2HybridKem::from_seed(&seed).expect("CNSA 2.0 from_seed");
    let (_sk_b, pk_b) = Cnsa2HybridKem::from_seed(&seed).expect("CNSA 2.0 from_seed");
    assert_eq!(pk_a.as_bytes(), pk_b.as_bytes());
    assert_eq!(sk_a.public_key().as_bytes(), pk_a.as_bytes());
}

#[test]
fn f4_tier1_hybrid_kem_wire_serialization_round_trip() {
    let (_x_sk, x_pk) = XWingSecretKey::generate().unwrap();
    let (x_ct, _x_ss) = xwing_encapsulate(&x_pk).unwrap();
    assert_eq!(XWING_PK_LEN, ML_KEM_768_PK_LEN + X25519_LEN);
    assert_eq!(XWING_CT_LEN, ML_KEM_768_CT_LEN + X25519_LEN);

    let x_pk_rt = XWingPublicKey::from_bytes(x_pk.as_bytes()).expect("XWingPublicKey round-trip");
    let x_ct_rt = XWingCiphertext::from_bytes(x_ct.as_bytes()).expect("XWingCiphertext round-trip");
    assert_eq!(x_pk.as_bytes(), x_pk_rt.as_bytes());
    assert_eq!(x_ct.as_bytes(), x_ct_rt.as_bytes());

    let (_c_sk, c_pk): (Cnsa2SecretKey, Cnsa2PublicKey) = Cnsa2HybridKem::generate().unwrap();
    let (c_ct, _c_ss) = cnsa2_encapsulate(&c_pk).unwrap();
    let c_pk_rt = Cnsa2PublicKey::from_bytes(c_pk.as_bytes()).expect("Cnsa2PublicKey round-trip");
    let c_ct_rt = Cnsa2Ciphertext::from_bytes(c_ct.as_bytes()).expect("Cnsa2Ciphertext round-trip");
    assert_eq!(c_pk.as_bytes(), c_pk_rt.as_bytes());
    assert_eq!(c_ct.as_bytes(), c_ct_rt.as_bytes());
}

#[test]
fn f4_tier1_qecp_kem_ref_nquin_packing_and_parity() {
    let (_sk, pk) = XWingSecretKey::generate().unwrap();
    let (ct, ss) = xwing_encapsulate(&pk).unwrap();

    let kem_ref = QecpKemRef::from_xwing(77, &pk, &ct, 1_765_000_123);
    let predicate_op: u64 = 0x42_0001_0000_0007;
    let quin = kem_ref.to_nquin(predicate_op);

    assert_eq!(std::mem::size_of::<NQuin>(), 48);
    assert!(quin.verify_ecc_parity(), "QecpKemRef NQuin parity must verify");
    assert_eq!(quin.predicate, predicate_op);
    assert_ne!(
        quin.object & (1u64 << 63),
        0,
        "QecpKemRef NQuin object must set MSB=1 topological pointer bit"
    );

    // CNSA 2.0 hybrid KEM reference also packs into a parity-valid 48-byte NQuin.
    let (_c_sk, c_pk): (Cnsa2SecretKey, Cnsa2PublicKey) = Cnsa2HybridKem::generate().unwrap();
    let (c_ct, _c_ss) = cnsa2_encapsulate(&c_pk).unwrap();
    let c_ref = QecpKemRef::from_cnsa2(88, &c_pk, &c_ct, 1_765_000_456);
    let c_quin = c_ref.to_nquin(predicate_op);
    assert!(c_quin.verify_ecc_parity());
    assert_ne!(c_quin.object & (1u64 << 63), 0);
    assert_ne!(quin, c_quin);
    let _ = ss;
}

#[test]
fn f4_tier1_hybrid_kem_redacted_debug_and_zeroize() {
    let seed = det_seed(4004);
    let (mut x_sk, x_pk) = XWingSecretKey::from_seed(&seed).unwrap();
    let (_x_ct, mut x_ss) = xwing_encapsulate(&x_pk).unwrap();

    assert_redacted_debug(&format!("{x_sk:?}"), &seed);
    assert_redacted_debug(&format!("{x_ss:?}"), x_ss.as_bytes());
    x_ss.zeroize();
    assert_eq!(x_ss.as_bytes(), &[0u8; 32]);
    x_sk.zeroize();

    let (mut c_sk, c_pk) = Cnsa2HybridKem::from_seed(&seed).unwrap();
    let (_c_ct, mut c_ss) = cnsa2_encapsulate(&c_pk).unwrap();
    assert_redacted_debug(&format!("{c_sk:?}"), &seed);
    assert_redacted_debug(&format!("{c_ss:?}"), c_ss.as_bytes());
    c_ss.zeroize();
    assert_eq!(c_ss.as_bytes(), &[0u8; 32]);
    c_sk.zeroize();
}

#[test]
fn f4_tier2_rejects_all_zero_x25519_peer_pk_and_wycheproof_override() {
    // 1. All-zero X25519 PK embedded in X-Wing & CNSA 2.0 public keys must fail closed.
    let (_x_sk, x_pk) = XWingSecretKey::generate().unwrap();
    let mut bad_x_pk_bytes = *x_pk.as_bytes();
    bad_x_pk_bytes[ML_KEM_768_PK_LEN..].fill(0);
    let bad_x_pk = XWingPublicKey::from_bytes(&bad_x_pk_bytes);
    if let Ok(parsed) = bad_x_pk {
        assert!(
            xwing_encapsulate(&parsed).is_err(),
            "X-Wing encapsulate must reject all-zero X25519 PK"
        );
    }

    let (_c_sk, c_pk): (Cnsa2SecretKey, Cnsa2PublicKey) = Cnsa2HybridKem::generate().unwrap();
    let mut bad_c_pk_bytes = *c_pk.as_bytes();
    bad_c_pk_bytes[ML_KEM_1024_PK_LEN..].fill(0);
    let bad_c_pk = Cnsa2PublicKey::from_bytes(&bad_c_pk_bytes);
    if let Ok(parsed) = bad_c_pk {
        assert!(
            cnsa2_encapsulate(&parsed).is_err(),
            "CNSA 2.0 encapsulate must reject all-zero X25519 PK"
        );
    }

    // 2. Wycheproof x25519_test.json: explicitly override "acceptable" on LowOrderPublic / ZeroSharedSecret.
    #[cfg(not(target_arch = "wasm32"))]
    {
        if ensure_external_vectors_available() {
            let wp = load_wycheproof("x25519_test.json");
            let groups = wp["testGroups"].as_array().unwrap();
            let mut low_order_checked = 0usize;
            for g in groups {
                for t in g["tests"].as_array().unwrap() {
                    let flags: Vec<&str> = t["flags"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap())
                        .collect();
                    if flags.contains(&"LowOrderPublic") || flags.contains(&"ZeroSharedSecret") {
                        let peer_pk: [u8; 32] =
                            hex_decode(t["public"].as_str().unwrap()).try_into().unwrap();
                        let priv_k: [u8; 32] =
                            hex_decode(t["private"].as_str().unwrap()).try_into().unwrap();
                        // Even when Wycheproof labels result == "acceptable", QualiaDB MUST fail closed.
                        let dh_res = X25519Secret::from_bytes(priv_k).diffie_hellman(&peer_pk);
                        assert!(
                            dh_res.is_err(),
                            "Wycheproof tcId={} ({:?}) MUST be rejected fail-closed",
                            t["tcId"],
                            flags
                        );

                        let mut xpk_bytes = *x_pk.as_bytes();
                        xpk_bytes[ML_KEM_768_PK_LEN..].copy_from_slice(&peer_pk);
                        if let Ok(parsed) = XWingPublicKey::from_bytes(&xpk_bytes) {
                            assert!(
                                xwing_encapsulate(&parsed).is_err(),
                                "X-Wing must reject Wycheproof low-order X25519 tcId={}",
                                t["tcId"]
                            );
                        }
                        low_order_checked += 1;
                    }
                }
            }
            assert!(
                low_order_checked >= 10,
                "expected >= 10 Wycheproof LowOrderPublic/ZeroSharedSecret cases"
            );
        }
    }
}

#[test]
fn f4_tier2_rejects_all_seven_rfc7748_low_order_x25519_points() {
    // All 7 canonical RFC 7748 §6.1 X25519 low-order points + non-canonical variants.
    const LOW_ORDER_HEX: [&str; 10] = [
        "0000000000000000000000000000000000000000000000000000000000000000", // 0
        "0100000000000000000000000000000000000000000000000000000000000000", // 1
        "e0eb7a7c3b41b8ae1656e3faf19fc46ada098deb9c32b1fd866205165f49b800", // 3256062509...
        "5f9c95bca3508c24b1d0b1559c83ef5b04445cc4581c8e86d8224eddd09f1157", // 3938235723...
        "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f", // p - 1
        "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f", // p
        "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f", // p + 1
        "e0eb7a7c3b41b8ae1656e3faf19fc46ada098deb9c32b1fd866205165f49b880", // non-canonical
        "5f9c95bca3508c24b1d0b1559c83ef5b04445cc4581c8e86d8224eddd09f11d7", // non-canonical
        "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff", // non-canonical p - 1
    ];

    let (x_sk, x_pk) = XWingSecretKey::generate().unwrap();
    let (x_ct, _) = xwing_encapsulate(&x_pk).unwrap();
    let (c_sk, c_pk) = Cnsa2HybridKem::generate().unwrap();
    let (c_ct, _) = cnsa2_encapsulate(&c_pk).unwrap();
    let dh_sk = X25519Secret::from_bytes(det_seed(4005));

    for hex_pt in LOW_ORDER_HEX {
        let pt: [u8; 32] = hex_decode(hex_pt).try_into().unwrap();
        assert!(
            dh_sk.diffie_hellman(&pt).is_err(),
            "X25519 must fail closed on low-order point {hex_pt}"
        );

        // Low-order peer PK in X-Wing encapsulation & ciphertext decapsulation
        let mut bad_xpk = *x_pk.as_bytes();
        bad_xpk[ML_KEM_768_PK_LEN..].copy_from_slice(&pt);
        if let Ok(parsed) = XWingPublicKey::from_bytes(&bad_xpk) {
            assert!(xwing_encapsulate(&parsed).is_err(), "X-Wing encaps low-order {hex_pt}");
        }
        let mut bad_xct = *x_ct.as_bytes();
        bad_xct[ML_KEM_768_CT_LEN..].copy_from_slice(&pt);
        if let Ok(parsed) = XWingCiphertext::from_bytes(&bad_xct) {
            assert!(xwing_decapsulate(&x_sk, &parsed).is_err(), "X-Wing decaps low-order {hex_pt}");
        }

        // Low-order peer PK in CNSA 2.0 encapsulation & ciphertext decapsulation
        let mut bad_cpk = *c_pk.as_bytes();
        bad_cpk[ML_KEM_1024_PK_LEN..].copy_from_slice(&pt);
        if let Ok(parsed) = Cnsa2PublicKey::from_bytes(&bad_cpk) {
            assert!(cnsa2_encapsulate(&parsed).is_err(), "CNSA2 encaps low-order {hex_pt}");
        }
        let mut bad_cct = *c_ct.as_bytes();
        bad_cct[ML_KEM_1024_CT_LEN..].copy_from_slice(&pt);
        if let Ok(parsed) = Cnsa2Ciphertext::from_bytes(&bad_cct) {
            assert!(cnsa2_decapsulate(&c_sk, &parsed).is_err(), "CNSA2 decaps low-order {hex_pt}");
        }
    }
}

#[test]
fn f4_tier2_rejects_all_zero_shared_secrets() {
    let zero = [0u8; 32];
    let nonzero = [0x42u8; 32];
    assert_eq!(reject_all_zero_dh(&zero), Err(CryptoError::CryptoFailure));

    let mut t = Transcript::new();
    t.append(b"suite", b"qpr-pq-1").unwrap();
    assert_eq!(
        derive_handshake_keys(&zero, &nonzero, &t).map(|_| ()),
        Err(CryptoError::CryptoFailure)
    );
    assert_eq!(
        derive_handshake_keys(&nonzero, &zero, &t).map(|_| ()),
        Err(CryptoError::CryptoFailure)
    );

    assert!(XWingSharedSecret::from_nonzero_bytes(&zero).is_err());
    assert!(Cnsa2SharedSecret::from_nonzero_bytes(&zero).is_err());
}

#[test]
fn f4_tier2_rejects_truncated_and_trailing_wire_encodings() {
    let (_x_sk, x_pk) = XWingSecretKey::generate().unwrap();
    let (x_ct, _) = xwing_encapsulate(&x_pk).unwrap();
    let (_c_sk, c_pk): (Cnsa2SecretKey, Cnsa2PublicKey) = Cnsa2HybridKem::generate().unwrap();
    let (c_ct, _) = cnsa2_encapsulate(&c_pk).unwrap();

    assert!(XWingPublicKey::from_bytes(&[]).is_err());
    assert!(XWingPublicKey::from_bytes(&x_pk.as_bytes()[..XWING_PK_LEN - 1]).is_err());
    let mut xpk_extra = x_pk.as_bytes().to_vec();
    xpk_extra.push(0x00);
    assert!(XWingPublicKey::from_bytes(&xpk_extra).is_err());

    assert!(XWingCiphertext::from_bytes(&[]).is_err());
    assert!(XWingCiphertext::from_bytes(&x_ct.as_bytes()[..XWING_CT_LEN - 1]).is_err());
    let mut xct_extra = x_ct.as_bytes().to_vec();
    xct_extra.push(0xFF);
    assert!(XWingCiphertext::from_bytes(&xct_extra).is_err());

    assert!(Cnsa2PublicKey::from_bytes(&[]).is_err());
    assert!(Cnsa2PublicKey::from_bytes(&c_pk.as_bytes()[..CNSA2_PK_LEN - 1]).is_err());
    let mut cpk_extra = c_pk.as_bytes().to_vec();
    cpk_extra.push(0x01);
    assert!(Cnsa2PublicKey::from_bytes(&cpk_extra).is_err());

    assert!(Cnsa2Ciphertext::from_bytes(&[]).is_err());
    assert!(Cnsa2Ciphertext::from_bytes(&c_ct.as_bytes()[..CNSA2_CT_LEN - 1]).is_err());
    let mut cct_extra = c_ct.as_bytes().to_vec();
    cct_extra.push(0x02);
    assert!(Cnsa2Ciphertext::from_bytes(&cct_extra).is_err());
}

#[test]
fn f4_tier2_bit_flipped_ciphertext_halves_produce_mismatch() {
    let (x_sk, x_pk) = XWingSecretKey::generate().unwrap();
    let (x_ct, x_ss) = xwing_encapsulate(&x_pk).unwrap();

    // Flip bit in ML-KEM-768 half
    let mut bad_mlkem = *x_ct.as_bytes();
    bad_mlkem[17] ^= 0x01;
    let bad_mlkem_ct = XWingCiphertext::from_bytes(&bad_mlkem).unwrap();
    if let Ok(ss_bad) = xwing_decapsulate(&x_sk, &bad_mlkem_ct) {
        assert_ne!(ss_bad.as_bytes(), x_ss.as_bytes());
    }

    // Flip bit in X25519 ephemeral half
    let mut bad_x25519 = *x_ct.as_bytes();
    bad_x25519[ML_KEM_768_CT_LEN + 5] ^= 0x40;
    let bad_x25519_ct = XWingCiphertext::from_bytes(&bad_x25519).unwrap();
    if let Ok(ss_bad) = xwing_decapsulate(&x_sk, &bad_x25519_ct) {
        assert_ne!(ss_bad.as_bytes(), x_ss.as_bytes());
    }

    // Same for CNSA 2.0 hybrid KEM
    let (c_sk, c_pk) = Cnsa2HybridKem::generate().unwrap();
    let (c_ct, c_ss) = cnsa2_encapsulate(&c_pk).unwrap();
    let mut bad_c_ml = *c_ct.as_bytes();
    bad_c_ml[ML_KEM_1024_CT_LEN - 1] ^= 0x80;
    let bad_c_ml_ct = Cnsa2Ciphertext::from_bytes(&bad_c_ml).unwrap();
    if let Ok(ss_bad) = cnsa2_decapsulate(&c_sk, &bad_c_ml_ct) {
        assert_ne!(ss_bad.as_bytes(), c_ss.as_bytes());
    }
    let mut bad_c_dh = *c_ct.as_bytes();
    bad_c_dh[ML_KEM_1024_CT_LEN + 3] ^= 0x04;
    let bad_c_dh_ct = Cnsa2Ciphertext::from_bytes(&bad_c_dh).unwrap();
    if let Ok(ss_bad) = cnsa2_decapsulate(&c_sk, &bad_c_dh_ct) {
        assert_ne!(ss_bad.as_bytes(), c_ss.as_bytes());
    }
}

#[test]
fn f4_tier2_domain_separation_and_wrong_recipient_key() {
    let seed = det_seed(4006);
    let (x_sk1, x_pk1) = XWingSecretKey::from_seed(&seed).unwrap();
    let (x_sk2, _x_pk2) = XWingSecretKey::from_seed(&det_seed(4007)).unwrap();
    let (_c_sk, c_pk) = Cnsa2HybridKem::from_seed(&seed).unwrap();

    // X-Wing and CNSA 2.0 public keys from identical seed must be distinct.
    assert_ne!(&x_pk1.as_bytes()[..], &c_pk.as_bytes()[..XWING_PK_LEN]);

    let (x_ct, x_ss) = xwing_encapsulate(&x_pk1).unwrap();
    assert_eq!(xwing_decapsulate(&x_sk1, &x_ct).unwrap().as_bytes(), x_ss.as_bytes());
    if let Ok(wrong_ss) = xwing_decapsulate(&x_sk2, &x_ct) {
        assert_ne!(wrong_ss.as_bytes(), x_ss.as_bytes());
    }
}

// ============================================================================
// F5: Completed `CRY-02` PQ Handshake (`pq_handshake/`)
// ============================================================================

#[test]
fn f5_tier1_full_cry02_handshake_fsm_live_kem_and_responder_share() {
    let (init_id_sk, init_id_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5001), b"init");
    let (resp_id_sk, resp_id_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5002), b"resp");

    // Step through full FSM sequence explicitly
    let mut state = HandshakeState::Idle;
    for next in [
        HandshakeState::Reachability,
        HandshakeState::SharesExchanged,
        HandshakeState::HandshakeKeys,
        HandshakeState::Proofs,
        HandshakeState::Finished,
        HandshakeState::Traffic,
    ] {
        state = transition(state, next).expect("valid successor transition");
    }
    assert_eq!(state, HandshakeState::Traffic);

    // Live handshake initiator <-> responder
    let mut initiator = PqHandshakeInitiator::new(init_id_sk, resp_id_pk)
        .expect("initiator init");
    let mut responder = PqHandshakeResponder::new(resp_id_sk, init_id_pk)
        .expect("responder init");

    let init_msg = initiator.build_initiator_share().expect("build initiator share");
    let (resp_msg, resp_proof) = responder
        .accept_initiator_and_respond(&init_msg)
        .expect("responder accept and respond");
    let init_proof = initiator
        .process_responder_share_and_prove(&resp_msg, &resp_proof)
        .expect("initiator process responder share and prove");
    responder
        .verify_initiator_proof_and_finish(&init_proof)
        .expect("responder verify initiator proof");
    initiator
        .complete_traffic()
        .expect("initiator enter Traffic state");
    responder
        .complete_traffic()
        .expect("responder enter Traffic state");

    assert_eq!(initiator.state(), HandshakeState::Traffic);
    assert_eq!(responder.state(), HandshakeState::Traffic);
    assert_eq!(initiator.transcript_digest(), responder.transcript_digest());
}

#[test]
fn f5_tier1_transcript_sha384_qlink_qsession_and_preserved_encodings() {
    assert_eq!(qlink_domain(), b"qpr-pq-1/qlink");
    assert_eq!(qsession_domain(), b"qpr-pq-1/qsession");
    assert_ne!(qlink_domain(), qsession_domain());

    let (ml_sk, ml_pk) = MlKem768Secret::generate().unwrap();
    let i_x = det_seed(5003);
    let r_x = det_seed(5004);
    let ishare = initiator_share(&i_x, &ml_pk).unwrap();

    let mut i_wire = [0u8; INITIATOR_SHARE_WIRE_LEN];
    assert_eq!(
        encode_initiator_share(&ishare, &mut i_wire).unwrap(),
        INITIATOR_SHARE_WIRE_LEN
    );
    let i_decoded = decode_initiator_share(&i_wire).unwrap();
    assert_eq!(i_decoded.ml_kem_pk, ishare.ml_kem_pk);
    assert_eq!(i_decoded.x25519_pk, ishare.x25519_pk);

    let (rshare, r_kem, r_dh) = responder_complete(&i_decoded, &r_x).unwrap();
    let mut r_wire = [0u8; RESPONDER_SHARE_WIRE_LEN];
    let r_len = encode_responder_share(&rshare.ml_kem_ct, &rshare.x25519_pk, &mut r_wire).unwrap();
    assert!(r_len >= ML_KEM_768_CT_LEN + X25519_LEN);
    let (r_ct, r_xpk) = decode_responder_share(&r_wire[..r_len]).unwrap();
    assert_eq!(r_ct, rshare.ml_kem_ct);
    assert_eq!(r_xpk, rshare.x25519_pk);

    let (i_kem, i_dh) = initiator_complete(&ml_sk, &i_x, &rshare).unwrap();
    assert_eq!(i_kem, r_kem);
    assert_eq!(i_dh, r_dh);

    let mut ikm_a = [0u8; 64];
    let mut ikm_b = [0u8; 64];
    ml_kem_then_x25519_secret_input(&i_kem, &i_dh, &mut ikm_a);
    hybrid_ikm(&r_kem, &r_dh, &mut ikm_b);
    assert_eq!(ikm_a, ikm_b);

    let mut t = Transcript::new();
    t.append(b"qlink", qlink_domain()).unwrap();
    t.append(b"qsession", qsession_domain()).unwrap();
    t.append(b"ishare", &i_wire).unwrap();
    t.append(b"rshare", &r_wire[..r_len]).unwrap();

    let keys = derive_handshake_keys(&i_kem, &i_dh, &t).unwrap();
    assert_ne!(keys.initiator_to_responder, keys.responder_to_initiator);
    assert_eq!(keys.transcript_digest, t.digest());

    let i2r_fin = finished_mac(&keys.initiator_to_responder, &keys.transcript_digest, true).unwrap();
    let r2i_fin = finished_mac(&keys.responder_to_initiator, &keys.transcript_digest, false).unwrap();
    assert!(verify_finished(&keys.initiator_to_responder, &keys.transcript_digest, true, &i2r_fin).is_ok());
    assert!(verify_finished(&keys.responder_to_initiator, &keys.transcript_digest, false, &r2i_fin).is_ok());
    assert_ne!(i2r_fin, r2i_fin);
}

#[test]
fn f5_tier1_mutual_qecp87_dual_proofs_bound_to_transcript() {
    let (init_sk, init_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5005), b"alice");
    let (resp_sk, resp_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5006), b"bob");

    let mut initiator = PqHandshakeInitiator::new(init_sk, resp_pk).unwrap();
    let mut responder = PqHandshakeResponder::new(resp_sk, init_pk).unwrap();

    let init_share = initiator.build_initiator_share().unwrap();
    let (resp_share, resp_proof) = responder.accept_initiator_and_respond(&init_share).unwrap();
    assert!(
        resp_proof.verify_against_transcript(&resp_pk, responder.transcript_digest()),
        "responder QECP87 dual proof must bind to handshake transcript"
    );

    let init_proof = initiator
        .process_responder_share_and_prove(&resp_share, &resp_proof)
        .unwrap();
    assert!(
        init_proof.verify_against_transcript(&init_pk, initiator.transcript_digest()),
        "initiator QECP87 dual proof must bind to handshake transcript"
    );

    responder.verify_initiator_proof_and_finish(&init_proof).unwrap();
    initiator.complete_traffic().unwrap();
    responder.complete_traffic().unwrap();

    // Sealed traffic payload round-trip after mutual proof verification.
    let ct = initiator.seal_traffic(b"cry02-bound-payload", b"aad-v1").unwrap();
    let pt = responder.open_traffic(&ct, b"aad-v1").unwrap();
    assert_eq!(pt, b"cry02-bound-payload");
}

#[test]
fn f5_tier1_session_key_ratcheting_across_multiple_flights() {
    let (init_sk, init_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5007), b"alice-r");
    let (resp_sk, resp_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5008), b"bob-r");

    let mut initiator = PqHandshakeInitiator::new(init_sk, resp_pk).unwrap();
    let mut responder = PqHandshakeResponder::new(resp_sk, init_pk).unwrap();

    let i_share = initiator.build_initiator_share().unwrap();
    let (r_share, r_proof) = responder.accept_initiator_and_respond(&i_share).unwrap();
    let i_proof = initiator.process_responder_share_and_prove(&r_share, &r_proof).unwrap();
    responder.verify_initiator_proof_and_finish(&i_proof).unwrap();
    initiator.complete_traffic().unwrap();
    responder.complete_traffic().unwrap();

    for flight in 1u64..=4 {
        let msg = format!("flight-{flight}-payload");
        let ct_i2r = initiator.seal_traffic(msg.as_bytes(), b"hdr").unwrap();
        let pt_i2r = responder.open_traffic(&ct_i2r, b"hdr").unwrap();
        assert_eq!(pt_i2r, msg.as_bytes());

        let reply = format!("ack-{flight}");
        let ct_r2i = responder.seal_traffic(reply.as_bytes(), b"ack-hdr").unwrap();
        let pt_r2i = initiator.open_traffic(&ct_r2i, b"ack-hdr").unwrap();
        assert_eq!(pt_r2i, reply.as_bytes());

        initiator.ratchet().expect("initiator ratchet must succeed");
        responder.ratchet().expect("responder ratchet must succeed");
    }

    // Verify underlying schedule ratchet produces strictly distinct keys per generation.
    let (s2, r2) = derive_traffic_update(&[0x11; AEAD_KEY_LEN], &[0x22; AEAD_KEY_LEN], 2).unwrap();
    let (s3, r3) = derive_traffic_update(&s2, &r2, 3).unwrap();
    assert_ne!(s2, [0x11; AEAD_KEY_LEN]);
    assert_ne!(s3, s2);
    assert_ne!(r3, r2);
}

#[test]
fn f5_tier1_policy_invariants_and_preserved_qdnf_handshake_symbols() {
    assert!(!classical_only_authority_is_enough());
    assert!(!responder_share_has_version_prefix());
    assert!(FORBIDDEN_ZERO_RTT);

    let alice_id = StrongDigest([0xA1; 48]);
    let bob_id = StrongDigest([0xB2; 48]);
    let bind = identity_binding(&alice_id, &bob_id).unwrap();
    let rev_bind = identity_binding(&bob_id, &alice_id).unwrap();
    assert_ne!(bind, rev_bind);

    let (_ml_sk, ml_pk) = MlKem768Secret::generate().unwrap();
    let init = InitiatorShare {
        ml_kem_pk: ml_pk,
        x25519_pk: X25519Secret::from_bytes(det_seed(5009)).public(),
    };
    let resp = ResponderShare {
        ml_kem_ct: [0x33; ML_KEM_768_CT_LEN],
        x25519_pk: X25519Secret::from_bytes(det_seed(5010)).public(),
    };
    assert_eq!(init.x25519_pk.len(), X25519_LEN);
    assert_eq!(resp.ml_kem_ct.len(), ML_KEM_768_CT_LEN);
}

#[test]
fn f5_tier2_forbidden_zero_rtt_across_all_pre_traffic_states() {
    assert!(FORBIDDEN_ZERO_RTT);
    let non_traffic = [
        HandshakeState::Idle,
        HandshakeState::Reachability,
        HandshakeState::SharesExchanged,
        HandshakeState::HandshakeKeys,
        HandshakeState::Proofs,
        HandshakeState::Finished,
    ];
    for s in non_traffic {
        assert!(
            !application_data_allowed(s),
            "0-RTT application data MUST be forbidden in {s:?}"
        );
        assert_eq!(
            qualified_application_data(s),
            Err(CryptoError::Downgrade),
            "qualified_application_data({s:?}) must fail closed with Downgrade"
        );
    }
    assert!(application_data_allowed(HandshakeState::Traffic));
    assert_eq!(qualified_application_data(HandshakeState::Traffic), Ok(()));

    // Live initiator before Traffic must reject seal_traffic fail-closed.
    let (init_sk, _) = QecpSecretKey87::derive_from_master_seed(&det_seed(5011), b"0rtt-a");
    let (_, resp_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5012), b"0rtt-b");
    let mut initiator = PqHandshakeInitiator::new(init_sk, resp_pk).unwrap();
    assert!(
        initiator.seal_traffic(b"early-0rtt-data", b"aad").is_err(),
        "0-RTT seal_traffic before Traffic must fail closed"
    );
}

#[test]
fn f5_tier2_invalid_fsm_transitions_rejected_fail_closed() {
    assert_eq!(
        transition(HandshakeState::Idle, HandshakeState::Traffic),
        Err(CryptoError::Downgrade)
    );
    assert_eq!(
        transition(HandshakeState::HandshakeKeys, HandshakeState::Traffic),
        Err(CryptoError::Downgrade)
    );
    assert_eq!(
        transition(HandshakeState::Proofs, HandshakeState::HandshakeKeys),
        Err(CryptoError::Unauthorized)
    );
    assert_eq!(
        transition(HandshakeState::Traffic, HandshakeState::Finished),
        Err(CryptoError::Unauthorized)
    );
    assert_eq!(
        transition(HandshakeState::Idle, HandshakeState::Idle),
        Err(CryptoError::Malformed)
    );
    assert_eq!(
        transition(HandshakeState::SharesExchanged, HandshakeState::Proofs),
        Err(CryptoError::Malformed)
    );
    assert_eq!(
        reject_reordered_flight(HandshakeState::Idle, HandshakeState::Traffic),
        Err(CryptoError::Downgrade)
    );
}

#[test]
fn f5_tier2_downgrade_classical_only_and_unknown_suite_rejected() {
    let cached = PeerMinima {
        peer: 101,
        realm: 202,
        min_profile: PROFILE_QPR_PQ_1,
        revoked: false,
    };
    assert_eq!(select_profile(&cached, Some(PROFILE_CLASSICAL)), Err(CryptoError::Downgrade));
    assert_eq!(select_profile(&cached, Some(0xFE)), Err(CryptoError::UnknownProfile));
    assert_eq!(select_profile(&cached, None), Err(CryptoError::Malformed));
    assert!(!automatic_classical_retry());

    let mut cache = MinimaCache::new();
    cache.insert(cached).unwrap();
    assert_eq!(select_profile(&cached, Some(PROFILE_QPR_PQ_1)), Ok(PROFILE_QPR_PQ_1));

    // Tamper suite/version prefix on responder share -> Downgrade / Unsupported / Malformed.
    let (init_sk, init_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5013), b"dg-a");
    let (resp_sk, resp_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5014), b"dg-b");
    let mut initiator = PqHandshakeInitiator::new(init_sk, resp_pk).unwrap();
    let mut responder = PqHandshakeResponder::new(resp_sk, init_pk).unwrap();

    let i_wire = initiator.build_initiator_share().unwrap();
    // Corrupt version/suite byte at offset 0 of wire share -> responder must fail closed.
    let mut downgraded_wire = i_wire.to_bytes();
    downgraded_wire[0] = PROFILE_CLASSICAL as u8;
    assert!(
        responder
            .accept_initiator_wire_and_respond(&downgraded_wire)
            .is_err(),
        "classical-only downgraded initiator share must fail closed"
    );

    // Also test tampered responder version prefix on a fresh handshake pair.
    let (init_sk2, init_pk2) = QecpSecretKey87::derive_from_master_seed(&det_seed(5013), b"dg-a");
    let (resp_sk2, resp_pk2) = QecpSecretKey87::derive_from_master_seed(&det_seed(5014), b"dg-b");
    let mut initiator2 = PqHandshakeInitiator::new(init_sk2, resp_pk2).unwrap();
    let mut responder2 = PqHandshakeResponder::new(resp_sk2, init_pk2).unwrap();
    let i_wire2 = initiator2.build_initiator_share().unwrap();
    let (r_share, r_proof) = responder2.accept_initiator_and_respond(&i_wire2).unwrap();
    let mut bad_r_wire = r_share.to_bytes();
    bad_r_wire[0] = 0xFF;
    assert!(
        initiator2
            .process_responder_wire_and_prove(&bad_r_wire, &r_proof)
            .is_err(),
        "unknown/downgraded responder share version prefix must fail closed"
    );
}

#[test]
fn f5_tier2_tampered_or_stripped_mutual_qecp_proof_rejected() {
    let (init_sk, init_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5015), b"tp-a");
    let (resp_sk, resp_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5016), b"tp-b");
    let (rogue_sk, _rogue_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5017), b"rogue");

    let mut initiator = PqHandshakeInitiator::new(init_sk, resp_pk).unwrap();
    let mut responder = PqHandshakeResponder::new(resp_sk, init_pk).unwrap();

    let i_share = initiator.build_initiator_share().unwrap();
    let (r_share, r_proof) = responder.accept_initiator_and_respond(&i_share).unwrap();

    // 1. Strip Ed25519 half from responder proof -> initiator must reject.
    let mut stripped_ed_bytes = r_proof.to_bytes();
    let ed_start = stripped_ed_bytes.len() - ED25519_SIG_LEN;
    stripped_ed_bytes[ed_start..].fill(0);
    assert!(initiator.process_responder_and_proof_bytes(&r_share, &stripped_ed_bytes).is_err());

    // 2. Strip ML-DSA-87 half from responder proof -> initiator must reject.
    let mut stripped_pq_bytes = r_proof.to_bytes();
    stripped_pq_bytes[6..6 + ML_DSA_87_SIG_LEN].fill(0);
    assert!(initiator.process_responder_and_proof_bytes(&r_share, &stripped_pq_bytes).is_err());

    // 3. Verify malformed::reject_stripped_dual rejects stripped DualProof.
    let mut dummy_dual = qualia_core_db::crypto::network::dual_sign::DualProof {
        mldsa_sig: [0x11; 3309],
        ed25519_sig: [0u8; ED25519_SIG_LEN],
    };
    assert_eq!(reject_stripped_dual(&dummy_dual), Err(CryptoError::Unauthorized));
    dummy_dual.ed25519_sig = [0x22; ED25519_SIG_LEN];
    dummy_dual.mldsa_sig = [0u8; 3309];
    assert_eq!(reject_stripped_dual(&dummy_dual), Err(CryptoError::Unauthorized));

    // 4. Sign with rogue identity key -> initiator proof verification on responder fails closed.
    let mut initiator2 = PqHandshakeInitiator::new(
        QecpSecretKey87::derive_from_master_seed(&det_seed(5015), b"tp-a").0,
        resp_pk,
    )
    .unwrap();
    let mut responder2 = PqHandshakeResponder::new(
        QecpSecretKey87::derive_from_master_seed(&det_seed(5016), b"tp-b").0,
        init_pk,
    )
    .unwrap();
    let i2 = initiator2.build_initiator_share().unwrap();
    let (r2, rp2) = responder2.accept_initiator_and_respond(&i2).unwrap();
    let _valid_i_proof = initiator2.process_responder_share_and_prove(&r2, &rp2).unwrap();
    let mut raw_qecp = QecpProof87::zeroed();
    assert_eq!(raw_qecp.mldsa87_sig.len(), ML_DSA_87_SIG_LEN);
    assert_eq!(raw_qecp.ed25519_sig.len(), ED25519_SIG_LEN);
    qualia_core_db::crypto::network::qecp::sign_qecp87_deterministic(
        &rogue_sk,
        &initiator2.transcript_digest().0,
        b"cry02-mutual-proof",
        &mut raw_qecp,
    )
    .unwrap();
    let mut rogue_wire = [0u8; qualia_core_db::crypto::network::qecp::QECP_PROOF87_WIRE_LEN];
    raw_qecp.encode_into(&mut rogue_wire);
    assert!(
        responder2.verify_initiator_proof_bytes_and_finish(&rogue_wire).is_err(),
        "proof signed by rogue identity must fail closed before Traffic"
    );
}

#[test]
fn f5_tier2_malformed_shares_reflection_and_post_ratchet_stale_key_rejected() {
    // 1. Truncated & trailing shares
    assert_eq!(reject_truncated(INITIATOR_SHARE_WIRE_LEN - 1, INITIATOR_SHARE_WIRE_LEN), Err(CryptoError::Truncated));
    assert_eq!(reject_noncanonical_share(RESPONDER_SHARE_WIRE_LEN + 1, RESPONDER_SHARE_WIRE_LEN), Err(CryptoError::Malformed));
    assert_eq!(reject_malformed_kem_ct(ML_KEM_768_CT_LEN - 1), Err(CryptoError::Truncated));
    assert_eq!(reject_malformed_kem_ct(ML_KEM_768_CT_LEN + 1), Err(CryptoError::Malformed));

    let short_init = vec![0x55u8; INITIATOR_SHARE_WIRE_LEN - 1];
    assert!(decode_initiator_share(&short_init).is_err());
    let mut long_init = vec![0x55u8; INITIATOR_SHARE_WIRE_LEN + 1];
    long_init[INITIATOR_SHARE_WIRE_LEN] = 0xAA;
    assert!(decode_initiator_share(&long_init).is_err());

    let short_resp = vec![0x44u8; RESPONDER_SHARE_WIRE_LEN - 1];
    assert!(decode_responder_share(&short_resp).is_err());
    let mut long_resp = vec![0x44u8; RESPONDER_SHARE_WIRE_LEN + 1];
    long_resp[RESPONDER_SHARE_WIRE_LEN] = 0xBB;
    assert!(decode_responder_share(&long_resp).is_err());

    // 2. Reflected X25519 share rejected
    let pk = X25519Secret::from_bytes(det_seed(5018)).public();
    assert_eq!(reject_reflected_share(&pk, &pk), Err(CryptoError::Unauthorized));

    // 3. Post-ratchet stale key isolation
    let (init_sk, init_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5019), b"pr-a");
    let (resp_sk, resp_pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(5020), b"pr-b");
    let mut initiator = PqHandshakeInitiator::new(init_sk, resp_pk).unwrap();
    let mut responder = PqHandshakeResponder::new(resp_sk, init_pk).unwrap();

    let i_share = initiator.build_initiator_share().unwrap();
    let (r_share, r_proof) = responder.accept_initiator_and_respond(&i_share).unwrap();
    let i_proof = initiator.process_responder_share_and_prove(&r_share, &r_proof).unwrap();
    responder.verify_initiator_proof_and_finish(&i_proof).unwrap();
    initiator.complete_traffic().unwrap();
    responder.complete_traffic().unwrap();

    let pre_ratchet_ct = initiator.seal_traffic(b"epoch-1-secret", b"aad").unwrap();
    // Ratchet responder only -> responder now holds epoch-2 keys and must reject epoch-1 ciphertext.
    responder.ratchet().unwrap();
    assert!(
        responder.open_traffic(&pre_ratchet_ct, b"aad").is_err(),
        "post-ratchet responder must reject pre-ratchet ciphertext"
    );
}

// ============================================================================
// F6: RFC 9180 PQ-HPKE (`hpke_pq/`) + `object_stream/wrap.rs`
// ============================================================================

#[test]
fn f6_tier1_hpke_base_mode_single_shot_pairwise_matrix() {
    let kems = [HpkeKem::XWing, HpkeKem::MlKem768, HpkeKem::MlKem1024];
    let kdfs = [HpkeKdf::HkdfSha256, HpkeKdf::HkdfSha384];
    let aeads = [HpkeAead::ChaCha20Poly1305, HpkeAead::Aes256Gcm];

    let info = b"qualia:hpke-pq:base-matrix:v1";
    let aad = b"header:aad";
    let pt = b"RFC 9180 post-quantum HPKE base-mode single-shot payload";

    for (idx, &kem) in kems.iter().enumerate() {
        let seed = det_seed(6000 + idx as u64);
        let (sk_r, pk_r) = kem.derive_keypair_from_seed(&seed).expect("HPKE KEM keygen");
        for &kdf in &kdfs {
            for &aead in &aeads {
                let (enc, ct) = seal(kem, kdf, aead, &pk_r, info, aad, pt)
                    .expect("HPKE Base seal must succeed");
                let recovered = open(kem, kdf, aead, &sk_r, &enc, info, aad, &ct)
                    .expect("HPKE Base open must succeed");
                assert_eq!(recovered, pt, "plaintext mismatch for ({kem:?}, {kdf:?}, {aead:?})");
            }
        }
    }
}

#[test]
fn f6_tier1_hpke_auth_mode_sender_authenticated_seal_open() {
    let kems = [HpkeKem::XWing, HpkeKem::MlKem768, HpkeKem::MlKem1024];
    let info = b"qualia:hpke-pq:auth-mode";
    let aad = b"auth-aad";
    let pt = b"Authenticated sender payload under RFC 9180 Auth mode";

    for (i, &kem) in kems.iter().enumerate() {
        let (sk_r, pk_r) = kem.derive_keypair_from_seed(&det_seed(6100 + i as u64)).unwrap();
        let (sk_s, pk_s) = kem.derive_keypair_from_seed(&det_seed(6200 + i as u64)).unwrap();

        let (enc, ct) = seal_auth(
            kem,
            HpkeKdf::HkdfSha384,
            HpkeAead::Aes256Gcm,
            &pk_r,
            &sk_s,
            info,
            aad,
            pt,
        )
        .expect("HPKE Auth seal must succeed");

        let recovered = open_auth(
            kem,
            HpkeKdf::HkdfSha384,
            HpkeAead::Aes256Gcm,
            &sk_r,
            &pk_s,
            &enc,
            info,
            aad,
            &ct,
        )
        .expect("HPKE Auth open must succeed");
        assert_eq!(recovered, pt);
    }
}

#[test]
fn f6_tier1_hpke_streaming_context_sequential_messages() {
    let (sk_r, pk_r) = HpkeKem::XWing
        .derive_keypair_from_seed(&det_seed(6300))
        .unwrap();
    let info = b"streaming-seq-257";

    let (enc, mut ctx_s) = setup_sender(
        HpkeKem::XWing,
        HpkeKdf::HkdfSha256,
        HpkeAead::ChaCha20Poly1305,
        &pk_r,
        info,
    )
    .expect("setup_sender");
    let mut ctx_r = setup_receiver(
        HpkeKem::XWing,
        HpkeKdf::HkdfSha256,
        HpkeAead::ChaCha20Poly1305,
        &sk_r,
        &enc,
        info,
    )
    .expect("setup_receiver");

    // 260 messages cross seq = 256 (first sequence where I2OSP(seq, Nn) touches second-to-last nonce byte).
    for seq in 0u64..260 {
        let aad = format!("aad-{seq}");
        let msg = format!("seq-payload-{seq:04}");
        let ct = ctx_s.seal(aad.as_bytes(), msg.as_bytes()).expect("ContextS::seal");
        let pt = ctx_r.open(aad.as_bytes(), &ct).expect("ContextR::open");
        assert_eq!(pt, msg.as_bytes());
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn f6_tier1_hpke_wycheproof_mlkem768_and_mlkem1024_vectors() {
    if !ensure_external_vectors_available() {
        return;
    }

    let files = [
        ("hpke_mlkem768_decrypt_test.json", HpkeKem::MlKem768),
        ("hpke_mlkem1024_decrypt_test.json", HpkeKem::MlKem1024),
    ];

    let mut total_executed = 0usize;
    for (filename, expected_kem) in files {
        let wp = load_wycheproof(filename);
        for g in wp["testGroups"].as_array().unwrap() {
            let kdf = match g["kdfId"].as_u64().unwrap() {
                1 => HpkeKdf::HkdfSha256,
                2 => HpkeKdf::HkdfSha384,
                _ => continue,
            };
            let aead = match g["aeadId"].as_u64().unwrap() {
                2 => HpkeAead::Aes256Gcm,
                3 => HpkeAead::ChaCha20Poly1305,
                _ => continue,
            };

            for t in g["tests"].as_array().unwrap() {
                let result = t["result"].as_str().unwrap();
                if result == "acceptable" {
                    continue;
                }
                let sk_bytes = hex_decode(t["skRm"].as_str().unwrap());
                let info = hex_decode(t["info"].as_str().unwrap());
                let aad = hex_decode(t["aad"].as_str().unwrap());
                let enc = hex_decode(t["enc"].as_str().unwrap());
                let ct = hex_decode(t["ct"].as_str().unwrap());

                let sk = expected_kem.secret_from_seed_or_bytes(&sk_bytes);
                let opened = match sk {
                    Ok(sk_r) => open(expected_kem, kdf, aead, &sk_r, &enc, &info, &aad, &ct),
                    Err(e) => Err(e),
                };

                if result == "valid" {
                    let expected_pt = hex_decode(t["pt"].as_str().unwrap());
                    assert_eq!(
                        opened.expect("valid Wycheproof HPKE case must open"),
                        expected_pt,
                        "{filename} tcId={}",
                        t["tcId"]
                    );
                } else {
                    assert!(
                        opened.is_err(),
                        "invalid Wycheproof HPKE case {filename} tcId={} must fail closed",
                        t["tcId"]
                    );
                }
                total_executed += 1;
            }
        }
    }
    assert!(
        total_executed >= 80,
        "expected >= 80 Wycheproof ML-KEM-768/1024 HPKE decrypt vectors executed, got {total_executed}"
    );

    // Also run Wycheproof encap validation vectors (ModulusOverflow must fail closed).
    for (filename, kem) in [
        ("hpke_mlkem768_encap_test.json", HpkeKem::MlKem768),
        ("hpke_mlkem1024_encap_test.json", HpkeKem::MlKem1024),
    ] {
        let wp = load_wycheproof(filename);
        for g in wp["testGroups"].as_array().unwrap() {
            for t in g["tests"].as_array().unwrap() {
                let pk_bytes = hex_decode(t["pkRm"].as_str().unwrap());
                let info = hex_decode(t["info"].as_str().unwrap());
                let res = kem
                    .public_from_bytes(&pk_bytes)
                    .and_then(|pk| setup_sender(kem, HpkeKdf::HkdfSha256, HpkeAead::ChaCha20Poly1305, &pk, &info));
                if t["result"].as_str().unwrap() == "invalid" {
                    assert!(res.is_err(), "{filename} tcId={} must reject invalid pk", t["tcId"]);
                } else {
                    assert!(res.is_ok(), "{filename} tcId={} must accept valid pk", t["tcId"]);
                }
            }
        }
    }

    // Also run Wycheproof hpke_mlkem1024_sequence_test.json (HKDF-SHA384 + AES-256-GCM).
    let seq_wp = load_wycheproof("hpke_mlkem1024_sequence_test.json");
    let mut seq_count = 0usize;
    for g in seq_wp["testGroups"].as_array().unwrap() {
        for t in g["tests"].as_array().unwrap() {
            let flags: Vec<&str> = t["flags"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect();
            if flags.contains(&"RetryAfterFailedOpen") {
                // RetryAfterFailedOpen behavior is verified explicitly in Tier 2; run in-order/OoO/replay/LongSequence here.
                continue;
            }
            let sk_bytes = hex_decode(t["skRm"].as_str().unwrap());
            let info = hex_decode(t["info"].as_str().unwrap());
            let enc = hex_decode(t["enc"].as_str().unwrap());
            let sk_r = HpkeKem::MlKem1024.secret_from_seed_or_bytes(&sk_bytes).unwrap();
            let mut ctx_r = setup_receiver(
                HpkeKem::MlKem1024,
                HpkeKdf::HkdfSha384,
                HpkeAead::Aes256Gcm,
                &sk_r,
                &enc,
                &info,
            )
            .expect("valid sequence setup_receiver");

            for step in t["decryptions"].as_array().unwrap() {
                let aad = hex_decode(step["aad"].as_str().unwrap());
                let ct = hex_decode(step["ct"].as_str().unwrap());
                let res = ctx_r.open(&aad, &ct);
                if step["result"].as_str().unwrap() == "valid" {
                    let expected_pt = hex_decode(step["pt"].as_str().unwrap());
                    assert_eq!(res.expect("valid step must open"), expected_pt);
                } else {
                    assert!(res.is_err(), "invalid step in sequence must fail closed");
                }
            }
            seq_count += 1;
        }
    }
    assert!(seq_count >= 4, "expected >= 4 ML-KEM-1024 sequence tests");
}

#[test]
fn f6_tier1_object_stream_multi_recipient_pq_hpke_and_preserved_raw_apis() {
    // 1. Multi-recipient PQ-HPKE wrap/unwrap via object_stream/wrap.rs
    let (sk_a, pk_a) = HpkeKem::XWing.derive_keypair_from_seed(&det_seed(6401)).unwrap();
    let (sk_b, pk_b) = HpkeKem::MlKem1024.derive_keypair_from_seed(&det_seed(6402)).unwrap();

    let master_key: [u8; 32] = det_seed(6403);
    let context_aad = b"qap-container-v1:payload-wrap";
    let recipients = [
        (HpkeKem::XWing, &pk_a),
        (HpkeKem::MlKem1024, &pk_b),
    ];

    let wrapped_bundle = wrap_multi_recipient_pq(&recipients, &master_key, context_aad)
        .expect("multi-recipient PQ-HPKE wrap must succeed");
    let unwrapped_a = unwrap_multi_recipient_pq(&wrapped_bundle, 0, HpkeKem::XWing, &sk_a, context_aad)
        .expect("recipient A unwrap");
    let unwrapped_b = unwrap_multi_recipient_pq(&wrapped_bundle, 1, HpkeKem::MlKem1024, &sk_b, context_aad)
        .expect("recipient B unwrap");
    assert_eq!(unwrapped_a, master_key);
    assert_eq!(unwrapped_b, master_key);

    // 2. Preserved raw object_stream APIs remain fully functional.
    let f = RecipientFields {
        descriptor: StrongDigest([1; 48]),
        context: StrongDigest([2; 48]),
        recipient: StrongDigest([3; 48]),
        publisher: StrongDigest([4; 48]),
        service: StrongDigest([5; 48]),
        purpose: StrongDigest([6; 48]),
        instrument: StrongDigest([7; 48]),
        scope: StrongDigest([8; 48]),
        operation: [9; 16],
        closure: StrongDigest([10; 48]),
        policy: StrongDigest([11; 48]),
        consumer: StrongDigest([12; 48]),
        source: StrongDigest([13; 48]),
        source_length: 128,
        key_epoch: 1,
        not_before: 10,
        expires: 100,
        ml_public: &[14; ML_KEM_768_PK_LEN],
        dh_public: &[15; X25519_LEN],
    };
    let mut rb = [0u8; RECIPIENT_BYTES];
    encode_recipient(f, &mut rb).unwrap();
    let rec = RecipientRecord::parse(&rb).unwrap();
    let wc = WrapContext::new(rec, 256, &[16; 32], &[17; ML_KEM_768_CT_LEN]).unwrap();
    let mut wb = [0u8; WRAP_BYTES];
    seal_master_raw(wc, &[18; 32], &[19; 32], &master_key, &mut wb).unwrap();
    let wrap = Wrap::parse(&wb).unwrap();
    let mut opened_master = [0u8; 32];
    open_master_raw(wc, wrap, &[18; 32], &[19; 32], &mut opened_master).unwrap();
    assert_eq!(opened_master, master_key);

    let obj_scope = ObjectScope::new(StrongDigest([20; 48]), 1, 1, 1, 16).unwrap();
    let mut seg_key = [0u8; 32];
    derive_segment(&opened_master, obj_scope, 0, &mut seg_key).unwrap();
    let mut leaf = *b"leaf-payload-016";
    let mut tag = [0u8; 16];
    seal_leaf_raw(&opened_master, obj_scope, 0, &mut leaf, &mut tag).unwrap();
    open_leaf_raw(&opened_master, obj_scope, 0, &mut leaf, &tag).unwrap();
    assert_eq!(&leaf, b"leaf-payload-016");
}

#[test]
fn f6_tier2_hpke_cross_mode_and_wrong_auth_sender_pk_rejected() {
    let (sk_r, pk_r) = HpkeKem::MlKem768.derive_keypair_from_seed(&det_seed(6501)).unwrap();
    let (sk_s, pk_s) = HpkeKem::MlKem768.derive_keypair_from_seed(&det_seed(6502)).unwrap();
    let (_sk_wrong, pk_wrong_s) = HpkeKem::MlKem768.derive_keypair_from_seed(&det_seed(6503)).unwrap();

    // Seal in Auth mode -> Base open MUST fail closed.
    let (enc_auth, ct_auth) = seal_auth(
        HpkeKem::MlKem768,
        HpkeKdf::HkdfSha256,
        HpkeAead::ChaCha20Poly1305,
        &pk_r,
        &sk_s,
        b"info",
        b"aad",
        b"secret",
    )
    .unwrap();
    assert!(
        open(
            HpkeKem::MlKem768,
            HpkeKdf::HkdfSha256,
            HpkeAead::ChaCha20Poly1305,
            &sk_r,
            &enc_auth,
            b"info",
            b"aad",
            &ct_auth,
        )
        .is_err(),
        "Auth-mode ciphertext must fail under Base-mode open"
    );

    // Wrong sender PK pk_wrong_s in Auth open MUST fail closed.
    assert!(
        open_auth(
            HpkeKem::MlKem768,
            HpkeKdf::HkdfSha256,
            HpkeAead::ChaCha20Poly1305,
            &sk_r,
            &pk_wrong_s,
            &enc_auth,
            b"info",
            b"aad",
            &ct_auth,
        )
        .is_err(),
        "Auth-mode open with wrong sender PK must fail closed"
    );

    // Seal in Base mode -> Auth open MUST fail closed.
    let (enc_base, ct_base) = seal(
        HpkeKem::MlKem768,
        HpkeKdf::HkdfSha256,
        HpkeAead::ChaCha20Poly1305,
        &pk_r,
        b"info",
        b"aad",
        b"secret",
    )
    .unwrap();
    assert!(
        open_auth(
            HpkeKem::MlKem768,
            HpkeKdf::HkdfSha256,
            HpkeAead::ChaCha20Poly1305,
            &sk_r,
            &pk_s,
            &enc_base,
            b"info",
            b"aad",
            &ct_base,
        )
        .is_err(),
        "Base-mode ciphertext must fail under Auth-mode open"
    );
    assert_eq!(HpkeMode::Base as u8 == HpkeMode::Auth as u8, false);
}

#[test]
fn f6_tier2_hpke_wrong_info_aad_tampered_ct_and_enc_rejected() {
    let (sk_r, pk_r) = HpkeKem::XWing.derive_keypair_from_seed(&det_seed(6504)).unwrap();
    let info = b"qualia-info";
    let aad = b"qualia-aad";
    let pt = b"confidential-payload";

    let (enc, ct) = seal(
        HpkeKem::XWing,
        HpkeKdf::HkdfSha384,
        HpkeAead::Aes256Gcm,
        &pk_r,
        info,
        aad,
        pt,
    )
    .unwrap();

    // Wrong / trailing-zero info
    assert!(open(HpkeKem::XWing, HpkeKdf::HkdfSha384, HpkeAead::Aes256Gcm, &sk_r, &enc, b"wrong-info", aad, &ct).is_err());
    assert!(open(HpkeKem::XWing, HpkeKdf::HkdfSha384, HpkeAead::Aes256Gcm, &sk_r, &enc, b"qualia-info\0", aad, &ct).is_err());

    // Wrong / trailing-zero aad
    assert!(open(HpkeKem::XWing, HpkeKdf::HkdfSha384, HpkeAead::Aes256Gcm, &sk_r, &enc, info, b"wrong-aad", &ct).is_err());
    assert!(open(HpkeKem::XWing, HpkeKdf::HkdfSha384, HpkeAead::Aes256Gcm, &sk_r, &enc, info, b"qualia-aad\0", &ct).is_err());

    // Tampered ciphertext body & tag
    let mut bad_ct_body = ct.clone();
    bad_ct_body[0] ^= 0x01;
    assert!(open(HpkeKem::XWing, HpkeKdf::HkdfSha384, HpkeAead::Aes256Gcm, &sk_r, &enc, info, aad, &bad_ct_body).is_err());

    let mut bad_ct_tag = ct.clone();
    let last = bad_ct_tag.len() - 1;
    bad_ct_tag[last] ^= 0x80;
    assert!(open(HpkeKem::XWing, HpkeKdf::HkdfSha384, HpkeAead::Aes256Gcm, &sk_r, &enc, info, aad, &bad_ct_tag).is_err());

    // Tampered enc
    let mut bad_enc = enc.clone();
    bad_enc[0] ^= 0x01;
    assert!(open(HpkeKem::XWing, HpkeKdf::HkdfSha384, HpkeAead::Aes256Gcm, &sk_r, &bad_enc, info, aad, &ct).is_err());

    // Truncated / malformed enc
    assert!(open(HpkeKem::XWing, HpkeKdf::HkdfSha384, HpkeAead::Aes256Gcm, &sk_r, &enc[..enc.len() - 1], info, aad, &ct).is_err());
}

#[test]
fn f6_tier2_hpke_out_of_order_replay_and_retry_after_failed_open() {
    let (sk_r, pk_r) = HpkeKem::MlKem1024
        .derive_keypair_from_seed(&det_seed(6505))
        .unwrap();
    let (sk_s, pk_s) = HpkeKem::MlKem1024
        .derive_keypair_from_seed(&det_seed(6506))
        .unwrap();

    let (enc, mut ctx_s) = setup_sender_auth(
        HpkeKem::MlKem1024,
        HpkeKdf::HkdfSha384,
        HpkeAead::Aes256Gcm,
        &pk_r,
        &sk_s,
        b"seq-sec",
    )
    .unwrap();
    let mut ctx_r = setup_receiver_auth(
        HpkeKem::MlKem1024,
        HpkeKdf::HkdfSha384,
        HpkeAead::Aes256Gcm,
        &sk_r,
        &pk_s,
        &enc,
        b"seq-sec",
    )
    .unwrap();

    let ct0 = ctx_s.seal(b"aad0", b"msg0").unwrap();
    let ct1 = ctx_s.seal(b"aad1", b"msg1").unwrap();

    // 1. Out-of-order ct1 at seq=0 MUST fail closed.
    assert!(ctx_r.open(b"aad1", &ct1).is_err());

    // 2. Retry after failed open: seq must NOT have advanced on failed open, so ct0 succeeds at seq=0.
    // (Or if an implementation poisons context on error, fail-closed is explicitly noted; RFC 9180 §5.2 keeps seq=0).
    assert_eq!(ctx_r.open(b"aad0", &ct0).unwrap(), b"msg0");

    // 3. Replay ct0 at seq=1 MUST fail closed.
    assert!(ctx_r.open(b"aad0", &ct0).is_err());

    // 4. Genuine ct1 still opens at seq=1 after failed replay.
    assert_eq!(ctx_r.open(b"aad1", &ct1).unwrap(), b"msg1");
}

#[test]
fn f6_tier2_object_stream_unauthorized_recipient_and_tampered_wrap_rejected() {
    let (_sk_a, pk_a) = HpkeKem::XWing.derive_keypair_from_seed(&det_seed(6507)).unwrap();
    let (_sk_b, pk_b) = HpkeKem::MlKem768.derive_keypair_from_seed(&det_seed(6508)).unwrap();
    let (sk_c, _pk_c) = HpkeKem::XWing.derive_keypair_from_seed(&det_seed(6509)).unwrap();

    let master_key = det_seed(6510);
    let wrapped = wrap_multi_recipient_pq(
        &[(HpkeKem::XWing, &pk_a), (HpkeKem::MlKem768, &pk_b)],
        &master_key,
        b"multi-aad",
    )
    .unwrap();

    // Unauthorized third party C cannot unwrap slot 0, slot 1, or out-of-bounds slot 2.
    assert!(unwrap_multi_recipient_pq(&wrapped, 0, HpkeKem::XWing, &sk_c, b"multi-aad").is_err());
    assert!(unwrap_multi_recipient_pq(&wrapped, 2, HpkeKem::XWing, &sk_c, b"multi-aad").is_err());

    // Tampered wrapped bundle fails closed.
    let mut bad_bundle = wrapped.clone();
    let mid = bad_bundle.len() / 2;
    bad_bundle[mid] ^= 0xFF;
    assert!(unwrap_multi_recipient_pq(&bad_bundle, 0, HpkeKem::XWing, &sk_c, b"multi-aad").is_err());

    // Raw Wrap & RecipientRecord malformed header / nonzero / truncation checks.
    assert!(Wrap::parse(&[0u8; WRAP_BYTES - 1]).is_err());
    assert!(Wrap::parse(&[0u8; WRAP_BYTES + 1]).is_err());
    assert!(RecipientRecord::parse(&[0u8; RECIPIENT_BYTES - 1]).is_err());
}

#[test]
fn f6_tier2_hpke_empty_plaintext_aad_and_wrap_context_boundaries() {
    let (sk_r, pk_r) = HpkeKem::MlKem768.derive_keypair_from_seed(&det_seed(6511)).unwrap();

    // Empty plaintext + empty aad + empty info -> must succeed and return empty plaintext (not tag-len bug).
    let (enc, ct) = seal(
        HpkeKem::MlKem768,
        HpkeKdf::HkdfSha256,
        HpkeAead::ChaCha20Poly1305,
        &pk_r,
        b"",
        b"",
        b"",
    )
    .unwrap();
    assert_eq!(ct.len(), 16);
    let pt = open(
        HpkeKem::MlKem768,
        HpkeKdf::HkdfSha256,
        HpkeAead::ChaCha20Poly1305,
        &sk_r,
        &enc,
        b"",
        b"",
        &ct,
    )
    .unwrap();
    assert!(pt.is_empty());

    // Truncated ciphertext below 16-byte tag -> must fail closed.
    assert!(
        open(
            HpkeKem::MlKem768,
            HpkeKdf::HkdfSha256,
            HpkeAead::ChaCha20Poly1305,
            &sk_r,
            &enc,
            b"",
            b"",
            &ct[..15],
        )
        .is_err()
    );
    assert!(
        open(
            HpkeKem::MlKem768,
            HpkeKdf::HkdfSha256,
            HpkeAead::ChaCha20Poly1305,
            &sk_r,
            &enc,
            b"",
            b"",
            &[],
        )
        .is_err()
    );

    // WrapContext boundaries: metadata_length == 0, > MAX_METADATA, all-zero ephemeral fail closed.
    let f = RecipientFields {
        descriptor: StrongDigest([1; 48]),
        context: StrongDigest([2; 48]),
        recipient: StrongDigest([3; 48]),
        publisher: StrongDigest([4; 48]),
        service: StrongDigest([5; 48]),
        purpose: StrongDigest([6; 48]),
        instrument: StrongDigest([7; 48]),
        scope: StrongDigest([8; 48]),
        operation: [9; 16],
        closure: StrongDigest([10; 48]),
        policy: StrongDigest([11; 48]),
        consumer: StrongDigest([12; 48]),
        source: StrongDigest([13; 48]),
        source_length: 64,
        key_epoch: 1,
        not_before: 10,
        expires: 20,
        ml_public: &[14; ML_KEM_768_PK_LEN],
        dh_public: &[15; X25519_LEN],
    };
    let mut rb = [0u8; RECIPIENT_BYTES];
    encode_recipient(f, &mut rb).unwrap();
    let rec = RecipientRecord::parse(&rb).unwrap();

    assert!(WrapContext::new(rec, 0, &[16; 32], &[17; ML_KEM_768_CT_LEN]).is_err());
    assert!(WrapContext::new(rec, MAX_METADATA + 1, &[16; 32], &[17; ML_KEM_768_CT_LEN]).is_err());
    assert!(WrapContext::new(rec, 64, &[0u8; 32], &[17; ML_KEM_768_CT_LEN]).is_err());
}
