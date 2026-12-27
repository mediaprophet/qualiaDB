// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Deterministic RFC 8949 §4.2 canonical CBOR encoder and decoder with zero heap allocation.

use core::cmp::Ordering;
use core::str;

/// W3C CBOR-LD tag marking uncompressed JSON-LD payloads (`0xD9 0x05 0x00`).
pub const CBOR_LD_TAG_UNCOMPRESSED: u64 = 0x0500;
/// W3C CBOR-LD tag marking compressed JSON-LD payloads (`0xD9 0x05 0x01`).
pub const CBOR_LD_TAG_COMPRESSED: u64 = 0x0501;
/// Canonical default CBOR-LD tag emitted by writers (`CBOR_LD_TAG_COMPRESSED`, `0x0501`).
pub const CBOR_LD_TAG: u64 = CBOR_LD_TAG_COMPRESSED;

const MAX_MAP_DEPTH: usize = 8;

/// Errors returned by canonical CBOR encoding or decoding.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CborError {
    BufferOverflow,
    UnexpectedEof,
    NonCanonicalInteger,
    IndefiniteLengthForbidden,
    InvalidMajorType(u8),
    UnexpectedMajorType { expected: u8, got: u8 },
    InvalidUtf8,
    LengthOverflow,
    TrailingBytes,
    UnsortedOrDuplicateKey,
    MapEntryCountMismatch { expected: usize, actual: usize },
    UnclosedMap { remaining: usize },
    MapNestingTooDeep,
    TagMismatch { expected: u64, got: u64 },
    InvalidSimpleValue,
}

/// Compares two CBOR text-string (`tstr`) map keys in RFC 8949 §4.2.1 canonical order.
#[inline]
pub fn cmp_tstr_cbor_keys(a: &str, b: &str) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.as_bytes().cmp(b.as_bytes()))
}

/// Sorts a slice of text-string map keys in-place in RFC 8949 §4.2.1 canonical order (zero heap).
pub fn sort_tstr_keys_canonical(keys: &mut [&str]) {
    let mut i = 1usize;
    while i < keys.len() {
        let mut j = i;
        while j > 0 && cmp_tstr_cbor_keys(keys[j - 1], keys[j]) == Ordering::Greater {
            keys.swap(j - 1, j);
            j -= 1;
        }
        i += 1;
    }
}

#[derive(Copy, Clone, Debug, Default)]
struct MapTracker {
    frames: [(usize, usize); MAX_MAP_DEPTH],
    depth: usize,
}

impl MapTracker {
    const fn new() -> Self { Self { frames: [(0, 0); MAX_MAP_DEPTH], depth: 0 } }
    fn push(&mut self, expected: usize) -> Result<(), CborError> {
        while self.depth > 1 && self.frames[self.depth - 1].0 == self.frames[self.depth - 1].1 { self.depth -= 1; }
        if self.depth >= MAX_MAP_DEPTH { return Err(CborError::MapNestingTooDeep); }
        self.frames[self.depth] = (expected, 0);
        self.depth += 1;
        Ok(())
    }
    fn record_key(&mut self) -> Result<(), CborError> {
        while self.depth > 1 && self.frames[self.depth - 1].0 == self.frames[self.depth - 1].1 { self.depth -= 1; }
        if self.depth > 0 {
            let top = &mut self.frames[self.depth - 1];
            if top.1 >= top.0 { return Err(CborError::MapEntryCountMismatch { expected: top.0, actual: top.1 + 1 }); }
            top.1 += 1;
        }
        Ok(())
    }
    fn end_map(&mut self) -> Result<(), CborError> {
        if self.depth == 0 { return Err(CborError::MapEntryCountMismatch { expected: 0, actual: 0 }); }
        let (expected, seen) = self.frames[self.depth - 1];
        if seen != expected { return Err(CborError::UnclosedMap { remaining: expected - seen }); }
        self.depth -= 1;
        Ok(())
    }
    fn finish(mut self) -> Result<(), CborError> {
        while self.depth > 0 {
            let (expected, seen) = self.frames[self.depth - 1];
            if seen != expected { return Err(CborError::UnclosedMap { remaining: expected - seen }); }
            self.depth -= 1;
        }
        Ok(())
    }
}

/// Zero-heap RFC 8949 §4.2 deterministic CBOR writer over a caller-supplied mutable slice.
pub struct CanonicalCborWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
    maps: MapTracker,
}

impl<'a> CanonicalCborWriter<'a> {
    #[inline] pub fn new(buf: &'a mut [u8]) -> Self { Self { buf, pos: 0, maps: MapTracker::new() } }
    #[inline] pub const fn len(&self) -> usize { self.pos }
    #[inline] pub const fn is_empty(&self) -> bool { self.pos == 0 }
    #[inline] pub fn as_written(&self) -> &[u8] { &self.buf[..self.pos] }
    #[inline] pub fn finish(self) -> &'a [u8] { &self.buf[..self.pos] }
    /// Validates that all opened maps emitted their exact declared entry counts and returns the slice.
    #[inline] pub fn try_finish(self) -> Result<&'a [u8], CborError> {
        self.maps.finish()?;
        Ok(&self.buf[..self.pos])
    }
    fn push_byte(&mut self, byte: u8) -> Result<(), CborError> {
        let next = self.pos.checked_add(1).ok_or(CborError::BufferOverflow)?;
        if next > self.buf.len() { return Err(CborError::BufferOverflow); }
        self.buf[self.pos] = byte;
        self.pos = next;
        Ok(())
    }
    fn push_slice(&mut self, data: &[u8]) -> Result<(), CborError> {
        let next = self.pos.checked_add(data.len()).ok_or(CborError::BufferOverflow)?;
        if next > self.buf.len() { return Err(CborError::BufferOverflow); }
        self.buf[self.pos..next].copy_from_slice(data);
        self.pos = next;
        Ok(())
    }
    /// Writes a canonical major-type + shortest-length argument header (rejects `major > 7`).
    pub fn write_head(&mut self, major: u8, value: u64) -> Result<(), CborError> {
        if major > 7 { return Err(CborError::InvalidMajorType(major)); }
        let prefix = major << 5;
        if value < 24 {
            self.push_byte(prefix | (value as u8))
        } else if value <= 0xFF {
            self.push_byte(prefix | 24)?; self.push_byte(value as u8)
        } else if value <= 0xFFFF {
            self.push_byte(prefix | 25)?; self.push_slice(&(value as u16).to_be_bytes())
        } else if value <= 0xFFFF_FFFF {
            self.push_byte(prefix | 26)?; self.push_slice(&(value as u32).to_be_bytes())
        } else {
            self.push_byte(prefix | 27)?; self.push_slice(&value.to_be_bytes())
        }
    }
    #[inline] pub fn write_uint(&mut self, value: u64) -> Result<(), CborError> { self.write_head(0, value) }
    #[inline] pub fn write_int(&mut self, value: i64) -> Result<(), CborError> {
        if value >= 0 { self.write_head(0, value as u64) } else { self.write_head(1, (-1i64).wrapping_sub(value) as u64) }
    }
    pub fn write_bstr(&mut self, bytes: &[u8]) -> Result<(), CborError> {
        let len = u64::try_from(bytes.len()).map_err(|_| CborError::LengthOverflow)?;
        self.write_head(2, len)?; self.push_slice(bytes)
    }
    pub fn write_tstr(&mut self, text: &str) -> Result<(), CborError> {
        let len = u64::try_from(text.len()).map_err(|_| CborError::LengthOverflow)?;
        self.write_head(3, len)?; self.push_slice(text.as_bytes())
    }
    /// Writes a text-string map key enforcing strict RFC 8949 §4.2.1 order and declared map count.
    pub fn write_sorted_tstr_key<'k>(&mut self, prev: &mut Option<&'k str>, key: &'k str) -> Result<(), CborError> {
        if let Some(p) = *prev {
            if cmp_tstr_cbor_keys(p, key) != Ordering::Less { return Err(CborError::UnsortedOrDuplicateKey); }
        }
        self.maps.record_key()?;
        self.write_tstr(key)?;
        *prev = Some(key);
        Ok(())
    }
    pub fn write_array_len(&mut self, len: usize) -> Result<(), CborError> {
        self.write_head(4, u64::try_from(len).map_err(|_| CborError::LengthOverflow)?)
    }
    /// Writes a definite-length map header (major type 5) and tracks its declared entry count.
    pub fn write_map_len(&mut self, len: usize) -> Result<(), CborError> {
        let len_u64 = u64::try_from(len).map_err(|_| CborError::LengthOverflow)?;
        self.maps.push(len)?;
        self.write_head(5, len_u64)
    }
    /// Explicitly closes the innermost tracked map, verifying all declared entries were written.
    #[inline] pub fn end_map(&mut self) -> Result<(), CborError> { self.maps.end_map() }
    #[inline] pub fn write_tag(&mut self, tag: u64) -> Result<(), CborError> { self.write_head(6, tag) }
    /// Writes the compressed `CBOR_LD_TAG` (`0x0501`) header.
    #[inline] pub fn write_cbor_ld_tag(&mut self) -> Result<(), CborError> { self.write_tag(CBOR_LD_TAG) }
    /// Writes the uncompressed `CBOR_LD_TAG_UNCOMPRESSED` (`0x0500`) header.
    #[inline] pub fn write_cbor_ld_tag_uncompressed(&mut self) -> Result<(), CborError> { self.write_tag(CBOR_LD_TAG_UNCOMPRESSED) }
    #[inline] pub fn write_bool(&mut self, value: bool) -> Result<(), CborError> { self.push_byte(if value { 0xF5 } else { 0xF4 }) }
    #[inline] pub fn write_null(&mut self) -> Result<(), CborError> { self.push_byte(0xF6) }
}

/// Zero-heap RFC 8949 §4.2 deterministic CBOR reader over a borrowed byte slice.
pub struct CanonicalCborReader<'a> {
    buf: &'a [u8],
    pos: usize,
    maps: MapTracker,
}

impl<'a> CanonicalCborReader<'a> {
    #[inline] pub fn new(buf: &'a [u8]) -> Self { Self { buf, pos: 0, maps: MapTracker::new() } }
    #[inline] pub const fn position(&self) -> usize { self.pos }
    #[inline] pub const fn remaining(&self) -> usize { self.buf.len().saturating_sub(self.pos) }
    /// Verifies that all opened maps matched their declared entry counts and no trailing bytes remain.
    #[inline] pub fn finish(self) -> Result<(), CborError> {
        self.maps.finish()?;
        if self.pos == self.buf.len() { Ok(()) } else { Err(CborError::TrailingBytes) }
    }
    fn read_exact_slice(&mut self, len: usize) -> Result<&'a [u8], CborError> {
        let end = self.pos.checked_add(len).ok_or(CborError::LengthOverflow)?;
        if end > self.buf.len() { return Err(CborError::UnexpectedEof); }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }
    /// Reads and validates a canonical `(major, value)` header.
    pub fn read_head(&mut self) -> Result<(u8, u64), CborError> {
        let initial = self.read_exact_slice(1)?[0];
        let (major, ai) = (initial >> 5, initial & 0x1F);
        let val = match ai {
            0..=23 => ai as u64,
            24 => { let v = self.read_exact_slice(1)?[0] as u64; if v < 24 { return Err(CborError::NonCanonicalInteger); } v }
            25 => { let b = self.read_exact_slice(2)?; let v = u16::from_be_bytes([b[0], b[1]]) as u64; if v <= 0xFF { return Err(CborError::NonCanonicalInteger); } v }
            26 => { let b = self.read_exact_slice(4)?; let v = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as u64; if v <= 0xFFFF { return Err(CborError::NonCanonicalInteger); } v }
            27 => { let b = self.read_exact_slice(8)?; let v = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]); if v <= 0xFFFF_FFFF { return Err(CborError::NonCanonicalInteger); } v }
            31 => return Err(CborError::IndefiniteLengthForbidden),
            _ => return Err(CborError::NonCanonicalInteger),
        };
        Ok((major, val))
    }
    fn expect_major(&mut self, expected: u8) -> Result<u64, CborError> {
        let (got, val) = self.read_head()?;
        if got != expected { return Err(CborError::UnexpectedMajorType { expected, got }); }
        Ok(val)
    }
    #[inline] pub fn read_uint(&mut self) -> Result<u64, CborError> { self.expect_major(0) }
    pub fn read_int(&mut self) -> Result<i64, CborError> {
        let (major, val) = self.read_head()?;
        match major {
            0 => i64::try_from(val).map_err(|_| CborError::LengthOverflow),
            1 => Ok((-1i64).wrapping_sub(i64::try_from(val).map_err(|_| CborError::LengthOverflow)?)),
            got => Err(CborError::UnexpectedMajorType { expected: 0, got }),
        }
    }
    pub fn read_bstr(&mut self) -> Result<&'a [u8], CborError> {
        let len = usize::try_from(self.expect_major(2)?).map_err(|_| CborError::LengthOverflow)?;
        self.read_exact_slice(len)
    }
    pub fn read_tstr(&mut self) -> Result<&'a str, CborError> {
        let len = usize::try_from(self.expect_major(3)?).map_err(|_| CborError::LengthOverflow)?;
        str::from_utf8(self.read_exact_slice(len)?).map_err(|_| CborError::InvalidUtf8)
    }
    /// Reads a map key enforcing strict RFC 8949 §4.2.1 order and declared map entry count.
    pub fn read_sorted_tstr_key(&mut self, prev: &mut Option<&'a str>) -> Result<&'a str, CborError> {
        let key = self.read_tstr()?;
        if let Some(p) = *prev {
            if cmp_tstr_cbor_keys(p, key) != Ordering::Less { return Err(CborError::UnsortedOrDuplicateKey); }
        }
        self.maps.record_key()?;
        *prev = Some(key);
        Ok(key)
    }
    pub fn read_array_len(&mut self) -> Result<usize, CborError> {
        usize::try_from(self.expect_major(4)?).map_err(|_| CborError::LengthOverflow)
    }
    /// Reads a definite map length (major type 5) and tracks its declared entry count.
    pub fn read_map_len(&mut self) -> Result<usize, CborError> {
        let len = usize::try_from(self.expect_major(5)?).map_err(|_| CborError::LengthOverflow)?;
        self.maps.push(len)?;
        Ok(len)
    }
    #[inline] pub fn end_map(&mut self) -> Result<(), CborError> { self.maps.end_map() }
    #[inline] pub fn read_tag(&mut self) -> Result<u64, CborError> { self.expect_major(6) }
    /// Reads a CBOR-LD tag accepting either `0x0500` (uncompressed) or `0x0501` (compressed).
    pub fn expect_cbor_ld_tag_value(&mut self) -> Result<u64, CborError> {
        let got = self.read_tag()?;
        if got == CBOR_LD_TAG_COMPRESSED || got == CBOR_LD_TAG_UNCOMPRESSED { Ok(got) }
        else { Err(CborError::TagMismatch { expected: CBOR_LD_TAG_COMPRESSED, got }) }
    }
    /// Reads a tag and verifies it equals either `CBOR_LD_TAG_UNCOMPRESSED` (`0x0500`) or `CBOR_LD_TAG_COMPRESSED` (`0x0501`).
    #[inline] pub fn expect_cbor_ld_tag(&mut self) -> Result<(), CborError> { let _ = self.expect_cbor_ld_tag_value()?; Ok(()) }
    pub fn read_bool(&mut self) -> Result<bool, CborError> {
        let byte = self.read_exact_slice(1)?[0];
        match byte {
            0xF4 => Ok(false),
            0xF5 => Ok(true),
            _ if (byte >> 5) != 7 => Err(CborError::UnexpectedMajorType { expected: 7, got: byte >> 5 }),
            _ => Err(CborError::InvalidSimpleValue),
        }
    }
    pub fn read_null(&mut self) -> Result<(), CborError> {
        let byte = self.read_exact_slice(1)?[0];
        if byte == 0xF6 { Ok(()) }
        else if (byte >> 5) != 7 { Err(CborError::UnexpectedMajorType { expected: 7, got: byte >> 5 }) }
        else { Err(CborError::InvalidSimpleValue) }
    }
}
