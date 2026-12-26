// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Deterministic RFC 8949 §4.2 canonical CBOR encoder and decoder with zero heap allocation.

use core::cmp::Ordering;
use core::str;

/// CBOR tag marking CBOR-LD encoded payloads inside `qualia-vault`.
pub const CBOR_LD_TAG: u64 = 0x0600;

/// Errors returned by canonical CBOR encoding or decoding.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CborError {
    /// Destination buffer lacked space for the encoded bytes.
    BufferOverflow,
    /// Input ended before the declared item completed.
    UnexpectedEof,
    /// Integer header did not use the shortest RFC 8949 §4.2 representation.
    NonCanonicalInteger,
    /// Indefinite-length items (additional info `31`) are forbidden.
    IndefiniteLengthForbidden,
    /// Encountered a different major type than requested.
    UnexpectedMajorType {
        /// Expected CBOR major type (`0..=7`).
        expected: u8,
        /// Observed CBOR major type (`0..=7`).
        got: u8,
    },
    /// Text string payload was not valid UTF-8.
    InvalidUtf8,
    /// Encoded length exceeded `usize::MAX` on this target architecture.
    LengthOverflow,
    /// Unexpected bytes remained after the top-level item.
    TrailingBytes,
    /// Map text keys were duplicated or not strictly sorted per RFC 8949 §4.2.1.
    UnsortedOrDuplicateKey,
    /// Decoded CBOR tag did not match the expected tag number.
    TagMismatch {
        /// Expected tag value.
        expected: u64,
        /// Observed tag value.
        got: u64,
    },
    /// Encountered an unexpected simple value under major type 7.
    InvalidSimpleValue,
}

/// Compares two CBOR text-string (`tstr`) map keys in RFC 8949 §4.2.1 canonical order.
///
/// For deterministic `tstr` encodings, bytewise lexicographic order matches length-first
/// ordering followed by UTF-8 byte order.
#[inline]
pub fn cmp_tstr_cbor_keys(a: &str, b: &str) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.as_bytes().cmp(b.as_bytes()))
}

/// Zero-heap RFC 8949 §4.2 deterministic CBOR writer over a caller-supplied mutable slice.
pub struct CanonicalCborWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> CanonicalCborWriter<'a> {
    /// Creates a new writer targeting `buf`.
    #[inline]
    pub fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// Number of bytes written so far.
    #[inline]
    pub const fn len(&self) -> usize {
        self.pos
    }

    /// Returns `true` when zero bytes have been written.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.pos == 0
    }

    /// Borrows the encoded prefix written so far.
    #[inline]
    pub fn as_written(&self) -> &[u8] {
        &self.buf[..self.pos]
    }

    /// Consumes the writer and returns the written slice.
    #[inline]
    pub fn finish(self) -> &'a [u8] {
        &self.buf[..self.pos]
    }

    fn push_byte(&mut self, byte: u8) -> Result<(), CborError> {
        let next = self.pos.checked_add(1).ok_or(CborError::BufferOverflow)?;
        if next > self.buf.len() {
            return Err(CborError::BufferOverflow);
        }
        self.buf[self.pos] = byte;
        self.pos = next;
        Ok(())
    }

    fn push_slice(&mut self, data: &[u8]) -> Result<(), CborError> {
        let next = self
            .pos
            .checked_add(data.len())
            .ok_or(CborError::BufferOverflow)?;
        if next > self.buf.len() {
            return Err(CborError::BufferOverflow);
        }
        self.buf[self.pos..next].copy_from_slice(data);
        self.pos = next;
        Ok(())
    }

    /// Writes a canonical major-type + shortest-length argument header (`major <= 7`).
    pub fn write_head(&mut self, major: u8, value: u64) -> Result<(), CborError> {
        let prefix = major << 5;
        if value < 24 {
            self.push_byte(prefix | (value as u8))
        } else if value <= 0xFF {
            self.push_byte(prefix | 24)?;
            self.push_byte(value as u8)
        } else if value <= 0xFFFF {
            self.push_byte(prefix | 25)?;
            self.push_slice(&(value as u16).to_be_bytes())
        } else if value <= 0xFFFF_FFFF {
            self.push_byte(prefix | 26)?;
            self.push_slice(&(value as u32).to_be_bytes())
        } else {
            self.push_byte(prefix | 27)?;
            self.push_slice(&value.to_be_bytes())
        }
    }

    /// Writes an unsigned integer (major type 0).
    #[inline]
    pub fn write_uint(&mut self, value: u64) -> Result<(), CborError> {
        self.write_head(0, value)
    }

    /// Writes a signed integer using major type 0 for non-negative and major type 1 for negative.
    #[inline]
    pub fn write_int(&mut self, value: i64) -> Result<(), CborError> {
        if value >= 0 {
            self.write_head(0, value as u64)
        } else {
            let encoded = (-1i64).wrapping_sub(value) as u64;
            self.write_head(1, encoded)
        }
    }

    /// Writes a byte string (major type 2).
    pub fn write_bstr(&mut self, bytes: &[u8]) -> Result<(), CborError> {
        let len = u64::try_from(bytes.len()).map_err(|_| CborError::LengthOverflow)?;
        self.write_head(2, len)?;
        self.push_slice(bytes)
    }

    /// Writes a UTF-8 text string (major type 3).
    pub fn write_tstr(&mut self, text: &str) -> Result<(), CborError> {
        let len = u64::try_from(text.len()).map_err(|_| CborError::LengthOverflow)?;
        self.write_head(3, len)?;
        self.push_slice(text.as_bytes())
    }

    /// Writes a text-string map key while enforcing strict RFC 8949 §4.2.1 ascending order.
    pub fn write_sorted_tstr_key<'k>(
        &mut self,
        prev: &mut Option<&'k str>,
        key: &'k str,
    ) -> Result<(), CborError> {
        if let Some(p) = *prev {
            if cmp_tstr_cbor_keys(p, key) != Ordering::Less {
                return Err(CborError::UnsortedOrDuplicateKey);
            }
        }
        self.write_tstr(key)?;
        *prev = Some(key);
        Ok(())
    }

    /// Writes a definite-length array header (major type 4).
    pub fn write_array_len(&mut self, len: usize) -> Result<(), CborError> {
        let len_u64 = u64::try_from(len).map_err(|_| CborError::LengthOverflow)?;
        self.write_head(4, len_u64)
    }

    /// Writes a definite-length map header (major type 5).
    pub fn write_map_len(&mut self, len: usize) -> Result<(), CborError> {
        let len_u64 = u64::try_from(len).map_err(|_| CborError::LengthOverflow)?;
        self.write_head(5, len_u64)
    }

    /// Writes a semantic tag header (major type 6).
    #[inline]
    pub fn write_tag(&mut self, tag: u64) -> Result<(), CborError> {
        self.write_head(6, tag)
    }

    /// Writes the `CBOR_LD_TAG` (`0x0600`) header.
    #[inline]
    pub fn write_cbor_ld_tag(&mut self) -> Result<(), CborError> {
        self.write_tag(CBOR_LD_TAG)
    }

    /// Writes a boolean simple value (`0xF4` for `false`, `0xF5` for `true`).
    #[inline]
    pub fn write_bool(&mut self, value: bool) -> Result<(), CborError> {
        self.push_byte(if value { 0xF5 } else { 0xF4 })
    }

    /// Writes the CBOR `null` simple value (`0xF6`).
    #[inline]
    pub fn write_null(&mut self) -> Result<(), CborError> {
        self.push_byte(0xF6)
    }
}

/// Zero-heap RFC 8949 §4.2 deterministic CBOR reader over a borrowed byte slice.
pub struct CanonicalCborReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> CanonicalCborReader<'a> {
    /// Creates a new reader over `buf`.
    #[inline]
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// Current byte cursor offset.
    #[inline]
    pub const fn position(&self) -> usize {
        self.pos
    }

    /// Remaining unread byte count.
    #[inline]
    pub const fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    /// Verifies that no trailing bytes remain unread.
    #[inline]
    pub fn finish(self) -> Result<(), CborError> {
        if self.pos == self.buf.len() {
            Ok(())
        } else {
            Err(CborError::TrailingBytes)
        }
    }

    fn read_exact_slice(&mut self, len: usize) -> Result<&'a [u8], CborError> {
        let end = self.pos.checked_add(len).ok_or(CborError::LengthOverflow)?;
        if end > self.buf.len() {
            return Err(CborError::UnexpectedEof);
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    /// Reads and validates a canonical `(major, value)` header.
    pub fn read_head(&mut self) -> Result<(u8, u64), CborError> {
        let initial = self.read_exact_slice(1)?[0];
        let major = initial >> 5;
        let ai = initial & 0x1F;
        let val = match ai {
            0..=23 => ai as u64,
            24 => {
                let v = self.read_exact_slice(1)?[0] as u64;
                if v < 24 {
                    return Err(CborError::NonCanonicalInteger);
                }
                v
            }
            25 => {
                let b = self.read_exact_slice(2)?;
                let v = u16::from_be_bytes([b[0], b[1]]) as u64;
                if v <= 0xFF {
                    return Err(CborError::NonCanonicalInteger);
                }
                v
            }
            26 => {
                let b = self.read_exact_slice(4)?;
                let v = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as u64;
                if v <= 0xFFFF {
                    return Err(CborError::NonCanonicalInteger);
                }
                v
            }
            27 => {
                let b = self.read_exact_slice(8)?;
                let v = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
                if v <= 0xFFFF_FFFF {
                    return Err(CborError::NonCanonicalInteger);
                }
                v
            }
            31 => return Err(CborError::IndefiniteLengthForbidden),
            _ => return Err(CborError::NonCanonicalInteger),
        };
        Ok((major, val))
    }

    fn expect_major(&mut self, expected: u8) -> Result<u64, CborError> {
        let (got, val) = self.read_head()?;
        if got != expected {
            return Err(CborError::UnexpectedMajorType { expected, got });
        }
        Ok(val)
    }

    /// Reads an unsigned integer (major type 0).
    #[inline]
    pub fn read_uint(&mut self) -> Result<u64, CborError> {
        self.expect_major(0)
    }

    /// Reads a signed integer (major type 0 or major type 1) into `i64`.
    pub fn read_int(&mut self) -> Result<i64, CborError> {
        let (major, val) = self.read_head()?;
        match major {
            0 => i64::try_from(val).map_err(|_| CborError::LengthOverflow),
            1 => {
                let mag = i64::try_from(val).map_err(|_| CborError::LengthOverflow)?;
                Ok((-1i64).wrapping_sub(mag))
            }
            got => Err(CborError::UnexpectedMajorType { expected: 0, got }),
        }
    }

    /// Reads a borrowed byte string payload (major type 2) using wasm32-safe length conversion.
    pub fn read_bstr(&mut self) -> Result<&'a [u8], CborError> {
        let raw_len = self.expect_major(2)?;
        let len = usize::try_from(raw_len).map_err(|_| CborError::LengthOverflow)?;
        self.read_exact_slice(len)
    }

    /// Reads a borrowed UTF-8 text string (major type 3) using wasm32-safe length conversion.
    pub fn read_tstr(&mut self) -> Result<&'a str, CborError> {
        let raw_len = self.expect_major(3)?;
        let len = usize::try_from(raw_len).map_err(|_| CborError::LengthOverflow)?;
        let bytes = self.read_exact_slice(len)?;
        str::from_utf8(bytes).map_err(|_| CborError::InvalidUtf8)
    }

    /// Reads a map key and validates strict RFC 8949 §4.2.1 ascending order against `prev`.
    pub fn read_sorted_tstr_key(&mut self, prev: &mut Option<&'a str>) -> Result<&'a str, CborError> {
        let key = self.read_tstr()?;
        if let Some(p) = *prev {
            if cmp_tstr_cbor_keys(p, key) != Ordering::Less {
                return Err(CborError::UnsortedOrDuplicateKey);
            }
        }
        *prev = Some(key);
        Ok(key)
    }

    /// Reads a definite array length (major type 4) using wasm32-safe conversion.
    pub fn read_array_len(&mut self) -> Result<usize, CborError> {
        let raw_len = self.expect_major(4)?;
        usize::try_from(raw_len).map_err(|_| CborError::LengthOverflow)
    }

    /// Reads a definite map length (major type 5) using wasm32-safe conversion.
    pub fn read_map_len(&mut self) -> Result<usize, CborError> {
        let raw_len = self.expect_major(5)?;
        usize::try_from(raw_len).map_err(|_| CborError::LengthOverflow)
    }

    /// Reads a semantic tag value (major type 6).
    #[inline]
    pub fn read_tag(&mut self) -> Result<u64, CborError> {
        self.expect_major(6)
    }

    /// Reads a tag and verifies it equals `CBOR_LD_TAG` (`0x0600`).
    pub fn expect_cbor_ld_tag(&mut self) -> Result<(), CborError> {
        let got = self.read_tag()?;
        if got != CBOR_LD_TAG {
            return Err(CborError::TagMismatch {
                expected: CBOR_LD_TAG,
                got,
            });
        }
        Ok(())
    }

    /// Reads a strict CBOR boolean (`0xF4` or `0xF5`).
    pub fn read_bool(&mut self) -> Result<bool, CborError> {
        let byte = self.read_exact_slice(1)?[0];
        match byte {
            0xF4 => Ok(false),
            0xF5 => Ok(true),
            _ => {
                let got = byte >> 5;
                if got != 7 {
                    Err(CborError::UnexpectedMajorType { expected: 7, got })
                } else {
                    Err(CborError::InvalidSimpleValue)
                }
            }
        }
    }

    /// Reads a strict CBOR `null` (`0xF6`).
    pub fn read_null(&mut self) -> Result<(), CborError> {
        let byte = self.read_exact_slice(1)?[0];
        if byte == 0xF6 {
            Ok(())
        } else {
            let got = byte >> 5;
            if got != 7 {
                Err(CborError::UnexpectedMajorType { expected: 7, got })
            } else {
                Err(CborError::InvalidSimpleValue)
            }
        }
    }
}
