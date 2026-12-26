// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` ATO TR 2026/2 apportionment, DTA royalty withholding, dual-leg brokered GST/RWT
//! escrow, look-through attribution, CARF/DCRR classification, and conflict-of-laws lattice.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod instrument_compiler;

use core::mem::{align_of, offset_of, size_of};
pub use qualia_vault::{compute_70_20_10_split_u128, LeU128, BASIS_POINTS_ONE_HUNDRED_PCT};

/// Fixed-point basis-point rate (`1 bp = 0.01%`; `10_000 bps = 100.00%`).
pub type BasisPoints = u32;
/// Maximum direct beneficiaries evaluated in a single zero-heap look-through pass.
pub const MAX_LOOK_THROUGH_BENEFICIARIES: usize = 32;
/// Statutory default cross-border royalty withholding rate absent a bilateral DTA (30.00%).
pub const STATUTORY_DEFAULT_RWT_BPS: BasisPoints = 3_000;
/// Australian Goods and Services Tax rate (10.00%).
pub const AU_GST_BPS: BasisPoints = 1_000;
/// Typical bilateral DTA royalty cap (10.00%).
pub const AU_DTA_ROYALTY_BPS: BasisPoints = 1_000;
/// OECD CARF information-collection start epoch (`2027-01-01T00:00:00Z` Unix seconds).
pub const CARF_COLLECTION_START_EPOCH: u64 = 1_798_761_600;
/// Australian DCRR commencement epoch (`2027-07-01T00:00:00Z` Unix seconds).
pub const DCRR_EFFECTIVE_EPOCH: u64 = 1_814_400_000;

/// Errors returned by tax evaluation, look-through splitting, and cartridge compilation.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TaxError {
    InvalidBasisPoints, ArithmeticOverflow, EmptyBeneficiaries, TooManyBeneficiaries,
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
    PermittedUnderHumanitarianCarveOut = 0x02,
    BlockedSanctionsOrProliferation = 0x10,
    QuarantineDisputeEscrow = 0x13,
}

impl JurisdictionalVerdict {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn is_permitted(self) -> bool {
        matches!(self, Self::Permitted | Self::PermittedUnderHumanitarianCarveOut)
    }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x00 => Some(Self::Permitted), 0x02 => Some(Self::PermittedUnderHumanitarianCarveOut),
            0x10 => Some(Self::BlockedSanctionsOrProliferation), 0x13 => Some(Self::QuarantineDisputeEscrow),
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
    pub coarse_jurisdiction_pair: u32, pub reserved_tail_pad: u32,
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

    /// Fail-closed blocked plan zeroing principal, carriage, escrow, and rates.
    #[inline]
    pub const fn blocked_fail_closed(instrument_merkle_root: [u8; 32], coarse_jurisdiction_pair: u32, effective_tai64n_epoch: u64) -> Self {
        Self {
            verdict: JurisdictionalVerdict::BlockedSanctionsOrProliferation, reserved_flags: [0u8; 3],
            applied_withholding_bps_u16: 0, applied_indirect_tax_bps_u16: 0, instrument_merkle_root,
            net_principal_micro_units: LeU128::ZERO, non_royalty_carriage_units: LeU128::ZERO,
            tax_escrow_withholding_units: LeU128::ZERO, tax_escrow_indirect_units: LeU128::ZERO,
            coarse_jurisdiction_pair, reserved_tail_pad: 0, effective_tai64n_epoch,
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
    assert!(offset_of!(SemanticInstrumentSettlementPlan, reserved_tail_pad) == 108 && offset_of!(SemanticInstrumentSettlementPlan, effective_tai64n_epoch) == 112);
};

/// Bilateral Double Taxation Agreement rate descriptor.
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

/// CARF / DCRR statutory reporting posture for a `SemanticTokenClass`.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CarfDcrrPosture {
    NonTransferableProvenanceRecord = 0,
    ClosedLoopUtilityAllocation = 1,
    ReportableSettlementExchangeEvent = 2,
    RoutedUnderCrs = 3,
    PeerTransferNoRcasp = 4,
}

impl CarfDcrrPosture {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn requires_carf_report(self) -> bool {
        matches!(self, Self::ReportableSettlementExchangeEvent)
    }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::NonTransferableProvenanceRecord), 1 => Some(Self::ClosedLoopUtilityAllocation),
            2 => Some(Self::ReportableSettlementExchangeEvent), 3 => Some(Self::RoutedUnderCrs),
            4 => Some(Self::PeerTransferNoRcasp), _ => None,
        }
    }
}

/// Direct-beneficiary entry for single-pass look-through treaty evaluation.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LookThroughBeneficiary {
    pub beneficiary_id: [u8; 32], pub residence_iso3166: u16,
    pub share_bps: BasisPoints, pub treaty_royalty_cap_bps: BasisPoints, pub has_treaty: bool,
}

/// Per-beneficiary output after single-pass look-through RWT deduction.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct LookThroughSplit {
    pub beneficiary_id: [u8; 32], pub residence_iso3166: u16, pub gross_slice: LeU128,
    pub rwt_bps: BasisPoints, pub rwt_escrow: LeU128, pub net_payout: LeU128,
}

/// Output of dual-leg brokered settlement separating principal TR 2026/2 and brokerage agency GST.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DualLegBrokerTaxResult {
    pub agreed_gross_ex_gst: LeU128, pub broker_fee: LeU128, pub net_proceeds: LeU128,
    pub ip_recoupment_leg: LeU128, pub non_royalty_compute_leg: LeU128,
    pub principal_rwt_escrow: LeU128, pub principal_gst_escrow: LeU128, pub broker_gst_escrow: LeU128,
    pub total_branch4_escrow: LeU128, pub net_distributable_post_rwt: LeU128,
    pub primary_author_payout: LeU128, pub core_q42_payout: LeU128, pub coop_reserve_payout: LeU128,
    pub total_buyer_cash_outlay: LeU128, pub reconciliation_variance: LeU128,
}

/// Input predicates for the paraconsistent Deontic Precedence Lattice.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ConflictOfLawsInput {
    pub is_humanitarian_basic_needs: bool, pub unscr_2664_or_2761_protected: bool,
    pub has_secondary_sanctions_conflict: bool, pub has_blocking_statute_conflict: bool,
    pub primary_nexus_prohibited: bool, pub dual_tax_residency_dispute: bool,
    pub art4_tie_breaker_resolved: bool,
}

#[inline]
pub(crate) const fn bps_valid(bps: BasisPoints) -> bool { bps <= BASIS_POINTS_ONE_HUNDRED_PCT }

#[inline]
fn mul_bps_floor(x: LeU128, bps: BasisPoints) -> Option<LeU128> {
    let d = BASIS_POINTS_ONE_HUNDRED_PCT as u128;
    let (v, b) = (x.to_u128(), bps as u128);
    (v / d).checked_mul(b)?.checked_add((v % d).checked_mul(b)? / d).map(LeU128::from_u128)
}

/// Evaluates ATO TR 2026/2 IP-royalty vs compute/carriage apportionment with DTA RWT and GST/VAT.
/// Fails closed to `BlockedSanctionsOrProliferation` with zero principal/escrow on invalid bps or overflow.
pub fn evaluate_tr_2026_2_settlement(
    royalty_ip_units: LeU128, non_royalty_carriage_units: LeU128, dta: &DoubleTaxAgreementRate,
    b2b_reverse_charge: bool, instrument_merkle_root: [u8; 32], effective_tai64n_epoch: u64,
) -> SemanticInstrumentSettlementPlan {
    let pair = SemanticInstrumentSettlementPlan::pack_jurisdiction_pair(dta.source_iso3166, dta.residence_iso3166);
    let fail = || SemanticInstrumentSettlementPlan::blocked_fail_closed(instrument_merkle_root, pair, effective_tai64n_epoch);
    if !bps_valid(dta.royalty_cap_bps) || !bps_valid(dta.non_royalty_rwt_bps) || !bps_valid(dta.indirect_tax_b2c_bps) {
        return fail();
    }
    let domestic = dta.source_iso3166 == dta.residence_iso3166;
    let rwt_bps = if domestic { 0 } else { dta.effective_royalty_bps() };
    let carr_rwt_bps = if domestic { 0 } else { dta.non_royalty_rwt_bps };
    let indirect_bps = if b2b_reverse_charge { 0 } else { dta.indirect_tax_b2c_bps };

    let (Some(ip_rwt), Some(carr_rwt), Some(gross)) = (
        royalty_ip_units.mul_bps_round_half_up(rwt_bps),
        non_royalty_carriage_units.mul_bps_round_half_up(carr_rwt_bps),
        royalty_ip_units.checked_add(non_royalty_carriage_units),
    ) else { return fail(); };
    let (Some(total_rwt), Some(indirect_tax), Some(net_ip), Some(net_carr)) = (
        ip_rwt.checked_add(carr_rwt),
        gross.mul_bps_round_half_up(indirect_bps),
        royalty_ip_units.checked_sub(ip_rwt),
        non_royalty_carriage_units.checked_sub(carr_rwt),
    ) else { return fail(); };
    if gross.checked_add(indirect_tax).is_none() { return fail(); }

    SemanticInstrumentSettlementPlan {
        verdict: JurisdictionalVerdict::Permitted, reserved_flags: [0u8; 3],
        applied_withholding_bps_u16: rwt_bps as u16, applied_indirect_tax_bps_u16: indirect_bps as u16,
        instrument_merkle_root, net_principal_micro_units: net_ip, non_royalty_carriage_units: net_carr,
        tax_escrow_withholding_units: total_rwt, tax_escrow_indirect_units: indirect_tax,
        coarse_jurisdiction_pair: pair, reserved_tail_pad: 0, effective_tai64n_epoch,
    }
}

/// Evaluates concurrent direct-beneficiary look-through splits with zero cascading withholding.
/// Enforces exact `10_000` bps sum via `checked_add` and assigns rounding residual to index `0`.
pub fn evaluate_look_through_splits(
    payer_iso3166: u16, ip_royalty_pool: LeU128,
    beneficiaries: &[LookThroughBeneficiary], out: &mut [LookThroughSplit],
) -> Result<usize, TaxError> {
    if beneficiaries.is_empty() { return Err(TaxError::EmptyBeneficiaries); }
    if beneficiaries.len() > MAX_LOOK_THROUGH_BENEFICIARIES || out.len() < beneficiaries.len() {
        return Err(TaxError::TooManyBeneficiaries);
    }
    let mut bps_sum = 0u32;
    for b in beneficiaries {
        if !bps_valid(b.share_bps) || (b.has_treaty && !bps_valid(b.treaty_royalty_cap_bps)) {
            return Err(TaxError::InvalidBasisPoints);
        }
        bps_sum = bps_sum.checked_add(b.share_bps).ok_or(TaxError::ArithmeticOverflow)?;
    }
    if bps_sum != BASIS_POINTS_ONE_HUNDRED_PCT {
        return Err(TaxError::BeneficiarySplitSumMismatch { got: bps_sum });
    }
    let mut slices = [LeU128::ZERO; MAX_LOOK_THROUGH_BENEFICIARIES];
    let mut tail_sum = LeU128::ZERO;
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
/// When `broker_gst_registered_domestic` is `true`, principal GST taxes `net_proceeds` so `broker_fee`
/// is never double-taxed alongside `broker_gst_escrow`.
pub fn evaluate_dual_leg_brokered_settlement(
    agreed_gross_ex_gst: LeU128, broker_commission_bps: BasisPoints, ip_share_bps: BasisPoints,
    rwt_bps: BasisPoints, gst_bps: BasisPoints, broker_gst_registered_domestic: bool,
) -> Result<DualLegBrokerTaxResult, TaxError> {
    if !bps_valid(broker_commission_bps) || !bps_valid(ip_share_bps) || !bps_valid(rwt_bps) || !bps_valid(gst_bps) {
        return Err(TaxError::InvalidBasisPoints);
    }
    let broker_fee = agreed_gross_ex_gst.mul_bps_round_half_up(broker_commission_bps).ok_or(TaxError::ArithmeticOverflow)?;
    let net_proceeds = agreed_gross_ex_gst.checked_sub(broker_fee).ok_or(TaxError::ArithmeticOverflow)?;
    let ip_recoupment_leg = net_proceeds.mul_bps_round_half_up(ip_share_bps).ok_or(TaxError::ArithmeticOverflow)?;
    let non_royalty_compute_leg = net_proceeds.checked_sub(ip_recoupment_leg).ok_or(TaxError::ArithmeticOverflow)?;
    let principal_rwt_escrow = ip_recoupment_leg.mul_bps_round_half_up(rwt_bps).ok_or(TaxError::ArithmeticOverflow)?;
    let principal_gst_base = if broker_gst_registered_domestic { net_proceeds } else { agreed_gross_ex_gst };
    let principal_gst_escrow = principal_gst_base.mul_bps_round_half_up(gst_bps).ok_or(TaxError::ArithmeticOverflow)?;
    let broker_gst_escrow = if broker_gst_registered_domestic {
        broker_fee.mul_bps_round_half_up(gst_bps).ok_or(TaxError::ArithmeticOverflow)?
    } else { LeU128::ZERO };
    let total_gst = principal_gst_escrow.checked_add(broker_gst_escrow).ok_or(TaxError::ArithmeticOverflow)?;
    let total_branch4_escrow = principal_rwt_escrow.checked_add(total_gst).ok_or(TaxError::ArithmeticOverflow)?;
    let net_distributable_post_rwt = net_proceeds.checked_sub(principal_rwt_escrow).ok_or(TaxError::ArithmeticOverflow)?;
    let (primary_author_payout, core_q42_payout, coop_reserve_payout) =
        compute_70_20_10_split_u128(net_distributable_post_rwt).ok_or(TaxError::ArithmeticOverflow)?;
    let total_buyer_cash_outlay = agreed_gross_ex_gst.checked_add(total_gst).ok_or(TaxError::ArithmeticOverflow)?;
    let uses = broker_fee.checked_add(total_branch4_escrow)
        .and_then(|v| v.checked_add(primary_author_payout))
        .and_then(|v| v.checked_add(core_q42_payout))
        .and_then(|v| v.checked_add(coop_reserve_payout))
        .ok_or(TaxError::ArithmeticOverflow)?;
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
    if input.is_humanitarian_basic_needs && input.unscr_2664_or_2761_protected {
        return JurisdictionalVerdict::PermittedUnderHumanitarianCarveOut;
    }
    let blocking_clash = input.has_secondary_sanctions_conflict && input.has_blocking_statute_conflict;
    if input.primary_nexus_prohibited && !blocking_clash {
        return JurisdictionalVerdict::BlockedSanctionsOrProliferation;
    }
    if blocking_clash || (input.dual_tax_residency_dispute && !input.art4_tie_breaker_resolved) {
        return JurisdictionalVerdict::QuarantineDisputeEscrow;
    }
    JurisdictionalVerdict::Permitted
}

/// Classifies a semantic token or settlement event under OECD CARF / Australian DCRR / CRS rules.
pub const fn classify_carf_dcrr(
    is_transferable_payment_or_investment: bool, is_closed_loop_utility: bool,
    is_fiat_emoney_or_cbdc: bool, via_regulated_rcasp: bool,
) -> CarfDcrrPosture {
    if !is_transferable_payment_or_investment { return CarfDcrrPosture::NonTransferableProvenanceRecord; }
    if is_closed_loop_utility { return CarfDcrrPosture::ClosedLoopUtilityAllocation; }
    if is_fiat_emoney_or_cbdc { return CarfDcrrPosture::RoutedUnderCrs; }
    if via_regulated_rcasp { CarfDcrrPosture::ReportableSettlementExchangeEvent } else { CarfDcrrPosture::PeerTransferNoRcasp }
}

/// Returns `true` when `epoch` falls on or after the 1 July 2027 DCRR commencement date.
#[inline] pub const fn is_dcrr_active(epoch: u64) -> bool { epoch >= DCRR_EFFECTIVE_EPOCH }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet3_exact_dual_leg_and_domestic_broker_no_double_gst() {
        let off = evaluate_dual_leg_brokered_settlement(LeU128::from_u64(3_586_965), 150, 4_000, 1_000, 1_000, false).unwrap();
        assert_eq!((off.broker_fee.to_u128(), off.net_proceeds.to_u128()), (53_804, 3_533_161));
        assert_eq!((off.ip_recoupment_leg.to_u128(), off.non_royalty_compute_leg.to_u128()), (1_413_264, 2_119_897));
        assert_eq!((off.principal_rwt_escrow.to_u128(), off.principal_gst_escrow.to_u128(), off.broker_gst_escrow.to_u128()), (141_326, 358_697, 0));
        assert_eq!((off.total_branch4_escrow.to_u128(), off.net_distributable_post_rwt.to_u128(), off.total_buyer_cash_outlay.to_u128()), (500_023, 3_391_835, 3_945_662));
        assert_eq!((off.primary_author_payout.to_u128(), off.core_q42_payout.to_u128(), off.coop_reserve_payout.to_u128()), (2_374_285, 678_367, 339_183));
        assert_eq!(off.reconciliation_variance, LeU128::ZERO);

        let dom = evaluate_dual_leg_brokered_settlement(LeU128::from_u64(3_586_965), 150, 4_000, 1_000, 1_000, true).unwrap();
        assert_eq!((dom.principal_gst_escrow.to_u128(), dom.broker_gst_escrow.to_u128()), (353_316, 5_380));
        assert_eq!((dom.total_branch4_escrow.to_u128(), dom.total_buyer_cash_outlay.to_u128()), (500_022, 3_945_661));
        assert_eq!(dom.reconciliation_variance, LeU128::ZERO);
    }

    #[test]
    fn twenty_five_multi_jurisdiction_vectors() {
        let vecs: [(u16, u16, bool, u32, u32, bool, u64, u64, u64, u64); 25] = [
            (36, 36, true, 0, 1000, false, 100_000, 50_000, 0, 15_000), (36, 36, true, 1000, 1000, true, 100_000, 50_000, 0, 0),
            (36, 840, true, 500, 1000, true, 200_000, 100_000, 10_000, 0), (36, 840, true, 500, 1000, false, 200_000, 100_000, 10_000, 30_000),
            (36, 826, true, 500, 2000, false, 100_000, 0, 5_000, 20_000), (36, 372, true, 1000, 2300, false, 100_000, 50_000, 10_000, 34_500),
            (36, 702, true, 1000, 900, false, 100_000, 100_000, 10_000, 18_000), (36, 276, true, 500, 1900, true, 120_000, 80_000, 6_000, 0),
            (36, 276, true, 500, 1900, false, 120_000, 80_000, 6_000, 38_000), (36, 392, true, 500, 1000, false, 400_000, 600_000, 20_000, 100_000),
            (36, 554, true, 500, 1500, false, 80_000, 20_000, 4_000, 15_000), (36, 124, true, 1000, 500, false, 50_000, 50_000, 5_000, 5_000),
            (36, 356, true, 1500, 1800, false, 100_000, 0, 15_000, 18_000), (36, 250, true, 500, 2000, true, 250_000, 750_000, 12_500, 0),
            (36, 528, true, 1000, 2100, false, 300_000, 200_000, 30_000, 105_000), (36, 756, true, 500, 810, false, 100_000, 100_000, 5_000, 16_200),
            (36, 410, true, 1500, 1000, false, 60_000, 40_000, 9_000, 10_000), (36, 999, false, 0, 1000, false, 100_000, 50_000, 30_000, 15_000),
            (36, 999, false, 500, 0, true, 1_000_000, 0, 300_000, 0), (36, 840, true, 1000, 1000, false, 0, 500_000, 0, 50_000),
            (36, 840, true, 1000, 1000, false, 15, 0, 2, 2), (36, 840, true, 1000, 1000, false, 14, 0, 1, 1),
            (36, 372, true, 1000, 2300, false, 0, 0, 0, 0), (36, 246, true, 0, 2550, false, 100_000, 0, 0, 25_500),
            (36, 840, true, 1000, 1000, true, 1_413_264, 2_119_897, 141_326, 0),
        ];
        for (src, dst, treaty, cap, gst, b2b, ip, carr, exp_rwt, exp_gst) in vecs {
            let dta = DoubleTaxAgreementRate { source_iso3166: src, residence_iso3166: dst, royalty_cap_bps: cap, non_royalty_rwt_bps: 0, indirect_tax_b2c_bps: gst, has_treaty: treaty };
            let plan = evaluate_tr_2026_2_settlement(LeU128::from_u64(ip), LeU128::from_u64(carr), &dta, b2b, [0x42u8; 32], 1_780_000_000);
            assert_eq!((plan.verdict, plan.tax_escrow_withholding_units.to_u128(), plan.tax_escrow_indirect_units.to_u128()), (JurisdictionalVerdict::Permitted, exp_rwt as u128, exp_gst as u128));
            assert_eq!(plan.net_principal_micro_units.checked_add(plan.non_royalty_carriage_units).unwrap().checked_add(plan.tax_escrow_withholding_units).unwrap().to_u128(), (ip + carr) as u128);
            assert_eq!((plan.origin_iso3166(), plan.destination_iso3166()), (src, dst));
        }
    }

    #[test]
    fn overflow_fails_closed_and_look_through_rounding_residual() {
        let dta = DoubleTaxAgreementRate { source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1000, non_royalty_rwt_bps: 0, indirect_tax_b2c_bps: 1000, has_treaty: true };
        let ovf = evaluate_tr_2026_2_settlement(LeU128::from_u128(u128::MAX), LeU128::from_u64(1), &dta, false, [0xAAu8; 32], 1_780_000_000);
        assert_eq!(ovf.verdict, JurisdictionalVerdict::BlockedSanctionsOrProliferation);
        assert_eq!((ovf.net_principal_micro_units, ovf.tax_escrow_withholding_units, ovf.tax_escrow_indirect_units), (LeU128::ZERO, LeU128::ZERO, LeU128::ZERO));
        assert_eq!((ovf.applied_withholding_bps(), ovf.applied_indirect_tax_bps()), (0, 0));

        let bens = [
            LookThroughBeneficiary { beneficiary_id: [1u8; 32], residence_iso3166: 840, share_bps: 3_334, treaty_royalty_cap_bps: 500, has_treaty: true },
            LookThroughBeneficiary { beneficiary_id: [2u8; 32], residence_iso3166: 372, share_bps: 3_333, treaty_royalty_cap_bps: 1_000, has_treaty: true },
            LookThroughBeneficiary { beneficiary_id: [3u8; 32], residence_iso3166: 999, share_bps: 3_333, treaty_royalty_cap_bps: 0, has_treaty: false },
        ];
        let mut out = [LookThroughSplit::default(); 3];
        assert_eq!(evaluate_look_through_splits(36, LeU128::from_u64(100), &bens, &mut out), Ok(3));
        assert_eq!((out[0].gross_slice.to_u128(), out[1].gross_slice.to_u128(), out[2].gross_slice.to_u128()), (34, 33, 33));
        assert_eq!((out[0].rwt_bps, out[1].rwt_bps, out[2].rwt_bps), (500, 1_000, 3_000));
        let edge = [
            LookThroughBeneficiary { beneficiary_id: [1u8; 32], residence_iso3166: 36, share_bps: 0, treaty_royalty_cap_bps: 0, has_treaty: true },
            LookThroughBeneficiary { beneficiary_id: [2u8; 32], residence_iso3166: 36, share_bps: 5_000, treaty_royalty_cap_bps: 0, has_treaty: true },
            LookThroughBeneficiary { beneficiary_id: [3u8; 32], residence_iso3166: 36, share_bps: 5_000, treaty_royalty_cap_bps: 0, has_treaty: true },
        ];
        assert_eq!(evaluate_look_through_splits(36, LeU128::from_u64(1), &edge, &mut out), Ok(3));
        assert_eq!((out[0].gross_slice.to_u128(), out[1].gross_slice.to_u128(), out[2].gross_slice.to_u128()), (1, 0, 0));
        let mut bad = bens; bad[2].share_bps = 3_334;
        assert_eq!(evaluate_look_through_splits(36, LeU128::from_u64(100), &bad, &mut out), Err(TaxError::BeneficiarySplitSumMismatch { got: 10_001 }));
    }

    #[test]
    fn deontic_lattice_and_carf_dcrr_classifications() {
        let base = ConflictOfLawsInput {
            is_humanitarian_basic_needs: false, unscr_2664_or_2761_protected: false,
            has_secondary_sanctions_conflict: false, has_blocking_statute_conflict: false,
            primary_nexus_prohibited: false, dual_tax_residency_dispute: false, art4_tie_breaker_resolved: false,
        };
        assert_eq!(resolve_conflict_of_laws_lattice(base), JurisdictionalVerdict::Permitted);
        assert_eq!(resolve_conflict_of_laws_lattice(ConflictOfLawsInput { is_humanitarian_basic_needs: true, unscr_2664_or_2761_protected: true, primary_nexus_prohibited: true, ..base }), JurisdictionalVerdict::PermittedUnderHumanitarianCarveOut);
        assert_eq!(resolve_conflict_of_laws_lattice(ConflictOfLawsInput { primary_nexus_prohibited: true, ..base }), JurisdictionalVerdict::BlockedSanctionsOrProliferation);
        assert_eq!(resolve_conflict_of_laws_lattice(ConflictOfLawsInput { primary_nexus_prohibited: true, has_secondary_sanctions_conflict: true, has_blocking_statute_conflict: true, ..base }), JurisdictionalVerdict::QuarantineDisputeEscrow);
        assert_eq!(resolve_conflict_of_laws_lattice(ConflictOfLawsInput { dual_tax_residency_dispute: true, ..base }), JurisdictionalVerdict::QuarantineDisputeEscrow);
        assert_eq!(resolve_conflict_of_laws_lattice(ConflictOfLawsInput { dual_tax_residency_dispute: true, art4_tie_breaker_resolved: true, ..base }), JurisdictionalVerdict::Permitted);

        assert_eq!(classify_carf_dcrr(false, false, false, true), CarfDcrrPosture::NonTransferableProvenanceRecord);
        assert_eq!(classify_carf_dcrr(true, true, false, true), CarfDcrrPosture::ClosedLoopUtilityAllocation);
        assert_eq!(classify_carf_dcrr(true, false, true, true), CarfDcrrPosture::RoutedUnderCrs);
        assert_eq!(classify_carf_dcrr(true, false, false, true), CarfDcrrPosture::ReportableSettlementExchangeEvent);
        assert!(CarfDcrrPosture::ReportableSettlementExchangeEvent.requires_carf_report());
        assert_eq!(classify_carf_dcrr(true, false, false, false), CarfDcrrPosture::PeerTransferNoRcasp);
        assert!(!is_dcrr_active(DCRR_EFFECTIVE_EPOCH - 1));
        assert!(is_dcrr_active(DCRR_EFFECTIVE_EPOCH));
    }
}
