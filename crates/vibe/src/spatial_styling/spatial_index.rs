// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Deterministic relational spatial index for cohort puppeteer queries.
//!
//! Stores entities and reference planes in ordered `BTreeMap` collections so
//! distance queries, cavity scans, and nearest-class tie-breaks are identical
//! across platforms and runs.

use std::collections::{BTreeMap, BTreeSet};

/// A spatial entity indexed for relational cohort queries.
#[derive(Debug, Clone, PartialEq)]
pub struct SpatialEntity {
    pub id: u64,
    pub label: String,
    pub class_tags: BTreeSet<String>,
    pub position: [f32; 3],
    pub branch_diameter_m: Option<f32>,
    pub cavity_factor: f32,
    pub thickness_m: f32,
    pub scalar_attrs: BTreeMap<String, f32>,
}

/// Named reference plane (e.g., `env:WaterSurface` or cavern floor).
#[derive(Debug, Clone, PartialEq)]
pub struct SurfacePlane {
    pub tag: String,
    pub origin: [f32; 3],
    pub normal: [f32; 3],
}

impl SurfacePlane {
    /// Validate and unit-normalize the plane normal.
    pub fn normalized(
        tag: impl Into<String>,
        origin: [f32; 3],
        normal: [f32; 3],
    ) -> Result<Self, SpatialQueryError> {
        if !origin.iter().all(|v| v.is_finite()) || !normal.iter().all(|v| v.is_finite()) {
            return Err(SpatialQueryError::NonFiniteCoordinate);
        }
        let (nx, ny, nz) = (normal[0] as f64, normal[1] as f64, normal[2] as f64);
        let len_sq = nx * nx + ny * ny + nz * nz;
        if !len_sq.is_finite() || len_sq <= 1e-24 {
            return Err(SpatialQueryError::DegenerateNormal);
        }
        let inv_len = 1.0 / len_sq.sqrt();
        Ok(Self {
            tag: tag.into(),
            origin,
            normal: [(nx * inv_len) as f32, (ny * inv_len) as f32, (nz * inv_len) as f32],
        })
    }

    /// Signed distance from `point` to this plane computed in `f64`, rejecting non-finite overflow.
    pub fn signed_distance_checked(&self, point: [f32; 3]) -> Result<f32, SpatialQueryError> {
        let d = ((point[0] as f64) - (self.origin[0] as f64)) * (self.normal[0] as f64)
            + ((point[1] as f64) - (self.origin[1] as f64)) * (self.normal[1] as f64)
            + ((point[2] as f64) - (self.origin[2] as f64)) * (self.normal[2] as f64);
        let out = d as f32;
        if !d.is_finite() || !out.is_finite() {
            return Err(SpatialQueryError::NonFiniteCoordinate);
        }
        Ok(out)
    }

    /// Signed distance from `point` to this plane along its unit normal.
    pub fn signed_distance(&self, point: [f32; 3]) -> f32 {
        (((point[0] as f64) - (self.origin[0] as f64)) * (self.normal[0] as f64)
            + ((point[1] as f64) - (self.origin[1] as f64)) * (self.normal[1] as f64)
            + ((point[2] as f64) - (self.origin[2] as f64)) * (self.normal[2] as f64)) as f32
    }
}

/// Nearest-entity hit returned by [`SpatialIndex::distance_to_class`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceHit {
    pub target_id: u64,
    pub distance_m: f32,
}

/// Fail-closed validation and lookup errors for [`SpatialIndex`].
#[derive(Debug, Clone, PartialEq)]
pub enum SpatialQueryError {
    NonFiniteCoordinate,
    DegenerateNormal,
    InvalidRange { field: &'static str, value: f32 },
    EntityNotFound(u64),
    SurfaceNotFound(String),
}

/// Ordered spatial index backing deterministic cohort selection.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpatialIndex {
    entities: BTreeMap<u64, SpatialEntity>,
    surfaces: BTreeMap<String, SurfacePlane>,
}

impl SpatialIndex {
    /// Create an empty deterministic spatial index.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert or replace an entity after fail-closed validation.
    pub fn insert_entity(&mut self, entity: SpatialEntity) -> Result<(), SpatialQueryError> {
        if !entity.position.iter().all(|v| v.is_finite()) {
            return Err(SpatialQueryError::NonFiniteCoordinate);
        }
        if let Some(d) = entity.branch_diameter_m {
            if !d.is_finite() || d < 0.0 {
                return Err(SpatialQueryError::InvalidRange {
                    field: "branch_diameter_m",
                    value: d,
                });
            }
        }
        if !entity.cavity_factor.is_finite() || !(0.0..=1.0).contains(&entity.cavity_factor) {
            return Err(SpatialQueryError::InvalidRange {
                field: "cavity_factor",
                value: entity.cavity_factor,
            });
        }
        if !entity.thickness_m.is_finite() || entity.thickness_m < 0.0 {
            return Err(SpatialQueryError::InvalidRange {
                field: "thickness_m",
                value: entity.thickness_m,
            });
        }
        for &v in entity.scalar_attrs.values() {
            if !v.is_finite() {
                return Err(SpatialQueryError::NonFiniteCoordinate);
            }
        }
        self.entities.insert(entity.id, entity);
        Ok(())
    }

    /// Register a normalized reference surface plane.
    pub fn register_surface(&mut self, surface: SurfacePlane) -> Result<(), SpatialQueryError> {
        let norm = SurfacePlane::normalized(surface.tag, surface.origin, surface.normal)?;
        self.surfaces.insert(norm.tag.clone(), norm);
        Ok(())
    }

    /// Lookup an entity by ID.
    pub fn entity(&self, id: u64) -> Option<&SpatialEntity> {
        self.entities.get(&id)
    }

    /// Iterate all entities in strictly ascending ID order.
    pub fn iter_entities(&self) -> impl Iterator<Item = &SpatialEntity> {
        self.entities.values()
    }

    /// Total indexed entity count.
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    /// Returns `true` if no entities are indexed.
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    /// Signed distance from `entity_id` to named reference surface.
    pub fn signed_distance_to_surface(
        &self,
        entity_id: u64,
        surface_tag: &str,
    ) -> Result<f32, SpatialQueryError> {
        let entity = self
            .entities
            .get(&entity_id)
            .ok_or(SpatialQueryError::EntityNotFound(entity_id))?;
        let surface = self
            .surfaces
            .get(surface_tag)
            .ok_or_else(|| SpatialQueryError::SurfaceNotFound(surface_tag.to_string()))?;
        surface.signed_distance_checked(entity.position)
    }

    /// Unsigned perpendicular distance from `entity_id` to named reference surface.
    pub fn distance_to_surface(
        &self,
        entity_id: u64,
        surface_tag: &str,
    ) -> Result<f32, SpatialQueryError> {
        Ok(self.signed_distance_to_surface(entity_id, surface_tag)?.abs())
    }

    /// Nearest entity belonging to `target_class` (deterministic lowest-ID tie-break).
    pub fn distance_to_class(
        &self,
        entity_id: u64,
        target_class: &str,
    ) -> Result<Option<DistanceHit>, SpatialQueryError> {
        let src = self
            .entities
            .get(&entity_id)
            .ok_or(SpatialQueryError::EntityNotFound(entity_id))?;
        let mut best: Option<DistanceHit> = None;
        for cand in self.entities.values() {
            if cand.id == entity_id || !cand.class_tags.contains(target_class) {
                continue;
            }
            let dx = (cand.position[0] as f64) - (src.position[0] as f64);
            let dy = (cand.position[1] as f64) - (src.position[1] as f64);
            let dz = (cand.position[2] as f64) - (src.position[2] as f64);
            let dist_f64 = (dx * dx + dy * dy + dz * dz).sqrt();
            let dist = dist_f64 as f32;
            if !dist_f64.is_finite() || !dist.is_finite() {
                return Err(SpatialQueryError::NonFiniteCoordinate);
            }
            let replace = match best {
                None => true,
                Some(b) => dist < b.distance_m, // ascending BTreeMap order guarantees lowest ID wins ties
            };
            if replace {
                best = Some(DistanceHit {
                    target_id: cand.id,
                    distance_m: dist,
                });
            }
        }
        Ok(best)
    }

    /// Return all entities with `cavity_factor >= min_cavity` sorted by ascending ID.
    pub fn entities_with_cavity(&self, min_cavity: f32) -> Result<Vec<&SpatialEntity>, SpatialQueryError> {
        if !min_cavity.is_finite() || !(0.0..=1.0).contains(&min_cavity) {
            return Err(SpatialQueryError::InvalidRange {
                field: "min_cavity",
                value: min_cavity,
            });
        }
        Ok(self
            .entities
            .values()
            .filter(|e| e.cavity_factor >= min_cavity)
            .collect())
    }

    /// Return all entities carrying `class_tag` sorted by ascending ID.
    pub fn entities_in_class(&self, class_tag: &str) -> Vec<&SpatialEntity> {
        self.entities
            .values()
            .filter(|e| e.class_tags.contains(class_tag))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_distance_cavity_and_tiebreak_are_deterministic() {
        let mut idx = SpatialIndex::new();
        idx.register_surface(SurfacePlane::normalized("env:WaterSurface", [0.0, 0.0, 0.0], [0.0, 2.0, 0.0]).unwrap())
            .unwrap();
        let make = |id, pos, cls: &str, cav| SpatialEntity {
            id,
            label: format!("e{id}"),
            class_tags: [cls.to_string()].into_iter().collect(),
            position: pos,
            branch_diameter_m: None,
            cavity_factor: cav,
            thickness_m: 0.1,
            scalar_attrs: BTreeMap::new(),
        };
        idx.insert_entity(make(10, [0.0, 1.5, 0.0], "env:Rock", 0.8)).unwrap();
        idx.insert_entity(make(5, [3.0, 1.5, 0.0], "env:WaterSurface", 0.0)).unwrap();
        idx.insert_entity(make(2, [-3.0, 1.5, 0.0], "env:WaterSurface", 0.0)).unwrap();

        assert!((idx.distance_to_surface(10, "env:WaterSurface").unwrap() - 1.5).abs() < 1e-6);
        let hit = idx.distance_to_class(10, "env:WaterSurface").unwrap().unwrap();
        assert_eq!(hit.target_id, 2); // deterministic lowest-ID tie-break
        assert!((hit.distance_m - 3.0).abs() < 1e-6);
        assert_eq!(idx.entities_with_cavity(0.5).unwrap().len(), 1);
        assert!(matches!(
            SurfacePlane::normalized("bad", [0.0; 3], [0.0; 3]),
            Err(SpatialQueryError::DegenerateNormal)
        ));
        let large = SurfacePlane::normalized("large", [0.0; 3], [1e20, 0.0, 0.0]).unwrap();
        assert_eq!(large.normal, [1.0, 0.0, 0.0]);
        idx.insert_entity(make(99, [f32::MAX, 0.0, 0.0], "env:WaterSurface", 0.0)).unwrap();
        idx.insert_entity(make(100, [-f32::MAX, 0.0, 0.0], "env:Rock", 0.0)).unwrap();
        assert!(matches!(
            idx.distance_to_class(100, "env:WaterSurface"),
            Err(SpatialQueryError::NonFiniteCoordinate)
        ));
    }
}
