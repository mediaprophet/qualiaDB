// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;
use qualia_tax::evaluate_dual_leg_brokered_settlement;
use qualia_thermodynamics::{
    compute_base_resource_floor_units, FACET_ESG_FORWARD_COMMITTED, MILLIJOULES_PER_KWH,
};
use qualia_token_media::{
    derive_inline_sdf_thumb, CrestPreset, ACCESS_FLAG_CALM_REDUCED_MOTION, CONTAINER_FORMAT_10D_V2,
};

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

fn make_crest(branch_q: u8) -> SemanticTokenCrestRef {
    let qhash = CrestPreset::EsgContributionCrystal.ontology_qhash();
    SemanticTokenCrestRef {
        token_ontology_qhash: qhash,
        crest_container_blake3: [0x5Au8; 32],
        inline_sdf_thumb_64: derive_inline_sdf_thumb(
            CrestPreset::EsgContributionCrystal,
            qhash,
            branch_q,
        ),
        container_byte_len: 256,
        container_format: CONTAINER_FORMAT_10D_V2,
        active_branch_q: branch_q,
        hardware_min_profile: 0,
        accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION,
        qdnf_locator_hint: 0x0200,
        reserved_pad: 0,
    }
}

fn make_receipt(
    tranche: TokenTranche,
    issued_epoch: u64,
    expiry_epoch: u64,
    key: &[u8; 32],
) -> DapTcpWarehouseReceipt {
    let mut r = DapTcpWarehouseReceipt {
        receipt_id: [0x31u8; 32],
        custodian_afsl_hash: [0x32u8; 32],
        underlying_asset_root: [0x33u8; 32],
        lot_units: LeU128::from_u64(5_624_000),
        issued_epoch,
        expiry_epoch,
        tranche: tranche.as_u8(),
        receipt_flags: FLAG_CUSTODY_ATTESTED,
        reserved_pad: [0u8; 6],
        attestation_mac: [0u8; 16],
    };
    seal_warehouse_receipt(&mut r, key);
    r
}

#[test]
fn tri_tranche_gate_and_sheet2_lot06_venue2_ineligible() {
    let mac_key = [0xA7u8; 32];
    let solar_lot = make_lot(
        1200,
        EnergySourceClass::CurtailedOrOffGridSolar,
        6500,
        5000,
        16,
        FACET_ESG_FORWARD_COMMITTED | FACET_TAX_ESCROW_CLEARED,
    );
    let lot_06 = make_lot(
        1800,
        EnergySourceClass::UnmatchedGridMix,
        0,
        3000,
        10,
        FACET_ESG_RETIRED | FACET_ENERGY_GC_CANCELLED,
    );
    let t3_receipt = make_receipt(TokenTranche::Tranche3ReserveCompute, 1_000, 2_000, &mac_key);

    // Tranche 1 restricted strictly to regional cooperative par clearing.
    let t1_ok = TransferGateRequest {
        tranche: TokenTranche::Tranche1WellfairCare,
        venue: VenueKind::RegionalCoopPar,
        ledger: &solar_lot,
        is_secondary_transfer: false,
        now_epoch: 1_500,
        warehouse_receipt: None,
        custodian_mac_key: None,
    };
    assert_eq!(
        evaluate_tranche_transfer(&t1_ok).unwrap().venue_valuation_units.to_u128(),
        5_624_000
    );
    for blocked_venue in [
        VenueKind::InstitutionalEsgDesk,
        VenueKind::WholesaleBankDvp,
        VenueKind::ExternalCryptoFx,
    ] {
        let req = TransferGateRequest { venue: blocked_venue, ..t1_ok };
        assert_eq!(
            evaluate_tranche_transfer(&req),
            Err(FxBridgeError::Tranche1RestrictedToRegionalCoop)
        );
    }

    // Tranche 2 enforces one-way forward-funding/retirement and blocks crypto FX / flipping.
    let t2_esg = TransferGateRequest {
        tranche: TokenTranche::Tranche2EsgEnergyLot,
        venue: VenueKind::InstitutionalEsgDesk,
        ledger: &solar_lot,
        is_secondary_transfer: false,
        now_epoch: 1_500,
        warehouse_receipt: None,
        custodian_mac_key: None,
    };
    assert_eq!(
        evaluate_tranche_transfer(&t2_esg).unwrap().venue_valuation_units.to_u128(),
        6_298_880
    );
    assert_eq!(
        evaluate_tranche_transfer(&TransferGateRequest { is_secondary_transfer: true, ..t2_esg }),
        Err(FxBridgeError::Tranche2SecondaryFlipForbidden)
    );
    assert_eq!(
        evaluate_tranche_transfer(&TransferGateRequest { venue: VenueKind::ExternalCryptoFx, ..t2_esg }),
        Err(FxBridgeError::Tranche2ExternalCryptoFxForbidden)
    );
    assert_eq!(
        evaluate_tranche_transfer(&TransferGateRequest { ledger: &lot_06, ..t2_esg }),
        Err(FxBridgeError::Thermodynamics(
            ThermodynamicsError::IneligibleEnergySourceForEsgDesk
        ))
    );

    // Tranche 3 enables FX & wholesale DvP strictly with a verified DapTcpWarehouseReceipt.
    let t3_fx_missing = TransferGateRequest {
        tranche: TokenTranche::Tranche3ReserveCompute,
        venue: VenueKind::ExternalCryptoFx,
        ledger: &lot_06,
        is_secondary_transfer: true,
        now_epoch: 1_500,
        warehouse_receipt: None,
        custodian_mac_key: Some(&mac_key),
    };
    assert_eq!(
        evaluate_tranche_transfer(&t3_fx_missing),
        Err(FxBridgeError::MissingWarehouseReceipt)
    );
    let t3_fx_ok = TransferGateRequest {
        warehouse_receipt: Some(&t3_receipt),
        ..t3_fx_missing
    };
    let decision = evaluate_tranche_transfer(&t3_fx_ok).unwrap();
    assert!(decision.receipt_verified);
    assert_eq!(decision.venue_valuation_units.to_u128(), 9_959_760);
    assert_eq!(
        evaluate_tranche_transfer(&TransferGateRequest {
            custodian_mac_key: None,
            ..t3_fx_ok
        }),
        Err(FxBridgeError::MissingCustodianMacKey)
    );
}

#[test]
fn lot06_and_renewable_selective_facet_unbundling_sets_matted_relief() {
    let mut lot = make_lot(
        1800,
        EnergySourceClass::TimeMatchedGridRenewable,
        6500,
        3000,
        10,
        FACET_ESG_FORWARD_COMMITTED | FACET_TAX_ESCROW_CLEARED,
    );
    let original_id = lot.microledger_id;
    let mut crest = make_crest(1);

    let esg_req = TransferGateRequest {
        tranche: TokenTranche::Tranche2EsgEnergyLot,
        venue: VenueKind::InstitutionalEsgDesk,
        ledger: &lot,
        is_secondary_transfer: false,
        now_epoch: 1_500,
        warehouse_receipt: None,
        custodian_mac_key: None,
    };
    assert!(evaluate_tranche_transfer(&esg_req).is_ok());

    let rec = unbundle_retired_esg_facet(&mut lot, &mut crest).unwrap();
    assert_eq!(rec.previous_microledger_id, original_id);
    assert_eq!(lot.parent_accumulator_root, original_id);
    assert_eq!(lot.microledger_id, compute_microledger_id(&lot));
    assert_eq!(lot.facet_status_mask & FACET_ESG_STATE_MASK, FACET_ESG_RETIRED);
    assert_eq!(lot.facet_status_mask & FACET_ENERGY_GC_MASK, FACET_ENERGY_GC_CANCELLED);
    assert_eq!(lot.facet_status_mask & FACET_TAX_ESCROW_CLEARED, FACET_TAX_ESCROW_CLEARED);
    assert_eq!(crest.active_branch_q, CREST_BRANCH_MATTED_RELIEF);
    assert_eq!(rec.updated_branch_q, 3);

    // Secondary ESG desk must reject the unbundled lot to prevent double-counting.
    let retired_esg_req = TransferGateRequest {
        tranche: TokenTranche::Tranche2EsgEnergyLot,
        venue: VenueKind::InstitutionalEsgDesk,
        ledger: &lot,
        is_secondary_transfer: false,
        now_epoch: 1_500,
        warehouse_receipt: None,
        custodian_mac_key: None,
    };
    assert_eq!(
        evaluate_tranche_transfer(&retired_esg_req),
        Err(FxBridgeError::Thermodynamics(ThermodynamicsError::RetiredEsgFacet))
    );
    assert_eq!(
        unbundle_retired_esg_facet(&mut lot, &mut crest),
        Err(FxBridgeError::EsgFacetAlreadyRetired)
    );
    // Physical floor remains intact for regional clearing.
    let par_req = TransferGateRequest {
        tranche: TokenTranche::Tranche3ReserveCompute,
        venue: VenueKind::RegionalCoopPar,
        ledger: &lot,
        is_secondary_transfer: true,
        now_epoch: 1_500,
        warehouse_receipt: None,
        custodian_mac_key: None,
    };
    assert!(evaluate_tranche_transfer(&par_req).is_ok());
}

#[test]
fn warehouse_receipt_rejects_future_epoch_expiry_unattested_and_bad_mac() {
    let key = [0x44u8; 32];
    let wrong_key = [0x45u8; 32];
    let receipt = make_receipt(TokenTranche::Tranche3ReserveCompute, 2_000, 3_000, &key);

    assert!(verify_warehouse_receipt(&receipt, TokenTranche::Tranche3ReserveCompute, 2_000, &key).is_ok());
    assert!(verify_warehouse_receipt(&receipt, TokenTranche::Tranche3ReserveCompute, 3_000, &key).is_ok());
    assert_eq!(
        verify_warehouse_receipt(&receipt, TokenTranche::Tranche3ReserveCompute, 1_999, &key),
        Err(FxBridgeError::ReceiptFromFutureEpoch {
            issued_epoch: 2_000,
            now_epoch: 1_999
        })
    );
    assert_eq!(
        verify_warehouse_receipt(&receipt, TokenTranche::Tranche3ReserveCompute, 3_001, &key),
        Err(FxBridgeError::ReceiptExpired {
            expiry_epoch: 3_000,
            now_epoch: 3_001
        })
    );
    assert_eq!(
        verify_warehouse_receipt(&receipt, TokenTranche::Tranche3ReserveCompute, 2_500, &wrong_key),
        Err(FxBridgeError::InvalidReceiptMac)
    );
    assert_eq!(
        verify_warehouse_receipt(&receipt, TokenTranche::Tranche2EsgEnergyLot, 2_500, &key),
        Err(FxBridgeError::TrancheMismatch { expected: 2, got: 3 })
    );

    let mut unattested = receipt;
    unattested.receipt_flags = 0;
    seal_warehouse_receipt(&mut unattested, &key);
    assert_eq!(
        verify_warehouse_receipt(&unattested, TokenTranche::Tranche3ReserveCompute, 2_500, &key),
        Err(FxBridgeError::CustodyNotAttested)
    );

    let mut bad_pad = receipt;
    bad_pad.reserved_pad[5] = 0x01;
    assert_eq!(
        verify_warehouse_receipt(&bad_pad, TokenTranche::Tranche3ReserveCompute, 2_500, &key),
        Err(FxBridgeError::NonZeroPadding)
    );
}

#[test]
fn iso20022_dvp_lock_verifies_sheet3_offshore_and_domestic_tax_splits() {
    let offshore =
        evaluate_dual_leg_brokered_settlement(LeU128::from_u64(3_586_965), 150, 4_000, 1_000, 1_000, false)
            .unwrap();
    let lock_off = Iso20022DvpLock {
        pacs008_msg_digest: [0x12u8; 32],
        camt054_msg_digest: [0x34u8; 32],
        settlement_rail_mode: SettlementRailMode::AtomicDvpDepositTokenOrCbdc.as_u8(),
        lock_flags: DVP_REQUIRED_ATOMIC_FLAGS,
        reserved_pad: [0u8; 6],
        gross_ex_gst: offshore.agreed_gross_ex_gst,
        principal_gst_escrow: offshore.principal_gst_escrow,
        broker_gst_escrow: offshore.broker_gst_escrow,
        buyer_cash_outlay: offshore.total_buyer_cash_outlay,
        settled_epoch: 1_798_761_600,
    };
    assert!(verify_brokered_tax_dvp_lock(&lock_off, &offshore).is_ok());

    let domestic =
        evaluate_dual_leg_brokered_settlement(LeU128::from_u64(3_586_965), 150, 4_000, 1_000, 1_000, true)
            .unwrap();
    let lock_dom = Iso20022DvpLock {
        settlement_rail_mode: SettlementRailMode::NonCustodialBrokeredDvp.as_u8(),
        principal_gst_escrow: domestic.principal_gst_escrow,
        broker_gst_escrow: domestic.broker_gst_escrow,
        buyer_cash_outlay: domestic.total_buyer_cash_outlay,
        ..lock_off
    };
    assert!(verify_brokered_tax_dvp_lock(&lock_dom, &domestic).is_ok());

    let mut bad_cash = lock_off;
    bad_cash.buyer_cash_outlay = LeU128::from_u64(3_945_661);
    assert_eq!(
        verify_brokered_tax_dvp_lock(&bad_cash, &offshore),
        Err(FxBridgeError::DvpCashOutlayMismatch {
            expected: LeU128::from_u64(3_945_662),
            got: LeU128::from_u64(3_945_661),
        })
    );
    let bad_rail = Iso20022DvpLock {
        settlement_rail_mode: SettlementRailMode::CooperativeFiatReserve.as_u8(),
        ..lock_off
    };
    assert_eq!(
        verify_brokered_tax_dvp_lock(&bad_rail, &offshore),
        Err(FxBridgeError::InvalidSettlementRailForDvp(2))
    );
    let zero_pacs = Iso20022DvpLock { pacs008_msg_digest: [0u8; 32], ..lock_off };
    assert_eq!(
        verify_brokered_tax_dvp_lock(&zero_pacs, &offshore),
        Err(FxBridgeError::EmptyDvpMessageDigest)
    );
    let dup_digest = Iso20022DvpLock { camt054_msg_digest: lock_off.pacs008_msg_digest, ..lock_off };
    assert_eq!(
        verify_brokered_tax_dvp_lock(&dup_digest, &offshore),
        Err(FxBridgeError::DuplicateDvpMessageDigest)
    );
    let half_lock = Iso20022DvpLock { lock_flags: DVP_FLAG_PACS008_ACCEPTED, ..lock_off };
    assert_eq!(
        verify_brokered_tax_dvp_lock(&half_lock, &offshore),
        Err(FxBridgeError::IncompleteDvpConfirmation)
    );
}
