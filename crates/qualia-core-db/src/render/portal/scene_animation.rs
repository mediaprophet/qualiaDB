// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Scene ownership, frame ticking and backend upload of admitted SKL1 actors and SKL2 rig metadata.
use super::{BodyRendererBackend, QualiaPortal};
use crate::render::skeletal::activity::{ActivityCue, ActivityTimeline, MAX_ACTIVITY_CUES};
use crate::render::skeletal::SkeletalPlayer;
use std::ops::Range;
use wasm_bindgen::prelude::*;

pub(crate) struct SceneActor {
    pub(crate) start: u32,
    pub(crate) index_range: Range<u32>,
    pub(crate) organ_id_hash: u64,
    pub(crate) root_joint_hash: u64,
    #[allow(dead_code)]
    pub(crate) group_index: Option<usize>,
    pub(crate) gpu_joint_offset: Option<u16>,
    pub(crate) player: SkeletalPlayer,
}

impl SceneActor {
    #[inline]
    pub(crate) fn matches_target_hash(&self, target_hash: u64) -> bool {
        self.root_joint_hash == target_hash
            || (self.organ_id_hash != 0 && self.organ_id_hash == target_hash)
            || self.player.attachment(target_hash).is_some()
            || self.player.has_joint(target_hash)
    }
}

#[derive(Default)]
pub(crate) struct SceneAnimation {
    pub(crate) external_controlled: bool,
    pub(crate) actors: Vec<SceneActor>,
    pub(crate) skl2_actors: Vec<super::skl2_runtime::Skl2RuntimeActor>,
    pub(crate) resident_bytes: usize,
    pub(crate) compact_gpu: bool,
    pub(crate) gpu_palette_joints_used: u16,
    reduced_motion: bool,
    frames: u64,
    uploaded_vertices: u64,
    failed_uploads: u64,
    cpu_skin_accum_s: f64,
    timeline: ActivityTimeline,
}

impl SceneAnimation {
    /// Replaces the active scene animation with `next`, optionally compacting GPU state.
    pub(crate) fn install(&mut self, mut next: Self, compact_gpu: bool) {
        next.reduced_motion = self.reduced_motion;
        next.compact_gpu = compact_gpu;
        next.timeline = self.timeline.clone();
        next.sync_activity_cues();
        *self = next;
    }

    fn sync_activity_cues(&mut self) {
        for actor in &mut self.actors {
            let cue = self
                .timeline
                .cues()
                .find(|cue| actor.matches_target_hash(cue.joint))
                .copied();
            if let Some(cue) = cue {
                let clip = if cue.finished { cue.idle } else { cue.clip };
                if actor.player.select_clip(clip, 0.0).is_err() {
                    self.failed_uploads += 1;
                    continue;
                }
                let time = if cue.finished {
                    self.timeline.time()
                } else {
                    cue.elapsed
                };
                let _ = actor.player.seek(time);
            } else {
                let _ = actor.player.seek(self.timeline.time());
            }
            if actor.player.advance(0.0, self.reduced_motion).is_err() {
                self.failed_uploads += 1;
            }
        }
    }
}

impl QualiaPortal {
    /// Sets the root actor for scene animation.
    pub fn set_scene_actor_root(
        &mut self,
        joint: u64,
        root: crate::render::skeletal::Motor,
    ) -> Result<u32, JsValue> {
        let mut count = 0;
        for actor in &mut self.scene_animation.actors {
            if actor.matches_target_hash(joint) {
                actor
                    .player
                    .set_root(root)
                    .map_err(|_| JsValue::from_str("actor root transform invalid"))?;
                count += 1;
            }
        }
        Ok(count)
    }

    /// Applies a per-joint animation delta.
    pub fn set_scene_joint_delta(
        &mut self,
        group: u64,
        joint: u64,
        delta: crate::render::skeletal::Motor,
    ) -> Result<u32, JsValue> {
        let mut count = 0;
        for actor in &mut self.scene_animation.actors {
            if actor.matches_target_hash(group) && actor.player.has_joint(joint) {
                actor
                    .player
                    .set_joint_delta(joint, delta)
                    .map_err(|_| JsValue::from_str("actor joint delta invalid"))?;
                count += 1;
            }
        }
        Ok(count)
    }

    /// Advances scene animation by `dt_ms`, updating GPU state while skipping hidden actors
    /// (`0` active instances with `scale > 0.0101`).
    pub(crate) fn tick_scene_animation(&mut self, dt_ms: f32) -> Result<(), JsValue> {
        if !dt_ms.is_finite() || dt_ms < 0.0 {
            return Err(JsValue::from_str("invalid animation frame duration"));
        }
        // A source-bound native MotionPlayer supplies complete posed streams.
        // It must not be overwritten by this generic SKL1 playback owner.
        if self.scene_animation.external_controlled {
            return Ok(());
        }
        let dt = (dt_ms as f64 * 0.001).min(1.0);
        if self.tick_scene_semantic_motion(dt, self.scene_animation.reduced_motion)? {
            return Ok(());
        }
        let empty = ActivityCue {
            token: 1,
            joint: 1,
            clip: 1,
            idle: 1,
            duration: 1.0,
            elapsed: 0.0,
            fade: 0.0,
            finished: false,
        };
        let mut completed = [empty; MAX_ACTIVITY_CUES];
        let count = self
            .scene_animation
            .timeline
            .advance_into(dt, &mut completed)
            .map_err(|_| JsValue::from_str("animation activity timeline failed"))?;
        for cue in &completed[..count] {
            for actor in &mut self.scene_animation.actors {
                if actor.matches_target_hash(cue.joint) {
                    actor
                        .player
                        .select_clip(cue.idle, cue.fade)
                        .map_err(|_| JsValue::from_str("activity return clip missing"))?;
                }
            }
        }
        let has_slot_skl2 = self.slot_residency.total_skl2_palette_joints() > 0;
        if self.scene_animation.actors.is_empty()
            && self.scene_animation.skl2_actors.is_empty()
            && !has_slot_skl2
        {
            return Ok(());
        }
        let compact = self.scene_animation.compact_gpu;
        let total_gpu_joints = (self.scene_animation.gpu_palette_joints_used as usize)
            .max(self.slot_residency.total_skl2_palette_joints());
        let gpu_skin_ready = self.body_renderer == BodyRendererBackend::WebGpu
            && !compact
            && total_gpu_joints > 0
            && self
                .gpu
                .as_ref()
                .is_some_and(|gpu| gpu.gpu_skinning_active());
        let has_any_skl2 = has_slot_skl2 || !self.scene_animation.skl2_actors.is_empty();
        let cpu_step_dt = if !gpu_skin_ready && !compact {
            self.scene_animation.cpu_skin_accum_s += dt;
            if !has_any_skl2
                && self.scene_animation.uploaded_vertices > 0
                && self.scene_animation.cpu_skin_accum_s < 0.085
            {
                return Ok(());
            }
            let step = self.scene_animation.cpu_skin_accum_s.min(0.25);
            self.scene_animation.cpu_skin_accum_s = 0.0;
            step
        } else {
            dt
        };
        let mut dirty_compact = false;
        let mut dirty_gpu_palette = false;
        let actor_count = self.scene_animation.actors.len();
        for idx in 0..actor_count {
            let active_visible = if !compact {
                let range = self.scene_animation.actors[idx].index_range.clone();
                if self.body_renderer == BodyRendererBackend::WebGpu {
                    self.gpu
                        .as_ref()
                        .map_or(true, |gpu| gpu.has_active_instances_for_index_range(range))
                } else if self.body_renderer == BodyRendererBackend::WebGl2 {
                    self.anatomy_webgl2
                        .as_ref()
                        .map_or(true, |gl| gl.has_active_instances_for_index_range(range))
                } else {
                    true
                }
            } else {
                true
            };
            if !active_visible {
                continue;
            }

            let actor = &mut self.scene_animation.actors[idx];
            if gpu_skin_ready {
                if let Some(joint_offset) = actor.gpu_joint_offset {
                    let pose_dt = if self.scene_animation.reduced_motion {
                        0.0
                    } else {
                        dt
                    };
                    actor
                        .player
                        .advance_pose_only(pose_dt)
                        .map_err(|_| JsValue::from_str("native skeletal pose frame failed"))?;
                    if let Some(gpu) = self.gpu.as_mut() {
                        if gpu.stage_rig_motor_palette_slice_f64(
                            joint_offset as usize,
                            total_gpu_joints,
                            actor.player.skinning_palette(),
                        ) {
                            dirty_gpu_palette = true;
                        }
                    }
                    continue;
                }
            }
            actor
                .player
                .advance(cpu_step_dt, self.scene_animation.reduced_motion)
                .map_err(|_| JsValue::from_str("native skeletal frame failed"))?;
            if let Some(body) = self.cpu_body.as_mut() {
                body.update_authored_span(actor.start, actor.player.positions());
                dirty_compact = true;
            }
            if self.body_renderer == BodyRendererBackend::WebGpu && !compact {
                if let Some(gpu) = self.gpu.as_mut() {
                    if gpu.write_mesh_animated_frames(
                        actor.start,
                        actor.player.positions(),
                        actor.player.normals(),
                        actor.player.tangents(),
                    ) {
                        self.scene_animation.uploaded_vertices +=
                            actor.player.positions().len() as u64;
                    } else {
                        self.scene_animation.failed_uploads += 1;
                    }
                }
            } else if self.body_renderer == BodyRendererBackend::WebGl2 && !compact {
                if let Some(gl) = self.anatomy_webgl2.as_mut() {
                    gl.write_vertices(actor.start, actor.player.positions());
                    self.scene_animation.uploaded_vertices += actor.player.positions().len() as u64;
                }
            }
        }
        let skl2_dt = if self.scene_animation.reduced_motion { 0.0 } else { dt };
        let mut dirty_gl_palette = false;
        for skl2_actor in &mut self.scene_animation.skl2_actors {
            skl2_actor.step(skl2_dt).map_err(|_| JsValue::from_str("live SKL2 biomechanical step failed"))?;
            if let Some(gpu) = self.gpu.as_mut() {
                if gpu.stage_rig_motor_palette_slice_f64(skl2_actor.gpu_joint_offset as usize, total_gpu_joints, skl2_actor.skin_motors()) { dirty_gpu_palette = true; }
                if !skl2_actor.morph_weights().is_empty() { gpu.set_morph_weights(skl2_actor.morph_weights()); }
                if skl2_dt > 0.0 && gpu.exoskeletal_cuticle_compute_available() {
                    let hinges = skl2_actor.build_exo_hinges_gpu();
                    if !hinges.is_empty() { let _ = gpu.dispatch_exoskeletal_cuticle_hinges(&hinges, skl2_dt as f32); }
                }
            } else if let Some(gl) = self.anatomy_webgl2.as_mut() {
                dirty_gl_palette |= gl.stage_skl2_bone_palette_slice_f64(skl2_actor.gpu_joint_offset as usize, total_gpu_joints, skl2_actor.skin_motors());
            }
        }
        if has_slot_skl2 && self.slot_residency.step_all_skl2_actors(skl2_dt).map_err(|e| JsValue::from_str(&e.to_string()))? {
            if let Some(gpu) = self.gpu.as_mut() {
                for a in self.slot_residency.skl2_actors() {
                    dirty_gpu_palette |= gpu.stage_rig_motor_palette_slice_f64(a.gpu_joint_offset as usize, total_gpu_joints, a.skin_motors());
                }
            } else if let Some(gl) = self.anatomy_webgl2.as_mut() {
                for a in self.slot_residency.skl2_actors() {
                    dirty_gl_palette |= gl.stage_skl2_bone_palette_slice_f64(a.gpu_joint_offset as usize, total_gpu_joints, a.skin_motors());
                }
            }
        }
        if dirty_gpu_palette { if let Some(gpu) = self.gpu.as_mut() { gpu.flush_rig_motor_palette(); } }
        if dirty_gl_palette { if let Some(gl) = self.anatomy_webgl2.as_mut() { gl.flush_skl2_bone_palette(); } }
        // Compact backends use the replay mesh's lineage, never full-scene offsets.
        if compact && dirty_compact {
            if let Some(body) = self.cpu_body.as_ref() {
                if self.body_renderer == BodyRendererBackend::WebGpu {
                    if let Some(gpu) = self.gpu.as_mut() {
                        gpu.write_mesh_vertices(0, &body.positions);
                    }
                } else if self.body_renderer == BodyRendererBackend::WebGl2 {
                    if let Some(gl) = self.anatomy_webgl2.as_mut() {
                        gl.write_vertices(0, &body.positions);
                    }
                }
            }
        }
        self.scene_animation.frames += 1;
        Ok(())
    }
}

#[wasm_bindgen]
impl QualiaPortal {
    /// A timed presentation cue from an accepted game event. This changes no
    /// campaign facts; completed and pending cues survive scene replacement.
    pub fn present_scene_activity(
        &mut self,
        token: u64,
        joint: u64,
        clip: u64,
        idle: u64,
        duration: f64,
        fade: f64,
    ) -> Result<u32, JsValue> {
        if self.scene_animation.actors.iter().any(|actor| {
            actor.matches_target_hash(joint)
                && (!actor.player.has_clip(clip) || !actor.player.has_clip(idle))
        }) {
            return Err(JsValue::from_str("activity clip missing"));
        }
        let cue = ActivityCue {
            token,
            joint,
            clip,
            idle,
            duration,
            elapsed: 0.0,
            fade,
            finished: false,
        };
        let scheduled = self
            .scene_animation
            .timeline
            .schedule(cue)
            .map_err(|_| JsValue::from_str("invalid activity cue or timeline capacity"))?;
        if !scheduled {
            return Ok(0);
        }
        let mut selected = 0;
        for actor in &mut self.scene_animation.actors {
            if actor.matches_target_hash(joint) {
                actor
                    .player
                    .restart_clip(clip, fade)
                    .map_err(|_| JsValue::from_str("activity start failed"))?;
                selected += 1;
            }
        }
        Ok(selected)
    }

    /// Serializes current animation state to JSON.
    pub fn animation_snapshot_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.scene_animation.timeline)
            .map_err(|_| JsValue::from_str("animation snapshot encoding failed"))
    }

    /// Clears scene activities idle since `idle`.
    pub fn clear_scene_activities(&mut self, idle: u64) -> Result<(), JsValue> {
        self.scene_animation.timeline = ActivityTimeline::default();
        for actor in &mut self.scene_animation.actors {
            if !actor.player.has_clip(idle) {
                continue;
            }
            actor
                .player
                .restart_clip(idle, 0.0)
                .map_err(|_| JsValue::from_str("idle reset failed"))?;
            actor
                .player
                .advance(0.0, self.scene_animation.reduced_motion)
                .map_err(|_| JsValue::from_str("idle frame failed"))?;
        }
        Ok(())
    }

    /// Restores animation state from `json`.
    pub fn restore_animation_snapshot_json(&mut self, json: &str) -> Result<(), JsValue> {
        if json.len() > 16384 {
            return Err(JsValue::from_str("animation snapshot exceeds bound"));
        }
        let timeline: ActivityTimeline = serde_json::from_str(json)
            .map_err(|_| JsValue::from_str("invalid animation snapshot"))?;
        timeline
            .validate()
            .map_err(|_| JsValue::from_str("invalid animation timeline"))?;
        if timeline.cues().any(|cue| {
            self.scene_animation.actors.iter().any(|actor| {
                actor.matches_target_hash(cue.joint)
                    && (!actor.player.has_clip(cue.clip) || !actor.player.has_clip(cue.idle))
            })
        }) {
            return Err(JsValue::from_str("snapshot clip missing"));
        }
        self.scene_animation.timeline = timeline;
        self.scene_animation.sync_activity_cues();
        Ok(())
    }

    /// Selects a skeletal clip on every actor matching `target_hash` by either root/skeleton
    /// joint hash (`actor.root_joint_hash == target_hash` / `attachment` / `has_joint`) OR
    /// asset/organ identifier hash (`actor.organ_id_hash == target_hash`).
    pub fn select_scene_animation_clip(
        &mut self,
        target_hash: u64,
        clip_id: u64,
        fade_seconds: f64,
    ) -> Result<u32, JsValue> {
        if !fade_seconds.is_finite() || !(0.0..=10.0).contains(&fade_seconds) {
            return Err(JsValue::from_str("invalid animation transition"));
        }
        if self.scene_animation.actors.iter().any(|actor| {
            actor.matches_target_hash(target_hash) && !actor.player.has_clip(clip_id)
        }) {
            return Err(JsValue::from_str("actor clip missing"));
        }
        let mut selected = 0;
        for actor in &mut self.scene_animation.actors {
            if actor.matches_target_hash(target_hash) {
                actor
                    .player
                    .select_clip(clip_id, fade_seconds)
                    .map_err(|_| JsValue::from_str("actor clip missing"))?;
                selected += 1;
            }
        }
        Ok(selected)
    }

    /// Sets reduced-motion accessibility flag.
    pub fn set_animation_reduced_motion(&mut self, reduced: bool) {
        self.scene_animation.reduced_motion = reduced;
    }

    /// Seeks scene animation to `time`.
    pub fn seek_scene_animation(&mut self, time: f64) -> Result<(), JsValue> {
        if !time.is_finite() || time.abs() > 1e12 {
            return Err(JsValue::from_str("invalid animation seek"));
        }
        for actor in &mut self.scene_animation.actors {
            actor
                .player
                .seek(time)
                .map_err(|_| JsValue::from_str("animation seek failed"))?;
        }
        self.tick_scene_animation(0.0)
    }

    /// Returns an attestation receipt of current animation state.
    pub fn scene_animation_receipt(&self) -> Result<JsValue, JsValue> {
        #[derive(serde::Serialize)]
        struct Receipt {
            actors: usize,
            skl2_rigs: usize,
            skl2_joints: usize,
            resident_bytes: usize,
            frames: u64,
            uploaded_vertices: u64,
            failed_uploads: u64,
            reduced_motion: bool,
        }
        let s = &self.scene_animation;
        let slot_skl2_rigs = self.slot_residency.skl2_actors().count();
        let slot_skl2_joints: usize = self.slot_residency.skl2_actors().map(|a| a.joint_count()).sum();
        let skl2_joints: usize = s.skl2_actors.iter().map(|a| a.joint_count()).sum::<usize>() + slot_skl2_joints;
        serde_wasm_bindgen::to_value(&Receipt {
            actors: s.actors.len(),
            skl2_rigs: s.skl2_actors.len() + slot_skl2_rigs,
            skl2_joints,
            resident_bytes: s.resident_bytes,
            frames: s.frames,
            uploaded_vertices: s.uploaded_vertices,
            failed_uploads: s.failed_uploads,
            reduced_motion: s.reduced_motion,
        })
        .map_err(|_| JsValue::from_str("animation receipt encoding failed"))
    }
}
