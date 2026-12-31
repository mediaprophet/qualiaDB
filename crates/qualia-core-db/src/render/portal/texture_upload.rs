// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Content-addressed encoded texture admission for compiled PBR scene leaves.
//!
//! Decodes/transcodes PNG, JPEG, OpenEXR, and KTX2 (UASTC/BC/ETC2/ASTC/RGBA8) textures
//! capped by the active Anvil hardware profile tier (`512` H0, `1024` H1–H3, `2048` H4–H5,
//! `4096` H6), uploads `role=1` (normal) and `role=2` (ORM) into linear `Rgba8Unorm` GPU
//! views, and fails closed (`Err`) on digest mismatch, corrupt payloads, or unsupported KTX2.

use crate::render::portal_load_textures::{
    ingest_portal_texture_with_max_dim, DecodedPortalRgba8, PortalTextureIngest,
    DEFAULT_MAX_TEXTURE_DIMENSION, PORTAL_TEXTURE_DECODE_LIMITS,
};
use etalon_render::texture_codec::CpuTextureMipSemantic;
use sha2::{Digest, Sha256};

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
use super::QualiaPortal;
#[cfg(all(target_arch = "wasm32", feature = "portal"))]
use crate::render::gpu::{TextureColorSpace, TextureMipSemantic};
#[cfg(all(target_arch = "wasm32", feature = "portal"))]
use wasm_bindgen::prelude::*;

/// Returns the canonical Anvil hardware profile texture dimension ceiling:
/// `512` (`H0`), `1024` (`H1`–`H3`), `2048` (`H4`–`H5`), and `4096` (`H6`+).
#[inline]
pub const fn anvil_tier_max_texture_dimension(tier: u8) -> u32 {
    match tier {
        0 => 512,
        1..=3 => 1024,
        4..=5 => 2048,
        _ => 4096,
    }
}

/// Resolves the effective texture upload cap from the active Anvil tier (when set)
/// and the portal's configured `max_texture_dimension`.
#[inline]
pub fn effective_portal_texture_cap(active_tier: Option<u8>, configured_max_dim: u32) -> u32 {
    let configured = if configured_max_dim == 0 {
        DEFAULT_MAX_TEXTURE_DIMENSION
    } else {
        configured_max_dim.clamp(16, PORTAL_TEXTURE_DECODE_LIMITS.max_width)
    };
    match active_tier {
        Some(tier) => anvil_tier_max_texture_dimension(tier)
            .min(configured)
            .clamp(16, PORTAL_TEXTURE_DECODE_LIMITS.max_width),
        None => configured,
    }
}

/// Validated semantic classification for an incoming PBR texture upload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PortalTextureRoleSpec {
    AlbedoSrgb,
    NormalLinear,
    OrmLinear,
    AlphaMaskSrgb { cutoff: f32 },
}

impl PortalTextureRoleSpec {
    pub fn from_role_and_cutoff(role: u8, cutoff: f32) -> Result<Self, String> {
        match role {
            0 => Ok(Self::AlbedoSrgb),
            1 => Ok(Self::NormalLinear),
            2 => Ok(Self::OrmLinear),
            3 => {
                if !cutoff.is_finite() || !(0.0..=1.0).contains(&cutoff) {
                    return Err("Alpha-mask texture requires a finite 0..=1 cutoff".to_string());
                }
                Ok(Self::AlphaMaskSrgb { cutoff })
            }
            _ => Err(format!("Unknown portal texture role: {role}")),
        }
    }

    #[inline]
    pub const fn is_linear_unorm(self) -> bool {
        matches!(self, Self::NormalLinear | Self::OrmLinear)
    }

    #[inline]
    pub const fn is_srgb(self) -> bool {
        !self.is_linear_unorm()
    }

    #[inline]
    pub const fn cpu_mip_semantic(self) -> CpuTextureMipSemantic {
        match self {
            Self::AlbedoSrgb => CpuTextureMipSemantic::Color,
            Self::NormalLinear => CpuTextureMipSemantic::Normal,
            Self::OrmLinear => CpuTextureMipSemantic::LinearData,
            Self::AlphaMaskSrgb { cutoff } => CpuTextureMipSemantic::AlphaMask { cutoff },
        }
    }
}

/// Verified, decoded linear/sRGB RGBA8 texture ready for GPU `Rgba8Unorm`/`Rgba8UnormSrgb` upload.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedPortalRgba8Texture {
    pub identity: [u8; 32],
    pub role: PortalTextureRoleSpec,
    pub decoded: DecodedPortalRgba8,
}

/// Validates digest/role/budget fail-closed and returns `(identity, role_spec)`.
pub fn validate_portal_texture_envelope(
    digest: &[u8],
    role: u8,
    cutoff: f32,
    encoded: &[u8],
) -> Result<([u8; 32], PortalTextureRoleSpec), String> {
    if digest.len() != 32 || encoded.len() > PORTAL_TEXTURE_DECODE_LIMITS.max_encoded_bytes {
        return Err(
            "Portal texture input exceeds the SHA-256 or encoded texture budget".to_string(),
        );
    }
    let mut identity = [0u8; 32];
    identity.copy_from_slice(digest);
    if identity == [0u8; 32] {
        return Err("Portal texture digest must not be all-zero".to_string());
    }
    let actual: [u8; 32] = Sha256::digest(encoded).into();
    if identity != actual {
        return Err("Portal texture SHA-256 does not match its MAT digest".to_string());
    }
    let role_spec = PortalTextureRoleSpec::from_role_and_cutoff(role, cutoff)?;
    Ok((identity, role_spec))
}

/// Decodes and validates any PBR texture role (`0`=albedo, `1`=normal, `2`=ORM, `3`=alpha-mask)
/// to RGBA8 capped at `max_dim`, failing closed (`Err`) on corrupt payloads or skipped transcodes.
pub fn decode_portal_texture_fail_closed(
    digest: &[u8],
    mime: &str,
    role: u8,
    cutoff: f32,
    encoded: &[u8],
    max_dim: u32,
) -> Result<PreparedPortalRgba8Texture, String> {
    let (identity, role_spec) = validate_portal_texture_envelope(digest, role, cutoff, encoded)?;
    let cap = max_dim.clamp(16, PORTAL_TEXTURE_DECODE_LIMITS.max_width);
    match ingest_portal_texture_with_max_dim(
        Some(mime),
        encoded,
        cap,
        Some(role_spec.cpu_mip_semantic()),
    )
    .map_err(|error| format!("Portal texture decode failed (role={role}): {error}"))?
    {
        PortalTextureIngest::Rgba8(decoded) => Ok(PreparedPortalRgba8Texture {
            identity,
            role: role_spec,
            decoded,
        }),
        PortalTextureIngest::CompressedKtx2(_) => Err(format!(
            "Portal texture role={role} produced compressed KTX2 without uncompressed RGBA8 decode"
        )),
        PortalTextureIngest::SkippedTranscode => Err(format!(
            "Portal texture role={role} KTX2/encoded payload requires unsupported transcode"
        )),
    }
}

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
fn parse_sha256_hex(hex: &str) -> Option<[u8; 32]> {
    let clean = hex.trim();
    if clean.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, pair) in clean.as_bytes().chunks_exact(2).enumerate() {
        let hi = (pair[0] as char).to_digit(16)? as u8;
        let lo = (pair[1] as char).to_digit(16)? as u8;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
fn gpu_color_and_mip(
    role_spec: PortalTextureRoleSpec,
) -> Result<(TextureColorSpace, TextureMipSemantic), JsValue> {
    match role_spec {
        PortalTextureRoleSpec::AlbedoSrgb => {
            Ok((TextureColorSpace::Srgb, TextureMipSemantic::Color))
        }
        PortalTextureRoleSpec::NormalLinear => {
            Ok((TextureColorSpace::Linear, TextureMipSemantic::Normal))
        }
        PortalTextureRoleSpec::OrmLinear => {
            Ok((TextureColorSpace::Linear, TextureMipSemantic::LinearData))
        }
        PortalTextureRoleSpec::AlphaMaskSrgb { cutoff } => {
            let sem = TextureMipSemantic::alpha_mask(cutoff).ok_or_else(|| {
                JsValue::from_str("Alpha-mask texture requires a finite 0..=1 cutoff")
            })?;
            Ok((TextureColorSpace::Srgb, sem))
        }
    }
}

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
#[wasm_bindgen]
impl QualiaPortal {
    /// Sets the maximum decoded/uploaded texture dimension for subsequent texture loads
    /// (e.g. `4096` H6, `2048` H4–H5, `1024` H1–H3, `512` H0; default `4096`).
    pub fn set_max_texture_dimension(&mut self, max_dim: u32) {
        self.max_texture_dimension = if max_dim == 0 {
            DEFAULT_MAX_TEXTURE_DIMENSION
        } else {
            max_dim.clamp(16, PORTAL_TEXTURE_DECODE_LIMITS.max_width)
        };
    }

    /// Returns the configured maximum texture dimension.
    pub fn max_texture_dimension(&self) -> u32 {
        self.max_texture_dimension
    }

    /// Evicts all resident GPU textures matching `sha256_hex` (`64`-char hex digest) from WebGPU
    /// and/or WebGL2 and releases their VRAM reservations. Returns `true` if at least one resident
    /// texture was evicted.
    pub fn evict_texture(&mut self, sha256_hex: &str) -> bool {
        let Some(digest) = parse_sha256_hex(sha256_hex) else {
            return false;
        };
        let mut evicted = false;
        if let Some(gpu) = self.gpu.as_mut() {
            if gpu.evict_resident_texture_by_digest(&digest) {
                evicted = true;
            }
        }
        if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            if webgl2.evict_texture(&digest) {
                evicted = true;
            }
        }
        evicted
    }

    /// Admit one content-addressed encoded texture for subsequent PBR mesh uploads.
    ///
    /// `role`: `0` = sRGB colour, `1` = linear tangent normal (`Rgba8Unorm`),
    /// `2` = linear packed ORM (`Rgba8Unorm`), `3` = alpha-masked sRGB.
    /// Never silently drops `role=1`/`role=2` or returns `Ok(false)` on unsupported KTX2.
    pub fn load_texture_encoded(
        &mut self,
        digest: &[u8],
        mime: &str,
        role: u8,
        cutoff: f32,
        encoded: &[u8],
    ) -> Result<bool, JsValue> {
        let (identity, role_spec) = validate_portal_texture_envelope(digest, role, cutoff, encoded)
            .map_err(|msg| JsValue::from_str(&msg))?;
        let (space, semantic) = gpu_color_and_mip(role_spec)?;
        let cpu_semantic = role_spec.cpu_mip_semantic();
        self.adopt_pending_gpu();

        if let Some(gpu) = self.gpu.as_mut() {
            if gpu
                .resident_texture_binding_with_mips(&identity, space, semantic)
                .is_some()
            {
                return Ok(true);
            }
            let active_tier = gpu.active_anvil_knobs().map(|k| k.profile.as_u8());
            let raw_cap = effective_portal_texture_cap(active_tier, self.max_texture_dimension);
            let (effective_cap, features) = if gpu.uses_webgl2_material_layout() {
                (raw_cap.min(256), etalon::Features::empty())
            } else {
                (raw_cap, gpu.device_features())
            };
            let requested_srgb = role_spec.is_srgb();
            match crate::render::portal_load_textures::ingest_portal_texture_for_gpu(
                Some(mime),
                encoded,
                effective_cap,
                Some(cpu_semantic),
                features,
                requested_srgb,
            )
            .map_err(|error| JsValue::from_str(&format!("Portal texture decode: {error}")))?
            {
                PortalTextureIngest::CompressedKtx2(compressed) => {
                    gpu.upload_resident_texture_compressed_ktx2(space, semantic, &compressed)
                        .map_err(|error| {
                            JsValue::from_str(&format!("Portal compressed texture upload: {error}"))
                        })?;
                    return Ok(true);
                }
                PortalTextureIngest::Rgba8(decoded) => {
                    gpu.upload_resident_texture_rgba8_with_mips(
                        identity,
                        space,
                        semantic,
                        decoded.width,
                        decoded.height,
                        &decoded.rgba8,
                    )
                    .map_err(|error| {
                        JsValue::from_str(&format!("Portal texture upload: {error}"))
                    })?;
                    return Ok(true);
                }
                PortalTextureIngest::SkippedTranscode => {
                    return Err(JsValue::from_str(
                        "Portal texture KTX2 transcode unsupported or failed (fail-closed)",
                    ));
                }
            }
        }

        if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            if webgl2.has_texture(&identity) {
                return Ok(true);
            }
            // Honor active Anvil tier / configured cap instead of a hardcoded 512px ceiling,
            // and decode + upload ALL roles (including role=1 normal and role=2 ORM) into linear RGBA8.
            let tier_cap = effective_portal_texture_cap(Some(self.tier), self.max_texture_dimension).min(512);
            let prepared =
                decode_portal_texture_fail_closed(digest, mime, role, cutoff, encoded, tier_cap)
                    .map_err(|msg| JsValue::from_str(&msg))?;
            webgl2.upload_texture_rgba8(
                prepared.identity,
                prepared.decoded.width,
                prepared.decoded.height,
                &prepared.decoded.rgba8,
            )?;
            return Ok(true);
        }

        // Even before a GPU backend is adopted, validate & decode fail-closed so corrupt
        // or unsupported textures always raise an explicit error; never silently return Ok(false).
        let cap = effective_portal_texture_cap(None, self.max_texture_dimension);
        let _ = decode_portal_texture_fail_closed(digest, mime, role, cutoff, encoded, cap)
            .map_err(|msg| JsValue::from_str(&msg))?;
        Err(JsValue::from_str("Portal GPU/WebGL2 backend not initialized"))
    }
}

#[cfg(test)]
#[path = "texture_upload_tests.rs"]
mod tests;
