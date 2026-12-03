//! Asset pricing (CAPM, CCAPM, DDM, Lucas), derivatives (Black-Scholes, binomial, parity),
//! portfolio analysis, yield curves, and paper trading invoke seams.

use crate::poet_host::invoke::args;
use vibe::{Diagnostic, Span, Value};

// ── Asset pricing ────────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.capm_expected_return` — validates args and wraps `computational_economics::asset_pricing::capm_expected_return`.
pub fn econ_capm_expected_return(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let rf = args::rec_f64(args, "rf")
        .ok_or_else(|| args::bad(span, "Econ.capm_expected_return needs rf"))?;
    let beta = args::rec_f64(args, "beta")
        .ok_or_else(|| args::bad(span, "Econ.capm_expected_return needs beta"))?;
    let market_premium = args::rec_f64(args, "market_premium")
        .ok_or_else(|| args::bad(span, "Econ.capm_expected_return needs market_premium"))?;
    match crate::specialized_libs::computational_economics::asset_pricing::capm_expected_return(
        rf,
        beta,
        market_premium,
    ) {
        Ok(expected) => Ok(args::record([("expected_return", Value::F64(expected))])),
        Err(e) => Err(args::bad(span, format!("capm_expected_return: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.capm_beta` — validates args and wraps `computational_economics::asset_pricing::capm_beta`.
pub fn econ_capm_beta(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let asset_returns = args::rec_f64_list(args, "asset_returns")
        .ok_or_else(|| args::bad(span, "Econ.capm_beta needs asset_returns"))?;
    let market_returns = args::rec_f64_list(args, "market_returns")
        .ok_or_else(|| args::bad(span, "Econ.capm_beta needs market_returns"))?;
    match crate::specialized_libs::computational_economics::asset_pricing::capm_beta(
        &asset_returns,
        &market_returns,
    ) {
        Ok(beta) => Ok(args::record([("beta", Value::F64(beta))])),
        Err(e) => Err(args::bad(span, format!("capm_beta: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.gordon_growth` — validates args and wraps `computational_economics::asset_pricing::gordon_growth_price`.
pub fn econ_gordon_growth(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let d1 = args::rec_f64(args, "next_dividend")
        .ok_or_else(|| args::bad(span, "Econ.gordon_growth needs next_dividend"))?;
    let r = args::rec_f64(args, "required_return")
        .ok_or_else(|| args::bad(span, "Econ.gordon_growth needs required_return"))?;
    let g = args::rec_f64(args, "growth_rate")
        .ok_or_else(|| args::bad(span, "Econ.gordon_growth needs growth_rate"))?;
    match crate::specialized_libs::computational_economics::asset_pricing::gordon_growth_price(
        d1, r, g,
    ) {
        Ok(price) => Ok(args::record([("price", Value::F64(price))])),
        Err(e) => Err(args::bad(span, format!("gordon_growth: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.multi_period_ddm` — validates args and wraps `computational_economics::asset_pricing::multi_period_ddm`.
pub fn econ_multi_period_ddm(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let dividends = args::rec_f64_list(args, "dividends")
        .ok_or_else(|| args::bad(span, "Econ.multi_period_ddm needs dividends"))?;
    let r = args::rec_f64(args, "discount_rate")
        .ok_or_else(|| args::bad(span, "Econ.multi_period_ddm needs discount_rate"))?;
    let g = args::rec_f64(args, "terminal_growth")
        .ok_or_else(|| args::bad(span, "Econ.multi_period_ddm needs terminal_growth"))?;
    match crate::specialized_libs::computational_economics::asset_pricing::multi_period_ddm(
        &dividends, r, g,
    ) {
        Ok(price) => Ok(args::record([("price", Value::F64(price))])),
        Err(e) => Err(args::bad(span, format!("multi_period_ddm: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.ccapm_equity_premium` — validates args and wraps `computational_economics::asset_pricing::ccapm_equity_premium`.
pub fn econ_ccapm_equity_premium(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let gamma = args::rec_f64(args, "gamma")
        .ok_or_else(|| args::bad(span, "Econ.ccapm_equity_premium needs gamma"))?;
    let sigma_c = args::rec_f64(args, "consumption_growth_std").ok_or_else(|| {
        args::bad(
            span,
            "Econ.ccapm_equity_premium needs consumption_growth_std",
        )
    })?;
    let sigma_m = args::rec_f64(args, "market_return_std")
        .ok_or_else(|| args::bad(span, "Econ.ccapm_equity_premium needs market_return_std"))?;
    match crate::specialized_libs::computational_economics::asset_pricing::ccapm_equity_premium(
        gamma, sigma_c, sigma_m,
    ) {
        Ok(premium) => Ok(args::record([("equity_premium", Value::F64(premium))])),
        Err(e) => Err(args::bad(span, format!("ccapm_equity_premium: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.ccapm_sdf` — validates args and wraps `computational_economics::asset_pricing::ccapm_stochastic_discount_factor`.
pub fn econ_ccapm_sdf(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let cg = args::rec_f64(args, "consumption_growth")
        .ok_or_else(|| args::bad(span, "Econ.ccapm_sdf needs consumption_growth"))?;
    let gamma = args::rec_f64(args, "gamma")
        .ok_or_else(|| args::bad(span, "Econ.ccapm_sdf needs gamma"))?;
    let beta =
        args::rec_f64(args, "beta").ok_or_else(|| args::bad(span, "Econ.ccapm_sdf needs beta"))?;
    match crate::specialized_libs::computational_economics::asset_pricing::ccapm_stochastic_discount_factor(cg, gamma, beta) {
        Ok(m) => Ok(args::record([("sdf", Value::F64(m))])),
        Err(e) => Err(args::bad(span, format!("ccapm_sdf: {e:?}"))),
    }
}

// ── Derivatives ──────────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.black_scholes` — validates args and wraps `computational_economics::derivatives::black_scholes_price_and_greeks`.
pub fn econ_black_scholes(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    use crate::specialized_libs::computational_economics::derivatives::{
        black_scholes_price_and_greeks, OptionKind,
    };
    let s = args::rec_f64(args, "spot")
        .ok_or_else(|| args::bad(span, "Econ.black_scholes needs spot"))?;
    let k = args::rec_f64(args, "strike")
        .ok_or_else(|| args::bad(span, "Econ.black_scholes needs strike"))?;
    let t = args::rec_f64(args, "time_to_expiry")
        .ok_or_else(|| args::bad(span, "Econ.black_scholes needs time_to_expiry"))?;
    let r = args::rec_f64(args, "risk_free_rate")
        .ok_or_else(|| args::bad(span, "Econ.black_scholes needs risk_free_rate"))?;
    let q = args::rec_f64(args, "dividend_yield").unwrap_or(0.0);
    let sigma = args::rec_f64(args, "volatility")
        .ok_or_else(|| args::bad(span, "Econ.black_scholes needs volatility"))?;
    let is_call = args::rec_bool(args, "is_call").unwrap_or(true);
    let kind = if is_call {
        OptionKind::Call
    } else {
        OptionKind::Put
    };
    match black_scholes_price_and_greeks(kind, s, k, r, q, sigma, t) {
        Ok(result) => Ok(args::record([
            ("price", Value::F64(result.price)),
            ("delta", Value::F64(result.delta)),
            ("gamma", Value::F64(result.gamma)),
            ("theta", Value::F64(result.theta)),
            ("vega", Value::F64(result.vega)),
            ("rho", Value::F64(result.rho)),
        ])),
        Err(e) => Err(args::bad(span, format!("black_scholes: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.put_call_parity` — validates args and wraps `computational_economics::derivatives::put_call_parity`.
pub fn econ_put_call_parity(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    use crate::specialized_libs::computational_economics::derivatives::put_call_parity;
    let call_price = args::rec_f64(args, "call_price")
        .ok_or_else(|| args::bad(span, "Econ.put_call_parity needs call_price"))?;
    let put_price = args::rec_f64(args, "put_price").unwrap_or(0.0);
    let s = args::rec_f64(args, "spot")
        .ok_or_else(|| args::bad(span, "Econ.put_call_parity needs spot"))?;
    let k = args::rec_f64(args, "strike")
        .ok_or_else(|| args::bad(span, "Econ.put_call_parity needs strike"))?;
    let t = args::rec_f64(args, "time_to_expiry")
        .ok_or_else(|| args::bad(span, "Econ.put_call_parity needs time_to_expiry"))?;
    let r = args::rec_f64(args, "risk_free_rate")
        .ok_or_else(|| args::bad(span, "Econ.put_call_parity needs risk_free_rate"))?;
    let q = args::rec_f64(args, "dividend_yield").unwrap_or(0.0);
    match put_call_parity(call_price, put_price, s, k, r, q, t) {
        Ok(parity_error) => Ok(args::record([("parity_error", Value::F64(parity_error))])),
        Err(e) => Err(args::bad(span, format!("put_call_parity: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.binomial_option` — validates args and wraps `computational_economics::derivatives::binomial_option_price`.
pub fn econ_binomial_option(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    use crate::specialized_libs::computational_economics::derivatives::{
        binomial_option_price, OptionKind, OptionStyle,
    };
    let s = args::rec_f64(args, "spot")
        .ok_or_else(|| args::bad(span, "Econ.binomial_option needs spot"))?;
    let k = args::rec_f64(args, "strike")
        .ok_or_else(|| args::bad(span, "Econ.binomial_option needs strike"))?;
    let t = args::rec_f64(args, "time_to_expiry")
        .ok_or_else(|| args::bad(span, "Econ.binomial_option needs time_to_expiry"))?;
    let r = args::rec_f64(args, "risk_free_rate")
        .ok_or_else(|| args::bad(span, "Econ.binomial_option needs risk_free_rate"))?;
    let q = args::rec_f64(args, "dividend_yield").unwrap_or(0.0);
    let sigma = args::rec_f64(args, "volatility")
        .ok_or_else(|| args::bad(span, "Econ.binomial_option needs volatility"))?;
    let steps = args::rec_u64(args, "steps").unwrap_or(100) as usize;
    let is_call = args::rec_bool(args, "is_call").unwrap_or(true);
    let kind = if is_call {
        OptionKind::Call
    } else {
        OptionKind::Put
    };
    match binomial_option_price(kind, OptionStyle::European, s, k, r, q, sigma, t, steps) {
        Ok(price) => Ok(args::record([("price", Value::F64(price))])),
        Err(e) => Err(args::bad(span, format!("binomial_option: {e:?}"))),
    }
}

// ── Portfolio ────────────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.mean_return` — validates args and wraps `computational_economics::portfolio::mean_return`.
pub fn econ_mean_return(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let returns = args::rec_f64_list(args, "returns")
        .ok_or_else(|| args::bad(span, "Econ.mean_return needs returns"))?;
    match crate::specialized_libs::computational_economics::portfolio::mean_return(&returns) {
        Ok(m) => Ok(args::record([("mean_return", Value::F64(m))])),
        Err(e) => Err(args::bad(span, format!("mean_return: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.sample_variance` — validates args and wraps `computational_economics::portfolio::sample_variance`.
pub fn econ_sample_variance(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let returns = args::rec_f64_list(args, "returns")
        .ok_or_else(|| args::bad(span, "Econ.sample_variance needs returns"))?;
    match crate::specialized_libs::computational_economics::portfolio::sample_variance(&returns) {
        Ok(v) => Ok(args::record([("variance", Value::F64(v))])),
        Err(e) => Err(args::bad(span, format!("sample_variance: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.portfolio_max_drawdown` — validates args and wraps `computational_economics::portfolio::max_drawdown`.
pub fn econ_portfolio_max_drawdown(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let returns = args::rec_f64_list(args, "returns")
        .ok_or_else(|| args::bad(span, "Econ.portfolio_max_drawdown needs returns"))?;
    match crate::specialized_libs::computational_economics::portfolio::max_drawdown(&returns) {
        Ok(md) => Ok(args::record([("max_drawdown", Value::F64(md))])),
        Err(e) => Err(args::bad(span, format!("portfolio_max_drawdown: {e:?}"))),
    }
}

// ── Yield curve ──────────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.interpolate_zero_rate` — validates args and wraps `computational_economics::yield_curve::interpolate_zero_rate`.
pub fn econ_interpolate_zero_rate(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    use crate::specialized_libs::computational_economics::yield_curve::{
        interpolate_zero_rate, CurvePoint,
    };
    let maturities = args::rec_f64_list(args, "maturities")
        .ok_or_else(|| args::bad(span, "Econ.interpolate_zero_rate needs maturities"))?;
    let rates = args::rec_f64_list(args, "rates")
        .ok_or_else(|| args::bad(span, "Econ.interpolate_zero_rate needs rates"))?;
    let target = args::rec_f64(args, "target_maturity")
        .ok_or_else(|| args::bad(span, "Econ.interpolate_zero_rate needs target_maturity"))?;
    if maturities.len() != rates.len() {
        return Err(args::bad(
            span,
            "Econ.interpolate_zero_rate: maturities and rates must have equal length",
        ));
    }
    let points: Vec<CurvePoint> = maturities
        .iter()
        .zip(rates.iter())
        .map(|(&t, &r)| CurvePoint {
            time_years: t,
            zero_rate: r,
        })
        .collect();
    match interpolate_zero_rate(&points, target) {
        Ok(r) => Ok(args::record([("zero_rate", Value::F64(r))])),
        Err(e) => Err(args::bad(span, format!("interpolate_zero_rate: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.discount_factor` — validates args and wraps `computational_economics::yield_curve::discount_factor_from_curve`.
pub fn econ_discount_factor(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    use crate::specialized_libs::computational_economics::yield_curve::{
        discount_factor_from_curve, CurvePoint,
    };
    let maturities = args::rec_f64_list(args, "maturities")
        .ok_or_else(|| args::bad(span, "Econ.discount_factor needs maturities"))?;
    let rates = args::rec_f64_list(args, "rates")
        .ok_or_else(|| args::bad(span, "Econ.discount_factor needs rates"))?;
    let target = args::rec_f64(args, "target_maturity")
        .ok_or_else(|| args::bad(span, "Econ.discount_factor needs target_maturity"))?;
    let compounding = args::rec_u64(args, "compounding_per_year").unwrap_or(1) as u32;
    if maturities.len() != rates.len() {
        return Err(args::bad(
            span,
            "Econ.discount_factor: maturities and rates must have equal length",
        ));
    }
    let points: Vec<CurvePoint> = maturities
        .iter()
        .zip(rates.iter())
        .map(|(&t, &r)| CurvePoint {
            time_years: t,
            zero_rate: r,
        })
        .collect();
    match discount_factor_from_curve(&points, target, compounding) {
        Ok(df) => Ok(args::record([("discount_factor", Value::F64(df))])),
        Err(e) => Err(args::bad(span, format!("discount_factor: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.forward_rate` — validates args and wraps `computational_economics::yield_curve::annualized_forward_rate`.
pub fn econ_forward_rate(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    use crate::specialized_libs::computational_economics::yield_curve::{
        annualized_forward_rate, CurvePoint,
    };
    let maturities = args::rec_f64_list(args, "maturities")
        .ok_or_else(|| args::bad(span, "Econ.forward_rate needs maturities"))?;
    let rates = args::rec_f64_list(args, "rates")
        .ok_or_else(|| args::bad(span, "Econ.forward_rate needs rates"))?;
    let t1 =
        args::rec_f64(args, "t1").ok_or_else(|| args::bad(span, "Econ.forward_rate needs t1"))?;
    let t2 =
        args::rec_f64(args, "t2").ok_or_else(|| args::bad(span, "Econ.forward_rate needs t2"))?;
    let compounding = args::rec_u64(args, "compounding_per_year").unwrap_or(1) as u32;
    if maturities.len() != rates.len() {
        return Err(args::bad(
            span,
            "Econ.forward_rate: maturities and rates must have equal length",
        ));
    }
    let points: Vec<CurvePoint> = maturities
        .iter()
        .zip(rates.iter())
        .map(|(&t, &r)| CurvePoint {
            time_years: t,
            zero_rate: r,
        })
        .collect();
    match annualized_forward_rate(&points, t1, t2, compounding) {
        Ok(f) => Ok(args::record([("forward_rate", Value::F64(f))])),
        Err(e) => Err(args::bad(span, format!("forward_rate: {e:?}"))),
    }
}

// ── Asset pricing: Lucas pricing ─────────────────────────────────────────────

/// VibeScript seam for `Econ.lucas_asset_price` — validates args and wraps `computational_economics::asset_pricing::lucas_asset_price`.
pub fn econ_lucas_asset_price(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let dividend_paths = args::rec_f64_list(args, "dividend_paths")
        .ok_or_else(|| args::bad(span, "Econ.lucas_asset_price needs dividend_paths"))?;
    let consumption_paths = args::rec_f64_list(args, "consumption_paths")
        .ok_or_else(|| args::bad(span, "Econ.lucas_asset_price needs consumption_paths"))?;
    let n_paths = args::rec_u64(args, "n_paths")
        .ok_or_else(|| args::bad(span, "Econ.lucas_asset_price needs n_paths"))?
        as usize;
    let n_periods = args::rec_u64(args, "n_periods")
        .ok_or_else(|| args::bad(span, "Econ.lucas_asset_price needs n_periods"))?
        as usize;
    let beta = args::rec_f64(args, "beta")
        .ok_or_else(|| args::bad(span, "Econ.lucas_asset_price needs beta"))?;
    let gamma = args::rec_f64(args, "gamma")
        .ok_or_else(|| args::bad(span, "Econ.lucas_asset_price needs gamma"))?;
    match crate::specialized_libs::computational_economics::asset_pricing::lucas_asset_price(
        &dividend_paths,
        &consumption_paths,
        n_paths,
        n_periods,
        beta,
        gamma,
        None,
    ) {
        Ok(price) => Ok(args::record([("price", Value::F64(price))])),
        Err(e) => Err(args::bad(span, format!("lucas_asset_price: {e:?}"))),
    }
}

// ── Portfolio: covariance, variance, risk contributions ───────────────────────

/// VibeScript seam for `Econ.portfolio_returns` — validates args and wraps `computational_economics::portfolio::portfolio_returns_into`.
pub fn econ_portfolio_returns(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let flat_returns = args::rec_f64_list(args, "asset_returns")
        .ok_or_else(|| args::bad(span, "Econ.portfolio_returns needs asset_returns"))?;
    let weights = args::rec_f64_list(args, "weights")
        .ok_or_else(|| args::bad(span, "Econ.portfolio_returns needs weights"))?;
    let n_periods = args::rec_u64(args, "n_periods")
        .ok_or_else(|| args::bad(span, "Econ.portfolio_returns needs n_periods"))?
        as usize;
    let n_assets = args::rec_u64(args, "n_assets")
        .ok_or_else(|| args::bad(span, "Econ.portfolio_returns needs n_assets"))?
        as usize;
    let mut out = vec![0.0; n_periods];
    match crate::specialized_libs::computational_economics::portfolio::portfolio_returns_into(
        &flat_returns,
        n_periods,
        n_assets,
        &weights,
        &mut out,
    ) {
        Ok(n) => Ok(args::record([
            (
                "portfolio_returns",
                Value::List(out[..n].iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("count", Value::U64(n as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("portfolio_returns: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.covariance_matrix` — validates args and wraps `computational_economics::portfolio::covariance_matrix_into`.
pub fn econ_covariance_matrix(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let returns = args::rec_f64_list(args, "returns")
        .ok_or_else(|| args::bad(span, "Econ.covariance_matrix needs returns"))?;
    let n_periods = args::rec_u64(args, "n_periods")
        .ok_or_else(|| args::bad(span, "Econ.covariance_matrix needs n_periods"))?
        as usize;
    let n_assets = args::rec_u64(args, "n_assets")
        .ok_or_else(|| args::bad(span, "Econ.covariance_matrix needs n_assets"))?
        as usize;
    let mut out = vec![0.0; n_assets * n_assets];
    match crate::specialized_libs::computational_economics::portfolio::covariance_matrix_into(
        &returns, n_periods, n_assets, &mut out,
    ) {
        Ok(_) => Ok(args::record([
            (
                "covariance",
                Value::List(out.iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("n_assets", Value::U64(n_assets as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("covariance_matrix: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.portfolio_variance` — validates args and wraps `computational_economics::portfolio::portfolio_variance_from_covariance`.
pub fn econ_portfolio_variance(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let weights = args::rec_f64_list(args, "weights")
        .ok_or_else(|| args::bad(span, "Econ.portfolio_variance needs weights"))?;
    let cov = args::rec_f64_list(args, "covariance")
        .ok_or_else(|| args::bad(span, "Econ.portfolio_variance needs covariance"))?;
    let n_assets = args::rec_u64(args, "n_assets")
        .ok_or_else(|| args::bad(span, "Econ.portfolio_variance needs n_assets"))?
        as usize;
    match crate::specialized_libs::computational_economics::portfolio::portfolio_variance_from_covariance(&weights, &cov, n_assets) {
        Ok(variance) => Ok(args::record([("portfolio_variance", Value::F64(variance))])),
        Err(e) => Err(args::bad(span, format!("portfolio_variance: {e:?}"))),
    }
}

// ── Yield curve: par yield, spot curve ────────────────────────────────────────

/// VibeScript seam for `Econ.par_yield` — validates args and wraps `computational_economics::yield_curve::par_yield_from_zero_curve`.
pub fn econ_par_yield(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    use crate::specialized_libs::computational_economics::yield_curve::{
        par_yield_from_zero_curve, CurvePoint,
    };
    let maturities = args::rec_f64_list(args, "maturities")
        .ok_or_else(|| args::bad(span, "Econ.par_yield needs maturities"))?;
    let rates = args::rec_f64_list(args, "rates")
        .ok_or_else(|| args::bad(span, "Econ.par_yield needs rates"))?;
    let target = args::rec_f64(args, "target_maturity")
        .ok_or_else(|| args::bad(span, "Econ.par_yield needs target_maturity"))?;
    let compounding = args::rec_u64(args, "compounding_per_year").unwrap_or(1) as u32;
    if maturities.len() != rates.len() {
        return Err(args::bad(
            span,
            "Econ.par_yield: maturities and rates must have equal length",
        ));
    }
    let points: Vec<CurvePoint> = maturities
        .iter()
        .zip(rates.iter())
        .map(|(&t, &r)| CurvePoint {
            time_years: t,
            zero_rate: r,
        })
        .collect();
    match par_yield_from_zero_curve(&points, target, compounding) {
        Ok(y) => Ok(args::record([("par_yield", Value::F64(y))])),
        Err(e) => Err(args::bad(span, format!("par_yield: {e:?}"))),
    }
}

// ── Paper trading: aggregate fills ────────────────────────────────────────────

/// Availability metadata only — paper-fill aggregation needs `Fill` structs not exposed here.
pub fn econ_aggregate_paper_fills(_args: &Value, _span: Span) -> Result<Value, Diagnostic> {
    // Paper trading fill aggregation requires Fill structs — expose as metadata.
    Ok(args::record([(
        "status",
        Value::String("paper_trading_aggregate_fills_available".into()),
    )]))
}

