// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Live stateful `SKL2` biomechanical runtime actor, deterministic anatomical rest-pose
//! resolution (landmark-pinned + canonical joint-name offsets, zero hash jitter), vertex
//! skinning weight binding, and multi-regime solver integration (`SOTA-01C`, `REQ-RIG-01`).

use crate::container_10d::skeletal_section::{
    ActuationPathwayRecord, KinematicSolverRegime, SkeletalSectionPayload, Skl2JointDescriptorV2,
    SKL2_NONE_INDEX,
};
use crate::render::skeletal::{GpuSkinMotor32, Motor, SkeletalError};
use etalon_render::skeletal::{self as es, CoupledMobilityFractureSummary, ExoHingeGpu};

pub const MAX_SKL2_GPU_PALETTE_JOINTS: usize = 4_096;

/// Evaluated single-frame `SKL2` rig palette and coupled biomechanical risk summary.
pub struct Skl2EvaluatedFrame {
    pub motors: Vec<Motor>,
    pub gpu_motors: Vec<GpuSkinMotor32>,
    pub morph_weights: Vec<f32>,
    pub risk_summary: CoupledMobilityFractureSummary,
}

#[path = "skl2_rest_pose.rs"]
mod skl2_rest_pose;
pub use skl2_rest_pose::{build_skl2_skin_morph_vertices, compute_rest_world_joint_positions};

fn pathway_for_joint<'a>(skl2: &'a SkeletalSectionPayload, ji: usize, j: &Skl2JointDescriptorV2) -> Option<&'a ActuationPathwayRecord> {
    if j.actuation_pathway_index != SKL2_NONE_INDEX {
        if let Some(p) = skl2.actuation_pathways.get(usize::from(j.actuation_pathway_index)) { return Some(p); }
    }
    let idx = ji as u16;
    skl2.actuation_pathways.iter().find(|p| p.insertion_joint == idx || p.origin_joint == idx)
}

/// Live per-frame `SKL2` biomechanical runtime actor driving GPU PGA dual-quaternion skinning.
#[derive(Clone, Debug)]
pub struct Skl2RuntimeActor {
    pub organ_id_hash: u64,
    pub root_joint_hash: u64,
    pub start_vertex: u32,
    pub vertex_count: u32,
    pub gpu_joint_offset: u16,
    pub payload: SkeletalSectionPayload,
    pub elapsed_s: f64,
    rest_local_offsets: Vec<[f64; 3]>,
    inverse_bind_motors: Vec<Motor>,
    dca_nodes: Vec<es::DcaBodyNode>,
    rod_nodes: Vec<es::CosseratNode>,
    rod_elems: Vec<es::CosseratElement>,
    exo_sclerites: Vec<es::CuticleSclerite>,
    exo_hinges: Vec<es::BicondylarHinge>,
    exo_hyd: Vec<es::HemolymphHydraulics>,
    exo_apodemes: Vec<es::ApodemeActuator>,
    vbd_verts: Vec<es::VbdVertex>,
    vbd_tets: Vec<es::VbdTetElement>,
    world_motors: Vec<Motor>,
    skin_motors: Vec<Motor>,
    gpu_motors: Vec<GpuSkinMotor32>,
    morph_weights: Vec<f32>,
    risk_summary: CoupledMobilityFractureSummary,
}

impl Skl2RuntimeActor {
    /// Parameterizes all active solvers from the `SKL2` joint tree, authored mesh landmarks, and pathways.
    pub fn new_with_mesh(
        payload: SkeletalSectionPayload,
        organ_id_hash: u64,
        start_vertex: u32,
        vertex_count: u32,
        gpu_joint_offset: u16,
        positions: &[[f32; 3]],
        triangles: &[[u32; 3]],
    ) -> Result<Self, SkeletalError> {
        let n = payload.joints.len();
        if n == 0 || usize::from(gpu_joint_offset).saturating_add(n) > MAX_SKL2_GPU_PALETTE_JOINTS {
            return Err(SkeletalError::InvalidInput);
        }
        let root_joint_hash = payload.joints.iter().find(|j| j.parent_index == SKL2_NONE_INDEX)
            .or_else(|| payload.joints.first()).map_or(0, |j| j.joint_id);
        let rest_world_pos = compute_rest_world_joint_positions(&payload, positions, triangles);
        let mut rest_local_offsets = vec![[0.0f64; 3]; n];
        let (mut rest_world, mut inv_bind) = (vec![Motor::identity(); n], vec![Motor::identity(); n]);
        let mut dca_nodes = Vec::with_capacity(n.min(es::MAX_DCA_BODIES));
        let (mut rod_joints, mut exo_joints, mut vbd_joints) = (Vec::new(), Vec::new(), Vec::new());
        for (idx, j) in payload.joints.iter().enumerate() {
            let mass_kg = f64::from(j.segment_mass_kg.max(0.05));
            let rw = rest_world_pos[idx];
            let has_parent = j.parent_index != SKL2_NONE_INDEX && usize::from(j.parent_index) < idx;
            rest_local_offsets[idx] = if has_parent {
                let pw = rest_world_pos[usize::from(j.parent_index)];
                [rw[0] - pw[0], rw[1] - pw[1], rw[2] - pw[2]]
            } else { rw };
            rest_world[idx] = Motor::from_translation(rw[0], rw[1], rw[2]);
            inv_bind[idx] = rest_world[idx].conjugate().normalize();
            if idx < es::MAX_DCA_BODIES {
                let is_dca = matches!(
                    j.solver_regime().ok(),
                    Some(KinematicSolverRegime::ArticulatedRigidBodyDca)
                );
                let p = if is_dca { pathway_for_joint(&payload, idx, j) } else { None };
                let tau = p.map_or(0.0, |pw| (f64::from(pw.max_force_n.max(1.0)) * f64::from(pw.moment_arm_m.max(0.01)) * 0.15).clamp(-250.0, 250.0));
                let lc = payload.loop_closures.iter().find(|c| usize::from(c.joint_a) == idx || usize::from(c.joint_b) == idx);
                let mut node = es::DcaBodyNode::default();
                node.parent = has_parent.then_some(j.parent_index);
                node.parent_to_joint_origin_m = rest_local_offsets[idx];
                node.inertia.muscle_volume_m3 = (mass_kg / 1060.0).max(1e-5);
                node.tau = tau;
                node.synovial_stiffness = lc.map_or(1.5, |c| f64::from(c.stiffness_n_m.max(0.5)));
                node.synovial_damping = lc.map_or(0.35, |c| f64::from(c.damping_n_s_m.max(0.1)));
                dca_nodes.push(node);
            }
            match j.solver_regime().ok() {
                Some(KinematicSolverRegime::CosseratRodContinuum)
                | Some(KinematicSolverRegime::TurgorAuxinGrowth) => {
                    if rod_joints.len() + 1 < es::MAX_COSSERAT_NODES { rod_joints.push(idx); }
                }
                Some(KinematicSolverRegime::ExoskeletalCuticleShell) => {
                    if exo_joints.len() < es::MAX_EXO_SCLERITES { exo_joints.push(idx); }
                }
                Some(KinematicSolverRegime::HydrostaticMuscularContinuum) => {
                    if vbd_joints.len() < es::MAX_VBD_TETS && (vbd_joints.len() + 1) * 4 <= es::MAX_VBD_VERTICES { vbd_joints.push(idx); }
                }
                Some(KinematicSolverRegime::ArticulatedRigidBodyDca) | None => {}
            }
        }
        let (rod_nodes, rod_elems) = build_rod_state(&payload, &rod_joints);
        let (exo_sclerites, exo_hinges, exo_hyd, exo_apodemes) = build_exo_state(&payload, &exo_joints, &rest_world);
        let (vbd_verts, vbd_tets) = build_vbd_state(&payload, &vbd_joints)?;
        let morph_weights: Vec<f32> = payload.ssm_modes.iter().take(16).map(|m| m.eigenvalue.clamp(0.0, 1.0)).collect();
        let risk_summary = evaluate_rig_mobility_risk(&payload, &dca_nodes, &rest_world)?;
        let mut actor = Self {
            organ_id_hash, root_joint_hash, start_vertex, vertex_count, gpu_joint_offset, payload,
            elapsed_s: 0.0, rest_local_offsets, inverse_bind_motors: inv_bind, dca_nodes,
            rod_nodes, rod_elems, exo_sclerites, exo_hinges, exo_hyd, exo_apodemes,
            vbd_verts, vbd_tets, world_motors: rest_world, skin_motors: vec![Motor::identity(); n],
            gpu_motors: vec![GpuSkinMotor32::identity(); n], morph_weights, risk_summary,
        };
        actor.step(0.0)?;
        Ok(actor)
    }

    /// Backwards-compatible constructor using canonical / parent-relative offsets without a mesh.
    pub fn new(
        payload: SkeletalSectionPayload, organ_id_hash: u64, start_vertex: u32, vertex_count: u32, gpu_joint_offset: u16,
    ) -> Result<Self, SkeletalError> {
        Self::new_with_mesh(payload, organ_id_hash, start_vertex, vertex_count, gpu_joint_offset, &[], &[])
    }

    #[inline] pub fn joint_count(&self) -> usize { self.payload.joints.len() }
    #[inline] pub fn skin_motors(&self) -> &[Motor] { &self.skin_motors }
    #[inline] pub fn world_motors(&self) -> &[Motor] { &self.world_motors }
    #[inline] pub fn gpu_motors(&self) -> &[GpuSkinMotor32] { &self.gpu_motors }
    #[inline] pub fn morph_weights(&self) -> &[f32] { &self.morph_weights }
    #[inline] pub fn risk_summary(&self) -> CoupledMobilityFractureSummary { self.risk_summary }
    #[inline] pub fn rest_local_offsets(&self) -> &[[f64; 3]] { &self.rest_local_offsets }

    /// Packs live Regime III exoskeletal hinges for GPU compute dispatch (`ExoskeletalCuticlePipelineGpu`).
    pub fn build_exo_hinges_gpu(&self) -> Vec<ExoHingeGpu> {
        (0..self.exo_hinges.len()).filter_map(|i| {
            let ap_tau: f64 = self.exo_apodemes.iter().filter(|a| usize::from(a.hinge_idx) == i)
                .map(|a| a.action_sign * a.activation * a.pcsa_cm2 * a.specific_tension_n_per_cm2 * a.lever_arm_m).sum();
            es::build_exo_hinge_gpu(&self.exo_hinges[i], &self.exo_hyd[i], &self.exo_sclerites[i], ap_tau).ok()
        }).collect()
    }

    /// Steps all active biomechanical regimes by `dt_s` seconds and refreshes `skin_motors`/`gpu_motors`.
    pub fn step(&mut self, dt_s: f64) -> Result<(), SkeletalError> {
        if !dt_s.is_finite() || dt_s < 0.0 { return Err(SkeletalError::InvalidInput); }
        let step_dt = dt_s.min(0.05);
        if step_dt > 0.0 {
            self.elapsed_s += step_dt;
            let dca_n = self.dca_nodes.len();
            let has_dca = self.payload.joints.iter().take(dca_n).any(|j| {
                matches!(
                    j.solver_regime().ok(),
                    Some(KinematicSolverRegime::ArticulatedRigidBodyDca)
                )
            });
            if has_dca {
                let mut qdd = vec![0.0f64; dca_n];
                for (i, node) in self.dca_nodes.iter_mut().enumerate() {
                    let j = &self.payload.joints[i];
                    if !matches!(
                        j.solver_regime().ok(),
                        Some(KinematicSolverRegime::ArticulatedRigidBodyDca)
                    ) {
                        node.tau = 0.0;
                        node.qd = 0.0;
                        node.q = 0.0;
                        continue;
                    }
                    let mass_kg = f64::from(j.segment_mass_kg.max(0.05));
                    let len_m = f64::from(j.bone_length_m.max(0.05));
                    let d_posture = (mass_kg * len_m * 4.5).clamp(0.5, 40.0);
                    node.tau = match pathway_for_joint(&self.payload, i, j) {
                        Some(pw) => {
                            let drive = f64::from(pw.max_force_n.max(1.0)) * f64::from(pw.moment_arm_m.max(0.01)) * 0.15;
                            (drive - d_posture * node.qd).clamp(-250.0, 250.0)
                        }
                        None => {
                            let k_posture = (mass_kg * len_m * 18.0).clamp(1.0, 120.0);
                            (-k_posture * node.q - d_posture * node.qd).clamp(-250.0, 250.0)
                        }
                    };
                }
                let is_linear_chain = self.dca_nodes.iter().enumerate().all(|(i, nd)| {
                    if i == 0 { nd.parent.is_none() } else { nd.parent == Some((i - 1) as u16) }
                });
                if is_linear_chain {
                    es::solve_dca_parallel_chain_zero_heap(&self.dca_nodes, [0.0, -9.80665, 0.0], &mut qdd)?;
                } else {
                    es::solve_aba_zero_heap(&self.dca_nodes, [0.0, -9.80665, 0.0], &mut qdd)?;
                }
                for (i, node) in self.dca_nodes.iter_mut().enumerate() {
                    if !matches!(
                        self.payload.joints[i].solver_regime().ok(),
                        Some(KinematicSolverRegime::ArticulatedRigidBodyDca)
                    ) {
                        node.qd = 0.0;
                        node.q = 0.0;
                        continue;
                    }
                    let lim = f64::from(self.payload.joints[i].swing_twist.swing_z_rad.max(0.15));
                    node.qd = (node.qd + qdd[i].clamp(-25.0, 25.0) * step_dt) * 0.96;
                    node.q = (node.q + node.qd * step_dt).clamp(-lim, lim);
                }
            }
            if !self.rod_elems.is_empty() {
                es::step_cosserat_rod_zero_heap(&mut self.rod_nodes, &mut self.rod_elems, es::CosseratEnvironment::default(), step_dt.min(0.008))?;
            }
            if !self.exo_sclerites.is_empty() {
                let _ = es::step_exoskeletal_cuticle_zero_heap(&mut self.exo_sclerites, &mut self.exo_hinges, &mut self.exo_hyd, &self.exo_apodemes, step_dt.min(0.01))?;
            }
            if !self.vbd_tets.is_empty() {
                let _ = es::step_vbd_soft_tissue_zero_heap(&mut self.vbd_verts, &self.vbd_tets, [0.0, -9.80665, 0.0], step_dt.min(0.005), 2, 0.98)?;
            }
        }
        let (mut rod_c, mut exo_c, mut vbd_c) = (0usize, 0usize, 0usize);
        for (idx, j) in self.payload.joints.iter().enumerate() {
            let off = self.rest_local_offsets[idx];
            let pivot_t = Motor::from_translation(off[0], off[1], off[2]);
            let len_m = f64::from(j.bone_length_m.max(0.05));
            let local = match j.solver_regime().ok() {
                Some(KinematicSolverRegime::ArticulatedRigidBodyDca) => {
                    let (s, c) = (0.5 * self.dca_nodes.get(idx).map_or(0.0, |nd| nd.q)).sin_cos();
                    pivot_t.mul(&Motor::from_rotation_translation([c, 0.0, 0.0, s], [0.0, 0.0, 0.0])).normalize()
                }
                Some(KinematicSolverRegime::CosseratRodContinuum)
                | Some(KinematicSolverRegime::TurgorAuxinGrowth) => {
                    let q = self.rod_elems.get(rod_c).map_or([1.0, 0.0, 0.0, 0.0], |e| e.q);
                    rod_c += 1;
                    pivot_t.mul(&Motor::from_rotation_translation(q, [0.0, 0.0, 0.0])).normalize()
                }
                Some(KinematicSolverRegime::ExoskeletalCuticleShell) => {
                    let (s, c) = (0.5 * self.exo_hinges.get(exo_c).map_or(0.0, |h| h.theta_rad)).sin_cos();
                    exo_c += 1;
                    pivot_t.mul(&Motor::from_rotation_translation([c, s, 0.0, 0.0], [0.0, 0.0, 0.0])).normalize()
                }
                Some(KinematicSolverRegime::HydrostaticMuscularContinuum) => {
                    let (base_v, rest_s) = (vbd_c * 4, f64::from(j.bone_length_m.clamp(0.05, 1.5)));
                    vbd_c += 1;
                    let d = self.vbd_verts.get(base_v + 1).map_or([0.0; 3], |v| [
                        (v.pos[0] - rest_s).clamp(-len_m * 0.5, len_m * 0.5),
                        v.pos[1].clamp(-len_m * 0.5, len_m * 0.5),
                        v.pos[2].clamp(-len_m * 0.5, len_m * 0.5),
                    ]);
                    Motor::from_translation(off[0] + d[0], off[1] + d[1], off[2] + d[2])
                }
                None => pivot_t,
            };
            self.world_motors[idx] = if j.parent_index != SKL2_NONE_INDEX && usize::from(j.parent_index) < idx {
                self.world_motors[usize::from(j.parent_index)].mul(&local).normalize()
            } else { local };
            self.skin_motors[idx] = self.world_motors[idx].mul(&self.inverse_bind_motors[idx]).normalize();
            self.gpu_motors[idx] = GpuSkinMotor32::from_motor(&self.skin_motors[idx]);
        }
        self.risk_summary = evaluate_rig_mobility_risk(&self.payload, &self.dca_nodes, &self.world_motors)?;
        Ok(())
    }
}

fn build_rod_state(payload: &SkeletalSectionPayload, rod_joints: &[usize]) -> (Vec<es::CosseratNode>, Vec<es::CosseratElement>) {
    if rod_joints.is_empty() { return (Vec::new(), Vec::new()); }
    let f = &payload.joints[rod_joints[0]];
    let mut nodes = vec![es::CosseratNode { pos: [0.0; 3], mass: f64::from(f.segment_mass_kg.max(0.02)), radius_m: (f64::from(f.bone_length_m.max(0.04)) * 0.12).clamp(0.005, 0.25), pinned: true, ..Default::default() }];
    let (mut elems, mut y) = (Vec::with_capacity(rod_joints.len()), 0.0f64);
    for &ji in rod_joints {
        let j = &payload.joints[ji];
        let len_m = f64::from(j.bone_length_m.max(0.04));
        y += len_m;
        nodes.push(es::CosseratNode { pos: [0.0, y, 0.0], mass: f64::from(j.segment_mass_kg.max(0.02)), radius_m: (len_m * 0.12).clamp(0.005, 0.25), pinned: false, ..Default::default() });
        let (p, turgor) = (pathway_for_joint(payload, ji, j), matches!(j.solver_regime(), Ok(KinematicSolverRegime::TurgorAuxinGrowth)));
        let bk = (2.0 + f64::from(j.cortical_bmd_mg_cm3.max(0.0)) * 0.01).clamp(0.5, 40.0);
        elems.push(es::CosseratElement {
            rest_len: len_m, k_bend_twist: [bk, bk, bk * 0.7],
            cavity_pressure_pa: p.map_or(if turgor { 2_500.0 } else { 400.0 }, |pw| f64::from(pw.max_force_n.max(10.0)) * 15.0),
            auxin_concentration: if turgor { 0.35 } else { 0.0 }, gravitropic_gain: if turgor { 0.4 } else { 0.0 }, ..Default::default()
        });
    }
    (nodes, elems)
}

fn build_exo_state(
    payload: &SkeletalSectionPayload, exo_joints: &[usize], rest_world: &[Motor],
) -> (Vec<es::CuticleSclerite>, Vec<es::BicondylarHinge>, Vec<es::HemolymphHydraulics>, Vec<es::ApodemeActuator>) {
    let (mut sc, mut hg, mut hy, mut ap) = (Vec::with_capacity(exo_joints.len()), Vec::with_capacity(exo_joints.len()), Vec::with_capacity(exo_joints.len()), Vec::new());
    for (li, &ji) in exo_joints.iter().enumerate() {
        let j = &payload.joints[ji];
        let (len_m, mass_kg) = (f64::from(j.bone_length_m.max(0.02)), f64::from(j.segment_mass_kg.max(0.002)));
        let lp = (j.parent_index != SKL2_NONE_INDEX).then(|| exo_joints[..li].iter().position(|&p| p == usize::from(j.parent_index)).map(|p| p as u16)).flatten();
        sc.push(es::CuticleSclerite {
            parent: lp, thickness_mm: (len_m * 4.0).clamp(0.2, 4.0),
            sclerotization_ratio: (0.4 + 0.55 * f64::from(j.trabecular_bv_tv.clamp(0.0, 1.0))).clamp(0.1, 1.0),
            caco3_calcification_ratio: (f64::from(j.cortical_bmd_mg_cm3) / 600.0).clamp(0.05, 1.0),
            shell_mass_kg: mass_kg, effective_inertia_kg_m2: (mass_kg * len_m * len_m / 3.0).max(1.5e-5), pose_world: rest_world[ji],
        });
        let (lim, hs, p) = (f64::from(j.swing_twist.swing_z_rad.max(0.15)), (len_m * 0.08).clamp(0.002, 0.05), pathway_for_joint(payload, ji, j));
        hg.push(es::BicondylarHinge {
            condyle_anterior_m: [-hs, 0.0, 0.0], condyle_posterior_m: [hs, 0.0, 0.0], min_angle_rad: -lim, max_angle_rad: lim,
            external_torque_nm: p.map_or(0.002, |pw| (f64::from(pw.max_force_n.max(0.1)) * f64::from(pw.moment_arm_m.max(0.002))).clamp(0.001, 2.0)), ..Default::default()
        });
        hy.push(es::HemolymphHydraulics {
            pressure_pa: p.map_or(1_800.0, |pw| f64::from(pw.max_force_n.max(1.0)) * 45.0),
            hydraulic_moment_arm_m: p.map_or(0.003, |pw| f64::from(pw.moment_arm_m.clamp(0.001, 0.05))), ..Default::default()
        });
        if ap.len() < es::MAX_EXO_APODEMES {
            ap.push(es::ApodemeActuator {
                hinge_idx: li as u16, lever_arm_m: p.map_or(0.003, |pw| f64::from(pw.moment_arm_m.clamp(0.001, 0.05))),
                pcsa_cm2: (mass_kg * 2.5).clamp(0.02, 5.0), activation: 0.35, ..Default::default()
            });
        }
    }
    (sc, hg, hy, ap)
}

fn build_vbd_state(payload: &SkeletalSectionPayload, vbd_joints: &[usize]) -> Result<(Vec<es::VbdVertex>, Vec<es::VbdTetElement>), SkeletalError> {
    let (mut verts, mut tets) = (Vec::with_capacity(vbd_joints.len() * 4), Vec::with_capacity(vbd_joints.len()));
    for &ji in vbd_joints {
        let j = &payload.joints[ji];
        let (s, base, mass) = (f64::from(j.bone_length_m.clamp(0.05, 1.5)), verts.len() as u16, (f64::from(j.segment_mass_kg.max(0.04)) * 0.25).max(0.01));
        let pts = [[0.0, 0.0, 0.0], [s, 0.0, 0.0], [0.0, s, 0.0], [0.0, 0.0, s]];
        for (k, &pos) in pts.iter().enumerate() { verts.push(es::VbdVertex { pos, prev_pos: pos, mass, color: k as u8, pinned: k == 0, ..Default::default() }); }
        let mut tet = es::VbdTetElement::from_rest_positions([base, base + 1, base + 2, base + 3], pts[0], pts[1], pts[2], pts[3])?;
        tet.activation = pathway_for_joint(payload, ji, j).map_or(0.25, |p| (f64::from(p.max_force_n) / 500.0).clamp(0.05, 0.85));
        tets.push(tet);
    }
    Ok((verts, tets))
}

fn evaluate_rig_mobility_risk(skl2: &SkeletalSectionPayload, dca_nodes: &[es::DcaBodyNode], world_motors: &[Motor]) -> Result<CoupledMobilityFractureSummary, SkeletalError> {
    let n = skl2.joints.len();
    let (mut j_in, mut b_in) = (Vec::with_capacity(n), Vec::with_capacity(n));
    let (mut total_mass, mut com_xz, mut com_vel_xz, mut max_y) = (0.0f64, [0.0; 2], [0.0; 2], 0.0f64);
    for (idx, j) in skl2.joints.iter().enumerate() {
        let (len_m, mass_kg) = (f64::from(j.bone_length_m.max(0.05)), f64::from(j.segment_mass_kg.max(0.05)));
        let p = pathway_for_joint(skl2, idx, j);
        let req_tau = dca_nodes.get(idx).map_or(mass_kg * len_m * 2.45, |nd| nd.tau.abs().max(mass_kg * len_m * 0.5));
        let arm = p.map_or((len_m * 0.12).clamp(0.01, 0.12), |pw| f64::from(pw.moment_arm_m.clamp(0.005, 0.2)));
        let pcsa = p.map_or((mass_kg * 12.0).clamp(1.0, 60.0), |pw| (f64::from(pw.max_force_n.max(35.0)) / 35.0).clamp(1.0, 120.0));
        j_in.push(es::JointMobilityInput {
            joint_id: idx as u32, required_torque_nm: req_tau, age_years: 32.0, sex: es::BiologicalSexBasis::Unspecified,
            pcsa_cm2: pcsa, moment_arm_m: arm, hu_muscle: 50.0, imat_fraction: 0.08,
            specific_tension_n_per_cm2: 35.0, neural_activation_reserve: (f64::from(j.confidence_q8.max(128)) / 255.0).clamp(0.5, 1.0),
        });
        b_in.push(es::BoneFractureLoadInput {
            bone_id: idx as u32, site: es::AnatomicBoneSite::CorticalDiaphysis,
            applied_force_n: (mass_kg * 9.80665 + req_tau / arm).max(1.0),
            load_bearing_area_mm2: (len_m * len_m * 2_500.0).clamp(40.0, 1_500.0),
            vbmd_mg_ha_cm3: if j.cortical_bmd_mg_cm3 > 1.0 { f64::from(j.cortical_bmd_mg_cm3) } else { 240.0 },
            bv_tv: if j.trabecular_bv_tv > 0.01 { f64::from(j.trabecular_bv_tv).clamp(0.05, 0.95) } else { 0.32 },
            fabric_eigenvalues: [1.25, 0.95, 0.80], mineralization_mu: 1.0, callus_stage: es::FractureCallusStage::Intact,
        });
        let (_, tr) = world_motors[idx].to_rotation_translation();
        total_mass += mass_kg; com_xz[0] += tr[0] * mass_kg; com_xz[1] += tr[2] * mass_kg;
        if let Some(nd) = dca_nodes.get(idx) { com_vel_xz[0] += nd.qd * len_m * mass_kg; }
        max_y = max_y.max(tr[1].abs());
    }
    let (inv_m, bos_r) = (1.0 / total_mass.max(1e-6), (max_y * 0.25).clamp(0.15, 1.5));
    let stab = es::GaitStabilityInput {
        com_pos_m: [com_xz[0] * inv_m, com_xz[1] * inv_m], com_vel_m_s: [com_vel_xz[0] * inv_m, com_vel_xz[1] * inv_m],
        leg_length_m: max_y.clamp(0.15, 4.0), gravity_m_s2: 9.80665, bos_min_m: [-bos_r; 2], bos_max_m: [bos_r; 2],
    };
    let mut out_j = vec![es::JointMobilityEvaluation { joint_id: 0, required_torque_nm: 0.0, max_torque_nm: 0.0, effective_muscle_quality_eta: 0.0, relative_effort_ratio: 0.0, capacity_exceeded: false }; n];
    let mut out_b = vec![es::BoneFractureLoadEvaluation { bone_id: 0, applied_force_n: 0.0, yield_force_n: 0.0, elastic_modulus_gpa: 0.0, yield_stress_mpa: 0.0, factor_of_risk_phi: 0.0, is_fracture_risk_critical: false }; n];
    es::evaluate_coupled_mobility_and_fracture_risk(&j_in, stab, &b_in, &mut out_j, &mut out_b)
}

/// Evaluates an admitted `SKL2` hierarchy by instantiating a live `Skl2RuntimeActor` and advancing `dt_s`.
pub fn evaluate_skl2_rig_palette(skl2: &SkeletalSectionPayload, dt_s: f64) -> Result<Skl2EvaluatedFrame, SkeletalError> {
    if !dt_s.is_finite() || dt_s <= 0.0 { return Err(SkeletalError::InvalidInput); }
    let mut actor = Skl2RuntimeActor::new(skl2.clone(), 0, 0, 0, 0)?;
    actor.step(dt_s)?;
    Ok(Skl2EvaluatedFrame {
        motors: actor.world_motors().to_vec(), gpu_motors: actor.gpu_motors().to_vec(),
        morph_weights: actor.morph_weights().to_vec(), risk_summary: actor.risk_summary(),
    })
}

#[cfg(test)]
#[path = "skl2_runtime_tests.rs"]
mod tests;

#[cfg(test)]
mod regime_gate_tests {
    use super::*;
    use crate::container_10d::skeletal_section::SwingTwistConeLimits;

    #[test]
    fn unspecified_solver_regime_stays_upright_under_step() {
        let limits = SwingTwistConeLimits::default();
        let mut root = Skl2JointDescriptorV2::new(
            1,
            SKL2_NONE_INDEX,
            limits,
            KinematicSolverRegime::ArticulatedRigidBodyDca,
            0.0,
            0.0,
            1.2,
            850.0,
            0,
            1,
            255,
        );
        root.solver_regime = u8::MAX;
        root.seal_crc();
        let mut child = Skl2JointDescriptorV2::new(
            2,
            0,
            limits,
            KinematicSolverRegime::ArticulatedRigidBodyDca,
            0.0,
            0.0,
            0.8,
            120.0,
            0,
            1,
            255,
        );
        child.solver_regime = u8::MAX;
        child.seal_crc();

        assert!(root.solver_regime().is_err());
        assert!(child.solver_regime().is_err());

        let payload = SkeletalSectionPayload::new(vec![root, child]);
        let mut actor = Skl2RuntimeActor::new(payload, 42, 0, 0, 0).expect("actor");
        let rest_world = actor.world_motors().to_vec();
        let rest_offsets = actor.rest_local_offsets().to_vec();

        for _ in 0..30 {
            actor.step(1.0 / 60.0).expect("step");
        }

        assert_eq!(actor.rest_local_offsets(), rest_offsets.as_slice());
        for (idx, (got, exp)) in actor.world_motors().iter().zip(rest_world.iter()).enumerate() {
            let (rot, tr) = got.to_rotation_translation();
            let (_, exp_tr) = exp.to_rotation_translation();
            assert!((rot[0] - 1.0).abs() < 1e-12, "joint {idx} rotated: {rot:?}");
            for a in 1..4 {
                assert!(rot[a].abs() < 1e-12, "joint {idx} rotor axis {a}: {rot:?}");
            }
            for a in 0..3 {
                assert!((tr[a] - exp_tr[a]).abs() < 1e-12, "joint {idx} drifted on axis {a}");
            }
        }
        for sm in actor.skin_motors() {
            let (rot, tr) = sm.to_rotation_translation();
            assert!((rot[0] - 1.0).abs() < 1e-12);
            for a in 1..4 {
                assert!(rot[a].abs() < 1e-12);
            }
            for a in 0..3 {
                assert!(tr[a].abs() < 1e-12);
            }
        }
    }
}
