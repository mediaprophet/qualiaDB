//! Symbolic ODE and PDE solvers plus definite integration and limit at infinity host binds.
//!
//! Wraps `solve_linear_first_order`, `solve_linear_second_order`,
//! `classify_second_order_pde`, `solve_separable`, `solve_first_order_linear_pde`,
//! `integrate_definite`, and `limit_at_infinity`.

use super::super::args;
use qualia_specialized_libs::symbolic_algebra as sa;
use qualia_core_db::specialized_libs::symbolic_ode::{
    classify_second_order_pde as classify_pde, solve_first_order_linear_pde as ode_pde1,
    solve_linear_first_order as ode_lin1, solve_linear_second_order as ode_lin2,
    solve_separable as ode_sep, OdeSolution, PdeClass, PdeSolution,
};
use vibe::{Diagnostic, Span, Value};

fn ode_value(sol: &OdeSolution) -> Value {
    match sol {
        OdeSolution::Explicit(e) => args::record([
            ("kind", Value::String("explicit".into())),
            ("y", Value::String(e.to_string())),
        ]),
        OdeSolution::Implicit { f_y, g_x } => args::record([
            ("kind", Value::String("implicit".into())),
            ("f_y", Value::String(f_y.to_string())),
            ("g_x", Value::String(g_x.to_string())),
        ]),
    }
}

fn pde_class_str(c: PdeClass) -> &'static str {
    match c {
        PdeClass::Elliptic => "elliptic",
        PdeClass::Parabolic => "parabolic",
        PdeClass::Hyperbolic => "hyperbolic",
    }
}

/// `SymbolicAlgebra.integrate_definite` — ∫_a^b expr dx (FTC or Simpson fallback).
/// Args: `{ expr, a, b, var?, steps? }`. Out: `{ value }`.
pub fn integrate_definite(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr = args::rec_str(args_v, "expr").ok_or_else(|| {
        args::bad(
            span,
            "SymbolicAlgebra.integrate_definite needs expr: string",
        )
    })?;
    let a = args::rec_f64(args_v, "a")
        .ok_or_else(|| args::bad(span, "integrate_definite needs a: number"))?;
    let b = args::rec_f64(args_v, "b")
        .ok_or_else(|| args::bad(span, "integrate_definite needs b: number"))?;
    let var = args::rec_str(args_v, "var").unwrap_or("x");
    let steps = args::rec_u64(args_v, "steps").unwrap_or(64) as usize;
    let e = sa::parse(expr).map_err(|e| args::bad(span, format!("parse error: {e}")))?;
    let value =
        qualia_core_db::specialized_libs::symbolic_integration::integrate_definite(&e, var, a, b, steps)
            .ok_or_else(|| args::bad(span, "integrate_definite: non-finite evaluation"))?;
    Ok(args::record([("value", Value::F64(value))]))
}

/// `SymbolicAlgebra.limit_at_infinity` — lim_{x→∞} f(x) via numeric probe.
/// Args: `{ expr, var? }`. Out: `{ value }`.
pub fn limit_at_infinity(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr = args::rec_str(args_v, "expr")
        .ok_or_else(|| args::bad(span, "SymbolicAlgebra.limit_at_infinity needs expr: string"))?;
    let var = args::rec_str(args_v, "var").unwrap_or("x");
    let e = sa::parse(expr).map_err(|e| args::bad(span, format!("parse error: {e}")))?;
    let value = qualia_core_db::specialized_libs::symbolic_limits::limit_at_infinity(&e, var)
        .ok_or_else(|| args::bad(span, "limit_at_infinity: does not appear to converge"))?;
    Ok(args::record([("value", Value::F64(value))]))
}

/// `SymbolicODE.solve_linear_first_order` — `y' + a·y = b` closed form.
/// Args: `{ a, b, var? }`. Out: `{ kind, y }`.
pub fn solve_linear_first_order(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_f64(args_v, "a")
        .ok_or_else(|| args::bad(span, "solve_linear_first_order needs a: number"))?;
    let b = args::rec_f64(args_v, "b")
        .ok_or_else(|| args::bad(span, "solve_linear_first_order needs b: number"))?;
    let var = args::rec_str(args_v, "var").unwrap_or("x");
    Ok(ode_value(&ode_lin1(a, b, var)))
}

/// `SymbolicODE.solve_linear_second_order` — `a·y'' + b·y' + c·y = 0`.
/// Args: `{ a, b, c, var? }`. Out: `{ kind, y }` or error if `a == 0`.
pub fn solve_linear_second_order(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_f64(args_v, "a")
        .ok_or_else(|| args::bad(span, "solve_linear_second_order needs a: number"))?;
    let b = args::rec_f64(args_v, "b")
        .ok_or_else(|| args::bad(span, "solve_linear_second_order needs b: number"))?;
    let c = args::rec_f64(args_v, "c")
        .ok_or_else(|| args::bad(span, "solve_linear_second_order needs c: number"))?;
    let var = args::rec_str(args_v, "var").unwrap_or("x");
    let sol = ode_lin2(a, b, c, var)
        .map_err(|e| args::bad(span, format!("solve_linear_second_order: {e:?}")))?;
    Ok(ode_value(&sol))
}

/// `SymbolicODE.classify_second_order_pde` — elliptic / parabolic / hyperbolic by `B²−4AC`.
/// Args: `{ a_xx, b_xy, c_yy }`. Out: `{ class }`.
pub fn classify_second_order_pde(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a_xx = args::rec_f64(args_v, "a_xx")
        .ok_or_else(|| args::bad(span, "classify_second_order_pde needs a_xx"))?;
    let b_xy = args::rec_f64(args_v, "b_xy")
        .ok_or_else(|| args::bad(span, "classify_second_order_pde needs b_xy"))?;
    let c_yy = args::rec_f64(args_v, "c_yy")
        .ok_or_else(|| args::bad(span, "classify_second_order_pde needs c_yy"))?;
    let class = classify_pde(a_xx, b_xy, c_yy);
    Ok(args::record([(
        "class",
        Value::String(pde_class_str(class).into()),
    )]))
}

/// `SymbolicODE.solve_separable` — `y' = g(x)·h(y)` → implicit ∫dy/h = ∫g dx + C.
/// Args: `{ g, h, x?, y? }`. Out: `{ kind, f_y, g_x }` or error.
pub fn solve_separable(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let g = args::rec_str(args_v, "g")
        .ok_or_else(|| args::bad(span, "SymbolicODE.solve_separable needs g: string"))?;
    let h = args::rec_str(args_v, "h")
        .ok_or_else(|| args::bad(span, "SymbolicODE.solve_separable needs h: string"))?;
    let xvar = args::rec_str(args_v, "x").unwrap_or("x");
    let yvar = args::rec_str(args_v, "y").unwrap_or("y");
    let g_e = sa::parse(g).map_err(|e| args::bad(span, format!("parse g: {e}")))?;
    let h_e = sa::parse(h).map_err(|e| args::bad(span, format!("parse h: {e}")))?;
    let sol = ode_sep(&g_e, &h_e, xvar, yvar)
        .map_err(|e| args::bad(span, format!("solve_separable: {e:?}")))?;
    Ok(ode_value(&sol))
}

/// `SymbolicODE.solve_first_order_linear_pde` — `a·uₓ + b·u_y = 0` characteristics.
/// Args: `{ a, b, x?, y? }`. Out: `{ kind, invariant }`.
pub fn solve_first_order_linear_pde(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_f64(args_v, "a")
        .ok_or_else(|| args::bad(span, "solve_first_order_linear_pde needs a: number"))?;
    let b = args::rec_f64(args_v, "b")
        .ok_or_else(|| args::bad(span, "solve_first_order_linear_pde needs b: number"))?;
    let xvar = args::rec_str(args_v, "x").unwrap_or("x");
    let yvar = args::rec_str(args_v, "y").unwrap_or("y");
    let sol = ode_pde1(a, b, xvar, yvar)
        .map_err(|e| args::bad(span, format!("solve_first_order_linear_pde: {e:?}")))?;
    match sol {
        PdeSolution::GeneralFunctionOf { invariant } => Ok(args::record([
            ("kind", Value::String("general_function_of".into())),
            ("invariant", Value::String(invariant.to_string())),
        ])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn span() -> Span {
        Span { start: 0, end: 0 }
    }

    #[test]
    fn integrate_definite_x_squared_zero_to_one() {
        let mut m = BTreeMap::new();
        m.insert("expr".into(), Value::String("x^2".into()));
        m.insert("a".into(), Value::F64(0.0));
        m.insert("b".into(), Value::F64(1.0));
        let out = integrate_definite(&Value::Record(m), span()).unwrap();
        assert!((args::rec_f64(&out, "value").unwrap() - 1.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn limit_at_infinity_rational() {
        let mut m = BTreeMap::new();
        m.insert(
            "expr".into(),
            Value::String("(2*x^2 + 3) / (x^2 - 1)".into()),
        );
        let out = limit_at_infinity(&Value::Record(m), span()).unwrap();
        assert!((args::rec_f64(&out, "value").unwrap() - 2.0).abs() < 1e-3);
    }

    #[test]
    fn lin1_constant_coeff() {
        let mut m = BTreeMap::new();
        m.insert("a".into(), Value::F64(2.0));
        m.insert("b".into(), Value::F64(4.0));
        let out = solve_linear_first_order(&Value::Record(m), span()).unwrap();
        assert_eq!(args::rec_str(&out, "kind"), Some("explicit"));
        let y = args::rec_str(&out, "y").unwrap();
        assert!(y.contains('C') || y.contains('e'), "got {y}");
    }

    #[test]
    fn lin2_distinct_real() {
        let mut m = BTreeMap::new();
        m.insert("a".into(), Value::F64(1.0));
        m.insert("b".into(), Value::F64(-3.0));
        m.insert("c".into(), Value::F64(2.0));
        let out = solve_linear_second_order(&Value::Record(m), span()).unwrap();
        assert_eq!(args::rec_str(&out, "kind"), Some("explicit"));
        let y = args::rec_str(&out, "y").unwrap();
        assert!(y.contains("C1") && y.contains("C2"), "got {y}");
    }

    #[test]
    fn lin2_rejects_zero_a() {
        let mut m = BTreeMap::new();
        m.insert("a".into(), Value::F64(0.0));
        m.insert("b".into(), Value::F64(1.0));
        m.insert("c".into(), Value::F64(1.0));
        assert!(solve_linear_second_order(&Value::Record(m), span()).is_err());
    }

    #[test]
    fn classify_laplace_elliptic() {
        let mut m = BTreeMap::new();
        m.insert("a_xx".into(), Value::F64(1.0));
        m.insert("b_xy".into(), Value::F64(0.0));
        m.insert("c_yy".into(), Value::F64(1.0));
        let out = classify_second_order_pde(&Value::Record(m), span()).unwrap();
        assert_eq!(args::rec_str(&out, "class"), Some("elliptic"));
    }

    #[test]
    fn classify_wave_hyperbolic() {
        let mut m = BTreeMap::new();
        m.insert("a_xx".into(), Value::F64(1.0));
        m.insert("b_xy".into(), Value::F64(0.0));
        m.insert("c_yy".into(), Value::F64(-1.0));
        let out = classify_second_order_pde(&Value::Record(m), span()).unwrap();
        assert_eq!(args::rec_str(&out, "class"), Some("hyperbolic"));
    }

    #[test]
    fn solve_separable_growth() {
        let mut m = BTreeMap::new();
        m.insert("g".into(), Value::String("1".into()));
        m.insert("h".into(), Value::String("y".into()));
        let out = solve_separable(&Value::Record(m), span()).unwrap();
        assert_eq!(args::rec_str(&out, "kind"), Some("implicit"));
        let f_y = args::rec_str(&out, "f_y").unwrap();
        assert!(f_y.contains("ln") || f_y.contains("log"), "got {f_y}");
    }

    #[test]
    fn solve_separable_fails_closed() {
        let mut m = BTreeMap::new();
        m.insert("g".into(), Value::String("1".into()));
        m.insert("h".into(), Value::String("sin(y^2)".into()));
        assert!(solve_separable(&Value::Record(m), span()).is_err());
    }

    #[test]
    fn first_order_linear_pde_invariant() {
        let mut m = BTreeMap::new();
        m.insert("a".into(), Value::F64(1.0));
        m.insert("b".into(), Value::F64(2.0));
        let out = solve_first_order_linear_pde(&Value::Record(m), span()).unwrap();
        assert_eq!(args::rec_str(&out, "kind"), Some("general_function_of"));
        let inv = args::rec_str(&out, "invariant").unwrap();
        assert!(inv.contains('x') && inv.contains('y'), "got {inv}");
    }

    #[test]
    fn pde_rejects_zero_coeffs() {
        let mut m = BTreeMap::new();
        m.insert("a".into(), Value::F64(0.0));
        m.insert("b".into(), Value::F64(0.0));
        assert!(solve_first_order_linear_pde(&Value::Record(m), span()).is_err());
    }
}
