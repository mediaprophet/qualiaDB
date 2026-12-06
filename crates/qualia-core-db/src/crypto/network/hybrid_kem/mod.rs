//! Hybrid Post-Quantum KEMs: IETF X-Wing (`ML-KEM-768 + X25519`),
//! CNSA 2.0 (`ML-KEM-1024 + X25519`), fail-closed X25519 low-order guards,
//! and 48-byte zero-heap `QecpKemRef` `NQuin` sidecar handle.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

mod cnsa2;
mod kem_ref;
mod x25519_guard;
mod xwing;

#[cfg(test)]
mod tests;

pub use cnsa2::{
    cnsa2_decapsulate, cnsa2_encapsulate, cnsa2_encapsulate_deterministic, Cnsa2Ciphertext,
    Cnsa2HybridKem, Cnsa2PublicKey, Cnsa2SecretKey, Cnsa2SharedSecret, CNSA2_CT_LEN,
    CNSA2_HYBRID_LABEL, CNSA2_PK_LEN, CNSA2_SS_LEN,
};
pub use kem_ref::{
    QecpKemRef, QECP_KEM_REF_WIRE_LEN, QECP_KEM_SUITE_CNSA2, QECP_KEM_SUITE_XWING,
};
pub use x25519_guard::{is_all_zero_32, reject_all_zero_secret, reject_weak_x25519_point};
pub use xwing::{
    xwing_decapsulate, xwing_encapsulate, xwing_encapsulate_deterministic, XWingCiphertext,
    XWingPublicKey, XWingSecretKey, XWingSharedSecret, XWING_CT_LEN, XWING_LABEL, XWING_PK_LEN,
    XWING_SEED_LEN, XWING_SS_LEN,
};
