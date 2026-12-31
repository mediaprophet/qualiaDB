// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Preserves moral and material interests of the author (UDHR Art. 27(2), ICESCR Art. 15(1)(c)).

//! Acyclic Wave 2 core of `chemistry_modeling` extracted from `qualia-core-db`.
//!
//! Houses pure quantum chemistry (basis sets, integrals, SCF, DFT), chemical kinetics,
//! molecular properties, structural weights, error/metric/value types with zero dependency
//! on `qualia-core-db` storage or runtime manager libraries. Host manager adapters
//! (`ChemistryModelingLibrary`, `MolecularSimulator`, `molecular_dynamics`) remain in
//! `qualia-core-db::specialized_libs::chemistry_modeling`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub mod basis_set;
pub mod dft;
pub mod integrals;
pub mod scf;

mod errors;
mod kinetics;
mod metrics;
mod properties;
mod quantum;
mod structure;
mod types;

pub use errors::*;
pub use kinetics::*;
pub use metrics::*;
pub use properties::*;
pub use quantum::*;
pub use structure::*;
pub use types::*;
