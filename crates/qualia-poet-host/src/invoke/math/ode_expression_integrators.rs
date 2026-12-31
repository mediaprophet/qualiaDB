//! Multi-step symbolic-expression ODE integrators (RK4, DOPRI5, BDF, symplectic step).

use qualia_core_db::solvers::calculus::ode_adaptive::{integrate_dopri5, AdaptiveOdeConfig, OdeError};
use qualia_core_db::solvers::calculus::ode_advanced::{ruth3_step, verlet_step, yoshida4_step};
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

fn eval_expr(expr: &Expr, env: &HashMap<String, f64>, span: Span) -> Result<f64, Diagnostic> {
    expr.eval(env).ok_or_else(|| {
        args::bad(
            span,
            "evaluation failed (unbound variable or non-finite result)",
        )
    })
}

// ── 1. ODE Integrators ─────────────────────────────────────────────────────────

/// `Ode.rk4_integrate` — Multi-step Runge-Kutta 4th order ODE integrator.
/// Args: { system: [string] | string, vars: [string], t_span: [f64, f64], y0: [f64] | f64, dt: f64 }
pub fn ode_rk4_integrate(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let t_span = args::rec_f64_list(args_v, "t_span")
        .ok_or_else(|| args::bad(span, "Ode.rk4_integrate needs t_span: [t0, t_final]"))?;
    if t_span.len() != 2 || t_span[1] <= t_span[0] {
        return Err(args::bad(
            span,
            "t_span must be [t0, t_final] with t_final > t0",
        ));
    }
    let t0 = t_span[0];
    let t_final = t_span[1];

    let dt = args::rec_f64(args_v, "dt")
        .ok_or_else(|| args::bad(span, "Ode.rk4_integrate needs dt: number"))?;
    if dt <= 0.0 || !dt.is_finite() {
        return Err(args::bad(span, "dt must be a positive finite number"));
    }

    let vars = args::rec_str_list(args_v, "vars").unwrap_or_else(|| vec!["y".to_string()]);
    let system_strs = if let Some(sys) = args::rec_str_list(args_v, "system") {
        sys
    } else if let Some(s) = args::rec_str(args_v, "system") {
        vec![s.to_string()]
    } else {
        return Err(args::bad(
            span,
            "Ode.rk4_integrate needs system: [string] or string",
        ));
    };

    let n = vars.len();
    if system_strs.len() != n {
        return Err(args::bad(
            span,
            "number of system equations must match number of variables",
        ));
    }

    let y0_vec = if let Some(y_list) = args::rec_f64_list(args_v, "y0") {
        y_list
    } else if let Some(y_scalar) = args::rec_f64(args_v, "y0") {
        vec![y_scalar]
    } else {
        return Err(args::bad(
            span,
            "Ode.rk4_integrate needs y0: [number] or number",
        ));
    };
    if y0_vec.len() != n {
        return Err(args::bad(
            span,
            "initial state y0 dimension must match number of variables",
        ));
    }

    let exprs = parse_expr_list(&system_strs, span)?;
    let mut current_t = t0;
    let mut current_y = y0_vec.clone();

    let mut times = vec![Value::F64(t0)];
    let mut trajectory = vec![Value::List(
        current_y.iter().map(|&v| Value::F64(v)).collect(),
    )];

    let num_steps = ((t_final - t0) / dt).ceil() as usize;
    let max_steps = 100_000;
    if num_steps > max_steps {
        return Err(args::bad(
            span,
            format!("step count {num_steps} exceeds maximum of {max_steps}"),
        ));
    }

    let eval_deriv = |t: f64, y: &[f64]| -> Result<Vec<f64>, Diagnostic> {
        let mut env = HashMap::new();
        env.insert("t".to_string(), t);
        for (i, v) in vars.iter().enumerate() {
            env.insert(v.clone(), y[i]);
        }
        let mut dy = Vec::with_capacity(n);
        for e in &exprs {
            dy.push(eval_expr(e, &env, span)?);
        }
        Ok(dy)
    };

    for _ in 0..num_steps {
        let h = if current_t + dt > t_final {
            t_final - current_t
        } else {
            dt
        };
        if h <= 1e-15 {
            break;
        }

        let k1 = eval_deriv(current_t, &current_y)?;

        let mut y_temp = vec![0.0; n];
        for i in 0..n {
            y_temp[i] = current_y[i] + 0.5 * h * k1[i];
        }
        let k2 = eval_deriv(current_t + 0.5 * h, &y_temp)?;

        for i in 0..n {
            y_temp[i] = current_y[i] + 0.5 * h * k2[i];
        }
        let k3 = eval_deriv(current_t + 0.5 * h, &y_temp)?;

        for i in 0..n {
            y_temp[i] = current_y[i] + h * k3[i];
        }
        let k4 = eval_deriv(current_t + h, &y_temp)?;

        for i in 0..n {
            current_y[i] += (h / 6.0) * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
        }
        current_t += h;

        times.push(Value::F64(current_t));
        trajectory.push(Value::List(
            current_y.iter().map(|&v| Value::F64(v)).collect(),
        ));
    }

    let final_state: Vec<Value> = current_y.iter().map(|&v| Value::F64(v)).collect();
    Ok(args::record([
        ("times", Value::List(times)),
        ("trajectory", Value::List(trajectory)),
        ("final_state", Value::List(final_state)),
        ("steps", Value::I64(num_steps as i64)),
    ]))
}

/// `Ode.dopri5` — Adaptive Dormand-Prince 5(4) integrator.
/// Args: { system: [string], vars: [string], t_span: [f64, f64], y0: [f64], abs_tol?: f64, rel_tol?: f64 }
pub fn ode_dopri5(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let t_span = args::rec_f64_list(args_v, "t_span")
        .ok_or_else(|| args::bad(span, "Ode.dopri5 needs t_span: [t0, t_final]"))?;
    if t_span.len() != 2 || t_span[1] <= t_span[0] {
        return Err(args::bad(
            span,
            "t_span must be [t0, t_final] with t_final > t0",
        ));
    }
    let t0 = t_span[0];
    let t_final = t_span[1];

    let vars = args::rec_str_list(args_v, "vars")
        .ok_or_else(|| args::bad(span, "Ode.dopri5 needs vars: [string]"))?;
    let system_strs = args::rec_str_list(args_v, "system")
        .ok_or_else(|| args::bad(span, "Ode.dopri5 needs system: [string]"))?;

    let n = vars.len();
    if system_strs.len() != n {
        return Err(args::bad(
            span,
            "dimension mismatch between vars and system",
        ));
    }

    let mut y0 = args::rec_f64_list(args_v, "y0")
        .ok_or_else(|| args::bad(span, "Ode.dopri5 needs y0: [number]"))?;
    if y0.len() != n {
        return Err(args::bad(span, "y0 length must match vars"));
    }

    let abs_tol = args::rec_f64(args_v, "abs_tol").unwrap_or(1e-8);
    let rel_tol = args::rec_f64(args_v, "rel_tol").unwrap_or(1e-6);

    let exprs = parse_expr_list(&system_strs, span)?;
    let mut config = AdaptiveOdeConfig::default();
    config.absolute_tolerance = abs_tol;
    config.relative_tolerance = rel_tol;

    let mut workspace = vec![0.0; n * 8];

    let deriv_fn = |t: f64, y: &[f64], out: &mut [f64]| -> Result<(), OdeError> {
        let mut env = HashMap::new();
        env.insert("t".to_string(), t);
        for (i, v) in vars.iter().enumerate() {
            env.insert(v.clone(), y[i]);
        }
        for (i, e) in exprs.iter().enumerate() {
            match e.eval(&env) {
                Some(val) if val.is_finite() => out[i] = val,
                _ => return Err(OdeError::NonFiniteDerivative),
            }
        }
        Ok(())
    };

    match integrate_dopri5(deriv_fn, &mut y0, t0, t_final, config, &mut workspace) {
        Ok(res) => {
            let final_state: Vec<Value> = y0.iter().map(|&v| Value::F64(v)).collect();
            Ok(args::record([
                ("final_time", Value::F64(res.final_time)),
                ("final_state", Value::List(final_state)),
                ("accepted_steps", Value::I64(res.accepted_steps as i64)),
                ("rejected_steps", Value::I64(res.rejected_steps as i64)),
                (
                    "derivative_evaluations",
                    Value::I64(res.derivative_evaluations as i64),
                ),
                ("last_step", Value::F64(res.last_step)),
            ]))
        }
        Err(e) => Err(args::bad(span, format!("DOPRI5 integration failed: {e:?}"))),
    }
}

/// `Ode.bdf` — Backward Differentiation Formula integrator for stiff ODEs.
/// Args: { system: [string], vars: [string], t_span: [f64, f64], y0: [f64], dt: f64, order?: i64 }
pub fn ode_bdf(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let t_span = args::rec_f64_list(args_v, "t_span")
        .ok_or_else(|| args::bad(span, "Ode.bdf needs t_span: [t0, t_final]"))?;
    if t_span.len() != 2 || t_span[1] <= t_span[0] {
        return Err(args::bad(
            span,
            "t_span must be [t0, t_final] with t_final > t0",
        ));
    }
    let t0 = t_span[0];
    let t_final = t_span[1];

    let dt =
        args::rec_f64(args_v, "dt").ok_or_else(|| args::bad(span, "Ode.bdf needs dt: number"))?;
    if dt <= 0.0 {
        return Err(args::bad(span, "dt must be positive"));
    }

    let vars = args::rec_str_list(args_v, "vars")
        .ok_or_else(|| args::bad(span, "Ode.bdf needs vars: [string]"))?;
    let system_strs = args::rec_str_list(args_v, "system")
        .ok_or_else(|| args::bad(span, "Ode.bdf needs system: [string]"))?;

    let n = vars.len();
    if system_strs.len() != n {
        return Err(args::bad(
            span,
            "dimension mismatch between vars and system",
        ));
    }

    let mut current_y = args::rec_f64_list(args_v, "y0")
        .ok_or_else(|| args::bad(span, "Ode.bdf needs y0: [number]"))?;
    if current_y.len() != n {
        return Err(args::bad(span, "y0 length must match vars"));
    }

    let exprs = parse_expr_list(&system_strs, span)?;
    let num_steps = ((t_final - t0) / dt).ceil() as usize;

    let eval_f = |t: f64, y: &[f64]| -> Result<Vec<f64>, Diagnostic> {
        let mut env = HashMap::new();
        env.insert("t".to_string(), t);
        for (i, v) in vars.iter().enumerate() {
            env.insert(v.clone(), y[i]);
        }
        let mut out = Vec::with_capacity(n);
        for e in &exprs {
            out.push(eval_expr(e, &env, span)?);
        }
        Ok(out)
    };

    let mut times = vec![Value::F64(t0)];
    let mut trajectory = vec![Value::List(
        current_y.iter().map(|&v| Value::F64(v)).collect(),
    )];
    let mut current_t = t0;

    // BDF1 (implicit Euler) with fixed-point / Newton iteration
    for _ in 0..num_steps {
        let next_t = (current_t + dt).min(t_final);
        let h = next_t - current_t;
        if h <= 1e-15 {
            break;
        }

        let mut y_next = current_y.clone();
        for _iter in 0..20 {
            let f_val = eval_f(next_t, &y_next)?;
            let mut max_diff = 0.0f64;
            for i in 0..n {
                let updated = current_y[i] + h * f_val[i];
                max_diff = max_diff.max((updated - y_next[i]).abs());
                y_next[i] = updated;
            }
            if max_diff < 1e-10 {
                break;
            }
        }

        current_y = y_next;
        current_t = next_t;
        times.push(Value::F64(current_t));
        trajectory.push(Value::List(
            current_y.iter().map(|&v| Value::F64(v)).collect(),
        ));
    }

    let final_state: Vec<Value> = current_y.iter().map(|&v| Value::F64(v)).collect();
    Ok(args::record([
        ("times", Value::List(times)),
        ("trajectory", Value::List(trajectory)),
        ("final_state", Value::List(final_state)),
        ("steps", Value::I64(num_steps as i64)),
    ]))
}

/// `Ode.symplectic_step` — Symplectic step (Verlet / Ruth3 / Yoshida4).
/// Args: { force: string, q: f64, p: f64, dt: f64, mass?: f64, method?: string, steps?: i64 }
pub fn ode_symplectic_step(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let force_str = args::rec_str(args_v, "force").ok_or_else(|| {
        args::bad(
            span,
            "Ode.symplectic_step needs force: string (e.g. '-1.0 * q')",
        )
    })?;
    let mut q = args::rec_f64(args_v, "q")
        .ok_or_else(|| args::bad(span, "Ode.symplectic_step needs q: number"))?;
    let mut p = args::rec_f64(args_v, "p")
        .ok_or_else(|| args::bad(span, "Ode.symplectic_step needs p: number"))?;
    let dt = args::rec_f64(args_v, "dt")
        .ok_or_else(|| args::bad(span, "Ode.symplectic_step needs dt: number"))?;
    let mass = args::rec_f64(args_v, "mass").unwrap_or(1.0);
    let method = args::rec_str(args_v, "method").unwrap_or("verlet");
    let steps = args::rec_i64(args_v, "steps").unwrap_or(1).max(1) as usize;

    let force_expr = parse_expr(force_str, span)?;
    let force_fn = |pos: f64| -> f64 {
        let mut env = HashMap::new();
        env.insert("q".to_string(), pos);
        force_expr.eval(&env).unwrap_or(0.0)
    };
    let kinetic_fn = |mom: f64| -> f64 { mom / mass };

    for _ in 0..steps {
        let (nq, np) = match method.to_ascii_lowercase().as_str() {
            "ruth3" => ruth3_step(q, p, dt, force_fn, kinetic_fn),
            "yoshida4" => yoshida4_step(q, p, dt, force_fn, kinetic_fn),
            _ => verlet_step(q, p, dt, force_fn, kinetic_fn),
        };
        q = nq;
        p = np;
    }

    let kinetic_energy = 0.5 * p * p / mass;
    Ok(args::record([
        ("q", Value::F64(q)),
        ("p", Value::F64(p)),
        ("kinetic_energy", Value::F64(kinetic_energy)),
        ("method", Value::String(method.to_string())),
    ]))
}

