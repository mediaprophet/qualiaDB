//! Directory-backed `yaml-ld-q42` v2.1 compiler (`WCTS-0013` / `WCTS-0002`).
//! Uses `qrel:hasCanonicalAnchor` and `dct:identifier` (zero `owl:sameAs` / `owl:Thing`).
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

mod asset;
mod asset_strata;
mod asset_tail;
mod hcf;
mod project_extract;
mod workspace;
#[cfg(test)]
mod tests;

pub use asset::compile_asset_yaml_ld_to_quins;
pub use hcf::compile_hcf_yaml_ld_to_quins;
pub use project_extract::extract_synth_project_from_yaml_ld;
pub use workspace::{
    compile_workspace_yaml_ld_to_quins, compile_yaml_ld_to_quins, ManifoldView, Page, Pane,
    WebizenWorkspace, YamlStreamingLexer, YamlToken,
};

use crate::{q_hash, NQuin};
use serde::{Deserialize, Serialize};
use serde_yaml::Value as YamlValue;
use std::collections::HashMap;

/// Synth project & asset metadata extracted from a `yaml-ld-q42/asset` manifest (`manifest.q42.yaml`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct YamlAssetProjectConfig {
    pub id: String,
    pub name: String,
    pub brief: String,
    pub domain: String,
    pub fiction: bool,
    pub quality_profile: String,
    pub working: String,
    pub delivered: String,
    pub sources: Vec<String>,
}

/// Result of compiling a yaml-ld-q42 document into NQuins + Q42LEX lexicon map.
pub type HcfCompileResult = (Vec<NQuin>, HashMap<u64, String>);

fn lex_insert(lexicon: &mut HashMap<u64, String>, surface: &str) -> u64 {
    let h = q_hash(surface);
    lexicon.entry(h).or_insert_with(|| surface.to_string());
    h
}

fn emit_spo(
    quins: &mut Vec<NQuin>,
    lexicon: &mut HashMap<u64, String>,
    subject: u64,
    pred_iri: &str,
    object_surface: &str,
    namespace: u64,
    lamport: u64,
) {
    let predicate = lex_insert(lexicon, pred_iri);
    let object = lex_insert(lexicon, object_surface);
    let metadata = lamport << 32;
    quins.push(NQuin {
        subject,
        predicate,
        object,
        context: namespace,
        metadata,
        parity: subject ^ predicate ^ object ^ namespace ^ metadata,
    });
}

fn yaml_string<'a>(v: &'a YamlValue) -> Option<&'a str> {
    v.as_str()
}

fn yaml_string_owned(v: &YamlValue) -> Option<String> {
    match v {
        YamlValue::String(s) => Some(s.clone()),
        YamlValue::Number(n) => Some(n.to_string()),
        YamlValue::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn yaml_type_is_hypermedia_document(value: &YamlValue) -> bool {
    yaml_has_type_matching(value, type_str_is_hypermedia)
}

fn type_str_is_hypermedia(s: &str) -> bool {
    s == "HypermediaDocument"
        || s.ends_with(":HypermediaDocument")
        || s.ends_with("/HypermediaDocument")
        || s.ends_with("#HypermediaDocument")
}

/// Detect `@type: HypermediaAssetManifest` or asset/dataset types.
fn yaml_type_is_asset_manifest(value: &YamlValue) -> bool {
    yaml_has_type_matching(value, type_str_is_asset_manifest)
}

fn type_str_is_asset_manifest(s: &str) -> bool {
    matches!(
        s,
        "HypermediaAssetManifest"
            | "PoiesisArtefact"
            | "SpeciesEmbodiment"
            | "dcat:Dataset"
            | "made:Artefact"
            | "bio:DarwinianTaxon"
    ) || s.ends_with(":HypermediaAssetManifest")
        || s.ends_with("#HypermediaAssetManifest")
        || s.ends_with(":Artefact")
        || s.ends_with(":DarwinianTaxon")
}

fn yaml_has_type_matching(value: &YamlValue, pred: fn(&str) -> bool) -> bool {
    match value.get("@type") {
        Some(YamlValue::String(s)) => pred(s),
        Some(YamlValue::Sequence(seq)) => {
            seq.iter().any(|v| v.as_str().map(pred).unwrap_or(false))
        }
        _ => false,
    }
}

/// True when `content` is a non-empty sequence (HCF sections/blocks).
fn yaml_has_content_sections(value: &YamlValue) -> bool {
    value
        .get("content")
        .and_then(YamlValue::as_sequence)
        .map(|s| !s.is_empty())
        .unwrap_or(false)
}

/// True when top-level `pages` is a non-empty sequence (WebizenWorkspace).
fn yaml_has_workspace_pages(value: &YamlValue) -> bool {
    value
        .get("pages")
        .and_then(YamlValue::as_sequence)
        .map(|s| !s.is_empty())
        .unwrap_or(false)
}

/// True when asset-manifest keys (`distributions`, `lods`, `components`, `organs`, `project`, `computational_strata`, or `archetype_ref`) are present.
fn yaml_has_asset_sections(value: &YamlValue) -> bool {
    value.get("distributions").is_some()
        || value.get("lods").is_some()
        || value.get("components").is_some()
        || value.get("organs").is_some()
        || value.get("project").is_some()
        || value.get("instance_state_64").is_some()
        || value.get("computational_strata").is_some()
        || value.get("archetype_ref").is_some()
        || value.get("coordinates_10d").is_some()
        || value
            .get("schema")
            .and_then(YamlValue::as_str)
            .map(|s| s.starts_with("synth.project/") || s.starts_with("yaml-ld-q42/asset"))
            .unwrap_or(false)
}


/// Auto-dispatch yaml-ld-q42 compilation:
/// 1. Asset manifest (`@type: HypermediaAssetManifest` or `distributions:`/`lods:`/`components:`/`project:`)
///    → [`compile_asset_yaml_ld_to_quins`] (`"yaml-ld-q42/asset"`)
/// 2. Workspace `pages:` present → [`compile_workspace_yaml_ld_to_quins`] (`"yaml-ld-q42/workspace"`)
/// 3. HCF `HypermediaDocument` / `content:` → [`compile_hcf_yaml_ld_to_quins`] (`"yaml-ld-q42/hcf"`)
/// 4. Else error with a clear message.
pub fn compile_yaml_ld_q42_auto(
    yaml_bytes: &[u8],
    namespace: u64,
    lamport: u64,
) -> Result<(Vec<NQuin>, HashMap<u64, String>, &'static str), String> {
    let root: YamlValue = serde_yaml::from_slice(yaml_bytes)
        .map_err(|e| format!("Failed to parse yaml-ld-q42: {e}"))?;

    if yaml_type_is_asset_manifest(&root) || yaml_has_asset_sections(&root) {
        let (quins, lexicon) = compile_asset_yaml_ld_to_quins(yaml_bytes, namespace, lamport)?;
        Ok((quins, lexicon, "yaml-ld-q42/asset"))
    } else if yaml_has_workspace_pages(&root) {
        let (quins, lexicon) =
            compile_workspace_yaml_ld_to_quins(yaml_bytes, namespace, lamport)
                .map_err(|e| e.to_string())?;
        Ok((quins, lexicon, "yaml-ld-q42/workspace"))
    } else if yaml_type_is_hypermedia_document(&root) || yaml_has_content_sections(&root) {
        let (quins, lexicon) = compile_hcf_yaml_ld_to_quins(yaml_bytes, namespace, lamport)?;
        Ok((quins, lexicon, "yaml-ld-q42/hcf"))
    } else {
        Err(
            "yaml-ld-q42: expected HypermediaAssetManifest (distributions:/lods:/components:/project:), \
             WebizenWorkspace (pages:), or HCF HypermediaDocument (@type HypermediaDocument or content: sections)"
                .into(),
        )
    }
}
