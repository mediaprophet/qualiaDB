// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Per-slot incremental `O(delta)` GPU mesh buffers for `PortalGpu` (`SOTA-01C`, `ENF-08`).
//!
//! Each resident slot owns independent `etalon::Buffer`s (positions, colours, normals, tangents,
//! UVs, skin/morph weights, indices), per-slot material bind groups, per-slot instance storage
//! buffers, and a `VramReservation<'static>` that releases tracked VRAM immediately on drop.

use std::collections::BTreeMap;

use super::super::instance_stream::GpuInstanceStream;
use super::super::materials::{
    create_material_gpu_with_svt, MaterialGpu, MATERIAL_UNIFORM_STRIDE, MAX_MATERIAL_DRAWS,
};
use super::super::{default_gpu_tangent, PortalGpu};
use crate::container_10d::{validate_material_bindings, MaterialRecord, OpacityMode, SubmeshRange};
use crate::gpu_context::{global_vram_ledger, VramReservation, VramResourceClass};
use crate::render::instance_culling::GpuInstanceRecord;
use crate::render::skeletal::GpuSkinMorphVertex;

/// Bounded CPU triangle/instance snapshot cached per resident slot for DDGI SAH BVH builds.
pub(super) struct SlotBvhSource {
    pub(super) positions: Vec<[f32; 3]>,
    pub(super) indices: Vec<u32>,
    pub(super) draws: Vec<(u32, u32, MaterialRecord)>,
    pub(super) instance_matrices: Vec<[[f32; 4]; 4]>,
    pub(super) culled_empty: bool,
}

impl SlotBvhSource {
    fn from_mesh(
        positions: &[[f32; 3]],
        indices: &[u32],
        materials: &[MaterialRecord],
        ranges: &[SubmeshRange],
    ) -> Self {
        let mut draws = Vec::new();
        for r in ranges {
            let mat = materials
                .iter()
                .find(|m| m.id == r.material_id)
                .copied()
                .unwrap_or_else(MaterialRecord::legacy_default);
            if mat.opacity_mode != OpacityMode::Blend {
                draws.push((r.first_index, r.index_count, mat));
            }
        }
        Self {
            positions: positions.to_vec(),
            indices: indices.to_vec(),
            draws,
            instance_matrices: Vec::new(),
            culled_empty: false,
        }
    }
}

/// Independent GPU resource bundle owned by one resident asset slot.
pub(super) struct ResidentSlotGpuMesh {
    pub(super) generation: u64,
    pub(super) buffers: etalon_render::mesh::MeshBuffers<VramReservation<'static>>,
    pub(super) material_gpu: MaterialGpu,
    pub(super) webgl2_material_bgs: Option<super::super::material_webgl2::WebGl2MaterialGpuSet>,
    pub(super) instances: GpuInstanceStream,
    pub(super) bvh_source: SlotBvhSource,
    pub(super) resident_bytes: u64,
    pub(super) instance_bytes: u64,
    pub(super) lod_level: u8,
}

/// Table of GPU-resident asset slots owned by `PortalGpu` (via `MeshSkinningGpu`).
#[derive(Default)]
pub(super) struct ResidentSlotTable {
    pub(super) slots: BTreeMap<String, ResidentSlotGpuMesh>,
    pub(super) total_resident_bytes: u64,
    pub(super) slots_evicted_gpu: u64,
}

/// Converts a TRS transform (`translation`, quaternion `[x, y, z, w]`, `scale`) to a column-major 4×4 matrix.
pub fn trs_to_col_major_mat4(
    translation: [f32; 3],
    rotation: [f32; 4],
    scale: [f32; 3],
) -> [[f32; 4]; 4] {
    let qlen = (rotation[0] * rotation[0]
        + rotation[1] * rotation[1]
        + rotation[2] * rotation[2]
        + rotation[3] * rotation[3])
        .sqrt();
    let (x, y, z, w) = if qlen > 1e-6 && qlen.is_finite() {
        (rotation[0] / qlen, rotation[1] / qlen, rotation[2] / qlen, rotation[3] / qlen)
    } else {
        (0.0, 0.0, 0.0, 1.0)
    };
    let (xx, yy, zz) = (x * x, y * y, z * z);
    let (xy, xz, yz) = (x * y, x * z, y * z);
    let (wx, wy, wz) = (w * x, w * y, w * z);
    let [sx, sy, sz] = scale;
    [
        [(1.0 - 2.0 * (yy + zz)) * sx, (2.0 * (xy + wz)) * sx, (2.0 * (xz - wy)) * sx, 0.0],
        [(2.0 * (xy - wz)) * sy, (1.0 - 2.0 * (xx + zz)) * sy, (2.0 * (yz + wx)) * sy, 0.0],
        [(2.0 * (xz + wy)) * sz, (2.0 * (yz - wx)) * sz, (1.0 - 2.0 * (xx + yy)) * sz, 0.0],
        [translation[0], translation[1], translation[2], 1.0],
    ]
}

fn identity_mat4() -> [[f32; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn bind_slot_geometry<'a>(pass: &mut etalon::RenderPass<'a>, slot: &'a ResidentSlotGpuMesh) {
    pass.set_bind_group(3, slot.instances.bind_group(), &[]);
    pass.set_vertex_buffer(0, slot.buffers.vertex_buf.slice(..));
    pass.set_vertex_buffer(1, slot.buffers.color_buf.slice(..));
    pass.set_vertex_buffer(2, slot.buffers.normal_buf.slice(..));
    pass.set_vertex_buffer(3, slot.buffers.tangent_buf.slice(..));
    pass.set_vertex_buffer(4, slot.buffers.uv_buf.slice(..));
    pass.set_vertex_buffer(5, slot.buffers.skin_morph_buf.slice(..));
    pass.set_index_buffer(slot.buffers.index_buf.slice(..), slot.buffers.index_format);
}

impl PortalGpu {
    /// Uploads or replaces a single asset slot's independent GPU buffers (`O(delta)`).
    #[allow(clippy::too_many_arguments)]
    pub fn upsert_resident_slot_mesh(
        &mut self, slot_id: &str, positions: &[[f32; 3]], colors: &[[f32; 4]], normals: &[[f32; 3]],
        tangents: &[[f32; 4]], uvs: &[[f32; 2]], skin_morph: Option<&[GpuSkinMorphVertex]>,
        indices: &[u32], materials: &[MaterialRecord], ranges: &[SubmeshRange], lod_level: u8,
    ) -> Result<u64, String> {
        let id = slot_id.trim();
        if id.is_empty() { return Err("resident slot_id must be non-empty".into()); }
        if positions.is_empty() || indices.len() < 3 { return Err("resident slot mesh is empty".into()); }
        let vlen = positions.len();
        if colors.len() != vlen || normals.len() != vlen || uvs.len() != vlen {
            return Err("resident slot vertex attribute lengths do not match positions".into());
        }
        let generated_tangents;
        let tangent_slice = if tangents.len() == vlen {
            tangents
        } else if tangents.is_empty() {
            generated_tangents = normals.iter().copied().map(default_gpu_tangent).collect::<Vec<_>>();
            generated_tangents.as_slice()
        } else {
            return Err("resident slot tangent length mismatch".into());
        };
        let index_count = u32::try_from(indices.len()).map_err(|_| "slot index count exceeds u32")?;
        let mut sorted_mats = if materials.is_empty() { vec![MaterialRecord::legacy_default()] } else { materials.to_vec() };
        sorted_mats.sort_by_key(|m| m.id);
        sorted_mats.dedup_by_key(|m| m.id);
        let default_range;
        let range_slice = if ranges.is_empty() {
            default_range = [SubmeshRange { first_index: 0, index_count, material_id: sorted_mats[0].id, semantic_id: crate::q_hash(id) }];
            default_range.as_slice()
        } else { ranges };
        if sorted_mats.len() > crate::container_10d::MAX_MATERIALS || range_slice.len() > MAX_MATERIAL_DRAWS {
            return Err("resident slot material or draw count exceeds GPU limits".into());
        }
        validate_material_bindings(&sorted_mats, range_slice, index_count)
            .map_err(|e| format!("slot material ranges invalid: {e}"))?;

        let sm_stride = std::mem::size_of::<GpuSkinMorphVertex>() as u64;
        let mat_bytes = (sorted_mats.len() as u64).saturating_mul(MATERIAL_UNIFORM_STRIDE);
        let geom_bytes = (vlen as u64).saturating_mul(12 + 16 + 12 + 16 + 8 + sm_stride)
            .saturating_add((indices.len() as u64).saturating_mul(4)).saturating_add(mat_bytes);
        let reservation = global_vram_ledger()
            .try_reserve_graphics(VramResourceClass::Geometry, geom_bytes)
            .map_err(|_| format!("GPU VRAM reservation refused for slot '{id}' ({geom_bytes} B)"))?;
        let svt_overrides: Vec<_> = sorted_mats.iter()
            .map(|m| self.svt.as_ref().and_then(|s| s.slot_override_for_digest(&m.base_color_texture))).collect();
        let material_gpu = create_material_gpu_with_svt(
            &self.device, &self.mesh_material_layout, &self.mesh_texture_layout, &self.material_texture_defaults,
            &self.resident_textures, &sorted_mats, range_slice, positions, indices, index_count,
            &svt_overrides, &mut self.fallback_counters,
        )?;
        let buffers = if let Some(sm) = skin_morph {
            etalon_render::mesh::MeshBuffers::upload_with_skin_morph(
                &self.device, positions, colors, normals, tangent_slice, uvs, sm, indices, reservation,
            )?
        } else {
            etalon_render::mesh::MeshBuffers::upload(
                &self.device, positions, colors, normals, tangent_slice, uvs, indices, reservation,
            )?
        };
        let webgl2_material_bgs = if let Some(gl_layout) = self.webgl2_material_layout.as_ref() {
            Some(super::super::material_webgl2::build_webgl2_material_set_checked(
                &self.device,
                &self.queue,
                gl_layout,
                &self.material_texture_defaults,
                &self.resident_textures,
                &self.webgl2_rgba8_cache,
                &sorted_mats,
                &material_gpu,
                &mut self.fallback_counters,
            )?)
        } else {
            None
        };
        let bvh_source = SlotBvhSource::from_mesh(positions, indices, &sorted_mats, range_slice);
        let table = &mut self.skinning.slot_buffers;
        let (generation, instances, instance_bytes, prev_inst_mats, prev_culled) = if let Some(prev) = table.slots.remove(id) {
            table.total_resident_bytes = table.total_resident_bytes.saturating_sub(prev.resident_bytes.saturating_add(prev.instance_bytes));
            (prev.generation.saturating_add(1), prev.instances, prev.instance_bytes, prev.bvh_source.instance_matrices, prev.bvh_source.culled_empty)
        } else {
            let inst = GpuInstanceStream::new(&self.device, &self.mesh_instance_layout)
                .map_err(|e| format!("slot instance stream init failed: {e:?}"))?;
            (1, inst, std::mem::size_of::<GpuInstanceRecord>() as u64, Vec::new(), false)
        };
        let mut bvh_source = bvh_source;
        bvh_source.instance_matrices = prev_inst_mats;
        bvh_source.culled_empty = prev_culled;
        table.total_resident_bytes = table.total_resident_bytes.saturating_add(geom_bytes.saturating_add(instance_bytes));
        table.slots.insert(id.to_string(), ResidentSlotGpuMesh {
            generation, buffers, material_gpu, webgl2_material_bgs, instances, bvh_source, resident_bytes: geom_bytes, instance_bytes, lod_level,
        });
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
        self.ao_history_valid = false;
        self.gi_ddgi.mark_bvh_dirty();
        Ok(generation)
    }

    /// Updates only `slot_id`'s GPU instance buffer (`O(instances)`) without disturbing other slots.
    pub fn set_resident_slot_instances(
        &mut self, slot_id: &str, transforms: &[([f32; 3], [f32; 4], [f32; 3])],
    ) -> Result<u32, String> {
        let id = slot_id.trim();
        let slot_hash = crate::q_hash(id);
        let records: Vec<GpuInstanceRecord> = if transforms.is_empty() {
            vec![GpuInstanceRecord::new(identity_mat4(), slot_hash)]
        } else {
            transforms.iter().map(|&(t, r, s)| GpuInstanceRecord::new(trs_to_col_major_mat4(t, r, s), slot_hash)).collect()
        };
        let table = &mut self.skinning.slot_buffers;
        let slot = table.slots.get_mut(id).ok_or_else(|| format!("resident slot not found on GPU: {id}"))?;
        let new_inst_bytes = (records.len() as u64).saturating_mul(std::mem::size_of::<GpuInstanceRecord>() as u64);
        slot.instances.replace_packed(
            &self.device, &self.queue, &self.mesh_instance_layout, bytemuck::cast_slice(&records),
        ).map_err(|e| format!("slot instance buffer update failed: {e:?}"))?;
        table.total_resident_bytes = table.total_resident_bytes.saturating_sub(slot.instance_bytes).saturating_add(new_inst_bytes);
        slot.instance_bytes = new_inst_bytes;
        slot.bvh_source.instance_matrices = records.iter().map(|r| r.world_from_local).collect();
        slot.bvh_source.culled_empty = false;
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
        self.ao_history_valid = false;
        self.gi_ddgi.mark_bvh_dirty();
        Ok(slot.instances.count())
    }

    /// Updates `slot_id`'s GPU instance buffer, drawing `0` instances when `transforms` is empty.
    pub fn set_resident_slot_instances_culled(
        &mut self,
        slot_id: &str,
        transforms: &[([f32; 3], [f32; 4], [f32; 3])],
    ) -> Result<u32, String> {
        let id = slot_id.trim();
        if !transforms.is_empty() {
            return self.set_resident_slot_instances(id, transforms);
        }
        let table = &mut self.skinning.slot_buffers;
        let slot = table
            .slots
            .get_mut(id)
            .ok_or_else(|| format!("resident slot not found on GPU: {id}"))?;
        slot.instances
            .replace_culled_packed(&self.device, &self.queue, &self.mesh_instance_layout, &[])
            .map_err(|e| format!("slot instance cull update failed: {e:?}"))?;
        table.total_resident_bytes = table.total_resident_bytes.saturating_sub(slot.instance_bytes);
        slot.instance_bytes = 0;
        slot.bvh_source.instance_matrices.clear();
        slot.bvh_source.culled_empty = true;
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
        self.gi_ddgi.mark_bvh_dirty();
        Ok(0)
    }

    /// Physically drops `slot_id`'s `etalon::Buffer`s and `VramReservation<'static>` (`ENF-08`).
    pub fn remove_resident_slot(&mut self, slot_id: &str) -> u64 {
        let table = &mut self.skinning.slot_buffers;
        let Some(removed) = table.slots.remove(slot_id.trim()) else { return 0; };
        let freed = removed.resident_bytes.saturating_add(removed.instance_bytes);
        drop(removed);
        table.total_resident_bytes = table.total_resident_bytes.saturating_sub(freed);
        table.slots_evicted_gpu = table.slots_evicted_gpu.saturating_add(1);
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
        self.ao_history_valid = false;
        self.gi_ddgi.mark_bvh_dirty();
        freed
    }

    #[inline] pub fn resident_slot_generation(&self, slot_id: &str) -> Option<u64> {
        self.skinning.slot_buffers.slots.get(slot_id.trim()).map(|s| s.generation)
    }
    #[inline] pub fn resident_slot_lod(&self, slot_id: &str) -> Option<u8> {
        self.skinning.slot_buffers.slots.get(slot_id.trim()).map(|s| s.lod_level)
    }
    #[inline] pub fn resident_slot_count(&self) -> usize { self.skinning.slot_buffers.slots.len() }
    #[inline] pub fn resident_slot_bytes(&self) -> u64 { self.skinning.slot_buffers.total_resident_bytes }
    #[inline] pub fn resident_slots_evicted(&self) -> u64 { self.skinning.slot_buffers.slots_evicted_gpu }
    #[inline] pub fn has_resident_slots(&self) -> bool { !self.skinning.slot_buffers.slots.is_empty() }

    /// Records opaque + alpha-mask draws for every GPU-resident asset slot into the active pass.
    pub(super) fn record_resident_slots_opaque<'a>(
        &'a self, pass: &mut etalon::RenderPass<'a>, hdr: bool, trace_counts: &mut super::verification::FramePassCounts,
    ) {
        if self.skinning.slot_buffers.slots.is_empty() { return; }
        let Some(mesh_pipe) = (if hdr { self.mesh_pipeline_hdr.as_ref() } else { Some(&self.mesh_pipeline) }) else { return; };
        let rev_z = self.camera_ext.reverse_z_infinite;
        pass.set_bind_group(0, &self.mesh_frame_bind, &[]);
        pass.set_bind_group(1, &self.mesh_model_bind, &[]);
        let mut active_key: Option<(bool, bool)> = None;
        for slot in self.skinning.slot_buffers.slots.values() {
            let inst_count = slot.instances.count();
            if inst_count == 0 { continue; }
            bind_slot_geometry(pass, slot);
            for draw in &slot.material_gpu.draws {
                if draw.opacity_mode == OpacityMode::Blend { continue; }
                let key = (draw.missing_material_maps, draw.double_sided);
                if active_key != Some(key) {
                    pass.set_pipeline(mesh_pipe.select_for_draw_depth(key.0, key.1, rev_z));
                    active_key = Some(key);
                }
                let mat_bg = if !hdr {
                    slot.webgl2_material_bgs
                        .as_ref()
                        .map_or(&slot.material_gpu.material_bind_groups[draw.material_index], |g| {
                            &g.bind_groups[draw.material_index]
                        })
                } else {
                    &slot.material_gpu.material_bind_groups[draw.material_index]
                };
                pass.set_bind_group(2, mat_bg, &[draw.material_offset]);
                pass.draw_indexed(draw.first_index..draw.first_index.saturating_add(draw.index_count), 0, 0..inst_count);
                trace_counts.mesh_opaque_draws = trace_counts.mesh_opaque_draws.saturating_add(1);
            }
        }
    }

    /// Records alpha-blended draws for every GPU-resident asset slot into the post-opaque pass.
    pub(super) fn record_resident_slots_blend<'a>(
        &'a self, pass: &mut etalon::RenderPass<'a>, hdr: bool, trace_counts: &mut super::verification::FramePassCounts,
    ) {
        if self.skinning.slot_buffers.slots.is_empty() { return; }
        let Some(blend_pipe) = (if hdr { self.mesh_pipeline_hdr_blend.as_ref() } else { Some(&self.mesh_pipeline_blend) }) else { return; };
        let rev_z = self.camera_ext.reverse_z_infinite;
        let mut active_variant: Option<bool> = None;
        for slot in self.skinning.slot_buffers.slots.values() {
            let inst_count = slot.instances.count();
            if inst_count == 0 || slot.material_gpu.transparent_draw_order.is_empty() { continue; }
            pass.set_bind_group(0, &self.mesh_frame_bind, &[]);
            pass.set_bind_group(1, &self.mesh_model_bind, &[]);
            bind_slot_geometry(pass, slot);
            for &draw_idx in &slot.material_gpu.transparent_draw_order {
                let draw = &slot.material_gpu.draws[draw_idx];
                if active_variant != Some(draw.missing_material_maps) {
                    pass.set_pipeline(blend_pipe.select_for_draw_depth(draw.missing_material_maps, true, rev_z));
                    active_variant = Some(draw.missing_material_maps);
                }
                let mat_bg = if !hdr {
                    slot.webgl2_material_bgs
                        .as_ref()
                        .map_or(&slot.material_gpu.material_bind_groups[draw.material_index], |g| {
                            &g.bind_groups[draw.material_index]
                        })
                } else {
                    &slot.material_gpu.material_bind_groups[draw.material_index]
                };
                pass.set_bind_group(2, mat_bg, &[draw.material_offset]);
                pass.draw_indexed(draw.first_index..draw.first_index.saturating_add(draw.index_count), 0, 0..inst_count);
                trace_counts.mesh_blend_draws = trace_counts.mesh_blend_draws.saturating_add(1);
            }
        }
    }
}
