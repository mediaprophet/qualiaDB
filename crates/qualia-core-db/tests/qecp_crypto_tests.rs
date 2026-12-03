//! Integration tests for QECP (`Ed25519 + ML-DSA-87`), `ML-KEM-768 + X25519` envelopes,
//! `did:qi` QECP controller lifecycle, WireGuard `psk2` derivation, `.10d`/`.hmc` QECP
//! provenance, `KeyRotator`, and VibeScript `crypto.*` host operations.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use qualia_core_db::bundle::cbor_ld_manifest::{AcousticAnchors, CommonsObligation};
use qualia_core_db::bundle::entity_compiler::{compile_entity, EntityCompileInput};
use qualia_core_db::bundle::entity_verifier::verify_entity_bundle;
use qualia_core_db::container_10d::provenance_section::{
    decode_provenance_section, encode_provenance_section, encoded_len, validate_provenance,
    validate_provenance_strict_qecp, ProvenanceSidecar,
};
use qualia_core_db::crypto::network::errors::CryptoError;
use qualia_core_db::crypto::network::mldsa87;
use qualia_core_db::crypto::network::qecp::{
    encode_signed_bundle87, sign_qecp87_deterministic, verify_qecp87, verify_signed_bundle87,
    QecpProof87, QecpProofRef, QecpSecretKey87, QECP_BUNDLE87_WIRE_LEN,
};
use qualia_core_db::crypto::network::types::ML_DSA_87_SIG_LEN;
#[cfg(feature = "sanctuary-crypto")]
use qualia_core_db::crypto::sanctuary_audit::{open_sealed_pq, seal_to_pq, PqAuditKeypair};
use qualia_core_db::did_qi::{
    create_qecp, deactivate_qecp, read_qecp, update_qecp, DidQi, QiDocument, QiError, QiStore,
};
use qualia_core_db::p2p::wireguard_userspace::{
    derive_wg_pq_psk, generate_keypair as generate_wg_keypair, new_pq_tunnel,
};
use qualia_core_db::poet_host::PoetSnapshot;
use qualia_core_db::specialized_libs::cryptographic_library::{
    CryptographicLibrary, KeyAlgorithm, KeyGenerator, KeyManager, KeyType, SecurityLevel,
    SignatureEngine,
};
use qualia_core_db::NQuin;
use std::collections::HashMap;

#[test]
fn qecp87_dual_proof_and_sentinel_ref() {
    let (mldsa_sk, mldsa_pk) = mldsa87::keygen_from_seed(&[0x42; 32]);
    let mut raw_sig = [0u8; ML_DSA_87_SIG_LEN];
    mldsa87::sign_deterministic(&mldsa_sk, b"payload", b"ctx-1", &mut raw_sig).unwrap();
    assert!(mldsa87::verify(&mldsa_pk, b"payload", b"ctx-1", &raw_sig).is_ok());

    let (sk, pk) = QecpSecretKey87::derive_from_master_seed(&[0x5A; 32], b"integration-test");
    let mut proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(&sk, b"qap-manifest", b"qap.v1", &mut proof).unwrap();
    assert!(verify_qecp87(&pk, b"qap-manifest", b"qap.v1", &proof).is_ok());

    let mut bad_pq = proof;
    bad_pq.mldsa87_sig[250] ^= 0x01;
    assert_eq!(
        verify_qecp87(&pk, b"qap-manifest", b"qap.v1", &bad_pq),
        Err(CryptoError::Unauthorized)
    );

    let mut bad_ed = proof;
    bad_ed.ed25519_sig[7] ^= 0x80;
    assert_eq!(
        verify_qecp87(&pk, b"qap-manifest", b"qap.v1", &bad_ed),
        Err(CryptoError::Unauthorized)
    );

    let mut bundle = [0u8; QECP_BUNDLE87_WIRE_LEN];
    encode_signed_bundle87(&pk, &proof, &mut bundle);
    let fp = pk.fingerprint32();
    assert_eq!(
        verify_signed_bundle87(&bundle, b"qap-manifest", b"qap.v1", Some(&fp)).unwrap(),
        pk
    );
    assert!(verify_signed_bundle87(&bundle, b"qap-manifest", b"qap.v1", Some(&[0xEE; 32])).is_err());

    let pref = QecpProofRef::from_verified_proof87(99, &pk, &proof, 1_765_000_000);
    let quin = pref.to_nquin(0x10);
    assert_eq!(
        quin.parity,
        NQuin::calculate_parity(
            quin.subject,
            quin.predicate,
            quin.object,
            quin.context,
            quin.metadata
        )
    );
}

#[cfg(feature = "sanctuary-crypto")]
#[test]
fn sanctuary_pq_sealed_box_mlkem768_x25519() {
    let kp = PqAuditKeypair::from_xwing_seed(&[0x3C; 64]);
    let wrong_kp = PqAuditKeypair::from_xwing_seed(&[0x99; 64]);
    let msg = b"sanctuary record sealed with ML-KEM-768 + X25519";

    let sealed = seal_to_pq(&kp.public, msg, b"aad:1").unwrap();
    let opened = open_sealed_pq(&kp, &sealed, b"aad:1").unwrap();
    assert_eq!(opened, msg);
    assert!(open_sealed_pq(&wrong_kp, &sealed, b"aad:1").is_err());

    let mut tampered = sealed;
    tampered[40] ^= 0x01;
    assert!(open_sealed_pq(&kp, &tampered, b"aad:1").is_err());
}

#[test]
fn key_rotator_pqc_and_signature_engine_algorithm_enforcement() {
    let mut library = CryptographicLibrary::new();
    library.initialize().unwrap();

    let _ = library
        .generate_mldsa_key_pair("rot_test".to_string(), SecurityLevel::High)
        .unwrap();
    let rotated = library.rotate_key("rot_test_private").unwrap().result;
    assert_eq!(rotated.key_data.len(), 4032);
    assert!(rotated.key_data[32..].iter().any(|&b| b != 0));

    let mut km = KeyManager::new();
    km.initialize().unwrap();
    let mut sig_engine = SignatureEngine::new();
    sig_engine.initialize().unwrap();

    // Verify rotated ML-DSA key derives valid public key and signs/verifies cleanly
    let mut kg = KeyGenerator::new();
    kg.initialize().unwrap();
    let rotated_pub = kg.derive_public_key(&rotated, "rot_test_pub".to_string()).unwrap();
    let rot_sig = sig_engine.sign_data(&rotated, b"rotated-msg").unwrap();
    assert!(sig_engine
        .verify_signature(&rotated_pub, &rot_sig, b"rotated-msg")
        .unwrap());

    // QECP (Ed25519 + ML-DSA-87) keypair generation, signing, and verification
    let (qecp_priv, qecp_pub) = km
        .generate_key_pair(
            "qecp_lib".to_string(),
            KeyType::Private,
            KeyAlgorithm::QECP,
            SecurityLevel::TopSecret,
        )
        .unwrap();
    let sig = sig_engine.sign_data(&qecp_priv, b"hello-qecp").unwrap();
    assert!(sig_engine
        .verify_signature(&qecp_pub, &sig, b"hello-qecp")
        .unwrap());

    // Symmetric AES key must fail closed on sign_data (no wildcard Ed25519 fallback)
    let aes_key = kg
        .generate_key(
            "aes_sym".to_string(),
            KeyType::Symmetric,
            KeyAlgorithm::AES,
            SecurityLevel::High,
        )
        .unwrap();
    assert!(sig_engine.sign_data(&aes_key, b"forbidden").is_err());
}

#[derive(Default)]
struct MemQiStore {
    records: HashMap<[u8; 32], (u64, Vec<u8>)>,
}

impl QiStore for MemQiStore {
    fn put(&mut self, id: &DidQi, generation: u64, signed_bytes: &[u8]) -> Result<(), QiError> {
        self.records
            .insert(id.0, (generation, signed_bytes.to_vec()));
        Ok(())
    }

    fn get(&self, id: &DidQi, out: &mut [u8]) -> Result<(u64, usize), QiError> {
        let (g, bytes) = self.records.get(&id.0).ok_or(QiError::NotFound)?;
        if out.len() < bytes.len() {
            return Err(QiError::BufferTooSmall);
        }
        out[..bytes.len()].copy_from_slice(bytes);
        Ok((*g, bytes.len()))
    }
}

#[test]
fn did_qi_qecp_and_container_provenance() {
    let mut store = MemQiStore::default();
    let (ctrl, pk) = QecpSecretKey87::derive_from_master_seed(&[0x11; 32], b"did:qi");
    let (other, _) = QecpSecretKey87::derive_from_master_seed(&[0x22; 32], b"did:qi");

    let id = create_qecp(&mut store, &ctrl, &QiDocument::empty()).unwrap();
    let mut doc = QiDocument::empty();
    let (gen0, read_pk) = read_qecp(&store, &id, &mut doc).unwrap();
    assert_eq!(gen0, 0);
    assert_eq!(read_pk, pk);
    assert_eq!(
        update_qecp(&mut store, &other, &id, &doc),
        Err(QiError::ControllerMismatch)
    );
    assert_eq!(update_qecp(&mut store, &ctrl, &id, &doc).unwrap(), 1);
    assert_eq!(deactivate_qecp(&mut store, &ctrl, &id).unwrap(), 2);

    let sidecar = ProvenanceSidecar::new(b"glb-bytes".to_vec(), "model/gltf-binary", "CC-BY-NC-ND-4.0")
        .with_metadata(b"{}".to_vec(), 1_765_000_000, [0xAA; 32])
        .with_qecp_attestation(&ctrl)
        .unwrap();
    let mut enc = vec![0u8; encoded_len(&sidecar)];
    encode_provenance_section(&sidecar, &mut enc).unwrap();
    let view = decode_provenance_section(&enc).unwrap();
    assert_eq!(
        validate_provenance_strict_qecp(&view, Some(&pk.fingerprint32())).unwrap(),
        pk
    );
    let mut bad_sidecar = sidecar;
    bad_sidecar.vc[100] ^= 0xFF;
    let mut bad_enc = vec![0u8; encoded_len(&bad_sidecar)];
    encode_provenance_section(&bad_sidecar, &mut bad_enc).unwrap();
    let bad_view = decode_provenance_section(&bad_enc).unwrap();
    assert!(validate_provenance(&bad_view).is_err());

    let mut compiled = compile_entity(EntityCompileInput {
        credential_id: "urn:uuid:qecp-hmc-01".to_string(),
        issuer_did: "did:qi:test".to_string(),
        issuance_date: "2026-12-03T00:00:00Z".to_string(),
        subject_id: "urn:qualia:taxon:test".to_string(),
        entity_type: "DarwinianTaxon".to_string(),
        procedural_seed: "hmc://seeds/leaf".to_string(),
        acoustic_anchors: AcousticAnchors::default(),
        verification_method: "did:qi:test#qecp-1".to_string(),
        proof_value: String::new(),
        commons_obligation: Some(CommonsObligation {
            licence_class: "SocialPermissiveCommons".to_string(),
            production_cost_cents: 1_000,
            roi_cap_percent: 20,
            accumulated_pool_cents: 1_200,
            transaction_cost_per_mib_cents: 1,
            perpetual_fees_prohibited: true,
        }),
        surf1_bytes: vec![0x14; 512],
        impo1_bytes: vec![0x13; 1024],
        mesh2_decimated_bytes: None,
        mesh1_hero_bytes: vec![0x01; 4096],
    })
    .unwrap();
    compiled.manifest.sign_qecp(&ctrl).unwrap();
    assert_eq!(
        compiled
            .manifest
            .verify_qecp_proof(Some(&pk.fingerprint32()))
            .unwrap(),
        pk
    );
    let _ = verify_entity_bundle(&compiled.bundle_bytes);
}

#[test]
fn wireguard_pq_psk2_and_poet_vibe_crypto_qecp() {
    let alice = generate_wg_keypair();
    let bob = generate_wg_keypair();
    let ikm = [0xABu8; 64];
    let psk_a = derive_wg_pq_psk(&ikm, &alice.public, &bob.public).unwrap();
    let psk_b = derive_wg_pq_psk(&ikm, &bob.public, &alice.public).unwrap();
    assert_eq!(psk_a, psk_b);
    assert!(new_pq_tunnel(&alice, bob.public, [0u8; 32], 1).is_err());
    assert!(new_pq_tunnel(&alice, bob.public, psk_a, 1).is_ok());

    let mut host = PoetSnapshot::default();
    let src = r#"
        requires [ capability("crypto.generate_key"), capability("crypto.sign"), capability("crypto.verify") ];
        effect fn test_qecp() {
            let k = crypto.generate_key("QECP");
            let sig = crypto.sign(k.key_id, "human-rights-attestation");
            let ok = crypto.verify(k.public_key, "human-rights-attestation", sig);
            let bad = crypto.verify(k.public_key, "tampered", sig);
            return { ok: ok, bad: bad, alg: k.algorithm };
        }
    "#;
    let prog = vibe::parse_program(src).unwrap();
    let mut env = vibe::Env::default();
    let res = vibe::eval_function(&prog, "test_qecp", Vec::new(), &mut host, &mut env).unwrap();
    let formatted = format!("{res:?}");
    assert!(formatted.contains("Bool(true)"));
    assert!(formatted.contains("Bool(false)"));
    assert!(formatted.contains("QECP"));
}
