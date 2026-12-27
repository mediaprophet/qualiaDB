// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;

const SPANNING_TTL: &str = "\
@prefix qinst: <https://ns.civics.au/qualiadb/semantic-instruments#> .
@prefix qtax: <https://ns.civics.au/qualiadb/taxation#> .
qinst:AuUsSpan a qinst:DoubleTaxAgreementInstrument ; # spanning 2026->2028
    qinst:authoritativeLegislationUri <https://www.legislation.gov.au/F2026L00001#sec2> ;
    qtax:sourceState 36 ; # Australia
    qtax:residenceState \"840\"^^xsd:unsignedShort ;
    qtax:royaltyCapBasisPoints 1000 ;
    qtax:indirectTaxB2cBasisPoints 1000 ;
    qinst:treatyInForce true ;
    qtax:carfPosture qtax:ReportableSettlementExchangeEvent .
";

fn key_and_pin(seed: [u8; 32]) -> (ExpandedSigningKey<MlDsa65>, [u8; 32]) {
    let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&seed.into());
    let vk = sk.verifying_key().clone();
    (sk, *blake3::hash(&encode_mldsa65_vk(&vk)).as_bytes())
}

#[test]
fn dynamic_carf_dcrr_eval_epoch_and_multi_fiduciary_selection() {
    let ((sk1, pin1), (sk2, pin2)) = (key_and_pin([0x11u8; 32]), key_and_pin([0x22u8; 32]));
    let trusted = [pin1, pin2];

    let (mut cart, w1) = compile_and_sign_instrument_turtle(
        SPANNING_TTL,
        1_767_225_600,
        DCRR_EFFECTIVE_EPOCH + 31_536_000,
        [0x5Au8; 32],
        &sk1,
        1_767_225_600,
    )
    .unwrap();
    let w2 = sign_cartridge_mldsa_witness(&cart, &sk2).unwrap();

    // Only 1 fiduciary attached -> default quorum (>= 2) fails closed.
    assert_eq!(
        verify_instrument_cartridge(&cart, 1_780_000_000, &trusted, &[w1.clone()]),
        Err(TaxError::InsufficientFiduciaryWitnesses)
    );

    attach_mldsa_witness(&mut cart, &w2, 1_767_225_601).unwrap();
    let witnesses = [w1, w2];

    // Dynamic CARF & DCRR transition across eval_epoch inside a single cartridge!
    let s_pre = verify_instrument_cartridge(&cart, CARF_COLLECTION_START_EPOCH - 1, &trusted, &witnesses).unwrap();
    assert!(!s_pre.carf_active && !s_pre.dcrr_active);
    let s_h1 = verify_instrument_cartridge(&cart, CARF_COLLECTION_START_EPOCH, &trusted, &witnesses).unwrap();
    assert!(s_h1.carf_active && !s_h1.dcrr_active);
    let s_post = verify_instrument_cartridge(&cart, DCRR_EFFECTIVE_EPOCH, &trusted, &witnesses).unwrap();
    assert!(s_post.carf_active && s_post.dcrr_active && s_post.verified_witnesses == 2);

    let entries = [(&cart, witnesses.as_slice())];
    let (sel, status) = select_active_instrument(&entries, DCRR_EFFECTIVE_EPOCH + 10, 36, 840, &trusted, 0).unwrap();
    assert_eq!(sel.royalty_cap_bps(), 1_000);
    assert!(status.carf_active && status.dcrr_active);
}

#[test]
fn rejects_unknown_predicates_missing_carf_zero_seal_zero_iso_and_forged_witness() {
    let (sk1, pin1) = key_and_pin([0x33u8; 32]);
    let (sk2, pin2) = key_and_pin([0x44u8; 32]);
    let trusted = [pin1, pin2];

    let unknown_pred = "qinst:Bad a qinst:SemanticInstrument ;\nqinst:authoritativeLegislationUri <https://x> ;\nqtax:sourceState 36 ;\nqtax:residenceState 840 ;\nqtax:royaltyCapBasisPoints 500 ;\nqtax:indirectTaxB2cBasisPoints 1000 ;\nqtax:carfPosture qtax:ClosedLoopUtilityAllocation ;\nqtax:bogusPredicate 1 .";
    assert_eq!(compile_instrument_turtle_with_interval(unknown_pred, 10, 20, [1; 32]), Err(TaxError::InvalidTurtleSchema));

    let missing_carf = "qinst:Bad a qinst:SemanticInstrument ;\nqinst:authoritativeLegislationUri <https://x> ;\nqtax:sourceState 36 ;\nqtax:residenceState 840 ;\nqtax:royaltyCapBasisPoints 500 ;\nqtax:indirectTaxB2cBasisPoints 1000 .";
    assert_eq!(compile_instrument_turtle_with_interval(missing_carf, 10, 20, [1; 32]), Err(TaxError::InvalidTurtleSchema));

    let zero_iso = "qinst:Bad a qinst:SemanticInstrument ;\nqinst:authoritativeLegislationUri <https://x> ;\nqtax:sourceState 0 ;\nqtax:residenceState 840 ;\nqtax:royaltyCapBasisPoints 500 ;\nqtax:indirectTaxB2cBasisPoints 1000 ;\nqtax:carfPosture qtax:ClosedLoopUtilityAllocation .";
    assert_eq!(compile_instrument_turtle_with_interval(zero_iso, 10, 20, [1; 32]), Err(TaxError::InvalidJurisdictionCode));

    assert_eq!(compile_instrument_turtle_with_interval(SPANNING_TTL, 10, 20, [0u8; 32]), Err(TaxError::InvalidSealDigest));

    let spec = InstrumentSpec {
        source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1_000, gst_b2c_bps: 1_000,
        carf_posture: CarfDcrrPosture::ReportableSettlementExchangeEvent, flags: INSTRUMENT_FLAG_TREATY_IN_FORCE,
        effective_from_epoch: 100, effective_until_epoch: 500, legislative_uri_digest: [0x12u8; 32], fiscal_crest_digest: [0x34u8; 32],
    };
    let (mut cart, w1) = compile_and_sign_instrument_cartridge(&spec, &sk1, 100).unwrap();
    let w2 = sign_cartridge_mldsa_witness(&cart, &sk2).unwrap();
    attach_mldsa_witness(&mut cart, &w2, 100).unwrap();

    let mut bad_w2 = w2.clone();
    bad_w2.signature[0] ^= 0x01;
    assert_eq!(verify_instrument_cartridge(&cart, 200, &trusted, &[w1.clone(), bad_w2]), Err(TaxError::InvalidMlDsaKeyOrSignature));
    assert_eq!(verify_instrument_cartridge(&cart, 200, &[pin1], &[w1, w2]), Err(TaxError::UntrustedFiduciaryWitness));
}
