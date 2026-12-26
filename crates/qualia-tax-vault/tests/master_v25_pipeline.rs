// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Wave 5 master end-to-end QualiaDB v2.5 integration test covering all ABI layouts,
//! Sheets 1-5 deterministic economics, post-quantum settlement, and dynamic guild `0x000A`.

#![forbid(unsafe_code)]

use core::mem::{align_of, size_of};
use hmc_kit::{Hmc1Header, HmccChunkHeader, TenDV2Header};
use qualia_bio_pouw::{
    hdc_bind_xor, hdc_bundle_majority, hdc_hamming_distance, hdc_permute_cyclic, run_grid_docking_sls_trial,
    run_ofelimos_qubo_sls, validate_bio_job_admission, verify_bio_c_m31_tile, verify_grid_docking_witness,
    verify_qubo_sls_witness, BioDiscoveryWitness, BioError, BioKernelClass, BioPouwJobDescriptor, GridView,
    HdcSanctuaryCartridgeHeader, LigandAtomQ16, HDC_DIM_BITS, HDC_WORDS, JOB_FLAG_OPEN_MEDICINE_COMMONS,
    JOB_FLAG_ZERO_PHI_VERIFIED, MAGIC_HDC_CARTRIDGE, Q16_ONE, SDG_03_OPEN_MEDICINE_SCREENING as BIO_SDG_03,
    VINA_CHANNELS,
};
use qualia_broker::{
    compute_quote_commitment, evaluate_sealed_rfq_auction, seal_broker_quote, BidEvaluation, BrokerAgencyRole,
    BrokerError, BrokeredDealIntent, EvaluatedBid, RfqQuoteSubmission, SealedBrokerQuote,
    BROKER_AGENCY_BUYER_FIDUCIARY, BROKER_AGENCY_DISCLOSED_MATCHMAKER, BROKER_AGENCY_SELLER_FIDUCIARY,
    BROKER_AGENCY_UNDISCLOSED_DUAL, DEFAULT_CIVIC_BROKER_MAX_BPS, INTENT_FLAG_DISCLOSED_FEE_TABLE,
    INTENT_FLAG_NON_CUSTODIAL_ONLY, MAX_RFQ_BIDS, QUOTE_FLAG_SEALED_RFQ,
};
use qualia_carriage::{CarriageUnitKind, QdnfCarriageMicroTick as CarriageTick};
use qualia_cooperative_core::reserve_clearing::{
    clear_physical_par_redemption, simulate_reserve_horizon, MonthReserveInput, MonthReserveOutcome,
    PhysicalUtilityClass, ReserveStatus,
};
use qualia_esg::{
    issue_sdg3_open_medicine_lot, DualFacetVitalIssuance, EsgError, EsgRetirementState,
    Sdg3OpenMedicineLotRequest, ASSA_5000_ALIGNMENT, ISSA_5000_ALIGNMENT, REPORTING_PERIOD_FY2026_27,
    SDG_03_OPEN_MEDICINE_SCREENING, SDG_07_CLEAN_ENERGY,
};
use qualia_fx_bridge::{
    evaluate_tranche_transfer, unbundle_retired_esg_facet, verify_brokered_tax_dvp_lock,
    DapTcpWarehouseReceipt, FxBridgeError, Iso20022DvpLock, TokenTranche, TransferGateRequest, VenueKind,
    CREST_BRANCH_MATTED_RELIEF, DVP_REQUIRED_ATOMIC_FLAGS,
};
use qualia_juris::{
    build_exclusion_proof, compute_sorted_merkle_root, ibc_clearance_message, BiosecurityClearanceInput,
    IbcClearanceAttestation, JurisError, CTX_IBC_BIOSECURITY_CLEARANCE,
};
use qualia_license::{
    compute_health_commons_pharma_fee, compute_recoupment_splits, LicenseError,
    SPLIT_COOP_OR_HEALTH_RESERVE_BPS, SPLIT_CORE_OR_UPSTREAM_SOLVER_BPS, SPLIT_PRIMARY_OR_WET_LAB_BPS,
};
use qualia_pouw::{blinded_m31_gemm, compute_freivalds_transcript_root, expand_low_rank_blinding};
use qualia_pouw_guilds::{
    charter_endorsement_message, effective_guild_difficulty_scaled, select_next_guild_job,
    validate_worker_allocation, verify_v4_lrat_proof_check, GuildCharterEndorsement, GuildError,
    GuildRegistry, LratClause, LratProofStep, PouwGuildCharter, QueuedGuildJob, WorkerGuildAllocation,
    CTX_GUILD_CHARTER_ENDORSEMENT, ENERGY_FLAG_SOLAR_SURPLUS_ONLY, GUILD_CRYPTOGRAPHIC_COMMONS,
    GUILD_OPEN_MEDICINE, VERIFIER_FRI_STARK, VERIFIER_INT_SLS_TRAJECTORY, VERIFIER_LRAT_PROOF_CHECK,
};
use qualia_qdnf::{route_qdnf_uri, QdnfCarriageMicroTick as QdnfTick, QdnfRealm};
use qualia_snow::{AvalancheVertexHeader, DagConflictSet, PAYLOAD_TAX_SETTLEMENT};
use qualia_tax::{
    evaluate_dual_leg_brokered_settlement, evaluate_tr_2026_2_settlement, DoubleTaxAgreementRate,
    JurisdictionalVerdict, SemanticInstrumentSettlementPlan,
};
use qualia_tax_vault::{
    build_fiscal_seal_tier_a_10d, mint_fiscal_seal_hmc, ql42_anchor_digest, seal_state_from_escrow,
    settlement_plan_from_dual_leg, verify_fiscal_seal_transition, Branch4FiscalEscrowVault, EscrowState,
    FiscalSealMintInput, FiscalSealState, RemittanceEndpoint, SettlementOutputSplit, TaxEscrowAdjustment,
    TaxEscrowInstruction, QL42_OP_RETURN_LEN,
};
use qualia_thermodynamics::{
    compute_base_resource_floor_units, compute_microledger_id, compute_screening_campaign_energy_floor,
    evaluate_venue_valuation, verify_resource_floor, ClearingVenue, EnergySourceClass, ThermodynamicsError,
    TransactionMicroLedger, FACET_ENERGY_GC_CANCELLED, FACET_ENERGY_GC_MASK, FACET_ESG_FORWARD_COMMITTED,
    FACET_ESG_RETIRED, FACET_ESG_STATE_MASK, FACET_TAX_ESCROW_CLEARED, HUMAN_LIVING_FLOOR_UNITS_PER_HR,
    MAX_DAILY_LIVING_FLOOR_UNITS, MILLIJOULES_PER_KWH,
};
use qualia_token_media::{
    derive_inline_sdf_thumb, verify_anchor128, Anchor128, AnchorDomain, AnchorError,
    CommonsTokenRegistryEntry, CrestPreset, SemanticTokenCrestRef, ACCESS_FLAG_CALM_REDUCED_MOTION,
    CONTAINER_FORMAT_10D_V2,
};
use qualia_utxo::{
    build_ql42_anchor, parse_ql42_anchor, plan_tax_subtracted_70_20_10_split, verify_covenant_outputs,
    cashvm::OP_PUSHDATA1,
    CovenantOutput, NftRecoupmentCommitment, PayIdInstructionCommitment, Ql42Anchor,
    OP_RETURN, QL42_ANCHOR_LEN,
};
use qualia_vault::{
    compute_70_20_10_split_u128, encode_mldsa65_vk, q_hash, HybridChannelVoucher, LeU128, NQuin,
    PartitionEpochLease, ScopedVelocityEnvelope, SettlementRailMode, VaultBranch, VaultMasterSeed,
    BASIS_POINTS_ONE_HUNDRED_PCT, ML_DSA_65_SIG_LEN,
};

const fn dollars(d: u64) -> u64 { d * 100 }

fn make_lot(kwh: u64, src: EnergySourceClass, exergy_bps: u16, batches: u64, hours: u64, mask: u8) -> TransactionMicroLedger {
    let mj = kwh * MILLIJOULES_PER_KWH;
    let floor = compute_base_resource_floor_units(mj, exergy_bps, src, batches, hours).unwrap();
    let mut lot = TransactionMicroLedger {
        microledger_id: [0u8; 32], parent_accumulator_root: [0x11u8; 32], expended_millijoules: mj,
        exergy_recovered_bps: exergy_bps, energy_source_class: src as u8, facet_status_mask: mask,
        coarse_bioregion_cb_usri: 0x0042_0001, base_resource_floor_units: LeU128::from_u128(floor),
        nominal_utility_units: LeU128::from_u128(floor), domain_ontology_qhash: 0x9988_7766_5544_3322,
        granular_cert_blake3: [0x22u8; 32], attestation_epoch_tai64n: 1_798_243_200,
    };
    lot.microledger_id = compute_microledger_id(&lot);
    lot
}

fn make_intent(tag: u8, floor_cents: u64, lot_commitment: [u8; 32], agreed_cents: u64, comm_bps: u32, agency_role: u8, nonce: u64) -> BrokeredDealIntent {
    BrokeredDealIntent {
        intent_id: [tag; 32], lot_commitment, base_resource_floor_units: LeU128::from_u64(floor_cents),
        agreed_settlement_units: LeU128::from_u64(agreed_cents), broker_commission_bps: comm_bps,
        max_commission_bps: DEFAULT_CIVIC_BROKER_MAX_BPS, agency_role,
        rail_mode: SettlementRailMode::NonCustodialBrokeredDvp.as_u8(),
        flags: INTENT_FLAG_NON_CUSTODIAL_ONLY | INTENT_FLAG_DISCLOSED_FEE_TABLE, reserved_pad: [0u8; 5],
        expiry_epoch: 1_798_761_600, nonce,
    }
}

fn sign_ibc_att(seed: u8, hmc: [u8; 32], motif: [u8; 32], root: [u8; 32], exp: u64) -> (IbcClearanceAttestation, [u8; 32]) {
    let (sk, vk) = VaultMasterSeed::from_bytes([seed; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"ibc");
    let pk = encode_mldsa65_vk(&vk);
    let id = *blake3::hash(&pk).as_bytes();
    let msg = ibc_clearance_message(&hmc, &motif, &root, &id, exp);
    let sig = sk.sign_deterministic(&msg, CTX_IBC_BIOSECURITY_CLEARANCE).unwrap();
    let mut sig_b = [0u8; ML_DSA_65_SIG_LEN];
    sig_b.copy_from_slice(sig.encode().as_slice());
    (IbcClearanceAttestation { ibc_public_key: pk, signature: sig_b, accredited_body_id: id, expiry_epoch: exp }, id)
}

fn sign_charter_endorsement(seed: u8, charter: &PouwGuildCharter, iat: u64, exp: u64) -> ([u8; 32], GuildCharterEndorsement) {
    let (sk, vk) = VaultMasterSeed::from_bytes([seed; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 2, b"charter");
    let pk_bytes = encode_mldsa65_vk(&vk);
    let sig = sk.sign_deterministic(&charter_endorsement_message(charter, iat, exp), CTX_GUILD_CHARTER_ENDORSEMENT).unwrap();
    let mut signature_bytes = [0u8; ML_DSA_65_SIG_LEN];
    signature_bytes.copy_from_slice(sig.encode().as_slice());
    (*blake3::hash(&pk_bytes).as_bytes(), GuildCharterEndorsement { fiduciary_pk_bytes: pk_bytes, signature_bytes, issued_at_epoch: iat, expires_at_epoch: exp })
}

#[test]
fn test_all_abi_struct_layouts() {
    macro_rules! check {
        ($ty:ty, $sz:expr, $al:expr) => { assert_eq!((size_of::<$ty>(), align_of::<$ty>()), ($sz, $al), stringify!($ty)); };
    }
    check!(LeU128, 16, 8);
    check!(NQuin, 48, 16);
    check!(ScopedVelocityEnvelope, 128, 8);
    check!(PartitionEpochLease, 80, 8);
    check!(HybridChannelVoucher, 3_504, 8);
    check!(TransactionMicroLedger, 160, 8);
    check!(SemanticTokenCrestRef, 96, 8);
    check!(Anchor128, 16, 8);
    check!(CommonsTokenRegistryEntry, 208, 8);
    check!(TenDV2Header, 64, 8);
    check!(Hmc1Header, 128, 8);
    check!(HmccChunkHeader, 64, 8);
    check!(PouwGuildCharter, 160, 8);
    check!(WorkerGuildAllocation, 96, 8);
    check!(BioPouwJobDescriptor, 136, 8);
    check!(BioDiscoveryWitness, 176, 8);
    check!(HdcSanctuaryCartridgeHeader, 64, 8);
    check!(SemanticInstrumentSettlementPlan, 120, 8);
    check!(DagConflictSet, 104, 8);
    check!(AvalancheVertexHeader, 208, 8);
    check!(QdnfTick, 128, 8);
    check!(CarriageTick, 128, 8);
    check!(DualFacetVitalIssuance, 144, 8);
    check!(PayIdInstructionCommitment, 216, 8);
    check!(RemittanceEndpoint, 40, 8);
    check!(SettlementOutputSplit, 56, 8);
    check!(TaxEscrowInstruction, 144, 8);
    check!(TaxEscrowAdjustment, 144, 8);
    check!(DapTcpWarehouseReceipt, 152, 8);
    check!(Iso20022DvpLock, 144, 8);
    check!(BrokeredDealIntent, 128, 8);
    check!(SealedBrokerQuote, 4_736, 8);
}

#[test]
fn test_sheets_1_2_3_end_to_end_settlement() {
    // Sheet 1: 4 energy classes, 6,500 bps exergy credit, $34.50/hr * 10h = $345/day cap, 70/20/10 = 10,000 bps.
    for (cls, unit_rate, nano_rate) in [
        (EnergySourceClass::CurtailedOrOffGridSolar, 200u64, 20_000_000u64),
        (EnergySourceClass::TimeMatchedGridRenewable, 1_100, 110_000_000),
        (EnergySourceClass::MicrogridBatteryStorage, 1_600, 160_000_000),
        (EnergySourceClass::UnmatchedGridMix, 3_200, 320_000_000),
    ] {
        assert_eq!((cls.base_rate_units_per_kwh(), cls.base_rate_nano_aud_per_kwh()), (unit_rate, nano_rate));
    }
    assert_eq!(compute_base_resource_floor_units(MILLIJOULES_PER_KWH, 6_500, EnergySourceClass::CurtailedOrOffGridSolar, 0, 0), Ok(70));
    assert_eq!((HUMAN_LIVING_FLOOR_UNITS_PER_HR, MAX_DAILY_LIVING_FLOOR_UNITS), (345_000, 3_450_000));
    assert_eq!(compute_base_resource_floor_units(0, 0, EnergySourceClass::CurtailedOrOffGridSolar, 0, 10), Ok(MAX_DAILY_LIVING_FLOOR_UNITS));
    assert_eq!(SPLIT_PRIMARY_OR_WET_LAB_BPS + SPLIT_CORE_OR_UPSTREAM_SOLVER_BPS + SPLIT_COOP_OR_HEALTH_RESERVE_BPS, BASIS_POINTS_ONE_HUNDRED_PCT);
    assert!(CarriageUnitKind::PerMiBCarriage.is_non_royalty());
    assert_eq!(route_qdnf_uri("q42s://fiduciary/sheet3").unwrap().realm, QdnfRealm::Q42Secure);

    // Sheet 2: 6-lot portfolio ($5,631.71 floor), LOT-06 Venue 2 INELIGIBLE, unbundle q=1 -> q=3.
    let lots = [
        make_lot(1_200, EnergySourceClass::CurtailedOrOffGridSolar, 6_500, 5_000, 16, FACET_ESG_FORWARD_COMMITTED | FACET_TAX_ESCROW_CLEARED),
        make_lot(2_500, EnergySourceClass::TimeMatchedGridRenewable, 6_500, 12_000, 24, FACET_ESG_FORWARD_COMMITTED),
        make_lot(150, EnergySourceClass::CurtailedOrOffGridSolar, 6_500, 800, 40, FACET_ESG_FORWARD_COMMITTED),
        make_lot(80, EnergySourceClass::MicrogridBatteryStorage, 6_500, 400, 32, FACET_ESG_FORWARD_COMMITTED),
        make_lot(900, EnergySourceClass::TimeMatchedGridRenewable, 6_500, 8_500, 20, FACET_ESG_FORWARD_COMMITTED),
        make_lot(1_800, EnergySourceClass::UnmatchedGridMix, 0, 3_000, 10, FACET_ESG_RETIRED | FACET_ENERGY_GC_CANCELLED),
    ];
    let exp_floors = [5_624_000u128, 9_290_500, 13_813_700, 11_086_400, 7_280_500, 9_222_000];
    let (mut total_floor, mut total_esg_v2) = (0u128, 0u128);
    for (lot, &exp) in lots.iter().zip(exp_floors.iter()) {
        let floor = lot.base_resource_floor_units.to_u128();
        assert_eq!(floor, exp);
        assert!(verify_resource_floor(lot, floor).is_ok() && verify_resource_floor(lot, floor - 1).is_err());
        total_floor += floor;
        if lot.energy_source_class != EnergySourceClass::UnmatchedGridMix as u8 {
            total_esg_v2 += evaluate_venue_valuation(lot, ClearingVenue::InstitutionalEsgDesk).unwrap();
        }
    }
    assert_eq!((total_floor, total_esg_v2), (56_317_100, 52_746_512));
    assert_eq!(evaluate_venue_valuation(&lots[5], ClearingVenue::InstitutionalEsgDesk), Err(ThermodynamicsError::IneligibleEnergySourceForEsgDesk));
    let mut renewable = lots[1];
    let prev_id = renewable.microledger_id;
    let qhash_esg = CrestPreset::EsgContributionCrystal.ontology_qhash();
    let mut crest = SemanticTokenCrestRef {
        token_ontology_qhash: qhash_esg, crest_container_blake3: [0x5Au8; 32],
        inline_sdf_thumb_64: derive_inline_sdf_thumb(CrestPreset::EsgContributionCrystal, qhash_esg, 1),
        container_byte_len: 256, container_format: CONTAINER_FORMAT_10D_V2, active_branch_q: 1,
        hardware_min_profile: 0, accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION, qdnf_locator_hint: 0x0200, reserved_pad: 0,
    };
    let unb = unbundle_retired_esg_facet(&mut renewable, &mut crest).unwrap();
    assert_eq!((unb.previous_microledger_id, unb.previous_branch_q, unb.updated_branch_q), (prev_id, 1, CREST_BRANCH_MATTED_RELIEF));
    assert_eq!((crest.active_branch_q, renewable.facet_status_mask & FACET_ESG_STATE_MASK, renewable.facet_status_mask & FACET_ENERGY_GC_MASK), (3, FACET_ESG_RETIRED, FACET_ENERGY_GC_CANCELLED));
    let retired_req = TransferGateRequest {
        tranche: TokenTranche::Tranche2EsgEnergyLot, venue: VenueKind::InstitutionalEsgDesk,
        ledger: &renewable, is_secondary_transfer: false, now_epoch: 1_798_700_100, warehouse_receipt: None, custodian_mac_key: None,
    };
    assert_eq!(evaluate_tranche_transfer(&retired_req), Err(FxBridgeError::Thermodynamics(ThermodynamicsError::RetiredEsgFacet)));

    // Sheet 3: $35,097.50 floor -> 5-broker ML-KEM-768 RFQ -> dual-leg tax -> Branch 4 -> FiscalSeal -> CashVM -> DvP.
    let (lot_commit, floor_cents, iat, now) = ([0x42u8; 32], 3_509_750u64, 1_798_700_000u64, 1_798_700_100u64);
    let (auc_dk, auc_ek) = (|| { let (dk, ek) = VaultMasterSeed::from_bytes([0x99u8; 32]).derive_mlkem768_keypair(VaultBranch::CommercialContracts, 1, b"rfq-auc"); (Box::new(dk), Box::new(ek)) })();
    let intents = [
        make_intent(0x01, floor_cents, lot_commit, 3_586_965, 150, BROKER_AGENCY_BUYER_FIDUCIARY, 1),
        make_intent(0x02, floor_cents, lot_commit, 3_595_739, 480, BROKER_AGENCY_SELLER_FIDUCIARY, 2),
        make_intent(0x03, floor_cents, lot_commit, 3_386_909, 100, BROKER_AGENCY_BUYER_FIDUCIARY, 3),
        make_intent(0x04, floor_cents, lot_commit, 3_650_000, 850, BROKER_AGENCY_DISCLOSED_MATCHMAKER, 4),
        make_intent(0x05, floor_cents, lot_commit, 3_700_000, 120, BROKER_AGENCY_UNDISCLOSED_DUAL, 5),
    ];
    let bkeys: Vec<_> = (0..MAX_RFQ_BIDS).map(|i| {
        let (sk, vk) = VaultMasterSeed::from_bytes([0x11 + (i as u8) * 0x11; 32]).derive_mldsa65_keypair(VaultBranch::CommercialContracts, (i + 1) as u64, b"brk");
        (Box::new(sk), Box::new(vk))
    }).collect();
    let quotes: Vec<SealedBrokerQuote> = (0..MAX_RFQ_BIDS).map(|i| {
        seal_broker_quote(&intents[i], &auc_ek, &bkeys[i].0, [0xA1 + i as u8; 32], iat, QUOTE_FLAG_SEALED_RFQ).unwrap()
    }).collect();
    let subs: [RfqQuoteSubmission<'_>; MAX_RFQ_BIDS] = core::array::from_fn(|i| {
        let salt = [0xB1 + i as u8; 32];
        RfqQuoteSubmission { quote: &quotes[i], broker_vk: &bkeys[i].1, commitment: compute_quote_commitment(&quotes[i], &salt), commit_salt: salt }
    });
    let mut statuses = [BidEvaluation::default(); MAX_RFQ_BIDS];
    let winner = evaluate_sealed_rfq_auction(&subs, &auc_dk, &lot_commit, DEFAULT_CIVIC_BROKER_MAX_BPS, now, &mut statuses).unwrap().unwrap();
    assert_eq!((winner.slot_index, winner.bid.agency_role), (0, BrokerAgencyRole::BuyerFiduciary));
    assert_eq!((winner.bid.agreed_gross_units.to_u128(), winner.bid.broker_fee_units.to_u128(), winner.bid.net_proceeds_units.to_u128()), (3_586_965, 53_804, 3_533_161));
    assert!(matches!(statuses[1], BidEvaluation::Valid(EvaluatedBid { net_proceeds_units, .. }) if net_proceeds_units.to_u128() == 3_423_144));
    assert_eq!(statuses[2], BidEvaluation::Rejected(BrokerError::BelowResourceFloor { agreed: LeU128::from_u64(3_386_909), floor: LeU128::from_u64(floor_cents) }));
    assert_eq!(statuses[3], BidEvaluation::Rejected(BrokerError::CommissionCapExceeded { bps: 850, max_bps: DEFAULT_CIVIC_BROKER_MAX_BPS }));
    assert_eq!(statuses[4], BidEvaluation::Rejected(BrokerError::InvalidAgencyRole(BROKER_AGENCY_UNDISCLOSED_DUAL)));

    let tax = evaluate_dual_leg_brokered_settlement(winner.bid.agreed_gross_units, winner.bid.broker_commission_bps, 4_000, 1_000, 1_000, false).unwrap();
    assert_eq!((tax.ip_recoupment_leg.to_u128(), tax.non_royalty_compute_leg.to_u128(), tax.principal_rwt_escrow.to_u128()), (1_413_264, 2_119_897, 141_326));
    assert_eq!((tax.principal_gst_escrow.to_u128(), tax.broker_gst_escrow.to_u128(), tax.total_branch4_escrow.to_u128()), (358_697, 0, 500_023));
    assert_eq!((tax.reconciliation_variance, tax.total_buyer_cash_outlay.to_u128()), (LeU128::ZERO, 3_945_662));
    let leg_b = evaluate_tr_2026_2_settlement(LeU128::ZERO, tax.non_royalty_compute_leg, &DoubleTaxAgreementRate { source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1_000, non_royalty_rwt_bps: 0, indirect_tax_b2c_bps: 1_000, has_treaty: true }, true, lot_commit, now);
    assert_eq!((leg_b.verdict, leg_b.tax_escrow_withholding_units), (JurisdictionalVerdict::Permitted, LeU128::ZERO));

    let plan = settlement_plan_from_dual_leg(&tax, lot_commit, 36, 840, 1_000, 1_000, now).unwrap();
    let mut vault = (|| Box::new(Branch4FiscalEscrowVault::<8, 4>::new()))();
    let ato_ep = RemittanceEndpoint { authority_jurisdiction_code: *b"AU-ATO\0\0", endpoint_commitment: [0xA7u8; 32] };
    vault.pin_endpoint(ato_ep).unwrap();
    let rec0 = *vault.escrow_settlement_plan(&plan, ato_ep, SettlementRailMode::NonCustodialBrokeredDvp).unwrap();
    assert_eq!((rec0.ql42_op_return.len(), rec0.ql42_anchor_digest, &rec0.ql42_op_return[0..7]), (QL42_OP_RETURN_LEN, ql42_anchor_digest(&rec0.ql42_op_return), &[0x6A, 0x4C, 0x50, b'Q', b'L', b'4', b'2'][..]));
    let rec1 = *vault.remit_to_endpoint(&rec0.instruction.plan_digest, &ato_ep, now + 60).unwrap();
    assert_eq!(rec1.instruction.escrow_state, EscrowState::Remitted.as_u8());

    let (seal_sk, seal_vk) = (|| { let (sk, vk) = VaultMasterSeed::from_bytes([0x66u8; 32]).derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 5, b"seal"); (Box::new(sk), Box::new(vk)) })();
    let seal_pin = [*blake3::hash(&encode_mldsa65_vk(&seal_vk)).as_bytes()];
    let mut ten_d = [0u8; 512];
    let td_len = build_fiscal_seal_tier_a_10d(&[0x3Eu8; 96], &mut ten_d).unwrap();
    let (mut h0, mut h1) = (vec![0u8; 32_768], vec![0u8; 32_768]);
    let (l0, _) = mint_fiscal_seal_hmc(&FiscalSealMintInput { instruction: &rec0.instruction, split: &rec0.split, ql42_anchor_digest: rec0.ql42_anchor_digest, source_iso3166: 36, destination_iso3166: 840, applied_withholding_bps: 1_000, applied_indirect_tax_bps: 1_000, state: FiscalSealState::TaxEscrowed, optional_ten_d: Some(&ten_d[..td_len]) }, &seal_sk, &seal_vk, &mut h0).unwrap();
    let (l1, _) = mint_fiscal_seal_hmc(&FiscalSealMintInput { instruction: &rec1.instruction, split: &rec1.split, ql42_anchor_digest: rec1.ql42_anchor_digest, source_iso3166: 36, destination_iso3166: 840, applied_withholding_bps: 1_000, applied_indirect_tax_bps: 1_000, state: seal_state_from_escrow(EscrowState::Remitted), optional_ten_d: Some(&ten_d[..td_len]) }, &seal_sk, &seal_vk, &mut h1).unwrap();
    let (v0, v1) = verify_fiscal_seal_transition(&h0[..l0], &h1[..l1], &seal_vk, &seal_pin).unwrap();
    assert!(v0.cert.state == FiscalSealState::TaxEscrowed && v1.cert.state == FiscalSealState::RemittedAndSettled);
    assert!(verify_anchor128(&v1.cert.anchor, AnchorDomain::FiscalSeal).is_ok());
    assert_eq!(verify_anchor128(&v1.cert.anchor, AnchorDomain::GuildPatronage), Err(AnchorError::DomainMismatch));

    let cv_plan = plan_tax_subtracted_70_20_10_split(tax.net_proceeds, tax.principal_rwt_escrow, [1; 32], [2; 32], [3; 32], [4; 32], [9; 32]).unwrap();
    assert_eq!((cv_plan.net_units.to_u128(), cv_plan.primary_units.to_u128(), cv_plan.core_units.to_u128(), cv_plan.coop_units.to_u128()), (3_391_835, 2_374_285, 678_367, 339_183));
    assert_eq!(compute_70_20_10_split_u128(tax.net_distributable_post_rwt), Some((cv_plan.primary_units, cv_plan.core_units, cv_plan.coop_units)));
    let prev_nft = NftRecoupmentCommitment { recouped_units: LeU128::ZERO, nonce: 1, license_graph_prefix: [0x11; 16] };
    let next_nft = NftRecoupmentCommitment { recouped_units: cv_plan.net_units, nonce: 2, license_graph_prefix: [0x11; 16] };
    let outs = [
        CovenantOutput { value: cv_plan.primary_units, bytecode_hash: [1; 32], token_category: Some([9; 32]), token_commitment: Some(next_nft.encode()) },
        CovenantOutput { value: cv_plan.core_units, bytecode_hash: [2; 32], token_category: Some([9; 32]), token_commitment: None },
        CovenantOutput { value: cv_plan.coop_units, bytecode_hash: [3; 32], token_category: Some([9; 32]), token_commitment: None },
        CovenantOutput { value: cv_plan.tax_escrow_units, bytecode_hash: [4; 32], token_category: None, token_commitment: None },
    ];
    verify_covenant_outputs(&cv_plan, &prev_nft, &next_nft, LeU128::from_u64(10_000_000), &outs).unwrap();
    let anchor = Ql42Anchor { epoch_root: rec0.instruction.plan_digest, nquin_digest: rec0.ql42_anchor_digest, epoch: now, flags: 1 };
    let op_ret = build_ql42_anchor(&anchor);
    assert_eq!((op_ret.len(), &op_ret[0..7]), (QL42_ANCHOR_LEN, &[OP_RETURN, OP_PUSHDATA1, 0x50, b'Q', b'L', b'4', b'2'][..]));
    assert_eq!(parse_ql42_anchor(&op_ret).unwrap(), anchor);
    assert!(AvalancheVertexHeader::new([rec0.instruction.plan_digest, [0; 32], [0; 32], [0; 32]], 1, PAYLOAD_TAX_SETTLEMENT, now, rec1.ql42_anchor_digest).verify_structure());
    let dvp_lock = Iso20022DvpLock {
        pacs008_msg_digest: [0x12; 32], camt054_msg_digest: [0x34; 32], settlement_rail_mode: SettlementRailMode::AtomicDvpDepositTokenOrCbdc.as_u8(),
        lock_flags: DVP_REQUIRED_ATOMIC_FLAGS, reserved_pad: [0u8; 6], gross_ex_gst: tax.agreed_gross_ex_gst,
        principal_gst_escrow: tax.principal_gst_escrow, broker_gst_escrow: tax.broker_gst_escrow, buyer_cash_outlay: tax.total_buyer_cash_outlay, settled_epoch: now + 60,
    };
    assert_eq!(verify_brokered_tax_dvp_lock(&dvp_lock, &tax), Ok(()));
}

#[test]
fn test_sheet_4_reserve_stress_12m() {
    let sw = [4_500, 4_500, 4_500, 4_500, 4_500, 4_500, 4_500, 4_500, 6_000, 6_200, 6_400, 6_500];
    let esg = [22_000, 22_000, 22_000, 22_000, 22_000, 6_600, 6_600, 6_600, 24_000, 24_500, 25_000, 25_500];
    let phys = [7_500, 8_000, 8_500, 9_000, 9_500, 7_000, 8_000, 8_000, 9_000, 9_500, 9_500, 10_000];
    let tier_a = [18_000, 18_000, 18_000, 18_000, 18_000, 22_000, 16_000, 13_000, 14_000, 14_000, 14_500, 14_500];
    let tier_b = [18_500, 18_500, 18_500, 18_500, 18_500, 19_000, 12_000, 8_000, 10_000, 10_500, 10_500, 10_500];
    let inputs: [MonthReserveInput; 12] = core::array::from_fn(|i| MonthReserveInput {
        month_index: (i + 1) as u8, software_recoupment_inflow_cents: dollars(sw[i]), esg_dvp_inflow_cents: dollars(esg[i]),
        physical_par_cleared_cents: dollars(phys[i]), tier_a_claim_cents: dollars(tier_a[i]), tier_b_claim_cents: dollars(tier_b[i]),
    });
    let phys_classes = [PhysicalUtilityClass::CurtailedSolarKwh, PhysicalUtilityClass::ThermalWater65C, PhysicalUtilityClass::TransitOrCampStay];
    let phys_sum: u64 = inputs.iter().enumerate().map(|(i, m)| {
        let rcpt = clear_physical_par_redemption(phys_classes[i % 3], 1_000, m.physical_par_cleared_cents);
        assert_eq!(rcpt.cash_reserve_draw_cents, 0);
        rcpt.cleared_par_cents
    }).sum();
    let mut outcomes = [MonthReserveOutcome::default(); 12];
    let summary = simulate_reserve_horizon(dollars(85_000), &inputs, &mut outcomes).unwrap();
    assert_eq!((summary.months_cleared, phys_sum, summary.total_physical_par_cents), (12, dollars(103_500), dollars(103_500)));
    assert_eq!((summary.total_frn_issued_cents, summary.final_closing_reserve_cents, summary.total_tier_a_paid_cents, summary.stress_months, summary.circuit_breaker_months), (dollars(29_250), dollars(33_150), dollars(198_000), 3, 0));
    for (i, o) in outcomes.iter().enumerate() {
        assert_eq!((o.tier_a_paid_cents, o.tier_a_unpaid_cents), (inputs[i].tier_a_claim_cents, 0));
    }
    for (idx, frn, cash, closing) in [(5, 14_250, 4_750, 19_350), (6, 9_000, 3_000, 11_450), (7, 6_000, 2_000, 7_550)] {
        assert_eq!((outcomes[idx].status, outcomes[idx].frn_issued_cents, outcomes[idx].tier_b_cash_paid_cents, outcomes[idx].closing_reserve_cents), (ReserveStatus::Stress, dollars(frn), dollars(cash), dollars(closing)));
    }
    assert_eq!(outcomes[11].status, ReserveStatus::Normal);
}

#[test]
fn test_sheet_5_multi_guild_open_medicine_and_future_guild_0x000a() {
    // Design B ASERT (9.09% / 1.00x) vs Design A (28.57%) + epidemic surge cap (35.0%, 144,000 ligands).
    let honest: [u128; 10] = [250, 310, 190, 110, 60, 40, 10, 10, 10, 10];
    let attack: [u128; 10] = [0, 0, 0, 0, 0, 0, 25, 25, 25, 25];
    let (total_w, scale, target) = (honest.iter().sum::<u128>() + attack.iter().sum::<u128>(), 1_000_000u128, 1_000u128);
    let d_global = total_w * scale / target;
    let (mut b_tot, mut b_att, mut a_att) = (0u128, 0u128, 0u128);
    for g in 0..10 {
        let gw = honest[g] + attack[g];
        let d_g = effective_guild_difficulty_scaled(d_global, (gw * 10_000 / total_w) as u32);
        b_tot += gw * scale * 1_000 / d_g;
        b_att += attack[g] * scale * 1_000 / d_g;
        a_att += attack[g] * 100_000 / gw;
    }
    let (b_ppm, phys_ppm, a_ppm) = (b_att * 1_000_000 / b_tot, 100 * 1_000_000 / total_w, a_att * 1_000_000 / (target * 1_000));
    assert!((90_900..=90_910).contains(&b_ppm) && b_ppm / 100 == phys_ppm / 100 && (285_700..=285_720).contains(&a_ppm));
    let surge_tickets = 600 * scale * 1_000 / effective_guild_difficulty_scaled(scale, 6_000);
    assert!((349_990..=350_000).contains(&surge_tickets) && 600u64 * 240 == 144_000);

    // Dual-IBC + Zero-PHI admission gate, BIO-A QUBO-SLS, BIO-B Q16.16 docking, BIO-C HDC + M31 tile.
    let (dag, prev, worker, hmc_root, safe_motif) = ([0x01; 32], [0x02; 32], [0x03; 32], [0xAA; 32], [0x30; 32]);
    let job_a = BioPouwJobDescriptor {
        job_id: [0x11; 32], target_structure_hmc_blake3: hmc_root, bio_kernel_class: BioKernelClass::RotamerGmecQuboSls.as_u8(),
        biosafety_clearance_tier: 1, energy_unit_scale_shift: 3, reserved_flags: JOB_FLAG_ZERO_PHI_VERIFIED | JOB_FLAG_OPEN_MEDICINE_COMMONS,
        working_set_bytes: 2 * 1024 * 1024, walk_steps_per_trial: 256, record_objective_score_i32: 0,
        bounty_pool_micro_units: LeU128::from_u64(250_000_000_000), open_commons_license_qhash: 0x0303_2026, sponsor_entity_commitment: [0x55; 32],
    };
    let toxins = [[0x20; 32], [0x40; 32], [0x60; 32]];
    let tox_root = compute_sorted_merkle_root(&toxins).unwrap();
    let excl = build_exclusion_proof(&toxins, &safe_motif).unwrap();
    let ((att1, id1), (att2, id2)) = (sign_ibc_att(1, hmc_root, safe_motif, tox_root, 500), sign_ibc_att(2, hmc_root, safe_motif, tox_root, 500));
    let ibc_pins = [id1, id2];
    let ibc_in = BiosecurityClearanceInput {
        target_structure_hmc_blake3: hmc_root, motif_digest: safe_motif, toxin_exclusion_root: tox_root,
        toxin_exclusion_proof: &excl, zero_phi_verified: true, now_epoch: 100, trusted_ibc_pk_digests: &ibc_pins, attestations: &[att1.clone(), att2],
    };
    assert_eq!(validate_bio_job_admission(&job_a, &ibc_in), Ok(()));
    assert_eq!(validate_bio_job_admission(&job_a, &BiosecurityClearanceInput { attestations: &[att1], ..ibc_in }), Err(BioError::BiosecurityRejected(JurisError::InsufficientIbcClearances)));
    assert_eq!(validate_bio_job_admission(&BioPouwJobDescriptor { reserved_flags: JOB_FLAG_OPEN_MEDICINE_COMMONS, ..job_a }, &ibc_in), Err(BioError::ZeroPhiRequired));

    let self_e = [-120i32, -80, -40, 30, -90, -50];
    let mut pair_e = [0i16; 36];
    for (i, j, w) in [(0, 1, 200i16), (1, 2, -60), (2, 4, 150), (0, 5, -90), (3, 4, -40)] { pair_e[i * 6 + j] = w; pair_e[j * 6 + i] = w; }
    let mut assign = [0u8; 6];
    let w_a = run_ofelimos_qubo_sls(&job_a, &dag, &prev, &worker, 7, &self_e, &pair_e, 6, &mut assign, &[0xFF; 32]).unwrap();
    verify_qubo_sls_witness(&job_a, &w_a, &dag, &prev, &self_e, &pair_e, 6, &assign, &[0xFF; 32]).unwrap();

    let mut grid_data = [0i16; 4 * 4 * 4 * VINA_CHANNELS];
    for z in 0..4usize { for y in 0..4usize { for x in 0..4usize { grid_data[((z * 4 + y) * 4 + x) * VINA_CHANNELS] = ((x as i16 - 1).abs() + (y as i16 - 1).abs() + (z as i16 - 1).abs()) * 100 - 500; }}}
    let grid = GridView::new(4, 4, 4, VINA_CHANNELS, Q16_ONE, &grid_data).unwrap();
    let atoms = [LigandAtomQ16 { x_q16: 0, y_q16: 0, z_q16: 0, channel: 0, torsion_group: 0, reserved_pad: 0 }];
    let job_b = BioPouwJobDescriptor { bio_kernel_class: BioKernelClass::FixedPointGridDocking.as_u8(), ..job_a };
    let (w_b, pose) = run_grid_docking_sls_trial(&job_b, &dag, &prev, &worker, 9, &grid, &atoms, &[0xFF; 32]).unwrap();
    verify_grid_docking_witness(&job_b, &w_b, &pose, &dag, &prev, &grid, &atoms, &[0xFF; 32]).unwrap();

    let (mut proto, mut other) = ([0u64; HDC_WORDS], [0u64; HDC_WORDS]);
    for i in 0..HDC_WORDS { proto[i] = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul((i + 1) as u64); other[i] = 0xD1B5_4A32_D192_ED03u64.wrapping_mul((i + 7) as u64); }
    assert_eq!(hdc_bind_xor(&hdc_bind_xor(&proto, &other), &other), proto);
    assert_eq!(hdc_permute_cyclic(&hdc_permute_cyclic(&proto, 137), HDC_DIM_BITS - 137), proto);
    assert_eq!(hdc_hamming_distance(&hdc_bundle_majority(&[proto, proto, other]).unwrap(), &proto), 0);
    let cart_bytes = [0x42u8; HDC_WORDS * 8];
    let cart_hdr = HdcSanctuaryCartridgeHeader { magic: MAGIC_HDC_CARTRIDGE, version: 1, class_count: 1, dim_bits: HDC_DIM_BITS as u32, payload_len: cart_bytes.len() as u32, zero_phi_flag: 1, reserved_pad: [0; 7], ontology_qhash: 99, payload_blake3: *blake3::hash(&cart_bytes).as_bytes() };
    assert_eq!(cart_hdr.validate(&cart_bytes), Ok(()));
    let (dim, m31_seed) = (4usize, [0x77; 32]);
    let (a, b) = ([1u32, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16], [16u32, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
    let (mut u, mut v, mut c) = ([0u32; 16], [0u32; 16], [0u32; 16]);
    expand_low_rank_blinding(&m31_seed, dim, &mut u, &mut v).unwrap();
    blinded_m31_gemm(&a, &b, &u, &v, dim, &mut c).unwrap();
    let t_root = compute_freivalds_transcript_root(&m31_seed, dim, &c);
    let (mut sr, mut sbr, mut svr, mut scr) = ([0u32; 4], [0u32; 4], [0u32; 4], [0u32; 4]);
    let job_c = BioPouwJobDescriptor { bio_kernel_class: BioKernelClass::BlindedM31PlmAndHdc.as_u8(), ..job_a };
    assert_eq!(verify_bio_c_m31_tile(&job_c, &a, &b, &c, &u, &v, dim, &m31_seed, &t_root, &mut sr, &mut sbr, &mut svr, &mut scr), Ok(()));

    // ZINC 10M-ligand floors ($0.4375 / $2.40625), $250k recoupment split, SDG-3 ESG lot (k >= 25).
    assert_eq!(compute_screening_campaign_energy_floor(500_000, EnergySourceClass::CurtailedOrOffGridSolar, 6_500).unwrap().energy_cost_nano_aud, 437_500_000);
    assert_eq!(compute_screening_campaign_energy_floor(500_000, EnergySourceClass::TimeMatchedGridRenewable, 6_500).unwrap().energy_cost_nano_aud, 2_406_250_000);
    let split = compute_recoupment_splits(LeU128::from_u64(250_000)).unwrap();
    assert_eq!((split.primary_or_wet_lab_units.to_u128(), split.core_deps_or_upstream_solver_units.to_u128(), split.coop_or_community_health_reserve_units.to_u128()), (175_000, 50_000, 25_000));
    assert_eq!(compute_health_commons_pharma_fee(LeU128::from_u64(250_000), 501), Err(LicenseError::ExcessivePharmaFeeBps));
    let sdg3_req = Sdg3OpenMedicineLotRequest {
        worker_mutual_credit_id: [0x55; 32], open_commons_license_qhash: q_hash("https://ns.webcivics.net/license#HealthCommonsOpenMedicine"),
        screening_tickets: 500_000, energy_source_class: EnergySourceClass::CurtailedOrOffGridSolar, exergy_recovered_bps: 6_500,
        vital_work_hours: 10, cohort_geohash_coarse: 0x0620_0001, cohort_contributor_count: 32, hmc_assurance_bundle_root: [0x66; 32],
        extra_taxonomy_mask: SDG_07_CLEAN_ENERGY, reporting_period_code: REPORTING_PERIOD_FY2026_27, humanitarian_or_research_override: false, forward_committed: true,
    };
    let (esg_lot, _) = issue_sdg3_open_medicine_lot(&sdg3_req).unwrap();
    assert_eq!((SDG_03_OPEN_MEDICINE_SCREENING, BIO_SDG_03, esg_lot.state()), (0x0004, 0x0004, Some(EsgRetirementState::ForwardCommitted)));
    assert!(esg_lot.has_taxonomy_bit(SDG_03_OPEN_MEDICINE_SCREENING | ASSA_5000_ALIGNMENT | ISSA_5000_ALIGNMENT));
    assert_eq!(issue_sdg3_open_medicine_lot(&Sdg3OpenMedicineLotRequest { cohort_contributor_count: 24, ..sdg3_req }), Err(EsgError::CohortTooSmall { count: 24, min: 25 }));

    // Dynamic Future Guild 0x000A chartered at runtime with 2 distinct fiduciary ML-DSA-65 endorsements + V4 LRAT check.
    let mut reg = GuildRegistry::<32>::with_founding_guilds();
    let mut charter = *reg.get(GUILD_OPEN_MEDICINE).unwrap();
    charter.guild_id = 0x000A;
    charter.allowed_verifier_mask = VERIFIER_INT_SLS_TRAJECTORY | VERIFIER_LRAT_PROOF_CHECK;
    charter.sponsored_bounty_pool = LeU128::from_u64(50_000);
    let ((fpk1, end1), (fpk2, end2)) = (sign_charter_endorsement(0x31, &charter, 10, 50), sign_charter_endorsement(0x32, &charter, 10, 50));
    let fid_pins = [fpk1, fpk2];
    assert_eq!(reg.register_chartered_guild(charter, &[end1, end1], &fid_pins, 12), Err(GuildError::DuplicateFiduciaryEndorsement));
    reg.register_chartered_guild(charter, &[end1, end2], &fid_pins, 12).unwrap();
    assert_eq!(reg.len(), 7);
    let alloc = WorkerGuildAllocation {
        worker_commitment_id: [0xA5; 32], primary_guild_id: 0x000A, secondary_guild_id: GUILD_OPEN_MEDICINE,
        g0_self_clean_bps: 2_500, energy_schedule_flags: ENERGY_FLAG_SOLAR_SURPLUS_ONLY, effective_from_epoch: 12,
        bioregion_affinity_cb_usri: 42, reserved_pad: 0, max_daily_millijoules: 5_000_000, pledge_signature_digest: [0x77; 32],
    };
    validate_worker_allocation(&alloc, 10, true, &reg).unwrap();
    let jobs = [
        QueuedGuildJob { job_id: [1; 32], guild_id: GUILD_CRYPTOGRAPHIC_COMMONS, required_verifier_mask: VERIFIER_FRI_STARK, bioregion_cb_usri: 0, working_set_bytes: 2_048 },
        QueuedGuildJob { job_id: [2; 32], guild_id: 0x000A, required_verifier_mask: VERIFIER_LRAT_PROOF_CHECK, bioregion_cb_usri: 42, working_set_bytes: 1_024 },
    ];
    assert_eq!(select_next_guild_job(&alloc, &reg, &jobs, true, 2_500).unwrap().job_id, [2; 32]);
    let formula: [&[i32]; 4] = [&[1, 2], &[-1, 2], &[1, -2], &[-1, -2]];
    let lrat_steps = [
        LratProofStep { clause: LratClause { id: 5, literals: &[2] }, antecedents: &[1, 2], delete_ids: &[1, 2] },
        LratProofStep { clause: LratClause { id: 6, literals: &[-2] }, antecedents: &[3, 4], delete_ids: &[3, 4] },
        LratProofStep { clause: LratClause { id: 7, literals: &[] }, antecedents: &[5, 6], delete_ids: &[] },
    ];
    assert_eq!(verify_v4_lrat_proof_check(&formula, &lrat_steps), Ok(()));
    assert_eq!(verify_v4_lrat_proof_check(&formula, &[LratProofStep { clause: LratClause { id: 5, literals: &[] }, antecedents: &[1], delete_ids: &[] }]), Err(GuildError::V4LratUnsoundStep));
}
