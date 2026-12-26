// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;

fn make_lot(
    kwh: u64,
    src: EnergySourceClass,
    exergy: u16,
    batches: u64,
    hrs: u64,
    mask: u8,
) -> TransactionMicroLedger {
    let mj = kwh * MILLIJOULES_PER_KWH;
    let floor = compute_base_resource_floor_units(mj, exergy, src, batches, hrs).unwrap();
    let mut l = TransactionMicroLedger {
        microledger_id: [0u8; 32],
        parent_accumulator_root: [0x11u8; 32],
        expended_millijoules: mj,
        exergy_recovered_bps: exergy,
        energy_source_class: src as u8,
        facet_status_mask: mask,
        coarse_bioregion_cb_usri: 0x0042_0001,
        base_resource_floor_units: LeU128::from_u128(floor),
        nominal_utility_units: LeU128::from_u128(floor),
        domain_ontology_qhash: 0x9988_7766_5544_3322,
        granular_cert_blake3: [0x22u8; 32],
        attestation_epoch_tai64n: 1_798_243_200,
    };
    l.microledger_id = compute_microledger_id(&l);
    l
}

#[test]
fn sheet2_six_lots_venue_guards_and_pricing_helpers() {
    assert_eq!(base_rate_units_per_kwh(EnergySourceClass::CurtailedOrOffGridSolar), 200);
    assert_eq!(base_rate_nano_aud_per_kwh(EnergySourceClass::UnmatchedGridMix), 320_000_000);

    let lots = [
        make_lot(1200, EnergySourceClass::CurtailedOrOffGridSolar, 6500, 5000, 16, 0),
        make_lot(2500, EnergySourceClass::TimeMatchedGridRenewable, 6500, 12000, 24, 0),
        make_lot(150, EnergySourceClass::CurtailedOrOffGridSolar, 6500, 800, 40, 0),
        make_lot(80, EnergySourceClass::MicrogridBatteryStorage, 6500, 400, 32, 0),
        make_lot(900, EnergySourceClass::TimeMatchedGridRenewable, 6500, 8500, 20, 0),
        make_lot(1800, EnergySourceClass::UnmatchedGridMix, 0, 3000, 10, 0),
    ];
    let expected = [5_624_000u128, 9_290_500, 13_813_700, 11_086_400, 7_280_500, 9_222_000];
    let (mut tot_floor, mut tot_esg, mut tot_dvp, mut tot_fx) = (0u128, 0u128, 0u128, 0u128);
    for (lot, &exp) in lots.iter().zip(expected.iter()) {
        let floor = lot.base_resource_floor_units.to_u128();
        assert_eq!(floor, exp);
        assert!(verify_resource_floor(lot, floor).is_ok());
        assert!(verify_resource_floor(lot, floor - 1).is_err());
        assert_eq!(evaluate_venue_valuation(lot, ClearingVenue::RegionalCoopPar), Ok(exp));
        tot_floor += floor;
        tot_dvp += evaluate_venue_valuation(lot, ClearingVenue::WholesaleBankDvp).unwrap();
        tot_fx += evaluate_venue_valuation(lot, ClearingVenue::ExternalCryptoFxSwap).unwrap();
        if lot.energy_source_class != EnergySourceClass::UnmatchedGridMix as u8 {
            tot_esg += evaluate_venue_valuation(lot, ClearingVenue::InstitutionalEsgDesk).unwrap();
        }
    }
    assert_eq!((tot_floor, tot_esg, tot_dvp, tot_fx), (56_317_100, 52_746_512, 59_132_955, 60_822_468));

    let mut retired = lots[0];
    retired.facet_status_mask = FACET_ESG_RETIRED;
    retired.microledger_id = compute_microledger_id(&retired);
    for venue in [
        ClearingVenue::RegionalCoopPar,
        ClearingVenue::InstitutionalEsgDesk,
        ClearingVenue::WholesaleBankDvp,
        ClearingVenue::ExternalCryptoFxSwap,
    ] {
        assert_eq!(evaluate_venue_valuation(&retired, venue), Err(ThermodynamicsError::RetiredEsgFacet));
    }

    let mut committed = lots[0];
    committed.facet_status_mask = FACET_ESG_FORWARD_COMMITTED;
    committed.microledger_id = compute_microledger_id(&committed);
    assert_eq!(
        evaluate_venue_valuation(&committed, ClearingVenue::InstitutionalEsgDesk),
        Err(ThermodynamicsError::ForwardCommittedEsgFacet)
    );

    let mut retired_grid = lots[5];
    retired_grid.facet_status_mask = FACET_ESG_RETIRED | FACET_ENERGY_GC_CANCELLED;
    retired_grid.microledger_id = compute_microledger_id(&retired_grid);
    assert_eq!(
        evaluate_venue_valuation(&retired_grid, ClearingVenue::InstitutionalEsgDesk),
        Err(ThermodynamicsError::IneligibleEnergySourceForEsgDesk)
    );
    assert_eq!(
        evaluate_venue_valuation(&retired_grid, ClearingVenue::WholesaleBankDvp),
        Err(ThermodynamicsError::RetiredEsgFacet)
    );
}

#[test]
fn ceiling_floor_minute_cap_and_verify_invariants() {
    // Non-zero energy never rounds down to 0.
    assert_eq!(compute_base_resource_floor_units(1, 6_500, EnergySourceClass::CurtailedOrOffGridSolar, 0, 0), Ok(1));
    assert_eq!(compute_base_resource_floor_units(0, 6_500, EnergySourceClass::CurtailedOrOffGridSolar, 0, 0), Ok(0));
    assert_eq!(
        compute_base_resource_floor_units_minutes(0, 0, EnergySourceClass::CurtailedOrOffGridSolar, 0, 600),
        Ok(MAX_DAILY_LIVING_FLOOR_UNITS)
    );
    assert_eq!(
        compute_base_resource_floor_units_minutes(0, 0, EnergySourceClass::CurtailedOrOffGridSolar, 0, 601),
        Err(ThermodynamicsError::VitalWorkMinutesExceeded)
    );
    assert_eq!(
        compute_base_resource_floor_units_minutes(0, 0, EnergySourceClass::CurtailedOrOffGridSolar, 0, 1),
        Ok(5_750)
    );

    let mut missing_gc = make_lot(10, EnergySourceClass::CurtailedOrOffGridSolar, 6_500, 1, 0, 0);
    missing_gc.granular_cert_blake3 = [0u8; 32];
    missing_gc.microledger_id = compute_microledger_id(&missing_gc);
    assert_eq!(verify_resource_floor(&missing_gc, u128::MAX), Err(ThermodynamicsError::MissingGranularCertificate));
    assert_eq!(
        evaluate_venue_valuation(&missing_gc, ClearingVenue::RegionalCoopPar),
        Err(ThermodynamicsError::MissingGranularCertificate)
    );

    let mut tampered = make_lot(10, EnergySourceClass::CurtailedOrOffGridSolar, 6_500, 1, 0, 0);
    tampered.expended_millijoules += 1;
    assert_eq!(verify_resource_floor(&tampered, u128::MAX), Err(ThermodynamicsError::MicroledgerIdMismatch));

    let mut grid_exergy = make_lot(10, EnergySourceClass::UnmatchedGridMix, 0, 1, 0, 0);
    grid_exergy.exergy_recovered_bps = 100;
    grid_exergy.microledger_id = compute_microledger_id(&grid_exergy);
    assert_eq!(verify_resource_floor(&grid_exergy, u128::MAX), Err(ThermodynamicsError::UnmatchedGridMixExergyForbidden));

    let mut low_nom = make_lot(10, EnergySourceClass::CurtailedOrOffGridSolar, 6_500, 1, 0, 0);
    low_nom.nominal_utility_units = LeU128::from_u128(low_nom.base_resource_floor_units.to_u128() - 1);
    low_nom.microledger_id = compute_microledger_id(&low_nom);
    assert!(matches!(verify_resource_floor(&low_nom, u128::MAX), Err(ThermodynamicsError::NominalBelowResourceFloor { .. })));

    let mut low_floor = make_lot(10, EnergySourceClass::CurtailedOrOffGridSolar, 6_500, 0, 0, 0);
    low_floor.base_resource_floor_units = LeU128::from_u128(low_floor.base_resource_floor_units.to_u128() - 1);
    low_floor.nominal_utility_units = low_floor.base_resource_floor_units;
    low_floor.microledger_id = compute_microledger_id(&low_floor);
    assert!(matches!(verify_resource_floor(&low_floor, u128::MAX), Err(ThermodynamicsError::BelowResourceFloor { .. })));
}

#[test]
fn split_50_50_unique_gc_huge_u128_and_commutative_fold() {
    let root = make_lot(2500, EnergySourceClass::TimeMatchedGridRenewable, 6500, 12000, 24, 0);
    let (l50, r50) = split_microledger(&root, 5_000).unwrap();
    assert_ne!(l50.granular_cert_blake3, r50.granular_cert_blake3);
    assert_ne!(l50.microledger_id, r50.microledger_id);
    assert_eq!(fold_microledgers(&l50, &r50), fold_microledgers(&r50, &l50));

    // Huge u128 nominal/floor must not overflow mul_bps_floor_u128 during split.
    let mut huge = root;
    huge.base_resource_floor_units = LeU128::from_u128(u128::MAX / 2);
    huge.nominal_utility_units = LeU128::from_u128(u128::MAX);
    huge.microledger_id = compute_microledger_id(&huge);
    let (hl, hr) = split_microledger(&huge, 3_333).unwrap();
    assert_eq!(hl.base_resource_floor_units.to_u128() + hr.base_resource_floor_units.to_u128(), u128::MAX / 2);
    assert_eq!(hl.nominal_utility_units.to_u128() + hr.nominal_utility_units.to_u128(), u128::MAX);

    // Folding with UnmatchedGridMix degrades combined exergy_recovered_bps to 0.
    let grid = make_lot(100, EnergySourceClass::UnmatchedGridMix, 0, 0, 0, 0);
    let mixed_ab = fold_microledgers(&root, &grid).unwrap();
    let mixed_ba = fold_microledgers(&grid, &root).unwrap();
    assert_eq!(mixed_ab, mixed_ba);
    assert_eq!(mixed_ab.energy_source_class, EnergySourceClass::UnmatchedGridMix as u8);
    assert_eq!(mixed_ab.exergy_recovered_bps, 0);

    // 1000-hop exact conservation.
    let (mut cur, mut acc): (TransactionMicroLedger, Option<TransactionMicroLedger>) = (root, None);
    for hop in 0..1000u16 {
        let (left, right) = split_microledger(&cur, 3_000 + (hop % 4_000)).unwrap();
        acc = Some(match acc { None => right, Some(a) => fold_microledgers(&a, &right).unwrap() });
        cur = left;
    }
    let folded = fold_microledgers(&cur, &acc.unwrap()).unwrap();
    assert_eq!(
        (folded.expended_millijoules, folded.base_resource_floor_units, folded.nominal_utility_units),
        (root.expended_millijoules, root.base_resource_floor_units, root.nominal_utility_units)
    );
}

#[test]
fn sheet5_zinc_10m_screening_campaign_and_anvil_estimator() {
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
    let tiny = compute_screening_campaign_energy_floor(1, EnergySourceClass::CurtailedOrOffGridSolar, 6500).unwrap();
    assert!(tiny.energy_cost_nano_aud > 0 && tiny.base_floor_units_1e4_aud >= 1);
    let est = DeterministicInstructionEstimator::canonical();
    assert_eq!(est.estimate_m31_tile_millijoules(512, 512), 111);
}
