// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! VibeScript CSS-replacement design tokens, media capability queries, and
//! dual-target rule/stylesheet compiler (`ui.theme`, `ui.tokens`, `ui.media`, `ui.rule`, `ui.stylesheet`).

use crate::error::{DiagCode, Diagnostic};
use crate::span::Span;
use crate::value::Value;
use std::collections::BTreeMap;

pub(super) fn as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::F64(f) => Some(*f),
        Value::I64(i) => Some(*i as f64),
        Value::U64(u) => Some(*u as f64),
        _ => None,
    }
}

pub(super) fn as_str(v: &Value) -> Option<&str> {
    match v {
        Value::String(s) => Some(s.as_str()),
        _ => None,
    }
}

pub(super) fn as_bool(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        _ => None,
    }
}

pub(super) fn as_record(v: &Value) -> Option<&BTreeMap<String, Value>> {
    match v {
        Value::Record(m) => Some(m),
        _ => None,
    }
}

pub(super) fn rec(entries: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (k, v) in entries {
        map.insert(k.to_string(), v);
    }
    Value::Record(map)
}

pub(super) fn err(span: Span, msg: impl Into<String>) -> Diagnostic {
    Diagnostic::new(DiagCode::E600, span, msg.into())
}

pub(super) fn merge_with_defaults(defaults: Vec<(&str, Value)>, overrides: Option<&Value>) -> Value {
    let mut map = BTreeMap::new();
    for (k, v) in defaults {
        map.insert(k.to_string(), v);
    }
    if let Some(Value::Record(ov)) = overrides {
        for (k, v) in ov {
            map.insert(k.clone(), v.clone());
        }
    }
    Value::Record(map)
}

fn is_safe_ident(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= 64
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn is_safe_selector(raw: &str) -> bool {
    let s = raw.trim();
    if s.is_empty() || s.len() > 480 {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    if s.contains(['{', '}', ';', '<', '\\', '\n', '\r'])
        || lower.contains("@import")
        || lower.contains("javascript:")
        || lower.contains("expression(")
    {
        return false;
    }
    s.bytes().all(|b| {
        b.is_ascii_alphanumeric()
            || matches!(
                b,
                b' ' | b'#'
                    | b'.'
                    | b'-'
                    | b'_'
                    | b':'
                    | b'>'
                    | b','
                    | b'['
                    | b']'
                    | b'='
                    | b'"'
                    | b'\''
                    | b'('
                    | b')'
                    | b'*'
                    | b'+'
                    | b'~'
                    | b'^'
                    | b'$'
            )
    })
}

fn is_safe_prop(raw: &str) -> bool {
    let s = raw.trim();
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn is_safe_value(raw: &str) -> bool {
    let s = raw.trim();
    if s.is_empty() || s.len() > 320 {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    !s.contains(['{', '}', ';', '<', '>', '\\', '\n', '\r'])
        && !lower.contains("javascript:")
        && !lower.contains("expression(")
        && !lower.contains("url(")
}

fn format_decl_value(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => is_safe_value(s).then(|| s.trim().to_string()),
        Value::I64(i) => Some(i.to_string()),
        Value::U64(u) => Some(u.to_string()),
        Value::F64(f) if f.is_finite() => Some(format!("{f}")),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn eval_ui_media(args: &[Value]) -> Value {
    let ctx = args.first().and_then(as_record);
    let get_f = |k: &str, d: f64| ctx.and_then(|m| m.get(k)).and_then(as_f64).unwrap_or(d);
    let get_b = |k: &str, d: bool| ctx.and_then(|m| m.get(k)).and_then(as_bool).unwrap_or(d);
    let vw = get_f("vw", 1440.0).max(240.0);
    let vh = get_f("vh", 900.0).max(240.0);
    let is_landscape_phone = vw <= 960.0 && vh <= 500.0;
    let is_portrait_mobile = !is_landscape_phone && vw <= 820.0;
    let is_mobile = is_landscape_phone || is_portrait_mobile;
    let is_tablet = !is_mobile && vw <= 1180.0;
    let is_ultrawide = vw >= 1920.0;
    let is_desktop = !is_mobile && !is_tablet;
    let breakpoint = if is_landscape_phone {
        "landscape_phone"
    } else if is_portrait_mobile {
        "portrait_mobile"
    } else if is_tablet {
        "tablet"
    } else if is_ultrawide {
        "ultrawide"
    } else {
        "desktop"
    };
    let active_input = ctx.and_then(|m| m.get("active_input")).and_then(as_str).unwrap_or("mouse");
    let is_touch = get_b("is_touch", active_input == "touch");
    let density = get_f("density_scale", if is_mobile { 0.9 } else { 1.0 }).clamp(0.5, 2.0);
    rec(vec![
        ("kind", Value::String("ui.media".into())),
        ("vw", Value::F64(vw)),
        ("vh", Value::F64(vh)),
        ("breakpoint", Value::String(breakpoint.into())),
        ("is_landscape_phone", Value::Bool(is_landscape_phone)),
        ("is_portrait_mobile", Value::Bool(is_portrait_mobile)),
        ("is_mobile", Value::Bool(is_mobile)),
        ("is_tablet", Value::Bool(is_tablet)),
        ("is_desktop", Value::Bool(is_desktop)),
        ("is_touch", Value::Bool(is_touch)),
        ("reduced_motion", Value::Bool(get_b("reduced_motion", false))),
        ("clean_view", Value::Bool(get_b("clean_view", false))),
        ("embed_mode", Value::Bool(get_b("embed_mode", false))),
        ("diag", Value::Bool(get_b("diag", false))),
        ("historical_realm", Value::Bool(get_b("historical_realm", false))),
        ("safe_top", Value::F64(get_f("safe_top", 0.0).max(0.0))),
        ("safe_right", Value::F64(get_f("safe_right", 0.0).max(0.0))),
        ("safe_bottom", Value::F64(get_f("safe_bottom", 0.0).max(0.0))),
        ("safe_left", Value::F64(get_f("safe_left", 0.0).max(0.0))),
        ("density_scale", Value::F64(density)),
    ])
}

fn eval_ui_tokens(args: &[Value]) -> Value {
    let reduced = args
        .first()
        .and_then(as_record)
        .and_then(|m| m.get("reduced_motion"))
        .and_then(as_bool)
        .unwrap_or(false);
    let mut tok = merge_with_defaults(
        vec![
            ("kind", Value::String("ui.tokens".into())),
            ("bg", Value::String("#0a1a15".into())),
            ("panel", Value::String("rgba(10, 26, 21, 0.92)".into())),
            ("panel_alt", Value::String("rgba(16, 44, 36, 0.86)".into())),
            ("border", Value::String("rgba(182, 222, 196, 0.28)".into())),
            ("accent", Value::String("#dfc077".into())),
            ("accent_ink", Value::String("#0e1714".into())),
            ("mint", Value::String("#6ee7b7".into())),
            ("ink", Value::String("#f4f1e6".into())),
            ("ink_muted", Value::String("#c2d1c4".into())),
            ("radius_sm", Value::String("8px".into())),
            ("radius_md", Value::String("12px".into())),
            ("radius_lg", Value::String("16px".into())),
            ("radius_pill", Value::String("999px".into())),
            ("glass_blur", Value::String("blur(16px) saturate(145%)".into())),
            ("space_1", Value::String("4px".into())),
            ("space_2", Value::String("8px".into())),
            ("space_3", Value::String("12px".into())),
            ("space_4", Value::String("16px".into())),
            ("z_hud", Value::I64(24)),
            ("z_drawer", Value::I64(30)),
            ("z_modal", Value::I64(48)),
            ("z_orb", Value::I64(950)),
            ("font_sans", Value::String("system-ui, -apple-system, Segoe UI, sans-serif".into())),
            ("font_serif", Value::String("Georgia, serif".into())),
            ("font_mono", Value::String("ui-monospace, SFMono-Regular, Menlo, monospace".into())),
            ("motion_fast", Value::String("120ms".into())),
            ("motion_med", Value::String("180ms".into())),
            ("reduced_motion", Value::Bool(reduced)),
        ],
        args.first(),
    );
    if reduced {
        if let Value::Record(ref mut m) = tok {
            m.insert("motion_fast".into(), Value::String("0ms".into()));
            m.insert("motion_med".into(), Value::String("0ms".into()));
        }
    }
    tok
}

fn push_decls(out: &mut String, decls: &BTreeMap<String, Value>, important: bool) -> Result<(), String> {
    let suffix = if important { " !important" } else { "" };
    for (prop, val) in decls {
        if !is_safe_prop(prop) {
            return Err(format!("ui.stylesheet: unsafe CSS property '{prop}'"));
        }
        let v = format_decl_value(val).ok_or_else(|| format!("ui.stylesheet: unsafe value for '{prop}'"))?;
        out.push_str(prop);
        out.push(':');
        out.push_str(&v);
        out.push_str(suffix);
        out.push(';');
    }
    Ok(())
}

fn emit_state_rules(
    css: &mut String,
    sel: &str,
    states: &BTreeMap<String, Value>,
    important: bool,
    span: Span,
) -> Result<(), Diagnostic> {
    for (st_key, st_val) in states {
        if st_key == "data" {
            if let Some(data_map) = as_record(st_val) {
                for (suf, dval) in data_map {
                    let full_sel = format!("{sel}{suf}");
                    if !is_safe_selector(&full_sel) {
                        return Err(err(span, format!("ui.stylesheet: unsafe state selector '{full_sel}'")));
                    }
                    if let Some(dm) = as_record(dval) {
                        css.push_str(&full_sel);
                        css.push('{');
                        push_decls(css, dm, important).map_err(|m| err(span, m))?;
                        css.push('}');
                    }
                }
            }
            continue;
        }
        let pseudo = match st_key.as_str() {
            "hover" => ":hover",
            "active" => ":active",
            "focus" => ":focus",
            "focus_visible" => ":focus-visible",
            "focus_not_visible" => ":focus:not(:focus-visible)",
            "pressed" => "[aria-pressed=\"true\"]",
            "current" => "[aria-current=\"true\"]",
            "expanded" => "[aria-expanded=\"true\"]",
            "disabled" => ":disabled",
            "hidden" => "[hidden]",
            "open" => "[open]",
            "not_open" => ":not([open])",
            _ => return Err(err(span, format!("ui.stylesheet: unknown state '{st_key}'"))),
        };
        if let Some(dm) = as_record(st_val) {
            let full_sel = sel.split(',').map(|p| format!("{}{pseudo}", p.trim())).collect::<Vec<_>>().join(",");
            if !is_safe_selector(&full_sel) {
                return Err(err(span, format!("ui.stylesheet: unsafe selector '{full_sel}'")));
            }
            css.push_str(&full_sel);
            css.push('{');
            push_decls(css, dm, important || st_key == "hidden").map_err(|m| err(span, m))?;
            css.push('}');
        }
    }
    Ok(())
}

fn emit_keyframes(css: &mut String, kfs: &BTreeMap<String, Value>, span: Span) -> Result<(), Diagnostic> {
    for (name, stops) in kfs {
        if !is_safe_ident(name) {
            return Err(err(span, format!("ui.stylesheet: unsafe keyframe name '{name}'")));
        }
        if let Some(sm) = as_record(stops) {
            css.push_str("@keyframes ");
            css.push_str(name);
            css.push('{');
            for (stop, sdecls) in sm {
                let st_tok = match stop.as_str() {
                    "from" | "0%" => "from",
                    "half" | "50%" => "50%",
                    "to" | "100%" => "to",
                    other if other.ends_with('%') && other[..other.len() - 1].chars().all(|c| c.is_ascii_digit()) => other,
                    _ => return Err(err(span, format!("ui.stylesheet: unsafe keyframe stop '{stop}'"))),
                };
                if let Some(dm) = as_record(sdecls) {
                    css.push_str(st_tok);
                    css.push('{');
                    push_decls(css, dm, false).map_err(|m| err(span, m))?;
                    css.push('}');
                }
            }
            css.push('}');
        }
    }
    Ok(())
}

fn eval_ui_stylesheet(args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let tokens = args.first().and_then(as_record).ok_or_else(|| err(span, "ui.stylesheet expects (tokens, rules)"))?;
    let rules = match args.get(1) {
        Some(Value::List(xs)) => xs,
        _ => return Err(err(span, "ui.stylesheet expects (tokens, rules) List")),
    };
    let reduced = tokens.get("reduced_motion").and_then(as_bool).unwrap_or(false);
    let mut css = String::with_capacity(4096);
    css.push_str(":root{");
    for (k, v) in tokens {
        if matches!(k.as_str(), "kind" | "reduced_motion") || !is_safe_ident(k) {
            continue;
        }
        if let Some(fv) = format_decl_value(v) {
            css.push_str("--vibe-");
            css.push_str(&k.replace('_', "-"));
            css.push(':');
            css.push_str(&fv);
            css.push(';');
        }
    }
    css.push('}');
    let mut active_rules = Vec::new();
    for r in rules {
        let Some(rm) = as_record(r) else { continue };
        if !rm.get("active").and_then(as_bool).unwrap_or(true) {
            continue;
        }
        let sel = rm.get("selector").and_then(as_str).ok_or_else(|| err(span, "ui.rule missing selector"))?;
        if !is_safe_selector(sel) {
            return Err(err(span, format!("ui.stylesheet: rejected unsafe selector '{sel}'")));
        }
        let important = rm.get("important").and_then(as_bool).unwrap_or(false);
        if let Some(base) = rm.get("base").and_then(as_record) {
            if !base.is_empty() {
                css.push_str(sel);
                css.push('{');
                push_decls(&mut css, base, important).map_err(|m| err(span, m))?;
                css.push('}');
            }
        }
        if let Some(states) = rm.get("states").and_then(as_record) {
            emit_state_rules(&mut css, sel, states, important, span)?;
        }
        if !reduced {
            if let Some(kfs) = rm.get("keyframes").and_then(as_record) {
                emit_keyframes(&mut css, kfs, span)?;
            }
        }
        active_rules.push(r.clone());
    }
    if reduced {
        css.push_str("*,*::before,*::after{transition:none !important;animation:none !important;}");
    }
    Ok(rec(vec![
        ("kind", Value::String("ui.stylesheet".into())),
        ("engine", Value::String("vibescript-0.2".into())),
        ("tokens", Value::Record(tokens.clone())),
        ("rule_count", Value::I64(active_rules.len() as i64)),
        ("rules", Value::List(active_rules)),
        ("css_text", Value::String(css)),
    ]))
}

/// Dispatch `ui.theme`, `ui.tokens`, `ui.media`, `ui.rule`, and `ui.stylesheet`.
pub(super) fn call_ui_style(path: &str, args: &[Value], span: Span) -> Result<Option<Value>, Diagnostic> {
    match path {
        "ui.theme" => Ok(Some(merge_with_defaults(
            vec![
                ("kind", Value::String("ui.theme".into())),
                ("bg", Value::String("#0a0f18".into())),
                ("panel", Value::String("#121c2c".into())),
                ("border", Value::String("#334c6b".into())),
                ("accent", Value::String("#28dec4".into())),
                ("ink", Value::String("#eef4fa".into())),
                ("radius", Value::F64(12.0)),
                ("density", Value::String("balanced".into())),
                ("glass", Value::String("frosted".into())),
            ],
            args.first(),
        ))),
        "ui.tokens" => Ok(Some(eval_ui_tokens(args))),
        "ui.media" => Ok(Some(eval_ui_media(args))),
        "ui.rule" => {
            let selector = args.first().and_then(as_str).ok_or_else(|| err(span, "ui.rule expects (selector, base, opts)"))?;
            if !is_safe_selector(selector) {
                return Err(err(span, format!("ui.rule: rejected unsafe selector '{selector}'")));
            }
            let base = args.get(1).cloned().unwrap_or_else(|| rec(vec![]));
            let opts = args.get(2).and_then(as_record);
            Ok(Some(rec(vec![
                ("kind", Value::String("ui.rule".into())),
                ("selector", Value::String(selector.into())),
                ("active", Value::Bool(opts.and_then(|m| m.get("when")).and_then(as_bool).unwrap_or(true))),
                ("important", Value::Bool(opts.and_then(|m| m.get("important")).and_then(as_bool).unwrap_or(false))),
                ("base", base),
                ("states", opts.and_then(|m| m.get("states")).cloned().unwrap_or_else(|| rec(vec![]))),
                ("keyframes", opts.and_then(|m| m.get("keyframes")).cloned().unwrap_or_else(|| rec(vec![]))),
            ])))
        }
        "ui.stylesheet" => Ok(Some(eval_ui_stylesheet(args, span)?)),
        _ => Ok(None),
    }
}
