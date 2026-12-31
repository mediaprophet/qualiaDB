// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

#![cfg_attr(all(not(target_arch = "wasm32"), not(test)), allow(dead_code))]

//! WebGL2 `SKL2` GPU `RGBA32F` bone palette texture (`256 x 64` texels = `4,096` 4×4 matrices).
//!
//! Each joint `j in 0..4096` occupies 4 contiguous RGBA32F texels (`c0, c1, c2, c3` columns of
//! its column-major `mat4`) on row `y = j >> 6` at `x = ((j & 63) << 2) + 0..3`. WebGL2 ES 3.00
//! samples these exact texels via `texelFetch(u_bone_palette_tex, ivec2(x + col, y), 0)` with
//! `NEAREST` filtering (no `OES_texture_float_linear` required) so `SKL2` meshes deform 100% on
//! GPU with zero CPU vertex re-upload fallback.

use crate::render::skeletal::Motor;

/// Width of the WebGL2 `RGBA32F` bone palette texture in texels (64 `mat4`s per row).
pub const WEBGL2_BONE_PALETTE_TEX_WIDTH: u32 = 256;
/// Height of the WebGL2 `RGBA32F` bone palette texture in rows (`64 * 64 = 4,096` `mat4`s).
pub const WEBGL2_BONE_PALETTE_TEX_HEIGHT: u32 = 64;
/// Maximum 4×4 bone matrices stored in the `256 x 64` `RGBA32F` palette texture.
pub const WEBGL2_BONE_PALETTE_MAX_JOINTS: usize =
    (WEBGL2_BONE_PALETTE_TEX_WIDTH as usize * WEBGL2_BONE_PALETTE_TEX_HEIGHT as usize) / 4;

const JOINTS_PER_ROW: usize = (WEBGL2_BONE_PALETTE_TEX_WIDTH as usize) / 4;

/// Identity 4×4 column-major matrix.
#[inline]
pub const fn mat4_identity() -> [[f32; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Maps `joint_index` (`0..4096`) to its starting `(x, y)` texel in the `256 x 64` `RGBA32F`
/// bone palette texture. Columns `0..4` live at `(x + col, y)`.
#[inline]
pub const fn bone_matrix_texel_origin(joint_index: u32) -> [u32; 2] {
    let clamped = if joint_index < WEBGL2_BONE_PALETTE_MAX_JOINTS as u32 {
        joint_index
    } else {
        (WEBGL2_BONE_PALETTE_MAX_JOINTS as u32) - 1
    };
    [(clamped & 63) << 2, clamped >> 6]
}

/// Converts a PGA `f64` `Motor` into an exact column-major `[[f32; 4]; 4]` skinning matrix.
#[inline]
pub fn skin_motor_to_mat4_col(motor: &Motor) -> [[f32; 4]; 4] {
    let finite = motor.r_w.is_finite()
        && motor.r_x.is_finite()
        && motor.r_y.is_finite()
        && motor.r_z.is_finite()
        && motor.d_w.is_finite()
        && motor.d_x.is_finite()
        && motor.d_y.is_finite()
        && motor.d_z.is_finite();
    if !finite {
        return mat4_identity();
    }
    let m = motor.normalize();
    let t = m.transform_point([0.0, 0.0, 0.0]);
    let cx = m.transform_point([1.0, 0.0, 0.0]);
    let cy = m.transform_point([0.0, 1.0, 0.0]);
    let cz = m.transform_point([0.0, 0.0, 1.0]);
    [
        [
            (cx[0] - t[0]) as f32,
            (cx[1] - t[1]) as f32,
            (cx[2] - t[2]) as f32,
            0.0,
        ],
        [
            (cy[0] - t[0]) as f32,
            (cy[1] - t[1]) as f32,
            (cy[2] - t[2]) as f32,
            0.0,
        ],
        [
            (cz[0] - t[0]) as f32,
            (cz[1] - t[1]) as f32,
            (cz[2] - t[2]) as f32,
            0.0,
        ],
        [t[0] as f32, t[1] as f32, t[2] as f32, 1.0],
    ]
}

/// Packs a slice of `Motor`s into a contiguous `256 x 64` `RGBA32F` texel buffer (`16,384` `vec4`s).
pub fn pack_bone_matrices_rgba32f(motors: &[Motor]) -> Result<Vec<[f32; 4]>, String> {
    if motors.len() > WEBGL2_BONE_PALETTE_MAX_JOINTS {
        return Err(format!(
            "cannot pack {} joints into {}x{} RGBA32F bone palette (max {})",
            motors.len(),
            WEBGL2_BONE_PALETTE_TEX_WIDTH,
            WEBGL2_BONE_PALETTE_TEX_HEIGHT,
            WEBGL2_BONE_PALETTE_MAX_JOINTS
        ));
    }
    let total_texels =
        (WEBGL2_BONE_PALETTE_TEX_WIDTH as usize) * (WEBGL2_BONE_PALETTE_TEX_HEIGHT as usize);
    let mut texels = vec![[0.0_f32; 4]; total_texels];
    for j in 0..WEBGL2_BONE_PALETTE_MAX_JOINTS {
        let mat = motors
            .get(j)
            .map(skin_motor_to_mat4_col)
            .unwrap_or_else(mat4_identity);
        let [x, y] = bone_matrix_texel_origin(j as u32);
        let base = (y * WEBGL2_BONE_PALETTE_TEX_WIDTH + x) as usize;
        texels[base] = mat[0];
        texels[base + 1] = mat[1];
        texels[base + 2] = mat[2];
        texels[base + 3] = mat[3];
    }
    Ok(texels)
}

#[cfg(target_arch = "wasm32")]
pub(super) struct WebGl2BonePalette {
    texture: web_sys::WebGlTexture,
    matrices_cpu: Vec<[[f32; 4]; 4]>,
    active_joint_count: usize,
    palette_uploads: u64,
    dirty: bool,
    dirty_min_row: u32,
    dirty_max_row: u32,
    _reservation: crate::gpu_context::VramReservation<'static>,
}

#[cfg(target_arch = "wasm32")]
impl WebGl2BonePalette {
    pub(super) fn try_new(gl: &web_sys::WebGl2RenderingContext) -> Result<Self, wasm_bindgen::JsValue> {
        use crate::gpu_context::{global_vram_ledger, VramResourceClass};
        use js_sys::Float32Array;
        use web_sys::WebGl2RenderingContext as Gl;

        let byte_len = (WEBGL2_BONE_PALETTE_TEX_WIDTH as u64)
            * (WEBGL2_BONE_PALETTE_TEX_HEIGHT as u64)
            * 16;
        let reservation = global_vram_ledger()
            .try_reserve_graphics(VramResourceClass::TextureResidency, byte_len)
            .map_err(|_| wasm_bindgen::JsValue::from_str("webgl2_bone_palette_vram_exceeded"))?;

        let matrices_cpu = vec![mat4_identity(); WEBGL2_BONE_PALETTE_MAX_JOINTS];
        let _ = gl.get_error();
        let texture = gl
            .create_texture()
            .ok_or_else(|| wasm_bindgen::JsValue::from_str("webgl2_bone_palette_tex_alloc"))?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        gl.pixel_storei(Gl::UNPACK_ALIGNMENT, 1);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::NEAREST as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::NEAREST as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
        unsafe {
            let floats: &[f32] = bytemuck::cast_slice(&matrices_cpu);
            let view = Float32Array::view(floats);
            gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
                Gl::TEXTURE_2D,
                0,
                Gl::RGBA32F as i32,
                WEBGL2_BONE_PALETTE_TEX_WIDTH as i32,
                WEBGL2_BONE_PALETTE_TEX_HEIGHT as i32,
                0,
                Gl::RGBA,
                Gl::FLOAT,
                Some(&view),
            )?;
        }
        gl.bind_texture(Gl::TEXTURE_2D, None);
        if gl.get_error() != Gl::NO_ERROR {
            gl.delete_texture(Some(&texture));
            return Err(wasm_bindgen::JsValue::from_str(
                "webgl2_bone_palette_rgba32f_upload_failed",
            ));
        }

        Ok(Self {
            texture,
            matrices_cpu,
            active_joint_count: 0,
            palette_uploads: 0,
            dirty: false,
            dirty_min_row: WEBGL2_BONE_PALETTE_TEX_HEIGHT,
            dirty_max_row: 0,
            _reservation: reservation,
        })
    }

    pub(super) fn stage_motors_f64(
        &mut self,
        joint_offset: usize,
        total_scene_joints: usize,
        skin_motors: &[Motor],
    ) -> bool {
        if skin_motors.is_empty() || joint_offset >= WEBGL2_BONE_PALETTE_MAX_JOINTS {
            return false;
        }
        let end = joint_offset
            .saturating_add(skin_motors.len())
            .min(WEBGL2_BONE_PALETTE_MAX_JOINTS);
        for (dst, motor) in self.matrices_cpu[joint_offset..end]
            .iter_mut()
            .zip(skin_motors.iter())
        {
            *dst = skin_motor_to_mat4_col(motor);
        }
        let start_row = (joint_offset / JOINTS_PER_ROW) as u32;
        let end_row = ((end - 1) / JOINTS_PER_ROW) as u32;
        self.dirty_min_row = self.dirty_min_row.min(start_row);
        self.dirty_max_row = self.dirty_max_row.max(end_row);
        self.dirty = true;
        self.active_joint_count = self
            .active_joint_count
            .max(total_scene_joints.max(end))
            .min(WEBGL2_BONE_PALETTE_MAX_JOINTS);
        true
    }

    pub(super) fn flush(&mut self, gl: &web_sys::WebGl2RenderingContext) -> bool {
        use js_sys::Float32Array;
        use web_sys::WebGl2RenderingContext as Gl;

        if !self.dirty || self.dirty_min_row > self.dirty_max_row {
            return false;
        }
        let y0 = self.dirty_min_row.min(WEBGL2_BONE_PALETTE_TEX_HEIGHT - 1);
        let y1 = self.dirty_max_row.min(WEBGL2_BONE_PALETTE_TEX_HEIGHT - 1);
        let row_count = (y1 - y0) + 1;
        let start_joint = (y0 as usize) * JOINTS_PER_ROW;
        let end_joint = ((y1 as usize) + 1) * JOINTS_PER_ROW;

        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.texture));
        gl.pixel_storei(Gl::UNPACK_ALIGNMENT, 1);
        let ok = unsafe {
            let floats: &[f32] = bytemuck::cast_slice(&self.matrices_cpu[start_joint..end_joint]);
            let view = Float32Array::view(floats);
            gl.tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_array_buffer_view(
                Gl::TEXTURE_2D,
                0,
                0,
                y0 as i32,
                WEBGL2_BONE_PALETTE_TEX_WIDTH as i32,
                row_count as i32,
                Gl::RGBA,
                Gl::FLOAT,
                Some(&view),
            )
            .is_ok()
        };
        gl.bind_texture(Gl::TEXTURE_2D, None);
        if ok {
            self.palette_uploads = self.palette_uploads.saturating_add(1);
            self.dirty = false;
            self.dirty_min_row = WEBGL2_BONE_PALETTE_TEX_HEIGHT;
            self.dirty_max_row = 0;
        }
        ok
    }

    pub(super) fn bind(&self, gl: &web_sys::WebGl2RenderingContext, texture_unit: u32) {
        gl.active_texture(texture_unit);
        gl.bind_texture(web_sys::WebGl2RenderingContext::TEXTURE_2D, Some(&self.texture));
    }

    pub(super) fn telemetry(&self) -> (bool, [u32; 2], usize, u64) {
        let active = self.palette_uploads > 0 && self.active_joint_count > 0;
        (
            active,
            [WEBGL2_BONE_PALETTE_TEX_WIDTH, WEBGL2_BONE_PALETTE_TEX_HEIGHT],
            self.active_joint_count,
            self.palette_uploads,
        )
    }

    pub(super) fn clear(&mut self) {
        self.matrices_cpu.fill(mat4_identity());
        self.active_joint_count = 0;
        self.dirty = true;
        self.dirty_min_row = 0;
        self.dirty_max_row = WEBGL2_BONE_PALETTE_TEX_HEIGHT - 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bone_palette_texel_coords_cover_4096_4x4_matrices_without_overlap() {
        assert_eq!(WEBGL2_BONE_PALETTE_MAX_JOINTS, 4_096);
        assert_eq!(bone_matrix_texel_origin(0), [0, 0]);
        assert_eq!(bone_matrix_texel_origin(63), [252, 0]);
        assert_eq!(bone_matrix_texel_origin(64), [0, 1]);
        assert_eq!(bone_matrix_texel_origin(2_047), [252, 31]);
        assert_eq!(bone_matrix_texel_origin(4_095), [252, 63]);

        let mut seen = std::collections::HashSet::with_capacity(4_096 * 4);
        for j in 0..4_096u32 {
            let [x, y] = bone_matrix_texel_origin(j);
            assert!(x + 3 < WEBGL2_BONE_PALETTE_TEX_WIDTH && y < WEBGL2_BONE_PALETTE_TEX_HEIGHT);
            for col in 0..4u32 {
                assert!(seen.insert((x + col, y)), "overlap at joint {j} col {col}");
            }
        }
        assert_eq!(seen.len(), 256 * 64);

        let motors = vec![Motor::identity(); 4_096];
        let packed = pack_bone_matrices_rgba32f(&motors).expect("4096 joints fit in 256x64");
        assert_eq!(packed.len(), 256 * 64);
        let last = (63 * 256 + 252) as usize;
        assert_eq!(packed[last], [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(packed[last + 3], [0.0, 0.0, 0.0, 1.0]);
        assert!(pack_bone_matrices_rgba32f(&vec![Motor::identity(); 4_097]).is_err());
    }

    #[test]
    fn skin_motor_to_mat4_matches_motor_transform_point() {
        let s = core::f64::consts::FRAC_1_SQRT_2;
        let m = Motor::from_rotation_translation([s, 0.0, s, 0.0], [1.5, -2.25, 4.0]);
        let mat = skin_motor_to_mat4_col(&m);
        let p = [2.0_f64, 0.5, -1.0];
        let expected = m.transform_point(p);
        let got = [
            mat[0][0] as f64 * p[0] + mat[1][0] as f64 * p[1] + mat[2][0] as f64 * p[2] + mat[3][0] as f64,
            mat[0][1] as f64 * p[0] + mat[1][1] as f64 * p[1] + mat[2][1] as f64 * p[2] + mat[3][1] as f64,
            mat[0][2] as f64 * p[0] + mat[1][2] as f64 * p[1] + mat[2][2] as f64 * p[2] + mat[3][2] as f64,
        ];
        for i in 0..3 {
            assert!((got[i] - expected[i]).abs() < 1e-5, "axis {i}: got {} vs {}", got[i], expected[i]);
        }
    }

    #[test]
    fn baked_global_joint_indices_use_zero_shader_offset_without_double_offsetting() {
        // Mirrors `slot_residency::init_slot_skl2`, which bakes `gpu_joint_offset` into
        // vertex `a_joints` before uploading to `AnatomyWebGl2` with `u_joint_offset == 0`.
        let gpu_joint_offset = 64u32;
        let local_joint = 3u32;
        let baked_vertex_joint = gpu_joint_offset + local_joint;
        let shader_joint_offset = 0u32;

        let mut motors = vec![Motor::identity(); (gpu_joint_offset as usize) + 8];
        let target_motor = Motor::from_rotation_translation([1.0, 0.0, 0.0, 0.0], [7.5, -3.0, 2.25]);
        motors[baked_vertex_joint as usize] = target_motor;
        let packed = pack_bone_matrices_rgba32f(&motors).expect("pack palette");

        let sampled_index = shader_joint_offset + baked_vertex_joint;
        assert_eq!(sampled_index, 67);
        let [x, y] = bone_matrix_texel_origin(sampled_index);
        let base = (y * WEBGL2_BONE_PALETTE_TEX_WIDTH + x) as usize;
        // Column 3 holds the translation vector [7.5, -3.0, 2.25, 1.0]
        assert_eq!(packed[base + 3], [7.5, -3.0, 2.25, 1.0]);
        // A double-offset bug (64 + 67 = 131) would read an untouched identity matrix instead.
        let [bad_x, bad_y] = bone_matrix_texel_origin(gpu_joint_offset + baked_vertex_joint);
        let bad_base = (bad_y * WEBGL2_BONE_PALETTE_TEX_WIDTH + bad_x) as usize;
        assert_eq!(packed[bad_base + 3], [0.0, 0.0, 0.0, 1.0]);
    }
}
