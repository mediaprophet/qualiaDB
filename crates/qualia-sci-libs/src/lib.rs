// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Acyclic scientific domain libraries extracted from `qualia-core-db::specialized_libs`.
//!
//! Covers linear algebra (including DP and optional BFV homomorphic arithmetic),
//! statistical computing, chemistry modeling, engineering analysis, and physics
//! simulation. Host-coupled libraries (`machine_learning`, `qpu_bridge`,
//! `computational_geometry`, `computer_vision`) remain in `qualia-core-db`.

#[cfg(not(target_arch = "wasm32"))]
pub mod chemistry_modeling;
#[cfg(not(target_arch = "wasm32"))]
pub mod engineering_analysis;
pub mod linear_algebra;
#[cfg(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))]
pub mod physics_simulation;
#[cfg(not(target_arch = "wasm32"))]
pub mod statistical_computing;
