// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! `QMSH v2` (`b"QMS2"`, `SectionType::QuantizedMeshV2 = 25`) bit-level mesh codec.
//!
//! Verbatim implementation of `QMSH-V2-BIT-LEVEL-SPEC.md`:
//! - `QmshV2SectionHeader` (64 B, `#[repr(C, align(16))]`)
//! - `QmshV2BlockDirEntry` (32 B, `#[repr(C, align(16))]`)
//! - `QmshV2BlockHeader` (32 B, `#[repr(C, align(16))]`)
//! - 3 modes: `RAW_MMAP` (0), `QMSH_GPU` (1), `QMSH_ZSTD_WIRE` (2)
//! - Zero-heap `decode_qmsh_v2_block`, `strip_zstd_to_qmsh_gpu`, `decode_qmsh_v2_block_range`.

pub mod tri_codec;
pub mod vertex_delta;
pub mod zstd_arena;

#[cfg(test)]
mod tests;

use crate::container_10d::crc32c::{crc32c, crc32c_update};

pub use tri_codec::{decode_triangles, encode_triangles, read_uvarint, write_uvarint, IndexMode, TriCodecState};
pub use vertex_delta::{apply_post_filters, decode_vertex_groups, encode_vertex_groups, hillis_steele_prefix_sum_u8, hillis_steele_prefix_xor_u8, oct_decode_snorm16x2, oct_decode_snorm8x2, oct_encode_snorm16x2, oct_encode_snorm8x2, pack_shared_exp_rgb, pack_smallest3_quat, unpack_shared_exp_rgb, unpack_smallest3_quat, DeltaMode, VertexLayout};
pub use zstd_arena::{zstd_compress_bounded, zstd_decompress_bounded, ZSTD_MAGIC, ZSTD_MAX_WINDOW_LOG, ZSTD_MIN_WINDOW_LOG};

pub const MAGIC_QMS2: [u8; 4] = *b"QMS2";
pub const QMSH_V2_VERSION: u16 = 2;
pub const QMSH_V2_SECTION_HEADER_SIZE: usize = 64;
pub const QMSH_V2_BLOCK_DIR_ENTRY_SIZE: usize = 32;
pub const QMSH_V2_BLOCK_HEADER_SIZE: usize = 32;
pub const QMSH_V2_MAX_BLOCKS: u32 = 65_536;
pub const QMSH_V2_MAX_TOTAL_VERTS: u32 = 4_194_304;
pub const QMSH_V2_MAX_TOTAL_TRIS: u32 = 4_194_304;
pub const QMSH_V2_MAX_BLOCK_VERTS: u32 = 65_535;
pub const QMSH_V2_MAX_BLOCK_TRIS: u32 = 65_535;
pub const QMSH_V2_MAX_MESHLETS_PER_BLOCK: u16 = 64;
pub const SECTION_FLAG_HAS_CDAG_MAP: u16 = 0x0001;
pub const SECTION_FLAG_HAS_SHARED_ZSTD_DICT: u16 = 0x0002;
pub const SECTION_FLAG_HAS_SPARSE_NPR_BITS: u16 = 0x0004;
pub const SECTION_FLAG_HAS_SKIN_MORPH_STREAM: u16 = 0x0008;
pub const SECTION_FLAG_RESERVED_MASK: u16 = 0xFFF0;
pub const CODEC_MODE_RAW_MMAP: u8 = 0;
pub const CODEC_MODE_QMSH_GPU: u8 = 1;
pub const CODEC_MODE_QMSH_ZSTD_WIRE: u8 = 2;
pub const FLAG_POST_FILTER_OCT: u16 = 1 << 2;
pub const FLAG_POST_FILTER_QUAT: u16 = 1 << 3;
pub const FLAG_POST_FILTER_EXP: u16 = 1 << 4;
pub const FLAG_INDEX_BLOCK_U16: u16 = 1 << 5;
pub const FLAG_INDEX_MODE_MASK: u16 = 0b11 << 5;
pub const FLAG_DELTA_XOR: u16 = 1 << 7;
pub const CODEC_FLAGS_RESERVED_MASK: u16 = 0xFF00;
/// Conservative upper bound for caller-provided Zstd scratch slice (window + FSE/Huffman tables).
pub const ZSTD_FSE_SCRATCH_BYTES: usize = 32 * 1024;

#[inline] pub const fn qmsh_zstd_scratch_needed(window_log2: u8) -> usize {
    if window_log2 == 0 { 0 } else { (1usize << window_log2) + ZSTD_FSE_SCRATCH_BYTES }
}

/// Fail-closed error enum matching `QMSH-V2-BIT-LEVEL-SPEC.md` §7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QmshDecodeError {
    BadMagic, UnsupportedVersion(u16), ReservedBitsNonZero, InvalidCodecMode(u8),
    InvalidIndexMode(u8), InvalidVertexLayout(u8), InvalidVertexStride(u16),
    InvalidMeshletCount(u16), WindowLogOutOfRange(u8), CountLimitExceeded,
    PayloadLengthMismatch, ScratchTooSmall { need: usize, got: usize },
    OutputTooSmall { need: usize, got: usize }, ZstdDecodeFailed, TruncatedStream,
    TrailingBytes, UnsupportedOpcode(u8), MalformedVarint,
    IndexOutOfBounds { idx: u32, limit: u32 }, DirectoryCrcMismatch, PayloadCrcMismatch,
}

impl core::fmt::Display for QmshDecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "QMSH v2 error: {self:?}")
    }
}

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QmshV2SectionHeader {
    pub magic: [u8; 4], pub version: u16, pub section_flags: u16,
    pub block_count: u32, pub total_meshlet_count: u32,
    pub total_vertex_count: u32, pub total_triangle_count: u32,
    pub aabb_min: [f32; 3], pub aabb_max: [f32; 3], pub dict_id_or_zero: u32,
    pub block_alignment_shift: u8, pub default_vertex_layout: u8, pub reserved_u16: u16,
    pub directory_crc32c: u32, pub reserved_u32: u32,
}
const _: () = assert!(core::mem::size_of::<QmshV2SectionHeader>() == 64);

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QmshV2BlockDirEntry {
    pub byte_offset: u64, pub byte_length: u32, pub first_meshlet: u32,
    pub meshlet_count: u16, pub klod_tier: u8, pub codec_mode: u8,
    pub bounds_sphere_f16: [u16; 4], pub reserved: u32,
}
const _: () = assert!(core::mem::size_of::<QmshV2BlockDirEntry>() == 32);

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QmshV2BlockHeader {
    pub magic: [u8; 4], pub codec_flags: u16, pub vertex_stride: u16,
    pub meshlet_count: u16, pub window_log2: u8, pub reserved: u8,
    pub vertex_count: u32, pub triangle_count: u32,
    pub compressed_vertices_len: u32, pub compressed_indices_len: u32, pub uncompressed_crc32c: u32,
}
const _: () = assert!(core::mem::size_of::<QmshV2BlockHeader>() == 32);

#[inline]
pub fn pack_codec_flags(codec_mode: u8, post_filters: u16, index_mode: IndexMode, delta_mode: DeltaMode) -> u16 {
    u16::from(codec_mode & 0x03)
        | (post_filters & (FLAG_POST_FILTER_OCT | FLAG_POST_FILTER_QUAT | FLAG_POST_FILTER_EXP))
        | ((index_mode as u16) << 5)
        | ((delta_mode as u16) << 7)
}

#[inline]
fn rd_u16(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }
#[inline]
fn rd_u32(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
#[inline]
fn rd_u64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes([b[o], b[o+1], b[o+2], b[o+3], b[o+4], b[o+5], b[o+6], b[o+7]])
}
#[inline]
fn rd_f32(b: &[u8], o: usize) -> f32 { f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }

impl QmshV2SectionHeader {
    pub fn to_le_bytes(&self) -> [u8; 64] {
        let mut b = [0u8; 64];
        b[0..4].copy_from_slice(&self.magic);
        b[4..6].copy_from_slice(&self.version.to_le_bytes()); b[6..8].copy_from_slice(&self.section_flags.to_le_bytes());
        b[8..12].copy_from_slice(&self.block_count.to_le_bytes()); b[12..16].copy_from_slice(&self.total_meshlet_count.to_le_bytes());
        b[16..20].copy_from_slice(&self.total_vertex_count.to_le_bytes()); b[20..24].copy_from_slice(&self.total_triangle_count.to_le_bytes());
        for i in 0..3 { b[24 + i * 4..28 + i * 4].copy_from_slice(&self.aabb_min[i].to_le_bytes()); b[36 + i * 4..40 + i * 4].copy_from_slice(&self.aabb_max[i].to_le_bytes()); }
        b[48..52].copy_from_slice(&self.dict_id_or_zero.to_le_bytes());
        b[52] = self.block_alignment_shift; b[53] = self.default_vertex_layout;
        b[54..56].copy_from_slice(&self.reserved_u16.to_le_bytes()); b[56..60].copy_from_slice(&self.directory_crc32c.to_le_bytes()); b[60..64].copy_from_slice(&self.reserved_u32.to_le_bytes());
        b
    }

    pub fn from_le_bytes(b: &[u8]) -> Result<Self, QmshDecodeError> {
        if b.len() < 64 { return Err(QmshDecodeError::TruncatedStream); }
        let hdr = Self {
            magic: [b[0], b[1], b[2], b[3]], version: rd_u16(b, 4), section_flags: rd_u16(b, 6),
            block_count: rd_u32(b, 8), total_meshlet_count: rd_u32(b, 12),
            total_vertex_count: rd_u32(b, 16), total_triangle_count: rd_u32(b, 20),
            aabb_min: [rd_f32(b, 24), rd_f32(b, 28), rd_f32(b, 32)],
            aabb_max: [rd_f32(b, 36), rd_f32(b, 40), rd_f32(b, 44)],
            dict_id_or_zero: rd_u32(b, 48), block_alignment_shift: b[52], default_vertex_layout: b[53],
            reserved_u16: rd_u16(b, 54), directory_crc32c: rd_u32(b, 56), reserved_u32: rd_u32(b, 60),
        };
        hdr.validate()?;
        Ok(hdr)
    }

    pub fn validate(&self) -> Result<(), QmshDecodeError> {
        if self.magic != MAGIC_QMS2 { return Err(QmshDecodeError::BadMagic); }
        if self.version != QMSH_V2_VERSION { return Err(QmshDecodeError::UnsupportedVersion(self.version)); }
        if (self.section_flags & SECTION_FLAG_RESERVED_MASK) != 0 || self.reserved_u16 != 0 || self.reserved_u32 != 0 {
            return Err(QmshDecodeError::ReservedBitsNonZero);
        }
        if (self.section_flags & SECTION_FLAG_HAS_SHARED_ZSTD_DICT) != 0 && self.dict_id_or_zero == 0 {
            return Err(QmshDecodeError::ReservedBitsNonZero);
        }
        if self.block_count == 0 || self.block_count > QMSH_V2_MAX_BLOCKS
            || self.total_vertex_count > QMSH_V2_MAX_TOTAL_VERTS
            || self.total_triangle_count > QMSH_V2_MAX_TOTAL_TRIS
        {
            return Err(QmshDecodeError::CountLimitExceeded);
        }
        if self.block_alignment_shift != 6 && self.block_alignment_shift != 12 {
            return Err(QmshDecodeError::PayloadLengthMismatch);
        }
        let _ = VertexLayout::from_u8(self.default_vertex_layout)?;
        for i in 0..3 {
            if !self.aabb_min[i].is_finite() || !self.aabb_max[i].is_finite() || self.aabb_max[i] < self.aabb_min[i] {
                return Err(QmshDecodeError::PayloadLengthMismatch);
            }
        }
        Ok(())
    }
}

impl QmshV2BlockDirEntry {
    pub fn to_le_bytes(&self) -> [u8; 32] {
        let mut b = [0u8; 32];
        b[0..8].copy_from_slice(&self.byte_offset.to_le_bytes());
        b[8..12].copy_from_slice(&self.byte_length.to_le_bytes());
        b[12..16].copy_from_slice(&self.first_meshlet.to_le_bytes());
        b[16..18].copy_from_slice(&self.meshlet_count.to_le_bytes());
        b[18] = self.klod_tier; b[19] = self.codec_mode;
        for i in 0..4 { b[20 + i * 2..22 + i * 2].copy_from_slice(&self.bounds_sphere_f16[i].to_le_bytes()); }
        b[28..32].copy_from_slice(&self.reserved.to_le_bytes());
        b
    }

    pub fn from_le_bytes(b: &[u8]) -> Result<Self, QmshDecodeError> {
        if b.len() < 32 { return Err(QmshDecodeError::TruncatedStream); }
        let e = Self {
            byte_offset: rd_u64(b, 0), byte_length: rd_u32(b, 8), first_meshlet: rd_u32(b, 12),
            meshlet_count: rd_u16(b, 16), klod_tier: b[18], codec_mode: b[19],
            bounds_sphere_f16: [rd_u16(b, 20), rd_u16(b, 22), rd_u16(b, 24), rd_u16(b, 26)],
            reserved: rd_u32(b, 28),
        };
        if e.reserved != 0 { return Err(QmshDecodeError::ReservedBitsNonZero); }
        if e.meshlet_count == 0 || e.meshlet_count > QMSH_V2_MAX_MESHLETS_PER_BLOCK {
            return Err(QmshDecodeError::InvalidMeshletCount(e.meshlet_count));
        }
        if e.codec_mode > CODEC_MODE_QMSH_ZSTD_WIRE { return Err(QmshDecodeError::InvalidCodecMode(e.codec_mode)); }
        if e.klod_tier > 3 { return Err(QmshDecodeError::CountLimitExceeded); }
        Ok(e)
    }
}

impl QmshV2BlockHeader {
    pub fn to_le_bytes(&self) -> [u8; 32] {
        let mut b = [0u8; 32];
        b[0..4].copy_from_slice(&self.magic);
        b[4..6].copy_from_slice(&self.codec_flags.to_le_bytes()); b[6..8].copy_from_slice(&self.vertex_stride.to_le_bytes());
        b[8..10].copy_from_slice(&self.meshlet_count.to_le_bytes()); b[10] = self.window_log2; b[11] = self.reserved;
        b[12..16].copy_from_slice(&self.vertex_count.to_le_bytes()); b[16..20].copy_from_slice(&self.triangle_count.to_le_bytes());
        b[20..24].copy_from_slice(&self.compressed_vertices_len.to_le_bytes()); b[24..28].copy_from_slice(&self.compressed_indices_len.to_le_bytes()); b[28..32].copy_from_slice(&self.uncompressed_crc32c.to_le_bytes());
        b
    }

    pub fn from_le_bytes(b: &[u8]) -> Result<Self, QmshDecodeError> {
        if b.len() < 32 { return Err(QmshDecodeError::TruncatedStream); }
        let hdr = Self {
            magic: [b[0], b[1], b[2], b[3]], codec_flags: rd_u16(b, 4), vertex_stride: rd_u16(b, 6),
            meshlet_count: rd_u16(b, 8), window_log2: b[10], reserved: b[11],
            vertex_count: rd_u32(b, 12), triangle_count: rd_u32(b, 16),
            compressed_vertices_len: rd_u32(b, 20), compressed_indices_len: rd_u32(b, 24),
            uncompressed_crc32c: rd_u32(b, 28),
        };
        let _ = hdr.validate()?;
        Ok(hdr)
    }

    pub fn validate(&self) -> Result<(u8, IndexMode, DeltaMode), QmshDecodeError> {
        if self.magic != MAGIC_QMS2 { return Err(QmshDecodeError::BadMagic); }
        if (self.codec_flags & CODEC_FLAGS_RESERVED_MASK) != 0 || self.reserved != 0 {
            return Err(QmshDecodeError::ReservedBitsNonZero);
        }
        let mode = (self.codec_flags & 0x03) as u8;
        if mode > CODEC_MODE_QMSH_ZSTD_WIRE { return Err(QmshDecodeError::InvalidCodecMode(mode)); }
        let idx_raw = ((self.codec_flags & FLAG_INDEX_MODE_MASK) >> 5) as u8;
        let idx_mode = match idx_raw {
            0 => IndexMode::LocalU8PerMeshlet,
            1 => IndexMode::BlockU16,
            other => return Err(QmshDecodeError::InvalidIndexMode(other)),
        };
        let delta_mode = if (self.codec_flags & FLAG_DELTA_XOR) != 0 {
            DeltaMode::XorByteDelta16
        } else {
            DeltaMode::ZigZagByteDelta16
        };
        let _ = VertexLayout::from_stride(self.vertex_stride)?;
        if self.meshlet_count == 0 || self.meshlet_count > QMSH_V2_MAX_MESHLETS_PER_BLOCK {
            return Err(QmshDecodeError::InvalidMeshletCount(self.meshlet_count));
        }
        if mode == CODEC_MODE_QMSH_ZSTD_WIRE {
            if !(ZSTD_MIN_WINDOW_LOG..=ZSTD_MAX_WINDOW_LOG).contains(&self.window_log2) {
                return Err(QmshDecodeError::WindowLogOutOfRange(self.window_log2));
            }
        } else if self.window_log2 != 0 {
            return Err(QmshDecodeError::WindowLogOutOfRange(self.window_log2));
        }
        if self.vertex_count == 0 || self.vertex_count > QMSH_V2_MAX_BLOCK_VERTS
            || self.triangle_count == 0 || self.triangle_count > QMSH_V2_MAX_BLOCK_TRIS
        {
            return Err(QmshDecodeError::CountLimitExceeded);
        }
        Ok((mode, idx_mode, delta_mode))
    }
}

/// Strips ONLY the outer Zstd layer (`0x02` -> `0x01 QMSH_GPU`) for direct VRAM upload on H2..H6.
pub fn strip_zstd_to_qmsh_gpu(hdr: &QmshV2BlockHeader, zstd_payload: &[u8], zstd_scratch: &mut [u8], out_qmsh_gpu: &mut [u8]) -> Result<usize, QmshDecodeError> {
    let (mode, _, _) = hdr.validate()?;
    if mode != CODEC_MODE_QMSH_ZSTD_WIRE { return Err(QmshDecodeError::InvalidCodecMode(mode)); }
    let need = qmsh_zstd_scratch_needed(hdr.window_log2);
    if zstd_scratch.len() < need { return Err(QmshDecodeError::ScratchTooSmall { need, got: zstd_scratch.len() }); }
    let expected = (usize::from(hdr.meshlet_count) * 8).checked_add(hdr.compressed_vertices_len as usize).and_then(|v| v.checked_add(hdr.compressed_indices_len as usize)).ok_or(QmshDecodeError::CountLimitExceeded)?;
    if out_qmsh_gpu.len() < expected { return Err(QmshDecodeError::OutputTooSmall { need: expected, got: out_qmsh_gpu.len() }); }
    let written = zstd_decompress_bounded(zstd_payload, hdr.window_log2, zstd_scratch, &mut out_qmsh_gpu[..expected])?;
    if written != expected { return Err(QmshDecodeError::PayloadLengthMismatch); }
    Ok(written)
}

/// Full Tier-1 zero-heap decode (`RAW_MMAP`, `QMSH_GPU`, or `QMSH_ZSTD_WIRE` -> unpacked slices).
pub fn decode_qmsh_v2_block(hdr: &QmshV2BlockHeader, payload: &[u8], zstd_scratch: &mut [u8], out_vertices: &mut [u8], out_triangles: &mut [u8]) -> Result<(), QmshDecodeError> {
    let (mode, idx_mode, delta_mode) = hdr.validate()?;
    let stride = usize::from(hdr.vertex_stride);
    let raw_v_len = (hdr.vertex_count as usize).checked_mul(stride).ok_or(QmshDecodeError::CountLimitExceeded)?;
    let raw_i_len = (hdr.triangle_count as usize).checked_mul(idx_mode.bytes_per_triangle()).ok_or(QmshDecodeError::CountLimitExceeded)?;
    if out_vertices.len() < raw_v_len { return Err(QmshDecodeError::OutputTooSmall { need: raw_v_len, got: out_vertices.len() }); }
    if out_triangles.len() < raw_i_len { return Err(QmshDecodeError::OutputTooSmall { need: raw_i_len, got: out_triangles.len() }); }
    let (out_v, out_i) = (&mut out_vertices[..raw_v_len], &mut out_triangles[..raw_i_len]);
    match mode {
        CODEC_MODE_RAW_MMAP => {
            if hdr.compressed_vertices_len as usize != raw_v_len || hdr.compressed_indices_len as usize != raw_i_len { return Err(QmshDecodeError::PayloadLengthMismatch); }
            let total = raw_v_len.checked_add(raw_i_len).ok_or(QmshDecodeError::CountLimitExceeded)?;
            if payload.len() < total { return Err(QmshDecodeError::TruncatedStream); }
            if payload.len() > total { return Err(QmshDecodeError::TrailingBytes); }
            out_v.copy_from_slice(&payload[..raw_v_len]); out_i.copy_from_slice(&payload[raw_v_len..total]);
        }
        CODEC_MODE_QMSH_GPU => decode_gpu_payload(hdr, payload, idx_mode, delta_mode, out_v, out_i)?,
        CODEC_MODE_QMSH_ZSTD_WIRE => {
            let expected = (usize::from(hdr.meshlet_count) * 8).checked_add(hdr.compressed_vertices_len as usize).and_then(|v| v.checked_add(hdr.compressed_indices_len as usize)).ok_or(QmshDecodeError::CountLimitExceeded)?;
            let zstd_need = qmsh_zstd_scratch_needed(hdr.window_log2);
            let need_scratch = zstd_need.checked_add(expected).ok_or(QmshDecodeError::CountLimitExceeded)?;
            if zstd_scratch.len() < need_scratch { return Err(QmshDecodeError::ScratchTooSmall { need: need_scratch, got: zstd_scratch.len() }); }
            let (z_work, gpu_buf) = zstd_scratch.split_at_mut(zstd_need);
            let written = zstd_decompress_bounded(payload, hdr.window_log2, z_work, &mut gpu_buf[..expected])?;
            if written != expected { return Err(QmshDecodeError::PayloadLengthMismatch); }
            decode_gpu_payload(hdr, &gpu_buf[..expected], idx_mode, delta_mode, out_v, out_i)?;
        }
        other => return Err(QmshDecodeError::InvalidCodecMode(other)),
    }
    if !crc32c_update(crc32c_update(0xFFFF_FFFF, out_v), out_i) != hdr.uncompressed_crc32c { return Err(QmshDecodeError::PayloadCrcMismatch); }
    Ok(())
}

fn decode_gpu_payload(hdr: &QmshV2BlockHeader, payload: &[u8], idx_mode: IndexMode, delta_mode: DeltaMode, out_v: &mut [u8], out_i: &mut [u8]) -> Result<(), QmshDecodeError> {
    let (m, v_len, i_len) = (usize::from(hdr.meshlet_count), hdr.compressed_vertices_len as usize, hdr.compressed_indices_len as usize);
    let table_len = m * 8;
    let total = table_len.checked_add(v_len).and_then(|v| v.checked_add(i_len)).ok_or(QmshDecodeError::CountLimitExceeded)?;
    if payload.len() < total { return Err(QmshDecodeError::TruncatedStream); }
    if payload.len() > total { return Err(QmshDecodeError::TrailingBytes); }
    let (mut prev_vo, mut prev_io) = (0u32, 0u32);
    for mi in 0..m {
        let (vo, io) = (rd_u32(payload, mi * 4), rd_u32(payload, m * 4 + mi * 4));
        if (mi == 0 && (vo != 0 || io != 0))
            || vo < prev_vo || io < prev_io
            || (mi >= 1 && vo == prev_vo && io == prev_io)
            || vo as usize > v_len || io as usize > i_len
        { return Err(QmshDecodeError::PayloadLengthMismatch); }
        prev_vo = vo; prev_io = io;
    }
    let v_used = decode_vertex_groups(&payload[table_len..table_len + v_len], hdr.vertex_count, usize::from(hdr.vertex_stride), delta_mode, out_v)?;
    if v_used != v_len { return Err(QmshDecodeError::TrailingBytes); }
    apply_post_filters(out_v, usize::from(hdr.vertex_stride), hdr.codec_flags, false);
    let i_used = decode_triangles(&payload[table_len + v_len..total], hdr.triangle_count, hdr.vertex_count, idx_mode, out_i)?;
    if i_used != i_len { return Err(QmshDecodeError::TrailingBytes); }
    Ok(())
}

/// Encodes one `QMSH v2` block (`RAW_MMAP`, `QMSH_GPU`, or `QMSH_ZSTD_WIRE`) into `out`.
#[allow(clippy::too_many_arguments)]
pub fn encode_qmsh_v2_block(vertices: &[u8], triangles: &[u8], vertex_count: u32, triangle_count: u32, layout: VertexLayout, meshlet_count: u16, codec_mode: u8, window_log2: u8, post_filters: u16, index_mode: IndexMode, delta_mode: DeltaMode, scratch: &mut [u8], out_payload: &mut [u8]) -> Result<(QmshV2BlockHeader, usize), QmshDecodeError> {
    let stride = layout.stride_bytes();
    let raw_v_len = (vertex_count as usize).checked_mul(stride).ok_or(QmshDecodeError::CountLimitExceeded)?;
    let raw_i_len = (triangle_count as usize).checked_mul(index_mode.bytes_per_triangle()).ok_or(QmshDecodeError::CountLimitExceeded)?;
    if vertices.len() != raw_v_len || triangles.len() != raw_i_len { return Err(QmshDecodeError::PayloadLengthMismatch); }
    let flags = pack_codec_flags(codec_mode, post_filters, index_mode, delta_mode);
    let wlog = if codec_mode == CODEC_MODE_QMSH_ZSTD_WIRE { window_log2 } else { 0 };
    let mut hdr = QmshV2BlockHeader {
        magic: MAGIC_QMS2, codec_flags: flags, vertex_stride: stride as u16, meshlet_count, window_log2: wlog, reserved: 0,
        vertex_count, triangle_count, compressed_vertices_len: raw_v_len as u32, compressed_indices_len: raw_i_len as u32,
        uncompressed_crc32c: !crc32c_update(crc32c_update(0xFFFF_FFFF, vertices), triangles),
    };
    let _ = hdr.validate()?;
    if codec_mode == CODEC_MODE_RAW_MMAP {
        let total = raw_v_len + raw_i_len;
        if out_payload.len() < total { return Err(QmshDecodeError::OutputTooSmall { need: total, got: out_payload.len() }); }
        out_payload[..raw_v_len].copy_from_slice(vertices); out_payload[raw_v_len..total].copy_from_slice(triangles);
        return Ok((hdr, total));
    }
    // Single-stream encode emits one shared vertex/index stream; multi-meshlet mini-tables require per-meshlet partitioning.
    if meshlet_count > 1 { return Err(QmshDecodeError::InvalidMeshletCount(meshlet_count)); }
    let table_len = usize::from(meshlet_count) * 8;
    if scratch.len() < raw_v_len { return Err(QmshDecodeError::ScratchTooSmall { need: raw_v_len, got: scratch.len() }); }
    let (filt_buf, rest) = scratch.split_at_mut(raw_v_len);
    filt_buf.copy_from_slice(vertices);
    apply_post_filters(filt_buf, stride, flags, true);
    if codec_mode == CODEC_MODE_QMSH_GPU {
        if out_payload.len() < table_len { return Err(QmshDecodeError::OutputTooSmall { need: table_len, got: out_payload.len() }); }
        out_payload[..table_len].fill(0);
        let v_len = encode_vertex_groups(filt_buf, vertex_count, stride, delta_mode, &mut out_payload[table_len..])?;
        let i_len = encode_triangles(triangles, triangle_count, vertex_count, index_mode, &mut out_payload[table_len + v_len..])?;
        hdr.compressed_vertices_len = v_len as u32; hdr.compressed_indices_len = i_len as u32;
        return Ok((hdr, table_len + v_len + i_len));
    }
    let z_need = qmsh_zstd_scratch_needed(wlog);
    if rest.len() < z_need + table_len + 16 { return Err(QmshDecodeError::ScratchTooSmall { need: raw_v_len + z_need + table_len + 16, got: scratch.len() }); }
    let (z_work, gpu_buf) = rest.split_at_mut(z_need);
    gpu_buf[..table_len].fill(0);
    let v_len = encode_vertex_groups(filt_buf, vertex_count, stride, delta_mode, &mut gpu_buf[table_len..])?;
    let i_len = encode_triangles(triangles, triangle_count, vertex_count, index_mode, &mut gpu_buf[table_len + v_len..])?;
    hdr.compressed_vertices_len = v_len as u32; hdr.compressed_indices_len = i_len as u32;
    let z_len = zstd_compress_bounded(&gpu_buf[..table_len + v_len + i_len], wlog, z_work, out_payload)?;
    Ok((hdr, z_len))
}

/// Encodes a complete `QMSH v2` section (64 B header + 32 B dir table + aligned blocks).
pub fn encode_qmsh_v2_section(
    mut sec_hdr: QmshV2SectionHeader,
    blocks: &[(QmshV2BlockHeader, QmshV2BlockDirEntry, &[u8])],
    out: &mut [u8],
) -> Result<usize, QmshDecodeError> {
    sec_hdr.block_count = blocks.len() as u32;
    sec_hdr.validate()?;
    let align = 1usize << sec_hdr.block_alignment_shift;
    let dir_off = QMSH_V2_SECTION_HEADER_SIZE;
    let dir_len = blocks.len() * QMSH_V2_BLOCK_DIR_ENTRY_SIZE;
    let mut cursor = (dir_off + dir_len + align - 1) & !(align - 1);
    if out.len() < cursor { return Err(QmshDecodeError::OutputTooSmall { need: cursor, got: out.len() }); }
    out[..cursor].fill(0);

    for (idx, (bhdr, mut dir, payload)) in blocks.iter().copied().enumerate() {
        let block_total = QMSH_V2_BLOCK_HEADER_SIZE.checked_add(payload.len()).ok_or(QmshDecodeError::CountLimitExceeded)?;
        let end = cursor.checked_add(block_total).ok_or(QmshDecodeError::CountLimitExceeded)?;
        if end > out.len() { return Err(QmshDecodeError::OutputTooSmall { need: end, got: out.len() }); }
        let next = end.checked_add(align - 1).ok_or(QmshDecodeError::CountLimitExceeded)? & !(align - 1);
        if next > out.len() { return Err(QmshDecodeError::OutputTooSmall { need: next, got: out.len() }); }
        dir.byte_offset = cursor as u64;
        dir.byte_length = block_total as u32;
        out[dir_off + idx * 32..dir_off + idx * 32 + 32].copy_from_slice(&dir.to_le_bytes());
        out[cursor..cursor + 32].copy_from_slice(&bhdr.to_le_bytes());
        out[cursor + 32..end].copy_from_slice(payload);
        out[end..next].fill(0);
        cursor = next;
    }
    sec_hdr.directory_crc32c = crc32c(&out[dir_off..dir_off + dir_len]);
    out[0..64].copy_from_slice(&sec_hdr.to_le_bytes());
    Ok(cursor)
}

/// Validates and decodes a single block selected via HTTP `206` Byte-Range directory lookup.
pub fn decode_qmsh_v2_block_range(
    sec_hdr: &QmshV2SectionHeader,
    dir_entry: &QmshV2BlockDirEntry,
    block_bytes: &[u8],
    zstd_scratch: &mut [u8],
    out_vertices: &mut [u8],
    out_triangles: &mut [u8],
) -> Result<QmshV2BlockHeader, QmshDecodeError> {
    sec_hdr.validate()?;
    let align_mask = (1u64 << sec_hdr.block_alignment_shift) - 1;
    if (dir_entry.byte_offset & align_mask) != 0 || dir_entry.reserved != 0 {
        return Err(QmshDecodeError::PayloadLengthMismatch);
    }
    if dir_entry.klod_tier > 3 {
        return Err(QmshDecodeError::CountLimitExceeded);
    }
    if block_bytes.len() < dir_entry.byte_length as usize || block_bytes.len() < 32 {
        return Err(QmshDecodeError::TruncatedStream);
    }
    let bhdr = QmshV2BlockHeader::from_le_bytes(&block_bytes[..32])?;
    if bhdr.meshlet_count != dir_entry.meshlet_count || (bhdr.codec_flags & 0x03) as u8 != dir_entry.codec_mode {
        return Err(QmshDecodeError::PayloadLengthMismatch);
    }
    let payload = &block_bytes[32..dir_entry.byte_length as usize];
    decode_qmsh_v2_block(&bhdr, payload, zstd_scratch, out_vertices, out_triangles)?;
    Ok(bhdr)
}

/// Parses and validates a section header + directory CRC-32C without touching block payloads.
pub fn parse_qmsh_v2_directory(section_bytes: &[u8]) -> Result<(QmshV2SectionHeader, &[u8]), QmshDecodeError> {
    let hdr = QmshV2SectionHeader::from_le_bytes(section_bytes)?;
    let dir_len = (hdr.block_count as usize).checked_mul(QMSH_V2_BLOCK_DIR_ENTRY_SIZE).ok_or(QmshDecodeError::CountLimitExceeded)?;
    let dir_end = QMSH_V2_SECTION_HEADER_SIZE.checked_add(dir_len).ok_or(QmshDecodeError::CountLimitExceeded)?;
    let dir_bytes = section_bytes.get(QMSH_V2_SECTION_HEADER_SIZE..dir_end).ok_or(QmshDecodeError::TruncatedStream)?;
    if crc32c(dir_bytes) != hdr.directory_crc32c {
        return Err(QmshDecodeError::DirectoryCrcMismatch);
    }
    Ok((hdr, dir_bytes))
}
