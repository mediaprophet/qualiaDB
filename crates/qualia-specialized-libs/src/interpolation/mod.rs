// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

pub mod least_squares;

pub use least_squares::{poly_eval, poly_fit};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterpolationError {
    /// Fewer points than the method needs, or x/y length mismatch.
    InsufficientData,
    /// Two sample nodes share an x (interpolant undefined).
    DuplicateNodes,
    /// Requested fit degree >= number of points, or otherwise invalid.
    InvalidDegree,
    /// The linear system was singular / rank-deficient.
    Singular,
}

impl core::fmt::Display for InterpolationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            InterpolationError::InsufficientData => write!(f, "insufficient interpolation data"),
            InterpolationError::DuplicateNodes => write!(f, "duplicate interpolation nodes"),
            InterpolationError::InvalidDegree => write!(f, "invalid fit degree"),
            InterpolationError::Singular => write!(f, "singular linear system"),
        }
    }
}

impl std::error::Error for InterpolationError {}
