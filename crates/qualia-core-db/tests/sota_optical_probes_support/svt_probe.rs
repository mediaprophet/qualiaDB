//! WP-SOTA-13 TRUE GPU Sparse Virtual Texturing (SVT), KTX2/EXR Pyramid & GPU Mip-Feedback Probe.
//!
//! Renders an architectural stone corridor receding from 0.3 m to 32 m backed by a 4096x4096
//! tiled KTX2 SVT megatexture, an 8192x4096 UDIM 2x1 (`1001` & `1002`) on-demand
//! ProceduralTileCooker, and a lossless 16-bit HALF OpenEXR 2.0 layer packaged inside a single
//! immutable `.hmc` bundle across Anvil tiers H0 (512), H3 (4096), and H5 (16384) via real GPU
//! `textureLoad` indirection page tables and gutter-padded physical page atlases.

#[path = "svt_probe_scene.rs"]
mod scene;

use super::probes::upload_scene;
use super::{non_black_pixel_fraction, write_rgba8_png};
use etalon_render::texture_codec::{
    decode_exr_half_rgba, encode_exr_half_rgba_tiled, f16_bits_to_f32, f32_to_f16_bits,
    parse_svt_ktx2_spec, AnvilSvtTier, Ktx2ColorSpace, SvtPyramidSpec,
};
use qualia_core_db::bundle::{BundleReader, BundleWriter};
use qualia_core_db::render::asset_package::{
    exr_texture_hmc_key, resolve_hmc_exr_texture_resource, resolve_hmc_svt_texture_resource,
    svt_texture_hmc_key,
};
use qualia_core_db::render::gpu::{AovOutputMode, PortalGpu, RenderPassTrace};
use qualia_core_db::render::portal_load_textures::{ingest_portal_texture, PortalTextureIngest};
use qualia_core_db::render::svt_runtime::SvtTextureSource;
use qualia_core_db::render::telemetry::SystemTelemetry;
use scene::{
    build_4096_stone_svt_ktx2, build_corridor_scene, configure_corridor_camera, StoneDagTileCooker,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Runs the WP-SOTA-13 SVT KTX2/EXR/DAG streaming & GPU mip-feedback probe across H0/H3/H5.
pub fn run_svt_mip_feedback_probe(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, RenderPassTrace) {
    // 1. Build genuine 4096x4096 tiled KTX2 pyramid + lossless 16-bit HALF OpenEXR 2.0 layer.
    let (ktx2_spec, ktx2_bytes) = build_4096_stone_svt_ktx2();
    let ktx2_digest: [u8; 32] = Sha256::digest(&ktx2_bytes).into();

    let hdr_samples = [0.0f32, 0.125, 0.5, 1.0, 2.5, 6.25, 14.5, 1.0];
    let mut exr_bits = Vec::with_capacity(64 * 64 * 4);
    for i in 0..(64 * 64 * 4) {
        exr_bits.push(f32_to_f16_bits(hdr_samples[i % hdr_samples.len()]));
    }
    let exr_bytes =
        encode_exr_half_rgba_tiled(64, 64, 32, 32, &exr_bits).expect("encode 16-bit HALF EXR");
    let exr_digest: [u8; 32] = Sha256::digest(&exr_bytes).into();

    // Package both into an immutable HMC bundle under canonical WP-SOTA-13 paths.
    let mut writer = BundleWriter::new();
    writer
        .add_file(
            svt_texture_hmc_key(&ktx2_digest),
            "image/ktx2",
            ktx2_bytes,
            None,
        )
        .expect("add SVT KTX2 to HMC");
    writer
        .add_file(
            exr_texture_hmc_key(&exr_digest),
            "image/x-exr",
            exr_bytes,
            None,
        )
        .expect("add EXR to HMC");
    let hmc_master = writer.build().expect("seal SVT+EXR HMC master");
    let master_sha256_before: [u8; 32] = Sha256::digest(&hmc_master).into();

    // Resolve and verify both assets from the immutable HMC master.
    let reader = BundleReader::parse(&hmc_master).expect("parse SVT HMC");
    let svt_res =
        resolve_hmc_svt_texture_resource(&reader, &ktx2_digest).expect("resolve SVT KTX2");
    assert_eq!(parse_svt_ktx2_spec(svt_res.bytes).unwrap(), ktx2_spec);
    let exr_res = resolve_hmc_exr_texture_resource(&reader, &exr_digest).expect("resolve EXR");
    let exr_decoded = decode_exr_half_rgba(exr_res.bytes).expect("decode 16-bit HALF EXR");
    let exr_max_abs_err = exr_bits
        .iter()
        .zip(exr_decoded.rgba16f_bits.iter())
        .map(|(&a, &b)| (f16_bits_to_f32(a) - f16_bits_to_f32(b)).abs())
        .fold(0.0f32, f32::max);
    assert_eq!(
        exr_max_abs_err, 0.0,
        "16-bit HALF EXR must round-trip losslessly"
    );
    assert!(matches!(
        ingest_portal_texture(Some("image/x-exr"), exr_res.bytes).expect("portal ingest EXR"),
        PortalTextureIngest::Rgba8(_)
    ));
    // Verify EXR linear-space box-filtered SVT mip source construction.
    let exr_svt_src =
        SvtTextureSource::from_exr_half(exr_digest, exr_res.bytes, 64, Ktx2ColorSpace::Linear)
            .expect("build linear EXR SVT mip pyramid");
    assert_eq!(exr_svt_src.spec().color_space, Ktx2ColorSpace::Linear);

    // 2. Build 8192x4096 UDIM 2x1 on-demand ProceduralTileCooker source for walls & H5 tier test.
    let udim_spec = SvtPyramidSpec::new(8192, 4096, 128, 2, 1, Ktx2ColorSpace::Srgb).unwrap();
    let dag_cooked_counter = Arc::new(AtomicU64::new(0));
    let dag_min_mip = Arc::new(AtomicU64::new(u64::from(u8::MAX)));
    let dag_digest: [u8; 32] = Sha256::digest(b"wp-sota-13-stone-corridor-udim-dag-v1").into();

    let mut renderer = PortalGpu::new_offscreen(width, height, 0).expect("SVT corridor renderer");
    configure_corridor_camera(&mut renderer);
    renderer
        .register_svt_texture(
            SvtTextureSource::from_ktx2(ktx2_digest, svt_res.bytes.to_vec())
                .expect("register 4096 KTX2 SVT"),
        )
        .expect("register KTX2 SVT source");
    renderer
        .register_svt_texture(
            SvtTextureSource::from_procedural_dag(
                dag_digest,
                udim_spec,
                Arc::new(StoneDagTileCooker::new(
                    Arc::clone(&dag_cooked_counter),
                    Arc::clone(&dag_min_mip),
                )),
            )
            .expect("register 8192x4096 UDIM DAG SVT"),
        )
        .expect("register DAG SVT source");

    let corridor = build_corridor_scene(ktx2_digest, dag_digest);
    upload_scene(&mut renderer, &corridor).expect("upload SVT corridor scene under strict mode");

    // 3. Execute Anvil Tier H0 (max_virtual_dim = 512, 4x4 = 16 atlas slots) on immutable master.
    dag_min_mip.store(u64::from(u8::MAX), Ordering::Relaxed);
    renderer.set_svt_tier(AnvilSvtTier::H0);
    renderer
        .render(0.0, &SystemTelemetry::default())
        .expect("render SVT H0");
    let h0_tel = renderer.last_svt_telemetry();
    let h0_trace = renderer.last_pass_trace().clone();
    let h0_udim_min_mip = dag_min_mip.load(Ordering::Relaxed);
    assert_eq!(h0_tel.svt_tier_max_dim, 512);
    assert_eq!(h0_tel.svt_atlas_capacity_slots, 16);
    assert!(
        h0_tel.svt_min_mip >= 3 && h0_udim_min_mip >= 4,
        "H0 must clamp 4096/8192 master to <= 512px (min_mip={}, udim_mip={})",
        h0_tel.svt_min_mip,
        h0_udim_min_mip
    );
    assert!(
        h0_tel.svt_resident_tiles > 0 && h0_tel.svt_resident_tiles < h0_tel.svt_total_virtual_tiles
    );

    // 4. Execute Anvil Tier H3 (max_virtual_dim = 4096, 12x12 = 144 atlas slots).
    dag_min_mip.store(u64::from(u8::MAX), Ordering::Relaxed);
    renderer.set_svt_tier(AnvilSvtTier::H3);
    renderer
        .render(0.0, &SystemTelemetry::default())
        .expect("render SVT H3");
    let h3_tel = renderer.last_svt_telemetry();
    let h3_reqs = renderer.last_svt_feedback_requests().to_vec();
    let h3_trace = renderer.last_pass_trace().clone();
    let h3_udim_min_mip = dag_min_mip.load(Ordering::Relaxed);
    assert_eq!(h3_tel.svt_tier_max_dim, 4096);
    assert_eq!(h3_tel.svt_atlas_capacity_slots, 144);
    assert!(
        h3_udim_min_mip >= 1,
        "H3 (max_dim=4096) must clamp 8192x4096 UDIM wall to mip >= 1, got {h3_udim_min_mip}"
    );

    let raw_min_mip = h3_reqs.iter().map(|r| r.requested_mip).min().unwrap_or(99);
    let raw_max_mip = h3_reqs.iter().map(|r| r.requested_mip).max().unwrap_or(0);
    assert!(
        raw_min_mip == 0 && raw_max_mip >= 4,
        "GPU mip-feedback must span Mip 0 (near) through Mip 4+ (far): min={raw_min_mip} max={raw_max_mip}"
    );
    assert!(
        h3_tel.svt_min_mip < h0_tel.svt_min_mip && h3_udim_min_mip < h0_udim_min_mip,
        "H3 must admit finer mips than H0: h3={}/{} h0={}/{}",
        h3_tel.svt_min_mip,
        h3_udim_min_mip,
        h0_tel.svt_min_mip,
        h0_udim_min_mip
    );

    // 5. Execute Anvil Tier H5 (max_virtual_dim = 16384, 20x20 = 400 atlas slots) & capture visual PNGs.
    let cooked_before_h5 = dag_cooked_counter.load(Ordering::Relaxed);
    dag_min_mip.store(u64::from(u8::MAX), Ordering::Relaxed);
    renderer.set_svt_tier(AnvilSvtTier::H5);
    let beauty = renderer
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &SystemTelemetry::default())
        .expect("render SVT H5 beauty");
    let h5_tel = renderer.last_svt_telemetry();
    let h5_trace = renderer.last_pass_trace().clone();
    let cooked_during_h5 = dag_cooked_counter.load(Ordering::Relaxed) - cooked_before_h5;
    let h5_udim_min_mip = dag_min_mip.load(Ordering::Relaxed);
    let albedo = renderer
        .render_aov_rgba8(AovOutputMode::Albedo, 0.0, &SystemTelemetry::default())
        .expect("render SVT H5 albedo");
    let lod_heatmap = renderer
        .render_aov_rgba8(AovOutputMode::LodHeatmap, 0.0, &SystemTelemetry::default())
        .expect("render SVT H5 lod_heatmap");

    write_rgba8_png(&out_dir.join("svt_beauty.png"), width, height, &beauty);
    write_rgba8_png(&out_dir.join("svt_albedo.png"), width, height, &albedo);
    write_rgba8_png(
        &out_dir.join("svt_lod_heatmap.png"),
        width,
        height,
        &lod_heatmap,
    );
    assert!(non_black_pixel_fraction(&beauty) > 0.50);
    assert!(non_black_pixel_fraction(&lod_heatmap) > 0.40);

    // Must-Fix #1 guard: ZERO pixels in left or right foreground walls may drop to coarse_tail
    // (cobalt mip >= 5) under H5.
    let fg_margin = (width / 8).max(16) as usize;
    let mut fg_cobalt_left = 0u32;
    let mut fg_cobalt_right = 0u32;
    for y in 0..height as usize {
        for x in 0..fg_margin {
            let p = (y * width as usize + x) * 4;
            let (r, g, b) = (lod_heatmap[p], lod_heatmap[p + 1], lod_heatmap[p + 2]);
            if b > r.saturating_mul(2) && u16::from(b) * 10 > u16::from(g) * 14 && b > 40 {
                fg_cobalt_left += 1;
            }
        }
        for x in (width as usize - fg_margin)..(width as usize) {
            let p = (y * width as usize + x) * 4;
            let (r, g, b) = (lod_heatmap[p], lod_heatmap[p + 1], lod_heatmap[p + 2]);
            if b > r.saturating_mul(2) && u16::from(b) * 10 > u16::from(g) * 14 && b > 40 {
                fg_cobalt_right += 1;
            }
        }
    }
    assert_eq!(
        (fg_cobalt_left, fg_cobalt_right),
        (0, 0),
        "Foreground walls must have zero coarse_tail (mip >= 5) fallback pixels under H5: left={fg_cobalt_left}, right={fg_cobalt_right}"
    );

    assert_eq!(h5_tel.svt_tier_max_dim, 16_384);
    assert_eq!(h5_tel.svt_atlas_capacity_slots, 400);
    // Strict H0 < H3 < H5 progression on the exact same immutable 8192x4096 UDIM master!
    assert!(
        h5_udim_min_mip < h3_udim_min_mip && h3_udim_min_mip < h0_udim_min_mip,
        "Expected strict H5 < H3 < H0 UDIM min mip progression: H5={h5_udim_min_mip} H3={h3_udim_min_mip} H0={h0_udim_min_mip}"
    );
    assert!(
        h0_tel.svt_bytes_streamed < h3_tel.svt_bytes_streamed
            && h3_tel.svt_bytes_streamed < h5_tel.svt_bytes_streamed,
        "Expected strict H0 < H3 < H5 bytes streamed: H0={} H3={} H5={}",
        h0_tel.svt_bytes_streamed,
        h3_tel.svt_bytes_streamed,
        h5_tel.svt_bytes_streamed
    );
    assert!(
        cooked_during_h5 > 0 && cooked_during_h5 < udim_spec.total_virtual_tiles(),
        "ProceduralTileCooker must cook sparsely on-demand: cooked={cooked_during_h5} total={}",
        udim_spec.total_virtual_tiles()
    );

    // Must-Fix #4 lifecycle guards:
    // (a) Re-registering an existing digest deduplicates its vtex_id without leaking slots.
    let re_id = renderer
        .register_svt_texture(
            SvtTextureSource::from_ktx2(ktx2_digest, svt_res.bytes.to_vec()).unwrap(),
        )
        .expect("deduplicated SVT re-registration");
    assert_eq!(re_id, 1, "re-registering same digest must reuse vtex_id=1");
    // (b) Authored emissive_texture + SVT base_color_texture MUST fail closed!
    let mut conflicting = build_corridor_scene(ktx2_digest, dag_digest);
    conflicting.materials[0].emissive_texture = [0xAB; 32];
    assert!(
        upload_scene(&mut renderer, &conflicting).is_err(),
        "SVT + authored emissive_texture must fail closed instead of clobbering emissive_map"
    );
    // (c) clear_svt_textures() cleanly rebinds existing SVT mesh materials back to resident textures
    // and zeroes svt_params without re-uploading the mesh!
    let green_2x2 = [24u8, 215, 48, 255].repeat(4);
    renderer
        .upload_resident_texture_rgba8(
            ktx2_digest,
            qualia_core_db::render::gpu::TextureColorSpace::Srgb,
            2,
            2,
            &green_2x2,
        )
        .expect("upload green resident fallback for floor");
    renderer
        .upload_resident_texture_rgba8(
            dag_digest,
            qualia_core_db::render::gpu::TextureColorSpace::Srgb,
            2,
            2,
            &green_2x2,
        )
        .expect("upload green resident fallback for wall");
    renderer.clear_svt_textures();
    let cleared_albedo = renderer
        .render_aov_rgba8(AovOutputMode::Albedo, 0.0, &SystemTelemetry::default())
        .expect("render cleanly after clear_svt_textures()");
    assert!(
        renderer
            .last_pass_trace()
            .find_pass("svt_mip_feedback")
            .is_none(),
        "svt_mip_feedback must not execute after clear_svt_textures()"
    );
    let floor_px = ((height as usize - 16) * width as usize + (width as usize / 2)) * 4;
    assert!(
        cleared_albedo[floor_px + 1] > cleared_albedo[floor_px].saturating_add(40)
            && cleared_albedo[floor_px + 1] > cleared_albedo[floor_px + 2].saturating_add(40),
        "cleared SVT material must rebind to resident green texture, got {:?}",
        &cleared_albedo[floor_px..floor_px + 4]
    );

    // Verify pass-trace reachability, strict zero-fallback cleanliness, and master immutability.
    for tr in [&h0_trace, &h3_trace, &h5_trace] {
        assert!(tr.strict_no_fallback && tr.fallback_counters.is_clean());
        assert!(
            tr.find_pass("svt_mip_feedback")
                .is_some_and(|p| p.draws > 0),
            "svt_mip_feedback pass must execute with draws > 0"
        );
    }
    let master_sha256_after: [u8; 32] = Sha256::digest(&hmc_master).into();
    assert_eq!(master_sha256_before, master_sha256_after);

    let metrics = json!({
        "status": "pass_wp_sota_13",
        "viewport": [width, height],
        "gpu_indirection_mode": "textureLoad_emissive_to_guttered_physical_atlas",
        "master_hmc_sha256_immutable": true,
        "master_hmc_sha256": hex::encode(master_sha256_after),
        "ktx2_4096_virtual_tiles": ktx2_spec.total_virtual_tiles(),
        "udim_8192x4096_virtual_tiles": udim_spec.total_virtual_tiles(),
        "exr_16bit_half_max_abs_err": exr_max_abs_err,
        "gpu_feedback_raw_mip_range": [raw_min_mip, raw_max_mip],
        "gpu_feedback_deduplicated_requests_h3": h3_reqs.len(),
        "procedural_dag_tiles_cooked_h5": cooked_during_h5,
        "tiers": {
            "H0": {
                "max_virtual_dim": h0_tel.svt_tier_max_dim,
                "atlas_capacity_slots": h0_tel.svt_atlas_capacity_slots,
                "requested_tiles": h0_tel.svt_requested_tiles,
                "resident_tiles": h0_tel.svt_resident_tiles,
                "total_virtual_tiles": h0_tel.svt_total_virtual_tiles,
                "bytes_streamed": h0_tel.svt_bytes_streamed,
                "clamped_mip_range": [h0_tel.svt_min_mip, h0_tel.svt_max_mip],
                "udim_8192_cooked_min_mip": h0_udim_min_mip,
            },
            "H3": {
                "max_virtual_dim": h3_tel.svt_tier_max_dim,
                "atlas_capacity_slots": h3_tel.svt_atlas_capacity_slots,
                "requested_tiles": h3_tel.svt_requested_tiles,
                "resident_tiles": h3_tel.svt_resident_tiles,
                "total_virtual_tiles": h3_tel.svt_total_virtual_tiles,
                "bytes_streamed": h3_tel.svt_bytes_streamed,
                "clamped_mip_range": [h3_tel.svt_min_mip, h3_tel.svt_max_mip],
                "udim_8192_cooked_min_mip": h3_udim_min_mip,
            },
            "H5": {
                "max_virtual_dim": h5_tel.svt_tier_max_dim,
                "atlas_capacity_slots": h5_tel.svt_atlas_capacity_slots,
                "requested_tiles": h5_tel.svt_requested_tiles,
                "resident_tiles": h5_tel.svt_resident_tiles,
                "total_virtual_tiles": h5_tel.svt_total_virtual_tiles,
                "bytes_streamed": h5_tel.svt_bytes_streamed,
                "clamped_mip_range": [h5_tel.svt_min_mip, h5_tel.svt_max_mip],
                "udim_8192_cooked_min_mip": h5_udim_min_mip,
            }
        },
        "strict_no_fallback": h5_trace.strict_no_fallback,
        "fallback_counters_clean": h5_trace.fallback_counters.is_clean(),
    });
    (metrics, h5_trace)
}
