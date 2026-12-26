// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

extern crate std;

use std::boxed::Box;
use std::vec;
use std::vec::Vec;
use super::*;
use qualia_tax::evaluate_dual_leg_brokered_settlement;
use qualia_vault::{VaultBranch, VaultMasterSeed};

const LOT_COMMITMENT: [u8; 32] = [0x42u8; 32];
const FLOOR_CENTS: u64 = 3_509_750;
const ISSUED_EPOCH: u64 = 1_798_700_000;
const NOW_EPOCH: u64 = 1_798_700_100;
const EXPIRY_EPOCH: u64 = 1_798_761_600;

fn build_intent(
    tag: u8,
    agreed_cents: u64,
    comm_bps: u32,
    max_comm_bps: u32,
    agency_role: u8,
    nonce: u64,
) -> BrokeredDealIntent {
    BrokeredDealIntent {
        intent_id: [tag; 32],
        lot_commitment: LOT_COMMITMENT,
        broker_entity_commitment: [0x80u8.wrapping_add(tag); 32],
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

#[test]
fn sheet3_aead_rfq_auction_authoritative_floor_and_accreditation() {
    let auc_seed = VaultMasterSeed::from_bytes([0x99u8; 32]);
    let (auc_dk, auc_ek) = {
        let (dk, ek) = auc_seed.derive_mlkem768_keypair(VaultBranch::CommercialContracts, 1, b"rfq-auc");
        (Box::new(dk), Box::new(ek))
    };
    let intents = [
        build_intent(0x01, 3_586_965, 150, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_BUYER_FIDUCIARY, 1),
        build_intent(0x02, 3_595_739, 480, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_SELLER_FIDUCIARY, 2),
        build_intent(0x03, 3_386_909, 100, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_BUYER_FIDUCIARY, 3),
        build_intent(0x04, 3_650_000, 850, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_DISCLOSED_MATCHMAKER, 4),
        build_intent(0x05, 3_700_000, 120, DEFAULT_CIVIC_BROKER_MAX_BPS, BROKER_AGENCY_UNDISCLOSED_DUAL, 5),
    ];
    let bkeys: Vec<_> = [
        (0x11u8, 1u64, &b"b0"[..]),
        (0x22u8, 2u64, &b"b1"[..]),
        (0x33u8, 3u64, &b"b2"[..]),
        (0x44u8, 4u64, &b"b3"[..]),
        (0x55u8, 5u64, &b"b4"[..]),
    ]
    .into_iter()
    .map(|(seed, idx, tag)| {
        let (sk, vk) = VaultMasterSeed::from_bytes([seed; 32]).derive_mldsa65_keypair(VaultBranch::CommercialContracts, idx, tag);
        (Box::new(sk), Box::new(vk))
    })
    .collect();
    let accredited: Vec<AccreditedBrokerEntry> = (0..MAX_RFQ_BIDS)
        .map(|i| AccreditedBrokerEntry {
            broker_pk_digest: hash_broker_vk(&bkeys[i].1),
            broker_entity_commitment: intents[i].broker_entity_commitment,
        })
        .collect();
    let quotes: Vec<SealedBrokerQuote> = (0..MAX_RFQ_BIDS)
        .map(|i| {
            seal_broker_quote(&intents[i], &auc_ek, &bkeys[i].0, [0xA1 + i as u8; 32], ISSUED_EPOCH, QUOTE_FLAG_SEALED_RFQ).unwrap()
        })
        .collect();
    let subs: Vec<RfqQuoteSubmission<'_>> = (0..MAX_RFQ_BIDS)
        .map(|i| {
            let salt = [0xB1 + i as u8; 32];
            RfqQuoteSubmission { quote: &quotes[i], broker_vk: &bkeys[i].1, commitment: compute_quote_commitment(&quotes[i], &salt), commit_salt: salt }
        })
        .collect();
    let mut statuses = [BidEvaluation::default(); MAX_RFQ_BIDS];
    let winner = evaluate_sealed_rfq_auction(
        &subs, &auc_dk, &LOT_COMMITMENT, LeU128::from_u64(FLOOR_CENTS), &accredited, DEFAULT_CIVIC_BROKER_MAX_BPS, NOW_EPOCH, &mut statuses,
    ).unwrap().unwrap();
    assert_eq!((winner.slot_index, winner.bid.net_proceeds_units.to_u128()), (0, 3_533_161));
    assert_eq!(statuses[2], BidEvaluation::Rejected(BrokerError::BelowResourceFloor { agreed: LeU128::from_u64(3_386_909), floor: LeU128::from_u64(FLOOR_CENTS) }));
    assert_eq!(statuses[3], BidEvaluation::Rejected(BrokerError::CommissionCapExceeded { bps: 850, max_bps: DEFAULT_CIVIC_BROKER_MAX_BPS }));
    assert_eq!(statuses[4], BidEvaluation::Rejected(BrokerError::InvalidAgencyRole(BROKER_AGENCY_UNDISCLOSED_DUAL)));

    let tax = evaluate_dual_leg_brokered_settlement(winner.bid.agreed_gross_units, winner.bid.broker_commission_bps, 4_000, 1_000, 1_000, false).unwrap();
    assert_eq!((tax.broker_fee, tax.net_proceeds, tax.reconciliation_variance), (winner.bid.broker_fee_units, winner.bid.net_proceeds_units, LeU128::ZERO));

    // Broker self-reported low floor MUST fail against auctioneer-authoritative floor!
    let mut spoofed_floor = intents[0];
    spoofed_floor.base_resource_floor_units = LeU128::from_u64(1);
    assert_eq!(
        evaluate_brokered_intent(&spoofed_floor, &LOT_COMMITMENT, LeU128::from_u64(FLOOR_CENTS), &[spoofed_floor.broker_entity_commitment], DEFAULT_CIVIC_BROKER_MAX_BPS, NOW_EPOCH),
        Err(BrokerError::BelowResourceFloor { agreed: LeU128::from_u64(1), floor: LeU128::from_u64(FLOOR_CENTS) })
    );
    // Unaccredited broker MUST fail closed!
    assert_eq!(
        evaluate_brokered_intent(&intents[0], &LOT_COMMITMENT, LeU128::from_u64(FLOOR_CENTS), &[], DEFAULT_CIVIC_BROKER_MAX_BPS, NOW_EPOCH),
        Err(BrokerError::UnaccreditedBroker)
    );
}

#[test]
fn chacha20poly1305_roundtrip_mandatory_flags_expiry_and_bounded_capacity() {
    let master = VaultMasterSeed::from_bytes([0x7Au8; 32]);
    let (auc_dk, auc_ek) = {
        let (dk, ek) = master.derive_mlkem768_keypair(VaultBranch::CommercialContracts, 10, b"auc");
        (Box::new(dk), Box::new(ek))
    };
    let wrong_dk = {
        let (dk, _) = master.derive_mlkem768_keypair(VaultBranch::MutualCredit, 10, b"auc");
        Box::new(dk)
    };
    let (broker_sk, broker_vk) = {
        let (sk, vk) = master.derive_mldsa65_keypair(VaultBranch::CommercialContracts, 11, b"broker");
        (Box::new(sk), Box::new(vk))
    };
    let intent = build_intent(0x77, 3_586_965, 150, STANDARD_ESG_BROKER_MAX_BPS, BROKER_AGENCY_DISCLOSED_MATCHMAKER, 99);
    assert_eq!(BrokeredDealIntent::from_bytes(&intent.to_bytes()), intent);

    assert_eq!(seal_broker_quote(&intent, &auc_ek, &broker_sk, [0x5D; 32], ISSUED_EPOCH, 0), Err(BrokerError::MissingRequiredFlags));
    assert_eq!(seal_broker_quote(&intent, &auc_ek, &broker_sk, [0x5D; 32], EXPIRY_EPOCH + 1, QUOTE_FLAG_SEALED_RFQ), Err(BrokerError::QuoteIssuedAfterExpiry { issued_epoch: EXPIRY_EPOCH + 1, expiry_epoch: EXPIRY_EPOCH }));
    let quote = Box::new(seal_broker_quote(&intent, &auc_ek, &broker_sk, [0x5D; 32], ISSUED_EPOCH, QUOTE_FLAG_SEALED_RFQ).unwrap());
    assert_eq!(unseal_broker_quote(&quote, &auc_dk, &broker_vk, NOW_EPOCH).unwrap(), intent);
    assert_eq!(unseal_broker_quote(&quote, &wrong_dk, &broker_vk, NOW_EPOCH), Err(BrokerError::AeadDecryptionFailed));

    let mut bad_rail = intent;
    bad_rail.rail_mode = SettlementRailMode::CooperativeFiatReserve.as_u8();
    assert_eq!(evaluate_brokered_intent(&bad_rail, &LOT_COMMITMENT, LeU128::from_u64(FLOOR_CENTS), &[intent.broker_entity_commitment], DEFAULT_CIVIC_BROKER_MAX_BPS, NOW_EPOCH), Err(BrokerError::CustodialRailForbidden(2)));
    let mut no_fee_flag = intent;
    no_fee_flag.flags = INTENT_FLAG_NON_CUSTODIAL_ONLY;
    assert_eq!(evaluate_brokered_intent(&no_fee_flag, &LOT_COMMITMENT, LeU128::from_u64(FLOOR_CENTS), &[intent.broker_entity_commitment], DEFAULT_CIVIC_BROKER_MAX_BPS, NOW_EPOCH), Err(BrokerError::MissingRequiredFlags));

    let too_many = vec![intent; MAX_SEEN_TRACK + 1];
    let mut out = vec![BidEvaluation::default(); MAX_SEEN_TRACK + 1];
    assert_eq!(evaluate_rfq_auction(&too_many, &LOT_COMMITMENT, LeU128::from_u64(FLOOR_CENTS), &[intent.broker_entity_commitment], DEFAULT_CIVIC_BROKER_MAX_BPS, NOW_EPOCH, &mut out), Err(BrokerError::AuctionCapacityExceeded));
}
