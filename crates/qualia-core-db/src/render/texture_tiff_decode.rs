// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Bounded Classic TIFF / BigTIFF strip and tile decoding into `RGBA8`.

use super::{
    decompress_lzw, decompress_packbits, inspect_tiff_texture, r_u16, r_u32, r_u64,
    TiffJp2Error, DEFAULT_MAX_TIFF_BYTES,
};

fn decompress_chunk_inner(comp: u16, raw: &[u8], max_out: usize) -> Result<Vec<u8>, TiffJp2Error> {
    match comp {
        1 => {
            if raw.len() > max_out { return Err(TiffJp2Error::BudgetExceeded); }
            Ok(raw.to_vec())
        }
        5 => decompress_lzw(raw, max_out),
        32773 => decompress_packbits(raw, max_out),
        8 | 32946 => {
            use std::io::Read;
            let dec = flate2::read::ZlibDecoder::new(raw);
            let mut out = Vec::new();
            dec.take((max_out as u64).saturating_add(1)).read_to_end(&mut out).map_err(|_| TiffJp2Error::CorruptStream)?;
            if out.len() > max_out { return Err(TiffJp2Error::BudgetExceeded); }
            Ok(out)
        }
        50000 => {
            use std::io::Read;
            let dec = ruzstd::decoding::StreamingDecoder::new(raw).map_err(|_| TiffJp2Error::CorruptStream)?;
            let mut out = Vec::new();
            dec.take((max_out as u64).saturating_add(1)).read_to_end(&mut out).map_err(|_| TiffJp2Error::CorruptStream)?;
            if out.len() > max_out { return Err(TiffJp2Error::BudgetExceeded); }
            Ok(out)
        }
        _ => Err(TiffJp2Error::UnsupportedFormat),
    }
}

fn undo_horizontal_predictor(chunk: &mut [u8], row_b: usize, spp: usize, bps: usize, le: bool) -> Result<(), TiffJp2Error> {
    if row_b == 0 || chunk.len() % row_b != 0 {
        return Err(TiffJp2Error::CorruptStream);
    }
    match bps {
        1 => {
            for row in chunk.chunks_exact_mut(row_b) {
                for k in spp..row_b {
                    row[k] = row[k].wrapping_add(row[k - spp]);
                }
            }
            Ok(())
        }
        2 => {
            let stride = spp.checked_mul(2).ok_or(TiffJp2Error::CorruptStream)?;
            for row in chunk.chunks_exact_mut(row_b) {
                for k in (stride..row_b).step_by(2) {
                    let prev = if le {
                        u16::from_le_bytes([row[k - stride], row[k - stride + 1]])
                    } else {
                        u16::from_be_bytes([row[k - stride], row[k - stride + 1]])
                    };
                    let cur = if le {
                        u16::from_le_bytes([row[k], row[k + 1]])
                    } else {
                        u16::from_be_bytes([row[k], row[k + 1]])
                    };
                    let sum = cur.wrapping_add(prev);
                    let out = if le { sum.to_le_bytes() } else { sum.to_be_bytes() };
                    row[k] = out[0];
                    row[k + 1] = out[1];
                }
            }
            Ok(())
        }
        _ => Err(TiffJp2Error::UnsupportedFormat),
    }
}

/// Decode a single-IFD Classic TIFF or BigTIFF into tightly packed `RGBA8` for GPU/KTX2/SVT upload.
pub fn decode_tiff_to_rgba8(bytes: &[u8], max_pixels: usize) -> Result<(u32, u32, Vec<u8>), TiffJp2Error> {
    let max_bytes = max_pixels.saturating_mul(16).min(DEFAULT_MAX_TIFF_BYTES);
    decode_tiff_to_rgba8_with_budget(bytes, max_pixels, max_bytes)
}

/// Decode a single-IFD Classic TIFF or BigTIFF into tightly packed `RGBA8` with explicit pixel
/// and decoded-byte budgets, failing closed on overflow, truncation, or unsupported predictors.
pub fn decode_tiff_to_rgba8_with_budget(
    bytes: &[u8],
    max_pixels: usize,
    max_bytes: usize,
) -> Result<(u32, u32, Vec<u8>), TiffJp2Error> {
    let info = inspect_tiff_texture(bytes)?;
    if !matches!(info.bits_per_sample, 8 | 16) || info.components == 0 {
        return Err(TiffJp2Error::UnsupportedFormat);
    }
    let px = (info.width as usize).checked_mul(info.height as usize).ok_or(TiffJp2Error::BudgetExceeded)?;
    if px > max_pixels { return Err(TiffJp2Error::BudgetExceeded); }
    let spp = usize::from(info.components);
    let bps = usize::from(info.bits_per_sample) / 8;
    let sample_bytes = spp.checked_mul(bps).ok_or(TiffJp2Error::BudgetExceeded)?;
    let raw_bytes = px.checked_mul(sample_bytes).ok_or(TiffJp2Error::BudgetExceeded)?;
    let rgba_bytes = px.checked_mul(4).ok_or(TiffJp2Error::BudgetExceeded)?;
    if raw_bytes > max_bytes || rgba_bytes > max_bytes {
        return Err(TiffJp2Error::BudgetExceeded);
    }
    let le = &bytes[..2] == b"II";
    let ifd_off = if info.is_bigtiff {
        usize::try_from(r_u64(bytes, 8, le).ok_or(TiffJp2Error::Truncated)?).map_err(|_| TiffJp2Error::Truncated)?
    } else {
        r_u32(bytes, 4, le).ok_or(TiffJp2Error::Truncated)? as usize
    };
    let (n, start, esz) = if info.is_bigtiff {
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
    let (mut offs, mut cnts, mut pred, mut photo) = (Vec::new(), Vec::new(), 1u16, 1u16);
    let (mut tw, mut th, mut is_tiled) = (info.width, info.height, false);
    let read_scalar = |ft: u16, vo: usize| -> Result<u32, TiffJp2Error> {
        match ft {
            3 => r_u16(bytes, vo, le).map(u32::from).ok_or(TiffJp2Error::Truncated),
            4 => r_u32(bytes, vo, le).ok_or(TiffJp2Error::Truncated),
            16 => r_u64(bytes, vo, le).and_then(|v| u32::try_from(v).ok()).ok_or(TiffJp2Error::Truncated),
            _ => Err(TiffJp2Error::UnsupportedFormat),
        }
    };
    let read_arr = |ft: u16, cnt: usize, vo: usize| -> Result<Vec<u64>, TiffJp2Error> {
        let es = match ft { 3 => 2usize, 4 => 4usize, 16 => 8usize, _ => return Err(TiffJp2Error::UnsupportedFormat) };
        let total = cnt.checked_mul(es).ok_or(TiffJp2Error::BudgetExceeded)?;
        if total > bytes.len() { return Err(TiffJp2Error::Truncated); }
        let icap = if info.is_bigtiff { 8 } else { 4 };
        let src = if total <= icap {
            bytes.get(vo..vo.checked_add(total).ok_or(TiffJp2Error::Truncated)?).ok_or(TiffJp2Error::Truncated)?
        } else {
            let raw_p = if info.is_bigtiff {
                r_u64(bytes, vo, le).ok_or(TiffJp2Error::Truncated)?
            } else {
                u64::from(r_u32(bytes, vo, le).ok_or(TiffJp2Error::Truncated)?)
            };
            let p = usize::try_from(raw_p).map_err(|_| TiffJp2Error::Truncated)?;
            bytes.get(p..p.checked_add(total).ok_or(TiffJp2Error::Truncated)?).ok_or(TiffJp2Error::Truncated)?
        };
        let mut out = Vec::with_capacity(cnt);
        for i in 0..cnt {
            out.push(match ft {
                3 => u64::from(r_u16(src, i * 2, le).ok_or(TiffJp2Error::Truncated)?),
                4 => u64::from(r_u32(src, i * 4, le).ok_or(TiffJp2Error::Truncated)?),
                16 => r_u64(src, i * 8, le).ok_or(TiffJp2Error::Truncated)?,
                _ => return Err(TiffJp2Error::UnsupportedFormat),
            });
        }
        Ok(out)
    };
    for i in 0..n {
        let eo = start + i * esz;
        let tag = r_u16(bytes, eo, le).ok_or(TiffJp2Error::Truncated)?;
        let ft = r_u16(bytes, eo + 2, le).ok_or(TiffJp2Error::Truncated)?;
        let (cnt, vo) = if info.is_bigtiff {
            let c = r_u64(bytes, eo + 4, le).ok_or(TiffJp2Error::Truncated)?;
            (usize::try_from(c).map_err(|_| TiffJp2Error::BudgetExceeded)?, eo + 12)
        } else {
            (r_u32(bytes, eo + 4, le).ok_or(TiffJp2Error::Truncated)? as usize, eo + 8)
        };
        match tag {
            262 => photo = u16::try_from(read_scalar(ft, vo)?).map_err(|_| TiffJp2Error::UnsupportedFormat)?,
            273 => offs = read_arr(ft, cnt, vo)?,
            278 => th = read_scalar(ft, vo)?.max(1),
            279 => cnts = read_arr(ft, cnt, vo)?,
            317 => pred = u16::try_from(read_scalar(ft, vo)?).map_err(|_| TiffJp2Error::UnsupportedFormat)?,
            322 => { tw = read_scalar(ft, vo)?.max(1); is_tiled = true; }
            323 => th = read_scalar(ft, vo)?.max(1),
            324 => { offs = read_arr(ft, cnt, vo)?; is_tiled = true; }
            325 => cnts = read_arr(ft, cnt, vo)?,
            _ => {}
        }
    }
    if !matches!(pred, 1 | 2) { return Err(TiffJp2Error::UnsupportedFormat); }
    let w = info.width as usize;
    let h = info.height as usize;
    let cw = if is_tiled { tw as usize } else { w };
    let ch = th as usize;
    let across = w.div_ceil(cw);
    let down = h.div_ceil(ch);
    let expected_chunks = across.checked_mul(down).ok_or(TiffJp2Error::BudgetExceeded)?;
    if offs.is_empty() || offs.len() != cnts.len() || offs.len() < expected_chunks {
        return Err(TiffJp2Error::Truncated);
    }
    let row_b = cw.checked_mul(sample_bytes).ok_or(TiffJp2Error::BudgetExceeded)?;
    let chunk_bytes = row_b.checked_mul(ch).ok_or(TiffJp2Error::BudgetExceeded)?;
    if chunk_bytes > max_bytes { return Err(TiffJp2Error::BudgetExceeded); }
    let chunk_max = chunk_bytes.checked_add(64).ok_or(TiffJp2Error::BudgetExceeded)?;
    let mut raw_img = vec![0u8; raw_bytes];
    for cy in 0..down {
        for cx in 0..across {
            let idx = cy.checked_mul(across).and_then(|v| v.checked_add(cx)).ok_or(TiffJp2Error::BudgetExceeded)?;
            if idx >= offs.len() || idx >= cnts.len() { return Err(TiffJp2Error::Truncated); }
            let s = usize::try_from(offs[idx]).map_err(|_| TiffJp2Error::Truncated)?;
            let l = usize::try_from(cnts[idx]).map_err(|_| TiffJp2Error::Truncated)?;
            let slice = bytes.get(s..s.checked_add(l).ok_or(TiffJp2Error::Truncated)?).ok_or(TiffJp2Error::Truncated)?;
            let mut chunk = decompress_chunk_inner(info.compression, slice, chunk_max)?;
            if pred == 2 {
                undo_horizontal_predictor(&mut chunk, row_b, spp, bps, le)?;
            }
            let copy_w = (w - cx * cw).min(cw);
            let copy_h = (h - cy * ch).min(ch);
            for ry in 0..copy_h {
                let d_off = cy.checked_mul(ch).and_then(|v| v.checked_add(ry))
                    .and_then(|y| y.checked_mul(w))
                    .and_then(|b| b.checked_add(cx.checked_mul(cw)?))
                    .and_then(|p| p.checked_mul(sample_bytes))
                    .ok_or(TiffJp2Error::Truncated)?;
                let s_off = ry.checked_mul(row_b).ok_or(TiffJp2Error::Truncated)?;
                let n_b = copy_w.checked_mul(sample_bytes).ok_or(TiffJp2Error::Truncated)?;
                let s_end = s_off.checked_add(n_b).ok_or(TiffJp2Error::Truncated)?;
                let d_end = d_off.checked_add(n_b).ok_or(TiffJp2Error::Truncated)?;
                if s_end > chunk.len() || d_end > raw_img.len() { return Err(TiffJp2Error::Truncated); }
                raw_img[d_off..d_end].copy_from_slice(&chunk[s_off..s_end]);
            }
        }
    }
    let mut rgba = vec![255u8; rgba_bytes];
    for p in 0..px {
        let off = p * sample_bytes;
        let sample = |k: usize| -> u8 {
            if bps == 1 { raw_img[off + k] } else { raw_img[off + k * 2 + usize::from(le)] }
        };
        let d = p * 4;
        if photo == 2 && spp >= 3 {
            rgba[d] = sample(0); rgba[d + 1] = sample(1); rgba[d + 2] = sample(2);
            if spp >= 4 { rgba[d + 3] = sample(3); }
        } else {
            let g = if photo == 0 { 255 - sample(0) } else { sample(0) };
            rgba[d..d + 3].copy_from_slice(&[g, g, g]);
            if spp >= 2 { rgba[d + 3] = sample(1); }
        }
    }
    Ok((info.width, info.height, rgba))
}
