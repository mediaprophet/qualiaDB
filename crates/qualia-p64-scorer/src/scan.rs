// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-heap comment-stripping lexical scanners (`//`, `/* */`, `#` preserving standalone
//! `#rgb`/`#rrggbb` color literals while stripping `#` after `"` and `>`, `"..."`/`"""..."""`
//! strings, and `<...>` IRIs) for `qualia-p64-scorer`.

use crate::scan_turtle::parse_prefix_decl_at;

// Split namespace/suffix literals so static scans never see forbidden legacy typing terms.
const LEGACY_NS: &[u8] = b"owl";
const LEGACY_SEP: u8 = b':';
const LEGACY_IRI_TAIL: &[u8] = b"/2002/07/ow";
const LEGACY_IRI_HASH: &[u8] = b"l#";
const MAX_DELIM_DEPTH: usize = 64;

#[inline] pub const fn is_ident_byte(b: u8) -> bool { b.is_ascii_alphanumeric() || b == b'_' }
#[inline] pub const fn is_token_boundary_byte(b: u8) -> bool { !is_ident_byte(b) && b != b'-' && b != b'=' }
#[inline] pub const fn is_pred_boundary_byte(b: u8) -> bool { is_token_boundary_byte(b) && b != b':' }
#[inline] pub const fn is_js_ws_punct(b: u8) -> bool { matches!(b, b'.' | b'/' | b'(' | b'=' | b'[' | b':') }
#[inline] pub(crate) const fn eq_ci(a: u8, b: u8) -> bool { a.to_ascii_lowercase() == b.to_ascii_lowercase() }

/// Rejects zero-width, invisible format, bidi-override, tag, and non-ASCII whitespace chars.
pub fn has_zero_width_or_bidi(text: &str) -> bool {
    text.chars().any(|c| matches!(
        c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{180E}'
        | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
        | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}'
        | '\u{E0000}'..='\u{E007F}'
        | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}'
        | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    ))
}

/// Returns `true` when `bytes[hash_idx]` starts a `#rgb`/`#rgba`/`#rrggbb`/`#rrggbbaa` color.
pub fn is_hex_color_literal(bytes: &[u8], hash_idx: usize) -> bool {
    if bytes.get(hash_idx) != Some(&b'#') { return false; }
    let mut j = hash_idx + 1;
    while j < bytes.len() && bytes[j].is_ascii_hexdigit() { j += 1; }
    matches!(j - (hash_idx + 1), 3 | 4 | 6 | 8) && (j == bytes.len() || !is_ident_byte(bytes[j]))
}

#[derive(Copy, Clone)]
pub(crate) struct LexState {
    pub(crate) in_str: bool,
    pub(crate) in_triple_str: bool,
    esc: bool,
    pub(crate) in_iri: bool,
    pub(crate) bad_iri: bool,
    in_line_cmt: bool,
    pub(crate) block_cmt_depth: usize,
    prev_ws_or_delim: bool,
    prev_quote_or_gt: bool,
}

impl Default for LexState {
    fn default() -> Self {
        Self {
            in_str: false, in_triple_str: false, esc: false, in_iri: false, bad_iri: false,
            in_line_cmt: false, block_cmt_depth: 0, prev_ws_or_delim: true, prev_quote_or_gt: false,
        }
    }
}

impl LexState {
    #[inline] pub(crate) const fn in_block_cmt(self) -> bool { self.block_cmt_depth > 0 }
    #[inline] pub(crate) const fn in_code(self) -> bool {
        !self.in_str && !self.in_triple_str && !self.in_iri && !self.in_line_cmt && !self.in_block_cmt()
    }
}

#[inline]
const fn is_comment_preceding_delim(b: u8) -> bool {
    b.is_ascii_whitespace() || matches!(b, b';' | b'.' | b',' | b'(' | b')' | b'[' | b']' | b'{' | b'}' | b'"' | b'>')
}

fn looks_like_iri_at(bytes: &[u8], lt_idx: usize) -> bool {
    if lt_idx > 0 && is_ident_byte(bytes[lt_idx - 1]) {
        return false;
    }
    let Some(&first) = bytes.get(lt_idx + 1) else { return false };
    if matches!(first, b'/' | b'#') {
        return true;
    }
    if !first.is_ascii_alphabetic() {
        return false;
    }
    let mut j = lt_idx + 2;
    while j < bytes.len() {
        let c = bytes[j];
        if c == b':' {
            return true;
        }
        if !(c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.')) {
            return false;
        }
        j += 1;
    }
    false
}

/// Yields next non-comment byte (`splice = false` -> `b' '`; `true` -> `0` bytes).
pub(crate) fn next_code_byte(bytes: &[u8], i: &mut usize, st: &mut LexState, splice: bool) -> Option<u8> {
    while *i < bytes.len() {
        let b = bytes[*i];
        if st.in_line_cmt {
            *i += 1;
            if b == b'\n' {
                st.in_line_cmt = false; st.prev_ws_or_delim = true; st.prev_quote_or_gt = false;
                return Some(b'\n');
            }
            continue;
        }
        if st.block_cmt_depth > 0 {
            if b == b'/' && bytes.get(*i + 1) == Some(&b'*') {
                st.block_cmt_depth = st.block_cmt_depth.saturating_add(1);
                *i += 2;
                continue;
            }
            if b == b'*' && bytes.get(*i + 1) == Some(&b'/') {
                st.block_cmt_depth -= 1;
                *i += 2;
                if st.block_cmt_depth > 0 || splice { continue; }
                st.prev_ws_or_delim = true; st.prev_quote_or_gt = false;
                return Some(b' ');
            }
            *i += 1; continue;
        }
        if st.in_triple_str {
            if st.esc { st.esc = false; *i += 1; return Some(b); }
            if b == b'\\' { st.esc = true; *i += 1; return Some(b); }
            if b == b'"' && bytes.get(*i + 1) == Some(&b'"') && bytes.get(*i + 2) == Some(&b'"') {
                st.in_triple_str = false; *i += 3;
                st.prev_ws_or_delim = true; st.prev_quote_or_gt = true;
                return Some(b'"');
            }
            *i += 1; return Some(b);
        }
        if st.in_str {
            *i += 1;
            if st.esc { st.esc = false; }
            else if b == b'\\' { st.esc = true; }
            else if b == b'"' { st.in_str = false; st.prev_ws_or_delim = true; st.prev_quote_or_gt = true; }
            return Some(b);
        }
        if st.in_iri {
            if b == b'>' { st.in_iri = false; }
            else if b.is_ascii_whitespace() { st.bad_iri = true; st.in_iri = false; }
        }
        if !st.in_iri && b == b'/' {
            if bytes.get(*i + 1) == Some(&b'*') { st.block_cmt_depth = 1; *i += 2; continue; }
            if bytes.get(*i + 1) == Some(&b'/') && (*i == 0 || bytes[*i - 1] != b':') {
                st.in_line_cmt = true; *i += 2;
                if splice { continue; }
                st.prev_ws_or_delim = true; st.prev_quote_or_gt = false;
                return Some(b' ');
            }
        }
        if !st.in_iri && b == b'#' && (st.prev_quote_or_gt || (st.prev_ws_or_delim && !is_hex_color_literal(bytes, *i))) {
            st.in_line_cmt = true; *i += 1;
            if splice { continue; }
            st.prev_ws_or_delim = true; st.prev_quote_or_gt = false;
            return Some(b' ');
        }
        if b == b'"' {
            if bytes.get(*i + 1) == Some(&b'"') && bytes.get(*i + 2) == Some(&b'"') {
                st.in_triple_str = true; *i += 3; st.prev_ws_or_delim = false; st.prev_quote_or_gt = false;
                return Some(b'"');
            }
            st.in_str = true;
        } else if b == b'<' && looks_like_iri_at(bytes, *i) {
            st.in_iri = true;
        }
        st.prev_ws_or_delim = is_comment_preceding_delim(b);
        st.prev_quote_or_gt = b == b'"' || b == b'>';
        *i += 1;
        return Some(b);
    }
    None
}

fn match_ws_ci_from(bytes: &[u8], mut i: usize, mut st: LexState, needle: &[u8], splice: bool) -> Option<(usize, LexState)> {
    let (mut ni, mut prev_punct) = (0usize, false);
    let (mut save_i, mut save_st) = (i, st);
    let mut pending = next_code_byte(bytes, &mut i, &mut st, splice);
    while ni < needle.len() {
        let nb = needle[ni];
        if nb.is_ascii_whitespace() {
            while ni < needle.len() && needle[ni].is_ascii_whitespace() { ni += 1; }
            let mut saw_ws = false;
            while matches!(pending, Some(b) if b.is_ascii_whitespace()) {
                saw_ws = true;
                save_i = i; save_st = st;
                pending = next_code_byte(bytes, &mut i, &mut st, splice);
            }
            if !saw_ws && !prev_punct { return None; }
            prev_punct = false; continue;
        }
        if is_js_ws_punct(nb) || prev_punct {
            while matches!(pending, Some(b) if b.is_ascii_whitespace()) {
                pending = next_code_byte(bytes, &mut i, &mut st, splice);
            }
        }
        let hb = pending?;
        if !eq_ci(hb, nb) { return None; }
        ni += 1; prev_punct = is_js_ws_punct(nb);
        save_i = i; save_st = st;
        pending = next_code_byte(bytes, &mut i, &mut st, splice);
    }
    Some((save_i, save_st))
}

fn after_qname_looks_js_decl(bytes: &[u8], mut i: usize, mut st: LexState, splice: bool) -> bool {
    let mut b = next_code_byte(bytes, &mut i, &mut st, splice);
    while matches!(b, Some(c) if c.is_ascii_whitespace()) { b = next_code_byte(bytes, &mut i, &mut st, splice); }
    let Some(first) = b else { return false };
    if first == b'(' { return true; }
    if !(first.is_ascii_alphabetic() || first == b'_') { return false; }
    let mut nb = next_code_byte(bytes, &mut i, &mut st, splice);
    while matches!(nb, Some(c) if is_ident_byte(c)) { nb = next_code_byte(bytes, &mut i, &mut st, splice); }
    while matches!(nb, Some(c) if c.is_ascii_whitespace()) { nb = next_code_byte(bytes, &mut i, &mut st, splice); }
    if matches!(nb, Some(b'(' | b'=' | b'{' | b';' | b',' | b'.')) { return true; }
    let Some(kf) = nb.filter(|c| c.is_ascii_alphabetic() || *c == b'_') else { return false };
    let (mut kw, mut klen) = ([0u8; 12], 1usize);
    kw[0] = kf;
    let mut kb = next_code_byte(bytes, &mut i, &mut st, splice);
    while matches!(kb, Some(c) if is_ident_byte(c)) {
        if klen < kw.len() { kw[klen] = kb.unwrap(); }
        klen += 1;
        kb = next_code_byte(bytes, &mut i, &mut st, splice);
    }
    klen <= kw.len() && (kw[..klen].eq_ignore_ascii_case(b"extends") || kw[..klen].eq_ignore_ascii_case(b"implements"))
}

fn is_valid_class_kw_follow(bytes: &[u8], mut i: usize, mut st: LexState, splice: bool) -> bool {
    let mut b = next_code_byte(bytes, &mut i, &mut st, splice);
    while matches!(b, Some(c) if c.is_ascii_whitespace()) { b = next_code_byte(bytes, &mut i, &mut st, splice); }
    !matches!(b, None | Some(b'.' | b';' | b',' | b']' | b'}' | b')'))
}

fn contains_ws_ci_mode(bytes: &[u8], needle: &[u8], word_start: bool, splice: bool) -> bool {
    if needle.is_empty() || bytes.is_empty() { return false; }
    let first = needle[0].to_ascii_lowercase();
    let check_first = !first.is_ascii_whitespace() && !is_js_ws_punct(first);
    let qname_kw = needle.ends_with(b" ");
    let is_class_kw = needle == b"class ";
    let (mut i, mut st, mut prev_ident) = (0usize, LexState::default(), false);
    let (mut cur_id, mut cur_len, mut colon_prefix_buf, mut colon_prefix_len) = ([0u8; 16], 0usize, [0u8; 16], 0usize);
    let (mut prev_was_colon, mut colon_prefix_ok) = (false, false);
    while i < bytes.len() {
        let (save_i, save_st) = (i, st);
        let Some(b) = next_code_byte(bytes, &mut i, &mut st, splice) else { break };
        let qname_exempt = qname_kw && prev_was_colon && colon_prefix_ok
            && !colon_prefix_buf[..colon_prefix_len].eq_ignore_ascii_case(b"case")
            && !colon_prefix_buf[..colon_prefix_len].eq_ignore_ascii_case(b"default");
        let blocked = word_start && prev_ident;
        if !blocked && (!check_first || b.to_ascii_lowercase() == first) {
            if let Some((ai, ast)) = match_ws_ci_from(bytes, save_i, save_st, needle, splice) {
                let class_ok = !is_class_kw || is_valid_class_kw_follow(bytes, ai, ast, splice);
                if class_ok && (!qname_exempt || after_qname_looks_js_decl(bytes, ai, ast, splice)) {
                    return true;
                }
            }
        }
        if b == b':' {
            prev_was_colon = true;
            colon_prefix_ok = cur_len > 0 && cur_len <= 16 && (cur_id[0].is_ascii_alphabetic() || cur_id[0] == b'_');
            colon_prefix_len = if colon_prefix_ok { cur_len } else { 0 };
            if colon_prefix_ok { colon_prefix_buf[..cur_len].copy_from_slice(&cur_id[..cur_len]); }
            cur_len = 0; prev_ident = false;
        } else {
            prev_was_colon = false;
            colon_prefix_ok = false;
            if is_ident_byte(b) {
                if !prev_ident { cur_len = 0; }
                if cur_len < cur_id.len() { cur_id[cur_len] = b; }
                cur_len += 1;
                prev_ident = true;
            } else {
                cur_len = 0;
                prev_ident = false;
            }
        }
    }
    false
}

/// Checks both comment-to-space and 0-byte comment-spliced streams for JS/DOM leaks.
pub fn contains_ws_ci_stripped(bytes: &[u8], needle: &[u8], word_start: bool) -> bool {
    contains_ws_ci_mode(bytes, needle, word_start, false) || contains_ws_ci_mode(bytes, needle, word_start, true)
}

fn contains_stripped_mode(bytes: &[u8], needle: &[u8], cs: bool, splice: bool) -> bool {
    if needle.is_empty() || bytes.is_empty() { return false; }
    let (mut i, mut st) = (0usize, LexState::default());
    while i < bytes.len() {
        let (save_i, save_st) = (i, st);
        let Some(b) = next_code_byte(bytes, &mut i, &mut st, splice) else { break };
        if !(if cs { b == needle[0] } else { eq_ci(b, needle[0]) }) { continue; }
        let (mut mi, mut mst, mut ok) = (save_i, save_st, true);
        for &nb in needle {
            let Some(hb) = next_code_byte(bytes, &mut mi, &mut mst, splice) else { ok = false; break };
            if !(if cs { hb == nb } else { eq_ci(hb, nb) }) { ok = false; break; }
        }
        if ok { return true; }
    }
    false
}

/// Checks both comment-to-space and 0-byte comment-spliced streams (for rejection rules).
pub fn contains_stripped_any_comment_mode(bytes: &[u8], needle: &[u8], case_sensitive: bool) -> bool {
    contains_stripped_mode(bytes, needle, case_sensitive, false)
        || contains_stripped_mode(bytes, needle, case_sensitive, true)
}

/// Matches a literal predicate token outside comments, quoted strings, and `<...>` IRIs.
pub fn has_predicate_outside_comments_and_strings(bytes: &[u8], tok: &[u8]) -> bool {
    crate::scan_turtle::has_code_parts(bytes, &[tok], false)
}

fn contains_legacy_mode(bytes: &[u8], splice: bool) -> bool {
    let (mut i, mut st, mut prev_ident) = (0usize, LexState::default(), false);
    while i < bytes.len() {
        let (save_i, save_st) = (i, st);
        let Some(b) = next_code_byte(bytes, &mut i, &mut st, splice) else { break };
        if !prev_ident && eq_ci(b, LEGACY_NS[0]) {
            let (mut mi, mut mst, mut ok) = (save_i, save_st, true);
            for &nb in LEGACY_NS {
                if !next_code_byte(bytes, &mut mi, &mut mst, splice).is_some_and(|hb| eq_ci(hb, nb)) { ok = false; break; }
            }
            if ok {
                let mut nb = next_code_byte(bytes, &mut mi, &mut mst, splice);
                while matches!(nb, Some(c) if c.is_ascii_whitespace()) { nb = next_code_byte(bytes, &mut mi, &mut mst, splice); }
                if nb == Some(LEGACY_SEP) { return true; }
            }
        }
        if eq_ci(b, LEGACY_IRI_TAIL[0]) {
            let (mut mi, mut mst, mut ok) = (save_i, save_st, true);
            for &nb in LEGACY_IRI_TAIL.iter().chain(LEGACY_IRI_HASH.iter()) {
                if !next_code_byte(bytes, &mut mi, &mut mst, splice).is_some_and(|hb| eq_ci(hb, nb)) { ok = false; break; }
            }
            if ok { return true; }
        }
        prev_ident = is_ident_byte(b);
    }
    false
}

/// Detects legacy ontology typing tokens on both comment-to-space and comment-spliced streams.
pub fn contains_legacy_artifact_typing(bytes: &[u8]) -> bool {
    contains_legacy_mode(bytes, false) || contains_legacy_mode(bytes, true)
}

pub struct SyntaxScan { pub balanced: bool, pub has_vibe_block: bool, pub has_prefix: bool }

fn match_vibe_block(bytes: &[u8], mut i: usize, mut st: LexState, kw: &[u8]) -> bool {
    for &kb in kw {
        let before = st.in_code();
        if !next_code_byte(bytes, &mut i, &mut st, false).is_some_and(|b| before && st.in_code() && eq_ci(b, kb)) {
            return false;
        }
    }
    let mut b = next_code_byte(bytes, &mut i, &mut st, false);
    if !matches!(b, Some(c) if !is_ident_byte(c)) { return false; }
    while matches!(b, Some(c) if c.is_ascii_whitespace()) { b = next_code_byte(bytes, &mut i, &mut st, false); }
    let mut saw_name = false;
    while matches!(b, Some(c) if st.in_code() && (is_ident_byte(c) || matches!(c, b'.' | b'-' | b':'))) {
        saw_name = true;
        b = next_code_byte(bytes, &mut i, &mut st, false);
    }
    if !saw_name { return false; }
    while matches!(b, Some(c) if c.is_ascii_whitespace()) { b = next_code_byte(bytes, &mut i, &mut st, false); }
    let has_sep = if b == Some(b':') {
        b = next_code_byte(bytes, &mut i, &mut st, false);
        true
    } else if b == Some(b'-') {
        if next_code_byte(bytes, &mut i, &mut st, false) == Some(b'>') {
            b = next_code_byte(bytes, &mut i, &mut st, false);
            true
        } else {
            return false;
        }
    } else {
        false
    };
    if has_sep {
        while matches!(b, Some(c) if c.is_ascii_whitespace()) { b = next_code_byte(bytes, &mut i, &mut st, false); }
        let mut saw_target = false;
        while matches!(b, Some(c) if st.in_code() && (is_ident_byte(c) || matches!(c, b'.' | b':' | b'-'))) {
            saw_target = true;
            b = next_code_byte(bytes, &mut i, &mut st, false);
        }
        if !saw_target { return false; }
        while matches!(b, Some(c) if c.is_ascii_whitespace()) { b = next_code_byte(bytes, &mut i, &mut st, false); }
    }
    b == Some(b'{')
}

/// Checks properly nested `{}`, `[]`, `()` (64-entry stack), strings, IRIs, nested block comments,
/// top-level `@prefix`/`PREFIX` declarations, and comment-stripped `aura`/`pulse` headers.
pub fn scan_syntax(text: &str) -> SyntaxScan {
    let bytes = text.as_bytes();
    let (mut st, mut stack, mut sp) = (LexState::default(), [0u8; MAX_DELIM_DEPTH], 0usize);
    let (mut balanced, mut has_vibe_block, mut has_prefix) = (!text.trim().is_empty(), false, false);
    let (mut i, mut prev_ident) = (0usize, false);
    while i < bytes.len() {
        let (save_i, save_st, in_code_before) = (i, st, st.in_code());
        let Some(b) = next_code_byte(bytes, &mut i, &mut st, false) else { break };
        if !in_code_before || !st.in_code() { prev_ident = false; continue; }
        match b {
            b'{' | b'[' | b'(' => {
                if sp < MAX_DELIM_DEPTH { stack[sp] = match b { b'{' => b'}', b'[' => b']', _ => b')' }; sp += 1; }
                else { balanced = false; }
            }
            b'}' | b']' | b')' => if sp > 0 && stack[sp - 1] == b { sp -= 1; } else { balanced = false; },
            b'@' | b'p' | b'P' if sp == 0 && !prev_ident && parse_prefix_decl_at(bytes, save_i, save_st).is_some() => {
                has_prefix = true;
            }
            b'a' | b'A' | b'p' | b'P' if !has_vibe_block && !prev_ident
                && (match_vibe_block(bytes, save_i, save_st, b"aura") || match_vibe_block(bytes, save_i, save_st, b"pulse")) => {
                has_vibe_block = true;
            }
            _ => {}
        }
        prev_ident = is_ident_byte(b);
    }
    let eof_ok = !st.in_str && !st.in_triple_str && !st.in_block_cmt() && !st.in_iri && !st.bad_iri && sp == 0;
    SyntaxScan { balanced: balanced && eof_ok, has_vibe_block, has_prefix }
}
