// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;
use qualia_tax::evaluate_dual_leg_brokered_settlement;
use qualia_vault::{VaultBranch, VaultMasterSeed};

const LOT_COMMITMENT: [u8; 32] = [0x42u8; 32];
const FLOOR_CENTS: u64 = 3_509_750;
const ISSUED_EPOCH: u64 = 1_798_700_000;
const NOW_EPOCH: u64 = 1_798_700_100;
const EXPIRY_EPOCH: u64 = 1_798_761_600;

fn intent_id(tag: u8) -> [u8; 32] {
    [tag; 32]
}

fn build_intent(
    tag: u8,
    agreed_cents: u64,
    comm_bps: u32,
    max_comm_bps: u32,
    agency_role: u8,
    nonce: u64,
) -> BrokeredDealIntent {
    BrokeredDealIntent {
        intent_id: intent_id(tag),
        lot_commitment: LOT_COMMITMENT,
        base_resource_floor_units: LeU128::from_u64(FLOOR_CENTS),
        agreed_settlement_units: LeU128::from_u64(agreed_cents),
        broker_commission_bps: comm_bps,
        max_commission_bps: max_comm_bps,
        agency_role,
        rail_mode: SettlementRailMode::NonCustodialBrokeredDvp.as_u8(),
        flags: INTENT_FLAG_NON_CUSTODIAL_ONLY | INTENT_FLAG_DISCLOSED_FEE_TABLE,
        reserved_pad: [0u8; 5],
        expiry_epoch: EXPIRY_EPOCH,
        nonce,
    }
}

fn sheet3_intents() -> [BrokeredDealIntent; MAX_RFQ_BIDS] {
    [
        // BID-01 Meridian: BuyerFiduciary, +220 bps -> 3_586_965, 150 bps -> 53_804 fee, 3_533_161 net
        build_intent(0x01, 3_586_965, 150, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_BUYER_FIDUCIARY, 1),
        // BID-02 Pacific: SellerFiduciary, +245 bps -> 3_595_739, 480 bps -> 172_595 fee, 3_423_144 net
        build_intent(0x02, 3_595_739, 480, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_SELLER_FIDUCIARY, 2),
        // BID-03 Apex: -350 bps -> 3_386_909 (< floor)
        build_intent(0x03, 3_386_909, 100, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_BUYER_FIDUCIARY, 3),
        // BID-04 Vanguard: 850 bps comm (> 500 bps cap)
        build_intent(0x04, 3_650_000, 850, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_DISCLOSED_MATCHMAKER, 4),
        // BID-05 Opaque: Undisclosed dual agency (0x04)
        build_intent(0x05, 3_700_000, 120, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_UNDISCLOSED_DUAL, 5),
    ]
}

#[test]
fn sheet3_blinded_rfq_auction_exact_cents_and_tax_cross_check() {
    let floor = LeU128::from_u64(FLOOR_CENTS);
    assert_eq!(floor.mul_bps_round_half_up(10_220).unwrap().to_u128(), 3_586_965);
    assert_eq!(floor.mul_bps_round_half_up(10_245).unwrap().to_u128(), 3_595_739);
    assert_eq!(floor.mul_bps_round_half_up(9_650).unwrap().to_u128(), 3_386_909);

    let auctioneer_seed = VaultMasterSeed::from_bytes([0x99u8; 32]);
    let (auctioneer_dk, auctioneer_ek) =
        auctioneer_seed.derive_mlkem768_keypair(VaultBranch::CommercialContracts, 1, b"rfq-auc");

    let intents = sheet3_intents();
    let broker_keys = [
        VaultMasterSeed::from_bytes([0x11u8; 32]).derive_mldsa65_keypair(VaultBranch::CommercialContracts, 1, b"meridian"),
        VaultMasterSeed::from_bytes([0x22u8; 32]).derive_mldsa65_keypair(VaultBranch::CommercialContracts, 2, b"pacific"),
        VaultMasterSeed::from_bytes([0x33u8; 32]).derive_mldsa65_keypair(VaultBranch::CommercialContracts, 3, b"apex"),
        VaultMasterSeed::from_bytes([0x44u8; 32]).derive_mldsa65_keypair(VaultBranch::CommercialContracts, 4, b"vanguard"),
        VaultMasterSeed::from_bytes([0x55u8; 32]).derive_mldsa65_keypair(VaultBranch::CommercialContracts, 5, b"opaque"),
    ];

    let q0 = seal_broker_quote(&intents[0], &auctioneer_ek, &broker_keys[0].0, [0xA1; 32], ISSUED_EPOCH, QUOTE_FLAG_SEALED_RFQ).unwrap();
    let q1 = seal_broker_quote(&intents[1], &auctioneer_ek, &broker_keys[1].0, [0xA2; 32], ISSUED_EPOCH, QUOTE_FLAG_SEALED_RFQ).unwrap();
    let q2 = seal_broker_quote(&intents[2], &auctioneer_ek, &broker_keys[2].0, [0xA3; 32], ISSUED_EPOCH, QUOTE_FLAG_SEALED_RFQ).unwrap();
    let q3 = seal_broker_quote(&intents[3], &auctioneer_ek, &broker_keys[3].0, [0xA4; 32], ISSUED_EPOCH, QUOTE_FLAG_SEALED_RFQ).unwrap();
    let q4 = seal_broker_quote(&intents[4], &auctioneer_ek, &broker_keys[4].0, [0xA5; 32], ISSUED_EPOCH, QUOTE_FLAG_SEALED_RFQ).unwrap();

    let salts = [[0xB1; 32], [0xB2; 32], [0xB3; 32], [0xB4; 32], [0xB5; 32]];
    let submissions = [
        RfqQuoteSubmission { quote: &q0, broker_vk: &broker_keys[0].1, commitment: compute_quote_commitment(&q0, &salts[0]), commit_salt: salts[0] },
        RfqQuoteSubmission { quote: &q1, broker_vk: &broker_keys[1].1, commitment: compute_quote_commitment(&q1, &salts[1]), commit_salt: salts[1] },
        RfqQuoteSubmission { quote: &q2, broker_vk: &broker_keys[2].1, commitment: compute_quote_commitment(&q2, &salts[2]), commit_salt: salts[2] },
        RfqQuoteSubmission { quote: &q3, broker_vk: &broker_keys[3].1, commitment: compute_quote_commitment(&q3, &salts[3]), commit_salt: salts[3] },
        RfqQuoteSubmission { quote: &q4, broker_vk: &broker_keys[4].1, commitment: compute_quote_commitment(&q4, &salts[4]), commit_salt: salts[4] },
    ];

    let mut statuses = [BidEvaluation::default(); MAX_RFQ_BIDS];
    let winner = evaluate_sealed_rfq_auction(
        &submissions,
        &auctioneer_dk,
        &LOT_COMMITMENT,
        DEFAULT_CIVIC_BROKER_MAX_BPS,
        NOW_EPOCH,
        &mut statuses,
    )
    .unwrap()
    .expect("BID-01 Meridian must win");

    assert_eq!(winner.slot_index, 0);
    assert_eq!(winner.bid.intent_id, intent_id(0x01));
    assert_eq!(winner.bid.agency_role, BrokerAgencyRole::BuyerFiduciary);
    assert_eq!(winner.bid.agreed_gross_units.to_u128(), 3_586_965);
    assert_eq!(winner.bid.broker_fee_units.to_u128(), 53_804);
    assert_eq!(winner.bid.net_proceeds_units.to_u128(), 3_533_161);

    assert_eq!(statuses[0], BidEvaluation::Valid(winner.bid));
    assert_eq!(
        statuses[1],
        BidEvaluation::Valid(EvaluatedBid {
            intent_id: intent_id(0x02),
            agency_role: BrokerAgencyRole::SellerFiduciary,
            agreed_gross_units: LeU128::from_u64(3_595_739),
            broker_fee_units: LeU128::from_u64(172_595),
            net_proceeds_units: LeU128::from_u64(3_423_144),
            broker_commission_bps: 480,
            nonce: 2,
        })
    );
    assert_eq!(
        statuses[2],
        BidEvaluation::Rejected(BrokerError::BelowResourceFloor {
            agreed: LeU128::from_u64(3_386_909),
            floor: LeU128::from_u64(FLOOR_CENTS),
        })
    );
    assert_eq!(
        statuses[3],
        BidEvaluation::Rejected(BrokerError::CommissionCapExceeded {
            bps: 850,
            max_bps: DEFAULT_CIVIC_BROKER_MAX_BPS,
        })
    );
    assert_eq!(
        statuses[4],
        BidEvaluation::Rejected(BrokerError::InvalidAgencyRole(BROKER_AGENCY_UNDISCLOSED_DUAL))
    );

    // Cross-verify winning bid matches qualia-tax dual-leg brokered settlement math.
    let tax = evaluate_dual_leg_brokered_settlement(
        winner.bid.agreed_gross_units,
        winner.bid.broker_commission_bps,
        4_000,
        1_000,
        1_000,
        false,
    )
    .unwrap();
    assert_eq!(tax.broker_fee, winner.bid.broker_fee_units);
    assert_eq!(tax.net_proceeds, winner.bid.net_proceeds_units);
    assert_eq!(tax.reconciliation_variance, LeU128::ZERO);

    // Verify revealed-only evaluator enforces stricter STANDARD_ESG_BROKER_MAX_BPS (250 bps).
    let mut esg_statuses = [BidEvaluation::default(); MAX_RFQ_BIDS];
    let esg_winner = evaluate_rfq_auction(
        &intents,
        &LOT_COMMITMENT,
        STANDARD_ESG_BROKER_MAX_BPS,
        NOW_EPOCH,
        &mut esg_statuses,
    )
    .unwrap()
    .unwrap();
    assert_eq!(esg_winner.slot_index, 0);
    assert_eq!(
        esg_statuses[1],
        BidEvaluation::Rejected(BrokerError::CommissionCapExceeded {
            bps: 480,
            max_bps: STANDARD_ESG_BROKER_MAX_BPS,
        })
    );
}

#[test]
fn ml_kem_768_seal_unseal_roundtrip_and_tamper_rejections() {
    let master = VaultMasterSeed::from_bytes([0x7Au8; 32]);
    let (auc_dk, auc_ek) =
        master.derive_mlkem768_keypair(VaultBranch::CommercialContracts, 10, b"auc");
    let (wrong_dk, _) =
        master.derive_mlkem768_keypair(VaultBranch::MutualCredit, 10, b"auc");
    let (broker_sk, broker_vk) =
        master.derive_mldsa65_keypair(VaultBranch::CommercialContracts, 11, b"broker");
    let (_, wrong_vk) =
        master.derive_mldsa65_keypair(VaultBranch::CommercialContracts, 12, b"broker");

    let intent = build_intent(0x77, 3_586_965, 150, STANDARD_ESG_BROKER_MAX_BPS, BROKER_AGENCY_DISCLOSED_MATCHMAKER, 99);
    let quote = seal_broker_quote(&intent, &auc_ek, &broker_sk, [0x5Du8; 32], ISSUED_EPOCH, QUOTE_FLAG_SEALED_RFQ).unwrap();

    let unsealed = unseal_broker_quote(&quote, &auc_dk, &broker_vk, NOW_EPOCH).unwrap();
    assert_eq!(unsealed, intent);

    assert_eq!(
        unseal_broker_quote(&quote, &auc_dk, &wrong_vk, NOW_EPOCH),
        Err(BrokerError::BrokerKeyMismatch)
    );
    assert_eq!(
        unseal_broker_quote(&quote, &wrong_dk, &broker_vk, NOW_EPOCH),
        Err(BrokerError::MacVerificationFailed)
    );
    assert_eq!(
        unseal_broker_quote(&quote, &auc_dk, &broker_vk, ISSUED_EPOCH - 1),
        Err(BrokerError::QuoteFromFutureEpoch {
            issued_epoch: ISSUED_EPOCH,
            now_epoch: ISSUED_EPOCH - 1,
        })
    );

    let mut bad_ct = quote.clone();
    bad_ct.encrypted_payload[0] ^= 0x01;
    assert_eq!(
        unseal_broker_quote(&bad_ct, &auc_dk, &broker_vk, NOW_EPOCH),
        Err(BrokerError::InvalidMlDsaSignature)
    );

    let mut bad_mac = quote.clone();
    bad_mac.quote_mac[31] ^= 0x80;
    assert_eq!(
        unseal_broker_quote(&bad_mac, &auc_dk, &broker_vk, NOW_EPOCH),
        Err(BrokerError::InvalidMlDsaSignature)
    );

    let mut bad_pad = quote.clone();
    bad_pad.reserved_pad[94] = 0x01;
    assert_eq!(
        unseal_broker_quote(&bad_pad, &auc_dk, &broker_vk, NOW_EPOCH),
        Err(BrokerError::NonZeroPadding)
    );

    // Self-inflated max_commission_bps inside an intent cannot exceed the auction policy cap.
    let inflated = build_intent(0x88, 3_600_000, 600, 1_000, BROKER_AGENCY_BUYER_FIDUCIARY, 100);
    assert_eq!(
        evaluate_brokered_intent(&inflated, &LOT_COMMITMENT, DEFAULT_CIVIC_BROKER_MAX_BPS, NOW_EPOCH),
        Err(BrokerError::CommissionCapExceeded {
            bps: 600,
            max_bps: DEFAULT_CIVIC_BROKER_MAX_BPS,
        })
    );
}

#[test]
fn commit_reveal_rejects_bad_commitment_and_duplicate_broker() {
    let master = VaultMasterSeed::from_bytes([0x61u8; 32]);
    let (auc_dk, auc_ek) =
        master.derive_mlkem768_keypair(VaultBranch::CommercialContracts, 20, b"auc");
    let (broker_sk, broker_vk) =
        master.derive_mldsa65_keypair(VaultBranch::CommercialContracts, 21, b"broker");
    let i1 = build_intent(0x10, 3_586_965, 150, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_BUYER_FIDUCIARY, 1);
    let i2 = build_intent(0x11, 3_590_000, 100, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_BUYER_FIDUCIARY, 2);
    let i3 = build_intent(0x12, 3_600_000, 100, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_BUYER_FIDUCIARY, 3);
    let q1 = seal_broker_quote(&i1, &auc_ek, &broker_sk, [0xC1; 32], ISSUED_EPOCH, QUOTE_FLAG_SEALED_RFQ).unwrap();
    let q2 = seal_broker_quote(&i2, &auc_ek, &broker_sk, [0xC2; 32], ISSUED_EPOCH, QUOTE_FLAG_SEALED_RFQ).unwrap();
    let q3 = seal_broker_quote(&i3, &auc_ek, &broker_sk, [0xC3; 32], ISSUED_EPOCH, QUOTE_FLAG_SEALED_RFQ).unwrap();
    let salt = [0xD1; 32];
    let subs = [
        RfqQuoteSubmission { quote: &q1, broker_vk: &broker_vk, commitment: [0xFF; 32], commit_salt: salt },
        RfqQuoteSubmission { quote: &q2, broker_vk: &broker_vk, commitment: compute_quote_commitment(&q2, &salt), commit_salt: salt },
        RfqQuoteSubmission { quote: &q3, broker_vk: &broker_vk, commitment: compute_quote_commitment(&q3, &salt), commit_salt: salt },
    ];
    let mut statuses = [BidEvaluation::default(); 3];
    let winner = evaluate_sealed_rfq_auction(
        &subs,
        &auc_dk,
        &LOT_COMMITMENT,
        DEFAULT_CIVIC_BROKER_MAX_BPS,
        NOW_EPOCH,
        &mut statuses,
    )
    .unwrap()
    .expect("valid q2 must not be griefed by unverified slot 0");
    assert_eq!(winner.slot_index, 1);
    assert_eq!(winner.bid.intent_id, i2.intent_id);
    assert_eq!(statuses[0], BidEvaluation::Rejected(BrokerError::CommitmentMismatch));
    assert!(matches!(statuses[1], BidEvaluation::Valid(_)));
    assert_eq!(statuses[2], BidEvaluation::Rejected(BrokerError::DuplicateBroker));
}

#[test]
fn forged_junk_submission_cannot_grief_valid_broker_quote() {
    let master = VaultMasterSeed::from_bytes([0x62u8; 32]);
    let (auc_dk, auc_ek) =
        master.derive_mlkem768_keypair(VaultBranch::CommercialContracts, 30, b"auc");
    let (broker_sk, broker_vk) =
        master.derive_mldsa65_keypair(VaultBranch::CommercialContracts, 31, b"broker-x");
    let (_, other_vk) =
        master.derive_mldsa65_keypair(VaultBranch::CommercialContracts, 32, b"other");
    let valid_intent = build_intent(0x21, 3_586_965, 150, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_BUYER_FIDUCIARY, 7);
    let valid_quote = seal_broker_quote(&valid_intent, &auc_ek, &broker_sk, [0xE1; 32], ISSUED_EPOCH, QUOTE_FLAG_SEALED_RFQ).unwrap();
    let mut junk_quote = valid_quote.clone();
    junk_quote.quote_sig[0] ^= 0xFF;
    let salt_junk = [0xF1; 32];
    let salt_ok = [0xF2; 32];
    let subs = [
        // Slot 0 carries broker X's exact broker_pk_digest and intent_id with a valid commitment but forged sig.
        RfqQuoteSubmission { quote: &junk_quote, broker_vk: &broker_vk, commitment: compute_quote_commitment(&junk_quote, &salt_junk), commit_salt: salt_junk },
        // Slot 1 presents wrong broker_vk matching nothing.
        RfqQuoteSubmission { quote: &valid_quote, broker_vk: &other_vk, commitment: compute_quote_commitment(&valid_quote, &salt_ok), commit_salt: salt_ok },
        // Slot 2 is broker X's genuine quote and must win.
        RfqQuoteSubmission { quote: &valid_quote, broker_vk: &broker_vk, commitment: compute_quote_commitment(&valid_quote, &salt_ok), commit_salt: salt_ok },
    ];
    let mut statuses = [BidEvaluation::default(); 3];
    let winner = evaluate_sealed_rfq_auction(
        &subs,
        &auc_dk,
        &LOT_COMMITMENT,
        DEFAULT_CIVIC_BROKER_MAX_BPS,
        NOW_EPOCH,
        &mut statuses,
    )
    .unwrap()
    .expect("broker X valid quote must win");
    assert_eq!(winner.slot_index, 2);
    assert_eq!(statuses[0], BidEvaluation::Rejected(BrokerError::InvalidMlDsaSignature));
    assert_eq!(statuses[1], BidEvaluation::Rejected(BrokerError::BrokerKeyMismatch));
    assert!(matches!(statuses[2], BidEvaluation::Valid(_)));
}
