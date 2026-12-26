// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;
use qualia_tax::evaluate_dual_leg_brokered_settlement;
use qualia_thermodynamics::{
    compute_base_resource_floor_units, FACET_ESG_AVAILABLE, FACET_ESG_FORWARD_COMMITTED,
    MILLIJOULES_PER_KWH,
};
use qualia_token_media::{
    derive_inline_sdf_thumb, CrestPreset, ACCESS_FLAG_CALM_REDUCED_MOTION,
};
use qualia_vault::{VaultBranch, VaultMasterSeed};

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

fn signed_receipt(
    tranche: TokenTranche,
    ledger: &TransactionMicroLedger,
    deal_intent_id: [u8; 32],
    issued_epoch: u64,
    expiry_epoch: u64,
    seed: u8,
) -> (DapTcpWarehouseReceipt, [u8; 32]) {
    let (sk, _) = VaultMasterSeed::from_bytes([seed; 32])
        .derive_mldsa65_keypair(VaultBranch::CommercialContracts, 1, b"custodian");
    let mut r = DapTcpWarehouseReceipt {
        receipt_id: [0x31u8; 32],
        custodian_afsl_hash: [0x32u8; 32],
        underlying_asset_root: [0x33u8; 32],
        microledger_id: ledger.microledger_id,
        deal_intent_id,
        custodian_pk_digest: [0u8; 32],
        lot_units: ledger.base_resource_floor_units,
        issued_epoch,
        expiry_epoch,
        tranche: tranche.as_u8(),
        receipt_flags: FLAG_CUSTODY_ATTESTED,
        reserved_pad: [0u8; 6],
        custodian_public_key: [0u8; ML_DSA_65_PK_LEN],
        signature: [0u8; ML_DSA_65_SIG_LEN],
        trailing_pad: [0u8; 3],
    };
    let pk_pin = sign_warehouse_receipt(&mut r, &sk).unwrap();
    (r, pk_pin)
}

#[test]
fn tri_tranche_gate_wave_r1_esg_facets_and_tranche2_dvp_receipt() {
    let deal_id = [0xD1u8; 32];
    let avail_solar = make_lot(1200, EnergySourceClass::CurtailedOrOffGridSolar, 6500, 5000, 16, FACET_ESG_AVAILABLE | FACET_TAX_ESCROW_CLEARED);
    let fwd_solar = make_lot(1200, EnergySourceClass::CurtailedOrOffGridSolar, 6500, 5000, 16, FACET_ESG_FORWARD_COMMITTED | FACET_TAX_ESCROW_CLEARED);
    let retired_unmatched = make_lot(1800, EnergySourceClass::UnmatchedGridMix, 0, 3000, 10, FACET_ESG_RETIRED | FACET_ENERGY_GC_CANCELLED);
    let avail_unmatched = make_lot(1800, EnergySourceClass::UnmatchedGridMix, 0, 3000, 10, FACET_ESG_AVAILABLE);
    let (t2_rcpt, t2_pin) = signed_receipt(TokenTranche::Tranche2EsgEnergyLot, &avail_solar, deal_id, 1_000, 2_000, 0x41);
    let (t3_rcpt, t3_pin) = signed_receipt(TokenTranche::Tranche3ReserveCompute, &avail_unmatched, deal_id, 1_000, 2_000, 0x42);

    // Tranche 1 restricted to RegionalCoopPar.
    let t1_ok = TransferGateRequest {
        tranche: TokenTranche::Tranche1WellfairCare, venue: VenueKind::RegionalCoopPar,
        ledger: &avail_solar, is_secondary_transfer: false, now_epoch: 1_500,
        warehouse_receipt: None, expected_deal_intent_id: None, trusted_custodian_pk_digests: &[],
    };
    assert_eq!(evaluate_tranche_transfer(&t1_ok).unwrap().venue_valuation_units.to_u128(), 5_624_000);
    assert_eq!(evaluate_tranche_transfer(&TransferGateRequest { venue: VenueKind::InstitutionalEsgDesk, ..t1_ok }), Err(FxBridgeError::Tranche1RestrictedToRegionalCoop));

    // Wave R1-B: FACET_ESG_FORWARD_COMMITTED rejected on InstitutionalEsgDesk; FACET_ESG_RETIRED rejected on ALL venues.
    let t2_fwd = TransferGateRequest {
        tranche: TokenTranche::Tranche2EsgEnergyLot, venue: VenueKind::InstitutionalEsgDesk,
        ledger: &fwd_solar, is_secondary_transfer: false, now_epoch: 1_500,
        warehouse_receipt: None, expected_deal_intent_id: None, trusted_custodian_pk_digests: &[],
    };
    assert_eq!(evaluate_tranche_transfer(&t2_fwd), Err(FxBridgeError::Thermodynamics(ThermodynamicsError::ForwardCommittedEsgFacet)));
    for venue in [VenueKind::RegionalCoopPar, VenueKind::InstitutionalEsgDesk, VenueKind::WholesaleBankDvp, VenueKind::ExternalCryptoFx] {
        let tranche = if venue == VenueKind::RegionalCoopPar { TokenTranche::Tranche1WellfairCare } else { TokenTranche::Tranche3ReserveCompute };
        let req = TransferGateRequest { tranche, venue, ledger: &retired_unmatched, is_secondary_transfer: false, now_epoch: 1_500, warehouse_receipt: None, expected_deal_intent_id: None, trusted_custodian_pk_digests: &[] };
        let exp = if venue == VenueKind::InstitutionalEsgDesk { ThermodynamicsError::IneligibleEnergySourceForEsgDesk } else { ThermodynamicsError::RetiredEsgFacet };
        assert_eq!(evaluate_tranche_transfer(&req), Err(FxBridgeError::Thermodynamics(exp)));
    }

    // Tranche 2 accepts FACET_ESG_AVAILABLE on InstitutionalEsgDesk, and requires receipt on WholesaleBankDvp!
    let t2_ok = TransferGateRequest { ledger: &avail_solar, ..t2_fwd };
    assert_eq!(evaluate_tranche_transfer(&t2_ok).unwrap().venue_valuation_units.to_u128(), 6_298_880);
    let t2_dvp_missing = TransferGateRequest { venue: VenueKind::WholesaleBankDvp, ..t2_ok };
    assert_eq!(evaluate_tranche_transfer(&t2_dvp_missing), Err(FxBridgeError::MissingWarehouseReceipt));
    let t2_dvp_ok = TransferGateRequest { warehouse_receipt: Some(&t2_rcpt), expected_deal_intent_id: Some(deal_id), trusted_custodian_pk_digests: &[t2_pin], ..t2_dvp_missing };
    assert!(evaluate_tranche_transfer(&t2_dvp_ok).unwrap().receipt_verified);

    // Tranche 3 requires signed warehouse receipt on WholesaleBankDvp and ExternalCryptoFx.
    let t3_ok = TransferGateRequest {
        tranche: TokenTranche::Tranche3ReserveCompute, venue: VenueKind::ExternalCryptoFx,
        ledger: &avail_unmatched, is_secondary_transfer: true, now_epoch: 1_500,
        warehouse_receipt: Some(&t3_rcpt), expected_deal_intent_id: Some(deal_id), trusted_custodian_pk_digests: &[t3_pin],
    };
    assert_eq!(evaluate_tranche_transfer(&t3_ok).unwrap().venue_valuation_units.to_u128(), 9_959_760);
    assert_eq!(evaluate_tranche_transfer(&TransferGateRequest { trusted_custodian_pk_digests: &[[0x99; 32]], ..t3_ok }), Err(FxBridgeError::UntrustedCustodianKey));
}

#[test]
fn unbundle_checks_microledger_id_sets_branch_q2_and_recomputes_crest_hashes() {
    use qualia_token_media::{
        branch_transition_signing_message, compile_vibe_crest_to_tier_a,
        da_custody_signing_message, AnchorDomain, BranchTransitionAuth, DaCustodyReceipt,
        DaMirrorAttestation, VibeCrestSpec, ACCESS_FLAG_ANCHOR128_OPTICAL,
        BRANCH_TRANSITION_MLDSA_CTX, DA_CUSTODY_MLDSA_CTX,
    };
    use qualia_vault::{encode_mldsa65_vk, ML_DSA_65_SIG_LEN};

    let mut lot = make_lot(1800, EnergySourceClass::TimeMatchedGridRenewable, 6500, 3000, 10, FACET_ESG_AVAILABLE | FACET_TAX_ESCROW_CLEARED);
    let qhash = CrestPreset::EsgContributionCrystal.ontology_qhash();
    let mut spec = VibeCrestSpec {
        preset: CrestPreset::EsgContributionCrystal,
        anchor_domain: AnchorDomain::DidQ42,
        subject_digest: [0x5Au8; 32],
        branch_q: 0,
        section_tag: 0x0306, // SEC_HOLO
        max_wgsl_steps: 64,
        lipschitz_q8_8: 256,
        attractor_count: 4,
        branch_count: 4,
        accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION | ACCESS_FLAG_ANCHOR128_OPTICAL,
        spectral_band_q16: [4850, 5200, 5900, 6500],
        qdnf_locator_hint: 0x0200,
        vibe_source_digest: [0x33u8; 32],
    };
    let mut buf0 = [0u8; 512];
    let c0 = compile_vibe_crest_to_tier_a(&spec, &[0x7Eu8; 64], &mut buf0).unwrap();
    spec.branch_q = 2;
    let mut buf2 = [0u8; 512];
    let c2 = compile_vibe_crest_to_tier_a(&spec, &[0x7Eu8; 64], &mut buf2).unwrap();
    let container2 = &buf2[..c2.container_len];

    let (auth_sk, auth_vk) = VaultMasterSeed::from_bytes([0x61; 32])
        .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 7, b"trans-auth");
    let auth_pk = encode_mldsa65_vk(&auth_vk);
    let auth_pin = *blake3::hash(&auth_pk).as_bytes();
    let tmsg = branch_transition_signing_message(
        qhash,
        &c0.crest_ref.crest_container_blake3,
        &c2.crest_ref.crest_container_blake3,
        0,
        2,
        1_800,
    );
    let tsig = auth_sk.sign_deterministic(&tmsg, BRANCH_TRANSITION_MLDSA_CTX).unwrap();
    let mut tsig_bytes = [0u8; ML_DSA_65_SIG_LEN];
    tsig_bytes.copy_from_slice(tsig.encode().as_slice());
    let auth = BranchTransitionAuth {
        authority_pk: &auth_pk,
        signature: &tsig_bytes,
        trusted_authority_pk_digests: &[auth_pin],
        epoch: 1_800,
    };

    let make_mirror = |seed_b: u8, sub: u64, shard_index: u8| {
        let (sk, vk) = VaultMasterSeed::from_bytes([seed_b; 32])
            .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, sub, b"da-mirror");
        let mirror_pk = encode_mldsa65_vk(&vk);
        let mirror_id = *blake3::hash(&mirror_pk).as_bytes();
        let msg = da_custody_signing_message(&c2.crest_ref.crest_container_blake3, 3, 5, 1_800, &mirror_id, shard_index);
        let sig = sk.sign_deterministic(&msg, DA_CUSTODY_MLDSA_CTX).unwrap();
        let mut signature = [0u8; ML_DSA_65_SIG_LEN];
        signature.copy_from_slice(sig.encode().as_slice());
        DaMirrorAttestation { mirror_id, shard_index, mirror_pk, signature }
    };
    let atts = [make_mirror(0x21, 1, 0), make_mirror(0x22, 2, 1), make_mirror(0x23, 3, 2)];
    let mirror_pins = [atts[0].mirror_id, atts[1].mirror_id, atts[2].mirror_id];
    let da_receipt = DaCustodyReceipt {
        container_blake3: c2.crest_ref.crest_container_blake3,
        threshold_k: 3,
        total_shards_m: 5,
        issued_epoch: 1_800,
        attestations: &atts,
    };

    let mut crest = c0.crest_ref;
    let prev_container = crest.crest_container_blake3;
    let prev_thumb = crest.inline_sdf_thumb_64;

    let mut tampered = lot;
    tampered.expended_millijoules += 1;
    assert_eq!(
        unbundle_retired_esg_facet(&mut tampered, &mut crest, container2, &auth, &da_receipt, &mirror_pins, 1_800, 60),
        Err(FxBridgeError::Thermodynamics(ThermodynamicsError::MicroledgerIdMismatch))
    );

    let rec = unbundle_retired_esg_facet(&mut lot, &mut crest, container2, &auth, &da_receipt, &mirror_pins, 1_800, 60).unwrap();
    assert_eq!((rec.updated_branch_q, crest.active_branch_q), (2, CREST_BRANCH_MATTED_RELIEF));
    assert_ne!(crest.crest_container_blake3, prev_container);
    assert_ne!(crest.inline_sdf_thumb_64, prev_thumb);
    assert_eq!(crest.inline_sdf_thumb_64, derive_inline_sdf_thumb(CrestPreset::EsgContributionCrystal, crest.token_ontology_qhash, 2));
    assert_eq!(
        unbundle_retired_esg_facet(&mut lot, &mut crest, container2, &auth, &da_receipt, &mirror_pins, 1_800, 60),
        Err(FxBridgeError::EsgFacetAlreadyRetired)
    );
}

#[test]
fn signed_warehouse_receipt_and_iso20022_dvp_lock_bindings() {
    let lot = make_lot(1200, EnergySourceClass::CurtailedOrOffGridSolar, 6500, 5000, 16, FACET_ESG_AVAILABLE);
    let deal_id = [0x88u8; 32];
    let (mut rcpt, r_pin) = signed_receipt(TokenTranche::Tranche3ReserveCompute, &lot, deal_id, 2_000, 3_000, 0x51);
    assert_eq!(verify_warehouse_receipt(&rcpt, TokenTranche::Tranche3ReserveCompute, &[0xFF; 32], lot.base_resource_floor_units, &deal_id, 2_500, &[r_pin]), Err(FxBridgeError::MicroledgerBindingMismatch));
    assert_eq!(verify_warehouse_receipt(&rcpt, TokenTranche::Tranche3ReserveCompute, &lot.microledger_id, LeU128::from_u64(1), &deal_id, 2_500, &[r_pin]), Err(FxBridgeError::LotUnitsBindingMismatch));
    assert_eq!(verify_warehouse_receipt(&rcpt, TokenTranche::Tranche3ReserveCompute, &lot.microledger_id, lot.base_resource_floor_units, &[0x01; 32], 2_500, &[r_pin]), Err(FxBridgeError::DealIntentBindingMismatch));
    rcpt.signature[0] ^= 0x01;
    assert_eq!(verify_warehouse_receipt(&rcpt, TokenTranche::Tranche3ReserveCompute, &lot.microledger_id, lot.base_resource_floor_units, &deal_id, 2_500, &[r_pin]), Err(FxBridgeError::InvalidMlDsaKeyOrSignature));

    let tax = evaluate_dual_leg_brokered_settlement(LeU128::from_u64(3_586_965), 150, 4_000, 1_000, 1_000, false).unwrap();
    let (s_sk, _) = VaultMasterSeed::from_bytes([0x61u8; 32]).derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 1, b"dvp");
    let mut lock = Iso20022DvpLock {
        pacs008_msg_digest: [0x12u8; 32], camt054_msg_digest: [0x34u8; 32],
        microledger_id: lot.microledger_id, deal_intent_id: deal_id, settler_pk_digest: [0u8; 32],
        settlement_rail_mode: SettlementRailMode::AtomicDvpDepositTokenOrCbdc.as_u8(),
        lock_flags: DVP_REQUIRED_ATOMIC_FLAGS, reserved_pad: [0u8; 6],
        lot_units: lot.base_resource_floor_units, gross_ex_gst: tax.agreed_gross_ex_gst,
        principal_rwt_escrow: tax.principal_rwt_escrow, broker_fee: tax.broker_fee,
        principal_gst_escrow: tax.principal_gst_escrow, broker_gst_escrow: tax.broker_gst_escrow,
        net_distributable_post_rwt: tax.net_distributable_post_rwt, buyer_cash_outlay: tax.total_buyer_cash_outlay,
        settled_epoch: 1_798_761_600, settler_public_key: [0u8; ML_DSA_65_PK_LEN],
        signature: [0u8; ML_DSA_65_SIG_LEN], trailing_pad: [0u8; 3],
    };
    let s_pin = sign_brokered_tax_dvp_lock(&mut lock, &s_sk).unwrap();
    assert!(verify_brokered_tax_dvp_lock(&lock, &tax, &lot.microledger_id, lot.base_resource_floor_units, &deal_id, &[s_pin]).is_ok());
    assert_eq!(verify_brokered_tax_dvp_lock(&lock, &tax, &lot.microledger_id, lot.base_resource_floor_units, &deal_id, &[[0x99; 32]]), Err(FxBridgeError::UntrustedSettlerKey));
    let mut bad_fee = lock;
    bad_fee.broker_fee = LeU128::from_u64(1);
    assert_eq!(verify_brokered_tax_dvp_lock(&bad_fee, &tax, &lot.microledger_id, lot.base_resource_floor_units, &deal_id, &[s_pin]), Err(FxBridgeError::DvpTaxResultMismatch));
}

fn build_tier_b_hmc_crest(
    ontology_qhash: u64,
    sem_payload: &[u8],
    inner_10d: &[u8],
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
    issuer_pk_digest: [u8; 32],
    out: &mut [u8],
) -> usize {
    let mk_ch = |sid: u8, off: u64, len: u64, stride: u32, payload: &[u8]| -> [u8; 64] {
        let mut c = [0u8; 64];
        c[0..4].copy_from_slice(b"HMCC"); c[4] = sid; c[6..8].copy_from_slice(&1u16.to_le_bytes());
        c[8..16].copy_from_slice(&off.to_le_bytes()); c[16..24].copy_from_slice(&len.to_le_bytes());
        c[24..28].copy_from_slice(&stride.to_le_bytes());
        c[32..64].copy_from_slice(blake3::hash(payload).as_bytes());
        c
    };
    let (off0, off1, off_f) = (4_096usize, 8_192usize, 12_288usize);
    let flen = 72 + ML_DSA_65_SIG_LEN;
    let total = off_f + flen;
    assert!(sem_payload.len() <= 4_096 && inner_10d.len() <= 4_096 && out.len() >= total);
    out[..total].fill(0);
    let ch0 = mk_ch(0x20, off0 as u64, sem_payload.len() as u64, 48, sem_payload);
    let ch1 = mk_ch(0x21, off1 as u64, inner_10d.len() as u64, 0, inner_10d);
    let leaf = |idx: u16, ch: &[u8; 64]| {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-hmc-kit/merkle-leaf/v2\0"); h.update(&idx.to_le_bytes()); h.update(ch);
        *h.finalize().as_bytes()
    };
    let mut nh = blake3::Hasher::new();
    nh.update(b"qualia-hmc-kit/merkle-node/v2\0"); nh.update(&leaf(0, &ch0)); nh.update(&leaf(1, &ch1));
    let mut rh = blake3::Hasher::new();
    rh.update(b"qualia-hmc-kit/merkle-root/v2\0"); rh.update(&2u16.to_le_bytes()); rh.update(nh.finalize().as_bytes());
    let merkle_root = *rh.finalize().as_bytes();
    let mut sh = blake3::Hasher::new();
    sh.update(b"qualia-hmc-kit/hmc1-sig/v1\0");
    sh.update(&1u16.to_le_bytes()); sh.update(&1u16.to_le_bytes()); sh.update(&1u16.to_le_bytes());
    sh.update(&3u16.to_le_bytes()); sh.update(&4_096u32.to_le_bytes()); sh.update(&(total as u64).to_le_bytes());
    sh.update(&ontology_qhash.to_le_bytes()); sh.update(&merkle_root); sh.update(&issuer_pk_digest);
    let sig = issuer_sk.sign_deterministic(sh.finalize().as_bytes(), b"qualia-hmc-kit/merkle-footer/v1").unwrap();
    let mut fbuf = [0u8; 72 + ML_DSA_65_SIG_LEN];
    fbuf[0..4].copy_from_slice(b"HMF1"); fbuf[4..6].copy_from_slice(&2u16.to_le_bytes());
    fbuf[8..40].copy_from_slice(&merkle_root); fbuf[40..72].copy_from_slice(&issuer_pk_digest);
    fbuf[72..].copy_from_slice(sig.encode().as_slice());
    let chf = mk_ch(0xFF, off_f as u64, flen as u64, 0, &fbuf);
    out[0..4].copy_from_slice(b"HMC1"); out[4..6].copy_from_slice(&1u16.to_le_bytes());
    out[6..8].copy_from_slice(&1u16.to_le_bytes()); out[8..10].copy_from_slice(&1u16.to_le_bytes());
    out[10..12].copy_from_slice(&3u16.to_le_bytes()); out[12..16].copy_from_slice(&4_096u32.to_le_bytes());
    out[16..24].copy_from_slice(&128u64.to_le_bytes()); out[24..32].copy_from_slice(&(total as u64).to_le_bytes());
    out[32..64].copy_from_slice(&merkle_root); out[64..96].copy_from_slice(&issuer_pk_digest);
    out[96..104].copy_from_slice(&ontology_qhash.to_le_bytes());
    out[128..192].copy_from_slice(&ch0); out[192..256].copy_from_slice(&ch1); out[256..320].copy_from_slice(&chf);
    out[off0..off0 + sem_payload.len()].copy_from_slice(sem_payload);
    out[off1..off1 + inner_10d.len()].copy_from_slice(inner_10d);
    out[off_f..total].copy_from_slice(&fbuf);
    total
}

#[test]
fn unbundle_tier_b_hmc_with_pinned_issuer_and_fail_closed_missing_key() {
    extern crate alloc;
    use alloc::vec;
    use qualia_token_media::{
        branch_transition_signing_message, compile_vibe_crest_to_tier_a, da_custody_signing_message,
        AnchorDomain, BranchTransitionAuth, DaCustodyReceipt, DaMirrorAttestation, VibeCrestSpec,
        ACCESS_FLAG_ANCHOR128_OPTICAL, BRANCH_TRANSITION_MLDSA_CTX, CONTAINER_FORMAT_HMC_V1_1,
        DA_CUSTODY_MLDSA_CTX,
    };
    let mut lot = make_lot(1800, EnergySourceClass::TimeMatchedGridRenewable, 6500, 3000, 10, FACET_ESG_AVAILABLE | FACET_TAX_ESCROW_CLEARED);
    let qhash = CrestPreset::EsgContributionCrystal.ontology_qhash();
    let mut spec = VibeCrestSpec {
        preset: CrestPreset::EsgContributionCrystal, anchor_domain: AnchorDomain::DidQ42,
        subject_digest: [0x5Au8; 32], branch_q: 0, section_tag: 0x0306, max_wgsl_steps: 64,
        lipschitz_q8_8: 256, attractor_count: 4, branch_count: 4,
        accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION | ACCESS_FLAG_ANCHOR128_OPTICAL,
        spectral_band_q16: [4850, 5200, 5900, 6500], qdnf_locator_hint: 0x0200, vibe_source_digest: [0x33u8; 32],
    };
    let mut b0 = [0u8; 512]; let c0 = compile_vibe_crest_to_tier_a(&spec, &[0x7Eu8; 64], &mut b0).unwrap();
    spec.branch_q = 2;
    let mut b2 = [0u8; 512]; let c2 = compile_vibe_crest_to_tier_a(&spec, &[0x7Eu8; 64], &mut b2).unwrap();
    let (iss_sk, iss_vk) = VaultMasterSeed::from_bytes([0x71; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 3, b"hmc-iss");
    let iss_pin = *blake3::hash(&encode_mldsa65_vk(&iss_vk)).as_bytes();
    let mut hmc0 = vec![0u8; 20_480];
    let h0_len = build_tier_b_hmc_crest(qhash, &[0x55; 96], &b0[..c0.container_len], &iss_sk, iss_pin, &mut hmc0);
    let mut hmc2 = vec![0u8; 20_480];
    let h2_len = build_tier_b_hmc_crest(qhash, &[0x55; 96], &b2[..c2.container_len], &iss_sk, iss_pin, &mut hmc2);
    let (h0_b3, h2_b3) = (*blake3::hash(&hmc0[..h0_len]).as_bytes(), *blake3::hash(&hmc2[..h2_len]).as_bytes());
    let (auth_sk, auth_vk) = VaultMasterSeed::from_bytes([0x61; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 7, b"trans-auth");
    let auth_pk = encode_mldsa65_vk(&auth_vk);
    let auth_pin = *blake3::hash(&auth_pk).as_bytes();
    let tmsg = branch_transition_signing_message(qhash, &h0_b3, &h2_b3, 0, 2, 1_800);
    let mut tsig = [0u8; ML_DSA_65_SIG_LEN];
    tsig.copy_from_slice(auth_sk.sign_deterministic(&tmsg, BRANCH_TRANSITION_MLDSA_CTX).unwrap().encode().as_slice());
    let auth = BranchTransitionAuth { authority_pk: &auth_pk, signature: &tsig, trusted_authority_pk_digests: &[auth_pin], epoch: 1_800 };
    let make_m = |sb: u8, sub: u64, sh: u8| {
        let (sk, vk) = VaultMasterSeed::from_bytes([sb; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, sub, b"da-mirror");
        let mirror_pk = encode_mldsa65_vk(&vk); let mirror_id = *blake3::hash(&mirror_pk).as_bytes();
        let msg = da_custody_signing_message(&h2_b3, 3, 5, 1_800, &mirror_id, sh);
        let mut signature = [0u8; ML_DSA_65_SIG_LEN];
        signature.copy_from_slice(sk.sign_deterministic(&msg, DA_CUSTODY_MLDSA_CTX).unwrap().encode().as_slice());
        DaMirrorAttestation { mirror_id, shard_index: sh, mirror_pk, signature }
    };
    let atts = [make_m(0x21, 1, 0), make_m(0x22, 2, 1), make_m(0x23, 3, 2)];
    let pins = [atts[0].mirror_id, atts[1].mirror_id, atts[2].mirror_id];
    let da = DaCustodyReceipt { container_blake3: h2_b3, threshold_k: 3, total_shards_m: 5, issued_epoch: 1_800, attestations: &atts };
    let mut crest = SemanticTokenCrestRef { crest_container_blake3: h0_b3, container_byte_len: h0_len as u32, container_format: CONTAINER_FORMAT_HMC_V1_1, ..c0.crest_ref };
    // Stream 0x21 carrying branch_q == 0 MUST be rejected even with valid issuer + transition auth + DA receipt.
    let stale_msg = branch_transition_signing_message(qhash, &h0_b3, &h0_b3, 0, 2, 1_800);
    let mut stale_sig = [0u8; ML_DSA_65_SIG_LEN];
    stale_sig.copy_from_slice(auth_sk.sign_deterministic(&stale_msg, BRANCH_TRANSITION_MLDSA_CTX).unwrap().encode().as_slice());
    let stale_auth = BranchTransitionAuth { authority_pk: &auth_pk, signature: &stale_sig, trusted_authority_pk_digests: &[auth_pin], epoch: 1_800 };
    let stale_atts = [make_m(0x21, 1, 0), make_m(0x22, 2, 1), make_m(0x23, 3, 2)].map(|mut a| {
        let sb = if a.shard_index == 0 { 0x21 } else if a.shard_index == 1 { 0x22 } else { 0x23 };
        let (sk, _) = VaultMasterSeed::from_bytes([sb; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, a.shard_index as u64 + 1, b"da-mirror");
        let msg = da_custody_signing_message(&h0_b3, 3, 5, 1_800, &a.mirror_id, a.shard_index);
        a.signature.copy_from_slice(sk.sign_deterministic(&msg, DA_CUSTODY_MLDSA_CTX).unwrap().encode().as_slice());
        a
    });
    let stale_da = DaCustodyReceipt { container_blake3: h0_b3, threshold_k: 3, total_shards_m: 5, issued_epoch: 1_800, attestations: &stale_atts };
    assert_eq!(unbundle_retired_esg_facet_with_issuer(&mut lot, &mut crest, &hmc0[..h0_len], &stale_auth, &stale_da, &pins, Some(&iss_vk), &[iss_pin], 1_800, 60), Err(FxBridgeError::UnauthorizedCrestTransition(StudioError::TransitionContainerMismatch)));
    assert_eq!(lot.facet_status_mask & FACET_ESG_STATE_MASK, FACET_ESG_AVAILABLE);
    // Stream 0x20 starting with Q42V magic and stale branch_q == 0 MUST also be rejected.
    let mut hmc_bad20 = vec![0u8; 20_480];
    let bad20_len = build_tier_b_hmc_crest(qhash, &b0[64..128], &b2[..c2.container_len], &iss_sk, iss_pin, &mut hmc_bad20);
    let bad20_b3 = *blake3::hash(&hmc_bad20[..bad20_len]).as_bytes();
    assert_eq!(unbundle_retired_esg_facet_with_issuer(&mut lot, &mut crest, &hmc_bad20[..bad20_len], &stale_auth, &DaCustodyReceipt { container_blake3: bad20_b3, ..stale_da }, &pins, Some(&iss_vk), &[iss_pin], 1_800, 60), Err(FxBridgeError::UnauthorizedCrestTransition(StudioError::TransitionContainerMismatch)));
    assert_eq!(unbundle_retired_esg_facet(&mut lot, &mut crest, &hmc2[..h2_len], &auth, &da, &pins, 1_800, 60), Err(FxBridgeError::CrestValidationFailed(TokenMediaError::MissingIssuerKey)));
    let rec = unbundle_retired_esg_facet_with_issuer(&mut lot, &mut crest, &hmc2[..h2_len], &auth, &da, &pins, Some(&iss_vk), &[iss_pin], 1_800, 60).unwrap();
    assert_eq!((rec.updated_branch_q, crest.active_branch_q, crest.crest_container_blake3), (2, CREST_BRANCH_MATTED_RELIEF, h2_b3));
}
