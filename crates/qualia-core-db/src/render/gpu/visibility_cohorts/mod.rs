// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Host-side visibility-buffer payload packing, `O(VertexFormats)` geometry PSO
//! deduplication, tile-based material cohort compute binning, and `vibe::spatial_styling`
//! contract binding (`NS-WP5-render`).
//!
//! ABI and WGSL layout match `etalon-render::visibility_cohorts` byte-for-byte.

pub mod core;
pub mod styling_bridge;
pub mod wgsl_abi;

#[cfg(test)]
mod tests;

use std::fmt;

pub use self::core::{
    bin_visibility_tile, match_cohort_descriptors, CohortDispatchBatch, GeometryPsoHandle,
    GeometryPsoRegistry, TileMaterialBin, VertexFormatId, VisibilityBinConfig,
    VisibilityBinParams, VisibilityBinResult, VisibilityPayload,
};
pub use self::styling_bridge::{
    parse_locked_colorimetric_contract, BoundCohortDispatch, CohortMaterialBinding,
    CohortMaterialEntry,
};
pub use self::wgsl_abi::{validate_visibility_bin_wgsl, VISIBILITY_BIN_WGSL};

pub const EMPTY_MATERIAL_ID: u32 = u32::MAX;
pub const MAX_PACKED_INSTANCE_ID: u32 = (1 << 24) - 1;
pub const MAX_PACKED_PRIMITIVE_ID: u32 = (1 << 24) - 1;
pub const MAX_PACKED_MATERIAL_ID: u32 = u16::MAX as u32;
pub const DEFAULT_COHORT_WORKGROUP_THREADS: u32 = 64;
pub const DEFAULT_TILE_DIM: u32 = 16;

/// Fail-closed errors for visibility-buffer packing, binning, WGSL ABI validation,
/// and spatial-styling material cohort binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisibilityCohortError {
    PackOverflow {
        field: &'static str,
        value: u32,
        max: u32,
    },
    InvalidMaterialId {
        material_id: u32,
        max_material_id: u32,
    },
    EmptyMaterialDraw,
    InvalidConfig {
        reason: &'static str,
    },
    TilePixelOverflow {
        actual: usize,
        max: usize,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    MissingCohortDescriptor {
        material_id: u32,
    },
    DuplicateCohortMaterial {
        material_id: u32,
    },
    InvalidCohortDescriptor {
        material_id: u32,
    },
    MissingMaterialBinding {
        material_id: u32,
    },
    ColorimetricContractViolation {
        material_id: Option<u32>,
        scope_id: String,
        detail: String,
    },
    OpenPbrValidation {
        material_id: u32,
        detail: String,
    },
    PrismValidation(String),
    MissingShaderStruct {
        struct_name: &'static str,
    },
    LayoutMismatch {
        struct_name: &'static str,
        detail: String,
    },
}

impl fmt::Display for VisibilityCohortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PackOverflow { field, value, max } => {
                write!(f, "packed field `{field}` value {value} exceeds max {max}")
            }
            Self::InvalidMaterialId {
                material_id,
                max_material_id,
            } => write!(
                f,
                "invalid material id {material_id} (max {max_material_id})"
            ),
            Self::EmptyMaterialDraw => {
                write!(f, "empty material sentinel cannot be registered for geometry draw")
            }
            Self::InvalidConfig { reason } => {
                write!(f, "invalid visibility bin config: {reason}")
            }
            Self::TilePixelOverflow { actual, max } => {
                write!(f, "tile pixel count {actual} exceeds max {max}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "arithmetic overflow while computing {context}")
            }
            Self::MissingCohortDescriptor { material_id } => {
                write!(f, "missing cohort descriptor for material id {material_id}")
            }
            Self::DuplicateCohortMaterial { material_id } => {
                write!(f, "duplicate cohort descriptor for material id {material_id}")
            }
            Self::InvalidCohortDescriptor { material_id } => {
                write!(f, "invalid cohort descriptor for material id {material_id}")
            }
            Self::MissingMaterialBinding { material_id } => {
                write!(f, "missing spatial-styling binding for material id {material_id}")
            }
            Self::ColorimetricContractViolation {
                material_id,
                scope_id,
                detail,
            } => write!(
                f,
                "colorimetric contract violation (scope `{scope_id}`, material {material_id:?}): {detail}"
            ),
            Self::OpenPbrValidation {
                material_id,
                detail,
            } => write!(
                f,
                "OpenPBR slab validation failed for material id {material_id}: {detail}"
            ),
            Self::PrismValidation(detail) => write!(f, "prism validation failed: {detail}"),
            Self::MissingShaderStruct { struct_name } => {
                write!(f, "missing expected WGSL struct `{struct_name}`")
            }
            Self::LayoutMismatch {
                struct_name,
                detail,
            } => write!(f, "layout mismatch for `{struct_name}`: {detail}"),
        }
    }
}

impl std::error::Error for VisibilityCohortError {}
