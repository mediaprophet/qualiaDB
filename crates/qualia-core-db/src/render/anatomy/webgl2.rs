// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Hardware WebGL2 fallback for browser Anatomy.
//!
//! This backend exists for browsers which expose accelerated WebGL2 while
//! suppressing every WebGPU adapter. Decoded mesh storage stays in Rust and is
//! uploaded directly into WebGL buffers.

use js_sys::{Float32Array, Uint32Array};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext, WebGlBuffer, WebGlProgram, WebGlShader,
    WebGlUniformLocation, WebGlVertexArrayObject,
};

use crate::gpu_context::{global_vram_ledger, VramReservation, VramResourceClass};
use crate::container_10d::{MaterialRecord, OpacityMode, SubmeshRange};
use crate::render::atmosphere::AtmospherePreset;
use crate::render::mesh_surface_frames::vertex_normals_from_indices_into;

use super::etalon_webgl2_substrate::{
    standpoint_shader_mode, validate_standpoint_for_epistemic_mask, DisplayGamut,
    EmfBandValidityMask, EmfObserverStandpoint,
};
use super::webgl2_instancing_textures::{
    compile_and_upload_instance_groups, evict_texture as evict_webgl2_texture,
    update_instance_slice as update_webgl2_instance_slice,
    upload_texture_rgba8 as upload_webgl2_texture_rgba8, WebGl2InstanceGroup,
    WebGl2ResidentTexture,
};
use super::webgl2_output::WebGl2Output;
use super::webgl2_shaders::{FRAGMENT_SHADER, VERTEX_SHADER};
use super::webgl2_skinning::WebGl2BonePalette;
use super::webgl2_sky::WebGl2Sky;
use crate::render::portal_camera_ext::{
    effective_eye_forward_up_target, effective_view_projection, ExtendedCameraSettings,
};
use crate::render::skeletal::{GpuSkinMorphVertex, Motor};
#[cfg(feature = "gpu-runtime")]
use super::webgl2_holograph::WebGl2Holograph;
#[cfg(feature = "gpu-runtime")]
use crate::render::rdf_holograph::RdfHolographScene;

const LOWER_LEFT_EXT: u32 = 0x8CA1;
const ZERO_TO_ONE_EXT: u32 = 0x935F;

fn probe_and_enable_zero_to_one_clip_control(gl: &WebGl2RenderingContext) -> bool {
    let _ = gl.get_error();
    let Ok(Some(ext)) = gl.get_extension("EXT_clip_control") else {
        return false;
    };
    let Ok(clip_control_fn) = js_sys::Reflect::get(&ext, &JsValue::from_str("clipControl")) else {
        return false;
    };
    let Ok(func) = clip_control_fn.dyn_into::<js_sys::Function>() else {
        return false;
    };
    let ok = func
        .call2(
            &ext,
            &JsValue::from_f64(f64::from(LOWER_LEFT_EXT)),
            &JsValue::from_f64(f64::from(ZERO_TO_ONE_EXT)),
        )
        .is_ok();
    let gl_error = gl.get_error();
    ok && gl_error == WebGl2RenderingContext::NO_ERROR
}

struct MeshDraw {
    first_index: u32,
    count: i32,
    byte_offset: i32,
    roughness: f32,
    specular: f32,
    blend: bool,
    blend_base: [f32; 4],
    base_color: [f32; 4],
    multiply_vertex_color: bool,
    base_color_texture: [u8; 32],
    alpha_cutoff: f32,
    uv_offset_scale: [f32; 4],
    uv_rot_cs: [f32; 2],
}

impl MeshDraw {
    fn new(first_index: u32, byte_offset: i32, count: i32, material: &MaterialRecord) -> Self {
        let blend = material.opacity_mode == OpacityMode::Blend;
        // The SDFB lumen aperture is a pickable translucent material. Its EMF
        // vertex stream intentionally contains a neutral placeholder.
        let blend_base = if blend && !material.multiply_vertex_color {
            material.base_color
        } else {
            [0.0, 0.0, 0.0, -1.0]
        };
        let alpha_cutoff = if blend {
            0.001
        } else if material.opacity_mode == OpacityMode::Mask {
            material.alpha_cutoff.clamp(0.05, 0.98)
        } else {
            0.35
        };
        let t = material.texture_transforms[0];
        Self {
            first_index,
            byte_offset,
            count,
            roughness: material.roughness,
            specular: material.specular,
            blend,
            blend_base,
            base_color: material.base_color,
            multiply_vertex_color: material.multiply_vertex_color,
            base_color_texture: material.base_color_texture,
            alpha_cutoff,
            uv_offset_scale: [t.offset[0], t.offset[1], t.scale[0], t.scale[1]],
            uv_rot_cs: [t.rotation.cos(), t.rotation.sin()],
        }
    }
}

struct WebGl2ResidentSlot {
    vao: WebGlVertexArrayObject,
    position_buffer: WebGlBuffer,
    color_buffer: WebGlBuffer,
    uv_buffer: WebGlBuffer,
    skin_buffer: Option<WebGlBuffer>,
    skinned: bool,
    joint_offset: i32,
    index_buffer: WebGlBuffer,
    instance_buffer: Option<WebGlBuffer>,
    instance_count: i32,
    draws: Vec<MeshDraw>,
    resident_bytes: u64,
    _reservation: VramReservation<'static>,
}

pub struct AnatomyWebGl2 {
    gl: WebGl2RenderingContext,
    program: WebGlProgram,
    vao: WebGlVertexArrayObject,
    position_buffer: WebGlBuffer,
    color_buffer: WebGlBuffer,
    uv_buffer: WebGlBuffer,
    index_buffer: WebGlBuffer,
    instance_buffer: WebGlBuffer,
    view_projection: WebGlUniformLocation,
    native_material: WebGlUniformLocation,
    blend_base: WebGlUniformLocation,
    u_base_factor: Option<WebGlUniformLocation>,
    u_multiply_vcol: Option<WebGlUniformLocation>,
    u_base_tex: Option<WebGlUniformLocation>,
    u_has_tex: Option<WebGlUniformLocation>,
    u_alpha_cutoff: Option<WebGlUniformLocation>,
    u_instanced: Option<WebGlUniformLocation>,
    u_skinned: Option<WebGlUniformLocation>,
    u_joint_offset: Option<WebGlUniformLocation>,
    u_bone_palette_tex: Option<WebGlUniformLocation>,
    u_uv_offset_scale: Option<WebGlUniformLocation>,
    u_uv_rot_cs: Option<WebGlUniformLocation>,
    bone_palette: Option<WebGl2BonePalette>,
    mesh_draws: Vec<MeshDraw>,
    resident_slots: std::collections::BTreeMap<String, WebGl2ResidentSlot>,
    resident_textures: std::collections::BTreeMap<[u8; 32], WebGl2ResidentTexture>,
    instance_groups: Vec<WebGl2InstanceGroup>,
    instance_source_records: Vec<crate::render::instance_culling::GpuInstanceRecord>,
    instance_source_count: u32,
    instance_visible_count: u32,
    base_organ_index_end: u32,
    ground_cutaway_opacity: f32,
    sun_dir: WebGlUniformLocation,
    sun_int: WebGlUniformLocation,
    amb: WebGlUniformLocation,
    eye: WebGlUniformLocation,
    fog_rgb: WebGlUniformLocation,
    fog_density: WebGlUniformLocation,
    fog_falloff: WebGlUniformLocation,
    fog_max_opacity: WebGlUniformLocation,
    fog_enabled: WebGlUniformLocation,
    time: WebGlUniformLocation,
    zero_to_one_clip: Option<WebGlUniformLocation>,
    standpoint_mode: Option<WebGlUniformLocation>,
    zero_to_one_clip_active: bool,
    active_standpoint: EmfObserverStandpoint,
    epistemic_validity: EmfBandValidityMask,
    sky: Option<WebGl2Sky>,
    output: Option<WebGl2Output>,
    sky_enabled: bool,
    atmosphere: AtmospherePreset,
    index_count: i32,
    vertex_count: usize,
    mesh_reservation: Option<VramReservation<'static>>,
    frame_count: u32,
    near_plane: f32,
    camera_ext: ExtendedCameraSettings,
    /// Sky clear. Daylight by default so a missed preset is not a black frame.
    clear: [f32; 4],
    #[cfg(feature = "gpu-runtime")]
    holograph: Option<WebGl2Holograph>,
    #[cfg(feature = "gpu-runtime")]
    holograph_w_angle: f32,
    #[cfg(feature = "gpu-runtime")]
    holograph_selected: i32,
}

impl AnatomyWebGl2 {
    /// Initializes the WebGL2 context on `canvas`, compiling shaders and allocating buffers; `JsValue` error on failure.
    pub fn try_new(canvas: &HtmlCanvasElement) -> Result<Self, JsValue> {
        let options = js_sys::Object::new();
        js_sys::Reflect::set(&options, &"alpha".into(), &false.into())?;
        js_sys::Reflect::set(&options, &"antialias".into(), &true.into())?;
        js_sys::Reflect::set(&options, &"depth".into(), &true.into())?;
        js_sys::Reflect::set(
            &options,
            &"failIfMajorPerformanceCaveat".into(),
            &false.into(),
        )?;
        js_sys::Reflect::set(
            &options,
            &"powerPreference".into(),
            &"high-performance".into(),
        )?;
        let gl = canvas
            .get_context_with_context_options("webgl2", &options)?
            .ok_or_else(|| JsValue::from_str("webgl2_context_unavailable"))?
            .dyn_into::<WebGl2RenderingContext>()?;
        let zero_to_one_clip_active = probe_and_enable_zero_to_one_clip_control(&gl);

        let vertex = compile_shader(&gl, WebGl2RenderingContext::VERTEX_SHADER, VERTEX_SHADER)?;
        let fragment = compile_shader(
            &gl,
            WebGl2RenderingContext::FRAGMENT_SHADER,
            FRAGMENT_SHADER,
        )?;
        let program = link_program(&gl, &vertex, &fragment)?;
        let vao = gl
            .create_vertex_array()
            .ok_or_else(|| JsValue::from_str("webgl2_vertex_array_allocation_failed"))?;
        let position_buffer = gl
            .create_buffer()
            .ok_or_else(|| JsValue::from_str("webgl2_position_buffer_allocation_failed"))?;
        let color_buffer = gl
            .create_buffer()
            .ok_or_else(|| JsValue::from_str("webgl2_color_buffer_allocation_failed"))?;
        let uv_buffer = gl
            .create_buffer()
            .ok_or_else(|| JsValue::from_str("webgl2_uv_buffer_allocation_failed"))?;
        let index_buffer = gl
            .create_buffer()
            .ok_or_else(|| JsValue::from_str("webgl2_index_buffer_allocation_failed"))?;
        let instance_buffer = gl
            .create_buffer()
            .ok_or_else(|| JsValue::from_str("webgl2_instance_buffer_allocation_failed"))?;
        let view_projection = gl
            .get_uniform_location(&program, "u_view_projection")
            .ok_or_else(|| JsValue::from_str("webgl2_view_projection_uniform_missing"))?;
        let sun_dir = gl
            .get_uniform_location(&program, "u_sun_dir")
            .ok_or_else(|| JsValue::from_str("webgl2_sun_uniform_missing"))?;
        let sun_int = gl
            .get_uniform_location(&program, "u_sun_int")
            .ok_or_else(|| JsValue::from_str("webgl2_sun_int_uniform_missing"))?;
        let amb = gl
            .get_uniform_location(&program, "u_amb")
            .ok_or_else(|| JsValue::from_str("webgl2_amb_uniform_missing"))?;
        let eye = gl
            .get_uniform_location(&program, "u_eye")
            .ok_or_else(|| JsValue::from_str("webgl2_eye_uniform_missing"))?;
        let fog_rgb = gl
            .get_uniform_location(&program, "u_fog_rgb")
            .ok_or_else(|| JsValue::from_str("webgl2_fog_rgb_uniform_missing"))?;
        let fog_density = gl
            .get_uniform_location(&program, "u_fog_density")
            .ok_or_else(|| JsValue::from_str("webgl2_fog_density_uniform_missing"))?;
        let fog_falloff = gl
            .get_uniform_location(&program, "u_fog_falloff")
            .ok_or_else(|| JsValue::from_str("webgl2_fog_falloff_uniform_missing"))?;
        let fog_max_opacity = gl
            .get_uniform_location(&program, "u_fog_max_opacity")
            .ok_or_else(|| JsValue::from_str("webgl2_fog_max_uniform_missing"))?;
        let fog_enabled = gl
            .get_uniform_location(&program, "u_fog_enabled")
            .ok_or_else(|| JsValue::from_str("webgl2_fog_enabled_uniform_missing"))?;
        let time = gl
            .get_uniform_location(&program, "u_time")
            .ok_or_else(|| JsValue::from_str("webgl2_time_uniform_missing"))?;
        let native_material = gl.get_uniform_location(&program, "u_native_material")
            .ok_or_else(|| JsValue::from_str("webgl2_material_uniform_missing"))?;
        let blend_base = gl.get_uniform_location(&program, "u_blend_base")
            .ok_or_else(|| JsValue::from_str("webgl2_blend_base_uniform_missing"))?;
        let u_base_factor = gl.get_uniform_location(&program, "u_base_factor");
        let u_multiply_vcol = gl.get_uniform_location(&program, "u_multiply_vcol");
        let u_base_tex = gl.get_uniform_location(&program, "u_base_tex");
        let u_has_tex = gl.get_uniform_location(&program, "u_has_tex");
        let u_alpha_cutoff = gl.get_uniform_location(&program, "u_alpha_cutoff");
        let u_instanced = gl.get_uniform_location(&program, "u_instanced");
        let u_skinned = gl.get_uniform_location(&program, "u_skinned");
        let u_joint_offset = gl.get_uniform_location(&program, "u_joint_offset");
        let u_bone_palette_tex = gl.get_uniform_location(&program, "u_bone_palette_tex");
        let u_uv_offset_scale = gl.get_uniform_location(&program, "u_uv_offset_scale");
        let u_uv_rot_cs = gl.get_uniform_location(&program, "u_uv_rot_cs");
        let zero_to_one_clip = gl.get_uniform_location(&program, "u_zero_to_one_clip");
        let standpoint_mode = gl.get_uniform_location(&program, "u_standpoint_mode");

        gl.enable(WebGl2RenderingContext::DEPTH_TEST);
        gl.depth_func(WebGl2RenderingContext::LEQUAL);
        gl.disable(WebGl2RenderingContext::BLEND);
        let bone_palette = WebGl2BonePalette::try_new(&gl).ok();
        let sky = WebGl2Sky::try_new(&gl).ok();
        let output = WebGl2Output::try_new(&gl).ok();
        #[cfg(feature = "gpu-runtime")]
        let holograph = WebGl2Holograph::try_new(&gl).ok();

        Ok(Self {
            gl,
            program,
            vao,
            position_buffer,
            color_buffer,
            uv_buffer,
            index_buffer,
            instance_buffer,
            view_projection,
            native_material,
            blend_base,
            u_base_factor,
            u_multiply_vcol,
            u_base_tex,
            u_has_tex,
            u_alpha_cutoff,
            u_instanced,
            u_skinned,
            u_joint_offset,
            u_bone_palette_tex,
            u_uv_offset_scale,
            u_uv_rot_cs,
            bone_palette,
            mesh_draws: Vec::new(),
            resident_slots: std::collections::BTreeMap::new(),
            resident_textures: std::collections::BTreeMap::new(),
            instance_groups: Vec::new(),
            instance_source_records: Vec::new(),
            instance_source_count: 0,
            instance_visible_count: 0,
            base_organ_index_end: 0,
            ground_cutaway_opacity: 1.0,
            sun_dir,
            sun_int,
            amb,
            eye,
            fog_rgb,
            fog_density,
            fog_falloff,
            fog_max_opacity,
            fog_enabled,
            time,
            zero_to_one_clip,
            standpoint_mode,
            zero_to_one_clip_active,
            active_standpoint: EmfObserverStandpoint::HumanPhotopicCie1931 {
                target_gamut: DisplayGamut::Srgb,
                exposure_ev: 0.0,
                illuminant_temp_k: 6504.0,
            },
            epistemic_validity: EmfBandValidityMask::VIS_ONLY,
            sky,
            output,
            sky_enabled: false,
            atmosphere: AtmospherePreset::from_id(0),
            index_count: 0,
            vertex_count: 0,
            mesh_reservation: None,
            frame_count: 0,
            near_plane: crate::render::camera::CAMERA_NEAR_PLANE,
            camera_ext: ExtendedCameraSettings::default(),
            clear: [0.55, 0.74, 0.92, 1.0],
            #[cfg(feature = "gpu-runtime")]
            holograph,
            #[cfg(feature = "gpu-runtime")]
            holograph_w_angle: 0.0,
            #[cfg(feature = "gpu-runtime")]
            holograph_selected: -1,
        })
    }

    /// Select an explicit flat clear colour and disable the analytic sky.
    pub fn set_clear(&mut self, rgba: [f32; 4]) {
        self.clear = rgba;
        self.sky_enabled = false;
    }

    /// Selects a procedural sky preset.
    pub fn set_sky_preset(&mut self, preset: u32) {
        self.atmosphere = AtmospherePreset::from_id(preset);
        self.clear = self.atmosphere.clear_rgba;
        self.sky_enabled = self.sky.is_some();
    }

    /// Selects an atmosphere preset.
    pub fn set_atmosphere_preset(&mut self, preset: u32) {
        self.atmosphere = AtmospherePreset::from_id(preset);
    }

    /// True after the browser revokes this context; all GL objects are then invalid.
    pub fn is_context_lost(&self) -> bool {
        self.gl.is_context_lost()
    }

    /// Returns `true` when `EXT_clip_control` `[0, 1]` clip depth was enabled at initialization.
    pub fn uses_zero_to_one_clip_control(&self) -> bool {
        self.zero_to_one_clip_active
    }

    /// Selects the active lazy `EmfObserverStandpoint` after fail-closed `EmfBandValidityMask` admission.
    pub fn set_emf_observer_standpoint(
        &mut self,
        standpoint: EmfObserverStandpoint,
        validity: EmfBandValidityMask,
    ) -> Result<(), String> {
        validate_standpoint_for_epistemic_mask(standpoint, validity)?;
        self.active_standpoint = standpoint;
        self.epistemic_validity = validity;
        Ok(())
    }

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

    fn bind_draw_material_state(&self, draw: &MeshDraw) {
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

    fn draw_resident_slots(&self, blend_pass: bool) {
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
