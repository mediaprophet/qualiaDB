// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Zero-trust `#![no_std]` `vibescript-abi` SDK descriptors for VibeScript's
//! rendering, post-processing, look-dev, calibrated emissive material, and pure
//! shader-graph namespaces (`render.*`, `fx.*`, `look.*`, `material.*`,
//! `surface.*`).
//!
//! Covers Native (`Vulkan` / `DX12` / `Metal`), `WebGPU` (`webgpu-wasm`), and
//! `WebGL2` (`webgl2-wasm` via `etalon-render::prism_webgl2`) through a single
//! backend-agnostic descriptor surface. Portable `.vibe` cartridges must pass
//! [`lint::lint_vibe_cartridge_source`] and runtime emissive/scope policy
//! checks in [`policy`].

pub mod lint;
pub mod policy;

#[cfg(test)]
mod tests;

use crate::descriptor::{
    FuncDescriptor, ParamQudtBoundsSpec, ParamSpec, SubNamespaceDescriptor,
};
use crate::effects::{
    DeterminismGuarantee, EffectSet, ResourceEnvelope, ReversibilityKind, TargetProfileMask,
};
use crate::identity::{q_hash_str, StableFuncId};
use crate::memory::PrimitiveKind;

pub use lint::{
    is_valid_emissive_role_token, lint_vibe_cartridge_source, LintViolation, LintViolationKind,
    BANNED_BACKEND_TOKENS, VALID_EMISSIVE_ROLE_TOKENS,
};
pub use policy::{
    deprecate_raw_wgsl_fill, evaluate_emissive_policy, evaluate_emissive_role,
    ltc_cap_per_asset, strip_preview_rig_for_scope, strip_preview_rig_for_scope_checked,
    AnvilTier, EffectEntryKind, EffectScope,
    EffectSheetEntry, EmissiveDemotionReason, EmissivePolicyInput, EmissiveResolution,
    EmissiveRole, FxPolicyError, HARDING_MAX_HZ, MIN_EMISSIVE_FLUX_LUX, REDUCED_MOTION_MAX_HZ,
};

/// Canonical IRI for `look.preview_rig` (stripped automatically in `EffectScope::Realm`).
pub const LOOK_PREVIEW_RIG_IRI: &str = "https://ns.webizen.org/vibe/look#preview_rig";

/// Precomputed `q_hash` of [`LOOK_PREVIEW_RIG_IRI`].
pub const LOOK_PREVIEW_RIG_IRI_HASH: u64 = q_hash_str(LOOK_PREVIEW_RIG_IRI);

/// Canonical QUDT unit IRIs used by calibrated `mat.emissive` descriptors.
pub const QUDT_UNIT_CD_PER_M2: &str = "http://qudt.org/vocab/unit/CD-PER-M2";
pub const QUDT_UNIT_KELVIN: &str = "http://qudt.org/vocab/unit/K";
pub const QUDT_UNIT_M2: &str = "http://qudt.org/vocab/unit/M2";
pub const QUDT_UNIT_HZ: &str = "http://qudt.org/vocab/unit/HZ";

const FX_ENVELOPE: ResourceEnvelope = ResourceEnvelope {
    max_ticks: 8_192,
    max_scratch_bytes: 262_144,
    max_vram_bytes: 0,
    max_output_bytes: 262_144,
    max_spawned_tasks: 0,
    flags: 0,
};

const RENDER_IO_ENVELOPE: ResourceEnvelope = ResourceEnvelope {
    max_ticks: 4_096,
    max_scratch_bytes: 65_536,
    max_vram_bytes: 0,
    max_output_bytes: 65_536,
    max_spawned_tasks: 0,
    flags: 0,
};

const WESL_GRAPH_ENVELOPE: ResourceEnvelope = ResourceEnvelope {
    max_ticks: 16_384,
    max_scratch_bytes: 262_144,
    max_vram_bytes: 8 * 1024 * 1024,
    max_output_bytes: 262_144,
    max_spawned_tasks: 0,
    flags: 0,
};

const EMPTY_PARAMS: &[ParamSpec] = &[];

/// Parameter schema for `mat.emissive` with calibrated radiometric/spectral inputs.
pub const MAT_EMISSIVE_PARAMS: &[ParamSpec] = &[
    ParamSpec::scalar("luminance_nits", PrimitiveKind::F64),
    ParamSpec::scalar("color_temp_k", PrimitiveKind::F64),
    ParamSpec::scalar("area_m2", PrimitiveKind::F64),
    ParamSpec::scalar("spectral_emf", PrimitiveKind::Utf8Bytes),
    ParamSpec::scalar("emissive_role", PrimitiveKind::Utf8Bytes),
    ParamSpec::scalar("strobe_hz", PrimitiveKind::F64),
];

/// Canonical QUDT bounds for calibrated `mat.emissive` numeric parameters.
pub const MAT_EMISSIVE_QUDT_BOUNDS: &[ParamQudtBoundsSpec] = &[
    ParamQudtBoundsSpec::bounded_f64("luminance_nits", QUDT_UNIT_CD_PER_M2, 0.0, 1_000_000.0),
    ParamQudtBoundsSpec::bounded_f64("color_temp_k", QUDT_UNIT_KELVIN, 1_000.0, 20_000.0),
    ParamQudtBoundsSpec::bounded_f64("area_m2", QUDT_UNIT_M2, 0.0, 1.0e6),
    ParamQudtBoundsSpec::bounded_f64("strobe_hz", QUDT_UNIT_HZ, 0.0, HARDING_MAX_HZ),
];

/// Parameter schema for `surface.wesl_graph` (bounded pure effect node DAG).
pub const WESL_GRAPH_PARAMS: &[ParamSpec] = &[
    ParamSpec::scalar("graph_nodes", PrimitiveKind::Utf8Bytes),
    ParamSpec::scalar("bindings", PrimitiveKind::Utf8Bytes),
];

/// `render.*` namespace (`sub_id = 0`).
pub const RENDER_FUNCS: &[FuncDescriptor] = &[
    FuncDescriptor::const_new(
        "render.capabilities",
        "https://ns.webizen.org/vibe/render#capabilities",
        StableFuncId::new(0, 1),
        "render.capabilities()->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::HARDWARE_IO,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        RENDER_IO_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "render.frame_stats",
        "https://ns.webizen.org/vibe/render#frame_stats",
        StableFuncId::new(0, 2),
        "render.frame_stats()->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::HARDWARE_IO,
        DeterminismGuarantee::NonDeterministicExternal,
        ReversibilityKind::PureNoState,
        RENDER_IO_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
];

/// `fx.*` namespace (`sub_id = 1`).
pub const FX_FUNCS: &[FuncDescriptor] = &[
    FuncDescriptor::const_new(
        "fx.pass",
        "https://ns.webizen.org/vibe/fx#pass",
        StableFuncId::new(1, 1),
        "fx.pass(String,Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "fx.group",
        "https://ns.webizen.org/vibe/fx#group",
        StableFuncId::new(1, 2),
        "fx.group(String,List,Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "fx.preset",
        "https://ns.webizen.org/vibe/fx#preset",
        StableFuncId::new(1, 3),
        "fx.preset(String,Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "fx.scatter_field",
        "https://ns.webizen.org/vibe/fx#scatter_field",
        StableFuncId::new(1, 4),
        "fx.scatter_field(Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "fx.stylesheet",
        "https://ns.webizen.org/vibe/fx#stylesheet",
        StableFuncId::new(1, 5),
        "fx.stylesheet(Record,List)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
];

/// `look.*` namespace (`sub_id = 2`).
pub const LOOK_FUNCS: &[FuncDescriptor] = &[
    FuncDescriptor::const_new(
        "look.stack",
        "https://ns.webizen.org/vibe/look#stack",
        StableFuncId::new(2, 1),
        "look.stack(List)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "look.style",
        "https://ns.webizen.org/vibe/look#style",
        StableFuncId::new(2, 2),
        "look.style(String,Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "look.motion_blur",
        "https://ns.webizen.org/vibe/look#motion_blur",
        StableFuncId::new(2, 3),
        "look.motion_blur(Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "look.bloom",
        "https://ns.webizen.org/vibe/look#bloom",
        StableFuncId::new(2, 4),
        "look.bloom(Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "look.lens_optics",
        "https://ns.webizen.org/vibe/look#lens_optics",
        StableFuncId::new(2, 5),
        "look.lens_optics(Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "look.color_grade",
        "https://ns.webizen.org/vibe/look#color_grade",
        StableFuncId::new(2, 6),
        "look.color_grade(Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "look.tonemap",
        "https://ns.webizen.org/vibe/look#tonemap",
        StableFuncId::new(2, 7),
        "look.tonemap(String,Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "look.preview_rig",
        LOOK_PREVIEW_RIG_IRI,
        StableFuncId::new(2, 8),
        "look.preview_rig(Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
];

/// `material.*` namespace (`sub_id = 3`).
pub const MATERIAL_FUNCS: &[FuncDescriptor] = &[
    FuncDescriptor::const_new(
        "mat.emissive",
        "https://ns.webizen.org/vibe/material#emissive",
        StableFuncId::new(3, 1),
        "mat.emissive(F64,F64,F64,String,String,F64)->Record",
        MAT_EMISSIVE_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "material.slab",
        "https://ns.webizen.org/vibe/material#slab",
        StableFuncId::new(3, 2),
        "material.slab(Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "material.variant",
        "https://ns.webizen.org/vibe/material#variant",
        StableFuncId::new(3, 3),
        "material.variant(String,Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        FX_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
];

/// `surface.*` namespace (`sub_id = 4`).
pub const SURFACE_FX_FUNCS: &[FuncDescriptor] = &[FuncDescriptor::const_new(
    "surface.wesl_graph",
    "https://ns.webizen.org/vibe/surface#wesl_graph",
    StableFuncId::new(4, 1),
    "surface.wesl_graph(Record,Record)->Record",
    WESL_GRAPH_PARAMS,
    PrimitiveKind::Utf8Bytes,
    0,
    EffectSet::PURE_COMPUTE,
    DeterminismGuarantee::DeterministicExact,
    ReversibilityKind::PureNoState,
    WESL_GRAPH_ENVELOPE,
    (0, 0),
    (0, 0),
    (0, 0),
)];

/// Complete sub-namespace catalog for `render_fx_sdk`.
pub const VIBE_RENDER_FX_NAMESPACES: &[SubNamespaceDescriptor] = &[
    SubNamespaceDescriptor {
        sub_id: 0,
        name: "render",
        functions: RENDER_FUNCS,
    },
    SubNamespaceDescriptor {
        sub_id: 1,
        name: "fx",
        functions: FX_FUNCS,
    },
    SubNamespaceDescriptor {
        sub_id: 2,
        name: "look",
        functions: LOOK_FUNCS,
    },
    SubNamespaceDescriptor {
        sub_id: 3,
        name: "material",
        functions: MATERIAL_FUNCS,
    },
    SubNamespaceDescriptor {
        sub_id: 4,
        name: "surface",
        functions: SURFACE_FX_FUNCS,
    },
];

/// Tri-target 3D profile mask supported by `render_fx_sdk`.
pub const VIBE_RENDER_FX_TARGETS: TargetProfileMask = TargetProfileMask::ALL_TRI_TARGET_3D;
