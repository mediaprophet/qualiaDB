// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Packed visibility payloads, `O(VertexFormats)` geometry PSO registry, and
//! deterministic tile-based cohort compute binning (zero `HashMap`/`HashSet`).

use std::collections::{BTreeMap, BTreeSet};
use std::mem::{align_of, size_of};

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

use crate::render::gpu::CohortDescriptor;

use super::{
    VisibilityCohortError, DEFAULT_COHORT_WORKGROUP_THREADS, DEFAULT_TILE_DIM, EMPTY_MATERIAL_ID,
    MAX_PACKED_INSTANCE_ID, MAX_PACKED_MATERIAL_ID, MAX_PACKED_PRIMITIVE_ID,
};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Pod, Zeroable, Serialize, Deserialize)]
pub struct VisibilityPayload {
    pub instance_id: u32,
    pub primitive_id: u32,
    pub material_id: u32,
}
const _: [(); 12] = [(); size_of::<VisibilityPayload>()];
const _: [(); 4] = [(); align_of::<VisibilityPayload>()];

impl VisibilityPayload {
    pub const EMPTY: Self = Self {
        instance_id: 0,
        primitive_id: 0,
        material_id: EMPTY_MATERIAL_ID,
    };

    #[inline]
    pub const fn new(instance_id: u32, primitive_id: u32, material_id: u32) -> Self {
        Self {
            instance_id,
            primitive_id,
            material_id,
        }
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.material_id == EMPTY_MATERIAL_ID
    }

    /// Pack `(instance_id: 24, primitive_id: 24, material_id: 16)` into a `u64` GPU payload.
    pub fn pack_u64(self) -> Result<u64, VisibilityCohortError> {
        if self.instance_id > MAX_PACKED_INSTANCE_ID {
            return Err(VisibilityCohortError::PackOverflow {
                field: "instance_id",
                value: self.instance_id,
                max: MAX_PACKED_INSTANCE_ID,
            });
        }
        if self.primitive_id > MAX_PACKED_PRIMITIVE_ID {
            return Err(VisibilityCohortError::PackOverflow {
                field: "primitive_id",
                value: self.primitive_id,
                max: MAX_PACKED_PRIMITIVE_ID,
            });
        }
        if self.material_id == EMPTY_MATERIAL_ID || self.material_id > MAX_PACKED_MATERIAL_ID {
            return Err(VisibilityCohortError::PackOverflow {
                field: "material_id",
                value: self.material_id,
                max: MAX_PACKED_MATERIAL_ID,
            });
        }
        Ok(((self.instance_id as u64) << 40)
            | ((self.primitive_id as u64) << 16)
            | (self.material_id as u64))
    }

    /// Unpack a 64-bit visibility payload produced by [`Self::pack_u64`].
    #[inline]
    pub const fn unpack_u64(packed: u64) -> Self {
        Self {
            instance_id: ((packed >> 40) & 0x00ff_ffff) as u32,
            primitive_id: ((packed >> 16) & 0x00ff_ffff) as u32,
            material_id: (packed & 0xffff) as u32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct VertexFormatId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct GeometryPsoHandle(pub u32);

/// Deduplicates geometry rasterization PSOs strictly by [`VertexFormatId`], keeping
/// geometry pipeline count `O(VertexFormats)` regardless of material diversity.
#[derive(Clone, Debug, Default)]
pub struct GeometryPsoRegistry {
    psos_by_format: BTreeMap<VertexFormatId, GeometryPsoHandle>,
    distinct_materials: BTreeSet<u32>,
    total_draws: u64,
}

impl GeometryPsoRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_draw(
        &mut self,
        vertex_format: VertexFormatId,
        material_id: u32,
    ) -> Result<GeometryPsoHandle, VisibilityCohortError> {
        if material_id == EMPTY_MATERIAL_ID {
            return Err(VisibilityCohortError::EmptyMaterialDraw);
        }
        let next_id = u32::try_from(self.psos_by_format.len()).map_err(|_| {
            VisibilityCohortError::ArithmeticOverflow {
                context: "geometry PSO handle id",
            }
        })?;
        let next_draws = self.total_draws.checked_add(1).ok_or(
            VisibilityCohortError::ArithmeticOverflow {
                context: "geometry draw counter",
            },
        )?;
        let handle = *self
            .psos_by_format
            .entry(vertex_format)
            .or_insert(GeometryPsoHandle(next_id));
        self.distinct_materials.insert(material_id);
        self.total_draws = next_draws;
        Ok(handle)
    }

    #[inline]
    pub fn unique_pso_count(&self) -> usize {
        self.psos_by_format.len()
    }

    #[inline]
    pub fn distinct_material_count(&self) -> usize {
        self.distinct_materials.len()
    }

    #[inline]
    pub fn total_draw_count(&self) -> u64 {
        self.total_draws
    }

    #[inline]
    pub fn handle_for(&self, fmt: VertexFormatId) -> Option<GeometryPsoHandle> {
        self.psos_by_format.get(&fmt).copied()
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Pod, Zeroable, Serialize, Deserialize)]
pub struct CohortDispatchBatch {
    pub material_id: u32,
    pub pixel_count: u32,
    pub workgroups_x: u32,
    pub pixel_offset: u32,
}
const _: [(); 16] = [(); size_of::<CohortDispatchBatch>()];
const _: [(); 4] = [(); align_of::<CohortDispatchBatch>()];

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Pod, Zeroable, Serialize, Deserialize)]
pub struct VisibilityBinParams {
    pub image_width: u32,
    pub image_height: u32,
    pub max_materials: u32,
    pub threads_per_workgroup: u32,
}
const _: [(); 16] = [(); size_of::<VisibilityBinParams>()];
const _: [(); 4] = [(); align_of::<VisibilityBinParams>()];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileMaterialBin {
    pub tile_x: u32,
    pub tile_y: u32,
    pub material_id: u32,
    pub pixel_indices: Vec<u32>,
    pub cohort_batch: CohortDispatchBatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisibilityBinConfig {
    pub tile_width: u32,
    pub tile_height: u32,
    pub max_material_id: u32,
    pub max_pixels_per_tile: usize,
    pub threads_per_workgroup: u32,
}

impl Default for VisibilityBinConfig {
    fn default() -> Self {
        Self {
            tile_width: DEFAULT_TILE_DIM,
            tile_height: DEFAULT_TILE_DIM,
            max_material_id: MAX_PACKED_MATERIAL_ID,
            max_pixels_per_tile: (DEFAULT_TILE_DIM * DEFAULT_TILE_DIM) as usize,
            threads_per_workgroup: DEFAULT_COHORT_WORKGROUP_THREADS,
        }
    }
}

impl VisibilityBinConfig {
    pub fn validate(&self) -> Result<usize, VisibilityCohortError> {
        if self.tile_width == 0 || self.tile_height == 0 {
            return Err(VisibilityCohortError::InvalidConfig {
                reason: "tile dimensions must be non-zero",
            });
        }
        if self.threads_per_workgroup == 0 {
            return Err(VisibilityCohortError::InvalidConfig {
                reason: "threads_per_workgroup must be non-zero",
            });
        }
        if self.max_material_id == EMPTY_MATERIAL_ID {
            return Err(VisibilityCohortError::InvalidConfig {
                reason: "max_material_id must not equal EMPTY_MATERIAL_ID",
            });
        }
        let tile_area = self
            .tile_width
            .checked_mul(self.tile_height)
            .and_then(|v| usize::try_from(v).ok())
            .ok_or(VisibilityCohortError::ArithmeticOverflow {
                context: "tile pixel capacity",
            })?;
        if tile_area > self.max_pixels_per_tile {
            return Err(VisibilityCohortError::TilePixelOverflow {
                actual: tile_area,
                max: self.max_pixels_per_tile,
            });
        }
        Ok(tile_area)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisibilityBinResult {
    pub bins: Vec<TileMaterialBin>,
    pub batches: Vec<CohortDispatchBatch>,
    pub active_pixel_count: u32,
    pub skipped_empty_pixels: u32,
}

/// Group active pixels inside a single visibility tile into deterministic material-ID
/// cohort dispatch batches, enforcing `tile_area.min(max_pixels_per_tile)` bounds.
pub fn bin_visibility_tile(
    tile_x: u32,
    tile_y: u32,
    pixels: &[VisibilityPayload],
    config: &VisibilityBinConfig,
) -> Result<VisibilityBinResult, VisibilityCohortError> {
    let pixel_cap = config.validate()?.min(config.max_pixels_per_tile);
    if pixels.len() > pixel_cap {
        return Err(VisibilityCohortError::TilePixelOverflow {
            actual: pixels.len(),
            max: pixel_cap,
        });
    }
    let mut grouped: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let (mut active_pixel_count, mut skipped_empty_pixels) = (0u32, 0u32);
    for (idx, pixel) in pixels.iter().copied().enumerate() {
        if pixel.is_empty() {
            skipped_empty_pixels = skipped_empty_pixels.checked_add(1).ok_or(
                VisibilityCohortError::ArithmeticOverflow {
                    context: "skipped pixel counter",
                },
            )?;
            continue;
        }
        if pixel.material_id > config.max_material_id {
            return Err(VisibilityCohortError::InvalidMaterialId {
                material_id: pixel.material_id,
                max_material_id: config.max_material_id,
            });
        }
        let pixel_idx = u32::try_from(idx).map_err(|_| {
            VisibilityCohortError::ArithmeticOverflow {
                context: "pixel index",
            }
        })?;
        grouped.entry(pixel.material_id).or_default().push(pixel_idx);
        active_pixel_count = active_pixel_count.checked_add(1).ok_or(
            VisibilityCohortError::ArithmeticOverflow {
                context: "active pixel counter",
            },
        )?;
    }
    let mut bins = Vec::with_capacity(grouped.len());
    let mut batches = Vec::with_capacity(grouped.len());
    let mut cursor = 0u32;
    for (material_id, pixel_indices) in grouped {
        let pixel_count = u32::try_from(pixel_indices.len()).map_err(|_| {
            VisibilityCohortError::ArithmeticOverflow {
                context: "bin pixel count",
            }
        })?;
        let batch = CohortDispatchBatch {
            material_id,
            pixel_count,
            workgroups_x: pixel_count.div_ceil(config.threads_per_workgroup),
            pixel_offset: cursor,
        };
        cursor = cursor.checked_add(pixel_count).ok_or(
            VisibilityCohortError::ArithmeticOverflow {
                context: "pixel offset cursor",
            },
        )?;
        bins.push(TileMaterialBin {
            tile_x,
            tile_y,
            material_id,
            pixel_indices,
            cohort_batch: batch,
        });
        batches.push(batch);
    }
    Ok(VisibilityBinResult {
        bins,
        batches,
        active_pixel_count,
        skipped_empty_pixels,
    })
}

/// Match binned cohort dispatch batches to validated GPU [`CohortDescriptor`] records,
/// rejecting `EMPTY_MATERIAL_ID`, invalid descriptors, duplicates, and missing links.
pub fn match_cohort_descriptors<'a>(
    batches: &[CohortDispatchBatch],
    cohorts: &'a [CohortDescriptor],
) -> Result<Vec<(CohortDispatchBatch, &'a CohortDescriptor)>, VisibilityCohortError> {
    let mut by_material = BTreeMap::new();
    for cohort in cohorts {
        if cohort.matter_id == EMPTY_MATERIAL_ID {
            return Err(VisibilityCohortError::InvalidCohortDescriptor {
                material_id: cohort.matter_id,
            });
        }
        cohort
            .validate()
            .map_err(|_| VisibilityCohortError::InvalidCohortDescriptor {
                material_id: cohort.matter_id,
            })?;
        if by_material.insert(cohort.matter_id, cohort).is_some() {
            return Err(VisibilityCohortError::DuplicateCohortMaterial {
                material_id: cohort.matter_id,
            });
        }
    }
    let mut linked = Vec::with_capacity(batches.len());
    for &batch in batches {
        let desc = by_material
            .get(&batch.material_id)
            .copied()
            .ok_or(VisibilityCohortError::MissingCohortDescriptor {
                material_id: batch.material_id,
            })?;
        linked.push((batch, desc));
    }
    Ok(linked)
}
