// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-heap commit-reveal sealed RFQ auction evaluator enforcing authoritative resource floor,
//! UBO-grounded broker allowlist, unconditional non-custodial DvP rails, and bounded capacity.

use ml_dsa::{MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use ml_kem::DecapsulationKey768;

use crate::{
    ct_eq_32, unseal_broker_quote, verify_quote_commitment, BrokerAgencyRole, BrokerError,
    BrokeredDealIntent, LeU128, SealedBrokerQuote, SettlementRailMode,
    BASIS_POINTS_ONE_HUNDRED_PCT, INTENT_ALLOWED_FLAGS_MASK, INTENT_REQUIRED_FLAGS_MASK,
};

pub const MAX_RFQ_BIDS: usize = 5;
/// Hard bounded auction tracking ceiling (prevents quadratic fallback DoS).
pub const MAX_SEEN_TRACK: usize = 64;

/// Accredited UBO-grounded broker entry binding a broker's `ML-DSA-65` key digest to its entity commitment.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AccreditedBrokerEntry {
    pub broker_pk_digest: [u8; 32],
    pub broker_entity_commitment: [u8; 32],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct EvaluatedBid {
    pub intent_id: [u8; 32],
    pub broker_entity_commitment: [u8; 32],
    pub agency_role: BrokerAgencyRole,
    pub agreed_gross_units: LeU128,
    pub broker_fee_units: LeU128,
    pub net_proceeds_units: LeU128,
    pub broker_commission_bps: u32,
    pub nonce: u64,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BidEvaluation {
    Valid(EvaluatedBid),
    Rejected(BrokerError),
}

impl Default for BidEvaluation {
    fn default() -> Self {
        Self::Rejected(BrokerError::EmptyIntentId)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AuctionWinner {
    pub slot_index: usize,
    pub bid: EvaluatedBid,
}

#[derive(Copy, Clone, Debug)]
pub struct RfqQuoteSubmission<'a> {
    pub quote: &'a SealedBrokerQuote,
    pub broker_vk: &'a MlDsaVerifyingKey<MlDsa65>,
    pub commitment: [u8; 32],
    pub commit_salt: [u8; 32],
}

fn is_better_bid(candidate: &EvaluatedBid, current: &EvaluatedBid) -> bool {
    let cand_net = candidate.net_proceeds_units.to_u128();
    let curr_net = current.net_proceeds_units.to_u128();
    if cand_net != curr_net {
        return cand_net > curr_net;
    }
    if candidate.broker_commission_bps != current.broker_commission_bps {
        return candidate.broker_commission_bps < current.broker_commission_bps;
    }
    if candidate.nonce != current.nonce {
        return candidate.nonce < current.nonce;
    }
    candidate.intent_id < current.intent_id
}

fn is_accredited_entity(entity_commitment: &[u8; 32], allowlist: &[[u8; 32]]) -> bool {
    if *entity_commitment == [0u8; 32] || allowlist.is_empty() {
        return false;
    }
    let mut matched = false;
    for allowed in allowlist {
        if *allowed != [0u8; 32] {
            matched |= ct_eq_32(entity_commitment, allowed);
        }
    }
    matched
}

fn is_accredited_broker(
    broker_pk_digest: &[u8; 32],
    entity_commitment: &[u8; 32],
    allowlist: &[AccreditedBrokerEntry],
) -> bool {
    if *broker_pk_digest == [0u8; 32] || *entity_commitment == [0u8; 32] || allowlist.is_empty() {
        return false;
    }
    let mut matched = false;
    for entry in allowlist {
        if entry.broker_pk_digest != [0u8; 32] && entry.broker_entity_commitment != [0u8; 32] {
            matched |= ct_eq_32(broker_pk_digest, &entry.broker_pk_digest)
                && ct_eq_32(entity_commitment, &entry.broker_entity_commitment);
        }
    }
    matched
}

/// Validates a single `BrokeredDealIntent` against the auctioneer's authoritative resource floor,
/// accredited UBO-grounded broker entity list, unconditional non-custodial DvP rails, and required flags.
pub fn evaluate_brokered_intent(
    intent: &BrokeredDealIntent,
    expected_lot_commitment: &[u8; 32],
    expected_base_resource_floor_units: LeU128,
    accredited_broker_entities: &[[u8; 32]],
    auction_max_commission_bps: u32,
    now_epoch: u64,
) -> Result<EvaluatedBid, BrokerError> {
    if intent.reserved_pad != [0u8; 5] {
        return Err(BrokerError::NonZeroPadding);
    }
    if (intent.flags & !INTENT_ALLOWED_FLAGS_MASK) != 0 {
        return Err(BrokerError::InvalidFlags);
    }
    if (intent.flags & INTENT_REQUIRED_FLAGS_MASK) != INTENT_REQUIRED_FLAGS_MASK {
        return Err(BrokerError::MissingRequiredFlags);
    }
    if intent.intent_id == [0u8; 32] {
        return Err(BrokerError::EmptyIntentId);
    }
    if intent.broker_entity_commitment == [0u8; 32] {
        return Err(BrokerError::EmptyBrokerEntityCommitment);
    }
    if !is_accredited_entity(&intent.broker_entity_commitment, accredited_broker_entities) {
        return Err(BrokerError::UnaccreditedBroker);
    }
    if !ct_eq_32(&intent.lot_commitment, expected_lot_commitment) {
        return Err(BrokerError::LotCommitmentMismatch);
    }
    if now_epoch > intent.expiry_epoch {
        return Err(BrokerError::IntentExpired { expiry_epoch: intent.expiry_epoch, now_epoch });
    }
    let agency_role = BrokerAgencyRole::from_u8(intent.agency_role)
        .ok_or(BrokerError::InvalidAgencyRole(intent.agency_role))?;
    let rail = SettlementRailMode::from_u8(intent.rail_mode)
        .ok_or(BrokerError::InvalidRailMode(intent.rail_mode))?;
    if !matches!(
        rail,
        SettlementRailMode::AtomicDvpDepositTokenOrCbdc | SettlementRailMode::NonCustodialBrokeredDvp
    ) {
        return Err(BrokerError::CustodialRailForbidden(intent.rail_mode));
    }
    if auction_max_commission_bps > BASIS_POINTS_ONE_HUNDRED_PCT
        || intent.max_commission_bps > BASIS_POINTS_ONE_HUNDRED_PCT
    {
        return Err(BrokerError::InvalidBasisPoints);
    }
    let effective_cap = intent.max_commission_bps.min(auction_max_commission_bps);
    if intent.broker_commission_bps > effective_cap {
        return Err(BrokerError::CommissionCapExceeded { bps: intent.broker_commission_bps, max_bps: effective_cap });
    }
    if expected_base_resource_floor_units.to_u128() == 0 {
        return Err(BrokerError::ZeroResourceFloor);
    }
    // Never trust a broker's self-reported floor below the auctioneer-authoritative floor.
    if !intent.base_resource_floor_units.ge(expected_base_resource_floor_units) {
        return Err(BrokerError::BelowResourceFloor {
            agreed: intent.base_resource_floor_units,
            floor: expected_base_resource_floor_units,
        });
    }
    if !intent.agreed_settlement_units.ge(expected_base_resource_floor_units) {
        return Err(BrokerError::BelowResourceFloor {
            agreed: intent.agreed_settlement_units,
            floor: expected_base_resource_floor_units,
        });
    }
    let broker_fee_units = intent
        .agreed_settlement_units
        .mul_bps_round_half_up(intent.broker_commission_bps)
        .ok_or(BrokerError::ArithmeticOverflow)?;
    let net_proceeds_units = intent
        .agreed_settlement_units
        .checked_sub(broker_fee_units)
        .ok_or(BrokerError::ArithmeticOverflow)?;

    Ok(EvaluatedBid {
        intent_id: intent.intent_id,
        broker_entity_commitment: intent.broker_entity_commitment,
        agency_role,
        agreed_gross_units: intent.agreed_settlement_units,
        broker_fee_units,
        net_proceeds_units,
        broker_commission_bps: intent.broker_commission_bps,
        nonce: intent.nonce,
    })
}

/// Evaluates revealed `BrokeredDealIntent` entries (bounded at `MAX_SEEN_TRACK`).
#[allow(clippy::too_many_arguments)]
pub fn evaluate_rfq_auction(
    intents: &[BrokeredDealIntent],
    expected_lot_commitment: &[u8; 32],
    expected_base_resource_floor_units: LeU128,
    accredited_broker_entities: &[[u8; 32]],
    auction_max_commission_bps: u32,
    now_epoch: u64,
    out_statuses: &mut [BidEvaluation],
) -> Result<Option<AuctionWinner>, BrokerError> {
    if intents.len() > MAX_SEEN_TRACK {
        return Err(BrokerError::AuctionCapacityExceeded);
    }
    if out_statuses.len() < intents.len() {
        return Err(BrokerError::OutputBufferTooSmall);
    }
    let mut winner: Option<AuctionWinner> = None;
    for (idx, intent) in intents.iter().enumerate() {
        let mut is_dup = false;
        if intent.intent_id != [0u8; 32] {
            for prev in &intents[..idx] {
                is_dup |= ct_eq_32(&prev.intent_id, &intent.intent_id);
            }
        }
        if is_dup {
            out_statuses[idx] = BidEvaluation::Rejected(BrokerError::DuplicateIntentId);
            continue;
        }
        match evaluate_brokered_intent(
            intent,
            expected_lot_commitment,
            expected_base_resource_floor_units,
            accredited_broker_entities,
            auction_max_commission_bps,
            now_epoch,
        ) {
            Ok(bid) => {
                out_statuses[idx] = BidEvaluation::Valid(bid);
                if winner.as_ref().is_none_or(|w| is_better_bid(&bid, &w.bid)) {
                    winner = Some(AuctionWinner { slot_index: idx, bid });
                }
            }
            Err(err) => out_statuses[idx] = BidEvaluation::Rejected(err),
        }
    }
    Ok(winner)
}

/// Runs a bounded zero-heap commit-reveal RFQ auction (`<= MAX_SEEN_TRACK`, zero quadratic fallback)
/// enforcing authoritative floor, accredited UBO-grounded broker allowlist, AEAD + `ML-DSA-65`, and uniqueness.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_sealed_rfq_auction(
    submissions: &[RfqQuoteSubmission<'_>],
    auctioneer_dk: &DecapsulationKey768,
    expected_lot_commitment: &[u8; 32],
    expected_base_resource_floor_units: LeU128,
    accredited_brokers: &[AccreditedBrokerEntry],
    auction_max_commission_bps: u32,
    now_epoch: u64,
    out_statuses: &mut [BidEvaluation],
) -> Result<Option<AuctionWinner>, BrokerError> {
    if submissions.len() > MAX_SEEN_TRACK {
        return Err(BrokerError::AuctionCapacityExceeded);
    }
    if out_statuses.len() < submissions.len() {
        return Err(BrokerError::OutputBufferTooSmall);
    }
    let mut seen_brokers = [[0u8; 32]; MAX_SEEN_TRACK];
    let mut seen_intents = [[0u8; 32]; MAX_SEEN_TRACK];
    let mut seen_count = 0usize;
    let mut winner: Option<AuctionWinner> = None;

    for (idx, sub) in submissions.iter().enumerate() {
        if !verify_quote_commitment(sub.quote, &sub.commit_salt, &sub.commitment) {
            out_statuses[idx] = BidEvaluation::Rejected(BrokerError::CommitmentMismatch);
            continue;
        }
        let intent = match unseal_broker_quote(sub.quote, auctioneer_dk, sub.broker_vk, now_epoch) {
            Ok(i) => i,
            Err(err) => {
                out_statuses[idx] = BidEvaluation::Rejected(err);
                continue;
            }
        };
        if !is_accredited_broker(&sub.quote.broker_pk_digest, &intent.broker_entity_commitment, accredited_brokers) {
            out_statuses[idx] = BidEvaluation::Rejected(BrokerError::UnaccreditedBroker);
            continue;
        }
        let mut dup_broker = false;
        let mut dup_intent = false;
        for s in 0..seen_count {
            dup_broker |= ct_eq_32(&seen_brokers[s], &sub.quote.broker_pk_digest);
            dup_intent |= ct_eq_32(&seen_intents[s], &intent.intent_id);
        }
        if dup_broker {
            out_statuses[idx] = BidEvaluation::Rejected(BrokerError::DuplicateBroker);
            continue;
        }
        if dup_intent {
            out_statuses[idx] = BidEvaluation::Rejected(BrokerError::DuplicateIntentId);
            continue;
        }
        seen_brokers[seen_count] = sub.quote.broker_pk_digest;
        seen_intents[seen_count] = intent.intent_id;
        seen_count += 1;

        let single_entity = [intent.broker_entity_commitment];
        match evaluate_brokered_intent(
            &intent,
            expected_lot_commitment,
            expected_base_resource_floor_units,
            &single_entity,
            auction_max_commission_bps,
            now_epoch,
        ) {
            Ok(bid) => {
                out_statuses[idx] = BidEvaluation::Valid(bid);
                if winner.as_ref().is_none_or(|w| is_better_bid(&bid, &w.bid)) {
                    winner = Some(AuctionWinner { slot_index: idx, bid });
                }
            }
            Err(err) => out_statuses[idx] = BidEvaluation::Rejected(err),
        }
    }
    Ok(winner)
}
