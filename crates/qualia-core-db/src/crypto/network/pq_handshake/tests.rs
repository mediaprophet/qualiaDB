//! Unit tests for CRY-02 PQ handshake FSM, wire encodings, live mutual-QECP session,
//! forbidden 0-RTT, downgrade rejection, and key ratcheting.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::minima::PROFILE_CLASSICAL;
use crate::crypto::network::qecp::QecpSecretKey87;
use crate::crypto::network::types::ML_KEM_768_PK_LEN;
use crate::crypto::network::x25519::X25519Secret;
use crate::net::qdnf::crypto::handshake::{
    initiator_share, HandshakeState, InitiatorShare, FORBIDDEN_ZERO_RTT,
};

fn test_ml_kem_pk() -> [u8; ML_KEM_768_PK_LEN] {
    let mut pk = [0u8; ML_KEM_768_PK_LEN];
    for (i, b) in pk.iter_mut().enumerate() {
        *b = (i as u8).wrapping_add(0x5A);
    }
    pk[0] = 0x11;
    pk[ML_KEM_768_PK_LEN - 1] = 0xEE;
    pk
}

const TEST_X25519_SK: [u8; 32] = [
    0x42, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F,
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
];

#[test]
fn successive_transitions_and_illegal_steps() {
    let chain = [
        (HandshakeState::Idle, HandshakeState::Reachability),
        (HandshakeState::Reachability, HandshakeState::SharesExchanged),
        (HandshakeState::SharesExchanged, HandshakeState::HandshakeKeys),
        (HandshakeState::HandshakeKeys, HandshakeState::Proofs),
        (HandshakeState::Proofs, HandshakeState::Finished),
        (HandshakeState::Finished, HandshakeState::Traffic),
    ];
    for (from, to) in chain {
        assert_eq!(transition(from, to), Ok(to));
    }
    assert_eq!(
        transition(HandshakeState::Idle, HandshakeState::Traffic),
        Err(CryptoError::Downgrade)
    );
    assert_eq!(
        transition(HandshakeState::Proofs, HandshakeState::HandshakeKeys),
        Err(CryptoError::Unauthorized)
    );
    assert_eq!(
        transition(HandshakeState::SharesExchanged, HandshakeState::Proofs),
        Err(CryptoError::Malformed)
    );
}

#[test]
fn zero_rtt_and_classical_authority_forbidden() {
    assert!(FORBIDDEN_ZERO_RTT);
    assert!(!classical_only_authority_is_enough());
    assert!(!application_data_allowed(HandshakeState::Idle));
    assert!(!application_data_allowed(HandshakeState::Finished));
    assert!(application_data_allowed(HandshakeState::Traffic));
    assert_ne!(qlink_domain(), qsession_domain());
}

#[test]
fn encode_decode_raw_initiator_share() {
    let share = InitiatorShare {
        ml_kem_pk: test_ml_kem_pk(),
        x25519_pk: X25519Secret::from_bytes(TEST_X25519_SK).public(),
    };
    let mut wire = [0u8; INITIATOR_SHARE_WIRE_LEN];
    assert_eq!(
        encode_initiator_share(&share, &mut wire).unwrap(),
        INITIATOR_SHARE_WIRE_LEN
    );
    let dec = decode_initiator_share(&wire).unwrap();
    assert_eq!(dec.ml_kem_pk, share.ml_kem_pk);
    assert_eq!(dec.x25519_pk, share.x25519_pk);
    let helper = initiator_share(&TEST_X25519_SK, &share.ml_kem_pk).unwrap();
    assert_eq!(helper.x25519_pk, share.x25519_pk);
}

#[test]
fn live_cry02_handshake_traffic_and_ratchet() {
    let (init_sk, init_pk) = QecpSecretKey87::derive_from_master_seed(&[0x11; 32], b"init");
    let (resp_sk, resp_pk) = QecpSecretKey87::derive_from_master_seed(&[0x22; 32], b"resp");

    let mut init = PqHandshakeInitiator::new(init_sk, resp_pk).unwrap();
    let mut resp = PqHandshakeResponder::new(resp_sk, init_pk).unwrap();

    // 0-RTT rejected fail-closed
    assert_eq!(
        init.seal_traffic(b"0rtt", b"aad"),
        Err(CryptoError::Downgrade)
    );

    let ishare = init.build_initiator_share().unwrap();
    // Classical downgrade prefix rejected fail-closed
    let mut bad_wire = ishare.to_bytes();
    bad_wire[0] = PROFILE_CLASSICAL as u8;
    assert_eq!(
        resp.accept_initiator_wire_and_respond(&bad_wire),
        Err(CryptoError::Downgrade)
    );

    let (rshare, rproof) = resp.accept_initiator_and_respond(&ishare).unwrap();
    assert!(rproof.verify_against_transcript(&resp_pk, resp.transcript_digest()));
    let iproof = init
        .process_responder_share_and_prove(&rshare, &rproof)
        .unwrap();
    resp.verify_initiator_proof_and_finish(&iproof).unwrap();
    init.complete_traffic().unwrap();
    resp.complete_traffic().unwrap();
    assert_eq!(init.transcript_digest(), resp.transcript_digest());

    let ct1 = init.seal_traffic(b"hello-cry02", b"aad1").unwrap();
    assert_eq!(resp.open_traffic(&ct1, b"aad1").unwrap(), b"hello-cry02");

    // Ratchet both sides and verify post-ratchet separation
    let pre_ct = init.seal_traffic(b"pre-ratchet", b"aad2").unwrap();
    init.ratchet().unwrap();
    resp.ratchet().unwrap();
    assert!(resp.open_traffic(&pre_ct, b"aad2").is_err());

    let post_ct = resp.seal_traffic(b"post-ratchet", b"aad3").unwrap();
    assert_eq!(init.open_traffic(&post_ct, b"aad3").unwrap(), b"post-ratchet");
}
