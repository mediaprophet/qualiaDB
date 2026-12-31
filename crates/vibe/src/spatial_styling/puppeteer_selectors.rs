// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Relational cohort puppeteer selectors and physical modulation functions.
//!
//! Evaluates selectors such as:
//! `select [ ?entity a bio:Flora ; bio:branch_diameter ?d ] where { ?d < 0.015 }`
//! against a [`SpatialIndex`] in strictly ascending entity-ID order.

use crate::spatial_styling::cascade::{SignedProvTimestamp, SpecificityKey};
use crate::spatial_styling::fnv1a_64;
use crate::spatial_styling::spatial_index::{SpatialIndex, SpatialQueryError};
use std::collections::BTreeMap;

/// Comparison operator for cohort selector predicates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompareOp {
    Lt,
    Le,
    Eq,
    Ge,
    Gt,
}

impl CompareOp {
    pub fn eval(self, lhs: f32, rhs: f32) -> bool {
        match self {
            Self::Lt => lhs < rhs,
            Self::Le => lhs <= rhs,
            Self::Eq => (lhs - rhs).abs() <= 1e-6,
            Self::Ge => lhs >= rhs,
            Self::Gt => lhs > rhs,
        }
    }
}

/// Filter predicate evaluated against each indexed entity.
#[derive(Debug, Clone, PartialEq)]
pub enum SelectorPredicate {
    BranchDiameter { op: CompareOp, threshold_m: f32 },
    Cavity { op: CompareOp, threshold: f32 },
    DistanceToSurface { surface_tag: String, op: CompareOp, threshold_m: f32 },
    DistanceToClass { class_tag: String, op: CompareOp, threshold_m: f32 },
    ScalarAttr { key: String, op: CompareOp, threshold: f32 },
}

/// Physical field function lowered for each matched cohort entity.
#[derive(Debug, Clone, PartialEq)]
pub enum SpatialFunction {
    WickingGradient {
        surface_tag: String,
        low_m: f32,
        high_m: f32,
        base_moisture: f32,
    },
    ContactFoam {
        surface_tag: String,
        band_m: f32,
        wave_energy: f32,
    },
    WindFlutter {
        frequency_hz: f32,
        amplitude: f32,
    },
    SubsurfaceTransmittance {
        red_edge_boost: f32,
        absorption_coeff: f32,
    },
    CavityFactor,
}

/// Declarative relational cohort selector.
#[derive(Debug, Clone, PartialEq)]
pub struct CohortSelector {
    pub id: String,
    pub required_class: Option<String>,
    pub predicates: Vec<SelectorPredicate>,
    pub functions: BTreeMap<String, SpatialFunction>,
}

impl CohortSelector {
    /// Produce a [`SpecificityKey`] weighted by predicate count for cascade resolution.
    pub fn to_specificity_key(
        &self,
        explicit_id: u32,
        inherited_cascade: u32,
        prov_timestamp: SignedProvTimestamp,
    ) -> SpecificityKey {
        let class_rank = u32::from(self.required_class.is_some()) + self.predicates.len() as u32;
        SpecificityKey {
            explicit_id,
            cohort_class: class_rank,
            inherited_cascade,
            prov_timestamp,
        }
    }
}

/// Deterministic match record emitted for a qualifying entity.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectorMatch {
    pub entity_id: u64,
    pub entity_label: String,
    pub evaluated_fields: BTreeMap<String, f32>,
    pub specificity_predicate_count: u32,
}

/// Errors produced by selector validation or spatial queries.
#[derive(Debug, Clone, PartialEq)]
pub enum SelectorError {
    NonFiniteParameter(&'static str),
    InvalidEdgeOrder { edge0: f32, edge1: f32 },
    NegativeParameter(&'static str),
    Spatial(SpatialQueryError),
}

impl From<SpatialQueryError> for SelectorError {
    fn from(err: SpatialQueryError) -> Self {
        Self::Spatial(err)
    }
}

/// Standard Hermite `smoothstep(edge0, edge1, x)` rejecting non-finite inputs or invalid edges.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> Result<f32, SelectorError> {
    if !edge0.is_finite() || !edge1.is_finite() || !x.is_finite() {
        return Err(SelectorError::NonFiniteParameter("smoothstep"));
    }
    let diff = (edge1 as f64) - (edge0 as f64);
    if !diff.is_finite() || diff <= 1e-12 {
        return Err(SelectorError::InvalidEdgeOrder { edge0, edge1 });
    }
    let num = (x as f64) - (edge0 as f64);
    let ratio = num / diff;
    if !ratio.is_finite() {
        return Err(SelectorError::NonFiniteParameter("smoothstep"));
    }
    let t = ratio.clamp(0.0, 1.0) as f32;
    Ok(t * t * (3.0 - 2.0 * t))
}

/// Capillary wicking moisture gradient above a water surface (`base_moisture * (1 - smoothstep)`).
pub fn wicking_gradient(
    distance_m: f32,
    low_m: f32,
    high_m: f32,
    base_moisture: f32,
) -> Result<f32, SelectorError> {
    if !distance_m.is_finite() || !base_moisture.is_finite() {
        return Err(SelectorError::NonFiniteParameter("wicking_gradient"));
    }
    if base_moisture < 0.0 || base_moisture > 1.0 {
        return Err(SelectorError::NegativeParameter("base_moisture"));
    }
    let falloff = smoothstep(low_m, high_m, distance_m.abs())?;
    Ok((base_moisture * (1.0 - falloff)).clamp(0.0, 1.0))
}

/// Contact foam intensity near shoreline modulated by incident `wave_energy`.
pub fn contact_foam(distance_m: f32, band_m: f32, wave_energy: f32) -> Result<f32, SelectorError> {
    if !distance_m.is_finite() || !band_m.is_finite() || !wave_energy.is_finite() {
        return Err(SelectorError::NonFiniteParameter("contact_foam"));
    }
    if band_m <= 0.0 {
        return Err(SelectorError::NegativeParameter("band_m"));
    }
    if wave_energy < 0.0 {
        return Err(SelectorError::NegativeParameter("wave_energy"));
    }
    let proximity = 1.0 - smoothstep(0.0, band_m, distance_m.abs())?;
    Ok((proximity * wave_energy.clamp(0.0, 1.0)).clamp(0.0, 1.0))
}

/// Deterministic spatial-hash wind flutter oscillator for fine twigs and foliage.
pub fn wind_flutter(
    frequency_hz: f32,
    time_s: f32,
    entity_id: u64,
    amplitude: f32,
) -> Result<f32, SelectorError> {
    if !frequency_hz.is_finite() || !time_s.is_finite() || !amplitude.is_finite() {
        return Err(SelectorError::NonFiniteParameter("wind_flutter"));
    }
    if frequency_hz < 0.0 || amplitude < 0.0 {
        return Err(SelectorError::NegativeParameter("wind_flutter"));
    }
    let omega_t = core::f64::consts::TAU * (frequency_hz as f64) * (time_s as f64);
    if !omega_t.is_finite() || omega_t > f32::MAX as f64 {
        return Err(SelectorError::NonFiniteParameter("wind_flutter"));
    }
    let h = fnv1a_64(&entity_id.to_le_bytes());
    let phase = ((h & 0xFFFF) as f64 / 65_535.0) * core::f64::consts::TAU;
    let out = ((amplitude as f64) * (omega_t + phase).sin()) as f32;
    if !out.is_finite() {
        return Err(SelectorError::NonFiniteParameter("wind_flutter"));
    }
    Ok(out)
}

/// Beer-Lambert leaf/thin-shell subsurface transmittance with bounded red-edge boost.
pub fn subsurface_transmittance(
    red_edge_boost: f32,
    thickness_m: f32,
    absorption_coeff: f32,
) -> Result<f32, SelectorError> {
    if !red_edge_boost.is_finite() || !thickness_m.is_finite() || !absorption_coeff.is_finite() {
        return Err(SelectorError::NonFiniteParameter("subsurface_transmittance"));
    }
    if red_edge_boost < 0.0 || thickness_m < 0.0 || absorption_coeff < 0.0 {
        return Err(SelectorError::NegativeParameter("subsurface_transmittance"));
    }
    let base = (-absorption_coeff * thickness_m).exp();
    Ok((base * (1.0 + red_edge_boost)).clamp(0.0, 1.0))
}

/// Evaluate `selector` over `index` and return deterministic ascending-ID matches.
pub fn evaluate_selector(
    selector: &CohortSelector,
    index: &SpatialIndex,
    time_s: f32,
) -> Result<Vec<SelectorMatch>, SelectorError> {
    if !time_s.is_finite() {
        return Err(SelectorError::NonFiniteParameter("time_s"));
    }
    let mut matches = Vec::new();
    for entity in index.iter_entities() {
        if let Some(ref req) = selector.required_class {
            if !entity.class_tags.contains(req) {
                continue;
            }
        }
        let mut ok = true;
        for pred in &selector.predicates {
            ok = match pred {
                SelectorPredicate::BranchDiameter { op, threshold_m } => {
                    if !threshold_m.is_finite() {
                        return Err(SelectorError::NonFiniteParameter("threshold_m"));
                    }
                    entity
                        .branch_diameter_m
                        .is_some_and(|d| op.eval(d, *threshold_m))
                }
                SelectorPredicate::Cavity { op, threshold } => {
                    if !threshold.is_finite() {
                        return Err(SelectorError::NonFiniteParameter("threshold"));
                    }
                    op.eval(entity.cavity_factor, *threshold)
                }
                SelectorPredicate::DistanceToSurface {
                    surface_tag,
                    op,
                    threshold_m,
                } => {
                    if !threshold_m.is_finite() {
                        return Err(SelectorError::NonFiniteParameter("threshold_m"));
                    }
                    let dist = index.distance_to_surface(entity.id, surface_tag)?;
                    op.eval(dist, *threshold_m)
                }
                SelectorPredicate::DistanceToClass {
                    class_tag,
                    op,
                    threshold_m,
                } => {
                    if !threshold_m.is_finite() {
                        return Err(SelectorError::NonFiniteParameter("threshold_m"));
                    }
                    match index.distance_to_class(entity.id, class_tag)? {
                        Some(hit) => op.eval(hit.distance_m, *threshold_m),
                        None => false,
                    }
                }
                SelectorPredicate::ScalarAttr { key, op, threshold } => {
                    if !threshold.is_finite() {
                        return Err(SelectorError::NonFiniteParameter("threshold"));
                    }
                    entity
                        .scalar_attrs
                        .get(key)
                        .is_some_and(|&v| op.eval(v, *threshold))
                }
            };
            if !ok {
                break;
            }
        }
        if !ok {
            continue;
        }
        let mut evaluated_fields = BTreeMap::new();
        for (name, func) in &selector.functions {
            let val = match func {
                SpatialFunction::WickingGradient {
                    surface_tag,
                    low_m,
                    high_m,
                    base_moisture,
                } => {
                    let dist = index.distance_to_surface(entity.id, surface_tag)?;
                    wicking_gradient(dist, *low_m, *high_m, *base_moisture)?
                }
                SpatialFunction::ContactFoam {
                    surface_tag,
                    band_m,
                    wave_energy,
                } => {
                    let dist = index.distance_to_surface(entity.id, surface_tag)?;
                    contact_foam(dist, *band_m, *wave_energy)?
                }
                SpatialFunction::WindFlutter {
                    frequency_hz,
                    amplitude,
                } => wind_flutter(*frequency_hz, time_s, entity.id, *amplitude)?,
                SpatialFunction::SubsurfaceTransmittance {
                    red_edge_boost,
                    absorption_coeff,
                } => subsurface_transmittance(*red_edge_boost, entity.thickness_m, *absorption_coeff)?,
                SpatialFunction::CavityFactor => entity.cavity_factor,
            };
            evaluated_fields.insert(name.clone(), val);
        }
        matches.push(SelectorMatch {
            entity_id: entity.id,
            entity_label: entity.label.clone(),
            evaluated_fields,
            specificity_predicate_count: selector.predicates.len() as u32,
        });
    }
    Ok(matches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spatial_styling::spatial_index::{SpatialEntity, SurfacePlane};

    #[test]
    fn flora_branch_diameter_and_spatial_functions_match_deterministically() {
        let mut idx = SpatialIndex::new();
        idx.register_surface(
            SurfacePlane::normalized("env:WaterSurface", [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]).unwrap(),
        )
        .unwrap();
        let make_flora = |id, y, diam, thick| SpatialEntity {
            id,
            label: format!("flora_{id}"),
            class_tags: ["bio:Flora".to_string()].into_iter().collect(),
            position: [0.0, y, 0.0],
            branch_diameter_m: Some(diam),
            cavity_factor: 0.2,
            thickness_m: thick,
            scalar_attrs: BTreeMap::new(),
        };
        idx.insert_entity(make_flora(30, 0.1, 0.010, 0.002)).unwrap();
        idx.insert_entity(make_flora(10, 0.8, 0.012, 0.003)).unwrap();
        idx.insert_entity(make_flora(20, 0.2, 0.045, 0.020)).unwrap();

        let mut functions = BTreeMap::new();
        functions.insert(
            "moisture".into(),
            SpatialFunction::WickingGradient {
                surface_tag: "env:WaterSurface".into(),
                low_m: 0.0,
                high_m: 0.6,
                base_moisture: 0.9,
            },
        );
        functions.insert(
            "foam".into(),
            SpatialFunction::ContactFoam {
                surface_tag: "env:WaterSurface".into(),
                band_m: 0.25,
                wave_energy: 0.8,
            },
        );
        functions.insert(
            "flutter".into(),
            SpatialFunction::WindFlutter {
                frequency_hz: 2.5,
                amplitude: 0.15,
            },
        );
        functions.insert(
            "sss".into(),
            SpatialFunction::SubsurfaceTransmittance {
                red_edge_boost: 0.35,
                absorption_coeff: 120.0,
            },
        );
        let sel = CohortSelector {
            id: "fine_twigs".into(),
            required_class: Some("bio:Flora".into()),
            predicates: vec![SelectorPredicate::BranchDiameter {
                op: CompareOp::Lt,
                threshold_m: 0.015,
            }],
            functions,
        };
        let hits = evaluate_selector(&sel, &idx, 0.25).unwrap();
        assert_eq!(hits.iter().map(|h| h.entity_id).collect::<Vec<_>>(), vec![10, 30]);
        assert_eq!(hits[0].evaluated_fields["moisture"], 0.0);
        assert!(hits[1].evaluated_fields["moisture"] > 0.7);
        assert!(hits[1].evaluated_fields["foam"] > 0.0);
        assert!(hits[1].evaluated_fields["sss"] > 0.0 && hits[1].evaluated_fields["sss"] <= 1.0);
        assert_eq!(evaluate_selector(&sel, &idx, 0.25).unwrap(), hits);
        assert!(smoothstep(0.5, 0.5, 0.5).is_err());
        assert!(matches!(
            smoothstep(1.0, 0.0, 0.3),
            Err(SelectorError::InvalidEdgeOrder { .. })
        ));
        let huge = smoothstep(-3e38, 3e38, 3e38).unwrap();
        assert!(huge.is_finite() && (huge - 1.0).abs() < 1e-6);
    }
}
