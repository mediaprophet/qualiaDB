// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! BCH CashVM / CashTokens opcodes, minimaldata pushes, 40-byte mutable NFT commitments,
//! 70/20/10 tax-subtracted covenant compiler/verifier, and 83-byte `"QL42"` `OP_RETURN` anchors.

use qualia_vault::{compute_70_20_10_split_u128, ct_eq_32, LeU128};

// Volume V §3.2 CashVM & CashTokens constants.
pub const PREFIX_TOKEN: u8 = 0xef;
pub const OP_RETURN: u8 = 0x6a;
pub const LOKAD_ID_QUALIA: [u8; 4] = *b"QL42";
pub const OP_CHECKDATASIG: u8 = 0xba;
pub const OP_CHECKDATASIGVERIFY: u8 = 0xbb;
pub const OP_INPUTINDEX: u8 = 0xc0;
pub const OP_UTXOVALUE: u8 = 0xc2;
pub const OP_UTXOBYTECODE: u8 = 0xc3;
pub const OP_OUTPUTVALUE: u8 = 0xcc;
pub const OP_OUTPUTBYTECODE: u8 = 0xcd;
pub const OP_UTXOTOKENCATEGORY: u8 = 0xce;
pub const OP_UTXOTOKENCOMMITMENT: u8 = 0xcf;
pub const OP_UTXOTOKENAMOUNT: u8 = 0xd0;
pub const OP_OUTPUTTOKENCATEGORY: u8 = 0xd1;
pub const OP_OUTPUTTOKENCOMMITMENT: u8 = 0xd2;
pub const OP_OUTPUTTOKENAMOUNT: u8 = 0xd3;

// Supporting minimaldata, stack, and CashTokens bitfield constants.
pub const OP_0: u8 = 0x00; pub const OP_PUSHDATA1: u8 = 0x4c; pub const OP_PUSHDATA2: u8 = 0x4d;
pub const OP_PUSHDATA4: u8 = 0x4e; pub const OP_1NEGATE: u8 = 0x4f; pub const OP_1: u8 = 0x51;
pub const OP_2: u8 = 0x52; pub const OP_3: u8 = 0x53; pub const OP_4: u8 = 0x54; pub const OP_16: u8 = 0x60;
pub const OP_VERIFY: u8 = 0x69; pub const OP_DROP: u8 = 0x75; pub const OP_NIP: u8 = 0x77;
pub const OP_TUCK: u8 = 0x7d; pub const OP_CAT: u8 = 0x7e; pub const OP_SPLIT: u8 = 0x7f;
pub const OP_BIN2NUM: u8 = 0x81; pub const OP_EQUALVERIFY: u8 = 0x88; pub const OP_NUMEQUALVERIFY: u8 = 0x9d;
pub const OP_LESSTHAN: u8 = 0x9f; pub const OP_LESSTHANOREQUAL: u8 = 0xa1; pub const OP_SHA256: u8 = 0xa8;
pub const OP_TXOUTPUTCOUNT: u8 = 0xc4;
pub const TOKEN_BITFIELD_HAS_AMOUNT: u8 = 0x40; pub const TOKEN_BITFIELD_HAS_NFT: u8 = 0x20;
pub const TOKEN_BITFIELD_HAS_COMMITMENT_LEN: u8 = 0x10; pub const TOKEN_CAPABILITY_MUTABLE: u8 = 0x01;

/// Exact byte length of a mutable CashTokens NFT recoupment state commitment.
pub const NFT_COMMITMENT_LEN: usize = 40;
/// Exact byte length of the `"QL42"` payload (`4 + 32 + 32 + 8 + 4`).
pub const QL42_PAYLOAD_LEN: usize = 80;
/// Exact byte length of the canonical minimaldata `OP_RETURN` anchor (`0x6a 0x4c 0x50 || 80B`).
pub const QL42_ANCHOR_LEN: usize = 83;

/// Errors emitted by CashVM encoding, NFT commitments, covenants, and `"QL42"` anchors.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CashVmError {
    BufferTooSmall, DataTooLarge, NonMinimalPush, InvalidScriptEncoding, UnexpectedEof,
    InvalidCommitmentLength, LicenseGraphMismatch,
    NonMonotonicNonce { prev: u64, next: u64 },
    ArithmeticOverflow, TaxExceedsGross, InvalidSplitPlan, RecoupmentMismatch,
    RecoupmentCapExceeded, InsufficientOutputs, OutputMismatch { index: usize },
    ConservationMismatch, InvalidAnchorLength, InvalidAnchorPrefix, InvalidLokadId,
}

#[inline]
fn write_byte(out: &mut [u8], pos: &mut usize, b: u8) -> Result<(), CashVmError> {
    let next = pos.checked_add(1).ok_or(CashVmError::BufferTooSmall)?;
    if next > out.len() { return Err(CashVmError::BufferTooSmall); }
    out[*pos] = b; *pos = next; Ok(())
}

#[inline]
fn write_slice(out: &mut [u8], pos: &mut usize, bytes: &[u8]) -> Result<(), CashVmError> {
    let next = pos.checked_add(bytes.len()).ok_or(CashVmError::BufferTooSmall)?;
    if next > out.len() { return Err(CashVmError::BufferTooSmall); }
    out[*pos..next].copy_from_slice(bytes); *pos = next; Ok(())
}

/// Encodes `data` into `out` starting at `*pos` using canonical BIP-62 minimaldata push rules.
pub fn push_minimal_data(out: &mut [u8], pos: &mut usize, data: &[u8]) -> Result<(), CashVmError> {
    let len = data.len();
    if len == 0 { return write_byte(out, pos, OP_0); }
    if len == 1 {
        let b = data[0];
        if (1..=16).contains(&b) { return write_byte(out, pos, 0x50 + b); }
        if b == 0x81 { return write_byte(out, pos, OP_1NEGATE); }
        write_byte(out, pos, 1)?;
        return write_byte(out, pos, b);
    }
    if len <= 75 {
        write_byte(out, pos, len as u8)?;
    } else if len <= 255 {
        write_byte(out, pos, OP_PUSHDATA1)?;
        write_byte(out, pos, len as u8)?;
    } else if len <= 65_535 {
        write_byte(out, pos, OP_PUSHDATA2)?;
        write_slice(out, pos, &(len as u16).to_le_bytes())?;
    } else {
        let len_u32 = u32::try_from(len).map_err(|_| CashVmError::DataTooLarge)?;
        write_byte(out, pos, OP_PUSHDATA4)?;
        write_slice(out, pos, &len_u32.to_le_bytes())?;
    }
    write_slice(out, pos, data)
}

/// Encodes an unsigned `LeU128` as a minimal positive Script integer push (sign-bit safe).
pub fn push_script_int_u128(out: &mut [u8], pos: &mut usize, value: LeU128) -> Result<(), CashVmError> {
    let raw = value.0;
    let mut len = 16usize;
    while len > 0 && raw[len - 1] == 0 { len -= 1; }
    if len == 0 { return push_minimal_data(out, pos, &[]); }
    let mut buf = [0u8; 17];
    buf[..len].copy_from_slice(&raw[..len]);
    if (buf[len - 1] & 0x80) != 0 { buf[len] = 0x00; len += 1; }
    push_minimal_data(out, pos, &buf[..len])
}

fn read_push_slice<'a>(script: &'a [u8], pos: &mut usize, n: usize, min_n: usize) -> Result<&'a [u8], CashVmError> {
    if n < min_n { return Err(CashVmError::NonMinimalPush); }
    let end = pos.checked_add(n).ok_or(CashVmError::UnexpectedEof)?;
    if end > script.len() { return Err(CashVmError::UnexpectedEof); }
    let slice = &script[*pos..end];
    *pos = end;
    Ok(slice)
}

const SMALL_INT_PUSHES: [[u8; 1]; 16] = [[1],[2],[3],[4],[5],[6],[7],[8],[9],[10],[11],[12],[13],[14],[15],[16]];
/// Reads one canonical minimaldata push from `script` starting at `*pos`.
pub fn read_minimal_data<'a>(script: &'a [u8], pos: &mut usize) -> Result<&'a [u8], CashVmError> {
    if *pos >= script.len() { return Err(CashVmError::UnexpectedEof); }
    let op = script[*pos];
    *pos += 1;
    match op {
        OP_0 => Ok(&[]),
        OP_1NEGATE => Ok(&[0x81]),
        OP_1..=OP_16 => Ok(&SMALL_INT_PUSHES[(op - OP_1) as usize]),
        1..=75 => {
            let slice = read_push_slice(script, pos, op as usize, 1)?;
            if slice.len() == 1 && ((1..=16).contains(&slice[0]) || slice[0] == 0x81) {
                return Err(CashVmError::NonMinimalPush);
            }
            Ok(slice)
        }
        OP_PUSHDATA1 => {
            if *pos >= script.len() { return Err(CashVmError::UnexpectedEof); }
            let n = script[*pos] as usize; *pos += 1; read_push_slice(script, pos, n, 76)
        }
        OP_PUSHDATA2 => {
            let end = pos.checked_add(2).ok_or(CashVmError::UnexpectedEof)?;
            if end > script.len() { return Err(CashVmError::UnexpectedEof); }
            let n = u16::from_le_bytes([script[*pos], script[*pos + 1]]) as usize; *pos = end;
            read_push_slice(script, pos, n, 256)
        }
        OP_PUSHDATA4 => {
            let end = pos.checked_add(4).ok_or(CashVmError::UnexpectedEof)?;
            if end > script.len() { return Err(CashVmError::UnexpectedEof); }
            let n = u32::from_le_bytes([script[*pos], script[*pos + 1], script[*pos + 2], script[*pos + 3]]) as usize;
            *pos = end; read_push_slice(script, pos, n, 65_536)
        }
        _ => Err(CashVmError::InvalidScriptEncoding),
    }
}

/// Encodes a mutable CashTokens output prefix (`0xef || category || bitfield || len || state`).
pub fn encode_cashtokens_prefix(
    token_category: &[u8; 32], nft_commitment: &[u8; NFT_COMMITMENT_LEN], fungible_amount: u64, out: &mut [u8],
) -> Result<usize, CashVmError> {
    let mut pos = 0usize;
    let bf = TOKEN_BITFIELD_HAS_NFT | TOKEN_BITFIELD_HAS_COMMITMENT_LEN | TOKEN_CAPABILITY_MUTABLE
        | if fungible_amount > 0 { TOKEN_BITFIELD_HAS_AMOUNT } else { 0 };
    write_byte(out, &mut pos, PREFIX_TOKEN)?; write_slice(out, &mut pos, token_category)?;
    write_byte(out, &mut pos, bf)?; write_byte(out, &mut pos, NFT_COMMITMENT_LEN as u8)?;
    write_slice(out, &mut pos, nft_commitment)?;
    match fungible_amount {
        0 => {}
        1..=0xfc => write_byte(out, &mut pos, fungible_amount as u8)?,
        0xfd..=0xffff => { write_byte(out, &mut pos, 0xfd)?; write_slice(out, &mut pos, &(fungible_amount as u16).to_le_bytes())?; }
        0x1_0000..=0xffff_ffff => { write_byte(out, &mut pos, 0xfe)?; write_slice(out, &mut pos, &(fungible_amount as u32).to_le_bytes())?; }
        _ => { write_byte(out, &mut pos, 0xff)?; write_slice(out, &mut pos, &fungible_amount.to_le_bytes())?; }
    }
    Ok(pos)
}

/// 40-byte mutable CashTokens NFT state: `[0..16] recouped || [16..24] nonce || [24..40] graph_prefix`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NftRecoupmentCommitment {
    pub recouped_units: LeU128,
    pub nonce: u64,
    pub license_graph_prefix: [u8; 16],
}

impl NftRecoupmentCommitment {
    /// Encodes the state commitment into its exact 40-byte wire layout.
    pub fn encode(&self) -> [u8; NFT_COMMITMENT_LEN] {
        let mut out = [0u8; NFT_COMMITMENT_LEN];
        out[0..16].copy_from_slice(&self.recouped_units.0);
        out[16..24].copy_from_slice(&self.nonce.to_le_bytes());
        out[24..40].copy_from_slice(&self.license_graph_prefix);
        out
    }

    /// Decodes a 40-byte slice into an `NftRecoupmentCommitment`.
    pub fn decode(bytes: &[u8]) -> Result<Self, CashVmError> {
        if bytes.len() != NFT_COMMITMENT_LEN { return Err(CashVmError::InvalidCommitmentLength); }
        let (mut r, mut n, mut p) = ([0u8; 16], [0u8; 8], [0u8; 16]);
        r.copy_from_slice(&bytes[0..16]); n.copy_from_slice(&bytes[16..24]); p.copy_from_slice(&bytes[24..40]);
        Ok(Self { recouped_units: LeU128(r), nonce: u64::from_le_bytes(n), license_graph_prefix: p })
    }

    /// Enforces immutable graph prefix, strictly monotonic nonce, and `next == prev + delta <= cap`.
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

/// Verifies split conservation, NFT state progression, and outputs `[0..4]` against `plan`.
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
    if outputs.len() < 4 { return Err(CashVmError::InsufficientOutputs); }
    let next_bytes = next_nft.encode();
    let expected: [(LeU128, &[u8; 32], Option<&[u8; 32]>, Option<&[u8; NFT_COMMITMENT_LEN]>); 4] = [
        (p, &plan.primary_bytecode_hash, Some(&plan.token_category), Some(&next_bytes)),
        (c, &plan.core_bytecode_hash, Some(&plan.token_category), None),
        (o, &plan.coop_bytecode_hash, Some(&plan.token_category), None),
        (plan.tax_escrow_units, &plan.tax_escrow_bytecode_hash, None, None),
    ];
    for (idx, (val, hash, cat, nft)) in expected.iter().enumerate() {
        let out = &outputs[idx];
        let cat_ok = matches!((out.token_category.as_ref(), *cat), (Some(a), Some(b)) if ct_eq_32(a, b))
            || (out.token_category.is_none() && cat.is_none());
        let nft_ok = matches!((out.token_commitment.as_ref(), *nft), (Some(a), Some(b)) if a == b)
            || (out.token_commitment.is_none() && nft.is_none());
        if out.value != *val || !ct_eq_32(&out.bytecode_hash, hash) || !cat_ok || !nft_ok {
            return Err(CashVmError::OutputMismatch { index: idx });
        }
    }
    let total = outputs[0].value.checked_add(outputs[1].value)
        .and_then(|s| s.checked_add(outputs[2].value))
        .and_then(|s| s.checked_add(outputs[3].value))
        .ok_or(CashVmError::ArithmeticOverflow)?;
    if total != plan.gross_units { return Err(CashVmError::ConservationMismatch); }
    Ok(())
}

fn emit_commitment_uint_to_num(out: &mut [u8], pos: &mut usize, is_output: bool, skip: u8, len: u8) -> Result<(), CashVmError> {
    let prefix = if is_output { [OP_0, OP_OUTPUTTOKENCOMMITMENT] } else { [OP_INPUTINDEX, OP_UTXOTOKENCOMMITMENT] };
    write_slice(out, pos, &prefix)?;
    if skip > 0 { push_minimal_data(out, pos, &[skip])?; write_slice(out, pos, &[OP_SPLIT, OP_NIP])?; }
    push_minimal_data(out, pos, &[len])?;
    write_slice(out, pos, &[OP_SPLIT, OP_DROP])?;
    push_minimal_data(out, pos, &[0x00])?;
    write_slice(out, pos, &[OP_CAT, OP_BIN2NUM])
}

/// Compiles stack-clean CashVM introspection bytecode locking output count, 33-byte mutable NFT category,
/// monotonic `prev_recouped < next_recouped <= cap` and `prev_nonce < next_nonce`, and 70/20/10 outputs.
pub fn compile_recoupment_covenant_script_with_cap(plan: &CovenantSplitPlan, cap: LeU128, out: &mut [u8]) -> Result<usize, CashVmError> {
    let mut pos = 0usize;
    let mut mutable_cat = [0u8; 33];
    mutable_cat[..32].copy_from_slice(&plan.token_category);
    mutable_cat[32] = TOKEN_CAPABILITY_MUTABLE;
    write_slice(out, &mut pos, &[OP_TXOUTPUTCOUNT, OP_4, OP_NUMEQUALVERIFY, OP_INPUTINDEX, OP_UTXOTOKENCATEGORY])?;
    push_minimal_data(out, &mut pos, &mutable_cat)?;
    write_byte(out, &mut pos, OP_EQUALVERIFY)?;
    emit_commitment_uint_to_num(out, &mut pos, false, 0, 16)?;
    emit_commitment_uint_to_num(out, &mut pos, true, 0, 16)?;
    write_slice(out, &mut pos, &[OP_TUCK, OP_LESSTHAN, OP_VERIFY])?;
    push_script_int_u128(out, &mut pos, cap)?;
    write_slice(out, &mut pos, &[OP_LESSTHANOREQUAL, OP_VERIFY])?;
    emit_commitment_uint_to_num(out, &mut pos, false, 16, 8)?;
    emit_commitment_uint_to_num(out, &mut pos, true, 16, 8)?;
    write_slice(out, &mut pos, &[OP_LESSTHAN, OP_VERIFY, OP_INPUTINDEX, OP_UTXOTOKENCOMMITMENT])?;
    push_minimal_data(out, &mut pos, &[24])?;
    write_slice(out, &mut pos, &[OP_SPLIT, OP_NIP, OP_0, OP_OUTPUTTOKENCOMMITMENT])?;
    push_minimal_data(out, &mut pos, &[24])?;
    write_slice(out, &mut pos, &[OP_SPLIT, OP_NIP, OP_EQUALVERIFY, OP_INPUTINDEX, OP_UTXOTOKENAMOUNT, OP_0, OP_OUTPUTTOKENAMOUNT, OP_NUMEQUALVERIFY, OP_INPUTINDEX, OP_UTXOVALUE])?;
    push_script_int_u128(out, &mut pos, plan.gross_units)?;
    write_byte(out, &mut pos, OP_NUMEQUALVERIFY)?;
    let legs: [(u8, LeU128, &[u8; 32], Option<&[u8]>); 4] = [
        (OP_0, plan.primary_units, &plan.primary_bytecode_hash, Some(&mutable_cat)),
        (OP_1, plan.core_units, &plan.core_bytecode_hash, Some(&plan.token_category)),
        (OP_2, plan.coop_units, &plan.coop_bytecode_hash, Some(&plan.token_category)),
        (OP_3, plan.tax_escrow_units, &plan.tax_escrow_bytecode_hash, None),
    ];
    for (idx_op, amount, hash, cat) in legs {
        write_slice(out, &mut pos, &[idx_op, OP_OUTPUTTOKENCATEGORY])?;
        match cat { Some(bytes) => push_minimal_data(out, &mut pos, bytes)?, None => write_byte(out, &mut pos, OP_0)? }
        write_slice(out, &mut pos, &[OP_EQUALVERIFY, idx_op, OP_OUTPUTVALUE])?;
        push_script_int_u128(out, &mut pos, amount)?;
        write_slice(out, &mut pos, &[OP_NUMEQUALVERIFY, idx_op, OP_OUTPUTBYTECODE, OP_SHA256])?;
        push_minimal_data(out, &mut pos, hash)?;
        write_byte(out, &mut pos, OP_EQUALVERIFY)?;
    }
    write_byte(out, &mut pos, OP_1)?;
    Ok(pos)
}

/// Compiles stack-clean CashVM introspection bytecode locking the 70/20/10 tax-subtracted split.
pub fn compile_recoupment_covenant_script(plan: &CovenantSplitPlan, out: &mut [u8]) -> Result<usize, CashVmError> {
    compile_recoupment_covenant_script_with_cap(plan, LeU128::from_u128(u128::MAX), out)
}

/// Emits an `OP_CHECKDATASIGVERIFY` (or `OP_CHECKDATASIG` if `!verify`) oracle clause.
pub fn compile_checkdatasig_clause(pubkey_33: &[u8; 33], verify: bool, out: &mut [u8]) -> Result<usize, CashVmError> {
    let mut pos = 0usize;
    push_minimal_data(out, &mut pos, pubkey_33)?;
    write_byte(out, &mut pos, if verify { OP_CHECKDATASIGVERIFY } else { OP_CHECKDATASIG })?;
    Ok(pos)
}

/// Decoded contents of an 83-byte `"QL42"` Lokad `OP_RETURN` anchor:
/// `OP_RETURN (0x6a) || OP_PUSHDATA1 (0x4c) || 0x50 (80) || "QL42" || epoch_root || nquin_digest || epoch_le || flags_le`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Ql42Anchor {
    pub epoch_root: [u8; 32],
    pub nquin_digest: [u8; 32],
    pub epoch: u64,
    pub flags: u32,
}

/// Builds the canonical 83-byte `"QL42"` Lokad `OP_RETURN` anchor script.
pub fn build_ql42_anchor(anchor: &Ql42Anchor) -> [u8; QL42_ANCHOR_LEN] {
    let mut payload = [0u8; QL42_PAYLOAD_LEN];
    payload[0..4].copy_from_slice(&LOKAD_ID_QUALIA);
    payload[4..36].copy_from_slice(&anchor.epoch_root);
    payload[36..68].copy_from_slice(&anchor.nquin_digest);
    payload[68..76].copy_from_slice(&anchor.epoch.to_le_bytes());
    payload[76..80].copy_from_slice(&anchor.flags.to_le_bytes());
    let (mut out, mut pos) = ([0u8; QL42_ANCHOR_LEN], 0usize);
    let _ = write_byte(&mut out, &mut pos, OP_RETURN);
    let _ = push_minimal_data(&mut out, &mut pos, &payload);
    debug_assert_eq!(pos, QL42_ANCHOR_LEN);
    out
}

/// Parses and validates a canonical 83-byte `"QL42"` Lokad `OP_RETURN` anchor script.
pub fn parse_ql42_anchor(script: &[u8]) -> Result<Ql42Anchor, CashVmError> {
    if script.len() != QL42_ANCHOR_LEN { return Err(CashVmError::InvalidAnchorLength); }
    if script[0] != OP_RETURN { return Err(CashVmError::InvalidAnchorPrefix); }
    let mut pos = 1usize;
    let payload = read_minimal_data(script, &mut pos)?;
    if pos != script.len() || payload.len() != QL42_PAYLOAD_LEN { return Err(CashVmError::InvalidAnchorLength); }
    if payload[0..4] != LOKAD_ID_QUALIA { return Err(CashVmError::InvalidLokadId); }
    let (mut epoch_root, mut nquin_digest, mut ep, mut fl) = ([0u8; 32], [0u8; 32], [0u8; 8], [0u8; 4]);
    epoch_root.copy_from_slice(&payload[4..36]); nquin_digest.copy_from_slice(&payload[36..68]);
    ep.copy_from_slice(&payload[68..76]); fl.copy_from_slice(&payload[76..80]);
    Ok(Ql42Anchor { epoch_root, nquin_digest, epoch: u64::from_le_bytes(ep), flags: u32::from_le_bytes(fl) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimaldata_edge_cases_and_script_int() {
        let mut buf = [0u8; 320];
        let short_cases: [(&[u8], &[u8]); 5] = [(&[], &[OP_0]), (&[1], &[OP_1]), (&[16], &[OP_16]), (&[0x81], &[OP_1NEGATE]), (&[17], &[0x01, 17])];
        for (input, expected) in short_cases {
            let mut pos = 0;
            push_minimal_data(&mut buf, &mut pos, input).unwrap();
            assert_eq!(&buf[..pos], expected);
            let mut rpos = 0;
            assert_eq!(read_minimal_data(&buf[..pos], &mut rpos).unwrap(), input);
            assert_eq!(rpos, pos);
        }
        assert_eq!(read_minimal_data(&[0x01, 0x05], &mut 0), Err(CashVmError::NonMinimalPush));
        assert_eq!(read_minimal_data(&[0x01, 0x81], &mut 0), Err(CashVmError::NonMinimalPush));
        assert_eq!(read_minimal_data(&[OP_PUSHDATA1, 75], &mut 0), Err(CashVmError::NonMinimalPush));
        let long_cases: [(&[u8], &[u8]); 3] = [(&[0xAAu8; 75], &[75u8]), (&[0xBBu8; 76], &[OP_PUSHDATA1, 76]), (&[0xCCu8; 256], &[OP_PUSHDATA2, 0, 1])];
        for (val, hdr) in long_cases {
            let mut pos = 0;
            push_minimal_data(&mut buf, &mut pos, val).unwrap();
            assert!(buf[..pos].starts_with(hdr));
            assert_eq!(read_minimal_data(&buf[..pos], &mut 0).unwrap(), val);
        }
        let mut pos = 0;
        push_script_int_u128(&mut buf, &mut pos, LeU128::from_u64(0x80)).unwrap();
        assert_eq!(&buf[..pos], &[0x02, 0x80, 0x00]);
        pos = 0;
        push_script_int_u128(&mut buf, &mut pos, LeU128::from_u64(0x81)).unwrap();
        assert_eq!(&buf[..pos], &[0x02, 0x81, 0x00]);
    }

    #[test]
    fn nft_commitment_and_tax_subtracted_covenant_outputs() {
        let prev = NftRecoupmentCommitment { recouped_units: LeU128::from_u64(100), nonce: 1, license_graph_prefix: [0x11; 16] };
        let enc = prev.encode();
        assert_eq!(NftRecoupmentCommitment::decode(&enc).unwrap(), prev);
        assert_eq!(NftRecoupmentCommitment::decode(&enc[..39]), Err(CashVmError::InvalidCommitmentLength));
        let plan = plan_tax_subtracted_70_20_10_split(
            LeU128::from_u64(1_100), LeU128::from_u64(100), [1; 32], [2; 32], [3; 32], [4; 32], [9; 32],
        ).unwrap();
        assert_eq!((plan.net_units.to_u128(), plan.primary_units.to_u128(), plan.core_units.to_u128(), plan.coop_units.to_u128()), (1_000, 700, 200, 100));
        assert_eq!(plan_tax_subtracted_70_20_10_split(LeU128::from_u64(99), LeU128::from_u64(100), [0; 32], [0; 32], [0; 32], [0; 32], [0; 32]), Err(CashVmError::TaxExceedsGross));
        let next = NftRecoupmentCommitment { recouped_units: LeU128::from_u64(1_100), nonce: 2, license_graph_prefix: [0x11; 16] };
        let outputs = [
            CovenantOutput { value: plan.primary_units, bytecode_hash: [1; 32], token_category: Some([9; 32]), token_commitment: Some(next.encode()) },
            CovenantOutput { value: plan.core_units, bytecode_hash: [2; 32], token_category: Some([9; 32]), token_commitment: None },
            CovenantOutput { value: plan.coop_units, bytecode_hash: [3; 32], token_category: Some([9; 32]), token_commitment: None },
            CovenantOutput { value: plan.tax_escrow_units, bytecode_hash: [4; 32], token_category: None, token_commitment: None },
        ];
        verify_covenant_outputs(&plan, &prev, &next, LeU128::from_u64(2_000), &outputs).unwrap();
        assert_eq!(verify_covenant_outputs(&plan, &prev, &next, LeU128::from_u64(1_099), &outputs), Err(CashVmError::RecoupmentCapExceeded));
        let mut bad_outs = outputs; bad_outs[1].value = LeU128::from_u64(199);
        assert_eq!(verify_covenant_outputs(&plan, &prev, &next, LeU128::from_u64(2_000), &bad_outs), Err(CashVmError::OutputMismatch { index: 1 }));
        let mut bad_plan = plan; bad_plan.coop_units = LeU128::from_u64(101);
        assert_eq!(verify_covenant_outputs(&bad_plan, &prev, &next, LeU128::from_u64(2_000), &outputs), Err(CashVmError::InvalidSplitPlan));
        let mut bad_graph = next; bad_graph.license_graph_prefix[0] ^= 1;
        assert_eq!(verify_covenant_outputs(&plan, &prev, &bad_graph, LeU128::from_u64(2_000), &outputs), Err(CashVmError::LicenseGraphMismatch));
        let mut script = [0u8; 512];
        let slen = compile_recoupment_covenant_script_with_cap(&plan, LeU128::from_u64(2_000), &mut script).unwrap();
        let s = &script[..slen];
        assert!(s.contains(&OP_UTXOTOKENCOMMITMENT) && s.contains(&OP_SPLIT) && s.contains(&OP_OUTPUTVALUE));
        assert!(s.windows(3).any(|w| w == [OP_TXOUTPUTCOUNT, OP_4, OP_NUMEQUALVERIFY]));
        let mut expected_mut_push = [0u8; 34];
        expected_mut_push[0] = 33; expected_mut_push[1..33].copy_from_slice(&plan.token_category); expected_mut_push[33] = TOKEN_CAPABILITY_MUTABLE;
        assert_eq!(s.windows(34).filter(|w| *w == expected_mut_push).count(), 2);
        assert!(s.windows(4).any(|w| w == [OP_3, OP_OUTPUTTOKENCATEGORY, OP_0, OP_EQUALVERIFY]));
        assert!(s.windows(3).any(|w| w == [OP_TUCK, OP_LESSTHAN, OP_VERIFY]));
        assert!(s.windows(2).any(|w| w == [OP_LESSTHANOREQUAL, OP_VERIFY]));
        assert!(compile_recoupment_covenant_script(&plan, &mut script).is_ok());
        let mut pfx = [0u8; 96];
        assert!(encode_cashtokens_prefix(&[9; 32], &next.encode(), 1_000, &mut pfx).unwrap() > 42 && pfx[0] == PREFIX_TOKEN);
        let mut cds = [0u8; 40];
        let clen = compile_checkdatasig_clause(&[2; 33], true, &mut cds).unwrap();
        assert_eq!(cds[clen - 1], OP_CHECKDATASIGVERIFY);
    }

    #[test]
    fn ql42_83_byte_anchor_roundtrip_and_rejections() {
        let anchor = Ql42Anchor { epoch_root: [0xA1; 32], nquin_digest: [0xB2; 32], epoch: 42_007, flags: 5 };
        let script = build_ql42_anchor(&anchor);
        assert_eq!(script.len(), 83);
        assert_eq!(&script[0..7], &[OP_RETURN, OP_PUSHDATA1, 0x50, b'Q', b'L', b'4', b'2']);
        assert_eq!(parse_ql42_anchor(&script).unwrap(), anchor);
        let mut bad_lokad = script; bad_lokad[6] = b'3';
        assert_eq!(parse_ql42_anchor(&bad_lokad), Err(CashVmError::InvalidLokadId));
        assert_eq!(parse_ql42_anchor(&script[..82]), Err(CashVmError::InvalidAnchorLength));
        let mut bad_op = script; bad_op[0] = OP_0;
        assert_eq!(parse_ql42_anchor(&bad_op), Err(CashVmError::InvalidAnchorPrefix));
    }
}
