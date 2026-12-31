// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Top-down `.hmc` environmental cascade (`RootWorld -> RegionRoom -> NestedObject`)
//! locking a root `ACEScg` + `AgX` colorimetric contract and peak-nit ceiling, gated by
//! SHACL Shadow-Boundary Membranes, with signed W3C PROV tie-breaking (`§8.7`).

pub mod resolve;
pub mod types;

pub use resolve::resolve_cascade;
pub use types::{
    CascadeError, CascadeNode, ColorimetricContract, DisplayTransform, HmcStyleScope,
    ProvSignatureAlgorithm, ProvSignatureVerifier, RejectAllProvVerifier, ResolvedCascade,
    ResolvedProperty, SignedProvTimestamp, SpecificityKey, StyleDeclaration, StyleProperty,
    StyleValue, WorkingColorSpace, MAX_CASCADE_DEPTH, MAX_PEAK_NITS,
};
