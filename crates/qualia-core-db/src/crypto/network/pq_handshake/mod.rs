//! CRY-02 Post-Quantum Handshake module.
//!
//! Completes live hybrid KEM (`ML-KEM-768 + X25519`), versioned share encoding,
//! length-delimited transcripts bound into `QLink`/`QSession` key schedules,
//! mutual QECP-87 dual proofs, forbidden 0-RTT, downgrade rejection, and ratcheting.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

mod fsm;
mod session;
mod wire;

#[cfg(test)]
mod tests;

pub use crate::crypto::network::share_encoding::{
    decode_responder_share, encode_responder_share, RESPONDER_SHARE_WIRE_LEN,
};
pub use fsm::{
    application_data_allowed, classical_only_authority_is_enough, decode_initiator_share,
    encode_initiator_share, ml_kem_then_x25519_secret_input, qlink_domain, qsession_domain,
    ratchet_traffic_key, transition, INITIATOR_SHARE_WIRE_LEN,
};
pub use session::{PqHandshakeInitiator, PqHandshakeResponder};
pub use wire::{
    HandshakeInitiatorShare, HandshakeProof, HandshakeResponderShare, FRAMED_INITIATOR_SHARE_LEN,
    FRAMED_RESPONDER_SHARE_LEN, HANDSHAKE_PROOF_CONTEXT, HANDSHAKE_WIRE_VERSION,
};
