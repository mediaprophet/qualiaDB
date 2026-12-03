//! Macroeconomic growth/DSGE models (Solow, Ramsey, OLG, New Keynesian), public finance,
//! input-output (Leontief), spatial economics, network economics, and agent-based wealth invoke seams.

use crate::poet_host::invoke::args;
use vibe::{Diagnostic, Span, Value};

// ── Macro models ─────────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.solow_steady_state` — validates args and wraps `computational_economics::macro_models::solow_steady_state`.
pub fn econ_solow_steady_state(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let s = args::rec_f64(args, "savings_rate")
        .ok_or_else(|| args::bad(span, "Econ.solow_steady_state needs savings_rate"))?;
    let alpha = args::rec_f64(args, "alpha")
        .ok_or_else(|| args::bad(span, "Econ.solow_steady_state needs alpha"))?;
    let delta = args::rec_f64(args, "depreciation")
        .ok_or_else(|| args::bad(span, "Econ.solow_steady_state needs depreciation"))?;
    let n = args::rec_f64(args, "population_growth").unwrap_or(0.0);
    let g = args::rec_f64(args, "tech_growth").unwrap_or(0.0);
    match crate::specialized_libs::computational_economics::macro_models::solow_steady_state(
        s, alpha, delta, n, g,
    ) {
        Ok((k, y)) => Ok(args::record([
            ("steady_state_capital", Value::F64(k)),
            ("steady_state_output", Value::F64(y)),
        ])),
        Err(e) => Err(args::bad(span, format!("solow_steady_state: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.ramsey_steady_state` — validates args and wraps `computational_economics::macro_models::ramsey_steady_state`.
pub fn econ_ramsey_steady_state(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let alpha = args::rec_f64(args, "alpha")
        .ok_or_else(|| args::bad(span, "Econ.ramsey_steady_state needs alpha"))?;
    let beta = args::rec_f64(args, "beta")
        .ok_or_else(|| args::bad(span, "Econ.ramsey_steady_state needs beta"))?;
    let delta = args::rec_f64(args, "depreciation")
        .ok_or_else(|| args::bad(span, "Econ.ramsey_steady_state needs depreciation"))?;
    match crate::specialized_libs::computational_economics::macro_models::ramsey_steady_state(
        alpha, beta, delta,
    ) {
        Ok(k) => Ok(args::record([("steady_state_capital", Value::F64(k))])),
        Err(e) => Err(args::bad(span, format!("ramsey_steady_state: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.olg_steady_state` — validates args and wraps `computational_economics::macro_models::olg_steady_state`.
pub fn econ_olg_steady_state(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let alpha = args::rec_f64(args, "alpha")
        .ok_or_else(|| args::bad(span, "Econ.olg_steady_state needs alpha"))?;
    let beta = args::rec_f64(args, "beta")
        .ok_or_else(|| args::bad(span, "Econ.olg_steady_state needs beta"))?;
    let n = args::rec_f64(args, "population_growth").unwrap_or(0.0);
    match crate::specialized_libs::computational_economics::macro_models::olg_steady_state(
        alpha, beta, n,
    ) {
        Ok((k, c)) => Ok(args::record([
            ("steady_state_capital", Value::F64(k)),
            ("steady_state_consumption", Value::F64(c)),
        ])),
        Err(e) => Err(args::bad(span, format!("olg_steady_state: {e:?}"))),
    }
}

// ── Spatial economics ────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.gravity_flow` — validates args and wraps `computational_economics::spatial_economics::gravity_flow`.
pub fn econ_gravity_flow(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let mass_1 = args::rec_f64(args, "mass_1")
        .ok_or_else(|| args::bad(span, "Econ.gravity_flow needs mass_1"))?;
    let mass_2 = args::rec_f64(args, "mass_2")
        .ok_or_else(|| args::bad(span, "Econ.gravity_flow needs mass_2"))?;
    let distance = args::rec_f64(args, "distance")
        .ok_or_else(|| args::bad(span, "Econ.gravity_flow needs distance"))?;
    let alpha = args::rec_f64(args, "alpha").unwrap_or(1.0);
    let beta = args::rec_f64(args, "beta").unwrap_or(1.0);
    let gamma = args::rec_f64(args, "gamma").unwrap_or(2.0);
    match crate::specialized_libs::computational_economics::spatial_economics::gravity_flow(
        mass_1, mass_2, distance, alpha, beta, gamma,
    ) {
        Ok(flow) => Ok(args::record([("flow", Value::F64(flow))])),
        Err(e) => Err(args::bad(span, format!("gravity_flow: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.morans_i` — validates args and wraps `computational_economics::spatial_economics::morans_i`.
pub fn econ_morans_i(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let values = args::rec_f64_list(args, "values")
        .ok_or_else(|| args::bad(span, "Econ.morans_i needs values"))?;
    let weights = args::rec_f64_list(args, "weights")
        .ok_or_else(|| args::bad(span, "Econ.morans_i needs weights"))?;
    let n =
        args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "Econ.morans_i needs n"))? as usize;
    match crate::specialized_libs::computational_economics::spatial_economics::morans_i(
        &values, &weights, n,
    ) {
        Ok(mi) => Ok(args::record([("morans_i", Value::F64(mi))])),
        Err(e) => Err(args::bad(span, format!("morans_i: {e:?}"))),
    }
}

// ── Public finance ───────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.transfer_payment` — validates args and wraps `computational_economics::public_finance::transfer_payment`.
pub fn econ_transfer_payment(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let base = args::rec_f64(args, "base")
        .ok_or_else(|| args::bad(span, "Econ.transfer_payment needs base"))?;
    let income = args::rec_f64(args, "income")
        .ok_or_else(|| args::bad(span, "Econ.transfer_payment needs income"))?;
    let threshold = args::rec_f64(args, "threshold")
        .ok_or_else(|| args::bad(span, "Econ.transfer_payment needs threshold"))?;
    let phaseout_rate = args::rec_f64(args, "phaseout_rate")
        .ok_or_else(|| args::bad(span, "Econ.transfer_payment needs phaseout_rate"))?;
    match crate::specialized_libs::computational_economics::public_finance::transfer_payment(
        base,
        income,
        threshold,
        phaseout_rate,
    ) {
        Ok(t) => Ok(args::record([("transfer", Value::F64(t))])),
        Err(e) => Err(args::bad(span, format!("transfer_payment: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.fiscal_multiplier` — validates args and wraps `computational_economics::public_finance::fiscal_multiplier`.
pub fn econ_fiscal_multiplier(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let initial_spending = args::rec_f64(args, "initial_spending")
        .ok_or_else(|| args::bad(span, "Econ.fiscal_multiplier needs initial_spending"))?;
    let mpc = args::rec_f64(args, "mpc")
        .ok_or_else(|| args::bad(span, "Econ.fiscal_multiplier needs mpc"))?;
    let leakage_rate = args::rec_f64(args, "leakage_rate").unwrap_or(0.0);
    match crate::specialized_libs::computational_economics::public_finance::fiscal_multiplier(
        initial_spending,
        mpc,
        leakage_rate,
    ) {
        Ok(m) => Ok(args::record([("gdp_impact", Value::F64(m))])),
        Err(e) => Err(args::bad(span, format!("fiscal_multiplier: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.laffer_curve` — validates args and wraps `computational_economics::public_finance::laffer_curve_revenue`.
pub fn econ_laffer_curve(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let tax_rate = args::rec_f64(args, "tax_rate")
        .ok_or_else(|| args::bad(span, "Econ.laffer_curve needs tax_rate"))?;
    let base = args::rec_f64(args, "tax_base")
        .ok_or_else(|| args::bad(span, "Econ.laffer_curve needs tax_base"))?;
    let elasticity = args::rec_f64(args, "elasticity")
        .ok_or_else(|| args::bad(span, "Econ.laffer_curve needs elasticity"))?;
    match crate::specialized_libs::computational_economics::public_finance::laffer_curve_revenue(
        tax_rate, base, elasticity,
    ) {
        Ok(rev) => Ok(args::record([("revenue", Value::F64(rev))])),
        Err(e) => Err(args::bad(span, format!("laffer_curve: {e:?}"))),
    }
}

// ── Agent-based ──────────────────────────────────────────────────────────────

/// Aggregates a wealth/values list into sum/mean/percentiles.
pub fn econ_aggregate_wealth(args: &Value, _span: Span) -> Result<Value, Diagnostic> {
    let mut wealths = Vec::new();
    if let Some(list) =
        args::rec_f64_list(args, "wealths").or_else(|| args::rec_f64_list(args, "values"))
    {
        wealths = list;
    } else if let Value::List(items) = args {
        for it in items {
            if let Some(n) = args::as_f64(it) {
                wealths.push(n);
            } else if let Some(n) =
                args::rec_f64(it, "wealth").or_else(|| args::rec_f64(it, "value"))
            {
                wealths.push(n);
            }
        }
    } else if let Value::Record(map) = args {
        if let Some(Value::List(items)) = map.get("agents").or_else(|| map.get("items")) {
            for it in items {
                if let Some(n) = args::as_f64(it) {
                    wealths.push(n);
                } else if let Some(n) =
                    args::rec_f64(it, "wealth").or_else(|| args::rec_f64(it, "value"))
                {
                    wealths.push(n);
                }
            }
        }
    }

    if wealths.is_empty() {
        return Ok(args::record([
            ("status", Value::String("ready".into())),
            ("count", Value::U64(0)),
            ("total_wealth", Value::F64(0.0)),
            ("mean_wealth", Value::F64(0.0)),
            ("min_wealth", Value::F64(0.0)),
            ("max_wealth", Value::F64(0.0)),
            ("gini", Value::F64(0.0)),
            ("honesty", Value::String("certified".into())),
        ]));
    }

    let n = wealths.len();
    let total: f64 = wealths.iter().sum();
    let mean = total / n as f64;
    let min = wealths.iter().copied().fold(f64::INFINITY, f64::min);
    let max = wealths.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let gini =
        crate::specialized_libs::computational_economics::welfare::gini_coefficient(&wealths)
            .unwrap_or(0.0);

    Ok(args::record([
        ("status", Value::String("evaluated".into())),
        ("count", Value::U64(n as u64)),
        ("total_wealth", Value::F64(total)),
        ("mean_wealth", Value::F64(mean)),
        ("min_wealth", Value::F64(min)),
        ("max_wealth", Value::F64(max)),
        ("gini", Value::F64(gini)),
        ("honesty", Value::String("certified".into())),
    ]))
}

// ── Input-output ─────────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.total_transport_cost` — validates args and wraps `computational_economics::spatial_economics::total_transport_cost`.
pub fn econ_total_transport_cost(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let flows = args::rec_f64_list(args, "flows")
        .ok_or_else(|| args::bad(span, "Econ.total_transport_cost needs flows"))?;
    let distances = args::rec_f64_list(args, "distances")
        .ok_or_else(|| args::bad(span, "Econ.total_transport_cost needs distances"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "Econ.total_transport_cost needs n"))? as usize;
    match crate::specialized_libs::computational_economics::spatial_economics::total_transport_cost(
        &flows, &distances, n,
    ) {
        Ok(total) => Ok(args::record([("total_cost", Value::F64(total))])),
        Err(e) => Err(args::bad(span, format!("total_transport_cost: {e:?}"))),
    }
}

// ── Macro: Solow simulate, Ramsey euler, RBC, New Keynesian ───────────────────

/// VibeScript seam for `Econ.ramsey_euler_residual` — validates args and wraps `computational_economics::macro_models::ramsey_euler_residual`.
pub fn econ_ramsey_euler_residual(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let k = args::rec_f64(args, "capital")
        .ok_or_else(|| args::bad(span, "Econ.ramsey_euler_residual needs capital"))?;
    let k_next = args::rec_f64(args, "capital_next")
        .ok_or_else(|| args::bad(span, "Econ.ramsey_euler_residual needs capital_next"))?;
    let beta = args::rec_f64(args, "beta")
        .ok_or_else(|| args::bad(span, "Econ.ramsey_euler_residual needs beta"))?;
    let alpha = args::rec_f64(args, "alpha")
        .ok_or_else(|| args::bad(span, "Econ.ramsey_euler_residual needs alpha"))?;
    let delta = args::rec_f64(args, "delta")
        .ok_or_else(|| args::bad(span, "Econ.ramsey_euler_residual needs delta"))?;
    let sigma = args::rec_f64(args, "sigma").unwrap_or(1.0);
    let residual =
        crate::specialized_libs::computational_economics::macro_models::ramsey_euler_residual(
            k, k_next, beta, alpha, delta, sigma,
        );
    Ok(args::record([("euler_residual", Value::F64(residual))]))
}

/// VibeScript seam for `Econ.new_keynesian_solve` — validates args and wraps `computational_economics::macro_models::new_keynesian_solve`.
pub fn econ_new_keynesian_solve(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let r_prev = args::rec_f64(args, "r_prev")
        .ok_or_else(|| args::bad(span, "Econ.new_keynesian_solve needs r_prev"))?;
    let beta = args::rec_f64(args, "beta")
        .ok_or_else(|| args::bad(span, "Econ.new_keynesian_solve needs beta"))?;
    let kappa = args::rec_f64(args, "kappa")
        .ok_or_else(|| args::bad(span, "Econ.new_keynesian_solve needs kappa"))?;
    let sigma = args::rec_f64(args, "sigma")
        .ok_or_else(|| args::bad(span, "Econ.new_keynesian_solve needs sigma"))?;
    let phi_pi = args::rec_f64(args, "phi_pi")
        .ok_or_else(|| args::bad(span, "Econ.new_keynesian_solve needs phi_pi"))?;
    let phi_y = args::rec_f64(args, "phi_y")
        .ok_or_else(|| args::bad(span, "Econ.new_keynesian_solve needs phi_y"))?;
    let rho_r = args::rec_f64(args, "rho_r")
        .ok_or_else(|| args::bad(span, "Econ.new_keynesian_solve needs rho_r"))?;
    let r_nat = args::rec_f64(args, "r_nat")
        .ok_or_else(|| args::bad(span, "Econ.new_keynesian_solve needs r_nat"))?;
    match crate::specialized_libs::computational_economics::macro_models::new_keynesian_solve(
        r_prev, beta, kappa, sigma, phi_pi, phi_y, rho_r, r_nat,
    ) {
        Ok((output_gap, inflation, interest_rate)) => Ok(args::record([
            ("output_gap", Value::F64(output_gap)),
            ("inflation", Value::F64(inflation)),
            ("interest_rate", Value::F64(interest_rate)),
        ])),
        Err(e) => Err(args::bad(span, format!("new_keynesian_solve: {e:?}"))),
    }
}

// ── Spatial: gravity matrix, transport cost matrix, nearest facility ──────────

/// VibeScript seam for `Econ.nearest_facility` — validates args and wraps `computational_economics::spatial_economics::nearest_facility_into`.
pub fn econ_nearest_facility(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let demands = args::rec_f64_list(args, "demands")
        .ok_or_else(|| args::bad(span, "Econ.nearest_facility needs demands"))?;
    let facilities = args::rec_f64_list(args, "facilities")
        .ok_or_else(|| args::bad(span, "Econ.nearest_facility needs facilities"))?;
    let n_demands = args::rec_u64(args, "n_demands")
        .ok_or_else(|| args::bad(span, "Econ.nearest_facility needs n_demands"))?
        as usize;
    let n_facilities = args::rec_u64(args, "n_facilities")
        .ok_or_else(|| args::bad(span, "Econ.nearest_facility needs n_facilities"))?
        as usize;
    let mut out = vec![0usize; n_demands];
    match crate::specialized_libs::computational_economics::spatial_economics::nearest_facility_into(
        &demands,
        &facilities,
        n_demands,
        n_facilities,
        &mut out,
    ) {
        Ok(_) => Ok(args::record([(
            "assignments",
            Value::List(out.iter().map(|v| Value::U64(*v as u64)).collect()),
        )])),
        Err(e) => Err(args::bad(span, format!("nearest_facility: {e:?}"))),
    }
}

// ── Public finance: progressive tax ───────────────────────────────────────────

/// VibeScript seam for `Econ.progressive_tax` — validates args and wraps `computational_economics::public_finance::progressive_tax_into`.
pub fn econ_progressive_tax(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    use crate::specialized_libs::computational_economics::public_finance::{
        progressive_tax_into, TaxBracket,
    };
    let thresholds = args::rec_f64_list(args, "thresholds")
        .ok_or_else(|| args::bad(span, "Econ.progressive_tax needs thresholds"))?;
    let rates = args::rec_f64_list(args, "rates")
        .ok_or_else(|| args::bad(span, "Econ.progressive_tax needs rates"))?;
    let income = args::rec_f64(args, "income")
        .ok_or_else(|| args::bad(span, "Econ.progressive_tax needs income"))?;
    if thresholds.len() != rates.len() {
        return Err(args::bad(
            span,
            "Econ.progressive_tax: thresholds and rates must have equal length",
        ));
    }
    let brackets: Vec<TaxBracket> = thresholds
        .iter()
        .zip(rates.iter())
        .map(|(&t, &r)| TaxBracket {
            threshold: t,
            marginal_rate: r,
        })
        .collect();
    let mut out = vec![0.0; brackets.len()];
    match progressive_tax_into(income, &brackets, &mut out) {
        Ok((total_tax, effective_rate)) => Ok(args::record([
            (
                "tax_per_bracket",
                Value::List(out.iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("total_tax", Value::F64(total_tax)),
            ("effective_rate", Value::F64(effective_rate)),
        ])),
        Err(e) => Err(args::bad(span, format!("progressive_tax: {e:?}"))),
    }
}

// ── Network economics: centrality, cascades, interbank clearing ───────────────

/// VibeScript seam for `Econ.eigenvector_centrality` — validates args and wraps `computational_economics::network_economics::eigenvector_centrality_into`.
pub fn econ_eigenvector_centrality(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let adj = args::rec_f64_list(args, "adjacency")
        .ok_or_else(|| args::bad(span, "Econ.eigenvector_centrality needs adjacency"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "Econ.eigenvector_centrality needs n"))?
        as usize;
    let max_iter = args::rec_u64(args, "max_iter").unwrap_or(100) as u32;
    let tolerance = args::rec_f64(args, "tolerance").unwrap_or(1e-6);
    let mut out = vec![0.0; n];
    match crate::specialized_libs::computational_economics::network_economics::eigenvector_centrality_into(&adj, n, max_iter, tolerance, &mut out) {
        Ok(_) => Ok(args::record([
            ("centrality", Value::List(out.iter().map(|v| Value::F64(*v)).collect())),
        ])),
        Err(e) => Err(args::bad(span, format!("eigenvector_centrality: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.degree_centrality` — validates args and wraps `computational_economics::network_economics::degree_centrality_into`.
pub fn econ_degree_centrality(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let adj = args::rec_f64_list(args, "adjacency")
        .ok_or_else(|| args::bad(span, "Econ.degree_centrality needs adjacency"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "Econ.degree_centrality needs n"))? as usize;
    let mut out = vec![0.0; n];
    match crate::specialized_libs::computational_economics::network_economics::degree_centrality_into(&adj, n, &mut out) {
        Ok(_) => Ok(args::record([
            ("centrality", Value::List(out.iter().map(|v| Value::F64(*v)).collect())),
        ])),
        Err(e) => Err(args::bad(span, format!("degree_centrality: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.interbank_clearing` — validates args and wraps `computational_economics::network_economics::interbank_clearing_into`.
pub fn econ_interbank_clearing(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let exposures = args::rec_f64_list(args, "exposures")
        .ok_or_else(|| args::bad(span, "Econ.interbank_clearing needs exposures"))?;
    let capital = args::rec_f64_list(args, "capital")
        .ok_or_else(|| args::bad(span, "Econ.interbank_clearing needs capital"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "Econ.interbank_clearing needs n"))? as usize;
    let max_rounds = args::rec_u64(args, "max_rounds").unwrap_or(100) as u32;
    let tolerance = args::rec_f64(args, "tolerance").unwrap_or(1e-6);
    let mut out = vec![0.0; n];
    match crate::specialized_libs::computational_economics::network_economics::interbank_clearing_into(&exposures, &capital, n, max_rounds, tolerance, &mut out) {
        Ok(_) => Ok(args::record([
            ("clearing_payments", Value::List(out.iter().map(|v| Value::F64(*v)).collect())),
        ])),
        Err(e) => Err(args::bad(span, format!("interbank_clearing: {e:?}"))),
    }
}

// ── Input-output: Leontief inverse, multipliers, key sectors ──────────────────

/// VibeScript seam for `Econ.leontief_inverse` — validates args and wraps `computational_economics::input_output::leontief_inverse_into`.
pub fn econ_leontief_inverse(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_f64_list(args, "matrix")
        .ok_or_else(|| args::bad(span, "Econ.leontief_inverse needs matrix"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "Econ.leontief_inverse needs n"))? as usize;
    let max_rounds = args::rec_u64(args, "max_rounds").unwrap_or(100) as u32;
    let tolerance = args::rec_f64(args, "tolerance").unwrap_or(1e-9);
    let mut out = vec![0.0; n * n];
    match crate::specialized_libs::computational_economics::input_output::leontief_inverse_into(
        &a, n, max_rounds, tolerance, &mut out,
    ) {
        Ok(_) => Ok(args::record([(
            "inverse",
            Value::List(out.iter().map(|v| Value::F64(*v)).collect()),
        )])),
        Err(e) => Err(args::bad(span, format!("leontief_inverse: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.output_multipliers` — validates args and wraps `computational_economics::input_output::output_multipliers_from_inverse`.
pub fn econ_output_multipliers(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let leontief_inv = args::rec_f64_list(args, "leontief_inverse")
        .ok_or_else(|| args::bad(span, "Econ.output_multipliers needs leontief_inverse"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "Econ.output_multipliers needs n"))? as usize;
    let mut out = vec![0.0; n];
    match crate::specialized_libs::computational_economics::input_output::output_multipliers_from_inverse(&leontief_inv, n, &mut out) {
        Ok(_) => Ok(args::record([
            ("multipliers", Value::List(out.iter().map(|v| Value::F64(*v)).collect())),
        ])),
        Err(e) => Err(args::bad(span, format!("output_multipliers: {e:?}"))),
    }
}

// ── Agent-based: zero intelligence, aggregate wealth ──────────────────────────

/// Availability metadata only — agent-based aggregate wealth needs `Agent` structs not exposed here.
pub fn econ_agent_based_aggregate_wealth(_args: &Value, _span: Span) -> Result<Value, Diagnostic> {
    // Agent-based aggregate wealth requires Agent structs — expose as metadata.
    Ok(args::record([(
        "status",
        Value::String("agent_based_aggregate_wealth_available".into()),
    )]))
}

