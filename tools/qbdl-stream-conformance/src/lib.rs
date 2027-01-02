//! Focused checks import production code directly; no substitute implementation.
pub use qualia_qdnf_types::errors as qdnf_errors;
pub use qualia_qdnf_types::types as qdnf_types;
#[path = "../../../crates/qualia-core-db/src/net/qdnf/authority/mod.rs"]
pub mod qdnf_authority;
pub mod errors { pub use crate::qdnf_errors::*; pub use crate::qdnf_errors::QdnfError as CryptoError; }
pub mod net { pub mod qdnf { pub use crate::qdnf_authority as authority; pub use crate::qdnf_types as types; pub use crate::qdnf_errors as errors; pub mod crypto { pub use crate::session_schedule as schedule; pub use crate::session_finished as finished; } } pub mod peer { pub use crate::parent_runtime as runtime; } }
#[path = "../../../crates/qualia-core-db/src/bundle/stream/proof/mod.rs"]
pub mod proof;
#[cfg(test)]
mod proof_tests;
#[cfg(test)]
mod allocation;

#[path = "../../../crates/qualia-core-db/src/bundle/format.rs"]
pub mod bundle_format;
#[path = "../../../crates/qualia-core-db/src/bundle/reader_limits.rs"]
pub mod bundle_limits;
#[path = "../../../crates/qualia-core-db/src/bundle/stream/index/mod.rs"]
pub mod bundle_index;
pub mod bundle {
    pub use crate::bundle_format as format;
    pub use crate::bundle_format::{BundleEntry, BundleError};
    pub use crate::bundle_limits::BundleReadLimits;
    pub mod stream { pub use crate::bundle_index as index; pub use crate::proof; pub use crate::descriptor; pub use crate::stream_storage as storage; pub use crate::stream_runtime as runtime; }
}
#[cfg(test)]
mod index_fixtures;

pub use qualia_crypto::network::types as crypto_types;
pub use crypto_types as types;
pub use qualia_crypto::network::errors as crypto_errors;
pub use qualia_crypto::network::mldsa as crypto_mldsa;
pub use qualia_crypto::network::ed25519 as crypto_ed25519;
pub use crypto_ed25519 as ed25519;
pub use qualia_crypto::network::dual_sign as crypto_dual_sign;
pub use qualia_crypto::network::cose as crypto_cose;
pub use qualia_crypto::network::x25519 as crypto_x25519;
pub use crypto_x25519 as x25519;
pub use qualia_crypto::network::hybrid_kem as crypto_hybrid_kem;
pub use crypto_hybrid_kem as hybrid_kem;
pub use qualia_crypto::network::entropy as crypto_entropy;
pub use qualia_crypto::network::kem as crypto_kem;
pub use qualia_crypto::network::hpke_pq as crypto_hpke_pq;
pub mod crypto { pub mod network {
    pub use crate::crypto_aead as aead;
    pub use crate::object_stream;
    pub use crate::crypto_types as types;
    pub use crate::crypto_kdf as kdf;
    pub use crate::crypto_transcript as transcript;
    pub use crate::crypto_secret_lease as secret_lease;
    pub use crate::crypto_network_digest as digest;
    pub use crate::crypto_errors as errors;
    pub use crate::crypto_mldsa as mldsa;
    pub use crate::crypto_ed25519 as ed25519;
    pub use crate::crypto_dual_sign as dual_sign;
    pub use crate::crypto_cose as cose;
    pub use crate::library_signing_profile as signing_profile;
    pub use crate::crypto_x25519 as x25519;
    pub use crate::crypto_entropy as entropy;
    pub use crate::crypto_kem as kem;
    pub use crate::crypto_hybrid_kem as hybrid_kem;
    pub use crate::crypto_hpke_pq as hpke_pq;
} }

#[cfg(test)]
mod cose_fixtures;

#[path = "../../../crates/qualia-core-db/src/net/peer/runtime/mod.rs"]
pub mod parent_runtime;
#[path = "../../../crates/qualia-core-db/src/bundle/stream/runtime/mod.rs"]
pub mod stream_runtime;
#[cfg(test)]
mod runtime_allocations;

pub use qualia_crypto::network::signing_profile as library_signing_profile;
pub mod specialized_libs { pub mod cryptographic_library { pub use crate::library_signing_profile as signing_profile; } #[cfg(test)] pub mod computational_geometry { pub use crate::core_allocation_counter as allocation_counter; } }

pub use qualia_crypto::network::digest as crypto_network_digest;
#[path = "../../../crates/qualia-core-db/src/bundle/stream/descriptor/mod.rs"]
pub mod descriptor;

#[cfg(test)]
mod descriptor_fixtures;

pub mod semantic_instruments;

#[path = "stream_storage/mod.rs"]
pub mod stream_storage;

#[cfg(test)]
mod closure_allocations;

#[cfg(test)]
mod storage_fixtures;

pub use qualia_crypto::network::kdf as crypto_kdf;
pub use qualia_crypto::network::transcript as crypto_transcript;
pub use qualia_crypto::network::secret_lease as crypto_secret_lease;
#[path = "../../../crates/qualia-core-db/src/net/qdnf/crypto/schedule.rs"]
pub mod session_schedule;
pub use qualia_crypto::network::finished as session_finished;

#[cfg(test)]
mod endpoint_fixtures;

#[cfg(test)]
#[path = "../../../crates/qualia-core-db/src/specialized_libs/computational_geometry/allocation_counter.rs"]
pub mod core_allocation_counter;

#[cfg(test)]
mod span_fixtures;

pub use qualia_crypto::network::aead as crypto_aead;
pub use qualia_crypto::network::object_stream;

#[cfg(test)]
mod protected_fixtures;

pub mod sensing;
#[path = "../../../crates/qualia-core-db/src/storage_driver.rs"]
pub mod storage_driver;
#[path = "../../../crates/qualia-core-db/src/net/ebpf_filter.rs"]
pub mod ebpf_filter;
pub use qualia_storage_primitives::zns_storage;

#[path = "../../../crates/qualia-core-db/src/net/peer/replication/qbdl/wire/mod.rs"]
pub mod qbdl_service_wire;

#[cfg(test)]
mod service_wire_fixtures;

// Actual service carrier, with its canonical wire sibling.
pub use qbdl_service_wire as wire;
#[path = "../../../crates/qualia-core-db/src/net/peer/replication/qbdl/carrier/mod.rs"]
pub mod qbdl_service_carrier;
