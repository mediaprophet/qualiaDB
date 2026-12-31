// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Static `.hmc` execution quota verification, lexical WGSL/VibeScript scanner,
//! and canonical Dublin Core (`dcterms:*`) + W3C PROV (`prov:*`) header codec.

use crate::crypto::sha256_hex;
use crate::sandbox::HmcSandboxError;
use crate::spatial_styling::constant_time_eq;
use crate::unicode_ident::is_bidi_control;
use std::collections::{BTreeMap, BTreeSet};

pub const HARD_MAX_STATIC_LOOP_BOUND: u32 = 16_384;
pub const HARD_MAX_INSTRUCTIONS: u32 = 1_000_000;
pub const HARD_MAX_NESTING_DEPTH: u32 = 32;
pub const HARD_MAX_WORKGROUP_BYTES: u32 = 65_536;
pub const MAX_ALLOWED_BUFFERS: usize = 128;
pub const MAX_HEADER_VALUE_LEN: usize = 512;
pub const MAX_SOURCE_BYTES: usize = 4 * 1024 * 1024;
const SCENE_EXTERNAL_OWNER: &str = "scene::external";
const DC_PROV_KEYS: [&str; 6] = [
    "dcterms:title", "dcterms:creator", "dcterms:license",
    "prov:wasAttributedTo", "prov:wasGeneratedBy", "prov:generatedAtTime",
];

/// Compile-time resource and isolation ceilings for an `.hmc` container shader/script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HmcExecutionQuota {
    pub max_static_loop_bound: u32,
    pub max_instructions: u32,
    pub max_nesting_depth: u32,
    pub max_workgroup_bytes: u32,
    pub allowed_buffers: BTreeSet<String>,
    pub container_id: String,
}

impl HmcExecutionQuota {
    /// Enforce hard finite non-zero ceilings and clean container/buffer identifiers.
    pub fn validate(&self) -> Result<(), HmcSandboxError> {
        check_text("container_id", &self.container_id, false)?;
        for (field, v, max) in [
            ("max_static_loop_bound", self.max_static_loop_bound, HARD_MAX_STATIC_LOOP_BOUND),
            ("max_instructions", self.max_instructions, HARD_MAX_INSTRUCTIONS),
            ("max_nesting_depth", self.max_nesting_depth, HARD_MAX_NESTING_DEPTH),
            ("max_workgroup_bytes", self.max_workgroup_bytes, HARD_MAX_WORKGROUP_BYTES),
        ] {
            if v == 0 || v > max {
                return Err(HmcSandboxError::InvalidQuota { field, detail: format!("must be in 1..={max}") });
            }
        }
        if self.allowed_buffers.len() > MAX_ALLOWED_BUFFERS {
            return Err(HmcSandboxError::InvalidQuota { field: "allowed_buffers", detail: format!("exceeds {MAX_ALLOWED_BUFFERS}") });
        }
        for buf in &self.allowed_buffers {
            check_text("allowed_buffers", buf, false)?;
            if is_forbidden_buffer_name(buf) {
                return Err(HmcSandboxError::ForbiddenSceneBufferEscape { buffer: buf.clone() });
            }
        }
        Ok(())
    }
}

/// Access mode requested for a container-scoped buffer binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HmcBufferAccessMode { Read, Write, ReadWrite }

/// Buffer or resource binding declared inside an `.hmc` shader or VibeScript module.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HmcBufferAccess { pub buffer_name: String, pub owner_container_id: String, pub mode: HmcBufferAccessMode }

/// Static iteration bound record for a loop construct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HmcLoopBound { pub label: String, pub static_bound: Option<u32>, pub shape_derived: bool }

/// Required Dublin Core (`dcterms:*`) and W3C PROV (`prov:*`) shader header metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DcProvHeader {
    pub title: String,
    pub creator: String,
    pub license: String,
    pub was_attributed_to: String,
    pub was_generated_by: String,
    pub generated_at_time: String,
}

impl DcProvHeader {
    /// Validate all required DC/PROV fields and reject control/comment-escape injections.
    pub fn validate(&self) -> Result<(), HmcSandboxError> {
        for (i, v) in self.values().into_iter().enumerate() { check_text(DC_PROV_KEYS[i], v, true)?; }
        if !is_valid_rfc3339(&self.generated_at_time) {
            return Err(HmcSandboxError::InvalidHeaderField { field: "prov:generatedAtTime", detail: "expected RFC 3339 (YYYY-MM-DDTHH:MM:SS[Z|±HH:MM])".into() });
        }
        Ok(())
    }
    fn values(&self) -> [&str; 6] {
        [&self.title, &self.creator, &self.license, &self.was_attributed_to, &self.was_generated_by, &self.generated_at_time]
    }
}

/// Verified static summary of an `.hmc` shader or VibeScript kernel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HmcProgramSummary {
    pub container_id: String,
    pub instructions: u32,
    pub nesting_depth: u32,
    pub workgroup_bytes: u32,
    pub loops: Vec<HmcLoopBound>,
    pub buffer_accesses: Vec<HmcBufferAccess>,
    pub prov_header: DcProvHeader,
}

/// Verify an `.hmc` program summary against its execution quota (fail-closed).
pub fn verify_hmc_quota(quota: &HmcExecutionQuota, program: &HmcProgramSummary) -> Result<(), HmcSandboxError> {
    quota.validate()?;
    check_text("container_id", &program.container_id, false)?;
    if program.container_id != quota.container_id {
        return Err(HmcSandboxError::ContainerIdMismatch { expected: quota.container_id.clone(), actual: program.container_id.clone() });
    }
    program.prov_header.validate()?;
    if program.nesting_depth > quota.max_nesting_depth {
        return Err(HmcSandboxError::NestingDepthExceeded { depth: program.nesting_depth, limit: quota.max_nesting_depth });
    }
    if !program.loops.is_empty() && program.nesting_depth == 0 {
        return Err(HmcSandboxError::InvalidSummary { detail: "non-empty loops require nesting_depth >= 1".into() });
    }
    if program.workgroup_bytes > quota.max_workgroup_bytes {
        return Err(HmcSandboxError::WorkgroupLimitExceeded { bytes: program.workgroup_bytes, limit: quota.max_workgroup_bytes });
    }
    if program.instructions > quota.max_instructions {
        return Err(HmcSandboxError::InstructionLimitExceeded { estimated: program.instructions, limit: quota.max_instructions });
    }
    let mut bounds = Vec::with_capacity(program.loops.len());
    for lp in &program.loops {
        let bound = lp.static_bound.ok_or_else(|| HmcSandboxError::UnboundedLoop { label: lp.label.clone() })?;
        if bound == 0 { return Err(HmcSandboxError::ZeroLoopBound { label: lp.label.clone() }); }
        if bound > quota.max_static_loop_bound { return Err(HmcSandboxError::LoopBoundExceeded { label: lp.label.clone(), bound, limit: quota.max_static_loop_bound }); }
        bounds.push(bound);
    }
    // Sort descending so worst-case nesting catches overflow regardless of declaration order.
    bounds.sort_unstable_by(|a, b| b.cmp(a));
    let loop_iters = if bounds.is_empty() { 0u32 } else if program.nesting_depth <= 1 {
        bounds.iter().try_fold(0u32, |a, &b| a.checked_add(b)).ok_or(HmcSandboxError::InstructionOverflow)?
    } else {
        let n = (program.nesting_depth as usize).min(bounds.len());
        let prod = bounds[..n].iter().try_fold(1u32, |a, &b| a.checked_mul(b)).ok_or(HmcSandboxError::InstructionOverflow)?;
        bounds[n..].iter().try_fold(prod, |a, &b| a.checked_add(b)).ok_or(HmcSandboxError::InstructionOverflow)?
    };
    let estimated = program.instructions.checked_add(loop_iters).ok_or(HmcSandboxError::InstructionOverflow)?;
    if estimated > quota.max_instructions { return Err(HmcSandboxError::InstructionLimitExceeded { estimated, limit: quota.max_instructions }); }
    for acc in &program.buffer_accesses {
        check_text("buffer_name", &acc.buffer_name, false)?;
        check_text("owner_container_id", &acc.owner_container_id, false)?;
        if is_forbidden_buffer_name(&acc.buffer_name) || acc.owner_container_id == SCENE_EXTERNAL_OWNER { return Err(HmcSandboxError::ForbiddenSceneBufferEscape { buffer: acc.buffer_name.clone() }); }
        if acc.owner_container_id != quota.container_id {
            return Err(HmcSandboxError::OutOfContainerBufferAccess { buffer: acc.buffer_name.clone(), owner: acc.owner_container_id.clone(), expected_container: quota.container_id.clone() });
        }
        if !quota.allowed_buffers.contains(&acc.buffer_name) { return Err(HmcSandboxError::DisallowedBufferAccess { buffer: acc.buffer_name.clone() }); }
    }
    Ok(())
}

/// Emit a canonical Dublin Core + W3C PROV WGSL comment header with SHA-256 metadata digest.
pub fn emit_dc_prov_wgsl_header(header: &DcProvHeader) -> Result<String, HmcSandboxError> {
    header.validate()?;
    let mut body = String::new();
    for (k, v) in DC_PROV_KEYS.iter().zip(header.values()) { body.push_str(&format!("// {k}: {v}\n")); }
    body.push_str(&format!("// prov:digest: sha256:{}\n", sha256_hex(body.as_bytes())));
    Ok(body)
}

/// Scan WGSL/VibeScript source, enforce quota fail-closed, and prepend canonical DC/PROV headers.
pub fn attach_dc_prov_header(wgsl_source: &str, header: &DcProvHeader, quota: &HmcExecutionQuota) -> Result<String, HmcSandboxError> {
    quota.validate()?;
    let summary = scan_shader_or_vibe_source(wgsl_source, &quota.container_id, header.clone())?;
    verify_hmc_quota(quota, &summary)?;
    let hdr = emit_dc_prov_wgsl_header(header)?;
    Ok(format!("{hdr}// prov:sourceDigest: sha256:{}\n\n{wgsl_source}", sha256_hex(wgsl_source.as_bytes())))
}

/// Parse and cryptographically verify a canonical DC/PROV WGSL header (and body if present).
pub fn verify_dc_prov_wgsl_header(annotated_wgsl: &str) -> Result<DcProvHeader, HmcSandboxError> {
    let mal = |detail: String| HmcSandboxError::MalformedHeader { detail };
    let (mut rem, mut canonical, mut vals) = (annotated_wgsl, String::new(), <[String; 6]>::default());
    for (idx, key) in DC_PROV_KEYS.iter().enumerate() {
        let end = rem.find('\n').ok_or_else(|| mal(format!("missing newline after `{key}`")))?;
        let line = &rem[..end];
        rem = &rem[end + 1..];
        let val = line.strip_prefix(&format!("// {key}: ")).ok_or_else(|| mal(format!("expected canonical `{key}` line")))?;
        check_text(key, val, true)?;
        vals[idx] = val.to_string();
        canonical.push_str(line); canonical.push('\n');
    }
    let d_end = rem.find('\n').ok_or_else(|| mal("missing prov:digest line".into()))?;
    let d_hex = rem[..d_end].strip_prefix("// prov:digest: sha256:").ok_or_else(|| mal("expected `// prov:digest: sha256:<hex>`".into()))?;
    rem = &rem[d_end + 1..];
    if !constant_time_eq(d_hex.as_bytes(), sha256_hex(canonical.as_bytes()).as_bytes()) { return Err(HmcSandboxError::DigestMismatch { field: "prov:digest" }); }
    if let Some(after) = rem.strip_prefix("// prov:sourceDigest:") {
        let rest = after.strip_prefix(" sha256:").ok_or_else(|| mal("expected `// prov:sourceDigest: sha256:<hex>`".into()))?;
        let end = rest.find('\n').ok_or_else(|| mal("missing newline after prov:sourceDigest".into()))?;
        let body = rest[end + 1..].strip_prefix('\n').unwrap_or(&rest[end + 1..]);
        if !constant_time_eq(&rest.as_bytes()[..end], sha256_hex(body.as_bytes()).as_bytes()) { return Err(HmcSandboxError::DigestMismatch { field: "prov:sourceDigest" }); }
    }
    let [title, creator, license, was_attributed_to, was_generated_by, generated_at_time] = vals;
    let header = DcProvHeader { title, creator, license, was_attributed_to, was_generated_by, generated_at_time };
    header.validate()?;
    Ok(header)
}

#[derive(Clone, Copy)]
struct Tok<'a>(&'a str, usize);
impl Tok<'_> {
    fn is_ident(self) -> bool { self.0.as_bytes().first().is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_') }
    fn is_num(self) -> bool { self.0.as_bytes().first().is_some_and(u8::is_ascii_digit) }
}

/// Statically scan WGSL or VibeScript source, ignoring comments and string literals.
pub fn scan_shader_or_vibe_source(source: &str, container_id: &str, header: DcProvHeader) -> Result<HmcProgramSummary, HmcSandboxError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(HmcSandboxError::SourceTooLarge { bytes: source.len(), limit: MAX_SOURCE_BYTES });
    }
    check_text("container_id", container_id, false)?;
    header.validate()?;
    let tokens = tokenize_sanitized(source)?;
    let structs = collect_struct_sizes(&tokens)?;
    let (mut loops, mut buffer_accesses, mut scopes) = (Vec::new(), Vec::new(), Vec::<bool>::new());
    let (mut wg_bytes, mut instructions, mut max_nest, mut i, mut pending_fn, mut pending_bind) = (0u32, 0u32, 0u32, 0usize, false, false);
    while i < tokens.len() {
        let tok = tokens[i];
        match tok.0 {
            "@" => { pending_bind |= tokens.get(i + 1).is_some_and(|t| t.0 == "binding"); i += 1; }
            "fn" => { pending_fn = true; i += 1; }
            "{" => { scopes.push(!pending_fn); pending_fn = false; max_nest = max_nest.max(scopes.iter().filter(|&&c| c).count() as u32); i += 1; }
            "}" => { if scopes.pop().is_none() { return Err(inv_src(format!("unmatched `}}` at line {}", tok.1))); } i += 1; }
            "loop" if tokens.get(i + 1).is_some_and(|t| t.0 == "{") => { bump(&mut instructions)?; loops.push(HmcLoopBound { label: format!("loop_line_{}", tok.1), static_bound: None, shape_derived: false }); i += 1; }
            "while" => { bump(&mut instructions)?; loops.push(HmcLoopBound { label: format!("while_line_{}", tok.1), static_bound: None, shape_derived: false }); i += 1; }
            "for" => {
                bump(&mut instructions)?;
                let (bound, next_i) = if tokens.get(i + 1).is_some_and(|t| t.0 == "(") {
                    let close = find_matching(&tokens, i + 1, "(", ")")?;
                    (parse_wgsl_for_bound(&tokens[i + 2..close]), close + 1)
                } else {
                    let brace = tokens[i + 1..].iter().position(|t| t.0 == "{").map_or(tokens.len(), |p| i + 1 + p);
                    (parse_range_for_bound(&tokens[i + 1..brace]), brace)
                };
                loops.push(HmcLoopBound { label: format!("for_line_{}", tok.1), static_bound: bound, shape_derived: false });
                i = next_i;
            }
            "var" => {
                let (next_i, wg_add, acc) = parse_var_decl(&tokens, i, container_id, pending_bind, &structs)?;
                pending_bind = false;
                if let Some(add) = wg_add {
                    wg_bytes = wg_bytes.checked_add(add).ok_or_else(|| HmcSandboxError::WorkgroupOverflow { buffer: format!("var_line_{}", tok.1) })?;
                }
                if let Some(a) = acc { buffer_accesses.push(a); }
                i = next_i;
            }
            ";" | "return" | "break" | "continue" | "discard" | "if" | "=" | "+=" | "-=" | "*=" | "/=" | "%="
            | "+" | "-" | "*" | "/" | "%" | "==" | "!=" | "<" | "<=" | ">" | ">=" | "&&" | "||" | "&" | "|" | "^" | "<<" | ">>" => {
                bump(&mut instructions)?; i += 1;
            }
            _ => { if tok.is_ident() && tokens.get(i + 1).is_some_and(|t| t.0 == "(") { bump(&mut instructions)?; } i += 1; }
        }
    }
    if !scopes.is_empty() { return Err(inv_src("unterminated `{` block".into())); }
    Ok(HmcProgramSummary { container_id: container_id.to_string(), instructions, nesting_depth: max_nest, workgroup_bytes: wg_bytes, loops, buffer_accesses, prov_header: header })
}

fn inv_src(detail: String) -> HmcSandboxError { HmcSandboxError::InvalidSource { detail } }
fn bump(c: &mut u32) -> Result<(), HmcSandboxError> { *c = c.checked_add(1).ok_or(HmcSandboxError::InstructionOverflow)?; Ok(()) }

fn check_text(field: &'static str, val: &str, is_header: bool) -> Result<(), HmcSandboxError> {
    if val.trim().is_empty() || val.len() > MAX_HEADER_VALUE_LEN {
        let detail = format!("must be 1..={MAX_HEADER_VALUE_LEN} bytes");
        return Err(if is_header { HmcSandboxError::InvalidHeaderField { field, detail } } else { HmcSandboxError::InvalidQuota { field, detail } });
    }
    let bad_ctrl = val.chars().any(|c| c.is_control() || is_bidi_control(c) || c == '\u{2028}' || c == '\u{2029}');
    if bad_ctrl || (is_header && (val.contains("/*") || val.contains("*/"))) {
        return Err(HmcSandboxError::HeaderInjectionDetected { field });
    }
    Ok(())
}

fn is_forbidden_buffer_name(name: &str) -> bool {
    let l = name.trim().to_ascii_lowercase();
    matches!(l.as_str(),
        "scene_depth" | "scene.depth" | "scene-depth" | "global_depth" | "host_depth" | "parent_depth"
        | "external_depth" | "framebuffer_depth" | "zbuffer_global" | "depth_buffer" | "depth_tap"
        | "foreign_buffer" | "foreign_read" | "parent_buffer" | "scene_color" | "swapchain"
    ) || ["scene::", "host::", "parent::", "foreign::"].iter().any(|p| l.starts_with(p))
}

fn is_valid_rfc3339(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' { return false; }
    let d2 = |r: core::ops::Range<usize>| std::str::from_utf8(&b[r]).ok().filter(|x| x.bytes().all(|c| c.is_ascii_digit())).and_then(|x| x.parse::<u32>().ok());
    let (Some(_), Some(mo), Some(d), Some(h), Some(mi), Some(sec)) = (d2(0..4), d2(5..7), d2(8..10), d2(11..13), d2(14..16), d2(17..19)) else { return false };
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 { return false; }
    let mut p = 19;
    if b.get(p) == Some(&b'.') {
        let start = { p += 1; p };
        while p < b.len() && b[p].is_ascii_digit() { p += 1; }
        if p == start { return false; }
    }
    matches!(&b[p..], [b'Z']) || matches!(&b[p..], [b'+' | b'-', h0, h1, b':', m0, m1]
        if [h0, h1, m0, m1].iter().all(|c| c.is_ascii_digit()) && (h0 - b'0') * 10 + (h1 - b'0') <= 23 && (m0 - b'0') * 10 + (m1 - b'0') <= 59)
}

fn tokenize_sanitized(src: &str) -> Result<Vec<Tok<'_>>, HmcSandboxError> {
    let (mut chars, mut out, mut line) = (src.char_indices().peekable(), Vec::new(), 1usize);
    while let Some((idx, ch)) = chars.next() {
        if ch == '\0' || is_bidi_control(ch) { return Err(inv_src(format!("forbidden null/bidi control at line {line}"))); }
        if ch == '\n' { line += 1; continue; }
        if ch.is_whitespace() { continue; }
        let next = chars.peek().map(|&(_, c)| c);
        if ch == '/' && next == Some('/') {
            chars.next();
            let _ = chars.by_ref().any(|(_, c)| { if c == '\n' { line += 1; true } else { false } });
            continue;
        }
        if ch == '/' && next == Some('*') {
            chars.next();
            let mut depth = 1usize;
            while depth > 0 {
                let (_, c) = chars.next().ok_or_else(|| inv_src(format!("unterminated block comment at line {line}")))?;
                if c == '\n' { line += 1; }
                else if c == '/' && matches!(chars.peek(), Some((_, '*'))) { chars.next(); depth += 1; }
                else if c == '*' && matches!(chars.peek(), Some((_, '/'))) { chars.next(); depth -= 1; }
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            let mut closed = false;
            while let Some((_, c)) = chars.next() {
                if c == '\\' { if matches!(chars.next(), Some((_, '\n'))) { line += 1; } continue; }
                if c == '\n' { line += 1; }
                if c == ch { closed = true; break; }
            }
            if !closed { return Err(inv_src(format!("unterminated string literal at line {line}"))); }
            out.push(Tok("\"\"", line));
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' || ch.is_ascii_digit() {
            let mut end = idx + ch.len_utf8();
            while let Some(&(nidx, nc)) = chars.peek() {
                if nc.is_ascii_alphanumeric() || nc == '_' { end = nidx + nc.len_utf8(); chars.next(); } else { break; }
            }
            out.push(Tok(&src[idx..end], line));
            continue;
        }
        let multi = matches!((ch, next), ('<'|'>'|'+'|'-'|'*'|'/'|'%'|'='|'!', Some('=')) | ('+', Some('+')) | ('-', Some('-')) | ('&', Some('&')) | ('|', Some('|')) | ('<', Some('<')) | ('>', Some('>')) | ('.', Some('.')));
        if multi {
            let (nidx, nc) = chars.next().ok_or_else(|| inv_src("unexpected EOF".into()))?;
            let mut mend = nidx + nc.len_utf8();
            if ch == '.' && nc == '.' && matches!(chars.peek(), Some((_, '='))) {
                mend = chars.next().ok_or_else(|| inv_src("unexpected EOF".into()))?.0 + 1;
            }
            out.push(Tok(&src[idx..mend], line));
        } else { out.push(Tok(&src[idx..idx + ch.len_utf8()], line)); }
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

fn parse_int(s: &str) -> Option<i128> {
    let t = s.trim_end_matches(['u', 'i', 'U', 'I']).replace('_', "");
    t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).map_or_else(|| t.parse().ok(), |h| i128::from_str_radix(h, 16).ok())
}

fn parse_signed(tokens: &[Tok<'_>]) -> Option<(i128, usize)> {
    match tokens {
        [t, ..] if t.is_num() => Some((parse_int(t.0)?, 1)),
        [s, t, ..] if s.0 == "-" && t.is_num() => Some((-parse_int(t.0)?, 2)),
        _ => None,
    }
}

fn count_to_bound(c: i128) -> Option<u32> { if c <= 0 { Some(0) } else { u32::try_from(c).ok() } }

fn parse_wgsl_for_bound(header: &[Tok<'_>]) -> Option<u32> {
    let parts: Vec<&[Tok<'_>]> = header.split(|t| t.0 == ";").collect();
    if parts.len() != 3 { return None; }
    let (init, cond, upd) = (parts[0], parts[1], parts[2]);
    let var = if init.first()?.0 == "var" { init.get(1)?.0 } else { init.first()?.0 };
    let eq = init.iter().position(|t| t.0 == "=")?;
    let (start, used) = parse_signed(&init[eq + 1..])?;
    if eq + 1 + used != init.len() || cond.first()?.0 != var { return None; }
    let (end, c_used) = parse_signed(&cond[2..])?;
    if 2 + c_used != cond.len() { return None; }
    let u: Vec<&str> = upd.iter().map(|t| t.0).collect();
    let step = match u.as_slice() {
        [v, "++"] | ["++", v] if *v == var => 1i128,
        [v, "+=", s] if *v == var && parse_int(s) == Some(1) => 1,
        [a, "=", b, "+", s] if *a == var && *b == var && parse_int(s) == Some(1) => 1,
        [v, "--"] | ["--", v] if *v == var => -1,
        [v, "-=", s] if *v == var && parse_int(s) == Some(1) => -1,
        [a, "=", b, "-", s] if *a == var && *b == var && parse_int(s) == Some(1) => -1,
        _ => return None,
    };
    let count = match (cond.get(1)?.0, step) {
        ("<", 1) => end.checked_sub(start)?, ("<=", 1) => end.checked_sub(start)?.checked_add(1)?,
        (">", -1) => start.checked_sub(end)?, (">=", -1) => start.checked_sub(end)?.checked_add(1)?,
        _ => return None,
    };
    count_to_bound(count)
}

fn parse_range_for_bound(h: &[Tok<'_>]) -> Option<u32> {
    if h.len() != 5 || !h[0].is_ident() || h[1].0 != "in" { return None; }
    let (s, e) = (parse_int(h[2].0)?, parse_int(h[4].0)?);
    count_to_bound(match h[3].0 { ".." => e.checked_sub(s)?, "..=" => e.checked_sub(s)?.checked_add(1)?, _ => return None })
}

fn collect_struct_sizes<'a>(tokens: &[Tok<'a>]) -> Result<BTreeMap<&'a str, u32>, HmcSandboxError> {
    let (mut map, mut i) = (BTreeMap::new(), 0usize);
    while i + 2 < tokens.len() {
        if tokens[i].0 == "struct" && tokens[i + 1].is_ident() && tokens[i + 2].0 == "{" {
            let (name, close) = (tokens[i + 1].0, find_matching(tokens, i + 2, "{", "}")?);
            let (mut total, mut ok) = (0u32, true);
            for field in tokens[i + 3..close].split(|t| t.0 == ",").filter(|f| !f.is_empty()) {
                let Some(col) = field.iter().position(|t| t.0 == ":") else { ok = false; break };
                let Ok(sz) = eval_type_bytes(&field[col + 1..], &map, name) else { ok = false; break };
                let aligned = sz.checked_add(15).map(|v| v & !15).ok_or_else(|| HmcSandboxError::WorkgroupOverflow { buffer: name.into() })?;
                total = total.checked_add(aligned).ok_or_else(|| HmcSandboxError::WorkgroupOverflow { buffer: name.into() })?;
            }
            if ok { map.insert(name, total); }
            i = close + 1;
        } else { i += 1; }
    }
    Ok(map)
}

fn eval_type_bytes(tokens: &[Tok<'_>], structs: &BTreeMap<&str, u32>, label: &str) -> Result<u32, HmcSandboxError> {
    let first = tokens.first().ok_or_else(|| inv_src(format!("missing type for `{label}`")))?;
    if first.0 == "array" {
        if tokens.get(1).is_none_or(|t| t.0 != "<") { return Err(inv_src(format!("unsized array in `{label}`"))); }
        let inner = &tokens[2..find_matching(tokens, 1, "<", ">")?];
        let (mut d, mut comma) = (0usize, None);
        for (idx, t) in inner.iter().enumerate() {
            match t.0 { "<" => d += 1, ">" => d = d.saturating_sub(1), "," if d == 0 => { comma = Some(idx); break; }, _ => {} }
        }
        let comma = comma.ok_or_else(|| inv_src(format!("unsized workgroup array in `{label}`")))?;
        let elem = eval_type_bytes(&inner[..comma], structs, label)?;
        let len_tok = inner.get(comma + 1).ok_or_else(|| inv_src(format!("missing array length in `{label}`")))?;
        let count = parse_int(len_tok.0).filter(|&n| n > 0 && n <= u32::MAX as i128)
            .ok_or_else(|| inv_src(format!("non-literal workgroup array length in `{label}`")))? as u32;
        return elem.checked_mul(count).ok_or_else(|| HmcSandboxError::WorkgroupOverflow { buffer: label.into() });
    }
    match first.0 {
        "f32" | "i32" | "u32" | "atomic" => Ok(4), "f16" => Ok(2), "vec2" => Ok(8),
        "vec3" | "vec4" | "mat2x2" => Ok(16), "mat3x3" => Ok(48), "mat4x4" => Ok(64),
        other => structs.get(other).copied().ok_or_else(|| inv_src(format!("unknown workgroup type `{other}` on `{label}`"))),
    }
}

fn parse_var_decl(
    tokens: &[Tok<'_>], start: usize, container_id: &str, has_binding: bool, structs: &BTreeMap<&str, u32>,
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
    let depth_ext = ty.first().is_some_and(|t| t.0.starts_with("texture_depth") || t.0 == "texture_external");
    if addr == Some("workgroup") { return Ok((end, Some(eval_type_bytes(ty, structs, name)?), None)); }
    if matches!(addr, Some("storage" | "uniform")) || has_binding || depth_ext {
        let owner = if depth_ext || is_forbidden_buffer_name(name) { SCENE_EXTERNAL_OWNER } else { container_id };
        return Ok((end, None, Some(HmcBufferAccess { buffer_name: name.into(), owner_container_id: owner.into(), mode })));
    }
    Ok((end, None, None))
}
