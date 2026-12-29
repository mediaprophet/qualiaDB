// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Exhaustive conformance and negative tests for `QMSH v2` (spec §8).

use super::*;
use std::vec;
use std::vec::Vec;

fn build_grid_mesh(w: u32, h: u32, layout: VertexLayout) -> (Vec<u8>, Vec<u8>, u32, u32) {
    let stride = layout.stride_bytes();
    let vcount = w * h;
    let mut verts = vec![0u8; (vcount as usize) * stride];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let base = i * stride;
            let px = ((x * 65535) / (w - 1).max(1)) as u16;
            let py = ((y * 65535) / (h - 1).max(1)) as u16;
            let pz = (((x + y) * 1024) & 0xFFFF) as u16;
            verts[base..base + 2].copy_from_slice(&px.to_le_bytes());
            verts[base + 2..base + 4].copy_from_slice(&py.to_le_bytes());
            verts[base + 4..base + 6].copy_from_slice(&pz.to_le_bytes());
            let oct8 = oct_encode_snorm8x2([0.0, 0.25, 0.968]);
            if stride == 16 {
                verts[base + 6] = oct8[0] as u8;
                verts[base + 7] = oct8[1] as u8;
                verts[base + 8..base + 10].copy_from_slice(&px.to_le_bytes());
                verts[base + 10..base + 12].copy_from_slice(&py.to_le_bytes());
                verts[base + 12..base + 16].copy_from_slice(&[33, 2, 200, 128]);
            } else {
                let oct16 = oct_encode_snorm16x2([0.0, 0.25, 0.968]);
                verts[base + 6..base + 8].copy_from_slice(&0x0611u16.to_le_bytes());
                verts[base + 8..base + 10].copy_from_slice(&oct16[0].to_le_bytes());
                verts[base + 10..base + 12].copy_from_slice(&oct16[1].to_le_bytes());
                verts[base + 12..base + 14].copy_from_slice(&px.to_le_bytes());
                verts[base + 14..base + 16].copy_from_slice(&py.to_le_bytes());
                verts[base + 16..base + 20].copy_from_slice(&[0x10, 0x00, 0x20, 0x00]);
                verts[base + 20..base + 24].copy_from_slice(&[120, 180, 90, 255]);
                if stride == 32 {
                    verts[base + 24..base + 28].copy_from_slice(&[0, 1, 2, 3]);
                    verts[base + 28..base + 32].copy_from_slice(&[160, 60, 25, 10]);
                }
            }
        }
    }
    let mut tris = Vec::new();
    let mut tcount = 0u32;
    for y in 0..h - 1 {
        for x in 0..w - 1 {
            let a = (y * w + x) as u16;
            let b = a + 1;
            let c = a + w as u16;
            let d = c + 1;
            for v in [a, b, c, b, d, c] {
                tris.extend_from_slice(&v.to_le_bytes());
            }
            tcount += 2;
        }
    }
    (verts, tris, vcount, tcount)
}

#[test]
fn struct_sizes_and_alignment_match_spec() {
    assert_eq!(core::mem::size_of::<QmshV2SectionHeader>(), 64);
    assert_eq!(core::mem::align_of::<QmshV2SectionHeader>(), 16);
    assert_eq!(core::mem::size_of::<QmshV2BlockDirEntry>(), 32);
    assert_eq!(core::mem::size_of::<QmshV2BlockHeader>(), 32);
}

#[test]
fn full_roundtrip_matrix_3_modes_x_3_layouts_x_2_delta_modes() {
    let modes = [CODEC_MODE_RAW_MMAP, CODEC_MODE_QMSH_GPU, CODEC_MODE_QMSH_ZSTD_WIRE];
    let layouts = [VertexLayout::Compact16B, VertexLayout::Standard24B, VertexLayout::Skinned32B];
    let deltas = [DeltaMode::ZigZagByteDelta16, DeltaMode::XorByteDelta16];
    let mut enc_scratch = vec![0u8; 512 * 1024];
    let mut dec_scratch = vec![0u8; 512 * 1024];

    for &layout in &layouts {
        let (verts, tris, vcount, tcount) = build_grid_mesh(8, 7, layout);
        for &mode in &modes {
            for &delta in &deltas {
                let mut payload = vec![0u8; 128 * 1024];
                let filters = FLAG_POST_FILTER_OCT | FLAG_POST_FILTER_QUAT | FLAG_POST_FILTER_EXP;
                let (hdr, written) = encode_qmsh_v2_block(
                    &verts, &tris, vcount, tcount, layout, 1, mode, 16,
                    filters, IndexMode::BlockU16, delta, &mut enc_scratch, &mut payload,
                ).expect("encode block");
                payload.truncate(written);

                let mut out_v = vec![0u8; verts.len()];
                let mut out_t = vec![0u8; tris.len()];
                decode_qmsh_v2_block(&hdr, &payload, &mut dec_scratch, &mut out_v, &mut out_t)
                    .expect("decode block");
                assert_eq!(out_v, verts, "vertex mismatch mode={mode} layout={layout:?} delta={delta:?}");
                assert_eq!(out_t, tris, "tri mismatch mode={mode} layout={layout:?} delta={delta:?}");

                if mode == CODEC_MODE_QMSH_ZSTD_WIRE {
                    let mut gpu = vec![0u8; (hdr.meshlet_count as usize) * 8 + hdr.compressed_vertices_len as usize + hdr.compressed_indices_len as usize];
                    let stripped = strip_zstd_to_qmsh_gpu(&hdr, &payload, &mut dec_scratch, &mut gpu).expect("strip zstd");
                    assert_eq!(stripped, gpu.len());
                    let mut gpu_hdr = hdr;
                    gpu_hdr.codec_flags = (hdr.codec_flags & !0x03) | u16::from(CODEC_MODE_QMSH_GPU);
                    gpu_hdr.window_log2 = 0;
                    out_v.fill(0); out_t.fill(0);
                    decode_qmsh_v2_block(&gpu_hdr, &gpu, &mut [], &mut out_v, &mut out_t).expect("decode stripped gpu");
                    assert_eq!(out_v, verts);
                    assert_eq!(out_t, tris);
                }
            }
        }
    }
}

#[test]
fn local_u8_meshlet_and_non_manifold_soup_f5_roundtrip() {
    let layout = VertexLayout::Compact16B;
    let (verts, _, _, _) = build_grid_mesh(6, 5, layout); // 30 verts <= 128
    let soup: [u8; 18] = [
        29, 0, 17, // non-contiguous jump via 0xF5
        17, 29, 17, // degenerate repeated vertex
        5, 22, 11, 22, 5, 11, // flipped non-manifold pair
        0, 29, 14, 14, 14, 14,
    ];
    let mut scratch = vec![0u8; 64 * 1024];
    let mut payload = vec![0u8; 64 * 1024];
    let (hdr, written) = encode_qmsh_v2_block(
        &verts, &soup, 30, 6, layout, 1, CODEC_MODE_QMSH_GPU, 0,
        0, IndexMode::LocalU8PerMeshlet, DeltaMode::ZigZagByteDelta16, &mut scratch, &mut payload,
    ).expect("encode soup");
    payload.truncate(written);
    let mut out_v = vec![0u8; verts.len()];
    let mut out_t = vec![0u8; soup.len()];
    decode_qmsh_v2_block(&hdr, &payload, &mut [], &mut out_v, &mut out_t).expect("decode soup");
    assert_eq!(out_v, verts);
    assert_eq!(out_t, soup);
}

#[test]
fn http_206_single_block_range_and_determinism() {
    let layout = VertexLayout::Standard24B;
    let (verts, tris, vcount, tcount) = build_grid_mesh(6, 6, layout);
    let mut enc_scratch = vec![0u8; 512 * 1024];
    let mut p0 = vec![0u8; 64 * 1024];
    let mut p1 = vec![0u8; 64 * 1024];
    let (h0, l0) = encode_qmsh_v2_block(
        &verts, &tris, vcount, tcount, layout, 1, CODEC_MODE_QMSH_ZSTD_WIRE, 16,
        FLAG_POST_FILTER_OCT, IndexMode::BlockU16, DeltaMode::ZigZagByteDelta16, &mut enc_scratch, &mut p0,
    ).unwrap();
    let (h1, l1) = encode_qmsh_v2_block(
        &verts, &tris, vcount, tcount, layout, 1, CODEC_MODE_QMSH_ZSTD_WIRE, 16,
        FLAG_POST_FILTER_OCT, IndexMode::BlockU16, DeltaMode::ZigZagByteDelta16, &mut enc_scratch, &mut p1,
    ).unwrap();
    assert_eq!(h0, h1);
    assert_eq!(&p0[..l0], &p1[..l1]);

    let dir_template = QmshV2BlockDirEntry {
        byte_offset: 0, byte_length: 0, first_meshlet: 0, meshlet_count: 1,
        klod_tier: 0, codec_mode: CODEC_MODE_QMSH_ZSTD_WIRE, bounds_sphere_f16: [0; 4], reserved: 0,
    };
    let sec_hdr = QmshV2SectionHeader {
        magic: MAGIC_QMS2, version: QMSH_V2_VERSION, section_flags: SECTION_FLAG_HAS_CDAG_MAP,
        block_count: 2, total_meshlet_count: 2, total_vertex_count: vcount * 2, total_triangle_count: tcount * 2,
        aabb_min: [0.0; 3], aabb_max: [1.0; 3], dict_id_or_zero: 0, block_alignment_shift: 12,
        default_vertex_layout: layout as u8, reserved_u16: 0, directory_crc32c: 0, reserved_u32: 0,
    };
    let mut section = vec![0u8; 64 * 1024];
    let sec_len = encode_qmsh_v2_section(
        sec_hdr,
        &[(h0, dir_template, &p0[..l0]), (h1, dir_template, &p1[..l1])],
        &mut section,
    ).unwrap();
    section.truncate(sec_len);
    let (parsed_hdr, dir_bytes) = parse_qmsh_v2_directory(&section).unwrap();
    let d1 = QmshV2BlockDirEntry::from_le_bytes(&dir_bytes[32..64]).unwrap();
    assert_eq!(d1.byte_offset & 4095, 0);

    // Fetch ONLY block 1 bytes (simulating HTTP 206 Range GET).
    let range_slice = &section[d1.byte_offset as usize..(d1.byte_offset as usize + d1.byte_length as usize)];
    let mut out_v = vec![0u8; verts.len()];
    let mut out_t = vec![0u8; tris.len()];
    decode_qmsh_v2_block_range(&parsed_hdr, &d1, range_slice, &mut enc_scratch, &mut out_v, &mut out_t).unwrap();
    assert_eq!(out_v, verts);
    assert_eq!(out_t, tris);
}

#[test]
fn negative_and_fuzz_rejections_fail_closed() {
    let layout = VertexLayout::Compact16B;
    let (verts, tris, vcount, tcount) = build_grid_mesh(4, 4, layout);
    let mut scratch = vec![0u8; 512 * 1024];
    let mut payload = vec![0u8; 64 * 1024];

    // 1. window_log2 == 18 rejected
    assert_eq!(
        encode_qmsh_v2_block(&verts, &tris, vcount, tcount, layout, 1, CODEC_MODE_QMSH_ZSTD_WIRE, 18, 0, IndexMode::BlockU16, DeltaMode::ZigZagByteDelta16, &mut scratch, &mut payload).unwrap_err(),
        QmshDecodeError::WindowLogOutOfRange(18),
    );

    // 2. Reserved opcodes 0xF8..=0xFF rejected
    let mut out_t = [0u8; 16];
    for op in 0xF8u8..=0xFF {
        assert_eq!(decode_triangles(&[op], 1, 8, IndexMode::LocalU8PerMeshlet, &mut out_t).unwrap_err(), QmshDecodeError::UnsupportedOpcode(op));
    }

    // 3. 4-byte malformed varint rejected
    let mut pos = 0usize;
    assert_eq!(read_uvarint(&[0x80, 0x80, 0x80, 0x01], &mut pos).unwrap_err(), QmshDecodeError::MalformedVarint);

    // 4. Out-of-bounds index rejected
    assert!(matches!(
        decode_triangles(&[0xF5, 0, 0, 0x20], 1, 4, IndexMode::LocalU8PerMeshlet, &mut out_t),
        Err(QmshDecodeError::IndexOutOfBounds { .. })
    ));

    // 5. Truncated stream, trailing garbage, non-zero reserved bits, CRC bit flip
    let (hdr, len) = encode_qmsh_v2_block(&verts, &tris, vcount, tcount, layout, 1, CODEC_MODE_QMSH_GPU, 0, 0, IndexMode::BlockU16, DeltaMode::ZigZagByteDelta16, &mut scratch, &mut payload).unwrap();
    payload.truncate(len);
    let mut out_v = vec![0u8; verts.len()];
    let mut out_tri = vec![0u8; tris.len()];
    assert_eq!(decode_qmsh_v2_block(&hdr, &payload[..len - 1], &mut [], &mut out_v, &mut out_tri).unwrap_err(), QmshDecodeError::TruncatedStream);

    let mut trailing = payload.clone();
    trailing.push(0xAA);
    assert_eq!(decode_qmsh_v2_block(&hdr, &trailing, &mut [], &mut out_v, &mut out_tri).unwrap_err(), QmshDecodeError::TrailingBytes);

    let mut bad_res = hdr;
    bad_res.reserved = 1;
    assert_eq!(decode_qmsh_v2_block(&bad_res, &payload, &mut [], &mut out_v, &mut out_tri).unwrap_err(), QmshDecodeError::ReservedBitsNonZero);

    let mut bad_flags = hdr;
    bad_flags.codec_flags |= 0x0100;
    assert_eq!(decode_qmsh_v2_block(&bad_flags, &payload, &mut [], &mut out_v, &mut out_tri).unwrap_err(), QmshDecodeError::ReservedBitsNonZero);

    let mut bad_crc = hdr;
    bad_crc.uncompressed_crc32c ^= 1;
    assert_eq!(decode_qmsh_v2_block(&bad_crc, &payload, &mut [], &mut out_v, &mut out_tri).unwrap_err(), QmshDecodeError::PayloadCrcMismatch);
}

#[test]
fn float_attribute_helpers_and_hillis_steele_parity() {
    let n = [0.3f32, -0.5, 0.8124];
    let dec8 = oct_decode_snorm8x2(oct_encode_snorm8x2(n));
    let dec16 = oct_decode_snorm16x2(oct_encode_snorm16x2(n));
    assert!((dec8[0] - n[0]).abs() < 0.03 && (dec16[0] - n[0]).abs() < 0.002);

    let q = [0.5f32, -0.5, 0.5, 0.5];
    let uq = unpack_smallest3_quat(pack_smallest3_quat(q));
    assert!(q.iter().zip(&uq).all(|(a, b)| (a - b).abs() < 0.005));

    let c = [2.5f32, 0.75, 1.25];
    let uc = unpack_shared_exp_rgb(pack_shared_exp_rgb(c));
    assert!(c.iter().zip(&uc).all(|(a, b)| (a - b).abs() < 0.05));

    let d: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 250, 251, 252, 253, 0, 1, 2, 3];
    let hs = hillis_steele_prefix_sum_u8(d, 7);
    let mut acc = 7u8;
    for i in 0..16 {
        acc = acc.wrapping_add(d[i]);
        assert_eq!(hs[i], acc);
    }
}

#[test]
fn zstd_rejects_crafted_oob_rle_fse_symbols_and_bad_headers() {
    let mut scratch = vec![0u8; qmsh_zstd_scratch_needed(16)];
    let mut out = vec![0u8; 64];

    for (modes, sym) in [(0x40u8, 36u8), (0x10u8, 29u8), (0x04u8, 53u8)] {
        let blk = [0x21u8, 0x41, 0x01, modes, sym, 0x01];
        let bh = 1u32 | (2u32 << 1) | ((blk.len() as u32) << 3);
        let mut frame = Vec::new();
        frame.extend_from_slice(&ZSTD_MAGIC.to_le_bytes());
        frame.extend_from_slice(&[0x20, 16]); // single_seg=1, fcs=1B (16)
        frame.extend_from_slice(&bh.to_le_bytes()[..3]);
        frame.extend_from_slice(&blk);
        assert_eq!(
            zstd_decompress_bounded(&frame, 16, &mut scratch, &mut out).unwrap_err(),
            QmshDecodeError::ZstdDecodeFailed,
        );
    }

    // dict_flag != 0 rejected
    let mut dict_frame = Vec::new();
    dict_frame.extend_from_slice(&ZSTD_MAGIC.to_le_bytes());
    dict_frame.extend_from_slice(&[0x21, 0x00, 0x01, 0x00, 0x00]);
    assert_eq!(
        zstd_decompress_bounded(&dict_frame, 16, &mut scratch, &mut out).unwrap_err(),
        QmshDecodeError::ZstdDecodeFailed,
    );

    // single_seg with fcs_flag != 0 and declared_fcs > window_cap rejected
    let mut fcs_frame = Vec::new();
    fcs_frame.extend_from_slice(&ZSTD_MAGIC.to_le_bytes());
    fcs_frame.push(0x60); // single_seg=1, fcs_flag=1 (2B FCS)
    fcs_frame.extend_from_slice(&(2000u16 - 256).to_le_bytes());
    fcs_frame.extend_from_slice(&[0x01, 0x00, 0x00]);
    assert!(matches!(
        zstd_decompress_bounded(&fcs_frame, 10, &mut scratch, &mut out),
        Err(QmshDecodeError::WindowLogOutOfRange(_)),
    ));

    // bsize > ZSTD_MAX_BLOCK_SIZE (128 KiB) rejected
    let mut big_blk = Vec::new();
    big_blk.extend_from_slice(&ZSTD_MAGIC.to_le_bytes());
    big_blk.extend_from_slice(&[0x20, 16]);
    let bh_big = 1u32 | (((128 * 1024 + 1) as u32) << 3);
    big_blk.extend_from_slice(&bh_big.to_le_bytes()[..3]);
    assert_eq!(
        zstd_decompress_bounded(&big_blk, 16, &mut scratch, &mut out).unwrap_err(),
        QmshDecodeError::ZstdDecodeFailed,
    );
}

#[test]
fn zstd_multiblock_roundtrip_over_128kib() {
    let total = 140 * 1024usize;
    let mut src = Vec::with_capacity(total);
    for i in 0..total {
        let block_phase = (i / 64) as u8;
        let lane = (i % 64) as u8;
        src.push(lane.wrapping_mul(3).wrapping_add(block_phase & 0x07));
    }
    let mut scratch = vec![0u8; qmsh_zstd_scratch_needed(17)];
    let mut compressed = vec![0u8; total + 4096];
    let clen = zstd_compress_bounded(&src, 17, &mut scratch, &mut compressed)
        .expect("compress multi-block >128KiB");
    assert!(clen < total, "expected LZ77 compression across blocks: clen={clen}, total={total}");

    let mut restored = vec![0u8; total];
    let dlen = zstd_decompress_bounded(&compressed[..clen], 17, &mut scratch, &mut restored)
        .expect("decompress multi-block >128KiB");
    assert_eq!(dlen, total);
    assert_eq!(restored, src);
}

#[test]
fn short_scratch_and_trailing_alignment_output_too_small() {
    let layout = VertexLayout::Compact16B;
    let (verts, tris, vcount, tcount) = build_grid_mesh(4, 4, layout); // 16 verts * 16 B = 256 B
    let mut tiny_scratch = vec![0u8; verts.len() - 1];
    let mut payload = vec![0u8; 4096];
    assert_eq!(
        encode_qmsh_v2_block(
            &verts, &tris, vcount, tcount, layout, 1, CODEC_MODE_QMSH_GPU, 0,
            0, IndexMode::BlockU16, DeltaMode::ZigZagByteDelta16, &mut tiny_scratch, &mut payload,
        ).unwrap_err(),
        QmshDecodeError::ScratchTooSmall { need: verts.len(), got: verts.len() - 1 },
    );

    let mut scratch = vec![0u8; 64 * 1024];
    assert_eq!(
        encode_qmsh_v2_block(
            &verts, &tris, vcount, tcount, layout, 2, CODEC_MODE_QMSH_GPU, 0,
            0, IndexMode::BlockU16, DeltaMode::ZigZagByteDelta16, &mut scratch, &mut payload,
        ).unwrap_err(),
        QmshDecodeError::InvalidMeshletCount(2),
    );

    let (hdr, len) = encode_qmsh_v2_block(
        &verts, &tris, vcount, tcount, layout, 1, CODEC_MODE_QMSH_GPU, 0,
        0, IndexMode::BlockU16, DeltaMode::ZigZagByteDelta16, &mut scratch, &mut payload,
    ).unwrap();
    payload.truncate(len);

    let sec_hdr = QmshV2SectionHeader {
        magic: MAGIC_QMS2, version: QMSH_V2_VERSION, section_flags: 0,
        block_count: 1, total_meshlet_count: 1, total_vertex_count: vcount, total_triangle_count: tcount,
        aabb_min: [0.0; 3], aabb_max: [1.0; 3], dict_id_or_zero: 0, block_alignment_shift: 12,
        default_vertex_layout: layout as u8, reserved_u16: 0, directory_crc32c: 0, reserved_u32: 0,
    };
    let dir = QmshV2BlockDirEntry {
        byte_offset: 0, byte_length: 0, first_meshlet: 0, meshlet_count: 1,
        klod_tier: 0, codec_mode: CODEC_MODE_QMSH_GPU, bounds_sphere_f16: [0; 4], reserved: 0,
    };
    // Exact unaligned end fits, but trailing 4096-byte alignment padding overflows.
    let unaligned_end = 4096 + QMSH_V2_BLOCK_HEADER_SIZE + len;
    let mut short_sec = vec![0u8; unaligned_end];
    assert_eq!(
        encode_qmsh_v2_section(sec_hdr, &[(hdr, dir, &payload)], &mut short_sec).unwrap_err(),
        QmshDecodeError::OutputTooSmall { need: 8192, got: unaligned_end },
    );

    // klod_tier > 3 rejected in decode_qmsh_v2_block_range.
    let mut bad_dir = dir;
    bad_dir.klod_tier = 4;
    bad_dir.byte_length = (QMSH_V2_BLOCK_HEADER_SIZE + len) as u32;
    let mut blk_bytes = Vec::with_capacity(QMSH_V2_BLOCK_HEADER_SIZE + len);
    blk_bytes.extend_from_slice(&hdr.to_le_bytes());
    blk_bytes.extend_from_slice(&payload);
    let mut out_v = vec![0u8; verts.len()];
    let mut out_t = vec![0u8; tris.len()];
    assert_eq!(
        decode_qmsh_v2_block_range(&sec_hdr, &bad_dir, &blk_bytes, &mut [], &mut out_v, &mut out_t).unwrap_err(),
        QmshDecodeError::CountLimitExceeded,
    );
}
