//! Special functions (Airy, Zeta, orthogonal polynomials, Bessel) and polynomial/spline interpolation invoke seams.

use super::super::args;
use qualia_core_db::solvers;
use vibe::{Diagnostic, Span, Value};

// ── Special functions ───────────────────────────────────────────────

/// `SpecialFunctions.airy_ai` — Airy Ai function.
pub fn airy_ai(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "airy_ai needs x"))?;
    Ok(Value::F64(solvers::special_functions::airy::airy_ai(x)))
}

/// `SpecialFunctions.airy_bi` — Airy Bi function.
pub fn airy_bi(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "airy_bi needs x"))?;
    Ok(Value::F64(solvers::special_functions::airy::airy_bi(x)))
}

/// `SpecialFunctions.zeta` — Riemann zeta function ζ(s).
pub fn zeta(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let s = args::rec_f64(args, "s").ok_or_else(|| args::bad(span, "zeta needs s"))?;
    match solvers::special_functions::zeta::zeta(s) {
        Some(z) => Ok(Value::F64(z)),
        None => Ok(Value::Null),
    }
}

/// `SpecialFunctions.legendre` — Legendre polynomial P_n(x).
pub fn legendre(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "legendre needs n"))? as u32;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "legendre needs x"))?;
    Ok(Value::F64(
        solvers::special_functions::orthogonal::legendre(n, x),
    ))
}

/// `SpecialFunctions.chebyshev_t` — Chebyshev polynomial of the first kind T_n(x).
pub fn chebyshev_t(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "chebyshev_t needs n"))? as u32;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "chebyshev_t needs x"))?;
    Ok(Value::F64(
        solvers::special_functions::orthogonal::chebyshev_t(n, x),
    ))
}

/// `SpecialFunctions.chebyshev_u` — Chebyshev polynomial of the second kind U_n(x).
pub fn chebyshev_u(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "chebyshev_u needs n"))? as u32;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "chebyshev_u needs x"))?;
    Ok(Value::F64(
        solvers::special_functions::orthogonal::chebyshev_u(n, x),
    ))
}

/// `SpecialFunctions.hermite` — Hermite polynomial H_n(x).
pub fn hermite(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "hermite needs n"))? as u32;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "hermite needs x"))?;
    Ok(Value::F64(solvers::special_functions::orthogonal::hermite(
        n, x,
    )))
}

/// `SpecialFunctions.laguerre` — Laguerre polynomial L_n(x).
pub fn laguerre(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "laguerre needs n"))? as u32;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "laguerre needs x"))?;
    Ok(Value::F64(
        solvers::special_functions::orthogonal::laguerre(n, x),
    ))
}

/// `SpecialFunctions.bessel_j` — Bessel function of the first kind J_n(x).
pub fn bessel_j(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_i64(args, "n").ok_or_else(|| args::bad(span, "bessel_j needs n"))? as i32;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "bessel_j needs x"))?;
    Ok(Value::F64(solvers::special_functions::bessel::bessel_j(
        n, x,
    )))
}

/// `SpecialFunctions.bessel_i` — Modified Bessel function I_n(x).
pub fn bessel_i(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_i64(args, "n").ok_or_else(|| args::bad(span, "bessel_i needs n"))? as i32;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "bessel_i needs x"))?;
    Ok(Value::F64(solvers::special_functions::bessel::bessel_i(
        n, x,
    )))
}

/// `SpecialFunctions.bessel_y` — Bessel function of the second kind Y_n(x).
pub fn bessel_y(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "bessel_y needs n"))? as u32;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "bessel_y needs x"))?;
    match solvers::special_functions::bessel::bessel_y(n, x) {
        Some(y) => Ok(Value::F64(y)),
        None => Ok(Value::Null),
    }
}

/// `SpecialFunctions.bessel_k` — Modified Bessel function K_n(x).
pub fn bessel_k(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "bessel_k needs n"))? as u32;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "bessel_k needs x"))?;
    match solvers::special_functions::bessel::bessel_k(n, x) {
        Some(k) => Ok(Value::F64(k)),
        None => Ok(Value::Null),
    }
}

// ── Interpolation ───────────────────────────────────────────────────

/// `Interpolation.linear_interp` — linear interpolation at x.
pub fn linear_interp(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let xs =
        args::rec_f64_list(args, "xs").ok_or_else(|| args::bad(span, "linear_interp needs xs"))?;
    let ys =
        args::rec_f64_list(args, "ys").ok_or_else(|| args::bad(span, "linear_interp needs ys"))?;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "linear_interp needs x"))?;
    match solvers::interpolation::spline::linear_interp(&xs, &ys, x) {
        Ok(v) => Ok(Value::F64(v)),
        Err(e) => Err(args::bad(span, format!("linear_interp: {e:?}"))),
    }
}

/// `Interpolation.lagrange_eval` — Lagrange interpolation at x.
pub fn lagrange_eval(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let xs =
        args::rec_f64_list(args, "xs").ok_or_else(|| args::bad(span, "lagrange_eval needs xs"))?;
    let ys =
        args::rec_f64_list(args, "ys").ok_or_else(|| args::bad(span, "lagrange_eval needs ys"))?;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "lagrange_eval needs x"))?;
    match solvers::interpolation::lagrange::lagrange_eval(&xs, &ys, x) {
        Ok(v) => Ok(Value::F64(v)),
        Err(e) => Err(args::bad(span, format!("lagrange_eval: {e:?}"))),
    }
}

/// `Interpolation.newton_coefficients` — Newton interpolation coefficients.
pub fn newton_coefficients(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let xs = args::rec_f64_list(args, "xs")
        .ok_or_else(|| args::bad(span, "newton_coefficients needs xs"))?;
    let ys = args::rec_f64_list(args, "ys")
        .ok_or_else(|| args::bad(span, "newton_coefficients needs ys"))?;
    match solvers::interpolation::lagrange::newton_coefficients(&xs, &ys) {
        Ok(coef) => Ok(args::f64_list_value(coef)),
        Err(e) => Err(args::bad(span, format!("newton_coefficients: {e:?}"))),
    }
}

/// `Interpolation.newton_eval` — Newton interpolation eval at x.
pub fn newton_eval(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let xs =
        args::rec_f64_list(args, "xs").ok_or_else(|| args::bad(span, "newton_eval needs xs"))?;
    let coef = args::rec_f64_list(args, "coef")
        .ok_or_else(|| args::bad(span, "newton_eval needs coef"))?;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "newton_eval needs x"))?;
    Ok(Value::F64(solvers::interpolation::lagrange::newton_eval(
        &xs, &coef, x,
    )))
}

/// `Interpolation.poly_fit` — polynomial least-squares fit.
pub fn poly_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let xs = args::rec_f64_list(args, "xs").ok_or_else(|| args::bad(span, "poly_fit needs xs"))?;
    let ys = args::rec_f64_list(args, "ys").ok_or_else(|| args::bad(span, "poly_fit needs ys"))?;
    let degree = args::rec_u64(args, "degree")
        .ok_or_else(|| args::bad(span, "poly_fit needs degree"))? as usize;
    match solvers::interpolation::least_squares::poly_fit(&xs, &ys, degree) {
        Ok(coef) => Ok(args::f64_list_value(coef)),
        Err(e) => Err(args::bad(span, format!("poly_fit: {e:?}"))),
    }
}

/// `Interpolation.poly_eval` — evaluate polynomial coefficients at x.
pub fn poly_eval(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let coef =
        args::rec_f64_list(args, "coef").ok_or_else(|| args::bad(span, "poly_eval needs coef"))?;
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "poly_eval needs x"))?;
    Ok(Value::F64(
        solvers::interpolation::least_squares::poly_eval(&coef, x),
    ))
}

