//! Zero-Allocation Solver Library
//!
//! This module provides mathematical solvers designed for the #![no_std]
//! zero-allocation environment of Qualia-DB. All solvers operate on
//! fixed-size stack arrays and maintain strict memory constraints.
//!
//! Enabled:
//! - All native and WASM solver kernels
//! - `qpu` — QPU problem formulation + in-process job queue (non-WASM only)
//!
//! (Note: this module is **not** actually `#![no_std]` — the `qpu` submodule pulls in
//! std + tokio. The individual solver kernels are written to be no-std-compatible, but the
//! attribute only has effect at the crate root, so it is not applied here.)

// QPU integration — uses std + tokio; gated to non-WASM targets.
#[cfg(not(target_arch = "wasm32"))]
pub mod qpu;

pub mod activation;
pub mod attention;
pub mod calculus;
pub mod category_kan_operad;
pub use qualia_specialized_libs::solvers_exact as exact;
pub mod feed_forward;
pub mod fuzzy_query;
pub mod geometric_algebra;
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
