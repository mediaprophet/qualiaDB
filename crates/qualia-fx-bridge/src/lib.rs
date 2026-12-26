// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` tri-tranche transferability gates, `DAF Act 2026` / ASIC `CP 392` warehouse
//! receipts, selective ESG facet unbundling, and Project Acacia ISO 20022 atomic DvP locks.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod dvp;

use core::mem::{align_of, offset_of, size_of};
pub use dvp::{
    verify_brokered_tax_dvp_lock, DualLegBrokerTaxResult, Iso20022DvpLock, DVP_ALLOWED_FLAGS_MASK,
    DVP_FLAG_CAMT054_CONFIRMED, DVP_FLAG_PACS008_ACCEPTED, DVP_REQUIRED_ATOMIC_FLAGS,
};
pub use qualia_thermodynamics::{
    compute_microledger_id, evaluate_venue_valuation, ClearingVenue, EnergySourceClass,
    ThermodynamicsError, TransactionMicroLedger, FACET_ENERGY_GC_CANCELLED, FACET_ENERGY_GC_MASK,
    FACET_ESG_RETIRED, FACET_ESG_STATE_MASK, FACET_TAX_ESCROW_CLEARED,
};
pub use qualia_token_media::SemanticTokenCrestRef;
pub use qualia_vault::{ct_eq_32, LeU128, SettlementRailMode};

/// `DapTcpWarehouseReceipt` flag confirming attested physical/digital custody.
pub const FLAG_CUSTODY_ATTESTED: u8 = 1 << 0;
/// Bitmask of all defined `DapTcpWarehouseReceipt` flags.
pub const RECEIPT_ALLOWED_FLAGS_MASK: u8 = FLAG_CUSTODY_ATTESTED;
/// `SemanticTokenCrestRef.active_branch_q` value representing matted relief (retired impact facet).
pub const CREST_BRANCH_MATTED_RELIEF: u8 = 3;

const RECEIPT_MAC_CTX: &[u8] = b"qualia-fx-bridge/dap-tcp-receipt-mac/v1\0";

/// Tri-Tranche SHACL token transferability classification.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum TokenTranche {
    /// Closed-loop human care and mutual-credit allocations restricted to regional par clearing.
    Tranche1WellfairCare = 1,
    /// One-way forward-funded or retired ESG/energy contribution lots (no secondary flipping).
    Tranche2EsgEnergyLot = 2,
    /// Reserve-backed compute/utility lots eligible for warehouse-receipt FX/DvP liquidity.
    Tranche3ReserveCompute = 3,
}

impl TokenTranche {
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[inline]
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::Tranche1WellfairCare),
            2 => Some(Self::Tranche2EsgEnergyLot),
            3 => Some(Self::Tranche3ReserveCompute),
            _ => None,
        }
    }
}

/// Target clearing venue evaluated by the tri-tranche SHACL transferability gate.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum VenueKind {
    RegionalCoopPar = 1,
    InstitutionalEsgDesk = 2,
    WholesaleBankDvp = 3,
    ExternalCryptoFx = 4,
}

impl VenueKind {
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[inline]
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::RegionalCoopPar),
            2 => Some(Self::InstitutionalEsgDesk),
            3 => Some(Self::WholesaleBankDvp),
            4 => Some(Self::ExternalCryptoFx),
            _ => None,
        }
    }

    #[inline]
    pub const fn to_clearing_venue(self) -> ClearingVenue {
        match self {
            Self::RegionalCoopPar => ClearingVenue::RegionalCoopPar,
            Self::InstitutionalEsgDesk => ClearingVenue::InstitutionalEsgDesk,
            Self::WholesaleBankDvp => ClearingVenue::WholesaleBankDvp,
            Self::ExternalCryptoFx => ClearingVenue::ExternalCryptoFxSwap,
        }
    }
}

/// Fail-closed errors returned by transfer gates, receipt verification, unbundling, and DvP locks.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FxBridgeError {
    NonZeroPadding,
    EmptyRequiredField,
    ZeroLotUnits,
    InvalidTranche(u8),
    TrancheMismatch { expected: u8, got: u8 },
    InvalidReceiptFlags,
    CustodyNotAttested,
    InvalidEpochWindow,
    ReceiptFromFutureEpoch { issued_epoch: u64, now_epoch: u64 },
    ReceiptExpired { expiry_epoch: u64, now_epoch: u64 },
    InvalidReceiptMac,
    MissingWarehouseReceipt,
    MissingCustodianMacKey,
    Tranche1RestrictedToRegionalCoop,
    Tranche2SecondaryFlipForbidden,
    Tranche2ExternalCryptoFxForbidden,
    EsgFacetAlreadyRetired,
    InvalidSettlementRailForDvp(u8),
    InvalidDvpFlags,
    IncompleteDvpConfirmation,
    EmptyDvpMessageDigest,
    DuplicateDvpMessageDigest,
    ArithmeticOverflow,
    DvpCashOutlayMismatch { expected: LeU128, got: LeU128 },
    DvpTaxResultMismatch,
    Thermodynamics(ThermodynamicsError),
}

impl From<ThermodynamicsError> for FxBridgeError {
    #[inline]
    fn from(err: ThermodynamicsError) -> Self {
        Self::Thermodynamics(err)
    }
}

/// 152-byte `DAF Act 2026` (`s912BE`/`s912BF`) & ASIC `CP 392` warehouse custody receipt.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DapTcpWarehouseReceipt {
    pub receipt_id: [u8; 32],
    pub custodian_afsl_hash: [u8; 32],
    pub underlying_asset_root: [u8; 32],
    pub lot_units: LeU128,
    pub issued_epoch: u64,
    pub expiry_epoch: u64,
    pub tranche: u8,
    pub receipt_flags: u8,
    pub reserved_pad: [u8; 6],
    pub attestation_mac: [u8; 16],
}

const _: () = {
    assert!(size_of::<DapTcpWarehouseReceipt>() == 152);
    assert!(align_of::<DapTcpWarehouseReceipt>() == 8);
    assert!(offset_of!(DapTcpWarehouseReceipt, receipt_id) == 0);
    assert!(offset_of!(DapTcpWarehouseReceipt, custodian_afsl_hash) == 32);
    assert!(offset_of!(DapTcpWarehouseReceipt, underlying_asset_root) == 64);
    assert!(offset_of!(DapTcpWarehouseReceipt, lot_units) == 96);
    assert!(offset_of!(DapTcpWarehouseReceipt, issued_epoch) == 112);
    assert!(offset_of!(DapTcpWarehouseReceipt, expiry_epoch) == 120);
    assert!(offset_of!(DapTcpWarehouseReceipt, tranche) == 128);
    assert!(offset_of!(DapTcpWarehouseReceipt, receipt_flags) == 129);
    assert!(offset_of!(DapTcpWarehouseReceipt, reserved_pad) == 130);
    assert!(offset_of!(DapTcpWarehouseReceipt, attestation_mac) == 136);
};

/// Input bundle for evaluating the tri-tranche SHACL transferability gate.
#[derive(Copy, Clone, Debug)]
pub struct TransferGateRequest<'a> {
    pub tranche: TokenTranche,
    pub venue: VenueKind,
    pub ledger: &'a TransactionMicroLedger,
    pub is_secondary_transfer: bool,
    pub now_epoch: u64,
    pub warehouse_receipt: Option<&'a DapTcpWarehouseReceipt>,
    pub custodian_mac_key: Option<&'a [u8; 32]>,
}

/// Verified outcome of a tri-tranche transferability evaluation.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TransferGateDecision {
    pub tranche: TokenTranche,
    pub venue: VenueKind,
    pub venue_valuation_units: LeU128,
    pub receipt_verified: bool,
}

/// Lineage record returned after retiring/unbundling an ESG facet from a transferable lot.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct UnbundleRecord {
    pub previous_microledger_id: [u8; 32],
    pub updated_microledger_id: [u8; 32],
    pub previous_facet_mask: u8,
    pub updated_facet_mask: u8,
    pub previous_branch_q: u8,
    pub updated_branch_q: u8,
}

#[inline]
fn ct_eq_16(a: &[u8; 16], b: &[u8; 16]) -> bool {
    let mut diff: u8 = 0;
    let mut i = 0;
    while i < 16 {
        diff |= core::hint::black_box(a[i] ^ b[i]);
        i += 1;
    }
    core::hint::black_box(diff) == 0
}

/// Computes the domain-separated 16-byte keyed `BLAKE3` attestation MAC for a warehouse receipt.
pub fn compute_receipt_mac(receipt: &DapTcpWarehouseReceipt, custodian_mac_key: &[u8; 32]) -> [u8; 16] {
    let mut h = blake3::Hasher::new_keyed(custodian_mac_key);
    h.update(RECEIPT_MAC_CTX);
    h.update(&receipt.receipt_id);
    h.update(&receipt.custodian_afsl_hash);
    h.update(&receipt.underlying_asset_root);
    h.update(&receipt.lot_units.0);
    h.update(&receipt.issued_epoch.to_le_bytes());
    h.update(&receipt.expiry_epoch.to_le_bytes());
    h.update(&[receipt.tranche, receipt.receipt_flags]);
    h.update(&receipt.reserved_pad);
    let digest = h.finalize();
    let mut tag = [0u8; 16];
    tag.copy_from_slice(&digest.as_bytes()[..16]);
    tag
}

/// Zeroizes padding and seals `receipt.attestation_mac` using the custodian's 32-byte MAC key.
pub fn seal_warehouse_receipt(receipt: &mut DapTcpWarehouseReceipt, custodian_mac_key: &[u8; 32]) {
    receipt.reserved_pad = [0u8; 6];
    receipt.attestation_mac = compute_receipt_mac(receipt, custodian_mac_key);
}

/// Verifies `DapTcpWarehouseReceipt` layout, custody flag, validity window, and constant-time MAC.
pub fn verify_warehouse_receipt(
    receipt: &DapTcpWarehouseReceipt,
    expected_tranche: TokenTranche,
    now_epoch: u64,
    custodian_mac_key: &[u8; 32],
) -> Result<(), FxBridgeError> {
    if receipt.reserved_pad != [0u8; 6] {
        return Err(FxBridgeError::NonZeroPadding);
    }
    if TokenTranche::from_u8(receipt.tranche).is_none() {
        return Err(FxBridgeError::InvalidTranche(receipt.tranche));
    }
    if receipt.tranche != expected_tranche.as_u8() {
        return Err(FxBridgeError::TrancheMismatch {
            expected: expected_tranche.as_u8(),
            got: receipt.tranche,
        });
    }
    if (receipt.receipt_flags & !RECEIPT_ALLOWED_FLAGS_MASK) != 0 {
        return Err(FxBridgeError::InvalidReceiptFlags);
    }
    if (receipt.receipt_flags & FLAG_CUSTODY_ATTESTED) == 0 {
        return Err(FxBridgeError::CustodyNotAttested);
    }
    if receipt.receipt_id == [0u8; 32]
        || receipt.custodian_afsl_hash == [0u8; 32]
        || receipt.underlying_asset_root == [0u8; 32]
    {
        return Err(FxBridgeError::EmptyRequiredField);
    }
    if receipt.lot_units.to_u128() == 0 {
        return Err(FxBridgeError::ZeroLotUnits);
    }
    if receipt.issued_epoch > receipt.expiry_epoch {
        return Err(FxBridgeError::InvalidEpochWindow);
    }
    if now_epoch < receipt.issued_epoch {
        return Err(FxBridgeError::ReceiptFromFutureEpoch {
            issued_epoch: receipt.issued_epoch,
            now_epoch,
        });
    }
    if now_epoch > receipt.expiry_epoch {
        return Err(FxBridgeError::ReceiptExpired {
            expiry_epoch: receipt.expiry_epoch,
            now_epoch,
        });
    }
    let expected_mac = compute_receipt_mac(receipt, custodian_mac_key);
    if !ct_eq_16(&receipt.attestation_mac, &expected_mac) {
        return Err(FxBridgeError::InvalidReceiptMac);
    }
    Ok(())
}

/// Evaluates the tri-tranche SHACL transferability gate across clearing venues.
pub fn evaluate_tranche_transfer(
    req: &TransferGateRequest<'_>,
) -> Result<TransferGateDecision, FxBridgeError> {
    match req.tranche {
        TokenTranche::Tranche1WellfairCare => {
            if req.venue != VenueKind::RegionalCoopPar {
                return Err(FxBridgeError::Tranche1RestrictedToRegionalCoop);
            }
        }
        TokenTranche::Tranche2EsgEnergyLot => {
            if req.venue == VenueKind::ExternalCryptoFx {
                return Err(FxBridgeError::Tranche2ExternalCryptoFxForbidden);
            }
            if req.is_secondary_transfer {
                return Err(FxBridgeError::Tranche2SecondaryFlipForbidden);
            }
        }
        TokenTranche::Tranche3ReserveCompute => {}
    }

    let venue_valuation = evaluate_venue_valuation(req.ledger, req.venue.to_clearing_venue())?;

    let receipt_required = req.tranche == TokenTranche::Tranche3ReserveCompute
        && matches!(req.venue, VenueKind::WholesaleBankDvp | VenueKind::ExternalCryptoFx);
    let maybe_receipt = if receipt_required {
        Some(req.warehouse_receipt.ok_or(FxBridgeError::MissingWarehouseReceipt)?)
    } else {
        req.warehouse_receipt
    };
    let receipt_verified = if let Some(receipt) = maybe_receipt {
        let mac_key = req.custodian_mac_key.ok_or(FxBridgeError::MissingCustodianMacKey)?;
        verify_warehouse_receipt(receipt, req.tranche, req.now_epoch, mac_key)?;
        true
    } else {
        false
    };

    Ok(TransferGateDecision {
        tranche: req.tranche,
        venue: req.venue,
        venue_valuation_units: LeU128::from_u128(venue_valuation),
        receipt_verified,
    })
}

/// Computes the unbundled `facet_status_mask`: clears `FACET_ESG_FORWARD_COMMITTED`, marks the ESG
/// facet permanently retired (`FACET_ESG_RETIRED`), cancels EnergyTag GC (`FACET_ENERGY_GC_CANCELLED`),
/// and preserves `FACET_TAX_ESCROW_CLEARED` and unrelated bits.
#[inline]
pub const fn unbundled_facet_status_mask(mask: u8) -> u8 {
    (mask & !FACET_ESG_STATE_MASK & !FACET_ENERGY_GC_MASK)
        | FACET_ESG_RETIRED
        | FACET_ENERGY_GC_CANCELLED
}

/// Selectively unbundles and retires an ESG impact facet while setting the crest branch to matted
/// relief (`active_branch_q = 3`) and chaining `parent_accumulator_root` for tamper-evident lineage.
pub fn unbundle_retired_esg_facet(
    ledger: &mut TransactionMicroLedger,
    crest_ref: &mut SemanticTokenCrestRef,
) -> Result<UnbundleRecord, FxBridgeError> {
    if EnergySourceClass::from_u8(ledger.energy_source_class).is_none() {
        return Err(FxBridgeError::Thermodynamics(
            ThermodynamicsError::InvalidEnergySourceClass,
        ));
    }
    if crest_ref.reserved_pad != 0 {
        return Err(FxBridgeError::NonZeroPadding);
    }
    if (ledger.facet_status_mask & FACET_ESG_STATE_MASK) == FACET_ESG_RETIRED {
        return Err(FxBridgeError::EsgFacetAlreadyRetired);
    }

    let previous_microledger_id = ledger.microledger_id;
    let previous_facet_mask = ledger.facet_status_mask;
    let previous_branch_q = crest_ref.active_branch_q;

    let updated_facet_mask = unbundled_facet_status_mask(previous_facet_mask);
    ledger.parent_accumulator_root = previous_microledger_id;
    ledger.facet_status_mask = updated_facet_mask;
    let updated_microledger_id = compute_microledger_id(ledger);
    ledger.microledger_id = updated_microledger_id;

    crest_ref.active_branch_q = CREST_BRANCH_MATTED_RELIEF;

    Ok(UnbundleRecord {
        previous_microledger_id,
        updated_microledger_id,
        previous_facet_mask,
        updated_facet_mask,
        previous_branch_q,
        updated_branch_q: CREST_BRANCH_MATTED_RELIEF,
    })
}

#[cfg(test)]
mod tests;
