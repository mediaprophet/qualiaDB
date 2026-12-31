// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Cryptographic Library - Quantum-Resistant Cryptographic Operations
//!
//! This module provides high-performance cryptographic operations leveraging Phase 2 enhancements:
//! - Fiduciary Cryptography (ML-DSA) for post-quantum digital signatures
//! - Zero-Knowledge Semantic Proofs for privacy-preserving cryptography
//! - Hardware-Sympathetic Storage (ZNS) for secure key storage
//! - Allocation Firewall (eBPF) for kernel-level cryptographic operations

use qualia_crypto::fiduciary_crypto::{CryptoContext, MlDsaSignature, MlDsaSigner, MlDsaVcProof};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Library-ized into single-concern submodules (CLAUDE.md §11). This module
// re-exports the full public surface so every external path
// `crate::<Item>` resolves as before.
// ---------------------------------------------------------------------------

mod encryption;
mod errors;
mod hashing;
mod key_management;
mod library;
pub mod managed_signing;
mod proofs;
mod security;
mod signing;
mod types;

#[cfg(test)]
mod tests;

pub use encryption::*;
pub use errors::*;
pub use hashing::*;
pub use key_management::*;
pub use library::*;
pub use proofs::*;
pub use security::*;
pub use signing::*;
pub use types::*;

// Preserve the established native path while sharing the portable owner.
pub use qualia_crypto::network::signing_profile;
