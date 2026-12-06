// Part of the cryptographic_library module (split from the former mod.rs monolith
// per CLAUDE.md §11 — pure code motion, no behaviour change).
//
// Signature storage, audit log, and performance optimization metrics.
use super::super::*;

/// Signature storage
pub struct SignatureStorage {
    signatures: HashMap<String, Signature>,
    verification_records: HashMap<String, VerificationRecord>,
    pub(in crate::specialized_libs::cryptographic_library) audit_log: SignatureAuditLog,
}

/// Signature record
#[derive(Debug, Clone)]
pub struct SignatureRecord {
    pub signature_id: String,
    pub key_id: String,
    pub algorithm: KeyAlgorithm,
    pub data_hash: Vec<u8>,
    pub signature: Vec<u8>,
    pub timestamp: u64,
    pub metadata: SignatureMetadata,
}

/// Signature metadata
#[derive(Debug, Clone)]
pub struct SignatureMetadata {
    pub signer_id: String,
    pub purpose: String,
    pub context: Vec<String>,
    pub validity_period: Option<(u64, u64)>,
}

/// Verification record
#[derive(Debug, Clone)]
pub struct VerificationRecord {
    pub verification_id: String,
    pub signature_id: String,
    pub verifier_id: String,
    pub result: VerificationResult,
    pub timestamp: u64,
}

/// Verification result
#[derive(Debug, Clone)]
pub struct VerificationResult {
    pub valid: bool,
    pub error_message: Option<String>,
    pub verification_time: u64,
    pub confidence: f64,
}

/// Signature audit log
pub struct SignatureAuditLog {
    entries: Vec<SignatureAuditEntry>,
    retention_policy: RetentionPolicy,
}

/// Signature audit entry
#[derive(Debug, Clone)]
pub struct SignatureAuditEntry {
    pub entry_id: String,
    pub timestamp: u64,
    pub signature_id: String,
    pub operation: SignatureOperation,
    pub user_id: String,
    pub ip_address: String,
    pub success: bool,
}

/// Signature operations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SignatureOperation {
    Sign,
    Verify,
    Revoke,
    Renew,
}

/// Signature performance optimizer
pub struct SignaturePerformanceOptimizer {
    optimization_strategies: Vec<SignatureOptimizationStrategy>,
    performance_metrics: SignaturePerformanceMetrics,
}

/// Signature optimization strategies
#[derive(Debug, Clone, PartialEq)]
pub enum SignatureOptimizationStrategy {
    BatchSigning,
    Precomputation,
    ParallelVerification,
    Caching,
    HardwareAcceleration,
}

/// Signature performance metrics
#[derive(Debug, Clone)]
pub struct SignaturePerformanceMetrics {
    pub average_signing_time: f64,
    pub average_verification_time: f64,
    pub throughput: f64,
    pub error_rate: f64,
    pub cache_hit_rate: f64,
}

impl SignatureStorage {
    /// Creates empty signature storage (HashMap + audit log).
    pub fn new() -> Self {
        Self {
            signatures: HashMap::new(),
            verification_records: HashMap::new(),
            audit_log: SignatureAuditLog::new(),
        }
    }

    /// No-op returning `Ok(())` — in-memory storage needs no setup.
    pub fn initialize(&mut self) -> Result<(), CryptographicError> {
        Ok(())
    }

    /// Stores `signature` keyed by `signature_id`.
    pub fn store_signature(&mut self, signature: Signature) -> Result<(), CryptographicError> {
        self.signatures
            .insert(signature.signature_id.clone(), signature);
        Ok(())
    }

    /// Appends a verification record to the audit trail.
    pub fn store_verification_record(
        &mut self,
        record: VerificationRecord,
    ) -> Result<(), CryptographicError> {
        self.verification_records
            .insert(record.verification_id.clone(), record);
        Ok(())
    }
}

impl SignatureAuditLog {
    /// Creates an empty audit log.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            retention_policy: RetentionPolicy {
                retention_days: 365,
                auto_delete: true,
                archive_before_delete: true,
            },
        }
    }

    /// Record a signature operation (sign, verify, revoke, renew).
    pub fn log_entry(
        &mut self,
        signature_id: &str,
        operation: SignatureOperation,
        user_id: &str,
        success: bool,
    ) {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let entry = SignatureAuditEntry {
            entry_id: format!("sig_{}_{}", timestamp, self.entries.len()),
            timestamp,
            signature_id: signature_id.to_string(),
            operation,
            user_id: user_id.to_string(),
            ip_address: String::new(),
            success,
        };
        self.entries.push(entry);
        let cutoff =
            timestamp.saturating_sub((self.retention_policy.retention_days as u64) * 86400);
        self.entries.retain(|e| e.timestamp >= cutoff);
    }

    /// Number of logged entries.
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Iterate over entries.
    pub fn entries(&self) -> &[SignatureAuditEntry] {
        &self.entries
    }
}

impl SignaturePerformanceOptimizer {
    /// Creates a zeroed performance optimizer.
    pub fn new() -> Self {
        Self {
            optimization_strategies: vec![
                SignatureOptimizationStrategy::BatchSigning,
                SignatureOptimizationStrategy::Caching,
            ],
            performance_metrics: SignaturePerformanceMetrics::new(),
        }
    }

    /// No-op returning `Ok(())`.
    pub fn initialize(&mut self) -> Result<(), CryptographicError> {
        Ok(())
    }

    /// Get the configured optimization strategies.
    pub fn optimization_strategies(&self) -> &[SignatureOptimizationStrategy] {
        &self.optimization_strategies
    }

    /// Add an optimization strategy if not already present.
    pub fn add_optimization_strategy(&mut self, strategy: SignatureOptimizationStrategy) {
        if !self.optimization_strategies.contains(&strategy) {
            self.optimization_strategies.push(strategy);
        }
    }

    /// Record a signing operation duration (milliseconds) and update running averages.
    pub fn record_signing_time(&mut self, duration_ms: f64) {
        let m = &mut self.performance_metrics;
        if m.average_signing_time == 0.0 {
            m.average_signing_time = duration_ms;
        } else {
            // Exponential moving average for lightweight online tracking
            m.average_signing_time = 0.9 * m.average_signing_time + 0.1 * duration_ms;
        }
        if duration_ms > 0.0 {
            m.throughput = 1000.0 / m.average_signing_time;
        }
    }

    /// Record a verification operation duration (milliseconds).
    pub fn record_verification_time(&mut self, duration_ms: f64) {
        let m = &mut self.performance_metrics;
        if m.average_verification_time == 0.0 {
            m.average_verification_time = duration_ms;
        } else {
            m.average_verification_time = 0.9 * m.average_verification_time + 0.1 * duration_ms;
        }
    }

    /// Record an error (failed sign/verify).
    pub fn record_error(&mut self) {
        let m = &mut self.performance_metrics;
        // Simple error rate approximation — incrementally adjusted
        m.error_rate = 0.95 * m.error_rate + 0.05;
    }

    /// Get a snapshot of the current performance metrics.
    pub fn metrics(&self) -> &SignaturePerformanceMetrics {
        &self.performance_metrics
    }
}

impl SignaturePerformanceMetrics {
    /// Creates zeroed `SignaturePerformanceMetrics`.
    pub fn new() -> Self {
        Self {
            average_signing_time: 0.0,
            average_verification_time: 0.0,
            throughput: 0.0,
            error_rate: 0.0,
            cache_hit_rate: 0.0,
        }
    }
}
