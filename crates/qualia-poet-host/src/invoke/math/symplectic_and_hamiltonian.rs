//! Symplectic integrators (`verlet_step`, `ruth3_step`, `yoshida4_step`,
//! `stormer_verlet_step`), Hamiltonian invariant drift, and canonical Poisson brackets.

use super::super::args;
use qualia_core_db::solvers::calculus::analysis::Vector;
use qualia_core_db::solvers::calculus::mechanics::{
    canonical_poisson_bracket, invariant_drift as mechanics_invariant_drift, stormer_verlet_step,
    PhaseState,
};
use qualia_core_db::solvers::calculus::ode_advanced::{ruth3_step, verlet_step, yoshida4_step};
use vibe::{Diagnostic, Span, Value};

/// Harmonic-oscillator defaults: `force(q)=−k·q`, `kinetic_velocity(p)=p/m`.
fn harmonic_force_kv(args_v: &Value) -> (impl Fn(f64) -> f64, impl Fn(f64) -> f64) {
    let k = args::rec_f64(args_v, "k").unwrap_or(1.0);
    let mass = args::rec_f64(args_v, "mass").unwrap_or(1.0);
    let force = move |q: f64| -k * q;
    let kv = move |p: f64| p / mass;
    (force, kv)
}

fn vec2(vals: &[f64], span: Span, what: &str) -> Result<Vector<2>, Diagnostic> {
    if vals.len() != 2 {
        return Err(args::bad(span, format!("{what}: need length-2 [f64]")));
    }
    Ok(Vector::new([vals[0], vals[1]]))
}

/// `Calculus.invariant_drift` — absolute/relative drift of a conserved quantity.
/// Args: `{ initial, final }`. Out: `{ absolute_drift, relative_drift }`.
pub fn invariant_drift_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let initial =
        args::rec_f64(args_v, "initial").ok_or_else(|| args::bad(span, "needs initial"))?;
    let final_value =
        args::rec_f64(args_v, "final").ok_or_else(|| args::bad(span, "needs final"))?;
    let drift = mechanics_invariant_drift(initial, final_value)
        .map_err(|e| args::bad(span, format!("invariant_drift: {e:?}")))?;
    Ok(args::record([
        ("absolute_drift", Value::F64(drift.absolute_drift)),
        ("relative_drift", Value::F64(drift.relative_drift)),
    ]))
}

/// `Calculus.verlet_step` — one Störmer–Verlet step. Args: `{ q, p, h, k?, mass? }`.
pub fn verlet_step_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let q = args::rec_f64(args_v, "q").ok_or_else(|| args::bad(span, "needs q"))?;
    let p = args::rec_f64(args_v, "p").ok_or_else(|| args::bad(span, "needs p"))?;
    let h = args::rec_f64(args_v, "h").ok_or_else(|| args::bad(span, "needs h"))?;
    let (force, kv) = harmonic_force_kv(args_v);
    let (q_new, p_new) = verlet_step(q, p, h, force, kv);
    Ok(args::record([
        ("q", Value::F64(q_new)),
        ("p", Value::F64(p_new)),
    ]))
}

/// `Calculus.ruth3_step` — one Ruth 3rd-order symplectic step.
pub fn ruth3_step_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let q = args::rec_f64(args_v, "q").ok_or_else(|| args::bad(span, "needs q"))?;
    let p = args::rec_f64(args_v, "p").ok_or_else(|| args::bad(span, "needs p"))?;
    let h = args::rec_f64(args_v, "h").ok_or_else(|| args::bad(span, "needs h"))?;
    let (force, kv) = harmonic_force_kv(args_v);
    let (q_new, p_new) = ruth3_step(q, p, h, force, kv);
    Ok(args::record([
        ("q", Value::F64(q_new)),
        ("p", Value::F64(p_new)),
    ]))
}

/// `Calculus.yoshida4_step` — one Yoshida 4th-order symplectic step.
pub fn yoshida4_step_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let q = args::rec_f64(args_v, "q").ok_or_else(|| args::bad(span, "needs q"))?;
    let p = args::rec_f64(args_v, "p").ok_or_else(|| args::bad(span, "needs p"))?;
    let h = args::rec_f64(args_v, "h").ok_or_else(|| args::bad(span, "needs h"))?;
    let (force, kv) = harmonic_force_kv(args_v);
    let (q_new, p_new) = yoshida4_step(q, p, h, force, kv);
    Ok(args::record([
        ("q", Value::F64(q_new)),
        ("p", Value::F64(p_new)),
    ]))
}

/// `Calculus.canonical_poisson_bracket` — {df_dq,df_dp,dg_dq,dg_dp: [f64;2]} → f64.
pub fn canonical_poisson_bracket_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let df_dq = args::rec_f64_list(args_v, "df_dq")
        .ok_or_else(|| args::bad(span, "canonical_poisson_bracket needs df_dq"))?;
    let df_dp = args::rec_f64_list(args_v, "df_dp")
        .ok_or_else(|| args::bad(span, "canonical_poisson_bracket needs df_dp"))?;
    let dg_dq = args::rec_f64_list(args_v, "dg_dq")
        .ok_or_else(|| args::bad(span, "canonical_poisson_bracket needs dg_dq"))?;
    let dg_dp = args::rec_f64_list(args_v, "dg_dp")
        .ok_or_else(|| args::bad(span, "canonical_poisson_bracket needs dg_dp"))?;
    let bracket = canonical_poisson_bracket(
        vec2(&df_dq, span, "df_dq")?,
        vec2(&df_dp, span, "df_dp")?,
        vec2(&dg_dq, span, "dg_dq")?,
        vec2(&dg_dp, span, "dg_dp")?,
    )
    .map_err(|e| args::bad(span, format!("canonical_poisson_bracket: {e:?}")))?;
    Ok(Value::F64(bracket))
}

/// `Calculus.stormer_verlet_step` — 1-D harmonic Störmer–Verlet.
/// Args: `{ q, p, h, k?, mass? }`. Out: `{ q, p }`.
pub fn stormer_verlet_step_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let q = args::rec_f64(args_v, "q").ok_or_else(|| args::bad(span, "needs q"))?;
    let p = args::rec_f64(args_v, "p").ok_or_else(|| args::bad(span, "needs p"))?;
    let h = args::rec_f64(args_v, "h").ok_or_else(|| args::bad(span, "needs h"))?;
    let k = args::rec_f64(args_v, "k").unwrap_or(1.0);
    let mass = args::rec_f64(args_v, "mass").unwrap_or(1.0);
    let mut state = PhaseState {
        q: Vector::new([q]),
        p: Vector::new([p]),
    };
    stormer_verlet_step(
        &mut state,
        h,
        |qq| Vector::new([k * qq.data[0]]),
        |pp| Vector::new([pp.data[0] / mass]),
    )
    .map_err(|e| args::bad(span, format!("stormer_verlet_step: {e:?}")))?;
    Ok(args::record([
        ("q", Value::F64(state.q.data[0])),
        ("p", Value::F64(state.p.data[0])),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn span() -> Span {
        Span { start: 0, end: 0 }
    }

    fn qp_h(q: f64, p: f64, h: f64) -> Value {
        let mut m = BTreeMap::new();
        m.insert("q".into(), Value::F64(q));
        m.insert("p".into(), Value::F64(p));
        m.insert("h".into(), Value::F64(h));
        Value::Record(m)
    }

    #[test]
    fn invariant_drift_zero() {
        let mut m = BTreeMap::new();
        m.insert("initial".into(), Value::F64(2.0));
        m.insert("final".into(), Value::F64(2.0));
        let out = invariant_drift_host(&Value::Record(m), span()).unwrap();
        assert_eq!(args::rec_f64(&out, "absolute_drift"), Some(0.0));
    }

    #[test]
    fn verlet_conserves_energy_approx() {
        let out = verlet_step_host(&qp_h(1.0, 0.0, 0.01), span()).unwrap();
        let q = args::rec_f64(&out, "q").unwrap();
        let p = args::rec_f64(&out, "p").unwrap();
        let e0 = 0.5;
        let e1 = 0.5 * q * q + 0.5 * p * p;
        assert!((e1 - e0).abs() < 1e-4);
    }

    #[test]
    fn ruth3_and_yoshida4_move() {
        let out_r = ruth3_step_host(&qp_h(1.0, 0.0, 0.1), span()).unwrap();
        assert!(args::rec_f64(&out_r, "q").unwrap().abs() < 1.0);
        assert!(args::rec_f64(&out_r, "p").unwrap().abs() > 0.0);

        let out_y = yoshida4_step_host(&qp_h(1.0, 0.0, 0.1), span()).unwrap();
        assert!(args::rec_f64(&out_y, "q").unwrap().abs() < 1.0);
    }

    #[test]
    fn canonical_poisson_bracket_antisym() {
        let mut m = BTreeMap::new();
        m.insert("df_dq".into(), args::f64_list_value([1.0, 2.0]));
        m.insert("df_dp".into(), args::f64_list_value([3.0, 4.0]));
        m.insert("dg_dq".into(), args::f64_list_value([-2.0, 1.0]));
        m.insert("dg_dp".into(), args::f64_list_value([0.5, 3.0]));
        let fg = match canonical_poisson_bracket_host(&Value::Record(m.clone()), span()).unwrap() {
            Value::F64(x) => x,
            other => panic!("{other:?}"),
        };
        let mut swap = BTreeMap::new();
        swap.insert("df_dq".into(), m.remove("dg_dq").unwrap());
        swap.insert("df_dp".into(), m.remove("dg_dp").unwrap());
        swap.insert("dg_dq".into(), m.remove("df_dq").unwrap());
        swap.insert("dg_dp".into(), m.remove("df_dp").unwrap());
        let gf = match canonical_poisson_bracket_host(&Value::Record(swap), span()).unwrap() {
            Value::F64(x) => x,
            other => panic!("{other:?}"),
        };
        assert!((fg + gf).abs() < 1e-12);
    }

    #[test]
    fn stormer_verlet_energy_approx() {
        let out = stormer_verlet_step_host(&qp_h(1.0, 0.0, 0.01), span()).unwrap();
        let q = args::rec_f64(&out, "q").unwrap();
        let p = args::rec_f64(&out, "p").unwrap();
        let e0 = 0.5;
        let e1 = 0.5 * q * q + 0.5 * p * p;
        assert!((e1 - e0).abs() < 1e-4);
    }
}
