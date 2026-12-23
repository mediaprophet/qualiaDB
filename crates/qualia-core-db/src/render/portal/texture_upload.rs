//! Content-addressed encoded texture admission for compiled PBR scene leaves.
//!
//! Decodes and downsamples textures to the active device tier (`self.max_texture_dimension`),
//! admits to WebGPU (`PortalGpu`) or WebGL2 (`AnatomyWebGl2`, `<= 512px` base-color `sampler2D`),
//! and exposes content-addressed texture eviction (`evict_texture`).

use super::QualiaPortal;
use crate::render::gpu::{TextureColorSpace, TextureMipSemantic};
use crate::render::portal_load_textures::{
    ingest_portal_texture_with_max_dim, PortalTextureIngest, DEFAULT_MAX_TEXTURE_DIMENSION,
    PORTAL_TEXTURE_DECODE_LIMITS,
};
use crate::render::texture_ingestion::validate_image_signature;
use etalon_render::texture_codec::CpuTextureMipSemantic;
use sha2::{Digest, Sha256};
use wasm_bindgen::prelude::*;

const WEBGL2_MAX_TEXTURE_DIMENSION: u32 = 512;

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

#[wasm_bindgen]
impl QualiaPortal {
    /// Sets the maximum decoded/uploaded texture dimension for subsequent texture loads
    /// (e.g. `4096` TierA, `2048`/`1024` TierB, `512` TierC; default `4096`).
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
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            if gpu.evict_resident_texture_by_digest(&digest) {
                evicted = true;
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            if webgl2.evict_texture(&digest) {
                evicted = true;
            }
        }
        evicted
    }

    /// Admit one content-addressed encoded texture for subsequent PBR mesh uploads.
    ///
    /// `role`: `0` = sRGB colour, `1` = tangent normal, `2` = linear packed scalar, `3` = alpha-masked sRGB.
    pub fn load_texture_encoded(
        &mut self,
        digest: &[u8],
        mime: &str,
        role: u8,
        cutoff: f32,
        encoded: &[u8],
    ) -> Result<bool, JsValue> {
        if digest.len() != 32 || encoded.len() > PORTAL_TEXTURE_DECODE_LIMITS.max_encoded_bytes {
            return Err(JsValue::from_str(
                "Portal texture input exceeds the SHA-256 or encoded texture budget",
            ));
        }
        let mut identity = [0u8; 32];
        identity.copy_from_slice(digest);
        let actual: [u8; 32] = Sha256::digest(encoded).into();
        if identity != actual {
            return Err(JsValue::from_str(
                "Portal texture SHA-256 does not match its MAT digest",
            ));
        }
        let (space, semantic, cpu_semantic) = match role {
            0 => (
                TextureColorSpace::Srgb,
                TextureMipSemantic::Color,
                CpuTextureMipSemantic::Color,
            ),
            1 => (
                TextureColorSpace::Linear,
                TextureMipSemantic::Normal,
                CpuTextureMipSemantic::Normal,
            ),
            2 => (
                TextureColorSpace::Linear,
                TextureMipSemantic::LinearData,
                CpuTextureMipSemantic::LinearData,
            ),
            3 => (
                TextureColorSpace::Srgb,
                TextureMipSemantic::alpha_mask(cutoff).ok_or_else(|| {
                    JsValue::from_str("Alpha-mask texture requires a finite 0..=1 cutoff")
                })?,
                CpuTextureMipSemantic::AlphaMask { cutoff },
            ),
            _ => return Err(JsValue::from_str("Unknown portal texture role")),
        };
        self.adopt_pending_gpu();

        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            if gpu
                .resident_texture_binding_with_mips(&identity, space, semantic)
                .is_some()
            {
                return Ok(true);
            }
            let features = gpu.device_features();
            let requested_srgb = space == TextureColorSpace::Srgb;
            match crate::render::portal_load_textures::ingest_portal_texture_for_gpu(
                Some(mime),
                encoded,
                self.max_texture_dimension,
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
                PortalTextureIngest::SkippedTranscode => return Ok(false),
            }
        }

        #[cfg(target_arch = "wasm32")]
        if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            if role == 0 || role == 3 {
                if webgl2.has_texture(&identity) {
                    return Ok(true);
                }
                let webgl2_cap = self
                    .max_texture_dimension
                    .min(WEBGL2_MAX_TEXTURE_DIMENSION)
                    .max(16);
                let decoded = match ingest_portal_texture_with_max_dim(
                    Some(mime),
                    encoded,
                    webgl2_cap,
                    Some(cpu_semantic),
                )
                .map_err(|error| JsValue::from_str(&format!("Portal texture decode: {error}")))?
                {
                    PortalTextureIngest::Rgba8(decoded) => decoded,
                    PortalTextureIngest::SkippedTranscode
                    | PortalTextureIngest::CompressedKtx2(_) => return Ok(false),
                };
                webgl2.upload_texture_rgba8(
                    identity,
                    decoded.width,
                    decoded.height,
                    &decoded.rgba8,
                )?;
                return Ok(true);
            }
            // Normal / ORM auxiliary maps are validated fail-closed without consuming WebGL2 VRAM.
            if !mime.trim().is_empty() {
                validate_image_signature(mime, encoded)
                    .map_err(|e| JsValue::from_str(&format!("Portal texture signature: {e:?}")))?;
            }
            return Ok(true);
        }

        Ok(false)
    }
}
