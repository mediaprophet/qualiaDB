//! Bounded RGBA8 texture residency with semantic GPU-generated mip chains.

use super::texture_mips::AlphaCoverageDiagnostics;
use super::PortalGpu;
use std::collections::BTreeMap;

pub(super) use etalon_render::texture_layout::TextureIdentity;
#[cfg(test)]
use etalon_render::texture_layout::{mip_chain_layout, mip_semantic_matches, validate_upload};
pub use etalon_render::texture_layout::{TextureColorSpace, TextureUploadError};

pub(super) type ResidentTexture =
    etalon_render::texture_residency::ResidentTexture<crate::gpu_context::VramReservation<'static>>;

#[cfg(test)]
fn alpha_mip_scratch_bytes(width: u32, height: u32) -> Result<u64, TextureUploadError> {
    u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(TextureUploadError::ByteSizeOverflow)
}

impl PortalGpu {
    /// Upload a decoded RGBA8 base level and generate a complete mip chain on the GPU.
    ///
    /// This compatibility entry uses sRGB colour mips for sRGB textures and linear-data mips for
    /// linear textures. Use the semantic variant for normal maps so their mips are renormalized.
    pub fn upload_resident_texture_rgba8(
        &mut self,
        source_digest: [u8; 32],
        color_space: TextureColorSpace,
        width: u32,
        height: u32,
        rgba8: &[u8],
    ) -> Result<(), TextureUploadError> {
        let mip_semantic = match color_space {
            TextureColorSpace::Srgb => super::texture_mips::TextureMipSemantic::Color,
            TextureColorSpace::Linear => super::texture_mips::TextureMipSemantic::LinearData,
        };
        self.upload_resident_texture_rgba8_with_mips(
            source_digest,
            color_space,
            mip_semantic,
            width,
            height,
            rgba8,
        )
    }

    /// Upload with a semantic mip filter: linear-light colour, linear data, or renormalized normals.
    pub fn upload_resident_texture_rgba8_with_mips(
        &mut self,
        source_digest: [u8; 32],
        color_space: TextureColorSpace,
        mip_semantic: super::texture_mips::TextureMipSemantic,
        width: u32,
        height: u32,
        rgba8: &[u8],
    ) -> Result<(), TextureUploadError> {
        self.upload_resident_texture_rgba8_with_mips_and_diagnostics(
            source_digest,
            color_space,
            mip_semantic,
            width,
            height,
            rgba8,
        )
        .map(|_| ())
    }

    /// Upload a texture and return the bounded CPU prediction for alpha-mask mip coverage.
    ///
    /// `None` is returned for non-alpha mip semantics. Diagnostics are returned by value instead
    /// of retained in the residency map, so long-lived metadata does not grow per texture.
    pub fn upload_resident_texture_rgba8_with_mips_and_diagnostics(
        &mut self,
        source_digest: [u8; 32],
        color_space: TextureColorSpace,
        mip_semantic: super::texture_mips::TextureMipSemantic,
        width: u32,
        height: u32,
        rgba8: &[u8],
    ) -> Result<Option<AlphaCoverageDiagnostics>, TextureUploadError> {
        let out = etalon_render::texture_residency::upload_rgba8(
            &self.device,
            &self.queue,
            &self.mip_generator,
            &mut self.resident_textures,
            source_digest,
            color_space,
            mip_semantic,
            width,
            height,
            rgba8,
            cfg!(test),
            |class, bytes| {
                let class = match class {
                    etalon_render::texture_residency::TextureAllocation::TextureResidency => {
                        crate::gpu_context::VramResourceClass::TextureResidency
                    }
                    etalon_render::texture_residency::TextureAllocation::UploadStaging => {
                        crate::gpu_context::VramResourceClass::UploadStaging
                    }
                };
                crate::gpu_context::global_vram_ledger()
                    .try_reserve_graphics(class, bytes)
                    .ok()
            },
        )?;
        if self.webgl2_material_layout.is_some() {
            self.webgl2_rgba8_cache.insert(
                source_digest,
                super::material_webgl2::WebGl2Rgba8Source {
                    width,
                    height,
                    rgba8: rgba8.to_vec(),
                },
            );
        }
        Ok(out)
    }

    /// Returns the active `etalon::Features` enabled on this GPU device (including hardware
    /// `TEXTURE_COMPRESSION_BC`, `TEXTURE_COMPRESSION_ETC2`, and `TEXTURE_COMPRESSION_ASTC`).
    pub fn device_features(&self) -> etalon::Features {
        self.device.features()
    }

    /// Uploads a `4px` block-aligned compressed KTX2 mip pyramid (`BC1`/`BC3`/`BC5`/`BC7`/
    /// `ETC2`/`EAC`/`ASTC 4x4`) directly to a native compressed GPU texture (`4–8x` VRAM savings).
    pub fn upload_resident_texture_compressed_ktx2(
        &mut self,
        color_space: TextureColorSpace,
        mip_semantic: super::texture_mips::TextureMipSemantic,
        payload: &crate::render::portal_load_textures::CompressedKtx2Payload,
    ) -> Result<(), TextureUploadError> {
        if !etalon_render::texture_layout::mip_semantic_matches(color_space, mip_semantic) {
            return Err(TextureUploadError::InvalidMipSemantic);
        }
        if payload.mips.is_empty() || payload.width < 4 || payload.height < 4 {
            return Err(TextureUploadError::InvalidDimensions);
        }
        let max_dim = self.device.limits().max_texture_dimension_2d;
        if payload.width > max_dim || payload.height > max_dim {
            return Err(TextureUploadError::TextureDimensionLimit);
        }
        let key = TextureIdentity {
            source_digest: payload.digest,
            color_space,
            mip_semantic,
        };
        if self.resident_textures.contains_key(&key) {
            return Ok(());
        }
        let resident_bytes = payload.total_resident_bytes.max(16);
        let reservation = crate::gpu_context::global_vram_ledger()
            .try_reserve_graphics(
                crate::gpu_context::VramResourceClass::TextureResidency,
                resident_bytes,
            )
            .map_err(|_| TextureUploadError::GpuBudgetRefused)?;
        let staging_reservation = crate::gpu_context::global_vram_ledger()
            .try_reserve_graphics(
                crate::gpu_context::VramResourceClass::UploadStaging,
                resident_bytes,
            )
            .map_err(|_| TextureUploadError::UploadBudgetRefused)?;

        let texture = self.device.create_texture(&etalon::TextureDescriptor {
            label: Some("qualia-resident-compressed-ktx2-texture"),
            size: etalon::Extent3d {
                width: payload.width,
                height: payload.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: payload.mips.len() as u32,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: payload.format.to_etalon_format(),
            usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        for (mip_idx, mip) in payload.mips.iter().enumerate() {
            self.queue.write_texture(
                etalon::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip_idx as u32,
                    origin: etalon::Origin3d::ZERO,
                    aspect: etalon::TextureAspect::All,
                },
                &mip.blocks,
                etalon::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(mip.bytes_per_row),
                    rows_per_image: Some(mip.block_rows),
                },
                etalon::Extent3d {
                    width: mip.width,
                    height: mip.height,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.queue
            .on_submitted_work_done(move || drop(staging_reservation));
        let view = texture.create_view(&etalon::TextureViewDescriptor::default());
        self.resident_textures.insert(
            key,
            ResidentTexture {
                _texture: texture,
                view,
                _reservation: reservation,
            },
        );
        Ok(())
    }

    /// Borrow the resident view and shared default sampler for `(digest, colour-space)`.
    pub fn resident_texture_binding(
        &self,
        source_digest: &[u8; 32],
        color_space: TextureColorSpace,
    ) -> Option<(&etalon::TextureView, &etalon::Sampler)> {
        let mip_semantic = match color_space {
            TextureColorSpace::Srgb => super::texture_mips::TextureMipSemantic::Color,
            TextureColorSpace::Linear => super::texture_mips::TextureMipSemantic::LinearData,
        };
        self.resident_texture_binding_with_mips(source_digest, color_space, mip_semantic)
    }

    /// Binding for a resident texture with mips.
    pub fn resident_texture_binding_with_mips(
        &self,
        source_digest: &[u8; 32],
        color_space: TextureColorSpace,
        mip_semantic: super::texture_mips::TextureMipSemantic,
    ) -> Option<(&etalon::TextureView, &etalon::Sampler)> {
        let key = TextureIdentity {
            source_digest: *source_digest,
            color_space,
            mip_semantic,
        };
        self.resident_textures.get(&key).map(|resident| {
            (
                &resident.view,
                self.material_texture_defaults
                    .sampler(crate::container_10d::TextureSampler::GLTF_DEFAULT),
            )
        })
    }

    /// Evict one interpretation of a source image and release its resident-byte reservation.
    pub fn evict_resident_texture(
        &mut self,
        source_digest: &[u8; 32],
        color_space: TextureColorSpace,
    ) -> bool {
        let previous_len = self.resident_textures.len();
        self.resident_textures.retain(|identity, _| {
            identity.source_digest != *source_digest || identity.color_space != color_space
        });
        if !self
            .resident_textures
            .keys()
            .any(|id| id.source_digest == *source_digest)
        {
            self.webgl2_rgba8_cache.remove(source_digest);
        }
        self.resident_textures.len() != previous_len
    }

    /// Evicts a resident texture with mips.
    pub fn evict_resident_texture_with_mips(
        &mut self,
        source_digest: &[u8; 32],
        color_space: TextureColorSpace,
        mip_semantic: super::texture_mips::TextureMipSemantic,
    ) -> bool {
        let removed = self
            .resident_textures
            .remove(&TextureIdentity {
                source_digest: *source_digest,
                color_space,
                mip_semantic,
            })
            .is_some();
        if removed
            && !self
                .resident_textures
                .keys()
                .any(|id| id.source_digest == *source_digest)
        {
            self.webgl2_rgba8_cache.remove(source_digest);
        }
        removed
    }

    /// Evicts every resident GPU texture entry matching `source_digest` across all color spaces
    /// and mip semantics, releasing their `VramReservation`s immediately.
    pub fn evict_resident_texture_by_digest(&mut self, source_digest: &[u8; 32]) -> bool {
        let previous_len = self.resident_textures.len();
        self.resident_textures
            .retain(|identity, _| identity.source_digest != *source_digest);
        self.webgl2_rgba8_cache.remove(source_digest);
        self.resident_textures.len() != previous_len
    }
}

pub(super) type ResidentTextureMap = BTreeMap<TextureIdentity, ResidentTexture>;

/// `resident_view`.
pub(super) use etalon_render::texture_residency::resident_view;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_admission_checks_dimensions_and_exact_rgba_bytes() {
        assert_eq!(validate_upload(2, 3, 8, 24), Ok((24, 8)));
        assert_eq!(
            validate_upload(0, 3, 8, 24),
            Err(TextureUploadError::InvalidDimensions)
        );
        assert_eq!(
            validate_upload(9, 3, 8, 108),
            Err(TextureUploadError::TextureDimensionLimit)
        );
        assert_eq!(
            validate_upload(2, 3, 8, 23),
            Err(TextureUploadError::InvalidRgba8Length)
        );
    }

    #[test]
    fn mip_chain_budget_covers_odd_edges_and_rejects_colour_space_mismatch() {
        assert_eq!(mip_chain_layout(1, 1), Ok((1, 4)));
        assert_eq!(mip_chain_layout(2, 2), Ok((2, 20)));
        assert_eq!(mip_chain_layout(3, 1), Ok((2, 16)));
        assert_eq!(mip_chain_layout(4, 4), Ok((3, 84)));
        assert!(mip_semantic_matches(
            TextureColorSpace::Srgb,
            super::super::texture_mips::TextureMipSemantic::Color
        ));
        assert!(!mip_semantic_matches(
            TextureColorSpace::Srgb,
            super::super::texture_mips::TextureMipSemantic::Normal
        ));
        assert!(!mip_semantic_matches(
            TextureColorSpace::Linear,
            super::super::texture_mips::TextureMipSemantic::Color
        ));
        assert!(mip_semantic_matches(
            TextureColorSpace::Srgb,
            super::super::texture_mips::TextureMipSemantic::alpha_mask(0.37).unwrap()
        ));
        assert!(!mip_semantic_matches(
            TextureColorSpace::Linear,
            super::super::texture_mips::TextureMipSemantic::alpha_mask(0.37).unwrap()
        ));
        assert_eq!(alpha_mip_scratch_bytes(5, 3), Ok(60));
    }
}
