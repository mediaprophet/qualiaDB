// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Project Acacia ISO 20022 (`pacs.008` / `camt.054`) atomic DvP lock verification.

use core::mem::{align_of, offset_of, size_of};
pub use qualia_tax::DualLegBrokerTaxResult;
use qualia_vault::{ct_eq_32, LeU128, SettlementRailMode};

use crate::FxBridgeError;

/// `Iso20022DvpLock` flag marking an accepted `pacs.008` payment initiation instruction.
pub const DVP_FLAG_PACS008_ACCEPTED: u8 = 1 << 0;
/// `Iso20022DvpLock` flag marking a confirmed `camt.054` debit/credit bank notification.
pub const DVP_FLAG_CAMT054_CONFIRMED: u8 = 1 << 1;
/// Required combined flags for an atomic DvP lock.
pub const DVP_REQUIRED_ATOMIC_FLAGS: u8 = DVP_FLAG_PACS008_ACCEPTED | DVP_FLAG_CAMT054_CONFIRMED;
/// Bitmask of all defined `Iso20022DvpLock` flags.
pub const DVP_ALLOWED_FLAGS_MASK: u8 = DVP_REQUIRED_ATOMIC_FLAGS;

/// 144-byte Project Acacia ISO 20022 (`pacs.008` / `camt.054`) atomic DvP lock record.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Iso20022DvpLock {
    pub pacs008_msg_digest: [u8; 32],
    pub camt054_msg_digest: [u8; 32],
    pub settlement_rail_mode: u8,
    pub lock_flags: u8,
    pub reserved_pad: [u8; 6],
    pub gross_ex_gst: LeU128,
    pub principal_gst_escrow: LeU128,
    pub broker_gst_escrow: LeU128,
    pub buyer_cash_outlay: LeU128,
    pub settled_epoch: u64,
}

const _: () = {
    assert!(size_of::<Iso20022DvpLock>() == 144);
    assert!(align_of::<Iso20022DvpLock>() == 8);
    assert!(offset_of!(Iso20022DvpLock, pacs008_msg_digest) == 0);
    assert!(offset_of!(Iso20022DvpLock, camt054_msg_digest) == 32);
    assert!(offset_of!(Iso20022DvpLock, settlement_rail_mode) == 64);
    assert!(offset_of!(Iso20022DvpLock, lock_flags) == 65);
    assert!(offset_of!(Iso20022DvpLock, reserved_pad) == 66);
    assert!(offset_of!(Iso20022DvpLock, gross_ex_gst) == 72);
    assert!(offset_of!(Iso20022DvpLock, principal_gst_escrow) == 88);
    assert!(offset_of!(Iso20022DvpLock, broker_gst_escrow) == 104);
    assert!(offset_of!(Iso20022DvpLock, buyer_cash_outlay) == 120);
    assert!(offset_of!(Iso20022DvpLock, settled_epoch) == 136);
};

/// Verifies a Project Acacia ISO 20022 (`pacs.008` / `camt.054`) atomic DvP lock against a
/// dual-leg brokered tax settlement plan.
pub fn verify_brokered_tax_dvp_lock(
    lock: &Iso20022DvpLock,
    tax: &DualLegBrokerTaxResult,
) -> Result<(), FxBridgeError> {
    if lock.reserved_pad != [0u8; 6] {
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
    if lock.pacs008_msg_digest == [0u8; 32] || lock.camt054_msg_digest == [0u8; 32] {
        return Err(FxBridgeError::EmptyDvpMessageDigest);
    }
    if ct_eq_32(&lock.pacs008_msg_digest, &lock.camt054_msg_digest) {
        return Err(FxBridgeError::DuplicateDvpMessageDigest);
    }
    if lock.settled_epoch == 0 {
        return Err(FxBridgeError::EmptyRequiredField);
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

    let expected_branch4 = tax
        .principal_rwt_escrow
        .checked_add(total_gst)
        .ok_or(FxBridgeError::ArithmeticOverflow)?;
    let uses = tax
        .broker_fee
        .checked_add(tax.total_branch4_escrow)
        .and_then(|v| v.checked_add(tax.primary_author_payout))
        .and_then(|v| v.checked_add(tax.core_q42_payout))
        .and_then(|v| v.checked_add(tax.coop_reserve_payout))
        .ok_or(FxBridgeError::ArithmeticOverflow)?;

    if tax.reconciliation_variance != LeU128::ZERO
        || lock.gross_ex_gst != tax.agreed_gross_ex_gst
        || lock.principal_gst_escrow != tax.principal_gst_escrow
        || lock.broker_gst_escrow != tax.broker_gst_escrow
        || lock.buyer_cash_outlay != tax.total_buyer_cash_outlay
        || expected_branch4 != tax.total_branch4_escrow
        || uses != lock.buyer_cash_outlay
    {
        return Err(FxBridgeError::DvpTaxResultMismatch);
    }
    Ok(())
}
