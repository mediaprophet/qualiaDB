// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) RustGIS contributors (adapted under MIT License)
//! Cloud-Optimized GeoTIFF (`COG` / BigTIFF) IFD header & HTTP Range byte-window planner,
//! OGC WCS 2.0, OGC WMS 1.3.0, OGC WMTS 1.0, and Slippy / TMS Tile Pyramid Math.

const MAX_IFD_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RasterServiceError {
    InvalidTiffMagic, TruncatedIfd, MissingTag(u16), IfdCycle, TileOutOfBounds,
    ByteBudgetExceeded { requested: usize, budget: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CogIfdLayout {
    pub is_bigtiff: bool, pub width: u32, pub height: u32, pub tile_width: u32, pub tile_height: u32,
    pub bits_per_sample: u16, pub samples_per_pixel: u16, pub sample_format: u16,
    pub compression: u16, pub predictor: u16, pub raster_type: u16, pub epsg_code: u32,
    pub pixel_scale: [f64; 3], pub tiepoint_model: [f64; 3],
    pub has_model_transformation: bool, pub model_transformation: [f64; 16],
    pub has_nodata: bool, pub gdal_nodata: f64,
    pub geo_double_params_ptr: u64, pub geo_ascii_params_ptr: u64,
    pub tile_offsets_ptr: u32, pub tile_byte_counts_ptr: u32,
    pub tile_count: usize, pub next_ifd_offset: u64, pub overview_count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpByteRange { pub tile_col: u32, pub tile_row: u32, pub start_byte: u64, pub end_byte_inclusive: u64 }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Endianness { Little, Big }

impl Endianness {
    #[inline] fn u16(self, b: &[u8], o: usize) -> Option<u16> { let s = b.get(o..o.checked_add(2)?)?; Some(match self { Self::Little => u16::from_le_bytes([s[0], s[1]]), Self::Big => u16::from_be_bytes([s[0], s[1]]) }) }
    #[inline] fn u32(self, b: &[u8], o: usize) -> Option<u32> { let s = b.get(o..o.checked_add(4)?)?; Some(match self { Self::Little => u32::from_le_bytes([s[0], s[1], s[2], s[3]]), Self::Big => u32::from_be_bytes([s[0], s[1], s[2], s[3]]) }) }
    #[inline] fn u64(self, b: &[u8], o: usize) -> Option<u64> { let a: [u8; 8] = b.get(o..o.checked_add(8)?)?.try_into().ok()?; Some(match self { Self::Little => u64::from_le_bytes(a), Self::Big => u64::from_be_bytes(a) }) }
    #[inline] fn f64(self, b: &[u8], o: usize) -> Option<f64> { let a: [u8; 8] = b.get(o..o.checked_add(8)?)?.try_into().ok()?; Some(match self { Self::Little => f64::from_le_bytes(a), Self::Big => f64::from_be_bytes(a) }) }
}

fn parse_ascii_f64(bytes: &[u8]) -> Option<f64> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    core::str::from_utf8(&bytes[..end]).ok().and_then(|s| s.trim().parse::<f64>().ok())
}

fn count_overviews_cycle_safe(buf: &[u8], e: Endianness, big: bool, first: u64, mut next: u64) -> Result<u8, RasterServiceError> {
    let (mut vis, mut vlen, mut count) = ([0u64; MAX_IFD_DEPTH], 1usize, 0u8);
    vis[0] = first;
    while next != 0 {
        if vis[..vlen].contains(&next) { return Err(RasterServiceError::IfdCycle); }
        if vlen >= MAX_IFD_DEPTH { break; }
        let off = usize::try_from(next).map_err(|_| RasterServiceError::TruncatedIfd)?;
        let (n, es, esz, nsz) = if big { (usize::try_from(e.u64(buf, off).ok_or(RasterServiceError::TruncatedIfd)?).map_err(|_| RasterServiceError::TruncatedIfd)?, off + 8, 20, 8) } else { (e.u16(buf, off).ok_or(RasterServiceError::TruncatedIfd)? as usize, off + 2, 12, 4) };
        let np = es.checked_add(n.checked_mul(esz).ok_or(RasterServiceError::TruncatedIfd)?).ok_or(RasterServiceError::TruncatedIfd)?;
        if np.checked_add(nsz).is_none_or(|x| x > buf.len()) { break; }
        vis[vlen] = next; vlen += 1; count = count.saturating_add(1);
        next = if big { e.u64(buf, np).unwrap_or(0) } else { e.u32(buf, np).unwrap_or(0) as u64 };
    }
    Ok(count)
}

/// Parse Classic TIFF (`42`) or BigTIFF (`43`) LE/BE header and IFD0 tags (including GeoTIFF 1.1).
pub fn parse_cog_ifd(buf: &[u8]) -> Result<CogIfdLayout, RasterServiceError> {
    if buf.len() < 8 { return Err(RasterServiceError::TruncatedIfd); }
    let endian = match &buf[0..2] { b"II" => Endianness::Little, b"MM" => Endianness::Big, _ => return Err(RasterServiceError::InvalidTiffMagic) };
    let (is_bigtiff, ifd_u64) = match endian.u16(buf, 2).ok_or(RasterServiceError::InvalidTiffMagic)? {
        42 => (false, endian.u32(buf, 4).ok_or(RasterServiceError::TruncatedIfd)? as u64),
        43 if buf.len() >= 16 && endian.u16(buf, 4) == Some(8) && endian.u16(buf, 6) == Some(0) => (true, endian.u64(buf, 8).ok_or(RasterServiceError::TruncatedIfd)?),
        _ => return Err(RasterServiceError::InvalidTiffMagic),
    };
    let ifd_off = usize::try_from(ifd_u64).map_err(|_| RasterServiceError::TruncatedIfd)?;
    let (n, es, esz, nlen) = if is_bigtiff {
        (usize::try_from(endian.u64(buf, ifd_off).ok_or(RasterServiceError::TruncatedIfd)?).map_err(|_| RasterServiceError::TruncatedIfd)?, ifd_off.checked_add(8).ok_or(RasterServiceError::TruncatedIfd)?, 20usize, 8usize)
    } else {
        (endian.u16(buf, ifd_off).ok_or(RasterServiceError::TruncatedIfd)? as usize, ifd_off.checked_add(2).ok_or(RasterServiceError::TruncatedIfd)?, 12usize, 4usize)
    };
    let next_ptr = es.checked_add(n.checked_mul(esz).ok_or(RasterServiceError::TruncatedIfd)?).ok_or(RasterServiceError::TruncatedIfd)?;
    if next_ptr.checked_add(nlen).is_none_or(|x| x > buf.len()) { return Err(RasterServiceError::TruncatedIfd); }

    let (mut w, mut h, mut bps, mut spp, mut sf, mut comp, mut pred, mut rtype) = (None, None, 8u16, 1u16, 1u16, 1u16, 1u16, 1u16);
    let (mut tw, mut th, mut to_p, mut tc_p, mut epsg) = (None, None, None, None, 0u32);
    let (mut scale, mut tie, mut has_mt, mut mt) = ([1.0, 1.0, 0.0], [0.0, 0.0, 0.0], false, [0.0f64; 16]);
    let (mut has_nd, mut nd, mut dbl_p, mut asc_p) = (false, f64::NAN, 0u64, 0u64);
    let icap = if is_bigtiff { 8usize } else { 4usize };

    for i in 0..n {
        let off = es + i * esz;
        let (tag, typ) = (endian.u16(buf, off).unwrap(), endian.u16(buf, off + 2).unwrap());
        let (cnt, vo) = if is_bigtiff { (endian.u64(buf, off + 4).unwrap(), off + 12) } else { (endian.u32(buf, off + 4).unwrap() as u64, off + 8) };
        let ptr = if is_bigtiff { endian.u64(buf, vo).unwrap_or(0) } else { endian.u32(buf, vo).unwrap_or(0) as u64 };
        let val = match typ { 3 => endian.u16(buf, vo).unwrap_or(0) as u32, 4 => endian.u32(buf, vo).unwrap_or(0), 16 => endian.u64(buf, vo).unwrap_or(0) as u32, _ => ptr as u32 };
        match tag {
            256 => w = Some(val), 257 => h = Some(val),
            258 => bps = if cnt == 1 { val as u16 } else { endian.u16(buf, ptr as usize).unwrap_or(8) },
            259 => comp = val as u16, 277 => spp = val as u16, 317 => pred = val as u16,
            322 => tw = Some(val), 323 => th = Some(val),
            324 => to_p = Some(if cnt == 1 { vo as u32 } else { ptr as u32 }),
            325 => tc_p = Some(if cnt == 1 { vo as u32 } else { ptr as u32 }),
            339 => sf = if cnt == 1 { val as u16 } else { endian.u16(buf, ptr as usize).unwrap_or(1) },
            33550 if cnt >= 2 => { let p = ptr as usize; scale = [endian.f64(buf, p).unwrap_or(1.0), endian.f64(buf, p + 8).unwrap_or(1.0), endian.f64(buf, p + 16).unwrap_or(0.0)]; }
            33922 if cnt >= 6 => { let p = ptr as usize; tie = [endian.f64(buf, p + 24).unwrap_or(0.0), endian.f64(buf, p + 32).unwrap_or(0.0), endian.f64(buf, p + 40).unwrap_or(0.0)]; }
            34264 if cnt == 16 => {
                let p = ptr as usize; let mut ok = true;
                for m in 0..16 { if let Some(v) = endian.f64(buf, p + m * 8) { mt[m] = v; } else { ok = false; break; } }
                has_mt = ok;
            }
            34735 if cnt >= 4 => {
                let p = ptr as usize;
                if let Some(nk) = endian.u16(buf, p + 6) {
                    let (mut proj, mut geo) = (0u32, 0u32);
                    for k in 0..nk as usize {
                        let kp = p + 8 + k * 8;
                        if let (Some(id), Some(0), Some(v)) = (endian.u16(buf, kp), endian.u16(buf, kp + 2), endian.u16(buf, kp + 6)) {
                            match id { 1025 => rtype = v, 3072 => proj = v as u32, 2048 => geo = v as u32, _ => {} }
                        }
                    }
                    epsg = if proj > 0 && proj != 32767 { proj } else { geo };
                }
            }
            34736 => dbl_p = ptr, 34737 => asc_p = ptr,
            42113 => {
                let s = if (cnt as usize) <= icap { buf.get(vo..vo + cnt as usize) } else { buf.get(ptr as usize..(ptr as usize).saturating_add(cnt as usize)) };
                if let Some(v) = s.and_then(parse_ascii_f64) { has_nd = true; nd = v; }
            }
            _ => {}
        }
    }
    let next_ifd_offset = if is_bigtiff { endian.u64(buf, next_ptr).unwrap_or(0) } else { endian.u32(buf, next_ptr).unwrap_or(0) as u64 };
    let overview_count = count_overviews_cycle_safe(buf, endian, is_bigtiff, ifd_u64, next_ifd_offset)?;
    let (width, height) = (w.ok_or(RasterServiceError::MissingTag(256))?, h.ok_or(RasterServiceError::MissingTag(257))?);
    let (tile_width, tile_height) = (tw.ok_or(RasterServiceError::MissingTag(322))?, th.ok_or(RasterServiceError::MissingTag(323))?);
    if tile_width == 0 || tile_height == 0 { return Err(RasterServiceError::TileOutOfBounds); }
    Ok(CogIfdLayout {
        is_bigtiff, width, height, tile_width, tile_height, bits_per_sample: bps, samples_per_pixel: spp,
        sample_format: sf, compression: comp, predictor: pred, raster_type: rtype, epsg_code: epsg,
        pixel_scale: scale, tiepoint_model: tie, has_model_transformation: has_mt, model_transformation: mt,
        has_nodata: has_nd, gdal_nodata: nd, geo_double_params_ptr: dbl_p, geo_ascii_params_ptr: asc_p,
        tile_offsets_ptr: to_p.ok_or(RasterServiceError::MissingTag(324))?,
        tile_byte_counts_ptr: tc_p.ok_or(RasterServiceError::MissingTag(325))?,
        tile_count: width.div_ceil(tile_width) as usize * height.div_ceil(tile_height) as usize,
        next_ifd_offset, overview_count,
    })
}

fn crs_to_pixel(l: &CogIfdLayout, x: f64, y: f64) -> Result<(f64, f64), RasterServiceError> {
    let (mut c, mut r) = if l.has_model_transformation {
        let m = &l.model_transformation; let det = m[0] * m[5] - m[1] * m[4];
        if !det.is_finite() || det.abs() < 1e-24 { return Err(RasterServiceError::TileOutOfBounds); }
        let (dx, dy) = (x - m[3], y - m[7]);
        ((m[5] * dx - m[1] * dy) / det, (-m[4] * dx + m[0] * dy) / det)
    } else {
        if l.pixel_scale[0] <= 0.0 || l.pixel_scale[1] <= 0.0 { return Err(RasterServiceError::TileOutOfBounds); }
        ((x - l.tiepoint_model[0]) / l.pixel_scale[0], (l.tiepoint_model[1] - y) / l.pixel_scale[1])
    };
    if l.raster_type == 2 { c += 0.5; r += 0.5; }
    Ok((c, r))
}

pub fn plan_cog_http_ranges(
    layout: &CogIfdLayout, tile_offsets: &[u64], tile_byte_counts: &[u64], q: [f64; 4], out: &mut [HttpByteRange],
) -> Result<usize, RasterServiceError> {
    if layout.tile_width == 0 || layout.tile_height == 0 || layout.width == 0 || layout.height == 0 { return Err(RasterServiceError::TileOutOfBounds); }
    let (min_x, max_x) = (q[0].min(q[2]), q[0].max(q[2]));
    let (min_y, max_y) = (q[1].min(q[3]), q[1].max(q[3]));
    let (c0p, c1p, c2p, c3p) = (crs_to_pixel(layout, min_x, min_y)?, crs_to_pixel(layout, max_x, min_y)?, crs_to_pixel(layout, min_x, max_y)?, crs_to_pixel(layout, max_x, max_y)?);
    let (px0, px1) = (c0p.0.min(c1p.0).min(c2p.0).min(c3p.0), c0p.0.max(c1p.0).max(c2p.0).max(c3p.0));
    let (py0, py1) = (c0p.1.min(c1p.1).min(c2p.1).min(c3p.1), c0p.1.max(c1p.1).max(c2p.1).max(c3p.1));
    let (iw, ih) = (layout.width as f64, layout.height as f64);
    if px1 < 0.0 || px0 >= iw || py1 < 0.0 || py0 >= ih { return Ok(0); }
    let (across, down) = (layout.width.div_ceil(layout.tile_width), layout.height.div_ceil(layout.tile_height));
    let (col0, col1) = (((px0.max(0.0) as u32) / layout.tile_width).min(across - 1), ((px1.min(iw - 1.0).max(0.0) as u32) / layout.tile_width).min(across - 1));
    let (row0, row1) = (((py0.max(0.0) as u32) / layout.tile_height).min(down - 1), ((py1.min(ih - 1.0).max(0.0) as u32) / layout.tile_height).min(down - 1));
    let needed = (col1 - col0 + 1) as usize * (row1 - row0 + 1) as usize;
    if needed > out.len() { return Err(RasterServiceError::ByteBudgetExceeded { requested: needed, budget: out.len() }); }
    let mut w = 0;
    for r in row0..=row1 { for c in col0..=col1 {
        let i = (r * across + c) as usize;
        if i >= tile_offsets.len() || i >= tile_byte_counts.len() { return Err(RasterServiceError::TileOutOfBounds); }
        let (s, cnt) = (tile_offsets[i], tile_byte_counts[i]);
        out[w] = HttpByteRange { tile_col: c, tile_row: r, start_byte: s, end_byte_inclusive: if cnt > 0 { s + cnt - 1 } else { s } };
        w += 1;
    }}
    Ok(w)
}

#[inline] fn endpoint_sep(ep: &str) -> &'static str { if ep.contains('?') { if ep.ends_with('?') || ep.ends_with('&') { "" } else { "&" } } else { "?" } }
#[inline] fn check_budget(url: String, budget: usize) -> Result<String, RasterServiceError> { if url.len() > budget { Err(RasterServiceError::ByteBudgetExceeded { requested: url.len(), budget }) } else { Ok(url) } }

pub fn build_wcs20_get_coverage_url(ep: &str, id: &str, bbox: [f64; 4], epsg: u32, fmt: &str, budget: usize) -> Result<String, RasterServiceError> {
    let sep = endpoint_sep(ep);
    let min = ep.len() + sep.len() + id.len() + fmt.len() + 110;
    if min > budget { return Err(RasterServiceError::ByteBudgetExceeded { requested: min, budget }); }
    check_budget(format!("{ep}{sep}SERVICE=WCS&VERSION=2.0.1&REQUEST=GetCoverage&COVERAGEID={id}&SUBSET=X({},{})&SUBSET=Y({},{})&SUBSETTINGCRS=http://www.opengis.net/def/crs/EPSG/0/{epsg}&FORMAT={fmt}", bbox[0], bbox[2], bbox[1], bbox[3]), budget)
}

pub fn build_wms130_get_map_url(ep: &str, layers: &str, styles: &str, crs: &str, b: [f64; 4], w: u32, h: u32, budget: usize) -> Result<String, RasterServiceError> {
    let sep = endpoint_sep(ep);
    let min = ep.len() + sep.len() + layers.len() + styles.len() + crs.len() + 110;
    if min > budget { return Err(RasterServiceError::ByteBudgetExceeded { requested: min, budget }); }
    let s = crs.trim();
    let latlon = ["EPSG:4326","EPSG:4283","EPSG:7844","EPSG:4269","EPSG:4258","urn:ogc:def:crs:EPSG::4326"].iter().any(|c| s.eq_ignore_ascii_case(c));
    let bb = if latlon { format!("{},{},{},{}", b[1], b[0], b[3], b[2]) } else { format!("{},{},{},{}", b[0], b[1], b[2], b[3]) };
    check_budget(format!("{ep}{sep}SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS={layers}&STYLES={styles}&CRS={crs}&BBOX={bb}&WIDTH={w}&HEIGHT={h}&FORMAT=image/png"), budget)
}

pub fn build_wmts10_get_tile_url(ep: &str, layer: &str, tms: &str, z: u8, col: u32, row: u32, fmt: &str, budget: usize) -> Result<String, RasterServiceError> {
    let sep = endpoint_sep(ep);
    let min = ep.len() + sep.len() + layer.len() + tms.len() + fmt.len() + 110;
    if min > budget { return Err(RasterServiceError::ByteBudgetExceeded { requested: min, budget }); }
    check_budget(format!("{ep}{sep}SERVICE=WMTS&VERSION=1.0.0&REQUEST=GetTile&LAYER={layer}&STYLE=default&FORMAT={fmt}&TILEMATRIXSET={tms}&TILEMATRIX={z}&TILEROW={row}&TILECOL={col}"), budget)
}

pub const WEB_MERCATOR_MAX_LAT: f64 = 85.0511287798066;

pub fn lonlat_to_xyz_tile(lon: f64, lat: f64, z: u8) -> (u32, u32) {
    if z == 0 { return (0, 0); }
    let n = (1u64 << z.min(31)) as f64;
    let x = ((lon.clamp(-180.0, 180.0) + 180.0) / 360.0 * n).floor().min(n - 1.0);
    let lr = lat.clamp(-WEB_MERCATOR_MAX_LAT, WEB_MERCATOR_MAX_LAT).to_radians();
    let y = ((1.0 - (lr.tan() + 1.0 / lr.cos()).ln() / core::f64::consts::PI) * 0.5 * n).floor().min(n - 1.0);
    (x.max(0.0) as u32, y.max(0.0) as u32)
}

pub fn xyz_tile_to_lonlat_bbox(z: u8, x: u32, y: u32) -> [f64; 4] {
    let (n, pi) = ((1u64 << z.min(31)) as f64, core::f64::consts::PI);
    [(x as f64) / n * 360.0 - 180.0, (pi * (1.0 - 2.0 * (y + 1) as f64 / n)).sinh().atan().to_degrees(),
     ((x + 1) as f64) / n * 360.0 - 180.0, (pi * (1.0 - 2.0 * y as f64 / n)).sinh().atan().to_degrees()]
}

#[inline] pub fn xyz_y_to_tms_y(z: u8, y: u32) -> u32 { ((1u32 << z) - 1).saturating_sub(y) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_parse_cog_ifd_and_plan_ranges() {
        let mut buf = [0u8; 320];
        buf[0..2].copy_from_slice(b"II"); buf[2..4].copy_from_slice(&42u16.to_le_bytes());
        buf[4..8].copy_from_slice(&8u32.to_le_bytes()); buf[8..10].copy_from_slice(&12u16.to_le_bytes());
        let mut off = 10;
        let mut put = |b: &mut [u8], t: u16, ty: u16, c: u32, v: u32| {
            b[off..off + 2].copy_from_slice(&t.to_le_bytes()); b[off + 2..off + 4].copy_from_slice(&ty.to_le_bytes());
            b[off + 4..off + 8].copy_from_slice(&c.to_le_bytes()); b[off + 8..off + 12].copy_from_slice(&v.to_le_bytes()); off += 12;
        };
        put(&mut buf, 256, 4, 1, 512); put(&mut buf, 257, 4, 1, 512); put(&mut buf, 258, 3, 1, 8); put(&mut buf, 259, 3, 1, 8);
        put(&mut buf, 317, 3, 1, 2); put(&mut buf, 322, 4, 1, 256); put(&mut buf, 323, 4, 1, 256); put(&mut buf, 324, 4, 4, 246);
        put(&mut buf, 325, 4, 4, 262); put(&mut buf, 33550, 12, 3, 158); put(&mut buf, 33922, 12, 6, 182); put(&mut buf, 34735, 3, 8, 230);
        for (i, v) in [10.0f64, 10.0, 0.0].iter().enumerate() { buf[158 + i * 8..166 + i * 8].copy_from_slice(&v.to_le_bytes()); }
        for (i, v) in [0.0f64, 0.0, 0.0, 300000.0, 6000000.0, 0.0].iter().enumerate() { buf[182 + i * 8..190 + i * 8].copy_from_slice(&v.to_le_bytes()); }
        for (i, v) in [1u16, 1, 0, 1, 3072, 0, 1, 7855].iter().enumerate() { buf[230 + i * 2..232 + i * 2].copy_from_slice(&v.to_le_bytes()); }
        for i in 0..4u32 { buf[246 + i as usize * 4..250 + i as usize * 4].copy_from_slice(&(1000 + i * 500).to_le_bytes()); buf[262 + i as usize * 4..266 + i as usize * 4].copy_from_slice(&500u32.to_le_bytes()); }
        let l = parse_cog_ifd(&buf).unwrap();
        assert!(!l.is_bigtiff && l.compression == 8 && l.predictor == 2 && l.epsg_code == 7855);
        let mut ranges = [HttpByteRange { tile_col: 0, tile_row: 0, start_byte: 0, end_byte_inclusive: 0 }; 4];
        assert_eq!(plan_cog_http_ranges(&l, &[1000, 1500, 2000, 2500], &[500; 4], [300000.0, 5998000.0, 302000.0, 6000000.0], &mut ranges).unwrap(), 1);
        assert_eq!((ranges[0].start_byte, ranges[0].end_byte_inclusive), (1000, 1499));
    }
    #[test]
    fn test_bigtiff_nodata_and_cycle_rejection() {
        let mut buf = [0u8; 256];
        buf[0..2].copy_from_slice(b"II"); buf[2..4].copy_from_slice(&43u16.to_le_bytes());
        buf[4..6].copy_from_slice(&8u16.to_le_bytes()); buf[8..16].copy_from_slice(&16u64.to_le_bytes()); buf[16..24].copy_from_slice(&7u64.to_le_bytes());
        let mut put = |i: usize, t: u16, ft: u16, c: u64, v: u64| {
            let p = 24 + i * 20; buf[p..p + 2].copy_from_slice(&t.to_le_bytes()); buf[p + 2..p + 4].copy_from_slice(&ft.to_le_bytes());
            buf[p + 4..p + 12].copy_from_slice(&c.to_le_bytes()); buf[p + 12..p + 20].copy_from_slice(&v.to_le_bytes());
        };
        put(0, 256, 4, 1, 256); put(1, 257, 4, 1, 256); put(2, 322, 4, 1, 256); put(3, 323, 4, 1, 256);
        put(4, 324, 16, 1, 200); put(5, 325, 16, 1, 64); put(6, 42113, 2, 6, u64::from_le_bytes(*b"-9999\0\0\0"));
        let l = parse_cog_ifd(&buf).unwrap();
        assert!(l.is_bigtiff && l.has_nodata && l.gdal_nodata == -9999.0);
        buf[164..172].copy_from_slice(&16u64.to_le_bytes());
        assert_eq!(parse_cog_ifd(&buf), Err(RasterServiceError::IfdCycle));
    }
    #[test]
    fn test_wms_wcs_wmts_and_tile_math() {
        let bbox = [144.0, -38.0, 145.0, -37.0];
        assert!(build_wms130_get_map_url("https://wms.test", "l1", "", "EPSG:4326", bbox, 256, 256, 512).unwrap().contains("BBOX=-38,144,-37,145"));
        assert!(build_wcs20_get_coverage_url("https://wcs.test", "dem", bbox, 4326, "image/tiff", 512).unwrap().contains("SUBSET=X(144,145)"));
        assert!(build_wmts10_get_tile_url("https://wmts.test", "topo", "EPSG:3857", 12, 3810, 2530, "image/png", 512).unwrap().contains("TILECOL=3810"));
        assert_eq!(lonlat_to_xyz_tile(0.0, 0.0, 1), (1, 1)); assert_eq!(xyz_y_to_tms_y(1, 1), 0);
    }
}
