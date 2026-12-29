// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! `qualia-seal-10d` CLI adapter for `QMSH v2` (`SectionType::QuantizedMeshV2 = 25`).

use qualia_core_db::container_10d::header::Container10dHeader;
use qualia_core_db::container_10d::integrity::seal_whole_file_crc32c;
use qualia_core_db::container_10d::qmsh_v2::{
    encode_qmsh_v2_block, encode_qmsh_v2_section, oct_encode_snorm16x2, oct_encode_snorm8x2,
    qmsh_zstd_scratch_needed, DeltaMode, IndexMode, QmshV2BlockDirEntry, QmshV2SectionHeader,
    VertexLayout, CODEC_MODE_QMSH_GPU, CODEC_MODE_QMSH_ZSTD_WIRE, CODEC_MODE_RAW_MMAP,
    FLAG_POST_FILTER_EXP, FLAG_POST_FILTER_OCT, FLAG_POST_FILTER_QUAT, MAGIC_QMS2,
    QMSH_V2_VERSION,
};
use qualia_core_db::container_10d::section::{
    encode_container, parse_section_table, AlignmentTier, SectionInput, SectionType,
};
use qualia_seal_10d::TriangleMesh;

#[derive(Clone, Debug)]
pub struct QmshV2Options {
    pub enabled: bool,
    pub codec_mode: u8,
    pub window_log2: u8,
    pub layout: VertexLayout,
    pub block_align_shift: u8,
    pub post_filters: u16,
}

impl Default for QmshV2Options {
    fn default() -> Self {
        Self {
            enabled: false,
            codec_mode: CODEC_MODE_QMSH_ZSTD_WIRE,
            window_log2: 16,
            layout: VertexLayout::Standard24B,
            block_align_shift: 12,
            post_filters: FLAG_POST_FILTER_OCT,
        }
    }
}

pub fn parse_qmsh_flag(arg: &str, opts: &mut QmshV2Options) -> Result<bool, String> {
    if arg == "--qmsh-v2" {
        opts.enabled = true;
        return Ok(true);
    }
    if let Some(v) = arg.strip_prefix("--qmsh-mode=") {
        opts.codec_mode = match v {
            "raw" => CODEC_MODE_RAW_MMAP,
            "gpu" => CODEC_MODE_QMSH_GPU,
            "wire" => CODEC_MODE_QMSH_ZSTD_WIRE,
            other => return Err(format!("invalid --qmsh-mode={other} (expected wire|gpu|raw)")),
        };
        return Ok(true);
    }
    if let Some(v) = arg.strip_prefix("--qmsh-window-log=") {
        let wlog: u8 = v.parse().map_err(|_| format!("invalid --qmsh-window-log={v}"))?;
        if !(10..=17).contains(&wlog) {
            return Err(format!("--qmsh-window-log={wlog} out of range 10..=17"));
        }
        opts.window_log2 = wlog;
        return Ok(true);
    }
    if let Some(v) = arg.strip_prefix("--qmsh-layout=") {
        opts.layout = match v {
            "compact16" => VertexLayout::Compact16B,
            "standard24" => VertexLayout::Standard24B,
            "skinned32" => VertexLayout::Skinned32B,
            other => {
                return Err(format!(
                    "invalid --qmsh-layout={other} (expected compact16|standard24|skinned32)"
                ))
            }
        };
        return Ok(true);
    }
    if let Some(v) = arg.strip_prefix("--qmsh-block-align=") {
        opts.block_align_shift = match v {
            "64" => 6,
            "4096" => 12,
            other => {
                return Err(format!(
                    "invalid --qmsh-block-align={other} (expected 64|4096)"
                ))
            }
        };
        return Ok(true);
    }
    if let Some(v) = arg.strip_prefix("--qmsh-post-filter=") {
        let mut mask = 0u16;
        if !v.is_empty() && v != "none" {
            for tok in v.split(',') {
                mask |= match tok.trim() {
                    "oct" => FLAG_POST_FILTER_OCT,
                    "quat" => FLAG_POST_FILTER_QUAT,
                    "exp" => FLAG_POST_FILTER_EXP,
                    other => {
                        return Err(format!(
                            "invalid --qmsh-post-filter token '{other}' (expected oct|quat|exp|none)"
                        ))
                    }
                };
            }
        }
        opts.post_filters = mask;
        return Ok(true);
    }
    Ok(false)
}

fn quantize_u16(val: f32, min: f32, max: f32) -> u16 {
    let span = (max - min).max(1.0e-9);
    (((val - min) / span).clamp(0.0, 1.0) * 65535.0).round() as u16
}

fn mesh_aabb(positions: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in positions {
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    (min, max)
}

fn pack_vertices(mesh: &TriangleMesh, layout: VertexLayout, min: [f32; 3], max: [f32; 3]) -> Vec<u8> {
    let stride = layout.stride_bytes();
    let mut out = vec![0u8; mesh.positions.len() * stride];
    for (i, p) in mesh.positions.iter().enumerate() {
        let base = i * stride;
        for c in 0..3 {
            let q = quantize_u16(p[c], min[c], max[c]);
            out[base + c * 2..base + c * 2 + 2].copy_from_slice(&q.to_le_bytes());
        }
        let n = mesh.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]);
        let col = mesh.colors.get(i).copied().unwrap_or([180, 180, 180, 255]);
        if stride == 16 {
            let oct8 = oct_encode_snorm8x2(n);
            out[base + 6] = oct8[0] as u8;
            out[base + 7] = oct8[1] as u8;
            out[base + 14] = col[0];
            out[base + 15] = col[3];
        } else {
            let oct16 = oct_encode_snorm16x2(n);
            out[base + 8..base + 10].copy_from_slice(&oct16[0].to_le_bytes());
            out[base + 10..base + 12].copy_from_slice(&oct16[1].to_le_bytes());
            out[base + 20..base + 24].copy_from_slice(&col);
            if stride == 32 {
                out[base + 28] = 255;
            }
        }
    }
    out
}

pub fn encode_qmsh_v2_section_from_mesh(
    mesh: &TriangleMesh,
    opts: &QmshV2Options,
) -> Result<Vec<u8>, String> {
    let vcount = u32::try_from(mesh.positions.len()).map_err(|_| "vertex count overflow".to_string())?;
    let tcount = u32::try_from(mesh.indices.len() / 3).map_err(|_| "triangle count overflow".to_string())?;
    if vcount == 0 || vcount > 65_535 || tcount == 0 || tcount > 65_535 {
        return Err(format!("QMSH v2 single-block seal supports 1..=65535 verts/tris (got {vcount}/{tcount})"));
    }
    let (aabb_min, aabb_max) = mesh_aabb(&mesh.positions);
    let verts = pack_vertices(mesh, opts.layout, aabb_min, aabb_max);
    let mut tris = Vec::with_capacity((tcount as usize) * 6);
    for tri in mesh.indices.chunks_exact(3) {
        for &idx in tri {
            let i16v = u16::try_from(idx).map_err(|_| format!("triangle index {idx} exceeds u16"))?;
            tris.extend_from_slice(&i16v.to_le_bytes());
        }
    }

    let wlog = if opts.codec_mode == CODEC_MODE_QMSH_ZSTD_WIRE { opts.window_log2 } else { 0 };
    let z_need = qmsh_zstd_scratch_needed(wlog);
    let mut scratch = vec![0u8; verts.len() + z_need + verts.len() + tris.len() + 65_536];
    let mut payload = vec![0u8; verts.len() + tris.len() + 65_536];
    let (bhdr, written) = encode_qmsh_v2_block(
        &verts,
        &tris,
        vcount,
        tcount,
        opts.layout,
        1,
        opts.codec_mode,
        wlog,
        opts.post_filters,
        IndexMode::BlockU16,
        DeltaMode::ZigZagByteDelta16,
        &mut scratch,
        &mut payload,
    )
    .map_err(|e| e.to_string())?;
    payload.truncate(written);

    let dir = QmshV2BlockDirEntry {
        byte_offset: 0,
        byte_length: 0,
        first_meshlet: 0,
        meshlet_count: 1,
        klod_tier: 0,
        codec_mode: opts.codec_mode,
        bounds_sphere_f16: [0; 4],
        reserved: 0,
    };
    let sec_hdr = QmshV2SectionHeader {
        magic: MAGIC_QMS2,
        version: QMSH_V2_VERSION,
        section_flags: 0,
        block_count: 1,
        total_meshlet_count: 1,
        total_vertex_count: vcount,
        total_triangle_count: tcount,
        aabb_min,
        aabb_max,
        dict_id_or_zero: 0,
        block_alignment_shift: opts.block_align_shift,
        default_vertex_layout: opts.layout as u8,
        reserved_u16: 0,
        directory_crc32c: 0,
        reserved_u32: 0,
    };
    let align = 1usize << opts.block_align_shift;
    let mut sec_buf = vec![0u8; written + align * 4 + 256];
    let sec_len = encode_qmsh_v2_section(sec_hdr, &[(bhdr, dir, &payload)], &mut sec_buf)
        .map_err(|e| e.to_string())?;
    sec_buf.truncate(sec_len);
    Ok(sec_buf)
}

pub fn attach_qmsh_v2_section(container: &[u8], qmsh_payload: &[u8]) -> Result<Vec<u8>, String> {
    let hdr = Container10dHeader::parse(container).map_err(|e| format!("parse .10d header: {e:?}"))?;
    let descs = parse_section_table(container, &hdr).map_err(|e| format!("parse section table: {e}"))?;
    let mut inputs: Vec<SectionInput<'_>> = Vec::with_capacity(descs.len() + 1);
    for d in descs {
        let st = d.typ().ok_or_else(|| format!("unknown section type {}", d.section_type))?;
        let tier = d.tier().ok_or_else(|| format!("unknown tier {}", d.alignment_tier))?;
        let start = d.byte_offset as usize;
        let end = start + d.byte_length as usize;
        inputs.push(SectionInput {
            section_type: st,
            alignment_tier: tier,
            stride: d.stride,
            element_count: d.element_count,
            payload: &container[start..end],
        });
    }
    inputs.push(SectionInput {
        section_type: SectionType::QuantizedMeshV2,
        alignment_tier: AlignmentTier::Page,
        stride: 0,
        element_count: 0,
        payload: qmsh_payload,
    });
    let mut out = vec![0u8; container.len() + qmsh_payload.len() + 8192];
    let written = encode_container(&hdr, &inputs, &mut out).map_err(|e| e.to_string())?;
    out.truncate(written);
    seal_whole_file_crc32c(&mut out);
    Ok(out)
}
