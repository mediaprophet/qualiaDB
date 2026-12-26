use super::{emit_spo, lex_insert, yaml_string, yaml_string_owned};
use crate::NQuin;
use serde_yaml::Value as YamlValue;
use std::collections::HashMap;

pub(super) fn compile_asset_coords_and_strata(
    root: &YamlValue,
    asset_id_surface: &str,
    asset_subject: u64,
    quins: &mut Vec<NQuin>,
    lexicon: &mut HashMap<u64, String>,
    namespace: u64,
    lamport: u64,
) {
    // Primary 10D Computational Coordinates (`coordinates_10d: [q, v, w, x, y, z, t, α, μ, σ]`)
    const AXIS_NAMES_10D: [&str; 10] = ["q", "v", "w", "x", "y", "z", "t", "alpha", "mu", "sigma"];
    if let Some(coords) = root.get("coordinates_10d") {
        match coords {
            YamlValue::Sequence(seq) => {
                for (idx, val) in seq.iter().take(10).enumerate() {
                    if let Some(v_str) = yaml_string_owned(val) {
                        let pred = format!("q42:coord10d:{}", AXIS_NAMES_10D[idx]);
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
            YamlValue::Mapping(map) => {
                for (k, v) in map {
                    if let (Some(k_str), Some(v_str)) = (k.as_str(), yaml_string_owned(v)) {
                        let pred = format!("q42:coord10d:{k_str}");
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
            _ => {}
        }
    }

    // Mode-B External Archetype Reference (`archetype_ref` -> `FIELD_KIND_ARCHETYPE_REF = 0x0301`)
    if let Some(aref) = root.get("archetype_ref") {
        let aref_id = aref
            .get("@id")
            .or_else(|| aref.get("id"))
            .and_then(yaml_string)
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("{asset_id_surface}#archetype-ref"));
        let aref_subj = lex_insert(lexicon, &aref_id);
        emit_spo(
            quins,
            lexicon,
            asset_subject,
            "q42:hasArchetypeRef",
            &aref_id,
            namespace,
            lamport,
        );
        emit_spo(
            quins,
            lexicon,
            aref_subj,
            "rdf:type",
            "q42:ArchetypeRef",
            namespace,
            lamport,
        );
        for (k, pred) in [
            ("digest", "q42:archetypeDigest"),
            ("digest_alg", "q42:digestAlgorithm"),
            ("entity_id", "q42:archetypeEntityId"),
            ("taxon_or_class_iri", "q42:taxonOrClassIri"),
            ("taxon_iri", "q42:taxonOrClassIri"),
            ("subresource_key", "q42:subresourceKey"),
            ("seed", "q42:proceduralSeed"),
            ("age_days", "q42:ageDays"),
            ("stage", "q42:ontogeneticStage"),
            ("uniform_scale", "q42:uniformScale"),
        ] {
            if let Some(v) = aref.get(k).and_then(yaml_string_owned) {
                emit_spo(
                    quins,
                    lexicon,
                    aref_subj,
                    pred,
                    &v,
                    namespace,
                    lamport,
                );
            }
        }
    }

    // 7-Layer Multi-Scale Nested Computational Strata (`computational_strata` -> `FIELD_KIND_MULTISCALE_STRATA = 0x0304`)
    if let Some(YamlValue::Sequence(strata)) = root.get("computational_strata") {
        for (si, st) in strata.iter().enumerate() {
            let st_id = st
                .get("@id")
                .or_else(|| st.get("id"))
                .and_then(yaml_string)
                .map(|s| {
                    if s.contains(':') {
                        s.to_string()
                    } else {
                        format!("{asset_id_surface}#stratum-{s}")
                    }
                })
                .unwrap_or_else(|| format!("{asset_id_surface}#stratum-{si}"));
            let st_subj = lex_insert(lexicon, &st_id);
            emit_spo(
                quins,
                lexicon,
                asset_subject,
                "q42:hasComputationalStratum",
                &st_id,
                namespace,
                lamport,
            );
            emit_spo(
                quins,
                lexicon,
                st_subj,
                "rdf:type",
                "q42:ComputationalStratumNode",
                namespace,
                lamport,
            );
            for (k, pred) in [
                ("id", "dct:identifier"),
                ("level", "q42:stratumLevel"),
                ("stratum_level", "q42:stratumLevel"),
                ("kind", "q42:constituentKind"),
                ("constituent_kind", "q42:constituentKind"),
                ("regime", "q42:interactionRegime"),
                ("interaction_regime", "q42:interactionRegime"),
                ("embodiment_state", "q42:embodimentState"),
                ("parent", "q42:parentStratum"),
                ("taxon_iri", "q42:taxonOrOntologyIri"),
                ("ontology_iri", "q42:taxonOrOntologyIri"),
                ("archetype_ref", "q42:stratumArchetypeRef"),
                ("scale_m", "q42:characteristicScaleMeters"),
                ("density_per_m3", "q42:densityPerCubicMeter"),
                ("metabolic_flux_w", "q42:metabolicFluxWatts"),
                ("quantum_regime", "q42quantum:quantumRegime"),
                ("hamiltonian_operator", "q42quantum:hamiltonianOperator"),
                ("coherence_time_ps", "q42quantum:dephasingTimePicoseconds"),
                ("t2_dephasing_ps", "q42quantum:dephasingTimePicoseconds"),
                ("t1_relaxation_ps", "q42quantum:relaxationTimePicoseconds"),
                ("entanglement_entropy", "q42quantum:vonNeumannEntropy"),
                ("tunneling_splitting_mev", "q42quantum:tunnelingSplittingMev"),
                ("berry_chern_number", "q42quantum:chernInvariant"),
                ("hartree_energy", "q42chem:hartreeEnergy"),
                ("homo_lumo_gap_ev", "q42chem:homoLumoGapEv"),
                ("dipole_debye", "q42chem:dipoleMomentDebye"),
                ("quantum_basis", "q42chem:gtoBasisSet"),
                ("xc_functional", "q42chem:xcFunctional"),
                ("qpu_nquin", "q42chem:qForgeStateVectorNQuin"),
                ("n3_rule", "q42logic:governedByN3Rule"),
                ("shacl_shape", "q42logic:validatedByShaclShape"),
                ("belnap_status", "q42logic:belnapTruthStatus"),
                ("deontic_mode", "q42logic:deonticModality"),
            ] {
                if let Some(v) = st.get(k).and_then(yaml_string_owned) {
                    emit_spo(
                        quins,
                        lexicon,
                        st_subj,
                        pred,
                        &v,
                        namespace,
                        lamport,
                    );
                }
            }
            if let Some(YamlValue::Mapping(st_labels)) = st.get("labels") {
                for (lang_k, label_v) in st_labels {
                    if let (Some(lang_str), Some(label_str)) =
                        (lang_k.as_str(), yaml_string_owned(label_v))
                    {
                        let tagged = format!("{label_str}@{lang_str}");
                        emit_spo(
                            quins,
                            lexicon,
                            st_subj,
                            "rdfs:label",
                            &tagged,
                            namespace,
                            lamport,
                        );
                    }
                }
            }
        }
    }
}
