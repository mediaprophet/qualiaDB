// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! WGSL compute binning kernel and `prism::proc::Layouter` ABI verification matching
//! `etalon-render::visibility_cohorts::VISIBILITY_BIN_WGSL` byte-for-byte.

use std::collections::BTreeSet;
use std::mem::{align_of, offset_of, size_of};

use super::core::{CohortDispatchBatch, VisibilityBinParams, VisibilityPayload};
use super::VisibilityCohortError;

/// Scatter pass contract: zero `material_counts` and `offset_cursor`, run `bin_tile_counts`,
/// run `build_cohort_batches`, seed per-material cursors from `batches[m].pixel_offset`, and
/// scatter active pixel indices into contiguous slices of length `batches[m].pixel_count`.
pub const VISIBILITY_BIN_WGSL: &str = r#"
struct VisibilityPixel {
    instance_id: u32,
    primitive_id: u32,
    material_id: u32,
}

struct CohortDispatchBatch {
    material_id: u32,
    pixel_count: u32,
    workgroups_x: u32,
    pixel_offset: u32,
}

struct VisibilityBinParams {
    image_width: u32,
    image_height: u32,
    max_materials: u32,
    threads_per_workgroup: u32,
}

@group(0) @binding(0) var<uniform> params: VisibilityBinParams;
@group(0) @binding(1) var<storage, read> vis_pixels: array<VisibilityPixel>;
@group(0) @binding(2) var<storage, read_write> material_counts: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> batches: array<CohortDispatchBatch>;
@group(0) @binding(4) var<storage, read_write> offset_cursor: atomic<u32>;

const EMPTY_MAT: u32 = 0xffffffffu;

@compute @workgroup_size(8, 8, 1)
fn bin_tile_counts(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (params.image_width == 0u || gid.x >= params.image_width || gid.y >= params.image_height) { return; }
    if (gid.y > 0xffffffffu / params.image_width) { return; }
    let row_base = gid.y * params.image_width;
    if (gid.x > 0xffffffffu - row_base) { return; }
    let idx = row_base + gid.x;
    if (idx >= arrayLength(&vis_pixels)) { return; }
    let vis = vis_pixels[idx];
    if (vis.material_id == EMPTY_MAT || vis.material_id >= params.max_materials || vis.material_id >= arrayLength(&material_counts)) { return; }
    atomicAdd(&material_counts[vis.material_id], 1u);
}

@compute @workgroup_size(64, 1, 1)
fn build_cohort_batches(@builtin(global_invocation_id) gid: vec3<u32>) {
    let mat_id = gid.x;
    if (mat_id >= params.max_materials || mat_id >= arrayLength(&material_counts) || mat_id >= arrayLength(&batches)) { return; }
    let count = atomicLoad(&material_counts[mat_id]);
    let threads = max(params.threads_per_workgroup, 1u);
    if (count > 0u) {
        let workgroups = (count - 1u) / threads + 1u;
        let offset = atomicAdd(&offset_cursor, count);
        batches[mat_id] = CohortDispatchBatch(mat_id, count, workgroups, offset);
    } else {
        batches[mat_id] = CohortDispatchBatch(mat_id, 0u, 0u, 0u);
    }
}
"#;

struct ExpectedStructAbi {
    name: &'static str,
    size: u32,
    align: u32,
    members: &'static [(&'static str, u32)],
}

const EXPECTED_WGSL_STRUCTS: &[ExpectedStructAbi] = &[
    ExpectedStructAbi {
        name: "VisibilityPixel",
        size: size_of::<VisibilityPayload>() as u32,
        align: align_of::<VisibilityPayload>() as u32,
        members: &[
            ("instance_id", offset_of!(VisibilityPayload, instance_id) as u32),
            ("primitive_id", offset_of!(VisibilityPayload, primitive_id) as u32),
            ("material_id", offset_of!(VisibilityPayload, material_id) as u32),
        ],
    },
    ExpectedStructAbi {
        name: "CohortDispatchBatch",
        size: size_of::<CohortDispatchBatch>() as u32,
        align: align_of::<CohortDispatchBatch>() as u32,
        members: &[
            ("material_id", offset_of!(CohortDispatchBatch, material_id) as u32),
            ("pixel_count", offset_of!(CohortDispatchBatch, pixel_count) as u32),
            ("workgroups_x", offset_of!(CohortDispatchBatch, workgroups_x) as u32),
            ("pixel_offset", offset_of!(CohortDispatchBatch, pixel_offset) as u32),
        ],
    },
    ExpectedStructAbi {
        name: "VisibilityBinParams",
        size: size_of::<VisibilityBinParams>() as u32,
        align: align_of::<VisibilityBinParams>() as u32,
        members: &[
            ("image_width", offset_of!(VisibilityBinParams, image_width) as u32),
            ("image_height", offset_of!(VisibilityBinParams, image_height) as u32),
            ("max_materials", offset_of!(VisibilityBinParams, max_materials) as u32),
            (
                "threads_per_workgroup",
                offset_of!(VisibilityBinParams, threads_per_workgroup) as u32,
            ),
        ],
    },
];

/// Validate [`VISIBILITY_BIN_WGSL`] through `prism` and verify all 3 struct layouts
/// against host Rust ABI via `prism::proc::Layouter` and `offset_of!`.
pub fn validate_visibility_bin_wgsl() -> Result<(), VisibilityCohortError> {
    validate_wgsl_source(VISIBILITY_BIN_WGSL)
}

pub(crate) fn validate_wgsl_source(src: &str) -> Result<(), VisibilityCohortError> {
    let module = prism::front::wgsl::parse_str(src)
        .map_err(|e| VisibilityCohortError::PrismValidation(e.to_string()))?;
    prism::valid::Validator::new(
        prism::valid::ValidationFlags::all(),
        prism::valid::Capabilities::default(),
    )
    .validate(&module)
    .map_err(|e| VisibilityCohortError::PrismValidation(e.to_string()))?;
    let mut layouter = prism::proc::Layouter::default();
    layouter
        .update(module.to_ctx())
        .map_err(|e| VisibilityCohortError::PrismValidation(e.to_string()))?;

    let mut found = BTreeSet::new();
    for (handle, ty) in module.types.iter() {
        let Some(spec) = ty
            .name
            .as_deref()
            .and_then(|n| EXPECTED_WGSL_STRUCTS.iter().find(|s| s.name == n))
        else {
            continue;
        };
        let layout = layouter[handle];
        let expected_align = prism::proc::Alignment::new(spec.align).ok_or_else(|| {
            VisibilityCohortError::LayoutMismatch {
                struct_name: spec.name,
                detail: format!("non-pow2 align {}", spec.align),
            }
        })?;
        if layout.size != spec.size || layout.alignment != expected_align {
            return Err(VisibilityCohortError::LayoutMismatch {
                struct_name: spec.name,
                detail: format!(
                    "size rust={} wgsl={}, align rust={} wgsl={}",
                    spec.size, layout.size, spec.align, layout.alignment
                ),
            });
        }
        let prism::TypeInner::Struct { members, .. } = &ty.inner else {
            return Err(VisibilityCohortError::LayoutMismatch {
                struct_name: spec.name,
                detail: "not a struct".into(),
            });
        };
        if members.len() != spec.members.len() {
            return Err(VisibilityCohortError::LayoutMismatch {
                struct_name: spec.name,
                detail: format!(
                    "member count rust={} wgsl={}",
                    spec.members.len(),
                    members.len()
                ),
            });
        }
        for (m, &(exp_name, exp_off)) in members.iter().zip(spec.members) {
            if m.name.as_deref() != Some(exp_name) || m.offset != exp_off {
                return Err(VisibilityCohortError::LayoutMismatch {
                    struct_name: spec.name,
                    detail: format!(
                        "member rust=({exp_name}@{exp_off}) wgsl=({:?}@{})",
                        m.name, m.offset
                    ),
                });
            }
        }
        found.insert(spec.name);
    }

    for spec in EXPECTED_WGSL_STRUCTS {
        if !found.contains(spec.name) {
            return Err(VisibilityCohortError::MissingShaderStruct {
                struct_name: spec.name,
            });
        }
    }
    Ok(())
}
