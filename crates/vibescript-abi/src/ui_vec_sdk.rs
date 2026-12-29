// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Canonical `#![no_std]` `vibescript-abi` SDK Descriptors for VibeScript's
//! Native UI, Vector, Typography, Shader Surface, and Tri-Target 3D (`ui.*`,
//! `vec.*`, `type.*`, `surface.*`, `scene3d.*`) namespaces.
//!
//! Covers Native (`Vulkan` / `DX12` / `Metal`), `WebGPU` (`webgpu-wasm`), and
//! `WebGL2` (`webgl2-wasm` via `etalon-render::prism_webgl2`).

use crate::descriptor::{FuncDescriptor, ParamSpec, SubNamespaceDescriptor};
use crate::effects::{
    DeterminismGuarantee, EffectSet, ResourceEnvelope, ReversibilityKind, TargetProfileMask,
};
use crate::identity::StableFuncId;
use crate::memory::PrimitiveKind;

const UI_ENVELOPE: ResourceEnvelope = ResourceEnvelope {
    max_ticks: 8_192,
    max_scratch_bytes: 262_144,
    max_vram_bytes: 0,
    max_output_bytes: 262_144,
    max_spawned_tasks: 0,
    flags: 0,
};

const GPU_3D_ENVELOPE: ResourceEnvelope = ResourceEnvelope {
    max_ticks: 16_384,
    max_scratch_bytes: 524_288,
    max_vram_bytes: 16 * 1024 * 1024,
    max_output_bytes: 524_288,
    max_spawned_tasks: 0,
    flags: 0,
};

const EMPTY_PARAMS: &[ParamSpec] = &[];

pub const UI_FUNCS: &[FuncDescriptor] = &[
    FuncDescriptor::const_new(
        "ui.theme",
        "https://ns.webizen.org/vibe/ui#theme",
        StableFuncId { sub_namespace_id: 0, func_id: 1 },
        "ui.theme(Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        UI_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "ui.solve",
        "https://ns.webizen.org/vibe/ui#solve",
        StableFuncId { sub_namespace_id: 0, func_id: 2 },
        "ui.solve(Record,F64,F64)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        UI_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "ui.spring",
        "https://ns.webizen.org/vibe/ui#spring",
        StableFuncId { sub_namespace_id: 0, func_id: 3 },
        "ui.spring(F64,F64,F64,F64,F64)->F64",
        EMPTY_PARAMS,
        PrimitiveKind::F64,
        1,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        UI_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "ui.tokens",
        "https://ns.webizen.org/vibe/ui#tokens",
        StableFuncId { sub_namespace_id: 0, func_id: 4 },
        "ui.tokens(Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        UI_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "ui.media",
        "https://ns.webizen.org/vibe/ui#media",
        StableFuncId { sub_namespace_id: 0, func_id: 5 },
        "ui.media(Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        UI_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "ui.rule",
        "https://ns.webizen.org/vibe/ui#rule",
        StableFuncId { sub_namespace_id: 0, func_id: 6 },
        "ui.rule(String,Record,Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        UI_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "ui.stylesheet",
        "https://ns.webizen.org/vibe/ui#stylesheet",
        StableFuncId { sub_namespace_id: 0, func_id: 7 },
        "ui.stylesheet(Record,List)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        UI_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "ui.avoid_overlap",
        "https://ns.webizen.org/vibe/ui#avoid_overlap",
        StableFuncId { sub_namespace_id: 0, func_id: 8 },
        "ui.avoid_overlap(List,F64,F64,F64)->List",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        UI_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
];

pub const VEC_FUNCS: &[FuncDescriptor] = &[
    FuncDescriptor::const_new(
        "vec.path",
        "https://ns.webizen.org/vibe/vec#path",
        StableFuncId { sub_namespace_id: 1, func_id: 1 },
        "vec.path(String)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        UI_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "vec.boolean",
        "https://ns.webizen.org/vibe/vec#boolean",
        StableFuncId { sub_namespace_id: 1, func_id: 2 },
        "vec.boolean(Record,Record,String)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        UI_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "vec.to_svg",
        "https://ns.webizen.org/vibe/vec#to_svg",
        StableFuncId { sub_namespace_id: 1, func_id: 3 },
        "vec.to_svg(List,F64,F64)->String",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        UI_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
];

pub const SURFACE_3D_FUNCS: &[FuncDescriptor] = &[
    // DEPRECATED: Raw WGSL fills via `surface.shader_fill` are deprecated for
    // portable/visitor player execution. Use `render_fx_sdk::SURFACE_FX_FUNCS`
    // (`surface.wesl_graph`, `https://ns.webizen.org/vibe/surface#wesl_graph`)
    // and built-in `render.*` / `fx.*` / `look.*` / `material.*` IRIs instead.
    // Retained here solely to preserve existing `VIBE_UI_VEC_3D_NAMESPACES` ABI
    // layout and descriptor indices; guarded at runtime by
    // `render_fx_sdk::deprecate_raw_wgsl_fill`.
    FuncDescriptor::const_new(
        "surface.shader_fill",
        "https://ns.webizen.org/vibe/surface#shader_fill",
        StableFuncId { sub_namespace_id: 2, func_id: 1 },
        "surface.shader_fill(String,Record)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::HARDWARE_IO,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        GPU_3D_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "surface.viewport_10d",
        "https://ns.webizen.org/vibe/surface#viewport_10d",
        StableFuncId { sub_namespace_id: 2, func_id: 2 },
        "surface.viewport_10d(String,Record,String)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::HARDWARE_IO,
        DeterminismGuarantee::DeterministicTolerance,
        ReversibilityKind::PureNoState,
        GPU_3D_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
    FuncDescriptor::const_new(
        "scene3d.backend_profile",
        "https://ns.webizen.org/vibe/scene3d#backend_profile",
        StableFuncId { sub_namespace_id: 2, func_id: 3 },
        "scene3d.backend_profile(String)->Record",
        EMPTY_PARAMS,
        PrimitiveKind::Utf8Bytes,
        0,
        EffectSet::PURE_COMPUTE,
        DeterminismGuarantee::DeterministicExact,
        ReversibilityKind::PureNoState,
        UI_ENVELOPE,
        (0, 0),
        (0, 0),
        (0, 0),
    ),
];

pub const VIBE_UI_VEC_3D_NAMESPACES: &[SubNamespaceDescriptor] = &[
    SubNamespaceDescriptor {
        sub_id: 0,
        name: "ui",
        functions: UI_FUNCS,
    },
    SubNamespaceDescriptor {
        sub_id: 1,
        name: "vec",
        functions: VEC_FUNCS,
    },
    SubNamespaceDescriptor {
        sub_id: 2,
        name: "surface",
        functions: SURFACE_3D_FUNCS,
    },
];

pub const VIBE_UI_VEC_3D_TARGETS: TargetProfileMask = TargetProfileMask::ALL_TRI_TARGET_3D;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tri_target_3d_mask_covers_native_webgpu_and_webgl2() {
        assert!(VIBE_UI_VEC_3D_TARGETS.supports(TargetProfileMask::NATIVE_DESKTOP));
        assert!(VIBE_UI_VEC_3D_TARGETS.supports(TargetProfileMask::GPU_COMPUTE));
        assert!(VIBE_UI_VEC_3D_TARGETS.supports(TargetProfileMask::WEBGPU_WASM));
        assert!(VIBE_UI_VEC_3D_TARGETS.supports(TargetProfileMask::WEBGL2_WASM));
        assert_eq!(VIBE_UI_VEC_3D_NAMESPACES.len(), 3);
        assert_eq!(UI_FUNCS.len() + VEC_FUNCS.len() + SURFACE_3D_FUNCS.len(), 14);
    }
}
