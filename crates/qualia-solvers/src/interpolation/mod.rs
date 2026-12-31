//! **Interpolation & function approximation** (Gap analysis §3.7).
//!
//! * [`lagrange`] — Lagrange and Newton divided-difference polynomial interpolation.
//! * [`spline`] — natural cubic spline (tridiagonal Thomas solve) and linear interpolation.
//! * [`least_squares`] — polynomial least-squares fit via the normal equations.
//!
//! Fail-closed ([`InterpolationError`]): empty/mismatched data, duplicate nodes, an
//! over-high fit degree, or a singular system return an error rather than a fabricated
//! curve.

pub mod lagrange;
pub use qualia_specialized_libs::interpolation::{least_squares, InterpolationError};
pub mod spline;

pub use lagrange::{lagrange_eval, newton_coefficients, newton_eval};
pub use least_squares::{poly_eval, poly_fit};
pub use spline::{linear_interp, CubicSpline};
