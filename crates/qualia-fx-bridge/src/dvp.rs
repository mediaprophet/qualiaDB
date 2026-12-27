// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Project Acacia ISO 20022 (`pacs.008` / `camt.054`) atomic DvP lock verification with pinned
//! `ML-DSA-65` signatures bound to `(microledger_id, lot_units, deal_intent_id)` and all tax/broker legs.

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{ExpandedSigningKey, MlDsa65};
pub use qualia_tax::DualLegBrokerTaxResult;
use qualia_vault::{
    ct_eq_16, ct_eq_32, encode_mldsa65_vk, LeU128, SettlementRailMode, ML_DSA_65_PK_LEN,
    ML_DSA_65_SIG_LEN,
};

use crate::{verify_pinned_mldsa65, FxBridgeError};

pub const DVP_FLAG_PACS008_ACCEPTED: u8 = 1 << 0;
pub const DVP_FLAG_CAMT054_CONFIRMED: u8 = 1 << 1;
pub const DVP_REQUIRED_ATOMIC_FLAGS: u8 = DVP_FLAG_PACS008_ACCEPTED | DVP_FLAG_CAMT054_CONFIRMED;
pub const DVP_ALLOWED_FLAGS_MASK: u8 = DVP_REQUIRED_ATOMIC_FLAGS;
pub const CTX_ISO20022_DVP_LOCK: &[u8] = b"qualia-fx-bridge/iso20022-dvp-lock/v2";

/// 5,568-byte `ML-DSA-65`-signed Project Acacia ISO 20022 (`pacs.008` / `camt.054`) atomic DvP lock.
#[repr(C, align(8))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Iso20022DvpLock {
    pub pacs008_msg_digest: [u8; 32],
    pub camt054_msg_digest: [u8; 32],
    pub microledger_id: [u8; 32],
    pub deal_intent_id: [u8; 32],
    pub settler_pk_digest: [u8; 32],
    pub settlement_rail_mode: u8,
    pub lock_flags: u8,
    pub reserved_pad: [u8; 6],
    pub lot_units: LeU128,
    pub gross_ex_gst: LeU128,
    pub principal_rwt_escrow: LeU128,
    pub broker_fee: LeU128,
    pub principal_gst_escrow: LeU128,
    pub broker_gst_escrow: LeU128,
    pub net_distributable_post_rwt: LeU128,
    pub buyer_cash_outlay: LeU128,
    pub settled_epoch: u64,
    pub settler_public_key: [u8; ML_DSA_65_PK_LEN],
    pub signature: [u8; ML_DSA_65_SIG_LEN],
    pub trailing_pad: [u8; 3],
}

const _: () = {
    assert!(size_of::<Iso20022DvpLock>() == 5_568 && align_of::<Iso20022DvpLock>() == 8);
    assert!(offset_of!(Iso20022DvpLock, pacs008_msg_digest) == 0);
    assert!(offset_of!(Iso20022DvpLock, camt054_msg_digest) == 32);
    assert!(offset_of!(Iso20022DvpLock, microledger_id) == 64);
    assert!(offset_of!(Iso20022DvpLock, deal_intent_id) == 96);
    assert!(offset_of!(Iso20022DvpLock, settler_pk_digest) == 128);
    assert!(offset_of!(Iso20022DvpLock, settlement_rail_mode) == 160);
    assert!(offset_of!(Iso20022DvpLock, lock_flags) == 161);
    assert!(offset_of!(Iso20022DvpLock, reserved_pad) == 162);
    assert!(offset_of!(Iso20022DvpLock, lot_units) == 168);
    assert!(offset_of!(Iso20022DvpLock, gross_ex_gst) == 184);
    assert!(offset_of!(Iso20022DvpLock, principal_rwt_escrow) == 200);
    assert!(offset_of!(Iso20022DvpLock, broker_fee) == 216);
    assert!(offset_of!(Iso20022DvpLock, principal_gst_escrow) == 232);
    assert!(offset_of!(Iso20022DvpLock, broker_gst_escrow) == 248);
    assert!(offset_of!(Iso20022DvpLock, net_distributable_post_rwt) == 264);
    assert!(offset_of!(Iso20022DvpLock, buyer_cash_outlay) == 280);
    assert!(offset_of!(Iso20022DvpLock, settled_epoch) == 296);
    assert!(offset_of!(Iso20022DvpLock, settler_public_key) == 304);
    assert!(offset_of!(Iso20022DvpLock, signature) == 2_256);
    assert!(offset_of!(Iso20022DvpLock, trailing_pad) == 5_565);
};

/// Computes the canonical `BLAKE3` digest signed by the DvP settler's `ML-DSA-65` key.
pub fn compute_dvp_lock_signing_digest(lock: &Iso20022DvpLock) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-fx-bridge/dvp-lock-digest/v2\0");
    h.update(&lock.pacs008_msg_digest);
    h.update(&lock.camt054_msg_digest);
    h.update(&lock.microledger_id);
    h.update(&lock.deal_intent_id);
    h.update(&lock.settler_pk_digest);
    h.update(&[lock.settlement_rail_mode, lock.lock_flags]);
    h.update(&lock.reserved_pad);
    h.update(&lock.lot_units.0);
    h.update(&lock.gross_ex_gst.0);
    h.update(&lock.principal_rwt_escrow.0);
    h.update(&lock.broker_fee.0);
    h.update(&lock.principal_gst_escrow.0);
    h.update(&lock.broker_gst_escrow.0);
    h.update(&lock.net_distributable_post_rwt.0);
    h.update(&lock.buyer_cash_outlay.0);
    h.update(&lock.settled_epoch.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Zeroes padding and signs `lock` with the settler's FIPS 204 `ML-DSA-65` key.
pub fn sign_brokered_tax_dvp_lock(
    lock: &mut Iso20022DvpLock,
    settler_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<[u8; 32], FxBridgeError> {
    lock.reserved_pad = [0u8; 6];
    lock.trailing_pad = [0u8; 3];
    let pk = encode_mldsa65_vk(&settler_sk.verifying_key());
    let pk_digest = *blake3::hash(&pk).as_bytes();
    lock.settler_public_key = pk;
    lock.settler_pk_digest = pk_digest;
    let digest = compute_dvp_lock_signing_digest(lock);
    let sig = settler_sk
        .sign_deterministic(&digest, CTX_ISO20022_DVP_LOCK)
        .map_err(|_| FxBridgeError::InvalidMlDsaKeyOrSignature)?;
    lock.signature.copy_from_slice(sig.encode().as_slice());
    Ok(pk_digest)
}

/// Verifies an `ML-DSA-65`-signed Project Acacia ISO 20022 atomic DvP lock against a dual-leg
/// brokered tax settlement result and expected `(microledger_id, lot_units, deal_intent_id)`.
pub fn verify_brokered_tax_dvp_lock(
    lock: &Iso20022DvpLock,
    tax: &DualLegBrokerTaxResult,
    expected_microledger_id: &[u8; 32],
    expected_lot_units: LeU128,
    expected_deal_intent_id: &[u8; 32],
    trusted_settler_pk_digests: &[[u8; 32]],
) -> Result<(), FxBridgeError> {
    if lock.reserved_pad != [0u8; 6] || lock.trailing_pad != [0u8; 3] {
        return Err(FxBridgeError::NonZeroPadding);
    }
    match SettlementRailMode::from_u8(lock.settlement_rail_mode) {
        Some(
            SettlementRailMode::AtomicDvpDepositTokenOrCbdc
            | SettlementRailMode::NonCustodialBrokeredDvp,
        ) => {}
        _ => return Err(FxBridgeError::InvalidSettlementRailForDvp(lock.settlement_rail_mode)),
    }
    if (lock.lock_flags & !DVP_ALLOWED_FLAGS_MASK) != 0 {
        return Err(FxBridgeError::InvalidDvpFlags);
    }
    if (lock.lock_flags & DVP_REQUIRED_ATOMIC_FLAGS) != DVP_REQUIRED_ATOMIC_FLAGS {
        return Err(FxBridgeError::IncompleteDvpConfirmation);
    }
    if lock.pacs008_msg_digest == [0u8; 32]
        || lock.camt054_msg_digest == [0u8; 32]
        || lock.microledger_id == [0u8; 32]
        || lock.deal_intent_id == [0u8; 32]
        || lock.settled_epoch == 0
    {
        return Err(FxBridgeError::EmptyDvpMessageDigest);
    }
    if ct_eq_32(&lock.pacs008_msg_digest, &lock.camt054_msg_digest) {
        return Err(FxBridgeError::DuplicateDvpMessageDigest);
    }
    if lock.lot_units.to_u128() == 0 {
        return Err(FxBridgeError::ZeroLotUnits);
    }
    if !ct_eq_32(&lock.microledger_id, expected_microledger_id) {
        return Err(FxBridgeError::MicroledgerBindingMismatch);
    }
    if !ct_eq_16(&lock.lot_units.0, &expected_lot_units.0) {
        return Err(FxBridgeError::LotUnitsBindingMismatch);
    }
    if !ct_eq_32(&lock.deal_intent_id, expected_deal_intent_id) {
        return Err(FxBridgeError::DealIntentBindingMismatch);
    }

    let total_gst = lock
        .principal_gst_escrow
        .checked_add(lock.broker_gst_escrow)
        .ok_or(FxBridgeError::ArithmeticOverflow)?;
    let expected_outlay = lock
        .gross_ex_gst
        .checked_add(total_gst)
        .ok_or(FxBridgeError::ArithmeticOverflow)?;
    if expected_outlay != lock.buyer_cash_outlay {
        return Err(FxBridgeError::DvpCashOutlayMismatch {
            expected: expected_outlay,
            got: lock.buyer_cash_outlay,
        });
    }
    let expected_branch4 = lock
        .principal_rwt_escrow
        .checked_add(total_gst)
        .ok_or(FxBridgeError::ArithmeticOverflow)?;
    let uses = lock
        .broker_fee
        .checked_add(expected_branch4)
        .and_then(|v| v.checked_add(tax.primary_author_payout))
        .and_then(|v| v.checked_add(tax.core_q42_payout))
        .and_then(|v| v.checked_add(tax.coop_reserve_payout))
        .ok_or(FxBridgeError::ArithmeticOverflow)?;

    if tax.reconciliation_variance != LeU128::ZERO
        || lock.gross_ex_gst != tax.agreed_gross_ex_gst
        || lock.principal_rwt_escrow != tax.principal_rwt_escrow
        || lock.broker_fee != tax.broker_fee
        || lock.principal_gst_escrow != tax.principal_gst_escrow
        || lock.broker_gst_escrow != tax.broker_gst_escrow
        || lock.net_distributable_post_rwt != tax.net_distributable_post_rwt
        || lock.buyer_cash_outlay != tax.total_buyer_cash_outlay
        || expected_branch4 != tax.total_branch4_escrow
        || uses != lock.buyer_cash_outlay
    {
        return Err(FxBridgeError::DvpTaxResultMismatch);
    }

    let digest = compute_dvp_lock_signing_digest(lock);
    verify_pinned_mldsa65(
        &digest,
        CTX_ISO20022_DVP_LOCK,
        &lock.settler_pk_digest,
        &lock.settler_public_key,
        &lock.signature,
        trusted_settler_pk_digests,
        FxBridgeError::UntrustedSettlerKey,
    )
}
