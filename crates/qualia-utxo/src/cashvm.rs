// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! 40-byte mutable CashTokens NFT recoupment commitments, 70/20/10 tax-subtracted covenant
//! planner/verifier, and BCH CashVM introspection script compiler (re-exporting `cashvm_ops`).

use k256::elliptic_curve::group::prime::PrimeCurveAffine;
use k256::elliptic_curve::sec1::{FromEncodedPoint, ToEncodedPoint};
use k256::sha2::{Digest, Sha256};
use k256::{AffinePoint, EncodedPoint, ProjectivePoint, Scalar};
use qualia_vault::{compute_70_20_10_split_u128, ct_eq_32, LeU128};

pub use crate::cashvm_ops::*;
use crate::cashvm_ops::{write_byte, write_slice};

/// 40-byte mutable CashTokens NFT state: `[0..16] recouped || [16..24] nonce || [24..40] graph_prefix`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NftRecoupmentCommitment {
    pub recouped_units: LeU128, pub nonce: u64, pub license_graph_prefix: [u8; 16],
}

impl NftRecoupmentCommitment {
    pub fn encode(&self) -> [u8; NFT_COMMITMENT_LEN] {
        let mut out = [0u8; NFT_COMMITMENT_LEN];
        out[0..16].copy_from_slice(&self.recouped_units.0);
        out[16..24].copy_from_slice(&self.nonce.to_le_bytes());
        out[24..40].copy_from_slice(&self.license_graph_prefix);
        out
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, CashVmError> {
        if bytes.len() != NFT_COMMITMENT_LEN { return Err(CashVmError::InvalidCommitmentLength); }
        let (mut r, mut n, mut p) = ([0u8; 16], [0u8; 8], [0u8; 16]);
        r.copy_from_slice(&bytes[0..16]); n.copy_from_slice(&bytes[16..24]); p.copy_from_slice(&bytes[24..40]);
        Ok(Self { recouped_units: LeU128(r), nonce: u64::from_le_bytes(n), license_graph_prefix: p })
    }
    pub fn verify_transition(prev: &Self, next: &Self, delta: LeU128, cap: LeU128) -> Result<(), CashVmError> {
        if prev.license_graph_prefix != next.license_graph_prefix { return Err(CashVmError::LicenseGraphMismatch); }
        if next.nonce <= prev.nonce { return Err(CashVmError::NonMonotonicNonce { prev: prev.nonce, next: next.nonce }); }
        let expected = prev.recouped_units.checked_add(delta).ok_or(CashVmError::ArithmeticOverflow)?;
        if next.recouped_units != expected { return Err(CashVmError::RecoupmentMismatch); }
        if expected.gt(cap) { return Err(CashVmError::RecoupmentCapExceeded); }
        Ok(())
    }
}

/// Verified 70/20/10 tax-subtracted covenant output plan.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CovenantSplitPlan {
    pub gross_units: LeU128, pub tax_escrow_units: LeU128, pub net_units: LeU128,
    pub primary_units: LeU128, pub core_units: LeU128, pub coop_units: LeU128,
    pub primary_bytecode_hash: [u8; 32], pub core_bytecode_hash: [u8; 32],
    pub coop_bytecode_hash: [u8; 32], pub tax_escrow_bytecode_hash: [u8; 32],
    pub token_category: [u8; 32],
}

/// Abstract transaction output verified against a `CovenantSplitPlan`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CovenantOutput {
    pub value: LeU128, pub bytecode_hash: [u8; 32],
    pub token_category: Option<[u8; 32]>, pub token_commitment: Option<[u8; NFT_COMMITMENT_LEN]>,
}

/// Computes `net = gross - tax_escrow` and applies `compute_70_20_10_split_u128(net)`.
#[allow(clippy::too_many_arguments)]
pub fn plan_tax_subtracted_70_20_10_split(
    gross_units: LeU128, tax_escrow_units: LeU128, primary_bytecode_hash: [u8; 32],
    core_bytecode_hash: [u8; 32], coop_bytecode_hash: [u8; 32], tax_escrow_bytecode_hash: [u8; 32],
    token_category: [u8; 32],
) -> Result<CovenantSplitPlan, CashVmError> {
    let net_units = gross_units.checked_sub(tax_escrow_units).ok_or(CashVmError::TaxExceedsGross)?;
    let (primary_units, core_units, coop_units) =
        compute_70_20_10_split_u128(net_units).ok_or(CashVmError::ArithmeticOverflow)?;
    Ok(CovenantSplitPlan {
        gross_units, tax_escrow_units, net_units, primary_units, core_units, coop_units,
        primary_bytecode_hash, core_bytecode_hash, coop_bytecode_hash, tax_escrow_bytecode_hash, token_category,
    })
}

/// Verifies split conservation, NFT progression, and outputs `[0..4]` (or `[0..3]` when tax == 0).
pub fn verify_covenant_outputs(
    plan: &CovenantSplitPlan, prev_nft: &NftRecoupmentCommitment, next_nft: &NftRecoupmentCommitment,
    cap: LeU128, outputs: &[CovenantOutput],
) -> Result<(), CashVmError> {
    let net = plan.gross_units.checked_sub(plan.tax_escrow_units).ok_or(CashVmError::TaxExceedsGross)?;
    let (p, c, o) = compute_70_20_10_split_u128(net).ok_or(CashVmError::ArithmeticOverflow)?;
    if plan.net_units != net || plan.primary_units != p || plan.core_units != c || plan.coop_units != o {
        return Err(CashVmError::InvalidSplitPlan);
    }
    NftRecoupmentCommitment::verify_transition(prev_nft, next_nft, net, cap)?;
    let required = if plan.tax_escrow_units != LeU128::ZERO { 4 } else { 3 };
    if outputs.len() < required { return Err(CashVmError::InsufficientOutputs); }
    let next_bytes = next_nft.encode();
    let expected: [(LeU128, &[u8; 32], Option<&[u8; 32]>, Option<&[u8; NFT_COMMITMENT_LEN]>); 4] = [
        (p, &plan.primary_bytecode_hash, Some(&plan.token_category), Some(&next_bytes)),
        (c, &plan.core_bytecode_hash, Some(&plan.token_category), None),
        (o, &plan.coop_bytecode_hash, Some(&plan.token_category), None),
        (plan.tax_escrow_units, &plan.tax_escrow_bytecode_hash, None, None),
    ];
    let mut total = LeU128::ZERO;
    for (idx, (val, hash, cat, nft)) in expected.iter().take(required).enumerate() {
        let out = &outputs[idx];
        let cat_ok = matches!((out.token_category.as_ref(), *cat), (Some(a), Some(b)) if ct_eq_32(a, b))
            || (out.token_category.is_none() && cat.is_none());
        let nft_ok = matches!((out.token_commitment.as_ref(), *nft), (Some(a), Some(b)) if a == b)
            || (out.token_commitment.is_none() && nft.is_none());
        if out.value != *val || !ct_eq_32(&out.bytecode_hash, hash) || !cat_ok || !nft_ok {
            return Err(CashVmError::OutputMismatch { index: idx });
        }
        total = total.checked_add(out.value).ok_or(CashVmError::ArithmeticOverflow)?;
    }
    if total != plan.gross_units { return Err(CashVmError::ConservationMismatch); }
    Ok(())
}

/// Validates a 33-byte SEC1 compressed secp256k1 public key (`0x02` even-Y or `0x03` odd-Y).
pub fn validate_compressed_pk(pubkey_33: &[u8; 33]) -> Result<AffinePoint, CashVmError> {
    if pubkey_33[0] != 0x02 && pubkey_33[0] != 0x03 { return Err(CashVmError::InvalidPubkey); }
    let ep = EncodedPoint::from_bytes(pubkey_33.as_slice()).map_err(|_| CashVmError::InvalidPubkey)?;
    let pt = Option::<AffinePoint>::from(AffinePoint::from_encoded_point(&ep)).ok_or(CashVmError::InvalidPubkey)?;
    if bool::from(pt.is_identity()) { return Err(CashVmError::InvalidPubkey); }
    Ok(pt)
}

fn emit_commitment_len_40_verify(out: &mut [u8], pos: &mut usize, is_output: bool) -> Result<(), CashVmError> {
    let prefix = if is_output { [OP_0, OP_OUTPUTTOKENCOMMITMENT] } else { [OP_INPUTINDEX, OP_UTXOTOKENCOMMITMENT] };
    write_slice(out, pos, &prefix)?;
    push_minimal_data(out, pos, &[NFT_COMMITMENT_LEN as u8])?;
    write_slice(out, pos, &[OP_SPLIT, OP_NIP, OP_0, OP_EQUALVERIFY])
}

fn emit_commitment_u32_to_num(out: &mut [u8], pos: &mut usize, is_output: bool, skip: u8) -> Result<(), CashVmError> {
    let prefix = if is_output { [OP_0, OP_OUTPUTTOKENCOMMITMENT] } else { [OP_INPUTINDEX, OP_UTXOTOKENCOMMITMENT] };
    write_slice(out, pos, &prefix)?;
    if skip > 0 { push_minimal_data(out, pos, &[skip])?; write_slice(out, pos, &[OP_SPLIT, OP_NIP])?; }
    push_minimal_data(out, pos, &[4])?; write_slice(out, pos, &[OP_SPLIT, OP_DROP])?;
    push_minimal_data(out, pos, &[0x00])?; write_slice(out, pos, &[OP_CAT, OP_BIN2NUM])
}

fn emit_commitment_u64_lt_verify(out: &mut [u8], pos: &mut usize, skip: u8) -> Result<(), CashVmError> {
    emit_commitment_u32_to_num(out, pos, false, skip + 4)?;
    emit_commitment_u32_to_num(out, pos, true, skip + 4)?;
    write_slice(out, pos, &[OP_NUMEQUAL, OP_IF])?;
    emit_commitment_u32_to_num(out, pos, false, skip)?;
    emit_commitment_u32_to_num(out, pos, true, skip)?;
    write_slice(out, pos, &[OP_LESSTHAN, OP_VERIFY, OP_ELSE])?;
    emit_commitment_u32_to_num(out, pos, false, skip + 4)?;
    emit_commitment_u32_to_num(out, pos, true, skip + 4)?;
    write_slice(out, pos, &[OP_LESSTHAN, OP_VERIFY, OP_ENDIF])
}

fn emit_commitment_u64_to_num(out: &mut [u8], pos: &mut usize, is_output: bool, skip: u8, check_hi_zero: bool) -> Result<(), CashVmError> {
    let prefix = if is_output { [OP_0, OP_OUTPUTTOKENCOMMITMENT] } else { [OP_INPUTINDEX, OP_UTXOTOKENCOMMITMENT] };
    if check_hi_zero {
        write_slice(out, pos, &prefix)?;
        push_minimal_data(out, pos, &[skip + 8])?; write_slice(out, pos, &[OP_SPLIT, OP_NIP])?;
        push_minimal_data(out, pos, &[8])?; write_slice(out, pos, &[OP_SPLIT, OP_DROP])?;
        push_minimal_data(out, pos, &[0u8; 8])?; write_byte(out, pos, OP_EQUALVERIFY)?;
    }
    write_slice(out, pos, &prefix)?;
    if skip > 0 { push_minimal_data(out, pos, &[skip])?; write_slice(out, pos, &[OP_SPLIT, OP_NIP])?; }
    push_minimal_data(out, pos, &[8])?; write_slice(out, pos, &[OP_SPLIT, OP_DROP])?;
    push_minimal_data(out, pos, &[0x00])?; write_slice(out, pos, &[OP_CAT, OP_BIN2NUM])
}

/// Compiles stack-clean BCH CashVM introspection bytecode enforcing:
/// quorum `OP_CHECKDATASIGVERIFY` over `(prev_commit || next_commit)` against pinned `quorum_pubkey_33`
/// (`0x02`/`0x03 || x`), exact 40-byte commitments, output count (4 if `tax > 0` else 3),
/// `next_recouped == prev + net <= cap`, `output[0]` bytecode self-preservation (or `primary_bytecode_hash`
/// on cap completion), full unsigned `u64` monotonic nonce, immutable license graph prefix,
/// fungible conservation across outputs `0..=2`, and 70/20/10 values.
pub fn compile_recoupment_covenant_script_with_cap(
    plan: &CovenantSplitPlan, cap: LeU128, quorum_pubkey_33: &[u8; 33], out: &mut [u8],
) -> Result<usize, CashVmError> {
    let _ = validate_compressed_pk(quorum_pubkey_33)?;
    let net = plan.gross_units.checked_sub(plan.tax_escrow_units).ok_or(CashVmError::TaxExceedsGross)?;
    let (p, c, o) = compute_70_20_10_split_u128(net).ok_or(CashVmError::ArithmeticOverflow)?;
    if plan.net_units != net || plan.primary_units != p || plan.core_units != c || plan.coop_units != o {
        return Err(CashVmError::InvalidSplitPlan);
    }
    for v in [plan.gross_units, plan.tax_escrow_units, plan.net_units, p, c, o, cap] {
        if v.to_u128() > i64::MAX as u128 { return Err(CashVmError::IntegerExceedsScript64Bit); }
    }
    let has_tax = plan.tax_escrow_units != LeU128::ZERO;
    let mut mutable_cat = [0u8; 33];
    mutable_cat[..32].copy_from_slice(&plan.token_category);
    mutable_cat[32] = TOKEN_CAPABILITY_MUTABLE;
    let mut pos = 0usize;
    emit_commitment_len_40_verify(out, &mut pos, false)?;
    emit_commitment_len_40_verify(out, &mut pos, true)?;
    write_slice(out, &mut pos, &[OP_INPUTINDEX, OP_UTXOTOKENCOMMITMENT, OP_0, OP_OUTPUTTOKENCOMMITMENT, OP_CAT])?;
    push_minimal_data(out, &mut pos, quorum_pubkey_33)?;
    write_slice(out, &mut pos, &[OP_CHECKDATASIGVERIFY, OP_TXOUTPUTCOUNT, if has_tax { OP_4 } else { OP_3 }, OP_NUMEQUALVERIFY])?;
    write_slice(out, &mut pos, &[OP_INPUTINDEX, OP_UTXOTOKENCATEGORY])?;
    push_minimal_data(out, &mut pos, &mutable_cat)?; write_byte(out, &mut pos, OP_EQUALVERIFY)?;
    emit_commitment_u64_to_num(out, &mut pos, false, 0, true)?;
    push_script_int_u128(out, &mut pos, plan.net_units)?; write_byte(out, &mut pos, OP_ADD)?;
    emit_commitment_u64_to_num(out, &mut pos, true, 0, true)?;
    write_slice(out, &mut pos, &[OP_TUCK, OP_NUMEQUALVERIFY, OP_DUP])?;
    push_script_int_u128(out, &mut pos, cap)?; write_slice(out, &mut pos, &[OP_LESSTHANOREQUAL, OP_VERIFY])?;
    push_script_int_u128(out, &mut pos, cap)?;
    write_slice(out, &mut pos, &[OP_LESSTHAN, OP_IF, OP_INPUTINDEX, OP_UTXOBYTECODE, OP_0, OP_OUTPUTBYTECODE, OP_EQUALVERIFY, OP_ELSE, OP_0, OP_OUTPUTBYTECODE, OP_SHA256])?;
    push_minimal_data(out, &mut pos, &plan.primary_bytecode_hash)?;
    write_slice(out, &mut pos, &[OP_EQUALVERIFY, OP_ENDIF])?;
    emit_commitment_u64_lt_verify(out, &mut pos, 16)?;
    write_slice(out, &mut pos, &[OP_INPUTINDEX, OP_UTXOTOKENCOMMITMENT])?;
    push_minimal_data(out, &mut pos, &[24])?; write_slice(out, &mut pos, &[OP_SPLIT, OP_NIP, OP_0, OP_OUTPUTTOKENCOMMITMENT])?;
    push_minimal_data(out, &mut pos, &[24])?; write_slice(out, &mut pos, &[OP_SPLIT, OP_NIP, OP_EQUALVERIFY])?;
    write_slice(out, &mut pos, &[OP_0, OP_OUTPUTTOKENAMOUNT, OP_1, OP_OUTPUTTOKENAMOUNT, OP_ADD, OP_2, OP_OUTPUTTOKENAMOUNT, OP_ADD, OP_INPUTINDEX, OP_UTXOTOKENAMOUNT, OP_NUMEQUALVERIFY, OP_INPUTINDEX, OP_UTXOVALUE])?;
    push_script_int_u128(out, &mut pos, plan.gross_units)?;
    write_slice(out, &mut pos, &[OP_NUMEQUALVERIFY, OP_0, OP_OUTPUTTOKENCATEGORY])?;
    push_minimal_data(out, &mut pos, &mutable_cat)?;
    write_slice(out, &mut pos, &[OP_EQUALVERIFY, OP_0, OP_OUTPUTVALUE])?;
    push_script_int_u128(out, &mut pos, p)?; write_byte(out, &mut pos, OP_NUMEQUALVERIFY)?;
    for (idx_op, amount, hash) in [(OP_1, c, &plan.core_bytecode_hash), (OP_2, o, &plan.coop_bytecode_hash)] {
        write_slice(out, &mut pos, &[idx_op, OP_OUTPUTTOKENCATEGORY])?;
        push_minimal_data(out, &mut pos, &plan.token_category)?;
        write_slice(out, &mut pos, &[OP_EQUALVERIFY, idx_op, OP_OUTPUTVALUE])?;
        push_script_int_u128(out, &mut pos, amount)?;
        write_slice(out, &mut pos, &[OP_NUMEQUALVERIFY, idx_op, OP_OUTPUTBYTECODE, OP_SHA256])?;
        push_minimal_data(out, &mut pos, hash)?; write_byte(out, &mut pos, OP_EQUALVERIFY)?;
    }
    if has_tax {
        write_slice(out, &mut pos, &[OP_3, OP_OUTPUTTOKENCATEGORY, OP_0, OP_EQUALVERIFY, OP_3, OP_OUTPUTVALUE])?;
        push_script_int_u128(out, &mut pos, plan.tax_escrow_units)?;
        write_slice(out, &mut pos, &[OP_NUMEQUALVERIFY, OP_3, OP_OUTPUTBYTECODE, OP_SHA256])?;
        push_minimal_data(out, &mut pos, &plan.tax_escrow_bytecode_hash)?; write_byte(out, &mut pos, OP_EQUALVERIFY)?;
    }
    write_byte(out, &mut pos, OP_1)?; Ok(pos)
}

/// Compiles covenant bytecode with cap set to CashVM's maximum 8-byte signed integer (`i64::MAX`).
pub fn compile_recoupment_covenant_script(
    plan: &CovenantSplitPlan, quorum_pubkey_33: &[u8; 33], out: &mut [u8],
) -> Result<usize, CashVmError> {
    compile_recoupment_covenant_script_with_cap(plan, LeU128::from_u64(i64::MAX as u64), quorum_pubkey_33, out)
}

/// Emits an `OP_CHECKDATASIGVERIFY` (or `OP_CHECKDATASIG` if `!verify`) oracle clause.
pub fn compile_checkdatasig_clause(pubkey_33: &[u8; 33], verify: bool, out: &mut [u8]) -> Result<usize, CashVmError> {
    let _ = validate_compressed_pk(pubkey_33)?;
    let mut pos = 0usize;
    push_minimal_data(out, &mut pos, pubkey_33)?;
    write_byte(out, &mut pos, if verify { OP_CHECKDATASIGVERIFY } else { OP_CHECKDATASIG })?;
    Ok(pos)
}

pub const NATIVE_COVENANT_MSG_LEN: usize = 104;

/// Builds the 104-byte message authenticated by `NativeCovenantEscrow` CashVM `OP_CHECKDATASIGVERIFY`.
pub fn native_covenant_signing_msg(
    epoch_root: &[u8; 32], nquin_digest: &[u8; 32], instruction_digest: &[u8; 32], epoch: u64,
) -> [u8; NATIVE_COVENANT_MSG_LEN] {
    let mut msg = [0u8; NATIVE_COVENANT_MSG_LEN];
    msg[0..32].copy_from_slice(epoch_root); msg[32..64].copy_from_slice(nquin_digest);
    msg[64..96].copy_from_slice(instruction_digest); msg[96..104].copy_from_slice(&epoch.to_le_bytes());
    msg
}

/// Builds a `NativeCovenantEscrow` witness: `[QL42_ANCHOR_83 || push_minimal(bch_schnorr_sig_64)]`.
pub fn build_native_covenant_witness(
    anchor: &Ql42Anchor, instruction_digest: &[u8; 32], authority_sk: &Scalar,
) -> Result<[u8; QL42_ANCHOR_LEN + 65], CashVmError> {
    let msg = native_covenant_signing_msg(&anchor.epoch_root, &anchor.nquin_digest, instruction_digest, anchor.epoch);
    let d = Sha256::digest(msg);
    let mut digest = [0u8; 32]; digest.copy_from_slice(d.as_slice());
    let sig = crate::cashvm_eval::sign_bch_schnorr(authority_sk, &digest).map_err(|_| CashVmError::InvalidPubkey)?;
    let mut out = [0u8; QL42_ANCHOR_LEN + 65];
    out[..QL42_ANCHOR_LEN].copy_from_slice(&build_ql42_anchor(anchor));
    let mut pos = QL42_ANCHOR_LEN;
    push_minimal_data(&mut out, &mut pos, &sig)?;
    Ok(out)
}

pub const NATIVE_COVENANT_WITNESS_LEN: usize = QL42_ANCHOR_LEN + 65 + 65 + 32;

fn covenant_output_plan_and_commitments(
    instruction: &crate::PayIdInstructionCommitment,
) -> Result<(CovenantSplitPlan, LeU128, NftRecoupmentCommitment, NftRecoupmentCommitment), crate::UtxoError> {
    let (gross, tax, net) = (instruction.amount_units, instruction.tax_escrow_units, instruction.net_amount()?);
    if gross.to_u128() > i64::MAX as u128 { return Err(CashVmError::IntegerExceedsScript64Bit.into()); }
    let sha256_32 = |b: &[u8]| -> [u8; 32] { let mut o = [0u8; 32]; o.copy_from_slice(Sha256::digest(b).as_slice()); o };
    let plan = plan_tax_subtracted_70_20_10_split(
        gross, tax, sha256_32(&instruction.payid_hash), sha256_32(&instruction.bsb_account_commitment),
        sha256_32(&instruction.reference_code), sha256_32(&instruction.issuer_commitment), instruction.settlement_plan_digest,
    )?;
    let mut prefix = [0u8; 16];
    prefix.copy_from_slice(&instruction.settlement_plan_digest[..16]);
    let cap = LeU128::from_u64(i64::MAX as u64);
    let prev = NftRecoupmentCommitment { recouped_units: LeU128::ZERO, nonce: 1, license_graph_prefix: prefix };
    let next = NftRecoupmentCommitment { recouped_units: net, nonce: 2, license_graph_prefix: prefix };
    Ok((plan, cap, prev, next))
}

/// Builds a full `NativeCovenantEscrow` witness:
/// `[QL42_ANCHOR_83 || push_minimal(anchor_sig_64) || push_minimal(cov_sig_64) || out_vals_4xu64_le]`.
pub fn build_native_covenant_witness_for_instruction(
    anchor: &Ql42Anchor,
    instruction: &crate::PayIdInstructionCommitment,
    authority_sk: &Scalar,
) -> Result<[u8; NATIVE_COVENANT_WITNESS_LEN], crate::UtxoError> {
    let base = build_native_covenant_witness(anchor, &instruction.commitment_digest(), authority_sk)?;
    let (plan, _cap, prev_nft, next_nft) = covenant_output_plan_and_commitments(instruction)?;
    let mut msg = [0u8; 80];
    msg[..40].copy_from_slice(&prev_nft.encode());
    msg[40..].copy_from_slice(&next_nft.encode());
    let mut dig = [0u8; 32]; dig.copy_from_slice(Sha256::digest(msg).as_slice());
    let cov_sig = crate::cashvm_eval::sign_bch_schnorr(authority_sk, &dig).map_err(|_| CashVmError::InvalidPubkey)?;
    let mut out = [0u8; NATIVE_COVENANT_WITNESS_LEN];
    out[..QL42_ANCHOR_LEN + 65].copy_from_slice(&base);
    let mut pos = QL42_ANCHOR_LEN + 65;
    push_minimal_data(&mut out, &mut pos, &cov_sig)?;
    for v in [plan.primary_units, plan.core_units, plan.coop_units, plan.tax_escrow_units] {
        let val = u64::try_from(v.to_u128()).map_err(|_| CashVmError::IntegerExceedsScript64Bit)?;
        out[pos..pos + 8].copy_from_slice(&val.to_le_bytes());
        pos += 8;
    }
    Ok(out)
}

/// Returns the compressed 33-byte SEC1 public key (`0x02`/`0x03`) for `secret`.
pub fn compressed_pk_from_scalar(secret: &Scalar) -> Result<[u8; 33], CashVmError> {
    if *secret == Scalar::ZERO { return Err(CashVmError::InvalidPubkey); }
    let ep = (ProjectivePoint::GENERATOR * *secret).to_affine().to_encoded_point(true);
    ep.as_bytes().try_into().map_err(|_| CashVmError::InvalidPubkey)
}

/// Verifies a `NativeCovenantEscrow` witness executing BOTH the `QL42` anchor `OP_CHECKDATASIGVERIFY`
/// and the compiled 70/20/10 recoupment CashVM covenant script over 3 (tax == 0) or 4 (tax > 0) outputs.
pub(crate) fn verify_native_covenant_witness(
    witness: &[u8], epoch_root: &[u8; 32], nquin_digest: &[u8; 32],
    instruction: &crate::PayIdInstructionCommitment,
    instruction_digest: &[u8; 32], epoch: u64, authority_pk_33: &[u8; 33],
) -> Result<(), crate::UtxoError> {
    if witness.len() != NATIVE_COVENANT_WITNESS_LEN { return Err(crate::UtxoError::InvalidRailWitness); }
    let anchor = parse_ql42_anchor(&witness[..QL42_ANCHOR_LEN])?;
    if !ct_eq_32(&anchor.epoch_root, epoch_root) || !ct_eq_32(&anchor.nquin_digest, nquin_digest) || anchor.epoch != epoch {
        return Err(crate::UtxoError::AnchorFieldMismatch);
    }
    let _ = validate_compressed_pk(authority_pk_33)?;
    let msg = native_covenant_signing_msg(epoch_root, nquin_digest, instruction_digest, epoch);
    let (mut locking, mut pos) = ([0u8; 160], 0usize);
    push_minimal_data(&mut locking, &mut pos, &msg)?;
    push_minimal_data(&mut locking, &mut pos, authority_pk_33)?;
    write_slice(&mut locking, &mut pos, &[OP_CHECKDATASIGVERIFY, OP_1])?;
    let dummy = crate::cashvm_eval::EvalInput {
        value: 0, bytecode: &locking[..pos], token_category: None,
        token_capability: None, token_commitment: &[], token_amount: 0,
    };
    let tx = crate::cashvm_eval::EvalTxContext { input_index: 0, inputs: &[dummy], outputs: &[] };
    crate::cashvm_eval::eval_cashvm(&witness[QL42_ANCHOR_LEN..QL42_ANCHOR_LEN + 65], &locking[..pos], &tx)
        .map_err(|_| crate::UtxoError::InvalidRailWitness)?;
    let (plan, cap, prev_nft, next_nft) = covenant_output_plan_and_commitments(instruction)?;
    let (prev_b, next_b) = (prev_nft.encode(), next_nft.encode());
    let mut cov_script = [0u8; 1_024];
    let slen = compile_recoupment_covenant_script_with_cap(&plan, cap, authority_pk_33, &mut cov_script)?;
    let cov_lock = &cov_script[..slen];
    let vals_off = QL42_ANCHOR_LEN + 130;
    let rd = |i: usize| { let o = vals_off + i * 8; u64::from_le_bytes(witness[o..o + 8].try_into().unwrap()) };
    let (out_p, out_c, out_o, out_t) = (rd(0), rd(1), rd(2), rd(3));
    let gross_u64 = u64::try_from(plan.gross_units.to_u128()).map_err(|_| CashVmError::IntegerExceedsScript64Bit)?;
    let net_u64 = u64::try_from(plan.net_units.to_u128()).map_err(|_| CashVmError::IntegerExceedsScript64Bit)?;
    let has_tax = plan.tax_escrow_units != LeU128::ZERO || out_t != 0;
    let out0_bc: &[u8] = if next_nft.recouped_units == cap { &instruction.payid_hash } else { cov_lock };
    let ins = [crate::cashvm_eval::EvalInput {
        value: gross_u64, bytecode: cov_lock, token_category: Some(plan.token_category),
        token_capability: Some(TokenCapability::Mutable), token_commitment: &prev_b, token_amount: net_u64,
    }];
    let outs = [
        crate::cashvm_eval::EvalOutput { value: out_p, bytecode: out0_bc, token_category: Some(plan.token_category), token_capability: Some(TokenCapability::Mutable), token_commitment: &next_b, token_amount: out_p },
        crate::cashvm_eval::EvalOutput { value: out_c, bytecode: &instruction.bsb_account_commitment, token_category: Some(plan.token_category), token_capability: None, token_commitment: &[], token_amount: out_c },
        crate::cashvm_eval::EvalOutput { value: out_o, bytecode: &instruction.reference_code, token_category: Some(plan.token_category), token_capability: None, token_commitment: &[], token_amount: out_o },
        crate::cashvm_eval::EvalOutput { value: out_t, bytecode: &instruction.issuer_commitment, token_category: None, token_capability: None, token_commitment: &[], token_amount: 0 },
    ];
    let cov_tx = crate::cashvm_eval::EvalTxContext { input_index: 0, inputs: &ins, outputs: if has_tax { &outs[..4] } else { &outs[..3] } };
    crate::cashvm_eval::eval_cashvm(&witness[QL42_ANCHOR_LEN + 65..vals_off], cov_lock, &cov_tx)
        .map_err(|_| crate::UtxoError::InvalidRailWitness)
}
