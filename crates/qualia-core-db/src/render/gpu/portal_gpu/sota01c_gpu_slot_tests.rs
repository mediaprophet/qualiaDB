// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Offscreen Lavapipe GPU & residency regression tests for `SOTA-01C` (`M-1`, `M-2`, `ENF-08`).
//!
//! Covers:
//! (a) adding a `.10d` slot via `upsert_resident_slot_mesh` renders real pixels on GPU;
//! (b) swapping LOD on slot B mutates only slot B's GPU generation and pixels, preserving slot A;
//! (c) removing/evicting slots physically drops GPU buffers, reduces resident bytes, and clears pixels;
//! (d) live `SKL2` multi-regime rig advances GPU joint motors over `dt > 0` and dispatches exoskeletal compute.

use crate::container_10d::skeletal_section::{
    KinematicSolverRegime, SkeletalSectionPayload, Skl2JointDescriptorV2, SwingTwistConeLimits,
    SKL2_NONE_INDEX,
};
use crate::container_10d::{MaterialRecord, SubmeshRange};
use crate::render::assets::Mesh;
use crate::render::gpu::PortalGpu;
use crate::render::portal::slot_residency::{SlotMeshData, SlotPayload, SlotResidencyStore};
use crate::render::skeletal::GpuSkinMorphVertex;
use crate::render::telemetry::SystemTelemetry;

fn compiled_quad_10d(x0: f32, x1: f32, y0: f32, y1: f32, mat_id: u64, emissive: [f32; 3]) -> Vec<u8> {
    let mesh = Mesh {
        positions: vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        min: [x0, y0, 0.0],
        max: [x1, y1, 0.0],
    };
    let base = crate::render::compile_10d::compile_mesh_to_10d(&mesh).expect("compile quad 10d");
    let mut mat = MaterialRecord::legacy_default();
    mat.id = mat_id;
    mat.double_sided = true;
    mat.emissive = emissive;
    let ranges = [SubmeshRange { first_index: 0, index_count: 6, material_id: mat_id, semantic_id: mat_id }];
    crate::container_10d::attach_material_section(&base, &[mat], &ranges, 6).expect("attach MAT1")
}

fn upload_decoded_slot(gpu: &mut PortalGpu, slot_id: &str, m: &SlotMeshData) -> u64 {
    gpu.upsert_resident_slot_mesh(
        slot_id,
        &m.positions,
        &m.colors,
        &m.normals,
        &m.tangents,
        &m.uvs,
        Some(&m.skin_morph),
        &m.indices,
        &m.materials,
        &m.submesh_ranges,
        m.lod_level,
    )
    .expect("upload resident slot to GPU")
}

fn tri_payload(ox: f32, lod: u8) -> SlotPayload {
    let m = MaterialRecord::legacy_default();
    SlotPayload::Mesh(SlotMeshData {
        positions: vec![[ox, 0.0, 0.0], [ox + 1.0, 0.0, 0.0], [ox, 1.0, 0.0]],
        colors: vec![[1.0; 4]; 3],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        tangents: vec![[1.0, 0.0, 0.0, 1.0]; 3],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
        indices: vec![0, 1, 2],
        material_ids: vec![m.id],
        materials: vec![m],
        submesh_ranges: vec![SubmeshRange { first_index: 0, index_count: 3, material_id: m.id, semantic_id: 1 }],
        skin_morph: vec![GpuSkinMorphVertex::static_neutral(); 3],
        skl2_payload: None,
        lod_level: lod,
    })
}

fn count_channel_dominant_pixels(rgba: &[u8], channel: usize) -> usize {
    rgba.chunks_exact(4)
        .filter(|px| {
            let v = px[channel];
            let o1 = px[(channel + 1) % 3];
            let o2 = px[(channel + 2) % 3];
            v > 100 && v > o1.saturating_add(40) && v > o2.saturating_add(40)
        })
        .count()
}

#[test]
fn slot_residency_adding_and_swapping_slot_b_preserves_slot_a_generation_and_skeletal_time() {
    let mut s = SlotResidencyStore::new(1024 * 1024);
    let ha = s.add_asset_slot("slot-a", tri_payload(0.0, 0)).unwrap();
    assert!((s.advance_slot_skeletal_time("slot-a", 1.75).unwrap() - 1.75).abs() < 1e-12);
    let hb = s.add_asset_slot("slot-b", tri_payload(2.0, 1)).unwrap();
    assert_eq!(
        (s.handle("slot-a").unwrap().generation, s.slot_skeletal_time("slot-a"), hb.generation),
        (ha.generation, Some(1.75), 1)
    );
    let SlotPayload::Mesh(mut lod0) = tri_payload(2.0, 0) else { unreachable!() };
    lod0.positions.push([3.0, 1.0, 0.0]);
    lod0.colors.push([1.0; 4]);
    lod0.normals.push([0.0, 0.0, 1.0]);
    lod0.tangents.push([1.0, 0.0, 0.0, 1.0]);
    lod0.uvs.push([1.0, 1.0]);
    lod0.skin_morph.push(GpuSkinMorphVertex::static_neutral());
    lod0.indices.extend_from_slice(&[1, 3, 2]);
    lod0.submesh_ranges[0].index_count = 6;
    let delta = lod0.byte_size();
    s.swap_asset_lod("slot-b", SlotPayload::Mesh(lod0)).unwrap();
    assert_eq!(
        (s.handle("slot-a").unwrap().generation, s.slot_skeletal_time("slot-a"), s.handle("slot-b").unwrap().generation),
        (ha.generation, Some(1.75), 2)
    );
    assert_eq!((s.metrics().slots_added, s.metrics().slots_swapped, s.metrics().last_op_bytes_uploaded), (2, 1, delta));
}

#[test]
fn slot_residency_evict_lru_drops_real_resident_bytes_and_returns_evicted_ids() {
    let mut s = SlotResidencyStore::new(1024 * 1024);
    let ha = s.add_asset_slot("slot-a", tri_payload(0.0, 0)).unwrap();
    let hb = s.add_asset_slot("slot-b", tri_payload(2.0, 0)).unwrap();
    let hc = s.add_asset_slot("slot-c", tri_payload(4.0, 0)).unwrap();
    s.touch_slot("slot-a");
    assert_eq!(s.evict_lru_with_ids(1), (hb.resident_bytes, vec!["slot-b".to_string()]));
    assert_eq!(s.metrics().resident_bytes, ha.resident_bytes + hc.resident_bytes);
    assert!(s.handle("slot-b").is_none() && s.handle("slot-a").is_some());
}

#[test]
fn slot_residency_decode_10d_populates_non_empty_normals_tangents_materials_and_skl2_weights() {
    let base = compiled_quad_10d(-0.5, 0.5, -0.5, 0.5, 50, [0.4, 0.1, 0.1]);
    let j = Skl2JointDescriptorV2::new(
        9, SKL2_NONE_INDEX, SwingTwistConeLimits::default(),
        KinematicSolverRegime::ArticulatedRigidBodyDca, 240.0, 0.3, 0.5, 1.0, 0, 1, 220,
    );
    let skl2 = SkeletalSectionPayload::new(vec![j]).to_bytes_v2().unwrap();
    let mut buf = vec![0u8; base.len() + skl2.len() + 512];
    let n = crate::container_10d::skeletal_container::attach_skeletal_section_into(&base, &skl2, &mut buf).unwrap();
    let decoded = SlotPayload::Encoded10d { bytes: buf[..n].to_vec(), rgba: [0.8, 0.2, 0.1, 1.0], lod_level: 0 }
        .decode()
        .expect("decode SKL2 10d slot");
    assert_eq!((decoded.normals.len(), decoded.tangents.len(), decoded.skin_morph.len()), (4, 4, 4));
    assert!(decoded.skl2_payload.is_some() && !decoded.materials.is_empty());
    assert!((decoded.skin_morph[0].weights.iter().sum::<f32>() - 1.0).abs() < 1e-4);
}

#[test]
fn gpu_slot_add_renders_real_pixels_without_legacy_monolithic_mesh() {
    let Ok(mut gpu) = PortalGpu::new_offscreen(64, 64, 0) else { return; };
    gpu.set_clear_color(0.0, 0.0, 0.0, 1.0);
    gpu.set_camera_target(0.0, 0.0, 2.5, 0.0, 0.0, 0.0);

    let mut rgba = vec![0u8; gpu.required_rgba8_bytes()];
    gpu.render(0.0, &SystemTelemetry::default()).expect("render empty");
    gpu.read_rgba8_into(&mut rgba).expect("readback empty");
    assert_eq!(count_channel_dominant_pixels(&rgba, 0), 0);

    let red_10d = compiled_quad_10d(-0.8, 0.8, -0.8, 0.8, 10, [0.95, 0.05, 0.05]);
    let decoded = SlotPayload::Encoded10d { bytes: red_10d, rgba: [1.0, 0.1, 0.1, 1.0], lod_level: 0 }
        .decode()
        .expect("decode red quad");
    assert_eq!(upload_decoded_slot(&mut gpu, "slot-red", &decoded), 1);
    assert!(!gpu.has_mesh(), "monolithic mesh remains untouched");
    assert_eq!(gpu.resident_slot_count(), 1);
    assert!(gpu.resident_slot_bytes() > 0);

    gpu.render(0.1, &SystemTelemetry::default()).expect("render slot-red");
    gpu.read_rgba8_into(&mut rgba).expect("readback slot-red");
    let red_px = count_channel_dominant_pixels(&rgba, 0);
    assert!(red_px > 50, "resident GPU slot must render visible red pixels (got {red_px})");
}

#[test]
fn gpu_slot_lod_swap_mutates_only_target_slot_generation_and_updates_pixels() {
    let Ok(mut gpu) = PortalGpu::new_offscreen(64, 64, 0) else { return; };
    gpu.set_clear_color(0.0, 0.0, 0.0, 1.0);
    gpu.set_camera_target(0.0, 0.0, 3.0, 0.0, 0.0, 0.0);

    let slot_a = SlotPayload::Encoded10d {
        bytes: compiled_quad_10d(-1.0, -0.1, -0.7, 0.7, 21, [0.95, 0.05, 0.05]),
        rgba: [1.0, 0.1, 0.1, 1.0], lod_level: 0,
    }.decode().unwrap();
    let slot_b_lod1 = SlotPayload::Encoded10d {
        bytes: compiled_quad_10d(0.1, 1.0, -0.7, 0.7, 22, [0.05, 0.95, 0.05]),
        rgba: [0.1, 1.0, 0.1, 1.0], lod_level: 1,
    }.decode().unwrap();
    assert_eq!(upload_decoded_slot(&mut gpu, "slot-a", &slot_a), 1);
    assert_eq!(upload_decoded_slot(&mut gpu, "slot-b", &slot_b_lod1), 1);

    // Swap ONLY slot-b to LOD 0 (blue). Slot A must stay at generation 1.
    let slot_b_lod0 = SlotPayload::Encoded10d {
        bytes: compiled_quad_10d(0.1, 1.0, -0.7, 0.7, 23, [0.05, 0.1, 0.95]),
        rgba: [0.1, 0.15, 1.0, 1.0], lod_level: 0,
    }.decode().unwrap();
    assert_eq!(upload_decoded_slot(&mut gpu, "slot-b", &slot_b_lod0), 2);
    assert_eq!(gpu.resident_slot_generation("slot-a"), Some(1));
    assert_eq!(gpu.resident_slot_generation("slot-b"), Some(2));
    assert_eq!(gpu.resident_slot_lod("slot-b"), Some(0));

    let mut rgba = vec![0u8; gpu.required_rgba8_bytes()];
    gpu.render(0.2, &SystemTelemetry::default()).expect("render swapped slots");
    gpu.read_rgba8_into(&mut rgba).expect("readback swapped slots");
    let red_px = count_channel_dominant_pixels(&rgba, 0);
    let blue_px = count_channel_dominant_pixels(&rgba, 2);
    assert!(red_px > 20 && blue_px > 20, "slot-a red ({red_px}) and swapped slot-b blue ({blue_px}) must both render");
}

#[test]
fn gpu_slot_remove_and_evict_physically_drops_buffers_reduces_vram_and_clears_pixels() {
    let Ok(mut gpu) = PortalGpu::new_offscreen(64, 64, 0) else { return; };
    gpu.set_clear_color(0.0, 0.0, 0.0, 1.0);
    gpu.set_camera_target(0.0, 0.0, 2.5, 0.0, 0.0, 0.0);

    let s1 = SlotPayload::Encoded10d {
        bytes: compiled_quad_10d(-0.8, 0.8, -0.8, 0.8, 31, [0.95, 0.05, 0.05]),
        rgba: [1.0, 0.1, 0.1, 1.0], lod_level: 0,
    }.decode().unwrap();
    let s2 = SlotPayload::Encoded10d {
        bytes: compiled_quad_10d(-0.4, 0.4, -0.4, 0.4, 32, [0.05, 0.05, 0.95]),
        rgba: [0.1, 0.1, 1.0, 1.0], lod_level: 0,
    }.decode().unwrap();
    upload_decoded_slot(&mut gpu, "slot-1", &s1);
    upload_decoded_slot(&mut gpu, "slot-2", &s2);
    let bytes_two = gpu.resident_slot_bytes();
    assert_eq!(gpu.resident_slot_count(), 2);

    let freed1 = gpu.remove_resident_slot("slot-1");
    assert!(freed1 > 0 && gpu.resident_slot_bytes() < bytes_two);
    let freed2 = gpu.remove_resident_slot("slot-2");
    assert!(freed2 > 0 && gpu.resident_slot_bytes() == 0 && gpu.resident_slot_count() == 0);
    assert_eq!(gpu.resident_slots_evicted(), 2);

    let mut rgba = vec![0u8; gpu.required_rgba8_bytes()];
    gpu.render(0.3, &SystemTelemetry::default()).expect("render after eviction");
    gpu.read_rgba8_into(&mut rgba).expect("readback after eviction");
    assert_eq!(count_channel_dominant_pixels(&rgba, 0), 0);
    assert_eq!(count_channel_dominant_pixels(&rgba, 2), 0);
}

#[test]
fn gpu_skl2_live_actor_advances_joint_motors_and_dispatches_exoskeletal_compute() {
    let Ok(mut gpu) = PortalGpu::new_offscreen(64, 64, 0) else { return; };
    gpu.set_clear_color(0.0, 0.0, 0.0, 1.0);
    gpu.set_camera_target(0.0, 0.0, 3.0, 0.0, 0.5, 0.0);

    let limits = SwingTwistConeLimits::default();
    let regimes = [
        KinematicSolverRegime::ArticulatedRigidBodyDca,
        KinematicSolverRegime::CosseratRodContinuum,
        KinematicSolverRegime::ExoskeletalCuticleShell,
        KinematicSolverRegime::HydrostaticMuscularContinuum,
    ];
    let joints: Vec<_> = regimes.iter().enumerate().map(|(i, &reg)| {
        let parent = if i == 0 { SKL2_NONE_INDEX } else { (i - 1) as u16 };
        Skl2JointDescriptorV2::new((i + 1) as u64, parent, limits, reg, 260.0, 0.34, 0.30, 1.1, 0, 1, 230)
    }).collect();
    let skl2_bytes = SkeletalSectionPayload::new(joints).to_bytes_v2().unwrap();
    let base = compiled_quad_10d(-0.5, 0.5, 0.0, 1.2, 41, [0.9, 0.6, 0.2]);
    let mut container = vec![0u8; base.len() + skl2_bytes.len() + 512];
    let n = crate::container_10d::skeletal_container::attach_skeletal_section_into(&base, &skl2_bytes, &mut container).unwrap();

    let mut store = SlotResidencyStore::new(16 * 1024 * 1024);
    store.add_asset_slot("skl2-rig", SlotPayload::Encoded10d {
        bytes: container[..n].to_vec(), rgba: [0.9, 0.6, 0.2, 1.0], lod_level: 0,
    }).expect("admit SKL2 slot");
    let slot_mesh = store.slot_mesh("skl2-rig").expect("slot mesh");
    upload_decoded_slot(&mut gpu, "skl2-rig", slot_mesh);

    let total_joints = store.total_skl2_palette_joints();
    let actor0 = store.slot_skl2_actor("skl2-rig").expect("live SKL2 actor");
    assert!(gpu.stage_rig_motor_palette_slice_f64(actor0.gpu_joint_offset as usize, total_joints, actor0.skin_motors()));
    gpu.flush_rig_motor_palette();
    let motors_t0 = gpu.gpu_skin_motors()[..4].to_vec();
    assert!(gpu.gpu_skinning_active());

    for _ in 0..8 {
        assert!(store.step_all_skl2_actors(1.0 / 60.0).expect("step SKL2"));
    }
    let actor1 = store.slot_skl2_actor("skl2-rig").expect("live SKL2 actor");
    assert!(gpu.stage_rig_motor_palette_slice_f64(actor1.gpu_joint_offset as usize, total_joints, actor1.skin_motors()));
    gpu.flush_rig_motor_palette();
    let motors_t1 = gpu.gpu_skin_motors()[..4].to_vec();
    assert!(
        motors_t0.iter().zip(motors_t1.iter()).any(|(a, b)| a.r != b.r || a.d != b.d),
        "live SKL2 rig must advance GPU skinning motors over dt > 0"
    );
    if gpu.exoskeletal_cuticle_compute_available() {
        let hinges = actor1.build_exo_hinges_gpu();
        assert_eq!(gpu.dispatch_exoskeletal_cuticle_hinges(&hinges, 1.0 / 60.0).expect("exo dispatch"), 1);
    }
    gpu.render(0.4, &SystemTelemetry::default()).expect("render live SKL2 skinned slot");
}

#[test]
fn slot_instances_update_skips_mesh_dirty_short_circuits_unchanged_and_culls_empty() {
    use crate::render::portal::slot_residency::SlotTransform;

    let mut store = SlotResidencyStore::new(1024 * 1024);
    store.add_asset_slot("slot-a", tri_payload(0.0, 0)).unwrap();
    assert_eq!(store.dirty_slot_ids(), vec!["slot-a"]);
    store.mark_clean("slot-a");
    assert!(store.dirty_slot_ids().is_empty() && store.instance_dirty_slot_ids().is_empty());

    let xf = vec![SlotTransform { translation: [1.0, 2.0, 3.0], rotation: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] }];
    store.set_slot_instances("slot-a", xf.clone()).unwrap();
    assert!(store.dirty_slot_ids().is_empty());
    assert_eq!(store.instance_dirty_slot_ids(), vec!["slot-a"]);
    assert!(store.slot_instances_explicit("slot-a"));
    store.mark_instances_clean("slot-a");
    assert!(store.instance_dirty_slot_ids().is_empty());

    // Identical transform set must short-circuit with zero uploaded bytes and stay clean.
    store.set_slot_instances("slot-a", xf).unwrap();
    assert_eq!(store.metrics().last_op_bytes_uploaded, 0);
    assert!(store.dirty_slot_ids().is_empty() && store.instance_dirty_slot_ids().is_empty());

    let Ok(mut gpu) = PortalGpu::new_offscreen(64, 64, 0) else { return; };
    gpu.set_clear_color(0.0, 0.0, 0.0, 1.0);
    gpu.set_camera_target(0.0, 0.0, 2.5, 0.0, 0.0, 0.0);
    let red = SlotPayload::Encoded10d {
        bytes: compiled_quad_10d(-0.8, 0.8, -0.8, 0.8, 55, [0.95, 0.05, 0.05]),
        rgba: [1.0, 0.1, 0.1, 1.0], lod_level: 0,
    }.decode().unwrap();
    assert_eq!(upload_decoded_slot(&mut gpu, "slot-red", &red), 1);

    // Empty transform list must cull to 0 drawn instances (zero phantom identity draw).
    assert_eq!(gpu.set_resident_slot_instances_culled("slot-red", &[]).unwrap(), 0);
    let mut rgba = vec![0u8; gpu.required_rgba8_bytes()];
    gpu.render(0.1, &SystemTelemetry::default()).expect("render culled slot");
    gpu.read_rgba8_into(&mut rgba).expect("readback culled slot");
    assert_eq!(count_channel_dominant_pixels(&rgba, 0), 0);

    // Re-populating instances restores visible pixels without re-uploading mesh (generation stays 1).
    let identity = [([0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0])];
    assert_eq!(gpu.set_resident_slot_instances_culled("slot-red", &identity).unwrap(), 1);
    assert_eq!(gpu.resident_slot_generation("slot-red"), Some(1));
    gpu.render(0.2, &SystemTelemetry::default()).expect("render restored slot");
    gpu.read_rgba8_into(&mut rgba).expect("readback restored slot");
    assert!(count_channel_dominant_pixels(&rgba, 0) > 50);
}
