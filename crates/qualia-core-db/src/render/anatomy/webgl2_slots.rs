// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Resident asset slots, holograph, exposure, and WebGL2 shader compile/link helpers.

use js_sys::{Float32Array, Uint32Array};
use wasm_bindgen::JsValue;
use web_sys::{WebGl2RenderingContext, WebGlProgram, WebGlShader};
use crate::container_10d::{MaterialRecord, SubmeshRange};
use crate::gpu_context::{global_vram_ledger, VramResourceClass};
use crate::render::skeletal::GpuSkinMorphVertex;
#[cfg(feature = "gpu-runtime")]
use crate::render::rdf_holograph::RdfHolographScene;
#[cfg(feature = "gpu-runtime")]
use super::webgl2_holograph::WebGl2Holograph;
use super::webgl2::{AnatomyWebGl2, MeshDraw, WebGl2ResidentSlot};
use super::webgl2_output::WebGl2Output;

impl AnatomyWebGl2 {
    /// Frames rendered since init.
    pub fn frame_count(&self) -> u32 {
        self.frame_count
    }
    /// Sets the camera near plane (`[1e-5, 100_000.0] m`).
    pub fn set_near_plane(&mut self, near: f32) {
        if near.is_finite()
            && (0.00001..=crate::render::portal_camera_ext::MAX_CAMERA_NEAR_PLANE_M).contains(&near)
        {
            self.near_plane = near;
        }
    }

    /// Uploads an RDF holographic scene. Requires RGBA32F; fails closed if the pass is absent.
    #[cfg(feature = "gpu-runtime")]
    pub fn upload_holograph_scene(&mut self, scene: &RdfHolographScene) -> Result<(), JsValue> {
        if self.holograph.is_none() {
            self.holograph = Some(WebGl2Holograph::try_new(&self.gl)?);
        }
        self.frame_count = 0;
        self.holograph
            .as_mut()
            .ok_or_else(|| JsValue::from_str("webgl2_holograph_unavailable"))?
            .upload_scene(&self.gl, scene)
    }

    /// W-axis rotation applied to the holographic RDF theatre.
    #[cfg(feature = "gpu-runtime")]
    pub fn set_holograph_w_angle(&mut self, angle: f32) {
        self.holograph_w_angle = angle;
    }

    /// Selected holographic instance index, or `-1` for none.
    #[cfg(feature = "gpu-runtime")]
    pub fn set_holograph_selected(&mut self, selected: i32) {
        self.holograph_selected = selected;
    }

    /// Resident holographic instance count.
    #[cfg(feature = "gpu-runtime")]
    pub fn holograph_count(&self) -> i32 {
        self.holograph.as_ref().map_or(0, |h| h.count())
    }

    /// Sets exposure compensation in EV; `false` when out of range.
    pub fn set_exposure_compensation(&mut self, ev: f32) -> bool {
        self.output
            .as_mut()
            .is_some_and(|output| output.set_exposure(ev))
    }

    /// Sets temperature/tint compensation in EV; `false` when out of range.
    pub fn set_white_balance(&mut self, temperature_ev: f32, tint_ev: f32) -> bool {
        let Some(gains) =
            crate::render::output::white_balance_gains_from_stops(temperature_ev, tint_ev)
        else {
            return false;
        };
        let Some(output) = self.output.as_mut() else {
            return false;
        };
        output.set_white_balance(gains);
        true
    }

    /// `true` when the exposure-transform shader path is compiled.
    pub fn exposure_transform_available(&self) -> bool {
        self.output
            .as_ref()
            .is_some_and(WebGl2Output::transform_available)
    }

    /// `true` when HDR scene rendering is available.
    pub fn hdr_scene_available(&self) -> bool {
        self.output
            .as_ref()
            .is_some_and(WebGl2Output::hdr_scene_available)
    }

    /// Same span write the WebGPU mesh uses, so a walk on this path moves
    /// the person instead of leaving a frozen upload.
    pub fn write_vertices(&mut self, start: u32, positions: &[[f32; 3]]) {
        if positions.is_empty() || positions.iter().flatten().any(|v| !v.is_finite()) {
            return;
        }
        let Some(end) = (start as usize).checked_add(positions.len()) else {
            return;
        };
        if end > self.vertex_count {
            return;
        }
        let Some(offset) = (start as usize)
            .checked_mul(12)
            .and_then(|n| i32::try_from(n).ok())
        else {
            return;
        };
        self.gl.bind_buffer(
            WebGl2RenderingContext::ARRAY_BUFFER,
            Some(&self.position_buffer),
        );
        unsafe {
            let values = Float32Array::view(bytemuck::cast_slice(positions));
            self.gl.buffer_sub_data_with_i32_and_array_buffer_view(
                WebGl2RenderingContext::ARRAY_BUFFER,
                offset,
                &values,
            );
        }
    }

    /// Uploads or replaces a single asset slot's independent WebGL2 VAO and VBOs (`SOTA-01C`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn upsert_resident_slot(
        &mut self,
        slot_id: &str,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        indices: &[u32],
        normals: &[[f32; 3]],
        uv0: Option<&[[f32; 2]]>,
        skin_morph: Option<&[GpuSkinMorphVertex]>,
        has_skl2: bool,
        joint_offset: u32,
        materials: &[MaterialRecord],
        ranges: &[SubmeshRange],
    ) -> Result<u64, JsValue> {
        let id = slot_id.trim();
        if id.is_empty() || positions.is_empty() || indices.is_empty() || positions.len() != colors.len() || normals.len() != positions.len() {
            return Err(JsValue::from_str("webgl2_slot_mesh_invalid"));
        }
        let pos_bytes = i32::try_from(std::mem::size_of_val(positions))
            .map_err(|_| JsValue::from_str("webgl2_slot_pos_overflow"))?;
        let frame_bytes = pos_bytes.checked_mul(2).ok_or_else(|| JsValue::from_str("webgl2_slot_frame_overflow"))?;
        let uv_bytes = uv0.map_or(0usize, std::mem::size_of_val);
        let valid_skin = skin_morph.filter(|s| s.len() == positions.len() && has_skl2);
        let skin_bytes = valid_skin.map_or(0usize, std::mem::size_of_val);
        let bytes = (frame_bytes as usize)
            .saturating_add(std::mem::size_of_val(colors))
            .saturating_add(uv_bytes)
            .saturating_add(skin_bytes)
            .saturating_add(indices.len().saturating_mul(4)) as u64;
        let reservation = global_vram_ledger()
            .try_reserve_graphics(VramResourceClass::Geometry, bytes)
            .map_err(|_| JsValue::from_str("webgl2_slot_budget_exceeded"))?;
        let mut draws = Vec::with_capacity(ranges.len().max(1));
        if ranges.is_empty() {
            let fallback = MaterialRecord::legacy_default();
            let mat = materials.first().unwrap_or(&fallback);
            let cnt = i32::try_from(indices.len()).map_err(|_| JsValue::from_str("webgl2_slot_idx"))?;
            draws.push(MeshDraw::new(0, 0, cnt, mat));
        } else {
            let fallback = MaterialRecord::legacy_default();
            for r in ranges {
                let mat = materials.iter().find(|m| m.id == r.material_id).unwrap_or(&fallback);
                let off = i32::try_from(u64::from(r.first_index) * 4).map_err(|_| JsValue::from_str("webgl2_slot_off"))?;
                let cnt = i32::try_from(r.index_count).map_err(|_| JsValue::from_str("webgl2_slot_cnt"))?;
                draws.push(MeshDraw::new(r.first_index, off, cnt, mat));
            }
        }
        let vao = self.gl.create_vertex_array().ok_or_else(|| JsValue::from_str("webgl2_slot_vao"))?;
        let position_buffer = self.gl.create_buffer().ok_or_else(|| JsValue::from_str("webgl2_slot_pos"))?;
        let color_buffer = self.gl.create_buffer().ok_or_else(|| JsValue::from_str("webgl2_slot_col"))?;
        let uv_buffer = self.gl.create_buffer().ok_or_else(|| JsValue::from_str("webgl2_slot_uv"))?;
        let index_buffer = self.gl.create_buffer().ok_or_else(|| JsValue::from_str("webgl2_slot_idx"))?;
        self.gl.bind_vertex_array(Some(&vao));
        self.gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, Some(&position_buffer));
        unsafe {
            self.gl.buffer_data_with_i32(WebGl2RenderingContext::ARRAY_BUFFER, frame_bytes, WebGl2RenderingContext::STATIC_DRAW);
            self.gl.buffer_sub_data_with_i32_and_array_buffer_view(WebGl2RenderingContext::ARRAY_BUFFER, 0, &Float32Array::view(bytemuck::cast_slice(positions)));
            self.gl.buffer_sub_data_with_i32_and_array_buffer_view(WebGl2RenderingContext::ARRAY_BUFFER, pos_bytes, &Float32Array::view(bytemuck::cast_slice(normals)));
        }
        self.gl.enable_vertex_attrib_array(0);
        self.gl.vertex_attrib_pointer_with_i32(0, 3, WebGl2RenderingContext::FLOAT, false, 0, 0);
        self.gl.enable_vertex_attrib_array(2);
        self.gl.vertex_attrib_pointer_with_i32(2, 3, WebGl2RenderingContext::FLOAT, false, 0, pos_bytes);
        self.gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, Some(&color_buffer));
        unsafe { self.gl.buffer_data_with_array_buffer_view(WebGl2RenderingContext::ARRAY_BUFFER, &Float32Array::view(bytemuck::cast_slice(colors)), WebGl2RenderingContext::STATIC_DRAW); }
        self.gl.enable_vertex_attrib_array(1);
        self.gl.vertex_attrib_pointer_with_i32(1, 4, WebGl2RenderingContext::FLOAT, false, 0, 0);
        self.gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, Some(&uv_buffer));
        if let Some(uvs) = uv0.filter(|u| u.len() == positions.len()) {
            unsafe { self.gl.buffer_data_with_array_buffer_view(WebGl2RenderingContext::ARRAY_BUFFER, &Float32Array::view(bytemuck::cast_slice(uvs)), WebGl2RenderingContext::STATIC_DRAW); }
            self.gl.enable_vertex_attrib_array(3);
            self.gl.vertex_attrib_pointer_with_i32(3, 2, WebGl2RenderingContext::FLOAT, false, 0, 0);
        } else {
            self.gl.disable_vertex_attrib_array(3);
            self.gl.vertex_attrib2f(3, 0.0, 0.0);
        }
        let (skin_buffer, skinned) = if let Some(sm) = valid_skin {
            let sb = self.gl.create_buffer().ok_or_else(|| JsValue::from_str("webgl2_slot_skin"))?;
            self.gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, Some(&sb));
            unsafe {
                let raw: &[u8] = bytemuck::cast_slice(sm);
                self.gl.buffer_data_with_array_buffer_view(
                    WebGl2RenderingContext::ARRAY_BUFFER,
                    &js_sys::Uint8Array::view(raw),
                    WebGl2RenderingContext::STATIC_DRAW,
                );
            }
            let stride = std::mem::size_of::<GpuSkinMorphVertex>() as i32;
            self.gl.enable_vertex_attrib_array(8);
            self.gl.vertex_attrib_i_pointer_with_i32(
                8,
                4,
                WebGl2RenderingContext::UNSIGNED_SHORT,
                stride,
                0,
            );
            self.gl.enable_vertex_attrib_array(9);
            self.gl.vertex_attrib_pointer_with_i32(
                9,
                4,
                WebGl2RenderingContext::FLOAT,
                false,
                stride,
                8,
            );
            (Some(sb), true)
        } else {
            self.gl.disable_vertex_attrib_array(8);
            self.gl.disable_vertex_attrib_array(9);
            self.gl.vertex_attrib4f(9, 0.0, 0.0, 0.0, 0.0);
            (None, false)
        };
        self.gl.bind_buffer(WebGl2RenderingContext::ELEMENT_ARRAY_BUFFER, Some(&index_buffer));
        unsafe { self.gl.buffer_data_with_array_buffer_view(WebGl2RenderingContext::ELEMENT_ARRAY_BUFFER, &Uint32Array::view(indices), WebGl2RenderingContext::STATIC_DRAW); }
        self.gl.bind_vertex_array(None);

        let (prev_inst_buf, prev_inst_count) = if let Some(old) = self.resident_slots.remove(id) {
            self.gl.delete_buffer(Some(&old.position_buffer));
            self.gl.delete_buffer(Some(&old.color_buffer));
            self.gl.delete_buffer(Some(&old.uv_buffer));
            if let Some(sb) = old.skin_buffer.as_ref() {
                self.gl.delete_buffer(Some(sb));
            }
            self.gl.delete_buffer(Some(&old.index_buffer));
            self.gl.delete_vertex_array(Some(&old.vao));
            (old.instance_buffer, old.instance_count)
        } else { (None, 0) };
        self.resident_slots.insert(id.to_string(), WebGl2ResidentSlot {
            vao, position_buffer, color_buffer, uv_buffer, skin_buffer, skinned,
            joint_offset: joint_offset as i32,
            index_buffer,
            instance_buffer: prev_inst_buf, instance_count: prev_inst_count,
            draws, resident_bytes: bytes, _reservation: reservation,
        });
        Ok(bytes)
    }

    /// Updates per-slot WebGL2 instanced `mat4` buffer (`O(instances)`).
    pub(crate) fn set_resident_slot_instances(&mut self, slot_id: &str, matrices: &[[[f32; 4]; 4]]) -> Result<(), JsValue> {
        let Some(slot) = self.resident_slots.get_mut(slot_id.trim()) else {
            return Err(JsValue::from_str("webgl2_slot_not_found"));
        };
        if matrices.is_empty() {
            if let Some(buf) = slot.instance_buffer.take() { self.gl.delete_buffer(Some(&buf)); }
            slot.instance_count = 0;
            return Ok(());
        }
        let buf = match slot.instance_buffer.as_ref() {
            Some(b) => b.clone(),
            None => {
                let b = self.gl.create_buffer().ok_or_else(|| JsValue::from_str("webgl2_slot_inst_buf"))?;
                slot.instance_buffer = Some(b.clone());
                b
            }
        };
        self.gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, Some(&buf));
        unsafe {
            let flat: &[f32] = bytemuck::cast_slice(matrices);
            self.gl.buffer_data_with_array_buffer_view(WebGl2RenderingContext::ARRAY_BUFFER, &Float32Array::view(flat), WebGl2RenderingContext::DYNAMIC_DRAW);
        }
        self.gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, None);
        slot.instance_count = i32::try_from(matrices.len()).unwrap_or(i32::MAX);
        Ok(())
    }

    /// Physically deletes `slot_id`'s WebGL2 VAO and buffers and releases its VRAM reservation (`ENF-08`).
    pub(crate) fn remove_resident_slot(&mut self, slot_id: &str) -> u64 {
        let Some(old) = self.resident_slots.remove(slot_id.trim()) else { return 0; };
        self.gl.delete_buffer(Some(&old.position_buffer));
        self.gl.delete_buffer(Some(&old.color_buffer));
        self.gl.delete_buffer(Some(&old.uv_buffer));
        if let Some(sb) = old.skin_buffer.as_ref() {
            self.gl.delete_buffer(Some(sb));
        }
        self.gl.delete_buffer(Some(&old.index_buffer));
        if let Some(inst) = old.instance_buffer.as_ref() { self.gl.delete_buffer(Some(inst)); }
        self.gl.delete_vertex_array(Some(&old.vao));
        let freed = old.resident_bytes;
        drop(old);
        freed
    }

    pub(super) fn draw_resident_slots(&self, blend_pass: bool) {
        let palette_ready = self.bone_palette.is_some();
        for slot in self.resident_slots.values() {
            if !slot.draws.iter().any(|d| d.blend == blend_pass) { continue; }
            self.gl.bind_vertex_array(Some(&slot.vao));
            let use_skin = slot.skinned && palette_ready;
            if let Some(loc) = self.u_skinned.as_ref() {
                self.gl.uniform1i(Some(loc), i32::from(use_skin));
            }
            if let Some(loc) = self.u_joint_offset.as_ref() {
                self.gl.uniform1i(Some(loc), if use_skin { slot.joint_offset } else { 0 });
            }
            let instanced = slot.instance_count > 0 && slot.instance_buffer.is_some();
            if instanced {
                if let Some(loc) = self.u_instanced.as_ref() { self.gl.uniform1i(Some(loc), 1); }
                self.gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, slot.instance_buffer.as_ref());
                for col in 0..4u32 {
                    self.gl.enable_vertex_attrib_array(4 + col);
                    self.gl.vertex_attrib_divisor(4 + col, 1);
                    self.gl.vertex_attrib_pointer_with_i32(4 + col, 4, WebGl2RenderingContext::FLOAT, false, 64, (col as i32) * 16);
                }
            } else if let Some(loc) = self.u_instanced.as_ref() {
                self.gl.uniform1i(Some(loc), 0);
            }
            for draw in slot.draws.iter().filter(|d| d.blend == blend_pass) {
                self.bind_draw_material_state(draw);
                if instanced {
                    self.gl.draw_elements_instanced_with_i32(
                        WebGl2RenderingContext::TRIANGLES, draw.count, WebGl2RenderingContext::UNSIGNED_INT, draw.byte_offset, slot.instance_count,
                    );
                } else {
                    self.gl.draw_elements_with_i32(
                        WebGl2RenderingContext::TRIANGLES, draw.count, WebGl2RenderingContext::UNSIGNED_INT, draw.byte_offset,
                    );
                }
            }
            if instanced {
                for col in 0..4u32 {
                    self.gl.vertex_attrib_divisor(4 + col, 0);
                    self.gl.disable_vertex_attrib_array(4 + col);
                }
                self.gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, None);
            }
        }
        if let Some(loc) = self.u_skinned.as_ref() {
            self.gl.uniform1i(Some(loc), 0);
        }
    }
}

/// Compiles a shader.
pub(super) fn compile_shader(
    gl: &WebGl2RenderingContext,
    shader_type: u32,
    source: &str,
) -> Result<WebGlShader, JsValue> {
    let shader = gl
        .create_shader(shader_type)
        .ok_or_else(|| JsValue::from_str("webgl2_shader_allocation_failed"))?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    if gl
        .get_shader_parameter(&shader, WebGl2RenderingContext::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(shader)
    } else {
        Err(JsValue::from_str(
            &gl.get_shader_info_log(&shader)
                .unwrap_or_else(|| "webgl2_shader_compile_failed".to_string()),
        ))
    }
}

/// Links a program.
pub(super) fn link_program(
    gl: &WebGl2RenderingContext,
    vertex: &WebGlShader,
    fragment: &WebGlShader,
) -> Result<WebGlProgram, JsValue> {
    let program = gl
        .create_program()
        .ok_or_else(|| JsValue::from_str("webgl2_program_allocation_failed"))?;
    gl.attach_shader(&program, vertex);
    gl.attach_shader(&program, fragment);
    gl.link_program(&program);
    if gl
        .get_program_parameter(&program, WebGl2RenderingContext::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(program)
    } else {
        Err(JsValue::from_str(
            &gl.get_program_info_log(&program)
                .unwrap_or_else(|| "webgl2_program_link_failed".to_string()),
        ))
    }
}

/// Translates `ANATOMY_EMF_UNIFIED_WGSL` through `etalon_render::prism_webgl2::compile_all_entry_points`
/// and verifies live WebGL2 ES 3.00 shader compilation and program linking without leaking GL handles.
pub(super) fn validate_prism_webgl2_program(gl: &WebGl2RenderingContext) -> bool {
    let Ok((prism_vs, prism_fs, _tus)) =
        super::etalon_webgl2_substrate::validate_and_translate_anatomy_webgl2_es300()
    else {
        return false;
    };
    let vs_res = compile_shader(gl, WebGl2RenderingContext::VERTEX_SHADER, &prism_vs);
    let fs_res = compile_shader(gl, WebGl2RenderingContext::FRAGMENT_SHADER, &prism_fs);
    match (vs_res, fs_res) {
        (Ok(vs), Ok(fs)) => {
            let linked = link_program(gl, &vs, &fs);
            let ok = linked.is_ok();
            if let Ok(prog) = linked {
                gl.delete_program(Some(&prog));
            }
            gl.delete_shader(Some(&vs));
            gl.delete_shader(Some(&fs));
            ok
        }
        (v, f) => {
            if let Ok(vs) = v { gl.delete_shader(Some(&vs)); }
            if let Ok(fs) = f { gl.delete_shader(Some(&fs)); }
            false
        }
    }
}
