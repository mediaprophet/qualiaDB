// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Pure `qpr-pq-1` handshake state constants and share wire structs.

pub const X25519_LEN: usize = 32;
pub const ML_KEM_768_PK_LEN: usize = 1184;
pub const ML_KEM_768_CT_LEN: usize = 1088;

/// Qualified profile keeps 0-RTT disabled.
pub const FORBIDDEN_ZERO_RTT: bool = true;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandshakeState {
    Idle = 0,
    Reachability = 1,
    SharesExchanged = 2,
    HandshakeKeys = 3,
    Proofs = 4,
    Finished = 5,
    Traffic = 6,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct InitiatorShare {
    pub ml_kem_pk: [u8; ML_KEM_768_PK_LEN],
    pub x25519_pk: [u8; X25519_LEN],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ResponderShare {
    pub ml_kem_ct: [u8; ML_KEM_768_CT_LEN],
    pub x25519_pk: [u8; X25519_LEN],
}
