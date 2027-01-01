// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Minimal in-process `vibe::Host` for evaluating `cinema-graph.vibe` in
//! `portal` WASM and standalone `qualia-core-db` builds where `qualia-poet-host`
//! has not registered a full `TheatreVibeEvaluator`.

use std::collections::BTreeMap;

use vibe::{eval_function, load_program, DiagCode, Diagnostic, Env, Host, LocalHost, Span, Value};

/// Lightweight host supporting the 5 stateless `Scene.*` / `Animation.orbit_spin`
/// capabilities invoked by `docs/vibe/cinema-graph.vibe`.
#[derive(Default)]
pub(super) struct TheatreLocalHost {
    inner: LocalHost,
}

fn rec_f64(v: &Value, key: &str) -> Option<f64> {
    let Value::Record(m) = v else { return None };
    match m.get(key)? {
        Value::F64(f) => Some(*f),
        Value::I64(i) => Some(*i as f64),
        Value::U64(u) => Some(*u as f64),
        _ => None,
    }
}

fn rec_u64(v: &Value, key: &str) -> Option<u64> {
    let Value::Record(m) = v else { return None };
    match m.get(key)? {
        Value::U64(u) => Some(*u),
        Value::I64(i) if *i >= 0 => Some(*i as u64),
        _ => None,
    }
}

fn rec_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    let Value::Record(m) = v else { return None };
    match m.get(key)? {
        Value::String(s) => Some(s.as_str()),
        _ => None,
    }
}

fn bad(span: Span, msg: &str) -> Diagnostic {
    Diagnostic::new(DiagCode::E702, span, msg)
}

fn scene_create(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let name = rec_str(args, "name").ok_or_else(|| bad(span, "Scene.create needs name"))?;
    Ok(Value::Record(BTreeMap::from([
        ("name".into(), Value::String(name.to_string())),
        ("nodes".into(), Value::List(vec![])),
        ("edges".into(), Value::List(vec![])),
        ("faces".into(), Value::List(vec![])),
        ("status".into(), Value::String("created".into())),
    ])))
}

fn scene_set_clear_colour(args: &Value) -> Value {
    Value::Record(BTreeMap::from([
        ("r".into(), Value::F64(rec_f64(args, "r").unwrap_or(0.0))),
        ("g".into(), Value::F64(rec_f64(args, "g").unwrap_or(0.0))),
        ("b".into(), Value::F64(rec_f64(args, "b").unwrap_or(0.0))),
        ("a".into(), Value::F64(rec_f64(args, "a").unwrap_or(1.0))),
        ("status".into(), Value::String("clear_colour_set".into())),
    ]))
}

fn scene_add_node(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let id = rec_u64(args, "id").ok_or_else(|| bad(span, "Scene.add_node needs id"))?;
    let mut rec = match args {
        Value::Record(m) => m.clone(),
        _ => BTreeMap::new(),
    };
    rec.insert("id".into(), Value::U64(id));
    rec.entry("x".into())
        .or_insert_with(|| Value::F64(rec_f64(args, "x").unwrap_or(0.0)));
    rec.entry("y".into())
        .or_insert_with(|| Value::F64(rec_f64(args, "y").unwrap_or(0.0)));
    rec.entry("z".into())
        .or_insert_with(|| Value::F64(rec_f64(args, "z").unwrap_or(0.0)));
    rec.insert("status".into(), Value::String("added".into()));
    Ok(Value::Record(rec))
}

fn scene_add_camera(args: &Value) -> Value {
    let mut rec = match args {
        Value::Record(m) => m.clone(),
        _ => BTreeMap::new(),
    };
    rec.entry("x".into())
        .or_insert_with(|| Value::F64(rec_f64(args, "x").unwrap_or(0.0)));
    rec.entry("y".into())
        .or_insert_with(|| Value::F64(rec_f64(args, "y").unwrap_or(0.0)));
    rec.entry("z".into())
        .or_insert_with(|| Value::F64(rec_f64(args, "z").unwrap_or(5.0)));
    rec.entry("fov".into())
        .or_insert_with(|| Value::F64(rec_f64(args, "fov").unwrap_or(60.0)));
    rec.entry("yaw".into())
        .or_insert_with(|| Value::F64(rec_f64(args, "yaw").unwrap_or(0.0)));
    rec.entry("pitch".into())
        .or_insert_with(|| Value::F64(rec_f64(args, "pitch").unwrap_or(0.0)));
    rec.entry("zoom".into())
        .or_insert_with(|| Value::F64(rec_f64(args, "zoom").unwrap_or(0.0)));
    rec.insert("status".into(), Value::String("camera_added".into()));
    Value::Record(rec)
}

impl Host for TheatreLocalHost {
    fn graph_query(&mut self, args: &[Value], take: u64, span: Span) -> Result<Value, Diagnostic> {
        self.inner.graph_query(args, take, span)
    }

    fn graph_stage(&mut self, term: &Value, span: Span) -> Result<Value, Diagnostic> {
        self.inner.graph_stage(term, span)
    }

    fn graph_commit(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.inner.graph_commit(span)
    }

    fn aura_validate(
        &mut self,
        node: &Value,
        shape: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        self.inner.aura_validate(node, shape, span)
    }

    fn pulse_publish(
        &mut self,
        topic: &str,
        payload: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        self.inner.pulse_publish(topic, payload, span)
    }

    fn capability_invoke(
        &mut self,
        id: &str,
        args: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match id {
            "Scene.create" => scene_create(args, span),
            "Scene.set_clear_colour" => Ok(scene_set_clear_colour(args)),
            "Scene.add_node" => scene_add_node(args, span),
            "Scene.add_camera" => Ok(scene_add_camera(args)),
            "Animation.orbit_spin" => {
                let t = match args {
                    Value::F64(f) => *f,
                    Value::I64(i) => *i as f64,
                    Value::U64(u) => *u as f64,
                    _ => rec_f64(args, "t")
                        .or_else(|| rec_f64(args, "value"))
                        .unwrap_or(0.0),
                };
                let preset_args = Value::Record(BTreeMap::from([
                    ("family".into(), Value::String("spatial_kinematics".into())),
                    ("preset".into(), Value::String("orbit_spin".into())),
                    ("t".into(), Value::F64(t)),
                ]));
                self.inner
                    .capability_invoke("Animation.evaluate_preset", &preset_args, span)
            }
            _ => self.inner.capability_invoke(id, args, span),
        }
    }
}

pub(super) fn eval_construct_theatre_local(
    src: &str,
    resources: Value,
    triples: Value,
) -> Result<Value, String> {
    let program = load_program(src).map_err(|d| d.message)?;
    let mut host = TheatreLocalHost::default();
    let mut env = Env::default();
    eval_function(
        &program,
        "construct_theatre",
        vec![resources, triples],
        &mut host,
        &mut env,
    )
    .map_err(|d| d.message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_spin_accepts_t_and_value_keys_equally() {
        let mut host = TheatreLocalHost::default();
        let span = Span::point(0);
        let by_t = host
            .capability_invoke(
                "Animation.orbit_spin",
                &Value::Record(BTreeMap::from([("t".into(), Value::F64(1.25))])),
                span,
            )
            .expect("orbit_spin with t");
        let by_value = host
            .capability_invoke(
                "Animation.orbit_spin",
                &Value::Record(BTreeMap::from([("value".into(), Value::F64(1.25))])),
                span,
            )
            .expect("orbit_spin with value");
        assert_eq!(by_t, by_value);
        let by_zero = host
            .capability_invoke(
                "Animation.orbit_spin",
                &Value::Record(BTreeMap::from([("value".into(), Value::F64(0.0))])),
                span,
            )
            .expect("orbit_spin with value=0");
        assert_ne!(by_value, by_zero);
    }
}
