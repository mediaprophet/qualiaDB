// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Host WAL adapter over `qualia_medical::dicom_ingest`.

pub use qualia_medical::dicom_ingest::{
    dicom_ingest_status, find_series_record, init_core3_dicom_worker, read_volume_bytes,
    series_records_snapshot, split_ingest_sync_with_wal, submit_dicom_ingest_with_wal,
    DicomBlobReader, DicomBlobStore, DicomIngestError, DicomSeriesRecord, WalAppendFn,
    BLOB_FILE_NAME, JOB_COMPLETE, JOB_FAILED, JOB_PENDING, MAX_SERIES_RECORDS,
};

use crate::NQuin;
use std::path::Path;

pub(super) fn append_quins_to_wal(path: &Path, quins: &[NQuin]) {
    if let Ok(mut wal) = crate::wal::WriteAheadLog::open(path) {
        for quin in quins {
            let _ = wal.append_mutation(quin);
        }
    }
}

/// Submit a `.dcm` path to Core 3 wired to the local `WriteAheadLog`.
pub fn submit_dicom_ingest(
    storage_root: &Path,
    source_path: &Path,
    patient_did_hash: u64,
) -> Result<u64, DicomIngestError> {
    submit_dicom_ingest_with_wal(storage_root, source_path, patient_did_hash, append_quins_to_wal)
}

/// Synchronous split-ingest wired to the local `WriteAheadLog`.
pub fn split_ingest_sync(
    storage_root: &Path,
    source_path: &Path,
    patient_did_hash: u64,
) -> Result<DicomSeriesRecord, DicomIngestError> {
    split_ingest_sync_with_wal(storage_root, source_path, patient_did_hash, append_quins_to_wal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_elem(group: u16, elem: u16, vr: &[u8; 2], val: &[u8], out: &mut Vec<u8>) {
        out.extend_from_slice(&group.to_le_bytes());
        out.extend_from_slice(&elem.to_le_bytes());
        out.extend_from_slice(vr);
        out.extend_from_slice(&(val.len() as u16).to_le_bytes());
        out.extend_from_slice(val);
    }

    fn synthetic_part10_slice() -> Vec<u8> {
        let mut bytes = vec![0u8; 128];
        bytes.extend_from_slice(b"DICM");
        push_elem(0x0002, 0x0010, b"UI", b"1.2.840.10008.1.2.1", &mut bytes);
        push_elem(0x0008, 0x0060, b"LO", b"CT", &mut bytes);
        push_elem(0x0020, 0x000E, b"UI", b"1.2.3", &mut bytes);
        push_elem(0x0028, 0x0010, b"US", &2u16.to_le_bytes(), &mut bytes);
        push_elem(0x0028, 0x0011, b"US", &2u16.to_le_bytes(), &mut bytes);
        let pixels = [10u8, 20, 30, 40];
        bytes.extend_from_slice(&[0xE0, 0x7F, 0x10, 0x00, b'O', b'B', 0x00, 0x00]);
        bytes.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&pixels);
        bytes
    }

    #[test]
    fn split_ingest_sync_appends_quins_to_wal() {
        let tmp = tempfile::TempDir::new().unwrap();
        let bytes = synthetic_part10_slice();
        let dcm_path = tmp.path().join("slice.dcm");
        std::fs::write(&dcm_path, &bytes).unwrap();
        let record = split_ingest_sync(tmp.path(), &dcm_path, crate::q_hash("did:patient:wal"))
            .expect("split_ingest_sync should succeed");
        assert!(record.blob_length > 0);
        let wal = tmp.path().join("qualia_global.wal");
        assert!(wal.exists(), "expected WAL file at {}", wal.display());
        assert!(std::fs::metadata(&wal).unwrap().len() > 0);
    }
}
