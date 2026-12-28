// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! VibeScript Superior UI, Vector, Typography, Shader Surface & Tri-Target 3D Stdlib
//! (`ui.*`, `vec.*`, `type.*`, `surface.*`, `scene3d.*`).
//!
//! Directory-backed module replacing CSS-only styling and layout with dual-target
//! records evaluated identically for Native (`Aether`/`Etalon`) and Browser WASM.

mod ui_style_layout;
mod ui_tree_solve;
mod vec_type_3d;

use crate::error::Diagnostic;
use crate::span::Span;
use crate::value::Value;

pub const UI_VEC_SURFACE_BINDINGS: &[&str] = &[
    "ui.theme",
    "ui.tokens",
    "ui.media",
    "ui.rule",
    "ui.stylesheet",
    "ui.avoid_overlap",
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

/// Dispatch `ui.*`, `vec.*`, `type.*`, `surface.*`, and `scene3d.*` VibeScript stdlib calls.
pub fn call_ui_vec_surface(
    path: &str,
    args: &[Value],
    span: Span,
) -> Result<Option<Value>, Diagnostic> {
    if let Some(v) = ui_style_layout::call_ui_style(path, args, span)? {
        return Ok(Some(v));
    }
    if let Some(v) = ui_tree_solve::call_ui_tree_solve(path, args, span)? {
        return Ok(Some(v));
    }
    vec_type_3d::call_vec_type_3d(path, args, span)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui_style_layout::rec;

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
        let solved = call_ui_vec_surface("ui.solve", &[grid, Value::F64(800.0), Value::F64(600.0)], span())
            .unwrap()
            .unwrap();
        if let Value::Record(map) = solved {
            assert_eq!(map.get("engine"), Some(&Value::String("etalon.ZeroHeapUiLayoutTree".into())));
            assert_eq!(map.get("rects").and_then(|v| match v { Value::List(xs) => Some(xs.len()), _ => None }), Some(3));
        } else {
            panic!("expected solved record");
        }
    }

    #[test]
    fn ui_solve_supports_intrinsic_wrap_and_flex() {
        let row = call_ui_vec_surface(
            "ui.row",
            &[
                rec(vec![("padding", Value::F64(0.0)), ("gap", Value::F64(10.0)), ("wrap", Value::Bool(true))]),
                Value::List(vec![
                    rec(vec![("id", Value::String("a".into())), ("w", Value::F64(180.0)), ("h", Value::F64(32.0))]),
                    rec(vec![("id", Value::String("b".into())), ("w", Value::F64(200.0)), ("h", Value::F64(40.0))]),
                ]),
            ],
            span(),
        )
        .unwrap()
        .unwrap();
        let solved = call_ui_vec_surface("ui.solve", &[row, Value::F64(300.0), Value::F64(200.0)], span())
            .unwrap()
            .unwrap();
        let Value::Record(map) = solved else { panic!("expected record") };
        let Some(Value::List(rects)) = map.get("rects") else { panic!("expected rects") };
        let Value::Record(r1) = &rects[1] else { panic!("expected rect") };
        assert_eq!(r1.get("line"), Some(&Value::I64(1)));
        assert_eq!(r1.get("y"), Some(&Value::F64(42.0)));
    }

    #[test]
    fn ui_tokens_media_rule_stylesheet_and_injection_rejection() {
        let media = call_ui_vec_surface(
            "ui.media",
            &[rec(vec![("vw", Value::F64(390.0)), ("vh", Value::F64(844.0)), ("active_input", Value::String("touch".into()))])],
            span(),
        )
        .unwrap()
        .unwrap();
        let Value::Record(mm) = media else { panic!("expected media record") };
        assert_eq!(mm.get("breakpoint"), Some(&Value::String("portrait_mobile".into())));
        assert_eq!(mm.get("is_portrait_mobile"), Some(&Value::Bool(true)));
        assert_eq!(mm.get("is_touch"), Some(&Value::Bool(true)));

        let tokens = call_ui_vec_surface("ui.tokens", &[rec(vec![("reduced_motion", Value::Bool(true))])], span())
            .unwrap()
            .unwrap();
        let rule = call_ui_vec_surface(
            "ui.rule",
            &[
                Value::String("#demo-btn".into()),
                rec(vec![("padding", Value::String("6px 10px".into()))]),
                rec(vec![
                    ("states", rec(vec![
                        ("hover", rec(vec![("color", Value::String("#fff".into()))])),
                        ("pressed", rec(vec![("background", Value::String("#d2a866".into()))])),
                        ("data", rec(vec![("[data-state=\"ok\"]", rec(vec![("color", Value::String("#6ee7b7".into()))]))])),
                    ])),
                    ("keyframes", rec(vec![("spin", rec(vec![("from", rec(vec![("opacity", Value::F64(0.0))])), ("to", rec(vec![("opacity", Value::F64(1.0))]))]))])),
                ]),
            ],
            span(),
        )
        .unwrap()
        .unwrap();
        let sheet = call_ui_vec_surface("ui.stylesheet", &[tokens.clone(), Value::List(vec![rule])], span())
            .unwrap()
            .unwrap();
        let Value::Record(sm) = sheet else { panic!("expected sheet") };
        let Some(Value::String(css)) = sm.get("css_text") else { panic!("expected css_text") };
        assert!(css.contains(":root{--vibe-"));
        assert!(css.contains("#demo-btn:hover{color:#fff;}"));
        assert!(css.contains("#demo-btn[aria-pressed=\"true\"]{background:#d2a866;}"));
        assert!(css.contains("#demo-btn[data-state=\"ok\"]{color:#6ee7b7;}"));
        assert!(!css.contains("@keyframes"), "reduced_motion must omit keyframes");
        assert!(css.contains("transition:none !important"));

        assert!(call_ui_vec_surface("ui.rule", &[Value::String("#x{color:red}".into()), rec(vec![])], span()).is_err());
        let bad_val = call_ui_vec_surface(
            "ui.rule",
            &[Value::String("#x".into()), rec(vec![("background", Value::String("url(http://evil)".into()))]), rec(vec![])],
            span(),
        )
        .unwrap()
        .unwrap();
        assert!(call_ui_vec_surface("ui.stylesheet", &[tokens, Value::List(vec![bad_val])], span()).is_err());
    }

    #[test]
    fn ui_avoid_overlap_separates_colliding_rects() {
        let out = call_ui_vec_surface(
            "ui.avoid_overlap",
            &[
                Value::List(vec![
                    rec(vec![("id", Value::String("status".into())), ("x", Value::F64(12.0)), ("y", Value::F64(700.0)), ("w", Value::F64(366.0)), ("h", Value::F64(80.0)), ("anchor", Value::String("bottom".into())), ("locked", Value::Bool(true))]),
                    rec(vec![("id", Value::String("prompt".into())), ("x", Value::F64(12.0)), ("y", Value::F64(710.0)), ("w", Value::F64(300.0)), ("h", Value::F64(44.0)), ("anchor", Value::String("bottom".into())), ("locked", Value::Bool(false))]),
                ]),
                Value::F64(390.0),
                Value::F64(844.0),
                Value::F64(8.0),
            ],
            span(),
        )
        .unwrap()
        .unwrap();
        let Value::List(xs) = out else { panic!("expected list") };
        let Value::Record(prompt) = &xs[1] else { panic!("expected rect") };
        assert_eq!(prompt.get("y"), Some(&Value::F64(648.0)));
    }

    #[test]
    fn vec_shapes_boolean_and_svg_export_work() {
        let a = call_ui_vec_surface("vec.circle", &[Value::F64(32.0), Value::F64(32.0), Value::F64(18.0)], span()).unwrap().unwrap();
        let b = call_ui_vec_surface("vec.rect", &[Value::F64(10.0), Value::F64(10.0), Value::F64(44.0), Value::F64(44.0), Value::F64(8.0)], span()).unwrap().unwrap();
        let uni = call_ui_vec_surface("vec.boolean", &[a.clone(), b.clone(), Value::String("union".into())], span()).unwrap().unwrap();
        assert_eq!(match uni { Value::Record(m) => m.get("owner").cloned(), _ => None }, Some(Value::String("hypermedia.locus.boolean".into())));
        let svg = call_ui_vec_surface("vec.to_svg", &[Value::List(vec![a, b]), Value::F64(64.0), Value::F64(64.0)], span()).unwrap().unwrap();
        let Value::String(s) = svg else { panic!("expected SVG string") };
        assert!(s.starts_with("<svg") && s.contains("viewBox=\"0 0 64.0 64.0\"") && s.contains("<circle") && s.contains("<rect"));
    }

    #[test]
    fn type_stack_and_tri_target_3d_profiles_work() {
        let stack = call_ui_vec_surface("type.resolve_stack", &[Value::String("ar-EG".into()), Value::String("ui".into())], span()).unwrap().unwrap();
        assert_eq!(match stack { Value::Record(m) => m.get("direction").cloned(), _ => None }, Some(Value::String("rtl".into())));
        for (req, expected_backend, expected_compute) in [("native", "native-vulkan", true), ("webgpu-wasm", "webgpu-wasm", true), ("webgl2-wasm", "webgl2-wasm", false)] {
            let Value::Record(m) = call_ui_vec_surface("scene3d.backend_profile", &[Value::String(req.into())], span()).unwrap().unwrap() else { panic!("expected record") };
            assert_eq!(m.get("selected_backend"), Some(&Value::String(expected_backend.into())));
            assert_eq!(m.get("supports_compute"), Some(&Value::Bool(expected_compute)));
            assert_eq!(m.get("supports_10d_holo_v2"), Some(&Value::Bool(true)));
        }
    }
}
