//! Econometrics (OLS, WLS, IV/2SLS, logistic MLE), financial time series and risk (VaR, CVaR,
//! rolling stats, GBM, bootstrap), and Markov chain invoke seams.

use crate::poet_host::invoke::args;
use vibe::{Diagnostic, Span, Value};

// ── Time series / risk ───────────────────────────────────────────────────────

/// VibeScript seam for `Econ.historical_var` — validates args and wraps `computational_economics::risk::historical_var`.
pub fn econ_historical_var(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let returns = args::rec_f64_list(args, "returns")
        .ok_or_else(|| args::bad(span, "Econ.historical_var needs returns"))?;
    let confidence = args::rec_f64(args, "confidence").unwrap_or(0.95);
    let mut scratch = returns.clone();
    match crate::specialized_libs::computational_economics::risk::historical_var(
        &returns,
        confidence,
        &mut scratch,
    ) {
        Ok(var) => Ok(args::record([("var", Value::F64(var))])),
        Err(e) => Err(args::bad(span, format!("historical_var: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.historical_cvar` — validates args and wraps `computational_economics::risk::historical_cvar`.
pub fn econ_historical_cvar(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let returns = args::rec_f64_list(args, "returns")
        .ok_or_else(|| args::bad(span, "Econ.historical_cvar needs returns"))?;
    let confidence = args::rec_f64(args, "confidence").unwrap_or(0.95);
    let mut scratch = returns.clone();
    match crate::specialized_libs::computational_economics::risk::historical_cvar(
        &returns,
        confidence,
        &mut scratch,
    ) {
        Ok(cvar) => Ok(args::record([("cvar", Value::F64(cvar))])),
        Err(e) => Err(args::bad(span, format!("historical_cvar: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.parametric_var` — validates args and wraps `computational_economics::risk::gaussian_var`.
pub fn econ_parametric_var(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let mean = args::rec_f64(args, "mean")
        .ok_or_else(|| args::bad(span, "Econ.parametric_var needs mean"))?;
    let std_dev = args::rec_f64(args, "std_dev")
        .ok_or_else(|| args::bad(span, "Econ.parametric_var needs std_dev"))?;
    let confidence = args::rec_f64(args, "confidence").unwrap_or(0.95);
    match crate::specialized_libs::computational_economics::risk::gaussian_var(
        mean, std_dev, confidence,
    ) {
        Ok(var) => Ok(args::record([("var", Value::F64(var))])),
        Err(e) => Err(args::bad(span, format!("parametric_var: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.autocorrelation` — validates args and wraps `computational_economics::time_series::autocorrelation`.
pub fn econ_autocorrelation(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let values = args::rec_f64_list(args, "values")
        .ok_or_else(|| args::bad(span, "Econ.autocorrelation needs values"))?;
    let lag = args::rec_u64(args, "lag").unwrap_or(1) as usize;
    match crate::specialized_libs::computational_economics::time_series::autocorrelation(
        &values, lag,
    ) {
        Ok(ac) => Ok(args::record([("autocorrelation", Value::F64(ac))])),
        Err(e) => Err(args::bad(span, format!("autocorrelation: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.cross_correlation` — validates args and wraps `computational_economics::time_series::cross_correlation`.
pub fn econ_cross_correlation(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_f64_list(args, "series_a")
        .ok_or_else(|| args::bad(span, "Econ.cross_correlation needs series_a"))?;
    let b = args::rec_f64_list(args, "series_b")
        .ok_or_else(|| args::bad(span, "Econ.cross_correlation needs series_b"))?;
    let lag = args::rec_i64(args, "lag").unwrap_or(0) as i32;
    match crate::specialized_libs::computational_economics::time_series::cross_correlation(
        &a, &b, lag,
    ) {
        Ok(cc) => Ok(args::record([("cross_correlation", Value::F64(cc))])),
        Err(e) => Err(args::bad(span, format!("cross_correlation: {e:?}"))),
    }
}

// ── Markov chains ────────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.validate_transition_matrix` — validates args and wraps `computational_economics::markov::validate_transition_matrix`.
pub fn econ_validate_transition_matrix(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let p = args::rec_f64_list(args, "matrix")
        .ok_or_else(|| args::bad(span, "Econ.validate_transition_matrix needs matrix"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "Econ.validate_transition_matrix needs n"))?
        as usize;
    match crate::specialized_libs::computational_economics::markov::validate_transition_matrix(
        &p, n,
    ) {
        Ok(()) => Ok(args::record([("valid", Value::Bool(true))])),
        Err(e) => Err(args::bad(
            span,
            format!("validate_transition_matrix: {e:?}"),
        )),
    }
}

/// VibeScript seam for `Econ.transition_probability` — validates args and wraps `computational_economics::markov::transition_probability`.
pub fn econ_transition_probability(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let p = args::rec_f64_list(args, "matrix")
        .ok_or_else(|| args::bad(span, "Econ.transition_probability needs matrix"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "Econ.transition_probability needs n"))?
        as usize;
    let from = args::rec_u64(args, "from")
        .ok_or_else(|| args::bad(span, "Econ.transition_probability needs from"))?
        as usize;
    let to = args::rec_u64(args, "to")
        .ok_or_else(|| args::bad(span, "Econ.transition_probability needs to"))?
        as usize;
    match crate::specialized_libs::computational_economics::markov::transition_probability(
        &p, n, from, to,
    ) {
        Ok(prob) => Ok(args::record([("probability", Value::F64(prob))])),
        Err(e) => Err(args::bad(span, format!("transition_probability: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.expected_holding_time` — validates args and wraps `computational_economics::markov::expected_holding_time`.
pub fn econ_expected_holding_time(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let p = args::rec_f64_list(args, "matrix")
        .ok_or_else(|| args::bad(span, "Econ.expected_holding_time needs matrix"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "Econ.expected_holding_time needs n"))? as usize;
    let state = args::rec_u64(args, "state")
        .ok_or_else(|| args::bad(span, "Econ.expected_holding_time needs state"))?
        as usize;
    match crate::specialized_libs::computational_economics::markov::expected_holding_time(
        &p, n, state,
    ) {
        Ok(t) => Ok(args::record([("holding_time", Value::F64(t))])),
        Err(e) => Err(args::bad(span, format!("expected_holding_time: {e:?}"))),
    }
}

// ── Econometrics ─────────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.ols` — validates args and wraps `computational_economics::econometrics::ols_into`.
pub fn econ_ols(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64_list(args, "x").ok_or_else(|| args::bad(span, "Econ.ols needs x"))?;
    let y = args::rec_f64_list(args, "y").ok_or_else(|| args::bad(span, "Econ.ols needs y"))?;
    let n_obs = args::rec_u64(args, "n_obs")
        .ok_or_else(|| args::bad(span, "Econ.ols needs n_obs"))? as usize;
    let n_reg = args::rec_u64(args, "n_reg").unwrap_or(1) as usize;
    let mut beta = vec![0.0; n_reg];
    let mut residuals = vec![0.0; n_obs];
    match crate::specialized_libs::computational_economics::econometrics::ols_into(
        &x,
        &y,
        n_obs,
        n_reg,
        &mut beta,
        &mut residuals,
    ) {
        Ok(r_squared) => Ok(args::record([
            (
                "beta",
                Value::List(beta.into_iter().map(Value::F64).collect()),
            ),
            (
                "residuals",
                Value::List(residuals.into_iter().map(Value::F64).collect()),
            ),
            ("r_squared", Value::F64(r_squared)),
        ])),
        Err(e) => Err(args::bad(span, format!("ols: {e:?}"))),
    }
}

// ── Time series: returns, wealth, drawdown, rolling stats, simulations ────────

/// VibeScript seam for `Econ.simple_returns` — validates args and wraps `computational_economics::time_series::simple_returns_into`.
pub fn econ_simple_returns(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let prices = args::rec_f64_list(args, "prices")
        .ok_or_else(|| args::bad(span, "Econ.simple_returns needs prices"))?;
    let mut out = vec![0.0; prices.len().saturating_sub(1)];
    match crate::specialized_libs::computational_economics::time_series::simple_returns_into(
        &prices, &mut out,
    ) {
        Ok(n) => Ok(args::record([
            (
                "returns",
                Value::List(out[..n].iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("count", Value::U64(n as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("simple_returns: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.log_returns` — validates args and wraps `computational_economics::time_series::log_returns_into`.
pub fn econ_log_returns(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let prices = args::rec_f64_list(args, "prices")
        .ok_or_else(|| args::bad(span, "Econ.log_returns needs prices"))?;
    let mut out = vec![0.0; prices.len().saturating_sub(1)];
    match crate::specialized_libs::computational_economics::time_series::log_returns_into(
        &prices, &mut out,
    ) {
        Ok(n) => Ok(args::record([
            (
                "returns",
                Value::List(out[..n].iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("count", Value::U64(n as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("log_returns: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.cumulative_wealth` — validates args and wraps `computational_economics::time_series::cumulative_wealth_into`.
pub fn econ_cumulative_wealth(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let returns = args::rec_f64_list(args, "returns")
        .ok_or_else(|| args::bad(span, "Econ.cumulative_wealth needs returns"))?;
    let mut out = vec![0.0; returns.len()];
    match crate::specialized_libs::computational_economics::time_series::cumulative_wealth_into(
        &returns, &mut out,
    ) {
        Ok(n) => Ok(args::record([
            (
                "wealth",
                Value::List(out[..n].iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("count", Value::U64(n as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("cumulative_wealth: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.drawdown` — validates args and wraps `computational_economics::time_series::drawdown_into`.
pub fn econ_drawdown(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let wealth = args::rec_f64_list(args, "wealth")
        .ok_or_else(|| args::bad(span, "Econ.drawdown needs wealth"))?;
    let mut out = vec![0.0; wealth.len()];
    match crate::specialized_libs::computational_economics::time_series::drawdown_into(
        &wealth, &mut out,
    ) {
        Ok(n) => Ok(args::record([
            (
                "drawdown",
                Value::List(out[..n].iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("count", Value::U64(n as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("drawdown: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.rolling_mean` — validates args and wraps `computational_economics::time_series::rolling_mean_into`.
pub fn econ_rolling_mean(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let values = args::rec_f64_list(args, "values")
        .ok_or_else(|| args::bad(span, "Econ.rolling_mean needs values"))?;
    let window = args::rec_u64(args, "window")
        .ok_or_else(|| args::bad(span, "Econ.rolling_mean needs window"))?
        as usize;
    let mut out = vec![0.0; values.len()];
    match crate::specialized_libs::computational_economics::time_series::rolling_mean_into(
        &values, window, &mut out,
    ) {
        Ok(n) => Ok(args::record([
            (
                "rolling_mean",
                Value::List(out[..n].iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("count", Value::U64(n as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("rolling_mean: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.rolling_variance` — validates args and wraps `computational_economics::time_series::rolling_variance_into`.
pub fn econ_rolling_variance(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let values = args::rec_f64_list(args, "values")
        .ok_or_else(|| args::bad(span, "Econ.rolling_variance needs values"))?;
    let window = args::rec_u64(args, "window")
        .ok_or_else(|| args::bad(span, "Econ.rolling_variance needs window"))?
        as usize;
    let mut out = vec![0.0; values.len()];
    match crate::specialized_libs::computational_economics::time_series::rolling_variance_into(
        &values, window, &mut out,
    ) {
        Ok(n) => Ok(args::record([
            (
                "rolling_variance",
                Value::List(out[..n].iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("count", Value::U64(n as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("rolling_variance: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.gbm_simulate` — validates args and wraps `computational_economics::time_series::gbm_simulate_into`.
pub fn econ_gbm_simulate(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let s0 =
        args::rec_f64(args, "s0").ok_or_else(|| args::bad(span, "Econ.gbm_simulate needs s0"))?;
    let mu =
        args::rec_f64(args, "mu").ok_or_else(|| args::bad(span, "Econ.gbm_simulate needs mu"))?;
    let sigma = args::rec_f64(args, "sigma")
        .ok_or_else(|| args::bad(span, "Econ.gbm_simulate needs sigma"))?;
    let dt =
        args::rec_f64(args, "dt").ok_or_else(|| args::bad(span, "Econ.gbm_simulate needs dt"))?;
    let n_steps = args::rec_u64(args, "n_steps")
        .ok_or_else(|| args::bad(span, "Econ.gbm_simulate needs n_steps"))?
        as usize;
    let seed = args::rec_u64(args, "seed").unwrap_or(42);
    let mut out = vec![0.0; n_steps];
    match crate::specialized_libs::computational_economics::time_series::gbm_simulate_into(
        s0, mu, sigma, dt, n_steps, seed, &mut out,
    ) {
        Ok(n) => Ok(args::record([(
            "path",
            Value::List(out[..n].iter().map(|v| Value::F64(*v)).collect()),
        )])),
        Err(e) => Err(args::bad(span, format!("gbm_simulate: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.stress_scenario` — validates args and wraps `computational_economics::time_series::apply_stress_scenario_into`.
pub fn econ_stress_scenario(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let returns = args::rec_f64_list(args, "returns")
        .ok_or_else(|| args::bad(span, "Econ.stress_scenario needs returns"))?;
    let shock = args::rec_f64(args, "shock")
        .ok_or_else(|| args::bad(span, "Econ.stress_scenario needs shock"))?;
    let mut out = vec![0.0; returns.len()];
    match crate::specialized_libs::computational_economics::time_series::apply_stress_scenario_into(
        &returns, shock, 0, &mut out,
    ) {
        Ok(n) => Ok(args::record([
            (
                "stressed_returns",
                Value::List(out[..n].iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("count", Value::U64(n as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("stress_scenario: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.block_bootstrap` — validates args and wraps `computational_economics::time_series::block_bootstrap_mean_into`.
pub fn econ_block_bootstrap(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let returns = args::rec_f64_list(args, "returns")
        .ok_or_else(|| args::bad(span, "Econ.block_bootstrap needs returns"))?;
    let block_size = args::rec_u64(args, "block_size")
        .ok_or_else(|| args::bad(span, "Econ.block_bootstrap needs block_size"))?
        as usize;
    let n_resamples = args::rec_u64(args, "n_resamples")
        .ok_or_else(|| args::bad(span, "Econ.block_bootstrap needs n_resamples"))?
        as usize;
    let seed = args::rec_u64(args, "seed").unwrap_or(42);
    let mut out = vec![0.0; n_resamples];
    match crate::specialized_libs::computational_economics::time_series::block_bootstrap_mean_into(
        &returns,
        block_size,
        n_resamples,
        seed,
        &mut out,
    ) {
        Ok(n) => Ok(args::record([(
            "bootstrap_means",
            Value::List(out[..n].iter().map(|v| Value::F64(*v)).collect()),
        )])),
        Err(e) => Err(args::bad(span, format!("block_bootstrap: {e:?}"))),
    }
}

// ── Markov: stationary distribution, simulate, first passage ──────────────────

/// VibeScript seam for `Econ.stationary_distribution` — validates args and wraps `computational_economics::markov::stationary_distribution_into`.
pub fn econ_stationary_distribution(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let p = args::rec_f64_list(args, "matrix")
        .ok_or_else(|| args::bad(span, "Econ.stationary_distribution needs matrix"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "Econ.stationary_distribution needs n"))?
        as usize;
    let max_iter = args::rec_u64(args, "max_iter").unwrap_or(1000) as u32;
    let tolerance = args::rec_f64(args, "tolerance").unwrap_or(1e-9);
    let mut out = vec![0.0; n];
    match crate::specialized_libs::computational_economics::markov::stationary_distribution_into(
        &p, n, max_iter, tolerance, &mut out,
    ) {
        Ok(_) => Ok(args::record([(
            "distribution",
            Value::List(out.iter().map(|v| Value::F64(*v)).collect()),
        )])),
        Err(e) => Err(args::bad(span, format!("stationary_distribution: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.simulate_chain` — validates args and wraps `computational_economics::markov::simulate_chain_into`.
pub fn econ_simulate_chain(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let p = args::rec_f64_list(args, "matrix")
        .ok_or_else(|| args::bad(span, "Econ.simulate_chain needs matrix"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "Econ.simulate_chain needs n"))? as usize;
    let start = args::rec_u64(args, "start")
        .ok_or_else(|| args::bad(span, "Econ.simulate_chain needs start"))?
        as usize;
    let n_steps = args::rec_u64(args, "n_steps")
        .ok_or_else(|| args::bad(span, "Econ.simulate_chain needs n_steps"))?
        as usize;
    let seed = args::rec_u64(args, "seed").unwrap_or(42);
    let mut out = vec![0usize; n_steps + 1];
    match crate::specialized_libs::computational_economics::markov::simulate_chain_into(
        &p, n, start, n_steps, seed, &mut out,
    ) {
        Ok(n_out) => Ok(args::record([(
            "path",
            Value::List(out[..n_out].iter().map(|v| Value::U64(*v as u64)).collect()),
        )])),
        Err(e) => Err(args::bad(span, format!("simulate_chain: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.mean_first_passage` — validates args and wraps `computational_economics::markov::mean_first_passage_time_into`.
pub fn econ_mean_first_passage(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let p = args::rec_f64_list(args, "matrix")
        .ok_or_else(|| args::bad(span, "Econ.mean_first_passage needs matrix"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "Econ.mean_first_passage needs n"))? as usize;
    let target = args::rec_u64(args, "target")
        .ok_or_else(|| args::bad(span, "Econ.mean_first_passage needs target"))?
        as usize;
    let max_iter = args::rec_u64(args, "max_iter").unwrap_or(1000) as u32;
    let tolerance = args::rec_f64(args, "tolerance").unwrap_or(1e-9);
    let mut out = vec![0.0; n];
    match crate::specialized_libs::computational_economics::markov::mean_first_passage_time_into(
        &p, n, target, max_iter, tolerance, &mut out,
    ) {
        Ok(_) => Ok(args::record([(
            "first_passage_times",
            Value::List(out.iter().map(|v| Value::F64(*v)).collect()),
        )])),
        Err(e) => Err(args::bad(span, format!("mean_first_passage: {e:?}"))),
    }
}

// ── Econometrics: WLS, IV/2SLS, logistic MLE ──────────────────────────────────

/// VibeScript seam for `Econ.wls` — validates args and wraps `computational_economics::econometrics::wls_into`.
pub fn econ_wls(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64_list(args, "x").ok_or_else(|| args::bad(span, "Econ.wls needs x"))?;
    let y = args::rec_f64_list(args, "y").ok_or_else(|| args::bad(span, "Econ.wls needs y"))?;
    let weights = args::rec_f64_list(args, "weights")
        .ok_or_else(|| args::bad(span, "Econ.wls needs weights"))?;
    let n_obs = args::rec_u64(args, "n_obs")
        .ok_or_else(|| args::bad(span, "Econ.wls needs n_obs"))? as usize;
    let n_reg = args::rec_u64(args, "n_reg").unwrap_or(1) as usize;
    let mut beta = vec![0.0; n_reg];
    let mut residuals = vec![0.0; n_obs];
    match crate::specialized_libs::computational_economics::econometrics::wls_into(
        &x,
        &y,
        &weights,
        n_obs,
        n_reg,
        &mut beta,
        &mut residuals,
    ) {
        Ok(r2) => Ok(args::record([
            (
                "beta",
                Value::List(beta.iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("r_squared", Value::F64(r2)),
        ])),
        Err(e) => Err(args::bad(span, format!("wls: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.iv_2sls` — validates args and wraps `computational_economics::econometrics::iv_2sls_into`.
pub fn econ_iv_2sls(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64_list(args, "x_endogenous")
        .ok_or_else(|| args::bad(span, "Econ.iv_2sls needs x_endogenous"))?;
    let z = args::rec_f64_list(args, "z_instruments")
        .ok_or_else(|| args::bad(span, "Econ.iv_2sls needs z_instruments"))?;
    let y = args::rec_f64_list(args, "y").ok_or_else(|| args::bad(span, "Econ.iv_2sls needs y"))?;
    let n_obs = args::rec_u64(args, "n_obs")
        .ok_or_else(|| args::bad(span, "Econ.iv_2sls needs n_obs"))? as usize;
    let n_reg = args::rec_u64(args, "n_reg").unwrap_or(1) as usize;
    let n_instr = args::rec_u64(args, "n_instr").unwrap_or(n_reg as u64) as usize;
    let mut beta = vec![0.0; n_reg];
    match crate::specialized_libs::computational_economics::econometrics::iv_2sls_into(
        &x, &z, &y, n_obs, n_reg, n_instr, &mut beta,
    ) {
        Ok(r2) => Ok(args::record([
            (
                "beta",
                Value::List(beta.iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("r_squared", Value::F64(r2)),
        ])),
        Err(e) => Err(args::bad(span, format!("iv_2sls: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.logistic_mle` — validates args and wraps `computational_economics::econometrics::logistic_mle_into`.
pub fn econ_logistic_mle(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64_list(args, "x")
        .ok_or_else(|| args::bad(span, "Econ.logistic_mle needs x"))?;
    let y = args::rec_f64_list(args, "y")
        .ok_or_else(|| args::bad(span, "Econ.logistic_mle needs y"))?;
    let n_obs = args::rec_u64(args, "n_obs")
        .ok_or_else(|| args::bad(span, "Econ.logistic_mle needs n_obs"))? as usize;
    let n_reg = args::rec_u64(args, "n_reg").unwrap_or(1) as usize;
    let max_iter = args::rec_u64(args, "max_iter").unwrap_or(100) as u32;
    let tolerance = args::rec_f64(args, "tolerance").unwrap_or(1e-6);
    let mut beta = vec![0.0; n_reg];
    match crate::specialized_libs::computational_economics::econometrics::logistic_mle_into(
        &x, &y, n_obs, n_reg, max_iter, tolerance, &mut beta,
    ) {
        Ok(_) => Ok(args::record([(
            "beta",
            Value::List(beta.iter().map(|v| Value::F64(*v)).collect()),
        )])),
        Err(e) => Err(args::bad(span, format!("logistic_mle: {e:?}"))),
    }
}

