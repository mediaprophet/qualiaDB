//! Tier 3 Pairwise Cross-Feature E2E Tests (16 pairwise interactions across F1..F15 + Legacy).
//!
//! Opaque-box tests exercising public `qualia_core_db` interfaces across feature boundaries.
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use std::collections::HashMap;

use qualia_core_db::NQuin;
use qualia_core_db::container_10d::provenance_section::{
    ProvenanceSidecar, decode_provenance_section, encode_provenance_section,
    encoded_len as provenance_encoded_len, validate_provenance,
};
use qualia_core_db::crypto::network::aead::{decrypt_in_place, encrypt_in_place};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::authority::{
    AuthoritySource, LocalBootstrap, PinAuthority, PinConfig,
};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::cose::{
    Binding, ED25519 as COSE_ALG_ED25519, ML_DSA_65 as COSE_ALG_ML_DSA_65, PairedPublicKeys,
    Workspace,
};
use qualia_core_db::crypto::network::cose;
use qualia_core_db::crypto::network::digest::sha384;
use qualia_core_db::crypto::network::dual_sign::single_algorithm_is_enough;
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::ed25519::public_from_seed as ed25519_public_from_seed;
use qualia_core_db::crypto::network::errors::CryptoError;
use qualia_core_db::crypto::network::kdf::{hkdf_sha384, hmac_sha384, hybrid_shared_secret};
use qualia_core_db::crypto::network::kem::{
    MlKem1024Secret, MlKem768Secret, MlKemVariant, encapsulate as kem_encapsulate,
    encapsulate_deterministic as kem_encapsulate_deterministic,
    keygen_from_seed as kem_keygen_from_seed,
};
use qualia_core_db::crypto::network::key_provider::ProviderGrant;
use qualia_core_db::crypto::network::malformed::{
    fail_closed_on_malformed, reject_all_zero_dh, reject_malformed_kem_ct,
    reject_noncanonical_share, reject_reordered_flight, reject_stripped_dual, reject_truncated,
    reject_unknown_critical,
};
use qualia_core_db::crypto::network::minima::{
    MinimaCache, PROFILE_CLASSICAL, PROFILE_QPR_PQ_1, PeerMinima, automatic_classical_retry,
    select_profile,
};
use qualia_core_db::crypto::network::mldsa::{self, HashMlDsaAlg, MlDsaVariant};
use qualia_core_db::crypto::network::mldsa87;
use qualia_core_db::crypto::network::pq_handshake::{
    self, INITIATOR_SHARE_WIRE_LEN, RESPONDER_SHARE_WIRE_LEN, application_data_allowed,
    classical_only_authority_is_enough, decode_initiator_share, decode_responder_share,
    encode_initiator_share, encode_responder_share, ml_kem_then_x25519_secret_input, qlink_domain,
    qsession_domain, transition,
};
use qualia_core_db::crypto::network::qecp::{
    QECP_BUNDLE87_WIRE_LEN, QecpProof87, QecpProofRef, QecpSecretKey87, encode_signed_bundle87,
    sign_qecp87_deterministic, verify_qecp87, verify_signed_bundle87,
};
use qualia_core_db::crypto::network::slh_dsa::{ArchivalRootProfile, SlhDsaVariant};
use qualia_core_db::crypto::network::threshold_pq;
use qualia_core_db::crypto::network::transcript::Transcript;
use qualia_core_db::crypto::network::types::{
    AEAD_KEY_LEN, AEAD_NONCE_LEN, AEAD_TAG_LEN, AlgorithmSpec, KeyEpoch, KeyPurpose,
    ML_KEM_768_CT_LEN, ML_KEM_768_PK_LEN, SecurityLevel as NistSecurityLevel,
};
use qualia_core_db::crypto::network::x25519::X25519Secret;
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::hpke_pq;
use qualia_core_db::crypto::network::hybrid_kem;
use qualia_core_db::crypto::pq_sd;
use qualia_core_db::crypto::zk_pq;
use qualia_core_db::crypto::zk_trait::{ZkBackend, ZkProver, ZkVerifier};
use qualia_core_db::foundation::crdt::{
    CrdtResolver, DelegatedAccess, SuspendedTransaction, SuspendedTransactionQueue,
};
use qualia_core_db::identity::credentials::{
    Credential, codecs::CredentialCodec,
};
use qualia_core_db::net::qdnf::crypto::handshake::{
    FORBIDDEN_ZERO_RTT, HandshakeState, InitiatorShare,
};
use qualia_core_db::net::qdnf::types::StrongDigest;
use qualia_core_db::specialized_libs::cryptographic_library::{
    CryptographicLibrary, KeyAlgorithm, KeyGenerator, KeyManager, KeyType, SecurityLevel,
    SignatureEngine,
};

use super::{assert_redacted_debug, det_bytes, det_seed, hex_decode, make_test_quin};
#[cfg(not(target_arch = "wasm32"))]
use super::{ensure_external_vectors_available, load_acvp_pair, load_wycheproof};

// ---------------------------------------------------------------------------
// 1. F1 x F4: ML-KEM-768/1024 + X-Wing / Cnsa2HybridKem + QecpKemRef NQuin
// ---------------------------------------------------------------------------
#[test]
fn t3_01_f1_x_f4_mlkem_hybrid_kem_and_qecp_kem_ref_nquin_parity() {
    // Deterministic ML-KEM-768 & ML-KEM-1024 round-trips + KAT seed consistency
    let d768 = det_seed(0x0101);
    let z768 = det_seed(0x0102);
    let m768 = det_seed(0x0103);
    let (sk768, pk768) =
        kem_keygen_from_seed(MlKemVariant::MlKem768, &d768, &z768).unwrap();
    let (ss768_enc, ct768) =
        kem_encapsulate_deterministic(MlKemVariant::MlKem768, &pk768, &m768).unwrap();
    let ss768_dec = qualia_core_db::crypto::network::kem::decapsulate_for(&sk768, &ct768).unwrap();
    assert_eq!(ss768_enc.as_bytes(), ss768_dec.as_bytes());
    assert_redacted_debug(&format!("{sk768:?}"), sk768.as_bytes());

    let d1024 = det_seed(0x0104);
    let z1024 = det_seed(0x0105);
    let m1024 = det_seed(0x0106);
    let (sk1024, pk1024) =
        kem_keygen_from_seed(MlKemVariant::MlKem1024, &d1024, &z1024).unwrap();
    let (ss1024_enc, ct1024) =
        kem_encapsulate_deterministic(MlKemVariant::MlKem1024, &pk1024, &m1024).unwrap();
    let ss1024_dec = qualia_core_db::crypto::network::kem::decapsulate_for(&sk1024, &ct1024).unwrap();
    assert_eq!(ss1024_enc.as_bytes(), ss1024_dec.as_bytes());
    assert_redacted_debug(&format!("{sk1024:?}"), sk1024.as_bytes());

    // Hybrid X-Wing (ML-KEM-768 + X25519)
    let (xw_sk, xw_pk) = hybrid_kem::XWingSecretKey::from_seed(&det_seed(0x0107)).unwrap();
    assert_redacted_debug(&format!("{xw_sk:?}"), xw_sk.seed_bytes());
    let eseed_xw: [u8; 64] = det_bytes(0x0108, 64).try_into().unwrap();
    let (xw_ct, xw_ss_enc) = xw_pk.encapsulate_deterministic(&eseed_xw).unwrap();
    let xw_ss_dec = xw_sk.decapsulate(&xw_ct).unwrap();
    assert_eq!(xw_ss_enc.as_bytes(), xw_ss_dec.as_bytes());

    // CNSA 2.0 Hybrid KEM (ML-KEM-1024 + X25519)
    let (cnsa_sk, cnsa_pk) = hybrid_kem::Cnsa2HybridKem::keygen_from_seed(&det_seed(0x0109)).unwrap();
    let eseed_cnsa: [u8; 64] = det_bytes(0x010A, 64).try_into().unwrap();
    let (cnsa_ct, cnsa_ss_enc) =
        hybrid_kem::Cnsa2HybridKem::encapsulate_deterministic(&cnsa_pk, &eseed_cnsa).unwrap();
    let cnsa_ss_dec = hybrid_kem::Cnsa2HybridKem::decapsulate(&cnsa_sk, &cnsa_ct).unwrap();
    assert_eq!(cnsa_ss_enc.as_bytes(), cnsa_ss_dec.as_bytes());

    // Negative: bit-flipped X-Wing ciphertext yields distinct secret (implicit rejection)
    let mut bad_xw_ct_bytes = xw_ct.as_bytes().to_vec();
    bad_xw_ct_bytes[0] ^= 0xFF;
    let bad_xw_ct = hybrid_kem::XWingCiphertext::from_bytes(&bad_xw_ct_bytes).unwrap();
    let bad_xw_ss = xw_sk.decapsulate(&bad_xw_ct).unwrap();
    assert_ne!(bad_xw_ss.as_bytes(), xw_ss_enc.as_bytes());

    // Negative: low-order / all-zero X25519 point inside hybrid_kem fails closed
    let zero_x25519 = [0u8; 32];
    assert!(hybrid_kem::reject_weak_x25519_point(&zero_x25519).is_err());

    // QecpKemRef packs into a single parity-valid 48-byte NQuin with MSB=1 sidecar pointer
    let kem_ref = hybrid_kem::QecpKemRef::from_xwing_exchange(
        77,
        &xw_pk,
        &xw_ct,
        &xw_ss_enc,
        1_765_000_001,
    );
    let mut quin = kem_ref.to_nquin(0x2001);
    assert_eq!(std::mem::size_of::<NQuin>(), 48);
    assert!(quin.verify_ecc_parity());
    assert_eq!(quin.object >> 63, 1, "sidecar pointer MSB must be 1");

    // Flipping parity invalidates ECC check
    quin.parity ^= 1;
    assert!(!quin.verify_ecc_parity());
}

// ---------------------------------------------------------------------------
// 2. F2 x F5: QecpSecretKey87 (ML-DSA-87 + Ed25519) bound to CRY-02 Transcript
// ---------------------------------------------------------------------------
#[test]
fn t3_02_f2_x_f5_qecp87_dual_proofs_bound_to_cry02_transcript() {
    assert!(!classical_only_authority_is_enough());
    assert!(!single_algorithm_is_enough());

    // Also verify FIPS 204 ML-DSA-87 & HashML-DSA context boundary (255 ok, 256 fail)
    let (mldsa_sk, mldsa_pk) = mldsa::keygen_from_seed(MlDsaVariant::MlDsa87, &det_seed(0x0201));
    let ctx_255 = vec![0x41u8; 255];
    let ctx_256 = vec![0x41u8; 256];
    let hash_sig = mldsa::hash_sign_deterministic(
        &mldsa_sk,
        HashMlDsaAlg::Sha256,
        b"transcript-binding-prehash",
        &ctx_255,
    )
    .unwrap();
    assert!(mldsa::hash_verify(
        &mldsa_pk,
        HashMlDsaAlg::Sha256,
        b"transcript-binding-prehash",
        &ctx_255,
        &hash_sig
    )
    .is_ok());
    assert!(mldsa::hash_sign_deterministic(
        &mldsa_sk,
        HashMlDsaAlg::Sha256,
        b"transcript-binding-prehash",
        &ctx_256,
    )
    .is_err());

    // Preserved mldsa87::* parity alongside unified mldsa::MlDsa87
    let (raw87_sk, raw87_pk) = mldsa87::keygen_from_seed(&det_seed(0x0206));
    let mut raw87_sig = [0u8; qualia_core_db::crypto::network::types::ML_DSA_87_SIG_LEN];
    mldsa87::sign_deterministic(&raw87_sk, b"mldsa87-compat", b"ctx", &mut raw87_sig).unwrap();
    assert!(mldsa87::verify(&raw87_pk, b"mldsa87-compat", b"ctx", &raw87_sig).is_ok());

    // Build shared CRY-02 transcript
    let mut transcript = Transcript::new();
    transcript.append(b"suite", b"qpr-pq-1").unwrap();
    transcript.append(b"initiator_id", &det_bytes(0x0202, 32)).unwrap();
    transcript.append(b"responder_id", &det_bytes(0x0203, 32)).unwrap();
    let digest = transcript.digest();

    let (init_sk, init_pk) =
        QecpSecretKey87::derive_from_master_seed(&det_seed(0x0204), b"cry02-init");
    let (resp_sk, resp_pk) =
        QecpSecretKey87::derive_from_master_seed(&det_seed(0x0205), b"cry02-resp");

    let mut init_proof = QecpProof87::zeroed();
    let mut resp_proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(&init_sk, &digest.0, qlink_domain(), &mut init_proof).unwrap();
    sign_qecp87_deterministic(&resp_sk, &digest.0, qsession_domain(), &mut resp_proof).unwrap();

    assert!(verify_qecp87(&init_pk, &digest.0, qlink_domain(), &init_proof).is_ok());
    assert!(verify_qecp87(&resp_pk, &digest.0, qsession_domain(), &resp_proof).is_ok());

    // Self-describing bundle + pinned fingerprint check
    let mut bundle = [0u8; QECP_BUNDLE87_WIRE_LEN];
    encode_signed_bundle87(&init_pk, &init_proof, &mut bundle);
    let init_fp = init_pk.fingerprint32();
    let verified_pk =
        verify_signed_bundle87(&bundle, &digest.0, qlink_domain(), Some(&init_fp)).unwrap();
    assert_eq!(verified_pk, init_pk);

    // Negative: wrong pinned fingerprint rejected
    assert_eq!(
        verify_signed_bundle87(&bundle, &digest.0, qlink_domain(), Some(&resp_pk.fingerprint32())),
        Err(CryptoError::Unauthorized)
    );

    // Negative: flipping 1 bit in ML-DSA-87 half OR Ed25519 half fails closed
    let mut bad_pq = init_proof;
    bad_pq.mldsa87_sig[100] ^= 0x01;
    assert_eq!(
        verify_qecp87(&init_pk, &digest.0, qlink_domain(), &bad_pq),
        Err(CryptoError::Unauthorized)
    );

    let mut bad_ed = init_proof;
    bad_ed.ed25519_sig[15] ^= 0x80;
    assert_eq!(
        verify_qecp87(&init_pk, &digest.0, qlink_domain(), &bad_ed),
        Err(CryptoError::Unauthorized)
    );

    // Negative: wrong transcript domain fails
    assert_eq!(
        verify_qecp87(&init_pk, &digest.0, qsession_domain(), &init_proof),
        Err(CryptoError::Unauthorized)
    );

    // Sentinel NQuin packing
    let pref = QecpProofRef::from_verified_proof87(11, &init_pk, &init_proof, 1_765_000_010);
    let q = pref.to_nquin(0x3001);
    assert!(q.verify_ecc_parity());
}

// ---------------------------------------------------------------------------
// 3. F4 x F5: Live X-Wing / ML-KEM-768+X25519 Shares Driving CRY-02 + Ratchet
// ---------------------------------------------------------------------------
#[test]
fn t3_03_f4_x_f5_live_xwing_shares_drive_cry02_fsm_and_ratchet() {
    assert!(FORBIDDEN_ZERO_RTT);

    // Initiator generates live ML-KEM-768 + X25519 share
    let init_kem_d = det_seed(0x0301);
    let init_kem_z = det_seed(0x0302);
    let (init_ml_sk, init_ml_pk) =
        kem_keygen_from_seed(MlKemVariant::MlKem768, &init_kem_d, &init_kem_z).unwrap();
    let init_x_sk = X25519Secret::from_bytes(det_seed(0x0303));
    let init_x_pk = init_x_sk.public();

    let mut ml_pk_arr = [0u8; ML_KEM_768_PK_LEN];
    ml_pk_arr.copy_from_slice(init_ml_pk.as_bytes());
    let init_share = InitiatorShare {
        ml_kem_pk: ml_pk_arr,
        x25519_pk: init_x_pk,
    };

    let mut init_wire = [0u8; INITIATOR_SHARE_WIRE_LEN];
    let n_init = encode_initiator_share(&init_share, &mut init_wire).unwrap();
    assert_eq!(n_init, INITIATOR_SHARE_WIRE_LEN);
    let decoded_init = decode_initiator_share(&init_wire).unwrap();

    // FSM progression: Idle -> Reachability -> SharesExchanged
    let mut state = HandshakeState::Idle;
    assert!(!application_data_allowed(state));
    state = transition(state, HandshakeState::Reachability).unwrap();
    assert!(!application_data_allowed(state));
    state = transition(state, HandshakeState::SharesExchanged).unwrap();
    assert!(!application_data_allowed(state));

    // Responder encapsulates to initiator ML-KEM-768 PK + performs X25519 DH
    let (resp_ml_ss, resp_ct) = kem_encapsulate(&decoded_init.ml_kem_pk).unwrap();
    let resp_x_sk = X25519Secret::from_bytes(det_seed(0x0304));
    let resp_x_pk = resp_x_sk.public();
    let resp_x_ss = resp_x_sk.diffie_hellman(&decoded_init.x25519_pk).unwrap();

    let mut resp_wire = [0u8; RESPONDER_SHARE_WIRE_LEN];
    let n_resp = encode_responder_share(&resp_ct, &resp_x_pk, &mut resp_wire).unwrap();
    assert_eq!(n_resp, RESPONDER_SHARE_WIRE_LEN);
    let (dec_ct, dec_resp_x_pk) = decode_responder_share(&resp_wire).unwrap();

    // Initiator decapsulates and computes X25519 DH
    let init_ml_ct = qualia_core_db::crypto::network::kem::MlKemCiphertext::from_slice(
        MlKemVariant::MlKem768,
        &dec_ct,
    )
    .unwrap();
    let init_ml_ss_obj =
        qualia_core_db::crypto::network::kem::decapsulate_for(&init_ml_sk, &init_ml_ct).unwrap();
    let init_ml_ss: [u8; 32] = *init_ml_ss_obj.as_bytes();
    let init_x_ss = init_x_sk.diffie_hellman(&dec_resp_x_pk).unwrap();

    // Verify identical hybrid IKM concatenation & transcript-bound QLink/QSession keys
    let mut init_ikm = [0u8; 64];
    let mut resp_ikm = [0u8; 64];
    ml_kem_then_x25519_secret_input(&init_ml_ss, &init_x_ss, &mut init_ikm);
    ml_kem_then_x25519_secret_input(&resp_ml_ss, &resp_x_ss, &mut resp_ikm);
    assert_eq!(init_ikm, resp_ikm);

    state = transition(state, HandshakeState::HandshakeKeys).unwrap();
    let mut t = Transcript::new();
    t.append(b"init_share", &init_wire).unwrap();
    t.append(b"resp_share", &resp_wire).unwrap();
    let t_digest = t.digest();

    let mut init_session_key = [0u8; AEAD_KEY_LEN];
    let mut resp_session_key = [0u8; AEAD_KEY_LEN];
    hybrid_shared_secret(&init_ml_ss, &init_x_ss, &t_digest.0, &mut init_session_key).unwrap();
    hybrid_shared_secret(&resp_ml_ss, &resp_x_ss, &t_digest.0, &mut resp_session_key).unwrap();
    assert_eq!(init_session_key, resp_session_key);

    // Advance through Proofs -> Finished -> Traffic
    state = transition(state, HandshakeState::Proofs).unwrap();
    assert!(!application_data_allowed(state));
    state = transition(state, HandshakeState::Finished).unwrap();
    assert!(!application_data_allowed(state));
    state = transition(state, HandshakeState::Traffic).unwrap();
    assert!(application_data_allowed(state));

    // Exchange encrypted application message in epoch 0
    let nonce0 = [0x01u8; AEAD_NONCE_LEN];
    let mut msg0 = *b"epoch-0-traffic-frame";
    let mut tag0 = [0u8; AEAD_TAG_LEN];
    encrypt_in_place(&init_session_key, &nonce0, qsession_domain(), &mut msg0, &mut tag0).unwrap();
    let mut rx0 = msg0;
    decrypt_in_place(&resp_session_key, &nonce0, qsession_domain(), &mut rx0, &tag0).unwrap();
    assert_eq!(&rx0, b"epoch-0-traffic-frame");

    // Ratchet / rekey session keys and verify forward-secrecy separation
    let (init_ratchet_key, resp_ratchet_key) = (
        pq_handshake::ratchet_traffic_key(&init_session_key, &t_digest.0, 1).unwrap(),
        pq_handshake::ratchet_traffic_key(&resp_session_key, &t_digest.0, 1).unwrap(),
    );
    assert_eq!(init_ratchet_key, resp_ratchet_key);
    assert_ne!(init_ratchet_key, init_session_key);

    let nonce1 = [0x02u8; AEAD_NONCE_LEN];
    let mut msg1 = *b"epoch-1-ratchet-frame";
    let mut tag1 = [0u8; AEAD_TAG_LEN];
    encrypt_in_place(&init_ratchet_key, &nonce1, qsession_domain(), &mut msg1, &mut tag1).unwrap();
    let mut rx1 = msg1;
    decrypt_in_place(&resp_ratchet_key, &nonce1, qsession_domain(), &mut rx1, &tag1).unwrap();
    assert_eq!(&rx1, b"epoch-1-ratchet-frame");

    // Pre-ratchet key MUST NOT decrypt post-ratchet frame
    let mut stale_attempt = msg1;
    assert_eq!(
        decrypt_in_place(&init_session_key, &nonce1, qsession_domain(), &mut stale_attempt, &tag1),
        Err(CryptoError::CryptoFailure)
    );

    // Negative: skip to Traffic from Idle fails with Downgrade
    assert_eq!(
        transition(HandshakeState::Idle, HandshakeState::Traffic),
        Err(CryptoError::Downgrade)
    );
}

// ---------------------------------------------------------------------------
// 4. F4 x F6: X-Wing & ML-KEM-1024 inside hpke_pq -> object_stream::wrap
// ---------------------------------------------------------------------------
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn t3_04_f4_x_f6_hybrid_kem_hpke_pq_into_object_stream_wrap() {
    use qualia_core_db::crypto::network::object_stream::{
        ObjectScope, open_leaf_raw, seal_leaf_raw,
    };

    // Recipient A (X-Wing Base mode) and Recipient B (ML-KEM-1024 Auth mode)
    let (rec_a_sk, rec_a_pk) =
        hpke_pq::keygen_from_seed(hpke_pq::HpkeKem::XWing, &det_seed(0x0401)).unwrap();
    let (rec_b_sk, rec_b_pk) =
        hpke_pq::keygen_from_seed(hpke_pq::HpkeKem::MlKem1024, &det_seed(0x0402)).unwrap();
    let (sender_sk, sender_pk) =
        hpke_pq::keygen_from_seed(hpke_pq::HpkeKem::MlKem1024, &det_seed(0x0403)).unwrap();
    let (uninvited_sk, _uninvited_pk) =
        hpke_pq::keygen_from_seed(hpke_pq::HpkeKem::XWing, &det_seed(0x0404)).unwrap();

    let master_key = det_seed(0x0405);
    let info = b"qbdl:object_stream:wrap:v1";
    let aad = b"asset:hmc-10d:v2";

    // Seal master key for Recipient A (X-Wing Base) and Recipient B (ML-KEM-1024 Auth)
    let (enc_a, ct_a) = hpke_pq::seal(
        hpke_pq::HpkeKem::XWing,
        hpke_pq::HpkeKdf::HkdfSha384,
        hpke_pq::HpkeAead::ChaCha20Poly1305,
        &rec_a_pk,
        info,
        aad,
        &master_key,
    )
    .unwrap();

    let (enc_b, ct_b) = hpke_pq::seal_auth(
        hpke_pq::HpkeKem::MlKem1024,
        hpke_pq::HpkeKdf::HkdfSha384,
        hpke_pq::HpkeAead::Aes256Gcm,
        &rec_b_pk,
        &sender_sk,
        info,
        aad,
        &master_key,
    )
    .unwrap();

    // Unwrap master key for both authorized recipients
    let unwrapped_a = hpke_pq::open(
        hpke_pq::HpkeKem::XWing,
        hpke_pq::HpkeKdf::HkdfSha384,
        hpke_pq::HpkeAead::ChaCha20Poly1305,
        &rec_a_sk,
        &enc_a,
        info,
        aad,
        &ct_a,
    )
    .unwrap();
    assert_eq!(unwrapped_a.as_slice(), &master_key);

    let unwrapped_b = hpke_pq::open_auth(
        hpke_pq::HpkeKem::MlKem1024,
        hpke_pq::HpkeKdf::HkdfSha384,
        hpke_pq::HpkeAead::Aes256Gcm,
        &rec_b_sk,
        &sender_pk,
        &enc_b,
        info,
        aad,
        &ct_b,
    )
    .unwrap();
    assert_eq!(unwrapped_b.as_slice(), &master_key);

    // Seal & open an object_stream leaf using the wrapped master key
    let scope = ObjectScope::new(StrongDigest([0x44; 48]), 1, 1, 1, 64).unwrap();
    let mut leaf_buf = det_bytes(0x0406, 64);
    let expected_plain = leaf_buf.clone();
    let mut tag = [0u8; 16];
    seal_leaf_raw(&master_key, scope, 0, &mut leaf_buf, &mut tag).unwrap();

    let mut opened_key = [0u8; 32];
    opened_key.copy_from_slice(&unwrapped_b);
    open_leaf_raw(&opened_key, scope, 0, &mut leaf_buf, &tag).unwrap();
    assert_eq!(leaf_buf, expected_plain);

    // Negative: uninvited recipient fails HPKE open
    assert!(hpke_pq::open(
        hpke_pq::HpkeKem::XWing,
        hpke_pq::HpkeKdf::HkdfSha384,
        hpke_pq::HpkeAead::ChaCha20Poly1305,
        &uninvited_sk,
        &enc_a,
        info,
        aad,
        &ct_a,
    )
    .is_err());

    // Negative: Auth mode with wrong sender PK fails closed
    assert!(hpke_pq::open_auth(
        hpke_pq::HpkeKem::MlKem1024,
        hpke_pq::HpkeKdf::HkdfSha384,
        hpke_pq::HpkeAead::Aes256Gcm,
        &rec_b_sk,
        &rec_b_pk,
        &enc_b,
        info,
        aad,
        &ct_b,
    )
    .is_err());
}

// ---------------------------------------------------------------------------
// 5. F1 x F8: Dual-KEM Defense-in-Depth (ML-KEM-1024 + HQC-256)
// ---------------------------------------------------------------------------
#[cfg(feature = "pqc-hqc")]
#[test]
fn t3_05_f1_x_f8_dual_kem_mlkem_plus_hqc_defense_in_depth() {
    use qualia_core_db::crypto::network::hqc_kem::{HqcCiphertext, HqcSecretKey, HqcVariant};

    let (ml_sk, ml_pk) = kem_keygen_from_seed(
        MlKemVariant::MlKem1024,
        &det_seed(0x0501),
        &det_seed(0x0502),
    )
    .unwrap();
    let (hqc_sk, hqc_pk) = HqcSecretKey::generate(HqcVariant::Hqc256).unwrap();
    assert_redacted_debug(&format!("{hqc_sk:?}"), hqc_sk.as_bytes());

    let (ml_ss_enc, ml_ct) = kem_encapsulate_deterministic(
        MlKemVariant::MlKem1024,
        &ml_pk,
        &det_seed(0x0503),
    )
    .unwrap();
    let (hqc_ct, hqc_ss_enc) = hqc_pk.encapsulate().unwrap();

    let ml_ss_dec = qualia_core_db::crypto::network::kem::decapsulate_for(&ml_sk, &ml_ct).unwrap();
    let hqc_ss_dec = hqc_sk.decapsulate(&hqc_ct).unwrap();
    assert_eq!(ml_ss_enc.as_bytes(), ml_ss_dec.as_bytes());
    assert_eq!(hqc_ss_enc.as_bytes(), hqc_ss_dec.as_bytes());

    // Combine lattice + code-based secrets with HKDF-SHA-384 (never XOR)
    let combine = |ml: &[u8], hqc: &[u8]| -> [u8; 32] {
        let mut ikm = Vec::with_capacity(ml.len() + hqc.len());
        ikm.extend_from_slice(ml);
        ikm.extend_from_slice(hqc);
        let mut out = [0u8; 32];
        hkdf_sha384(Some(b"qualia:dual-kem:v1"), &ikm, b"mlkem1024+hqc256", &mut out).unwrap();
        out
    };

    let key_enc = combine(ml_ss_enc.as_bytes(), hqc_ss_enc.as_bytes());
    let key_dec = combine(ml_ss_dec.as_bytes(), hqc_ss_dec.as_bytes());
    assert_eq!(key_enc, key_dec);
    assert_ne!(key_enc.as_slice(), ml_ss_enc.as_bytes());
    assert_ne!(key_enc.as_slice(), hqc_ss_enc.as_bytes());

    // Encrypt payload with combined key
    let nonce = [0x55u8; AEAD_NONCE_LEN];
    let mut ct = *b"defense-in-depth-mlkem-hqc-payload";
    let mut tag = [0u8; AEAD_TAG_LEN];
    encrypt_in_place(&key_enc, &nonce, b"dual-kem", &mut ct, &mut tag).unwrap();

    // Negative: tampering HQC ciphertext invalidates combined key and fails AEAD
    let mut bad_hqc_bytes = hqc_ct.as_bytes().to_vec();
    bad_hqc_bytes[12] ^= 0xFF;
    if let Ok(bad_hqc_ct) = HqcCiphertext::from_bytes(HqcVariant::Hqc256, &bad_hqc_bytes) {
        if let Ok(bad_hqc_ss) = hqc_sk.decapsulate(&bad_hqc_ct) {
            let bad_key = combine(ml_ss_dec.as_bytes(), bad_hqc_ss.as_bytes());
            let mut rx = ct;
            assert!(decrypt_in_place(&bad_key, &nonce, b"dual-kem", &mut rx, &tag).is_err());
        }
    }
}

// ---------------------------------------------------------------------------
// 6. F2 x F10: ML-DSA-44/65/87 & QECP-87 -> COSE + W3C DI QecpHybridSignature2026
// ---------------------------------------------------------------------------
#[test]
fn t3_06_f2_x_f10_mldsa_qecp87_cose_and_w3c_di_cbor_ld() {
    use qualia_core_db::identity::credentials::{PqDataIntegrityRuntime, PqProofSuite};

    // 1. Verify ML-DSA-44/65/87 COSE algorithm registration & round-trip
    let (sk44, pk44) =
        cose::PqCoseSign1::keygen_from_seed(cose::PqCoseAlg::MlDsa44, &det_seed(0x0601)).unwrap();
    let (_sk87_cose, pk87_cose) =
        cose::PqCoseSign1::keygen_from_seed(cose::PqCoseAlg::MlDsa87, &det_seed(0x0603)).unwrap();

    let payload = b"cose-cbor-ld-publication-payload";
    let cose44 = cose::PqCoseSign1::sign(cose::PqCoseAlg::MlDsa44, &sk44, payload, b"ctx").unwrap();
    let verified = cose::PqCoseSign1::verify(&cose44, &pk44, b"ctx").unwrap();
    assert_eq!(verified.alg, cose::PqCoseAlg::MlDsa44);
    assert_eq!(verified.payload, payload);
    // Cross-algorithm mismatch must fail closed
    assert!(cose::PqCoseSign1::verify(&cose44, &pk87_cose, b"ctx").is_err());

    // 2. W3C Data Integrity QecpHybridSignature2026 over deterministic CBOR-LD
    let mut subject = HashMap::new();
    subject.insert("id".to_string(), "did:webizen:agent:alice".to_string());
    subject.insert("role".to_string(), "steward".to_string());
    let cred = Credential {
        context: vec!["https://www.w3.org/ns/credentials/v2".to_string()],
        id: "urn:uuid:qecp-di-2026-01".to_string(),
        types: vec!["VerifiableCredential".to_string()],
        issuer: "did:webizen:agent:issuer".to_string(),
        issuance_date: "2026-12-06T00:00:00Z".to_string(),
        credential_subject: subject,
        proof: None,
    };

    let cbor_codec = qualia_core_db::identity::credentials::codecs::CborLdCodec;
    let cbor_a = cbor_codec.encode(&cred).unwrap();
    let cbor_b = cbor_codec.encode(&cred).unwrap();
    assert_eq!(cbor_a, cbor_b, "deterministic CBOR-LD encoding must be canonical");

    let rt = PqDataIntegrityRuntime::from_seed(
        PqProofSuite::QecpHybridSignature2026,
        &det_seed(0x0602),
    )
    .unwrap();
    let signed_vc = rt
        .issue(cred, Some("did:webizen:agent:issuer#qecp87"))
        .unwrap();
    assert_eq!(
        signed_vc.proof.as_ref().unwrap().proof_type,
        "QecpHybridSignature2026"
    );
    assert!(rt.verify_credential(&signed_vc).unwrap());

    // Negative: tampering credential subject fails W3C DI verification
    let mut tampered_vc = signed_vc;
    tampered_vc
        .credential_subject
        .insert("role".to_string(), "admin".to_string());
    assert!(rt.verify_credential(&tampered_vc).is_err());

    // Negative: classical-only COSE algorithm ID (-8 EdDSA, -7 ES256) fails closed
    assert!(cose::PqCoseAlg::from_cose_alg_id(-8).is_err());
    assert!(cose::PqCoseAlg::from_cose_alg_id(-7).is_err());
}

// ---------------------------------------------------------------------------
// 7. F3 x F10: SLH-DSA ArchivalRootProfile -> SlhDsaArchivalSignature2026 + .qar/.q42
// ---------------------------------------------------------------------------
#[test]
fn t3_07_f3_x_f10_slh_dsa_archival_vc_and_qar_q42_seal() {
    let (slh_sk, slh_pk) = qualia_core_db::crypto::network::slh_dsa::keygen_from_master_seed(
        SlhDsaVariant::Sha2_256s,
        &det_seed(0x0701),
    )
    .unwrap();

    let mut subject = HashMap::new();
    subject.insert("archiveId".to_string(), "urn:qualia:qar:2026-001".to_string());
    subject.insert("digest".to_string(), super::hex_encode(&det_seed(0x0702)));
    let vc = Credential {
        context: vec!["https://www.w3.org/ns/credentials/v2".to_string()],
        id: "urn:uuid:slh-archival-001".to_string(),
        types: vec!["VerifiableCredential".to_string(), "ArchivalSeal".to_string()],
        issuer: "did:webizen:agent:archivist".to_string(),
        issuance_date: "2026-12-06T00:00:00Z".to_string(),
        credential_subject: subject,
        proof: None,
    };

    let signed_vc = qualia_core_db::identity::credentials::sign_slh_dsa_archival_2026(
        &vc,
        &slh_sk,
        "did:webizen:agent:archivist#slh-256s",
    )
    .unwrap();
    assert_eq!(
        signed_vc.proof.as_ref().unwrap().proof_type,
        "SlhDsaArchivalSignature2026"
    );

    let cbor_codec = qualia_core_db::identity::credentials::codecs::CborLdCodec;
    let vc_bytes = cbor_codec.encode(&signed_vc).unwrap();

    // Seal inside ProvenanceSidecar (.qar / .10d archival container section)
    let source_bytes = det_bytes(0x0703, 512);
    let sidecar = ProvenanceSidecar::new(
        source_bytes,
        "application/vnd.qualia.q42",
        "CC-BY-NC-ND-4.0",
    )
    .with_vc(vc_bytes)
    .with_metadata(b"{\"archival\":\"slh-dsa-sha2-256s\"}".to_vec(), 1_765_000_020, det_seed(0x0704));

    let mut encoded = vec![0u8; provenance_encoded_len(&sidecar)];
    encode_provenance_section(&sidecar, &mut encoded).unwrap();
    let decoded = decode_provenance_section(&encoded).unwrap();
    assert!(validate_provenance(&decoded).is_ok());

    let extracted_vc = cbor_codec.decode(decoded.vc().unwrap()).unwrap();
    assert!(qualia_core_db::identity::credentials::verify_slh_dsa_archival_2026(&extracted_vc, &slh_pk).unwrap());

    // Negative: wrong variant / key rejects extracted archival VC
    let (_wrong_sk, wrong_pk) = qualia_core_db::crypto::network::slh_dsa::keygen_from_master_seed(
        SlhDsaVariant::Shake256f,
        &det_seed(0x0705),
    )
    .unwrap();
    assert!(
        qualia_core_db::identity::credentials::verify_slh_dsa_archival_2026(&extracted_vc, &wrong_pk)
            .is_err()
    );

    // Negative: stripped licence fails validate_provenance
    let mut stripped = sidecar;
    stripped.licence.clear();
    let mut bad_enc = vec![0u8; provenance_encoded_len(&stripped)];
    encode_provenance_section(&stripped, &mut bad_enc).unwrap();
    let bad_view = decode_provenance_section(&bad_enc).unwrap();
    assert!(validate_provenance(&bad_view).is_err());
}

// ---------------------------------------------------------------------------
// 8. F2/F3 x F11: Threshold Shares + ProviderGrant -> SuspendedTransactionQueue
// ---------------------------------------------------------------------------
#[test]
fn t3_08_f2_f3_x_f11_threshold_shares_provider_grant_to_crdt_wakeup() {
    use qualia_core_db::crypto::network::key_provider::SoftwareBackend;

    let agreement_id = 0xDEAD_BEEF_1234_5678u64;
    let grant = ProviderGrant {
        epoch: KeyEpoch {
            purpose: KeyPurpose::ControllerSign,
            epoch: 3,
            controller: 42,
        },
        cell_epoch: 1,
        authority_generation: 9,
        deadline_unix: 2_000_000_000,
        revoked: false,
    };
    assert!(grant
        .authorize(KeyPurpose::ControllerSign, 42, 1_765_000_000, 9)
        .is_ok());
    assert_eq!(
        grant.authorize(KeyPurpose::RouteUpdate, 42, 1_765_000_000, 9),
        Err(CryptoError::Unauthorized)
    );

    // 2-of-3 threshold custody setup over QECP / ML-DSA
    let policy = threshold_pq::ThresholdCustodyPolicy::new(2, 3, 1).unwrap();
    let (group_pk, shares) =
        threshold_pq::ThresholdDealer::deal_from_seed(&policy, &det_seed(0x0801)).unwrap();

    let mut queue = SuspendedTransactionQueue::new();
    let tx = SuspendedTransaction {
        agreement_id,
        threshold: 2,
        collected_signatures: 0,
        registers: [None; 16],
        bytecode_buffer: [None; 64],
        yielded_op: None,
        suspended_quin: make_test_quin(1, 2, 3, agreement_id, 0),
    };
    queue.push(tx).unwrap();

    let payload = agreement_id.to_be_bytes();
    let ctx = b"t3-08-ratify";
    let sig1 = SoftwareBackend::sign_threshold_share(
        &grant,
        &shares[0],
        &payload,
        ctx,
        1_765_000_000,
        42,
        9,
    )
    .unwrap();
    let sig2 = SoftwareBackend::sign_threshold_share(
        &grant,
        &shares[1],
        &payload,
        ctx,
        1_765_000_000,
        42,
        9,
    )
    .unwrap();

    // Feed token 1 to CRDT queue -> still suspended (1 < 2)
    let token1 = sig1.to_consensus_quin(agreement_id);
    assert!(
        queue
            .apply_pq_consensus_token(&group_pk, &policy, ctx, &token1, &sig1)
            .unwrap()
            .is_none()
    );

    // Duplicate signer ID MUST fail closed
    assert!(
        queue
            .apply_pq_consensus_token(&group_pk, &policy, ctx, &token1, &sig1)
            .is_err()
    );

    // Second distinct guardian completes 2-of-3 quorum -> wakes suspended transaction
    assert!(group_pk.verify_quorum(&policy, &payload, ctx, &[sig1, sig2.clone()]).is_ok());
    let token2 = sig2.to_consensus_quin(agreement_id);
    let woken = queue
        .apply_pq_consensus_token(&group_pk, &policy, ctx, &token2, &sig2)
        .unwrap()
        .expect("2-of-3 threshold ratification must wake SuspendedTransaction");
    assert_eq!(woken.agreement_id, agreement_id);
    assert_eq!(woken.collected_signatures, 2);

    // Negative: expired grant cannot produce a partial share
    let expired_grant = ProviderGrant {
        deadline_unix: 100,
        ..grant
    };
    assert!(
        SoftwareBackend::sign_threshold_share(
            &expired_grant,
            &shares[2],
            &payload,
            ctx,
            1_765_000_000,
            42,
            9,
        )
        .is_err()
    );
}

// ---------------------------------------------------------------------------
// 9. F10 x F11: Threshold-Signed DelegatedAccess / COSE Checked by CrdtResolver
// ---------------------------------------------------------------------------
#[test]
fn t3_09_f10_x_f11_threshold_delegated_access_and_cose_ratification() {
    use qualia_core_db::crypto::network::key_provider::SoftwareBackend;

    let policy = threshold_pq::ThresholdCustodyPolicy::new(2, 3, 1).unwrap();
    let (group_pk, shares) =
        threshold_pq::ThresholdDealer::deal_from_seed(&policy, &det_seed(0x0901)).unwrap();
    let grant = ProviderGrant {
        epoch: KeyEpoch {
            purpose: KeyPurpose::ControllerSign,
            epoch: 1,
            controller: 7,
        },
        cell_epoch: 1,
        authority_generation: 1,
        deadline_unix: 2_000_000_000,
        revoked: false,
    };

    let principal_did = det_seed(0x0902);
    let delegate_did = det_seed(0x0903);
    let target_context = 0x5555_6666u64;
    let expires = 1_800_000_000u64;

    let mut ratification_msg = Vec::new();
    ratification_msg.extend_from_slice(&principal_did);
    ratification_msg.extend_from_slice(&delegate_did);
    ratification_msg.extend_from_slice(&target_context.to_le_bytes());
    ratification_msg.extend_from_slice(&expires.to_le_bytes());

    let ctx = b"t3-09-delegation";
    let s0 = SoftwareBackend::sign_threshold_share(
        &grant,
        &shares[0],
        &ratification_msg,
        ctx,
        1_765_000_000,
        7,
        1,
    )
    .unwrap();
    let s2 = SoftwareBackend::sign_threshold_share(
        &grant,
        &shares[2],
        &ratification_msg,
        ctx,
        1_765_000_000,
        7,
        1,
    )
    .unwrap();
    assert!(group_pk.verify_quorum(&policy, &ratification_msg, ctx, &[s0, s2]).is_ok());

    // Seal ratification inside PQ COSE_Sign1 (QECP-87)
    let (cose_sk, cose_pk) =
        cose::PqCoseSign1::keygen_from_seed(cose::PqCoseAlg::Qecp87, &det_seed(0x0904)).unwrap();
    let cose_ratification =
        cose::PqCoseSign1::sign(cose::PqCoseAlg::Qecp87, &cose_sk, &ratification_msg, ctx).unwrap();
    assert!(cose::PqCoseSign1::verify(&cose_ratification, &cose_pk, ctx).is_ok());

    // Bind digest into DelegatedAccess checked by CrdtResolver::verify_delegation
    let proof_digest = sha384(&cose_ratification);
    let mut proof64 = [0u8; 64];
    proof64[..48].copy_from_slice(&proof_digest.0);

    let access = DelegatedAccess {
        principal_did,
        delegate_did,
        context_bound: target_context,
        expiration_timestamp: expires,
        cryptographic_proof: proof64,
    };

    assert!(CrdtResolver::verify_delegation(&access, target_context, 1_765_000_000));
    // Negative: expired timestamp or out-of-bounds context fails closed
    assert!(!CrdtResolver::verify_delegation(&access, target_context, expires + 1));
    assert!(!CrdtResolver::verify_delegation(&access, target_context + 1, 1_765_000_000));

    // Negative: tampered COSE ratification envelope fails verification
    let mut bad_cose = cose_ratification;
    let last = bad_cose.len() - 1;
    bad_cose[last] ^= 0x01;
    assert!(cose::PqCoseSign1::verify(&bad_cose, &cose_pk, ctx).is_err());
}

// ---------------------------------------------------------------------------
// 10. F2/F3 x F12: ML-DSA-87/SLH-DSA PQ Selective Disclosure + Preserved BBS+
// ---------------------------------------------------------------------------
#[test]
fn t3_10_f2_f3_x_f12_pq_sd_merkle_cbor_nquin_and_preserved_bbs_plus() {
    use std::collections::BTreeMap;

    let mut claims = BTreeMap::new();
    claims.insert("subject".to_string(), "did:webizen:agent:bob".to_string());
    claims.insert("clearance".to_string(), "RESTRICTED".to_string());
    claims.insert("jurisdiction".to_string(), "AU".to_string());
    claims.insert("secret_quota".to_string(), "9999".to_string());

    // Sign with ML-DSA-87
    let issuer = pq_sd::SdCborLdIssuer::from_seed(pq_sd::PqSdAlg::MlDsa87, &det_seed(0x0A01)).unwrap();
    let ml_pk = issuer.public_key();
    let sd_doc = issuer.issue("did:webizen:issuer", "urn:sd:t3-10", &claims).unwrap();

    // Holder discloses only ("subject", "jurisdiction")
    let presentation = sd_doc.disclose(&["subject", "jurisdiction"], b"nonce-t3-10").unwrap();
    assert!(presentation.verify(&ml_pk, b"nonce-t3-10").is_ok());

    // Pack into 48-byte SD-NQuin handle
    let pres_wire = presentation.to_cbor_ld_bytes().unwrap();
    let sd_handle = pq_sd::SdNQuin::new(10, *blake3::hash(&pres_wire).as_bytes(), 0b0101, 1_765_000_000);
    let sd_quin = sd_handle.to_nquin(0x4001);
    assert_eq!(std::mem::size_of::<NQuin>(), 48);
    assert!(sd_quin.verify_ecc_parity());

    // Also sign Merkle root with SLH-DSA archival profile
    let slh_issuer =
        pq_sd::SdCborLdIssuer::from_seed(pq_sd::PqSdAlg::SlhDsaSha2_256s, &det_seed(0x0A03)).unwrap();
    let slh_pk = slh_issuer.public_key();
    let sd_slh = slh_issuer.issue("did:webizen:issuer", "urn:sd:t3-10-slh", &claims).unwrap();
    let slh_pres = sd_slh.disclose(&["clearance"], b"nonce-slh").unwrap();
    assert!(slh_pres.verify(&slh_pk, b"nonce-slh").is_ok());

    // Negative: disclosing unknown key or tampering disclosed value fails closed
    assert!(sd_doc.disclose(&["nonexistent_claim"], b"nonce-t3-10").is_err());
    let mut tampered_pres = presentation;
    tampered_pres.set_disclosed_claim_for_test("subject", "did:webizen:agent:mallory");
    assert!(tampered_pres.verify(&ml_pk, b"nonce-t3-10").is_err());

    // Preserved BBS+ selective disclosure side-by-side under zk-culling
    #[cfg(feature = "zk-culling")]
    {
        use qualia_core_db::crypto::bbs_plus::{
            PublicGenerators, create_proof, generate_keypair, message_to_fr, sign, verify_proof,
        };
        let (bbs_sk, bbs_pk) = generate_keypair();
        let gens = PublicGenerators::derive(claims.len()).unwrap();
        let msgs: Vec<_> = claims
            .iter()
            .map(|(k, v)| message_to_fr(format!("{k}:{v}").as_bytes()))
            .collect();
        let bbs_sig = sign(&bbs_sk, &gens, &msgs).unwrap();
        let disclosed = [0usize, 2usize];
        let bbs_proof =
            create_proof(&bbs_pk, &gens, &bbs_sig, &msgs, &disclosed, b"nonce-t3-10").unwrap();
        let disclosed_pairs = [(0usize, msgs[0]), (2usize, msgs[2])];
        assert_eq!(
            verify_proof(
                &bbs_pk,
                &gens,
                &bbs_proof,
                &disclosed_pairs,
                claims.len(),
                b"nonce-t3-10"
            ),
            Ok(true)
        );
    }
}

// ---------------------------------------------------------------------------
// 11. F12 x F14: Shared ZkBackend Trait (zk_pq & zk_culling Groth16) on NQuin
// ---------------------------------------------------------------------------
#[test]
fn t3_11_f12_x_f14_shared_zk_backend_culling_groth16_and_zk_pq() {
    let quins = [
        make_test_quin(1, 10, 100, (NQuin::SENSITIVITY_PUBLIC as u64) << 56, 0),
        make_test_quin(2, 10, 200, (NQuin::SENSITIVITY_RESTRICTED as u64) << 56, 0),
        make_test_quin(3, 10, 300, (NQuin::SENSITIVITY_CLASSIFIED as u64) << 56, 0),
    ];

    // Transparent PQ ZK backend implementing shared ZkBackend/ZkProver/ZkVerifier
    fn check_shared_zk_backend<B: ZkBackend + ZkProver + ZkVerifier>(
        backend: &B,
        pk: &B::ProvingKey,
        vk: &B::VerifyingKey,
        statement: &B::Statement,
        witness: &B::Witness,
    ) -> B::Proof {
        let proof = backend.prove(pk, witness, statement).unwrap();
        assert!(backend.verify(vk, statement, &proof).unwrap());
        proof
    }
    let pq_backend = zk_pq::PqZkBackend::new_deterministic(det_seed(0x0B00));
    let (pq_pk, pq_vk) = pq_backend.setup_params().unwrap();
    let leaf = zk_pq::PqDeonticWitness::leaf_commitment(
        1,
        2,
        3,
        NQuin::SENSITIVITY_RESTRICTED,
        100,
        900,
    );
    let (root, mp) = zk_pq::PqZkBackend::build_policy_merkle(&[leaf], 0).unwrap();
    let statement = zk_pq::PqDeonticStatement {
        policy_root: root,
        current_time: 500,
        required_sensitivity: NQuin::SENSITIVITY_RESTRICTED,
    };
    let witness = zk_pq::PqDeonticWitness::new(
        1,
        2,
        3,
        NQuin::SENSITIVITY_RESTRICTED,
        100,
        900,
        mp.clone(),
    );
    let pq_proof = check_shared_zk_backend(&pq_backend, &pq_pk, &pq_vk, &statement, &witness);

    let mut out_pq = [NQuin::default(); 4];
    let written = pq_backend
        .cull_quins_with_proof_zero_heap(
            &pq_proof,
            &root,
            500,
            NQuin::SENSITIVITY_RESTRICTED,
            &quins,
            &mut out_pq,
        )
        .unwrap();
    assert_eq!(written, 2, "only PUBLIC and RESTRICTED NQuins should pass");
    assert_eq!(out_pq[0].subject, 1);
    assert_eq!(out_pq[1].subject, 2);

    // Negative: false statement (clearance < required) is unprovable
    let low_witness = zk_pq::PqDeonticWitness::new(
        1,
        2,
        3,
        NQuin::SENSITIVITY_PUBLIC,
        100,
        900,
        mp,
    );
    assert!(pq_backend.prove(&pq_pk, &low_witness, &statement).is_err());

    // Negative: tampered proof leaves output buffer untouched
    let mut bad_proof = pq_proof;
    bad_proof[0] ^= 0xFF;
    let sentinel_quin = make_test_quin(99, 99, 99, 0, 0);
    let mut untouched = [sentinel_quin; 4];
    assert!(pq_backend
        .cull_quins_with_proof_zero_heap(
            &bad_proof,
            &root,
            500,
            NQuin::SENSITIVITY_RESTRICTED,
            &quins,
            &mut untouched,
        )
        .is_err());
    assert_eq!(untouched[0].subject, 99);

    // Preserved Groth16 zk_culling implementing the same shared ZkBackend parity
    #[cfg(feature = "zk-culling")]
    {
        use ark_bls12_381::Fr;
        use qualia_core_db::crypto::zk_culling::{
            DeonticAccessWitness, DeonticCrs, PolicyMerkleTree, compute_policy_leaf,
            cull_quins_with_zk_proof, prove_access,
        };
        let crs = DeonticCrs::generate().unwrap();
        let leaf = compute_policy_leaf(
            Fr::from(1u64),
            Fr::from(2u64),
            Fr::from(3u64),
            NQuin::SENSITIVITY_RESTRICTED as u64,
            100,
            900,
        );
        let tree = PolicyMerkleTree::new(&[leaf]);
        let mp = tree.proof(0).unwrap();
        let w = DeonticAccessWitness::from_merkle_proof(
            Fr::from(1u64),
            Fr::from(2u64),
            Fr::from(3u64),
            NQuin::SENSITIVITY_RESTRICTED as u64,
            100,
            900,
            &mp,
        );
        let g16_proof = prove_access(&crs.pk, &w, tree.root(), 500, NQuin::SENSITIVITY_RESTRICTED as u64).unwrap();
        let verifier = crs.verifier();
        let mut out_g16 = [NQuin::default(); 4];
        let n_g16 = cull_quins_with_zk_proof(
            &verifier,
            &g16_proof,
            tree.root(),
            500,
            NQuin::SENSITIVITY_RESTRICTED,
            &quins,
            &mut out_g16,
        )
        .unwrap();
        assert_eq!(n_g16, 2);
    }
}

// ---------------------------------------------------------------------------
// 12. F5 x F13: CRY-02.12 Vectors + Malformed Share / Downgrade Injection
// ---------------------------------------------------------------------------
#[test]
fn t3_12_f5_x_f13_cry02_12_vectors_and_malformed_handshake_injection() {
    assert!(fail_closed_on_malformed());

    // Reproduce frozen CRY-02.12 transcript vector
    let mut t = Transcript::new();
    t.append(b"suite", b"qpr-pq-1").unwrap();
    t.append(b"role", b"initiator").unwrap();
    let expected_transcript = hex_decode(
        "ee2f945dd01bbc31ae228d7c290e6e0af0565c340e9ce9aee937134108e830b1735ea4b105926b219c1ffbec2b448af5",
    );
    assert_eq!(t.digest().0.as_slice(), expected_transcript.as_slice());

    // Reproduce frozen CRY-02.12 hybrid I2R secret vector
    let kem_ss = [0x11u8; 32];
    let x_ss = [0x22u8; 32];
    let mut hybrid_out = [0u8; 32];
    hybrid_shared_secret(&kem_ss, &x_ss, b"qpr-pq-1/qlink/i2r", &mut hybrid_out).unwrap();
    let expected_hybrid = hex_decode(
        "e4c3fcd4ce69a212c883d7114078ce410751cf110fb37d61ee618df833e1bea5",
    );
    assert_eq!(hybrid_out.as_slice(), expected_hybrid.as_slice());

    // Live malformed injection checks against pq_handshake + malformed classifiers
    assert_eq!(reject_truncated(INITIATOR_SHARE_WIRE_LEN - 1, INITIATOR_SHARE_WIRE_LEN), Err(CryptoError::Truncated));
    assert_eq!(reject_noncanonical_share(INITIATOR_SHARE_WIRE_LEN + 1, INITIATOR_SHARE_WIRE_LEN), Err(CryptoError::Malformed));
    assert_eq!(reject_unknown_critical(1), Err(CryptoError::CriticalExtension));
    assert_eq!(reject_all_zero_dh(&[0u8; 32]), Err(CryptoError::CryptoFailure));
    assert_eq!(reject_malformed_kem_ct(ML_KEM_768_CT_LEN - 1), Err(CryptoError::Truncated));
    assert_eq!(reject_malformed_kem_ct(ML_KEM_768_CT_LEN + 1), Err(CryptoError::Malformed));
    assert_eq!(reject_reordered_flight(HandshakeState::Idle, HandshakeState::Traffic), Err(CryptoError::Downgrade));
    assert_eq!(reject_reordered_flight(HandshakeState::Proofs, HandshakeState::Reachability), Err(CryptoError::Unauthorized));

    let stripped = qualia_core_db::crypto::network::dual_sign::DualProof {
        mldsa_sig: [0x11; qualia_core_db::crypto::network::types::ML_DSA_65_SIG_LEN],
        ed25519_sig: [0u8; 64],
    };
    assert_eq!(reject_stripped_dual(&stripped), Err(CryptoError::Unauthorized));

    // Also verify HMAC-SHA-384 tag integrity
    let mut mac = [0u8; 48];
    hmac_sha384(&[0x42u8; 32], &expected_transcript, &mut mac).unwrap();
    assert_ne!(mac, [0u8; 48]);

    // External ACVP X-Wing & Wycheproof X25519 fail-closed check on native when vectors are available
    #[cfg(not(target_arch = "wasm32"))]
    if ensure_external_vectors_available() {
        let (prompt, expected) = load_acvp_pair("X-WING-keyGen-1.0");
        let seed_hex = prompt["testGroups"][0]["tests"][0]["seed"].as_str().unwrap();
        let pk_hex = expected["testGroups"][0]["tests"][0]["pk"].as_str().unwrap();
        let seed: [u8; 32] = hex_decode(seed_hex).try_into().unwrap();
        let (_sk, pk) = hybrid_kem::XWingSecretKey::from_seed(&seed).unwrap();
        assert_eq!(pk.as_bytes(), hex_decode(pk_hex).as_slice());

        let wp_x25519 = load_wycheproof("x25519_test.json");
        let sk_x = X25519Secret::from_bytes(det_seed(0x0C99));
        for group in wp_x25519["testGroups"].as_array().unwrap() {
            for tc in group["tests"].as_array().unwrap() {
                let flags = tc["flags"].as_array().unwrap();
                let is_weak = flags.iter().any(|f| {
                    matches!(f.as_str(), Some("LowOrderPublic") | Some("ZeroSharedSecret"))
                });
                if is_weak {
                    let pub_hex = tc["public"].as_str().unwrap();
                    let pub_bytes: [u8; 32] = hex_decode(pub_hex).try_into().unwrap();
                    assert_eq!(
                        sk_x.diffie_hellman(&pub_bytes),
                        Err(CryptoError::CryptoFailure),
                        "Wycheproof LowOrderPublic/ZeroSharedSecret must fail closed"
                    );
                    break;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 13. F1..F6 x F15: AlgorithmSpec + MinimaCache + PinAuthority CNSA 2.0 Gates
// ---------------------------------------------------------------------------
#[test]
fn t3_13_f1_to_f6_x_f15_cnsa2_policy_minima_and_pin_authority() {
    assert!(!single_algorithm_is_enough());
    assert!(!automatic_classical_retry());

    // CNSA 2.0 compliance & NIST security levels on AlgorithmSpec
    assert_eq!(AlgorithmSpec::ML_KEM_1024.nist_level(), NistSecurityLevel::L5);
    assert_eq!(AlgorithmSpec::ML_DSA_87.nist_level(), NistSecurityLevel::L5);
    assert!(AlgorithmSpec::ML_KEM_1024.cnsa_2_0_compliant());
    assert!(AlgorithmSpec::ML_DSA_87.cnsa_2_0_compliant());
    assert!(!AlgorithmSpec::X25519.cnsa_2_0_compliant());
    assert!(AlgorithmSpec::ML_KEM_1024.check(1568).is_ok());
    assert!(AlgorithmSpec::ML_KEM_1024.check(1567).is_err());

    // MinimaCache rejects classical, unknown, missing, and revoked offers
    let mut cache = MinimaCache::new();
    let minima = PeerMinima {
        peer: 1001,
        realm: 1,
        min_profile: PROFILE_QPR_PQ_1,
        revoked: false,
    };
    cache.insert(minima).unwrap();
    let loaded = cache.lookup(1001, 1).unwrap();
    assert_eq!(select_profile(&loaded, Some(PROFILE_QPR_PQ_1)), Ok(PROFILE_QPR_PQ_1));
    assert_eq!(select_profile(&loaded, Some(PROFILE_CLASSICAL)), Err(CryptoError::Downgrade));
    assert_eq!(select_profile(&loaded, None), Err(CryptoError::Malformed));
    assert_eq!(select_profile(&loaded, Some(42)), Err(CryptoError::UnknownProfile));

    // PinAuthority refuses classical DIDs while admitting valid PQ+classical LocalPin
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (ml_sk, ml_pk) = mldsa::keygen_from_seed(MlDsaVariant::MlDsa65, &det_seed(0x0D01));
        let ml_pk_arr: [u8; 1952] = ml_pk.as_bytes().try_into().unwrap();
        let ed_seed = det_seed(0x0D02);
        let ed_pk = ed25519_public_from_seed(&ed_seed);
        let keys = PairedPublicKeys {
            ml_dsa_65: &ml_pk_arr,
            ed25519: &ed_pk,
        };
        let key_ids = keys.key_ids();
        let (mut owner, admin): (PinAuthority, LocalBootstrap) =
            PinAuthority::new_local_bootstrap().unwrap();
        let cfg = PinConfig {
            principal: StrongDigest([0xAA; 48]),
            provider_epoch: KeyEpoch {
                purpose: KeyPurpose::ControllerSign,
                epoch: 1,
                controller: 99,
            },
            keys,
            purpose: b"publication",
            audience: b"reader",
            not_before_unix: 10,
            expires_unix: 100,
        };
        let handle = owner.install_pin(&admin, cfg, 20).unwrap();
        let digest = [0xBB; 48];
        let binding = Binding {
            descriptor_digest: &digest,
            key_ids,
            controller_epoch: 1,
            purpose: b"publication",
            audience: b"reader",
        };
        let mut ws = Workspace::new();
        let mut env = [0u8; cose::MAX_ENVELOPE_BYTES];
        let env_len = super::sign_pair_for_test(&binding, &ml_sk, &ed_seed, &mut env).unwrap();

        assert!(owner
            .verify_source(AuthoritySource::LocalPin(handle), &env[..env_len], &binding, 20, &mut ws)
            .is_ok());
        assert_eq!(
            owner
                .verify_source(
                    AuthoritySource::ClassicalDid(b"did:qi:classical"),
                    &env[..env_len],
                    &binding,
                    20,
                    &mut ws
                )
                .err(),
            Some(CryptoError::Unauthorized)
        );
        let _ = (COSE_ALG_ML_DSA_65, COSE_ALG_ED25519);
    }
}

// ---------------------------------------------------------------------------
// 14. F7 x F10/F15: FN-DSA-512/1024 Registered in AlgorithmSpec & Compact Sig
// ---------------------------------------------------------------------------
#[cfg(feature = "pqc-fndsa")]
#[test]
fn t3_14_f7_x_f10_f15_fndsa_compact_cose_and_algorithm_spec() {
    use qualia_core_db::crypto::network::fn_dsa::{FnDsaSecretKey, FnDsaSignature, FnDsaVariant};

    let (sk512, pk512) = FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa512, &det_seed(0x0E01)).unwrap();
    let (sk1024, pk1024) = FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa1024, &det_seed(0x0E02)).unwrap();
    assert_redacted_debug(&format!("{sk512:?}"), sk512.as_bytes());
    assert_redacted_debug(&format!("{sk1024:?}"), sk1024.as_bytes());

    assert_eq!(AlgorithmSpec::FN_DSA_512.nist_level(), NistSecurityLevel::L1);
    assert_eq!(AlgorithmSpec::FN_DSA_1024.nist_level(), NistSecurityLevel::L5);
    assert!(AlgorithmSpec::FN_DSA_512.check(pk512.as_bytes().len()).is_ok());
    assert!(AlgorithmSpec::FN_DSA_1024.check(pk1024.as_bytes().len()).is_ok());

    let msg = b"edge-telemetry-compact-attestation";
    let sig512 = sk512.sign(msg).unwrap();
    assert!(sig512.as_bytes().len() < 700, "FN-DSA-512 signature must stay compact");
    assert!(pk512.verify(msg, &sig512).is_ok());

    // Negative: cross-variant key & tampered signature fail closed
    assert!(pk1024.verify(msg, &sig512).is_err());
    let mut bad = sig512.as_bytes().to_vec();
    let tail = bad.len() - 1;
    bad[tail] ^= 0x40;
    if let Ok(bad_sig) = FnDsaSignature::from_bytes(FnDsaVariant::FnDsa512, &bad) {
        assert!(pk512.verify(msg, &bad_sig).is_err());
    }
}

// ---------------------------------------------------------------------------
// 15. F9 x F3/F15: Stateful HBS Root-of-Trust vs SLH-DSA Archival Lifecycle
// ---------------------------------------------------------------------------
#[cfg(feature = "pqc-stateful-hbs")]
#[test]
fn t3_15_f9_x_f3_f15_stateful_hbs_vs_slh_dsa_lifecycle() {
    use qualia_core_db::crypto::network::stateful_hbs::{
        MonotonicLeafStore, StatefulHbsSigner, StatefulHbsVariant,
    };

    struct BoundedMemStore {
        next: u64,
        max: u64,
    }
    impl MonotonicLeafStore for BoundedMemStore {
        fn current_index(&self) -> Result<u64, CryptoError> {
            Ok(self.next)
        }
        fn reserve_next_index(
            &mut self,
            expected_min_index: u64,
            max_leaves: u64,
        ) -> Result<u64, CryptoError> {
            if self.next < expected_min_index {
                return Err(CryptoError::StaleGeneration);
            }
            let effective_max = self.max.min(max_leaves);
            if self.next >= effective_max {
                return Err(CryptoError::BudgetExhausted);
            }
            let reserved = self.next;
            self.next += 1;
            Ok(reserved)
        }
    }

    // Small 4-leaf budget stateful HBS tree for .qap firmware root-of-trust
    let store = BoundedMemStore { next: 0, max: 4 };
    let (mut hbs, hbs_pk) =
        StatefulHbsSigner::from_seed(StatefulHbsVariant::LmsSha256H5, &det_seed(0x0F01), store)
            .unwrap();
    assert_eq!(hbs.next_leaf_index().unwrap(), 0);

    // Sign .qap root delegating archival authority to SLH-DSA key
    let (slh_sk, slh_pk) = qualia_core_db::crypto::network::slh_dsa::keygen_from_master_seed(
        SlhDsaVariant::Sha2_256s,
        &det_seed(0x0F02),
    )
    .unwrap();

    let delegation_payload = slh_pk.as_bytes();
    let hbs_sig0 = hbs.sign(delegation_payload).unwrap();
    assert_eq!(hbs.next_leaf_index().unwrap(), 1);
    assert!(hbs_pk.verify(delegation_payload, &hbs_sig0).is_ok());

    // SLH-DSA signs arbitrary number of archival payloads without exhausting HBS leaves
    for i in 0..6u64 {
        let archival_blob = det_bytes(0x0F10 + i, 128);
        let slh_sig = ArchivalRootProfile::sign(&slh_sk, &archival_blob, b"qar-v1").unwrap();
        assert!(ArchivalRootProfile::verify(&slh_pk, &archival_blob, b"qar-v1", &slh_sig).is_ok());
    }
    assert_eq!(hbs.next_leaf_index().unwrap(), 1, "SLH-DSA archival signing must not consume HBS OTS leaves");

    // Exhaust remaining 3 HBS leaves (indices 1, 2, 3), then verify next sign fails closed
    for idx in 1..4u64 {
        let m = format!("qap-release-{idx}");
        let sig = hbs.sign(m.as_bytes()).unwrap();
        assert!(hbs_pk.verify(m.as_bytes(), &sig).is_ok());
    }
    assert_eq!(hbs.next_leaf_index().unwrap(), 4);
    assert!(hbs.sign(b"qap-release-overflow").is_err());

    // Verify stateful HBS is registered in AlgorithmSpec
    assert!(AlgorithmSpec::STATEFUL_HBS.check(hbs_pk.as_bytes().len()).is_ok());
}

// ---------------------------------------------------------------------------
// 16. F1/F2/F3 x Legacy: CryptographicLibrary + KeyManager + SignatureEngine + pq_kem_shim
// ---------------------------------------------------------------------------
#[test]
fn t3_16_f1_f2_f3_x_legacy_cryptographic_library_and_pq_kem_shim() {
    let mut lib = CryptographicLibrary::new();
    lib.initialize().unwrap();
    lib.generate_mldsa_key_pair("legacy_mldsa65".to_string(), SecurityLevel::High)
        .unwrap();
    let rotated = lib.rotate_key("legacy_mldsa65_private").unwrap().result;
    assert_eq!(rotated.key_data.len(), 4032);

    let mut km = KeyManager::new();
    km.initialize().unwrap();
    let mut kg = KeyGenerator::new();
    kg.initialize().unwrap();
    let mut sig_engine = SignatureEngine::new();
    sig_engine.initialize().unwrap();

    // Preserved legacy variants + new canonical variants through SignatureEngine
    for alg in [
        KeyAlgorithm::MLDSA,
        KeyAlgorithm::MLDSA87,
        KeyAlgorithm::QECP,
        KeyAlgorithm::SPHINCS,
        KeyAlgorithm::MlDsa44,
        KeyAlgorithm::SlhDsaShake256f,
    ] {
        let (priv_k, pub_k) = km
            .generate_key_pair(
                format!("key_{alg:?}"),
                KeyType::Private,
                alg,
                SecurityLevel::TopSecret,
            )
            .unwrap();
        let msg = b"canonical-and-legacy-compat-msg";
        let sig = sig_engine.sign_data(&priv_k, msg).unwrap();
        assert!(sig_engine.verify_signature(&pub_k, &sig, msg).unwrap());
        assert!(!sig_engine.verify_signature(&pub_k, &sig, b"tampered").unwrap());
    }

    // Negative: AES / X25519 keys must never be accepted by SignatureEngine::sign_data
    let aes_key = kg
        .generate_key("no_sign_aes".to_string(), KeyType::Symmetric, KeyAlgorithm::AES, SecurityLevel::High)
        .unwrap();
    assert!(sig_engine.sign_data(&aes_key, b"forbidden").is_err());

    // Preserved pq_kem_shim compatibility & canonical MlKem* aliases
    #[cfg(feature = "pq-kem")]
    {
        use qualia_core_db::crypto::pq_kem_shim::{
            KemCiphertext, KemError, KemPublicKey, KemSecretKey, KemVariant, PostQuantumSerialize,
            decapsulate as shim_decapsulate, encapsulate as shim_encapsulate,
            generate_kyber768_keypair,
        };
        let (shim_pk, shim_sk) = generate_kyber768_keypair().unwrap();
        let (ss_enc, ct) = shim_encapsulate(&shim_pk).unwrap();
        let ss_dec = shim_decapsulate(&shim_sk, &ct).unwrap();
        assert_eq!(ss_enc.0, ss_dec.0);
        assert_redacted_debug(&format!("{shim_sk:?}"), shim_sk.as_bytes());

        // Canonical MlKem768 alias parity
        let pk_re = KemPublicKey::from_fixed_bytes(KemVariant::MlKem768, shim_pk.as_bytes()).unwrap();
        assert_eq!(pk_re, shim_pk);

        // Cross-interop: network::kem::MlKem768Secret decapsulates shim ciphertext
        let net_sk = MlKem768Secret::from_bytes(shim_sk.as_bytes().try_into().unwrap());
        let net_ct: [u8; ML_KEM_768_CT_LEN] = ct.as_bytes().try_into().unwrap();
        let net_ss = net_sk.decapsulate(&net_ct).unwrap();
        assert_eq!(net_ss, ss_enc.0);

        // Negative: mismatched variant fails closed with KemError::InvalidVariant
        let wrong_sk = KemSecretKey::from_bytes(KemVariant::MlKem512, &vec![0x11; 1632]).unwrap();
        assert!(matches!(
            shim_decapsulate(&wrong_sk, &ct),
            Err(KemError::InvalidVariant)
        ));
        let _ = KemCiphertext::from_fixed_bytes(KemVariant::MlKem768, ct.as_bytes()).unwrap();
    }
}
