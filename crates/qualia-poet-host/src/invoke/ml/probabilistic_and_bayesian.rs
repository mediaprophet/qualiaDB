//! Probabilistic, Bayesian, sequential, and survival ML model fitters
//! (`naive_bayes_fit`, `bayesian_linear_fit`, `gp_fit`, `variational_gaussian_fit`,
//! `mcmc_metropolis`, `hmm_baum_welch`, `kalman_new`, `factor_graph_marginals`,
//! `cox_fit`, `kaplan_meier_fit`).

use super::super::args;
use super::linear_and_kernel_models::parse_matrix;
use qualia_core_db::solvers::learning as ml;
use vibe::{Diagnostic, Span, Value};

/// `MachineLearning.naive_bayes_fit` — Gaussian naive Bayes classifier.
/// Args: { x: [[f64]], y: [u64] }
pub fn naive_bayes_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) = parse_matrix(args, "x")
        .ok_or_else(|| args::bad(span, "naive_bayes_fit needs x: [[f64]]"))?;
    let y_u64 =
        args::rec_u64_list(args, "y").ok_or_else(|| args::bad(span, "naive_bayes_fit needs y"))?;
    let y: Vec<usize> = y_u64.iter().map(|&v| v as usize).collect();
    match ml::classification::naive_bayes::GaussianNb::fit(&x, &y, n, p) {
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
        Err(e) => Err(args::bad(span, format!("naive_bayes_fit: {e:?}"))),
    }
}

/// `MachineLearning.bayesian_linear_fit` — Bayesian linear regression.
/// Args: { x: [[f64]], y: [f64], alpha: f64, beta: f64, intercept: bool }
pub fn bayesian_linear_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) = parse_matrix(args, "x")
        .ok_or_else(|| args::bad(span, "bayesian_linear_fit needs x: [[f64]]"))?;
    let y = args::rec_f64_list(args, "y")
        .ok_or_else(|| args::bad(span, "bayesian_linear_fit needs y"))?;
    let alpha = args::rec_f64(args, "alpha").unwrap_or(1.0);
    let beta = args::rec_f64(args, "beta").unwrap_or(100.0);
    let intercept = args::rec_bool(args, "intercept").unwrap_or(true);
    match ml::regression::bayesian::BayesianLinear::fit(&x, &y, n, p, alpha, beta, intercept) {
        Ok(model) => Ok(args::record([
            ("mean", args::f64_list_value(model.mean)),
            ("cov", args::f64_list_value(model.cov)),
            ("beta", Value::F64(model.beta)),
            ("p", Value::U64(p as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("bayesian_linear_fit: {e:?}"))),
    }
}

/// `MachineLearning.gp_fit` — Gaussian process regression with squared-exponential kernel.
/// Args: { x: [[f64]], y: [f64], length_scale: f64, signal_var: f64, noise_var: f64 }
pub fn gp_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "gp_fit needs x: [[f64]]"))?;
    let y = args::rec_f64_list(args, "y").ok_or_else(|| args::bad(span, "gp_fit needs y"))?;
    let length_scale = args::rec_f64(args, "length_scale").unwrap_or(1.0);
    let signal_var = args::rec_f64(args, "signal_var").unwrap_or(1.0);
    let noise_var = args::rec_f64(args, "noise_var").unwrap_or(1e-6);
    match ml::gaussian_process::GpRegressor::fit(&x, &y, n, p, length_scale, signal_var, noise_var)
    {
        Ok(_gp) => Ok(args::record([
            ("fitted", Value::Bool(true)),
            ("n", Value::U64(n as u64)),
            ("p", Value::U64(p as u64)),
            ("length_scale", Value::F64(length_scale)),
            ("signal_var", Value::F64(signal_var)),
            ("noise_var", Value::F64(noise_var)),
        ])),
        Err(e) => Err(args::bad(span, format!("gp_fit: {e:?}"))),
    }
}

/// `MachineLearning.variational_gaussian_fit` — mean-field VI for a univariate Gaussian.
/// Args: { data: [f64], mu0: f64, lambda0: f64, a0: f64, b0: f64, max_iter: u64, tol: f64 }
pub fn variational_gaussian_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let data = args::rec_f64_list(args, "data")
        .ok_or_else(|| args::bad(span, "variational_gaussian_fit needs data"))?;
    let mu0 = args::rec_f64(args, "mu0").unwrap_or(0.0);
    let lambda0 = args::rec_f64(args, "lambda0").unwrap_or(1.0);
    let a0 = args::rec_f64(args, "a0").unwrap_or(1.0);
    let b0 = args::rec_f64(args, "b0").unwrap_or(1.0);
    let max_iter = args::rec_u64(args, "max_iter").unwrap_or(100) as usize;
    let tol = args::rec_f64(args, "tol").unwrap_or(1e-6);
    match ml::variational::gaussian::fit(&data, mu0, lambda0, a0, b0, max_iter, tol) {
        Ok(vg) => Ok(args::record([
            ("mu_n", Value::F64(vg.mu_n)),
            ("lambda_n", Value::F64(vg.lambda_n)),
            ("a_n", Value::F64(vg.a_n)),
            ("b_n", Value::F64(vg.b_n)),
            ("n_iter", Value::U64(vg.n_iter as u64)),
            ("converged", Value::Bool(vg.converged)),
            ("posterior_mean", Value::F64(vg.mean())),
            ("posterior_precision", Value::F64(vg.precision_mean())),
            ("posterior_variance", Value::F64(vg.variance_mean())),
        ])),
        Err(e) => Err(args::bad(span, format!("variational_gaussian_fit: {e:?}"))),
    }
}

/// `MachineLearning.mcmc_metropolis` — random-walk Metropolis-Hastings.
/// Args: { target: "standard_normal"|"mvn", initial: [f64], proposal_std: f64, n_samples: u64, burn_in: u64, seed: u64, mean: [f64]?, cov: [f64]?, p: u64? }
pub fn mcmc_metropolis(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let target = args::rec_str(args, "target").unwrap_or("standard_normal");
    let initial = args::rec_f64_list(args, "initial")
        .ok_or_else(|| args::bad(span, "mcmc_metropolis needs initial"))?;
    let proposal_std = args::rec_f64(args, "proposal_std").unwrap_or(1.0);
    let n_samples = args::rec_u64(args, "n_samples").unwrap_or(100) as usize;
    let burn_in = args::rec_u64(args, "burn_in").unwrap_or(10) as usize;
    let seed = args::rec_u64(args, "seed").unwrap_or(0);

    let result = match target {
        "mvn" | "Mvn" | "MVN" => {
            let mean = args::rec_f64_list(args, "mean")
                .ok_or_else(|| args::bad(span, "mcmc_metropolis mvn needs mean"))?;
            let cov = args::rec_f64_list(args, "cov")
                .ok_or_else(|| args::bad(span, "mcmc_metropolis mvn needs cov"))?;
            let p = args::rec_u64(args, "p")
                .ok_or_else(|| args::bad(span, "mcmc_metropolis mvn needs p"))?
                as usize;
            let log_density = move |x: &[f64]| {
                qualia_specialized_libs::statistics::distributions::multivariate_normal::log_pdf(
                    x, &mean, &cov, p,
                )
                .unwrap_or(f64::NEG_INFINITY)
            };
            ml::sampling::mcmc::metropolis_hastings(
                log_density,
                &initial,
                proposal_std,
                n_samples,
                burn_in,
                seed,
            )
        }
        _ => {
            let log_density = |x: &[f64]| -0.5 * x.iter().map(|v| v * v).sum::<f64>();
            ml::sampling::mcmc::metropolis_hastings(
                log_density,
                &initial,
                proposal_std,
                n_samples,
                burn_in,
                seed,
            )
        }
    };

    Ok(args::record([
        ("samples", args::f64_list_value(result.samples)),
        ("n_samples", Value::U64(result.n_samples as u64)),
        ("dim", Value::U64(result.dim as u64)),
        ("acceptance_rate", Value::F64(result.acceptance_rate)),
    ]))
}

/// `MachineLearning.hmm_baum_welch` — learn HMM parameters by Baum-Welch (EM).
/// Args: { obs: [u64], k: u64, m: u64, max_iter: u64, tol: f64, seed: u64 }
pub fn hmm_baum_welch(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let obs_u64 = args::rec_u64_list(args, "obs")
        .ok_or_else(|| args::bad(span, "hmm_baum_welch needs obs"))?;
    let obs: Vec<usize> = obs_u64.iter().map(|&o| o as usize).collect();
    let k =
        args::rec_u64(args, "k").ok_or_else(|| args::bad(span, "hmm_baum_welch needs k"))? as usize;
    let m =
        args::rec_u64(args, "m").ok_or_else(|| args::bad(span, "hmm_baum_welch needs m"))? as usize;
    let max_iter = args::rec_u64(args, "max_iter").unwrap_or(100) as usize;
    let tol = args::rec_f64(args, "tol").unwrap_or(1e-6);
    let seed = args::rec_u64(args, "seed").unwrap_or(0);
    match ml::sequential::hmm::baum_welch(&obs, k, m, max_iter, tol, seed) {
        Ok((model, log_lik)) => Ok(args::record([
            ("pi", args::f64_list_value(model.pi)),
            ("a", args::f64_list_value(model.a)),
            ("b", args::f64_list_value(model.b)),
            ("k", Value::U64(model.k as u64)),
            ("m", Value::U64(model.m as u64)),
            ("log_likelihood", Value::F64(log_lik)),
        ])),
        Err(e) => Err(args::bad(span, format!("hmm_baum_welch: {e:?}"))),
    }
}

/// `MachineLearning.kalman_new` — construct a Kalman filter and run one predict/update cycle.
/// Args: { f: [f64], h: [f64], q: [f64], r: [f64], x0: [f64], p0: [f64], nx: u64, nz: u64, z: [f64] }
pub fn kalman_new(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let f = args::rec_f64_list(args, "f").ok_or_else(|| args::bad(span, "kalman_new needs f"))?;
    let h = args::rec_f64_list(args, "h").ok_or_else(|| args::bad(span, "kalman_new needs h"))?;
    let q = args::rec_f64_list(args, "q").ok_or_else(|| args::bad(span, "kalman_new needs q"))?;
    let r = args::rec_f64_list(args, "r").ok_or_else(|| args::bad(span, "kalman_new needs r"))?;
    let x0 =
        args::rec_f64_list(args, "x0").ok_or_else(|| args::bad(span, "kalman_new needs x0"))?;
    let p0 =
        args::rec_f64_list(args, "p0").ok_or_else(|| args::bad(span, "kalman_new needs p0"))?;
    let nx =
        args::rec_u64(args, "nx").ok_or_else(|| args::bad(span, "kalman_new needs nx"))? as usize;
    let nz =
        args::rec_u64(args, "nz").ok_or_else(|| args::bad(span, "kalman_new needs nz"))? as usize;
    let z = args::rec_f64_list(args, "z").ok_or_else(|| args::bad(span, "kalman_new needs z"))?;
    let mut kf = ml::sequential::kalman::KalmanFilter::new(f, h, q, r, x0, p0, nx, nz)
        .map_err(|e| args::bad(span, format!("kalman_new: {e:?}")))?;
    kf.predict()
        .map_err(|e| args::bad(span, format!("kalman_new predict: {e:?}")))?;
    kf.update(&z)
        .map_err(|e| args::bad(span, format!("kalman_new update: {e:?}")))?;
    Ok(args::record([
        ("state", args::f64_list_value(kf.state().to_vec())),
        ("covariance", args::f64_list_value(kf.covariance().to_vec())),
        ("nx", Value::U64(nx as u64)),
        ("nz", Value::U64(nz as u64)),
    ]))
}

/// `MachineLearning.factor_graph_marginals` — sum-product belief propagation.
/// Args: { cardinalities: [u64], factors: [{ vars: [u64], table: [f64] }], max_iter: u64, tol: f64 }
pub fn factor_graph_marginals(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let cards_u64 = args::rec_u64_list(args, "cardinalities")
        .ok_or_else(|| args::bad(span, "factor_graph_marginals needs cardinalities"))?;
    let cardinalities: Vec<usize> = cards_u64.iter().map(|&c| c as usize).collect();
    let factors_val = args::rec(args, "factors")
        .ok_or_else(|| args::bad(span, "factor_graph_marginals needs factors"))?;
    let factor_items = args::list(factors_val)
        .ok_or_else(|| args::bad(span, "factor_graph_marginals: factors must be a list"))?;
    let mut factors = Vec::new();
    for fval in factor_items {
        let vars_u64 = args::rec_u64_list(fval, "vars")
            .ok_or_else(|| args::bad(span, "factor_graph_marginals: factor needs vars"))?;
        let table = args::rec_f64_list(fval, "table")
            .ok_or_else(|| args::bad(span, "factor_graph_marginals: factor needs table"))?;
        factors.push(ml::graphical_models::factor_graph::Factor {
            vars: vars_u64.iter().map(|&v| v as usize).collect(),
            table,
        });
    }
    let max_iter = args::rec_u64(args, "max_iter").unwrap_or(100) as usize;
    let tol = args::rec_f64(args, "tol").unwrap_or(1e-6);
    match ml::graphical_models::factor_graph::FactorGraph::new(cardinalities, factors) {
        Ok(fg) => {
            let marginals = fg.marginals(max_iter, tol);
            let marginal_records: Vec<Value> = marginals
                .iter()
                .map(|m| args::f64_list_value(m.clone()))
                .collect();
            Ok(args::record([
                ("marginals", Value::List(marginal_records)),
                ("n_variables", Value::U64(marginals.len() as u64)),
            ]))
        }
        Err(e) => Err(args::bad(span, format!("factor_graph_marginals: {e:?}"))),
    }
}

/// `MachineLearning.cox_fit` — Cox proportional-hazards regression.
/// Args: { x: [[f64]], times: [f64], event: [bool] }
pub fn cox_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let (x, n, p) =
        parse_matrix(args, "x").ok_or_else(|| args::bad(span, "cox_fit needs x: [[f64]]"))?;
    let times =
        args::rec_f64_list(args, "times").ok_or_else(|| args::bad(span, "cox_fit needs times"))?;
    let event =
        args::rec_bool_list(args, "event").ok_or_else(|| args::bad(span, "cox_fit needs event"))?;
    match ml::survival::cox::fit(&x, &times, &event, n, p) {
        Ok(model) => Ok(args::record([
            ("coefficients", args::f64_list_value(model.coefficients)),
            ("std_errors", args::f64_list_value(model.std_errors)),
            ("z_values", args::f64_list_value(model.z_values)),
            ("p_values", args::f64_list_value(model.p_values)),
            (
                "log_partial_likelihood",
                Value::F64(model.log_partial_likelihood),
            ),
            ("n_iter", Value::U64(model.n_iter as u64)),
            ("converged", Value::Bool(model.converged)),
        ])),
        Err(e) => Err(args::bad(span, format!("cox_fit: {e:?}"))),
    }
}

/// `MachineLearning.kaplan_meier_fit` — Kaplan–Meier survival estimator.
/// Args: { times: [f64], event: [bool] }
pub fn kaplan_meier_fit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let times = args::rec_f64_list(args, "times")
        .ok_or_else(|| args::bad(span, "kaplan_meier_fit needs times"))?;
    let event = args::rec_bool_list(args, "event")
        .ok_or_else(|| args::bad(span, "kaplan_meier_fit needs event"))?;
    match ml::survival::kaplan_meier::KaplanMeier::fit(&times, &event) {
        Ok(model) => Ok(args::record([
            ("event_times", args::f64_list_value(model.event_times)),
            ("survival", args::f64_list_value(model.survival)),
            (
                "at_risk",
                Value::List(
                    model
                        .at_risk
                        .iter()
                        .map(|&a| Value::U64(a as u64))
                        .collect(),
                ),
            ),
            (
                "events",
                Value::List(model.events.iter().map(|&e| Value::U64(e as u64)).collect()),
            ),
        ])),
        Err(e) => Err(args::bad(span, format!("kaplan_meier_fit: {e:?}"))),
    }
}
