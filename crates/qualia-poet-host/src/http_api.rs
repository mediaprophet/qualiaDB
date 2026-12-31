// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Host-side provider registrations connecting `qualia-poet-host` into
//! `qualia-core-db`'s dependency-inverted HTTP and theatre evaluation hooks.

#[cfg(not(target_arch = "wasm32"))]
use crate::{bridge, format_value};
#[cfg(any(not(target_arch = "wasm32"), feature = "gpu-runtime"))]
use crate::PoetSnapshot;
#[cfg(feature = "gpu-runtime")]
use qualia_core_db::render::rdf_holograph_vibe::{
    register_theatre_vibe_evaluator, TheatreVibeEvaluator,
};
#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::services::poet_api::{
    register_vibe_api_provider, NativeEvalResponse, VibeApiProvider,
};
#[cfg(any(not(target_arch = "wasm32"), feature = "gpu-runtime"))]
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Mutex, OnceLock};
#[cfg(not(target_arch = "wasm32"))]
use vibe::Diagnostic;
#[cfg(any(not(target_arch = "wasm32"), feature = "gpu-runtime"))]
use vibe::Value;

#[cfg(not(target_arch = "wasm32"))]
static STICKY_POET_HOST: OnceLock<Mutex<PoetSnapshot>> = OnceLock::new();

#[cfg(not(target_arch = "wasm32"))]
fn with_sticky_poet_host<R>(f: impl FnOnce(&mut PoetSnapshot) -> R) -> R {
    let cell = STICKY_POET_HOST.get_or_init(|| Mutex::new(PoetSnapshot::from_daemon()));
    let mut guard = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.attached {
        guard.revision = qualia_core_db::daemon_graph::graph_revision().max(1);
    }
    f(&mut guard)
}

#[cfg(not(target_arch = "wasm32"))]
fn eval_response(snapshot: &PoetSnapshot, result: Result<Value, Diagnostic>) -> NativeEvalResponse {
    match result {
        Ok(value) => NativeEvalResponse {
            ok: true,
            value: format_value(&value),
            diagnostic: None,
            revision: snapshot.revision,
            committed: snapshot.committed.len(),
            honesty: "live",
        },
        Err(error) => NativeEvalResponse {
            ok: false,
            value: String::new(),
            diagnostic: Some(error.to_string()),
            revision: snapshot.revision,
            committed: snapshot.committed.len(),
            honesty: "live",
        },
    }
}

/// Process-sticky `VibeApiProvider` backed by `PoetSnapshot::from_daemon()`.
#[cfg(not(target_arch = "wasm32"))]
pub struct StickyPoetApiProvider;

#[cfg(not(target_arch = "wasm32"))]
impl VibeApiProvider for StickyPoetApiProvider {
    fn eval(&self, source: &str, as_cell: bool, function: Option<&str>) -> NativeEvalResponse {
        with_sticky_poet_host(|snapshot| {
            let result = if let Some(function) = function {
                snapshot.eval_fn(source, function, Vec::new())
            } else if as_cell {
                snapshot.eval_cell_src(source)
            } else {
                snapshot.eval_program_src(source)
            };
            eval_response(snapshot, result)
        })
    }

    fn invoke(&self, id: &str, args: Value) -> NativeEvalResponse {
        with_sticky_poet_host(|snapshot| {
            let result = snapshot.invoke_id(id, args);
            eval_response(snapshot, result)
        })
    }

    fn negotiation_document(&self, native_available: bool) -> serde_json::Value {
        bridge::negotiation_document(native_available)
    }
}

/// `TheatreVibeEvaluator` backed by an isolated default `PoetSnapshot`.
#[cfg(feature = "gpu-runtime")]
pub struct PoetTheatreVibeEvaluator;

#[cfg(feature = "gpu-runtime")]
impl TheatreVibeEvaluator for PoetTheatreVibeEvaluator {
    fn eval_fn(&self, src: &str, name: &str, args: Vec<Value>) -> Result<Value, String> {
        let mut host = PoetSnapshot::default();
        host.eval_fn(src, name, args).map_err(|d| d.message)
    }
}

/// Register both the HTTP Vibe API provider and the theatre Vibe evaluator.
/// Safe to call once during native daemon/host startup.
pub fn register_default_providers() -> Result<(), &'static str> {
    #[cfg(not(target_arch = "wasm32"))]
    register_vibe_api_provider(Arc::new(StickyPoetApiProvider))?;
    #[cfg(feature = "gpu-runtime")]
    register_theatre_vibe_evaluator(Arc::new(PoetTheatreVibeEvaluator))?;
    Ok(())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn sticky_host_keeps_volume_open_for_commit() {
        let dir = std::env::temp_dir().join(format!(
            "q42-sticky-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("uat-sanctuary.q42");
        let path_s = path.to_string_lossy().to_string();

        with_sticky_poet_host(|snap| {
            *snap = PoetSnapshot::with_seed(Vec::new());
        });

        with_sticky_poet_host(|snap| {
            let mut rec = std::collections::BTreeMap::new();
            rec.insert("path".into(), Value::String(path_s.clone()));
            rec.insert("create".into(), Value::Bool(true));
            rec.insert("load".into(), Value::Bool(true));
            let opened = snap
                .invoke_id("GraphDatabase.volume_open", Value::Record(rec))
                .expect("volume_open");
            let Value::Record(r) = opened else {
                panic!("expected record");
            };
            assert!(
                matches!(r.get("quin_count"), Some(Value::U64(n)) if *n > 0),
                "create-on-open should seed >=1 quin"
            );
        });

        with_sticky_poet_host(|snap| {
            assert!(
                !snap.committed.is_empty(),
                "sticky host must retain volume_open load across calls"
            );
            let mut rec = std::collections::BTreeMap::new();
            rec.insert("path".into(), Value::String(path_s.clone()));
            rec.insert("sanctuary".into(), Value::Bool(true));
            snap.invoke_id("GraphDatabase.volume_commit", Value::Record(rec))
                .expect("volume_commit after sticky open");
        });

        let _ = std::fs::remove_dir_all(&dir);
    }
}
