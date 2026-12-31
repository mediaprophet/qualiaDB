// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Share-exchange facade preserving local leased overloads.

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod leased;

pub use qualia_crypto::network::handshake::shares::{
    initiator_complete, initiator_share, responder_complete, HandshakeState, InitiatorShare,
    ResponderShare, FORBIDDEN_ZERO_RTT,
};
