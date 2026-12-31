// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Hardware WebGL2 fallback for browser Anatomy.
//!
//! This backend exists for browsers which expose accelerated WebGL2 while
//! suppressing every WebGPU adapter. Decoded mesh storage stays in Rust and is
//! uploaded directly into WebGL buffers.

use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext, WebGlBuffer, WebGlProgram, WebGlShader,
    WebGlUniformLocation, WebGlVertexArrayObject,
};

use crate::gpu_context::{global_vram_ledger, VramReservation, VramResourceClass};
use crate::container_10d::{MaterialRecord, OpacityMode, SubmeshRange};
use crate::render::atmosphere::AtmospherePreset;

use super::etalon_webgl2_substrate::{
    validate_standpoint_for_epistemic_mask, DisplayGamut,
    EmfBandValidityMask, EmfObserverStandpoint,
};
use super::webgl2_instancing_textures::{WebGl2InstanceGroup, WebGl2ResidentTexture};
pub(super) use super::webgl2_slots::{compile_shader, link_program};
use super::webgl2_slots::validate_prism_webgl2_program;
use super::webgl2_output::WebGl2Output;
use super::webgl2_shaders::{FRAGMENT_SHADER, VERTEX_SHADER};
use super::webgl2_skinning::WebGl2BonePalette;
use super::webgl2_sky::WebGl2Sky;
use crate::render::portal_camera_ext::ExtendedCameraSettings;
#[cfg(feature = "gpu-runtime")]
use super::webgl2_holograph::WebGl2Holograph;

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

pub(super) struct MeshDraw {
    pub(super) first_index: u32,
    pub(super) count: i32,
    pub(super) byte_offset: i32,
    pub(super) roughness: f32,
    pub(super) specular: f32,
    pub(super) blend: bool,
    pub(super) blend_base: [f32; 4],
    pub(super) base_color: [f32; 4],
    pub(super) multiply_vertex_color: bool,
    pub(super) base_color_texture: [u8; 32],
    pub(super) alpha_cutoff: f32,
    pub(super) uv_offset_scale: [f32; 4],
    pub(super) uv_rot_cs: [f32; 2],
}

impl MeshDraw {
    pub(super) fn new(first_index: u32, byte_offset: i32, count: i32, material: &MaterialRecord) -> Self {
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

pub(super) struct WebGl2ResidentSlot {
    pub(super) vao: WebGlVertexArrayObject,
    pub(super) position_buffer: WebGlBuffer,
    pub(super) color_buffer: WebGlBuffer,
    pub(super) uv_buffer: WebGlBuffer,
    pub(super) skin_buffer: Option<WebGlBuffer>,
    pub(super) skinned: bool,
    pub(super) joint_offset: i32,
    pub(super) index_buffer: WebGlBuffer,
    pub(super) instance_buffer: Option<WebGlBuffer>,
    pub(super) instance_count: i32,
    pub(super) draws: Vec<MeshDraw>,
    pub(super) resident_bytes: u64,
    pub(super) _reservation: VramReservation<'static>,
}

pub struct AnatomyWebGl2 {
    pub(super) gl: WebGl2RenderingContext,
    pub(super) program: WebGlProgram,
    pub(super) vao: WebGlVertexArrayObject,
    pub(super) position_buffer: WebGlBuffer,
    pub(super) color_buffer: WebGlBuffer,
    pub(super) uv_buffer: WebGlBuffer,
    pub(super) index_buffer: WebGlBuffer,
    pub(super) instance_buffer: WebGlBuffer,
    pub(super) view_projection: WebGlUniformLocation,
    pub(super) native_material: WebGlUniformLocation,
    pub(super) blend_base: WebGlUniformLocation,
    pub(super) u_base_factor: Option<WebGlUniformLocation>,
    pub(super) u_multiply_vcol: Option<WebGlUniformLocation>,
    pub(super) u_base_tex: Option<WebGlUniformLocation>,
    pub(super) u_has_tex: Option<WebGlUniformLocation>,
    pub(super) u_alpha_cutoff: Option<WebGlUniformLocation>,
    pub(super) u_instanced: Option<WebGlUniformLocation>,
    pub(super) u_skinned: Option<WebGlUniformLocation>,
    pub(super) u_joint_offset: Option<WebGlUniformLocation>,
    pub(super) u_bone_palette_tex: Option<WebGlUniformLocation>,
    pub(super) u_uv_offset_scale: Option<WebGlUniformLocation>,
    pub(super) u_uv_rot_cs: Option<WebGlUniformLocation>,
    pub(super) bone_palette: Option<WebGl2BonePalette>,
    pub(super) mesh_draws: Vec<MeshDraw>,
    pub(super) resident_slots: std::collections::BTreeMap<String, WebGl2ResidentSlot>,
    pub(super) resident_textures: std::collections::BTreeMap<[u8; 32], WebGl2ResidentTexture>,
    pub(super) instance_groups: Vec<WebGl2InstanceGroup>,
    pub(super) instance_source_records: Vec<crate::render::instance_culling::GpuInstanceRecord>,
    pub(super) instance_source_count: u32,
    pub(super) instance_visible_count: u32,
    pub(super) base_organ_index_end: u32,
    pub(super) ground_cutaway_opacity: f32,
    pub(super) sun_dir: WebGlUniformLocation,
    pub(super) sun_int: WebGlUniformLocation,
    pub(super) amb: WebGlUniformLocation,
    pub(super) eye: WebGlUniformLocation,
    pub(super) fog_rgb: WebGlUniformLocation,
    pub(super) fog_density: WebGlUniformLocation,
    pub(super) fog_falloff: WebGlUniformLocation,
    pub(super) fog_max_opacity: WebGlUniformLocation,
    pub(super) fog_enabled: WebGlUniformLocation,
    pub(super) time: WebGlUniformLocation,
    pub(super) zero_to_one_clip: Option<WebGlUniformLocation>,
    pub(super) standpoint_mode: Option<WebGlUniformLocation>,
    pub(super) zero_to_one_clip_active: bool,
    pub(super) prism_webgl2_compiled: bool,
    pub(super) active_standpoint: EmfObserverStandpoint,
    pub(super) epistemic_validity: EmfBandValidityMask,
    pub(super) sky: Option<WebGl2Sky>,
    pub(super) output: Option<WebGl2Output>,
    pub(super) sky_enabled: bool,
    pub(super) atmosphere: AtmospherePreset,
    pub(super) index_count: i32,
    pub(super) vertex_count: usize,
    pub(super) mesh_reservation: Option<VramReservation<'static>>,
    pub(super) frame_count: u32,
    pub(super) near_plane: f32,
    pub(super) camera_ext: ExtendedCameraSettings,
    /// Sky clear. Daylight by default so a missed preset is not a black frame.
    pub(super) clear: [f32; 4],
    #[cfg(feature = "gpu-runtime")]
    pub(super) holograph: Option<WebGl2Holograph>,
    #[cfg(feature = "gpu-runtime")]
    pub(super) holograph_w_angle: f32,
    #[cfg(feature = "gpu-runtime")]
    pub(super) holograph_selected: i32,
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
        let prism_webgl2_compiled = validate_prism_webgl2_program(&gl);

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
            prism_webgl2_compiled,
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


    /// Returns `true` when `etalon_render::prism_webgl2::compile_all_entry_points` translated
    /// `ANATOMY_EMF_UNIFIED_WGSL` and the live WebGL2 driver compiled and linked both shaders.
    pub fn prism_webgl2_compiled(&self) -> bool {
        self.prism_webgl2_compiled
    }
}
