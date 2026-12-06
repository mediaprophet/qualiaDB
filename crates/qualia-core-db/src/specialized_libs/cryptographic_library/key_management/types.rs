// Part of the cryptographic_library::key_management module (split per CLAUDE.md
// §11 — pure code motion, no behaviour change).
//
// Shared key-model value types used across the key-management submodules
// (zones, metadata, algorithm/level enums), generic retention policy, and
// zeroize-on-drop secret custody wrapper.
use super::*;
use crate::crypto::network::slh_dsa::SlhDsaVariant;
use core::fmt;
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Key zone for different key types
#[derive(Debug, Clone)]
pub struct KeyZone {
    pub zone_id: String,
    pub zone_type: KeyZoneType,
    pub capacity: u64,
    pub keys: HashMap<String, KeyMetadata>,
    pub access_pattern: AccessPattern,
}

/// Key zone types
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum KeyZoneType {
    /// ML-DSA keys for post-quantum signatures
    MLDSA,
    /// Traditional keys for compatibility
    Traditional,
    /// Symmetric keys for encryption
    Symmetric,
    /// Key exchange keys
    KeyExchange,
    /// Temporary keys for sessions
    Session,
    /// Backup keys for recovery
    Backup,
    /// Hardware security module keys
    HSM,
}

/// Key metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyMetadata {
    pub key_id: String,
    pub key_type: KeyType,
    pub key_algorithm: KeyAlgorithm,
    pub key_size: usize,
    pub created_at: u64,
    pub expires_at: u64,
    pub last_used: u64,
    pub usage_count: u64,
    pub security_level: SecurityLevel,
    pub access_level: AccessLevel,
}

/// Key types
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum KeyType {
    Private,
    Public,
    Symmetric,
    Shared,
    Master,
    Derived,
}

/// Key algorithms
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum KeyAlgorithm {
    /// Post-quantum & hybrid algorithms (legacy variants preserved)
    MLDSA,
    MLDSA87,
    QECP,
    Kyber,
    MLKEM1024,
    NTRU,
    SPHINCS,
    /// Canonical FIPS 203 ML-KEM variants
    MlKem512,
    MlKem768,
    MlKem1024,
    /// Canonical FIPS 204 ML-DSA-44 variant
    MlDsa44,
    /// Canonical FIPS 205 SLH-DSA variants (all 12 parameter sets)
    SlhDsaSha2_128s,
    SlhDsaSha2_128f,
    SlhDsaSha2_192s,
    SlhDsaSha2_192f,
    SlhDsaSha2_256s,
    SlhDsaSha2_256f,
    SlhDsaShake128s,
    SlhDsaShake128f,
    SlhDsaShake192s,
    SlhDsaShake192f,
    SlhDsaShake256s,
    SlhDsaShake256f,
    /// Traditional algorithms
    RSA,
    ECDSA,
    EdDSA,
    /// Symmetric algorithms
    AES,
    ChaCha20,
    /// Hash algorithms
    SHA256,
    SHA512,
    BLAKE3,
    /// Explicit DH key; never accepted by signing dispatch.
    X25519,
}

impl KeyAlgorithm {
    /// Maps canonical SLH-DSA variants (and legacy `SPHINCS` -> `Sha2_256s`) to [`SlhDsaVariant`].
    pub const fn as_slh_dsa_variant(self) -> Option<SlhDsaVariant> {
        match self {
            Self::SPHINCS | Self::SlhDsaSha2_256s => Some(SlhDsaVariant::Sha2_256s),
            Self::SlhDsaSha2_128s => Some(SlhDsaVariant::Sha2_128s),
            Self::SlhDsaSha2_128f => Some(SlhDsaVariant::Sha2_128f),
            Self::SlhDsaSha2_192s => Some(SlhDsaVariant::Sha2_192s),
            Self::SlhDsaSha2_192f => Some(SlhDsaVariant::Sha2_192f),
            Self::SlhDsaSha2_256f => Some(SlhDsaVariant::Sha2_256f),
            Self::SlhDsaShake128s => Some(SlhDsaVariant::Shake128s),
            Self::SlhDsaShake128f => Some(SlhDsaVariant::Shake128f),
            Self::SlhDsaShake192s => Some(SlhDsaVariant::Shake192s),
            Self::SlhDsaShake192f => Some(SlhDsaVariant::Shake192f),
            Self::SlhDsaShake256s => Some(SlhDsaVariant::Shake256s),
            Self::SlhDsaShake256f => Some(SlhDsaVariant::Shake256f),
            _ => None,
        }
    }

    /// True if `self` is a key-agreement / KEM algorithm that cannot sign or verify.
    pub const fn is_key_agreement(self) -> bool {
        matches!(
            self,
            Self::X25519
                | Self::Kyber
                | Self::MLKEM1024
                | Self::NTRU
                | Self::MlKem512
                | Self::MlKem768
                | Self::MlKem1024
        )
    }
}

/// Zeroize-on-drop secret key custody container with redacted `Debug`.
///
/// Wraps [`Key`] material without adding `Drop` directly to [`Key`], preserving
/// field-move callers (e.g. `publisher_tests.rs`).
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct ZeroizedKeyContainer {
    #[zeroize(skip)]
    key_id: String,
    #[zeroize(skip)]
    key_type: KeyType,
    #[zeroize(skip)]
    key_algorithm: KeyAlgorithm,
    key_data: Vec<u8>,
    #[zeroize(skip)]
    metadata: KeyMetadata,
}

impl fmt::Debug for ZeroizedKeyContainer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ZeroizedKeyContainer")
            .field("key_id", &self.key_id)
            .field("key_type", &self.key_type)
            .field("key_algorithm", &self.key_algorithm)
            .field("key_data", &"[REDACTED]")
            .finish()
    }
}

impl From<Key> for ZeroizedKeyContainer {
    fn from(key: Key) -> Self {
        Self::new(key)
    }
}

impl ZeroizedKeyContainer {
    /// Moves `key` into a zeroize-on-drop custody container.
    pub fn new(key: Key) -> Self {
        Self {
            key_id: key.key_id,
            key_type: key.key_type,
            key_algorithm: key.key_algorithm,
            key_data: key.key_data,
            metadata: key.metadata,
        }
    }

    /// Key identifier.
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// Key role/type.
    pub fn key_type(&self) -> &KeyType {
        &self.key_type
    }

    /// Key algorithm.
    pub fn key_algorithm(&self) -> KeyAlgorithm {
        self.key_algorithm
    }

    /// Borrowed raw key material bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.key_data
    }

    /// Key metadata.
    pub fn metadata(&self) -> &KeyMetadata {
        &self.metadata
    }

    /// Clones a [`Key`] view out of this container.
    pub fn to_key(&self) -> Key {
        Key {
            key_id: self.key_id.clone(),
            key_type: self.key_type.clone(),
            key_algorithm: self.key_algorithm,
            key_data: self.key_data.clone(),
            metadata: self.metadata.clone(),
        }
    }
}

/// Security levels
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SecurityLevel {
    Low,
    Medium,
    High,
    Critical,
    TopSecret,
}

/// Access levels
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AccessLevel {
    Public,
    Internal,
    Confidential,
    Secret,
    TopSecret,
}

/// Access patterns for optimization
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AccessPattern {
    Frequent,
    Occasional,
    Rare,
    Emergency,
    Batch,
}

/// Retention policy
pub struct RetentionPolicy {
    pub retention_days: u32,
    pub auto_delete: bool,
    pub archive_before_delete: bool,
}
