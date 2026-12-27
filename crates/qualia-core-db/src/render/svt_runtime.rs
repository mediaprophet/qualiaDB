//! WP-SOTA-13 platform-agnostic Sparse Virtual Texturing (SVT) source abstractions and
//! linear-space box-filtered tile/gutter providers (zero dense display compositing).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::texture_codec::svt_pyramid::{
    inspect_svt_ktx2_block_format, slice_svt_ktx2_global_tile_with_gutter_blocks,
};
use etalon_render::texture_codec::{
    decode_exr_half_rgba, downsample_rgba8_level_into, exr_half_to_rgba8_srgb, f16_bits_to_f32,
    parse_svt_ktx2_spec, slice_svt_ktx2_global_tile_with_gutter_rgba8, CompressedBlockFormat,
    CpuTextureMipSemantic, Ktx2ColorSpace, SvtPyramidSpec, SvtStreamTelemetry,
};
use std::sync::Arc;

/// Callback interface for on-demand Procedural Material DAG tile cooking without mutating the master.
/// Populates a `(tile_size + 2 * gutter) x (tile_size + 2 * gutter)` RGBA8 tile including seamless
/// border gutter pixels sampled from neighboring virtual coordinates.
pub trait ProceduralTileCooker: Send + Sync {
    fn cook_tile_with_gutter_rgba8(
        &self,
        spec: &SvtPyramidSpec,
        mip: u8,
        tile_x: u32,
        tile_y: u32,
        gutter: u32,
        out_rgba8: &mut [u8],
    ) -> Result<(u32, u32), String>;
}

/// Content-addressed source backing an SVT virtual texture slot.
pub enum SvtTextureSource {
    Ktx2Pyramid {
        digest: [u8; 32],
        spec: SvtPyramidSpec,
        block_format: Option<CompressedBlockFormat>,
        ktx2_bytes: Vec<u8>,
    },
    ExrHalf {
        digest: [u8; 32],
        spec: SvtPyramidSpec,
        mip_levels_rgba8: Vec<Vec<u8>>,
    },
    ProceduralDag {
        digest: [u8; 32],
        spec: SvtPyramidSpec,
        cooker: Arc<dyn ProceduralTileCooker>,
    },
}

impl SvtTextureSource {
    pub fn from_ktx2(digest: [u8; 32], ktx2_bytes: Vec<u8>) -> Result<Self, String> {
        let spec = parse_svt_ktx2_spec(&ktx2_bytes).map_err(|e| e.to_string())?;
        let block_format =
            inspect_svt_ktx2_block_format(&ktx2_bytes).map_err(|e| e.to_string())?;
        Ok(Self::Ktx2Pyramid {
            digest,
            spec,
            block_format,
            ktx2_bytes,
        })
    }

    /// Build a true box-filtered RGBA8 mip pyramid from a 16-bit HALF OpenEXR 2.0 layer.
    /// Honors `color_space` (`Srgb` vs `Linear`) with linear-space 2x2 mip filtering.
    pub fn from_exr_half(
        digest: [u8; 32],
        exr_bytes: &[u8],
        tile_size: u32,
        color_space: Ktx2ColorSpace,
    ) -> Result<Self, String> {
        let img = decode_exr_half_rgba(exr_bytes).map_err(|e| e.to_string())?;
        let spec = SvtPyramidSpec::new(img.width, img.height, tile_size, 1, 1, color_space)
            .map_err(|e| e.to_string())?;
        let base_rgba8 = match color_space {
            Ktx2ColorSpace::Srgb => exr_half_to_rgba8_srgb(&img),
            Ktx2ColorSpace::Linear | Ktx2ColorSpace::Unknown => img
                .rgba16f_bits
                .iter()
                .map(|&bits| (f16_bits_to_f32(bits).clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
                .collect(),
        };
        let semantic = match color_space {
            Ktx2ColorSpace::Srgb => CpuTextureMipSemantic::Color,
            Ktx2ColorSpace::Linear | Ktx2ColorSpace::Unknown => CpuTextureMipSemantic::LinearData,
        };
        let mut mip_levels_rgba8 = Vec::with_capacity(usize::from(spec.mip_count));
        mip_levels_rgba8.push(base_rgba8);
        for mip in 1..spec.mip_count {
            let (pw, ph) = spec.mip_dimensions(mip - 1);
            let (mw, mh) = spec.mip_dimensions(mip);
            let mut next = vec![0u8; (mw as usize) * (mh as usize) * 4];
            downsample_rgba8_level_into(
                mip_levels_rgba8.last().unwrap(),
                pw,
                ph,
                semantic,
                &mut next,
            )
            .map_err(|e| format!("EXR SVT mip downsample failed: {e:?}"))?;
            mip_levels_rgba8.push(next);
        }
        Ok(Self::ExrHalf {
            digest,
            spec,
            mip_levels_rgba8,
        })
    }

    pub fn from_procedural_dag(
        digest: [u8; 32],
        spec: SvtPyramidSpec,
        cooker: Arc<dyn ProceduralTileCooker>,
    ) -> Result<Self, String> {
        spec.validate().map_err(|e| e.to_string())?;
        Ok(Self::ProceduralDag {
            digest,
            spec,
            cooker,
        })
    }

    pub fn digest(&self) -> [u8; 32] {
        match self {
            Self::Ktx2Pyramid { digest, .. }
            | Self::ExrHalf { digest, .. }
            | Self::ProceduralDag { digest, .. } => *digest,
        }
    }

    pub fn spec(&self) -> SvtPyramidSpec {
        match self {
            Self::Ktx2Pyramid { spec, .. }
            | Self::ExrHalf { spec, .. }
            | Self::ProceduralDag { spec, .. } => *spec,
        }
    }

    /// Returns the native 4x4 block-compressed format when backed by a BC/ETC2/ASTC KTX2 pyramid.
    pub fn block_format(&self) -> Option<CompressedBlockFormat> {
        match self {
            Self::Ktx2Pyramid { block_format, .. } => *block_format,
            Self::ExrHalf { .. } | Self::ProceduralDag { .. } => None,
        }
    }

    /// Slices raw 4x4 compressed blocks (BC7/ASTC/BC1/BC3/ETC2) with 4px-aligned gutter directly
    /// from the KTX2 pyramid when compressed, returning `Ok(None)` for uncompressed/EXR/DAG sources.
    pub fn fetch_tile_with_gutter_blocks(
        &self,
        mip: u8,
        tile_x: u32,
        tile_y: u32,
        gutter: u32,
        out_blocks: &mut [u8],
    ) -> Result<Option<(CompressedBlockFormat, u32, u32, usize)>, String> {
        match self {
            Self::Ktx2Pyramid {
                block_format: Some(_),
                ktx2_bytes,
                ..
            } => slice_svt_ktx2_global_tile_with_gutter_blocks(
                ktx2_bytes, mip, tile_x, tile_y, gutter, out_blocks,
            )
            .map(Some)
            .map_err(|e| e.to_string()),
            _ => Ok(None),
        }
    }

    pub fn fetch_tile_with_gutter(
        &self,
        mip: u8,
        tile_x: u32,
        tile_y: u32,
        gutter: u32,
        out_rgba8: &mut [u8],
    ) -> Result<(u32, u32), String> {
        match self {
            Self::Ktx2Pyramid { ktx2_bytes, .. } => slice_svt_ktx2_global_tile_with_gutter_rgba8(
                ktx2_bytes, mip, tile_x, tile_y, gutter, out_rgba8,
            )
            .map_err(|e| e.to_string()),
            Self::ExrHalf {
                spec,
                mip_levels_rgba8,
                ..
            } => slice_mip_level_with_gutter(
                spec,
                mip_levels_rgba8,
                mip,
                tile_x,
                tile_y,
                gutter,
                out_rgba8,
            ),
            Self::ProceduralDag { spec, cooker, .. } => {
                cooker.cook_tile_with_gutter_rgba8(spec, mip, tile_x, tile_y, gutter, out_rgba8)
            }
        }
    }
}

/// Per-frame pass trace summary emitted by the SVT feedback & streaming runtime.
#[derive(Clone, Copy, Debug, Default)]
pub struct SvtFramePassSummary {
    pub draws: u64,
    pub tier_label: &'static str,
    pub telemetry: SvtStreamTelemetry,
}

fn slice_mip_level_with_gutter(
    spec: &SvtPyramidSpec,
    mips: &[Vec<u8>],
    mip: u8,
    tile_x: u32,
    tile_y: u32,
    gutter: u32,
    out_rgba8: &mut [u8],
) -> Result<(u32, u32), String> {
    let Some(level) = mips.get(usize::from(mip)) else {
        return Err("EXR SVT mip out of range".into());
    };
    let (mw, mh) = spec.mip_dimensions(mip);
    let ts = spec.tile_size;
    let base_x = tile_x.saturating_mul(ts);
    let base_y = tile_y.saturating_mul(ts);
    if base_x >= mw || base_y >= mh {
        return Err("EXR SVT tile out of range".into());
    }
    let valid_w = (mw - base_x).min(ts);
    let valid_h = (mh - base_y).min(ts);
    let stride = ts.saturating_add(gutter.saturating_mul(2)) as usize;
    if out_rgba8.len() < stride * stride * 4 {
        return Err("EXR SVT tile output buffer too small".into());
    }
    let g_i = gutter as i64;
    let (bx_i, by_i, mw_i, mh_i) = (base_x as i64, base_y as i64, mw as i64, mh as i64);
    for row in 0..stride {
        let ly = row as i64 - g_i;
        let sy = (by_i + ly).clamp(0, mh_i - 1) as usize;
        let srow = sy * (mw as usize) * 4;
        let drow = row * stride * 4;
        for col in 0..stride {
            let lx = col as i64 - g_i;
            let sx = (bx_i + lx).clamp(0, mw_i - 1) as usize;
            let s = srow + sx * 4;
            let d = drow + col * 4;
            out_rgba8[d..d + 4].copy_from_slice(&level[s..s + 4]);
        }
    }
    Ok((valid_w, valid_h))
}
