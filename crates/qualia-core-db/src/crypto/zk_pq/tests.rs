//! Unit tests for transparent PQ FRI/STARK deontic culling and range/threshold predicates.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;
use crate::crypto::zk_trait::{ZkBackend, ZkPredicateBackend, ZkRangeStatement, ZkThresholdStatement};

#[test]
fn pq_deontic_stark_prove_verify_and_tamper() {
    let backend = PqZkBackend::new_deterministic([0x42; 32]);
    let (pk, vk) = backend.setup_params().unwrap();
    let leaf = PqDeonticWitness::leaf_commitment(1, 2, 3, 2, 100, 500);
    let (root, mp) = PqZkBackend::build_policy_merkle(&[leaf], 0).unwrap();
    let witness = PqDeonticWitness::new(1, 2, 3, 2, 100, 500, mp);
    let stmt = PqDeonticStatement {
        policy_root: root,
        current_time: 250,
        required_sensitivity: 2,
    };
    let proof = backend.prove(&pk, &witness, &stmt).unwrap();
    assert_eq!(proof.len(), PQ_STARK_PROOF_LEN);
    assert_eq!(backend.verify(&vk, &stmt, &proof), Ok(true));

    // Wrong timestamp fails
    assert_eq!(
        backend.verify(&vk, &PqDeonticStatement { current_time: 251, ..stmt }, &proof),
        Ok(false)
    );
    // Bit-flipped proof fails
    let mut bad = proof.clone();
    bad[40] ^= 0x01;
    assert_eq!(backend.verify(&vk, &stmt, &bad), Ok(false));
    // Unsatisfiable clearance fails closed in prove
    assert!(backend
        .prove(
            &pk,
            &witness,
            &PqDeonticStatement {
                required_sensitivity: 3,
                ..stmt
            }
        )
        .is_err());
}

#[test]
fn pq_predicate_threshold_and_range_round_trip() {
    let pred = PqPredicateBackend::new();
    let tp = pred
        .prove_threshold(25, ZkThresholdStatement { threshold: 18 })
        .unwrap();
    assert!(pred.verify_threshold(&tp, ZkThresholdStatement { threshold: 18 }));
    assert!(!pred.verify_threshold(&tp, ZkThresholdStatement { threshold: 19 }));
    assert!(pred
        .prove_threshold(17, ZkThresholdStatement { threshold: 18 })
        .is_err());

    let rp = pred
        .prove_range(42, ZkRangeStatement { lo: 18, hi: 65 })
        .unwrap();
    assert!(pred.verify_range(&rp, ZkRangeStatement { lo: 18, hi: 65 }));
    assert!(!pred.verify_range(&rp, ZkRangeStatement { lo: 18, hi: 41 }));
    assert!(pred
        .prove_range(50, ZkRangeStatement { lo: 65, hi: 18 })
        .is_err());
}
