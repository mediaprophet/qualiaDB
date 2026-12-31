//! ML evaluation metrics, resampling, bootstrap, permutation testing, multiple testing,
//! and experimental power analysis invoke seams.

use super::super::args;
use qualia_core_db::solvers::learning as ml;
use vibe::{Diagnostic, Span, Value};

/// `MachineLearning.log_loss` — logistic loss (cross-entropy).
/// Args: { probs: [f64], labels: [bool] }
pub fn log_loss(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let probs = args::rec_f64_list(args, "probs")
        .ok_or_else(|| args::bad(span, "MachineLearning.log_loss needs probs"))?;
    let labels = args::rec_bool_list(args, "labels")
        .ok_or_else(|| args::bad(span, "MachineLearning.log_loss needs labels"))?;
    ml::metrics::classification::log_loss(&probs, &labels)
        .map(Value::F64)
        .ok_or_else(|| args::bad(span, "log_loss: invalid input"))
}

/// `MachineLearning.confusion_binary` — binary confusion matrix.
/// Args: { y_true: [bool], y_pred: [bool] }
pub fn confusion_binary(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let y_true = args::rec_bool_list(args, "y_true")
        .ok_or_else(|| args::bad(span, "MachineLearning.confusion_binary needs y_true"))?;
    let y_pred = args::rec_bool_list(args, "y_pred")
        .ok_or_else(|| args::bad(span, "MachineLearning.confusion_binary needs y_pred"))?;
    match ml::metrics::classification::confusion_binary(&y_true, &y_pred) {
        Some(c) => Ok(args::record([
            ("tp", Value::U64(c.tp)),
            ("fp", Value::U64(c.fp)),
            ("tn", Value::U64(c.tn)),
            ("fn", Value::U64(c.fn_)),
        ])),
        None => Err(args::bad(
            span,
            "confusion_binary: mismatched or empty arrays",
        )),
    }
}

/// `MachineLearning.k_fold` — k-fold cross-validation splits.
/// Args: { n: u64, k: u64, shuffle: bool, seed: u64 }
pub fn k_fold(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "MachineLearning.k_fold needs n"))? as usize;
    let k = args::rec_u64(args, "k")
        .ok_or_else(|| args::bad(span, "MachineLearning.k_fold needs k"))? as usize;
    let shuffle = args::rec_bool(args, "shuffle").unwrap_or(true);
    let seed = args::rec_u64(args, "seed").unwrap_or(42);
    let folds = ml::resampling::folds::k_fold(n, k, shuffle, seed);
    let fold_records: Vec<Value> = folds
        .iter()
        .map(|f| {
            args::record([
                (
                    "train",
                    Value::List(f.train.iter().map(|i| Value::U64(*i as u64)).collect()),
                ),
                (
                    "test",
                    Value::List(f.test.iter().map(|i| Value::U64(*i as u64)).collect()),
                ),
            ])
        })
        .collect();
    Ok(args::record([
        ("folds", Value::List(fold_records)),
        ("k", Value::U64(k as u64)),
    ]))
}

/// `MachineLearning.loocv` — leave-one-out cross-validation folds.
/// Args: { n: u64 }
pub fn loocv(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n").ok_or_else(|| args::bad(span, "loocv needs n"))? as usize;
    let folds = ml::resampling::folds::loocv(n);
    let fold_records: Vec<Value> = folds
        .iter()
        .map(|f| {
            args::record([
                (
                    "train",
                    Value::List(f.train.iter().map(|&i| Value::U64(i as u64)).collect()),
                ),
                (
                    "test",
                    Value::List(f.test.iter().map(|&i| Value::U64(i as u64)).collect()),
                ),
            ])
        })
        .collect();
    Ok(args::record([
        ("folds", Value::List(fold_records)),
        ("count", Value::U64(folds.len() as u64)),
    ]))
}

/// `MachineLearning.bootstrap_indices` — bootstrap sample indices.
/// Args: { n: u64, seed: u64 }
pub fn bootstrap_indices(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "MachineLearning.bootstrap_indices needs n"))?
        as usize;
    let seed = args::rec_u64(args, "seed").unwrap_or(42);
    let indices = ml::resampling::bootstrap::bootstrap_indices(n, seed);
    Ok(args::record([
        (
            "indices",
            Value::List(indices.iter().map(|i| Value::U64(*i as u64)).collect()),
        ),
        ("n", Value::U64(indices.len() as u64)),
    ]))
}

fn statistic_fn(name: &str) -> Box<dyn Fn(&[f64]) -> f64> {
    match name {
        "median" => Box::new(|d: &[f64]| {
            let mut s = d.to_vec();
            s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            qualia_specialized_libs::statistics::descriptive::median_sorted(&s).unwrap_or(0.0)
        }),
        "variance" => Box::new(|d: &[f64]| {
            qualia_specialized_libs::statistics::descriptive::variance(d, true).unwrap_or(0.0)
        }),
        _ => Box::new(|d: &[f64]| qualia_specialized_libs::statistics::descriptive::mean(d).unwrap_or(0.0)),
    }
}

/// `MachineLearning.bootstrap_estimate` — bootstrap standard error and bias.
/// Args: { data: [f64], b: u64, seed: u64, statistic: "mean"|"median"|"variance" }
pub fn bootstrap_estimate(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let data = args::rec_f64_list(args, "data")
        .ok_or_else(|| args::bad(span, "bootstrap_estimate needs data"))?;
    let b = args::rec_u64(args, "b").ok_or_else(|| args::bad(span, "bootstrap_estimate needs b"))?
        as usize;
    let seed = args::rec_u64(args, "seed").unwrap_or(0);
    let stat_name = args::rec_str(args, "statistic").unwrap_or("mean");
    let stat = statistic_fn(stat_name);
    match ml::resampling::bootstrap::bootstrap_estimate(&data, b, seed, |d| stat(d)) {
        Some(r) => Ok(args::record([
            ("estimate", Value::F64(r.estimate)),
            ("std_error", Value::F64(r.std_error)),
            ("bias", Value::F64(r.bias)),
        ])),
        None => Err(args::bad(span, "bootstrap_estimate: invalid input")),
    }
}

/// `MachineLearning.bootstrap_ci` — bootstrap confidence interval.
/// Args: { data: [f64], b: u64, alpha: f64, seed: u64, method: "percentile"|"bca", statistic: "mean"|"median"|"variance" }
pub fn bootstrap_ci(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let data = args::rec_f64_list(args, "data")
        .ok_or_else(|| args::bad(span, "bootstrap_ci needs data"))?;
    let b =
        args::rec_u64(args, "b").ok_or_else(|| args::bad(span, "bootstrap_ci needs b"))? as usize;
    let alpha = args::rec_f64(args, "alpha").unwrap_or(0.05);
    let seed = args::rec_u64(args, "seed").unwrap_or(0);
    let method_str = args::rec_str(args, "method").unwrap_or("percentile");
    let method = match method_str {
        "bca" | "Bca" | "BCA" => ml::resampling::bootstrap::CiMethod::Bca,
        _ => ml::resampling::bootstrap::CiMethod::Percentile,
    };
    let stat_name = args::rec_str(args, "statistic").unwrap_or("mean");
    let stat = statistic_fn(stat_name);
    match ml::resampling::bootstrap::bootstrap_ci(&data, b, alpha, seed, method, |d| stat(d)) {
        Some(ci) => Ok(args::record([
            ("lower", Value::F64(ci.lower)),
            ("upper", Value::F64(ci.upper)),
            ("confidence", Value::F64(ci.confidence)),
            ("method", Value::String(format!("{:?}", ci.method))),
        ])),
        None => Err(args::bad(span, "bootstrap_ci: invalid input")),
    }
}

/// `MachineLearning.permutation_test` — two-sample permutation test.
/// Args: { a: [f64], b: [f64], n_perm: u64, seed: u64, statistic: "mean"|"median"|"variance" }
pub fn permutation_test(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a =
        args::rec_f64_list(args, "a").ok_or_else(|| args::bad(span, "permutation_test needs a"))?;
    let b =
        args::rec_f64_list(args, "b").ok_or_else(|| args::bad(span, "permutation_test needs b"))?;
    let n_perm = args::rec_u64(args, "n_perm")
        .ok_or_else(|| args::bad(span, "permutation_test needs n_perm"))? as usize;
    let seed = args::rec_u64(args, "seed").unwrap_or(0);
    let stat_name = args::rec_str(args, "statistic").unwrap_or("mean");
    let stat = statistic_fn(stat_name);
    match ml::resampling::permutation::two_sample_test(&a, &b, n_perm, seed, |d| stat(d)) {
        Some(r) => Ok(args::record([
            ("observed", Value::F64(r.observed)),
            ("p_value", Value::F64(r.p_value)),
            ("n_permutations", Value::U64(r.n_permutations as u64)),
        ])),
        None => Err(args::bad(span, "permutation_test: invalid input")),
    }
}

/// `MachineLearning.bonferroni` — Bonferroni correction.
/// Args: { p: [f64] }
pub fn bonferroni(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let p = args::rec_f64_list(args, "p")
        .ok_or_else(|| args::bad(span, "MachineLearning.bonferroni needs p"))?;
    let adjusted = ml::multiple_testing::bonferroni(&p);
    Ok(Value::List(
        adjusted.iter().map(|v| Value::F64(*v)).collect(),
    ))
}

/// `MachineLearning.holm` — Holm-Bonferroni correction.
/// Args: { p: [f64] }
pub fn holm(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let p = args::rec_f64_list(args, "p")
        .ok_or_else(|| args::bad(span, "MachineLearning.holm needs p"))?;
    let adjusted = ml::multiple_testing::holm(&p);
    Ok(Value::List(
        adjusted.iter().map(|v| Value::F64(*v)).collect(),
    ))
}

/// `MachineLearning.benjamini_hochberg` — BH FDR correction.
/// Args: { p: [f64] }
pub fn benjamini_hochberg(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let p = args::rec_f64_list(args, "p")
        .ok_or_else(|| args::bad(span, "MachineLearning.benjamini_hochberg needs p"))?;
    let adjusted = ml::multiple_testing::benjamini_hochberg(&p);
    Ok(Value::List(
        adjusted.iter().map(|v| Value::F64(*v)).collect(),
    ))
}

/// `MachineLearning.n_rejected` — count rejections at level alpha.
/// Args: { adjusted: [f64], alpha: f64 }
pub fn n_rejected(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let adjusted = args::rec_f64_list(args, "adjusted")
        .ok_or_else(|| args::bad(span, "n_rejected needs adjusted"))?;
    let alpha = args::rec_f64(args, "alpha").unwrap_or(0.05);
    Ok(Value::U64(
        ml::multiple_testing::n_rejected(&adjusted, alpha) as u64,
    ))
}

/// `MachineLearning.ab_test` — two-proportion z-test for A/B testing.
/// Args: { conv_a: u64, n_a: u64, conv_b: u64, n_b: u64, alpha: f64 }
pub fn ab_test(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let conv_a = args::rec_u64(args, "conv_a").unwrap_or(0);
    let n_a = args::rec_u64(args, "n_a").unwrap_or(0);
    let conv_b = args::rec_u64(args, "conv_b").unwrap_or(0);
    let n_b = args::rec_u64(args, "n_b").unwrap_or(0);
    let alpha = args::rec_f64(args, "alpha").unwrap_or(0.05);
    match ml::experiment::ab_test::ab_test(conv_a, n_a, conv_b, n_b, alpha) {
        Some(r) => Ok(args::record([
            ("rate_a", Value::F64(r.rate_a)),
            ("rate_b", Value::F64(r.rate_b)),
            ("difference", Value::F64(r.difference)),
            ("z_statistic", Value::F64(r.z_statistic)),
            ("p_value", Value::F64(r.p_value)),
            ("ci_lower", Value::F64(r.ci.0)),
            ("ci_upper", Value::F64(r.ci.1)),
            ("confidence", Value::F64(r.confidence)),
        ])),
        None => Err(args::bad(span, "ab_test: invalid counts")),
    }
}

/// `MachineLearning.power_two_sample` — statistical power of a two-sample test.
/// Args: { n: u64, d: f64, alpha: f64 }
pub fn power_two_sample(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "MachineLearning.power_two_sample needs n"))?
        as usize;
    let d = args::rec_f64(args, "d")
        .ok_or_else(|| args::bad(span, "MachineLearning.power_two_sample needs d"))?;
    let alpha = args::rec_f64(args, "alpha").unwrap_or(0.05);
    ml::experiment::power::power_two_sample(n, d, alpha)
        .map(Value::F64)
        .ok_or_else(|| args::bad(span, "power_two_sample: invalid parameters"))
}

/// `MachineLearning.required_sample_size` — required n for a two-sample test.
/// Args: { d: f64, alpha: f64, power: f64 }
pub fn required_sample_size(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let d = args::rec_f64(args, "d")
        .ok_or_else(|| args::bad(span, "MachineLearning.required_sample_size needs d"))?;
    let alpha = args::rec_f64(args, "alpha").unwrap_or(0.05);
    let power = args::rec_f64(args, "power").unwrap_or(0.8);
    ml::experiment::power::required_sample_size_two_sample(d, alpha, power)
        .map(|n| Value::U64(n as u64))
        .ok_or_else(|| args::bad(span, "required_sample_size: invalid parameters"))
}

/// `MachineLearning.required_sample_size_two_proportion` — sample size for
/// two-proportion test.
/// Args: { p1: f64, p2: f64, alpha: f64, power: f64 }
pub fn required_sample_size_two_proportion(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let p1 = args::rec_f64(args, "p1")
        .ok_or_else(|| args::bad(span, "required_sample_size_two_proportion needs p1"))?;
    let p2 = args::rec_f64(args, "p2")
        .ok_or_else(|| args::bad(span, "required_sample_size_two_proportion needs p2"))?;
    let alpha = args::rec_f64(args, "alpha").unwrap_or(0.05);
    let power = args::rec_f64(args, "power").unwrap_or(0.8);
    match ml::experiment::power::required_sample_size_two_proportion(p1, p2, alpha, power) {
        Some(n) => Ok(Value::U64(n as u64)),
        None => Err(args::bad(
            span,
            "required_sample_size_two_proportion: invalid inputs",
        )),
    }
}
