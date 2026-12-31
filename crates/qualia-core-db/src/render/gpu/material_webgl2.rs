// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WebGL2 4-layer `RGBA8Unorm` `texture_2d_array` material binding builder (`Decision #7`).
//! Matches `MESH_WEBGL2_FAST_WGSL` `@group(2)` (6 bindings: UBO, D2Array, stylized ramp,
//! 2 samplers, EnvironmentLighting UBO) while keeping `SUN_SHADOW_WGSL` on the 14-binding layout.

use std::collections::BTreeMap;
use std::num::NonZeroU64;

use super::material_textures::{
    create_webgl2_packed_material_texture, pack_webgl2_material_layers_rgba8,
    MaterialTextureDefaults, WebGl2MaterialLayerInput,
};
use super::materials::{compute_emissive_scale, MaterialGpu, MaterialUniform, MATERIAL_UNIFORM_STRIDE};
use super::texture_mips::TextureMipSemantic;
use super::texture_residency::{resident_view, ResidentTextureMap, TextureColorSpace};
use crate::container_10d::MaterialRecord;
use crate::gpu_context::{global_vram_ledger, VramReservation, VramResourceClass};

/// Cached CPU RGBA8 image retained only when `webgl2_material_layout` is active.
#[derive(Clone, Debug)]
pub(super) struct WebGl2Rgba8Source {
    pub width: u32,
    pub height: u32,
    pub rgba8: Vec<u8>,
}

/// GPU resources owning WebGL2 4-layer packed `@group(2)` textures, HDR-scaled uniforms, and bind groups.
pub(super) struct WebGl2MaterialGpuSet {
    _uniform_buffer: etalon::Buffer,
    _textures: Vec<etalon::Texture>,
    _reservations: Vec<VramReservation<'static>>,
    pub(super) bind_groups: Vec<etalon::BindGroup>,
}

fn cache_input_checked<'a>(
    cache: &'a BTreeMap<[u8; 32], WebGl2Rgba8Source>,
    digest: &[u8; 32],
    material_index: usize,
    slot: &str,
    fallback_counters: &mut super::RenderFallbackCounters,
) -> Result<Option<WebGl2MaterialLayerInput<'a>>, String> {
    if digest == &[0; 32] {
        return Ok(None);
    }
    if let Some(src) = cache.get(digest) {
        return Ok(Some(WebGl2MaterialLayerInput {
            width: src.width,
            height: src.height,
            rgba8: &src.rgba8,
        }));
    }
    let hex_digest = etalon_render::verification_telemetry::hex_digest(digest);
    fallback_counters.record_neutral_texture_fallback(hex_digest.clone());
    if super::strict_no_fallback_enabled() {
        return Err(format!(
            "ETALON_STRICT_NO_FALLBACK: missing WebGL2 RGBA8 cache entry for material[{material_index}] slot '{slot}' sha256={hex_digest}"
        ));
    }
    Ok(None)
}

fn pick_target_dims(
    layers: [Option<WebGl2MaterialLayerInput<'_>>; 5],
    max_dim: u32,
) -> (u32, u32) {
    let mut best = (1u32, 1u32);
    let mut best_area = 1u64;
    for layer in layers.into_iter().flatten() {
        let w = layer.width.clamp(1, max_dim.max(1));
        let h = layer.height.clamp(1, max_dim.max(1));
        let area = u64::from(w).saturating_mul(u64::from(h));
        if area > best_area {
            best = (w, h);
            best_area = area;
        }
    }
    best
}

/// Packs and uploads WebGL2 4-layer `RGBA8Unorm` material arrays with full mip chains and
/// HDR emissive scale uniforms matching `MESH_WEBGL2_FAST_WGSL`, recording every fallback.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_webgl2_material_set_checked(
    device: &etalon::Device,
    queue: &etalon::Queue,
    layout: &etalon::BindGroupLayout,
    texture_defaults: &MaterialTextureDefaults,
    resident_textures: &ResidentTextureMap,
    webgl2_rgba8_cache: &BTreeMap<[u8; 32], WebGl2Rgba8Source>,
    materials: &[MaterialRecord],
    material_gpu: &MaterialGpu,
    fallback_counters: &mut super::RenderFallbackCounters,
) -> Result<WebGl2MaterialGpuSet, String> {
    let max_dim = device.limits().max_texture_dimension_2d.clamp(1, 256);
    let uniform_count = materials.len().max(1);
    let uniform_bytes = (uniform_count as u64)
        .checked_mul(MATERIAL_UNIFORM_STRIDE)
        .ok_or_else(|| "WebGL2 material uniform buffer size overflow".to_string())?;
    let uniform_reservation = global_vram_ledger()
        .try_reserve_graphics(VramResourceClass::Geometry, uniform_bytes.max(16))
        .map_err(|error| format!("WebGL2 material uniform buffer VRAM refused: {error}"))?;
    let uniforms: Vec<MaterialUniform> = materials
        .iter()
        .map(MaterialUniform::to_webgl2_uniform)
        .collect();
    let uniform_buffer = device.create_buffer(&etalon::BufferDescriptor {
        label: Some("portal-webgl2-material-uniform-buffer"),
        size: uniform_bytes,
        usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    if !uniforms.is_empty() {
        queue.write_buffer(&uniform_buffer, 0, bytemuck::cast_slice(&uniforms));
    }

    let mut textures = Vec::with_capacity(materials.len());
    let mut reservations = Vec::with_capacity(materials.len() + 1);
    reservations.push(uniform_reservation);
    let mut bind_groups = Vec::with_capacity(materials.len());

    for (material_index, material) in materials.iter().enumerate() {
        let base = cache_input_checked(
            webgl2_rgba8_cache,
            &material.base_color_texture,
            material_index,
            "base colour",
            fallback_counters,
        )?;
        let normal = cache_input_checked(
            webgl2_rgba8_cache,
            &material.normal_texture,
            material_index,
            "normal",
            fallback_counters,
        )?;
        let mr = cache_input_checked(
            webgl2_rgba8_cache,
            &material.metallic_roughness_texture,
            material_index,
            "metallic-roughness",
            fallback_counters,
        )?;
        let occ = cache_input_checked(
            webgl2_rgba8_cache,
            &material.occlusion_texture,
            material_index,
            "occlusion",
            fallback_counters,
        )?;
        let emissive = cache_input_checked(
            webgl2_rgba8_cache,
            &material.emissive_texture,
            material_index,
            "emissive",
            fallback_counters,
        )?;
        let (w, h) = pick_target_dims([base, normal, mr, occ, emissive], max_dim);
        let emissive_scale = compute_emissive_scale(material.emissive);
        let packed = pack_webgl2_material_layers_rgba8(
            w,
            h,
            base,
            normal,
            mr,
            occ,
            emissive,
            emissive_scale,
        )?;
        let bytes = packed.total_mip_chain_bytes();
        let reservation = global_vram_ledger()
            .try_reserve_graphics(VramResourceClass::TextureResidency, bytes.max(16))
            .map_err(|error| format!("WebGL2 packed material array VRAM refused: {error}"))?;
        let (tex, array_view) = create_webgl2_packed_material_texture(device, queue, &packed)?;
        let stylized_view = if material.stylized_ramp_texture == [0; 32] {
            texture_defaults.view(5)
        } else if let Some(view) = resident_view(
            resident_textures,
            &material.stylized_ramp_texture,
            TextureColorSpace::Srgb,
            TextureMipSemantic::Color,
        ) {
            view
        } else {
            let hex_digest = etalon_render::verification_telemetry::hex_digest(
                &material.stylized_ramp_texture,
            );
            fallback_counters.record_neutral_texture_fallback(hex_digest.clone());
            if super::strict_no_fallback_enabled() {
                return Err(format!(
                    "ETALON_STRICT_NO_FALLBACK: missing resident texture for material[{material_index}] slot 'stylized ramp' sha256={hex_digest}"
                ));
            }
            texture_defaults.view(5)
        };
        let array_sampler = texture_defaults.filtering_sampler(material.texture_samplers[0]);
        let ramp_sampler = texture_defaults.filtering_sampler(material.texture_samplers[5]);
        let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-webgl2-material-array-bind-group"),
            layout,
            entries: &[
                etalon::BindGroupEntry {
                    binding: 0,
                    resource: etalon::BindingResource::Buffer(etalon::BufferBinding {
                        buffer: &uniform_buffer,
                        offset: 0,
                        size: NonZeroU64::new(MATERIAL_UNIFORM_STRIDE),
                    }),
                },
                etalon::BindGroupEntry {
                    binding: 1,
                    resource: etalon::BindingResource::TextureView(&array_view),
                },
                etalon::BindGroupEntry {
                    binding: 2,
                    resource: etalon::BindingResource::TextureView(stylized_view),
                },
                etalon::BindGroupEntry {
                    binding: 3,
                    resource: etalon::BindingResource::Sampler(array_sampler),
                },
                etalon::BindGroupEntry {
                    binding: 4,
                    resource: etalon::BindingResource::Sampler(ramp_sampler),
                },
                etalon::BindGroupEntry {
                    binding: 5,
                    resource: material_gpu.environment_uniform_buffer.as_entire_binding(),
                },
            ],
        });
        textures.push(tex);
        reservations.push(reservation);
        bind_groups.push(bg);
    }

    Ok(WebGl2MaterialGpuSet {
        _uniform_buffer: uniform_buffer,
        _textures: textures,
        _reservations: reservations,
        bind_groups,
    })
}

impl super::PortalGpu {
    /// Returns `true` when this portal uses the 4-layer packed WebGL2 material array layout.
    pub fn uses_webgl2_material_layout(&self) -> bool {
        self.webgl2_material_layout.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(feature = "wgsl-forge", feature = "webgl2"))]
    #[test]
    fn webgl2_group2_layout_matches_mesh_webgl2_fast_wgsl() {
        let module =
            prism::front::wgsl::parse_str(etalon_render::shaders::MESH_WEBGL2_FAST_WGSL)
                .expect("parse MESH_WEBGL2_FAST_WGSL");
        let mut group2_bindings = std::collections::BTreeMap::new();
        for (_, gv) in module.global_variables.iter() {
            if let Some(rb) = &gv.binding {
                if rb.group == 2 {
                    group2_bindings.insert(rb.binding, &module.types[gv.ty].inner);
                }
            }
        }
        assert_eq!(group2_bindings.len(), 6);
        assert!(matches!(
            group2_bindings.get(&1),
            Some(prism::TypeInner::Image {
                dim: prism::ImageDimension::D2,
                arrayed: true,
                ..
            })
        ));
        assert!(matches!(
            group2_bindings.get(&2),
            Some(prism::TypeInner::Image {
                dim: prism::ImageDimension::D2,
                arrayed: false,
                ..
            })
        ));
        assert!(matches!(
            group2_bindings.get(&3),
            Some(prism::TypeInner::Sampler { .. })
        ));
        assert!(matches!(
            group2_bindings.get(&4),
            Some(prism::TypeInner::Sampler { .. })
        ));
        assert!(matches!(
            group2_bindings.get(&5),
            Some(prism::TypeInner::Struct { .. })
        ));
    }

    #[test]
    fn pick_target_dims_selects_largest_clamped_layer() {
        let small = [0u8; 4 * 4 * 4];
        let large = [0u8; 16 * 8 * 4];
        let dims = pick_target_dims(
            [
                Some(WebGl2MaterialLayerInput {
                    width: 4,
                    height: 4,
                    rgba8: &small,
                }),
                Some(WebGl2MaterialLayerInput {
                    width: 16,
                    height: 8,
                    rgba8: &large,
                }),
                None,
                None,
                None,
            ],
            12,
        );
        assert_eq!(dims, (12, 8));
        assert_eq!(pick_target_dims([None; 5], 1024), (1, 1));
    }

    #[test]
    fn cache_input_checked_records_missing_digest_in_fallback_counters() {
        let cache = BTreeMap::new();
        let mut counters = super::super::RenderFallbackCounters::default();
        assert!(cache_input_checked(&cache, &[0; 32], 0, "base colour", &mut counters)
            .expect("zero digest")
            .is_none());
        assert!(counters.is_clean());
        if !super::super::strict_no_fallback_enabled() {
            assert!(cache_input_checked(&cache, &[0xAB; 32], 0, "emissive", &mut counters)
                .expect("non-strict fallback")
                .is_none());
            assert!(!counters.is_clean());
        }
    }
}
