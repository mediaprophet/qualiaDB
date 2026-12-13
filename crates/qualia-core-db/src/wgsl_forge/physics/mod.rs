//! Certified physics forge kernels — complete, deterministic compute shaders with exact
//! CPU oracles, prism validation, and GPU certification.
//!
//! These formalise the previously-orphan `src/shaders/{molecular_dynamics,kinematics}.wgsl`:
//! nothing in the codebase loaded them, and as written they were incomplete or unsafe —
//! the MD shader updated position but left velocity unchanged (half an integrator), and
//! the kinematics shader read and wrote the *same* buffer (a data race making the result
//! non-deterministic). The kernels here are corrected (complete velocity-Verlet;
//! double-buffered, Plummer-softened N-body), embedded from the `.wgsl` via `include_str!`
//! so there is a single source of truth, graded against a Rust oracle, and runnable on any
//! wgpu adapter.
//!
//! **Status of adjacent standalone shaders in `src/shaders/`:**
//! - `fluid_dynamics.wgsl` — damped advection velocity step; full Navier–Stokes solver lives in `etalon-render/src/shaders/swe_solver.wgsl` and `qualia-sim`.
//! - `quantum_bio.wgsl` — repaired to valid 16-byte-aligned WGSL (`WKB` electron/proton tunneling, cryptochrome radical-pair Zeeman/hyperfine mixing, Boltzmann ligand occupancy, and Bell tunneling-corrected catalysis); pending dedicated Rust CPU oracle wrapper here.

pub mod kinematics;
pub mod molecular_dynamics;
