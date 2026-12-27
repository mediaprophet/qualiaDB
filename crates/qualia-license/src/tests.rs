// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

extern crate std;

use std::time::Instant;
use std::vec::Vec;

use ml_dsa::{ExpandedSigningKey, MlDsa65};
use qualia_snow::{SNOW_ALPHA, SNOW_K};
use qualia_vault::{
    encode_mldsa65_vk, sign_hybrid_voucher, LeU128, ScopedVelocityEnvelope, VaultBranch,
    VaultMasterSeed, DOMAIN_MASK_SOFTWARE_METERING,
};

use super::*;

fn quorum_keys() -> (Vec<ExpandedSigningKey<MlDsa65>>, Vec<[u8; 32]>) {
    let mut sks = Vec::with_capacity(SNOW_K);
    let mut pins = Vec::with_capacity(SNOW_K);
    for i in 0..SNOW_K {
        let (sk, vk) = VaultMasterSeed::from_bytes([0x40 + i as u8; 32])
            .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, i as u64 + 1, b"quorum");
        pins.push(*blake3::hash(&encode_mldsa65_vk(&vk)).as_bytes());
        sks.push(sk);
    }
    (sks, pins)
}

fn sign_cert<'a>(
    sks: &[ExpandedSigningKey<MlDsa65>],
    artifact_root: [u8; 32],
    cap_units: LeU128,
    final_vertex_id: [u8; 32],
    subject_digest: [u8; 32],
    epoch: u64,
    signers: usize,
    out: &'a mut Vec<StewardTicketAttestation>,
) -> ThresholdRecoupmentCertificate<'a> {
    out.clear();
    for (i, sk) in sks.iter().take(signers).enumerate() {
        let mut tid = [0u8; 32];
        tid[0] = (i + 1) as u8;
        tid[1..9].copy_from_slice(&epoch.to_le_bytes());
        tid[9..17].copy_from_slice(&subject_digest[0..8]);
        out.push(
            sign_steward_ticket_attestation(subject_digest, tid, epoch, epoch + 100, 0x0620, sk)
                .unwrap(),
        );
    }
    ThresholdRecoupmentCertificate {
        artifact_merkle_root: artifact_root,
        cap_micro_units: cap_units,
        final_vertex_id,
        subject_digest,
        finality_epoch: epoch,
        attestations: out.as_slice(),
    }
}

fn base_cap(artifact: [u8; 32], cap_units: u64) -> RecoupmentCap {
    RecoupmentCap {
        artifact_merkle_root: artifact,
        policy_digest: [0xCCu8; 32],
        cap_micro_units: LeU128::from_u64(cap_units),
        max_pharma_fee_bps: 500,
        profile: LicenseProfile::HealthCommonsOpenMedicine as u8,
        perpetual_fees_prohibited: 1,
        _reserved_pad: [0u8; 10],
    }
}

#[test]
fn pinned_humanitarian_credential_window_and_unlinkable_tokens() {
    let fid = VaultMasterSeed::from_bytes([0x11u8; 32]);
    let (fid_sk, fid_vk) = fid.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"fid");
    let trusted = [*blake3::hash(&encode_mldsa65_vk(&fid_vk)).as_bytes()];

    // Reject zero subject_commitment and inverted epoch window (issued > expiry).
    assert_eq!(
        BlindedHumanitarianCredential::sign(LicenseCallerClass::NaturalPerson, [0u8; 32], 10, 200, [0x33u8; 32], &fid_sk),
        Err(LicenseError::ZeroSubjectCommitment)
    );
    assert_eq!(
        BlindedHumanitarianCredential::sign(LicenseCallerClass::NaturalPerson, [0x22u8; 32], 200, 100, [0x33u8; 32], &fid_sk),
        Err(LicenseError::InvalidEpochWindow)
    );
    let cred = BlindedHumanitarianCredential::sign(LicenseCallerClass::NaturalPerson, [0x22u8; 32], 10, 200, [0x33u8; 32], &fid_sk).unwrap();
    assert_eq!(cred.verify_pinned(100, &trusted), Ok(()));
    assert_eq!(
        BlindedHumanitarianCredential { subject_commitment: [0u8; 32], ..cred }.verify(100),
        Err(LicenseError::ZeroSubjectCommitment)
    );

    // Freshness-bound HumanitarianPresentationToken checks nonce, context, and age.
    let (nonce, ctx) = ([0x71u8; 32], [0x72u8; 32]);
    assert_eq!(create_presentation_token(cred, [0u8; 32], ctx, 100), Err(LicenseError::InvalidPresentationToken));
    assert_eq!(create_presentation_token(cred, nonce, [0u8; 32], 100), Err(LicenseError::InvalidPresentationToken));
    let ptok = create_presentation_token(cred, nonce, ctx, 100).unwrap();
    assert_eq!(verify_presentation_token(&ptok, &ctx, 120, 60, &trusted), Ok(()));
    assert_eq!(verify_presentation_token(&ptok, &[0x99u8; 32], 120, 60, &trusted), Err(LicenseError::InvalidPresentationToken));
    assert_eq!(verify_presentation_token(&ptok, &ctx, 161, 60, &trusted), Err(LicenseError::ExpiredCredential));

    // Unlinkable per-presentation tokens differ across epochs/salts and never leak static fields.
    let tok_a = cred.derive_presentation_token(1, &[0xA1u8; 32]);
    let tok_b = cred.derive_presentation_token(2, &[0xA1u8; 32]);
    let tok_c = cred.derive_presentation_token(1, &[0xB2u8; 32]);
    assert!(tok_a != tok_b && tok_a != tok_c && tok_b != tok_c && tok_a != cred.subject_commitment);
    assert_ne!(tok_a.as_slice(), &cred.signature[..32]);
    let (x1, tag1) = cred.derive_rln_presentation_tag(10, &[0x01u8; 32]);
    let (x2, tag2) = cred.derive_rln_presentation_tag(11, &[0x01u8; 32]);
    assert!(x1 != x2 || tag1 != tag2);

    let req = LicenseGateRequest {
        artifact_merkle_root: [0xAAu8; 32],
        caller_class: LicenseCallerClass::NaturalPerson,
        profile: LicenseProfile::StandardFiniteRecoupment,
        max_pharma_fee_bps: 0,
        current_phase: RuntimeLicensePhase::ActiveCostRecovery,
        now_epoch: 100,
        min_finality_epoch: 90,
        key_binding_salt: [0u8; 32],
        requested_units: LeU128::from_u64(5_000),
        remaining_cap_units: LeU128::from_u64(100_000),
        automated_agent_principal_commitment: None,
        credential: Some(&cred),
        trusted_issuer_pk_digests: &trusted,
        velocity_envelope: None,
        channel_voucher: None,
    };
    let ok_dec = evaluate_license_gate_verified(&req, None, None, None, &[], None);
    assert_eq!(
        (ok_dec.outcome, ok_dec.metered_units_due, ok_dec.zero_cost_unlocked),
        (LicenseGateOutcome::PermittedZeroCostOffline as u8, LeU128::ZERO, 1)
    );
    assert_eq!(req.caller_class.to_juris_entity_class(), EntityClass::NaturalPerson);

    let (rogue_sk, _) = VaultMasterSeed::from_bytes([0x99u8; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 0, b"self");
    let self_signed = BlindedHumanitarianCredential::sign(LicenseCallerClass::NaturalPerson, [0x44u8; 32], 10, 200, [0x55u8; 32], &rogue_sk).unwrap();
    assert_eq!(self_signed.verify_pinned(100, &trusted), Err(LicenseError::UntrustedCredentialIssuer));
    let denied = evaluate_license_gate_verified(&LicenseGateRequest { credential: Some(&self_signed), ..req }, None, None, None, &[], None);
    assert_eq!((denied.outcome, denied.zero_cost_unlocked), (LicenseGateOutcome::DeniedUntrustedOrInvalidCredential as u8, 0));
}

#[test]
fn commercial_gate_verified_binding_principal_velocity_and_threshold_sunset() {
    let artifact = [0xBBu8; 32];
    let corp = VaultMasterSeed::from_bytes([0x77u8; 32]);
    let s_sk = corp.derive_schnorr_key(VaultBranch::CommercialContracts, 1, b"lic");
    let s_vk = *s_sk.verifying_key();
    let (m_sk, m_vk) = corp.derive_mldsa65_keypair(VaultBranch::CommercialContracts, 1, b"lic");
    let slash = corp.derive_rln_slash_key(VaultBranch::CommercialContracts, 1, b"lic").unwrap();
    let (q_sks, q_pins) = quorum_keys();
    let salt = [0x5Au8; 32];
    let key_commit_comm = compute_entity_key_commitment(LicenseCallerClass::CommercialEntity as u8, &s_vk, &m_vk, &salt);
    let key_commit_agent = compute_entity_key_commitment(LicenseCallerClass::AutomatedAgent as u8, &s_vk, &m_vk, &salt);

    let env = ScopedVelocityEnvelope {
        envelope_id: [0x51u8; 32],
        entity_class_commitment: key_commit_comm,
        allowed_domain_mask: DOMAIN_MASK_SOFTWARE_METERING,
        max_units_per_24h: LeU128::from_u64(4_000),
        expiry_epoch: 500,
        authority_tree_proof_root: [0x53u8; 32],
    };
    let env_agent = ScopedVelocityEnvelope { entity_class_commitment: key_commit_agent, ..env };
    let bound = bind_envelope_and_artifact(&env.envelope_id, &artifact);

    let or_voucher = sign_hybrid_voucher([0x61u8; 32], env.envelope_id, LeU128::from_u64(2_500), 1, 4, slash, [0x62u8; 32], &s_sk, &m_sk).unwrap();
    let v1 = sign_hybrid_voucher([0x61u8; 32], bound, LeU128::from_u64(2_500), 1, 4, slash, [0x62u8; 32], &s_sk, &m_sk).unwrap();
    let v2 = sign_hybrid_voucher([0x61u8; 32], bound, LeU128::from_u64(4_000), 2, 4, slash, [0x63u8; 32], &s_sk, &m_sk).unwrap();
    let v3_over = sign_hybrid_voucher([0x61u8; 32], bound, LeU128::from_u64(4_001), 3, 4, slash, [0x64u8; 32], &s_sk, &m_sk).unwrap();

    let mut ch_buf = [ChannelHighWater::EMPTY; 4];
    let cap = base_cap(artifact, 4_000);
    assert_eq!(RecoupmentTracker::new(RecoupmentCap { _reserved_pad: [1u8; 10], ..cap }, &mut ch_buf).err(), Some(LicenseError::NonZeroPadding));
    assert_eq!(RecoupmentTracker::new(RecoupmentCap { profile: 0xFF, ..cap }, &mut ch_buf).err(), Some(LicenseError::InvalidProfile));
    assert_eq!(RecoupmentTracker::new(RecoupmentCap { max_pharma_fee_bps: 501, ..cap }, &mut ch_buf).err(), Some(LicenseError::ExcessivePharmaFeeBps));

    let mut tracker = RecoupmentTracker::new(cap, &mut ch_buf).unwrap();
    let mut att_buf = Vec::new();
    let base_req = LicenseGateRequest {
        artifact_merkle_root: artifact,
        caller_class: LicenseCallerClass::CommercialEntity,
        profile: LicenseProfile::HealthCommonsOpenMedicine,
        max_pharma_fee_bps: 500,
        current_phase: RuntimeLicensePhase::ActiveCostRecovery,
        now_epoch: 100,
        min_finality_epoch: 90,
        key_binding_salt: salt,
        requested_units: LeU128::from_u64(2_500),
        remaining_cap_units: LeU128::from_u64(4_000),
        automated_agent_principal_commitment: None,
        credential: None,
        trusted_issuer_pk_digests: &[],
        velocity_envelope: Some(&env),
        channel_voucher: Some(&v1),
    };

    // Self-declared sunset without tracker AND spoofed cap=1 cert with active tracker MUST fail closed.
    let fake_sunset = evaluate_license_gate_verified(
        &LicenseGateRequest { current_phase: RuntimeLicensePhase::RecoupedCommonsMaintenance, remaining_cap_units: LeU128::ZERO, ..base_req },
        Some(&s_vk), Some(&m_vk), None, &q_pins, None,
    );
    assert_eq!(fake_sunset.outcome, LicenseGateOutcome::DeniedInvalidThresholdCertificate as u8);
    let spoof_subj = sunset_subject_digest(&artifact, LeU128::from_u64(1), &[0xEEu8; 32]);
    let spoof_cert = sign_cert(&q_sks, artifact, LeU128::from_u64(1), [0xEEu8; 32], spoof_subj, 100, SNOW_ALPHA, &mut att_buf);
    assert_eq!(
        evaluate_license_gate_verified(
            &LicenseGateRequest { current_phase: RuntimeLicensePhase::RecoupedCommonsMaintenance, remaining_cap_units: LeU128::ZERO, ..base_req },
            Some(&s_vk), Some(&m_vk), Some(&spoof_cert), &q_pins, Some(&mut tracker),
        ).outcome,
        LicenseGateOutcome::DeniedInvalidThresholdCertificate as u8
    );

    // Reject pharma fee > 500 bps, min_finality_epoch == 0, orphan AutomatedAgent, unpinned keys.
    assert_eq!(
        evaluate_license_gate_verified(&LicenseGateRequest { max_pharma_fee_bps: 501, ..base_req }, Some(&s_vk), Some(&m_vk), None, &q_pins, Some(&mut tracker)).outcome,
        LicenseGateOutcome::DeniedInvalidProfile as u8
    );
    assert_eq!(
        evaluate_license_gate_verified(&LicenseGateRequest { min_finality_epoch: 0, ..base_req }, Some(&s_vk), Some(&m_vk), None, &q_pins, Some(&mut tracker)).outcome,
        LicenseGateOutcome::DeniedInvalidThresholdCertificate as u8
    );
    assert_eq!(
        evaluate_license_gate_verified(&LicenseGateRequest { caller_class: LicenseCallerClass::AutomatedAgent, velocity_envelope: Some(&env_agent), ..base_req }, Some(&s_vk), Some(&m_vk), None, &q_pins, Some(&mut tracker)).outcome,
        LicenseGateOutcome::DeniedEnvelopeScopeOrExpiry as u8
    );
    assert_eq!(
        evaluate_license_gate_verified(&LicenseGateRequest { key_binding_salt: [0x99u8; 32], ..base_req }, Some(&s_vk), Some(&m_vk), None, &q_pins, Some(&mut tracker)).outcome,
        LicenseGateOutcome::DeniedUnpinnedEntityKeys as u8
    );

    // Reject OR-bound voucher and insufficient 13/20 quorum cert.
    assert_eq!(
        evaluate_license_gate_verified(&LicenseGateRequest { channel_voucher: Some(&or_voucher), ..base_req }, Some(&s_vk), Some(&m_vk), None, &q_pins, Some(&mut tracker)).outcome,
        LicenseGateOutcome::DeniedInvalidVoucher as u8
    );
    let subj1 = gate_subject_digest(&artifact, &v1.signing_digest(), LeU128::from_u64(2_500));
    let short_cert = sign_cert(&q_sks, artifact, cap.cap_micro_units, [0x01u8; 32], subj1, 100, SNOW_ALPHA - 1, &mut att_buf);
    assert_eq!(
        evaluate_license_gate_verified(&base_req, Some(&s_vk), Some(&m_vk), Some(&short_cert), &q_pins, Some(&mut tracker)).outcome,
        LicenseGateOutcome::DeniedInvalidThresholdCertificate as u8
    );

    // Shuffled ticket_id order MUST yield identical certificate digest.
    let cert1 = sign_cert(&q_sks, artifact, cap.cap_micro_units, [0x01u8; 32], subj1, 100, SNOW_ALPHA, &mut att_buf);
    let d_fwd = verify_threshold_certificate(&cert1, &artifact, &subj1, 90, 100, &q_pins).unwrap();
    let mut rev_atts = cert1.attestations.to_vec();
    rev_atts.reverse();
    let cert1_rev = ThresholdRecoupmentCertificate { attestations: &rev_atts, ..cert1 };
    assert_eq!(d_fwd, verify_threshold_certificate(&cert1_rev, &artifact, &subj1, 90, 100, &q_pins).unwrap());

    // Valid 14/20 cert + grounded AutomatedAgent advances recoupment.
    let d1 = evaluate_license_gate_verified(
        &LicenseGateRequest { caller_class: LicenseCallerClass::AutomatedAgent, velocity_envelope: Some(&env_agent), automated_agent_principal_commitment: Some(key_commit_agent), ..base_req },
        Some(&s_vk), Some(&m_vk), Some(&cert1), &q_pins, Some(&mut tracker),
    );
    assert_eq!((d1.outcome, d1.metered_units_due, d1.remaining_cap_units), (LicenseGateOutcome::PermittedActiveMetering as u8, LeU128::from_u64(2_500), LeU128::from_u64(1_500)));

    // Replay nonce 1 MUST fail; velocity ceiling rejects over-cap delta.
    assert_eq!(
        evaluate_license_gate_verified(&base_req, Some(&s_vk), Some(&m_vk), Some(&cert1), &q_pins, Some(&mut tracker)).outcome,
        LicenseGateOutcome::DeniedInvalidVoucher as u8
    );
    let subj_over = gate_subject_digest(&artifact, &v3_over.signing_digest(), LeU128::from_u64(1_501));
    let cert_over = sign_cert(&q_sks, artifact, cap.cap_micro_units, [0x03u8; 32], subj_over, 102, SNOW_ALPHA, &mut att_buf);
    assert_eq!(
        evaluate_license_gate_verified(
            &LicenseGateRequest { channel_voucher: Some(&v3_over), requested_units: LeU128::from_u64(1_501), now_epoch: 102, ..base_req },
            Some(&s_vk), Some(&m_vk), Some(&cert_over), &q_pins, Some(&mut tracker),
        ).outcome,
        LicenseGateOutcome::DeniedEnvelopeScopeOrExpiry as u8
    );

    // Reject zero delta, unpinned keys, and intra-window epoch regression (100 -> 105 -> 102) in submit_delta_vertex.
    let comm_cls = LicenseCallerClass::CommercialEntity as u8;
    let zero_v = RecoupmentDeltaVertex::new(artifact, [0x61u8; 32], v2.signing_digest(), LeU128::ZERO, 2, 105);
    let subj_z = vertex_subject_digest(&artifact, &zero_v.vertex_id, &v2.signing_digest());
    let cert_z = sign_cert(&q_sks, artifact, cap.cap_micro_units, zero_v.vertex_id, subj_z, 105, SNOW_ALPHA, &mut att_buf);
    assert_eq!(tracker.submit_delta_vertex(&zero_v, &v2, comm_cls, &salt, &s_vk, &m_vk, &env, &cert_z, &q_pins), Err(LicenseError::ZeroDeltaUnits));

    let v2_vert = RecoupmentDeltaVertex::new(artifact, [0x61u8; 32], v2.signing_digest(), LeU128::from_u64(1_500), 2, 101);
    let subj2 = vertex_subject_digest(&artifact, &v2_vert.vertex_id, &v2.signing_digest());
    let mut far_att_buf = Vec::new();
    let far_cert = sign_cert(&q_sks, artifact, cap.cap_micro_units, v2_vert.vertex_id, subj2, 101 + MAX_CERT_EPOCH_SKEW + 1, SNOW_ALPHA, &mut far_att_buf);
    assert_eq!(tracker.submit_delta_vertex(&v2_vert, &v2, comm_cls, &salt, &s_vk, &m_vk, &env, &far_cert, &q_pins), Err(LicenseError::InvalidThresholdCertificate));

    let cert2 = sign_cert(&q_sks, artifact, cap.cap_micro_units, v2_vert.vertex_id, subj2, 101, SNOW_ALPHA, &mut att_buf);
    assert_eq!(tracker.submit_delta_vertex(&v2_vert, &v2, comm_cls, &[0x99u8; 32], &s_vk, &m_vk, &env, &cert2, &q_pins), Err(LicenseError::UnpinnedEntityKeys));

    // Intra-window epoch regression: prev.window_start_epoch = 100, prev.last_epoch = 105, next = 102 -> NonMonotonicEpoch.
    let reg_prev = ChannelHighWater { channel_id: [0x61u8; 32], last_vertex_id: [0x01u8; 32], last_nonce: 1, window_start_epoch: 100, last_epoch: 105, last_cumulative_units: LeU128::from_u64(2_500), window_24h_units: LeU128::from_u64(2_500) };
    assert_eq!(
        recoupment::check_and_next_channel_state(Some(&reg_prev), &[0x61u8; 32], &[0x02u8; 32], 2, LeU128::from_u64(4_000), LeU128::from_u64(1_500), 102, LeU128::from_u64(4_000)),
        Err(LicenseError::NonMonotonicEpoch)
    );

    assert_eq!(tracker.submit_delta_vertex(&v2_vert, &v2, comm_cls, &salt, &s_vk, &m_vk, &env, &cert2, &q_pins), Ok(RuntimeLicensePhase::RecoupedCommonsMaintenance));
    assert!(tracker.is_recouped());

    // Verified sunset certificate matching tracker cap unlocks $0 RecoupedCommonsMaintenance.
    let sun_subj = sunset_subject_digest(&artifact, cap.cap_micro_units, &v2_vert.vertex_id);
    let sun_cert = sign_cert(&q_sks, artifact, cap.cap_micro_units, v2_vert.vertex_id, sun_subj, 105, SNOW_ALPHA, &mut att_buf);
    let sunset = evaluate_license_gate_verified(
        &LicenseGateRequest { current_phase: tracker.phase, remaining_cap_units: tracker.remaining_cap_units(), now_epoch: 105, ..base_req },
        Some(&s_vk), Some(&m_vk), Some(&sun_cert), &q_pins, Some(&mut tracker),
    );
    assert_eq!((sunset.outcome, sunset.metered_units_due, sunset.zero_cost_unlocked), (LicenseGateOutcome::PermittedRecoupedCommons as u8, LeU128::ZERO, 1));
    // Mismatched cap on sunset cert MUST fail even when tracker is recouped.
    let bad_cap_cert = sign_cert(&q_sks, artifact, LeU128::from_u64(1), v2_vert.vertex_id, spoof_subj, 105, SNOW_ALPHA, &mut att_buf);
    assert_eq!(
        evaluate_license_gate_verified(
            &LicenseGateRequest { current_phase: tracker.phase, remaining_cap_units: tracker.remaining_cap_units(), now_epoch: 105, ..base_req },
            Some(&s_vk), Some(&m_vk), Some(&bad_cap_cert), &q_pins, Some(&mut tracker),
        ).outcome,
        LicenseGateOutcome::DeniedInvalidThresholdCertificate as u8
    );
}

#[test]
fn scalable_1024_channels_and_50_concurrent_licensee_convergence() {
    let artifact = [0xDDu8; 32];
    let (q_sks, q_pins) = quorum_keys();
    let cap = base_cap(artifact, 50_000);
    let mut ch_buf = std::vec![ChannelHighWater::EMPTY; MAX_TRACKED_CHANNELS];
    let mut tracker = RecoupmentTracker::new(cap, &mut ch_buf).unwrap();
    assert_eq!(tracker.channel_capacity(), 1_024);

    struct LicenseeJob {
        vertex: RecoupmentDeltaVertex,
        voucher: HybridChannelVoucher,
        salt: [u8; 32],
        s_vk: k256::schnorr::VerifyingKey,
        m_vk: ml_dsa::VerifyingKey<MlDsa65>,
        env: ScopedVelocityEnvelope,
        atts: Vec<StewardTicketAttestation>,
        subj: [u8; 32],
    }
    let comm_cls = LicenseCallerClass::CommercialEntity as u8;
    let mut jobs = Vec::with_capacity(50);
    for i in 0..50usize {
        let seed = VaultMasterSeed::from_bytes([0x80u8.wrapping_add(i as u8); 32]);
        let s_sk = seed.derive_schnorr_key(VaultBranch::CommercialContracts, i as u64 + 1, b"lic50");
        let s_vk = *s_sk.verifying_key();
        let (m_sk, m_vk) = seed.derive_mldsa65_keypair(VaultBranch::CommercialContracts, i as u64 + 1, b"lic50");
        let slash = seed.derive_rln_slash_key(VaultBranch::CommercialContracts, i as u64 + 1, b"lic50").unwrap();
        let salt = [0x20u8.wrapping_add(i as u8); 32];
        let mut ch_id = [0u8; 32];
        ch_id[0..8].copy_from_slice(&(i as u64 + 1).to_le_bytes());
        let env = ScopedVelocityEnvelope {
            envelope_id: [0x10u8.wrapping_add(i as u8); 32],
            entity_class_commitment: compute_entity_key_commitment(comm_cls, &s_vk, &m_vk, &salt),
            allowed_domain_mask: DOMAIN_MASK_SOFTWARE_METERING,
            max_units_per_24h: LeU128::from_u64(5_000),
            expiry_epoch: 10_000,
            authority_tree_proof_root: [0x30u8.wrapping_add(i as u8); 32],
        };
        let bound = bind_envelope_and_artifact(&env.envelope_id, &artifact);
        let voucher = sign_hybrid_voucher(ch_id, bound, LeU128::from_u64(1_000), 1, 0, slash, [0xEEu8; 32], &s_sk, &m_sk).unwrap();
        let vertex = RecoupmentDeltaVertex::new(artifact, ch_id, voucher.signing_digest(), LeU128::from_u64(1_000), 1, 1_000);
        let subj = vertex_subject_digest(&artifact, &vertex.vertex_id, &voucher.signing_digest());
        let mut atts = Vec::with_capacity(SNOW_ALPHA);
        let _ = sign_cert(&q_sks, artifact, cap.cap_micro_units, vertex.vertex_id, subj, 1_000, SNOW_ALPHA, &mut atts);
        jobs.push(LicenseeJob { vertex, voucher, salt, s_vk, m_vk, env, atts, subj });
    }

    let started = Instant::now();
    let mut final_phase = RuntimeLicensePhase::ActiveCostRecovery;
    for job in &jobs {
        let cert = ThresholdRecoupmentCertificate {
            artifact_merkle_root: artifact, cap_micro_units: cap.cap_micro_units,
            final_vertex_id: job.vertex.vertex_id, subject_digest: job.subj,
            finality_epoch: 1_000, attestations: job.atts.as_slice(),
        };
        final_phase = tracker
            .submit_delta_vertex(&job.vertex, &job.voucher, comm_cls, &job.salt, &job.s_vk, &job.m_vk, &job.env, &cert, &q_pins)
            .unwrap();
    }
    let elapsed = started.elapsed();
    assert_eq!(final_phase, RuntimeLicensePhase::RecoupedCommonsMaintenance);
    assert_eq!((tracker.channel_count, tracker.remaining_cap_units(), tracker.accepted_vertices), (50, LeU128::ZERO, 50));
    assert!(elapsed.as_millis() < 2_500, "50-licensee convergence took {} ms", elapsed.as_millis());

    let mut cap_buf = std::vec![ChannelHighWater::EMPTY; MAX_TRACKED_CHANNELS];
    let mut cap_tracker = RecoupmentTracker::new(base_cap(artifact, 50_000_000), &mut cap_buf).unwrap();
    for idx in 0..MAX_TRACKED_CHANNELS {
        let mut ch = [0u8; 32];
        ch[0..8].copy_from_slice(&(idx as u64 + 1).to_le_bytes());
        let entry = ChannelHighWater { channel_id: ch, last_vertex_id: ch, last_nonce: 1, window_start_epoch: 100, last_epoch: 100, last_cumulative_units: LeU128::from_u64(10), window_24h_units: LeU128::from_u64(10) };
        assert_eq!(cap_tracker.upsert_channel(entry), Ok(()));
    }
    assert_eq!(cap_tracker.channel_count, MAX_TRACKED_CHANNELS);
    assert_eq!(cap_tracker.upsert_channel(ChannelHighWater { channel_id: [0xFEu8; 32], ..ChannelHighWater::EMPTY }), Err(LicenseError::ReplayTrackerCapacityFull));
}

#[test]
fn sheet5_open_medicine_250k_split_and_pharma_cap() {
    let split = compute_recoupment_splits(LeU128::from_u64(250_000)).unwrap();
    assert_eq!(
        (split.primary_or_wet_lab_units, split.core_deps_or_upstream_solver_units, split.coop_or_community_health_reserve_units),
        (LeU128::from_u64(175_000), LeU128::from_u64(50_000), LeU128::from_u64(25_000))
    );
    assert_eq!(compute_health_commons_pharma_fee(LeU128::from_u64(5_000_000), 500), Ok(split));
    assert_eq!(compute_health_commons_pharma_fee(LeU128::from_u64(5_000_000), 501), Err(LicenseError::ExcessivePharmaFeeBps));
}

#[test]
fn presentation_token_gate_rejects_expired_reused_and_wrong_context() {
    let fid = VaultMasterSeed::from_bytes([0x21u8; 32]);
    let (fid_sk, fid_vk) = fid.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"fid");
    let trusted = [*blake3::hash(&encode_mldsa65_vk(&fid_vk)).as_bytes()];
    let cred = BlindedHumanitarianCredential::sign(LicenseCallerClass::NaturalPerson, [0x22u8; 32], 10, 500, [0x33u8; 32], &fid_sk).unwrap();
    let (ctx, wrong_ctx) = ([0x72u8; 32], [0x99u8; 32]);
    let req = LicenseGateRequest {
        artifact_merkle_root: [0xAAu8; 32], caller_class: LicenseCallerClass::NaturalPerson,
        profile: LicenseProfile::StandardFiniteRecoupment, max_pharma_fee_bps: 0,
        current_phase: RuntimeLicensePhase::ActiveCostRecovery, now_epoch: 120, min_finality_epoch: 90,
        key_binding_salt: [0u8; 32], requested_units: LeU128::from_u64(1_000), remaining_cap_units: LeU128::from_u64(10_000),
        automated_agent_principal_commitment: None, credential: Some(&cred), trusted_issuer_pk_digests: &trusted,
        velocity_envelope: None, channel_voucher: None,
    };
    let (mut nonces, mut count) = ([[0u8; 32]; 2], 0usize);
    assert_eq!(evaluate_license_gate_with_presentation_token(&req, None, &ctx, 60, &mut nonces, &mut count, None, None, None, &[], None).outcome, LicenseGateOutcome::DeniedUntrustedOrInvalidCredential as u8);
    let t1 = create_presentation_token(cred, [0x01; 32], ctx, 100).unwrap();
    assert_eq!(evaluate_license_gate_with_presentation_token(&req, Some(&t1), &wrong_ctx, 60, &mut nonces, &mut count, None, None, None, &[], None).outcome, LicenseGateOutcome::DeniedUntrustedOrInvalidCredential as u8);
    let stale_req = LicenseGateRequest { now_epoch: 161, ..req };
    assert_eq!(evaluate_license_gate_with_presentation_token(&stale_req, Some(&t1), &ctx, 60, &mut nonces, &mut count, None, None, None, &[], None).outcome, LicenseGateOutcome::DeniedExpiredCredential as u8);
    let exp_req = LicenseGateRequest { now_epoch: 501, ..req };
    let t_exp = create_presentation_token(cred, [0x02; 32], ctx, 490).unwrap();
    assert_eq!(evaluate_license_gate_with_presentation_token(&exp_req, Some(&t_exp), &ctx, 60, &mut nonces, &mut count, None, None, None, &[], None).outcome, LicenseGateOutcome::DeniedExpiredCredential as u8);
    let ok = evaluate_license_gate_with_presentation_token(&req, Some(&t1), &ctx, 60, &mut nonces, &mut count, None, None, None, &[], None);
    assert_eq!((ok.outcome, ok.zero_cost_unlocked, count), (LicenseGateOutcome::PermittedZeroCostOffline as u8, 1, 1));
    assert_eq!(evaluate_license_gate_with_presentation_token(&req, Some(&t1), &ctx, 60, &mut nonces, &mut count, None, None, None, &[], None).outcome, LicenseGateOutcome::DeniedUntrustedOrInvalidCredential as u8);
    let t2 = create_presentation_token(cred, [0x03; 32], ctx, 100).unwrap();
    assert_eq!(evaluate_license_gate_with_presentation_token(&req, Some(&t2), &ctx, 60, &mut nonces, &mut count, None, None, None, &[], None).outcome, LicenseGateOutcome::PermittedZeroCostOffline as u8);
    let t3 = create_presentation_token(cred, [0x04; 32], ctx, 100).unwrap();
    assert_eq!(evaluate_license_gate_with_presentation_token(&req, Some(&t3), &ctx, 60, &mut nonces, &mut count, None, None, None, &[], None).outcome, LicenseGateOutcome::DeniedUntrustedOrInvalidCredential as u8);
    let wrong_cls = LicenseGateRequest { caller_class: LicenseCallerClass::HumanitarianCommons, ..req };
    assert_eq!(evaluate_license_gate_with_presentation_token(&wrong_cls, Some(&t2), &ctx, 60, &mut nonces, &mut count, None, None, None, &[], None).outcome, LicenseGateOutcome::DeniedUntrustedOrInvalidCredential as u8);
}
