//! QPU Permissive Commons Cache, Local Statevector Simulator, and Circuit Utilities
//!
//! Provides zero-cost local reuse of already-solved quantum optimization / VQE / QAOA /
//! circuit problems via `QpuPermissiveCommonsCache` (emitted as verifiable `NQuin` records),
//! a bounded local statevector simulator (`MAX_LOCAL_SIM_QUBITS = 20`), strict OpenQASM
//! bounds validation, gate-cancellation optimization, and provider cost estimation.

use crate::qpu_extension::{PricingModel, QpuExecutionResult, QpuProvider, QuantumCircuit, QuantumGate};
use crate::{ExtensionError, NQuin};
use std::collections::HashMap;
use std::f64::consts::FRAC_1_SQRT_2;
use std::sync::RwLock;
use std::time::Instant;

/// Safe upper bound for local dense statevector simulation (2^20 amplitudes ≈ 16 MiB).
pub const MAX_LOCAL_SIM_QUBITS: u32 = 20;

/// Recognized OpenQASM / native quantum gate names (lowercase).
const RECOGNIZED_GATES: &[&str] = &[
    "h", "x", "y", "z", "rx", "ry", "rz", "cx", "cnot", "cz", "swap", "u1", "u2", "u3", "fsim",
];

/// Domain-specific QPU errors (fail-closed on unconfigured or offline remote QPUs).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QpuError {
    #[error("RemoteQpuNotConfigured: optional remote QPU provider '{provider}' is not configured ({reason})")]
    RemoteQpuNotConfigured { provider: String, reason: String },

    #[error("RemoteQpuUnavailable: remote QPU provider '{provider}' is unavailable ({reason})")]
    RemoteQpuUnavailable { provider: String, reason: String },

    #[error("InvalidCircuit: {0}")]
    InvalidCircuit(String),

    #[error("QubitLimitExceeded: circuit requires {requested} qubits, max allowed is {max}")]
    QubitLimitExceeded { requested: u32, max: u32 },

    #[error("UnsupportedGate: gate '{0}' is not supported")]
    UnsupportedGate(String),
}

impl From<QpuError> for ExtensionError {
    fn from(err: QpuError) -> Self {
        match err {
            QpuError::RemoteQpuNotConfigured { .. } | QpuError::RemoteQpuUnavailable { .. } => {
                ExtensionError::NetworkError(err.to_string())
            }
            QpuError::QubitLimitExceeded { .. } => {
                ExtensionError::InsufficientResources(err.to_string())
            }
            QpuError::UnsupportedGate(_) => ExtensionError::OperationNotSupported(err.to_string()),
            QpuError::InvalidCircuit(_) => ExtensionError::ExecutionFailed(err.to_string()),
        }
    }
}

/// Cached entry in the QPU Permissive Commons.
#[derive(Debug, Clone)]
pub struct CachedQpuSolution {
    pub problem_digest: String,
    pub result: QpuExecutionResult,
    pub provenance_quins: Vec<NQuin>,
}

/// Local Permissive Commons cache for already-solved quantum circuits / VQE / QAOA problems.
///
/// Keyed by a canonical deterministic digest of circuit topology, gate parameters, shot count,
/// and optional Hamiltonian/problem identifier so solved problems are reused at zero QPU cost.
#[derive(Default)]
pub struct QpuPermissiveCommonsCache {
    entries: RwLock<HashMap<String, CachedQpuSolution>>,
}

impl QpuPermissiveCommonsCache {
    /// Creates an empty Permissive Commons cache.
    pub fn new() -> Self {
        Self {
            entries: RwLock::new(HashMap::new()),
        }
    }

    /// Computes a deterministic 128-bit hex digest over canonical circuit + shots + problem tag.
    pub fn canonical_problem_key(
        circuit: &QuantumCircuit,
        shots: u32,
        problem_tag: Option<&str>,
    ) -> String {
        let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
        let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
        let mix = |a: &mut u64, b: &mut u64, bytes: &[u8]| {
            for &byte in bytes {
                *a ^= byte as u64;
                *a = a.wrapping_mul(0x0000_0100_0000_01b3);
                *b = b.wrapping_add((byte as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
                *b = b.rotate_left(13) ^ *a;
            }
        };

        mix(&mut h1, &mut h2, b"qpu:permissive_commons:v1:");
        mix(&mut h1, &mut h2, &circuit.qubits.to_le_bytes());
        mix(&mut h1, &mut h2, &circuit.depth.to_le_bytes());
        mix(&mut h1, &mut h2, &shots.to_le_bytes());
        if let Some(tag) = problem_tag {
            mix(&mut h1, &mut h2, b":problem:");
            mix(&mut h1, &mut h2, tag.as_bytes());
        }
        for gate in &circuit.gates {
            let name = gate.gate_type.to_ascii_lowercase();
            mix(&mut h1, &mut h2, b":g:");
            mix(&mut h1, &mut h2, name.as_bytes());
            for &t in &gate.target_qubits {
                mix(&mut h1, &mut h2, &t.to_le_bytes());
            }
            if let Some(controls) = &gate.control_qubits {
                mix(&mut h1, &mut h2, b":c:");
                for &c in controls {
                    mix(&mut h1, &mut h2, &c.to_le_bytes());
                }
            }
            if let Some(params) = &gate.parameters {
                mix(&mut h1, &mut h2, b":p:");
                for &p in params {
                    // Canonicalize -0.0 to +0.0
                    let canonical = if p == 0.0 { 0.0f64 } else { p };
                    mix(&mut h1, &mut h2, &canonical.to_bits().to_le_bytes());
                }
            }
        }
        for m in &circuit.measurements {
            mix(&mut h1, &mut h2, b":m:");
            mix(&mut h1, &mut h2, &m.qubit.to_le_bytes());
            mix(&mut h1, &mut h2, m.basis.to_ascii_lowercase().as_bytes());
        }

        format!("{:016x}{:016x}", h1, h2)
    }

    /// Looks up a previously solved result and its provenance `NQuin`s.
    pub fn lookup(&self, key: &str) -> Option<(QpuExecutionResult, Vec<NQuin>)> {
        let guard = self.entries.read().ok()?;
        guard.get(key).map(|entry| {
            let mut result = entry.result.clone();
            result.cached_from_permissive_commons = true;
            result.execution_time_ms = 0;
            result.problem_digest = Some(entry.problem_digest.clone());
            (result, entry.provenance_quins.clone())
        })
    }

    /// Inserts a verified solved result with its provenance `NQuin`s.
    pub fn insert_solved(
        &self,
        key: String,
        mut result: QpuExecutionResult,
        provenance_quins: Vec<NQuin>,
    ) {
        result.problem_digest = Some(key.clone());
        if let Ok(mut guard) = self.entries.write() {
            guard.insert(
                key.clone(),
                CachedQpuSolution {
                    problem_digest: key,
                    result,
                    provenance_quins,
                },
            );
        }
    }

    /// Returns the number of solved quantum problems stored in the Permissive Commons cache.
    pub fn record_count(&self) -> usize {
        self.entries.read().map(|g| g.len()).unwrap_or(0)
    }
}

/// Validates OpenQASM circuit structure: qubit count > 0, recognized gate names,
/// and every target/control/measurement qubit index strictly `< circuit.qubits`.
pub fn validate_circuit_openqasm(circuit: &QuantumCircuit) -> Result<(), QpuError> {
    if circuit.qubits == 0 {
        return Err(QpuError::InvalidCircuit(
            "Circuit must have at least 1 qubit".to_string(),
        ));
    }

    for (idx, gate) in circuit.gates.iter().enumerate() {
        let name = gate.gate_type.to_ascii_lowercase();
        if !RECOGNIZED_GATES.contains(&name.as_str()) {
            return Err(QpuError::UnsupportedGate(gate.gate_type.clone()));
        }
        if gate.target_qubits.is_empty() {
            return Err(QpuError::InvalidCircuit(format!(
                "Gate #{} ('{}') has no target qubits",
                idx, gate.gate_type
            )));
        }
        for &q in &gate.target_qubits {
            if q >= circuit.qubits {
                return Err(QpuError::InvalidCircuit(format!(
                    "Gate #{} ('{}') target qubit {} out of bounds for {}-qubit circuit",
                    idx, gate.gate_type, q, circuit.qubits
                )));
            }
        }
        if let Some(controls) = &gate.control_qubits {
            for &c in controls {
                if c >= circuit.qubits {
                    return Err(QpuError::InvalidCircuit(format!(
                        "Gate #{} ('{}') control qubit {} out of bounds for {}-qubit circuit",
                        idx, gate.gate_type, c, circuit.qubits
                    )));
                }
            }
        }
        match name.as_str() {
            "cx" | "cnot" | "cz" => {
                let (ctrl, tgt) = resolve_two_qubit_indices(gate).ok_or_else(|| {
                    QpuError::InvalidCircuit(format!(
                        "Gate #{} ('{}') requires 1 control and 1 target qubit",
                        idx, gate.gate_type
                    ))
                })?;
                if ctrl == tgt {
                    return Err(QpuError::InvalidCircuit(format!(
                        "Gate #{} ('{}') control and target qubit cannot be identical ({})",
                        idx, gate.gate_type, ctrl
                    )));
                }
            }
            "swap" => {
                let (q0, q1) = resolve_two_qubit_indices(gate).ok_or_else(|| {
                    QpuError::InvalidCircuit(format!(
                        "Gate #{} ('swap') requires 2 distinct qubits",
                        idx
                    ))
                })?;
                if q0 == q1 {
                    return Err(QpuError::InvalidCircuit(format!(
                        "Gate #{} ('swap') qubits cannot be identical ({})",
                        idx, q0
                    )));
                }
            }
            _ => {}
        }
    }

    for (idx, m) in circuit.measurements.iter().enumerate() {
        if m.qubit >= circuit.qubits {
            return Err(QpuError::InvalidCircuit(format!(
                "Measurement #{} qubit {} out of bounds for {}-qubit circuit",
                idx, m.qubit, circuit.qubits
            )));
        }
    }

    Ok(())
}

fn resolve_two_qubit_indices(gate: &QuantumGate) -> Option<(u32, u32)> {
    if let Some(controls) = &gate.control_qubits {
        if let (Some(&c), Some(&t)) = (controls.first(), gate.target_qubits.first()) {
            return Some((c, t));
        }
    }
    if gate.target_qubits.len() >= 2 {
        return Some((gate.target_qubits[0], gate.target_qubits[1]));
    }
    None
}

#[inline]
fn cmul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

#[inline]
fn cadd(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 + b.0, a.1 + b.1)
}

fn apply_single_qubit_unitary(
    state: &mut [(f64, f64)],
    qubit: u32,
    u00: (f64, f64),
    u01: (f64, f64),
    u10: (f64, f64),
    u11: (f64, f64),
) {
    let bit = 1usize << qubit;
    let dim = state.len();
    let mut i = 0usize;
    while i < dim {
        for j in 0..bit {
            let idx0 = i + j;
            let idx1 = idx0 | bit;
            let a0 = state[idx0];
            let a1 = state[idx1];
            state[idx0] = cadd(cmul(u00, a0), cmul(u01, a1));
            state[idx1] = cadd(cmul(u10, a0), cmul(u11, a1));
        }
        i += bit << 1;
    }
}

/// Exact local statevector simulator supporting `"x"`, `"y"`, `"z"`, `"h"`,
/// `"rx"`, `"ry"`, `"rz"`, `"cx"`/`"cnot"`, `"cz"`, and `"swap"` up to `MAX_LOCAL_SIM_QUBITS`.
pub fn simulate_statevector_local(
    circuit: &QuantumCircuit,
    shots: u32,
    problem_digest: &str,
) -> Result<QpuExecutionResult, QpuError> {
    validate_circuit_openqasm(circuit)?;
    if circuit.qubits > MAX_LOCAL_SIM_QUBITS {
        return Err(QpuError::QubitLimitExceeded {
            requested: circuit.qubits,
            max: MAX_LOCAL_SIM_QUBITS,
        });
    }

    let start = Instant::now();
    let dim = 1usize << circuit.qubits;
    let mut state = vec![(0.0_f64, 0.0_f64); dim];
    state[0] = (1.0, 0.0);

    for gate in &circuit.gates {
        let name = gate.gate_type.to_ascii_lowercase();
        let theta = gate
            .parameters
            .as_ref()
            .and_then(|p| p.first().copied())
            .unwrap_or(0.0);
        match name.as_str() {
            "x" => apply_single_qubit_unitary(
                &mut state,
                gate.target_qubits[0],
                (0.0, 0.0),
                (1.0, 0.0),
                (1.0, 0.0),
                (0.0, 0.0),
            ),
            "y" => apply_single_qubit_unitary(
                &mut state,
                gate.target_qubits[0],
                (0.0, 0.0),
                (0.0, -1.0),
                (0.0, 1.0),
                (0.0, 0.0),
            ),
            "z" => apply_single_qubit_unitary(
                &mut state,
                gate.target_qubits[0],
                (1.0, 0.0),
                (0.0, 0.0),
                (0.0, 0.0),
                (-1.0, 0.0),
            ),
            "h" => apply_single_qubit_unitary(
                &mut state,
                gate.target_qubits[0],
                (FRAC_1_SQRT_2, 0.0),
                (FRAC_1_SQRT_2, 0.0),
                (FRAC_1_SQRT_2, 0.0),
                (-FRAC_1_SQRT_2, 0.0),
            ),
            "rx" => {
                let c = (theta * 0.5).cos();
                let s = (theta * 0.5).sin();
                apply_single_qubit_unitary(
                    &mut state,
                    gate.target_qubits[0],
                    (c, 0.0),
                    (0.0, -s),
                    (0.0, -s),
                    (c, 0.0),
                );
            }
            "ry" => {
                let c = (theta * 0.5).cos();
                let s = (theta * 0.5).sin();
                apply_single_qubit_unitary(
                    &mut state,
                    gate.target_qubits[0],
                    (c, 0.0),
                    (-s, 0.0),
                    (s, 0.0),
                    (c, 0.0),
                );
            }
            "rz" => {
                let c = (theta * 0.5).cos();
                let s = (theta * 0.5).sin();
                apply_single_qubit_unitary(
                    &mut state,
                    gate.target_qubits[0],
                    (c, -s),
                    (0.0, 0.0),
                    (0.0, 0.0),
                    (c, s),
                );
            }
            "cx" | "cnot" => {
                let (ctrl, tgt) = resolve_two_qubit_indices(gate).unwrap();
                let cbit = 1usize << ctrl;
                let tbit = 1usize << tgt;
                for idx in 0..dim {
                    if (idx & cbit) != 0 && (idx & tbit) == 0 {
                        state.swap(idx, idx | tbit);
                    }
                }
            }
            "cz" => {
                let (ctrl, tgt) = resolve_two_qubit_indices(gate).unwrap();
                let mask = (1usize << ctrl) | (1usize << tgt);
                for (idx, amp) in state.iter_mut().enumerate() {
                    if (idx & mask) == mask {
                        amp.0 = -amp.0;
                        amp.1 = -amp.1;
                    }
                }
            }
            "swap" => {
                let (q0, q1) = resolve_two_qubit_indices(gate).unwrap();
                let b0 = 1usize << q0;
                let b1 = 1usize << q1;
                for idx in 0..dim {
                    if (idx & b0) != 0 && (idx & b1) == 0 {
                        state.swap(idx, (idx ^ b0) | b1);
                    }
                }
            }
            other => {
                return Err(QpuError::UnsupportedGate(other.to_string()));
            }
        }
    }

    // Build CDF and exact probabilities.
    let width = circuit.qubits as usize;
    let mut probabilities = HashMap::new();
    let mut cdf = Vec::with_capacity(dim);
    let mut acc = 0.0_f64;
    for (idx, &(re, im)) in state.iter().enumerate() {
        let p = re * re + im * im;
        acc += p;
        cdf.push(acc);
        if p > 1e-12 {
            probabilities.insert(format!("{:0width$b}", idx, width = width), p);
        }
    }

    // Deterministic seeded sampling (xorshift64 seeded from canonical problem digest).
    let mut rng_state = crate::q_hash(problem_digest) | 1;
    let mut counts = HashMap::new();
    for _ in 0..shots {
        rng_state ^= rng_state << 13;
        rng_state ^= rng_state >> 7;
        rng_state ^= rng_state << 17;
        let u = ((rng_state >> 11) as f64) * (1.0 / ((1u64 << 53) as f64)) * acc;
        let sampled = match cdf.binary_search_by(|v| v.partial_cmp(&u).unwrap_or(std::cmp::Ordering::Less)) {
            Ok(i) | Err(i) => i.min(dim - 1),
        };
        let label = format!("{:0width$b}", sampled, width = width);
        *counts.entry(label).or_insert(0) += 1;
    }

    Ok(QpuExecutionResult {
        counts,
        probabilities,
        execution_time_ms: start.elapsed().as_millis() as u64,
        provider: "local_statevector".to_string(),
        shots_executed: shots,
        fidelity: Some(1.0),
        statevector: Some(state),
        cached_from_permissive_commons: false,
        problem_digest: Some(problem_digest.to_string()),
    })
}

/// Optimizes a circuit by canceling adjacent self-inverse gates and merging adjacent rotations.
/// Returns `(optimized_circuit, gates_removed)`.
pub fn optimize_circuit_gates(circuit: &QuantumCircuit) -> Result<(QuantumCircuit, usize), QpuError> {
    validate_circuit_openqasm(circuit)?;
    let mut out: Vec<QuantumGate> = Vec::with_capacity(circuit.gates.len());

    for gate in &circuit.gates {
        let name = gate.gate_type.to_ascii_lowercase();
        let mut merged_or_canceled = false;

        if let Some(prev) = out.last_mut() {
            let prev_name = prev.gate_type.to_ascii_lowercase();
            let same_qubits =
                prev.target_qubits == gate.target_qubits && prev.control_qubits == gate.control_qubits;
            if same_qubits && prev_name == name {
                match name.as_str() {
                    "h" | "x" | "y" | "z" | "cx" | "cnot" | "cz" | "swap" => {
                        out.pop();
                        merged_or_canceled = true;
                    }
                    "rx" | "ry" | "rz" => {
                        let a = prev
                            .parameters
                            .as_ref()
                            .and_then(|p| p.first().copied())
                            .unwrap_or(0.0);
                        let b = gate
                            .parameters
                            .as_ref()
                            .and_then(|p| p.first().copied())
                            .unwrap_or(0.0);
                        let sum = (a + b).rem_euclid(std::f64::consts::TAU);
                        if sum.abs() < 1e-12 || (std::f64::consts::TAU - sum).abs() < 1e-12 {
                            out.pop();
                        } else {
                            prev.parameters = Some(vec![sum]);
                        }
                        merged_or_canceled = true;
                    }
                    _ => {}
                }
            }
        }

        if !merged_or_canceled {
            out.push(gate.clone());
        }
    }

    let removed = circuit.gates.len().saturating_sub(out.len());
    // Recompute circuit depth via per-qubit layer tracking.
    let mut qubit_layer = vec![0u32; circuit.qubits as usize];
    let mut max_depth = 0u32;
    for gate in &out {
        let mut layer = 0u32;
        for &q in &gate.target_qubits {
            layer = layer.max(qubit_layer[q as usize]);
        }
        if let Some(controls) = &gate.control_qubits {
            for &c in controls {
                layer = layer.max(qubit_layer[c as usize]);
            }
        }
        let next_layer = layer + 1;
        for &q in &gate.target_qubits {
            qubit_layer[q as usize] = next_layer;
        }
        if let Some(controls) = &gate.control_qubits {
            for &c in controls {
                qubit_layer[c as usize] = next_layer;
            }
        }
        max_depth = max_depth.max(next_layer);
    }

    Ok((
        QuantumCircuit {
            qubits: circuit.qubits,
            depth: max_depth,
            gates: out,
            measurements: circuit.measurements.clone(),
        },
        removed,
    ))
}

/// Estimates USD execution cost for a provider; returns `0.0` for Permissive Commons cache hits
/// and local simulator runs.
pub fn estimate_circuit_cost(
    provider: &QpuProvider,
    circuit: &QuantumCircuit,
    shots: u32,
    cache_hit: bool,
) -> f64 {
    if cache_hit {
        return 0.0;
    }
    match provider.pricing_model {
        PricingModel::Free { .. } => 0.0,
        PricingModel::PerShot { cost_per_shot } => (shots as f64) * cost_per_shot,
        PricingModel::PerSecond { cost_per_second } => {
            let est_seconds = ((circuit.depth.max(1) as f64) * (shots.max(1) as f64) * 1e-4).max(0.1);
            est_seconds * cost_per_second
        }
        PricingModel::PerQubit { cost_per_qubit } => (circuit.qubits as f64) * cost_per_qubit,
    }
}
