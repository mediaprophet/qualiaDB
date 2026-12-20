//! Procedural cobblestone relief textures and 4x2 shader-ball studio scene builder for WP-SOTA-12.

use super::{encode_rgba8_png, repeat_linear_sampler, ProceduralScene};
use qualia_core_db::container_10d::MaterialRecord;
use qualia_core_db::render::gpu::PortalGpu;
use qualia_core_db::render::portal_load_textures::{
    ingest_portal_texture, upload_portal_texture_rgba8, PortalTextureIngest,
};

pub(super) const SPHERE_RADIUS: f32 = 0.56;
pub(super) const BALL_COUNT: usize = 8;

#[derive(Clone, Copy)]
pub(super) struct BallSpec {
    pub(super) center: [f32; 3],
    pub(super) x_axis_poles: bool,
}

pub(super) const BALLS: [BallSpec; BALL_COUNT] = [
    // Top row: Clearcoat | Subsurface Wax | Sheen Velvet | Thin-Film Iridescence
    BallSpec {
        center: [-2.64, 1.84, -0.32],
        x_axis_poles: false,
    },
    BallSpec {
        center: [-0.88, 1.84, -0.32],
        x_axis_poles: false,
    },
    BallSpec {
        center: [0.88, 1.84, -0.32],
        x_axis_poles: false,
    },
    BallSpec {
        center: [2.64, 1.84, -0.32],
        x_axis_poles: false,
    },
    // Bottom row: Anisotropic Brass | Emerald Glass | Thin-Walled Crystal | POM Cobble Stone
    BallSpec {
        center: [-2.64, 0.57, 0.36],
        x_axis_poles: true,
    },
    BallSpec {
        center: [-0.88, 0.57, 0.36],
        x_axis_poles: false,
    },
    BallSpec {
        center: [0.88, 0.57, 0.36],
        x_axis_poles: false,
    },
    BallSpec {
        center: [2.64, 0.57, 0.36],
        x_axis_poles: false,
    },
];

/// Generate procedural cobblestone albedo + RGBA8 tangent-normal-with-height-in-alpha maps.
fn generate_cobble_maps(size: u32) -> (Vec<u8>, Vec<u8>) {
    let mut albedo = vec![0u8; (size * size * 4) as usize];
    let mut height_field = vec![0.0f32; (size * size) as usize];

    let cols = 6.0f32;
    let rows = 8.0f32;
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let row = (v * rows).floor();
            let row_shift = if (row as i32) % 2 != 0 { 0.5 } else { 0.0 };
            let cu = (u * cols + row_shift).fract();
            let cv = (v * rows).fract();
            let cell_id = ((u * cols + row_shift).floor() as i32)
                .wrapping_mul(37)
                .wrapping_add((row as i32).wrapping_mul(91));
            let hash = (((cell_id.wrapping_mul(1103515245).wrapping_add(12345)) >> 16) & 255)
                as f32
                / 255.0;

            let dx = (cu - 0.5).abs() * 2.0;
            let dy = (cv - 0.5).abs() * 2.0;
            let edge = dx.max(dy);
            let corner = (dx * dx + dy * dy).sqrt() * 0.72;
            let mortar_dist = (1.0 - edge.max(corner)).clamp(0.0, 1.0);
            let bevel = (mortar_dist / 0.22).clamp(0.0, 1.0);
            let dome = ((1.0 - (dx * dx + dy * dy) * 0.45).clamp(0.0, 1.0)).sqrt();
            let grain = ((u * 48.0).sin() * (v * 52.0).cos() * 0.5 + 0.5) * 0.08;
            let h = if bevel <= 0.05 {
                0.04 + grain * 0.3
            } else {
                (0.18 + 0.74 * bevel * (0.65 + 0.35 * dome) + grain).clamp(0.0, 1.0)
            };
            height_field[(y * size + x) as usize] = h;

            let idx = ((y * size + x) * 4) as usize;
            if bevel <= 0.08 {
                albedo[idx] = 52;
                albedo[idx + 1] = 48;
                albedo[idx + 2] = 44;
                albedo[idx + 3] = 255;
            } else {
                let tint = 0.78 + 0.34 * hash;
                let warm = 0.85 + 0.25 * ((cell_id & 7) as f32 / 7.0);
                albedo[idx] = (168.0 * tint * warm).clamp(30.0, 240.0) as u8;
                albedo[idx + 1] = (146.0 * tint).clamp(30.0, 235.0) as u8;
                albedo[idx + 2] = (126.0 * tint / warm.max(0.8)).clamp(30.0, 225.0) as u8;
                albedo[idx + 3] = 255;
            }
        }
    }

    let mut normal_height = vec![0u8; (size * size * 4) as usize];
    let strength = 5.5f32;
    let sample_h = |ix: i32, iy: i32| -> f32 {
        let wx = ix.rem_euclid(size as i32) as usize;
        let wy = iy.rem_euclid(size as i32) as usize;
        height_field[wy * size as usize + wx]
    };
    for y in 0..size {
        for x in 0..size {
            let ix = x as i32;
            let iy = y as i32;
            let dh_dx = (sample_h(ix + 1, iy) - sample_h(ix - 1, iy)) * strength;
            let dh_dy = (sample_h(ix, iy + 1) - sample_h(ix, iy - 1)) * strength;
            let nx = -dh_dx;
            let ny = -dh_dy;
            let nz = 1.0f32;
            let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
            let idx = ((y * size + x) * 4) as usize;
            normal_height[idx] = ((nx * inv * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
            normal_height[idx + 1] = ((ny * inv * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
            normal_height[idx + 2] = ((nz * inv * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
            normal_height[idx + 3] = (height_field[(y * size + x) as usize] * 255.0) as u8;
        }
    }
    (
        encode_rgba8_png(size, size, &albedo),
        encode_rgba8_png(size, size, &normal_height),
    )
}

pub(super) fn build_mat5_gallery_scene(
    renderer: &mut PortalGpu,
    enable_pom_and_detail: bool,
) -> (ProceduralScene, [MaterialRecord; BALL_COUNT]) {
    let mut scene = ProceduralScene::new();
    let (cobble_albedo_png, cobble_normal_height_png) = generate_cobble_maps(256);
    let albedo_decoded =
        match ingest_portal_texture(None, &cobble_albedo_png).expect("decode cobble albedo PNG") {
            PortalTextureIngest::Rgba8(img) => img,
            _ => panic!("expected RGBA8 cobble albedo"),
        };
    let normal_decoded = match ingest_portal_texture(None, &cobble_normal_height_png)
        .expect("decode cobble normal+height PNG")
    {
        PortalTextureIngest::Rgba8(img) => img,
        _ => panic!("expected RGBA8 cobble normal+height"),
    };
    let albedo_digest = albedo_decoded.digest;
    let normal_digest = normal_decoded.digest;

    let floor_id = scene.add_material(MaterialRecord {
        base_color: [0.20, 0.21, 0.24, 1.0],
        metallic: 0.0,
        roughness: 0.68,
        detail_scale_m: 0.25,
        detail_normal_strength: 0.04,
        detail_roughness_strength: 0.05,
        ..MaterialRecord::legacy_default()
    });
    scene.add_quad(
        [
            [-7.0, 0.0, 4.5],
            [7.0, 0.0, 4.5],
            [7.0, 0.0, -4.5],
            [-7.0, 0.0, -4.5],
        ],
        [0.0, 1.0, 0.0],
        4.0,
        floor_id,
    );
    let shelf_id = scene.add_material(MaterialRecord {
        base_color: [0.26, 0.27, 0.31, 1.0],
        metallic: 0.04,
        roughness: 0.55,
        detail_scale_m: 0.20,
        detail_normal_strength: 0.03,
        detail_roughness_strength: 0.04,
        ..MaterialRecord::legacy_default()
    });
    scene.add_box([0.0, 0.64, -0.56], [3.72, 0.64, 0.56], shelf_id);

    let mats = [
        // 0. Clearcoat Carmine Lacquer
        MaterialRecord {
            base_color: [0.68, 0.04, 0.07, 1.0],
            metallic: 0.62,
            roughness: 0.40,
            clearcoat_weight: 1.0,
            clearcoat_roughness: 0.05,
            clearcoat_ior: 1.62,
            ..MaterialRecord::legacy_default()
        },
        // 1. Subsurface Scattering Warm Amber Wax (Energy-Conserving Dual-Lobe BSSRDF)
        MaterialRecord {
            base_color: [0.78, 0.30, 0.12, 1.0],
            metallic: 0.0,
            roughness: 0.30,
            subsurface_weight: 0.90,
            subsurface_radius_rgb: [1.35, 0.28, 0.06],
            subsurface_anisotropy: 0.60,
            ..MaterialRecord::legacy_default()
        },
        // 2. Sheen Royal-Indigo Velvet (Estevez-Kulla Charlie / Neubelt)
        MaterialRecord {
            base_color: [0.012, 0.018, 0.09, 1.0],
            metallic: 0.0,
            roughness: 0.94,
            sheen_color: [0.82, 0.90, 1.0],
            sheen_roughness: 0.34,
            ..MaterialRecord::legacy_default()
        },
        // 3. Thin-Film Iridescent Titanium Oxide (Exact Airy / Belcour-Barla Interference)
        MaterialRecord {
            base_color: [0.26, 0.28, 0.32, 1.0],
            metallic: 0.72,
            roughness: 0.14,
            thin_film_nm: 420.0,
            ..MaterialRecord::legacy_default()
        },
        // 4. Anisotropic Brushed Brass (view-aligned poles -> clean equatorial brushed ribbon)
        MaterialRecord {
            base_color: [0.90, 0.67, 0.26, 1.0],
            metallic: 0.96,
            roughness: 0.34,
            anisotropy_strength: 0.86,
            anisotropy_rotation: 0.0,
            ..MaterialRecord::legacy_default()
        },
        // 5. Refractive Emerald Glass (IBL Transmission + Beer-Lambert volume absorption)
        MaterialRecord {
            base_color: [0.95, 1.0, 0.97, 1.0],
            metallic: 0.0,
            roughness: 0.05,
            transmission_weight: 0.96,
            ior: 1.52,
            attenuation_color: [0.14, 0.88, 0.46],
            attenuation_distance: 0.85,
            thin_walled: false,
            ..MaterialRecord::legacy_default()
        },
        // 6. Thin-Walled Crystal Bubble (zero Beer-Lambert absorption when attenuation_distance == 0)
        MaterialRecord {
            base_color: [0.96, 0.98, 1.0, 1.0],
            metallic: 0.0,
            roughness: 0.04,
            transmission_weight: 0.94,
            ior: 1.48,
            attenuation_color: [0.12, 0.86, 0.42],
            attenuation_distance: 0.0,
            thin_walled: true,
            thin_film_nm: 340.0,
            ..MaterialRecord::legacy_default()
        },
        // 7. Sculpted Relief Cobble Stone (Steep POM + textureSampleGrad + Nyquist Micro-Detail)
        MaterialRecord {
            base_color: [1.0, 1.0, 1.0, 1.0],
            metallic: 0.0,
            roughness: 0.72,
            normal_scale: 1.25,
            base_color_texture: albedo_digest,
            normal_texture: normal_digest,
            texture_samplers: [repeat_linear_sampler(); 6],
            normal_alpha_height: enable_pom_and_detail,
            height_scale: if enable_pom_and_detail { 0.075 } else { 0.0 },
            detail_scale_m: if enable_pom_and_detail { 0.06 } else { 0.0 },
            detail_normal_strength: if enable_pom_and_detail { 0.95 } else { 0.0 },
            detail_roughness_strength: if enable_pom_and_detail { 0.30 } else { 0.0 },
            ..MaterialRecord::legacy_default()
        },
    ];

    // Studio camera position matching STUDIO_YAW=0, STUDIO_PITCH=0.13, STUDIO_ZOOM=6.25, target=[0,1.20,0.02]
    let studio_cam_pos = [
        0.0f32,
        1.20 + 6.25 * 0.13f32.sin(),
        0.02 + 6.25 * 0.13f32.cos(),
    ];
    let mut final_mats = [MaterialRecord::legacy_default(); BALL_COUNT];
    for (idx, mat) in mats.into_iter().enumerate() {
        let id = scene.add_material(mat);
        final_mats[idx] = *scene.materials.last().unwrap();
        if BALLS[idx].x_axis_poles {
            scene.add_uv_sphere_view_aligned(
                BALLS[idx].center,
                SPHERE_RADIUS,
                36,
                48,
                id,
                studio_cam_pos,
            );
        } else {
            scene.add_uv_sphere(BALLS[idx].center, SPHERE_RADIUS, 36, 48, id);
        }
    }

    upload_portal_texture_rgba8(renderer, &scene.materials, &albedo_decoded)
        .expect("upload cobble albedo texture");
    upload_portal_texture_rgba8(renderer, &scene.materials, &normal_decoded)
        .expect("upload cobble normal+height texture");

    (scene, final_mats)
}
