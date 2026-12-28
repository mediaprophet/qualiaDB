// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! VibeScript UI layout containers, spring motion, collision-free de-overlapping,
//! and intrinsic/flex/wrap layout tree solver (`ui.box`, `ui.row`, `ui.col`, `ui.grid`,
//! `ui.state`, `ui.spring`, `ui.solve`, `ui.avoid_overlap`).

use super::ui_style_layout::{as_bool, as_f64, as_record, as_str, err, merge_with_defaults, rec};
use crate::error::Diagnostic;
use crate::span::Span;
use crate::value::Value;
use std::collections::BTreeMap;

fn child_dim(m: &BTreeMap<String, Value>, short: &str, long: &str) -> f64 {
    m.get(short).or_else(|| m.get(long)).and_then(as_f64).unwrap_or(0.0)
}

fn clamp_opt(v: f64, min_v: Option<f64>, max_v: Option<f64>) -> f64 {
    let lo = min_v.unwrap_or(0.0).max(0.0);
    let hi = max_v.filter(|x| *x >= lo).unwrap_or(f64::INFINITY);
    v.clamp(lo, hi)
}

fn rect_xywh(m: &BTreeMap<String, Value>) -> (f64, f64, f64, f64) {
    (
        m.get("x").and_then(as_f64).unwrap_or(0.0),
        m.get("y").and_then(as_f64).unwrap_or(0.0),
        child_dim(m, "w", "width"),
        child_dim(m, "h", "height"),
    )
}

fn make_layout_node(kind: &str, dir: &str, args: &[Value]) -> Value {
    let mut node = merge_with_defaults(
        vec![
            ("kind", Value::String(kind.into())),
            ("direction", Value::String(dir.into())),
            ("gap", Value::F64(12.0)),
            ("padding", Value::F64(16.0)),
            ("columns", Value::I64(if kind == "grid" { 3 } else { 0 })),
            ("radius", Value::F64(12.0)),
            ("clip", Value::Bool(true)),
            ("wrap", Value::Bool(false)),
            ("children", Value::List(Vec::new())),
        ],
        args.first(),
    );
    if let (Value::Record(ref mut map), Some(Value::List(children))) = (&mut node, args.get(1)) {
        map.insert("children".to_string(), Value::List(children.clone()));
    }
    node
}

fn solve_row_flow(children: &[Value], vw: f64, pad: f64, gap: f64, inner_w: f64, inner_h: f64, wrap: bool) -> (Vec<Value>, f64) {
    let total_gap = gap * (children.len().saturating_sub(1) as f64);
    let mut fixed_sum = 0.0;
    let mut flex_sum = 0.0;
    for c in children {
        if let Some(m) = as_record(c) {
            let rw = child_dim(m, "w", "width");
            if rw > 0.0 {
                fixed_sum += clamp_opt(rw, m.get("min_w").and_then(as_f64), m.get("max_w").and_then(as_f64));
            } else {
                flex_sum += m.get("flex").and_then(as_f64).unwrap_or(1.0).max(0.0);
            }
        }
    }
    let rem = (inner_w - fixed_sum - total_gap).max(0.0);
    let (mut cursor_x, mut cursor_y, mut line_h, mut line) = (pad, pad, 0.0_f64, 0_i64);
    let mut out = Vec::with_capacity(children.len());
    for (idx, child) in children.iter().enumerate() {
        let m = as_record(child);
        let rw = m.map(|m| child_dim(m, "w", "width")).unwrap_or(0.0);
        let rh = m.map(|m| child_dim(m, "h", "height")).unwrap_or(0.0);
        let fl = m.and_then(|m| m.get("flex")).and_then(as_f64).unwrap_or(1.0).max(0.0);
        let min_w = m.and_then(|m| m.get("min_w")).and_then(as_f64);
        let max_w = m.and_then(|m| m.get("max_w")).and_then(as_f64);
        let cw = if rw > 0.0 {
            clamp_opt(rw, min_w, max_w)
        } else if wrap && flex_sum > 0.0 {
            clamp_opt(inner_w / (children.len() as f64), min_w, max_w)
        } else if flex_sum > 0.0 {
            clamp_opt(rem * (fl / flex_sum), min_w, max_w)
        } else {
            (inner_w / (children.len() as f64)).max(1.0)
        };
        let ch = if rh > 0.0 {
            clamp_opt(rh, m.and_then(|m| m.get("min_h")).and_then(as_f64), m.and_then(|m| m.get("max_h")).and_then(as_f64))
        } else {
            inner_h
        };
        if wrap && cursor_x > pad && cursor_x + cw > vw - pad + 0.5 {
            cursor_x = pad;
            cursor_y += line_h + gap;
            line_h = 0.0;
            line += 1;
        }
        let id = m.and_then(|m| m.get("id")).cloned().unwrap_or(Value::I64((idx + 1) as i64));
        out.push(rec(vec![
            ("id", id),
            ("x", Value::F64(cursor_x)),
            ("y", Value::F64(cursor_y)),
            ("width", Value::F64(cw)),
            ("height", Value::F64(ch)),
            ("line", Value::I64(line)),
        ]));
        cursor_x += cw + gap;
        line_h = line_h.max(ch);
    }
    (out, cursor_y + line_h + pad)
}

fn solve_col_flow(children: &[Value], pad: f64, gap: f64, inner_w: f64, inner_h: f64) -> (Vec<Value>, f64) {
    let total_gap = gap * (children.len().saturating_sub(1) as f64);
    let mut fixed_sum = 0.0;
    let mut flex_sum = 0.0;
    for c in children {
        if let Some(m) = as_record(c) {
            let rh = child_dim(m, "h", "height");
            if rh > 0.0 {
                fixed_sum += clamp_opt(rh, m.get("min_h").and_then(as_f64), m.get("max_h").and_then(as_f64));
            } else {
                flex_sum += m.get("flex").and_then(as_f64).unwrap_or(1.0).max(0.0);
            }
        }
    }
    let rem = (inner_h - fixed_sum - total_gap).max(0.0);
    let mut y = pad;
    let mut out = Vec::with_capacity(children.len());
    for (idx, child) in children.iter().enumerate() {
        let m = as_record(child);
        let rw = m.map(|m| child_dim(m, "w", "width")).unwrap_or(0.0);
        let rh = m.map(|m| child_dim(m, "h", "height")).unwrap_or(0.0);
        let fl = m.and_then(|m| m.get("flex")).and_then(as_f64).unwrap_or(1.0).max(0.0);
        let cw = if rw > 0.0 { rw.min(inner_w) } else { inner_w };
        let ch = if rh > 0.0 {
            clamp_opt(rh, m.and_then(|m| m.get("min_h")).and_then(as_f64), m.and_then(|m| m.get("max_h")).and_then(as_f64))
        } else if flex_sum > 0.0 {
            clamp_opt(rem * (fl / flex_sum), m.and_then(|m| m.get("min_h")).and_then(as_f64), m.and_then(|m| m.get("max_h")).and_then(as_f64))
        } else {
            (inner_h / (children.len() as f64)).max(1.0)
        };
        let id = m.and_then(|m| m.get("id")).cloned().unwrap_or(Value::I64((idx + 1) as i64));
        out.push(rec(vec![
            ("id", id),
            ("x", Value::F64(pad)),
            ("y", Value::F64(y)),
            ("width", Value::F64(cw)),
            ("height", Value::F64(ch)),
        ]));
        y += ch + gap;
    }
    (out, (y - gap + pad).max(pad * 2.0))
}

fn solve_layout_tree(node: &Value, vw: f64, vh: f64) -> Value {
    let map = as_record(node);
    let pad = map.and_then(|m| m.get("padding")).and_then(as_f64).unwrap_or(16.0).max(0.0);
    let gap = map.and_then(|m| m.get("gap")).and_then(as_f64).unwrap_or(12.0).max(0.0);
    let dir = map.and_then(|m| m.get("direction")).and_then(as_str).unwrap_or("column");
    let wrap = map.and_then(|m| m.get("wrap")).and_then(as_bool).unwrap_or(false);
    let cols = map
        .and_then(|m| m.get("columns").or_else(|| m.get("cols")))
        .and_then(as_f64)
        .map(|c| c.round().max(0.0) as usize)
        .unwrap_or(0);
    let children = map
        .and_then(|m| m.get("children"))
        .and_then(|v| match v { Value::List(items) => Some(items.as_slice()), _ => None })
        .unwrap_or(&[]);

    let inner_w = (vw - pad * 2.0).max(1.0);
    let inner_h = (vh - pad * 2.0).max(1.0);
    let (rects, content_h) = if children.is_empty() {
        (Vec::new(), pad * 2.0)
    } else if cols > 0 {
        let rows = children.len().div_ceil(cols).max(1);
        let cw = ((inner_w - gap * (cols.saturating_sub(1) as f64)) / (cols as f64)).max(1.0);
        let ch = ((inner_h - gap * (rows.saturating_sub(1) as f64)) / (rows as f64)).max(1.0);
        let rs = children.iter().enumerate().map(|(idx, child)| {
            let (r, c) = (idx / cols, idx % cols);
            let id = as_record(child).and_then(|m| m.get("id")).cloned().unwrap_or(Value::I64((idx + 1) as i64));
            rec(vec![
                ("id", id),
                ("x", Value::F64(pad + (c as f64) * (cw + gap))),
                ("y", Value::F64(pad + (r as f64) * (ch + gap))),
                ("width", Value::F64(cw)),
                ("height", Value::F64(ch)),
            ])
        }).collect();
        (rs, pad * 2.0 + (rows as f64) * ch + gap * (rows.saturating_sub(1) as f64))
    } else if dir == "row" {
        let has_intrinsic = children.iter().any(|c| {
            as_record(c).map(|m| child_dim(m, "w", "width") > 0.0 || child_dim(m, "h", "height") > 0.0 || m.contains_key("flex")).unwrap_or(false)
        });
        if wrap || has_intrinsic {
            solve_row_flow(children, vw, pad, gap, inner_w, inner_h, wrap)
        } else {
            let cw = ((inner_w - gap * (children.len().saturating_sub(1) as f64)) / (children.len() as f64)).max(1.0);
            let rs = children.iter().enumerate().map(|(idx, child)| {
                let id = as_record(child).and_then(|m| m.get("id")).cloned().unwrap_or(Value::I64((idx + 1) as i64));
                rec(vec![("id", id), ("x", Value::F64(pad + (idx as f64) * (cw + gap))), ("y", Value::F64(pad)), ("width", Value::F64(cw)), ("height", Value::F64(inner_h))])
            }).collect();
            (rs, pad * 2.0 + inner_h)
        }
    } else {
        solve_col_flow(children, pad, gap, inner_w, inner_h)
    };
    rec(vec![
        ("viewport_w", Value::F64(vw)),
        ("viewport_h", Value::F64(vh)),
        ("content_height", Value::F64(content_h)),
        ("engine", Value::String("etalon.ZeroHeapUiLayoutTree".into())),
        ("rects", Value::List(rects)),
    ])
}

fn eval_avoid_overlap(args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let raw = match args.first() {
        Some(Value::List(xs)) => xs,
        _ => return Err(err(span, "ui.avoid_overlap expects (rects, vw, vh, gap)")),
    };
    let vw = args.get(1).and_then(as_f64).unwrap_or(1440.0).max(1.0);
    let vh = args.get(2).and_then(as_f64).unwrap_or(900.0).max(1.0);
    let gap = args.get(3).and_then(as_f64).unwrap_or(8.0).max(0.0);

    let mut items: Vec<BTreeMap<String, Value>> = raw.iter().filter_map(|v| as_record(v).cloned()).collect();
    for _pass in 0..items.len().max(1) {
        for i in 0..items.len() {
            for j in (i + 1)..items.len() {
                let (ax, ay, aw, ah) = rect_xywh(&items[i]);
                let (bx, by, bw, bh) = rect_xywh(&items[j]);
                if aw <= 0.0 || ah <= 0.0 || bw <= 0.0 || bh <= 0.0 {
                    continue;
                }
                let ox = (ax + aw).min(bx + bw) - ax.max(bx);
                let oy = (ay + ah).min(by + bh) - ay.max(by);
                if ox > 0.0 && oy > 0.0 {
                    let a_lock = items[i].get("locked").and_then(as_bool).unwrap_or(false);
                    let b_lock = items[j].get("locked").and_then(as_bool).unwrap_or(false);
                    let move_idx = if b_lock && !a_lock { i } else { j };
                    let (ref_y, ref_h) = if move_idx == i { (by, bh) } else { (ay, ah) };
                    let (mw, mh) = if move_idx == i { (aw, ah) } else { (bw, bh) };
                    let anchor = items[move_idx].get("anchor").and_then(as_str).unwrap_or("top");
                    let new_y = if anchor == "bottom" {
                        (ref_y - mh - gap).max(0.0)
                    } else {
                        (ref_y + ref_h + gap).min((vh - mh).max(0.0))
                    };
                    let mx = items[move_idx].get("x").and_then(as_f64).unwrap_or(0.0);
                    items[move_idx].insert("y".into(), Value::F64(new_y));
                    items[move_idx].insert("x".into(), Value::F64(mx.clamp(0.0, (vw - mw).max(0.0))));
                }
            }
        }
    }
    Ok(Value::List(items.into_iter().map(Value::Record).collect()))
}

/// Dispatch `ui.box`, `ui.row`, `ui.col`, `ui.grid`, `ui.state`, `ui.spring`, `ui.solve`, and `ui.avoid_overlap`.
pub(super) fn call_ui_tree_solve(path: &str, args: &[Value], span: Span) -> Result<Option<Value>, Diagnostic> {
    match path {
        "ui.avoid_overlap" => Ok(Some(eval_avoid_overlap(args, span)?)),
        "ui.box" => Ok(Some(make_layout_node("box", "column", args))),
        "ui.row" => Ok(Some(make_layout_node("row", "row", args))),
        "ui.col" => Ok(Some(make_layout_node("col", "column", args))),
        "ui.grid" => Ok(Some(make_layout_node("grid", "grid", args))),
        "ui.state" => {
            let id = args.first().and_then(as_str).unwrap_or("node");
            Ok(Some(merge_with_defaults(
                vec![("kind", Value::String("ui.state".into())), ("id", Value::String(id.into()))],
                args.get(1),
            )))
        }
        "ui.spring" => {
            let cur = args.first().and_then(as_f64).unwrap_or(0.0);
            let target = args.get(1).and_then(as_f64).unwrap_or(cur);
            let stiffness = args.get(2).and_then(as_f64).unwrap_or(180.0).clamp(1.0, 2000.0);
            let damping = args.get(3).and_then(as_f64).unwrap_or(22.0).clamp(1.0, 200.0);
            let dt = args.get(4).and_then(as_f64).unwrap_or(0.016).clamp(0.0001, 0.1);
            let alpha = 1.0 - (-damping * dt * (stiffness / 180.0).sqrt()).exp();
            Ok(Some(Value::F64(cur + (target - cur) * alpha.clamp(0.0, 1.0))))
        }
        "ui.solve" => {
            let tree = args.first().ok_or_else(|| err(span, "ui.solve expects (tree, w, h)"))?;
            let vw = args.get(1).and_then(as_f64).unwrap_or(1024.0);
            let vh = args.get(2).and_then(as_f64).unwrap_or(640.0);
            Ok(Some(solve_layout_tree(tree, vw, vh)))
        }
        _ => Ok(None),
    }
}
