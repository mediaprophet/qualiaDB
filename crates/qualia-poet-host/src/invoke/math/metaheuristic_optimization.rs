//! Global optimization metaheuristics (Simulated Annealing and Artificial Bee Colony) over symbolic objectives.

use super::super::args;
use qualia_specialized_libs::symbolic_algebra::{self as sa, Expr};
use std::collections::HashMap;
use vibe::{Diagnostic, Span, Value};

fn parse_expr(s: &str, span: Span) -> Result<Expr, Diagnostic> {
    sa::parse(s).map_err(|e| args::bad(span, format!("failed to parse expression '{s}': {e}")))
}

fn eval_expr(expr: &Expr, env: &HashMap<String, f64>, span: Span) -> Result<f64, Diagnostic> {
    expr.eval(env).ok_or_else(|| {
        args::bad(
            span,
            "evaluation failed (unbound variable or non-finite result)",
        )
    })
}

// ── 3. Optimization Metaheuristics ───────────────────────────────────────────

/// `Optimization.simulated_annealing` — Continuous bounded Simulated Annealing.
/// Args: { objective: string, vars: [string], bounds: [[f64, f64]], initial?: [f64], max_iter?: i64, temp_initial?: f64, cooling_rate?: f64, seed?: i64 }
pub fn opt_simulated_annealing(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let obj_str = args::rec_str(args_v, "objective").ok_or_else(|| {
        args::bad(
            span,
            "Optimization.simulated_annealing needs objective: string",
        )
    })?;
    let vars = args::rec_str_list(args_v, "vars").ok_or_else(|| {
        args::bad(
            span,
            "Optimization.simulated_annealing needs vars: [string]",
        )
    })?;
    let raw_bounds = args::rec(args_v, "bounds")
        .and_then(args::list)
        .ok_or_else(|| {
            args::bad(
                span,
                "Optimization.simulated_annealing needs bounds: [[min, max]]",
            )
        })?;

    let n = vars.len();
    if raw_bounds.len() != n {
        return Err(args::bad(span, "bounds length must match vars"));
    }

    let mut bounds = Vec::with_capacity(n);
    for b in raw_bounds {
        let pair = args::list(b).ok_or_else(|| args::bad(span, "each bound must be [min, max]"))?;
        if pair.len() != 2 {
            return Err(args::bad(span, "each bound must be [min, max]"));
        }
        let min =
            args::as_f64(&pair[0]).ok_or_else(|| args::bad(span, "bound min must be number"))?;
        let max =
            args::as_f64(&pair[1]).ok_or_else(|| args::bad(span, "bound max must be number"))?;
        bounds.push((min, max));
    }

    let max_iter = args::rec_i64(args_v, "max_iter").unwrap_or(1000).max(1) as usize;
    let mut temp = args::rec_f64(args_v, "temp_initial").unwrap_or(100.0);
    let cooling = args::rec_f64(args_v, "cooling_rate").unwrap_or(0.95);
    let seed = args::rec_i64(args_v, "seed").unwrap_or(42) as u64;

    let expr = parse_expr(obj_str, span)?;
    let eval_obj = |pt: &[f64]| -> Result<f64, Diagnostic> {
        let mut env = HashMap::new();
        for (i, v) in vars.iter().enumerate() {
            env.insert(v.clone(), pt[i]);
        }
        eval_expr(&expr, &env, span)
    };

    let mut rng = qualia_core_db::solvers::optimization::metaheuristics::Rng(seed);

    let mut current = if let Some(init) = args::rec_f64_list(args_v, "initial") {
        if init.len() != n {
            return Err(args::bad(span, "initial state length must match vars"));
        }
        init
    } else {
        bounds
            .iter()
            .map(|(min, max)| min + rng.unit() * (max - min))
            .collect()
    };

    let mut current_e = eval_obj(&current)?;
    let mut best = current.clone();
    let mut best_e = current_e;

    for _ in 0..max_iter {
        // Perturb state
        let mut cand = current.clone();
        for i in 0..n {
            let (min, max) = bounds[i];
            let delta = rng.gaussian() * 0.1 * (max - min);
            cand[i] = (cand[i] + delta).clamp(min, max);
        }

        let cand_e = eval_obj(&cand)?;
        let de = cand_e - current_e;

        if de < 0.0 || (temp > 1e-12 && rng.unit() < (-de / temp).exp()) {
            current = cand;
            current_e = cand_e;
            if current_e < best_e {
                best = current.clone();
                best_e = current_e;
            }
        }
        temp *= cooling;
    }

    let best_sol: Vec<Value> = best.iter().map(|&v| Value::F64(v)).collect();
    Ok(args::record([
        ("best_solution", Value::List(best_sol)),
        ("best_energy", Value::F64(best_e)),
        ("iterations", Value::I64(max_iter as i64)),
    ]))
}

/// `Optimization.artificial_bee_colony` — Continuous Artificial Bee Colony optimizer.
/// Args: { objective: string, vars: [string], bounds: [[f64, f64]], colony_size?: i64, max_cycles?: i64, seed?: i64 }
pub fn opt_artificial_bee_colony(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let obj_str = args::rec_str(args_v, "objective").ok_or_else(|| {
        args::bad(
            span,
            "Optimization.artificial_bee_colony needs objective: string",
        )
    })?;
    let vars = args::rec_str_list(args_v, "vars").ok_or_else(|| {
        args::bad(
            span,
            "Optimization.artificial_bee_colony needs vars: [string]",
        )
    })?;
    let raw_bounds = args::rec(args_v, "bounds")
        .and_then(args::list)
        .ok_or_else(|| {
            args::bad(
                span,
                "Optimization.artificial_bee_colony needs bounds: [[min, max]]",
            )
        })?;

    let n = vars.len();
    if raw_bounds.len() != n {
        return Err(args::bad(span, "bounds length must match vars"));
    }

    let mut bounds = Vec::with_capacity(n);
    for b in raw_bounds {
        let pair = args::list(b).ok_or_else(|| args::bad(span, "each bound must be [min, max]"))?;
        if pair.len() != 2 {
            return Err(args::bad(span, "each bound must be [min, max]"));
        }
        let min =
            args::as_f64(&pair[0]).ok_or_else(|| args::bad(span, "bound min must be number"))?;
        let max =
            args::as_f64(&pair[1]).ok_or_else(|| args::bad(span, "bound max must be number"))?;
        bounds.push((min, max));
    }

    let colony_size = args::rec_i64(args_v, "colony_size").unwrap_or(20).max(4) as usize;
    let food_sources = colony_size / 2;
    let max_cycles = args::rec_i64(args_v, "max_cycles").unwrap_or(50).max(1) as usize;
    let seed = args::rec_i64(args_v, "seed").unwrap_or(42) as u64;

    let expr = parse_expr(obj_str, span)?;
    let eval_obj = |pt: &[f64]| -> Result<f64, Diagnostic> {
        let mut env = HashMap::new();
        for (i, v) in vars.iter().enumerate() {
            env.insert(v.clone(), pt[i]);
        }
        eval_expr(&expr, &env, span)
    };

    let mut rng = qualia_core_db::solvers::optimization::metaheuristics::Rng(seed);
    let mut foods: Vec<Vec<f64>> = (0..food_sources)
        .map(|_| {
            bounds
                .iter()
                .map(|(min, max)| min + rng.unit() * (max - min))
                .collect()
        })
        .collect();

    let mut costs: Vec<f64> = Vec::with_capacity(food_sources);
    for f in &foods {
        costs.push(eval_obj(f)?);
    }

    let mut best_sol = foods[0].clone();
    let mut best_cost = costs[0];
    for (f, &c) in foods.iter().zip(&costs) {
        if c < best_cost {
            best_cost = c;
            best_sol = f.clone();
        }
    }

    for _ in 0..max_cycles {
        // Employed bee phase
        for i in 0..food_sources {
            let mut partner = rng.below(food_sources);
            while partner == i && food_sources > 1 {
                partner = rng.below(food_sources);
            }
            let param = rng.below(n);
            let phi = (rng.unit() - 0.5) * 2.0;

            let mut cand = foods[i].clone();
            cand[param] = (cand[param] + phi * (cand[param] - foods[partner][param]))
                .clamp(bounds[param].0, bounds[param].1);
            let cand_cost = eval_obj(&cand)?;

            if cand_cost < costs[i] {
                foods[i] = cand;
                costs[i] = cand_cost;
                if cand_cost < best_cost {
                    best_cost = cand_cost;
                    best_sol = foods[i].clone();
                }
            }
        }
    }

    let best_val: Vec<Value> = best_sol.iter().map(|&v| Value::F64(v)).collect();
    Ok(args::record([
        ("best_solution", Value::List(best_val)),
        ("best_cost", Value::F64(best_cost)),
        ("cycles", Value::I64(max_cycles as i64)),
    ]))
}

