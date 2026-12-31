// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Integration tests verifying `qualia-poet-host`'s `TheatreVibeEvaluator` wiring
//! into `qualia-core-db`'s `render::rdf_holograph_vibe` hook.

use std::collections::BTreeMap;
use std::sync::Arc;

use qualia_core_db::render::rdf_holograph::RdfHolographScene;
use qualia_core_db::render::rdf_holograph_vibe::{
    layout_rdf_with_vibe_into, register_theatre_vibe_evaluator, CINEMA_GRAPH_VIBE,
};
use qualia_poet_host::http_api::PoetTheatreVibeEvaluator;
use qualia_poet_host::PoetSnapshot;
use vibe::Value;

const FOAF: &str = r#"@prefix foaf: <http://xmlns.com/foaf/0.1/> .
@prefix ex: <http://ex/> .
ex:alice foaf:knows ex:bob .
ex:bob foaf:knows ex:carol .
ex:carol foaf:knows ex:alice .
ex:alice foaf:name "Alice" .
"#;

const STAR: &str = r#"@prefix ex: <http://ex/> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
ex:nucleus rdf:type ex:Core .
ex:nucleus ex:emits ex:photon .
ex:nucleus ex:binds ex:electron .
"#;

#[test]
fn cinema_graph_vibe_evals_via_poet_snapshot() {
    let mut rec = BTreeMap::new();
    rec.insert("id".into(), Value::U64(1));
    rec.insert("kind".into(), Value::String("instance".into()));
    rec.insert("name".into(), Value::String("alice".into()));
    rec.insert("degree".into(), Value::F64(1.0));
    let mut host = PoetSnapshot::default();
    host.eval_fn(
        CINEMA_GRAPH_VIBE,
        "construct_theatre",
        vec![Value::List(vec![Value::Record(rec)]), Value::List(vec![])],
    )
    .unwrap_or_else(|e| panic!("eval construct_theatre: {e}"));
}

#[test]
fn registered_theatre_evaluator_places_star_and_foaf() {
    let _ = register_theatre_vibe_evaluator(Arc::new(PoetTheatreVibeEvaluator));

    let mut star_scene = Box::new(RdfHolographScene::empty());
    let (_, kind) =
        layout_rdf_with_vibe_into("text/turtle", STAR, CINEMA_GRAPH_VIBE, &mut star_scene)
            .expect("star layout");
    assert_eq!(kind, "vibe");
    assert!(star_scene
        .labels()
        .iter()
        .any(|l| l.name_str() == "electron" && l.kind == "instance"));
    assert!(star_scene
        .labels()
        .iter()
        .any(|l| l.name_str() == "Core" && l.kind == "class"));
    assert!(star_scene.labels().iter().any(|l| l.kind == "plane"));

    let mut foaf_scene = Box::new(RdfHolographScene::empty());
    let (cam, kind) =
        layout_rdf_with_vibe_into("text/turtle", FOAF, CINEMA_GRAPH_VIBE, &mut foaf_scene)
            .expect("foaf layout");
    assert_eq!(kind, "vibe", "construct_theatre must author the theatre");
    assert!(foaf_scene.node_count() >= 5);
    assert!(foaf_scene.labels().iter().any(|l| l.name_str() == "alice"));
    assert!(foaf_scene.labels().iter().any(|l| l.kind == "predicate"));
    let resources: Vec<_> = foaf_scene
        .labels()
        .iter()
        .filter(|l| l.kind != "predicate" && l.kind != "plane")
        .collect();
    assert!(resources.len() >= 3);
    let mut min_sep = f32::MAX;
    for i in 0..resources.len() {
        for j in (i + 1)..resources.len() {
            let d = (resources[i].position[0] - resources[j].position[0]).hypot(
                (resources[i].position[2] - resources[j].position[2])
                    .hypot(resources[i].position[1] - resources[j].position[1]),
            );
            min_sep = min_sep.min(d);
        }
    }
    assert!(min_sep > 0.35, "FOAF resources must sit apart (sep={min_sep})");
    assert!(cam.yaw > 0.3 && cam.pitch > 0.3);
}
