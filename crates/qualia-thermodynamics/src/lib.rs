// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

#![no_std]
#![forbid(unsafe_code)]

use core::fmt;
use core::mem::{align_of, offset_of, size_of};
pub use qualia_vault::LeU128;

pub const BASIS_POINTS_ONE_HUNDRED_PCT: u32 = 10_000;
pub const MILLIJOULES_PER_KWH: u64 = 3_600_000_000;
pub const UNITS_PER_AUD: u128 = 10_000;
pub const NANO_AUD_PER_AUD: u128 = 1_000_000_000;
pub const STORAGE_BANDWIDTH_WEAR_UNITS_PER_BATCH: u128 = 4;
pub const HUMAN_LIVING_FLOOR_UNITS_PER_HR: u128 = 345_000;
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

pub const DEFAULT_ML_DSA_65_VERIFY_MJ: u64 = 1;
pub const DEFAULT_M31_512_TILE_MJ: u64 = 18;
pub const DEFAULT_STARK_FOLD_MJ: u64 = 12;
pub const DEFAULT_NVME_4K_WRITE_MJ: u64 = 2;
pub const DEFAULT_QUIC_KIB_CARRIAGE_MJ: u64 = 1;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EnergySourceClass {
    CurtailedOrOffGridSolar = 0x01,
    TimeMatchedGridRenewable = 0x02,
    MicrogridBatteryStorage = 0x03,
    UnmatchedGridMix = 0x04,
}

impl EnergySourceClass {
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            0x01 => Some(Self::CurtailedOrOffGridSolar),
            0x02 => Some(Self::TimeMatchedGridRenewable),
            0x03 => Some(Self::MicrogridBatteryStorage),
            0x04 => Some(Self::UnmatchedGridMix),
            _ => None,
        }
    }

    /// Base electricity rate in 1e-4 AUD per kWh (1 AUD = 10_000 units).
    pub const fn base_rate_units_per_kwh(self) -> u64 {
        match self {
            Self::CurtailedOrOffGridSolar => 200,
            Self::TimeMatchedGridRenewable => 1_100,
            Self::MicrogridBatteryStorage => 1_600,
            Self::UnmatchedGridMix => 3_200,
        }
    }

    /// Base electricity rate in 1e-9 AUD (nano-AUD) per kWh.
    pub const fn base_rate_nano_aud_per_kwh(self) -> u64 {
        self.base_rate_units_per_kwh() * 100_000
    }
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

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PowerTelemetrySource {
    Rapl = 0x01,
    Hwmon = 0x02,
    MpptBms12V = 0x03,
    DcShunt48V = 0x04,
    InstructionFallback = 0x05,
}

pub trait AnvilPowerTelemetry {
    fn telemetry_source(&self) -> PowerTelemetrySource;
    fn read_expended_millijoules(&self) -> Option<u64>;
    fn read_exergy_recovered_bps(&self) -> u16;
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DeterministicInstructionEstimator {
    pub ml_dsa_verifies: u64,
    pub m31_512_tiles: u64,
    pub stark_folds: u64,
    pub nvme_4k_writes: u64,
    pub quic_kib: u64,
    pub exergy_recovered_bps: u16,
}

impl AnvilPowerTelemetry for DeterministicInstructionEstimator {
    fn telemetry_source(&self) -> PowerTelemetrySource { PowerTelemetrySource::InstructionFallback }
    fn read_expended_millijoules(&self) -> Option<u64> {
        Some(
            self.ml_dsa_verifies.saturating_mul(DEFAULT_ML_DSA_65_VERIFY_MJ)
                .saturating_add(self.m31_512_tiles.saturating_mul(DEFAULT_M31_512_TILE_MJ))
                .saturating_add(self.stark_folds.saturating_mul(DEFAULT_STARK_FOLD_MJ))
                .saturating_add(self.nvme_4k_writes.saturating_mul(DEFAULT_NVME_4K_WRITE_MJ))
                .saturating_add(self.quic_kib.saturating_mul(DEFAULT_QUIC_KIB_CARRIAGE_MJ)),
        )
    }
    fn read_exergy_recovered_bps(&self) -> u16 { self.exergy_recovered_bps.min(BASIS_POINTS_ONE_HUNDRED_PCT as u16) }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ThermodynamicsError {
    InvalidEnergySourceClass,
    InvalidExergyBps,
    InvalidSplitBps,
    ArithmeticOverflow,
    BelowResourceFloor { agreed_units: u128, floor_units: u128 },
    BioregionMismatch,
    OntologyMismatch,
    IneligibleEnergySourceForEsgDesk,
    RetiredEsgFacet,
    CancelledEnergyGcFacet,
}

/// 160-byte Zero-Copy Per-Transaction Semantic & Thermodynamic Microledger (wasm32 / x86_64 / aarch64 uniform).
#[repr(C, align(8))]
#[derive(Copy, Clone, PartialEq, Eq)]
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

impl fmt::Debug for TransactionMicroLedger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TransactionMicroLedger")
            .field("expended_millijoules", &self.expended_millijoules)
            .field("energy_source_class", &self.energy_source_class)
            .field("facet_status_mask", &self.facet_status_mask)
            .field("base_resource_floor_units", &u128::from_le_bytes(self.base_resource_floor_units.0))
            .finish()
    }
}

const _: () = {
    assert!(size_of::<TransactionMicroLedger>() == 160 && align_of::<TransactionMicroLedger>() == 8);
    assert!(offset_of!(TransactionMicroLedger, microledger_id) == 0);
    assert!(offset_of!(TransactionMicroLedger, parent_accumulator_root) == 32);
    assert!(offset_of!(TransactionMicroLedger, expended_millijoules) == 64);
    assert!(offset_of!(TransactionMicroLedger, exergy_recovered_bps) == 72);
    assert!(offset_of!(TransactionMicroLedger, energy_source_class) == 74);
    assert!(offset_of!(TransactionMicroLedger, facet_status_mask) == 75);
    assert!(offset_of!(TransactionMicroLedger, coarse_bioregion_cb_usri) == 76);
    assert!(offset_of!(TransactionMicroLedger, base_resource_floor_units) == 80);
    assert!(offset_of!(TransactionMicroLedger, nominal_utility_units) == 96);
    assert!(offset_of!(TransactionMicroLedger, domain_ontology_qhash) == 112);
    assert!(offset_of!(TransactionMicroLedger, granular_cert_blake3) == 120);
    assert!(offset_of!(TransactionMicroLedger, attestation_epoch_tai64n) == 152);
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

pub fn compute_base_resource_floor_units(
    expended_millijoules: u64,
    exergy_recovered_bps: u16,
    energy_source_class: EnergySourceClass,
    tx_batch_count: u64,
    vital_work_hours: u64,
) -> Result<u128, ThermodynamicsError> {
    if exergy_recovered_bps > BASIS_POINTS_ONE_HUNDRED_PCT as u16 { return Err(ThermodynamicsError::InvalidExergyBps); }
    let net_bps = (BASIS_POINTS_ONE_HUNDRED_PCT - exergy_recovered_bps as u32) as u128;
    let denom = (MILLIJOULES_PER_KWH as u128) * (BASIS_POINTS_ONE_HUNDRED_PCT as u128);
    let energy = (expended_millijoules as u128)
        .checked_mul(energy_source_class.base_rate_units_per_kwh() as u128)
        .and_then(|v| v.checked_mul(net_bps)).ok_or(ThermodynamicsError::ArithmeticOverflow)? / denom;
    let wear = (tx_batch_count as u128).checked_mul(STORAGE_BANDWIDTH_WEAR_UNITS_PER_BATCH).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let living = (vital_work_hours as u128).checked_mul(HUMAN_LIVING_FLOOR_UNITS_PER_HR).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    energy.checked_add(wear).and_then(|v| v.checked_add(living)).ok_or(ThermodynamicsError::ArithmeticOverflow)
}

pub fn compute_screening_campaign_energy_floor(
    ticket_count: u64,
    energy_source_class: EnergySourceClass,
    exergy_recovered_bps: u16,
) -> Result<ScreeningCampaignEnergyFloor, ThermodynamicsError> {
    if exergy_recovered_bps > BASIS_POINTS_ONE_HUNDRED_PCT as u16 { return Err(ThermodynamicsError::InvalidExergyBps); }
    let expended_millijoules = ticket_count.checked_mul(POUW_TICKET_MILLIJOULES).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let energy_micro_kwh = ticket_count.checked_mul(POUW_TICKET_MICRO_KWH).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let net_bps = (BASIS_POINTS_ONE_HUNDRED_PCT - exergy_recovered_bps as u32) as u128;
    let denom = (MILLIJOULES_PER_KWH as u128) * (BASIS_POINTS_ONE_HUNDRED_PCT as u128);
    let energy_cost_nano_aud = (expended_millijoules as u128)
        .checked_mul(energy_source_class.base_rate_nano_aud_per_kwh() as u128)
        .and_then(|v| v.checked_mul(net_bps)).ok_or(ThermodynamicsError::ArithmeticOverflow)? / denom;
    let base_floor_units_1e4_aud = compute_base_resource_floor_units(expended_millijoules, exergy_recovered_bps, energy_source_class, 0, 0)?;
    Ok(ScreeningCampaignEnergyFloor { ticket_count, expended_millijoules, energy_micro_kwh, exergy_recovered_bps, energy_source_class, energy_cost_nano_aud, base_floor_units_1e4_aud })
}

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

pub fn verify_resource_floor(ledger: &TransactionMicroLedger, agreed_units: u128) -> Result<(), ThermodynamicsError> {
    if EnergySourceClass::from_u8(ledger.energy_source_class).is_none() { return Err(ThermodynamicsError::InvalidEnergySourceClass); }
    if ledger.exergy_recovered_bps > BASIS_POINTS_ONE_HUNDRED_PCT as u16 { return Err(ThermodynamicsError::InvalidExergyBps); }
    let floor_units = u128::from_le_bytes(ledger.base_resource_floor_units.0);
    if agreed_units < floor_units { return Err(ThermodynamicsError::BelowResourceFloor { agreed_units, floor_units }); }
    Ok(())
}

pub fn split_microledger(parent: &TransactionMicroLedger, left_share_bps: u16) -> Result<(TransactionMicroLedger, TransactionMicroLedger), ThermodynamicsError> {
    if EnergySourceClass::from_u8(parent.energy_source_class).is_none() { return Err(ThermodynamicsError::InvalidEnergySourceClass); }
    if parent.exergy_recovered_bps > BASIS_POINTS_ONE_HUNDRED_PCT as u16 { return Err(ThermodynamicsError::InvalidExergyBps); }
    if left_share_bps > BASIS_POINTS_ONE_HUNDRED_PCT as u16 { return Err(ThermodynamicsError::InvalidSplitBps); }
    let (bps, total) = (left_share_bps as u128, BASIS_POINTS_ONE_HUNDRED_PCT as u128);
    let left_mj = ((parent.expended_millijoules as u128) * bps / total) as u64;
    let p_floor = u128::from_le_bytes(parent.base_resource_floor_units.0);
    let left_floor = p_floor.checked_mul(bps).ok_or(ThermodynamicsError::ArithmeticOverflow)? / total;
    let p_nom = u128::from_le_bytes(parent.nominal_utility_units.0);
    let left_nom = p_nom.checked_mul(bps).ok_or(ThermodynamicsError::ArithmeticOverflow)? / total;

    let (mut left, mut right) = (*parent, *parent);
    left.parent_accumulator_root = parent.microledger_id;
    left.expended_millijoules = left_mj;
    left.base_resource_floor_units = LeU128(left_floor.to_le_bytes());
    left.nominal_utility_units = LeU128(left_nom.to_le_bytes());
    left.microledger_id = compute_microledger_id(&left);

    right.parent_accumulator_root = parent.microledger_id;
    right.expended_millijoules = parent.expended_millijoules - left_mj;
    right.base_resource_floor_units = LeU128((p_floor - left_floor).to_le_bytes());
    right.nominal_utility_units = LeU128((p_nom - left_nom).to_le_bytes());
    right.microledger_id = compute_microledger_id(&right);
    Ok((left, right))
}

pub fn fold_microledgers(a: &TransactionMicroLedger, b: &TransactionMicroLedger) -> Result<TransactionMicroLedger, ThermodynamicsError> {
    if EnergySourceClass::from_u8(a.energy_source_class).is_none() || EnergySourceClass::from_u8(b.energy_source_class).is_none() {
        return Err(ThermodynamicsError::InvalidEnergySourceClass);
    }
    if a.exergy_recovered_bps > BASIS_POINTS_ONE_HUNDRED_PCT as u16 || b.exergy_recovered_bps > BASIS_POINTS_ONE_HUNDRED_PCT as u16 {
        return Err(ThermodynamicsError::InvalidExergyBps);
    }
    if a.coarse_bioregion_cb_usri != b.coarse_bioregion_cb_usri { return Err(ThermodynamicsError::BioregionMismatch); }
    if a.domain_ontology_qhash != b.domain_ontology_qhash { return Err(ThermodynamicsError::OntologyMismatch); }

    let total_mj = a.expended_millijoules.checked_add(b.expended_millijoules).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let exergy_bps = if a.exergy_recovered_bps == b.exergy_recovered_bps { a.exergy_recovered_bps }
        else if total_mj == 0 { a.exergy_recovered_bps.min(b.exergy_recovered_bps) }
        else { (((a.expended_millijoules as u128) * (a.exergy_recovered_bps as u128) + (b.expended_millijoules as u128) * (b.exergy_recovered_bps as u128)) / (total_mj as u128)) as u16 };
    let sum_floor = u128::from_le_bytes(a.base_resource_floor_units.0).checked_add(u128::from_le_bytes(b.base_resource_floor_units.0)).ok_or(ThermodynamicsError::ArithmeticOverflow)?;
    let sum_nom = u128::from_le_bytes(a.nominal_utility_units.0).checked_add(u128::from_le_bytes(b.nominal_utility_units.0)).ok_or(ThermodynamicsError::ArithmeticOverflow)?;

    let mut acc_h = blake3::Hasher::new();
    acc_h.update(b"qualia:microledger:fold:v1");
    acc_h.update(&a.microledger_id);
    acc_h.update(&b.microledger_id);

    let granular_cert_blake3 = if a.granular_cert_blake3 == b.granular_cert_blake3 { a.granular_cert_blake3 } else {
        let mut g = blake3::Hasher::new();
        g.update(b"qualia:gc:fold:v1");
        g.update(&a.granular_cert_blake3);
        g.update(&b.granular_cert_blake3);
        *g.finalize().as_bytes()
    };
    let facet_mask = (a.facet_status_mask & FACET_ESG_STATE_MASK).max(b.facet_status_mask & FACET_ESG_STATE_MASK)
        | (a.facet_status_mask & FACET_ENERGY_GC_MASK).max(b.facet_status_mask & FACET_ENERGY_GC_MASK)
        | ((a.facet_status_mask & b.facet_status_mask) & FACET_TAX_ESCROW_CLEARED);

    let mut folded = TransactionMicroLedger {
        microledger_id: [0u8; 32], parent_accumulator_root: *acc_h.finalize().as_bytes(),
        expended_millijoules: total_mj, exergy_recovered_bps: exergy_bps,
        energy_source_class: a.energy_source_class.max(b.energy_source_class), facet_status_mask: facet_mask,
        coarse_bioregion_cb_usri: a.coarse_bioregion_cb_usri,
        base_resource_floor_units: LeU128(sum_floor.to_le_bytes()), nominal_utility_units: LeU128(sum_nom.to_le_bytes()),
        domain_ontology_qhash: a.domain_ontology_qhash, granular_cert_blake3,
        attestation_epoch_tai64n: a.attestation_epoch_tai64n.max(b.attestation_epoch_tai64n),
    };
    folded.microledger_id = compute_microledger_id(&folded);
    Ok(folded)
}

pub fn evaluate_venue_valuation(ledger: &TransactionMicroLedger, venue: ClearingVenue) -> Result<u128, ThermodynamicsError> {
    let source = EnergySourceClass::from_u8(ledger.energy_source_class).ok_or(ThermodynamicsError::InvalidEnergySourceClass)?;
    if ledger.exergy_recovered_bps > BASIS_POINTS_ONE_HUNDRED_PCT as u16 { return Err(ThermodynamicsError::InvalidExergyBps); }
    if venue == ClearingVenue::InstitutionalEsgDesk {
        if source == EnergySourceClass::UnmatchedGridMix { return Err(ThermodynamicsError::IneligibleEnergySourceForEsgDesk); }
        if (ledger.facet_status_mask & FACET_ESG_STATE_MASK) == FACET_ESG_RETIRED { return Err(ThermodynamicsError::RetiredEsgFacet); }
        if (ledger.facet_status_mask & FACET_ENERGY_GC_MASK) == FACET_ENERGY_GC_CANCELLED { return Err(ThermodynamicsError::CancelledEnergyGcFacet); }
    }
    let floor = u128::from_le_bytes(ledger.base_resource_floor_units.0);
    Ok(floor.checked_mul(venue.valuation_multiplier_bps() as u128).ok_or(ThermodynamicsError::ArithmeticOverflow)? / (BASIS_POINTS_ONE_HUNDRED_PCT as u128))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_lot(kwh: u64, src: EnergySourceClass, exergy: u16, batches: u64, hrs: u64, mask: u8) -> TransactionMicroLedger {
        let mj = kwh * MILLIJOULES_PER_KWH;
        let floor = compute_base_resource_floor_units(mj, exergy, src, batches, hrs).unwrap();
        let mut l = TransactionMicroLedger {
            microledger_id: [0u8; 32], parent_accumulator_root: [0x11u8; 32],
            expended_millijoules: mj, exergy_recovered_bps: exergy, energy_source_class: src as u8,
            facet_status_mask: mask, coarse_bioregion_cb_usri: 0x0042_0001,
            base_resource_floor_units: LeU128(floor.to_le_bytes()), nominal_utility_units: LeU128(floor.to_le_bytes()),
            domain_ontology_qhash: 0x9988_7766_5544_3322, granular_cert_blake3: [0x22u8; 32], attestation_epoch_tai64n: 1_798_243_200,
        };
        l.microledger_id = compute_microledger_id(&l);
        l
    }

    #[test]
    fn sheet2_six_lots_and_multi_venue_valuation() {
        let lots = [
            make_lot(1200, EnergySourceClass::CurtailedOrOffGridSolar, 6500, 5000, 16, 0),
            make_lot(2500, EnergySourceClass::TimeMatchedGridRenewable, 6500, 12000, 24, 0),
            make_lot(150, EnergySourceClass::CurtailedOrOffGridSolar, 6500, 800, 40, 0),
            make_lot(80, EnergySourceClass::MicrogridBatteryStorage, 6500, 400, 32, 0),
            make_lot(900, EnergySourceClass::TimeMatchedGridRenewable, 6500, 8500, 20, 0),
            make_lot(1800, EnergySourceClass::UnmatchedGridMix, 0, 3000, 10, FACET_ESG_RETIRED | FACET_ENERGY_GC_CANCELLED),
        ];
        let expected = [5_624_000u128, 9_290_500, 13_813_700, 11_086_400, 7_280_500, 9_222_000];
        let (mut tot_floor, mut tot_esg, mut tot_dvp, mut tot_fx) = (0u128, 0u128, 0u128, 0u128);
        for (lot, &exp) in lots.iter().zip(expected.iter()) {
            let floor = u128::from_le_bytes(lot.base_resource_floor_units.0);
            assert_eq!(floor, exp);
            assert!(verify_resource_floor(lot, floor).is_ok() && verify_resource_floor(lot, floor - 1).is_err());
            assert_eq!(evaluate_venue_valuation(lot, ClearingVenue::RegionalCoopPar), Ok(exp));
            tot_floor += floor;
            tot_dvp += evaluate_venue_valuation(lot, ClearingVenue::WholesaleBankDvp).unwrap();
            tot_fx += evaluate_venue_valuation(lot, ClearingVenue::ExternalCryptoFxSwap).unwrap();
            if lot.energy_source_class != EnergySourceClass::UnmatchedGridMix as u8 {
                tot_esg += evaluate_venue_valuation(lot, ClearingVenue::InstitutionalEsgDesk).unwrap();
            }
        }
        assert_eq!((tot_floor, tot_esg, tot_dvp, tot_fx), (56_317_100, 52_746_512, 59_132_955, 60_822_468));
        assert_eq!(evaluate_venue_valuation(&lots[5], ClearingVenue::InstitutionalEsgDesk), Err(ThermodynamicsError::IneligibleEnergySourceForEsgDesk));
        let mut retired = lots[0];
        retired.facet_status_mask = FACET_ESG_RETIRED;
        assert_eq!(evaluate_venue_valuation(&retired, ClearingVenue::InstitutionalEsgDesk), Err(ThermodynamicsError::RetiredEsgFacet));
    }

    #[test]
    fn split_fold_1000_hops_and_metadata_validation() {
        let root = make_lot(2500, EnergySourceClass::TimeMatchedGridRenewable, 6500, 12000, 24, 0);
        let (mut cur, mut acc): (TransactionMicroLedger, Option<TransactionMicroLedger>) = (root, None);
        for hop in 0..1000u16 {
            let (left, right) = split_microledger(&cur, 3_000 + (hop % 4_000)).unwrap();
            acc = Some(match acc { None => right, Some(a) => fold_microledgers(&a, &right).unwrap() });
            cur = left;
        }
        let folded = fold_microledgers(&cur, &acc.unwrap()).unwrap();
        assert_eq!((folded.expended_millijoules, folded.base_resource_floor_units, folded.nominal_utility_units),
            (root.expended_millijoules, root.base_resource_floor_units, root.nominal_utility_units));
        let mut bad_class = root; bad_class.energy_source_class = 0x05;
        assert_eq!(fold_microledgers(&root, &bad_class), Err(ThermodynamicsError::InvalidEnergySourceClass));
        let mut bad_region = root; bad_region.coarse_bioregion_cb_usri ^= 1;
        assert_eq!(fold_microledgers(&root, &bad_region), Err(ThermodynamicsError::BioregionMismatch));
        let mut bad_onto = root; bad_onto.domain_ontology_qhash ^= 1;
        assert_eq!(fold_microledgers(&root, &bad_onto), Err(ThermodynamicsError::OntologyMismatch));
    }

    #[test]
    fn sheet5_zinc_10m_screening_campaign_and_telemetry() {
        let cases = [
            (500_000u64, EnergySourceClass::CurtailedOrOffGridSolar, 6500u16, 62_500_000u64, 437_500_000u128),
            (500_000, EnergySourceClass::TimeMatchedGridRenewable, 6500, 62_500_000, 2_406_250_000),
            (500_000, EnergySourceClass::UnmatchedGridMix, 0, 62_500_000, 20_000_000_000),
            (22_938, EnergySourceClass::CurtailedOrOffGridSolar, 6500, 2_867_250, 20_070_750),
            (22_938, EnergySourceClass::TimeMatchedGridRenewable, 6500, 2_867_250, 110_389_125),
            (22_938, EnergySourceClass::UnmatchedGridMix, 0, 2_867_250, 917_520_000),
        ];
        for &(tickets, src, exergy, exp_ukwh, exp_nano) in &cases {
            let res = compute_screening_campaign_energy_floor(tickets, src, exergy).unwrap();
            assert_eq!((res.energy_micro_kwh, res.energy_cost_nano_aud), (exp_ukwh, exp_nano));
        }
        let est = DeterministicInstructionEstimator { ml_dsa_verifies: 10, m31_512_tiles: 2, stark_folds: 1, nvme_4k_writes: 4, quic_kib: 8, exergy_recovered_bps: 6500 };
        assert_eq!((est.telemetry_source(), est.read_expended_millijoules(), est.read_exergy_recovered_bps()), (PowerTelemetrySource::InstructionFallback, Some(74), 6500));
    }
}
