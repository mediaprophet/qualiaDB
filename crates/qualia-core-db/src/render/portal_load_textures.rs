//! PNG/KTX2 ingest for QualiaPortal `load_10d` materials.
//!
//! Texture payloads stay outside `.10d` (HMC/deps). This helper turns caller-
//! supplied encoded bytes into GPU RGBA, or skips when KTX2/BasisU transcode
//! is refused. Decode budgets are caller-owned and separate from the 42 MiB
//! Prolog/`SlgArena` sentinel.

use crate::container_10d::MaterialRecord;
use crate::render::asset_package::HmcTextureResource;
use crate::render::texture_decode::{
    decode_hmc_texture_rgba8_into, inspect_hmc_texture_plan, DecodedTextureInfo, TextureColorSpace,
    TextureDecodeError, TextureDecodeLimits, TextureDecodePlan,
};
use crate::render::texture_ingestion::{
    validate_image_signature, JPEG_SIGNATURE, PNG_SIGNATURE,
};
use crate::render::texture_ktx2::{Ktx2Document, KTX2_IDENTIFIER};
use sha2::{Digest, Sha256};

#[path = "portal_load_textures_compressed.rs"]
mod compressed;
pub use compressed::{CompressedGpuFormat, CompressedKtx2Payload, CompressedMipLevel};

/// Default maximum texture dimension (`4096`, configurable per device tier on `QualiaPortal`).
pub const DEFAULT_MAX_TEXTURE_DIMENSION: u32 = 4096;

/// Portal image decode ceiling (`64 MiB` for `4096 x 4096` RGBA8). Independent of the 42 MiB Prolog sentinel.
pub const PORTAL_TEXTURE_DECODE_LIMITS: TextureDecodeLimits = TextureDecodeLimits {
    max_encoded_bytes: 64 * 1024 * 1024,
    max_width: 4096,
    max_height: 4096,
    max_decoded_bytes: 64 * 1024 * 1024,
};

/// Content-addressed encoded texture ready to bind onto a MAT3/MAT4 slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackedPbrTexture {
    pub digest: [u8; 32],
    pub mime_type: &'static str,
    pub bytes: Vec<u8>,
}

/// Optional albedo + metallic-roughness PNG/KTX2 set for `compile_10d_pbr`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackedPbrSet {
    pub albedo: Option<PackedPbrTexture>,
    pub metallic_roughness: Option<PackedPbrTexture>,
}

impl PackedPbrSet {
    /// Copy packed digests onto unbound (all-zero) material slots.
    pub fn apply_to(&self, material: &mut MaterialRecord) {
        if let Some(albedo) = &self.albedo {
            if material.base_color_texture == [0; 32] {
                material.base_color_texture = albedo.digest;
            }
        }
        if let Some(metallic_roughness) = &self.metallic_roughness {
            if material.metallic_roughness_texture == [0; 32] {
                material.metallic_roughness_texture = metallic_roughness.digest;
            }
        }
    }
}

/// Decoded tightly packed RGBA8 ready for GPU upload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedPortalRgba8 {
    pub digest: [u8; 32],
    pub width: u32,
    pub height: u32,
    pub rgba8: Vec<u8>,
    pub color_space: TextureColorSpace,
}

/// Ingest outcome. Hardware-supported block-compressed KTX2 returns `CompressedKtx2` when requested
/// via [`ingest_portal_texture_for_gpu`]; otherwise block-compressed KTX2 transcodes to `Rgba8`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortalTextureIngest {
    Rgba8(DecodedPortalRgba8),
    CompressedKtx2(CompressedKtx2Payload),
    SkippedTranscode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortalTextureError {
    Empty,
    UnknownFormat,
    Signature,
    Decode(TextureDecodeError),
}

impl std::fmt::Display for PortalTextureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "portal texture: empty payload"),
            Self::UnknownFormat => write!(f, "portal texture: unknown image magic"),
            Self::Signature => write!(f, "portal texture: MIME/magic mismatch"),
            Self::Decode(error) => write!(f, "portal texture: {error}"),
        }
    }
}

impl std::error::Error for PortalTextureError {}

impl From<TextureDecodeError> for PortalTextureError {
    fn from(value: TextureDecodeError) -> Self {
        Self::Decode(value)
    }
}

/// Identify PNG / JPEG / KTX2 / OpenEXR from the file magic. No new container magics.
pub fn detect_texture_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 8 && bytes[..8] == PNG_SIGNATURE {
        Some("image/png")
    } else if bytes.len() >= 12 && bytes[..12] == KTX2_IDENTIFIER {
        Some("image/ktx2")
    } else if bytes.len() >= 4 && bytes[..4] == etalon_render::texture_codec::OPENEXR_MAGIC {
        Some("image/x-exr")
    } else if bytes.len() >= 3 && bytes[..3] == JPEG_SIGNATURE {
        Some("image/jpeg")
    } else {
        None
    }
}

fn pack_one(bytes: &[u8]) -> Result<PackedPbrTexture, PortalTextureError> {
    if bytes.is_empty() {
        return Err(PortalTextureError::Empty);
    }
    let mime_type = detect_texture_mime(bytes).ok_or(PortalTextureError::UnknownFormat)?;
    validate_image_signature(mime_type, bytes).map_err(|_| PortalTextureError::Signature)?;
    Ok(PackedPbrTexture {
        digest: Sha256::digest(bytes).into(),
        mime_type,
        bytes: bytes.to_vec(),
    })
}

/// Hash and signature-check encoded PBR maps. Payloads stay encoded (HMC-shaped).
pub fn pack_pbr_set(
    albedo: Option<&[u8]>,
    metallic_roughness: Option<&[u8]>,
) -> Result<PackedPbrSet, PortalTextureError> {
    Ok(PackedPbrSet {
        albedo: albedo.map(pack_one).transpose()?,
        metallic_roughness: metallic_roughness.map(pack_one).transpose()?,
    })
}

/// Decode PNG/JPEG/KTX2/16-bit OpenEXR to RGBA8 using the default `4096` dimension ceiling.
pub fn ingest_portal_texture(
    mime: Option<&str>,
    bytes: &[u8],
) -> Result<PortalTextureIngest, PortalTextureError> {
    ingest_portal_texture_with_max_dim(mime, bytes, DEFAULT_MAX_TEXTURE_DIMENSION, None)
}

#[cfg(feature = "gpu-runtime")]
fn resolve_basis_hardware_target(
    requested_srgb: bool,
    supported_features: etalon::Features,
) -> Option<(CompressedGpuFormat, basisu::TargetFormat)> {
    if supported_features.contains(etalon::Features::TEXTURE_COMPRESSION_BC) {
        let fmt = if requested_srgb {
            CompressedGpuFormat::Bc7RgbaUnormSrgb
        } else {
            CompressedGpuFormat::Bc7RgbaUnorm
        };
        Some((fmt, basisu::TargetFormat::Bc7Rgba))
    } else if supported_features.contains(etalon::Features::TEXTURE_COMPRESSION_ASTC) {
        let fmt = if requested_srgb {
            CompressedGpuFormat::Astc4x4UnormSrgb
        } else {
            CompressedGpuFormat::Astc4x4Unorm
        };
        Some((fmt, basisu::TargetFormat::Astc4x4Rgba))
    } else if supported_features.contains(etalon::Features::TEXTURE_COMPRESSION_ETC2) {
        let fmt = if requested_srgb {
            CompressedGpuFormat::Etc2Rgb8A8UnormSrgb
        } else {
            CompressedGpuFormat::Etc2Rgb8A8Unorm
        };
        Some((fmt, basisu::TargetFormat::Etc2Rgba))
    } else {
        None
    }
}

#[cfg(feature = "gpu-runtime")]
fn transcode_basis_ktx2_compressed_mips(
    document: &Ktx2Document<'_>,
    raw_bytes: &[u8],
    digest: [u8; 32],
    format: CompressedGpuFormat,
    basis_target: basisu::TargetFormat,
    max_dim: u32,
) -> Result<Option<CompressedKtx2Payload>, PortalTextureError> {
    use etalon_render::texture_codec::transcode::transcode_basis_ktx2_level_to_target;

    if document.pixel_width == 0
        || document.pixel_height == 0
        || document.pixel_width > PORTAL_TEXTURE_DECODE_LIMITS.max_width
        || document.pixel_height > PORTAL_TEXTURE_DECODE_LIMITS.max_height
    {
        return Err(PortalTextureError::Decode(
            TextureDecodeError::DimensionsExceedLimit,
        ));
    }
    let level_count = (document.level_count().max(1)).min(32);
    let base_mip = select_ktx2_resident_base_mip(document, max_dim);
    let base_w = (document.pixel_width >> base_mip).max(1);
    let base_h = (document.pixel_height >> base_mip).max(1);
    if base_w < 4 || base_h < 4 || base_w % 4 != 0 || base_h % 4 != 0 {
        return Ok(None);
    }

    let block_bytes = format.bytes_per_4x4_block();
    let mut mips = Vec::new();
    let mut total_bytes: u64 = 0;
    let mut resolved_space = TextureColorSpace::from(document.dfd_color_space());

    for idx in base_mip..level_count {
        let mip_w = (document.pixel_width >> idx).max(1);
        let mip_h = (document.pixel_height >> idx).max(1);
        if mip_w < 4 || mip_h < 4 || mip_w % 4 != 0 || mip_h % 4 != 0 {
            break;
        }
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
        let remaining = PORTAL_TEXTURE_DECODE_LIMITS
            .max_decoded_bytes
            .saturating_sub(total_bytes as usize);
        if expected_len > remaining {
            return Err(PortalTextureError::Decode(
                TextureDecodeError::DecodedImageExceedsLimit,
            ));
        }
        let (tw, th, blocks, cspace) =
            transcode_basis_ktx2_level_to_target(raw_bytes, idx as u32, basis_target, remaining)
                .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
        if tw != mip_w || th != mip_h || blocks.len() != expected_len {
            return Err(PortalTextureError::Decode(TextureDecodeError::InvalidImage));
        }
        resolved_space = TextureColorSpace::from(cspace);
        total_bytes = total_bytes.saturating_add(expected_len as u64);
        mips.push(CompressedMipLevel {
            width: mip_w,
            height: mip_h,
            bytes_per_row,
            block_rows: blocks_y,
            blocks,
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
        color_space: resolved_space,
        total_resident_bytes: total_bytes,
        mips,
    }))
}

#[cfg(feature = "gpu-runtime")]
fn extract_zstd_compressed_ktx2_mips(
    document: &Ktx2Document<'_>,
    digest: [u8; 32],
    format: CompressedGpuFormat,
    max_dim: u32,
) -> Result<Option<CompressedKtx2Payload>, PortalTextureError> {
    use etalon_render::texture_codec::transcode::decompress_zstd_exact;
    use etalon_render::texture_codec::Ktx2Supercompression;

    if document.supercompression() != Ktx2Supercompression::Zstd {
        return Ok(None);
    }
    if document.pixel_width == 0
        || document.pixel_height == 0
        || document.pixel_width > PORTAL_TEXTURE_DECODE_LIMITS.max_width
        || document.pixel_height > PORTAL_TEXTURE_DECODE_LIMITS.max_height
    {
        return Err(PortalTextureError::Decode(
            TextureDecodeError::DimensionsExceedLimit,
        ));
    }
    let level_count = (document.level_count().max(1)).min(32);
    let base_mip = select_ktx2_resident_base_mip(document, max_dim);
    let base_w = (document.pixel_width >> base_mip).max(1);
    let base_h = (document.pixel_height >> base_mip).max(1);
    if base_w < 4 || base_h < 4 || base_w % 4 != 0 || base_h % 4 != 0 {
        return Ok(None);
    }
    let block_bytes = format.bytes_per_4x4_block();
    let mut mips = Vec::new();
    let mut total_bytes: u64 = 0;

    for idx in base_mip..level_count {
        let mip_w = (document.pixel_width >> idx).max(1);
        let mip_h = (document.pixel_height >> idx).max(1);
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
        let decompressed_len = usize::try_from(level.uncompressed_byte_length).map_err(|_| {
            PortalTextureError::Decode(TextureDecodeError::DecodedImageExceedsLimit)
        })?;
        if decompressed_len < expected_len
            || decompressed_len > PORTAL_TEXTURE_DECODE_LIMITS.max_decoded_bytes
        {
            return Err(PortalTextureError::Decode(TextureDecodeError::InvalidImage));
        }
        let mut raw_blocks = decompress_zstd_exact(
            level.bytes,
            decompressed_len,
            PORTAL_TEXTURE_DECODE_LIMITS.max_decoded_bytes,
        )
        .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
        raw_blocks.truncate(expected_len);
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

/// Inspects `supported_features` (`TEXTURE_COMPRESSION_BC`, `TEXTURE_COMPRESSION_ETC2`,
/// `TEXTURE_COMPRESSION_ASTC`) and returns a `4px` block-aligned [`PortalTextureIngest::CompressedKtx2`]
/// mip chain when natively supported by the GPU adapter (`4–8x` VRAM savings) — including
/// Basis Universal UASTC/ETC1S transcoding and cross-platform Zstd supercompression — falling back
/// seamlessly to [`ingest_portal_texture_with_max_dim`] (`Rgba8` transcode) otherwise.
#[cfg(feature = "gpu-runtime")]
pub fn ingest_portal_texture_for_gpu(
    mime: Option<&str>,
    bytes: &[u8],
    max_dim: u32,
    semantic: Option<etalon_render::texture_codec::CpuTextureMipSemantic>,
    supported_features: etalon::Features,
    requested_srgb: bool,
) -> Result<PortalTextureIngest, PortalTextureError> {
    let effective_max_dim = max_dim.clamp(1, PORTAL_TEXTURE_DECODE_LIMITS.max_width);
    if bytes.is_empty() {
        return Err(PortalTextureError::Empty);
    }
    let mime_type = match mime {
        Some(declared) if !declared.is_empty() => declared,
        _ => detect_texture_mime(bytes).ok_or(PortalTextureError::UnknownFormat)?,
    };
    let clean_mime = mime_type.split(';').next().map(str::trim).unwrap_or("");
    if clean_mime.eq_ignore_ascii_case("image/ktx2") {
        validate_image_signature(mime_type, bytes).map_err(|_| PortalTextureError::Signature)?;
        let document = Ktx2Document::parse(bytes)
            .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        if etalon_render::texture_codec::transcode::is_basis_universal_ktx2(&document) {
            if let Some((comp_fmt, basis_target)) =
                resolve_basis_hardware_target(requested_srgb, supported_features)
            {
                if let Some(payload) = transcode_basis_ktx2_compressed_mips(
                    &document,
                    bytes,
                    digest,
                    comp_fmt,
                    basis_target,
                    effective_max_dim,
                )? {
                    return Ok(PortalTextureIngest::CompressedKtx2(payload));
                }
            }
            return ingest_portal_texture_with_max_dim(mime, bytes, max_dim, semantic);
        }
        // Note: role 1 (`Normal`) with 2-channel BC5/EAC_RG11 requires 3-channel tangent Z in
        // `mesh.wgsl` (`sample.xyz * 2.0 - 1.0`), so 2-channel BC5/EAC normal maps transcode to
        // Z-reconstructed RGBA8 when `semantic == Some(CpuTextureMipSemantic::Normal)` while
        // BC7/BC3/BC1/ETC2_RGBA/ASTC_4x4 and linear data maps upload natively compressed!
        let is_two_channel_normal = matches!(
            semantic,
            Some(etalon_render::texture_codec::CpuTextureMipSemantic::Normal)
        ) && matches!(document.vk_format, 139..=142 | 153..=156);
        if !is_two_channel_normal {
            if let Some(comp_fmt) = compressed::resolve_supported_compressed_format(
                document.vk_format,
                requested_srgb,
                supported_features,
            ) {
                if let Some(payload) = compressed::extract_compressed_ktx2_mips(
                    &document,
                    digest,
                    comp_fmt,
                    effective_max_dim,
                )? {
                    return Ok(PortalTextureIngest::CompressedKtx2(payload));
                }
                if let Some(payload) = extract_zstd_compressed_ktx2_mips(
                    &document,
                    digest,
                    comp_fmt,
                    effective_max_dim,
                )? {
                    return Ok(PortalTextureIngest::CompressedKtx2(payload));
                }
            }
        }
    }
    ingest_portal_texture_with_max_dim(mime, bytes, max_dim, semantic)
}

/// Decode PNG/JPEG/KTX2/16-bit OpenEXR to RGBA8, selecting the resident KTX2 mip window for
/// `max_dim` and box-downsampling oversized RGBA8 surfaces (preserving alpha-mask coverage) before
/// GPU upload.
pub fn ingest_portal_texture_with_max_dim(
    mime: Option<&str>,
    bytes: &[u8],
    max_dim: u32,
    semantic: Option<etalon_render::texture_codec::CpuTextureMipSemantic>,
) -> Result<PortalTextureIngest, PortalTextureError> {
    let effective_max_dim = max_dim.clamp(1, PORTAL_TEXTURE_DECODE_LIMITS.max_width);
    if bytes.is_empty() {
        return Err(PortalTextureError::Empty);
    }
    let mime_type = match mime {
        Some(declared) if !declared.is_empty() => declared,
        _ => detect_texture_mime(bytes).ok_or(PortalTextureError::UnknownFormat)?,
    };
    validate_image_signature(mime_type, bytes).map_err(|_| PortalTextureError::Signature)?;
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    let clean_mime = mime_type.split(';').next().map(str::trim).unwrap_or("");
    if clean_mime.eq_ignore_ascii_case("image/x-exr") || clean_mime.eq_ignore_ascii_case("image/exr")
    {
        let exr = etalon_render::texture_codec::decode_exr_half_rgba(bytes)
            .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
        let rgba8 = etalon_render::texture_codec::exr_half_to_rgba8_srgb(&exr);
        let mut decoded = DecodedPortalRgba8 {
            digest,
            width: exr.width,
            height: exr.height,
            rgba8,
            color_space: TextureColorSpace::Srgb,
        };
        downsample_decoded_rgba8_to_max_dim(&mut decoded, effective_max_dim, semantic)?;
        return Ok(PortalTextureIngest::Rgba8(decoded));
    }
    let resource = HmcTextureResource {
        digest,
        mime_type,
        bytes,
    };

    let mut ktx2_doc = None;
    if clean_mime.eq_ignore_ascii_case("image/ktx2") {
        // Structural parse first so a corrupt KTX2 is a decode error, not a skip.
        let document = Ktx2Document::parse(bytes)
            .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
        ktx2_doc = Some(document);
    }

    let mut decoded = match inspect_hmc_texture_plan(&resource, PORTAL_TEXTURE_DECODE_LIMITS)? {
        TextureDecodePlan::RequiresTranscode(_) => {
            let Some(document) = ktx2_doc.as_ref() else {
                return Ok(PortalTextureIngest::SkippedTranscode);
            };
            match transcode_ktx2_resident_window(document, bytes, digest, effective_max_dim)? {
                Some(transcoded) => transcoded,
                None => return Ok(PortalTextureIngest::SkippedTranscode),
            }
        }
        TextureDecodePlan::DecodeRgba8 {
            info,
            scratch_bytes,
        } => {
            if let Some(document) = ktx2_doc.as_ref() {
                if let Some(mip_decoded) =
                    try_decode_uncompressed_ktx2_resident_mip(document, digest, effective_max_dim)
                {
                    mip_decoded
                } else {
                    decode_rgba8(&resource, digest, info, scratch_bytes)?
                }
            } else {
                decode_rgba8(&resource, digest, info, scratch_bytes)?
            }
        }
    };
    downsample_decoded_rgba8_to_max_dim(&mut decoded, effective_max_dim, semantic)?;
    Ok(PortalTextureIngest::Rgba8(decoded))
}

fn select_ktx2_resident_base_mip(document: &Ktx2Document<'_>, max_dim: u32) -> usize {
    let level_count = (document.level_count().max(1) as usize).min(32);
    for idx in 0..level_count {
        let w = (document.pixel_width >> idx).max(1);
        let h = (document.pixel_height >> idx).max(1);
        if w <= max_dim && h <= max_dim {
            return idx;
        }
    }
    level_count - 1
}

fn try_decode_uncompressed_ktx2_resident_mip(
    document: &Ktx2Document<'_>,
    digest: [u8; 32],
    max_dim: u32,
) -> Option<DecodedPortalRgba8> {
    use etalon_render::texture_codec::{
        Ktx2Supercompression, VK_FORMAT_R8G8B8A8_SRGB, VK_FORMAT_R8G8B8A8_UNORM,
    };
    if document.supercompression() != Ktx2Supercompression::None {
        return None;
    }
    if document.vk_format != VK_FORMAT_R8G8B8A8_SRGB
        && document.vk_format != VK_FORMAT_R8G8B8A8_UNORM
    {
        return None;
    }
    let base_mip = select_ktx2_resident_base_mip(document, max_dim);
    if base_mip == 0 {
        return None;
    }
    let level = document.level(base_mip)?;
    let width = (document.pixel_width >> base_mip).max(1);
    let height = (document.pixel_height >> base_mip).max(1);
    let needed = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if needed > PORTAL_TEXTURE_DECODE_LIMITS.max_decoded_bytes || level.bytes.len() < needed {
        return None;
    }
    Some(DecodedPortalRgba8 {
        digest,
        width,
        height,
        rgba8: level.bytes[..needed].to_vec(),
        color_space: TextureColorSpace::from(document.color_space()),
    })
}

fn transcode_ktx2_resident_window(
    document: &Ktx2Document<'_>,
    raw_bytes: &[u8],
    digest: [u8; 32],
    max_dim: u32,
) -> Result<Option<DecodedPortalRgba8>, PortalTextureError> {
    use etalon_render::texture_codec::transcode::{
        decompress_zstd_exact, is_basis_universal_ktx2, transcode_basis_ktx2_level_into,
    };
    use etalon_render::texture_codec::{
        decode_bc5_image_into, decode_compressed_image_to_rgba8, decode_eac_rg11_image_into,
        transcode_ktx2_into, CompressedBlockFormat, Ktx2Supercompression, TranscodeTargetFormat,
        VK_FORMAT_R8G8B8A8_SRGB, VK_FORMAT_R8G8B8A8_UNORM,
    };

    if document.pixel_width == 0
        || document.pixel_height == 0
        || document.pixel_width > PORTAL_TEXTURE_DECODE_LIMITS.max_width
        || document.pixel_height > PORTAL_TEXTURE_DECODE_LIMITS.max_height
    {
        return Err(PortalTextureError::Decode(
            TextureDecodeError::DimensionsExceedLimit,
        ));
    }
    let base_mip = select_ktx2_resident_base_mip(document, max_dim);
    let mip_w = (document.pixel_width >> base_mip).max(1);
    let mip_h = (document.pixel_height >> base_mip).max(1);
    let rgba8_len = (mip_w as usize)
        .checked_mul(mip_h as usize)
        .and_then(|p| p.checked_mul(4))
        .ok_or(PortalTextureError::Decode(
            TextureDecodeError::DecodedImageExceedsLimit,
        ))?;
    if rgba8_len > PORTAL_TEXTURE_DECODE_LIMITS.max_decoded_bytes {
        return Err(PortalTextureError::Decode(
            TextureDecodeError::DecodedImageExceedsLimit,
        ));
    }

    // Basis Universal KTX2 (UASTC uncompressed/Zstd and ETC1S BasisLZ) -> exact RGBA8 on all targets.
    if is_basis_universal_ktx2(document) {
        let mut output = vec![0u8; rgba8_len];
        let info = transcode_basis_ktx2_level_into(
            raw_bytes,
            base_mip as u32,
            TranscodeTargetFormat::Rgba8,
            &mut output,
        )
        .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
        if info.width != mip_w || info.height != mip_h || info.output_bytes != rgba8_len {
            return Err(PortalTextureError::Decode(TextureDecodeError::InvalidImage));
        }
        return Ok(Some(DecodedPortalRgba8 {
            digest,
            width: mip_w,
            height: mip_h,
            rgba8: output,
            color_space: TextureColorSpace::from(info.color_space),
        }));
    }

    let Some(level) = document.level(base_mip) else {
        return Err(PortalTextureError::Decode(TextureDecodeError::InvalidImage));
    };

    let zstd_scratch: Vec<u8>;
    let uncompressed_blocks: &[u8] = match document.supercompression() {
        Ktx2Supercompression::None => level.bytes,
        Ktx2Supercompression::Zstd => {
            let decompressed_len = usize::try_from(level.uncompressed_byte_length).map_err(|_| {
                PortalTextureError::Decode(TextureDecodeError::DecodedImageExceedsLimit)
            })?;
            if decompressed_len == 0
                || decompressed_len > PORTAL_TEXTURE_DECODE_LIMITS.max_decoded_bytes
            {
                return Err(PortalTextureError::Decode(
                    TextureDecodeError::DecodedImageExceedsLimit,
                ));
            }
            zstd_scratch = decompress_zstd_exact(
                level.bytes,
                decompressed_len,
                PORTAL_TEXTURE_DECODE_LIMITS.max_decoded_bytes,
            )
            .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
            &zstd_scratch
        }
        _ => return Ok(None),
    };

    // Zstd-supercompressed RGBA8 KTX2 (required on wasm32 where inspect_hmc_texture_plan routes Zstd here).
    if document.vk_format == VK_FORMAT_R8G8B8A8_UNORM
        || document.vk_format == VK_FORMAT_R8G8B8A8_SRGB
    {
        if uncompressed_blocks.len() != rgba8_len {
            return Err(PortalTextureError::Decode(TextureDecodeError::InvalidImage));
        }
        return Ok(Some(DecodedPortalRgba8 {
            digest,
            width: mip_w,
            height: mip_h,
            rgba8: uncompressed_blocks.to_vec(),
            color_space: TextureColorSpace::from(document.color_space()),
        }));
    }

    if let Some(block_format) = CompressedBlockFormat::from_vk_format(document.vk_format) {
        let mut output = vec![0u8; rgba8_len];
        if base_mip == 0 && document.supercompression() == Ktx2Supercompression::None {
            let mut empty_scratch = [];
            transcode_ktx2_into(
                raw_bytes,
                TranscodeTargetFormat::Rgba8,
                &mut output,
                &mut empty_scratch,
            )
            .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
        } else {
            decode_compressed_image_to_rgba8(
                uncompressed_blocks,
                mip_w,
                mip_h,
                block_format,
                &mut output,
            )
            .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
        }
        return Ok(Some(DecodedPortalRgba8 {
            digest,
            width: mip_w,
            height: mip_h,
            rgba8: output,
            color_space: TextureColorSpace::from(document.color_space()),
        }));
    }

    // Dual-channel BC5 (139/141 UNORM, 140/142 SNORM) normal maps -> tangent-space RGBA8.
    if matches!(document.vk_format, 139..=142) {
        let mut rg8 = vec![0u8; (mip_w as usize) * (mip_h as usize) * 2];
        decode_bc5_image_into(uncompressed_blocks, mip_w, mip_h, &mut rg8)
            .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
        let mut output = vec![0u8; rgba8_len];
        for (pair, dst) in rg8.chunks_exact(2).zip(output.chunks_exact_mut(4)) {
            let nx = (f32::from(pair[0]) / 255.0) * 2.0 - 1.0;
            let ny = (f32::from(pair[1]) / 255.0) * 2.0 - 1.0;
            let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
            dst[0] = pair[0];
            dst[1] = pair[1];
            dst[2] = ((nz * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            dst[3] = 255;
        }
        return Ok(Some(DecodedPortalRgba8 {
            digest,
            width: mip_w,
            height: mip_h,
            rgba8: output,
            color_space: TextureColorSpace::Linear,
        }));
    }

    // Dual-channel EAC RG11 (153 UNORM / 154 SNORM) normal maps -> tangent-space RGBA8.
    if document.vk_format == 153 || document.vk_format == 154 {
        let mut rg11 = vec![[0u16; 2]; (mip_w as usize) * (mip_h as usize)];
        decode_eac_rg11_image_into(uncompressed_blocks, mip_w, mip_h, &mut rg11)
            .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
        let mut output = vec![0u8; rgba8_len];
        for (pair, dst) in rg11.iter().zip(output.chunks_exact_mut(4)) {
            let r_norm = (f32::from(pair[0]) / 2047.0).clamp(0.0, 1.0);
            let g_norm = (f32::from(pair[1]) / 2047.0).clamp(0.0, 1.0);
            let nx = r_norm * 2.0 - 1.0;
            let ny = g_norm * 2.0 - 1.0;
            let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
            dst[0] = (r_norm * 255.0).round() as u8;
            dst[1] = (g_norm * 255.0).round() as u8;
            dst[2] = ((nz * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            dst[3] = 255;
        }
        return Ok(Some(DecodedPortalRgba8 {
            digest,
            width: mip_w,
            height: mip_h,
            rgba8: output,
            color_space: TextureColorSpace::Linear,
        }));
    }

    Ok(None)
}

fn has_translucent_or_masked_alpha(rgba8: &[u8]) -> bool {
    let mut has_transparent = false;
    let mut has_opaque = false;
    for px in rgba8.chunks_exact(4) {
        if px[3] < 245 {
            has_transparent = true;
        }
        if px[3] >= 90 {
            has_opaque = true;
        }
        if has_transparent && has_opaque {
            return true;
        }
    }
    false
}

fn downsample_decoded_rgba8_to_max_dim(
    decoded: &mut DecodedPortalRgba8,
    max_dim: u32,
    semantic: Option<etalon_render::texture_codec::CpuTextureMipSemantic>,
) -> Result<(), PortalTextureError> {
    use etalon_render::texture_codec::{
        downsample_alpha_mask_level_into, downsample_rgba8_level_into, CpuTextureMipSemantic,
    };

    let max_dim = max_dim.max(1);
    if decoded.width <= max_dim && decoded.height <= max_dim {
        return Ok(());
    }
    let resolved_semantic = match semantic {
        Some(s) => s,
        None => {
            if decoded.color_space == TextureColorSpace::Linear {
                CpuTextureMipSemantic::LinearData
            } else if has_translucent_or_masked_alpha(&decoded.rgba8) {
                CpuTextureMipSemantic::AlphaMask { cutoff: 0.35 }
            } else {
                CpuTextureMipSemantic::Color
            }
        }
    };

    if let CpuTextureMipSemantic::AlphaMask { cutoff } = resolved_semantic {
        let safe_cutoff = if cutoff.is_finite() {
            cutoff.clamp(0.01, 0.99)
        } else {
            0.35
        };
        let authored_base = decoded.rgba8.clone();
        let base_w = decoded.width;
        let base_h = decoded.height;
        while decoded.width > max_dim || decoded.height > max_dim {
            let next_w = (decoded.width / 2).max(1);
            let next_h = (decoded.height / 2).max(1);
            if next_w == decoded.width && next_h == decoded.height {
                break;
            }
            let mut next_buf = vec![0u8; (next_w as usize) * (next_h as usize) * 4];
            downsample_alpha_mask_level_into(
                &authored_base,
                base_w,
                base_h,
                &decoded.rgba8,
                decoded.width,
                decoded.height,
                safe_cutoff,
                &mut next_buf,
            )
            .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
            decoded.width = next_w;
            decoded.height = next_h;
            decoded.rgba8 = next_buf;
        }
    } else {
        while decoded.width > max_dim || decoded.height > max_dim {
            let next_w = (decoded.width / 2).max(1);
            let next_h = (decoded.height / 2).max(1);
            if next_w == decoded.width && next_h == decoded.height {
                break;
            }
            let mut next_buf = vec![0u8; (next_w as usize) * (next_h as usize) * 4];
            downsample_rgba8_level_into(
                &decoded.rgba8,
                decoded.width,
                decoded.height,
                resolved_semantic,
                &mut next_buf,
            )
            .map_err(|_| PortalTextureError::Decode(TextureDecodeError::InvalidImage))?;
            decoded.width = next_w;
            decoded.height = next_h;
            decoded.rgba8 = next_buf;
        }
    }
    Ok(())
}

fn decode_rgba8(
    resource: &HmcTextureResource<'_>,
    digest: [u8; 32],
    info: DecodedTextureInfo,
    scratch_bytes: usize,
) -> Result<DecodedPortalRgba8, PortalTextureError> {
    let mut output = vec![0; info.rgba8_bytes];
    let mut scratch = vec![0; scratch_bytes];
    let decoded = decode_hmc_texture_rgba8_into(
        resource,
        PORTAL_TEXTURE_DECODE_LIMITS,
        &mut output,
        &mut scratch,
    )?;
    Ok(DecodedPortalRgba8 {
        digest,
        width: decoded.width,
        height: decoded.height,
        rgba8: output,
        color_space: decoded.color_space,
    })
}

/// True when `digest` occupies any MAT texture slot.
pub fn material_references_digest(material: &MaterialRecord, digest: [u8; 32]) -> bool {
    digest != [0; 32]
        && (material.base_color_texture == digest
            || material.normal_texture == digest
            || material.metallic_roughness_texture == digest
            || material.occlusion_texture == digest
            || material.emissive_texture == digest
            || material.stylized_ramp_texture == digest)
}

pub use crate::render::material_compile::compile_10d_pbr;

#[cfg(feature = "gpu-runtime")]
fn gpu_color_space(
    decoded: TextureColorSpace,
    fallback: crate::render::gpu::TextureColorSpace,
) -> crate::render::gpu::TextureColorSpace {
    match decoded {
        TextureColorSpace::Linear => crate::render::gpu::TextureColorSpace::Linear,
        TextureColorSpace::Srgb => crate::render::gpu::TextureColorSpace::Srgb,
        TextureColorSpace::Unknown => fallback,
    }
}

#[cfg(feature = "gpu-runtime")]
fn slot_for_digest(
    materials: &[MaterialRecord],
    digest: [u8; 32],
) -> (
    crate::render::gpu::TextureColorSpace,
    crate::render::gpu::TextureMipSemantic,
) {
    use crate::container_10d::OpacityMode;
    use crate::render::gpu::{TextureColorSpace, TextureMipSemantic};
    for material in materials {
        if material.base_color_texture == digest {
            let mip = if material.opacity_mode == OpacityMode::Mask {
                TextureMipSemantic::alpha_mask(material.alpha_cutoff)
                    .unwrap_or(TextureMipSemantic::Color)
            } else {
                TextureMipSemantic::Color
            };
            return (TextureColorSpace::Srgb, mip);
        }
        if material.emissive_texture == digest || material.stylized_ramp_texture == digest {
            return (TextureColorSpace::Srgb, TextureMipSemantic::Color);
        }
        if material.normal_texture == digest {
            return (TextureColorSpace::Linear, TextureMipSemantic::Normal);
        }
        if material.metallic_roughness_texture == digest || material.occlusion_texture == digest
        {
            return (TextureColorSpace::Linear, TextureMipSemantic::LinearData);
        }
    }
    (TextureColorSpace::Srgb, TextureMipSemantic::Color)
}

/// Upload decoded RGBA into the TextureResidency ledger (not the Prolog sentinel).
#[cfg(feature = "gpu-runtime")]
pub fn upload_portal_texture_rgba8(
    gpu: &mut crate::render::gpu::PortalGpu,
    materials: &[MaterialRecord],
    decoded: &DecodedPortalRgba8,
) -> Result<(), String> {
    let (fallback_space, semantic) = slot_for_digest(materials, decoded.digest);
    gpu.upload_resident_texture_rgba8_with_mips(
        decoded.digest,
        gpu_color_space(decoded.color_space, fallback_space),
        semantic,
        decoded.width,
        decoded.height,
        &decoded.rgba8,
    )
    .map_err(|error| format!("portal texture upload: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use etalon_render::texture_codec::CpuTextureMipSemantic;

    #[test]
    fn limits_admit_64_mib_and_box_downsample_preserves_alpha_coverage() {
        assert_eq!(PORTAL_TEXTURE_DECODE_LIMITS.max_decoded_bytes, 64 * 1024 * 1024);
        assert!(PORTAL_TEXTURE_DECODE_LIMITS.max_encoded_bytes >= 32 * 1024 * 1024);

        // Build a 16x16 circular foliage leaf mask (~44% covered, with soft edge texels).
        let mut pixels = vec![0u8; 16 * 16 * 4];
        let mut base_covered = 0usize;
        for y in 0..16usize {
            for x in 0..16usize {
                let idx = (y * 16 + x) * 4;
                let dx = (x as f32 + 0.5) - 8.0;
                let dy = (y as f32 + 0.5) - 8.0;
                let dist = (dx * dx + dy * dy).sqrt();
                let alpha = ((6.2 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
                if f32::from(alpha) / 255.0 >= 0.5 {
                    base_covered += 1;
                }
                pixels[idx] = 60;
                pixels[idx + 1] = 180;
                pixels[idx + 2] = 70;
                pixels[idx + 3] = alpha;
            }
        }
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, 16, 16);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().expect("png header");
            writer.write_image_data(&pixels).expect("png data");
        }

        let res = ingest_portal_texture_with_max_dim(
            Some("image/png"),
            &png_bytes,
            4,
            Some(CpuTextureMipSemantic::AlphaMask { cutoff: 0.5 }),
        )
        .expect("downsample alpha-masked PNG");
        let PortalTextureIngest::Rgba8(decoded) = res else {
            panic!("expected Rgba8");
        };
        assert_eq!((decoded.width, decoded.height), (4, 4));
        let expected_4x4 = ((base_covered as f32 / 256.0) * 16.0).round() as usize;
        let covered_after = decoded
            .rgba8
            .chunks_exact(4)
            .filter(|px| f32::from(px[3]) / 255.0 >= 0.5)
            .count();
        assert!(
            covered_after.abs_diff(expected_4x4) <= 2,
            "expected ~{expected_4x4}/16 covered pixels after 4x downsample, got {covered_after}"
        );
    }

    #[test]
    fn ktx2_bc1_pyramid_transcodes_resident_mip_window_to_rgba8() {
        // Construct a 2-level BC1_RGBA_SRGB_BLOCK (vk_format = 134) KTX2 container:
        // Level 0: 8x8 (4 BC1 blocks = 32 bytes), Level 1: 4x4 (1 BC1 block = 8 bytes).
        // Header (80 B) + 2 level entries (48 B = 128 B) + DFD (28 B -> 156 B, pad to 160 B)
        // + Level 1 at 160..168 (solid green) + Level 0 at 168..200 (solid red).
        let mut bytes = vec![0u8; 200];
        bytes[..12].copy_from_slice(&KTX2_IDENTIFIER);
        bytes[12..16].copy_from_slice(&134u32.to_le_bytes()); // VK_FORMAT_BC1_RGBA_SRGB_BLOCK
        bytes[16..20].copy_from_slice(&1u32.to_le_bytes()); // typeSize = 1
        bytes[20..24].copy_from_slice(&8u32.to_le_bytes()); // width = 8
        bytes[24..28].copy_from_slice(&8u32.to_le_bytes()); // height = 8
        bytes[36..40].copy_from_slice(&1u32.to_le_bytes()); // faceCount = 1
        bytes[40..44].copy_from_slice(&2u32.to_le_bytes()); // levelCount = 2
        bytes[48..52].copy_from_slice(&128u32.to_le_bytes()); // dfdByteOffset = 128
        bytes[52..56].copy_from_slice(&28u32.to_le_bytes()); // dfdByteLength = 28

        // Level 0 (8x8 = 32 B at offset 168)
        bytes[80..88].copy_from_slice(&168u64.to_le_bytes());
        bytes[88..96].copy_from_slice(&32u64.to_le_bytes());
        bytes[96..104].copy_from_slice(&32u64.to_le_bytes());
        // Level 1 (4x4 = 8 B at offset 160)
        bytes[104..112].copy_from_slice(&160u64.to_le_bytes());
        bytes[112..120].copy_from_slice(&8u64.to_le_bytes());
        bytes[120..128].copy_from_slice(&8u64.to_le_bytes());

        // Minimal valid DFD header (28 bytes total, descriptorBlockSize = 24, transfer = SRGB = 2)
        bytes[128..132].copy_from_slice(&28u32.to_le_bytes());
        bytes[136..140].copy_from_slice(&((24u32 << 16) | 2).to_le_bytes());

        // Level 1 (4x4): solid green RGB565 (0x07E0), all indices = 0 -> green (0, 255, 0, 255)
        let green_block: [u8; 8] = [0xE0, 0x07, 0x00, 0x00, 0, 0, 0, 0];
        bytes[160..168].copy_from_slice(&green_block);
        // Level 0 (8x8): 4 blocks of solid red RGB565 (0xF800)
        let red_block: [u8; 8] = [0x00, 0xF8, 0x00, 0x00, 0, 0, 0, 0];
        for b in 0..4 {
            bytes[168 + b * 8..176 + b * 8].copy_from_slice(&red_block);
        }

        // With max_dim = 4, must transcode Level 1 (4x4 green) directly!
        let mip1 = ingest_portal_texture_with_max_dim(Some("image/ktx2"), &bytes, 4, None)
            .expect("BC1 mip 1 transcode");
        let PortalTextureIngest::Rgba8(tex1) = mip1 else {
            panic!("expected transcoded Rgba8, got {mip1:?}");
        };
        assert_eq!((tex1.width, tex1.height), (4, 4));
        assert_eq!(&tex1.rgba8[..4], &[0, 255, 0, 255]);

        // With default max_dim = 4096, must transcode Level 0 (8x8 red)!
        let mip0 = ingest_portal_texture(Some("image/ktx2"), &bytes).expect("BC1 mip 0 transcode");
        let PortalTextureIngest::Rgba8(tex0) = mip0 else {
            panic!("expected transcoded Rgba8, got {mip0:?}");
        };
        assert_eq!((tex0.width, tex0.height), (8, 8));
        assert_eq!(&tex0.rgba8[..4], &[255, 0, 0, 255]);
    }

    fn build_uastc_2level_8x8_ktx2(
        mip0_rgba: [u8; 4],
        mip1_rgba: [u8; 4],
        zstd_compress: bool,
    ) -> Vec<u8> {
        let solid = |c: [u8; 4]| -> [u8; 16] {
            let bits: u128 = 0x17u128
                | (u128::from(c[0]) << 5)
                | (u128::from(c[1]) << 13)
                | (u128::from(c[2]) << 21)
                | (u128::from(c[3]) << 29);
            bits.to_le_bytes()
        };
        let mut raw_m0 = Vec::with_capacity(64);
        let b0 = solid(mip0_rgba);
        for _ in 0..4 {
            raw_m0.extend_from_slice(&b0);
        }
        let raw_m1 = solid(mip1_rgba).to_vec();
        let (p0, p1) = if zstd_compress {
            (
                ruzstd::encoding::compress_to_vec(&raw_m0[..], ruzstd::encoding::CompressionLevel::Fastest),
                ruzstd::encoding::compress_to_vec(&raw_m1[..], ruzstd::encoding::CompressionLevel::Fastest),
            )
        } else {
            (raw_m0.clone(), raw_m1.clone())
        };
        let dfd_ofs = 128usize; // 80 header + 2 * 24 level entries
        let dfd_len = 44usize;
        let l1_ofs = dfd_ofs + dfd_len; // 172 (4-byte aligned, zero pad)
        let l0_ofs = l1_ofs + p1.len();
        let mut bytes = vec![0u8; l0_ofs + p0.len()];
        bytes[..12].copy_from_slice(&KTX2_IDENTIFIER);
        bytes[12..16].copy_from_slice(&0u32.to_le_bytes());
        bytes[16..20].copy_from_slice(&1u32.to_le_bytes());
        bytes[20..24].copy_from_slice(&8u32.to_le_bytes());
        bytes[24..28].copy_from_slice(&8u32.to_le_bytes());
        bytes[36..40].copy_from_slice(&1u32.to_le_bytes());
        bytes[40..44].copy_from_slice(&2u32.to_le_bytes());
        bytes[44..48].copy_from_slice(&(if zstd_compress { 2u32 } else { 0u32 }).to_le_bytes());
        bytes[48..52].copy_from_slice(&(dfd_ofs as u32).to_le_bytes());
        bytes[52..56].copy_from_slice(&(dfd_len as u32).to_le_bytes());
        // Level 0 (8x8 = 64 B uncompressed)
        bytes[80..88].copy_from_slice(&(l0_ofs as u64).to_le_bytes());
        bytes[88..96].copy_from_slice(&(p0.len() as u64).to_le_bytes());
        bytes[96..104].copy_from_slice(&(raw_m0.len() as u64).to_le_bytes());
        // Level 1 (4x4 = 16 B uncompressed)
        bytes[104..112].copy_from_slice(&(l1_ofs as u64).to_le_bytes());
        bytes[112..120].copy_from_slice(&(p1.len() as u64).to_le_bytes());
        bytes[120..128].copy_from_slice(&(raw_m1.len() as u64).to_le_bytes());
        // 44-byte UASTC sRGB DFD
        bytes[dfd_ofs..dfd_ofs + 4].copy_from_slice(&44u32.to_le_bytes());
        bytes[dfd_ofs + 8..dfd_ofs + 12].copy_from_slice(&((40u32 << 16) | 2).to_le_bytes());
        let dfd_bits = 166u32 | (1u32 << 8) | (2u32 << 16);
        bytes[dfd_ofs + 12..dfd_ofs + 16].copy_from_slice(&dfd_bits.to_le_bytes());
        bytes[dfd_ofs + 16..dfd_ofs + 20].copy_from_slice(&0x0000_0303u32.to_le_bytes());
        bytes[dfd_ofs + 20..dfd_ofs + 24].copy_from_slice(&16u32.to_le_bytes());
        bytes[dfd_ofs + 28..dfd_ofs + 32].copy_from_slice(&((127u32 << 16) | (3u32 << 24)).to_le_bytes());
        bytes[dfd_ofs + 40..dfd_ofs + 44].copy_from_slice(&u32::MAX.to_le_bytes());
        bytes[l1_ofs..l1_ofs + p1.len()].copy_from_slice(&p1);
        bytes[l0_ofs..l0_ofs + p0.len()].copy_from_slice(&p0);
        bytes
    }

    #[test]
    fn ktx2_uastc_and_zstd_uastc_transcode_resident_mips_and_hardware_blocks() {
        let red = [220u8, 30, 40, 255];
        let green = [25u8, 210, 60, 255];
        for zstd_compress in [false, true] {
            let bytes = build_uastc_2level_8x8_ktx2(red, green, zstd_compress);
            let mip1 = ingest_portal_texture_with_max_dim(Some("image/ktx2"), &bytes, 4, None)
                .expect("UASTC mip 1 transcode");
            let PortalTextureIngest::Rgba8(tex1) = mip1 else {
                panic!("expected Rgba8, got {mip1:?}");
            };
            assert_eq!((tex1.width, tex1.height), (4, 4));
            assert_eq!(&tex1.rgba8[..4], &green);

            let mip0 = ingest_portal_texture(Some("image/ktx2"), &bytes).expect("UASTC mip 0");
            let PortalTextureIngest::Rgba8(tex0) = mip0 else {
                panic!("expected Rgba8, got {mip0:?}");
            };
            assert_eq!((tex0.width, tex0.height), (8, 8));
            assert_eq!(&tex0.rgba8[..4], &red);

            #[cfg(feature = "gpu-runtime")]
            {
                let bc = ingest_portal_texture_for_gpu(
                    Some("image/ktx2"),
                    &bytes,
                    4096,
                    None,
                    etalon::Features::TEXTURE_COMPRESSION_BC,
                    true,
                )
                .expect("UASTC -> BC7 hardware transcode");
                let PortalTextureIngest::CompressedKtx2(payload) = bc else {
                    panic!("expected CompressedKtx2 BC7, got {bc:?}");
                };
                assert_eq!(payload.format, CompressedGpuFormat::Bc7RgbaUnormSrgb);
                assert_eq!((payload.width, payload.height), (8, 8));
                assert_eq!(payload.mips.len(), 2);

                let astc = ingest_portal_texture_for_gpu(
                    Some("image/ktx2"),
                    &bytes,
                    4096,
                    None,
                    etalon::Features::TEXTURE_COMPRESSION_ASTC,
                    false,
                )
                .expect("UASTC -> ASTC 4x4 hardware transcode");
                let PortalTextureIngest::CompressedKtx2(astc_payload) = astc else {
                    panic!("expected CompressedKtx2 ASTC, got {astc:?}");
                };
                assert_eq!(astc_payload.format, CompressedGpuFormat::Astc4x4Unorm);

                let fallback = ingest_portal_texture_for_gpu(
                    Some("image/ktx2"),
                    &bytes,
                    4096,
                    None,
                    etalon::Features::empty(),
                    true,
                )
                .expect("UASTC fallback to RGBA8 when GPU has no compressed features");
                assert!(matches!(fallback, PortalTextureIngest::Rgba8(_)));
            }
        }
    }
}
