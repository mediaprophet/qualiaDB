// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-heap Turtle-aware lexical helpers for `qualia-p64-scorer`:
//! comment-stripped `@prefix` / SPARQL `PREFIX` parsing (including empty `:`),
//! whitespace-compacted substitution matching, strict `@lang` tag position checking,
//! and anti-stuffing predicate/literal validation.

use crate::scan::{
    eq_ci, is_ident_byte, is_pred_boundary_byte, is_token_boundary_byte, next_code_byte,
    next_code_byte_tracked, LexState,
};

pub const DCTERMS_NS: &[u8] = b"http://purl.org/dc/terms/";
pub const PROV_NS: &[u8] = b"http://www.w3.org/ns/prov#";
pub const ENV_NS: &[u8] = b"https://ns.webcivics.net/qualia/environment#";
pub const LIC_NS: &[u8] = b"https://ns.webcivics.net/license#";
pub const FAUNA_NS: &[u8] = b"https://ns.webcivics.net/biosphere/fauna#";

const MAX_ALIAS_LEN: usize = 32;
const MAX_IRI_LEN: usize = 192;
const MAX_PRED_LEN: usize = 192;
const MAX_LIT_LEN: usize = 256;

const CATCH_ALL_LOCAL_PREDS: &[&[u8]] = &[
    b"note", b"notes", b"comment", b"comments", b"description", b"abstract", b"summary",
    b"dump", b"raw", b"blob", b"text", b"body", b"log", b"logs", b"message", b"msg",
    b"memo", b"junk", b"scratch", b"unused", b"payload", b"meta", b"doc", b"docs",
    b"title", b"label", b"debug", b"misc", b"filler", b"stuff", b"extra",
];

/// Fixed-capacity prefix binding parsed from a comment-stripped Turtle/SPARQL stream.
#[derive(Copy, Clone)]
pub struct PrefixDecl {
    alias_buf: [u8; MAX_ALIAS_LEN],
    alias_len: usize,
    iri_buf: [u8; MAX_IRI_LEN],
    iri_len: usize,
}

impl PrefixDecl {
    #[inline] pub fn alias(&self) -> &[u8] { &self.alias_buf[..self.alias_len] }
    #[inline] pub fn iri(&self) -> &[u8] { &self.iri_buf[..self.iri_len] }
}

fn skip_ws_nc(bytes: &[u8], i: &mut usize, st: &mut LexState) -> Option<u8> {
    while let Some(b) = next_code_byte(bytes, i, st, false) {
        if !b.is_ascii_whitespace() { return Some(b); }
    }
    None
}

/// Parses `@prefix <alias>: <iri> .` (requiring trailing `.`) or SPARQL `PREFIX <alias>: <iri>`
/// (no trailing `.`) over the comment-stripped byte stream, supporting empty default prefix `:`.
pub fn parse_prefix_decl_at(bytes: &[u8], start_i: usize, start_st: LexState) -> Option<PrefixDecl> {
    let (mut i, mut st) = (start_i, start_st);
    let first = next_code_byte(bytes, &mut i, &mut st, false)?;
    let need_dot = if first == b'@' {
        for &k in b"prefix" {
            if !next_code_byte(bytes, &mut i, &mut st, false).is_some_and(|b| eq_ci(b, k)) { return None; }
        }
        true
    } else if eq_ci(first, b'p') {
        if start_i > 0 && bytes[start_i - 1] == b'@' { return None; }
        for &k in b"refix" {
            if !next_code_byte(bytes, &mut i, &mut st, false).is_some_and(|b| eq_ci(b, k)) { return None; }
        }
        false
    } else {
        return None;
    };
    let sep = next_code_byte(bytes, &mut i, &mut st, false)?;
    if !sep.is_ascii_whitespace() { return None; }
    let mut b = skip_ws_nc(bytes, &mut i, &mut st)?;
    let mut alias_buf = [0u8; MAX_ALIAS_LEN];
    let mut alias_len = 0usize;
    while b != b':' {
        if !(is_ident_byte(b) || b == b'-') || alias_len >= MAX_ALIAS_LEN { return None; }
        if alias_len == 0 && b.is_ascii_digit() { return None; }
        alias_buf[alias_len] = b;
        alias_len += 1;
        b = next_code_byte(bytes, &mut i, &mut st, false)?;
    }
    let open = skip_ws_nc(bytes, &mut i, &mut st)?;
    if open != b'<' { return None; }
    let mut iri_buf = [0u8; MAX_IRI_LEN];
    let mut iri_len = 0usize;
    loop {
        let c = next_code_byte(bytes, &mut i, &mut st, false)?;
        if c == b'>' { break; }
        if c.is_ascii_whitespace() || c < 0x20 || c == b'<' || c == b'"' || c == b'\\' || iri_len >= MAX_IRI_LEN {
            return None;
        }
        iri_buf[iri_len] = c;
        iri_len += 1;
    }
    if iri_len == 0 { return None; }
    if need_dot && skip_ws_nc(bytes, &mut i, &mut st) != Some(b'.') { return None; }
    Some(PrefixDecl { alias_buf, alias_len, iri_buf, iri_len })
}

/// Matches concatenated byte parts strictly outside comments, quoted strings, and `<...>` IRIs.
pub fn has_code_parts(bytes: &[u8], parts: &[&[u8]], splice: bool) -> bool {
    let Some(&first_byte) = parts.first().and_then(|p| if p.is_empty() { None } else { p.first() })
        .or_else(|| parts.iter().find_map(|p| p.first())) else { return false };
    if bytes.is_empty() { return false; }
    let (mut i, mut st, mut prev_bound) = (0usize, LexState::default(), true);
    while i < bytes.len() {
        let (in_code_before, save_i, save_st) = (st.in_code(), i, st);
        let Some(b) = next_code_byte(bytes, &mut i, &mut st, splice) else { break };
        if !in_code_before || !st.in_code() { prev_bound = true; continue; }
        if prev_bound && b == first_byte {
            let (mut mi, mut mst, mut ok) = (save_i, save_st, true);
            'seq: for part in parts {
                for &tb in *part {
                    let before = mst.in_code();
                    let Some(hb) = next_code_byte(bytes, &mut mi, &mut mst, splice) else { ok = false; break 'seq };
                    if !before || !mst.in_code() || hb != tb { ok = false; break 'seq; }
                }
            }
            if ok && match next_code_byte(bytes, &mut mi, &mut mst, splice) { None => true, Some(nb) => is_pred_boundary_byte(nb) } {
                return true;
            }
        }
        prev_bound = is_pred_boundary_byte(b);
    }
    false
}

fn has_full_iri_term_tracked(bytes: &[u8], ns: &[u8], local: &[u8], splice: bool) -> (bool, bool) {
    let (mut i, mut st, mut saw_comment) = (0usize, LexState::default(), false);
    while i < bytes.len() {
        let in_code_before = st.in_code();
        let Some(b) = next_code_byte_tracked(bytes, &mut i, &mut st, splice, &mut saw_comment) else { break };
        if !in_code_before || b != b'<' { continue; }
        let (mut mi, mut mst, mut ok) = (i, st, true);
        for &tb in ns.iter().chain(local.iter()) {
            let Some(hb) = next_code_byte(bytes, &mut mi, &mut mst, splice) else { ok = false; break };
            if hb != tb { ok = false; break; }
        }
        if ok && next_code_byte(bytes, &mut mi, &mut mst, splice) == Some(b'>') { return (true, saw_comment); }
    }
    (false, saw_comment)
}

const MAX_CACHED_PREFIXES: usize = 16;

/// Fixed-capacity prefix table collected in a single lexical pass to avoid redundant scans.
pub(crate) struct PrefixTable {
    decls: [PrefixDecl; MAX_CACHED_PREFIXES],
    len: usize,
    overflow: bool,
    saw_comment: bool,
}

impl PrefixTable {
    const EMPTY_DECL: PrefixDecl = PrefixDecl {
        alias_buf: [0u8; MAX_ALIAS_LEN], alias_len: 0, iri_buf: [0u8; MAX_IRI_LEN], iri_len: 0,
    };

    #[cfg(test)]
    pub(crate) fn saw_comment(&self) -> bool { self.saw_comment }

    pub(crate) fn collect(bytes: &[u8]) -> Self {
        let mut decls = [Self::EMPTY_DECL; MAX_CACHED_PREFIXES];
        let (mut len, mut overflow, mut saw_comment) = (0usize, false, false);
        let (mut i, mut st, mut prev_ident, mut depth) = (0usize, LexState::default(), false, 0usize);
        while i < bytes.len() {
            let (in_code_before, save_i, save_st) = (st.in_code(), i, st);
            let Some(b) = next_code_byte_tracked(bytes, &mut i, &mut st, false, &mut saw_comment) else { break };
            if !in_code_before || !st.in_code() { prev_ident = false; continue; }
            match b {
                b'{' | b'[' | b'(' => depth += 1,
                b'}' | b']' | b')' => depth = depth.saturating_sub(1),
                b'@' | b'p' | b'P' if depth == 0 && !prev_ident => {
                    if let Some(decl) = parse_prefix_decl_at(bytes, save_i, save_st) {
                        if len < MAX_CACHED_PREFIXES { decls[len] = decl; len += 1; } else { overflow = true; }
                    }
                }
                _ => {}
            }
            prev_ident = is_ident_byte(b);
        }
        Self { decls, len, overflow, saw_comment }
    }
}

/// Resolves namespaced terms using a pre-collected [`PrefixTable`], falling back on overflow.
pub(crate) fn has_namespaced_term_cached(
    bytes: &[u8], table: &PrefixTable, ns: &[u8], default_alias: &[u8], local: &[u8], check_splice: bool,
) -> bool {
    if table.overflow {
        return has_namespaced_term(bytes, ns, default_alias, local, check_splice);
    }
    let eff_splice = check_splice && table.saw_comment;
    if has_full_iri_term_tracked(bytes, ns, local, false).0
        || (eff_splice && has_full_iri_term_tracked(bytes, ns, local, true).0)
    {
        return true;
    }
    let mut default_rebound = false;
    for decl in &table.decls[..table.len] {
        if decl.alias() == default_alias && decl.iri() != ns { default_rebound = true; }
        if decl.iri() == ns
            && (has_code_parts(bytes, &[decl.alias(), b":", local], false)
                || (eff_splice && has_code_parts(bytes, &[decl.alias(), b":", local], true)))
        {
            return true;
        }
    }
    !default_rebound
        && (has_code_parts(bytes, &[default_alias, b":", local], false)
            || (eff_splice && has_code_parts(bytes, &[default_alias, b":", local], true)))
}

/// Resolves top-level `@prefix`/`PREFIX` declarations (including empty default `:`) over
/// the comment-stripped stream and checks `<alias>:<local>` and full `<ns><local>` IRIs.
pub fn has_namespaced_term(
    bytes: &[u8], ns: &[u8], default_alias: &[u8], local: &[u8], check_splice: bool,
) -> bool {
    let (hit, saw_comment) = has_full_iri_term_tracked(bytes, ns, local, false);
    if hit || (check_splice && saw_comment && has_full_iri_term_tracked(bytes, ns, local, true).0) {
        return true;
    }
    let eff_splice = check_splice && saw_comment;
    let (mut i, mut st, mut prev_ident, mut default_rebound, mut depth) =
        (0usize, LexState::default(), false, false, 0usize);
    while i < bytes.len() {
        let (in_code_before, save_i, save_st) = (st.in_code(), i, st);
        let Some(b) = next_code_byte(bytes, &mut i, &mut st, false) else { break };
        if !in_code_before || !st.in_code() { prev_ident = false; continue; }
        match b {
            b'{' | b'[' | b'(' => depth += 1,
            b'}' | b']' | b')' => depth = depth.saturating_sub(1),
            b'@' | b'p' | b'P' if depth == 0 && !prev_ident => {
                if let Some(decl) = parse_prefix_decl_at(bytes, save_i, save_st) {
                    if decl.alias() == default_alias && decl.iri() != ns { default_rebound = true; }
                    if decl.iri() == ns
                        && (has_code_parts(bytes, &[decl.alias(), b":", local], false)
                            || (eff_splice && has_code_parts(bytes, &[decl.alias(), b":", local], true)))
                    {
                        return true;
                    }
                }
            }
            _ => {}
        }
        prev_ident = is_ident_byte(b);
    }
    !default_rebound
        && (has_code_parts(bytes, &[default_alias, b":", local], false)
            || (eff_splice && has_code_parts(bytes, &[default_alias, b":", local], true)))
}

/// Whitespace-compacted, comment-stripped match catching `"46, XX"`, `"46 , XY"`, `"2n = 24"`.
pub fn contains_ws_compacted_mode(bytes: &[u8], needle: &[u8], cs: bool, splice: bool) -> bool {
    let mut n_compact = [0u8; MAX_LIT_LEN];
    let mut n_len = 0usize;
    for &b in needle {
        if !b.is_ascii_whitespace() {
            if n_len >= MAX_LIT_LEN { return false; }
            n_compact[n_len] = if cs { b } else { b.to_ascii_lowercase() };
            n_len += 1;
        }
    }
    if n_len == 0 || bytes.is_empty() { return false; }
    let pat = &n_compact[..n_len];
    let (mut i, mut st) = (0usize, LexState::default());
    while i < bytes.len() {
        let (save_i, save_st) = (i, st);
        let Some(b) = next_code_byte(bytes, &mut i, &mut st, splice) else { break };
        if b.is_ascii_whitespace() { continue; }
        let bc = if cs { b } else { b.to_ascii_lowercase() };
        if bc != pat[0] { continue; }
        let (mut mi, mut mst, mut pi) = (save_i, save_st, 0usize);
        while pi < pat.len() {
            let Some(hb) = next_code_byte(bytes, &mut mi, &mut mst, splice) else { break };
            if hb.is_ascii_whitespace() { continue; }
            let hbc = if cs { hb } else { hb.to_ascii_lowercase() };
            if hbc != pat[pi] { break; }
            pi += 1;
        }
        if pi == pat.len() { return true; }
    }
    false
}

/// Checks `@lang` tags strictly in Turtle language-tag position right after a closing `"`.
pub fn has_turtle_lang_tag(bytes: &[u8], tag: &[u8]) -> bool {
    if tag.is_empty() || tag[0] != b'@' || bytes.is_empty() { return false; }
    let (mut i, mut st) = (0usize, LexState::default());
    while i < bytes.len() {
        let was_str = st.in_str || st.in_triple_str;
        let Some(b) = next_code_byte(bytes, &mut i, &mut st, false) else { break };
        if was_str && !st.in_str && !st.in_triple_str && b == b'"' {
            let (mut mi, mut mst, mut ok) = (i, st, true);
            for &tb in tag {
                let Some(hb) = next_code_byte(bytes, &mut mi, &mut mst, false) else { ok = false; break };
                if hb != tb { ok = false; break; }
            }
            if ok && match next_code_byte(bytes, &mut mi, &mut mst, false) {
                None => true,
                Some(nb) => is_token_boundary_byte(nb),
            } {
                return true;
            }
        }
    }
    false
}

fn is_catch_all_predicate(pred: &[u8]) -> bool {
    if pred.is_empty() { return true; }
    let trimmed = pred.strip_suffix(b">").unwrap_or(pred);
    let local = trimmed.rsplit(|&b| matches!(b, b':' | b'#' | b'/')).next().unwrap_or(trimmed);
    CATCH_ALL_LOCAL_PREDS.iter().any(|bad| local.eq_ignore_ascii_case(bad))
}

fn bytes_contains_sub(hay: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && needle.len() <= hay.len() && hay.windows(needle.len()).any(|w| w == needle)
}

fn trim_ascii(mut s: &[u8]) -> &[u8] {
    while let Some(&f) = s.first() { if f.is_ascii_whitespace() { s = &s[1..]; } else { break; } }
    while let Some(&l) = s.last() { if l.is_ascii_whitespace() { s = &s[..s.len() - 1]; } else { break; } }
    s
}

/// Counts required `botanical_traits` / `bio_class_tokens` matched either as a QName/IRI token
/// outside quotes OR as the exact sole value of a quoted string literal under a non-catch-all
/// predicate (rejecting stuffing > 1 distinct required token into a single quoted string).
pub fn count_anti_sub_tokens(
    bytes: &[u8], target_tokens: &[&str], required_a: &[&str], required_b: &[&str],
) -> usize {
    let mut matched = [false; 64];
    let target_len = target_tokens.len().min(64);
    let (mut i, mut st, mut prev_bound) = (0usize, LexState::default(), true);
    let (mut last_pred, mut pred_len) = ([0u8; MAX_PRED_LEN], 0usize);
    let (mut cur_tok, mut cur_len) = ([0u8; MAX_PRED_LEN], 0usize);
    let mut is_first_after_sep = true;
    while i < bytes.len() {
        let (in_code_before, save_i, save_st) = (st.in_code(), i, st);
        let Some(b) = next_code_byte(bytes, &mut i, &mut st, false) else { break };
        if !in_code_before { continue; }
        if b == b'<' && st.in_iri {
            let (mut iri_buf, mut iri_len) = ([0u8; MAX_PRED_LEN], 0usize);
            while let Some(ib) = next_code_byte(bytes, &mut i, &mut st, false) {
                if !st.in_iri { break; }
                if iri_len < MAX_PRED_LEN { iri_buf[iri_len] = ib; iri_len += 1; }
            }
            let iri = &iri_buf[..iri_len];
            if is_first_after_sep && iri_len > 0 {
                last_pred[..iri_len].copy_from_slice(iri);
                pred_len = iri_len;
                is_first_after_sep = false;
            }
            for idx in 0..target_len {
                let tok = target_tokens[idx].as_bytes();
                if !tok.is_empty() && bytes_contains_sub(iri, tok) {
                    if let Some(pos) = iri.windows(tok.len()).position(|w| w == tok) {
                        let s_ok = pos == 0 || is_token_boundary_byte(iri[pos - 1]);
                        let e_ok = pos + tok.len() == iri.len() || is_token_boundary_byte(iri[pos + tok.len()]);
                        if s_ok && e_ok { matched[idx] = true; }
                    }
                }
            }
            cur_len = 0; prev_bound = true; continue;
        }
        if b == b'"' && (st.in_str || st.in_triple_str) {
            if cur_len > 0 && is_first_after_sep {
                last_pred[..cur_len].copy_from_slice(&cur_tok[..cur_len]);
                pred_len = cur_len;
                cur_len = 0;
            }
            let (mut lit, mut lit_len, mut overflow) = ([0u8; MAX_LIT_LEN], 0usize, false);
            while let Some(lb) = next_code_byte(bytes, &mut i, &mut st, false) {
                if !st.in_str && !st.in_triple_str && lb == b'"' { break; }
                if lit_len < MAX_LIT_LEN { lit[lit_len] = lb; lit_len += 1; } else { overflow = true; }
            }
            if !overflow && !is_catch_all_predicate(&last_pred[..pred_len]) {
                let val = trim_ascii(&lit[..lit_len]);
                let distinct_hits = required_a.iter().chain(required_b.iter())
                    .filter(|t| !t.is_empty() && bytes_contains_sub(val, t.as_bytes())).count();
                if distinct_hits <= 1 {
                    for idx in 0..target_len {
                        let tok = target_tokens[idx];
                        if !tok.is_empty() && val == tok.as_bytes() { matched[idx] = true; }
                    }
                }
            }
            is_first_after_sep = false; prev_bound = true; continue;
        }
        if !st.in_code() { continue; }
        if matches!(b, b';' | b'.' | b'{' | b'}' | b'[' | b']') {
            pred_len = 0; cur_len = 0; is_first_after_sep = true; prev_bound = true; continue;
        }
        if b == b',' { cur_len = 0; is_first_after_sep = false; prev_bound = true; continue; }
        if b.is_ascii_whitespace() {
            if cur_len > 0 {
                if is_first_after_sep && cur_tok[..cur_len].contains(&b':') {
                    last_pred[..cur_len].copy_from_slice(&cur_tok[..cur_len]);
                    pred_len = cur_len;
                    is_first_after_sep = false;
                }
                cur_len = 0;
            }
            prev_bound = true; continue;
        }
        if cur_len < MAX_PRED_LEN { cur_tok[cur_len] = b; cur_len += 1; }
        if prev_bound {
            for idx in 0..target_len {
                let tok = target_tokens[idx];
                if tok.is_empty() || tok.as_bytes()[0] != b { continue; }
                let (mut mi, mut mst, mut ok) = (save_i, save_st, true);
                for &tb in tok.as_bytes() {
                    let before = mst.in_code();
                    let Some(hb) = next_code_byte(bytes, &mut mi, &mut mst, false) else { ok = false; break };
                    if !before || !mst.in_code() || hb != tb { ok = false; break; }
                }
                if ok && match next_code_byte(bytes, &mut mi, &mut mst, false) {
                    None => true, Some(nb) => is_token_boundary_byte(nb),
                } {
                    matched[idx] = true;
                }
            }
        }
        prev_bound = is_token_boundary_byte(b);
    }
    matched[..target_len].iter().filter(|&&m| m).count()
}
