// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! `QMSH v2` 16-lane SIMD Hillis-Steele byte-delta vertex codec and attribute
//! post-filters (`PostFilterOct`, `PostFilterQuat`, `PostFilterExp`).
//!
//! Zero heap allocation; `#![no_std]` (`core`-only) compatible.

use super::QmshDecodeError;

/// Canonical GPU-resident quantized vertex layouts (spec §4).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VertexLayout {
    Compact16B = 0,
    Standard24B = 1,
    Skinned32B = 2,
}

impl VertexLayout {
    #[inline] pub const fn from_u8(raw: u8) -> Result<Self, QmshDecodeError> {
        match raw { 0 => Ok(Self::Compact16B), 1 => Ok(Self::Standard24B), 2 => Ok(Self::Skinned32B), other => Err(QmshDecodeError::InvalidVertexLayout(other)) }
    }
    #[inline] pub const fn stride_bytes(self) -> usize {
        match self { Self::Compact16B => 16, Self::Standard24B => 24, Self::Skinned32B => 32 }
    }
    #[inline] pub const fn from_stride(stride: u16) -> Result<Self, QmshDecodeError> {
        match stride { 16 => Ok(Self::Compact16B), 24 => Ok(Self::Standard24B), 32 => Ok(Self::Skinned32B), other => Err(QmshDecodeError::InvalidVertexStride(other)) }
    }
}

/// Byte-delta residual mode (`codec_flags[7]`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeltaMode {
    ZigZagByteDelta16 = 0,
    XorByteDelta16 = 1,
}

#[inline]
pub const fn zigzag_encode_i8(d: i8) -> u8 {
    ((d << 1) ^ (d >> 7)) as u8
}

#[inline]
pub const fn zigzag_decode_u8(u: u8) -> u8 {
    (u >> 1) ^ 0u8.wrapping_sub(u & 1)
}

/// Branchless 4-step Hillis-Steele 16-lane prefix sum (mod 256 per byte).
/// Bit-identical across scalar Rust, wasm32 simd128, AVX2, NEON, and WGSL `@compute`.
#[inline]
pub fn hillis_steele_prefix_sum_u8(mut x: [u8; 16], seed: u8) -> [u8; 16] {
    let mut t = x;
    let mut d = 1usize;
    while d < 16 {
        let mut i = d;
        while i < 16 { t[i] = x[i].wrapping_add(x[i - d]); i += 1; }
        x = t;
        d <<= 1;
    }
    let mut i = 0;
    while i < 16 { x[i] = x[i].wrapping_add(seed); i += 1; }
    x
}

/// Branchless 4-step Hillis-Steele 16-lane prefix XOR.
#[inline]
pub fn hillis_steele_prefix_xor_u8(mut x: [u8; 16], seed: u8) -> [u8; 16] {
    let mut t = x;
    let mut d = 1usize;
    while d < 16 {
        let mut i = d;
        while i < 16 { t[i] = x[i] ^ x[i - d]; i += 1; }
        x = t;
        d <<= 1;
    }
    let mut i = 0;
    while i < 16 { x[i] ^= seed; i += 1; }
    x
}

#[inline]
fn width_code_for_residuals(res: &[u8; 16]) -> u8 {
    let mut max_val = 0u8;
    let mut i = 0;
    while i < 16 {
        if res[i] > max_val {
            max_val = res[i];
        }
        i += 1;
    }
    if max_val == 0 {
        0b00
    } else if max_val <= 0x03 {
        0b01
    } else if max_val <= 0x0F {
        0b10
    } else {
        0b11
    }
}

/// Encodes `vertex_count` vertices of `stride` (16, 24, or 32 bytes) into transposed
/// 16-lane SIMD delta groups inside `out`. Returns exact bytes written.
pub fn encode_vertex_groups(
    vertices: &[u8],
    vertex_count: u32,
    stride: usize,
    delta_mode: DeltaMode,
    out: &mut [u8],
) -> Result<usize, QmshDecodeError> {
    let vcount = vertex_count as usize;
    let expected = vcount
        .checked_mul(stride)
        .ok_or(QmshDecodeError::CountLimitExceeded)?;
    if vertices.len() != expected {
        return Err(QmshDecodeError::PayloadLengthMismatch);
    }
    if stride != 16 && stride != 24 && stride != 32 {
        return Err(QmshDecodeError::InvalidVertexStride(stride as u16));
    }

    let hdr_bytes = stride / 4;
    let mut seeds = [0u8; 32];
    let mut pos = 0usize;
    let mut base = 0usize;

    while base < vcount {
        let lanes = (vcount - base).min(16);
        if pos + hdr_bytes > out.len() {
            return Err(QmshDecodeError::OutputTooSmall {
                need: pos + hdr_bytes,
                got: out.len(),
            });
        }
        let hdr_start = pos;
        for b in &mut out[hdr_start..hdr_start + hdr_bytes] {
            *b = 0;
        }
        pos += hdr_bytes;

        for k in 0..stride {
            let mut res = [0u8; 16];
            let mut prev = seeds[k];
            for lane in 0..lanes {
                let cur = vertices[(base + lane) * stride + k];
                res[lane] = match delta_mode {
                    DeltaMode::ZigZagByteDelta16 => zigzag_encode_i8(cur.wrapping_sub(prev) as i8),
                    DeltaMode::XorByteDelta16 => cur ^ prev,
                };
                prev = cur;
            }
            seeds[k] = prev;
            let code = width_code_for_residuals(&res);
            out[hdr_start + (k >> 2)] |= code << ((k & 3) * 2);

            match code {
                0b00 => {}
                0b01 => {
                    if pos + 4 > out.len() { return Err(QmshDecodeError::OutputTooSmall { need: pos + 4, got: out.len() }); }
                    for bi in 0..4 {
                        let i = bi * 4;
                        out[pos + bi] = (res[i] & 3) | ((res[i + 1] & 3) << 2) | ((res[i + 2] & 3) << 4) | ((res[i + 3] & 3) << 6);
                    }
                    pos += 4;
                }
                0b10 => {
                    if pos + 8 > out.len() { return Err(QmshDecodeError::OutputTooSmall { need: pos + 8, got: out.len() }); }
                    for bi in 0..8 { out[pos + bi] = (res[bi * 2] & 0x0F) | ((res[bi * 2 + 1] & 0x0F) << 4); }
                    pos += 8;
                }
                _ => {
                    if pos + 16 > out.len() { return Err(QmshDecodeError::OutputTooSmall { need: pos + 16, got: out.len() }); }
                    out[pos..pos + 16].copy_from_slice(&res);
                    pos += 16;
                }
            }
        }
        base += lanes;
    }
    Ok(pos)
}

/// Decodes `vertex_count` vertices from `src` into `out_vertices`.
/// Returns exact bytes consumed from `src`.
pub fn decode_vertex_groups(
    src: &[u8],
    vertex_count: u32,
    stride: usize,
    delta_mode: DeltaMode,
    out_vertices: &mut [u8],
) -> Result<usize, QmshDecodeError> {
    let vcount = vertex_count as usize;
    let expected = vcount
        .checked_mul(stride)
        .ok_or(QmshDecodeError::CountLimitExceeded)?;
    if out_vertices.len() < expected {
        return Err(QmshDecodeError::OutputTooSmall {
            need: expected,
            got: out_vertices.len(),
        });
    }
    if stride != 16 && stride != 24 && stride != 32 {
        return Err(QmshDecodeError::InvalidVertexStride(stride as u16));
    }

    let hdr_bytes = stride / 4;
    let mut seeds = [0u8; 32];
    let mut pos = 0usize;
    let mut base = 0usize;

    while base < vcount {
        let lanes = (vcount - base).min(16);
        let hdr_end = pos
            .checked_add(hdr_bytes)
            .ok_or(QmshDecodeError::TruncatedStream)?;
        if hdr_end > src.len() {
            return Err(QmshDecodeError::TruncatedStream);
        }
        let hdr_slice = &src[pos..hdr_end];
        pos = hdr_end;

        for k in 0..stride {
            let code = (hdr_slice[k >> 2] >> ((k & 3) * 2)) & 0x03;
            let mut raw = [0u8; 16];
            match code {
                0b00 => {}
                0b01 => {
                    if pos + 4 > src.len() { return Err(QmshDecodeError::TruncatedStream); }
                    for bi in 0..4 {
                        let byte = src[pos + bi];
                        for j in 0..4 { raw[bi * 4 + j] = (byte >> (j * 2)) & 3; }
                    }
                    pos += 4;
                }
                0b10 => {
                    if pos + 8 > src.len() { return Err(QmshDecodeError::TruncatedStream); }
                    for bi in 0..8 {
                        let byte = src[pos + bi];
                        raw[bi * 2] = byte & 0x0F; raw[bi * 2 + 1] = (byte >> 4) & 0x0F;
                    }
                    pos += 8;
                }
                _ => {
                    if pos + 16 > src.len() { return Err(QmshDecodeError::TruncatedStream); }
                    raw.copy_from_slice(&src[pos..pos + 16]);
                    pos += 16;
                }
            }

            let decoded = match delta_mode {
                DeltaMode::ZigZagByteDelta16 => {
                    let mut deltas = [0u8; 16];
                    for i in 0..16 {
                        deltas[i] = zigzag_decode_u8(raw[i]);
                    }
                    hillis_steele_prefix_sum_u8(deltas, seeds[k])
                }
                DeltaMode::XorByteDelta16 => hillis_steele_prefix_xor_u8(raw, seeds[k]),
            };
            seeds[k] = decoded[15];
            for lane in 0..lanes {
                out_vertices[(base + lane) * stride + k] = decoded[lane];
            }
        }
        base += lanes;
    }
    Ok(pos)
}

/// Octahedral unit-normal encoder matching spec §4.4 / §5.4 (`SNORM8x2`).
pub fn oct_encode_snorm8x2(n: [f32; 3]) -> [i8; 2] {
    let inv = 1.0 / (n[0].abs() + n[1].abs() + n[2].abs()).max(1.0e-12);
    let mut x = n[0] * inv;
    let mut y = n[1] * inv;
    if n[2] < 0.0 {
        let ox = (1.0 - y.abs()) * if x >= 0.0 { 1.0 } else { -1.0 };
        let oy = (1.0 - x.abs()) * if y >= 0.0 { 1.0 } else { -1.0 };
        x = ox;
        y = oy;
    }
    [(x.clamp(-1.0, 1.0) * 127.0) as i8, (y.clamp(-1.0, 1.0) * 127.0) as i8]
}

/// Octahedral unit-normal decoder matching WGSL `qmsh_unpack_oct_normal`.
pub fn oct_decode_snorm8x2(enc: [i8; 2]) -> [f32; 3] {
    let ex = (enc[0] as f32 / 127.0).clamp(-1.0, 1.0);
    let ey = (enc[1] as f32 / 127.0).clamp(-1.0, 1.0);
    oct_decode_f32(ex, ey)
}

/// Octahedral unit-normal encoder (`SNORM16x2`).
pub fn oct_encode_snorm16x2(n: [f32; 3]) -> [i16; 2] {
    let inv = 1.0 / (n[0].abs() + n[1].abs() + n[2].abs()).max(1.0e-12);
    let mut x = n[0] * inv;
    let mut y = n[1] * inv;
    if n[2] < 0.0 {
        let ox = (1.0 - y.abs()) * if x >= 0.0 { 1.0 } else { -1.0 };
        let oy = (1.0 - x.abs()) * if y >= 0.0 { 1.0 } else { -1.0 };
        x = ox;
        y = oy;
    }
    [(x.clamp(-1.0, 1.0) * 32767.0) as i16, (y.clamp(-1.0, 1.0) * 32767.0) as i16]
}

/// Octahedral unit-normal decoder (`SNORM16x2`).
pub fn oct_decode_snorm16x2(enc: [i16; 2]) -> [f32; 3] {
    let ex = (enc[0] as f32 / 32767.0).clamp(-1.0, 1.0);
    let ey = (enc[1] as f32 / 32767.0).clamp(-1.0, 1.0);
    oct_decode_f32(ex, ey)
}

#[inline]
fn oct_decode_f32(ex: f32, ey: f32) -> [f32; 3] {
    let mut nx = ex;
    let mut ny = ey;
    let nz = 1.0 - ex.abs() - ey.abs();
    let t = (-nz).max(0.0);
    nx += if nx >= 0.0 { -t } else { t };
    ny += if ny >= 0.0 { -t } else { t };
    let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt().max(1.0e-12);
    [nx * inv, ny * inv, nz * inv]
}

/// Smallest-3 quaternion packing (2-bit largest index + 3x SNORM10 in `u32`).
pub fn pack_smallest3_quat(mut q: [f32; 4]) -> u32 {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt().max(1.0e-12);
    for v in &mut q {
        *v /= len;
    }
    let mut max_i = 0usize;
    let mut max_abs = q[0].abs();
    for i in 1..4 {
        if q[i].abs() > max_abs {
            max_abs = q[i].abs();
            max_i = i;
        }
    }
    if q[max_i] < 0.0 {
        for v in &mut q {
            *v = -*v;
        }
    }
    const SCALE: f32 = 511.0 * core::f32::consts::SQRT_2;
    let mut packed = (max_i as u32) << 30;
    let mut shift = 0u32;
    for i in 0..4 {
        if i == max_i {
            continue;
        }
        let s = (q[i] * SCALE).clamp(-511.0, 511.0) as i32;
        packed |= ((s & 0x3FF) as u32) << shift;
        shift += 10;
    }
    packed
}

/// Smallest-3 quaternion unpacking.
pub fn unpack_smallest3_quat(packed: u32) -> [f32; 4] {
    const INV_SCALE: f32 = core::f32::consts::FRAC_1_SQRT_2 / 511.0;
    let max_i = (packed >> 30) as usize;
    let mut q = [0.0f32; 4];
    let mut sum_sq = 0.0f32;
    let mut shift = 0u32;
    for i in 0..4 {
        if i == max_i {
            continue;
        }
        let raw = ((packed >> shift) & 0x3FF) as i32;
        let signed = (raw << 22) >> 22;
        let v = signed as f32 * INV_SCALE;
        q[i] = v;
        sum_sq += v * v;
        shift += 10;
    }
    q[max_i] = (1.0 - sum_sq).max(0.0).sqrt();
    q
}

/// Shared-exponent RGB9E5-style spectral vector packing (`[m0, m1, m2, exp]`).
pub fn pack_shared_exp_rgb(c: [f32; 3]) -> [u8; 4] {
    let m = c[0].max(c[1]).max(c[2]).max(0.0);
    if m < 1.0e-12 {
        return [0; 4];
    }
    let exp = (m.log2().floor() as i32 + 128).clamp(0, 255);
    let scale = 255.0 * 2.0f32.powi(-(exp - 128) - 1);
    [
        (c[0].max(0.0) * scale).round().clamp(0.0, 255.0) as u8,
        (c[1].max(0.0) * scale).round().clamp(0.0, 255.0) as u8,
        (c[2].max(0.0) * scale).round().clamp(0.0, 255.0) as u8,
        exp as u8,
    ]
}

/// Shared-exponent spectral vector unpacking.
pub fn unpack_shared_exp_rgb(p: [u8; 4]) -> [f32; 3] {
    if p[0] == 0 && p[1] == 0 && p[2] == 0 && p[3] == 0 {
        return [0.0; 3];
    }
    let scale = 2.0f32.powi(p[3] as i32 - 128 + 1) / 255.0;
    [p[0] as f32 * scale, p[1] as f32 * scale, p[2] as f32 * scale]
}

/// Lossless bijective attribute post-filters applied before SIMD delta encode (`forward = true`)
/// and inverted after SIMD delta decode (`forward = false`).
pub fn apply_post_filters(verts: &mut [u8], stride: usize, codec_flags: u16, forward: bool) {
    let oct = (codec_flags & super::FLAG_POST_FILTER_OCT) != 0;
    let quat = (codec_flags & super::FLAG_POST_FILTER_QUAT) != 0;
    let exp = (codec_flags & super::FLAG_POST_FILTER_EXP) != 0;
    if !oct && !quat && !exp {
        return;
    }
    for v in verts.chunks_exact_mut(stride) {
        if oct {
            if stride == 16 {
                let (x, y) = (v[6], v[7]);
                v[7] = if forward { y.wrapping_sub(x) } else { y.wrapping_add(x) };
            } else {
                let x = i16::from_le_bytes([v[8], v[9]]);
                let y = i16::from_le_bytes([v[10], v[11]]);
                let ny = if forward { y.wrapping_sub(x) } else { y.wrapping_add(x) };
                v[10..12].copy_from_slice(&ny.to_le_bytes());
            }
        }
        if quat {
            let off = if stride == 16 { 12 } else { 6 };
            v[off] = if forward { v[off].wrapping_sub(v[off + 1]) } else { v[off].wrapping_add(v[off + 1]) };
        }
        if exp && stride >= 24 {
            let (r, g, b) = (v[20], v[21], v[22]);
            if forward {
                v[20] = r.wrapping_sub(g);
                v[22] = b.wrapping_sub(g);
            } else {
                v[20] = r.wrapping_add(g);
                v[22] = b.wrapping_add(g);
            }
        } else if exp && stride == 16 {
            let (a, b) = (v[14], v[15]);
            v[15] = if forward { b.wrapping_sub(a) } else { b.wrapping_add(a) };
        }
    }
}
