// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Host WAL adapter over `qualia_medical::dicom_source`.

pub use qualia_medical::dicom_source::{
    archive_part10_source, source_for_record, split_ingest_sync_with_source_wal, AcquisitionView,
    DicomIngestWithSource, DicomSourceArtifact, DicomSourceBudget, DicomSourceError, RetainedDicom,
};

use super::dicom_ingest::{append_quins_to_wal, DicomIngestError};
use std::path::Path;

/// Ingest admitted original bytes unchanged and append semantic `NQuin`s to the local `WriteAheadLog`.
pub fn split_ingest_sync_with_source(
    storage_root: &Path,
    source_path: &Path,
    patient_did_hash: u64,
    budget: DicomSourceBudget,
) -> Result<DicomIngestWithSource, DicomIngestError> {
    split_ingest_sync_with_source_wal(
        storage_root,
        source_path,
        patient_did_hash,
        budget,
        append_quins_to_wal,
    )
}
