//! Curve skeletonization, dual-quaternion skinning, position-based dynamics,
//! medial-axis extraction, and smooth SDF blending host seams.

use super::super::args;
use super::biome_sampling_and_geodesics::{
    checked_index, map_err, pt3_value, pts3, pts3_value, rec_pt3, tri3,
};
use qualia_core_db::specialized_libs::computational_geometry as cg;
use vibe::{Diagnostic, Span, Value};

/// `ComputationalGeometry.curve_skeleton` — contract a mesh to a 1-D skeleton
/// and extract the node/parent graph.
///
/// `{vertices:[…], triangles:[…], iterations?, initial_weight?, merge_eps?}` →
/// `{nodes:[x,y,z,…], parents:[i32,…], count, contracted:[x,y,z,…]}`.
pub fn curve_skeleton_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let vertices = pts3(
        args::rec(args_v, "vertices").ok_or_else(|| args::bad(span, "missing 'vertices'"))?,
        span,
        "vertices",
    )?;
    let triangles = tri3(
        args::rec(args_v, "triangles").ok_or_else(|| args::bad(span, "missing 'triangles'"))?,
        span,
        "triangles",
    )?;
    let iters = args::rec_u64(args_v, "iterations").unwrap_or(8) as usize;
    let w0 = args::rec_f64(args_v, "initial_weight").unwrap_or(1.0);
    let merge_eps = args::rec_f64(args_v, "merge_eps").unwrap_or(1e-3);
    let n = vertices.len();
    let mut sum = vec![cg::Point3::default(); n];
    let mut cnt = vec![0u32; n];
    let mut work = vertices.clone();
    cg::contract_to_skeleton(
        &vertices, &triangles, iters, w0, &mut sum, &mut cnt, &mut work,
    )
    .map_err(|e| map_err(span, e))?;
    let mut node_of = vec![0u32; n];
    let mut nodes = vec![cg::Point3::default(); n];
    let mut parents = vec![0u32; n];
    let mut queue = vec![0u32; n];
    let nn = cg::extract_skeleton_graph(
        &work,
        &triangles,
        merge_eps,
        &mut node_of,
        &mut nodes,
        &mut parents,
        &mut queue,
    )
    .map_err(|e| map_err(span, e))?;
    Ok(args::record([
        ("nodes", pts3_value(&nodes[..nn])),
        (
            "parents",
            Value::List(
                parents[..nn]
                    .iter()
                    .map(|&p| Value::U64(p as u64))
                    .collect(),
            ),
        ),
        ("count", Value::U64(nn as u64)),
        ("contracted", pts3_value(&work)),
    ]))
}

/// `ComputationalGeometry.dqs_skin` — dual-quaternion blend skinning.
///
/// `{vertices:[…], bones:[{q:[x,y,z,w], t:[x,y,z]},…], weights:[[w,…],…]}` →
/// `{vertices:[…]}`.
pub fn dqs_skin_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let vertices = pts3(
        args::rec(args_v, "vertices").ok_or_else(|| args::bad(span, "missing 'vertices'"))?,
        span,
        "vertices",
    )?;
    let bone_list = args::rec(args_v, "bones")
        .and_then(args::list)
        .ok_or_else(|| args::bad(span, "missing 'bones' list of {q,t} records"))?;
    let mut bones = Vec::with_capacity(bone_list.len());
    for b in bone_list {
        let q = args::rec_f64_list(b, "q")
            .ok_or_else(|| args::bad(span, "bone 'q' must be [x,y,z,w]"))?;
        let t = args::rec_f64_list(b, "t")
            .ok_or_else(|| args::bad(span, "bone 't' must be [x,y,z]"))?;
        if q.len() != 4 || t.len() != 3 {
            return Err(args::bad(span, "bone 'q' must have 4, 't' 3 components"));
        }
        bones.push(cg::DualQuaternion::from_rotation_translation(
            cg::math_geometry::Quaternion {
                w: q[3],
                x: q[0],
                y: q[1],
                z: q[2],
            },
            cg::Point3::new(t[0], t[1], t[2]),
        ));
    }
    let weight_rows = args::rec(args_v, "weights")
        .and_then(args::list)
        .ok_or_else(|| args::bad(span, "missing 'weights' list of per-vertex rows"))?;
    if weight_rows.len() != vertices.len() {
        return Err(args::bad(
            span,
            "'weights' row count must equal vertex count",
        ));
    }
    let mut out = Vec::with_capacity(vertices.len());
    for (v, row_v) in vertices.iter().zip(weight_rows.iter()) {
        let row =
            args::f64s(row_v).ok_or_else(|| args::bad(span, "weight rows must be f64 lists"))?;
        out.push(cg::dqs_skin_vertex(*v, &bones, &row).map_err(|e| map_err(span, e))?);
    }
    Ok(args::record([("vertices", pts3_value(&out))]))
}

/// `ComputationalGeometry.pbd_step` — one position-based-dynamics step.
///
/// `{positions:[…], inv_masses?, edges:[[a,b,rest?],…], tets:[[a,b,c,d,rest?],…],
///  gravity?, damping?, dt, iterations?, ground_z?}` →
/// `{positions:[…], max_residual, iterations_run}`.
pub fn pbd_step_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let mut positions = pts3(
        args::rec(args_v, "positions").ok_or_else(|| args::bad(span, "missing 'positions'"))?,
        span,
        "positions",
    )?;
    let n = positions.len();
    let inv_masses = args::rec_f64_list(args_v, "inv_masses").unwrap_or_else(|| vec![1.0; n]);
    let mut constraints = Vec::new();
    if let Some(e) = args::rec(args_v, "edges").and_then(args::list) {
        for row in e {
            let c =
                args::f64s(row).ok_or_else(|| args::bad(span, "edge rows must be [a,b,rest?]"))?;
            if c.len() < 2 {
                return Err(args::bad(span, "edge rows must be [a,b,rest?]"));
            }
            let (a, b) = (
                checked_index(c[0], n, span, "edges")?,
                checked_index(c[1], n, span, "edges")?,
            );
            let rest = if c.len() > 2 {
                c[2]
            } else {
                let (pa, pb) = (positions[a as usize], positions[b as usize]);
                ((pa.x - pb.x).powi(2) + (pa.y - pb.y).powi(2) + (pa.z - pb.z).powi(2)).sqrt()
            };
            constraints.push(cg::PbdConstraint::Distance { a, b, rest });
        }
    }
    if let Some(t) = args::rec(args_v, "tets").and_then(args::list) {
        for row in t {
            let c = args::f64s(row)
                .ok_or_else(|| args::bad(span, "tet rows must be [a,b,c,d,rest?]"))?;
            if c.len() < 4 {
                return Err(args::bad(span, "tet rows must be [a,b,c,d,rest?]"));
            }
            let rest = if c.len() > 4 { c[4] } else { 0.0 };
            constraints.push(cg::PbdConstraint::Volume {
                a: checked_index(c[0], n, span, "tets")?,
                b: checked_index(c[1], n, span, "tets")?,
                c: checked_index(c[2], n, span, "tets")?,
                d: checked_index(c[3], n, span, "tets")?,
                rest,
            });
        }
    }
    let gravity = if args::rec_f64_list(args_v, "gravity").is_some() {
        rec_pt3(args_v, "gravity", span)?
    } else {
        cg::Point3::new(0.0, 0.0, -9.81)
    };
    let damping = args::rec_f64(args_v, "damping").unwrap_or(0.02);
    let dt = args::rec_f64(args_v, "dt").ok_or_else(|| args::bad(span, "missing 'dt'"))?;
    let iters = args::rec_u64(args_v, "iterations").unwrap_or(10) as usize;
    let ground_z = args::rec_f64(args_v, "ground_z").unwrap_or(f64::NEG_INFINITY);
    let mut previous = positions.clone();
    let receipt = cg::pbd_step(
        &mut positions,
        &mut previous,
        &inv_masses,
        &constraints,
        gravity,
        damping,
        dt,
        iters,
        ground_z,
    )
    .map_err(|e| map_err(span, e))?;
    Ok(args::record([
        ("positions", pts3_value(&positions)),
        ("max_residual", Value::F64(receipt.max_residual)),
        ("iterations_run", Value::U64(receipt.iterations_run as u64)),
    ]))
}

/// `ComputationalGeometry.medial_axis_3d` — Voronoi-pole medial-axis
/// extraction from a sampled oriented surface.
///
/// `{points:[…], normals:[…]}` → `{samples:[{pole,radius,outer},…], count}`.
pub fn medial_axis_3d_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let points = pts3(
        args::rec(args_v, "points").ok_or_else(|| args::bad(span, "missing 'points'"))?,
        span,
        "points",
    )?;
    let normals = pts3(
        args::rec(args_v, "normals").ok_or_else(|| args::bad(span, "missing 'normals'"))?,
        span,
        "normals",
    )?;
    let cap = 2 * points.len() + 16;
    let mut out = vec![
        cg::MedialSample {
            pole: cg::Point3::default(),
            radius: 0.0,
            outer: false,
        };
        cap
    ];
    let mut tets = vec![[0u32; 4]; 4 * points.len() + 16];
    let n = cg::extract_medial_axis_3d(&points, &normals, &mut out, &mut tets)
        .map_err(|e| map_err(span, e))?;
    let samples = Value::List(
        out[..n]
            .iter()
            .map(|s| {
                args::record([
                    ("pole", pt3_value(s.pole)),
                    ("radius", Value::F64(s.radius)),
                    ("outer", Value::Bool(s.outer)),
                ])
            })
            .collect(),
    );
    Ok(args::record([
        ("samples", samples),
        ("count", Value::U64(n as u64)),
    ]))
}

/// `ComputationalGeometry.sdf_smooth` — smooth Boolean blend of two signed
/// distances (`union`, `intersection`/`intersect`, `difference`/`subtract`).
///
/// `{d1, d2, op, k?}` → `{d}`.
pub fn sdf_smooth_host(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let d1 = args::rec_f64(args_v, "d1").ok_or_else(|| args::bad(span, "missing 'd1'"))?;
    let d2 = args::rec_f64(args_v, "d2").ok_or_else(|| args::bad(span, "missing 'd2'"))?;
    let op = args::rec_str(args_v, "op").ok_or_else(|| args::bad(span, "missing 'op'"))?;
    let k = args::rec_f64(args_v, "k").unwrap_or(0.1);
    let op = match op {
        "union" => cg::SdfOp::Union,
        "intersection" | "intersect" => cg::SdfOp::Intersection,
        "difference" | "subtract" => cg::SdfOp::Difference,
        other => {
            return Err(args::bad(
                span,
                format!("unknown sdf op '{other}' (union|intersect|subtract)"),
            ))
        }
    };
    Ok(args::record([(
        "d",
        Value::F64(cg::sdf_compose_smooth(d1, d2, op, k)),
    )]))
}

#[cfg(test)]
#[path = "skinning_and_medial_sdf_tests.rs"]
mod tests;
