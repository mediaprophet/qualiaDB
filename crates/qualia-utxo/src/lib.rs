// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` UTXO settlement rail abstraction, 216-byte `PayIdInstructionCommitment` ABI,
//! BCH CashVM/CashTokens covenants and evaluator, 83-byte versioned `"QL42"` anchors,
//! BIP-327 `MuSig2`/BIP-340, adaptor swaps, and optional `alloc`-gated `FROST` DKG/signing.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod cashvm;
mod cashvm_ops;
pub mod cashvm_eval;
#[cfg(feature = "alloc")]
pub mod frost_dkg;
pub mod frost_musig;

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{
    compute_70_20_10_split_u128, ct_eq_32, decode_mldsa65_vk, verify_hybrid_voucher,
    CanonicalCborReader, CanonicalCborWriter, HybridChannelVoucher, LeU128,
    ScopedVelocityEnvelope, SettlementRailMode, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

pub use cashvm::{
    build_native_covenant_witness, build_native_covenant_witness_for_instruction, build_ql42_anchor, compile_checkdatasig_clause,
    compile_recoupment_covenant_script, compile_recoupment_covenant_script_with_cap, NATIVE_COVENANT_WITNESS_LEN,
    compressed_pk_from_scalar, decode_cashtokens_prefix, decode_ql42_anchor,
    encode_cashtokens_prefix, encode_cashtokens_prefix_v2, encode_ql42_anchor,
    native_covenant_signing_msg, parse_ql42_anchor, plan_tax_subtracted_70_20_10_split,
    push_minimal_data, push_script_int_u128, read_minimal_data, validate_compressed_pk,
    verify_covenant_outputs, CashTokensPrefix, CashVmError, CovenantOutput, CovenantSplitPlan,
    NftRecoupmentCommitment, Ql42Anchor, Ql42AnchorKind, Ql42AnchorPayload, TokenCapability,
    LOKAD_ID_QUALIA, NATIVE_COVENANT_MSG_LEN, NFT_COMMITMENT_LEN, OP_0, OP_1, OP_16, OP_1NEGATE,
    OP_2, OP_3, OP_4, OP_ACTIVEBYTECODE, OP_ADD, OP_BIN2NUM, OP_CAT, OP_CHECKDATASIG,
    OP_CHECKDATASIGVERIFY, OP_DROP, OP_DUP, OP_ELSE, OP_ENDIF, OP_EQUAL, OP_EQUALVERIFY,
    OP_HASH256, OP_IF, OP_INPUTBYTECODE, OP_INPUTINDEX, OP_INPUTSEQUENCENUMBER, OP_LESSTHAN,
    OP_LESSTHANOREQUAL, OP_NIP, OP_NUM2BIN, OP_NUMEQUAL, OP_NUMEQUALVERIFY, OP_OUTPOINTINDEX,
    OP_OUTPOINTTXHASH, OP_OUTPUTBYTECODE, OP_OUTPUTTOKENAMOUNT, OP_OUTPUTTOKENCATEGORY,
    OP_OUTPUTTOKENCOMMITMENT, OP_OUTPUTVALUE, OP_PUSHDATA1, OP_PUSHDATA2, OP_PUSHDATA4, OP_RETURN,
    OP_ROT, OP_SHA256, OP_SPLIT, OP_SUB, OP_SWAP, OP_TUCK, OP_TXINPUTCOUNT, OP_TXLOCKTIME,
    OP_TXOUTPUTCOUNT, OP_TXVERSION, OP_UTXOBYTECODE, OP_UTXOTOKENAMOUNT, OP_UTXOTOKENCATEGORY,
    OP_UTXOTOKENCOMMITMENT, OP_UTXOVALUE, OP_VERIFY, PREFIX_TOKEN, QL42_ANCHOR_LEN,
    QL42_PAYLOAD_LEN, QL42_TAG_EPOCH_ROOT_V1, QL42_TAG_TAX_ESCROW_V1, QL42_VERSION_V1,
    TOKEN_BITFIELD_HAS_AMOUNT, TOKEN_BITFIELD_HAS_COMMITMENT_LEN, TOKEN_BITFIELD_HAS_NFT,
    TOKEN_BITFIELD_RESERVED, TOKEN_CAPABILITY_MASK, TOKEN_CAPABILITY_MINTING,
    TOKEN_CAPABILITY_MUTABLE, TOKEN_CAPABILITY_NONE, TOKEN_MAX_COMMITMENT_LEN,
    TOKEN_MAX_FUNGIBLE_AMOUNT,
};
pub use cashvm_eval::{
    cast_to_bool, decode_script_num, encode_script_num, eval_cashvm, sign_bch_schnorr,
    verify_bch_schnorr, EvalError, EvalInput, EvalOutput, EvalTxContext,
};
#[cfg(feature = "alloc")]
pub use frost_dkg::{
    dkg_part1, dkg_part2, dkg_part3, frost_round1_commit, frost_round2_sign,
    frost_sign_and_verify_2_of_3, FrostDkgRound1State, FrostDkgRound2State, FrostParticipantKeys,
    FrostQuorumSignature, FrostSigningCoordinator,
};
pub use frost_musig::{
    adaptor_complete, adaptor_extract_secret, adaptor_presign, adaptor_verify_presig,
    musig2_agg_nonces, musig2_combine_partials, musig2_key_agg, musig2_key_agg_coeff,
    musig2_key_agg_sorted, musig2_nonce_gen, musig2_partial_sign, musig2_verify_partial,
    nquin_audit_digest, tagged_sha256, verify_bip340_schnorr, AdaptorPreSignature,
    FrostMuSigError, MuSig2CombineInput, MuSig2KeyAgg, MuSig2NoncePair, MAX_MUSIG_KEYS,
};

pub const PAYID_FLAG_TAX_ESCROW_INCLUDED: u8 = 1 << 0;
pub const PAYID_FLAG_ATOMIC_DVP: u8 = 1 << 1;
pub const PAYID_FLAG_NON_CUSTODIAL_BROKER: u8 = 1 << 2;
pub const PAYID_FLAG_REQUIRES_CO_ATTESTATION: u8 = 1 << 3;
pub const PAYID_FLAG_KNOWN_MASK: u8 = 0x0F;

/// W3C CBOR-LD uncompressed tag (`0xD9 0x05 0x00`).
pub const CBOR_LD_TAG_UNCOMPRESSED: u64 = 0x0500;
/// W3C CBOR-LD compressed tag (`0xD9 0x05 0x01`).
pub const CBOR_LD_TAG_COMPRESSED: u64 = 0x0501;
/// FIPS 204 context for Mode 2 `CooperativeFiatReserve` attestations.
pub const CTX_FIAT_RESERVE_ATTEST: &[u8] = b"qualia-utxo/fiat-reserve-attest/v1";
/// FIPS 204 context for Mode 3/4 DvP settlement proofs.
pub const CTX_DVP_PROOF: &[u8] = b"qualia-utxo/dvp-proof/v1";
/// RFC 8949 §4.2.1 bytewise-sorted canonical schema keys for Mode 2 fiat reserve CBOR-LD witnesses.
pub const FIAT_RESERVE_SCHEMA_KEYS: [&str; 5] = ["ep", "amt", "ccy", "sig", "plan"];

/// Errors returned by `PayIdInstructionCommitment` validation and `SettlementRail` execution.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum UtxoError {
    InvalidRailMode { got: u8 },
    RailModeMismatch { expected: SettlementRailMode, got: SettlementRailMode },
    NonZeroPadding, UnknownFlags { flags: u8 }, ZeroAmount, EmptyCurrencyCode,
    InvalidCurrencyCode, TaxExceedsGross,
    InstructionExpired { now_epoch: u64, expires_epoch: u64 },
    ArithmeticOverflow, InvalidVoucher, VoucherUnderfunded, MissingPinnedKey,
    UntrustedSignerKey, EnvelopeViolation, InvalidRailWitness, AnchorFieldMismatch,
    DigestMismatch, SplitMismatch, ConservationMismatch,
    CashVm(CashVmError), Crypto(FrostMuSigError),
}
impl From<CashVmError> for UtxoError { fn from(err: CashVmError) -> Self { Self::CashVm(err) } }
impl From<FrostMuSigError> for UtxoError { fn from(err: FrostMuSigError) -> Self { Self::Crypto(err) } }

/// Zero-copy 216-byte payment instruction commitment binding fiat PayID/BSB rails to `.q42` plans.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PayIdInstructionCommitment {
    pub settlement_plan_digest: [u8; 32], pub payid_hash: [u8; 32],
    pub bsb_account_commitment: [u8; 32], pub reference_code: [u8; 32],
    pub amount_units: LeU128, pub tax_escrow_units: LeU128,
    pub currency_code: [u8; 8], pub rail_mode: u8, pub flags: u8, pub reserved_pad: [u8; 6],
    pub expires_epoch: u64, pub issuer_commitment: [u8; 32],
}

impl PayIdInstructionCommitment {
    /// Validates padding, flags, rail discriminant, ISO-4217 uppercase 3-ASCII + zero tail, expiry, and `tax <= amount`.
    pub fn validate_header(&self, now_epoch: u64) -> Result<SettlementRailMode, UtxoError> {
        if self.reserved_pad != [0u8; 6] { return Err(UtxoError::NonZeroPadding); }
        if (self.flags & !PAYID_FLAG_KNOWN_MASK) != 0 { return Err(UtxoError::UnknownFlags { flags: self.flags }); }
        let mode = SettlementRailMode::from_u8(self.rail_mode).ok_or(UtxoError::InvalidRailMode { got: self.rail_mode })?;
        if self.amount_units == LeU128::ZERO { return Err(UtxoError::ZeroAmount); }
        if self.currency_code == [0u8; 8] { return Err(UtxoError::EmptyCurrencyCode); }
        let cc = &self.currency_code;
        if !(cc[0].is_ascii_uppercase() && cc[1].is_ascii_uppercase() && cc[2].is_ascii_uppercase() && cc[3..8] == [0u8; 5]) {
            return Err(UtxoError::InvalidCurrencyCode);
        }
        if self.tax_escrow_units.gt(self.amount_units) { return Err(UtxoError::TaxExceedsGross); }
        if now_epoch > self.expires_epoch {
            return Err(UtxoError::InstructionExpired { now_epoch, expires_epoch: self.expires_epoch });
        }
        Ok(mode)
    }
    #[inline] pub fn net_amount(&self) -> Result<LeU128, UtxoError> {
        self.amount_units.checked_sub(self.tax_escrow_units).ok_or(UtxoError::TaxExceedsGross)
    }
    #[inline] pub fn split_net_70_20_10(&self) -> Result<(LeU128, LeU128, LeU128), UtxoError> {
        compute_70_20_10_split_u128(self.net_amount()?).ok_or(UtxoError::ArithmeticOverflow)
    }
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

/// Pinned verifier key choice for Mode 3/4 DvP proofs.
#[derive(Copy, Clone, Debug)]
pub enum PinnedVerifierKey<'a> {
    MlDsa65(&'a [u8; ML_DSA_65_PK_LEN]),
    Bip340Schnorr(&'a [u8; 32]),
}

/// Pinned cryptographic verification context required for all `SettlementRail` checks.
#[derive(Copy, Clone, Debug, Default)]
pub struct SettlementVerifyContext<'a> {
    pub quorum_schnorr_pk: Option<&'a [u8; 32]>,
    pub quorum_schnorr_pk_digest: [u8; 32],
    pub mldsa_issuer_pk: Option<&'a [u8; ML_DSA_65_PK_LEN]>,
    pub mldsa_pk_digest: [u8; 32],
    pub fiat_issuer_pk: Option<&'a [u8; ML_DSA_65_PK_LEN]>,
    pub fiat_issuer_pk_digest: [u8; 32],
    pub covenant_authority_pk_33: Option<&'a [u8; 33]>,
    pub covenant_authority_pk_digest: [u8; 32],
    pub dvp_verifier_pk: Option<PinnedVerifierKey<'a>>, pub dvp_verifier_pk_digest: [u8; 32],
    pub envelope: Option<&'a ScopedVelocityEnvelope>,
    pub required_domain_bit: u64,
    pub expected_policy_hash: Option<&'a [u8; 32]>,
    pub rln_slot_commit: Option<[u8; 32]>,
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
    pub verify_ctx: &'a SettlementVerifyContext<'a>,
}

/// Conservation-checked receipt emitted by `SettlementRail::prepare_settlement`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SettlementReceipt {
    pub rail_mode: SettlementRailMode,
    pub instruction_digest: [u8; 32],
    pub settlement_ref_digest: [u8; 32],
    pub net_primary: LeU128, pub net_core: LeU128, pub net_coop: LeU128,
    pub tax_escrow: LeU128, pub settled_epoch: u64,
}

/// Chain-agnostic settlement rail abstraction covering all 5 `SettlementRailMode` variants.
pub trait SettlementRail {
    fn mode(&self) -> SettlementRailMode;
    fn is_non_custodial(&self) -> bool;
    fn validate_request(&self, req: &SettlementRequest<'_>) -> Result<(), UtxoError>;
    fn prepare_settlement(&self, req: &SettlementRequest<'_>) -> Result<SettlementReceipt, UtxoError>;
    fn verify_receipt(
        &self, receipt: &SettlementReceipt, instruction: &PayIdInstructionCommitment,
        expected_settlement_ref_digest: &[u8; 32],
    ) -> Result<(), UtxoError>;
}

/// Domain-separated digest signed by `fiat_issuer_pk` (`ML-DSA-65`) for Mode 2 CBOR-LD attestations.
pub fn fiat_reserve_signing_digest(
    instruction_digest: &[u8; 32], epoch: u64, plan_digest: &[u8; 32],
    amount_units: LeU128, currency_code: &[u8; 8],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-utxo/fiat-reserve/v1\0");
    h.update(instruction_digest); h.update(&epoch.to_le_bytes());
    h.update(plan_digest); h.update(&amount_units.0); h.update(currency_code);
    *h.finalize().as_bytes()
}

/// Encodes a canonical 5-key W3C CBOR-LD (`0x0500` or `0x0501`) Mode 2 fiat reserve attestation.
pub fn encode_fiat_reserve_witness(
    tag: u64, instruction: &PayIdInstructionCommitment, epoch: u64,
    fiat_issuer_sk: &ExpandedSigningKey<MlDsa65>, out: &mut [u8],
) -> Result<usize, UtxoError> {
    if tag != CBOR_LD_TAG_UNCOMPRESSED && tag != CBOR_LD_TAG_COMPRESSED {
        return Err(UtxoError::InvalidRailWitness);
    }
    let digest = fiat_reserve_signing_digest(
        &instruction.commitment_digest(), epoch, &instruction.settlement_plan_digest,
        instruction.amount_units, &instruction.currency_code,
    );
    let sig = fiat_issuer_sk.sign_deterministic(&digest, CTX_FIAT_RESERVE_ATTEST)
        .map_err(|_| UtxoError::InvalidRailWitness)?;
    let sig_enc = sig.encode();
    let mut cw = CanonicalCborWriter::new(out);
    cw.write_tag(tag).map_err(|_| UtxoError::InvalidRailWitness)?;
    cw.write_map_len(FIAT_RESERVE_SCHEMA_KEYS.len()).map_err(|_| UtxoError::InvalidRailWitness)?;
    let mut prev = None;
    cw.write_sorted_tstr_key(&mut prev, "ep").map_err(|_| UtxoError::InvalidRailWitness)?;
    cw.write_uint(epoch).map_err(|_| UtxoError::InvalidRailWitness)?;
    cw.write_sorted_tstr_key(&mut prev, "amt").map_err(|_| UtxoError::InvalidRailWitness)?;
    cw.write_bstr(&instruction.amount_units.0).map_err(|_| UtxoError::InvalidRailWitness)?;
    cw.write_sorted_tstr_key(&mut prev, "ccy").map_err(|_| UtxoError::InvalidRailWitness)?;
    cw.write_bstr(&instruction.currency_code).map_err(|_| UtxoError::InvalidRailWitness)?;
    cw.write_sorted_tstr_key(&mut prev, "sig").map_err(|_| UtxoError::InvalidRailWitness)?;
    cw.write_bstr(sig_enc.as_slice()).map_err(|_| UtxoError::InvalidRailWitness)?;
    cw.write_sorted_tstr_key(&mut prev, "plan").map_err(|_| UtxoError::InvalidRailWitness)?;
    cw.write_bstr(&instruction.settlement_plan_digest).map_err(|_| UtxoError::InvalidRailWitness)?;
    Ok(cw.try_finish().map_err(|_| UtxoError::InvalidRailWitness)?.len())
}

/// Domain-separated digest signed by `dvp_verifier_pk` for Mode 3/4 atomic DvP proofs.
pub fn dvp_proof_signing_digest(
    mode: SettlementRailMode, settlement_ref_digest: &[u8; 32], amount_units: LeU128,
    currency_code: &[u8; 8], instruction_digest: &[u8; 32], epoch: u64,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-utxo/dvp-proof/v1\0");
    h.update(&[mode.as_u8()]); h.update(settlement_ref_digest);
    h.update(&amount_units.0); h.update(currency_code);
    h.update(instruction_digest); h.update(&epoch.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Computes the deterministic `settlement_ref_digest` recorded on a `SettlementReceipt`.
pub fn compute_settlement_ref_digest(
    mode: SettlementRailMode, instruction_digest: &[u8; 32], epoch: u64, rail_witness: &[u8],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-utxo/settlement-ref/v1\0");
    h.update(&[mode.as_u8()]); h.update(instruction_digest);
    h.update(&epoch.to_le_bytes()); h.update(rail_witness);
    *h.finalize().as_bytes()
}

/// Cryptographically verifies a `HybridChannelVoucher` using pinned key bytes and minimum cumulative units.
pub fn verify_hybrid_voucher_with_keys(
    voucher: &HybridChannelVoucher, schnorr_x_only_pk: &[u8; 32],
    mldsa65_pk: &[u8; ML_DSA_65_PK_LEN], min_cumulative_units: LeU128,
) -> Result<(), UtxoError> {
    let schnorr_vk = k256::schnorr::VerifyingKey::from_bytes(schnorr_x_only_pk.as_slice())
        .map_err(|_| UtxoError::InvalidVoucher)?;
    let mldsa_vk = decode_mldsa65_vk(mldsa65_pk).map_err(|_| UtxoError::InvalidVoucher)?;
    verify_hybrid_voucher(voucher, &schnorr_vk, &mldsa_vk).map_err(|_| UtxoError::InvalidVoucher)?;
    if !voucher.cumulative_units.ge(min_cumulative_units) { return Err(UtxoError::VoucherUnderfunded); }
    Ok(())
}

fn verify_mldsa_sig(pk_bytes: &[u8; ML_DSA_65_PK_LEN], digest: &[u8; 32], ctx: &[u8], sig_bytes: &[u8]) -> Result<(), UtxoError> {
    if sig_bytes.len() != ML_DSA_65_SIG_LEN { return Err(UtxoError::InvalidRailWitness); }
    let vk = decode_mldsa65_vk(pk_bytes).map_err(|_| UtxoError::InvalidRailWitness)?;
    let enc = EncodedSignature::<MlDsa65>::try_from(sig_bytes).map_err(|_| UtxoError::InvalidRailWitness)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(UtxoError::InvalidRailWitness)?;
    if !vk.verify_with_context(digest, ctx, &sig) { return Err(UtxoError::InvalidRailWitness); }
    Ok(())
}

fn check_pin(pk: &[u8], pin: &[u8; 32]) -> Result<(), UtxoError> {
    if *pin == [0u8; 32] { return Err(UtxoError::MissingPinnedKey); }
    if !ct_eq_32(blake3::hash(pk).as_bytes(), pin) { return Err(UtxoError::UntrustedSignerKey); }
    Ok(())
}

fn validate_optional_envelope_and_voucher(req: &SettlementRequest<'_>) -> Result<(), UtxoError> {
    let ctx = req.verify_ctx;
    if let Some(env) = ctx.envelope {
        if ctx.required_domain_bit == 0 || !env.is_active_at(req.epoch)
            || !env.is_domain_allowed(ctx.required_domain_bit)
            || !env.max_units_per_24h.ge(req.instruction.amount_units)
        { return Err(UtxoError::EnvelopeViolation); }
    }
    if let Some(v) = req.voucher {
        let s_pk = ctx.quorum_schnorr_pk.ok_or(UtxoError::MissingPinnedKey)?;
        let m_pk = ctx.mldsa_issuer_pk.ok_or(UtxoError::MissingPinnedKey)?;
        check_pin(s_pk, &ctx.quorum_schnorr_pk_digest)?;
        check_pin(m_pk, &ctx.mldsa_pk_digest)?;
        let pol_ok = match (ctx.envelope, ctx.expected_policy_hash) {
            (_, Some(exp)) => *exp != [0u8; 32] && ct_eq_32(&v.envelope_or_policy_hash, exp),
            (Some(env), None) => ct_eq_32(&v.envelope_or_policy_hash, &env.envelope_id),
            (None, None) => true,
        };
        if !pol_ok { return Err(UtxoError::EnvelopeViolation); }
        if let Some(rln_commit) = ctx.rln_slot_commit {
            if !ct_eq_32(&v.epoch_anchor, &rln_commit) { return Err(UtxoError::InvalidVoucher); }
        }
        verify_hybrid_voucher_with_keys(v, s_pk, m_pk, req.instruction.amount_units)?;
    }
    Ok(())
}

fn validate_rail_witness(mode: SettlementRailMode, req: &SettlementRequest<'_>) -> Result<(), UtxoError> {
    let (instr_digest, ctx) = (req.instruction.commitment_digest(), req.verify_ctx);
    match mode {
        SettlementRailMode::NativeCovenantEscrow => {
            let pk_33 = ctx.covenant_authority_pk_33.ok_or(UtxoError::MissingPinnedKey)?;
            check_pin(pk_33, &ctx.covenant_authority_pk_digest)?;
            cashvm::verify_native_covenant_witness(req.rail_witness, &req.epoch_root, &req.nquin_digest, req.instruction, &instr_digest, req.epoch, pk_33)
        }
        SettlementRailMode::ThresholdQuorumClearing => {
            let pinned_pk = ctx.quorum_schnorr_pk.ok_or(UtxoError::MissingPinnedKey)?;
            check_pin(pinned_pk, &ctx.quorum_schnorr_pk_digest)?;
            let sig: [u8; 64] = req.rail_witness.try_into().map_err(|_| UtxoError::InvalidRailWitness)?;
            verify_bip340_schnorr(pinned_pk, &instr_digest, &sig)?;
            Ok(())
        }
        SettlementRailMode::CooperativeFiatReserve => {
            let fiat_pk = ctx.fiat_issuer_pk.ok_or(UtxoError::MissingPinnedKey)?;
            check_pin(fiat_pk, &ctx.fiat_issuer_pk_digest)?;
            let mut r = CanonicalCborReader::new(req.rail_witness);
            let tag = r.read_tag().map_err(|_| UtxoError::InvalidRailWitness)?;
            if tag != CBOR_LD_TAG_UNCOMPRESSED && tag != CBOR_LD_TAG_COMPRESSED {
                return Err(UtxoError::InvalidRailWitness);
            }
            if r.read_map_len().map_err(|_| UtxoError::InvalidRailWitness)? != FIAT_RESERVE_SCHEMA_KEYS.len() {
                return Err(UtxoError::InvalidRailWitness);
            }
            let (mut prev, mut ep, mut amt, mut ccy, mut sig, mut plan) = (None, 0u64, LeU128::ZERO, [0u8; 8], &[][..], [0u8; 32]);
            for &expected in &FIAT_RESERVE_SCHEMA_KEYS {
                let key = r.read_sorted_tstr_key(&mut prev).map_err(|_| UtxoError::InvalidRailWitness)?;
                if key != expected { return Err(UtxoError::InvalidRailWitness); }
                match key {
                    "ep" => ep = r.read_uint().map_err(|_| UtxoError::InvalidRailWitness)?,
                    "amt" => amt = LeU128(r.read_bstr().map_err(|_| UtxoError::InvalidRailWitness)?.try_into().map_err(|_| UtxoError::InvalidRailWitness)?),
                    "ccy" => ccy = r.read_bstr().map_err(|_| UtxoError::InvalidRailWitness)?.try_into().map_err(|_| UtxoError::InvalidRailWitness)?,
                    "sig" => sig = r.read_bstr().map_err(|_| UtxoError::InvalidRailWitness)?,
                    "plan" => plan = r.read_bstr().map_err(|_| UtxoError::InvalidRailWitness)?.try_into().map_err(|_| UtxoError::InvalidRailWitness)?,
                    _ => return Err(UtxoError::InvalidRailWitness),
                }
            }
            r.finish().map_err(|_| UtxoError::InvalidRailWitness)?;
            if ep != req.epoch || amt != req.instruction.amount_units || ccy != req.instruction.currency_code
                || !ct_eq_32(&plan, &req.instruction.settlement_plan_digest)
            {
                return Err(UtxoError::InvalidRailWitness);
            }
            let digest = fiat_reserve_signing_digest(&instr_digest, ep, &plan, amt, &ccy);
            verify_mldsa_sig(fiat_pk, &digest, CTX_FIAT_RESERVE_ATTEST, sig)
        }
        SettlementRailMode::AtomicDvpDepositTokenOrCbdc | SettlementRailMode::NonCustodialBrokeredDvp => {
            let verifier = req.verify_ctx.dvp_verifier_pk.ok_or(UtxoError::MissingPinnedKey)?;
            if req.rail_witness.len() < 32 { return Err(UtxoError::InvalidRailWitness); }
            let mut ref_digest = [0u8; 32];
            ref_digest.copy_from_slice(&req.rail_witness[0..32]);
            if ref_digest == [0u8; 32] { return Err(UtxoError::InvalidRailWitness); }
            let sig_slice = &req.rail_witness[32..];
            let digest = dvp_proof_signing_digest(mode, &ref_digest, req.instruction.amount_units, &req.instruction.currency_code, &instr_digest, req.epoch);
            match verifier {
                PinnedVerifierKey::MlDsa65(pk) => { check_pin(pk, &req.verify_ctx.dvp_verifier_pk_digest)?; verify_mldsa_sig(pk, &digest, CTX_DVP_PROOF, sig_slice) }
                PinnedVerifierKey::Bip340Schnorr(pk) => {
                    check_pin(pk, &req.verify_ctx.dvp_verifier_pk_digest)?;
                    let sig: [u8; 64] = sig_slice.try_into().map_err(|_| UtxoError::InvalidRailWitness)?;
                    verify_bip340_schnorr(pk, &digest, &sig).map_err(|_| UtxoError::InvalidRailWitness)
                }
            }
        }
    }
}

fn prepare_for_mode(expected: SettlementRailMode, req: &SettlementRequest<'_>) -> Result<SettlementReceipt, UtxoError> {
    let got = req.instruction.validate_header(req.epoch)?;
    if got != expected { return Err(UtxoError::RailModeMismatch { expected, got }); }
    validate_optional_envelope_and_voucher(req)?;
    validate_rail_witness(expected, req)?;
    let (net_primary, net_core, net_coop) = req.instruction.split_net_70_20_10()?;
    let instruction_digest = req.instruction.commitment_digest();
    let settlement_ref_digest = compute_settlement_ref_digest(expected, &instruction_digest, req.epoch, req.rail_witness);
    Ok(SettlementReceipt {
        rail_mode: expected, instruction_digest, settlement_ref_digest,
        net_primary, net_core, net_coop, tax_escrow: req.instruction.tax_escrow_units, settled_epoch: req.epoch,
    })
}

/// Verifies a `SettlementReceipt` against `expected_mode`, `instruction`, and `expected_settlement_ref_digest`.
pub fn verify_settlement_receipt_for_mode(
    expected_mode: SettlementRailMode, receipt: &SettlementReceipt,
    instruction: &PayIdInstructionCommitment, expected_settlement_ref_digest: &[u8; 32],
) -> Result<(), UtxoError> {
    let got = instruction.validate_header(receipt.settled_epoch)?;
    if receipt.rail_mode != expected_mode || got != expected_mode {
        return Err(UtxoError::RailModeMismatch { expected: expected_mode, got: receipt.rail_mode });
    }
    if !ct_eq_32(&receipt.instruction_digest, &instruction.commitment_digest()) { return Err(UtxoError::DigestMismatch); }
    if *expected_settlement_ref_digest == [0u8; 32] || !ct_eq_32(&receipt.settlement_ref_digest, expected_settlement_ref_digest) {
        return Err(UtxoError::DigestMismatch);
    }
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
                validate_optional_envelope_and_voucher(req)?; validate_rail_witness($mode, req)
            }
            fn prepare_settlement(&self, req: &SettlementRequest<'_>) -> Result<SettlementReceipt, UtxoError> { prepare_for_mode($mode, req) }
            fn verify_receipt(&self, receipt: &SettlementReceipt, instruction: &PayIdInstructionCommitment, expected_ref: &[u8; 32]) -> Result<(), UtxoError> {
                verify_settlement_receipt_for_mode($mode, receipt, instruction, expected_ref)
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
    assert!(size_of::<PayIdInstructionCommitment>() == 216 && align_of::<PayIdInstructionCommitment>() == 8);
    assert!(offset_of!(PayIdInstructionCommitment, settlement_plan_digest) == 0 && offset_of!(PayIdInstructionCommitment, payid_hash) == 32);
    assert!(offset_of!(PayIdInstructionCommitment, bsb_account_commitment) == 64 && offset_of!(PayIdInstructionCommitment, reference_code) == 96);
    assert!(offset_of!(PayIdInstructionCommitment, amount_units) == 128 && offset_of!(PayIdInstructionCommitment, tax_escrow_units) == 144);
    assert!(offset_of!(PayIdInstructionCommitment, currency_code) == 160 && offset_of!(PayIdInstructionCommitment, rail_mode) == 168);
    assert!(offset_of!(PayIdInstructionCommitment, flags) == 169 && offset_of!(PayIdInstructionCommitment, reserved_pad) == 170);
    assert!(offset_of!(PayIdInstructionCommitment, expires_epoch) == 176 && offset_of!(PayIdInstructionCommitment, issuer_commitment) == 184);
};
#[cfg(test)] mod tests;
