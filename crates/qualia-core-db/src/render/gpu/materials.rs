//! Bounded native/WASM GPU material binding and transparent ordering for versioned submeshes.
//!
//! Material factors and resident texture maps share one per-material bind group, keeping mesh
//! pipelines portable on four-group WebGPU adapters. Blended draws use cold-computed bounds and
//! in-place back-to-front sorting.

use super::material_draws::build_material_draws;
pub(super) use super::material_draws::{
    update_draw_bounds, update_draw_bounds_in_vertex_span, MaterialDraw,
};
use crate::container_10d::{
    validate_material_bindings, MaterialRecord, OpacityMode, ShadingModel, SubmeshRange,
};
use crate::render::lighting::environment_lighting::EnvironmentLightingGpu;
use bytemuck::{Pod, Zeroable};

pub(super) const MATERIAL_UNIFORM_STRIDE: u64 = 512;
pub(super) const MAX_MATERIAL_DRAWS: usize = super::MAX_GPU_MATERIAL_DRAWS;

/// One per-material group contains the dynamic factors and all fixed texture/sampler slots. This
/// saves a pipeline group on WebGPU implementations that expose only the four-group baseline.
pub(super) fn create_layout(device: &etalon::Device) -> etalon::BindGroupLayout {
    etalon_render::materials::create_layout(
        device,
        crate::render::lighting::environment_lighting::ENVIRONMENT_LIGHTING_GPU_SIZE as u64,
    )
}

/// WGSL consumes the factors and UV transforms; padding provides WebGPU's portable 256-byte
/// dynamic-uniform offset alignment.
#[repr(C, align(256))]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct MaterialUniform {
    pub base_color: [f32; 4],
    pub emissive: [f32; 4],
    pub factors: [f32; 4],
    pub flags: [u32; 4],
    pub texture_flags: [u32; 4],
    pub texture_flags_extra: [u32; 4],
    /// Opacity mode, nearest-capable sampler mask, reserved, nearest magnification mask.
    pub coverage: [u32; 4],
    /// Six packed 7-bit sampler records: minification mode and U/V address modes.
    pub sampler_modes: [u32; 4],
    /// Six pairs of vec4: offset/scale, then cos/sin rotation and reserved lanes.
    pub uv_transform: [[f32; 4]; 12],
    /// MAT5 clearcoat: `[weight, roughness, ior, thin_walled_flag]`.
    pub coat_params: [f32; 4],
    /// MAT5 dual-lobe subsurface scattering: `[radius_r, radius_g, radius_b, weight]`.
    pub subsurface_params: [f32; 4],
    /// MAT5 velvet/fuzz sheen: `[color_r, color_g, color_b, roughness]`.
    pub sheen_params: [f32; 4],
    /// MAT5 anisotropy & SSS phase: `[anisotropy_strength, cos_rot, sin_rot, sss_anisotropy]`.
    pub anisotropy_params: [f32; 4],
    /// MAT5 transmission & POM: `[transmission_weight, ior, attenuation_distance, height_scale]`.
    pub transmission_params: [f32; 4],
    /// MAT5 volume attenuation & thin-film: `[atten_r, atten_g, atten_b, thin_film_nm]`.
    pub attenuation_color_film: [f32; 4],
    /// MAT5 world-scale micro-detail: `[detail_scale_m, normal_strength, roughness_strength, mat5_active]`.
    pub detail_params: [f32; 4],
    /// SVT virtual texture metadata: `[virtual_width, virtual_height, tile_size, gutter_px]`.
    pub svt_params: [f32; 4],
    /// SVT physical page atlas layout: `[atlas_width_px, atlas_height_px, slot_stride_px, max_mip]`.
    pub svt_atlas_info: [f32; 4],
    /// SVT UDIM & tier limits: `[udim_cols, udim_rows, min_allowed_mip, indirection_max_mip]`.
    pub svt_udim_info: [f32; 4],
    _alignment: [u32; 8],
}

const _: [(); MATERIAL_UNIFORM_STRIDE as usize] = [(); std::mem::size_of::<MaterialUniform>()];

impl From<&MaterialRecord> for MaterialUniform {
    fn from(material: &MaterialRecord) -> Self {
        let uv_transform = std::array::from_fn(|index| {
            let transform = &material.texture_transforms[index / 2];
            if index % 2 == 0 {
                [
                    transform.offset[0],
                    transform.offset[1],
                    transform.scale[0],
                    transform.scale[1],
                ]
            } else {
                [transform.rotation.cos(), transform.rotation.sin(), 0.0, 0.0]
            }
        });
        Self {
            base_color: material.base_color,
            emissive: [
                material.emissive[0],
                material.emissive[1],
                material.emissive[2],
                1.0,
            ],
            factors: [
                material.metallic,
                material.roughness,
                material.specular,
                material.alpha_cutoff,
            ],
            flags: [
                match material.shading_model {
                    ShadingModel::MetallicRoughness => 0,
                    ShadingModel::Stylized => 1,
                },
                u32::from(material.multiply_vertex_color),
                u32::from(material.wind_animated) | (u32::from(material.double_sided) << 1),
                u32::from(material.receives_shadow),
            ],
            texture_flags: [
                u32::from(material.base_color_texture != [0; 32]),
                u32::from(material.normal_texture != [0; 32]),
                u32::from(material.metallic_roughness_texture != [0; 32]),
                u32::from(material.occlusion_texture != [0; 32]),
            ],
            texture_flags_extra: [
                u32::from(material.emissive_texture != [0; 32]),
                u32::from(material.stylized_ramp_texture != [0; 32]),
                material.occlusion_strength.to_bits(),
                material.normal_scale.to_bits(),
            ],
            coverage: [
                match material.opacity_mode {
                    OpacityMode::Opaque => 0,
                    OpacityMode::Mask => 1,
                    OpacityMode::Blend => 2,
                },
                material
                    .texture_samplers
                    .iter()
                    .enumerate()
                    .fold(0, |mask, (slot, sampler)| {
                        let nearest_min = matches!(
                            sampler.min_filter,
                            crate::container_10d::TextureMinFilter::Nearest
                                | crate::container_10d::TextureMinFilter::NearestMipmapNearest
                        );
                        mask | (u32::from(
                            nearest_min
                                || sampler.mag_filter
                                    == crate::container_10d::TextureFilterMode::Nearest,
                        ) << slot)
                    }),
                0,
                material
                    .texture_samplers
                    .iter()
                    .enumerate()
                    .fold(0, |mask, (slot, sampler)| {
                        mask | (u32::from(
                            sampler.mag_filter == crate::container_10d::TextureFilterMode::Nearest,
                        ) << slot)
                    }),
            ],
            sampler_modes: material.texture_samplers.iter().enumerate().fold(
                [0u32; 4],
                |mut packed, (slot, sampler)| {
                    let mode = sampler.min_filter as u32
                        | ((sampler.wrap_s as u32) << 3)
                        | ((sampler.wrap_t as u32) << 5);
                    let (word, shift) = if slot < 4 {
                        (0, slot * 7)
                    } else {
                        (1, (slot - 4) * 7)
                    };
                    packed[word] |= mode << shift;
                    packed
                },
            ),
            uv_transform,
            coat_params: [
                material.clearcoat_weight,
                material.clearcoat_roughness,
                material.clearcoat_ior,
                (u32::from(material.thin_walled)
                    | (u32::from(material.normal_alpha_height) << 1)
                    | (u32::from(material.occlusion_red_height) << 2)) as f32,
            ],
            subsurface_params: [
                material.subsurface_radius_rgb[0],
                material.subsurface_radius_rgb[1],
                material.subsurface_radius_rgb[2],
                material.subsurface_weight,
            ],
            sheen_params: [
                material.sheen_color[0],
                material.sheen_color[1],
                material.sheen_color[2],
                material.sheen_roughness,
            ],
            anisotropy_params: [
                material.anisotropy_strength,
                material.anisotropy_rotation.cos(),
                material.anisotropy_rotation.sin(),
                material.subsurface_anisotropy,
            ],
            transmission_params: [
                material.transmission_weight,
                material.ior,
                material.attenuation_distance,
                material.height_scale,
            ],
            attenuation_color_film: [
                material.attenuation_color[0],
                material.attenuation_color[1],
                material.attenuation_color[2],
                material.thin_film_nm,
            ],
            detail_params: [
                material.detail_scale_m,
                material.detail_normal_strength,
                material.detail_roughness_strength,
                if material.uses_mat5_extensions() {
                    1.0
                } else {
                    0.0
                },
            ],
            svt_params: [0.0; 4],
            svt_atlas_info: [0.0; 4],
            svt_udim_info: [0.0; 4],
            _alignment: [0; 8],
        }
    }
}

pub(super) type MaterialGpu = etalon_render::materials::MaterialGpu<MaterialDraw>;

/// Direct GPU Sparse Virtual Texturing slot override: binds `@binding(1)` (`base_color_map`) to
/// the shared tier-scaled physical page atlas and `@binding(5)` (`emissive_map`) to the per-texture
/// mipmapped `Rgba8Unorm` indirection page table with zero extra WebGL2 texture units.
#[derive(Clone, Copy)]
pub(super) struct SvtMaterialSlotOverride<'a> {
    pub physical_atlas_view: &'a etalon::TextureView,
    pub indirection_view: &'a etalon::TextureView,
    pub atlas_sampler: &'a etalon::Sampler,
}

/// Build one padded uniform array and merge adjacent ranges that use the same material.
#[allow(dead_code, clippy::too_many_arguments)]
pub(super) fn create_material_gpu(
    device: &etalon::Device,
    layout: &etalon::BindGroupLayout,
    _texture_layout: &etalon::BindGroupLayout,
    texture_defaults: &super::material_textures::MaterialTextureDefaults,
    resident_textures: &super::texture_residency::ResidentTextureMap,
    materials: &[MaterialRecord],
    ranges: &[SubmeshRange],
    positions: &[[f32; 3]],
    indices: &[u32],
    mesh_index_count: u32,
    fallback_counters: &mut super::RenderFallbackCounters,
) -> Result<MaterialGpu, String> {
    create_material_gpu_with_svt(
        device,
        layout,
        _texture_layout,
        texture_defaults,
        resident_textures,
        materials,
        ranges,
        positions,
        indices,
        mesh_index_count,
        &[],
        fallback_counters,
    )
}

/// Build material GPU resources with optional direct SVT physical-atlas & indirection slot overrides.
#[allow(clippy::too_many_arguments)]
pub(super) fn create_material_gpu_with_svt<'a>(
    device: &etalon::Device,
    layout: &etalon::BindGroupLayout,
    _texture_layout: &etalon::BindGroupLayout,
    texture_defaults: &super::material_textures::MaterialTextureDefaults,
    resident_textures: &super::texture_residency::ResidentTextureMap,
    materials: &[MaterialRecord],
    ranges: &[SubmeshRange],
    positions: &[[f32; 3]],
    indices: &[u32],
    mesh_index_count: u32,
    svt_overrides: &[Option<SvtMaterialSlotOverride<'a>>],
    fallback_counters: &mut super::RenderFallbackCounters,
) -> Result<MaterialGpu, String> {
    let environment = EnvironmentLightingGpu::fallback([0.0; 3]);
    create_material_gpu_with_environment_and_svt(
        device,
        layout,
        _texture_layout,
        texture_defaults,
        resident_textures,
        materials,
        ranges,
        positions,
        indices,
        mesh_index_count,
        &environment,
        svt_overrides,
        fallback_counters,
    )
}

/// Build material bindings with raw environment probe inputs (no CPU lighting evaluation).
#[allow(dead_code, clippy::too_many_arguments)]
pub(super) fn create_material_gpu_with_environment(
    device: &etalon::Device,
    layout: &etalon::BindGroupLayout,
    _texture_layout: &etalon::BindGroupLayout,
    texture_defaults: &super::material_textures::MaterialTextureDefaults,
    resident_textures: &super::texture_residency::ResidentTextureMap,
    materials: &[MaterialRecord],
    ranges: &[SubmeshRange],
    positions: &[[f32; 3]],
    indices: &[u32],
    mesh_index_count: u32,
    environment: &EnvironmentLightingGpu,
    fallback_counters: &mut super::RenderFallbackCounters,
) -> Result<MaterialGpu, String> {
    create_material_gpu_with_environment_and_svt(
        device,
        layout,
        _texture_layout,
        texture_defaults,
        resident_textures,
        materials,
        ranges,
        positions,
        indices,
        mesh_index_count,
        environment,
        &[],
        fallback_counters,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_material_slots<'a>(
    material_index: usize,
    material: &MaterialRecord,
    texture_defaults: &'a super::material_textures::MaterialTextureDefaults,
    resident_textures: &'a super::texture_residency::ResidentTextureMap,
    svt_override: Option<SvtMaterialSlotOverride<'a>>,
    fallback_counters: &mut super::RenderFallbackCounters,
) -> Result<etalon_render::materials::MaterialSlots<'a>, String> {
    if svt_override.is_some() && material.emissive_texture != [0; 32] {
        return Err(format!(
            "material {material_index} cannot bind both an SVT virtual base_color texture and an authored emissive_texture ({}) because SVT binds its GPU indirection page table to the emissive slot",
            hex::encode(material.emissive_texture)
        ));
    }
    let base_mip = if material.opacity_mode == OpacityMode::Mask {
        super::texture_mips::TextureMipSemantic::alpha_mask(material.alpha_cutoff)
            .unwrap_or(super::texture_mips::TextureMipSemantic::Color)
    } else {
        super::texture_mips::TextureMipSemantic::Color
    };
    let base = if let Some(ov) = svt_override {
        ov.physical_atlas_view
    } else {
        resolve_map(
            resident_textures,
            &material.base_color_texture,
            super::texture_residency::TextureColorSpace::Srgb,
            base_mip,
            texture_defaults.view(0),
            material_index,
            "base colour",
            fallback_counters,
        )?
    };
    let normal = resolve_map(
        resident_textures,
        &material.normal_texture,
        super::texture_residency::TextureColorSpace::Linear,
        super::texture_mips::TextureMipSemantic::Normal,
        texture_defaults.view(1),
        material_index,
        "normal",
        fallback_counters,
    )?;
    let metallic_roughness = resolve_map(
        resident_textures,
        &material.metallic_roughness_texture,
        super::texture_residency::TextureColorSpace::Linear,
        super::texture_mips::TextureMipSemantic::LinearData,
        texture_defaults.view(2),
        material_index,
        "metallic-roughness",
        fallback_counters,
    )?;
    let occlusion = resolve_map(
        resident_textures,
        &material.occlusion_texture,
        super::texture_residency::TextureColorSpace::Linear,
        super::texture_mips::TextureMipSemantic::LinearData,
        texture_defaults.view(3),
        material_index,
        "occlusion",
        fallback_counters,
    )?;
    let emissive = if let Some(ov) = svt_override {
        ov.indirection_view
    } else {
        resolve_map(
            resident_textures,
            &material.emissive_texture,
            super::texture_residency::TextureColorSpace::Srgb,
            super::texture_mips::TextureMipSemantic::Color,
            texture_defaults.view(4),
            material_index,
            "emissive",
            fallback_counters,
        )?
    };
    let stylized = resolve_map(
        resident_textures,
        &material.stylized_ramp_texture,
        super::texture_residency::TextureColorSpace::Srgb,
        super::texture_mips::TextureMipSemantic::Color,
        texture_defaults.view(5),
        material_index,
        "stylized ramp",
        fallback_counters,
    )?;
    let mut samplers = std::array::from_fn(|slot| {
        texture_defaults.filtering_sampler(material.texture_samplers[slot])
    });
    if let Some(ov) = svt_override {
        samplers[0] = ov.atlas_sampler;
    }
    Ok(etalon_render::materials::MaterialSlots {
        views: [
            base,
            normal,
            metallic_roughness,
            occlusion,
            emissive,
            stylized,
        ],
        samplers,
    })
}

#[allow(clippy::too_many_arguments)]
fn create_material_gpu_with_environment_and_svt<'a>(
    device: &etalon::Device,
    layout: &etalon::BindGroupLayout,
    _texture_layout: &etalon::BindGroupLayout,
    texture_defaults: &super::material_textures::MaterialTextureDefaults,
    resident_textures: &super::texture_residency::ResidentTextureMap,
    materials: &[MaterialRecord],
    ranges: &[SubmeshRange],
    positions: &[[f32; 3]],
    indices: &[u32],
    mesh_index_count: u32,
    environment: &EnvironmentLightingGpu,
    svt_overrides: &[Option<SvtMaterialSlotOverride<'a>>],
    fallback_counters: &mut super::RenderFallbackCounters,
) -> Result<MaterialGpu, String> {
    validate_material_bindings(materials, ranges, mesh_index_count)
        .map_err(|error| format!("MAT1 material/range validation: {error}"))?;
    let draws = build_material_draws(materials, ranges, positions, indices)?;
    let transparent_draw_order = draws
        .iter()
        .enumerate()
        .filter_map(|(index, draw)| {
            (materials[draw.material_index].opacity_mode == OpacityMode::Blend).then_some(index)
        })
        .collect();

    let uniforms = materials
        .iter()
        .map(MaterialUniform::from)
        .collect::<Vec<_>>();
    etalon_render::materials::create(
        device,
        layout,
        &uniforms,
        environment,
        draws,
        transparent_draw_order,
        |material_index| {
            let ov = svt_overrides.get(material_index).copied().flatten();
            resolve_material_slots(
                material_index,
                &materials[material_index],
                texture_defaults,
                resident_textures,
                ov,
                fallback_counters,
            )
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn resolve_map<'a>(
    resident_textures: &'a super::texture_residency::ResidentTextureMap,
    digest: &[u8; 32],
    color_space: super::texture_residency::TextureColorSpace,
    mip_semantic: super::texture_mips::TextureMipSemantic,
    fallback: &'a etalon::TextureView,
    material_index: usize,
    slot: &str,
    fallback_counters: &mut super::RenderFallbackCounters,
) -> Result<&'a etalon::TextureView, String> {
    if digest == &[0; 32] {
        return Ok(fallback);
    }
    if let Some(view) = super::texture_residency::resident_view(
        resident_textures,
        digest,
        color_space,
        mip_semantic,
    ) {
        return Ok(view);
    }
    let hex_digest = etalon_render::verification_telemetry::hex_digest(digest);
    fallback_counters.record_neutral_texture_fallback(hex_digest.clone());
    if super::strict_no_fallback_enabled() {
        return Err(format!(
            "ETALON_STRICT_NO_FALLBACK: missing resident texture for material[{material_index}] slot '{slot}' sha256={hex_digest}"
        ));
    }
    Ok(fallback)
}

#[cfg(test)]
#[path = "materials_tests.rs"]
mod tests;
