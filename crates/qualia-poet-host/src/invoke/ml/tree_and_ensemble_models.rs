//! Decision trees, random forests, gradient boosting, BART, and k-NN model fitters.

use super::super::args;
use super::linear_and_kernel_models::parse_matrix;
use qualia_core_db::solvers::learning as ml;
use vibe::{Diagnostic, Span, Value};

/// `MachineLearning.decision_tree_fit_regressor` — fit a regression tree.
/// Args: { x: [[f64]], y: [f64], max_depth: u64, min_samples_split: u64, min_samples_leaf: u64, seed: u64 }
pub fn decision_tree_fit_regressor(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) = parse_matrix(args, "x")
        .ok_or_else(|| args::bad(span, "decision_tree_fit_regressor needs x: [[f64]]"))?;
    let y = args::rec_f64_list(args, "y")
        .ok_or_else(|| args::bad(span, "decision_tree_fit_regressor needs y"))?;
    let params = ml::trees::decision_tree::TreeParams {
        max_depth: args::rec_u64(args, "max_depth").unwrap_or(8) as usize,
        min_samples_split: args::rec_u64(args, "min_samples_split").unwrap_or(2) as usize,
        min_samples_leaf: args::rec_u64(args, "min_samples_leaf").unwrap_or(1) as usize,
        max_features: None,
        seed: args::rec_u64(args, "seed").unwrap_or(0),
    };
    match ml::trees::decision_tree::DecisionTree::fit_regressor(&x, &y, n, p, params) {
        Ok(tree) => {
            let preds = tree.predict(&x, n);
            Ok(args::record([
                ("fitted", Value::Bool(true)),
                ("n", Value::U64(n as u64)),
                ("p", Value::U64(p as u64)),
                ("predictions", args::f64_list_value(preds)),
            ]))
        }
        Err(e) => Err(args::bad(
            span,
            format!("decision_tree_fit_regressor: {e:?}"),
        )),
    }
}

/// `MachineLearning.decision_tree_fit_classifier` — fit a classification tree.
/// Args: { x: [[f64]], y: [u64], max_depth: u64, min_samples_split: u64, min_samples_leaf: u64, seed: u64 }
pub fn decision_tree_fit_classifier(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) = parse_matrix(args, "x")
        .ok_or_else(|| args::bad(span, "decision_tree_fit_classifier needs x: [[f64]]"))?;
    let y_u64 = args::rec_u64_list(args, "y")
        .ok_or_else(|| args::bad(span, "decision_tree_fit_classifier needs y"))?;
    let y: Vec<usize> = y_u64.iter().map(|&v| v as usize).collect();
    let params = ml::trees::decision_tree::TreeParams {
        max_depth: args::rec_u64(args, "max_depth").unwrap_or(8) as usize,
        min_samples_split: args::rec_u64(args, "min_samples_split").unwrap_or(2) as usize,
        min_samples_leaf: args::rec_u64(args, "min_samples_leaf").unwrap_or(1) as usize,
        max_features: None,
        seed: args::rec_u64(args, "seed").unwrap_or(0),
    };
    match ml::trees::decision_tree::DecisionTree::fit_classifier(&x, &y, n, p, params) {
        Ok(tree) => {
            let preds: Vec<usize> = (0..n)
                .map(|i| tree.predict_class(&x[i * p..(i + 1) * p]))
                .collect();
            Ok(args::record([
                ("fitted", Value::Bool(true)),
                ("n", Value::U64(n as u64)),
                ("p", Value::U64(p as u64)),
                (
                    "predictions",
                    Value::List(preds.iter().map(|&p| Value::U64(p as u64)).collect()),
                ),
            ]))
        }
        Err(e) => Err(args::bad(
            span,
            format!("decision_tree_fit_classifier: {e:?}"),
        )),
    }
}

/// `MachineLearning.random_forest_fit_regressor` — regression random forest.
/// Args: { x: [[f64]], y: [f64], n_trees: u64, max_depth: u64, min_samples_split: u64, min_samples_leaf: u64, seed: u64 }
pub fn random_forest_fit_regressor(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) = parse_matrix(args, "x")
        .ok_or_else(|| args::bad(span, "random_forest_fit_regressor needs x: [[f64]]"))?;
    let y = args::rec_f64_list(args, "y")
        .ok_or_else(|| args::bad(span, "random_forest_fit_regressor needs y"))?;
    let n_trees = args::rec_u64(args, "n_trees").unwrap_or(10) as usize;
    let params = ml::trees::decision_tree::TreeParams {
        max_depth: args::rec_u64(args, "max_depth").unwrap_or(8) as usize,
        min_samples_split: args::rec_u64(args, "min_samples_split").unwrap_or(2) as usize,
        min_samples_leaf: args::rec_u64(args, "min_samples_leaf").unwrap_or(1) as usize,
        max_features: None,
        seed: args::rec_u64(args, "seed").unwrap_or(0),
    };
    let seed = args::rec_u64(args, "seed").unwrap_or(0);
    match ml::trees::random_forest::RandomForest::fit_regressor(&x, &y, n, p, n_trees, params, seed)
    {
        Ok(model) => {
            let preds = model.predict(&x, n);
            Ok(args::record([
                ("n_trees", Value::U64(model.n_trees() as u64)),
                ("n", Value::U64(n as u64)),
                ("p", Value::U64(p as u64)),
                ("predictions", args::f64_list_value(preds)),
            ]))
        }
        Err(e) => Err(args::bad(
            span,
            format!("random_forest_fit_regressor: {e:?}"),
        )),
    }
}

/// `MachineLearning.random_forest_fit_classifier` — classification random forest.
/// Args: { x: [[f64]], y: [u64], n_trees: u64, max_depth: u64, min_samples_split: u64, min_samples_leaf: u64, seed: u64 }
pub fn random_forest_fit_classifier(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) = parse_matrix(args, "x")
        .ok_or_else(|| args::bad(span, "random_forest_fit_classifier needs x: [[f64]]"))?;
    let y_u64 = args::rec_u64_list(args, "y")
        .ok_or_else(|| args::bad(span, "random_forest_fit_classifier needs y"))?;
    let y: Vec<usize> = y_u64.iter().map(|&v| v as usize).collect();
    let n_trees = args::rec_u64(args, "n_trees").unwrap_or(10) as usize;
    let params = ml::trees::decision_tree::TreeParams {
        max_depth: args::rec_u64(args, "max_depth").unwrap_or(8) as usize,
        min_samples_split: args::rec_u64(args, "min_samples_split").unwrap_or(2) as usize,
        min_samples_leaf: args::rec_u64(args, "min_samples_leaf").unwrap_or(1) as usize,
        max_features: None,
        seed: args::rec_u64(args, "seed").unwrap_or(0),
    };
    let seed = args::rec_u64(args, "seed").unwrap_or(0);
    match ml::trees::random_forest::RandomForest::fit_classifier(
        &x, &y, n, p, n_trees, params, seed,
    ) {
        Ok(model) => {
            let preds: Vec<usize> = (0..n)
                .map(|i| model.predict_class(&x[i * p..(i + 1) * p]))
                .collect();
            Ok(args::record([
                ("n_trees", Value::U64(model.n_trees() as u64)),
                ("n", Value::U64(n as u64)),
                ("p", Value::U64(p as u64)),
                (
                    "predictions",
                    Value::List(preds.iter().map(|&p| Value::U64(p as u64)).collect()),
                ),
            ]))
        }
        Err(e) => Err(args::bad(
            span,
            format!("random_forest_fit_classifier: {e:?}"),
        )),
    }
}

/// `MachineLearning.gradient_boosting_fit_regressor` — stage-wise tree boosting.
/// Args: { x: [[f64]], y: [f64], n_estimators: u64, learning_rate: f64, max_depth: u64, min_samples_split: u64, min_samples_leaf: u64, seed: u64 }
pub fn gradient_boosting_fit_regressor(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) = parse_matrix(args, "x")
        .ok_or_else(|| args::bad(span, "gradient_boosting_fit_regressor needs x: [[f64]]"))?;
    let y = args::rec_f64_list(args, "y")
        .ok_or_else(|| args::bad(span, "gradient_boosting_fit_regressor needs y"))?;
    let n_estimators = args::rec_u64(args, "n_estimators").unwrap_or(50) as usize;
    let learning_rate = args::rec_f64(args, "learning_rate").unwrap_or(0.1);
    let params = ml::trees::decision_tree::TreeParams {
        max_depth: args::rec_u64(args, "max_depth").unwrap_or(3) as usize,
        min_samples_split: args::rec_u64(args, "min_samples_split").unwrap_or(2) as usize,
        min_samples_leaf: args::rec_u64(args, "min_samples_leaf").unwrap_or(1) as usize,
        max_features: None,
        seed: args::rec_u64(args, "seed").unwrap_or(0),
    };
    match ml::trees::boosting::GradientBoosting::fit_regressor(
        &x,
        &y,
        n,
        p,
        n_estimators,
        learning_rate,
        params,
    ) {
        Ok(model) => {
            let preds = model.predict(&x, n);
            Ok(args::record([
                ("n_estimators", Value::U64(model.n_estimators() as u64)),
                ("n", Value::U64(n as u64)),
                ("p", Value::U64(p as u64)),
                ("predictions", args::f64_list_value(preds)),
            ]))
        }
        Err(e) => Err(args::bad(
            span,
            format!("gradient_boosting_fit_regressor: {e:?}"),
        )),
    }
}

/// `MachineLearning.bart_fit` — Bayesian additive regression trees.
/// Args: { x: [[f64]], y: [f64], m: u64, n_iter: u64, burn_in: u64, k: f64, seed: u64 }
pub fn bart_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "bart_fit needs x: [[f64]]"))?;
    let y = args::rec_f64_list(args, "y").ok_or_else(|| args::bad(span, "bart_fit needs y"))?;
    let m = args::rec_u64(args, "m").unwrap_or(20) as usize;
    let n_iter = args::rec_u64(args, "n_iter").unwrap_or(100) as usize;
    let burn_in = args::rec_u64(args, "burn_in").unwrap_or(20) as usize;
    let k = args::rec_f64(args, "k").unwrap_or(2.0);
    let seed = args::rec_u64(args, "seed").unwrap_or(0);
    match ml::trees::bart::Bart::fit(&x, &y, n, p, m, n_iter, burn_in, k, seed) {
        Ok(model) => {
            let preds = model.predict(&x, n);
            Ok(args::record([
                ("n", Value::U64(n as u64)),
                ("p", Value::U64(p as u64)),
                ("m", Value::U64(m as u64)),
                ("n_iter", Value::U64(n_iter as u64)),
                ("burn_in", Value::U64(burn_in as u64)),
                ("predictions", args::f64_list_value(preds)),
            ]))
        }
        Err(e) => Err(args::bad(span, format!("bart_fit: {e:?}"))),
    }
}

/// `MachineLearning.knn_fit` — k-nearest-neighbours classifier.
/// Args: { x: [[f64]], y: [u64], k: u64 }
pub fn knn_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "knn_fit needs x: [[f64]]"))?;
    let y_u64 = args::rec_u64_list(args, "y").ok_or_else(|| args::bad(span, "knn_fit needs y"))?;
    let y: Vec<usize> = y_u64.iter().map(|&v| v as usize).collect();
    let k = args::rec_u64(args, "k").ok_or_else(|| args::bad(span, "knn_fit needs k"))? as usize;
    match ml::classification::knn::KnnClassifier::fit(&x, &y, n, p, k) {
        Ok(model) => {
            let preds = model.predict(&x, n);
            Ok(args::record([
                ("n", Value::U64(n as u64)),
                ("p", Value::U64(p as u64)),
                ("k", Value::U64(k as u64)),
                (
                    "predictions",
                    Value::List(preds.iter().map(|&p| Value::U64(p as u64)).collect()),
                ),
            ]))
        }
        Err(e) => Err(args::bad(span, format!("knn_fit: {e:?}"))),
    }
}
