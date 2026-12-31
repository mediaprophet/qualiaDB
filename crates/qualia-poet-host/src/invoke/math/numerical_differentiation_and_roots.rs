//! Adaptive Simpson quadrature, central-difference numerical differentiation, Jacobian/Hessian, and Newton-Raphson root finding.

use qualia_core_db::solvers::calculus::quadrature::adaptive_simpson;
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

// ── 2. Quadrature & Differential Operators ────────────────────────────────────

/// `Calculus.adaptive_simpson` — Adaptive Simpson quadrature.
/// Args: { expr: string, var?: string, a: f64, b: f64, tolerance?: f64, max_evaluations?: i64 }
pub fn calc_adaptive_simpson(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr_str = args::rec_str(args_v, "expr")
        .ok_or_else(|| args::bad(span, "Calculus.adaptive_simpson needs expr: string"))?;
    let var_name = args::rec_str(args_v, "var").unwrap_or("x");
    let a = args::rec_f64(args_v, "a")
        .ok_or_else(|| args::bad(span, "Calculus.adaptive_simpson needs a: number"))?;
    let b = args::rec_f64(args_v, "b")
        .ok_or_else(|| args::bad(span, "Calculus.adaptive_simpson needs b: number"))?;
    let tol = args::rec_f64(args_v, "tolerance").unwrap_or(1e-8);
    let max_evals = args::rec_i64(args_v, "max_evaluations").unwrap_or(10_000) as u32;

    let expr = parse_expr(expr_str, span)?;
    let f = |x: f64| -> f64 {
        let mut env = HashMap::new();
        env.insert(var_name.to_string(), x);
        expr.eval(&env).unwrap_or(f64::NAN)
    };

    match adaptive_simpson(f, a, b, tol, max_evals) {
        Ok(res) => Ok(args::record([
            ("value", Value::F64(res.value)),
            ("absolute_error", Value::F64(res.absolute_error)),
            ("evaluations", Value::I64(res.evaluations as i64)),
            ("intervals", Value::I64(res.intervals as i64)),
        ])),
        Err(e) => Err(args::bad(span, format!("quadrature failed: {e:?}"))),
    }
}

/// `Calculus.adaptive_derivative` — Central difference adaptive derivative.
/// Args: { expr: string, var?: string, x: f64 }
pub fn calc_adaptive_derivative(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr_str = args::rec_str(args_v, "expr")
        .ok_or_else(|| args::bad(span, "Calculus.adaptive_derivative needs expr: string"))?;
    let var_name = args::rec_str(args_v, "var").unwrap_or("x");
    let x = args::rec_f64(args_v, "x")
        .ok_or_else(|| args::bad(span, "Calculus.adaptive_derivative needs x: number"))?;

    let expr = parse_expr(expr_str, span)?;
    let f = |val: f64| -> f64 {
        let mut env = HashMap::new();
        env.insert(var_name.to_string(), val);
        expr.eval(&env).unwrap_or(f64::NAN)
    };

    match qualia_core_db::solvers::calculus::differential::adaptive_central_difference(f, x) {
        Ok(est) => Ok(args::record([
            ("value", Value::F64(est.value)),
            ("absolute_error", Value::F64(est.absolute_error)),
            ("step", Value::F64(est.step)),
        ])),
        Err(e) => Err(args::bad(span, format!("differentiation failed: {e:?}"))),
    }
}

/// `Calculus.numerical_jacobian` — Numerical Jacobian matrix of a vector function.
/// Args: { exprs: [string], vars: [string], point: [f64], step?: f64 }
pub fn calc_numerical_jacobian(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr_strs = args::rec_str_list(args_v, "exprs")
        .ok_or_else(|| args::bad(span, "Calculus.numerical_jacobian needs exprs: [string]"))?;
    let vars = args::rec_str_list(args_v, "vars")
        .ok_or_else(|| args::bad(span, "Calculus.numerical_jacobian needs vars: [string]"))?;
    let point = args::rec_f64_list(args_v, "point")
        .ok_or_else(|| args::bad(span, "Calculus.numerical_jacobian needs point: [number]"))?;
    let h = args::rec_f64(args_v, "step").unwrap_or(1e-6);

    let n_vars = vars.len();
    let n_exprs = expr_strs.len();
    if point.len() != n_vars {
        return Err(args::bad(span, "point dimension must match vars"));
    }

    let parsed_exprs = parse_expr_list(&expr_strs, span)?;
    let mut jacobian_rows = Vec::with_capacity(n_exprs);

    for e in &parsed_exprs {
        let mut row = Vec::with_capacity(n_vars);
        for (j, _) in vars.iter().enumerate() {
            let mut pt_plus = point.clone();
            let mut pt_minus = point.clone();
            pt_plus[j] += h;
            pt_minus[j] -= h;

            let mut env_plus = HashMap::new();
            let mut env_minus = HashMap::new();
            for (k, v) in vars.iter().enumerate() {
                env_plus.insert(v.clone(), pt_plus[k]);
                env_minus.insert(v.clone(), pt_minus[k]);
            }

            let f_plus = eval_expr(e, &env_plus, span)?;
            let f_minus = eval_expr(e, &env_minus, span)?;
            let df = (f_plus - f_minus) / (2.0 * h);
            row.push(Value::F64(df));
        }
        jacobian_rows.push(Value::List(row));
    }

    Ok(args::record([
        ("jacobian", Value::List(jacobian_rows)),
        ("rows", Value::I64(n_exprs as i64)),
        ("cols", Value::I64(n_vars as i64)),
    ]))
}

/// `Calculus.numerical_hessian` — Numerical Hessian matrix of a scalar function.
/// Args: { expr: string, vars: [string], point: [f64], step?: f64 }
pub fn calc_numerical_hessian(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr_str = args::rec_str(args_v, "expr")
        .ok_or_else(|| args::bad(span, "Calculus.numerical_hessian needs expr: string"))?;
    let vars = args::rec_str_list(args_v, "vars")
        .ok_or_else(|| args::bad(span, "Calculus.numerical_hessian needs vars: [string]"))?;
    let point = args::rec_f64_list(args_v, "point")
        .ok_or_else(|| args::bad(span, "Calculus.numerical_hessian needs point: [number]"))?;
    let h = args::rec_f64(args_v, "step").unwrap_or(1e-4);

    let n = vars.len();
    if point.len() != n {
        return Err(args::bad(span, "point dimension must match vars"));
    }

    let expr = parse_expr(expr_str, span)?;
    let eval_at = |pt: &[f64]| -> Result<f64, Diagnostic> {
        let mut env = HashMap::new();
        for (i, v) in vars.iter().enumerate() {
            env.insert(v.clone(), pt[i]);
        }
        eval_expr(&expr, &env, span)
    };

    let f0 = eval_at(&point)?;
    let mut hessian_rows = Vec::with_capacity(n);

    for i in 0..n {
        let mut row = Vec::with_capacity(n);
        for j in 0..n {
            let h_ij = if i == j {
                let mut pt_plus = point.clone();
                let mut pt_minus = point.clone();
                pt_plus[i] += h;
                pt_minus[i] -= h;
                let fp = eval_at(&pt_plus)?;
                let fm = eval_at(&pt_minus)?;
                (fp - 2.0 * f0 + fm) / (h * h)
            } else {
                let mut p_pp = point.clone();
                let mut p_pm = point.clone();
                let mut p_mp = point.clone();
                let mut p_mm = point.clone();
                p_pp[i] += h;
                p_pp[j] += h;
                p_pm[i] += h;
                p_pm[j] -= h;
                p_mp[i] -= h;
                p_mp[j] += h;
                p_mm[i] -= h;
                p_mm[j] -= h;
                (eval_at(&p_pp)? - eval_at(&p_pm)? - eval_at(&p_mp)? + eval_at(&p_mm)?)
                    / (4.0 * h * h)
            };
            row.push(Value::F64(h_ij));
        }
        hessian_rows.push(Value::List(row));
    }

    Ok(args::record([
        ("hessian", Value::List(hessian_rows)),
        ("dim", Value::I64(n as i64)),
    ]))
}

/// `Calculus.newton_solve` — Multidimensional Newton-Raphson nonlinear equation root finder.
/// Args: { exprs: [string], vars: [string], guess: [f64], max_iter?: i64, tolerance?: f64 }
pub fn calc_newton_solve(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr_strs = args::rec_str_list(args_v, "exprs")
        .ok_or_else(|| args::bad(span, "Calculus.newton_solve needs exprs: [string]"))?;
    let vars = args::rec_str_list(args_v, "vars")
        .ok_or_else(|| args::bad(span, "Calculus.newton_solve needs vars: [string]"))?;
    let guess = args::rec_f64_list(args_v, "guess")
        .ok_or_else(|| args::bad(span, "Calculus.newton_solve needs guess: [number]"))?;
    let max_iter = args::rec_i64(args_v, "max_iter").unwrap_or(50).max(1) as usize;
    let tol = args::rec_f64(args_v, "tolerance").unwrap_or(1e-8);

    let n = vars.len();
    if expr_strs.len() != n || guess.len() != n {
        return Err(args::bad(
            span,
            "dimension mismatch: exprs, vars, guess must have equal length",
        ));
    }

    let parsed_exprs = parse_expr_list(&expr_strs, span)?;
    let mut x = guess;
    let h = 1e-6;
    let mut converged = false;
    let mut last_norm = 0.0;
    let mut iters_taken = 0;

    for iter in 0..max_iter {
        iters_taken = iter + 1;
        // Evaluate F(x)
        let mut fx = vec![0.0; n];
        let mut env = HashMap::new();
        for (i, v) in vars.iter().enumerate() {
            env.insert(v.clone(), x[i]);
        }
        for (i, e) in parsed_exprs.iter().enumerate() {
            fx[i] = eval_expr(e, &env, span)?;
        }

        last_norm = fx.iter().map(|&v| v * v).sum::<f64>().sqrt();
        if last_norm < tol {
            converged = true;
            break;
        }

        // Numerical Jacobian J(x)
        let mut j_mat = vec![0.0; n * n];
        for col in 0..n {
            let mut pt_plus = x.clone();
            pt_plus[col] += h;
            let mut env_plus = HashMap::new();
            for (i, v) in vars.iter().enumerate() {
                env_plus.insert(v.clone(), pt_plus[i]);
            }
            for row in 0..n {
                let f_plus = eval_expr(&parsed_exprs[row], &env_plus, span)?;
                j_mat[row * n + col] = (f_plus - fx[row]) / h;
            }
        }

        // Solve J * delta = fx (using Gaussian elimination for n x n)
        if let Some(delta) = solve_linear_system(&j_mat, &fx, n) {
            for i in 0..n {
                x[i] -= delta[i];
            }
        } else {
            return Err(args::bad(
                span,
                "singular Jacobian encountered during Newton step",
            ));
        }
    }

    let sol: Vec<Value> = x.iter().map(|&v| Value::F64(v)).collect();
    Ok(args::record([
        ("solution", Value::List(sol)),
        ("iterations", Value::I64(iters_taken as i64)),
        ("residual_norm", Value::F64(last_norm)),
        ("converged", Value::Bool(converged)),
    ]))
}

fn solve_linear_system(a: &[f64], b: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut aug = vec![0.0; n * (n + 1)];
    for i in 0..n {
        for j in 0..n {
            aug[i * (n + 1) + j] = a[i * n + j];
        }
        aug[i * (n + 1) + n] = b[i];
    }

    for i in 0..n {
        let mut max_row = i;
        for k in (i + 1)..n {
            if aug[k * (n + 1) + i].abs() > aug[max_row * (n + 1) + i].abs() {
                max_row = k;
            }
        }
        for j in 0..=(n) {
            let tmp = aug[i * (n + 1) + j];
            aug[i * (n + 1) + j] = aug[max_row * (n + 1) + j];
            aug[max_row * (n + 1) + j] = tmp;
        }

        let pivot = aug[i * (n + 1) + i];
        if pivot.abs() < 1e-14 {
            return None;
        }

        for k in (i + 1)..n {
            let factor = aug[k * (n + 1) + i] / pivot;
            for j in i..=(n) {
                aug[k * (n + 1) + j] -= factor * aug[i * (n + 1) + j];
            }
        }
    }

    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut sum = aug[i * (n + 1) + n];
        for j in (i + 1)..n {
            sum -= aug[i * (n + 1) + j] * x[j];
        }
        x[i] = sum / aug[i * (n + 1) + i];
    }
    Some(x)
}

