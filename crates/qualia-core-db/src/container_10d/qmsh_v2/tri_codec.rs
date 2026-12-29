// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! `QMSH v2` zero-heap triangle connectivity FIFO / watermark opcode codec (spec §6).
//!
//! Exhaustively handles `0x00..=0xFF`:
//! - `0x00..=0xEF`: 1-byte edge-FIFO + watermark/vertex-FIFO fast path
//! - `0xF0..=0xF5`: isolated, edge+varint, vert+2v, 2vert+v, 3vert, lossless soup fallback
//! - `0xF6`: meshlet boundary reset (`next = 0`, clear FIFOs)
//! - `0xF7`: strip/fan continuation run (`1..=64` triangles)
//! - `0xF8..=0xFF`: reserved, fail-closed `QmshDecodeError::UnsupportedOpcode`

use super::QmshDecodeError;

/// Index width mode (`codec_flags[6:5]`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexMode {
    LocalU8PerMeshlet = 0,
    BlockU16 = 1,
}

impl IndexMode {
    #[inline] pub const fn bytes_per_triangle(self) -> usize {
        match self { Self::LocalU8PerMeshlet => 3, Self::BlockU16 => 6 }
    }
}

/// Zero-heap FIFO/watermark decoder & encoder state.
#[derive(Clone, Copy, Debug)]
pub struct TriCodecState {
    pub next: u32,
    pub edge_fifo: [(u32, u32); 16],
    pub vert_fifo: [u32; 16],
    pub last_tri: (u32, u32, u32),
    pub meshlet_idx: u32,
}

impl Default for TriCodecState { fn default() -> Self { Self::new() } }

impl TriCodecState {
    #[inline] pub const fn new() -> Self {
        Self { next: 0, edge_fifo: [(0, 0); 16], vert_fifo: [0; 16], last_tri: (0, 0, 0), meshlet_idx: 0 }
    }
    #[inline] pub fn reset_meshlet(&mut self) {
        self.next = 0; self.edge_fifo = [(0, 0); 16]; self.vert_fifo = [0; 16];
        self.last_tri = (0, 0, 0); self.meshlet_idx = self.meshlet_idx.saturating_add(1);
    }
    #[inline] pub fn push_edge(&mut self, a: u32, b: u32) {
        let mut i = 15; while i > 0 { self.edge_fifo[i] = self.edge_fifo[i - 1]; i -= 1; } self.edge_fifo[0] = (a, b);
    }
    #[inline] pub fn push_vert(&mut self, v: u32) {
        let mut i = 15; while i > 0 { self.vert_fifo[i] = self.vert_fifo[i - 1]; i -= 1; } self.vert_fifo[0] = v;
    }
    #[inline] fn find_edge(&self, e: (u32, u32), max_slots: usize) -> Option<usize> { (0..max_slots).find(|&i| self.edge_fifo[i] == e) }
    #[inline] fn find_vert(&self, v: u32) -> Option<usize> { (0..16).find(|&i| self.vert_fifo[i] == v) }
}

/// Write a bounded LEB128 `uvarint` (at most 3 bytes, 21 value bits `0..=2_097_151`).
#[inline]
pub fn write_uvarint(mut val: u32, out: &mut [u8], pos: &mut usize) -> Result<(), QmshDecodeError> {
    if val > 0x001F_FFFF { return Err(QmshDecodeError::MalformedVarint); }
    loop {
        if *pos >= out.len() { return Err(QmshDecodeError::OutputTooSmall { need: *pos + 1, got: out.len() }); }
        let mut byte = (val & 0x7F) as u8; val >>= 7;
        if val != 0 { byte |= 0x80; }
        out[*pos] = byte; *pos += 1;
        if val == 0 { return Ok(()); }
    }
}

/// Read a bounded LEB128 `uvarint` (maximum 3 bytes; rejects 4th byte fail-closed).
#[inline]
pub fn read_uvarint(src: &[u8], pos: &mut usize) -> Result<u32, QmshDecodeError> {
    let mut val = 0u32;
    for i in 0..3 {
        let b = *src.get(*pos).ok_or(QmshDecodeError::TruncatedStream)?; *pos += 1;
        val |= u32::from(b & 0x7F) << (i * 7);
        if (b & 0x80) == 0 { return Ok(val); }
    }
    Err(QmshDecodeError::MalformedVarint)
}

#[inline]
fn encode_watermark_zigzag(state: &mut TriCodecState, idx: u32) -> Result<u32, QmshDecodeError> {
    if idx == state.next { state.next = state.next.checked_add(1).ok_or(QmshDecodeError::CountLimitExceeded)?; return Ok(0); }
    let delta = (state.next as i64) - (idx as i64);
    let zz = ((delta << 1) ^ (delta >> 63)) as u64;
    if zz > 0x001F_FFFF { return Err(QmshDecodeError::MalformedVarint); }
    Ok(zz as u32)
}

#[inline]
fn decode_watermark_zigzag(state: &mut TriCodecState, u: u32, vertex_limit: u32) -> Result<u32, QmshDecodeError> {
    let delta = ((u >> 1) as i32) ^ -((u & 1) as i32);
    if delta == 0 {
        let idx = state.next;
        if idx >= vertex_limit { return Err(QmshDecodeError::IndexOutOfBounds { idx, limit: vertex_limit }); }
        state.next = idx.checked_add(1).ok_or(QmshDecodeError::CountLimitExceeded)?;
        return Ok(idx);
    }
    let idx = (state.next as i32).checked_sub(delta).ok_or(QmshDecodeError::IndexOutOfBounds { idx: u32::MAX, limit: vertex_limit })?;
    if idx < 0 || (idx as u32) >= vertex_limit { return Err(QmshDecodeError::IndexOutOfBounds { idx: if idx < 0 { u32::MAX } else { idx as u32 }, limit: vertex_limit }); }
    Ok(idx as u32)
}

#[inline] fn read_byte(src: &[u8], pos: &mut usize) -> Result<u8, QmshDecodeError> { let b = *src.get(*pos).ok_or(QmshDecodeError::TruncatedStream)?; *pos += 1; Ok(b) }
#[inline] fn write_byte(b: u8, out: &mut [u8], pos: &mut usize) -> Result<(), QmshDecodeError> {
    if *pos >= out.len() { return Err(QmshDecodeError::OutputTooSmall { need: *pos + 1, got: out.len() }); }
    out[*pos] = b; *pos += 1; Ok(())
}

#[inline]
fn emit_tri(a: u32, b: u32, c: u32, vertex_limit: u32, index_mode: IndexMode, out: &mut [u8], emitted: &mut usize) -> Result<(), QmshDecodeError> {
    for idx in [a, b, c] { if idx >= vertex_limit { return Err(QmshDecodeError::IndexOutOfBounds { idx, limit: vertex_limit }); } }
    let stride = index_mode.bytes_per_triangle();
    let dst = (*emitted).checked_mul(stride).ok_or(QmshDecodeError::CountLimitExceeded)?;
    let dst_end = dst.checked_add(stride).ok_or(QmshDecodeError::CountLimitExceeded)?;
    if dst_end > out.len() { return Err(QmshDecodeError::OutputTooSmall { need: dst_end, got: out.len() }); }
    match index_mode {
        IndexMode::LocalU8PerMeshlet => { out[dst] = a as u8; out[dst + 1] = b as u8; out[dst + 2] = c as u8; }
        IndexMode::BlockU16 => {
            out[dst..dst + 2].copy_from_slice(&(a as u16).to_le_bytes());
            out[dst + 2..dst + 4].copy_from_slice(&(b as u16).to_le_bytes());
            out[dst + 4..dst + 6].copy_from_slice(&(c as u16).to_le_bytes());
        }
    }
    *emitted += 1;
    Ok(())
}

#[inline]
fn read_tri_from_raw(raw: &[u8], tri_idx: usize, index_mode: IndexMode) -> (u32, u32, u32) {
    let off = tri_idx * index_mode.bytes_per_triangle();
    match index_mode {
        IndexMode::LocalU8PerMeshlet => (u32::from(raw[off]), u32::from(raw[off + 1]), u32::from(raw[off + 2])),
        IndexMode::BlockU16 => (u32::from(u16::from_le_bytes([raw[off], raw[off + 1]])), u32::from(u16::from_le_bytes([raw[off + 2], raw[off + 3]])), u32::from(u16::from_le_bytes([raw[off + 4], raw[off + 5]]))),
    }
}

/// Encodes `triangle_count` triangles from raw index bytes into `out`.
/// Uses 1-byte fast-path `0x00..=0xEF`, compact `0xF0..=0xF4`, and lossless `0xF5` fallback.
/// Returns exact bytes written to `out`.
pub fn encode_triangles(
    raw_triangles: &[u8],
    triangle_count: u32,
    vertex_count: u32,
    index_mode: IndexMode,
    out: &mut [u8],
) -> Result<usize, QmshDecodeError> {
    let tcount = triangle_count as usize;
    let stride = index_mode.bytes_per_triangle();
    if tcount.checked_mul(stride) != Some(raw_triangles.len()) {
        return Err(QmshDecodeError::PayloadLengthMismatch);
    }
    let vlimit = match index_mode {
        IndexMode::LocalU8PerMeshlet => vertex_count.min(128),
        IndexMode::BlockU16 => vertex_count,
    };

    let mut state = TriCodecState::new();
    let mut pos = 0usize;
    let push_full = |st: &mut TriCodecState, a: u32, b: u32, c: u32| {
        st.push_edge(b, a); st.push_edge(c, b); st.push_edge(a, c);
        st.push_vert(a); st.push_vert(b); st.push_vert(c);
    };
    let push_new_c = |st: &mut TriCodecState, a: u32, b: u32, c: u32| {
        st.push_edge(c, b); st.push_edge(a, c); st.push_vert(c);
    };

    for t in 0..tcount {
        let (a, b, c) = read_tri_from_raw(raw_triangles, t, index_mode);
        for v in [a, b, c] {
            if v >= vlimit { return Err(QmshDecodeError::IndexOutOfBounds { idx: v, limit: vlimit }); }
        }
        if a == state.next && Some(b) == state.next.checked_add(1) && Some(c) == state.next.checked_add(2) {
            write_byte(0xF0, out, &mut pos)?;
            state.next = state.next.checked_add(3).ok_or(QmshDecodeError::CountLimitExceeded)?;
            push_full(&mut state, a, b, c);
        } else if let Some(hi) = state.find_edge((a, b), 15) {
            if c == state.next {
                write_byte((hi as u8) << 4, out, &mut pos)?;
                state.next = state.next.checked_add(1).ok_or(QmshDecodeError::CountLimitExceeded)?;
                push_new_c(&mut state, a, b, c);
            } else if let Some(vi) = state.find_vert(c).filter(|&i| i < 15) {
                write_byte(((hi as u8) << 4) | ((vi + 1) as u8), out, &mut pos)?;
                push_new_c(&mut state, a, b, c);
            } else if let (Some(va), Some(vb), Some(vc)) = (state.find_vert(a), state.find_vert(b), state.find_vert(c)) {
                write_byte(0xF4, out, &mut pos)?;
                write_byte((va as u8) | ((vb as u8) << 4), out, &mut pos)?;
                write_byte(vc as u8, out, &mut pos)?;
                push_full(&mut state, a, b, c);
            } else {
                write_byte(0xF1, out, &mut pos)?;
                write_byte(hi as u8, out, &mut pos)?;
                let u = encode_watermark_zigzag(&mut state, c)?;
                write_uvarint(u, out, &mut pos)?;
                push_new_c(&mut state, a, b, c);
            }
        } else if let (Some(va), Some(vb), Some(vc)) = (state.find_vert(a), state.find_vert(b), state.find_vert(c)) {
            write_byte(0xF4, out, &mut pos)?;
            write_byte((va as u8) | ((vb as u8) << 4), out, &mut pos)?;
            write_byte(vc as u8, out, &mut pos)?;
            push_full(&mut state, a, b, c);
        } else if let Some(hi) = state.find_edge((a, b), 16) {
            write_byte(0xF1, out, &mut pos)?;
            write_byte(hi as u8, out, &mut pos)?;
            let u = encode_watermark_zigzag(&mut state, c)?;
            write_uvarint(u, out, &mut pos)?;
            push_new_c(&mut state, a, b, c);
        } else if let (Some(va), Some(vb)) = (state.find_vert(a), state.find_vert(b)) {
            write_byte(0xF3, out, &mut pos)?;
            write_byte((va as u8) | ((vb as u8) << 4), out, &mut pos)?;
            let u = encode_watermark_zigzag(&mut state, c)?;
            write_uvarint(u, out, &mut pos)?;
            push_full(&mut state, a, b, c);
        } else if let Some(va) = state.find_vert(a) {
            write_byte(0xF2, out, &mut pos)?;
            write_byte(va as u8, out, &mut pos)?;
            let ub = encode_watermark_zigzag(&mut state, b)?;
            let uc = encode_watermark_zigzag(&mut state, c)?;
            write_uvarint(ub, out, &mut pos)?;
            write_uvarint(uc, out, &mut pos)?;
            push_full(&mut state, a, b, c);
        } else {
            write_byte(0xF5, out, &mut pos)?;
            let ua = encode_watermark_zigzag(&mut state, a)?;
            let ub = encode_watermark_zigzag(&mut state, b)?;
            let uc = encode_watermark_zigzag(&mut state, c)?;
            write_uvarint(ua, out, &mut pos)?;
            write_uvarint(ub, out, &mut pos)?;
            write_uvarint(uc, out, &mut pos)?;
            push_full(&mut state, a, b, c);
        }
        state.last_tri = (a, b, c);
    }

    Ok(pos)
}

/// Decodes `triangle_count` triangles from `src` into `out_triangles`.
/// Strictly rejects `0xF8..=0xFF`, 4-byte varints, truncated/trailing bytes, and OOB indices.
pub fn decode_triangles(
    src: &[u8],
    triangle_count: u32,
    vertex_count: u32,
    index_mode: IndexMode,
    out_triangles: &mut [u8],
) -> Result<usize, QmshDecodeError> {
    let tcount = triangle_count as usize;
    let out_needed = tcount
        .checked_mul(index_mode.bytes_per_triangle())
        .ok_or(QmshDecodeError::CountLimitExceeded)?;
    if out_triangles.len() < out_needed {
        return Err(QmshDecodeError::OutputTooSmall {
            need: out_needed,
            got: out_triangles.len(),
        });
    }
    let vlimit = match index_mode {
        IndexMode::LocalU8PerMeshlet => vertex_count.min(128),
        IndexMode::BlockU16 => vertex_count,
    };

    let mut state = TriCodecState::new();
    let mut pos = 0usize;
    let mut emitted = 0usize;
    let push_full = |st: &mut TriCodecState, a: u32, b: u32, c: u32| {
        st.push_edge(b, a); st.push_edge(c, b); st.push_edge(a, c);
        st.push_vert(a); st.push_vert(b); st.push_vert(c);
    };
    let push_new_c = |st: &mut TriCodecState, a: u32, b: u32, c: u32| {
        st.push_edge(c, b); st.push_edge(a, c); st.push_vert(c);
    };

    while emitted < tcount {
        let op = read_byte(src, &mut pos)?;
        match op {
            0x00..=0xEF => {
                let (a, b) = state.edge_fifo[(op >> 4) as usize];
                let lo = (op & 0x0F) as usize;
                let c = if lo == 0 {
                    let v = state.next;
                    if v >= vlimit { return Err(QmshDecodeError::IndexOutOfBounds { idx: v, limit: vlimit }); }
                    state.next = v.checked_add(1).ok_or(QmshDecodeError::CountLimitExceeded)?;
                    v
                } else { state.vert_fifo[lo - 1] };
                emit_tri(a, b, c, vlimit, index_mode, out_triangles, &mut emitted)?;
                push_new_c(&mut state, a, b, c);
                state.last_tri = (a, b, c);
            }
            0xF0 => {
                let a = state.next;
                let b = a.checked_add(1).ok_or(QmshDecodeError::CountLimitExceeded)?;
                let c = a.checked_add(2).ok_or(QmshDecodeError::CountLimitExceeded)?;
                state.next = a.checked_add(3).ok_or(QmshDecodeError::CountLimitExceeded)?;
                emit_tri(a, b, c, vlimit, index_mode, out_triangles, &mut emitted)?;
                push_full(&mut state, a, b, c);
                state.last_tri = (a, b, c);
            }
            0xF1 => {
                let e = read_byte(src, &mut pos)?;
                if (e & 0xF0) != 0 { return Err(QmshDecodeError::ReservedBitsNonZero); }
                let (a, b) = state.edge_fifo[e as usize];
                let u = read_uvarint(src, &mut pos)?;
                let c = decode_watermark_zigzag(&mut state, u, vlimit)?;
                emit_tri(a, b, c, vlimit, index_mode, out_triangles, &mut emitted)?;
                push_new_c(&mut state, a, b, c);
                state.last_tri = (a, b, c);
            }
            0xF2 | 0xF3 | 0xF4 | 0xF5 => {
                let (a, b, c) = match op {
                    0xF2 => {
                        let v = read_byte(src, &mut pos)?;
                        if (v & 0xF0) != 0 { return Err(QmshDecodeError::ReservedBitsNonZero); }
                        let ub = read_uvarint(src, &mut pos)?;
                        let uc = read_uvarint(src, &mut pos)?;
                        (state.vert_fifo[v as usize], decode_watermark_zigzag(&mut state, ub, vlimit)?, decode_watermark_zigzag(&mut state, uc, vlimit)?)
                    }
                    0xF3 => {
                        let b1 = read_byte(src, &mut pos)?;
                        let uc = read_uvarint(src, &mut pos)?;
                        (state.vert_fifo[(b1 & 0x0F) as usize], state.vert_fifo[(b1 >> 4) as usize], decode_watermark_zigzag(&mut state, uc, vlimit)?)
                    }
                    0xF4 => {
                        let b1 = read_byte(src, &mut pos)?;
                        let b2 = read_byte(src, &mut pos)?;
                        if (b2 & 0xF0) != 0 { return Err(QmshDecodeError::ReservedBitsNonZero); }
                        (state.vert_fifo[(b1 & 0x0F) as usize], state.vert_fifo[(b1 >> 4) as usize], state.vert_fifo[(b2 & 0x0F) as usize])
                    }
                    _ => {
                        let ua = read_uvarint(src, &mut pos)?;
                        let ub = read_uvarint(src, &mut pos)?;
                        let uc = read_uvarint(src, &mut pos)?;
                        (decode_watermark_zigzag(&mut state, ua, vlimit)?, decode_watermark_zigzag(&mut state, ub, vlimit)?, decode_watermark_zigzag(&mut state, uc, vlimit)?)
                    }
                };
                emit_tri(a, b, c, vlimit, index_mode, out_triangles, &mut emitted)?;
                push_full(&mut state, a, b, c);
                state.last_tri = (a, b, c);
            }
            0xF6 => state.reset_meshlet(),
            0xF7 => {
                let count = read_byte(src, &mut pos)? as usize;
                if count == 0 || count > 64 || count > tcount.saturating_sub(emitted) { return Err(QmshDecodeError::PayloadLengthMismatch); }
                let mask_bytes = count.div_ceil(8);
                let mut mask = [0u8; 8];
                for mb in mask.iter_mut().take(mask_bytes) { *mb = read_byte(src, &mut pos)?; }
                if (count & 7) != 0 && (mask[mask_bytes - 1] >> (count & 7)) != 0 { return Err(QmshDecodeError::ReservedBitsNonZero); }
                for k in 0..count {
                    let flip = (mask[k >> 3] >> (k & 7)) & 1;
                    let (a, b) = if flip == 0 { (state.last_tri.0, state.last_tri.2) } else { (state.last_tri.2, state.last_tri.1) };
                    let uc = read_uvarint(src, &mut pos)?;
                    let c = decode_watermark_zigzag(&mut state, uc, vlimit)?;
                    emit_tri(a, b, c, vlimit, index_mode, out_triangles, &mut emitted)?;
                    push_new_c(&mut state, a, b, c);
                    state.last_tri = (a, b, c);
                }
            }
            reserved @ 0xF8..=0xFF => return Err(QmshDecodeError::UnsupportedOpcode(reserved)),
        }
    }

    if pos != src.len() {
        return Err(QmshDecodeError::TrailingBytes);
    }
    Ok(pos)
}
