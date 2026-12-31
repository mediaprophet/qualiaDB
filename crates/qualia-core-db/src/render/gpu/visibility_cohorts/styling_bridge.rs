// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Host bridge binding material cohort IDs to `vibe::spatial_styling` colorimetric
//! contracts (`ACEScg` + `AgX` + peak-nit ceiling) and validated `OpenPbrSlabStack`
//! energy budgets before GPU dispatch.

use std::collections::BTreeMap;

use vibe::spatial_styling::{
    ColorimetricContract, EnergyBudgetReport, OpenPbrSlabStack, SpecificityKey,
};

use crate::render::gpu::CohortDescriptor;

use super::core::{match_cohort_descriptors, CohortDispatchBatch};
use super::{VisibilityCohortError, EMPTY_MATERIAL_ID, MAX_PACKED_MATERIAL_ID};

/// Validated spatial-styling material record bound to a packed visibility cohort ID.
#[derive(Clone, Debug, PartialEq)]
pub struct CohortMaterialEntry {
    pub material_id: u32,
    pub scope_id: String,
    pub colorimetric: ColorimetricContract,
    pub slab_stack: OpenPbrSlabStack,
    pub energy_report: EnergyBudgetReport,
    pub specificity: Option<SpecificityKey>,
}

/// Dispatch-ready cohort link combining compute batch, structural descriptor, and
/// validated `vibe::spatial_styling` material entry.
#[derive(Clone, Copy, Debug)]
pub struct BoundCohortDispatch<'a> {
    pub batch: CohortDispatchBatch,
    pub descriptor: &'a CohortDescriptor,
    pub material: &'a CohortMaterialEntry,
}

/// Parse raw colorimetric metadata tokens under a locked root `ACEScg` + `AgX` contract.
pub fn parse_locked_colorimetric_contract(
    root: &ColorimetricContract,
    scope_id: &str,
    working_space: &str,
    display_transform: &str,
    peak_nits: f32,
) -> Result<ColorimetricContract, VisibilityCohortError> {
    if scope_id.trim().is_empty() {
        return Err(VisibilityCohortError::InvalidConfig {
            reason: "cohort scope_id must not be empty",
        });
    }
    root.validate()
        .map_err(|e| VisibilityCohortError::ColorimetricContractViolation {
            material_id: None,
            scope_id: scope_id.to_string(),
            detail: format!("invalid root colorimetric contract: {e:?}"),
        })?;
    if working_space != "ACEScg" {
        return Err(VisibilityCohortError::ColorimetricContractViolation {
            material_id: None,
            scope_id: scope_id.to_string(),
            detail: format!("working_space `{working_space}` rejected; locked to `ACEScg`"),
        });
    }
    if display_transform != "AgX" {
        return Err(VisibilityCohortError::ColorimetricContractViolation {
            material_id: None,
            scope_id: scope_id.to_string(),
            detail: format!("display_transform `{display_transform}` rejected; locked to `AgX`"),
        });
    }
    let candidate = ColorimetricContract::new(peak_nits).map_err(|e| {
        VisibilityCohortError::ColorimetricContractViolation {
            material_id: None,
            scope_id: scope_id.to_string(),
            detail: format!("{e:?}"),
        }
    })?;
    root.verify_child_override(&candidate, scope_id)
        .map_err(|e| VisibilityCohortError::ColorimetricContractViolation {
            material_id: None,
            scope_id: scope_id.to_string(),
            detail: format!("{e:?}"),
        })?;
    Ok(candidate)
}

/// Deterministic registry bridging visibility-buffer material cohort IDs to validated
/// `vibe::spatial_styling` colorimetric contracts and OpenPBR slab stacks.
#[derive(Clone, Debug, PartialEq)]
pub struct CohortMaterialBinding {
    root_contract: ColorimetricContract,
    entries: BTreeMap<u32, CohortMaterialEntry>,
}

impl CohortMaterialBinding {
    /// Construct a binding table locked to a validated root `ACEScg` + `AgX` contract.
    pub fn new(root_contract: ColorimetricContract) -> Result<Self, VisibilityCohortError> {
        root_contract.validate().map_err(|e| {
            VisibilityCohortError::ColorimetricContractViolation {
                material_id: None,
                scope_id: "root".to_string(),
                detail: format!("{e:?}"),
            }
        })?;
        Ok(Self {
            root_contract,
            entries: BTreeMap::new(),
        })
    }

    #[inline]
    pub fn root_contract(&self) -> ColorimetricContract {
        self.root_contract
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[inline]
    pub fn get(&self, material_id: u32) -> Option<&CohortMaterialEntry> {
        self.entries.get(&material_id)
    }

    /// Register a material cohort binding after enforcing ID bounds, uniqueness,
    /// `ACEScg`/`AgX`/peak-nit lock, and OpenPBR energy-conservation invariants.
    pub fn register_material(
        &mut self,
        material_id: u32,
        scope_id: impl Into<String>,
        contract_override: Option<ColorimetricContract>,
        slab_stack: OpenPbrSlabStack,
    ) -> Result<&CohortMaterialEntry, VisibilityCohortError> {
        self.register_material_with_specificity(
            material_id,
            scope_id,
            contract_override,
            slab_stack,
            None,
        )
    }

    /// Same as [`Self::register_material`], carrying an optional cascade [`SpecificityKey`].
    pub fn register_material_with_specificity(
        &mut self,
        material_id: u32,
        scope_id: impl Into<String>,
        contract_override: Option<ColorimetricContract>,
        slab_stack: OpenPbrSlabStack,
        specificity: Option<SpecificityKey>,
    ) -> Result<&CohortMaterialEntry, VisibilityCohortError> {
        if material_id == EMPTY_MATERIAL_ID {
            return Err(VisibilityCohortError::EmptyMaterialDraw);
        }
        if material_id > MAX_PACKED_MATERIAL_ID {
            return Err(VisibilityCohortError::InvalidMaterialId {
                material_id,
                max_material_id: MAX_PACKED_MATERIAL_ID,
            });
        }
        if self.entries.contains_key(&material_id) {
            return Err(VisibilityCohortError::DuplicateCohortMaterial { material_id });
        }
        let scope_id = scope_id.into();
        if scope_id.trim().is_empty() {
            return Err(VisibilityCohortError::InvalidConfig {
                reason: "cohort scope_id must not be empty",
            });
        }
        let colorimetric = match contract_override {
            Some(child) => {
                self.root_contract
                    .verify_child_override(&child, &scope_id)
                    .map_err(|e| VisibilityCohortError::ColorimetricContractViolation {
                        material_id: Some(material_id),
                        scope_id: scope_id.clone(),
                        detail: format!("{e:?}"),
                    })?;
                child
            }
            None => self.root_contract,
        };
        let energy_report = slab_stack.validate_energy_conservation().map_err(|e| {
            VisibilityCohortError::OpenPbrValidation {
                material_id,
                detail: format!("{e:?}"),
            }
        })?;
        self.entries.insert(
            material_id,
            CohortMaterialEntry {
                material_id,
                scope_id,
                colorimetric,
                slab_stack,
                energy_report,
                specificity,
            },
        );
        Ok(self
            .entries
            .get(&material_id)
            .expect("inserted cohort material entry"))
    }

    /// Link binned compute batches to both validated [`CohortDescriptor`] records and
    /// registered [`CohortMaterialEntry`] spatial-styling bindings, failing closed on any gap.
    pub fn bind_batches<'a>(
        &'a self,
        batches: &[CohortDispatchBatch],
        cohorts: &'a [CohortDescriptor],
    ) -> Result<Vec<BoundCohortDispatch<'a>>, VisibilityCohortError> {
        self.root_contract.validate().map_err(|e| {
            VisibilityCohortError::ColorimetricContractViolation {
                material_id: None,
                scope_id: "root".to_string(),
                detail: format!("{e:?}"),
            }
        })?;
        let matched = match_cohort_descriptors(batches, cohorts)?;
        let mut bound = Vec::with_capacity(matched.len());
        for (batch, descriptor) in matched {
            let material = self.entries.get(&batch.material_id).ok_or(
                VisibilityCohortError::MissingMaterialBinding {
                    material_id: batch.material_id,
                },
            )?;
            bound.push(BoundCohortDispatch {
                batch,
                descriptor,
                material,
            });
        }
        Ok(bound)
    }
}
