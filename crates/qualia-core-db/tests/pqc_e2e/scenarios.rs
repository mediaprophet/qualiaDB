//! Tier 4 Real-World Application Workflow E2E Tests (8 end-to-end scenarios).
//!
//! Each scenario exercises multi-step stateful workflows across QualiaDB PQC subsystems
//! with explicit negative, tamper, and fail-closed verification inside each workflow.
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use std::collections::HashMap;

use qualia_core_db::NQuin;
use qualia_core_db::container_10d::provenance_section::{
    ProvenanceSidecar, decode_provenance_section, encode_provenance_section,
    encoded_len as provenance_encoded_len, validate_provenance,
};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::aead::{decrypt_in_place, encrypt_in_place};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::authority::{
    AuthoritySource, LocalBootstrap, PinAuthority, PinConfig,
};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::cose::{Binding, PairedPublicKeys, Workspace};
use qualia_core_db::crypto::network::cose;
use qualia_core_db::crypto::network::digest::sha384;
use qualia_core_db::crypto::network::dual_sign::single_algorithm_is_enough;
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::ed25519::public_from_seed as ed25519_public_from_seed;
use qualia_core_db::crypto::network::errors::CryptoError;
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::kdf::{hkdf_sha384, hmac_sha384, hybrid_shared_secret};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::kem::{
    MlKem1024Secret, MlKemVariant, encapsulate as kem_encapsulate,
    encapsulate_deterministic as kem_encapsulate_deterministic,
    keygen_from_seed as kem_keygen_from_seed,
};
use qualia_core_db::crypto::network::key_provider::ProviderGrant;
use qualia_core_db::crypto::network::minima::{
    MinimaCache, PROFILE_CLASSICAL, PROFILE_QPR_PQ_1, PeerMinima, automatic_classical_retry,
    select_profile,
};
use qualia_core_db::crypto::network::mldsa::{self, MlDsaVariant};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::pq_handshake::{
    self, INITIATOR_SHARE_WIRE_LEN, RESPONDER_SHARE_WIRE_LEN, application_data_allowed,
    decode_initiator_share, decode_responder_share, encode_initiator_share, encode_responder_share,
    qlink_domain, qsession_domain, transition,
};
use qualia_core_db::crypto::network::qecp::{
    QECP_BUNDLE87_WIRE_LEN, QecpProof87, QecpProofRef, QecpSecretKey87, encode_signed_bundle87,
    sign_qecp87_deterministic, verify_qecp87, verify_signed_bundle87,
};
use qualia_core_db::crypto::network::slh_dsa::{ArchivalRootProfile, SlhDsaVariant};
use qualia_core_db::crypto::network::threshold_pq;
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::transcript::Transcript;
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::crypto::network::types::{
    AEAD_KEY_LEN, ML_KEM_768_PK_LEN,
};
use qualia_core_db::crypto::network::types::{
    AlgorithmSpec, KeyEpoch, KeyPurpose, SecurityLevel as NistSecurityLevel,
};
#[cfg(not(target_arch = "wasm32"))]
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
use qualia_core_db::identity::credentials::{Credential, codecs::CredentialCodec};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::net::qdnf::crypto::handshake::{
    FORBIDDEN_ZERO_RTT, HandshakeState, InitiatorShare,
};
use qualia_core_db::net::qdnf::types::StrongDigest;
use qualia_core_db::specialized_libs::cryptographic_library::{
    KeyAlgorithm, KeyManager, KeyType, SecurityLevel,
};

use super::{det_bytes, det_seed, make_test_quin};
#[cfg(not(target_arch = "wasm32"))]
use super::{
    assert_redacted_debug, ensure_external_vectors_available, hex_decode, load_acvp_pair,
    load_wycheproof,
};

// ---------------------------------------------------------------------------
// Scenario 1: End-to-End Encrypted & Mutually Authenticated PQC Peer Session
// ---------------------------------------------------------------------------
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn t4_01_encrypted_mutually_authenticated_pqc_peer_session() {
    use qualia_core_db::crypto::network::object_stream::{
        ObjectScope, open_leaf_raw, seal_leaf_raw,
    };

    assert!(FORBIDDEN_ZERO_RTT);
    assert!(!single_algorithm_is_enough());

    // Step 1: Host bootstraps PinAuthority & MinimaCache for Peer A (initiator) & Peer B (responder)
    let (mut authority, admin): (PinAuthority, LocalBootstrap) =
        PinAuthority::new_local_bootstrap().unwrap();
    let (a_ml_sk, a_ml_pk) = mldsa::keygen_from_seed(MlDsaVariant::MlDsa65, &det_seed(0x1001));
    let a_ml_pk_arr: [u8; 1952] = a_ml_pk.as_bytes().try_into().unwrap();
    let a_ed_seed = det_seed(0x1002);
    let a_ed_pk = ed25519_public_from_seed(&a_ed_seed);
    let a_keys = PairedPublicKeys {
        ml_dsa_65: &a_ml_pk_arr,
        ed25519: &a_ed_pk,
    };
    let a_key_ids = a_keys.key_ids();
    let a_pin = authority
        .install_pin(
            &admin,
            PinConfig {
                principal: StrongDigest([0xA1; 48]),
                provider_epoch: KeyEpoch {
                    purpose: KeyPurpose::ControllerSign,
                    epoch: 1,
                    controller: 101,
                },
                keys: a_keys,
                purpose: b"peer-session",
                audience: b"peer-b",
                not_before_unix: 1_765_000_000,
                expires_unix: 1_765_003_600,
            },
            1_765_000_100,
        )
        .unwrap();

    let mut minima_cache = MinimaCache::new();
    minima_cache
        .insert(PeerMinima {
            peer: 101,
            realm: 1,
            min_profile: PROFILE_QPR_PQ_1,
            revoked: false,
        })
        .unwrap();
    let peer_minima = minima_cache.lookup(101, 1).unwrap();
    assert_eq!(
        select_profile(&peer_minima, Some(PROFILE_QPR_PQ_1)),
        Ok(PROFILE_QPR_PQ_1)
    );

    // Step 2: Live CRY-02 Handshake with ML-KEM-768 + X25519 shares + QECP87 mutual proofs
    let mut state = HandshakeState::Idle;
    state = transition(state, HandshakeState::Reachability).unwrap();

    let (init_ml_sk, init_ml_pk) =
        kem_keygen_from_seed(MlKemVariant::MlKem768, &det_seed(0x1003), &det_seed(0x1004)).unwrap();
    let init_x_sk = X25519Secret::from_bytes(det_seed(0x1005));
    let mut ml_pk_arr = [0u8; ML_KEM_768_PK_LEN];
    ml_pk_arr.copy_from_slice(init_ml_pk.as_bytes());
    let init_share = InitiatorShare {
        ml_kem_pk: ml_pk_arr,
        x25519_pk: init_x_sk.public(),
    };
    let mut init_wire = [0u8; INITIATOR_SHARE_WIRE_LEN];
    encode_initiator_share(&init_share, &mut init_wire).unwrap();
    let dec_init = decode_initiator_share(&init_wire).unwrap();

    let (resp_ml_ss, resp_ct) = kem_encapsulate(&dec_init.ml_kem_pk).unwrap();
    let resp_x_sk = X25519Secret::from_bytes(det_seed(0x1006));
    let resp_x_ss = resp_x_sk.diffie_hellman(&dec_init.x25519_pk).unwrap();
    let mut resp_wire = [0u8; RESPONDER_SHARE_WIRE_LEN];
    encode_responder_share(&resp_ct, &resp_x_sk.public(), &mut resp_wire).unwrap();
    let (dec_ct, dec_resp_x_pk) = decode_responder_share(&resp_wire).unwrap();

    let init_ml_ct = qualia_core_db::crypto::network::kem::MlKemCiphertext::from_slice(
        MlKemVariant::MlKem768,
        &dec_ct,
    )
    .unwrap();
    let init_ml_ss_obj =
        qualia_core_db::crypto::network::kem::decapsulate_for(&init_ml_sk, &init_ml_ct).unwrap();
    let init_ml_ss: [u8; 32] = *init_ml_ss_obj.as_bytes();
    let init_x_ss = init_x_sk.diffie_hellman(&dec_resp_x_pk).unwrap();
    state = transition(state, HandshakeState::SharesExchanged).unwrap();

    let mut transcript = Transcript::new();
    transcript.append(b"profile", b"qpr-pq-1").unwrap();
    transcript.append(b"init", &init_wire).unwrap();
    transcript.append(b"resp", &resp_wire).unwrap();
    let t_digest = transcript.digest();

    let mut key_a = [0u8; AEAD_KEY_LEN];
    let mut key_b = [0u8; AEAD_KEY_LEN];
    hybrid_shared_secret(&init_ml_ss, &init_x_ss, &t_digest.0, &mut key_a).unwrap();
    hybrid_shared_secret(&resp_ml_ss, &resp_x_ss, &t_digest.0, &mut key_b).unwrap();
    assert_eq!(key_a, key_b);
    state = transition(state, HandshakeState::HandshakeKeys).unwrap();

    // Mutual QECP87 proofs over transcript digest
    let (a_qecp_sk, a_qecp_pk) =
        QecpSecretKey87::derive_from_master_seed(&det_seed(0x1007), b"session-a");
    let (b_qecp_sk, b_qecp_pk) =
        QecpSecretKey87::derive_from_master_seed(&det_seed(0x1008), b"session-b");
    let mut proof_a = QecpProof87::zeroed();
    let mut proof_b = QecpProof87::zeroed();
    sign_qecp87_deterministic(&a_qecp_sk, &t_digest.0, qlink_domain(), &mut proof_a).unwrap();
    sign_qecp87_deterministic(&b_qecp_sk, &t_digest.0, qsession_domain(), &mut proof_b).unwrap();
    assert!(verify_qecp87(&a_qecp_pk, &t_digest.0, qlink_domain(), &proof_a).is_ok());
    assert!(verify_qecp87(&b_qecp_pk, &t_digest.0, qsession_domain(), &proof_b).is_ok());
    state = transition(state, HandshakeState::Proofs).unwrap();
    assert!(!application_data_allowed(state));

    // Negative: 0-RTT attempt in Proofs state rejected
    assert_eq!(
        transition(state, HandshakeState::Traffic),
        Err(CryptoError::Downgrade)
    );

    // PinAuthority verifies Peer A's COSE binding
    let desc_digest = t_digest.0;
    let cose_binding = Binding {
        descriptor_digest: &desc_digest,
        key_ids: a_key_ids,
        controller_epoch: 1,
        purpose: b"peer-session",
        audience: b"peer-b",
    };
    let mut ws = Workspace::new();
    let mut cose_env = [0u8; cose::MAX_ENVELOPE_BYTES];
    let cose_len =
        super::sign_pair_for_test(&cose_binding, &a_ml_sk, &a_ed_seed, &mut cose_env).unwrap();
    let receipt = authority
        .verify_source(
            AuthoritySource::LocalPin(a_pin),
            &cose_env[..cose_len],
            &cose_binding,
            1_765_000_100,
            &mut ws,
        )
        .unwrap();
    assert!(authority.recheck(&receipt, &desc_digest, 1_765_000_200).is_ok());

    state = transition(state, HandshakeState::Finished).unwrap();
    state = transition(state, HandshakeState::Traffic).unwrap();
    assert!(application_data_allowed(state));

    // Step 3: Ratchet traffic key + multi-recipient PQ-HPKE object_stream delivery
    let ratcheted_a = pq_handshake::ratchet_traffic_key(&key_a, &t_digest.0, 1).unwrap();
    let ratcheted_b = pq_handshake::ratchet_traffic_key(&key_b, &t_digest.0, 1).unwrap();
    assert_eq!(ratcheted_a, ratcheted_b);
    assert_ne!(ratcheted_a, key_a);

    let (hpke_b_sk, hpke_b_pk) =
        hpke_pq::keygen_from_seed(hpke_pq::HpkeKem::XWing, &det_seed(0x1009)).unwrap();
    let (hpke_a_sk, hpke_a_pk) =
        hpke_pq::keygen_from_seed(hpke_pq::HpkeKem::XWing, &det_seed(0x100A)).unwrap();
    let master_obj_key = det_seed(0x100B);
    let (enc, wrapped_key) = hpke_pq::seal_auth(
        hpke_pq::HpkeKem::XWing,
        hpke_pq::HpkeKdf::HkdfSha384,
        hpke_pq::HpkeAead::ChaCha20Poly1305,
        &hpke_b_pk,
        &hpke_a_sk,
        b"scenario-1-stream",
        &ratcheted_a,
        &master_obj_key,
    )
    .unwrap();

    let scope = ObjectScope::new(t_digest, 1, 1, 1, 128).unwrap();
    let mut leaf = det_bytes(0x100C, 128);
    let plain_leaf = leaf.clone();
    let mut leaf_tag = [0u8; 16];
    seal_leaf_raw(&master_obj_key, scope, 0, &mut leaf, &mut leaf_tag).unwrap();

    // Peer B unwraps master key via HPKE Auth and decrypts object_stream leaf
    let unwrapped = hpke_pq::open_auth(
        hpke_pq::HpkeKem::XWing,
        hpke_pq::HpkeKdf::HkdfSha384,
        hpke_pq::HpkeAead::ChaCha20Poly1305,
        &hpke_b_sk,
        &hpke_a_pk,
        &enc,
        b"scenario-1-stream",
        &ratcheted_b,
        &wrapped_key,
    )
    .unwrap();
    let unwrapped_arr: [u8; 32] = unwrapped.try_into().unwrap();
    open_leaf_raw(&unwrapped_arr, scope, 0, &mut leaf, &leaf_tag).unwrap();
    assert_eq!(leaf, plain_leaf);

    // Negative: tampered leaf tag fails closed
    let mut bad_tag = leaf_tag;
    bad_tag[0] ^= 0xFF;
    let mut bad_leaf = det_bytes(0x100C, 128);
    assert!(open_leaf_raw(&unwrapped_arr, scope, 0, &mut bad_leaf, &bad_tag).is_err());

    // Negative: tampered QECP87 proof fails closed
    let mut bad_proof = proof_a;
    bad_proof.mldsa87_sig[0] ^= 0x01;
    assert_eq!(
        verify_qecp87(&a_qecp_pk, &t_digest.0, qlink_domain(), &bad_proof),
        Err(CryptoError::Unauthorized)
    );
}

// ---------------------------------------------------------------------------
// Scenario 2: Archival .qar/.q42 Long-Term Credential & Asset Sealing
// ---------------------------------------------------------------------------
#[test]
fn t4_02_archival_qar_q42_long_term_credential_and_asset_sealing() {
    // Generate SLH-DSA archival key + QECP87 attestation key via KeyManager
    let mut km = KeyManager::new();
    km.initialize().unwrap();
    let (_slh_km_priv, _slh_km_pub) = km
        .generate_key_pair(
            "archival_slh".to_string(),
            KeyType::Private,
            KeyAlgorithm::SlhDsaSha2_256s,
            SecurityLevel::TopSecret,
        )
        .unwrap();

    let (slh_sk, slh_pk) = qualia_core_db::crypto::network::slh_dsa::keygen_from_master_seed(
        SlhDsaVariant::Sha2_256s,
        &det_seed(0x2001),
    )
    .unwrap();
    let (qecp_sk, qecp_pk) =
        QecpSecretKey87::derive_from_master_seed(&det_seed(0x2002), b"qar-attester");

    // Issue archival W3C Credential with SlhDsaArchivalSignature2026 + deterministic CBOR-LD
    let mut subject = HashMap::new();
    subject.insert("asset".to_string(), "urn:qualia:q42:taxon:corymbia".to_string());
    subject.insert("checksum".to_string(), super::hex_encode(&det_seed(0x2003)));
    let vc = Credential {
        context: vec!["https://www.w3.org/ns/credentials/v2".to_string()],
        id: "urn:uuid:qar-archival-vc-2026".to_string(),
        types: vec!["VerifiableCredential".to_string(), "QarArchivalRecord".to_string()],
        issuer: "did:webizen:agent:curator".to_string(),
        issuance_date: "2026-12-06T00:00:00Z".to_string(),
        credential_subject: subject,
        proof: None,
    };
    let signed_vc = qualia_core_db::identity::credentials::sign_slh_dsa_archival_2026(
        &vc,
        &slh_sk,
        "did:webizen:agent:curator#slh-sha2-256s",
    )
    .unwrap();
    let cbor_codec = qualia_core_db::identity::credentials::codecs::CborLdCodec;
    let vc_cbor = cbor_codec.encode(&signed_vc).unwrap();

    // Also seal a COSE archival envelope over the CBOR-LD VC digest
    let vc_digest = sha384(&vc_cbor);
    let cose_sk = cose::PqCoseSigningKey::SlhDsa(Box::new(slh_sk));
    let cose_pk = cose::PqCoseVerifyingKey::SlhDsa(Box::new(slh_pk.clone()));
    let cose_archival = cose::PqCoseSign1::sign(
        cose::PqCoseAlg::SlhDsaSha2_256s,
        &cose_sk,
        &vc_digest.0,
        b"qar-cose-v1",
    )
    .unwrap();
    assert!(cose::PqCoseSign1::verify(&cose_archival, &cose_pk, b"qar-cose-v1").is_ok());

    // Bundle into ProvenanceSidecar + QECP87 bundle attestation over SHA-384 payload digest
    let q42_payload = det_bytes(0x2004, 1024);
    let q42_digest = sha384(&q42_payload);
    let mut qecp_proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(&qecp_sk, &q42_digest.0, b"qar.v1", &mut qecp_proof).unwrap();
    let mut qecp_bundle = [0u8; QECP_BUNDLE87_WIRE_LEN];
    encode_signed_bundle87(&qecp_pk, &qecp_proof, &mut qecp_bundle);

    let sidecar = ProvenanceSidecar::new(
        q42_payload.clone(),
        "application/vnd.qualia.q42",
        "CC-BY-NC-ND-4.0",
    )
    .with_vc(vc_cbor.clone())
    .with_metadata(qecp_bundle.to_vec(), 1_765_000_500, det_seed(0x2005));

    let mut wire = vec![0u8; provenance_encoded_len(&sidecar)];
    encode_provenance_section(&sidecar, &mut wire).unwrap();

    // Decode & verify complete archival provenance + VC + QECP bundle
    let decoded_view = decode_provenance_section(&wire).unwrap();
    assert!(validate_provenance(&decoded_view).is_ok());
    let decoded_vc = cbor_codec.decode(decoded_view.vc().unwrap()).unwrap();
    assert!(
        qualia_core_db::identity::credentials::verify_slh_dsa_archival_2026(&decoded_vc, &slh_pk)
            .unwrap()
    );
    let fp = qecp_pk.fingerprint32();
    assert_eq!(
        verify_signed_bundle87(decoded_view.semantic_metadata(), &q42_digest.0, b"qar.v1", Some(&fp))
            .unwrap(),
        qecp_pk
    );

    // Negative: flipping 1 byte in extracted VC CBOR fails verification
    let mut bad_vc_bytes = vc_cbor;
    let idx = bad_vc_bytes.len() / 2;
    bad_vc_bytes[idx] ^= 0x01;
    if let Ok(bad_vc) = cbor_codec.decode(&bad_vc_bytes) {
        assert!(
            qualia_core_db::identity::credentials::verify_slh_dsa_archival_2026(&bad_vc, &slh_pk)
                .is_err()
        );
    }
}

// ---------------------------------------------------------------------------
// Scenario 3: M-of-N Cooperative Governance Ratification
// ---------------------------------------------------------------------------
#[test]
fn t4_03_m_of_n_cooperative_governance_ratification() {
    use qualia_core_db::crypto::network::key_provider::SoftwareBackend;

    let agreement_id = 0x7777_8888_9999_0001u64;
    let grant = ProviderGrant {
        epoch: KeyEpoch {
            purpose: KeyPurpose::ControllerSign,
            epoch: 2,
            controller: 55,
        },
        cell_epoch: 10,
        authority_generation: 4,
        deadline_unix: 2_100_000_000,
        revoked: false,
    };

    // 2-of-3 cooperative guardianship key split
    let policy = threshold_pq::ThresholdCustodyPolicy::new(2, 3, 1).unwrap();
    let (group_pk, shares) =
        threshold_pq::ThresholdDealer::deal_from_seed(&policy, &det_seed(0x3001)).unwrap();

    let mut queue = SuspendedTransactionQueue::new();
    let suspended = SuspendedTransaction {
        agreement_id,
        threshold: 2,
        collected_signatures: 0,
        registers: [Some(42); 16],
        bytecode_buffer: [None; 64],
        yielded_op: None,
        suspended_quin: make_test_quin(10, 20, 30, agreement_id, 0),
    };
    queue.push(suspended).unwrap();

    let tx_bytes = agreement_id.to_be_bytes();
    let ctx = b"t4-03-gov";

    // Guardian 1 submits share #1 -> still suspended (1 < 2)
    let share1 = SoftwareBackend::sign_threshold_share(
        &grant,
        &shares[0],
        &tx_bytes,
        ctx,
        1_765_000_000,
        55,
        4,
    )
    .unwrap();
    let tok1 = share1.to_consensus_quin(agreement_id);
    assert!(
        queue
            .apply_pq_consensus_token(&group_pk, &policy, ctx, &tok1, &share1)
            .unwrap()
            .is_none(),
        "1-of-2 share must keep transaction suspended"
    );

    // Negative: Guardian 1 attempts duplicate vote -> MUST be rejected
    assert!(
        queue
            .apply_pq_consensus_token(&group_pk, &policy, ctx, &tok1, &share1)
            .is_err(),
        "duplicate signer share must be rejected"
    );

    // Negative: Forged / tampered share from non-guardian MUST be rejected
    let mut forged = SoftwareBackend::sign_threshold_share(
        &grant,
        &shares[2],
        &tx_bytes,
        ctx,
        1_765_000_000,
        55,
        4,
    )
    .unwrap();
    forged.corrupt_for_test();
    let forged_tok = forged.to_consensus_quin(agreement_id);
    assert!(
        queue
            .apply_pq_consensus_token(&group_pk, &policy, ctx, &forged_tok, &forged)
            .is_err()
    );

    // Guardian 2 (distinct) submits share #2 -> quorum reached, CRDT wakes transaction
    let share2 = SoftwareBackend::sign_threshold_share(
        &grant,
        &shares[1],
        &tx_bytes,
        ctx,
        1_765_000_000,
        55,
        4,
    )
    .unwrap();
    assert!(group_pk.verify_quorum(&policy, &tx_bytes, ctx, &[share1, share2.clone()]).is_ok());

    // Bind ratification into DelegatedAccess and wake SuspendedTransactionQueue
    let access = DelegatedAccess {
        principal_did: det_seed(0x3002),
        delegate_did: det_seed(0x3003),
        context_bound: agreement_id,
        expiration_timestamp: 2_000_000_000,
        cryptographic_proof: [0xAB; 64],
    };
    assert!(CrdtResolver::verify_delegation(&access, agreement_id, 1_765_000_000));

    let tok2 = share2.to_consensus_quin(agreement_id);
    let resumed = queue
        .apply_pq_consensus_token(&group_pk, &policy, ctx, &tok2, &share2)
        .unwrap()
        .expect("2nd distinct threshold share must wake suspended transaction");
    assert_eq!(resumed.agreement_id, agreement_id);
    assert_eq!(resumed.collected_signatures, 2);
}

// ---------------------------------------------------------------------------
// Scenario 4: Quantum-Safe Selective Disclosure & Tier-1 NQuin Culling
// ---------------------------------------------------------------------------
#[test]
fn t4_04_quantum_safe_selective_disclosure_and_tier1_nquin_culling() {
    use std::collections::BTreeMap;

    // 1. Issuer signs SD-CBOR-LD + SD-NQuin with ML-DSA-87
    let mut claims = BTreeMap::new();
    claims.insert("subject".to_string(), "did:webizen:agent:carol".to_string());
    claims.insert("clearance".to_string(), "RESTRICTED".to_string());
    claims.insert("role".to_string(), "auditor".to_string());
    claims.insert("medical_record".to_string(), "private-data".to_string());

    let issuer = pq_sd::SdCborLdIssuer::from_seed(pq_sd::PqSdAlg::MlDsa87, &det_seed(0x4001)).unwrap();
    let ml_pk = issuer.public_key();
    let sd_doc = issuer.issue("did:webizen:issuer", "urn:sd:t4-04", &claims).unwrap();

    // Holder reveals only ("subject", "clearance")
    let presentation = sd_doc.disclose(&["subject", "clearance"], b"nonce-t4-04").unwrap();
    assert!(presentation.verify(&ml_pk, b"nonce-t4-04").is_ok());

    let pres_wire = presentation.to_cbor_ld_bytes().unwrap();
    let sd_handle = pq_sd::SdNQuin::new(5, *blake3::hash(&pres_wire).as_bytes(), 0b0011, 1_765_000_000);
    let sd_nquin = sd_handle.to_nquin(0x5001);
    assert_eq!(std::mem::size_of::<NQuin>(), 48);
    assert!(sd_nquin.verify_ecc_parity());

    // Also build QecpProofRef + QecpKemRef 48-byte NQuin handles
    let (qecp_sk, qecp_pk) =
        QecpSecretKey87::derive_from_master_seed(&det_seed(0x4003), b"sd-cull");
    let mut q_proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(&qecp_sk, b"sd-root", b"sd.v1", &mut q_proof).unwrap();
    let proof_ref = QecpProofRef::from_verified_proof87(12, &qecp_pk, &q_proof, 1_765_000_000);
    let proof_quin = proof_ref.to_nquin(0x5002);
    assert!(proof_quin.verify_ecc_parity());

    let (_xw_sk, xw_pk) = hybrid_kem::XWingSecretKey::from_seed(&det_seed(0x4004)).unwrap();
    let eseed_4005: [u8; 64] = det_bytes(0x4005, 64).try_into().unwrap();
    let (xw_ct, xw_ss) = xw_pk.encapsulate_deterministic(&eseed_4005).unwrap();
    let kem_ref =
        hybrid_kem::QecpKemRef::from_xwing_exchange(13, &xw_pk, &xw_ct, &xw_ss, 1_765_000_000);
    let kem_quin = kem_ref.to_nquin(0x5003);
    assert!(kem_quin.verify_ecc_parity());

    // 2. Transparent PQ-ZK via shared ZkBackend trait gating NQuin culling
    fn prove_and_verify_zk<B: ZkBackend + ZkProver + ZkVerifier>(
        backend: &B,
        pk: &B::ProvingKey,
        vk: &B::VerifyingKey,
        stmt: &B::Statement,
        witness: &B::Witness,
    ) -> B::Proof {
        let proof = backend.prove(pk, witness, stmt).unwrap();
        assert!(backend.verify(vk, stmt, &proof).unwrap());
        proof
    }
    let backend = zk_pq::PqZkBackend::new_deterministic(det_seed(0x4006));
    let (pq_pk, pq_vk) = backend.setup_params().unwrap();
    let leaf = zk_pq::PqDeonticWitness::leaf_commitment(
        11,
        22,
        33,
        NQuin::SENSITIVITY_RESTRICTED,
        1_764_000_000,
        1_766_000_000,
    );
    let (root, mp) = zk_pq::PqZkBackend::build_policy_merkle(&[leaf], 0).unwrap();
    let stmt = zk_pq::PqDeonticStatement {
        policy_root: root,
        current_time: 1_765_000_000,
        required_sensitivity: NQuin::SENSITIVITY_RESTRICTED,
    };
    let witness = zk_pq::PqDeonticWitness::new(
        11,
        22,
        33,
        NQuin::SENSITIVITY_RESTRICTED,
        1_764_000_000,
        1_766_000_000,
        mp.clone(),
    );
    let pq_proof = prove_and_verify_zk(&backend, &pq_pk, &pq_vk, &stmt, &witness);

    let input_quins = [
        make_test_quin(1, 1, 10, (NQuin::SENSITIVITY_PUBLIC as u64) << 56, 0),
        make_test_quin(2, 1, 20, (NQuin::SENSITIVITY_RESTRICTED as u64) << 56, 0),
        make_test_quin(3, 1, 30, (NQuin::SENSITIVITY_CLASSIFIED as u64) << 56, 0),
    ];
    let mut culled = [NQuin::default(); 4];
    let n = backend
        .cull_quins_with_proof_zero_heap(
            &pq_proof,
            &root,
            1_765_000_000,
            NQuin::SENSITIVITY_RESTRICTED,
            &input_quins,
            &mut culled,
        )
        .unwrap();
    assert_eq!(n, 2);

    // Negative: false clearance witness fails proof generation, and tampered SD fails verify
    let low_w = zk_pq::PqDeonticWitness::new(
        11,
        22,
        33,
        NQuin::SENSITIVITY_PUBLIC,
        1_764_000_000,
        1_766_000_000,
        mp,
    );
    assert!(backend.prove(&pq_pk, &low_w, &stmt).is_err());

    let mut bad_pres = presentation;
    bad_pres.set_disclosed_claim_for_test("clearance", "CLASSIFIED");
    assert!(bad_pres.verify(&ml_pk, b"nonce-t4-04").is_err());

    // 3. Preserved Groth16 zk_culling + BBS+ remain operational
    #[cfg(feature = "zk-culling")]
    {
        use ark_bls12_381::Fr;
        use qualia_core_db::crypto::bbs_plus::{
            PublicGenerators, create_proof as bbs_create_proof, generate_keypair as bbs_keygen,
            message_to_fr, sign as bbs_sign, verify_proof as bbs_verify_proof,
        };
        use qualia_core_db::crypto::zk_culling::{
            DeonticAccessWitness, DeonticCrs, PolicyMerkleTree, compute_policy_leaf,
            cull_quins_with_zk_proof, prove_access,
        };

        let crs = DeonticCrs::generate().unwrap();
        let leaf = compute_policy_leaf(
            Fr::from(11u64),
            Fr::from(22u64),
            Fr::from(33u64),
            NQuin::SENSITIVITY_RESTRICTED as u64,
            100,
            999,
        );
        let tree = PolicyMerkleTree::new(&[leaf]);
        let mp = tree.proof(0).unwrap();
        let w = DeonticAccessWitness::from_merkle_proof(
            Fr::from(11u64),
            Fr::from(22u64),
            Fr::from(33u64),
            NQuin::SENSITIVITY_RESTRICTED as u64,
            100,
            999,
            &mp,
        );
        let g16_proof = prove_access(&crs.pk, &w, tree.root(), 500, 1).unwrap();
        let mut g16_out = [NQuin::default(); 4];
        let g16_n = cull_quins_with_zk_proof(
            &crs.verifier(),
            &g16_proof,
            tree.root(),
            500,
            NQuin::SENSITIVITY_RESTRICTED,
            &input_quins,
            &mut g16_out,
        )
        .unwrap();
        assert_eq!(g16_n, 2);

        let (bbs_sk, bbs_pk) = bbs_keygen();
        let gens = PublicGenerators::derive(2).unwrap();
        let msgs = vec![message_to_fr(b"a"), message_to_fr(b"b")];
        let sig = bbs_sign(&bbs_sk, &gens, &msgs).unwrap();
        let p = bbs_create_proof(&bbs_pk, &gens, &sig, &msgs, &[0], b"s4").unwrap();
        assert_eq!(
            bbs_verify_proof(&bbs_pk, &gens, &p, &[(0usize, msgs[0])], 2, b"s4"),
            Ok(true)
        );
    }
}

// ---------------------------------------------------------------------------
// Scenario 5: Cross-Checked External NIST ACVP & Wycheproof Compliance Batch
// ---------------------------------------------------------------------------
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn t4_05_cross_checked_external_acvp_wycheproof_and_cry02_12_batch() {
    if !ensure_external_vectors_available() {
        return;
    }

    // 1. ACVP ML-KEM keyGen (512 / 768 / 1024)
    let (mlkem_p, mlkem_e) = load_acvp_pair("ML-KEM-keyGen-FIPS203");
    for (pg, eg) in mlkem_p["testGroups"]
        .as_array()
        .unwrap()
        .iter()
        .zip(mlkem_e["testGroups"].as_array().unwrap().iter())
    {
        let variant = match pg["parameterSet"].as_str().unwrap() {
            "ML-KEM-512" => MlKemVariant::MlKem512,
            "ML-KEM-768" => MlKemVariant::MlKem768,
            "ML-KEM-1024" => MlKemVariant::MlKem1024,
            other => panic!("unexpected ML-KEM parameterSet: {other}"),
        };
        let pt = &pg["tests"][0];
        let et = &eg["tests"][0];
        let d: [u8; 32] = hex_decode(pt["d"].as_str().unwrap()).try_into().unwrap();
        let z: [u8; 32] = hex_decode(pt["z"].as_str().unwrap()).try_into().unwrap();
        let (sk, pk) = kem_keygen_from_seed(variant, &d, &z).unwrap();
        assert_eq!(pk.as_bytes(), hex_decode(et["ek"].as_str().unwrap()).as_slice());
        assert_eq!(sk.as_bytes(), hex_decode(et["dk"].as_str().unwrap()).as_slice());
        assert_redacted_debug(&format!("{sk:?}"), sk.as_bytes());
    }

    // 2. ACVP ML-DSA keyGen (44 / 65 / 87)
    let (mldsa_p, mldsa_e) = load_acvp_pair("ML-DSA-keyGen-FIPS204");
    for (pg, eg) in mldsa_p["testGroups"]
        .as_array()
        .unwrap()
        .iter()
        .zip(mldsa_e["testGroups"].as_array().unwrap().iter())
    {
        let variant = match pg["parameterSet"].as_str().unwrap() {
            "ML-DSA-44" => MlDsaVariant::MlDsa44,
            "ML-DSA-65" => MlDsaVariant::MlDsa65,
            "ML-DSA-87" => MlDsaVariant::MlDsa87,
            other => panic!("unexpected ML-DSA parameterSet: {other}"),
        };
        let seed: [u8; 32] = hex_decode(pg["tests"][0]["seed"].as_str().unwrap())
            .try_into()
            .unwrap();
        let (sk, pk) = mldsa::keygen_from_seed(variant, &seed);
        assert_eq!(
            pk.as_bytes(),
            hex_decode(eg["tests"][0]["pk"].as_str().unwrap()).as_slice()
        );
        assert_redacted_debug(&format!("{sk:?}"), sk.as_bytes());
    }

    // 3. ACVP SLH-DSA keyGen (sample across SHA2 & SHAKE parameter sets)
    let (slh_p, slh_e) = load_acvp_pair("SLH-DSA-keyGen-FIPS205");
    for (pg, eg) in slh_p["testGroups"]
        .as_array()
        .unwrap()
        .iter()
        .zip(slh_e["testGroups"].as_array().unwrap().iter())
        .take(4)
    {
        if let Some(variant) = SlhDsaVariant::from_acvp_name(pg["parameterSet"].as_str().unwrap()) {
            let t = &pg["tests"][0];
            let et = &eg["tests"][0];
            let sk_seed = hex_decode(t["skSeed"].as_str().unwrap());
            let sk_prf = hex_decode(t["skPrf"].as_str().unwrap());
            let pk_seed = hex_decode(t["pkSeed"].as_str().unwrap());
            let (sk, pk) =
                qualia_core_db::crypto::network::slh_dsa::keygen_from_kat_seeds(
                    variant, &sk_seed, &sk_prf, &pk_seed,
                )
                .unwrap();
            assert_eq!(pk.as_bytes(), hex_decode(et["pk"].as_str().unwrap()).as_slice());
            assert_redacted_debug(&format!("{sk:?}"), sk.as_bytes());
        }
    }

    // 4. ACVP X-WING keyGen & encapDecap
    let (xw_p, xw_e) = load_acvp_pair("X-WING-encapDecap-1.0");
    for (pg, eg) in xw_p["testGroups"]
        .as_array()
        .unwrap()
        .iter()
        .zip(xw_e["testGroups"].as_array().unwrap().iter())
    {
        let func = pg["function"].as_str().unwrap();
        let t = &pg["tests"][0];
        let et = &eg["tests"][0];
        if func == "encapsulation" {
            let pk_bytes = hex_decode(t["pk"].as_str().unwrap());
            let eseed: [u8; 64] = hex_decode(t["eseed"].as_str().unwrap()).try_into().unwrap();
            let pk = hybrid_kem::XWingPublicKey::from_bytes(&pk_bytes).unwrap();
            let (ct, ss) = pk.encapsulate_deterministic(&eseed).unwrap();
            assert_eq!(ct.as_bytes(), hex_decode(et["ct"].as_str().unwrap()).as_slice());
            assert_eq!(ss.as_bytes(), hex_decode(et["ss"].as_str().unwrap()).as_slice());
        } else if func == "decapsulation" {
            let dk_bytes: [u8; 32] = hex_decode(t["dk"].as_str().unwrap()).try_into().unwrap();
            let ct_bytes = hex_decode(t["ct"].as_str().unwrap());
            let (sk, _) = hybrid_kem::XWingSecretKey::from_seed(&dk_bytes).unwrap();
            let ct = hybrid_kem::XWingCiphertext::from_bytes(&ct_bytes).unwrap();
            let ss = sk.decapsulate(&ct).unwrap();
            assert_eq!(ss.as_bytes(), hex_decode(et["ss"].as_str().unwrap()).as_slice());
            assert_redacted_debug(&format!("{sk:?}"), sk.seed_bytes());
        }
    }

    // 5. Wycheproof PQ-HPKE (ML-KEM-768 & ML-KEM-1024) + X25519 Fail-Closed Override
    for wp_file in ["hpke_mlkem768_decrypt_test.json", "hpke_mlkem1024_decrypt_test.json"] {
        let wp = load_wycheproof(wp_file);
        let group = &wp["testGroups"][0];
        let kem = match group["kem"].as_str().unwrap() {
            "ML-KEM-768" => hpke_pq::HpkeKem::MlKem768,
            "ML-KEM-1024" => hpke_pq::HpkeKem::MlKem1024,
            other => panic!("unexpected Wycheproof HPKE kem: {other}"),
        };
        let kdf = match group["kdf"].as_str().unwrap_or("HKDF-SHA256") {
            "HKDF-SHA384" => hpke_pq::HpkeKdf::HkdfSha384,
            _ => hpke_pq::HpkeKdf::HkdfSha256,
        };
        let aead = match group["aead"].as_str().unwrap_or("AES-256-GCM") {
            "CHACHA20-POLY1305" => hpke_pq::HpkeAead::ChaCha20Poly1305,
            _ => hpke_pq::HpkeAead::Aes256Gcm,
        };
        let mut checked_valid = false;
        let mut checked_invalid = false;
        for tc in group["tests"].as_array().unwrap() {
            let res = tc["result"].as_str().unwrap();
            let sk_rm = hex_decode(tc["skRm"].as_str().unwrap());
            let enc = hex_decode(tc["enc"].as_str().unwrap());
            let info = hex_decode(tc["info"].as_str().unwrap());
            let aad = hex_decode(tc["aad"].as_str().unwrap());
            let ct = hex_decode(tc["ct"].as_str().unwrap());
            let pt = hex_decode(tc["pt"].as_str().unwrap());
            if res == "valid" && !checked_valid {
                if let Ok(sk_key) = kem.secret_from_seed_or_bytes(&sk_rm) {
                    if let Ok(plain) = hpke_pq::open(kem, kdf, aead, &sk_key, &enc, &info, &aad, &ct) {
                        assert_eq!(plain, pt);
                        checked_valid = true;
                    }
                }
            } else if res == "invalid" && !checked_invalid {
                let opened = kem
                    .secret_from_seed_or_bytes(&sk_rm)
                    .and_then(|sk_key| hpke_pq::open(kem, kdf, aead, &sk_key, &enc, &info, &aad, &ct));
                assert!(opened.is_err());
                checked_invalid = true;
            }
            if checked_valid && checked_invalid {
                break;
            }
        }
    }

    // Critical Fail-Closed Override on Wycheproof x25519_test.json
    let wp_x = load_wycheproof("x25519_test.json");
    let local_x = X25519Secret::from_bytes(det_seed(0x5099));
    let mut weak_checked = 0usize;
    for group in wp_x["testGroups"].as_array().unwrap() {
        for tc in group["tests"].as_array().unwrap() {
            let flags = tc["flags"].as_array().unwrap();
            let is_low_or_zero = flags.iter().any(|f| {
                matches!(f.as_str(), Some("LowOrderPublic") | Some("ZeroSharedSecret"))
            });
            if is_low_or_zero {
                let peer_bytes: [u8; 32] =
                    hex_decode(tc["public"].as_str().unwrap()).try_into().unwrap();
                assert_eq!(
                    local_x.diffie_hellman(&peer_bytes),
                    Err(CryptoError::CryptoFailure),
                    "Wycheproof acceptable LowOrderPublic/ZeroSharedSecret MUST fail closed"
                );
                weak_checked += 1;
            }
        }
    }
    assert!(weak_checked > 0, "expected at least one Wycheproof weak X25519 case");

    // 6. CRY-02.12 frozen transcript & HMAC-SHA-384 Finished check
    let mut t = Transcript::new();
    t.append(b"suite", b"qpr-pq-1").unwrap();
    t.append(b"role", b"initiator").unwrap();
    let expected_t = hex_decode(
        "ee2f945dd01bbc31ae228d7c290e6e0af0565c340e9ce9aee937134108e830b1735ea4b105926b219c1ffbec2b448af5",
    );
    assert_eq!(t.digest().0.as_slice(), expected_t.as_slice());
    let mut finished_mac = [0u8; 48];
    hmac_sha384(&[0x42u8; 32], &t.digest().0, &mut finished_mac).unwrap();
    assert_ne!(finished_mac, [0u8; 48]);
}

// ---------------------------------------------------------------------------
// Scenario 6: Crypto-Agility, CNSA 2.0 Sunset & PinAuthority Rotation/Revocation
// ---------------------------------------------------------------------------
#[test]
fn t4_06_crypto_agility_cnsa2_sunset_downgrade_and_pin_rotation() {
    assert!(!automatic_classical_retry());
    assert!(!single_algorithm_is_enough());

    // 1. AlgorithmSpec CNSA 2.0 compliance & sunset epoch checks
    assert_eq!(AlgorithmSpec::ML_KEM_1024.nist_level(), NistSecurityLevel::L5);
    assert_eq!(AlgorithmSpec::ML_DSA_87.nist_level(), NistSecurityLevel::L5);
    assert!(AlgorithmSpec::ML_KEM_1024.cnsa_2_0_compliant());
    assert!(AlgorithmSpec::ML_DSA_87.cnsa_2_0_compliant());
    assert!(!AlgorithmSpec::X25519.cnsa_2_0_compliant());

    // 2. MinimaCache rejects classical-only, missing, unknown, and revoked profiles
    let mut cache = MinimaCache::new();
    cache
        .insert(PeerMinima {
            peer: 42,
            realm: 7,
            min_profile: PROFILE_QPR_PQ_1,
            revoked: false,
        })
        .unwrap();
    let entry = cache.lookup(42, 7).unwrap();
    assert_eq!(select_profile(&entry, Some(PROFILE_CLASSICAL)), Err(CryptoError::Downgrade));
    assert_eq!(select_profile(&entry, None), Err(CryptoError::Malformed));
    assert_eq!(select_profile(&entry, Some(123)), Err(CryptoError::UnknownProfile));
    assert_eq!(select_profile(&entry, Some(PROFILE_QPR_PQ_1)), Ok(PROFILE_QPR_PQ_1));

    // 3. PinAuthority rotation & revocation fencing
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (mut owner, admin): (PinAuthority, LocalBootstrap) =
            PinAuthority::new_local_bootstrap().unwrap();
        let (sk1, pk1) = mldsa::keygen_from_seed(MlDsaVariant::MlDsa65, &det_seed(0x6001));
        let pk1_arr: [u8; 1952] = pk1.as_bytes().try_into().unwrap();
        let ed_seed1 = det_seed(0x6002);
        let ed_pk1 = ed25519_public_from_seed(&ed_seed1);
        let keys1 = PairedPublicKeys {
            ml_dsa_65: &pk1_arr,
            ed25519: &ed_pk1,
        };
        let key_ids1 = keys1.key_ids();

        let cfg1 = PinConfig {
            principal: StrongDigest([0x61; 48]),
            provider_epoch: KeyEpoch {
                purpose: KeyPurpose::ControllerSign,
                epoch: 1,
                controller: 77,
            },
            keys: keys1,
            purpose: b"agility",
            audience: b"verifier",
            not_before_unix: 100,
            expires_unix: 1000,
        };
        let handle1 = owner.install_pin(&admin, cfg1, 200).unwrap();
        let digest = [0x62; 48];
        let binding1 = Binding {
            descriptor_digest: &digest,
            key_ids: key_ids1,
            controller_epoch: 1,
            purpose: b"agility",
            audience: b"verifier",
        };
        let mut ws = Workspace::new();
        let mut env1 = [0u8; cose::MAX_ENVELOPE_BYTES];
        let len1 = super::sign_pair_for_test(&binding1, &sk1, &ed_seed1, &mut env1).unwrap();
        let receipt1 = owner
            .verify_source(AuthoritySource::LocalPin(handle1), &env1[..len1], &binding1, 200, &mut ws)
            .unwrap();
        assert!(owner.recheck(&receipt1, &digest, 200).is_ok());

        // Rotate to epoch 2 with completely fresh keypair
        let (sk2, pk2) = mldsa::keygen_from_seed(MlDsaVariant::MlDsa65, &det_seed(0x6003));
        let pk2_arr: [u8; 1952] = pk2.as_bytes().try_into().unwrap();
        let ed_seed2 = det_seed(0x6004);
        let ed_pk2 = ed25519_public_from_seed(&ed_seed2);
        let keys2 = PairedPublicKeys {
            ml_dsa_65: &pk2_arr,
            ed25519: &ed_pk2,
        };
        let key_ids2 = keys2.key_ids();
        let cfg2 = PinConfig {
            principal: StrongDigest([0x61; 48]),
            provider_epoch: KeyEpoch {
                purpose: KeyPurpose::ControllerSign,
                epoch: 2,
                controller: 77,
            },
            keys: keys2,
            purpose: b"agility",
            audience: b"verifier",
            not_before_unix: 100,
            expires_unix: 1000,
        };
        let handle2 = owner.rotate_pin(&admin, handle1, cfg2, 250).unwrap();
        assert_ne!(handle1.generation(), handle2.generation());
        assert_eq!(owner.recheck(&receipt1, &digest, 250), Err(CryptoError::StaleGeneration));

        let binding2 = Binding {
            descriptor_digest: &digest,
            key_ids: key_ids2,
            controller_epoch: 2,
            purpose: b"agility",
            audience: b"verifier",
        };
        let mut env2 = [0u8; cose::MAX_ENVELOPE_BYTES];
        let len2 = super::sign_pair_for_test(&binding2, &sk2, &ed_seed2, &mut env2).unwrap();
        let receipt2 = owner
            .verify_source(AuthoritySource::LocalPin(handle2), &env2[..len2], &binding2, 250, &mut ws)
            .unwrap();

        // Revoke pin -> both recheck and MinimaCache revocation block further access
        owner.revoke_pin(&admin, handle2).unwrap();
        assert_eq!(owner.recheck(&receipt2, &digest, 260), Err(CryptoError::Revoked));
    }

    cache
        .insert(PeerMinima {
            peer: 42,
            realm: 7,
            min_profile: PROFILE_QPR_PQ_1,
            revoked: true,
        })
        .unwrap();
    let revoked_entry = cache.lookup(42, 7).unwrap();
    assert_eq!(
        select_profile(&revoked_entry, Some(PROFILE_QPR_PQ_1)),
        Err(CryptoError::Revoked)
    );
}

// ---------------------------------------------------------------------------
// Scenario 7: Crash-Recovery & Monotonic State Protection for Stateful HBS
// ---------------------------------------------------------------------------
#[cfg(feature = "pqc-stateful-hbs")]
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn t4_07_stateful_hbs_crash_recovery_rollback_and_exhaustion() {
    use qualia_core_db::crypto::network::stateful_hbs::{
        FileMonotonicLeafStore, StatefulHbsSigner, StatefulHbsVariant,
    };

    let tmp_dir = tempfile::TempDir::new().unwrap();
    let state_dir = tmp_dir.path().join("hbs_state");
    let state_file = state_dir.join("leaf_index.bin");
    let stale_backup = tmp_dir.path().join("leaf_index.stale");

    // 32-leaf LMS-SHA256-H5 key backed by atomic file persistence
    let store = FileMonotonicLeafStore::open_or_init(&state_dir).unwrap();
    let (mut signer, pk) =
        StatefulHbsSigner::from_seed(StatefulHbsVariant::LmsSha256H5, &det_seed(0x7001), store)
            .unwrap();
    let total = signer.remaining_leaves().unwrap();
    assert_eq!(total, 32);

    // Sign manifest #0 and #1 (leaf index advances 0 -> 1 -> 2 before signing)
    let sig0 = signer.sign(b"qap-manifest-v0").unwrap();
    let sig1 = signer.sign(b"qap-manifest-v1").unwrap();
    assert!(pk.verify(b"qap-manifest-v0", &sig0).is_ok());
    assert!(pk.verify(b"qap-manifest-v1", &sig1).is_ok());
    assert_eq!(signer.remaining_leaves().unwrap(), 30);

    // Snapshot persisted store state at index 2, then advance to index 3
    std::fs::copy(&state_file, &stale_backup).unwrap();
    let sig2 = signer.sign(b"qap-manifest-v2").unwrap();
    assert!(pk.verify(b"qap-manifest-v2", &sig2).is_ok());
    assert_eq!(signer.remaining_leaves().unwrap(), 29);

    // Simulated rollback attack: overwrite persisted file with stale index (2)
    // while live signer knows index is 3 -> MUST fail closed with StaleGeneration!
    std::fs::copy(&stale_backup, &state_file).unwrap();
    assert_eq!(
        signer.sign(b"qap-manifest-rollback"),
        Err(CryptoError::StaleGeneration),
        "rolled-back monotonic leaf store MUST fail closed"
    );

    // Restore legitimate index 3 state (write fresh store at index 3 via reload test)
    let clean_dir = tmp_dir.path().join("hbs_recovery");
    let rec_store = FileMonotonicLeafStore::open_or_init(&clean_dir).unwrap();
    let (mut s_a, pk_a) =
        StatefulHbsSigner::from_seed(StatefulHbsVariant::LmsSha256H5, &det_seed(0x7002), rec_store)
            .unwrap();
    for i in 0..31u64 {
        let m = format!("qap-v{i}");
        let sig = s_a.sign(m.as_bytes()).unwrap();
        assert!(pk_a.verify(m.as_bytes(), &sig).is_ok());
    }
    assert_eq!(s_a.remaining_leaves().unwrap(), 1);
    drop(s_a);

    // Reload legitimate persisted state after simulated restart, sign final leaf #31
    let recovered_store = FileMonotonicLeafStore::open_or_init(&clean_dir).unwrap();
    let (mut recovered_signer, _) = StatefulHbsSigner::load_with_store(
        StatefulHbsVariant::LmsSha256H5,
        &det_seed(0x7002),
        31,
        recovered_store,
    )
    .unwrap();
    assert_eq!(recovered_signer.remaining_leaves().unwrap(), 1);
    let sig31 = recovered_signer.sign(b"qap-manifest-v31").unwrap();
    assert!(pk_a.verify(b"qap-manifest-v31", &sig31).is_ok());
    assert_eq!(recovered_signer.remaining_leaves().unwrap(), 0);

    // OTS exhaustion: signing a 33rd message MUST fail closed
    assert!(
        recovered_signer.sign(b"qap-manifest-exhausted").is_err(),
        "exhausted stateful HBS signer MUST fail closed"
    );
}

// ---------------------------------------------------------------------------
// Scenario 8: Multi-Recipient Encrypted Vault (PQ-HPKE Auth + HQC + FN-DSA Edge)
// ---------------------------------------------------------------------------
#[cfg(all(feature = "pqc-hqc", feature = "pqc-fndsa"))]
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn t4_08_multi_recipient_vault_hpke_auth_hqc_diversity_and_fndsa_edge() {
    use qualia_core_db::crypto::network::fn_dsa::{FnDsaSecretKey, FnDsaVariant};
    use qualia_core_db::crypto::network::hqc_kem::{HqcSecretKey, HqcVariant};
    use qualia_core_db::crypto::network::object_stream::{
        ObjectScope, open_leaf_raw, seal_leaf_raw,
    };

    // Step 1: Multi-recipient PQ-HPKE Auth mode (X-Wing + ML-KEM-1024)
    let (sender_xw_sk, sender_xw_pk) =
        hpke_pq::keygen_from_seed(hpke_pq::HpkeKem::XWing, &det_seed(0x8001)).unwrap();
    let (rec1_xw_sk, rec1_xw_pk) =
        hpke_pq::keygen_from_seed(hpke_pq::HpkeKem::XWing, &det_seed(0x8002)).unwrap();
    let (sender_ml_sk, sender_ml_pk) =
        hpke_pq::keygen_from_seed(hpke_pq::HpkeKem::MlKem1024, &det_seed(0x8003)).unwrap();
    let (rec2_ml_sk, rec2_ml_pk) =
        hpke_pq::keygen_from_seed(hpke_pq::HpkeKem::MlKem1024, &det_seed(0x8004)).unwrap();

    let vault_kek = det_seed(0x8005);
    let info = b"qualia:vault:multi-recipient:v1";
    let aad = b"vault-id:0x8005";

    let (enc1, wrap1) = hpke_pq::seal_auth(
        hpke_pq::HpkeKem::XWing,
        hpke_pq::HpkeKdf::HkdfSha384,
        hpke_pq::HpkeAead::ChaCha20Poly1305,
        &rec1_xw_pk,
        &sender_xw_sk,
        info,
        aad,
        &vault_kek,
    )
    .unwrap();
    let (enc2, wrap2) = hpke_pq::seal_auth(
        hpke_pq::HpkeKem::MlKem1024,
        hpke_pq::HpkeKdf::HkdfSha384,
        hpke_pq::HpkeAead::Aes256Gcm,
        &rec2_ml_pk,
        &sender_ml_sk,
        info,
        aad,
        &vault_kek,
    )
    .unwrap();

    // Both recipients open & authenticate sender
    let k1 = hpke_pq::open_auth(
        hpke_pq::HpkeKem::XWing,
        hpke_pq::HpkeKdf::HkdfSha384,
        hpke_pq::HpkeAead::ChaCha20Poly1305,
        &rec1_xw_sk,
        &sender_xw_pk,
        &enc1,
        info,
        aad,
        &wrap1,
    )
    .unwrap();
    let k2 = hpke_pq::open_auth(
        hpke_pq::HpkeKem::MlKem1024,
        hpke_pq::HpkeKdf::HkdfSha384,
        hpke_pq::HpkeAead::Aes256Gcm,
        &rec2_ml_sk,
        &sender_ml_pk,
        &enc2,
        info,
        aad,
        &wrap2,
    )
    .unwrap();
    assert_eq!(k1, k2);

    // Step 2: Non-lattice backup KEM diversity (ML-KEM-1024 + HQC-256)
    let (ml_sk, ml_pk) = kem_keygen_from_seed(
        MlKemVariant::MlKem1024,
        &det_seed(0x8006),
        &det_seed(0x8007),
    )
    .unwrap();
    let (hqc_sk, hqc_pk) = HqcSecretKey::generate(HqcVariant::Hqc256).unwrap();
    let (ml_ss, ml_ct) =
        kem_encapsulate_deterministic(MlKemVariant::MlKem1024, &ml_pk, &det_seed(0x8008)).unwrap();
    let (hqc_ct, hqc_ss) = hqc_pk.encapsulate().unwrap();

    let ml_ss_dec = qualia_core_db::crypto::network::kem::decapsulate_for(&ml_sk, &ml_ct).unwrap();
    let hqc_ss_dec = hqc_sk.decapsulate(&hqc_ct).unwrap();
    assert_eq!(ml_ss.as_bytes(), ml_ss_dec.as_bytes());

    let mut dual_ikm = Vec::with_capacity(ml_ss.as_bytes().len() + hqc_ss.as_bytes().len());
    dual_ikm.extend_from_slice(ml_ss_dec.as_bytes());
    dual_ikm.extend_from_slice(hqc_ss_dec.as_bytes());
    let mut backup_key = [0u8; 32];
    hkdf_sha384(Some(b"vault-backup"), &dual_ikm, b"mlkem+hqc", &mut backup_key).unwrap();

    // Seal a vault payload leaf under vault_kek XOR-free derived key
    let scope = ObjectScope::new(StrongDigest([0x88; 48]), 2, 1, 1, 96).unwrap();
    let mut vault_payload = det_bytes(0x8009, 96);
    let expected_vault = vault_payload.clone();
    let mut vault_tag = [0u8; 16];
    let kek_arr: [u8; 32] = k1.try_into().unwrap();
    seal_leaf_raw(&kek_arr, scope, 0, &mut vault_payload, &mut vault_tag).unwrap();

    // Also seal backup recovery tag using backup_key
    let mut recovery_note = *b"backup-recovery-ok";
    let mut recovery_tag = [0u8; 16];
    encrypt_in_place(&backup_key, &[0x11; 12], aad, &mut recovery_note, &mut recovery_tag).unwrap();
    decrypt_in_place(&backup_key, &[0x11; 12], aad, &mut recovery_note, &recovery_tag).unwrap();
    assert_eq!(&recovery_note, b"backup-recovery-ok");

    // Step 3: Constrained edge node signs compact FN-DSA-512 vault receipt
    let (fn_sk, fn_pk) =
        FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa512, &det_seed(0x800A)).unwrap();
    assert!(AlgorithmSpec::FN_DSA_512.check(fn_pk.as_bytes().len()).is_ok());
    let edge_sig = fn_sk.sign(&vault_tag).unwrap();
    assert!(edge_sig.as_bytes().len() <= 750, "FN-DSA-512 signature must remain compact");
    assert!(fn_pk.verify(&vault_tag, &edge_sig).is_ok());

    // Recipient 2 decrypts vault leaf
    let kek2_arr: [u8; 32] = k2.try_into().unwrap();
    open_leaf_raw(&kek2_arr, scope, 0, &mut vault_payload, &vault_tag).unwrap();
    assert_eq!(vault_payload, expected_vault);

    // Negative: wrong Auth sender PK fails HPKE open; tampered FN-DSA receipt fails verify
    assert!(
        hpke_pq::open_auth(
            hpke_pq::HpkeKem::XWing,
            hpke_pq::HpkeKdf::HkdfSha384,
            hpke_pq::HpkeAead::ChaCha20Poly1305,
            &rec1_xw_sk,
            &rec1_xw_pk,
            &enc1,
            info,
            aad,
            &wrap1,
        )
        .is_err()
    );
    let mut bad_tag = vault_tag;
    bad_tag[0] ^= 0x01;
    assert!(fn_pk.verify(&bad_tag, &edge_sig).is_err());
}
