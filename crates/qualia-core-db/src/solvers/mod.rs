// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-Allocation Solver Library facade re-exporting `qualia-solvers` alongside
//! host-coupled `fuzzy_query`, `qpu`, and `statistics::cohort_estimator`.

#[cfg(not(target_arch = "wasm32"))]
pub mod qpu;

pub mod fuzzy_query;
pub mod learning;
pub mod linear_algebra;
pub mod statistics;
pub mod transforms;

pub use qualia_solvers::{
    activation, attention, calculus, category_kan_operad, exact, feed_forward, geometric_algebra,
    graph_match, graph_opt, grounding, interpolation, number_theory, ontology_align, optimization,
    polynomial, quantum_optimizers, rope, special_functions, symbolic_logic, units,
    vector_calculus,
};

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

#[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
#[inline]
pub(crate) fn ensure_device_policy() {
    crate::wgsl_forge::install_device_policy();
}

#[cfg(all(test, not(target_arch = "wasm32"), feature = "wgsl-forge"))]
mod policy_tests {
    #[test]
    fn ensure_device_policy_registers_solver_hook() {
        super::ensure_device_policy();
        assert!(qualia_solvers::gpu_dispatch::is_device_policy_hook_registered());
    }
}
