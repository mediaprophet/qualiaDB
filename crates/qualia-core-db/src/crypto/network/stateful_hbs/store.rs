//! Monotonic, crash-safe leaf-index persistence for stateful hash-based signatures.
//!
//! Guarantees pre-sign atomic durability: `reserve_next_index` MUST durably
//! advance and flush `next_index` BEFORE returning the reserved leaf index so
//! a crash mid-signing can never cause one-time signature (OTS) leaf reuse.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use crate::crypto::network::errors::CryptoError;

/// Abstract monotonic leaf-index persistence store (native file-backed or WASM-compatible).
pub trait MonotonicLeafStore {
    /// Returns the next unused leaf index (0-based).
    fn current_index(&self) -> Result<u64, CryptoError>;

    /// Atomically verifies `current_index >= expected_min_index` (rollback guard)
    /// and `current_index < max_leaves` (exhaustion guard), persists `current_index + 1`
    /// durably, and returns the reserved leaf index.
    fn reserve_next_index(
        &mut self,
        expected_min_index: u64,
        max_leaves: u64,
    ) -> Result<u64, CryptoError>;
}

/// Crash-safe filesystem-backed monotonic leaf store using atomic temp-file + fsync + rename.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct FileMonotonicLeafStore {
    dir: std::path::PathBuf,
    state_path: std::path::PathBuf,
    cached_index: u64,
}

#[cfg(not(target_arch = "wasm32"))]
const STATE_MAGIC: [u8; 8] = *b"QHBSIDX1";
#[cfg(not(target_arch = "wasm32"))]
const STATE_LEN: usize = 8 + 8 + 32; // magic(8) || next_index(8) || blake3_tag(32)

#[cfg(not(target_arch = "wasm32"))]
impl FileMonotonicLeafStore {
    fn encode_record(next_index: u64) -> [u8; STATE_LEN] {
        let mut rec = [0u8; STATE_LEN];
        rec[0..8].copy_from_slice(&STATE_MAGIC);
        rec[8..16].copy_from_slice(&next_index.to_be_bytes());
        let mut h = blake3::Hasher::new_derive_key("qualia:stateful-hbs:leaf-index:v1");
        h.update(&rec[0..16]);
        rec[16..48].copy_from_slice(h.finalize().as_bytes());
        rec
    }

    fn decode_record(bytes: &[u8]) -> Result<u64, CryptoError> {
        use subtle::ConstantTimeEq;
        if bytes.len() != STATE_LEN || bytes[0..8] != STATE_MAGIC {
            return Err(CryptoError::Malformed);
        }
        let mut h = blake3::Hasher::new_derive_key("qualia:stateful-hbs:leaf-index:v1");
        h.update(&bytes[0..16]);
        let expected = *h.finalize().as_bytes();
        if !bool::from(bytes[16..48].ct_eq(&expected)) {
            return Err(CryptoError::Malformed);
        }
        Ok(u64::from_be_bytes(bytes[8..16].try_into().unwrap()))
    }

    fn write_atomic(&self, next_index: u64) -> Result<(), CryptoError> {
        use std::io::Write;
        let rec = Self::encode_record(next_index);
        let tmp_path = self.dir.join("leaf_index.bin.tmp");
        {
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&tmp_path)
                .map_err(|_| CryptoError::CryptoFailure)?;
            f.write_all(&rec).map_err(|_| CryptoError::CryptoFailure)?;
            f.sync_all().map_err(|_| CryptoError::CryptoFailure)?;
        }
        std::fs::rename(&tmp_path, &self.state_path).map_err(|_| CryptoError::CryptoFailure)?;
        if let Ok(dir_file) = std::fs::File::open(&self.dir) {
            let _ = dir_file.sync_all();
        }
        Ok(())
    }

    /// Opens an existing leaf-index store in `dir` or initializes a fresh one at index `0`.
    pub fn open_or_init(dir: &std::path::Path) -> Result<Self, CryptoError> {
        std::fs::create_dir_all(dir).map_err(|_| CryptoError::CryptoFailure)?;
        let state_path = dir.join("leaf_index.bin");
        if state_path.exists() {
            let raw = std::fs::read(&state_path).map_err(|_| CryptoError::CryptoFailure)?;
            let idx = Self::decode_record(&raw)?;
            Ok(Self {
                dir: dir.to_path_buf(),
                state_path,
                cached_index: idx,
            })
        } else {
            let store = Self {
                dir: dir.to_path_buf(),
                state_path,
                cached_index: 0,
            };
            store.write_atomic(0)?;
            Ok(store)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl MonotonicLeafStore for FileMonotonicLeafStore {
    fn current_index(&self) -> Result<u64, CryptoError> {
        let raw = std::fs::read(&self.state_path).map_err(|_| CryptoError::CryptoFailure)?;
        let disk_idx = Self::decode_record(&raw)?;
        if disk_idx < self.cached_index {
            return Err(CryptoError::StaleGeneration);
        }
        Ok(disk_idx)
    }

    fn reserve_next_index(
        &mut self,
        expected_min_index: u64,
        max_leaves: u64,
    ) -> Result<u64, CryptoError> {
        let disk_idx = self.current_index()?;
        if disk_idx < expected_min_index || disk_idx < self.cached_index {
            return Err(CryptoError::StaleGeneration);
        }
        if disk_idx >= max_leaves {
            return Err(CryptoError::BudgetExhausted);
        }
        let next = disk_idx.checked_add(1).ok_or(CryptoError::BudgetExhausted)?;
        // Atomic pre-sign durability: persist `disk_idx + 1` BEFORE releasing `disk_idx`.
        self.write_atomic(next)?;
        self.cached_index = next;
        Ok(disk_idx)
    }
}
