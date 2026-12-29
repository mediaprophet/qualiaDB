// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Zero-heap caller-buffered encoder/decoder for `.10d` `MAT6` sections.

use bytemuck::Zeroable;

use crate::container_10d::crc32c_update;

use super::{
    Mat6MaterialHeader, Mat6SectionError, Mat6SectionHeader, Mat6SlabRecord, MAGIC_MAT6,
    MATERIAL_V6_SECTION_VERSION, MAT6_COLD_CBLD_ABSENT, MAT6_COLD_CBLD_PRESENT,
    MAT6_MATERIAL_HEADER_SIZE, MAT6_SECTION_HEADER_SIZE, MAT6_SLAB_RECORD_SIZE,
    MAX_MAT6_MATERIALS, MAX_MAT6_SLABS_PER_MATERIAL,
};

/// Input material entry for [`encode_mat6_section`].
#[derive(Debug, Clone, Copy)]
pub struct Mat6MaterialInput<'a> {
    pub material_index: u32,
    pub slabs: &'a [Mat6SlabRecord],
    /// Optional raw cold `CBLD` metadata slice (never parsed on the hot path).
    pub cold_cbld: Option<&'a [u8]>,
}

/// Borrowed view returned by [`decode_mat6_section_into`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedMat6Section<'a> {
    pub header: Mat6SectionHeader,
    pub material_count: usize,
    pub total_slab_count: usize,
    /// Unparsed raw cold `CBLD` sidecar bytes.
    pub cold_cbld: &'a [u8],
}

impl<'a> DecodedMat6Section<'a> {
    /// Return the raw cold `CBLD` byte slice for a validated material header, if present.
    #[inline]
    pub fn cold_cbld_slice(&self, mat: &Mat6MaterialHeader) -> Option<&'a [u8]> {
        if mat.cold_cbld_flag != MAT6_COLD_CBLD_PRESENT {
            return None;
        }
        let start = mat.cold_cbld_offset as usize;
        let end = start.checked_add(mat.cold_cbld_len as usize)?;
        self.cold_cbld.get(start..end)
    }
}

/// Exact encoded byte length of a `MAT6` section, or `None` on count/overflow violation.
pub fn mat6_encoded_len(
    material_count: usize,
    total_slab_count: usize,
    cold_cbld_byte_len: usize,
) -> Option<usize> {
    if material_count == 0 || material_count > MAX_MAT6_MATERIALS {
        return None;
    }
    let max_slabs = material_count.checked_mul(MAX_MAT6_SLABS_PER_MATERIAL)?;
    if total_slab_count < material_count || total_slab_count > max_slabs {
        return None;
    }
    let _ = u32::try_from(cold_cbld_byte_len).ok()?;
    MAT6_SECTION_HEADER_SIZE
        .checked_add(material_count.checked_mul(MAT6_MATERIAL_HEADER_SIZE)?)?
        .checked_add(total_slab_count.checked_mul(MAT6_SLAB_RECORD_SIZE)?)?
        .checked_add(cold_cbld_byte_len)
}

#[inline]
fn read_u16_le(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

#[inline]
fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[inline]
fn read_f32_le(buf: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[inline]
fn write_u16_le(buf: &mut [u8], off: usize, v: u16) {
    buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

#[inline]
fn write_u32_le(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

#[inline]
fn write_f32_le(buf: &mut [u8], off: usize, v: f32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

#[inline]
fn section_crc32c(bytes: &[u8]) -> u32 {
    let mut state = crc32c_update(0xFFFF_FFFF, &bytes[..20]);
    state = crc32c_update(state, &[0u8; 4]);
    state = crc32c_update(state, &bytes[24..]);
    !state
}

fn write_slab(dst: &mut [u8], slab: &Mat6SlabRecord) {
    let s = slab.canonicalize();
    write_u32_le(dst, 0, s.matter_id);
    write_u16_le(dst, 4, s.slab_kind);
    write_u16_le(dst, 6, s.slab_flags);
    write_f32_le(dst, 8, s.thickness_um);
    write_f32_le(dst, 12, s.ior);
    write_f32_le(dst, 16, s.roughness);
    write_f32_le(dst, 20, s.coverage);
    write_f32_le(dst, 24, s.base_tint_rgb[0]);
    write_f32_le(dst, 28, s.base_tint_rgb[1]);
    write_f32_le(dst, 32, s.base_tint_rgb[2]);
    write_u32_le(dst, 36, s.emissive_role_and_unit);
    write_f32_le(dst, 40, s.emission_value);
    write_f32_le(dst, 44, s.anisotropy);
    write_f32_le(dst, 48, s.scattering_albedo);
    write_f32_le(dst, 52, s.detail_scale_m);
    write_u32_le(dst, 56, s.reserved[0]);
    write_u32_le(dst, 60, s.reserved[1]);
}

fn read_slab(src: &[u8]) -> Mat6SlabRecord {
    Mat6SlabRecord {
        matter_id: read_u32_le(src, 0),
        slab_kind: read_u16_le(src, 4),
        slab_flags: read_u16_le(src, 6),
        thickness_um: read_f32_le(src, 8),
        ior: read_f32_le(src, 12),
        roughness: read_f32_le(src, 16),
        coverage: read_f32_le(src, 20),
        base_tint_rgb: [read_f32_le(src, 24), read_f32_le(src, 28), read_f32_le(src, 32)],
        emissive_role_and_unit: read_u32_le(src, 36),
        emission_value: read_f32_le(src, 40),
        anisotropy: read_f32_le(src, 44),
        scattering_albedo: read_f32_le(src, 48),
        detail_scale_m: read_f32_le(src, 52),
        reserved: [read_u32_le(src, 56), read_u32_le(src, 60)],
    }
}

/// Encode validated `MAT6` materials, slabs, and optional cold `CBLD` slices into `out`.
pub fn encode_mat6_section(
    materials: &[Mat6MaterialInput<'_>],
    out: &mut [u8],
) -> Result<usize, Mat6SectionError> {
    if materials.is_empty() {
        return Err(Mat6SectionError::EmptyMaterials);
    }
    if materials.len() > MAX_MAT6_MATERIALS {
        return Err(Mat6SectionError::TooManyMaterials {
            count: materials.len(),
        });
    }

    let mut total_slabs = 0usize;
    let mut cold_len = 0usize;
    for (mat_idx, mat) in materials.iter().enumerate() {
        for prev_idx in 0..mat_idx {
            if materials[prev_idx].material_index == mat.material_index {
                return Err(Mat6SectionError::DuplicateMaterialIndex {
                    material_index: mat.material_index,
                    first_entry: prev_idx,
                    second_entry: mat_idx,
                });
            }
        }
        if mat.slabs.is_empty() || mat.slabs.len() > MAX_MAT6_SLABS_PER_MATERIAL {
            return Err(Mat6SectionError::InvalidSlabCount {
                material_index: mat_idx,
                count: mat.slabs.len(),
            });
        }
        for (slab_idx, slab) in mat.slabs.iter().enumerate() {
            slab.validate(mat_idx, slab_idx)?;
        }
        total_slabs = total_slabs
            .checked_add(mat.slabs.len())
            .ok_or(Mat6SectionError::SizeOverflow)?;
        if let Some(cbld) = mat.cold_cbld {
            cold_len = cold_len
                .checked_add(cbld.len())
                .ok_or(Mat6SectionError::SizeOverflow)?;
        }
    }

    let needed = mat6_encoded_len(materials.len(), total_slabs, cold_len)
        .ok_or(Mat6SectionError::SizeOverflow)?;
    if out.len() < needed {
        return Err(Mat6SectionError::OutputTooSmall {
            needed,
            got: out.len(),
        });
    }

    let section = &mut out[..needed];
    section.fill(0);
    section[0..4].copy_from_slice(&MAGIC_MAT6);
    write_u16_le(section, 4, MATERIAL_V6_SECTION_VERSION);
    write_u16_le(section, 6, 0);
    write_u32_le(section, 8, materials.len() as u32);
    write_u32_le(section, 12, total_slabs as u32);
    write_u32_le(section, 16, cold_len as u32);
    write_u32_le(section, 20, 0);
    write_u32_le(section, 24, 0);
    write_u32_le(section, 28, 0);

    let mut mat_off = MAT6_SECTION_HEADER_SIZE;
    let mut slab_off = MAT6_SECTION_HEADER_SIZE + materials.len() * MAT6_MATERIAL_HEADER_SIZE;
    let cold_base = slab_off + total_slabs * MAT6_SLAB_RECORD_SIZE;
    let mut cold_cursor = 0usize;

    for mat in materials {
        let (cbld_flag, cbld_offset, cbld_len) = match mat.cold_cbld {
            Some(cbld) => {
                let start = cold_base + cold_cursor;
                section[start..start + cbld.len()].copy_from_slice(cbld);
                let off = cold_cursor as u32;
                cold_cursor += cbld.len();
                (MAT6_COLD_CBLD_PRESENT, off, cbld.len() as u32)
            }
            None => (MAT6_COLD_CBLD_ABSENT, 0, 0),
        };
        write_u32_le(section, mat_off, mat.material_index);
        section[mat_off + 4] = mat.slabs.len() as u8;
        section[mat_off + 5] = 0;
        write_u16_le(section, mat_off + 6, cbld_flag);
        write_u32_le(section, mat_off + 8, cbld_offset);
        write_u32_le(section, mat_off + 12, cbld_len);
        mat_off += MAT6_MATERIAL_HEADER_SIZE;

        for slab in mat.slabs {
            write_slab(&mut section[slab_off..slab_off + MAT6_SLAB_RECORD_SIZE], slab);
            slab_off += MAT6_SLAB_RECORD_SIZE;
        }
    }

    let crc = section_crc32c(section);
    write_u32_le(section, 20, crc);
    Ok(needed)
}

/// Decode and strictly validate a `MAT6` section into caller-provided buffers.
///
/// The optional cold `CBLD` sidecar is bounds-checked and returned as an unparsed byte slice.
pub fn decode_mat6_section_into<'a>(
    bytes: &'a [u8],
    out_materials: &mut [Mat6MaterialHeader],
    out_slabs: &mut [Mat6SlabRecord],
) -> Result<DecodedMat6Section<'a>, Mat6SectionError> {
    if bytes.len() < MAT6_SECTION_HEADER_SIZE {
        return Err(Mat6SectionError::TruncatedInput {
            needed: MAT6_SECTION_HEADER_SIZE,
            got: bytes.len(),
        });
    }
    let magic: [u8; 4] = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if magic != MAGIC_MAT6 {
        return Err(Mat6SectionError::BadMagic);
    }
    let version = read_u16_le(bytes, 4);
    if version != MATERIAL_V6_SECTION_VERSION {
        return Err(Mat6SectionError::UnsupportedVersion { found: version });
    }
    let header_flags = read_u16_le(bytes, 6);
    if header_flags != 0 {
        return Err(Mat6SectionError::UnknownHeaderFlags {
            flags: header_flags,
        });
    }
    let material_count = read_u32_le(bytes, 8) as usize;
    let total_slab_count_u32 = read_u32_le(bytes, 12);
    let total_slab_count = total_slab_count_u32 as usize;
    let cold_cbld_byte_len = read_u32_le(bytes, 16) as usize;
    let stored_crc = read_u32_le(bytes, 20);
    let reserved = [read_u32_le(bytes, 24), read_u32_le(bytes, 28)];
    if reserved != [0, 0] {
        return Err(Mat6SectionError::NonZeroReserved);
    }
    if material_count == 0 {
        return Err(Mat6SectionError::EmptyMaterials);
    }
    if material_count > MAX_MAT6_MATERIALS {
        return Err(Mat6SectionError::TooManyMaterials {
            count: material_count,
        });
    }
    let expected_len = mat6_encoded_len(material_count, total_slab_count, cold_cbld_byte_len)
        .ok_or(Mat6SectionError::SizeOverflow)?;
    if bytes.len() < expected_len {
        return Err(Mat6SectionError::TruncatedInput {
            needed: expected_len,
            got: bytes.len(),
        });
    }
    if bytes.len() != expected_len {
        return Err(Mat6SectionError::TrailingBytes {
            expected: expected_len,
            actual: bytes.len(),
        });
    }
    let section = &bytes[..expected_len];
    let computed_crc = section_crc32c(section);
    if computed_crc != stored_crc {
        return Err(Mat6SectionError::CrcMismatch {
            expected: stored_crc,
            actual: computed_crc,
        });
    }
    if out_materials.len() < material_count {
        return Err(Mat6SectionError::MaterialBufferTooSmall {
            needed: material_count,
            got: out_materials.len(),
        });
    }
    if out_slabs.len() < total_slab_count {
        return Err(Mat6SectionError::SlabBufferTooSmall {
            needed: total_slab_count,
            got: out_slabs.len(),
        });
    }

    let mut mat_off = MAT6_SECTION_HEADER_SIZE;
    let slab_base = MAT6_SECTION_HEADER_SIZE + material_count * MAT6_MATERIAL_HEADER_SIZE;
    let cold_base = slab_base + total_slab_count * MAT6_SLAB_RECORD_SIZE;
    let cold_cbld = &section[cold_base..cold_base + cold_cbld_byte_len];
    let mut slab_cursor = 0usize;

    let mut written_mats = 0usize;
    let mut written_slabs = 0usize;

    let res = (|| -> Result<DecodedMat6Section<'a>, Mat6SectionError> {
        for mat_idx in 0..material_count {
            let mh = Mat6MaterialHeader {
                material_index: read_u32_le(section, mat_off),
                slab_count: section[mat_off + 4],
                flags: section[mat_off + 5],
                cold_cbld_flag: read_u16_le(section, mat_off + 6),
                cold_cbld_offset: read_u32_le(section, mat_off + 8),
                cold_cbld_len: read_u32_le(section, mat_off + 12),
            };
            mat_off += MAT6_MATERIAL_HEADER_SIZE;

            if mh.flags != 0 {
                return Err(Mat6SectionError::InvalidMaterialFlags {
                    material_index: mat_idx,
                    flags: mh.flags,
                });
            }
            for prev_idx in 0..mat_idx {
                if out_materials[prev_idx].material_index == mh.material_index {
                    return Err(Mat6SectionError::DuplicateMaterialIndex {
                        material_index: mh.material_index,
                        first_entry: prev_idx,
                        second_entry: mat_idx,
                    });
                }
            }
            let sc = mh.slab_count as usize;
            if sc == 0 || sc > MAX_MAT6_SLABS_PER_MATERIAL {
                return Err(Mat6SectionError::InvalidSlabCount {
                    material_index: mat_idx,
                    count: sc,
                });
            }
            match mh.cold_cbld_flag {
                MAT6_COLD_CBLD_ABSENT => {
                    if mh.cold_cbld_offset != 0 || mh.cold_cbld_len != 0 {
                        return Err(Mat6SectionError::ColdCbldOutOfBounds {
                            material_index: mat_idx,
                        });
                    }
                }
                MAT6_COLD_CBLD_PRESENT => {
                    let start = mh.cold_cbld_offset as usize;
                    let end = start
                        .checked_add(mh.cold_cbld_len as usize)
                        .ok_or(Mat6SectionError::ColdCbldOutOfBounds {
                            material_index: mat_idx,
                        })?;
                    if end > cold_cbld_byte_len {
                        return Err(Mat6SectionError::ColdCbldOutOfBounds {
                            material_index: mat_idx,
                        });
                    }
                }
                flag => {
                    return Err(Mat6SectionError::InvalidColdCbldFlag {
                        material_index: mat_idx,
                        flag,
                    });
                }
            }
            let next_cursor = slab_cursor
                .checked_add(sc)
                .ok_or(Mat6SectionError::SizeOverflow)?;
            if next_cursor > total_slab_count {
                return Err(Mat6SectionError::SlabCountMismatch {
                    header_total: total_slab_count_u32,
                    summed: next_cursor,
                });
            }
            for local_idx in 0..sc {
                let off = slab_base + (slab_cursor + local_idx) * MAT6_SLAB_RECORD_SIZE;
                let slab = read_slab(&section[off..off + MAT6_SLAB_RECORD_SIZE]);
                slab.validate(mat_idx, local_idx)?;
                out_slabs[slab_cursor + local_idx] = slab.canonicalize();
                written_slabs = slab_cursor + local_idx + 1;
            }
            slab_cursor = next_cursor;
            out_materials[mat_idx] = mh;
            written_mats = mat_idx + 1;
        }

        if slab_cursor != total_slab_count {
            return Err(Mat6SectionError::SlabCountMismatch {
                header_total: total_slab_count_u32,
                summed: slab_cursor,
            });
        }

        Ok(DecodedMat6Section {
            header: Mat6SectionHeader {
                magic,
                version,
                header_flags,
                material_count: material_count as u32,
                total_slab_count: total_slab_count_u32,
                cold_cbld_byte_len: cold_cbld_byte_len as u32,
                crc32c: stored_crc,
                reserved,
            },
            material_count,
            total_slab_count,
            cold_cbld,
        })
    })();

    if res.is_err() {
        for m in &mut out_materials[..written_mats] {
            *m = Mat6MaterialHeader::zeroed();
        }
        for s in &mut out_slabs[..written_slabs] {
            *s = Mat6SlabRecord::zeroed();
        }
    }
    res
}
