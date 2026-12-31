// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `medical` facade re-exporting `qualia-medical` alongside WAL-wired ingest adapters.

pub use qualia_medical::comorbidity_eval;
#[cfg(not(target_arch = "wasm32"))]
pub use qualia_medical::dicom;
#[cfg(not(target_arch = "wasm32"))]
pub use qualia_medical::dicom_codecs;
#[cfg(not(target_arch = "wasm32"))]
pub use qualia_medical::dicom_dataset;
#[cfg(not(target_arch = "wasm32"))]
pub use qualia_medical::dicom_frames;
#[cfg(not(target_arch = "wasm32"))]
pub use qualia_medical::dicom_geometry;
#[cfg(not(target_arch = "wasm32"))]
pub mod dicom_ingest;
#[cfg(not(target_arch = "wasm32"))]
pub use qualia_medical::dicom_part10;
#[cfg(not(target_arch = "wasm32"))]
pub mod dicom_source;
#[cfg(not(target_arch = "wasm32"))]
pub use qualia_medical::reconstruction;
