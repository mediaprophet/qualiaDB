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
use crate::render::camera::orbit_view_projection_with_near;
use crate::render::mesh_surface_frames::vertex_normals_from_indices_into;

use super::etalon_webgl2_substrate::{
    standpoint_shader_mode, validate_standpoint_for_epistemic_mask, DisplayGamut,
    EmfBandValidityMask, EmfObserverStandpoint,
};
use super::webgl2_output::WebGl2Output;
use super::webgl2_sky::WebGl2Sky;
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

const VERTEX_SHADER: &str = r#"#version 300 es
precision highp float;
layout(location = 0) in vec3 a_position;
layout(location = 1) in vec4 a_color;
layout(location = 2) in vec3 a_normal;
uniform mat4 u_view_projection;
uniform vec2 u_native_material;
uniform float u_zero_to_one_clip;
out vec3 v_world;
out vec4 v_color;
out vec3 v_normal;
void main() {
    v_world = a_position;
    v_color = a_color;
    v_normal = a_normal;
    gl_Position = u_view_projection * vec4(a_position, 1.0);
    // The native lens supplies zero-to-one clip depth. WebGL clips at -w and +w unless EXT_clip_control is active.
    if (u_zero_to_one_clip < 0.5 && u_native_material.x >= 0.0) {
        gl_Position.z = 2.0 * gl_Position.z - gl_Position.w;
    }
}
"#;

// Procedural surface shader with SVG-like continuous mathematical curvature,
// Cook-Torrance microfacet PBR specular, Voronoi rock lithology, animated trochoidal water,
// botanical SSS, zero-haze foreground optics, and ACES filmic tonemapping.
const FRAGMENT_SHADER: &str = r#"#version 300 es
precision highp float;
in vec3 v_world;
in vec4 v_color;
in vec3 v_normal;
// Native submesh roughness and dielectric specular. A negative roughness selects scene shading.
uniform vec2 u_native_material;
uniform vec4 u_blend_base;
uniform vec3 u_sun_dir;
uniform float u_sun_int;
uniform float u_amb;
uniform vec3 u_eye;
uniform vec3 u_fog_rgb;
uniform float u_fog_density;
uniform float u_fog_falloff;
uniform float u_fog_max_opacity;
uniform float u_fog_enabled;
uniform float u_time;
uniform int u_standpoint_mode;
out vec4 out_color;

void main() {
    // 1. Geometric base normal from surface derivatives
    vec3 n = normalize(cross(dFdx(v_world), dFdy(v_world)));
    bool native = u_native_material.x >= 0.0;
    if (native && dot(v_normal, v_normal) > 0.0) {
        n = normalize(v_normal) * (gl_FrontFacing ? 1.0 : -1.0);
    }

    vec3 sun = u_sun_dir;
    if (dot(sun, sun) < 0.01) {
        sun = vec3(0.42, 0.86, 0.30);
    }
    vec3 key = normalize(sun);
    float sun_int = u_sun_int > 0.0 ? u_sun_int : 1.45;
    float amb = u_amb > 0.0 ? u_amb : 0.30;
    vec3 view_dir = normalize(u_eye - v_world);
    vec3 h = normalize(key + view_dir);

    // 2. Semantic material classification
    bool is_water = !native && (v_color.b > 0.30 && v_color.b > v_color.r * 1.12 && v_world.y < 0.25);
    bool is_rock = !native && (v_color.r > 0.42 && v_color.r < 0.62 && abs(v_color.r - v_color.g) < 0.06 && abs(v_color.g - v_color.b) < 0.06 && !is_water);
    bool is_foliage = !native && (v_color.g > 0.25 && v_color.g > v_color.r * 1.05 && v_color.g > v_color.b * 1.02 && !is_rock && !is_water && v_world.y > 0.30);
    bool is_timber = !native && (v_color.r > 0.22 && v_color.r > v_color.b * 1.08 && !is_foliage && !is_rock && !is_water);
    bool is_ground = !native && (!is_foliage && !is_timber && !is_rock && !is_water && n.y > 0.35);

    // 3. Procedural micro-surface normal perturbation (continuous resolution-independent curvature)
    if (is_foliage) {
        float f_noise = sin(v_world.x * 12.0) * cos(v_world.z * 12.0) * sin(v_world.y * 16.0);
        n = normalize(n + vec3(dFdx(f_noise) * 0.35, 0.08, dFdy(f_noise) * 0.35));
    } else if (is_timber) {
        float b_noise = sin(v_world.y * 22.0 + sin(v_world.x * 6.0) * 1.2) * 0.06;
        n = normalize(n + vec3(0.0, b_noise, 0.0));
    } else if (is_rock) {
        // Voronoi cellular fracturing for crystalline mineral facets and karst rillenkarren fluting
        vec2 rock_uv = v_world.xz * 3.6 + v_world.y * 1.4;
        vec2 r_grid = floor(rock_uv);
        vec2 r_frac = fract(rock_uv);
        float min_d = 1.0;
        for (int j = -1; j <= 1; j++) {
            for (int i = -1; i <= 1; i++) {
                vec2 g = vec2(float(i), float(j));
                vec2 o = fract(sin(vec2(dot(r_grid + g, vec2(127.1, 311.7)), dot(r_grid + g, vec2(269.5, 183.3)))) * 43758.5453);
                vec2 diff = g + o - r_frac;
                min_d = min(min_d, dot(diff, diff));
            }
        }
        float rock_facet = sqrt(min_d);
        n = normalize(n + vec3(dFdx(rock_facet) * 0.45, 0.06, dFdy(rock_facet) * 0.45));
    } else if (is_water) {
        float wave1 = sin(v_world.x * 2.8 + v_world.z * 1.9 + u_time * 2.0);
        float wave2 = cos(v_world.x * 4.2 - v_world.z * 3.1 + u_time * 2.8);
        float w_wave = wave1 * 0.035 + wave2 * 0.025;
        n = normalize(n + vec3(dFdx(w_wave) * 0.85, 0.0, dFdy(w_wave) * 0.85));
    } else if (is_ground) {
        float g_noise = sin(v_world.x * 2.2 + sin(v_world.z * 1.8)) * 0.025;
        n = normalize(n + vec3(dFdx(g_noise) * 0.4, 0.0, dFdy(g_noise) * 0.4));
    }

    // 4. Photometric diffuse and ambient lighting
    float ndl = clamp(dot(n, key), 0.0, 1.0);
    float diffuse = ndl * sun_int;
    float facing = clamp(abs(dot(n, view_dir)), 0.0, 1.0);
    float rim = pow(1.0 - facing, 3.5);

    vec4 surface = native && u_blend_base.a >= 0.0 ? u_blend_base : v_color;
    vec3 base_rgb = surface.rgb;
    if (is_ground) {
        float g_tex = sin(v_world.x * 2.4) * cos(v_world.z * 2.4) * 0.02 + sin(v_world.x * 6.0) * 0.01;
        base_rgb += vec3(g_tex * 0.6, g_tex * 1.1, g_tex * 0.4);
    } else if (is_rock) {
        float mineral_fleck = fract(sin(dot(floor(v_world.xyz * 16.0), vec3(12.9898, 78.233, 45.164))) * 43758.5453);
        if (mineral_fleck > 0.86) {
            base_rgb += vec3(0.07, 0.05, 0.04);
        } else if (mineral_fleck < 0.14) {
            base_rgb -= vec3(0.05, 0.05, 0.05);
        }
    } else if (is_water) {
        base_rgb = mix(vec3(0.06, 0.24, 0.36), vec3(0.14, 0.44, 0.54), clamp(n.y * 1.4 - 0.4, 0.0, 1.0));
    }

    vec3 col = base_rgb * (amb + diffuse) + base_rgb * rim * 0.28;

    // 5. Cook-Torrance microfacet specular reflection
    float ndh = max(dot(n, h), 0.0);
    float ndv = max(dot(n, view_dir), 0.001);
    float rough = is_water ? 0.04 : (is_rock ? 0.46 : (is_timber ? 0.62 : (is_foliage ? 0.42 : 0.72)));
    if (native) rough = clamp(u_native_material.x, 0.045, 1.0);
    float alpha2 = rough * rough;
    float denom = (ndh * ndh * (alpha2 - 1.0) + 1.0);
    float D = alpha2 / (3.14159265 * denom * denom);
    float F0 = native ? 0.04 * u_native_material.y : (is_water ? 0.02 : (is_rock ? 0.06 : 0.04));
    float F = F0 + (1.0 - F0) * pow(1.0 - max(dot(h, view_dir), 0.0), 5.0);
    float spec = clamp((D * F) / (4.0 * ndv * ndl + 0.05), 0.0, 2.5);
    col += vec3(spec * ndl * sun_int * (is_water ? 0.95 : (is_rock ? 0.32 : 0.18)));

    // 6. Botanical subsurface scattering (SSS)
    if (is_foliage) {
        float sss = pow(clamp(dot(view_dir, -key), 0.0, 1.0), 3.0) * sun_int;
        col += vec3(0.14, 0.42, 0.16) * sss * 0.55;
    }

    // 7. Multi-scale contact ambient occlusion
    float contact_ao = clamp((v_world.y + 0.22) * 2.4, 0.42, 1.0);
    if (!native) col *= contact_ao;

    // 8. Height-stratified valley inversion fog (ZERO foreground milk)
    if (u_fog_enabled > 0.5 && u_fog_density > 0.0) {
        float distance_to_eye = length(v_world - u_eye);
        float effective_dist = max(0.0, distance_to_eye - 35.0);
        if (effective_dist > 0.0) {
            float valley_factor = exp(-max(0.0, v_world.y) * u_fog_falloff);
            float extinction = u_fog_density * 0.4 * valley_factor;
            float fog = clamp(1.0 - exp(-extinction * effective_dist), 0.0, u_fog_max_opacity);
            col = mix(col, u_fog_rgb, fog);
        }
    }

    // 9. Lazy EmfObserverStandpoint projection and ACES filmic tonemapping
    if (u_standpoint_mode == 1) {
        float rod_y = clamp(dot(col, vec3(0.165, 0.695, 0.340)), 0.0, 1.0);
        col = vec3(0.72 * rod_y, 0.94 * rod_y, 1.18 * rod_y);
    } else if (u_standpoint_mode == 2) {
        float uv_350 = clamp(base_rgb.b * 0.45, 0.0, 1.0);
        col = vec3(clamp(base_rgb.g, 0.0, 1.0) * (0.4 + 0.6 * ndl), clamp(base_rgb.b, 0.0, 1.0) * (0.4 + 0.6 * ndl), uv_350);
    } else if (u_standpoint_mode == 3) {
        float nir = clamp(is_foliage ? base_rgb.g * 1.45 : base_rgb.g * 0.65, 0.0, 1.0);
        float red_band = clamp(base_rgb.r, 0.0, 1.0);
        float ndvi = clamp((nir - red_band) / (nir + red_band + 1e-5), -1.0, 1.0);
        col = ndvi >= 0.0
            ? mix(vec3(0.78, 0.42, 0.14), vec3(0.08, 0.78, 0.24), clamp(ndvi / 0.85, 0.0, 1.0))
            : mix(vec3(0.34, 0.32, 0.30), vec3(0.10, 0.28, 0.56), clamp(-ndvi, 0.0, 1.0));
    } else if (u_standpoint_mode == 4) {
        float temp_norm = clamp(dot(col, vec3(0.299, 0.587, 0.114)) * 0.65 + (1.0 - rough) * 0.25, 0.0, 1.0);
        col = temp_norm < 0.5
            ? mix(vec3(0.02, 0.01, 0.12), vec3(0.88, 0.24, 0.08), temp_norm * 2.0)
            : mix(vec3(0.88, 0.24, 0.08), vec3(1.0, 0.99, 0.92), (temp_norm - 0.5) * 2.0);
    } else if (u_standpoint_mode == 5) {
        float nir = clamp(is_foliage ? base_rgb.g * 1.45 : base_rgb.g * 0.65, 0.0, 1.0);
        float swir = clamp(is_foliage ? base_rgb.g * 0.48 : base_rgb.r * 0.55, 0.0, 1.0);
        float ndwi = clamp((nir - swir) / (nir + swir + 1e-5), 0.0, 1.0);
        col = mix(vec3(0.84, 0.44, 0.14), vec3(0.08, 0.58, 0.88), ndwi);
    } else if (u_standpoint_mode == 6) {
        float q = (n.x * n.x - n.z * n.z) * 0.5;
        float u = n.x * n.z;
        float dolp = clamp(sqrt(q * q + u * u), 0.0, 1.0);
        float aolp = 0.5 * atan(u, abs(q) + abs(u) < 1e-8 ? 1e-6 : q);
        float phase = fract(aolp / 3.14159265);
        col = mix(vec3(0.25), vec3(0.5 + 0.5 * cos(phase * 6.2831853), 0.5 + 0.5 * sin(phase * 6.2831853), 0.85), dolp);
    }

    if (u_standpoint_mode <= 1) {
        vec3 x = col * 0.95;
        col = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
    }

    if (u_standpoint_mode >= 7) {
        out_color = vec4(0.0, 0.0, 0.0, 0.0);
        return;
    }

    out_color = vec4(clamp(col, 0.0, 1.0), surface.a);
}
"#;

struct MeshDraw {
    count: i32,
    byte_offset: i32,
    roughness: f32,
    specular: f32,
    blend: bool,
    blend_base: [f32; 4],
}

impl MeshDraw {
    fn new(byte_offset: i32, count: i32, material: &MaterialRecord) -> Self {
        let blend = material.opacity_mode == OpacityMode::Blend;
        // The SDFB lumen aperture is a pickable translucent material. Its EMF
        // vertex stream intentionally contains a neutral placeholder.
        let blend_base = if blend && !material.multiply_vertex_color {
            material.base_color
        } else {
            [0.0, 0.0, 0.0, -1.0]
        };
        Self { byte_offset, count, roughness: material.roughness, specular: material.specular,
            blend, blend_base }
    }
}

pub struct AnatomyWebGl2 {
    gl: WebGl2RenderingContext,
    program: WebGlProgram,
    vao: WebGlVertexArrayObject,
    position_buffer: WebGlBuffer,
    color_buffer: WebGlBuffer,
    index_buffer: WebGlBuffer,
    view_projection: WebGlUniformLocation,
    native_material: WebGlUniformLocation,
    blend_base: WebGlUniformLocation,
    mesh_draws: Vec<MeshDraw>,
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
        let index_buffer = gl
            .create_buffer()
            .ok_or_else(|| JsValue::from_str("webgl2_index_buffer_allocation_failed"))?;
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
        let zero_to_one_clip = gl.get_uniform_location(&program, "u_zero_to_one_clip");
        let standpoint_mode = gl.get_uniform_location(&program, "u_standpoint_mode");

        gl.enable(WebGl2RenderingContext::DEPTH_TEST);
        gl.depth_func(WebGl2RenderingContext::LEQUAL);
        gl.disable(WebGl2RenderingContext::BLEND);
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
            index_buffer,
            view_projection,
            native_material,
            blend_base,
            mesh_draws: Vec::new(),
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
        self.upload_mesh_buffers(positions, colors, indices, None, Vec::new())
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
        let mut draws = Vec::with_capacity(ranges.len().max(1));
        if ranges.is_empty() {
            let fallback = MaterialRecord::legacy_default();
            let material = materials.first().unwrap_or(&fallback);
            let count = i32::try_from(indices.len()).map_err(|_| JsValue::from_str("webgl2_index_count"))?;
            draws.push(MeshDraw::new(0, count, material));
        }
        for range in ranges {
            let material = materials.iter().find(|m| m.id == range.material_id)
                .ok_or_else(|| JsValue::from_str("webgl2_native_material_missing"))?;
            let offset = i32::try_from(u64::from(range.first_index) * 4)
                .map_err(|_| JsValue::from_str("webgl2_index_offset"))?;
            let count = i32::try_from(range.index_count).map_err(|_| JsValue::from_str("webgl2_index_count"))?;
            draws.push(MeshDraw::new(offset, count, material));
        }
        self.upload_mesh_buffers(positions, colors, indices, Some(normals), draws)
    }

    fn upload_mesh_buffers(
        &mut self,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        indices: &[u32],
        normals: Option<&[[f32; 3]]>,
        draws: Vec<MeshDraw>,
    ) -> Result<(), JsValue> {
        if positions.is_empty() || indices.is_empty() || positions.len() != colors.len() {
            return Err(JsValue::from_str("webgl2_body_mesh_empty_or_mismatched"));
        }
        let index_count = i32::try_from(indices.len())
            .map_err(|_| JsValue::from_str("webgl2_body_index_count_exceeds_i32"))?;
        let position_bytes = i32::try_from(std::mem::size_of_val(positions))
            .map_err(|_| JsValue::from_str("webgl2_position_buffer_exceeds_i32"))?;
        let frame_bytes = position_bytes.checked_mul(if normals.is_some() { 2 } else { 1 })
            .ok_or_else(|| JsValue::from_str("webgl2_frame_buffer_exceeds_i32"))?;
        let bytes = (frame_bytes as usize)
            .checked_add(std::mem::size_of_val(colors))
            .and_then(|n| n.checked_add(indices.len().checked_mul(std::mem::size_of::<u32>())?))
            .ok_or_else(|| JsValue::from_str("webgl2_body_mesh_size_overflow"))?;
        let bytes = u64::try_from(bytes)
            .map_err(|_| JsValue::from_str("webgl2_body_mesh_size_exceeds_u64"))?;
        let reservation = global_vram_ledger()
            .try_reserve_graphics(VramResourceClass::Geometry, bytes)
            .map_err(|_| JsValue::from_str("webgl2_geometry_budget_exceeded"))?;

        // Attribute upload errors to this transaction, not to a stale error
        // left by an earlier, unrelated WebGL command.
        let _ = self.gl.get_error();
        // Stage into fresh GL objects. If the driver refuses any buffer, keep
        // the previous VAO and its reservation intact instead of leaving a
        // half-replaced resident mesh behind.
        let vao = self
            .gl
            .create_vertex_array()
            .ok_or_else(|| JsValue::from_str("webgl2_vertex_array_allocation_failed"))?;
        let Some(position_buffer) = self.gl.create_buffer() else {
            self.gl.delete_vertex_array(Some(&vao));
            return Err(JsValue::from_str(
                "webgl2_position_buffer_allocation_failed",
            ));
        };
        let Some(color_buffer) = self.gl.create_buffer() else {
            self.gl.delete_buffer(Some(&position_buffer));
            self.gl.delete_vertex_array(Some(&vao));
            return Err(JsValue::from_str("webgl2_color_buffer_allocation_failed"));
        };
        let Some(index_buffer) = self.gl.create_buffer() else {
            self.gl.delete_buffer(Some(&position_buffer));
            self.gl.delete_buffer(Some(&color_buffer));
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
                WebGl2RenderingContext::ARRAY_BUFFER, 0, &Float32Array::view(bytemuck::cast_slice(positions)),
            );
            if let Some(normals) = normals {
                self.gl.buffer_sub_data_with_i32_and_array_buffer_view(
                    WebGl2RenderingContext::ARRAY_BUFFER, position_bytes, &Float32Array::view(bytemuck::cast_slice(normals)),
                );
                self.gl.enable_vertex_attrib_array(2);
                self.gl.vertex_attrib_pointer_with_i32(2, 3, WebGl2RenderingContext::FLOAT, false, 0, position_bytes);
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
            self.gl.delete_buffer(Some(&index_buffer));
            self.gl.delete_vertex_array(Some(&vao));
            return Err(JsValue::from_str("webgl2_mesh_upload_failed"));
        }

        self.gl.delete_buffer(Some(&self.position_buffer));
        self.gl.delete_buffer(Some(&self.color_buffer));
        self.gl.delete_buffer(Some(&self.index_buffer));
        self.gl.delete_vertex_array(Some(&self.vao));
        self.vao = vao;
        self.position_buffer = position_buffer;
        self.color_buffer = color_buffer;
        self.index_buffer = index_buffer;
        self.index_count = index_count;
        self.vertex_count = positions.len();
        self.mesh_reservation = Some(reservation);
        self.mesh_draws = draws;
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
        self.frame_count = 0;
    }

    fn draw_native_range(&self, draw: &MeshDraw) {
        self.gl.uniform2f(Some(&self.native_material), draw.roughness, draw.specular);
        self.gl.uniform4fv_with_f32_array(Some(&self.blend_base), &draw.blend_base);
        self.gl.draw_elements_with_i32(WebGl2RenderingContext::TRIANGLES,
            draw.count, WebGl2RenderingContext::UNSIGNED_INT, draw.byte_offset);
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
        // RDF holograph is a self-emissive field. The HDR mesh compositor
        // swallows it, so holograph-only frames present to the canvas.
        let holograph_direct = has_holograph && self.index_count == 0;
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
        self.gl.viewport(0, 0, width as i32, height as i32);
        self.gl
            .clear_color(self.clear[0], self.clear[1], self.clear[2], self.clear[3]);
        self.gl.clear_depth(1.0);
        self.gl.clear(
            WebGl2RenderingContext::COLOR_BUFFER_BIT | WebGl2RenderingContext::DEPTH_BUFFER_BIT,
        );
        if self.sky_enabled {
            if let Some(sky) = &self.sky {
                sky.render(
                    &self.gl,
                    yaw,
                    pitch,
                    sun_dir,
                    sun_intensity,
                    ambient,
                    width,
                    height,
                )?;
            }
        }
        if self.index_count == 0 && !has_holograph {
            if output_active {
                if let Some(output) = &self.output {
                    output.finish_scene(&self.gl);
                }
            }
            return Ok(());
        }

        let matrix = orbit_view_projection_with_near(
            yaw,
            pitch,
            zoom,
            target,
            width as f32 / height as f32,
            self.near_plane,
        );
        let flat: &[f32] = bytemuck::cast_slice(&matrix);
        let eye = crate::render::camera::orbit_eye_position_target(yaw, pitch, zoom, target);
        if self.index_count > 0 {
            self.gl.use_program(Some(&self.program));
            self.gl.bind_vertex_array(Some(&self.vao));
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
            if self.mesh_draws.is_empty() {
                self.gl.uniform2f(Some(&self.native_material), -1.0, 0.0);
                self.gl.draw_elements_with_i32(WebGl2RenderingContext::TRIANGLES,
                    self.index_count, WebGl2RenderingContext::UNSIGNED_INT, 0);
            } else {
                for draw in self.mesh_draws.iter().filter(|draw| !draw.blend) {
                    self.draw_native_range(draw);
                }
                if self.mesh_draws.iter().any(|draw| draw.blend) {
                    self.gl.enable(WebGl2RenderingContext::BLEND);
                    self.gl.blend_equation(WebGl2RenderingContext::FUNC_ADD);
                    self.gl.blend_func_separate(WebGl2RenderingContext::SRC_ALPHA,
                        WebGl2RenderingContext::ONE_MINUS_SRC_ALPHA, WebGl2RenderingContext::ONE,
                        WebGl2RenderingContext::ONE_MINUS_SRC_ALPHA);
                    self.gl.depth_mask(false);
                    for draw in self.mesh_draws.iter().filter(|draw| draw.blend) {
                        self.draw_native_range(draw);
                    }
                    self.gl.depth_mask(true);
                    self.gl.disable(WebGl2RenderingContext::BLEND);
                }
            }
            self.gl.bind_vertex_array(None);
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

        let error = self.gl.get_error();
        if error != WebGl2RenderingContext::NO_ERROR {
            return Err(JsValue::from_str(&format!("webgl2_draw_error_{error:#x}")));
        }
        self.frame_count = self.frame_count.saturating_add(1);
        Ok(())
    }

    /// Frames rendered since init.
    pub fn frame_count(&self) -> u32 {
        self.frame_count
    }
    /// Sets the camera near plane.
    pub fn set_near_plane(&mut self, near: f32) {
        if near.is_finite() && (0.00001..=1.0).contains(&near) {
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
