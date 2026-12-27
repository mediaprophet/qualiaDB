// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Canonical wire framing and optional `lz4_flex` batch compression for 256-bit radix sync.

use crate::radix256::{RadixError, RadixPrefixDigest};

/// Magic header for canonical uncompressed radix prefix frames (`R256`).
pub const RADIX_PREFIX_FRAME_MAGIC: [u8; 4] = *b"R256";
/// Magic header for canonical digest batch wire frames (`R2DB`).
pub const RADIX_BATCH_FRAME_MAGIC: [u8; 4] = *b"R2DB";
/// Magic header for `lz4_flex`-compressed digest batch wire frames (`R2L4`).
pub const RADIX_LZ4_FRAME_MAGIC: [u8; 4] = *b"R2L4";
/// Fixed wire size of an encoded `RadixPrefixDigest` frame.
pub const RADIX_PREFIX_FRAME_LEN: usize = 76;
/// Maximum uncompressed byte payload permitted during LZ4 batch decoding (256 KiB).
pub const RADIX_MAX_LZ4_RAW_BYTES: usize = 8_192 * 32;

/// Encodes a `RadixPrefixDigest` into a fixed 76-byte canonical wire frame.
pub fn encode_prefix_frame(digest: &RadixPrefixDigest, out: &mut [u8]) -> Result<usize, RadixError> {
    if digest.prefix_bits > 256 {
        return Err(RadixError::InvalidPrefixBits(digest.prefix_bits));
    }
    if out.len() < RADIX_PREFIX_FRAME_LEN {
        return Err(RadixError::BufferTooSmall);
    }
    out[0..4].copy_from_slice(&RADIX_PREFIX_FRAME_MAGIC);
    out[4] = 1;
    out[5] = 0;
    out[6..8].copy_from_slice(&digest.prefix_bits.to_be_bytes());
    out[8..12].copy_from_slice(&digest.subtree_count.to_be_bytes());
    out[12..44].copy_from_slice(&digest.prefix_key);
    out[44..76].copy_from_slice(&digest.subtree_hash);
    Ok(RADIX_PREFIX_FRAME_LEN)
}

/// Decodes a canonical 76-byte `RadixPrefixDigest` wire frame.
pub fn decode_prefix_frame(bytes: &[u8]) -> Result<RadixPrefixDigest, RadixError> {
    if bytes.len() != RADIX_PREFIX_FRAME_LEN {
        return Err(RadixError::TruncatedFrame);
    }
    if bytes[0..4] != RADIX_PREFIX_FRAME_MAGIC || bytes[4] != 1 || bytes[5] != 0 {
        return Err(RadixError::InvalidMagic);
    }
    let prefix_bits = u16::from_be_bytes([bytes[6], bytes[7]]);
    if prefix_bits > 256 {
        return Err(RadixError::InvalidPrefixBits(prefix_bits));
    }
    let subtree_count = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let (mut prefix_key, mut subtree_hash) = ([0u8; 32], [0u8; 32]);
    prefix_key.copy_from_slice(&bytes[12..44]);
    subtree_hash.copy_from_slice(&bytes[44..76]);
    Ok(RadixPrefixDigest { prefix_bits, prefix_key, subtree_hash, subtree_count })
}

/// Encodes a batch of 256-bit digests into an uncompressed canonical `R2DB` frame (zero heap).
pub fn encode_digest_batch(digests: &[[u8; 32]], out: &mut [u8]) -> Result<usize, RadixError> {
    let raw_len = digests.len().checked_mul(32).ok_or(RadixError::InvalidBatchLength)?;
    let total = 8usize.checked_add(raw_len).ok_or(RadixError::BufferTooSmall)?;
    if out.len() < total {
        return Err(RadixError::BufferTooSmall);
    }
    out[0..4].copy_from_slice(&RADIX_BATCH_FRAME_MAGIC);
    out[4..8].copy_from_slice(&(digests.len() as u32).to_be_bytes());
    for (i, d) in digests.iter().enumerate() {
        let start = 8 + i * 32;
        out[start..start + 32].copy_from_slice(d);
    }
    Ok(total)
}

/// Decodes an uncompressed `R2DB` digest batch frame into `out`.
pub fn decode_digest_batch(bytes: &[u8], out: &mut [[u8; 32]]) -> Result<usize, RadixError> {
    if bytes.len() < 8 {
        return Err(RadixError::TruncatedFrame);
    }
    if bytes[0..4] != RADIX_BATCH_FRAME_MAGIC {
        return Err(RadixError::InvalidMagic);
    }
    let count = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let expected = count
        .checked_mul(32)
        .and_then(|n| n.checked_add(8))
        .ok_or(RadixError::InvalidBatchLength)?;
    if bytes.len() != expected {
        return Err(RadixError::InvalidBatchLength);
    }
    if out.len() < count {
        return Err(RadixError::BufferTooSmall);
    }
    for (i, dst) in out[..count].iter_mut().enumerate() {
        let start = 8 + i * 32;
        dst.copy_from_slice(&bytes[start..start + 32]);
    }
    Ok(count)
}

/// Compresses a batch of 256-bit digests into an `lz4_flex`-framed `R2L4` wire packet.
#[cfg(feature = "std")]
pub fn encode_digest_batch_lz4(digests: &[[u8; 32]], out: &mut [u8]) -> Result<usize, RadixError> {
    extern crate alloc;
    let raw_len = digests.len().checked_mul(32).ok_or(RadixError::InvalidBatchLength)?;
    if raw_len > RADIX_MAX_LZ4_RAW_BYTES {
        return Err(RadixError::InvalidBatchLength);
    }
    if out.len() < 8 {
        return Err(RadixError::BufferTooSmall);
    }
    let mut raw = alloc::vec::Vec::with_capacity(raw_len);
    for d in digests {
        raw.extend_from_slice(d);
    }
    let compressed_len = lz4_flex::block::compress_into(&raw, &mut out[8..])
        .map_err(|_| RadixError::CompressionFailed)?;
    out[0..4].copy_from_slice(&RADIX_LZ4_FRAME_MAGIC);
    out[4..8].copy_from_slice(&(raw_len as u32).to_be_bytes());
    Ok(8 + compressed_len)
}

/// Decompresses an `lz4_flex`-framed `R2L4` wire packet into `out`, capping raw size to prevent bombs.
#[cfg(feature = "std")]
pub fn decode_digest_batch_lz4(bytes: &[u8], out: &mut [[u8; 32]]) -> Result<usize, RadixError> {
    extern crate alloc;
    if bytes.len() < 8 {
        return Err(RadixError::TruncatedFrame);
    }
    if bytes[0..4] != RADIX_LZ4_FRAME_MAGIC {
        return Err(RadixError::InvalidMagic);
    }
    let raw_len = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    if raw_len > RADIX_MAX_LZ4_RAW_BYTES {
        return Err(RadixError::DecompressionLimitExceeded);
    }
    if (raw_len % 32) != 0 {
        return Err(RadixError::InvalidBatchLength);
    }
    let count = raw_len / 32;
    if out.len() < count {
        return Err(RadixError::BufferTooSmall);
    }
    let mut raw = alloc::vec![0u8; raw_len];
    let decoded = lz4_flex::block::decompress_into(&bytes[8..], &mut raw)
        .map_err(|_| RadixError::DecompressionFailed)?;
    if decoded != raw_len {
        return Err(RadixError::InvalidBatchLength);
    }
    for (i, dst) in out[..count].iter_mut().enumerate() {
        dst.copy_from_slice(&raw[i * 32..(i + 1) * 32]);
    }
    Ok(count)
}
