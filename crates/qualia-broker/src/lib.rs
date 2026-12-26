// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` non-custodial brokered deal intents, `ML-KEM-768` + `ChaCha20-Poly1305` + `ML-DSA-65`
//! sealed RFQ quotes, and UBO-accredited commit-reveal auction clearing.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod auction;
pub mod quote;

use core::mem::{align_of, offset_of, size_of};
pub use auction::{
    evaluate_brokered_intent, evaluate_rfq_auction, evaluate_sealed_rfq_auction,
    AccreditedBrokerEntry, AuctionWinner, BidEvaluation, EvaluatedBid, RfqQuoteSubmission,
    MAX_RFQ_BIDS, MAX_SEEN_TRACK,
};
pub use qualia_vault::{
    ct_eq_32, encode_mldsa65_vk, LeU128, SettlementRailMode, BASIS_POINTS_ONE_HUNDRED_PCT,
    ML_DSA_65_SIG_LEN, ML_KEM_768_CT_LEN,
};
pub use quote::{
    compute_quote_commitment, hash_broker_vk, seal_broker_quote, unseal_broker_quote,
    verify_quote_commitment, SealedBrokerQuote, BROKER_QUOTE_MLDSA_CTX, QUOTE_ALLOWED_FLAGS_MASK,
    QUOTE_FLAG_SEALED_RFQ,
};

pub const BROKER_AGENCY_BUYER_FIDUCIARY: u8 = 0x01;
pub const BROKER_AGENCY_SELLER_FIDUCIARY: u8 = 0x02;
pub const BROKER_AGENCY_DISCLOSED_MATCHMAKER: u8 = 0x03;
pub const BROKER_AGENCY_UNDISCLOSED_DUAL: u8 = 0x04;

pub const STANDARD_ESG_BROKER_MAX_BPS: u32 = 250;
pub const DEFAULT_CIVIC_BROKER_MAX_BPS: u32 = 500;
/// Serialized byte length of `BrokeredDealIntent` (includes `broker_entity_commitment`).
pub const BROKERED_DEAL_INTENT_LEN: usize = 160;

pub const INTENT_FLAG_NON_CUSTODIAL_ONLY: u8 = 1 << 0;
pub const INTENT_FLAG_DISCLOSED_FEE_TABLE: u8 = 1 << 1;
pub const INTENT_REQUIRED_FLAGS_MASK: u8 =
    INTENT_FLAG_NON_CUSTODIAL_ONLY | INTENT_FLAG_DISCLOSED_FEE_TABLE;
pub const INTENT_ALLOWED_FLAGS_MASK: u8 = INTENT_REQUIRED_FLAGS_MASK;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum BrokerAgencyRole {
    BuyerFiduciary = BROKER_AGENCY_BUYER_FIDUCIARY,
    SellerFiduciary = BROKER_AGENCY_SELLER_FIDUCIARY,
    DisclosedMatchmaker = BROKER_AGENCY_DISCLOSED_MATCHMAKER,
}

impl BrokerAgencyRole {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            BROKER_AGENCY_BUYER_FIDUCIARY => Some(Self::BuyerFiduciary),
            BROKER_AGENCY_SELLER_FIDUCIARY => Some(Self::SellerFiduciary),
            BROKER_AGENCY_DISCLOSED_MATCHMAKER => Some(Self::DisclosedMatchmaker),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BrokerError {
    NonZeroPadding,
    InvalidFlags,
    MissingRequiredFlags,
    EmptyIntentId,
    EmptyBrokerEntityCommitment,
    UnaccreditedBroker,
    ZeroResourceFloor,
    LotCommitmentMismatch,
    IntentExpired { expiry_epoch: u64, now_epoch: u64 },
    QuoteIssuedAfterExpiry { issued_epoch: u64, expiry_epoch: u64 },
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
    AeadEncryptionFailed,
    AeadDecryptionFailed,
    SigningFailed,
    InvalidMlDsaSignature,
    IntentEnvelopeMismatch,
    CommitmentMismatch,
    DuplicateBroker,
    DuplicateIntentId,
    AuctionCapacityExceeded,
    OutputBufferTooSmall,
}

/// 160-byte non-custodial brokerage deal intent (`wasm32` / `x86_64` / `aarch64` uniform ABI).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BrokeredDealIntent {
    pub intent_id: [u8; 32],
    pub lot_commitment: [u8; 32],
    pub broker_entity_commitment: [u8; 32],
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
    assert!(size_of::<BrokeredDealIntent>() == BROKERED_DEAL_INTENT_LEN && align_of::<BrokeredDealIntent>() == 8);
    assert!(offset_of!(BrokeredDealIntent, intent_id) == 0);
    assert!(offset_of!(BrokeredDealIntent, lot_commitment) == 32);
    assert!(offset_of!(BrokeredDealIntent, broker_entity_commitment) == 64);
    assert!(offset_of!(BrokeredDealIntent, base_resource_floor_units) == 96);
    assert!(offset_of!(BrokeredDealIntent, agreed_settlement_units) == 112);
    assert!(offset_of!(BrokeredDealIntent, broker_commission_bps) == 128);
    assert!(offset_of!(BrokeredDealIntent, max_commission_bps) == 132);
    assert!(offset_of!(BrokeredDealIntent, agency_role) == 136);
    assert!(offset_of!(BrokeredDealIntent, rail_mode) == 137);
    assert!(offset_of!(BrokeredDealIntent, flags) == 138);
    assert!(offset_of!(BrokeredDealIntent, reserved_pad) == 139);
    assert!(offset_of!(BrokeredDealIntent, expiry_epoch) == 144);
    assert!(offset_of!(BrokeredDealIntent, nonce) == 152);
};

impl BrokeredDealIntent {
    /// Serializes all fields into a canonical 160-byte little-endian array without `unsafe`.
    pub fn to_bytes(&self) -> [u8; BROKERED_DEAL_INTENT_LEN] {
        let mut out = [0u8; BROKERED_DEAL_INTENT_LEN];
        out[0..32].copy_from_slice(&self.intent_id);
        out[32..64].copy_from_slice(&self.lot_commitment);
        out[64..96].copy_from_slice(&self.broker_entity_commitment);
        out[96..112].copy_from_slice(&self.base_resource_floor_units.0);
        out[112..128].copy_from_slice(&self.agreed_settlement_units.0);
        out[128..132].copy_from_slice(&self.broker_commission_bps.to_le_bytes());
        out[132..136].copy_from_slice(&self.max_commission_bps.to_le_bytes());
        out[136] = self.agency_role;
        out[137] = self.rail_mode;
        out[138] = self.flags;
        out[139..144].copy_from_slice(&self.reserved_pad);
        out[144..152].copy_from_slice(&self.expiry_epoch.to_le_bytes());
        out[152..160].copy_from_slice(&self.nonce.to_le_bytes());
        out
    }

    /// Decodes a canonical 160-byte little-endian array into a `BrokeredDealIntent`.
    pub fn from_bytes(bytes: &[u8; BROKERED_DEAL_INTENT_LEN]) -> Self {
        let (mut intent_id, mut lot_commitment, mut broker_entity_commitment) = ([0u8; 32], [0u8; 32], [0u8; 32]);
        let (mut base_floor, mut agreed, mut reserved_pad) = ([0u8; 16], [0u8; 16], [0u8; 5]);
        intent_id.copy_from_slice(&bytes[0..32]);
        lot_commitment.copy_from_slice(&bytes[32..64]);
        broker_entity_commitment.copy_from_slice(&bytes[64..96]);
        base_floor.copy_from_slice(&bytes[96..112]);
        agreed.copy_from_slice(&bytes[112..128]);
        reserved_pad.copy_from_slice(&bytes[139..144]);
        Self {
            intent_id,
            lot_commitment,
            broker_entity_commitment,
            base_resource_floor_units: LeU128(base_floor),
            agreed_settlement_units: LeU128(agreed),
            broker_commission_bps: u32::from_le_bytes([bytes[128], bytes[129], bytes[130], bytes[131]]),
            max_commission_bps: u32::from_le_bytes([bytes[132], bytes[133], bytes[134], bytes[135]]),
            agency_role: bytes[136],
            rail_mode: bytes[137],
            flags: bytes[138],
            reserved_pad,
            expiry_epoch: u64::from_le_bytes([bytes[144], bytes[145], bytes[146], bytes[147], bytes[148], bytes[149], bytes[150], bytes[151]]),
            nonce: u64::from_le_bytes([bytes[152], bytes[153], bytes[154], bytes[155], bytes[156], bytes[157], bytes[158], bytes[159]]),
        }
    }
}

#[cfg(test)]
mod tests;
