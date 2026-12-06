// Part of the cryptographic_library module (split from the former mod.rs monolith
// per CLAUDE.md §11 — pure code motion, no behaviour change).
use super::super::*;
use super::dispatch::{
    dispatch_sign, dispatch_sign_archival_root, dispatch_verify, dispatch_verify_archival_root,
};
use super::storage::{
    SignatureOperation, SignaturePerformanceOptimizer, SignatureStorage, VerificationRecord,
    VerificationResult,
};
use crate::crypto::network::slh_dsa::ArchivalSealHeader;

/// Signature engine for digital signatures
pub struct SignatureEngine {
    signing_algorithms: HashMap<KeyAlgorithm, SigningAlgorithm>,
    verification_algorithms: HashMap<KeyAlgorithm, VerificationAlgorithm>,
    pub(in crate::specialized_libs::cryptographic_library) signature_storage: SignatureStorage,
    pub(in crate::specialized_libs::cryptographic_library) performance_optimizer:
        SignaturePerformanceOptimizer,
}

/// Signing algorithms
#[derive(Debug, Clone)]
pub struct SigningAlgorithm {
    pub algorithm_id: String,
    pub key_algorithm: KeyAlgorithm,
    pub hash_function: String,
    pub parameters: SigningParameters,
}

/// Signing parameters
#[derive(Debug, Clone)]
pub struct SigningParameters {
    pub padding: Option<String>,
    pub salt_length: Option<usize>,
    pub deterministic: bool,
    pub custom_params: HashMap<String, Vec<u8>>,
}

/// Verification algorithm configuration
#[derive(Debug, Clone)]
pub struct VerificationAlgorithmConfig {
    pub algorithm_id: String,
    pub key_algorithm: KeyAlgorithm,
    pub hash_function: String,
    pub parameters: VerificationParameters,
}

/// Verification parameters
#[derive(Debug, Clone)]
pub struct VerificationParameters {
    pub strict_verification: bool,
    pub allow_weak_hashes: bool,
    pub custom_params: HashMap<String, Vec<u8>>,
}

impl SignatureEngine {
    /// Creates the engine with fresh storage, audit log, and performance optimizer.
    pub fn new() -> Self {
        Self {
            signing_algorithms: HashMap::new(),
            verification_algorithms: HashMap::new(),
            signature_storage: SignatureStorage::new(),
            performance_optimizer: SignaturePerformanceOptimizer::new(),
        }
    }

    /// Initializes storage and optimizer; `CryptographicError` propagates.
    pub fn initialize(&mut self) -> Result<(), CryptographicError> {
        self.signature_storage.initialize()?;
        self.performance_optimizer.initialize()?;
        Ok(())
    }

    /// Register a signing algorithm configuration.
    pub fn add_signing_algorithm(&mut self, algorithm: SigningAlgorithm) {
        self.signing_algorithms
            .insert(algorithm.key_algorithm, algorithm);
    }

    /// Look up a signing algorithm by key algorithm.
    pub fn get_signing_algorithm(&self, algorithm: &KeyAlgorithm) -> Option<&SigningAlgorithm> {
        self.signing_algorithms.get(algorithm)
    }

    /// Iterate over all registered signing algorithms.
    pub fn list_signing_algorithms(&self) -> impl Iterator<Item = &SigningAlgorithm> {
        self.signing_algorithms.values()
    }

    /// Register a verification algorithm configuration.
    pub fn add_verification_algorithm(
        &mut self,
        key_algorithm: KeyAlgorithm,
        algorithm: VerificationAlgorithm,
    ) {
        self.verification_algorithms
            .insert(key_algorithm, algorithm);
    }

    /// Look up a verification algorithm by key algorithm.
    pub fn get_verification_algorithm(
        &self,
        algorithm: &KeyAlgorithm,
    ) -> Option<&VerificationAlgorithm> {
        self.verification_algorithms.get(algorithm)
    }

    /// Iterate over all registered verification algorithms.
    pub fn list_verification_algorithms(&self) -> impl Iterator<Item = &VerificationAlgorithm> {
        self.verification_algorithms.values()
    }

    /// Signs `data` per the key's algorithm (ML-DSA-44/65/87, SLH-DSA, QECP, Ed25519; ECDSA/RSA behind `interop-crypto`); stores the signature, audits, and records timing.
    pub fn sign_data(
        &mut self,
        private_key: &Key,
        data: &[u8],
    ) -> Result<Signature, CryptographicError> {
        let start_time = std::time::Instant::now();
        let signature_data = dispatch_sign(private_key, data)?;
        self.record_signed(private_key, data, signature_data, start_time)
    }

    /// Verifies `signature` over `data` under `public_key` using real algorithm dispatch; records verification + audit entries honestly.
    pub fn verify_signature(
        &mut self,
        public_key: &Key,
        signature: &Signature,
        data: &[u8],
    ) -> Result<bool, CryptographicError> {
        let start_time = std::time::Instant::now();
        let is_valid = dispatch_verify(public_key, signature, data)?;
        self.record_verified(signature, is_valid, start_time)?;
        Ok(is_valid)
    }

    /// Seals an [`ArchivalSealHeader`] deterministically under an SLH-DSA / SPHINCS+ private key.
    pub fn sign_archival_root(
        &mut self,
        private_key: &Key,
        header: &ArchivalSealHeader,
    ) -> Result<Signature, CryptographicError> {
        let start_time = std::time::Instant::now();
        let signature_data = dispatch_sign_archival_root(private_key, header)?;
        let msg = header.canonical_message();
        self.record_signed(private_key, &msg, signature_data, start_time)
    }

    /// Verifies an [`ArchivalSealHeader`] signature deterministically under an SLH-DSA / SPHINCS+ public key.
    pub fn verify_archival_root(
        &mut self,
        public_key: &Key,
        header: &ArchivalSealHeader,
        signature: &Signature,
    ) -> Result<bool, CryptographicError> {
        let start_time = std::time::Instant::now();
        let is_valid = dispatch_verify_archival_root(public_key, header, signature)?;
        self.record_verified(signature, is_valid, start_time)?;
        Ok(is_valid)
    }

    fn record_signed(
        &mut self,
        private_key: &Key,
        data: &[u8],
        signature_data: Vec<u8>,
        start_time: std::time::Instant,
    ) -> Result<Signature, CryptographicError> {
        let signature = Signature {
            signature_id: format!(
                "sig_{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
            ),
            key_id: private_key.key_id.clone(),
            algorithm: private_key.key_algorithm,
            data: data.to_vec(),
            signature: signature_data,
            timestamp: start_time.elapsed().as_millis() as u64,
        };

        self.signature_storage.store_signature(signature.clone())?;
        self.signature_storage.audit_log.log_entry(
            &signature.signature_id,
            SignatureOperation::Sign,
            "system",
            true,
        );
        self.performance_optimizer
            .record_signing_time(start_time.elapsed().as_millis() as f64);

        Ok(signature)
    }

    fn record_verified(
        &mut self,
        signature: &Signature,
        is_valid: bool,
        start_time: std::time::Instant,
    ) -> Result<(), CryptographicError> {
        let verification_record = VerificationRecord {
            verification_id: format!(
                "verif_{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
            ),
            signature_id: signature.signature_id.clone(),
            verifier_id: "system".to_string(),
            result: VerificationResult {
                valid: is_valid,
                error_message: None,
                verification_time: start_time.elapsed().as_millis() as u64,
                confidence: 1.0,
            },
            timestamp: start_time.elapsed().as_millis() as u64,
        };

        self.signature_storage
            .store_verification_record(verification_record)?;
        self.signature_storage.audit_log.log_entry(
            &signature.signature_id,
            SignatureOperation::Verify,
            "system",
            is_valid,
        );
        self.performance_optimizer
            .record_verification_time(start_time.elapsed().as_millis() as f64);
        if !is_valid {
            self.performance_optimizer.record_error();
        }
        Ok(())
    }
}
