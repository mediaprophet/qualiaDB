//! Feature-gated HQC (HQC-128 / HQC-192 / HQC-256, NIST FIPS 207) code-based backup KEM.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

mod types;

#[cfg(test)]
mod tests;

pub use types::{
    algorithm_spec, HqcCiphertext, HqcPublicKey, HqcSecretKey, HqcSharedSecret, HqcVariant,
};
