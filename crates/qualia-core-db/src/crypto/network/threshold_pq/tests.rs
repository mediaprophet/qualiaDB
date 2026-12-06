//! Unit tests for M-of-N PQ threshold custody, Lagrange reconstruction, and duplicate rejection.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;
use crate::crypto::network::errors::CryptoError;

#[test]
fn shamir_lagrange_reconstruction_and_quorum_verify() {
    let policy = ThresholdCustodyPolicy::new(2, 3, 7).unwrap();
    let (group_pk, shares) = ThresholdDealer::deal_from_seed(&policy, &[0x42; 32]).unwrap();
    for s in &shares {
        assert!(group_pk.verify_share_commitment(&s.commitment()));
    }
    let s01 = ThresholdDealer::reconstruct_secret(&policy, &[&shares[0], &shares[1]]).unwrap();
    let s12 = ThresholdDealer::reconstruct_secret(&policy, &[&shares[1], &shares[2]]).unwrap();
    let s02 = ThresholdDealer::reconstruct_secret(&policy, &[&shares[0], &shares[2]]).unwrap();
    assert_eq!(*s01, *s12);
    assert_eq!(*s12, *s02);

    let sig0 = shares[0].sign_partial(b"prop", b"ctx").unwrap();
    let sig1 = shares[1].sign_partial(b"prop", b"ctx").unwrap();
    assert!(group_pk.verify_quorum(&policy, b"prop", b"ctx", &[sig0.clone(), sig1]).is_ok());
    assert_eq!(
        group_pk.verify_quorum(&policy, b"prop", b"ctx", &[sig0.clone(), sig0]),
        Err(CryptoError::Replay)
    );
}
