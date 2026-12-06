//! Comprehensive tests for BBS+ generators, signatures, selective-disclosure proofs,
//! unlinkability, soundness, and fail-closed subgroup/serialization checks.
//!
//! Copyright (c) 2026 Timothy Charles Holborn
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)

use ark_bls12_381::{Fq, Fr, G1Affine, G2Affine};
use ark_ec::AffineRepr;
use ark_ff::Zero;
use ark_serialize::CanonicalSerialize;

use super::*;

fn sample_messages() -> Vec<Fr> {
    vec![
        message_to_fr(b"subject:did:webizen:alice"),
        message_to_fr(b"degree:BSc"),
        message_to_fr(b"clearance:commons-steward"),
        message_to_fr(b"jurisdiction:AU"),
    ]
}

#[test]
fn generators_are_deterministic_distinct_and_valid() {
    let g_a = PublicGenerators::derive(4).expect("derive 4");
    let g_b = PublicGenerators::derive(4).expect("derive 4 again");
    assert_eq!(g_a, g_b);
    assert_eq!(g_a.h.len(), 4);

    let g_other = PublicGenerators::derive_with_domain(b"OTHER-DOMAIN", 4).expect("other domain");
    assert_ne!(g_a, g_other);

    let g1 = G1Affine::generator();
    assert!(!g_a.h0.is_zero());
    assert_ne!(g_a.h0, g1);
    for (idx, hi) in g_a.h.iter().enumerate() {
        assert!(!hi.is_zero());
        assert!(hi.is_on_curve());
        assert!(hi.is_in_correct_subgroup_assuming_on_curve());
        assert_ne!(*hi, g1);
        assert_ne!(*hi, g_a.h0);
        for (other_idx, hj) in g_a.h.iter().enumerate() {
            if idx != other_idx {
                assert_ne!(hi, hj);
            }
        }
    }

    let bytes = g_a.to_bytes().expect("serialize gens");
    let decoded = PublicGenerators::from_bytes(&bytes).expect("deserialize gens");
    assert_eq!(decoded, g_a);

    let mut bad = bytes.clone();
    bad.push(0x00);
    assert!(matches!(
        PublicGenerators::from_bytes(&bad),
        Err(BbsError::SerializationError(_))
    ));
}

#[test]
fn message_to_fr_is_deterministic_and_collision_resistant() {
    let a = message_to_fr(b"hello world");
    let b = message_to_fr(b"hello world");
    let c = message_to_fr(b"hello world!");
    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn key_and_signature_serialization_and_fail_closed_checks() {
    let (sk, pk) = generate_keypair();
    let sk_bytes = sk.to_bytes().expect("sk to_bytes");
    let pk_bytes = pk.to_bytes().expect("pk to_bytes");
    assert_eq!(sk_bytes.len(), 32);
    assert_eq!(pk_bytes.len(), 96);

    assert_eq!(BbsSecretKey::from_bytes(&sk_bytes).unwrap(), sk);
    assert_eq!(BbsPublicKey::from_bytes(&pk_bytes).unwrap(), pk);

    // Zero secret key and identity public key are rejected.
    assert_eq!(BbsSecretKey::from_fr(Fr::zero()), Err(BbsError::InvalidScalar));
    assert!(BbsSecretKey::from_bytes(&[0u8; 32]).is_err());
    assert_eq!(BbsPublicKey::new(G2Affine::zero()), Err(BbsError::InvalidPoint));
    let mut id_pk = Vec::new();
    G2Affine::zero().serialize_compressed(&mut id_pk).unwrap();
    assert_eq!(BbsPublicKey::from_bytes(&id_pk), Err(BbsError::InvalidPoint));

    // Trailing bytes rejected.
    let mut extra_pk = pk_bytes.clone();
    extra_pk.push(1);
    assert!(BbsPublicKey::from_bytes(&extra_pk).is_err());

    let gens = PublicGenerators::derive(4).unwrap();
    let msgs = sample_messages();
    let sig = sign(&sk, &gens, &msgs).expect("sign");
    let sig_bytes = sig.to_bytes().expect("sig to_bytes");
    assert_eq!(sig_bytes.len(), 112);
    assert_eq!(BbsSignature::from_bytes(&sig_bytes).unwrap(), sig);

    let mut trunc_sig = sig_bytes.clone();
    trunc_sig.pop();
    assert!(BbsSignature::from_bytes(&trunc_sig).is_err());
}

#[test]
fn sign_and_verify_roundtrip_and_tamper_rejection() {
    let (sk, pk) = generate_keypair();
    let (_other_sk, other_pk) = generate_keypair();
    let gens = PublicGenerators::derive(4).unwrap();
    let msgs = sample_messages();

    let sig = sign(&sk, &gens, &msgs).expect("sign");
    assert_eq!(verify(&pk, &gens, &sig, &msgs), Ok(true));

    // Empty message vector works cleanly.
    let sig_empty = sign(&sk, &gens, &[]).expect("sign empty");
    assert_eq!(verify(&pk, &gens, &sig_empty, &[]), Ok(true));
    assert_eq!(verify(&pk, &gens, &sig_empty, &msgs[..1]), Ok(false));

    // Wrong public key rejected.
    assert_eq!(verify(&other_pk, &gens, &sig, &msgs), Ok(false));

    // Tampered message rejected.
    let mut tampered_msgs = msgs.clone();
    tampered_msgs[2] = message_to_fr(b"clearance:admin");
    assert_eq!(verify(&pk, &gens, &sig, &tampered_msgs), Ok(false));

    // Wrong message length / insufficient generators rejected.
    assert_eq!(verify(&pk, &gens, &sig, &msgs[..3]), Ok(false));
    let small_gens = PublicGenerators::derive(2).unwrap();
    assert!(matches!(
        sign(&sk, &small_gens, &msgs),
        Err(BbsError::InsufficientGenerators {
            required: 4,
            available: 2
        })
    ));

    // Tampered signature components rejected.
    let mut bad_e = sig.clone();
    bad_e.e += Fr::from(1u64);
    assert_eq!(verify(&pk, &gens, &bad_e, &msgs), Ok(false));

    let mut bad_s = sig.clone();
    bad_s.s += Fr::from(1u64);
    assert_eq!(verify(&pk, &gens, &bad_s, &msgs), Ok(false));

    let mut bad_a = sig.clone();
    bad_a.a = (bad_a.a + G1Affine::generator()).into();
    assert_eq!(verify(&pk, &gens, &bad_a, &msgs), Ok(false));

    // Identity signature point A rejected fail-closed.
    let mut zero_a = sig.clone();
    zero_a.a = G1Affine::zero();
    assert_eq!(verify(&pk, &gens, &zero_a, &msgs), Err(BbsError::InvalidPoint));
}

#[test]
fn selective_disclosure_subsets_and_serialization_roundtrip() {
    let (sk, pk) = generate_keypair();
    let gens = PublicGenerators::derive(4).unwrap();
    let msgs = sample_messages();
    let sig = sign(&sk, &gens, &msgs).expect("sign");
    let nonce = b"session-nonce-2026-01";

    // Subset disclosure (unsorted input indices canonicalized).
    let proof = create_proof(&pk, &gens, &sig, &msgs, &[3, 1], nonce).expect("create_proof");
    let disclosed = [(1, msgs[1]), (3, msgs[3])];
    assert_eq!(
        verify_proof(&pk, &gens, &proof, &disclosed, msgs.len(), nonce),
        Ok(true)
    );
    // Unsorted disclosed pairs passed to verifier also work after canonicalization.
    let disclosed_unsorted = [(3, msgs[3]), (1, msgs[1])];
    assert_eq!(
        verify_proof(&pk, &gens, &proof, &disclosed_unsorted, msgs.len(), nonce),
        Ok(true)
    );

    // Proof serialization roundtrip.
    let proof_bytes = proof.to_bytes().expect("proof to_bytes");
    let decoded = BbsSelectiveDisclosureProof::from_bytes(&proof_bytes).expect("proof from_bytes");
    assert_eq!(decoded, proof);
    assert_eq!(
        verify_proof(&pk, &gens, &decoded, &disclosed, msgs.len(), nonce),
        Ok(true)
    );

    // Disclose all messages.
    let proof_all = create_proof(&pk, &gens, &sig, &msgs, &[0, 1, 2, 3], nonce).expect("disclose all");
    assert!(proof_all.m_hat.is_empty());
    let all_disclosed: Vec<(usize, Fr)> = msgs.iter().copied().enumerate().collect();
    assert_eq!(
        verify_proof(&pk, &gens, &proof_all, &all_disclosed, msgs.len(), nonce),
        Ok(true)
    );

    // Disclose no messages (zero-knowledge possession proof).
    let proof_none = create_proof(&pk, &gens, &sig, &msgs, &[], nonce).expect("disclose none");
    assert_eq!(proof_none.m_hat.len(), msgs.len());
    assert_eq!(
        verify_proof(&pk, &gens, &proof_none, &[], msgs.len(), nonce),
        Ok(true)
    );
}

#[test]
fn proofs_are_unlinkable_across_presentations() {
    let (sk, pk) = generate_keypair();
    let gens = PublicGenerators::derive(4).unwrap();
    let msgs = sample_messages();
    let sig = sign(&sk, &gens, &msgs).expect("sign");
    let nonce = b"same-nonce";

    let p1 = create_proof(&pk, &gens, &sig, &msgs, &[1], nonce).expect("proof 1");
    let p2 = create_proof(&pk, &gens, &sig, &msgs, &[1], nonce).expect("proof 2");

    assert_ne!(p1.a_prime, p2.a_prime);
    assert_ne!(p1.a_bar, p2.a_bar);
    assert_ne!(p1.d, p2.d);
    assert_ne!(p1.challenge, p2.challenge);
    assert_ne!(p1.to_bytes().unwrap(), p2.to_bytes().unwrap());

    let disclosed = [(1, msgs[1])];
    assert_eq!(verify_proof(&pk, &gens, &p1, &disclosed, msgs.len(), nonce), Ok(true));
    assert_eq!(verify_proof(&pk, &gens, &p2, &disclosed, msgs.len(), nonce), Ok(true));
}

#[test]
fn proof_soundness_rejects_all_tampering_and_invalid_inputs() {
    let (sk, pk) = generate_keypair();
    let (_other_sk, other_pk) = generate_keypair();
    let gens = PublicGenerators::derive(4).unwrap();
    let msgs = sample_messages();
    let sig = sign(&sk, &gens, &msgs).expect("sign");
    let nonce = b"challenge-nonce-42";

    let proof = create_proof(&pk, &gens, &sig, &msgs, &[0, 2], nonce).expect("create_proof");
    let disclosed = [(0, msgs[0]), (2, msgs[2])];
    assert_eq!(
        verify_proof(&pk, &gens, &proof, &disclosed, msgs.len(), nonce),
        Ok(true)
    );

    // 1. Tampered disclosed message value.
    let bad_msg = [(0, msgs[0]), (2, message_to_fr(b"clearance:root"))];
    assert_eq!(
        verify_proof(&pk, &gens, &proof, &bad_msg, msgs.len(), nonce),
        Ok(false)
    );

    // 2. Wrong disclosed index (against proof.disclosed_indices AND with proof.disclosed_indices mutated).
    let wrong_idx_pairs = [(0, msgs[0]), (3, msgs[2])];
    assert_eq!(
        verify_proof(&pk, &gens, &proof, &wrong_idx_pairs, msgs.len(), nonce),
        Err(BbsError::InvalidDisclosureSet)
    );
    let mut swapped_proof = proof.clone();
    swapped_proof.disclosed_indices = vec![0, 3];
    assert_eq!(
        verify_proof(&pk, &gens, &swapped_proof, &wrong_idx_pairs, msgs.len(), nonce),
        Ok(false)
    );

    // 3. Wrong nonce / wrong public key / wrong total_message_count.
    assert_eq!(
        verify_proof(&pk, &gens, &proof, &disclosed, msgs.len(), b"other-nonce"),
        Ok(false)
    );
    assert_eq!(
        verify_proof(&other_pk, &gens, &proof, &disclosed, msgs.len(), nonce),
        Ok(false)
    );
    assert!(matches!(
        verify_proof(&pk, &gens, &proof, &disclosed, msgs.len() - 1, nonce),
        Err(BbsError::InvalidDisclosureSet) | Err(BbsError::ResponseCountMismatch { .. })
    ));

    // 4. Tampered commitment points and responses.
    let mut bad_a_prime = proof.clone();
    bad_a_prime.a_prime = (bad_a_prime.a_prime + G1Affine::generator()).into();
    assert_eq!(
        verify_proof(&pk, &gens, &bad_a_prime, &disclosed, msgs.len(), nonce),
        Ok(false)
    );

    let mut bad_a_bar = proof.clone();
    bad_a_bar.a_bar = (bad_a_bar.a_bar + G1Affine::generator()).into();
    assert_eq!(
        verify_proof(&pk, &gens, &bad_a_bar, &disclosed, msgs.len(), nonce),
        Ok(false)
    );

    let mut bad_d = proof.clone();
    bad_d.d = (bad_d.d + G1Affine::generator()).into();
    assert_eq!(
        verify_proof(&pk, &gens, &bad_d, &disclosed, msgs.len(), nonce),
        Ok(false)
    );

    let mut bad_resp = proof.clone();
    bad_resp.m_hat[0] += Fr::from(1u64);
    assert_eq!(
        verify_proof(&pk, &gens, &bad_resp, &disclosed, msgs.len(), nonce),
        Ok(false)
    );

    let mut bad_challenge = proof.clone();
    bad_challenge.challenge += Fr::from(1u64);
    assert_eq!(
        verify_proof(&pk, &gens, &bad_challenge, &disclosed, msgs.len(), nonce),
        Ok(false)
    );

    // 5. Identity points in proof fail closed.
    let mut id_ap = proof.clone();
    id_ap.a_prime = G1Affine::zero();
    assert_eq!(
        verify_proof(&pk, &gens, &id_ap, &disclosed, msgs.len(), nonce),
        Err(BbsError::InvalidPoint)
    );

    let mut id_ab = proof.clone();
    id_ab.a_bar = G1Affine::zero();
    assert_eq!(
        verify_proof(&pk, &gens, &id_ab, &disclosed, msgs.len(), nonce),
        Err(BbsError::InvalidPoint)
    );

    let mut id_d = proof.clone();
    id_d.d = G1Affine::zero();
    assert_eq!(
        verify_proof(&pk, &gens, &id_d, &disclosed, msgs.len(), nonce),
        Err(BbsError::InvalidPoint)
    );

    // 6. Duplicate or out-of-bounds disclosed indices and response count mismatch.
    assert_eq!(
        create_proof(&pk, &gens, &sig, &msgs, &[1, 1], nonce),
        Err(BbsError::InvalidDisclosureSet)
    );
    assert_eq!(
        create_proof(&pk, &gens, &sig, &msgs, &[4], nonce),
        Err(BbsError::InvalidDisclosureSet)
    );
    let mut short_resp = proof.clone();
    short_resp.m_hat.pop();
    assert_eq!(
        verify_proof(&pk, &gens, &short_resp, &disclosed, msgs.len(), nonce),
        Err(BbsError::ResponseCountMismatch {
            expected: 2,
            actual: 1
        })
    );

    // 7. Wrong-subgroup G1 point (0, 2) has order 3 on E(Fq), not in prime-order r subgroup.
    let small_order_g1 = G1Affine::new_unchecked(Fq::zero(), Fq::from(2u64));
    assert!(small_order_g1.is_on_curve());
    assert!(!small_order_g1.is_in_correct_subgroup_assuming_on_curve());
    let mut bad_sig_bytes = sig.to_bytes().unwrap();
    let mut small_order_bytes = Vec::new();
    small_order_g1
        .serialize_compressed(&mut small_order_bytes)
        .unwrap();
    bad_sig_bytes[..48].copy_from_slice(&small_order_bytes);
    assert!(BbsSignature::from_bytes(&bad_sig_bytes).is_err());

    let mut bad_proof_bytes = proof.to_bytes().unwrap();
    bad_proof_bytes[..48].copy_from_slice(&small_order_bytes);
    assert!(BbsSelectiveDisclosureProof::from_bytes(&bad_proof_bytes).is_err());
}
