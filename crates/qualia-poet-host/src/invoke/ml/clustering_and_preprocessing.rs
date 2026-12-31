//! Clustering, dimensionality reduction, and preprocessing fitters
//! (`kmeans_fit`, `gmm_fit`, `hierarchical_fit`, `hierarchical_labels`,
//! `som_train`, `pca`, `standard_scaler_fit_transform`).

use super::super::args;
use super::linear_and_kernel_models::parse_matrix;
use qualia_core_db::solvers::learning as ml;
use vibe::{Diagnostic, Span, Value};

/// `MachineLearning.kmeans_fit` — k-means clustering with k-means++ seeding.
/// Args: { x: [[f64]], k: u64, max_iter: u64, seed: u64 }
pub fn kmeans_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "kmeans_fit needs x: [[f64]]"))?;
    let k = args::rec_u64(args, "k").ok_or_else(|| args::bad(span, "kmeans_fit needs k"))? as usize;
    let max_iter = args::rec_u64(args, "max_iter").unwrap_or(100) as usize;
    let seed = args::rec_u64(args, "seed").unwrap_or(0);
    match ml::clustering::kmeans::fit(&x, n, p, k, max_iter, seed) {
        Ok(model) => Ok(args::record([
            ("centroids", args::f64_list_value(model.centroids)),
            (
                "labels",
                Value::List(model.labels.iter().map(|&l| Value::U64(l as u64)).collect()),
            ),
            ("inertia", Value::F64(model.inertia)),
            ("k", Value::U64(model.k as u64)),
            ("n_iter", Value::U64(model.n_iter as u64)),
            ("converged", Value::Bool(model.converged)),
        ])),
        Err(e) => Err(args::bad(span, format!("kmeans_fit: {e:?}"))),
    }
}

/// `MachineLearning.gmm_fit` — diagonal-covariance Gaussian mixture by EM.
/// Args: { x: [[f64]], k: u64, max_iter: u64, tol: f64, seed: u64 }
pub fn gmm_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "gmm_fit needs x: [[f64]]"))?;
    let k = args::rec_u64(args, "k").ok_or_else(|| args::bad(span, "gmm_fit needs k"))? as usize;
    let max_iter = args::rec_u64(args, "max_iter").unwrap_or(100) as usize;
    let tol = args::rec_f64(args, "tol").unwrap_or(1e-6);
    let seed = args::rec_u64(args, "seed").unwrap_or(0);
    match ml::clustering::gmm::fit(&x, n, p, k, max_iter, tol, seed) {
        Ok(model) => Ok(args::record([
            ("weights", args::f64_list_value(model.weights)),
            ("means", args::f64_list_value(model.means)),
            ("variances", args::f64_list_value(model.variances)),
            (
                "labels",
                Value::List(model.labels.iter().map(|&l| Value::U64(l as u64)).collect()),
            ),
            ("log_likelihood", Value::F64(model.log_likelihood)),
            ("n_iter", Value::U64(model.n_iter as u64)),
            ("converged", Value::Bool(model.converged)),
        ])),
        Err(e) => Err(args::bad(span, format!("gmm_fit: {e:?}"))),
    }
}

/// `MachineLearning.hierarchical_fit` — agglomerative hierarchical clustering.
/// Args: { x: [[f64]], linkage: "single"|"complete"|"average" }
pub fn hierarchical_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) = parse_matrix(args, "x")
        .ok_or_else(|| args::bad(span, "hierarchical_fit needs x: [[f64]]"))?;
    let linkage_str = args::rec_str(args, "linkage").unwrap_or("complete");
    let linkage = match linkage_str {
        "single" | "Single" => ml::clustering::hierarchical::Linkage::Single,
        "average" | "Average" => ml::clustering::hierarchical::Linkage::Average,
        _ => ml::clustering::hierarchical::Linkage::Complete,
    };
    match ml::clustering::hierarchical::Hierarchical::fit(&x, n, p, linkage) {
        Ok(model) => Ok(args::record([
            ("n", Value::U64(n as u64)),
            ("p", Value::U64(p as u64)),
            ("linkage", Value::String(linkage_str.to_string())),
            ("n_merges", Value::U64(model.n_merges() as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("hierarchical_fit: {e:?}"))),
    }
}

/// `MachineLearning.hierarchical_labels` — cut a dendrogram into k clusters.
/// Args: { x: [[f64]], linkage: "...", k: u64 }
pub fn hierarchical_labels(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) = parse_matrix(args, "x")
        .ok_or_else(|| args::bad(span, "hierarchical_labels needs x: [[f64]]"))?;
    let linkage_str = args::rec_str(args, "linkage").unwrap_or("complete");
    let linkage = match linkage_str {
        "single" | "Single" => ml::clustering::hierarchical::Linkage::Single,
        "average" | "Average" => ml::clustering::hierarchical::Linkage::Average,
        _ => ml::clustering::hierarchical::Linkage::Complete,
    };
    let k = args::rec_u64(args, "k")
        .ok_or_else(|| args::bad(span, "hierarchical_labels needs k"))? as usize;
    match ml::clustering::hierarchical::Hierarchical::fit(&x, n, p, linkage) {
        Ok(model) => {
            let labels = model.labels(k);
            Ok(args::record([
                ("k", Value::U64(k as u64)),
                (
                    "labels",
                    Value::List(labels.iter().map(|&l| Value::U64(l as u64)).collect()),
                ),
            ]))
        }
        Err(e) => Err(args::bad(span, format!("hierarchical_labels: {e:?}"))),
    }
}

/// `MachineLearning.som_train` — self-organizing map training.
/// Args: { data: [[f64]], grid_w: u64, grid_h: u64, epochs: u64, lr0: f64, sigma0: f64, seed: u64 }
pub fn som_train(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (data, n, dim) = parse_matrix(args, "data")
        .ok_or_else(|| args::bad(span, "som_train needs data: [[f64]]"))?;
    let grid_w = args::rec_u64(args, "grid_w").unwrap_or(5) as usize;
    let grid_h = args::rec_u64(args, "grid_h").unwrap_or(5) as usize;
    let epochs = args::rec_u64(args, "epochs").unwrap_or(100) as usize;
    let lr0 = args::rec_f64(args, "lr0").unwrap_or(0.1);
    let sigma0 = args::rec_f64(args, "sigma0").unwrap_or(1.0);
    let seed = args::rec_u64(args, "seed").unwrap_or(0);
    match ml::dimensionality::som::Som::train(
        &data, n, dim, grid_w, grid_h, epochs, lr0, sigma0, seed,
    ) {
        Ok(som) => Ok(args::record([
            ("grid_w", Value::U64(som.grid_w as u64)),
            ("grid_h", Value::U64(som.grid_h as u64)),
            ("dim", Value::U64(som.dim as u64)),
            ("n", Value::U64(n as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("som_train: {e:?}"))),
    }
}

/// `MachineLearning.pca` — principal component analysis.
/// Args: { data: [f64] (row-major n×p), n: u64, p: u64 }
pub fn pca(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let data = args::rec_f64_list(args, "data")
        .ok_or_else(|| args::bad(span, "MachineLearning.pca needs data"))?;
    let n = args::rec_u64(args, "n")
        .ok_or_else(|| args::bad(span, "MachineLearning.pca needs n"))? as usize;
    let p = args::rec_u64(args, "p")
        .ok_or_else(|| args::bad(span, "MachineLearning.pca needs p"))? as usize;
    if data.len() < n * p {
        return Err(args::bad(span, "pca: data must have at least n*p values"));
    }
    match ml::dimensionality::pca::fit(&data, n, p) {
        Ok(model) => Ok(args::record([
            (
                "mean",
                Value::List(model.mean.iter().map(|v| Value::F64(*v)).collect()),
            ),
            (
                "components",
                Value::List(model.components.iter().map(|v| Value::F64(*v)).collect()),
            ),
            (
                "explained_variance",
                Value::List(
                    model
                        .explained_variance
                        .iter()
                        .map(|v| Value::F64(*v))
                        .collect(),
                ),
            ),
            (
                "explained_variance_ratio",
                Value::List(
                    model
                        .explained_variance_ratio
                        .iter()
                        .map(|v| Value::F64(*v))
                        .collect(),
                ),
            ),
            ("n_components", Value::U64(model.n_components as u64)),
            ("p", Value::U64(model.p as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("pca: {e:?}"))),
    }
}

/// `MachineLearning.standard_scaler_fit_transform` — z-score standardize a matrix.
/// Args: { x: [[f64]] }
pub fn standard_scaler_fit_transform(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) = parse_matrix(args, "x")
        .ok_or_else(|| args::bad(span, "standard_scaler_fit_transform needs x: [[f64]]"))?;
    match ml::preprocessing::scaling::StandardScaler::fit_transform(&x, n, p) {
        Some((scaler, scaled)) => Ok(args::record([
            ("means", args::f64_list_value(scaler.means().to_vec())),
            ("stds", args::f64_list_value(scaler.stds().to_vec())),
            ("scaled", args::f64_list_value(scaled)),
            ("n", Value::U64(n as u64)),
            ("p", Value::U64(p as u64)),
        ])),
        None => Err(args::bad(
            span,
            "standard_scaler_fit_transform: invalid input",
        )),
    }
}
