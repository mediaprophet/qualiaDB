// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Computer vision specialized library (MIG-V2).
//!
//! Pure algorithms live in `qualia-computer-vision` and are re-exported here
//! with 100% path compatibility alongside host-bound `gpu` and `sr` adapters.
//! Product surface (biosense consent, recipes, weights, capability registry)
//! remains in the `qualia-vision` crate and re-exports this module.
//!
//! # WASM / size gate
//! Gated off slim portal/ontology WASM (`cfg(not(target_arch = "wasm32"))` at
//! the specialized_libs parent). Sealed `.10d` browse does **not** need this
//! module — only mesh/spectral/render paths.

pub use qualia_computer_vision::*;

pub mod gpu;
pub mod sr;

pub use gpu::{
    avg_pool2d_dispatch, conv2d_nchw_dispatch, max_pool2d_dispatch, resize_nearest_nchw_dispatch,
    thermal_allows_gpu_tiles, ThermalHint, VisionComputeDevice, VisionComputeReport,
    VisionVramBudget,
};
pub use sr::{
    blend_tile_into_accum, estimate_tile_count, extract_tile_rgb8, finalize_blend, plan_tiles,
    super_resolve, super_resolve_tiled, super_resolve_tiled_default,
    super_resolve_tiled_with_policy, super_resolve_with_policy, ClassicalKernel, EnhancementMode,
    SrBackend, SrReport, SrRequest, TilePolicy, TileRect, DEFAULT_OVERLAP, DEFAULT_TILE,
};
