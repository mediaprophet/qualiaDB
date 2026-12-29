// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Emissive Lighting v2: Emissive Proxy BVH / Light Tree (lifts 4,096-tri WASM
//! DDGI cap to 65,536 proxies), VSM dirty-page LRU cache, incremental BLAS/TLAS
//! refit, light-portal path guiding, and Smolder multi-scattering helpers.

use std::collections::HashMap;

pub const WASM_DDGI_LEGACY_TRI_CAP: usize = 4_096;
pub const MAX_EMISSIVE_PROXIES: usize = 65_536;
pub const EMISSIVE_ROLE_APPEARANCE_ONLY: u32 = 0;
pub const EMISSIVE_ROLE_DIRECT_ONLY: u32 = 1;
pub const EMISSIVE_ROLE_GI_ONLY: u32 = 2;
pub const EMISSIVE_ROLE_FULL_COUPLED: u32 = 3;
pub const INVALID_NODE_INDEX: u32 = u32::MAX;
const LIGHT_TREE_LEAF_CAP: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmissiveProxyTri {
    pub v0: [f32; 3], pub v1: [f32; 3], pub v2: [f32; 3],
    pub radiance: [f32; 3], pub role_flags: u32, pub light_id: u32,
}

impl EmissiveProxyTri {
    pub fn area(&self) -> f32 { 0.5 * len3(cross3(sub3(self.v1, self.v0), sub3(self.v2, self.v0))) }
    pub fn mean_normal(&self) -> [f32; 3] { normalize3(cross3(sub3(self.v1, self.v0), sub3(self.v2, self.v0)), [0.0, 1.0, 0.0]) }
    pub fn centroid(&self) -> [f32; 3] { [(self.v0[0] + self.v1[0] + self.v2[0]) / 3.0, (self.v0[1] + self.v1[1] + self.v2[1]) / 3.0, (self.v0[2] + self.v1[2] + self.v2[2]) / 3.0] }
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) { (min3(min3(self.v0, self.v1), self.v2), max3(max3(self.v0, self.v1), self.v2)) }
    pub fn flux(&self) -> f32 {
        let (lum, a) = (luma(self.radiance), self.area());
        if !lum.is_finite() || !a.is_finite() || lum <= 0.0 || a <= 0.0 { 0.0 } else { lum * a * std::f32::consts::PI }
    }
    pub fn is_eligible(&self) -> bool {
        (self.role_flags & EMISSIVE_ROLE_GI_ONLY) != 0
            && is_finite3(self.v0) && is_finite3(self.v1) && is_finite3(self.v2)
            && is_finite3(self.radiance) && self.radiance[0] >= 0.0 && self.radiance[1] >= 0.0 && self.radiance[2] >= 0.0
            && self.flux() > 1.0e-8
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightTreeNode {
    pub bmin: [f32; 3], pub bmax: [f32; 3], pub flux: f32,
    pub cone_axis: [f32; 3], pub cone_cos_theta_o: f32,
    pub left_or_first: u32, pub right_or_count: u32, pub is_leaf: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EmissiveLightTree {
    pub nodes: Vec<LightTreeNode>, pub proxy_indices: Vec<u32>, pub total_flux: f32,
    pub eligible_count: usize, pub skipped_appearance_only: usize, pub truncated_over_cap: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightTreeSample {
    pub proxy_index: usize, pub light_id: u32, pub pdf: f32, pub flux: f32,
}

/// Builds an importance-weighted emissive-only proxy BVH (strictly skipping entries without `GI_ONLY` bit).
pub fn build_emissive_light_tree(proxies: &[EmissiveProxyTri]) -> EmissiveLightTree {
    let mut skipped_appearance_only = 0usize;
    let mut eligible: Vec<(u32, f32)> = Vec::new();
    for (idx, p) in proxies.iter().enumerate() {
        if (p.role_flags & EMISSIVE_ROLE_GI_ONLY) == 0 {
            skipped_appearance_only += 1;
        } else if p.is_eligible() {
            eligible.push((idx as u32, p.flux()));
        }
    }
    let mut truncated_over_cap = 0usize;
    if eligible.len() > MAX_EMISSIVE_PROXIES {
        eligible.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        truncated_over_cap = eligible.len() - MAX_EMISSIVE_PROXIES;
        eligible.truncate(MAX_EMISSIVE_PROXIES);
    }
    let mut proxy_indices: Vec<u32> = eligible.into_iter().map(|(i, _)| i).collect();
    let eligible_count = proxy_indices.len();
    let mut nodes = Vec::new();
    if eligible_count == 0 {
        return EmissiveLightTree { nodes, proxy_indices, total_flux: 0.0, eligible_count: 0, skipped_appearance_only, truncated_over_cap };
    }
    build_lt_node(&mut nodes, &mut proxy_indices, proxies, 0, eligible_count);
    let total_flux = nodes[0].flux;
    EmissiveLightTree { nodes, proxy_indices, total_flux, eligible_count, skipped_appearance_only, truncated_over_cap }
}

fn build_lt_node(nodes: &mut Vec<LightTreeNode>, indices: &mut [u32], proxies: &[EmissiveProxyTri], start: usize, end: usize) -> u32 {
    let node_idx = nodes.len() as u32;
    let (mut bmin, mut bmax, mut flux, mut axis_sum) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3], 0.0_f32, [0.0_f32; 3]);
    for &pi in &indices[start..end] {
        let p = &proxies[pi as usize];
        let (pbmin, pbmax) = p.bounds();
        bmin = min3(bmin, pbmin);
        bmax = max3(bmax, pbmax);
        let f = p.flux();
        flux += f;
        axis_sum = add3(axis_sum, scale3(p.mean_normal(), f));
    }
    let cone_axis = normalize3(axis_sum, [0.0, 1.0, 0.0]);
    let min_cos = indices[start..end].iter().fold(1.0_f32, |m, &pi| m.min(dot3(cone_axis, proxies[pi as usize].mean_normal()).clamp(-1.0, 1.0)));
    let count = end - start;
    if count <= LIGHT_TREE_LEAF_CAP {
        nodes.push(LightTreeNode { bmin, bmax, flux, cone_axis, cone_cos_theta_o: min_cos, left_or_first: start as u32, right_or_count: count as u32, is_leaf: true });
        return node_idx;
    }
    let ext = sub3(bmax, bmin);
    let axis = if ext[0] >= ext[1] && ext[0] >= ext[2] { 0 } else if ext[1] >= ext[2] { 1 } else { 2 };
    let mid = start + count / 2;
    indices[start..end].select_nth_unstable_by(count / 2, |&a, &b| {
        proxies[a as usize].centroid()[axis].total_cmp(&proxies[b as usize].centroid()[axis])
    });
    nodes.push(LightTreeNode { bmin, bmax, flux, cone_axis, cone_cos_theta_o: min_cos, left_or_first: 0, right_or_count: 0, is_leaf: false });
    let left = build_lt_node(nodes, indices, proxies, start, mid);
    let right = build_lt_node(nodes, indices, proxies, mid, end);
    nodes[node_idx as usize].left_or_first = left;
    nodes[node_idx as usize].right_or_count = right;
    node_idx
}

fn node_importance(node: &LightTreeNode, shade_pos: [f32; 3], shade_n: [f32; 3]) -> f32 {
    if node.flux <= 0.0 || !node.flux.is_finite() { return 0.0; }
    let center = scale3(add3(node.bmin, node.bmax), 0.5);
    let radius = 0.5 * len3(sub3(node.bmax, node.bmin));
    let to_c = sub3(center, shade_pos);
    let d2 = dot3(to_c, to_c).max(radius * radius).max(1.0e-4);
    let dir = normalize3(to_c, shade_n);
    let cos_s = dot3(shade_n, dir).max(0.15);
    let orient = if node.cone_cos_theta_o < 0.0 { 1.0 } else { 0.25 + 0.75 * dot3(node.cone_axis, scale3(dir, -1.0)).max(0.0) };
    node.flux * cos_s * orient / d2
}

/// Samples an eligible emissive proxy from the tree with exact hierarchical PDF.
pub fn sample_light_tree_importance(tree: &EmissiveLightTree, proxies: &[EmissiveProxyTri], shade_pos: [f32; 3], shade_normal: [f32; 3], u_in: f32) -> Option<LightTreeSample> {
    if tree.nodes.is_empty() || !u_in.is_finite() || !is_finite3(shade_pos) || !is_finite3(shade_normal) { return None; }
    let n = normalize3(shade_normal, [0.0, 1.0, 0.0]);
    let (mut u, mut cur, mut pdf) = (u_in.clamp(0.0, 0.999_999_9), 0usize, 1.0_f32);
    loop {
        let node = &tree.nodes[cur];
        if node.is_leaf {
            let slice = &tree.proxy_indices[node.left_or_first as usize..(node.left_or_first + node.right_or_count) as usize];
            let local_sum: f32 = slice.iter().map(|&pi| proxies[pi as usize].flux()).sum();
            if slice.is_empty() || local_sum <= 1.0e-12 { return None; }
            let mut rem = u * local_sum;
            let last_pi = *slice.last()?;
            for &pi in slice {
                let p = &proxies[pi as usize];
                let f = p.flux();
                if rem <= f || pi == last_pi {
                    return Some(LightTreeSample { proxy_index: pi as usize, light_id: p.light_id, pdf: (pdf * (f / local_sum)).max(1.0e-12), flux: f });
                }
                rem -= f;
            }
            return None;
        }
        let (li, ri) = (node.left_or_first as usize, node.right_or_count as usize);
        let (wl, wr) = (node_importance(&tree.nodes[li], shade_pos, n), node_importance(&tree.nodes[ri], shade_pos, n));
        let sum = wl + wr;
        if sum <= 1.0e-12 { return None; }
        let pl = wl / sum;
        if u < pl {
            pdf *= pl;
            u = (u / pl.max(1.0e-8)).clamp(0.0, 0.999_999_9);
            cur = li;
        } else {
            let pr = 1.0 - pl;
            pdf *= pr;
            u = ((u - pl) / pr.max(1.0e-8)).clamp(0.0, 0.999_999_9);
            cur = ri;
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct VsmPageKey { pub cascade: u32, pub page_x: u32, pub page_y: u32 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VsmPageTelemetry {
    pub hits: u64, pub misses: u64, pub evictions: u64, pub dirty_marks: u64,
    pub resident_pages: usize, pub capacity: usize,
}

impl VsmPageTelemetry {
    pub fn hit_rate(&self) -> f32 {
        let total = self.hits + self.misses;
        if total == 0 { 0.0 } else { self.hits as f32 / total as f32 }
    }
}

#[derive(Clone, Copy, Debug)]
struct VsmSlot { key: Option<VsmPageKey>, dirty: bool, last_used_tick: u64 }

pub struct VsmPageCache {
    vpage_grid_dim: u32, world_extent_m: f32, tick: u64,
    slots: Vec<VsmSlot>, map: HashMap<VsmPageKey, usize>,
    hits: u64, misses: u64, evictions: u64, dirty_marks: u64,
}

impl VsmPageCache {
    pub fn new(vpage_grid_dim: u32, capacity: usize, world_extent_m: f32) -> Self {
        let cap = capacity.max(1);
        Self {
            vpage_grid_dim: vpage_grid_dim.max(1), world_extent_m: world_extent_m.max(1.0), tick: 0,
            slots: vec![VsmSlot { key: None, dirty: false, last_used_tick: 0 }; cap],
            map: HashMap::with_capacity(cap), hits: 0, misses: 0, evictions: 0, dirty_marks: 0,
        }
    }

    pub fn request_page(&mut self, key: VsmPageKey) -> (usize, bool) {
        self.tick += 1;
        if let Some(&idx) = self.map.get(&key) {
            let slot = &mut self.slots[idx];
            slot.last_used_tick = self.tick;
            if slot.dirty {
                slot.dirty = false;
                self.misses += 1;
                return (idx, false);
            }
            self.hits += 1;
            return (idx, true);
        }
        self.misses += 1;
        let idx = if let Some(free) = self.slots.iter().position(|s| s.key.is_none()) {
            free
        } else {
            let victim = self.find_lru_slot().unwrap_or(0);
            if let Some(old) = self.slots[victim].key.take() {
                self.map.remove(&old);
                self.evictions += 1;
            }
            victim
        };
        self.slots[idx] = VsmSlot { key: Some(key), dirty: false, last_used_tick: self.tick };
        self.map.insert(key, idx);
        (idx, false)
    }

    pub fn mark_dirty_aabb(&mut self, cascade: u32, bmin_xz: [f32; 2], bmax_xz: [f32; 2]) -> usize {
        if !bmin_xz[0].is_finite() || !bmin_xz[1].is_finite() || !bmax_xz[0].is_finite() || !bmax_xz[1].is_finite() { return 0; }
        let (dim, half) = (self.vpage_grid_dim as f32, 0.5 * self.world_extent_m);
        let to_p = |v: f32| (((v + half) / self.world_extent_m).clamp(0.0, 0.999_999) * dim).floor() as u32;
        let (x0, x1) = (to_p(bmin_xz[0].min(bmax_xz[0])), to_p(bmin_xz[0].max(bmax_xz[0])));
        let (y0, y1) = (to_p(bmin_xz[1].min(bmax_xz[1])), to_p(bmin_xz[1].max(bmax_xz[1])));
        let mut marked = 0usize;
        for slot in &mut self.slots {
            if let Some(k) = slot.key {
                if k.cascade == cascade && k.page_x >= x0 && k.page_x <= x1 && k.page_y >= y0 && k.page_y <= y1 && !slot.dirty {
                    slot.dirty = true;
                    marked += 1;
                }
            }
        }
        self.dirty_marks += marked as u64;
        marked
    }

    pub fn evict_lru_page(&mut self) -> Option<VsmPageKey> {
        let victim = self.find_lru_slot()?;
        let key = self.slots[victim].key.take()?;
        self.slots[victim].dirty = false;
        self.map.remove(&key);
        self.evictions += 1;
        Some(key)
    }

    pub fn telemetry(&self) -> VsmPageTelemetry {
        VsmPageTelemetry { hits: self.hits, misses: self.misses, evictions: self.evictions, dirty_marks: self.dirty_marks, resident_pages: self.map.len(), capacity: self.slots.len() }
    }

    fn find_lru_slot(&self) -> Option<usize> {
        self.slots.iter().enumerate().filter(|(_, s)| s.key.is_some()).min_by_key(|(_, s)| s.last_used_tick).map(|(i, _)| i)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlasNodeBounds {
    pub bmin: [f32; 3], pub bmax: [f32; 3], pub left: u32, pub right: u32, pub leaf_prim: u32,
}

/// Refits BLAS/TLAS node AABBs bottom-up, validating child order and leaf bounds fail-closed.
pub fn refit_blas_bounds_bottom_up(nodes: &mut [BlasNodeBounds], prim_bounds: &[([f32; 3], [f32; 3])]) -> Result<([f32; 3], [f32; 3]), &'static str> {
    if nodes.is_empty() { return Err("empty BLAS node slice"); }
    let len = nodes.len();
    for i in (0..len).rev() {
        if nodes[i].leaf_prim != INVALID_NODE_INDEX {
            let (pmin, pmax) = *prim_bounds.get(nodes[i].leaf_prim as usize).ok_or("leaf primitive index out of bounds")?;
            if !is_finite3(pmin) || !is_finite3(pmax) { return Err("non-finite primitive bounds"); }
            nodes[i].bmin = min3(pmin, pmax);
            nodes[i].bmax = max3(pmin, pmax);
        } else {
            let (li, ri) = (nodes[i].left as usize, nodes[i].right as usize);
            if li <= i || ri <= i || li >= len || ri >= len { return Err("invalid internal BLAS child index order"); }
            nodes[i].bmin = min3(nodes[li].bmin, nodes[ri].bmin);
            nodes[i].bmax = max3(nodes[li].bmax, nodes[ri].bmax);
        }
    }
    Ok((nodes[0].bmin, nodes[0].bmax))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightPortal {
    pub center: [f32; 3], pub normal: [f32; 3], pub tangent_u: [f32; 3],
    pub half_width: f32, pub half_height: f32, pub radiance_hint: f32,
}

/// Computes exact spherical-excess solid-angle importance weight for portal path guiding.
pub fn portal_solid_angle_weight(portal: &LightPortal, shade_pos: [f32; 3], shade_normal: [f32; 3]) -> f32 {
    if !is_finite3(portal.center) || !is_finite3(shade_pos) || !portal.radiance_hint.is_finite()
        || portal.radiance_hint <= 0.0 || portal.half_width <= 0.0 || portal.half_height <= 0.0 { return 0.0; }
    let pn = normalize3(portal.normal, [0.0, 0.0, 1.0]);
    let to_p = sub3(portal.center, shade_pos);
    if dot3(to_p, to_p) <= 1.0e-6 { return 0.0; }
    let dir = normalize3(to_p, pn);
    let sn = normalize3(shade_normal, dir);
    if dot3(pn, scale3(dir, -1.0)) <= 0.0 || dot3(sn, dir) <= 0.0 { return 0.0; }
    let u = normalize3(portal.tangent_u, [1.0, 0.0, 0.0]);
    let v = normalize3(cross3(pn, u), [0.0, 1.0, 0.0]);
    let (hw, hh) = (portal.half_width, portal.half_height);
    let corner = |su: f32, sv: f32| normalize3(sub3(add3(portal.center, add3(scale3(u, su * hw), scale3(v, sv * hh))), shade_pos), dir);
    let (c0, c1, c2, c3) = (corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0));
    let sa = spherical_tri_area(c0, c1, c2) + spherical_tri_area(c0, c2, c3);
    (sa * dot3(sn, dir).max(0.0) * portal.radiance_hint).max(0.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmolderScatteringState {
    pub extinction: f32, pub single_scatter_albedo: f32, pub multi_scatter_albedo: f32,
    pub hg_g: f32, pub phase: f32,
}

/// Evaluates soot-dependent multi-scattering extinction, albedo boost, and HG phase.
pub fn eval_smolder_multiscatter(density: f32, soot_fraction: f32, cos_theta: f32, octaves: u32) -> SmolderScatteringState {
    let d = if density.is_finite() { density.max(0.0) } else { 0.0 };
    let soot = if soot_fraction.is_finite() { soot_fraction.clamp(0.0, 1.0) } else { 0.5 };
    let ct = if cos_theta.is_finite() { cos_theta.clamp(-1.0, 1.0) } else { 0.0 };
    let (sigma_t, ssa, g_base) = (d * (1.2 + 2.8 * soot), (0.94 - 0.72 * soot).clamp(0.08, 0.96), (0.62 - 0.28 * soot).clamp(-0.85, 0.85));
    let (mut amp, mut g, mut msa, mut phase_sum, mut w_sum, mut a_pow, mut b_pow) = (1.0_f32, g_base, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 1.0_f32);
    for _ in 0..octaves.clamp(1, 4) {
        let hg = (1.0 - g * g) / (4.0 * std::f32::consts::PI * (1.0 + g * g - 2.0 * g * ct).max(1.0e-4).powf(1.5));
        msa += b_pow * ssa * a_pow;
        phase_sum += amp * hg;
        w_sum += amp;
        amp *= 0.5; b_pow *= 0.55; a_pow *= ssa; g *= 0.5;
    }
    SmolderScatteringState { extinction: sigma_t, single_scatter_albedo: ssa, multi_scatter_albedo: msa.clamp(0.0, 0.99), hg_g: g_base, phase: phase_sum / w_sum.max(1.0e-6) }
}

/// CPU parity reference for `megalights_restir_di.wgsl::pcss_penumbra_width`.
pub fn pcss_penumbra_width_cpu(d_rec: f32, d_blk: f32, light_size: f32) -> f32 {
    if !d_rec.is_finite() || !d_blk.is_finite() || !light_size.is_finite() || d_blk <= 1.0e-6 || d_rec <= d_blk || light_size <= 0.0 { 0.0 } else { (d_rec - d_blk) * light_size / d_blk }
}

fn is_finite3(v: [f32; 3]) -> bool { v[0].is_finite() && v[1].is_finite() && v[2].is_finite() }
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn scale3(a: [f32; 3], s: f32) -> [f32; 3] { [a[0] * s, a[1] * s, a[2] * s] }
fn min3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])] }
fn max3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])] }
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn len3(a: [f32; 3]) -> f32 { dot3(a, a).sqrt() }
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn luma(c: [f32; 3]) -> f32 { 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2] }
fn normalize3(v: [f32; 3], fb: [f32; 3]) -> [f32; 3] {
    let m2 = dot3(v, v);
    if m2 > 1.0e-12 && m2.is_finite() { scale3(v, m2.sqrt().recip()) } else { fb }
}
fn spherical_tri_area(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    2.0 * dot3(a, cross3(b, c)).abs().atan2((1.0 + dot3(a, b) + dot3(b, c) + dot3(c, a)).max(1.0e-8)).abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_tri(x: f32, y: f32, z: f32, rad: f32, role: u32, id: u32) -> EmissiveProxyTri {
        EmissiveProxyTri { v0: [x, y, z], v1: [x + 1.0, y, z], v2: [x, y + 1.0, z], radiance: [rad; 3], role_flags: role, light_id: id }
    }

    #[test]
    fn light_tree_skips_appearance_only_and_lifts_4k_cap() {
        let mut proxies = vec![
            make_tri(0.0, 0.0, 0.0, 50.0, EMISSIVE_ROLE_APPEARANCE_ONLY, 99999),
            make_tri(1.0, 0.0, 0.0, 100.0, EMISSIVE_ROLE_APPEARANCE_ONLY, 99998),
            make_tri(2.0, 0.0, 0.0, 75.0, EMISSIVE_ROLE_DIRECT_ONLY, 99997),
        ];
        proxies.push(make_tri(3.0, 2.0, 0.0, 20.0, EMISSIVE_ROLE_GI_ONLY, 99996));
        for i in 0..4_999u32 {
            proxies.push(make_tri((i % 100) as f32 * 2.0, 2.0, (i / 100) as f32 * 2.0, 5.0 + (i % 10) as f32, EMISSIVE_ROLE_FULL_COUPLED, i));
        }
        let tree = build_emissive_light_tree(&proxies);
        assert!(tree.eligible_count > WASM_DDGI_LEGACY_TRI_CAP && tree.eligible_count == 5_000 && tree.skipped_appearance_only == 3);
        let sample = sample_light_tree_importance(&tree, &proxies, [10.0, 0.0, 10.0], [0.0, 1.0, 0.0], 0.37).expect("valid sample");
        assert_ne!(proxies[sample.proxy_index].role_flags & EMISSIVE_ROLE_GI_ONLY, 0);
        assert!(sample.pdf > 0.0 && sample.flux > 0.0);
    }

    #[test]
    fn vsm_dirty_page_cache_eviction_and_hit_rate() {
        let mut cache = VsmPageCache::new(16, 2, 160.0);
        let (k0, k1, k2) = (VsmPageKey { cascade: 0, page_x: 8, page_y: 8 }, VsmPageKey { cascade: 0, page_x: 9, page_y: 8 }, VsmPageKey { cascade: 0, page_x: 10, page_y: 8 });
        assert!(!cache.request_page(k0).1 && !cache.request_page(k1).1 && cache.request_page(k0).1);
        assert_eq!(cache.mark_dirty_aabb(0, [0.0, 0.0], [9.0, 9.0]), 1);
        assert!(!cache.request_page(k0).1 && !cache.request_page(k2).1);
        let t = cache.telemetry();
        assert_eq!((t.evictions, t.hits, t.misses), (1, 1, 4));
        assert!((t.hit_rate() - 0.2).abs() < 1.0e-5 && cache.evict_lru_page().is_some() && cache.telemetry().resident_pages == 1);
    }

    #[test]
    fn blas_refit_bottom_up_exact_bounds() {
        let prims = [([0.0, 0.0, 0.0], [1.0, 2.0, 1.0]), ([3.0, -1.0, 2.0], [5.0, 4.0, 6.0])];
        let mut nodes = vec![
            BlasNodeBounds { bmin: [0.0; 3], bmax: [0.0; 3], left: 1, right: 2, leaf_prim: INVALID_NODE_INDEX },
            BlasNodeBounds { bmin: [0.0; 3], bmax: [0.0; 3], left: 0, right: 0, leaf_prim: 0 },
            BlasNodeBounds { bmin: [0.0; 3], bmax: [0.0; 3], left: 0, right: 0, leaf_prim: 1 },
        ];
        assert_eq!(refit_blas_bounds_bottom_up(&mut nodes, &prims).expect("refit ok"), ([0.0, -1.0, 0.0], [5.0, 4.0, 6.0]));
        let mut bad = vec![BlasNodeBounds { bmin: [0.0; 3], bmax: [0.0; 3], left: 0, right: 0, leaf_prim: 99 }];
        assert!(refit_blas_bounds_bottom_up(&mut bad, &prims).is_err());
    }

    #[test]
    fn pcss_penumbra_monotonicity_and_portal_smolder() {
        let (w1, w2, w3) = (pcss_penumbra_width_cpu(2.0, 1.0, 0.5), pcss_penumbra_width_cpu(4.0, 1.0, 0.5), pcss_penumbra_width_cpu(4.0, 1.0, 1.5));
        assert!(w1 > 0.0 && w2 > w1 && w3 > w2 && pcss_penumbra_width_cpu(1.0, 1.0, 0.5) == 0.0 && pcss_penumbra_width_cpu(2.0, 0.0, 0.5) == 0.0);
        let portal = LightPortal { center: [0.0, 2.0, 4.0], normal: [0.0, 0.0, -1.0], tangent_u: [1.0, 0.0, 0.0], half_width: 1.0, half_height: 1.0, radiance_hint: 5.0 };
        assert!(portal_solid_angle_weight(&portal, [0.0, 2.0, 0.0], [0.0, 0.0, 1.0]) > 0.0);
        assert_eq!(portal_solid_angle_weight(&portal, [0.0, 2.0, 8.0], [0.0, 0.0, -1.0]), 0.0);
        let (sm_lo, sm_hi) = (eval_smolder_multiscatter(0.8, 0.2, 0.5, 1), eval_smolder_multiscatter(0.8, 0.2, 0.5, 4));
        assert!(sm_hi.multi_scatter_albedo > sm_lo.multi_scatter_albedo && sm_hi.phase > 0.0);
    }
}
