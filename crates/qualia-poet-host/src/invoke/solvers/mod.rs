//! Solver expose seams — number theory, special functions, interpolation,
//! calculus, transforms, geometric algebra, and fuzzy query membership functions.

pub mod fuzzy_and_transforms;
pub mod number_theory;
pub mod special_functions_and_interpolation;

pub use fuzzy_and_transforms::*;
pub use number_theory::*;
pub use special_functions_and_interpolation::*;
