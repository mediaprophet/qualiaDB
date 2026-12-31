//! Correlation invoke seams — Pearson, Spearman, and Kendall (`solvers::statistics::correlation`).

use super::super::args;
use qualia_core_db::solvers::statistics::correlation::{self, pearson};
use vibe::{Diagnostic, Span, Value};

/// VibeScript seam: Pearson r.
pub fn pearson_r(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec(args_v, "x")
        .and_then(args::f64s)
        .ok_or_else(|| args::bad(span, "pearson needs x"))?;
    let y = args::rec(args_v, "y")
        .and_then(args::f64s)
        .ok_or_else(|| args::bad(span, "pearson needs y"))?;
    pearson(&x, &y)
        .map(Value::F64)
        .ok_or_else(|| args::bad(span, "pearson needs two series of length ≥ 2"))
}

/// `Statistics.spearman` — Spearman rank correlation.
/// Args: { x: [f64], y: [f64] }
pub fn spearman(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64_list(args, "x")
        .ok_or_else(|| args::bad(span, "Statistics.spearman needs x"))?;
    let y = args::rec_f64_list(args, "y")
        .ok_or_else(|| args::bad(span, "Statistics.spearman needs y"))?;
    correlation::spearman(&x, &y)
        .map(Value::F64)
        .ok_or_else(|| args::bad(span, "spearman undefined"))
}

/// `Statistics.kendall` — Kendall's tau rank correlation.
/// Args: { x: [f64], y: [f64] }
pub fn kendall(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64_list(args, "x")
        .ok_or_else(|| args::bad(span, "Statistics.kendall needs x"))?;
    let y = args::rec_f64_list(args, "y")
        .ok_or_else(|| args::bad(span, "Statistics.kendall needs y"))?;
    correlation::kendall(&x, &y)
        .map(Value::F64)
        .ok_or_else(|| args::bad(span, "kendall undefined"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn perfect_positive() {
        let mut m = BTreeMap::new();
        m.insert("x".into(), args::f64_list_value(vec![1.0, 2.0, 3.0]));
        m.insert("y".into(), args::f64_list_value(vec![2.0, 4.0, 6.0]));
        match pearson_r(&Value::Record(m), Span { start: 0, end: 0 }).unwrap() {
            Value::F64(r) => assert!((r - 1.0).abs() < 1e-9),
            other => panic!("{other:?}"),
        }
    }
}
