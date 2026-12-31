//! Feature-gated FN-DSA (Falcon-512 / Falcon-1024, Draft FIPS 206) module.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

mod types;

#[cfg(test)]
mod tests;

pub use types::{algorithm_spec, FnDsaPublicKey, FnDsaSecretKey, FnDsaSignature, FnDsaVariant};
