//! Number theory and combinatorics solver invoke seams.

use super::super::args;
use qualia_core_db::solvers;
use vibe::{Diagnostic, Span, Value};

// ── Number theory ───────────────────────────────────────────────────

/// `NumberTheory.next_prime` — next prime ≥ n.
pub fn next_prime(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "next_prime needs n"))?;
    Ok(Value::U64(solvers::number_theory::primes::next_prime(n)))
}

/// `NumberTheory.prime_factors` — prime factorization.
pub fn prime_factors(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "prime_factors needs n"))?;
    let factors = solvers::number_theory::primes::prime_factors(n);
    let records: Vec<Value> = factors
        .iter()
        .map(|(p, e)| {
            args::record([
                ("prime", Value::U64(*p)),
                ("exponent", Value::U64(*e as u64)),
            ])
        })
        .collect();
    Ok(Value::List(records))
}

/// `NumberTheory.divisors` — all divisors of n.
pub fn divisors(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "divisors needs n"))?;
    let divs = solvers::number_theory::primes::divisors(n);
    Ok(Value::List(divs.iter().map(|&d| Value::U64(d)).collect()))
}

/// `NumberTheory.euler_totient` — Euler's totient φ(n).
pub fn euler_totient(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "euler_totient needs n"))?;
    Ok(Value::U64(
        solvers::number_theory::arithmetic_functions::euler_totient(n),
    ))
}

/// `NumberTheory.mobius` — Möbius function μ(n).
pub fn mobius(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "mobius needs n"))?;
    Ok(Value::I64(
        solvers::number_theory::arithmetic_functions::mobius(n) as i64,
    ))
}

/// `NumberTheory.divisor_count` — number of divisors d(n).
pub fn divisor_count(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "divisor_count needs n"))?;
    Ok(Value::U64(
        solvers::number_theory::arithmetic_functions::divisor_count(n),
    ))
}

/// `NumberTheory.divisor_sum` — sum of divisors σ(n).
pub fn divisor_sum(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "divisor_sum needs n"))?;
    Ok(Value::U64(
        solvers::number_theory::arithmetic_functions::divisor_sum(n),
    ))
}

/// `NumberTheory.mod_pow` — modular exponentiation (base^exp mod m).
pub fn mod_pow(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let base = args::rec_u64(args, "base").ok_or_else(|| args::bad(span, "mod_pow needs base"))?;
    let exp = args::rec_u64(args, "exp").ok_or_else(|| args::bad(span, "mod_pow needs exp"))?;
    let m =
        args::rec_u64(args, "modulus").ok_or_else(|| args::bad(span, "mod_pow needs modulus"))?;
    Ok(Value::U64(solvers::number_theory::modular::mod_pow(
        base, exp, m,
    )))
}

/// `NumberTheory.mod_inverse` — modular multiplicative inverse.
pub fn mod_inverse(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_u64(args, "a").ok_or_else(|| args::bad(span, "mod_inverse needs a"))?;
    let m = args::rec_u64(args, "modulus")
        .ok_or_else(|| args::bad(span, "mod_inverse needs modulus"))?;
    match solvers::number_theory::modular::mod_inverse(a, m) {
        Some(r) => Ok(Value::U64(r)),
        None => Ok(Value::Null),
    }
}

/// `NumberTheory.extended_gcd` — Bézout coefficients. Args: `{ a, b }` (signed).
/// Out: `{ g, x, y }` with `a·x + b·y = g`.
pub fn extended_gcd(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_i64(args, "a").ok_or_else(|| args::bad(span, "extended_gcd needs a"))?;
    let b = args::rec_i64(args, "b").ok_or_else(|| args::bad(span, "extended_gcd needs b"))?;
    let (g, x, y) = solvers::number_theory::modular::extended_gcd(a, b);
    Ok(args::record([
        ("g", Value::I64(g)),
        ("x", Value::I64(x)),
        ("y", Value::I64(y)),
    ]))
}

/// `NumberTheory.crt` — Chinese Remainder for coprime moduli.
/// Args: `{ r1, m1, r2, m2 }`. Out: `{ x, modulus }` or Null if not coprime.
pub fn crt(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let r1 = args::rec_u64(args, "r1").ok_or_else(|| args::bad(span, "crt needs r1"))?;
    let m1 = args::rec_u64(args, "m1").ok_or_else(|| args::bad(span, "crt needs m1"))?;
    let r2 = args::rec_u64(args, "r2").ok_or_else(|| args::bad(span, "crt needs r2"))?;
    let m2 = args::rec_u64(args, "m2").ok_or_else(|| args::bad(span, "crt needs m2"))?;
    match solvers::number_theory::modular::crt(r1, m1, r2, m2) {
        Some((x, m)) => Ok(args::record([
            ("x", Value::U64(x)),
            ("modulus", Value::U64(m)),
        ])),
        None => Ok(Value::Null),
    }
}

#[cfg(test)]
mod wave15_nt_tests {
    use super::*;
    use std::collections::BTreeMap;

    fn span() -> Span {
        Span { start: 0, end: 0 }
    }

    #[test]
    fn wave15_extended_gcd_bezout() {
        let mut m = BTreeMap::new();
        m.insert("a".into(), Value::I64(240));
        m.insert("b".into(), Value::I64(46));
        let out = extended_gcd(&Value::Record(m), span()).unwrap();
        let g = args::rec_i64(&out, "g").unwrap();
        let x = args::rec_i64(&out, "x").unwrap();
        let y = args::rec_i64(&out, "y").unwrap();
        assert_eq!(g, 2);
        assert_eq!(240 * x + 46 * y, g);
    }

    #[test]
    fn wave15_crt_coprime() {
        let mut m = BTreeMap::new();
        m.insert("r1".into(), Value::U64(2));
        m.insert("m1".into(), Value::U64(3));
        m.insert("r2".into(), Value::U64(3));
        m.insert("m2".into(), Value::U64(5));
        let out = crt(&Value::Record(m), span()).unwrap();
        assert_eq!(args::rec_u64(&out, "x"), Some(8));
        assert_eq!(args::rec_u64(&out, "modulus"), Some(15));
    }
}

/// `NumberTheory.factorial` — n! (returns f64 to accommodate large values).
pub fn factorial(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "factorial needs n"))?;
    match solvers::number_theory::combinatorics::factorial(n) {
        Some(f) => Ok(Value::F64(f as f64)),
        None => Ok(Value::Null),
    }
}

/// `NumberTheory.binomial` — C(n, k) (returns f64 to accommodate large values).
pub fn binomial(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "binomial needs n"))?;
    let k = args::rec_u64(args, "k").ok_or_else(|| args::bad(span, "binomial needs k"))?;
    match solvers::number_theory::combinatorics::binomial(n, k) {
        Some(c) => Ok(Value::F64(c as f64)),
        None => Ok(Value::Null),
    }
}

/// `NumberTheory.partitions` — partition function p(n).
pub fn partitions(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "partitions needs n"))?;
    Ok(Value::U64(
        solvers::number_theory::combinatorics::partitions(n),
    ))
}

/// `NumberTheory.catalan` — Catalan number C(n).
pub fn catalan(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "catalan needs n"))?;
    match solvers::number_theory::combinatorics::catalan(n) {
        Some(c) => Ok(Value::F64(c as f64)),
        None => Ok(Value::Null),
    }
}

/// `NumberTheory.stirling_second` — Stirling number of the second kind S(n,k).
pub fn stirling_second(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "stirling_second needs n"))?;
    let k = args::rec_u64(args, "k").ok_or_else(|| args::bad(span, "stirling_second needs k"))?;
    match solvers::number_theory::combinatorics::stirling_second(n, k) {
        Some(s) => Ok(Value::F64(s as f64)),
        None => Ok(Value::Null),
    }
}

/// `NumberTheory.stirling_first` — Stirling number of the first kind s(n,k).
pub fn stirling_first(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "stirling_first needs n"))?;
    let k = args::rec_u64(args, "k").ok_or_else(|| args::bad(span, "stirling_first needs k"))?;
    match solvers::number_theory::combinatorics::stirling_first(n, k) {
        Some(s) => Ok(Value::F64(s as f64)),
        None => Ok(Value::Null),
    }
}

