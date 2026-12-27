// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;
use crate::{
    issuer_pk_digest_of, SignedReforgeEnergyAttestation, SignedValidationEffortAttestation,
};
use ml_dsa::{ExpandedSigningKey, MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use qualia_thermodynamics::MILLIJOULES_PER_KWH;
use qualia_vault::{VaultBranch, VaultMasterSeed};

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

fn keypair(seed_b: u8, tag: &[u8]) -> (ExpandedSigningKey<MlDsa65>, MlDsaVerifyingKey<MlDsa65>, [u8; 32]) {
    let (sk, vk) = VaultMasterSeed::from_bytes([seed_b; 32])
        .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 7, tag);
    let pin = issuer_pk_digest_of(&vk);
    (sk, vk, pin)
}

#[test]
fn rejects_zero_cartridge_sha256_and_zero_nonces() {
    let bad_cfg = CartridgeLedgerConfig {
        cartridge_sha256: [0u8; 32],
        initial_host_backbone_sha256: [0x10u8; 32],
        pool_weights_bps: [4_000, 2_000, 1_500, 2_500],
        host_tier: ComputeWeightTier::Mid4b12b,
        domain_ontology_qhash: 0x55AA_1234,
        recoupment_cap_units: 1_000,
        thermodynamic_and_effort_floor_per_unit: LeU128::from_u64(50),
        commons_maintenance_rate_per_unit: LeU128::from_u64(5),
    };
    assert_eq!(CartridgeRecoupmentLedger::<2, 2>::new(bad_cfg), Err(RemunerationError::InvalidCartridgeDigest));

    let ok_cfg = CartridgeLedgerConfig { cartridge_sha256: [0xC1u8; 32], ..bad_cfg };
    let mut ledger = CartridgeRecoupmentLedger::<2, 2>::new(ok_cfg).unwrap();
    assert_eq!(
        ledger.record_commercial_invocation([1u8; 32], 0, 10, 0, LeU128::from_u64(50)),
        Err(RemunerationError::ZeroNonce)
    );
    let (meter_sk, meter_vk, meter_pin) = keypair(0x31, b"meter");
    let (val_sk, val_vk, val_pin) = keypair(0x32, b"val");
    let (receipt, floor) = make_energy_receipt(10, [0xE1u8; 32]);
    let e_att = SignedReforgeEnergyAttestation::sign([0xC1u8; 32], [0x44u8; 32], receipt.microledger_id, floor as u64, &meter_sk).unwrap();
    let v_att = SignedValidationEffortAttestation::sign([0xC1u8; 32], [0x44u8; 32], receipt.microledger_id, 1, 100, &val_sk).unwrap();
    let pins_m = [meter_pin];
    let pins_v = [val_pin];
    let bundle = ReforgeAttestationBundle {
        energy_attestation: &e_att, metering_authority_vk: &meter_vk, pinned_metering_pk_digests: &pins_m,
        validation_attestation: &v_att, validator_vk: &val_vk, pinned_validator_pk_digests: &pins_v,
    };
    assert_eq!(
        ledger.apply_host_reforge_delta([0x44u8; 32], floor as u64, 100, 0, &receipt, &bundle),
        Err(RemunerationError::ZeroNonce)
    );
}

#[test]
fn phase_straddle_floor_rejection_and_replay_protection() {
    let cfg = CartridgeLedgerConfig {
        cartridge_sha256: [0xC1u8; 32],
        initial_host_backbone_sha256: [0x10u8; 32],
        pool_weights_bps: [4_000, 2_000, 1_500, 2_500],
        host_tier: ComputeWeightTier::Mid4b12b,
        domain_ontology_qhash: 0x55AA_1234,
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

    let r2 = ledger.record_commercial_invocation([2u8; 32], 1, 400, 100, LeU128::from_u64(50)).unwrap();
    assert_eq!((r2.phase_before, r2.phase_after), (RecoupmentPhase::ActiveRecoupment, RecoupmentPhase::CommonsMaintenance));
    assert_eq!((r2.phase1_units, r2.phase2_units, r2.phase1_fee.to_u128(), r2.phase2_fee.to_u128()), (300, 200, 15_000, 1_000));
    assert_eq!((r2.total_fee.to_u128(), r2.remaining_cap_units, r2.receipt_flags), (16_000, 0, RECEIPT_FLAG_CAP_STRADDLED));

    assert_eq!(
        ledger.record_commercial_invocation([3u8; 32], 1, 1, 0, LeU128::from_u64(1)),
        Err(RemunerationError::SessionCapacityFull)
    );
    let r3 = ledger.record_commercial_invocation([1u8; 32], 2, 100, 0, LeU128::from_u64(0)).unwrap();
    assert_eq!((r3.phase1_units, r3.phase2_units, r3.total_fee.to_u128()), (0, 100, 500));
    assert_eq!(ledger.session_nonce(&[1u8; 32]), Some(2));
}

#[test]
fn incremental_host_reforge_qwen4_to_gemma4_and_attestation_rejections() {
    let (cart, qwen4, gemma4, next_host) = ([0xD1u8; 32], [0x40u8; 32], [0x44u8; 32], [0x48u8; 32]);
    let (meter_sk, meter_vk, meter_pin) = keypair(0x51, b"meter");
    let (val_sk, val_vk, val_pin) = keypair(0x52, b"val");
    let (_, rogue_vk, rogue_pin) = keypair(0x53, b"rogue");
    let pins_m = [meter_pin];
    let pins_v = [val_pin];
    let pins_rogue = [rogue_pin];

    let mut ledger: CartridgeRecoupmentLedger<4, 2> = CartridgeRecoupmentLedger::new(CartridgeLedgerConfig {
        cartridge_sha256: cart, initial_host_backbone_sha256: qwen4,
        pool_weights_bps: [4_000, 2_000, 1_500, 2_500],
        host_tier: ComputeWeightTier::Mid4b12b,
        domain_ontology_qhash: 0x55AA_1234,
        recoupment_cap_units: 100_000,
        thermodynamic_and_effort_floor_per_unit: LeU128::from_u64(10),
        commons_maintenance_rate_per_unit: LeU128::ZERO,
    }).unwrap();
    let hit = ledger.record_commercial_invocation([9u8; 32], 1, 100_000, 0, LeU128::from_u64(10)).unwrap();
    assert_eq!((hit.phase_after, hit.receipt_flags), (RecoupmentPhase::CommonsMaintenance, 0));

    let (receipt, floor) = make_energy_receipt(10, [0xE1u8; 32]);
    let e_att = SignedReforgeEnergyAttestation::sign(cart, gemma4, receipt.microledger_id, floor as u64, &meter_sk).unwrap();
    let v_att = SignedValidationEffortAttestation::sign(cart, gemma4, receipt.microledger_id, 1, 500, &val_sk).unwrap();
    let ok_b = ReforgeAttestationBundle {
        energy_attestation: &e_att, metering_authority_vk: &meter_vk, pinned_metering_pk_digests: &pins_m,
        validation_attestation: &v_att, validator_vk: &val_vk, pinned_validator_pk_digests: &pins_v,
    };

    assert_eq!(ledger.apply_host_reforge_delta(qwen4, floor as u64, 500, 1, &receipt, &ok_b), Err(RemunerationError::SameHostBackbone));
    assert_eq!(ledger.apply_host_reforge_delta([0u8; 32], floor as u64, 500, 1, &receipt, &ok_b), Err(RemunerationError::InvalidHostBackbone));
    assert_eq!(ledger.apply_host_reforge_delta(gemma4, floor as u64 - 1, 500, 1, &receipt, &ok_b), Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt));
    assert_eq!(ledger.apply_host_reforge_delta(gemma4, floor as u64, 501, 1, &receipt, &ok_b), Err(RemunerationError::InvalidValidationAttestation));

    let bad_meter = ReforgeAttestationBundle { metering_authority_vk: &rogue_vk, pinned_metering_pk_digests: &pins_m, ..ok_b };
    assert_eq!(ledger.apply_host_reforge_delta(gemma4, floor as u64, 500, 1, &receipt, &bad_meter), Err(RemunerationError::UntrustedMeteringAuthority));
    let bad_val = ReforgeAttestationBundle { validator_vk: &rogue_vk, pinned_validator_pk_digests: &pins_rogue, ..ok_b };
    assert_eq!(ledger.apply_host_reforge_delta(gemma4, floor as u64, 500, 1, &receipt, &bad_val), Err(RemunerationError::UntrustedValidator));
    let empty_pin = ReforgeAttestationBundle { pinned_metering_pk_digests: &[], ..ok_b };
    assert_eq!(ledger.apply_host_reforge_delta(gemma4, floor as u64, 500, 1, &receipt, &empty_pin), Err(RemunerationError::UntrustedMeteringAuthority));
    let mut wrong_cart_e = e_att;
    wrong_cart_e.cartridge_sha256 = [0xFFu8; 32];
    let bad_bind = ReforgeAttestationBundle { energy_attestation: &wrong_cart_e, ..ok_b };
    assert_eq!(ledger.apply_host_reforge_delta(gemma4, floor as u64, 500, 1, &receipt, &bad_bind), Err(RemunerationError::InvalidEnergyAttestation));

    let rec = ledger.apply_host_reforge_delta(gemma4, floor as u64, 500, 1, &receipt, &ok_b).unwrap();
    assert_eq!((rec.prev_host_backbone_sha256, rec.new_host_backbone_sha256), (qwen4, gemma4));
    assert_eq!((ledger.recoupment_cap_units(), ledger.cumulative_recouped_units(), ledger.remaining_cap_units()), (104_350, 100_000, 4_350));
    assert_eq!(ledger.phase(), RecoupmentPhase::ActiveRecoupment);

    let (receipt2, floor2) = make_energy_receipt(10, [0xE2u8; 32]);
    let e2 = SignedReforgeEnergyAttestation::sign(cart, next_host, receipt2.microledger_id, floor2 as u64, &meter_sk).unwrap();
    let v2 = SignedValidationEffortAttestation::sign(cart, next_host, receipt2.microledger_id, 2, 10, &val_sk).unwrap();
    let b2 = ReforgeAttestationBundle { energy_attestation: &e2, validation_attestation: &v2, ..ok_b };
    assert_eq!(ledger.apply_host_reforge_delta(next_host, floor2 as u64, 10, 1, &receipt2, &b2), Err(RemunerationError::NonMonotonicReforgeNonce { prev: 1, next: 1 }));
    let _ = ledger.apply_host_reforge_delta(next_host, floor2 as u64, 10, 2, &receipt2, &b2).unwrap();
    let (receipt3, floor3) = make_energy_receipt(10, [0xE3u8; 32]);
    let e3 = SignedReforgeEnergyAttestation::sign(cart, [0x50u8; 32], receipt3.microledger_id, floor3 as u64, &meter_sk).unwrap();
    let v3 = SignedValidationEffortAttestation::sign(cart, [0x50u8; 32], receipt3.microledger_id, 3, 10, &val_sk).unwrap();
    let b3 = ReforgeAttestationBundle { energy_attestation: &e3, validation_attestation: &v3, ..ok_b };
    assert_eq!(ledger.apply_host_reforge_delta([0x50u8; 32], floor3 as u64, 10, 3, &receipt3, &b3), Err(RemunerationError::ReforgeCapacityFull));
}
