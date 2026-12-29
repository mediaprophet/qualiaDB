// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Native disk persistence for `.etalon-pso-cache` files (atomic write + fail-closed load).

use super::{decode_cache_file, encode_cache_file, AdapterFingerprint, PsoCacheEntry, PsoCacheError};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Default filename suffix for native pipeline caches.
pub const DEFAULT_PSO_CACHE_FILENAME: &str = "pipeline.etalon-pso-cache";

/// Maximum file size admitted from disk (256 MiB) before refusing read fail-closed.
pub const MAX_CACHE_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// Builds a deterministic per-adapter cache file path under `cache_dir`.
pub fn default_cache_path(cache_dir: &Path, adapter: &AdapterFingerprint) -> PathBuf {
    let filename = format!(
        "{:04x}-{:04x}-b{}-{}.etalon-pso-cache",
        adapter.vendor_id,
        adapter.device_id,
        adapter.backend,
        hex_prefix_8(&adapter.driver_digest),
    );
    cache_dir.join(filename)
}

/// Atomically serializes and writes `.etalon-pso-cache` via sibling temp file + `sync_all` + rename.
pub fn save_cache_file(
    path: &Path,
    adapter: &AdapterFingerprint,
    entries: &[PsoCacheEntry],
) -> Result<usize, PsoCacheError> {
    let encoded = encode_cache_file(adapter, entries)?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| PsoCacheError::Io(e.to_string()))?;
        }
    }
    let tmp_path = temp_sibling_path(path);
    {
        let mut file = File::create(&tmp_path).map_err(|e| PsoCacheError::Io(e.to_string()))?;
        file.write_all(&encoded)
            .map_err(|e| PsoCacheError::Io(e.to_string()))?;
        file.sync_all()
            .map_err(|e| PsoCacheError::Io(e.to_string()))?;
    }
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(PsoCacheError::Io(err.to_string()));
    }
    Ok(encoded.len())
}

/// Reads and verifies `.etalon-pso-cache` against `expected_adapter` (fail-closed).
pub fn load_cache_file(
    path: &Path,
    expected_adapter: &AdapterFingerprint,
) -> Result<Vec<PsoCacheEntry>, PsoCacheError> {
    let meta = fs::metadata(path).map_err(|e| PsoCacheError::Io(e.to_string()))?;
    if meta.len() > MAX_CACHE_FILE_BYTES {
        return Err(PsoCacheError::EntryTooLarge(meta.len() as usize));
    }
    let mut file = File::open(path).map_err(|e| PsoCacheError::Io(e.to_string()))?;
    let mut buf = Vec::with_capacity(meta.len() as usize);
    file.read_to_end(&mut buf)
        .map_err(|e| PsoCacheError::Io(e.to_string()))?;
    decode_cache_file(&buf, expected_adapter)
}

fn temp_sibling_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| DEFAULT_PSO_CACHE_FILENAME.into());
    name.push(".tmp");
    path.with_file_name(name)
}

fn hex_prefix_8(digest: &[u8; 32]) -> String {
    let mut s = String::with_capacity(8);
    for b in &digest[..4] {
        use core::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}
