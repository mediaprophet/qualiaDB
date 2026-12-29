// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Portal graphics capability probing, IRI-addressed `RenderCapabilityRegistry`, and
//! honest `ENF-08` resolution reports.

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
mod probe;
pub mod registry;
pub mod report;
#[cfg(test)]
mod tests;

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
pub use probe::{
    probe_portal_graphics, recommend_feature_admission, recommend_graphics_recovery,
    recommend_vegetation_density,
};
pub use registry::{
    RenderCapabilityRegistry, RenderCapabilitySpec, RuntimeHardwareCapabilities, FX_IRI_BASE,
    MAX_FALLBACK_DEPTH,
};
pub use report::{CapabilityResolutionEntry, CapabilityResolutionReport, ResolutionOutcome};
