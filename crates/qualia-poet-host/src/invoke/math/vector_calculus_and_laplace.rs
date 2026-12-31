//! Vector calculus line/surface integrals and numerical/symbolic Laplace transforms.

use qualia_core_db::solvers::transforms::laplace::{laplace_numeric, laplace_table};
use qualia_core_db::solvers::vector_calculus::integrals::{line_integral_scalar, line_integral_work, surface_flux};
use super::super::args;
use qualia_specialized_libs::symbolic_algebra::{self as sa, Expr};
use std::collections::HashMap;
use vibe::{Diagnostic, Span, Value};

fn parse_expr(s: &str, span: Span) -> Result<Expr, Diagnostic> {
    sa::parse(s).map_err(|e| args::bad(span, format!("failed to parse expression '{s}': {e}")))
}

fn parse_expr_list(list: &[String], span: Span) -> Result<Vec<Expr>, Diagnostic> {
    list.iter().map(|s| parse_expr(s, span)).collect()
}

// ── 4. Vector Calculus Integrals ──────────────────────────────────────────────

/// `VectorCalculus.line_integral_scalar` — Scalar line integral along parametric curve.
/// Args: { expr: string, curve: [string], t_span: [f64, f64], steps?: i64 }
pub fn vc_line_integral_scalar(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr_str = args::rec_str(args_v, "expr").ok_or_else(|| {
        args::bad(
            span,
            "VectorCalculus.line_integral_scalar needs expr: string",
        )
    })?;
    let curve_strs = args::rec_str_list(args_v, "curve").ok_or_else(|| {
        args::bad(
            span,
            "VectorCalculus.line_integral_scalar needs curve: [string]",
        )
    })?;
    let t_span = args::rec_f64_list(args_v, "t_span").ok_or_else(|| {
        args::bad(
            span,
            "VectorCalculus.line_integral_scalar needs t_span: [t0, t1]",
        )
    })?;
    if t_span.len() != 2 {
        return Err(args::bad(span, "t_span must be [t0, t1]"));
    }
    let steps = args::rec_i64(args_v, "steps").unwrap_or(100).max(2) as usize;

    let f_expr = parse_expr(expr_str, span)?;
    let c_exprs = parse_expr_list(&curve_strs, span)?;

    let f = |pt: &[f64]| -> f64 {
        let mut env = HashMap::new();
        let var_names = ["x", "y", "z", "w"];
        for (i, &coord) in pt.iter().enumerate() {
            if i < var_names.len() {
                env.insert(var_names[i].to_string(), coord);
            }
        }
        f_expr.eval(&env).unwrap_or(0.0)
    };

    let curve = |t: f64| -> Vec<f64> {
        let mut env = HashMap::new();
        env.insert("t".to_string(), t);
        c_exprs
            .iter()
            .map(|e| e.eval(&env).unwrap_or(0.0))
            .collect()
    };

    let val = line_integral_scalar(f, curve, t_span[0], t_span[1], steps);
    Ok(args::record([
        ("integral", Value::F64(val)),
        ("steps", Value::I64(steps as i64)),
    ]))
}

/// `VectorCalculus.line_integral_work` — Vector work line integral along parametric curve.
/// Args: { field: [string], curve: [string], t_span: [f64, f64], steps?: i64 }
pub fn vc_line_integral_work(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let field_strs = args::rec_str_list(args_v, "field").ok_or_else(|| {
        args::bad(
            span,
            "VectorCalculus.line_integral_work needs field: [string]",
        )
    })?;
    let curve_strs = args::rec_str_list(args_v, "curve").ok_or_else(|| {
        args::bad(
            span,
            "VectorCalculus.line_integral_work needs curve: [string]",
        )
    })?;
    let t_span = args::rec_f64_list(args_v, "t_span").ok_or_else(|| {
        args::bad(
            span,
            "VectorCalculus.line_integral_work needs t_span: [t0, t1]",
        )
    })?;
    if t_span.len() != 2 {
        return Err(args::bad(span, "t_span must be [t0, t1]"));
    }
    let steps = args::rec_i64(args_v, "steps").unwrap_or(100).max(2) as usize;

    let f_exprs = parse_expr_list(&field_strs, span)?;
    let c_exprs = parse_expr_list(&curve_strs, span)?;

    let field = |pt: &[f64]| -> Vec<f64> {
        let mut env = HashMap::new();
        let var_names = ["x", "y", "z", "w"];
        for (i, &coord) in pt.iter().enumerate() {
            if i < var_names.len() {
                env.insert(var_names[i].to_string(), coord);
            }
        }
        f_exprs
            .iter()
            .map(|e| e.eval(&env).unwrap_or(0.0))
            .collect()
    };

    let curve = |t: f64| -> Vec<f64> {
        let mut env = HashMap::new();
        env.insert("t".to_string(), t);
        c_exprs
            .iter()
            .map(|e| e.eval(&env).unwrap_or(0.0))
            .collect()
    };

    let val = line_integral_work(field, curve, t_span[0], t_span[1], steps);
    Ok(args::record([
        ("work", Value::F64(val)),
        ("steps", Value::I64(steps as i64)),
    ]))
}

/// `VectorCalculus.surface_flux` — Flux of a 3D field through a parametric surface.
/// Args: { field: [string], surface: [string], u_span: [f64, f64], v_span: [f64, f64], steps?: i64 }
pub fn vc_surface_flux(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let field_strs = args::rec_str_list(args_v, "field").ok_or_else(|| {
        args::bad(
            span,
            "VectorCalculus.surface_flux needs field: [string] (3 components)",
        )
    })?;
    let surf_strs = args::rec_str_list(args_v, "surface").ok_or_else(|| {
        args::bad(
            span,
            "VectorCalculus.surface_flux needs surface: [string] (3 components)",
        )
    })?;
    if field_strs.len() != 3 || surf_strs.len() != 3 {
        return Err(args::bad(
            span,
            "field and surface must each have 3 components",
        ));
    }

    let u_span = args::rec_f64_list(args_v, "u_span")
        .ok_or_else(|| args::bad(span, "VectorCalculus.surface_flux needs u_span: [u0, u1]"))?;
    let v_span = args::rec_f64_list(args_v, "v_span")
        .ok_or_else(|| args::bad(span, "VectorCalculus.surface_flux needs v_span: [v0, v1]"))?;
    if u_span.len() != 2 || v_span.len() != 2 {
        return Err(args::bad(span, "u_span and v_span must have length 2"));
    }
    let steps = args::rec_i64(args_v, "steps").unwrap_or(50).max(2) as usize;

    let f_exprs = parse_expr_list(&field_strs, span)?;
    let s_exprs = parse_expr_list(&surf_strs, span)?;

    let field = |pt: &[f64]| -> Vec<f64> {
        let mut env = HashMap::new();
        if !pt.is_empty() {
            env.insert("x".to_string(), pt[0]);
        }
        if pt.len() > 1 {
            env.insert("y".to_string(), pt[1]);
        }
        if pt.len() > 2 {
            env.insert("z".to_string(), pt[2]);
        }
        vec![
            f_exprs[0].eval(&env).unwrap_or(0.0),
            f_exprs[1].eval(&env).unwrap_or(0.0),
            f_exprs[2].eval(&env).unwrap_or(0.0),
        ]
    };

    let surf = |u: f64, v: f64| -> Vec<f64> {
        let mut env = HashMap::new();
        env.insert("u".to_string(), u);
        env.insert("v".to_string(), v);
        vec![
            s_exprs[0].eval(&env).unwrap_or(0.0),
            s_exprs[1].eval(&env).unwrap_or(0.0),
            s_exprs[2].eval(&env).unwrap_or(0.0),
        ]
    };

    let val = surface_flux(
        field, surf, u_span[0], u_span[1], v_span[0], v_span[1], steps,
    );
    Ok(args::record([
        ("flux", Value::F64(val)),
        ("steps", Value::I64(steps as i64)),
    ]))
}

// ── 5. Laplace Transforms ─────────────────────────────────────────────────────

/// `IntegralTransforms.laplace_numeric` — Numerical Laplace transform.
/// Args: { expr: string, s: f64, t_max?: f64, steps?: i64 }
pub fn xform_laplace_numeric(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr_str = args::rec_str(args_v, "expr").ok_or_else(|| {
        args::bad(
            span,
            "IntegralTransforms.laplace_numeric needs expr: string",
        )
    })?;
    let s = args::rec_f64(args_v, "s").ok_or_else(|| {
        args::bad(
            span,
            "IntegralTransforms.laplace_numeric needs s: number (s > 0)",
        )
    })?;
    let t_max = args::rec_f64(args_v, "t_max").unwrap_or(10.0);
    let steps = args::rec_i64(args_v, "steps").unwrap_or(100).max(2) as usize;
    let steps_even = if steps % 2 != 0 { steps + 1 } else { steps };

    let expr = parse_expr(expr_str, span)?;
    let f = |t: f64| -> f64 {
        let mut env = HashMap::new();
        env.insert("t".to_string(), t);
        expr.eval(&env).unwrap_or(0.0)
    };

    match laplace_numeric(f, s, t_max, steps_even) {
        Ok(val) => Ok(args::record([
            ("result", Value::F64(val)),
            ("s", Value::F64(s)),
            ("t_max", Value::F64(t_max)),
        ])),
        Err(e) => Err(args::bad(
            span,
            format!("numerical Laplace transform failed: {e:?}"),
        )),
    }
}

/// `IntegralTransforms.laplace_symbolic` — Symbolic algebraic Laplace transform.
/// Args: { expr: string }
pub fn xform_laplace_symbolic(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr_str = args::rec_str(args_v, "expr").ok_or_else(|| {
        args::bad(
            span,
            "IntegralTransforms.laplace_symbolic needs expr: string",
        )
    })?;
    let expr = parse_expr(expr_str, span)?;

    match laplace_table(&expr) {
        Ok(transformed) => Ok(args::record([(
            "transform",
            Value::String(transformed.to_string()),
        )])),
        Err(e) => Err(args::bad(
            span,
            format!("symbolic Laplace transform failed: {e:?}"),
        )),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use super::super::*;
    use std::collections::BTreeMap;

    fn span() -> Span {
        Span { start: 0, end: 0 }
    }

    #[test]
    fn rk4_exponential_decay() {
        let mut m = BTreeMap::new();
        m.insert(
            "system".into(),
            Value::List(vec![Value::String("-0.5 * y".into())]),
        );
        m.insert("vars".into(), Value::List(vec![Value::String("y".into())]));
        m.insert(
            "t_span".into(),
            Value::List(vec![Value::F64(0.0), Value::F64(2.0)]),
        );
        m.insert("y0".into(), Value::List(vec![Value::F64(1.0)]));
        m.insert("dt".into(), Value::F64(0.01));

        let res = ode_rk4_integrate(&Value::Record(m), span()).unwrap();
        if let Value::Record(r) = res {
            if let Some(Value::List(final_st)) = r.get("final_state") {
                if let Value::F64(y_final) = final_st[0] {
                    // y(2) = e^(-1) ≈ 0.367879
                    assert!((y_final - (-1.0f64).exp()).abs() < 1e-4);
                } else {
                    panic!("expected F64");
                }
            } else {
                panic!("missing final_state");
            }
        } else {
            panic!("expected Record");
        }
    }

    #[test]
    fn dopri5_adaptive_integration() {
        let mut m = BTreeMap::new();
        m.insert(
            "system".into(),
            Value::List(vec![Value::String("-1.0 * y".into())]),
        );
        m.insert("vars".into(), Value::List(vec![Value::String("y".into())]));
        m.insert(
            "t_span".into(),
            Value::List(vec![Value::F64(0.0), Value::F64(1.0)]),
        );
        m.insert("y0".into(), Value::List(vec![Value::F64(1.0)]));

        let res = ode_dopri5(&Value::Record(m), span()).unwrap();
        if let Value::Record(r) = res {
            if let Some(Value::List(final_st)) = r.get("final_state") {
                if let Value::F64(y_final) = final_st[0] {
                    assert!((y_final - (-1.0f64).exp()).abs() < 1e-4);
                }
            }
        }
    }

    #[test]
    fn adaptive_simpson_quadrature() {
        let mut m = BTreeMap::new();
        m.insert("expr".into(), Value::String("x^2".into()));
        m.insert("var".into(), Value::String("x".into()));
        m.insert("a".into(), Value::F64(0.0));
        m.insert("b".into(), Value::F64(3.0));

        let res = calc_adaptive_simpson(&Value::Record(m), span()).unwrap();
        if let Value::Record(r) = res {
            if let Some(Value::F64(val)) = r.get("value") {
                // ∫_0^3 x^2 dx = 9.0
                assert!((val - 9.0).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn adaptive_central_derivative() {
        let mut m = BTreeMap::new();
        m.insert("expr".into(), Value::String("x^3".into()));
        m.insert("var".into(), Value::String("x".into()));
        m.insert("x".into(), Value::F64(2.0));

        let res = calc_adaptive_derivative(&Value::Record(m), span()).unwrap();
        if let Value::Record(r) = res {
            if let Some(Value::F64(val)) = r.get("value") {
                // d/dx(x^3) at x=2 is 12.0
                assert!((val - 12.0).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn newton_root_finder() {
        let mut m = BTreeMap::new();
        // x^2 - 4 = 0 -> x = 2
        m.insert(
            "exprs".into(),
            Value::List(vec![Value::String("x^2 - 4".into())]),
        );
        m.insert("vars".into(), Value::List(vec![Value::String("x".into())]));
        m.insert("guess".into(), Value::List(vec![Value::F64(1.0)]));

        let res = calc_newton_solve(&Value::Record(m), span()).unwrap();
        if let Value::Record(r) = res {
            if let Some(Value::List(sol)) = r.get("solution") {
                if let Value::F64(x_val) = sol[0] {
                    assert!((x_val - 2.0).abs() < 1e-6);
                }
            }
        }
    }

    #[test]
    fn simulated_annealing_minimizer() {
        let mut m = BTreeMap::new();
        // (x - 3)^2 -> min at x = 3
        m.insert("objective".into(), Value::String("(x - 3)^2".into()));
        m.insert("vars".into(), Value::List(vec![Value::String("x".into())]));
        m.insert(
            "bounds".into(),
            Value::List(vec![Value::List(vec![Value::F64(0.0), Value::F64(10.0)])]),
        );
        m.insert("max_iter".into(), Value::I64(500));
        m.insert("seed".into(), Value::I64(123));

        let res = opt_simulated_annealing(&Value::Record(m), span()).unwrap();
        if let Value::Record(r) = res {
            if let Some(Value::List(best)) = r.get("best_solution") {
                if let Value::F64(x_best) = best[0] {
                    assert!((x_best - 3.0).abs() < 0.2);
                }
            }
        }
    }

    #[test]
    fn vector_calculus_line_integral() {
        let mut m = BTreeMap::new();
        m.insert("expr".into(), Value::String("1.0".into()));
        // circle radius 1: [cos(t), sin(t)] from 0 to pi -> length = pi ≈ 3.14159
        m.insert(
            "curve".into(),
            Value::List(vec![
                Value::String("cos(t)".into()),
                Value::String("sin(t)".into()),
            ]),
        );
        m.insert(
            "t_span".into(),
            Value::List(vec![Value::F64(0.0), Value::F64(std::f64::consts::PI)]),
        );
        m.insert("steps".into(), Value::I64(100));

        let res = vc_line_integral_scalar(&Value::Record(m), span()).unwrap();
        if let Value::Record(r) = res {
            if let Some(Value::F64(len)) = r.get("integral") {
                assert!((len - std::f64::consts::PI).abs() < 0.05);
            }
        }
    }

    #[test]
    fn laplace_transforms_numeric_and_symbolic() {
        let mut m1 = BTreeMap::new();
        // L{1}(s) = 1/s -> for s=2, L{1} = 0.5
        m1.insert("expr".into(), Value::String("1.0".into()));
        m1.insert("s".into(), Value::F64(2.0));
        m1.insert("t_max".into(), Value::F64(15.0));
        m1.insert("steps".into(), Value::I64(200));

        let res1 = xform_laplace_numeric(&Value::Record(m1), span()).unwrap();
        if let Value::Record(r) = res1 {
            if let Some(Value::F64(v)) = r.get("result") {
                assert!((v - 0.5).abs() < 0.01);
            }
        }

        let mut m2 = BTreeMap::new();
        m2.insert("expr".into(), Value::String("t".into()));
        let res2 = xform_laplace_symbolic(&Value::Record(m2), span()).unwrap();
        if let Value::Record(r) = res2 {
            if let Some(Value::String(s)) = r.get("transform") {
                assert!(s.contains("s"));
            }
        }
    }
}
