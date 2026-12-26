// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` UTXO settlement rail abstraction, 216-byte `PayIdInstructionCommitment` ABI,
//! BCH CashVM/CashTokens covenants, 83-byte `"QL42"` anchors, `MuSig2`/BIP-340, adaptor swaps,
//! and optional `alloc`-gated `FROST` (`frost-secp256k1-tr`) threshold clearing.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod cashvm;
pub mod frost_musig;

use core::mem::{align_of, offset_of, size_of};
use qualia_vault::{
    compute_70_20_10_split_u128, ct_eq_32, CanonicalCborReader, HybridChannelVoucher, LeU128,
    SettlementRailMode, M31_PRIME,
};

pub use cashvm::{
    build_ql42_anchor, compile_checkdatasig_clause, compile_recoupment_covenant_script,
    encode_cashtokens_prefix, parse_ql42_anchor, plan_tax_subtracted_70_20_10_split,
    push_minimal_data, push_script_int_u128, read_minimal_data, verify_covenant_outputs,
    CashVmError, CovenantOutput, CovenantSplitPlan, NftRecoupmentCommitment, Ql42Anchor,
    LOKAD_ID_QUALIA, NFT_COMMITMENT_LEN, OP_CHECKDATASIG, OP_CHECKDATASIGVERIFY, OP_INPUTINDEX,
    OP_OUTPUTBYTECODE, OP_OUTPUTTOKENAMOUNT, OP_OUTPUTTOKENCATEGORY, OP_OUTPUTTOKENCOMMITMENT,
    OP_OUTPUTVALUE, OP_RETURN, OP_UTXOBYTECODE, OP_UTXOTOKENAMOUNT, OP_UTXOTOKENCATEGORY,
    OP_UTXOTOKENCOMMITMENT, OP_UTXOVALUE, PREFIX_TOKEN, QL42_ANCHOR_LEN, QL42_PAYLOAD_LEN,
};
pub use frost_musig::{
    adaptor_complete, adaptor_extract_secret, adaptor_presign, adaptor_verify_presig,
    musig2_agg_nonces, musig2_combine_partials, musig2_key_agg, musig2_key_agg_coeff,
    musig2_nonce_gen, musig2_partial_sign, nquin_audit_digest, tagged_sha256,
    verify_bip340_schnorr, AdaptorPreSignature, FrostMuSigError, MuSig2KeyAgg, MuSig2NoncePair,
    MAX_MUSIG_KEYS,
};
#[cfg(feature = "alloc")]
pub use frost_musig::{frost_sign_and_verify_2_of_3, FrostQuorumSignature};

pub const PAYID_FLAG_TAX_ESCROW_INCLUDED: u8 = 1 << 0;
pub const PAYID_FLAG_ATOMIC_DVP: u8 = 1 << 1;
pub const PAYID_FLAG_NON_CUSTODIAL_BROKER: u8 = 1 << 2;
pub const PAYID_FLAG_REQUIRES_CO_ATTESTATION: u8 = 1 << 3;
pub const PAYID_FLAG_KNOWN_MASK: u8 = 0x0F;

/// Errors returned by `PayIdInstructionCommitment` validation and `SettlementRail` execution.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum UtxoError {
    InvalidRailMode { got: u8 },
    RailModeMismatch { expected: SettlementRailMode, got: SettlementRailMode },
    NonZeroPadding,
    UnknownFlags { flags: u8 },
    ZeroAmount,
    EmptyCurrencyCode,
    TaxExceedsGross,
    InstructionExpired { now_epoch: u64, expires_epoch: u64 },
    ArithmeticOverflow,
    InvalidVoucher,
    VoucherUnderfunded,
    InvalidRailWitness,
    AnchorFieldMismatch,
    DigestMismatch,
    SplitMismatch,
    ConservationMismatch,
    CashVm(CashVmError),
    Crypto(FrostMuSigError),
}

impl From<CashVmError> for UtxoError { fn from(err: CashVmError) -> Self { Self::CashVm(err) } }
impl From<FrostMuSigError> for UtxoError { fn from(err: FrostMuSigError) -> Self { Self::Crypto(err) } }

/// Zero-copy 216-byte payment instruction commitment binding fiat PayID/BSB rails to `.q42` plans.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PayIdInstructionCommitment {
    pub settlement_plan_digest: [u8; 32],
    pub payid_hash: [u8; 32],
    pub bsb_account_commitment: [u8; 32],
    pub reference_code: [u8; 32],
    pub amount_units: LeU128,
    pub tax_escrow_units: LeU128,
    pub currency_code: [u8; 8],
    pub rail_mode: u8,
    pub flags: u8,
    pub reserved_pad: [u8; 6],
    pub expires_epoch: u64,
    pub issuer_commitment: [u8; 32],
}

impl PayIdInstructionCommitment {
    /// Validates padding, flags, rail discriminant, currency, expiry, and `tax_escrow <= amount`.
    pub fn validate_header(&self, now_epoch: u64) -> Result<SettlementRailMode, UtxoError> {
        if self.reserved_pad != [0u8; 6] { return Err(UtxoError::NonZeroPadding); }
        if (self.flags & !PAYID_FLAG_KNOWN_MASK) != 0 { return Err(UtxoError::UnknownFlags { flags: self.flags }); }
        let mode = SettlementRailMode::from_u8(self.rail_mode).ok_or(UtxoError::InvalidRailMode { got: self.rail_mode })?;
        if self.amount_units == LeU128::ZERO { return Err(UtxoError::ZeroAmount); }
        if self.currency_code == [0u8; 8] { return Err(UtxoError::EmptyCurrencyCode); }
        if self.tax_escrow_units.gt(self.amount_units) { return Err(UtxoError::TaxExceedsGross); }
        if now_epoch > self.expires_epoch {
            return Err(UtxoError::InstructionExpired { now_epoch, expires_epoch: self.expires_epoch });
        }
        Ok(mode)
    }

    /// Computes `net = amount_units - tax_escrow_units` without underflow.
    #[inline]
    pub fn net_amount(&self) -> Result<LeU128, UtxoError> {
        self.amount_units.checked_sub(self.tax_escrow_units).ok_or(UtxoError::TaxExceedsGross)
    }

    /// Splits net units after tax escrow using canonical 70/20/10 round-half-up basis points.
    #[inline]
    pub fn split_net_70_20_10(&self) -> Result<(LeU128, LeU128, LeU128), UtxoError> {
        compute_70_20_10_split_u128(self.net_amount()?).ok_or(UtxoError::ArithmeticOverflow)
    }

    /// Computes a domain-separated BLAKE3 digest binding every field of this instruction.
    pub fn commitment_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-utxo/payid-instruction/v1\0");
        h.update(&self.settlement_plan_digest); h.update(&self.payid_hash);
        h.update(&self.bsb_account_commitment); h.update(&self.reference_code);
        h.update(&self.amount_units.0); h.update(&self.tax_escrow_units.0);
        h.update(&self.currency_code); h.update(&[self.rail_mode, self.flags]);
        h.update(&self.reserved_pad); h.update(&self.expires_epoch.to_le_bytes());
        h.update(&self.issuer_commitment);
        *h.finalize().as_bytes()
    }
}

/// Borrowed zero-heap input bundle passed into a `SettlementRail` implementation.
#[derive(Copy, Clone, Debug)]
pub struct SettlementRequest<'a> {
    pub instruction: &'a PayIdInstructionCommitment,
    pub epoch: u64,
    pub epoch_root: [u8; 32],
    pub nquin_digest: [u8; 32],
    pub voucher: Option<&'a HybridChannelVoucher>,
    pub rail_witness: &'a [u8],
}

/// Conservation-checked receipt emitted by `SettlementRail::prepare_settlement`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SettlementReceipt {
    pub rail_mode: SettlementRailMode,
    pub instruction_digest: [u8; 32],
    pub settlement_ref_digest: [u8; 32],
    pub net_primary: LeU128,
    pub net_core: LeU128,
    pub net_coop: LeU128,
    pub tax_escrow: LeU128,
    pub settled_epoch: u64,
}

/// Chain-agnostic settlement rail abstraction covering all 5 `SettlementRailMode` variants.
pub trait SettlementRail {
    fn mode(&self) -> SettlementRailMode;
    fn is_non_custodial(&self) -> bool;
    fn validate_request(&self, req: &SettlementRequest<'_>) -> Result<(), UtxoError>;
    fn prepare_settlement(&self, req: &SettlementRequest<'_>) -> Result<SettlementReceipt, UtxoError>;
    fn verify_receipt(&self, receipt: &SettlementReceipt, instruction: &PayIdInstructionCommitment) -> Result<(), UtxoError>;
}

fn validate_optional_voucher(req: &SettlementRequest<'_>) -> Result<(), UtxoError> {
    if let Some(v) = req.voucher {
        if v._trailing_padding != [0u8; 3] || v.rln_y_m31() >= M31_PRIME { return Err(UtxoError::InvalidVoucher); }
        if !v.cumulative_units.ge(req.instruction.amount_units) { return Err(UtxoError::VoucherUnderfunded); }
    }
    Ok(())
}

fn validate_rail_witness(mode: SettlementRailMode, req: &SettlementRequest<'_>) -> Result<(), UtxoError> {
    match mode {
        SettlementRailMode::NativeCovenantEscrow => {
            let anchor = parse_ql42_anchor(req.rail_witness)?;
            if !ct_eq_32(&anchor.epoch_root, &req.epoch_root) || !ct_eq_32(&anchor.nquin_digest, &req.nquin_digest) || anchor.epoch != req.epoch {
                return Err(UtxoError::AnchorFieldMismatch);
            }
            Ok(())
        }
        SettlementRailMode::ThresholdQuorumClearing => {
            if req.rail_witness.len() != 96 { return Err(UtxoError::InvalidRailWitness); }
            let (mut pk, mut sig) = ([0u8; 32], [0u8; 64]);
            pk.copy_from_slice(&req.rail_witness[0..32]);
            sig.copy_from_slice(&req.rail_witness[32..96]);
            verify_bip340_schnorr(&pk, &req.instruction.commitment_digest(), &sig)?;
            Ok(())
        }
        SettlementRailMode::CooperativeFiatReserve => {
            let mut r = CanonicalCborReader::new(req.rail_witness);
            r.expect_cbor_ld_tag().map_err(|_| UtxoError::InvalidRailWitness)?;
            if r.read_map_len().map_err(|_| UtxoError::InvalidRailWitness)? == 0 { return Err(UtxoError::InvalidRailWitness); }
            Ok(())
        }
        SettlementRailMode::AtomicDvpDepositTokenOrCbdc | SettlementRailMode::NonCustodialBrokeredDvp => {
            if req.rail_witness.len() != 64 { return Err(UtxoError::InvalidRailWitness); }
            let (mut a, mut b) = ([0u8; 32], [0u8; 32]);
            a.copy_from_slice(&req.rail_witness[0..32]); b.copy_from_slice(&req.rail_witness[32..64]);
            if a == [0u8; 32] || b == [0u8; 32] { return Err(UtxoError::InvalidRailWitness); }
            Ok(())
        }
    }
}

fn prepare_for_mode(expected: SettlementRailMode, req: &SettlementRequest<'_>) -> Result<SettlementReceipt, UtxoError> {
    let got = req.instruction.validate_header(req.epoch)?;
    if got != expected { return Err(UtxoError::RailModeMismatch { expected, got }); }
    validate_optional_voucher(req)?;
    validate_rail_witness(expected, req)?;
    let (net_primary, net_core, net_coop) = req.instruction.split_net_70_20_10()?;
    let instruction_digest = req.instruction.commitment_digest();
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-utxo/settlement-ref/v1\0");
    h.update(&[expected.as_u8()]);
    h.update(&instruction_digest);
    h.update(&req.epoch.to_le_bytes());
    h.update(req.rail_witness);
    Ok(SettlementReceipt {
        rail_mode: expected, instruction_digest, settlement_ref_digest: *h.finalize().as_bytes(),
        net_primary, net_core, net_coop, tax_escrow: req.instruction.tax_escrow_units, settled_epoch: req.epoch,
    })
}

/// Verifies a `SettlementReceipt` against `expected_mode` and `instruction` conservation laws.
pub fn verify_settlement_receipt_for_mode(
    expected_mode: SettlementRailMode, receipt: &SettlementReceipt, instruction: &PayIdInstructionCommitment,
) -> Result<(), UtxoError> {
    let got = instruction.validate_header(receipt.settled_epoch)?;
    if receipt.rail_mode != expected_mode || got != expected_mode {
        return Err(UtxoError::RailModeMismatch { expected: expected_mode, got: receipt.rail_mode });
    }
    if !ct_eq_32(&receipt.instruction_digest, &instruction.commitment_digest()) { return Err(UtxoError::DigestMismatch); }
    let (p, c, o) = instruction.split_net_70_20_10()?;
    if receipt.net_primary != p || receipt.net_core != c || receipt.net_coop != o || receipt.tax_escrow != instruction.tax_escrow_units {
        return Err(UtxoError::SplitMismatch);
    }
    let total = receipt.net_primary.checked_add(receipt.net_core)
        .and_then(|s| s.checked_add(receipt.net_coop))
        .and_then(|s| s.checked_add(receipt.tax_escrow))
        .ok_or(UtxoError::ArithmeticOverflow)?;
    if total != instruction.amount_units { return Err(UtxoError::ConservationMismatch); }
    Ok(())
}

macro_rules! impl_rail {
    ($name:ident, $mode:expr, $non_custodial:expr) => {
        #[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
        pub struct $name;
        impl SettlementRail for $name {
            fn mode(&self) -> SettlementRailMode { $mode }
            fn is_non_custodial(&self) -> bool { $non_custodial }
            fn validate_request(&self, req: &SettlementRequest<'_>) -> Result<(), UtxoError> {
                let got = req.instruction.validate_header(req.epoch)?;
                if got != $mode { return Err(UtxoError::RailModeMismatch { expected: $mode, got }); }
                validate_optional_voucher(req)?; validate_rail_witness($mode, req)
            }
            fn prepare_settlement(&self, req: &SettlementRequest<'_>) -> Result<SettlementReceipt, UtxoError> { prepare_for_mode($mode, req) }
            fn verify_receipt(&self, receipt: &SettlementReceipt, instruction: &PayIdInstructionCommitment) -> Result<(), UtxoError> {
                verify_settlement_receipt_for_mode($mode, receipt, instruction)
            }
        }
    };
}

impl_rail!(NativeCovenantEscrowRail, SettlementRailMode::NativeCovenantEscrow, true);
impl_rail!(ThresholdQuorumClearingRail, SettlementRailMode::ThresholdQuorumClearing, true);
impl_rail!(CooperativeFiatReserveRail, SettlementRailMode::CooperativeFiatReserve, false);
impl_rail!(AtomicDvpDepositTokenOrCbdcRail, SettlementRailMode::AtomicDvpDepositTokenOrCbdc, true);
impl_rail!(NonCustodialBrokeredDvpRail, SettlementRailMode::NonCustodialBrokeredDvp, true);

/// Dispatches `req` exhaustively across all 5 `SettlementRailMode` implementations.
pub fn dispatch_settlement_rail(req: &SettlementRequest<'_>) -> Result<SettlementReceipt, UtxoError> {
    match req.instruction.validate_header(req.epoch)? {
        SettlementRailMode::NativeCovenantEscrow => NativeCovenantEscrowRail.prepare_settlement(req),
        SettlementRailMode::ThresholdQuorumClearing => ThresholdQuorumClearingRail.prepare_settlement(req),
        SettlementRailMode::CooperativeFiatReserve => CooperativeFiatReserveRail.prepare_settlement(req),
        SettlementRailMode::AtomicDvpDepositTokenOrCbdc => AtomicDvpDepositTokenOrCbdcRail.prepare_settlement(req),
        SettlementRailMode::NonCustodialBrokeredDvp => NonCustodialBrokeredDvpRail.prepare_settlement(req),
    }
}

const _: () = {
    assert!(size_of::<PayIdInstructionCommitment>() == 216);
    assert!(align_of::<PayIdInstructionCommitment>() == 8);
    assert!(offset_of!(PayIdInstructionCommitment, settlement_plan_digest) == 0);
    assert!(offset_of!(PayIdInstructionCommitment, payid_hash) == 32);
    assert!(offset_of!(PayIdInstructionCommitment, bsb_account_commitment) == 64);
    assert!(offset_of!(PayIdInstructionCommitment, reference_code) == 96);
    assert!(offset_of!(PayIdInstructionCommitment, amount_units) == 128);
    assert!(offset_of!(PayIdInstructionCommitment, tax_escrow_units) == 144);
    assert!(offset_of!(PayIdInstructionCommitment, currency_code) == 160);
    assert!(offset_of!(PayIdInstructionCommitment, rail_mode) == 168);
    assert!(offset_of!(PayIdInstructionCommitment, flags) == 169);
    assert!(offset_of!(PayIdInstructionCommitment, reserved_pad) == 170);
    assert!(offset_of!(PayIdInstructionCommitment, expires_epoch) == 176);
    assert!(offset_of!(PayIdInstructionCommitment, issuer_commitment) == 184);
};

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::{CanonicalCborWriter, VaultBranch, VaultMasterSeed, ML_DSA_65_SIG_LEN};

    fn sample_instruction(mode: SettlementRailMode) -> PayIdInstructionCommitment {
        PayIdInstructionCommitment {
            settlement_plan_digest: [0x11; 32], payid_hash: [0x22; 32], bsb_account_commitment: [0x33; 32],
            reference_code: [0x44; 32], amount_units: LeU128::from_u64(1_100), tax_escrow_units: LeU128::from_u64(100),
            currency_code: *b"AUD\0\0\0\0\0", rail_mode: mode.as_u8(), flags: PAYID_FLAG_TAX_ESCROW_INCLUDED,
            reserved_pad: [0u8; 6], expires_epoch: 500, issuer_commitment: [0x55; 32],
        }
    }

    #[test]
    fn all_five_settlement_rails_and_voucher_checks() {
        let (epoch, epoch_root, nquin_digest) = (100u64, [0xAA; 32], [0xBB; 32]);
        let i0 = sample_instruction(SettlementRailMode::NativeCovenantEscrow);
        let anchor = build_ql42_anchor(&Ql42Anchor { epoch_root, nquin_digest, epoch, flags: 1 });
        let r0 = dispatch_settlement_rail(&SettlementRequest { instruction: &i0, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &anchor }).unwrap();
        NativeCovenantEscrowRail.verify_receipt(&r0, &i0).unwrap();
        assert_eq!((r0.net_primary.to_u128(), r0.net_core.to_u128(), r0.net_coop.to_u128()), (700, 200, 100));

        let i1 = sample_instruction(SettlementRailMode::ThresholdQuorumClearing);
        let sk = VaultMasterSeed::from_bytes([0x66; 32]).derive_schnorr_key(VaultBranch::MutualCredit, 1, b"q");
        let sig1 = sk.sign_raw(&i1.commitment_digest(), &[0x77; 32]).unwrap();
        let mut w1 = [0u8; 96];
        w1[0..32].copy_from_slice(sk.verifying_key().to_bytes().as_slice()); w1[32..96].copy_from_slice(sig1.to_bytes().as_slice());
        let r1 = dispatch_settlement_rail(&SettlementRequest { instruction: &i1, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &w1 }).unwrap();
        ThresholdQuorumClearingRail.verify_receipt(&r1, &i1).unwrap();

        let i2 = sample_instruction(SettlementRailMode::CooperativeFiatReserve);
        let mut cbor_buf = [0u8; 64];
        let mut cw = CanonicalCborWriter::new(&mut cbor_buf);
        cw.write_cbor_ld_tag().unwrap(); cw.write_map_len(1).unwrap();
        let mut prev = None; cw.write_sorted_tstr_key(&mut prev, "ref").unwrap(); cw.write_uint(42).unwrap();
        let r2 = dispatch_settlement_rail(&SettlementRequest { instruction: &i2, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: cw.finish() }).unwrap();
        CooperativeFiatReserveRail.verify_receipt(&r2, &i2).unwrap();

        let w_dvp = [0xCC; 64];
        for (mode, rail) in [
            (SettlementRailMode::AtomicDvpDepositTokenOrCbdc, &AtomicDvpDepositTokenOrCbdcRail as &dyn SettlementRail),
            (SettlementRailMode::NonCustodialBrokeredDvp, &NonCustodialBrokeredDvpRail as &dyn SettlementRail),
        ] {
            let ins = sample_instruction(mode);
            let rec = dispatch_settlement_rail(&SettlementRequest { instruction: &ins, epoch, epoch_root, nquin_digest, voucher: None, rail_witness: &w_dvp }).unwrap();
            rail.verify_receipt(&rec, &ins).unwrap(); assert!(rail.is_non_custodial());
        }

        let underfunded = HybridChannelVoucher {
            channel_id: [1; 32], envelope_or_policy_hash: [2; 32], cumulative_units: LeU128::from_u64(500),
            sequence_nonce: 1, rln_slot_and_nullifier_y: HybridChannelVoucher::pack_rln_slot_and_y(1, 5),
            epoch_anchor: epoch_root, schnorr_sig_64: [0; 64], ml_dsa_65_sig: [0; ML_DSA_65_SIG_LEN], _trailing_padding: [0; 3],
        };
        assert_eq!(dispatch_settlement_rail(&SettlementRequest { instruction: &i0, epoch, epoch_root, nquin_digest, voucher: Some(&underfunded), rail_witness: &anchor }), Err(UtxoError::VoucherUnderfunded));
        let mut bad_pad = i0; bad_pad.reserved_pad[5] = 1;
        assert_eq!(bad_pad.validate_header(epoch), Err(UtxoError::NonZeroPadding));
        assert_eq!(i0.validate_header(501), Err(UtxoError::InstructionExpired { now_epoch: 501, expires_epoch: 500 }));
        let mut bad_mode = i0; bad_mode.rail_mode = 9;
        assert_eq!(bad_mode.validate_header(epoch), Err(UtxoError::InvalidRailMode { got: 9 }));
        assert_eq!(ThresholdQuorumClearingRail.verify_receipt(&r0, &i0), Err(UtxoError::RailModeMismatch {
            expected: SettlementRailMode::ThresholdQuorumClearing, got: SettlementRailMode::NativeCovenantEscrow,
        }));
    }
}
