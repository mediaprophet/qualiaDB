// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Execution tests verifying `compile_recoupment_covenant_script_with_cap` inside `cashvm_eval`
//! and validating `QL42` v1 anchors, CashTokens prefixes, and 8-byte Script integer bounds.

use k256::schnorr::SigningKey as SchnorrSigningKey;
use k256::sha2::{Digest, Sha256};
use qualia_vault::{LeU128, VaultBranch, VaultMasterSeed};

use crate::cashvm::{
    build_ql42_anchor, compile_recoupment_covenant_script, compile_recoupment_covenant_script_with_cap,
    decode_cashtokens_prefix, decode_ql42_anchor, encode_cashtokens_prefix_v2, encode_ql42_anchor,
    parse_ql42_anchor, plan_tax_subtracted_70_20_10_split, push_minimal_data, push_script_int_u128,
    verify_covenant_outputs, CashTokensPrefix, CashVmError, CovenantOutput,
    NftRecoupmentCommitment, Ql42Anchor, Ql42AnchorPayload, TokenCapability, OP_ADD,
    OP_CHECKDATASIGVERIFY, OP_PUSHDATA1, OP_RETURN, OP_UTXOBYTECODE, OP_UTXOVALUE, PREFIX_TOKEN,
    QL42_ANCHOR_LEN, QL42_TAG_EPOCH_ROOT_V1, QL42_TAG_TAX_ESCROW_V1,
};
use crate::cashvm_eval::{
    decode_script_num, encode_script_num, eval_cashvm, EvalError, EvalInput, EvalOutput,
    EvalTxContext,
};

fn quorum_key() -> (SchnorrSigningKey, [u8; 33]) {
    let sk = VaultMasterSeed::from_bytes([0x55; 32]).derive_schnorr_key(VaultBranch::MutualCredit, 7, b"covenant-q");
    let mut pk_33 = [0u8; 33];
    pk_33[0] = 0x02;
    pk_33[1..33].copy_from_slice(sk.verifying_key().to_bytes().as_slice());
    (sk, pk_33)
}

fn sign_transition(sk: &SchnorrSigningKey, prev: &[u8; 40], next: &[u8; 40]) -> ([u8; 65], usize) {
    let mut msg = [0u8; 80];
    msg[0..40].copy_from_slice(prev);
    msg[40..80].copy_from_slice(next);
    let digest = Sha256::digest(msg);
    let mut dig32 = [0u8; 32];
    dig32.copy_from_slice(digest.as_slice());
    let scalar: k256::Scalar = *sk.as_nonzero_scalar().as_ref();
    let sig = crate::cashvm_eval::sign_bch_schnorr(&scalar, &dig32).unwrap();
    let mut unlock = [0u8; 65];
    let mut pos = 0;
    push_minimal_data(&mut unlock, &mut pos, &sig).unwrap();
    (unlock, pos)
}

fn sha256_bytes(b: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    out.copy_from_slice(Sha256::digest(b).as_slice());
    out
}

#[test]
fn covenant_executes_valid_with_and_without_tax_and_cap_completion() {
    let (sk, pk_33) = quorum_key();
    let (primary_bc, core_bc, coop_bc, tax_bc) = (b"primary-p2pkh", b"core-p2pkh", b"coop-p2pkh", b"tax-escrow-bc");
    let cat = [0x99u8; 32];

    // (a) Valid spend with tax_escrow > 0 (4 outputs)
    let plan = plan_tax_subtracted_70_20_10_split(
        LeU128::from_u64(1_100), LeU128::from_u64(100),
        sha256_bytes(primary_bc), sha256_bytes(core_bc), sha256_bytes(coop_bc), sha256_bytes(tax_bc), cat,
    ).unwrap();
    let mut script = [0u8; 1_024];
    let slen = compile_recoupment_covenant_script_with_cap(&plan, LeU128::from_u64(2_000), &pk_33, &mut script).unwrap();
    let locking = &script[..slen];
    let prev = NftRecoupmentCommitment { recouped_units: LeU128::from_u64(100), nonce: 1, license_graph_prefix: [0x11; 16] };
    let next = NftRecoupmentCommitment { recouped_units: LeU128::from_u64(1_100), nonce: 2, license_graph_prefix: [0x11; 16] };
    let (prev_b, next_b) = (prev.encode(), next.encode());
    let (unlock, ulen) = sign_transition(&sk, &prev_b, &next_b);

    let inputs = [EvalInput {
        value: 1_100, bytecode: locking, token_category: Some(cat),
        token_capability: Some(TokenCapability::Mutable), token_commitment: &prev_b, token_amount: 1_000,
    }];
    let outputs = [
        EvalOutput { value: 700, bytecode: locking, token_category: Some(cat), token_capability: Some(TokenCapability::Mutable), token_commitment: &next_b, token_amount: 700 },
        EvalOutput { value: 200, bytecode: core_bc, token_category: Some(cat), token_capability: None, token_commitment: &[], token_amount: 200 },
        EvalOutput { value: 100, bytecode: coop_bc, token_category: Some(cat), token_capability: None, token_commitment: &[], token_amount: 100 },
        EvalOutput { value: 100, bytecode: tax_bc, token_category: None, token_capability: None, token_commitment: &[], token_amount: 0 },
    ];
    eval_cashvm(&unlock[..ulen], locking, &EvalTxContext { input_index: 0, inputs: &inputs, outputs: &outputs }).unwrap();

    // (b) Valid spend with tax_escrow == 0 (3 outputs, Output 3 omitted)
    let plan_no_tax = plan_tax_subtracted_70_20_10_split(
        LeU128::from_u64(1_000), LeU128::ZERO,
        sha256_bytes(primary_bc), sha256_bytes(core_bc), sha256_bytes(coop_bc), sha256_bytes(tax_bc), cat,
    ).unwrap();
    let mut script_nt = [0u8; 1_024];
    let slen_nt = compile_recoupment_covenant_script_with_cap(&plan_no_tax, LeU128::from_u64(2_000), &pk_33, &mut script_nt).unwrap();
    let lock_nt = &script_nt[..slen_nt];
    let in_nt = [EvalInput { value: 1_000, bytecode: lock_nt, token_category: Some(cat), token_capability: Some(TokenCapability::Mutable), token_commitment: &prev_b, token_amount: 1_000 }];
    let out_nt = [
        EvalOutput { value: 700, bytecode: lock_nt, token_category: Some(cat), token_capability: Some(TokenCapability::Mutable), token_commitment: &next_b, token_amount: 700 },
        EvalOutput { value: 200, bytecode: core_bc, token_category: Some(cat), token_capability: None, token_commitment: &[], token_amount: 200 },
        EvalOutput { value: 100, bytecode: coop_bc, token_category: Some(cat), token_capability: None, token_commitment: &[], token_amount: 100 },
    ];
    eval_cashvm(&unlock[..ulen], lock_nt, &EvalTxContext { input_index: 0, inputs: &in_nt, outputs: &out_nt }).unwrap();
    verify_covenant_outputs(&plan_no_tax, &prev, &next, LeU128::from_u64(2_000), &[
        CovenantOutput { value: LeU128::from_u64(700), bytecode_hash: sha256_bytes(primary_bc), token_category: Some(cat), token_commitment: Some(next_b) },
        CovenantOutput { value: LeU128::from_u64(200), bytecode_hash: sha256_bytes(core_bc), token_category: Some(cat), token_commitment: None },
        CovenantOutput { value: LeU128::from_u64(100), bytecode_hash: sha256_bytes(coop_bc), token_category: Some(cat), token_commitment: None },
    ]).unwrap();

    // (b2) Cap-completion path: next_recouped == cap allows output[0] transition to primary_bytecode_hash
    let mut script_cap = [0u8; 1_024];
    let slen_cap = compile_recoupment_covenant_script_with_cap(&plan, LeU128::from_u64(1_100), &pk_33, &mut script_cap).unwrap();
    let lock_cap = &script_cap[..slen_cap];
    let in_cap = [EvalInput { value: 1_100, bytecode: lock_cap, token_category: Some(cat), token_capability: Some(TokenCapability::Mutable), token_commitment: &prev_b, token_amount: 1_000 }];
    let mut out_cap = outputs;
    out_cap[0].bytecode = primary_bc;
    eval_cashvm(&unlock[..ulen], lock_cap, &EvalTxContext { input_index: 0, inputs: &in_cap, outputs: &out_cap }).unwrap();
}

#[test]
fn covenant_rejects_all_tampered_spends() {
    let (sk, pk_33) = quorum_key();
    let (primary_bc, core_bc, coop_bc, tax_bc) = (b"primary-p2pkh", b"core-p2pkh", b"coop-p2pkh", b"tax-escrow-bc");
    let cat = [0x99u8; 32];
    let plan = plan_tax_subtracted_70_20_10_split(
        LeU128::from_u64(1_100), LeU128::from_u64(100),
        sha256_bytes(primary_bc), sha256_bytes(core_bc), sha256_bytes(coop_bc), sha256_bytes(tax_bc), cat,
    ).unwrap();
    let mut script = [0u8; 1_024];
    let slen = compile_recoupment_covenant_script_with_cap(&plan, LeU128::from_u64(2_000), &pk_33, &mut script).unwrap();
    let locking = &script[..slen];
    let prev = NftRecoupmentCommitment { recouped_units: LeU128::from_u64(100), nonce: 5, license_graph_prefix: [0x11; 16] };
    let next = NftRecoupmentCommitment { recouped_units: LeU128::from_u64(1_100), nonce: 6, license_graph_prefix: [0x11; 16] };
    let (prev_b, next_b) = (prev.encode(), next.encode());
    let (unlock, ulen) = sign_transition(&sk, &prev_b, &next_b);
    let inputs = [EvalInput { value: 1_100, bytecode: locking, token_category: Some(cat), token_capability: Some(TokenCapability::Mutable), token_commitment: &prev_b, token_amount: 1_000 }];
    let good_outs = [
        EvalOutput { value: 700, bytecode: locking, token_category: Some(cat), token_capability: Some(TokenCapability::Mutable), token_commitment: &next_b, token_amount: 700 },
        EvalOutput { value: 200, bytecode: core_bc, token_category: Some(cat), token_capability: None, token_commitment: &[], token_amount: 200 },
        EvalOutput { value: 100, bytecode: coop_bc, token_category: Some(cat), token_capability: None, token_commitment: &[], token_amount: 100 },
        EvalOutput { value: 100, bytecode: tax_bc, token_category: None, token_capability: None, token_commitment: &[], token_amount: 0 },
    ];

    // (c) Tampered next_recouped (+1 and -1 under-report, freshly signed to test OP_ADD OP_NUMEQUALVERIFY)
    for bad_rec in [1_099u64, 1_101u64] {
        let bad_next = NftRecoupmentCommitment { recouped_units: LeU128::from_u64(bad_rec), ..next }.encode();
        let (u, ul) = sign_transition(&sk, &prev_b, &bad_next);
        let mut outs = good_outs; outs[0].token_commitment = &bad_next;
        assert_eq!(eval_cashvm(&u[..ul], locking, &EvalTxContext { input_index: 0, inputs: &inputs, outputs: &outs }), Err(EvalError::NumEqualVerifyFailed));
    }

    // (d) Tampered output[0] bytecode escape before cap
    let mut esc_outs = good_outs; esc_outs[0].bytecode = b"attacker-script";
    assert_eq!(eval_cashvm(&unlock[..ulen], locking, &EvalTxContext { input_index: 0, inputs: &inputs, outputs: &esc_outs }), Err(EvalError::EqualVerifyFailed));

    // (e) Tampered output[1] and output[2] fungible token inflation
    for idx in [1usize, 2usize] {
        let mut inf_outs = good_outs; inf_outs[idx].token_amount += 1;
        assert_eq!(eval_cashvm(&unlock[..ulen], locking, &EvalTxContext { input_index: 0, inputs: &inputs, outputs: &inf_outs }), Err(EvalError::NumEqualVerifyFailed));
    }

    // (f) Tampered quorum signature
    let mut bad_sig = unlock; bad_sig[10] ^= 0x01;
    assert_eq!(eval_cashvm(&bad_sig[..ulen], locking, &EvalTxContext { input_index: 0, inputs: &inputs, outputs: &good_outs }), Err(EvalError::CheckDataSigFailed));

    // (g) Nonce replay (==) and rollback (<), freshly signed to test nonce check
    for bad_nonce in [5u64, 4u64] {
        let bad_next = NftRecoupmentCommitment { nonce: bad_nonce, ..next }.encode();
        let (u, ul) = sign_transition(&sk, &prev_b, &bad_next);
        let mut outs = good_outs; outs[0].token_commitment = &bad_next;
        assert_eq!(eval_cashvm(&u[..ul], locking, &EvalTxContext { input_index: 0, inputs: &inputs, outputs: &outs }), Err(EvalError::VerifyFailed));
    }
}

#[test]
fn opcodes_ql42_v1_cashtokens_prefix_and_script_64bit_limit() {
    assert_eq!((OP_UTXOVALUE, OP_UTXOBYTECODE, OP_ADD, OP_CHECKDATASIGVERIFY), (0xc6, 0xc7, 0x93, 0xbb));
    let (_, pk_33) = quorum_key();
    let plan = plan_tax_subtracted_70_20_10_split(LeU128::from_u64(1_000), LeU128::ZERO, [1; 32], [2; 32], [3; 32], [4; 32], [9; 32]).unwrap();
    let mut buf = [0u8; 1_024];
    assert_eq!(push_script_int_u128(&mut buf, &mut 0, LeU128::from_u64((i64::MAX as u64) + 1)), Err(CashVmError::IntegerExceedsScript64Bit));
    assert_eq!(compile_recoupment_covenant_script_with_cap(&plan, LeU128::from_u64((i64::MAX as u64) + 1), &pk_33, &mut buf), Err(CashVmError::IntegerExceedsScript64Bit));
    assert!(compile_recoupment_covenant_script(&plan, &pk_33, &mut buf).is_ok());

    let mut num_buf = [0u8; 9];
    let n = encode_script_num(i64::MAX, &mut num_buf).unwrap();
    assert_eq!((n, decode_script_num(&num_buf[..n]).unwrap()), (8, i64::MAX));
    assert_eq!(decode_script_num(&[0, 0, 0, 0, 0, 0, 0, 0x80, 0]), Err(EvalError::InvalidNumberLength));

    // CashTokens prefix encode/decode round-trips: mutable, immutable, fungible-only
    let cat = [0x33u8; 32];
    for pfx in [
        CashTokensPrefix { category: cat, nft: Some((TokenCapability::Mutable, &[0xAB; 40])), fungible_amount: 5_000 },
        CashTokensPrefix { category: cat, nft: Some((TokenCapability::Immutable, &[0xCD; 8])), fungible_amount: 0 },
        CashTokensPrefix { category: cat, nft: None, fungible_amount: 42 },
    ] {
        let mut out = [0u8; 96];
        let len = encode_cashtokens_prefix_v2(&pfx, &mut out).unwrap();
        assert_eq!(out[0], PREFIX_TOKEN);
        let (dec, consumed) = decode_cashtokens_prefix(&out[..len]).unwrap();
        assert_eq!((dec, consumed), (pfx, len));
    }
    assert_eq!(decode_cashtokens_prefix(&[PREFIX_TOKEN; 34]), Err(CashVmError::InvalidTokenPrefix));

    // Canonical 83-byte versioned, kind-tagged QL42 anchors
    let er = Ql42Anchor { epoch_root: [0xA1; 32], nquin_digest: [0xB2; 32], epoch: 42_007, flags: 5 };
    let er_s = build_ql42_anchor(&er);
    assert_eq!(er_s.len(), QL42_ANCHOR_LEN);
    assert_eq!(&er_s[0..8], &[OP_RETURN, OP_PUSHDATA1, 0x50, b'Q', b'L', b'4', b'2', QL42_TAG_EPOCH_ROOT_V1]);
    assert_eq!(parse_ql42_anchor(&er_s).unwrap(), er);
    let te = Ql42AnchorPayload::TaxEscrow { rail_mode: 2, escrow_state: 1, flags: 3, epoch: 99, plan_digest: [0xC3; 32], anchor_blake3: [0xD4; 32] };
    let te_s = encode_ql42_anchor(&te);
    assert_eq!(&te_s[0..8], &[OP_RETURN, OP_PUSHDATA1, 0x50, b'Q', b'L', b'4', b'2', QL42_TAG_TAX_ESCROW_V1]);
    assert_eq!(decode_ql42_anchor(&te_s).unwrap(), te);
    assert_eq!(parse_ql42_anchor(&te_s), Err(CashVmError::InvalidAnchorKind { kind: 0x02 }));
    let mut bad_ver = er_s; bad_ver[7] = 0x21;
    assert_eq!(decode_ql42_anchor(&bad_ver), Err(CashVmError::UnsupportedAnchorVersion { version: 2 }));
    let mut bad_kind = er_s; bad_kind[7] = 0x19;
    assert_eq!(decode_ql42_anchor(&bad_kind), Err(CashVmError::InvalidAnchorKind { kind: 9 }));
    let mut bad_rsv = er_s; bad_rsv[82] = 1;
    assert_eq!(decode_ql42_anchor(&bad_rsv), Err(CashVmError::NonZeroReservedByte));
}
