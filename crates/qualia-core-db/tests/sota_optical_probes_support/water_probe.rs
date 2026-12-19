//! Water cubemap IBL reflection visual & quantitative optical probe (WP-SOTA-03).

use super::{linear_luminance_from_srgb, mean_and_stddev, srgb_u8_to_linear, write_rgba8_png};
use qualia_core_db::render::gpu::{AovOutputMode, PortalGpu};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use std::path::Path;

const WATER_QUALITY_CINEMATIC: u32 = 2;

pub fn run_water_reflection_ibl_probe(out_dir: &Path, width: u32, height: u32) -> Value {
    let mut r = PortalGpu::new_offscreen(width, height, 0).expect("water reflection renderer");
    r.set_sky_preset(0);
    // Position the sun ahead over the water horizon so R = reflect(-V, N_water) sweeps across both
    // the blue sky dome and the solar reflection path in `ibl_specular_cube`.
    r.set_lighting(0.16, 0.42, -0.89, 2.2, 0.35);
    r.set_shadows_enabled(false);
    r.set_screen_space_ao_enabled(false);
    r.set_camera_target(0.0, 0.24, 6.2, 0.0, 0.0, -4.0);
    r.set_water_surface([0.04, 0.16, 0.36], 0.92, 0.025, 1.4);
    r.set_water_quality(WATER_QUALITY_CINEMATIC);

    let positions = [
        [-18.0, 0.0, -28.0],
        [18.0, 0.0, -28.0],
        [18.0, 0.0, 8.0],
        [-18.0, 0.0, 8.0],
    ];
    let indices = [0u32, 1, 2, 0, 2, 3];
    r.upload_water_geometry(&positions, &indices)
        .expect("upload water reflection plane");

    let rgba = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.35, &SystemTelemetry::default())
        .expect("render water reflection probe");
    let trace = r.last_pass_trace().clone();
    write_rgba8_png(
        &out_dir.join("water_reflection_ibl.png"),
        width,
        height,
        &rgba,
    );

    let water_pass = trace
        .find_pass("water")
        .expect("water pass must execute in water reflection probe");
    assert!(
        water_pass
            .bound_resources
            .iter()
            .any(|res| res == "ibl_specular_cubemap"),
        "water pass trace must record ibl_specular_cubemap binding"
    );
    assert!(
        trace.ibl_cubemap_bound,
        "water reflection probe must have ibl_cubemap_bound=true"
    );
    assert_eq!(
        trace.active_tonemap, "agx",
        "water reflection probe must use AgX tonemap"
    );

    // Sample the lower half of the viewport where the water plane fills the frame.
    let mut lums = Vec::new();
    let mut r_sum = 0.0f64;
    let mut g_sum = 0.0f64;
    let mut b_sum = 0.0f64;
    let mut peak_lum = 0.0f64;
    let start_y = (height * 55) / 100;
    for y in start_y..height {
        for x in 0..width {
            let idx = ((y * width + x) * 4) as usize;
            let px = &rgba[idx..idx + 4];
            let lum = linear_luminance_from_srgb(px);
            lums.push(lum);
            if lum > peak_lum {
                peak_lum = lum;
            }
            r_sum += srgb_u8_to_linear(px[0]);
            g_sum += srgb_u8_to_linear(px[1]);
            b_sum += srgb_u8_to_linear(px[2]);
        }
    }
    let count = lums.len().max(1) as f64;
    let (mean_lum, stddev_lum) = mean_and_stddev(&lums);
    let mean_r = r_sum / count;
    let mean_g = g_sum / count;
    let mean_b = b_sum / count;

    assert!(
        mean_lum > 0.02 && mean_b > mean_r,
        "water surface must reflect blue sky cubemap (mean_lum={mean_lum:.4}, r={mean_r:.4}, b={mean_b:.4})"
    );
    assert!(
        stddev_lum > 0.015 && peak_lum > mean_lum * 1.5,
        "water surface must show directional reflection variation & solar highlight (stddev={stddev_lum:.4}, peak={peak_lum:.4}, mean={mean_lum:.4})"
    );

    json!({
        "image": "water_reflection_ibl.png",
        "water_pixel_count": lums.len(),
        "mean_linear": mean_lum,
        "stddev_linear": stddev_lum,
        "peak_linear": peak_lum,
        "mean_rgb_linear": [mean_r, mean_g, mean_b],
        "ibl_cubemap_bound": trace.ibl_cubemap_bound,
        "active_tonemap": trace.active_tonemap,
        "meets_water_ibl_reflection_gate": trace.ibl_cubemap_bound && mean_b > mean_r && stddev_lum > 0.015 && peak_lum > mean_lum * 1.5,
        "status": "pass_wp_sota_03"
    })
}
