//! QPU Extension for QualiaDB Advanced
//!
//! Architecture:
//! - Local statevector simulation (`LocalSimulator`) is the default zero-cost backend.
//! - A local **QPU Permissive Commons** cache (`QpuPermissiveCommonsCache`) stores and
//!   reuses already-solved quantum circuits / VQE / QAOA problems keyed by canonical
//!   circuit + shots + problem digest, emitting verifiable `NQuin` provenance records.
//! - Remote QPUs (`IBMQuantum`, `GoogleQuantumAI`, `AmazonBraket`) are **strictly optional**
//!   opt-in providers requiring explicit credentials, endpoint, and enable flag, and fail
//!   closed rather than fabricating mock hardware counts.

pub use crate::qpu_commons::{
    estimate_circuit_cost, optimize_circuit_gates, simulate_statevector_local,
    validate_circuit_openqasm, CachedQpuSolution, QpuError, QpuPermissiveCommonsCache,
    MAX_LOCAL_SIM_QUBITS,
};
use crate::{
    Extension, ExtensionCapability, ExtensionError, ExtensionJob, ExtensionResult, NQuin,
    ResourceRequirements,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Instant;

/// QPU Extension implementation with Permissive Commons cache and optional remote QPU bridges.
pub struct QpuExtension {
    api_client: QpuApiClient,
    capability: ExtensionCapability,
    commons_cache: QpuPermissiveCommonsCache,
    allow_local_fallback: bool,
}

/// QPU API client holding local simulator and optional remote provider configs.
pub struct QpuApiClient {
    providers: HashMap<String, QpuProvider>,
    default_provider: String,
}

/// QPU provider configuration.
#[derive(Debug, Clone, Serialize)]
pub struct QpuProvider {
    pub name: String,
    pub endpoint: String,
    pub api_key: Option<String>,
    pub remote_enabled: bool,
    pub is_local: bool,
    pub max_qubits: u32,
    pub supported_gates: Vec<String>,
    pub pricing_model: PricingModel,
}

/// Pricing model for QPU services.
#[derive(Debug, Clone, Serialize)]
pub enum PricingModel {
    PerShot { cost_per_shot: f64 },
    PerSecond { cost_per_second: f64 },
    PerQubit { cost_per_qubit: f64 },
    Free { shots_per_month: u32 },
}

/// Quantum circuit representation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantumCircuit {
    pub qubits: u32,
    pub depth: u32,
    pub gates: Vec<QuantumGate>,
    pub measurements: Vec<QuantumMeasurement>,
}

/// Quantum gate definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantumGate {
    pub gate_type: String,
    pub target_qubits: Vec<u32>,
    pub parameters: Option<Vec<f64>>,
    pub control_qubits: Option<Vec<u32>>,
}

/// Quantum measurement definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantumMeasurement {
    pub qubit: u32,
    pub basis: String,
}

/// QPU job parameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QpuJobParams {
    pub circuit: QuantumCircuit,
    pub shots: u32,
    pub provider: Option<String>,
    pub optimization_level: u8,
    pub timeout_seconds: u64,
}

/// Result of a quantum circuit execution or Permissive Commons cache hit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QpuExecutionResult {
    pub counts: HashMap<String, u32>,
    pub probabilities: HashMap<String, f64>,
    pub execution_time_ms: u64,
    pub provider: String,
    pub shots_executed: u32,
    pub fidelity: Option<f64>,
    pub statevector: Option<Vec<(f64, f64)>>,
    pub cached_from_permissive_commons: bool,
    pub problem_digest: Option<String>,
}

/// DQC API Scheduler for quantum jobs.
pub struct DqcScheduler;

impl DqcScheduler {
    /// Sorts the VQE job queue by similarity in circuit depth and total shot count
    /// to mitigate parallel hardware slowdowns via the QGroup heuristic.
    pub fn schedule_vqe_jobs(jobs: &mut [QpuJobParams]) {
        jobs.sort_by(|a, b| {
            a.circuit
                .depth
                .cmp(&b.circuit.depth)
                .then(a.shots.cmp(&b.shots))
        });
    }
}

fn canonical_provider_key(name: &str) -> &str {
    match name.to_ascii_lowercase().as_str() {
        "local" | "local_simulator" | "localsimulator" | "local_statevector" => "local",
        "ibm" | "ibmquantum" | "ibm_quantum" => "ibm",
        "google" | "googlequantumai" | "google_quantum_ai" => "google",
        "aws" | "amazonbraket" | "amazon_braket" | "braket" => "aws",
        _ => name,
    }
}

impl QpuExtension {
    /// Creates a new `QpuExtension` defaulting to `LocalSimulator` with optional remote
    /// QPU providers disabled unless explicitly opted in.
    pub fn new() -> Self {
        let mut providers = HashMap::new();
        let remote_opt_in = std::env::var("QUALIA_ENABLE_REMOTE_QPU")
            .map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);

        let standard_gates: Vec<String> = [
            "h", "x", "y", "z", "rx", "ry", "rz", "cx", "cnot", "cz", "swap",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();

        // Local statevector simulator (default, zero-cost, offline-first)
        providers.insert(
            "local".to_string(),
            QpuProvider {
                name: "LocalSimulator".to_string(),
                endpoint: "local://statevector".to_string(),
                api_key: None,
                remote_enabled: false,
                is_local: true,
                max_qubits: MAX_LOCAL_SIM_QUBITS,
                supported_gates: standard_gates.clone(),
                pricing_model: PricingModel::Free {
                    shots_per_month: u32::MAX,
                },
            },
        );

        // Optional remote providers (strictly opt-in; never silently mocked)
        let ibm_key = std::env::var("IBM_QUANTUM_API_KEY")
            .ok()
            .filter(|k| !k.trim().is_empty());
        providers.insert(
            "ibm".to_string(),
            QpuProvider {
                name: "IBMQuantum".to_string(),
                endpoint: std::env::var("IBM_QUANTUM_ENDPOINT").unwrap_or_default(),
                api_key: ibm_key.clone(),
                remote_enabled: remote_opt_in && ibm_key.is_some(),
                is_local: false,
                max_qubits: 127,
                supported_gates: [
                    standard_gates.clone(),
                    vec!["u1".into(), "u2".into(), "u3".into()],
                ]
                .concat(),
                pricing_model: PricingModel::Free {
                    shots_per_month: 10000,
                },
            },
        );

        let google_key = std::env::var("GOOGLE_QUANTUM_API_KEY")
            .ok()
            .filter(|k| !k.trim().is_empty());
        providers.insert(
            "google".to_string(),
            QpuProvider {
                name: "GoogleQuantumAI".to_string(),
                endpoint: std::env::var("GOOGLE_QUANTUM_ENDPOINT").unwrap_or_default(),
                api_key: google_key.clone(),
                remote_enabled: remote_opt_in && google_key.is_some(),
                is_local: false,
                max_qubits: 72,
                supported_gates: [standard_gates.clone(), vec!["fsim".into()]].concat(),
                pricing_model: PricingModel::PerShot {
                    cost_per_shot: 0.01,
                },
            },
        );

        let aws_key = std::env::var("AWS_ACCESS_KEY_ID")
            .ok()
            .filter(|k| !k.trim().is_empty());
        providers.insert(
            "aws".to_string(),
            QpuProvider {
                name: "AmazonBraket".to_string(),
                endpoint: std::env::var("AWS_BRAKET_ENDPOINT").unwrap_or_default(),
                api_key: aws_key.clone(),
                remote_enabled: remote_opt_in && aws_key.is_some(),
                is_local: false,
                max_qubits: 32,
                supported_gates: [
                    standard_gates,
                    vec!["u1".into(), "u2".into(), "u3".into()],
                ]
                .concat(),
                pricing_model: PricingModel::PerSecond {
                    cost_per_second: 0.05,
                },
            },
        );

        Self {
            api_client: QpuApiClient {
                providers,
                default_provider: "local".to_string(),
            },
            capability: ExtensionCapability {
                name: "qpu".to_string(),
                version: "1.0.0".to_string(),
                description: "Local quantum simulator, Permissive Commons cache, and optional remote QPU APIs"
                    .to_string(),
                required_resources: ResourceRequirements {
                    min_memory_mb: 256,
                    min_vram_mb: None,
                    requires_gpu: false,
                    requires_network: true,
                    max_concurrent_jobs: 4,
                },
                supported_operations: vec![
                    "execute_circuit".to_string(),
                    "simulate_circuit".to_string(),
                    "optimize_circuit".to_string(),
                    "get_provider_info".to_string(),
                    "estimate_cost".to_string(),
                ],
            },
            commons_cache: QpuPermissiveCommonsCache::new(),
            allow_local_fallback: false,
        }
    }

    /// Enables or disables automatic fallback to `LocalSimulator` when an optional remote
    /// provider is unconfigured.
    pub fn with_local_fallback(mut self, allow: bool) -> Self {
        self.allow_local_fallback = allow;
        self
    }

    /// Explicitly configures an optional remote QPU provider with opt-in credentials and endpoint.
    pub fn configure_remote_provider(
        &mut self,
        provider_key: &str,
        endpoint_url: String,
        api_key: String,
        remote_enabled: bool,
    ) -> Result<(), QpuError> {
        let key = canonical_provider_key(provider_key);
        let provider = self.api_client.providers.get_mut(key).ok_or_else(|| {
            QpuError::RemoteQpuNotConfigured {
                provider: provider_key.to_string(),
                reason: "unknown provider".to_string(),
            }
        })?;
        provider.endpoint = endpoint_url;
        provider.api_key = if api_key.trim().is_empty() {
            None
        } else {
            Some(api_key)
        };
        provider.remote_enabled = remote_enabled;
        Ok(())
    }

    /// Borrow the QPU Permissive Commons cache for inspection or pre-population.
    pub fn commons_cache(&self) -> &QpuPermissiveCommonsCache {
        &self.commons_cache
    }

    /// Executes a quantum circuit:
    /// 1. Checks `QpuPermissiveCommonsCache` first for zero-cost reuse of solved problems.
    /// 2. Validates OpenQASM circuit bounds and provider gate compatibility.
    /// 3. Runs `LocalSimulator` (or falls back locally when `allow_local_fallback` is true),
    ///    storing verified results + provenance `NQuin`s in the Permissive Commons cache.
    /// 4. Fails closed on unconfigured or offline optional remote QPUs (never mocks counts).
    pub async fn execute_circuit(
        &self,
        params: QpuJobParams,
    ) -> Result<QpuExecutionResult, ExtensionError> {
        self.validate_openqasm(&params.circuit)?;

        let digest =
            QpuPermissiveCommonsCache::canonical_problem_key(&params.circuit, params.shots, None);
        if let Some((cached_result, _quins)) = self.commons_cache.lookup(&digest) {
            return Ok(cached_result);
        }

        let requested = params
            .provider
            .as_deref()
            .unwrap_or(&self.api_client.default_provider);
        let provider_key = canonical_provider_key(requested);
        let provider = self
            .api_client
            .providers
            .get(provider_key)
            .ok_or_else(|| {
                ExtensionError::ExtensionNotFound(format!("Provider '{}' not found", requested))
            })?;

        if provider.is_local {
            self.validate_circuit(&params.circuit, provider)?;
            let result = self.simulate_local(&params.circuit, params.shots).await?;
            let provenance = Self::result_to_quins(&result, &digest);
            self.commons_cache
                .insert_solved(digest, result.clone(), provenance);
            return Ok(result);
        }

        // Optional remote QPU path: require explicit opt-in configuration.
        let is_configured = provider.remote_enabled
            && provider
                .api_key
                .as_deref()
                .map(|k| !k.trim().is_empty())
                .unwrap_or(false)
            && !provider.endpoint.trim().is_empty();

        if !is_configured {
            if self.allow_local_fallback {
                let result = self.simulate_local(&params.circuit, params.shots).await?;
                let provenance = Self::result_to_quins(&result, &digest);
                self.commons_cache
                    .insert_solved(digest, result.clone(), provenance);
                return Ok(result);
            }
            return Err(QpuError::RemoteQpuNotConfigured {
                provider: provider.name.clone(),
                reason: "requires remote_enabled=true, non-empty api_key, and non-empty endpoint_url"
                    .to_string(),
            }
            .into());
        }

        self.validate_circuit(&params.circuit, provider)?;
        Err(QpuError::RemoteQpuUnavailable {
            provider: provider.name.clone(),
            reason: format!(
                "remote hardware transport to '{}' is offline or not connected in this runtime",
                provider.endpoint
            ),
        }
        .into())
    }

    fn validate_circuit(
        &self,
        circuit: &QuantumCircuit,
        provider: &QpuProvider,
    ) -> Result<(), ExtensionError> {
        if circuit.qubits > provider.max_qubits {
            return Err(QpuError::QubitLimitExceeded {
                requested: circuit.qubits,
                max: provider.max_qubits,
            }
            .into());
        }

        for gate in &circuit.gates {
            let g = gate.gate_type.to_ascii_lowercase();
            if !provider.supported_gates.iter().any(|s| s == &g) {
                return Err(QpuError::UnsupportedGate(format!(
                    "{} (provider {})",
                    gate.gate_type, provider.name
                ))
                .into());
            }
        }

        Ok(())
    }

    /// Validates OpenQASM circuit structure, qubit bounds, and recognized gate names.
    pub fn validate_openqasm(&self, circuit: &QuantumCircuit) -> Result<(), ExtensionError> {
        validate_circuit_openqasm(circuit).map_err(Into::into)
    }

    /// Runs the bounded local statevector simulator (`MAX_LOCAL_SIM_QUBITS = 20`).
    pub async fn simulate_local(
        &self,
        circuit: &QuantumCircuit,
        shots: u32,
    ) -> Result<QpuExecutionResult, ExtensionError> {
        let digest = QpuPermissiveCommonsCache::canonical_problem_key(circuit, shots, None);
        simulate_statevector_local(circuit, shots, &digest).map_err(Into::into)
    }

    /// Converts execution results, statevector amplitudes, and Permissive Commons provenance
    /// into deterministic `NQuin` topological pointers with valid XOR parity.
    pub fn result_to_quins(result: &QpuExecutionResult, job_id: &str) -> Vec<NQuin> {
        let mut quins = Vec::new();
        let subject = crate::q_hash(job_id);

        for (state, count) in &result.counts {
            let topological_object =
                crate::q_hash(&format!("did:q42:quantum_state:{}", state)) | (1u64 << 63);
            let predicate = crate::q_hash("q42:hasQuantumState");
            let context = crate::q_hash("quantum:execution");
            let metadata = ((*count as u64) << 32) | (result.execution_time_ms & 0xFFFF_FFFF);
            quins.push(NQuin {
                subject,
                predicate,
                object: topological_object,
                context,
                metadata,
                parity: subject ^ predicate ^ topological_object ^ context,
            });
        }

        let provider_pred = crate::q_hash("q42:executedBy");
        let provider_obj = crate::q_hash(&result.provider);
        let provider_ctx = crate::q_hash("quantum:provider");
        quins.push(NQuin {
            subject,
            predicate: provider_pred,
            object: provider_obj,
            context: provider_ctx,
            metadata: result.shots_executed as u64,
            parity: subject ^ provider_pred ^ provider_obj ^ provider_ctx,
        });

        if let Some(fidelity) = result.fidelity {
            let fid_pred = crate::q_hash("q42:hasFidelity");
            let fid_obj = (fidelity * 1_000_000.0) as u64;
            let fid_ctx = crate::q_hash("quantum:quality");
            quins.push(NQuin {
                subject,
                predicate: fid_pred,
                object: fid_obj,
                context: fid_ctx,
                metadata: 0,
                parity: subject ^ fid_pred ^ fid_obj ^ fid_ctx,
            });
        }

        if let Some(digest) = &result.problem_digest {
            let pred_name = if result.cached_from_permissive_commons {
                "q42:reusedFromPermissiveCommons"
            } else {
                "q42:storedInPermissiveCommons"
            };
            let pc_pred = crate::q_hash(pred_name);
            let pc_obj = crate::q_hash(&format!("did:q42:qpu_commons:{}", digest)) | (1u64 << 63);
            let pc_ctx = crate::q_hash("quantum:permissive_commons");
            quins.push(NQuin {
                subject,
                predicate: pc_pred,
                object: pc_obj,
                context: pc_ctx,
                metadata: u64::from(result.cached_from_permissive_commons),
                parity: subject ^ pc_pred ^ pc_obj ^ pc_ctx,
            });
        }

        if let Some(sv) = &result.statevector {
            let sv_pred = crate::q_hash("q42:hasStateAmplitude");
            let sv_ctx = crate::q_hash("quantum:statevector");
            for (i, &(re, im)) in sv.iter().enumerate() {
                if re.abs() > 1e-10 || im.abs() > 1e-10 {
                    let topological_object =
                        crate::q_hash(&format!("did:q42:quantum_basis:{}", i)) | (1u64 << 63);
                    let re_f32 = re as f32;
                    let im_f32 = im as f32;
                    let metadata = ((re_f32.to_bits() as u64) << 32) | (im_f32.to_bits() as u64);
                    quins.push(NQuin {
                        subject,
                        predicate: sv_pred,
                        object: topological_object,
                        context: sv_ctx,
                        metadata,
                        parity: subject ^ sv_pred ^ topological_object ^ sv_ctx,
                    });
                }
            }
        }

        quins
    }

    fn parse_job_params(job: &ExtensionJob) -> Result<QpuJobParams, ExtensionError> {
        serde_json::from_value(
            job.parameters
                .get("circuit_params")
                .ok_or_else(|| {
                    ExtensionError::ExecutionFailed("Missing circuit_params".to_string())
                })?
                .clone(),
        )
        .map_err(|e| ExtensionError::ExecutionFailed(format!("Invalid circuit_params: {}", e)))
    }
}

#[async_trait]
impl Extension for QpuExtension {
    fn capability(&self) -> ExtensionCapability {
        self.capability.clone()
    }

    async fn execute(&self, job: ExtensionJob) -> Result<ExtensionResult, ExtensionError> {
        let start_time = Instant::now();

        match job.operation.as_str() {
            "execute_circuit" => {
                let params = Self::parse_job_params(&job)?;
                let result = self.execute_circuit(params).await?;
                let quins = Self::result_to_quins(&result, &job.job_id);
                let mut meta = HashMap::new();
                meta.insert("provider".to_string(), result.provider);
                meta.insert("shots".to_string(), result.shots_executed.to_string());
                meta.insert(
                    "execution_time_ms".to_string(),
                    result.execution_time_ms.to_string(),
                );
                meta.insert(
                    "cached_from_permissive_commons".to_string(),
                    result.cached_from_permissive_commons.to_string(),
                );
                if let Some(digest) = result.problem_digest {
                    meta.insert("problem_digest".to_string(), digest);
                }
                if let Some(fidelity) = result.fidelity {
                    meta.insert("fidelity".to_string(), fidelity.to_string());
                }
                Ok(ExtensionResult {
                    job_id: job.job_id,
                    success: true,
                    result_quins: quins,
                    metadata: meta,
                    execution_time_ms: start_time.elapsed().as_millis() as u64,
                })
            }
            "simulate_circuit" => {
                let params = Self::parse_job_params(&job)?;
                let result = self.simulate_local(&params.circuit, params.shots).await?;
                let quins = Self::result_to_quins(&result, &job.job_id);
                let mut meta = HashMap::new();
                meta.insert("provider".to_string(), result.provider);
                meta.insert("shots".to_string(), result.shots_executed.to_string());
                meta.insert(
                    "execution_time_ms".to_string(),
                    result.execution_time_ms.to_string(),
                );
                Ok(ExtensionResult {
                    job_id: job.job_id,
                    success: true,
                    result_quins: quins,
                    metadata: meta,
                    execution_time_ms: start_time.elapsed().as_millis() as u64,
                })
            }
            "optimize_circuit" => {
                let params = Self::parse_job_params(&job)?;
                let orig_gates = params.circuit.gates.len();
                let (optimized, removed) =
                    optimize_circuit_gates(&params.circuit).map_err(ExtensionError::from)?;
                let opt_json = serde_json::to_string(&optimized).map_err(|e| {
                    ExtensionError::ExecutionFailed(format!("Serialization error: {}", e))
                })?;
                let sub = crate::q_hash(&job.job_id);
                let pred = crate::q_hash("q42:optimizedCircuit");
                let obj = crate::q_hash(&opt_json) | (1u64 << 63);
                let ctx = crate::q_hash("quantum:optimization");
                let quin = NQuin {
                    subject: sub,
                    predicate: pred,
                    object: obj,
                    context: ctx,
                    metadata: removed as u64,
                    parity: sub ^ pred ^ obj ^ ctx,
                };
                let mut meta = HashMap::new();
                meta.insert("original_gate_count".to_string(), orig_gates.to_string());
                meta.insert(
                    "optimized_gate_count".to_string(),
                    optimized.gates.len().to_string(),
                );
                meta.insert("gates_removed".to_string(), removed.to_string());
                meta.insert("optimized_depth".to_string(), optimized.depth.to_string());
                meta.insert("optimized_circuit".to_string(), opt_json);
                Ok(ExtensionResult {
                    job_id: job.job_id,
                    success: true,
                    result_quins: vec![quin],
                    metadata: meta,
                    execution_time_ms: start_time.elapsed().as_millis() as u64,
                })
            }
            "estimate_cost" => {
                let params = Self::parse_job_params(&job)?;
                self.validate_openqasm(&params.circuit)?;
                let requested = params
                    .provider
                    .as_deref()
                    .unwrap_or(&self.api_client.default_provider);
                let provider_key = canonical_provider_key(requested);
                let provider = self
                    .api_client
                    .providers
                    .get(provider_key)
                    .ok_or_else(|| {
                        ExtensionError::ExtensionNotFound(format!(
                            "Provider '{}' not found",
                            requested
                        ))
                    })?;
                let digest = QpuPermissiveCommonsCache::canonical_problem_key(
                    &params.circuit,
                    params.shots,
                    None,
                );
                let cache_hit = self.commons_cache.lookup(&digest).is_some();
                let cost_usd =
                    estimate_circuit_cost(provider, &params.circuit, params.shots, cache_hit);
                let sub = crate::q_hash(&job.job_id);
                let pred = crate::q_hash("q42:estimatedCostMicroUsd");
                let obj = (cost_usd * 1_000_000.0).round() as u64;
                let ctx = crate::q_hash("quantum:cost_estimate");
                let quin = NQuin {
                    subject: sub,
                    predicate: pred,
                    object: obj,
                    context: ctx,
                    metadata: u64::from(cache_hit),
                    parity: sub ^ pred ^ obj ^ ctx,
                };
                let mut meta = HashMap::new();
                meta.insert("provider".to_string(), provider.name.clone());
                meta.insert("estimated_cost_usd".to_string(), format!("{:.6}", cost_usd));
                meta.insert("cache_hit".to_string(), cache_hit.to_string());
                meta.insert("shots".to_string(), params.shots.to_string());
                meta.insert("qubits".to_string(), params.circuit.qubits.to_string());
                Ok(ExtensionResult {
                    job_id: job.job_id,
                    success: true,
                    result_quins: vec![quin],
                    metadata: meta,
                    execution_time_ms: start_time.elapsed().as_millis() as u64,
                })
            }
            "get_provider_info" => {
                let provider_info =
                    serde_json::to_value(&self.api_client.providers).map_err(|e| {
                        ExtensionError::ExecutionFailed(format!("Serialization error: {}", e))
                    })?;
                let mut meta = HashMap::new();
                meta.insert("providers".to_string(), provider_info.to_string());
                meta.insert(
                    "permissive_commons_records".to_string(),
                    self.commons_cache.record_count().to_string(),
                );
                Ok(ExtensionResult {
                    job_id: job.job_id,
                    success: true,
                    result_quins: vec![],
                    metadata: meta,
                    execution_time_ms: start_time.elapsed().as_millis() as u64,
                })
            }
            _ => Err(ExtensionError::OperationNotSupported(job.operation)),
        }
    }

    fn shutdown(&self) -> Result<(), ExtensionError> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "qpu_extension_tests.rs"]
mod tests;
