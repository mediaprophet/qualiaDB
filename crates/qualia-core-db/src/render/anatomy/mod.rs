// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Browser Anatomy render backends.
//!
//! Pack decoding and mixer semantics remain owned by the shared renderer. This
//! directory owns only target-specific presentation of the decoded mesh.

/// Prism-validated canonical WGSL -> WebGL2 GLSL ES 300 substrate and standpoint gate.
pub mod etalon_webgl2_substrate;
#[cfg(target_arch = "wasm32")]
pub mod webgl2;
#[cfg(target_arch = "wasm32")]
mod webgl2_instancing_textures;
#[cfg(target_arch = "wasm32")]
mod webgl2_output;
#[cfg(target_arch = "wasm32")]
mod webgl2_output_shaders;
#[cfg(target_arch = "wasm32")]
mod webgl2_sky;
/// GLSL ES 300 surface shaders for `AnatomyWebGl2` (native-compilable for validation).
mod webgl2_shaders;
/// WebGL2 `SKL2` GPU `RGBA32F` `256 x 32` bone palette texture (`2,048` 4×4 matrices).
pub(crate) mod webgl2_skinning;
/// GLSL ES 300 holograph shaders (native-compilable for validation).
mod webgl2_holograph_shaders;
/// WebGL2 RGBA32F holographic RDF pass (mobile-required path).
#[cfg(all(target_arch = "wasm32", feature = "gpu-runtime"))]
mod webgl2_holograph;
