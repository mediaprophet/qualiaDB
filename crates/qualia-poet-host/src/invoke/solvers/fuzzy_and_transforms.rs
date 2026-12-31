//! Fuzzy query membership, linear algebra decompositions, ontology alignment, graph matching, Poisson solver, geometric algebra, and integral transforms invoke seams.

use super::super::args;
use qualia_core_db::solvers;
use vibe::{Diagnostic, Span, Value};

// ── Fuzzy query membership ──────────────────────────────────────────

/// `FuzzyQuery.triangular` — triangular membership function.
pub fn fuzzy_triangular(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "fuzzy_triangular needs x"))?;
    let a = args::rec_f64(args, "a").ok_or_else(|| args::bad(span, "fuzzy_triangular needs a"))?;
    let m = args::rec_f64(args, "m").ok_or_else(|| args::bad(span, "fuzzy_triangular needs m"))?;
    let b = args::rec_f64(args, "b").ok_or_else(|| args::bad(span, "fuzzy_triangular needs b"))?;
    Ok(Value::F64(solvers::fuzzy_query::membership::triangular(
        x, a, m, b,
    )))
}

/// `FuzzyQuery.trapezoidal` — trapezoidal membership function.
pub fn fuzzy_trapezoidal(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "fuzzy_trapezoidal needs x"))?;
    let a = args::rec_f64(args, "a").ok_or_else(|| args::bad(span, "fuzzy_trapezoidal needs a"))?;
    let b = args::rec_f64(args, "b").ok_or_else(|| args::bad(span, "fuzzy_trapezoidal needs b"))?;
    let c = args::rec_f64(args, "c").ok_or_else(|| args::bad(span, "fuzzy_trapezoidal needs c"))?;
    let d = args::rec_f64(args, "d").ok_or_else(|| args::bad(span, "fuzzy_trapezoidal needs d"))?;
    Ok(Value::F64(solvers::fuzzy_query::membership::trapezoidal(
        x, a, b, c, d,
    )))
}

/// `FuzzyQuery.approximately` — "approximately x" membership.
pub fn fuzzy_approximately(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x =
        args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "fuzzy_approximately needs x"))?;
    let target = args::rec_f64(args, "target")
        .ok_or_else(|| args::bad(span, "fuzzy_approximately needs target"))?;
    let tol = args::rec_f64(args, "tol")
        .ok_or_else(|| args::bad(span, "fuzzy_approximately needs tol"))?;
    Ok(Value::F64(solvers::fuzzy_query::membership::approximately(
        x, target, tol,
    )))
}

/// `FuzzyQuery.ramp_up` — ramp-up membership.
pub fn fuzzy_ramp_up(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "fuzzy_ramp_up needs x"))?;
    let a = args::rec_f64(args, "a").ok_or_else(|| args::bad(span, "fuzzy_ramp_up needs a"))?;
    let b = args::rec_f64(args, "b").ok_or_else(|| args::bad(span, "fuzzy_ramp_up needs b"))?;
    Ok(Value::F64(solvers::fuzzy_query::membership::ramp_up(
        x, a, b,
    )))
}

/// `FuzzyQuery.ramp_down` — ramp-down membership.
pub fn fuzzy_ramp_down(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "fuzzy_ramp_down needs x"))?;
    let a = args::rec_f64(args, "a").ok_or_else(|| args::bad(span, "fuzzy_ramp_down needs a"))?;
    let b = args::rec_f64(args, "b").ok_or_else(|| args::bad(span, "fuzzy_ramp_down needs b"))?;
    Ok(Value::F64(solvers::fuzzy_query::membership::ramp_down(
        x, a, b,
    )))
}

/// `FuzzyQuery.much_greater_than` — "much greater than" membership.
pub fn fuzzy_much_greater_than(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64(args, "x")
        .ok_or_else(|| args::bad(span, "fuzzy_much_greater_than needs x"))?;
    let reference = args::rec_f64(args, "reference")
        .ok_or_else(|| args::bad(span, "fuzzy_much_greater_than needs reference"))?;
    let spread = args::rec_f64(args, "spread")
        .ok_or_else(|| args::bad(span, "fuzzy_much_greater_than needs spread"))?;
    Ok(Value::F64(
        solvers::fuzzy_query::membership::much_greater_than(x, reference, spread),
    ))
}

/// `FuzzyQuery.much_less_than` — "much less than" membership.
pub fn fuzzy_much_less_than(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x =
        args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "fuzzy_much_less_than needs x"))?;
    let reference = args::rec_f64(args, "reference")
        .ok_or_else(|| args::bad(span, "fuzzy_much_less_than needs reference"))?;
    let spread = args::rec_f64(args, "spread")
        .ok_or_else(|| args::bad(span, "fuzzy_much_less_than needs spread"))?;
    Ok(Value::F64(
        solvers::fuzzy_query::membership::much_less_than(x, reference, spread),
    ))
}

/// `FuzzyQuery.threshold` — α-cut over degree list via `FuzzyResultSet::threshold`.
/// Args: `{ degrees: [f64], alpha: f64 }`. Out: `{ degrees: [f64] }`.
pub fn fuzzy_threshold(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    use qualia_core_db::solvers::fuzzy_query::{FuzzyResultSet, FuzzySolution};
    use qualia_core_db::sparql_ast::BindingRow;
    let degrees = args::rec_f64_list(args, "degrees")
        .ok_or_else(|| args::bad(span, "FuzzyQuery.threshold needs degrees: [f64]"))?;
    let alpha = args::rec_f64(args, "alpha")
        .ok_or_else(|| args::bad(span, "FuzzyQuery.threshold needs alpha"))?;
    let mut set = FuzzyResultSet::new();
    for d in degrees {
        set.push(FuzzySolution::new(BindingRow::new(), d));
    }
    let kept = set.threshold(alpha);
    Ok(args::record([(
        "degrees",
        Value::List(
            kept.solutions
                .iter()
                .map(|s| Value::F64(s.degree))
                .collect(),
        ),
    )]))
}

fn parse_degree_norm(args: &Value) -> qualia_core_db::solvers::fuzzy_query::DegreeNorm {
    use qualia_core_db::solvers::fuzzy_query::DegreeNorm;
    match args::rec_str(args, "norm").unwrap_or("godel") {
        "product" => DegreeNorm::Product,
        "lukasiewicz" => DegreeNorm::Lukasiewicz,
        _ => DegreeNorm::Godel,
    }
}

fn degrees_to_set(degrees: &[f64]) -> qualia_core_db::solvers::fuzzy_query::FuzzyResultSet {
    use qualia_core_db::solvers::fuzzy_query::{FuzzyResultSet, FuzzySolution};
    use qualia_core_db::sparql_ast::BindingRow;
    let mut set = FuzzyResultSet::new();
    for &d in degrees {
        set.push(FuzzySolution::new(BindingRow::new(), d));
    }
    set
}

/// `FuzzyQuery.top_k` — keep the k highest degrees.
/// Args: `{ degrees: [f64], k: u64 }`. Out: `{ degrees: [f64] }`.
pub fn fuzzy_top_k(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let degrees = args::rec_f64_list(args, "degrees")
        .ok_or_else(|| args::bad(span, "FuzzyQuery.top_k needs degrees: [f64]"))?;
    let k = args::rec_u64(args, "k").ok_or_else(|| args::bad(span, "FuzzyQuery.top_k needs k"))?
        as usize;
    let kept = degrees_to_set(&degrees).top_k(k);
    Ok(args::record([(
        "degrees",
        Value::List(
            kept.solutions
                .iter()
                .map(|s| Value::F64(s.degree))
                .collect(),
        ),
    )]))
}

/// `FuzzyQuery.negate` — complement degrees under a DegreeNorm.
/// Args: `{ degrees: [f64], norm?: "godel"|"product"|"lukasiewicz" }`. Out: `{ degrees }`.
pub fn fuzzy_negate(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let degrees = args::rec_f64_list(args, "degrees")
        .ok_or_else(|| args::bad(span, "FuzzyQuery.negate needs degrees: [f64]"))?;
    let norm = parse_degree_norm(args);
    let out = degrees_to_set(&degrees).negate(norm);
    Ok(args::record([(
        "degrees",
        Value::List(out.solutions.iter().map(|s| Value::F64(s.degree)).collect()),
    )]))
}

/// `FuzzyQuery.and` — t-norm of two degrees. Args: `{ a, b, norm? }`. Out: `f64`.
pub fn fuzzy_and(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_f64(args, "a").ok_or_else(|| args::bad(span, "FuzzyQuery.and needs a"))?;
    let b = args::rec_f64(args, "b").ok_or_else(|| args::bad(span, "FuzzyQuery.and needs b"))?;
    Ok(Value::F64(parse_degree_norm(args).and(a, b)))
}

/// `FuzzyQuery.or` — t-conorm of two degrees. Args: `{ a, b, norm? }`. Out: `f64`.
pub fn fuzzy_or(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_f64(args, "a").ok_or_else(|| args::bad(span, "FuzzyQuery.or needs a"))?;
    let b = args::rec_f64(args, "b").ok_or_else(|| args::bad(span, "FuzzyQuery.or needs b"))?;
    Ok(Value::F64(parse_degree_norm(args).or(a, b)))
}

#[cfg(test)]
mod wave16_fuzzy_tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn wave16_fuzzy_threshold_alpha_cut() {
        let mut m = BTreeMap::new();
        m.insert(
            "degrees".into(),
            Value::List(vec![Value::F64(0.1), Value::F64(0.5), Value::F64(0.9)]),
        );
        m.insert("alpha".into(), Value::F64(0.5));
        let out = fuzzy_threshold(&Value::Record(m), Span { start: 0, end: 0 }).unwrap();
        let d = args::rec_f64_list(&out, "degrees").unwrap();
        assert_eq!(d.len(), 2);
        assert!((d[0] - 0.5).abs() < 1e-12);
        assert!((d[1] - 0.9).abs() < 1e-12);
    }
}

#[cfg(test)]
mod wave17_fuzzy_tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn wave17_fuzzy_top_k_highest() {
        let mut m = BTreeMap::new();
        m.insert(
            "degrees".into(),
            Value::List(vec![Value::F64(0.2), Value::F64(0.9), Value::F64(0.5)]),
        );
        m.insert("k".into(), Value::U64(1));
        let out = fuzzy_top_k(&Value::Record(m), Span { start: 0, end: 0 }).unwrap();
        let d = args::rec_f64_list(&out, "degrees").unwrap();
        assert_eq!(d.len(), 1);
        assert!((d[0] - 0.9).abs() < 1e-12);
    }

    #[test]
    fn wave17_fuzzy_negate_godel() {
        let mut m = BTreeMap::new();
        m.insert("degrees".into(), Value::List(vec![Value::F64(0.3)]));
        let out = fuzzy_negate(&Value::Record(m), Span { start: 0, end: 0 }).unwrap();
        let d = args::rec_f64_list(&out, "degrees").unwrap();
        // DegreeNorm routes through f32 modality ops.
        assert!((d[0] - 0.7).abs() < 1e-6);
    }

    #[test]
    fn wave17_fuzzy_and_or_godel() {
        let mut aand = BTreeMap::new();
        aand.insert("a".into(), Value::F64(0.3));
        aand.insert("b".into(), Value::F64(0.7));
        let and_v = fuzzy_and(&Value::Record(aand), Span { start: 0, end: 0 }).unwrap();
        assert!(
            (match and_v {
                Value::F64(x) => x,
                _ => panic!(),
            } - 0.3)
                .abs()
                < 1e-6
        );

        let mut aor = BTreeMap::new();
        aor.insert("a".into(), Value::F64(0.3));
        aor.insert("b".into(), Value::F64(0.7));
        let or_v = fuzzy_or(&Value::Record(aor), Span { start: 0, end: 0 }).unwrap();
        assert!(
            (match or_v {
                Value::F64(x) => x,
                _ => panic!(),
            } - 0.7)
                .abs()
                < 1e-6
        );
    }
}

// ── Linear algebra (decompositions not already in math module) ─────

/// `LinearAlgebra.lu_decompose` — LU decomposition with partial pivoting.
/// Args: { a: [[f64]] }
pub fn lu_decompose(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (data, n, _) = parse_square_matrix(args, "a", "lu_decompose", span)?;
    match solvers::linear_algebra::lu::lu_decompose(n, &data) {
        Ok(lu) => Ok(args::record([
            ("lu", args::f64_list_value(lu.lu)),
            (
                "pivots",
                Value::List(lu.pivots.iter().map(|&p| Value::U64(p as u64)).collect()),
            ),
            ("sign", Value::F64(lu.sign)),
            ("singular", Value::Bool(lu.singular)),
            ("n", Value::U64(n as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("lu_decompose: {e:?}"))),
    }
}

/// `LinearAlgebra.lu_solve` — solve Ax=b using LU decomposition.
/// Args: { a: [[f64]], b: [f64] }
pub fn lu_solve(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (data, n, _) = parse_square_matrix(args, "a", "lu_solve", span)?;
    let b = args::rec_f64_list(args, "b").ok_or_else(|| args::bad(span, "lu_solve needs b"))?;
    match solvers::linear_algebra::lu::lu_solve(n, &data, &b) {
        Some(x) => Ok(args::f64_list_value(x)),
        None => Err(args::bad(span, "lu_solve: singular matrix")),
    }
}

/// `LinearAlgebra.cholesky_factor` — Cholesky decomposition of SPD matrix.
/// Args: { a: [[f64]] }
pub fn cholesky_factor(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (data, n, _) = parse_square_matrix(args, "a", "cholesky_factor", span)?;
    let mut l = vec![0.0; n * n];
    match solvers::linear_algebra::cholesky::cholesky_factor(n, &data, &mut l) {
        Ok(()) => Ok(args::record([
            ("l", args::f64_list_value(l)),
            ("n", Value::U64(n as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("cholesky_factor: {e:?}"))),
    }
}

/// `LinearAlgebra.cholesky_determinant` — determinant via Cholesky factor.
/// Args: { l: [f64], n: u64 }
pub fn cholesky_determinant(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let l = args::rec_f64_list(args, "l")
        .ok_or_else(|| args::bad(span, "cholesky_determinant needs l"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "cholesky_determinant needs n"))? as usize;
    Ok(Value::F64(
        solvers::linear_algebra::cholesky::cholesky_determinant(n, &l),
    ))
}

/// `LinearAlgebra.characteristic_polynomial` — coefficients of char poly.
/// Args: { a: [[f64]] }
pub fn characteristic_polynomial(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (data, n, _) = parse_square_matrix(args, "a", "characteristic_polynomial", span)?;
    match solvers::linear_algebra::spectral::characteristic_polynomial(n, &data) {
        Ok(coeffs) => Ok(args::f64_list_value(coeffs)),
        Err(e) => Err(args::bad(span, format!("characteristic_polynomial: {e:?}"))),
    }
}

/// `LinearAlgebra.eigenvalues_general` — eigenvalues of a general matrix.
/// Args: { a: [[f64]] }
pub fn eigenvalues_general(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (data, n, _) = parse_square_matrix(args, "a", "eigenvalues_general", span)?;
    match solvers::linear_algebra::spectral::eigenvalues_general(n, &data) {
        Ok(eigs) => {
            let records: Vec<Value> = eigs
                .iter()
                .map(|c| args::record([("re", Value::F64(c.re)), ("im", Value::F64(c.im))]))
                .collect();
            Ok(Value::List(records))
        }
        Err(e) => Err(args::bad(span, format!("eigenvalues_general: {e:?}"))),
    }
}

/// Parse a square matrix from a VibeScript list-of-lists record field.
fn parse_square_matrix(
    v: &Value,
    key: &str,
    fn_name: &str,
    span: Span,
) -> Result<(Vec<f64>, usize, usize), Diagnostic> {
    let list_val = args::rec(v, key)
        .ok_or_else(|| args::bad(span, format!("{fn_name} needs {key}: [[f64]]")))?;
    let rows = args::list(&list_val)
        .ok_or_else(|| args::bad(span, format!("{fn_name}: {key} must be a list")))?;
    let n = rows.len();
    if n == 0 {
        return Err(args::bad(span, format!("{fn_name}: empty matrix")));
    }
    let p = args::f64s(&rows[0])
        .ok_or_else(|| args::bad(span, format!("{fn_name}: invalid row")))?
        .len();
    if p != n {
        return Err(args::bad(span, format!("{fn_name}: matrix must be square")));
    }
    let mut data = Vec::with_capacity(n * n);
    for row in rows {
        let cells =
            args::f64s(row).ok_or_else(|| args::bad(span, format!("{fn_name}: invalid row")))?;
        if cells.len() != p {
            return Err(args::bad(span, format!("{fn_name}: ragged matrix")));
        }
        data.extend_from_slice(&cells);
    }
    Ok((data, n, p))
}

// ── Ontology alignment ──────────────────────────────────────────────

/// `OntologyAlignment.align` — greedy + hill-climb ontology alignment.
/// Args: { sim: [f64], n_source: u64, n_target: u64, threshold: f64 }
pub fn ontology_align(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let sim = args::rec_f64_list(args, "sim")
        .ok_or_else(|| args::bad(span, "ontology_align needs sim"))?;
    let n_source = args::rec_u64(args, "n_source")
        .ok_or_else(|| args::bad(span, "ontology_align needs n_source"))?
        as usize;
    let n_target = args::rec_u64(args, "n_target")
        .ok_or_else(|| args::bad(span, "ontology_align needs n_target"))?
        as usize;
    let threshold = args::rec_f64(args, "threshold").unwrap_or(0.5);
    match solvers::ontology_align::align::align(&sim, n_source, n_target, threshold) {
        Some(alignment) => {
            let corrs: Vec<Value> = alignment
                .correspondences
                .iter()
                .map(|c| {
                    args::record([
                        ("source", Value::U64(c.source as u64)),
                        ("target", Value::U64(c.target as u64)),
                        ("degree", Value::F64(c.degree)),
                        (
                            "requires_human_review",
                            Value::Bool(c.requires_human_review),
                        ),
                    ])
                })
                .collect();
            Ok(args::record([
                ("correspondences", Value::List(corrs)),
                ("quality", Value::F64(alignment.quality)),
            ]))
        }
        None => Err(args::bad(span, "ontology_align: invalid input")),
    }
}

// ── Fuzzy graph similarity ──────────────────────────────────────────

/// `GraphMatch.fuzzy_jaccard` — fuzzy Jaccard similarity between two fuzzy RDF graphs.
/// Args: { g1: [{ s: u64, p: u64, o: u64, degree: f64 }], g2: [...] }
pub fn fuzzy_jaccard(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let g1 = parse_fuzzy_triples(args, "g1", "fuzzy_jaccard", span)?;
    let g2 = parse_fuzzy_triples(args, "g2", "fuzzy_jaccard", span)?;
    Ok(Value::F64(
        solvers::graph_match::fuzzy_similarity::fuzzy_jaccard(&g1, &g2),
    ))
}

/// `GraphMatch.fuzzy_dice` — fuzzy Dice similarity between two fuzzy RDF graphs.
pub fn fuzzy_dice(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let g1 = parse_fuzzy_triples(args, "g1", "fuzzy_dice", span)?;
    let g2 = parse_fuzzy_triples(args, "g2", "fuzzy_dice", span)?;
    Ok(Value::F64(
        solvers::graph_match::fuzzy_similarity::fuzzy_dice(&g1, &g2),
    ))
}

fn parse_fuzzy_triples(
    v: &Value,
    key: &str,
    fn_name: &str,
    span: Span,
) -> Result<Vec<solvers::graph_match::fuzzy_similarity::FuzzyTriple>, Diagnostic> {
    let list_val =
        args::rec(v, key).ok_or_else(|| args::bad(span, format!("{fn_name} needs {key}")))?;
    let items = args::list(&list_val)
        .ok_or_else(|| args::bad(span, format!("{fn_name}: {key} must be a list")))?;
    let mut triples = Vec::new();
    for item in items {
        let s = args::rec_u64(item, "s")
            .ok_or_else(|| args::bad(span, format!("{fn_name}: triple needs s")))?
            as usize;
        let p = args::rec_u64(item, "p")
            .ok_or_else(|| args::bad(span, format!("{fn_name}: triple needs p")))?
            as usize;
        let o = args::rec_u64(item, "o")
            .ok_or_else(|| args::bad(span, format!("{fn_name}: triple needs o")))?
            as usize;
        let degree = args::rec_f64(item, "degree")
            .ok_or_else(|| args::bad(span, format!("{fn_name}: triple needs degree")))?;
        triples.push(solvers::graph_match::fuzzy_similarity::FuzzyTriple { s, p, o, degree });
    }
    Ok(triples)
}

// ── Approximate graph matching ──────────────────────────────────────

/// `GraphMatch.approximate_match` — hill-climbing fuzzy graph correspondence.
/// Args: { pattern: [{ s, p, o, degree }], data: [{ s, p, o, degree }], n_pattern_nodes: u64, n_data_nodes: u64, restarts: u64, seed: u64 }
pub fn approximate_match(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let pattern = parse_fuzzy_triples(args, "pattern", "approximate_match", span)?;
    let data = parse_fuzzy_triples(args, "data", "approximate_match", span)?;
    let n_pattern = args::rec_u64(args, "n_pattern_nodes")
        .ok_or_else(|| args::bad(span, "approximate_match needs n_pattern_nodes"))?
        as usize;
    let n_data = args::rec_u64(args, "n_data_nodes")
        .ok_or_else(|| args::bad(span, "approximate_match needs n_data_nodes"))?
        as usize;
    let restarts = args::rec_u64(args, "restarts").unwrap_or(10) as usize;
    let seed = args::rec_u64(args, "seed").unwrap_or(0);
    match solvers::graph_match::approximate_match(
        &pattern, &data, n_pattern, n_data, restarts, seed,
    ) {
        Some(result) => Ok(args::record([
            (
                "mapping",
                Value::List(
                    result
                        .mapping
                        .iter()
                        .map(|&m| Value::U64(m as u64))
                        .collect(),
                ),
            ),
            ("score", Value::F64(result.score)),
        ])),
        None => Err(args::bad(span, "approximate_match: degenerate input")),
    }
}

// ── Poisson solver ──────────────────────────────────────────────────

/// `Calculus.solve_poisson_dirichlet` — 2D Poisson equation with Dirichlet BCs.
/// Args: { width: u64, height: u64, spacing: f64, source: [f64], boundary: [f64], tolerance: f64, max_iterations: u64 }
pub fn solve_poisson_dirichlet(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let width = args::rec_u64(args, "width")
        .ok_or_else(|| args::bad(span, "solve_poisson_dirichlet needs width"))?
        as usize;
    let height = args::rec_u64(args, "height")
        .ok_or_else(|| args::bad(span, "solve_poisson_dirichlet needs height"))?
        as usize;
    let spacing = args::rec_f64(args, "spacing")
        .ok_or_else(|| args::bad(span, "solve_poisson_dirichlet needs spacing"))?;
    let source = args::rec_f64_list(args, "source")
        .ok_or_else(|| args::bad(span, "solve_poisson_dirichlet needs source"))?;
    let boundary = args::rec_f64_list(args, "boundary")
        .ok_or_else(|| args::bad(span, "solve_poisson_dirichlet needs boundary"))?;
    let tolerance = args::rec_f64(args, "tolerance").unwrap_or(1e-6);
    let max_iter = args::rec_u64(args, "max_iterations").unwrap_or(10000) as u32;
    let grid = solvers::calculus::potential::PoissonGrid {
        width,
        height,
        spacing,
    };
    let count = grid
        .point_count()
        .ok_or_else(|| args::bad(span, "solve_poisson_dirichlet: grid overflow"))?;
    let mut solution = vec![0.0; count];
    match solvers::calculus::potential::solve_poisson_dirichlet(
        grid,
        &source,
        &boundary,
        &mut solution,
        tolerance,
        max_iter,
    ) {
        Ok(report) => Ok(args::record([
            ("solution", args::f64_list_value(solution)),
            ("iterations", Value::U64(report.iterations as u64)),
            ("residual", Value::F64(report.residual_inf)),
            ("minimum", Value::F64(report.minimum)),
            ("maximum", Value::F64(report.maximum)),
        ])),
        Err(e) => Err(args::bad(span, format!("solve_poisson_dirichlet: {e:?}"))),
    }
}

/// `Calculus.discrete_maximum_principle_holds` — verify DMP on a solution.
/// Args: { width: u64, height: u64, spacing: f64, source: [f64], boundary: [f64], solution: [f64], tolerance: f64 }
pub fn discrete_maximum_principle_holds(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let width = args::rec_u64(args, "width")
        .ok_or_else(|| args::bad(span, "discrete_maximum_principle_holds needs width"))?
        as usize;
    let height = args::rec_u64(args, "height")
        .ok_or_else(|| args::bad(span, "discrete_maximum_principle_holds needs height"))?
        as usize;
    let spacing = args::rec_f64(args, "spacing")
        .ok_or_else(|| args::bad(span, "discrete_maximum_principle_holds needs spacing"))?;
    let source = args::rec_f64_list(args, "source")
        .ok_or_else(|| args::bad(span, "discrete_maximum_principle_holds needs source"))?;
    let boundary = args::rec_f64_list(args, "boundary")
        .ok_or_else(|| args::bad(span, "discrete_maximum_principle_holds needs boundary"))?;
    let solution = args::rec_f64_list(args, "solution")
        .ok_or_else(|| args::bad(span, "discrete_maximum_principle_holds needs solution"))?;
    let tolerance = args::rec_f64(args, "tolerance").unwrap_or(1e-6);
    let grid = solvers::calculus::potential::PoissonGrid {
        width,
        height,
        spacing,
    };
    match solvers::calculus::potential::discrete_maximum_principle_holds(
        grid, &source, &boundary, &solution, tolerance,
    ) {
        Ok(holds) => Ok(Value::Bool(holds)),
        Err(e) => Err(args::bad(
            span,
            format!("discrete_maximum_principle_holds: {e:?}"),
        )),
    }
}

// ── Geometric algebra ───────────────────────────────────────────────

/// `GeometricAlgebra.geometric_product` — Cl(3,0) geometric product of two multivectors.
/// Args: { a: [f64], b: [f64] }  (8 coefficients each: scalar, e1, e2, e3, e12, e13, e23, e123)
pub fn ga_geometric_product(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = parse_ga_coeffs(args, "a", "ga_geometric_product", span)?;
    let b = parse_ga_coeffs(args, "b", "ga_geometric_product", span)?;
    let result = solvers::geometric_algebra::geometric_product(&a, &b);
    Ok(args::record([
        (
            "coeffs",
            args::f64_list_value(result.coeffs.iter().map(|&c| c as f64)),
        ),
        ("grade_mask", Value::U64(result.grade_mask as u64)),
    ]))
}

/// `GeometricAlgebra.outer_product` — Cl(3,0) outer (wedge) product.
pub fn ga_outer_product(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = parse_ga_coeffs(args, "a", "ga_outer_product", span)?;
    let b = parse_ga_coeffs(args, "b", "ga_outer_product", span)?;
    let result = solvers::geometric_algebra::outer_product(&a, &b);
    Ok(args::record([
        (
            "coeffs",
            args::f64_list_value(result.coeffs.iter().map(|&c| c as f64)),
        ),
        ("grade_mask", Value::U64(result.grade_mask as u64)),
    ]))
}

/// `GeometricAlgebra.rotor_from_angle_axis` — construct a rotor from angle + axis.
/// Args: { angle: f64, axis: [f64] }  (3 components)
pub fn ga_rotor_from_angle_axis(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let angle = args::rec_f64(args, "angle")
        .ok_or_else(|| args::bad(span, "ga_rotor_from_angle_axis needs angle"))?;
    let axis_vals = args::rec_f64_list(args, "axis")
        .ok_or_else(|| args::bad(span, "ga_rotor_from_angle_axis needs axis: [f64; 3]"))?;
    if axis_vals.len() != 3 {
        return Err(args::bad(
            span,
            "ga_rotor_from_angle_axis: axis must have 3 elements",
        ));
    }
    let axis = [
        axis_vals[0] as f32,
        axis_vals[1] as f32,
        axis_vals[2] as f32,
    ];
    let rotor = solvers::geometric_algebra::rotor_from_angle_axis(angle as f32, axis);
    Ok(args::record([(
        "components",
        args::f64_list_value(rotor.components.iter().map(|&c| c as f64)),
    )]))
}

/// `GeometricAlgebra.apply_rotor` — rotate a vector by a rotor.
/// Args: { rotor: [f64], vector: [f64] }  (rotor: 4 components, vector: 3)
pub fn ga_apply_rotor(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let rotor_vals = args::rec_f64_list(args, "rotor")
        .ok_or_else(|| args::bad(span, "ga_apply_rotor needs rotor: [f64; 4]"))?;
    if rotor_vals.len() != 4 {
        return Err(args::bad(
            span,
            "ga_apply_rotor: rotor must have 4 components",
        ));
    }
    let vec_vals = args::rec_f64_list(args, "vector")
        .ok_or_else(|| args::bad(span, "ga_apply_rotor needs vector: [f64; 3]"))?;
    if vec_vals.len() != 3 {
        return Err(args::bad(
            span,
            "ga_apply_rotor: vector must have 3 components",
        ));
    }
    let rotor = solvers::geometric_algebra::Rotor {
        components: [
            rotor_vals[0] as f32,
            rotor_vals[1] as f32,
            rotor_vals[2] as f32,
            rotor_vals[3] as f32,
        ],
    };
    let vector = [vec_vals[0] as f32, vec_vals[1] as f32, vec_vals[2] as f32];
    let result = solvers::geometric_algebra::apply_rotor(&rotor, &vector);
    Ok(args::f64_list_value(vec![
        result[0] as f64,
        result[1] as f64,
        result[2] as f64,
    ]))
}

/// `GeometricAlgebra.translator_from_displacement` — construct a translator.
/// Args: { displacement: [f64] }  (3 components)
pub fn ga_translator_from_displacement(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let disp = args::rec_f64_list(args, "displacement").ok_or_else(|| {
        args::bad(
            span,
            "ga_translator_from_displacement needs displacement: [f64; 3]",
        )
    })?;
    if disp.len() != 3 {
        return Err(args::bad(
            span,
            "ga_translator_from_displacement: displacement must have 3 elements",
        ));
    }
    let displacement = [disp[0] as f32, disp[1] as f32, disp[2] as f32];
    let translator = solvers::geometric_algebra::translator_from_displacement(displacement);
    Ok(args::record([(
        "components",
        args::f64_list_value(translator.components.iter().map(|&c| c as f64)),
    )]))
}

/// `GeometricAlgebra.apply_translator` — translate a vector.
/// Args: { translator: [f64], vector: [f64] }  (translator: 4, vector: 3)
pub fn ga_apply_translator(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let trans_vals = args::rec_f64_list(args, "translator")
        .ok_or_else(|| args::bad(span, "ga_apply_translator needs translator: [f64; 4]"))?;
    if trans_vals.len() != 4 {
        return Err(args::bad(
            span,
            "ga_apply_translator: translator must have 4 components",
        ));
    }
    let vec_vals = args::rec_f64_list(args, "vector")
        .ok_or_else(|| args::bad(span, "ga_apply_translator needs vector: [f64; 3]"))?;
    if vec_vals.len() != 3 {
        return Err(args::bad(
            span,
            "ga_apply_translator: vector must have 3 components",
        ));
    }
    let translator = solvers::geometric_algebra::Translator {
        components: [
            trans_vals[0] as f32,
            trans_vals[1] as f32,
            trans_vals[2] as f32,
            trans_vals[3] as f32,
        ],
    };
    let vector = [vec_vals[0] as f32, vec_vals[1] as f32, vec_vals[2] as f32];
    let result = solvers::geometric_algebra::apply_translator(&translator, &vector);
    Ok(args::f64_list_value(vec![
        result[0] as f64,
        result[1] as f64,
        result[2] as f64,
    ]))
}

/// `GeometricAlgebra.is_simd_available` — check if AVX2 is available for GA kernels.
pub fn ga_is_simd_available(_args: &Value, _span: Span) -> Result<Value, Diagnostic> {
    Ok(Value::Bool(solvers::geometric_algebra::is_simd_available()))
}

fn parse_ga_coeffs(
    v: &Value,
    key: &str,
    fn_name: &str,
    span: Span,
) -> Result<solvers::geometric_algebra::Multivector, Diagnostic> {
    let coeffs_f64 = args::rec_f64_list(v, key)
        .ok_or_else(|| args::bad(span, format!("{fn_name} needs {key}: [f64; 8]")))?;
    if coeffs_f64.len() != 8 {
        return Err(args::bad(
            span,
            format!("{fn_name}: {key} must have 8 coefficients"),
        ));
    }
    let mut coeffs = [0.0f32; 8];
    for (i, &c) in coeffs_f64.iter().enumerate() {
        coeffs[i] = c as f32;
    }
    Ok(solvers::geometric_algebra::Multivector {
        coeffs,
        grade_mask: 0,
    })
}

// ── Integral transforms (IDFT, Z-transform) ─────────────────────────

/// `IntegralTransforms.idft` — inverse discrete Fourier transform.
/// Args: { spectrum: [[f64]] }  (list of [re, im] pairs)
pub fn idft(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let spectrum = parse_cplx_list(args, "spectrum", "idft", span)?;
    let result = solvers::transforms::idft(&spectrum);
    Ok(cplx_list_value(&result))
}

/// `IntegralTransforms.z_transform_finite` — Z-transform of a finite sequence at a complex z.
/// Args: { x: [f64], z: [f64, f64] }  (z = [re, im])
pub fn z_transform_finite(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64_list(args, "x")
        .ok_or_else(|| args::bad(span, "z_transform_finite needs x: [f64]"))?;
    let z_vals = args::rec_f64_list(args, "z")
        .ok_or_else(|| args::bad(span, "z_transform_finite needs z: [re, im]"))?;
    if z_vals.len() != 2 {
        return Err(args::bad(span, "z_transform_finite: z must be [re, im]"));
    }
    let z = (z_vals[0], z_vals[1]);
    match solvers::transforms::z_transform_finite(&x, z) {
        Some(result) => Ok(args::record([
            ("re", Value::F64(result.0)),
            ("im", Value::F64(result.1)),
        ])),
        None => Err(args::bad(span, "z_transform_finite: invalid z (|z| = 0)")),
    }
}

/// `IntegralTransforms.unit_step_z` — Z-transform of the unit step sequence at z.
/// Args: { z: [f64, f64] }
pub fn unit_step_z(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let z_vals = args::rec_f64_list(args, "z")
        .ok_or_else(|| args::bad(span, "unit_step_z needs z: [re, im]"))?;
    if z_vals.len() != 2 {
        return Err(args::bad(span, "unit_step_z: z must be [re, im]"));
    }
    let z = (z_vals[0], z_vals[1]);
    match solvers::transforms::unit_step_z(z) {
        Some(result) => Ok(args::record([
            ("re", Value::F64(result.0)),
            ("im", Value::F64(result.1)),
        ])),
        None => Err(args::bad(span, "unit_step_z: invalid z (|z| <= 1)")),
    }
}

/// `IntegralTransforms.geometric_z` — Z-transform of a^n at z.
/// Args: { a: f64, z: [f64, f64] }
pub fn geometric_z(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_f64(args, "a").ok_or_else(|| args::bad(span, "geometric_z needs a: f64"))?;
    let z_vals = args::rec_f64_list(args, "z")
        .ok_or_else(|| args::bad(span, "geometric_z needs z: [re, im]"))?;
    if z_vals.len() != 2 {
        return Err(args::bad(span, "geometric_z: z must be [re, im]"));
    }
    let z = (z_vals[0], z_vals[1]);
    match solvers::transforms::geometric_z(a, z) {
        Some(result) => Ok(args::record([
            ("re", Value::F64(result.0)),
            ("im", Value::F64(result.1)),
        ])),
        None => Err(args::bad(span, "geometric_z: invalid parameters")),
    }
}

fn parse_cplx_list(
    v: &Value,
    key: &str,
    fn_name: &str,
    span: Span,
) -> Result<Vec<solvers::transforms::Cplx>, Diagnostic> {
    let list_val = args::rec(v, key)
        .ok_or_else(|| args::bad(span, format!("{fn_name} needs {key}: [[f64]]")))?;
    let items = args::list(&list_val)
        .ok_or_else(|| args::bad(span, format!("{fn_name}: {key} must be a list")))?;
    let mut result = Vec::new();
    for item in items {
        let pair = args::f64s(item)
            .ok_or_else(|| args::bad(span, format!("{fn_name}: each element must be [re, im]")))?;
        if pair.len() != 2 {
            return Err(args::bad(
                span,
                format!("{fn_name}: each element must be [re, im]"),
            ));
        }
        result.push((pair[0], pair[1]));
    }
    Ok(result)
}

fn cplx_list_value(items: &[solvers::transforms::Cplx]) -> Value {
    let records: Vec<Value> = items
        .iter()
        .map(|(re, im)| args::record([("re", Value::F64(*re)), ("im", Value::F64(*im))]))
        .collect();
    Value::List(records)
}

// ── Graph optimization & shortest path ──────────────────────────────

/// `Graph.shortest_path` — shortest path across weighted directed graph using Dijkstra.
pub fn graph_shortest_path(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    use qualia_core_db::solvers::graph_opt::hierarchical_path::dijkstra;
    let n = args::rec_u64(args, "nodes")
        .or_else(|| args::rec_u64(args, "n"))
        .ok_or_else(|| args::bad(span, "graph_shortest_path needs `nodes` (node count)"))?
        as usize;
    let source = args::rec_u64(args, "source").unwrap_or(0) as usize;
    let target = args::rec_u64(args, "target").map(|t| t as usize);
    let edges_v = match args {
        Value::Record(r) => r.get("edges"),
        _ => None,
    };
    let mut edges_of = vec![Vec::new(); n];
    if let Some(Value::List(list)) = edges_v {
        for edge in list {
            if let Value::Record(r) = edge {
                let u = r
                    .get("from")
                    .and_then(|v| match v {
                        Value::U64(n) => Some(*n as usize),
                        Value::I64(n) => Some(*n as usize),
                        Value::F64(f) => Some(*f as usize),
                        _ => None,
                    })
                    .unwrap_or(0);
                let v = r
                    .get("to")
                    .and_then(|v| match v {
                        Value::U64(n) => Some(*n as usize),
                        Value::I64(n) => Some(*n as usize),
                        Value::F64(f) => Some(*f as usize),
                        _ => None,
                    })
                    .unwrap_or(0);
                let w = r
                    .get("weight")
                    .and_then(|v| match v {
                        Value::F64(f) => Some(*f),
                        Value::U64(n) => Some(*n as f64),
                        Value::I64(n) => Some(*n as f64),
                        _ => None,
                    })
                    .unwrap_or(1.0);
                if u < n && v < n {
                    edges_of[u].push((v, w));
                }
            }
        }
    }
    let distances = dijkstra(n, &edges_of, source);
    if let Some(target_idx) = target {
        let dist = if target_idx < distances.len() {
            distances[target_idx]
        } else {
            f64::INFINITY
        };
        Ok(args::record([
            ("distance", Value::F64(dist)),
            ("reachable", Value::Bool(dist.is_finite())),
            ("source", Value::U64(source as u64)),
            ("target", Value::U64(target_idx as u64)),
            ("honesty", Value::String("real".into())),
        ]))
    } else {
        let dist_vals = distances
            .into_iter()
            .map(|d| {
                if d.is_finite() {
                    Value::F64(d)
                } else {
                    Value::Null
                }
            })
            .collect();
        Ok(args::record([
            ("distances", Value::List(dist_vals)),
            ("source", Value::U64(source as u64)),
            ("honesty", Value::String("real".into())),
        ]))
    }
}
