// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `qpr-pq-1` protocol-crypto facade over `qualia-crypto`, preserving
//! `net::qdnf::crypto::*` paths while keeping lease/endpoint adapters local.

pub use qualia_crypto::network::finished;
pub mod handshake;
pub mod schedule;

pub use finished::{finished_mac, verify_finished, ROLE_I2R, ROLE_R2I};
pub use handshake::{
    initiator_complete, initiator_share, responder_complete, HandshakeState, InitiatorShare,
    ResponderShare, FORBIDDEN_ZERO_RTT,
};
pub use schedule::{derive_handshake_keys, derive_traffic_update, HandshakeKeys};
