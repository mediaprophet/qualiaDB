// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Unit tests for `qualia-tax-vault` canonical `QL42` anchors, dual-leg GST/broker-fee separation,
//! bilateral adjustment `ML-DSA-65` authorization, proportional split scaling, per-plan nonce
//! monotonicity (no global 32-entry brick), signed remittance receipts, and ITC offset co-signing.

use super::*;
use qualia_tax::evaluate_dual_leg_brokered_settlement;
use qualia_utxo::cashvm::{Ql42AnchorPayload, QL42_TAG_TAX_ESCROW_V1};
use qualia_vault::{encode_mldsa65_vk, VaultMasterSeed};

fn ato_ep() -> RemittanceEndpoint {
    RemittanceEndpoint { authority_jurisdiction_code: *b"AU-ATO\0\0", endpoint_commitment: [0xA7u8; 32] }
}

fn sheet3_breakdown(merkle: [u8; 32], epoch: u64, domestic_broker_gst: bool) -> DualLegSettlementBreakdown {
    let res = evaluate_dual_leg_brokered_settlement(LeU128::from_u64(3_586_965), 150, 4_000, 1_000, 1_000, domestic_broker_gst).unwrap();
    settlement_plan_from_dual_leg(&res, merkle, 36, 840, 1_000, 1_000, epoch).unwrap()
}

fn sign_with_ctx(seed_byte: u8, sub: u64, label: &[u8], ctx: &[u8], digest: &[u8; 32]) -> (ItcOffsetCosign, [u8; 32]) {
    let (sk, vk) = VaultMasterSeed::from_bytes([seed_byte; 32]).derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, sub, label);
    let signer_pk = encode_mldsa65_vk(&vk);
    let signer_pk_digest = *blake3::hash(&signer_pk).as_bytes();
    let sig = sk.sign_deterministic(digest, ctx).unwrap();
    let mut signature = [0u8; ML_DSA_65_SIG_LEN];
    signature.copy_from_slice(sig.encode().as_slice());
    (ItcOffsetCosign { signer_pk_digest, signer_pk, signature }, signer_pk_digest)
}

#[test]
fn canonical_ql42_anchor_and_dual_leg_broker_gst_separation() {
    assert_eq!(Branch4FiscalEscrowVault::<8>::with_branch(VaultBranch::MutualCredit).unwrap_err(), TaxVaultError::InvalidVaultBranch);
    let mut vault = Branch4FiscalEscrowVault::<8>::new();
    let ep = ato_ep(); vault.pin_endpoint(ep).unwrap();

    // Domestic GST-registered broker: broker_fee, principal_gst, and broker_gst kept distinct!
    let bd = sheet3_breakdown([0x42u8; 32], 1_780_000_000, true);
    assert!(bd.broker_fee_units.to_u128() > 0 && bd.principal_gst_escrow_units.to_u128() > 0 && bd.broker_gst_escrow_units.to_u128() > 0);
    assert_eq!(bd.principal_gst_escrow_units.checked_add(bd.broker_gst_escrow_units), Some(bd.total_gst_escrow_units));
    let rec = *vault.escrow_dual_leg_settlement(&bd, ep, SettlementRailMode::NonCustodialBrokeredDvp).unwrap();
    assert_eq!((rec.broker_fee_units, rec.principal_gst_escrow_units, rec.broker_gst_escrow_units),
        (bd.broker_fee_units, bd.principal_gst_escrow_units, bd.broker_gst_escrow_units));
    assert_ne!(rec.instruction.flags & ESCROW_FLAG_DUAL_LEG_BROKERED, 0);
    assert_eq!(&rec.ql42_op_return[0..8], &[0x6A, 0x4C, 0x50, b'Q', b'L', b'4', b'2', QL42_TAG_TAX_ESCROW_V1]);
    let decoded = parse_tax_escrow_ql42_op_return(&rec.ql42_op_return).unwrap();
    assert!(matches!(decoded, Ql42AnchorPayload::TaxEscrow { rail_mode: 4, escrow_state: 0, epoch: 1_780_000_000, plan_digest, .. } if plan_digest == rec.instruction.plan_digest));
    assert_eq!(rec.ql42_anchor_digest, ql42_anchor_digest(&rec.ql42_op_return));
}

#[test]
fn bilateral_adjustment_proportional_split_and_signed_remittance() {
    let bd = sheet3_breakdown([0x11u8; 32], 100, false);
    let mut vault = Branch4FiscalEscrowVault::<8, 4>::new();
    let (ep, rogue) = (ato_ep(), RemittanceEndpoint { authority_jurisdiction_code: *b"AU-ATO\0\0", endpoint_commitment: [0xEEu8; 32] });
    assert_eq!(vault.escrow_settlement_plan(&bd.plan, rogue, SettlementRailMode::CooperativeFiatReserve), Err(TaxVaultError::UnpinnedRemittanceEndpoint));
    vault.pin_endpoint(ep).unwrap();
    let pd = vault.escrow_settlement_plan(&bd.plan, ep, SettlementRailMode::CooperativeFiatReserve).unwrap().instruction.plan_digest;

    let adj = TaxEscrowAdjustment {
        adjustment_id: [0x51u8; 32], plan_digest: pd, credit_note_digest: [0x52u8; 32],
        refund_rwt_units: LeU128::from_u64(10_000), refund_gst_units: LeU128::from_u64(20_000),
        adjustment_epoch: 105, reason_code: 1, reserved_pad: [0u8; 7],
    };
    let adig = adjustment_signing_digest(&adj, 1);
    let ((fa, pa), (fb, pb), (rogue_a, _)) = (
        sign_with_ctx(0x11, 1, b"adj", CTX_BRANCH4_ADJUSTMENT, &adig),
        sign_with_ctx(0x12, 2, b"adj", CTX_BRANCH4_ADJUSTMENT, &adig),
        sign_with_ctx(0x99, 9, b"adj", CTX_BRANCH4_ADJUSTMENT, &adig),
    );
    vault.pin_adjustment_signer(pa).unwrap(); vault.pin_adjustment_signer(pb).unwrap();
    assert_eq!(vault.apply_adjustment(&adj, 1, &fa, &fa), Err(TaxVaultError::DuplicateAdjustmentCosigner));
    assert_eq!(vault.apply_adjustment(&adj, 1, &fa, &rogue_a), Err(TaxVaultError::UntrustedAdjustmentSigner));

    let after = *vault.apply_adjustment(&adj, 1, &fa, &fb).unwrap();
    assert_eq!((after.instruction.escrow_state, after.instruction.escrowed_rwt_units, after.instruction.escrowed_gst_units, after.last_adjustment_nonce),
        (EscrowState::Adjusted.as_u8(), LeU128::from_u64(131_326), LeU128::from_u64(338_697), 1));
    assert_eq!(after.instruction.net_distributable_units.to_u128(), 3_401_835);
    assert!(after.split.verify_conservation(after.instruction.net_distributable_units));
    assert_eq!(vault.apply_adjustment(&adj, 1, &fa, &fb), Err(TaxVaultError::NonMonotonicAdjustmentNonce { prev: 1, next: 1 }));

    // Signed remittance proof required
    let bank_ref = [0xD7u8; 32];
    let rdig = remittance_receipt_digest(&pd, &ep, after.instruction.escrowed_rwt_units, after.instruction.escrowed_gst_units, 120, &bank_ref);
    let ((ra, rpa), (rogue_r, _)) = (
        sign_with_ctx(0x31, 3, b"remit", CTX_BRANCH4_REMITTANCE, &rdig),
        sign_with_ctx(0x32, 4, b"remit", CTX_BRANCH4_REMITTANCE, &rdig),
    );
    vault.pin_remittance_signer(rpa).unwrap();
    let bad_proof = RemittanceReceiptProof { bank_receipt_ref: bank_ref, attestation: rogue_r };
    assert_eq!(vault.remit_to_endpoint(&pd, &ep, 120, &bad_proof), Err(TaxVaultError::UntrustedRemittanceSigner));
    let zero_proof = RemittanceReceiptProof { bank_receipt_ref: [0u8; 32], attestation: ra.clone() };
    assert_eq!(vault.remit_to_endpoint(&pd, &ep, 120, &zero_proof), Err(TaxVaultError::InvalidRemittanceProof));
    let good_proof = RemittanceReceiptProof { bank_receipt_ref: bank_ref, attestation: ra };
    assert_eq!(vault.remit_to_endpoint(&pd, &ep, 120, &good_proof).unwrap().instruction.escrow_state, EscrowState::Remitted.as_u8());
    assert_eq!(vault.apply_adjustment(&TaxEscrowAdjustment { adjustment_epoch: 130, ..adj }, 2, &fa, &fb), Err(TaxVaultError::AlreadyRemitted));
}

#[test]
fn more_than_32_adjustments_never_brick_even_with_small_replay_ring() {
    let mut vault = Branch4FiscalEscrowVault::<4, 1>::new();
    let ep = ato_ep(); vault.pin_endpoint(ep).unwrap();
    let bd = sheet3_breakdown([0x88u8; 32], 300, false);
    let pd = vault.escrow_settlement_plan(&bd.plan, ep, SettlementRailMode::CooperativeFiatReserve).unwrap().instruction.plan_digest;
    let (_, pa) = sign_with_ctx(0x41, 1, b"adj", CTX_BRANCH4_ADJUSTMENT, &[0; 32]);
    let (_, pb) = sign_with_ctx(0x42, 2, b"adj", CTX_BRANCH4_ADJUSTMENT, &[0; 32]);
    vault.pin_adjustment_signer(pa).unwrap(); vault.pin_adjustment_signer(pb).unwrap();
    for n in 1u64..=40 {
        let adj = TaxEscrowAdjustment {
            adjustment_id: [n as u8; 32], plan_digest: pd, credit_note_digest: [0xB1u8; 32],
            refund_rwt_units: LeU128::from_u64(100), refund_gst_units: LeU128::ZERO,
            adjustment_epoch: 300 + n, reason_code: 1, reserved_pad: [0u8; 7],
        };
        let d = adjustment_signing_digest(&adj, n);
        let (fa, _) = sign_with_ctx(0x41, 1, b"adj", CTX_BRANCH4_ADJUSTMENT, &d);
        let (fb, _) = sign_with_ctx(0x42, 2, b"adj", CTX_BRANCH4_ADJUSTMENT, &d);
        let rec = vault.apply_adjustment(&adj, n, &fa, &fb).unwrap();
        assert_eq!(rec.last_adjustment_nonce, n);
        assert!(rec.split.verify_conservation(rec.instruction.net_distributable_units));
    }
    assert_eq!(vault.get_record(&pd).unwrap().instruction.escrowed_rwt_units, LeU128::from_u64(141_326 - 4_000));
}

#[test]
fn itc_offset_requires_two_distinct_pinned_mldsa65_cosigners() {
    let mut vault = Branch4FiscalEscrowVault::<8, 4>::new();
    let ep = ato_ep(); vault.pin_endpoint(ep).unwrap();
    let bd = sheet3_breakdown([0x77u8; 32], 200, false);
    let pd = vault.escrow_settlement_plan(&bd.plan, ep, SettlementRailMode::AtomicDvpDepositTokenOrCbdc).unwrap().instruction.plan_digest;
    let msg = itc_offset_signing_digest(&pd, LeU128::from_u64(41_326), LeU128::from_u64(58_697), 210, &[0x99u8; 32]);
    let ((sa, pa), (sb, pb), (rogue, _)) = (
        sign_with_ctx(0x21, 1, b"itc", CTX_BRANCH4_ITC_OFFSET, &msg),
        sign_with_ctx(0x22, 2, b"itc", CTX_BRANCH4_ITC_OFFSET, &msg),
        sign_with_ctx(0x99, 9, b"itc", CTX_BRANCH4_ITC_OFFSET, &msg),
    );
    vault.pin_itc_signer(pa).unwrap(); vault.pin_itc_signer(pb).unwrap();
    assert_eq!(vault.settle_itc_offset(&pd, LeU128::from_u64(41_326), LeU128::from_u64(58_697), [0x99u8; 32], 210, &sa, &sa), Err(TaxVaultError::DuplicateItcCosigner));
    assert_eq!(vault.settle_itc_offset(&pd, LeU128::from_u64(41_326), LeU128::from_u64(58_697), [0x99u8; 32], 210, &sa, &rogue), Err(TaxVaultError::UntrustedItcCosigner));
    let settled = vault.settle_itc_offset(&pd, LeU128::from_u64(41_326), LeU128::from_u64(58_697), [0x99u8; 32], 210, &sa, &sb).unwrap();
    assert_eq!((settled.instruction.escrowed_rwt_units, settled.instruction.escrowed_gst_units), (LeU128::from_u64(100_000), LeU128::from_u64(300_000)));
    assert_ne!(settled.instruction.flags & ESCROW_FLAG_ITC_OFFSET_SETTLED, 0);
    assert_eq!(vault.settle_itc_offset(&pd, LeU128::from_u64(41_326), LeU128::from_u64(58_697), [0x99u8; 32], 210, &sb, &sa), Err(TaxVaultError::DuplicateAdjustmentReplay));
}
