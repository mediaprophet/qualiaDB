// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Deterministic 32-byte quantized 2D polar Fourier SDF thumbnail codec decodable by `H0` shaders.

use crate::CrestPreset;

pub const INLINE_SDF_HARMONIC_COUNT: usize = 6;
pub const RELIEF_FLAG_CALM_BIT: u8 = 0x80;
pub const RELIEF_MODE_ACTIVE_SHEEN: u8 = 0x01;
pub const RELIEF_MODE_MATTED_RELIEF: u8 = 0x02;
pub const RELIEF_MODE_ARCHIVED_MATTE: u8 = 0x03;

pub const THUMB_SHAPE_INNER_RING: u8 = 1 << 0;
pub const THUMB_SHAPE_HELIX_CROSS: u8 = 1 << 1;
pub const THUMB_SHAPE_DOUBLE_RIPPLE: u8 = 1 << 2;

/// Decoded H0-renderable 2D polar Fourier harmonic contour descriptor.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DecodedInlineSdfThumb {
    pub preset: CrestPreset,
    pub branch_q: u8,
    pub relief_flag: u8,
    pub palette_index: u8,
    pub stroke_width_q8: u8,
    pub base_radius_q8: u8,
    pub symmetry_fold: u8,
    /// Quantized `(a_k, b_k)` Fourier radial coefficients for `k = 1..=6`.
    pub harmonics_q7: [(i8, i8); INLINE_SDF_HARMONIC_COUNT],
    pub secondary_radius_q8: u8,
    pub secondary_stroke_q8: u8,
    pub iridescence_q8: u8,
    pub shape_flags: u8,
    pub ontology_tag_u32: u32,
    pub phase_cos_q7: i8,
    pub phase_sin_q7: i8,
}

#[inline]
const fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    let mut i = 0usize;
    while i < data.len() {
        crc ^= (data[i] as u16) << 8;
        let mut bit = 0;
        while bit < 8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
            bit += 1;
        }
        i += 1;
    }
    crc
}

#[inline]
const fn base_harmonics_for_preset(preset: CrestPreset) -> ([(i8, i8); 6], u8, u8, u8, u8, u8, u8) {
    // (harmonics k=1..=6, stroke_q8, base_r_q8, sym_fold, sec_r_q8, sec_stroke_q8, shape_flags)
    match preset {
        CrestPreset::SoftwareRecoupmentMedallion => (
            [(0, 0), (10, 0), (0, 0), (-4, 0), (0, 0), (2, 0)],
            23, 154, 2, 108, 12, THUMB_SHAPE_INNER_RING,
        ),
        CrestPreset::EsgContributionCrystal => (
            [(0, 0), (0, 0), (0, 0), (36, 0), (0, 0), (0, 0)],
            20, 148, 4, 0, 0, 0,
        ),
        CrestPreset::BioregionalStewardshipRipple => (
            [(0, 0), (4, 0), (0, 4), (3, 0), (0, 2), (2, 0)],
            10, 169, 0, 92, 10, THUMB_SHAPE_INNER_RING | THUMB_SHAPE_DOUBLE_RIPPLE,
        ),
        CrestPreset::FiscalEscrowSeal => (
            [(0, 0), (0, 0), (0, 0), (-22, 0), (0, 0), (0, 0)],
            13, 138, 4, 96, 8, THUMB_SHAPE_INNER_RING,
        ),
        CrestPreset::OpenMedicineHelix => (
            [(0, 0), (28, 12), (0, 0), (6, -4), (0, 0), (10, 6)],
            13, 158, 2, 198, 10, THUMB_SHAPE_INNER_RING | THUMB_SHAPE_HELIX_CROSS,
        ),
        CrestPreset::GuildPatronageEmblem => (
            [(0, 0), (0, 0), (0, 0), (0, 0), (0, 0), (26, 0)],
            12, 164, 6, 72, 10, THUMB_SHAPE_INNER_RING,
        ),
    }
}

/// Encodes a deterministic, H0-shader-decodable 32-byte quantized 2D polar Fourier SDF thumbnail
/// carrying harmonic coefficients, stroke width, palette index, branch-`q` relief flag, and CRC-16.
pub const fn derive_inline_sdf_thumb(
    preset: CrestPreset,
    ontology_qhash: u64,
    branch_q: u8,
) -> [u8; 32] {
    let q = branch_q & 0x03;
    let relief_mode = match q {
        0 | 1 => RELIEF_MODE_ACTIVE_SHEEN,
        2 => RELIEF_MODE_MATTED_RELIEF,
        _ => RELIEF_MODE_ARCHIVED_MATTE,
    };
    let relief_flag = RELIEF_FLAG_CALM_BIT | relief_mode;
    let palette_index = (preset.as_u8() << 4) | q;
    let iridescence_q8 = match q {
        0 => 255,
        1 => 160,
        2 => 38,
        _ => 16,
    };
    let (base_h, stroke_q8, base_r_q8, sym_fold, sec_r_q8, sec_stroke_q8, shape_flags) =
        base_harmonics_for_preset(preset);
    let qbytes = ontology_qhash.to_le_bytes();
    let mut out = [0u8; 32];
    out[0] = preset.as_u8();
    out[1] = q;
    out[2] = relief_flag;
    out[3] = palette_index;
    out[4] = stroke_q8;
    out[5] = base_r_q8;
    out[6] = INLINE_SDF_HARMONIC_COUNT as u8;
    out[7] = sym_fold;

    // Apply bounded +/-2 LSB deterministic micro-perturbation from ontology_qhash bytes
    // so instance contours remain uniquely bound while preserving preset silhouette.
    let mut k = 0usize;
    while k < INLINE_SDF_HARMONIC_COUNT {
        let da = ((qbytes[k] & 0x03) as i8) - 1;
        let db = (((qbytes[k] >> 2) & 0x03) as i8) - 1;
        let a = base_h[k].0.saturating_add(da);
        let b = base_h[k].1.saturating_add(db);
        out[8 + k * 2] = a as u8;
        out[9 + k * 2] = b as u8;
        k += 1;
    }

    out[20] = sec_r_q8;
    out[21] = sec_stroke_q8;
    out[22] = iridescence_q8;
    out[23] = shape_flags;
    out[24] = qbytes[0];
    out[25] = qbytes[1];
    out[26] = qbytes[2];
    out[27] = qbytes[3];
    // Discrete phase orientation vector derived from ontology upper bits.
    let phase_cos: i8 = match qbytes[6] & 0x03 {
        0 => 127,
        1 => 90,
        2 => 0,
        _ => -90,
    };
    let phase_sin: i8 = match qbytes[7] & 0x03 {
        0 => 0,
        1 => 90,
        2 => 127,
        _ => -90,
    };
    out[28] = phase_cos as u8;
    out[29] = phase_sin as u8;

    let mut prefix = [0u8; 30];
    let mut i = 0usize;
    while i < 30 {
        prefix[i] = out[i];
        i += 1;
    }
    let crc = crc16_ccitt(&prefix).to_le_bytes();
    out[30] = crc[0];
    out[31] = crc[1];
    out
}

/// Decodes and integrity-checks a 32-byte `inline_sdf_thumb_64` Fourier contour descriptor.
pub const fn decode_inline_sdf_thumb(bytes: &[u8; 32]) -> Option<DecodedInlineSdfThumb> {
    let mut prefix = [0u8; 30];
    let mut i = 0usize;
    while i < 30 {
        prefix[i] = bytes[i];
        i += 1;
    }
    let expected_crc = crc16_ccitt(&prefix).to_le_bytes();
    if bytes[30] != expected_crc[0] || bytes[31] != expected_crc[1] {
        return None;
    }
    let preset = match CrestPreset::from_u8(bytes[0]) {
        Some(p) => p,
        None => return None,
    };
    if bytes[1] > 3 || bytes[6] != INLINE_SDF_HARMONIC_COUNT as u8 {
        return None;
    }
    let mut harmonics_q7 = [(0i8, 0i8); INLINE_SDF_HARMONIC_COUNT];
    let mut k = 0usize;
    while k < INLINE_SDF_HARMONIC_COUNT {
        harmonics_q7[k] = (bytes[8 + k * 2] as i8, bytes[9 + k * 2] as i8);
        k += 1;
    }
    let ontology_tag_u32 = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    Some(DecodedInlineSdfThumb {
        preset,
        branch_q: bytes[1],
        relief_flag: bytes[2],
        palette_index: bytes[3],
        stroke_width_q8: bytes[4],
        base_radius_q8: bytes[5],
        symmetry_fold: bytes[7],
        harmonics_q7,
        secondary_radius_q8: bytes[20],
        secondary_stroke_q8: bytes[21],
        iridescence_q8: bytes[22],
        shape_flags: bytes[23],
        ontology_tag_u32,
        phase_cos_q7: bytes[28] as i8,
        phase_sin_q7: bytes[29] as i8,
    })
}
