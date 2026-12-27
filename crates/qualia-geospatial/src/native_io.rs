// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Native-only bounded filesystem I/O helpers for `.f32` DEM heightfields and `.m64` strata
//! containers (`#[cfg(feature = "native-io")]`).
//!
//! Excluded on `wasm32-unknown-unknown --no-default-features` so core WGS84/GDA2020/AHD/OCS
//! geodesy, Hilbert tiling, and `.m64` codecs remain 100% portable and syscall-free.

use std::fs;
use std::path::Path;

/// Fail-closed native geospatial filesystem I/O error.
#[derive(Debug)]
pub enum NativeGeoIoError {
    /// File length exceeds caller's explicit byte budget.
    ByteBudgetExceeded { file_bytes: u64, max_bytes: usize },
    /// Raw `.f32` DEM byte length is not a multiple of 4 or does not match `width * height`.
    DemDimensionMismatch {
        byte_len: usize,
        expected_samples: usize,
    },
    /// Raw `.f32` DEM contains `NaN` or `Inf` elevation sample.
    NonFiniteDemSample { sample_index: usize },
    /// Underlying OS I/O error.
    Io(std::io::Error),
}

impl core::fmt::Display for NativeGeoIoError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ByteBudgetExceeded {
                file_bytes,
                max_bytes,
            } => write!(
                f,
                "geospatial file size {file_bytes} B exceeds budget {max_bytes} B"
            ),
            Self::DemDimensionMismatch {
                byte_len,
                expected_samples,
            } => write!(
                f,
                "DEM byte length {byte_len} does not match {expected_samples} f32 samples"
            ),
            Self::NonFiniteDemSample { sample_index } => {
                write!(f, "non-finite f32 DEM sample at index {sample_index}")
            }
            Self::Io(err) => write!(f, "geospatial filesystem I/O error: {err}"),
        }
    }
}

impl std::error::Error for NativeGeoIoError {}

impl From<std::io::Error> for NativeGeoIoError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

/// Read a raw binary little-endian `.f32` DEM tile file with fail-closed byte-budget,
/// dimension, and finite-sample verification.
pub fn read_f32_dem_file_bounded(
    path: &Path,
    width: usize,
    height: usize,
    max_bytes: usize,
) -> Result<Vec<f32>, NativeGeoIoError> {
    let expected_samples =
        width
            .checked_mul(height)
            .ok_or(NativeGeoIoError::DemDimensionMismatch {
                byte_len: 0,
                expected_samples: usize::MAX,
            })?;
    let expected_bytes =
        expected_samples
            .checked_mul(4)
            .ok_or(NativeGeoIoError::DemDimensionMismatch {
                byte_len: 0,
                expected_samples,
            })?;
    let meta = fs::metadata(path)?;
    if meta.len() > max_bytes as u64 {
        return Err(NativeGeoIoError::ByteBudgetExceeded {
            file_bytes: meta.len(),
            max_bytes,
        });
    }
    let bytes = fs::read(path)?;
    if bytes.len() > max_bytes {
        return Err(NativeGeoIoError::ByteBudgetExceeded {
            file_bytes: bytes.len() as u64,
            max_bytes,
        });
    }
    if bytes.len() != expected_bytes {
        return Err(NativeGeoIoError::DemDimensionMismatch {
            byte_len: bytes.len(),
            expected_samples,
        });
    }
    let mut samples = Vec::with_capacity(expected_samples);
    for (idx, chunk) in bytes.chunks_exact(4).enumerate() {
        let val = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if !val.is_finite() {
            return Err(NativeGeoIoError::NonFiniteDemSample { sample_index: idx });
        }
        samples.push(val);
    }
    Ok(samples)
}

/// Read a bounded `.m64` strata container from disk after checking file metadata against `max_bytes`.
pub fn read_m64_file_bounded(path: &Path, max_bytes: usize) -> Result<Vec<u8>, NativeGeoIoError> {
    let meta = fs::metadata(path)?;
    if meta.len() > max_bytes as u64 {
        return Err(NativeGeoIoError::ByteBudgetExceeded {
            file_bytes: meta.len(),
            max_bytes,
        });
    }
    let bytes = fs::read(path)?;
    if bytes.len() > max_bytes {
        return Err(NativeGeoIoError::ByteBudgetExceeded {
            file_bytes: bytes.len() as u64,
            max_bytes,
        });
    }
    Ok(bytes)
}

/// Write a bounded `.m64` container payload to disk, refusing payloads exceeding `max_bytes`.
pub fn write_m64_file_bounded(
    path: &Path,
    bytes: &[u8],
    max_bytes: usize,
) -> Result<(), NativeGeoIoError> {
    if bytes.len() > max_bytes {
        return Err(NativeGeoIoError::ByteBudgetExceeded {
            file_bytes: bytes.len() as u64,
            max_bytes,
        });
    }
    fs::write(path, bytes)?;
    Ok(())
}
