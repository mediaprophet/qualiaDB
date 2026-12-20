//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Single unmodified `.hmc` Master builder & decoder for WP-SOTA-17
//! (`multi_tier_h0_h1_h3_h5_parity`): packages a 4096x4096 tiled KTX2 SVT megatexture,
//! MAT5 extended optical materials, Cornell red/green/white GI bounce room, and a
//! high-density subdivided clearcoated chrome hero sphere with a watertight `MSHL` v2
//! meshlet Cluster DAG inside ONE immutable `.hmc` bundle.

use super::meshlet_probe::compute_smooth_normals;
use super::{repeat_linear_sampler, write_rgba8_png};
use etalon_render::texture_codec::{
    build_svt_ktx2_from_mips, downsample_rgba8_level_into, CpuTextureMipSemantic, Ktx2ColorSpace,
    SvtPyramidSpec,
};
use qualia_core_db::bundle::{BundleReader, BundleWriter};
use qualia_core_db::container_10d::{
    attach_material_section, attach_meshlet_dag_v2_section, build_watertight_mshl_v2_dag,
    read_material_section_into, read_meshlet_dag_v2_section, MaterialRecord, MshlV2Dag,
    OpacityMode, SubmeshRange,
};
use qualia_core_db::render::asset_package::{
    resolve_hmc_svt_texture_resource, svt_texture_hmc_key,
};
use qualia_core_db::render::assets::Mesh;
use qualia_core_db::render::compile_10d::compile_mesh_to_10d;
use qualia_core_db::render::gpu::{PortalGpu, SceneLightGpu};
use qualia_core_db::render::svt_runtime::SvtTextureSource;
use sha2::{Digest, Sha256};
use std::path::Path;

pub const MASTER_10D_KEY: &str = "scene/master_parity.10d";

pub struct SealedHmcParityMaster {
    pub hmc_bytes: Vec<u8>,
    pub master_sha256: [u8; 32],
    pub svt_digest: [u8; 32],
    pub svt_spec: SvtPyramidSpec,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub ranges: Vec<SubmeshRange>,
}

fn eval_stone_tile(u: f32, v: f32) -> [u8; 4] {
    let row = (v * 56.0).floor();
    let shift = if (row as i32) & 1 != 0 { 0.5 } else { 0.0 };
    let cu = (u * 48.0 + shift).fract();
    let cv = (v * 56.0).fract();
    let cell = ((u * 48.0 + shift).floor() as i32)
        .wrapping_mul(53)
        .wrapping_add((row as i32).wrapping_mul(97));
    let h = (((cell.wrapping_mul(1103515245).wrapping_add(12345)) >> 16) & 255) as f32 / 255.0;
    let edge = ((cu - 0.5).abs() * 2.0).max((cv - 0.5).abs() * 2.0);
    if edge > 0.88 {
        [72, 70, 66, 255]
    } else {
        let tone = 0.78 + 0.28 * h;
        let grain = ((u * 640.0).sin() * (v * 720.0).cos() * 0.5 + 0.5) * 14.0;
        [
            (176.0 * tone + grain).clamp(48.0, 238.0) as u8,
            (166.0 * tone + grain * 0.95).clamp(48.0, 234.0) as u8,
            (152.0 * tone + grain * 0.90).clamp(46.0, 228.0) as u8,
            255,
        ]
    }
}

fn build_4096_svt_ktx2() -> (SvtPyramidSpec, Vec<u8>) {
    let spec = SvtPyramidSpec::new(4096, 4096, 128, 1, 1, Ktx2ColorSpace::Srgb).unwrap();
    let base_n = 512u32;
    let mut base512 = vec![0u8; (base_n * base_n * 4) as usize];
    for y in 0..base_n {
        let v = y as f32 / base_n as f32;
        for x in 0..base_n {
            let u = x as f32 / base_n as f32;
            let i = ((y * base_n + x) * 4) as usize;
            base512[i..i + 4].copy_from_slice(&eval_stone_tile(u, v));
        }
    }
    let mut chain = vec![(base_n, base512)];
    while chain.last().unwrap().0 > 1 {
        let (pw, prev) = chain.last().unwrap();
        let cw = (*pw / 2).max(1);
        let mut next = vec![0u8; (cw * cw * 4) as usize];
        downsample_rgba8_level_into(prev, *pw, *pw, CpuTextureMipSemantic::Color, &mut next)
            .expect("downsample linear stone mip");
        chain.push((cw, next));
    }
    let mut mips = Vec::with_capacity(usize::from(spec.mip_count));
    for mip in 0..spec.mip_count {
        let (mw, mh) = spec.mip_dimensions(mip);
        let (src_dim, src_buf) = if usize::from(mip) < chain.len() {
            &chain[usize::from(mip)]
        } else {
            chain.last().unwrap()
        };
        let mut buf = vec![0u8; (mw as usize) * (mh as usize) * 4];
        for y in 0..mh as usize {
            let sy = y % (*src_dim as usize);
            let srow = sy * (*src_dim as usize) * 4;
            let drow = y * (mw as usize) * 4;
            if mw >= *src_dim {
                let reps = (mw / *src_dim) as usize;
                let span = (*src_dim as usize) * 4;
                for r in 0..reps {
                    buf[drow + r * span..drow + (r + 1) * span]
                        .copy_from_slice(&src_buf[srow..srow + span]);
                }
            } else {
                let exact_idx = (chain.len() - 1).saturating_sub(mw.trailing_zeros() as usize);
                let (edim, ebuf) = &chain[exact_idx];
                let ey = y.min((*edim as usize) - 1);
                let span = (mw as usize) * 4;
                let erow = ey * (*edim as usize) * 4;
                buf[drow..drow + span].copy_from_slice(&ebuf[erow..erow + span]);
            }
        }
        mips.push(buf);
    }
    let refs: Vec<&[u8]> = mips.iter().map(Vec::as_slice).collect();
    let bytes = build_svt_ktx2_from_mips(&spec, &refs).expect("encode 4096x4096 SVT KTX2");
    (spec, bytes)
}

#[derive(Default)]
struct ParityGeo {
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    tris: Vec<[u32; 3]>,
    cohorts: Vec<u32>,
    ranges: Vec<SubmeshRange>,
}

impl ParityGeo {
    fn quad(&mut self, corners: [[f32; 3]; 4], uv: f32, slot: u32) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&corners);
        self.uvs
            .extend_from_slice(&[[0.0, 0.0], [uv, 0.0], [uv, uv], [0.0, uv]]);
        self.tris
            .extend_from_slice(&[[base, base + 1, base + 2], [base, base + 2, base + 3]]);
        self.cohorts.extend_from_slice(&[slot, slot]);
    }

    fn sphere(&mut self, center: [f32; 3], radius: f32, rings: u32, segs: u32, slot: u32) {
        let base = self.positions.len() as u32;
        let stride = segs + 1;
        for r in 0..=rings {
            let v = r as f32 / rings as f32;
            let (sp, cp) = (
                (v * std::f32::consts::PI).sin(),
                (v * std::f32::consts::PI).cos(),
            );
            for s in 0..=segs {
                let u = s as f32 / segs as f32;
                let th = u * std::f32::consts::TAU;
                self.positions.push([
                    center[0] + radius * sp * th.cos(),
                    center[1] + radius * cp,
                    center[2] + radius * sp * th.sin(),
                ]);
                self.uvs.push([u, v]);
            }
        }
        // Outward-facing CCW winding: (i1 - i0) x (i2 - i0) points along +outward normal.
        for r in 0..rings {
            for s in 0..segs {
                let i0 = base + r * stride + s;
                let (i1, i2) = (i0 + 1, i0 + stride);
                self.tris
                    .extend_from_slice(&[[i0, i1, i2], [i1, i2 + 1, i2]]);
                self.cohorts.extend_from_slice(&[slot, slot]);
            }
        }
    }

    fn finish_range(&mut self, first_index: u32, material_id: u64) {
        self.ranges.push(SubmeshRange {
            first_index,
            index_count: (self.tris.len() * 3) as u32 - first_index,
            material_id,
            semantic_id: material_id,
        });
    }
}

fn build_parity_materials(svt_digest: [u8; 32]) -> Vec<MaterialRecord> {
    let mut floor = MaterialRecord::legacy_default();
    floor.id = 1;
    floor.base_color = [1.0, 1.0, 1.0, 1.0];
    floor.base_color_texture = svt_digest;
    floor.texture_samplers[0] = repeat_linear_sampler();
    floor.roughness = 0.72;
    floor.clearcoat_weight = 0.12;
    floor.clearcoat_roughness = 0.20;
    floor.opacity_mode = OpacityMode::Opaque;

    let mut red = MaterialRecord::legacy_default();
    red.id = 2;
    red.base_color = [0.88, 0.07, 0.05, 1.0];
    red.roughness = 0.85;
    red.sheen_color = [0.45, 0.12, 0.10];
    red.sheen_roughness = 0.45;
    red.opacity_mode = OpacityMode::Opaque;

    let mut green = MaterialRecord::legacy_default();
    green.id = 3;
    green.base_color = [0.07, 0.78, 0.11, 1.0];
    green.roughness = 0.85;
    green.sheen_color = [0.12, 0.42, 0.15];
    green.sheen_roughness = 0.45;
    green.opacity_mode = OpacityMode::Opaque;

    let mut white = MaterialRecord::legacy_default();
    white.id = 4;
    white.base_color = [0.86, 0.86, 0.86, 1.0];
    white.roughness = 0.90;
    white.opacity_mode = OpacityMode::Opaque;

    let mut chrome = MaterialRecord::legacy_default();
    chrome.id = 5;
    chrome.base_color = [0.88, 0.90, 0.94, 1.0];
    chrome.metallic = 0.92;
    chrome.roughness = 0.12;
    chrome.clearcoat_weight = 0.70;
    chrome.clearcoat_roughness = 0.06;
    chrome.clearcoat_ior = 1.5;
    chrome.opacity_mode = OpacityMode::Opaque;

    vec![floor, red, green, white, chrome]
}

/// Seals ONE immutable `.hmc` Master containing the 4096x4096 SVT KTX2 pyramid and
/// `.10d` container with MAT5 materials + watertight MSHL v2 meshlet Cluster DAG.
pub fn build_sealed_hmc_parity_master() -> SealedHmcParityMaster {
    let (svt_spec, ktx2_bytes) = build_4096_svt_ktx2();
    let svt_digest: [u8; 32] = Sha256::digest(&ktx2_bytes).into();
    let mats = build_parity_materials(svt_digest);
    let mut g = ParityGeo::default();

    // Slot 0: SVT stone floor & 3D stone pedestal (exercises 4096 SVT mip progression H0..H5).
    let f0 = 0u32;
    g.quad(
        [
            [-2.4, 0.0, 2.2],
            [2.4, 0.0, 2.2],
            [2.4, 0.0, -2.4],
            [-2.4, 0.0, -2.4],
        ],
        0.12,
        0,
    );
    for face in [
        [
            [-0.72, 0.0, 0.37],
            [0.72, 0.0, 0.37],
            [0.72, 0.36, 0.37],
            [-0.72, 0.36, 0.37],
        ],
        [
            [-0.72, 0.36, 0.37],
            [0.72, 0.36, 0.37],
            [0.72, 0.36, -1.07],
            [-0.72, 0.36, -1.07],
        ],
        [
            [-0.72, 0.0, -1.07],
            [-0.72, 0.0, 0.37],
            [-0.72, 0.36, 0.37],
            [-0.72, 0.36, -1.07],
        ],
        [
            [0.72, 0.0, 0.37],
            [0.72, 0.0, -1.07],
            [0.72, 0.36, -1.07],
            [0.72, 0.36, 0.37],
        ],
    ] {
        g.quad(face, 0.04, 0);
    }
    g.finish_range(f0, 1);

    // Slot 1: Left Cornell Red Wall.
    let f1 = (g.tris.len() * 3) as u32;
    g.quad(
        [
            [-2.4, 0.0, 2.2],
            [-2.4, 0.0, -2.4],
            [-2.4, 3.2, -2.4],
            [-2.4, 3.2, 2.2],
        ],
        1.0,
        1,
    );
    g.finish_range(f1, 2);

    // Slot 2: Right Cornell Green Wall.
    let f2 = (g.tris.len() * 3) as u32;
    g.quad(
        [
            [2.4, 0.0, -2.4],
            [2.4, 0.0, 2.2],
            [2.4, 3.2, 2.2],
            [2.4, 3.2, -2.4],
        ],
        1.0,
        2,
    );
    g.finish_range(f2, 3);

    // Slot 3: Matte White Back Bounce Wall + Ceiling.
    let f3 = (g.tris.len() * 3) as u32;
    g.quad(
        [
            [-2.4, 0.0, -2.4],
            [2.4, 0.0, -2.4],
            [2.4, 3.2, -2.4],
            [-2.4, 3.2, -2.4],
        ],
        1.0,
        3,
    );
    g.quad(
        [
            [-2.4, 3.2, -2.4],
            [2.4, 3.2, -2.4],
            [2.4, 3.2, 2.2],
            [-2.4, 3.2, 2.2],
        ],
        1.0,
        3,
    );
    g.finish_range(f3, 4);

    // Slot 4: High-density subdivided MAT5 clearcoated chrome sphere (MSHL v2 LOD + H5 RT).
    let f4 = (g.tris.len() * 3) as u32;
    g.sphere([0.0, 1.15, -0.35], 0.78, 32, 48, 4);
    g.finish_range(f4, 5);

    let ParityGeo {
        positions,
        uvs,
        tris,
        cohorts: tri_cohorts,
        ranges,
    } = g;
    let normals = compute_smooth_normals(&positions, &tris);
    let indices: Vec<u32> = tris.iter().flat_map(|t| t.iter().copied()).collect();

    let mut dag = build_watertight_mshl_v2_dag(&positions, &tris, &tri_cohorts, 96)
        .expect("build watertight MSHL v2 parity DAG");
    for c in &mut dag.clusters {
        c.material_slot = c.cohort_id;
    }

    let raw_mesh = Mesh {
        positions: positions.clone(),
        triangles: tris,
        min: [-2.4, 0.0, -2.4],
        max: [2.4, 3.2, 2.2],
    };
    let base_10d = compile_mesh_to_10d(&raw_mesh).expect("compile base parity .10d");
    let with_mat5 = attach_material_section(&base_10d, &mats, &ranges, indices.len() as u32)
        .expect("attach MAT5");
    let sealed_10d = attach_meshlet_dag_v2_section(&with_mat5, &dag).expect("attach MSHL v2");

    let mut writer = BundleWriter::new();
    writer
        .add_file(
            svt_texture_hmc_key(&svt_digest),
            "image/ktx2",
            ktx2_bytes,
            None,
        )
        .expect("add 4096 SVT KTX2 to .hmc Master");
    writer
        .add_file(MASTER_10D_KEY, "application/x-qualia-10d", sealed_10d, None)
        .expect("add sealed MAT5+MSHLv2 .10d to .hmc Master");
    let hmc_bytes = writer.build().expect("seal immutable .hmc Master");
    let master_sha256: [u8; 32] = Sha256::digest(&hmc_bytes).into();

    SealedHmcParityMaster {
        hmc_bytes,
        master_sha256,
        svt_digest,
        svt_spec,
        positions,
        normals,
        uvs,
        indices,
        ranges,
    }
}

/// Loads geometry, MAT5 materials, MSHL v2 DAG, and 4096 SVT KTX2 directly from the immutable `.hmc`.
pub fn load_parity_master_into_gpu(
    gpu: &mut PortalGpu,
    master: &SealedHmcParityMaster,
) -> MshlV2Dag {
    let reader = BundleReader::parse(&master.hmc_bytes).expect("parse immutable .hmc Master");
    let svt_res = resolve_hmc_svt_texture_resource(&reader, &master.svt_digest)
        .expect("resolve 4096 SVT KTX2 from .hmc Master");
    let raw_10d = reader
        .get(MASTER_10D_KEY)
        .expect("read master_parity.10d from .hmc Master");
    let dag = read_meshlet_dag_v2_section(raw_10d).expect("decode MSHL v2 DAG from .10d");

    let mut decoded_mats = vec![MaterialRecord::legacy_default(); 5];
    let mut decoded_ranges = master.ranges.clone();
    read_material_section_into(
        raw_10d,
        master.indices.len() as u32,
        &mut decoded_mats,
        &mut decoded_ranges,
    )
    .expect("decode MAT5 materials from .10d");

    gpu.set_sky_preset(0);
    gpu.set_lighting(0.28, 0.82, 0.50, 2.8, 0.55);
    gpu.set_camera_target(0.0, 0.08, 4.35, 0.0, 1.10, -0.35);
    gpu.set_scene_lights(&[SceneLightGpu::point(
        [0.0, 2.85, -0.4],
        9.0,
        [1.0, 0.96, 0.90],
        18.0,
    )]);

    gpu.register_svt_texture(
        SvtTextureSource::from_ktx2(master.svt_digest, svt_res.bytes.to_vec())
            .expect("create KTX2 SVT source"),
    )
    .expect("register 4096 SVT texture");

    let colors = vec![[1.0f32, 1.0, 1.0, 1.0]; master.positions.len()];
    gpu.upload_mesh_colored_with_frames_and_materials_and_uv0(
        &master.positions,
        &colors,
        Some(&master.normals),
        None,
        Some(&master.uvs),
        &master.indices,
        &decoded_mats,
        &decoded_ranges,
    )
    .expect("upload parity master mesh + MAT5");
    gpu.configure_meshlet_dag(&dag, 3)
        .expect("configure MSHL v2 DAG on PortalGpu");
    dag
}

/// Composes a 4-column x 3-row side-by-side comparison PNG (`[H0 | H1 | H3 | H5]` across
/// Beauty, LOD Heatmap, and Indirect AOVs).
pub fn write_parity_strip_png(out_path: &Path, tile_w: u32, tile_h: u32, rows: [&[Vec<u8>]; 3]) {
    let cols = 4u32;
    let strip_w = tile_w * cols;
    let strip_h = tile_h * 3;
    let mut out = vec![0u8; (strip_w * strip_h * 4) as usize];
    for (r_idx, row_imgs) in rows.iter().enumerate() {
        for (c_idx, img) in row_imgs.iter().enumerate().take(4) {
            for y in 0..tile_h {
                let dst_y = (r_idx as u32) * tile_h + y;
                let dst_x = (c_idx as u32) * tile_w;
                let src_off = (y * tile_w * 4) as usize;
                let dst_off = ((dst_y * strip_w + dst_x) * 4) as usize;
                let len = (tile_w * 4) as usize;
                out[dst_off..dst_off + len].copy_from_slice(&img[src_off..src_off + len]);
            }
        }
    }
    write_rgba8_png(out_path, strip_w, strip_h, &out);
}
