//! Registered authored tissue lens. The plane cap and lumen picks still come
//! from the signed tetrahedra. Sampled contour vertices are checked within
//! one field-cell diagonal. Independent discretizations can leave open seams.
use super::*;
use crate::render::portal_load_10d::decode_load_10d_exterior;

type Point = [f64; 3];
fn delta(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}

/// Bound registration on the visible intersection in physical metres.
pub(super) struct ContourIndex {
    width: f64,
    origin: Point,
    buckets: BTreeMap<[i32; 3], Vec<[Point; 2]>>,
    entries: usize,
    distance_checks_left: usize,
}

impl ContourIndex {
    fn cell(&self, p: Point) -> [i32; 3] {
        std::array::from_fn(|i| ((p[i] - self.origin[i]) / self.width).floor() as i32)
    }
    fn add(&mut self, segment: [Point; 2]) -> Result<(), String> {
        let [a, b] = segment.map(|p| self.cell(p));
        for z in a[2].min(b[2])..=a[2].max(b[2]) {
            for y in a[1].min(b[1])..=a[1].max(b[1]) {
                for x in a[0].min(b[0])..=a[0].max(b[0]) {
                    self.entries += 1;
                    if self.entries > MAX_SECTION_PATCHES {
                        return Err(
                            "Authored section exceeds its contour registration budget".into()
                        );
                    }
                    self.buckets.entry([x, y, z]).or_default().push(segment);
                }
            }
        }
        Ok(())
    }
    fn near(&mut self, p: Point) -> Result<bool, String> {
        let [x, y, z] = self.cell(p);
        for k in z - 1..=z + 1 {
            for j in y - 1..=y + 1 {
                for i in x - 1..=x + 1 {
                    if let Some(segments) = self.buckets.get(&[i, j, k]) {
                        for &[a, b] in segments {
                            self.distance_checks_left = self.distance_checks_left.checked_sub(1)
                                .ok_or("Authored contour comparison exceeds its work budget")?;
                            let axis = delta(b, a);
                            let d = delta(p, a);
                            let t = (dot(d, axis) / dot(axis, axis).max(f64::MIN_POSITIVE))
                                .clamp(0., 1.);
                            let residual = std::array::from_fn(|n| d[n] - t * axis[n]);
                            if dot(residual, residual) <= self.width * self.width {
                                return Ok(true);
                            }
                        }
                    }
                }
            }
        }
        Ok(false)
    }
    pub(super) fn check_signed_boundary(&mut self, polygon: &[SliceSample]) -> Result<(), String> {
        for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
            let point = if a.sdf == 0.0 {
                a.position
            } else if a.sdf.signum() != b.sdf.signum() {
                interpolate(a.position, b.position, a.sdf, b.sdf)
            } else {
                continue;
            };
            if !self.near(point)? {
                return Err("Signed section edge diverges from the authored tissue contour by more than one field-cell diagonal".into());
            }
        }
        Ok(())
    }
}

/// Trilinear level-set residual at an authored point. Reject unregistered
/// transforms instead of silently fitting the mesh into the SDFB volume.
fn validate_point(grid: &SampleLattice, p: Point, tolerance: f64) -> Result<(), String> {
    let mut cell = [0usize; 3];
    let mut fraction = [0.; 3];
    for axis in 0..3 {
        let q = (p[axis] - grid.origin[axis]) / grid.spacing[axis];
        if !q.is_finite() || q < -1e-5 || q > (grid.dims[axis] - 1) as f64 + 1e-5 {
            return Err("Authored tissue lies outside the physical SDFB sampling bounds".into());
        }
        cell[axis] = (q.max(0.).floor() as usize).min(grid.dims[axis] - 2);
        fraction[axis] = (q - cell[axis] as f64).clamp(0., 1.);
    }
    let mut phi = 0.;
    for offset in CORNERS {
        let corner = std::array::from_fn(|i| cell[i] + offset[i]);
        let weight = (0..3)
            .map(|i| {
                if offset[i] == 1 {
                    fraction[i]
                } else {
                    1. - fraction[i]
                }
            })
            .product::<f64>();
        phi += weight * grid.distances[grid_index(corner, grid.dims)];
    }
    if phi.abs() > tolerance {
        return Err(
            "Authored tissue diverges from the signed surface by more than one field-cell diagonal"
                .into(),
        );
    }
    Ok(())
}

fn normal_at(p: Point, triangle: [Point; 3], normals: [[f32; 3]; 3]) -> Option<[f32; 3]> {
    if let Some(i) = triangle.iter().position(|v| *v == p) {
        return Some(normals[i]);
    }
    let u = delta(triangle[1], triangle[0]);
    let v = delta(triangle[2], triangle[0]);
    let w = delta(p, triangle[0]);
    let face = cross(u, v);
    let area = dot(face, face);
    if area == 0.0 {
        return None;
    }
    let b = dot(cross(w, v), face) / area;
    let c = dot(cross(u, w), face) / area;
    let n = std::array::from_fn(|i| {
        (1. - b - c) * f64::from(normals[0][i])
            + b * f64::from(normals[1][i])
            + c * f64::from(normals[2][i])
    });
    let length = dot(n, n).sqrt();
    (length > 1e-12 && length.is_finite()).then(|| n.map(|x| (x / length) as f32))
}

pub(super) fn cutaway(
    bytes: &[u8],
    view: SdfBrickView<'_>,
    plane: SectionPlane,
    companion: Option<&BoundLeafEmfCompanion<'_>>,
) -> Result<SdfCutawaySurface, String> {
    let input = decode_load_10d_exterior(bytes, false, None, true)?;
    if input.field_representation != "QuantizedMesh"
        || input.indices.is_empty()
        || input.positions.len() > MAX_VERTICES
        || input.indices.len() / 3 > MAX_TRIANGLES
    {
        return Err("Registered clipping requires a bounded indexed authored surface".into());
    }
    let normals = input
        .normals
        .as_deref()
        .ok_or("Registered clipping requires authored vertex normals")?;
    if input.materials.len() > 1 || !input.colors.is_empty() {
        return Err("Registered clipping supports a single optically bound tissue material".into());
    }
    let wall = view
        .bricks()
        .next()
        .ok_or("Missing SDFB tissue")?
        .wall_semantic_id();
    if view.bricks().any(|b| b.wall_semantic_id() != wall) {
        return Err("Authored clipping requires an unambiguous SDFB tissue identity".into());
    }
    let grid = sample_lattice(view)?;
    let tolerance = dot(grid.spacing, grid.spacing).sqrt();
    let mut extents = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
    for &p in &input.positions {
        validate_point(&grid, p.map(f64::from), tolerance)?;
        for i in 0..3 {
            extents[0][i] = extents[0][i].min(p[i]);
            extents[1][i] = extents[1][i].max(p[i]);
        }
    }
    let bounds: Vec<_> = plane.boundaries().collect();
    let mut contours: Vec<_> = bounds
        .iter()
        .map(|_| ContourIndex {
            width: tolerance,
            origin: grid.origin,
            buckets: BTreeMap::new(),
            entries: 0,
            distance_checks_left: super::super::MAX_EDGE_PROBES,
        })
        .collect();
    let mut mesh = MeshBuilder::default();
    let mut retained_normals = Vec::<[f32; 3]>::new();
    for indices in input.indices.chunks_exact(3) {
        let ids = [
            indices[0] as usize,
            indices[1] as usize,
            indices[2] as usize,
        ];
        if ids.iter().any(|&i| i >= input.positions.len()) {
            return Err("Invalid authored tissue index".into());
        }
        let tri = ids.map(|i| input.positions[i].map(f64::from));
        let ns = ids.map(|i| normals[i]);
        validate_point(
            &grid,
            std::array::from_fn(|i| (tri[0][i] + tri[1][i] + tri[2][i]) / 3.),
            tolerance,
        )?;
        let mut poly = tri.to_vec();
        for (&boundary, contour) in bounds.iter().zip(&mut contours) {
            poly = clip_polygon(&poly, |p| plane_value(boundary, p));
            for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
                if plane_value(boundary, a).abs() <= tolerance * 1e-8
                    && plane_value(boundary, b).abs() <= tolerance * 1e-8
                {
                    contour.add([a, b])?;
                }
            }
        }
        mesh.append(&poly, PickSurfaceRegion::UncutSurface, wall)?;
        retained_normals.resize(mesh.positions.len(), [0.; 3]);
        for &p in &poly {
            let key = (
                0,
                p.map(|x| {
                    if x as f32 == 0. {
                        0
                    } else {
                        (x as f32).to_bits()
                    }
                }),
            );
            if let Some(&i) = mesh.vertices.get(&key) {
                let n = normal_at(p, tri, ns).ok_or("Degenerate authored section normal")?;
                let old = &mut retained_normals[i as usize];
                if *old != [0.; 3] && dot(old.map(f64::from), n.map(f64::from)) < 0.999 {
                    return Err(
                        "Registered clipping encountered an unsupported split-normal seam".into(),
                    );
                }
                *old = n;
            }
        }
    }
    for (&boundary, contour) in bounds.iter().zip(&mut contours) {
        section(view, &grid, boundary, &mut mesh, Some(contour))?;
    }
    for &p in &mesh.positions[retained_normals.len()..] {
        let p = p.map(f64::from);
        let boundary = bounds
            .iter()
            .min_by(|a, b| {
                plane_value(**a, p)
                    .abs()
                    .total_cmp(&plane_value(**b, p).abs())
            })
            .unwrap();
        retained_normals.push([boundary[0] as f32, boundary[1] as f32, boundary[2] as f32]);
    }
    let center = std::array::from_fn(|i| 0.5 * (extents[0][i] + extents[1][i]));
    let span = (0..3)
        .map(|i| extents[1][i] - extents[0][i])
        .fold(1e-6, f32::max);
    let mut result = mesh.finish(
        center,
        span,
        extents,
        companion,
        input.materials.first().copied(),
    )?;
    result.normals = Some(retained_normals);
    Ok(result)
}
