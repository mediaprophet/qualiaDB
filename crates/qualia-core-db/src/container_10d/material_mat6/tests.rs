// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use super::*;
use crate::container_10d::material_mat5::MATERIAL_V5_RECORD_SIZE;

fn make_emissive_slab(matter_id: u32, role: Mat6EmissiveRole, unit: Mat6EmissiveUnit, val: f32) -> Mat6SlabRecord {
    Mat6SlabRecord {
        matter_id,
        slab_kind: Mat6SlabKind::Emissive as u16,
        slab_flags: (role as u16) << MAT6_SLAB_FLAG_EMISSIVE_ROLE_SHIFT,
        thickness_um: 50.0,
        ior: 1.5,
        roughness: 0.25,
        coverage: 1.0,
        base_tint_rgb: [1.0, 0.72, 0.35],
        emissive_role_and_unit: pack_emissive_role_and_unit(role, unit),
        emission_value: val,
        anisotropy: 0.0,
        scattering_albedo: 0.1,
        detail_scale_m: 0.05,
        reserved: [0, 0],
    }
}

#[test]
fn mat6_coexists_with_untouched_mat5_576b() {
    assert_eq!(MATERIAL_V5_RECORD_SIZE, 576);
    assert_eq!(size_of::<Mat6SlabRecord>(), 64);
    assert_eq!(align_of::<Mat6SlabRecord>(), 64);
    assert_eq!(size_of::<Mat6MaterialHeader>(), 16);
    assert_eq!(size_of::<Mat6SectionHeader>(), 32);
}

#[test]
fn mat6_roundtrip_multi_material_with_cold_cbld() {
    let base = Mat6SlabRecord::default_base_substrate(7);
    let coat = Mat6SlabRecord {
        matter_id: 12,
        slab_kind: Mat6SlabKind::Coating as u16,
        slab_flags: MAT6_SLAB_FLAG_THIN_WALLED | MAT6_SLAB_FLAG_DOUBLE_SIDED,
        thickness_um: 18.5,
        ior: 1.62,
        roughness: 0.06,
        coverage: 0.92,
        base_tint_rgb: [0.95, 0.97, 1.0],
        emissive_role_and_unit: pack_emissive_role_and_unit(
            Mat6EmissiveRole::AppearanceOnly,
            Mat6EmissiveUnit::Nits,
        ),
        emission_value: 0.0,
        anisotropy: 0.35,
        scattering_albedo: 0.2,
        detail_scale_m: 0.02,
        reserved: [0, 0],
    };
    let emissive = make_emissive_slab(19, Mat6EmissiveRole::DirectLtc, Mat6EmissiveUnit::Kelvin, 4200.0);
    let canopy = Mat6SlabRecord {
        matter_id: 33,
        slab_kind: Mat6SlabKind::OrganicCanopy as u16,
        slab_flags: MAT6_SLAB_FLAG_DOUBLE_SIDED,
        thickness_um: 240.0,
        ior: 1.44,
        roughness: 0.58,
        coverage: 0.78,
        base_tint_rgb: [0.18, 0.42, 0.14],
        emissive_role_and_unit: pack_emissive_role_and_unit(
            Mat6EmissiveRole::AppearanceOnly,
            Mat6EmissiveUnit::Spectral,
        ),
        emission_value: 0.0,
        anisotropy: -0.2,
        scattering_albedo: 0.65,
        detail_scale_m: 0.15,
        reserved: [0, 0],
    };

    let cbld0 = b"\xd9\x05\x01\xa1\x01\x64bark";
    let mats = [
        Mat6MaterialInput {
            material_index: 100,
            slabs: &[base, coat, emissive],
            cold_cbld: Some(cbld0),
        },
        Mat6MaterialInput {
            material_index: 205,
            slabs: &[canopy],
            cold_cbld: None,
        },
    ];

    let needed = mat6_encoded_len(2, 4, cbld0.len()).unwrap();
    assert_eq!(needed, 32 + 2 * 16 + 4 * 64 + cbld0.len());
    let mut buf = vec![0u8; needed];
    let written = encode_mat6_section(&mats, &mut buf).unwrap();
    assert_eq!(written, needed);
    assert_eq!(&buf[0..4], b"MAT6");

    let mut out_mats = [Mat6MaterialHeader::zeroed(); 2];
    let mut out_slabs = [Mat6SlabRecord::zeroed(); 4];
    let decoded = decode_mat6_section_into(&buf, &mut out_mats, &mut out_slabs).unwrap();
    assert_eq!(decoded.material_count, 2);
    assert_eq!(decoded.total_slab_count, 4);
    assert_eq!(decoded.header.version, 6);
    assert_eq!(decoded.cold_cbld_slice(&out_mats[0]), Some(cbld0.as_slice()));
    assert_eq!(decoded.cold_cbld_slice(&out_mats[1]), None);
    assert_eq!(out_mats[0].material_index, 100);
    assert_eq!(out_mats[0].slab_count, 3);
    assert_eq!(out_mats[1].material_index, 205);
    assert_eq!(out_mats[1].slab_count, 1);
    assert_eq!(out_slabs[0], base);
    assert_eq!(out_slabs[1], coat);
    assert_eq!(out_slabs[2], emissive);
    assert_eq!(out_slabs[2].emissive_role(), Some(Mat6EmissiveRole::DirectLtc));
    assert_eq!(out_slabs[2].emissive_unit(), Some(Mat6EmissiveUnit::Kelvin));
    assert_eq!(out_slabs[3], canopy);
    assert_eq!(out_slabs[0].emissive_role(), Some(Mat6EmissiveRole::AppearanceOnly));
}

#[test]
fn mat6_negative_zero_canonicalizes_identically() {
    let mut a = Mat6SlabRecord::default_base_substrate(1);
    let mut b = a;
    a.thickness_um = -0.0;
    a.anisotropy = -0.0;
    a.emission_value = -0.0;
    b.thickness_um = 0.0;
    b.anisotropy = 0.0;
    b.emission_value = 0.0;

    let mut buf_a = [0u8; 32 + 16 + 64];
    let mut buf_b = [0u8; 32 + 16 + 64];
    encode_mat6_section(
        &[Mat6MaterialInput {
            material_index: 0,
            slabs: &[a],
            cold_cbld: None,
        }],
        &mut buf_a,
    )
    .unwrap();
    encode_mat6_section(
        &[Mat6MaterialInput {
            material_index: 0,
            slabs: &[b],
            cold_cbld: None,
        }],
        &mut buf_b,
    )
    .unwrap();
    assert_eq!(buf_a, buf_b);
}

#[test]
fn mat6_rejects_slab_count_five_nan_corrupt_crc_and_truncated_cbld() {
    let s = Mat6SlabRecord::default_base_substrate(1);
    let five_slabs = [s, s, s, s, s];
    let mut scratch = [0u8; 512];
    assert_eq!(
        encode_mat6_section(
            &[Mat6MaterialInput {
                material_index: 0,
                slabs: &five_slabs,
                cold_cbld: None,
            }],
            &mut scratch,
        ),
        Err(Mat6SectionError::InvalidSlabCount {
            material_index: 0,
            count: 5,
        })
    );

    let mut nan_slab = s;
    nan_slab.ior = f32::NAN;
    assert_eq!(
        encode_mat6_section(
            &[Mat6MaterialInput {
                material_index: 0,
                slabs: &[nan_slab],
                cold_cbld: None,
            }],
            &mut scratch,
        ),
        Err(Mat6SectionError::InvalidSlabBounds {
            material_index: 0,
            slab_index: 0,
            field: "ior",
        })
    );

    let mut mismatch = s;
    mismatch.emissive_role_and_unit = pack_emissive_role_and_unit(
        Mat6EmissiveRole::GiOnly,
        Mat6EmissiveUnit::Nits,
    );
    mismatch.slab_flags = 0;
    assert_eq!(
        encode_mat6_section(
            &[Mat6MaterialInput {
                material_index: 0,
                slabs: &[mismatch],
                cold_cbld: None,
            }],
            &mut scratch,
        ),
        Err(Mat6SectionError::EmissiveRoleFlagMismatch {
            material_index: 0,
            slab_index: 0,
        })
    );

    let cbld = b"\x01\x02\x03\x04\x05\x06";
    let written = encode_mat6_section(
        &[Mat6MaterialInput {
            material_index: 0,
            slabs: &[s],
            cold_cbld: Some(cbld),
        }],
        &mut scratch,
    )
    .unwrap();
    let mut out_m = [Mat6MaterialHeader::zeroed(); 1];
    let mut out_s = [Mat6SlabRecord::zeroed(); 1];

    // Corrupt CRC by flipping a payload byte.
    let mut corrupt = scratch[..written].to_vec();
    corrupt[32 + 16 + 12] ^= 0x01;
    assert!(matches!(
        decode_mat6_section_into(&corrupt, &mut out_m, &mut out_s),
        Err(Mat6SectionError::CrcMismatch { .. })
    ));

    // Truncate cold CBLD tail.
    let truncated = &scratch[..written - 2];
    assert!(matches!(
        decode_mat6_section_into(truncated, &mut out_m, &mut out_s),
        Err(Mat6SectionError::TruncatedInput { .. })
    ));
}

#[test]
fn mat6_rejects_trailing_bytes_and_duplicate_material_index_and_canonicalizes_on_decode() {
    let s = Mat6SlabRecord::default_base_substrate(1);
    let mut buf = [0u8; 256];
    let written = encode_mat6_section(
        &[Mat6MaterialInput {
            material_index: 7,
            slabs: &[s],
            cold_cbld: None,
        }],
        &mut buf,
    )
    .unwrap();

    // Trailing unauthenticated byte must fail closed.
    let mut out_m = [Mat6MaterialHeader::zeroed(); 2];
    let mut out_s = [Mat6SlabRecord::zeroed(); 2];
    assert_eq!(
        decode_mat6_section_into(&buf[..written + 1], &mut out_m, &mut out_s),
        Err(Mat6SectionError::TrailingBytes {
            expected: written,
            actual: written + 1,
        })
    );

    let one_mat = buf[..written].to_vec();

    // Duplicate material_index must fail closed on encode.
    assert_eq!(
        encode_mat6_section(
            &[
                Mat6MaterialInput {
                    material_index: 42,
                    slabs: &[s],
                    cold_cbld: None,
                },
                Mat6MaterialInput {
                    material_index: 42,
                    slabs: &[s],
                    cold_cbld: None,
                },
            ],
            &mut buf,
        ),
        Err(Mat6SectionError::DuplicateMaterialIndex {
            material_index: 42,
            first_entry: 0,
            second_entry: 1,
        })
    );

    // Duplicate material_index must fail closed on decode and leave no partial outputs.
    let written2 = encode_mat6_section(
        &[
            Mat6MaterialInput {
                material_index: 10,
                slabs: &[s],
                cold_cbld: None,
            },
            Mat6MaterialInput {
                material_index: 11,
                slabs: &[s],
                cold_cbld: None,
            },
        ],
        &mut buf,
    )
    .unwrap();
    let mut dup = buf[..written2].to_vec();
    dup[32 + 16..32 + 20].copy_from_slice(&10u32.to_le_bytes());
    // Recompute CRC so the duplicate-index check (not CRC) rejects the input.
    let mut crc = crate::container_10d::crc32c_update(0xFFFF_FFFF, &dup[..20]);
    crc = crate::container_10d::crc32c_update(crc, &[0u8; 4]);
    crc = crate::container_10d::crc32c_update(crc, &dup[24..]);
    dup[20..24].copy_from_slice(&(!crc).to_le_bytes());
    assert_eq!(
        decode_mat6_section_into(&dup, &mut out_m, &mut out_s),
        Err(Mat6SectionError::DuplicateMaterialIndex {
            material_index: 10,
            first_entry: 0,
            second_entry: 1,
        })
    );
    assert_eq!(out_m[0], Mat6MaterialHeader::zeroed());
    assert_eq!(out_s[0], Mat6SlabRecord::zeroed());

    // Raw -0.0 in an encoded slab must canonicalize to +0.0 on decode.
    let mut neg_zero = one_mat;
    neg_zero[32 + 16 + 8..32 + 16 + 12].copy_from_slice(&(-0.0f32).to_le_bytes());
    let mut crc2 = crate::container_10d::crc32c_update(0xFFFF_FFFF, &neg_zero[..20]);
    crc2 = crate::container_10d::crc32c_update(crc2, &[0u8; 4]);
    crc2 = crate::container_10d::crc32c_update(crc2, &neg_zero[24..]);
    neg_zero[20..24].copy_from_slice(&(!crc2).to_le_bytes());
    let mut out_m1 = [Mat6MaterialHeader::zeroed(); 1];
    let mut out_s1 = [Mat6SlabRecord::zeroed(); 1];
    decode_mat6_section_into(&neg_zero, &mut out_m1, &mut out_s1).unwrap();
    assert_eq!(out_s1[0].thickness_um.to_bits(), 0.0f32.to_bits());
}
