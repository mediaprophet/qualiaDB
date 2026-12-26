use super::{yaml_string_owned, YamlAssetProjectConfig};
use serde_yaml::Value as YamlValue;

/// Extract Synth project configuration from a `yaml-ld-q42/asset` file (`manifest.q42.yaml` or `synth.project.yaml`).
pub fn extract_synth_project_from_yaml_ld(
    yaml_bytes: &[u8],
) -> Result<YamlAssetProjectConfig, String> {
    let root: YamlValue = serde_yaml::from_slice(yaml_bytes)
        .map_err(|e| format!("Failed to parse yaml-ld-q42 project config: {e}"))?;

    let name = root
        .get("name")
        .or_else(|| root.get("slug"))
        .and_then(yaml_string_owned)
        .unwrap_or_default();
    let id = root
        .get("@id")
        .or_else(|| root.get("id"))
        .and_then(yaml_string_owned)
        .unwrap_or_else(|| format!("urn:qualia:asset:{name}"));
    let brief = root
        .get("brief")
        .or_else(|| root.get("title"))
        .and_then(yaml_string_owned)
        .unwrap_or_default();
    let domain = root
        .get("domain")
        .and_then(yaml_string_owned)
        .unwrap_or_else(|| "made_world".into());
    let fiction = root
        .get("fiction")
        .and_then(YamlValue::as_bool)
        .unwrap_or(false);
    let quality_profile = root
        .get("quality_profile")
        .and_then(yaml_string_owned)
        .unwrap_or_else(|| "production16".into());

    let proj = root.get("project").unwrap_or(&root);
    let working = proj
        .get("working")
        .and_then(yaml_string_owned)
        .unwrap_or_else(|| "ontology".into());
    let delivered = proj
        .get("delivered")
        .and_then(yaml_string_owned)
        .unwrap_or_else(|| "dist".into());
    let mut sources = Vec::new();
    if let Some(YamlValue::Sequence(seq)) = proj.get("sources") {
        for item in seq {
            if let Some(s) = yaml_string_owned(item) {
                sources.push(s);
            }
        }
    }

    Ok(YamlAssetProjectConfig {
        id,
        name,
        brief,
        domain,
        fiction,
        quality_profile,
        working,
        delivered,
        sources,
    })
}
