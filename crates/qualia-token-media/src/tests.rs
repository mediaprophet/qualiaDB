// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;
use hmc_kit::{
    write_tier_a_10d, write_tier_b_hmc, HmcStreamInput, TenDV2Header, MAGIC_10D_V2, SEC_HOLO,
    TEN_D_FLAG_CALM_REDUCED_MOTION,
};
use ml_dsa::ExpandedSigningKey;
use qualia_vault::{LeU128, NQuin, VaultBranch, VaultMasterSeed, ML_DSA_65_SIG_LEN};

fn make_mirror_att(seed_byte: u8, sub_idx: u64, shard_index: u8, digest: &[u8; 32], k: u8, m: u8) -> DaMirrorAttestation {
    let (sk, vk) = VaultMasterSeed::from_bytes([seed_byte; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, sub_idx, b"da-mirror");
    let mirror_pk = encode_mldsa65_vk(&vk);
    let mirror_id = *blake3::hash(&mirror_pk).as_bytes();
    let msg = da_custody_signing_message(digest, k, m, 42, &mirror_id, shard_index);
    let sig = sk.sign_deterministic(&msg, DA_CUSTODY_MLDSA_CTX).unwrap();
    let mut signature = [0u8; ML_DSA_65_SIG_LEN];
    signature.copy_from_slice(sig.encode().as_slice());
    DaMirrorAttestation { mirror_id, shard_index, mirror_pk, signature }
}

fn sign_3_of_5(digest: &[u8; 32]) -> ([DaMirrorAttestation; 3], [[u8; 32]; 3]) {
    let a0 = make_mirror_att(0x21, 1, 0, digest, 3, 5);
    let a1 = make_mirror_att(0x22, 2, 1, digest, 3, 5);
    let a2 = make_mirror_att(0x23, 3, 2, digest, 3, 5);
    let pins = [a0.mirror_id, a1.mirror_id, a2.mirror_id];
    ([a0, a1, a2], pins)
}

fn sign_transition(
    sk: &ExpandedSigningKey<MlDsa65>,
    qhash: u64,
    prev_b3: &[u8; 32],
    next_b3: &[u8; 32],
    from_q: u8,
    to_q: u8,
    epoch: u64,
) -> [u8; ML_DSA_65_SIG_LEN] {
    let msg = branch_transition_signing_message(qhash, prev_b3, next_b3, from_q, to_q, epoch);
    let sig = sk.sign_deterministic(&msg, BRANCH_TRANSITION_MLDSA_CTX).unwrap();
    let mut sig_bytes = [0u8; ML_DSA_65_SIG_LEN];
    sig_bytes.copy_from_slice(sig.encode().as_slice());
    sig_bytes
}

fn sample_spec(preset: CrestPreset, domain: AnchorDomain, steps: u16) -> VibeCrestSpec {
    VibeCrestSpec {
        preset, anchor_domain: domain, subject_digest: [0x5Au8; 32], branch_q: 0,
        section_tag: SEC_HOLO, max_wgsl_steps: steps, lipschitz_q8_8: 256,
        attractor_count: 4, branch_count: 4,
        accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION | ACCESS_FLAG_ANCHOR128_OPTICAL,
        spectral_band_q16: [4850, 5200, 5900, 6500], qdnf_locator_hint: 0x0100,
        vibe_source_digest: [0x33u8; 32],
    }
}

#[test]
fn anchor128_rs_single_error_recovery_and_multi_error_rejection() {
    let subj = [0x9Au8; 32];
    let qhash = CrestPreset::OpenMedicineHelix.ontology_qhash();
    let a1 = derive_anchor128(AnchorDomain::DidQ42, &subj, qhash, 0);
    assert!(verify_anchor128(&a1, AnchorDomain::DidQ42).is_ok());
    assert_eq!(verify_anchor128(&a1, AnchorDomain::DidQi), Err(AnchorError::DomainMismatch));
    let mut strict_bad = a1;
    strict_bad.payload[5] ^= 0x01;
    assert_eq!(verify_anchor128(&strict_bad, AnchorDomain::DidQ42), Err(AnchorError::ParityCheckFailed));

    // Recover exact codeword for single-symbol corruption across all 16 byte positions (including domain byte 0).
    let orig = a1.to_bytes();
    for pos in 0..16 {
        let mut damaged = orig;
        damaged[pos] ^= 0xA5;
        let (repaired, idx) = rs_correct_single_error(&damaged).unwrap();
        assert_eq!(repaired, orig);
        assert_eq!(idx, Some(pos));
        let (anchor_ok, r_idx) = verify_and_repair_anchor128(&Anchor128::from_bytes(&damaged), AnchorDomain::DidQ42).unwrap();
        assert_eq!(anchor_ok, a1);
        assert_eq!(r_idx, Some(pos));
    }

    // Reject 2-byte and 3-byte corruptions without miscorrection.
    let mut two_err = orig;
    two_err[2] ^= 0x11;
    two_err[9] ^= 0x22;
    assert_eq!(rs_correct_single_error(&two_err), Err(AnchorError::UncorrectableError));

    let mut three_err = orig;
    three_err[0] ^= 0x03;
    three_err[7] ^= 0x55;
    three_err[14] ^= 0xCC;
    assert_eq!(rs_correct_single_error(&three_err), Err(AnchorError::UncorrectableError));
}

#[test]
fn inline_sdf_thumb_encodes_real_fourier_harmonics_and_crc() {
    let qhash = CrestPreset::GuildPatronageEmblem.ontology_qhash();
    let t_q0 = derive_inline_sdf_thumb(CrestPreset::GuildPatronageEmblem, qhash, 0);
    let t_q2 = derive_inline_sdf_thumb(CrestPreset::GuildPatronageEmblem, qhash, 2);
    let d0 = decode_inline_sdf_thumb(&t_q0).unwrap();
    let d2 = decode_inline_sdf_thumb(&t_q2).unwrap();
    assert_eq!(d0.symmetry_fold, 6);
    assert_eq!(d0.relief_flag, RELIEF_FLAG_CALM_BIT | RELIEF_MODE_ACTIVE_SHEEN);
    assert_eq!(d2.relief_flag, RELIEF_FLAG_CALM_BIT | RELIEF_MODE_MATTED_RELIEF);
    assert!(d0.iridescence_q8 > d2.iridescence_q8);
    assert!(d0.harmonics_q7[5].0 >= 24); // k=6 hexagon dominant cosine

    let h_crystal = decode_inline_sdf_thumb(&derive_inline_sdf_thumb(
        CrestPreset::EsgContributionCrystal,
        CrestPreset::EsgContributionCrystal.ontology_qhash(),
        0,
    )).unwrap();
    assert_eq!(h_crystal.symmetry_fold, 4);
    assert!(h_crystal.harmonics_q7[3].0 >= 34); // k=4 diamond cosine

    let mut bad_crc = t_q0;
    bad_crc[10] ^= 0x01;
    assert!(decode_inline_sdf_thumb(&bad_crc).is_none());
}

#[test]
fn crest_blocks_0x26_bio_brick_and_enforces_pins_streams_and_hw_steps() {
    let qhash = CrestPreset::OpenMedicineHelix.ontology_qhash();
    let mut ten_d_buf = [0u8; 512];
    let ten_d_hdr = TenDV2Header {
        magic: MAGIC_10D_V2, version: 2, flags: TEN_D_FLAG_CALM_REDUCED_MOTION,
        section_tag: SEC_HOLO, max_wgsl_steps: 64, lipschitz_q8_8: 256,
        attractor_count: 6, branch_count: 3, payload_len: 0, reserved_pad: 0,
        ontology_qhash: qhash, payload_blake3: [0u8; 32],
    };
    let ten_d_len = write_tier_a_10d(ten_d_hdr, &[0x7E; 64], &mut ten_d_buf).unwrap();
    let ten_d_slice = &ten_d_buf[..ten_d_len];
    let ten_d_b3 = *blake3::hash(ten_d_slice).as_bytes();
    let (atts_a, pins_a) = sign_3_of_5(&ten_d_b3);
    let rcpt_a = DaCustodyReceipt { container_blake3: ten_d_b3, threshold_k: 3, total_shards_m: 5, issued_epoch: 42, attestations: &atts_a };
    let crest_a = SemanticTokenCrestRef {
        token_ontology_qhash: qhash, crest_container_blake3: ten_d_b3,
        inline_sdf_thumb_64: derive_inline_sdf_thumb(CrestPreset::OpenMedicineHelix, qhash, 0),
        container_byte_len: ten_d_len as u32, container_format: CONTAINER_FORMAT_10D_V2,
        active_branch_q: 0, hardware_min_profile: 2,
        accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION | ACCESS_FLAG_ANCHOR128_OPTICAL,
        qdnf_locator_hint: 0x05, reserved_pad: 0,
    };
    assert!(validate_semantic_token_crest(&crest_a, ten_d_slice, None, &[], &rcpt_a, &pins_a, 42, 60).is_ok());
    // Empty mirror pins fail closed.
    assert_eq!(validate_semantic_token_crest(&crest_a, ten_d_slice, None, &[], &rcpt_a, &[], 42, 60), Err(TokenMediaError::UntrustedMirrorPublicKey));
    // H1 step cap (24) rejects 64-step crest.
    let h1_bad = SemanticTokenCrestRef { hardware_min_profile: 1, ..crest_a };
    assert_eq!(validate_semantic_token_crest(&h1_bad, ten_d_slice, None, &[], &rcpt_a, &pins_a, 42, 60), Err(TokenMediaError::WgslBoundsExceeded));
    assert_eq!(validate_semantic_token_crest(&SemanticTokenCrestRef { hardware_min_profile: 6, ..crest_a }, ten_d_slice, None, &[], &rcpt_a, &pins_a, 42, 60), Err(TokenMediaError::InvalidHardwareProfile));
    assert_eq!(validate_semantic_token_crest(&SemanticTokenCrestRef { active_branch_q: 4, ..crest_a }, ten_d_slice, None, &[], &rcpt_a, &pins_a, 42, 60), Err(TokenMediaError::InvalidBranchState));

    // Tier-B visual crest (0x20 + 0x21, no 0x26) succeeds with pinned issuer + pinned DA receipt.
    let (sk, vk) = VaultMasterSeed::from_bytes([0x11; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 2, b"issuer");
    let issuer_pin = *blake3::hash(&encode_mldsa65_vk(&vk)).as_bytes();
    let mut hmc_buf = [0u8; 24_576];
    let crest_streams = [
        HmcStreamInput { stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42, codec: 0, flags: 0, stride_bytes: 48, payload: &[0x42; 96] },
        HmcStreamInput { stream_id: STREAM_ID_CREST_MANIFOLD_10D, codec: 0, flags: 0, stride_bytes: 0, payload: ten_d_slice },
    ];
    let hmc_len = write_tier_b_hmc(&crest_streams, qhash, 0, &sk, &vk, &mut hmc_buf).unwrap();
    let hmc_slice = &hmc_buf[..hmc_len];
    let hmc_b3 = *blake3::hash(hmc_slice).as_bytes();
    let (atts_b, pins_b) = sign_3_of_5(&hmc_b3);
    let rcpt_b = DaCustodyReceipt { container_blake3: hmc_b3, threshold_k: 3, total_shards_m: 5, issued_epoch: 42, attestations: &atts_b };
    let crest_b = SemanticTokenCrestRef { crest_container_blake3: hmc_b3, container_byte_len: hmc_len as u32, container_format: CONTAINER_FORMAT_HMC_V1_1, active_branch_q: 1, ..crest_a };
    assert!(validate_semantic_token_crest(&crest_b, hmc_slice, Some(&vk), &[issuer_pin], &rcpt_b, &pins_b, 42, 60).is_ok());
    assert_eq!(validate_semantic_token_crest(&crest_b, hmc_slice, Some(&vk), &[], &rcpt_b, &pins_b, 42, 60), Err(TokenMediaError::UntrustedIssuerPublicKey));

    // Missing 0x20 stream rejected in Tier-B crest.
    let mut no20_buf = [0u8; 24_576];
    let no20_len = write_tier_b_hmc(&crest_streams[1..], qhash, 0, &sk, &vk, &mut no20_buf).unwrap();
    let no20_b3 = *blake3::hash(&no20_buf[..no20_len]).as_bytes();
    let (atts_n20, pins_n20) = sign_3_of_5(&no20_b3);
    let rcpt_n20 = DaCustodyReceipt { container_blake3: no20_b3, threshold_k: 3, total_shards_m: 5, issued_epoch: 42, attestations: &atts_n20 };
    let ref_n20 = SemanticTokenCrestRef { crest_container_blake3: no20_b3, container_byte_len: no20_len as u32, ..crest_b };
    assert_eq!(validate_semantic_token_crest(&ref_n20, &no20_buf[..no20_len], Some(&vk), &[issuer_pin], &rcpt_n20, &pins_n20, 42, 60), Err(TokenMediaError::MissingRequiredStream(STREAM_ID_TOKEN_SEMANTICS_Q42)));

    // Bio-brick 0x26 is REJECTED by validate_semantic_token_crest and ACCEPTED only by validate_bio_brick_hmc.
    let mut bio_buf = [0u8; 32_768];
    let bio_streams = [
        crest_streams[0], crest_streams[1],
        HmcStreamInput { stream_id: STREAM_ID_BIO_POCKET_OR_QUBO_M64, codec: 0, flags: 0, stride_bytes: 2, payload: &[0x1B; 4096] },
    ];
    let bio_len = write_tier_b_hmc(&bio_streams, qhash, 0, &sk, &vk, &mut bio_buf).unwrap();
    let bio_slice = &bio_buf[..bio_len];
    let bio_b3 = *blake3::hash(bio_slice).as_bytes();
    let (atts_bio, pins_bio) = sign_3_of_5(&bio_b3);
    let rcpt_bio = DaCustodyReceipt { container_blake3: bio_b3, threshold_k: 3, total_shards_m: 5, issued_epoch: 42, attestations: &atts_bio };
    let bio_ref = SemanticTokenCrestRef { crest_container_blake3: bio_b3, container_byte_len: bio_len as u32, ..crest_b };
    assert_eq!(validate_semantic_token_crest(&bio_ref, bio_slice, Some(&vk), &[issuer_pin], &rcpt_bio, &pins_bio, 42, 60), Err(TokenMediaError::UnexpectedBioBrick));
    assert!(validate_bio_brick_hmc(&bio_ref, bio_slice, &vk, &[issuer_pin], &rcpt_bio, &pins_bio, 42, 60).is_ok());
}

#[test]
fn studio_preserves_meta_derives_hw_min_and_authenticates_transitions() {
    let mut spec = sample_spec(CrestPreset::SoftwareRecoupmentMedallion, AnchorDomain::DidQ42, 64);
    let extra = [0x7Eu8; 128];
    let mut buf0 = [0u8; 1024];
    let c0 = compile_vibe_crest_to_tier_a(&spec, &extra, &mut buf0).unwrap();
    assert_eq!(c0.crest_ref.hardware_min_profile, 2);
    let meta0 = VibeCrestMetaBlock::try_from_slice(&buf0[64..c0.container_len]).unwrap();
    assert_eq!(meta0.spectral_band_q16, spec.spectral_band_q16);
    assert_eq!(meta0.anchor_codeword, c0.anchor.to_bytes());
    assert_eq!(&buf0[128..256], &extra);
    assert_eq!(derive_hardware_min_profile(24), Ok(1));
    assert_eq!(derive_hardware_min_profile(128), Ok(3));

    let (auth_sk, auth_vk) = VaultMasterSeed::from_bytes([0x61; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 7, b"trans-auth");
    let auth_pk = encode_mldsa65_vk(&auth_vk);
    let auth_pin = *blake3::hash(&auth_pk).as_bytes();
    let mut next_spec = spec;
    next_spec.branch_q = 2;
    let mut buf2 = [0u8; 1024];
    let c2_preview = compile_vibe_crest_to_tier_a(&next_spec, &extra, &mut buf2).unwrap();
    let sig_ok = sign_transition(&auth_sk, c0.crest_ref.token_ontology_qhash, &c0.crest_ref.crest_container_blake3, &c2_preview.crest_ref.crest_container_blake3, 0, 2, 100);
    let bad_auth = BranchTransitionAuth { authority_pk: &auth_pk, signature: &sig_ok, trusted_authority_pk_digests: &[], epoch: 100 };
    assert_eq!(transition_vibe_crest_state(&mut spec, 2, &c0.crest_ref.crest_container_blake3, &extra, &bad_auth, &mut buf2), Err(StudioError::UnauthorizedTransition));
    assert_eq!(spec.branch_q, 0);

    let ok_auth = BranchTransitionAuth { authority_pk: &auth_pk, signature: &sig_ok, trusted_authority_pk_digests: &[auth_pin], epoch: 100 };
    let c2 = transition_vibe_crest_state(&mut spec, 2, &c0.crest_ref.crest_container_blake3, &extra, &ok_auth, &mut buf2).unwrap();
    assert_eq!(c2.crest_ref.active_branch_q, 2);
    assert!(verify_vibe_crest_anchor(&c2.anchor, &spec).is_ok());

    let mut mut_ref = c0.crest_ref;
    transition_crest_ref_branch_q(&mut mut_ref, CrestPreset::SoftwareRecoupmentMedallion, 2, &buf2[..c2.container_len], &ok_auth).unwrap();
    assert_eq!(mut_ref.crest_container_blake3, c2.crest_ref.crest_container_blake3);
    assert_eq!(mut_ref.inline_sdf_thumb_64, c2.crest_ref.inline_sdf_thumb_64);
}

#[test]
fn registry_unconditional_k25_invariants_and_nquin_evaluator() {
    let qhash = CrestPreset::BioregionalStewardshipRipple.ontology_qhash();
    let anchor = derive_anchor128(AnchorDomain::DidQ42, &[0x7Cu8; 32], qhash, 2);
    let base = CommonsTokenRegistryEntry {
        token_id: [0x11u8; 32], crest_ref_digest: [0xAA; 32], ontology_qhash: qhash,
        recouped_units: LeU128::from_u64(1000), recoupment_cap_units: LeU128::from_u64(1000),
        energy_class: 1, active_branch_q: 2, tranche: 2, flags: 0,
        contributor_cohort_size: 24, cb_usri_cell: [0x2Au8; 16], anchor_codeword: anchor.to_bytes(),
        updated_epoch: 1_760_000_000, reserved_pad: [0u8; 56],
    };
    let mut qbuf = StackQueryBuffer::<2048>::new();
    assert_eq!(format_sparql12_registry_query(&mut qbuf, &base), Err(RegistryError::CohortBelowK25));
    assert_eq!(validate_registry_entry(&CommonsTokenRegistryEntry { recouped_units: LeU128::from_u64(1001), ..base }), Err(RegistryError::RecoupmentExceedsCap));
    assert_eq!(validate_registry_entry(&CommonsTokenRegistryEntry { energy_class: 0, ..base }), Err(RegistryError::InvalidEnergyClass));
    assert_eq!(validate_registry_entry(&CommonsTokenRegistryEntry { tranche: 4, ..base }), Err(RegistryError::InvalidTranche));

    let pub_entry = CommonsTokenRegistryEntry { token_id: [0x22u8; 32], contributor_cohort_size: 30, flags: REGISTRY_FLAG_PUBLIC_ESG_COHORT | REGISTRY_FLAG_RECOUPED_COMMONS, ..base };
    let mut nquins = [NQuin::default(); ENTRY_NQUIN_COUNT * 2];
    let n0 = encode_registry_entry_nquins(&base, &mut nquins[..ENTRY_NQUIN_COUNT]).unwrap();
    let n1 = encode_registry_entry_nquins(&pub_entry, &mut nquins[n0..]).unwrap();
    let mut out = [ObservatoryMatch {
        subject_id: 0, ontology_qhash: 0, active_branch_q: 0, contributor_cohort_size: 0,
        cb_usri_cell_qhash: 0, recouped_units: LeU128::ZERO, recoupment_cap_units: LeU128::ZERO,
        energy_class: 0, tranche: 0, flags: 0, temporal_epoch: 0,
    }; 4];
    let bad_q = ObservatoryQuery { cb_usri_cell_filter: None, branch_q_filter: None, ontology_qhash_filter: None, min_cohort_size: 24, required_flags: 0, graph_filter: None };
    assert_eq!(execute_observatory_nquin_query(&nquins[..n0 + n1], &bad_q, &mut out), Err(RegistryError::CohortBelowK25));
    let ok_q = ObservatoryQuery { cb_usri_cell_filter: Some([0x2Au8; 16]), branch_q_filter: Some(2), ontology_qhash_filter: Some(qhash), min_cohort_size: 25, required_flags: REGISTRY_FLAG_RECOUPED_COMMONS, graph_filter: None };
    assert_eq!(execute_observatory_nquin_query(&nquins[..n0 + n1], &ok_q, &mut out).unwrap(), 1);
    assert_eq!(out[0].contributor_cohort_size, 30);
    assert_eq!(out[0].recouped_units, LeU128::from_u64(1000));
}

#[test]
fn da_custody_rejects_duplicate_mirror_pk_and_mirror_id_mismatch() {
    let root = [0xABu8; 32];
    let ([a0, a1, a2], pins) = sign_3_of_5(&root);
    let ok_atts = [a0.clone(), a1.clone(), a2.clone()];
    let ok_rcpt = DaCustodyReceipt { container_blake3: root, threshold_k: 3, total_shards_m: 5, issued_epoch: 42, attestations: &ok_atts };
    assert!(verify_da_custody_receipt_pinned(&ok_rcpt, &root, &pins, 42, 60).is_ok());
    assert_eq!(verify_da_custody_receipt_pinned(&ok_rcpt, &root, &pins[..2], 42, 60), Err(TokenMediaError::UntrustedMirrorPublicKey));
    assert_eq!(verify_da_custody_receipt_pinned(&ok_rcpt, &root, &[], 42, 60), Err(TokenMediaError::UntrustedMirrorPublicKey));

    let mut bad_id = a2;
    bad_id.mirror_id[0] ^= 0x01;
    let bad_id_atts = [a0.clone(), a1.clone(), bad_id];
    let bad_id_rcpt = DaCustodyReceipt { container_blake3: root, threshold_k: 3, total_shards_m: 5, issued_epoch: 42, attestations: &bad_id_atts };
    assert_eq!(verify_da_custody_receipt_pinned(&bad_id_rcpt, &root, &pins, 42, 60), Err(TokenMediaError::MirrorIdKeyMismatch));

    let mut dup_pk = a0.clone();
    dup_pk.mirror_id = [0xFE; 32];
    dup_pk.shard_index = 4;
    let dup_atts = [a0, a1, dup_pk];
    let bad_rcpt = DaCustodyReceipt { container_blake3: root, threshold_k: 3, total_shards_m: 5, issued_epoch: 42, attestations: &dup_atts };
    assert_eq!(verify_da_custody_receipt_pinned(&bad_rcpt, &root, &pins, 42, 60), Err(TokenMediaError::DuplicateMirrorPublicKey));
}
