// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Bounded pure-Rust `#![no_std]` zero-heap RFC 8878 Zstd frame codec (`windowLog <= 17`).
//!
//! Uses only caller-provided scratch (`(1 << window_log2) + 32 KiB`).
//! Supports RFC 8878 `Raw_Block`, `RLE_Block`, and `Compressed_Block` (LZ77 sequences with
//! `Predefined_Mode` / `RLE_Mode` FSE and repeat offsets `[1, 4, 8]`) plus XXH64 checksum.

use super::{QmshDecodeError, ZSTD_FSE_SCRATCH_BYTES};

pub const ZSTD_MAGIC: u32 = 0xFD2F_B528;
pub const ZSTD_MAX_WINDOW_LOG: u8 = 17;
pub const ZSTD_MIN_WINDOW_LOG: u8 = 10;
const ZSTD_MAX_BLOCK_SIZE: usize = 128 * 1024;
const HASH_BITS: usize = 12;
const HASH_SIZE: usize = 1 << HASH_BITS; // 4096 * u32 = 16 KiB in caller scratch

const LL_DEFAULT_NORM: [i16; 36] = [4,3,2,2,2,2,2,2,2,2,2,2,2,1,1,1,2,2,2,2,2,2,2,2,2,3,2,1,1,1,1,1,-1,-1,-1,-1];
const ML_DEFAULT_NORM: [i16; 53] = [1,4,3,2,2,2,2,2,2,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,-1,-1,-1,-1,-1,-1,-1];
const OF_DEFAULT_NORM: [i16; 29] = [1,1,1,1,1,1,2,2,2,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,-1,-1,-1,-1,-1];
const LL_BASE: [u32; 36] = [0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,18,20,22,24,28,32,40,48,64,128,256,512,1024,2048,4096,8192,16384,32768,65536];
const LL_BITS: [u8; 36] = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,1,1,1,2,2,3,3,4,6,7,8,9,10,11,12,13,14,15,16];
const ML_BASE: [u32; 53] = [3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,32,33,34,35,37,39,41,43,47,51,59,67,83,99,131,259,515,1027,2051,4099,8195,16387,32771,65539];
const ML_BITS: [u8; 53] = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,1,1,1,2,2,3,3,4,4,5,7,8,9,10,11,12,13,14,15,16];

/// XXH64 (seed 0) low-32-bit digest used by RFC 8878 content checksums.
fn xxh64_low32(data: &[u8]) -> u32 {
    const P1: u64 = 0x9E37_79B1_85EB_CA87;
    const P2: u64 = 0xC2B2_AE3D_27D4_EB4F;
    const P3: u64 = 0x1656_67B1_9E37_79F9;
    const P4: u64 = 0x85EB_CA77_C2B2_AE63;
    const P5: u64 = 0x27D4_EB2F_1656_67C5;
    let round = |acc: u64, lane: u64| acc.wrapping_add(lane.wrapping_mul(P2)).rotate_left(31).wrapping_mul(P1);
    let merge = |mut acc: u64, val: u64| { acc ^= round(0, val); acc.wrapping_mul(P1).wrapping_add(P4) };
    let rd64 = |i: usize| u64::from_le_bytes([data[i], data[i+1], data[i+2], data[i+3], data[i+4], data[i+5], data[i+6], data[i+7]]);
    let mut i = 0usize;
    let mut h: u64 = if data.len() >= 32 {
        let (mut v1, mut v2, mut v3, mut v4) = (P1.wrapping_add(P2), P2, 0u64, 0u64.wrapping_sub(P1));
        while i + 32 <= data.len() {
            v1 = round(v1, rd64(i)); v2 = round(v2, rd64(i + 8));
            v3 = round(v3, rd64(i + 16)); v4 = round(v4, rd64(i + 24));
            i += 32;
        }
        let acc = v1.rotate_left(1).wrapping_add(v2.rotate_left(7)).wrapping_add(v3.rotate_left(12)).wrapping_add(v4.rotate_left(18));
        merge(merge(merge(merge(acc, v1), v2), v3), v4)
    } else { P5 };
    h = h.wrapping_add(data.len() as u64);
    while i + 8 <= data.len() { h ^= round(0, rd64(i)); h = h.rotate_left(27).wrapping_mul(P1).wrapping_add(P4); i += 8; }
    if i + 4 <= data.len() {
        let k = u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as u64;
        h ^= k.wrapping_mul(P1); h = h.rotate_left(23).wrapping_mul(P2).wrapping_add(P3); i += 4;
    }
    while i < data.len() { h ^= (data[i] as u64).wrapping_mul(P5); h = h.rotate_left(11).wrapping_mul(P1); i += 1; }
    h ^= h >> 33; h = h.wrapping_mul(P2); h ^= h >> 29; h = h.wrapping_mul(P3); h ^= h >> 32;
    h as u32
}

#[derive(Clone, Copy)]
struct FseEntry { sym: u8, nb_bits: u8, baseline: u16 }

#[derive(Clone, Copy)]
struct FseTable { log: u8, entries: [FseEntry; 64] }

impl FseTable {
    const fn empty() -> Self { Self { log: 0, entries: [FseEntry { sym: 0, nb_bits: 0, baseline: 0 }; 64] } }
    fn rle(sym: u8) -> Self { let mut t = Self::empty(); t.entries[0] = FseEntry { sym, nb_bits: 0, baseline: 0 }; t }

    fn build_from_norm(norm: &[i16], log: u8) -> Result<Self, QmshDecodeError> {
        let size = 1usize << log;
        if size > 64 { return Err(QmshDecodeError::ZstdDecodeFailed); }
        let mut tbl = Self::empty();
        tbl.log = log;
        let (mut syms, mut next_state) = ([0u8; 64], [0u16; 64]);
        let (mut high, step, mask, mut pos) = (size, (size >> 1) + (size >> 3) + 3, size - 1, 0usize);
        for (s, &n) in norm.iter().enumerate() {
            if n == -1 { high -= 1; syms[high] = s as u8; next_state[s] = 1; }
        }
        for (s, &n) in norm.iter().enumerate() {
            if n <= 0 { continue; }
            next_state[s] = n as u16;
            for _ in 0..n {
                syms[pos] = s as u8;
                pos = (pos + step) & mask;
                while pos >= high { pos = (pos + step) & mask; }
            }
        }
        for i in 0..size {
            let s = syms[i];
            let ns = next_state[s as usize];
            next_state[s as usize] = ns + 1;
            let nb = log.saturating_sub(15 - ns.leading_zeros() as u8);
            let base = (ns << nb).saturating_sub(size as u16);
            tbl.entries[i] = FseEntry { sym: s, nb_bits: nb, baseline: base };
        }
        Ok(tbl)
    }

    fn find_encode_step(&self, sym: u8, target_next: u16) -> Option<(u16, u16, u8)> {
        let size = 1usize << self.log;
        for st in 0..size {
            let e = self.entries[st];
            if e.sym == sym && target_next >= e.baseline && target_next < e.baseline + (1u16 << e.nb_bits) {
                return Some((st as u16, target_next - e.baseline, e.nb_bits));
            }
        }
        None
    }

    fn find_last_state(&self, sym: u8) -> Option<u16> {
        (0..(1usize << self.log)).find(|&st| self.entries[st].sym == sym).map(|st| st as u16)
    }
}

struct RevBitReader<'a> { data: &'a [u8], bit_pos: isize }

impl<'a> RevBitReader<'a> {
    fn new(data: &'a [u8]) -> Result<Self, QmshDecodeError> {
        let last = *data.last().ok_or(QmshDecodeError::ZstdDecodeFailed)?;
        if last == 0 { return Err(QmshDecodeError::ZstdDecodeFailed); }
        let top = 7 - last.leading_zeros() as isize;
        Ok(Self { data, bit_pos: ((data.len() - 1) * 8) as isize + top - 1 })
    }
    fn read_bits(&mut self, n: u8) -> Result<u32, QmshDecodeError> {
        let mut val = 0u32;
        for _ in 0..n {
            if self.bit_pos < 0 { return Err(QmshDecodeError::ZstdDecodeFailed); }
            let bi = (self.bit_pos as usize) >> 3;
            let shift = (self.bit_pos as usize) & 7;
            val = (val << 1) | u32::from((self.data[bi] >> shift) & 1);
            self.bit_pos -= 1;
        }
        Ok(val)
    }
}

#[derive(Clone, Copy)]
struct Seq { ll: u32, ml: u32, of_val: u32 }

#[inline]
fn code_for_base(val: u32, bases: &[u32], bits: &[u8]) -> (u8, u32, u8) {
    let mut i = bases.len() - 1;
    while i > 0 && val < bases[i] { i -= 1; }
    (i as u8, val - bases[i], bits[i])
}

#[inline]
fn push_chunk(buf: &mut [(u32, u8)], len: &mut usize, val: u32, n: u8) -> bool {
    if n == 0 { return true; }
    if *len >= buf.len() { return false; }
    buf[*len] = (val, n); *len += 1; true
}

fn flush_chunks_rev(chunks: &[(u32, u8)], out: &mut [u8], pos: &mut usize) -> Result<usize, QmshDecodeError> {
    let (start, mut acc, mut acc_bits) = (*pos, 0u64, 0u32);
    let emit = |v: u32, n: u8, acc: &mut u64, ab: &mut u32, out: &mut [u8], p: &mut usize| -> Result<(), QmshDecodeError> {
        *acc |= (u64::from(v) & ((1u64 << n) - 1)) << *ab;
        *ab += u32::from(n);
        while *ab >= 8 {
            if *p >= out.len() { return Err(QmshDecodeError::OutputTooSmall { need: *p + 1, got: out.len() }); }
            out[*p] = (*acc & 0xFF) as u8; *p += 1; *acc >>= 8; *ab -= 8;
        }
        Ok(())
    };
    for &(v, n) in chunks.iter().rev() { emit(v, n, &mut acc, &mut acc_bits, out, pos)?; }
    emit(1, 1, &mut acc, &mut acc_bits, out, pos)?; // RFC 8878 sentinel
    if acc_bits > 0 {
        if *pos >= out.len() { return Err(QmshDecodeError::OutputTooSmall { need: *pos + 1, got: out.len() }); }
        out[*pos] = (acc & 0xFF) as u8; *pos += 1;
    }
    Ok(*pos - start)
}

/// Encodes `src` as a single bounded-window RFC 8878 Zstd frame (`10 <= window_log2 <= 17`).
pub fn zstd_compress_bounded(src: &[u8], window_log2: u8, scratch: &mut [u8], out: &mut [u8]) -> Result<usize, QmshDecodeError> {
    if !(ZSTD_MIN_WINDOW_LOG..=ZSTD_MAX_WINDOW_LOG).contains(&window_log2) {
        return Err(QmshDecodeError::WindowLogOutOfRange(window_log2));
    }
    let need_scratch = (1usize << window_log2) + ZSTD_FSE_SCRATCH_BYTES;
    if scratch.len() < need_scratch {
        return Err(QmshDecodeError::ScratchTooSmall { need: need_scratch, got: scratch.len() });
    }
    let mut pos = 0usize;
    let put = |bs: &[u8], out: &mut [u8], p: &mut usize| -> Result<(), QmshDecodeError> {
        if *p + bs.len() > out.len() { return Err(QmshDecodeError::OutputTooSmall { need: *p + bs.len(), got: out.len() }); }
        out[*p..*p + bs.len()].copy_from_slice(bs); *p += bs.len(); Ok(())
    };
    put(&ZSTD_MAGIC.to_le_bytes(), out, &mut pos)?;
    put(&[0x80u8 | 0x04, (window_log2 - 10) << 3], out, &mut pos)?; // FCS=4B, checksum=1, single_seg=0
    put(&(src.len() as u32).to_le_bytes(), out, &mut pos)?;

    let ll_tbl = FseTable::build_from_norm(&LL_DEFAULT_NORM, 6)?;
    let ml_tbl = FseTable::build_from_norm(&ML_DEFAULT_NORM, 6)?;
    let of_tbl = FseTable::build_from_norm(&OF_DEFAULT_NORM, 5)?;
    let max_dist = (1usize << window_log2).min(ZSTD_MAX_BLOCK_SIZE);

    let mut blk_off = 0usize;
    let mut rep = [1u32, 4, 8];
    if src.is_empty() {
        put(&1u32.to_le_bytes()[..3], out, &mut pos)?; // empty last Raw_Block
    } else {
        while blk_off < src.len() {
            let blk_len = (src.len() - blk_off).min(ZSTD_MAX_BLOCK_SIZE);
            let blk = &src[blk_off..blk_off + blk_len];
            let last = u32::from(blk_off + blk_len == src.len());
            if blk.len() >= 4 && blk.iter().all(|&b| b == blk[0]) {
                let bh = last | (1u32 << 1) | ((blk_len as u32) << 3);
                put(&bh.to_le_bytes()[..3], out, &mut pos)?;
                put(&[blk[0]], out, &mut pos)?;
            } else {
                let saved = pos;
                let mut blk_rep = rep;
                let tried = try_emit_compressed_block(blk, last, max_dist, &ll_tbl, &ml_tbl, &of_tbl, &mut blk_rep, scratch, out, &mut pos);
                if tried.is_err() || (pos - saved) >= 3 + blk_len {
                    pos = saved;
                    let bh = last | ((blk_len as u32) << 3);
                    put(&bh.to_le_bytes()[..3], out, &mut pos)?;
                    put(blk, out, &mut pos)?;
                } else {
                    rep = blk_rep;
                }
            }
            blk_off += blk_len;
        }
    }
    put(&xxh64_low32(src).to_le_bytes(), out, &mut pos)?;
    Ok(pos)
}

#[allow(clippy::too_many_arguments)]
fn try_emit_compressed_block(
    blk: &[u8], last: u32, max_dist: usize, ll_tbl: &FseTable, ml_tbl: &FseTable, of_tbl: &FseTable,
    rep: &mut [u32; 3], scratch: &mut [u8], out: &mut [u8], pos: &mut usize,
) -> Result<(), QmshDecodeError> {
    const MAX_SEQS: usize = 256;
    let mut seqs = [Seq { ll: 0, ml: 0, of_val: 0 }; MAX_SEQS];
    let (mut lit_start, mut lit_run) = ([0usize; MAX_SEQS], [0usize; MAX_SEQS]);
    let (mut seq_count, mut lit_len, mut anchor, mut i) = (0usize, 0usize, 0usize, 0usize);
    let (hash_bytes, _) = scratch.split_at_mut(HASH_SIZE * 4);
    hash_bytes.fill(0xFF);

    while i + 4 <= blk.len() && seq_count < MAX_SEQS {
        let key = u32::from_le_bytes([blk[i], blk[i + 1], blk[i + 2], blk[i + 3]]);
        let h = ((key.wrapping_mul(0x9E37_79B1)) >> (32 - HASH_BITS)) as usize;
        let prev_off = u32::from_le_bytes([hash_bytes[h * 4], hash_bytes[h * 4 + 1], hash_bytes[h * 4 + 2], hash_bytes[h * 4 + 3]]);
        hash_bytes[h * 4..h * 4 + 4].copy_from_slice(&(i as u32).to_le_bytes());
        if prev_off != u32::MAX {
            let p = prev_off as usize;
            let dist = i - p;
            if dist > 0 && dist <= max_dist && blk[p..p + 4] == blk[i..i + 4] {
                let mut ml = 4usize;
                while i + ml < blk.len() && blk[p + ml] == blk[i + ml] && ml < 65539 { ml += 1; }
                let ll = i - anchor;
                let d32 = dist as u32;
                let of_val = if d32 == rep[0] && ll > 0 { 1 }
                    else if d32 == rep[1] && ll > 0 { rep.swap(0, 1); 2 }
                    else if d32 == rep[2] && ll > 0 { let r = rep[2]; rep[2] = rep[1]; rep[1] = rep[0]; rep[0] = r; 3 }
                    else { rep[2] = rep[1]; rep[1] = rep[0]; rep[0] = d32; d32 + 3 };
                lit_start[seq_count] = anchor; lit_run[seq_count] = ll; lit_len += ll;
                seqs[seq_count] = Seq { ll: ll as u32, ml: ml as u32, of_val };
                seq_count += 1; i += ml; anchor = i; continue;
            }
        }
        i += 1;
    }
    if seq_count == 0 { return Err(QmshDecodeError::ZstdDecodeFailed); }
    let tail_lits = blk.len() - anchor;
    lit_len += tail_lits;
    let body_start = *pos + 3;
    if body_start + 3 + lit_len + 4 + seq_count * 10 > out.len() { return Err(QmshDecodeError::ZstdDecodeFailed); }
    let mut w = body_start;
    // RFC 8878 §3.1.1.3.1.1: Raw_Literals_Block (type 0), Size_Format = 0b11 (3-byte, 20-bit length).
    let lhdr = (0b11u32 << 2) | ((lit_len as u32) << 4);
    out[w..w + 3].copy_from_slice(&lhdr.to_le_bytes()[..3]); w += 3;
    for s in 0..seq_count {
        out[w..w + lit_run[s]].copy_from_slice(&blk[lit_start[s]..lit_start[s] + lit_run[s]]);
        w += lit_run[s];
    }
    out[w..w + tail_lits].copy_from_slice(&blk[anchor..]); w += tail_lits;
    if seq_count < 128 { out[w] = seq_count as u8; w += 1; }
    else { out[w] = ((seq_count >> 8) as u8) | 0x80; out[w + 1] = (seq_count & 0xFF) as u8; w += 2; }
    out[w] = 0x00; w += 1; // Predefined FSE modes for LL, OF, ML

    let (mut ll_st, mut ml_st, mut of_st) = ([0u16; MAX_SEQS], [0u16; MAX_SEQS], [0u16; MAX_SEQS]);
    let (mut ll_tb, mut ml_tb, mut of_tb) = ([(0u16, 0u8); MAX_SEQS], [(0u16, 0u8); MAX_SEQS], [(0u16, 0u8); MAX_SEQS]);
    let mut codes = [(0u32, 0u32, 0u32, 0u8, 0u8, 0u8); MAX_SEQS];
    for s in (0..seq_count).rev() {
        let (ll_c, ll_ex, ll_eb) = code_for_base(seqs[s].ll, &LL_BASE, &LL_BITS);
        let (ml_c, ml_ex, ml_eb) = code_for_base(seqs[s].ml, &ML_BASE, &ML_BITS);
        let of_c = (31 - seqs[s].of_val.leading_zeros()) as u8;
        if of_c as usize >= OF_DEFAULT_NORM.len() { return Err(QmshDecodeError::ZstdDecodeFailed); }
        codes[s] = (ll_ex, ml_ex, seqs[s].of_val - (1u32 << of_c), ll_eb, ml_eb, of_c);
        if s + 1 == seq_count {
            ll_st[s] = ll_tbl.find_last_state(ll_c).ok_or(QmshDecodeError::ZstdDecodeFailed)?;
            ml_st[s] = ml_tbl.find_last_state(ml_c).ok_or(QmshDecodeError::ZstdDecodeFailed)?;
            of_st[s] = of_tbl.find_last_state(of_c).ok_or(QmshDecodeError::ZstdDecodeFailed)?;
        } else {
            let (ls, lv, lb) = ll_tbl.find_encode_step(ll_c, ll_st[s + 1]).ok_or(QmshDecodeError::ZstdDecodeFailed)?;
            let (ms, mv, mb) = ml_tbl.find_encode_step(ml_c, ml_st[s + 1]).ok_or(QmshDecodeError::ZstdDecodeFailed)?;
            let (os, ov, ob) = of_tbl.find_encode_step(of_c, of_st[s + 1]).ok_or(QmshDecodeError::ZstdDecodeFailed)?;
            ll_st[s] = ls; ml_st[s] = ms; of_st[s] = os;
            ll_tb[s] = (lv, lb); ml_tb[s] = (mv, mb); of_tb[s] = (ov, ob);
        }
    }
    let mut chunks = [(0u32, 0u8); MAX_SEQS * 6 + 3];
    let mut clen = 0usize;
    push_chunk(&mut chunks, &mut clen, u32::from(ll_st[0]), ll_tbl.log);
    push_chunk(&mut chunks, &mut clen, u32::from(of_st[0]), of_tbl.log);
    push_chunk(&mut chunks, &mut clen, u32::from(ml_st[0]), ml_tbl.log);
    for s in 0..seq_count {
        let (ll_ex, ml_ex, of_ex, ll_eb, ml_eb, of_eb) = codes[s];
        if !push_chunk(&mut chunks, &mut clen, of_ex, of_eb)
            || !push_chunk(&mut chunks, &mut clen, ml_ex, ml_eb)
            || !push_chunk(&mut chunks, &mut clen, ll_ex, ll_eb) { return Err(QmshDecodeError::ZstdDecodeFailed); }
        if s + 1 < seq_count && (!push_chunk(&mut chunks, &mut clen, u32::from(ll_tb[s].0), ll_tb[s].1)
            || !push_chunk(&mut chunks, &mut clen, u32::from(ml_tb[s].0), ml_tb[s].1)
            || !push_chunk(&mut chunks, &mut clen, u32::from(of_tb[s].0), of_tb[s].1)) { return Err(QmshDecodeError::ZstdDecodeFailed); }
    }
    flush_chunks_rev(&chunks[..clen], out, &mut w)?;
    let bh = last | (2u32 << 1) | (((w - body_start) as u32) << 3);
    out[*pos..*pos + 3].copy_from_slice(&bh.to_le_bytes()[..3]);
    *pos = w;
    Ok(())
}

/// Decodes one bounded-window RFC 8878 Zstd frame strictly inside caller scratch (`windowLog <= max_window_log <= 17`).
pub fn zstd_decompress_bounded(src: &[u8], max_window_log: u8, scratch: &mut [u8], out: &mut [u8]) -> Result<usize, QmshDecodeError> {
    if !(ZSTD_MIN_WINDOW_LOG..=ZSTD_MAX_WINDOW_LOG).contains(&max_window_log) {
        return Err(QmshDecodeError::WindowLogOutOfRange(max_window_log));
    }
    let window_cap = 1usize << max_window_log;
    let need_scratch = window_cap + ZSTD_FSE_SCRATCH_BYTES;
    if scratch.len() < need_scratch { return Err(QmshDecodeError::ScratchTooSmall { need: need_scratch, got: scratch.len() }); }
    if src.len() < 8 { return Err(QmshDecodeError::TruncatedStream); }
    if u32::from_le_bytes([src[0], src[1], src[2], src[3]]) != ZSTD_MAGIC { return Err(QmshDecodeError::ZstdDecodeFailed); }
    let fhd = src[4];
    if (fhd & 0x08) != 0 { return Err(QmshDecodeError::ReservedBitsNonZero); }
    let (single_seg, has_checksum, dict_flag, fcs_flag) = ((fhd & 0x20) != 0, (fhd & 0x04) != 0, fhd & 0x03, fhd >> 6);
    if dict_flag != 0 { return Err(QmshDecodeError::ZstdDecodeFailed); }
    let mut pos = 5usize;
    if !single_seg {
        let wd = *src.get(pos).ok_or(QmshDecodeError::TruncatedStream)?; pos += 1;
        let wlog = 10u8.saturating_add(wd >> 3);
        if wlog > max_window_log { return Err(QmshDecodeError::WindowLogOutOfRange(wlog)); }
        let base = 1usize << wlog;
        if base + ((base >> 3) * usize::from(wd & 7)) > window_cap { return Err(QmshDecodeError::WindowLogOutOfRange(wlog.saturating_add(1))); }
    }
    let fcs_len = match (fcs_flag, single_seg) { (0, false) => 0, (0, true) => 1, (1, _) => 2, (2, _) => 4, _ => 8 };
    if pos + fcs_len > src.len() { return Err(QmshDecodeError::TruncatedStream); }
    let declared_fcs: Option<usize> = match fcs_len {
        0 => None,
        1 => Some(usize::from(src[pos])),
        2 => Some(usize::from(u16::from_le_bytes([src[pos], src[pos + 1]])) + 256),
        4 => Some(u32::from_le_bytes([src[pos], src[pos + 1], src[pos + 2], src[pos + 3]]) as usize),
        _ => Some(usize::try_from(u64::from_le_bytes([src[pos], src[pos+1], src[pos+2], src[pos+3], src[pos+4], src[pos+5], src[pos+6], src[pos+7]])).map_err(|_| QmshDecodeError::ZstdDecodeFailed)?),
    };
    if single_seg && fcs_flag != 0 && declared_fcs.is_some_and(|fcs| fcs > window_cap) {
        return Err(QmshDecodeError::WindowLogOutOfRange(max_window_log.saturating_add(1)));
    }
    pos += fcs_len;
    let ll_tbl = FseTable::build_from_norm(&LL_DEFAULT_NORM, 6)?;
    let ml_tbl = FseTable::build_from_norm(&ML_DEFAULT_NORM, 6)?;
    let of_tbl = FseTable::build_from_norm(&OF_DEFAULT_NORM, 5)?;
    let (mut rep, mut out_pos) = ([1usize, 4, 8], 0usize);
    loop {
        if pos + 3 > src.len() { return Err(QmshDecodeError::TruncatedStream); }
        let bh = u32::from_le_bytes([src[pos], src[pos + 1], src[pos + 2], 0]); pos += 3;
        let (last, btype, bsize) = ((bh & 1) != 0, (bh >> 1) & 3, (bh >> 3) as usize);
        if bsize > ZSTD_MAX_BLOCK_SIZE { return Err(QmshDecodeError::ZstdDecodeFailed); }
        match btype {
            0 => {
                let end = pos.checked_add(bsize).ok_or(QmshDecodeError::TruncatedStream)?;
                if end > src.len() { return Err(QmshDecodeError::TruncatedStream); }
                let out_end = out_pos.checked_add(bsize).ok_or(QmshDecodeError::CountLimitExceeded)?;
                if out_end > out.len() { return Err(QmshDecodeError::OutputTooSmall { need: out_end, got: out.len() }); }
                out[out_pos..out_end].copy_from_slice(&src[pos..end]); out_pos = out_end; pos = end;
            }
            1 => {
                let byte = *src.get(pos).ok_or(QmshDecodeError::TruncatedStream)?; pos += 1;
                let out_end = out_pos.checked_add(bsize).ok_or(QmshDecodeError::CountLimitExceeded)?;
                if out_end > out.len() { return Err(QmshDecodeError::OutputTooSmall { need: out_end, got: out.len() }); }
                out[out_pos..out_end].fill(byte); out_pos = out_end;
            }
            2 => {
                let end = pos.checked_add(bsize).ok_or(QmshDecodeError::TruncatedStream)?;
                let blk = src.get(pos..end).ok_or(QmshDecodeError::TruncatedStream)?; pos = end;
                decode_compressed_block(blk, window_cap, &ll_tbl, &ml_tbl, &of_tbl, &mut rep, out, &mut out_pos)?;
            }
            _ => return Err(QmshDecodeError::ZstdDecodeFailed),
        }
        if last { break; }
    }
    if has_checksum {
        if pos + 4 > src.len() { return Err(QmshDecodeError::TruncatedStream); }
        let expected = u32::from_le_bytes([src[pos], src[pos + 1], src[pos + 2], src[pos + 3]]); pos += 4;
        if xxh64_low32(&out[..out_pos]) != expected { return Err(QmshDecodeError::ZstdDecodeFailed); }
    }
    if pos != src.len() { return Err(QmshDecodeError::TrailingBytes); }
    if let Some(fcs) = declared_fcs { if out_pos != fcs { return Err(QmshDecodeError::PayloadLengthMismatch); } }
    Ok(out_pos)
}

#[allow(clippy::too_many_arguments)]
fn decode_compressed_block(
    blk: &[u8], window_cap: usize, ll_tbl: &FseTable, ml_tbl: &FseTable, of_tbl: &FseTable,
    rep: &mut [usize; 3], out: &mut [u8], out_pos: &mut usize,
) -> Result<(), QmshDecodeError> {
    let lb0 = *blk.first().ok_or(QmshDecodeError::ZstdDecodeFailed)?;
    let (ltype, lfmt) = (lb0 & 0x03, (lb0 >> 2) & 0x03);
    // RFC 8878 §3.1.1.3.1.1: 0b00/0b10 = 1B (5-bit), 0b01 = 2B (12-bit), 0b11 = 3B (20-bit).
    let (lit_hdr_len, lit_len) = match lfmt {
        0 | 2 => (1usize, usize::from(lb0 >> 3)),
        1 => { if blk.len() < 2 { return Err(QmshDecodeError::TruncatedStream); } (2, (u16::from_le_bytes([blk[0], blk[1]]) >> 4) as usize) }
        _ => { if blk.len() < 3 { return Err(QmshDecodeError::TruncatedStream); } (3, (u32::from_le_bytes([blk[0], blk[1], blk[2], 0]) >> 4) as usize) }
    };
    let (lits_slice, rle_byte, mut s_pos): (&[u8], Option<u8>, usize) = match ltype {
        0 => { let end = lit_hdr_len.checked_add(lit_len).ok_or(QmshDecodeError::TruncatedStream)?; (blk.get(lit_hdr_len..end).ok_or(QmshDecodeError::TruncatedStream)?, None, end) }
        1 => { let b = *blk.get(lit_hdr_len).ok_or(QmshDecodeError::TruncatedStream)?; (&[], Some(b), lit_hdr_len + 1) }
        _ => return Err(QmshDecodeError::ZstdDecodeFailed),
    };
    let mut lit_off = 0usize;
    let sc0 = *blk.get(s_pos).ok_or(QmshDecodeError::TruncatedStream)?; s_pos += 1;
    let num_seqs = if sc0 == 0 { 0 } else if sc0 < 128 { usize::from(sc0) } else if sc0 < 255 {
        let sc1 = *blk.get(s_pos).ok_or(QmshDecodeError::TruncatedStream)?; s_pos += 1;
        (usize::from(sc0 - 128) << 8) + usize::from(sc1)
    } else {
        if s_pos + 2 > blk.len() { return Err(QmshDecodeError::TruncatedStream); }
        let v = usize::from(u16::from_le_bytes([blk[s_pos], blk[s_pos + 1]])) + 0x7F00; s_pos += 2; v
    };
    if num_seqs > 0 {
        let modes = *blk.get(s_pos).ok_or(QmshDecodeError::TruncatedStream)?; s_pos += 1;
        if (modes & 0x03) != 0 { return Err(QmshDecodeError::ReservedBitsNonZero); }
        let (rle_ll, rle_of, rle_ml);
        let ll_t = match (modes >> 6) & 3 { 0 => ll_tbl, 1 => { let s = *blk.get(s_pos).ok_or(QmshDecodeError::TruncatedStream)?; s_pos += 1; if usize::from(s) >= LL_BASE.len() { return Err(QmshDecodeError::ZstdDecodeFailed); } rle_ll = FseTable::rle(s); &rle_ll } _ => return Err(QmshDecodeError::ZstdDecodeFailed) };
        let of_t = match (modes >> 4) & 3 { 0 => of_tbl, 1 => { let s = *blk.get(s_pos).ok_or(QmshDecodeError::TruncatedStream)?; s_pos += 1; if usize::from(s) >= OF_DEFAULT_NORM.len() { return Err(QmshDecodeError::ZstdDecodeFailed); } rle_of = FseTable::rle(s); &rle_of } _ => return Err(QmshDecodeError::ZstdDecodeFailed) };
        let ml_t = match (modes >> 2) & 3 { 0 => ml_tbl, 1 => { let s = *blk.get(s_pos).ok_or(QmshDecodeError::TruncatedStream)?; s_pos += 1; if usize::from(s) >= ML_BASE.len() { return Err(QmshDecodeError::ZstdDecodeFailed); } rle_ml = FseTable::rle(s); &rle_ml } _ => return Err(QmshDecodeError::ZstdDecodeFailed) };
        let mut br = RevBitReader::new(&blk[s_pos..])?;
        let (mut ll_state, mut of_state, mut ml_state) = (br.read_bits(ll_t.log)? as usize, br.read_bits(of_t.log)? as usize, br.read_bits(ml_t.log)? as usize);
        for seq_i in 0..num_seqs {
            let (le, oe, me) = (ll_t.entries[ll_state], of_t.entries[of_state], ml_t.entries[ml_state]);
            if oe.sym >= 32 || usize::from(me.sym) >= ML_BASE.len() || usize::from(le.sym) >= LL_BASE.len() { return Err(QmshDecodeError::ZstdDecodeFailed); }
            let of_val = (1usize << oe.sym).checked_add(br.read_bits(oe.sym)? as usize).ok_or(QmshDecodeError::ZstdDecodeFailed)?;
            let ml_val = ML_BASE[me.sym as usize] as usize + br.read_bits(ML_BITS[me.sym as usize])? as usize;
            let ll_val = LL_BASE[le.sym as usize] as usize + br.read_bits(LL_BITS[le.sym as usize])? as usize;
            let lit_end = lit_off.checked_add(ll_val).ok_or(QmshDecodeError::ZstdDecodeFailed)?;
            let out_end = (*out_pos).checked_add(ll_val).and_then(|v| v.checked_add(ml_val)).ok_or(QmshDecodeError::CountLimitExceeded)?;
            if lit_end > lit_len { return Err(QmshDecodeError::ZstdDecodeFailed); }
            if out_end > out.len() { return Err(QmshDecodeError::OutputTooSmall { need: out_end, got: out.len() }); }
            if let Some(b) = rle_byte { out[*out_pos..*out_pos + ll_val].fill(b); } else { out[*out_pos..*out_pos + ll_val].copy_from_slice(&lits_slice[lit_off..lit_end]); }
            lit_off = lit_end; *out_pos += ll_val;
            let dist = if of_val > 3 { let d = of_val - 3; rep[2] = rep[1]; rep[1] = rep[0]; rep[0] = d; d } else {
                match if ll_val == 0 { of_val } else { of_val - 1 } {
                    0 => rep[0],
                    1 => { let v = rep[1]; rep[1] = rep[0]; rep[0] = v; v }
                    2 => { let v = rep[2]; rep[2] = rep[1]; rep[1] = rep[0]; rep[0] = v; v }
                    _ => {
                        let v = rep[0].checked_sub(1).ok_or(QmshDecodeError::ZstdDecodeFailed)?;
                        if v == 0 { return Err(QmshDecodeError::ZstdDecodeFailed); }
                        rep[2] = rep[1]; rep[1] = rep[0]; rep[0] = v; v
                    }
                }
            };
            if dist == 0 || dist > *out_pos || dist > window_cap { return Err(QmshDecodeError::ZstdDecodeFailed); }
            for _ in 0..ml_val { out[*out_pos] = out[*out_pos - dist]; *out_pos += 1; }
            if seq_i + 1 < num_seqs {
                ll_state = le.baseline as usize + br.read_bits(le.nb_bits)? as usize;
                ml_state = me.baseline as usize + br.read_bits(me.nb_bits)? as usize;
                of_state = oe.baseline as usize + br.read_bits(oe.nb_bits)? as usize;
            }
        }
        if br.bit_pos != -1 { return Err(QmshDecodeError::ZstdDecodeFailed); }
    }
    let rem = lit_len - lit_off;
    let out_end = (*out_pos).checked_add(rem).ok_or(QmshDecodeError::CountLimitExceeded)?;
    if out_end > out.len() { return Err(QmshDecodeError::OutputTooSmall { need: out_end, got: out.len() }); }
    if let Some(b) = rle_byte { out[*out_pos..out_end].fill(b); } else { out[*out_pos..out_end].copy_from_slice(&lits_slice[lit_off..lit_len]); }
    *out_pos = out_end;
    Ok(())
}
