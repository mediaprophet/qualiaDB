// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Zero-heap `#![no_std]` backend-agnostic lint for portable `.vibe` cartridges.
//!
//! Ignores `//` line comments and balanced nested `/* /* */ */` block comments.
//! Fails closed on banned backend tokens, split `surface.shader_fill`, invalid
//! `emissive_role` values (field, member, positional arg 5 of `mat.emissive`,
//! or `+` concat), unclosed comments/strings, and `\` escapes in strings.

use crate::identity::q_hash;

/// Banned backend/API branching tokens inside portable `.vibe` cartridges.
pub const BANNED_BACKEND_TOKENS: &[&str] = &[
    "vulkan", "cuda", "metal", "dx12", "d3d12", "webgl2",
    "webgpu", "directx12", "spirv", "wgsl_raw", "surface.shader_fill",
];

/// Exact canonical tokens accepted for `emissive_role` values.
pub const VALID_EMISSIVE_ROLE_TOKENS: &[&str] = &[
    "appearance_only", "direct_ltc", "gi_only", "full_coupled",
];

/// Classification of a portable-cartridge lint violation.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LintViolationKind {
    /// Backend or graphics-API branching token (`vulkan`, `cuda`, `metal`, ...).
    BannedBackendToken = 0,
    /// Deprecated raw-shader call (`surface.shader_fill`).
    DeprecatedSurfaceShaderFill = 1,
    /// Raw WGSL marker (`wgsl_raw`).
    BannedRawWgsl = 2,
    /// `emissive_role` value not in [`VALID_EMISSIVE_ROLE_TOKENS`] or concatenated with `+`.
    InvalidEmissiveRole = 3,
    /// Unclosed `/*` block comment reaching end of input.
    UnclosedComment = 4,
    /// Unclosed `"` or `'` string literal reaching end of input.
    UnclosedString = 5,
    /// Disallowed backslash escape sequence inside a quoted string literal.
    DisallowedEscapeSequence = 6,
}

/// Fixed-size zero-heap violation record emitted by [`lint_vibe_cartridge_source`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LintViolation {
    pub kind: LintViolationKind,
    pub byte_offset: usize,
    pub line: usize,
    pub column: usize,
    pub len: usize,
    pub matched_rule: &'static str,
    pub token_hash: u64,
}

impl LintViolation {
    /// Returns the offending source slice within `src`, if bounds are valid.
    #[inline]
    pub fn slice<'a>(&self, src: &'a str) -> Option<&'a str> {
        src.get(self.byte_offset..self.byte_offset.checked_add(self.len)?)
    }
}

/// Returns `true` if `token` is one of the 4 exact canonical `emissive_role` values.
#[inline]
pub fn is_valid_emissive_role_token(token: &str) -> bool {
    let mut i = 0;
    while i < VALID_EMISSIVE_ROLE_TOKENS.len() {
        if token == VALID_EMISSIVE_ROLE_TOKENS[i] { return true; }
        i += 1;
    }
    false
}

#[derive(Clone, Copy)]
struct Cursor { pos: usize, line: usize, column: usize }

impl Cursor {
    const fn start() -> Self { Self { pos: 0, line: 1, column: 1 } }

    #[inline]
    fn advance_byte(&mut self, bytes: &[u8]) {
        if self.pos < bytes.len() {
            if bytes[self.pos] == b'\n' { self.line += 1; self.column = 1; } else { self.column += 1; }
            self.pos += 1;
        }
    }

    #[inline]
    fn advance_char(&mut self, src: &str) -> Option<char> {
        let ch = src.get(self.pos..)?.chars().next()?;
        if ch == '\n' { self.line += 1; self.column = 1; } else { self.column += 1; }
        self.pos += ch.len_utf8();
        Some(ch)
    }
}

#[derive(Clone, Copy)]
struct CallTrack { paren: usize, brace: usize, bracket: usize, arg_idx: usize, at_start: bool }

impl CallTrack {
    const fn empty() -> Self { Self { paren: 0, brace: 0, bracket: 0, arg_idx: 0, at_start: false } }
    #[inline]
    const fn at_depth(&self, p: usize, b: usize, k: usize) -> bool {
        self.paren == p && self.brace == b && self.bracket == k
    }
}

struct Sink<'a> { out: &'a mut [LintViolation], count: usize }

impl<'a> Sink<'a> {
    fn push(&mut self, kind: LintViolationKind, start: Cursor, token: &[u8], rule: &'static str) {
        if self.count >= self.out.len() { return; }
        self.out[self.count] = LintViolation {
            kind,
            byte_offset: start.pos,
            line: start.line,
            column: start.column,
            len: token.len(),
            matched_rule: rule,
            token_hash: q_hash(token),
        };
        self.count += 1;
    }
}

#[inline]
const fn ascii_lower(b: u8) -> u8 { if b >= b'A' && b <= b'Z' { b + 32 } else { b } }

#[inline]
fn eq_icase(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() { return false; }
    let mut i = 0;
    while i < a.len() {
        if ascii_lower(a[i]) != ascii_lower(b[i]) { return false; }
        i += 1;
    }
    true
}

#[inline]
const fn is_ident_byte(b: u8) -> bool { b.is_ascii_alphanumeric() || b == b'_' }

#[inline]
fn is_ws_at(src: &str, cur: Cursor) -> bool {
    src.get(cur.pos..).and_then(|s| s.chars().next()).is_some_and(char::is_whitespace)
}

fn match_banned(token: &[u8]) -> Option<(LintViolationKind, &'static str)> {
    let mut i = 0;
    while i < BANNED_BACKEND_TOKENS.len() {
        let rule = BANNED_BACKEND_TOKENS[i];
        if eq_icase(token, rule.as_bytes()) {
            let kind = match i {
                9 => LintViolationKind::BannedRawWgsl,
                10 => LintViolationKind::DeprecatedSurfaceShaderFill,
                _ => LintViolationKind::BannedBackendToken,
            };
            return Some((kind, rule));
        }
        i += 1;
    }
    None
}

fn skip_line_comment(bytes: &[u8], cur: &mut Cursor) {
    cur.advance_byte(bytes);
    cur.advance_byte(bytes);
    while cur.pos < bytes.len() && bytes[cur.pos] != b'\n' { cur.advance_byte(bytes); }
}

fn skip_block_comment(bytes: &[u8], cur: &mut Cursor, sink: &mut Sink<'_>, report: bool) {
    let start = *cur;
    cur.advance_byte(bytes);
    cur.advance_byte(bytes);
    let mut depth = 1usize;
    while cur.pos < bytes.len() && depth > 0 {
        if cur.pos + 1 < bytes.len() && bytes[cur.pos] == b'/' && bytes[cur.pos + 1] == b'*' {
            depth += 1; cur.advance_byte(bytes); cur.advance_byte(bytes);
        } else if cur.pos + 1 < bytes.len() && bytes[cur.pos] == b'*' && bytes[cur.pos + 1] == b'/' {
            depth -= 1; cur.advance_byte(bytes); cur.advance_byte(bytes);
        } else {
            cur.advance_byte(bytes);
        }
    }
    if depth > 0 && report {
        sink.push(LintViolationKind::UnclosedComment, start, &bytes[start.pos..start.pos + 2], "unclosed_comment");
    }
}

fn skip_ws_and_comments(src: &str, cur: &mut Cursor, sink: &mut Sink<'_>, report: bool) {
    let bytes = src.as_bytes();
    while cur.pos < bytes.len() {
        if is_ws_at(src, *cur) {
            cur.advance_char(src);
        } else if cur.pos + 1 < bytes.len() && bytes[cur.pos] == b'/' && bytes[cur.pos + 1] == b'/' {
            skip_line_comment(bytes, cur);
        } else if cur.pos + 1 < bytes.len() && bytes[cur.pos] == b'/' && bytes[cur.pos + 1] == b'*' {
            skip_block_comment(bytes, cur, sink, report);
        } else {
            break;
        }
    }
}

/// Returns `(content_start, content_end, had_escape, closed)`.
fn scan_string(src: &str, cur: &mut Cursor, quote: u8, sink: &mut Sink<'_>) -> (Cursor, usize, bool, bool) {
    let bytes = src.as_bytes();
    let quote_start = *cur;
    cur.advance_byte(bytes);
    let content_start = *cur;
    let mut had_escape = false;
    while cur.pos < bytes.len() {
        let b = bytes[cur.pos];
        if b == b'\\' {
            if !had_escape {
                had_escape = true;
                let esc_len = (bytes.len() - cur.pos).min(2);
                sink.push(LintViolationKind::DisallowedEscapeSequence, *cur, &bytes[cur.pos..cur.pos + esc_len], "escape_sequence");
            }
            cur.advance_byte(bytes);
            if cur.pos < bytes.len() { cur.advance_char(src); }
            continue;
        }
        if b == quote {
            let end = cur.pos;
            cur.advance_byte(bytes);
            return (content_start, end, had_escape, true);
        }
        cur.advance_char(src);
    }
    sink.push(LintViolationKind::UnclosedString, quote_start, &bytes[quote_start.pos..cur.pos], "unclosed_string");
    (content_start, cur.pos, had_escape, false)
}

fn check_segment(bytes: &[u8], start: Cursor, end: usize, prev: Option<(Cursor, usize)>, saw_dot: bool, sink: &mut Sink<'_>) {
    let seg = &bytes[start.pos..end];
    if let Some((kind, rule)) = match_banned(seg) {
        sink.push(kind, start, seg, rule);
    } else if saw_dot {
        if let Some((pcur, plen)) = prev {
            if eq_icase(&bytes[pcur.pos..pcur.pos + plen], b"surface") && eq_icase(seg, b"shader_fill") {
                sink.push(LintViolationKind::DeprecatedSurfaceShaderFill, pcur, &bytes[pcur.pos..end], "surface.shader_fill");
            }
        }
    }
}

fn check_string_content(src: &str, start: Cursor, end: usize, sink: &mut Sink<'_>) {
    let bytes = src.as_bytes();
    let (mut cur, mut prev, mut saw_dot) = (start, None, false);
    while cur.pos < end {
        let b = bytes[cur.pos];
        if is_ident_byte(b) {
            let s = cur;
            while cur.pos < end && is_ident_byte(bytes[cur.pos]) { cur.advance_byte(bytes); }
            check_segment(bytes, s, cur.pos, prev, saw_dot, sink);
            prev = Some((s, cur.pos - s.pos));
            saw_dot = false;
        } else if b == b'.' {
            cur.advance_byte(bytes);
            if prev.is_some() { saw_dot = true; }
        } else if is_ws_at(src, cur) {
            cur.advance_char(src);
        } else {
            cur.advance_char(src);
            prev = None;
            saw_dot = false;
        }
    }
}

fn validate_role_literal(src: &str, cur: &mut Cursor, quote: u8, sink: &mut Sink<'_>) {
    let bytes = src.as_bytes();
    let (vs, ve, had_esc, closed) = scan_string(src, cur, quote, sink);
    let val = &bytes[vs.pos..ve];
    let valid = closed && !had_esc && core::str::from_utf8(val).is_ok_and(is_valid_emissive_role_token);
    let after = *cur;
    skip_ws_and_comments(src, cur, sink, false);
    let has_concat = cur.pos < bytes.len() && bytes[cur.pos] == b'+';
    *cur = after;
    if !valid || has_concat {
        sink.push(LintViolationKind::InvalidEmissiveRole, vs, val, "emissive_role");
    }
    check_string_content(src, vs, ve, sink);
}

fn maybe_check_role_field(src: &str, cur: &mut Cursor, sink: &mut Sink<'_>) {
    let bytes = src.as_bytes();
    let saved = *cur;
    skip_ws_and_comments(src, cur, sink, true);
    if cur.pos >= bytes.len() || (bytes[cur.pos] != b':' && bytes[cur.pos] != b'=') {
        *cur = saved;
        return;
    }
    cur.advance_byte(bytes);
    skip_ws_and_comments(src, cur, sink, true);
    if cur.pos < bytes.len() && (bytes[cur.pos] == b'"' || bytes[cur.pos] == b'\'') {
        validate_role_literal(src, cur, bytes[cur.pos], sink);
    }
}

/// Lints portable `.vibe` cartridge source without heap allocation.
///
/// Writes up to `out_violations.len()` violations into `out_violations` and
/// returns the number of violations written.
pub fn lint_vibe_cartridge_source(src: &str, out_violations: &mut [LintViolation]) -> usize {
    let bytes = src.as_bytes();
    let mut sink = Sink { out: out_violations, count: 0 };
    let (mut cur, mut prev, mut saw_dot) = (Cursor::start(), None, false);
    let (mut pdepth, mut bdepth, mut kdepth) = (0usize, 0usize, 0usize);
    let mut pending_emissive = false;
    let (mut calls, mut call_len) = ([CallTrack::empty(); 4], 0usize);

    while cur.pos < bytes.len() {
        let b = bytes[cur.pos];
        if cur.pos + 1 < bytes.len() && b == b'/' && bytes[cur.pos + 1] == b'/' {
            skip_line_comment(bytes, &mut cur); continue;
        }
        if cur.pos + 1 < bytes.len() && b == b'/' && bytes[cur.pos + 1] == b'*' {
            skip_block_comment(bytes, &mut cur, &mut sink, true); continue;
        }
        if is_ws_at(src, cur) { cur.advance_char(src); continue; }

        if b == b'"' || b == b'\'' {
            let in_role_arg = call_len > 0 && {
                let t = calls[call_len - 1];
                t.at_depth(pdepth, bdepth, kdepth) && t.arg_idx == 4 && t.at_start
            };
            if in_role_arg {
                validate_role_literal(src, &mut cur, b, &mut sink);
            } else {
                let (cs, ce, had_esc, closed) = scan_string(src, &mut cur, b, &mut sink);
                if closed && !had_esc && eq_icase(&bytes[cs.pos..ce], b"emissive_role") {
                    maybe_check_role_field(src, &mut cur, &mut sink);
                } else {
                    check_string_content(src, cs, ce, &mut sink);
                }
            }
            if call_len > 0 && calls[call_len - 1].at_depth(pdepth, bdepth, kdepth) {
                calls[call_len - 1].at_start = false;
            }
            prev = None; saw_dot = false; pending_emissive = false;
            continue;
        }

        if is_ident_byte(b) {
            let s = cur;
            while cur.pos < bytes.len() && is_ident_byte(bytes[cur.pos]) { cur.advance_byte(bytes); }
            let seg = &bytes[s.pos..cur.pos];
            check_segment(bytes, s, cur.pos, prev, saw_dot, &mut sink);
            let is_mat_emissive = saw_dot
                && prev.is_some_and(|(p, l)| eq_icase(&bytes[p.pos..p.pos + l], b"mat"))
                && eq_icase(seg, b"emissive");
            if eq_icase(seg, b"emissive_role") {
                maybe_check_role_field(src, &mut cur, &mut sink);
            }
            if call_len > 0 && calls[call_len - 1].at_depth(pdepth, bdepth, kdepth) {
                calls[call_len - 1].at_start = false;
            }
            pending_emissive = is_mat_emissive;
            prev = Some((s, seg.len()));
            saw_dot = false;
            continue;
        }

        if b == b'.' {
            cur.advance_byte(bytes);
            if prev.is_some() { saw_dot = true; }
            pending_emissive = false;
            continue;
        }

        match b {
            b'(' => {
                pdepth += 1;
                if pending_emissive && call_len < calls.len() {
                    calls[call_len] = CallTrack { paren: pdepth, brace: bdepth, bracket: kdepth, arg_idx: 0, at_start: true };
                    call_len += 1;
                }
            }
            b')' => {
                pdepth = pdepth.saturating_sub(1);
                while call_len > 0 && pdepth < calls[call_len - 1].paren { call_len -= 1; }
            }
            b'{' => bdepth += 1,
            b'}' => bdepth = bdepth.saturating_sub(1),
            b'[' => kdepth += 1,
            b']' => kdepth = kdepth.saturating_sub(1),
            b',' if call_len > 0 && calls[call_len - 1].at_depth(pdepth, bdepth, kdepth) => {
                calls[call_len - 1].arg_idx += 1;
                calls[call_len - 1].at_start = true;
            }
            _ if call_len > 0 && calls[call_len - 1].at_depth(pdepth, bdepth, kdepth) => {
                calls[call_len - 1].at_start = false;
            }
            _ => {}
        }
        prev = None; saw_dot = false; pending_emissive = false;
        cur.advance_char(src);
    }

    sink.count
}
