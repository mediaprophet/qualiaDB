//! End-to-End Acceptance Matrix (`WP-ANCHOR-11` / Spec v0.5.1 §11.2) for
//! Visual, Physical, Biometric & EMF Anchors over finalized QualiaDB PQC crates.
//!
//! Exercises:
//! 1. `did:qi` QECP (`Ed25519 + ML-DSA-87`) controller lifecycle + 32-byte `sk_0_seed`
//!    retail QR -> blinded POS `c_i` airlock -> `CustodyRelinquish` return escrow + Stage 6 transfer.
//! 2. `KAnonShardView` (`Anchor128` + `Anchor92`, `k >= 1024`) read-only `mmap` zero-heap
//!    lookup verified with a thread-local `#[global_allocator]` (`assert_zero_alloc`).
//! 3. Real `hpke_pq` (`X-Wing` / `ML-KEM-1024 + ChaCha20Poly1305`) offline child emergency
//!    NFC capsule seal/unseal + fail-closed rejection on wrong epoch/device AAD or 1-bit tamper.
//! 4. Real `QecpBioSealBinder` commitment binding, raw-template rejection & cross-context unlinkability.
//! 5. Real `slh_dsa` (`SLH-DSA-SHA2-256s` & `128s`) archival root signing & tamper rejection for
//!    multi-decade `.qar` custody chains and *Evidence Act* live-call witness roots.
//! 6. Real `pq_sd` (`SD-CBOR-LD`) ACL s 100(4) selective disclosure proving `supply_date` +
//!    `supplier_abn` + `batch_id` while cryptographically blinding `price_paid_cents`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::io::Write;

use qualia_core_db::anchor_pqc_bindings::{
    AclSection100Claims, AnchorBindingError, AnvilNp64DeviceUuid, BioSealCommitmentRequest,
    BitemporalTimestamps, CustodyStage, CustodyTransferTarget, GenesisSeed32,
    HpkePqChildCapsuleSealer, InMemoryQiStore, PqSdAclWarrantyDiscloser,
    QarCustodyChainRootInput, QarLiveCallWitnessInput, QecpAnchorCustodyEngine,
    QecpBioSealBinder, RawTemplateExportForbidden, SlhDsaArchivalRootSealer,
    NFC_BUTTON_MAX_BYTES,
};
use qualia_core_db::crypto::network::qecp::QecpSecretKey87;
use qualia_core_db::crypto::pq_sd::PqSdAlg;
use qualia_core_db::did_qi::QiDocument;
use qualia_core_db::q42_volume::kanon_shard::{
    build_kanon_shard, extract_shard_id, extract_shard_id_12b, pack_anchor92_12b,
    KAnonShardEntry, KAnonShardView,
};

struct CountingAllocator;

thread_local! {
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    static ALLOC_CALLS: Cell<usize> = const { Cell::new(0) };
    static ALLOC_BYTES: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        TRACKING.with(|active| {
            if active.get() {
                ALLOC_CALLS.with(|c| c.set(c.get() + 1));
                ALLOC_BYTES.with(|b| b.set(b.get() + layout.size()));
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        TRACKING.with(|active| {
            if active.get() {
                ALLOC_CALLS.with(|c| c.set(c.get() + 1));
                ALLOC_BYTES.with(|b| b.set(b.get() + new_size));
            }
        });
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

fn assert_zero_alloc<F: FnOnce()>(label: &str, f: F) {
    ALLOC_CALLS.with(|c| c.set(0));
    ALLOC_BYTES.with(|b| b.set(0));
    TRACKING.with(|active| active.set(true));
    f();
    TRACKING.with(|active| active.set(false));
    let calls = ALLOC_CALLS.with(|c| c.get());
    let bytes = ALLOC_BYTES.with(|b| b.get());
    assert_eq!(
        calls, 0,
        "Tier-1 zero-heap violation in `{label}`: {calls} allocation(s), {bytes} bytes"
    );
    assert_eq!(
        bytes, 0,
        "Tier-1 zero-heap violation in `{label}`: {bytes} bytes allocated"
    );
}

fn setup_did(
    store: &mut InMemoryQiStore,
    seed_byte: u8,
    domain: &[u8],
) -> (QecpSecretKey87, String) {
    let (sk, _) = QecpSecretKey87::derive_from_master_seed(&[seed_byte; 32], domain);
    let (_, did) =
        QecpAnchorCustodyEngine::create_controller_did(store, &sk, &QiDocument::empty())
            .expect("create QECP did:qi controller");
    (sk, did)
}

#[test]
fn e2e_did_qi_custody_lifecycle_qr_seed_airlock_and_return_escrow() {
    let mut qi_store = InMemoryQiStore::default();
    let (pos_sk, pos_did) = setup_did(&mut qi_store, 0x10, b"e2e:pos");
    let (buyer1_sk, buyer1_did) = setup_did(&mut qi_store, 0x20, b"e2e:buyer1");
    let (retailer_sk, retailer_did) = setup_did(&mut qi_store, 0x30, b"e2e:retailer");
    let (buyer2_sk, buyer2_did) = setup_did(&mut qi_store, 0x40, b"e2e:buyer2");
    let (wrong_sk, _) = QecpSecretKey87::derive_from_master_seed(&[0xEE; 32], b"e2e:wrong");

    // 1. Verify real did:qi QECP CRUD lifecycle (read -> update -> unauthorized reject -> deactivate)
    let (_, gen0, doc0, pos_pk) =
        QecpAnchorCustodyEngine::read_controller_did(&qi_store, &pos_did).expect("read did:qi");
    assert_eq!(gen0, 0);
    assert!(
        QecpAnchorCustodyEngine::update_controller_did(&mut qi_store, &wrong_sk, &pos_did, &doc0)
            .is_err()
    );
    let gen1 = QecpAnchorCustodyEngine::update_controller_did(
        &mut qi_store,
        &pos_sk,
        &pos_did,
        &doc0,
    )
    .expect("update did:qi");
    assert_eq!(gen1, 1);

    // 2. Retail QR 32-byte sk_0_seed + BLAKE3 blinded POS commitment airlock
    assert!(CustodyStage::Dormant.can_transition_to(CustodyStage::InTransit));
    assert!(CustodyStage::InTransit.can_transition_to(CustodyStage::RetailStock));
    assert!(CustodyStage::RetailStock.can_transition_to(CustodyStage::Active));
    assert!(!CustodyStage::Dormant.can_transition_to(CustodyStage::Active));

    let anchor_bytes = b"\xF9\xAD\x14\x42\xA1\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0A\x0B\x0C\x0D\x0E\x0F\x00\x11\x7E";
    let salt_i = [0xA7u8; 32];
    let c_i = QecpAnchorCustodyEngine::commit_anchor(anchor_bytes, &salt_i).expect("commit c_i");
    let unlinked_guess =
        QecpAnchorCustodyEngine::commit_anchor(anchor_bytes, &[0x01u8; 32]).unwrap();
    assert_ne!(c_i, unlinked_guess);

    // 3. Stage 4a POS PurchaseReceiptCredential over blinded c_i ONLY
    let carton_root = [0x5Cu8; 32];
    let receipt = QecpAnchorCustodyEngine::issue_purchase_receipt(
        &pos_sk,
        &pos_did,
        "POS-E2E-001",
        c_i,
        carton_root,
        "https://untp.example/dpp/jacket-e2e",
        1_765_010_000,
    )
    .expect("issue POS receipt");
    assert!(QecpAnchorCustodyEngine::verify_purchase_receipt(&receipt, Some(&pos_pk)).is_ok());

    // 4. Stage 4b Buyer activates item using 32-byte sk_0_seed -> rotates pk_0 -> pk_1 & wipes seed
    let mut sk_0_seed = [0x33u8; 32];
    let genesis_seed = GenesisSeed32::from_bytes(sk_0_seed).unwrap();
    let (_, pk_0) = QecpAnchorCustodyEngine::derive_genesis_keypair(&genesis_seed).unwrap();
    let rot = QecpAnchorCustodyEngine::rotate_genesis_to_active_vault(
        "ANCHOR-ITEM-E2E",
        c_i,
        &mut sk_0_seed,
        &buyer1_did,
        &buyer1_sk,
        1_765_010_100,
    )
    .expect("rotate genesis key");
    assert_eq!(sk_0_seed, [0u8; 32]);
    let buyer1_pk = buyer1_sk.public_key().unwrap();
    assert!(QecpAnchorCustodyEngine::verify_key_rotation(
        &rot,
        Some(&pk_0),
        Some(&buyer1_pk)
    )
    .is_ok());

    // Pack verified QECP proof into a parity-valid 48-byte NQuin Sentinel ref
    let nquin_ref = QecpAnchorCustodyEngine::to_sentinel_nquin_ref(
        1,
        &buyer1_pk,
        &rot.buyer_claim_proof,
        0x10_0042,
        1_765_010_100,
    );
    assert!(nquin_ref.verify_ecc_parity());

    // 5. Stage 5 CustodyRelinquish return escrow (blocks buy-claim-return shelf hijacking)
    let replacement_c_i =
        QecpAnchorCustodyEngine::commit_anchor(anchor_bytes, &[0xB8u8; 32]).unwrap();
    let mut replacement_seed = [0x74u8; 32];
    let relinquish = QecpAnchorCustodyEngine::issue_custody_relinquish(
        "REL-E2E-001",
        "ANCHOR-ITEM-E2E",
        &buyer1_did,
        &buyer1_sk,
        &retailer_did,
        &retailer_sk,
        c_i,
        replacement_c_i,
        pk_0,
        &mut replacement_seed,
        1_765_010_200,
    )
    .expect("issue CustodyRelinquish");
    assert_eq!(replacement_seed, [0u8; 32]);
    let retailer_pk = retailer_sk.public_key().unwrap();
    assert!(QecpAnchorCustodyEngine::verify_custody_relinquish(
        &relinquish,
        Some(&buyer1_pk),
        Some(&retailer_pk),
    )
    .is_ok());

    // Flip 1 bit in ML-DSA-87 half and 1 bit in Ed25519 half -> both must fail closed
    let mut bad_mldsa = relinquish.clone();
    bad_mldsa.buyer_proof.mldsa87_sig[100] ^= 0x80;
    assert!(QecpAnchorCustodyEngine::verify_custody_relinquish(
        &bad_mldsa,
        Some(&buyer1_pk),
        Some(&retailer_pk),
    )
    .is_err());

    let mut bad_ed = relinquish.clone();
    bad_ed.retailer_countersig.ed25519_sig[5] ^= 0x01;
    assert!(QecpAnchorCustodyEngine::verify_custody_relinquish(
        &bad_ed,
        Some(&buyer1_pk),
        Some(&retailer_pk),
    )
    .is_err());

    // 6. Stage 6 P2P CustodyTransferCredential & did:qi deactivation tombstone
    let buyer2_pk = buyer2_sk.public_key().unwrap();
    let transfer = QecpAnchorCustodyEngine::issue_custody_transfer(
        "XFER-E2E-001",
        "ANCHOR-ITEM-E2E",
        &buyer1_did,
        &buyer1_sk,
        CustodyTransferTarget::PeerRecipient {
            recipient_did: buyer2_did,
            recipient_pk_2: buyer2_pk,
        },
        true,
        1_765_010_300,
    )
    .expect("issue Stage 6 transfer");
    assert!(QecpAnchorCustodyEngine::verify_custody_transfer(&transfer, Some(&buyer1_pk)).is_ok());

    assert_eq!(
        QecpAnchorCustodyEngine::deactivate_controller_did(&mut qi_store, &pos_sk, &pos_did)
            .unwrap(),
        2
    );
    let (_, _, deactivated_doc, _) =
        QecpAnchorCustodyEngine::read_controller_did(&qi_store, &pos_did).unwrap();
    assert!(deactivated_doc.deactivated);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn e2e_kanon_shard_mmap_anchor128_and_anchor92_zero_alloc() {
    let shard_id: u16 = 0x42A;
    let mut a128_digest = [0x17u8; 16];
    a128_digest[0] = (shard_id >> 4) as u8;
    a128_digest[1] = (((shard_id & 0x0F) as u8) << 4) | 0x05;
    assert_eq!(extract_shard_id(&a128_digest), shard_id);

    let a92_key = pack_anchor92_12b(shard_id, &[0x9Du8; 10]).expect("pack Anchor92");
    assert_eq!(extract_shard_id_12b(&a92_key), shard_id);

    let entry_128 = KAnonShardEntry::new_anchor128(a128_digest, [0xAAu8; 32], 42, 0x01);
    let entry_92 = KAnonShardEntry::new_anchor92(a92_key, [0xBBu8; 32], 42, 0x02);

    let mut raw_shard = Vec::new();
    build_kanon_shard(
        shard_id,
        &[entry_128, entry_92],
        1024,
        [0x5E; 32],
        &mut raw_shard,
    )
    .expect("build k>=1024 shard");

    let mut tmp = tempfile::NamedTempFile::new().expect("temp shard file");
    tmp.write_all(&raw_shard).expect("write shard");
    tmp.flush().expect("flush shard");
    let mmap = unsafe { memmap2::Mmap::map(tmp.as_file()).expect("mmap shard") };

    // Warm up OnceLock CRC-32C table outside zero-alloc measurement window
    let warm_view = KAnonShardView::open(&mmap).expect("warmup shard open");
    assert!(warm_view.entry_count() >= 1024);
    assert!(warm_view.min_k_anonymity() >= 1024);

    let miss_92 = pack_anchor92_12b(shard_id, &[0xFFu8; 10]).unwrap();
    let mut miss_128 = [0xEEu8; 16];
    miss_128[0] = (shard_id >> 4) as u8;
    miss_128[1] = (((shard_id & 0x0F) as u8) << 4) | 0x0E;

    assert_zero_alloc("KAnonShardView_mmap_open_and_dual_profile_lookup", || {
        let view = KAnonShardView::open(&mmap).expect("zero-alloc open");
        assert_eq!(view.lookup_anchor128(&a128_digest), Some(entry_128));
        assert_eq!(view.lookup_anchor92(&a92_key), Some(entry_92));
        assert_eq!(view.lookup_anchor128(&miss_128), None);
        assert_eq!(view.lookup_anchor92(&miss_92), None);
        let path = KAnonShardView::shard_path(view.shard_id()).expect("shard_path");
        assert_eq!(&path[..22], b"/public/shards/42a.q42");
    });

    // Tampered mmap payload must fail CRC-32C fail-closed
    let mut tampered = raw_shard;
    tampered[96] ^= 0x01;
    assert!(KAnonShardView::open(&tampered).is_err());
}

#[test]
fn e2e_hpke_pq_child_nfc_capsule_seal_unseal_and_fail_closed() {
    let device_uuid = AnvilNp64DeviceUuid([0xA1, 0xB2, 0xC3, 0xD4, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
    let other_device = AnvilNp64DeviceUuid([0xFF; 16]);
    let epoch = "epoch-2026-12-07T03:00Z";
    let wrong_epoch = "epoch-2026-12-08T03:00Z";
    let payload = br#"{"firstName":"Maya","guardianPhone":"+61412345678","alerts":["EpiPen","Asthma"],"quorum":"2-of-2"}"#;

    for sealer in [
        HpkePqChildCapsuleSealer::new_xwing(),
        HpkePqChildCapsuleSealer::new_cnsa2_mlkem1024(),
    ] {
        let (sk_epoch, pk_epoch) = sealer.derive_epoch_keypair(&[0x24; 32]).unwrap();
        let (sk_other, _) = sealer.derive_epoch_keypair(&[0x25; 32]).unwrap();

        let sealed = sealer
            .seal_capsule(&pk_epoch, epoch, &device_uuid, payload)
            .expect("seal child capsule");
        assert!(sealed.len() <= NFC_BUTTON_MAX_BYTES);

        let unsealed = sealer
            .unseal_capsule(&sk_epoch, epoch, &device_uuid, sealed.as_bytes())
            .expect("unseal child capsule");
        assert_eq!(unsealed.as_slice(), payload);

        // Wrong epoch AAD fails closed
        assert_eq!(
            sealer.unseal_capsule(&sk_epoch, wrong_epoch, &device_uuid, sealed.as_bytes()),
            Err(AnchorBindingError::EpochMismatch)
        );
        // Wrong Anvil NP64 device UUID AAD fails closed
        assert!(sealer
            .unseal_capsule(&sk_epoch, epoch, &other_device, sealed.as_bytes())
            .is_err());
        // Wrong responder secret key fails closed
        assert!(sealer
            .unseal_capsule(&sk_other, epoch, &device_uuid, sealed.as_bytes())
            .is_err());

        // 1-bit tamper in ciphertext and 1-bit tamper in KEM encapsulation both fail closed
        let mut ct_tamper = sealed.as_bytes().to_vec();
        let ct_last = ct_tamper.len() - 1;
        ct_tamper[ct_last] ^= 0x01;
        assert!(sealer
            .unseal_capsule(&sk_epoch, epoch, &device_uuid, &ct_tamper)
            .is_err());

        let mut enc_tamper = sealed.as_bytes().to_vec();
        enc_tamper[64] ^= 0x01;
        assert!(sealer
            .unseal_capsule(&sk_epoch, epoch, &device_uuid, &enc_tamper)
            .is_err());

        // Oversized payload > 4096-byte NFC garment-button limit fails closed
        let oversized = vec![0x55u8; sealer.max_plaintext_bytes() + 1];
        assert!(matches!(
            sealer.seal_capsule(&pk_epoch, epoch, &device_uuid, &oversized),
            Err(AnchorBindingError::PayloadTooLarge { .. })
        ));
    }
}

#[test]
fn e2e_qecp_bioseal_binding_and_cross_context_unlinkability() {
    assert_eq!(
        RawTemplateExportForbidden::reject_if_permitted(true),
        Err(AnchorBindingError::RawTemplateForbidden)
    );

    let mut qi_store = InMemoryQiStore::default();
    let (person_sk, person_did) = setup_did(&mut qi_store, 0x61, b"e2e:person");
    let (_, peer_a_did) = setup_did(&mut qi_store, 0x62, b"e2e:peerA");
    let (_, peer_b_did) = setup_did(&mut qi_store, 0x63, b"e2e:peerB");

    let binder = QecpBioSealBinder;
    let morph_salt_a = [0x11u8; 32];
    let morph_salt_b = [0x22u8; 32];
    let salt_hash_a =
        QecpBioSealBinder::hash_morph_salt_for_context(&morph_salt_a, &peer_a_did, "telehealth-gp")
            .unwrap();
    let salt_hash_b =
        QecpBioSealBinder::hash_morph_salt_for_context(&morph_salt_b, &peer_b_did, "school-pickup")
            .unwrap();
    assert_ne!(salt_hash_a, salt_hash_b);

    let r_commit_a = [0xA1u8; 32];
    let helper_digest_a = [0xB1u8; 32];
    let bound_a = binder
        .bind_commitment(
            &person_sk,
            &BioSealCommitmentRequest {
                controller_did: &person_did,
                relationship_peer_did: &peer_a_did,
                context_id: "telehealth-gp",
                r_commit: r_commit_a,
                morph_salt_hash: salt_hash_a,
                helper_digest: helper_digest_a,
                raw_template_export_permitted: RawTemplateExportForbidden::forbidden(),
            },
        )
        .expect("bind BioSeal A");

    let person_pk = person_sk.public_key().unwrap();
    assert!(binder.verify_binding(&bound_a, Some(&person_pk)).is_ok());

    // Cross-context unlinkability & swap rejection
    let reproduced_r = [0xCCu8; 32];
    let nonce = [0xDDu8; 32];
    let tag_a = binder
        .derive_relationship_tag(
            &person_did,
            &peer_a_did,
            "telehealth-gp",
            &morph_salt_a,
            &reproduced_r,
            &nonce,
        )
        .unwrap();
    let tag_b = binder
        .derive_relationship_tag(
            &person_did,
            &peer_b_did,
            "school-pickup",
            &morph_salt_b,
            &reproduced_r,
            &nonce,
        )
        .unwrap();
    assert_ne!(tag_a, tag_b);

    let mut swapped_ctx = bound_a.clone();
    swapped_ctx.context_id = "school-pickup".to_string();
    assert!(binder.verify_binding(&swapped_ctx, Some(&person_pk)).is_err());

    let mut revoked_salt = bound_a;
    revoked_salt.morph_salt_hash = salt_hash_b;
    assert!(binder.verify_binding(&revoked_salt, Some(&person_pk)).is_err());
}

#[test]
fn e2e_slh_dsa_qar_custody_and_live_call_witness_roots() {
    let mut qi_store = InMemoryQiStore::default();
    let (_, custodian_did) = setup_did(&mut qi_store, 0x71, b"e2e:custodian");
    let (_, remote_did) = setup_did(&mut qi_store, 0x72, b"e2e:remote");

    let timestamps = BitemporalTimestamps {
        original_created_at_unix: 1_765_000_000,
        original_modified_at_unix: 1_765_000_600,
        sanctuary_ingested_at_unix: 1_765_001_200,
        archived_superseded_at_unix: 1_765_001_800,
    };

    for sealer in [
        SlhDsaArchivalRootSealer::new_cold_storage_256s(),
        SlhDsaArchivalRootSealer::new_fast_verification_128s(),
    ] {
        let (sk, pk) = sealer.keygen_from_seed(&[0x82; 32]).unwrap();
        let (_, wrong_pk) = sealer.keygen_from_seed(&[0x83; 32]).unwrap();

        let custody_in = QarCustodyChainRootInput {
            custodian_did: &custodian_did,
            logical_artifact_id: "ANCHOR-ITEM-E2E",
            chain_tip_hash: [0x9Au8; 32],
            event_count: 6,
            timestamps,
            epoch: 2026_12,
        };
        let custody_seal = sealer
            .seal_custody_chain_root(&sk, &custody_in)
            .expect("seal .qar custody chain");
        assert_eq!(custody_seal.header.magic, *b"QAR\0");
        assert!(sealer
            .verify_custody_chain_root(&custody_seal, &custody_in, Some(&pk))
            .is_ok());

        // Reject wrong public key and tampered chain tip
        assert!(sealer
            .verify_custody_chain_root(&custody_seal, &custody_in, Some(&wrong_pk))
            .is_err());
        let mut tampered_in = custody_in;
        tampered_in.chain_tip_hash[0] ^= 0x01;
        assert!(sealer
            .verify_custody_chain_root(&custody_seal, &tampered_in, Some(&pk))
            .is_err());

        // Live-call witness receipt root (strictly zero raw video/audio, <30 ms photon loop)
        let witness_in = QarLiveCallWitnessInput {
            local_did_qi: &custodian_did,
            remote_did_qi: &remote_did,
            call_session_id: "CALL-SAFE-2026-99",
            statement_sha256: [0x4Eu8; 32],
            photon_loop_latency_ms: 16.2,
            rppg_liveness_pad_score: 0.93,
            raw_video_archived: false,
            raw_audio_archived: false,
            timestamps,
            epoch: 2026_12,
        };
        let witness_seal = sealer
            .seal_live_call_witness_root(&sk, &witness_in)
            .expect("seal .qar live-call witness");
        assert!(sealer
            .verify_live_call_witness_root(&witness_seal, &witness_in, Some(&pk))
            .is_ok());

        // Raw video/audio archival and >=30 ms deepfake latency both fail closed
        let mut raw_video_violation = witness_in;
        raw_video_violation.raw_video_archived = true;
        assert!(sealer
            .seal_live_call_witness_root(&sk, &raw_video_violation)
            .is_err());

        let mut deepfake_lag = witness_in;
        deepfake_lag.photon_loop_latency_ms = 55.0;
        assert!(sealer
            .seal_live_call_witness_root(&sk, &deepfake_lag)
            .is_err());
    }
}

#[test]
fn e2e_pq_sd_acl_s100_selective_disclosure_hides_price_paid_cents() {
    let mut qi_store = InMemoryQiStore::default();
    let (_, issuer_did) = setup_did(&mut qi_store, 0x91, b"e2e:pos-issuer");

    let claims = AclSection100Claims {
        receipt_id: "ACL-S100-2026-0091".to_string(),
        supplier_name: "Southern Cross Protective Apparel Co-op".to_string(),
        supplier_abn: "51824753556".to_string(),
        supply_date: "2026-12-06".to_string(),
        batch_id: "BATCH-WINTER-2026-07".to_string(),
        item_description: "Washproof NFC Merino Child Jacket".to_string(),
        price_paid_cents: 24995,
        currency: "AUD".to_string(),
        sale_commitment_c_i: [0xD3u8; 32],
        untp_passport_uri: "https://untp.example/dpp/jacket-0091".to_string(),
    };

    for alg in [PqSdAlg::MlDsa87, PqSdAlg::SlhDsaSha2_128s] {
        let discloser = PqSdAclWarrantyDiscloser::new(alg);
        let issuer = discloser.issuer_from_seed(&[0x95; 32]).unwrap();
        let issuer_pk = issuer.public_key();
        let (_, wrong_pk) = discloser.issuer_from_seed(&[0x96; 32]).unwrap().keypair();

        let commitment = discloser
            .issue_acl_receipt_commitment(&issuer, &issuer_did, &claims)
            .expect("issue ACL s 100(4) commitment");
        assert!(commitment.credential.verify_issuer_root(&issuer_pk).is_ok());

        let nonce = b"warranty-verifier-nonce-2026-12-07";
        let pres = discloser
            .disclose_gift_warranty(&commitment, nonce)
            .expect("disclose gift warranty");

        assert!(discloser
            .verify_gift_warranty(&pres, &issuer_pk, nonce)
            .is_ok());
        assert_eq!(
            pres.disclosed_claims().get("supply_date").map(String::as_str),
            Some("2026-12-06")
        );
        assert_eq!(
            pres.disclosed_claims().get("supplier_abn").map(String::as_str),
            Some("51824753556")
        );
        assert_eq!(
            pres.disclosed_claims().get("batch_id").map(String::as_str),
            Some("BATCH-WINTER-2026-07")
        );

        // Cryptographic blinding check: price_paid_cents and currency must never appear
        assert!(!pres.disclosed_claims().contains_key("price_paid_cents"));
        assert!(!pres.disclosed_claims().contains_key("currency"));
        assert!(!pres
            .cbor_ld_bytes()
            .windows(b"price_paid_cents".len())
            .any(|w| w == b"price_paid_cents"));
        assert!(!pres
            .cbor_ld_bytes()
            .windows(b"24995".len())
            .any(|w| w == b"24995"));

        // Wrong nonce, wrong issuer PK, tampered claim, tampered Merkle branch, and tampered root sig fail
        assert!(discloser
            .verify_gift_warranty(&pres, &issuer_pk, b"wrong-nonce")
            .is_err());
        assert!(discloser
            .verify_gift_warranty(&pres, &wrong_pk, nonce)
            .is_err());

        let mut tampered_claim = pres.clone();
        tampered_claim
            .inner
            .set_disclosed_claim_for_test("supply_date", "2026-12-01");
        assert!(discloser
            .verify_gift_warranty(&tampered_claim, &issuer_pk, nonce)
            .is_err());

        let mut tampered_branch = pres.clone();
        tampered_branch.inner.corrupt_merkle_branch_for_test(0);
        assert!(discloser
            .verify_gift_warranty(&tampered_branch, &issuer_pk, nonce)
            .is_err());

        let mut tampered_sig = pres;
        tampered_sig.inner.corrupt_root_signature_for_test();
        assert!(discloser
            .verify_gift_warranty(&tampered_sig, &issuer_pk, nonce)
            .is_err());
    }
}
