//! CRY-02 PQ handshake FSM transitions, share wire encoding, and traffic key ratcheting.
//!
//! Allowed successive states:
//! `Idle -> Reachability -> SharesExchanged -> HandshakeKeys -> Proofs -> Finished -> Traffic`
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use zeroize::Zeroizing;

use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::kdf::hkdf_sha384;
use crate::crypto::network::types::{AEAD_KEY_LEN, ML_KEM_768_PK_LEN, X25519_LEN};
use crate::net::qdnf::crypto::handshake::{HandshakeState, InitiatorShare, FORBIDDEN_ZERO_RTT};

/// Exact raw initiator-share slice length: `ML_KEM_768_PK_LEN || X25519_LEN`.
pub const INITIATOR_SHARE_WIRE_LEN: usize = ML_KEM_768_PK_LEN + X25519_LEN;

const _: () = assert!(FORBIDDEN_ZERO_RTT);

/// QLink HKDF/domain label. Distinct from [`qsession_domain`].
pub fn qlink_domain() -> &'static [u8] {
    b"qpr-pq-1/qlink"
}

/// QSession HKDF/domain label. Distinct from [`qlink_domain`].
pub fn qsession_domain() -> &'static [u8] {
    b"qpr-pq-1/qsession"
}

/// CRY-02.06: classical-only controller/delegation is never sufficient.
pub fn classical_only_authority_is_enough() -> bool {
    false
}

/// Application data is admitted only in `Traffic`. Initial-profile 0-RTT is forbidden.
pub fn application_data_allowed(state: HandshakeState) -> bool {
    debug_assert!(FORBIDDEN_ZERO_RTT);
    state == HandshakeState::Traffic
}

/// Advance `from` to `to` only when `to` is the immediate successor.
///
/// Forbidden: skip, reverse, stay, `Idle -> Traffic`, or any `-> Traffic` before `Finished`.
/// Skip-to-traffic / 0-RTT attempts map to [`CryptoError::Downgrade`]. Reverse maps to
/// [`CryptoError::Unauthorized`]. Other illegal steps map to [`CryptoError::Malformed`].
pub fn transition(from: HandshakeState, to: HandshakeState) -> Result<HandshakeState, CryptoError> {
    if successor(from) == Some(to) {
        return Ok(to);
    }
    if to == HandshakeState::Traffic {
        return Err(CryptoError::Downgrade);
    }
    if (to as u8) < (from as u8) {
        return Err(CryptoError::Unauthorized);
    }
    Err(CryptoError::Malformed)
}

#[inline]
fn successor(from: HandshakeState) -> Option<HandshakeState> {
    match from {
        HandshakeState::Idle => Some(HandshakeState::Reachability),
        HandshakeState::Reachability => Some(HandshakeState::SharesExchanged),
        HandshakeState::SharesExchanged => Some(HandshakeState::HandshakeKeys),
        HandshakeState::HandshakeKeys => Some(HandshakeState::Proofs),
        HandshakeState::Proofs => Some(HandshakeState::Finished),
        HandshakeState::Finished => Some(HandshakeState::Traffic),
        HandshakeState::Traffic => None,
    }
}

/// Encode raw initiator share as `ml_kem_pk || x25519_pk`.
pub fn encode_initiator_share(
    share: &InitiatorShare,
    out: &mut [u8],
) -> Result<usize, CryptoError> {
    if out.len() < INITIATOR_SHARE_WIRE_LEN {
        return Err(CryptoError::Capacity);
    }
    out[..ML_KEM_768_PK_LEN].copy_from_slice(&share.ml_kem_pk);
    out[ML_KEM_768_PK_LEN..INITIATOR_SHARE_WIRE_LEN].copy_from_slice(&share.x25519_pk);
    Ok(INITIATOR_SHARE_WIRE_LEN)
}

/// Decode raw initiator share from `ml_kem_pk || x25519_pk`.
pub fn decode_initiator_share(src: &[u8]) -> Result<InitiatorShare, CryptoError> {
    if src.len() < INITIATOR_SHARE_WIRE_LEN {
        return Err(CryptoError::Truncated);
    }
    if src.len() != INITIATOR_SHARE_WIRE_LEN {
        return Err(CryptoError::Malformed);
    }
    let mut share = InitiatorShare {
        ml_kem_pk: [0u8; ML_KEM_768_PK_LEN],
        x25519_pk: [0u8; X25519_LEN],
    };
    share.ml_kem_pk.copy_from_slice(&src[..ML_KEM_768_PK_LEN]);
    share.x25519_pk.copy_from_slice(&src[ML_KEM_768_PK_LEN..]);
    Ok(share)
}

/// Concatenate ML-KEM shared secret then X25519 shared secret. Order is frozen.
pub fn ml_kem_then_x25519_secret_input(
    ml_kem_ss: &[u8; 32],
    x25519_ss: &[u8; 32],
    out: &mut [u8; 64],
) {
    out[..32].copy_from_slice(ml_kem_ss);
    out[32..].copy_from_slice(x25519_ss);
}

/// Ratchets a single 32-byte traffic key into a forward-secret next-generation key
/// bound to the handshake transcript digest and monotonic `generation` (`>= 1`).
pub fn ratchet_traffic_key(
    current_key: &[u8; AEAD_KEY_LEN],
    transcript_digest: &[u8],
    next_generation: u64,
) -> Result<[u8; AEAD_KEY_LEN], CryptoError> {
    if current_key == &[0u8; AEAD_KEY_LEN] || transcript_digest.is_empty() || next_generation == 0 {
        return Err(CryptoError::CryptoFailure);
    }
    let mut info = [0u8; 40];
    info[..32].copy_from_slice(b"qpr-pq-1/qsession/ratchet-key-v1");
    info[32..40].copy_from_slice(&next_generation.to_be_bytes());
    let mut next = Zeroizing::new([0u8; AEAD_KEY_LEN]);
    hkdf_sha384(Some(transcript_digest), current_key, &info, &mut next[..])?;
    if &*next == &[0u8; AEAD_KEY_LEN] || &*next == current_key {
        return Err(CryptoError::CryptoFailure);
    }
    Ok(*next)
}
