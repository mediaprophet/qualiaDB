// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;

#[test]
fn sheet3_exact_dual_leg_domestic_no_double_gst_and_500bps_cap() {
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

    assert_eq!(
        evaluate_dual_leg_brokered_settlement(LeU128::from_u64(100_000), 501, 4_000, 1_000, 1_000, false),
        Err(TaxError::BrokerCommissionCapExceeded { bps: 501, max_bps: 500 })
    );
}

#[test]
fn twenty_five_multi_jurisdiction_vectors_and_zero_royalty_rate_clearing() {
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
        let plan = evaluate_tr_2026_2_settlement(LeU128::from_u64(ip), LeU128::from_u64(carr), &dta, b2b, [0x42u8; 32], 1_780_000_000).unwrap();
        let exp_verdict = if exp_rwt > 0 || exp_gst > 0 { JurisdictionalVerdict::PermittedWithTaxSplit } else { JurisdictionalVerdict::Permitted };
        assert_eq!((plan.verdict, plan.tax_escrow_withholding_units.to_u128(), plan.tax_escrow_indirect_units.to_u128()), (exp_verdict, exp_rwt as u128, exp_gst as u128));
        if ip == 0 {
            assert_eq!(plan.applied_withholding_bps_u16, 0);
        }
        assert_eq!(plan.net_principal_micro_units.checked_add(plan.non_royalty_carriage_units).unwrap().checked_add(plan.tax_escrow_withholding_units).unwrap().to_u128(), (ip + carr) as u128);
    }
}

#[test]
fn overflow_returns_tax_error_and_all_7_verdicts_roundtrip() {
    let dta = DoubleTaxAgreementRate { source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1000, non_royalty_rwt_bps: 0, indirect_tax_b2c_bps: 1000, has_treaty: true };
    assert_eq!(
        evaluate_tr_2026_2_settlement(LeU128::from_u128(u128::MAX), LeU128::from_u64(1), &dta, false, [0xAAu8; 32], 1_780_000_000),
        Err(TaxError::ArithmeticOverflow)
    );
    let zero_iso = DoubleTaxAgreementRate { source_iso3166: 0, ..dta };
    assert_eq!(evaluate_tr_2026_2_settlement(LeU128::from_u64(10), LeU128::ZERO, &zero_iso, false, [1; 32], 10), Err(TaxError::InvalidJurisdictionCode));

    for v in [
        JurisdictionalVerdict::Permitted,
        JurisdictionalVerdict::PermittedWithTaxSplit,
        JurisdictionalVerdict::PermittedUnderHumanitarianCarveOut,
        JurisdictionalVerdict::BlockedSanctionsOrProliferation,
        JurisdictionalVerdict::BlockedMissingStatutoryPermit,
        JurisdictionalVerdict::BlockedCustodialResidency,
        JurisdictionalVerdict::QuarantineDisputeEscrow,
    ] {
        assert_eq!(JurisdictionalVerdict::from_u8(v.as_u8()), Some(v));
    }
    let base = ConflictOfLawsInput {
        is_humanitarian_basic_needs: false, unscr_2664_or_2761_protected: false,
        has_secondary_sanctions_conflict: false, has_blocking_statute_conflict: false,
        primary_nexus_prohibited: false, autonomous_domestic_permit_missing: false,
        custodial_residency_unsatisfied: false, dual_tax_residency_dispute: false, art4_tie_breaker_resolved: false,
    };
    assert_eq!(resolve_conflict_of_laws_lattice(ConflictOfLawsInput { autonomous_domestic_permit_missing: true, is_humanitarian_basic_needs: true, unscr_2664_or_2761_protected: true, ..base }), JurisdictionalVerdict::BlockedMissingStatutoryPermit);
    assert_eq!(resolve_conflict_of_laws_lattice(ConflictOfLawsInput { custodial_residency_unsatisfied: true, ..base }), JurisdictionalVerdict::BlockedCustodialResidency);
    assert_eq!(resolve_conflict_of_laws_lattice(ConflictOfLawsInput { primary_nexus_prohibited: true, is_humanitarian_basic_needs: true, unscr_2664_or_2761_protected: true, ..base }), JurisdictionalVerdict::PermittedUnderHumanitarianCarveOut);
    assert_eq!(resolve_conflict_of_laws_lattice(ConflictOfLawsInput { dual_tax_residency_dispute: true, ..base }), JurisdictionalVerdict::QuarantineDisputeEscrow);
}

#[test]
fn look_through_rounding_and_carf_dcrr_boundaries() {
    let bens = [
        LookThroughBeneficiary { beneficiary_id: [1u8; 32], residence_iso3166: 840, share_bps: 3_334, treaty_royalty_cap_bps: 500, has_treaty: true },
        LookThroughBeneficiary { beneficiary_id: [2u8; 32], residence_iso3166: 372, share_bps: 3_333, treaty_royalty_cap_bps: 1_000, has_treaty: true },
        LookThroughBeneficiary { beneficiary_id: [3u8; 32], residence_iso3166: 999, share_bps: 3_333, treaty_royalty_cap_bps: 0, has_treaty: false },
    ];
    let mut out = [LookThroughSplit::default(); 3];
    assert_eq!(evaluate_look_through_splits(36, LeU128::from_u64(100), &bens, &mut out), Ok(3));
    assert_eq!((out[0].gross_slice.to_u128(), out[1].gross_slice.to_u128(), out[2].gross_slice.to_u128()), (34, 33, 33));
    assert!(!is_carf_active(CARF_COLLECTION_START_EPOCH - 1) && is_carf_active(CARF_COLLECTION_START_EPOCH));
    assert!(!is_dcrr_active(DCRR_EFFECTIVE_EPOCH - 1) && is_dcrr_active(DCRR_EFFECTIVE_EPOCH));
}
