//! RFC 9180 Post-Quantum HPKE (`Base` and `Auth` modes) over `X-Wing`,
//! `ML-KEM-768`, and `ML-KEM-1024` with `HKDF-SHA256`/`HKDF-SHA384` and
//! `AES-256-GCM`/`ChaCha20Poly1305`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

mod context;
mod kdf_aead;
mod types;

#[cfg(test)]
mod tests;

pub use context::{
    keygen_from_seed, open, open_auth, seal, seal_auth, setup_receiver, setup_receiver_auth,
    setup_sender, setup_sender_auth, HpkeContext,
};
pub use types::{HpkeAead, HpkeKdf, HpkeKem, HpkeMode, HpkePublicKey, HpkeSecretKey};
