//! Bounded HTTP adapters for POET's native evaluation capabilities.
//!
//! These handlers expose the same `PoetSnapshot` and NLP implementations used
//! by the desktop host. They deliberately return execution failures as typed
//! JSON responses so browser clients can render honest diagnostics.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use axum::{
    body::Bytes,
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};

/// Outcome returned by a registered `VibeApiProvider`.
#[derive(Debug, Clone, Serialize)]
pub struct NativeEvalResponse {
    pub ok: bool,
    pub value: String,
    pub diagnostic: Option<String>,
    pub revision: u64,
    pub committed: usize,
    pub honesty: &'static str,
}

/// Dependency-inverted Vibe host port registered by `qualia-poet-host` at host startup.
pub trait VibeApiProvider: Send + Sync + 'static {
    fn eval(&self, source: &str, as_cell: bool, function: Option<&str>) -> NativeEvalResponse;
    fn invoke(&self, id: &str, args: vibe::Value) -> NativeEvalResponse;
    fn negotiation_document(&self, native_available: bool) -> serde_json::Value;
}

static VIBE_API_PROVIDER: OnceLock<Arc<dyn VibeApiProvider>> = OnceLock::new();

/// Install the process-wide Vibe HTTP API provider during native host startup.
pub fn register_vibe_api_provider(
    provider: Arc<dyn VibeApiProvider>,
) -> Result<(), &'static str> {
    VIBE_API_PROVIDER
        .set(provider)
        .map_err(|_| "a Vibe API provider is already registered")
}

fn provider_unavailable_response() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(serde_json::json!({
            "ok": false,
            "code": "vibe_host_unavailable",
            "diagnostic": "Native Vibe host provider is not registered"
        })),
    )
        .into_response()
}

/// Response helper for `/vibe/capabilities`.
pub fn negotiation_document_response(native_available: bool) -> Response {
    match VIBE_API_PROVIDER.get() {
        Some(provider) => (
            StatusCode::OK,
            Json(provider.negotiation_document(native_available)),
        )
            .into_response(),
        None => provider_unavailable_response(),
    }
}

pub const POET_PAYLOAD_LIMIT_BYTES: usize = 64 * 1024;
const MAX_JSON_DEPTH: usize = 32;
const MAX_JSON_NODES: usize = 4096;

#[derive(Debug, Deserialize)]
pub struct NativeEvalRequest {
    pub source: String,
    #[serde(default)]
    pub as_cell: bool,
    #[serde(default)]
    pub function: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NativeInvokeRequest {
    pub id: String,
    #[serde(default)]
    pub args: serde_json::Value,
}

#[derive(Debug, Deserialize)]
pub struct NativeGazetteerRequest {
    pub source: String,
}

#[derive(Debug, Serialize)]
pub struct GazetteerHitDto {
    pub surface: String,
    pub iri: String,
    pub kind: String,
}

#[derive(Debug, Serialize)]
pub struct NativeGazetteerResponse {
    pub ok: bool,
    pub token_count: usize,
    pub sentence_count: usize,
    pub sealed: usize,
    pub hits: Vec<GazetteerHitDto>,
    pub diagnostic: Option<String>,
}

#[derive(Debug, Deserialize)]
struct IntentTarget {
    value: String,
}

#[derive(Debug, Deserialize)]
struct NativeIntentEnvelope {
    action_type: String,
    target_identifier: IntentTarget,
    #[serde(default)]
    parameters: serde_json::Value,
}

fn decode_json<T: serde::de::DeserializeOwned>(body: &Bytes) -> Result<T, Response> {
    if body.len() > POET_PAYLOAD_LIMIT_BYTES {
        return Err((
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(serde_json::json!({
                "ok": false,
                "code": "payload_too_large",
                "diagnostic": format!("POET requests are limited to {POET_PAYLOAD_LIMIT_BYTES} bytes")
            })),
        )
            .into_response());
    }
    serde_json::from_slice(body).map_err(|error| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "ok": false,
                "code": "invalid_json",
                "diagnostic": error.to_string()
            })),
        )
            .into_response()
    })
}

/// HTTP `eval` handler.
pub async fn eval_handler(body: Bytes) -> Response {
    let request: NativeEvalRequest = match decode_json(&body) {
        Ok(request) => request,
        Err(response) => return response,
    };

    let Some(provider) = VIBE_API_PROVIDER.get() else {
        return provider_unavailable_response();
    };
    let response = provider.eval(&request.source, request.as_cell, request.function.as_deref());
    Json(response).into_response()
}

fn json_to_vibe(
    value: serde_json::Value,
    depth: usize,
    nodes: &mut usize,
) -> Result<vibe::Value, &'static str> {
    if depth > MAX_JSON_DEPTH {
        return Err("invoke arguments exceed the maximum nesting depth");
    }
    *nodes += 1;
    if *nodes > MAX_JSON_NODES {
        return Err("invoke arguments contain too many values");
    }

    Ok(match value {
        serde_json::Value::Null => vibe::Value::Null,
        serde_json::Value::Bool(value) => vibe::Value::Bool(value),
        serde_json::Value::Number(value) => {
            if let Some(value) = value.as_i64() {
                vibe::Value::I64(value)
            } else if let Some(value) = value.as_u64() {
                vibe::Value::U64(value)
            } else if let Some(value) = value.as_f64() {
                vibe::Value::F64(value)
            } else {
                return Err("invoke argument contains an unsupported number");
            }
        }
        serde_json::Value::String(value) => vibe::Value::String(value),
        serde_json::Value::Array(values) => vibe::Value::List(
            values
                .into_iter()
                .map(|value| json_to_vibe(value, depth + 1, nodes))
                .collect::<Result<Vec<_>, _>>()?,
        ),
        serde_json::Value::Object(values) => {
            let mut record = BTreeMap::new();
            for (key, value) in values {
                record.insert(key, json_to_vibe(value, depth + 1, nodes)?);
            }
            vibe::Value::Record(record)
        }
    })
}

/// HTTP `invoke` handler.
pub async fn invoke_handler(body: Bytes) -> Response {
    let request: NativeInvokeRequest = match decode_json(&body) {
        Ok(request) => request,
        Err(response) => return response,
    };
    if request.id.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "ok": false,
                "code": "missing_capability_id",
                "diagnostic": "The invoke capability id cannot be empty"
            })),
        )
            .into_response();
    }

    let mut nodes = 0;
    let args = match json_to_vibe(request.args, 0, &mut nodes) {
        Ok(args) => args,
        Err(diagnostic) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "ok": false,
                    "code": "invalid_arguments",
                    "diagnostic": diagnostic
                })),
            )
                .into_response();
        }
    };

    let Some(provider) = VIBE_API_PROVIDER.get() else {
        return provider_unavailable_response();
    };
    Json(provider.invoke(request.id.trim(), args)).into_response()
}

/// HTTP `gazetteer` handler.
pub async fn gazetteer_handler(body: Bytes) -> Response {
    let request: NativeGazetteerRequest = match decode_json(&body) {
        Ok(request) => request,
        Err(response) => return response,
    };
    if crate::nlp::budget::reject_source(request.source.len()).is_err() {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(serde_json::json!({
                "ok": false,
                "code": "source_too_large",
                "diagnostic": format!(
                    "nlp gazetteer source exceeds {} bytes",
                    crate::nlp::budget::MAX_SOURCE_BYTES
                )
            })),
        )
            .into_response();
    }
    let analysis = crate::nlp::analyze_document(&request.source);
    let hits = analysis
        .hits
        .iter()
        .map(|hit| GazetteerHitDto {
            surface: hit
                .span
                .slice(&request.source)
                .unwrap_or(hit.surface)
                .to_string(),
            iri: hit.iri.to_string(),
            kind: "gazetteer".to_string(),
        })
        .collect();

    Json(NativeGazetteerResponse {
        ok: true,
        token_count: analysis.token_count,
        sentence_count: analysis.sentence_count,
        sealed: analysis.plans.len(),
        hits,
        diagnostic: None,
    })
    .into_response()
}

fn intent_error(code: &'static str, diagnostic: impl Into<String>) -> Response {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(serde_json::json!({
            "ok": false,
            "status": "rejected",
            "code": code,
            "diagnostic": diagnostic.into()
        })),
    )
        .into_response()
}

/// Dispatch a CBOR-LD Tool Chest envelope through supported native contracts.
pub async fn intent_handler(body: Bytes) -> Response {
    if body.len() > POET_PAYLOAD_LIMIT_BYTES {
        return intent_error(
            "payload_too_large",
            "Intent exceeds the 64 KiB request limit",
        );
    }
    let envelope: NativeIntentEnvelope = match ciborium::de::from_reader(body.as_ref()) {
        Ok(envelope) => envelope,
        Err(error) => return intent_error("invalid_cbor_ld", error.to_string()),
    };

    match envelope.action_type.as_str() {
        "query" => {
            let Some(query) = envelope
                .parameters
                .get("query")
                .and_then(|value| value.as_str())
            else {
                return intent_error(
                    "missing_query",
                    "Query intent parameters need a `query` string",
                );
            };
            let graph = crate::daemon_graph::graph_read_guard();
            match crate::daemon_query::execute_query_on_graph(query, graph.as_slice()) {
                Ok((stats, _)) => Json(serde_json::json!({
                    "ok": true,
                    "status": "accepted",
                    "match_count": stats.match_count
                }))
                .into_response(),
                Err(error) => intent_error("query_failed", format!("{error:?}")),
            }
        }
        "invoke" | "validate" => {
            let capability = if envelope.action_type == "validate" {
                "SHACL.validate".to_string()
            } else {
                envelope
                    .parameters
                    .get("id")
                    .and_then(|value| value.as_str())
                    .unwrap_or(&envelope.target_identifier.value)
                    .to_string()
            };
            let json_args = envelope
                .parameters
                .get("args")
                .cloned()
                .unwrap_or(envelope.parameters);
            let mut nodes = 0;
            let args = match json_to_vibe(json_args, 0, &mut nodes) {
                Ok(args) => args,
                Err(error) => return intent_error("invalid_arguments", error),
            };
            let Some(provider) = VIBE_API_PROVIDER.get() else {
                return provider_unavailable_response();
            };
            let outcome = provider.invoke(&capability, args);
            if outcome.ok {
                Json(serde_json::json!({
                    "ok": true,
                    "status": "accepted",
                    "value": outcome.value,
                    "revision": outcome.revision
                }))
                .into_response()
            } else {
                intent_error(
                    "invoke_failed",
                    outcome.diagnostic.unwrap_or_else(|| "invoke failed".into()),
                )
            }
        }
        "mutate" | "publish" | "annotate" => intent_error(
            "typed_contract_required",
            "This state-changing intent needs a dedicated typed and authorised contract",
        ),
        "navigate" => intent_error(
            "local_action",
            "Navigation is a local UI action and must not be sent to the daemon",
        ),
        "cancel" => intent_error(
            "no_cancellable_job",
            "No native cancellable job identifier was supplied",
        ),
        other => intent_error("unknown_action", format!("Unknown intent action `{other}`")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_conversion_preserves_records_and_lists() {
        let mut nodes = 0;
        let converted = json_to_vibe(
            serde_json::json!({"name": "POET", "values": [1, true]}),
            0,
            &mut nodes,
        )
        .unwrap();
        let vibe::Value::Record(record) = converted else {
            panic!("expected record");
        };
        assert_eq!(
            record.get("name"),
            Some(&vibe::Value::String("POET".into()))
        );
        assert!(
            matches!(record.get("values"), Some(vibe::Value::List(values)) if values.len() == 2)
        );
    }

    #[tokio::test]
    async fn gazetteer_uses_real_document_analyzer() {
        let body =
            Bytes::from_static(br#"{"source":"North Spring recorded 12.5 mm on 2026-08-15."}"#);
        let response = gazetteer_handler(body).await;
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn oversized_payload_is_rejected() {
        let response = eval_handler(Bytes::from(vec![b'x'; POET_PAYLOAD_LIMIT_BYTES + 1])).await;
        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[tokio::test]
    async fn unsupported_state_change_intent_fails_closed() {
        let envelope = serde_json::json!({
            "@context": "https://qualiadb.org/schema/vibe#",
            "action_type": "publish",
            "target_identifier": { "kind": "iri", "value": "pulse:test" },
            "parameters": { "message": "not authorised" }
        });
        let mut body = Vec::new();
        ciborium::ser::into_writer(&envelope, &mut body).unwrap();
        let response = intent_handler(Bytes::from(body)).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn unregistered_provider_fails_closed_for_capabilities() {
        let response = negotiation_document_response(true);
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn unregistered_provider_fails_closed_for_intent() {
        let envelope = serde_json::json!({
            "@context": "https://qualiadb.org/schema/vibe#",
            "action_type": "invoke",
            "target_identifier": { "kind": "capability", "value": "Scene.create" },
            "parameters": { "name": "test" }
        });
        let mut body = Vec::new();
        ciborium::ser::into_writer(&envelope, &mut body).unwrap();
        let response = intent_handler(Bytes::from(body)).await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let bytes = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .expect("read 503 body");
        let payload: serde_json::Value = serde_json::from_slice(&bytes).expect("parse 503 JSON");
        assert_eq!(payload["ok"], false);
        assert_eq!(payload["code"], "vibe_host_unavailable");
        assert!(payload["diagnostic"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(payload.get("error").is_none());
        assert!(payload.get("detail").is_none());
    }
}
