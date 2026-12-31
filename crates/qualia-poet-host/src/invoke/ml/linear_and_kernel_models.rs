//! ML linear, GLM, discriminant, SVM, PCR, and polynomial regression model fitters.

use super::super::args;
use qualia_core_db::solvers::learning as ml;
use vibe::{Diagnostic, Span, Value};

/// Parse a row-major `n × p` matrix from a VibeScript list-of-lists.
pub(super) fn parse_matrix(v: &Value, key: &str) -> Option<(Vec<f64>, usize, usize)> {
    let list_val = args::rec(v, key)?;
    let rows = args::list(&list_val)?;
    let n = rows.len();
    if n == 0 {
        return None;
    }
    let p = args::f64s(&rows[0])?.len();
    if p == 0 {
        return None;
    }
    let mut data = Vec::with_capacity(n * p);
    for row in rows {
        let cells = args::f64s(row)?;
        if cells.len() != p {
            return None;
        }
        data.extend(cells);
    }
    Some((data, n, p))
}

/// `MachineLearning.ridge_fit` — ridge regression with L2 penalty.
/// Args: { x: [[f64]], y: [f64], lambda: f64 }
pub fn ridge_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "ridge_fit needs x: [[f64]]"))?;
    let y = args::rec_f64_list(args, "y").ok_or_else(|| args::bad(span, "ridge_fit needs y"))?;
    let lambda = args::rec_f64(args, "lambda").unwrap_or(1.0);
    match ml::regression::ridge::fit(&x, &y, n, p, lambda) {
        Ok(model) => Ok(args::record([
            ("coefficients", args::f64_list_value(model.coefficients)),
            ("intercept", Value::F64(model.intercept)),
            ("lambda", Value::F64(model.lambda)),
        ])),
        Err(e) => Err(args::bad(span, format!("ridge_fit: {e:?}"))),
    }
}

/// `MachineLearning.lasso_fit` — lasso regression with L1 penalty.
/// Args: { x: [[f64]], y: [f64], lambda: f64, max_iter: u64, tol: f64 }
pub fn lasso_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "lasso_fit needs x: [[f64]]"))?;
    let y = args::rec_f64_list(args, "y").ok_or_else(|| args::bad(span, "lasso_fit needs y"))?;
    let lambda = args::rec_f64(args, "lambda").unwrap_or(1.0);
    let max_iter = args::rec_u64(args, "max_iter").unwrap_or(100) as usize;
    let tol = args::rec_f64(args, "tol").unwrap_or(1e-6);
    match ml::regression::lasso::fit(&x, &y, n, p, lambda, max_iter, tol) {
        Ok(model) => Ok(args::record([
            ("coefficients", args::f64_list_value(model.coefficients)),
            ("intercept", Value::F64(model.intercept)),
            ("lambda", Value::F64(model.lambda)),
            ("n_iter", Value::U64(model.n_iter as u64)),
            ("converged", Value::Bool(model.converged)),
        ])),
        Err(e) => Err(args::bad(span, format!("lasso_fit: {e:?}"))),
    }
}

/// `MachineLearning.pls_fit` — PLS1 regression by NIPALS.
/// Args: { x: [[f64]], y: [f64], n_components: u64 }
pub fn pls_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "pls_fit needs x: [[f64]]"))?;
    let y = args::rec_f64_list(args, "y").ok_or_else(|| args::bad(span, "pls_fit needs y"))?;
    let n_components = args::rec_u64(args, "n_components").unwrap_or(p as u64) as usize;
    match ml::regression::pls::fit(&x, &y, n, p, n_components) {
        Ok(model) => Ok(args::record([
            ("coefficients", args::f64_list_value(model.coefficients)),
            ("intercept", Value::F64(model.intercept)),
            ("n_components", Value::U64(model.n_components as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("pls_fit: {e:?}"))),
    }
}

/// `MachineLearning.pcr_fit` — principal component regression.
/// Args: { x: [[f64]], y: [f64], n_components: u64 }
pub fn pcr_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "pcr_fit needs x: [[f64]]"))?;
    let y = args::rec_f64_list(args, "y").ok_or_else(|| args::bad(span, "pcr_fit needs y"))?;
    let n_components = args::rec_u64(args, "n_components").unwrap_or(p as u64) as usize;
    match ml::regression::pcr::PcrModel::fit(&x, &y, n, p, n_components) {
        Ok(model) => {
            let preds = model.predict(&x, n);
            Ok(args::record([
                ("n_components", Value::U64(n_components as u64)),
                ("n", Value::U64(n as u64)),
                ("p", Value::U64(p as u64)),
                ("predictions", args::f64_list_value(preds)),
            ]))
        }
        Err(e) => Err(args::bad(span, format!("pcr_fit: {e:?}"))),
    }
}

/// `MachineLearning.polynomial_regression` — degree-d polynomial fit.
/// Args: { x: [f64], y: [f64], n: u64, degree: u64 }
pub fn polynomial_regression(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64_list(args, "x")
        .ok_or_else(|| args::bad(span, "polynomial_regression needs x"))?;
    let y = args::rec_f64_list(args, "y")
        .ok_or_else(|| args::bad(span, "polynomial_regression needs y"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "polynomial_regression needs n"))? as usize;
    let degree = args::rec_u64(args, "degree")
        .ok_or_else(|| args::bad(span, "polynomial_regression needs degree"))?
        as usize;
    match ml::splines::polynomial_regression(&x, &y, n, degree) {
        Ok(spline) => Ok(args::record([
            ("degree", Value::U64(spline.degree as u64)),
            ("knots", args::f64_list_value(spline.knots.clone())),
            (
                "coefficients",
                args::f64_list_value(spline.coefficients.clone()),
            ),
        ])),
        Err(e) => Err(args::bad(span, format!("polynomial_regression: {e:?}"))),
    }
}

/// `MachineLearning.logistic_fit` — logistic regression (Bernoulli GLM).
/// Args: { x: [[f64]], y: [f64], intercept: bool }
pub fn logistic_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "logistic_fit needs x: [[f64]]"))?;
    let y = args::rec_f64_list(args, "y").ok_or_else(|| args::bad(span, "logistic_fit needs y"))?;
    let intercept = args::rec_bool(args, "intercept").unwrap_or(true);
    match ml::glm::fit_logistic(&x, &y, n, p, intercept) {
        Ok(model) => Ok(args::record([
            ("coefficients", args::f64_list_value(model.coefficients)),
            ("std_errors", args::f64_list_value(model.std_errors)),
            ("z_values", args::f64_list_value(model.z_values)),
            ("p_values", args::f64_list_value(model.p_values)),
            ("deviance", Value::F64(model.deviance)),
            ("n_iter", Value::U64(model.n_iter as u64)),
            ("converged", Value::Bool(model.converged)),
        ])),
        Err(e) => Err(args::bad(span, format!("logistic_fit: {e:?}"))),
    }
}

/// `MachineLearning.poisson_fit` — Poisson regression (count GLM).
/// Args: { x: [[f64]], y: [f64], intercept: bool }
pub fn poisson_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "poisson_fit needs x: [[f64]]"))?;
    let y = args::rec_f64_list(args, "y").ok_or_else(|| args::bad(span, "poisson_fit needs y"))?;
    let intercept = args::rec_bool(args, "intercept").unwrap_or(true);
    match ml::glm::fit_poisson(&x, &y, n, p, intercept) {
        Ok(model) => Ok(args::record([
            ("coefficients", args::f64_list_value(model.coefficients)),
            ("std_errors", args::f64_list_value(model.std_errors)),
            ("z_values", args::f64_list_value(model.z_values)),
            ("p_values", args::f64_list_value(model.p_values)),
            ("deviance", Value::F64(model.deviance)),
            ("n_iter", Value::U64(model.n_iter as u64)),
            ("converged", Value::Bool(model.converged)),
        ])),
        Err(e) => Err(args::bad(span, format!("poisson_fit: {e:?}"))),
    }
}

/// `MachineLearning.multinomial_logistic_fit` — softmax regression.
/// Args: { x: [[f64]], y: [u64], intercept: bool, lr: f64, l2: f64, max_iter: u64 }
pub fn multinomial_logistic_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) = parse_matrix(args, "x")
        .ok_or_else(|| args::bad(span, "multinomial_logistic_fit needs x: [[f64]]"))?;
    let y_u64 = args::rec_u64_list(args, "y")
        .ok_or_else(|| args::bad(span, "multinomial_logistic_fit needs y"))?;
    let y: Vec<usize> = y_u64.iter().map(|&v| v as usize).collect();
    let intercept = args::rec_bool(args, "intercept").unwrap_or(true);
    let lr = args::rec_f64(args, "lr").unwrap_or(0.1);
    let l2 = args::rec_f64(args, "l2").unwrap_or(0.0);
    let max_iter = args::rec_u64(args, "max_iter").unwrap_or(200) as usize;
    match ml::glm::multinomial::MultinomialLogistic::fit(&x, &y, n, p, intercept, lr, l2, max_iter)
    {
        Ok(model) => {
            let preds: Vec<usize> = (0..n)
                .map(|i| model.predict_row(&x[i * p..(i + 1) * p]))
                .collect();
            Ok(args::record([
                (
                    "classes",
                    Value::List(
                        model
                            .classes
                            .iter()
                            .map(|&c| Value::U64(c as u64))
                            .collect(),
                    ),
                ),
                ("n", Value::U64(n as u64)),
                ("p", Value::U64(p as u64)),
                (
                    "predictions",
                    Value::List(preds.iter().map(|&p| Value::U64(p as u64)).collect()),
                ),
            ]))
        }
        Err(e) => Err(args::bad(span, format!("multinomial_logistic_fit: {e:?}"))),
    }
}

/// `MachineLearning.svm_fit` — soft-margin SVM by simplified SMO.
/// Args: { x: [[f64]], y: [bool], c: f64, kernel: "linear"|"rbf", gamma: f64, max_passes: u64, tol: f64 }
pub fn svm_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "svm_fit needs x: [[f64]]"))?;
    let y = args::rec_bool_list(args, "y").ok_or_else(|| args::bad(span, "svm_fit needs y"))?;
    let c = args::rec_f64(args, "c").unwrap_or(1.0);
    let kernel_str = args::rec_str(args, "kernel").unwrap_or("linear");
    let gamma = args::rec_f64(args, "gamma").unwrap_or(0.5);
    let kernel = match kernel_str {
        "rbf" | "Rbf" | "RBF" => ml::classification::svm::Kernel::Rbf { gamma },
        _ => ml::classification::svm::Kernel::Linear,
    };
    let max_passes = args::rec_u64(args, "max_passes").unwrap_or(5) as usize;
    let tol = args::rec_f64(args, "tol").unwrap_or(1e-3);
    match ml::classification::svm::fit(&x, &y, n, p, c, kernel, max_passes, tol) {
        Ok(_model) => Ok(args::record([
            ("fitted", Value::Bool(true)),
            ("n", Value::U64(n as u64)),
            ("p", Value::U64(p as u64)),
            ("kernel", Value::String(kernel_str.to_string())),
        ])),
        Err(e) => Err(args::bad(span, format!("svm_fit: {e:?}"))),
    }
}

/// `MachineLearning.svm_multiclass_fit` — one-vs-rest multiclass SVM.
/// Args: { x: [[f64]], y: [u64], c: f64, kernel: "linear"|"rbf", gamma: f64, max_passes: u64, tol: f64 }
pub fn svm_multiclass_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) = parse_matrix(args, "x")
        .ok_or_else(|| args::bad(span, "svm_multiclass_fit needs x: [[f64]]"))?;
    let y_u64 = args::rec_u64_list(args, "y")
        .ok_or_else(|| args::bad(span, "svm_multiclass_fit needs y"))?;
    let y: Vec<usize> = y_u64.iter().map(|&v| v as usize).collect();
    let c = args::rec_f64(args, "c").unwrap_or(1.0);
    let kernel_str = args::rec_str(args, "kernel").unwrap_or("linear");
    let gamma = args::rec_f64(args, "gamma").unwrap_or(0.5);
    let kernel = match kernel_str {
        "rbf" | "Rbf" | "RBF" => ml::classification::svm::Kernel::Rbf { gamma },
        _ => ml::classification::svm::Kernel::Linear,
    };
    let max_passes = args::rec_u64(args, "max_passes").unwrap_or(5) as usize;
    let tol = args::rec_f64(args, "tol").unwrap_or(1e-3);
    match ml::classification::svm_multiclass::MulticlassSvm::fit_one_vs_rest(
        &x, &y, n, p, c, kernel, max_passes, tol,
    ) {
        Ok(model) => {
            let preds = model.predict(&x, n);
            Ok(args::record([
                ("n", Value::U64(n as u64)),
                ("p", Value::U64(p as u64)),
                ("kernel", Value::String(kernel_str.to_string())),
                (
                    "predictions",
                    Value::List(preds.iter().map(|&p| Value::U64(p as u64)).collect()),
                ),
            ]))
        }
        Err(e) => Err(args::bad(span, format!("svm_multiclass_fit: {e:?}"))),
    }
}

/// `MachineLearning.lda_fit` — Linear Discriminant Analysis classifier.
/// Args: { x: [[f64]], y: [u64] }
pub fn lda_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "lda_fit needs x: [[f64]]"))?;
    let y_u64 = args::rec_u64_list(args, "y").ok_or_else(|| args::bad(span, "lda_fit needs y"))?;
    let y: Vec<usize> = y_u64.iter().map(|&v| v as usize).collect();
    match ml::classification::discriminant::LdaModel::fit(&x, &y, n, p) {
        Ok(model) => {
            let preds = model.predict(&x, n);
            Ok(args::record([
                (
                    "classes",
                    Value::List(
                        model
                            .classes
                            .iter()
                            .map(|&c| Value::U64(c as u64))
                            .collect(),
                    ),
                ),
                ("n", Value::U64(n as u64)),
                ("p", Value::U64(p as u64)),
                (
                    "predictions",
                    Value::List(preds.iter().map(|&p| Value::U64(p as u64)).collect()),
                ),
            ]))
        }
        Err(e) => Err(args::bad(span, format!("lda_fit: {e:?}"))),
    }
}

/// `MachineLearning.qda_fit` — Quadratic Discriminant Analysis classifier.
/// Args: { x: [[f64]], y: [u64] }
pub fn qda_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "qda_fit needs x: [[f64]]"))?;
    let y_u64 = args::rec_u64_list(args, "y").ok_or_else(|| args::bad(span, "qda_fit needs y"))?;
    let y: Vec<usize> = y_u64.iter().map(|&v| v as usize).collect();
    match ml::classification::discriminant::QdaModel::fit(&x, &y, n, p) {
        Ok(model) => {
            let preds = model.predict(&x, n);
            Ok(args::record([
                (
                    "classes",
                    Value::List(
                        model
                            .classes
                            .iter()
                            .map(|&c| Value::U64(c as u64))
                            .collect(),
                    ),
                ),
                ("n", Value::U64(n as u64)),
                ("p", Value::U64(p as u64)),
                (
                    "predictions",
                    Value::List(preds.iter().map(|&p| Value::U64(p as u64)).collect()),
                ),
            ]))
        }
        Err(e) => Err(args::bad(span, format!("qda_fit: {e:?}"))),
    }
}
