//! Zero-copy `mmap` 12-bit K-anonymous shard filter for `Anchor128` and `Anchor92`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! Resolves `/public/shards/{000..fff}.q42` outside the mutable 42 MiB Prolog
//! Sentinel arena using 64-byte cache-line-aligned records, deterministic
//! `k >= 1,024` decoy padding, CRC-32C payload verification, and constant-time
//! byte comparisons over zero-heap binary search.

use core::fmt;
use core::mem::{align_of, size_of};
use core::ops::Deref;

use bytemuck::{Pod, Zeroable};
use subtle::{Choice, ConditionallySelectable, ConstantTimeEq};

use crate::container_10d::crc32c::crc32c;

#[cfg(not(target_endian = "little"))]
compile_error!("KAnonShardView requires a little-endian target for zero-copy mmap layout");

/// 8-byte binary container magic for K-anonymous anchor routing shards.
pub const KANON_SHARD_MAGIC: [u8; 8] = *b"Q42KSH01";
/// Current K-anonymous shard binary format version.
pub const KANON_SHARD_VERSION: u16 = 1;
/// Cache-line and record alignment in bytes.
pub const KANON_SHARD_ALIGN: usize = 64;
/// Fixed header byte size.
pub const KANON_SHARD_HEADER_BYTES: usize = 64;
/// Fixed entry byte size.
pub const KANON_SHARD_ENTRY_BYTES: usize = 64;
/// Maximum valid 12-bit shard identifier (`0..=4095`).
pub const KANON_MAX_SHARD_ID: u16 = 4095;
/// Minimum enforced K-anonymity cardinality per shard.
pub const KANON_MIN_ANONYMITY_SET: u32 = 1024;
/// Active byte length of `/public/shards/{xxx}.q42`.
pub const KANON_SHARD_PATH_LEN: usize = 22;

/// Entry kind: indistinguishable decoy padding (`0`).
pub const KANON_ANCHOR_KIND_DUMMY_DECOY: u8 = 0;
/// Entry kind: Profile A 128-bit `CreationTreeAnchor` digest (`1`).
pub const KANON_ANCHOR_KIND_ANCHOR_128: u8 = 1;
/// Entry kind: Profile B 92-bit `Anchor92` key left-aligned into 12 bytes (`2`).
pub const KANON_ANCHOR_KIND_ANCHOR_92: u8 = 2;

/// Header flag: entries are lexicographically sorted by `anchor_bytes`.
pub const KANON_FLAG_SORTED_LEX: u32 = 1 << 0;
/// Header flag: shard is padded to at least `min_k_anonymity` entries.
pub const KANON_FLAG_K_PADDED: u32 = 1 << 1;

const DECOY_DOMAIN_SEPARATOR: &[u8] = b"Q42KSH01-DECOY-V1";
const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";

/// Entry classification discriminant stored in [`KAnonShardEntry::anchor_kind`].
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KAnonAnchorKind {
    DummyDecoyPadding = KANON_ANCHOR_KIND_DUMMY_DECOY,
    Anchor128 = KANON_ANCHOR_KIND_ANCHOR_128,
    Anchor92 = KANON_ANCHOR_KIND_ANCHOR_92,
}

impl TryFrom<u8> for KAnonAnchorKind {
    type Error = KAnonShardError;

    #[inline]
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            KANON_ANCHOR_KIND_DUMMY_DECOY => Ok(Self::DummyDecoyPadding),
            KANON_ANCHOR_KIND_ANCHOR_128 => Ok(Self::Anchor128),
            KANON_ANCHOR_KIND_ANCHOR_92 => Ok(Self::Anchor92),
            other => Err(KAnonShardError::InvalidAnchorKind(other)),
        }
    }
}

/// Fail-closed validation, build, and lookup errors for K-anonymous shards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KAnonShardError {
    ShardIdOutOfRange(u16),
    AnonymitySetTooSmall { provided: usize, minimum: usize },
    InvalidAnchorKind(u8),
    RealEntryCannotBeDecoy,
    InvalidAnchor92Padding,
    ShardPrefixMismatch { expected: u16, actual: u16 },
    NonZeroReserved,
    BufferTooSmall { required: usize, provided: usize },
    UnalignedBuffer { addr: usize, required_align: usize },
    UnalignedLength { len: usize, required_align: usize },
    InvalidMagic,
    UnsupportedVersion(u16),
    LengthMismatch { expected: usize, actual: usize },
    PayloadCrcMismatch { expected: u32, actual: u32 },
    UnsortedEntries { index: usize },
    ArithmeticOverflow,
    DecoyCollisionExhausted,
}

impl fmt::Display for KAnonShardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ShardIdOutOfRange(id) => write!(f, "shard_id {id} exceeds 12-bit max 4095"),
            Self::AnonymitySetTooSmall { provided, minimum } => {
                write!(f, "anonymity set {provided} is below required minimum {minimum}")
            }
            Self::InvalidAnchorKind(k) => write!(f, "invalid anchor_kind {k}"),
            Self::RealEntryCannotBeDecoy => write!(f, "real_entries cannot have anchor_kind 0"),
            Self::InvalidAnchor92Padding => write!(f, "Anchor92 trailing 4 bytes must be zero"),
            Self::ShardPrefixMismatch { expected, actual } => {
                write!(f, "entry top-12-bit shard {actual:#05x} != shard {expected:#05x}")
            }
            Self::NonZeroReserved => write!(f, "non-zero reserved/padding bytes"),
            Self::BufferTooSmall { required, provided } => {
                write!(f, "buffer too small: need >= {required} bytes, got {provided}")
            }
            Self::UnalignedBuffer { addr, required_align } => {
                write!(f, "buffer pointer {addr:#x} is not {required_align}-byte aligned")
            }
            Self::UnalignedLength { len, required_align } => {
                write!(f, "buffer length {len} is not a multiple of {required_align}")
            }
            Self::InvalidMagic => write!(f, "invalid KAnonShard magic (expected Q42KSH01)"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported KAnonShard version {v}"),
            Self::LengthMismatch { expected, actual } => {
                write!(f, "byte length {actual} != expected {expected}")
            }
            Self::PayloadCrcMismatch { expected, actual } => {
                write!(f, "payload CRC-32C mismatch: header {expected:#010x} != {actual:#010x}")
            }
            Self::UnsortedEntries { index } => {
                write!(f, "entries out of lexicographical order at index {index}")
            }
            Self::ArithmeticOverflow => write!(f, "arithmetic overflow in shard layout"),
            Self::DecoyCollisionExhausted => write!(f, "exhausted decoy collision retries"),
        }
    }
}

impl std::error::Error for KAnonShardError {}

/// 64-byte cache-line-aligned container header for `/public/shards/{xxx}.q42`.
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct KAnonShardHeader {
    pub magic: [u8; 8],
    pub version: u16,
    pub shard_id: u16,
    pub entry_count: u32,
    pub min_k_anonymity: u32,
    pub flags: u32,
    pub payload_crc32c: u32,
    pub reserved: [u8; 36],
}

/// Fixed 64-byte sorted entry record (`Anchor128`, `Anchor92`, or `DummyDecoyPadding`).
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct KAnonShardEntry {
    pub anchor_bytes: [u8; 16],
    pub route_pointer_hash: [u8; 32],
    pub epoch_id: u32,
    pub flags: u16,
    pub anchor_kind: u8,
    pub reserved: [u8; 9],
}

/// 64-byte aligned block for owned in-memory shard buffers when not using `mmap`.
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct KAnonShardBlock(pub [u8; KANON_SHARD_ALIGN]);

/// Owned 64-byte-aligned byte buffer suitable for [`KAnonShardView::open`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlignedShardBytes {
    blocks: Vec<KAnonShardBlock>,
}

impl AlignedShardBytes {
    /// Copy a 64-byte-multiple slice into a 64-byte pointer-aligned buffer.
    pub fn from_slice(bytes: &[u8]) -> Result<Self, KAnonShardError> {
        if bytes.len() % KANON_SHARD_ALIGN != 0 {
            return Err(KAnonShardError::UnalignedLength {
                len: bytes.len(),
                required_align: KANON_SHARD_ALIGN,
            });
        }
        let block_count = bytes.len() / KANON_SHARD_ALIGN;
        let mut blocks = vec![KAnonShardBlock::zeroed(); block_count];
        let dst: &mut [u8] = bytemuck::cast_slice_mut(&mut blocks);
        dst.copy_from_slice(bytes);
        Ok(Self { blocks })
    }

    #[inline]
    pub fn as_slice(&self) -> &[u8] {
        bytemuck::cast_slice(&self.blocks)
    }
}

impl Deref for AlignedShardBytes {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

const _: () = assert!(size_of::<KAnonShardHeader>() == KANON_SHARD_HEADER_BYTES);
const _: () = assert!(align_of::<KAnonShardHeader>() == KANON_SHARD_ALIGN);
const _: () = assert!(size_of::<KAnonShardEntry>() == KANON_SHARD_ENTRY_BYTES);
const _: () = assert!(align_of::<KAnonShardEntry>() == KANON_SHARD_ALIGN);
const _: () = assert!(size_of::<KAnonShardBlock>() == KANON_SHARD_ALIGN);
const _: () = assert!(align_of::<KAnonShardBlock>() == KANON_SHARD_ALIGN);

/// Extract the top 12 bits (`0..=4095`) from a 16-byte anchor key.
#[inline]
pub const fn extract_shard_id(anchor_bytes: &[u8; 16]) -> u16 {
    ((anchor_bytes[0] as u16) << 4) | ((anchor_bytes[1] as u16) >> 4)
}

/// Extract the top 12 bits (`0..=4095`) from a 12-byte left-aligned `Anchor92` key.
#[inline]
pub const fn extract_shard_id_12b(anchor92_12b: &[u8; 12]) -> u16 {
    ((anchor92_12b[0] as u16) << 4) | ((anchor92_12b[1] as u16) >> 4)
}

/// Pack a 12-bit `shard_id` and 80-bit `digest_80` into a left-aligned `[u8; 12]` `Anchor92` key.
pub const fn pack_anchor92_12b(
    shard_id: u16,
    digest_80: &[u8; 10],
) -> Result<[u8; 12], KAnonShardError> {
    if shard_id > KANON_MAX_SHARD_ID {
        return Err(KAnonShardError::ShardIdOutOfRange(shard_id));
    }
    let mut out = [0u8; 12];
    out[0] = (shard_id >> 4) as u8;
    out[1] = (((shard_id & 0x0F) as u8) << 4) | (digest_80[0] >> 4);
    let mut i = 0;
    while i < 9 {
        out[2 + i] = (digest_80[i] << 4) | (digest_80[i + 1] >> 4);
        i += 1;
    }
    out[11] = digest_80[9] << 4;
    Ok(out)
}

/// Format `/public/shards/{xxx}.q42` into a zero-padded 24-byte stack buffer.
pub const fn shard_path(shard_id: u16) -> Result<[u8; 24], KAnonShardError> {
    if shard_id > KANON_MAX_SHARD_ID {
        return Err(KAnonShardError::ShardIdOutOfRange(shard_id));
    }
    let mut buf = [0u8; 24];
    let prefix = b"/public/shards/";
    let mut i = 0;
    while i < prefix.len() {
        buf[i] = prefix[i];
        i += 1;
    }
    buf[15] = HEX_LOWER[((shard_id >> 8) & 0x0F) as usize];
    buf[16] = HEX_LOWER[((shard_id >> 4) & 0x0F) as usize];
    buf[17] = HEX_LOWER[(shard_id & 0x0F) as usize];
    buf[18] = b'.';
    buf[19] = b'q';
    buf[20] = b'4';
    buf[21] = b'2';
    Ok(buf)
}

impl KAnonShardEntry {
    /// Construct an `Anchor128` shard entry.
    #[inline]
    pub const fn new_anchor128(
        digest_128: [u8; 16],
        route_pointer_hash: [u8; 32],
        epoch_id: u32,
        flags: u16,
    ) -> Self {
        Self {
            anchor_bytes: digest_128,
            route_pointer_hash,
            epoch_id,
            flags,
            anchor_kind: KANON_ANCHOR_KIND_ANCHOR_128,
            reserved: [0u8; 9],
        }
    }

    /// Construct an `Anchor92` shard entry (12 bytes left-aligned + 4 zero bytes).
    #[inline]
    pub const fn new_anchor92(
        anchor92_12b: [u8; 12],
        route_pointer_hash: [u8; 32],
        epoch_id: u32,
        flags: u16,
    ) -> Self {
        let mut anchor_bytes = [0u8; 16];
        let mut i = 0;
        while i < 12 {
            anchor_bytes[i] = anchor92_12b[i];
            i += 1;
        }
        Self {
            anchor_bytes,
            route_pointer_hash,
            epoch_id,
            flags,
            anchor_kind: KANON_ANCHOR_KIND_ANCHOR_92,
            reserved: [0u8; 9],
        }
    }

    /// Construct an `Anchor92` shard entry from `shard_id` and `digest_80`.
    pub const fn new_anchor92_parts(
        shard_id: u16,
        digest_80: &[u8; 10],
        route_pointer_hash: [u8; 32],
        epoch_id: u32,
        flags: u16,
    ) -> Result<Self, KAnonShardError> {
        match pack_anchor92_12b(shard_id, digest_80) {
            Ok(key) => Ok(Self::new_anchor92(key, route_pointer_hash, epoch_id, flags)),
            Err(e) => Err(e),
        }
    }

    /// Return the 12-bit shard prefix derived from `anchor_bytes`.
    #[inline]
    pub const fn shard_id(&self) -> u16 {
        extract_shard_id(&self.anchor_bytes)
    }

    /// Decode `anchor_kind` fail-closed.
    #[inline]
    pub fn kind(&self) -> Result<KAnonAnchorKind, KAnonShardError> {
        KAnonAnchorKind::try_from(self.anchor_kind)
    }

    /// Return the 12-byte key slice when `anchor_kind == Anchor92` and padding is zero.
    pub const fn anchor92_bytes(&self) -> Option<[u8; 12]> {
        if self.anchor_kind != KANON_ANCHOR_KIND_ANCHOR_92
            || self.anchor_bytes[12] != 0
            || self.anchor_bytes[13] != 0
            || self.anchor_bytes[14] != 0
            || self.anchor_bytes[15] != 0
        {
            return None;
        }
        Some([
            self.anchor_bytes[0], self.anchor_bytes[1], self.anchor_bytes[2], self.anchor_bytes[3],
            self.anchor_bytes[4], self.anchor_bytes[5], self.anchor_bytes[6], self.anchor_bytes[7],
            self.anchor_bytes[8], self.anchor_bytes[9], self.anchor_bytes[10], self.anchor_bytes[11],
        ])
    }
}

fn validate_entry_fields(
    entry: &KAnonShardEntry,
    expected_shard_id: u16,
    allow_decoy: bool,
) -> Result<(), KAnonShardError> {
    let kind = KAnonAnchorKind::try_from(entry.anchor_kind)?;
    if !allow_decoy && kind == KAnonAnchorKind::DummyDecoyPadding {
        return Err(KAnonShardError::RealEntryCannotBeDecoy);
    }
    if kind == KAnonAnchorKind::Anchor92 && entry.anchor_bytes[12..16] != [0u8; 4] {
        return Err(KAnonShardError::InvalidAnchor92Padding);
    }
    if entry.reserved != [0u8; 9] {
        return Err(KAnonShardError::NonZeroReserved);
    }
    let actual_shard = extract_shard_id(&entry.anchor_bytes);
    if actual_shard != expected_shard_id {
        return Err(KAnonShardError::ShardPrefixMismatch {
            expected: expected_shard_id,
            actual: actual_shard,
        });
    }
    Ok(())
}

fn derive_decoy_entry(
    shard_id: u16,
    decoy_seed: &[u8; 32],
    decoy_index: u64,
    nonce: u32,
    default_epoch: u32,
    zero_tail_bytes: bool,
) -> KAnonShardEntry {
    let mut hasher = blake3::Hasher::new();
    hasher.update(DECOY_DOMAIN_SEPARATOR);
    hasher.update(decoy_seed);
    hasher.update(&shard_id.to_le_bytes());
    hasher.update(&decoy_index.to_le_bytes());
    hasher.update(&nonce.to_le_bytes());
    let mut xof = [0u8; 48];
    hasher.finalize_xof().fill(&mut xof);

    let mut anchor_bytes = [0u8; 16];
    anchor_bytes.copy_from_slice(&xof[..16]);
    anchor_bytes[0] = (shard_id >> 4) as u8;
    anchor_bytes[1] = (((shard_id & 0x0F) as u8) << 4) | (anchor_bytes[1] & 0x0F);
    if zero_tail_bytes {
        anchor_bytes[12..16].fill(0);
    }

    let mut route_pointer_hash = [0u8; 32];
    route_pointer_hash.copy_from_slice(&xof[16..48]);

    KAnonShardEntry {
        anchor_bytes,
        route_pointer_hash,
        epoch_id: default_epoch,
        flags: 0,
        anchor_kind: KANON_ANCHOR_KIND_DUMMY_DECOY,
        reserved: [0u8; 9],
    }
}

/// Build a 64-byte-aligned K-anonymous routing shard sorted by `anchor_bytes`.
///
/// Deterministically pads with indistinguishable [`KAnonAnchorKind::DummyDecoyPadding`]
/// entries derived from `decoy_seed` until `entry_count >= min_k` (with `min_k >= 1024`),
/// computes payload CRC-32C, and writes header + entries into `out`.
pub fn build_kanon_shard(
    shard_id: u16,
    real_entries: &[KAnonShardEntry],
    min_k: usize,
    decoy_seed: [u8; 32],
    out: &mut Vec<u8>,
) -> Result<(), KAnonShardError> {
    if shard_id > KANON_MAX_SHARD_ID {
        return Err(KAnonShardError::ShardIdOutOfRange(shard_id));
    }
    if min_k < KANON_MIN_ANONYMITY_SET as usize {
        return Err(KAnonShardError::AnonymitySetTooSmall {
            provided: min_k,
            minimum: KANON_MIN_ANONYMITY_SET as usize,
        });
    }
    let mut count_a92 = 0usize;
    let mut count_a128 = 0usize;
    for entry in real_entries {
        validate_entry_fields(entry, shard_id, false)?;
        if entry.anchor_kind == KANON_ANCHOR_KIND_ANCHOR_92 {
            count_a92 += 1;
        } else {
            count_a128 += 1;
        }
    }

    let target_count = real_entries.len().max(min_k);
    let entry_count_u32 = u32::try_from(target_count).map_err(|_| KAnonShardError::ArithmeticOverflow)?;
    let min_k_u32 = u32::try_from(min_k).map_err(|_| KAnonShardError::ArithmeticOverflow)?;
    let payload_len = target_count
        .checked_mul(KANON_SHARD_ENTRY_BYTES)
        .ok_or(KAnonShardError::ArithmeticOverflow)?;
    let total_len = KANON_SHARD_HEADER_BYTES
        .checked_add(payload_len)
        .ok_or(KAnonShardError::ArithmeticOverflow)?;

    let mut real_keys: Vec<[u8; 16]> = real_entries.iter().map(|e| e.anchor_bytes).collect();
    real_keys.sort_unstable();
    real_keys.dedup();

    let mut entries = Vec::with_capacity(target_count);
    entries.extend_from_slice(real_entries);

    let default_epoch = real_entries.first().map_or(0, |e| e.epoch_id);
    let pure_a92 = count_a92 > 0 && count_a128 == 0;
    let mixed = count_a92 > 0 && count_a128 > 0;
    let decoys_needed = target_count - real_entries.len();

    for idx in 0..decoys_needed {
        let zero_tail = pure_a92 || (mixed && (idx % 2 == 1));
        let mut nonce = 0u32;
        let decoy = loop {
            let cand = derive_decoy_entry(
                shard_id,
                &decoy_seed,
                idx as u64,
                nonce,
                default_epoch,
                zero_tail,
            );
            if real_keys.binary_search(&cand.anchor_bytes).is_err() {
                break cand;
            }
            nonce = nonce
                .checked_add(1)
                .ok_or(KAnonShardError::DecoyCollisionExhausted)?;
        };
        entries.push(decoy);
    }

    entries.sort_unstable_by(|a, b| {
        a.anchor_bytes
            .cmp(&b.anchor_bytes)
            .then_with(|| a.anchor_kind.cmp(&b.anchor_kind))
            .then_with(|| a.epoch_id.cmp(&b.epoch_id))
            .then_with(|| a.route_pointer_hash.cmp(&b.route_pointer_hash))
    });

    let payload_bytes: &[u8] = bytemuck::cast_slice(&entries);
    let payload_crc32c = crc32c(payload_bytes);
    let header = KAnonShardHeader {
        magic: KANON_SHARD_MAGIC,
        version: KANON_SHARD_VERSION,
        shard_id,
        entry_count: entry_count_u32,
        min_k_anonymity: min_k_u32,
        flags: KANON_FLAG_SORTED_LEX | KANON_FLAG_K_PADDED,
        payload_crc32c,
        reserved: [0u8; 36],
    };

    out.clear();
    out.reserve(total_len);
    out.extend_from_slice(bytemuck::bytes_of(&header));
    out.extend_from_slice(payload_bytes);
    Ok(())
}

/// Build a 64-byte-pointer-aligned shard buffer in memory (convenient for non-`mmap` callers).
pub fn build_kanon_shard_aligned(
    shard_id: u16,
    real_entries: &[KAnonShardEntry],
    min_k: usize,
    decoy_seed: [u8; 32],
) -> Result<AlignedShardBytes, KAnonShardError> {
    let mut raw = Vec::new();
    build_kanon_shard(shard_id, real_entries, min_k, decoy_seed, &mut raw)?;
    AlignedShardBytes::from_slice(&raw)
}

/// Constant-time lexicographical comparison of two 16-byte keys (`(a < b, a == b)`).
#[inline]
fn ct_cmp_16(a: &[u8; 16], b: &[u8; 16]) -> (Choice, Choice) {
    let mut decided = Choice::from(0u8);
    let mut is_less = Choice::from(0u8);
    let mut i = 0usize;
    while i < 16 {
        let eq = a[i].ct_eq(&b[i]);
        let borrow = (((a[i] as u16).wrapping_sub(b[i] as u16) >> 8) & 1) as u8;
        let lt = Choice::from(borrow);
        is_less |= (!decided) & lt;
        decided |= !eq;
        i += 1;
    }
    (is_less, !decided)
}

/// Zero-copy read-only view over a 64-byte-aligned K-anonymous shard (`mmap` or static slice).
#[derive(Clone, Copy, Debug)]
pub struct KAnonShardView<'a> {
    header: &'a KAnonShardHeader,
    entries: &'a [KAnonShardEntry],
}

impl<'a> KAnonShardView<'a> {
    /// Open and fail-closed validate a zero-copy 64-byte-aligned shard view with zero heap allocation.
    pub fn open(bytes: &'a [u8]) -> Result<Self, KAnonShardError> {
        if bytes.len() < KANON_SHARD_HEADER_BYTES {
            return Err(KAnonShardError::BufferTooSmall {
                required: KANON_SHARD_HEADER_BYTES,
                provided: bytes.len(),
            });
        }
        let addr = bytes.as_ptr() as usize;
        if (addr & (KANON_SHARD_ALIGN - 1)) != 0 {
            return Err(KAnonShardError::UnalignedBuffer {
                addr,
                required_align: KANON_SHARD_ALIGN,
            });
        }
        if (bytes.len() & (KANON_SHARD_ALIGN - 1)) != 0 {
            return Err(KAnonShardError::UnalignedLength {
                len: bytes.len(),
                required_align: KANON_SHARD_ALIGN,
            });
        }

        let header: &'a KAnonShardHeader =
            bytemuck::try_from_bytes(&bytes[..KANON_SHARD_HEADER_BYTES]).map_err(|_| {
                KAnonShardError::UnalignedBuffer {
                    addr,
                    required_align: KANON_SHARD_ALIGN,
                }
            })?;

        if header.magic != KANON_SHARD_MAGIC {
            return Err(KAnonShardError::InvalidMagic);
        }
        if header.version != KANON_SHARD_VERSION {
            return Err(KAnonShardError::UnsupportedVersion(header.version));
        }
        if header.shard_id > KANON_MAX_SHARD_ID {
            return Err(KAnonShardError::ShardIdOutOfRange(header.shard_id));
        }
        if header.min_k_anonymity < KANON_MIN_ANONYMITY_SET {
            return Err(KAnonShardError::AnonymitySetTooSmall {
                provided: header.min_k_anonymity as usize,
                minimum: KANON_MIN_ANONYMITY_SET as usize,
            });
        }
        if header.entry_count < header.min_k_anonymity {
            return Err(KAnonShardError::AnonymitySetTooSmall {
                provided: header.entry_count as usize,
                minimum: header.min_k_anonymity as usize,
            });
        }
        if header.reserved != [0u8; 36] {
            return Err(KAnonShardError::NonZeroReserved);
        }

        let payload_len = (header.entry_count as usize)
            .checked_mul(KANON_SHARD_ENTRY_BYTES)
            .ok_or(KAnonShardError::ArithmeticOverflow)?;
        let expected_len = KANON_SHARD_HEADER_BYTES
            .checked_add(payload_len)
            .ok_or(KAnonShardError::ArithmeticOverflow)?;
        if bytes.len() != expected_len {
            return Err(KAnonShardError::LengthMismatch {
                expected: expected_len,
                actual: bytes.len(),
            });
        }

        let payload_bytes = &bytes[KANON_SHARD_HEADER_BYTES..];
        let computed_crc = crc32c(payload_bytes);
        if computed_crc != header.payload_crc32c {
            return Err(KAnonShardError::PayloadCrcMismatch {
                expected: header.payload_crc32c,
                actual: computed_crc,
            });
        }

        let entries: &'a [KAnonShardEntry] =
            bytemuck::try_cast_slice(payload_bytes).map_err(|_| KAnonShardError::UnalignedBuffer {
                addr: payload_bytes.as_ptr() as usize,
                required_align: KANON_SHARD_ALIGN,
            })?;

        let mut i = 0usize;
        while i < entries.len() {
            validate_entry_fields(&entries[i], header.shard_id, true)?;
            if i > 0 && entries[i - 1].anchor_bytes > entries[i].anchor_bytes {
                return Err(KAnonShardError::UnsortedEntries { index: i });
            }
            i += 1;
        }

        Ok(Self { header, entries })
    }

    #[inline]
    pub const fn header(&self) -> &'a KAnonShardHeader {
        self.header
    }

    #[inline]
    pub const fn entries(&self) -> &'a [KAnonShardEntry] {
        self.entries
    }

    #[inline]
    pub const fn shard_id(&self) -> u16 {
        self.header.shard_id
    }

    #[inline]
    pub const fn entry_count(&self) -> u32 {
        self.header.entry_count
    }

    #[inline]
    pub const fn min_k_anonymity(&self) -> u32 {
        self.header.min_k_anonymity
    }

    /// Format `/public/shards/{xxx}.q42` into a 24-byte stack buffer.
    #[inline]
    pub const fn shard_path(shard_id: u16) -> Result<[u8; 24], KAnonShardError> {
        shard_path(shard_id)
    }

    /// Return the `/public/shards/{xxx}.q42` stack path for this opened shard.
    #[inline]
    pub const fn path(&self) -> [u8; 24] {
        match shard_path(self.header.shard_id) {
            Ok(p) => p,
            Err(_) => [0u8; 24],
        }
    }

    /// Look up a 16-byte `Anchor128` digest using constant-time comparison and zero heap allocation.
    pub fn lookup_anchor128(&self, digest_128: &[u8; 16]) -> Option<KAnonShardEntry> {
        self.lookup_internal(KANON_ANCHOR_KIND_ANCHOR_128, *digest_128)
    }

    /// Look up a 12-byte left-aligned `Anchor92` key using constant-time comparison and zero heap allocation.
    pub fn lookup_anchor92(&self, anchor92_12b: &[u8; 12]) -> Option<KAnonShardEntry> {
        let mut target = [0u8; 16];
        target[..12].copy_from_slice(anchor92_12b);
        self.lookup_internal(KANON_ANCHOR_KIND_ANCHOR_92, target)
    }

    fn lookup_internal(&self, expected_kind: u8, target: [u8; 16]) -> Option<KAnonShardEntry> {
        let len = self.entries.len();
        if len == 0 {
            return None;
        }
        let mut base: u64 = 0;
        let mut size = len;
        while size > 1 {
            let half = size >> 1;
            let mid = (base as usize) + half;
            let (is_less, is_eq) = ct_cmp_16(&self.entries[mid].anchor_bytes, &target);
            let take_right = is_less | is_eq;
            let mid_u64 = mid as u64;
            base = u64::conditional_select(&base, &mid_u64, take_right);
            size -= half;
        }

        let base_idx = base as usize;
        let candidates = [base_idx, base_idx.saturating_sub(1)];
        let shard_match = extract_shard_id(&target).ct_eq(&self.header.shard_id);
        let mut selected = KAnonShardEntry::zeroed();
        let selected_bytes = bytemuck::bytes_of_mut(&mut selected);
        let mut found = Choice::from(0u8);

        let mut c = 0usize;
        while c < 2 {
            let cand = &self.entries[candidates[c]];
            let (_, bytes_eq) = ct_cmp_16(&cand.anchor_bytes, &target);
            let kind_eq = cand.anchor_kind.ct_eq(&expected_kind);
            let not_decoy = !cand.anchor_kind.ct_eq(&KANON_ANCHOR_KIND_DUMMY_DECOY);
            let hit = bytes_eq & kind_eq & not_decoy & shard_match;

            let cand_raw: &[u8; KANON_SHARD_ENTRY_BYTES] = bytemuck::cast_ref(cand);
            let mut b = 0usize;
            while b < KANON_SHARD_ENTRY_BYTES {
                selected_bytes[b] = u8::conditional_select(&selected_bytes[b], &cand_raw[b], hit);
                b += 1;
            }
            found |= hit;
            c += 1;
        }

        if bool::from(found) {
            Some(selected)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specialized_libs::computational_geometry::allocation_counter::assert_zero_alloc;

    fn make_a128(shard_id: u16, tag: u8, route: u8, epoch: u32) -> KAnonShardEntry {
        let mut key = [tag; 16];
        key[0] = (shard_id >> 4) as u8;
        key[1] = (((shard_id & 0x0F) as u8) << 4) | (tag & 0x0F);
        key[15] = tag.wrapping_add(1);
        KAnonShardEntry::new_anchor128(key, [route; 32], epoch, 0x0003)
    }

    fn make_a92(shard_id: u16, tag: u8, route: u8, epoch: u32) -> KAnonShardEntry {
        let key = pack_anchor92_12b(shard_id, &[tag; 10]).unwrap();
        KAnonShardEntry::new_anchor92(key, [route; 32], epoch, 0x0007)
    }

    #[test]
    fn rejects_small_min_k_and_bad_shard_prefix() {
        let seed = [0x5Au8; 32];
        let mut out = Vec::new();
        assert_eq!(
            build_kanon_shard(0x123, &[], 1023, seed, &mut out),
            Err(KAnonShardError::AnonymitySetTooSmall {
                provided: 1023,
                minimum: 1024
            })
        );
        assert_eq!(
            build_kanon_shard(4096, &[], 1024, seed, &mut out),
            Err(KAnonShardError::ShardIdOutOfRange(4096))
        );
        let wrong_prefix = make_a128(0x124, 0x77, 0x11, 1);
        assert_eq!(
            build_kanon_shard(0x123, &[wrong_prefix], 1024, seed, &mut out),
            Err(KAnonShardError::ShardPrefixMismatch {
                expected: 0x123,
                actual: 0x124
            })
        );
        let bad_decoy = KAnonShardEntry::default();
        assert_eq!(
            build_kanon_shard(0x000, &[bad_decoy], 1024, seed, &mut out),
            Err(KAnonShardError::RealEntryCannotBeDecoy)
        );
    }

    #[test]
    fn roundtrips_anchor128_and_anchor92_without_decoy_false_positives() {
        let shard_id = 0xABC;
        let seed = [0x42u8; 32];
        let a128_0 = make_a128(shard_id, 0x10, 0xA1, 11);
        let a128_1 = make_a128(shard_id, 0xFE, 0xA2, 12);
        let a92_0 = make_a92(shard_id, 0x22, 0xB1, 21);
        let a92_1 = make_a92(shard_id, 0xD3, 0xB2, 22);
        let reals = [a128_0, a92_0, a128_1, a92_1];

        let aligned = build_kanon_shard_aligned(shard_id, &reals, 1024, seed).unwrap();
        let view = KAnonShardView::open(&aligned).unwrap();
        assert_eq!(view.shard_id(), shard_id);
        assert_eq!(view.entry_count(), 1024);
        assert_eq!(view.min_k_anonymity(), 1024);
        assert_eq!(view.entries().len(), 1024);

        assert_eq!(view.lookup_anchor128(&a128_0.anchor_bytes), Some(a128_0));
        assert_eq!(view.lookup_anchor128(&a128_1.anchor_bytes), Some(a128_1));
        assert_eq!(
            view.lookup_anchor92(&a92_0.anchor92_bytes().unwrap()),
            Some(a92_0)
        );
        assert_eq!(
            view.lookup_anchor92(&a92_1.anchor92_bytes().unwrap()),
            Some(a92_1)
        );

        // Cross-kind probes never cross-match.
        assert_eq!(view.lookup_anchor128(&a92_0.anchor_bytes), None);
        assert_eq!(
            view.lookup_anchor92(a128_0.anchor_bytes[..12].try_into().unwrap()),
            None
        );

        // Every decoy entry never matches as a real hit.
        let mut decoy_count = 0usize;
        for entry in view.entries() {
            assert_eq!(entry.shard_id(), shard_id);
            if entry.anchor_kind == KANON_ANCHOR_KIND_DUMMY_DECOY {
                decoy_count += 1;
                assert_eq!(view.lookup_anchor128(&entry.anchor_bytes), None);
                let prefix12: &[u8; 12] = entry.anchor_bytes[..12].try_into().unwrap();
                assert_eq!(view.lookup_anchor92(prefix12), None);
            }
        }
        assert_eq!(decoy_count, 1020);

        // Deterministic layout for same seed.
        let aligned_repeat = build_kanon_shard_aligned(shard_id, &reals, 1024, seed).unwrap();
        assert_eq!(aligned.as_slice(), aligned_repeat.as_slice());
    }

    #[test]
    fn rejects_corrupted_crc_misaligned_truncated_and_tampered_shards() {
        let shard_id = 0x0FF;
        let real = make_a92(shard_id, 0x55, 0xCC, 7);
        let aligned = build_kanon_shard_aligned(shard_id, &[real], 1024, [0x99; 32]).unwrap();

        // Misaligned pointer (+1 byte shift inside aligned allocation).
        let mut shifted = vec![0u8; aligned.len() + 64];
        let base_off = (64 - (shifted.as_ptr() as usize % 64)) % 64;
        shifted[base_off + 1..base_off + 1 + aligned.len()].copy_from_slice(&aligned);
        assert!(matches!(
            KAnonShardView::open(&shifted[base_off + 1..base_off + 1 + aligned.len()]),
            Err(KAnonShardError::UnalignedBuffer { .. })
        ));

        // Truncated header & truncated payload.
        assert!(matches!(
            KAnonShardView::open(&aligned[..32]),
            Err(KAnonShardError::BufferTooSmall { .. })
        ));
        assert!(matches!(
            KAnonShardView::open(&aligned[..aligned.len() - 64]),
            Err(KAnonShardError::LengthMismatch { .. })
        ));

        // Corrupted payload CRC.
        let mut bad_crc = aligned.clone();
        let bytes_mut: &mut [u8] = bytemuck::cast_slice_mut(&mut bad_crc.blocks);
        bytes_mut[128] ^= 0x80;
        assert!(matches!(
            KAnonShardView::open(bytes_mut),
            Err(KAnonShardError::PayloadCrcMismatch { .. })
        ));

        // Corrupted entry prefix with recomputed CRC -> still fails ShardPrefixMismatch.
        let mut bad_prefix = aligned.clone();
        let blocks = &mut bad_prefix.blocks;
        let entries_mut: &mut [KAnonShardEntry] = bytemuck::cast_slice_mut(&mut blocks[1..]);
        entries_mut[0].anchor_bytes[0] ^= 0xFF;
        let new_crc = crc32c(bytemuck::cast_slice(&blocks[1..]));
        let hdr_mut: &mut KAnonShardHeader = bytemuck::cast_mut(&mut blocks[0]);
        hdr_mut.payload_crc32c = new_crc;
        assert!(matches!(
            KAnonShardView::open(&bad_prefix),
            Err(KAnonShardError::ShardPrefixMismatch { .. })
        ));

        // Unsorted entries with valid CRC and matching prefix -> fails UnsortedEntries.
        let mut unsorted = aligned.clone();
        let blocks = &mut unsorted.blocks;
        let entries_mut: &mut [KAnonShardEntry] = bytemuck::cast_slice_mut(&mut blocks[1..]);
        entries_mut.swap(0, 10);
        let new_crc = crc32c(bytemuck::cast_slice(&blocks[1..]));
        let hdr_mut: &mut KAnonShardHeader = bytemuck::cast_mut(&mut blocks[0]);
        hdr_mut.payload_crc32c = new_crc;
        assert!(matches!(
            KAnonShardView::open(&unsorted),
            Err(KAnonShardError::UnsortedEntries { .. })
        ));

        // Non-zero Anchor92 trailing 4 bytes must fail closed in both builder and viewer.
        let mut bad_a92 = real;
        bad_a92.anchor_bytes[15] = 0x01;
        let mut raw_tmp = Vec::new();
        assert_eq!(
            build_kanon_shard(shard_id, &[bad_a92], 1024, [0x99; 32], &mut raw_tmp),
            Err(KAnonShardError::InvalidAnchor92Padding)
        );
        let mut tampered_a92 = aligned.clone();
        let blocks = &mut tampered_a92.blocks;
        let entries_mut: &mut [KAnonShardEntry] = bytemuck::cast_slice_mut(&mut blocks[1..]);
        let idx = entries_mut
            .iter()
            .position(|e| e.anchor_kind == KANON_ANCHOR_KIND_ANCHOR_92)
            .unwrap();
        entries_mut[idx].anchor_bytes[14] = 0x42;
        let new_crc = crc32c(bytemuck::cast_slice(&blocks[1..]));
        let hdr_mut: &mut KAnonShardHeader = bytemuck::cast_mut(&mut blocks[0]);
        hdr_mut.payload_crc32c = new_crc;
        assert_eq!(
            KAnonShardView::open(&tampered_a92).unwrap_err(),
            KAnonShardError::InvalidAnchor92Padding
        );

        // Tampered header magic, version, and min_k_anonymity < 1024 fail closed.
        let mut bad_magic = aligned.clone();
        bad_magic.blocks[0].0[0] = b'X';
        assert_eq!(
            KAnonShardView::open(&bad_magic).unwrap_err(),
            KAnonShardError::InvalidMagic
        );

        let mut bad_ver = aligned.clone();
        bytemuck::cast_mut::<KAnonShardBlock, KAnonShardHeader>(&mut bad_ver.blocks[0]).version = 9;
        assert_eq!(
            KAnonShardView::open(&bad_ver).unwrap_err(),
            KAnonShardError::UnsupportedVersion(9)
        );

        let mut bad_k = aligned;
        bytemuck::cast_mut::<KAnonShardBlock, KAnonShardHeader>(&mut bad_k.blocks[0])
            .min_k_anonymity = 512;
        assert_eq!(
            KAnonShardView::open(&bad_k).unwrap_err(),
            KAnonShardError::AnonymitySetTooSmall {
                provided: 512,
                minimum: 1024
            }
        );
    }

    #[test]
    fn large_shard_above_min_k_and_pure_anchor92_uniform_tail() {
        let shard_id = 0x519;
        let mut reals = Vec::with_capacity(1300);
        for idx in 0u32..1300 {
            let mut digest = [0u8; 16];
            digest[0] = (shard_id >> 4) as u8;
            digest[1] = (((shard_id & 0x0F) as u8) << 4) | ((idx >> 8) as u8 & 0x0F);
            digest[12..16].copy_from_slice(&idx.to_le_bytes());
            reals.push(KAnonShardEntry::new_anchor128(digest, [0x7Au8; 32], idx, 1));
        }
        let aligned = build_kanon_shard_aligned(shard_id, &reals, 1024, [0x11; 32]).unwrap();
        let view = KAnonShardView::open(&aligned).unwrap();
        assert_eq!(view.entry_count(), 1300);
        for real in &reals {
            assert_eq!(view.lookup_anchor128(&real.anchor_bytes), Some(*real));
        }

        // Pure Anchor92 shard keeps trailing 4 bytes zeroed across all 1024 records.
        let a92 = make_a92(shard_id, 0x2A, 0x9E, 14);
        let pure_a92 = build_kanon_shard_aligned(shard_id, &[a92], 1024, [0x22; 32]).unwrap();
        let a92_view = KAnonShardView::open(&pure_a92).unwrap();
        assert!(a92_view
            .entries()
            .iter()
            .all(|e| e.anchor_bytes[12..16] == [0u8; 4]));
        assert_eq!(
            a92_view.lookup_anchor92(&a92.anchor92_bytes().unwrap()),
            Some(a92)
        );
    }

    #[test]
    fn shard_path_formats_stack_buffer_and_bounds() {
        assert_eq!(&shard_path(0x000).unwrap()[..22], b"/public/shards/000.q42");
        assert_eq!(&shard_path(0xabc).unwrap()[..22], b"/public/shards/abc.q42");
        assert_eq!(&shard_path(0xfff).unwrap()[..22], b"/public/shards/fff.q42");
        assert_eq!(&shard_path(0x007).unwrap()[22..], &[0, 0]);
        assert_eq!(
            shard_path(4096),
            Err(KAnonShardError::ShardIdOutOfRange(4096))
        );
    }

    #[test]
    fn zero_heap_open_lookup_and_shard_path() {
        let shard_id = 0x7E1;
        let a128 = make_a128(shard_id, 0x33, 0xD1, 5);
        let a92 = make_a92(shard_id, 0x44, 0xD2, 6);
        let miss128 = make_a128(shard_id, 0x99, 0x00, 0);
        let miss92 = pack_anchor92_12b(shard_id, &[0x88; 10]).unwrap();
        let aligned =
            build_kanon_shard_aligned(shard_id, &[a128, a92], 1024, [0x17; 32]).unwrap();

        // Warm up CRC-32C static table before strict zero-alloc guard.
        let _ = crc32c(b"warmup");
        let a92_key = a92.anchor92_bytes().unwrap();

        assert_zero_alloc("kanon_shard_open_and_lookup", || {
            let view = KAnonShardView::open(&aligned).expect("open shard");
            assert_eq!(view.lookup_anchor128(&a128.anchor_bytes), Some(a128));
            assert_eq!(view.lookup_anchor92(&a92_key), Some(a92));
            assert_eq!(view.lookup_anchor128(&miss128.anchor_bytes), None);
            assert_eq!(view.lookup_anchor92(&miss92), None);
            let path = KAnonShardView::shard_path(view.shard_id()).expect("shard path");
            assert_eq!(&path[..22], b"/public/shards/7e1.q42");
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn mmap_zero_copy_roundtrip_is_zero_heap() {
        use std::io::Write;
        let shard_id = 0xF01;
        let real = make_a128(shard_id, 0x61, 0xEE, 99);
        let mut raw = Vec::new();
        build_kanon_shard(shard_id, &[real], 1024, [0x3D; 32], &mut raw).unwrap();

        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        tmp.write_all(&raw).unwrap();
        tmp.flush().unwrap();
        let mmap = unsafe { memmap2::Mmap::map(tmp.as_file()).unwrap() };

        let _ = crc32c(b"warmup");
        assert_zero_alloc("kanon_shard_mmap_open_and_lookup", || {
            let view = KAnonShardView::open(&mmap).expect("open mmap shard");
            assert_eq!(view.lookup_anchor128(&real.anchor_bytes), Some(real));
        });
    }
}
