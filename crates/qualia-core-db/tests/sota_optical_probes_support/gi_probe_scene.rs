//! Procedural Cornell Box and Glossy Reflections Ladder test scenes for WP-SOTA-15 probes.

use super::ProceduralScene;
use qualia_core_db::container_10d::MaterialRecord;

pub(super) fn build_gi_ladder_scene() -> ProceduralScene {
    let mut scene = ProceduralScene::new();

    let mut floor_mat = MaterialRecord::legacy_default();
    floor_mat.base_color = [0.18, 0.20, 0.24, 1.0];
    floor_mat.roughness = 0.06;
    floor_mat.metallic = 0.22;
    let floor_id = scene.add_material(floor_mat);

    let mut white_mat = MaterialRecord::legacy_default();
    white_mat.base_color = [0.84, 0.84, 0.84, 1.0];
    white_mat.roughness = 0.90;
    white_mat.metallic = 0.0;
    let white_id = scene.add_material(white_mat);

    let mut crimson_mat = MaterialRecord::legacy_default();
    crimson_mat.base_color = [0.95, 0.07, 0.05, 1.0];
    crimson_mat.emissive = [0.55, 0.02, 0.02];
    crimson_mat.roughness = 0.45;
    crimson_mat.metallic = 0.0;
    let crimson_id = scene.add_material(crimson_mat);

    let mut emerald_mat = MaterialRecord::legacy_default();
    emerald_mat.base_color = [0.05, 0.92, 0.14, 1.0];
    emerald_mat.emissive = [0.02, 0.50, 0.06];
    emerald_mat.roughness = 0.45;
    emerald_mat.metallic = 0.0;
    let emerald_id = scene.add_material(emerald_mat);

    let mut chrome_mat = MaterialRecord::legacy_default();
    chrome_mat.base_color = [0.94, 0.95, 0.98, 1.0];
    chrome_mat.roughness = 0.04;
    chrome_mat.metallic = 0.98;
    let chrome_id = scene.add_material(chrome_mat);

    let mut offscreen_cyan = MaterialRecord::legacy_default();
    offscreen_cyan.base_color = [0.05, 0.88, 1.0, 1.0];
    offscreen_cyan.emissive = [0.02, 3.6, 4.4];
    offscreen_cyan.roughness = 0.60;
    offscreen_cyan.metallic = 0.0;
    offscreen_cyan.double_sided = true;
    let cyan_id = scene.add_material(offscreen_cyan);

    scene.add_quad(
        [
            [-3.2, -0.85, 2.2],
            [3.2, -0.85, 2.2],
            [3.2, -0.85, -2.6],
            [-3.2, -0.85, -2.6],
        ],
        [0.0, 1.0, 0.0],
        1.0,
        floor_id,
    );
    scene.add_quad(
        [
            [-3.2, -0.85, -2.4],
            [3.2, -0.85, -2.4],
            [3.2, 2.4, -2.4],
            [-3.2, 2.4, -2.4],
        ],
        [0.0, 0.0, 1.0],
        1.0,
        white_id,
    );
    scene.add_box([-1.15, 0.15, -0.85], [0.28, 1.00, 0.28], crimson_id);
    scene.add_box([1.15, 0.15, -0.85], [0.28, 1.00, 0.28], emerald_id);
    scene.add_uv_sphere([0.0, -0.20, -0.15], 0.65, 28, 18, chrome_id);
    scene.add_quad(
        [
            [3.6, -1.2, 5.2],
            [-3.6, -1.2, 5.2],
            [-3.6, 3.2, 5.2],
            [3.6, 3.2, 5.2],
        ],
        [0.0, 0.0, -1.0],
        1.0,
        cyan_id,
    );
    scene
}

pub(super) fn build_cornell_box_scene(
    left_wall_rgb: [f32; 3],
    exterior_emitter: bool,
) -> ProceduralScene {
    let mut scene = ProceduralScene::new();
    let mut left_wall = MaterialRecord::legacy_default();
    left_wall.base_color = [left_wall_rgb[0], left_wall_rgb[1], left_wall_rgb[2], 1.0];
    left_wall.roughness = 0.92;
    left_wall.metallic = 0.0;
    let left_id = scene.add_material(left_wall);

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
        left_id,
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

    if exterior_emitter {
        let mut ext_blue = MaterialRecord::legacy_default();
        ext_blue.base_color = [0.05, 0.20, 1.0, 1.0];
        ext_blue.emissive = [0.0, 0.4, 42.0];
        ext_blue.roughness = 0.85;
        ext_blue.double_sided = true;
        let ext_id = scene.add_material(ext_blue);
        scene.add_box([1.65, 0.0, 0.0], [0.22, 0.75, 0.75], ext_id);
    }
    scene
}
