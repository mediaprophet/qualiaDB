// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-Allocation and Bounded Numerical Solver Library
//!
//! Extracted from `qualia-core-db::solvers` as an acyclic workspace crate.
//! All `pub` submodules and top-level re-exports mirror the original
//! `qualia_core_db::solvers` surface; host-coupled modules (`fuzzy_query`,
//! `qpu`, and `statistics::cohort_estimator`) remain in `qualia-core-db`.

pub mod activation;
pub mod attention;
pub mod calculus;
pub mod category_kan_operad;
pub use qualia_core_types::{q_hash, NQuin};
pub use qualia_specialized_libs::solvers_exact as exact;
pub mod feed_forward;
pub mod geometric_algebra;
pub mod gpu_dispatch;
pub mod graph_match;
pub mod graph_opt;
pub mod grounding;
pub mod interpolation;
pub mod learning;
pub mod linear_algebra;
pub mod number_theory;
pub mod ontology_align;
pub mod optimization;
pub use qualia_specialized_libs::polynomial;
pub mod quantum_optimizers;
pub mod rope;
pub mod special_functions;
pub mod statistics;
pub mod symbolic_logic;
pub mod transforms;
pub mod units;
pub mod vector_calculus;

pub use calculus::{
    BVPState, IntegralChunk, ODEState, RungeKutta4Static, ShootingMethodBVP,
    SimpsonsIntegratorChunked,
};
pub use linear_algebra::{
    ConstTensorContractor, FixedLanczosEigensolver, Matrix4x4, StaticLuDecomposition, Tensor3x3x3,
    Vector4,
};
pub use optimization::{
    BoundedNewtonRaphson, CurveFitState, LevenbergMarquardtStack, NelderMeadSimplex,
    OptimizationState, RootFindingState,
};
pub use quantum_optimizers::{
    QAOAAngleOptimizer, QAOAAngles, QuantumOptimizerState, SpsaGradient, SpsaOptimizer,
};
pub use symbolic_logic::{BoundedSatSolver, DefeasibleState, ForwardChainingDefeasible, SatState};

pub use qualia_specialized_libs::solver_core::{
    SolverConfig, SolverResult, SolverState, SolversError,
};
