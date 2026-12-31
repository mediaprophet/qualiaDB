// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for `portal::texture_upload` (extracted to keep modules `< 500` LOC).

use super::*;

fn minimal_2x2_png() -> Vec<u8> {
    let rgba: [u8; 16] = [
        128, 128, 255, 255, 132, 124, 255, 255, 124, 132, 255, 255, 128, 128, 255, 255,
    ];
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("png header");
        writer.write_image_data(&rgba).expect("png data");
    }
    out
}

fn minimal_uastc_4x4_ktx2(rgba: [u8; 4], transfer: u32, zstd_compress: bool) -> Vec<u8> {
    let block_bits: u128 = 0x17u128
        | (u128::from(rgba[0]) << 5)
        | (u128::from(rgba[1]) << 13)
        | (u128::from(rgba[2]) << 21)
        | (u128::from(rgba[3]) << 29);
    let raw_block = block_bits.to_le_bytes();
    let payload = if zstd_compress {
        ruzstd::encoding::compress_to_vec(
            &raw_block[..],
            ruzstd::encoding::CompressionLevel::Fastest,
        )
    } else {
        raw_block.to_vec()
    };
    let dfd_ofs = 104usize;
    let dfd_len = 44usize;
    let level_ofs = dfd_ofs + dfd_len;
    let mut bytes = vec![0u8; level_ofs + payload.len()];
    bytes[0..12].copy_from_slice(&crate::render::texture_ktx2::KTX2_IDENTIFIER);
    bytes[12..16].copy_from_slice(&0u32.to_le_bytes());
    bytes[16..20].copy_from_slice(&1u32.to_le_bytes());
    bytes[20..24].copy_from_slice(&4u32.to_le_bytes());
    bytes[24..28].copy_from_slice(&4u32.to_le_bytes());
    bytes[36..40].copy_from_slice(&1u32.to_le_bytes());
    bytes[40..44].copy_from_slice(&1u32.to_le_bytes());
    bytes[44..48].copy_from_slice(&(if zstd_compress { 2u32 } else { 0u32 }).to_le_bytes());
    bytes[48..52].copy_from_slice(&(dfd_ofs as u32).to_le_bytes());
    bytes[52..56].copy_from_slice(&(dfd_len as u32).to_le_bytes());
    bytes[80..88].copy_from_slice(&(level_ofs as u64).to_le_bytes());
    bytes[88..96].copy_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes[96..104].copy_from_slice(&16u64.to_le_bytes());
    bytes[dfd_ofs..dfd_ofs + 4].copy_from_slice(&44u32.to_le_bytes());
    bytes[dfd_ofs + 8..dfd_ofs + 12].copy_from_slice(&((40u32 << 16) | 2).to_le_bytes());
    let dfd_bits = 166u32 | (1u32 << 8) | (transfer << 16);
    bytes[dfd_ofs + 12..dfd_ofs + 16].copy_from_slice(&dfd_bits.to_le_bytes());
    bytes[dfd_ofs + 16..dfd_ofs + 20].copy_from_slice(&0x0000_0303u32.to_le_bytes());
    bytes[dfd_ofs + 20..dfd_ofs + 24].copy_from_slice(&16u32.to_le_bytes());
    bytes[dfd_ofs + 28..dfd_ofs + 32].copy_from_slice(&((127u32 << 16) | (3u32 << 24)).to_le_bytes());
    bytes[dfd_ofs + 40..dfd_ofs + 44].copy_from_slice(&u32::MAX.to_le_bytes());
    bytes[level_ofs..].copy_from_slice(&payload);
    bytes
}

#[test]
fn anvil_tier_caps_match_sota_spec() {
    assert_eq!(anvil_tier_max_texture_dimension(0), 512);
    assert_eq!(anvil_tier_max_texture_dimension(1), 1024);
    assert_eq!(anvil_tier_max_texture_dimension(2), 1024);
    assert_eq!(anvil_tier_max_texture_dimension(3), 1024);
    assert_eq!(anvil_tier_max_texture_dimension(4), 2048);
    assert_eq!(anvil_tier_max_texture_dimension(5), 2048);
    assert_eq!(anvil_tier_max_texture_dimension(6), 4096);
    assert_eq!(effective_portal_texture_cap(Some(3), 4096), 1024);
    assert_eq!(effective_portal_texture_cap(Some(4), 4096), 2048);
    assert_eq!(effective_portal_texture_cap(Some(6), 4096), 4096);
}

#[test]
fn role1_normal_and_role2_orm_error_on_invalid_bytes_never_dropped() {
    let corrupt_png = b"\x89PNG\r\n\x1a\nCORRUPT_NOT_A_VALID_IHDR_STREAM";
    let digest: [u8; 32] = Sha256::digest(corrupt_png).into();
    for role in [1u8, 2u8] {
        let err =
            decode_portal_texture_fail_closed(&digest, "image/png", role, 0.5, corrupt_png, 1024);
        assert!(
            err.is_err(),
            "role={role} must fail closed on corrupt PNG payload instead of silently dropping"
        );
    }
}

#[test]
fn role1_normal_and_role2_orm_decode_to_linear_rgba8_unorm() {
    let png = minimal_2x2_png();
    let digest: [u8; 32] = Sha256::digest(&png).into();
    for role in [1u8, 2u8] {
        let prepared =
            decode_portal_texture_fail_closed(&digest, "image/png", role, 0.5, &png, 1024)
                .expect("valid PNG must decode for normal/ORM roles");
        assert!(prepared.role.is_linear_unorm());
        assert_eq!(prepared.decoded.width, 2);
        assert_eq!(prepared.decoded.height, 2);
        assert_eq!(prepared.decoded.rgba8.len(), 16);
    }
}

#[test]
fn digest_mismatch_and_zero_digest_fail_closed() {
    let png = minimal_2x2_png();
    let zero = [0u8; 32];
    assert!(decode_portal_texture_fail_closed(&zero, "image/png", 0, 0.5, &png, 1024).is_err());
    let wrong = [0xABu8; 32];
    assert!(decode_portal_texture_fail_closed(&wrong, "image/png", 0, 0.5, &png, 1024).is_err());
}

#[test]
fn uastc_and_zstd_uastc_ktx2_decode_exact_texels_for_srgb_and_linear_roles() {
    let normal_px = [128u8, 128, 255, 255];
    for zstd_compress in [false, true] {
        let ktx2 = minimal_uastc_4x4_ktx2(normal_px, 1, zstd_compress);
        let digest: [u8; 32] = Sha256::digest(&ktx2).into();
        for role in [0u8, 1, 2, 3] {
            let prepared = decode_portal_texture_fail_closed(
                &digest,
                "image/ktx2",
                role,
                0.5,
                &ktx2,
                1024,
            )
            .expect("valid UASTC KTX2 must decode to exact RGBA8");
            assert_eq!((prepared.decoded.width, prepared.decoded.height), (4, 4));
            assert_eq!(prepared.role.is_linear_unorm(), matches!(role, 1 | 2));
            assert_eq!(&prepared.decoded.rgba8[..4], &normal_px);
        }
    }
}

#[test]
fn unsupported_ktx2_supercompression_returns_err_never_ok_false() {
    let mut ktx2 = vec![0u8; 80 + 24 + 4];
    ktx2[0..12].copy_from_slice(&crate::render::texture_ktx2::KTX2_IDENTIFIER);
    ktx2[12..16].copy_from_slice(&0u32.to_le_bytes());
    ktx2[16..20].copy_from_slice(&1u32.to_le_bytes());
    ktx2[20..24].copy_from_slice(&4u32.to_le_bytes());
    ktx2[24..28].copy_from_slice(&4u32.to_le_bytes());
    ktx2[36..40].copy_from_slice(&1u32.to_le_bytes());
    ktx2[40..44].copy_from_slice(&1u32.to_le_bytes());
    ktx2[44..48].copy_from_slice(&1u32.to_le_bytes());
    ktx2[80..88].copy_from_slice(&104u64.to_le_bytes());
    ktx2[88..96].copy_from_slice(&4u64.to_le_bytes());
    ktx2[96..104].copy_from_slice(&0u64.to_le_bytes());
    let digest: [u8; 32] = Sha256::digest(&ktx2).into();
    let res = decode_portal_texture_fail_closed(&digest, "image/ktx2", 0, 0.5, &ktx2, 1024);
    assert!(
        res.is_err(),
        "corrupt KTX2 payload must fail closed with Err rather than Ok(false)"
    );

    let mut bad_scheme = minimal_uastc_4x4_ktx2([20, 40, 60, 255], 2, false);
    bad_scheme[44..48].copy_from_slice(&99u32.to_le_bytes());
    let bad_digest: [u8; 32] = Sha256::digest(&bad_scheme).into();
    assert!(
        decode_portal_texture_fail_closed(&bad_digest, "image/ktx2", 0, 0.5, &bad_scheme, 1024)
            .is_err(),
        "unknown supercompression ID 99 must fail closed with Err"
    );
}
