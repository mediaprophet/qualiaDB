// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Canonical PSO cache keys, binary `.etalon-pso-cache` codec (`b"EPOC"`),
//! native disk persistence (`native_disk`), and bounded async warm-up queue (`async_queue`).

pub mod async_queue;
#[cfg(not(target_arch = "wasm32"))]
pub mod native_disk;

#[cfg(test)]
mod tests;

use sha2::{Digest, Sha256};

#[allow(unused_imports)]
pub use async_queue::{
    AsyncPsoWarmupQueue, PipelineHandle, PsoCompileState, PsoQueueError, WarmupStats,
};

/// Magic bytes identifying a native `.etalon-pso-cache` binary file.
pub const PSO_CACHE_MAGIC: [u8; 4] = *b"EPOC";

/// Current wire schema version for `.etalon-pso-cache`.
pub const PSO_CACHE_SCHEMA_VERSION: u32 = 1;

/// Fixed binary header size in bytes.
pub const PSO_CACHE_HEADER_BYTES: usize = 64;

/// Trailing full-file SHA-256 digest length in bytes.
pub const PSO_CACHE_TRAILER_BYTES: usize = 32;

/// Hard upper bound on a single serialized PSO blob (64 MiB) to prevent OOM on corrupt inputs.
pub const PSO_CACHE_MAX_ENTRY_BYTES: usize = 64 * 1024 * 1024;

/// Hard upper bound on total entry count in one cache file.
pub const PSO_CACHE_MAX_ENTRIES: usize = 16_384;

/// Identifying fingerprint of the GPU adapter and driver stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AdapterFingerprint {
    pub vendor_id: u32,
    pub device_id: u32,
    pub backend: u8,
    pub driver_digest: [u8; 32],
}

impl AdapterFingerprint {
    pub fn from_driver_info(vendor_id: u32, device_id: u32, backend: u8, driver_info: &str) -> Self {
        let driver_digest: [u8; 32] = Sha256::digest(driver_info.as_bytes()).into();
        Self {
            vendor_id,
            device_id,
            backend,
            driver_digest,
        }
    }
}

/// Inputs hashed into a canonical `PsoCacheKey`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PsoKeyInputs<'a> {
    pub shader_wgsl: &'a [u8],
    pub pipeline_layout_bytes: &'a [u8],
    pub target_format_id: u32,
    pub sample_count: u32,
    pub adapter: &'a AdapterFingerprint,
    pub schema_version: u32,
}

/// Canonical SHA-256 key uniquely identifying one compiled pipeline state object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PsoCacheKey(pub [u8; 32]);

impl PsoCacheKey {
    /// Computes canonical SHA-256 with length-prefixed domain separation.
    pub fn compute(inputs: &PsoKeyInputs<'_>) -> Self {
        let shader_digest: [u8; 32] = Sha256::digest(inputs.shader_wgsl).into();
        let layout_digest: [u8; 32] = Sha256::digest(inputs.pipeline_layout_bytes).into();
        Self::from_digests(
            &shader_digest,
            &layout_digest,
            inputs.target_format_id,
            inputs.sample_count,
            inputs.adapter,
            inputs.schema_version,
        )
    }

    pub fn from_digests(
        shader_digest: &[u8; 32],
        layout_digest: &[u8; 32],
        target_format_id: u32,
        sample_count: u32,
        adapter: &AdapterFingerprint,
        schema_version: u32,
    ) -> Self {
        let mut h = Sha256::new();
        h.update(b"EPOC-PSO-KEY-V1");
        h.update(schema_version.to_le_bytes());
        h.update(shader_digest);
        h.update(layout_digest);
        h.update(target_format_id.to_le_bytes());
        h.update(sample_count.to_le_bytes());
        h.update(adapter.vendor_id.to_le_bytes());
        h.update(adapter.device_id.to_le_bytes());
        h.update([adapter.backend]);
        h.update(adapter.driver_digest);
        Self(h.finalize().into())
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// One serialized pipeline binary stored in `.etalon-pso-cache`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PsoCacheEntry {
    pub key: PsoCacheKey,
    pub payload: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PsoCacheError {
    Truncated,
    InvalidMagic([u8; 4]),
    UnsupportedVersion(u32),
    HeaderCrcMismatch { expected: u32, actual: u32 },
    AdapterMismatch,
    BodyChecksumMismatch,
    TooManyEntries(usize),
    EntryTooLarge(usize),
    DuplicateKey(PsoCacheKey),
    Io(String),
}

impl core::fmt::Display for PsoCacheError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Truncated => write!(f, "pso cache truncated"),
            Self::InvalidMagic(m) => write!(f, "invalid pso cache magic: {m:?}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported pso cache version: {v}"),
            Self::HeaderCrcMismatch { expected, actual } => {
                write!(f, "pso cache header crc32c mismatch: {expected:#x} != {actual:#x}")
            }
            Self::AdapterMismatch => write!(f, "pso cache adapter/driver fingerprint mismatch"),
            Self::BodyChecksumMismatch => write!(f, "pso cache trailing sha256 mismatch"),
            Self::TooManyEntries(n) => write!(f, "pso cache entry count exceeds cap: {n}"),
            Self::EntryTooLarge(n) => write!(f, "pso cache entry payload exceeds cap: {n}"),
            Self::DuplicateKey(_) => write!(f, "pso cache contains duplicate key"),
            Self::Io(msg) => write!(f, "pso cache io error: {msg}"),
        }
    }
}

/// Castagnoli CRC-32C (polynomial `0x82F63B78`, reflected) for fast header verification.
pub fn crc32c(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0x82F6_3B78 & mask);
        }
    }
    !crc
}

/// Encodes cache header, entries, and trailing SHA-256 into deterministic little-endian bytes.
pub fn encode_cache_file(
    adapter: &AdapterFingerprint,
    entries: &[PsoCacheEntry],
) -> Result<Vec<u8>, PsoCacheError> {
    if entries.len() > PSO_CACHE_MAX_ENTRIES {
        return Err(PsoCacheError::TooManyEntries(entries.len()));
    }
    let mut body_len = 0usize;
    let mut seen = std::collections::BTreeSet::new();
    for entry in entries {
        if entry.payload.len() > PSO_CACHE_MAX_ENTRY_BYTES {
            return Err(PsoCacheError::EntryTooLarge(entry.payload.len()));
        }
        if !seen.insert(entry.key) {
            return Err(PsoCacheError::DuplicateKey(entry.key));
        }
        body_len = body_len
            .checked_add(36)
            .and_then(|n| n.checked_add(entry.payload.len()))
            .ok_or(PsoCacheError::EntryTooLarge(usize::MAX))?;
    }
    let total = PSO_CACHE_HEADER_BYTES
        .checked_add(body_len)
        .and_then(|n| n.checked_add(PSO_CACHE_TRAILER_BYTES))
        .ok_or(PsoCacheError::EntryTooLarge(usize::MAX))?;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&PSO_CACHE_MAGIC);
    out.extend_from_slice(&PSO_CACHE_SCHEMA_VERSION.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    out.extend_from_slice(&adapter.vendor_id.to_le_bytes());
    out.extend_from_slice(&adapter.device_id.to_le_bytes());
    out.extend_from_slice(&u32::from(adapter.backend).to_le_bytes());
    out.extend_from_slice(&adapter.driver_digest);
    let header_crc = crc32c(&out[..56]);
    out.extend_from_slice(&header_crc.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    debug_assert_eq!(out.len(), PSO_CACHE_HEADER_BYTES);

    for entry in entries {
        out.extend_from_slice(&entry.key.0);
        out.extend_from_slice(&(entry.payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&entry.payload);
    }
    let digest: [u8; 32] = Sha256::digest(&out).into();
    out.extend_from_slice(&digest);
    Ok(out)
}

/// Decodes and fail-closed verifies a `.etalon-pso-cache` byte buffer against `expected_adapter`.
pub fn decode_cache_file(
    bytes: &[u8],
    expected_adapter: &AdapterFingerprint,
) -> Result<Vec<PsoCacheEntry>, PsoCacheError> {
    if bytes.len() < PSO_CACHE_HEADER_BYTES + PSO_CACHE_TRAILER_BYTES {
        return Err(PsoCacheError::Truncated);
    }
    let magic: [u8; 4] = bytes[0..4].try_into().map_err(|_| PsoCacheError::Truncated)?;
    if magic != PSO_CACHE_MAGIC {
        return Err(PsoCacheError::InvalidMagic(magic));
    }
    let version = read_u32_le(bytes, 4)?;
    if version != PSO_CACHE_SCHEMA_VERSION {
        return Err(PsoCacheError::UnsupportedVersion(version));
    }
    let stored_crc = read_u32_le(bytes, 56)?;
    let actual_crc = crc32c(&bytes[..56]);
    if stored_crc != actual_crc {
        return Err(PsoCacheError::HeaderCrcMismatch {
            expected: stored_crc,
            actual: actual_crc,
        });
    }
    let body_end = bytes.len() - PSO_CACHE_TRAILER_BYTES;
    let stored_sha: [u8; 32] = bytes[body_end..].try_into().map_err(|_| PsoCacheError::Truncated)?;
    let actual_sha: [u8; 32] = Sha256::digest(&bytes[..body_end]).into();
    if stored_sha != actual_sha {
        return Err(PsoCacheError::BodyChecksumMismatch);
    }

    let entry_count = read_u32_le(bytes, 8)? as usize;
    if entry_count > PSO_CACHE_MAX_ENTRIES {
        return Err(PsoCacheError::TooManyEntries(entry_count));
    }
    let vendor_id = read_u32_le(bytes, 12)?;
    let device_id = read_u32_le(bytes, 16)?;
    let backend_u32 = read_u32_le(bytes, 20)?;
    let driver_digest: [u8; 32] = bytes[24..56].try_into().map_err(|_| PsoCacheError::Truncated)?;
    if vendor_id != expected_adapter.vendor_id
        || device_id != expected_adapter.device_id
        || backend_u32 != u32::from(expected_adapter.backend)
        || driver_digest != expected_adapter.driver_digest
    {
        return Err(PsoCacheError::AdapterMismatch);
    }

    let mut cursor = PSO_CACHE_HEADER_BYTES;
    let mut entries = Vec::with_capacity(entry_count.min(256));
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..entry_count {
        if cursor.saturating_add(36) > body_end {
            return Err(PsoCacheError::Truncated);
        }
        let key_bytes: [u8; 32] = bytes[cursor..cursor + 32]
            .try_into()
            .map_err(|_| PsoCacheError::Truncated)?;
        let key = PsoCacheKey(key_bytes);
        if !seen.insert(key) {
            return Err(PsoCacheError::DuplicateKey(key));
        }
        let len = read_u32_le(bytes, cursor + 32)? as usize;
        cursor += 36;
        if len > PSO_CACHE_MAX_ENTRY_BYTES {
            return Err(PsoCacheError::EntryTooLarge(len));
        }
        let end = cursor.checked_add(len).ok_or(PsoCacheError::Truncated)?;
        if end > body_end {
            return Err(PsoCacheError::Truncated);
        }
        entries.push(PsoCacheEntry {
            key,
            payload: bytes[cursor..end].to_vec(),
        });
        cursor = end;
    }
    if cursor != body_end {
        return Err(PsoCacheError::Truncated);
    }
    Ok(entries)
}

#[inline]
fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, PsoCacheError> {
    let end = offset.checked_add(4).ok_or(PsoCacheError::Truncated)?;
    let slice: [u8; 4] = bytes
        .get(offset..end)
        .ok_or(PsoCacheError::Truncated)?
        .try_into()
        .map_err(|_| PsoCacheError::Truncated)?;
    Ok(u32::from_le_bytes(slice))
}
