// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

extern crate std;

use std::boxed::Box;
use std::vec;
use std::vec::Vec;
use hmc_kit::{write_tier_b_hmc, HmcStreamInput, STREAM_ID_TOKEN_SEMANTICS_Q42};
use ml_dsa::{ExpandedSigningKey, MlDsa65};
use qualia_vault::{VaultBranch, VaultMasterSeed};

use super::*;

fn keypair(seed_byte: u8, sub: u64, tag: &[u8]) -> (Box<ExpandedSigningKey<MlDsa65>>, [u8; ML_DSA_65_PK_LEN], [u8; 32]) {
    let (sk, vk) = VaultMasterSeed::from_bytes([seed_byte; 32]).derive_mldsa65_keypair(VaultBranch::MutualCredit, sub, tag);
    let pk = encode_mldsa65_vk(&vk);
    let id = *blake3::hash(&pk).as_bytes();
    (Box::new(sk), pk, id)
}

fn sign_bytes(sk: &ExpandedSigningKey<MlDsa65>, msg: &[u8; 32], ctx: &[u8]) -> [u8; ML_DSA_65_SIG_LEN] {
    let sig = sk.sign_deterministic(msg, ctx).unwrap();
    let mut out = [0u8; ML_DSA_65_SIG_LEN];
    out.copy_from_slice(sig.encode().as_slice());
    out
}

fn sign_history(
    ledger_seed: u8, worker_id: &[u8; 32], snapshot_epoch: u64,
    sequence_no: u64, prev_snapshot_digest: [u8; 32], entries: &[PriorWindowEntry],
) -> (Box<AuthenticatedWindowHistory>, [u8; 32], [u8; 32]) {
    let (sk, pk, id) = keypair(ledger_seed, 9, b"ledger");
    let root = compute_window_history_root(worker_id, snapshot_epoch, entries);
    let snap_digest = history_signing_digest(worker_id, snapshot_epoch, sequence_no, &prev_snapshot_digest, &root);
    let sig = sign_bytes(&sk, &snap_digest, CTX_WINDOW_HISTORY);
    (
        Box::new(AuthenticatedWindowHistory {
            history_root: root, snapshot_epoch, sequence_no, prev_snapshot_digest, ledger_pk: pk, signature: sig,
        }),
        id,
        snap_digest,
    )
}

fn sign_anchor(
    seed_byte: u8, claimant_id: &[u8; 32], cluster_root: &[u8; 32], cap: u64, nonce: u64, expiry: u64,
) -> (Box<AnchorFiduciaryEndorsement>, [u8; 32]) {
    let (sk, pk, anchor_id) = keypair(seed_byte, 1, b"anchor");
    let msg = anchor_endorsement_digest(claimant_id, &anchor_id, cluster_root, cap, nonce, expiry);
    let signature = sign_bytes(&sk, &msg, CTX_ANCHOR_ENDORSEMENT);
    (
        Box::new(AnchorFiduciaryEndorsement {
            anchor_id, anchor_pk: pk, signature, cluster_root: *cluster_root,
            endorsed_cap_units: cap, nonce, expiry_epoch: expiry,
        }),
        anchor_id,
    )
}

#[test]
fn valid_issuance_worker_sig_rate_cap_domain_mode_and_history_auth() {
    let (w_sk, w_pk, w_id) = keypair(0x11, 1, b"worker");
    let (p1_sk, p1_pk, p1_id) = keypair(0x22, 1, b"peer1");
    let (rogue_sk, rogue_pk, _) = keypair(0x33, 2, b"rogue");
    let prior = [PriorWindowEntry { issued_at_epoch: 100_000, duration_minutes: 240 }];
    let (hist, hist_pin, hist1_digest) = sign_history(0x44, &w_id, 119_800, 1, [0u8; 32], &prior);
    let (stale_hist, _, _) = sign_history(0x44, &w_id, 119_000, 1, [0u8; 32], &prior);
    let hist_pins = [hist_pin];
    let peer_pins = [p1_id];

    let mut req = Box::new(VitalWorkIssuanceRequest {
        worker_id: w_id, worker_pk: w_pk, worker_signature: [0u8; ML_DSA_65_SIG_LEN],
        domain: VitalWorkDomain::DirectHumanCare, tranche: CurrencyTranche::CommunityReciprocity,
        witness_mode: WitnessMode::BilateralBeneficiaryCoSign, duration_minutes: 360, minted_units: 8_000,
        issued_at_epoch: 120_000, hmc_site_proof_digest: None, hmc_container_bytes: None, hmc_issuer_pk: None,
        consensus_root: [0u8; 32], consensus_proof_branch: &[], trusted_consensus_roots: &[],
        prior_window_entries: &prior, authenticated_history: &hist, trusted_ledger_pk_digests: &hist_pins,
        co_signers: &[], trusted_peer_pk_digests: &peer_pins,
    });
    let digest = issuance_signing_digest(&req);
    req.worker_signature = sign_bytes(&w_sk, &digest, CTX_VITAL_WORK_WORKER);
    let cs_ok = vec![CoSignerAttestation { signer_id: p1_id, signer_pk: p1_pk, signature: sign_bytes(&p1_sk, &digest, CTX_VITAL_WORK_ISSUANCE) }];
    let cs_rogue = vec![CoSignerAttestation { signer_id: *blake3::hash(&rogue_pk).as_bytes(), signer_pk: rogue_pk, signature: sign_bytes(&rogue_sk, &digest, CTX_VITAL_WORK_ISSUANCE) }];
    req.co_signers = &cs_ok;
    let mut guard = EndorsementReplayGuard::new();
    let receipt = validate_vital_work_issuance(&req, &mut guard).unwrap();
    assert_eq!((receipt.window_minutes_total, receipt.minted_units), (600, 8_000));

    // Replaying seq=1 snapshot MUST fail with StaleWindowHistory.
    assert_eq!(validate_vital_work_issuance(&req, &mut guard), Err(CurrencyError::StaleWindowHistory));
    // Stale snapshot (> 300s old) MUST fail with InvalidWindowTimestamp.
    let mut fresh_guard = EndorsementReplayGuard::new();
    assert_eq!(validate_vital_work_issuance(&VitalWorkIssuanceRequest { authenticated_history: &stale_hist, ..*req }, &mut fresh_guard), Err(CurrencyError::InvalidWindowTimestamp));
    // Reject untrusted co-signer, stripped prior history, domain/mode mismatch, rate cap, and 601m cap.
    assert_eq!(validate_vital_work_issuance(&VitalWorkIssuanceRequest { co_signers: &cs_rogue, ..*req }, &mut fresh_guard), Err(CurrencyError::UntrustedCoSignerKey));
    assert_eq!(validate_vital_work_issuance(&VitalWorkIssuanceRequest { prior_window_entries: &[], ..*req }, &mut fresh_guard), Err(CurrencyError::InvalidLedgerHistoryRoot));
    assert_eq!(validate_vital_work_issuance(&VitalWorkIssuanceRequest { witness_mode: WitnessMode::PeerEpistemicMerge, ..*req }, &mut fresh_guard), Err(CurrencyError::DomainWitnessModeMismatch));
    assert_eq!(
        validate_vital_work_issuance(&VitalWorkIssuanceRequest { duration_minutes: 10, minted_units: 60_001, ..*req }, &mut fresh_guard),
        Err(CurrencyError::RateCapExceeded { minted: 60_001, max_allowed: 60_000 })
    );
    assert_eq!(validate_vital_work_issuance(&VitalWorkIssuanceRequest { duration_minutes: 361, ..*req }, &mut fresh_guard), Err(CurrencyError::Physiological24hCapExceeded { window_minutes: 601 }));

    // Chaining seq=2 with wrong prev_snapshot_digest fails; valid prev_snapshot_digest succeeds.
    let (bad_h2, _, _) = sign_history(0x44, &w_id, 120_010, 2, [0xFEu8; 32], &prior);
    let mut req2 = Box::new(VitalWorkIssuanceRequest { issued_at_epoch: 120_050, authenticated_history: &bad_h2, ..*req });
    assert_eq!(validate_vital_work_issuance(&req2, &mut guard), Err(CurrencyError::StaleWindowHistory));
    let (ok_h2, _, _) = sign_history(0x44, &w_id, 120_010, 2, hist1_digest, &[]);
    req2.authenticated_history = &ok_h2;
    req2.prior_window_entries = &[];
    let d2 = issuance_signing_digest(&req2);
    req2.worker_signature = sign_bytes(&w_sk, &d2, CTX_VITAL_WORK_WORKER);
    let cs2 = vec![CoSignerAttestation { signer_id: p1_id, signer_pk: p1_pk, signature: sign_bytes(&p1_sk, &d2, CTX_VITAL_WORK_ISSUANCE) }];
    req2.co_signers = &cs2;
    assert!(validate_vital_work_issuance(&req2, &mut guard).is_ok());
}

#[test]
fn site_steward_quorum_requires_two_stewards_hmc_container_and_consensus_proof() {
    let (w_sk, w_pk, w_id) = keypair(0x12, 1, b"worker");
    let (s1_sk, s1_pk, s1_id) = keypair(0x23, 1, b"stew1");
    let (s2_sk, s2_pk, s2_id) = keypair(0x24, 2, b"stew2");
    let hmc_vk = {
        let (_, vk) = VaultMasterSeed::from_bytes([0x23u8; 32]).derive_mldsa65_keypair(VaultBranch::MutualCredit, 1, b"stew1");
        Box::new(vk)
    };
    let mut hmc_buf = vec![0u8; 16_384];
    let streams = [HmcStreamInput { stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42, codec: 0, flags: 0, stride_bytes: 48, payload: &[0x55; 96] }];
    let hmc_len = write_tier_b_hmc(&streams, 42, 0, &s1_sk, &hmc_vk, &mut hmc_buf).unwrap();
    let hmc_root = hmc_kit::verify_tier_b_hmc(&hmc_buf[..hmc_len], &hmc_vk).unwrap().header.merkle_root;
    let sibling = [0x9Au8; 32];
    let consensus_root = hash_consensus_pair(&compute_consensus_leaf(&hmc_root), &sibling);
    let (hist, hist_pin, _) = sign_history(0x45, &w_id, 199_800, 1, [0u8; 32], &[]);
    let peer_pins = [s1_id, s2_id];
    let hist_pins = [hist_pin];
    let c_roots = [consensus_root];
    let branch = [sibling];

    let mut req = Box::new(VitalWorkIssuanceRequest {
        worker_id: w_id, worker_pk: w_pk, worker_signature: [0u8; ML_DSA_65_SIG_LEN],
        domain: VitalWorkDomain::EcologicalStewardship, tranche: CurrencyTranche::CommunityReciprocity,
        witness_mode: WitnessMode::SiteStewardQuorumHmc, duration_minutes: 120, minted_units: 1_000,
        issued_at_epoch: 200_000, hmc_site_proof_digest: Some(hmc_root),
        hmc_container_bytes: Some(&hmc_buf[..hmc_len]), hmc_issuer_pk: Some(&s1_pk),
        consensus_root, consensus_proof_branch: &branch, trusted_consensus_roots: &c_roots,
        prior_window_entries: &[], authenticated_history: &hist, trusted_ledger_pk_digests: &hist_pins,
        co_signers: &[], trusted_peer_pk_digests: &peer_pins,
    });
    let digest = issuance_signing_digest(&req);
    req.worker_signature = sign_bytes(&w_sk, &digest, CTX_VITAL_WORK_WORKER);
    let cs1 = CoSignerAttestation { signer_id: s1_id, signer_pk: s1_pk, signature: sign_bytes(&s1_sk, &digest, CTX_VITAL_WORK_ISSUANCE) };
    let cs2 = CoSignerAttestation { signer_id: s2_id, signer_pk: s2_pk, signature: sign_bytes(&s2_sk, &digest, CTX_VITAL_WORK_ISSUANCE) };
    let one: Vec<CoSignerAttestation> = vec![cs1.clone()];
    let two: Vec<CoSignerAttestation> = vec![cs1, cs2];
    let mut g = EndorsementReplayGuard::new();
    // Self-attested HMC (worker_pk == hmc_issuer_pk) MUST fail with SelfMintingForbidden.
    assert_eq!(validate_vital_work_issuance(&VitalWorkIssuanceRequest { hmc_issuer_pk: Some(&w_pk), co_signers: &two, ..*req }, &mut g), Err(CurrencyError::SelfMintingForbidden));
    assert_eq!(validate_vital_work_issuance(&VitalWorkIssuanceRequest { co_signers: &one, ..*req }, &mut g), Err(CurrencyError::InsufficientCoSigners));
    assert!(validate_vital_work_issuance(&VitalWorkIssuanceRequest { co_signers: &two, ..*req }, &mut g).is_ok());
    assert_eq!(validate_vital_work_issuance(&VitalWorkIssuanceRequest { co_signers: &two, consensus_proof_branch: &[[0xFF; 32]], ..*req }, &mut EndorsementReplayGuard::new()), Err(CurrencyError::InvalidConsensusProof));
}

#[test]
fn max_flow_collusion_rings_cluster_binding_and_replay_protection() {
    let claimant = [0x44u8; 32];
    let (_, _, anchor_id) = keypair(0x77, 1, b"anchor");
    let trusted = [anchor_id];
    let mut guard = EndorsementReplayGuard::new();

    let nodes = [claimant, [0x11u8; 32], [0x22u8; 32], anchor_id];
    let edges = [
        TrustEdge { from: 2, to: 3, capacity: 250 }, TrustEdge { from: 0, to: 1, capacity: 5_000 },
        TrustEdge { from: 0, to: 2, capacity: 5_000 }, TrustEdge { from: 1, to: 3, capacity: 350 },
    ];
    let root = compute_trust_graph_root(4, &nodes, &edges).unwrap();
    let (anchor, _) = sign_anchor(0x77, &claimant, &root, 10_000, 1, 486_400);
    let ok = authorize_reserve_redemption(&claimant, 600, CurrencyTranche::ReserveRedeemable, 400_000, &anchor, &trusted, 4, &nodes, &edges, 0, 3, &mut guard).unwrap();
    assert_eq!((ok.authorized_units, ok.max_flow_capacity), (600, 600));
    assert_eq!(authorize_reserve_redemption(&claimant, 100, CurrencyTranche::ReserveRedeemable, 400_000, &anchor, &trusted, 4, &nodes, &edges, 0, 3, &mut guard), Err(CurrencyError::EndorsementAlreadyRedeemed));

    let bad_edges = [TrustEdge { from: 0, to: 3, capacity: 9_999 }];
    let (a2, _) = sign_anchor(0x77, &claimant, &root, 10_000, 2, 486_400);
    assert_eq!(authorize_reserve_redemption(&claimant, 100, CurrencyTranche::ReserveRedeemable, 400_000, &a2, &trusted, 4, &nodes, &bad_edges, 0, 3, &mut guard), Err(CurrencyError::ClusterRootMismatch));
    assert_eq!(authorize_reserve_redemption(&claimant, 100, CurrencyTranche::ReserveRedeemable, 400_000, &a2, &trusted, 4, &nodes, &edges, 1, 3, &mut guard), Err(CurrencyError::NodeIdentityBindingMismatch));

    let ring2_nodes = [claimant, [0xA1u8; 32], anchor_id];
    let ring2_edges = [TrustEdge { from: 0, to: 1, capacity: 100_000 }, TrustEdge { from: 1, to: 0, capacity: 100_000 }];
    let ring2_root = compute_trust_graph_root(3, &ring2_nodes, &ring2_edges).unwrap();
    let (a_r2, _) = sign_anchor(0x77, &claimant, &ring2_root, 50_000, 3, 486_400);
    assert_eq!(
        authorize_reserve_redemption(&claimant, 1_000, CurrencyTranche::ReserveRedeemable, 400_000, &a_r2, &trusted, 3, &ring2_nodes, &ring2_edges, 0, 2, &mut guard),
        Err(CurrencyError::RedemptionExceedsTrustFlow { requested: 1_000, max_flow: 0 })
    );

    let ring5_nodes = [claimant, [0xB1u8; 32], [0xB2u8; 32], [0xB3u8; 32], [0xB4u8; 32], anchor_id];
    let ring5_edges = [
        TrustEdge { from: 0, to: 1, capacity: 100_000 }, TrustEdge { from: 1, to: 2, capacity: 100_000 },
        TrustEdge { from: 2, to: 3, capacity: 100_000 }, TrustEdge { from: 3, to: 4, capacity: 100_000 },
        TrustEdge { from: 4, to: 0, capacity: 100_000 }, TrustEdge { from: 4, to: 5, capacity: 120 },
    ];
    let ring5_root = compute_trust_graph_root(6, &ring5_nodes, &ring5_edges).unwrap();
    let (a_r5, _) = sign_anchor(0x77, &claimant, &ring5_root, 50_000, 4, 486_400);
    assert_eq!(
        authorize_reserve_redemption(&claimant, 500, CurrencyTranche::ReserveRedeemable, 400_000, &a_r5, &trusted, 6, &ring5_nodes, &ring5_edges, 0, 5, &mut guard),
        Err(CurrencyError::RedemptionExceedsTrustFlow { requested: 500, max_flow: 120 })
    );
}

#[test]
fn replay_guard_24h_eviction_prevents_bricking_across_days() {
    let mut guard = EndorsementReplayGuard::new();
    for i in 0..MAX_ENDORSEMENT_HISTORY {
        let mut aid = [0u8; 32];
        aid[0] = (i % MAX_TRACKED_ANCHORS) as u8 + 1;
        let mut dig = [0u8; 32];
        dig[0..8].copy_from_slice(&(i as u64 + 1).to_le_bytes());
        guard.record(&aid, (i as u64) + 1, &dig, 1_000).unwrap();
    }
    assert_eq!((guard.used_digest_count(), guard.anchor_count()), (MAX_ENDORSEMENT_HISTORY, MAX_TRACKED_ANCHORS));
    // Within 24h, capacity is full; after 86,401s, expired entries evict cleanly.
    assert_eq!(guard.record(&[0xFFu8; 32], 1, &[0xFFu8; 32], 1_500), Err(CurrencyError::ReplayGuardCapacityFull));
    assert!(guard.record(&[0xFFu8; 32], 1, &[0xFFu8; 32], 1_000 + WINDOW_24H_SECONDS + 1).is_ok());
    assert_eq!((guard.used_digest_count(), guard.anchor_count()), (1, 1));
}

#[test]
fn demurrage_conservation_and_strict_subdomain_separation() {
    let buffer = LeU128::from_u64(10_000);
    let below = apply_surplus_demurrage(LeU128::from_u64(8_000), buffer, 500).unwrap();
    assert_eq!((below.remaining_balance, below.recycled_to_commons_pool), (LeU128::from_u64(8_000), LeU128::ZERO));
    let bal = LeU128::from_u64(15_333);
    let out = apply_surplus_demurrage(bal, buffer, 250).unwrap();
    assert_eq!((out.protected_respite_units, out.recycled_to_commons_pool), (buffer, LeU128::from_u64(133)));
    assert_eq!(out.remaining_balance.checked_add(out.recycled_to_commons_pool), Some(bal));
    assert_eq!(validate_domain_conversion(VitalWorkDomain::DirectHumanCare, CurrencyTranche::CommunityReciprocity, VitalWorkDomain::DirectHumanCare, CurrencyTranche::CommunityReciprocity), Ok(()));
    assert_eq!(validate_domain_conversion(VitalWorkDomain::DirectHumanCare, CurrencyTranche::CommunityReciprocity, VitalWorkDomain::CommunityInfrastructure, CurrencyTranche::CommunityReciprocity), Err(CurrencyError::CrossDomainConversionForbidden));
    assert_eq!(validate_domain_conversion(VitalWorkDomain::DirectHumanCare, CurrencyTranche::CommunityReciprocity, VitalWorkDomain::DirectHumanCare, CurrencyTranche::ReserveRedeemable), Err(CurrencyError::CrossDomainConversionForbidden));
}
