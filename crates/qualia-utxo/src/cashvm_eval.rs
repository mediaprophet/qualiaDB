// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` zero-heap BCH CashVM stack interpreter supporting minimaldata pushes,
//! conditionals, stack/splice ops, strict 8-byte signed-magnitude arithmetic, SHA256/HASH256,
//! `OP_CHECKDATASIG(VERIFY)`, and CHIP-2021-02 / CHIP-2021-03 introspection opcodes.

use k256::elliptic_curve::bigint::U256;
use k256::elliptic_curve::ff::PrimeField;
use k256::elliptic_curve::group::prime::PrimeCurveAffine;
use k256::elliptic_curve::ops::{LinearCombination, Reduce};
use k256::elliptic_curve::sec1::{FromEncodedPoint, ToEncodedPoint};
use k256::sha2::{Digest, Sha256};
use k256::{AffinePoint, EncodedPoint, FieldBytes, ProjectivePoint, Scalar};
use zeroize::Zeroize;

use crate::cashvm::{
    TokenCapability, OP_0, OP_1, OP_16, OP_1NEGATE, OP_ADD, OP_BIN2NUM, OP_CAT,
    OP_CHECKDATASIG, OP_CHECKDATASIGVERIFY, OP_DROP, OP_DUP, OP_ELSE, OP_ENDIF, OP_EQUAL,
    OP_EQUALVERIFY, OP_HASH256, OP_IF, OP_INPUTINDEX, OP_LESSTHAN, OP_LESSTHANOREQUAL, OP_NIP,
    OP_NUM2BIN, OP_NUMEQUAL, OP_NUMEQUALVERIFY, OP_OUTPUTBYTECODE, OP_OUTPUTTOKENAMOUNT,
    OP_OUTPUTTOKENCATEGORY, OP_OUTPUTTOKENCOMMITMENT, OP_OUTPUTVALUE, OP_PUSHDATA1, OP_PUSHDATA2,
    OP_PUSHDATA4, OP_ROT, OP_SHA256, OP_SPLIT, OP_SUB, OP_SWAP, OP_TUCK, OP_TXOUTPUTCOUNT,
    OP_UTXOBYTECODE, OP_UTXOTOKENAMOUNT, OP_UTXOTOKENCATEGORY, OP_UTXOTOKENCOMMITMENT,
    OP_UTXOVALUE, OP_VERIFY,
};

const MAX_STACK_ITEMS: usize = 24;
const MAX_STACK_ITEM_BYTES: usize = 1_024;
const MAX_IF_DEPTH: usize = 16;

/// Errors returned by the `#![no_std]` CashVM evaluator.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EvalError {
    StackOverflow, StackUnderflow, ItemTooLarge, IntegerOverflow, NonMinimalNumber,
    InvalidNumberLength, NonMinimalPush, UnexpectedEof, VerifyFailed, EqualVerifyFailed,
    NumEqualVerifyFailed, CheckDataSigFailed, InvalidOpcode(u8), InvalidConditional,
    InvalidIndex, SplitOutOfBounds, InvalidScriptEncoding, ScriptReturnedFalse,
    EmptyFinalStack, CleanStackViolation, InvalidPubkey, UnlockNotPushOnly,
}

/// Abstract transaction input exposed to CashVM introspection opcodes.
#[derive(Copy, Clone, Debug)]
pub struct EvalInput<'a> {
    pub value: u64,
    pub bytecode: &'a [u8],
    pub token_category: Option<[u8; 32]>,
    pub token_capability: Option<TokenCapability>,
    pub token_commitment: &'a [u8],
    pub token_amount: u64,
}

/// Abstract transaction output exposed to CashVM introspection opcodes.
#[derive(Copy, Clone, Debug)]
pub struct EvalOutput<'a> {
    pub value: u64,
    pub bytecode: &'a [u8],
    pub token_category: Option<[u8; 32]>,
    pub token_capability: Option<TokenCapability>,
    pub token_commitment: &'a [u8],
    pub token_amount: u64,
}

/// Borrowed transaction introspection context for executing a CashVM covenant script.
#[derive(Copy, Clone, Debug)]
pub struct EvalTxContext<'a> {
    pub input_index: usize,
    pub inputs: &'a [EvalInput<'a>],
    pub outputs: &'a [EvalOutput<'a>],
}

#[derive(Copy, Clone)]
struct StackItem { data: [u8; MAX_STACK_ITEM_BYTES], len: u16 }
impl StackItem {
    const EMPTY: Self = Self { data: [0u8; MAX_STACK_ITEM_BYTES], len: 0 };
    #[inline] fn as_slice(&self) -> &[u8] { &self.data[..usize::from(self.len)] }
    fn from_slice(s: &[u8]) -> Result<Self, EvalError> {
        if s.len() > MAX_STACK_ITEM_BYTES { return Err(EvalError::ItemTooLarge); }
        let mut item = Self::EMPTY;
        item.data[..s.len()].copy_from_slice(s); item.len = s.len() as u16;
        Ok(item)
    }
}

struct Stack { items: [StackItem; MAX_STACK_ITEMS], len: usize }
impl Stack {
    const fn new() -> Self { Self { items: [StackItem::EMPTY; MAX_STACK_ITEMS], len: 0 } }
    fn push(&mut self, bytes: &[u8]) -> Result<(), EvalError> {
        if self.len >= MAX_STACK_ITEMS { return Err(EvalError::StackOverflow); }
        self.items[self.len] = StackItem::from_slice(bytes)?;
        self.len += 1; Ok(())
    }
    fn pop(&mut self) -> Result<StackItem, EvalError> {
        if self.len == 0 { return Err(EvalError::StackUnderflow); }
        self.len -= 1; Ok(self.items[self.len])
    }
    fn peek(&self, depth: usize) -> Result<&StackItem, EvalError> {
        if depth >= self.len { return Err(EvalError::StackUnderflow); }
        Ok(&self.items[self.len - 1 - depth])
    }
    fn push_num(&mut self, val: i64) -> Result<(), EvalError> {
        let mut buf = [0u8; 9];
        let n = encode_script_num(val, &mut buf)?;
        self.push(&buf[..n])
    }
    fn pop_num(&mut self) -> Result<i64, EvalError> {
        let it = self.pop()?;
        decode_script_num(it.as_slice())
    }
    fn push_bool(&mut self, v: bool) -> Result<(), EvalError> {
        if v { self.push(&[0x01]) } else { self.push(&[]) }
    }
    fn push_token_category(&mut self, cat: Option<[u8; 32]>, cap: Option<TokenCapability>) -> Result<(), EvalError> {
        match cat {
            None => self.push(&[]),
            Some(c) => match cap {
                None | Some(TokenCapability::Immutable) => self.push(&c),
                Some(k) => {
                    let mut buf = [0u8; 33]; buf[..32].copy_from_slice(&c); buf[32] = k.as_u8();
                    self.push(&buf)
                }
            },
        }
    }
}

/// Evaluates canonical CashVM truthiness (`[]`, all-zero bytes, or single `0x80` are false).
pub fn cast_to_bool(bytes: &[u8]) -> bool {
    for (i, &b) in bytes.iter().enumerate() {
        if b != 0 {
            return !(i + 1 == bytes.len() && b == 0x80);
        }
    }
    false
}

/// Minimally encodes a signed integer into BCH CashVM 8-byte signed-magnitude format (`-i64::MAX..=i64::MAX`).
pub fn encode_script_num(val: i64, out: &mut [u8; 9]) -> Result<usize, EvalError> {
    if val == i64::MIN { return Err(EvalError::IntegerOverflow); }
    if val == 0 { return Ok(0); }
    let neg = val < 0;
    let mag = val.unsigned_abs();
    let raw = mag.to_le_bytes();
    let mut len = 8usize;
    while len > 0 && raw[len - 1] == 0 { len -= 1; }
    out[..len].copy_from_slice(&raw[..len]);
    if (out[len - 1] & 0x80) != 0 {
        out[len] = if neg { 0x80 } else { 0x00 };
        len += 1;
    } else if neg {
        out[len - 1] |= 0x80;
    }
    if len > 8 { return Err(EvalError::IntegerOverflow); }
    Ok(len)
}

/// Strictly decodes a minimally encoded BCH CashVM 8-byte signed-magnitude integer.
pub fn decode_script_num(bytes: &[u8]) -> Result<i64, EvalError> {
    if bytes.is_empty() { return Ok(0); }
    if bytes.len() > 8 { return Err(EvalError::InvalidNumberLength); }
    let last = bytes[bytes.len() - 1];
    if (last & 0x7f) == 0 && (bytes.len() == 1 || (bytes[bytes.len() - 2] & 0x80) == 0) {
        return Err(EvalError::NonMinimalNumber);
    }
    let neg = (last & 0x80) != 0;
    let mut raw = [0u8; 8];
    raw[..bytes.len()].copy_from_slice(bytes);
    raw[bytes.len() - 1] &= 0x7f;
    let mag = u64::from_le_bytes(raw);
    if mag > i64::MAX as u64 { return Err(EvalError::InvalidNumberLength); }
    Ok(if neg { -(mag as i64) } else { mag as i64 })
}

fn minimally_encode_bytes(input: &[u8], out: &mut [u8]) -> Result<usize, EvalError> {
    if input.is_empty() { return Ok(0); }
    if input.len() > out.len() { return Err(EvalError::ItemTooLarge); }
    let mut end = input.len();
    let sign = input[end - 1] & 0x80;
    if (input[end - 1] & 0x7f) == 0 {
        if end == 1 { return Ok(0); }
        let mut idx = end - 1;
        while idx > 0 && input[idx - 1] == 0 { idx -= 1; }
        if idx == 0 { return Ok(0); }
        if (input[idx - 1] & 0x80) != 0 {
            if idx + 1 > out.len() { return Err(EvalError::ItemTooLarge); }
            out[..idx].copy_from_slice(&input[..idx]);
            out[idx] = sign;
            return Ok(idx + 1);
        }
        end = idx;
        out[..end].copy_from_slice(&input[..end]);
        out[end - 1] |= sign;
        return Ok(end);
    }
    out[..end].copy_from_slice(&input[..end]);
    Ok(end)
}

const SECP256K1_P: [u64; 4] = [0xFFFF_FFFE_FFFF_FC2F, 0xFFFF_FFFF_FFFF_FFFF, 0xFFFF_FFFF_FFFF_FFFF, 0xFFFF_FFFF_FFFF_FFFF];
#[inline] fn be32_to_u256_limbs(b: &[u8; 32]) -> [u64; 4] {
    core::array::from_fn(|i| { let o = (3 - i) * 8; u64::from_be_bytes([b[o], b[o+1], b[o+2], b[o+3], b[o+4], b[o+5], b[o+6], b[o+7]]) })
}
#[inline] fn lt_256(a: [u64; 4], b: [u64; 4]) -> bool {
    for i in (0..4).rev() { if a[i] != b[i] { return a[i] < b[i]; } } false
}
#[inline] fn sub_256(a: [u64; 4], b: [u64; 4]) -> [u64; 4] {
    let (mut o, mut br) = ([0u64; 4], 0u64);
    for i in 0..4 { let (d1, b1) = a[i].overflowing_sub(b[i]); let (d2, b2) = d1.overflowing_sub(br); o[i] = d2; br = u64::from(b1) + u64::from(b2); }
    o
}
fn rem_256(a: [u64; 4], n: [u64; 4]) -> [u64; 4] {
    let mut r = [0u64; 4];
    for idx in (0..256usize).rev() {
        let (bit, c0, c1, c2, c3) = ((a[idx / 64] >> (idx % 64)) & 1, r[0] >> 63, r[1] >> 63, r[2] >> 63, r[3] >> 63);
        r = [(r[0] << 1) | bit, (r[1] << 1) | c0, (r[2] << 1) | c1, (r[3] << 1) | c2];
        if c3 != 0 || !lt_256(r, n) { r = sub_256(r, n); }
    }
    r
}
fn jacobi_is_one_mod_p(y_be: &[u8; 32]) -> bool {
    let (mut a, mut n, mut t) = (be32_to_u256_limbs(y_be), SECP256K1_P, 1i8);
    if !lt_256(a, n) || (a[0] | a[1] | a[2] | a[3]) == 0 { return false; }
    while (a[0] | a[1] | a[2] | a[3]) != 0 {
        while (a[0] & 1) == 0 {
            a = [(a[0] >> 1) | (a[1] << 63), (a[1] >> 1) | (a[2] << 63), (a[2] >> 1) | (a[3] << 63), a[3] >> 1];
            if matches!(n[0] & 7, 3 | 5) { t = -t; }
        }
        core::mem::swap(&mut a, &mut n);
        if (a[0] & 3) == 3 && (n[0] & 3) == 3 { t = -t; }
        a = rem_256(a, n);
    }
    n == [1, 0, 0, 0] && t == 1
}
fn parse_compressed_pk(pk: &[u8]) -> Result<AffinePoint, EvalError> {
    if pk.len() != 33 || (pk[0] != 0x02 && pk[0] != 0x03) { return Err(EvalError::InvalidPubkey); }
    let ep = EncodedPoint::from_bytes(pk).map_err(|_| EvalError::InvalidPubkey)?;
    let pt = Option::<AffinePoint>::from(AffinePoint::from_encoded_point(&ep)).ok_or(EvalError::InvalidPubkey)?;
    if bool::from(pt.is_identity()) { return Err(EvalError::InvalidPubkey); } Ok(pt)
}
/// Computes a deterministic BCH 2019-05-15 Schnorr signature (`e = SHA256(R.x || P_33 || digest)`).
pub fn sign_bch_schnorr(secret: &Scalar, digest_32: &[u8; 32]) -> Result<[u8; 64], EvalError> {
    if bool::from(secret.is_zero()) { return Err(EvalError::InvalidPubkey); }
    let pk_ep = (ProjectivePoint::GENERATOR * *secret).to_affine().to_encoded_point(true);
    let (mut sk_b, mut kh) = (secret.to_bytes(), Sha256::new());
    kh.update(b"qualia-utxo/bch-schnorr-k/v1\0"); kh.update(&sk_b); kh.update(digest_32); sk_b.zeroize();
    let mut k = <Scalar as Reduce<U256>>::reduce_bytes(FieldBytes::from_slice(kh.finalize().as_slice()));
    if bool::from(k.is_zero()) { return Err(EvalError::CheckDataSigFailed); }
    let mut r_pt = (ProjectivePoint::GENERATOR * k).to_affine();
    let mut r_ep = r_pt.to_encoded_point(false);
    if r_ep.as_bytes().len() != 65 { k.zeroize(); return Err(EvalError::CheckDataSigFailed); }
    let ry: [u8; 32] = r_ep.as_bytes()[33..65].try_into().map_err(|_| EvalError::CheckDataSigFailed)?;
    if !jacobi_is_one_mod_p(&ry) { k = -k; r_pt = -r_pt; r_ep = r_pt.to_encoded_point(false); }
    let rx: [u8; 32] = r_ep.as_bytes()[1..33].try_into().map_err(|_| EvalError::CheckDataSigFailed)?;
    let mut eh = Sha256::new(); eh.update(rx); eh.update(pk_ep.as_bytes()); eh.update(digest_32);
    let s = k + <Scalar as Reduce<U256>>::reduce_bytes(FieldBytes::from_slice(eh.finalize().as_slice())) * *secret;
    k.zeroize();
    if bool::from(s.is_zero()) { return Err(EvalError::CheckDataSigFailed); }
    let mut sig = [0u8; 64]; sig[0..32].copy_from_slice(&rx); sig[32..64].copy_from_slice(s.to_bytes().as_slice()); Ok(sig)
}
/// Verifies an authentic BCH 2019-05-15 Schnorr signature against a 33-byte `0x02`/`0x03` pubkey.
pub fn verify_bch_schnorr(pk_33: &[u8; 33], digest_32: &[u8; 32], sig_64: &[u8; 64]) -> Result<(), EvalError> {
    let pt = parse_compressed_pk(pk_33)?;
    let r_32: [u8; 32] = sig_64[0..32].try_into().map_err(|_| EvalError::CheckDataSigFailed)?;
    if !lt_256(be32_to_u256_limbs(&r_32), SECP256K1_P) { return Err(EvalError::CheckDataSigFailed); }
    let s = Option::<Scalar>::from(Scalar::from_repr(*FieldBytes::from_slice(&sig_64[32..64]))).ok_or(EvalError::CheckDataSigFailed)?;
    let mut eh = Sha256::new(); eh.update(r_32); eh.update(pk_33); eh.update(digest_32);
    let e = <Scalar as Reduce<U256>>::reduce_bytes(FieldBytes::from_slice(eh.finalize().as_slice()));
    let r_pt = ProjectivePoint::lincomb(&ProjectivePoint::GENERATOR, &s, &ProjectivePoint::from(pt), &-e).to_affine();
    if bool::from(r_pt.is_identity()) { return Err(EvalError::CheckDataSigFailed); }
    let ep = r_pt.to_encoded_point(false); let raw = ep.as_bytes();
    if raw.len() != 65 { return Err(EvalError::CheckDataSigFailed); }
    let (rx, ry): ([u8; 32], [u8; 32]) = (raw[1..33].try_into().map_err(|_| EvalError::CheckDataSigFailed)?, raw[33..65].try_into().map_err(|_| EvalError::CheckDataSigFailed)?);
    if !jacobi_is_one_mod_p(&ry) || rx != r_32 { return Err(EvalError::CheckDataSigFailed); } Ok(())
}
fn verify_datasig(sig: &[u8], msg: &[u8], pk: &[u8]) -> Result<bool, EvalError> {
    let _ = parse_compressed_pk(pk)?;
    if sig.is_empty() { return Ok(false); }
    let (sig_64, pk_33): ([u8; 64], [u8; 33]) = (sig.try_into().map_err(|_| EvalError::CheckDataSigFailed)?, pk.try_into().map_err(|_| EvalError::InvalidPubkey)?);
    let mut digest = [0u8; 32]; digest.copy_from_slice(Sha256::digest(msg).as_slice());
    Ok(verify_bch_schnorr(&pk_33, &digest, &sig_64).is_ok())
}

fn read_push_payload<'a>(script: &'a [u8], pos: &mut usize, op: u8) -> Result<&'a [u8], EvalError> {
    let (n, min_n) = match op {
        1..=75 => (usize::from(op), 1usize),
        OP_PUSHDATA1 => {
            if *pos >= script.len() { return Err(EvalError::UnexpectedEof); }
            let l = usize::from(script[*pos]); *pos += 1; (l, 76usize)
        }
        OP_PUSHDATA2 => {
            let end = pos.checked_add(2).ok_or(EvalError::UnexpectedEof)?;
            if end > script.len() { return Err(EvalError::UnexpectedEof); }
            let l = usize::from(u16::from_le_bytes([script[*pos], script[*pos + 1]])); *pos = end; (l, 256usize)
        }
        OP_PUSHDATA4 => {
            let end = pos.checked_add(4).ok_or(EvalError::UnexpectedEof)?;
            if end > script.len() { return Err(EvalError::UnexpectedEof); }
            let l = usize::try_from(u32::from_le_bytes([script[*pos], script[*pos + 1], script[*pos + 2], script[*pos + 3]]))
                .map_err(|_| EvalError::ItemTooLarge)?;
            *pos = end; (l, 65_536usize)
        }
        _ => return Err(EvalError::InvalidScriptEncoding),
    };
    if n < min_n { return Err(EvalError::NonMinimalPush); }
    let end = pos.checked_add(n).ok_or(EvalError::UnexpectedEof)?;
    if end > script.len() { return Err(EvalError::UnexpectedEof); }
    let slice = &script[*pos..end];
    if op <= 75 && slice.len() == 1 && ((1..=16).contains(&slice[0]) || slice[0] == 0x81) {
        return Err(EvalError::NonMinimalPush);
    }
    *pos = end;
    Ok(slice)
}

fn exec_script(script: &[u8], stack: &mut Stack, tx: &EvalTxContext<'_>, push_only: bool) -> Result<(), EvalError> {
    let (mut pos, mut if_stack, mut if_len) = (0usize, [(false, false); MAX_IF_DEPTH], 0usize);
    while pos < script.len() {
        let op = script[pos]; pos += 1;
        let executing = if_stack[..if_len].iter().all(|&(b, _)| b);
        if op == OP_0 || op == OP_1NEGATE || (OP_1..=OP_16).contains(&op) {
            if executing {
                match op {
                    OP_0 => stack.push(&[])?,
                    OP_1NEGATE => stack.push(&[0x81])?,
                    _ => stack.push(&[op - OP_1 + 1])?,
                }
            }
            continue;
        }
        if (1..=75).contains(&op) || op == OP_PUSHDATA1 || op == OP_PUSHDATA2 || op == OP_PUSHDATA4 {
            let data = read_push_payload(script, &mut pos, op)?;
            if executing { stack.push(data)?; }
            continue;
        }
        if push_only { return Err(EvalError::UnlockNotPushOnly); }
        match op {
            OP_IF => {
                if if_len >= MAX_IF_DEPTH { return Err(EvalError::InvalidConditional); }
                let cond = if executing { cast_to_bool(stack.pop()?.as_slice()) } else { false };
                if_stack[if_len] = (executing && cond, false); if_len += 1;
                continue;
            }
            OP_ELSE => {
                if if_len == 0 || if_stack[if_len - 1].1 { return Err(EvalError::InvalidConditional); }
                let parent_exec = if_stack[..if_len - 1].iter().all(|&(b, _)| b);
                if_stack[if_len - 1] = (parent_exec && !if_stack[if_len - 1].0, true);
                continue;
            }
            OP_ENDIF => {
                if if_len == 0 { return Err(EvalError::InvalidConditional); }
                if_len -= 1; continue;
            }
            _ => {}
        }
        if !executing { continue; }
        exec_active_opcode(op, stack, tx)?;
    }
    if if_len != 0 { return Err(EvalError::InvalidConditional); }
    Ok(())
}

fn pop_idx(stack: &mut Stack, len: usize) -> Result<usize, EvalError> {
    let n = stack.pop_num()?;
    if n < 0 { return Err(EvalError::InvalidIndex); }
    let idx = usize::try_from(n).map_err(|_| EvalError::InvalidIndex)?;
    if idx >= len { return Err(EvalError::InvalidIndex); }
    Ok(idx)
}

fn exec_active_opcode(op: u8, stack: &mut Stack, tx: &EvalTxContext<'_>) -> Result<(), EvalError> {
    match op {
        OP_VERIFY => if !cast_to_bool(stack.pop()?.as_slice()) { return Err(EvalError::VerifyFailed); },
        OP_DROP => { stack.pop()?; }
        OP_DUP => { let top = *stack.peek(0)?; stack.push(top.as_slice())?; }
        OP_NIP => { let top = stack.pop()?; stack.pop()?; stack.push(top.as_slice())?; }
        OP_SWAP => { let (b, a) = (stack.pop()?, stack.pop()?); stack.push(b.as_slice())?; stack.push(a.as_slice())?; }
        OP_TUCK => { let (b, a) = (stack.pop()?, stack.pop()?); stack.push(b.as_slice())?; stack.push(a.as_slice())?; stack.push(b.as_slice())?; }
        OP_ROT => { let (c, b, a) = (stack.pop()?, stack.pop()?, stack.pop()?); stack.push(b.as_slice())?; stack.push(c.as_slice())?; stack.push(a.as_slice())?; }
        OP_EQUAL | OP_EQUALVERIFY => {
            let (b, a) = (stack.pop()?, stack.pop()?);
            let eq = a.as_slice() == b.as_slice();
            if op == OP_EQUALVERIFY { if !eq { return Err(EvalError::EqualVerifyFailed); } } else { stack.push_bool(eq)?; }
        }
        OP_CAT => {
            let (b, a) = (stack.pop()?, stack.pop()?);
            let total = a.as_slice().len().checked_add(b.as_slice().len()).ok_or(EvalError::ItemTooLarge)?;
            if total > MAX_STACK_ITEM_BYTES { return Err(EvalError::ItemTooLarge); }
            let mut buf = [0u8; MAX_STACK_ITEM_BYTES];
            buf[..a.as_slice().len()].copy_from_slice(a.as_slice());
            buf[a.as_slice().len()..total].copy_from_slice(b.as_slice());
            stack.push(&buf[..total])?;
        }
        OP_SPLIT => {
            let n = stack.pop_num()?;
            let a = stack.pop()?;
            if n < 0 { return Err(EvalError::SplitOutOfBounds); }
            let idx = usize::try_from(n).map_err(|_| EvalError::SplitOutOfBounds)?;
            if idx > a.as_slice().len() { return Err(EvalError::SplitOutOfBounds); }
            stack.push(&a.as_slice()[..idx])?; stack.push(&a.as_slice()[idx..])?;
        }
        OP_BIN2NUM => {
            let a = stack.pop()?;
            let mut tmp = [0u8; MAX_STACK_ITEM_BYTES];
            let n = minimally_encode_bytes(a.as_slice(), &mut tmp)?;
            let _ = decode_script_num(&tmp[..n])?;
            stack.push(&tmp[..n])?;
        }
        OP_NUM2BIN => {
            let sz_n = stack.pop_num()?;
            if sz_n < 0 { return Err(EvalError::ItemTooLarge); }
            let sz = usize::try_from(sz_n).map_err(|_| EvalError::ItemTooLarge)?;
            if sz > MAX_STACK_ITEM_BYTES { return Err(EvalError::ItemTooLarge); }
            let a = stack.pop()?;
            let mut tmp = [0u8; MAX_STACK_ITEM_BYTES];
            let min_len = minimally_encode_bytes(a.as_slice(), &mut tmp)?;
            if min_len > sz { return Err(EvalError::ItemTooLarge); }
            if min_len == 0 { stack.push(&[0u8; MAX_STACK_ITEM_BYTES][..sz])?; } else {
                let sign = tmp[min_len - 1] & 0x80;
                if sign != 0 && sz > min_len { tmp[min_len - 1] &= 0x7f; tmp[sz - 1] = sign; }
                stack.push(&tmp[..sz])?;
            }
        }
        OP_ADD | OP_SUB | OP_LESSTHAN | OP_LESSTHANOREQUAL | OP_NUMEQUAL | OP_NUMEQUALVERIFY => {
            let (b, a) = (stack.pop_num()?, stack.pop_num()?);
            match op {
                OP_ADD => {
                    let r = i128::from(a) + i128::from(b);
                    if r > i128::from(i64::MAX) || r < -i128::from(i64::MAX) { return Err(EvalError::IntegerOverflow); }
                    stack.push_num(r as i64)?;
                }
                OP_SUB => {
                    let r = i128::from(a) - i128::from(b);
                    if r > i128::from(i64::MAX) || r < -i128::from(i64::MAX) { return Err(EvalError::IntegerOverflow); }
                    stack.push_num(r as i64)?;
                }
                OP_LESSTHAN => stack.push_bool(a < b)?,
                OP_LESSTHANOREQUAL => stack.push_bool(a <= b)?,
                OP_NUMEQUAL => stack.push_bool(a == b)?,
                _ => if a != b { return Err(EvalError::NumEqualVerifyFailed); },
            }
        }
        OP_SHA256 => { let a = stack.pop()?; stack.push(Sha256::digest(a.as_slice()).as_slice())?; }
        OP_HASH256 => { let a = stack.pop()?; let d1 = Sha256::digest(a.as_slice()); stack.push(Sha256::digest(d1).as_slice())?; }
        OP_CHECKDATASIG | OP_CHECKDATASIGVERIFY => {
            let (pk, msg, sig) = (stack.pop()?, stack.pop()?, stack.pop()?);
            let ok = verify_datasig(sig.as_slice(), msg.as_slice(), pk.as_slice())?;
            if op == OP_CHECKDATASIGVERIFY { if !ok { return Err(EvalError::CheckDataSigFailed); } } else { stack.push_bool(ok)?; }
        }
        OP_INPUTINDEX => stack.push_num(i64::try_from(tx.input_index).map_err(|_| EvalError::InvalidIndex)?)?,
        OP_TXOUTPUTCOUNT => stack.push_num(i64::try_from(tx.outputs.len()).map_err(|_| EvalError::InvalidIndex)?)?,
        OP_UTXOVALUE => { let i = pop_idx(stack, tx.inputs.len())?; stack.push_num(i64::try_from(tx.inputs[i].value).map_err(|_| EvalError::IntegerOverflow)?)?; }
        OP_UTXOBYTECODE => { let i = pop_idx(stack, tx.inputs.len())?; stack.push(tx.inputs[i].bytecode)?; }
        OP_UTXOTOKENCATEGORY => { let i = pop_idx(stack, tx.inputs.len())?; stack.push_token_category(tx.inputs[i].token_category, tx.inputs[i].token_capability)?; }
        OP_UTXOTOKENCOMMITMENT => { let i = pop_idx(stack, tx.inputs.len())?; stack.push(tx.inputs[i].token_commitment)?; }
        OP_UTXOTOKENAMOUNT => { let i = pop_idx(stack, tx.inputs.len())?; stack.push_num(i64::try_from(tx.inputs[i].token_amount).map_err(|_| EvalError::IntegerOverflow)?)?; }
        OP_OUTPUTVALUE => { let i = pop_idx(stack, tx.outputs.len())?; stack.push_num(i64::try_from(tx.outputs[i].value).map_err(|_| EvalError::IntegerOverflow)?)?; }
        OP_OUTPUTBYTECODE => { let i = pop_idx(stack, tx.outputs.len())?; stack.push(tx.outputs[i].bytecode)?; }
        OP_OUTPUTTOKENCATEGORY => { let i = pop_idx(stack, tx.outputs.len())?; stack.push_token_category(tx.outputs[i].token_category, tx.outputs[i].token_capability)?; }
        OP_OUTPUTTOKENCOMMITMENT => { let i = pop_idx(stack, tx.outputs.len())?; stack.push(tx.outputs[i].token_commitment)?; }
        OP_OUTPUTTOKENAMOUNT => { let i = pop_idx(stack, tx.outputs.len())?; stack.push_num(i64::try_from(tx.outputs[i].token_amount).map_err(|_| EvalError::IntegerOverflow)?)?; }
        _ => return Err(EvalError::InvalidOpcode(op)),
    }
    Ok(())
}

/// Executes `unlocking_script` (push-only) followed by `locking_script` under `tx`.
pub fn eval_cashvm(unlocking_script: &[u8], locking_script: &[u8], tx: &EvalTxContext<'_>) -> Result<(), EvalError> {
    if tx.input_index >= tx.inputs.len() { return Err(EvalError::InvalidIndex); }
    let mut stack = Stack::new();
    exec_script(unlocking_script, &mut stack, tx, true)?;
    exec_script(locking_script, &mut stack, tx, false)?;
    if stack.len == 0 { return Err(EvalError::EmptyFinalStack); }
    if stack.len != 1 { return Err(EvalError::CleanStackViolation); }
    if !cast_to_bool(stack.pop()?.as_slice()) { return Err(EvalError::ScriptReturnedFalse); }
    Ok(())
}

#[cfg(test)]
#[path = "cashvm_eval_tests.rs"]
mod tests;
