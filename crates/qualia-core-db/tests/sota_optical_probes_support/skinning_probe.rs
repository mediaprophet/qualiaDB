//! `WP-SOTA-11` Optical & Numeric Parity Probe:
//! Imports a spec-compliant binary GLB 2.0 (4-node hierarchy, 3-bone skeleton, keyframe
//! rotation/translation/morph-weight animation, 2 morph targets, `TEXCOORD_0` + `TEXCOORD_1`)
//! via `import_glb_scene`, uploads ONCE to `PortalGpu` (`vertex_buffer_reuploads == 0`), updates
//! ONLY the `4,176 B` GPU PGA motor palette & morph weights, verifies `< 1e-3` GPU-vs-CPU `f64`
//! parity, and dumps rest/posed beauty, normal, and shadow PNGs.

use super::skinning_probe_glb::build_articulated_limb_glb;
use super::write_rgba8_png;
use qualia_core_db::render::assets::{
    evaluate_glb_scene_pose, evaluate_skinned_morphed_mesh_cpu_f64, import_glb_scene,
};
use qualia_core_db::render::gpu::{AovOutputMode, PortalGpu, RenderPassTrace};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use std::path::Path;

fn vec3_dist(a: [f32; 3], b: [f32; 3]) -> f64 {
    let dx = (a[0] - b[0]) as f64;
    let dy = (a[1] - b[1]) as f64;
    let dz = (a[2] - b[2]) as f64;
    (dx * dx + dy * dy + dz * dz).sqrt()
}

pub fn run_gpu_skinning_parity_probe(out_dir: &Path, w: u32, h: u32) -> (Value, RenderPassTrace) {
    let glb_bytes = build_articulated_limb_glb();
    let asset = import_glb_scene(&glb_bytes).expect("import binary GLB 2.0 via import_glb_scene");

    assert_eq!(asset.nodes.len(), 4, "GLB must preserve 4 scene nodes");
    assert_eq!(
        asset.nodes[1].parent,
        Some(0),
        "MidJoint parent must be RootJoint"
    );
    assert_eq!(
        asset.nodes[2].parent,
        Some(1),
        "TipJoint parent must be MidJoint"
    );
    assert_eq!(asset.skins.len(), 1, "GLB must preserve skin");
    assert_eq!(
        asset.skins[0].joints.len(),
        3,
        "GLB skin must preserve 3 joints"
    );
    assert_eq!(
        asset.animations.len(),
        1,
        "GLB must preserve animation clip"
    );
    assert_eq!(
        asset.morph_targets.len(),
        2,
        "GLB must preserve 2 morph targets"
    );
    assert!(asset.texcoords_0.is_some(), "GLB must preserve TEXCOORD_0");
    assert!(asset.texcoords_1.is_some(), "GLB must preserve TEXCOORD_1");
    let uv1 = asset.texcoords_1.as_ref().unwrap();
    assert_eq!(
        uv1.len(),
        asset.mesh.positions.len(),
        "TEXCOORD_1 must stay vertex-aligned after MikkTSpace splits"
    );
    assert!(
        uv1.iter().any(|u| (u[0] - 0.5).abs() > 0.25 && u[1] > 0.5),
        "TEXCOORD_1 must contain authored secondary UV data"
    );

    let mut r = PortalGpu::new_offscreen(w, h, 0).expect("skinning probe offscreen renderer");
    r.set_sky_preset(0);
    r.set_lighting(0.62, 0.80, 0.42, 2.35, 0.35);
    r.set_shadows_enabled(true);
    r.set_screen_space_ao_enabled(true);
    r.set_screen_space_ao(0.75, 0.90, 0.02);
    r.set_camera_target(0.22, 0.28, 4.4, -0.35, 1.05, 0.0);

    // Upload ONCE at rest pose (t = 0.0).
    let rest_pose = r
        .upload_glb_scene_asset(&asset, Some(0), 0.0)
        .expect("upload_glb_scene_asset at rest pose");
    let _ = r
        .render(0.0, &SystemTelemetry::default())
        .expect("rest warmup");
    let rest_rgba = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &SystemTelemetry::default())
        .expect("rest beauty readback");
    write_rgba8_png(&out_dir.join("skinning_rest_beauty.png"), w, h, &rest_rgba);

    let rest_shadow_rgba = r
        .render_aov_rgba8(AovOutputMode::Shadow, 0.0, &SystemTelemetry::default())
        .expect("rest shadow readback");

    // Advance to posed + morphed frame (t = 0.5) by updating ONLY the 4,176 B GPU UBO!
    let posed = evaluate_glb_scene_pose(&asset, Some(0), 0.5);
    r.set_rig_motor_palette_f64(&posed.skin_motors);
    r.set_morph_weights(&posed.morph_weights);

    let posed_beauty_rgba = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.5, &SystemTelemetry::default())
        .expect("posed beauty readback");
    let posed_trace = r.last_pass_trace().clone();
    write_rgba8_png(
        &out_dir.join("skinning_posed_beauty.png"),
        w,
        h,
        &posed_beauty_rgba,
    );

    let posed_normal_rgba = r
        .render_aov_rgba8(AovOutputMode::Normal, 0.5, &SystemTelemetry::default())
        .expect("posed normal readback");
    write_rgba8_png(
        &out_dir.join("skinning_posed_normal.png"),
        w,
        h,
        &posed_normal_rgba,
    );

    let posed_shadow_rgba = r
        .render_aov_rgba8(AovOutputMode::Shadow, 0.5, &SystemTelemetry::default())
        .expect("posed shadow readback");
    write_rgba8_png(
        &out_dir.join("skinning_posed_shadow.png"),
        w,
        h,
        &posed_shadow_rgba,
    );
    r.set_aov_output_mode(AovOutputMode::Beauty);

    // Real GPU compute parity readback against independent CPU f64 PGA+morph reference!
    let (gpu_pos, gpu_norm) = r
        .verify_gpu_skinning_parity()
        .expect("GPU compute skin+morph parity readback");
    let (cpu_pos, cpu_norm) = evaluate_skinned_morphed_mesh_cpu_f64(&asset, &posed);
    assert_eq!(gpu_pos.len(), cpu_pos.len());
    assert_eq!(gpu_norm.len(), cpu_norm.len());

    let mut max_pos_err = 0.0f64;
    let mut max_norm_err = 0.0f64;
    let mut max_rest_to_posed_disp = 0.0f64;
    let (rest_cpu_pos, _) = evaluate_skinned_morphed_mesh_cpu_f64(&asset, &rest_pose);
    for i in 0..gpu_pos.len() {
        max_pos_err = max_pos_err.max(vec3_dist(gpu_pos[i], cpu_pos[i]));
        max_norm_err = max_norm_err.max(vec3_dist(gpu_norm[i], cpu_norm[i]));
        max_rest_to_posed_disp = max_rest_to_posed_disp.max(vec3_dist(gpu_pos[i], rest_cpu_pos[i]));
    }
    assert!(
        max_pos_err < 1e-3,
        "GPU PGA skin+morph position error must be < 1e-3, got {max_pos_err}"
    );
    assert!(
        max_norm_err < 1e-3,
        "GPU PGA skin+morph normal error must be < 1e-3, got {max_norm_err}"
    );
    assert!(
        max_rest_to_posed_disp > 0.6,
        "posed figure must show substantial articulation + morph displacement, got {max_rest_to_posed_disp}"
    );

    let total_px = (w * h) as f64;
    let mut beauty_changed = 0usize;
    let mut shadow_changed = 0usize;
    for i in (0..rest_rgba.len()).step_by(4) {
        let dr = (rest_rgba[i] as i32 - posed_beauty_rgba[i] as i32).abs();
        let dg = (rest_rgba[i + 1] as i32 - posed_beauty_rgba[i + 1] as i32).abs();
        let db = (rest_rgba[i + 2] as i32 - posed_beauty_rgba[i + 2] as i32).abs();
        if dr + dg + db > 24 {
            beauty_changed += 1;
        }
        let ds = (rest_shadow_rgba[i] as i32 - posed_shadow_rgba[i] as i32).abs();
        if ds > 32 {
            shadow_changed += 1;
        }
    }
    let beauty_changed_frac = beauty_changed as f64 / total_px;
    let shadow_changed_frac = shadow_changed as f64 / total_px;
    assert!(
        beauty_changed_frac > 0.025,
        "rest vs posed beauty must visibly articulate, changed={beauty_changed_frac:.4}"
    );
    assert!(
        shadow_changed_frac > 0.008,
        "CSM4 cast shadow must visibly bend with GPU-skinned pose, changed={shadow_changed_frac:.4}"
    );

    let (skin_active, joint_count, morph_count, palette_uploads, vertex_reuploads) =
        r.skinning_telemetry();
    assert!(skin_active, "GPU skinning must be active");
    assert_eq!(joint_count, 3);
    assert_eq!(morph_count, 2);
    assert!(palette_uploads >= 4);
    assert_eq!(
        vertex_reuploads, 0,
        "GPU skinning must perform ZERO CPU vertex buffer re-uploads"
    );

    assert!(posed_trace.fallback_counters.is_clean());
    for pass_name in ["mesh_opaque", "sun_shadow_csm4", "ao_prepass"] {
        let p = posed_trace
            .find_pass(pass_name)
            .unwrap_or_else(|| panic!("expected pass `{pass_name}` in posed skinning trace"));
        assert!(p.draws > 0, "`{pass_name}` must record draws > 0");
        assert!(
            p.bound_resources
                .iter()
                .any(|res| res == "gpu_pga_skinning"),
            "`{pass_name}` must record gpu_pga_skinning in bound_resources: {:?}",
            p.bound_resources
        );
        assert!(
            p.bound_resources.iter().any(|res| res == "skin_joints:3"),
            "`{pass_name}` must record skin_joints:3"
        );
        assert!(
            p.bound_resources.iter().any(|res| res == "morph_targets:2"),
            "`{pass_name}` must record morph_targets:2"
        );
    }

    let metrics = json!({
        "status": "pass_wp_sota_11",
        "viewport": [w, h],
        "gpu_pga_skinning": skin_active,
        "vertex_buffer_reuploads": vertex_reuploads,
        "palette_uploads": palette_uploads,
        "max_position_error": max_pos_err,
        "max_normal_error": max_norm_err,
        "max_rest_to_posed_displacement": max_rest_to_posed_disp,
        "parity_gate_threshold": 1e-3,
        "meets_sota_skinning_parity_gate": max_pos_err < 1e-3 && max_norm_err < 1e-3,
        "glb_nodes": asset.nodes.len(),
        "glb_joints": asset.skins[0].joints.len(),
        "glb_animations": asset.animations.len(),
        "glb_morph_targets": asset.morph_targets.len(),
        "glb_uv0_preserved": asset.texcoords_0.is_some(),
        "glb_uv1_preserved": asset.texcoords_1.is_some(),
        "vertex_count_after_mikktspace": asset.mesh.positions.len(),
        "morph_weights_posed": posed.morph_weights,
        "rest_vs_posed_beauty_changed_fraction": beauty_changed_frac,
        "rest_vs_posed_shadow_changed_fraction": shadow_changed_frac,
        "strict_no_fallback": true,
        "outputs": [
            "skinning_rest_beauty.png",
            "skinning_posed_beauty.png",
            "skinning_posed_normal.png",
            "skinning_posed_shadow.png"
        ]
    });
    (metrics, posed_trace)
}
