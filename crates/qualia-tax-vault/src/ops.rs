// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Pure `#![no_std]` arithmetic, signing digests, `ML-DSA-65` cosigner verification,
//! dual-leg brokered settlement breakdown, and canonical `qualia_utxo` `QL42` anchor helpers.

use ml_dsa::{EncodedSignature, MlDsa65, Signature as MlDsaSignature};
use qualia_tax::{DualLegBrokerTaxResult, JurisdictionalVerdict, SemanticInstrumentSettlementPlan};
use qualia_utxo::cashvm::{decode_ql42_anchor, encode_ql42_anchor, Ql42AnchorPayload, QL42_ANCHOR_LEN};
use qualia_vault::{compute_70_20_10_split_u128, ct_eq_32, decode_mldsa65_vk, LeU128};

use crate::{
    DualLegSettlementBreakdown, ItcOffsetCosign, RemittanceEndpoint, SettlementOutputSplit,
    TaxEscrowAdjustment, TaxEscrowInstruction, TaxVaultError, QL42_OP_RETURN_LEN,
};

const _: () = {
    assert!(QL42_OP_RETURN_LEN == QL42_ANCHOR_LEN);
};

#[inline]
pub(crate) fn ct_eq_8(a: &[u8; 8], b: &[u8; 8]) -> bool {
    let mut d = 0u8;
    for i in 0..8 { d |= core::hint::black_box(a[i] ^ b[i]); }
    core::hint::black_box(d) == 0
}

#[inline]
pub fn ql42_anchor_digest(op_return: &[u8; QL42_OP_RETURN_LEN]) -> [u8; 32] {
    *blake3::hash(op_return).as_bytes()
}

/// Computes exact 256-bit product `(hi, lo) = a * b`.
fn mul_u128_wide(a: u128, b: u128) -> (u128, u128) {
    let (a_lo, a_hi) = (a & 0xFFFF_FFFF_FFFF_FFFF, a >> 64);
    let (b_lo, b_hi) = (b & 0xFFFF_FFFF_FFFF_FFFF, b >> 64);
    let (p0, p1, p2, p3) = (a_lo * b_lo, a_lo * b_hi, a_hi * b_lo, a_hi * b_hi);
    let mid1 = p1 + (p0 >> 64);
    let (mid, carry1) = mid1.overflowing_add(p2);
    let lo = (p0 & 0xFFFF_FFFF_FFFF_FFFF) | (mid << 64);
    let hi = p3 + (mid >> 64) + (u128::from(carry1) << 64);
    (hi, lo)
}

/// Computes `round_half_up(a * b / denom)` exactly in 256-bit integer math (zero floats).
pub(crate) fn mul_div_round_half_up_u128(a: u128, b: u128, denom: u128) -> Option<u128> {
    if denom == 0 { return None; }
    let (hi0, lo0) = mul_u128_wide(a, b);
    let (lo, carry) = lo0.overflowing_add(denom / 2);
    let hi = hi0.checked_add(u128::from(carry))?;
    if hi >= denom { return None; }
    let (mut rem, mut quot, mut i) = (hi, 0u128, 0usize);
    while i < 128 {
        let bit = (lo >> (127 - i)) & 1;
        let rem_carry = rem >> 127;
        rem = (rem << 1) | bit;
        quot <<= 1;
        if rem_carry != 0 || rem >= denom {
            rem = rem.wrapping_sub(denom);
            quot |= 1;
        }
        i += 1;
    }
    Some(quot)
}

pub fn compute_plan_digest(plan: &SemanticInstrumentSettlementPlan) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-tax-vault/plan-digest/v1\0");
    h.update(&[plan.verdict.as_u8()]);
    h.update(&plan.applied_withholding_bps_u16.to_le_bytes());
    h.update(&plan.applied_indirect_tax_bps_u16.to_le_bytes());
    h.update(&plan.instrument_merkle_root);
    h.update(&plan.net_principal_micro_units.0);
    h.update(&plan.non_royalty_carriage_units.0);
    h.update(&plan.tax_escrow_withholding_units.0);
    h.update(&plan.tax_escrow_indirect_units.0);
    h.update(&plan.coarse_jurisdiction_pair.to_le_bytes());
    h.update(&plan.effective_tai64n_epoch.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Encodes a canonical 83-byte `TaxEscrow` v1 `"QL42"` `OP_RETURN` via `qualia_utxo::cashvm`.
pub fn build_ql42_op_return_with_breakdown(
    instr: &TaxEscrowInstruction, split: &SettlementOutputSplit,
    broker_fee_units: LeU128, principal_gst_units: LeU128, broker_gst_units: LeU128,
) -> [u8; QL42_OP_RETURN_LEN] {
    let mut bh = blake3::Hasher::new();
    bh.update(b"qualia-tax-vault/ql42-anchor/v1\0");
    bh.update(&instr.endpoint.digest());
    bh.update(&instr.escrowed_rwt_units.0);
    bh.update(&instr.escrowed_gst_units.0);
    bh.update(&instr.net_distributable_units.0);
    bh.update(&split.author_units.0);
    bh.update(&split.core_q42_units.0);
    bh.update(&split.coop_reserve_units.0);
    bh.update(&split.split_flags.to_le_bytes());
    if broker_fee_units != LeU128::ZERO || broker_gst_units != LeU128::ZERO {
        bh.update(b"dual-leg\0");
        bh.update(&broker_fee_units.0);
        bh.update(&principal_gst_units.0);
        bh.update(&broker_gst_units.0);
    }
    encode_ql42_anchor(&Ql42AnchorPayload::TaxEscrow {
        rail_mode: instr.rail_mode,
        escrow_state: instr.escrow_state,
        flags: instr.flags,
        epoch: instr.epoch,
        plan_digest: instr.plan_digest,
        anchor_blake3: *bh.finalize().as_bytes(),
    })
}

/// Encodes a canonical 83-byte `TaxEscrow` v1 `"QL42"` `OP_RETURN` anchor for a single-leg instruction.
pub fn build_ql42_op_return(instr: &TaxEscrowInstruction, split: &SettlementOutputSplit) -> [u8; QL42_OP_RETURN_LEN] {
    build_ql42_op_return_with_breakdown(instr, split, LeU128::ZERO, instr.escrowed_gst_units, LeU128::ZERO)
}

/// Decodes and validates a canonical 83-byte `TaxEscrow` v1 `"QL42"` `OP_RETURN` via `qualia_utxo::cashvm`.
pub fn parse_tax_escrow_ql42_op_return(bytes: &[u8]) -> Result<Ql42AnchorPayload, TaxVaultError> {
    let payload = decode_ql42_anchor(bytes)?;
    match payload {
        Ql42AnchorPayload::TaxEscrow { .. } => Ok(payload),
        Ql42AnchorPayload::EpochRoot { .. } => Err(TaxVaultError::InvalidCertValue),
    }
}

/// Domain-separated digest signed by two distinct pinned fiduciaries for `apply_adjustment`.
pub fn adjustment_signing_digest(adj: &TaxEscrowAdjustment, nonce: u64) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-tax-vault/adjustment-digest/v1\0");
    h.update(&adj.adjustment_id);
    h.update(&adj.plan_digest);
    h.update(&adj.credit_note_digest);
    h.update(&adj.refund_rwt_units.0);
    h.update(&adj.refund_gst_units.0);
    h.update(&adj.adjustment_epoch.to_le_bytes());
    h.update(&[adj.reason_code]);
    h.update(&adj.reserved_pad);
    h.update(&nonce.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Domain-separated digest signed by a pinned treasury/bank authority for `remit_to_endpoint`.
pub fn remittance_receipt_digest(
    plan_digest: &[u8; 32], endpoint: &RemittanceEndpoint,
    escrowed_rwt_units: LeU128, escrowed_gst_units: LeU128, epoch: u64, bank_receipt_ref: &[u8; 32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-tax-vault/remittance-receipt/v1\0");
    h.update(plan_digest);
    h.update(&endpoint.digest());
    h.update(&escrowed_rwt_units.0);
    h.update(&escrowed_gst_units.0);
    h.update(&epoch.to_le_bytes());
    h.update(bank_receipt_ref);
    *h.finalize().as_bytes()
}

/// Domain-separated digest co-signed by two distinct pinned ITC signers for `settle_itc_offset`.
pub fn itc_offset_signing_digest(
    plan_digest: &[u8; 32], offset_rwt_units: LeU128, offset_gst_units: LeU128,
    epoch: u64, counter_claim_digest: &[u8; 32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-tax-vault/itc-offset-digest/v1\0");
    h.update(plan_digest);
    h.update(&offset_rwt_units.0);
    h.update(&offset_gst_units.0);
    h.update(&epoch.to_le_bytes());
    h.update(counter_claim_digest);
    *h.finalize().as_bytes()
}

/// Builds a conservation-checked `DualLegSettlementBreakdown` explicitly separating `broker_fee_units`,
/// `principal_gst_escrow_units`, and `broker_gst_escrow_units` without conflating or dropping any leg.
#[allow(clippy::too_many_arguments)]
pub fn settlement_plan_from_dual_leg(
    res: &DualLegBrokerTaxResult, instrument_merkle_root: [u8; 32],
    source_iso3166: u16, residence_iso3166: u16, rwt_bps: u16, gst_bps: u16, epoch: u64,
) -> Result<DualLegSettlementBreakdown, TaxVaultError> {
    if res.reconciliation_variance != LeU128::ZERO { return Err(TaxVaultError::ConservationMismatch); }
    let net_proceeds = res.agreed_gross_ex_gst.checked_sub(res.broker_fee).ok_or(TaxVaultError::ConservationMismatch)?;
    if net_proceeds != res.net_proceeds { return Err(TaxVaultError::ConservationMismatch); }
    let gross_split = res.ip_recoupment_leg.checked_add(res.non_royalty_compute_leg).ok_or(TaxVaultError::ArithmeticOverflow)?;
    if gross_split != res.net_proceeds { return Err(TaxVaultError::ConservationMismatch); }
    let net_ip = res.ip_recoupment_leg.checked_sub(res.principal_rwt_escrow).ok_or(TaxVaultError::ArithmeticOverflow)?;
    let total_gst = res.principal_gst_escrow.checked_add(res.broker_gst_escrow).ok_or(TaxVaultError::ArithmeticOverflow)?;
    let total_escrow = res.principal_rwt_escrow.checked_add(total_gst).ok_or(TaxVaultError::ArithmeticOverflow)?;
    if total_escrow != res.total_branch4_escrow { return Err(TaxVaultError::ConservationMismatch); }
    let net = net_ip.checked_add(res.non_royalty_compute_leg).ok_or(TaxVaultError::ArithmeticOverflow)?;
    if net != res.net_distributable_post_rwt { return Err(TaxVaultError::ConservationMismatch); }
    let outlay = res.agreed_gross_ex_gst.checked_add(total_gst).ok_or(TaxVaultError::ArithmeticOverflow)?;
    if outlay != res.total_buyer_cash_outlay { return Err(TaxVaultError::ConservationMismatch); }
    let (a, c, o) = compute_70_20_10_split_u128(net).ok_or(TaxVaultError::ArithmeticOverflow)?;
    if a != res.primary_author_payout || c != res.core_q42_payout || o != res.coop_reserve_payout {
        return Err(TaxVaultError::ConservationMismatch);
    }
    let plan = SemanticInstrumentSettlementPlan {
        verdict: JurisdictionalVerdict::Permitted,
        reserved_flags: [0u8; 3],
        applied_withholding_bps_u16: rwt_bps,
        applied_indirect_tax_bps_u16: gst_bps,
        instrument_merkle_root,
        net_principal_micro_units: net_ip,
        non_royalty_carriage_units: res.non_royalty_compute_leg,
        tax_escrow_withholding_units: res.principal_rwt_escrow,
        tax_escrow_indirect_units: total_gst,
        coarse_jurisdiction_pair: SemanticInstrumentSettlementPlan::pack_jurisdiction_pair(source_iso3166, residence_iso3166),
        carriage_rwt_bps: 0,
        reserved_tail_pad: 0,
        effective_tai64n_epoch: epoch,
    };
    Ok(DualLegSettlementBreakdown {
        plan,
        broker_fee_units: res.broker_fee,
        principal_gst_escrow_units: res.principal_gst_escrow,
        broker_gst_escrow_units: res.broker_gst_escrow,
        total_gst_escrow_units: total_gst,
        total_buyer_cash_outlay_units: outlay,
    })
}

pub(crate) fn verify_mldsa_cosign_with_ctx(
    digest: &[u8; 32], ctx: &[u8], cs: &ItcOffsetCosign,
    trusted: &[[u8; 32]], untrusted_err: TaxVaultError,
) -> Result<(), TaxVaultError> {
    let pk_digest = *blake3::hash(&cs.signer_pk).as_bytes();
    if !ct_eq_32(&cs.signer_pk_digest, &pk_digest) { return Err(TaxVaultError::InvalidMlDsaKeyOrSignature); }
    let mut pinned = false;
    for t in trusted { pinned |= ct_eq_32(&pk_digest, t); }
    if !pinned { return Err(untrusted_err); }
    let vk = decode_mldsa65_vk(&cs.signer_pk).map_err(|_| TaxVaultError::InvalidMlDsaKeyOrSignature)?;
    let enc = EncodedSignature::<MlDsa65>::try_from(cs.signature.as_slice()).map_err(|_| TaxVaultError::InvalidMlDsaKeyOrSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(TaxVaultError::InvalidMlDsaKeyOrSignature)?;
    if !vk.verify_with_context(digest, ctx, &sig) { return Err(TaxVaultError::InvalidMlDsaKeyOrSignature); }
    Ok(())
}
