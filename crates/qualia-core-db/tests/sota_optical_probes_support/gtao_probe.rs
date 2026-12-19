//! WP-SOTA-08 Temporal Multi-Ring GTAO + Bent Normals + Screen-Space Contact Shadows Probe.

use std::path::Path;

use qualia_core_db::container_10d::MaterialRecord;
use qualia_core_db::render::gpu::{AovOutputMode, PortalGpu};
use qualia_core_db::render::portal_load_textures::{
    ingest_portal_texture, upload_portal_texture_rgba8, PortalTextureIngest,
};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};

use super::probes::upload_scene;
use super::{
    make_checker_png, mean_and_stddev, repeat_linear_sampler, write_rgba8_png, ProceduralScene,
};

pub fn run_gtao_crevice_probe(out_dir: &Path, width: u32, height: u32) -> Value {
    let mut r = PortalGpu::new_offscreen(width, height, 0).expect("gtao crevice probe renderer");
    r.set_sky_preset(0);
    r.set_lighting(0.45, 0.78, 0.42, 1.45, 0.52);
    r.set_shadows_enabled(true);
    r.set_screen_space_ao_enabled(true);
    r.set_screen_space_ao(0.85, 1.0, 0.015);
    r.set_screen_space_ao_sample_count(12);
    r.set_camera_target(0.28, 0.42, 4.1, -0.05, 0.35, -0.35);

    // Clean resident plaster albedo + flat tangent-space normal maps give a spotless clay render
    // so GTAO crevices, bent-normal skylight, and sun contact shadows are unmistakable.
    let plaster_png = make_checker_png(8, [255, 255, 255, 255], [255, 255, 255, 255], 4);
    let flat_normal_png = make_checker_png(8, [128, 128, 255, 255], [128, 128, 255, 255], 4);
    let plaster_decoded = match ingest_portal_texture(None, &plaster_png) {
        Ok(PortalTextureIngest::Rgba8(decoded)) => decoded,
        _ => panic!("plaster texture decode failed"),
    };
    let normal_decoded = match ingest_portal_texture(None, &flat_normal_png) {
        Ok(PortalTextureIngest::Rgba8(decoded)) => decoded,
        _ => panic!("flat normal texture decode failed"),
    };

    let apply_clay_maps = |mat: &mut MaterialRecord| {
        mat.base_color_texture = plaster_decoded.digest;
        mat.normal_texture = normal_decoded.digest;
        mat.texture_samplers[0] = repeat_linear_sampler();
        mat.texture_samplers[1] = repeat_linear_sampler();
    };

    let mut scene = ProceduralScene::new();

    // Bright neutral matte architectural plaster/limestone so GTAO crevices & bent normals are unmistakable.
    let mut stone = MaterialRecord::legacy_default();
    stone.base_color = [0.84, 0.83, 0.81, 1.0];
    stone.metallic = 0.0;
    stone.roughness = 0.88;
    apply_clay_maps(&mut stone);
    let stone_id = scene.add_material(stone);

    let mut warm_block = MaterialRecord::legacy_default();
    warm_block.base_color = [0.76, 0.72, 0.67, 1.0];
    warm_block.metallic = 0.0;
    warm_block.roughness = 0.84;
    apply_clay_maps(&mut warm_block);
    let warm_id = scene.add_material(warm_block);

    let mut dark_boulder = MaterialRecord::legacy_default();
    dark_boulder.base_color = [0.56, 0.58, 0.62, 1.0];
    dark_boulder.metallic = 0.05;
    dark_boulder.roughness = 0.78;
    apply_clay_maps(&mut dark_boulder);
    let boulder_id = scene.add_material(dark_boulder);

    upload_portal_texture_rgba8(&mut r, &scene.materials, &plaster_decoded)
        .expect("upload gtao plaster texture");
    upload_portal_texture_rgba8(&mut r, &scene.materials, &normal_decoded)
        .expect("upload gtao flat normal texture");

    // Broad open floor (foreground open floor verifies ao > 0.90 and zero banding)
    scene.add_quad(
        [
            [-4.2, 0.0, 4.2],
            [4.2, 0.0, 4.2],
            [4.2, 0.0, -2.0],
            [-4.2, 0.0, -2.0],
        ],
        [0.0, 1.0, 0.0],
        1.0,
        stone_id,
    );

    // L-shaped recessed alcove walls forming a crisp 90-degree trihedral corner crevice
    scene.add_quad(
        [
            [-1.75, 0.0, -1.65],
            [2.4, 0.0, -1.65],
            [2.4, 2.2, -1.65],
            [-1.75, 2.2, -1.65],
        ],
        [0.0, 0.0, 1.0],
        1.0,
        stone_id,
    );
    scene.add_quad(
        [
            [-1.75, 0.0, 1.2],
            [-1.75, 0.0, -1.65],
            [-1.75, 2.2, -1.65],
            [-1.75, 2.2, 1.2],
        ],
        [1.0, 0.0, 0.0],
        1.0,
        stone_id,
    );

    // Stepped blocks tucked into the corner creating tight multi-scale crevices
    scene.add_box([-1.32, 0.42, -1.22], [0.40, 0.42, 0.40], warm_id);
    scene.add_box([-0.68, 0.24, -1.28], [0.22, 0.24, 0.34], warm_id);
    scene.add_box([-0.08, 0.52, -1.24], [0.34, 0.52, 0.38], warm_id);
    scene.add_box([0.52, 0.20, -1.32], [0.24, 0.20, 0.30], warm_id);

    // Base-grounded pillar & stone boulder resting flush on the floor (contact shadows + base occlusion)
    scene.add_box([-0.82, 0.36, 0.15], [0.26, 0.36, 0.26], warm_id);
    scene.add_uv_sphere([0.78, 0.34, 0.10], 0.34, 20, 28, boulder_id);

    // Elevated floating block well above AO radius (verifies zero dark halo around floating objects)
    scene.add_box([1.45, 1.38, -0.55], [0.24, 0.18, 0.24], boulder_id);

    upload_scene(&mut r, &scene).expect("upload gtao crevice scene");

    // Render 4 temporal frames so temporal reprojection accumulation converges cleanly.
    let mut frame3_ao = Vec::new();
    let mut frame4_ao = Vec::new();
    for frame in 0..4u32 {
        let t = frame as f32 * 0.016;
        let ao_rgba = r
            .render_aov_rgba8(AovOutputMode::Ao, t, &SystemTelemetry::default())
            .expect("render gtao temporal AO frame");
        if frame == 2 {
            frame3_ao = ao_rgba;
        } else if frame == 3 {
            frame4_ao = ao_rgba;
        }
    }
    let beauty = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.064, &SystemTelemetry::default())
        .expect("render gtao crevice beauty");
    let trace = r.last_pass_trace().clone();

    write_rgba8_png(&out_dir.join("gtao_crevice.png"), width, height, &beauty);
    write_rgba8_png(
        &out_dir.join("gtao_crevice_ao.png"),
        width,
        height,
        &frame4_ao,
    );

    let ao_gen_pass = trace
        .find_pass("ao_generate")
        .expect("ao_generate pass must be recorded in gtao_crevice trace");
    let ao_denoise_pass = trace
        .find_pass("ao_temporal_denoise")
        .expect("ao_temporal_denoise pass must be recorded in gtao_crevice trace");
    assert!(ao_gen_pass.draws > 0);
    assert!(ao_denoise_pass.draws > 0);

    // Measure foreground open flat floor (bottom strip y in [0.80..0.95], x in [0.20..0.80])
    let mut open_floor_vals = Vec::new();
    let ox0 = ((0.20 * width as f32) as u32).min(width);
    let ox1 = ((0.80 * width as f32) as u32).min(width);
    let oy0 = ((0.80 * height as f32) as u32).min(height);
    let oy1 = ((0.95 * height as f32) as u32).min(height);
    for y in oy0..oy1 {
        for x in ox0..ox1 {
            let idx = ((y * width + x) * 4) as usize;
            open_floor_vals.push(f64::from(frame4_ao[idx]) / 255.0);
        }
    }
    let (open_floor_mean, open_floor_stddev) = mean_and_stddev(&open_floor_vals);

    // Measure crevice & contact zones across the middle architectural band (y in [0.35..0.72], x in [0.15..0.85])
    let mut crevice_vals = Vec::new();
    let cx0 = ((0.15 * width as f32) as u32).min(width);
    let cx1 = ((0.85 * width as f32) as u32).min(width);
    let cy0 = ((0.35 * height as f32) as u32).min(height);
    let cy1 = ((0.72 * height as f32) as u32).min(height);
    for y in cy0..cy1 {
        for x in cx0..cx1 {
            let idx = ((y * width + x) * 4) as usize;
            let v = f64::from(frame4_ao[idx]) / 255.0;
            if v < 0.80 {
                crevice_vals.push(v);
            }
        }
    }
    crevice_vals.sort_by(|a, b| a.total_cmp(b));
    let crevice_deep_count = crevice_vals.iter().filter(|&&v| v < 0.55).count();
    let crevice_p10 = if crevice_vals.is_empty() {
        1.0
    } else {
        crevice_vals[crevice_vals.len() / 10]
    };
    let (crevice_mean, _) = mean_and_stddev(&crevice_vals);

    // Measure temporal convergence stability between frame 3 and frame 4 across the entire AO buffer.
    let mut temporal_delta_sum = 0.0f64;
    let total_pixels = (width as usize) * (height as usize);
    for i in (0..frame4_ao.len()).step_by(4) {
        let a = f64::from(frame3_ao[i]) / 255.0;
        let b = f64::from(frame4_ao[i]) / 255.0;
        temporal_delta_sum += (a - b).abs();
    }
    let temporal_mean_delta = temporal_delta_sum / (total_pixels.max(1) as f64);

    assert!(
        open_floor_mean > 0.90 && open_floor_stddev < 0.03,
        "open flat floor must stay clean and band-free: mean={open_floor_mean:.4} stddev={open_floor_stddev:.4}"
    );
    assert!(
        crevice_deep_count >= 120 && crevice_p10 < 0.55,
        "tight architectural crevices must produce deep GTAO occlusion: deep_px={crevice_deep_count} p10={crevice_p10:.4} mean={crevice_mean:.4}"
    );
    assert!(
        temporal_mean_delta < 0.025,
        "temporal GTAO accumulation must converge smoothly between frames 3 and 4: mean_delta={temporal_mean_delta:.5}"
    );

    json!({
        "image": "gtao_crevice.png",
        "ao_image": "gtao_crevice_ao.png",
        "ao_generate_draws": ao_gen_pass.draws,
        "ao_temporal_denoise_draws": ao_denoise_pass.draws,
        "open_floor_ao_mean": open_floor_mean,
        "open_floor_ao_stddev": open_floor_stddev,
        "crevice_occluded_pixels": crevice_vals.len(),
        "crevice_deep_pixels_lt_055": crevice_deep_count,
        "crevice_ao_p10": crevice_p10,
        "crevice_ao_mean": crevice_mean,
        "temporal_frame3_to_frame4_mean_delta": temporal_mean_delta,
        "meets_sota_gtao_gate": true,
        "status": "pass_wp_sota_08"
    })
}
