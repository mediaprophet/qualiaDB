// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` non-custodial brokered deal intents, `ML-KEM-768` + `BLAKE3` + `ML-DSA-65`
//! sealed RFQ quotes, and commit-reveal auction clearing.

#![no_std]
#![deny(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod auction;
pub mod quote;

use core::mem::{align_of, offset_of, size_of};
pub use auction::{
    evaluate_brokered_intent, evaluate_rfq_auction, evaluate_sealed_rfq_auction, AuctionWinner,
    BidEvaluation, EvaluatedBid, RfqQuoteSubmission, MAX_RFQ_BIDS,
};
pub use qualia_vault::{
    ct_eq_32, encode_mldsa65_vk, LeU128, SettlementRailMode, BASIS_POINTS_ONE_HUNDRED_PCT,
    ML_DSA_65_SIG_LEN, ML_KEM_768_CT_LEN,
};
pub use quote::{
    compute_quote_commitment, hash_broker_vk, seal_broker_quote, unseal_broker_quote,
    verify_quote_commitment, SealedBrokerQuote, BROKER_QUOTE_MLDSA_CTX,
    QUOTE_ALLOWED_FLAGS_MASK, QUOTE_FLAG_SEALED_RFQ,
};

/// Volume V §2.2: Fiduciary broker acting exclusively for the buyer.
pub const BROKER_AGENCY_BUYER_FIDUCIARY: u8 = 0x01;
/// Volume V §2.2: Fiduciary broker acting exclusively for the seller.
pub const BROKER_AGENCY_SELLER_FIDUCIARY: u8 = 0x02;
/// Volume V §2.2: Disclosed non-custodial matchmaker with open fee table.
pub const BROKER_AGENCY_DISCLOSED_MATCHMAKER: u8 = 0x03;
/// Prohibited undisclosed dual-agency role (rejected fail-closed).
pub const BROKER_AGENCY_UNDISCLOSED_DUAL: u8 = 0x04;

/// Volume V §3.1: Maximum brokerage commission cap for standard ESG energy lots (2.50%).
pub const STANDARD_ESG_BROKER_MAX_BPS: u32 = 250;
/// Volume V §3.1: Default maximum brokerage commission cap for civic clearing (5.00%).
pub const DEFAULT_CIVIC_BROKER_MAX_BPS: u32 = 500;

/// Serialized byte length of `BrokeredDealIntent`.
pub const BROKERED_DEAL_INTENT_LEN: usize = 128;

/// `BrokeredDealIntent` flag limiting settlement to atomic/non-custodial DvP rails.
pub const INTENT_FLAG_NON_CUSTODIAL_ONLY: u8 = 1 << 0;
/// `BrokeredDealIntent` flag attesting a disclosed broker fee schedule.
pub const INTENT_FLAG_DISCLOSED_FEE_TABLE: u8 = 1 << 1;
/// Bitmask of all defined `BrokeredDealIntent` flags.
pub const INTENT_ALLOWED_FLAGS_MASK: u8 =
    INTENT_FLAG_NON_CUSTODIAL_ONLY | INTENT_FLAG_DISCLOSED_FEE_TABLE;

/// Permitted non-custodial brokerage agency roles (`Volume V §2.2`).
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum BrokerAgencyRole {
    BuyerFiduciary = BROKER_AGENCY_BUYER_FIDUCIARY,
    SellerFiduciary = BROKER_AGENCY_SELLER_FIDUCIARY,
    DisclosedMatchmaker = BROKER_AGENCY_DISCLOSED_MATCHMAKER,
}

impl BrokerAgencyRole {
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[inline]
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            BROKER_AGENCY_BUYER_FIDUCIARY => Some(Self::BuyerFiduciary),
            BROKER_AGENCY_SELLER_FIDUCIARY => Some(Self::SellerFiduciary),
            BROKER_AGENCY_DISCLOSED_MATCHMAKER => Some(Self::DisclosedMatchmaker),
            _ => None,
        }
    }
}

/// Fail-closed errors returned by quote sealing, revealing, and RFQ auction clearing.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BrokerError {
    NonZeroPadding,
    InvalidFlags,
    EmptyIntentId,
    ZeroResourceFloor,
    LotCommitmentMismatch,
    IntentExpired { expiry_epoch: u64, now_epoch: u64 },
    QuoteFromFutureEpoch { issued_epoch: u64, now_epoch: u64 },
    InvalidAgencyRole(u8),
    InvalidRailMode(u8),
    CustodialRailForbidden(u8),
    InvalidBasisPoints,
    CommissionCapExceeded { bps: u32, max_bps: u32 },
    BelowResourceFloor { agreed: LeU128, floor: LeU128 },
    ArithmeticOverflow,
    BrokerKeyMismatch,
    InvalidKemCiphertext,
    MacVerificationFailed,
    SigningFailed,
    InvalidMlDsaSignature,
    IntentEnvelopeMismatch,
    CommitmentMismatch,
    DuplicateBroker,
    DuplicateIntentId,
    OutputBufferTooSmall,
}

/// 128-byte non-custodial brokerage deal intent (`wasm32` / `x86_64` / `aarch64` uniform ABI).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BrokeredDealIntent {
    pub intent_id: [u8; 32],
    pub lot_commitment: [u8; 32],
    pub base_resource_floor_units: LeU128,
    pub agreed_settlement_units: LeU128,
    pub broker_commission_bps: u32,
    pub max_commission_bps: u32,
    pub agency_role: u8,
    pub rail_mode: u8,
    pub flags: u8,
    pub reserved_pad: [u8; 5],
    pub expiry_epoch: u64,
    pub nonce: u64,
}

const _: () = {
    assert!(size_of::<BrokeredDealIntent>() == BROKERED_DEAL_INTENT_LEN);
    assert!(align_of::<BrokeredDealIntent>() == 8);
    assert!(offset_of!(BrokeredDealIntent, intent_id) == 0);
    assert!(offset_of!(BrokeredDealIntent, lot_commitment) == 32);
    assert!(offset_of!(BrokeredDealIntent, base_resource_floor_units) == 64);
    assert!(offset_of!(BrokeredDealIntent, agreed_settlement_units) == 80);
    assert!(offset_of!(BrokeredDealIntent, broker_commission_bps) == 96);
    assert!(offset_of!(BrokeredDealIntent, max_commission_bps) == 100);
    assert!(offset_of!(BrokeredDealIntent, agency_role) == 104);
    assert!(offset_of!(BrokeredDealIntent, rail_mode) == 105);
    assert!(offset_of!(BrokeredDealIntent, flags) == 106);
    assert!(offset_of!(BrokeredDealIntent, reserved_pad) == 107);
    assert!(offset_of!(BrokeredDealIntent, expiry_epoch) == 112);
    assert!(offset_of!(BrokeredDealIntent, nonce) == 120);
};

impl BrokeredDealIntent {
    /// Serializes all fields into a canonical 128-byte little-endian array without `unsafe`.
    pub fn to_bytes(&self) -> [u8; BROKERED_DEAL_INTENT_LEN] {
        let mut out = [0u8; BROKERED_DEAL_INTENT_LEN];
        out[0..32].copy_from_slice(&self.intent_id);
        out[32..64].copy_from_slice(&self.lot_commitment);
        out[64..80].copy_from_slice(&self.base_resource_floor_units.0);
        out[80..96].copy_from_slice(&self.agreed_settlement_units.0);
        out[96..100].copy_from_slice(&self.broker_commission_bps.to_le_bytes());
        out[100..104].copy_from_slice(&self.max_commission_bps.to_le_bytes());
        out[104] = self.agency_role;
        out[105] = self.rail_mode;
        out[106] = self.flags;
        out[107..112].copy_from_slice(&self.reserved_pad);
        out[112..120].copy_from_slice(&self.expiry_epoch.to_le_bytes());
        out[120..128].copy_from_slice(&self.nonce.to_le_bytes());
        out
    }

    /// Decodes a canonical 128-byte little-endian array into a `BrokeredDealIntent`.
    pub fn from_bytes(bytes: &[u8; BROKERED_DEAL_INTENT_LEN]) -> Self {
        let mut intent_id = [0u8; 32];
        let mut lot_commitment = [0u8; 32];
        let mut base_floor = [0u8; 16];
        let mut agreed = [0u8; 16];
        let mut reserved_pad = [0u8; 5];
        intent_id.copy_from_slice(&bytes[0..32]);
        lot_commitment.copy_from_slice(&bytes[32..64]);
        base_floor.copy_from_slice(&bytes[64..80]);
        agreed.copy_from_slice(&bytes[80..96]);
        reserved_pad.copy_from_slice(&bytes[107..112]);
        Self {
            intent_id,
            lot_commitment,
            base_resource_floor_units: LeU128(base_floor),
            agreed_settlement_units: LeU128(agreed),
            broker_commission_bps: u32::from_le_bytes([bytes[96], bytes[97], bytes[98], bytes[99]]),
            max_commission_bps: u32::from_le_bytes([bytes[100], bytes[101], bytes[102], bytes[103]]),
            agency_role: bytes[104],
            rail_mode: bytes[105],
            flags: bytes[106],
            reserved_pad,
            expiry_epoch: u64::from_le_bytes([
                bytes[112], bytes[113], bytes[114], bytes[115], bytes[116], bytes[117], bytes[118],
                bytes[119],
            ]),
            nonce: u64::from_le_bytes([
                bytes[120], bytes[121], bytes[122], bytes[123], bytes[124], bytes[125], bytes[126],
                bytes[127],
            ]),
        }
    }
}

#[cfg(test)]
mod tests;
