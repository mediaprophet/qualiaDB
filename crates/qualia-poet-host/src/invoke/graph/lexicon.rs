//! GraphDatabase.lexicon_manifest — G-LEXICON-0 slice 1.
//!
//! Read a volume-backed lexicon **pack manifest** (JSON beside or named by a
//! `.q42` path). No in-binary WordNet. Missing/unknown → diagnose **held /
//! not yet** (never "broken"). No Host widen.

use super::super::args;
use crate::poet_host::PoetSnapshot;
use vibe::{DiagCode, Diagnostic, Span, Value};

#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::q42_volume::Q42Volume;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

fn held(span: Span, msg: impl Into<String>, fix: &str) -> Diagnostic {
    Diagnostic::new(DiagCode::E300, span, msg).with_fix(fix)
}

#[cfg(target_arch = "wasm32")]
fn wasm_denied(span: Span) -> Diagnostic {
    held(
        span,
        "GraphDatabase.lexicon_manifest needs native filesystem (lexicon packs are volume-backed)",
        "held / not yet — open lexicon pack on a native host",
    )
}

/// Read lexicon pack manifest.
///
/// Args:
/// - `path` (required): path to `*.lexicon.json` manifest, or a `.q42` volume
///   (sidecar `<stem>.lexicon.json` is tried; volume must open).
/// - optional inline override fields are ignored on read (manifest file wins).
///
/// Returns record: pack_id, packSemVer, framing, upliftFrom?, conceptIds[],
/// volume_path?, volume_ok.
fn parse_manifest_json_str(
    raw: &str,
    manifest_display: &str,
    volume_display: &str,
    volume_ok: bool,
    span: Span,
) -> Result<Value, Diagnostic> {
    let v: serde_json::Value = serde_json::from_str(raw).map_err(|e| {
        held(
            span,
            format!("lexicon pack manifest JSON invalid: {e}"),
            "held / not yet — fix lexicon pack manifest JSON",
        )
    })?;
    let pack_semver = v
        .get("packSemVer")
        .or_else(|| v.get("pack_semver"))
        .and_then(|x| x.as_str())
        .ok_or_else(|| {
            held(
                span,
                "lexicon pack manifest missing packSemVer",
                "held / not yet — add packSemVer to lexicon pack",
            )
        })?;
    let framing = v.get("framing").and_then(|x| x.as_str()).ok_or_else(|| {
        held(
            span,
            "lexicon pack manifest missing framing",
            "held / not yet — set framing to living-SHACL | artifact-OWL | mixed",
        )
    })?;
    match framing {
        "living-SHACL" | "artifact-OWL" | "mixed" => {}
        other => {
            return Err(held(
                span,
                format!("lexicon pack framing unknown: {other}"),
                "held / not yet — use living-SHACL | artifact-OWL | mixed",
            ));
        }
    }
    let pack_id = v
        .get("packId")
        .or_else(|| v.get("pack_id"))
        .or_else(|| v.get("id"))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let uplift = v
        .get("upliftFrom")
        .or_else(|| v.get("uplift_from"))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let concept_ids: Vec<Value> = v
        .get("conceptIds")
        .or_else(|| v.get("concept_ids"))
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| c.as_str().map(|s| Value::String(s.into())))
                .collect()
        })
        .unwrap_or_default();
    Ok(args::record([
        ("pack_id", Value::String(pack_id.into())),
        ("packSemVer", Value::String(pack_semver.into())),
        ("framing", Value::String(framing.into())),
        ("upliftFrom", Value::String(uplift.into())),
        ("conceptIds", Value::List(concept_ids)),
        ("manifest_path", Value::String(manifest_display.into())),
        ("volume_path", Value::String(volume_display.into())),
        ("volume_ok", Value::Bool(volume_ok)),
        ("gate", Value::String("open".into())),
    ]))
}

pub fn lexicon_manifest(
    _snap: &mut PoetSnapshot,
    args_v: &Value,
    span: Span,
) -> Result<Value, Diagnostic> {
    #[cfg(target_arch = "wasm32")]
    {
    if let Some(hash) = args::rec_u64(args_v, "hash") {
        let term = _snap.resolve_admitted_lexicon_term(hash).unwrap_or("");
        return Ok(args::record([
            ("hash", Value::U64(hash)),
            ("term", Value::String(term.into())),
            ("resolved", Value::Bool(!term.is_empty())),
            ("gate", Value::String("open".into())),
        ]));
    }
    if let Some(inline_json) = args::rec_str(args_v, "manifest_json") {
        return parse_manifest_json_str(
            inline_json,
            "inline.lexicon.json",
            "",
            !_snap.admitted_views.is_empty(),
            span,
        );
    }
    let _ = (_snap, args_v);
        return Err(wasm_denied(span));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(hash) = args::rec_u64(args_v, "hash") {
            let term = _snap.resolve_admitted_lexicon_term(hash).unwrap_or("");
            return Ok(args::record([
                ("hash", Value::U64(hash)),
                ("term", Value::String(term.into())),
                ("resolved", Value::Bool(!term.is_empty())),
                ("gate", Value::String("open".into())),
            ]));
        }
        if let Some(inline_json) = args::rec_str(args_v, "manifest_json") {
            return parse_manifest_json_str(
                inline_json,
                "inline.lexicon.json",
                "",
                !_snap.admitted_views.is_empty(),
                span,
            );
        }
        lexicon_manifest_native(args_v, span)
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
#[allow(dead_code)]
fn _unused_native_parse_manifest_json_str(
    raw: &str,
    manifest_display: &str,
    volume_display: &str,
    volume_ok: bool,
    span: Span,
) -> Result<Value, Diagnostic> {
    let v: serde_json::Value = serde_json::from_str(raw).map_err(|e| {
        held(
            span,
            format!("lexicon pack manifest JSON invalid: {e}"),
            "held / not yet — fix lexicon pack manifest JSON",
        )
    })?;
    let pack_semver = v
        .get("packSemVer")
        .or_else(|| v.get("pack_semver"))
        .and_then(|x| x.as_str())
        .ok_or_else(|| {
            held(
                span,
                "lexicon pack manifest missing packSemVer",
                "held / not yet — add packSemVer to lexicon pack",
            )
        })?;
    let framing = v.get("framing").and_then(|x| x.as_str()).ok_or_else(|| {
        held(
            span,
            "lexicon pack manifest missing framing",
            "held / not yet — set framing to living-SHACL | artifact-OWL | mixed",
        )
    })?;
    match framing {
        "living-SHACL" | "artifact-OWL" | "mixed" => {}
        other => {
            return Err(held(
                span,
                format!("lexicon pack framing unknown: {other}"),
                "held / not yet — use living-SHACL | artifact-OWL | mixed",
            ));
        }
    }
    let pack_id = v
        .get("packId")
        .or_else(|| v.get("pack_id"))
        .or_else(|| v.get("id"))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let uplift = v
        .get("upliftFrom")
        .or_else(|| v.get("uplift_from"))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let concept_ids: Vec<Value> = v
        .get("conceptIds")
        .or_else(|| v.get("concept_ids"))
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| c.as_str().map(|s| Value::String(s.into())))
                .collect()
        })
        .unwrap_or_default();
    Ok(args::record([
        ("pack_id", Value::String(pack_id.into())),
        ("packSemVer", Value::String(pack_semver.into())),
        ("framing", Value::String(framing.into())),
        ("upliftFrom", Value::String(uplift.into())),
        ("conceptIds", Value::List(concept_ids)),
        ("manifest_path", Value::String(manifest_display.into())),
        ("volume_path", Value::String(volume_display.into())),
        ("volume_ok", Value::Bool(volume_ok)),
        ("gate", Value::String("open".into())),
    ]))
}

#[cfg(not(target_arch = "wasm32"))]
fn lexicon_manifest_native(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let path = args::as_str(args_v)
        .or_else(|| args::rec_str(args_v, "path"))
        .ok_or_else(|| {
            held(
                span,
                "GraphDatabase.lexicon_manifest needs a path (lexicon pack manifest or .q42)",
                "held / not yet — open lexicon pack",
            )
        })?;

    let path = Path::new(path);
    let (manifest_path, volume_path, volume_ok) = resolve_paths(path, span)?;

    let raw = std::fs::read_to_string(&manifest_path).map_err(|_| {
        held(
            span,
            format!(
                "lexicon pack manifest not found: {}",
                manifest_path.display()
            ),
            "held / not yet — open lexicon pack",
        )
    })?;

    let v: serde_json::Value = serde_json::from_str(&raw).map_err(|e| {
        held(
            span,
            format!("lexicon pack manifest JSON invalid: {e}"),
            "held / not yet — fix lexicon pack manifest JSON",
        )
    })?;

    let pack_semver = v
        .get("packSemVer")
        .or_else(|| v.get("pack_semver"))
        .and_then(|x| x.as_str())
        .ok_or_else(|| {
            held(
                span,
                "lexicon pack manifest missing packSemVer",
                "held / not yet — add packSemVer to lexicon pack",
            )
        })?;

    let framing = v.get("framing").and_then(|x| x.as_str()).ok_or_else(|| {
        held(
            span,
            "lexicon pack manifest missing framing",
            "held / not yet — set framing to living-SHACL | artifact-OWL | mixed",
        )
    })?;

    match framing {
        "living-SHACL" | "artifact-OWL" | "mixed" => {}
        other => {
            return Err(held(
                span,
                format!("lexicon pack framing unknown: {other}"),
                "held / not yet — use living-SHACL | artifact-OWL | mixed",
            ));
        }
    }

    let pack_id = v
        .get("packId")
        .or_else(|| v.get("pack_id"))
        .or_else(|| v.get("id"))
        .and_then(|x| x.as_str())
        .unwrap_or("");

    let uplift = v
        .get("upliftFrom")
        .or_else(|| v.get("uplift_from"))
        .and_then(|x| x.as_str())
        .unwrap_or("");

    let concept_ids: Vec<Value> = v
        .get("conceptIds")
        .or_else(|| v.get("concept_ids"))
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| c.as_str().map(|s| Value::String(s.into())))
                .collect()
        })
        .unwrap_or_default();

    Ok(args::record([
        ("pack_id", Value::String(pack_id.into())),
        ("packSemVer", Value::String(pack_semver.into())),
        ("framing", Value::String(framing.into())),
        ("upliftFrom", Value::String(uplift.into())),
        ("conceptIds", Value::List(concept_ids)),
        (
            "manifest_path",
            Value::String(manifest_path.display().to_string()),
        ),
        (
            "volume_path",
            Value::String(
                volume_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
            ),
        ),
        ("volume_ok", Value::Bool(volume_ok)),
        ("gate", Value::String("open".into())),
    ]))
}

#[cfg(not(target_arch = "wasm32"))]
fn resolve_paths(path: &Path, span: Span) -> Result<(PathBuf, Option<PathBuf>, bool), Diagnostic> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "json" || path.to_string_lossy().contains(".lexicon.json") {
        return Ok((path.to_path_buf(), None, false));
    }

    if ext == "q42" {
        // Prefer sidecar <stem>.lexicon.json next to the volume.
        let sidecar = path.with_extension("lexicon.json");
        let volume_ok = Q42Volume::open(path).is_ok();
        if !sidecar.is_file() {
            return Err(held(
                span,
                format!(
                    "lexicon pack sidecar missing for volume {} (expected {})",
                    path.display(),
                    sidecar.display()
                ),
                "held / not yet — open lexicon pack",
            ));
        }
        if !volume_ok {
            return Err(held(
                span,
                format!("lexicon volume could not be opened: {}", path.display()),
                "held / not yet — open lexicon pack volume",
            ));
        }
        return Ok((sidecar, Some(path.to_path_buf()), true));
    }

    // Bare path: try as manifest file, else as directory with lexicon.manifest.json
    if path.is_file() {
        return Ok((path.to_path_buf(), None, false));
    }
    let dir_manifest = path.join("lexicon.manifest.json");
    if dir_manifest.is_file() {
        return Ok((dir_manifest, None, false));
    }
    Err(held(
        span,
        format!(
            "lexicon pack not found at {} (want .lexicon.json, .q42+sidecar, or lexicon.manifest.json)",
            path.display()
        ),
        "held / not yet — open lexicon pack",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn empty_path_is_held_not_unavailable() {
        let mut snap = PoetSnapshot::live();
        let mut rec = BTreeMap::new();
        rec.insert("path".into(), Value::String(String::new()));
        let err = snap
            .invoke_id("GraphDatabase.lexicon_manifest", Value::Record(rec))
            .expect_err("empty path stays held");
        let json = err.to_json();
        let folded = json.to_ascii_lowercase();
        assert!(
            json.contains("held / not yet") || json.contains("E300"),
            "{json}"
        );
        assert!(!folded.contains("unavailable"));
        assert!(!folded.contains("broken"));
    }

    #[test]
    fn missing_pack_is_held_open_lexicon_pack() {
        let mut snap = PoetSnapshot::live();
        let mut rec = BTreeMap::new();
        rec.insert(
            "path".into(),
            Value::String("/tmp/does-not-exist-lexicon-pack.lexicon.json".into()),
        );
        let err = snap
            .invoke_id("GraphDatabase.lexicon_manifest", Value::Record(rec))
            .expect_err("missing pack stays held");
        let json = err.to_json();
        assert!(
            json.contains("held / not yet — open lexicon pack"),
            "{json}"
        );
        assert!(!json.to_ascii_lowercase().contains("broken"));
        assert!(!json.to_ascii_lowercase().contains("unavailable"));
    }

    #[test]
    fn real_en_core_fixture_opens_pack_card() {
        let mut snap = PoetSnapshot::live();
        let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/vibe/fixtures/lexicon/en-core.lexicon.json")
            .canonicalize()
            .expect("en-core fixture");
        let mut rec = BTreeMap::new();
        rec.insert("path".into(), Value::String(fixture.display().to_string()));
        let value = snap
            .invoke_id("GraphDatabase.lexicon_manifest", Value::Record(rec))
            .expect("real pack opens");
        let rendered = crate::poet_host::format_value(&value);
        assert!(rendered.contains("mixed"), "{rendered}");
        assert!(rendered.contains("0.1.0"), "{rendered}");
        assert!(!rendered.to_ascii_lowercase().contains("unavailable"));
        assert!(!rendered.to_ascii_lowercase().contains("broken"));
    }
}
