// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

extern crate std;

use std::boxed::Box;
use std::vec;
use std::vec::Vec;
use hmc_kit::{write_tier_b_hmc, HmcStreamInput, STREAM_ID_TOKEN_SEMANTICS_Q42};
use ml_dsa::{ExpandedSigningKey, MlDsa65};
use qualia_snow::{SNOW_ALPHA, SNOW_K};
use qualia_vault::{encode_mldsa65_vk, CanonicalCborWriter, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN};

use super::*;
use crate::assurance::{compute_package_signing_digest, write_package_cbor};

fn key_and_pin(seed: u8) -> (Box<ExpandedSigningKey<MlDsa65>>, [u8; ML_DSA_65_PK_LEN], [u8; 32]) {
    let sk = Box::new(ExpandedSigningKey::<MlDsa65>::from_seed(&[seed; 32].into()));
    let pk = encode_mldsa65_vk(&sk.verifying_key().clone());
    (sk, pk, *blake3::hash(&pk).as_bytes())
}

fn sorted_members(n: usize) -> [[u8; 32]; 32] {
    let mut members = [[0u8; 32]; 32];
    for (i, slot) in members.iter_mut().take(n).enumerate() {
        slot[0] = (i as u8) + 1;
        slot[31] = 0x5A;
    }
    members
}

fn sorted_cohort(n: usize) -> ([[u8; 32]; 32], [u8; 32]) {
    let members = sorted_members(n);
    let commit = compute_cohort_commitment(&members[..n]).unwrap();
    (members, commit)
}

fn make_hmc(sk: &ExpandedSigningKey<MlDsa65>) -> (Box<ml_dsa::VerifyingKey<MlDsa65>>, Vec<u8>, usize, [u8; 32]) {
    let vk = Box::new(sk.verifying_key().clone());
    let mut buf = vec![0u8; 16_384];
    let streams = [HmcStreamInput { stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42, codec: 0, flags: 0, stride_bytes: 48, payload: &[0x42; 96] }];
    let len = write_tier_b_hmc(&streams, 77, 0, sk, &vk, &mut buf).unwrap();
    let root = hmc_kit::verify_tier_b_hmc(&buf[..len], &vk).unwrap().header.merkle_root;
    (vk, buf, len, root)
}

fn make_quorum(pouw_hash: [u8; 32], epoch: u64) -> (Vec<(qualia_snow::AttestedQuorumTicket, [u8; ML_DSA_65_PK_LEN])>, [[u8; 32]; SNOW_K]) {
    let mut pins = [[0u8; 32]; SNOW_K];
    let mut sks = [0u8; SNOW_K];
    for i in 0..SNOW_K {
        let seed = 0x50u8.wrapping_add(i as u8);
        sks[i] = seed;
        pins[i] = key_and_pin(seed).2;
    }
    let mut tickets = Vec::with_capacity(SNOW_ALPHA);
    for i in 0..SNOW_ALPHA {
        let (sk, _, _) = key_and_pin(sks[i]);
        let mut tid = [0u8; 32];
        tid[0] = (i as u8) + 1;
        tid[1..9].copy_from_slice(&epoch.to_le_bytes());
        tickets.push(sign_esg_quorum_ticket(pouw_hash, tid, epoch, epoch + 100, 0x0620, &sk).unwrap());
    }
    (tickets, pins)
}

fn buyer_sig(sk: &ExpandedSigningKey<MlDsa65>, lot: &DualFacetVitalIssuance, req: &EsgRetirementRequest) -> [u8; ML_DSA_65_SIG_LEN] {
    let sig = sk.sign_deterministic(&compute_retirement_signing_digest(lot, req), CTX_ESG_RETIREMENT_BUYER).unwrap();
    let mut out = [0u8; ML_DSA_65_SIG_LEN];
    out.copy_from_slice(sig.encode().as_slice());
    out
}

#[test]
fn issuance_signed_override_taxonomy_cohort_and_double_retirement_protection() {
    let (fid_sk, _, fid_pin) = key_and_pin(0xA1);
    let (buyer_sk, buyer_pk, buyer_pin) = key_and_pin(0xB2);
    let members24 = sorted_members(24);
    let (members25, commit25) = sorted_cohort(25);
    let (stew_sk, _, stew_pin) = key_and_pin(0xC3);
    let (hmc_vk, hmc_buf, hmc_len, hmc_root) = make_hmc(&stew_sk);
    let base_mask = (SDG_07_CLEAN_ENERGY | SDG_13_CLIMATE_ACTION | SDG_15_LIFE_ON_LAND | ASSA_5000_ALIGNMENT | ISSA_5000_ALIGNMENT) as u64;
    let fid_pins = [fid_pin];

    assert_eq!(compute_cohort_commitment(&members24[..24]), Err(EsgError::CohortTooSmall { count: 24, min: 25 }));
    let mut bad_netting = NonNettingAttestation::canonical_clean_hands();
    bad_netting.covenant_digest = [0x99u8; 32];
    assert_eq!(bad_netting.validate(), Err(EsgError::InvalidCovenantDigest));

    let base_req = DualFacetIssuanceRequest {
        worker_mutual_credit_id: [0x11u8; 32],
        credit_domain_iri_id: q_hash("https://ns.webcivics.net/vital-work#EcologicalStewardship"),
        spendable_micro_units: LeU128::from_u64(1_381_370), cohort_geohash_coarse: 0x0620_2612,
        cohort_contributor_count: 25, cohort_membership_commitment: commit25,
        cohort_member_digests: &members25[..25], hmc_assurance_bundle_root: hmc_root,
        sdg_and_aasb_taxonomy_mask: base_mask, reporting_period_code: REPORTING_PERIOD_FY2026_27,
        energy_source_class: EnergySourceClass::UnmatchedGridMix, now_epoch: 1_798_700_000,
        humanitarian_override: None, trusted_fiduciary_pk_digests: &fid_pins, forward_committed: false,
    };
    assert_eq!(issue_dual_facet_esg_lot(&base_req), Err(EsgError::UnmatchedGridMixIneligible));
    assert_eq!(issue_dual_facet_esg_lot(&DualFacetIssuanceRequest { sdg_and_aasb_taxonomy_mask: base_mask | 0x8000, energy_source_class: EnergySourceClass::CurtailedOrOffGridSolar, ..base_req }), Err(EsgError::UndefinedTaxonomyBits));
    let override_cred = Box::new(FiduciaryOverrideCredential::sign([0x11u8; 32], commit25, REPORTING_PERIOD_FY2026_27, 1_798_600_000, 1_798_800_000, &fid_sk).unwrap());
    assert!(issue_dual_facet_esg_lot(&DualFacetIssuanceRequest { humanitarian_override: Some(&override_cred), ..base_req }).is_ok());

    let mut lot = issue_dual_facet_esg_lot(&DualFacetIssuanceRequest { energy_source_class: EnergySourceClass::CurtailedOrOffGridSolar, ..base_req }).unwrap();
    let cloned_lot = lot;
    forward_commit_esg_lot(&mut lot).unwrap();
    assert_eq!(forward_commit_esg_lot(&mut lot), Err(EsgError::AlreadyForwardCommitted));

    let (pouw_hash, retired_at) = ([0x44u8; 32], 1_798_761_600u64);
    let (tickets, q_pins) = make_quorum(pouw_hash, retired_at);
    let mut reg_slots = [[0u8; 32]; 8];
    let mut reg = RetiredLotRegistry::new(&mut reg_slots);

    let wrong_period = EsgRetirementRequest {
        buyer_entity_commitment: buyer_pin, reporting_period_code: REPORTING_PERIOD_FY2026_27 + 1,
        pouw_checkpoint_hash: pouw_hash, retired_at_epoch: retired_at,
        non_netting: NonNettingAttestation::canonical_clean_hands(),
        cohort_membership_commitment: commit25,
        energy_source_class: EnergySourceClass::CurtailedOrOffGridSolar,
    };
    let fin_bad = RetirementFinalityProof {
        buyer_vk_bytes: buyer_pk, buyer_signature: buyer_sig(&buyer_sk, &lot, &wrong_period),
        finality_epoch: retired_at, quorum_tickets: &tickets, trusted_quorum_pks: &q_pins,
    };
    assert_eq!(retire_esg_lot(&mut lot, &wrong_period, &fin_bad, &mut reg), Err(EsgError::ReportingPeriodMismatch));

    let ret_req = EsgRetirementRequest { reporting_period_code: REPORTING_PERIOD_FY2026_27, ..wrong_period };
    let fin_ok = RetirementFinalityProof {
        buyer_signature: buyer_sig(&buyer_sk, &lot, &ret_req), ..fin_bad
    };
    // Reject forged lot_id, zero worker_mutual_credit_id, zero hmc root, and zero spendable units.
    assert_eq!(retire_esg_lot(&mut DualFacetVitalIssuance { esg_contribution_lot_id: [0x99u8; 32], ..lot }, &ret_req, &fin_ok, &mut reg), Err(EsgError::DigestMismatch));
    assert_eq!(retire_esg_lot(&mut DualFacetVitalIssuance { worker_mutual_credit_id: [0u8; 32], ..lot }, &ret_req, &fin_ok, &mut reg), Err(EsgError::EmptyRequiredField));
    assert_eq!(retire_esg_lot(&mut DualFacetVitalIssuance { hmc_assurance_bundle_root: [0u8; 32], ..lot }, &ret_req, &fin_ok, &mut reg), Err(EsgError::EmptyRequiredField));
    assert_eq!(retire_esg_lot(&mut DualFacetVitalIssuance { spendable_micro_units: LeU128::ZERO, ..lot }, &ret_req, &fin_ok, &mut reg), Err(EsgError::ZeroSpendableUnits));

    let cert = retire_esg_lot(&mut lot, &ret_req, &fin_ok, &mut reg).unwrap();
    assert_eq!(lot.state(), Some(EsgRetirementState::PermanentlyRetired));
    // Double-retirement blocked even with a cloned unretired copy!
    let mut clone_mut = cloned_lot;
    assert_eq!(retire_esg_lot(&mut clone_mut, &ret_req, &fin_ok, &mut reg), Err(EsgError::AlreadyRetired));

    // Full cross-checked assurance bundle + pinned HMC + PoUW finality verification.
    let mut bad_cert = cert;
    bad_cert.cohort_geohash_coarse ^= 1;
    assert_eq!(build_and_sign_assurance_package(&lot, &bad_cert, EnergySourceClass::CurtailedOrOffGridSolar, commit25, &stew_sk, &fid_sk), Err(EsgError::DigestMismatch));

    let pkg = Box::new(build_and_sign_assurance_package(&lot, &cert, EnergySourceClass::CurtailedOrOffGridSolar, commit25, &stew_sk, &fid_sk).unwrap());
    let mut buf = vec![0u8; ASSURANCE_BUNDLE_MAX_BYTES];
    let len = encode_assurance_bundle_bytes(&pkg, &mut buf).unwrap();
    let summary = verify_assurance_bundle_pinned(&buf[..len], &[stew_pin], &[fid_pin], &hmc_buf[..hmc_len], &hmc_vk, &tickets, &q_pins, retired_at).unwrap();
    assert_eq!((summary.cohort_contributor_count, summary.forbids_internal_netting), (25, 1));
    assert_eq!(verify_assurance_bundle_pinned(&buf[..len], &[fid_pin], &[fid_pin], &hmc_buf[..hmc_len], &hmc_vk, &tickets, &q_pins, retired_at), Err(EsgError::UntrustedSigner));

    let mut bad_hmc = hmc_buf.clone();
    bad_hmc[0x1000] ^= 0x01;
    assert_eq!(verify_assurance_bundle_pinned(&buf[..len], &[stew_pin], &[fid_pin], &bad_hmc[..hmc_len], &hmc_vk, &tickets, &q_pins, retired_at), Err(EsgError::InvalidHmcContainer));
    assert_eq!(verify_assurance_bundle_pinned(&buf[..len], &[stew_pin], &[fid_pin], &hmc_buf[..hmc_len], &hmc_vk, &tickets[..13], &q_pins, retired_at), Err(EsgError::InvalidFinalityProof));
}

#[test]
fn sdg3_lot_rejects_undefined_bits_and_tampered_cbor_fails() {
    let (members, commit) = sorted_cohort(32);
    let base = Sdg3OpenMedicineLotRequest {
        worker_mutual_credit_id: [0x55u8; 32],
        open_commons_license_qhash: q_hash("https://ns.webcivics.net/license#HealthCommonsOpenMedicine"),
        screening_tickets: 500_000, energy_source_class: EnergySourceClass::CurtailedOrOffGridSolar,
        exergy_recovered_bps: 6_500, vital_work_hours: 10, cohort_geohash_coarse: 0x0620_0001,
        cohort_contributor_count: 32, cohort_membership_commitment: commit,
        cohort_member_digests: &members[..32], hmc_assurance_bundle_root: [0x66u8; 32],
        extra_taxonomy_mask: SDG_07_CLEAN_ENERGY, reporting_period_code: REPORTING_PERIOD_FY2026_27,
        now_epoch: 1_798_700_000, humanitarian_override: None, trusted_fiduciary_pk_digests: &[],
        forward_committed: true,
    };
    assert_eq!(issue_sdg3_open_medicine_lot(&Sdg3OpenMedicineLotRequest { extra_taxonomy_mask: 0x4000, ..base }).unwrap_err(), EsgError::UndefinedTaxonomyBits);
    let (lot, floor) = issue_sdg3_open_medicine_lot(&base).unwrap();
    assert!(lot.has_taxonomy_bit(SDG_03_OPEN_MEDICINE_SCREENING));
    assert_eq!((floor.energy_micro_kwh, floor.energy_cost_nano_aud), (62_500_000, 437_500_000));

    let (stew_sk, stew_pk, _) = key_and_pin(0xD1);
    let (fid_sk, fid_pk, _) = key_and_pin(0xD2);
    let mut forged_lot = lot;
    forged_lot.retirement_state = RETIREMENT_PERMANENTLY_RETIRED;
    forged_lot.esg_contribution_lot_id = [0x99u8; 32];
    let digest = compute_package_signing_digest(ASSURANCE_BUNDLE_VERSION, &forged_lot, EnergySourceClass::CurtailedOrOffGridSolar as u8, &commit, &[0x71; 32], &[0x72; 32], 1_798_761_600, &NonNettingAttestation::canonical_clean_hands());
    let mut s_sig = [0u8; ML_DSA_65_SIG_LEN];
    let mut f_sig = [0u8; ML_DSA_65_SIG_LEN];
    s_sig.copy_from_slice(stew_sk.sign_deterministic(&digest, CTX_ESG_ASSURANCE).unwrap().encode().as_slice());
    f_sig.copy_from_slice(fid_sk.sign_deterministic(&digest, CTX_ESG_ASSURANCE).unwrap().encode().as_slice());
    let bad_pkg = Box::new(AuditorAssurancePackage {
        version: ASSURANCE_BUNDLE_VERSION, lot: forged_lot, energy_source_class: EnergySourceClass::CurtailedOrOffGridSolar as u8,
        cohort_membership_commitment: commit, buyer_entity_commitment: [0x71; 32], pouw_checkpoint_hash: [0x72; 32],
        retired_at_epoch: 1_798_761_600, non_netting: NonNettingAttestation::canonical_clean_hands(),
        steward_public_key: stew_pk, steward_signature: s_sig, fiduciary_public_key: fid_pk, fiduciary_signature: f_sig,
    });
    let mut buf = vec![0u8; ASSURANCE_BUNDLE_MAX_BYTES];
    let len = write_package_cbor(&bad_pkg, &mut buf).unwrap();
    assert_eq!(verify_assurance_bundle_bytes_unpinned_debug(&buf[..len]), Err(EsgError::DigestMismatch));

    let mut dup_buf = [0u8; 128];
    let mut w = CanonicalCborWriter::new(&mut dup_buf);
    w.write_cbor_ld_tag().unwrap();
    w.write_map_len(23).unwrap();
    w.write_tstr("buy").unwrap();
    w.write_bstr(&[0x71u8; 32]).unwrap();
    w.write_tstr("buy").unwrap();
    w.write_bstr(&[0x71u8; 32]).unwrap();
    let dup_len = w.len();
    assert_eq!(verify_assurance_bundle_bytes_unpinned_debug(&dup_buf[..dup_len]), Err(EsgError::UnsortedOrDuplicateCborKey));
}
