// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! GPU-resident quantized vertex streams (`Compact16B`, `Standard24B`, `Skinned32B`)
//! with 4 spare NPR hint bits (`ink_crease`, `outline_suppress`) per Decision #8.

use bytemuck::{Pod, Zeroable};

/// Baseline uncompressed static vertex stride (pos + normal + tangent4 + uv + color + pad).
pub const UNCOMPRESSED_VERTEX_BASELINE_BYTES: usize = 72;
/// Baseline uncompressed skinned vertex stride (72 B static + 16 B weights + 8 B joints).
pub const SKINNED_UNCOMPRESSED_BASELINE_BYTES: usize = 96;

/// Low 2 bits of `flags_and_npr`: `ink_crease` hint in `0..=3` (invisible to PBR).
pub const NPR_INK_CREASE_MASK: u16 = 0b0000_0000_0000_0011;
/// Bit shift for `outline_suppress` inside `flags_and_npr`.
pub const NPR_OUTLINE_SUPPRESS_SHIFT: u32 = 2;
/// Bits 2..=3 of `flags_and_npr`: `outline_suppress` hint in `0..=3` (invisible to PBR).
pub const NPR_OUTLINE_SUPPRESS_MASK: u16 = 0b0000_0000_0000_1100;
/// All 4 spare NPR hint bits (Decision #8).
pub const NPR_HINT_BITS_MASK: u16 = NPR_INK_CREASE_MASK | NPR_OUTLINE_SUPPRESS_MASK;
/// PBR/geometry flag bits (`4..=15`), strictly disjoint from NPR bits.
pub const PBR_FLAGS_MASK: u16 = !NPR_HINT_BITS_MASK;

pub const FLAG_TANGENT_SIGN_NEG: u16 = 1 << 4;
pub const FLAG_HARD_CREASE: u16 = 1 << 5;
pub const FLAG_TWO_SIDED_HINT: u16 = 1 << 6;

const UNORM16_MAX_F32: f32 = 65_535.0;
const INV_UNORM16_MAX_F32: f32 = 1.0 / 65_535.0;
const SNORM16_MAX_F32: f32 = 32_767.0;
const INV_SNORM16_MAX_F32: f32 = 1.0 / 32_767.0;
const SNORM8_MAX_F32: f32 = 127.0;
const INV_SNORM8_MAX_F32: f32 = 1.0 / 127.0;
const PI_F32: f32 = core::f32::consts::PI;

/// 16-byte compact static vertex for distant/dense geometry (`4.5x` vs 72 B).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct CompactVertex16B {
    pub pos_unorm16: [u16; 3],
    pub flags_and_npr: u16,
    pub normal_oct_snorm8: [i8; 2],
    pub tangent_angle_snorm8: i8,
    pub lod_dither_group: u8,
    pub uv0_unorm16: [u16; 2],
}

/// 24-byte standard static vertex for hero/mid-range geometry (`3.0x` vs 72 B).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct StandardVertex24B {
    pub pos_unorm16: [u16; 3],
    pub flags_and_npr: u16,
    pub normal_oct_snorm16: [i16; 2],
    pub tangent_oct_snorm8: [i8; 2],
    pub reserved_u16: u16,
    pub uv0_unorm16: [u16; 2],
    pub color_unorm8: [u8; 4],
}

/// 32-byte skinned vertex matching `StandardVertex24B` layout in bytes `0..24`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct SkinnedVertex32B {
    pub pos_unorm16: [u16; 3],
    pub flags_and_npr: u16,
    pub normal_oct_snorm16: [i16; 2],
    pub tangent_oct_snorm8: [i8; 2],
    pub reserved_u16: u16,
    pub uv0_unorm16: [u16; 2],
    pub color_unorm8: [u8; 4],
    pub joints_u8: [u8; 4],
    pub weights_unorm8: [u8; 4],
}

/// 32-byte uniform block matching WGSL `VertexAabbUniform` for single-`fma` VS dequantization.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct QuantizedVertexAabbParams {
    pub aabb_min_pad: [f32; 4],
    pub aabb_extent_pad: [f32; 4],
}

impl QuantizedVertexAabbParams {
    /// Builds uniform bounds from local-space AABB min/max, clamping negative/non-finite extents to `0.0`.
    #[inline]
    pub fn from_bounds(aabb_min: [f32; 3], aabb_max: [f32; 3]) -> Self {
        let mut mn = [0.0f32; 3];
        let mut ext = [0.0f32; 3];
        for i in 0..3 {
            let lo = if aabb_min[i].is_finite() { aabb_min[i] } else { 0.0 };
            let hi = if aabb_max[i].is_finite() { aabb_max[i] } else { lo };
            mn[i] = lo;
            ext[i] = (hi - lo).max(0.0);
        }
        Self { aabb_min_pad: [mn[0], mn[1], mn[2], 0.0], aabb_extent_pad: [ext[0], ext[1], ext[2], 0.0] }
    }

    #[inline]
    pub const fn aabb_min(&self) -> [f32; 3] {
        [self.aabb_min_pad[0], self.aabb_min_pad[1], self.aabb_min_pad[2]]
    }

    #[inline]
    pub const fn aabb_extent(&self) -> [f32; 3] {
        [self.aabb_extent_pad[0], self.aabb_extent_pad[1], self.aabb_extent_pad[2]]
    }
}

/// Supported quantized GPU vertex stream formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QuantizedVertexFormat { Compact16B, Standard24B, Skinned32B }

impl QuantizedVertexFormat {
    #[inline]
    pub const fn stride_bytes(self) -> usize {
        match self { Self::Compact16B => 16, Self::Standard24B => 24, Self::Skinned32B => 32 }
    }
}

/// VRAM footprint comparison between quantized streams and an uncompressed baseline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VertexSavingsStats {
    pub vertex_count: u64,
    pub format: QuantizedVertexFormat,
    pub uncompressed_bytes: u64,
    pub quantized_bytes: u64,
    pub bytes_saved: u64,
    pub compression_ratio: f32,
    pub reduction_fraction: f32,
}

const _: () = assert!(core::mem::size_of::<CompactVertex16B>() == 16);
const _: () = assert!(core::mem::size_of::<StandardVertex24B>() == 24);
const _: () = assert!(core::mem::size_of::<SkinnedVertex32B>() == 32);
const _: () = assert!(core::mem::size_of::<QuantizedVertexAabbParams>() == 32);
const _: () = assert!(UNCOMPRESSED_VERTEX_BASELINE_BYTES / CompactVertex16B::STRIDE_BYTES >= 4);
const _: () = assert!(UNCOMPRESSED_VERTEX_BASELINE_BYTES / StandardVertex24B::STRIDE_BYTES >= 3);

impl CompactVertex16B { pub const STRIDE_BYTES: usize = 16; }
impl StandardVertex24B { pub const STRIDE_BYTES: usize = 24; }
impl SkinnedVertex32B {
    pub const STRIDE_BYTES: usize = 32;

    /// Returns the matching 24-byte static vertex prefix.
    #[inline]
    pub const fn as_standard(&self) -> StandardVertex24B {
        StandardVertex24B {
            pos_unorm16: self.pos_unorm16, flags_and_npr: self.flags_and_npr,
            normal_oct_snorm16: self.normal_oct_snorm16, tangent_oct_snorm8: self.tangent_oct_snorm8,
            reserved_u16: self.reserved_u16, uv0_unorm16: self.uv0_unorm16, color_unorm8: self.color_unorm8,
        }
    }
}

/// Computes VRAM savings vs the 72-byte uncompressed static baseline.
#[inline]
pub fn vram_savings_report(vertex_count: u64, format: QuantizedVertexFormat) -> VertexSavingsStats {
    vram_savings_report_against_baseline(vertex_count, format, UNCOMPRESSED_VERTEX_BASELINE_BYTES)
}

/// Computes VRAM savings vs an explicit uncompressed vertex stride in bytes.
pub fn vram_savings_report_against_baseline(
    vertex_count: u64,
    format: QuantizedVertexFormat,
    baseline_bytes: usize,
) -> VertexSavingsStats {
    let uncompressed_bytes = vertex_count.saturating_mul(baseline_bytes as u64);
    let quantized_bytes = vertex_count.saturating_mul(format.stride_bytes() as u64);
    let bytes_saved = uncompressed_bytes.saturating_sub(quantized_bytes);
    let compression_ratio = if quantized_bytes > 0 {
        uncompressed_bytes as f32 / quantized_bytes as f32
    } else {
        baseline_bytes as f32 / format.stride_bytes() as f32
    };
    let reduction_fraction = if uncompressed_bytes > 0 {
        bytes_saved as f32 / uncompressed_bytes as f32
    } else {
        1.0 - (format.stride_bytes() as f32 / baseline_bytes.max(1) as f32)
    };
    VertexSavingsStats {
        vertex_count, format, uncompressed_bytes, quantized_bytes,
        bytes_saved, compression_ratio, reduction_fraction,
    }
}

#[inline]
fn sign_not_zero(v: f32) -> f32 { if v >= 0.0 { 1.0 } else { -1.0 } }

/// Quantizes a local-space position into `[0..=65535]` relative to `[aabb_min, aabb_max]`.
#[inline]
pub fn quantize_pos_unorm16(p: [f32; 3], aabb_min: [f32; 3], aabb_max: [f32; 3]) -> [u16; 3] {
    let mut out = [0u16; 3];
    for i in 0..3 {
        let extent = aabb_max[i] - aabb_min[i];
        if !extent.is_finite() || extent <= 0.0 || !p[i].is_finite() { continue; }
        let t = ((p[i] - aabb_min[i]) / extent).clamp(0.0, 1.0);
        out[i] = (t * UNORM16_MAX_F32).round() as u16;
    }
    out
}

/// Dequantizes a `unorm16` local-space position via single multiply-add matching WGSL `fma`.
#[inline]
pub fn dequantize_pos_unorm16(q: [u16; 3], aabb_min: [f32; 3], aabb_max: [f32; 3]) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        let extent = (aabb_max[i] - aabb_min[i]).max(0.0);
        out[i] = (q[i] as f32 * INV_UNORM16_MAX_F32).mul_add(extent, aabb_min[i]);
    }
    out
}

/// Dequantizes a `unorm16` position using packed `QuantizedVertexAabbParams`.
#[inline]
pub fn dequantize_pos_unorm16_with_params(q: [u16; 3], params: &QuantizedVertexAabbParams) -> [f32; 3] {
    [
        (q[0] as f32 * INV_UNORM16_MAX_F32).mul_add(params.aabb_extent_pad[0], params.aabb_min_pad[0]),
        (q[1] as f32 * INV_UNORM16_MAX_F32).mul_add(params.aabb_extent_pad[1], params.aabb_min_pad[1]),
        (q[2] as f32 * INV_UNORM16_MAX_F32).mul_add(params.aabb_extent_pad[2], params.aabb_min_pad[2]),
    ]
}

/// Encodes a unit direction to signed octahedral coordinates in `[-1.0, 1.0]^2`
/// matching `sign_not_zero(v >= 0.0 -> +1.0)`.
#[inline]
fn encode_octahedral_f32(n: [f32; 3]) -> [f32; 2] {
    let l1 = n[0].abs() + n[1].abs() + n[2].abs();
    if !l1.is_finite() || l1 <= 1e-20 { return [0.0, 0.0]; }
    let (px, py) = (n[0] / l1, n[1] / l1);
    if n[2] >= 0.0 { [px, py] }
    else { [(1.0 - py.abs()) * sign_not_zero(px), (1.0 - px.abs()) * sign_not_zero(py)] }
}

/// Branchless octahedral decode matching WGSL `decode_octahedral_snorm`.
#[inline]
fn decode_octahedral_f32(e: [f32; 2]) -> [f32; 3] {
    let (mut x, mut y) = (e[0], e[1]);
    let z = 1.0 - x.abs() - y.abs();
    let t = (-z).max(0.0);
    x += if x >= 0.0 { -t } else { t };
    y += if y >= 0.0 { -t } else { t };
    let len_sq = x * x + y * y + z * z;
    if len_sq <= 1e-20 { return [0.0, 0.0, 1.0]; }
    let inv = 1.0 / len_sq.sqrt();
    [x * inv, y * inv, z * inv]
}

#[inline]
pub fn encode_octahedral_snorm16(n: [f32; 3]) -> [i16; 2] {
    let e = encode_octahedral_f32(n);
    [(e[0].clamp(-1.0, 1.0) * SNORM16_MAX_F32).round() as i16, (e[1].clamp(-1.0, 1.0) * SNORM16_MAX_F32).round() as i16]
}

#[inline]
pub fn decode_octahedral_snorm16(q: [i16; 2]) -> [f32; 3] {
    decode_octahedral_f32([(q[0] as f32 * INV_SNORM16_MAX_F32).max(-1.0), (q[1] as f32 * INV_SNORM16_MAX_F32).max(-1.0)])
}

#[inline]
pub fn encode_octahedral_snorm8(n: [f32; 3]) -> [i8; 2] {
    let e = encode_octahedral_f32(n);
    [(e[0].clamp(-1.0, 1.0) * SNORM8_MAX_F32).round() as i8, (e[1].clamp(-1.0, 1.0) * SNORM8_MAX_F32).round() as i8]
}

#[inline]
pub fn decode_octahedral_snorm8(q: [i8; 2]) -> [f32; 3] {
    decode_octahedral_f32([(q[0] as f32 * INV_SNORM8_MAX_F32).max(-1.0), (q[1] as f32 * INV_SNORM8_MAX_F32).max(-1.0)])
}

/// Packs `(ink_crease, outline_suppress)` into the low 4 spare NPR bits (each clamped to `0..=3`).
#[inline]
pub fn pack_npr_hint(ink_crease: u8, outline_suppress: u8) -> u16 {
    (ink_crease.min(3) as u16) | ((outline_suppress.min(3) as u16) << NPR_OUTLINE_SUPPRESS_SHIFT)
}

/// Unpacks `(ink_crease, outline_suppress)` in `0..=3` from `flags_and_npr`.
#[inline]
pub const fn unpack_npr_hint(flags_and_npr: u16) -> (u8, u8) {
    ((flags_and_npr & NPR_INK_CREASE_MASK) as u8, ((flags_and_npr & NPR_OUTLINE_SUPPRESS_MASK) >> NPR_OUTLINE_SUPPRESS_SHIFT) as u8)
}

/// Replaces only the 4 NPR hint bits while keeping PBR bits `4..=15` untouched.
#[inline]
pub fn with_npr_hint(flags_and_npr: u16, ink_crease: u8, outline_suppress: u8) -> u16 {
    (flags_and_npr & PBR_FLAGS_MASK) | pack_npr_hint(ink_crease, outline_suppress)
}

/// Masks out the 4 NPR hint bits so PBR shading sees strictly zero NPR bleed.
#[inline]
pub const fn strip_npr_hints_for_pbr(flags_and_npr: u16) -> u16 { flags_and_npr & PBR_FLAGS_MASK }

#[inline]
pub fn quantize_uv_unorm16(uv: [f32; 2]) -> [u16; 2] {
    [(uv[0].clamp(0.0, 1.0) * UNORM16_MAX_F32).round() as u16, (uv[1].clamp(0.0, 1.0) * UNORM16_MAX_F32).round() as u16]
}

#[inline]
pub fn dequantize_uv_unorm16(q: [u16; 2]) -> [f32; 2] {
    [q[0] as f32 * INV_UNORM16_MAX_F32, q[1] as f32 * INV_UNORM16_MAX_F32]
}

#[inline]
pub fn encode_tangent_angle_snorm8(angle_rad: f32) -> i8 {
    if !angle_rad.is_finite() { return 0; }
    ((angle_rad / PI_F32).clamp(-1.0, 1.0) * SNORM8_MAX_F32).round() as i8
}

#[inline]
pub fn decode_tangent_angle_snorm8(q: i8) -> f32 {
    (q as f32 * INV_SNORM8_MAX_F32).max(-1.0) * PI_F32
}

/// Normalizes 4 bone weights and quantizes them to `u8` with exact sum `== 255`
/// using largest-remainder apportionment. Invalid/zero inputs map to `[255, 0, 0, 0]`.
pub fn pack_unorm8_weights_sum_255(weights: [f32; 4]) -> [u8; 4] {
    let mut clean = [0.0f32; 4];
    let mut total = 0.0f32;
    for i in 0..4 {
        let w = if weights[i].is_finite() && weights[i] > 0.0 { weights[i] } else { 0.0 };
        clean[i] = w;
        total += w;
    }
    if total <= 1e-20 || !total.is_finite() { return [255, 0, 0, 0]; }
    let (mut out, mut frac, mut sum) = ([0u8; 4], [0.0f32; 4], 0u32);
    for i in 0..4 {
        let scaled = (clean[i] / total) * 255.0;
        let floored = scaled.floor();
        out[i] = floored.clamp(0.0, 255.0) as u8;
        frac[i] = scaled - floored;
        sum += out[i] as u32;
    }
    while sum < 255 {
        let mut best = 0;
        for i in 1..4 { if out[i] < 255 && (out[best] == 255 || frac[i] > frac[best]) { best = i; } }
        out[best] += 1;
        frac[best] = -1.0;
        sum += 1;
    }
    while sum > 255 {
        let mut worst = 0;
        for i in 1..4 { if out[i] > 0 && (out[worst] == 0 || frac[i] < frac[worst]) { worst = i; } }
        out[worst] -= 1;
        frac[worst] = 2.0;
        sum -= 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec3_err(a: [f32; 3], b: [f32; 3]) -> f32 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    #[test]
    fn packed_vertex_sizes_and_pod_roundtrip() {
        assert_eq!(core::mem::size_of::<CompactVertex16B>(), 16);
        assert_eq!(core::mem::size_of::<StandardVertex24B>(), 24);
        assert_eq!(core::mem::size_of::<SkinnedVertex32B>(), 32);
        assert_eq!(core::mem::size_of::<QuantizedVertexAabbParams>(), 32);
        let skinned = SkinnedVertex32B {
            pos_unorm16: [100, 200, 300], flags_and_npr: with_npr_hint(FLAG_HARD_CREASE, 2, 1),
            normal_oct_snorm16: [10, -20], tangent_oct_snorm8: [3, -4], reserved_u16: 0x01FF,
            uv0_unorm16: [32768, 16384], color_unorm8: [255, 128, 64, 255],
            joints_u8: [1, 2, 3, 4], weights_unorm8: [200, 50, 5, 0],
        };
        let prefix: StandardVertex24B = *bytemuck::from_bytes(&bytemuck::bytes_of(&skinned)[..24]);
        assert_eq!(prefix, skinned.as_standard());
    }

    #[test]
    fn position_quantization_error_within_unorm16_bound() {
        let (lo, hi) = ([-12.5, 0.25, -40.0], [37.5, 18.25, 60.0]);
        let params = QuantizedVertexAabbParams::from_bounds(lo, hi);
        for p in [lo, hi, [12.5, 9.25, 10.0], [-3.1415, 7.777, 42.42], [37.499, 0.251, -39.999]] {
            let q = quantize_pos_unorm16(p, lo, hi);
            let d = dequantize_pos_unorm16(q, lo, hi);
            assert_eq!(d, dequantize_pos_unorm16_with_params(q, &params));
            for i in 0..3 { assert!((p[i] - d[i]).abs() < (hi[i] - lo[i]) / 65_534.0); }
        }
        assert_eq!(quantize_pos_unorm16([1.0, 2.0, 3.0], [1.0, 2.0, 3.0], [1.0, 2.0, 3.0]), [0, 0, 0]);
    }

    #[test]
    fn octahedral_normal_roundtrip_meets_error_budgets() {
        let golden = PI_F32 * (3.0 - 5.0f32.sqrt());
        let (mut max16, mut max8) = (0.0f32, 0.0f32);
        for i in 0..512usize {
            let y = 1.0 - (i as f32 / 511.0) * 2.0;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let t = golden * i as f32;
            let n = [t.cos() * r, y, t.sin() * r];
            max16 = max16.max(vec3_err(n, decode_octahedral_snorm16(encode_octahedral_snorm16(n))));
            max8 = max8.max(vec3_err(n, decode_octahedral_snorm8(encode_octahedral_snorm8(n))));
        }
        for axis in [[1.,0.,0.],[-1.,0.,0.],[0.,1.,0.],[0.,-1.,0.],[0.,0.,1.],[0.,0.,-1.]] {
            max16 = max16.max(vec3_err(axis, decode_octahedral_snorm16(encode_octahedral_snorm16(axis))));
            max8 = max8.max(vec3_err(axis, decode_octahedral_snorm8(encode_octahedral_snorm8(axis))));
        }
        assert!(max16 < 0.002, "snorm16 max err {max16}");
        assert!(max8 < 0.03, "snorm8 max err {max8}");
    }

    #[test]
    fn npr_4bit_hints_roundtrip_with_zero_pbr_bleed() {
        let base_pbr = FLAG_TANGENT_SIGN_NEG | FLAG_HARD_CREASE | FLAG_TWO_SIDED_HINT | 0xA500;
        for ink in 0u8..=3 {
            for suppress in 0u8..=3 {
                let packed = with_npr_hint(base_pbr, ink, suppress);
                assert_eq!(unpack_npr_hint(packed), (ink, suppress));
                assert_eq!(strip_npr_hints_for_pbr(packed), base_pbr);
            }
        }
        assert_eq!(unpack_npr_hint(with_npr_hint(base_pbr, 255, 99)), (3, 3));
        assert_eq!(strip_npr_hints_for_pbr(with_npr_hint(base_pbr, 255, 99)), base_pbr);
    }

    #[test]
    fn weight_packing_always_sums_to_255() {
        for w in [
            [1.0, 1.0, 1.0, 1.0], [0.5, 0.3, 0.15, 0.05], [0.3333, 0.3333, 0.3334, 0.0],
            [10.0, 2.0, 1.0, 0.001], [0.0, 0.0, 0.0, 0.0], [-1.0, f32::NAN, 0.0, f32::INFINITY],
        ] {
            let q = pack_unorm8_weights_sum_255(w);
            assert_eq!(q.iter().map(|&x| x as u32).sum::<u32>(), 255);
        }
        assert_eq!(pack_unorm8_weights_sum_255([0.0, 0.0, 0.0, 0.0]), [255, 0, 0, 0]);
    }

    #[test]
    fn vram_savings_meet_3x_target() {
        let compact = vram_savings_report(100_000, QuantizedVertexFormat::Compact16B);
        let standard = vram_savings_report(100_000, QuantizedVertexFormat::Standard24B);
        let skinned = vram_savings_report_against_baseline(
            100_000, QuantizedVertexFormat::Skinned32B, SKINNED_UNCOMPRESSED_BASELINE_BYTES,
        );
        assert!(compact.compression_ratio >= 4.5);
        assert!(standard.compression_ratio >= 3.0);
        assert!(skinned.compression_ratio >= 3.0);
        assert_eq!(compact.bytes_saved, 5_600_000);
        assert_eq!(standard.bytes_saved, 4_800_000);
    }
}
