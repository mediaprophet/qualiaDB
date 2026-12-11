//! QPU Bridge - Quantum Processing Unit Bridge for Exact Quantum Computing
//!
//! This module provides a bridge to remote quantum computing resources (IBM Quantum API)
//! via the NativeQuantumDft module, enabling exact Hamiltonian mapping and quantum
//! calculations that cannot be approximated on classical hardware.
//!
//! Architecture:
//! - Time-metered proxy for IBM Quantum API
//! - Job submission and result retrieval
//! - Authentication and rate limiting
//! - Error handling and fallback mechanisms

use crate::fiduciary_crypto::FiduciaryCrypto;
use core::ptr;
use core::sync::atomic::Ordering;

/// QPU Bridge Manager - Main interface for quantum computing operations
///
/// This struct manages connections to remote quantum computing resources while
/// maintaining strict zero-allocation invariants and security requirements.
use super::*;

#[repr(C)]
pub struct QPUBridgeManager {
    /// Connection state and configuration
    pub(crate) connection_state: QPUConnectionState,
    /// Authentication and security
    pub(crate) auth_manager: QPUAuthManager,
    /// Job queue and management
    pub(crate) job_manager: QPUJobManager,
    /// Rate limiting and quotas
    pub(crate) rate_limiter: QPURateLimiter,
    /// Performance metrics
    pub(crate) metrics: QPUMetrics,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct QPUConnectionState {
    /// Current connection status
    pub(crate) status: QPUConnectionStatus,
    /// Last connection timestamp
    pub(crate) last_connection: u64,
    /// Retry count
    pub(crate) retry_count: u8,
    /// Connection timeout (seconds)
    pub(crate) timeout_seconds: u32,
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq)]
pub enum QPUConnectionStatus {
    Disconnected = 0,
    Connecting = 1,
    Connected = 2,
    Authenticating = 3,
    Ready = 4,
    Error = 5,
    RateLimited = 6,
}

#[repr(C)]
pub struct QPUAuthManager {
    /// Authentication token hash
    pub(crate) auth_hash: [u8; 32],
    /// API endpoint configuration
    pub(crate) api_config: QPUAPIConfig,
    /// Cryptographic context
    pub(crate) crypto_context: FiduciaryCrypto,
    /// Authentication state
    pub(crate) auth_state: QPUAuthState,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct QPUAPIConfig {
    /// IBM Quantum API endpoint
    pub(crate) endpoint: [u8; 256],
    /// API version
    pub(crate) version: u16,
    /// Timeout in seconds
    pub(crate) timeout: u32,
    /// Maximum retries
    pub(crate) max_retries: u8,
    /// Explicit opt-in flag for optional remote QPU submission (default: false)
    pub(crate) remote_enabled: bool,
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq)]
pub enum QPUAuthState {
    Unauthenticated = 0,
    Pending = 1,
    Authenticated = 2,
    Expired = 3,
    Revoked = 4,
}

impl QPUBridgeManager {
    /// Create new QPU bridge manager with zero allocation
    #[inline(always)]
    pub fn new() -> Self {
        Self {
            connection_state: QPUConnectionState::default(),
            auth_manager: QPUAuthManager::default(),
            job_manager: QPUJobManager::default(),
            rate_limiter: QPURateLimiter::default(),
            metrics: QPUMetrics::new(),
        }
    }

    /// Initialize QPU bridge with API configuration
    pub fn initialize(
        &mut self,
        api_endpoint: &[u8],
        auth_token: &[u8],
    ) -> Result<(), QPUBridgeError> {
        // Validate inputs: endpoint and token must be non-empty and within bounds
        if api_endpoint.is_empty()
            || auth_token.is_empty()
            || api_endpoint.len() > 256
            || auth_token.len() > 256
        {
            return Err(QPUBridgeError::InvalidConfiguration);
        }

        // Initialize authentication manager
        self.auth_manager.initialize(api_endpoint, auth_token)?;

        // Initialize connection state
        self.connection_state = QPUConnectionState {
            status: QPUConnectionStatus::Disconnected,
            last_connection: 0,
            retry_count: 0,
            timeout_seconds: 30,
        };

        // Initialize rate limiter
        self.rate_limiter = QPURateLimiter {
            jobs_per_second: 10, // Conservative rate limit
            current_jobs: 0,
            window_start: 0,
            window_duration: 1,
            quota_remaining: 1000, // Daily quota
        };

        Ok(())
    }

    /// Connect to QPU service
    pub fn connect(&mut self) -> Result<(), QPUBridgeError> {
        if self.connection_state.status != QPUConnectionStatus::Disconnected {
            return Err(QPUBridgeError::AlreadyConnected);
        }

        // Set connection state to connecting
        self.connection_state.status = QPUConnectionStatus::Connecting;
        self.connection_state.last_connection = self.get_timestamp();

        // Authenticate with API
        self.connection_state.status = QPUConnectionStatus::Authenticating;
        match self.auth_manager.authenticate() {
            Ok(_) => {
                self.connection_state.status = QPUConnectionStatus::Connected;
                self.connection_state.retry_count = 0;
                Ok(())
            }
            Err(e) => {
                self.connection_state.status = QPUConnectionStatus::Error;
                Err(e)
            }
        }
    }

    /// Explicitly opt in or out of optional remote QPU submission.
    pub fn enable_remote_submission(&mut self, enabled: bool) {
        self.auth_manager.api_config.remote_enabled = enabled;
    }

    /// Transition an active job from `Queued` -> `Running`.
    pub fn mark_job_running(&mut self, job_id: &[u8; 64]) -> Result<(), QPUBridgeError> {
        let idx = self.job_manager.find_active_job(job_id)?;
        if self.job_manager.active_jobs[idx].status != QPUJobStatus::Queued {
            return Err(QPUBridgeError::InvalidInput);
        }
        self.job_manager.active_jobs[idx].status = QPUJobStatus::Running;
        self.job_manager.submission_state = QPUSubmissionState::Waiting;
        Ok(())
    }

    /// Transition an active job from `Running` -> `Completed` with result pointer and size.
    pub fn mark_job_completed(
        &mut self,
        job_id: &[u8; 64],
        result_data: *const u8,
        result_size: usize,
    ) -> Result<(), QPUBridgeError> {
        let idx = self.job_manager.find_active_job(job_id)?;
        if self.job_manager.active_jobs[idx].status != QPUJobStatus::Running {
            return Err(QPUBridgeError::InvalidInput);
        }
        self.job_manager.active_jobs[idx].status = QPUJobStatus::Completed;
        self.job_manager.active_jobs[idx].result_data = result_data;
        self.job_manager.active_jobs[idx].result_size = result_size;
        self.job_manager.submission_state = QPUSubmissionState::Retrieving;
        Ok(())
    }

    /// Transition an active job from `Queued` or `Running` -> `Failed`.
    pub fn mark_job_failed(&mut self, job_id: &[u8; 64]) -> Result<(), QPUBridgeError> {
        let idx = self.job_manager.find_active_job(job_id)?;
        match self.job_manager.active_jobs[idx].status {
            QPUJobStatus::Queued | QPUJobStatus::Running => {
                self.job_manager.active_jobs[idx].status = QPUJobStatus::Failed;
                self.job_manager.submission_state = QPUSubmissionState::Idle;
                Ok(())
            }
            _ => Err(QPUBridgeError::InvalidInput),
        }
    }

    /// Submit quantum job to QPU
    pub fn submit_job(
        &mut self,
        params: QPUJobSubmissionParams,
    ) -> Result<[u8; 64], QPUBridgeError> {
        // Check connection state
        if self.connection_state.status != QPUConnectionStatus::Connected
            && self.connection_state.status != QPUConnectionStatus::Ready
        {
            return Err(QPUBridgeError::NotConnected);
        }

        // Check rate limiting
        if !self.rate_limiter.can_submit_job(self.get_timestamp()) {
            return Err(QPUBridgeError::RateLimited);
        }

        // Find available job slot (initialized in Queued state)
        let job_id = self.job_manager.allocate_job_slot()?;
        self.job_manager.submission_state = QPUSubmissionState::Submitting;

        // Create job structure in Queued state
        let mut job = QPUJob {
            job_id,
            job_type: params.job_type,
            priority: params.priority,
            submitted_at: self.get_timestamp(),
            expected_completion: self.get_timestamp() + (params.timeout as u64 * 1_000_000),
            status: QPUJobStatus::Queued,
            result_data: ptr::null(),
            result_size: 0,
        };

        // Submit job to quantum service
        match self.submit_quantum_job(&job, params) {
            Ok(_) => {
                // Transition Queued -> Running on successful submission
                job.status = QPUJobStatus::Running;
                self.job_manager.add_active_job(job);
                self.job_manager.job_counters.total_submitted += 1;
                self.job_manager.submission_state = QPUSubmissionState::Waiting;

                // Update metrics
                self.metrics
                    .total_operations
                    .fetch_add(1, Ordering::Relaxed);

                // Update rate limiter
                self.rate_limiter
                    .record_job_submission(self.get_timestamp());

                Ok(job_id)
            }
            Err(e) => {
                // Transition failed submission and release job slot
                self.job_manager.submission_state = QPUSubmissionState::Idle;
                self.job_manager.release_job_slot(job_id);
                self.job_manager.job_counters.total_failed += 1;
                self.metrics
                    .failed_operations
                    .fetch_add(1, Ordering::Relaxed);
                Err(e)
            }
        }
    }

    /// Retrieve job result from QPU
    pub fn get_job_result(&mut self, job_id: &[u8; 64]) -> Result<QPUJobResult, QPUBridgeError> {
        // Find job in active queue
        let job_index = self.job_manager.find_active_job(job_id)?;
        let job = &self.job_manager.active_jobs[job_index];

        // Check job status
        match job.status {
            QPUJobStatus::Completed => {
                // Retrieve result from quantum service
                let result = self.retrieve_quantum_result(job_id)?;

                // Move job to completed queue
                self.job_manager.move_to_completed(job_index);
                self.job_manager.job_counters.total_completed += 1;

                // Update metrics
                let execution_time = result.execution_time_us;
                self.metrics
                    .successful_operations
                    .fetch_add(1, Ordering::Relaxed);
                self.metrics
                    .total_quantum_time_us
                    .fetch_add(execution_time, Ordering::Relaxed);

                Ok(result)
            }
            QPUJobStatus::Failed => {
                // Move job to completed queue
                self.job_manager.move_to_completed(job_index);
                self.job_manager.job_counters.total_failed += 1;

                // Update metrics
                self.metrics
                    .failed_operations
                    .fetch_add(1, Ordering::Relaxed);

                Err(QPUBridgeError::JobFailed)
            }
            QPUJobStatus::Timeout => {
                // Move job to completed queue
                self.job_manager.move_to_completed(job_index);
                self.job_manager.job_counters.total_failed += 1;

                Err(QPUBridgeError::JobTimeout)
            }
            _ => {
                // Job still running or queued
                Err(QPUBridgeError::JobNotCompleted)
            }
        }
    }

    /// Submit quantum job to remote service
    fn submit_quantum_job(
        &self,
        job: &QPUJob,
        params: QPUJobSubmissionParams,
    ) -> Result<(), QPUBridgeError> {
        // Prepare quantum circuit parameters based on job type
        let circuit_params = match job.job_type {
            QPUJobType::HamiltonianMapping => self.prepare_hamiltonian_circuit(params)?,
            QPUJobType::QuantumStatePreparation => {
                self.prepare_state_preparation_circuit(params)?
            }
            QPUJobType::QuantumMeasurement => self.prepare_measurement_circuit(params)?,
            QPUJobType::QuantumCircuitExecution => self.prepare_circuit_execution(params)?,
            QPUJobType::VariationalQuantumEigensolver => self.prepare_vqe_circuit(params)?,
            QPUJobType::QuantumApproximateOptimization => self.prepare_qaoa_circuit(params)?,
        };

        // Submit to IBM Quantum API via NativeQuantumDft
        unsafe {
            match self.submit_to_native_quantum_dft(&job.job_id, &circuit_params) {
                Ok(_) => Ok(()),
                Err(e) => Err(e),
            }
        }
    }

    /// Retrieve quantum result from remote service
    fn retrieve_quantum_result(&self, job_id: &[u8; 64]) -> Result<QPUJobResult, QPUBridgeError> {
        unsafe {
            match self.get_result_from_native_quantum_dft(job_id) {
                Ok(result) => Ok(result),
                Err(e) => Err(e),
            }
        }
    }

    /// Submit job to NativeQuantumDft module (unsafe)
    unsafe fn submit_to_native_quantum_dft(
        &self,
        job_id: &[u8; 64],
        circuit_params: &QuantumCircuitParams,
    ) -> Result<(), QPUBridgeError> {
        // This would integrate with the NativeQuantumDft module
        // For now, simulate successful submission

        // Create quantum circuit
        let circuit = QuantumCircuit::from_params(circuit_params)?;

        // Submit to IBM Quantum API
        match self.submit_to_ibm_quantum(job_id, &circuit) {
            Ok(_) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Retrieve result from NativeQuantumDft module (unsafe)
    unsafe fn get_result_from_native_quantum_dft(
        &self,
        job_id: &[u8; 64],
    ) -> Result<QPUJobResult, QPUBridgeError> {
        let idx = self.job_manager.find_active_job(job_id)?;
        let job = &self.job_manager.active_jobs[idx];
        if job.status != QPUJobStatus::Completed {
            return Err(QPUBridgeError::JobNotCompleted);
        }
        let elapsed_us = self.get_timestamp().saturating_sub(job.submitted_at);
        Ok(QPUJobResult {
            job_id: *job_id,
            success: true,
            result_data: job.result_data,
            result_size: job.result_size,
            execution_time_us: elapsed_us,
            quantum_volume: 0,
            error_code: QPUErrorCode::Success,
        })
    }

    /// Submit to optional remote IBM Quantum API.
    ///
    /// Fails closed unless remote submission is explicitly enabled (`remote_enabled == true`),
    /// authenticated, and configured with a non-empty endpoint. Never returns a fabricated
    /// success stub when unconfigured or offline.
    fn submit_to_ibm_quantum(
        &self,
        _job_id: &[u8; 64],
        circuit: &QuantumCircuit,
    ) -> Result<(), QPUBridgeError> {
        if !self.auth_manager.api_config.remote_enabled
            || self.auth_manager.auth_state != QPUAuthState::Authenticated
            || self.auth_manager.api_config.endpoint[0] == 0
        {
            return Err(QPUBridgeError::InvalidConfiguration);
        }

        // Create authentication header and serialize circuit to validate payload
        let _auth_header = self.auth_manager.create_auth_header()?;
        let _circuit_json = self.serialize_circuit(circuit, 1024)?;

        // Zero-heap core has no live HTTP transport attached; fail closed instead of faking success.
        Err(QPUBridgeError::NetworkError)
    }

    /// Prepare Hamiltonian mapping circuit parameters
    fn prepare_hamiltonian_circuit(
        &self,
        params: QPUJobSubmissionParams,
    ) -> Result<QuantumCircuitParams, QPUBridgeError> {
        if params.input_data.is_null() || params.input_size < 64 {
            return Err(QPUBridgeError::InvalidInput);
        }

        unsafe {
            let input_data = core::slice::from_raw_parts(params.input_data, params.input_size);

            // Extract Hamiltonian matrix from input
            let matrix_size =
                u32::from_le_bytes([input_data[0], input_data[1], input_data[2], input_data[3]]);

            // Validate matrix size
            if matrix_size > 20 || matrix_size == 0 {
                return Err(QPUBridgeError::InvalidInput);
            }

            let circuit_params = QuantumCircuitParams {
                circuit_type: QuantumCircuitType::Hamiltonian,
                num_qubits: matrix_size,
                depth: 100, // Approximate depth for Hamiltonian simulation
                parameters: [0.0; 64],
            };

            Ok(circuit_params)
        }
    }

    /// Prepare quantum state preparation circuit parameters
    fn prepare_state_preparation_circuit(
        &self,
        params: QPUJobSubmissionParams,
    ) -> Result<QuantumCircuitParams, QPUBridgeError> {
        if params.input_data.is_null() || params.input_size < 8 {
            return Err(QPUBridgeError::InvalidInput);
        }

        unsafe {
            let _input_data = core::slice::from_raw_parts(params.input_data, params.input_size);

            // Extract state vector from input
            let num_qubits = (params.input_size / 8) as u32;

            if num_qubits > 20 || num_qubits == 0 {
                return Err(QPUBridgeError::InvalidInput);
            }

            let circuit_params = QuantumCircuitParams {
                circuit_type: QuantumCircuitType::StatePreparation,
                num_qubits,
                depth: 50, // Approximate depth for state preparation
                parameters: [0.0; 64],
            };

            Ok(circuit_params)
        }
    }

    /// Prepare measurement circuit parameters
    fn prepare_measurement_circuit(
        &self,
        params: QPUJobSubmissionParams,
    ) -> Result<QuantumCircuitParams, QPUBridgeError> {
        if params.input_data.is_null() || params.input_size < 8 {
            return Err(QPUBridgeError::InvalidInput);
        }

        unsafe {
            let _input_data = core::slice::from_raw_parts(params.input_data, params.input_size);

            // Extract measurement basis from input
            let num_qubits = (params.input_size / 4) as u32;

            if num_qubits > 20 || num_qubits == 0 {
                return Err(QPUBridgeError::InvalidInput);
            }

            let circuit_params = QuantumCircuitParams {
                circuit_type: QuantumCircuitType::Measurement,
                num_qubits,
                depth: 10, // Shallow circuit for measurement
                parameters: [0.0; 64],
            };

            Ok(circuit_params)
        }
    }

    /// Prepare circuit execution parameters
    fn prepare_circuit_execution(
        &self,
        params: QPUJobSubmissionParams,
    ) -> Result<QuantumCircuitParams, QPUBridgeError> {
        if params.input_data.is_null() || params.input_size < 8 {
            return Err(QPUBridgeError::InvalidInput);
        }

        unsafe {
            let input_data = core::slice::from_raw_parts(params.input_data, params.input_size);

            // Extract circuit specification from input
            let num_qubits =
                u32::from_le_bytes([input_data[0], input_data[1], input_data[2], input_data[3]]);
            let depth =
                u32::from_le_bytes([input_data[4], input_data[5], input_data[6], input_data[7]]);

            if num_qubits == 0 || num_qubits > 20 || depth > 1000 {
                return Err(QPUBridgeError::InvalidInput);
            }

            let circuit_params = QuantumCircuitParams {
                circuit_type: QuantumCircuitType::General,
                num_qubits,
                depth,
                parameters: [0.0; 64],
            };

            Ok(circuit_params)
        }
    }

    /// Prepare VQE circuit parameters
    fn prepare_vqe_circuit(
        &self,
        params: QPUJobSubmissionParams,
    ) -> Result<QuantumCircuitParams, QPUBridgeError> {
        if params.input_data.is_null() || params.input_size < 8 {
            return Err(QPUBridgeError::InvalidInput);
        }

        unsafe {
            let input_data = core::slice::from_raw_parts(params.input_data, params.input_size);

            // Extract VQE parameters
            let num_qubits =
                u32::from_le_bytes([input_data[0], input_data[1], input_data[2], input_data[3]]);
            let num_layers =
                u32::from_le_bytes([input_data[4], input_data[5], input_data[6], input_data[7]]);

            if num_qubits == 0 || num_qubits > 20 || num_layers > 100 {
                return Err(QPUBridgeError::InvalidInput);
            }

            let circuit_params = QuantumCircuitParams {
                circuit_type: QuantumCircuitType::VQE,
                num_qubits,
                depth: num_layers * 10, // Approximate depth
                parameters: [0.0; 64],
            };

            Ok(circuit_params)
        }
    }

    /// Prepare QAOA circuit parameters
    fn prepare_qaoa_circuit(
        &self,
        params: QPUJobSubmissionParams,
    ) -> Result<QuantumCircuitParams, QPUBridgeError> {
        if params.input_data.is_null() || params.input_size < 8 {
            return Err(QPUBridgeError::InvalidInput);
        }

        unsafe {
            let input_data = core::slice::from_raw_parts(params.input_data, params.input_size);

            // Extract QAOA parameters
            let num_qubits =
                u32::from_le_bytes([input_data[0], input_data[1], input_data[2], input_data[3]]);
            let num_layers =
                u32::from_le_bytes([input_data[4], input_data[5], input_data[6], input_data[7]]);

            if num_qubits == 0 || num_qubits > 20 || num_layers > 50 {
                return Err(QPUBridgeError::InvalidInput);
            }

            let circuit_params = QuantumCircuitParams {
                circuit_type: QuantumCircuitType::QAOA,
                num_qubits,
                depth: num_layers * 2, // QAOA depth is 2 * layers
                parameters: [0.0; 64],
            };

            Ok(circuit_params)
        }
    }

    /// Serialize quantum circuit metadata, actual gate list, and shots to JSON.
    pub fn serialize_circuit(
        &self,
        circuit: &QuantumCircuit,
        shots: u32,
    ) -> Result<[u8; 1024], QPUBridgeError> {
        use core::fmt::Write;
        let endpoint_len = self
            .auth_manager
            .api_config
            .endpoint
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.auth_manager.api_config.endpoint.len());
        let endpoint_str = core::str::from_utf8(&self.auth_manager.api_config.endpoint[..endpoint_len])
            .unwrap_or("unconfigured");
        let circuit_type_name = match circuit.circuit_type {
            QuantumCircuitType::Hamiltonian => "Hamiltonian",
            QuantumCircuitType::StatePreparation => "StatePreparation",
            QuantumCircuitType::Measurement => "Measurement",
            QuantumCircuitType::General => "General",
            QuantumCircuitType::VQE => "VQE",
            QuantumCircuitType::QAOA => "QAOA",
        };
        let gate_count = core::cmp::min(circuit.depth as usize, circuit.gates.len());
        let mut gates_json = String::from("[");
        for (i, gate) in circuit.gates.iter().take(gate_count).enumerate() {
            if i > 0 {
                gates_json.push(',');
            }
            let gname = match gate.gate_type {
                QuantumGateType::H => "H",
                QuantumGateType::X => "X",
                QuantumGateType::Y => "Y",
                QuantumGateType::Z => "Z",
                QuantumGateType::CNOT => "CNOT",
                QuantumGateType::RX => "RX",
                QuantumGateType::RY => "RY",
                QuantumGateType::RZ => "RZ",
                QuantumGateType::CZ => "CZ",
            };
            let _ = write!(
                &mut gates_json,
                "{{\"op\":\"{}\",\"t\":{},\"c\":{},\"p0\":{:.4}}}",
                gname, gate.target_qubit, gate.control_qubit, gate.parameters[0]
            );
            if gates_json.len() > 700 {
                break;
            }
        }
        gates_json.push(']');

        let mut json_buffer = [0u8; 1024];
        let json_str = format!(
            "{{\"endpoint\":\"{}\",\"circuit_type\":\"{}\",\"num_qubits\":{},\"depth\":{},\"shots\":{},\"gates\":{}}}",
            endpoint_str, circuit_type_name, circuit.num_qubits, circuit.depth, shots, gates_json
        );
        let copy_len = core::cmp::min(json_str.len(), 1024);
        json_buffer[..copy_len].copy_from_slice(&json_str.as_bytes()[..copy_len]);

        Ok(json_buffer)
    }

    /// Get current timestamp in microseconds
    fn get_timestamp(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros() as u64
    }

    /// Get performance metrics
    pub fn get_metrics(&self) -> &QPUMetrics {
        &self.metrics
    }

    /// Check connection status
    pub fn is_connected(&self) -> bool {
        matches!(
            self.connection_state.status,
            QPUConnectionStatus::Connected | QPUConnectionStatus::Ready
        )
    }

    /// Get job queue status
    pub fn get_job_status(&self) -> QPUJobStatus {
        self.job_manager.submission_state.into()
    }
}

impl QPUConnectionState {
    #[inline(always)]
    /// Returns the default `QPUConnectionState`.
    pub const fn default() -> Self {
        Self {
            status: QPUConnectionStatus::Disconnected,
            last_connection: 0,
            retry_count: 0,
            timeout_seconds: 30,
        }
    }
}

impl QPUAuthManager {
    #[inline(always)]
    /// Default state.
    pub fn default() -> Self {
        Self {
            auth_hash: [0u8; 32],
            api_config: QPUAPIConfig::default(),
            crypto_context: FiduciaryCrypto::new(),
            auth_state: QPUAuthState::Unauthenticated,
        }
    }

    /// Initializes the component; error propagates.
    pub fn initialize(
        &mut self,
        api_endpoint: &[u8],
        auth_token: &[u8],
    ) -> Result<(), QPUBridgeError> {
        // Copy API endpoint
        let mut endpoint_array = [0u8; 256];
        let copy_len = core::cmp::min(api_endpoint.len(), 256);
        endpoint_array[..copy_len].copy_from_slice(&api_endpoint[..copy_len]);

        self.api_config = QPUAPIConfig {
            endpoint: endpoint_array,
            version: 1,
            timeout: 30,
            max_retries: 3,
            remote_enabled: false,
        };

        // Hash authentication token
        self.auth_hash = self
            .crypto_context
            .hash_token(auth_token)
            .map_err(|_| QPUBridgeError::AuthenticationFailed)?;

        Ok(())
    }

    /// Authenticates the QPU connection; fails closed if endpoint or token hash is unset.
    pub fn authenticate(&mut self) -> Result<(), QPUBridgeError> {
        if self.api_config.endpoint[0] == 0 || self.auth_hash == [0u8; 32] {
            self.auth_state = QPUAuthState::Unauthenticated;
            return Err(QPUBridgeError::AuthenticationFailed);
        }
        self.auth_state = QPUAuthState::Authenticated;
        Ok(())
    }

    /// Creates `auth-header`.
    pub fn create_auth_header(&self) -> Result<[u8; 256], QPUBridgeError> {
        let mut header = [0u8; 256];
        let mut hex_token = String::with_capacity(64);
        for byte in &self.auth_hash {
            use core::fmt::Write;
            let _ = write!(&mut hex_token, "{:02x}", byte);
        }
        let auth_str = format!("Authorization: Bearer qpu_{}", hex_token);
        let copy_len = core::cmp::min(auth_str.len(), 256);
        header[..copy_len].copy_from_slice(&auth_str.as_bytes()[..copy_len]);
        Ok(header)
    }
}

impl QPUAPIConfig {
    #[inline(always)]
    /// Default state.
    pub const fn default() -> Self {
        Self {
            endpoint: [0u8; 256],
            version: 1,
            timeout: 30,
            max_retries: 3,
            remote_enabled: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_null_and_short_input_guards() {
        let bridge = QPUBridgeManager::new();
        let null_params = QPUJobSubmissionParams {
            job_type: QPUJobType::QuantumCircuitExecution,
            priority: QPUJobPriority::Normal,
            input_data: ptr::null(),
            input_size: 16,
            expected_output_size: 16,
            timeout: 10,
        };
        assert_eq!(
            bridge.prepare_circuit_execution(null_params).err(),
            Some(QPUBridgeError::InvalidInput)
        );

        let short_buf = [1u8; 4];
        let short_params = QPUJobSubmissionParams {
            job_type: QPUJobType::VariationalQuantumEigensolver,
            priority: QPUJobPriority::Normal,
            input_data: short_buf.as_ptr(),
            input_size: short_buf.len(),
            expected_output_size: 16,
            timeout: 10,
        };
        assert_eq!(
            bridge.prepare_vqe_circuit(short_params).err(),
            Some(QPUBridgeError::InvalidInput)
        );
    }

    #[test]
    fn test_optional_remote_ibm_fails_closed() {
        let mut bridge = QPUBridgeManager::new();
        // Empty config rejected
        assert_eq!(
            bridge.initialize(b"", b"tok"),
            Err(QPUBridgeError::InvalidConfiguration)
        );

        bridge
            .initialize(b"https://api.quantum.ibm.com", b"secret-token")
            .unwrap();
        bridge.connect().unwrap();

        let mut buf = [0u8; 8];
        buf[0..4].copy_from_slice(&2u32.to_le_bytes());
        buf[4..8].copy_from_slice(&4u32.to_le_bytes());

        // Remote submission is disabled by default -> fail closed with InvalidConfiguration
        let err = bridge
            .submit_job(QPUJobSubmissionParams {
                job_type: QPUJobType::QuantumCircuitExecution,
                priority: QPUJobPriority::Normal,
                input_data: buf.as_ptr(),
                input_size: buf.len(),
                expected_output_size: 64,
                timeout: 10,
            })
            .unwrap_err();
        assert_eq!(err, QPUBridgeError::InvalidConfiguration);

        // Even when explicitly enabled, no live HTTP transport is attached -> NetworkError (never fake Ok)
        bridge.enable_remote_submission(true);
        let err2 = bridge
            .submit_job(QPUJobSubmissionParams {
                job_type: QPUJobType::QuantumCircuitExecution,
                priority: QPUJobPriority::Normal,
                input_data: buf.as_ptr(),
                input_size: buf.len(),
                expected_output_size: 64,
                timeout: 10,
            })
            .unwrap_err();
        assert_eq!(err2, QPUBridgeError::NetworkError);
    }

    #[test]
    fn test_job_lifecycle_transitions_and_circuit_serialization() {
        let mut bridge = QPUBridgeManager::new();
        bridge
            .initialize(b"https://api.quantum.ibm.com", b"secret-token")
            .unwrap();

        // Queued -> Running -> Completed
        let job_id = bridge.job_manager.allocate_job_slot().unwrap();
        // Cannot skip Running to Completed
        assert_eq!(
            bridge.mark_job_completed(&job_id, ptr::null(), 0),
            Err(QPUBridgeError::InvalidInput)
        );
        bridge.mark_job_running(&job_id).unwrap();
        let payload = [42u8; 16];
        bridge
            .mark_job_completed(&job_id, payload.as_ptr(), payload.len())
            .unwrap();
        let res = bridge.get_job_result(&job_id).unwrap();
        assert!(res.success);
        assert_eq!(res.result_size, 16);

        // Serialize circuit includes real endpoint, circuit type, gates, and shots
        let mut circuit = QuantumCircuit::from_params(&QuantumCircuitParams {
            circuit_type: QuantumCircuitType::VQE,
            num_qubits: 2,
            depth: 2,
            parameters: [0.0; 64],
        })
        .unwrap();
        circuit.gates[0] = QuantumGate {
            gate_type: QuantumGateType::RY,
            target_qubit: 0,
            control_qubit: 0,
            parameters: [1.25, 0.0, 0.0, 0.0],
        };
        circuit.gates[1] = QuantumGate {
            gate_type: QuantumGateType::CNOT,
            target_qubit: 1,
            control_qubit: 0,
            parameters: [0.0; 4],
        };
        let buf = bridge.serialize_circuit(&circuit, 2048).unwrap();
        let s = core::str::from_utf8(&buf)
            .unwrap()
            .trim_end_matches('\0');
        assert!(s.contains("\"endpoint\":\"https://api.quantum.ibm.com\""));
        assert!(s.contains("\"circuit_type\":\"VQE\""));
        assert!(s.contains("\"shots\":2048"));
        assert!(s.contains("\"op\":\"RY\""));
        assert!(s.contains("\"op\":\"CNOT\""));
    }
}
