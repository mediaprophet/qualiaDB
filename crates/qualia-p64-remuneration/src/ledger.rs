// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Two-phase finite recoupment ledger, replay protection, and incremental host re-forge accounting.

use qualia_thermodynamics::{
    compute_base_resource_floor_units, compute_microledger_id, verify_resource_floor,
    EnergySourceClass, TransactionMicroLedger,
};
use qualia_vault::{ct_eq_32, LeU128};

use crate::{RemunerationError, RECEIPT_FLAG_CAP_STRADDLED};

/// Finite recoupment phase enforcing automatic sunset into commons maintenance.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum RecoupmentPhase {
    ActiveRecoupment = 1,
    CommonsMaintenance = 2,
}

impl RecoupmentPhase {
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::ActiveRecoupment),
            2 => Some(Self::CommonsMaintenance),
            _ => None,
        }
    }
}

/// Configuration for initializing a [`CartridgeRecoupmentLedger`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CartridgeLedgerConfig {
    pub cartridge_sha256: [u8; 32],
    pub initial_host_backbone_sha256: [u8; 32],
    pub recoupment_cap_units: u64,
    pub thermodynamic_and_effort_floor_per_unit: LeU128,
    pub commons_maintenance_rate_per_unit: LeU128,
}

/// Replay-protection slot binding a commercial session digest to its last accepted nonce.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SessionNonceEntry {
    pub session_id: [u8; 32],
    pub last_nonce: u64,
}

impl SessionNonceEntry {
    const EMPTY: Self = Self { session_id: [0u8; 32], last_nonce: 0 };
}

/// Immutable audit record of an incremental host-backbone re-forge delta.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HostReforgeRecord {
    pub prev_host_backbone_sha256: [u8; 32],
    pub new_host_backbone_sha256: [u8; 32],
    pub energy_microledger_id: [u8; 32],
    pub reforge_energy_units: u64,
    pub validation_effort_units: u64,
    pub reforge_nonce: u64,
}

impl HostReforgeRecord {
    const EMPTY: Self = Self {
        prev_host_backbone_sha256: [0u8; 32],
        new_host_backbone_sha256: [0u8; 32],
        energy_microledger_id: [0u8; 32],
        reforge_energy_units: 0,
        validation_effort_units: 0,
        reforge_nonce: 0,
    };
}

/// Outcome returned after recording a commercial invocation in [`CartridgeRecoupmentLedger`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct InvocationAccountingResult {
    pub phase_before: RecoupmentPhase,
    pub phase_after: RecoupmentPhase,
    pub phase1_units: u64,
    pub phase2_units: u64,
    pub phase1_fee: LeU128,
    pub phase2_fee: LeU128,
    pub total_fee: LeU128,
    pub remaining_cap_units: u64,
    pub receipt_flags: u16,
}

#[inline]
const fn mul_leu128_u64(rate: LeU128, units: u64) -> Option<LeU128> {
    match rate.to_u128().checked_mul(units as u128) {
        Some(v) => Some(LeU128::from_u128(v)),
        None => None,
    }
}

/// Fixed-capacity `#![no_std]` cartridge recoupment ledger with zero heap allocation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CartridgeRecoupmentLedger<const MAX_SESSIONS: usize = 64, const MAX_REFORGES: usize = 16>
{
    cartridge_sha256: [u8; 32],
    current_host_backbone_sha256: [u8; 32],
    recoupment_cap_units: u64,
    cumulative_recouped_units: u64,
    thermodynamic_and_effort_floor_per_unit: LeU128,
    commons_maintenance_rate_per_unit: LeU128,
    phase: RecoupmentPhase,
    sessions: [SessionNonceEntry; MAX_SESSIONS],
    session_count: usize,
    reforges: [HostReforgeRecord; MAX_REFORGES],
    reforge_count: usize,
    last_reforge_nonce: u64,
}

impl<const MAX_SESSIONS: usize, const MAX_REFORGES: usize>
    CartridgeRecoupmentLedger<MAX_SESSIONS, MAX_REFORGES>
{
    /// Creates a new ledger in [`RecoupmentPhase::ActiveRecoupment`].
    pub fn new(config: CartridgeLedgerConfig) -> Result<Self, RemunerationError> {
        if config.initial_host_backbone_sha256 == [0u8; 32] {
            return Err(RemunerationError::InvalidHostBackbone);
        }
        if config.recoupment_cap_units == 0 {
            return Err(RemunerationError::ZeroRecoupmentCap);
        }
        if config
            .commons_maintenance_rate_per_unit
            .gt(config.thermodynamic_and_effort_floor_per_unit)
        {
            return Err(RemunerationError::MaintenanceRateExceedsFloor);
        }
        Ok(Self {
            cartridge_sha256: config.cartridge_sha256,
            current_host_backbone_sha256: config.initial_host_backbone_sha256,
            recoupment_cap_units: config.recoupment_cap_units,
            cumulative_recouped_units: 0,
            thermodynamic_and_effort_floor_per_unit: config.thermodynamic_and_effort_floor_per_unit,
            commons_maintenance_rate_per_unit: config.commons_maintenance_rate_per_unit,
            phase: RecoupmentPhase::ActiveRecoupment,
            sessions: [SessionNonceEntry::EMPTY; MAX_SESSIONS],
            session_count: 0,
            reforges: [HostReforgeRecord::EMPTY; MAX_REFORGES],
            reforge_count: 0,
            last_reforge_nonce: 0,
        })
    }

    #[inline]
    pub const fn cartridge_sha256(&self) -> &[u8; 32] { &self.cartridge_sha256 }
    #[inline]
    pub const fn current_host_backbone_sha256(&self) -> &[u8; 32] { &self.current_host_backbone_sha256 }
    #[inline]
    pub const fn recoupment_cap_units(&self) -> u64 { self.recoupment_cap_units }
    #[inline]
    pub const fn cumulative_recouped_units(&self) -> u64 { self.cumulative_recouped_units }
    #[inline]
    pub const fn phase(&self) -> RecoupmentPhase { self.phase }
    #[inline]
    pub fn reforge_history(&self) -> &[HostReforgeRecord] { &self.reforges[..self.reforge_count] }
    #[inline]
    pub const fn session_count(&self) -> usize { self.session_count }

    #[inline]
    pub const fn remaining_cap_units(&self) -> u64 {
        match self.phase {
            RecoupmentPhase::ActiveRecoupment => self.recoupment_cap_units.saturating_sub(self.cumulative_recouped_units),
            RecoupmentPhase::CommonsMaintenance => 0,
        }
    }

    /// Meters a commercial invocation atomically, enforcing Phase 1 rate floor, session replay
    /// protection, and exact straddling across the Phase 1 -> Phase 2 recoupment cap boundary.
    pub fn record_commercial_invocation(
        &mut self,
        session_id: [u8; 32],
        sequence_nonce: u64,
        u_p64: u64,
        u_q42: u64,
        applied_phase1_rate_per_unit: LeU128,
    ) -> Result<InvocationAccountingResult, RemunerationError> {
        let phase_before = self.phase;
        if phase_before == RecoupmentPhase::ActiveRecoupment
            && !applied_phase1_rate_per_unit.ge(self.thermodynamic_and_effort_floor_per_unit)
        {
            return Err(RemunerationError::BelowThermodynamicFloor {
                agreed: applied_phase1_rate_per_unit,
                floor: self.thermodynamic_and_effort_floor_per_unit,
            });
        }
        let session_idx = self.sessions[..self.session_count]
            .iter()
            .position(|entry| ct_eq_32(&entry.session_id, &session_id));
        if let Some(idx) = session_idx {
            let prev = self.sessions[idx].last_nonce;
            if sequence_nonce <= prev {
                return Err(RemunerationError::NonMonotonicSessionNonce { prev, next: sequence_nonce });
            }
        } else if self.session_count >= MAX_SESSIONS {
            return Err(RemunerationError::SessionCapacityFull);
        }

        let total_units = u_p64.checked_add(u_q42).ok_or(RemunerationError::ArithmeticOverflow)?;
        let (phase1_units, phase2_units, phase1_fee, phase2_fee, next_recouped, phase_after) =
            match phase_before {
                RecoupmentPhase::ActiveRecoupment => {
                    let p1 = total_units.min(self.remaining_cap_units());
                    let p2 = total_units - p1;
                    let f1 = mul_leu128_u64(applied_phase1_rate_per_unit, p1).ok_or(RemunerationError::ArithmeticOverflow)?;
                    let f2 = mul_leu128_u64(self.commons_maintenance_rate_per_unit, p2).ok_or(RemunerationError::ArithmeticOverflow)?;
                    let recouped = self.cumulative_recouped_units.checked_add(p1).ok_or(RemunerationError::ArithmeticOverflow)?;
                    let next_phase = if recouped >= self.recoupment_cap_units {
                        RecoupmentPhase::CommonsMaintenance
                    } else {
                        RecoupmentPhase::ActiveRecoupment
                    };
                    (p1, p2, f1, f2, recouped, next_phase)
                }
                RecoupmentPhase::CommonsMaintenance => {
                    let f2 = mul_leu128_u64(self.commons_maintenance_rate_per_unit, total_units)
                        .ok_or(RemunerationError::ArithmeticOverflow)?;
                    (0, total_units, LeU128::ZERO, f2, self.cumulative_recouped_units, RecoupmentPhase::CommonsMaintenance)
                }
            };
        let total_fee = phase1_fee.checked_add(phase2_fee).ok_or(RemunerationError::ArithmeticOverflow)?;

        match session_idx {
            Some(idx) => self.sessions[idx].last_nonce = sequence_nonce,
            None => {
                self.sessions[self.session_count] = SessionNonceEntry { session_id, last_nonce: sequence_nonce };
                self.session_count += 1;
            }
        }
        self.cumulative_recouped_units = next_recouped;
        self.phase = phase_after;
        let receipt_flags = if phase1_units > 0 && phase2_units > 0 { RECEIPT_FLAG_CAP_STRADDLED } else { 0 };
        Ok(InvocationAccountingResult {
            phase_before, phase_after, phase1_units, phase2_units, phase1_fee, phase2_fee,
            total_fee, remaining_cap_units: self.remaining_cap_units(), receipt_flags,
        })
    }

    /// Adds only the verified incremental host re-forge delta (`reforge_energy + validation_effort`)
    /// to `recoupment_cap_units` without resetting cumulative recoupment. Re-opens Phase 1 strictly
    /// for the incremental delta if the cartridge was previously in Phase 2.
    pub fn apply_host_reforge_delta(
        &mut self,
        new_host_backbone_sha256: [u8; 32],
        reforge_energy_units: u64,
        validation_effort_units: u64,
        reforge_nonce: u64,
        energy_receipt: &TransactionMicroLedger,
    ) -> Result<HostReforgeRecord, RemunerationError> {
        if new_host_backbone_sha256 == [0u8; 32] {
            return Err(RemunerationError::InvalidHostBackbone);
        }
        if ct_eq_32(&new_host_backbone_sha256, &self.current_host_backbone_sha256) {
            return Err(RemunerationError::SameHostBackbone);
        }
        if self.reforge_count > 0 && reforge_nonce <= self.last_reforge_nonce {
            return Err(RemunerationError::NonMonotonicReforgeNonce { prev: self.last_reforge_nonce, next: reforge_nonce });
        }
        if self.reforge_count >= MAX_REFORGES {
            return Err(RemunerationError::ReforgeCapacityFull);
        }
        let Some(source_class) = EnergySourceClass::from_u8(energy_receipt.energy_source_class) else {
            return Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt);
        };
        let Ok(expected_floor) = compute_base_resource_floor_units(
            energy_receipt.expended_millijoules,
            energy_receipt.exergy_recovered_bps,
            source_class,
            0,
            0,
        ) else {
            return Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt);
        };
        let receipt_floor = energy_receipt.base_resource_floor_units.to_u128();
        if reforge_energy_units == 0
            || receipt_floor == 0
            || receipt_floor != expected_floor
            || (reforge_energy_units as u128) != receipt_floor
            || energy_receipt.expended_millijoules == 0
            || energy_receipt.granular_cert_blake3 == [0u8; 32]
            || !ct_eq_32(&energy_receipt.microledger_id, &compute_microledger_id(energy_receipt))
            || verify_resource_floor(energy_receipt, reforge_energy_units as u128).is_err()
            || self.reforges[..self.reforge_count]
                .iter()
                .any(|r| ct_eq_32(&r.energy_microledger_id, &energy_receipt.microledger_id))
        {
            return Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt);
        }

        let delta = reforge_energy_units.checked_add(validation_effort_units).ok_or(RemunerationError::ArithmeticOverflow)?;
        let new_cap = self.recoupment_cap_units.checked_add(delta).ok_or(RemunerationError::ArithmeticOverflow)?;
        let record = HostReforgeRecord {
            prev_host_backbone_sha256: self.current_host_backbone_sha256,
            new_host_backbone_sha256,
            energy_microledger_id: energy_receipt.microledger_id,
            reforge_energy_units,
            validation_effort_units,
            reforge_nonce,
        };
        self.current_host_backbone_sha256 = new_host_backbone_sha256;
        self.recoupment_cap_units = new_cap;
        self.phase = RecoupmentPhase::ActiveRecoupment;
        self.reforges[self.reforge_count] = record;
        self.reforge_count += 1;
        self.last_reforge_nonce = reforge_nonce;
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_thermodynamics::MILLIJOULES_PER_KWH;

    fn make_energy_receipt(kwh: u64, cert: [u8; 32]) -> (TransactionMicroLedger, u128) {
        let mj = kwh * MILLIJOULES_PER_KWH;
        let floor = compute_base_resource_floor_units(
            mj, 6_500, EnergySourceClass::TimeMatchedGridRenewable, 0, 0,
        )
        .unwrap();
        let mut l = TransactionMicroLedger {
            microledger_id: [0u8; 32],
            parent_accumulator_root: [0x11u8; 32],
            expended_millijoules: mj,
            exergy_recovered_bps: 6_500,
            energy_source_class: EnergySourceClass::TimeMatchedGridRenewable as u8,
            facet_status_mask: 0,
            coarse_bioregion_cb_usri: 0x0042_0001,
            base_resource_floor_units: LeU128::from_u128(floor),
            nominal_utility_units: LeU128::from_u128(floor),
            domain_ontology_qhash: 0x55AA_1234,
            granular_cert_blake3: cert,
            attestation_epoch_tai64n: 1_800_000_000,
        };
        l.microledger_id = compute_microledger_id(&l);
        (l, floor)
    }

    #[test]
    fn phase_straddle_floor_rejection_and_replay_protection() {
        let cfg = CartridgeLedgerConfig {
            cartridge_sha256: [0xC1u8; 32],
            initial_host_backbone_sha256: [0x10u8; 32],
            recoupment_cap_units: 1_000,
            thermodynamic_and_effort_floor_per_unit: LeU128::from_u64(50),
            commons_maintenance_rate_per_unit: LeU128::from_u64(5),
        };
        let mut ledger: CartridgeRecoupmentLedger<2, 2> = CartridgeRecoupmentLedger::new(cfg).unwrap();

        assert_eq!(
            ledger.record_commercial_invocation([1u8; 32], 1, 100, 0, LeU128::from_u64(49)),
            Err(RemunerationError::BelowThermodynamicFloor {
                agreed: LeU128::from_u64(49),
                floor: LeU128::from_u64(50),
            })
        );
        assert_eq!(ledger.session_count(), 0);

        let r1 = ledger.record_commercial_invocation([1u8; 32], 1, 600, 100, LeU128::from_u64(50)).unwrap();
        assert_eq!((r1.phase1_units, r1.phase2_units, r1.total_fee.to_u128()), (700, 0, 35_000));
        assert_eq!(r1.receipt_flags, 0);
        assert_eq!(
            ledger.record_commercial_invocation([1u8; 32], 1, 10, 0, LeU128::from_u64(50)),
            Err(RemunerationError::NonMonotonicSessionNonce { prev: 1, next: 1 })
        );

        // Straddle exact 1_000 cap boundary: 300 @ 50 + 200 @ 5 = 16_000
        let r2 = ledger.record_commercial_invocation([2u8; 32], 1, 400, 100, LeU128::from_u64(50)).unwrap();
        assert_eq!((r2.phase_before, r2.phase_after), (RecoupmentPhase::ActiveRecoupment, RecoupmentPhase::CommonsMaintenance));
        assert_eq!((r2.phase1_units, r2.phase2_units, r2.phase1_fee.to_u128(), r2.phase2_fee.to_u128()), (300, 200, 15_000, 1_000));
        assert_eq!((r2.total_fee.to_u128(), r2.remaining_cap_units, r2.receipt_flags), (16_000, 0, RECEIPT_FLAG_CAP_STRADDLED));

        // Capacity fail-closed for new session
        assert_eq!(
            ledger.record_commercial_invocation([3u8; 32], 1, 1, 0, LeU128::from_u64(1)),
            Err(RemunerationError::SessionCapacityFull)
        );
        // Existing session in Phase 2 pays only maintenance rate (even if Phase 1 arg < floor)
        let r3 = ledger.record_commercial_invocation([1u8; 32], 2, 100, 0, LeU128::from_u64(0)).unwrap();
        assert_eq!((r3.phase1_units, r3.phase2_units, r3.total_fee.to_u128()), (0, 100, 500));
    }

    #[test]
    fn incremental_host_reforge_qwen4_to_gemma4_and_rejections() {
        let qwen4 = [0x40u8; 32];
        let gemma4 = [0x44u8; 32];
        let next_host = [0x48u8; 32];
        let mut ledger: CartridgeRecoupmentLedger<4, 2> = CartridgeRecoupmentLedger::new(CartridgeLedgerConfig {
            cartridge_sha256: [0xD1u8; 32],
            initial_host_backbone_sha256: qwen4,
            recoupment_cap_units: 100_000,
            thermodynamic_and_effort_floor_per_unit: LeU128::from_u64(10),
            commons_maintenance_rate_per_unit: LeU128::ZERO,
        }).unwrap();
        let hit = ledger.record_commercial_invocation([9u8; 32], 1, 100_000, 0, LeU128::from_u64(10)).unwrap();
        assert_eq!((hit.phase_after, hit.receipt_flags), (RecoupmentPhase::CommonsMaintenance, 0));

        let (receipt, floor) = make_energy_receipt(10, [0xE1u8; 32]); // floor = 3_850
        assert_eq!(ledger.apply_host_reforge_delta(qwen4, floor as u64, 100, 1, &receipt), Err(RemunerationError::SameHostBackbone));
        assert_eq!(ledger.apply_host_reforge_delta([0u8; 32], floor as u64, 100, 1, &receipt), Err(RemunerationError::InvalidHostBackbone));
        assert_eq!(ledger.apply_host_reforge_delta(gemma4, 0, 100, 1, &receipt), Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt));
        assert_eq!(ledger.apply_host_reforge_delta(gemma4, floor as u64 - 1, 100, 1, &receipt), Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt));
        let mut tampered = receipt; tampered.expended_millijoules += 1;
        assert_eq!(ledger.apply_host_reforge_delta(gemma4, floor as u64, 100, 1, &tampered), Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt));
        let (zero_cert, _) = make_energy_receipt(10, [0u8; 32]);
        assert_eq!(ledger.apply_host_reforge_delta(gemma4, floor as u64, 100, 1, &zero_cert), Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt));

        // Forged inflated floor (even with recomputed microledger_id) must be rejected.
        let mut forged = receipt;
        forged.base_resource_floor_units = LeU128::from_u128(floor + 1_000);
        forged.microledger_id = compute_microledger_id(&forged);
        assert_eq!(ledger.apply_host_reforge_delta(gemma4, (floor + 1_000) as u64, 100, 1, &forged), Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt));
        // Mismatched reforge_energy_units != base_resource_floor_units must be rejected.
        assert_eq!(ledger.apply_host_reforge_delta(gemma4, floor as u64 + 1, 100, 1, &receipt), Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt));

        // Valid Qwen4 -> Gemma 4 incremental delta: adds ONLY 3_850 + 500 = 4_350 (never resets 100_000)
        let rec = ledger.apply_host_reforge_delta(gemma4, floor as u64, 500, 1, &receipt).unwrap();
        assert_eq!((rec.prev_host_backbone_sha256, rec.new_host_backbone_sha256), (qwen4, gemma4));
        assert_eq!((ledger.recoupment_cap_units(), ledger.cumulative_recouped_units(), ledger.remaining_cap_units()), (104_350, 100_000, 4_350));
        assert_eq!(ledger.phase(), RecoupmentPhase::ActiveRecoupment);

        assert_eq!(ledger.apply_host_reforge_delta(next_host, floor as u64, 1, 1, &receipt), Err(RemunerationError::NonMonotonicReforgeNonce { prev: 1, next: 1 }));
        // Replaying the same energy_receipt microledger_id with a higher nonce must be rejected.
        assert_eq!(ledger.apply_host_reforge_delta(next_host, floor as u64, 0, 2, &receipt), Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt));
        let r_after = ledger.record_commercial_invocation([9u8; 32], 2, 5_000, 0, LeU128::from_u64(10)).unwrap();
        assert_eq!((r_after.phase1_units, r_after.phase2_units, r_after.total_fee.to_u128()), (4_350, 650, 43_500));
        assert_eq!(r_after.phase_after, RecoupmentPhase::CommonsMaintenance);
        assert_eq!(r_after.receipt_flags, RECEIPT_FLAG_CAP_STRADDLED);

        let (receipt2, floor2) = make_energy_receipt(10, [0xE2u8; 32]);
        let _ = ledger.apply_host_reforge_delta(next_host, floor2 as u64, 0, 2, &receipt2).unwrap();
        let (receipt3, floor3) = make_energy_receipt(10, [0xE3u8; 32]);
        assert_eq!(ledger.apply_host_reforge_delta([0x50u8; 32], floor3 as u64, 0, 3, &receipt3), Err(RemunerationError::ReforgeCapacityFull));
    }
}
