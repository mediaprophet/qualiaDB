//! Chemistry Modeling Library - Molecular Simulation and Chemical Analysis
//!
//! Core acyclic quantum chemistry, kinetics, property prediction, structure weights,
//! and value types live in `qualia_specialized_libs::chemistry_modeling` (Wave 2 extraction,
//! `OPT-BLD-04`). This module retains the thin host-adapter layer wiring `LinearAlgebraLibrary`,
//! `StatisticalComputingLibrary`, `CsdManager`, and `ZnsZoneManager` and re-exports the full
//! public surface for 100% path compatibility.

use super::linear_algebra::LinearAlgebraLibrary;
use super::statistical_computing::StatisticalComputingLibrary;
use qualia_storage_primitives::csd_storage::CsdManager;
use qualia_storage_primitives::zns_storage::ZnsZoneManager;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub use qualia_specialized_libs::chemistry_modeling::{
    basis_set, dft, integrals, scf,
};
pub use qualia_specialized_libs::chemistry_modeling::*;

/// Real molecular-dynamics engine (Lennard-Jones force field + velocity-Verlet
/// integrator) backing `run_molecular_dynamics`.
pub mod molecular_dynamics;

/// `ChemistryModelingLibrary` manager struct and its methods.
mod library;
/// Molecular-dynamics simulator (force fields, integrators, interactions).
mod simulation;

pub use library::*;
pub use simulation::*;

#[cfg(test)]
mod tests;
