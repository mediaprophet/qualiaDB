// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Per-layer bilinear/box resampling (sRGB linear-light filtering and normal renormalization),
//! full mip-chain generation, and HDR linear emissive packing for WebGL2 4-layer material arrays.

use super::{
    linear_f32_to_srgb_u8, srgb_u8_to_linear_f32, WebGl2MaterialLayerInput,
    WEBGL2_MATERIAL_ARRAY_LAYERS,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LayerFilterMode {
    /// IEC 61966-2-1 sRGB RGB bytes filtered in linear light; linear alpha.
    SrgbColor,
    /// Tangent-space normals in `[0, 1]` unpacked to `[-1, 1]`, averaged, and renormalized.
    NormalMap,
    /// Linear scalar channels (roughness, metallic, occlusion) filtered directly.
    LinearData,
}

/// One packed 4-layer mip level (`[0] BaseColor`, `[1] Normal`, `[2] ORM`, `[3] Emissive`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WebGl2PackedMaterialMip {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// Returns `floor(log2(max(width, height))) + 1`, matching WebGPU texture mip counts.
#[inline]
pub(super) fn mip_level_count(width: u32, height: u32) -> u32 {
    let max_dim = width.max(height);
    if max_dim == 0 {
        0
    } else {
        32 - max_dim.leading_zeros()
    }
}

#[inline]
fn decode_texel(bytes: &[u8], mode: LayerFilterMode) -> [f32; 4] {
    let a = bytes[3] as f32 / 255.0;
    match mode {
        LayerFilterMode::SrgbColor => [
            srgb_u8_to_linear_f32(bytes[0]),
            srgb_u8_to_linear_f32(bytes[1]),
            srgb_u8_to_linear_f32(bytes[2]),
            a,
        ],
        LayerFilterMode::NormalMap => [
            (bytes[0] as f32 / 255.0) * 2.0 - 1.0,
            (bytes[1] as f32 / 255.0) * 2.0 - 1.0,
            (bytes[2] as f32 / 255.0) * 2.0 - 1.0,
            a,
        ],
        LayerFilterMode::LinearData => [
            bytes[0] as f32 / 255.0,
            bytes[1] as f32 / 255.0,
            bytes[2] as f32 / 255.0,
            a,
        ],
    }
}

#[inline]
fn encode_texel(accum: [f32; 4], weight_sum: f32, mode: LayerFilterMode) -> [u8; 4] {
    let inv = if weight_sum > 1e-12 {
        1.0 / weight_sum
    } else {
        1.0
    };
    let v = [
        accum[0] * inv,
        accum[1] * inv,
        accum[2] * inv,
        accum[3] * inv,
    ];
    let a = (v[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    match mode {
        LayerFilterMode::SrgbColor => [
            linear_f32_to_srgb_u8(v[0]),
            linear_f32_to_srgb_u8(v[1]),
            linear_f32_to_srgb_u8(v[2]),
            a,
        ],
        LayerFilterMode::NormalMap => {
            let len2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
            let (nx, ny, nz) = if len2 > 1e-12 {
                let r = len2.sqrt().recip();
                (v[0] * r, v[1] * r, v[2] * r)
            } else {
                (0.0, 0.0, 1.0)
            };
            [
                ((nx * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8,
                ((ny * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8,
                ((nz * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8,
                a,
            ]
        }
        LayerFilterMode::LinearData => [
            (v[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (v[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (v[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            a,
        ],
    }
}

#[inline]
fn sample_bilinear(
    src: WebGl2MaterialLayerInput<'_>,
    sx: f32,
    sy: f32,
    mode: LayerFilterMode,
) -> [u8; 4] {
    let max_x = (src.width - 1) as i32;
    let max_y = (src.height - 1) as i32;
    let cx = sx.clamp(0.0, max_x as f32);
    let cy = sy.clamp(0.0, max_y as f32);
    let x0 = cx.floor() as i32;
    let y0 = cy.floor() as i32;
    let x1 = (x0 + 1).min(max_x);
    let y1 = (y0 + 1).min(max_y);
    let fx = cx - x0 as f32;
    let fy = cy - y0 as f32;
    let w = src.width as usize;

    let mut accum = [0.0_f32; 4];
    for (py, wy) in [(y0, 1.0 - fy), (y1, fy)] {
        for (px, wx) in [(x0, 1.0 - fx), (x1, fx)] {
            let wt = wx * wy;
            let off = (py as usize * w + px as usize) * 4;
            let t = decode_texel(&src.rgba8[off..off + 4], mode);
            for c in 0..4 {
                accum[c] += t[c] * wt;
            }
        }
    }
    encode_texel(accum, 1.0, mode)
}

#[inline]
fn sample_box(
    src: WebGl2MaterialLayerInput<'_>,
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    mode: LayerFilterMode,
) -> [u8; 4] {
    let max_x = src.width as usize;
    let max_y = src.height as usize;
    let ix0 = (x0.floor().max(0.0) as usize).min(max_x - 1);
    let iy0 = (y0.floor().max(0.0) as usize).min(max_y - 1);
    let ix1 = (x1.ceil().max(1.0) as usize).min(max_x);
    let iy1 = (y1.ceil().max(1.0) as usize).min(max_y);

    let mut accum = [0.0_f32; 4];
    let mut w_sum = 0.0_f32;
    for py in iy0..iy1 {
        let oy = (y1.min((py + 1) as f32) - y0.max(py as f32)).max(0.0);
        if oy <= 0.0 {
            continue;
        }
        for px in ix0..ix1 {
            let ox = (x1.min((px + 1) as f32) - x0.max(px as f32)).max(0.0);
            let wt = ox * oy;
            if wt <= 0.0 {
                continue;
            }
            let off = (py * max_x + px) * 4;
            let t = decode_texel(&src.rgba8[off..off + 4], mode);
            for c in 0..4 {
                accum[c] += t[c] * wt;
            }
            w_sum += wt;
        }
    }
    encode_texel(accum, w_sum, mode)
}

/// Resamples a single RGBA8 layer using exact area-weighted box filtering when downsampling
/// and pixel-center bilinear interpolation when upsampling.
pub(super) fn resample_layer_rgba8(
    src: WebGl2MaterialLayerInput<'_>,
    dst_w: u32,
    dst_h: u32,
    mode: LayerFilterMode,
) -> Vec<u8> {
    if src.width == dst_w && src.height == dst_h {
        return src.rgba8.to_vec();
    }
    let scale_x = src.width as f32 / dst_w as f32;
    let scale_y = src.height as f32 / dst_h as f32;
    let use_box = scale_x > 1.0 || scale_y > 1.0;
    let mut out = vec![0u8; (dst_w as usize) * (dst_h as usize) * 4];
    for dy in 0..dst_h {
        for dx in 0..dst_w {
            let px = if use_box {
                let x0 = dx as f32 * scale_x;
                let x1 = (dx + 1) as f32 * scale_x;
                let y0 = dy as f32 * scale_y;
                let y1 = (dy + 1) as f32 * scale_y;
                sample_box(src, x0, x1, y0, y1, mode)
            } else {
                let sx = (dx as f32 + 0.5) * scale_x - 0.5;
                let sy = (dy as f32 + 0.5) * scale_y - 0.5;
                sample_bilinear(src, sx, sy, mode)
            };
            let off = ((dy * dst_w + dx) * 4) as usize;
            out[off..off + 4].copy_from_slice(&px);
        }
    }
    out
}

/// Generates a full 4-layer mip chain from packed level 0 down to `1x1` with per-layer
/// filtering semantics (sRGB linear-light on BaseColor/Emissive, normal renormalization on Normal).
pub(super) fn build_packed_mip_chain(
    base_w: u32,
    base_h: u32,
    level0: &[u8],
) -> Vec<WebGl2PackedMaterialMip> {
    const LAYER_MODES: [LayerFilterMode; WEBGL2_MATERIAL_ARRAY_LAYERS as usize] = [
        LayerFilterMode::SrgbColor,
        LayerFilterMode::NormalMap,
        LayerFilterMode::LinearData,
        LayerFilterMode::SrgbColor,
    ];
    let count = mip_level_count(base_w, base_h) as usize;
    let mut levels = Vec::with_capacity(count);
    levels.push(WebGl2PackedMaterialMip {
        width: base_w,
        height: base_h,
        data: level0.to_vec(),
    });
    for _ in 1..count {
        let prev = levels.last().expect("at least level 0");
        let nw = (prev.width / 2).max(1);
        let nh = (prev.height / 2).max(1);
        let prev_stride = (prev.width as usize) * (prev.height as usize) * 4;
        let next_stride = (nw as usize) * (nh as usize) * 4;
        let mut next_data = Vec::with_capacity(next_stride * WEBGL2_MATERIAL_ARRAY_LAYERS as usize);
        for (layer, &mode) in LAYER_MODES.iter().enumerate() {
            let start = layer * prev_stride;
            let src = WebGl2MaterialLayerInput {
                width: prev.width,
                height: prev.height,
                rgba8: &prev.data[start..start + prev_stride],
            };
            let down = resample_layer_rgba8(src, nw, nh, mode);
            next_data.extend_from_slice(&down);
        }
        levels.push(WebGl2PackedMaterialMip {
            width: nw,
            height: nh,
            data: next_data,
        });
    }
    levels
}

/// Encodes linear HDR RGBAf32 emissive pixels into sRGB RGBA8 bytes plus the peak HDR scale.
/// Divides RGB by `scale` (`> 1.0` when any channel exceeds `1.0`, clamped to `65504.0`).
#[allow(dead_code)]
pub(crate) fn pack_emissive_hdr_linear_to_rgba8(
    width: u32,
    height: u32,
    rgba_f32: &[[f32; 4]],
) -> Result<(Vec<u8>, f32), String> {
    if width == 0 || height == 0 {
        return Err("HDR emissive packing requires non-zero dimensions".into());
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| "HDR emissive dimension overflow".to_string())?;
    if rgba_f32.len() != expected {
        return Err(format!(
            "HDR emissive pixel count {} != expected {expected}",
            rgba_f32.len()
        ));
    }
    let mut peak = 0.0_f32;
    for px in rgba_f32 {
        for &c in px {
            if !c.is_finite() || c < 0.0 {
                return Err(format!("HDR emissive contains invalid channel value {c}"));
            }
        }
        peak = peak.max(super::super::materials::compute_emissive_scale([
            px[0], px[1], px[2],
        ]));
    }
    let scale = if peak > 1.0 { peak } else { 1.0 };
    let inv = 1.0 / scale;
    let mut out = Vec::with_capacity(expected * 4);
    for px in rgba_f32 {
        out.push(linear_f32_to_srgb_u8(px[0] * inv));
        out.push(linear_f32_to_srgb_u8(px[1] * inv));
        out.push(linear_f32_to_srgb_u8(px[2] * inv));
        out.push((px[3].clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    Ok((out, scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_downsample_uses_linear_light_for_srgb_and_renormalizes_normals() {
        // 2x1 checkerboard: black (0.0) and white (1.0) -> linear avg 0.5 -> sRGB ~188, not 128.
        let srgb_src = [0u8, 0, 0, 255, 255, 255, 255, 255];
        let srgb_out = resample_layer_rgba8(
            WebGl2MaterialLayerInput {
                width: 2,
                height: 1,
                rgba8: &srgb_src,
            },
            1,
            1,
            LayerFilterMode::SrgbColor,
        );
        assert!(
            (i32::from(srgb_out[0]) - 188).abs() <= 1,
            "expected ~188, got {}",
            srgb_out[0]
        );

        // Two orthogonal normals (+X and +Y) must average to unit (+0.707, +0.707, 0).
        let norm_src = [255u8, 128, 128, 255, 128, 255, 128, 255];
        let norm_out = resample_layer_rgba8(
            WebGl2MaterialLayerInput {
                width: 2,
                height: 1,
                rgba8: &norm_src,
            },
            1,
            1,
            LayerFilterMode::NormalMap,
        );
        let nx = (norm_out[0] as f32 / 255.0) * 2.0 - 1.0;
        let ny = (norm_out[1] as f32 / 255.0) * 2.0 - 1.0;
        let nz = (norm_out[2] as f32 / 255.0) * 2.0 - 1.0;
        let len = (nx * nx + ny * ny + nz * nz).sqrt();
        assert!((len - 1.0).abs() < 0.02, "expected unit normal, len={len}");
        assert!((nx - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.02);
        assert!((ny - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.02);
    }

    #[test]
    fn bilinear_upsample_interpolates_linear_data_smoothly() {
        let src = [0u8, 0, 0, 255, 255, 255, 255, 255];
        let out = resample_layer_rgba8(
            WebGl2MaterialLayerInput {
                width: 2,
                height: 1,
                rgba8: &src,
            },
            4,
            1,
            LayerFilterMode::LinearData,
        );
        let r: Vec<u8> = out.chunks_exact(4).map(|p| p[0]).collect();
        assert!(r[0] < r[1] && r[1] < r[2] && r[2] < r[3], "r={r:?}");
        assert_eq!(r[0], 0);
        assert_eq!(r[3], 255);
    }

    #[test]
    fn full_mip_chain_handles_odd_dimensions_down_to_1x1() {
        let mut level0 = vec![0u8; 5 * 3 * 4 * WEBGL2_MATERIAL_ARRAY_LAYERS as usize];
        // Fill layer 0 with white, layer 1 with +Z normal, layer 2 with 128, layer 3 with 64.
        let stride = 5 * 3 * 4;
        for px in level0[0..stride].chunks_exact_mut(4) {
            px.copy_from_slice(&[255, 255, 255, 255]);
        }
        for px in level0[stride..stride * 2].chunks_exact_mut(4) {
            px.copy_from_slice(&[128, 128, 255, 255]);
        }
        for px in level0[stride * 2..stride * 3].chunks_exact_mut(4) {
            px.copy_from_slice(&[128, 128, 128, 255]);
        }
        for px in level0[stride * 3..stride * 4].chunks_exact_mut(4) {
            px.copy_from_slice(&[64, 64, 64, 255]);
        }
        let mips = build_packed_mip_chain(5, 3, &level0);
        assert_eq!(mips.len(), 3);
        assert_eq!((mips[0].width, mips[0].height), (5, 3));
        assert_eq!((mips[1].width, mips[1].height), (2, 1));
        assert_eq!((mips[2].width, mips[2].height), (1, 1));
        assert_eq!(&mips[2].data[0..4], &[255, 255, 255, 255]);
        assert_eq!(&mips[2].data[4..8], &[128, 128, 255, 255]);
        assert_eq!(&mips[2].data[8..12], &[128, 128, 128, 255]);
        assert_eq!(&mips[2].data[12..16], &[64, 64, 64, 255]);
    }

    #[test]
    fn hdr_emissive_linear_encoder_scales_and_rejects_invalid() {
        let pixels = [[4.0, 2.0, 0.0, 1.0], [1.0, 0.5, 0.0, 1.0]];
        let (rgba8, scale) = pack_emissive_hdr_linear_to_rgba8(2, 1, &pixels).expect("pack hdr");
        assert!((scale - 4.0).abs() < 1e-6);
        assert_eq!(rgba8[0], 255);
        assert!((srgb_u8_to_linear_f32(rgba8[1]) * scale - 2.0).abs() < 0.03);
        assert!(pack_emissive_hdr_linear_to_rgba8(0, 1, &[]).is_err());
        assert!(pack_emissive_hdr_linear_to_rgba8(1, 1, &[[f32::NAN, 0.0, 0.0, 1.0]]).is_err());
        assert!(pack_emissive_hdr_linear_to_rgba8(1, 1, &[[-0.1, 0.0, 0.0, 1.0]]).is_err());
    }

    #[test]
    fn webgl2_4layer_rgba8_packer_and_srgb_decode_roundtrip() {
        let base_srgb = [188u8, 64, 12, 200];
        let normal = [128u8, 128, 255, 255];
        let mr = [0u8, 180, 220, 255];
        let occ = [140u8, 0, 0, 255];
        let emissive = [255u8, 128, 0, 255];
        let packed = super::super::pack_webgl2_material_layers_rgba8(
            1, 1,
            Some(WebGl2MaterialLayerInput { width: 1, height: 1, rgba8: &base_srgb }),
            Some(WebGl2MaterialLayerInput { width: 1, height: 1, rgba8: &normal }),
            Some(WebGl2MaterialLayerInput { width: 1, height: 1, rgba8: &mr }),
            Some(WebGl2MaterialLayerInput { width: 1, height: 1, rgba8: &occ }),
            Some(WebGl2MaterialLayerInput { width: 1, height: 1, rgba8: &emissive }),
            4.5,
        )
        .expect("4-layer pack");
        assert_eq!(packed.layer_slice(0), &base_srgb);
        assert_eq!(packed.layer_slice(1), &normal);
        assert_eq!(packed.layer_slice(2), &[140, 180, 220, 255]);
        assert_eq!(packed.layer_slice(3), &emissive);
        assert_eq!(packed.emissive_scale, 4.5);

        let lin_r = srgb_u8_to_linear_f32(188);
        assert!((lin_r - 0.5028865).abs() < 1e-3, "decoded={lin_r}");
        assert_eq!(linear_f32_to_srgb_u8(lin_r), 188);
        assert!((srgb_u8_to_linear_f32(10) - (10.0 / 255.0) / 12.92).abs() < 1e-6);

        let hdr_r = (packed.layer_slice(3)[0] as f32 / 255.0) * packed.emissive_scale;
        assert!((hdr_r - 4.5).abs() < 1e-5);
    }

    #[test]
    fn webgl2_packer_rejects_invalid_inputs_and_resamples_mismatched_layers() {
        assert!(super::super::pack_webgl2_material_layers_rgba8(0, 1, None, None, None, None, None, 1.0).is_err());
        assert!(super::super::pack_webgl2_material_layers_rgba8(1, 1, None, None, None, None, None, -1.0).is_err());
        assert!(super::super::pack_webgl2_material_layers_rgba8(1, 1, None, None, None, None, None, f32::NAN).is_err());
        let bad = WebGl2MaterialLayerInput { width: 2, height: 2, rgba8: &[0u8; 4] };
        assert!(super::super::pack_webgl2_material_layers_rgba8(2, 2, Some(bad), None, None, None, None, 1.0).is_err());

        let entries = super::super::svt_group1_layout_entries();
        assert_eq!((entries[0].binding, entries[1].binding, entries[2].binding), (3, 4, 5));

        let base_2x1 = [0u8, 0, 0, 255, 255, 255, 255, 255];
        let norm_2x1 = [255u8, 128, 128, 255, 128, 255, 128, 255];
        let packed = super::super::pack_webgl2_material_layers_rgba8(
            1, 1,
            Some(WebGl2MaterialLayerInput { width: 2, height: 1, rgba8: &base_2x1 }),
            Some(WebGl2MaterialLayerInput { width: 2, height: 1, rgba8: &norm_2x1 }),
            None, None, None, 1.0,
        )
        .expect("resampled 1x1 pack");
        assert!((i32::from(packed.layer_slice(0)[0]) - 188).abs() <= 1);
        let nx = (packed.layer_slice(1)[0] as f32 / 255.0) * 2.0 - 1.0;
        let ny = (packed.layer_slice(1)[1] as f32 / 255.0) * 2.0 - 1.0;
        let nz = (packed.layer_slice(1)[2] as f32 / 255.0) * 2.0 - 1.0;
        assert!(((nx * nx + ny * ny + nz * nz).sqrt() - 1.0).abs() < 0.02);
        assert_eq!(packed.mip_level_count(), 1);
        assert_eq!(packed.total_mip_chain_bytes(), 16);
    }
}
