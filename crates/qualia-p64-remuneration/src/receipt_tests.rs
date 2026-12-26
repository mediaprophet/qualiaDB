// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;
use crate::{
    compute_u_p64, compute_u_q42, evaluate_agent_obligation,
    CartridgeLedgerConfig, CartridgeRecoupmentLedger, ContributionPoolWeights,
    P64AgentObligationClass, Q42LineageUsage, Q42LineageWeights, SpecialistActivationSpan,
};
use qualia_license::{
    sign_steward_ticket_attestation, BlindedHumanitarianCredential, LicenseCallerClass,
    StewardTicketAttestation,
};
use qualia_tax::{JurisdictionalVerdict, TaxError};
use qualia_vault::{VaultBranch, VaultMasterSeed};

fn test_draft(obligation: u64, splits: [u64; 4], flags: u16) -> InvocationReceiptDraft {
    InvocationReceiptDraft {
        cartridge_sha256: [0xA1u8; 32],
        obligation_due: LeU128::from_u64(obligation),
        pool_splits: splits.map(LeU128::from_u64),
        u_p64: 320,
        u_q42: 80,
        epoch: 1_800_000_000,
        nonce: 7,
        host_tier_id: ComputeWeightTier::Mid4b12b.as_u8(),
        recoupment_phase: RecoupmentPhase::ActiveRecoupment.as_u8(),
        flags,
    }
}

#[test]
fn receipt_pinned_verification_flags_and_tamper_rejections() {
    let (sk, vk) = VaultMasterSeed::from_bytes([0x21u8; 32])
        .derive_mldsa65_keypair(VaultBranch::CommercialContracts, 1, b"p64");
    let pin = issuer_pk_digest_of(&vk);
    let (_, rogue_vk) = VaultMasterSeed::from_bytes([0x99u8; 32])
        .derive_mldsa65_keypair(VaultBranch::CommercialContracts, 0, b"rogue");
    let rogue_pin = issuer_pk_digest_of(&rogue_vk);

    let receipt = sign_invocation_receipt(&test_draft(100_000, [40_000, 20_000, 15_000, 25_000], 0), &sk).unwrap();
    verify_invocation_receipt_pinned(&receipt, &vk, &pin).unwrap();
    assert_eq!(verify_invocation_receipt_pinned(&receipt, &rogue_vk, &rogue_pin), Err(RemunerationError::UntrustedReceiptIssuer));
    assert_eq!(verify_invocation_receipt_pinned(&receipt, &rogue_vk, &pin), Err(RemunerationError::UntrustedReceiptIssuer));
    assert_eq!(verify_invocation_receipt_pinned(&receipt, &vk, &rogue_pin), Err(RemunerationError::UntrustedReceiptIssuer));

    let mut bad_pad = receipt; bad_pad.reserved_pad[0] = 1;
    assert_eq!(verify_invocation_receipt_pinned(&bad_pad, &vk, &pin), Err(RemunerationError::NonZeroPadding));
    let mut bad_tail = receipt; bad_tail.trailing_pad[2] = 1;
    assert_eq!(verify_invocation_receipt_pinned(&bad_tail, &vk, &pin), Err(RemunerationError::NonZeroPadding));
    let mut bad_flags = receipt; bad_flags.flags = 1 << 15;
    assert_eq!(verify_invocation_receipt_pinned(&bad_flags, &vk, &pin), Err(RemunerationError::InvalidReceiptFlags));
    let mut bad_sum = receipt; bad_sum.obligation_due = LeU128::from_u64(100_001);
    assert_eq!(verify_invocation_receipt_pinned(&bad_sum, &vk, &pin), Err(RemunerationError::PoolConservationMismatch));
    let mut bad_bal = receipt; bad_bal.obligation_due = LeU128::from_u64(100_001); bad_bal.pool_splits[0] = LeU128::from_u64(40_001);
    assert_eq!(verify_invocation_receipt_pinned(&bad_bal, &vk, &pin), Err(RemunerationError::InvalidMlDsaSignature));
    let mut bad_sig = receipt; bad_sig.mldsa_sig[12] ^= 0x40;
    assert_eq!(verify_invocation_receipt_pinned(&bad_sig, &vk, &pin), Err(RemunerationError::InvalidMlDsaSignature));

    // Zero cartridge_sha256 and zero nonce rejected.
    let mut zero_cart = test_draft(10, [10, 0, 0, 0], 0); zero_cart.cartridge_sha256 = [0; 32];
    assert_eq!(sign_invocation_receipt(&zero_cart, &sk), Err(RemunerationError::InvalidCartridgeDigest));
    let mut zero_nonce = test_draft(10, [10, 0, 0, 0], 0); zero_nonce.nonce = 0;
    assert_eq!(sign_invocation_receipt(&zero_nonce, &sk), Err(RemunerationError::ZeroNonce));

    // Contradictory flags rejected.
    assert_eq!(sign_invocation_receipt(&test_draft(10, [10, 0, 0, 0], RECEIPT_FLAG_EXEMPT_ZERO_FEE), &sk), Err(RemunerationError::ExemptFeeViolation));
    assert_eq!(sign_invocation_receipt(&test_draft(10, [10, 0, 0, 0], RECEIPT_FLAG_NON_COMMERCIAL_CIVIC), &sk), Err(RemunerationError::ExemptFeeViolation));
    assert_eq!(sign_invocation_receipt(&test_draft(0, [0, 0, 0, 0], RECEIPT_FLAG_NON_COMMERCIAL_CIVIC), &sk), Err(RemunerationError::InvalidReceiptFlags));
    assert_eq!(sign_invocation_receipt(&test_draft(0, [0, 0, 0, 0], RECEIPT_FLAG_EXEMPT_ZERO_FEE | RECEIPT_FLAG_CAP_STRADDLED), &sk), Err(RemunerationError::InvalidReceiptFlags));
    assert_eq!(sign_invocation_receipt(&test_draft(10, [10, 0, 0, 0], RECEIPT_FLAG_CAP_STRADDLED), &sk), Err(RemunerationError::InvalidReceiptFlags));
    let mut sunset_active = test_draft(10, [10, 0, 0, 0], RECEIPT_FLAG_RECOUPED_SUNSET);
    assert_eq!(sign_invocation_receipt(&sunset_active, &sk), Err(RemunerationError::InvalidReceiptFlags));
    sunset_active.recoupment_phase = RecoupmentPhase::CommonsMaintenance.as_u8();
    assert_eq!(sign_invocation_receipt(&sunset_active, &sk), Err(RemunerationError::MissingThresholdCertificate));
}

#[test]
fn recouped_sunset_requires_valid_threshold_certificate() {
    let (sk, vk) = VaultMasterSeed::from_bytes([0x41u8; 32])
        .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 2, b"sunset-iss");
    let pin = issuer_pk_digest_of(&vk);
    let cart = [0xA9u8; 32];
    let cap = LeU128::from_u64(5_000);
    let final_vertex = [0xF1u8; 32];
    let subject = sunset_subject_digest(&cart, cap, &final_vertex);

    let mut atts: [Option<StewardTicketAttestation>; 14] = [None; 14];
    let mut trusted = [[0u8; 32]; 14];
    for i in 0..14usize {
        let (s_sk, s_vk) = VaultMasterSeed::from_bytes([0x70u8 + i as u8; 32])
            .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, i as u64 + 1, b"steward");
        trusted[i] = issuer_pk_digest_of(&s_vk);
        atts[i] = Some(sign_steward_ticket_attestation(
            subject, [0xB0u8 + i as u8; 32], 1_799_999_000, 1_800_005_000, 0x0042_0001, &s_sk,
        ).unwrap());
    }
    let att_vals: [StewardTicketAttestation; 14] = core::array::from_fn(|i| atts[i].unwrap());
    let cert = ThresholdRecoupmentCertificate {
        artifact_merkle_root: cart, cap_micro_units: cap, final_vertex_id: final_vertex,
        subject_digest: subject, finality_epoch: 1_800_000_000, attestations: &att_vals,
    };
    let draft = InvocationReceiptDraft {
        cartridge_sha256: cart,
        recoupment_phase: RecoupmentPhase::CommonsMaintenance.as_u8(),
        flags: RECEIPT_FLAG_RECOUPED_SUNSET,
        ..test_draft(10_000, [4_000, 2_000, 1_500, 2_500], 0)
    };
    let r = sign_invocation_receipt_with_sunset(&draft, &sk, &cert, cap, 1_799_999_500, 1_800_001_000, &trusted).unwrap();
    assert_eq!(verify_invocation_receipt_pinned(&r, &vk, &pin), Err(RemunerationError::MissingThresholdCertificate));
    verify_invocation_receipt_pinned_with_sunset(&r, &vk, &pin, &cert, cap, 1_799_999_500, 1_800_001_000, &trusted).unwrap();
    // Fewer than 14 attestations rejected.
    let short_cert = ThresholdRecoupmentCertificate { attestations: &att_vals[..13], ..cert };
    assert_eq!(
        verify_invocation_receipt_pinned_with_sunset(&r, &vk, &pin, &short_cert, cap, 1_799_999_500, 1_800_001_000, &trusted),
        Err(RemunerationError::InvalidThresholdCertificate)
    );
}

#[test]
fn tax_bridge_from_ledger_and_verified_tax_errors() {
    let (sk, vk) = VaultMasterSeed::from_bytes([0x33u8; 32])
        .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 2, b"p64");
    let pin = issuer_pk_digest_of(&vk);
    let cred = BlindedHumanitarianCredential::sign(
        LicenseCallerClass::HumanitarianCommons, [0x44u8; 32], 100, 2_000_000_000, [0x55u8; 32], &sk,
    ).unwrap();
    let ex_dec = evaluate_agent_obligation(
        P64AgentObligationClass::NonCommercialCivicResearchEdu, Some(&cred), &[pin], 1_800_000_000, LeU128::from_u64(99_999),
    ).unwrap();
    let ex_receipt = sign_invocation_receipt(&test_draft(0, [0, 0, 0, 0], ex_dec.receipt_flags), &sk).unwrap();
    let dta = DoubleTaxAgreementRate {
        source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1_000,
        non_royalty_rwt_bps: 0, indirect_tax_b2c_bps: 1_000, has_treaty: true,
    };
    let ex_plan = to_settlement_tax_plan_verified(&ex_receipt, &vk, &[pin], &dta, false).unwrap();
    assert_eq!((ex_plan.verdict, ex_plan.net_principal_micro_units), (JurisdictionalVerdict::Permitted, LeU128::ZERO));

    let u_p64 = compute_u_p64(&[SpecialistActivationSpan { tokens_or_cues: 50, alpha_bps: 10_000, tier: ComputeWeightTier::Mid4b12b }]).unwrap();
    let u_q42 = compute_u_q42(
        &Q42LineageUsage { nquins_resolved: 100, n3_rules_fired: 50, hmc_media_uris_cited: 0 },
        &Q42LineageWeights { nquin_weight: 1, n3_rule_weight: 2, hmc_media_uri_weight: 5 },
    ).unwrap();
    let mut ledger: CartridgeRecoupmentLedger<4, 2> = CartridgeRecoupmentLedger::new(CartridgeLedgerConfig {
        cartridge_sha256: [0xA1u8; 32], initial_host_backbone_sha256: [0x10u8; 32],
        pool_weights_bps: [4_000, 2_000, 1_500, 2_500],
        host_tier: ComputeWeightTier::Mid4b12b,
        domain_ontology_qhash: 0x55AA_1234,
        recoupment_cap_units: 5_000,
        thermodynamic_and_effort_floor_per_unit: LeU128::from_u64(100), commons_maintenance_rate_per_unit: LeU128::from_u64(10),
    }).unwrap();
    let acct = ledger.record_commercial_invocation([0xB1u8; 32], 1, u_p64, u_q42, LeU128::from_u64(100)).unwrap();
    let weights = ContributionPoolWeights::new(4_000, 2_000, 1_500, 2_500).unwrap();

    // Tampered u_p64 rejected by live ledger binding.
    assert_eq!(
        sign_invocation_receipt_from_ledger(&ledger, &acct, &weights, [0xB1u8; 32], u_p64 + 1, u_q42, 1_800_000_000, ComputeWeightTier::Mid4b12b, &sk),
        Err(RemunerationError::LedgerStateMismatch)
    );
    let comm_receipt = sign_invocation_receipt_from_ledger(
        &ledger, &acct, &weights, [0xB1u8; 32], u_p64, u_q42, 1_800_000_000, ComputeWeightTier::Mid4b12b, &sk,
    ).unwrap();
    let b2c = to_settlement_tax_plan_verified(&comm_receipt, &vk, &[pin], &dta, false).unwrap();
    assert_eq!(
        (b2c.verdict, b2c.net_principal_micro_units.to_u128(), b2c.non_royalty_carriage_units.to_u128(),
         b2c.tax_escrow_withholding_units.to_u128(), b2c.tax_escrow_indirect_units.to_u128()),
        (JurisdictionalVerdict::PermittedWithTaxSplit, 67_500, 25_000, 7_500, 10_000)
    );
    let bad_dta = DoubleTaxAgreementRate { source_iso3166: 0, ..dta };
    assert_eq!(
        to_settlement_tax_plan_verified(&comm_receipt, &vk, &[pin], &bad_dta, false),
        Err(RemunerationError::TaxEvaluation(TaxError::InvalidJurisdictionCode))
    );
}
