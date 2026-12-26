use super::{
    emit_spo, lex_insert, yaml_has_asset_sections, yaml_string, yaml_string_owned,
    yaml_type_is_asset_manifest, HcfCompileResult,
};
use serde_yaml::Value as YamlValue;
use std::collections::HashMap;

/// Compile a `yaml-ld-q42/asset` (`@type: HypermediaAssetManifest`) document into NQuins + Q42LEX lexicon.
///
/// Unifies `synth.project.json`, DCAT `ontology/index.ttl`, and `dist/lods/lod-manifest.json`
/// into a single human-readable YAML-LD manifest that compiles directly into `dist/index.q42`.
pub fn compile_asset_yaml_ld_to_quins(
    yaml_bytes: &[u8],
    namespace: u64,
    lamport: u64,
) -> Result<HcfCompileResult, String> {
    let root: YamlValue = serde_yaml::from_slice(yaml_bytes)
        .map_err(|e| format!("Failed to parse asset yaml-ld-q42: {e}"))?;

    if !yaml_type_is_asset_manifest(&root) && !yaml_has_asset_sections(&root) {
        return Err(
            "not a HypermediaAssetManifest: need @type HypermediaAssetManifest or asset sections (project/distributions/lods/components)"
                .into(),
        );
    }

    let mut quins = Vec::new();
    let mut lexicon: HashMap<u64, String> = HashMap::new();

    let fallback_slug = root
        .get("name")
        .or_else(|| root.get("slug"))
        .and_then(yaml_string)
        .unwrap_or("anonymous-asset");
    let fallback_id = format!("urn:qualia:asset:{fallback_slug}");
    let asset_id_surface = root
        .get("@id")
        .and_then(yaml_string)
        .unwrap_or(&fallback_id);
    let asset_subject = lex_insert(&mut lexicon, asset_id_surface);

    // Emit declared @type values plus canonical HypermediaAssetManifest & dcat:Dataset
    emit_spo(
        &mut quins,
        &mut lexicon,
        asset_subject,
        "rdf:type",
        "HypermediaAssetManifest",
        namespace,
        lamport,
    );
    emit_spo(
        &mut quins,
        &mut lexicon,
        asset_subject,
        "rdf:type",
        "dcat:Dataset",
        namespace,
        lamport,
    );
    match root.get("@type") {
        Some(YamlValue::String(t)) => {
            if t != "HypermediaAssetManifest" && t != "dcat:Dataset" {
                emit_spo(
                    &mut quins,
                    &mut lexicon,
                    asset_subject,
                    "rdf:type",
                    t,
                    namespace,
                    lamport,
                );
            }
        }
        Some(YamlValue::Sequence(seq)) => {
            for item in seq {
                if let Some(t) = item.as_str() {
                    if t != "HypermediaAssetManifest" && t != "dcat:Dataset" {
                        emit_spo(
                            &mut quins,
                            &mut lexicon,
                            asset_subject,
                            "rdf:type",
                            t,
                            namespace,
                            lamport,
                        );
                    }
                }
            }
        }
        _ => {}
    }

    // DID / sameAs / identifier
    if let Some(did) = root.get("did").and_then(yaml_string_owned) {
        emit_spo(
            &mut quins,
            &mut lexicon,
            asset_subject,
            "qrel:hasCanonicalAnchor",
            &did,
            namespace,
            lamport,
        );
        emit_spo(
            &mut quins,
            &mut lexicon,
            asset_subject,
            "dct:identifier",
            &did,
            namespace,
            lamport,
        );
    }
    emit_spo(
        &mut quins,
        &mut lexicon,
        asset_subject,
        "dct:identifier",
        asset_id_surface,
        namespace,
        lamport,
    );

    // Top-level scalar metadata
    for (key, pred) in [
        ("name", "q42:slug"),
        ("slug", "q42:slug"),
        ("title", "dct:title"),
        ("brief", "dct:description"),
        ("domain", "q42:domain"),
        ("fiction", "q42:fiction"),
        ("quality_profile", "q42:qualityProfile"),
        ("landing_page", "dcat:landingPage"),
        ("licence_policy", "odrl:hasPolicy"),
        ("license_policy", "odrl:hasPolicy"),
        ("epistemic_zone", "q42:epistemicZone"),
        ("embodiment_mode", "q42:embodimentMode"),
    ] {
        if let Some(val) = root.get(key).and_then(yaml_string_owned) {
            emit_spo(
                &mut quins,
                &mut lexicon,
                asset_subject,
                pred,
                &val,
                namespace,
                lamport,
            );
        }
    }

    // Multilingual UTF-8 labels (`labels: { en: "...", rer: "...", zh: "..." }`)
    if let Some(YamlValue::Mapping(labels)) = root.get("labels") {
        for (lang_k, label_v) in labels {
            if let (Some(lang_str), Some(label_str)) = (lang_k.as_str(), yaml_string_owned(label_v))
            {
                let tagged = format!("{label_str}@{lang_str}");
                emit_spo(
                    &mut quins,
                    &mut lexicon,
                    asset_subject,
                    "rdfs:label",
                    &tagged,
                    namespace,
                    lamport,
                );
            }
        }
    }

    super::asset_strata::compile_asset_coords_and_strata(
        &root,
        asset_id_surface,
        asset_subject,
        &mut quins,
        &mut lexicon,
        namespace,
        lamport,
    );

    // Synth project block (or top-level working/delivered/sources compatibility)
    let proj_node = root.get("project").unwrap_or(&root);
    if let Some(working) = proj_node.get("working").and_then(yaml_string_owned) {
        emit_spo(
            &mut quins,
            &mut lexicon,
            asset_subject,
            "synth:workingDir",
            &working,
            namespace,
            lamport,
        );
    }
    if let Some(delivered) = proj_node.get("delivered").and_then(yaml_string_owned) {
        emit_spo(
            &mut quins,
            &mut lexicon,
            asset_subject,
            "synth:deliveredDir",
            &delivered,
            namespace,
            lamport,
        );
    }
    if let Some(YamlValue::Sequence(sources)) = proj_node.get("sources") {
        for src in sources {
            if let Some(s) = yaml_string_owned(src) {
                emit_spo(
                    &mut quins,
                    &mut lexicon,
                    asset_subject,
                    "synth:hasSource",
                    &s,
                    namespace,
                    lamport,
                );
            }
        }
    }

    super::asset_tail::compile_asset_dimensions_and_distributions(
        &root,
        asset_id_surface,
        asset_subject,
        &mut quins,
        &mut lexicon,
        namespace,
        lamport,
    );

    Ok((quins, lexicon))
}
