// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Tier-scaled dual physical page atlases (RGBA8 + native compressed BC7/ASTC/BC/ETC2),
//! mipmapped `Rgba8Unorm` GPU indirection textures, and `PortalGpu` SVT facade methods.

use super::super::materials::resolve_material_slots;
use super::super::PortalGpu;
use crate::render::svt_runtime::{SvtFramePassSummary, SvtTextureSource};
use etalon_render::texture_codec::{
    AnvilSvtTier, CompressedBlockFormat, Ktx2ColorSpace, SvtFeedbackRequest, SvtPageSlot,
    SvtPyramidSpec, SvtStreamTelemetry, SVT_TILE_GUTTER,
};

pub(super) struct SvtPhysicalAtlasGpu {
    pub texture: etalon::Texture,
    pub view: etalon::TextureView,
    pub width_px: u32,
    pub height_px: u32,
    pub slot_stride_px: u32,
    #[allow(dead_code)]
    pub block_format: Option<CompressedBlockFormat>,
}

/// Resolves a native GPU block-compressed format for an SVT physical atlas when the adapter
/// exposes the required hardware compression feature (`BC` / `ETC2` / `ASTC`).
pub(crate) fn resolve_native_svt_block_format(
    features: etalon::Features,
    block_format: CompressedBlockFormat,
    color_space: Ktx2ColorSpace,
) -> Option<etalon::TextureFormat> {
    let srgb = color_space == Ktx2ColorSpace::Srgb;
    let has_bc = features.contains(etalon::Features::TEXTURE_COMPRESSION_BC);
    let has_etc2 = features.contains(etalon::Features::TEXTURE_COMPRESSION_ETC2);
    let has_astc = features.contains(etalon::Features::TEXTURE_COMPRESSION_ASTC);
    match block_format {
        CompressedBlockFormat::Bc1Rgba if has_bc => Some(if srgb {
            etalon::TextureFormat::Bc1RgbaUnormSrgb
        } else {
            etalon::TextureFormat::Bc1RgbaUnorm
        }),
        CompressedBlockFormat::Bc3Rgba if has_bc => Some(if srgb {
            etalon::TextureFormat::Bc3RgbaUnormSrgb
        } else {
            etalon::TextureFormat::Bc3RgbaUnorm
        }),
        CompressedBlockFormat::Bc7Rgba if has_bc => Some(if srgb {
            etalon::TextureFormat::Bc7RgbaUnormSrgb
        } else {
            etalon::TextureFormat::Bc7RgbaUnorm
        }),
        CompressedBlockFormat::Etc2Rgba if has_etc2 => Some(if srgb {
            etalon::TextureFormat::Etc2Rgba8UnormSrgb
        } else {
            etalon::TextureFormat::Etc2Rgba8Unorm
        }),
        CompressedBlockFormat::Astc4x4 if has_astc => Some(etalon::TextureFormat::Astc {
            block: etalon::AstcBlock::B4x4,
            channel: if srgb {
                etalon::AstcChannel::UnormSrgb
            } else {
                etalon::AstcChannel::Unorm
            },
        }),
        _ => None,
    }
}

pub(super) fn create_dual_physical_atlases(
    device: &etalon::Device,
    cols: u16,
    rows: u16,
    slot_stride_px: u32,
) -> (SvtPhysicalAtlasGpu, SvtPhysicalAtlasGpu) {
    let srgb = create_physical_atlas(
        device,
        cols,
        rows,
        slot_stride_px,
        etalon::TextureFormat::Rgba8UnormSrgb,
        None,
        "svt-physical-page-atlas-srgb",
    );
    let linear = create_physical_atlas(
        device,
        cols,
        rows,
        slot_stride_px,
        etalon::TextureFormat::Rgba8Unorm,
        None,
        "svt-physical-page-atlas-linear",
    );
    (srgb, linear)
}

pub(super) fn create_compressed_physical_atlas(
    device: &etalon::Device,
    cols: u16,
    rows: u16,
    slot_stride_px: u32,
    block_format: CompressedBlockFormat,
    gpu_format: etalon::TextureFormat,
    label: &str,
) -> SvtPhysicalAtlasGpu {
    // 4x4 block-compressed textures require 4px-aligned slot stride and atlas dimensions.
    let aligned_stride = (slot_stride_px.max(4) + 3) & !3;
    create_physical_atlas(
        device,
        cols,
        rows,
        aligned_stride,
        gpu_format,
        Some(block_format),
        label,
    )
}

fn create_physical_atlas(
    device: &etalon::Device,
    cols: u16,
    rows: u16,
    slot_stride_px: u32,
    format: etalon::TextureFormat,
    block_format: Option<CompressedBlockFormat>,
    label: &str,
) -> SvtPhysicalAtlasGpu {
    let width_px = u32::from(cols.max(1)) * slot_stride_px;
    let height_px = u32::from(rows.max(1)) * slot_stride_px;
    let texture = device.create_texture(&etalon::TextureDescriptor {
        label: Some(label),
        size: etalon::Extent3d {
            width: width_px,
            height: height_px,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format,
        usage: etalon::TextureUsages::COPY_DST | etalon::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    SvtPhysicalAtlasGpu {
        texture,
        view,
        width_px,
        height_px,
        slot_stride_px,
        block_format,
    }
}

pub(super) fn create_atlas_sampler(device: &etalon::Device) -> etalon::Sampler {
    device.create_sampler(&etalon::SamplerDescriptor {
        label: Some("svt-physical-atlas-clamp-linear"),
        address_mode_u: etalon::AddressMode::ClampToEdge,
        address_mode_v: etalon::AddressMode::ClampToEdge,
        address_mode_w: etalon::AddressMode::ClampToEdge,
        mag_filter: etalon::FilterMode::Linear,
        min_filter: etalon::FilterMode::Linear,
        mipmap_filter: etalon::MipmapFilterMode::Nearest,
        ..Default::default()
    })
}

pub(super) fn upload_tile_to_atlas(
    queue: &etalon::Queue,
    atlas: &SvtPhysicalAtlasGpu,
    slot: SvtPageSlot,
    tile_size: u32,
    tile_with_gutter_rgba8: &[u8],
) {
    let padded_dim = tile_size.saturating_add(SVT_TILE_GUTTER * 2);
    let ox = u32::from(slot.phys_slot_x) * atlas.slot_stride_px;
    let oy = u32::from(slot.phys_slot_y) * atlas.slot_stride_px;
    queue.write_texture(
        etalon::TexelCopyTextureInfo {
            texture: &atlas.texture,
            mip_level: 0,
            origin: etalon::Origin3d { x: ox, y: oy, z: 0 },
            aspect: etalon::TextureAspect::All,
        },
        tile_with_gutter_rgba8,
        etalon::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(padded_dim * 4),
            rows_per_image: Some(padded_dim),
        },
        etalon::Extent3d {
            width: padded_dim,
            height: padded_dim,
            depth_or_array_layers: 1,
        },
    );
}

pub(super) fn upload_compressed_tile_to_atlas(
    queue: &etalon::Queue,
    atlas: &SvtPhysicalAtlasGpu,
    slot: SvtPageSlot,
    tile_size: u32,
    block_format: CompressedBlockFormat,
    tile_blocks: &[u8],
) {
    let padded_dim = tile_size.saturating_add(SVT_TILE_GUTTER * 2);
    debug_assert_eq!(padded_dim % 4, 0);
    let blocks_per_side = padded_dim / 4;
    let block_bytes = block_format.bytes_per_block() as u32;
    let ox = u32::from(slot.phys_slot_x) * atlas.slot_stride_px;
    let oy = u32::from(slot.phys_slot_y) * atlas.slot_stride_px;
    queue.write_texture(
        etalon::TexelCopyTextureInfo {
            texture: &atlas.texture,
            mip_level: 0,
            origin: etalon::Origin3d { x: ox, y: oy, z: 0 },
            aspect: etalon::TextureAspect::All,
        },
        tile_blocks,
        etalon::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(blocks_per_side * block_bytes),
            rows_per_image: Some(blocks_per_side),
        },
        etalon::Extent3d {
            width: padded_dim,
            height: padded_dim,
            depth_or_array_layers: 1,
        },
    );
}

#[inline]
pub(super) const fn compressed_atlas_key(fmt: CompressedBlockFormat, cs: Ktx2ColorSpace) -> (u8, bool) {
    let tag = match fmt {
        CompressedBlockFormat::Bc1Rgba => 1,
        CompressedBlockFormat::Bc3Rgba => 2,
        CompressedBlockFormat::Bc7Rgba => 3,
        CompressedBlockFormat::Etc2Rgba => 4,
        CompressedBlockFormat::Astc4x4 => 5,
    };
    (tag, matches!(cs, Ktx2ColorSpace::Srgb))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn upload_tile_into_selected_atlas(
    queue: &etalon::Queue,
    srgb_atlas: &SvtPhysicalAtlasGpu,
    linear_atlas: &SvtPhysicalAtlasGpu,
    compressed_atlases: &std::collections::BTreeMap<(u8, bool), SvtPhysicalAtlasGpu>,
    source: &SvtTextureSource,
    native_compressed_key: Option<(u8, bool)>,
    slot: SvtPageSlot,
    mip: u8,
    tx: u32,
    ty: u32,
    scratch: &mut [u8],
) -> Result<u64, String> {
    let spec = source.spec();
    if let Some(key) = native_compressed_key {
        if let Some(atlas) = compressed_atlases.get(&key) {
            if let Some((bf, _vw, _vh, written)) =
                source.fetch_tile_with_gutter_blocks(mip, tx, ty, SVT_TILE_GUTTER, scratch)?
            {
                upload_compressed_tile_to_atlas(queue, atlas, slot, spec.tile_size, bf, &scratch[..written]);
                return Ok(written as u64);
            }
        }
    }
    let padded = spec.tile_size + SVT_TILE_GUTTER * 2;
    let tb = (padded as usize) * (padded as usize) * 4;
    source.fetch_tile_with_gutter(mip, tx, ty, SVT_TILE_GUTTER, &mut scratch[..tb])?;
    let atlas = match spec.color_space {
        Ktx2ColorSpace::Srgb => srgb_atlas,
        Ktx2ColorSpace::Linear | Ktx2ColorSpace::Unknown => linear_atlas,
    };
    upload_tile_to_atlas(queue, atlas, slot, spec.tile_size, &scratch[..tb]);
    Ok(tb as u64)
}

pub(super) fn create_indirection_texture(
    device: &etalon::Device,
    spec: &SvtPyramidSpec,
) -> (etalon::Texture, etalon::TextureView, u8) {
    let (ind_w, ind_h, mip_levels) = spec.indirection_base_dimensions();
    let tex = device.create_texture(&etalon::TextureDescriptor {
        label: Some("svt-gpu-indirection-page-table"),
        size: etalon::Extent3d {
            width: ind_w,
            height: ind_h,
            depth_or_array_layers: 1,
        },
        mip_level_count: u32::from(mip_levels),
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format: etalon::TextureFormat::Rgba8Unorm,
        usage: etalon::TextureUsages::COPY_DST | etalon::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    (tex, view, mip_levels.saturating_sub(1))
}

pub(super) fn upload_indirection_levels(
    queue: &etalon::Queue,
    indirection_tex: &etalon::Texture,
    levels: &[(u32, u32, Vec<u8>)],
) {
    for (mip_idx, (lw, lh, data)) in levels.iter().enumerate() {
        queue.write_texture(
            etalon::TexelCopyTextureInfo {
                texture: indirection_tex,
                mip_level: mip_idx as u32,
                origin: etalon::Origin3d::ZERO,
                aspect: etalon::TextureAspect::All,
            },
            data,
            etalon::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(lw * 4),
                rows_per_image: Some(*lh),
            },
            etalon::Extent3d {
                width: *lw,
                height: *lh,
                depth_or_array_layers: 1,
            },
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn write_material_svt_uniforms(
    queue: &etalon::Queue,
    material_gpu: &super::super::materials::MaterialGpu,
    mat_idx: usize,
    spec: &SvtPyramidSpec,
    atlas: &SvtPhysicalAtlasGpu,
    min_allowed: u8,
    indirection_max_mip: u8,
) {
    material_gpu.update_svt_uniforms(
        queue,
        mat_idx,
        [
            spec.virtual_width as f32,
            spec.virtual_height as f32,
            spec.tile_size as f32,
            SVT_TILE_GUTTER as f32,
        ],
        [
            atlas.width_px as f32,
            atlas.height_px as f32,
            atlas.slot_stride_px as f32,
            f32::from(spec.mip_count.saturating_sub(1)),
        ],
        [
            f32::from(spec.udim_cols),
            f32::from(spec.udim_rows),
            f32::from(min_allowed),
            f32::from(indirection_max_mip),
        ],
    );
}

pub(super) fn clear_material_svt_uniforms(
    queue: &etalon::Queue,
    material_gpu: &super::super::materials::MaterialGpu,
    mat_idx: usize,
) {
    material_gpu.update_svt_uniforms(queue, mat_idx, [0.0; 4], [0.0; 4], [0.0; 4]);
}

impl PortalGpu {
    /// Set the active Anvil hardware tier budget (`H0..H6`), resizing physical page atlases cleanly.
    pub fn set_svt_tier(&mut self, tier: AnvilSvtTier) {
        self.svt_tier = tier;
        if let Some(svt) = self.svt.as_mut() {
            svt.set_tier(&self.device, tier);
        }
    }

    /// Register an SVT virtual texture source (KTX2 RGBA8/BC7/ASTC pyramid, 16-bit OpenEXR, or
    /// Procedural DAG), seeding the coarse mip tail into the physical atlas + indirection table.
    pub fn register_svt_texture(&mut self, source: SvtTextureSource) -> Result<u16, String> {
        self.ensure_svt();
        self.svt
            .as_mut()
            .expect("svt initialized")
            .register_source(&self.device, &self.queue, source)
    }

    /// Clear all registered SVT sources and reset physical page atlases.
    pub fn clear_svt_textures(&mut self) {
        if let Some(svt) = self.svt.as_mut() {
            svt.clear(&self.device);
        }
    }

    /// Latest per-frame SVT streaming telemetry recorded by `svt_mip_feedback`.
    pub fn last_svt_telemetry(&self) -> SvtStreamTelemetry {
        self.svt
            .as_ref()
            .map(|s| s.last_telemetry())
            .unwrap_or_default()
    }

    /// Deduplicated GPU `Rgba16Uint` feedback requests decoded on the most recent SVT pass.
    pub fn last_svt_feedback_requests(&self) -> &[SvtFeedbackRequest] {
        self.svt
            .as_ref()
            .map(|s| s.last_feedback_requests())
            .unwrap_or(&[])
    }

    /// Active `@group(1) @binding(3..=5)` SVT bindings (1x1 defaults when SVT is inactive).
    #[allow(dead_code)]
    pub(crate) fn svt_group1_bindings(&self) -> super::super::material_textures::SvtGroup1Bindings<'_> {
        self.svt.as_ref().map_or_else(
            || self.material_texture_defaults.svt_default_group1_bindings(),
            |s| s.active_group1_bindings(&self.material_texture_defaults),
        )
    }

    /// Rebinds `@group(2)` material texture slots without overwriting `emissive_map` (`@binding(5)`).
    pub(super) fn rebind_svt_materials_if_needed(&mut self) -> Result<(), String> {
        let Some(svt) = self.svt.as_mut() else { return Ok(()); };
        if !svt.take_needs_material_rebind() { return Ok(()); }
        if let Some(mesh) = self.mesh.as_mut() {
            for (mat_idx, mat) in mesh.material_records.iter().enumerate() {
                let ov = svt.slot_override_for_digest(&mat.base_color_texture);
                let slots = resolve_material_slots(
                    mat_idx, mat, &self.material_texture_defaults, &self.resident_textures,
                    ov, &mut self.fallback_counters,
                )?;
                mesh.material_gpu.rebind_material_slots(
                    &self.device, &self.mesh_material_layout, mat_idx, slots,
                );
                if ov.is_none() { clear_material_svt_uniforms(&self.queue, &mesh.material_gpu, mat_idx); }
            }
        }
        Ok(())
    }

    pub(super) fn run_svt_feedback_pass(&mut self) -> Result<Option<SvtFramePassSummary>, String> {
        self.rebind_svt_materials_if_needed()?;
        let Some(svt) = self.svt.as_mut() else {
            return Ok(None);
        };
        if !svt.has_registered_textures() {
            return Ok(None);
        }
        let Some(mesh) = self.mesh.as_ref() else {
            return Ok(None);
        };
        let summary = svt.execute_feedback_and_stream(
            &self.device,
            &self.queue,
            self.width,
            self.height,
            &mesh.vertex_buf,
            &mesh.uv_buf,
            &mesh.index_buf,
            mesh.index_format,
            self.visible_mesh_instances.bind_group(),
            self.visible_mesh_instances.count(),
            &mesh.material_gpu,
            &mesh.material_svt_bindings,
        )?;
        Ok(Some(summary))
    }
}
