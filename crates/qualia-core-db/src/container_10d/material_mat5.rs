//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! MAT5 extended optical BSDF and world-scale micro-detail extension codec for `.10d` materials.
//!
//! Appends a deterministic 112-byte (7 x 16-byte) optical block onto each 464-byte MAT4 record
//! (`MATERIAL_V5_RECORD_SIZE = 576`), preserving 100% lossless backward compatibility with legacy
//! MAT1-MAT4 containers while admitting Clearcoat, Dual-Lobe Subsurface Scattering (BSSRDF),
//! Sheen, Anisotropy, Transmission/Volume Attenuation, Thin-Film Iridescence, Height/POM, and
//! World-Scale Micro-Detail parameters.

use super::material_section::{
    read_u32, MaterialRecord, MaterialSectionError, SubmeshRange, MATERIAL_RECORD_SIZE,
    MATERIAL_SECTION_HEADER_SIZE, MAX_MATERIALS, MAX_SUBMESH_RANGES, SUBMESH_RANGE_SIZE,
};

pub const MAGIC_MAT5: [u8; 4] = *b"MAT5";
pub const MATERIAL_V5_SECTION_VERSION: u16 = 5;
pub const MATERIAL_V5_EXTENSION_SIZE: usize = 112;
pub const MATERIAL_V5_RECORD_SIZE: usize = MATERIAL_RECORD_SIZE + MATERIAL_V5_EXTENSION_SIZE;

pub const MAT5_FLAG_THIN_WALLED: u32 = 1 << 0;
pub const MAT5_FLAG_NORMAL_ALPHA_HEIGHT: u32 = 1 << 1;
pub const MAT5_FLAG_OCCLUSION_RED_HEIGHT: u32 = 1 << 2;
pub const MAT5_KNOWN_FLAGS: u32 =
    MAT5_FLAG_THIN_WALLED | MAT5_FLAG_NORMAL_ALPHA_HEIGHT | MAT5_FLAG_OCCLUSION_RED_HEIGHT;

pub const MAX_MAT5_IOR: f32 = 3.0;
pub const MAX_MAT5_SUBSURFACE_RADIUS: f32 = 10.0;
pub const MAX_MAT5_ATTENUATION_DISTANCE: f32 = 1_000_000.0;
pub const MAX_MAT5_HEIGHT_SCALE: f32 = 0.15;
pub const MAX_MAT5_DETAIL_SCALE_M: f32 = 1_000.0;
pub const MAX_MAT5_DETAIL_NORMAL_STRENGTH: f32 = 4.0;
pub const MAX_MAT5_THIN_FILM_NM: f32 = 3_000.0;

const _: () = assert!(MATERIAL_V5_RECORD_SIZE == 576);
const _: () = assert!(MATERIAL_V5_RECORD_SIZE % 64 == 0);

/// Exact encoded size for a `MAT5` material section.
pub fn encoded_len_mat5(material_count: usize, range_count: usize) -> Option<usize> {
    if material_count == 0
        || range_count == 0
        || material_count > MAX_MATERIALS
        || range_count > MAX_SUBMESH_RANGES
    {
        return None;
    }
    MATERIAL_SECTION_HEADER_SIZE
        .checked_add(material_count.checked_mul(MATERIAL_V5_RECORD_SIZE)?)?
        .checked_add(range_count.checked_mul(SUBMESH_RANGE_SIZE)?)
}

/// Exact encoded size chosen by `encode_material_section` (`MAT5` if any material uses extended
/// optical parameters, otherwise compact `MAT4`).
pub fn encoded_len_for_materials(
    materials: &[MaterialRecord],
    range_count: usize,
) -> Option<usize> {
    if materials.iter().any(MaterialRecord::uses_mat5_extensions) {
        encoded_len_mat5(materials.len(), range_count)
    } else {
        super::material_section::encoded_len(materials.len(), range_count)
    }
}

/// Explicitly encode a `MAT5` section into `out` even when all optical fields hold default values.
pub fn encode_mat5_section(
    materials: &[MaterialRecord],
    ranges: &[SubmeshRange],
    mesh_index_count: u32,
    out: &mut [u8],
) -> Result<usize, MaterialSectionError> {
    super::material_section_codec::encode_with_format(
        materials,
        ranges,
        mesh_index_count,
        out,
        true,
    )
}

/// Validate all `MAT5` optical fields fail-closed before serialization or after deserialization.
pub(super) fn validate_mat5_fields(
    m: &MaterialRecord,
    index: usize,
) -> Result<(), MaterialSectionError> {
    let scalars = [
        m.clearcoat_weight,
        m.clearcoat_roughness,
        m.clearcoat_ior,
        m.subsurface_weight,
        m.subsurface_radius_rgb[0],
        m.subsurface_radius_rgb[1],
        m.subsurface_radius_rgb[2],
        m.subsurface_anisotropy,
        m.sheen_color[0],
        m.sheen_color[1],
        m.sheen_color[2],
        m.sheen_roughness,
        m.anisotropy_strength,
        m.anisotropy_rotation,
        m.transmission_weight,
        m.ior,
        m.attenuation_color[0],
        m.attenuation_color[1],
        m.attenuation_color[2],
        m.attenuation_distance,
        m.thin_film_nm,
        m.height_scale,
        m.detail_scale_m,
        m.detail_normal_strength,
        m.detail_roughness_strength,
    ];
    let invalid = scalars.iter().any(|v| !v.is_finite())
        || (m.normal_alpha_height && m.occlusion_red_height)
        || !(0.0..=1.0).contains(&m.clearcoat_weight)
        || !(0.0..=1.0).contains(&m.clearcoat_roughness)
        || !(1.0..=MAX_MAT5_IOR).contains(&m.clearcoat_ior)
        || !(0.0..=1.0).contains(&m.subsurface_weight)
        || m.subsurface_radius_rgb
            .iter()
            .any(|v| !(0.0..=MAX_MAT5_SUBSURFACE_RADIUS).contains(v))
        || !(-0.9..=0.9).contains(&m.subsurface_anisotropy)
        || m.sheen_color.iter().any(|v| !(0.0..=1.0).contains(v))
        || !(0.0..=1.0).contains(&m.sheen_roughness)
        || !(-1.0..=1.0).contains(&m.anisotropy_strength)
        || m.anisotropy_rotation.abs() > 1_000.0
        || !(0.0..=1.0).contains(&m.transmission_weight)
        || !(1.0..=MAX_MAT5_IOR).contains(&m.ior)
        || m.attenuation_color.iter().any(|v| !(0.0..=1.0).contains(v))
        || !(0.0..=MAX_MAT5_ATTENUATION_DISTANCE).contains(&m.attenuation_distance)
        || !(0.0..=MAX_MAT5_THIN_FILM_NM).contains(&m.thin_film_nm)
        || !(0.0..=MAX_MAT5_HEIGHT_SCALE).contains(&m.height_scale)
        || !(0.0..=MAX_MAT5_DETAIL_SCALE_M).contains(&m.detail_scale_m)
        || !(0.0..=MAX_MAT5_DETAIL_NORMAL_STRENGTH).contains(&m.detail_normal_strength)
        || !(0.0..=1.0).contains(&m.detail_roughness_strength);
    if invalid {
        return Err(MaterialSectionError::InvalidMaterial { index });
    }
    Ok(())
}

/// Write the 112-byte MAT5 extension tail into `ext` (`ext.len() == MATERIAL_V5_EXTENSION_SIZE`).
/// Normalizes `-0.0` to canonical `+0.0` so logically identical records hash identically.
pub(super) fn encode_mat5_extension(m: &MaterialRecord, ext: &mut [u8]) {
    debug_assert_eq!(ext.len(), MATERIAL_V5_EXTENSION_SIZE);
    let mut off = 0usize;
    let write_f32 = |buf: &mut [u8], pos: &mut usize, val: f32| {
        let canonical = if val == 0.0 { 0.0f32 } else { val };
        buf[*pos..*pos + 4].copy_from_slice(&canonical.to_le_bytes());
        *pos += 4;
    };
    let write_u32 = |buf: &mut [u8], pos: &mut usize, val: u32| {
        buf[*pos..*pos + 4].copy_from_slice(&val.to_le_bytes());
        *pos += 4;
    };

    // Block 0 (bytes 0..16): clearcoat + flags
    write_f32(ext, &mut off, m.clearcoat_weight);
    write_f32(ext, &mut off, m.clearcoat_roughness);
    write_f32(ext, &mut off, m.clearcoat_ior);
    let flags = u32::from(m.thin_walled) * MAT5_FLAG_THIN_WALLED
        | u32::from(m.normal_alpha_height) * MAT5_FLAG_NORMAL_ALPHA_HEIGHT
        | u32::from(m.occlusion_red_height) * MAT5_FLAG_OCCLUSION_RED_HEIGHT;
    write_u32(ext, &mut off, flags);

    // Block 1 (bytes 16..32): subsurface scattering
    write_f32(ext, &mut off, m.subsurface_radius_rgb[0]);
    write_f32(ext, &mut off, m.subsurface_radius_rgb[1]);
    write_f32(ext, &mut off, m.subsurface_radius_rgb[2]);
    write_f32(ext, &mut off, m.subsurface_weight);

    // Block 2 (bytes 32..48): sheen
    write_f32(ext, &mut off, m.sheen_color[0]);
    write_f32(ext, &mut off, m.sheen_color[1]);
    write_f32(ext, &mut off, m.sheen_color[2]);
    write_f32(ext, &mut off, m.sheen_roughness);

    // Block 3 (bytes 48..64): anisotropy + subsurface anisotropy + thin_film_nm
    write_f32(ext, &mut off, m.anisotropy_strength);
    write_f32(ext, &mut off, m.anisotropy_rotation);
    write_f32(ext, &mut off, m.subsurface_anisotropy);
    write_f32(ext, &mut off, m.thin_film_nm);

    // Block 4 (bytes 64..80): transmission + IOR + attenuation distance + POM height scale
    write_f32(ext, &mut off, m.transmission_weight);
    write_f32(ext, &mut off, m.ior);
    write_f32(ext, &mut off, m.attenuation_distance);
    write_f32(ext, &mut off, m.height_scale);

    // Block 5 (bytes 80..96): volume attenuation color + reserved0 (0)
    write_f32(ext, &mut off, m.attenuation_color[0]);
    write_f32(ext, &mut off, m.attenuation_color[1]);
    write_f32(ext, &mut off, m.attenuation_color[2]);
    write_u32(ext, &mut off, 0);

    // Block 6 (bytes 96..112): world-scale micro-detail + reserved1 (0)
    write_f32(ext, &mut off, m.detail_scale_m);
    write_f32(ext, &mut off, m.detail_normal_strength);
    write_f32(ext, &mut off, m.detail_roughness_strength);
    write_u32(ext, &mut off, 0);
    debug_assert_eq!(off, MATERIAL_V5_EXTENSION_SIZE);
}

/// Read the 112-byte MAT5 extension tail into `out`, failing closed on unknown flag or reserved bits.
pub(super) fn decode_mat5_extension(
    ext: &[u8],
    out: &mut MaterialRecord,
) -> Result<(), MaterialSectionError> {
    if ext.len() != MATERIAL_V5_EXTENSION_SIZE {
        return Err(MaterialSectionError::Layout);
    }
    let rf = |offset: usize| -> f32 {
        f32::from_le_bytes(ext[offset..offset + 4].try_into().expect("checked bounds"))
    };
    let flags = read_u32(ext, 12);
    if flags & !MAT5_KNOWN_FLAGS != 0 || read_u32(ext, 92) != 0 || read_u32(ext, 108) != 0 {
        return Err(MaterialSectionError::Layout);
    }
    out.clearcoat_weight = rf(0);
    out.clearcoat_roughness = rf(4);
    out.clearcoat_ior = rf(8);
    out.thin_walled = flags & MAT5_FLAG_THIN_WALLED != 0;
    out.normal_alpha_height = flags & MAT5_FLAG_NORMAL_ALPHA_HEIGHT != 0;
    out.occlusion_red_height = flags & MAT5_FLAG_OCCLUSION_RED_HEIGHT != 0;
    out.subsurface_radius_rgb = [rf(16), rf(20), rf(24)];
    out.subsurface_weight = rf(28);
    out.sheen_color = [rf(32), rf(36), rf(40)];
    out.sheen_roughness = rf(44);
    out.anisotropy_strength = rf(48);
    out.anisotropy_rotation = rf(52);
    out.subsurface_anisotropy = rf(56);
    out.thin_film_nm = rf(60);
    out.transmission_weight = rf(64);
    out.ior = rf(68);
    out.attenuation_distance = rf(72);
    out.height_scale = rf(76);
    out.attenuation_color = [rf(80), rf(84), rf(88)];
    out.detail_scale_m = rf(96);
    out.detail_normal_strength = rf(100);
    out.detail_roughness_strength = rf(104);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container_10d::{
        attach_material_section, decode_material_section_into, encode_material_section,
        material_section_counts, read_material_section_into,
    };

    #[test]
    fn mat5_roundtrip_bit_exact_and_legacy_mat4_auto_selection() {
        let legacy = MaterialRecord {
            id: 10,
            roughness: 0.4,
            ..MaterialRecord::legacy_default()
        };
        assert!(!legacy.uses_mat5_extensions());
        let ranges = [SubmeshRange {
            first_index: 0,
            index_count: 3,
            material_id: 10,
            semantic_id: 1,
        }];
        let legacy_len = encoded_len_for_materials(&[legacy], 1).unwrap();
        let mut legacy_buf = vec![0u8; legacy_len];
        let written = encode_material_section(&[legacy], &ranges, 3, &mut legacy_buf).unwrap();
        assert_eq!(written, legacy_len);
        assert_eq!(&legacy_buf[..4], b"MAT4");

        // Non-default subsurface_anisotropy, subsurface_radius_rgb, sheen_roughness, and height flags
        // must all trigger MAT5 selection so authored fields are never dropped.
        for mut probe in [
            MaterialRecord {
                subsurface_anisotropy: 0.25,
                ..MaterialRecord::legacy_default()
            },
            MaterialRecord {
                subsurface_radius_rgb: [0.8, 0.2, 0.1],
                ..MaterialRecord::legacy_default()
            },
            MaterialRecord {
                sheen_roughness: 0.3,
                ..MaterialRecord::legacy_default()
            },
            MaterialRecord {
                normal_alpha_height: true,
                ..MaterialRecord::legacy_default()
            },
        ] {
            probe.id = 10;
            assert!(probe.uses_mat5_extensions());
        }

        let mat5 = MaterialRecord {
            id: 20,
            base_color: [0.65, 0.12, 0.14, 1.0],
            metallic: 0.25,
            roughness: 0.35,
            clearcoat_weight: 0.9,
            clearcoat_roughness: 0.08,
            clearcoat_ior: 1.6,
            subsurface_weight: 0.65,
            subsurface_radius_rgb: [1.2, 0.35, 0.15],
            subsurface_anisotropy: 0.45,
            sheen_color: [0.4, 0.5, 0.95],
            sheen_roughness: 0.32,
            anisotropy_strength: 0.85,
            anisotropy_rotation: 0.7853982,
            transmission_weight: 0.8,
            ior: 1.52,
            attenuation_color: [0.18, 0.82, 0.44],
            attenuation_distance: 1.25,
            thin_walled: true,
            thin_film_nm: 420.0,
            height_scale: 0.06,
            detail_scale_m: 0.25,
            detail_normal_strength: 0.65,
            detail_roughness_strength: 0.22,
            normal_alpha_height: true,
            ..MaterialRecord::legacy_default()
        };
        assert!(mat5.uses_mat5_extensions());
        let ranges5 = [SubmeshRange {
            first_index: 0,
            index_count: 3,
            material_id: 20,
            semantic_id: 2,
        }];
        let needed5 = encoded_len_for_materials(&[mat5], 1).unwrap();
        assert_eq!(needed5, encoded_len_mat5(1, 1).unwrap());
        let mut buf5 = vec![0u8; needed5];
        let w5 = encode_material_section(&[mat5], &ranges5, 3, &mut buf5).unwrap();
        assert_eq!(w5, needed5);
        assert_eq!(&buf5[..4], b"MAT5");
        assert_eq!(material_section_counts(&buf5).unwrap(), (1, 1));

        let mut out_mats = [MaterialRecord::legacy_default()];
        let mut out_ranges = [SubmeshRange {
            first_index: 0,
            index_count: 0,
            material_id: 0,
            semantic_id: 0,
        }];
        let (mc, rc) =
            decode_material_section_into(&buf5, 3, &mut out_mats, &mut out_ranges).unwrap();
        assert_eq!((mc, rc), (1, 1));
        assert_eq!(out_mats[0], mat5);
        assert_eq!(out_ranges[0], ranges5[0]);

        // Canonicalization: -0.0 must encode byte-for-byte identically to +0.0.
        let mut neg_zero = MaterialRecord {
            id: 20,
            clearcoat_weight: -0.0,
            anisotropy_rotation: -0.0,
            subsurface_anisotropy: -0.0,
            ..MaterialRecord::legacy_default()
        };
        let mut pos_zero = MaterialRecord {
            id: 20,
            clearcoat_weight: 0.0,
            anisotropy_rotation: 0.0,
            subsurface_anisotropy: 0.0,
            ..MaterialRecord::legacy_default()
        };
        neg_zero.ior = 1.6;
        pos_zero.ior = 1.6;
        let mut buf_neg = vec![0u8; needed5];
        let mut buf_pos = vec![0u8; needed5];
        encode_mat5_section(&[neg_zero], &ranges5, 3, &mut buf_neg).unwrap();
        encode_mat5_section(&[pos_zero], &ranges5, 3, &mut buf_pos).unwrap();
        assert_eq!(buf_neg, buf_pos);

        // Full .10d container attach + read round-trip with MAT5
        let test_mesh = crate::render::assets::Mesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            triangles: vec![[0, 1, 2]],
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 0.0],
        };
        let container = crate::render::compile_10d::compile_mesh_to_10d(&test_mesh).unwrap();
        let with_mat5 = attach_material_section(&container, &[mat5], &ranges5, 3).unwrap();
        let mut read_mats = [MaterialRecord::legacy_default()];
        let mut read_ranges = out_ranges;
        read_material_section_into(&with_mat5, 3, &mut read_mats, &mut read_ranges).unwrap();
        assert_eq!(read_mats[0], mat5);
    }

    #[test]
    fn mat5_rejects_invalid_optical_bounds_and_reserved_bits() {
        let mut bad_ior = MaterialRecord::legacy_default();
        bad_ior.id = 1;
        bad_ior.ior = 0.5;
        let ranges = [SubmeshRange {
            first_index: 0,
            index_count: 3,
            material_id: 1,
            semantic_id: 0,
        }];
        let mut buf = vec![0u8; encoded_len_mat5(1, 1).unwrap()];
        assert_eq!(
            encode_mat5_section(&[bad_ior], &ranges, 3, &mut buf),
            Err(MaterialSectionError::InvalidMaterial { index: 0 })
        );

        let mut bad_pom = MaterialRecord::legacy_default();
        bad_pom.id = 1;
        bad_pom.height_scale = 0.5;
        assert_eq!(
            encode_mat5_section(&[bad_pom], &ranges, 3, &mut buf),
            Err(MaterialSectionError::InvalidMaterial { index: 0 })
        );

        let mut bad_flags = MaterialRecord::legacy_default();
        bad_flags.id = 1;
        bad_flags.normal_alpha_height = true;
        bad_flags.occlusion_red_height = true;
        assert_eq!(
            encode_mat5_section(&[bad_flags], &ranges, 3, &mut buf),
            Err(MaterialSectionError::InvalidMaterial { index: 0 })
        );

        let mut good = MaterialRecord::legacy_default();
        good.id = 1;
        good.clearcoat_weight = 0.7;
        encode_mat5_section(&[good], &ranges, 3, &mut buf).unwrap();
        // Flip an unknown MAT5 flag bit (bit 3 at record offset 464 + 12)
        let flag_off = MATERIAL_SECTION_HEADER_SIZE + MATERIAL_RECORD_SIZE + 12;
        buf[flag_off] = 0b1000;
        let mut out_m = [MaterialRecord::legacy_default()];
        let mut out_r = ranges;
        assert_eq!(
            decode_material_section_into(&buf, 3, &mut out_m, &mut out_r),
            Err(MaterialSectionError::Layout)
        );
    }
}
