// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Medical imaging, DICOM Part-10 codecs/custody, reconstruction, and comorbidity evaluation.
//!
//! Extracted from `qualia-core-db::medical` as an acyclic workspace crate.
//! Non-portable DICOM/reconstruction modules stay gated to `#[cfg(not(target_arch = "wasm32"))]`;
//! `comorbidity_eval` remains available on both native and `wasm32`.

pub use qualia_core_types::{paraconsistent, q_hash, NQuin};

pub mod comorbidity_eval;
#[cfg(not(target_arch = "wasm32"))]
pub mod dicom;
#[cfg(not(target_arch = "wasm32"))]
pub mod dicom_part10;
#[cfg(not(target_arch = "wasm32"))]
pub mod dicom_geometry;
#[cfg(not(target_arch = "wasm32"))]
pub mod dicom_ingest;
#[cfg(not(target_arch = "wasm32"))]
pub mod dicom_source;
#[cfg(not(target_arch = "wasm32"))]
pub mod dicom_dataset;
#[cfg(not(target_arch = "wasm32"))]
pub mod dicom_frames;
#[cfg(not(target_arch = "wasm32"))]
pub mod dicom_codecs;
#[cfg(not(target_arch = "wasm32"))]
pub mod reconstruction;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod conformance_tests;
