use super::{emit_spo, lex_insert, yaml_string, yaml_string_owned};
use crate::NQuin;
use serde_yaml::Value as YamlValue;
use std::collections::HashMap;

pub(super) fn compile_asset_dimensions_and_distributions(
    root: &YamlValue,
    asset_id_surface: &str,
    asset_subject: u64,
    quins: &mut Vec<NQuin>,
    lexicon: &mut HashMap<u64, String>,
    namespace: u64,
    lamport: u64,
) {
    // 1:1 SI Metric Dimensions (`dimensions_si`)
    if let Some(YamlValue::Mapping(dims)) = root.get("dimensions_si") {
        for (k, v) in dims {
            if let (Some(k_str), Some(v_str)) = (k.as_str(), yaml_string_owned(v)) {
                let pred = format!("q42:dimension:{k_str}");
                emit_spo(
                    quins,
                    lexicon,
                    asset_subject,
                    &pred,
                    &v_str,
                    namespace,
                    lamport,
                );
            }
        }
    }

    // Three mandatory delivery profiles (`film`, `open_world_game`, `cartoon`)
    if let Some(YamlValue::Sequence(profiles)) = root.get("profiles") {
        for (pi, prof) in profiles.iter().enumerate() {
            let prof_id = prof
                .get("id")
                .and_then(yaml_string)
                .map(|s| format!("{asset_id_surface}#profile-{s}"))
                .unwrap_or_else(|| format!("{asset_id_surface}#profile-{pi}"));
            let prof_subj = lex_insert(lexicon, &prof_id);
            emit_spo(
                quins,
                lexicon,
                asset_subject,
                "q42:hasDeliveryProfile",
                &prof_id,
                namespace,
                lamport,
            );
            for (k, pred) in [
                ("id", "dct:identifier"),
                ("target", "q42:profileTarget"),
                ("resource", "q42:profileResource"),
                ("shading_model", "q42:shadingModel"),
            ] {
                if let Some(v) = prof.get(k).and_then(yaml_string_owned) {
                    emit_spo(
                        quins,
                        lexicon,
                        prof_subj,
                        pred,
                        &v,
                        namespace,
                        lamport,
                    );
                }
            }
        }
    }

    // Components (`components` for made-world BOM, or `organs` for biosphere anatomy)
    for (list_key, part_pred) in [
        ("components", "made:hasComponent"),
        ("organs", "q42bio:hasOrgan"),
    ] {
        if let Some(YamlValue::Sequence(parts)) = root.get(list_key) {
            for (ci, part) in parts.iter().enumerate() {
                let part_id = part
                    .get("did")
                    .or_else(|| part.get("@id"))
                    .or_else(|| part.get("id"))
                    .and_then(yaml_string)
                    .map(|s| {
                        if s.contains(':') {
                            s.to_string()
                        } else {
                            format!("{asset_id_surface}#part-{s}")
                        }
                    })
                    .unwrap_or_else(|| format!("{asset_id_surface}#part-{ci}"));
                let part_subj = lex_insert(lexicon, &part_id);
                emit_spo(
                    quins,
                    lexicon,
                    asset_subject,
                    "dct:hasPart",
                    &part_id,
                    namespace,
                    lamport,
                );
                emit_spo(
                    quins,
                    lexicon,
                    asset_subject,
                    part_pred,
                    &part_id,
                    namespace,
                    lamport,
                );
                for (k, pred) in [
                    ("id", "dct:identifier"),
                    ("did", "dct:identifier"),
                    ("class", "rdf:type"),
                    ("ontology_class", "rdf:type"),
                    ("label", "rdfs:label"),
                    ("material", "made:hasMaterial"),
                ] {
                    if let Some(v) = part.get(k).and_then(yaml_string_owned) {
                        emit_spo(
                            quins,
                            lexicon,
                            part_subj,
                            pred,
                            &v,
                            namespace,
                            lamport,
                        );
                    }
                }
            }
        }
    }

    // Functional Ports (`ports` — REQ-MADE-006)
    if let Some(YamlValue::Sequence(ports)) = root.get("ports") {
        for (pi, port) in ports.iter().enumerate() {
            let port_id = port
                .get("did")
                .or_else(|| port.get("id"))
                .and_then(yaml_string)
                .map(|s| {
                    if s.contains(':') {
                        s.to_string()
                    } else {
                        format!("{asset_id_surface}#port-{s}")
                    }
                })
                .unwrap_or_else(|| format!("{asset_id_surface}#port-{pi}"));
            let port_subj = lex_insert(lexicon, &port_id);
            emit_spo(
                quins,
                lexicon,
                asset_subject,
                "made:hasPort",
                &port_id,
                namespace,
                lamport,
            );
            for (k, pred) in [
                ("id", "dct:identifier"),
                ("medium", "made:portMedium"),
                ("direction", "made:portDirection"),
                ("unit", "qudt:unit"),
                ("rated_capacity", "made:ratedCapacity"),
            ] {
                if let Some(v) = port.get(k).and_then(yaml_string_owned) {
                    emit_spo(
                        quins,
                        lexicon,
                        port_subj,
                        pred,
                        &v,
                        namespace,
                        lamport,
                    );
                }
            }
        }
    }

    // InstanceState64 Schema (`instance_state_64`)
    if let Some(ist) = root.get("instance_state_64") {
        let schema_id = ist
            .get("id")
            .and_then(yaml_string)
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("{asset_id_surface}#instance-state-64"));
        let schema_subj = lex_insert(lexicon, &schema_id);
        emit_spo(
            quins,
            lexicon,
            asset_subject,
            "q42state:hasInstanceStateSchema",
            &schema_id,
            namespace,
            lamport,
        );
        emit_spo(
            quins,
            lexicon,
            schema_subj,
            "rdf:type",
            "q42state:InstanceState64Schema",
            namespace,
            lamport,
        );
        for (k, pred) in [
            ("struct_size_bytes", "q42state:structSizeBytes"),
            ("axes", "q42state:environmentalStressAxes"),
        ] {
            if let Some(v) = ist.get(k).and_then(yaml_string_owned) {
                emit_spo(
                    quins,
                    lexicon,
                    schema_subj,
                    pred,
                    &v,
                    namespace,
                    lamport,
                );
            }
        }
        if let Some(YamlValue::Sequence(stages)) = ist.get("stages") {
            for (si, st) in stages.iter().enumerate() {
                let stage_id = st
                    .get("id")
                    .and_then(yaml_string)
                    .map(|s| format!("{asset_id_surface}#stage-{s}"))
                    .unwrap_or_else(|| format!("{asset_id_surface}#stage-{si}"));
                let stage_subj = lex_insert(lexicon, &stage_id);
                emit_spo(
                    quins,
                    lexicon,
                    asset_subject,
                    "q42bio:hasDevelopmentalStage",
                    &stage_id,
                    namespace,
                    lamport,
                );
                if let Some(min_v) = st.get("min").and_then(yaml_string_owned) {
                    emit_spo(
                        quins,
                        lexicon,
                        stage_subj,
                        "q42state:ageNormMin",
                        &min_v,
                        namespace,
                        lamport,
                    );
                }
                if let Some(max_v) = st.get("max").and_then(yaml_string_owned) {
                    emit_spo(
                        quins,
                        lexicon,
                        stage_subj,
                        "q42state:ageNormMax",
                        &max_v,
                        namespace,
                        lamport,
                    );
                }
            }
        }
    }

    // DCAT Distributions (`distributions`)
    if let Some(YamlValue::Sequence(dists)) = root.get("distributions") {
        for (di, dist) in dists.iter().enumerate() {
            let dist_id = dist
                .get("id")
                .and_then(yaml_string)
                .map(|s| format!("{asset_id_surface}#dist-{s}"))
                .unwrap_or_else(|| format!("{asset_id_surface}#dist-{di}"));
            let dist_subj = lex_insert(lexicon, &dist_id);
            emit_spo(
                quins,
                lexicon,
                asset_subject,
                "dcat:distribution",
                &dist_id,
                namespace,
                lamport,
            );
            emit_spo(
                quins,
                lexicon,
                dist_subj,
                "rdf:type",
                "dcat:Distribution",
                namespace,
                lamport,
            );
            for (k, pred) in [
                ("title", "dct:title"),
                ("format", "dct:format"),
                ("path", "dcat:accessURL"),
                ("access_url", "dcat:accessURL"),
                ("derived_from", "prov:wasDerivedFrom"),
                ("sha256", "q42:sha256"),
                ("bytes", "dcat:byteSize"),
                ("status", "q42:artifactStatus"),
                ("packet", "q42:productionPacket"),
            ] {
                if let Some(v) = dist.get(k).and_then(yaml_string_owned) {
                    emit_spo(
                        quins,
                        lexicon,
                        dist_subj,
                        pred,
                        &v,
                        namespace,
                        lamport,
                    );
                }
            }
        }
    }

    // LOD Ladder (`lods`)
    if let Some(YamlValue::Sequence(lods)) = root.get("lods") {
        for (li, lod) in lods.iter().enumerate() {
            let lod_id = lod
                .get("id")
                .and_then(yaml_string)
                .map(|s| format!("{asset_id_surface}#lod-{s}"))
                .unwrap_or_else(|| format!("{asset_id_surface}#lod-{li}"));
            let lod_subj = lex_insert(lexicon, &lod_id);
            emit_spo(
                quins,
                lexicon,
                asset_subject,
                "q42:hasLodLevel",
                &lod_id,
                namespace,
                lamport,
            );
            for (k, pred) in [
                ("id", "dct:identifier"),
                ("file", "dcat:accessURL"),
                ("distance_band_m", "q42:distanceBandMeters"),
                ("vertices", "q42:vertexCount"),
                ("triangles", "q42:triangleCount"),
                ("target_triangles", "q42:targetTriangles"),
                ("bytes", "dcat:byteSize"),
                ("sha256", "q42:sha256"),
            ] {
                if let Some(v) = lod.get(k).and_then(yaml_string_owned) {
                    emit_spo(
                        quins,
                        lexicon,
                        lod_subj,
                        pred,
                        &v,
                        namespace,
                        lamport,
                    );
                }
            }
        }
    }

}
