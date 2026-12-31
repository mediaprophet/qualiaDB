//! Stiff BDF integrators (`bdf1_step`, `bdf2_step`, `integrate_bdf`), forward
//! sensitivity (`integrate_with_sensitivity`), and cubic Hermite dense output.

use super::super::args;
use qualia_core_db::solvers::calculus::ode_advanced::{
    bdf1_step, bdf2_step, hermite_dense_output, integrate_bdf, integrate_with_sensitivity,
};
use vibe::{Diagnostic, Span, Value};

/// Power-law RHS `f(t,y) = rate * y.powf(power)` (defaults rate=-1, power=1 → −y).
fn power_rhs(args_v: &Value) -> impl Fn(f64, f64) -> f64 {
    let rate = args::rec_f64(args_v, "rate").unwrap_or(-1.0);
    let power = args::rec_f64(args_v, "power").unwrap_or(1.0);
    move |_t, y| rate * y.powf(power)
}

/// `Calculus.hermite_dense_output` — cubic Hermite state at θ∈[0,1].
/// Args: `{ y0, f0, y1, f1, h, theta }`. Out: `{ value }`.
pub fn hermite_dense_output_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let y0 = args::rec_f64(args_v, "y0").ok_or_else(|| args::bad(span, "needs y0"))?;
    let f0 = args::rec_f64(args_v, "f0").ok_or_else(|| args::bad(span, "needs f0"))?;
    let y1 = args::rec_f64(args_v, "y1").ok_or_else(|| args::bad(span, "needs y1"))?;
    let f1 = args::rec_f64(args_v, "f1").ok_or_else(|| args::bad(span, "needs f1"))?;
    let h = args::rec_f64(args_v, "h").ok_or_else(|| args::bad(span, "needs h"))?;
    let theta = args::rec_f64(args_v, "theta").ok_or_else(|| args::bad(span, "needs theta"))?;
    Ok(args::record([(
        "value",
        Value::F64(hermite_dense_output(y0, f0, y1, f1, h, theta)),
    )]))
}

/// `Calculus.bdf1_step` — implicit Euler step. Args: `{ t0, y0, h, rate?, power? }`.
pub fn bdf1_step_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let t0 = args::rec_f64(args_v, "t0").ok_or_else(|| args::bad(span, "needs t0"))?;
    let y0 = args::rec_f64(args_v, "y0").ok_or_else(|| args::bad(span, "needs y0"))?;
    let h = args::rec_f64(args_v, "h").ok_or_else(|| args::bad(span, "needs h"))?;
    let f = power_rhs(args_v);
    Ok(args::record([(
        "value",
        Value::F64(bdf1_step(t0, y0, h, f)),
    )]))
}

/// `Calculus.bdf2_step` — BDF2. Args: `{ t1, y1, y0, h, rate?, power? }`.
pub fn bdf2_step_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let t1 = args::rec_f64(args_v, "t1").ok_or_else(|| args::bad(span, "needs t1"))?;
    let y1 = args::rec_f64(args_v, "y1").ok_or_else(|| args::bad(span, "needs y1"))?;
    let y0 = args::rec_f64(args_v, "y0").ok_or_else(|| args::bad(span, "needs y0"))?;
    let h = args::rec_f64(args_v, "h").ok_or_else(|| args::bad(span, "needs h"))?;
    let f = power_rhs(args_v);
    Ok(args::record([(
        "value",
        Value::F64(bdf2_step(t1, y1, y0, h, f)),
    )]))
}

/// `Calculus.integrate_bdf` — BDF2 integration. Args: `{ t0, y0, h, steps, rate?, power? }`.
pub fn integrate_bdf_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let t0 = args::rec_f64(args_v, "t0").ok_or_else(|| args::bad(span, "needs t0"))?;
    let y0 = args::rec_f64(args_v, "y0").ok_or_else(|| args::bad(span, "needs y0"))?;
    let h = args::rec_f64(args_v, "h").ok_or_else(|| args::bad(span, "needs h"))?;
    let steps = args::rec_u64(args_v, "steps").ok_or_else(|| args::bad(span, "needs steps"))?;
    let f = power_rhs(args_v);
    Ok(args::record([(
        "value",
        Value::F64(integrate_bdf(t0, y0, h, steps, f)),
    )]))
}

/// `Calculus.integrate_with_sensitivity` — state + ∂y/∂y₀ via RK4.
/// Args: `{ t0, y0, h, steps, rate?, power? }`. Out: `{ y, sensitivity }`.
pub fn integrate_with_sensitivity_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let t0 = args::rec_f64(args_v, "t0").ok_or_else(|| args::bad(span, "needs t0"))?;
    let y0 = args::rec_f64(args_v, "y0").ok_or_else(|| args::bad(span, "needs y0"))?;
    let h = args::rec_f64(args_v, "h").ok_or_else(|| args::bad(span, "needs h"))?;
    let steps = args::rec_u64(args_v, "steps").ok_or_else(|| args::bad(span, "needs steps"))?;
    let f = power_rhs(args_v);
    let r = integrate_with_sensitivity(t0, y0, h, steps, f);
    Ok(args::record([
        ("y", Value::F64(r.y)),
        ("sensitivity", Value::F64(r.sensitivity)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn span() -> Span {
        Span { start: 0, end: 0 }
    }

    #[test]
    fn hermite_endpoints() {
        let mut m = BTreeMap::new();
        m.insert("y0".into(), Value::F64(1.0));
        m.insert("f0".into(), Value::F64(0.0));
        m.insert("y1".into(), Value::F64(2.0));
        m.insert("f1".into(), Value::F64(0.0));
        m.insert("h".into(), Value::F64(1.0));
        m.insert("theta".into(), Value::F64(0.0));
        let out = hermite_dense_output_host(&Value::Record(m), span()).unwrap();
        assert_eq!(args::rec_f64(&out, "value"), Some(1.0));
    }

    #[test]
    fn bdf1_decay() {
        let mut m = BTreeMap::new();
        m.insert("t0".into(), Value::F64(0.0));
        m.insert("y0".into(), Value::F64(1.0));
        m.insert("h".into(), Value::F64(0.1));
        let out = bdf1_step_host(&Value::Record(m), span()).unwrap();
        let y = args::rec_f64(&out, "value").unwrap();
        assert!(y < 1.0 && y > 0.8);
    }

    #[test]
    fn integrate_bdf_decay() {
        let mut m = BTreeMap::new();
        m.insert("t0".into(), Value::F64(0.0));
        m.insert("y0".into(), Value::F64(1.0));
        m.insert("h".into(), Value::F64(0.1));
        m.insert("steps".into(), Value::U64(10));
        let out = integrate_bdf_host(&Value::Record(m), span()).unwrap();
        let y = args::rec_f64(&out, "value").unwrap();
        assert!(y > 0.0 && y < 1.0);
        assert!((y - (-1.0f64).exp()).abs() < 0.05);
    }

    #[test]
    fn sensitivity_decay() {
        let mut m = BTreeMap::new();
        m.insert("t0".into(), Value::F64(0.0));
        m.insert("y0".into(), Value::F64(1.0));
        m.insert("h".into(), Value::F64(0.05));
        m.insert("steps".into(), Value::U64(20));
        let out = integrate_with_sensitivity_host(&Value::Record(m), span()).unwrap();
        let y = args::rec_f64(&out, "y").unwrap();
        let s = args::rec_f64(&out, "sensitivity").unwrap();
        assert!((y - (-1.0f64).exp()).abs() < 0.02);
        assert!((s - (-1.0f64).exp()).abs() < 0.02);
    }
}
