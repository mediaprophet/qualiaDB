//! Unit tests for `anchor_pqc_bindings` (`WP-ANCHOR-11`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;
use crate::crypto::network::qecp::QecpSecretKey87;
use crate::did_qi::QiDocument;

fn canonical_test_did(seed_byte: u8, domain: &[u8]) -> (QecpSecretKey87, String, InMemoryQiStore) {
    let (sk, _) = QecpSecretKey87::derive_from_master_seed(&[seed_byte; 32], domain);
    let mut store = InMemoryQiStore::default();
    let (_, did) =
        QecpAnchorCustodyEngine::create_controller_did(&mut store, &sk, &QiDocument::empty())
            .expect("create canonical did:qi");
    (sk, did, store)
}

#[test]
fn custody_engine_commit_genesis_seed_and_six_stage_transitions() {
    let anchor = b"\xF9\xAD\x14TEST_ANCHOR_FRAME";
    let salt = [0xA1u8; 32];
    let c_i = QecpAnchorCustodyEngine::commit_anchor(anchor, &salt).expect("commit anchor");

    let mut expected_hasher = blake3::Hasher::new();
    expected_hasher.update(b"ANCHOR-POS-COMMIT-V1\0");
    expected_hasher.update(anchor);
    expected_hasher.update(&salt);
    assert_eq!(c_i, *expected_hasher.finalize().as_bytes());
    assert!(QecpAnchorCustodyEngine::verify_anchor_commitment(anchor, &salt, &c_i).is_ok());
    assert_eq!(
        QecpAnchorCustodyEngine::verify_anchor_commitment(anchor, &[0xBBu8; 32], &c_i),
        Err(AnchorBindingError::CommitmentMismatch)
    );
    assert_eq!(
        QecpAnchorCustodyEngine::commit_anchor(anchor, &[0u8; 32]),
        Err(AnchorBindingError::InvalidSalt)
    );

    let (pos_sk, pos_did, _) = canonical_test_did(0x11, b"pos");
    let (buyer_sk, buyer_did, _) = canonical_test_did(0x22, b"buyer");
    let (retailer_sk, retailer_did, _) = canonical_test_did(0x33, b"retailer");
    let (_, buyer2_did, _) = canonical_test_did(0x44, b"buyer2");
    let (buyer2_sk, _, _) = canonical_test_did(0x44, b"buyer2");
    let buyer2_pk = buyer2_sk.public_key().unwrap();

    let receipt = QecpAnchorCustodyEngine::issue_purchase_receipt(
        &pos_sk,
        &pos_did,
        "POS-001",
        c_i,
        [0x77u8; 32],
        "https://untp.example/dpp/1",
        1_765_000_000,
    )
    .expect("issue receipt");
    assert!(QecpAnchorCustodyEngine::verify_purchase_receipt(&receipt, None).is_ok());

    let mut tampered_receipt = receipt.clone();
    tampered_receipt.sale_commitment_c_i[0] ^= 0x01;
    assert!(QecpAnchorCustodyEngine::verify_purchase_receipt(&tampered_receipt, None).is_err());

    let mut sk_0_seed = [0x55u8; 32];
    let genesis_seed = GenesisSeed32::from_bytes(sk_0_seed).unwrap();
    let (_, pk_0) = QecpAnchorCustodyEngine::derive_genesis_keypair(&genesis_seed).unwrap();
    let rot = QecpAnchorCustodyEngine::rotate_genesis_to_active_vault(
        "ITEM-1",
        c_i,
        &mut sk_0_seed,
        &buyer_did,
        &buyer_sk,
        1_765_000_100,
    )
    .expect("rotate pk_0 -> pk_1");
    assert_eq!(sk_0_seed, [0u8; 32], "sk_0_seed must be volatile-zeroized");
    assert!(QecpAnchorCustodyEngine::verify_key_rotation(&rot, Some(&pk_0), None).is_ok());

    let new_c_i = QecpAnchorCustodyEngine::commit_anchor(anchor, &[0xC2u8; 32]).unwrap();
    let mut rep_seed = [0x66u8; 32];
    let rel = QecpAnchorCustodyEngine::issue_custody_relinquish(
        "REL-1",
        "ITEM-1",
        &buyer_did,
        &buyer_sk,
        &retailer_did,
        &retailer_sk,
        c_i,
        new_c_i,
        pk_0,
        &mut rep_seed,
        1_765_000_200,
    )
    .expect("issue relinquish");
    assert_eq!(rep_seed, [0u8; 32]);
    assert!(QecpAnchorCustodyEngine::verify_custody_relinquish(&rel, None, None).is_ok());

    let mut bad_rel = rel.clone();
    bad_rel.replacement_genesis_pk_0 = bad_rel.old_genesis_pk_0;
    assert_eq!(
        QecpAnchorCustodyEngine::verify_custody_relinquish(&bad_rel, None, None),
        Err(AnchorBindingError::InvalidStageTransition)
    );

    let xfer = QecpAnchorCustodyEngine::issue_custody_transfer(
        "XFER-1",
        "ITEM-1",
        &buyer_did,
        &buyer_sk,
        CustodyTransferTarget::PeerRecipient {
            recipient_did: buyer2_did,
            recipient_pk_2: buyer2_pk,
        },
        true,
        1_765_000_300,
    )
    .expect("issue transfer");
    assert!(QecpAnchorCustodyEngine::verify_custody_transfer(&xfer, None).is_ok());
}

#[test]
fn hpke_child_capsule_seals_within_4096_and_fails_closed() {
    let uuid = AnvilNp64DeviceUuid([0x42u8; 16]);
    let wrong_uuid = AnvilNp64DeviceUuid([0x99u8; 16]);
    for sealer in [
        HpkePqChildCapsuleSealer::new_xwing(),
        HpkePqChildCapsuleSealer::new_cnsa2_mlkem1024(),
    ] {
        let (sk, pk) = sealer.derive_epoch_keypair(&[0x19u8; 32]).unwrap();
        let payload = b"firstName=Ava;guardianPhone=+61400123456;alerts=PeanutAnaphylaxis";
        let sealed = sealer
            .seal_capsule(&pk, "epoch-2026-12-07", &uuid, payload)
            .expect("seal capsule");
        assert!(sealed.len() <= NFC_BUTTON_MAX_BYTES);

        let opened = sealer
            .unseal_capsule(&sk, "epoch-2026-12-07", &uuid, sealed.as_bytes())
            .expect("unseal capsule");
        assert_eq!(opened, payload);

        assert_eq!(
            sealer.unseal_capsule(&sk, "epoch-2026-12-08", &uuid, sealed.as_bytes()),
            Err(AnchorBindingError::EpochMismatch)
        );
        assert!(sealer
            .unseal_capsule(&sk, "epoch-2026-12-07", &wrong_uuid, sealed.as_bytes())
            .is_err());

        let mut tampered = sealed.as_bytes().to_vec();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(sealer
            .unseal_capsule(&sk, "epoch-2026-12-07", &uuid, &tampered)
            .is_err());

        let oversized = vec![0x41u8; sealer.max_plaintext_bytes() + 1];
        assert!(matches!(
            sealer.seal_capsule(&pk, "epoch-2026-12-07", &uuid, &oversized),
            Err(AnchorBindingError::PayloadTooLarge { .. })
        ));
    }
}

#[test]
fn bioseal_archival_and_pq_sd_bindings_fail_closed() {
    // 1. QecpBioSealBinder
    assert_eq!(
        RawTemplateExportForbidden::reject_if_permitted(true),
        Err(AnchorBindingError::RawTemplateForbidden)
    );
    let (sk, did, _) = canonical_test_did(0x5A, b"bioseal");
    let binder = QecpBioSealBinder;
    let salt_a = [0x31u8; 32];
    let salt_b = [0x32u8; 32];
    let h_a = QecpBioSealBinder::hash_morph_salt_for_context(&salt_a, "did:qi:peerA", "ctx-a")
        .unwrap();
    let h_b = QecpBioSealBinder::hash_morph_salt_for_context(&salt_b, "did:qi:peerB", "ctx-b")
        .unwrap();
    assert_ne!(h_a, h_b);

    let bound = binder
        .bind_commitment(
            &sk,
            &BioSealCommitmentRequest {
                controller_did: &did,
                relationship_peer_did: "did:qi:peerA",
                context_id: "ctx-a",
                r_commit: [0x11u8; 32],
                morph_salt_hash: h_a,
                helper_digest: [0x22u8; 32],
                raw_template_export_permitted: RawTemplateExportForbidden::forbidden(),
            },
        )
        .unwrap();
    assert!(binder.verify_binding(&bound, None).is_ok());

    let mut tampered_bound = bound.clone();
    tampered_bound.context_id = "ctx-b".to_string();
    assert!(binder.verify_binding(&tampered_bound, None).is_err());

    // 2. SlhDsaArchivalRootSealer (fast 128s for quick unit check + 256s in E2E)
    let sealer = SlhDsaArchivalRootSealer::new_fast_verification_128s();
    #[cfg(feature = "pqc-slh-dsa")]
    {
        let (slh_sk, slh_pk) = sealer.keygen_from_seed(&[0x71u8; 32]).unwrap();
        let (_, peer_did, _) = canonical_test_did(0x5B, b"peer");
        let ts = BitemporalTimestamps {
            original_created_at_unix: 1_765_000_000,
            original_modified_at_unix: 1_765_000_100,
            sanctuary_ingested_at_unix: 1_765_000_200,
            archived_superseded_at_unix: 1_765_000_300,
        };
        let witness_in = QarLiveCallWitnessInput {
            local_did_qi: &did,
            remote_did_qi: &peer_did,
            call_session_id: "CALL-001",
            statement_sha256: [0x88u8; 32],
            photon_loop_latency_ms: 14.5,
            rppg_liveness_pad_score: 0.94,
            raw_video_archived: false,
            raw_audio_archived: false,
            timestamps: ts,
            epoch: 1,
        };
        let seal = sealer
            .seal_live_call_witness_root(&slh_sk, &witness_in)
            .unwrap();
        assert!(sealer
            .verify_live_call_witness_root(&seal, &witness_in, Some(&slh_pk))
            .is_ok());
        let mut bad_witness = witness_in;
        bad_witness.statement_sha256[0] ^= 0x01;
        assert!(sealer
            .verify_live_call_witness_root(&seal, &bad_witness, Some(&slh_pk))
            .is_err());
    }
    #[cfg(not(feature = "pqc-slh-dsa"))]
    {
        assert!(matches!(
            sealer.keygen_from_seed(&[0x71u8; 32]),
            Err(AnchorBindingError::Crypto(crate::crypto::network::errors::CryptoError::Unsupported))
        ));
    }

    // 3. PqSdAclWarrantyDiscloser
    let discloser = PqSdAclWarrantyDiscloser::default();
    let issuer = discloser.issuer_from_seed(&[0x91u8; 32]).unwrap();
    let issuer_pk = issuer.public_key();
    let claims = AclSection100Claims {
        receipt_id: "RCPT-2026-42".to_string(),
        supplier_name: "WebCivics Makers Co-op".to_string(),
        supplier_abn: "51824753556".to_string(),
        supply_date: "2026-12-06".to_string(),
        batch_id: "BATCH-MERINO-09".to_string(),
        item_description: "Alpine Child Jacket".to_string(),
        price_paid_cents: 18950,
        currency: "AUD".to_string(),
        sale_commitment_c_i: [0x44u8; 32],
        untp_passport_uri: "https://untp.example/dpp/42".to_string(),
    };
    let comm = discloser
        .issue_acl_receipt_commitment(&issuer, &did, &claims)
        .unwrap();
    let pres = discloser
        .disclose_gift_warranty(&comm, b"gift-claim-nonce-1")
        .unwrap();
    assert!(discloser
        .verify_gift_warranty(&pres, &issuer_pk, b"gift-claim-nonce-1")
        .is_ok());
    assert!(!pres
        .disclosed_claims()
        .contains_key(warranty_sd::CLAIM_PRICE_PAID_CENTS));
    assert!(!pres
        .cbor_ld_bytes()
        .windows(b"18950".len())
        .any(|w| w == b"18950"));
}
