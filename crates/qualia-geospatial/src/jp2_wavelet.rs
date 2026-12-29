// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust Wavelet / MQ-coded chunk codec implementing `CompressionCodec::Htj2kWavelet` (`3`)
//! for `.m64` 64x64 strata elevation chunks (`wasm32-unknown-unknown` clean, zero external deps).

pub const HTJ2K_CHUNK_MAGIC: [u8; 4] = *b"HWV1";
pub const HTJ2K_HEADER_BYTES: usize = 16;
pub const DEFAULT_MAX_DECODE_PIXELS: usize = 16_777_216; // 4096 x 4096

const ALPHA: f64 = -1.586_134_342_059_924;
const BETA: f64 = -0.052_980_118_572_961;
const GAMMA: f64 = 0.882_911_075_530_934;
const DELTA: f64 = 0.443_506_852_043_971;
const K_GAIN: f64 = 1.230_174_104_914_001;
const K_INV: f64 = 1.0 / K_GAIN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveletMode { Reversible53 = 0, Irreversible97 = 1 }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Htj2kError { InvalidMagic, Truncated, InvalidDimensions, BudgetExceeded, ChecksumMismatch, UnsupportedMode, BufferTooSmall }

// ISO/IEC 15444-1 Table C.2 MQ states: (Qe, NMPS, NLPS, SWITCH).
const MQ_STATES: [(u32, u8, u8, bool); 47] = [
    (0x5601,1,1,true),(0x3401,2,6,false),(0x1801,3,9,false),(0x0AC1,4,12,false),(0x0521,5,29,false),(0x0221,38,33,false),
    (0x5601,7,6,true),(0x5401,8,14,false),(0x4801,9,14,false),(0x3801,10,14,false),(0x3001,11,17,false),(0x2401,12,18,false),
    (0x1C01,13,20,false),(0x1601,29,21,false),(0x5601,15,14,true),(0x5401,16,14,false),(0x5101,17,15,false),(0x4801,18,16,false),
    (0x3801,19,17,false),(0x3401,20,18,false),(0x3001,21,19,false),(0x2801,22,19,false),(0x2401,23,20,false),(0x2201,24,21,false),
    (0x1C01,25,22,false),(0x1801,26,23,false),(0x1601,27,24,false),(0x1401,28,25,false),(0x1201,29,26,false),(0x1101,30,27,false),
    (0x0AC1,31,28,false),(0x09C1,32,29,false),(0x08A1,33,30,false),(0x0521,34,31,false),(0x0441,35,32,false),(0x02A1,36,33,false),
    (0x0221,37,34,false),(0x0141,38,35,false),(0x0111,39,36,false),(0x0085,40,37,false),(0x0049,41,38,false),(0x0025,42,39,false),
    (0x0015,43,40,false),(0x0009,44,41,false),(0x0005,45,42,false),(0x0001,45,43,false),(0x5601,46,46,false),
];

#[derive(Clone, Copy)]
struct MqCtx { state: u8, mps: u8 }

struct MqEnc { a: u32, c: u32, ct: i32, buf: Vec<u8>, b: u8, has_b: bool }
impl MqEnc {
    fn new() -> Self { Self { a: 0x8000, c: 0, ct: 12, buf: Vec::new(), b: 0, has_b: false } }
    fn encode(&mut self, ctx: &mut MqCtx, bit: u8) {
        let (qe, nmps, nlps, sw) = MQ_STATES[usize::from(ctx.state)];
        if (bit & 1) == ctx.mps {
            self.a -= qe;
            if (self.a & 0x8000) == 0 {
                if self.a < qe { self.a = qe; } else { self.c += qe; }
                ctx.state = nmps; self.renorm();
            } else { self.c += qe; }
        } else {
            self.a -= qe;
            if self.a < qe { self.c += qe; } else { self.a = qe; }
            if sw { ctx.mps ^= 1; }
            ctx.state = nlps; self.renorm();
        }
    }
    fn renorm(&mut self) {
        loop { self.a <<= 1; self.c <<= 1; self.ct -= 1; if self.ct == 0 { self.byte_out(); } if (self.a & 0x8000) != 0 { break; } }
    }
    fn byte_out(&mut self) {
        if self.has_b && self.b == 0xFF {
            self.buf.push(self.b); self.b = (self.c >> 20) as u8; self.c &= 0xFFFFF; self.ct = 7;
        } else if (self.c & 0x0800_0000) != 0 {
            if self.has_b {
                self.b = self.b.wrapping_add(1);
                if self.b == 0xFF {
                    self.c &= 0x07FF_FFFF; self.buf.push(self.b); self.b = (self.c >> 20) as u8; self.c &= 0xFFFFF; self.ct = 7; return;
                }
            }
            self.c &= 0x07FF_FFFF; if self.has_b { self.buf.push(self.b); }
            self.b = (self.c >> 19) as u8; self.c &= 0x7FFFF; self.ct = 8;
        } else {
            if self.has_b { self.buf.push(self.b); }
            self.b = (self.c >> 19) as u8; self.c &= 0x7FFFF; self.ct = 8;
        }
        self.has_b = true;
    }
    fn flush(mut self) -> Vec<u8> {
        let tc = self.c + self.a;
        self.c |= 0xFFFF; if self.c >= tc { self.c -= 0x8000; }
        self.c <<= self.ct; self.byte_out(); self.c <<= self.ct; self.byte_out();
        if self.has_b && self.b != 0xFF { self.buf.push(self.b); }
        while self.buf.last() == Some(&0xFF) { self.buf.pop(); }
        self.buf
    }
}

struct MqDec<'a> { data: &'a [u8], pos: usize, a: u32, c: u32, ct: i32, b: u8 }
impl<'a> MqDec<'a> {
    fn new(data: &'a [u8]) -> Self {
        let mut d = Self { data, pos: 0, a: 0x8000, c: 0, ct: 0, b: 0xFF };
        if !data.is_empty() { d.b = data[0]; d.pos = 1; }
        d.c = u32::from(d.b) << 16; d.byte_in(); d.c <<= 7; d.ct -= 7; d
    }
    fn decode(&mut self, ctx: &mut MqCtx) -> u8 {
        let (qe, nmps, nlps, sw) = MQ_STATES[usize::from(ctx.state)];
        self.a -= qe;
        if (self.c >> 16) < qe {
            let out = if self.a < qe {
                ctx.state = nmps;
                ctx.mps
            } else {
                let d = 1 - ctx.mps;
                if sw { ctx.mps ^= 1; }
                ctx.state = nlps;
                d
            };
            self.a = qe; self.renorm(); out
        } else {
            self.c -= qe << 16;
            if (self.a & 0x8000) == 0 {
                let out = if self.a < qe {
                    let d = 1 - ctx.mps;
                    if sw { ctx.mps ^= 1; }
                    ctx.state = nlps;
                    d
                } else {
                    ctx.state = nmps;
                    ctx.mps
                };
                self.renorm(); out
            } else { ctx.mps }
        }
    }
    fn renorm(&mut self) {
        loop { if self.ct == 0 { self.byte_in(); } self.a <<= 1; self.c <<= 1; self.ct -= 1; if (self.a & 0x8000) != 0 { break; } }
    }
    fn byte_in(&mut self) {
        if self.b == 0xFF {
            let next = self.data.get(self.pos).copied().unwrap_or(0xFF);
            if next > 0x8F { self.c += 0xFF00; self.ct = 8; } else { self.b = next; self.pos += 1; self.c += u32::from(self.b) << 9; self.ct = 7; }
        } else {
            self.b = if self.pos < self.data.len() { let v = self.data[self.pos]; self.pos += 1; v } else { 0xFF };
            self.c += u32::from(self.b) << 8; self.ct = 8;
        }
    }
}

#[inline]
fn mirror_idx(i: isize, len: usize) -> usize {
    if len <= 1 { return 0; }
    let p = (2 * (len - 1)) as isize;
    let m = i.rem_euclid(p);
    (if m >= len as isize { p - m } else { m }) as usize
}

/// Forward 2D 5/3 reversible integer lifting DWT.
pub fn dwt2d_53_forward(data: &mut [i32], width: usize, height: usize, levels: u8) {
    let (mut cw, mut ch) = (width, height);
    let mut line = vec![0i32; width.max(height)];
    for _ in 0..levels {
        if cw <= 1 && ch <= 1 { break; }
        if cw > 1 {
            for y in 0..ch {
                dwt1d_53_fwd(&mut data[y * width..y * width + cw]);
            }
        }
        if ch > 1 {
            for x in 0..cw {
                for y in 0..ch { line[y] = data[y * width + x]; }
                dwt1d_53_fwd(&mut line[..ch]);
                for y in 0..ch { data[y * width + x] = line[y]; }
            }
        }
        cw = cw.div_ceil(2); ch = ch.div_ceil(2);
    }
}

fn dwt1d_53_fwd(line: &mut [i32]) {
    let n = line.len(); if n <= 1 { return; }
    let (hl, hh) = (n.div_ceil(2), n / 2);
    let mut l: Vec<i32> = (0..hl).map(|i| line[2 * i]).collect();
    let mut h: Vec<i32> = (0..hh).map(|i| line[2 * i + 1]).collect();
    for i in 0..hh { h[i] = h[i].wrapping_sub((l[i] + l[mirror_idx(i as isize + 1, hl)]) >> 1); }
    for i in 0..hl { l[i] = l[i].wrapping_add((h[mirror_idx(i as isize - 1, hh)] + h[mirror_idx(i as isize, hh)] + 2) >> 2); }
    line[..hl].copy_from_slice(&l); line[hl..].copy_from_slice(&h);
}

fn dwt1d_53_inv(line: &mut [i32]) {
    let n = line.len(); if n <= 1 { return; }
    let (hl, hh) = (n.div_ceil(2), n / 2);
    let mut l = line[..hl].to_vec();
    let mut h = line[hl..].to_vec();
    for i in 0..hl { l[i] = l[i].wrapping_sub((h[mirror_idx(i as isize - 1, hh)] + h[mirror_idx(i as isize, hh)] + 2) >> 2); }
    for i in 0..hh { h[i] = h[i].wrapping_add((l[i] + l[mirror_idx(i as isize + 1, hl)]) >> 1); }
    for i in 0..hl { line[2 * i] = l[i]; }
    for i in 0..hh { line[2 * i + 1] = h[i]; }
}

/// Inverse 2D 5/3 reversible integer lifting DWT (bit-exact inverse).
pub fn dwt2d_53_inverse(data: &mut [i32], width: usize, height: usize, levels: u8) {
    let mut dims = Vec::new();
    let (mut cw, mut ch) = (width, height);
    for _ in 0..levels { if cw <= 1 && ch <= 1 { break; } dims.push((cw, ch)); cw = cw.div_ceil(2); ch = ch.div_ceil(2); }
    let mut line = vec![0i32; width.max(height)];
    for (rw, rh) in dims.into_iter().rev() {
        if rh > 1 {
            for x in 0..rw {
                for y in 0..rh { line[y] = data[y * width + x]; }
                dwt1d_53_inv(&mut line[..rh]);
                for y in 0..rh { data[y * width + x] = line[y]; }
            }
        }
        if rw > 1 { for y in 0..rh { dwt1d_53_inv(&mut data[y * width..y * width + rw]); } }
    }
}

fn dwt1d_97_fwd(line: &mut [f64]) {
    let n = line.len(); if n <= 1 { return; }
    let (hl, hh) = (n.div_ceil(2), n / 2);
    let mut l: Vec<f64> = (0..hl).map(|i| line[2 * i]).collect();
    let mut h: Vec<f64> = (0..hh).map(|i| line[2 * i + 1]).collect();
    for i in 0..hh { h[i] += ALPHA * (l[i] + l[mirror_idx(i as isize + 1, hl)]); }
    for i in 0..hl { l[i] += BETA * (h[mirror_idx(i as isize - 1, hh)] + h[mirror_idx(i as isize, hh)]); }
    for i in 0..hh { h[i] += GAMMA * (l[i] + l[mirror_idx(i as isize + 1, hl)]); }
    for i in 0..hl { l[i] += DELTA * (h[mirror_idx(i as isize - 1, hh)] + h[mirror_idx(i as isize, hh)]); }
    for v in &mut l { *v *= K_INV; } for v in &mut h { *v *= K_GAIN; }
    line[..hl].copy_from_slice(&l); line[hl..].copy_from_slice(&h);
}

fn dwt1d_97_inv(line: &mut [f64]) {
    let n = line.len(); if n <= 1 { return; }
    let (hl, hh) = (n.div_ceil(2), n / 2);
    let mut l = line[..hl].to_vec(); let mut h = line[hl..].to_vec();
    for v in &mut l { *v *= K_GAIN; } for v in &mut h { *v *= K_INV; }
    for i in 0..hl { l[i] -= DELTA * (h[mirror_idx(i as isize - 1, hh)] + h[mirror_idx(i as isize, hh)]); }
    for i in 0..hh { h[i] -= GAMMA * (l[i] + l[mirror_idx(i as isize + 1, hl)]); }
    for i in 0..hl { l[i] -= BETA * (h[mirror_idx(i as isize - 1, hh)] + h[mirror_idx(i as isize, hh)]); }
    for i in 0..hh { h[i] -= ALPHA * (l[i] + l[mirror_idx(i as isize + 1, hl)]); }
    for i in 0..hl { line[2 * i] = l[i]; } for i in 0..hh { line[2 * i + 1] = h[i]; }
}

/// Forward 2D 9/7 irreversible CDF floating-point lifting DWT.
pub fn dwt2d_97_forward(data: &mut [f64], width: usize, height: usize, levels: u8) {
    let (mut cw, mut ch) = (width, height);
    let mut col = vec![0.0f64; height];
    for _ in 0..levels {
        if cw <= 1 && ch <= 1 { break; }
        if cw > 1 { for y in 0..ch { dwt1d_97_fwd(&mut data[y * width..y * width + cw]); } }
        if ch > 1 { for x in 0..cw { for y in 0..ch { col[y] = data[y * width + x]; } dwt1d_97_fwd(&mut col[..ch]); for y in 0..ch { data[y * width + x] = col[y]; } } }
        cw = cw.div_ceil(2); ch = ch.div_ceil(2);
    }
}

/// Inverse 2D 9/7 irreversible CDF floating-point lifting DWT.
pub fn dwt2d_97_inverse(data: &mut [f64], width: usize, height: usize, levels: u8) {
    let mut dims = Vec::new();
    let (mut cw, mut ch) = (width, height);
    for _ in 0..levels { if cw <= 1 && ch <= 1 { break; } dims.push((cw, ch)); cw = cw.div_ceil(2); ch = ch.div_ceil(2); }
    let mut col = vec![0.0f64; height];
    for (rw, rh) in dims.into_iter().rev() {
        if rh > 1 { for x in 0..rw { for y in 0..rh { col[y] = data[y * width + x]; } dwt1d_97_inv(&mut col[..rh]); for y in 0..rh { data[y * width + x] = col[y]; } } }
        if rw > 1 { for y in 0..rh { dwt1d_97_inv(&mut data[y * width..y * width + rw]); } }
    }
}

#[inline]
fn fnv1a_32(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811C_9DC5u32, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// Encode a `width x height` `.m64` strata elevation chunk using 5/3 lossless or 9/7 lossy wavelet + MQ coding.
pub fn encode_htj2k_strata_chunk(
    elevations_mm: &[i32], width: usize, height: usize, mode: WaveletMode, levels: u8, quant_step_mm: f64,
) -> Result<Vec<u8>, Htj2kError> {
    if width == 0
        || height == 0
        || width > 65535
        || height > 65535
        || width.checked_mul(height) != Some(elevations_mm.len())
    {
        return Err(Htj2kError::InvalidDimensions);
    }
    let q_encoded = match mode { WaveletMode::Reversible53 => 0u8, WaveletMode::Irreversible97 => quant_step_mm.max(1.0).log2().round().clamp(0.0, 20.0) as u8 };
    let actual_step = 2.0f64.powi(i32::from(q_encoded));
    let coeffs: Vec<i32> = match mode {
        WaveletMode::Reversible53 => { let mut w = elevations_mm.to_vec(); dwt2d_53_forward(&mut w, width, height, levels); w }
        WaveletMode::Irreversible97 => {
            let mut w: Vec<f64> = elevations_mm.iter().map(|&v| f64::from(v)).collect();
            dwt2d_97_forward(&mut w, width, height, levels);
            w.into_iter().map(|v| (v / actual_step).trunc() as i32).collect()
        }
    };
    let bitplanes = (32 - coeffs.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0).leading_zeros()).min(31) as u8;
    let mut enc = MqEnc::new();
    let (mut sig_ctx, mut sign_ctx, mut mag_ctx) = ([MqCtx { state: 0, mps: 0 }; 4], MqCtx { state: 46, mps: 0 }, MqCtx { state: 0, mps: 0 });
    let mut sig = vec![false; coeffs.len()];
    for bp in (0..bitplanes).rev() {
        let mask = 1u32 << bp;
        for (i, &c) in coeffs.iter().enumerate() {
            let bit = u8::from((c.unsigned_abs() & mask) != 0);
            if !sig[i] {
                let ci = usize::from(i > 0 && sig[i - 1]) + 2 * usize::from(i >= width && sig[i - width]);
                enc.encode(&mut sig_ctx[ci], bit);
                if bit != 0 { sig[i] = true; enc.encode(&mut sign_ctx, u8::from(c < 0)); }
            } else { enc.encode(&mut mag_ctx, bit); }
        }
    }
    let payload = enc.flush();
    let mut out = Vec::with_capacity(HTJ2K_HEADER_BYTES + payload.len());
    out.extend_from_slice(&HTJ2K_CHUNK_MAGIC);
    out.extend_from_slice(&[mode as u8, levels]);
    out.extend_from_slice(&(width as u16).to_le_bytes());
    out.extend_from_slice(&(height as u16).to_le_bytes());
    out.extend_from_slice(&[bitplanes, q_encoded]);
    out.extend_from_slice(&fnv1a_32(&payload).to_le_bytes());
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Decode a chunk encoded by `encode_htj2k_strata_chunk` using `DEFAULT_MAX_DECODE_PIXELS`.
pub fn decode_htj2k_strata_chunk(bytes: &[u8]) -> Result<(usize, usize, Vec<i32>), Htj2kError> {
    decode_htj2k_strata_chunk_with_budget(bytes, DEFAULT_MAX_DECODE_PIXELS)
}

/// Decode a chunk encoded by `encode_htj2k_strata_chunk` with an explicit pixel budget,
/// rejecting oversized or overflowing dimensions fail-closed before any allocation.
pub fn decode_htj2k_strata_chunk_with_budget(bytes: &[u8], max_pixels: usize) -> Result<(usize, usize, Vec<i32>), Htj2kError> {
    if bytes.len() < HTJ2K_HEADER_BYTES { return Err(Htj2kError::Truncated); }
    if bytes[..4] != HTJ2K_CHUNK_MAGIC { return Err(Htj2kError::InvalidMagic); }
    let mode = match bytes[4] { 0 => WaveletMode::Reversible53, 1 => WaveletMode::Irreversible97, _ => return Err(Htj2kError::UnsupportedMode) };
    let (levels, bitplanes, q_encoded) = (bytes[5], bytes[10], bytes[11]);
    let (width, height) = (usize::from(u16::from_le_bytes([bytes[6], bytes[7]])), usize::from(u16::from_le_bytes([bytes[8], bytes[9]])));
    let expected = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    let payload = &bytes[HTJ2K_HEADER_BYTES..];
    if width == 0 || height == 0 || bitplanes > 31 { return Err(Htj2kError::InvalidDimensions); }

    let count = width.checked_mul(height).ok_or(Htj2kError::InvalidDimensions)?;
    if count > max_pixels { return Err(Htj2kError::BudgetExceeded); }
    let elem_bytes = match mode {
        WaveletMode::Reversible53 => core::mem::size_of::<i32>(),
        WaveletMode::Irreversible97 => core::mem::size_of::<f64>(),
    };
    let _ = count.checked_mul(elem_bytes).ok_or(Htj2kError::BudgetExceeded)?;
    if fnv1a_32(payload) != expected { return Err(Htj2kError::ChecksumMismatch); }

    let (mut mags, mut signs, mut sig) = (vec![0u32; count], vec![0u8; count], vec![false; count]);
    let mut dec = MqDec::new(payload);
    let (mut sig_ctx, mut sign_ctx, mut mag_ctx) = ([MqCtx { state: 0, mps: 0 }; 4], MqCtx { state: 46, mps: 0 }, MqCtx { state: 0, mps: 0 });
    for bp in (0..bitplanes).rev() {
        let mask = 1u32 << bp;
        for i in 0..count {
            if !sig[i] {
                let ci = usize::from(i > 0 && sig[i - 1]) + 2 * usize::from(i >= width && sig[i - width]);
                if dec.decode(&mut sig_ctx[ci]) != 0 { sig[i] = true; mags[i] |= mask; signs[i] = dec.decode(&mut sign_ctx); }
            } else if dec.decode(&mut mag_ctx) != 0 { mags[i] |= mask; }
        }
    }
    let coeffs: Vec<i32> = (0..count).map(|i| if signs[i] != 0 { -(mags[i] as i32) } else { mags[i] as i32 }).collect();
    match mode {
        WaveletMode::Reversible53 => { let mut w = coeffs; dwt2d_53_inverse(&mut w, width, height, levels); Ok((width, height, w)) }
        WaveletMode::Irreversible97 => {
            let step = 2.0f64.powi(i32::from(q_encoded));
            let mut w: Vec<f64> = coeffs.into_iter().map(|v| if v == 0 { 0.0 } else { (f64::from(v) + if v > 0 { 0.5 } else { -0.5 }) * step }).collect();
            dwt2d_97_inverse(&mut w, width, height, levels);
            Ok((width, height, w.into_iter().map(|v| v.round() as i32).collect()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn htj2k_53_lossless_strata_roundtrip_bit_exact() {
        let elev: Vec<i32> = (0..64).flat_map(|y| (0..64).map(move |x| 510_000 + x * 120 + y * 85 - if x > 40 { 15_000 } else { 0 })).collect();
        let enc = encode_htj2k_strata_chunk(&elev, 64, 64, WaveletMode::Reversible53, 3, 1.0).unwrap();
        let (dw, dh, dec) = decode_htj2k_strata_chunk(&enc).unwrap();
        assert_eq!((dw, dh), (64, 64)); assert_eq!(dec, elev); assert!(enc.len() < elev.len() * 4);
    }
    #[test]
    fn htj2k_97_lossy_strata_roundtrip_and_checksum_fail_closed() {
        let elev: Vec<i32> = (0..1024).map(|i| 350_000 + ((((i % 32) as f64) * 0.25).sin() * 4000.0) as i32).collect();
        let mut enc = encode_htj2k_strata_chunk(&elev, 32, 32, WaveletMode::Irreversible97, 2, 16.0).unwrap();
        let (_, _, dec) = decode_htj2k_strata_chunk(&enc).unwrap();
        assert!(elev.iter().zip(&dec).map(|(a, b)| (a - b).abs()).max().unwrap() < 128);
        let last = enc.len() - 1; enc[last] ^= 0xFF;
        assert_eq!(decode_htj2k_strata_chunk(&enc), Err(Htj2kError::ChecksumMismatch));
    }
    #[test]
    fn htj2k_rejects_crafted_65535_header_and_custom_budget_before_allocation() {
        let mut crafted = [0u8; HTJ2K_HEADER_BYTES];
        crafted[..4].copy_from_slice(&HTJ2K_CHUNK_MAGIC);
        crafted[4] = WaveletMode::Reversible53 as u8;
        crafted[5] = 1;
        crafted[6..8].copy_from_slice(&u16::MAX.to_le_bytes());
        crafted[8..10].copy_from_slice(&u16::MAX.to_le_bytes());
        crafted[10] = 1;
        crafted[12..16].copy_from_slice(&fnv1a_32(&[]).to_le_bytes());
        assert_eq!(decode_htj2k_strata_chunk(&crafted), Err(Htj2kError::BudgetExceeded));

        crafted[6..8].copy_from_slice(&0u16.to_le_bytes());
        assert_eq!(decode_htj2k_strata_chunk(&crafted), Err(Htj2kError::InvalidDimensions));

        let elev = vec![42i32; 32 * 32];
        let enc = encode_htj2k_strata_chunk(&elev, 32, 32, WaveletMode::Reversible53, 1, 1.0).unwrap();
        assert_eq!(decode_htj2k_strata_chunk_with_budget(&enc, 100), Err(Htj2kError::BudgetExceeded));
    }
}
