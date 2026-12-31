// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Lexical WGSL/VibeScript static scanner for `.hmc` sandbox quotas:
//! comment/string stripping, WGSL §4.1 line breaks, Unicode XID identifiers,
//! alias & struct sizing (`@size`/`@align`), safe `for` bound/mutation checks,
//! binding/depth-escape detection, and non-recursive call-graph cycle checks.

use crate::sandbox::hmc_limits::{
    check_text, is_forbidden_buffer_name, HmcBufferAccess, HmcBufferAccessMode, HmcLoopBound,
    HmcProgramSummary, MAX_SOURCE_BYTES, SCENE_EXTERNAL_OWNER,
};
use crate::sandbox::{DcProvHeader, HmcSandboxError};
use crate::unicode_ident::{is_bidi_control, is_xid_continue, is_xid_start};
use std::collections::{BTreeMap, BTreeSet};

const MAX_ALIAS_DEPTH: usize = 32;
const KEYWORDS: &[&str] = &["if", "for", "while", "loop", "switch", "return", "var", "let", "const", "fn"];

#[derive(Clone, Copy)]
struct Tok<'a>(&'a str, usize);

impl Tok<'_> {
    fn is_ident(self) -> bool { self.0.chars().next().is_some_and(|c| c == '_' || is_xid_start(c)) }
    fn is_num(self) -> bool { self.0.as_bytes().first().is_some_and(u8::is_ascii_digit) }
}

#[derive(Clone, Copy)]
enum IntKind { Abstract, U32, I32 }

#[derive(Clone, Copy)]
enum StructInfo { Sized(u32), Unsized }

/// Statically scan WGSL or VibeScript source, ignoring comments and string literals.
pub fn scan_shader_or_vibe_source(
    source: &str,
    container_id: &str,
    header: DcProvHeader,
) -> Result<HmcProgramSummary, HmcSandboxError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(HmcSandboxError::SourceTooLarge { bytes: source.len(), limit: MAX_SOURCE_BYTES });
    }
    check_text("container_id", container_id, false)?;
    header.validate()?;
    let tokens = tokenize_sanitized(source)?;
    let (aliases, structs) = collect_aliases_and_structs(&tokens)?;
    let mut loops = Vec::new();
    let mut buffer_accesses = Vec::new();
    let mut scopes: Vec<Option<&str>> = Vec::new();
    let mut defined_fns: BTreeSet<&str> = BTreeSet::new();
    let mut call_graph: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let (mut wg_bytes, mut instructions, mut max_nest, mut i) = (0u32, 0u32, 0u32, 0usize);
    let (mut pending_fn, mut pending_bind): (Option<&str>, bool) = (None, false);

    while i < tokens.len() {
        let tok = tokens[i];
        match tok.0 {
            "@" => { pending_bind |= tokens.get(i + 1).is_some_and(|t| t.0 == "binding"); i += 1; }
            "fn" => {
                if let Some(name) = tokens.get(i + 1).filter(|t| t.is_ident()).map(|t| t.0) {
                    pending_fn = Some(name);
                    defined_fns.insert(name);
                    call_graph.entry(name).or_default();
                }
                i += 1;
            }
            "{" => {
                scopes.push(pending_fn.take());
                max_nest = max_nest.max(scopes.iter().filter(|s| s.is_none()).count() as u32);
                i += 1;
            }
            "}" => {
                if scopes.pop().is_none() { return Err(inv_src(format!("unmatched `}}` at line {}", tok.1))); }
                i += 1;
            }
            "loop" | "while" => {
                bump(&mut instructions)?;
                loops.push(HmcLoopBound { label: format!("{}_line_{}", tok.0, tok.1), static_bound: None, shape_derived: false });
                i += 1;
            }
            "for" => {
                bump(&mut instructions)?;
                let (bound, next_i) = parse_for_construct(&tokens, i)?;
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
            | ">" | ">=" | "&&" | "||" | "&" | "|" | "^" | "<<" | ">>" => { bump(&mut instructions)?; i += 1; }
            _ => {
                if tok.is_ident() && !KEYWORDS.contains(&tok.0) && tokens.get(i + 1).is_some_and(|t| t.0 == "(") {
                    bump(&mut instructions)?;
                    let is_method = i > 0 && tokens[i - 1].0 == ".";
                    if !is_method {
                        if let Some(Some(cur)) = scopes.iter().rev().find(|s| s.is_some()) {
                            call_graph.entry(cur).or_default().insert(tok.0);
                        }
                    }
                }
                i += 1;
            }
        }
    }
    if !scopes.is_empty() { return Err(inv_src("unterminated `{` block".into())); }
    detect_recursion_cycles(&defined_fns, &call_graph)?;
    Ok(HmcProgramSummary { container_id: container_id.to_string(), instructions, nesting_depth: max_nest, workgroup_bytes: wg_bytes, loops, buffer_accesses, prov_header: header })
}

fn inv_src(detail: String) -> HmcSandboxError { HmcSandboxError::InvalidSource { detail } }
fn bump(c: &mut u32) -> Result<(), HmcSandboxError> { *c = c.checked_add(1).ok_or(HmcSandboxError::InstructionOverflow)?; Ok(()) }
fn is_wgsl_nl(c: char) -> bool { matches!(c, '\n' | '\r' | '\u{000B}' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}') }

fn consume_nl(ch: char, chars: &mut core::iter::Peekable<core::str::CharIndices<'_>>, line: &mut usize) {
    if ch == '\r' && matches!(chars.peek(), Some((_, '\n'))) { chars.next(); }
    *line += 1;
}

fn tokenize_sanitized(src: &str) -> Result<Vec<Tok<'_>>, HmcSandboxError> {
    let (mut chars, mut out, mut line) = (src.char_indices().peekable(), Vec::new(), 1usize);
    while let Some((idx, ch)) = chars.next() {
        if ch == '\0' || is_bidi_control(ch) { return Err(inv_src(format!("forbidden null/bidi control at line {line}"))); }
        if is_wgsl_nl(ch) { consume_nl(ch, &mut chars, &mut line); continue; }
        if ch.is_whitespace() { continue; }
        if ch.is_control() && ch != '\t' { return Err(inv_src(format!("forbidden control char at line {line}"))); }
        let next = chars.peek().map(|&(_, c)| c);
        if ch == '/' && next == Some('/') {
            chars.next();
            while let Some((_, c)) = chars.next() {
                if is_wgsl_nl(c) { consume_nl(c, &mut chars, &mut line); break; }
            }
            continue;
        }
        if ch == '/' && next == Some('*') {
            chars.next();
            let mut depth = 1usize;
            while depth > 0 {
                let (_, c) = chars.next().ok_or_else(|| inv_src(format!("unterminated block comment at line {line}")))?;
                if is_wgsl_nl(c) { consume_nl(c, &mut chars, &mut line); }
                else if c == '/' && matches!(chars.peek(), Some((_, '*'))) { chars.next(); depth += 1; }
                else if c == '*' && matches!(chars.peek(), Some((_, '/'))) { chars.next(); depth -= 1; }
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            let mut closed = false;
            while let Some((_, c)) = chars.next() {
                if c == '\\' {
                    if let Some((_, esc)) = chars.next() { if is_wgsl_nl(esc) { consume_nl(esc, &mut chars, &mut line); } }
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
        } else {
            out.push(Tok(&src[idx..idx + 1], line));
        }
    }
    Ok(out)
}

fn find_matching(tokens: &[Tok<'_>], open: usize, o: &str, c: &str) -> Result<usize, HmcSandboxError> {
    let mut depth = 0usize;
    for (i, t) in tokens.iter().enumerate().skip(open) {
        if t.0 == o { depth += 1; } else if t.0 == c { depth -= 1; if depth == 0 { return Ok(i); } }
    }
    Err(inv_src(format!("unterminated `{o}` at line {}", tokens[open].1)))
}

fn parse_int_suffixed(s: &str) -> Option<(i128, IntKind)> {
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
            (Some((var, count)), Some("{")) => { let be = find_matching(tokens, close + 1, "{", "}")?; if body_mutates_or_takes_addr(&tokens[close + 2..be], var) { None } else { Some(count) } }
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
    let var = if init.first()?.0 == "var" { init.get(1)?.0 } else { init.first()?.0 };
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
        if body.get(idx + 1).is_some_and(|n| MUT_OPS.contains(&n.0)) { return true; }
        if idx > 0 && matches!(body[idx - 1].0, "++" | "--" | "var" | "let" | "const") { return true; }
        if idx > 0 && body[idx - 1].0 == "&" {
            let unary = idx == 1 || !(body[idx - 2].is_ident() || body[idx - 2].is_num() || matches!(body[idx - 2].0, ")" | "]" | "\"\""));
            if unary { return true; }
        }
    }
    false
}

type TypeTables<'a> = (BTreeMap<&'a str, &'a [Tok<'a>]>, BTreeMap<&'a str, StructInfo>);

fn split_angle_aware<'a>(tokens: &'a [Tok<'a>]) -> Vec<&'a [Tok<'a>]> {
    let (mut parts, mut start, mut ang, mut par) = (Vec::new(), 0usize, 0usize, 0usize);
    for (i, t) in tokens.iter().enumerate() {
        match t.0 {
            "<" => ang += 1, ">" => ang = ang.saturating_sub(1), "(" => par += 1, ")" => par = par.saturating_sub(1),
            "," if ang == 0 && par == 0 => { if start < i { parts.push(&tokens[start..i]); } start = i + 1; }
            _ => {}
        }
    }
    if start < tokens.len() { parts.push(&tokens[start..]); }
    parts
}

fn collect_aliases_and_structs<'a>(tokens: &'a [Tok<'a>]) -> Result<TypeTables<'a>, HmcSandboxError> {
    let (mut aliases, mut structs, mut i) = (BTreeMap::new(), BTreeMap::new(), 0usize);
    while i < tokens.len() {
        let name_opt = tokens.get(i + 1).filter(|t| t.is_ident()).map(|t| t.0);
        if tokens[i].0 == "alias" && tokens.get(i + 2).is_some_and(|t| t.0 == "=") {
            let name = name_opt.ok_or_else(|| inv_src("expected alias name".into()))?;
            if aliases.contains_key(name) || structs.contains_key(name) { return Err(inv_src(format!("duplicate type `{name}`"))); }
            let semi = tokens[i + 3..].iter().position(|t| t.0 == ";").map(|p| i + 3 + p).ok_or_else(|| inv_src(format!("missing `;` after alias `{name}`")))?;
            aliases.insert(name, &tokens[i + 3..semi]); i = semi + 1;
        } else if tokens[i].0 == "struct" && tokens.get(i + 2).is_some_and(|t| t.0 == "{") {
            let name = name_opt.ok_or_else(|| inv_src("expected struct name".into()))?;
            if structs.contains_key(name) || aliases.contains_key(name) { return Err(inv_src(format!("duplicate struct `{name}`"))); }
            let close = find_matching(tokens, i + 2, "{", "}")?;
            let info = compute_struct_info(&tokens[i + 3..close], name, &aliases, &structs)?;
            structs.insert(name, info); i = close + 1;
        } else { i += 1; }
    }
    Ok((aliases, structs))
}

fn compute_struct_info<'a>(fields_tok: &[Tok<'a>], name: &str, aliases: &BTreeMap<&'a str, &'a [Tok<'a>]>, structs: &BTreeMap<&'a str, StructInfo>) -> Result<StructInfo, HmcSandboxError> {
    let (mut off, mut max_align, mut unsized_flag) = (0u32, 1u32, false);
    for field in split_angle_aware(fields_tok) {
        let (mut pos, mut size_attr, mut align_attr) = (0usize, None, None);
        while field.get(pos).is_some_and(|t| t.0 == "@") {
            let attr = field.get(pos + 1).map(|t| t.0).unwrap_or("");
            if field.get(pos + 2).is_none_or(|t| t.0 != "(") { return Err(inv_src(format!("malformed `@{attr}` on struct `{name}`"))); }
            let close = find_matching(field, pos + 2, "(", ")")?;
            match attr {
                "size" | "align" => {
                    if close != pos + 4 { return Err(inv_src(format!("non-literal `@{attr}` on struct `{name}`"))); }
                    let n = parse_int_suffixed(field[pos + 3].0).and_then(|(v, _)| u32::try_from(v).ok()).filter(|&v| v > 0)
                        .ok_or_else(|| inv_src(format!("invalid `@{attr}` value on struct `{name}`")))?;
                    if attr == "align" && !n.is_power_of_two() { return Err(inv_src(format!("non-power-of-two `@align({n})` on struct `{name}`"))); }
                    if attr == "size" { size_attr = Some(n); } else { align_attr = Some(n); }
                }
                "builtin" | "location" | "interpolate" | "invariant" => { unsized_flag = true; }
                other => return Err(inv_src(format!("unsupported attribute `@{other}` on struct `{name}`"))),
            }
            pos = close + 1;
        }
        if unsized_flag { continue; }
        let Some(col) = field[pos..].iter().position(|t| t.0 == ":").map(|p| pos + p) else { unsized_flag = true; continue };
        let Ok(elem_sz) = eval_type_bytes(&field[col + 1..], aliases, structs, name, 0) else { unsized_flag = true; continue };
        let field_align = align_attr.unwrap_or(16);
        let field_sz = match size_attr {
            Some(s) if s < elem_sz => return Err(inv_src(format!("`@size({s})` smaller than field size {elem_sz} on `{name}`"))),
            Some(s) => s, None => elem_sz,
        };
        off = align_up(off, field_align, name)?;
        off = off.checked_add(field_sz).ok_or_else(|| HmcSandboxError::WorkgroupOverflow { buffer: name.into() })?;
        max_align = max_align.max(field_align);
    }
    if unsized_flag { Ok(StructInfo::Unsized) } else { Ok(StructInfo::Sized(align_up(off, max_align, name)?)) }
}

fn align_up(val: u32, align: u32, label: &str) -> Result<u32, HmcSandboxError> {
    let rem = val % align;
    if rem == 0 { Ok(val) } else { val.checked_add(align - rem).ok_or_else(|| HmcSandboxError::WorkgroupOverflow { buffer: label.into() }) }
}

fn eval_type_bytes<'a>(tokens: &[Tok<'a>], aliases: &BTreeMap<&'a str, &'a [Tok<'a>]>, structs: &BTreeMap<&'a str, StructInfo>, label: &str, depth: usize) -> Result<u32, HmcSandboxError> {
    if depth > MAX_ALIAS_DEPTH { return Err(inv_src(format!("alias recursion limit exceeded for `{label}`"))); }
    let first = tokens.first().ok_or_else(|| inv_src(format!("missing type for `{label}`")))?;
    if first.0 == "array" {
        if tokens.get(1).is_none_or(|t| t.0 != "<") { return Err(inv_src(format!("unsized array in `{label}`"))); }
        let close = find_matching(tokens, 1, "<", ">")?;
        if close + 1 != tokens.len() { return Err(inv_src(format!("trailing tokens after array type in `{label}`"))); }
        let inner = &tokens[2..close];
        let parts = split_angle_aware(inner);
        if parts.len() != 2 || parts[1].len() != 1 || !parts[1][0].is_num() {
            return Err(inv_src(format!("non-literal or malformed array length in `{label}`")));
        }
        let elem = eval_type_bytes(parts[0], aliases, structs, label, depth + 1)?;
        let count = parse_int_suffixed(parts[1][0].0).and_then(|(n, _)| u32::try_from(n).ok()).filter(|&n| n > 0)
            .ok_or_else(|| inv_src(format!("invalid array length in `{label}`")))?;
        return elem.checked_mul(count).ok_or_else(|| HmcSandboxError::WorkgroupOverflow { buffer: label.into() });
    }
    let is_param_ok = tokens.len() == 4 && tokens[1].0 == "<" && tokens[3].0 == ">" && matches!(tokens[2].0, "f32" | "i32" | "u32" | "f16" | "bool");
    if !is_param_ok && tokens.len() != 1 { return Err(inv_src(format!("unexpected trailing tokens in type for `{label}`"))); }
    if !is_param_ok { if let Some(aliased) = aliases.get(first.0) { return eval_type_bytes(aliased, aliases, structs, label, depth + 1); } }
    match first.0 {
        "f32" | "i32" | "u32" if !is_param_ok => Ok(4), "f16" if !is_param_ok => Ok(2),
        "atomic" => Ok(4), "vec2" => Ok(8), "vec3" | "vec4" | "mat2x2" => Ok(16), "mat3x3" => Ok(48), "mat4x4" => Ok(64),
        other if !is_param_ok => match structs.get(other) { Some(StructInfo::Sized(sz)) => Ok(*sz), _ => Err(inv_src(format!("unknown or unsized workgroup type `{other}` on `{label}`"))) },
        other => Err(inv_src(format!("unexpected type params on `{other}` for `{label}`"))),
    }
}

fn expand_type_scan<'a>(ty: &[Tok<'a>], aliases: &BTreeMap<&'a str, &'a [Tok<'a>]>, vis: &mut BTreeSet<&'a str>, out: &mut Vec<&'a str>) -> Result<(), HmcSandboxError> {
    if vis.len() > MAX_ALIAS_DEPTH { return Err(inv_src("alias expansion depth exceeded".into())); }
    for t in ty {
        if let Some(rhs) = aliases.get(t.0) {
            if !vis.insert(t.0) { return Err(inv_src(format!("cyclic type alias `{}`", t.0))); }
            expand_type_scan(rhs, aliases, vis, out)?; vis.remove(t.0);
        } else { out.push(t.0); }
    }
    Ok(())
}

fn parse_var_decl<'a>(
    tokens: &[Tok<'a>], start: usize, container_id: &str, has_binding: bool,
    aliases: &BTreeMap<&'a str, &'a [Tok<'a>]>, structs: &BTreeMap<&'a str, StructInfo>,
) -> Result<(usize, Option<u32>, Option<HmcBufferAccess>), HmcSandboxError> {
    let (mut pos, mut addr, mut mode) = (start + 1, None, HmcBufferAccessMode::Read);
    if tokens.get(pos).is_some_and(|t| t.0 == "<") {
        let close = find_matching(tokens, pos, "<", ">")?;
        let spec: Vec<&str> = tokens[pos + 1..close].iter().map(|t| t.0).collect();
        addr = spec.first().copied();
        mode = if spec.contains(&"read_write") { HmcBufferAccessMode::ReadWrite }
            else if spec.contains(&"write") { HmcBufferAccessMode::Write } else { HmcBufferAccessMode::Read };
        pos = close + 1;
    }
    let name = tokens.get(pos).filter(|t| t.is_ident()).map(|t| t.0)
        .ok_or_else(|| inv_src(format!("expected variable name after `var` at line {}", tokens[start].1)))?;
    let mut end = pos + 1;
    while end < tokens.len() && tokens[end].0 != ";" && tokens[end].0 != "=" { end += 1; }
    let ty = if pos + 1 < end && tokens[pos + 1].0 == ":" { &tokens[pos + 2..end] } else { &[] };
    if addr == Some("workgroup") { return Ok((end, Some(eval_type_bytes(ty, aliases, structs, name, 0)?), None)); }
    let mut flat = Vec::new();
    expand_type_scan(ty, aliases, &mut BTreeSet::new(), &mut flat)?;
    let depth_ext = flat.iter().any(|t| t.starts_with("texture_depth") || *t == "texture_external");
    let has_binding_arr = flat.contains(&"binding_array");
    let storage_tex_idx = flat.iter().position(|t| t.starts_with("texture_storage"));
    if let Some(st_i) = storage_tex_idx {
        mode = match &flat[st_i + 1..] {
            ["<", _, ",", "write", ">", ..] => HmcBufferAccessMode::Write,
            ["<", _, ",", "read_write", ">", ..] => HmcBufferAccessMode::ReadWrite,
            ["<", _, ",", "read", ">", ..] => HmcBufferAccessMode::Read,
            _ => return Err(inv_src(format!("missing or invalid access mode on storage texture `{name}`"))),
        };
    }
    let is_resource = matches!(addr, Some("storage" | "uniform" | "push_constant" | "immediate"))
        || has_binding || depth_ext || has_binding_arr || storage_tex_idx.is_some();
    if !is_resource { return Ok((end, None, None)); }
    if matches!(addr, Some("uniform" | "push_constant" | "immediate")) && mode != HmcBufferAccessMode::Read {
        return Err(inv_src(format!("mutable access rejected on `{}` buffer `{name}`", addr.unwrap_or(""))));
    }
    let owner = if depth_ext || is_forbidden_buffer_name(name) { SCENE_EXTERNAL_OWNER } else { container_id };
    Ok((end, None, Some(HmcBufferAccess { buffer_name: name.into(), owner_container_id: owner.into(), mode })))
}

fn detect_recursion_cycles<'a>(defs: &BTreeSet<&'a str>, graph: &BTreeMap<&'a str, BTreeSet<&'a str>>) -> Result<(), HmcSandboxError> {
    let mut color = BTreeMap::<&'a str, u8>::new(); // 0=white, 1=gray, 2=black
    let edges_of = |n: &'a str| -> Vec<&'a str> { graph.get(n).map(|s| s.iter().copied().collect()).unwrap_or_default() };
    for &root in defs {
        if color.get(root).copied().unwrap_or(0) != 0 { continue; }
        let mut stack = vec![(root, edges_of(root), 0usize)];
        color.insert(root, 1);
        while let Some((node, edges, idx)) = stack.last_mut() {
            if *idx >= edges.len() { color.insert(*node, 2); stack.pop(); continue; }
            let next = edges[*idx]; *idx += 1;
            if !defs.contains(next) { continue; }
            match color.get(next).copied().unwrap_or(0) {
                1 => return Err(HmcSandboxError::RecursionDetected { function: next.into() }),
                0 => { color.insert(next, 1); stack.push((next, edges_of(next), 0)); }
                _ => {}
            }
        }
    }
    Ok(())
}
