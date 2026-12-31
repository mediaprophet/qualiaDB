// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Atlas allocation, Band-0/1 clearing, Band-2 GGX BRDF LUT packing, and BVH triangle
//! extraction helpers for `DdgiRuntimeGpu` (`WP-SOTA-15`).

use etalon_render::ibl_cubemap::{integrate_split_sum_brdf_zero_heap, IBL_BRDF_LUT_SIZE};
use etalon_render::lighting::{DdgiGridConfig, SceneBvhTriGpu};
use etalon_render::texture_codec::f32_to_f16_bits;

pub(super) fn create_ddgi_atlas(
    device: &etalon::Device,
    cfg: &DdgiGridConfig,
    compute_supported: bool,
    label: &str,
) -> (etalon::Texture, etalon::TextureView) {
    let (width, height) = cfg.atlas_dimensions();
    let usage = if compute_supported {
        etalon::TextureUsages::TEXTURE_BINDING
            | etalon::TextureUsages::STORAGE_BINDING
            | etalon::TextureUsages::COPY_DST
    } else {
        etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST
    };
    let tex = device.create_texture(&etalon::TextureDescriptor {
        label: Some(label),
        size: etalon::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format: etalon::TextureFormat::Rgba16Float,
        usage,
        view_formats: &[],
    });
    let view = tex.create_view(&etalon::TextureViewDescriptor::default());
    (tex, view)
}

/// Deterministically zeroes Band 0 (irradiance) and Band 1 (visibility) rows (`0..brdf_lut_y_offset`)
/// while preserving the packed `128x128` GGX split-sum BRDF LUT in Band 2.
pub(super) fn clear_ddgi_atlas_bands01(
    queue: &etalon::Queue,
    cfg: &DdgiGridConfig,
    atlas: &etalon::Texture,
) {
    let (width, _) = cfg.atlas_dimensions();
    let clear_rows = cfg.brdf_lut_y_offset();
    if width == 0 || clear_rows == 0 {
        return;
    }
    let zeros = vec![0u8; (width as usize) * (clear_rows as usize) * 8];
    queue.write_texture(
        etalon::TexelCopyTextureInfo {
            texture: atlas,
            mip_level: 0,
            origin: etalon::Origin3d::ZERO,
            aspect: etalon::TextureAspect::All,
        },
        &zeros,
        etalon::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 8),
            rows_per_image: Some(clear_rows),
        },
        etalon::Extent3d {
            width,
            height: clear_rows,
            depth_or_array_layers: 1,
        },
    );
}

pub(super) fn upload_brdf_lut_band2(
    queue: &etalon::Queue,
    cfg: &DdgiGridConfig,
    atlas: &etalon::Texture,
) {
    let dim = IBL_BRDF_LUT_SIZE;
    let mut pixels = vec![0u16; (dim * dim * 4) as usize];
    for y in 0..dim {
        let rough = ((y as f32) + 0.5) / (dim as f32);
        for x in 0..dim {
            let ndotv = ((x as f32) + 0.5) / (dim as f32);
            let [scale, bias] = integrate_split_sum_brdf_zero_heap(ndotv, rough, 64);
            let idx = ((y * dim + x) * 4) as usize;
            pixels[idx] = f32_to_f16_bits(scale);
            pixels[idx + 1] = f32_to_f16_bits(bias);
            pixels[idx + 2] = 0;
            pixels[idx + 3] = f32_to_f16_bits(1.0);
        }
    }
    queue.write_texture(
        etalon::TexelCopyTextureInfo {
            texture: atlas,
            mip_level: 0,
            origin: etalon::Origin3d {
                x: 0,
                y: cfg.brdf_lut_y_offset(),
                z: 0,
            },
            aspect: etalon::TextureAspect::All,
        },
        bytemuck::cast_slice(&pixels),
        etalon::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(dim * 8),
            rows_per_image: Some(dim),
        },
        etalon::Extent3d {
            width: dim,
            height: dim,
            depth_or_array_layers: 1,
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn make_bvh_tri(
    v0: [f32; 3],
    v1: [f32; 3],
    v2: [f32; 3],
    albedo: [f32; 3],
    emissive: [f32; 3],
    metallic: f32,
    roughness: f32,
    ior: f32,
    double_sided: bool,
) -> SceneBvhTriGpu {
    let e1 = [v1[0] - v0[0], v1[1] - v0[1], v1[2] - v0[2]];
    let e2 = [v2[0] - v0[0], v2[1] - v0[1], v2[2] - v0[2]];
    let cx = e1[1] * e2[2] - e1[2] * e2[1];
    let cy = e1[2] * e2[0] - e1[0] * e2[2];
    let cz = e1[0] * e2[1] - e1[1] * e2[0];
    let len = (cx * cx + cy * cy + cz * cz).sqrt();
    let n = if len > 1e-8 {
        [cx / len, cy / len, cz / len]
    } else {
        [0.0, 1.0, 0.0]
    };
    SceneBvhTriGpu {
        v0_metallic: [v0[0], v0[1], v0[2], metallic.clamp(0.0, 1.0)],
        e1_roughness: [e1[0], e1[1], e1[2], roughness.clamp(0.04, 1.0)],
        e2_ior: [e2[0], e2[1], e2[2], ior.clamp(1.0, 2.5)],
        normal_flags: [n[0], n[1], n[2], if double_sided { 1.0 } else { 0.0 }],
        albedo_alpha: [albedo[0], albedo[1], albedo[2], 1.0],
        emissive_pad: [emissive[0], emissive[1], emissive[2], 0.0],
    }
}

fn transform_point(m: [[f32; 4]; 4], p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[1][0] * p[1] + m[2][0] * p[2] + m[3][0],
        m[0][1] * p[0] + m[1][1] * p[1] + m[2][1] * p[2] + m[3][1],
        m[0][2] * p[0] + m[1][2] * p[1] + m[2][2] * p[2] + m[3][2],
    ]
}

fn mul_mat4(a: [[f32; 4]; 4], b: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            out[c][r] =
                a[0][r] * b[c][0] + a[1][r] * b[c][1] + a[2][r] * b[c][2] + a[3][r] * b[c][3];
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
const MAX_BVH_TRIANGLES: usize = 65_536;
#[cfg(target_arch = "wasm32")]
const MAX_BVH_TRIANGLES: usize = 4_096;

pub(super) fn extract_mesh_bvh_tris(
    mesh: &super::super::MeshGpu,
    model_matrix: [[f32; 4]; 4],
    instances: &[crate::render::instance_culling::GpuInstanceRecord],
) -> Vec<SceneBvhTriGpu> {
    let mut tris = Vec::new();
    let inst_count = instances.len().max(1);
    'outer: for draw in &mesh.material_gpu.draws {
        if draw.opacity_mode == crate::container_10d::OpacityMode::Blend {
            continue;
        }
        let mat = mesh
            .material_records
            .get(draw.material_index)
            .cloned()
            .unwrap_or_else(crate::container_10d::MaterialRecord::legacy_default);
        let albedo = [mat.base_color[0], mat.base_color[1], mat.base_color[2]];
        let start = draw.first_index as usize;
        let end = (start + draw.index_count as usize).min(mesh.cpu_indices.len());
        for inst_idx in 0..inst_count {
            let xform = if instances.is_empty() {
                model_matrix
            } else {
                mul_mat4(model_matrix, instances[inst_idx].world_from_local)
            };
            let mut i = start;
            while i + 2 < end {
                let w0 = transform_point(xform, mesh.cpu_positions[mesh.cpu_indices[i] as usize]);
                let w1 =
                    transform_point(xform, mesh.cpu_positions[mesh.cpu_indices[i + 1] as usize]);
                let w2 =
                    transform_point(xform, mesh.cpu_positions[mesh.cpu_indices[i + 2] as usize]);
                tris.push(make_bvh_tri(
                    w0,
                    w1,
                    w2,
                    albedo,
                    mat.emissive,
                    mat.metallic,
                    mat.roughness,
                    mat.ior,
                    mat.double_sided,
                ));
                if tris.len() >= MAX_BVH_TRIANGLES {
                    break 'outer;
                }
                i += 3;
            }
        }
    }
    tris
}

pub(super) fn append_slot_buffers_bvh_tris(
    slot_buffers: &super::slot_buffers::ResidentSlotTable,
    tris: &mut Vec<SceneBvhTriGpu>,
) {
    if tris.len() >= MAX_BVH_TRIANGLES {
        return;
    }
    let identity = [
        [1.0f32, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    'outer: for slot in slot_buffers.slots.values() {
        let src = &slot.bvh_source;
        if src.culled_empty || src.positions.is_empty() || src.indices.len() < 3 {
            continue;
        }
        let inst_count = src.instance_matrices.len().max(1);
        for &(first_index, index_count, mat) in &src.draws {
            let albedo = [mat.base_color[0], mat.base_color[1], mat.base_color[2]];
            let start = first_index as usize;
            let end = (start + index_count as usize).min(src.indices.len());
            for inst_idx in 0..inst_count {
                let xform = src.instance_matrices.get(inst_idx).copied().unwrap_or(identity);
                let mut i = start;
                while i + 2 < end {
                    let (i0, i1, i2) = (src.indices[i] as usize, src.indices[i + 1] as usize, src.indices[i + 2] as usize);
                    if let (Some(&p0), Some(&p1), Some(&p2)) = (src.positions.get(i0), src.positions.get(i1), src.positions.get(i2)) {
                        tris.push(make_bvh_tri(
                            transform_point(xform, p0), transform_point(xform, p1), transform_point(xform, p2),
                            albedo, mat.emissive, mat.metallic, mat.roughness, mat.ior, mat.double_sided,
                        ));
                        if tris.len() >= MAX_BVH_TRIANGLES {
                            break 'outer;
                        }
                    }
                    i += 3;
                }
            }
        }
    }
}

impl super::super::PortalGpu {
    pub(super) fn refresh_mesh_frame_bind_for_gi(&mut self) {
        let (ao_view, packed_surface_view) = self
            .ao_targets
            .as_ref()
            .map(|r| (r.ao_view(), r.normal_view()))
            .unwrap_or((
                self.material_texture_defaults.view(3),
                self.material_texture_defaults.view(1),
            ));
        let csm_array_view = self
            .shadow_target
            .as_ref()
            .map(|t| &t.array_view)
            .unwrap_or(&self.shadow_fallback_array_view);
        let local_shadow_atlas_view = self
            .local_shadow_atlas_target
            .as_ref()
            .map(|t| &t.view)
            .unwrap_or(&self.shadow_fallback_d2_view);
        let brdf_or_ddgi_view = self
            .gi_ddgi
            .active_brdf_or_ddgi_view(&self.ibl_cubemap.brdf_lut_view);
        let wind_grid_buf = self.mesh_frame_has_wind_grid.then(|| {
            self.sota16
                .wind_field
                .as_ref()
                .and_then(|wf| wf.wind_grid_buffer())
                .unwrap_or(&self.default_wind_grid_buf)
        });
        self.mesh_frame_bind = super::super::create_mesh_frame_bind(
            &self.device,
            &self.mesh_frame_layout,
            &self.camera_buf,
            &self.observer_buf,
            csm_array_view,
            local_shadow_atlas_view,
            &self.shadow_sampler,
            &self.shadow_uniform_buf,
            &self.local_shadow_atlas_uniform_buf,
            ao_view,
            packed_surface_view,
            &self.ao_uniform_buf,
            &self.atmosphere_uniform_buf,
            &self.ibl_cubemap,
            brdf_or_ddgi_view,
            &self.cluster_lights,
            self.gi_ddgi.volume_buffer(),
            wind_grid_buf,
        );
    }

    /// Selects the Anvil scalable GI & reflections tier (`H0H1IblOnly`, `H2H3DdgiSsr`,
    /// `H4H5RtSurfelBvh`, or `H4H5HardwareRayQuery`).
    pub fn set_gi_quality_tier(&mut self, tier: etalon_render::lighting::GiQualityTier) {
        self.gi_ddgi.set_tier(&self.device, &self.queue, tier);
        if tier.uses_ssr() || tier.uses_rt_gi() {
            let ssr = self.gi_ssr_enabled;
            let seam = self.gi_multi_display_seam_safe;
            let gi_refl = self.ensure_gi_reflections();
            gi_refl.set_tier(tier);
            gi_refl.set_ssr_enabled(ssr);
            gi_refl.set_multi_display_seam_safe(seam);
        } else if let Some(gi_refl) = self.gi_reflections.as_mut() {
            gi_refl.set_tier(tier);
        }
        self.refresh_mesh_frame_bind_for_gi();
    }

    /// Returns the active GI & reflections tier.
    pub fn gi_quality_tier(&self) -> etalon_render::lighting::GiQualityTier {
        self.gi_ddgi.tier()
    }

    /// Enables or disables Hi-Z Screen-Space Reflections on `H2`–`H3` tiers.
    pub fn set_ssr_enabled(&mut self, enabled: bool) {
        self.gi_ssr_enabled = enabled;
        if let Some(gi_refl) = self.gi_reflections.as_mut() {
            gi_refl.set_ssr_enabled(enabled);
        }
    }

    /// Enables or disables `H6MultiDisplay` seam-safe mode (automatically disables screen-space SSR
    /// so multi-frustum tiled walls remain `< 1 LSB` seam-free).
    pub fn set_multi_display_seam_safe(&mut self, enabled: bool) {
        self.gi_multi_display_seam_safe = enabled;
        if let Some(gi_refl) = self.gi_reflections.as_mut() {
            gi_refl.set_multi_display_seam_safe(enabled);
        }
    }

    /// Freezes converged DDGI probes across multi-display tile passes of the same frame so every
    /// frustum samples the exact same world-space irradiance snapshot (`WP-SOTA-21/22`).
    pub fn set_ddgi_probes_frozen(&mut self, frozen: bool) {
        self.gi_ddgi.set_probes_frozen(frozen);
    }

    /// Returns `true` when the active GPU device exposes hardware `EXPERIMENTAL_RAY_QUERY`.
    pub fn hardware_ray_query_supported(&self) -> bool {
        self.device.limits().max_compute_workgroups_per_dimension > 0
            && self
                .device
                .features()
                .contains(etalon::Features::EXPERIMENTAL_RAY_QUERY)
    }

    /// Returns the number of world-space scene triangles indexed in the GPU GI SAH BVH.
    pub fn gi_bvh_triangle_count(&self) -> usize {
        self.gi_ddgi.bvh_counts().1 as usize
    }

    pub(super) fn record_ddgi_gi_pass(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
    ) -> Option<super::gi_ddgi::DdgiPassSummary> {
        let tier = self.gi_ddgi.tier();
        if !tier.uses_ddgi() && !tier.uses_rt_gi() {
            return None;
        }
        let model = super::super::motor_to_mat4_col(self.last_admitted);
        self.gi_ddgi.ensure_bvh_updated(
            &self.device,
            &self.queue,
            self.mesh.as_ref(),
            model,
            &self.mesh_instance_source,
            &self.skinning.slot_buffers,
        );
        let summary = self.gi_ddgi.record_ddgi_pass(
            &self.device,
            &self.queue,
            encoder,
            &self.ibl_cubemap.irradiance_cubemap_view,
            &self.ibl_cubemap.sampler,
            &self.cluster_lights.scene_lights_buf,
            self.scene_lights.len() as u32,
            self.camera.sun_dir,
            self.camera.sun_intensity,
            self.camera.ambient_intensity,
            self.sky_enabled,
        );
        if summary.is_some() {
            self.refresh_mesh_frame_bind_for_gi();
        }
        summary
    }
}
