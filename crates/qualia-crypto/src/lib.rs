// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Post-quantum cryptography, hybrid KEM/signatures, zero-knowledge proofs,
//! selective disclosure, and `qpr-pq-1` protocol-crypto primitives for QualiaDB.

#[cfg(feature = "zk-culling")]
pub mod bbs_plus;
#[cfg(feature = "zk-culling")]
pub mod deontic_circuit;
pub mod fiduciary_crypto;
pub mod network;
#[cfg(feature = "pq-kem")]
pub mod pq_kem_shim;
pub mod pq_sd;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(feature = "sanctuary-crypto")]
pub mod sanctuary_audit;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(feature = "sanctuary-crypto")]
pub mod sanctuary_audit_dag;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(feature = "sanctuary-crypto")]
pub mod sanctuary_crypto;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(feature = "sanctuary-crypto")]
pub mod sanctuary_keychain;
pub mod verifiable_credential;
pub mod wal_intent;
#[cfg(feature = "zk-culling")]
pub mod zk_culling;
pub mod zk_pq;
#[cfg(feature = "zk-culling")]
pub mod zk_predicates;
pub mod zk_proofs;
pub mod zk_trait;

#[cfg(test)]
mod test_alloc;
