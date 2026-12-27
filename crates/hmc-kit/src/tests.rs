// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;
use qualia_vault::{VaultBranch, VaultMasterSeed};

fn test_keys() -> (ExpandedSigningKey<MlDsa65>, MlDsaVerifyingKey<MlDsa65>) {
    VaultMasterSeed::from_bytes([0x42u8; 32]).derive_mldsa65_keypair(
        VaultBranch::EsgsAndCommons,
        1,
        b"hmc-kit-test",
    )
}

fn other_keys() -> (ExpandedSigningKey<MlDsa65>, MlDsaVerifyingKey<MlDsa65>) {
    VaultMasterSeed::from_bytes([0x99u8; 32]).derive_mldsa65_keypair(
        VaultBranch::EsgsAndCommons,
        2,
        b"hmc-kit-other",
    )
}

#[test]
fn tier_a_10d_roundtrip_and_wgsl_bounds_rejection() {
    let mut buf = [0u8; TIER_A_10D_MAX_BYTES + 64];
    let hdr = TenDV2Header {
        magic: MAGIC_10D_V2, version: 2, flags: TEN_D_FLAG_CALM_REDUCED_MOTION, section_tag: SEC_HOLO,
        max_wgsl_steps: 64, lipschitz_q8_8: 256, attractor_count: 4, branch_count: 3,
        payload_len: 0, reserved_pad: 0, ontology_qhash: 0xDEAD_BEEF, payload_blake3: [0u8; 32],
    };
    let written = write_tier_a_10d(hdr, &[0xAB; 128], &mut buf).unwrap();
    assert_eq!(written, 192);
    assert_eq!(verify_tier_a_10d(&buf[..written]).unwrap().ontology_qhash, 0xDEAD_BEEF);
    assert_eq!(
        write_tier_a_10d(hdr, &[0u8; TIER_A_10D_MAX_BYTES], &mut buf),
        Err(HmcError::SizeLimitExceeded)
    );

    let mut bad_steps = buf;
    bad_steps[10..12].copy_from_slice(&129u16.to_le_bytes());
    assert_eq!(verify_tier_a_10d(&bad_steps[..written]), Err(HmcError::WgslBoundsExceeded));

    let mut bad_lip = buf;
    bad_lip[12..14].copy_from_slice(&257u16.to_le_bytes());
    assert_eq!(verify_tier_a_10d(&bad_lip[..written]), Err(HmcError::WgslBoundsExceeded));
}

#[test]
fn tier_b_hmc_crest_and_0x26_bio_brick_roundtrip_and_key_binding() {
    let (sk, vk) = test_keys();
    let (_, wrong_vk) = other_keys();
    let mut out = [0u8; 32_768];
    let streams = [
        HmcStreamInput { stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42, codec: 0, flags: 0, stride_bytes: 48, payload: &[0x11; 96] },
        HmcStreamInput { stream_id: STREAM_ID_CREST_MANIFOLD_10D, codec: 0, flags: 0, stride_bytes: 0, payload: &[0x22; 128] },
        HmcStreamInput { stream_id: STREAM_ID_BIO_POCKET_OR_QUBO_M64, codec: 0, flags: 0, stride_bytes: 2, payload: &[0x33; 4_096] },
    ];
    assert_eq!(
        write_tier_b_hmc(&streams, 77, 0, &sk, &wrong_vk, &mut out),
        Err(HmcError::IssuerKeyMismatch)
    );
    let len = write_tier_b_hmc(&streams, 77, 0, &sk, &vk, &mut out).unwrap();
    let verified = verify_tier_b_hmc(&out[..len], &vk).unwrap();
    assert!(verified.has_bio_brick);
    assert_eq!(verified.chunk_payload(&out[..len], STREAM_ID_BIO_POCKET_OR_QUBO_M64).unwrap().len(), 4_096);
}

#[test]
fn tier_b_rejects_malformed_headers_flags_gaps_duplicates_and_footer() {
    let (sk, vk) = test_keys();
    let mut out = [0u8; 24_576];
    let streams = [
        HmcStreamInput { stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42, codec: 0, flags: 0, stride_bytes: 48, payload: &[0x55; 96] },
        HmcStreamInput { stream_id: STREAM_ID_CREST_MANIFOLD_10D, codec: 0, flags: 0, stride_bytes: 0, payload: &[0x66; 64] },
    ];
    let len = write_tier_b_hmc(&streams, 9, 0, &sk, &vk, &mut out).unwrap();
    assert!(verify_tier_b_hmc(&out[..len], &vk).is_ok());

    let mut dup_footer = out;
    dup_footer[128 + 4] = STREAM_ID_MERKLE_FOOTER;
    assert_eq!(verify_tier_b_hmc(&dup_footer[..len], &vk), Err(HmcError::DuplicateFooter));

    let mut dup_stream = out;
    dup_stream[128 + 64 + 4] = STREAM_ID_TOKEN_SEMANTICS_Q42;
    assert_eq!(
        verify_tier_b_hmc(&dup_stream[..len], &vk),
        Err(HmcError::DuplicateStreamId(STREAM_ID_TOKEN_SEMANTICS_Q42))
    );

    let mut ovf = out;
    ovf[128 + 16..128 + 24].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(verify_tier_b_hmc(&ovf[..len], &vk), Err(HmcError::IntegerOverflow));

    let mut big_bio = out;
    big_bio[128 + 4] = STREAM_ID_BIO_POCKET_OR_QUBO_M64;
    big_bio[128 + 16..128 + 24].copy_from_slice(&((BIO_BRICK_M64_MAX_BYTES as u64) + 1).to_le_bytes());
    assert_eq!(verify_tier_b_hmc(&big_bio[..len], &vk), Err(HmcError::BioBrickSizeInvalid));

    let mut bad_major = out;
    bad_major[4..6].copy_from_slice(&2u16.to_le_bytes());
    assert_eq!(verify_tier_b_hmc(&bad_major[..len], &vk), Err(HmcError::UnsupportedVersion));

    let mut bad_minor = out;
    bad_minor[6..8].copy_from_slice(&0u16.to_le_bytes());
    assert_eq!(verify_tier_b_hmc(&bad_minor[..len], &vk), Err(HmcError::UnsupportedVersion));

    let mut bad_hdr_flag = out;
    bad_hdr_flag[8..10].copy_from_slice(&(HMC_FLAG_PAGE_ALIGN_4096 | 0x0080).to_le_bytes());
    assert_eq!(verify_tier_b_hmc(&bad_hdr_flag[..len], &vk), Err(HmcError::UnsupportedFlags));

    let mut bad_ch_flag = out;
    bad_ch_flag[128 + 6..128 + 8].copy_from_slice(&(HMC_FLAG_PAGE_ALIGN_4096 | 0x0004).to_le_bytes());
    assert_eq!(verify_tier_b_hmc(&bad_ch_flag[..len], &vk), Err(HmcError::UnsupportedFlags));

    let mut nz_gap = out;
    nz_gap[128 + 3 * 64 + 1] = 0xEE;
    assert_eq!(verify_tier_b_hmc(&nz_gap[..len], &vk), Err(HmcError::NonZeroPadding));

    let mut footer_first = out;
    let mut c0 = [0u8; 64];
    let mut c1 = [0u8; 64];
    let mut c2 = [0u8; 64];
    c0.copy_from_slice(&footer_first[128..192]);
    c1.copy_from_slice(&footer_first[192..256]);
    c2.copy_from_slice(&footer_first[256..320]);
    footer_first[128..192].copy_from_slice(&c2);
    footer_first[192..256].copy_from_slice(&c0);
    footer_first[256..320].copy_from_slice(&c1);
    assert_eq!(verify_tier_b_hmc(&footer_first[..len], &vk), Err(HmcError::UnhashedGap));

    let mut footer_not_last = out;
    footer_not_last[128 + 4] = STREAM_ID_MERKLE_FOOTER;
    footer_not_last[256 + 4] = STREAM_ID_TOKEN_SEMANTICS_Q42;
    assert_eq!(verify_tier_b_hmc(&footer_not_last[..len], &vk), Err(HmcError::FooterNotLast));

    let mut fpad = out;
    let foff = u64::from_le_bytes(fpad[256 + 8..256 + 16].try_into().unwrap()) as usize;
    fpad[foff + 6] = 1;
    assert_eq!(verify_tier_b_hmc(&fpad[..len], &vk), Err(HmcError::DigestMismatch));

    let mut extra_gap = [0u8; 32_768];
    extra_gap[..128].copy_from_slice(&out[..128]);
    extra_gap[128..320].copy_from_slice(&out[128..320]);
    let old_off0 = u64::from_le_bytes(out[128 + 8..128 + 16].try_into().unwrap()) as usize;
    extra_gap[128 + 8..128 + 16].copy_from_slice(&((old_off0 + HMC_PAGE_ALIGN) as u64).to_le_bytes());
    let new_len = len + HMC_PAGE_ALIGN;
    extra_gap[24..32].copy_from_slice(&(new_len as u64).to_le_bytes());
    assert_eq!(verify_tier_b_hmc(&extra_gap[..new_len], &vk), Err(HmcError::UnhashedGap));

    let dup_inputs = [
        HmcStreamInput { stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42, codec: 0, flags: 0, stride_bytes: 0, payload: &[1; 16] },
        HmcStreamInput { stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42, codec: 0, flags: 0, stride_bytes: 0, payload: &[2; 16] },
    ];
    assert_eq!(
        write_tier_b_hmc(&dup_inputs, 1, 0, &sk, &vk, &mut out),
        Err(HmcError::DuplicateStreamId(STREAM_ID_TOKEN_SEMANTICS_Q42))
    );
}

#[test]
fn binary_merkle_tree_inclusion_proofs_all_odd_and_even_sizes() {
    for count in [1usize, 2, 3, 4, 5, 7, 15] {
        let mut hdrs = [HmccChunkHeader {
            magic: MAGIC_HMCC, stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42, codec: 0,
            flags: HMC_FLAG_PAGE_ALIGN_4096, payload_offset: 4096, payload_len: 16,
            stride_bytes: 0, reserved_pad: 0, blake3_hash: [0u8; 32],
        }; MAX_MERKLE_LEAVES];
        let mut payloads = [[0u8; 16]; MAX_MERKLE_LEAVES];
        for i in 0..count {
            payloads[i].fill((i as u8).wrapping_mul(17).wrapping_add(3));
            hdrs[i].payload_offset = ((i + 1) * HMC_PAGE_ALIGN) as u64;
            hdrs[i].blake3_hash = *blake3::hash(&payloads[i]).as_bytes();
        }
        let root = compute_merkle_root(&hdrs[..count]);
        for idx in 0..count {
            let proof = compute_chunk_inclusion_proof(&hdrs[..count], idx).unwrap();
            assert_eq!(
                verify_chunk_inclusion_proof(&root, &hdrs[idx], &payloads[idx], &proof),
                Ok(())
            );
            let mut bad_payload = payloads[idx];
            bad_payload[0] ^= 0x01;
            assert_eq!(
                verify_chunk_inclusion_proof(&root, &hdrs[idx], &bad_payload, &proof),
                Err(HmcError::DigestMismatch)
            );
            if proof.depth > 0 {
                let mut bad_proof = proof;
                bad_proof.steps[0].sibling_side ^= 1;
                assert_eq!(
                    verify_chunk_inclusion_proof(&root, &hdrs[idx], &payloads[idx], &bad_proof),
                    Err(HmcError::InvalidProof)
                );
                let mut bad_sib = proof;
                bad_sib.steps[0].sibling[0] ^= 0xFF;
                assert_eq!(
                    verify_chunk_inclusion_proof(&root, &hdrs[idx], &payloads[idx], &bad_sib),
                    Err(HmcError::DigestMismatch)
                );
            }
        }
    }
}
