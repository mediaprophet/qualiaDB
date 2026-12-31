// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Asset-slot and bundle scene loader for `QualiaPortal` (`SOTA-01C`).
//!
//! Incremental `O(delta)` residency APIs update individual asset slots in `self.slot_residency`
//! and flush dirty/evicted slots directly to `PortalGpu` (`slot_buffers`) and `AnatomyWebGl2`
//! (`resident_slots`) without rebuilding unrelated slots or resetting skeletal playback clocks.

use super::slot_residency::{AssetSlotHandle, PortalError, ResidencyMetrics, SlotPayload, SlotTransform};
use super::*;

#[cfg(target_arch = "wasm32")]
fn trs_to_mat4(t: [f32; 3], r: [f32; 4], s: [f32; 3]) -> [[f32; 4]; 4] {
    let ql = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2] + r[3] * r[3]).sqrt();
    let (x, y, z, w) = if ql > 1e-6 && ql.is_finite() { (r[0] / ql, r[1] / ql, r[2] / ql, r[3] / ql) } else { (0.0, 0.0, 0.0, 1.0) };
    let (xx, yy, zz, xy, xz, yz, wx, wy, wz) = (x * x, y * y, z * z, x * y, x * z, y * z, w * x, w * y, w * z);
    [
        [(1.0 - 2.0 * (yy + zz)) * s[0], (2.0 * (xy + wz)) * s[0], (2.0 * (xz - wy)) * s[0], 0.0],
        [(2.0 * (xy - wz)) * s[1], (1.0 - 2.0 * (xx + zz)) * s[1], (2.0 * (yz + wx)) * s[1], 0.0],
        [(2.0 * (xz + wy)) * s[2], (2.0 * (yz - wx)) * s[2], (1.0 - 2.0 * (xx + yy)) * s[2], 0.0],
        [t[0], t[1], t[2], 1.0],
    ]
}

impl QualiaPortal {
    /// Flushes all removed and dirty slots in `self.slot_residency` to active GPU/WebGL2 backends.
    pub(super) fn flush_dirty_slots_to_gpu(&mut self) {
        let removed = self.slot_residency.drain_removed_slots();
        #[cfg(target_arch = "wasm32")]
        for id in &removed {
            if let Some(ref mut gpu) = self.gpu {
                gpu.remove_resident_slot(id);
            }
            if let Some(ref mut gl) = self.anatomy_webgl2 {
                gl.remove_resident_slot(id);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = removed;

        let dirty_ids = self.slot_residency.dirty_slot_ids();
        let inst_dirty_ids = self.slot_residency.instance_dirty_slot_ids();
        if dirty_ids.is_empty() && inst_dirty_ids.is_empty() {
            self.sync_slot_body_counts();
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mut uploaded_gpu = false;
            let mut uploaded_gl = false;
            let mut staged_skl2 = false;
            let total_skl2_joints = self
                .slot_residency
                .total_skl2_palette_joints()
                .max(self.scene_animation.gpu_palette_joints_used as usize);
            let mut cleaned = Vec::with_capacity(dirty_ids.len());
            for id in &dirty_ids {
                let Some(mesh) = self.slot_residency.slot_mesh(id) else { continue; };
                let instances = self.slot_residency.slot_instances(id).unwrap_or(&[]);
                let explicit = self.slot_residency.slot_instances_explicit(id);
                let trs: Vec<_> = instances.iter().map(SlotTransform::as_trs_tuple).collect();
                if let Some(ref mut gpu) = self.gpu {
                    let sm = (mesh.skin_morph.len() == mesh.positions.len()).then_some(mesh.skin_morph.as_slice());
                    if gpu
                        .upsert_resident_slot_mesh(
                            id, &mesh.positions, &mesh.colors, &mesh.normals, &mesh.tangents,
                            &mesh.uvs, sm, &mesh.indices, &mesh.materials, &mesh.submesh_ranges,
                            mesh.lod_level,
                        )
                        .is_ok()
                    {
                        if explicit || !trs.is_empty() {
                            let _ = gpu.set_resident_slot_instances_culled(id, &trs);
                        }
                        if let Some(actor) = self.slot_residency.slot_skl2_actor(id) {
                            if gpu.stage_rig_motor_palette_slice_f64(
                                actor.gpu_joint_offset as usize, total_skl2_joints, actor.skin_motors(),
                            ) { staged_skl2 = true; }
                            if !actor.morph_weights().is_empty() { gpu.set_morph_weights(actor.morph_weights()); }
                        } else if let Some(rig) = self.slot_residency.slot_skl1_rig(id) {
                            if let Ok(pal) = rig.evaluate_skin_palette(0, self.slot_residency.slot_skeletal_time(id).unwrap_or(0.0)) {
                                if gpu.stage_rig_motor_palette_slice_f64(rig.gpu_joint_offset as usize, total_skl2_joints, &pal) { staged_skl2 = true; }
                            }
                        }
                        uploaded_gpu = true;
                        cleaned.push(id.clone());
                    }
                } else if let Some(ref mut gl) = self.anatomy_webgl2 {
                    let uv_slice = (mesh.uvs.len() == mesh.positions.len()).then_some(mesh.uvs.as_slice());
                    let sm = (mesh.skin_morph.len() == mesh.positions.len()).then_some(mesh.skin_morph.as_slice());
                    let skl2_actor = self.slot_residency.slot_skl2_actor(id);
                    let has_skl2 = mesh.skl2_payload.is_some() && sm.is_some();
                    if gl
                        .upsert_resident_slot(
                            id, &mesh.positions, &mesh.colors, &mesh.indices, &mesh.normals,
                            uv_slice, sm, has_skl2, 0u32, &mesh.materials, &mesh.submesh_ranges,
                        )
                        .is_ok()
                    {
                        if !trs.is_empty() {
                            let mats: Vec<[[f32; 4]; 4]> = trs.iter().map(|&(t, r, s)| trs_to_mat4(t, r, s)).collect();
                            let _ = gl.set_resident_slot_instances(id, &mats);
                        }
                        if let Some(actor) = skl2_actor {
                            if gl.stage_skl2_bone_palette_slice_f64(
                                actor.gpu_joint_offset as usize, total_skl2_joints, actor.skin_motors(),
                            ) { staged_skl2 = true; }
                        } else if let Some(rig) = self.slot_residency.slot_skl1_rig(id) {
                            if let Ok(pal) = rig.evaluate_skin_palette(0, self.slot_residency.slot_skeletal_time(id).unwrap_or(0.0)) {
                                if gl.stage_skl2_bone_palette_slice_f64(rig.gpu_joint_offset as usize, total_skl2_joints, &pal) { staged_skl2 = true; }
                            }
                        }
                        uploaded_gl = true;
                        cleaned.push(id.clone());
                    }
                }
            }
            if staged_skl2 {
                if let Some(ref mut gpu) = self.gpu { gpu.flush_rig_motor_palette(); }
                else if let Some(ref mut gl) = self.anatomy_webgl2 { gl.flush_skl2_bone_palette(); }
            }
            for id in cleaned { self.slot_residency.mark_clean(&id); }
            // Fast O(instances) path: never re-upload mesh buffers or repack WebGL2 textures.
            let mut inst_cleaned = Vec::with_capacity(inst_dirty_ids.len());
            for id in &inst_dirty_ids {
                let instances = self.slot_residency.slot_instances(id).unwrap_or(&[]);
                let trs: Vec<_> = instances.iter().map(SlotTransform::as_trs_tuple).collect();
                if let Some(ref mut gpu) = self.gpu {
                    if gpu.set_resident_slot_instances_culled(id, &trs).is_ok() {
                        inst_cleaned.push(id.clone());
                    }
                } else if let Some(ref mut gl) = self.anatomy_webgl2 {
                    let mats: Vec<[[f32; 4]; 4]> = trs.iter().map(|&(t, r, s)| trs_to_mat4(t, r, s)).collect();
                    if gl.set_resident_slot_instances(id, &mats).is_ok() {
                        inst_cleaned.push(id.clone());
                    }
                }
            }
            for id in inst_cleaned { self.slot_residency.mark_instances_clean(&id); }
            if uploaded_gpu {
                self.body_renderer = BodyRendererBackend::WebGpu;
                self.tier = 2;
                if let Some(ref mut gpu) = self.gpu {
                    self.graphics.apply_environment_to_gpu(gpu);
                }
            } else if uploaded_gl {
                self.body_renderer = BodyRendererBackend::WebGl2;
                self.tier = 1;
            }
        }
        self.sync_slot_body_counts();
    }

    fn sync_slot_body_counts(&mut self) {
        let mut verts = 0u64;
        let mut indices = 0u64;
        for id in self.slot_residency.slot_ids() {
            if let Some(h) = self.slot_residency.handle(&id) {
                verts = verts.saturating_add(u64::from(h.vertex_count));
                indices = indices.saturating_add(u64::from(h.index_count));
            }
        }
        if indices > 0 {
            self.body_vertex_count = verts.min(u64::from(u32::MAX)) as u32;
            self.body_index_count = indices.min(u64::from(u32::MAX)) as u32;
        }
    }

    /// Registers or replaces a single asset slot in `self.slot_residency` and flushes it to GPU (`O(delta)`).
    pub fn add_asset_slot(
        &mut self,
        slot_id: &str,
        encoded_10d: &[u8],
        rgba: [f32; 4],
        lod_level: u8,
    ) -> Result<AssetSlotHandle, PortalError> {
        self.adopt_pending_gpu();
        let handle = self.slot_residency.add_asset_slot(
            slot_id,
            SlotPayload::Encoded10d {
                bytes: encoded_10d.to_vec(),
                rgba,
                lod_level,
            },
        )?;
        self.flush_dirty_slots_to_gpu();
        Ok(handle)
    }

    /// Swaps only `slot_id`'s geometry/material LOD on GPU while preserving unrelated slots and skeletal clocks.
    pub fn swap_asset_lod(
        &mut self,
        slot_id: &str,
        encoded_10d: &[u8],
        rgba: [f32; 4],
        lod_level: u8,
    ) -> Result<(), PortalError> {
        self.adopt_pending_gpu();
        self.slot_residency.swap_asset_lod(
            slot_id,
            SlotPayload::Encoded10d {
                bytes: encoded_10d.to_vec(),
                rgba,
                lod_level,
            },
        )?;
        self.flush_dirty_slots_to_gpu();
        Ok(())
    }

    /// Drops a single resident asset slot and physically releases its GPU/WebGL2 buffers (`ENF-08`).
    pub fn remove_asset_slot(&mut self, slot_id: &str) -> bool {
        let removed = self.slot_residency.remove_asset_slot(slot_id);
        if removed {
            self.flush_dirty_slots_to_gpu();
        }
        removed
    }

    /// Updates only `slot_id`'s GPU instance transform slice (`O(instances)`).
    pub fn set_slot_instances(
        &mut self,
        slot_id: &str,
        transforms: Vec<SlotTransform>,
    ) -> Result<(), PortalError> {
        self.adopt_pending_gpu();
        self.slot_residency.set_slot_instances(slot_id, transforms)?;
        self.flush_dirty_slots_to_gpu();
        Ok(())
    }

    /// Live residency telemetry backed by real slot buffer drops (`ENF-08`).
    pub fn residency_metrics(&self) -> ResidencyMetrics {
        self.slot_residency.metrics()
    }

    /// Batch helper backing `QualiaPortal::load_body_from_qualia_bundle_mixed`.
    /// When a hardware GPU/WebGL2 backend is bound in authored-frame identity-fit mode, each organ
    /// is admitted strictly via `add_asset_slot` (`O(delta)` per slot, zero monolithic duplicate).
    pub(super) fn load_bundle_mixed_impl(
        &mut self,
        bytes: &[u8],
        system_levels: JsValue,
        disabled_parts: JsValue,
    ) -> Result<JsValue, JsValue> {
        use crate::bundle::BundleReader;
        use crate::render::anatomy_pack::AnatomyOrganMeta;

        self.adopt_pending_gpu();
        let levels: std::collections::HashMap<String, f32> =
            serde_wasm_bindgen::from_value(system_levels).unwrap_or_default();
        let disabled: std::collections::HashSet<String> =
            serde_wasm_bindgen::from_value(disabled_parts).unwrap_or_default();
        let reader = BundleReader::parse(bytes)
            .map_err(|e| JsValue::from_str(&format!("qualia bundle: {e}")))?;

        let hw_backend_ready = {
            #[cfg(target_arch = "wasm32")]
            {
                self.gpu.is_some() || self.anatomy_webgl2.is_some()
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                false
            }
        };
        if hw_backend_ready && self.body_fit.identity && self.preserve_authored_frame {
            let (mut loaded, mut refused, mut total_tris) = (0u32, 0u32, 0u32);
            for entry in reader.entries() {
                if entry.kind != "10d" || disabled.contains(&entry.key) { continue; }
                let Some(meta) = entry.meta.as_deref().and_then(AnatomyOrganMeta::from_cbor) else { continue; };
                let level = levels.get(&meta.system).copied().unwrap_or(1.0);
                if level <= 0.0 { continue; }
                let Some(organ_bytes) = reader.get(&entry.key) else { continue; };
                let rgba = [meta.rgba[0], meta.rgba[1], meta.rgba[2], meta.rgba[3] * level];
                match self.add_asset_slot(&entry.key, organ_bytes, rgba, 0) {
                    Ok(handle) => {
                        loaded += 1;
                        total_tris = total_tris.saturating_add(handle.index_count / 3);
                    }
                    Err(_) => refused += 1,
                }
            }
            if loaded == 0 {
                return Err(JsValue::from_str("anatomy_body_mesh_empty"));
            }
            let result = js_sys::Object::new();
            Reflect::set(&result, &JsValue::from_str("assets_loaded"), &JsValue::from_f64(loaded as f64))?;
            Reflect::set(&result, &JsValue::from_str("organs_loaded"), &JsValue::from_f64(loaded as f64))?;
            Reflect::set(&result, &JsValue::from_str("assets_refused"), &JsValue::from_f64(refused as f64))?;
            Reflect::set(&result, &JsValue::from_str("organs_refused"), &JsValue::from_f64(refused as f64))?;
            Reflect::set(&result, &JsValue::from_str("total_triangles"), &JsValue::from_f64(total_tris as f64))?;
            if let Ok(m_val) = serde_wasm_bindgen::to_value(&self.residency_metrics()) {
                let _ = Reflect::set(&result, &JsValue::from_str("residency_metrics"), &m_val);
            }
            return Ok(result.into());
        }

        let mut accum = BodyMeshAccum::new();
        for entry in reader.entries() {
            if entry.kind != "10d" || disabled.contains(&entry.key) { continue; }
            let Some(meta) = entry.meta.as_deref().and_then(AnatomyOrganMeta::from_cbor) else { continue; };
            let level = levels.get(&meta.system).copied().unwrap_or(1.0);
            if level <= 0.0 { continue; }
            let Some(organ_bytes) = reader.get(&entry.key) else { continue; };
            let rgba = [meta.rgba[0], meta.rgba[1], meta.rgba[2], meta.rgba[3] * level];
            accum.append_organ_10d_with_id(organ_bytes, rgba, Some(entry.key.as_str()));
        }
        let result = self.finish_body_mesh_upload(accum)?;
        if let Ok(m_val) = serde_wasm_bindgen::to_value(&self.residency_metrics()) {
            let _ = Reflect::set(&result, &JsValue::from_str("residency_metrics"), &m_val);
        }
        Ok(result)
    }
}

#[wasm_bindgen]
impl QualiaPortal {
    /// JS-facing incremental slot admission over a sealed `.10d` asset payload.
    pub fn add_asset_slot_js(
        &mut self,
        slot_id: &str,
        encoded_10d: &[u8],
        r: f32,
        g: f32,
        b: f32,
        a: f32,
        lod_level: u8,
    ) -> Result<JsValue, JsValue> {
        let handle = self
            .add_asset_slot(slot_id, encoded_10d, [r, g, b, a], lod_level)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        serde_wasm_bindgen::to_value(&handle)
            .map_err(|_| JsValue::from_str("slot handle encode failed"))
    }

    /// JS-facing incremental LOD replacement for one slot.
    pub fn swap_asset_lod_js(
        &mut self,
        slot_id: &str,
        encoded_10d: &[u8],
        r: f32,
        g: f32,
        b: f32,
        a: f32,
        lod_level: u8,
    ) -> Result<(), JsValue> {
        self.swap_asset_lod(slot_id, encoded_10d, [r, g, b, a], lod_level)
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// JS-facing single-slot eviction with real GPU buffer drop.
    pub fn remove_asset_slot_js(&mut self, slot_id: &str) -> bool {
        self.remove_asset_slot(slot_id)
    }

    /// JS-facing per-slot instance transform upload (JSON array of `SlotTransform`).
    pub fn set_slot_instances_json(
        &mut self,
        slot_id: &str,
        transforms_json: &str,
    ) -> Result<(), JsValue> {
        let transforms: Vec<SlotTransform> = serde_json::from_str(transforms_json)
            .map_err(|e| JsValue::from_str(&format!("invalid slot transforms: {e}")))?;
        self.set_slot_instances(slot_id, transforms)
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Evicts unpinned LRU slots until at least `target_bytes` are freed, physically dropping
    /// their GPU/WebGL2 buffers; returns real bytes freed (`ENF-08`).
    pub fn evict_lru_slots(&mut self, target_bytes: u64) -> u64 {
        let (freed, evicted_ids) = self.slot_residency.evict_lru_with_ids(target_bytes);
        if !evicted_ids.is_empty() {
            self.flush_dirty_slots_to_gpu();
        }
        freed
    }

    /// JS-facing LRU eviction accepting `f64` byte target and returning evicted slot count (`u32`).
    pub fn evict_lru_slots_js(&mut self, target_bytes: f64) -> u32 {
        let target = if target_bytes.is_finite() && target_bytes > 0.0 {
            target_bytes as u64
        } else {
            0
        };
        let (_, evicted_ids) = self.slot_residency.evict_lru_with_ids(target);
        let count = evicted_ids.len() as u32;
        if count > 0 {
            self.flush_dirty_slots_to_gpu();
        }
        count
    }

    /// Returns structured `ResidencyMetrics` telemetry (`slots_added`, `slots_swapped`, `slots_evicted`, `resident_bytes`, `last_op_bytes_uploaded`).
    pub fn residency_metrics_js(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.residency_metrics())
            .map_err(|_| JsValue::from_str("residency metrics encode failed"))
    }

    /// Loads per-organ `.10d` meshes in one shared body coordinate space with zero asset-specific colour overrides.
    pub fn load_body_organs_colored(&mut self, organs: &Array) -> Result<JsValue, JsValue> {
        let mut accum = BodyMeshAccum::new();
        let spans = Array::new();
        for i in 0..organs.length() {
            let organ = organs.get(i);
            let before = accum.positions.len() as u32;
            let bytes_val = Reflect::get(&organ, &JsValue::from_str("bytes"))
                .map_err(|_| JsValue::from_str("organ.bytes missing"))?;
            let bytes: Vec<u8> = js_sys::Uint8Array::new(&bytes_val).to_vec();
            let r = Reflect::get(&organ, &JsValue::from_str("r")).ok().and_then(|v| v.as_f64()).unwrap_or(0.5) as f32;
            let g = Reflect::get(&organ, &JsValue::from_str("g")).ok().and_then(|v| v.as_f64()).unwrap_or(0.6) as f32;
            let b = Reflect::get(&organ, &JsValue::from_str("b")).ok().and_then(|v| v.as_f64()).unwrap_or(0.8) as f32;
            let a = Reflect::get(&organ, &JsValue::from_str("a")).ok().and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let id = Reflect::get(&organ, &JsValue::from_str("id")).ok().and_then(|v| v.as_string()).unwrap_or_default();
            let first_index = accum.indices.len() as u32;
            accum.append_organ_10d_with_id(&bytes, [r, g, b, a], Some(id.as_str()));
            let count = accum.positions.len() as u32 - before;
            if count > 0 {
                let part_positions = &accum.positions[before as usize..];
                let (mut min_p, mut max_p) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
                for p in part_positions {
                    for axis in 0..3 {
                        if p[axis].is_finite() {
                            min_p[axis] = min_p[axis].min(p[axis]);
                            max_p[axis] = max_p[axis].max(p[axis]);
                        }
                    }
                }
                let bounding_radius_m = if min_p[0] <= max_p[0] {
                    let (dx, dy, dz) = (f64::from(max_p[0] - min_p[0]) * 0.5, f64::from(max_p[1] - min_p[1]) * 0.5, f64::from(max_p[2] - min_p[2]) * 0.5);
                    (dx * dx + dy * dy + dz * dz).sqrt().max(0.1)
                } else { 1.0 };
                let span = js_sys::Object::new();
                Reflect::set(&span, &JsValue::from_str("id"), &JsValue::from_str(&id))?;
                Reflect::set(&span, &JsValue::from_str("vertex_start"), &JsValue::from_f64(before as f64))?;
                Reflect::set(&span, &JsValue::from_str("vertex_count"), &JsValue::from_f64(count as f64))?;
                Reflect::set(&span, &JsValue::from_str("first_index"), &JsValue::from_f64(first_index as f64))?;
                Reflect::set(&span, &JsValue::from_str("index_count"), &JsValue::from_f64((accum.indices.len() as u32 - first_index) as f64))?;
                Reflect::set(&span, &JsValue::from_str("bounding_radius_m"), &JsValue::from_f64(bounding_radius_m))?;
                spans.push(&span);
            }
        }
        let result = self.finish_body_mesh_upload(accum)?;
        Reflect::set(&result, &JsValue::from_str("parts"), &spans)?;
        if let Ok(m_val) = serde_wasm_bindgen::to_value(&self.residency_metrics()) {
            let _ = Reflect::set(&result, &JsValue::from_str("residency_metrics"), &m_val);
        }
        self.present_misses = 0;
        Ok(result)
    }
}
