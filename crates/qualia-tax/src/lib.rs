// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` ATO TR 2026/2 apportionment, DTA royalty withholding, dual-leg brokered GST/RWT
//! escrow, look-through attribution, CARF/DCRR classification, and conflict-of-laws lattice.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod instrument_compiler;
pub mod turtle_parser;

use core::mem::{align_of, offset_of, size_of};
pub use qualia_vault::{compute_70_20_10_split_u128, LeU128, BASIS_POINTS_ONE_HUNDRED_PCT};

/// Fixed-point basis-point rate (`1 bp = 0.01%`; `10_000 bps = 100.00%`).
pub type BasisPoints = u32;
pub const MAX_LOOK_THROUGH_BENEFICIARIES: usize = 32;
pub const STATUTORY_DEFAULT_RWT_BPS: BasisPoints = 3_000;
/// Maximum permissible brokerage commission rate in dual-leg civic clearing (5.00%).
pub const MAX_BROKER_COMMISSION_BPS: BasisPoints = 500;
pub const AU_GST_BPS: BasisPoints = 1_000;
pub const AU_DTA_ROYALTY_BPS: BasisPoints = 1_000;
/// OECD CARF information-collection start epoch (`2027-01-01T00:00:00Z` Unix seconds).
pub const CARF_COLLECTION_START_EPOCH: u64 = 1_798_761_600;
/// Australian DCRR commencement epoch (`2027-07-01T00:00:00Z` Unix seconds).
pub const DCRR_EFFECTIVE_EPOCH: u64 = 1_814_400_000;

/// Errors returned by tax evaluation, look-through splitting, and cartridge compilation.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TaxError {
    InvalidBasisPoints, InvalidJurisdictionCode,
    BrokerCommissionCapExceeded { bps: BasisPoints, max_bps: BasisPoints },
    ArithmeticOverflow, EmptyBeneficiaries, TooManyBeneficiaries,
    InvalidBeneficiaryId, DuplicateBeneficiaryId, ZeroBeneficiaryShare,
    BeneficiarySplitSumMismatch { got: u32 },
    InvalidCartridge, InvalidMagicOrVersion, NonZeroReservedFlags, TrailingBytes,
    InvalidCborLd, UnsortedOrDuplicateCborKey, InstrumentExpiredOrInactive,
    InsufficientFiduciaryWitnesses, UntrustedFiduciaryWitness, DuplicateFiduciaryWitness,
    InvalidMlDsaKeyOrSignature, InvalidSealDigest, InvalidTurtleSchema,
    IntegerOutOfRange, EmptyInstrumentSet, NoActiveInstrument,
}

/// Jurisdictional and fiscal settlement verdict produced by `SLG-VM` / `qualia-tax`.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum JurisdictionalVerdict {
    Permitted = 0x00,
    PermittedWithTaxSplit = 0x01,
    PermittedUnderHumanitarianCarveOut = 0x02,
    BlockedSanctionsOrProliferation = 0x10,
    BlockedMissingStatutoryPermit = 0x11,
    BlockedCustodialResidency = 0x12,
    QuarantineDisputeEscrow = 0x13,
}

impl JurisdictionalVerdict {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn is_permitted(self) -> bool {
        matches!(self, Self::Permitted | Self::PermittedWithTaxSplit | Self::PermittedUnderHumanitarianCarveOut)
    }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x00 => Some(Self::Permitted), 0x01 => Some(Self::PermittedWithTaxSplit),
            0x02 => Some(Self::PermittedUnderHumanitarianCarveOut),
            0x10 => Some(Self::BlockedSanctionsOrProliferation), 0x11 => Some(Self::BlockedMissingStatutoryPermit),
            0x12 => Some(Self::BlockedCustodialResidency), 0x13 => Some(Self::QuarantineDisputeEscrow),
            _ => None,
        }
    }
}

/// Zero-copy 120-byte settlement output with cross-target `#[repr(C, align(8))]` ABI parity.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SemanticInstrumentSettlementPlan {
    pub verdict: JurisdictionalVerdict, pub reserved_flags: [u8; 3],
    pub applied_withholding_bps_u16: u16, pub applied_indirect_tax_bps_u16: u16,
    pub instrument_merkle_root: [u8; 32],
    pub net_principal_micro_units: LeU128, pub non_royalty_carriage_units: LeU128,
    pub tax_escrow_withholding_units: LeU128, pub tax_escrow_indirect_units: LeU128,
    pub coarse_jurisdiction_pair: u32, pub carriage_rwt_bps: u16, pub reserved_tail_pad: u16,
    pub effective_tai64n_epoch: u64,
}

impl SemanticInstrumentSettlementPlan {
    #[inline] pub const fn applied_withholding_bps(&self) -> BasisPoints { self.applied_withholding_bps_u16 as BasisPoints }
    #[inline] pub const fn applied_indirect_tax_bps(&self) -> BasisPoints { self.applied_indirect_tax_bps_u16 as BasisPoints }
    #[inline] pub const fn pack_jurisdiction_pair(origin_iso3166: u16, destination_iso3166: u16) -> u32 {
        ((origin_iso3166 as u32) << 16) | (destination_iso3166 as u32)
    }
    #[inline] pub const fn origin_iso3166(&self) -> u16 { (self.coarse_jurisdiction_pair >> 16) as u16 }
    #[inline] pub const fn destination_iso3166(&self) -> u16 { self.coarse_jurisdiction_pair as u16 }

    #[inline]
    pub const fn blocked_fail_closed(instrument_merkle_root: [u8; 32], coarse_jurisdiction_pair: u32, effective_tai64n_epoch: u64) -> Self {
        Self {
            verdict: JurisdictionalVerdict::BlockedSanctionsOrProliferation, reserved_flags: [0u8; 3],
            applied_withholding_bps_u16: 0, applied_indirect_tax_bps_u16: 0, instrument_merkle_root,
            net_principal_micro_units: LeU128::ZERO, non_royalty_carriage_units: LeU128::ZERO,
            tax_escrow_withholding_units: LeU128::ZERO, tax_escrow_indirect_units: LeU128::ZERO,
            coarse_jurisdiction_pair, carriage_rwt_bps: 0, reserved_tail_pad: 0, effective_tai64n_epoch,
        }
    }
}

const _: () = {
    assert!(size_of::<SemanticInstrumentSettlementPlan>() == 120 && align_of::<SemanticInstrumentSettlementPlan>() == 8);
    assert!(offset_of!(SemanticInstrumentSettlementPlan, verdict) == 0 && offset_of!(SemanticInstrumentSettlementPlan, reserved_flags) == 1);
    assert!(offset_of!(SemanticInstrumentSettlementPlan, applied_withholding_bps_u16) == 4 && offset_of!(SemanticInstrumentSettlementPlan, applied_indirect_tax_bps_u16) == 6);
    assert!(offset_of!(SemanticInstrumentSettlementPlan, instrument_merkle_root) == 8 && offset_of!(SemanticInstrumentSettlementPlan, net_principal_micro_units) == 40);
    assert!(offset_of!(SemanticInstrumentSettlementPlan, non_royalty_carriage_units) == 56 && offset_of!(SemanticInstrumentSettlementPlan, tax_escrow_withholding_units) == 72);
    assert!(offset_of!(SemanticInstrumentSettlementPlan, tax_escrow_indirect_units) == 88 && offset_of!(SemanticInstrumentSettlementPlan, coarse_jurisdiction_pair) == 104);
    assert!(offset_of!(SemanticInstrumentSettlementPlan, carriage_rwt_bps) == 108 && offset_of!(SemanticInstrumentSettlementPlan, reserved_tail_pad) == 110);
    assert!(offset_of!(SemanticInstrumentSettlementPlan, effective_tai64n_epoch) == 112);
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DoubleTaxAgreementRate {
    pub source_iso3166: u16, pub residence_iso3166: u16,
    pub royalty_cap_bps: BasisPoints, pub non_royalty_rwt_bps: BasisPoints,
    pub indirect_tax_b2c_bps: BasisPoints, pub has_treaty: bool,
}

impl DoubleTaxAgreementRate {
    #[inline] pub const fn effective_royalty_bps(&self) -> BasisPoints {
        if self.has_treaty { self.royalty_cap_bps } else { STATUTORY_DEFAULT_RWT_BPS }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CarfDcrrPosture {
    NonTransferableProvenanceRecord = 0, ClosedLoopUtilityAllocation = 1,
    ReportableSettlementExchangeEvent = 2, RoutedUnderCrs = 3, PeerTransferNoRcasp = 4,
}

impl CarfDcrrPosture {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn requires_carf_report(self) -> bool { matches!(self, Self::ReportableSettlementExchangeEvent) }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::NonTransferableProvenanceRecord), 1 => Some(Self::ClosedLoopUtilityAllocation),
            2 => Some(Self::ReportableSettlementExchangeEvent), 3 => Some(Self::RoutedUnderCrs),
            4 => Some(Self::PeerTransferNoRcasp), _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LookThroughBeneficiary {
    pub beneficiary_id: [u8; 32], pub residence_iso3166: u16,
    pub share_bps: BasisPoints, pub treaty_royalty_cap_bps: BasisPoints, pub has_treaty: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct LookThroughSplit {
    pub beneficiary_id: [u8; 32], pub residence_iso3166: u16, pub gross_slice: LeU128,
    pub rwt_bps: BasisPoints, pub rwt_escrow: LeU128, pub net_payout: LeU128,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DualLegBrokerTaxResult {
    pub agreed_gross_ex_gst: LeU128, pub broker_fee: LeU128, pub net_proceeds: LeU128,
    pub ip_recoupment_leg: LeU128, pub non_royalty_compute_leg: LeU128,
    pub principal_rwt_escrow: LeU128, pub principal_gst_escrow: LeU128, pub broker_gst_escrow: LeU128,
    pub total_branch4_escrow: LeU128, pub net_distributable_post_rwt: LeU128,
    pub primary_author_payout: LeU128, pub core_q42_payout: LeU128, pub coop_reserve_payout: LeU128,
    pub total_buyer_cash_outlay: LeU128, pub reconciliation_variance: LeU128,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ConflictOfLawsInput {
    pub is_humanitarian_basic_needs: bool, pub unscr_2664_or_2761_protected: bool,
    pub has_secondary_sanctions_conflict: bool, pub has_blocking_statute_conflict: bool,
    pub primary_nexus_prohibited: bool, pub autonomous_domestic_permit_missing: bool,
    pub custodial_residency_unsatisfied: bool, pub dual_tax_residency_dispute: bool,
    pub art4_tie_breaker_resolved: bool,
}

#[inline] pub(crate) const fn bps_valid(bps: BasisPoints) -> bool { bps <= BASIS_POINTS_ONE_HUNDRED_PCT }
#[inline] pub(crate) const fn iso3166_valid(code: u16) -> bool { code >= 1 && code <= 999 }

#[inline]
fn mul_bps_floor(x: LeU128, bps: BasisPoints) -> Option<LeU128> {
    let (d, v, b) = (BASIS_POINTS_ONE_HUNDRED_PCT as u128, x.to_u128(), bps as u128);
    (v / d).checked_mul(b)?.checked_add((v % d).checked_mul(b)? / d).map(LeU128::from_u128)
}

/// Evaluates ATO TR 2026/2 IP-royalty vs compute/carriage apportionment with DTA RWT and GST/VAT.
/// Returns explicit `TaxError` on invalid rates, invalid ISO-3166 codes, or arithmetic overflow.
pub fn evaluate_tr_2026_2_settlement(
    royalty_ip_units: LeU128, non_royalty_carriage_units: LeU128, dta: &DoubleTaxAgreementRate,
    b2b_reverse_charge: bool, instrument_merkle_root: [u8; 32], effective_tai64n_epoch: u64,
) -> Result<SemanticInstrumentSettlementPlan, TaxError> {
    if !iso3166_valid(dta.source_iso3166) || !iso3166_valid(dta.residence_iso3166) { return Err(TaxError::InvalidJurisdictionCode); }
    if !bps_valid(dta.royalty_cap_bps) || !bps_valid(dta.non_royalty_rwt_bps) || !bps_valid(dta.indirect_tax_b2c_bps) { return Err(TaxError::InvalidBasisPoints); }
    let pair = SemanticInstrumentSettlementPlan::pack_jurisdiction_pair(dta.source_iso3166, dta.residence_iso3166);
    let domestic = dta.source_iso3166 == dta.residence_iso3166;
    let rwt_bps = if domestic || royalty_ip_units == LeU128::ZERO { 0 } else { dta.effective_royalty_bps() };
    let carr_rwt_bps = if domestic || non_royalty_carriage_units == LeU128::ZERO { 0 } else { dta.non_royalty_rwt_bps };
    let gross = royalty_ip_units.checked_add(non_royalty_carriage_units).ok_or(TaxError::ArithmeticOverflow)?;
    let indirect_bps = if b2b_reverse_charge || gross == LeU128::ZERO { 0 } else { dta.indirect_tax_b2c_bps };

    let ip_rwt = royalty_ip_units.mul_bps_round_half_up(rwt_bps).ok_or(TaxError::ArithmeticOverflow)?;
    let carr_rwt = non_royalty_carriage_units.mul_bps_round_half_up(carr_rwt_bps).ok_or(TaxError::ArithmeticOverflow)?;
    let total_rwt = ip_rwt.checked_add(carr_rwt).ok_or(TaxError::ArithmeticOverflow)?;
    let indirect_tax = gross.mul_bps_round_half_up(indirect_bps).ok_or(TaxError::ArithmeticOverflow)?;
    let net_ip = royalty_ip_units.checked_sub(ip_rwt).ok_or(TaxError::ArithmeticOverflow)?;
    let net_carr = non_royalty_carriage_units.checked_sub(carr_rwt).ok_or(TaxError::ArithmeticOverflow)?;
    let _ = gross.checked_add(indirect_tax).ok_or(TaxError::ArithmeticOverflow)?;
    let verdict = if total_rwt != LeU128::ZERO || indirect_tax != LeU128::ZERO {
        JurisdictionalVerdict::PermittedWithTaxSplit
    } else {
        JurisdictionalVerdict::Permitted
    };
    Ok(SemanticInstrumentSettlementPlan {
        verdict, reserved_flags: [0u8; 3],
        applied_withholding_bps_u16: rwt_bps as u16, applied_indirect_tax_bps_u16: indirect_bps as u16,
        instrument_merkle_root, net_principal_micro_units: net_ip, non_royalty_carriage_units: net_carr,
        tax_escrow_withholding_units: total_rwt, tax_escrow_indirect_units: indirect_tax,
        coarse_jurisdiction_pair: pair, carriage_rwt_bps: carr_rwt_bps as u16, reserved_tail_pad: 0, effective_tai64n_epoch,
    })
}

/// Evaluates concurrent direct-beneficiary look-through splits with zero cascading withholding.
pub fn evaluate_look_through_splits(
    payer_iso3166: u16, ip_royalty_pool: LeU128, beneficiaries: &[LookThroughBeneficiary], out: &mut [LookThroughSplit],
) -> Result<usize, TaxError> {
    if !iso3166_valid(payer_iso3166) { return Err(TaxError::InvalidJurisdictionCode); }
    if beneficiaries.is_empty() { return Err(TaxError::EmptyBeneficiaries); }
    if beneficiaries.len() > MAX_LOOK_THROUGH_BENEFICIARIES || out.len() < beneficiaries.len() { return Err(TaxError::TooManyBeneficiaries); }
    let mut bps_sum = 0u32;
    for (i, b) in beneficiaries.iter().enumerate() {
        if b.beneficiary_id == [0u8; 32] { return Err(TaxError::InvalidBeneficiaryId); }
        if beneficiaries[..i].iter().any(|prev| prev.beneficiary_id == b.beneficiary_id) {
            return Err(TaxError::DuplicateBeneficiaryId);
        }
        if b.share_bps == 0 { return Err(TaxError::ZeroBeneficiaryShare); }
        if !iso3166_valid(b.residence_iso3166) { return Err(TaxError::InvalidJurisdictionCode); }
        if !bps_valid(b.share_bps) || (b.has_treaty && !bps_valid(b.treaty_royalty_cap_bps)) { return Err(TaxError::InvalidBasisPoints); }
        bps_sum = bps_sum.checked_add(b.share_bps).ok_or(TaxError::ArithmeticOverflow)?;
    }
    if bps_sum != BASIS_POINTS_ONE_HUNDRED_PCT { return Err(TaxError::BeneficiarySplitSumMismatch { got: bps_sum }); }
    let (mut slices, mut tail_sum) = ([LeU128::ZERO; MAX_LOOK_THROUGH_BENEFICIARIES], LeU128::ZERO);
    for (i, b) in beneficiaries.iter().enumerate().skip(1) {
        let s = ip_royalty_pool.mul_bps_round_half_up(b.share_bps).ok_or(TaxError::ArithmeticOverflow)?;
        tail_sum = tail_sum.checked_add(s).ok_or(TaxError::ArithmeticOverflow)?;
        slices[i] = s;
    }
    slices[0] = match ip_royalty_pool.checked_sub(tail_sum) {
        Some(head) => head,
        None => {
            let mut floor_sum = LeU128::ZERO;
            for (i, b) in beneficiaries.iter().enumerate().skip(1) {
                let s = mul_bps_floor(ip_royalty_pool, b.share_bps).ok_or(TaxError::ArithmeticOverflow)?;
                floor_sum = floor_sum.checked_add(s).ok_or(TaxError::ArithmeticOverflow)?;
                slices[i] = s;
            }
            ip_royalty_pool.checked_sub(floor_sum).ok_or(TaxError::ArithmeticOverflow)?
        }
    };
    for (i, b) in beneficiaries.iter().enumerate() {
        let rwt_bps = if payer_iso3166 == b.residence_iso3166 { 0 } else if b.has_treaty { b.treaty_royalty_cap_bps } else { STATUTORY_DEFAULT_RWT_BPS };
        let gross_slice = slices[i];
        let rwt_escrow = gross_slice.mul_bps_round_half_up(rwt_bps).ok_or(TaxError::ArithmeticOverflow)?;
        let net_payout = gross_slice.checked_sub(rwt_escrow).ok_or(TaxError::ArithmeticOverflow)?;
        out[i] = LookThroughSplit { beneficiary_id: b.beneficiary_id, residence_iso3166: b.residence_iso3166, gross_slice, rwt_bps, rwt_escrow, net_payout };
    }
    Ok(beneficiaries.len())
}

/// Evaluates dual-leg brokered settlement reconciling principal TR 2026/2 tax and broker fee GST.
/// Enforces `broker_commission_bps <= MAX_BROKER_COMMISSION_BPS` (500 bps).
pub fn evaluate_dual_leg_brokered_settlement(
    agreed_gross_ex_gst: LeU128, broker_commission_bps: BasisPoints, ip_share_bps: BasisPoints,
    rwt_bps: BasisPoints, gst_bps: BasisPoints, broker_gst_registered_domestic: bool,
) -> Result<DualLegBrokerTaxResult, TaxError> {
    if !bps_valid(broker_commission_bps) || !bps_valid(ip_share_bps) || !bps_valid(rwt_bps) || !bps_valid(gst_bps) { return Err(TaxError::InvalidBasisPoints); }
    if broker_commission_bps > MAX_BROKER_COMMISSION_BPS {
        return Err(TaxError::BrokerCommissionCapExceeded { bps: broker_commission_bps, max_bps: MAX_BROKER_COMMISSION_BPS });
    }
    let broker_fee = agreed_gross_ex_gst.mul_bps_round_half_up(broker_commission_bps).ok_or(TaxError::ArithmeticOverflow)?;
    let net_proceeds = agreed_gross_ex_gst.checked_sub(broker_fee).ok_or(TaxError::ArithmeticOverflow)?;
    let ip_recoupment_leg = net_proceeds.mul_bps_round_half_up(ip_share_bps).ok_or(TaxError::ArithmeticOverflow)?;
    let non_royalty_compute_leg = net_proceeds.checked_sub(ip_recoupment_leg).ok_or(TaxError::ArithmeticOverflow)?;
    let principal_rwt_escrow = ip_recoupment_leg.mul_bps_round_half_up(rwt_bps).ok_or(TaxError::ArithmeticOverflow)?;
    let principal_gst_base = if broker_gst_registered_domestic { net_proceeds } else { agreed_gross_ex_gst };
    let principal_gst_escrow = principal_gst_base.mul_bps_round_half_up(gst_bps).ok_or(TaxError::ArithmeticOverflow)?;
    let broker_gst_escrow = if broker_gst_registered_domestic { broker_fee.mul_bps_round_half_up(gst_bps).ok_or(TaxError::ArithmeticOverflow)? } else { LeU128::ZERO };
    let total_gst = principal_gst_escrow.checked_add(broker_gst_escrow).ok_or(TaxError::ArithmeticOverflow)?;
    let total_branch4_escrow = principal_rwt_escrow.checked_add(total_gst).ok_or(TaxError::ArithmeticOverflow)?;
    let net_distributable_post_rwt = net_proceeds.checked_sub(principal_rwt_escrow).ok_or(TaxError::ArithmeticOverflow)?;
    let (primary_author_payout, core_q42_payout, coop_reserve_payout) = compute_70_20_10_split_u128(net_distributable_post_rwt).ok_or(TaxError::ArithmeticOverflow)?;
    let total_buyer_cash_outlay = agreed_gross_ex_gst.checked_add(total_gst).ok_or(TaxError::ArithmeticOverflow)?;
    let uses = broker_fee.checked_add(total_branch4_escrow).and_then(|v| v.checked_add(primary_author_payout))
        .and_then(|v| v.checked_add(core_q42_payout)).and_then(|v| v.checked_add(coop_reserve_payout)).ok_or(TaxError::ArithmeticOverflow)?;
    let reconciliation_variance = total_buyer_cash_outlay.checked_sub(uses).ok_or(TaxError::ArithmeticOverflow)?;
    Ok(DualLegBrokerTaxResult {
        agreed_gross_ex_gst, broker_fee, net_proceeds, ip_recoupment_leg, non_royalty_compute_leg,
        principal_rwt_escrow, principal_gst_escrow, broker_gst_escrow, total_branch4_escrow,
        net_distributable_post_rwt, primary_author_payout, core_q42_payout, coop_reserve_payout,
        total_buyer_cash_outlay, reconciliation_variance,
    })
}

/// Resolves conflicting cross-border imperatives using the paraconsistent Deontic Precedence Lattice.
pub const fn resolve_conflict_of_laws_lattice(input: ConflictOfLawsInput) -> JurisdictionalVerdict {
    if input.custodial_residency_unsatisfied { return JurisdictionalVerdict::BlockedCustodialResidency; }
    let blocking_clash = input.has_secondary_sanctions_conflict && input.has_blocking_statute_conflict;
    let unscr_carve_out = input.is_humanitarian_basic_needs && input.unscr_2664_or_2761_protected;
    if input.primary_nexus_prohibited && !blocking_clash && !unscr_carve_out { return JurisdictionalVerdict::BlockedSanctionsOrProliferation; }
    if input.autonomous_domestic_permit_missing { return JurisdictionalVerdict::BlockedMissingStatutoryPermit; }
    if unscr_carve_out { return JurisdictionalVerdict::PermittedUnderHumanitarianCarveOut; }
    if blocking_clash || (input.dual_tax_residency_dispute && !input.art4_tie_breaker_resolved) { return JurisdictionalVerdict::QuarantineDisputeEscrow; }
    JurisdictionalVerdict::Permitted
}

pub const fn classify_carf_dcrr(is_transferable_payment_or_investment: bool, is_closed_loop_utility: bool, is_fiat_emoney_or_cbdc: bool, via_regulated_rcasp: bool) -> CarfDcrrPosture {
    if !is_transferable_payment_or_investment { return CarfDcrrPosture::NonTransferableProvenanceRecord; }
    if is_closed_loop_utility { return CarfDcrrPosture::ClosedLoopUtilityAllocation; }
    if is_fiat_emoney_or_cbdc { return CarfDcrrPosture::RoutedUnderCrs; }
    if via_regulated_rcasp { CarfDcrrPosture::ReportableSettlementExchangeEvent } else { CarfDcrrPosture::PeerTransferNoRcasp }
}

#[inline] pub const fn is_carf_active(epoch: u64) -> bool { epoch >= CARF_COLLECTION_START_EPOCH }
#[inline] pub const fn is_dcrr_active(epoch: u64) -> bool { epoch >= DCRR_EFFECTIVE_EPOCH }

#[cfg(test)]
mod tests;
#[cfg(test)]
mod r5_tests {
    use super::*;
    #[test]
    fn carriage_rwt_bps_and_beneficiary_validation() {
        let dta = DoubleTaxAgreementRate { source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1_000, non_royalty_rwt_bps: 500, indirect_tax_b2c_bps: 1_000, has_treaty: true };
        let plan = evaluate_tr_2026_2_settlement(LeU128::from_u64(1_000), LeU128::from_u64(2_000), &dta, false, [0x11; 32], 100).unwrap();
        assert_eq!((plan.applied_withholding_bps_u16, plan.carriage_rwt_bps, plan.reserved_tail_pad), (1_000, 500, 0));
        let mut out = [LookThroughSplit::default(); 2];
        let b1 = LookThroughBeneficiary { beneficiary_id: [1; 32], residence_iso3166: 840, share_bps: 5_000, treaty_royalty_cap_bps: 500, has_treaty: true };
        let b2 = LookThroughBeneficiary { beneficiary_id: [2; 32], residence_iso3166: 36, share_bps: 5_000, treaty_royalty_cap_bps: 0, has_treaty: true };
        assert_eq!(evaluate_look_through_splits(36, LeU128::from_u64(100), &[LookThroughBeneficiary { beneficiary_id: [0; 32], ..b1 }, b2], &mut out), Err(TaxError::InvalidBeneficiaryId));
        assert_eq!(evaluate_look_through_splits(36, LeU128::from_u64(100), &[b1, b1], &mut out), Err(TaxError::DuplicateBeneficiaryId));
        assert_eq!(evaluate_look_through_splits(36, LeU128::from_u64(100), &[LookThroughBeneficiary { share_bps: 0, ..b1 }, LookThroughBeneficiary { share_bps: 10_000, ..b2 }], &mut out), Err(TaxError::ZeroBeneficiaryShare));
    }
}
