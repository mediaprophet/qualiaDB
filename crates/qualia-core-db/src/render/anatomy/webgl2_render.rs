// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Frame rendering, bone palette management, camera settings, and material binding for `AnatomyWebGl2`.

use wasm_bindgen::JsValue;
use web_sys::WebGl2RenderingContext;
use crate::render::portal_camera_ext::{
    effective_eye_forward_up_target, effective_view_projection, ExtendedCameraSettings,
};
use crate::render::skeletal::Motor;
use super::etalon_webgl2_substrate::standpoint_shader_mode;
use super::webgl2::{AnatomyWebGl2, MeshDraw};
use super::webgl2_skinning::WebGl2BonePalette;

impl AnatomyWebGl2 {
    /// Syncs extended `Hor+` FOV, configurable far plane, 6-DOF pose, and Reverse-Z settings.
    /// Reverse-Z is only activated when `EXT_clip_control` (`ZERO_TO_ONE_EXT`) is genuinely active.
    pub fn set_camera_ext(&mut self, mut ext: ExtendedCameraSettings) {
        if !self.zero_to_one_clip_active {
            ext.reverse_z_infinite = false;
        }
        self.camera_ext = ext;
    }

    /// Returns `true` strictly when Reverse-Z infinite projection is active on this WebGL2 context
    /// (`EXT_clip_control` `ZERO_TO_ONE_EXT` enabled AND `reverse_z_infinite` requested).
    pub fn is_reverse_z_infinite(&self) -> bool {
        self.camera_ext.reverse_z_infinite && self.zero_to_one_clip_active
    }

    /// Stages a slice of evaluated `SKL2` joint motors into the `256 x 32` `RGBA32F` bone palette.
    pub fn stage_skl2_bone_palette_slice_f64(
        &mut self,
        joint_offset: usize,
        total_scene_joints: usize,
        skin_motors: &[Motor],
    ) -> bool {
        self.bone_palette
            .as_mut()
            .is_some_and(|p| p.stage_motors_f64(joint_offset, total_scene_joints, skin_motors))
    }

    /// Uploads dirty rows of the `256 x 32` `RGBA32F` bone palette texture via `gl.texSubImage2D`.
    pub fn flush_skl2_bone_palette(&mut self) -> bool {
        let gl = &self.gl;
        self.bone_palette.as_mut().is_some_and(|p| p.flush(gl))
    }

    /// Resets the `RGBA32F` bone palette texture back to identity matrices.
    pub fn clear_skl2_bone_palette(&mut self) {
        if let Some(p) = self.bone_palette.as_mut() {
            p.clear();
            let _ = p.flush(&self.gl);
        }
    }

    /// Returns `(active, [tex_w, tex_h], joint_count, palette_uploads)` for live SKL2 telemetry.
    pub fn skl2_bone_palette_telemetry(&self) -> (bool, [u32; 2], usize, u64) {
        self.bone_palette
            .as_ref()
            .map_or((false, [0, 0], 0, 0), WebGl2BonePalette::telemetry)
    }

    /// Records the index-buffer boundary (`0 .. end_index`) of base terrain organ `0`.
    pub fn set_base_organ_index_end(&mut self, end_index: u32) {
        self.base_organ_index_end = end_index;
    }

    /// Sets Rhizosphere X-Ray ground cutaway opacity (`[0.15, 1.0]`, translucent when `< 0.99`).
    pub fn set_ground_cutaway_opacity(&mut self, opacity: f32) {
        if opacity.is_finite() {
            self.ground_cutaway_opacity = opacity.clamp(0.15, 1.0);
        }
    }

    #[inline]
    fn draw_is_cutaway_translucent(&self, draw: &MeshDraw) -> bool {
        if self.ground_cutaway_opacity >= 0.99 {
            return false;
        }
        let end = if self.base_organ_index_end > 0 {
            self.base_organ_index_end
        } else {
            self.mesh_draws
                .first()
                .map_or(0, |d| d.first_index.saturating_add(d.count.max(0) as u32))
        };
        draw.first_index < end
    }

    pub(super) fn bind_draw_material_state(&self, draw: &MeshDraw) {
        let cutaway = self.draw_is_cutaway_translucent(draw);
        let alpha_scale = if cutaway {
            self.ground_cutaway_opacity.clamp(0.15, 1.0)
        } else {
            1.0
        };
        self.gl
            .uniform2f(Some(&self.native_material), draw.roughness, draw.specular);
        let mut blend_base = draw.blend_base;
        if blend_base[3] >= 0.0 {
            blend_base[3] *= alpha_scale;
        }
        self.gl
            .uniform4fv_with_f32_array(Some(&self.blend_base), &blend_base);
        if let Some(loc) = self.u_base_factor.as_ref() {
            let mut factor = draw.base_color;
            factor[3] *= alpha_scale;
            self.gl.uniform4fv_with_f32_array(Some(loc), &factor);
        }
        if let Some(loc) = self.u_multiply_vcol.as_ref() {
            self.gl
                .uniform1i(Some(loc), i32::from(draw.multiply_vertex_color));
        }
        if let Some(loc) = self.u_uv_offset_scale.as_ref() {
            self.gl
                .uniform4fv_with_f32_array(Some(loc), &draw.uv_offset_scale);
        }
        if let Some(loc) = self.u_uv_rot_cs.as_ref() {
            self.gl
                .uniform2f(Some(loc), draw.uv_rot_cs[0], draw.uv_rot_cs[1]);
        }
        if let Some(loc) = self.u_alpha_cutoff.as_ref() {
            self.gl
                .uniform1f(Some(loc), if cutaway { 0.001 } else { draw.alpha_cutoff });
        }
        let tex_entry = if draw.base_color_texture != [0; 32] {
            self.resident_textures.get(&draw.base_color_texture)
        } else {
            None
        };
        if let Some(entry) = tex_entry {
            self.gl.active_texture(WebGl2RenderingContext::TEXTURE0);
            self.gl
                .bind_texture(WebGl2RenderingContext::TEXTURE_2D, Some(&entry.texture));
            if let Some(loc) = self.u_base_tex.as_ref() {
                self.gl.uniform1i(Some(loc), 0);
            }
            if let Some(loc) = self.u_has_tex.as_ref() {
                self.gl.uniform1i(Some(loc), 1);
            }
        } else if let Some(loc) = self.u_has_tex.as_ref() {
            self.gl.uniform1i(Some(loc), 0);
        }
    }

    fn draw_native_range(&self, draw: &MeshDraw) {
        self.bind_draw_material_state(draw);
        if self.instance_groups.is_empty() {
            if let Some(loc) = self.u_instanced.as_ref() {
                self.gl.uniform1i(Some(loc), 0);
            }
            self.gl.draw_elements_with_i32(
                WebGl2RenderingContext::TRIANGLES,
                draw.count,
                WebGl2RenderingContext::UNSIGNED_INT,
                draw.byte_offset,
            );
            return;
        }
        if let Some(loc) = self.u_instanced.as_ref() {
            self.gl.uniform1i(Some(loc), 1);
        }
        let draw_start = draw.first_index;
        let draw_end = draw_start.saturating_add(draw.count.max(0) as u32);
        self.gl.bind_buffer(
            WebGl2RenderingContext::ARRAY_BUFFER,
            Some(&self.instance_buffer),
        );
        for col in 0..4u32 {
            self.gl.enable_vertex_attrib_array(4 + col);
            self.gl.vertex_attrib_divisor(4 + col, 1);
        }
        for group in &self.instance_groups {
            let sub_start = draw_start.max(group.indices.start);
            let sub_end = draw_end.min(group.indices.end);
            if sub_start < sub_end && group.visible_count > 0 {
                let base_byte = (group.visible_offset as i32) * 64;
                for col in 0..4u32 {
                    self.gl.vertex_attrib_pointer_with_i32(
                        4 + col,
                        4,
                        WebGl2RenderingContext::FLOAT,
                        false,
                        64,
                        base_byte + (col as i32) * 16,
                    );
                }
                self.gl.draw_elements_instanced_with_i32(
                    WebGl2RenderingContext::TRIANGLES,
                    (sub_end - sub_start) as i32,
                    WebGl2RenderingContext::UNSIGNED_INT,
                    (sub_start as i32) * 4,
                    group.visible_count as i32,
                );
            }
        }
        for col in 0..4u32 {
            self.gl.vertex_attrib_divisor(4 + col, 0);
            self.gl.disable_vertex_attrib_array(4 + col);
        }
        self.gl
            .bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, None);
    }

    /// Renders one frame: camera, lighting, mesh draw, tone-mapping.
    pub fn render(
        &mut self,
        yaw: f32,
        pitch: f32,
        zoom: f32,
        target: [f32; 3],
        sun_dir: [f32; 3],
        sun_intensity: f32,
        ambient: f32,
        width: u32,
        height: u32,
    ) -> Result<(), JsValue> {
        if self.gl.is_context_lost() {
            return Err(JsValue::from_str("webgl2_context_lost"));
        }
        let width = width.max(1);
        let height = height.max(1);
        let has_holograph = {
            #[cfg(feature = "gpu-runtime")]
            {
                self.holograph.as_ref().is_some_and(|h| h.count() > 0)
            }
            #[cfg(not(feature = "gpu-runtime"))]
            {
                false
            }
        };
        let has_slots = !self.resident_slots.is_empty();
        // RDF holograph is a self-emissive field. The HDR mesh compositor
        // swallows it, so holograph-only frames present to the canvas.
        let holograph_direct = has_holograph && self.index_count == 0 && !has_slots;
        let output_active = if holograph_direct {
            self.gl
                .bind_framebuffer(WebGl2RenderingContext::FRAMEBUFFER, None);
            false
        } else {
            self.output
                .as_mut()
                .is_some_and(|output| output.begin_scene(&self.gl, width, height))
        };
        if !output_active {
            self.gl
                .bind_framebuffer(WebGl2RenderingContext::FRAMEBUFFER, None);
        }
        let rev_z = self.is_reverse_z_infinite();
        self.gl.depth_func(if rev_z {
            WebGl2RenderingContext::GEQUAL
        } else {
            WebGl2RenderingContext::LEQUAL
        });
        self.gl.viewport(0, 0, width as i32, height as i32);
        self.gl
            .clear_color(self.clear[0], self.clear[1], self.clear[2], self.clear[3]);
        self.gl.clear_depth(if rev_z { 0.0 } else { 1.0 });
        self.gl.clear(
            WebGl2RenderingContext::COLOR_BUFFER_BIT | WebGl2RenderingContext::DEPTH_BUFFER_BIT,
        );
        let aspect = width as f32 / height as f32;
        let cam_state = crate::render::camera::CameraState {
            near_plane: self.near_plane,
            yaw,
            pitch,
            zoom,
            target,
            sun_dir,
            sun_intensity,
            ambient_intensity: ambient,
        };
        let (eye, forward, up, _resolved_target) =
            effective_eye_forward_up_target(&cam_state, &self.camera_ext);
        let tan_half_fov = self.camera_ext.effective_tan_half_fov_y(aspect);
        if self.sky_enabled {
            if let Some(sky) = &self.sky {
                sky.render_basis(
                    &self.gl,
                    forward,
                    up,
                    tan_half_fov,
                    sun_dir,
                    sun_intensity,
                    ambient,
                    width,
                    height,
                )?;
            }
        }
        if self.index_count == 0 && !has_slots && !has_holograph {
            if output_active {
                if let Some(output) = &self.output {
                    output.finish_scene(&self.gl);
                }
            }
            return Ok(());
        }

        let matrix = effective_view_projection(&cam_state, &self.camera_ext, aspect);
        let flat: &[f32] = bytemuck::cast_slice(&matrix);
        if self.index_count > 0 || has_slots {
            self.gl.use_program(Some(&self.program));
            self.gl
                .uniform_matrix4fv_with_f32_array(Some(&self.view_projection), false, flat);
            self.gl
                .uniform3f(Some(&self.sun_dir), sun_dir[0], sun_dir[1], sun_dir[2]);
            self.gl.uniform1f(Some(&self.sun_int), sun_intensity);
            self.gl.uniform1f(Some(&self.amb), ambient);
            self.gl.uniform3f(Some(&self.eye), eye[0], eye[1], eye[2]);
            self.gl.uniform3f(
                Some(&self.fog_rgb),
                self.atmosphere.fog_rgb[0],
                self.atmosphere.fog_rgb[1],
                self.atmosphere.fog_rgb[2],
            );
            self.gl.uniform1f(
                Some(&self.fog_density),
                self.atmosphere.fog_density.clamp(0.0, 0.05),
            );
            self.gl.uniform1f(Some(&self.fog_falloff), 0.35);
            self.gl.uniform1f(Some(&self.fog_max_opacity), 0.92);
            self.gl.uniform1f(
                Some(&self.fog_enabled),
                f32::from(self.atmosphere.fog_density > 0.0),
            );
            self.gl
                .uniform1f(Some(&self.time), self.frame_count as f32 * 0.04);
            if let Some(loc) = self.zero_to_one_clip.as_ref() {
                self.gl
                    .uniform1f(Some(loc), if self.zero_to_one_clip_active { 1.0 } else { 0.0 });
            }
            if let Some(loc) = self.standpoint_mode.as_ref() {
                self.gl
                    .uniform1i(Some(loc), standpoint_shader_mode(self.active_standpoint) as i32);
            }
            if let Some(palette) = self.bone_palette.as_ref() {
                palette.bind(&self.gl, WebGl2RenderingContext::TEXTURE1);
                if let Some(loc) = self.u_bone_palette_tex.as_ref() {
                    self.gl.uniform1i(Some(loc), 1);
                }
            }
            if let Some(loc) = self.u_skinned.as_ref() {
                self.gl.uniform1i(Some(loc), 0);
            }
            if let Some(loc) = self.u_joint_offset.as_ref() {
                self.gl.uniform1i(Some(loc), 0);
            }
            if self.index_count > 0 {
                self.gl.bind_vertex_array(Some(&self.vao));
                if self.mesh_draws.is_empty() {
                    self.gl.uniform2f(Some(&self.native_material), -1.0, 0.0);
                    if let Some(loc) = self.u_has_tex.as_ref() {
                        self.gl.uniform1i(Some(loc), 0);
                    }
                    if let Some(loc) = self.u_instanced.as_ref() {
                        self.gl.uniform1i(Some(loc), 0);
                    }
                    self.gl.draw_elements_with_i32(WebGl2RenderingContext::TRIANGLES,
                        self.index_count, WebGl2RenderingContext::UNSIGNED_INT, 0);
                } else {
                    for draw in self
                        .mesh_draws
                        .iter()
                        .filter(|draw| !draw.blend && !self.draw_is_cutaway_translucent(draw))
                    {
                        self.draw_native_range(draw);
                    }
                    if self
                        .mesh_draws
                        .iter()
                        .any(|draw| draw.blend || self.draw_is_cutaway_translucent(draw))
                    {
                        self.gl.enable(WebGl2RenderingContext::BLEND);
                        self.gl.blend_equation(WebGl2RenderingContext::FUNC_ADD);
                        self.gl.blend_func_separate(
                            WebGl2RenderingContext::SRC_ALPHA,
                            WebGl2RenderingContext::ONE_MINUS_SRC_ALPHA,
                            WebGl2RenderingContext::ONE,
                            WebGl2RenderingContext::ONE_MINUS_SRC_ALPHA,
                        );
                        self.gl.depth_mask(false);
                        for draw in self
                            .mesh_draws
                            .iter()
                            .filter(|draw| draw.blend || self.draw_is_cutaway_translucent(draw))
                        {
                            self.draw_native_range(draw);
                        }
                        self.gl.depth_mask(true);
                        self.gl.disable(WebGl2RenderingContext::BLEND);
                    }
                }
                self.gl.bind_vertex_array(None);
            }
            if has_slots {
                self.draw_resident_slots(false);
                if self.resident_slots.values().any(|s| s.draws.iter().any(|d| d.blend)) {
                    self.gl.enable(WebGl2RenderingContext::BLEND);
                    self.gl.blend_equation(WebGl2RenderingContext::FUNC_ADD);
                    self.gl.blend_func_separate(
                        WebGl2RenderingContext::SRC_ALPHA,
                        WebGl2RenderingContext::ONE_MINUS_SRC_ALPHA,
                        WebGl2RenderingContext::ONE,
                        WebGl2RenderingContext::ONE_MINUS_SRC_ALPHA,
                    );
                    self.gl.depth_mask(false);
                    self.draw_resident_slots(true);
                    self.gl.depth_mask(true);
                    self.gl.disable(WebGl2RenderingContext::BLEND);
                }
                self.gl.bind_vertex_array(None);
            }
        }
        #[cfg(feature = "gpu-runtime")]
        if let Some(holograph) = &self.holograph {
            holograph.render(
                &self.gl,
                flat,
                eye,
                self.frame_count as f32 * 0.04,
                self.holograph_selected,
                self.holograph_w_angle,
            );
        }

        if output_active {
            if let Some(output) = &self.output {
                output.finish_scene(&self.gl);
            }
        }

        if self.frame_count < 4 || self.frame_count % 120 == 0 {
            let error = self.gl.get_error();
            if error != WebGl2RenderingContext::NO_ERROR {
                return Err(JsValue::from_str(&format!("webgl2_draw_error_{error:#x}")));
            }
        }
        self.frame_count = self.frame_count.saturating_add(1);
        Ok(())
    }

}
