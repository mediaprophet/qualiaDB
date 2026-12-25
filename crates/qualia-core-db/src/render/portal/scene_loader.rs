use super::*;

#[wasm_bindgen]
impl QualiaPortal {
    /// S5.8 — load the **whole body** as a set of per-organ `.10d` meshes, each painted its body-system's
    /// σ-derived RGBA, accumulated into one combined GPU mesh. This is the real-mesh render path.
    ///
    /// The CCF/HRA reference organs are authored in ONE shared body coordinate space (a brain's vertices
    /// sit at the head, a bladder's at the pelvis, skin envelops the whole body), so this **preserves
    /// each organ's TRUE position and relative size**: it accumulates the whole-body bounds across all
    /// organs and applies **one global centre + scale**, rather than normalising each organ separately
    /// (which would flatten proportions and shrink the full-body skin mesh to a dot). Governance
    /// fail-closed per organ, as in `load_10d_colored`.
    ///
    /// `organs` is a JS `Array` of objects: `{ bytes: Uint8Array, r: f32, g: f32, b: f32, a: f32 }`
    /// (per-organ colour). Any `x/y/z` fields are ignored — the mesh already carries its position.
    /// Returns `{ organs_loaded, organs_refused, total_triangles }`.
    ///
    /// Prefer [`Self::load_body_from_qualia_bundle_mixed`] for packs — that path never materialises a
    /// per-organ JS `Uint8Array` copy (critical on phones).
    pub fn load_body_organs_colored(&mut self, organs: &Array) -> Result<JsValue, JsValue> {
        let mut accum = BodyMeshAccum::new();
        let spans = Array::new();
        for i in 0..organs.length() {
            let organ = organs.get(i);
            let before = accum.positions.len() as u32;
            let bytes_val = Reflect::get(&organ, &JsValue::from_str("bytes"))
                .map_err(|_| JsValue::from_str("organ.bytes missing"))?;
            // One JS→Rust copy only (no secondary clone for CRC).
            let bytes: Vec<u8> = js_sys::Uint8Array::new(&bytes_val).to_vec();
            let r = Reflect::get(&organ, &JsValue::from_str("r"))
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(0.5) as f32;
            let g = Reflect::get(&organ, &JsValue::from_str("g"))
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(0.6) as f32;
            let b = Reflect::get(&organ, &JsValue::from_str("b"))
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(0.8) as f32;
            let a = Reflect::get(&organ, &JsValue::from_str("a"))
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0) as f32;
            let id = Reflect::get(&organ, &JsValue::from_str("id"))
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_default();
            let first_index = accum.indices.len() as u32;
            accum.append_organ_10d_with_id(&bytes, [r, g, b, a], Some(id.as_str()));
            let count = accum.positions.len() as u32 - before;
            if count > 0 {
                if id == "cotter-bend-roads" {
                    for c in &mut accum.colors[before as usize..] {
                        c[0] *= r;
                        c[1] *= g;
                        c[2] *= b;
                        c[3] *= a;
                    }
                }
                let part_positions = &accum.positions[before as usize..];
                recolor_monochrome_eucalyptus_span(
                    &id,
                    part_positions,
                    &mut accum.colors[before as usize..],
                );
                let mut min_p = [f32::INFINITY; 3];
                let mut max_p = [f32::NEG_INFINITY; 3];
                for p in part_positions {
                    for axis in 0..3 {
                        if p[axis].is_finite() {
                            min_p[axis] = min_p[axis].min(p[axis]);
                            max_p[axis] = max_p[axis].max(p[axis]);
                        }
                    }
                }
                let bounding_radius_m = if min_p[0] <= max_p[0] {
                    let dx = f64::from(max_p[0] - min_p[0]) * 0.5;
                    let dy = f64::from(max_p[1] - min_p[1]) * 0.5;
                    let dz = f64::from(max_p[2] - min_p[2]) * 0.5;
                    (dx * dx + dy * dy + dz * dz).sqrt().max(0.1)
                } else {
                    1.0
                };
                let span = js_sys::Object::new();
                Reflect::set(&span, &JsValue::from_str("id"), &JsValue::from_str(&id))?;
                Reflect::set(
                    &span,
                    &JsValue::from_str("vertex_start"),
                    &JsValue::from_f64(before as f64),
                )?;
                Reflect::set(
                    &span,
                    &JsValue::from_str("vertex_count"),
                    &JsValue::from_f64(count as f64),
                )?;
                Reflect::set(
                    &span,
                    &JsValue::from_str("first_index"),
                    &JsValue::from_f64(first_index as f64),
                )?;
                Reflect::set(
                    &span,
                    &JsValue::from_str("index_count"),
                    &JsValue::from_f64((accum.indices.len() as u32 - first_index) as f64),
                )?;
                Reflect::set(
                    &span,
                    &JsValue::from_str("bounding_radius_m"),
                    &JsValue::from_f64(bounding_radius_m),
                )?;
                spans.push(&span);
            }
        }
        let result = self.finish_body_mesh_upload(accum)?;
        Reflect::set(&result, &JsValue::from_str("parts"), &spans)?;
        self.present_misses = 0;
        Ok(result)
    }
}

/// Deterministic 3D hash-noise `[0, 1]` for per-vertex bark plate & crown dapple variation.
fn eucalypt_hash3(x: f32, y: f32, z: f32) -> f32 {
    let h = (x * 127.1 + y * 311.7 + z * 74.7).sin() * 43_758.547;
    h - h.floor()
}

fn eucalypt_vnoise3(x: f32, y: f32, z: f32) -> f32 {
    let ix = x.floor();
    let iy = y.floor();
    let iz = z.floor();
    let fx = x - ix;
    let fy = y - iy;
    let fz = z - iz;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let uz = fz * fz * (3.0 - 2.0 * fz);
    let c000 = eucalypt_hash3(ix, iy, iz);
    let c100 = eucalypt_hash3(ix + 1.0, iy, iz);
    let c010 = eucalypt_hash3(ix, iy + 1.0, iz);
    let c110 = eucalypt_hash3(ix + 1.0, iy + 1.0, iz);
    let c001 = eucalypt_hash3(ix, iy, iz + 1.0);
    let c101 = eucalypt_hash3(ix + 1.0, iy, iz + 1.0);
    let c011 = eucalypt_hash3(ix, iy + 1.0, iz + 1.0);
    let c111 = eucalypt_hash3(ix + 1.0, iy + 1.0, iz + 1.0);
    let x00 = c000 + (c100 - c000) * ux;
    let x10 = c010 + (c110 - c010) * ux;
    let x01 = c001 + (c101 - c001) * ux;
    let x11 = c011 + (c111 - c011) * ux;
    let y0 = x00 + (x10 - x00) * uy;
    let y1 = x01 + (x11 - x01) * uy;
    y0 + (y1 - y0) * uz
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let k = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * k,
        a[1] + (b[1] - a[1]) * k,
        a[2] + (b[2] - a[2]) * k,
    ]
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Some legacy `eco-intent/eucalyptus-*` `.10d` LODs have zero material tables and bake one flat
/// green colour (`~[0.22, 0.41, 0.23]`) across both trunk and crown vertices. Separate trunk/limbs
/// from canopy in the asset's own local coordinate frame and apply authentic mottled Australian
/// eucalyptus bark + dusty olive-sage crown vertex colours (calibrated from refs 01..10).
fn recolor_monochrome_eucalyptus_span(id: &str, positions: &[[f32; 3]], colors: &mut [[f32; 4]]) {
    let lower = id.to_ascii_lowercase();
    if !lower.starts_with("eucalyptus-")
        || lower.contains("rhizosphere")
        || positions.len() != colors.len()
        || positions.len() < 32
    {
        return;
    }
    // Check if the lower bole is baked flat green (g > r * 1.15) rather than authored bark.
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut sum_x = 0.0_f32;
    let mut sum_z = 0.0_f32;
    for p in positions {
        min_y = min_y.min(p[1]);
        max_y = max_y.max(p[1]);
        sum_x += p[0];
        sum_z += p[2];
    }
    let height = (max_y - min_y).max(1e-4);
    let cx = sum_x / positions.len() as f32;
    let cz = sum_z / positions.len() as f32;
    let mut max_r = 1e-4_f32;
    let mut low_total = 0usize;
    let mut low_green = 0usize;
    for (p, c) in positions.iter().zip(colors.iter()) {
        let r = (p[0] - cx).hypot(p[2] - cz);
        max_r = max_r.max(r);
        if (p[1] - min_y) / height < 0.35 {
            low_total += 1;
            if c[1] > c[0] * 1.12 && c[1] > c[2] * 1.12 {
                low_green += 1;
            }
        }
    }
    if low_total == 0 || low_green * 2 < low_total {
        return;
    }

    let cream_bark = [0.64, 0.57, 0.46];
    let dove_grey = [0.42, 0.40, 0.37];
    let buff_ochre = [0.54, 0.39, 0.25];
    let cinnamon_peel = [0.36, 0.20, 0.11];
    let basal_fissured = [0.18, 0.14, 0.11];

    let deep_olive = [0.13, 0.18, 0.085];
    let mid_sage = [0.22, 0.28, 0.145];
    let sunlit_olive = [0.32, 0.37, 0.185];

    for (p, c) in positions.iter().zip(colors.iter_mut()) {
        let y_norm = (p[1] - min_y) / height;
        let r_norm = (p[0] - cx).hypot(p[2] - cz) / max_r;
        let is_trunk_or_limb = y_norm < 0.42 || (y_norm < 0.72 && r_norm < 0.24);
        let alpha = c[3];
        if is_trunk_or_limb {
            let plate_a = eucalypt_vnoise3(
                (p[0] - cx) * 14.0 + 4.1,
                y_norm * 5.2 + 1.3,
                (p[2] - cz) * 14.0 + 8.7,
            );
            let plate_b = eucalypt_vnoise3(
                (p[0] - cx) * 28.0 + 13.7,
                y_norm * 10.5 + 5.9,
                (p[2] - cz) * 28.0 + 3.2,
            );
            let mut bark = lerp3(dove_grey, cream_bark, smoothstep(0.40, 0.56, plate_a));
            bark = lerp3(bark, buff_ochre, smoothstep(0.48, 0.62, plate_b) * 0.76);
            bark = lerp3(
                bark,
                cinnamon_peel,
                smoothstep(0.58, 0.72, plate_a * 0.52 + plate_b * 0.48) * 0.82,
            );
            let basal = 1.0 - smoothstep(0.05, 0.18, y_norm);
            bark = lerp3(bark, basal_fissured, basal * 0.78);
            *c = [bark[0], bark[1], bark[2], alpha];
        } else {
            let crown_macro = eucalypt_vnoise3(
                (p[0] - cx) * 8.0 + 3.1,
                y_norm * 7.0 + 1.7,
                (p[2] - cz) * 8.0 + 5.3,
            );
            let crown_fine = eucalypt_vnoise3(
                (p[0] - cx) * 22.0 + 17.2,
                y_norm * 18.0 + 9.4,
                (p[2] - cz) * 22.0 + 21.8,
            );
            let exposure = (y_norm * 0.55 + r_norm * 0.45).clamp(0.0, 1.0);
            let dapple = (crown_macro * 0.62 + crown_fine * 0.38) * 0.65 + exposure * 0.35;
            let leaf = if dapple < 0.5 {
                lerp3(deep_olive, mid_sage, dapple * 2.0)
            } else {
                lerp3(mid_sage, sunlit_olive, (dapple - 0.5) * 2.0)
            };
            *c = [leaf[0], leaf[1], leaf[2], alpha];
        }
    }
}
