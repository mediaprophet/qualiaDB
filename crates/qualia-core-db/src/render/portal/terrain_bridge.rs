// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! `QualiaPortal` bridge for multi-layer height-blended terrain splatting (`TERRAIN_WGSL` on
//! WebGPU, vertex-blended splat `SlotMeshData` parity on WebGL2) and direct `SlotMeshData` uploads.

use super::slot_residency::{AssetSlotHandle, PortalError, SlotMeshData, SlotPayload};
use super::*;
use crate::render::gpu::{
    TerrainLayerTextures, TerrainMaterialConfig, TerrainMeshInput, MAX_TERRAIN_LAYERS,
};

pub const PORTAL_SPLATTED_TERRAIN_SLOT_ID: &str = "__portal_splatted_terrain";

fn ortho_tangent(n: [f32; 3]) -> [f32; 4] {
    let a = if n[0].abs() < 0.8 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let c = [
        n[1] * a[2] - n[2] * a[1],
        n[2] * a[0] - n[0] * a[2],
        n[0] * a[1] - n[1] * a[0],
    ];
    let len = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    if len > f32::EPSILON && len.is_finite() {
        [c[0] / len, c[1] / len, c[2] / len, 1.0]
    } else {
        [1.0, 0.0, 0.0, 1.0]
    }
}

fn sample_splat_weights(
    splat_rgba8: &[u8],
    sw: usize,
    sh: usize,
    one_layer_bytes: usize,
    u: f32,
    v: f32,
) -> [f32; MAX_TERRAIN_LAYERS] {
    let mut out = [0.0f32; MAX_TERRAIN_LAYERS];
    if sw == 0 || sh == 0 || splat_rgba8.len() < one_layer_bytes {
        out[0] = 1.0;
        return out;
    }
    let px = (u.clamp(0.0, 1.0) * (sw.saturating_sub(1) as f32)).round() as usize;
    let py = (v.clamp(0.0, 1.0) * (sh.saturating_sub(1) as f32)).round() as usize;
    let off = (py.min(sh - 1) * sw + px.min(sw - 1)) * 4;
    if off + 4 <= one_layer_bytes {
        for c in 0..4 {
            out[c] = splat_rgba8[off + c] as f32 / 255.0;
        }
    }
    if splat_rgba8.len() >= one_layer_bytes * 2 && off + 4 <= one_layer_bytes {
        let base = one_layer_bytes + off;
        for c in 0..4 {
            out[4 + c] = splat_rgba8[base + c] as f32 / 255.0;
        }
    }
    let sum: f32 = out.iter().copied().sum();
    if sum > 1e-5 && sum.is_finite() {
        for w in &mut out {
            *w /= sum;
        }
    } else {
        out[0] = 1.0;
    }
    out
}

fn terrain_mesh_to_slot_mesh(
    mesh: &TerrainMeshInput,
    config: &TerrainMaterialConfig,
    splat_rgba8: &[u8],
    splat_dim: (u32, u32),
) -> Result<SlotMeshData, String> {
    if mesh.vertices.is_empty() || mesh.indices.len() < 3 || mesh.indices.len() % 3 != 0 {
        return Err("terrain mesh requires non-empty triangle list".into());
    }
    let (sw, sh) = (splat_dim.0 as usize, splat_dim.1 as usize);
    let one_layer_bytes = sw
        .checked_mul(sh)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| "terrain splat dimensions overflow".to_string())?;
    if splat_rgba8.len() != one_layer_bytes && splat_rgba8.len() != one_layer_bytes * 2 {
        return Err("terrain splat buffer length must match 4-channel or 8-channel RGBA8".into());
    }

    let n = mesh.vertices.len();
    let mut positions = Vec::with_capacity(n);
    let mut normals = Vec::with_capacity(n);
    let mut tangents = Vec::with_capacity(n);
    let mut uvs = Vec::with_capacity(n);
    let mut colors = Vec::with_capacity(n);
    let layer_count = config.layer_count.clamp(1, MAX_TERRAIN_LAYERS);
    let cliff_start_cos = config.cliff_slope_start_deg.to_radians().cos();
    let cliff_end_cos = config.cliff_slope_end_deg.to_radians().cos();
    let cliff_idx = config.cliff_layer_index.min(layer_count - 1);

    for v in &mesh.vertices {
        let nl = (v.normal[0] * v.normal[0] + v.normal[1] * v.normal[1] + v.normal[2] * v.normal[2])
            .sqrt();
        let nrm = if nl > 1e-6 && nl.is_finite() {
            [v.normal[0] / nl, v.normal[1] / nl, v.normal[2] / nl]
        } else {
            [0.0, 1.0, 0.0]
        };
        let mut w = sample_splat_weights(splat_rgba8, sw, sh, one_layer_bytes, v.uv[0], v.uv[1]);
        let cliff_t = if cliff_start_cos > cliff_end_cos {
            ((cliff_start_cos - nrm[1]) / (cliff_start_cos - cliff_end_cos)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if cliff_t > 0.0 {
            for item in w.iter_mut().take(layer_count) {
                *item *= 1.0 - cliff_t * 0.65;
            }
            w[cliff_idx] += cliff_t * 0.65;
        }
        let mut rgb = [0.0f32; 3];
        let mut wsum = 0.0f32;
        for (i, &wi) in w.iter().enumerate().take(layer_count) {
            if wi > 1e-5 {
                let tint = config.layers[i].tint_and_roughness;
                rgb[0] += tint[0] * wi;
                rgb[1] += tint[1] * wi;
                rgb[2] += tint[2] * wi;
                wsum += wi;
            }
        }
        if wsum > 1e-5 {
            rgb[0] /= wsum;
            rgb[1] /= wsum;
            rgb[2] /= wsum;
        } else {
            let tint = config.layers[0].tint_and_roughness;
            rgb = [tint[0], tint[1], tint[2]];
        }
        if config.wetness_enabled {
            let h_above = v.position[1] - config.water_level_y;
            if h_above < config.wet_band_height {
                let wet = (1.0 - (h_above.max(0.0) / config.wet_band_height.max(0.05)))
                    .clamp(0.0, 1.0);
                let scale = 1.0 - wet * (1.0 - config.wet_albedo_scale.clamp(0.15, 1.0));
                rgb[0] *= scale;
                rgb[1] *= scale;
                rgb[2] *= scale;
            }
        }
        positions.push(v.position);
        normals.push(nrm);
        tangents.push(ortho_tangent(nrm));
        uvs.push(v.uv);
        colors.push([rgb[0].clamp(0.0, 1.0), rgb[1].clamp(0.0, 1.0), rgb[2].clamp(0.0, 1.0), 1.0]);
    }

    Ok(SlotMeshData {
        positions,
        colors,
        normals,
        tangents,
        uvs,
        indices: mesh.indices.clone(),
        material_ids: vec![0u64; n],
        materials: Vec::new(),
        submesh_ranges: Vec::new(),
        skin_morph: Vec::new(),
        skl2_payload: None,
        lod_level: 0,
    })
}

impl QualiaPortal {
    /// Registers or replaces a single resident mesh slot directly without `.10d` re-encoding.
    pub fn add_mesh_slot(
        &mut self,
        slot_id: &str,
        mesh: SlotMeshData,
    ) -> Result<AssetSlotHandle, PortalError> {
        self.adopt_pending_gpu();
        let handle = self
            .slot_residency
            .add_asset_slot(slot_id, SlotPayload::Mesh(mesh))?;
        self.flush_dirty_slots_to_gpu();
        Ok(handle)
    }

    /// Uploads a multi-layer height-blended terrain mesh using `TERRAIN_WGSL` on WebGPU, or
    /// a vertex-blended splat parity `SlotMeshData` on WebGL2.
    pub fn upload_splatted_terrain(
        &mut self,
        mesh: &TerrainMeshInput,
        config: &TerrainMaterialConfig,
        layer_textures: &TerrainLayerTextures,
        splat_rgba8: &[u8],
        splat_dim: (u32, u32),
    ) -> Result<u32, String> {
        self.adopt_pending_gpu();
        if self.gpu.is_some() {
            if self
                .slot_residency
                .remove_asset_slot(PORTAL_SPLATTED_TERRAIN_SLOT_ID)
            {
                self.flush_dirty_slots_to_gpu();
            }
            if let Some(ref mut gpu) = self.gpu {
                return gpu.upload_terrain(mesh, config, layer_textures, splat_rgba8, splat_dim);
            }
        }
        if self.anatomy_webgl2.is_some() {
            let slot_mesh = terrain_mesh_to_slot_mesh(mesh, config, splat_rgba8, splat_dim)?;
            let tris = (slot_mesh.indices.len() / 3) as u32;
            self.add_mesh_slot(PORTAL_SPLATTED_TERRAIN_SLOT_ID, slot_mesh)
                .map_err(|e| e.to_string())?;
            return Ok(tris);
        }
        Err("No active WebGPU or WebGL2 renderer bound for splatted terrain upload".into())
    }

    /// Clears any resident splatted terrain from both WebGPU `TerrainGpu` and WebGL2 slot store.
    pub fn clear_splatted_terrain(&mut self) {
        if let Some(ref mut gpu) = self.gpu {
            gpu.clear_terrain();
        }
        if self
            .slot_residency
            .remove_asset_slot(PORTAL_SPLATTED_TERRAIN_SLOT_ID)
        {
            self.flush_dirty_slots_to_gpu();
        }
    }
}
