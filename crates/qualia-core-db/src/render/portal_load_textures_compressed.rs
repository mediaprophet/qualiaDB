//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Hardware block-compressed KTX2 mip-chain extraction (`BC1`, `BC3`, `BC5`, `BC7`, `ETC2`, `EAC`,
//! `ASTC 4x4`) for direct GPU upload (`4–8x` VRAM savings over expanded `RGBA8`).
//! Compiles across all WASM capability profiles (`etalon` conversions gated behind `gpu-runtime`).

use crate::render::texture_decode::TextureDecodeError;
use crate::render::texture_ktx2::{Ktx2Document, Ktx2Supercompression};

use super::{
    select_ktx2_resident_base_mip, PortalTextureError, TextureColorSpace,
    PORTAL_TEXTURE_DECODE_LIMITS,
};

/// Hardware block-compressed `4x4` GPU texture format (`8` or `16` bytes per `4x4` block).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompressedGpuFormat {
    Bc1RgbaUnorm,
    Bc1RgbaUnormSrgb,
    Bc3RgbaUnorm,
    Bc3RgbaUnormSrgb,
    Bc5RgUnorm,
    Bc5RgSnorm,
    Bc7RgbaUnorm,
    Bc7RgbaUnormSrgb,
    Etc2Rgb8Unorm,
    Etc2Rgb8UnormSrgb,
    Etc2Rgb8A1Unorm,
    Etc2Rgb8A1UnormSrgb,
    Etc2Rgb8A8Unorm,
    Etc2Rgb8A8UnormSrgb,
    EacRg11Unorm,
    EacRg11Snorm,
    Astc4x4Unorm,
    Astc4x4UnormSrgb,
}

impl CompressedGpuFormat {
    #[inline]
    pub const fn bytes_per_4x4_block(self) -> u32 {
        match self {
            Self::Bc1RgbaUnorm
            | Self::Bc1RgbaUnormSrgb
            | Self::Etc2Rgb8Unorm
            | Self::Etc2Rgb8UnormSrgb
            | Self::Etc2Rgb8A1Unorm
            | Self::Etc2Rgb8A1UnormSrgb => 8,
            Self::Bc3RgbaUnorm
            | Self::Bc3RgbaUnormSrgb
            | Self::Bc5RgUnorm
            | Self::Bc5RgSnorm
            | Self::Bc7RgbaUnorm
            | Self::Bc7RgbaUnormSrgb
            | Self::Etc2Rgb8A8Unorm
            | Self::Etc2Rgb8A8UnormSrgb
            | Self::EacRg11Unorm
            | Self::EacRg11Snorm
            | Self::Astc4x4Unorm
            | Self::Astc4x4UnormSrgb => 16,
        }
    }

    #[cfg(feature = "gpu-runtime")]
    #[inline]
    pub const fn to_etalon_format(self) -> etalon::TextureFormat {
        match self {
            Self::Bc1RgbaUnorm => etalon::TextureFormat::Bc1RgbaUnorm,
            Self::Bc1RgbaUnormSrgb => etalon::TextureFormat::Bc1RgbaUnormSrgb,
            Self::Bc3RgbaUnorm => etalon::TextureFormat::Bc3RgbaUnorm,
            Self::Bc3RgbaUnormSrgb => etalon::TextureFormat::Bc3RgbaUnormSrgb,
            Self::Bc5RgUnorm => etalon::TextureFormat::Bc5RgUnorm,
            Self::Bc5RgSnorm => etalon::TextureFormat::Bc5RgSnorm,
            Self::Bc7RgbaUnorm => etalon::TextureFormat::Bc7RgbaUnorm,
            Self::Bc7RgbaUnormSrgb => etalon::TextureFormat::Bc7RgbaUnormSrgb,
            Self::Etc2Rgb8Unorm => etalon::TextureFormat::Etc2Rgb8Unorm,
            Self::Etc2Rgb8UnormSrgb => etalon::TextureFormat::Etc2Rgb8UnormSrgb,
            Self::Etc2Rgb8A1Unorm => etalon::TextureFormat::Etc2Rgb8A1Unorm,
            Self::Etc2Rgb8A1UnormSrgb => etalon::TextureFormat::Etc2Rgb8A1UnormSrgb,
            Self::Etc2Rgb8A8Unorm => etalon::TextureFormat::Etc2Rgba8Unorm,
            Self::Etc2Rgb8A8UnormSrgb => etalon::TextureFormat::Etc2Rgba8UnormSrgb,
            Self::EacRg11Unorm => etalon::TextureFormat::EacRg11Unorm,
            Self::EacRg11Snorm => etalon::TextureFormat::EacRg11Snorm,
            Self::Astc4x4Unorm => etalon::TextureFormat::Astc {
                block: etalon::AstcBlock::B4x4,
                channel: etalon::AstcChannel::Unorm,
            },
            Self::Astc4x4UnormSrgb => etalon::TextureFormat::Astc {
                block: etalon::AstcBlock::B4x4,
                channel: etalon::AstcChannel::UnormSrgb,
            },
        }
    }
}

/// One `4px` block-aligned compressed mip level ready for `queue.write_texture`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompressedMipLevel {
    pub width: u32,
    pub height: u32,
    pub bytes_per_row: u32,
    pub block_rows: u32,
    pub blocks: Vec<u8>,
}

/// Validated multi-mip block-compressed KTX2 texture payload starting at the `max_dim`-selected base mip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompressedKtx2Payload {
    pub digest: [u8; 32],
    pub format: CompressedGpuFormat,
    pub width: u32,
    pub height: u32,
    pub color_space: TextureColorSpace,
    pub total_resident_bytes: u64,
    pub mips: Vec<CompressedMipLevel>,
}

#[cfg(feature = "gpu-runtime")]
pub(super) fn resolve_supported_compressed_format(
    vk_format: u32,
    requested_srgb: bool,
    supported_features: etalon::Features,
) -> Option<CompressedGpuFormat> {
    let has_bc = supported_features.contains(etalon::Features::TEXTURE_COMPRESSION_BC);
    let has_etc2 = supported_features.contains(etalon::Features::TEXTURE_COMPRESSION_ETC2);
    let has_astc = supported_features.contains(etalon::Features::TEXTURE_COMPRESSION_ASTC);

    match vk_format {
        131..=134 if has_bc => Some(if requested_srgb {
            CompressedGpuFormat::Bc1RgbaUnormSrgb
        } else {
            CompressedGpuFormat::Bc1RgbaUnorm
        }),
        137 | 138 if has_bc => Some(if requested_srgb {
            CompressedGpuFormat::Bc3RgbaUnormSrgb
        } else {
            CompressedGpuFormat::Bc3RgbaUnorm
        }),
        139 | 141 if has_bc => Some(CompressedGpuFormat::Bc5RgUnorm),
        140 | 142 if has_bc => Some(CompressedGpuFormat::Bc5RgSnorm),
        145 | 146 if has_bc => Some(if requested_srgb {
            CompressedGpuFormat::Bc7RgbaUnormSrgb
        } else {
            CompressedGpuFormat::Bc7RgbaUnorm
        }),
        147 | 148 if has_etc2 => Some(if requested_srgb {
            CompressedGpuFormat::Etc2Rgb8UnormSrgb
        } else {
            CompressedGpuFormat::Etc2Rgb8Unorm
        }),
        149 | 150 if has_etc2 => Some(if requested_srgb {
            CompressedGpuFormat::Etc2Rgb8A1UnormSrgb
        } else {
            CompressedGpuFormat::Etc2Rgb8A1Unorm
        }),
        151 | 152 if has_etc2 => Some(if requested_srgb {
            CompressedGpuFormat::Etc2Rgb8A8UnormSrgb
        } else {
            CompressedGpuFormat::Etc2Rgb8A8Unorm
        }),
        153 | 155 if has_etc2 => Some(CompressedGpuFormat::EacRg11Unorm),
        154 | 156 if has_etc2 => Some(CompressedGpuFormat::EacRg11Snorm),
        157 | 158 if has_astc => Some(if requested_srgb {
            CompressedGpuFormat::Astc4x4UnormSrgb
        } else {
            CompressedGpuFormat::Astc4x4Unorm
        }),
        _ => None,
    }
}

#[cfg_attr(not(feature = "gpu-runtime"), allow(dead_code))]
pub(super) fn extract_compressed_ktx2_mips(
    document: &Ktx2Document<'_>,
    digest: [u8; 32],
    format: CompressedGpuFormat,
    max_dim: u32,
) -> Result<Option<CompressedKtx2Payload>, PortalTextureError> {
    if document.pixel_width == 0
        || document.pixel_height == 0
        || document.pixel_width > PORTAL_TEXTURE_DECODE_LIMITS.max_width
        || document.pixel_height > PORTAL_TEXTURE_DECODE_LIMITS.max_height
    {
        return Err(PortalTextureError::Decode(
            TextureDecodeError::DimensionsExceedLimit,
        ));
    }
    let level_count = (document.level_count().max(1) as usize).min(32);
    let base_mip = select_ktx2_resident_base_mip(document, max_dim);
    let base_w = (document.pixel_width >> base_mip).max(1);
    let base_h = (document.pixel_height >> base_mip).max(1);
    // WebGPU requires 4x4 block-compressed texture creation dimensions to be multiples of 4.
    // Sub-4px or non-block-aligned textures fall back cleanly to RGBA8 transcoding.
    if base_w < 4 || base_h < 4 || base_w % 4 != 0 || base_h % 4 != 0 {
        return Ok(None);
    }

    let block_bytes = format.bytes_per_4x4_block();
    let mut mips = Vec::new();
    let mut total_bytes: u64 = 0;

    for idx in base_mip..level_count {
        let mip_w = (document.pixel_width >> idx).max(1);
        let mip_h = (document.pixel_height >> idx).max(1);
        // Stop at the last 4px block-aligned mip so every uploaded level has exact 4x4 alignment.
        if mip_w < 4 || mip_h < 4 || mip_w % 4 != 0 || mip_h % 4 != 0 {
            break;
        }
        let Some(level) = document.level(idx) else {
            break;
        };
        let blocks_x = mip_w / 4;
        let blocks_y = mip_h / 4;
        let bytes_per_row = blocks_x
            .checked_mul(block_bytes)
            .ok_or(PortalTextureError::Decode(
                TextureDecodeError::DecodedImageExceedsLimit,
            ))?;
        let expected_len = (bytes_per_row as usize)
            .checked_mul(blocks_y as usize)
            .ok_or(PortalTextureError::Decode(
                TextureDecodeError::DecodedImageExceedsLimit,
            ))?;

        let raw_blocks: Vec<u8> = match document.supercompression() {
            Ktx2Supercompression::None => {
                if level.bytes.len() < expected_len {
                    return Err(PortalTextureError::Decode(TextureDecodeError::InvalidImage));
                }
                level.bytes[..expected_len].to_vec()
            }
            #[cfg(not(target_arch = "wasm32"))]
            Ktx2Supercompression::Zstd => {
                let decompressed_len =
                    usize::try_from(level.uncompressed_byte_length).map_err(|_| {
                        PortalTextureError::Decode(TextureDecodeError::DecodedImageExceedsLimit)
                    })?;
                if decompressed_len < expected_len
                    || decompressed_len > PORTAL_TEXTURE_DECODE_LIMITS.max_decoded_bytes
                {
                    return Err(PortalTextureError::Decode(TextureDecodeError::InvalidImage));
                }
                let mut zstd_buf = vec![0u8; decompressed_len];
                zstd::bulk::decompress_to_buffer(level.bytes, &mut zstd_buf)
                    .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
                zstd_buf.truncate(expected_len);
                zstd_buf
            }
            _ => return Ok(None),
        };

        total_bytes = total_bytes.saturating_add(expected_len as u64);
        if total_bytes > PORTAL_TEXTURE_DECODE_LIMITS.max_decoded_bytes as u64 {
            return Err(PortalTextureError::Decode(
                TextureDecodeError::DecodedImageExceedsLimit,
            ));
        }
        mips.push(CompressedMipLevel {
            width: mip_w,
            height: mip_h,
            bytes_per_row,
            block_rows: blocks_y,
            blocks: raw_blocks,
        });
    }

    if mips.is_empty() {
        return Ok(None);
    }

    Ok(Some(CompressedKtx2Payload {
        digest,
        format,
        width: base_w,
        height: base_h,
        color_space: TextureColorSpace::from(document.color_space()),
        total_resident_bytes: total_bytes,
        mips,
    }))
}
