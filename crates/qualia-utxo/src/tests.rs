// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Unit tests for `qualia-utxo` pinned verification across all 5 settlement rails, ISO-4217 checks,
//! canonical CBOR-LD Mode 2 (`0x0500 | 0x0501`), signed Mode 3/4 DvP proofs, and hybrid vouchers.

use super::*;
use qualia_vault::{
    encode_mldsa65_vk, sign_hybrid_voucher, VaultBranch, VaultMasterSeed,
    DOMAIN_MASK_MUTUAL_CREDIT,
};

fn sample_instruction(mode: SettlementRailMode) -> PayIdInstructionCommitment {
    PayIdInstructionCommitment {
        settlement_plan_digest: [0x11; 32], payid_hash: [0x22; 32],
        bsb_account_commitment: [0x33; 32], reference_code: [0x44; 32],
        amount_units: LeU128::from_u64(1_100), tax_escrow_units: LeU128::from_u64(100),
        currency_code: *b"AUD\0\0\0\0\0", rail_mode: mode.as_u8(),
        flags: PAYID_FLAG_TAX_ESCROW_INCLUDED, reserved_pad: [0u8; 6],
        expires_epoch: 500, issuer_commitment: [0x55; 32],
    }
}

#[test]
fn all_five_settlement_rails_pinned_crypto_and_rejections() {
    let (epoch, epoch_root, nquin_digest) = (100u64, [0xAA; 32], [0xBB; 32]);
    let master = VaultMasterSeed::from_bytes([0x66; 32]);
    let q_sk = master.derive_schnorr_key(VaultBranch::MutualCredit, 1, b"q");
    let mut q_pk = [0u8; 32]; q_pk.copy_from_slice(q_sk.verifying_key().to_bytes().as_slice());
    let q_pin = *blake3::hash(&q_pk).as_bytes();
    let cov_sk: k256::Scalar = **master.derive_schnorr_key(VaultBranch::MutualCredit, 5, b"cov").as_nonzero_scalar();
    let cov_pk = compressed_pk_from_scalar(&cov_sk).unwrap();
    let cov_pin = *blake3::hash(&cov_pk).as_bytes();
    let (fiat_sk, fiat_vk) = master.derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 2, b"fiat");
    let fiat_pk = encode_mldsa65_vk(&fiat_vk);
    let fiat_pin = *blake3::hash(&fiat_pk).as_bytes();
    let (dvp_sk, dvp_vk) = master.derive_mldsa65_keypair(VaultBranch::CommercialContracts, 3, b"dvp");
    let (dvp_pk, dvp_pin) = (encode_mldsa65_vk(&dvp_vk), *blake3::hash(&encode_mldsa65_vk(&dvp_vk)).as_bytes());
    let dvp_s_sk = master.derive_schnorr_key(VaultBranch::CommercialContracts, 4, b"dvp-s");
    let mut dvp_s_pk = [0u8; 32]; dvp_s_pk.copy_from_slice(dvp_s_sk.verifying_key().to_bytes().as_slice());
    let dvp_s_pin = *blake3::hash(&dvp_s_pk).as_bytes();
    let base_ctx = SettlementVerifyContext {
        quorum_schnorr_pk: Some(&q_pk), quorum_schnorr_pk_digest: q_pin,
        mldsa_issuer_pk: Some(&fiat_pk), mldsa_pk_digest: fiat_pin,
        fiat_issuer_pk: Some(&fiat_pk), fiat_issuer_pk_digest: fiat_pin,
        covenant_authority_pk_33: Some(&cov_pk), covenant_authority_pk_digest: cov_pin,
        dvp_verifier_pk: Some(PinnedVerifierKey::MlDsa65(&dvp_pk)), dvp_verifier_pk_digest: dvp_pin,
        envelope: None, required_domain_bit: DOMAIN_MASK_MUTUAL_CREDIT,
        expected_policy_hash: None, rln_slot_commit: None,
    };

    // Mode 0: NativeCovenantEscrow requires QL42 anchor + authenticated CashVM OP_CHECKDATASIGVERIFY
    let i0 = sample_instruction(SettlementRailMode::NativeCovenantEscrow);
    let ql42 = Ql42Anchor { epoch_root, nquin_digest, epoch, flags: 1 };
    let bare_anchor = build_ql42_anchor(&ql42);
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &bare_anchor, verify_ctx: &base_ctx,
    }), Err(UtxoError::InvalidRailWitness));
    let w0 = build_native_covenant_witness_for_instruction(&ql42, &i0, &cov_sk).unwrap();
    let r0 = dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &w0, verify_ctx: &base_ctx,
    }).unwrap();
    let exp0 = compute_settlement_ref_digest(SettlementRailMode::NativeCovenantEscrow, &i0.commitment_digest(), epoch, &w0);
    NativeCovenantEscrowRail.verify_receipt(&r0, &i0, &exp0).unwrap();
    assert_eq!(NativeCovenantEscrowRail.verify_receipt(&r0, &i0, &[0xFF; 32]), Err(UtxoError::DigestMismatch));
    assert_eq!((r0.net_primary.to_u128(), r0.net_core.to_u128(), r0.net_coop.to_u128()), (700, 200, 100));
    let mut bad_split = w0;
    bad_split[213..221].copy_from_slice(&701u64.to_le_bytes());
    bad_split[221..229].copy_from_slice(&199u64.to_le_bytes());
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &bad_split, verify_ctx: &base_ctx,
    }), Err(UtxoError::InvalidRailWitness));
    let i0_notax = PayIdInstructionCommitment { tax_escrow_units: LeU128::ZERO, amount_units: LeU128::from_u64(1_000), flags: 0, ..i0 };
    let w0_notax = build_native_covenant_witness_for_instruction(&ql42, &i0_notax, &cov_sk).unwrap();
    assert!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0_notax, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &w0_notax, verify_ctx: &base_ctx,
    }).is_ok());
    let mut w0_extra_tax = w0_notax; w0_extra_tax[237..245].copy_from_slice(&1u64.to_le_bytes());
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0_notax, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &w0_extra_tax, verify_ctx: &base_ctx,
    }), Err(UtxoError::InvalidRailWitness));
    let bad_cov_ctx = SettlementVerifyContext { covenant_authority_pk_digest: [0x99; 32], ..base_ctx };
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &w0, verify_ctx: &bad_cov_ctx,
    }), Err(UtxoError::UntrustedSignerKey));

    // Mode 1: ThresholdQuorumClearing strictly against pinned quorum_schnorr_pk + digest
    let i1 = sample_instruction(SettlementRailMode::ThresholdQuorumClearing);
    let sig1 = q_sk.sign_raw(&i1.commitment_digest(), &[0x77; 32]).unwrap();
    let w1 = sig1.to_bytes();
    let r1 = dispatch_settlement_rail(&SettlementRequest {
        instruction: &i1, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: w1.as_slice(), verify_ctx: &base_ctx,
    }).unwrap();
    let exp1 = compute_settlement_ref_digest(SettlementRailMode::ThresholdQuorumClearing, &i1.commitment_digest(), epoch, w1.as_slice());
    ThresholdQuorumClearingRail.verify_receipt(&r1, &i1, &exp1).unwrap();
    let rogue_sk = master.derive_schnorr_key(VaultBranch::MutualCredit, 99, b"rogue");
    let rogue_sig = rogue_sk.sign_raw(&i1.commitment_digest(), &[0x77; 32]).unwrap();
    assert!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i1, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: rogue_sig.to_bytes().as_slice(), verify_ctx: &base_ctx,
    }).is_err());

    // Mode 2: CooperativeFiatReserve accepting 0x0500 and 0x0501 + mandatory fiat_issuer_pk_digest pin
    let i2 = sample_instruction(SettlementRailMode::CooperativeFiatReserve);
    for tag in [CBOR_LD_TAG_UNCOMPRESSED, CBOR_LD_TAG_COMPRESSED] {
        let mut cbuf = [0u8; 4_096];
        let clen = encode_fiat_reserve_witness(tag, &i2, epoch, &fiat_sk, &mut cbuf).unwrap();
        let unpinned_fiat = SettlementVerifyContext { fiat_issuer_pk_digest: [0u8; 32], ..base_ctx };
        assert_eq!(dispatch_settlement_rail(&SettlementRequest {
            instruction: &i2, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &cbuf[..clen], verify_ctx: &unpinned_fiat,
        }), Err(UtxoError::MissingPinnedKey));
        let r2 = dispatch_settlement_rail(&SettlementRequest {
            instruction: &i2, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &cbuf[..clen], verify_ctx: &base_ctx,
        }).unwrap();
        let exp2 = compute_settlement_ref_digest(SettlementRailMode::CooperativeFiatReserve, &i2.commitment_digest(), epoch, &cbuf[..clen]);
        CooperativeFiatReserveRail.verify_receipt(&r2, &i2, &exp2).unwrap();
        cbuf[clen] = 0x00;
        assert_eq!(dispatch_settlement_rail(&SettlementRequest {
            instruction: &i2, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &cbuf[..clen + 1], verify_ctx: &base_ctx,
        }), Err(UtxoError::InvalidRailWitness));
    }

    // Modes 3 & 4: reject fake [0x01; 64]; accept signed ML-DSA-65 and BIP-340 proofs
    let i3 = sample_instruction(SettlementRailMode::AtomicDvpDepositTokenOrCbdc);
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i3, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &[0x01; 64], verify_ctx: &base_ctx,
    }), Err(UtxoError::InvalidRailWitness));
    let ref_d = [0xCC; 32];
    let d3 = dvp_proof_signing_digest(SettlementRailMode::AtomicDvpDepositTokenOrCbdc, &ref_d, i3.amount_units, &i3.currency_code, &i3.commitment_digest(), epoch);
    let sig3 = dvp_sk.sign_deterministic(&d3, CTX_DVP_PROOF).unwrap();
    let mut w3 = [0u8; 32 + ML_DSA_65_SIG_LEN];
    w3[0..32].copy_from_slice(&ref_d); w3[32..].copy_from_slice(sig3.encode().as_slice());
    let bad_dvp_pin = SettlementVerifyContext { dvp_verifier_pk_digest: [0xEE; 32], ..base_ctx };
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i3, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &w3, verify_ctx: &bad_dvp_pin,
    }), Err(UtxoError::UntrustedSignerKey));
    let unpinned_dvp = SettlementVerifyContext { dvp_verifier_pk_digest: [0u8; 32], ..base_ctx };
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i3, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &w3, verify_ctx: &unpinned_dvp,
    }), Err(UtxoError::MissingPinnedKey));
    let r3 = dispatch_settlement_rail(&SettlementRequest {
        instruction: &i3, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &w3, verify_ctx: &base_ctx,
    }).unwrap();
    let exp3 = compute_settlement_ref_digest(SettlementRailMode::AtomicDvpDepositTokenOrCbdc, &i3.commitment_digest(), epoch, &w3);
    AtomicDvpDepositTokenOrCbdcRail.verify_receipt(&r3, &i3, &exp3).unwrap();

    let i4 = sample_instruction(SettlementRailMode::NonCustodialBrokeredDvp);
    let d4 = dvp_proof_signing_digest(SettlementRailMode::NonCustodialBrokeredDvp, &ref_d, i4.amount_units, &i4.currency_code, &i4.commitment_digest(), epoch);
    let sig4 = dvp_s_sk.sign_raw(&d4, &[0x23; 32]).unwrap();
    let mut w4 = [0u8; 96];
    w4[0..32].copy_from_slice(&ref_d); w4[32..96].copy_from_slice(sig4.to_bytes().as_slice());
    let ctx4 = SettlementVerifyContext { dvp_verifier_pk: Some(PinnedVerifierKey::Bip340Schnorr(&dvp_s_pk)), dvp_verifier_pk_digest: dvp_s_pin, ..base_ctx };
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i4, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &w4, verify_ctx: &SettlementVerifyContext { dvp_verifier_pk_digest: [0xEE; 32], ..ctx4 },
    }), Err(UtxoError::UntrustedSignerKey));
    let r4 = dispatch_settlement_rail(&SettlementRequest {
        instruction: &i4, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &w4, verify_ctx: &ctx4,
    }).unwrap();
    let exp4 = compute_settlement_ref_digest(SettlementRailMode::NonCustodialBrokeredDvp, &i4.commitment_digest(), epoch, &w4);
    NonCustodialBrokeredDvpRail.verify_receipt(&r4, &i4, &exp4).unwrap();

    for bad in [*b"aud\0\0\0\0\0", *b"AU1\0\0\0\0\0", *b"AUDX\0\0\0\0"] {
        let mut ins = i0; ins.currency_code = bad;
        assert_eq!(ins.validate_header(epoch), Err(UtxoError::InvalidCurrencyCode));
    }
    let mut bad_pad = i0; bad_pad.reserved_pad[5] = 1;
    assert_eq!(bad_pad.validate_header(epoch), Err(UtxoError::NonZeroPadding));
    assert_eq!(i0.validate_header(501), Err(UtxoError::InstructionExpired { now_epoch: 501, expires_epoch: 500 }));
}

#[test]
fn hybrid_voucher_enforced_with_mandatory_pins_domain_and_policy_hash() {
    let master = VaultMasterSeed::from_bytes([0x88; 32]);
    let s_sk = master.derive_schnorr_key(VaultBranch::MutualCredit, 3, b"v");
    let (m_sk, m_vk) = master.derive_mldsa65_keypair(VaultBranch::MutualCredit, 3, b"v");
    let mut s_pk = [0u8; 32]; s_pk.copy_from_slice(s_sk.verifying_key().to_bytes().as_slice());
    let s_pin = *blake3::hash(&s_pk).as_bytes();
    let m_pk = encode_mldsa65_vk(&m_vk);
    let m_pin = *blake3::hash(&m_pk).as_bytes();
    let cov_sk: k256::Scalar = **master.derive_schnorr_key(VaultBranch::MutualCredit, 8, b"cov").as_nonzero_scalar();
    let cov_pk = compressed_pk_from_scalar(&cov_sk).unwrap();
    let cov_pin = *blake3::hash(&cov_pk).as_bytes();
    let slash = master.derive_rln_slash_key(VaultBranch::MutualCredit, 3, b"v").unwrap();
    let env = ScopedVelocityEnvelope {
        envelope_id: [0x22; 32], entity_class_commitment: [0x33; 32],
        allowed_domain_mask: DOMAIN_MASK_MUTUAL_CREDIT, max_units_per_24h: LeU128::from_u64(5_000),
        expiry_epoch: 500, authority_tree_proof_root: [0x44; 32],
    };
    let bound_policy = [0x22u8; 32];
    let v = sign_hybrid_voucher([1; 32], bound_policy, LeU128::from_u64(1_100), 1, 7, slash, [0xAA; 32], &s_sk, &m_sk).unwrap();
    let ctx = SettlementVerifyContext {
        quorum_schnorr_pk: Some(&s_pk), quorum_schnorr_pk_digest: s_pin,
        mldsa_issuer_pk: Some(&m_pk), mldsa_pk_digest: m_pin,
        fiat_issuer_pk: None, fiat_issuer_pk_digest: [0u8; 32],
        covenant_authority_pk_33: Some(&cov_pk), covenant_authority_pk_digest: cov_pin,
        dvp_verifier_pk: None, dvp_verifier_pk_digest: [0u8; 32], envelope: Some(&env),
        required_domain_bit: DOMAIN_MASK_MUTUAL_CREDIT,
        expected_policy_hash: Some(&bound_policy), rln_slot_commit: Some([0xAA; 32]),
    };
    let i0 = sample_instruction(SettlementRailMode::NativeCovenantEscrow);
    let ql42 = Ql42Anchor { epoch_root: [0xAA; 32], nquin_digest: [0xBB; 32], epoch: 100, flags: 1 };
    let w0 = build_native_covenant_witness_for_instruction(&ql42, &i0, &cov_sk).unwrap();
    assert!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch: 100, epoch_root: [0xAA; 32], nquin_digest: [0xBB; 32],
        voucher: Some(&v), rail_witness: &w0, verify_ctx: &ctx,
    }).is_ok());
    let zero_dom = SettlementVerifyContext { required_domain_bit: 0, ..ctx };
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch: 100, epoch_root: [0xAA; 32], nquin_digest: [0xBB; 32],
        voucher: Some(&v), rail_witness: &w0, verify_ctx: &zero_dom,
    }), Err(UtxoError::EnvelopeViolation));
    let other_pol = [0x99u8; 32];
    let bad_pol = SettlementVerifyContext { expected_policy_hash: Some(&other_pol), ..ctx };
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch: 100, epoch_root: [0xAA; 32], nquin_digest: [0xBB; 32],
        voucher: Some(&v), rail_witness: &w0, verify_ctx: &bad_pol,
    }), Err(UtxoError::EnvelopeViolation));
    let wrong_dom = SettlementVerifyContext { required_domain_bit: qualia_vault::DOMAIN_MASK_FISCAL_ESCROW, ..ctx };
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch: 100, epoch_root: [0xAA; 32], nquin_digest: [0xBB; 32],
        voucher: Some(&v), rail_witness: &w0, verify_ctx: &wrong_dom,
    }), Err(UtxoError::EnvelopeViolation));
    let no_spin = SettlementVerifyContext { quorum_schnorr_pk_digest: [0u8; 32], ..ctx };
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch: 100, epoch_root: [0xAA; 32], nquin_digest: [0xBB; 32],
        voucher: Some(&v), rail_witness: &w0, verify_ctx: &no_spin,
    }), Err(UtxoError::MissingPinnedKey));
    let zero_sig = HybridChannelVoucher { schnorr_sig_64: [0; 64], ml_dsa_65_sig: [0; ML_DSA_65_SIG_LEN], ..v };
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch: 100, epoch_root: [0xAA; 32], nquin_digest: [0xBB; 32],
        voucher: Some(&zero_sig), rail_witness: &w0, verify_ctx: &ctx,
    }), Err(UtxoError::InvalidVoucher));
    assert_eq!(verify_hybrid_voucher_with_keys(&v, &s_pk, &m_pk, LeU128::from_u64(1_101)), Err(UtxoError::VoucherUnderfunded));

    // Bound artifact policy hash != env.envelope_id MUST pass; raw unbound env.envelope_id MUST fail.
    let mut bind_in = [0u8; 64];
    bind_in[..32].copy_from_slice(&env.envelope_id);
    bind_in[32..].copy_from_slice(&[0xD5; 32]);
    let artifact_bound_policy = *blake3::hash(&bind_in).as_bytes();
    assert_ne!(artifact_bound_policy, env.envelope_id);
    let v_bound = sign_hybrid_voucher([1; 32], artifact_bound_policy, LeU128::from_u64(1_100), 2, 8, slash, [0xAA; 32], &s_sk, &m_sk).unwrap();
    let bound_ctx = SettlementVerifyContext { expected_policy_hash: Some(&artifact_bound_policy), ..ctx };
    assert!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch: 100, epoch_root: [0xAA; 32], nquin_digest: [0xBB; 32],
        voucher: Some(&v_bound), rail_witness: &w0, verify_ctx: &bound_ctx,
    }).is_ok());
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch: 100, epoch_root: [0xAA; 32], nquin_digest: [0xBB; 32],
        voucher: Some(&v), rail_witness: &w0, verify_ctx: &bound_ctx,
    }), Err(UtxoError::EnvelopeViolation));
    let zero_pol = [0u8; 32];
    let zero_pol_ctx = SettlementVerifyContext { expected_policy_hash: Some(&zero_pol), ..ctx };
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch: 100, epoch_root: [0xAA; 32], nquin_digest: [0xBB; 32],
        voucher: Some(&v_bound), rail_witness: &w0, verify_ctx: &zero_pol_ctx,
    }), Err(UtxoError::EnvelopeViolation));
    let none_pol_ctx = SettlementVerifyContext { expected_policy_hash: None, ..ctx };
    assert!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch: 100, epoch_root: [0xAA; 32], nquin_digest: [0xBB; 32],
        voucher: Some(&v), rail_witness: &w0, verify_ctx: &none_pol_ctx,
    }).is_ok());
    assert_eq!(dispatch_settlement_rail(&SettlementRequest {
        instruction: &i0, epoch: 100, epoch_root: [0xAA; 32], nquin_digest: [0xBB; 32],
        voucher: Some(&v_bound), rail_witness: &w0, verify_ctx: &none_pol_ctx,
    }), Err(UtxoError::EnvelopeViolation));
}

#[test]
fn cashvm_odd_y_bch_schnorr_clean_stack_double_else_and_u64_max_nonce() {
    use k256::sha2::{Digest, Sha256};
    let mut odd_sk = k256::Scalar::ONE;
    for k in 1u64..64 {
        let cand = k256::Scalar::from(k);
        if compressed_pk_from_scalar(&cand).unwrap()[0] == 0x03 { odd_sk = cand; break; }
    }
    let odd_pk = compressed_pk_from_scalar(&odd_sk).unwrap();
    assert_eq!(odd_pk[0], 0x03);
    let mut hash_empty = [0u8; 32]; hash_empty.copy_from_slice(Sha256::digest([]).as_slice());
    let plan = plan_tax_subtracted_70_20_10_split(LeU128::from_u64(1_000), LeU128::ZERO, hash_empty, hash_empty, hash_empty, hash_empty, [9; 32]).unwrap();
    let mut script = [0u8; 1_024];
    let slen = compile_recoupment_covenant_script_with_cap(&plan, LeU128::from_u64(5_000), &odd_pk, &mut script).unwrap();
    let lock = &script[..slen];
    let prev = NftRecoupmentCommitment { recouped_units: LeU128::ZERO, nonce: u64::MAX - 1, license_graph_prefix: [0x11; 16] }.encode();
    let next = NftRecoupmentCommitment { recouped_units: LeU128::from_u64(1_000), nonce: u64::MAX, license_graph_prefix: [0x11; 16] }.encode();
    let mut msg = [0u8; 80]; msg[..40].copy_from_slice(&prev); msg[40..].copy_from_slice(&next);
    let d = Sha256::digest(msg); let mut dig = [0u8; 32]; dig.copy_from_slice(d.as_slice());
    let sig = sign_bch_schnorr(&odd_sk, &dig).unwrap();
    let (mut unlock, mut upos) = ([0u8; 65], 0usize);
    push_minimal_data(&mut unlock, &mut upos, &sig).unwrap();
    let ins = [EvalInput { value: 1_000, bytecode: lock, token_category: Some([9; 32]), token_capability: Some(TokenCapability::Mutable), token_commitment: &prev, token_amount: 1_000 }];
    let outs = [
        EvalOutput { value: 700, bytecode: lock, token_category: Some([9; 32]), token_capability: Some(TokenCapability::Mutable), token_commitment: &next, token_amount: 700 },
        EvalOutput { value: 200, bytecode: &[], token_category: Some([9; 32]), token_capability: None, token_commitment: &[], token_amount: 200 },
        EvalOutput { value: 100, bytecode: &[], token_category: Some([9; 32]), token_capability: None, token_commitment: &[], token_amount: 100 },
    ];
    eval_cashvm(&unlock[..upos], lock, &EvalTxContext { input_index: 0, inputs: &ins, outputs: &outs }).unwrap();
    assert_eq!(eval_cashvm(&[OP_1, OP_1], &[], &EvalTxContext { input_index: 0, inputs: &ins, outputs: &[] }), Err(EvalError::CleanStackViolation));
    assert_eq!(eval_cashvm(&[], &[OP_1, OP_IF, OP_1, OP_ELSE, OP_0, OP_ELSE, OP_1, OP_ENDIF], &EvalTxContext { input_index: 0, inputs: &ins, outputs: &[] }), Err(EvalError::InvalidConditional));
    let mut short_ins = ins; short_ins[0].token_commitment = &prev[..39];
    assert!(eval_cashvm(&unlock[..upos], lock, &EvalTxContext { input_index: 0, inputs: &short_ins, outputs: &outs }).is_err());
}
