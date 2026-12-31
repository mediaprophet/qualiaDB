// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Transcript-bound handshake key schedule facade with native endpoint secrets.

#[cfg(not(target_arch = "wasm32"))]
#[path = "schedule/endpoint.rs"]
pub mod endpoint;

pub use qualia_crypto::network::schedule::*;
