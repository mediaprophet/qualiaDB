// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Lexical WGSL/VibeScript static scanner for `.hmc` sandbox quotas:
//! comment/string stripping with Trojan-Source checks inside comments & strings,
//! WGSL §4.1 line breaks, Unicode XID identifiers, parenthesized `for`-mutation
//! checks, iterative cycle detection, and bottom-up DAG worst-case instruction DP.

use crate::sandbox::hmc_limits::{
    check_text, is_wgsl_nl, HmcLoopBound, HmcProgramSummary, MAX_SOURCE_BYTES,
};
use crate::sandbox::scanner_types::{collect_aliases_and_structs, parse_var_decl};
use crate::sandbox::{DcProvHeader, HmcSandboxError};
use crate::unicode_ident::{is_bidi_control, is_xid_continue, is_xid_start};
use std::collections::{BTreeMap, BTreeSet};

const KEYWORDS: &[&str] = &["if", "for", "while", "loop", "switch", "return", "var", "let", "const", "fn"];
const TOP_LEVEL_KEY: &str = "<module>";

#[derive(Clone, Copy)]
pub(crate) struct Tok<'a>(pub(crate) &'a str, pub(crate) usize);

impl Tok<'_> {
    pub(crate) fn is_ident(self) -> bool {
        self.0.chars().next().is_some_and(|c| c == '_' || is_xid_start(c))
    }
    pub(crate) fn is_num(self) -> bool {
        self.0.as_bytes().first().is_some_and(u8::is_ascii_digit)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum IntKind { Abstract, U32, I32 }

#[derive(Default)]
struct FnStats<'a> {
    self_cost: u32,
    calls: Vec<(&'a str, u32)>,
}

/// Statically scan WGSL or VibeScript source, ignoring comments and string literals.
pub fn scan_shader_or_vibe_source(
    source: &str,
    container_id: &str,
    header: DcProvHeader,
) -> Result<HmcProgramSummary, HmcSandboxError> {
    let (summary, _) = scan_shader_or_vibe_source_with_cost(source, container_id, header)?;
    Ok(summary)
}

/// Scan source and return both the summary and exact inter-procedural DAG worst-case cost.
pub(crate) fn scan_shader_or_vibe_source_with_cost(
    source: &str,
    container_id: &str,
    header: DcProvHeader,
) -> Result<(HmcProgramSummary, u32), HmcSandboxError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(HmcSandboxError::SourceTooLarge { bytes: source.len(), limit: MAX_SOURCE_BYTES });
    }
    check_text("container_id", container_id, false)?;
    header.validate()?;
    let tokens = tokenize_sanitized(source)?;
    let (aliases, structs) = collect_aliases_and_structs(&tokens)?;

    let (mut loops, mut buffer_accesses) = (Vec::new(), Vec::new());
    let mut scopes: Vec<(Option<&str>, Option<u32>)> = Vec::new();
    let mut loop_mult_stack: Vec<u32> = vec![1];
    let mut defined_fns: BTreeSet<&str> = BTreeSet::new();
    let mut call_graph: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut fn_stats: BTreeMap<&str, FnStats<'_>> = BTreeMap::new();
    let (mut wg_bytes, mut static_instr, mut max_nest, mut i) = (0u32, 0u32, 0u32, 0usize);
    let (mut pending_fn, mut pending_loop_bound, mut pending_bind): (Option<&str>, Option<u32>, bool) = (None, None, false);

    while i < tokens.len() {
        let tok = tokens[i];
        let cur_fn = scopes.iter().rev().find_map(|(f, _)| *f).unwrap_or(TOP_LEVEL_KEY);
        let cur_mult = *loop_mult_stack.last().unwrap_or(&1);
        match tok.0 {
            "@" => { pending_bind |= tokens.get(i + 1).is_some_and(|t| t.0 == "binding"); i += 1; }
            "fn" => {
                if let Some(name) = tokens.get(i + 1).filter(|t| t.is_ident()).map(|t| t.0) {
                    pending_fn = Some(name);
                    defined_fns.insert(name);
                    call_graph.entry(name).or_default();
                    fn_stats.entry(name).or_default();
                }
                i += 1;
            }
            "{" => {
                let lb = pending_loop_bound.take();
                scopes.push((pending_fn.take(), lb));
                if let Some(b) = lb {
                    let next_mult = cur_mult.checked_mul(b.max(1)).ok_or(HmcSandboxError::InstructionOverflow)?;
                    loop_mult_stack.push(next_mult);
                }
                max_nest = max_nest.max(scopes.iter().filter(|(f, _)| f.is_none()).count() as u32);
                i += 1;
            }
            "}" => {
                let Some((_, lb)) = scopes.pop() else {
                    return Err(inv_src(format!("unmatched `}}` at line {}", tok.1)));
                };
                if lb.is_some() {
                    loop_mult_stack.pop();
                }
                i += 1;
            }
            "loop" | "while" => {
                bump(&mut static_instr)?;
                bump_fn(&mut fn_stats, cur_fn, cur_mult)?;
                loops.push(HmcLoopBound { label: format!("{}_line_{}", tok.0, tok.1), static_bound: None, shape_derived: false });
                i += 1;
            }
            "for" => {
                bump(&mut static_instr)?;
                let (bound, next_i) = parse_for_construct(&tokens, i)?;
                let iter_charge = cur_mult.checked_mul(bound.unwrap_or(1).max(1)).ok_or(HmcSandboxError::InstructionOverflow)?;
                bump_fn(&mut fn_stats, cur_fn, iter_charge)?;
                pending_loop_bound = bound;
                loops.push(HmcLoopBound { label: format!("for_line_{}", tok.1), static_bound: bound, shape_derived: false });
                i = next_i;
            }
            "var" => {
                let (next_i, wg_add, acc) = parse_var_decl(&tokens, i, container_id, pending_bind, &aliases, &structs)?;
                pending_bind = false;
                if let Some(add) = wg_add {
                    wg_bytes = wg_bytes.checked_add(add).ok_or_else(|| HmcSandboxError::WorkgroupOverflow { buffer: format!("var_line_{}", tok.1) })?;
                }
                if let Some(a) = acc { buffer_accesses.push(a); }
                i = next_i;
            }
            ";" | "return" | "break" | "continue" | "discard" | "if" | "=" | "+=" | "-=" | "*=" | "/=" | "%="
            | "&=" | "|=" | "^=" | "<<=" | ">>=" | "+" | "-" | "*" | "/" | "%" | "==" | "!=" | "<" | "<="
            | ">" | ">=" | "&&" | "||" | "&" | "|" | "^" | "<<" | ">>" => {
                bump(&mut static_instr)?;
                bump_fn(&mut fn_stats, cur_fn, cur_mult)?;
                i += 1;
            }
            _ => {
                let is_fn_decl = i > 0 && tokens[i - 1].0 == "fn";
                if tok.is_ident() && !is_fn_decl && !KEYWORDS.contains(&tok.0) && tokens.get(i + 1).is_some_and(|t| t.0 == "(") {
                    bump(&mut static_instr)?;
                    bump_fn(&mut fn_stats, cur_fn, cur_mult)?;
                    let is_method = i > 0 && tokens[i - 1].0 == ".";
                    if !is_method {
                        if cur_fn != TOP_LEVEL_KEY {
                            call_graph.entry(cur_fn).or_default().insert(tok.0);
                        }
                        fn_stats.entry(cur_fn).or_default().calls.push((tok.0, cur_mult));
                    }
                }
                i += 1;
            }
        }
    }
    if !scopes.is_empty() { return Err(inv_src("unterminated `{` block".into())); }
    let topo_order = detect_recursion_and_topo_order(&defined_fns, &call_graph)?;
    let wc_cost = compute_dag_worst_case_cost(&topo_order, &defined_fns, &fn_stats)?.max(static_instr);
    Ok((
        HmcProgramSummary {
            container_id: container_id.to_string(),
            instructions: static_instr,
            worst_case_instructions: Some(wc_cost),
            nesting_depth: max_nest,
            workgroup_bytes: wg_bytes,
            loops,
            buffer_accesses,
            prov_header: header,
        },
        wc_cost,
    ))
}

pub(crate) fn inv_src(detail: String) -> HmcSandboxError { HmcSandboxError::InvalidSource { detail } }
fn bump(c: &mut u32) -> Result<(), HmcSandboxError> { *c = c.checked_add(1).ok_or(HmcSandboxError::InstructionOverflow)?; Ok(()) }

fn bump_fn<'a>(stats: &mut BTreeMap<&'a str, FnStats<'a>>, name: &'a str, mult: u32) -> Result<(), HmcSandboxError> {
    let entry = stats.entry(name).or_default();
    entry.self_cost = entry.self_cost.checked_add(mult).ok_or(HmcSandboxError::InstructionOverflow)?;
    Ok(())
}

fn check_forbidden_char(ch: char, line: usize) -> Result<(), HmcSandboxError> {
    if ch == '\0' || is_bidi_control(ch) {
        return Err(inv_src(format!("forbidden null/bidi control at line {line}")));
    }
    Ok(())
}

fn consume_nl(ch: char, chars: &mut core::iter::Peekable<core::str::CharIndices<'_>>, line: &mut usize) {
    if ch == '\r' && matches!(chars.peek(), Some((_, '\n'))) { chars.next(); }
    *line += 1;
}

fn tokenize_sanitized(src: &str) -> Result<Vec<Tok<'_>>, HmcSandboxError> {
    let (mut chars, mut out, mut line) = (src.char_indices().peekable(), Vec::new(), 1usize);
    while let Some((idx, ch)) = chars.next() {
        check_forbidden_char(ch, line)?;
        if is_wgsl_nl(ch) { consume_nl(ch, &mut chars, &mut line); continue; }
        if ch.is_whitespace() { continue; }
        if ch.is_control() && ch != '\t' { return Err(inv_src(format!("forbidden control char at line {line}"))); }
        let next = chars.peek().map(|&(_, c)| c);
        if ch == '/' && next == Some('/') {
            chars.next();
            while let Some((_, c)) = chars.next() {
                check_forbidden_char(c, line)?;
                if is_wgsl_nl(c) { consume_nl(c, &mut chars, &mut line); break; }
            }
            continue;
        }
        if ch == '/' && next == Some('*') {
            chars.next();
            let mut depth = 1usize;
            while depth > 0 {
                let (_, c) = chars.next().ok_or_else(|| inv_src(format!("unterminated block comment at line {line}")))?;
                check_forbidden_char(c, line)?;
                if is_wgsl_nl(c) { consume_nl(c, &mut chars, &mut line); }
                else if c == '/' && matches!(chars.peek(), Some((_, '*'))) { chars.next(); depth += 1; }
                else if c == '*' && matches!(chars.peek(), Some((_, '/'))) { chars.next(); depth -= 1; }
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            let mut closed = false;
            while let Some((_, c)) = chars.next() {
                check_forbidden_char(c, line)?;
                if c == '\\' {
                    if let Some((_, esc)) = chars.next() {
                        check_forbidden_char(esc, line)?;
                        if is_wgsl_nl(esc) { consume_nl(esc, &mut chars, &mut line); }
                    }
                    continue;
                }
                if is_wgsl_nl(c) { consume_nl(c, &mut chars, &mut line); }
                if c == ch { closed = true; break; }
            }
            if !closed { return Err(inv_src(format!("unterminated string literal at line {line}"))); }
            out.push(Tok("\"\"", line));
            continue;
        }
        if ch == '_' || is_xid_start(ch) || ch.is_ascii_digit() {
            let mut end = idx + ch.len_utf8();
            while let Some(&(nidx, nc)) = chars.peek() {
                if nc == '_' || nc.is_ascii_alphanumeric() || (!ch.is_ascii_digit() && is_xid_continue(nc)) {
                    end = nidx + nc.len_utf8(); chars.next();
                } else { break; }
            }
            out.push(Tok(&src[idx..end], line));
            continue;
        }
        if !ch.is_ascii() { return Err(inv_src(format!("unexpected non-ASCII token `{ch}` at line {line}"))); }
        let rem = &src[idx..];
        let take = ["<<=", ">>=", "..="].iter().find(|op| rem.starts_with(*op))
            .or_else(|| ["<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "++", "--", "==", "!=", "&&", "||", "<<", ">>", ".."].iter().find(|op| rem.starts_with(*op)));
        if let Some(op) = take {
            for _ in 1..op.len() { chars.next(); }
            out.push(Tok(op, line));
        } else { out.push(Tok(&src[idx..idx + 1], line)); }
    }
    Ok(out)
}

pub(crate) fn find_matching(tokens: &[Tok<'_>], open: usize, o: &str, c: &str) -> Result<usize, HmcSandboxError> {
    let mut depth = 0usize;
    for (i, t) in tokens.iter().enumerate().skip(open) {
        if t.0 == o { depth += 1; } else if t.0 == c { depth -= 1; if depth == 0 { return Ok(i); } }
    }
    Err(inv_src(format!("unterminated `{o}` at line {}", tokens[open].1)))
}

pub(crate) fn parse_int_suffixed(s: &str) -> Option<(i128, IntKind)> {
    let (body, kind) = if let Some(b) = s.strip_suffix(['u', 'U']) { (b, IntKind::U32) }
        else if let Some(b) = s.strip_suffix(['i', 'I']) { (b, IntKind::I32) } else { (s, IntKind::Abstract) };
    let clean = body.replace('_', "");
    let v = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X"))
        .map_or_else(|| clean.parse::<i128>().ok(), |h| i128::from_str_radix(h, 16).ok())?;
    Some((v, kind))
}

fn parse_signed(tokens: &[Tok<'_>]) -> Option<(i128, IntKind, usize)> {
    let (neg, t, used) = match tokens {
        [t, ..] if t.is_num() => (false, t, 1),
        [s, t, ..] if s.0 == "-" && t.is_num() => (true, t, 2),
        _ => return None,
    };
    let (mut v, kind) = parse_int_suffixed(t.0)?;
    if neg {
        if matches!(kind, IntKind::U32) { return None; }
        v = v.checked_neg()?;
    }
    Some((v, kind, used))
}

fn parse_for_construct(tokens: &[Tok<'_>], for_idx: usize) -> Result<(Option<u32>, usize), HmcSandboxError> {
    if tokens.get(for_idx + 1).is_some_and(|t| t.0 == "(") {
        let close = find_matching(tokens, for_idx + 1, "(", ")")?;
        let bound = match (parse_wgsl_for_header(&tokens[for_idx + 2..close]), tokens.get(close + 1).map(|t| t.0)) {
            (Some((var, count)), Some("{")) => {
                let be = find_matching(tokens, close + 1, "{", "}")?;
                if body_mutates_or_takes_addr(&tokens[close + 2..be], var) { None } else { Some(count) }
            }
            _ => None,
        };
        Ok((bound, close + 1))
    } else {
        let brace = tokens[for_idx + 1..].iter().position(|t| t.0 == "{").map_or(tokens.len(), |p| for_idx + 1 + p);
        let h = &tokens[for_idx + 1..brace];
        let bound = if h.len() == 5 && h[0].is_ident() && h[1].0 == "in" && brace < tokens.len() {
            let body_end = find_matching(tokens, brace, "{", "}")?;
            if body_mutates_or_takes_addr(&tokens[brace + 1..body_end], h[0].0) { None } else {
                match (parse_int_suffixed(h[2].0), parse_int_suffixed(h[4].0), h[3].0) {
                    (Some((sv, _)), Some((ev, _)), "..") => ev.checked_sub(sv).and_then(count_to_bound),
                    (Some((sv, _)), Some((ev, _)), "..=") => ev.checked_sub(sv).and_then(|d| d.checked_add(1)).and_then(count_to_bound),
                    _ => None,
                }
            }
        } else { None };
        Ok((bound, brace))
    }
}

fn count_to_bound(c: i128) -> Option<u32> { if c <= 0 { Some(0) } else { u32::try_from(c).ok() } }

fn parse_wgsl_for_header<'a>(header: &[Tok<'a>]) -> Option<(&'a str, u32)> {
    let parts: Vec<&[Tok<'a>]> = header.split(|t| t.0 == ";").collect();
    if parts.len() != 3 { return None; }
    let (init, cond, upd) = (parts[0], parts[1], parts[2]);
    if init.first()?.0 != "var" { return None; }
    let var = init.get(1)?.0;
    let eq = init.iter().position(|t| t.0 == "=")?;
    let ty_kind = if init.get(2).is_some_and(|t| t.0 == ":") {
        match init.get(3)?.0 { "u32" => Some(IntKind::U32), "i32" => Some(IntKind::I32), _ => return None }
    } else { None };
    let (start, sk, used) = parse_signed(init.get(eq + 1..)?)?;
    if eq + 1 + used != init.len() || cond.first()?.0 != var { return None; }
    let op = cond.get(1)?.0;
    let (end, ek, c_used) = parse_signed(cond.get(2..)?)?;
    if 2 + c_used != cond.len() { return None; }
    let kind = match (ty_kind, sk, ek) {
        (Some(IntKind::U32), IntKind::I32, _) | (Some(IntKind::U32), _, IntKind::I32)
        | (Some(IntKind::I32), IntKind::U32, _) | (Some(IntKind::I32), _, IntKind::U32)
        | (None, IntKind::U32, IntKind::I32) | (None, IntKind::I32, IntKind::U32) => return None,
        (Some(k), _, _) => k, (None, IntKind::U32, _) | (None, _, IntKind::U32) => IntKind::U32,
        (None, IntKind::I32, _) | (None, _, IntKind::I32) => IntKind::I32, _ => IntKind::Abstract,
    };
    let u: Vec<&str> = upd.iter().map(|t| t.0).collect();
    let step = match u.as_slice() {
        [v, "++"] | ["++", v] if *v == var => 1i128,
        [v, "+=", s] if *v == var && parse_int_suffixed(s).is_some_and(|(n, _)| n == 1) => 1,
        [a, "=", b, "+", s] if *a == var && *b == var && parse_int_suffixed(s).is_some_and(|(n, _)| n == 1) => 1,
        [v, "--"] | ["--", v] if *v == var => -1,
        [v, "-=", s] if *v == var && parse_int_suffixed(s).is_some_and(|(n, _)| n == 1) => -1,
        [a, "=", b, "-", s] if *a == var && *b == var && parse_int_suffixed(s).is_some_and(|(n, _)| n == 1) => -1,
        _ => return None,
    };
    let out_of_range = match kind {
        IntKind::U32 => !(0..=u32::MAX as i128).contains(&start) || !(0..=u32::MAX as i128).contains(&end),
        IntKind::I32 => !(i32::MIN as i128..=i32::MAX as i128).contains(&start) || !(i32::MIN as i128..=i32::MAX as i128).contains(&end),
        IntKind::Abstract => false,
    };
    if out_of_range { return None; }
    let wraps = match (kind, op, step) {
        (IntKind::U32 | IntKind::Abstract, ">=", -1) if end == 0 => true,
        (IntKind::U32, "<=", 1) if end == u32::MAX as i128 => true,
        (IntKind::I32, "<=", 1) if end == i32::MAX as i128 => true,
        (IntKind::I32, ">=", -1) if end == i32::MIN as i128 => true,
        (IntKind::Abstract, "<=", 1) if end == i32::MAX as i128 || end == u32::MAX as i128 => true,
        (IntKind::Abstract, ">=", -1) if end == i32::MIN as i128 => true,
        _ => false,
    };
    if wraps { return None; }
    let count = match (op, step) {
        ("<", 1) => end.checked_sub(start)?, ("<=", 1) => end.checked_sub(start)?.checked_add(1)?,
        (">", -1) => start.checked_sub(end)?, (">=", -1) => start.checked_sub(end)?.checked_add(1)?,
        _ => return None,
    };
    Some((var, count_to_bound(count)?))
}

fn body_mutates_or_takes_addr(body: &[Tok<'_>], var: &str) -> bool {
    const MUT_OPS: &[&str] = &["=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", "++", "--"];
    for (idx, t) in body.iter().enumerate() {
        if t.0 != var { continue; }
        let (mut l, mut r) = (idx, idx);
        while l > 0 && body[l - 1].0 == "(" && r + 1 < body.len() && body[r + 1].0 == ")" {
            l -= 1; r += 1;
        }
        if body.get(r + 1).is_some_and(|n| MUT_OPS.contains(&n.0)) { return true; }
        if l > 0 && matches!(body[l - 1].0, "++" | "--" | "var" | "let" | "const") { return true; }
        if l > 0 && body[l - 1].0 == "&" {
            let unary = l == 1 || !(body[l - 2].is_ident() || body[l - 2].is_num() || matches!(body[l - 2].0, ")" | "]" | "\"\""));
            if unary { return true; }
        }
    }
    false
}

/// Iterative 3-color DFS returning callees-before-callers topological order or failing on cycle.
fn detect_recursion_and_topo_order<'a>(
    defs: &BTreeSet<&'a str>,
    graph: &BTreeMap<&'a str, BTreeSet<&'a str>>,
) -> Result<Vec<&'a str>, HmcSandboxError> {
    let mut color = BTreeMap::<&'a str, u8>::new();
    let mut order = Vec::with_capacity(defs.len());
    let edges_of = |n: &'a str| -> Vec<&'a str> { graph.get(n).map(|s| s.iter().copied().collect()).unwrap_or_default() };
    for &root in defs {
        if color.get(root).copied().unwrap_or(0) != 0 { continue; }
        let mut stack = vec![(root, edges_of(root), 0usize)];
        color.insert(root, 1);
        while let Some((node, edges, idx)) = stack.last_mut() {
            if *idx >= edges.len() {
                let done = *node;
                color.insert(done, 2);
                order.push(done);
                stack.pop();
                continue;
            }
            let next = edges[*idx]; *idx += 1;
            if !defs.contains(next) { continue; }
            match color.get(next).copied().unwrap_or(0) {
                1 => return Err(HmcSandboxError::RecursionDetected { function: next.into() }),
                0 => { color.insert(next, 1); stack.push((next, edges_of(next), 0)); }
                _ => {}
            }
        }
    }
    Ok(order)
}

fn compute_dag_worst_case_cost<'a>(
    topo_order: &[&'a str],
    defs: &BTreeSet<&'a str>,
    stats: &BTreeMap<&'a str, FnStats<'a>>,
) -> Result<u32, HmcSandboxError> {
    let mut costs: BTreeMap<&'a str, u32> = BTreeMap::new();
    let fold_fn = |name: &'a str, costs: &BTreeMap<&'a str, u32>| -> Result<u32, HmcSandboxError> {
        let mut total = stats.get(name).map_or(0u32, |s| s.self_cost);
        if let Some(st) = stats.get(name) {
            for &(callee, mult) in &st.calls {
                if !defs.contains(callee) { continue; }
                let callee_cost = costs.get(callee).copied().unwrap_or(0);
                let add = mult.checked_mul(callee_cost).ok_or(HmcSandboxError::InstructionOverflow)?;
                total = total.checked_add(add).ok_or(HmcSandboxError::InstructionOverflow)?;
            }
        }
        Ok(total)
    };
    let mut max_cost = 0u32;
    for &f in topo_order {
        let total = fold_fn(f, &costs)?;
        costs.insert(f, total);
        max_cost = max_cost.max(total);
    }
    let top_total = fold_fn(TOP_LEVEL_KEY, &costs)?;
    Ok(max_cost.max(top_total))
}
