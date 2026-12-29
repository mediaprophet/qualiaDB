// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust, `wasm32`-clean TIFF 6.0 / BigTIFF and JPEG 2000 (`.jp2`/`.j2k`) detection,
//! metadata inspection, and RGBA8 decoding for GPU texture / KTX2 / SVT ingestion.

pub const TIFF_LE_CLASSIC: [u8; 4] = [0x49, 0x49, 0x2A, 0x00];
pub const TIFF_BE_CLASSIC: [u8; 4] = [0x4D, 0x4D, 0x00, 0x2A];
pub const TIFF_LE_BIG: [u8; 4] = [0x49, 0x49, 0x2B, 0x00];
pub const TIFF_BE_BIG: [u8; 4] = [0x4D, 0x4D, 0x00, 0x2B];
pub const JP2_SIGNATURE: [u8; 12] = [
    0x00, 0x00, 0x00, 0x0C, b'j', b'P', b' ', b' ', 0x0D, 0x0A, 0x87, 0x0A,
];
pub const J2K_SOC_SIGNATURE: [u8; 4] = [0xFF, 0x4F, 0xFF, 0x51];
pub const DEFAULT_MAX_TIFF_BYTES: usize = 256 * 1024 * 1024;
const GEOJP2_UUID: [u8; 16] = [
    0xB1, 0x4B, 0xF8, 0xBD, 0x08, 0x3D, 0x4B, 0x43, 0xA5, 0xAE, 0x8C, 0xD7, 0xD5, 0xA6, 0xCE, 0x03,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiffJp2Error {
    InvalidSignature,
    Truncated,
    BudgetExceeded,
    CorruptStream,
    UnsupportedFormat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RasterTextureInfo {
    pub width: u32,
    pub height: u32,
    pub components: u16,
    pub bits_per_sample: u16,
    pub is_bigtiff: bool,
    pub is_jp2_container: bool,
    pub has_geojp2: bool,
    pub compression: u16,
}

#[inline]
pub fn is_tiff_bytes(bytes: &[u8]) -> bool {
    bytes.len() >= 4
        && matches!(
            &bytes[..4],
            b"II\x2a\x00" | b"MM\x00\x2a" | b"II\x2b\x00" | b"MM\x00\x2b"
        )
}

#[inline]
pub fn is_jp2_bytes(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && bytes[..12] == JP2_SIGNATURE
}

#[inline]
pub fn is_j2k_bytes(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && bytes[..4] == J2K_SOC_SIGNATURE
}

/// Detect canonical MIME type for TIFF / BigTIFF / JP2 / J2K texture payloads.
pub fn detect_tiff_or_jp2_mime(bytes: &[u8]) -> Option<&'static str> {
    if is_tiff_bytes(bytes) {
        Some("image/tiff")
    } else if is_jp2_bytes(bytes) {
        Some("image/jp2")
    } else if is_j2k_bytes(bytes) {
        Some("image/j2k")
    } else {
        None
    }
}

#[inline]
fn r_u16(b: &[u8], o: usize, le: bool) -> Option<u16> {
    let s = b.get(o..o.checked_add(2)?)?;
    Some(if le { u16::from_le_bytes([s[0], s[1]]) } else { u16::from_be_bytes([s[0], s[1]]) })
}
#[inline]
fn r_u32(b: &[u8], o: usize, le: bool) -> Option<u32> {
    let s = b.get(o..o.checked_add(4)?)?;
    Some(if le { u32::from_le_bytes([s[0], s[1], s[2], s[3]]) } else { u32::from_be_bytes([s[0], s[1], s[2], s[3]]) })
}
#[inline]
fn r_u64(b: &[u8], o: usize, le: bool) -> Option<u64> {
    let s = b.get(o..o.checked_add(8)?)?;
    let arr: [u8; 8] = s.try_into().ok()?;
    Some(if le { u64::from_le_bytes(arr) } else { u64::from_be_bytes(arr) })
}

/// Parse Classic TIFF (`42`) or BigTIFF (`43`) metadata into `RasterTextureInfo`.
pub fn inspect_tiff_texture(bytes: &[u8]) -> Result<RasterTextureInfo, TiffJp2Error> {
    if !is_tiff_bytes(bytes) || bytes.len() < 8 {
        return Err(TiffJp2Error::InvalidSignature);
    }
    let le = &bytes[..2] == b"II";
    let magic = r_u16(bytes, 2, le).ok_or(TiffJp2Error::Truncated)?;
    let (is_bigtiff, ifd_off) = match magic {
        42 => (false, r_u32(bytes, 4, le).ok_or(TiffJp2Error::Truncated)? as usize),
        43 => {
            if bytes.len() < 16 { return Err(TiffJp2Error::Truncated); }
            (true, usize::try_from(r_u64(bytes, 8, le).ok_or(TiffJp2Error::Truncated)?).map_err(|_| TiffJp2Error::Truncated)?)
        }
        _ => return Err(TiffJp2Error::InvalidSignature),
    };
    let (n, start, esz) = if is_bigtiff {
        let count = usize::try_from(r_u64(bytes, ifd_off, le).ok_or(TiffJp2Error::Truncated)?)
            .map_err(|_| TiffJp2Error::Truncated)?;
        (count, ifd_off.checked_add(8).ok_or(TiffJp2Error::Truncated)?, 20usize)
    } else {
        (
            r_u16(bytes, ifd_off, le).ok_or(TiffJp2Error::Truncated)? as usize,
            ifd_off.checked_add(2).ok_or(TiffJp2Error::Truncated)?,
            12usize,
        )
    };
    let table_bytes = n.checked_mul(esz).ok_or(TiffJp2Error::Truncated)?;
    if n == 0 || n > 4096 || start.checked_add(table_bytes).is_none_or(|e| e > bytes.len()) {
        return Err(TiffJp2Error::Truncated);
    }
    let (mut w, mut h, mut spp, mut bps, mut comp) = (0u32, 0u32, 1u16, 8u16, 1u16);
    for i in 0..n {
        let eo = start + i * esz;
        let tag = r_u16(bytes, eo, le).unwrap();
        let ft = r_u16(bytes, eo + 2, le).unwrap();
        let (cnt, vo) = if is_bigtiff { (r_u64(bytes, eo + 4, le).unwrap(), eo + 12) } else { (u64::from(r_u32(bytes, eo + 4, le).unwrap()), eo + 8) };
        let val = match ft {
            3 => r_u16(bytes, vo, le).unwrap_or(0) as u32,
            4 => r_u32(bytes, vo, le).unwrap_or(0),
            16 => r_u64(bytes, vo, le).unwrap_or(0) as u32,
            _ => 0,
        };
        let ptr = if is_bigtiff { r_u64(bytes, vo, le).unwrap_or(0) as usize } else { r_u32(bytes, vo, le).unwrap_or(0) as usize };
        match tag {
            256 => w = val,
            257 => h = val,
            258 => bps = if cnt == 1 { val as u16 } else { r_u16(bytes, ptr, le).unwrap_or(8) },
            259 => comp = val as u16,
            277 => spp = val as u16,
            _ => {}
        }
    }
    if w == 0 || h == 0 { return Err(TiffJp2Error::Truncated); }
    Ok(RasterTextureInfo {
        width: w, height: h, components: spp, bits_per_sample: bps,
        is_bigtiff, is_jp2_container: false, has_geojp2: false, compression: comp,
    })
}

/// Inspect a `.jp2` container or raw `.j2k` codestream header with zero heap allocation.
pub fn inspect_jp2_or_j2k_texture(bytes: &[u8]) -> Result<RasterTextureInfo, TiffJp2Error> {
    if is_jp2_bytes(bytes) {
        let mut pos = 12usize;
        let (mut w, mut h, mut comps, mut bps, mut has_geojp2) = (0u32, 0u32, 0u16, 8u16, false);
        while pos + 8 <= bytes.len() {
            let lbox = r_u32(bytes, pos, false).ok_or(TiffJp2Error::Truncated)?;
            let btype = &bytes[pos + 4..pos + 8];
            let (hl, bl) = if lbox == 1 {
                (16usize, usize::try_from(r_u64(bytes, pos + 8, false).ok_or(TiffJp2Error::Truncated)?).map_err(|_| TiffJp2Error::Truncated)?)
            } else if lbox == 0 {
                (8usize, bytes.len() - pos)
            } else {
                (8usize, lbox as usize)
            };
            if bl < hl || pos.checked_add(bl).is_none_or(|e| e > bytes.len()) {
                return Err(TiffJp2Error::Truncated);
            }
            let payload = &bytes[pos + hl..pos + bl];
            if btype == b"jp2h" {
                let mut sp = 0usize;
                while sp + 8 <= payload.len() {
                    let sl = r_u32(payload, sp, false).unwrap() as usize;
                    let st = &payload[sp + 4..sp + 8];
                    if sl < 8 || sp + sl > payload.len() { break; }
                    if st == b"ihdr" && sl >= 22 {
                        h = r_u32(payload, sp + 8, false).unwrap();
                        w = r_u32(payload, sp + 12, false).unwrap();
                        comps = r_u16(payload, sp + 16, false).unwrap();
                        bps = u16::from((payload[sp + 18] & 0x7F).saturating_add(1));
                    }
                    sp += sl;
                }
            } else if btype == b"uuid" && payload.len() >= 16 && payload[..16] == GEOJP2_UUID {
                has_geojp2 = true;
            }
            pos += bl;
        }
        if w == 0 || h == 0 || comps == 0 { return Err(TiffJp2Error::Truncated); }
        Ok(RasterTextureInfo {
            width: w, height: h, components: comps, bits_per_sample: bps,
            is_bigtiff: false, is_jp2_container: true, has_geojp2, compression: 34712,
        })
    } else if is_j2k_bytes(bytes) {
        if bytes.len() < 42 { return Err(TiffJp2Error::Truncated); }
        let xsiz = r_u32(bytes, 8, false).ok_or(TiffJp2Error::Truncated)?;
        let ysiz = r_u32(bytes, 12, false).ok_or(TiffJp2Error::Truncated)?;
        let xosiz = r_u32(bytes, 16, false).ok_or(TiffJp2Error::Truncated)?;
        let yosiz = r_u32(bytes, 20, false).ok_or(TiffJp2Error::Truncated)?;
        let comps = r_u16(bytes, 40, false).ok_or(TiffJp2Error::Truncated)?;
        let bps = if bytes.len() > 42 { u16::from((bytes[42] & 0x7F).saturating_add(1)) } else { 8 };
        let w = xsiz.saturating_sub(xosiz);
        let h = ysiz.saturating_sub(yosiz);
        if w == 0 || h == 0 || comps == 0 { return Err(TiffJp2Error::Truncated); }
        Ok(RasterTextureInfo {
            width: w, height: h, components: comps, bits_per_sample: bps,
            is_bigtiff: false, is_jp2_container: false, has_geojp2: false, compression: 34712,
        })
    } else {
        Err(TiffJp2Error::InvalidSignature)
    }
}

/// Decompress TIFF PackBits RLE (tag `32773`) with fail-closed output budget.
pub fn decompress_packbits(input: &[u8], max_out: usize) -> Result<Vec<u8>, TiffJp2Error> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < input.len() {
        let h = input[i] as i8;
        i += 1;
        if h >= 0 {
            let cnt = h as usize + 1;
            let slice = input.get(i..i.checked_add(cnt).ok_or(TiffJp2Error::CorruptStream)?).ok_or(TiffJp2Error::CorruptStream)?;
            if out.len().saturating_add(cnt) > max_out { return Err(TiffJp2Error::BudgetExceeded); }
            out.extend_from_slice(slice);
            i += cnt;
        } else if h > -128 {
            let cnt = (1i32 - i32::from(h)) as usize;
            let b = *input.get(i).ok_or(TiffJp2Error::CorruptStream)?;
            i += 1;
            if out.len().saturating_add(cnt) > max_out { return Err(TiffJp2Error::BudgetExceeded); }
            out.resize(out.len() + cnt, b);
        }
    }
    Ok(out)
}

/// Decompress TIFF LZW (tag `5`, MSB-first with early-change quirk) with fail-closed budget.
pub fn decompress_lzw(input: &[u8], max_out: usize) -> Result<Vec<u8>, TiffJp2Error> {
    let (mut bit_buf, mut bits, mut pos) = (0u64, 0u32, 0usize);
    let read_code = |w: u32, bb: &mut u64, bi: &mut u32, p: &mut usize| -> Option<u16> {
        while *bi < w {
            if *p >= input.len() { return None; }
            *bb = (*bb << 8) | u64::from(input[*p]);
            *bi += 8;
            *p += 1;
        }
        *bi -= w;
        let code = ((*bb >> *bi) & ((1u64 << w) - 1)) as u16;
        *bb &= (1u64 << *bi) - 1;
        Some(code)
    };
    let mut prefix = vec![u16::MAX; 4096];
    let mut suffix = vec![0u8; 4096];
    let mut lengths = vec![0u32; 4096];
    let mut first = vec![0u8; 4096];
    for c in 0..256usize { suffix[c] = c as u8; lengths[c] = 1; first[c] = c as u8; }
    let (mut code_sz, mut next, mut prev) = (9u32, 258usize, None::<u16>);
    let (mut scratch, mut out) = (Vec::with_capacity(64), Vec::new());

    let emit = |code: usize, pfx: &[u16], sfx: &[u8], lens: &[u32], sc: &mut Vec<u8>, o: &mut Vec<u8>| -> Result<(), TiffJp2Error> {
        if o.len().saturating_add(lens[code] as usize) > max_out { return Err(TiffJp2Error::BudgetExceeded); }
        sc.clear();
        let mut cur = code;
        while cur != u16::MAX as usize { sc.push(sfx[cur]); cur = pfx[cur] as usize; }
        o.extend(sc.iter().rev().copied());
        Ok(())
    };
    while let Some(code) = read_code(code_sz, &mut bit_buf, &mut bits, &mut pos) {
        if code == 257 { break; }
        if code == 256 { code_sz = 9; next = 258; prev = None; continue; }
        let ci = usize::from(code);
        let Some(pr) = prev else {
            if ci >= 256 { return Err(TiffJp2Error::CorruptStream); }
            emit(ci, &prefix, &suffix, &lengths, &mut scratch, &mut out)?;
            prev = Some(code);
            continue;
        };
        let pi = usize::from(pr);
        let fb = if ci < next {
            emit(ci, &prefix, &suffix, &lengths, &mut scratch, &mut out)?;
            first[ci]
        } else if ci == next && next < 4096 {
            let f = first[pi];
            emit(pi, &prefix, &suffix, &lengths, &mut scratch, &mut out)?;
            if out.len().saturating_add(1) > max_out { return Err(TiffJp2Error::BudgetExceeded); }
            out.push(f);
            f
        } else {
            return Err(TiffJp2Error::CorruptStream);
        };
        if next < 4096 {
            prefix[next] = pr; suffix[next] = fb; lengths[next] = lengths[pi] + 1; first[next] = first[pi];
            next += 1;
            if (next == 511 || next == 1023 || next == 2047) && code_sz < 12 { code_sz += 1; }
        }
        prev = Some(code);
    }
    Ok(out)
}

#[path = "texture_tiff_decode.rs"]
mod tiff_decode;
pub use tiff_decode::{decode_tiff_to_rgba8, decode_tiff_to_rgba8_with_budget};

#[cfg(test)]
#[path = "texture_tiff_jp2_tests.rs"]
mod tests;
