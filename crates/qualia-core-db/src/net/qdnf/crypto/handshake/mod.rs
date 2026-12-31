// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Hybrid `qpr-pq-1` handshake facade over `qualia-crypto`, preserving local
//! failure gates and leased share-exchange overloads.

pub mod failures;
pub use qualia_crypto::network::handshake::identity;
pub mod shares;

pub use failures::{
    admit_early_application_data, entropy_fill, qualified_application_data,
    qualified_handshake_gate,
};
pub use identity::{
    identity_binding, reject_reflected_share, reject_unknown_key_share, require_bound_identities,
    require_identity_binding,
};
pub use shares::{
    initiator_complete, initiator_share, responder_complete, HandshakeState, InitiatorShare,
    ResponderShare, FORBIDDEN_ZERO_RTT,
};

pub use super::schedule::{derive_handshake_keys, HandshakeKeys};
