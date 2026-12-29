// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
use super::*;

fn build_classic_tiff(le: bool, tags: &[(u16, u16, u32, [u8; 4])], payload: &[u8], payload_off: usize) -> Vec<u8> {
    let mut tif = vec![0u8; payload_off + payload.len()];
    tif[..4].copy_from_slice(if le { &TIFF_LE_CLASSIC } else { &TIFF_BE_CLASSIC });
    let w32 = |v: u32| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    let w16 = |v: u16| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    tif[4..8].copy_from_slice(&w32(8));
    tif[8..10].copy_from_slice(&w16(tags.len() as u16));
    for (i, &(tag, ft, cnt, val)) in tags.iter().enumerate() {
        let p = 10 + i * 12;
        tif[p..p + 2].copy_from_slice(&w16(tag));
        tif[p + 2..p + 4].copy_from_slice(&w16(ft));
        tif[p + 4..p + 8].copy_from_slice(&w32(cnt));
        tif[p + 8..p + 12].copy_from_slice(&val);
    }
    tif[payload_off..payload_off + payload.len()].copy_from_slice(payload);
    tif
}

fn short_val_with_garbage(le: bool, v: u16) -> [u8; 4] {
    let b = if le { v.to_le_bytes() } else { v.to_be_bytes() };
    [b[0], b[1], 0xDE, 0xAD]
}

fn long_val(le: bool, v: u32) -> [u8; 4] {
    if le { v.to_le_bytes() } else { v.to_be_bytes() }
}

fn short_val(le: bool, v: u16) -> [u8; 4] {
    let b = if le { v.to_le_bytes() } else { v.to_be_bytes() };
    [b[0], b[1], 0, 0]
}

#[test]
fn detects_and_decodes_tiff_rgb_and_packbits() {
    let pixels = [255u8, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
    let mut packed = vec![11u8];
    packed.extend_from_slice(&pixels);
    let tags = [
        (256, 4, 1, long_val(true, 2)),
        (257, 4, 1, long_val(true, 2)),
        (258, 3, 1, short_val(true, 8)),
        (259, 3, 1, short_val(true, 32773)),
        (262, 3, 1, short_val(true, 2)),
        (273, 4, 1, long_val(true, 150)),
        (277, 3, 1, short_val(true, 3)),
        (279, 4, 1, long_val(true, packed.len() as u32)),
    ];
    let tif = build_classic_tiff(true, &tags, &packed, 150);

    assert_eq!(detect_tiff_or_jp2_mime(&tif), Some("image/tiff"));
    let (w, h, rgba) = decode_tiff_to_rgba8(&tif, 16).unwrap();
    assert_eq!((w, h), (2, 2));
    assert_eq!(rgba, [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255]);
    assert_eq!(decode_tiff_to_rgba8(&tif, 2), Err(TiffJp2Error::BudgetExceeded));
}

#[test]
fn decodes_short_typed_rows_per_strip_and_tile_tags_le_and_be() {
    let pixels = [10u8, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120];
    for le in [true, false] {
        let tags = [
            (256, 3, 1, short_val_with_garbage(le, 2)),
            (257, 3, 1, short_val_with_garbage(le, 2)),
            (258, 3, 1, short_val(le, 8)),
            (259, 3, 1, short_val(le, 1)),
            (262, 3, 1, short_val(le, 2)),
            (273, 4, 1, long_val(le, 160)),
            (277, 3, 1, short_val(le, 3)),
            (278, 3, 1, short_val_with_garbage(le, 2)),
            (279, 4, 1, long_val(le, pixels.len() as u32)),
        ];
        let tif = build_classic_tiff(le, &tags, &pixels, 160);
        let (w, h, rgba) = decode_tiff_to_rgba8(&tif, 16).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(rgba, [10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 100, 110, 120, 255]);
    }
    // Tiled with SHORT tags 322/323 containing garbage in upper 16 bits.
    let tags = [
        (256, 4, 1, long_val(false, 2)),
        (257, 4, 1, long_val(false, 2)),
        (258, 3, 1, short_val(false, 8)),
        (259, 3, 1, short_val(false, 1)),
        (262, 3, 1, short_val(false, 2)),
        (277, 3, 1, short_val(false, 3)),
        (322, 3, 1, short_val_with_garbage(false, 2)),
        (323, 3, 1, short_val_with_garbage(false, 2)),
        (324, 4, 1, long_val(false, 160)),
        (325, 4, 1, long_val(false, pixels.len() as u32)),
    ];
    let tif = build_classic_tiff(false, &tags, &pixels, 160);
    assert_eq!(decode_tiff_to_rgba8(&tif, 16).unwrap().2, [10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 100, 110, 120, 255]);
}

#[test]
fn decodes_predictor_2_for_8bit_and_16bit_le_and_be() {
    // 2x1 8-bit RGB: pixel 0 = (100, 50, 200), pixel 1 = (120, 40, 250) -> deltas (20, 246, 50).
    let p8 = [100u8, 50, 200, 20, 246, 50];
    let tags8 = [
        (256, 4, 1, long_val(true, 2)),
        (257, 4, 1, long_val(true, 1)),
        (258, 3, 1, short_val(true, 8)),
        (259, 3, 1, short_val(true, 1)),
        (262, 3, 1, short_val(true, 2)),
        (273, 4, 1, long_val(true, 160)),
        (277, 3, 1, short_val(true, 3)),
        (279, 4, 1, long_val(true, p8.len() as u32)),
        (317, 3, 1, short_val(true, 2)),
    ];
    let tif8 = build_classic_tiff(true, &tags8, &p8, 160);
    assert_eq!(decode_tiff_to_rgba8(&tif8, 8).unwrap().2, [100, 50, 200, 255, 120, 40, 250, 255]);

    // 2x1 16-bit RGB (LE and BE): pixel 0 = (0x01F0, 0x1020, 0x8000), pixel 1 = (0x0210, 0x0FF0, 0x8100).
    // Note low-byte carry on R (0xF0 + 0x20 = 0x110 -> high byte becomes 0x02) and borrow on G.
    let s0 = [0x01F0u16, 0x1020, 0x8000];
    let s1 = [0x0210u16, 0x0FF0, 0x8100];
    let diffs = [s0[0], s0[1], s0[2], s1[0].wrapping_sub(s0[0]), s1[1].wrapping_sub(s0[1]), s1[2].wrapping_sub(s0[2])];
    for le in [true, false] {
        let mut payload = Vec::with_capacity(12);
        for d in diffs {
            payload.extend_from_slice(&(if le { d.to_le_bytes() } else { d.to_be_bytes() }));
        }
        let tags16 = [
            (256, 4, 1, long_val(le, 2)),
            (257, 4, 1, long_val(le, 1)),
            (258, 3, 1, short_val(le, 16)),
            (259, 3, 1, short_val(le, 1)),
            (262, 3, 1, short_val(le, 2)),
            (273, 4, 1, long_val(le, 160)),
            (277, 3, 1, short_val(le, 3)),
            (279, 4, 1, long_val(le, payload.len() as u32)),
            (317, 3, 1, short_val(le, 2)),
        ];
        let tif16 = build_classic_tiff(le, &tags16, &payload, 160);
        assert_eq!(decode_tiff_to_rgba8(&tif16, 8).unwrap().2, [0x01, 0x10, 0x80, 255, 0x02, 0x0F, 0x81, 255]);
    }
}

#[test]
fn rejects_unsupported_predictors_malformed_arrays_and_budgets_fail_closed() {
    let payload = [0u8; 12];
    for pred in [3u16, 99u16] {
        let tags = [
            (256, 4, 1, long_val(true, 2)),
            (257, 4, 1, long_val(true, 2)),
            (258, 3, 1, short_val(true, 8)),
            (259, 3, 1, short_val(true, 1)),
            (262, 3, 1, short_val(true, 2)),
            (273, 4, 1, long_val(true, 160)),
            (277, 3, 1, short_val(true, 3)),
            (279, 4, 1, long_val(true, 12)),
            (317, 3, 1, short_val(true, pred)),
        ];
        let tif = build_classic_tiff(true, &tags, &payload, 160);
        assert_eq!(decode_tiff_to_rgba8(&tif, 16), Err(TiffJp2Error::UnsupportedFormat));
    }

    // 4x4 tiled with 2x2 tiles requires 4 chunks, but only 1 offset/count provided.
    let short_tiles = [
        (256, 4, 1, long_val(true, 4)),
        (257, 4, 1, long_val(true, 4)),
        (258, 3, 1, short_val(true, 8)),
        (259, 3, 1, short_val(true, 1)),
        (262, 3, 1, short_val(true, 2)),
        (277, 3, 1, short_val(true, 3)),
        (322, 3, 1, short_val(true, 2)),
        (323, 3, 1, short_val(true, 2)),
        (324, 4, 1, long_val(true, 160)),
        (325, 4, 1, long_val(true, 12)),
    ];
    let tif_tiles = build_classic_tiff(true, &short_tiles, &payload, 160);
    assert_eq!(decode_tiff_to_rgba8(&tif_tiles, 32), Err(TiffJp2Error::Truncated));

    // Crafted huge samples_per_pixel and tile dimensions must fail closed with BudgetExceeded.
    let huge_spp = [
        (256, 4, 1, long_val(true, 4)),
        (257, 4, 1, long_val(true, 4)),
        (258, 3, 1, short_val(true, 16)),
        (259, 3, 1, short_val(true, 1)),
        (273, 4, 1, long_val(true, 160)),
        (277, 3, 1, short_val(true, 65535)),
        (279, 4, 1, long_val(true, 12)),
    ];
    let tif_spp = build_classic_tiff(true, &huge_spp, &payload, 160);
    assert_eq!(decode_tiff_to_rgba8(&tif_spp, 32), Err(TiffJp2Error::BudgetExceeded));

    let huge_tile = [
        (256, 4, 1, long_val(true, 2)),
        (257, 4, 1, long_val(true, 2)),
        (258, 3, 1, short_val(true, 8)),
        (259, 3, 1, short_val(true, 1)),
        (277, 3, 1, short_val(true, 3)),
        (322, 4, 1, long_val(true, 65535)),
        (323, 4, 1, long_val(true, 65535)),
        (324, 4, 1, long_val(true, 160)),
        (325, 4, 1, long_val(true, 12)),
    ];
    let tif_tile = build_classic_tiff(true, &huge_tile, &payload, 160);
    assert_eq!(decode_tiff_to_rgba8(&tif_tile, 32), Err(TiffJp2Error::BudgetExceeded));
    assert_eq!(decode_tiff_to_rgba8_with_budget(&tif_tiles, 32, 4), Err(TiffJp2Error::BudgetExceeded));
}

#[test]
fn inspects_jp2_container_and_geojp2_flag() {
    let mut jp2 = JP2_SIGNATURE.to_vec();
    let mut ihdr = vec![0u8; 22];
    ihdr[..4].copy_from_slice(&22u32.to_be_bytes());
    ihdr[4..8].copy_from_slice(b"ihdr");
    ihdr[8..12].copy_from_slice(&12u32.to_be_bytes());
    ihdr[12..16].copy_from_slice(&16u32.to_be_bytes());
    ihdr[16..18].copy_from_slice(&3u16.to_be_bytes());
    ihdr[18] = 7;
    jp2.extend_from_slice(&((8 + ihdr.len()) as u32).to_be_bytes());
    jp2.extend_from_slice(b"jp2h");
    jp2.extend_from_slice(&ihdr);
    jp2.extend_from_slice(&((8 + 16) as u32).to_be_bytes());
    jp2.extend_from_slice(b"uuid");
    jp2.extend_from_slice(&GEOJP2_UUID);

    assert_eq!(detect_tiff_or_jp2_mime(&jp2), Some("image/jp2"));
    let info = inspect_jp2_or_j2k_texture(&jp2).unwrap();
    assert_eq!((info.width, info.height, info.components), (16, 12, 3));
    assert!(info.is_jp2_container && info.has_geojp2);
}
