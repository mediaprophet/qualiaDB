// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;
use qualia_vault::{encode_mldsa65_vk, q_hash, NQuin, VaultBranch, VaultMasterSeed};

fn base_gate(entity_class: EntityClass, subject_digest: [u8; 32]) -> JurisdictionalGateInput<'static> {
    JurisdictionalGateInput {
        entity_class,
        subject_digest,
        origin_iso3166: 36,
        destination_iso3166: 36,
        is_humanitarian_basic_needs: false,
        humanitarian_credential: None,
        is_protected_humanitarian_subject: false,
        humanitarian_fiduciary_endorsement: None,
        has_state_tax_id: true,
        unsc_sanctions_root: None,
        subject_unsc_exclusion_proof: None,
        autonomous_sanctions_active: false,
        autonomous_sanctions_nexus_iso3166: None,
        autonomous_sanctions_root: None,
        subject_autonomous_exclusion_proof: None,
        domestic_statutory_permit: None,
        custodial_residency_locked: false,
        custodial_residency_proof: None,
        dual_use_controlled: false,
        dual_use_permit: None,
        ubo_graph: None,
        ubo_root_index: 0,
        biosecurity: None,
    }
}

fn sign_ibc(
    seed: u8,
    hmc: [u8; 32],
    motif: [u8; 32],
    root: [u8; 32],
    expiry: u64,
) -> (IbcClearanceAttestation, [u8; 32]) {
    let (sk, vk) = VaultMasterSeed::from_bytes([seed; 32])
        .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"ibc");
    let pk_bytes = encode_mldsa65_vk(&vk);
    let body_id = *blake3::hash(&pk_bytes).as_bytes();
    let msg = ibc_clearance_message(&hmc, &motif, &root, &body_id, expiry);
    let sig = sk
        .sign_deterministic(&msg, CTX_IBC_BIOSECURITY_CLEARANCE)
        .unwrap();
    let mut sig_bytes = [0u8; ML_DSA_65_SIG_LEN];
    sig_bytes.copy_from_slice(sig.encode().as_slice());
    (
        IbcClearanceAttestation {
            ibc_public_key: pk_bytes,
            signature: sig_bytes,
            accredited_body_id: body_id,
            expiry_epoch: expiry,
        },
        body_id,
    )
}

#[test]
fn unscr_carve_out_requires_verified_credential_and_autonomous_nexus() {
    let designated = [[0x10u8; 32], [0x30u8; 32]];
    let unsc_root = compute_sorted_merkle_root(&designated).unwrap();
    let p_fid = build_exclusion_proof(&designated, &[0x21u8; 32]).unwrap();
    let p_nat = build_exclusion_proof(&designated, &[0x22u8; 32]).unwrap();
    let ubo = [
        UboNode { entity_digest: [0x21u8; 32], entity_class: EntityClass::PersonaFictaFiduciary, parent_indices: &[1], exclusion_proof: Some(&p_fid) },
        UboNode { entity_digest: [0x22u8; 32], entity_class: EntityClass::NaturalPerson, parent_indices: &[], exclusion_proof: Some(&p_nat) },
    ];
    let hum_pin = [[0xC1u8; 32]];
    let permit_pin = [[0xD1u8; 32]];
    let mut gate = base_gate(EntityClass::PersonaFictaFiduciary, [0x21u8; 32]);
    gate.ubo_graph = Some(&ubo);
    gate.unsc_sanctions_root = Some(unsc_root);
    gate.is_humanitarian_basic_needs = true;

    // Self-declared humanitarian_basic_needs MUST NOT bypass UNSC sanctions.
    assert_eq!(
        evaluate_jurisdictional_gate(&gate),
        Ok(JurisOutcome::BlockedSanctionsOrProliferation)
    );

    gate.humanitarian_credential = Some(VerifiedCredentialDigest {
        proof_digest: [0xC1u8; 32],
        pinned_allowlist: &hum_pin,
    });
    assert_eq!(
        evaluate_jurisdictional_gate(&gate),
        Ok(JurisOutcome::PermittedUnderHumanitarianCarveOut)
    );

    // Autonomous sanctions nexus matches origin=36 -> requires domestic permit digest.
    gate.autonomous_sanctions_active = true;
    gate.autonomous_sanctions_nexus_iso3166 = Some(36);
    assert_eq!(
        evaluate_jurisdictional_gate(&gate),
        Ok(JurisOutcome::BlockedMissingStatutoryPermit)
    );

    // Non-matching nexus (840 vs 36->36) does not trigger AU autonomous sanctions.
    gate.autonomous_sanctions_nexus_iso3166 = Some(840);
    assert_eq!(
        evaluate_jurisdictional_gate(&gate),
        Ok(JurisOutcome::PermittedUnderHumanitarianCarveOut)
    );

    gate.autonomous_sanctions_nexus_iso3166 = Some(36);
    gate.domestic_statutory_permit = Some(VerifiedCredentialDigest {
        proof_digest: [0xD1u8; 32],
        pinned_allowlist: &permit_pin,
    });
    assert_eq!(
        evaluate_jurisdictional_gate(&gate),
        Ok(JurisOutcome::PermittedUnderHumanitarianCarveOut)
    );
}

#[test]
fn protected_humanitarian_failsafe_and_mandatory_ubo_and_natural_person_sink() {
    let mut gate = base_gate(EntityClass::NaturalPerson, [0x22u8; 32]);
    gate.is_protected_humanitarian_subject = true;
    gate.has_state_tax_id = false;
    gate.origin_iso3166 = 0;
    gate.destination_iso3166 = 0;
    gate.dual_use_controlled = true;
    assert_eq!(evaluate_jurisdictional_gate(&gate), Err(JurisError::MissingFiduciaryEndorsement));

    // Missing UBO graph fails closed for commercial and fiduciary entities.
    let comm = base_gate(EntityClass::PersonaFictaCommercial, [0x11u8; 32]);
    assert_eq!(
        evaluate_jurisdictional_gate(&comm),
        Ok(JurisOutcome::BlockedSanctionsOrProliferation)
    );
    let fid = base_gate(EntityClass::PersonaFictaFiduciary, [0x11u8; 32]);
    assert_eq!(
        evaluate_jurisdictional_gate(&fid),
        Ok(JurisOutcome::BlockedSanctionsOrProliferation)
    );

    // Reject NaturalPerson with parents, cycles, and non-zero trailing Merkle siblings.
    let sanctioned = [[0x05u8; 32], [0x50u8; 32]];
    let root = compute_sorted_merkle_root(&sanctioned).unwrap();
    let p0 = build_exclusion_proof(&sanctioned, &[0x11u8; 32]).unwrap();
    let p1 = build_exclusion_proof(&sanctioned, &[0x12u8; 32]).unwrap();
    let np_with_parent = [
        UboNode { entity_digest: [0x11u8; 32], entity_class: EntityClass::NaturalPerson, parent_indices: &[1], exclusion_proof: Some(&p0) },
        UboNode { entity_digest: [0x12u8; 32], entity_class: EntityClass::NaturalPerson, parent_indices: &[], exclusion_proof: Some(&p1) },
    ];
    assert_eq!(
        verify_persona_ficta_ubo_exclusions(&np_with_parent, 0, &root),
        Err(JurisError::NaturalPersonWithParents)
    );

    let mut malleable = build_inclusion_proof(&sanctioned, 0).unwrap();
    malleable.siblings[malleable.depth as usize] = [0xFFu8; 32];
    assert_eq!(malleable.verify(&root), Err(JurisError::InvalidMerkleProof));

    // Custodial residency lock requires pinned proof digest.
    let mut res_gate = base_gate(EntityClass::NaturalPerson, [0x22u8; 32]);
    res_gate.custodial_residency_locked = true;
    assert_eq!(
        evaluate_jurisdictional_gate(&res_gate),
        Ok(JurisOutcome::BlockedCustodialResidency)
    );
    let res_pin = [[0xE1u8; 32]];
    res_gate.custodial_residency_proof = Some(VerifiedCredentialDigest {
        proof_digest: [0xE1u8; 32],
        pinned_allowlist: &res_pin,
    });
    assert_eq!(evaluate_jurisdictional_gate(&res_gate), Ok(JurisOutcome::Permitted));
}

#[test]
fn biosecurity_ibc_and_nquin_zero_phi_multi_motif_verification() {
    let toxins = [[0x20u8; 32], [0x40u8; 32], [0x60u8; 32]];
    let toxin_root = compute_sorted_merkle_root(&toxins).unwrap();
    let (hmc, m1, m2) = ([0xAAu8; 32], [0x30u8; 32], [0x50u8; 32]);
    let p1 = build_exclusion_proof(&toxins, &m1).unwrap();
    let p2 = build_exclusion_proof(&toxins, &m2).unwrap();
    let (att1, id1) = sign_ibc(1, hmc, m1, toxin_root, 500);
    let (att2, id2) = sign_ibc(2, hmc, m1, toxin_root, 500);
    let trusted = [id1, id2];
    let ok_in = BiosecurityClearanceInput {
        target_structure_hmc_blake3: hmc, motif_digest: m1, toxin_exclusion_root: toxin_root,
        toxin_exclusion_proof: &p1, zero_phi_verified: true, now_epoch: 100,
        trusted_ibc_pk_digests: &trusted, attestations: &[att1, att2],
    };
    assert_eq!(verify_biosecurity_ibc_clearance(&ok_in), Ok(()));

    let ubo = [
        UboNode { entity_digest: [0x77u8; 32], entity_class: EntityClass::PersonaFictaFiduciary, parent_indices: &[1], exclusion_proof: None },
        UboNode { entity_digest: [0x78u8; 32], entity_class: EntityClass::NaturalPerson, parent_indices: &[], exclusion_proof: None },
    ];
    let mut gate = base_gate(EntityClass::PersonaFictaFiduciary, [0x77u8; 32]);
    gate.ubo_graph = Some(&ubo);
    gate.biosecurity = Some(&ok_in);
    assert_eq!(evaluate_jurisdictional_gate(&gate), Ok(JurisOutcome::Permitted));

    let motifs = [m1, m2];
    let binding = compute_bio_motif_binding_digest(&hmc, &motifs);
    let clean_nquins = [NQuin { predicate_id: q_hash("https://schema.qualiadb.org/bio/v1#targetFold"), ..NQuin::default() }];
    assert_eq!(
        verify_bio_zero_phi_and_motifs(&clean_nquins, &hmc, &motifs, &binding, &toxin_root, &[p1, p2]),
        Ok(())
    );
    let phi_nquins = [NQuin {
        predicate_id: q_hash("https://schema.qualiadb.org/wellfair/v1#InalienableBiometricShape"),
        ..NQuin::default()
    }];
    assert_eq!(
        verify_bio_zero_phi_and_motifs(&phi_nquins, &hmc, &motifs, &binding, &toxin_root, &[p1, p2]),
        Err(JurisError::ZeroPhiViolation)
    );
    let wrong_hmc = [0xBBu8; 32];
    assert_eq!(
        verify_bio_zero_phi_and_motifs(&clean_nquins, &wrong_hmc, &motifs, &binding, &toxin_root, &[p1, p2]),
        Err(JurisError::MissingMotifBinding)
    );
}
