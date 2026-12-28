// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! VibeScript Vector, World-Language Typography, Shader Surface & Tri-Target 3D Stdlib
//! (`vec.*`, `type.*`, `surface.*`, `scene3d.*`).

use super::ui_style_layout::{as_f64, as_record, as_str, err, merge_with_defaults, rec};
use crate::error::Diagnostic;
use crate::span::Span;
use crate::value::Value;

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

/// Dispatch `vec.*`, `type.*`, `surface.*`, and `scene3d.*` VibeScript stdlib calls.
pub(super) fn call_vec_type_3d(
    path: &str,
    args: &[Value],
    span: Span,
) -> Result<Option<Value>, Diagnostic> {
    match path {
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
