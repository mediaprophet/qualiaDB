// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` thermodynamic metering, EnergyTag GC v2 provenance, 65C exergy floor math,
//! and 160-byte `TransactionMicroLedger` splitting, folding, and multi-venue valuation.

#![no_std]
#![forbid(unsafe_code)]

use core::mem::{align_of, offset_of, size_of};

pub use anvil_core::power::{
    AnvilPowerTelemetry, DeterministicInstructionEstimator, EnergySourceClass,
    PowerTelemetrySource,
};
use qualia_vault::ct_eq_32;
pub use qualia_vault::LeU128;

pub const BASIS_POINTS_ONE_HUNDRED_PCT: u32 = 10_000;
pub const MILLIJOULES_PER_KWH: u64 = 3_600_000_000;
pub const UNITS_PER_AUD: u128 = 10_000;
pub const NANO_AUD_PER_AUD: u128 = 1_000_000_000;
pub const STORAGE_BANDWIDTH_WEAR_UNITS_PER_BATCH: u128 = 4;
pub const HUMAN_LIVING_FLOOR_UNITS_PER_HR: u128 = 345_000;
pub const MAX_DAILY_LIVING_WORK_MINUTES: u64 = 600;
pub const MAX_DAILY_LIVING_FLOOR_UNITS: u128 = 3_450_000;
pub const POUW_TICKET_MILLIJOULES: u64 = 450_000;
pub const POUW_TICKET_MICRO_KWH: u64 = 125;

pub const FACET_ESG_STATE_MASK: u8 = 0x03;
pub const FACET_ESG_AVAILABLE: u8 = 0x00;
pub const FACET_ESG_FORWARD_COMMITTED: u8 = 0x01;
pub const FACET_ESG_RETIRED: u8 = 0x02;
pub const FACET_ENERGY_GC_MASK: u8 = 0x0C;
pub const FACET_ENERGY_GC_AVAILABLE: u8 = 0x00;
pub const FACET_ENERGY_GC_CANCELLED: u8 = 0x04;
pub const FACET_TAX_ESCROW_CLEARED: u8 = 0x10;

/// Base electricity rate in `1e-4` AUD per kWh (`1 AUD = 10_000` units).
#[inline]
pub const fn base_rate_units_per_kwh(class: EnergySourceClass) -> u64 {
    match class {
        EnergySourceClass::CurtailedOrOffGridSolar => 200,
        EnergySourceClass::TimeMatchedGridRenewable => 1_100,
        EnergySourceClass::MicrogridBatteryStorage => 1_600,
        EnergySourceClass::UnmatchedGridMix => 3_200,
    }
}

/// Base electricity rate in `1e-9` AUD (nano-AUD) per kWh.
#[inline]
pub const fn base_rate_nano_aud_per_kwh(class: EnergySourceClass) -> u64 {
    base_rate_units_per_kwh(class) * 100_000
}

#[inline]
const fn div_ceil_u128(num: u128, den: u128) -> Result<u128, ThermodynamicsError> {
    if den == 0 { Err(ThermodynamicsError::ArithmeticOverflow) }
    else if num == 0 { Ok(0) }
    else { Ok(((num - 1) / den) + 1) }
}

#[inline]
const fn mul_bps_floor_u128(value: u128, bps: u32) -> Result<u128, ThermodynamicsError> {
    let (d, b) = (BASIS_POINTS_ONE_HUNDRED_PCT as u128, bps as u128);
    let main = match (value / d).checked_mul(b) { Some(v) => v, None => return Err(ThermodynamicsError::ArithmeticOverflow) };
    match main.checked_add(((value % d) * b) / d) { Some(v) => Ok(v), None => Err(ThermodynamicsError::ArithmeticOverflow) }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ClearingVenue {
    RegionalCoopPar = 0x01,
    InstitutionalEsgDesk = 0x02,
    WholesaleBankDvp = 0x03,
    ExternalCryptoFxSwap = 0x04,
}

impl ClearingVenue {
    pub const fn valuation_multiplier_bps(self) -> u32 {
        match self {
            Self::RegionalCoopPar => 10_000,
            Self::InstitutionalEsgDesk => 11_200,
            Self::WholesaleBankDvp => 10_500,
            Self::ExternalCryptoFxSwap => 10_800,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ThermodynamicsError {
    InvalidEnergySourceClass,
    InvalidExergyBps,
    UnmatchedGridMixExergyForbidden,
    MissingGranularCertificate,
    MicroledgerIdMismatch,
    InvalidSplitBps,
    VitalWorkMinutesExceeded,
    ArithmeticOverflow,
    BelowResourceFloor { agreed_units: u128, floor_units: u128 },
    NominalBelowResourceFloor { nominal_units: u128, floor_units: u128 },
    BioregionMismatch,
    OntologyMismatch,
    IneligibleEnergySourceForEsgDesk,
    ForwardCommittedEsgFacet,
    RetiredEsgFacet,
    CancelledEnergyGcFacet,
}

/// 160-byte zero-copy per-transaction semantic and thermodynamic microledger (`wasm32`/`x86_64`/`aarch64`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TransactionMicroLedger {
    pub microledger_id: [u8; 32],
    pub parent_accumulator_root: [u8; 32],
    pub expended_millijoules: u64,
    pub exergy_recovered_bps: u16,
    pub energy_source_class: u8,
    pub facet_status_mask: u8,
    pub coarse_bioregion_cb_usri: u32,
    pub base_resource_floor_units: LeU128,
    pub nominal_utility_units: LeU128,
    pub domain_ontology_qhash: u64,
    pub granular_cert_blake3: [u8; 32],
    pub attestation_epoch_tai64n: u64,
}

const _: () = {
    assert!(size_of::<TransactionMicroLedger>() == 160 && align_of::<TransactionMicroLedger>() == 8);
    assert!(offset_of!(TransactionMicroLedger, microledger_id) == 0 && offset_of!(TransactionMicroLedger, parent_accumulator_root) == 32);
    assert!(offset_of!(TransactionMicroLedger, expended_millijoules) == 64 && offset_of!(TransactionMicroLedger, exergy_recovered_bps) == 72);
    assert!(offset_of!(TransactionMicroLedger, energy_source_class) == 74 && offset_of!(TransactionMicroLedger, facet_status_mask) == 75);
    assert!(offset_of!(TransactionMicroLedger, coarse_bioregion_cb_usri) == 76 && offset_of!(TransactionMicroLedger, base_resource_floor_units) == 80);
    assert!(offset_of!(TransactionMicroLedger, nominal_utility_units) == 96 && offset_of!(TransactionMicroLedger, domain_ontology_qhash) == 112);
    assert!(offset_of!(TransactionMicroLedger, granular_cert_blake3) == 120 && offset_of!(TransactionMicroLedger, attestation_epoch_tai64n) == 152);
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ScreeningCampaignEnergyFloor {
    pub ticket_count: u64,
    pub expended_millijoules: u64,
    pub energy_micro_kwh: u64,
    pub exergy_recovered_bps: u16,
    pub energy_source_class: EnergySourceClass,
    pub energy_cost_nano_aud: u128,
    pub base_floor_units_1e4_aud: u128,
}

fn validate_source_and_exergy(class_raw: u8, exergy_bps: u16) -> Result<EnergySourceClass, ThermodynamicsError> {
    let source = EnergySourceClass::from_u8(class_raw).ok_or(ThermodynamicsError::InvalidEnergySourceClass)?;
    if exergy_bps > BASIS_POINTS_ONE_HUNDRED_PCT as u16 { return Err(ThermodynamicsError::InvalidExergyBps); }
    if source == EnergySourceClass::UnmatchedGridMix && exergy_bps != 0 { return Err(ThermodynamicsError::UnmatchedGridMixExergyForbidden); }
    Ok(source)
}

/// Computes the physical resource floor in `1e-4` AUD units using ceiling division so non-zero
/// energy expenditures never round down to `0`.
pub fn compute_base_resource_floor_units(
    expended_millijoules: u64, exergy_recovered_bps: u16, energy_source_class: EnergySourceClass,
    tx_batch_count: u64, vital_work_hours: u64,
) -> Result<u128, ThermodynamicsError> {
    validate_source_and_exergy(energy_source_class as u8, exergy_recovered_bps)?;
    let net_bps = (BASIS_POINTS_ONE_HUNDRED_PCT - exergy_recovered_bps as u32) as u128;
    let denom = (MILLIJOULES_PER_KWH as u128) * (BASIS_POINTS_ONE_HUNDRED_PCT as u128);
    let energy_num = (expended_millijoules as u128)
        .checked_mul(base_rate_units_per_kwh(energy_source_class) as u128)
        .and_then(|v| v.checked_mul(net_bps))
        .ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let energy = div_ceil_u128(energy_num, denom)?;
    let wear = (tx_batch_count as u128).checked_mul(STORAGE_BANDWIDTH_WEAR_UNITS_PER_BATCH).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let living = (vital_work_hours as u128).checked_mul(HUMAN_LIVING_FLOOR_UNITS_PER_HR).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    energy.checked_add(wear).and_then(|v| v.checked_add(living)).ok_or(ThermodynamicsError::ArithmeticOverflow)
}

/// Computes the physical resource floor with minute-granularity human vital work bounded by the
/// daily `600`-minute (`MAX_DAILY_LIVING_FLOOR_UNITS`) ceiling.
pub fn compute_base_resource_floor_units_minutes(
    expended_millijoules: u64, exergy_recovered_bps: u16, energy_source_class: EnergySourceClass,
    tx_batch_count: u64, vital_work_minutes: u64,
) -> Result<u128, ThermodynamicsError> {
    if vital_work_minutes > MAX_DAILY_LIVING_WORK_MINUTES { return Err(ThermodynamicsError::VitalWorkMinutesExceeded); }
    let base = compute_base_resource_floor_units(expended_millijoules, exergy_recovered_bps, energy_source_class, tx_batch_count, 0)?;
    let living_num = (vital_work_minutes as u128).checked_mul(HUMAN_LIVING_FLOOR_UNITS_PER_HR).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let living = div_ceil_u128(living_num, 60)?.min(MAX_DAILY_LIVING_FLOOR_UNITS);
    base.checked_add(living).ok_or(ThermodynamicsError::ArithmeticOverflow)
}

/// Computes screening campaign energy costs and floor using ceiling division.
pub fn compute_screening_campaign_energy_floor(
    ticket_count: u64, energy_source_class: EnergySourceClass, exergy_recovered_bps: u16,
) -> Result<ScreeningCampaignEnergyFloor, ThermodynamicsError> {
    validate_source_and_exergy(energy_source_class as u8, exergy_recovered_bps)?;
    let expended_millijoules = ticket_count.checked_mul(POUW_TICKET_MILLIJOULES).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let energy_micro_kwh = ticket_count.checked_mul(POUW_TICKET_MICRO_KWH).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let net_bps = (BASIS_POINTS_ONE_HUNDRED_PCT - exergy_recovered_bps as u32) as u128;
    let denom = (MILLIJOULES_PER_KWH as u128) * (BASIS_POINTS_ONE_HUNDRED_PCT as u128);
    let cost_num = (expended_millijoules as u128)
        .checked_mul(base_rate_nano_aud_per_kwh(energy_source_class) as u128)
        .and_then(|v| v.checked_mul(net_bps))
        .ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let energy_cost_nano_aud = div_ceil_u128(cost_num, denom)?;
    let base_floor_units_1e4_aud = compute_base_resource_floor_units(expended_millijoules, exergy_recovered_bps, energy_source_class, 0, 0)?;
    Ok(ScreeningCampaignEnergyFloor { ticket_count, expended_millijoules, energy_micro_kwh, exergy_recovered_bps, energy_source_class, energy_cost_nano_aud, base_floor_units_1e4_aud })
}

/// Computes the canonical BLAKE3 `microledger_id` binding all body fields of a [`TransactionMicroLedger`].
pub fn compute_microledger_id(ledger: &TransactionMicroLedger) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia:microledger:v1");
    h.update(&ledger.parent_accumulator_root);
    h.update(&ledger.expended_millijoules.to_le_bytes());
    h.update(&ledger.exergy_recovered_bps.to_le_bytes());
    h.update(&[ledger.energy_source_class, ledger.facet_status_mask]);
    h.update(&ledger.coarse_bioregion_cb_usri.to_le_bytes());
    h.update(&ledger.base_resource_floor_units.0);
    h.update(&ledger.nominal_utility_units.0);
    h.update(&ledger.domain_ontology_qhash.to_le_bytes());
    h.update(&ledger.granular_cert_blake3);
    h.update(&ledger.attestation_epoch_tai64n.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Verifies microledger integrity, EnergyTag GC provenance, exergy rules, ceiling physical floor,
/// `nominal_utility_units >= floor`, and `agreed_units >= floor`.
pub fn verify_resource_floor(ledger: &TransactionMicroLedger, agreed_units: u128) -> Result<(), ThermodynamicsError> {
    if !ct_eq_32(&ledger.microledger_id, &compute_microledger_id(ledger)) { return Err(ThermodynamicsError::MicroledgerIdMismatch); }
    let source = validate_source_and_exergy(ledger.energy_source_class, ledger.exergy_recovered_bps)?;
    if source != EnergySourceClass::UnmatchedGridMix && ledger.granular_cert_blake3 == [0u8; 32] {
        return Err(ThermodynamicsError::MissingGranularCertificate);
    }
    let computed_floor = compute_base_resource_floor_units(ledger.expended_millijoules, ledger.exergy_recovered_bps, source, 0, 0)?;
    let floor_units = ledger.base_resource_floor_units.to_u128();
    if floor_units < computed_floor { return Err(ThermodynamicsError::BelowResourceFloor { agreed_units: floor_units, floor_units: computed_floor }); }
    let nominal_units = ledger.nominal_utility_units.to_u128();
    if nominal_units < floor_units { return Err(ThermodynamicsError::NominalBelowResourceFloor { nominal_units, floor_units }); }
    if agreed_units < floor_units { return Err(ThermodynamicsError::BelowResourceFloor { agreed_units, floor_units }); }
    Ok(())
}

fn derive_split_gc(parent_gc: &[u8; 32], parent_id: &[u8; 32], branch_tag: u8, left_share_bps: u16) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia:gc:split:v1\0");
    h.update(&[branch_tag]);
    h.update(&left_share_bps.to_le_bytes());
    h.update(parent_id);
    h.update(parent_gc);
    *h.finalize().as_bytes()
}

/// Splits a validated [`TransactionMicroLedger`] with exact conservation and domain-separated
/// branch salts (`0x00` left, `0x01` right) so 50/50 splits never collide or double-count GCs.
pub fn split_microledger(parent: &TransactionMicroLedger, left_share_bps: u16) -> Result<(TransactionMicroLedger, TransactionMicroLedger), ThermodynamicsError> {
    if !ct_eq_32(&parent.microledger_id, &compute_microledger_id(parent)) { return Err(ThermodynamicsError::MicroledgerIdMismatch); }
    validate_source_and_exergy(parent.energy_source_class, parent.exergy_recovered_bps)?;
    if left_share_bps > BASIS_POINTS_ONE_HUNDRED_PCT as u16 { return Err(ThermodynamicsError::InvalidSplitBps); }
    let bps = left_share_bps as u32;
    let left_mj = mul_bps_floor_u128(parent.expended_millijoules as u128, bps)? as u64;
    let (p_floor, p_nom) = (parent.base_resource_floor_units.to_u128(), parent.nominal_utility_units.to_u128());
    let (left_floor, left_nom) = (mul_bps_floor_u128(p_floor, bps)?, mul_bps_floor_u128(p_nom, bps)?);

    let (mut left, mut right) = (*parent, *parent);
    left.parent_accumulator_root = parent.microledger_id;
    left.expended_millijoules = left_mj;
    left.base_resource_floor_units = LeU128::from_u128(left_floor);
    left.nominal_utility_units = LeU128::from_u128(left_nom);
    left.granular_cert_blake3 = derive_split_gc(&parent.granular_cert_blake3, &parent.microledger_id, 0x00, left_share_bps);
    left.microledger_id = compute_microledger_id(&left);

    right.parent_accumulator_root = parent.microledger_id;
    right.expended_millijoules = parent.expended_millijoules - left_mj;
    right.base_resource_floor_units = LeU128::from_u128(p_floor - left_floor);
    right.nominal_utility_units = LeU128::from_u128(p_nom - left_nom);
    right.granular_cert_blake3 = derive_split_gc(&parent.granular_cert_blake3, &parent.microledger_id, 0x01, left_share_bps);
    right.microledger_id = compute_microledger_id(&right);
    Ok((left, right))
}

/// Commutatively folds two validated microledgers from the same bioregion and ontology domain.
pub fn fold_microledgers(a: &TransactionMicroLedger, b: &TransactionMicroLedger) -> Result<TransactionMicroLedger, ThermodynamicsError> {
    if !ct_eq_32(&a.microledger_id, &compute_microledger_id(a)) || !ct_eq_32(&b.microledger_id, &compute_microledger_id(b)) {
        return Err(ThermodynamicsError::MicroledgerIdMismatch);
    }
    validate_source_and_exergy(a.energy_source_class, a.exergy_recovered_bps)?;
    validate_source_and_exergy(b.energy_source_class, b.exergy_recovered_bps)?;
    if a.coarse_bioregion_cb_usri != b.coarse_bioregion_cb_usri { return Err(ThermodynamicsError::BioregionMismatch); }
    if a.domain_ontology_qhash != b.domain_ontology_qhash { return Err(ThermodynamicsError::OntologyMismatch); }
    let (first, second) = if a.microledger_id <= b.microledger_id { (a, b) } else { (b, a) };

    let total_mj = first.expended_millijoules.checked_add(second.expended_millijoules).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let combined_class = first.energy_source_class.max(second.energy_source_class);
    let exergy_bps = if combined_class == EnergySourceClass::UnmatchedGridMix as u8 { 0 }
        else if first.exergy_recovered_bps == second.exergy_recovered_bps { first.exergy_recovered_bps }
        else if total_mj == 0 { first.exergy_recovered_bps.min(second.exergy_recovered_bps) }
        else { (((first.expended_millijoules as u128) * (first.exergy_recovered_bps as u128) + (second.expended_millijoules as u128) * (second.exergy_recovered_bps as u128)) / (total_mj as u128)) as u16 };
    let sum_floor = first.base_resource_floor_units.to_u128().checked_add(second.base_resource_floor_units.to_u128()).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let sum_nom = first.nominal_utility_units.to_u128().checked_add(second.nominal_utility_units.to_u128()).ok_or(ThermodynamicsError::ArithmeticOverflow)?;

    let mut acc_h = blake3::Hasher::new();
    acc_h.update(b"qualia:microledger:fold:v1");
    acc_h.update(&first.microledger_id);
    acc_h.update(&second.microledger_id);

    let granular_cert_blake3 = if first.granular_cert_blake3 == second.granular_cert_blake3 { first.granular_cert_blake3 } else {
        let mut g = blake3::Hasher::new();
        g.update(b"qualia:gc:fold:v1");
        g.update(&first.granular_cert_blake3);
        g.update(&second.granular_cert_blake3);
        *g.finalize().as_bytes()
    };
    let facet_mask = (first.facet_status_mask & FACET_ESG_STATE_MASK).max(second.facet_status_mask & FACET_ESG_STATE_MASK)
        | (first.facet_status_mask & FACET_ENERGY_GC_MASK).max(second.facet_status_mask & FACET_ENERGY_GC_MASK)
        | ((first.facet_status_mask & second.facet_status_mask) & FACET_TAX_ESCROW_CLEARED);

    let mut folded = TransactionMicroLedger {
        microledger_id: [0u8; 32], parent_accumulator_root: *acc_h.finalize().as_bytes(),
        expended_millijoules: total_mj, exergy_recovered_bps: exergy_bps,
        energy_source_class: combined_class, facet_status_mask: facet_mask,
        coarse_bioregion_cb_usri: first.coarse_bioregion_cb_usri,
        base_resource_floor_units: LeU128::from_u128(sum_floor), nominal_utility_units: LeU128::from_u128(sum_nom),
        domain_ontology_qhash: first.domain_ontology_qhash, granular_cert_blake3,
        attestation_epoch_tai64n: first.attestation_epoch_tai64n.max(second.attestation_epoch_tai64n),
    };
    folded.microledger_id = compute_microledger_id(&folded);
    Ok(folded)
}

/// Evaluates clearing-venue valuation with provenance, GC, and double-counting facet guards.
pub fn evaluate_venue_valuation(ledger: &TransactionMicroLedger, venue: ClearingVenue) -> Result<u128, ThermodynamicsError> {
    let source = validate_source_and_exergy(ledger.energy_source_class, ledger.exergy_recovered_bps)?;
    if source != EnergySourceClass::UnmatchedGridMix && ledger.granular_cert_blake3 == [0u8; 32] {
        return Err(ThermodynamicsError::MissingGranularCertificate);
    }
    let esg_state = ledger.facet_status_mask & FACET_ESG_STATE_MASK;
    if venue == ClearingVenue::InstitutionalEsgDesk {
        if source == EnergySourceClass::UnmatchedGridMix { return Err(ThermodynamicsError::IneligibleEnergySourceForEsgDesk); }
        if esg_state == FACET_ESG_FORWARD_COMMITTED { return Err(ThermodynamicsError::ForwardCommittedEsgFacet); }
        if (ledger.facet_status_mask & FACET_ENERGY_GC_MASK) == FACET_ENERGY_GC_CANCELLED { return Err(ThermodynamicsError::CancelledEnergyGcFacet); }
    }
    if esg_state == FACET_ESG_RETIRED { return Err(ThermodynamicsError::RetiredEsgFacet); }
    mul_bps_floor_u128(ledger.base_resource_floor_units.to_u128(), venue.valuation_multiplier_bps())
}

#[cfg(test)]
mod tests;
