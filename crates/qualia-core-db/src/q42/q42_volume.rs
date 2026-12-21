//! Unified `.q42` v3 volume — lexicon, block index, and LZ4-compressed SuperBlocks in one file.
//!
//! Layout (all little-endian):
//! ```text
//! [0..256)              Q42VolumeHeader
//! [lex_offset ..]       Q42LEX blob (uncompressed)
//! [bidx_offset ..]      BIDX blob (uncompressed)
//! [block_dir_offset ..] block_count × BlockDirectoryEntry (16 bytes each)
//! [data_offset ..]      concatenated LZ4 block payloads (lz4_flex prepend_size)
//! ```
//!
//! Legacy v1 sidecars (`.q42.lex`, `.q42.bidx`) and separate `.c.q42` transport files
//! are deprecated; new ingest writes v3 only.

use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::io::{BufWriter, Read};
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

#[cfg(not(target_arch = "wasm32"))]
use memmap2::{Mmap, MmapOptions};

#[cfg(not(target_arch = "wasm32"))]
use crate::q42_lex::Q42LexMmap;
use crate::q42_lex::{LexError, LexiconEntry, LEX_MAGIC};
use crate::{NQuin, QUINS_PER_BLOCK};

#[path = "volume/mod.rs"]
mod volume;

// Byte-format / transport-neutral surface — compiles on wasm32 so verified
// `.q42` pack entries decode in the browser through `Q42RangeVolume` over a
// `Q42RangeSource`.
pub use volume::{
    decode_and_verify_car, deny_public_publication, encode_block_postings, encode_postings_section,
    encode_raw_car, extract_entity_bytes, inclusive_entity_bytes, measure_bloom_false_positives,
    provenance_path_for, quin_requires_sanctuary, validate_exact_range_response,
    verify_car_bytes_as_q42_source, verify_source_sha256, BidxBlockRange, BidxMatchPage,
    BlockFieldPostings, CidSha256, ClassificationCounts, IngestAccessPolicy,
    IngestProvenanceRecord, OpfsCallbackRangeSource, OpfsSliceRangeSource, PublicationIntent,
    Q42ByteRange, Q42LexiconRangeFactory, Q42LexiconSegment, Q42ObjectMatchPage,
    Q42ObjectSearchCursor, Q42PublicationClass, Q42PublicationVerdict, Q42QueryMode,
    Q42RangeQueryCursor, Q42RangeQueryPage, Q42RangeQueryPattern, Q42RangeQueryPlan,
    Q42RangeQueryStrategy, Q42RangeSource, Q42RangeVolume, Q42RangeVolumeSet, Q42SegmentMatchPage,
    Q42SegmentMatchRange, Q42SegmentRangeFactory, Q42Transport, Q42VolumeManifest,
    Q42VolumeSegment, Q42VolumeSetQueryCursor, Q42VolumeSetQueryPage, VerifiedCarBlock,
    VerifiedCarRangeSource, FIELD_POSTINGS_MAGIC, MAX_VOLUME_MANIFEST_BYTES,
    RESIDENT_QUERY_MAX_BYTES, WasmSliceQ42Reader,
};
pub use volume::kanon_shard;
pub use volume::{
    build_kanon_shard, build_kanon_shard_aligned, extract_shard_id, extract_shard_id_12b,
    pack_anchor92_12b, shard_path, AlignedShardBytes, KAnonAnchorKind, KAnonShardBlock,
    KAnonShardEntry, KAnonShardError, KAnonShardHeader, KAnonShardView,
    KANON_ANCHOR_KIND_ANCHOR_128, KANON_ANCHOR_KIND_ANCHOR_92, KANON_ANCHOR_KIND_DUMMY_DECOY,
    KANON_FLAG_K_PADDED, KANON_FLAG_SORTED_LEX, KANON_MAX_SHARD_ID, KANON_MIN_ANONYMITY_SET,
    KANON_SHARD_ALIGN, KANON_SHARD_ENTRY_BYTES, KANON_SHARD_HEADER_BYTES, KANON_SHARD_MAGIC,
    KANON_SHARD_PATH_LEN, KANON_SHARD_VERSION,
};
// Filesystem / memmap / HTTP / publish surface — native only.
#[cfg(not(target_arch = "wasm32"))]
pub use volume::{
    admit_logical_size, append_segment_to_root, classify_q42_path, classify_q42_volume,
    classify_q42_volume_set, compact_volume_set, compose_magnet, root_relative_path, sha1_hex_file,
    verify_local_car_as_q42_source, verify_volume_set_from_root, CheckStatus, Completeness,
    LocalFileRangeSource, NetworkCursor, Q42BlockCursor, Q42BlockMeta, Q42InspectReport, Q42Magnet,
    Q42RolloverPublisher, Q42SectionReport, Q42VerifyReceipt, Q42VerifySetReport, Q42VolumeSet,
    Q42VolumeSetMagnets, ScanBudget, StreamingQ42VolumeWriter, VerifyCheck, VerifyLevel,
    DEFAULT_SEGMENT_MAX_BYTES,
};
#[cfg(not(target_arch = "wasm32"))]
pub use volume::{
    ipfs_gateway_range_source, ipns_gateway_range_source, HttpRangeSource,
    IpfsGatewaySegmentFactory,
};
#[cfg(not(target_arch = "wasm32"))]
pub use volume::{
    write_sorted_quins_volume, write_sorted_quins_volume_with_author,
    write_sorted_quins_volume_with_lex,
};
pub use crate::bundle::cbor_ld_manifest::PayloadCatalogueEntry;
#[path = "volume/payload_catalogue.rs"]
pub mod payload_catalogue;
pub use payload_catalogue::{
    decode_payload_catalogue_section, decode_payload_catalogue_with_bodies,
    encode_payload_catalogue_section, encode_payload_catalogue_with_bodies,
    header_payload_catalogue_range, set_header_payload_catalogue_range,
    validate_payload_catalogue_entry, PayloadCatalogueBlob,
};

/// Public publication-policy gate surface (`Q42-00`).
pub mod publication {
    #[cfg(not(target_arch = "wasm32"))]
    pub use super::volume::{classify_q42_path, classify_q42_volume, classify_q42_volume_set};
    pub use super::volume::{
        check_public_distribution_allowed, deny_public_publication, provenance_path_for,
        quin_requires_sanctuary, CheckPublicDistribution, ClassificationCounts,
        IngestAccessPolicy, IngestProvenanceRecord, PublicationIntent, Q42PublicationClass,
        Q42PublicationVerdict, Q42Transport,
    };
}
pub use publication::check_public_distribution_allowed;

pub const Q42_MAGIC: [u8; 4] = [0x51, 0x34, 0x32, 0x00]; // "Q42\0"
pub const Q42_VERSION_V3: u16 = 3;
/// Current write generation. v4 volumes carry the namespaced paged Q42LEX
/// (`q42_lex_ns`, ADR 0015) from `encode_lex`; the header layout itself is
/// unchanged from v3. Readers accept v3 and v4 — existing pre-release data
/// stays loadable until regenerated.
pub const Q42_VERSION_V4: u16 = 4;
pub const HEADER_SIZE: usize = 256;
pub const SUPERBLOCK_SIZE: usize = 40_960;
/// Conservative caller-buffer bound for an LZ4 `prepend_size` encoding of one
/// Q42 SuperBlock.  The bound includes its four-byte decoded-size prefix.
pub const MAX_COMPRESSED_SUPERBLOCK_SIZE: usize = SUPERBLOCK_SIZE + (SUPERBLOCK_SIZE / 255) + 36;
pub const SUPERBLOCK_HEADER: usize = 160;
pub const QUIN_SIZE: usize = 48;
pub const BIDX_MAGIC: [u8; 4] = *b"BIDX";
pub const FLAG_BLOCKS_LZ4: u16 = 0x0001;
pub const FLAG_OBJECT_SORTED: u16 = 0x0002;
pub const FLAG_VOLUME_ROOT: u16 = 0x0004;
/// A per-SuperBlock subject/predicate/context range index is present in front
/// matter.  It supplements (but does not replace) the object-sorted BIDX.
pub const FLAG_FIELD_RANGES: u16 = 0x0008;
/// Compact per-block S/P/C postings (or measured Bloom) are present.
pub const FLAG_FIELD_POSTINGS: u16 = 0x0010;
/// Affirmative Permissive Commons catalog. Required (with a clean Quin scan)
/// before a public magnet / HTTP web-seed / IPFS pin is emitted.
pub const FLAG_PERMISSIVE_COMMONS: u16 = 0x0020;
/// Affirmative Sanctuary / Selfhood volume. Public hash addressing is denied.
/// Writers also set this when any Quin is restricted, classified, medical,
/// legal, fiduciary, or bilateral.
pub const FLAG_SANCTUARY: u16 = 0x0040;
/// Reserved: optional payload catalogue for oversized lexical / prose blobs
/// (hash-keyed; not for media — use `.hmc`). Stub only until ADR writer lands.
pub const FLAG_PAYLOAD_CATALOGUE: u16 = 0x0080;
pub const FIELD_RANGE_INDEX_MAGIC: [u8; 4] = *b"FIDX";
pub const FIELD_RANGE_INDEX_HEADER_BYTES: usize = 16;
pub const FIELD_RANGE_INDEX_ENTRY_BYTES: usize = 48;

/// Exhaustive cold-path verification receipt for one physical Q42 segment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Q42VerificationReceipt {
    pub blocks_verified: u64,
    pub quins_verified: u64,
}

/// Q42 volume header — 256 bytes, `repr(C, packed)`.
/// v3 builds hard-reject files with `version < 3` — run `q42 migrate meta` first.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug)]
pub struct Q42VolumeHeader {
    pub magic: [u8; 4],
    pub version: u16,
    pub flags: u16,
    pub lex_offset: u64,
    pub lex_length: u64,
    pub bidx_offset: u64,
    pub bidx_length: u64,
    pub block_dir_offset: u64,
    pub block_dir_length: u64,
    pub data_offset: u64,
    pub data_length: u64,
    pub block_count: u64,
    pub block_size: u32,
    pub quins_per_block: u32,
    // v3 extension fields (carved from former _reserved[0..88]):
    pub temporal_index_offset: u64,
    pub temporal_index_length: u64,
    pub merkle_root: [u8; 32], // SHA3-256 of DAG root; all-zero = no history
    pub assertion_timestamp: u64, // ms since Unix epoch when volume was last written
    pub dag_root_offset: u64,  // offset into file of DagNode store; 0 = absent
    pub dag_root_length: u64,  // byte length of DagNode store section

    // Governance / Identity Bifurcation
    pub natural_person_did_offset: u64, // Offset to human-reality declarative/consent DAG
    pub software_agent_did_offset: u64, // Offset to agent-reality logic/policy DAG

    pub _reserved: [u8; 80], // remaining reserved (88 named + 72 v3 ext + 16 gov + 80 = 256 bytes)
}

const _: () = assert!(
    std::mem::size_of::<Q42VolumeHeader>() == 256,
    "Q42VolumeHeader must be exactly 256 bytes — matches HEADER_SIZE constant"
);

impl Q42VolumeHeader {
    /// Reject v2 files. Call before any read/write on a mapped header.
    pub fn verify_version(&self) -> Result<(), String> {
        // Copy fields out of the packed struct before comparing to avoid unaligned refs.
        let magic = self.magic;
        let version = { self.version };
        if magic != Q42_MAGIC {
            return Err(format!("bad magic {magic:?}"));
        }
        if version != Q42_VERSION_V3 && version != Q42_VERSION_V4 {
            return Err(format!(
                "Q42 file is version {version}; v3/v4 required (run q42 migrate meta for v2)"
            ));
        }
        Ok(())
    }

    /// Embedded volume-manifest (offset, length) decoded from the
    /// `_reserved` field; `None` unless `FLAG_VOLUME_ROOT` is set.
    fn volume_manifest_range(&self) -> Option<(u64, u64)> {
        if self.flags & FLAG_VOLUME_ROOT == 0 {
            return None;
        }
        let reserved = self._reserved;
        Some((
            u64::from_le_bytes(reserved[0..8].try_into().unwrap()),
            u64::from_le_bytes(reserved[8..16].try_into().unwrap()),
        ))
    }

    /// Field-range-index (offset, length) from `_reserved`; `None`
    /// unless `FLAG_FIELD_RANGES` is set.
    fn field_range_index_range(&self) -> Option<(u64, u64)> {
        if self.flags & FLAG_FIELD_RANGES == 0 {
            return None;
        }
        let reserved = self._reserved;
        Some((
            u64::from_le_bytes(reserved[16..24].try_into().unwrap()),
            u64::from_le_bytes(reserved[24..32].try_into().unwrap()),
        ))
    }

    /// Field-postings (offset, length) from `_reserved`; `None` unless
    /// `FLAG_FIELD_POSTINGS` is set.
    fn field_postings_range(&self) -> Option<(u64, u64)> {
        if self.flags & FLAG_FIELD_POSTINGS == 0 {
            return None;
        }
        let reserved = self._reserved;
        Some((
            u64::from_le_bytes(reserved[32..40].try_into().unwrap()),
            u64::from_le_bytes(reserved[40..48].try_into().unwrap()),
        ))
    }

    /// Payload catalogue `(offset, length)` from `_reserved[48..64]`; `None`
    /// unless `FLAG_PAYLOAD_CATALOGUE` (`0x0080`) is set.
    pub fn payload_catalogue_range(&self) -> Option<(u64, u64)> {
        header_payload_catalogue_range(self)
    }

    /// Build a minimal valid v4 header with all extension fields zeroed.
    pub fn new_v4(
        lex_offset: u64,
        lex_length: u64,
        bidx_offset: u64,
        bidx_length: u64,
        block_dir_offset: u64,
        block_dir_length: u64,
        data_offset: u64,
        data_length: u64,
        block_count: u64,
        block_size: u32,
        quins_per_block: u32,
    ) -> Self {
        let assertion_timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        Self {
            magic: Q42_MAGIC,
            version: Q42_VERSION_V4,
            flags: FLAG_BLOCKS_LZ4 | FLAG_OBJECT_SORTED,
            lex_offset,
            lex_length,
            bidx_offset,
            bidx_length,
            block_dir_offset,
            block_dir_length,
            data_offset,
            data_length,
            block_count,
            block_size,
            quins_per_block,
            temporal_index_offset: 0,
            temporal_index_length: 0,
            merkle_root: [0u8; 32],
            assertion_timestamp,
            dag_root_offset: 0,
            dag_root_length: 0,
            natural_person_did_offset: 0,
            software_agent_did_offset: 0,
            _reserved: [0u8; 80],
        }
    }
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug)]
pub struct BlockDirectoryEntry {
    pub rel_offset: u64,
    pub comp_len: u32,
    pub uncomp_len: u32,
}

impl BlockDirectoryEntry {
    pub const SIZE: usize = 16;

    /// Serialize the 16-byte entry (`rel_offset`, `comp_len`,
    /// `uncomp_len`, little-endian) to `out`.
    pub fn write_to(&self, out: &mut impl Write) -> io::Result<()> {
        out.write_all(&self.rel_offset.to_le_bytes())?;
        out.write_all(&self.comp_len.to_le_bytes())?;
        out.write_all(&self.uncomp_len.to_le_bytes())?;
        Ok(())
    }

    /// Deserialize a 16-byte little-endian directory entry.
    fn from_bytes(buf: &[u8; 16]) -> Self {
        Self {
            rel_offset: u64::from_le_bytes(buf[0..8].try_into().unwrap()),
            comp_len: u32::from_le_bytes(buf[8..12].try_into().unwrap()),
            uncomp_len: u32::from_le_bytes(buf[12..16].try_into().unwrap()),
        }
    }
}

/// Upgrade a v1/v2 `.q42` file to v3 by rewriting the version field and zeroing
/// the new extension fields in the 256-byte header.  Data blocks are untouched.
#[cfg(not(target_arch = "wasm32"))]
pub fn migrate_v2_to_v3(path: &Path) -> io::Result<()> {
    use std::io::{Seek, SeekFrom};
    let mut f = OpenOptions::new().read(true).write(true).open(path)?;
    let mut header = [0u8; HEADER_SIZE];
    f.read_exact(&mut header)?;
    if &header[0..4] != &Q42_MAGIC {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a Q42 volume",
        ));
    }
    let version = u16::from_le_bytes([header[4], header[5]]);
    if version > Q42_VERSION_V4 as u16 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "unsupported Q42 volume version {} (max supported is {})",
                version, Q42_VERSION_V4
            ),
        ));
    }
    if version >= Q42_VERSION_V3 as u16 {
        return Ok(()); // v3/v4 headers already share the unified layout
    }
    // Bump version to the current generation.
    header[4..6].copy_from_slice(&(Q42_VERSION_V4 as u16).to_le_bytes());
    // v2 only knew LZ4 + object-sorted. Later flags (root, FIDX, PIDX) must not
    // survive a header bump with their reserved offsets zeroed.
    let flags = u16::from_le_bytes([header[6], header[7]]) & (FLAG_BLOCKS_LZ4 | FLAG_OBJECT_SORTED);
    header[6..8].copy_from_slice(&flags.to_le_bytes());
    // Zero out the v3 extension fields (bytes 88..256 within the header).
    header[88..256].fill(0);
    f.seek(SeekFrom::Start(0))?;
    f.write_all(&header)?;
    f.flush()
}

/// Returns true if `path` begins with a unified volume header.
#[cfg(not(target_arch = "wasm32"))]
pub fn is_unified_volume(path: &Path) -> io::Result<bool> {
    let mut f = File::open(path)?;
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic)?;
    Ok(magic == Q42_MAGIC)
}

/// Encode Q42LEX bytes from a hash → string map (namespaced paged **v4**:
/// each page carries its own namespace dictionary and qualifying terms are
/// stored as `(ns_id, local)` references — see `q42_lex_ns` and ADR 0015).
pub fn encode_lex(lex: &HashMap<u64, String>) -> Result<Vec<u8>, LexError> {
    crate::q42_lex_ns::serialize_namespaced_paged_lexicon(
        lex,
        crate::q42_lex::DEFAULT_LEX_PAGE_ENTRIES,
    )
}

/// Encode Q42LEX bytes from a hash → LexiconEntry map (supports embedded triples).
pub fn encode_lex_with_entries(lex: &HashMap<u64, LexiconEntry>) -> Result<Vec<u8>, LexError> {
    let mut entries: Vec<(u64, &LexiconEntry)> = lex.iter().map(|(&h, e)| (h, e)).collect();
    entries.sort_unstable_by_key(|&(h, _)| h);

    let entry_count = entries.len() as u64;
    let strings_offset = 32 + entry_count * 16;

    let mut string_blob: Vec<u8> = Vec::new();
    let mut index = Vec::with_capacity(entries.len() * 16);
    for (hash, entry) in &entries {
        let str_off = string_blob.len() as u64;
        match entry {
            LexiconEntry::String(text) => {
                // Write type tag
                string_blob.push(0x01);
                let b = text.as_bytes();
                let len = u16::try_from(b.len()).map_err(|_| LexError::TermTooLong)?;
                string_blob.extend_from_slice(&len.to_le_bytes());
                string_blob.extend_from_slice(&b[..len as usize]);
            }
            LexiconEntry::EmbeddedTriple(triple) => {
                // Write type tag
                string_blob.push(0x02);
                for &id in triple {
                    string_blob.extend_from_slice(&id.to_le_bytes());
                }
            }
            LexiconEntry::Webizen(webid) => {
                // Write type tag
                string_blob.push(0x03);
                let b = webid.as_bytes();
                let len = u16::try_from(b.len()).map_err(|_| LexError::TermTooLong)?;
                string_blob.extend_from_slice(&len.to_le_bytes());
                string_blob.extend_from_slice(&b[..len as usize]);
            }
        }
        index.extend_from_slice(&hash.to_le_bytes());
        index.extend_from_slice(&str_off.to_le_bytes());
    }

    let mut out = Vec::with_capacity(strings_offset as usize + string_blob.len());
    out.extend_from_slice(&LEX_MAGIC);
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&strings_offset.to_le_bytes());
    out.extend_from_slice(&1u64.to_le_bytes());
    out.extend_from_slice(&index);
    out.extend_from_slice(&string_blob);
    Ok(out)
}

/// Encode BIDX bytes from per-block min/max object hashes.
pub fn encode_bidx(ranges: &[(u64, u64)]) -> Vec<u8> {
    let block_count = ranges.len() as u32;
    let mut out = Vec::with_capacity(16 + ranges.len() * 16);
    out.extend_from_slice(&BIDX_MAGIC);
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&block_count.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for (min, max) in ranges {
        out.extend_from_slice(&min.to_le_bytes());
        out.extend_from_slice(&max.to_le_bytes());
    }
    out
}

/// Encode conservative per-block ranges for the non-object triple fields.
/// Every range encloses all values in its block, so a range miss is safe to
/// skip while a hit still requires normal Quin-level matching.
pub fn encode_field_range_index(ranges: &[(u64, u64, u64, u64, u64, u64)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(
        FIELD_RANGE_INDEX_HEADER_BYTES + ranges.len() * FIELD_RANGE_INDEX_ENTRY_BYTES,
    );
    out.extend_from_slice(&FIELD_RANGE_INDEX_MAGIC);
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&(ranges.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for range in ranges {
        for value in [range.0, range.1, range.2, range.3, range.4, range.5] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out
}

/// Encode Q42LEX bytes from a hash → LexiconEntry map (supports embedded triples).
pub fn encode_superblock(seq_id: u64, quins: &[NQuin]) -> [u8; SUPERBLOCK_SIZE] {
    debug_assert!(quins.len() <= QUINS_PER_BLOCK);
    let mut block = [0u8; SUPERBLOCK_SIZE];
    block[0..8].copy_from_slice(&seq_id.to_le_bytes());
    block[16..24].copy_from_slice(&(quins.len() as u64).to_le_bytes());
    let zero = [0u8; QUIN_SIZE];
    let mut off = SUPERBLOCK_HEADER;
    for q in quins {
        block[off..off + QUIN_SIZE].copy_from_slice(bytemuck::bytes_of(q));
        off += QUIN_SIZE;
    }
    for _ in quins.len()..QUINS_PER_BLOCK {
        block[off..off + QUIN_SIZE].copy_from_slice(&zero);
        off += QUIN_SIZE;
    }
    block
}

/// Live Quins in a decompressed SuperBlock (160-byte header + 48-byte slots).
pub fn decode_superblock_quins(block: &[u8]) -> io::Result<Vec<NQuin>> {
    if block.len() < SUPERBLOCK_HEADER {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "SuperBlock shorter than its 160-byte header",
        ));
    }
    let live = u64::from_le_bytes(block[16..24].try_into().unwrap()) as usize;
    if live > QUINS_PER_BLOCK {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "SuperBlock live Quin count exceeds capacity",
        ));
    }
    let mut out = Vec::with_capacity(live);
    for index in 0..live {
        let offset = SUPERBLOCK_HEADER + index * QUIN_SIZE;
        let end = offset + QUIN_SIZE;
        if end > block.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "SuperBlock truncated inside a Quin slot",
            ));
        }
        out.push(bytemuck::pod_read_unaligned(&block[offset..end]));
    }
    Ok(out)
}

/// Serialize a v3/v4 volume header to its fixed `HEADER_SIZE` byte
/// layout (core fields 0–88, v3 extensions 88–176, reserved tail).
pub fn header_to_bytes(h: &Q42VolumeHeader) -> [u8; HEADER_SIZE] {
    let mut buf = [0u8; HEADER_SIZE];
    // Core fields (0..88)
    buf[0..4].copy_from_slice(&h.magic);
    buf[4..6].copy_from_slice(&h.version.to_le_bytes());
    buf[6..8].copy_from_slice(&h.flags.to_le_bytes());
    buf[8..16].copy_from_slice(&h.lex_offset.to_le_bytes());
    buf[16..24].copy_from_slice(&h.lex_length.to_le_bytes());
    buf[24..32].copy_from_slice(&h.bidx_offset.to_le_bytes());
    buf[32..40].copy_from_slice(&h.bidx_length.to_le_bytes());
    buf[40..48].copy_from_slice(&h.block_dir_offset.to_le_bytes());
    buf[48..56].copy_from_slice(&h.block_dir_length.to_le_bytes());
    buf[56..64].copy_from_slice(&h.data_offset.to_le_bytes());
    buf[64..72].copy_from_slice(&h.data_length.to_le_bytes());
    buf[72..80].copy_from_slice(&h.block_count.to_le_bytes());
    buf[80..84].copy_from_slice(&h.block_size.to_le_bytes());
    buf[84..88].copy_from_slice(&h.quins_per_block.to_le_bytes());
    // v3 extension fields (88..160)
    buf[88..96].copy_from_slice(&h.temporal_index_offset.to_le_bytes());
    buf[96..104].copy_from_slice(&h.temporal_index_length.to_le_bytes());
    buf[104..136].copy_from_slice(&h.merkle_root);
    buf[136..144].copy_from_slice(&h.assertion_timestamp.to_le_bytes());
    buf[144..152].copy_from_slice(&h.dag_root_offset.to_le_bytes());
    buf[152..160].copy_from_slice(&h.dag_root_length.to_le_bytes());
    buf[160..168].copy_from_slice(&h.natural_person_did_offset.to_le_bytes());
    buf[168..176].copy_from_slice(&h.software_agent_did_offset.to_le_bytes());
    buf[176..256].copy_from_slice(&h._reserved);
    buf
}

/// Deserialize and validate a header — rejects bad magic and
/// non-v3/v4 versions.
fn header_from_bytes(buf: &[u8; HEADER_SIZE]) -> io::Result<Q42VolumeHeader> {
    if buf[0..4] != Q42_MAGIC {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid Q42 magic",
        ));
    }
    let version = u16::from_le_bytes(buf[4..6].try_into().unwrap());
    if version != Q42_VERSION_V3 && version != Q42_VERSION_V4 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Q42 file is version {version}; v3/v4 required"),
        ));
    }
    Ok(Q42VolumeHeader {
        magic: Q42_MAGIC,
        version,
        flags: u16::from_le_bytes(buf[6..8].try_into().unwrap()),
        lex_offset: u64::from_le_bytes(buf[8..16].try_into().unwrap()),
        lex_length: u64::from_le_bytes(buf[16..24].try_into().unwrap()),
        bidx_offset: u64::from_le_bytes(buf[24..32].try_into().unwrap()),
        bidx_length: u64::from_le_bytes(buf[32..40].try_into().unwrap()),
        block_dir_offset: u64::from_le_bytes(buf[40..48].try_into().unwrap()),
        block_dir_length: u64::from_le_bytes(buf[48..56].try_into().unwrap()),
        data_offset: u64::from_le_bytes(buf[56..64].try_into().unwrap()),
        data_length: u64::from_le_bytes(buf[64..72].try_into().unwrap()),
        block_count: u64::from_le_bytes(buf[72..80].try_into().unwrap()),
        block_size: u32::from_le_bytes(buf[80..84].try_into().unwrap()),
        quins_per_block: u32::from_le_bytes(buf[84..88].try_into().unwrap()),
        temporal_index_offset: u64::from_le_bytes(buf[88..96].try_into().unwrap()),
        temporal_index_length: u64::from_le_bytes(buf[96..104].try_into().unwrap()),
        merkle_root: buf[104..136].try_into().unwrap(),
        assertion_timestamp: u64::from_le_bytes(buf[136..144].try_into().unwrap()),
        dag_root_offset: u64::from_le_bytes(buf[144..152].try_into().unwrap()),
        dag_root_length: u64::from_le_bytes(buf[152..160].try_into().unwrap()),
        natural_person_did_offset: u64::from_le_bytes(buf[160..168].try_into().unwrap()),
        software_agent_did_offset: u64::from_le_bytes(buf[168..176].try_into().unwrap()),
        _reserved: buf[176..256].try_into().unwrap(),
    })
}

/// Write a unified v3 `.q42` volume.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_unified_volume(
    path: &Path,
    lex: &HashMap<u64, String>,
    block_ranges: &[(u64, u64)],
    blocks: &[Vec<NQuin>],
) -> io::Result<()> {
    if blocks.len() != block_ranges.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "block count mismatch",
        ));
    }
    let mut writer = StreamingQ42VolumeWriter::new(lex)?;
    for ((seq, quins), declared_range) in blocks.iter().enumerate().zip(block_ranges) {
        let actual_range = object_range(quins)?;
        if actual_range != *declared_range {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "declared BIDX range {:?} does not match block {seq} object range {:?}",
                    declared_range, actual_range
                ),
            ));
        }
        writer.push_block(seq as u64, quins)?;
    }
    writer.finish(path)
}

/// Write a unified v3 .q42 volume with embedded triple support.
///
/// Accepts `HashMap<u64, LexiconEntry>` to support SPARQL-Star embedded triples.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_unified_volume_with_entries(
    path: &Path,
    lex: &HashMap<u64, LexiconEntry>,
    block_ranges: &[(u64, u64)],
    blocks: &[Vec<NQuin>],
) -> io::Result<()> {
    if blocks.len() != block_ranges.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "block count mismatch",
        ));
    }
    let mut builder = UnifiedVolumeBuilder::with_lex_entries(lex).map_err(lex_error_to_io)?;
    for ((seq, quins), declared_range) in blocks.iter().enumerate().zip(block_ranges) {
        let actual_range = object_range(quins)?;
        if actual_range != *declared_range {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "declared BIDX range {:?} does not match block {seq} object range {:?}",
                    declared_range, actual_range
                ),
            ));
        }
        builder.push_block(seq as u64, quins)?;
    }
    builder.finish(path)
}

/// Publish a root Q42 segment whose front matter catalogs immutable child
/// segments. The root is intentionally data-empty; query code opens the
/// catalog snapshot through [`Q42VolumeSet`].
#[cfg(not(target_arch = "wasm32"))]
pub fn write_volume_root(path: &Path, manifest: &Q42VolumeManifest) -> io::Result<()> {
    UnifiedVolumeBuilder::with_empty_lex()
        .with_volume_manifest(manifest)?
        .finish(path)
}

/// Same as [`write_volume_root`], but marks the catalog as Permissive Commons.
/// Use for public ontologies / knowledge graphs, never for personal volumes.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_volume_root_for_commons(path: &Path, manifest: &Q42VolumeManifest) -> io::Result<()> {
    UnifiedVolumeBuilder::with_empty_lex()
        .with_permissive_commons()
        .with_volume_manifest(manifest)?
        .finish(path)
}

/// Publish a logical-volume root with a lossless shared Q42LEX in its front
/// matter. Child data segments may keep empty local lexicons because all term
/// resolution for the snapshot is recoverable from this immutable root.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_volume_root_with_lex(
    path: &Path,
    lex: &HashMap<u64, String>,
    manifest: &Q42VolumeManifest,
) -> io::Result<()> {
    UnifiedVolumeBuilder::with_lex_map(lex)
        .map_err(lex_error_to_io)?
        .with_volume_manifest(manifest)?
        .finish(path)
}

#[cfg(not(target_arch = "wasm32"))]
/// Map a `LexError` to `io::Error` (`InvalidInput`, message includes
/// the lex error debug form).
fn lex_error_to_io(error: LexError) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("invalid Q42LEX: {error:?}"),
    )
}

/// Return the object-hash interval for one canonical SuperBlock.
///
/// The v3 BIDX is only sound when every block is internally object-sorted and
/// the blocks themselves form one non-decreasing stream. Rejecting malformed
/// input here prevents a writer from advertising an index it cannot honour.
fn object_range(quins: &[NQuin]) -> io::Result<(u64, u64)> {
    let Some(first) = quins.first() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a Q42 SuperBlock must contain at least one Quin",
        ));
    };
    if quins.len() > QUINS_PER_BLOCK {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "Q42 SuperBlock contains {} Quins, exceeding capacity {QUINS_PER_BLOCK}",
                quins.len()
            ),
        ));
    }

    let mut previous = first.object;
    for quin in &quins[1..] {
        if quin.object < previous {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Q42 SuperBlock Quins must be sorted by object hash",
            ));
        }
        previous = quin.object;
    }
    Ok((first.object, previous))
}

/// Incremental builder for large external-sort merges (one SuperBlock at a time).
pub struct UnifiedVolumeBuilder {
    fixed_timestamp_ms: Option<u64>,
    lex_bytes: Vec<u8>,
    volume_manifest: Option<Vec<u8>>,
    block_ranges: Vec<(u64, u64)>,
    field_ranges: Vec<(u64, u64, u64, u64, u64, u64)>,
    dir_entries: Vec<BlockDirectoryEntry>,
    field_postings: Vec<BlockFieldPostings>,
    data_blob: Vec<u8>,
    /// Merkle-DAG commit history — populated as each SuperBlock is pushed.
    dag_store: crate::git_bridge::DagStore,
    /// DID hash of the agent performing this ingest (0 = system/anonymous).
    author_did: u64,
    /// Hash of the last committed DagNode; all-zero until first push.
    last_dag_hash: [u8; 32],
    /// Last object hash admitted to the object-sorted stream.
    last_object_hash: Option<u64>,
    publication_commons: bool,
    publication_sanctuary: bool,
    sanctuary_quin_count: u64,
    payload_catalogue_blobs: Vec<PayloadCatalogueBlob>,
    payload_catalogue_bytes: Option<Vec<u8>>,
}

impl UnifiedVolumeBuilder {
    /// Builder whose Q42LEX section is encoded from `lex`
    /// (hash → term string).
    pub fn with_lex_map(lex: &HashMap<u64, String>) -> Result<Self, LexError> {
        Ok(Self {
            fixed_timestamp_ms: None,
            lex_bytes: encode_lex(lex)?,
            volume_manifest: None,
            block_ranges: Vec::new(),
            field_ranges: Vec::new(),
            dir_entries: Vec::new(),
            field_postings: Vec::new(),
            data_blob: Vec::new(),
            dag_store: crate::git_bridge::DagStore::new(),
            author_did: 0,
            last_dag_hash: [0u8; 32],
            last_object_hash: None,
            publication_commons: false,
            publication_sanctuary: false,
            sanctuary_quin_count: 0,
            payload_catalogue_blobs: Vec::new(),
            payload_catalogue_bytes: None,
        })
    }

    /// Create a builder with a lexicon that supports embedded triples (LexiconEntry).
    pub fn with_lex_entries(lex: &HashMap<u64, LexiconEntry>) -> Result<Self, LexError> {
        Ok(Self {
            fixed_timestamp_ms: None,
            lex_bytes: encode_lex_with_entries(lex)?,
            volume_manifest: None,
            block_ranges: Vec::new(),
            field_ranges: Vec::new(),
            dir_entries: Vec::new(),
            field_postings: Vec::new(),
            data_blob: Vec::new(),
            dag_store: crate::git_bridge::DagStore::new(),
            author_did: 0,
            last_dag_hash: [0u8; 32],
            last_object_hash: None,
            publication_commons: false,
            publication_sanctuary: false,
            sanctuary_quin_count: 0,
            payload_catalogue_blobs: Vec::new(),
            payload_catalogue_bytes: None,
        })
    }

    /// Append a UTF-8 prose/descriptor payload (`ADR 0014`) to this volume's `PCAT` section.
    /// Rejects media MIME types (`image/*`, `audio/*`, `video/*`, `.p64`, `.10d`).
    pub fn add_payload_catalogue_utf8(
        &mut self,
        payload_key: &str,
        mime_type: &str,
        language: Option<&str>,
        role: &str,
        utf8_body: &str,
    ) -> io::Result<PayloadCatalogueEntry> {
        let blob = PayloadCatalogueBlob::new_utf8(
            payload_key,
            mime_type,
            language.map(str::to_string),
            role,
            utf8_body,
        )
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let entry = blob.entry.clone();
        self.payload_catalogue_blobs.push(blob);
        let encoded = encode_payload_catalogue_with_bodies(&self.payload_catalogue_blobs)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        self.payload_catalogue_bytes = Some(encoded);
        Ok(entry)
    }

    /// Attach a slice of [`PayloadCatalogueBlob`] records (metadata + UTF-8 body arena).
    pub fn with_payload_catalogue_blobs(mut self, blobs: &[PayloadCatalogueBlob]) -> io::Result<Self> {
        if blobs.is_empty() {
            self.payload_catalogue_blobs.clear();
            self.payload_catalogue_bytes = None;
            return Ok(self);
        }
        let encoded = encode_payload_catalogue_with_bodies(blobs)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        self.payload_catalogue_blobs = blobs.to_vec();
        self.payload_catalogue_bytes = Some(encoded);
        Ok(self)
    }

    /// Attach metadata-only [`PayloadCatalogueEntry`] descriptors.
    pub fn with_payload_catalogue_entries(
        mut self,
        entries: &[PayloadCatalogueEntry],
    ) -> io::Result<Self> {
        if entries.is_empty() {
            self.payload_catalogue_blobs.clear();
            self.payload_catalogue_bytes = None;
            return Ok(self);
        }
        let encoded = encode_payload_catalogue_section(entries)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        self.payload_catalogue_blobs.clear();
        self.payload_catalogue_bytes = Some(encoded);
        Ok(self)
    }

    /// Builder with an empty (but structurally valid) Q42LEX section.
    pub fn with_empty_lex() -> Self {
        Self::with_lex_map(&HashMap::new()).expect("an empty Q42LEX is valid")
    }

    /// Embed an immutable logical-volume descriptor in this root Q42 file's
    /// front matter. Child segments remain ordinary self-contained Q42 files.
    pub fn with_volume_manifest(mut self, manifest: &Q42VolumeManifest) -> io::Result<Self> {
        self.volume_manifest = Some(manifest.encode()?);
        Ok(self)
    }

    /// Set the author DID for DAG commit nodes (optional; defaults to 0 = system).
    pub fn with_author_did(mut self, did: u64) -> Self {
        self.author_did = did;
        self
    }

    /// Use a supplied timestamp for both the volume assertion and its Merkle-DAG commits.
    pub fn with_fixed_timestamp_ms(mut self, timestamp: u64) -> Self {
        self.fixed_timestamp_ms = Some(timestamp);
        self
    }

    fn assertion_timestamp(&self) -> u64 {
        self.fixed_timestamp_ms.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_millis() as u64)
                .unwrap_or(0)
        })
    }

    /// Affirm this tiny embedded volume is a Permissive Commons catalog.
    pub fn with_permissive_commons(mut self) -> Self {
        self.publication_commons = true;
        self
    }

    /// Affirm this volume is Sanctuary / Selfhood.
    pub fn with_sanctuary(mut self) -> Self {
        self.publication_sanctuary = true;
        self
    }

    /// Append one SuperBlock: enforces global object-hash sort order,
    /// accumulates block/field ranges, postings and the LZ4'd data
    /// blob, and commits the block to the Merkle-DAG
    /// (genesis on first block).
    pub fn push_block(&mut self, seq_id: u64, quins: &[NQuin]) -> io::Result<()> {
        let (min_hash, max_hash) = object_range(quins)?;
        if let Some(previous) = self.last_object_hash {
            if min_hash < previous {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "block {seq_id} starts at object hash {min_hash:#018X}, before prior block maximum {previous:#018X}"
                    ),
                ));
            }
        }
        self.block_ranges.push((min_hash, max_hash));
        let mut subject_min = quins[0].subject;
        let mut subject_max = quins[0].subject;
        let mut predicate_min = quins[0].predicate;
        let mut predicate_max = quins[0].predicate;
        let mut context_min = quins[0].context;
        let mut context_max = quins[0].context;
        for quin in &quins[1..] {
            subject_min = subject_min.min(quin.subject);
            subject_max = subject_max.max(quin.subject);
            predicate_min = predicate_min.min(quin.predicate);
            predicate_max = predicate_max.max(quin.predicate);
            context_min = context_min.min(quin.context);
            context_max = context_max.max(quin.context);
        }
        self.sanctuary_quin_count += quins
            .iter()
            .filter(|quin| volume::quin_requires_sanctuary(quin))
            .count() as u64;
        self.field_ranges.push((
            subject_min,
            subject_max,
            predicate_min,
            predicate_max,
            context_min,
            context_max,
        ));
        self.field_postings
            .push(BlockFieldPostings::from_quins(quins));
        let raw = encode_superblock(seq_id, quins);
        let compressed = lz4_flex::compress_prepend_size(&raw);
        self.dir_entries.push(BlockDirectoryEntry {
            rel_offset: self.data_blob.len() as u64,
            comp_len: compressed.len() as u32,
            uncomp_len: SUPERBLOCK_SIZE as u32,
        });
        self.data_blob.extend_from_slice(&compressed);

        // Commit this SuperBlock to the Merkle-DAG.
        let ts = self.assertion_timestamp();
        let msg = format!("ingest block {seq_id}");
        self.last_dag_hash = if self.last_dag_hash == [0u8; 32] {
            self.dag_store
                .genesis_node(quins, self.author_did, ts, &msg)
        } else {
            self.dag_store
                .commit_node(self.last_dag_hash, quins, self.author_did, ts, &msg)
        };
        self.last_object_hash = Some(max_hash);
        Ok(())
    }

    /// SuperBlocks pushed so far.
    pub fn block_count(&self) -> u64 {
        self.block_ranges.len() as u64
    }

    /// Assemble and write the complete `.q42` file to `path`
    /// (native only — needs filesystem access).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn finish(self, path: &Path) -> io::Result<()> {
        let bytes = self.finish_to_bytes();
        let out = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)?;
        let mut w = BufWriter::new(out);
        w.write_all(&bytes)?;
        w.flush()?;
        Ok(())
    }

    /// Serialise the unified v3 `.q42` volume to an in-memory byte buffer.
    ///
    /// Byte-for-byte the same volume [`finish`](Self::finish) writes to disk, but
    /// returned as bytes for callers that embed a `.q42` *inside another container*
    /// — e.g. a [`crate::bundle`] `.hmc` pack — or ship it over the wire without
    /// touching the filesystem. `finish` is exactly this plus a file write.
    pub fn finish_to_bytes(self) -> Vec<u8> {
        let bidx_bytes = encode_bidx(&self.block_ranges);
        let field_range_bytes = encode_field_range_index(&self.field_ranges);
        let postings_bytes = encode_postings_section(&self.field_postings);
        let block_count = self.block_ranges.len() as u64;
        let manifest_bytes = self.volume_manifest.as_deref().unwrap_or(&[]);

        let lex_offset = HEADER_SIZE as u64;
        let manifest_offset = lex_offset + self.lex_bytes.len() as u64;
        let bidx_offset = manifest_offset + manifest_bytes.len() as u64;
        let field_range_offset = bidx_offset + bidx_bytes.len() as u64;
        let postings_offset = field_range_offset + field_range_bytes.len() as u64;
        let block_dir_offset = postings_offset + postings_bytes.len() as u64;
        let block_dir_length = block_count * BlockDirectoryEntry::SIZE as u64;
        let data_offset = block_dir_offset + block_dir_length;

        let assertion_timestamp = self.assertion_timestamp();

        // Serialize the Merkle-DAG and compute layout.
        let dag_bytes = self.dag_store.serialize();
        let dag_root_offset = if dag_bytes.is_empty() {
            0
        } else {
            data_offset + self.data_blob.len() as u64
        };
        let dag_root_length = dag_bytes.len() as u64;

        // merkle_root = SHA-256 of last committed DagNode hash (all-zero if no blocks).
        let merkle_root = if self.last_dag_hash == [0u8; 32] {
            [0u8; 32]
        } else {
            // Re-hash the tip hash so the header field is a hash-of-hash, not the raw node hash.
            use sha2::{Digest, Sha256};
            let mut h = Sha256::new();
            h.update(self.last_dag_hash);
            h.finalize().into()
        };

        let mut reserved = [0u8; 80];
        let mut flags = FLAG_BLOCKS_LZ4 | FLAG_OBJECT_SORTED;
        if self.publication_sanctuary || self.sanctuary_quin_count > 0 {
            flags |= FLAG_SANCTUARY;
        } else if self.publication_commons {
            flags |= FLAG_PERMISSIVE_COMMONS;
        }
        if !self.field_ranges.is_empty() {
            flags |= FLAG_FIELD_RANGES;
            reserved[16..24].copy_from_slice(&field_range_offset.to_le_bytes());
            reserved[24..32].copy_from_slice(&(field_range_bytes.len() as u64).to_le_bytes());
        }
        if !self.field_postings.is_empty() {
            flags |= FLAG_FIELD_POSTINGS;
            reserved[32..40].copy_from_slice(&postings_offset.to_le_bytes());
            reserved[40..48].copy_from_slice(&(postings_bytes.len() as u64).to_le_bytes());
        }
        if !manifest_bytes.is_empty() {
            flags |= FLAG_VOLUME_ROOT;
            reserved[0..8].copy_from_slice(&manifest_offset.to_le_bytes());
            reserved[8..16].copy_from_slice(&(manifest_bytes.len() as u64).to_le_bytes());
        }
        let pcat_bytes = self.payload_catalogue_bytes.as_deref().unwrap_or(&[]);
        let mut header = Q42VolumeHeader {
            magic: Q42_MAGIC,
            version: Q42_VERSION_V4,
            flags,
            lex_offset,
            lex_length: self.lex_bytes.len() as u64,
            bidx_offset,
            bidx_length: bidx_bytes.len() as u64,
            block_dir_offset,
            block_dir_length,
            data_offset,
            data_length: self.data_blob.len() as u64,
            block_count,
            block_size: SUPERBLOCK_SIZE as u32,
            quins_per_block: QUINS_PER_BLOCK as u32,
            temporal_index_offset: 0,
            temporal_index_length: 0,
            merkle_root,
            assertion_timestamp,
            dag_root_offset,
            dag_root_length,
            natural_person_did_offset: 0,
            software_agent_did_offset: 0,
            _reserved: reserved,
        };
        if !pcat_bytes.is_empty() {
            let pcat_offset =
                data_offset + self.data_blob.len() as u64 + dag_bytes.len() as u64;
            set_header_payload_catalogue_range(&mut header, pcat_offset, pcat_bytes.len() as u64);
        }

        let mut out = Vec::with_capacity(
            HEADER_SIZE
                + self.lex_bytes.len()
                + manifest_bytes.len()
                + bidx_bytes.len()
                + field_range_bytes.len()
                + postings_bytes.len()
                + block_dir_length as usize
                + self.data_blob.len()
                + dag_bytes.len()
                + pcat_bytes.len(),
        );
        out.extend_from_slice(&header_to_bytes(&header));
        out.extend_from_slice(&self.lex_bytes);
        out.extend_from_slice(manifest_bytes);
        out.extend_from_slice(&bidx_bytes);
        out.extend_from_slice(&field_range_bytes);
        out.extend_from_slice(&postings_bytes);
        for entry in &self.dir_entries {
            // Writing to a `Vec<u8>` is infallible.
            entry.write_to(&mut out).expect("Vec<u8> write cannot fail");
        }
        out.extend_from_slice(&self.data_blob);
        if !dag_bytes.is_empty() {
            out.extend_from_slice(&dag_bytes);
        }
        if !pcat_bytes.is_empty() {
            out.extend_from_slice(pcat_bytes);
        }
        out
    }
}

/// Memory-mapped unified v2 volume reader.
#[cfg(not(target_arch = "wasm32"))]
pub struct Q42Volume {
    mmap: Mmap,
    header: Q42VolumeHeader,
}

#[cfg(not(target_arch = "wasm32"))]
impl Q42Volume {
    /// Memory-map/open a `.q42` volume, validating header and section
    /// bounds.
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let mmap = unsafe { MmapOptions::new().map(&file)? };
        if mmap.len() < HEADER_SIZE {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "file too small for Q42 header",
            ));
        }
        let mut hdr_buf = [0u8; HEADER_SIZE];
        hdr_buf.copy_from_slice(&mmap[0..HEADER_SIZE]);
        let header = header_from_bytes(&hdr_buf)?;
        volume::validate_volume_structure(&header, &mmap)?;
        Ok(Self { mmap, header })
    }

    /// The parsed volume header.
    pub fn header(&self) -> &Q42VolumeHeader {
        &self.header
    }

    /// The whole volume as a byte slice.
    pub fn as_bytes(&self) -> &[u8] {
        &self.mmap
    }

    /// Raw Q42LEX section bytes.
    pub fn lex_bytes(&self) -> &[u8] {
        let start = self.header.lex_offset as usize;
        let end = start + self.header.lex_length as usize;
        &self.mmap[start..end]
    }

    /// Zero-copy `Q42LexMmap` view over the lexicon section.
    pub fn lex_view(&self) -> Result<Q42LexMmap<'_>, LexError> {
        Q42LexMmap::from_bytes(self.lex_bytes())
    }

    /// Raw BIDX section bytes.
    pub fn bidx_bytes(&self) -> &[u8] {
        let start = self.header.bidx_offset as usize;
        let end = start + self.header.bidx_length as usize;
        &self.mmap[start..end]
    }

    /// Return the root descriptor bytes embedded between the lexicon and BIDX.
    pub fn volume_manifest_bytes(&self) -> io::Result<Option<&[u8]>> {
        let Some((offset, length)) = self.header.volume_manifest_range() else {
            return Ok(None);
        };
        let length = usize::try_from(length).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 manifest length exceeds platform",
            )
        })?;
        if length == 0 || length > MAX_VOLUME_MANIFEST_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 root has an invalid embedded volume manifest length",
            ));
        }
        let start = usize::try_from(offset).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 manifest offset exceeds platform",
            )
        })?;
        let end = start.checked_add(length).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Q42 manifest range overflows")
        })?;
        self.mmap.get(start..end).map(Some).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 manifest lies outside the file",
            )
        })
    }

    /// Decode the front-embedded descriptor for a logical multi-segment Q42
    /// snapshot. A regular v3 Q42 returns `Ok(None)`.
    pub fn volume_manifest(&self) -> io::Result<Option<Q42VolumeManifest>> {
        self.volume_manifest_bytes()?
            .map(Q42VolumeManifest::decode)
            .transpose()
    }

    /// Raw `PCAT` (`FLAG_PAYLOAD_CATALOGUE = 0x0080`) section bytes when present.
    pub fn payload_catalogue_bytes(&self) -> io::Result<Option<&[u8]>> {
        let Some((offset, length)) = self.header.payload_catalogue_range() else {
            return Ok(None);
        };
        let start = usize::try_from(offset).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 payload catalogue offset exceeds platform",
            )
        })?;
        let length = usize::try_from(length).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 payload catalogue length exceeds platform",
            )
        })?;
        let end = start.checked_add(length).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 payload catalogue range overflows",
            )
        })?;
        self.mmap.get(start..end).map(Some).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 payload catalogue lies outside the file",
            )
        })
    }

    /// Read and CRC-32C / SHA-256 verify the `PCAT` v1 payload catalogue (`ADR 0014`),
    /// returning each [`PayloadCatalogueBlob`] (descriptor + UTF-8 body).
    /// Returns an empty `Vec` if `FLAG_PAYLOAD_CATALOGUE` is not set.
    pub fn read_payload_catalogue(&self) -> io::Result<Vec<PayloadCatalogueBlob>> {
        let Some(bytes) = self.payload_catalogue_bytes()? else {
            return Ok(Vec::new());
        };
        decode_payload_catalogue_with_bodies(bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    /// Read and CRC-32C verify the `PCAT` v1 payload catalogue metadata entries (`ADR 0014`).
    pub fn read_payload_catalogue_entries(&self) -> io::Result<Vec<PayloadCatalogueEntry>> {
        let Some(bytes) = self.payload_catalogue_bytes()? else {
            return Ok(Vec::new());
        };
        decode_payload_catalogue_section(bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    /// SuperBlock count from the header.
    pub fn block_count(&self) -> u64 {
        self.header.block_count
    }

    /// Decode and verify every block without materialising the graph.  This
    /// checks SuperBlock counts, parity, per-block/global object ordering, and
    /// the BIDX range advertised for each block. Logical roots have no local
    /// records and must be verified through their manifest children.
    pub fn verify_all_blocks(&self) -> io::Result<Q42VerificationReceipt> {
        if self.volume_manifest()?.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "verify a Q42 logical root through its manifest child segments",
            ));
        }
        let mut decoded = [0u8; SUPERBLOCK_SIZE];
        let mut quins_verified = 0u64;
        let mut previous_object = None;
        for block_index in 0..self.block_count() as usize {
            self.read_superblock_into(block_index, &mut decoded)?;
            let live = u64::from_le_bytes(decoded[16..24].try_into().unwrap()) as usize;
            if live == 0 || live > QUINS_PER_BLOCK {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Q42 SuperBlock has invalid live Quin count",
                ));
            }
            let bidx_offset = 16 + block_index * 16;
            let bidx = self.bidx_bytes();
            let advertised_min =
                u64::from_le_bytes(bidx[bidx_offset..bidx_offset + 8].try_into().unwrap());
            let advertised_max =
                u64::from_le_bytes(bidx[bidx_offset + 8..bidx_offset + 16].try_into().unwrap());
            let mut first = None;
            let mut last = 0u64;
            for quin_index in 0..live {
                let offset = SUPERBLOCK_HEADER + quin_index * QUIN_SIZE;
                let quin: crate::NQuin =
                    bytemuck::pod_read_unaligned(&decoded[offset..offset + QUIN_SIZE]);
                if !quin.verify_ecc_parity() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Q42 parity mismatch in block {block_index}, Quin {quin_index}"),
                    ));
                }
                if previous_object.is_some_and(|previous| quin.object < previous) {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Q42 object order regresses in block {block_index}"),
                    ));
                }
                first.get_or_insert(quin.object);
                last = quin.object;
                previous_object = Some(quin.object);
                quins_verified += 1;
            }
            if first != Some(advertised_min) || last != advertised_max {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Q42 BIDX range disagrees with decoded block {block_index}"),
                ));
            }
        }
        Ok(Q42VerificationReceipt {
            blocks_verified: self.block_count(),
            quins_verified,
        })
    }

    /// Binary-search BIDX for `object_hash`; returns block indices that may contain it.
    ///
    /// This allocating compatibility helper now returns the complete matching
    /// interval. New query paths should use [`Self::bidx_blocks_for_hash_into`]
    /// to enumerate a high-frequency object through a caller buffer.
    pub fn bidx_blocks_for_hash(&self, object_hash: u64) -> Vec<usize> {
        bidx_blocks_for_hash(self.bidx_bytes(), object_hash)
    }

    /// Return the full contiguous BIDX interval that may contain `object_hash`.
    pub fn bidx_block_range_for_hash(
        &self,
        object_hash: u64,
    ) -> io::Result<Option<BidxBlockRange>> {
        volume::bidx_block_range_for_hash(self.bidx_bytes(), object_hash)
    }

    /// Fill `out` with one page of matching BIDX block indices.
    ///
    /// `cursor` is an offset relative to the returned interval's start. Resume
    /// with `next_cursor` until it is `None`; an empty output buffer never
    /// causes a silent partial success.
    pub fn bidx_blocks_for_hash_into(
        &self,
        object_hash: u64,
        cursor: usize,
        out: &mut [usize],
    ) -> io::Result<Option<BidxMatchPage>> {
        volume::bidx_blocks_for_hash_into(self.bidx_bytes(), object_hash, cursor, out)
    }

    /// Minimum and maximum object hash advertised by this segment's validated
    /// BIDX. Empty root/catalog segments return `None`.
    pub fn object_hash_bounds(&self) -> Option<(u64, u64)> {
        let count = self.block_count() as usize;
        if count == 0 {
            return None;
        }
        let bidx = self.bidx_bytes();
        let first = u64::from_le_bytes(bidx[16..24].try_into().ok()?);
        let last_offset = 16 + (count - 1) * 16;
        let last = u64::from_le_bytes(bidx[last_offset + 8..last_offset + 16].try_into().ok()?);
        Some((first, last))
    }

    /// Read directory entry `index` from the block directory;
    /// out-of-range indices error.
    pub fn block_directory_entry(&self, index: usize) -> io::Result<BlockDirectoryEntry> {
        if index >= self.header.block_count as usize {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "block index out of range",
            ));
        }
        let start = self.header.block_dir_offset as usize + index * BlockDirectoryEntry::SIZE;
        let end = start + BlockDirectoryEntry::SIZE;
        let mut buf = [0u8; 16];
        buf.copy_from_slice(&self.mmap[start..end]);
        Ok(BlockDirectoryEntry::from_bytes(&buf))
    }

    /// Decompress SuperBlock `index` into `out` (must be >= 40960 bytes).
    pub fn read_superblock_into(&self, index: usize, out: &mut [u8]) -> io::Result<usize> {
        if out.len() < SUPERBLOCK_SIZE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "output buffer too small",
            ));
        }
        let entry = self.block_directory_entry(index)?;
        let data_offset = usize::try_from(self.header.data_offset).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 data offset does not fit this platform",
            )
        })?;
        let rel_offset = usize::try_from(entry.rel_offset).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 block offset does not fit this platform",
            )
        })?;
        let start = data_offset.checked_add(rel_offset).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 block offset overflows usize",
            )
        })?;
        let end = start.checked_add(entry.comp_len as usize).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 block length overflows usize",
            )
        })?;
        let compressed = &self.mmap[start..end];
        if compressed.len() < 4 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 LZ4 block is shorter than its size prefix",
            ));
        }
        let declared = u32::from_le_bytes(compressed[0..4].try_into().unwrap()) as usize;
        if declared != entry.uncomp_len as usize || declared != SUPERBLOCK_SIZE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 LZ4 size prefix disagrees with the block directory",
            ));
        }
        let decoded =
            lz4_flex::decompress_into(&compressed[4..], &mut out[..declared]).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("LZ4 decompress block {index}: {e}"),
                )
            })?;
        if decoded != declared {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Q42 LZ4 block decoded to an unexpected length",
            ));
        }
        Ok(decoded)
    }

    /// Read every live Quin from this volume's SuperBlocks into a heap `Vec`.
    ///
    /// Cold path (CLI / daemon vault load). A `.q42` is **not** a flat array of
    /// 48-byte records — each SuperBlock is LZ4-compressed and carries a 160-byte
    /// header whose bytes `[16..24]` hold the block's live quin count. Callers that
    /// `bytemuck::cast_slice` the raw file will panic (`OutputSliceWouldHaveSlop`)
    /// because the file length is not a multiple of `QUIN_SIZE`. Use this instead.
    pub fn read_all_quins(&self) -> io::Result<Vec<crate::NQuin>> {
        if self.volume_manifest()?.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Q42 logical root has no local graph blocks; open Q42VolumeSet or use read_q42_quins",
            ));
        }
        let rd = |b: &[u8], o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
        let mut out = Vec::new();
        let mut sb = vec![0u8; SUPERBLOCK_SIZE];
        for i in 0..self.block_count() as usize {
            self.read_superblock_into(i, &mut sb)?;
            let quin_count = rd(&sb, 16) as usize;
            for k in 0..quin_count {
                let o = SUPERBLOCK_HEADER + k * QUIN_SIZE;
                if o + QUIN_SIZE > sb.len() {
                    break;
                }
                out.push(crate::NQuin {
                    subject: rd(&sb, o),
                    predicate: rd(&sb, o + 8),
                    object: rd(&sb, o + 16),
                    context: rd(&sb, o + 24),
                    metadata: rd(&sb, o + 32),
                    parity: rd(&sb, o + 40),
                });
            }
        }
        Ok(out)
    }
}

/// BIDX binary search (shared with sidecar format).
pub fn bidx_blocks_for_hash(bidx: &[u8], object_hash: u64) -> Vec<usize> {
    match volume::bidx_block_range_for_hash(bidx, object_hash) {
        Ok(Some(range)) => (range.start..range.end).collect(),
        Ok(None) | Err(_) => Vec::new(),
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::mini_parser::hash_token;
    use tempfile::{NamedTempFile, TempDir};

    fn sample_quin(subj: &str, pred: &str, obj: &str) -> (NQuin, HashMap<u64, String>) {
        let mut lex = HashMap::new();
        let sh = hash_token(subj);
        let ph = hash_token(pred);
        let oh = hash_token(obj);
        lex.insert(sh, subj.to_string());
        lex.insert(ph, pred.to_string());
        lex.insert(oh, obj.to_string());
        let q = NQuin {
            subject: sh,
            predicate: ph,
            object: oh,
            context: 0,
            metadata: 0,
            parity: 0,
        };
        (q, lex)
    }

    #[test]
    fn unified_volume_roundtrip() {
        let (q1, mut lex) = sample_quin("Patient", "fever", "True");
        let (q2, lex2) = sample_quin("Patient", "has", "pain");
        lex.extend(lex2);

        let mut blocks = vec![vec![q1], vec![q2]];
        blocks.sort_by_key(|chunk| chunk[0].object);

        let tmp = NamedTempFile::new().unwrap();
        let ranges: Vec<_> = blocks
            .iter()
            .map(|chunk| {
                let h = chunk[0].object;
                (h, h)
            })
            .collect();
        write_unified_volume(tmp.path(), &lex, &ranges, &blocks).unwrap();

        let vol = Q42Volume::open(tmp.path()).unwrap();
        assert_eq!(vol.block_count(), 2);
        assert!(vol.lex_view().unwrap().contains(q1.object));

        let hits = vol.bidx_blocks_for_hash(q1.object);
        assert!(!hits.is_empty(), "bidx miss for object hash {}", q1.object);

        let mut block = [0u8; SUPERBLOCK_SIZE];
        vol.read_superblock_into(hits[0], &mut block).unwrap();
        let active = u64::from_le_bytes(block[16..24].try_into().unwrap());
        assert_eq!(active, 1);
    }

    #[test]
    fn exhaustive_verifier_checks_decoded_quins_against_bidx() {
        let tmp = NamedTempFile::new().unwrap();
        let mut quin = NQuin {
            subject: 11,
            predicate: 22,
            object: 33,
            context: 44,
            metadata: 55,
            parity: 0,
        };
        quin.parity = NQuin::calculate_parity(
            quin.subject,
            quin.predicate,
            quin.object,
            quin.context,
            quin.metadata,
        );
        write_unified_volume(
            tmp.path(),
            &HashMap::new(),
            &[(quin.object, quin.object)],
            &[vec![quin]],
        )
        .unwrap();
        let volume = Q42Volume::open(tmp.path()).unwrap();
        assert_eq!(
            volume.verify_all_blocks().unwrap(),
            Q42VerificationReceipt {
                blocks_verified: 1,
                quins_verified: 1,
            }
        );
    }

    #[test]
    fn logical_root_verifier_checks_all_manifest_children() {
        let dir = tempfile::TempDir::new().unwrap();
        let child = dir.path().join("child.q42");
        let root = dir.path().join("root.q42");
        let mut quin = NQuin {
            subject: 101,
            predicate: 202,
            object: 303,
            context: 404,
            metadata: 0,
            parity: 0,
        };
        quin.recalculate_parity();
        write_unified_volume(
            &child,
            &HashMap::new(),
            &[(quin.object, quin.object)],
            &[vec![quin]],
        )
        .unwrap();
        let manifest = Q42VolumeManifest {
            generation: 1,
            segments: vec![
                Q42VolumeManifest::segment_from_file(&child, "child.q42".to_string()).unwrap(),
            ],
            lexicon_segments: Vec::new(),
        };
        write_volume_root(&root, &manifest).unwrap();
        let set = Q42VolumeSet::open_root(&root).unwrap();
        assert_eq!(
            set.verify_all(&root).unwrap(),
            Q42VerificationReceipt {
                blocks_verified: 1,
                quins_verified: 1,
            }
        );
    }

    #[test]
    fn bidx_heavy_hitter_is_complete_and_caller_buffered() {
        let (q, lex) = sample_quin("shared", "has", "high-frequency-object");
        let blocks = vec![vec![q]; 5];
        let ranges = vec![(q.object, q.object); 5];
        let tmp = NamedTempFile::new().unwrap();
        write_unified_volume(tmp.path(), &lex, &ranges, &blocks).unwrap();

        let vol = Q42Volume::open(tmp.path()).unwrap();
        assert_eq!(vol.bidx_blocks_for_hash(q.object), vec![0, 1, 2, 3, 4]);

        let mut page = [usize::MAX; 2];
        let first = vol
            .bidx_blocks_for_hash_into(q.object, 0, &mut page)
            .unwrap()
            .unwrap();
        assert_eq!(first.range, BidxBlockRange { start: 0, end: 5 });
        assert_eq!(first.returned, 2);
        assert_eq!(&page, &[0, 1]);
        assert_eq!(first.next_cursor, Some(2));

        let second = vol
            .bidx_blocks_for_hash_into(q.object, first.next_cursor.unwrap(), &mut page)
            .unwrap()
            .unwrap();
        assert_eq!(&page, &[2, 3]);
        assert_eq!(second.next_cursor, Some(4));

        let third = vol
            .bidx_blocks_for_hash_into(q.object, second.next_cursor.unwrap(), &mut page)
            .unwrap()
            .unwrap();
        assert_eq!(third.returned, 1);
        assert_eq!(page[0], 4);
        assert_eq!(third.next_cursor, None);
        assert!(vol.bidx_blocks_for_hash_into(q.object, 0, &mut []).is_err());
    }

    #[test]
    fn embedded_root_manifest_opens_immutable_child_segments() {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("root.q42");
        let first_path = dir.path().join("segment-000.q42");
        let second_path = dir.path().join("segment-001.q42");
        let (first_q, first_lex) = sample_quin("s-1", "p", "o-1");
        let (second_q, second_lex) = sample_quin("s-2", "p", "o-2");
        let mut inputs = vec![(first_q, first_lex), (second_q, second_lex)];
        inputs.sort_unstable_by_key(|(quin, _)| quin.object);
        write_unified_volume(
            &first_path,
            &inputs[0].1,
            &[(inputs[0].0.object, inputs[0].0.object)],
            &[vec![inputs[0].0]],
        )
        .unwrap();
        write_unified_volume(
            &second_path,
            &inputs[1].1,
            &[(inputs[1].0.object, inputs[1].0.object)],
            &[vec![inputs[1].0]],
        )
        .unwrap();
        let manifest = Q42VolumeManifest {
            generation: 7,
            segments: vec![
                Q42VolumeManifest::segment_from_file(&first_path, "segment-000.q42".into())
                    .unwrap(),
                Q42VolumeManifest::segment_from_file(&second_path, "segment-001.q42".into())
                    .unwrap(),
            ],
            lexicon_segments: vec![],
        };
        write_volume_root(&root, &manifest).unwrap();

        let root_volume = Q42Volume::open(&root).unwrap();
        assert_eq!(root_volume.block_count(), 0);
        assert_eq!(
            root_volume.volume_manifest().unwrap(),
            Some(manifest.clone())
        );
        let set = Q42VolumeSet::open_root(&root).unwrap();
        assert_eq!(set.manifest().generation, 7);
        assert_eq!(set.segments().len(), 2);
        set.verify_segment_hashes(&root).unwrap();
    }

    #[test]
    fn open_rejects_mismatched_directory_length() {
        let (q, lex) = sample_quin("s", "p", "o");
        let tmp = NamedTempFile::new().unwrap();
        write_unified_volume(tmp.path(), &lex, &[(q.object, q.object)], &[vec![q]]).unwrap();
        let mut bytes = std::fs::read(tmp.path()).unwrap();
        bytes[48..56].copy_from_slice(&0u64.to_le_bytes());
        std::fs::write(tmp.path(), bytes).unwrap();
        assert!(Q42Volume::open(tmp.path()).is_err());
    }

    #[test]
    fn decompression_rejects_directory_size_disagreement() {
        let (q, lex) = sample_quin("s", "p", "o");
        let tmp = NamedTempFile::new().unwrap();
        write_unified_volume(tmp.path(), &lex, &[(q.object, q.object)], &[vec![q]]).unwrap();
        let mut bytes = std::fs::read(tmp.path()).unwrap();
        let data_offset = u64::from_le_bytes(bytes[56..64].try_into().unwrap()) as usize;
        bytes[data_offset..data_offset + 4].copy_from_slice(&1u32.to_le_bytes());
        std::fs::write(tmp.path(), bytes).unwrap();
        let vol = Q42Volume::open(tmp.path()).unwrap();
        let mut out = [0u8; SUPERBLOCK_SIZE];
        assert!(vol.read_superblock_into(0, &mut out).is_err());
    }

    /// Regression: `read_all_quins` must reconstruct every stored Quin across
    /// SuperBlocks. A `.q42` is not a flat 48-byte array — the CLI query path used
    /// to `bytemuck::cast_slice` the raw file and panic (`OutputSliceWouldHaveSlop`)
    /// because the file length is not a multiple of `QUIN_SIZE`.
    #[test]
    fn read_all_quins_roundtrip() {
        let (q1, mut lex) = sample_quin("Alice", "rdf:type", "values:NaturalPerson");
        let (q2, lex2) = sample_quin("Bob", "values:claims", "values:Right");
        let (q3, lex3) = sample_quin("AcmeCorp", "rdf:type", "values:CorporatePerson");
        lex.extend(lex2);
        lex.extend(lex3);

        let mut blocks = vec![vec![q1], vec![q2], vec![q3]];
        blocks.sort_by_key(|chunk| chunk[0].object);
        let ranges: Vec<_> = blocks.iter().map(|c| (c[0].object, c[0].object)).collect();

        let tmp = NamedTempFile::new().unwrap();
        write_unified_volume(tmp.path(), &lex, &ranges, &blocks).unwrap();

        let vol = Q42Volume::open(tmp.path()).unwrap();
        let quins = vol.read_all_quins().unwrap();
        assert_eq!(
            quins.len(),
            3,
            "read_all_quins must return every stored quin"
        );
        for q in [q1, q2, q3] {
            assert!(
                quins.iter().any(|r| r.subject == q.subject
                    && r.predicate == q.predicate
                    && r.object == q.object),
                "read_all_quins dropped a quin: {q:?}"
            );
        }
    }

    /// The streaming ingest path (`turtle_doc` → `ExternalSorter` → `merge`) must embed a
    /// populated Q42LEX section at the FRONT of the `.q42` — no separate `.lex` sidecar —
    /// so literal text and IRIs are recoverable from the volume alone.
    #[test]
    fn streaming_ingest_embeds_recoverable_lex() {
        use crate::external_sort::ExternalSorter;
        use crate::lexicon::generate_60bit_token;
        use crate::sparql_library::parsers::turtle_doc::parse_turtle_doc_into;

        let doc = r#"
@prefix dc:     <http://purl.org/dc/terms/> .
@prefix values: <https://ns.webcivics.net/values/> .
@prefix doc:    <https://ns.webcivics.net/values/inst#> .
doc:article-1 a values:Undertaking ;
    dc:title "Article 1" ;
    values:originalText "Each Member undertakes to suppress forced labour." .
"#;
        let tmp_dir = std::env::temp_dir().join(format!("q42_lex_rt_{}", std::process::id()));
        let mut sorter = ExternalSorter::new(tmp_dir);
        parse_turtle_doc_into(doc.as_bytes(), 0, &mut sorter).unwrap();
        let out = NamedTempFile::new().unwrap();
        sorter.merge(out.path()).unwrap();

        let vol = Q42Volume::open(out.path()).unwrap();
        let lex = vol
            .lex_view()
            .expect("volume must carry an embedded front-of-file Q42LEX section");

        // The verbatim literal is recoverable from the .q42 alone — the CML prerequisite.
        let lit = "Each Member undertakes to suppress forced labour.";
        assert_eq!(
            lex.lookup_owned(generate_60bit_token(lit.as_bytes())),
            Some(lit.to_string())
        );
        // Expanded IRIs are recoverable too (queries become human-readable).
        // The undertaking IRI is stored namespaced (v4 lexicon): prove both the
        // full reassembly and the (namespace, local) split.
        let undertaking = "https://ns.webcivics.net/values/Undertaking";
        let token = generate_60bit_token(undertaking.as_bytes());
        assert_eq!(lex.lookup_owned(token), Some(undertaking.to_string()));
        let (ns, local) = lex.lookup_parts(token).expect("namespaced IRI parts");
        assert_eq!(ns, "https://ns.webcivics.net/values/");
        assert_eq!(local, "Undertaking");
    }

    /// `finish_to_bytes` must yield the same recoverable volume as `finish` writes to disk —
    /// the in-memory path used to embed a `.q42` inside a `.hmc` bundle.
    #[test]
    fn finish_to_bytes_matches_a_readable_on_disk_volume() {
        let (q1, mut lex) = sample_quin("Heart", "geo:bodySystem", "circulatory");
        let (q2, lex2) = sample_quin("Lung", "geo:bodySystem", "respiratory");
        lex.extend(lex2);
        let mut blocks = vec![vec![q1], vec![q2]];
        blocks.sort_by_key(|c| c[0].object);

        let mut builder = UnifiedVolumeBuilder::with_lex_map(&lex).unwrap();
        for (seq, chunk) in blocks.iter().enumerate() {
            builder.push_block(seq as u64, chunk).unwrap();
        }
        let bytes = builder.finish_to_bytes();

        assert!(bytes.starts_with(&Q42_MAGIC), "bytes are a Q42 volume");
        // The bytes open as a valid unified volume with every fact recoverable.
        let tmp = NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), &bytes).unwrap();
        let vol = Q42Volume::open(tmp.path()).unwrap();
        assert_eq!(vol.block_count(), 2);
        let quins = vol.read_all_quins().unwrap();
        assert_eq!(quins.len(), 2);
        let lexv = vol.lex_view().unwrap();
        let vals: Vec<String> = quins
            .iter()
            .filter_map(|q| lexv.lookup_owned(q.object))
            .collect();
        assert!(vals.iter().any(|v| v == "circulatory") && vals.iter().any(|v| v == "respiratory"));
    }

    #[test]
    fn v2_magic_detected() {
        let (q, lex) = sample_quin("a", "b", "c");
        let tmp = NamedTempFile::new().unwrap();
        write_unified_volume(tmp.path(), &lex, &[(q.object, q.object)], &[vec![q]]).unwrap();
        assert!(is_unified_volume(tmp.path()).unwrap());
    }
}

/// Streaming append-only interface for Q42 Unified Volumes.
/// Allows continuous block accumulation without loading the entire volume in memory.
#[cfg(not(target_arch = "wasm32"))]
pub struct StreamingVolumeAppender {
    file: std::fs::File,
    header: Q42VolumeHeader,
    block_ranges: Vec<(u64, u64)>,
    dir_entries: Vec<BlockDirectoryEntry>,
    dag_store: crate::git_bridge::DagStore,
    author_did: u64,
    last_dag_hash: [u8; 32],
    last_object_hash: Option<u64>,
}

#[cfg(not(target_arch = "wasm32"))]
impl StreamingVolumeAppender {
    /// Create a new streaming volume at `path` — writes the v4 header
    /// eagerly; rejects non-empty files (immutable segments only).
    pub fn new(path: &std::path::Path) -> std::io::Result<Self> {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(path)?;

        let header = Q42VolumeHeader {
            magic: Q42_MAGIC,
            version: Q42_VERSION_V4,
            flags: FLAG_BLOCKS_LZ4 | FLAG_OBJECT_SORTED,
            lex_offset: HEADER_SIZE as u64,
            lex_length: 0,
            bidx_offset: HEADER_SIZE as u64,
            bidx_length: 0,
            block_dir_offset: HEADER_SIZE as u64,
            block_dir_length: 0,
            data_offset: HEADER_SIZE as u64,
            data_length: 0,
            block_count: 0,
            block_size: SUPERBLOCK_SIZE as u32,
            quins_per_block: QUINS_PER_BLOCK as u32,
            temporal_index_offset: 0,
            temporal_index_length: 0,
            merkle_root: [0; 32],
            assertion_timestamp: 0,
            dag_root_offset: 0,
            dag_root_length: 0,
            natural_person_did_offset: 0,
            software_agent_did_offset: 0,
            _reserved: [0; 80],
        };

        if file.metadata()?.len() != 0 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "StreamingVolumeAppender cannot reopen a Q42 volume; publish a new immutable segment",
            ));
        }
        {
            use std::io::{Seek, SeekFrom, Write};
            file.seek(SeekFrom::Start(0))?;
            file.write_all(&header_to_bytes(&header))?;
        }

        Ok(Self {
            file,
            header,
            block_ranges: Vec::new(),
            dir_entries: Vec::new(),
            dag_store: crate::git_bridge::DagStore::new(),
            author_did: 0,
            last_dag_hash: [0u8; 32],
            last_object_hash: None,
        })
    }

    /// Set the author DID recorded on DAG commit nodes.
    pub fn with_author_did(mut self, did: u64) -> Self {
        self.author_did = did;
        self
    }

    /// Append one SuperBlock incrementally — same global object-sort
    /// enforcement, LZ4 compression, and DAG commit as the batch
    /// builder, but streamed straight to the file.
    pub fn append_block(&mut self, seq_id: u64, quins: &[NQuin]) -> std::io::Result<()> {
        let (min_hash, max_hash) = object_range(quins)?;
        if let Some(previous) = self.last_object_hash {
            if min_hash < previous {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Q42 streaming blocks must be globally sorted by object hash",
                ));
            }
        }
        self.block_ranges.push((min_hash, max_hash));

        let raw = encode_superblock(seq_id, quins);
        let compressed = lz4_flex::compress_prepend_size(&raw);

        use std::io::{Seek, SeekFrom, Write};
        let append_offset = self.header.data_offset + self.header.data_length;
        self.file.seek(SeekFrom::Start(append_offset))?;

        self.dir_entries.push(BlockDirectoryEntry {
            rel_offset: self.header.data_length,
            comp_len: compressed.len() as u32,
            uncomp_len: SUPERBLOCK_SIZE as u32,
        });

        self.file.write_all(&compressed)?;
        self.header.data_length += compressed.len() as u64;
        self.header.block_count += 1;

        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let msg = format!("runtime block {}", seq_id);

        self.last_dag_hash = if self.last_dag_hash == [0u8; 32] {
            self.dag_store
                .genesis_node(quins, self.author_did, ts, &msg)
        } else {
            self.dag_store
                .commit_node(self.last_dag_hash, quins, self.author_did, ts, &msg)
        };
        self.last_object_hash = Some(max_hash);

        // Write BIDX and Directory at the end
        let bidx_bytes = encode_bidx(&self.block_ranges);
        self.header.bidx_offset = self.header.data_offset + self.header.data_length;
        self.header.bidx_length = bidx_bytes.len() as u64;
        self.file.write_all(&bidx_bytes)?;

        self.header.block_dir_offset = self.header.bidx_offset + self.header.bidx_length;
        self.header.block_dir_length = (self.dir_entries.len() * BlockDirectoryEntry::SIZE) as u64;
        let mut dir_bytes = Vec::with_capacity(self.header.block_dir_length as usize);
        for entry in &self.dir_entries {
            dir_bytes.extend_from_slice(&entry.rel_offset.to_le_bytes());
            dir_bytes.extend_from_slice(&entry.comp_len.to_le_bytes());
            dir_bytes.extend_from_slice(&entry.uncomp_len.to_le_bytes());
        }
        self.file.write_all(&dir_bytes)?;

        // Write DAG
        let dag_bytes = self.dag_store.serialize();
        self.header.dag_root_offset = self.header.block_dir_offset + self.header.block_dir_length;
        self.header.dag_root_length = dag_bytes.len() as u64;
        self.file.write_all(&dag_bytes)?;

        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(self.last_dag_hash);
        self.header.merkle_root = h.finalize().into();
        self.header.assertion_timestamp = ts;

        // Update header
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&header_to_bytes(&self.header))?;
        self.file.sync_all()?;

        Ok(())
    }
}
