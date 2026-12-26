// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! VibeScript `v0.02` Composable Morphism Pipeline & `WCTS-0002` / `WCTS-0013` helpers
//! (`morphism.*`, `yaml_ld.*`).
//!
//! Pure, deterministic functions enabling `.vibe` scripts to compose atomic Hypermedia
//! morphisms cleanly under canonical `https://ns.civics.au/*` semantic envelopes.

use crate::error::{DiagCode, Diagnostic};
use crate::span::Span;
use crate::value::Value;
use std::collections::BTreeMap;

pub const HYPERMEDIA_PIPELINE_BINDINGS: &[&str] = &[
    "morphism.canonical_context",
    "morphism.compose_args",
    "morphism.extract_handle",
    "morphism.pipeline_spec",
    "yaml_ld.envelope",
];

fn err(span: Span, msg: impl Into<String>) -> Diagnostic {
    Diagnostic::new(DiagCode::E600, span, msg.into())
}

fn is_blocked_proto_key(key: &str) -> bool {
    matches!(key, "__proto__" | "constructor" | "prototype")
}

fn is_prohibited_semantic_term(text: &str) -> bool {
    text.contains("owl:sameAs") || text.contains("owl:Thing")
}

/// Build the canonical `WCTS-0002` / `WCTS-0013` `@context` prefix map.
pub fn canonical_wcts_context() -> Value {
    let mut ctx = BTreeMap::new();
    for (prefix, iri) in [
        ("q42", "https://ns.civics.au/qualiadb/core#"),
        ("qrel", "https://ns.civics.au/qualiadb/relations#"),
        ("qprov", "https://ns.civics.au/qualiadb/provenance#"),
        ("hm", "https://ns.civics.au/hypermedia/v1#"),
        ("hcf", "https://ns.civics.au/hypermedia/hcf#"),
        ("made", "https://ns.civics.au/made-world/v1#"),
        ("dct", "http://purl.org/dc/terms/"),
        ("dcat", "http://www.w3.org/ns/dcat#"),
        ("prov", "http://www.w3.org/ns/prov#"),
        ("qudt", "http://qudt.org/schema/qudt/"),
        ("unit", "http://qudt.org/vocab/unit/"),
        ("odrl", "http://www.w3.org/ns/odrl/2/"),
        ("skos", "http://www.w3.org/2004/02/skos/core#"),
        ("rdfs", "http://www.w3.org/2000/01/rdf-schema#"),
        ("xsd", "http://www.w3.org/2001/XMLSchema#"),
    ] {
        ctx.insert(prefix.to_string(), Value::String(iri.to_string()));
    }
    Value::Record(ctx)
}

fn compose_args(args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    if args.len() != 2 {
        return Err(err(
            span,
            "morphism.compose_args requires (base_record, override_record)",
        ));
    }
    let Value::Record(base) = &args[0] else {
        return Err(err(span, "morphism.compose_args base_record must be a Record"));
    };
    let Value::Record(overrides) = &args[1] else {
        return Err(err(
            span,
            "morphism.compose_args override_record must be a Record",
        ));
    };
    let mut out = BTreeMap::new();
    for (k, v) in base {
        if !is_blocked_proto_key(k) {
            out.insert(k.clone(), v.clone());
        }
    }
    for (k, v) in overrides {
        if !is_blocked_proto_key(k) {
            out.insert(k.clone(), v.clone());
        }
    }
    Ok(Value::Record(out))
}

fn is_valid_handle_record(rec: &BTreeMap<String, Value>) -> bool {
    let has_index = matches!(
        rec.get("handle"),
        Some(Value::U64(_)) | Some(Value::I64(_))
    );
    let has_type = matches!(rec.get("type"), Some(Value::String(s)) if !s.is_empty());
    has_index && has_type
}

fn extract_handle(args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    if args.len() != 1 {
        return Err(err(span, "morphism.extract_handle requires (stage_output)"));
    }
    let Value::Record(rec) = &args[0] else {
        return Err(err(
            span,
            "morphism.extract_handle expects a workspace handle or stage telemetry Record",
        ));
    };
    if is_valid_handle_record(rec) {
        let mut handle = BTreeMap::new();
        handle.insert("handle".to_string(), rec["handle"].clone());
        handle.insert("type".to_string(), rec["type"].clone());
        return Ok(Value::Record(handle));
    }
    if let Some(Value::Record(nested)) = rec.get("handle") {
        if is_valid_handle_record(nested) {
            let mut handle = BTreeMap::new();
            handle.insert("handle".to_string(), nested["handle"].clone());
            handle.insert("type".to_string(), nested["type"].clone());
            return Ok(Value::Record(handle));
        }
    }
    Err(err(
        span,
        "morphism.extract_handle found no valid {handle, type} workspace handle",
    ))
}

fn pipeline_spec(args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    if args.is_empty() || args.len() > 2 {
        return Err(err(
            span,
            "morphism.pipeline_spec requires (stages_list[, pipeline_id])",
        ));
    }
    let Value::List(stages) = &args[0] else {
        return Err(err(span, "morphism.pipeline_spec stages_list must be a List"));
    };
    if stages.is_empty() || stages.len() > 256 {
        return Err(err(
            span,
            "morphism.pipeline_spec requires 1..=256 ordered stages",
        ));
    }
    let pipeline_id = match args.get(1) {
        Some(Value::String(s)) if !s.trim().is_empty() => s.clone(),
        Some(_) => {
            return Err(err(
                span,
                "morphism.pipeline_spec pipeline_id must be a non-empty String",
            ))
        }
        None => "https://ns.civics.au/hypermedia/pipeline/unnamed".to_string(),
    };
    let mut normalized = Vec::with_capacity(stages.len());
    for (idx, stage) in stages.iter().enumerate() {
        let Value::Record(srec) = stage else {
            return Err(err(
                span,
                format!("morphism.pipeline_spec stage {idx} must be a Record"),
            ));
        };
        let Some(Value::String(op)) = srec.get("op") else {
            return Err(err(
                span,
                format!("morphism.pipeline_spec stage {idx} missing String 'op'"),
            ));
        };
        let op_trim = op.trim();
        if op_trim.is_empty() || op_trim.contains("craft") || is_prohibited_semantic_term(op_trim) {
            return Err(err(
                span,
                format!("morphism.pipeline_spec stage {idx} has invalid op '{op}'"),
            ));
        }
        let stage_args = match srec.get("args") {
            Some(Value::Record(a)) => Value::Record(a.clone()),
            None => Value::Record(BTreeMap::new()),
            Some(_) => {
                return Err(err(
                    span,
                    format!("morphism.pipeline_spec stage {idx} 'args' must be a Record"),
                ))
            }
        };
        let mut entry = BTreeMap::new();
        entry.insert("index".to_string(), Value::U64(idx as u64));
        entry.insert("op".to_string(), Value::String(op_trim.to_string()));
        entry.insert("args".to_string(), stage_args);
        if let Some(Value::String(bind)) = srec.get("bind") {
            if !bind.trim().is_empty() {
                entry.insert("bind".to_string(), Value::String(bind.trim().to_string()));
            }
        }
        normalized.push(Value::Record(entry));
    }
    let mut out = BTreeMap::new();
    out.insert("@context".to_string(), canonical_wcts_context());
    out.insert("@id".to_string(), Value::String(pipeline_id));
    out.insert(
        "@type".to_string(),
        Value::String("hm:MorphismPipeline".to_string()),
    );
    out.insert("stage_count".to_string(), Value::U64(normalized.len() as u64));
    out.insert("stages".to_string(), Value::List(normalized));
    Ok(Value::Record(out))
}

fn yaml_ld_envelope(args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    if args.len() != 3 {
        return Err(err(
            span,
            "yaml_ld.envelope requires (subject_iri, type_iri, payload_record)",
        ));
    }
    let Value::String(subject_iri) = &args[0] else {
        return Err(err(span, "yaml_ld.envelope subject_iri must be a String"));
    };
    let Value::String(type_iri) = &args[1] else {
        return Err(err(span, "yaml_ld.envelope type_iri must be a String"));
    };
    let Value::Record(payload) = &args[2] else {
        return Err(err(span, "yaml_ld.envelope payload_record must be a Record"));
    };
    let subj = subject_iri.trim();
    let ty = type_iri.trim();
    if subj.is_empty() || ty.is_empty() {
        return Err(err(
            span,
            "yaml_ld.envelope subject_iri and type_iri must be non-empty",
        ));
    }
    if is_prohibited_semantic_term(subj) || is_prohibited_semantic_term(ty) {
        return Err(err(
            span,
            "yaml_ld.envelope rejects prohibited owl:sameAs / owl:Thing terms",
        ));
    }
    let mut out = BTreeMap::new();
    out.insert("@context".to_string(), canonical_wcts_context());
    out.insert("@id".to_string(), Value::String(subj.to_string()));
    out.insert("@type".to_string(), Value::String(ty.to_string()));
    for (k, v) in payload {
        if is_blocked_proto_key(k) {
            continue;
        }
        if is_prohibited_semantic_term(k) {
            return Err(err(
                span,
                format!("yaml_ld.envelope rejects prohibited predicate '{k}'"),
            ));
        }
        if matches!(k.as_str(), "@context" | "@id" | "@type") {
            continue;
        }
        out.insert(k.clone(), v.clone());
    }
    Ok(Value::Record(out))
}

/// Dispatches `morphism.*` and `yaml_ld.*` VibeScript `v0.02` standard library calls.
pub fn call_hypermedia_pipeline(
    path: &str,
    args: &[Value],
    span: Span,
) -> Result<Option<Value>, Diagnostic> {
    match path {
        "morphism.canonical_context" => {
            if !args.is_empty() {
                return Err(err(span, "morphism.canonical_context takes no arguments"));
            }
            Ok(Some(canonical_wcts_context()))
        }
        "morphism.compose_args" => Ok(Some(compose_args(args, span)?)),
        "morphism.extract_handle" => Ok(Some(extract_handle(args, span)?)),
        "morphism.pipeline_spec" => Ok(Some(pipeline_spec(args, span)?)),
        "yaml_ld.envelope" => Ok(Some(yaml_ld_envelope(args, span)?)),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use crate::{eval_cell, Env, LocalHost, Value};

    #[test]
    fn hypermedia_pipeline_stdlib_functions_enforce_wcts_semantics() {
        let mut host = LocalHost::default();
        let mut env = Env::default();

        let ctx = eval_cell("= morphism.canonical_context()", &mut host, &mut env).unwrap();
        let Value::Record(cmap) = ctx else { panic!("expected Record") };
        assert_eq!(
            cmap.get("q42"),
            Some(&Value::String("https://ns.civics.au/qualiadb/core#".into()))
        );
        assert_eq!(
            cmap.get("qrel"),
            Some(&Value::String("https://ns.civics.au/qualiadb/relations#".into()))
        );

        let merged = eval_cell(
            r#"= morphism.compose_args({ width: 512, height: 512, __proto__: "x" }, { width: 2048, kernel: "lanczos3" })"#,
            &mut host,
            &mut env,
        )
        .unwrap();
        let Value::Record(mmap) = merged else { panic!("expected Record") };
        assert!(!mmap.contains_key("__proto__"));
        assert_eq!(mmap.get("width"), Some(&Value::I64(2048)));
        assert_eq!(mmap.get("height"), Some(&Value::I64(512)));
        assert_eq!(mmap.get("kernel"), Some(&Value::String("lanczos3".into())));

        let h_direct = eval_cell(
            r#"= morphism.extract_handle({ handle: 7, type: "rgba", extra: 1 })"#,
            &mut host,
            &mut env,
        )
        .unwrap();
        let Value::Record(hd) = h_direct else { panic!("expected Record") };
        assert_eq!(hd.get("handle"), Some(&Value::I64(7)));
        assert_eq!(hd.get("type"), Some(&Value::String("rgba".into())));

        let h_nested = eval_cell(
            r#"= morphism.extract_handle({ handle: { handle: 9, type: "encoded" }, sha256: "abc" })"#,
            &mut host,
            &mut env,
        )
        .unwrap();
        let Value::Record(hn) = h_nested else { panic!("expected Record") };
        assert_eq!(hn.get("handle"), Some(&Value::I64(9)));
        assert_eq!(hn.get("type"), Some(&Value::String("encoded".into())));

        let pipe = eval_cell(
            r#"= morphism.pipeline_spec([{ op: "hypermedia.radiance.encode_openexr", args: { srgb: true }, bind: "hdr" }], "https://ns.civics.au/pipeline/test")"#,
            &mut host,
            &mut env,
        )
        .unwrap();
        let Value::Record(pmap) = pipe else { panic!("expected Record") };
        assert_eq!(pmap.get("@type"), Some(&Value::String("hm:MorphismPipeline".into())));
        assert_eq!(pmap.get("stage_count"), Some(&Value::U64(1)));

        let env_ok = eval_cell(
            r#"= yaml_ld.envelope("https://ns.civics.au/asset/a1", "HypermediaAssetManifest", { title: "Demo" })"#,
            &mut host,
            &mut env,
        )
        .unwrap();
        let Value::Record(emap) = env_ok else { panic!("expected Record") };
        assert_eq!(emap.get("@id"), Some(&Value::String("https://ns.civics.au/asset/a1".into())));

        assert!(eval_cell(
            r#"= yaml_ld.envelope("https://ns.civics.au/asset/a1", "HypermediaAssetManifest", { "owl:sameAs": "urn:bad" })"#,
            &mut host,
            &mut env,
        )
        .is_err());
    }
}
