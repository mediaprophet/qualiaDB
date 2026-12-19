//! Optical probe runners (`mirror_sphere_ibl`, `shadow_grounding`, `cornell_gi`, `seam_2x2`).

use super::{
    linear_luminance_from_srgb, make_checker_png, mean_and_stddev, measure_2x2_seam_deltas,
    repeat_linear_sampler, stitch_2x2_rgba8, write_rgba8_png, ProceduralScene,
};
use qualia_core_db::container_10d::MaterialRecord;
use qualia_core_db::render::gpu::{AovOutputMode, PortalGpu};
use qualia_core_db::render::portal_load_textures::{
    ingest_portal_texture, pack_pbr_set, upload_portal_texture_rgba8, PortalTextureIngest,
};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use std::path::Path;

pub fn upload_scene(renderer: &mut PortalGpu, scene: &ProceduralScene) -> Result<u32, String> {
    renderer.upload_mesh_colored_with_frames_and_materials_and_uv0(
        &scene.positions,
        &[],
        Some(&scene.normals),
        None,
        Some(&scene.uvs),
        &scene.indices,
        &scene.materials,
        &scene.ranges,
    )
}

pub fn build_showcase_scene(renderer: &mut PortalGpu) -> ProceduralScene {
    let checker_png = make_checker_png(64, [215, 210, 198, 255], [96, 108, 122, 255], 4);
    let packed = pack_pbr_set(Some(&checker_png), None).expect("pack checker PNG");
    let mut ground_mat = MaterialRecord::legacy_default();
    ground_mat.base_color = [1.0, 1.0, 1.0, 1.0];
    ground_mat.roughness = 0.78;
    ground_mat.metallic = 0.0;
    ground_mat.casts_shadow = false;
    ground_mat.receives_shadow = true;
    ground_mat.texture_samplers[0] = repeat_linear_sampler();
    packed.apply_to(&mut ground_mat);

    let mut metal_mat = MaterialRecord::legacy_default();
    metal_mat.base_color = [0.92, 0.94, 0.96, 1.0];
    metal_mat.metallic = 1.0;
    metal_mat.roughness = 0.08;
    metal_mat.casts_shadow = true;
    metal_mat.receives_shadow = true;

    let mut block_mat = MaterialRecord::legacy_default();
    block_mat.base_color = [0.82, 0.20, 0.14, 1.0];
    block_mat.metallic = 0.0;
    block_mat.roughness = 0.55;
    block_mat.casts_shadow = true;
    block_mat.receives_shadow = true;

    let mut scene = ProceduralScene::new();
    let ground_id = scene.add_material(ground_mat);
    let metal_id = scene.add_material(metal_mat);
    let block_id = scene.add_material(block_mat);

    if let Ok(PortalTextureIngest::Rgba8(decoded)) = ingest_portal_texture(None, &checker_png) {
        upload_portal_texture_rgba8(renderer, &scene.materials, &decoded)
            .expect("upload showcase ground checker texture");
    } else {
        panic!("checker PNG decode failed");
    }

    scene.add_quad(
        [
            [-3.0, -0.75, 3.0],
            [3.0, -0.75, 3.0],
            [3.0, -0.75, -3.0],
            [-3.0, -0.75, -3.0],
        ],
        [0.0, 1.0, 0.0],
        3.0,
        ground_id,
    );
    scene.add_uv_sphere([-0.55, -0.13, 0.15], 0.62, 24, 32, metal_id);
    scene.add_box([0.65, -0.25, -0.05], [0.48, 0.50, 0.48], block_id);
    scene
}

pub fn run_mirror_sphere_ibl_probe(out_dir: &Path, width: u32, height: u32) -> Value {
    let mut r = PortalGpu::new_offscreen(width, height, 0).expect("mirror sphere renderer");
    r.set_sky_preset(0);
    r.set_lighting(0.45, 0.75, 0.45, 2.0, 0.35);
    r.set_shadows_enabled(false);
    r.set_screen_space_ao_enabled(false);
    r.set_camera_target(0.0, 0.05, 2.5, 0.0, 0.0, 0.0);

    let mut scene = ProceduralScene::new();
    let mut chrome = MaterialRecord::legacy_default();
    chrome.base_color = [0.96, 0.96, 0.96, 1.0];
    chrome.metallic = 1.0;
    chrome.roughness = 0.05;
    let id = scene.add_material(chrome);
    scene.add_uv_sphere([0.0, 0.0, 0.0], 0.85, 32, 48, id);
    upload_scene(&mut r, &scene).expect("upload mirror sphere");

    let rgba = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &SystemTelemetry::default())
        .expect("render mirror sphere");
    let beauty_trace = r.last_pass_trace().clone();
    let ibl_bound = beauty_trace.ibl_cubemap_bound;
    let active_tonemap = beauty_trace.active_tonemap.clone();
    let ibl_dispatches = beauty_trace
        .find_pass("ibl_cubemap_convolve")
        .map(|p| p.dispatches)
        .unwrap_or(0);
    let indirect_rgba = r
        .render_aov_rgba8(AovOutputMode::Indirect, 0.0, &SystemTelemetry::default())
        .expect("render mirror sphere indirect AOV");
    let normal_rgba = r
        .render_aov_rgba8(AovOutputMode::Normal, 0.0, &SystemTelemetry::default())
        .expect("render mirror sphere normal mask");
    write_rgba8_png(&out_dir.join("mirror_sphere_ibl.png"), width, height, &rgba);

    let mut sphere_lums = Vec::new();
    let mut upper_lums = Vec::new();
    let mut lower_lums = Vec::new();
    let mut indirect_lums = Vec::new();
    let mut upper_ind_r = 0.0f64;
    let mut upper_ind_b = 0.0f64;
    let mut upper_ind_n = 0u64;
    let mut lower_ind_r = 0.0f64;
    let mut lower_ind_b = 0.0f64;
    let mut lower_ind_n = 0u64;
    let mut peak_beauty_lum = 0.0f64;
    let mut peak_indirect_lum = 0.0f64;
    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 4) as usize;
            let n_px = &normal_rgba[idx..idx + 4];
            if n_px[0] == 0 && n_px[1] == 0 && n_px[2] == 0 {
                continue;
            }
            let lum = linear_luminance_from_srgb(&rgba[idx..idx + 4]);
            sphere_lums.push(lum);
            if lum > peak_beauty_lum {
                peak_beauty_lum = lum;
            }
            let ir = f64::from(indirect_rgba[idx]) / 255.0;
            let ig = f64::from(indirect_rgba[idx + 1]) / 255.0;
            let ib = f64::from(indirect_rgba[idx + 2]) / 255.0;
            let ilum = 0.2126 * ir + 0.7152 * ig + 0.0722 * ib;
            indirect_lums.push(ilum);
            if ilum > peak_indirect_lum {
                peak_indirect_lum = ilum;
            }
            if y < height / 2 {
                upper_lums.push(lum);
                upper_ind_r += ir;
                upper_ind_b += ib;
                upper_ind_n += 1;
            } else {
                lower_lums.push(lum);
                lower_ind_r += ir;
                lower_ind_b += ib;
                lower_ind_n += 1;
            }
        }
    }
    let (mean_lum, stddev_lum) = mean_and_stddev(&sphere_lums);
    let (upper_mean, _) = mean_and_stddev(&upper_lums);
    let (lower_mean, _) = mean_and_stddev(&lower_lums);
    let (indirect_mean, indirect_stddev) = mean_and_stddev(&indirect_lums);
    let upper_blue_minus_red = (upper_ind_b - upper_ind_r) / (upper_ind_n.max(1) as f64);
    let lower_red_minus_blue = (lower_ind_r - lower_ind_b) / (lower_ind_n.max(1) as f64);
    let has_solar_peak =
        peak_indirect_lum > indirect_mean * 1.8 && peak_beauty_lum > mean_lum * 1.8;
    let meets_gate = ibl_bound
        && active_tonemap == "agx"
        && ibl_dispatches > 0
        && stddev_lum > 0.05
        && indirect_stddev > 0.05
        && upper_mean > lower_mean
        && upper_blue_minus_red > 0.02
        && lower_red_minus_blue > 0.01
        && has_solar_peak;
    assert!(
        sphere_lums.len() > 2000,
        "mirror sphere must cover center pixels"
    );
    assert!(
        meets_gate,
        "WP-SOTA-03 cubemap IBL gate failed: ibl_bound={ibl_bound}, tonemap={active_tonemap}, dispatches={ibl_dispatches}, stddev={stddev_lum:.4}, indirect_stddev={indirect_stddev:.4}, upper={upper_mean:.4}, lower={lower_mean:.4}, upper_b_minus_r={upper_blue_minus_red:.4}, lower_r_minus_b={lower_red_minus_blue:.4}, peak_ind={peak_indirect_lum:.4} vs mean_ind={indirect_mean:.4}"
    );
    json!({
        "image": "mirror_sphere_ibl.png",
        "sphere_pixel_count": sphere_lums.len(),
        "reflection_mean_linear": mean_lum,
        "reflection_stddev_linear": stddev_lum,
        "reflection_peak_linear": peak_beauty_lum,
        "indirect_mean_linear": indirect_mean,
        "indirect_stddev_linear": indirect_stddev,
        "indirect_peak_linear": peak_indirect_lum,
        "upper_hemisphere_mean_linear": upper_mean,
        "lower_hemisphere_mean_linear": lower_mean,
        "upper_sky_blue_minus_red_linear": upper_blue_minus_red,
        "lower_ground_red_minus_blue_linear": lower_red_minus_blue,
        "ibl_cubemap_bound": ibl_bound,
        "ibl_convolve_dispatches": ibl_dispatches,
        "active_tonemap": active_tonemap,
        "meets_sota_cubemap_ibl_gate": meets_gate,
        "status": if meets_gate { "pass_wp_sota_03" } else { "fail_wp_sota_03" }
    })
}

pub fn run_shadow_grounding_probe(out_dir: &Path, width: u32, height: u32) -> Value {
    let mut r = PortalGpu::new_offscreen(width, height, 0).expect("shadow probe renderer");
    r.set_clear_color(0.05, 0.06, 0.08, 1.0);
    r.set_lighting(0.42, 0.85, 0.30, 2.4, 0.16);
    r.set_shadows_enabled(true);
    r.set_screen_space_ao_enabled(false);
    r.set_camera_target(0.0, 0.65, 4.4, 0.0, -0.35, 0.0);

    let mut scene = ProceduralScene::new();
    let mut ground = MaterialRecord::legacy_default();
    ground.base_color = [0.78, 0.78, 0.78, 1.0];
    ground.roughness = 0.90;
    ground.metallic = 0.0;
    ground.casts_shadow = false;
    ground.receives_shadow = true;
    let ground_id = scene.add_material(ground);

    let mut caster = MaterialRecord::legacy_default();
    caster.base_color = [0.25, 0.45, 0.75, 1.0];
    caster.roughness = 0.65;
    caster.metallic = 0.0;
    caster.casts_shadow = true;
    caster.receives_shadow = true;
    let caster_id = scene.add_material(caster);

    scene.add_quad(
        [
            [-3.2, -0.6, 3.2],
            [3.2, -0.6, 3.2],
            [3.2, -0.6, -3.2],
            [-3.2, -0.6, -3.2],
        ],
        [0.0, 1.0, 0.0],
        1.0,
        ground_id,
    );
    // Grounded contact pillar (flush with y = -0.6) to verify sharp contact shadow & zero peter-panning
    scene.add_box([-0.75, -0.15, 0.10], [0.28, 0.45, 0.28], caster_id);
    // Elevated floating slab (0.81m above ground) to verify softer PCSS variable penumbra
    scene.add_box([0.55, 0.35, 0.05], [0.45, 0.14, 0.45], caster_id);
    upload_scene(&mut r, &scene).expect("upload shadow grounding scene");

    let beauty = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &SystemTelemetry::default())
        .expect("render shadow probe beauty");
    let trace = r.last_pass_trace().clone();
    let shadow_aov = r
        .render_aov_rgba8(AovOutputMode::Shadow, 0.0, &SystemTelemetry::default())
        .expect("render shadow probe shadow AOV");
    let normal_aov = r
        .render_aov_rgba8(AovOutputMode::Normal, 0.0, &SystemTelemetry::default())
        .expect("render shadow probe normal AOV");
    write_rgba8_png(
        &out_dir.join("shadow_grounding.png"),
        width,
        height,
        &beauty,
    );

    let csm_pass = trace
        .find_pass("sun_shadow_csm4")
        .expect("sun_shadow_csm4 pass must be recorded in shadow_grounding trace");
    let cascades = r.shadow_cascade_count();
    let resolution = r.shadow_resolution().unwrap_or(0);
    assert_eq!(
        cascades, 4,
        "desktop shadow_grounding must run 4 CSM cascades"
    );
    assert!(
        resolution >= 1024,
        "CSM4 cascade resolution must be >= 1024, got {resolution}"
    );
    assert!(
        csm_pass.draws > 0
            && csm_pass
                .bound_resources
                .iter()
                .any(|res| res == "cascades:4"),
        "sun_shadow_csm4 must draw with 4 cascades: {csm_pass:?}"
    );

    let mut lit_lums = Vec::new();
    let mut shadowed_lums = Vec::new();
    let mut penumbra_pixels = 0u64;
    let mut min_vis = 1.0f64;
    for i in (0..beauty.len()).step_by(4) {
        let n = &normal_aov[i..i + 4];
        if n[1] < 230 || n[0] < 100 || n[0] > 155 {
            continue;
        }
        let vis = f64::from(shadow_aov[i]) / 255.0;
        min_vis = min_vis.min(vis);
        if (0.12..=0.88).contains(&vis) {
            penumbra_pixels += 1;
        }
        let lum = linear_luminance_from_srgb(&beauty[i..i + 4]);
        if vis < 0.35 {
            shadowed_lums.push(lum);
        } else if vis > 0.90 {
            lit_lums.push(lum);
        }
    }
    let (lit_mean, _) = mean_and_stddev(&lit_lums);
    let (shadow_mean, _) = mean_and_stddev(&shadowed_lums);
    let ratio = if lit_mean > 1e-6 {
        shadow_mean / lit_mean
    } else {
        1.0
    };
    assert!(
        !shadowed_lums.is_empty() && !lit_lums.is_empty(),
        "shadow_grounding probe must detect both shadowed ({}) and lit ({}) ground pixels",
        shadowed_lums.len(),
        lit_lums.len()
    );
    assert!(
        ratio < 0.60,
        "cast shadow must visibly darken ground plane (ratio={ratio:.3}, shadow={shadow_mean:.4}, lit={lit_mean:.4})"
    );
    assert!(
        penumbra_pixels >= 20 && min_vis < 0.05,
        "PCSS shadow must have smooth partial penumbra ({penumbra_pixels} px) and deep umbra (min_vis={min_vis:.4})"
    );
    json!({
        "image": "shadow_grounding.png",
        "csm_cascades": cascades,
        "csm_resolution": resolution,
        "csm_draws": csm_pass.draws,
        "lit_ground_pixels": lit_lums.len(),
        "shadowed_ground_pixels": shadowed_lums.len(),
        "pcss_penumbra_pixels": penumbra_pixels,
        "min_shadow_visibility": min_vis,
        "lit_mean_linear": lit_mean,
        "shadowed_mean_linear": shadow_mean,
        "shadow_to_lit_luminance_ratio": ratio,
        "passes_shadow_grounding_gate": ratio < 0.60 && penumbra_pixels >= 20 && cascades == 4,
        "status": "pass_wp_sota_07"
    })
}

pub fn run_cornell_gi_probe(out_dir: &Path, width: u32, height: u32) -> Value {
    let mut r = PortalGpu::new_offscreen(width, height, 0).expect("cornell probe renderer");
    r.set_clear_color(0.02, 0.02, 0.02, 1.0);
    r.set_lighting(0.92, 0.32, 0.20, 2.8, 0.22);
    r.set_shadows_enabled(true);
    r.set_screen_space_ao_enabled(true);
    r.set_camera_target(0.0, 0.0, 3.2, 0.0, 0.0, -0.2);

    let mut scene = ProceduralScene::new();
    let mut red_wall = MaterialRecord::legacy_default();
    red_wall.base_color = [0.90, 0.05, 0.04, 1.0];
    red_wall.roughness = 0.92;
    red_wall.metallic = 0.0;
    let red_id = scene.add_material(red_wall);

    let mut white_wall = MaterialRecord::legacy_default();
    white_wall.base_color = [0.85, 0.85, 0.85, 1.0];
    white_wall.roughness = 0.92;
    white_wall.metallic = 0.0;
    let white_id = scene.add_material(white_wall);

    scene.add_quad(
        [
            [-1.1, -1.1, 1.1],
            [-1.1, -1.1, -1.1],
            [-1.1, 1.1, -1.1],
            [-1.1, 1.1, 1.1],
        ],
        [1.0, 0.0, 0.0],
        1.0,
        red_id,
    );
    scene.add_quad(
        [
            [1.1, -1.1, -1.1],
            [1.1, -1.1, 1.1],
            [1.1, 1.1, 1.1],
            [1.1, 1.1, -1.1],
        ],
        [-1.0, 0.0, 0.0],
        1.0,
        white_id,
    );
    scene.add_quad(
        [
            [-1.1, -1.1, -1.1],
            [1.1, -1.1, -1.1],
            [1.1, 1.1, -1.1],
            [-1.1, 1.1, -1.1],
        ],
        [0.0, 0.0, 1.0],
        1.0,
        white_id,
    );
    scene.add_quad(
        [
            [-1.1, -1.1, 1.1],
            [1.1, -1.1, 1.1],
            [1.1, -1.1, -1.1],
            [-1.1, -1.1, -1.1],
        ],
        [0.0, 1.0, 0.0],
        1.0,
        white_id,
    );
    scene.add_quad(
        [
            [-1.1, 1.1, -1.1],
            [1.1, 1.1, -1.1],
            [1.1, 1.1, 1.1],
            [-1.1, 1.1, 1.1],
        ],
        [0.0, -1.0, 0.0],
        1.0,
        white_id,
    );
    scene.add_box([0.15, -0.55, -0.15], [0.38, 0.55, 0.38], white_id);
    upload_scene(&mut r, &scene).expect("upload cornell scene");

    let beauty = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &SystemTelemetry::default())
        .expect("render cornell beauty");
    let indirect = r
        .render_aov_rgba8(AovOutputMode::Indirect, 0.0, &SystemTelemetry::default())
        .expect("render cornell indirect");
    let normal_aov = r
        .render_aov_rgba8(AovOutputMode::Normal, 0.0, &SystemTelemetry::default())
        .expect("render cornell normal");
    write_rgba8_png(&out_dir.join("cornell_gi.png"), width, height, &beauty);

    let mut rg_deltas = Vec::new();
    for i in (0..indirect.len()).step_by(4) {
        let n = &normal_aov[i..i + 4];
        if n[0] < 35 && (105..=150).contains(&n[1]) && (105..=150).contains(&n[2]) {
            // AovOutputMode::Indirect bypasses sRGB encoding and writes linear radiance directly
            // into linear Rgba8Unorm, so decode channels directly as u8 / 255.0.
            let r_lin = f64::from(indirect[i]) / 255.0;
            let g_lin = f64::from(indirect[i + 1]) / 255.0;
            rg_deltas.push(r_lin - g_lin);
        }
    }
    let (mean_rg_delta, _) = mean_and_stddev(&rg_deltas);
    assert!(
        !rg_deltas.is_empty(),
        "cornell_gi probe must sample occluded white wall pixels"
    );
    json!({
        "image": "cornell_gi.png",
        "occluded_white_pixels": rg_deltas.len(),
        "indirect_red_minus_green_linear_delta": mean_rg_delta,
        "sota_target_delta": 0.04,
        "meets_sota_gi_color_bleed_gate": mean_rg_delta > 0.04,
        "status": if mean_rg_delta > 0.04 { "gi_color_bleed_active" } else { "baseline_pre_wp_sota_15" }
    })
}

pub fn run_seam_2x2_probe(out_dir: &Path, tile_size: u32) -> Value {
    let mut r = PortalGpu::new_offscreen(tile_size, tile_size, 0).expect("seam 2x2 renderer");
    r.set_sky_preset(0);
    r.set_lighting(0.45, 0.80, 0.50, 2.0, 0.30);
    r.set_shadows_enabled(true);
    r.set_screen_space_ao_enabled(false);
    let scene = build_showcase_scene(&mut r);
    upload_scene(&mut r, &scene).expect("upload seam scene");

    // Hold the 3D camera eye fixed at one nodal point and aim 4 adjacent 45-degree frustum
    // quadrants (TL, TR, BL, BR) so the stitched 2x2 mosaic spans one continuous 90x90 field.
    let eye = [0.0f32, 0.85, 3.6];
    let zoom = 3.6f32;
    let base_pitch = 0.28f32;
    let half_fov = std::f32::consts::FRAC_PI_4 * 0.5;
    let tile_angles = [
        (half_fov, base_pitch - half_fov),
        (-half_fov, base_pitch - half_fov),
        (half_fov, base_pitch + half_fov),
        (-half_fov, base_pitch + half_fov),
    ];
    let mut quadrants = Vec::with_capacity(4);
    for (yaw, pitch) in tile_angles {
        let cp = pitch.cos();
        let target_x = eye[0] - zoom * cp * yaw.sin();
        let target_y = eye[1] - zoom * pitch.sin();
        let target_z = eye[2] - zoom * cp * yaw.cos();
        r.set_camera_target(yaw, pitch, zoom, target_x, target_y, target_z);
        let rgba = r
            .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &SystemTelemetry::default())
            .expect("render seam quadrant");
        quadrants.push(rgba);
    }
    let stitched = stitch_2x2_rgba8(
        tile_size,
        tile_size,
        &quadrants[0],
        &quadrants[1],
        &quadrants[2],
        &quadrants[3],
    );
    write_rgba8_png(
        &out_dir.join("seam_2x2.png"),
        tile_size * 2,
        tile_size * 2,
        &stitched,
    );
    let (mean_lin, max_lin, max_u8) = measure_2x2_seam_deltas(tile_size, tile_size, &stitched);
    json!({
        "image": "seam_2x2.png",
        "tile_resolution": [tile_size, tile_size],
        "mean_seam_delta_linear": mean_lin,
        "max_seam_delta_linear": max_lin,
        "max_seam_delta_u8": max_u8,
        "sota_target_max_delta_linear": 0.002,
        "meets_sota_seam_gate": max_lin < 0.002 && max_u8 <= 1,
        "status": if max_lin < 0.002 && max_u8 <= 1 { "seam_free" } else { "baseline_pre_wp_sota_21_off_axis_frustum" }
    })
}
