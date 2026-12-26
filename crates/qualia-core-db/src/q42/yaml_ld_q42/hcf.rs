use super::{
    emit_spo, lex_insert, yaml_has_content_sections, yaml_string, yaml_string_owned,
    yaml_type_is_hypermedia_document, HcfCompileResult,
};
use crate::NQuin;
use serde_yaml::Value as YamlValue;
use std::collections::HashMap;

/// Compile an HCF HypermediaDocument (yaml-ld-q42 authoring layer) into Quins + lexicon.
pub fn compile_hcf_yaml_ld_to_quins(
    yaml_bytes: &[u8],
    namespace: u64,
    lamport: u64,
) -> Result<HcfCompileResult, String> {
    let root: YamlValue = serde_yaml::from_slice(yaml_bytes)
        .map_err(|e| format!("Failed to parse HCF yaml-ld-q42: {e}"))?;

    if !yaml_type_is_hypermedia_document(&root) && !yaml_has_content_sections(&root) {
        return Err(
            "not an HCF HypermediaDocument: need @type HypermediaDocument or content: sections"
                .into(),
        );
    }

    let mut quins = Vec::new();
    let mut lexicon: HashMap<u64, String> = HashMap::new();

    let doc_id_surface = root
        .get("@id")
        .and_then(yaml_string)
        .unwrap_or("hcf:anonymous");
    let doc_subject = lex_insert(&mut lexicon, doc_id_surface);

    emit_spo(
        &mut quins,
        &mut lexicon,
        doc_subject,
        "rdf:type",
        "HypermediaDocument",
        namespace,
        lamport,
    );

    for (key, pred) in [
        ("title", "hcf:title"),
        ("date", "hcf:date"),
        ("author", "hcf:author"),
        ("summary", "hcf:summary"),
        ("markdown", "hcf:markdown"),
        ("licence", "hcf:licence"),
        ("license", "hcf:licence"),
    ] {
        if let Some(v) = root.get(key).and_then(yaml_string_owned) {
            emit_spo(
                &mut quins,
                &mut lexicon,
                doc_subject,
                pred,
                &v,
                namespace,
                lamport,
            );
        }
    }

    for (list_key, pred) in [("tags", "hcf:tag"), ("depicts", "hcf:depictsAsset")] {
        if let Some(items) = root.get(list_key) {
            match items {
                YamlValue::String(s) => {
                    emit_spo(
                        &mut quins,
                        &mut lexicon,
                        doc_subject,
                        pred,
                        s,
                        namespace,
                        lamport,
                    );
                }
                YamlValue::Sequence(seq) => {
                    for item in seq {
                        if let Some(s) = yaml_string_owned(item) {
                            emit_spo(
                                &mut quins,
                                &mut lexicon,
                                doc_subject,
                                pred,
                                &s,
                                namespace,
                                lamport,
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }

    if let Some(YamlValue::Sequence(content)) = root.get("content") {
        for (si, section) in content.iter().enumerate() {
            let section_id = section
                .get("@id")
                .and_then(yaml_string)
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("{doc_id_surface}#section-{si}"));
            let section_subject = lex_insert(&mut lexicon, &section_id);

            emit_spo(
                &mut quins,
                &mut lexicon,
                doc_subject,
                "hcf:hasSection",
                &section_id,
                namespace,
                lamport,
            );

            if let Some(sec_type) = section.get("@type").and_then(yaml_string_owned) {
                emit_spo(
                    &mut quins,
                    &mut lexicon,
                    section_subject,
                    "rdf:type",
                    &sec_type,
                    namespace,
                    lamport,
                );
            }

            if let Some(heading) = section.get("heading").and_then(yaml_string_owned) {
                emit_spo(
                    &mut quins,
                    &mut lexicon,
                    section_subject,
                    "hcf:heading",
                    &heading,
                    namespace,
                    lamport,
                );
            }
            if let Some(md) = section.get("markdown").and_then(yaml_string_owned) {
                emit_spo(
                    &mut quins,
                    &mut lexicon,
                    section_subject,
                    "hcf:markdown",
                    &md,
                    namespace,
                    lamport,
                );
            }
            if let Some(text) = section.get("text").and_then(yaml_string_owned) {
                emit_spo(
                    &mut quins,
                    &mut lexicon,
                    section_subject,
                    "hcf:text",
                    &text,
                    namespace,
                    lamport,
                );
            }

            if let Some(YamlValue::Sequence(blocks)) = section.get("blocks") {
                for (bi, block) in blocks.iter().enumerate() {
                    compile_hcf_block(
                        &mut quins,
                        &mut lexicon,
                        section_subject,
                        &section_id,
                        bi,
                        block,
                        namespace,
                        lamport,
                    );
                }
            }
        }
    }

    Ok((quins, lexicon))
}

fn compile_hcf_block(
    quins: &mut Vec<NQuin>,
    lexicon: &mut HashMap<u64, String>,
    section_subject: u64,
    section_id: &str,
    bi: usize,
    block: &YamlValue,
    namespace: u64,
    lamport: u64,
) {
    let block_id = block
        .get("@id")
        .and_then(yaml_string)
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{section_id}#block-{bi}"));
    let block_subject = lex_insert(lexicon, &block_id);

    emit_spo(
        quins,
        lexicon,
        section_subject,
        "hcf:hasBlock",
        &block_id,
        namespace,
        lamport,
    );

    if let Some(block_type) = block.get("@type").and_then(yaml_string_owned) {
        emit_spo(
            quins,
            lexicon,
            block_subject,
            "rdf:type",
            &block_type,
            namespace,
            lamport,
        );
    }

    if let Some(text) = block.get("text").and_then(yaml_string_owned) {
        emit_spo(
            quins,
            lexicon,
            block_subject,
            "hcf:text",
            &text,
            namespace,
            lamport,
        );
    }
    if let Some(md) = block.get("markdown").and_then(yaml_string_owned) {
        emit_spo(
            quins,
            lexicon,
            block_subject,
            "hcf:markdown",
            &md,
            namespace,
            lamport,
        );
    }
    if let Some(asset_ref) = block.get("asset").and_then(yaml_string_owned) {
        emit_spo(
            quins,
            lexicon,
            block_subject,
            "hcf:depictsAsset",
            &asset_ref,
            namespace,
            lamport,
        );
    }
}
