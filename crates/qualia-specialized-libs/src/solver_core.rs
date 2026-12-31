// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Shared error, configuration, and state types for QualiaDB numerical solvers.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolversError {
    CapacityExceeded,
    SingularMatrix,
    InvalidParameters,
    ConvergenceFailed,
    InvalidDimension,
    ComputationError,
    QuantumError(u32),
    OutOfMemory,
    Unsatisfiable,
    BacktrackFailed,
}

/// Result type for solver operations.
pub type SolverResult<T> = Result<T, SolversError>;

/// Common solver configuration.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SolverConfig {
    pub max_iterations: u32,
    pub tolerance: f64,
    pub step_size: f64,
    pub verbose: bool,
}

impl Default for SolverConfig {
    fn default() -> Self {
        Self {
            max_iterations: 1000,
            tolerance: 1e-6,
            step_size: 0.01,
            verbose: false,
        }
    }
}

/// Common solver state — includes all fields referenced by disabled sub-modules
/// so they can be re-enabled without structural changes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SolverState {
    pub iteration: u32,
    pub error: f64,
    pub converged: bool,
    /// Solver-specific packed data:
    /// - solver_data[0]: cost_value (f64 bits)
    /// - solver_data[1]: satisfiable (u64 boolean)
    /// - solver_data[2]: quantum_calls (u32 cast to u64)
    pub solver_data: [u64; 4],
}

impl SolverState {
    /// `SolverState::cost_value`.
    pub fn cost_value(&self) -> f64 {
        f64::from_bits(self.solver_data[0])
    }
    /// Sets the current best cost.
    pub fn set_cost_value(&mut self, val: f64) {
        self.solver_data[0] = val.to_bits();
    }
    /// Current satisfiability verdict, or `None` when undetermined.
    pub fn satisfiable(&self) -> Option<bool> {
        match self.solver_data[1] {
            0 => None,
            1 => Some(false),
            _ => Some(true),
        }
    }
    /// Sets the satisfiability verdict.
    pub fn set_satisfiable(&mut self, val: Option<bool>) {
        self.solver_data[1] = match val {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        };
    }
    /// QPU submissions made so far.
    pub fn quantum_calls(&self) -> u32 {
        self.solver_data[2] as u32
    }
    /// Sets the QPU call counter.
    pub fn set_quantum_calls(&mut self, val: u32) {
        self.solver_data[2] = val as u64;
    }
    /// Increments the QPU call counter.
    pub fn add_quantum_calls(&mut self, val: u32) {
        self.solver_data[2] += val as u64;
    }
}

impl Default for SolverState {
    fn default() -> Self {
        Self {
            iteration: 0,
            error: f64::MAX,
            converged: false,
            solver_data: [f64::MAX.to_bits(), 0, 0, 0],
        }
    }
}
