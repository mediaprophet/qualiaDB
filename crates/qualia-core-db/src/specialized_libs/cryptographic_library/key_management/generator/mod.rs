// Part of the cryptographic_library::key_management module (split per CLAUDE.md
// §11 — pure code motion, no behaviour change).
//
// Key generation: entropy sourcing, per-algorithm key material generation
// (ML-DSA / ML-KEM / SLH-DSA / RSA / ECDSA / EdDSA / symmetric), public-key
// derivation, and the associated key-quality assessment types.
use crate::specialized_libs::cryptographic_library::*;

mod dispatch;
mod metrics;
mod x25519;

pub use metrics::*;

/// Key generator
pub struct KeyGenerator {
    generation_algorithms: HashMap<KeyAlgorithm, GenerationAlgorithm>,
    entropy_sources: Vec<EntropySource>,
    selected_entropy_source: Option<EntropySource>,
    pub(in crate::specialized_libs::cryptographic_library) quality_metrics: KeyQualityMetrics,
}

impl KeyGenerator {
    /// Creates a generator with default entropy sources and algorithm registry.
    pub fn new() -> Self {
        Self {
            generation_algorithms: HashMap::new(),
            entropy_sources: vec![
                EntropySource::HardwareRNG,
                EntropySource::OSRandom,
                EntropySource::Quantum,
            ],
            selected_entropy_source: None,
            quality_metrics: KeyQualityMetrics::new(),
        }
    }

    /// Populates the generation-algorithm registry; `CryptographicError` propagates.
    pub fn initialize(&mut self) -> Result<(), CryptographicError> {
        for alg in [
            KeyAlgorithm::MLDSA,
            KeyAlgorithm::MLDSA87,
            KeyAlgorithm::MlDsa44,
            KeyAlgorithm::QECP,
            KeyAlgorithm::Kyber,
            KeyAlgorithm::MLKEM1024,
            KeyAlgorithm::NTRU,
            KeyAlgorithm::MlKem512,
            KeyAlgorithm::MlKem768,
            KeyAlgorithm::MlKem1024,
            KeyAlgorithm::SPHINCS,
            KeyAlgorithm::SlhDsaSha2_128s,
            KeyAlgorithm::SlhDsaSha2_128f,
            KeyAlgorithm::SlhDsaSha2_192s,
            KeyAlgorithm::SlhDsaSha2_192f,
            KeyAlgorithm::SlhDsaSha2_256s,
            KeyAlgorithm::SlhDsaSha2_256f,
            KeyAlgorithm::SlhDsaShake128s,
            KeyAlgorithm::SlhDsaShake128f,
            KeyAlgorithm::SlhDsaShake192s,
            KeyAlgorithm::SlhDsaShake192f,
            KeyAlgorithm::SlhDsaShake256s,
            KeyAlgorithm::SlhDsaShake256f,
            KeyAlgorithm::RSA,
            KeyAlgorithm::ECDSA,
            KeyAlgorithm::EdDSA,
            KeyAlgorithm::AES,
            KeyAlgorithm::ChaCha20,
            KeyAlgorithm::X25519,
        ] {
            self.generation_algorithms
                .insert(alg, GenerationAlgorithm::new(alg));
        }
        Ok(())
    }

    /// Set the preferred entropy source for key generation.
    pub fn set_entropy_source(&mut self, source: EntropySource) {
        self.selected_entropy_source = Some(source);
    }

    /// Get the currently selected entropy source, if any.
    pub fn get_entropy_source(&self) -> Option<&EntropySource> {
        self.selected_entropy_source.as_ref()
    }

    /// List the available entropy sources by name.
    pub fn list_entropy_sources(&self) -> Vec<String> {
        self.entropy_sources
            .iter()
            .map(|s| format!("{:?}", s))
            .collect()
    }

    /// Generate random key data of the requested size using the selected
    /// entropy source. For `OSRandom` the bytes are drawn from the OS CSPRNG (`rand::random()`).
    /// For `HardwareRNG` and `Quantum`, the generator fails closed honestly when physical
    /// hardware entropy devices are unattached, preventing security illusions.
    pub fn generate_key_data(&mut self, key_size: usize) -> Result<Vec<u8>, CryptographicError> {
        let source = self
            .selected_entropy_source
            .clone()
            .unwrap_or(EntropySource::OSRandom);

        if !self.entropy_sources.contains(&source) {
            return Err(CryptographicError::SecurityError(format!(
                "selected entropy source {:?} is not available",
                source
            )));
        }

        let mut data = vec![0u8; key_size];
        match source {
            EntropySource::OSRandom => {
                for byte in data.iter_mut() {
                    *byte = rand::random();
                }
            }
            EntropySource::HardwareRNG => {
                return Err(CryptographicError::SecurityError(
                    "Hardware RNG source unavailable: dedicated hardware TRNG driver not attached"
                        .to_string(),
                ));
            }
            EntropySource::Quantum => {
                return Err(CryptographicError::SecurityError(
                    "Quantum RNG source unavailable: physical quantum entropy source unattached"
                        .to_string(),
                ));
            }
            _ => {
                return Err(CryptographicError::SecurityError(format!(
                    "entropy source {:?} not supported for raw key generation",
                    source
                )));
            }
        }

        // Update quality metrics with a simple entropy estimate (8 bits/byte ideal).
        self.quality_metrics.entropy_score = if key_size > 0 { 8.0 } else { 0.0 };

        Ok(data)
    }

    /// Generates a `Key` under `algorithm` at `security_level`; `UnsupportedAlgorithm` when unregistered.
    pub fn generate_key(
        &mut self,
        key_id: String,
        key_type: KeyType,
        algorithm: KeyAlgorithm,
        security_level: SecurityLevel,
    ) -> Result<Key, CryptographicError> {
        let generation_algorithm = self.generation_algorithms.get(&algorithm).ok_or_else(|| {
            CryptographicError::UnsupportedAlgorithm("Algorithm not supported".to_string())
        })?;

        let key_data =
            dispatch::generate_algorithm_key_data(generation_algorithm, security_level.clone())?;

        let metadata = KeyMetadata {
            key_id: key_id.clone(),
            key_type: key_type.clone(),
            key_algorithm: algorithm,
            key_size: key_data.len(),
            created_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            expires_at: 0,
            last_used: 0,
            usage_count: 0,
            security_level,
            access_level: AccessLevel::Secret,
        };

        Ok(Key {
            key_id,
            key_type,
            key_algorithm: algorithm,
            key_data,
            metadata,
        })
    }

    /// Derives the public key from `private_key`.
    pub fn derive_public_key(
        &mut self,
        private_key: &Key,
        public_key_id: String,
    ) -> Result<Key, CryptographicError> {
        let public_key_data = dispatch::derive_public_key_data(private_key)?;

        let metadata = KeyMetadata {
            key_id: public_key_id.clone(),
            key_type: KeyType::Public,
            key_algorithm: private_key.key_algorithm,
            key_size: public_key_data.len(),
            created_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            expires_at: 0,
            last_used: 0,
            usage_count: 0,
            security_level: private_key.metadata.security_level.clone(),
            access_level: AccessLevel::Public,
        };

        Ok(Key {
            key_id: public_key_id,
            key_type: KeyType::Public,
            key_algorithm: private_key.key_algorithm,
            key_data: public_key_data,
            metadata,
        })
    }
}
