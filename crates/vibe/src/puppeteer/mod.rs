//! Hierarchical "Puppeteer" Instructive Direction Envelopes, Structural Cohort
//! Selectors, and Correlated Wind Multi-Physics Field ABI & Lowering.
//!
//! Implements Subsystem 4 (`CohortDescriptor`), Subsystem 5 (`FluidPressureField`),
//! and Subsystem 7 (`InstructiveDirectionEnvelope` in `aura` / `pulse` modes) for
//! VibeScript (`vibe-0.1`), producing zero-copy binary parcels matching Etalon
//! WGSL `std430` storage/uniform buffers byte-for-byte.

pub mod abi;
pub mod lower;
pub mod lower_direction;
pub mod nomenclature;
pub mod value_eval;
#[cfg(test)]
mod tests;

pub use abi::{
    CohortDescriptor, CohortFlags, DirectionMode, FluidPressureField,
    InstructiveDirectionEnvelope, ALL_COHORTS_MASK,
};
pub use lower::{lower_cohort_decl, lower_program, lower_wind_field_decl, PuppeteerBundle};
pub use lower_direction::lower_direction_decl;
pub use nomenclature::{scan_nomenclature, NomenclatureWarning};
pub use value_eval::eval_static_expr;

use crate::check::check_program;
use crate::error::Diagnostic;
use crate::parse::parse_program;

/// Parse, typecheck, and lower a VibeScript program containing Puppeteer
/// declarations directly into frozen cross-agent ABI structs.
pub fn compile_puppeteer_program(src: &str) -> Result<PuppeteerBundle, Diagnostic> {
    let program = parse_program(src)?;
    check_program(&program)?;
    lower_program(&program)
}
