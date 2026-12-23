//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! WebGL2 (`#version 300 es`) content-addressed `<= 512px` RGBA8 texture residency and
//! hardware `drawElementsInstanced` per-instance `mat4` stream helpers for `AnatomyWebGl2`.

use std::collections::BTreeMap;
use std::ops::Range;

use js_sys::Float32Array;
use wasm_bindgen::JsValue;
use web_sys::{WebGl2RenderingContext, WebGlBuffer, WebGlTexture};

use crate::gpu_context::{global_vram_ledger, VramReservation, VramResourceClass};
use crate::render::instance_culling::{GpuInstanceRecord, MAX_GPU_MESH_INSTANCES};

const MAX_WEBGL2_INSTANCE_GROUPS: usize = 512;
const ACTIVE_INSTANCE_MIN_SCALE_SQ: f32 = 0.0101 * 0.0101;

pub(super) struct WebGl2ResidentTexture {
    pub texture: WebGlTexture,
    pub _width: u32,
    pub _height: u32,
    pub _reservation: VramReservation<'static>,
}

#[derive(Clone, Debug)]
pub(super) struct WebGl2InstanceGroup {
    pub indices: Range<u32>,
    pub source_count: u32,
    pub visible_offset: u32,
    pub visible_count: u32,
}

#[inline]
pub(super) fn instance_matrix_is_active(m: &[[f32; 4]; 4]) -> bool {
    let sx2 = m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2];
    let sy2 = m[1][0] * m[1][0] + m[1][1] * m[1][1] + m[1][2] * m[1][2];
    let sz2 = m[2][0] * m[2][0] + m[2][1] * m[2][1] + m[2][2] * m[2][2];
    let max_s2 = sx2.max(sy2).max(sz2);
    max_s2.is_finite() && max_s2 > ACTIVE_INSTANCE_MIN_SCALE_SQ
}

pub(super) fn upload_texture_rgba8(
    gl: &WebGl2RenderingContext,
    textures: &mut BTreeMap<[u8; 32], WebGl2ResidentTexture>,
    digest: [u8; 32],
    width: u32,
    height: u32,
    rgba8: &[u8],
) -> Result<(), JsValue> {
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return Err(JsValue::from_str("webgl2_texture_dimensions_invalid"));
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|p| p.checked_mul(4))
        .ok_or_else(|| JsValue::from_str("webgl2_texture_size_overflow"))?;
    if rgba8.len() != expected {
        return Err(JsValue::from_str("webgl2_texture_rgba8_length_mismatch"));
    }
    let vram_bytes = ((expected as u64) * 4) / 3;
    let reservation = global_vram_ledger()
        .try_reserve_graphics(VramResourceClass::TextureResidency, vram_bytes)
        .map_err(|_| JsValue::from_str("webgl2_texture_vram_budget_exceeded"))?;

    let _ = gl.get_error();
    let tex = gl
        .create_texture()
        .ok_or_else(|| JsValue::from_str("webgl2_texture_allocation_failed"))?;
    gl.bind_texture(WebGl2RenderingContext::TEXTURE_2D, Some(&tex));
    gl.pixel_storei(WebGl2RenderingContext::UNPACK_ALIGNMENT, 1);
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        WebGl2RenderingContext::TEXTURE_2D,
        0,
        WebGl2RenderingContext::RGBA8 as i32,
        width as i32,
        height as i32,
        0,
        WebGl2RenderingContext::RGBA,
        WebGl2RenderingContext::UNSIGNED_BYTE,
        Some(rgba8),
    )?;
    gl.generate_mipmap(WebGl2RenderingContext::TEXTURE_2D);
    gl.tex_parameteri(
        WebGl2RenderingContext::TEXTURE_2D,
        WebGl2RenderingContext::TEXTURE_MIN_FILTER,
        WebGl2RenderingContext::LINEAR_MIPMAP_LINEAR as i32,
    );
    gl.tex_parameteri(
        WebGl2RenderingContext::TEXTURE_2D,
        WebGl2RenderingContext::TEXTURE_MAG_FILTER,
        WebGl2RenderingContext::LINEAR as i32,
    );
    gl.tex_parameteri(
        WebGl2RenderingContext::TEXTURE_2D,
        WebGl2RenderingContext::TEXTURE_WRAP_S,
        WebGl2RenderingContext::REPEAT as i32,
    );
    gl.tex_parameteri(
        WebGl2RenderingContext::TEXTURE_2D,
        WebGl2RenderingContext::TEXTURE_WRAP_T,
        WebGl2RenderingContext::REPEAT as i32,
    );
    gl.bind_texture(WebGl2RenderingContext::TEXTURE_2D, None);

    if gl.get_error() != WebGl2RenderingContext::NO_ERROR {
        gl.delete_texture(Some(&tex));
        return Err(JsValue::from_str("webgl2_texture_upload_gl_error"));
    }

    if let Some(old) = textures.insert(
        digest,
        WebGl2ResidentTexture {
            texture: tex,
            _width: width,
            _height: height,
            _reservation: reservation,
        },
    ) {
        gl.delete_texture(Some(&old.texture));
    }
    Ok(())
}

pub(super) fn evict_texture(
    gl: &WebGl2RenderingContext,
    textures: &mut BTreeMap<[u8; 32], WebGl2ResidentTexture>,
    digest: &[u8; 32],
) -> bool {
    if let Some(old) = textures.remove(digest) {
        gl.delete_texture(Some(&old.texture));
        true
    } else {
        false
    }
}

pub(super) fn compile_and_upload_instance_groups(
    gl: &WebGl2RenderingContext,
    instance_buffer: &WebGlBuffer,
    mesh_index_count: u32,
    descriptors: &[u32],
    packed_records: &[u8],
) -> Result<(Vec<WebGl2InstanceGroup>, u32, u32), String> {
    if mesh_index_count == 0 {
        return Err("instance groups require an admitted mesh".into());
    }
    let stride = std::mem::size_of::<GpuInstanceRecord>();
    if packed_records.len() % stride != 0 {
        return Err("invalid native instance record byte length".into());
    }
    let record_count = packed_records.len() / stride;
    if record_count == 0 || record_count > 10_000 || record_count > MAX_GPU_MESH_INSTANCES {
        return Err("native prototype record count outside 1..=10000".into());
    }
    if descriptors.is_empty()
        || descriptors.len() % 4 != 0
        || descriptors.len() / 4 > MAX_WEBGL2_INSTANCE_GROUPS
    {
        return Err("instance groups require 1..512 four-word descriptors".into());
    }
    #[cfg(feature = "gpu-runtime")]
    etalon_render::instance_stream::validate_dirty_ranges_packed(
        packed_records,
        &[etalon_render::instance_stream::DirtyInstanceRange::new(
            0,
            record_count as u32,
        )],
    )
    .map_err(|e| format!("invalid prototype instance: {e:?}"))?;

    let records: Vec<GpuInstanceRecord> = packed_records
        .chunks_exact(stride)
        .map(bytemuck::pod_read_unaligned)
        .collect();
    #[cfg(not(feature = "gpu-runtime"))]
    if records.iter().any(|r| {
        r.world_from_local.iter().flatten().any(|v| !v.is_finite())
            || r.normal_from_local.iter().flatten().any(|v| !v.is_finite())
            || !r.orientation_sign.is_finite()
    }) {
        return Err("invalid prototype instance: non-finite matrix element".into());
    }

    let mut groups = Vec::with_capacity(descriptors.len() / 4);
    let mut visible_matrices: Vec<[[f32; 4]; 4]> = Vec::with_capacity(record_count);
    let (mut next_index, mut next_instance) = (0u32, 0u32);

    for words in descriptors.chunks_exact(4) {
        let [first_index, index_count, first_instance, count] =
            [words[0], words[1], words[2], words[3]];
        let end_index = first_index
            .checked_add(index_count)
            .ok_or("group index overflow")?;
        let end_instance = first_instance
            .checked_add(count)
            .ok_or("group instance overflow")?;
        if first_index != next_index
            || first_instance != next_instance
            || index_count == 0
            || index_count % 3 != 0
            || count == 0
            || end_index > mesh_index_count
            || end_instance as usize > record_count
        {
            return Err("instance groups must partition triangles and records exactly once".into());
        }
        let visible_offset = visible_matrices.len() as u32;
        for rec in &records[first_instance as usize..end_instance as usize] {
            if instance_matrix_is_active(&rec.world_from_local) {
                visible_matrices.push(rec.world_from_local);
            }
        }
        let visible_count = (visible_matrices.len() as u32) - visible_offset;
        groups.push(WebGl2InstanceGroup {
            indices: first_index..end_index,
            source_count: count,
            visible_offset,
            visible_count,
        });
        next_index = end_index;
        next_instance = end_instance;
    }
    if next_index != mesh_index_count || next_instance as usize != record_count {
        return Err("instance group partition leaves unowned geometry or records".into());
    }

    let _ = gl.get_error();
    gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, Some(instance_buffer));
    if visible_matrices.is_empty() {
        gl.buffer_data_with_i32(
            WebGl2RenderingContext::ARRAY_BUFFER,
            64,
            WebGl2RenderingContext::DYNAMIC_DRAW,
        );
    } else {
        unsafe {
            let floats: &[f32] = bytemuck::cast_slice(&visible_matrices);
            let view = Float32Array::view(floats);
            gl.buffer_data_with_array_buffer_view(
                WebGl2RenderingContext::ARRAY_BUFFER,
                &view,
                WebGl2RenderingContext::DYNAMIC_DRAW,
            );
        }
    }
    gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, None);
    if gl.get_error() != WebGl2RenderingContext::NO_ERROR {
        return Err("webgl2_instance_buffer_upload_failed".into());
    }

    Ok((groups, record_count as u32, visible_matrices.len() as u32))
}
