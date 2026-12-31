// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Mesh upload, RGBA8 texture residency, and hardware-instanced group helpers for `AnatomyWebGl2`.

use js_sys::{Float32Array, Uint32Array};
use wasm_bindgen::JsValue;
use web_sys::WebGl2RenderingContext;
use crate::container_10d::{MaterialRecord, SubmeshRange};
use crate::gpu_context::{global_vram_ledger, VramResourceClass};
use crate::render::mesh_surface_frames::vertex_normals_from_indices_into;
use super::webgl2::{AnatomyWebGl2, MeshDraw};
use super::webgl2_instancing_textures::{
    compile_and_upload_instance_groups, evict_texture as evict_webgl2_texture,
    update_instance_slice as update_webgl2_instance_slice,
    upload_texture_rgba8 as upload_webgl2_texture_rgba8,
};

impl AnatomyWebGl2 {
    /// Uploads mesh vertex/index buffers to the GL context.
    pub fn upload_mesh(
        &mut self,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        indices: &[u32],
    ) -> Result<(), JsValue> {
        self.upload_mesh_buffers(positions, colors, indices, None, None, Vec::new())
    }

    /// Install the authored frames and material ranges of an admitted native mesh.
    pub(crate) fn upload_native_mesh(
        &mut self,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        indices: &[u32],
        normals: Option<&[[f32; 3]]>,
        materials: &[MaterialRecord],
        ranges: &[SubmeshRange],
    ) -> Result<(), JsValue> {
        self.upload_native_mesh_with_uv0(
            positions, colors, indices, normals, None, materials, ranges,
        )
    }

    /// Install the authored frames, UV0 coordinates, and material ranges of an admitted native mesh.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn upload_native_mesh_with_uv0(
        &mut self,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        indices: &[u32],
        normals: Option<&[[f32; 3]]>,
        uv0: Option<&[[f32; 2]]>,
        materials: &[MaterialRecord],
        ranges: &[SubmeshRange],
    ) -> Result<(), JsValue> {
        let generated;
        let normals = match normals {
            Some(stream) if stream.len() == positions.len() => stream,
            Some(_) => return Err(JsValue::from_str("webgl2_native_normal_count")),
            None => {
                generated = {
                    let mut stream = vec![[0.0; 3]; positions.len()];
                    vertex_normals_from_indices_into(positions, indices, &mut stream)
                        .map_err(|_| JsValue::from_str("webgl2_native_normal_generation"))?;
                    stream
                };
                &generated
            }
        };
        if let Some(uvs) = uv0 {
            if uvs.len() != positions.len() {
                return Err(JsValue::from_str("webgl2_native_uv0_count"));
            }
        }
        let mut draws = Vec::with_capacity(ranges.len().max(1));
        if ranges.is_empty() {
            let fallback = MaterialRecord::legacy_default();
            let material = materials.first().unwrap_or(&fallback);
            let count = i32::try_from(indices.len())
                .map_err(|_| JsValue::from_str("webgl2_index_count"))?;
            draws.push(MeshDraw::new(0, 0, count, material));
        }
        for range in ranges {
            let material = materials
                .iter()
                .find(|m| m.id == range.material_id)
                .ok_or_else(|| JsValue::from_str("webgl2_native_material_missing"))?;
            let offset = i32::try_from(u64::from(range.first_index) * 4)
                .map_err(|_| JsValue::from_str("webgl2_index_offset"))?;
            let count = i32::try_from(range.index_count)
                .map_err(|_| JsValue::from_str("webgl2_index_count"))?;
            draws.push(MeshDraw::new(range.first_index, offset, count, material));
        }
        self.upload_mesh_buffers(positions, colors, indices, Some(normals), uv0, draws)
    }

    fn upload_mesh_buffers(
        &mut self,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        indices: &[u32],
        normals: Option<&[[f32; 3]]>,
        uv0: Option<&[[f32; 2]]>,
        draws: Vec<MeshDraw>,
    ) -> Result<(), JsValue> {
        if positions.is_empty() || indices.is_empty() || positions.len() != colors.len() {
            return Err(JsValue::from_str("webgl2_body_mesh_empty_or_mismatched"));
        }
        let index_count = i32::try_from(indices.len())
            .map_err(|_| JsValue::from_str("webgl2_body_index_count_exceeds_i32"))?;
        let position_bytes = i32::try_from(std::mem::size_of_val(positions))
            .map_err(|_| JsValue::from_str("webgl2_position_buffer_exceeds_i32"))?;
        let frame_bytes = position_bytes
            .checked_mul(if normals.is_some() { 2 } else { 1 })
            .ok_or_else(|| JsValue::from_str("webgl2_frame_buffer_exceeds_i32"))?;
        let uv_bytes = uv0.map_or(0usize, std::mem::size_of_val);
        let bytes = (frame_bytes as usize)
            .checked_add(std::mem::size_of_val(colors))
            .and_then(|n| n.checked_add(uv_bytes))
            .and_then(|n| n.checked_add(indices.len().checked_mul(std::mem::size_of::<u32>())?))
            .ok_or_else(|| JsValue::from_str("webgl2_body_mesh_size_overflow"))?;
        let bytes = u64::try_from(bytes)
            .map_err(|_| JsValue::from_str("webgl2_body_mesh_size_exceeds_u64"))?;
        let reservation = global_vram_ledger()
            .try_reserve_graphics(VramResourceClass::Geometry, bytes)
            .map_err(|_| JsValue::from_str("webgl2_geometry_budget_exceeded"))?;

        let _ = self.gl.get_error();
        let vao = self
            .gl
            .create_vertex_array()
            .ok_or_else(|| JsValue::from_str("webgl2_vertex_array_allocation_failed"))?;
        let Some(position_buffer) = self.gl.create_buffer() else {
            self.gl.delete_vertex_array(Some(&vao));
            return Err(JsValue::from_str("webgl2_position_buffer_allocation_failed"));
        };
        let Some(color_buffer) = self.gl.create_buffer() else {
            self.gl.delete_buffer(Some(&position_buffer));
            self.gl.delete_vertex_array(Some(&vao));
            return Err(JsValue::from_str("webgl2_color_buffer_allocation_failed"));
        };
        let Some(uv_buffer) = self.gl.create_buffer() else {
            self.gl.delete_buffer(Some(&position_buffer));
            self.gl.delete_buffer(Some(&color_buffer));
            self.gl.delete_vertex_array(Some(&vao));
            return Err(JsValue::from_str("webgl2_uv_buffer_allocation_failed"));
        };
        let Some(index_buffer) = self.gl.create_buffer() else {
            self.gl.delete_buffer(Some(&position_buffer));
            self.gl.delete_buffer(Some(&color_buffer));
            self.gl.delete_buffer(Some(&uv_buffer));
            self.gl.delete_vertex_array(Some(&vao));
            return Err(JsValue::from_str("webgl2_index_buffer_allocation_failed"));
        };

        self.gl.bind_vertex_array(Some(&vao));
        self.gl
            .bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, Some(&position_buffer));
        unsafe {
            self.gl.buffer_data_with_i32(
                WebGl2RenderingContext::ARRAY_BUFFER,
                frame_bytes,
                WebGl2RenderingContext::STATIC_DRAW,
            );
            self.gl.buffer_sub_data_with_i32_and_array_buffer_view(
                WebGl2RenderingContext::ARRAY_BUFFER,
                0,
                &Float32Array::view(bytemuck::cast_slice(positions)),
            );
            if let Some(normals) = normals {
                self.gl.buffer_sub_data_with_i32_and_array_buffer_view(
                    WebGl2RenderingContext::ARRAY_BUFFER,
                    position_bytes,
                    &Float32Array::view(bytemuck::cast_slice(normals)),
                );
                self.gl.enable_vertex_attrib_array(2);
                self.gl.vertex_attrib_pointer_with_i32(
                    2,
                    3,
                    WebGl2RenderingContext::FLOAT,
                    false,
                    0,
                    position_bytes,
                );
            } else {
                self.gl.disable_vertex_attrib_array(2);
            }
        }
        self.gl.enable_vertex_attrib_array(0);
        self.gl
            .vertex_attrib_pointer_with_i32(0, 3, WebGl2RenderingContext::FLOAT, false, 0, 0);

        self.gl
            .bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, Some(&color_buffer));
        unsafe {
            let values = Float32Array::view(bytemuck::cast_slice(colors));
            self.gl.buffer_data_with_array_buffer_view(
                WebGl2RenderingContext::ARRAY_BUFFER,
                &values,
                WebGl2RenderingContext::STATIC_DRAW,
            );
        }
        self.gl.enable_vertex_attrib_array(1);
        self.gl
            .vertex_attrib_pointer_with_i32(1, 4, WebGl2RenderingContext::FLOAT, false, 0, 0);

        self.gl
            .bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, Some(&uv_buffer));
        if let Some(uvs) = uv0 {
            unsafe {
                let values = Float32Array::view(bytemuck::cast_slice(uvs));
                self.gl.buffer_data_with_array_buffer_view(
                    WebGl2RenderingContext::ARRAY_BUFFER,
                    &values,
                    WebGl2RenderingContext::STATIC_DRAW,
                );
            }
            self.gl.enable_vertex_attrib_array(3);
            self.gl
                .vertex_attrib_pointer_with_i32(3, 2, WebGl2RenderingContext::FLOAT, false, 0, 0);
        } else {
            self.gl
                .buffer_data_with_i32(WebGl2RenderingContext::ARRAY_BUFFER, 0, WebGl2RenderingContext::STATIC_DRAW);
            self.gl.disable_vertex_attrib_array(3);
            self.gl.vertex_attrib2f(3, 0.0, 0.0);
        }

        self.gl.bind_buffer(
            WebGl2RenderingContext::ELEMENT_ARRAY_BUFFER,
            Some(&index_buffer),
        );
        unsafe {
            let values = Uint32Array::view(indices);
            self.gl.buffer_data_with_array_buffer_view(
                WebGl2RenderingContext::ELEMENT_ARRAY_BUFFER,
                &values,
                WebGl2RenderingContext::STATIC_DRAW,
            );
        }
        self.gl.bind_vertex_array(None);
        let gl_error = self.gl.get_error();
        if gl_error != WebGl2RenderingContext::NO_ERROR {
            self.gl.delete_buffer(Some(&position_buffer));
            self.gl.delete_buffer(Some(&color_buffer));
            self.gl.delete_buffer(Some(&uv_buffer));
            self.gl.delete_buffer(Some(&index_buffer));
            self.gl.delete_vertex_array(Some(&vao));
            return Err(JsValue::from_str("webgl2_mesh_upload_failed"));
        }

        self.gl.delete_buffer(Some(&self.position_buffer));
        self.gl.delete_buffer(Some(&self.color_buffer));
        self.gl.delete_buffer(Some(&self.uv_buffer));
        self.gl.delete_buffer(Some(&self.index_buffer));
        self.gl.delete_vertex_array(Some(&self.vao));
        self.vao = vao;
        self.position_buffer = position_buffer;
        self.color_buffer = color_buffer;
        self.uv_buffer = uv_buffer;
        self.index_buffer = index_buffer;
        self.index_count = index_count;
        self.vertex_count = positions.len();
        self.mesh_reservation = Some(reservation);
        self.mesh_draws = draws;
        self.instance_groups.clear();
        self.instance_source_records.clear();
        self.instance_source_count = 0;
        self.instance_visible_count = 0;
        self.frame_count = 0;
        Ok(())
    }

    /// Clear any uploaded mesh buffers (e.g., when a cutaway plane clips all geometry).
    pub fn clear_mesh(&mut self) {
        if self.mesh_reservation.is_some() {
            self.gl.bind_vertex_array(Some(&self.vao));
            for (target, buffer) in [
                (WebGl2RenderingContext::ARRAY_BUFFER, &self.position_buffer),
                (WebGl2RenderingContext::ARRAY_BUFFER, &self.color_buffer),
                (WebGl2RenderingContext::ARRAY_BUFFER, &self.uv_buffer),
                (WebGl2RenderingContext::ELEMENT_ARRAY_BUFFER, &self.index_buffer),
            ] {
                self.gl.bind_buffer(target, Some(buffer));
                self.gl.buffer_data_with_i32(target, 0, WebGl2RenderingContext::STATIC_DRAW);
            }
            self.gl.bind_vertex_array(None);
            self.gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, None);
        }
        self.index_count = 0;
        self.vertex_count = 0;
        self.mesh_reservation = None;
        self.mesh_draws.clear();
        self.instance_groups.clear();
        self.instance_source_records.clear();
        self.instance_source_count = 0;
        self.instance_visible_count = 0;
        self.frame_count = 0;
    }

    /// Returns `true` if `digest` is already uploaded as a WebGL2 `sampler2D`.
    pub fn has_texture(&self, digest: &[u8; 32]) -> bool {
        self.resident_textures.contains_key(digest)
    }

    /// Uploads a downsampled (`<= 512px`) RGBA8 texture into `AnatomyWebGl2`.
    pub fn upload_texture_rgba8(
        &mut self,
        digest: [u8; 32],
        width: u32,
        height: u32,
        rgba8: &[u8],
    ) -> Result<(), JsValue> {
        upload_webgl2_texture_rgba8(
            &self.gl,
            &mut self.resident_textures,
            digest,
            width,
            height,
            rgba8,
        )
    }

    /// Evicts a WebGL2 texture by SHA-256 digest and releases its VRAM reservation.
    pub fn evict_texture(&mut self, digest: &[u8; 32]) -> bool {
        evict_webgl2_texture(&self.gl, &mut self.resident_textures, digest)
    }

    /// Installs hardware-instanced prototype groups (`drawElementsInstanced` + divisor=1 `mat4` VBO).
    pub fn set_mesh_instance_groups_packed(
        &mut self,
        descriptors: &[u32],
        packed_records: &[u8],
    ) -> Result<(), String> {
        let mesh_indices = u32::try_from(self.index_count.max(0)).unwrap_or(0);
        let (groups, source_records, source_count, visible_count) = compile_and_upload_instance_groups(
            &self.gl,
            &self.instance_buffer,
            mesh_indices,
            descriptors,
            packed_records,
        )?;
        self.instance_groups = groups;
        self.instance_source_records = source_records;
        self.instance_source_count = source_count;
        self.instance_visible_count = visible_count;
        Ok(())
    }

    /// Updates sub-slice `[first_instance .. first_instance + count]` of the resident WebGL2
    /// instance buffer without re-uploading static instances across WASM FFI.
    pub fn update_mesh_instance_slice(
        &mut self,
        first_instance: u32,
        packed_records: &[u8],
    ) -> Result<(), String> {
        let visible_count = update_webgl2_instance_slice(
            &self.gl,
            &self.instance_buffer,
            &mut self.instance_groups,
            &mut self.instance_source_records,
            first_instance,
            packed_records,
        )?;
        self.instance_visible_count = visible_count;
        Ok(())
    }

    /// Returns `(prototype_groups, source_instances, visible_instances, expanded_triangles)`.
    pub fn mesh_instance_group_counts(&self) -> (u32, u32, u32, u64) {
        if self.instance_groups.is_empty() {
            let tris = (self.index_count.max(0) as u64) / 3;
            let inst = u32::from(self.index_count > 0);
            return (0, inst, inst, tris);
        }
        let triangles: u64 = self
            .instance_groups
            .iter()
            .map(|g| u64::from((g.indices.end - g.indices.start) / 3) * u64::from(g.source_count))
            .sum();
        (
            self.instance_groups.len() as u32,
            self.instance_source_count,
            self.instance_visible_count,
            triangles,
        )
    }

    /// Returns `true` if the triangle index range has at least one active (`scale > 0.0105`) instance.
    pub fn has_active_instances_for_index_range(&self, indices: std::ops::Range<u32>) -> bool {
        if self.instance_groups.is_empty() {
            return true;
        }
        self.instance_groups.iter().any(|g| {
            g.indices.start < indices.end && g.indices.end > indices.start && g.visible_count > 0
        })
    }

}
