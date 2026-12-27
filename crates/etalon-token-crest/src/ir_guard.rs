// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Static `#![no_std]` prism IR guards: bounded-loop proof, kill elimination, call-graph cycle
//! detection, op-budget cap, and sound pure-integer Q24 per-component Lipschitz `K <= 1.0` check.

use crate::CrestWgslError;
use prism::{
    Arena, BinaryOperator as BO, Block, Expression as E, Function, Handle, Literal as L,
    LocalVariable, MathFunction as MF, Module, ScalarKind, ShaderStage, Statement as S,
    TypeInner, UnaryOperator as UO,
};

pub const MAX_IR_FUNCTIONS: usize = 64;
pub const MAX_EXPANDED_IR_OPS: u32 = 16_384;
pub const MAX_IR_CALL_DEPTH: u8 = 8;
pub const MAX_SPHERE_TRACE_STEPS: u32 = 128;
const Q24_ONE: u64 = 1u64 << 24;
const MAX_LIP_EXPR_DEPTH: u8 = 48;
const MAX_LOCAL_VARS: usize = 64;

#[derive(Copy, Clone, Debug)]
struct CompLip { axes: [u64; 4], iso: u64, axis_mask: u8, const_val: Option<(bool, u64, u64)> }

impl CompLip {
    const ZERO: Self = Self { axes: [0; 4], iso: 0, axis_mask: 0, const_val: Some((false, 0, 0)) };
    const BOOL_CONST: Self = Self { axes: [0; 4], iso: 0, axis_mask: 0, const_val: None };
    #[inline] fn norm_q24(self) -> u64 {
        let mut sq = 0u128;
        for &a in &self.axes { let v = u128::from(a); sq = sq.saturating_add(v.saturating_mul(v)); }
        isqrt_ceil_u128(sq).saturating_add(self.iso)
    }
    #[inline] fn combine_add(self, r: Self) -> Self {
        Self {
            axes: [self.axes[0].saturating_add(r.axes[0]), self.axes[1].saturating_add(r.axes[1]),
                   self.axes[2].saturating_add(r.axes[2]), self.axes[3].saturating_add(r.axes[3])],
            iso: self.iso.saturating_add(r.iso), axis_mask: self.axis_mask | r.axis_mask, const_val: None,
        }
    }
    #[inline] fn scale_ceil_q24(self, fc: u64) -> Self {
        let sc = |v: u64| mul_div_ceil_u64(v, fc, Q24_ONE);
        Self {
            axes: [sc(self.axes[0]), sc(self.axes[1]), sc(self.axes[2]), sc(self.axes[3])],
            iso: sc(self.iso), axis_mask: if fc == 0 { 0 } else { self.axis_mask },
            const_val: self.const_val.map(|(n, lo, hi)| (n, mul_div_floor_u64(lo, fc, Q24_ONE), sc(hi))),
        }
    }
    #[inline] fn max_lip(a: Self, b: Self) -> Self {
        Self { axes: [0; 4], iso: a.norm_q24().max(b.norm_q24()), axis_mask: a.axis_mask | b.axis_mask, const_val: None }
    }
}

#[derive(Copy, Clone, Debug)]
struct VecLip { comps: [CompLip; 4], len: u8 }

impl VecLip {
    #[inline] fn scalar(c: CompLip) -> Self { Self { comps: [c, CompLip::ZERO, CompLip::ZERO, CompLip::ZERO], len: 1 } }
    #[inline] fn norm_q24(&self) -> u64 {
        let n = self.len as usize;
        if n == 1 { return self.comps[0].norm_q24(); }
        let (mut seen, mut disjoint, mut max_c, mut sq) = (0u8, true, 0u64, 0u128);
        for &c in &self.comps[..n] {
            let k = c.norm_q24();
            if c.iso != 0 || c.axis_mask == 0xFF || (seen & c.axis_mask) != 0 { disjoint = false; }
            seen |= c.axis_mask; if k > max_c { max_c = k; }
            sq = sq.saturating_add(u128::from(k).saturating_mul(u128::from(k)));
        }
        if disjoint { max_c } else { isqrt_ceil_u128(sq) }
    }
    #[inline] fn union_mask(&self) -> u8 {
        let mut m = 0u8; for c in &self.comps[..self.len as usize] { m |= c.axis_mask; } m
    }
}

#[inline] fn mul_div_ceil_u64(a: u64, b: u64, d: u64) -> u64 {
    let (p, dd) = (u128::from(a).saturating_mul(u128::from(b)), u128::from(d));
    (p / dd + u128::from(p % dd != 0)).min(u128::from(u64::MAX)) as u64
}
#[inline] fn mul_div_floor_u64(a: u64, b: u64, d: u64) -> u64 {
    (u128::from(a).saturating_mul(u128::from(b)) / u128::from(d)).min(u128::from(u64::MAX)) as u64
}
#[inline] fn isqrt_ceil_u128(n: u128) -> u64 {
    if n == 0 { return 0; }
    let mut x = 1u128 << ((128 - n.leading_zeros() + 1) / 2).min(63);
    if x.saturating_mul(x) < n { x = u64::MAX as u128; }
    loop { let y = (x.saturating_add(n / x)) >> 1; if y >= x { break; } x = y; }
    (if x.saturating_mul(x) < n { x.saturating_add(1) } else { x }).min(u128::from(u64::MAX)) as u64
}

fn bits_q24(neg: bool, er: u32, emax: u32, sbias: i32, mlsh: i32, frac: u64, imp: u64) -> Option<(bool, u64, u64)> {
    if er == emax { return None; }
    if er == 0 { return Some(if frac == 0 { (false, 0, 0) } else { (neg, 0, 1) }); }
    let (shift, mant) = ((er as i32) - sbias, frac | imp);
    if shift >= 0 {
        if shift >= mlsh { return Some((neg, u64::MAX, u64::MAX)); }
        let v = mant.checked_shl(shift as u32).unwrap_or(u64::MAX); Some((neg, v, v))
    } else {
        let rsh = (-shift) as u32;
        if rsh >= 64 { return Some((neg, 0, 1)); }
        let fl = mant >> rsh;
        Some((neg, fl, fl.saturating_add(u64::from((mant & ((1u64 << rsh) - 1)) != 0))))
    }
}

fn lit_q24(lit: &L) -> Option<(bool, u64, u64)> {
    match lit {
        L::F32(v) => { let b = v.to_bits(); bits_q24((b >> 31) != 0, (b >> 23) & 0xFF, 0xFF, 126, 40, u64::from(b & 0x007F_FFFF), 0x0080_0000) }
        L::F64(v) => { let b = v.to_bits(); bits_q24((b >> 63) != 0, ((b >> 52) & 0x7FF) as u32, 0x7FF, 1051, 12, b & 0x000F_FFFF_FFFF_FFFF, 0x0010_0000_0000_0000) }
        L::AbstractFloat(v) => { let b = v.to_bits(); bits_q24((b >> 63) != 0, ((b >> 52) & 0x7FF) as u32, 0x7FF, 1051, 12, b & 0x000F_FFFF_FFFF_FFFF, 0x0010_0000_0000_0000) }
        L::U32(v) => { let s = u64::from(*v).saturating_mul(Q24_ONE); Some((false, s, s)) }
        L::I32(v) => { let s = u64::from(v.unsigned_abs()).saturating_mul(Q24_ONE); Some((*v < 0, s, s)) }
        L::AbstractInt(v) => { let s = v.unsigned_abs().min(u64::MAX / Q24_ONE).saturating_mul(Q24_ONE); Some((*v < 0, s, s)) }
        _ => None,
    }
}

fn u32_const(m: &Module, f: &Function, h: Handle<E>) -> Option<u32> {
    let ev = |e: &E| match e {
        E::Literal(L::U32(v)) => Some(*v),
        E::Literal(L::AbstractInt(v)) if *v >= 0 => u32::try_from(*v).ok(),
        E::ZeroValue(_) => Some(0),
        _ => None,
    };
    match &f.expressions[h] { E::Constant(ch) => ev(&m.global_expressions[m.constants[*ch].init]), o => ev(o) }
}
fn is_lv_ptr(f: &Function, p: Handle<E>, lv: Handle<LocalVariable>) -> bool { matches!(f.expressions[p], E::LocalVariable(h) if h == lv) }
fn is_lv_load(f: &Function, h: Handle<E>, lv: Handle<LocalVariable>) -> bool { matches!(&f.expressions[h], E::Load { pointer } if is_lv_ptr(f, *pointer, lv)) }

fn check_loop_body(f: &Function, stmts: &[S], lv: Handle<LocalVariable>) -> Result<(), CrestWgslError> {
    for stmt in stmts {
        match stmt {
            S::Loop { .. } | S::Continue => return Err(CrestWgslError::LoopDetectedInIr),
            S::Kill => return Err(CrestWgslError::ForbiddenKeyword),
            S::Store { pointer, .. } if is_lv_ptr(f, *pointer, lv) => return Err(CrestWgslError::LoopDetectedInIr),
            S::Call { arguments, .. } if arguments.iter().any(|&a| is_lv_ptr(f, a, lv)) => return Err(CrestWgslError::LoopDetectedInIr),
            S::Block(b) => check_loop_body(f, b, lv)?,
            S::If { accept, reject, .. } => { check_loop_body(f, accept, lv)?; check_loop_body(f, reject, lv)?; }
            S::Switch { cases, .. } => { for c in cases { check_loop_body(f, &c.body, lv)?; } }
            _ => {}
        }
    }
    Ok(())
}

fn verify_bounded_for(m: &Module, f: &Function, body: &Block, cont: &Block, break_if: Option<Handle<E>>, lv_st: &[u8; MAX_LOCAL_VARS]) -> Result<(Handle<LocalVariable>, u32), CrestWgslError> {
    if break_if.is_some() { return Err(CrestWgslError::LoopDetectedInIr); }
    let gi = body.iter().position(|s| !matches!(s, S::Emit(_))).ok_or(CrestWgslError::LoopDetectedInIr)?;
    let S::If { condition, accept, reject } = &body[gi] else { return Err(CrestWgslError::LoopDetectedInIr); };
    if accept.iter().any(|s| !matches!(s, S::Emit(_))) { return Err(CrestWgslError::LoopDetectedInIr); }
    let mut brk = false;
    for s in reject.iter() { match s { S::Emit(_) => {}, S::Break if !brk => brk = true, _ => return Err(CrestWgslError::LoopDetectedInIr) } }
    if !brk { return Err(CrestWgslError::LoopDetectedInIr); }
    let E::Binary { op: BO::Less, left, right } = &f.expressions[*condition] else { return Err(CrestWgslError::LoopDetectedInIr); };
    let E::Load { pointer } = &f.expressions[*left] else { return Err(CrestWgslError::LoopDetectedInIr); };
    let E::LocalVariable(lv) = f.expressions[*pointer] else { return Err(CrestWgslError::LoopDetectedInIr); };
    let bound = u32_const(m, f, *right).filter(|&b| b > 0 && b <= MAX_SPHERE_TRACE_STEPS).ok_or(CrestWgslError::LoopDetectedInIr)?;
    let li = lv.index();
    let init_ok = li < MAX_LOCAL_VARS && match lv_st[li] { 1 => true, 0 => f.local_variables[lv].init.and_then(|e| u32_const(m, f, e)) == Some(0), _ => false };
    if !init_ok { return Err(CrestWgslError::LoopDetectedInIr); }
    let mut stepped = false;
    for stmt in cont.iter() {
        match stmt {
            S::Emit(_) => {}
            S::Store { pointer, value } if !stepped && is_lv_ptr(f, *pointer, lv) => {
                let ok = matches!(&f.expressions[*value], E::Binary { op: BO::Add, left, right }
                    if (is_lv_load(f, *left, lv) && u32_const(m, f, *right) == Some(1))
                    || (is_lv_load(f, *right, lv) && u32_const(m, f, *left) == Some(1)));
                if !ok { return Err(CrestWgslError::LoopDetectedInIr); }
                stepped = true;
            }
            _ => return Err(CrestWgslError::LoopDetectedInIr),
        }
    }
    if !stepped { return Err(CrestWgslError::LoopDetectedInIr); }
    check_loop_body(f, &body[gi + 1..], lv)?;
    Ok((lv, bound))
}

#[allow(clippy::too_many_arguments)]
fn inspect_block(
    m: &Module, f: &Function, block: &Block, color: &mut [u8; MAX_IR_FUNCTIONS], memo: &mut [u32; MAX_IR_FUNCTIONS],
    depth: u8, allow_loop: bool, in_loop: bool, lv_st: &mut [u8; MAX_LOCAL_VARS], in_loop_fn: &mut [bool; MAX_IR_FUNCTIONS],
) -> Result<u32, CrestWgslError> {
    let mut ops = 0u32;
    let over = CrestWgslError::ExpandedOpBudgetExceeded;
    for stmt in block.iter() {
        ops = ops.checked_add(1).ok_or(over)?;
        match stmt {
            S::Continue => return Err(CrestWgslError::LoopDetectedInIr),
            S::Kill => return Err(CrestWgslError::ForbiddenKeyword),
            S::Store { pointer, value } => {
                if let E::LocalVariable(lv) = f.expressions[*pointer] {
                    if lv.index() < MAX_LOCAL_VARS { lv_st[lv.index()] = if u32_const(m, f, *value) == Some(0) { 1 } else { 2 }; }
                }
            }
            S::Call { function, .. } => {
                if in_loop && function.index() < MAX_IR_FUNCTIONS { in_loop_fn[function.index()] = true; }
                ops = ops.checked_add(eval_fn_ops(m, *function, color, memo, depth, in_loop_fn)?).ok_or(over)?;
            }
            S::Loop { body, continuing, break_if } => {
                if !allow_loop || in_loop { return Err(CrestWgslError::LoopDetectedInIr); }
                let (lv, bound) = verify_bounded_for(m, f, body, continuing, *break_if, lv_st)?;
                if lv.index() < MAX_LOCAL_VARS { lv_st[lv.index()] = 2; }
                let mut inner = *lv_st;
                let bo = inspect_block(m, f, body, color, memo, depth, false, true, &mut inner, in_loop_fn)?;
                let co = inspect_block(m, f, continuing, color, memo, depth, false, true, &mut inner, in_loop_fn)?;
                ops = ops.checked_add(bo.checked_add(co).and_then(|s| s.checked_mul(bound)).ok_or(over)?).ok_or(over)?;
            }
            S::Block(b) => ops = ops.checked_add(inspect_block(m, f, b, color, memo, depth, allow_loop, in_loop, lv_st, in_loop_fn)?).ok_or(over)?,
            S::If { accept, reject, .. } => {
                let (mut a_lv, mut r_lv) = (*lv_st, *lv_st);
                let ao = inspect_block(m, f, accept, color, memo, depth, allow_loop, in_loop, &mut a_lv, in_loop_fn)?;
                let ro = inspect_block(m, f, reject, color, memo, depth, allow_loop, in_loop, &mut r_lv, in_loop_fn)?;
                ops = ops.checked_add(ao).and_then(|x| x.checked_add(ro)).ok_or(over)?;
            }
            S::Switch { cases, .. } => {
                for c in cases {
                    let mut c_lv = *lv_st;
                    ops = ops.checked_add(inspect_block(m, f, &c.body, color, memo, depth, allow_loop, in_loop, &mut c_lv, in_loop_fn)?).ok_or(over)?;
                }
            }
            _ => {}
        }
        if ops > MAX_EXPANDED_IR_OPS { return Err(over); }
    }
    Ok(ops)
}

fn eval_fn_ops(m: &Module, h: Handle<Function>, color: &mut [u8; MAX_IR_FUNCTIONS], memo: &mut [u32; MAX_IR_FUNCTIONS], depth: u8, in_loop_fn: &mut [bool; MAX_IR_FUNCTIONS]) -> Result<u32, CrestWgslError> {
    let idx = h.index();
    if idx >= MAX_IR_FUNCTIONS { return Err(CrestWgslError::TooManyFunctions); }
    if color[idx] == 1 { return Err(CrestWgslError::CallGraphCycleOrRecursion); }
    if depth > MAX_IR_CALL_DEPTH { return Err(CrestWgslError::CallDepthExceeded); }
    if color[idx] == 2 { return Ok(memo[idx]); }
    color[idx] = 1;
    let f = &m.functions[h];
    let mut lv_st = [0u8; MAX_LOCAL_VARS];
    let bo = inspect_block(m, f, &f.body, color, memo, depth + 1, false, false, &mut lv_st, in_loop_fn)?;
    let total = bo.checked_add(f.expressions.len() as u32).ok_or(CrestWgslError::ExpandedOpBudgetExceeded)?;
    if total > MAX_EXPANDED_IR_OPS { return Err(CrestWgslError::ExpandedOpBudgetExceeded); }
    color[idx] = 2; memo[idx] = total; Ok(total)
}

fn mark_reachable(m: &Module, block: &Block, reached: &mut [bool; MAX_IR_FUNCTIONS]) {
    for stmt in block.iter() {
        match stmt {
            S::Call { function, .. } => {
                let i = function.index();
                if i < MAX_IR_FUNCTIONS && !reached[i] { reached[i] = true; mark_reachable(m, &m.functions[*function].body, reached); }
            }
            S::Block(b) => mark_reachable(m, b, reached),
            S::If { accept, reject, .. } => { mark_reachable(m, accept, reached); mark_reachable(m, reject, reached); }
            S::Loop { body, continuing, .. } => { mark_reachable(m, body, reached); mark_reachable(m, continuing, reached); }
            S::Switch { cases, .. } => { for c in cases { mark_reachable(m, &c.body, reached); } }
            _ => {}
        }
    }
}

fn eval_lip(m: &Module, func: Option<&Function>, arena: &Arena<E>, h: Handle<E>, depth: u8) -> Result<VecLip, CrestWgslError> {
    if depth > MAX_LIP_EXPR_DEPTH { return Err(CrestWgslError::ExpandedOpBudgetExceeded); }
    let unsup = CrestWgslError::UnsupportedSdfExpression;
    let lip_err = CrestWgslError::LipschitzBoundExceeded;
    let sub = |eh| eval_lip(m, func, arena, eh, depth + 1);
    match &arena[h] {
        E::Literal(L::Bool(_)) => Ok(VecLip::scalar(CompLip::BOOL_CONST)),
        E::Literal(lit) => Ok(VecLip::scalar(CompLip { axes: [0; 4], iso: 0, axis_mask: 0, const_val: Some(lit_q24(lit).ok_or(unsup)?) })),
        E::Constant(ch) => eval_lip(m, None, &m.global_expressions, m.constants[*ch].init, depth + 1),
        E::ZeroValue(ty) => match m.types[*ty].inner {
            TypeInner::Scalar(_) => Ok(VecLip::scalar(CompLip::ZERO)),
            TypeInner::Vector { size, .. } => Ok(VecLip { comps: [CompLip::ZERO; 4], len: size as u8 }),
            _ => Err(unsup),
        },
        E::FunctionArgument(ai) => {
            let ty = func.ok_or(unsup)?.arguments.get(*ai as usize).ok_or(unsup)?.ty;
            match m.types[ty].inner {
                TypeInner::Vector { size, scalar } if scalar.kind == ScalarKind::Float => {
                    let mut comps = [CompLip::ZERO; 4];
                    for (c, slot) in comps.iter_mut().enumerate().take(size as usize) {
                        *slot = if *ai == 0 { let mut ax = [0u64; 4]; ax[c] = Q24_ONE; CompLip { axes: ax, iso: 0, axis_mask: 1u8 << c, const_val: None } }
                        else { CompLip { axes: [0; 4], iso: Q24_ONE, axis_mask: 0xFF, const_val: None } };
                    }
                    Ok(VecLip { comps, len: size as u8 })
                }
                TypeInner::Scalar(scalar) if scalar.kind == ScalarKind::Float => Ok(VecLip::scalar(
                    if *ai == 0 { CompLip { axes: [Q24_ONE, 0, 0, 0], iso: 0, axis_mask: 1, const_val: None } }
                    else { CompLip { axes: [0; 4], iso: Q24_ONE, axis_mask: 0xFF, const_val: None } }
                )),
                _ => Err(unsup),
            }
        }
        E::Compose { ty, components } => {
            if !matches!(m.types[*ty].inner, TypeInner::Vector { .. }) { return Err(unsup); }
            let (mut comps, mut pos) = ([CompLip::ZERO; 4], 0usize);
            for &ch in components {
                let cv = sub(ch)?;
                for i in 0..cv.len as usize { if pos >= 4 { return Err(unsup); } comps[pos] = cv.comps[i]; pos += 1; }
            }
            Ok(VecLip { comps, len: pos as u8 })
        }
        E::Splat { size, value } => {
            let v = sub(*value)?; if v.len != 1 { return Err(unsup); }
            let (n, base) = (*size as u8, v.comps[0]);
            if base.const_val.is_some() { return Ok(VecLip { comps: [base; 4], len: n }); }
            let k = u128::from(base.norm_q24());
            Ok(VecLip { comps: [CompLip { axes: [0; 4], iso: isqrt_ceil_u128(u128::from(n).saturating_mul(k.saturating_mul(k))), axis_mask: base.axis_mask, const_val: None }; 4], len: n })
        }
        E::AccessIndex { base, index } => {
            let b = sub(*base)?; if (*index as usize) >= b.len as usize { return Err(unsup); }
            Ok(VecLip::scalar(b.comps[*index as usize]))
        }
        E::Swizzle { size, vector, pattern } => {
            let (v, n) = (sub(*vector)?, *size as usize);
            let (mut comps, mut seen, mut dup, mut sq) = ([CompLip::ZERO; 4], 0u8, false, 0u128);
            for i in 0..n {
                let ci = pattern[i] as usize; if ci >= v.len as usize { return Err(unsup); }
                if (seen & (1u8 << ci)) != 0 { dup = true; } seen |= 1u8 << ci;
                comps[i] = v.comps[ci]; let k = u128::from(comps[i].norm_q24()); sq = sq.saturating_add(k.saturating_mul(k));
            }
            if dup {
                let mut mask = 0u8; for c in &comps[..n] { mask |= c.axis_mask; }
                comps = [CompLip { axes: [0; 4], iso: isqrt_ceil_u128(sq), axis_mask: mask, const_val: None }; 4];
            }
            Ok(VecLip { comps, len: n as u8 })
        }
        E::Select { condition, accept, reject } => {
            if sub(*condition)?.norm_q24() != 0 { return Err(lip_err); }
            let (a, r) = (sub(*accept)?, sub(*reject)?); if a.len != r.len { return Err(unsup); }
            let mut comps = [CompLip::ZERO; 4];
            for (i, slot) in comps.iter_mut().enumerate().take(a.len as usize) { *slot = CompLip::max_lip(a.comps[i], r.comps[i]); }
            Ok(VecLip { comps, len: a.len })
        }
        E::Unary { op, expr } => {
            let mut v = sub(*expr)?;
            match op {
                UO::Negate => { for c in &mut v.comps[..v.len as usize] { c.const_val = c.const_val.map(|(n, lo, hi)| (!n, lo, hi)); } Ok(v) }
                UO::LogicalNot if v.norm_q24() == 0 => Ok(VecLip::scalar(CompLip::BOOL_CONST)),
                _ => Err(unsup),
            }
        }
        E::Binary { op, left, right } => {
            let (l, r) = (sub(*left)?, sub(*right)?); let n = l.len.max(r.len);
            if l.len != r.len && l.len != 1 && r.len != 1 { return Err(unsup); }
            let mut comps = [CompLip::ZERO; 4];
            let lane = |v: &VecLip, i: usize| v.comps[if v.len == 1 { 0 } else { i }];
            match op {
                BO::Add | BO::Subtract => { for (i, s) in comps.iter_mut().enumerate().take(n as usize) { *s = lane(&l, i).combine_add(lane(&r, i)); } Ok(VecLip { comps, len: n }) }
                BO::Multiply => {
                    for (i, s) in comps.iter_mut().enumerate().take(n as usize) {
                        *s = match (lane(&l, i).const_val, lane(&r, i).const_val) {
                            (Some((_, _, c)), _) => lane(&r, i).scale_ceil_q24(c),
                            (_, Some((_, _, c))) => lane(&l, i).scale_ceil_q24(c),
                            _ => return Err(lip_err),
                        };
                    }
                    Ok(VecLip { comps, len: n })
                }
                BO::Divide => {
                    for (i, s) in comps.iter_mut().enumerate().take(n as usize) {
                        let Some((_, lo, _)) = lane(&r, i).const_val.filter(|v| v.1 > 0) else { return Err(lip_err); };
                        let (num, d) = (u128::from(Q24_ONE) * u128::from(Q24_ONE), u128::from(lo));
                        *s = lane(&l, i).scale_ceil_q24((num / d + u128::from(num % d != 0)).min(u128::from(u64::MAX)) as u64);
                    }
                    Ok(VecLip { comps, len: n })
                }
                BO::Equal | BO::NotEqual | BO::Less | BO::LessEqual | BO::Greater | BO::GreaterEqual | BO::LogicalAnd | BO::LogicalOr => {
                    if l.norm_q24() != 0 || r.norm_q24() != 0 { return Err(lip_err); } Ok(VecLip::scalar(CompLip::BOOL_CONST))
                }
                _ => Err(unsup),
            }
        }
        E::Math { fun, arg, arg1, arg2, .. } => {
            let mut a = sub(*arg)?;
            let lane = |v: &VecLip, i: usize| v.comps[if v.len == 1 { 0 } else { i }];
            match fun {
                MF::Abs | MF::Sin | MF::Cos | MF::Saturate => {
                    for c in &mut a.comps[..a.len as usize] {
                        c.const_val = match (fun, c.const_val) {
                            (MF::Abs, Some((_, lo, hi))) => Some((false, lo, hi)),
                            (MF::Saturate, Some((neg, lo, hi))) => Some(if neg { (false, 0, 0) } else { (false, lo.min(Q24_ONE), hi.min(Q24_ONE)) }),
                            (MF::Sin | MF::Cos, Some(_)) => Some((false, 0, Q24_ONE)),
                            _ => None,
                        };
                    }
                    Ok(a)
                }
                MF::Length => Ok(VecLip::scalar(CompLip { axes: [0; 4], iso: a.norm_q24(), axis_mask: a.union_mask(), const_val: None })),
                MF::Distance => {
                    let b = sub(arg1.ok_or(unsup)?)?; if a.len != b.len { return Err(unsup); }
                    let mut diff = [CompLip::ZERO; 4]; for i in 0..a.len as usize { diff[i] = a.comps[i].combine_add(b.comps[i]); }
                    let dv = VecLip { comps: diff, len: a.len };
                    Ok(VecLip::scalar(CompLip { axes: [0; 4], iso: dv.norm_q24(), axis_mask: dv.union_mask(), const_val: None }))
                }
                MF::Min | MF::Max => {
                    let b = sub(arg1.ok_or(unsup)?)?; let n = a.len.max(b.len);
                    let mut comps = [CompLip::ZERO; 4]; for (i, s) in comps.iter_mut().enumerate().take(n as usize) { *s = CompLip::max_lip(lane(&a, i), lane(&b, i)); }
                    Ok(VecLip { comps, len: n })
                }
                MF::Clamp => {
                    let (lo, hi) = (sub(arg1.ok_or(unsup)?)?, sub(arg2.ok_or(unsup)?)?);
                    let mut comps = [CompLip::ZERO; 4];
                    for (i, s) in comps.iter_mut().enumerate().take(a.len as usize) { *s = CompLip::max_lip(CompLip::max_lip(a.comps[i], lane(&lo, i)), lane(&hi, i)); }
                    Ok(VecLip { comps, len: a.len })
                }
                MF::Mix => {
                    let (b, t) = (sub(arg1.ok_or(unsup)?)?, sub(arg2.ok_or(unsup)?)?);
                    if t.norm_q24() != 0 { return Err(lip_err); }
                    let n = a.len.max(b.len); let mut comps = [CompLip::ZERO; 4];
                    for (i, s) in comps.iter_mut().enumerate().take(n as usize) {
                        let (neg, lo, hi) = lane(&t, i).const_val.ok_or(unsup)?;
                        let (wa, wb) = if !neg && hi <= Q24_ONE { (Q24_ONE - lo, hi) } else { (Q24_ONE.saturating_add(hi), hi) };
                        *s = lane(&a, i).scale_ceil_q24(wa).combine_add(lane(&b, i).scale_ceil_q24(wb));
                    }
                    Ok(VecLip { comps, len: n })
                }
                _ => Err(unsup),
            }
        }
        _ => Err(unsup),
    }
}

fn check_sdf_block(m: &Module, f: &Function, block: &Block) -> Result<(), CrestWgslError> {
    for stmt in block.iter() {
        match stmt {
            S::Return { value: Some(v) } if eval_lip(m, Some(f), &f.expressions, *v, 0)?.norm_q24() > Q24_ONE => return Err(CrestWgslError::LipschitzBoundExceeded),
            S::Block(inner) => check_sdf_block(m, f, inner)?,
            S::If { condition, accept, reject } => {
                if eval_lip(m, Some(f), &f.expressions, *condition, 0)?.norm_q24() != 0 { return Err(CrestWgslError::LipschitzBoundExceeded); }
                check_sdf_block(m, f, accept)?; check_sdf_block(m, f, reject)?;
            }
            S::Switch { selector, cases } => {
                if eval_lip(m, Some(f), &f.expressions, *selector, 0)?.norm_q24() != 0 { return Err(CrestWgslError::LipschitzBoundExceeded); }
                for c in cases { check_sdf_block(m, f, &c.body)?; }
            }
            S::Store { .. } => return Err(CrestWgslError::UnsupportedSdfExpression),
            _ => {}
        }
    }
    Ok(())
}

/// Enforces bounded-loop, kill-free, acyclic call-graph, op-budget, and `K <= 1.0` SDF IR invariants.
pub(crate) fn verify_prism_ir_invariants(module: &Module) -> Result<(), CrestWgslError> {
    if module.functions.len() > MAX_IR_FUNCTIONS { return Err(CrestWgslError::TooManyFunctions); }
    for (_, c) in module.constants.iter() {
        if c.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("lipschitz_q8_8")) {
            if let E::Literal(lit) = &module.global_expressions[c.init] {
                if lit_q24(lit).ok_or(CrestWgslError::LipschitzBoundExceeded)?.2 > 256u64 * Q24_ONE {
                    return Err(CrestWgslError::LipschitzBoundExceeded);
                }
            }
        }
    }
    let (mut color, mut memo) = ([0u8; MAX_IR_FUNCTIONS], [0u32; MAX_IR_FUNCTIONS]);
    let (mut in_loop_fn, mut reached_from_fs) = ([false; MAX_IR_FUNCTIONS], [false; MAX_IR_FUNCTIONS]);
    for ep in &module.entry_points {
        if ep.stage == ShaderStage::Fragment { mark_reachable(module, &ep.function.body, &mut reached_from_fs); }
        let mut lv_st = [0u8; MAX_LOCAL_VARS];
        let bo = inspect_block(module, &ep.function, &ep.function.body, &mut color, &mut memo, 1, true, false, &mut lv_st, &mut in_loop_fn)?;
        if bo.checked_add(ep.function.expressions.len() as u32).ok_or(CrestWgslError::ExpandedOpBudgetExceeded)? > MAX_EXPANDED_IR_OPS {
            return Err(CrestWgslError::ExpandedOpBudgetExceeded);
        }
    }
    for (handle, func) in module.functions.iter() {
        eval_fn_ops(module, handle, &mut color, &mut memo, 0, &mut in_loop_fn)?;
        let idx = handle.index();
        let is_sdf = func.name.as_deref().is_some_and(|n| n.starts_with("sdf"));
        let ret_f = func.result.as_ref().is_some_and(|r| matches!(module.types[r.ty].inner, TypeInner::Scalar(s) if s.kind == ScalarKind::Float));
        let takes_fv = func.arguments.iter().any(|a| matches!(module.types[a.ty].inner, TypeInner::Vector { scalar, .. } if scalar.kind == ScalarKind::Float));
        if is_sdf || in_loop_fn[idx] || (ret_f && (reached_from_fs[idx] || takes_fv)) {
            check_sdf_block(module, func, &func.body)?;
        }
    }
    Ok(())
}
