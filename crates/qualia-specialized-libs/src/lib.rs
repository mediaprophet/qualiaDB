// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Acyclic Wave 1a extraction from `qualia-core-db`.
//!
//! Contains pure, non-cyclic solver foundations, symbolic algebra, economics,
//! financial modeling, medical computing, organic chemistry, clinical engine,
//! and zero-heap shared containers. Re-exported from `qualia-core-db` for 100%
//! path compatibility.

pub mod cholesky;
pub mod clinical_engine;
pub mod computational_economics;
pub mod interpolation;
pub mod medical_computing;
pub mod organic_chemistry;
pub mod polynomial;
pub mod solver_core;
pub mod solvers_exact;
pub mod statistics;
pub mod symbolic_algebra;

#[cfg(not(target_arch = "wasm32"))]
pub mod category_theory;
#[cfg(not(target_arch = "wasm32"))]
pub mod chemistry_modeling;
#[cfg(not(target_arch = "wasm32"))]
pub mod financial_modeling;
#[cfg(all(not(target_arch = "wasm32"), not(feature = "minimal-fast-build")))]
pub mod quantum_biology;

#[cfg(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))]
pub mod constructibility;
#[cfg(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))]
pub mod multivar_calculus;
#[cfg(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))]
pub mod polynomial_algebra;
#[cfg(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))]
pub mod symbolic_assumptions;
#[cfg(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))]
pub mod symbolic_integration;
#[cfg(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))]
pub mod symbolic_limits;
#[cfg(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))]
pub mod symbolic_ode;
#[cfg(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))]
pub mod symbolic_series;
#[cfg(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))]
pub mod symbolic_solve;
#[cfg(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))]
pub mod symbolic_trig;

#[cfg(any(
    not(target_arch = "wasm32"),
    feature = "portal",
    feature = "wasm-logic",
    feature = "wasm-scientific"
))]
pub mod shared;
#[cfg(any(
    not(target_arch = "wasm32"),
    feature = "portal",
    feature = "wasm-logic",
    feature = "wasm-scientific"
))]
pub use shared::{FixedArray, FixedQueue, FixedStack, RingBuffer};
