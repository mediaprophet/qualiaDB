//! Comprehensive unit, soundness, CRS serialization, fail-closed, zero-heap,
//! and end-to-end NQuin culling tests for `crypto::zk_culling`.

use std::sync::OnceLock;

use ark_bls12_381::{Fr, G1Affine};
use ark_ec::AffineRepr;
use ark_ff::{BigInteger, PrimeField, Zero};
use ark_relations::gr1cs::{ConstraintSystem, LinearCombination};
use ark_serialize::CanonicalSerialize;

use super::*;
use crate::NQuin;

static TEST_CRS: OnceLock<DeonticCrs> = OnceLock::new();

fn shared_crs() -> &'static DeonticCrs {
    TEST_CRS.get_or_init(|| DeonticCrs::generate().expect("DeonticCrs::generate"))
}

fn make_quin(subject: u64, context_low56: u64, sensitivity: u8) -> NQuin {
    let context = ((sensitivity as u64) << 56) | (context_low56 & 0x00FF_FFFF_FFFF_FFFF);
    let mut q = NQuin {
        subject,
        predicate: crate::q_hash("deontic:record"),
        object: subject.wrapping_mul(17),
        context,
        metadata: 1,
        parity: 0,
    };
    q.recalculate_parity();
    q
}

fn sample_tree_and_witness(
    clearance_level: u64,
    not_before: u64,
    not_after: u64,
) -> (PolicyMerkleTree, DeonticAccessWitness, Fr) {
    let did = Fr::from(0xA11CE_u64);
    let role = Fr::from(0xB01E_u64);
    let action = Fr::from(0xAC71_u64);

    let leaf0 = compute_policy_leaf(Fr::from(10u64), Fr::from(20u64), Fr::from(30u64), 0, 100, 200);
    let leaf1 = compute_policy_leaf(did, role, action, clearance_level, not_before, not_after);
    let leaf2 = compute_policy_leaf(Fr::from(40u64), Fr::from(50u64), Fr::from(60u64), 2, 100, 999);

    let tree = PolicyMerkleTree::new(&[leaf0, leaf1, leaf2]);
    let merkle_proof = tree.proof(1).expect("leaf 1 proof exists");
    let witness = DeonticAccessWitness::from_merkle_proof(
        did,
        role,
        action,
        clearance_level,
        not_before,
        not_after,
        &merkle_proof,
    );
    let root = tree.root();
    (tree, witness, root)
}

#[test]
fn test_bls12_381_fr_gcd_5_is_1_and_mds_invertible() {
    // Verify r - 1 is not divisible by 5 (so x -> x^5 is a bijection on BLS12-381 Fr).
    let r_bytes = Fr::MODULUS.to_bytes_le();
    let mut rem: u64 = 0;
    for &b in r_bytes.iter().rev() {
        rem = ((rem << 8) | (b as u64)) % 5;
    }
    let r_minus_1_mod_5 = (rem + 4) % 5;
    assert_ne!(
        r_minus_1_mod_5, 0,
        "BLS12-381 Fr order r - 1 must not be divisible by 5 (gcd(5, r - 1) == 1)"
    );

    // Verify all 1x1, 2x2, and 3x3 subdeterminants of the Cauchy MDS matrix are non-zero.
    let m = merkle::mds_matrix();
    for row in &m {
        for entry in row {
            assert!(!entry.is_zero());
        }
    }
    for r1 in 0..3 {
        for r2 in (r1 + 1)..3 {
            for c1 in 0..3 {
                for c2 in (c1 + 1)..3 {
                    let det2 = m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1];
                    assert!(!det2.is_zero(), "2x2 minor must be non-zero");
                }
            }
        }
    }
    let det3 = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    assert!(!det3.is_zero(), "3x3 determinant must be non-zero");
}

#[test]
fn test_hash2_determinism_non_commutativity_and_r1cs_parity() {
    let a = Fr::from(123456789u64);
    let b = Fr::from(987654321u64);

    let h_ab = hash2(a, b);
    let h_ab_repeat = hash2(a, b);
    let h_ba = hash2(b, a);
    let h_zero = hash2(Fr::zero(), Fr::zero());

    assert_eq!(h_ab, h_ab_repeat, "hash2 must be deterministic");
    assert_ne!(h_ab, h_ba, "hash2 must be order-sensitive (non-commutative)");
    assert_ne!(h_zero, Fr::zero(), "hash2(0, 0) must be non-zero");

    // Verify R1CS gadget enforce_hash2 matches native hash2 identically.
    let cs = ConstraintSystem::<Fr>::new_ref();
    let a_var = cs.new_witness_variable(|| Ok(a)).unwrap();
    let b_var = cs.new_witness_variable(|| Ok(b)).unwrap();
    let (out_var, out_val) = enforce_hash2(cs.clone(), a_var, b_var, Some(a), Some(b)).unwrap();
    assert_eq!(out_val, Some(h_ab));
    assert!(cs.is_satisfied().unwrap(), "enforce_hash2 R1CS must be satisfied");

    // Wrong expected output must fail R1CS satisfaction.
    let wrong_var = cs.new_input_variable(|| Ok(h_ab + Fr::from(1u64))).unwrap();
    cs.enforce_r1cs_constraint(
        || LinearCombination::from(out_var),
        || LinearCombination::from(ark_relations::gr1cs::Variable::One),
        || LinearCombination::from(wrong_var),
    )
    .unwrap();
    assert!(
        !cs.is_satisfied().unwrap(),
        "mismatched enforce_hash2 output must violate R1CS"
    );
}

#[test]
fn test_merkle_tree_inclusion_bounds_and_tamper() {
    // Reject > MAX_MERKLE_LEAVES.
    let too_many = vec![Fr::from(1u64); MAX_MERKLE_LEAVES + 1];
    assert!(PolicyMerkleTree::try_new(&too_many).is_err());

    // Build a full 256-leaf tree and verify edge indices 0 and 255.
    let leaves: Vec<Fr> = (0..MAX_MERKLE_LEAVES as u64)
        .map(|i| Fr::from(i + 1000))
        .collect();
    let tree = PolicyMerkleTree::new(&leaves);
    let root = tree.root();

    for idx in [0usize, 1, 127, 255] {
        let p = tree.proof(idx).expect("valid index must yield proof");
        assert!(p.verify(leaves[idx], root), "proof at {idx} must verify");
        assert!(
            !p.verify(leaves[idx] + Fr::from(1u64), root),
            "tampered leaf at {idx} must fail"
        );
    }
    assert!(tree.proof(MAX_MERKLE_LEAVES).is_none());

    // Partial tree rejects unpopulated index.
    let small_tree = PolicyMerkleTree::new(&[Fr::from(1u64), Fr::from(2u64)]);
    assert!(small_tree.proof(0).is_some());
    assert!(small_tree.proof(1).is_some());
    assert!(small_tree.proof(2).is_none());

    let mut bad_proof = small_tree.proof(0).unwrap();
    bad_proof.siblings[3] += Fr::from(1u64);
    assert!(!bad_proof.verify(Fr::from(1u64), small_tree.root()));
}

#[test]
fn test_valid_access_roundtrip_and_boundaries() {
    let crs = shared_crs();
    let verifier = crs.verifier();

    let (_tree, witness, root) = sample_tree_and_witness(2, 1_700_000_000, 1_700_086_400);

    // Interior timestamp & lower required sensitivity (2 >= 1).
    let proof_interior =
        prove_access(&crs.pk, &witness, root, 1_700_040_000, 1).expect("interior proof");
    assert!(
        verifier
            .verify_access(&proof_interior, root, 1_700_040_000, 1)
            .unwrap(),
        "valid interior proof must verify with PreparedVerifyingKey"
    );

    // Exact boundary: current_time == not_before, clearance_level == required_sensitivity.
    let proof_start =
        prove_access(&crs.pk, &witness, root, 1_700_000_000, 2).expect("start boundary proof");
    assert!(verifier
        .verify_access(&proof_start, root, 1_700_000_000, 2)
        .unwrap());

    // Exact boundary: current_time == not_after, required_sensitivity == 0.
    let proof_end =
        prove_access(&crs.pk, &witness, root, 1_700_086_400, 0).expect("end boundary proof");
    assert!(verifier
        .verify_access(&proof_end, root, 1_700_086_400, 0)
        .unwrap());
}

#[test]
fn test_crs_serialization_roundtrip() {
    let crs = shared_crs();
    let pk_bytes = crs.pk_bytes().expect("pk_bytes");
    let vk_bytes = crs.vk_bytes().expect("vk_bytes");
    assert!(!pk_bytes.is_empty());
    assert!(!vk_bytes.is_empty());

    let restored_crs = DeonticCrs::from_bytes(&pk_bytes, &vk_bytes).expect("DeonticCrs::from_bytes");
    let restored_verifier =
        ZkAccessVerifier::from_verifying_key_bytes(&vk_bytes).expect("from_verifying_key_bytes");

    let (_tree, witness, root) = sample_tree_and_witness(1, 100, 500);
    let proof =
        prove_access(&restored_crs.pk, &witness, root, 250, 1).expect("prove with restored PK");
    assert!(restored_verifier
        .verify_access(&proof, root, 250, 1)
        .unwrap());

    // Mismatched PK/VK pair must be rejected.
    let mut other_vk = crs.vk.clone();
    other_vk.alpha_g1 = (other_vk.alpha_g1 + G1Affine::generator()).into();
    let mut other_vk_bytes = Vec::new();
    other_vk.serialize_compressed(&mut other_vk_bytes).unwrap();
    assert!(matches!(
        DeonticCrs::from_bytes(&pk_bytes, &other_vk_bytes),
        Err(ZkCullingError::InvalidKey(_))
    ));
}

#[test]
fn test_soundness_wrong_public_inputs_rejected() {
    let crs = shared_crs();
    let verifier = crs.verifier();
    let (_tree, witness, root) = sample_tree_and_witness(2, 1_000, 2_000);

    let proof = prove_access(&crs.pk, &witness, root, 1_500, 1).expect("valid proof");
    assert!(verifier.verify_access(&proof, root, 1_500, 1).unwrap());

    // Wrong policy_root.
    assert!(!verifier
        .verify_access(&proof, root + Fr::from(1u64), 1_500, 1)
        .unwrap());
    // Wrong current_time.
    assert!(!verifier.verify_access(&proof, root, 1_501, 1).unwrap());
    // Wrong required_sensitivity (even lower sensitivity is bound by public input).
    assert!(!verifier.verify_access(&proof, root, 1_500, 0).unwrap());
    assert!(!verifier.verify_access(&proof, root, 1_500, 2).unwrap());
}

#[test]
fn test_soundness_forged_leaf_and_tampered_merkle_unprovable() {
    let crs = shared_crs();
    let (_tree, witness, root) = sample_tree_and_witness(2, 1_000, 2_000);

    // 1. Tampered sibling.
    let mut bad_sib = witness.clone();
    bad_sib.merkle_siblings[0] += Fr::from(1u64);
    assert_eq!(
        prove_access(&crs.pk, &bad_sib, root, 1_500, 1),
        Err(ZkCullingError::UnsatisfiableConstraints)
    );

    // 2. Flipped Merkle path bit.
    let mut bad_bit = witness.clone();
    bad_bit.merkle_path_bits[2] = !bad_bit.merkle_path_bits[2];
    assert_eq!(
        prove_access(&crs.pk, &bad_bit, root, 1_500, 1),
        Err(ZkCullingError::UnsatisfiableConstraints)
    );

    // 3. Forged leaf attribute (elevating clearance without valid leaf in tree).
    let mut forged_clearance = witness.clone();
    forged_clearance.clearance_level = 3;
    assert_eq!(
        prove_access(&crs.pk, &forged_clearance, root, 1_500, 3),
        Err(ZkCullingError::UnsatisfiableConstraints)
    );

    // 4. Forged DID commitment.
    let mut forged_did = witness;
    forged_did.user_did_commitment += Fr::from(1u64);
    assert_eq!(
        prove_access(&crs.pk, &forged_did, root, 1_500, 1),
        Err(ZkCullingError::UnsatisfiableConstraints)
    );
}

#[test]
fn test_soundness_temporal_and_clearance_violations_unprovable() {
    let crs = shared_crs();
    let (_tree, witness, root) = sample_tree_and_witness(1, 1_000, 2_000);

    // current_time < not_before (not yet valid).
    assert_eq!(
        prove_access(&crs.pk, &witness, root, 999, 1),
        Err(ZkCullingError::UnsatisfiableConstraints)
    );

    // current_time > not_after (expired).
    assert_eq!(
        prove_access(&crs.pk, &witness, root, 2_001, 1),
        Err(ZkCullingError::UnsatisfiableConstraints)
    );

    // clearance_level (1) < required_sensitivity (2).
    assert_eq!(
        prove_access(&crs.pk, &witness, root, 1_500, 2),
        Err(ZkCullingError::UnsatisfiableConstraints)
    );

    // Empty validity interval (not_before > not_after) in tree is still unprovable.
    let (_inv_tree, inv_witness, inv_root) = sample_tree_and_witness(2, 2_000, 1_000);
    assert_eq!(
        prove_access(&crs.pk, &inv_witness, inv_root, 1_500, 1),
        Err(ZkCullingError::UnsatisfiableConstraints)
    );
}

#[test]
fn test_soundness_tampered_proof_bytes_rejected() {
    let crs = shared_crs();
    let verifier = crs.verifier();
    let (_tree, witness, root) = sample_tree_and_witness(2, 100, 500);
    let proof = prove_access(&crs.pk, &witness, root, 250, 2).expect("valid proof");

    let mut tampered = proof.clone();
    tampered[0] ^= 0x55;
    match verifier.verify_access(&tampered, root, 250, 2) {
        Ok(false) | Err(_) => {}
        Ok(true) => panic!("tampered proof bytes must never verify"),
    }

    // Truncated proof bytes must fail.
    assert!(verifier.verify_access(&proof[..16], root, 250, 2).is_err());
}

#[test]
fn test_verifier_fails_closed_without_vk() {
    let crs = shared_crs();
    let (_tree, witness, root) = sample_tree_and_witness(1, 100, 500);
    let proof = prove_access(&crs.pk, &witness, root, 250, 1).expect("valid proof");

    let mut verifier = ZkAccessVerifier::new();
    assert!(!verifier.has_verifying_key());
    assert_eq!(
        verifier.verify_access(&proof, root, 250, 1),
        Err(ZkCullingError::VerifyingKeyNotLoaded)
    );

    verifier.load_verifying_key(crs.vk.clone());
    assert!(verifier.has_verifying_key());
    assert!(verifier.verify_access(&proof, root, 250, 1).unwrap());
}

#[test]
fn test_cull_quins_with_zk_proof_end_to_end() {
    let crs = shared_crs();
    let verifier = crs.verifier();

    let input = [
        make_quin(1, 0xAAAA, SENSITIVITY_PUBLIC),
        make_quin(2, 0xBBBB, SENSITIVITY_RESTRICTED),
        make_quin(3, 0xCCCC, SENSITIVITY_CLASSIFIED),
        make_quin(4, 0xDDDD, SENSITIVITY_PUBLIC),
        make_quin(5, 0xEEEE, SENSITIVITY_RESTRICTED),
    ];

    // 1. Public-only path (unauthenticated).
    let mut out = [NQuin::default(); 8];
    let public_count = cull_quins_public_only(&input, &mut out);
    assert_eq!(public_count, 2);
    assert_eq!(out[0].subject, 1);
    assert_eq!(out[1].subject, 4);
    assert_eq!(quin_sensitivity(&out[0]), SENSITIVITY_PUBLIC);

    // 2. Clearance=1 proof admits PUBLIC + RESTRICTED (4 Quins).
    let (_t1, w1, root1) = sample_tree_and_witness(1, 1_000, 2_000);
    let proof_c1 = prove_access(&crs.pk, &w1, root1, 1_500, 1).expect("clearance 1 proof");
    let mut out_c1 = [NQuin::default(); 8];
    let count_c1 = cull_quins_with_zk_proof(
        &verifier,
        &proof_c1,
        root1,
        1_500,
        SENSITIVITY_RESTRICTED,
        &input,
        &mut out_c1,
    )
    .expect("clearance 1 culling must succeed");
    assert_eq!(count_c1, 4);
    assert_eq!(
        [
            out_c1[0].subject,
            out_c1[1].subject,
            out_c1[2].subject,
            out_c1[3].subject
        ],
        [1, 2, 4, 5]
    );

    // 3. Clearance=2 proof admits all 3 sensitivity classes (5 Quins).
    let (_t2, w2, root2) = sample_tree_and_witness(2, 1_000, 2_000);
    let proof_c2 = prove_access(&crs.pk, &w2, root2, 1_500, 2).expect("clearance 2 proof");
    let mut out_c2 = [NQuin::default(); 8];
    let count_c2 = cull_quins_with_zk_proof(
        &verifier,
        &proof_c2,
        root2,
        1_500,
        SENSITIVITY_CLASSIFIED,
        &input,
        &mut out_c2,
    )
    .expect("clearance 2 culling must succeed");
    assert_eq!(count_c2, 5);
    assert_eq!(out_c2[2].subject, 3);

    // 4. Fail-closed: using clearance=1 proof to request CLASSIFIED=2 fails and writes 0 Quins.
    let sentinel = make_quin(999, 0x1234, SENSITIVITY_PUBLIC);
    let mut guarded_out = [sentinel; 8];
    let denied = cull_quins_with_zk_proof(
        &verifier,
        &proof_c1,
        root1,
        1_500,
        SENSITIVITY_CLASSIFIED,
        &input,
        &mut guarded_out,
    );
    assert_eq!(denied, Err(ZkCullingError::AccessDenied));
    assert!(
        guarded_out.iter().all(|q| *q == sentinel),
        "failed proof must write 0 Quins to output buffer"
    );

    // 5. Fail-closed: unloaded verifier writes 0 Quins.
    let unloaded = ZkAccessVerifier::new();
    let res_unloaded = cull_quins_with_zk_proof(
        &unloaded,
        &proof_c2,
        root2,
        1_500,
        SENSITIVITY_CLASSIFIED,
        &input,
        &mut guarded_out,
    );
    assert_eq!(res_unloaded, Err(ZkCullingError::VerifyingKeyNotLoaded));
    assert!(guarded_out.iter().all(|q| *q == sentinel));

    // 6. Output buffer smaller than matching set truncates cleanly.
    let mut tiny = [NQuin::default(); 2];
    let count_tiny = cull_quins_with_zk_proof(
        &verifier,
        &proof_c2,
        root2,
        1_500,
        SENSITIVITY_CLASSIFIED,
        &input,
        &mut tiny,
    )
    .unwrap();
    assert_eq!(count_tiny, 2);
    assert_eq!([tiny[0].subject, tiny[1].subject], [1, 2]);
}

#[test]
fn test_tier1_culling_kernel_is_zero_heap() {
    use crate::specialized_libs::computational_geometry::allocation_counter::assert_zero_alloc;

    let input = [
        make_quin(1, 0x11, SENSITIVITY_PUBLIC),
        make_quin(2, 0x22, SENSITIVITY_RESTRICTED),
        make_quin(3, 0x33, SENSITIVITY_CLASSIFIED),
        make_quin(4, 0x44, SENSITIVITY_PUBLIC),
    ];
    let mut output = [NQuin::default(); 4];

    // Warm up outside measurement window.
    let _ = cull_quins_by_clearance(&input, &mut output, SENSITIVITY_RESTRICTED);

    assert_zero_alloc("zk_culling::filter_hot_path", || {
        let s = quin_sensitivity(&input[2]);
        assert_eq!(s, SENSITIVITY_CLASSIFIED);
        let n_pub = cull_quins_public_only(&input, &mut output);
        assert_eq!(n_pub, 2);
        let n_all = cull_quins_by_clearance(&input, &mut output, SENSITIVITY_CLASSIFIED);
        assert_eq!(n_all, 4);
    });
}
