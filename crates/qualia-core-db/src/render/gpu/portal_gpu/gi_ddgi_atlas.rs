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

const MAX_BVH_TRIANGLES: usize = 65_536;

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
        );
    }
}
