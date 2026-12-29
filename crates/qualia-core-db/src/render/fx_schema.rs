// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Single-source `FxParamSpec` / `.q42.yaml` effect capability schemas.
//!
//! One static schema registry drives VibeScript runtime validation, `vibe-lsp`
//! completion/hover docs, Poet/Aether auto-UI control descriptors, and `.q42.yaml`
//! export snippets across the 7 compact effect capabilities (5–8 params each).

use core::fmt::Write as _;

pub const FX_SCOPE_ASSET: u32 = 1 << 0;
pub const FX_SCOPE_MATERIAL: u32 = 1 << 1;
pub const FX_SCOPE_SCENE: u32 = 1 << 2;
pub const FX_SCOPE_WORLD: u32 = 1 << 3;
pub const FX_SCOPE_CAMERA: u32 = 1 << 4;
pub const FX_SCOPE_PREVIEW_RIG: u32 = 1 << 5;

/// Scalar representation kind of a schema parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxValueKind {
    F32,
    Integer,
    EnumIndex,
    Toggle,
}

impl FxValueKind {
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::F32 => "f32",
            Self::Integer => "integer",
            Self::EnumIndex => "enum_index",
            Self::Toggle => "toggle",
        }
    }
}

/// UI control widget hint consumed by Poet/Aether auto-UI builders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxWidgetHint {
    Slider,
    LogSlider,
    Stepper,
    Picker,
    Toggle,
}

impl FxWidgetHint {
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Slider => "slider",
            Self::LogSlider => "log_slider",
            Self::Stepper => "stepper",
            Self::Picker => "picker",
            Self::Toggle => "toggle",
        }
    }
}

/// Single-source static descriptor for one effect parameter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxParamSpec {
    pub name: &'static str,
    pub iri: &'static str,
    pub qudt_unit: &'static str,
    pub value_kind: FxValueKind,
    pub min_val: f32,
    pub max_val: f32,
    pub default_val: f32,
    pub allowed_scope_mask: u32,
    pub ui_widget_hint: FxWidgetHint,
    pub description: &'static str,
}

/// Compact schema grouping 5–8 calibrated parameters for one effect capability.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxCapabilitySchema {
    pub id: &'static str,
    pub iri: &'static str,
    pub title: &'static str,
    pub stratum: &'static str,
    pub params: &'static [FxParamSpec],
}

/// Auto-UI control descriptor emitted for Aether/Poet inspector panels.
#[derive(Debug, Clone, PartialEq)]
pub struct PoetControlDescriptor {
    pub schema_id: &'static str,
    pub param_name: &'static str,
    pub iri: &'static str,
    pub qudt_unit_label: &'static str,
    pub widget: FxWidgetHint,
    pub value_kind: FxValueKind,
    pub min_val: f32,
    pub max_val: f32,
    pub default_val: f32,
    pub allowed_scope_mask: u32,
    pub description: &'static str,
}

/// Fail-closed validation error returned by [`validate_fx_param`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FxSchemaError {
    UnknownSchema { schema_id: &'static str },
    UnknownParam { schema_id: &'static str, param_name: &'static str },
    ScopeForbidden { schema_id: &'static str, param_name: &'static str, scope: u32, allowed: u32 },
    NonFiniteValue { schema_id: &'static str, param_name: &'static str },
    OutOfRange { schema_id: &'static str, param_name: &'static str, value: f32, min: f32, max: f32 },
    InvalidInteger { schema_id: &'static str, param_name: &'static str, value: f32 },
}

const fn p(
    name: &'static str,
    iri: &'static str,
    qudt_unit: &'static str,
    value_kind: FxValueKind,
    min_val: f32,
    max_val: f32,
    default_val: f32,
    allowed_scope_mask: u32,
    ui_widget_hint: FxWidgetHint,
    description: &'static str,
) -> FxParamSpec {
    FxParamSpec {
        name,
        iri,
        qudt_unit,
        value_kind,
        min_val,
        max_val,
        default_val,
        allowed_scope_mask,
        ui_widget_hint,
        description,
    }
}

const S_SW: u32 = FX_SCOPE_SCENE | FX_SCOPE_WORLD;
const S_SWP: u32 = FX_SCOPE_SCENE | FX_SCOPE_WORLD | FX_SCOPE_PREVIEW_RIG;
const S_ASW: u32 = FX_SCOPE_ASSET | FX_SCOPE_SCENE | FX_SCOPE_WORLD;
const S_MAT: u32 = FX_SCOPE_MATERIAL | FX_SCOPE_ASSET | FX_SCOPE_SCENE;
const S_CAM: u32 = FX_SCOPE_CAMERA | FX_SCOPE_SCENE | FX_SCOPE_PREVIEW_RIG;
const S_NPR: u32 = FX_SCOPE_MATERIAL | FX_SCOPE_SCENE | FX_SCOPE_CAMERA | FX_SCOPE_PREVIEW_RIG;

const CLOUDS_PARAMS: &[FxParamSpec] = &[
    p("coverage", "qfx:clouds/coverage", "unit:UNITLESS", FxValueKind::F32, 0.0, 1.0, 0.45, S_SWP, FxWidgetHint::Slider, "Fractional sky cloud cover"),
    p("density_kg_m3", "qfx:clouds/density", "unit:KiloGM-PER-M3", FxValueKind::F32, 0.0, 0.05, 0.004, S_SW, FxWidgetHint::LogSlider, "Condensed liquid water density"),
    p("base_altitude_m", "qfx:clouds/base_altitude", "unit:M", FxValueKind::F32, 100.0, 12000.0, 1800.0, S_SW, FxWidgetHint::Slider, "Cloud deck lower altitude"),
    p("thickness_m", "qfx:clouds/thickness", "unit:M", FxValueKind::F32, 100.0, 8000.0, 2200.0, S_SW, FxWidgetHint::Slider, "Vertical cloud slab thickness"),
    p("anisotropy_g", "qfx:clouds/anisotropy_g", "unit:UNITLESS", FxValueKind::F32, -0.9, 0.95, 0.6, S_SWP, FxWidgetHint::Slider, "Henyey-Greenstein scattering anisotropy"),
    p("wind_advection_mps", "qfx:clouds/wind_advection", "unit:M-PER-SEC", FxValueKind::F32, 0.0, 80.0, 8.0, S_SW, FxWidgetHint::Slider, "4D cloud drift velocity"),
];

const FOG_PARAMS: &[FxParamSpec] = &[
    p("extinction_per_m", "qfx:fog/extinction", "unit:PER-M", FxValueKind::F32, 0.0, 0.5, 0.008, S_SWP, FxWidgetHint::LogSlider, "Volumetric extinction coefficient"),
    p("scattering_albedo", "qfx:fog/scattering_albedo", "unit:UNITLESS", FxValueKind::F32, 0.0, 1.0, 0.85, S_SWP, FxWidgetHint::Slider, "Single-scattering aerosol albedo"),
    p("phase_g", "qfx:fog/phase_g", "unit:UNITLESS", FxValueKind::F32, -0.9, 0.95, 0.45, S_SWP, FxWidgetHint::Slider, "Froxel phase-function forward bias"),
    p("height_falloff_per_m", "qfx:fog/height_falloff", "unit:PER-M", FxValueKind::F32, 0.0, 1.0, 0.02, S_SW, FxWidgetHint::LogSlider, "Exponential vertical density falloff"),
    p("max_distance_m", "qfx:fog/max_distance", "unit:M", FxValueKind::F32, 10.0, 10000.0, 1500.0, S_SW, FxWidgetHint::LogSlider, "Froxel frustum far distance"),
];

const WATER_PARAMS: &[FxParamSpec] = &[
    p("depth_m", "qfx:water/depth", "unit:M", FxValueKind::F32, 0.01, 500.0, 2.5, S_SW, FxWidgetHint::LogSlider, "Mean column water depth"),
    p("flow_velocity_mps", "qfx:water/flow_velocity", "unit:M-PER-SEC", FxValueKind::F32, 0.0, 20.0, 0.8, S_SW, FxWidgetHint::Slider, "Channel flow speed"),
    p("chlorophyll_mg_m3", "qfx:water/chlorophyll", "unit:MilliGM-PER-M3", FxValueKind::F32, 0.0, 100.0, 1.2, S_SW, FxWidgetHint::LogSlider, "Phytoplankton chlorophyll concentration"),
    p("turbidity_ntu", "qfx:water/turbidity", "unit:UNITLESS", FxValueKind::F32, 0.0, 200.0, 4.0, S_SW, FxWidgetHint::LogSlider, "Suspended particulate turbidity (NTU)"),
    p("cdom_absorption_per_m", "qfx:water/cdom_absorption", "unit:PER-M", FxValueKind::F32, 0.0, 10.0, 0.3, S_SW, FxWidgetHint::LogSlider, "Colored dissolved organic matter absorption"),
    p("wave_steepness", "qfx:water/wave_steepness", "unit:UNITLESS", FxValueKind::F32, 0.0, 1.0, 0.25, S_SWP, FxWidgetHint::Slider, "Surface capillary/gravity wave steepness"),
    p("ior", "qfx:water/ior", "unit:UNITLESS", FxValueKind::F32, 1.0, 1.5, 1.333, S_SWP, FxWidgetHint::Slider, "Optical refractive index of water"),
];

const SCATTER_PARAMS: &[FxParamSpec] = &[
    p("density_per_m2", "qfx:scatter/density", "unit:PER-M2", FxValueKind::F32, 0.0, 1000.0, 4.0, S_ASW, FxWidgetHint::LogSlider, "Target instance areal density"),
    p("min_spacing_m", "qfx:scatter/min_spacing", "unit:M", FxValueKind::F32, 0.05, 100.0, 0.8, S_ASW, FxWidgetHint::LogSlider, "Poisson-disk exclusion radius"),
    p("max_slope_deg", "qfx:scatter/max_slope", "unit:DEG", FxValueKind::F32, 0.0, 90.0, 35.0, S_ASW, FxWidgetHint::Slider, "Maximum surface slope for placement"),
    p("elevation_min_m", "qfx:scatter/elevation_min", "unit:M", FxValueKind::F32, -500.0, 9000.0, 0.0, S_SW, FxWidgetHint::Slider, "Lower elevation admission bound"),
    p("elevation_max_m", "qfx:scatter/elevation_max", "unit:M", FxValueKind::F32, -500.0, 9000.0, 2400.0, S_SW, FxWidgetHint::Slider, "Upper elevation admission bound"),
    p("scale_jitter", "qfx:scatter/scale_jitter", "unit:UNITLESS", FxValueKind::F32, 0.0, 1.0, 0.25, S_ASW, FxWidgetHint::Slider, "Deterministic scale variation fraction"),
    p("align_to_normal", "qfx:scatter/align_to_normal", "unit:UNITLESS", FxValueKind::F32, 0.0, 1.0, 0.2, S_ASW, FxWidgetHint::Slider, "Blend between world-up and surface normal"),
];

const EMISSIVE_PARAMS: &[FxParamSpec] = &[
    p("role", "qfx:emissive/role", "unit:UNITLESS", FxValueKind::EnumIndex, 0.0, 3.0, 0.0, S_MAT, FxWidgetHint::Picker, "0=appearance_only (default), 1=direct_ltc, 2=gi_only, 3=full_coupled"),
    p("unit_mode", "qfx:emissive/unit_mode", "unit:UNITLESS", FxValueKind::EnumIndex, 0.0, 2.0, 0.0, S_MAT, FxWidgetHint::Picker, "0=nits, 1=Kelvin, 2=spectral"),
    p("intensity", "qfx:emissive/intensity", "unit:CD-PER-M2", FxValueKind::F32, 0.0, 1_000_000.0, 0.0, S_MAT, FxWidgetHint::LogSlider, "Emissive radiance magnitude"),
    p("color_temp_k", "qfx:emissive/color_temp", "unit:K", FxValueKind::F32, 1000.0, 20000.0, 6500.0, S_MAT, FxWidgetHint::Slider, "Blackbody correlated color temperature"),
    p("falloff_radius_m", "qfx:emissive/falloff_radius", "unit:M", FxValueKind::F32, 0.05, 500.0, 5.0, S_MAT, FxWidgetHint::LogSlider, "Coupled lighting influence cutoff radius"),
    p("direct_shadow_bias", "qfx:emissive/shadow_bias", "unit:UNITLESS", FxValueKind::F32, 0.0, 1.0, 0.05, S_MAT, FxWidgetHint::Slider, "Shadow self-intersection bias factor"),
];

const POST_OPTICS_PARAMS: &[FxParamSpec] = &[
    p("exposure_ev", "qfx:camera/exposure_ev", "unit:UNITLESS", FxValueKind::F32, -12.0, 12.0, 0.0, S_CAM, FxWidgetHint::Slider, "Manual exposure compensation (EV)"),
    p("aperture_fstop", "qfx:camera/aperture_fstop", "unit:UNITLESS", FxValueKind::F32, 0.95, 32.0, 5.6, S_CAM, FxWidgetHint::LogSlider, "Lens f-number controlling DoF"),
    p("shutter_s", "qfx:camera/shutter_s", "unit:SEC", FxValueKind::F32, 0.0001, 1.0, 0.016667, S_CAM, FxWidgetHint::LogSlider, "Shutter integration duration"),
    p("focal_length_mm", "qfx:camera/focal_length", "unit:MilliM", FxValueKind::F32, 12.0, 400.0, 35.0, S_CAM, FxWidgetHint::Slider, "35mm-equivalent focal length"),
    p("focus_distance_m", "qfx:camera/focus_distance", "unit:M", FxValueKind::F32, 0.2, 10000.0, 10.0, S_CAM, FxWidgetHint::LogSlider, "Optical focal plane distance"),
    p("bloom_intensity", "qfx:camera/bloom_intensity", "unit:UNITLESS", FxValueKind::F32, 0.0, 1.0, 0.08, S_CAM, FxWidgetHint::Slider, "Physically-bounded lens bloom energy fraction"),
    p("bloom_threshold_ev", "qfx:camera/bloom_threshold", "unit:UNITLESS", FxValueKind::F32, 0.0, 10.0, 1.2, S_CAM, FxWidgetHint::Slider, "EV luminance threshold above middle grey"),
    p("white_balance_k", "qfx:camera/white_balance", "unit:K", FxValueKind::F32, 2000.0, 12000.0, 6500.0, S_CAM, FxWidgetHint::Slider, "Display-referred white balance temperature"),
];

const NPR_PARAMS: &[FxParamSpec] = &[
    p("cel_band_count", "qfx:npr/cel_band_count", "unit:NUM", FxValueKind::Integer, 2.0, 8.0, 3.0, S_NPR, FxWidgetHint::Stepper, "Discrete quantized shading ramp bands"),
    p("cel_softness", "qfx:npr/cel_softness", "unit:UNITLESS", FxValueKind::F32, 0.0, 1.0, 0.08, S_NPR, FxWidgetHint::Slider, "Transition feather width between bands"),
    p("ink_width_px", "qfx:npr/ink_width_px", "unit:UNITLESS", FxValueKind::F32, 0.0, 8.0, 1.5, S_NPR, FxWidgetHint::Slider, "Screen-space contour ink stroke width"),
    p("hatch_density", "qfx:npr/hatch_density", "unit:UNITLESS", FxValueKind::F32, 0.0, 1.0, 0.0, S_NPR, FxWidgetHint::Slider, "Cross-hatching shadow overlay density"),
    p("rim_strength", "qfx:npr/rim_strength", "unit:UNITLESS", FxValueKind::F32, 0.0, 1.0, 0.25, S_NPR, FxWidgetHint::Slider, "Silhouette Fresnel rim highlight weight"),
];

pub const FX_SCHEMAS: &[FxCapabilitySchema] = &[
    FxCapabilitySchema { id: "volumetric_clouds_4d", iri: "qfx:schema/volumetric_clouds_4d", title: "4D Volumetric Clouds", stratum: "L5EcologicalGeomorphic", params: CLOUDS_PARAMS },
    FxCapabilitySchema { id: "froxel_volumetric_fog", iri: "qfx:schema/froxel_volumetric_fog", title: "Froxel Volumetric Fog", stratum: "L0Continuum", params: FOG_PARAMS },
    FxCapabilitySchema { id: "water_hydrology", iri: "qfx:schema/water_hydrology", title: "Water & Hydrology", stratum: "L2SoftBodyFluid", params: WATER_PARAMS },
    FxCapabilitySchema { id: "procedural_scatter", iri: "qfx:schema/procedural_scatter", title: "Procedural Scatter Field", stratum: "L5EcologicalGeomorphic", params: SCATTER_PARAMS },
    FxCapabilitySchema { id: "emissive_lighting", iri: "qfx:schema/emissive_lighting", title: "Emissive Lighting", stratum: "L0Continuum", params: EMISSIVE_PARAMS },
    FxCapabilitySchema { id: "post_optics_camera", iri: "qfx:schema/post_optics_camera", title: "Post-Optics Camera", stratum: "L0Continuum", params: POST_OPTICS_PARAMS },
    FxCapabilitySchema { id: "stylized_npr", iri: "qfx:schema/stylized_npr", title: "Stylized NPR", stratum: "L0Continuum", params: NPR_PARAMS },
];

/// Look up one of the 7 compact effect capability schemas by ID.
#[inline]
pub fn find_fx_schema(schema_id: &str) -> Option<&'static FxCapabilitySchema> {
    FX_SCHEMAS.iter().find(|s| s.id == schema_id)
}

/// Fail-closed parameter validation against scope mask, finiteness, range, and integer kind.
pub fn validate_fx_param(
    schema_id: &'static str,
    param_name: &'static str,
    value: f32,
    scope: u32,
) -> Result<f32, FxSchemaError> {
    let schema = find_fx_schema(schema_id).ok_or(FxSchemaError::UnknownSchema { schema_id })?;
    let spec = schema
        .params
        .iter()
        .find(|p| p.name == param_name)
        .ok_or(FxSchemaError::UnknownParam { schema_id, param_name })?;
    if scope == 0 || (scope & !spec.allowed_scope_mask) != 0 {
        return Err(FxSchemaError::ScopeForbidden {
            schema_id,
            param_name,
            scope,
            allowed: spec.allowed_scope_mask,
        });
    }
    if !value.is_finite() {
        return Err(FxSchemaError::NonFiniteValue { schema_id, param_name });
    }
    if value < spec.min_val || value > spec.max_val {
        return Err(FxSchemaError::OutOfRange {
            schema_id,
            param_name,
            value,
            min: spec.min_val,
            max: spec.max_val,
        });
    }
    if matches!(spec.value_kind, FxValueKind::Integer | FxValueKind::EnumIndex | FxValueKind::Toggle)
        && value.fract() != 0.0
    {
        return Err(FxSchemaError::InvalidInteger { schema_id, param_name, value });
    }
    Ok(if value == 0.0 { 0.0 } else { value })
}

/// Emit a deterministic UTF-8 `yaml-ld-q42` v2 snippet for an effect capability schema.
pub fn emit_q42_yaml_schema(schema: &FxCapabilitySchema) -> String {
    let mut out = String::with_capacity(512);
    let _ = writeln!(out, "format: yaml-ld-q42/v2");
    let _ = writeln!(out, "id: {}", schema.id);
    let _ = writeln!(out, "iri: {}", schema.iri);
    let _ = writeln!(out, "title: \"{}\"", schema.title);
    let _ = writeln!(out, "stratum: {}", schema.stratum);
    let _ = writeln!(out, "params:");
    for param in schema.params {
        let _ = writeln!(out, "  - name: {}", param.name);
        let _ = writeln!(out, "    iri: {}", param.iri);
        let _ = writeln!(out, "    qudt_unit: {}", param.qudt_unit);
        let _ = writeln!(out, "    kind: {}", param.value_kind.as_str());
        let _ = writeln!(out, "    min: {}", param.min_val);
        let _ = writeln!(out, "    max: {}", param.max_val);
        let _ = writeln!(out, "    default: {}", param.default_val);
        let _ = writeln!(out, "    scope_mask: 0x{:02x}", param.allowed_scope_mask);
        let _ = writeln!(out, "    widget: {}", param.ui_widget_hint.as_str());
        let _ = writeln!(out, "    description: \"{}\"", param.description);
    }
    out
}

/// Project an effect schema into Aether/Poet auto-UI control descriptors.
pub fn to_poet_control_descriptors(schema: &FxCapabilitySchema) -> Vec<PoetControlDescriptor> {
    schema
        .params
        .iter()
        .map(|param| PoetControlDescriptor {
            schema_id: schema.id,
            param_name: param.name,
            iri: param.iri,
            qudt_unit_label: param.qudt_unit,
            widget: param.ui_widget_hint,
            value_kind: param.value_kind,
            min_val: param.min_val,
            max_val: param.max_val,
            default_val: param.default_val,
            allowed_scope_mask: param.allowed_scope_mask,
            description: param.description,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_param_counts_and_defaults_match_plan() {
        let expected = [
            ("volumetric_clouds_4d", 6),
            ("froxel_volumetric_fog", 5),
            ("water_hydrology", 7),
            ("procedural_scatter", 7),
            ("emissive_lighting", 6),
            ("post_optics_camera", 8),
            ("stylized_npr", 5),
        ];
        assert_eq!(FX_SCHEMAS.len(), expected.len());
        for (id, count) in expected {
            let schema = find_fx_schema(id).expect("schema exists");
            assert_eq!(schema.params.len(), count, "{id}");
            for param in schema.params {
                let checked = validate_fx_param(id, param.name, param.default_val, param.allowed_scope_mask)
                    .expect("default within range and scope");
                assert_eq!(checked, if param.default_val == 0.0 { 0.0 } else { param.default_val });
            }
        }
        // Emissive lighting role MUST default to 0 (appearance_only).
        let emissive = find_fx_schema("emissive_lighting").unwrap();
        let role = emissive.params.iter().find(|p| p.name == "role").unwrap();
        assert_eq!(role.default_val, 0.0);
    }

    #[test]
    fn validate_fx_param_fails_closed_on_bounds_nan_scope_and_fraction() {
        assert_eq!(
            validate_fx_param("unknown_fx", "x", 1.0, FX_SCOPE_SCENE),
            Err(FxSchemaError::UnknownSchema { schema_id: "unknown_fx" })
        );
        assert_eq!(
            validate_fx_param("water_hydrology", "missing", 1.0, FX_SCOPE_SCENE),
            Err(FxSchemaError::UnknownParam { schema_id: "water_hydrology", param_name: "missing" })
        );
        assert!(matches!(
            validate_fx_param("volumetric_clouds_4d", "coverage", 1.5, FX_SCOPE_SCENE),
            Err(FxSchemaError::OutOfRange { .. })
        ));
        assert!(matches!(
            validate_fx_param("volumetric_clouds_4d", "coverage", f32::NAN, FX_SCOPE_SCENE),
            Err(FxSchemaError::NonFiniteValue { .. })
        ));
        assert!(matches!(
            validate_fx_param("post_optics_camera", "exposure_ev", 0.0, FX_SCOPE_MATERIAL),
            Err(FxSchemaError::ScopeForbidden { .. })
        ));
        assert!(matches!(
            validate_fx_param("stylized_npr", "cel_band_count", 3.5, FX_SCOPE_SCENE),
            Err(FxSchemaError::InvalidInteger { .. })
        ));
        assert_eq!(validate_fx_param("emissive_lighting", "role", 1.0, FX_SCOPE_MATERIAL), Ok(1.0));
    }

    #[test]
    fn yaml_and_poet_descriptors_emit_from_single_source() {
        let schema = find_fx_schema("post_optics_camera").unwrap();
        let yaml = emit_q42_yaml_schema(schema);
        assert!(yaml.contains("format: yaml-ld-q42/v2"));
        assert!(yaml.contains("id: post_optics_camera"));
        assert!(yaml.contains("qudt_unit: unit:MilliM"));
        assert!(yaml.contains("name: white_balance_k"));
        let controls = to_poet_control_descriptors(schema);
        assert_eq!(controls.len(), 8);
        assert_eq!(controls[3].param_name, "focal_length_mm");
        assert_eq!(controls[3].qudt_unit_label, "unit:MilliM");
    }
}
