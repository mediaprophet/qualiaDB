//! Bounded byte-range discovery for `manifest/ontological_index.cborld` inside
//! 4 KB-aligned `QBDL` v1 `.hmc` Chronicles.
//!
//! Security boundary: range discovery intentionally does **not** compute the
//! whole-file CRC-32C (which would require reading bulk Tier-0..4 parcels).
//! Instead it reuses [`crate::bundle::stream::index::admit_header`] and
//! [`crate::bundle::stream::index::decode_owned_index`] for strict header flags,
//! reserved-zero, exact footer extent, bounded definite-length CBOR decoding,
//! disjoint non-overlapping entry ranges, and 32-byte digest checks, then
//! authenticates `manifest/ontological_index.cborld` via per-entry SHA-256.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use sha2::{Digest, Sha256};

use super::format::{
    BundleEntry, BundleError, BUNDLE_FLAG_PAGE_ALIGN_4096, BUNDLE_HEADER_SIZE,
    BUNDLE_PAGE_ALIGN_4096,
};
use super::ontological_index::{
    OntologicalIndex, ONTOLOGICAL_INDEX_ENTRY_KEY, ONTOLOGICAL_INDEX_ENTRY_KIND,
};
use super::stream::index::{
    admit_header, decode_owned_index, ExtentLimit, IndexError, IndexReadLimits,
};

/// Byte-range transport abstraction for header-first `.hmc` discovery (HTTP Range / file / slice).
pub trait ByteRangeReader {
    /// Total byte length of the remote or local `.hmc` object.
    fn total_len(&self) -> u64;
    /// Fetch exactly `[offset .. offset + len)` bytes without reading unrelated parcels.
    fn read_range(&mut self, offset: u64, len: usize) -> Result<Vec<u8>, BundleError>;
}

impl ByteRangeReader for &[u8] {
    fn total_len(&self) -> u64 {
        self.len() as u64
    }

    fn read_range(&mut self, offset: u64, len: usize) -> Result<Vec<u8>, BundleError> {
        let start = usize::try_from(offset)
            .map_err(|_| BundleError::Io("byte-range offset overflow".into()))?;
        let end = start
            .checked_add(len)
            .ok_or_else(|| BundleError::Io("byte-range end overflow".into()))?;
        let slice = self
            .get(start..end)
            .ok_or_else(|| BundleError::Io("byte-range out of bounds".into()))?;
        Ok(slice.to_vec())
    }
}

/// `Read + Seek` adapter implementing [`ByteRangeReader`] for local files and cursors.
pub struct SeekByteRangeReader<R> {
    inner: R,
    total_len: u64,
}

impl<R: std::io::Read + std::io::Seek> SeekByteRangeReader<R> {
    /// Wrap a seekable stream and measure its total length once.
    pub fn new(mut inner: R) -> Result<Self, BundleError> {
        let total_len = inner
            .seek(std::io::SeekFrom::End(0))
            .map_err(|e| BundleError::Io(e.to_string()))?;
        Ok(Self { inner, total_len })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl SeekByteRangeReader<std::fs::File> {
    /// Open a local `.hmc` file for bounded byte-range reads.
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self, BundleError> {
        let file = std::fs::File::open(path).map_err(|e| BundleError::Io(e.to_string()))?;
        Self::new(file)
    }
}

impl<R: std::io::Read + std::io::Seek> ByteRangeReader for SeekByteRangeReader<R> {
    fn total_len(&self) -> u64 {
        self.total_len
    }

    fn read_range(&mut self, offset: u64, len: usize) -> Result<Vec<u8>, BundleError> {
        let end = offset
            .checked_add(len as u64)
            .ok_or_else(|| BundleError::Io("byte-range end overflow".into()))?;
        if end > self.total_len {
            return Err(BundleError::Io("byte-range exceeds file length".into()));
        }
        self.inner
            .seek(std::io::SeekFrom::Start(offset))
            .map_err(|e| BundleError::Io(e.to_string()))?;
        let mut buf = vec![0u8; len];
        self.inner
            .read_exact(&mut buf)
            .map_err(|e| BundleError::Io(e.to_string()))?;
        Ok(buf)
    }
}

/// Instrumented [`ByteRangeReader`] wrapper tracking exact bytes and range requests fetched.
pub struct CountingByteRangeReader<R> {
    inner: R,
    bytes_read: u64,
    range_reads: usize,
}

impl<R> CountingByteRangeReader<R> {
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            bytes_read: 0,
            range_reads: 0,
        }
    }

    pub fn bytes_read(&self) -> u64 {
        self.bytes_read
    }

    pub fn range_reads(&self) -> usize {
        self.range_reads
    }
}

impl<R: ByteRangeReader> ByteRangeReader for CountingByteRangeReader<R> {
    fn total_len(&self) -> u64 {
        self.inner.total_len()
    }

    fn read_range(&mut self, offset: u64, len: usize) -> Result<Vec<u8>, BundleError> {
        let out = self.inner.read_range(offset, len)?;
        self.bytes_read = self.bytes_read.saturating_add(out.len() as u64);
        self.range_reads = self.range_reads.saturating_add(1);
        Ok(out)
    }
}

/// Verified outcome of [`read_ontological_index_via_range`].
#[derive(Debug, Clone, PartialEq)]
pub struct OntologicalIndexRangeRead {
    pub index: OntologicalIndex,
    pub bundle_entries: Vec<BundleEntry>,
    pub total_bundle_bytes: u64,
    pub index_entry_offset: u64,
    pub index_entry_length: u64,
    pub bytes_fetched: u64,
}

/// Discover, authenticate, and validate `manifest/ontological_index.cborld` via three
/// bounded byte-range fetches (`64 B` header, CBOR index footer, index parcel) without
/// reading bulk Tier-0..4 parcels into memory.
///
/// Whole-file CRC-32C is intentionally not computed here; structural safety relies on
/// `stream::index::{admit_header, decode_owned_index}` (exact extent, disjoint entries,
/// valid flags, bounded definite-length CBOR) and per-entry SHA-256 verification.
pub fn read_ontological_index_via_range<R: ByteRangeReader>(
    reader: &mut R,
    max_index_bytes: u64,
) -> Result<OntologicalIndexRangeRead, BundleError> {
    let header_len = BUNDLE_HEADER_SIZE as u64;
    if max_index_bytes < header_len {
        return Err(BundleError::Cbor(format!(
            "max_index_bytes ({max_index_bytes}) is smaller than QBDL header ({header_len} B)"
        )));
    }
    let total_len = reader.total_len();
    if total_len < header_len {
        return Err(BundleError::TooShort);
    }

    let header = reader.read_range(0, BUNDLE_HEADER_SIZE)?;
    if header.len() != BUNDLE_HEADER_SIZE {
        return Err(BundleError::TooShort);
    }

    let mut limits = IndexReadLimits::default();
    let max_footer_bytes = usize::try_from(max_index_bytes - header_len).unwrap_or(usize::MAX);
    limits.index_bytes = limits.index_bytes.min(max_footer_bytes);
    let checked = admit_header(&header, total_len, ExtentLimit::default(), limits)
        .map_err(IndexError::into_bundle_error)?;

    // Canonical WP-SOTA-13B Chronicles require exact 4096-byte page alignment flags.
    if checked.probe().flags != BUNDLE_FLAG_PAGE_ALIGN_4096 {
        return Err(BundleError::UnpageAligned {
            key: "<header>".to_string(),
            offset: 0,
            alignment: BUNDLE_PAGE_ALIGN_4096,
        });
    }

    let index_offset = checked.index_offset();
    let index_length = checked.index_length();
    if index_length == 0 {
        return Err(BundleError::BadIndexPointer {
            offset: index_offset,
            length: index_length,
            total: usize::try_from(total_len).unwrap_or(usize::MAX),
        });
    }
    let after_footer = header_len
        .checked_add(index_length)
        .ok_or_else(|| BundleError::Cbor("QBDL footer budget overflow".into()))?;
    if after_footer > max_index_bytes {
        return Err(BundleError::Cbor(format!(
            "QBDL header + index ({after_footer} B) exceeds max_index_bytes ({max_index_bytes} B)"
        )));
    }

    let index_len_usize = usize::try_from(index_length)
        .map_err(|_| BundleError::Cbor("QBDL index length overflow".into()))?;
    let index_bytes = reader.read_range(index_offset, index_len_usize)?;
    if index_bytes.len() != index_len_usize {
        return Err(BundleError::TooShort);
    }

    // Reuses stream::index admission: rejects overlaps, trailing CBOR bytes, bad digests,
    // duplicate/empty keys, count mismatches, and unaligned/out-of-bounds entries.
    let bundle_entries = decode_owned_index(&checked, &index_bytes, limits)
        .map_err(IndexError::into_bundle_error)?;

    let Some(meta_entry) = bundle_entries
        .iter()
        .find(|e| e.key == ONTOLOGICAL_INDEX_ENTRY_KEY)
    else {
        return Err(BundleError::Cbor(format!(
            "QBDL bundle missing required entry '{ONTOLOGICAL_INDEX_ENTRY_KEY}'"
        )));
    };
    if meta_entry.kind != ONTOLOGICAL_INDEX_ENTRY_KIND {
        return Err(BundleError::Cbor(format!(
            "QBDL entry '{ONTOLOGICAL_INDEX_ENTRY_KEY}' has invalid kind '{}'",
            meta_entry.kind
        )));
    }

    let index_entry_offset = meta_entry.offset;
    let index_entry_length = meta_entry.length;
    let metadata_bytes = after_footer
        .checked_add(index_entry_length)
        .ok_or_else(|| BundleError::Cbor("metadata byte count overflow".into()))?;
    if index_entry_length == 0 || metadata_bytes > max_index_bytes {
        return Err(BundleError::Cbor(format!(
            "QBDL ontological index metadata read ({metadata_bytes} B) exceeds max_index_bytes ({max_index_bytes} B)"
        )));
    }

    let meta_len_usize = usize::try_from(index_entry_length)
        .map_err(|_| BundleError::Cbor("ontological index length overflow".into()))?;
    let meta_bytes = reader.read_range(index_entry_offset, meta_len_usize)?;
    if meta_bytes.len() != meta_len_usize {
        return Err(BundleError::TooShort);
    }
    if Sha256::digest(&meta_bytes).as_slice() != meta_entry.sha256.as_slice() {
        return Err(BundleError::Cbor(format!(
            "SHA-256 mismatch on '{ONTOLOGICAL_INDEX_ENTRY_KEY}'"
        )));
    }

    let index = OntologicalIndex::decode_from_cbor(&meta_bytes)?;
    index.validate_against_bundle_entries(&bundle_entries)?;

    Ok(OntologicalIndexRangeRead {
        index,
        bundle_entries,
        total_bundle_bytes: total_len,
        index_entry_offset,
        index_entry_length,
        bytes_fetched: metadata_bytes,
    })
}
