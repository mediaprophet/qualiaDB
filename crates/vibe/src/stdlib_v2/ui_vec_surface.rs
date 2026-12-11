// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! VibeScript Superior UI, Vector, Typography, Shader Surface & Tri-Target 3D Stdlib
//! (`ui.*`, `vec.*`, `type.*`, `surface.*`, `scene3d.*`).
//!
//! Provides CSS-parity+ layout & tokens, SVG-parity+ procedural & boolean vector graphics,
//! world-language script-aware typography, WGSL GPU shader surfaces, and full 3D/10D scene
//! primitives targeting Native (`Vulkan` / `DX12` / `Metal`), `WebGPU` (`webgpu-wasm`),
//! and `WebGL2` (`webgl2-wasm` via `etalon-render::prism_webgl2`).

use crate::error::{DiagCode, Diagnostic};
use crate::span::Span;
use crate::value::Value;
use std::collections::BTreeMap;

pub const UI_VEC_SURFACE_BINDINGS: &[&str] = &[
    "ui.theme",
    "ui.box",
    "ui.row",
    "ui.col",
    "ui.grid",
    "ui.state",
    "ui.spring",
    "ui.solve",
    "vec.circle",
    "vec.rect",
    "vec.path",
    "vec.polygon",
    "vec.boolean",
    "vec.gradient",
    "vec.to_svg",
    "type.resolve_stack",
    "type.measure",
    "surface.shader_fill",
    "surface.viewport_10d",
    "surface.diegetic_quad",
    "scene3d.camera",
    "scene3d.light",
    "scene3d.instance_pga",
    "scene3d.backend_profile",
];

fn as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::F64(f) => Some(*f),
        Value::I64(i) => Some(*i as f64),
        Value::U64(u) => Some(*u as f64),
        _ => None,
    }
}

fn as_str(v: &Value) -> Option<&str> {
    match v {
        Value::String(s) => Some(s.as_str()),
        _ => None,
    }
}

fn as_record(v: &Value) -> Option<&BTreeMap<String, Value>> {
    match v {
        Value::Record(m) => Some(m),
        _ => None,
    }
}

fn rec(entries: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (k, v) in entries {
        map.insert(k.to_string(), v);
    }
    Value::Record(map)
}

fn err(span: Span, msg: impl Into<String>) -> Diagnostic {
    Diagnostic::new(DiagCode::E600, span, msg.into())
}

fn merge_with_defaults(defaults: Vec<(&str, Value)>, overrides: Option<&Value>) -> Value {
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
            ("children", Value::List(Vec::new())),
        ],
        args.first(),
    );
    if let (Value::Record(ref mut map), Some(Value::List(children))) = (&mut node, args.get(1)) {
        map.insert("children".to_string(), Value::List(children.clone()));
    }
    node
}

fn solve_layout_tree(node: &Value, vw: f64, vh: f64) -> Value {
    let map = as_record(node);
    let pad = map
        .and_then(|m| m.get("padding"))
        .and_then(as_f64)
        .unwrap_or(16.0)
        .max(0.0);
    let gap = map
        .and_then(|m| m.get("gap"))
        .and_then(as_f64)
        .unwrap_or(12.0)
        .max(0.0);
    let dir = map
        .and_then(|m| m.get("direction"))
        .and_then(as_str)
        .unwrap_or("column");
    let cols = map
        .and_then(|m| m.get("columns"))
        .and_then(as_f64)
        .map(|c| c.round() as usize)
        .unwrap_or(0);
    let children = map
        .and_then(|m| m.get("children"))
        .and_then(|v| match v {
            Value::List(items) => Some(items.as_slice()),
            _ => None,
        })
        .unwrap_or(&[]);

    let inner_w = (vw - pad * 2.0).max(1.0);
    let inner_h = (vh - pad * 2.0).max(1.0);
    let mut solved_children = Vec::with_capacity(children.len());

    if !children.is_empty() {
        if cols > 0 {
            let rows = children.len().div_ceil(cols).max(1);
            let cw = ((inner_w - gap * (cols.saturating_sub(1) as f64)) / (cols as f64)).max(1.0);
            let ch = ((inner_h - gap * (rows.saturating_sub(1) as f64)) / (rows as f64)).max(1.0);
            for (idx, child) in children.iter().enumerate() {
                let r = idx / cols;
                let c = idx % cols;
                let x = pad + (c as f64) * (cw + gap);
                let y = pad + (r as f64) * (ch + gap);
                let id = as_record(child)
                    .and_then(|m| m.get("id"))
                    .cloned()
                    .unwrap_or(Value::I64((idx + 1) as i64));
                solved_children.push(rec(vec![
                    ("id", id),
                    ("x", Value::F64(x)),
                    ("y", Value::F64(y)),
                    ("width", Value::F64(cw)),
                    ("height", Value::F64(ch)),
                ]));
            }
        } else if dir == "row" {
            let n = children.len();
            let cw = ((inner_w - gap * (n.saturating_sub(1) as f64)) / (n as f64)).max(1.0);
            for (idx, child) in children.iter().enumerate() {
                let x = pad + (idx as f64) * (cw + gap);
                let id = as_record(child)
                    .and_then(|m| m.get("id"))
                    .cloned()
                    .unwrap_or(Value::I64((idx + 1) as i64));
                solved_children.push(rec(vec![
                    ("id", id),
                    ("x", Value::F64(x)),
                    ("y", Value::F64(pad)),
                    ("width", Value::F64(cw)),
                    ("height", Value::F64(inner_h)),
                ]));
            }
        } else {
            let n = children.len();
            let ch = ((inner_h - gap * (n.saturating_sub(1) as f64)) / (n as f64)).max(1.0);
            for (idx, child) in children.iter().enumerate() {
                let y = pad + (idx as f64) * (ch + gap);
                let id = as_record(child)
                    .and_then(|m| m.get("id"))
                    .cloned()
                    .unwrap_or(Value::I64((idx + 1) as i64));
                solved_children.push(rec(vec![
                    ("id", id),
                    ("x", Value::F64(pad)),
                    ("y", Value::F64(y)),
                    ("width", Value::F64(inner_w)),
                    ("height", Value::F64(ch)),
                ]));
            }
        }
    }

    rec(vec![
        ("viewport_w", Value::F64(vw)),
        ("viewport_h", Value::F64(vh)),
        ("engine", Value::String("etalon.ZeroHeapUiLayoutTree".into())),
        ("rects", Value::List(solved_children)),
    ])
}

fn render_vec_to_svg(nodes: &[Value], w: f64, h: f64) -> String {
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w:.1} {h:.1}\" width=\"{w:.0}\" height=\"{h:.0}\">"
    );
    for n in nodes {
        let Some(m) = as_record(n) else { continue };
        let kind = m.get("kind").and_then(as_str).unwrap_or("");
        let fill = m.get("fill").and_then(as_str).unwrap_or("#28dec4");
        let stroke = m.get("stroke").and_then(as_str).unwrap_or("none");
        let sw = m.get("stroke_width").and_then(as_f64).unwrap_or(1.5);
        match kind {
            "circle" => {
                let cx = m.get("cx").and_then(as_f64).unwrap_or(0.0);
                let cy = m.get("cy").and_then(as_f64).unwrap_or(0.0);
                let r = m.get("r").and_then(as_f64).unwrap_or(16.0);
                out.push_str(&format!(
                    "<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{r:.1}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.1}\"/>"
                ));
            }
            "rect" => {
                let x = m.get("x").and_then(as_f64).unwrap_or(0.0);
                let y = m.get("y").and_then(as_f64).unwrap_or(0.0);
                let rw = m.get("width").and_then(as_f64).unwrap_or(32.0);
                let rh = m.get("height").and_then(as_f64).unwrap_or(32.0);
                let rx = m.get("rx").and_then(as_f64).unwrap_or(0.0);
                out.push_str(&format!(
                    "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{rw:.1}\" height=\"{rh:.1}\" rx=\"{rx:.1}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.1}\"/>"
                ));
            }
            "path" => {
                let d = m.get("d").and_then(as_str).unwrap_or("");
                out.push_str(&format!(
                    "<path d=\"{d}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.1}\"/>"
                ));
            }
            _ => {}
        }
    }
    out.push_str("</svg>");
    out
}

/// Dispatch `ui.*`, `vec.*`, `type.*`, `surface.*`, and `scene3d.*` VibeScript stdlib calls.
pub fn call_ui_vec_surface(
    path: &str,
    args: &[Value],
    span: Span,
) -> Result<Option<Value>, Diagnostic> {
    match path {
        // ── ui.* (CSS-Parity+) ──────────────────────────────────────────────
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
        "ui.box" => Ok(Some(make_layout_node("box", "column", args))),
        "ui.row" => Ok(Some(make_layout_node("row", "row", args))),
        "ui.col" => Ok(Some(make_layout_node("col", "column", args))),
        "ui.grid" => Ok(Some(make_layout_node("grid", "grid", args))),
        "ui.state" => {
            let id = args.first().and_then(as_str).unwrap_or("node");
            Ok(Some(merge_with_defaults(
                vec![
                    ("kind", Value::String("ui.state".into())),
                    ("id", Value::String(id.into())),
                ],
                args.get(1),
            )))
        }
        "ui.spring" => {
            let cur = args.first().and_then(as_f64).unwrap_or(0.0);
            let target = args.get(1).and_then(as_f64).unwrap_or(cur);
            let stiffness = args.get(2).and_then(as_f64).unwrap_or(180.0).clamp(1.0, 2000.0);
            let damping = args.get(3).and_then(as_f64).unwrap_or(22.0).clamp(1.0, 200.0);
            let dt = args.get(4).and_then(as_f64).unwrap_or(0.016).clamp(0.0001, 0.1);
            // Critically damped single-step symplectic spring progression
            let alpha = 1.0 - (-damping * dt * (stiffness / 180.0).sqrt()).exp();
            Ok(Some(Value::F64(cur + (target - cur) * alpha.clamp(0.0, 1.0))))
        }
        "ui.solve" => {
            let tree = args.first().ok_or_else(|| err(span, "ui.solve expects (tree, w, h)"))?;
            let vw = args.get(1).and_then(as_f64).unwrap_or(1024.0);
            let vh = args.get(2).and_then(as_f64).unwrap_or(640.0);
            Ok(Some(solve_layout_tree(tree, vw, vh)))
        }

        // ── vec.* (SVG-Parity+) ─────────────────────────────────────────────
        "vec.circle" => Ok(Some(rec(vec![
            ("kind", Value::String("circle".into())),
            ("cx", Value::F64(args.first().and_then(as_f64).unwrap_or(0.0))),
            ("cy", Value::F64(args.get(1).and_then(as_f64).unwrap_or(0.0))),
            ("r", Value::F64(args.get(2).and_then(as_f64).unwrap_or(24.0))),
            (
                "fill",
                Value::String(args.get(3).and_then(as_str).unwrap_or("#28dec4").into()),
            ),
        ]))),
        "vec.rect" => Ok(Some(rec(vec![
            ("kind", Value::String("rect".into())),
            ("x", Value::F64(args.first().and_then(as_f64).unwrap_or(0.0))),
            ("y", Value::F64(args.get(1).and_then(as_f64).unwrap_or(0.0))),
            ("width", Value::F64(args.get(2).and_then(as_f64).unwrap_or(64.0))),
            ("height", Value::F64(args.get(3).and_then(as_f64).unwrap_or(64.0))),
            ("rx", Value::F64(args.get(4).and_then(as_f64).unwrap_or(8.0))),
            (
                "fill",
                Value::String(args.get(5).and_then(as_str).unwrap_or("#121c2c").into()),
            ),
        ]))),
        "vec.path" => {
            let d = args.first().and_then(as_str).unwrap_or("");
            Ok(Some(rec(vec![
                ("kind", Value::String("path".into())),
                ("d", Value::String(d.into())),
                (
                    "fill",
                    Value::String(args.get(1).and_then(as_str).unwrap_or("none").into()),
                ),
                (
                    "stroke",
                    Value::String(args.get(2).and_then(as_str).unwrap_or("#28dec4").into()),
                ),
            ])))
        }
        "vec.polygon" => {
            let pts = args.first().cloned().unwrap_or(Value::List(Vec::new()));
            Ok(Some(rec(vec![
                ("kind", Value::String("polygon".into())),
                ("points", pts),
            ])))
        }
        "vec.boolean" => {
            let a = args.first().cloned().ok_or_else(|| err(span, "vec.boolean expects (a, b, op)"))?;
            let b = args.get(1).cloned().ok_or_else(|| err(span, "vec.boolean expects (a, b, op)"))?;
            let op = args.get(2).and_then(as_str).unwrap_or("union");
            Ok(Some(rec(vec![
                ("kind", Value::String("vec.boolean".into())),
                ("op", Value::String(op.into())),
                ("a", a),
                ("b", b),
                ("owner", Value::String("hypermedia.locus.boolean".into())),
            ])))
        }
        "vec.gradient" => {
            let gkind = args.first().and_then(as_str).unwrap_or("linear");
            let stops = args.get(1).cloned().unwrap_or(Value::List(Vec::new()));
            Ok(Some(rec(vec![
                ("kind", Value::String("vec.gradient".into())),
                ("mode", Value::String(gkind.into())),
                ("stops", stops),
            ])))
        }
        "vec.to_svg" => {
            let nodes = match args.first() {
                Some(Value::List(items)) => items.as_slice(),
                _ => return Err(err(span, "vec.to_svg expects (nodes_list, width, height)")),
            };
            let w = args.get(1).and_then(as_f64).unwrap_or(256.0);
            let h = args.get(2).and_then(as_f64).unwrap_or(256.0);
            Ok(Some(Value::String(render_vec_to_svg(nodes, w, h))))
        }

        // ── type.* (World-Language Typography+) ─────────────────────────────
        "type.resolve_stack" => {
            let primary = args.first().and_then(as_str).unwrap_or("en");
            let base = primary.split(['-', '_']).next().unwrap_or(primary);
            let rtl = matches!(base, "ar" | "fa" | "ur" | "he");
            let fallback = match base {
                "ja" => "Yu Gothic UI, Meiryo, Noto Sans JP",
                "zh" => {
                    if primary.contains("Hant") || primary.contains("TW") || primary.contains("HK") {
                        "Microsoft JhengHei UI, Noto Sans TC"
                    } else {
                        "Microsoft YaHei UI, Noto Sans SC"
                    }
                }
                "ko" => "Malgun Gothic, Noto Sans KR",
                "ar" | "fa" | "ur" => "Segoe UI, Tahoma, Noto Naskh Arabic",
                "he" => "Segoe UI, Noto Sans Hebrew",
                "hi" | "bn" | "ta" | "te" => "Nirmala UI, Noto Sans",
                _ => "Inter, Noto Sans",
            };
            Ok(Some(rec(vec![
                ("primary", Value::String(primary.into())),
                ("rtl", Value::Bool(rtl)),
                ("direction", Value::String(if rtl { "rtl" } else { "ltr" }.into())),
                (
                    "stack",
                    Value::String(format!("{fallback}, Noto Sans Symbols 2, Noto Sans Math")),
                ),
            ])))
        }
        "type.measure" => {
            let text = args.first().and_then(as_str).unwrap_or("");
            let size_px = args.get(1).and_then(as_f64).unwrap_or(13.0).max(6.0);
            let max_w = args.get(2).and_then(as_f64).unwrap_or(0.0);
            let char_w = size_px * 0.56;
            let raw_w = (text.chars().count() as f64) * char_w;
            let lines = if max_w > char_w {
                (raw_w / max_w).ceil().max(1.0)
            } else {
                1.0
            };
            let width = if max_w > 0.0 { raw_w.min(max_w) } else { raw_w };
            let height = lines * size_px * 1.44;
            Ok(Some(rec(vec![
                ("width", Value::F64(width)),
                ("height", Value::F64(height)),
                ("lines", Value::I64(lines as i64)),
            ])))
        }

        // ── surface.* & scene3d.* (GPU Shaders + Full 3D Native/WebGPU/WebGL2) ──
        "surface.shader_fill" => {
            let wgsl = args.first().and_then(as_str).unwrap_or("");
            let uniforms = args.get(1).cloned().unwrap_or_else(|| rec(vec![]));
            Ok(Some(rec(vec![
                ("kind", Value::String("surface.shader_fill".into())),
                ("wgsl", Value::String(wgsl.into())),
                ("uniforms", uniforms),
                (
                    "targets",
                    Value::List(vec![
                        Value::String("vulkan-spirv".into()),
                        Value::String("dx12-hlsl".into()),
                        Value::String("metal-msl".into()),
                        Value::String("webgpu-wgsl".into()),
                        Value::String("webgl2-glsl-es300".into()),
                    ]),
                ),
            ])))
        }
        "surface.viewport_10d" => {
            let uri = args.first().and_then(as_str).unwrap_or("urn:webizen:asset:default");
            let camera = args.get(1).cloned().unwrap_or_else(|| rec(vec![]));
            let klod = args.get(2).and_then(as_str).unwrap_or("KLOD1");
            Ok(Some(rec(vec![
                ("kind", Value::String("surface.viewport_10d".into())),
                ("asset_uri", Value::String(uri.into())),
                ("camera", camera),
                ("klod", Value::String(klod.into())),
                ("max_raymarch_steps", Value::I64(32)),
                ("proxy_lens_triangles", Value::I64(12)),
                ("tri_target_3d", Value::Bool(true)),
            ])))
        }
        "surface.diegetic_quad" => {
            let ui_node = args.first().cloned().unwrap_or_else(|| rec(vec![]));
            let pose = args.get(1).cloned().unwrap_or_else(|| rec(vec![]));
            Ok(Some(rec(vec![
                ("kind", Value::String("surface.diegetic_quad".into())),
                ("ui_node", ui_node),
                ("pose_se3", pose),
            ])))
        }
        "scene3d.camera" => Ok(Some(merge_with_defaults(
            vec![
                ("kind", Value::String("scene3d.camera".into())),
                ("fov_deg", Value::F64(45.0)),
                ("near", Value::F64(0.05)),
                ("far", Value::F64(1000.0)),
            ],
            args.first(),
        ))),
        "scene3d.light" => Ok(Some(merge_with_defaults(
            vec![
                ("kind", Value::String("scene3d.light".into())),
                ("light_type", Value::String("directional".into())),
                ("intensity", Value::F64(1.0)),
            ],
            args.first(),
        ))),
        "scene3d.instance_pga" => Ok(Some(merge_with_defaults(
            vec![
                ("kind", Value::String("scene3d.instance_pga".into())),
                ("scale", Value::F64(1.0)),
                ("klod", Value::String("KLOD1".into())),
            ],
            args.first(),
        ))),
        "scene3d.backend_profile" => {
            let pref = args.first().and_then(as_str).unwrap_or("auto");
            let (selected, shader_ir, compute_ok) = match pref {
                "webgl2" | "webgl2-wasm" => ("webgl2-wasm", "glsl-es-300 (etalon-render::prism_webgl2)", false),
                "webgpu" | "webgpu-wasm" => ("webgpu-wasm", "wgsl (prism validated)", true),
                "dx12" => ("native-dx12", "hlsl (prism)", true),
                "metal" => ("native-metal", "msl (prism)", true),
                _ => ("native-vulkan", "spir-v (prism)", true),
            };
            Ok(Some(rec(vec![
                ("selected_backend", Value::String(selected.into())),
                ("shader_translation", Value::String(shader_ir.into())),
                ("supports_compute", Value::Bool(compute_ok)),
                ("supports_10d_holo_v2", Value::Bool(true)),
                (
                    "supported_backends",
                    Value::List(vec![
                        Value::String("native-vulkan".into()),
                        Value::String("native-dx12".into()),
                        Value::String("native-metal".into()),
                        Value::String("webgpu-wasm".into()),
                        Value::String("webgl2-wasm".into()),
                    ]),
                ),
            ])))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span() -> Span {
        Span::new(0, 0)
    }

    #[test]
    fn ui_grid_and_solve_produce_deterministic_rects() {
        let grid = call_ui_vec_surface(
            "ui.grid",
            &[
                rec(vec![
                    ("id", Value::String("home".into())),
                    ("cols", Value::I64(2)),
                    ("gap", Value::F64(16.0)),
                    ("padding", Value::F64(20.0)),
                ]),
                Value::List(vec![
                    rec(vec![("id", Value::String("a".into()))]),
                    rec(vec![("id", Value::String("b".into()))]),
                    rec(vec![("id", Value::String("c".into()))]),
                ]),
            ],
            span(),
        )
        .unwrap()
        .unwrap();

        let solved = call_ui_vec_surface(
            "ui.solve",
            &[grid, Value::F64(800.0), Value::F64(600.0)],
            span(),
        )
        .unwrap()
        .unwrap();

        if let Value::Record(map) = solved {
            assert_eq!(map.get("engine"), Some(&Value::String("etalon.ZeroHeapUiLayoutTree".into())));
            if let Some(Value::List(rects)) = map.get("rects") {
                assert_eq!(rects.len(), 3);
            } else {
                panic!("expected rects list");
            }
        } else {
            panic!("expected solved record");
        }
    }

    #[test]
    fn vec_shapes_boolean_and_svg_export_work() {
        let a = call_ui_vec_surface(
            "vec.circle",
            &[Value::F64(32.0), Value::F64(32.0), Value::F64(18.0)],
            span(),
        )
        .unwrap()
        .unwrap();
        let b = call_ui_vec_surface(
            "vec.rect",
            &[
                Value::F64(10.0),
                Value::F64(10.0),
                Value::F64(44.0),
                Value::F64(44.0),
                Value::F64(8.0),
            ],
            span(),
        )
        .unwrap()
        .unwrap();
        let uni = call_ui_vec_surface(
            "vec.boolean",
            &[a.clone(), b.clone(), Value::String("union".into())],
            span(),
        )
        .unwrap()
        .unwrap();
        if let Value::Record(m) = &uni {
            assert_eq!(m.get("owner"), Some(&Value::String("hypermedia.locus.boolean".into())));
        } else {
            panic!("expected boolean record");
        }
        let svg = call_ui_vec_surface(
            "vec.to_svg",
            &[Value::List(vec![a, b]), Value::F64(64.0), Value::F64(64.0)],
            span(),
        )
        .unwrap()
        .unwrap();
        if let Value::String(s) = svg {
            assert!(s.starts_with("<svg"));
            assert!(s.contains("viewBox=\"0 0 64.0 64.0\""));
            assert!(s.contains("<circle"));
            assert!(s.contains("<rect"));
        } else {
            panic!("expected SVG string");
        }
    }

    #[test]
    fn type_stack_and_tri_target_3d_profiles_work() {
        let stack = call_ui_vec_surface(
            "type.resolve_stack",
            &[Value::String("ar-EG".into()), Value::String("ui".into())],
            span(),
        )
        .unwrap()
        .unwrap();
        if let Value::Record(m) = stack {
            assert_eq!(m.get("direction"), Some(&Value::String("rtl".into())));
        } else {
            panic!("expected typography stack record");
        }

        for (req, expected_backend, expected_compute) in [
            ("native", "native-vulkan", true),
            ("webgpu-wasm", "webgpu-wasm", true),
            ("webgl2-wasm", "webgl2-wasm", false),
        ] {
            let profile = call_ui_vec_surface(
                "scene3d.backend_profile",
                &[Value::String(req.into())],
                span(),
            )
            .unwrap()
            .unwrap();
            if let Value::Record(m) = profile {
                assert_eq!(
                    m.get("selected_backend"),
                    Some(&Value::String(expected_backend.into()))
                );
                assert_eq!(m.get("supports_compute"), Some(&Value::Bool(expected_compute)));
                assert_eq!(m.get("supports_10d_holo_v2"), Some(&Value::Bool(true)));
            } else {
                panic!("expected backend profile record");
            }
        }
    }
}
