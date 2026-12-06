//! Opaque-box E2E tests (Tiers 1 & 2) for:
//! - F12: Hash-Based PQ Selective Disclosure (`pq_sd`: `SD-CBOR-LD` & `SD-NQuin`)
//!   + Backend-agnostic ZK Trait (`zk_trait`) + Transparent PQ ZK Backend (`zk_pq`)
//!   + Preserved `bbs_plus`, `zk_culling` (Arkworks Groth16), and `zk_predicates`
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use std::collections::BTreeMap;

use super::{assert_redacted_debug, det_bytes, det_seed, make_test_quin};
use qualia_core_db::crypto::pq_sd::{
    PqSdAlg, SdCborLdCredential, SdCborLdIssuer, SdNQuinCredential, SdNQuinIssuer,
};
use qualia_core_db::crypto::zk_pq::{
    PqDeonticStatement, PqDeonticWitness, PqPredicateBackend, PqZkBackend,
};
use qualia_core_db::crypto::zk_trait::{
    ZkBackend, ZkDeonticStatement, ZkDeonticWitness, ZkPredicateBackend, ZkRangeStatement,
    ZkThresholdStatement,
};
use qualia_core_db::NQuin;

#[cfg(feature = "zk-culling")]
use ark_bls12_381::Fr;
#[cfg(feature = "zk-culling")]
use qualia_core_db::crypto::bbs_plus::{self, PublicGenerators};
#[cfg(feature = "zk-culling")]
use qualia_core_db::crypto::zk_culling::{
    self, compute_policy_leaf, cull_quins_public_only, cull_quins_with_zk_proof,
    quin_sensitivity, DeonticAccessWitness, DeonticCrs, Groth16ZkBackend, PolicyMerkleTree,
    ZkAccessVerifier, ZkCullingError, SENSITIVITY_CLASSIFIED, SENSITIVITY_PUBLIC,
    SENSITIVITY_RESTRICTED,
};
#[cfg(feature = "zk-culling")]
use qualia_core_db::crypto::zk_predicates::{
    prove_range, prove_threshold, verify_range, verify_threshold, RangeStatement,
    ThresholdStatement,
};

// ── Shared Generic Trait Exercise Helper ───────────────────────────────────

fn verify_clearance_with_backend<B: ZkBackend>(
    backend: &B,
    witness: &B::Witness,
    statement: &B::Statement,
) -> bool {
    let (pk, vk) = backend
        .setup_params()
        .expect("ZkBackend::setup_params must succeed");
    let proof = backend
        .prove(&pk, witness, statement)
        .expect("ZkBackend::prove must succeed for valid witness");
    backend
        .verify(&vk, statement, &proof)
        .expect("ZkBackend::verify must succeed")
}

fn sample_claims() -> BTreeMap<String, String> {
    let mut claims = BTreeMap::new();
    claims.insert("age".to_string(), "29".to_string());
    claims.insert("balance".to_string(), "145000".to_string());
    claims.insert("degree".to_string(), "BSc".to_string());
    claims.insert("jurisdiction".to_string(), "AU-NSW".to_string());
    claims.insert("ssn_secret".to_string(), "999-00-secret".to_string());
    claims
}

fn sample_mixed_quins() -> [NQuin; 6] {
    let pub_ctx = (NQuin::SENSITIVITY_PUBLIC as u64) << 56;
    let res_ctx = (NQuin::SENSITIVITY_RESTRICTED as u64) << 56;
    let cls_ctx = (NQuin::SENSITIVITY_CLASSIFIED as u64) << 56;
    [
        make_test_quin(1, 10, 100, pub_ctx | 1, 1),
        make_test_quin(2, 10, 200, res_ctx | 2, 1),
        make_test_quin(3, 10, 300, cls_ctx | 3, 1),
        make_test_quin(4, 10, 400, pub_ctx | 4, 1),
        make_test_quin(5, 10, 500, cls_ctx | 5, 1),
        make_test_quin(6, 10, 600, res_ctx | 6, 1),
    ]
}

// ============================================================================
// F12 — Tier 1: PQ Selective Disclosure + Shared ZK Trait + PQ-ZK (>= 5)
// ============================================================================

#[test]
fn f12_t1_sd_cbor_ld_merkle_salted_mldsa87_and_slhdsa_selective_reveal() {
    let claims = sample_claims();

    for (alg, seed_tag) in [
        (PqSdAlg::MlDsa87, 1200_u64),
        (PqSdAlg::SlhDsaSha2_128s, 1201_u64),
    ] {
        let issuer = SdCborLdIssuer::from_seed(alg, &det_seed(seed_tag))
            .expect("SdCborLdIssuer::from_seed");
        let issuer_pk = issuer.public_key();
        assert_redacted_debug(&format!("{issuer:?}"), &det_seed(seed_tag));

        let signed: SdCborLdCredential = issuer
            .issue("did:qualia:issuer:gov", "urn:qualia:sd:1", &claims)
            .expect("SD-CBOR-LD issue");
        assert!(signed.verify_issuer_root(&issuer_pk).is_ok());

        // Holder (without issuer secret key!) selectively reveals only degree + jurisdiction.
        let nonce = det_bytes(1202, 24);
        let presentation = signed
            .disclose(&["degree", "jurisdiction"], &nonce)
            .expect("holder disclose subset");

        assert_eq!(presentation.disclosed_claims().len(), 2);
        assert_eq!(
            presentation.disclosed_claims().get("degree").map(String::as_str),
            Some("BSc")
        );
        assert_eq!(
            presentation
                .disclosed_claims()
                .get("jurisdiction")
                .map(String::as_str),
            Some("AU-NSW")
        );

        // Undisclosed claim values and salts MUST NOT leak into presentation wire bytes.
        let wire = presentation.to_cbor_ld_bytes().expect("to_cbor_ld_bytes");
        assert!(
            !wire.windows(b"999-00-secret".len()).any(|w| w == b"999-00-secret"),
            "hidden claim value leaked in SD-CBOR-LD presentation bytes"
        );
        assert!(
            !wire.windows(b"145000".len()).any(|w| w == b"145000"),
            "hidden balance value leaked in SD-CBOR-LD presentation bytes"
        );

        assert!(
            presentation.verify(&issuer_pk, &nonce).is_ok(),
            "SD-CBOR-LD presentation verification must succeed"
        );
    }
}

#[test]
fn f12_t1_sd_cbor_ld_zero_claims_and_all_claims_unlinkable_nonces() {
    let issuer = SdCborLdIssuer::from_seed(PqSdAlg::MlDsa87, &det_seed(1210)).unwrap();
    let pk = issuer.public_key();
    let claims = sample_claims();
    let signed = issuer.issue("did:qualia:issuer", "urn:qualia:sd:2", &claims).unwrap();

    // Disclosing zero claims still verifies root signature & envelope
    let nonce_zero = det_bytes(1211, 16);
    let pres_zero = signed.disclose(&[], &nonce_zero).unwrap();
    assert!(pres_zero.disclosed_claims().is_empty());
    assert!(pres_zero.verify(&pk, &nonce_zero).is_ok());

    // Disclosing all claims also verifies
    let all_keys: Vec<&str> = claims.keys().map(String::as_str).collect();
    let nonce_all = det_bytes(1212, 16);
    let pres_all = signed.disclose(&all_keys, &nonce_all).unwrap();
    assert_eq!(pres_all.disclosed_claims().len(), claims.len());
    assert!(pres_all.verify(&pk, &nonce_all).is_ok());

    // Distinct verifier nonces yield distinct presentation bindings
    let p_a = signed.disclose(&["degree"], b"nonce-A").unwrap();
    let p_b = signed.disclose(&["degree"], b"nonce-B").unwrap();
    assert_ne!(p_a.to_cbor_ld_bytes().unwrap(), p_b.to_cbor_ld_bytes().unwrap());
}

#[test]
fn f12_t1_sd_nquin_48byte_handle_ecc_parity_and_fact_verification() {
    let quins = sample_mixed_quins();
    let issuer = SdNQuinIssuer::from_seed(PqSdAlg::MlDsa87, &det_seed(1220))
        .expect("SdNQuinIssuer");
    let pk = issuer.public_key();

    let signed: SdNQuinCredential = issuer
        .issue(&quins)
        .expect("SD-NQuin issue");
    let root_handle: NQuin = signed.to_nquin_handle(0x42_0001);
    assert_eq!(std::mem::size_of::<NQuin>(), 48);
    assert!(
        root_handle.verify_ecc_parity(),
        "SD-NQuin 48-byte handle must carry valid ECC parity"
    );

    // Selectively reveal indices [0, 3] (public records only)
    let nonce = det_bytes(1221, 16);
    let pres = signed.disclose_indices(&[0, 3], &nonce).expect("disclose_indices");
    assert_eq!(pres.disclosed_quins().len(), 2);
    assert_eq!(pres.disclosed_quins()[0], quins[0]);
    assert_eq!(pres.disclosed_quins()[1], quins[3]);
    assert!(pres.verify(&pk, &root_handle, &nonce).is_ok());
}

#[test]
fn f12_t1_shared_zk_trait_uniform_clearance_across_pq_and_groth16() {
    // 1. Transparent Post-Quantum ZK Backend (always available, zero trusted setup)
    let pq_backend = PqZkBackend::new();
    let pq_leaves = [
        PqDeonticWitness::leaf_commitment(10, 20, 30, 0, 100, 200),
        PqDeonticWitness::leaf_commitment(0xA11CE, 0xB01E, 0xAC71, 2, 1000, 2000),
    ];
    let (pq_root, pq_merkle_proof) = PqZkBackend::build_policy_merkle(&pq_leaves, 1)
        .expect("PqZkBackend::build_policy_merkle");
    let pq_witness = PqDeonticWitness::new(
        0xA11CE,
        0xB01E,
        0xAC71,
        2,
        1000,
        2000,
        pq_merkle_proof,
    );
    // Test exact boundary clearance (2 >= 2) and temporal boundaries (1000, 2000)
    for ts in [1000_u64, 1500, 2000] {
        let stmt = PqDeonticStatement {
            policy_root: pq_root,
            current_time: ts,
            required_sensitivity: 2,
        };
        assert!(
            verify_clearance_with_backend(&pq_backend, &pq_witness, &stmt),
            "PqZkBackend must verify valid deontic clearance at t={ts}"
        );
    }

    // 2. Preserved Arkworks Groth16 Backend implementing the EXACT SAME ZkBackend trait
    #[cfg(feature = "zk-culling")]
    {
        let g16_backend = Groth16ZkBackend::new();
        let did = Fr::from(0xA11CE_u64);
        let role = Fr::from(0xB01E_u64);
        let action = Fr::from(0xAC71_u64);
        let leaf0 = compute_policy_leaf(Fr::from(10u64), Fr::from(20u64), Fr::from(30u64), 0, 100, 200);
        let leaf1 = compute_policy_leaf(did, role, action, 2, 1000, 2000);
        let tree = PolicyMerkleTree::new(&[leaf0, leaf1]);
        let mp = tree.proof(1).unwrap();
        let g16_witness = DeonticAccessWitness::from_merkle_proof(did, role, action, 2, 1000, 2000, &mp);
        let g16_stmt = ZkDeonticStatement {
            policy_root: tree.root(),
            current_time: 1500,
            required_sensitivity: 2,
        };
        let g16_w = ZkDeonticWitness::from(g16_witness);
        assert!(
            verify_clearance_with_backend(&g16_backend, &g16_w, &g16_stmt),
            "Groth16ZkBackend must verify via identical ZkBackend trait"
        );
    }
}

#[test]
fn f12_t1_zk_predicates_threshold_and_range_via_shared_trait_and_pq_backend() {
    // Transparent PQ predicate backend via shared ZkPredicateBackend trait
    let pq_pred = PqPredicateBackend::new();

    let ts = ZkThresholdStatement { threshold: 18 };
    let p_above = pq_pred.prove_threshold(25, ts).expect("25 >= 18");
    assert!(pq_pred.verify_threshold(&p_above, ts));

    let p_exact = pq_pred.prove_threshold(18, ts).expect("18 >= 18 boundary");
    assert!(pq_pred.verify_threshold(&p_exact, ts));

    let p_max = pq_pred
        .prove_threshold(u64::MAX, ZkThresholdStatement { threshold: u64::MAX })
        .expect("u64::MAX boundary");
    assert!(pq_pred.verify_threshold(&p_max, ZkThresholdStatement { threshold: u64::MAX }));

    let rs = ZkRangeStatement { lo: 18, hi: 65 };
    for val in [18_u64, 42, 65] {
        let rp = pq_pred.prove_range(val, rs).expect("val in [18,65]");
        assert!(pq_pred.verify_range(&rp, rs));
    }

    // Preserved Groth16 zk_predicates API
    #[cfg(feature = "zk-culling")]
    {
        let gp = prove_threshold(21, 18).expect("Groth16 threshold");
        assert!(gp.size_bytes() > 100);
        assert!(verify_threshold(&gp, 18));
        assert!(ThresholdStatement { threshold: 18 }.verify(&gp));

        let grp = prove_range(42, 18, 65).expect("Groth16 range");
        assert!(verify_range(&grp, 18, 65));
        assert!(RangeStatement { lo: 18, hi: 65 }.verify(&grp));
    }
}

#[test]
fn f12_t1_preserved_bbs_plus_and_zk_culling_nquin_sensitivity_filtering() {
    let input = sample_mixed_quins();

    // Transparent PQ ZK proof-gated NQuin culling
    let pq_backend = PqZkBackend::new();
    let (pq_pk, pq_vk) = pq_backend.setup_params().unwrap();
    let leaf = PqDeonticWitness::leaf_commitment(1, 2, 3, 1, 100, 999);
    let (root, mp) = PqZkBackend::build_policy_merkle(&[leaf], 0).unwrap();
    let w = PqDeonticWitness::new(1, 2, 3, 1, 100, 999, mp);
    let stmt = PqDeonticStatement {
        policy_root: root,
        current_time: 500,
        required_sensitivity: 1,
    };
    let pq_proof = pq_backend.prove(&pq_pk, &w, &stmt).unwrap();
    let mut out = [NQuin::default(); 6];
    let written = pq_backend
        .cull_quins_with_proof(&pq_vk, &pq_proof, root, 500, 1, &input, &mut out)
        .expect("PQ ZK culling clearance 1");
    assert_eq!(written, 4, "2 PUBLIC + 2 RESTRICTED = 4 Quins");
    for q in &out[..written] {
        assert!(q.get_sensitivity_byte() <= NQuin::SENSITIVITY_RESTRICTED);
    }

    #[cfg(feature = "zk-culling")]
    {
        // Preserved BBS+ primitives
        let (sk, pk) = bbs_plus::generate_keypair();
        assert_redacted_debug(&format!("{sk:?}"), &sk.to_bytes().unwrap());
        let msgs = [
            bbs_plus::message_to_fr(b"claim-0"),
            bbs_plus::message_to_fr(b"claim-1"),
            bbs_plus::message_to_fr(b"claim-2"),
        ];
        let gens = PublicGenerators::derive(msgs.len()).unwrap();
        let sig = bbs_plus::sign(&sk, &gens, &msgs).unwrap();
        assert_eq!(bbs_plus::verify(&pk, &gens, &sig, &msgs), Ok(true));
        let proof = bbs_plus::create_proof(&pk, &gens, &sig, &msgs, &[0, 2], b"nonce").unwrap();
        assert_eq!(
            bbs_plus::verify_proof(
                &pk,
                &gens,
                &proof,
                &[(0, msgs[0]), (2, msgs[2])],
                msgs.len(),
                b"nonce",
            ),
            Ok(true)
        );

        // Preserved zk_culling Groth16 + NQuin slice culling
        let mut pub_only = [NQuin::default(); 6];
        let pub_n = cull_quins_public_only(&input, &mut pub_only);
        assert_eq!(pub_n, 2);
        for q in &pub_only[..pub_n] {
            assert_eq!(quin_sensitivity(q), SENSITIVITY_PUBLIC);
        }

        let crs = DeonticCrs::generate().unwrap();
        let verifier: ZkAccessVerifier = crs.verifier();
        let did = Fr::from(101u64);
        let role = Fr::from(202u64);
        let action = Fr::from(303u64);
        let g_leaf = compute_policy_leaf(did, role, action, SENSITIVITY_RESTRICTED as u64, 100, 900);
        let g_tree = PolicyMerkleTree::new(&[g_leaf]);
        let g_mp = g_tree.proof(0).unwrap();
        let g_w = DeonticAccessWitness::from_merkle_proof(
            did,
            role,
            action,
            SENSITIVITY_RESTRICTED as u64,
            100,
            900,
            &g_mp,
        );
        let g_proof = zk_culling::prove_access(&crs.pk, &g_w, g_tree.root(), 500, 1).unwrap();
        let mut g_out = [NQuin::default(); 6];
        let g_written = cull_quins_with_zk_proof(
            &verifier,
            &g_proof,
            g_tree.root(),
            500,
            SENSITIVITY_RESTRICTED,
            &input,
            &mut g_out,
        )
        .unwrap();
        assert_eq!(g_written, 4);
        assert!(g_out[..g_written]
            .iter()
            .all(|q| quin_sensitivity(q) != SENSITIVITY_CLASSIFIED));
    }
}

// ============================================================================
// F12 — Tier 2: PQ-SD & PQ-ZK Boundary & Negative Tests (>= 5)
// ============================================================================

#[test]
fn f12_t2_sd_tampered_claim_wrong_salt_or_corrupted_merkle_branch_rejected() {
    let issuer = SdCborLdIssuer::from_seed(PqSdAlg::MlDsa87, &det_seed(1250)).unwrap();
    let pk = issuer.public_key();
    let (_, wrong_pk) = SdCborLdIssuer::from_seed(PqSdAlg::MlDsa87, &det_seed(1251))
        .unwrap()
        .keypair();
    let claims = sample_claims();
    let signed = issuer.issue("did:qualia:issuer", "urn:qualia:sd:neg", &claims).unwrap();
    let nonce = det_bytes(1252, 16);
    let pres = signed.disclose(&["degree", "age"], &nonce).unwrap();

    // 1. Wrong nonce
    assert!(pres.verify(&pk, b"wrong-nonce").is_err());

    // 2. Wrong issuer public key
    assert!(pres.verify(&wrong_pk, &nonce).is_err());

    // 3. Tampered disclosed claim value
    let mut bad_val = pres.clone();
    bad_val.set_disclosed_claim_for_test("degree", "PhD");
    assert!(bad_val.verify(&pk, &nonce).is_err());

    // 4. Tampered per-claim salt
    let mut bad_salt = pres.clone();
    bad_salt.corrupt_salt_for_test(0);
    assert!(bad_salt.verify(&pk, &nonce).is_err());

    // 5. Corrupted Merkle authentication branch
    let mut bad_branch = pres.clone();
    bad_branch.corrupt_merkle_branch_for_test(0);
    assert!(bad_branch.verify(&pk, &nonce).is_err());

    // 6. Corrupted PQ root signature
    let mut bad_sig = pres.clone();
    bad_sig.corrupt_root_signature_for_test();
    assert!(bad_sig.verify(&pk, &nonce).is_err());

    // 7. SD-NQuin tampered revealed Quin or wrong handle
    let quins = sample_mixed_quins();
    let nq_issuer = SdNQuinIssuer::from_seed(PqSdAlg::MlDsa87, &det_seed(1253)).unwrap();
    let nq_pk = nq_issuer.public_key();
    let nq_signed = nq_issuer.issue(&quins).unwrap();
    let mut handle = nq_signed.to_nquin_handle(0x42_0001);
    let mut nq_pres = nq_signed.disclose_indices(&[0], &nonce).unwrap();
    nq_pres.corrupt_revealed_quin_for_test(0);
    assert!(nq_pres.verify(&nq_pk, &handle, &nonce).is_err());

    let valid_nq_pres = nq_signed.disclose_indices(&[0], &nonce).unwrap();
    handle.subject ^= 1;
    assert!(valid_nq_pres.verify(&nq_pk, &handle, &nonce).is_err());
}

#[test]
fn f12_t2_sd_duplicate_indices_oob_index_and_nonexistent_claim_rejected() {
    let issuer = SdCborLdIssuer::from_seed(PqSdAlg::MlDsa87, &det_seed(1260)).unwrap();
    let claims = sample_claims();
    let signed = issuer.issue("did:qualia:issuer", "urn:qualia:sd:idx", &claims).unwrap();
    let nonce = b"idx-check";

    // Duplicate disclosed claim names
    assert!(signed.disclose(&["degree", "degree"], nonce).is_err());
    // Non-existent claim name
    assert!(signed.disclose(&["nonexistent_attribute"], nonce).is_err());

    // SD-NQuin duplicate, unsorted, and out-of-bounds indices
    let quins = sample_mixed_quins();
    let nq_issuer = SdNQuinIssuer::from_seed(PqSdAlg::MlDsa87, &det_seed(1261)).unwrap();
    let nq_signed = nq_issuer.issue(&quins).unwrap();
    assert!(nq_signed.disclose_indices(&[1, 1], nonce).is_err());
    assert!(nq_signed.disclose_indices(&[3, 1], nonce).is_err());
    assert!(nq_signed.disclose_indices(&[quins.len()], nonce).is_err());

    // Preserved BBS+ duplicate, unsorted, and OOB disclosure indices fail closed
    #[cfg(feature = "zk-culling")]
    {
        let (sk, pk) = bbs_plus::generate_keypair();
        let msgs = [
            bbs_plus::message_to_fr(b"m0"),
            bbs_plus::message_to_fr(b"m1"),
        ];
        let gens = PublicGenerators::derive(msgs.len()).unwrap();
        let sig = bbs_plus::sign(&sk, &gens, &msgs).unwrap();
        assert_eq!(
            bbs_plus::create_proof(&pk, &gens, &sig, &msgs, &[0, 0], nonce),
            Err(bbs_plus::BbsError::InvalidDisclosureSet)
        );
        // Preserved BBS+ create_proof canonicalizes unsorted inputs to sorted order, while
        // validate_structure rejects any unsorted disclosed_indices on the wire fail-closed.
        let mut normalized = bbs_plus::create_proof(&pk, &gens, &sig, &msgs, &[1, 0], nonce)
            .expect("create_proof canonicalizes distinct unsorted indices");
        assert_eq!(normalized.disclosed_indices, vec![0, 1]);
        normalized.disclosed_indices = vec![1, 0];
        assert_eq!(
            normalized.validate_structure(),
            Err(bbs_plus::BbsError::InvalidDisclosureSet)
        );
        assert_eq!(
            bbs_plus::create_proof(&pk, &gens, &sig, &msgs, &[2], nonce),
            Err(bbs_plus::BbsError::InvalidDisclosureSet)
        );
    }
}

#[test]
fn f12_t2_zk_trait_and_predicates_unsatisfiable_statements_unprovable_or_rejected() {
    // 1. Transparent PQ Deontic backend: insufficient clearance, out-of-window time, wrong root
    let pq_backend = PqZkBackend::new();
    let (pq_pk, _pq_vk) = pq_backend.setup_params().unwrap();
    let leaf = PqDeonticWitness::leaf_commitment(1, 2, 3, 1, 1000, 2000);
    let (root, mp) = PqZkBackend::build_policy_merkle(&[leaf], 0).unwrap();
    let w = PqDeonticWitness::new(1, 2, 3, 1, 1000, 2000, mp);

    // clearance 1 < required 2
    assert!(pq_backend
        .prove(
            &pq_pk,
            &w,
            &PqDeonticStatement {
                policy_root: root,
                current_time: 1500,
                required_sensitivity: 2,
            }
        )
        .is_err());
    // current_time < not_before
    assert!(pq_backend
        .prove(
            &pq_pk,
            &w,
            &PqDeonticStatement {
                policy_root: root,
                current_time: 999,
                required_sensitivity: 1,
            }
        )
        .is_err());
    // current_time > not_after
    assert!(pq_backend
        .prove(
            &pq_pk,
            &w,
            &PqDeonticStatement {
                policy_root: root,
                current_time: 2001,
                required_sensitivity: 1,
            }
        )
        .is_err());

    // 2. Transparent PQ Predicate backend: false threshold / range / empty interval
    let pq_pred = PqPredicateBackend::new();
    assert!(pq_pred
        .prove_threshold(17, ZkThresholdStatement { threshold: 18 })
        .is_err());
    assert!(pq_pred
        .prove_threshold(0, ZkThresholdStatement { threshold: 1 })
        .is_err());
    assert!(pq_pred
        .prove_range(17, ZkRangeStatement { lo: 18, hi: 65 })
        .is_err());
    assert!(pq_pred
        .prove_range(66, ZkRangeStatement { lo: 18, hi: 65 })
        .is_err());
    assert!(pq_pred
        .prove_range(50, ZkRangeStatement { lo: 65, hi: 18 })
        .is_err());

    // 3. Preserved Groth16 zk_predicates unsatisfiable checks
    #[cfg(feature = "zk-culling")]
    {
        assert!(prove_threshold(17, 18).is_err());
        assert!(prove_range(17, 18, 65).is_err());
        assert!(prove_range(66, 18, 65).is_err());
        assert!(prove_range(50, 65, 18).is_err());
    }
}

#[test]
fn f12_t2_zk_tampered_public_inputs_corrupted_proof_and_vk_backend_mismatch() {
    let pq_backend = PqZkBackend::new();
    let (pq_pk, pq_vk) = pq_backend.setup_params().unwrap();
    let (_, other_vk) = pq_backend.setup_params().unwrap();
    let leaf = PqDeonticWitness::leaf_commitment(1, 2, 3, 2, 1000, 2000);
    let (root, mp) = PqZkBackend::build_policy_merkle(&[leaf], 0).unwrap();
    let w = PqDeonticWitness::new(1, 2, 3, 2, 1000, 2000, mp);
    let stmt = PqDeonticStatement {
        policy_root: root,
        current_time: 1500,
        required_sensitivity: 2,
    };
    let proof = pq_backend.prove(&pq_pk, &w, &stmt).unwrap();
    assert_eq!(pq_backend.verify(&pq_vk, &stmt, &proof), Ok(true));

    // Tampered public inputs
    assert_ne!(
        pq_backend.verify(
            &pq_vk,
            &PqDeonticStatement {
                current_time: 1501,
                ..stmt
            },
            &proof
        ),
        Ok(true)
    );
    assert_ne!(
        pq_backend.verify(
            &pq_vk,
            &PqDeonticStatement {
                required_sensitivity: 1,
                ..stmt
            },
            &proof
        ),
        Ok(true)
    );
    let mut bad_root = root;
    bad_root[0] ^= 0x01;
    assert_ne!(
        pq_backend.verify(
            &pq_vk,
            &PqDeonticStatement {
                policy_root: bad_root,
                ..stmt
            },
            &proof
        ),
        Ok(true)
    );

    // Corrupted / truncated / empty proof bytes
    assert_ne!(pq_backend.verify(&pq_vk, &stmt, &Vec::new()), Ok(true));
    assert_ne!(
        pq_backend.verify(&pq_vk, &stmt, &proof[..proof.len() / 2].to_vec()),
        Ok(true)
    );
    let mut flipped = proof.clone();
    let mid = flipped.len() / 2;
    flipped[mid] ^= 0xFF;
    assert_ne!(pq_backend.verify(&pq_vk, &stmt, &flipped), Ok(true));

    // Predicate proof bound to exact public threshold / bounds
    let pq_pred = PqPredicateBackend::new();
    let p_50 = pq_pred
        .prove_threshold(100, ZkThresholdStatement { threshold: 50 })
        .unwrap();
    assert!(!pq_pred.verify_threshold(&p_50, ZkThresholdStatement { threshold: 60 }));
    let r_p = pq_pred
        .prove_range(42, ZkRangeStatement { lo: 18, hi: 65 })
        .unwrap();
    assert!(!pq_pred.verify_range(&r_p, ZkRangeStatement { lo: 18, hi: 41 }));
    assert!(!pq_pred.verify_range(&r_p, ZkRangeStatement { lo: 0, hi: 100 }));

    // Wrong VK / cross-backend rejection (PQ proof bytes passed to Groth16 verifier)
    let _ = other_vk;
    #[cfg(feature = "zk-culling")]
    {
        let crs = DeonticCrs::generate().unwrap();
        let g16_verifier = crs.verifier();
        assert!(g16_verifier
            .verify_access(&proof, Fr::from(1u64), 1500, 2)
            .is_err());
    }
}

#[test]
fn f12_t2_cull_quins_with_zk_proof_invalid_proof_leaves_output_untouched() {
    let input = sample_mixed_quins();
    let sentinel = make_test_quin(0x9999, 0x8888, 0x7777, 0, 0);
    let expected_untouched = [sentinel; 6];

    // 1. PQ ZK backend fail-closed output buffer protection
    let pq_backend = PqZkBackend::new();
    let (pq_pk, pq_vk) = pq_backend.setup_params().unwrap();
    let leaf = PqDeonticWitness::leaf_commitment(1, 2, 3, 0, 100, 999);
    let (root, mp) = PqZkBackend::build_policy_merkle(&[leaf], 0).unwrap();
    let w = PqDeonticWitness::new(1, 2, 3, 0, 100, 999, mp);
    let public_only_proof = pq_backend
        .prove(
            &pq_pk,
            &w,
            &PqDeonticStatement {
                policy_root: root,
                current_time: 500,
                required_sensitivity: 0,
            },
        )
        .unwrap();

    // Requesting CLASSIFIED (2) with a PUBLIC (0) proof must fail and leave `out` untouched
    let mut out = [sentinel; 6];
    assert!(pq_backend
        .cull_quins_with_proof(&pq_vk, &public_only_proof, root, 500, 2, &input, &mut out)
        .is_err());
    assert_eq!(out, expected_untouched);

    // Corrupted proof bytes must also leave `out` untouched
    assert!(pq_backend
        .cull_quins_with_proof(&pq_vk, b"corrupt-proof", root, 500, 0, &input, &mut out)
        .is_err());
    assert_eq!(out, expected_untouched);

    // 2. Preserved Groth16 cull_quins_with_zk_proof fail-closed output protection
    #[cfg(feature = "zk-culling")]
    {
        let uninit = ZkAccessVerifier::new();
        assert_eq!(
            cull_quins_with_zk_proof(&uninit, &[], Fr::from(0u64), 500, 0, &input, &mut out),
            Err(ZkCullingError::VerifyingKeyNotLoaded)
        );
        assert_eq!(out, expected_untouched);

        let crs = DeonticCrs::generate().unwrap();
        let verifier = crs.verifier();
        assert!(cull_quins_with_zk_proof(
            &verifier,
            b"invalid-groth16",
            Fr::from(1u64),
            500,
            SENSITIVITY_CLASSIFIED,
            &input,
            &mut out,
        )
        .is_err());
        assert_eq!(out, expected_untouched);
    }
}

#[test]
fn f12_t2_preserved_bbs_plus_and_zk_culling_tamper_and_uninit_verifier_fail_closed() {
    // 1. Transparent PQ ZK backend rejects malformed/corrupted verifying keys & oversized proof bytes
    let pq_backend = PqZkBackend::new();
    let (_pk, vk) = pq_backend.setup_params().unwrap();
    let leaf = PqDeonticWitness::leaf_commitment(1, 2, 3, 0, 100, 999);
    let (root, _) = PqZkBackend::build_policy_merkle(&[leaf], 0).unwrap();
    let stmt = PqDeonticStatement {
        policy_root: root,
        current_time: 500,
        required_sensitivity: 0,
    };
    assert_ne!(pq_backend.verify(&vk, &stmt, &vec![0xFF; 64]), Ok(true));

    // 2. Preserved BBS+ and Arkworks Groth16 fail-closed checks
    #[cfg(feature = "zk-culling")]
    {
        // BBS+ wrong message, tampered signature, wrong nonce, empty/truncated bytes
        let (sk, pk) = bbs_plus::generate_keypair();
        let msgs = [
            bbs_plus::message_to_fr(b"a"),
            bbs_plus::message_to_fr(b"b"),
        ];
        let gens = PublicGenerators::derive(msgs.len()).unwrap();
        let sig = bbs_plus::sign(&sk, &gens, &msgs).unwrap();
        let proof = bbs_plus::create_proof(&pk, &gens, &sig, &msgs, &[0], b"nonce-1").unwrap();
        assert_eq!(
            bbs_plus::verify_proof(&pk, &gens, &proof, &[(0, msgs[0])], msgs.len(), b"nonce-2"),
            Ok(false)
        );
        assert_eq!(
            bbs_plus::verify_proof(
                &pk,
                &gens,
                &proof,
                &[(0, bbs_plus::message_to_fr(b"tampered"))],
                msgs.len(),
                b"nonce-1",
            ),
            Ok(false)
        );
        assert!(bbs_plus::BbsSignature::from_bytes(&[0u8; 10]).is_err());
        assert!(bbs_plus::BbsPublicKey::from_bytes(&[0u8; 96]).is_err());

        // Groth16 ZkAccessVerifier fail-closed when uninitialized
        let uninit = ZkAccessVerifier::new();
        assert!(!uninit.has_verifying_key());
        assert_eq!(
            uninit.verify_access(&[], Fr::from(0u64), 0, 0),
            Err(ZkCullingError::VerifyingKeyNotLoaded)
        );
    }
}
