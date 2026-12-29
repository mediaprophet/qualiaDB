// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Multi-Format DEM Ingestion & Chunking (GeoTIFF/BigTIFF/COG, HTJ2K Wavelet, Terrain-RGB, Terrarium).

use super::frame::GeodeticFrame;
use super::hilbert::xy_to_hilbert;
use super::jp2_wavelet::{decode_htj2k_strata_chunk, encode_htj2k_strata_chunk, WaveletMode};
use qualia_core_db::q42::m64_matter::{
    M64ChunkDirectoryEntry, M64Header, M64StrataColumnRecord, M64_MAGIC, M64_MODE_STRATA,
};

pub const CHUNK_GRID_SIZE: usize = 64;
pub const CHUNK_CELL_COUNT: usize = CHUNK_GRID_SIZE * CHUNK_GRID_SIZE;

#[inline]
pub fn decode_terrain_rgb_mm(r: u8, g: u8, b: u8) -> i32 {
    ((-10000.0 + (((r as u32) << 16) | ((g as u32) << 8) | (b as u32)) as f64 * 0.1) * 1000.0).round() as i32
}

#[inline]
pub fn encode_terrain_rgb(elevation_mm: i32) -> [u8; 3] {
    let raw = ((((elevation_mm as f64) / 1000.0 + 10000.0) * 10.0).round().max(0.0) as u32) & 0x00FF_FFFF;
    [((raw >> 16) & 0xFF) as u8, ((raw >> 8) & 0xFF) as u8, (raw & 0xFF) as u8]
}

#[inline]
pub fn decode_terrarium_mm(r: u8, g: u8, b: u8) -> i32 {
    (((r as f64) * 256.0 + (g as f64) + (b as f64) / 256.0 - 32768.0) * 1000.0).round() as i32
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompressionCodec {
    #[default] UncompressedMmap = 0, Lz4 = 1, BaoTree = 2, Htj2kWavelet = 3,
    TerrainRgbPng = 4, TerrariumPng = 5, Av1IntraDrape = 6,
}

pub struct ElevationRaster<'a> {
    pub width: usize,
    pub height: usize,
    pub cell_size_mm: u32,
    pub elevations_mm: &'a [i32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngestionError {
    DimensionMismatch, BufferTooSmall, InvalidChunkCount,
    UnsupportedCompression(CompressionCodec), SizeOverflow, UnsupportedEndian, CodecError,
}

pub fn compile_raster_to_m64(r: &ElevationRaster, f: &GeodeticFrame, e: u16, out: &mut [u8]) -> Result<usize, IngestionError> {
    compile_raster_to_m64_with_codec(r, f, e, CompressionCodec::UncompressedMmap, out)
}

pub fn compile_raster_to_m64_with_codec(
    raster: &ElevationRaster, frame: &GeodeticFrame, lut_bank_epoch: u16, codec: CompressionCodec, out: &mut [u8],
) -> Result<usize, IngestionError> {
    match codec {
        CompressionCodec::UncompressedMmap => compile_raw_m64(raster, frame, lut_bank_epoch, out),
        CompressionCodec::Htj2kWavelet => compile_htj2k_m64(raster, frame, lut_bank_epoch, WaveletMode::Reversible53, 1.0, out),
        other => Err(IngestionError::UnsupportedCompression(other)),
    }
}

pub fn compile_raster_to_m64_htj2k_lossy(
    raster: &ElevationRaster, frame: &GeodeticFrame, lut_bank_epoch: u16, quant_step_mm: f64, out: &mut [u8],
) -> Result<usize, IngestionError> {
    compile_htj2k_m64(raster, frame, lut_bank_epoch, WaveletMode::Irreversible97, quant_step_mm, out)
}

pub fn decode_m64_htj2k_chunk(chunk_payload: &[u8]) -> Result<(usize, usize, Vec<i32>), IngestionError> {
    decode_htj2k_strata_chunk(chunk_payload).map_err(|_| IngestionError::CodecError)
}

fn write_m64_header(out: &mut [u8], frame: &GeodeticFrame, total_chunks: usize, total_len: usize) {
    let hdr_sz = core::mem::size_of::<M64Header>();
    let mut header = M64Header {
        magic: M64_MAGIC, version: 1, header_size: hdr_sz as u64, total_file_size: total_len as u64,
        spatial_origin: [frame.origin_lat_deg as f32, frame.origin_lon_deg as f32],
        elevation_datum: [frame.origin_elevation_mm as f32 / 1000.0, 1.0],
        chunk_table_offset: hdr_sz as u64, chunk_count: total_chunks as u64, header_crc32c: 0, container_flags: 0,
    };
    header.update_crc();
    out[..hdr_sz].copy_from_slice(bytemuck::bytes_of(&header));
}

fn write_dir_entry(out: &mut [u8], idx: usize, cx: u32, cy: u32, off: usize, len: usize, frame: &GeodeticFrame, epoch: u16, codec: CompressionCodec) {
    let h = xy_to_hilbert(cx, cy, 16);
    let mut entry = M64ChunkDirectoryEntry {
        chunk_uuid: [0; 16], spatial_hilbert_index: h, byte_offset: off as u64, byte_length: len as u32,
        record_count: CHUNK_CELL_COUNT as u32, srid_geodetic_code: frame.srid, lut_bank_epoch_id: epoch,
        chunk_record_mode: M64_MODE_STRATA, compression_flags: codec as u8, bao_root_hash_prefix: [0; 12], entry_crc32c: 0,
    };
    entry.chunk_uuid[..8].copy_from_slice(&h.to_le_bytes());
    entry.chunk_uuid[8..16].copy_from_slice(&h.to_le_bytes());
    entry.update_crc();
    let dest = core::mem::size_of::<M64Header>() + idx * core::mem::size_of::<M64ChunkDirectoryEntry>();
    out[dest..dest + core::mem::size_of::<M64ChunkDirectoryEntry>()].copy_from_slice(bytemuck::bytes_of(&entry));
}

fn compile_raw_m64(raster: &ElevationRaster, frame: &GeodeticFrame, epoch: u16, out: &mut [u8]) -> Result<usize, IngestionError> {
    if !cfg!(target_endian = "little") { return Err(IngestionError::UnsupportedEndian); }
    if raster.width == 0 || raster.height == 0 || raster.width.checked_mul(raster.height) != Some(raster.elevations_mm.len()) { return Err(IngestionError::DimensionMismatch); }
    let (cx_n, cy_n) = (raster.width.div_ceil(CHUNK_GRID_SIZE), raster.height.div_ceil(CHUNK_GRID_SIZE));
    let total = cx_n.checked_mul(cy_n).ok_or(IngestionError::SizeOverflow)?;
    let (hdr_sz, dir_sz, rec_sz) = (core::mem::size_of::<M64Header>(), core::mem::size_of::<M64ChunkDirectoryEntry>(), core::mem::size_of::<M64StrataColumnRecord>());
    let chunk_sz = CHUNK_CELL_COUNT * rec_sz;
    let req = total.checked_mul(dir_sz + chunk_sz).and_then(|s| hdr_sz.checked_add(s)).ok_or(IngestionError::SizeOverflow)?;
    if out.len() < req { return Err(IngestionError::BufferTooSmall); }
    write_m64_header(out, frame, total, req);
    let mut pay_off = hdr_sz + total * dir_sz;
    for cy in 0..cy_n {
        for cx in 0..cx_n {
            write_dir_entry(out, cy * cx_n + cx, cx as u32, cy as u32, pay_off, chunk_sz, frame, epoch, CompressionCodec::UncompressedMmap);
            for ly in 0..CHUNK_GRID_SIZE {
                for lx in 0..CHUNK_GRID_SIZE {
                    let rx = (cx * CHUNK_GRID_SIZE + lx).min(raster.width - 1);
                    let ry = (cy * CHUNK_GRID_SIZE + ly).min(raster.height - 1);
                    let mut rec = M64StrataColumnRecord::default();
                    rec.surface_elevation_mm = raster.elevations_mm[ry * raster.width + rx];
                    rec.update_crc();
                    let d = pay_off + (ly * CHUNK_GRID_SIZE + lx) * rec_sz;
                    out[d..d + rec_sz].copy_from_slice(bytemuck::bytes_of(&rec));
                }
            }
            pay_off += chunk_sz;
        }
    }
    Ok(req)
}

fn compile_htj2k_m64(raster: &ElevationRaster, frame: &GeodeticFrame, epoch: u16, mode: WaveletMode, q_mm: f64, out: &mut [u8]) -> Result<usize, IngestionError> {
    if !cfg!(target_endian = "little") { return Err(IngestionError::UnsupportedEndian); }
    if raster.width == 0 || raster.height == 0 || raster.width.checked_mul(raster.height) != Some(raster.elevations_mm.len()) { return Err(IngestionError::DimensionMismatch); }
    let (cx_n, cy_n) = (raster.width.div_ceil(CHUNK_GRID_SIZE), raster.height.div_ceil(CHUNK_GRID_SIZE));
    let total = cx_n.checked_mul(cy_n).ok_or(IngestionError::SizeOverflow)?;
    let (hdr_sz, dir_sz) = (core::mem::size_of::<M64Header>(), core::mem::size_of::<M64ChunkDirectoryEntry>());
    let mut pay_off = hdr_sz.checked_add(total.checked_mul(dir_sz).ok_or(IngestionError::SizeOverflow)?).ok_or(IngestionError::SizeOverflow)?;
    if out.len() < pay_off { return Err(IngestionError::BufferTooSmall); }
    let mut tile = vec![0i32; CHUNK_CELL_COUNT];
    for cy in 0..cy_n {
        for cx in 0..cx_n {
            for ly in 0..CHUNK_GRID_SIZE {
                for lx in 0..CHUNK_GRID_SIZE {
                    tile[ly * CHUNK_GRID_SIZE + lx] = raster.elevations_mm[(cy * CHUNK_GRID_SIZE + ly).min(raster.height - 1) * raster.width + (cx * CHUNK_GRID_SIZE + lx).min(raster.width - 1)];
                }
            }
            let enc = encode_htj2k_strata_chunk(&tile, CHUNK_GRID_SIZE, CHUNK_GRID_SIZE, mode, 3, q_mm).map_err(|_| IngestionError::CodecError)?;
            let end = pay_off.checked_add(enc.len()).ok_or(IngestionError::SizeOverflow)?;
            if end > out.len() { return Err(IngestionError::BufferTooSmall); }
            out[pay_off..end].copy_from_slice(&enc);
            write_dir_entry(out, cy * cx_n + cx, cx as u32, cy as u32, pay_off, enc.len(), frame, epoch, CompressionCodec::Htj2kWavelet);
            pay_off = end;
        }
    }
    write_m64_header(out, frame, total, pay_off);
    Ok(pay_off)
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CogIfdHeader {
    pub little_endian: bool, pub is_bigtiff: bool, pub image_width: u32, pub image_height: u32,
    pub bits_per_sample: u16, pub sample_format: u16, pub compression: u16, pub predictor: u16,
    pub samples_per_pixel: u16, pub tile_width: u32, pub tile_height: u32,
    pub first_strip_or_tile_offset: u32, pub first_strip_or_tile_byte_count: u32,
    pub pixel_scale_xyz: [u64; 3], pub tiepoint_model_xyz: [u64; 3],
}

impl CogIfdHeader {
    #[inline]
    pub fn pixel_scale_f64(&self) -> [f64; 3] { self.pixel_scale_xyz.map(f64::from_bits) }
    #[inline]
    pub fn tiepoint_model_f64(&self) -> [f64; 3] { self.tiepoint_model_xyz.map(f64::from_bits) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CogExtractError {
    UnsupportedCompression(u16),
    UnsupportedPredictor(u16),
    UnsupportedSampleFormat { bits_per_sample: u16, sample_format: u16 },
    TruncatedPayload,
    OffsetOverflow,
}

#[inline] fn r_u16(b: &[u8], o: usize, le: bool) -> Option<u16> { let s = b.get(o..o + 2)?; Some(if le { u16::from_le_bytes([s[0], s[1]]) } else { u16::from_be_bytes([s[0], s[1]]) }) }
#[inline] fn r_u32(b: &[u8], o: usize, le: bool) -> Option<u32> { let s = b.get(o..o + 4)?; Some(if le { u32::from_le_bytes([s[0], s[1], s[2], s[3]]) } else { u32::from_be_bytes([s[0], s[1], s[2], s[3]]) }) }
#[inline] fn r_u64(b: &[u8], o: usize, le: bool) -> Option<u64> { let a: [u8; 8] = b.get(o..o + 8)?.try_into().ok()?; Some(if le { u64::from_le_bytes(a) } else { u64::from_be_bytes(a) }) }
#[inline] fn r_f64(b: &[u8], o: usize, le: bool) -> Option<f64> { let a: [u8; 8] = b.get(o..o + 8)?.try_into().ok()?; Some(if le { f64::from_le_bytes(a) } else { f64::from_be_bytes(a) }) }

pub fn parse_cog_ifd_header_zero_heap(bytes: &[u8]) -> Option<CogIfdHeader> {
    if bytes.len() < 8 { return None; }
    let le = match &bytes[0..2] { b"II" => true, b"MM" => false, _ => return None };
    let (is_bigtiff, ifd_off) = match r_u16(bytes, 2, le)? {
        42 => (false, r_u32(bytes, 4, le)? as usize),
        43 if bytes.len() >= 16 && r_u16(bytes, 4, le)? == 8 && r_u16(bytes, 6, le)? == 0 => (true, usize::try_from(r_u64(bytes, 8, le)?).ok()?),
        _ => return None,
    };
    let (n, start, esz) = if is_bigtiff { (usize::try_from(r_u64(bytes, ifd_off, le)?).ok()?, ifd_off.checked_add(8)?, 20) } else { (r_u16(bytes, ifd_off, le)? as usize, ifd_off.checked_add(2)?, 12) };
    if n == 0 || n > 4096 || start.checked_add(n.checked_mul(esz)?)? > bytes.len() { return None; }
    let (mut w, mut h, mut bps, mut sf, mut comp, mut pred, mut spp, mut tw, mut th) = (0, 0, 32, 1, 1, 1, 1, 0, 0);
    let (mut to, mut tc, mut so, mut sc, mut scale, mut tie) = (None, None, None, None, [0u64; 3], [0u64; 3]);
    for i in 0..n {
        let eo = start + i * esz;
        let (tag, ft) = (r_u16(bytes, eo, le)?, r_u16(bytes, eo + 2, le)?);
        let (cnt, vo) = if is_bigtiff { (r_u64(bytes, eo + 4, le)?, eo + 12) } else { (u64::from(r_u32(bytes, eo + 4, le)?), eo + 8) };
        let raw_val = if is_bigtiff { r_u64(bytes, vo, le)? } else { u64::from(r_u32(bytes, vo, le)?) };
        let scalar = || match ft { 3 => Some(u32::from(r_u16(bytes, vo, le)?)), 4 => r_u32(bytes, vo, le), _ => Some(raw_val as u32) };
        match tag {
            256 => w = scalar()?, 257 => h = scalar()?,
            258 => bps = if cnt == 1 { r_u16(bytes, vo, le)? } else { r_u16(bytes, usize::try_from(raw_val).ok()?, le)? },
            259 => comp = r_u16(bytes, vo, le)?, 273 => so = Some((cnt, raw_val, ft)), 277 => spp = r_u16(bytes, vo, le)?,
            279 => sc = Some((cnt, raw_val, ft)), 317 => pred = r_u16(bytes, vo, le)?,
            322 => tw = scalar()?, 323 => th = scalar()?, 324 => to = Some((cnt, raw_val, ft)), 325 => tc = Some((cnt, raw_val, ft)),
            339 => sf = if cnt == 1 { r_u16(bytes, vo, le)? } else { r_u16(bytes, usize::try_from(raw_val).ok()?, le)? },
            33550 if ft == 12 && cnt >= 3 => {
                let p = usize::try_from(raw_val).ok()?;
                let (p1, p2) = (p.checked_add(8)?, p.checked_add(16)?);
                if let (Some(a), Some(b), Some(c)) = (r_f64(bytes, p, le), r_f64(bytes, p1, le), r_f64(bytes, p2, le)) { scale = [a.to_bits(), b.to_bits(), c.to_bits()]; }
            }
            33922 if ft == 12 && cnt >= 6 => {
                let p = usize::try_from(raw_val).ok()?;
                let (p3, p4, p5) = (p.checked_add(24)?, p.checked_add(32)?, p.checked_add(40)?);
                if let (Some(a), Some(b), Some(c)) = (r_f64(bytes, p3, le), r_f64(bytes, p4, le), r_f64(bytes, p5, le)) { tie = [a.to_bits(), b.to_bits(), c.to_bits()]; }
            }
            _ => {}
        }
    }
    let res = |it: Option<(u64, u64, u16)>| match it {
        Some((1, r, 3)) => (r & 0xFFFF) as u32, Some((1, r, _)) => r as u32,
        Some((_, r, 3)) => usize::try_from(r).ok().and_then(|p| r_u16(bytes, p, le)).unwrap_or(0) as u32,
        Some((_, r, 16)) => usize::try_from(r).ok().and_then(|p| r_u64(bytes, p, le)).unwrap_or(0) as u32,
        Some((_, r, _)) => usize::try_from(r).ok().and_then(|p| r_u32(bytes, p, le)).unwrap_or(0), None => 0,
    };
    let (fo, fc) = if to.is_some() { (res(to), res(tc)) } else { (res(so), res(sc)) };
    Some(CogIfdHeader { little_endian: le, is_bigtiff, image_width: w, image_height: h, bits_per_sample: bps, sample_format: sf, compression: comp, predictor: pred, samples_per_pixel: spp, tile_width: if tw == 0 { w } else { tw }, tile_height: if th == 0 { h } else { th }, first_strip_or_tile_offset: fo, first_strip_or_tile_byte_count: fc, pixel_scale_xyz: scale, tiepoint_model_xyz: tie })
}

pub fn extract_cog_f32_window_zero_heap(bytes: &[u8], h: &CogIfdHeader, out: &mut [f32]) -> Result<usize, CogExtractError> {
    if h.compression != 1 { return Err(CogExtractError::UnsupportedCompression(h.compression)); }
    if h.predictor != 1 { return Err(CogExtractError::UnsupportedPredictor(h.predictor)); }
    let start = h.first_strip_or_tile_offset as usize;
    let end = start.checked_add(h.first_strip_or_tile_byte_count as usize).ok_or(CogExtractError::OffsetOverflow)?;
    let p = bytes.get(start..end).ok_or(CogExtractError::TruncatedPayload)?;
    let le = h.little_endian;
    match (h.bits_per_sample, h.sample_format) {
        (32, 3) => { let n = out.len().min(p.len() / 4); for i in 0..n { let s: [u8; 4] = p[i * 4..i * 4 + 4].try_into().unwrap(); out[i] = if le { f32::from_le_bytes(s) } else { f32::from_be_bytes(s) }; } Ok(n) }
        (16, 2) => { let n = out.len().min(p.len() / 2); for i in 0..n { let s = [p[i * 2], p[i * 2 + 1]]; out[i] = (if le { i16::from_le_bytes(s) } else { i16::from_be_bytes(s) }) as f32; } Ok(n) }
        (16, 1) => { let n = out.len().min(p.len() / 2); for i in 0..n { let s = [p[i * 2], p[i * 2 + 1]]; out[i] = (if le { u16::from_le_bytes(s) } else { u16::from_be_bytes(s) }) as f32; } Ok(n) }
        (32, 1) | (32, 2) => { let n = out.len().min(p.len() / 4); for i in 0..n { let s: [u8; 4] = p[i * 4..i * 4 + 4].try_into().unwrap(); out[i] = (if le { i32::from_le_bytes(s) } else { i32::from_be_bytes(s) }) as f32; } Ok(n) }
        (bits_per_sample, sample_format) => Err(CogExtractError::UnsupportedSampleFormat { bits_per_sample, sample_format }),
    }
}

pub fn compute_canopy_height_model_zero_heap(dsm: &[f32], dem: &[f32], out: &mut [f32]) -> usize {
    let n = dsm.len().min(dem.len()).min(out.len());
    for i in 0..n { out[i] = if dsm[i].is_finite() && dem[i].is_finite() { (dsm[i] - dem[i]).max(0.0) } else { 0.0 }; }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn m64_htj2k_wavelet_codec_roundtrips_bit_exact() {
        let elev: Vec<i32> = (0..64).flat_map(|y| (0..64).map(move |x| 510_000 + x * 40 + y * 65)).collect();
        let raster = ElevationRaster { width: 64, height: 64, cell_size_mm: 30_000, elevations_mm: &elev };
        let mut out = vec![0u8; 131_072];
        let written = compile_raster_to_m64_with_codec(&raster, &GeodeticFrame::default(), 1, CompressionCodec::Htj2kWavelet, &mut out).unwrap();
        let dir_off = core::mem::size_of::<M64Header>();
        let entry: M64ChunkDirectoryEntry = bytemuck::pod_read_unaligned(&out[dir_off..dir_off + 64]);
        assert_eq!(entry.compression_flags, CompressionCodec::Htj2kWavelet as u8);
        let (_, _, dec) = decode_m64_htj2k_chunk(&out[entry.byte_offset as usize..entry.byte_offset as usize + entry.byte_length as usize]).unwrap();
        assert_eq!(dec, elev);
        assert!(written < 64 + 64 + 4096 * 64);
    }
    #[test]
    fn m64_unimplemented_codecs_fail_without_mutating_output() {
        let raster = ElevationRaster { width: 1, height: 1, cell_size_mm: 1000, elevations_mm: &[1000] };
        for codec in [CompressionCodec::Lz4, CompressionCodec::BaoTree, CompressionCodec::TerrainRgbPng, CompressionCodec::TerrariumPng, CompressionCodec::Av1IntraDrape] {
            let mut output = [0xa5; 512];
            assert_eq!(compile_raster_to_m64_with_codec(&raster, &GeodeticFrame::default(), 1, codec, &mut output), Err(IngestionError::UnsupportedCompression(codec)));
            assert_eq!(output, [0xa5; 512]);
        }
    }
    #[test]
    fn m64_raw_codec_preserves_version_layout_and_checked_sdk_readability() {
        use qualia_core_db::q42::m64_matter::{M64PayloadInterval, M64ReadLimits, M64Reader};
        let raster = ElevationRaster { width: 1, height: 1, cell_size_mm: 30_000, elevations_mm: &[500_000] };
        let mut output = vec![0; 64 + 64 + 4096 * 64];
        let written = compile_raster_to_m64(&raster, &GeodeticFrame::default(), 1, &mut output).unwrap();
        let reader = M64Reader::parse(&output[..written], M64ReadLimits { max_file_bytes: output.len(), max_chunks: 1, max_records: 4096 }, &mut [M64PayloadInterval::default(); 1]).unwrap();
        assert_eq!(reader.header().version, 1); assert_eq!(reader.verification().record_crc_checked, 4096);
    }
    #[test]
    fn cog_header_preserves_f64_mga_precision_and_extract_fails_closed() {
        let mut tif = vec![0u8; 256];
        tif[..4].copy_from_slice(b"II\x2a\x00");
        tif[4..8].copy_from_slice(&8u32.to_le_bytes());
        tif[8..10].copy_from_slice(&10u16.to_le_bytes());
        let mut put = |i: usize, tag: u16, ft: u16, cnt: u32, val: u32| {
            let p = 10 + i * 12;
            tif[p..p + 2].copy_from_slice(&tag.to_le_bytes());
            tif[p + 2..p + 4].copy_from_slice(&ft.to_le_bytes());
            tif[p + 4..p + 8].copy_from_slice(&cnt.to_le_bytes());
            tif[p + 8..p + 12].copy_from_slice(&val.to_le_bytes());
        };
        put(0, 256, 4, 1, 2);
        put(1, 257, 4, 1, 1);
        put(2, 258, 3, 1, 32);
        put(3, 259, 3, 1, 1);
        put(4, 273, 4, 1, 240);
        put(5, 279, 4, 1, 8);
        put(6, 317, 3, 1, 1);
        put(7, 339, 3, 1, 3);
        put(8, 33550, 12, 3, 140);
        put(9, 33922, 12, 6, 168);
        let scale = [0.5_f64, 0.25_f64, 0.0_f64];
        for (i, v) in scale.iter().enumerate() { tif[140 + i * 8..148 + i * 8].copy_from_slice(&v.to_le_bytes()); }
        let tie = [0.0_f64, 0.0, 0.0, 612_345.6789, 6_075_123.4567, 350.125];
        for (i, v) in tie.iter().enumerate() { tif[168 + i * 8..176 + i * 8].copy_from_slice(&v.to_le_bytes()); }
        tif[240..244].copy_from_slice(&123.5_f32.to_le_bytes());
        tif[244..248].copy_from_slice(&456.25_f32.to_le_bytes());

        let h = parse_cog_ifd_header_zero_heap(&tif).unwrap();
        assert_eq!(h.pixel_scale_f64(), [0.5, 0.25, 0.0]);
        let tm = h.tiepoint_model_f64();
        assert!((tm[0] - 612_345.6789).abs() < 1e-9);
        assert!((tm[1] - 6_075_123.4567).abs() < 1e-9);
        assert_eq!(tm[1].to_bits(), 6_075_123.4567_f64.to_bits());
        assert_eq!(tm[2], 350.125);

        let mut out = [0.0_f32; 2];
        assert_eq!(extract_cog_f32_window_zero_heap(&tif, &h, &mut out), Ok(2));
        assert_eq!(out, [123.5, 456.25]);

        let mut bad_comp = h; bad_comp.compression = 8;
        assert_eq!(extract_cog_f32_window_zero_heap(&tif, &bad_comp, &mut out), Err(CogExtractError::UnsupportedCompression(8)));
        let mut bad_pred = h; bad_pred.predictor = 2;
        assert_eq!(extract_cog_f32_window_zero_heap(&tif, &bad_pred, &mut out), Err(CogExtractError::UnsupportedPredictor(2)));
        let mut bad_fmt = h; bad_fmt.bits_per_sample = 8; bad_fmt.sample_format = 1;
        assert_eq!(extract_cog_f32_window_zero_heap(&tif, &bad_fmt, &mut out), Err(CogExtractError::UnsupportedSampleFormat { bits_per_sample: 8, sample_format: 1 }));
        let mut trunc = h; trunc.first_strip_or_tile_offset = 252;
        assert_eq!(extract_cog_f32_window_zero_heap(&tif, &trunc, &mut out), Err(CogExtractError::TruncatedPayload));
    }
}
