// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` tri-tranche transferability gates, `ML-DSA-65` signed `DAF Act 2026` / ASIC
//! `CP 392` warehouse receipts, selective ESG facet unbundling, and ISO 20022 atomic DvP locks.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod dvp;

use core::mem::{align_of, offset_of, size_of};
pub use dvp::{
    compute_dvp_lock_signing_digest, sign_brokered_tax_dvp_lock, verify_brokered_tax_dvp_lock,
    DualLegBrokerTaxResult, Iso20022DvpLock, CTX_ISO20022_DVP_LOCK, DVP_ALLOWED_FLAGS_MASK,
    DVP_FLAG_CAMT054_CONFIRMED, DVP_FLAG_PACS008_ACCEPTED, DVP_REQUIRED_ATOMIC_FLAGS,
};
use ml_dsa::{EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature, VerifyingKey as MlDsaVerifyingKey};
pub use qualia_thermodynamics::{
    compute_microledger_id, evaluate_venue_valuation, ClearingVenue, EnergySourceClass,
    ThermodynamicsError, TransactionMicroLedger, FACET_ENERGY_GC_CANCELLED, FACET_ENERGY_GC_MASK,
    FACET_ESG_AVAILABLE, FACET_ESG_FORWARD_COMMITTED, FACET_ESG_RETIRED, FACET_ESG_STATE_MASK,
    FACET_TAX_ESCROW_CLEARED,
};
use qualia_token_media::{
    derive_inline_sdf_thumb, is_valid_branch_transition, transition_crest_ref_branch_q,
    validate_semantic_token_crest, verify_anchor128, verify_branch_transition_auth, Anchor128,
    AnchorDomain, CrestPreset, VibeCrestMetaBlock, CONTAINER_FORMAT_10D_V2,
    CONTAINER_FORMAT_HMC_V1_1, VIBE_CREST_META_MAGIC,
};
pub use qualia_token_media::{BranchTransitionAuth, DaCustodyReceipt, SemanticTokenCrestRef, StudioError, TokenMediaError};
pub use qualia_vault::{
    ct_eq_16, ct_eq_32, decode_mldsa65_vk, encode_mldsa65_vk, LeU128, SettlementRailMode,
    ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

pub const FLAG_CUSTODY_ATTESTED: u8 = 1 << 0;
pub const RECEIPT_ALLOWED_FLAGS_MASK: u8 = FLAG_CUSTODY_ATTESTED;
/// `SemanticTokenCrestRef.active_branch_q` value representing `RetiredRelief` (branch `q = 2`).
pub const CREST_BRANCH_MATTED_RELIEF: u8 = 2;
pub const CTX_WAREHOUSE_RECEIPT: &[u8] = b"qualia-fx-bridge/dap-tcp-receipt/v2";

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum TokenTranche {
    Tranche1WellfairCare = 1,
    Tranche2EsgEnergyLot = 2,
    Tranche3ReserveCompute = 3,
}

impl TokenTranche {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::Tranche1WellfairCare),
            2 => Some(Self::Tranche2EsgEnergyLot),
            3 => Some(Self::Tranche3ReserveCompute),
            _ => None,
        }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum VenueKind {
    RegionalCoopPar = 1,
    InstitutionalEsgDesk = 2,
    WholesaleBankDvp = 3,
    ExternalCryptoFx = 4,
}

impl VenueKind {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::RegionalCoopPar),
            2 => Some(Self::InstitutionalEsgDesk),
            3 => Some(Self::WholesaleBankDvp),
            4 => Some(Self::ExternalCryptoFx),
            _ => None,
        }
    }
    #[inline] pub const fn to_clearing_venue(self) -> ClearingVenue {
        match self {
            Self::RegionalCoopPar => ClearingVenue::RegionalCoopPar,
            Self::InstitutionalEsgDesk => ClearingVenue::InstitutionalEsgDesk,
            Self::WholesaleBankDvp => ClearingVenue::WholesaleBankDvp,
            Self::ExternalCryptoFx => ClearingVenue::ExternalCryptoFxSwap,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FxBridgeError {
    NonZeroPadding, EmptyRequiredField, ZeroLotUnits, InvalidTranche(u8),
    TrancheMismatch { expected: u8, got: u8 },
    InvalidReceiptFlags, CustodyNotAttested, InvalidEpochWindow,
    ReceiptFromFutureEpoch { issued_epoch: u64, now_epoch: u64 },
    ReceiptExpired { expiry_epoch: u64, now_epoch: u64 },
    MicroledgerBindingMismatch, LotUnitsBindingMismatch, DealIntentBindingMismatch,
    UntrustedCustodianKey, UntrustedSettlerKey, InvalidMlDsaKeyOrSignature,
    MissingWarehouseReceipt, MissingDealIntentId,
    Tranche1RestrictedToRegionalCoop, Tranche2SecondaryFlipForbidden, Tranche2ExternalCryptoFxForbidden,
    EsgFacetAlreadyRetired, InvalidCrestOntology, InvalidSettlementRailForDvp(u8),
    InvalidDvpFlags, IncompleteDvpConfirmation, EmptyDvpMessageDigest, DuplicateDvpMessageDigest,
    ArithmeticOverflow, DvpCashOutlayMismatch { expected: LeU128, got: LeU128 }, DvpTaxResultMismatch,
    Thermodynamics(ThermodynamicsError), UnauthorizedCrestTransition(StudioError), CrestValidationFailed(TokenMediaError),
}

impl From<ThermodynamicsError> for FxBridgeError {
    #[inline]
    fn from(err: ThermodynamicsError) -> Self { Self::Thermodynamics(err) }
}

/// 5,496-byte `ML-DSA-65`-signed `DAF Act 2026` & ASIC `CP 392` warehouse custody receipt bound to
/// `(microledger_id, lot_units, deal_intent_id)`.
#[repr(C, align(8))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DapTcpWarehouseReceipt {
    pub receipt_id: [u8; 32], pub custodian_afsl_hash: [u8; 32], pub underlying_asset_root: [u8; 32],
    pub microledger_id: [u8; 32], pub deal_intent_id: [u8; 32], pub custodian_pk_digest: [u8; 32],
    pub lot_units: LeU128, pub issued_epoch: u64, pub expiry_epoch: u64,
    pub tranche: u8, pub receipt_flags: u8, pub reserved_pad: [u8; 6],
    pub custodian_public_key: [u8; ML_DSA_65_PK_LEN], pub signature: [u8; ML_DSA_65_SIG_LEN], pub trailing_pad: [u8; 3],
}

const _: () = {
    assert!(size_of::<DapTcpWarehouseReceipt>() == 5_496 && align_of::<DapTcpWarehouseReceipt>() == 8);
    assert!(offset_of!(DapTcpWarehouseReceipt, receipt_id) == 0 && offset_of!(DapTcpWarehouseReceipt, custodian_afsl_hash) == 32);
    assert!(offset_of!(DapTcpWarehouseReceipt, underlying_asset_root) == 64 && offset_of!(DapTcpWarehouseReceipt, microledger_id) == 96);
    assert!(offset_of!(DapTcpWarehouseReceipt, deal_intent_id) == 128 && offset_of!(DapTcpWarehouseReceipt, custodian_pk_digest) == 160);
    assert!(offset_of!(DapTcpWarehouseReceipt, lot_units) == 192 && offset_of!(DapTcpWarehouseReceipt, issued_epoch) == 208);
    assert!(offset_of!(DapTcpWarehouseReceipt, expiry_epoch) == 216 && offset_of!(DapTcpWarehouseReceipt, tranche) == 224);
    assert!(offset_of!(DapTcpWarehouseReceipt, receipt_flags) == 225 && offset_of!(DapTcpWarehouseReceipt, reserved_pad) == 226);
    assert!(offset_of!(DapTcpWarehouseReceipt, custodian_public_key) == 232 && offset_of!(DapTcpWarehouseReceipt, signature) == 2_184);
    assert!(offset_of!(DapTcpWarehouseReceipt, trailing_pad) == 5_493);
};

#[derive(Copy, Clone, Debug)]
pub struct TransferGateRequest<'a> {
    pub tranche: TokenTranche, pub venue: VenueKind, pub ledger: &'a TransactionMicroLedger,
    pub is_secondary_transfer: bool, pub now_epoch: u64,
    pub warehouse_receipt: Option<&'a DapTcpWarehouseReceipt>,
    pub expected_deal_intent_id: Option<[u8; 32]>, pub trusted_custodian_pk_digests: &'a [[u8; 32]],
}
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TransferGateDecision {
    pub tranche: TokenTranche, pub venue: VenueKind, pub venue_valuation_units: LeU128, pub receipt_verified: bool,
}
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct UnbundleRecord {
    pub previous_microledger_id: [u8; 32], pub updated_microledger_id: [u8; 32],
    pub previous_facet_mask: u8, pub updated_facet_mask: u8, pub previous_branch_q: u8, pub updated_branch_q: u8,
    pub updated_crest_container_blake3: [u8; 32],
}

pub(crate) fn verify_pinned_mldsa65(
    digest: &[u8; 32],
    ctx: &[u8],
    pk_digest_field: &[u8; 32],
    pk_bytes: &[u8; ML_DSA_65_PK_LEN],
    sig_bytes: &[u8; ML_DSA_65_SIG_LEN],
    trusted: &[[u8; 32]],
    untrusted_err: FxBridgeError,
) -> Result<(), FxBridgeError> {
    let computed_pk = *blake3::hash(pk_bytes).as_bytes();
    if !ct_eq_32(&computed_pk, pk_digest_field) {
        return Err(FxBridgeError::InvalidMlDsaKeyOrSignature);
    }
    let mut pinned = false;
    for allow in trusted {
        if *allow != [0u8; 32] {
            pinned |= ct_eq_32(&computed_pk, allow);
        }
    }
    if !pinned {
        return Err(untrusted_err);
    }
    let vk = decode_mldsa65_vk(pk_bytes).map_err(|_| FxBridgeError::InvalidMlDsaKeyOrSignature)?;
    let enc = EncodedSignature::<MlDsa65>::try_from(sig_bytes.as_slice())
        .map_err(|_| FxBridgeError::InvalidMlDsaKeyOrSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(FxBridgeError::InvalidMlDsaKeyOrSignature)?;
    if !vk.verify_with_context(digest, ctx, &sig) {
        return Err(FxBridgeError::InvalidMlDsaKeyOrSignature);
    }
    Ok(())
}

/// Computes the domain-separated `BLAKE3` digest signed by the warehouse custodian (`ML-DSA-65`).
pub fn compute_receipt_signing_digest(receipt: &DapTcpWarehouseReceipt) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-fx-bridge/receipt-digest/v2\0");
    for s in [&receipt.receipt_id[..], &receipt.custodian_afsl_hash, &receipt.underlying_asset_root, &receipt.microledger_id,
        &receipt.deal_intent_id, &receipt.custodian_pk_digest, &receipt.lot_units.0, &receipt.issued_epoch.to_le_bytes(),
        &receipt.expiry_epoch.to_le_bytes(), &[receipt.tranche, receipt.receipt_flags], &receipt.reserved_pad] { h.update(s); }
    *h.finalize().as_bytes()
}

/// Zeroes padding and signs `receipt` with the custodian's FIPS 204 `ML-DSA-65` key.
pub fn sign_warehouse_receipt(
    receipt: &mut DapTcpWarehouseReceipt,
    custodian_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<[u8; 32], FxBridgeError> {
    receipt.reserved_pad = [0u8; 6];
    receipt.trailing_pad = [0u8; 3];
    let pk = encode_mldsa65_vk(&custodian_sk.verifying_key());
    let pk_digest = *blake3::hash(&pk).as_bytes();
    receipt.custodian_public_key = pk;
    receipt.custodian_pk_digest = pk_digest;
    let digest = compute_receipt_signing_digest(receipt);
    let sig = custodian_sk
        .sign_deterministic(&digest, CTX_WAREHOUSE_RECEIPT)
        .map_err(|_| FxBridgeError::InvalidMlDsaKeyOrSignature)?;
    receipt.signature.copy_from_slice(sig.encode().as_slice());
    Ok(pk_digest)
}

/// Verifies `DapTcpWarehouseReceipt` layout, tranche, bindings `(microledger_id, lot_units, deal_intent_id)`,
/// validity window, pinned custodian digest, and `ML-DSA-65` signature.
pub fn verify_warehouse_receipt(
    receipt: &DapTcpWarehouseReceipt,
    expected_tranche: TokenTranche,
    expected_microledger_id: &[u8; 32],
    expected_lot_units: LeU128,
    expected_deal_intent_id: &[u8; 32],
    now_epoch: u64,
    trusted_custodian_pk_digests: &[[u8; 32]],
) -> Result<(), FxBridgeError> {
    if receipt.reserved_pad != [0u8; 6] || receipt.trailing_pad != [0u8; 3] {
        return Err(FxBridgeError::NonZeroPadding);
    }
    if TokenTranche::from_u8(receipt.tranche).is_none() {
        return Err(FxBridgeError::InvalidTranche(receipt.tranche));
    }
    if receipt.tranche != expected_tranche.as_u8() {
        return Err(FxBridgeError::TrancheMismatch { expected: expected_tranche.as_u8(), got: receipt.tranche });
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
        || receipt.microledger_id == [0u8; 32]
        || receipt.deal_intent_id == [0u8; 32]
    {
        return Err(FxBridgeError::EmptyRequiredField);
    }
    if receipt.lot_units.to_u128() == 0 {
        return Err(FxBridgeError::ZeroLotUnits);
    }
    if !ct_eq_32(&receipt.microledger_id, expected_microledger_id) {
        return Err(FxBridgeError::MicroledgerBindingMismatch);
    }
    if !ct_eq_16(&receipt.lot_units.0, &expected_lot_units.0) {
        return Err(FxBridgeError::LotUnitsBindingMismatch);
    }
    if !ct_eq_32(&receipt.deal_intent_id, expected_deal_intent_id) {
        return Err(FxBridgeError::DealIntentBindingMismatch);
    }
    if receipt.issued_epoch > receipt.expiry_epoch {
        return Err(FxBridgeError::InvalidEpochWindow);
    }
    if now_epoch < receipt.issued_epoch {
        return Err(FxBridgeError::ReceiptFromFutureEpoch { issued_epoch: receipt.issued_epoch, now_epoch });
    }
    if now_epoch > receipt.expiry_epoch {
        return Err(FxBridgeError::ReceiptExpired { expiry_epoch: receipt.expiry_epoch, now_epoch });
    }
    let digest = compute_receipt_signing_digest(receipt);
    verify_pinned_mldsa65(
        &digest,
        CTX_WAREHOUSE_RECEIPT,
        &receipt.custodian_pk_digest,
        &receipt.custodian_public_key,
        &receipt.signature,
        trusted_custodian_pk_digests,
        FxBridgeError::UntrustedCustodianKey,
    )
}

/// Evaluates the tri-tranche transferability gate across clearing venues.
/// Requires a verified `ML-DSA-65` warehouse receipt for `WholesaleBankDvp` on Tranche 2 & Tranche 3,
/// and for `ExternalCryptoFx` on Tranche 3.
pub fn evaluate_tranche_transfer(req: &TransferGateRequest<'_>) -> Result<TransferGateDecision, FxBridgeError> {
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

    let receipt_required = (req.tranche == TokenTranche::Tranche2EsgEnergyLot
        && req.venue == VenueKind::WholesaleBankDvp)
        || (req.tranche == TokenTranche::Tranche3ReserveCompute
            && matches!(req.venue, VenueKind::WholesaleBankDvp | VenueKind::ExternalCryptoFx));
    let maybe_receipt = if receipt_required {
        Some(req.warehouse_receipt.ok_or(FxBridgeError::MissingWarehouseReceipt)?)
    } else {
        req.warehouse_receipt
    };
    let receipt_verified = if let Some(receipt) = maybe_receipt {
        let deal_id = req.expected_deal_intent_id.ok_or(FxBridgeError::MissingDealIntentId)?;
        verify_warehouse_receipt(
            receipt,
            req.tranche,
            &req.ledger.microledger_id,
            req.ledger.base_resource_floor_units,
            &deal_id,
            req.now_epoch,
            req.trusted_custodian_pk_digests,
        )?;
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

#[inline]
pub const fn unbundled_facet_status_mask(mask: u8) -> u8 {
    (mask & !FACET_ESG_STATE_MASK & !FACET_ENERGY_GC_MASK) | FACET_ESG_RETIRED | FACET_ENERGY_GC_CANCELLED
}

fn preset_from_qhash(qhash: u64) -> Option<CrestPreset> {
    [
        CrestPreset::SoftwareRecoupmentMedallion,
        CrestPreset::EsgContributionCrystal,
        CrestPreset::BioregionalStewardshipRipple,
        CrestPreset::FiscalEscrowSeal,
        CrestPreset::OpenMedicineHelix,
        CrestPreset::GuildPatronageEmblem,
    ]
    .into_iter()
    .find(|p| p.ontology_qhash() == qhash)
}

fn verify_hmc_crest_meta_block(payload: &[u8], preset: CrestPreset, expected_q: u8) -> Result<(), FxBridgeError> {
    let meta = VibeCrestMetaBlock::try_from_slice(payload)
        .ok_or(FxBridgeError::UnauthorizedCrestTransition(StudioError::TransitionContainerMismatch))?;
    if meta.preset_code != preset.as_u8() || meta.branch_q != expected_q {
        return Err(FxBridgeError::UnauthorizedCrestTransition(StudioError::TransitionContainerMismatch));
    }
    let domain = AnchorDomain::from_u8(meta.anchor_domain)
        .ok_or(FxBridgeError::UnauthorizedCrestTransition(StudioError::AnchorVerificationFailed))?;
    verify_anchor128(&Anchor128::from_bytes(&meta.anchor_codeword), domain)
        .map_err(|e| FxBridgeError::UnauthorizedCrestTransition(StudioError::Anchor(e)))
}

fn verify_hmc_crest_branch_q(bytes: &[u8], preset: CrestPreset, expected_q: u8) -> Result<(), FxBridgeError> {
    if bytes.len() < 128 || &bytes[0..4] != b"HMC1" {
        return Err(FxBridgeError::UnauthorizedCrestTransition(StudioError::TransitionContainerMismatch));
    }
    let chunk_count = usize::from(u16::from_le_bytes([bytes[10], bytes[11]]));
    let table_off = usize::try_from(u64::from_le_bytes(bytes[16..24].try_into().unwrap())).unwrap_or(usize::MAX);
    let table_end = table_off.checked_add(chunk_count.saturating_mul(64)).unwrap_or(usize::MAX);
    if chunk_count == 0 || chunk_count > 16 || table_off != 128 || table_end > bytes.len() {
        return Err(FxBridgeError::UnauthorizedCrestTransition(StudioError::TransitionContainerMismatch));
    }
    let (mut has_sem, mut inner_10d) = (false, None);
    for i in 0..chunk_count {
        let ch = &bytes[table_off + i * 64..table_off + (i + 1) * 64];
        if &ch[0..4] != b"HMCC" {
            return Err(FxBridgeError::UnauthorizedCrestTransition(StudioError::TransitionContainerMismatch));
        }
        let poff = usize::try_from(u64::from_le_bytes(ch[8..16].try_into().unwrap())).unwrap_or(usize::MAX);
        let plen = usize::try_from(u64::from_le_bytes(ch[16..24].try_into().unwrap())).unwrap_or(usize::MAX);
        let payload = poff.checked_add(plen).and_then(|end| bytes.get(poff..end))
            .ok_or(FxBridgeError::UnauthorizedCrestTransition(StudioError::TransitionContainerMismatch))?;
        if ch[4] == 0x20 {
            if payload.is_empty() { return Err(FxBridgeError::CrestValidationFailed(TokenMediaError::MissingRequiredStream(0x20))); }
            if payload.starts_with(&VIBE_CREST_META_MAGIC) { verify_hmc_crest_meta_block(payload, preset, expected_q)?; }
            has_sem = true;
        } else if ch[4] == 0x21 {
            inner_10d = Some(payload);
        }
    }
    if !has_sem { return Err(FxBridgeError::CrestValidationFailed(TokenMediaError::MissingRequiredStream(0x20))); }
    let ten_d = inner_10d.ok_or(FxBridgeError::CrestValidationFailed(TokenMediaError::MissingRequiredStream(0x21)))?;
    let meta_slice = ten_d.get(64..).ok_or(FxBridgeError::UnauthorizedCrestTransition(StudioError::TransitionContainerMismatch))?;
    verify_hmc_crest_meta_block(meta_slice, preset, expected_q)
}

/// Validates `ledger`, authorizes and re-seals a Tier-A `.10d` v2 crest to `q = 2` (`RetiredRelief`),
/// then retires the ESG facet. Tier-B `.hmc` v1.1 crests require [`unbundle_retired_esg_facet_with_issuer`].
#[allow(clippy::too_many_arguments)]
pub fn unbundle_retired_esg_facet(
    ledger: &mut TransactionMicroLedger, crest_ref: &mut SemanticTokenCrestRef,
    new_container_bytes: &[u8], auth: &BranchTransitionAuth<'_>, da_receipt: &DaCustodyReceipt<'_>,
    trusted_mirror_pk_digests: &[[u8; 32]], now_epoch: u64, max_age_secs: u64,
) -> Result<UnbundleRecord, FxBridgeError> {
    unbundle_retired_esg_facet_with_issuer(
        ledger, crest_ref, new_container_bytes, auth, da_receipt, trusted_mirror_pk_digests, None, &[], now_epoch, max_age_secs,
    )
}

/// Validates `ledger`, authorizes and re-seals `new_container_bytes` (Tier-A `.10d` v2 or Tier-B `.hmc` v1.1
/// with pinned `issuer_vk` and internal `q = 2` metadata check), validates DA custody, then retires the ESG facet.
#[allow(clippy::too_many_arguments)]
pub fn unbundle_retired_esg_facet_with_issuer(
    ledger: &mut TransactionMicroLedger, crest_ref: &mut SemanticTokenCrestRef,
    new_container_bytes: &[u8], auth: &BranchTransitionAuth<'_>, da_receipt: &DaCustodyReceipt<'_>,
    trusted_mirror_pk_digests: &[[u8; 32]], issuer_vk: Option<&MlDsaVerifyingKey<MlDsa65>>,
    trusted_issuer_pk_digests: &[[u8; 32]], now_epoch: u64, max_age_secs: u64,
) -> Result<UnbundleRecord, FxBridgeError> {
    if !ct_eq_32(&ledger.microledger_id, &compute_microledger_id(ledger)) {
        return Err(FxBridgeError::Thermodynamics(ThermodynamicsError::MicroledgerIdMismatch));
    }
    if EnergySourceClass::from_u8(ledger.energy_source_class).is_none() {
        return Err(FxBridgeError::Thermodynamics(ThermodynamicsError::InvalidEnergySourceClass));
    }
    if crest_ref.reserved_pad != 0 { return Err(FxBridgeError::NonZeroPadding); }
    let preset = preset_from_qhash(crest_ref.token_ontology_qhash).ok_or(FxBridgeError::InvalidCrestOntology)?;
    if (ledger.facet_status_mask & FACET_ESG_STATE_MASK) == FACET_ESG_RETIRED { return Err(FxBridgeError::EsgFacetAlreadyRetired); }
    let mut next_crest = *crest_ref;
    match crest_ref.container_format {
        CONTAINER_FORMAT_10D_V2 => {
            transition_crest_ref_branch_q(&mut next_crest, preset, CREST_BRANCH_MATTED_RELIEF, new_container_bytes, auth)
                .map_err(FxBridgeError::UnauthorizedCrestTransition)?;
        }
        CONTAINER_FORMAT_HMC_V1_1 => {
            if issuer_vk.is_none() { return Err(FxBridgeError::CrestValidationFailed(TokenMediaError::MissingIssuerKey)); }
            if !is_valid_branch_transition(crest_ref.active_branch_q, CREST_BRANCH_MATTED_RELIEF) {
                return Err(FxBridgeError::UnauthorizedCrestTransition(StudioError::InvalidStateTransition));
            }
            verify_hmc_crest_branch_q(new_container_bytes, preset, CREST_BRANCH_MATTED_RELIEF)?;
            let next_blake3 = *blake3::hash(new_container_bytes).as_bytes();
            verify_branch_transition_auth(auth, crest_ref.token_ontology_qhash, &crest_ref.crest_container_blake3, &next_blake3, crest_ref.active_branch_q, CREST_BRANCH_MATTED_RELIEF)
                .map_err(FxBridgeError::UnauthorizedCrestTransition)?;
            next_crest.active_branch_q = CREST_BRANCH_MATTED_RELIEF;
            next_crest.crest_container_blake3 = next_blake3;
            next_crest.container_byte_len = u32::try_from(new_container_bytes.len())
                .map_err(|_| FxBridgeError::UnauthorizedCrestTransition(StudioError::PayloadTooLarge))?;
            next_crest.inline_sdf_thumb_64 = derive_inline_sdf_thumb(preset, crest_ref.token_ontology_qhash, CREST_BRANCH_MATTED_RELIEF);
        }
        _ => return Err(FxBridgeError::CrestValidationFailed(TokenMediaError::UnsupportedContainerFormat)),
    }
    validate_semantic_token_crest(&next_crest, new_container_bytes, issuer_vk, trusted_issuer_pk_digests, da_receipt, trusted_mirror_pk_digests, now_epoch, max_age_secs)
        .map_err(FxBridgeError::CrestValidationFailed)?;
    let (previous_microledger_id, previous_facet_mask, previous_branch_q) =
        (ledger.microledger_id, ledger.facet_status_mask, crest_ref.active_branch_q);
    let updated_facet_mask = unbundled_facet_status_mask(previous_facet_mask);
    ledger.parent_accumulator_root = previous_microledger_id;
    ledger.facet_status_mask = updated_facet_mask;
    let updated_microledger_id = compute_microledger_id(ledger);
    ledger.microledger_id = updated_microledger_id;
    *crest_ref = next_crest;
    Ok(UnbundleRecord {
        previous_microledger_id, updated_microledger_id, previous_facet_mask, updated_facet_mask,
        previous_branch_q, updated_branch_q: CREST_BRANCH_MATTED_RELIEF,
        updated_crest_container_blake3: next_crest.crest_container_blake3,
    })
}

#[cfg(test)]
mod tests;
