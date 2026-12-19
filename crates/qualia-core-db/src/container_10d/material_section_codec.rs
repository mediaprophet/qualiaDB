//! MAT4/MAT5 writer and versioned MAT1–MAT5 reader for the `.10d` material part.

use super::material_mat5::{
    decode_mat5_extension, encode_mat5_extension, encoded_len_mat5, MAGIC_MAT5,
    MATERIAL_V5_RECORD_SIZE, MATERIAL_V5_SECTION_VERSION,
};
use super::material_section::{
    decode_material, encode_material, encoded_len, read_u16, read_u32, read_u64, validate_records,
    MaterialRecord, MaterialSectionError, SubmeshRange, TextureAddressMode, TextureFilterMode,
    TextureMinFilter, LEGACY_MAGIC, LEGACY_VERSION, MAGIC, MATERIAL_RECORD_SIZE,
    MATERIAL_SECTION_HEADER_SIZE, MATERIAL_SECTION_VERSION, MATERIAL_V1_RECORD_SIZE, MAX_MATERIALS,
    MAX_SUBMESH_RANGES, PREVIOUS_MAGIC, PREVIOUS_MATERIAL_RECORD_SIZE, PREVIOUS_PREVIOUS_MAGIC,
    PREVIOUS_PREVIOUS_VERSION, PREVIOUS_VERSION, SUBMESH_RANGE_SIZE, TEXTURE_SAMPLER_RECORD_SIZE,
};

const TRANSFORM_OFFSET: usize = MATERIAL_V1_RECORD_SIZE;
const TRANSFORM_SIZE: usize = 24;
const TRANSFORM_COUNT: usize = 6;
const SAMPLER_OFFSET: usize = TRANSFORM_OFFSET + TRANSFORM_SIZE * TRANSFORM_COUNT;
const SAMPLER_SIZE: usize = TEXTURE_SAMPLER_RECORD_SIZE;
const SAMPLER_COUNT: usize = 6;
const RESERVED_START: usize = SAMPLER_OFFSET + SAMPLER_SIZE * SAMPLER_COUNT;

/// Write a complete MAT4 or MAT5 section (auto-selecting MAT5 when any material uses MAT5
/// extended optical fields) into `out`, returning the byte count used.
pub(super) fn encode(
    materials: &[MaterialRecord],
    ranges: &[SubmeshRange],
    mesh_index_count: u32,
    out: &mut [u8],
) -> Result<usize, MaterialSectionError> {
    let use_mat5 = materials.iter().any(MaterialRecord::uses_mat5_extensions);
    encode_with_format(materials, ranges, mesh_index_count, out, use_mat5)
}

/// Write a complete MAT4 (`use_mat5 = false`) or MAT5 (`use_mat5 = true`) section into `out`.
pub(super) fn encode_with_format(
    materials: &[MaterialRecord],
    ranges: &[SubmeshRange],
    mesh_index_count: u32,
    out: &mut [u8],
    use_mat5: bool,
) -> Result<usize, MaterialSectionError> {
    let needed = if use_mat5 {
        encoded_len_mat5(materials.len(), ranges.len())
    } else {
        encoded_len(materials.len(), ranges.len())
    }
    .ok_or_else(|| {
        if materials.is_empty() || ranges.is_empty() {
            MaterialSectionError::Empty
        } else if materials.len() > MAX_MATERIALS || ranges.len() > MAX_SUBMESH_RANGES {
            MaterialSectionError::CountLimit
        } else {
            MaterialSectionError::SizeOverflow
        }
    })?;
    if out.len() < needed {
        return Err(MaterialSectionError::OutputTooSmall {
            needed,
            got: out.len(),
        });
    }
    validate_records(materials, ranges, mesh_index_count)?;
    let (magic, version, record_size) = if use_mat5 {
        (
            MAGIC_MAT5,
            MATERIAL_V5_SECTION_VERSION,
            MATERIAL_V5_RECORD_SIZE,
        )
    } else {
        (MAGIC, MATERIAL_SECTION_VERSION, MATERIAL_RECORD_SIZE)
    };
    out[..needed].fill(0);
    out[..4].copy_from_slice(&magic);
    out[4..6].copy_from_slice(&version.to_le_bytes());
    out[8..12].copy_from_slice(&(materials.len() as u32).to_le_bytes());
    out[12..16].copy_from_slice(&(ranges.len() as u32).to_le_bytes());
    out[16..20].copy_from_slice(&(record_size as u32).to_le_bytes());
    out[20..24].copy_from_slice(&(SUBMESH_RANGE_SIZE as u32).to_le_bytes());

    let mut offset = MATERIAL_SECTION_HEADER_SIZE;
    for material in materials {
        let record = &mut out[offset..offset + record_size];
        encode_material(material, &mut record[..MATERIAL_V1_RECORD_SIZE]);
        for (index, transform) in material.texture_transforms.iter().enumerate() {
            let start = TRANSFORM_OFFSET + index * TRANSFORM_SIZE;
            for (component, value) in transform
                .offset
                .into_iter()
                .chain(transform.scale)
                .chain([transform.rotation])
                .enumerate()
            {
                record[start + component * 4..start + component * 4 + 4]
                    .copy_from_slice(&value.to_le_bytes());
            }
            record[start + 20..start + 24].copy_from_slice(&transform.tex_coord.to_le_bytes());
        }
        for (index, sampler) in material.texture_samplers.iter().enumerate() {
            let start = SAMPLER_OFFSET + index * SAMPLER_SIZE;
            record[start] = sampler.wrap_s as u8;
            record[start + 1] = sampler.wrap_t as u8;
            record[start + 2] = sampler.mag_filter as u8;
            record[start + 3] = sampler.min_filter as u8;
        }
        record[RESERVED_START] = u8::from(material.wind_animated);
        if use_mat5 {
            encode_mat5_extension(material, &mut record[MATERIAL_RECORD_SIZE..record_size]);
        }
        offset += record_size;
    }
    for range in ranges {
        out[offset..offset + 4].copy_from_slice(&range.first_index.to_le_bytes());
        out[offset + 4..offset + 8].copy_from_slice(&range.index_count.to_le_bytes());
        out[offset + 8..offset + 16].copy_from_slice(&range.material_id.to_le_bytes());
        out[offset + 16..offset + 24].copy_from_slice(&range.semantic_id.to_le_bytes());
        offset += SUBMESH_RANGE_SIZE;
    }
    Ok(offset)
}

/// Versioned reader for MAT1–MAT5 payloads. Determines record size and
/// which extension blocks (transforms, samplers, wind flag, MAT5 optical block)
/// the magic implies, fills the caller-supplied `materials_out` / `ranges_out`
/// buffers, then re-runs `validate_records` on the decoded data.
pub(super) fn decode(
    bytes: &[u8],
    mesh_index_count: u32,
    materials_out: &mut [MaterialRecord],
    ranges_out: &mut [SubmeshRange],
) -> Result<(usize, usize), MaterialSectionError> {
    let (material_count, range_count) = counts(bytes)?;
    if materials_out.len() < material_count || ranges_out.len() < range_count {
        return Err(MaterialSectionError::OutputCountTooSmall);
    }
    let is_mat5 = bytes[..4] == MAGIC_MAT5;
    let has_transforms = bytes[..4] != LEGACY_MAGIC;
    let has_samplers = is_mat5 || bytes[..4] == MAGIC || bytes[..4] == PREVIOUS_MAGIC;
    let has_wind = is_mat5 || bytes[..4] == MAGIC;
    let record_size = match &bytes[..4] {
        magic if magic == MAGIC_MAT5 => MATERIAL_V5_RECORD_SIZE,
        magic if magic == MAGIC => MATERIAL_RECORD_SIZE,
        magic if magic == PREVIOUS_MAGIC || magic == PREVIOUS_PREVIOUS_MAGIC => {
            PREVIOUS_MATERIAL_RECORD_SIZE
        }
        _ => MATERIAL_V1_RECORD_SIZE,
    };
    let mut offset = MATERIAL_SECTION_HEADER_SIZE;
    for (index, out) in materials_out.iter_mut().take(material_count).enumerate() {
        let record = &bytes[offset..offset + record_size];
        *out = decode_material(&record[..MATERIAL_V1_RECORD_SIZE], index)?;
        let mat4_end = if is_mat5 {
            MATERIAL_RECORD_SIZE
        } else {
            record_size
        };
        if has_wind {
            if record[RESERVED_START] > 1
                || record[RESERVED_START + 1..mat4_end]
                    .iter()
                    .any(|&byte| byte != 0)
            {
                return Err(MaterialSectionError::Layout);
            }
            out.wind_animated = record[RESERVED_START] == 1;
        }
        if has_transforms {
            for slot in 0..TRANSFORM_COUNT {
                let start = TRANSFORM_OFFSET + slot * TRANSFORM_SIZE;
                let mut floats = [0.0; 5];
                for (component, value) in floats.iter_mut().enumerate() {
                    *value = f32::from_le_bytes(
                        record[start + component * 4..start + component * 4 + 4]
                            .try_into()
                            .expect("fixed transform field"),
                    );
                }
                out.texture_transforms[slot] = super::material_section::TextureTransform {
                    offset: [floats[0], floats[1]],
                    scale: [floats[2], floats[3]],
                    rotation: floats[4],
                    tex_coord: read_u32(record, start + 20),
                };
            }
            for slot in 0..SAMPLER_COUNT {
                if !has_samplers {
                    break;
                }
                let start = SAMPLER_OFFSET + slot * SAMPLER_SIZE;
                out.texture_samplers[slot] = super::material_section::TextureSampler {
                    wrap_s: match record[start] {
                        0 => TextureAddressMode::ClampToEdge,
                        1 => TextureAddressMode::MirroredRepeat,
                        2 => TextureAddressMode::Repeat,
                        _ => return Err(MaterialSectionError::Layout),
                    },
                    wrap_t: match record[start + 1] {
                        0 => TextureAddressMode::ClampToEdge,
                        1 => TextureAddressMode::MirroredRepeat,
                        2 => TextureAddressMode::Repeat,
                        _ => return Err(MaterialSectionError::Layout),
                    },
                    mag_filter: match record[start + 2] {
                        0 => TextureFilterMode::Nearest,
                        1 => TextureFilterMode::Linear,
                        _ => return Err(MaterialSectionError::Layout),
                    },
                    min_filter: match record[start + 3] {
                        0 => TextureMinFilter::Nearest,
                        1 => TextureMinFilter::Linear,
                        2 => TextureMinFilter::NearestMipmapNearest,
                        3 => TextureMinFilter::LinearMipmapNearest,
                        4 => TextureMinFilter::NearestMipmapLinear,
                        5 => TextureMinFilter::LinearMipmapLinear,
                        _ => return Err(MaterialSectionError::Layout),
                    },
                };
                if record[start + 4..start + SAMPLER_SIZE]
                    .iter()
                    .any(|&byte| byte != 0)
                {
                    return Err(MaterialSectionError::Layout);
                }
            }
            let reserved_start = if has_wind {
                RESERVED_START + 1
            } else if has_samplers {
                RESERVED_START
            } else {
                SAMPLER_OFFSET
            };
            if record[reserved_start..mat4_end]
                .iter()
                .any(|&byte| byte != 0)
            {
                return Err(MaterialSectionError::Layout);
            }
        }
        if is_mat5 {
            decode_mat5_extension(&record[MATERIAL_RECORD_SIZE..record_size], out)?;
        }
        offset += record_size;
    }
    for out in ranges_out.iter_mut().take(range_count) {
        *out = SubmeshRange {
            first_index: read_u32(bytes, offset),
            index_count: read_u32(bytes, offset + 4),
            material_id: read_u64(bytes, offset + 8),
            semantic_id: read_u64(bytes, offset + 16),
        };
        offset += SUBMESH_RANGE_SIZE;
    }
    validate_records(
        &materials_out[..material_count],
        &ranges_out[..range_count],
        mesh_index_count,
    )?;
    Ok((material_count, range_count))
}

/// Parse just the section header and return `(material_count,
/// range_count)`. Verifies magic (`MAT1`–`MAT5` lineage), version tag,
/// declared record/range strides, count limits, and that `bytes.len()`
/// exactly equals the computed payload size.
pub(super) fn counts(bytes: &[u8]) -> Result<(usize, usize), MaterialSectionError> {
    if bytes.len() < MATERIAL_SECTION_HEADER_SIZE {
        return Err(MaterialSectionError::Header);
    }
    let (record_size, version) = match &bytes[..4] {
        magic if magic == MAGIC_MAT5 => (MATERIAL_V5_RECORD_SIZE, MATERIAL_V5_SECTION_VERSION),
        magic if magic == MAGIC => (MATERIAL_RECORD_SIZE, MATERIAL_SECTION_VERSION),
        magic if magic == PREVIOUS_MAGIC => (PREVIOUS_MATERIAL_RECORD_SIZE, PREVIOUS_VERSION),
        magic if magic == PREVIOUS_PREVIOUS_MAGIC => {
            (PREVIOUS_MATERIAL_RECORD_SIZE, PREVIOUS_PREVIOUS_VERSION)
        }
        magic if magic == LEGACY_MAGIC => (MATERIAL_V1_RECORD_SIZE, LEGACY_VERSION),
        _ => return Err(MaterialSectionError::Header),
    };
    let found_version = read_u16(bytes, 4);
    if found_version != version {
        return Err(MaterialSectionError::Version(found_version));
    }
    if read_u16(bytes, 6) != 0
        || read_u32(bytes, 16) as usize != record_size
        || read_u32(bytes, 20) as usize != SUBMESH_RANGE_SIZE
    {
        return Err(MaterialSectionError::Layout);
    }
    let material_count = read_u32(bytes, 8) as usize;
    let range_count = read_u32(bytes, 12) as usize;
    if material_count == 0
        || range_count == 0
        || material_count > MAX_MATERIALS
        || range_count > MAX_SUBMESH_RANGES
    {
        return Err(MaterialSectionError::CountLimit);
    }
    let expected = MATERIAL_SECTION_HEADER_SIZE
        .checked_add(
            material_count
                .checked_mul(record_size)
                .ok_or(MaterialSectionError::SizeOverflow)?,
        )
        .and_then(|size| size.checked_add(range_count.checked_mul(SUBMESH_RANGE_SIZE)?))
        .ok_or(MaterialSectionError::SizeOverflow)?;
    if bytes.len() != expected {
        return Err(MaterialSectionError::PayloadLength {
            expected,
            got: bytes.len(),
        });
    }
    Ok((material_count, range_count))
}
