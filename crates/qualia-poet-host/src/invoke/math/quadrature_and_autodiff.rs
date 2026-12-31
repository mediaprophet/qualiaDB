//! Adaptive Gauss–Kronrod quadrature, Jacobian/vector-Jacobian products (`jvp`, `vjp`),
//! exterior permutation parity, packed f32 pair codec, and top-k activation ranking.

use super::super::args;
use qualia_core_db::solvers::calculus::analysis::{LinearMap, Vector};
use qualia_core_db::solvers::calculus::differential::{jvp, vjp};
use qualia_core_db::solvers::calculus::exterior::permutation_parity as exterior_permutation_parity;
use qualia_core_db::solvers::calculus::grid::{pack_f32_pair, unpack_f32_pair};
use qualia_core_db::solvers::calculus::quadrature::adaptive_gauss_kronrod_15;
use qualia_core_db::solvers::graph_opt::top_k as graph_top_k;
use qualia_specialized_libs::symbolic_algebra::{self as sa, Expr};
use std::collections::HashMap;
use vibe::{Diagnostic, Span, Value};

fn parse_expr(s: &str, span: Span) -> Result<Expr, Diagnostic> {
    sa::parse(s).map_err(|e| args::bad(span, format!("failed to parse expression '{s}': {e}")))
}

fn vec2(vals: &[f64], span: Span, what: &str) -> Result<Vector<2>, Diagnostic> {
    if vals.len() != 2 {
        return Err(args::bad(span, format!("{what}: need length-2 [f64]")));
    }
    Ok(Vector::new([vals[0], vals[1]]))
}

fn parse_matrix_2x2(a_val: &Value, span: Span, what: &str) -> Result<LinearMap<2, 2>, Diagnostic> {
    let rows = args::list(a_val)
        .ok_or_else(|| args::bad(span, format!("{what}: a must be [[f64;2];2]")))?;
    if rows.len() != 2 {
        return Err(args::bad(span, format!("{what}: need 2×2 matrix")));
    }
    let mut coef = [[0.0; 2]; 2];
    for (i, row) in rows.iter().enumerate() {
        let vals =
            args::f64s(row).ok_or_else(|| args::bad(span, format!("{what}: row must be [f64]")))?;
        if vals.len() != 2 {
            return Err(args::bad(span, format!("{what}: each row length 2")));
        }
        coef[i][0] = vals[0];
        coef[i][1] = vals[1];
    }
    Ok(LinearMap::new(coef))
}

/// `Calculus.adaptive_gauss_kronrod_15` — G7-K15 adaptive quadrature.
/// Args: `{ expr, a, b, var?, tolerance?, max_evaluations? }`.
pub fn adaptive_gauss_kronrod_15_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr_str = args::rec_str(args_v, "expr")
        .ok_or_else(|| args::bad(span, "adaptive_gauss_kronrod_15 needs expr: string"))?;
    let var_name = args::rec_str(args_v, "var").unwrap_or("x");
    let a = args::rec_f64(args_v, "a")
        .ok_or_else(|| args::bad(span, "adaptive_gauss_kronrod_15 needs a"))?;
    let b = args::rec_f64(args_v, "b")
        .ok_or_else(|| args::bad(span, "adaptive_gauss_kronrod_15 needs b"))?;
    let tol = args::rec_f64(args_v, "tolerance").unwrap_or(1e-8);
    let max_evals = args::rec_i64(args_v, "max_evaluations").unwrap_or(10_000) as u32;
    let expr = parse_expr(expr_str, span)?;
    let f = |x: f64| -> f64 {
        let mut env = HashMap::new();
        env.insert(var_name.to_string(), x);
        expr.eval(&env).unwrap_or(f64::NAN)
    };
    match adaptive_gauss_kronrod_15(f, a, b, tol, max_evals) {
        Ok(res) => Ok(args::record([
            ("value", Value::F64(res.value)),
            ("absolute_error", Value::F64(res.absolute_error)),
            ("evaluations", Value::I64(res.evaluations as i64)),
            ("intervals", Value::I64(res.intervals as i64)),
        ])),
        Err(e) => Err(args::bad(span, format!("adaptive_gauss_kronrod_15: {e:?}"))),
    }
}

/// `Calculus.jvp` — Jacobian-vector product for a fixed 2×2 map.
/// Args: `{ a: [[f64;2];2], v: [f64;2] }`. Out: `{ out: [f64;2] }`.
pub fn jvp_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a_val = args::rec(args_v, "a").ok_or_else(|| args::bad(span, "jvp needs a"))?;
    let v = args::rec_f64_list(args_v, "v").ok_or_else(|| args::bad(span, "jvp needs v"))?;
    let map = parse_matrix_2x2(a_val, span, "jvp")?;
    let out =
        jvp(&map, vec2(&v, span, "v")?).map_err(|e| args::bad(span, format!("jvp: {e:?}")))?;
    Ok(args::record([(
        "out",
        Value::List(vec![Value::F64(out.data[0]), Value::F64(out.data[1])]),
    )]))
}

/// `Calculus.vjp` — vector-Jacobian product for a fixed 2×2 map.
/// Args: `{ a: [[f64;2];2], w: [f64;2] }`. Out: `{ out: [f64;2] }`.
pub fn vjp_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a_val = args::rec(args_v, "a").ok_or_else(|| args::bad(span, "vjp needs a"))?;
    let w = args::rec_f64_list(args_v, "w").ok_or_else(|| args::bad(span, "vjp needs w"))?;
    let map = parse_matrix_2x2(a_val, span, "vjp")?;
    let out =
        vjp(&map, vec2(&w, span, "w")?).map_err(|e| args::bad(span, format!("vjp: {e:?}")))?;
    Ok(args::record([(
        "out",
        Value::List(vec![Value::F64(out.data[0]), Value::F64(out.data[1])]),
    )]))
}

/// `Calculus.permutation_parity` — +1 even / −1 odd. Args: `{ permutation: [u64] }`.
pub fn permutation_parity_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let raw = args::rec_u64_list(args_v, "permutation")
        .ok_or_else(|| args::bad(span, "needs permutation: u64 list"))?;
    let perm: Vec<usize> = raw.into_iter().map(|v| v as usize).collect();
    let parity = exterior_permutation_parity(&perm)
        .map_err(|e| args::bad(span, format!("permutation_parity: {e:?}")))?;
    Ok(args::record([("parity", Value::I64(i64::from(parity)))]))
}

/// `Calculus.pack_f32_pair` — pack two f32 into one u64. Args: `{ step, comp }`.
pub fn pack_f32_pair_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let step = args::rec_f64(args_v, "step").ok_or_else(|| args::bad(span, "needs step"))? as f32;
    let comp = args::rec_f64(args_v, "comp").ok_or_else(|| args::bad(span, "needs comp"))? as f32;
    Ok(args::record([(
        "packed",
        Value::U64(pack_f32_pair(step, comp)),
    )]))
}

/// `Calculus.unpack_f32_pair` — unpack u64 → `{ step, comp }`.
pub fn unpack_f32_pair_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let packed = args::rec_u64(args_v, "packed").ok_or_else(|| args::bad(span, "needs packed"))?;
    let (step, comp) = unpack_f32_pair(packed);
    Ok(args::record([
        ("step", Value::F64(f64::from(step))),
        ("comp", Value::F64(f64::from(comp))),
    ]))
}

/// `GraphReasoning.top_k` — indices of top-k activations. Args: `{ activation, k }`.
pub fn top_k_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let activation = args::rec(args_v, "activation")
        .and_then(args::f64s)
        .ok_or_else(|| args::bad(span, "needs activation: f64 list"))?;
    let k = args::rec_u64(args_v, "k").unwrap_or(3) as usize;
    let idx = graph_top_k(&activation, k);
    Ok(args::record([(
        "indices",
        Value::List(idx.into_iter().map(|i| Value::U64(i as u64)).collect()),
    )]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn span() -> Span {
        Span { start: 0, end: 0 }
    }

    #[test]
    fn adaptive_gauss_kronrod_x2() {
        let mut m = BTreeMap::new();
        m.insert("expr".into(), Value::String("x^2".into()));
        m.insert("a".into(), Value::F64(0.0));
        m.insert("b".into(), Value::F64(3.0));
        let out = adaptive_gauss_kronrod_15_host(&Value::Record(m), span()).unwrap();
        let v = args::rec_f64(&out, "value").unwrap();
        assert!((v - 9.0).abs() < 1e-6);
    }

    #[test]
    fn jvp_identity() {
        let mut m = BTreeMap::new();
        m.insert(
            "a".into(),
            Value::List(vec![
                Value::List(vec![Value::F64(1.0), Value::F64(0.0)]),
                Value::List(vec![Value::F64(0.0), Value::F64(1.0)]),
            ]),
        );
        m.insert("v".into(), args::f64_list_value([3.0, -1.0]));
        let out = jvp_host(&Value::Record(m), span()).unwrap();
        let o = args::rec_f64_list(&out, "out").unwrap();
        assert!((o[0] - 3.0).abs() < 1e-12);
        assert!((o[1] + 1.0).abs() < 1e-12);
    }

    #[test]
    fn vjp_transpose() {
        let mut m = BTreeMap::new();
        m.insert(
            "a".into(),
            Value::List(vec![
                Value::List(vec![Value::F64(1.0), Value::F64(2.0)]),
                Value::List(vec![Value::F64(3.0), Value::F64(4.0)]),
            ]),
        );
        m.insert("w".into(), args::f64_list_value([1.0, 0.0]));
        let out = vjp_host(&Value::Record(m), span()).unwrap();
        let o = args::rec_f64_list(&out, "out").unwrap();
        assert!((o[0] - 1.0).abs() < 1e-12);
        assert!((o[1] - 2.0).abs() < 1e-12);
    }

    #[test]
    fn permutation_parity_swap() {
        let mut m = BTreeMap::new();
        m.insert(
            "permutation".into(),
            Value::List(vec![Value::U64(1), Value::U64(0)]),
        );
        let out = permutation_parity_host(&Value::Record(m), span()).unwrap();
        assert_eq!(args::rec_i64(&out, "parity"), Some(-1));
    }

    #[test]
    fn pack_unpack_roundtrip() {
        let mut m = BTreeMap::new();
        m.insert("step".into(), Value::F64(1.5));
        m.insert("comp".into(), Value::F64(-0.25));
        let packed = pack_f32_pair_host(&Value::Record(m), span()).unwrap();
        let p = args::rec_u64(&packed, "packed").unwrap();
        let mut u = BTreeMap::new();
        u.insert("packed".into(), Value::U64(p));
        let out = unpack_f32_pair_host(&Value::Record(u), span()).unwrap();
        assert!((args::rec_f64(&out, "step").unwrap() - 1.5).abs() < 1e-6);
        assert!((args::rec_f64(&out, "comp").unwrap() + 0.25).abs() < 1e-6);
    }

    #[test]
    fn top_k_order() {
        let mut m = BTreeMap::new();
        m.insert(
            "activation".into(),
            args::f64_list_value(vec![0.1, 0.9, 0.4]),
        );
        m.insert("k".into(), Value::U64(2));
        let out = top_k_host(&Value::Record(m), span()).unwrap();
        let Value::List(xs) = args::rec(&out, "indices").unwrap() else {
            panic!("indices");
        };
        assert_eq!(xs[0], Value::U64(1));
        assert_eq!(xs[1], Value::U64(2));
    }
}
