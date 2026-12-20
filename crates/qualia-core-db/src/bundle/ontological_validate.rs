//! Fail-closed validation and RFC 8949 §4.2.1 canonical CBOR serialization for
//! `qhmc:OntologicalIndex`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ciborium::Value as CborValue;

use super::format::{BundleEntry, BundleError, BUNDLE_PAGE_ALIGN_4096, SHA256_LEN};
use super::ontological_index::{
    CommonsMaturityTier, OntologicalIndex, WavebandCoverageDescriptor, MAX_HMC_STREAMING_TIER,
    ONTOLOGICAL_INDEX_SCHEMA_VERSION, QHMC_CONTEXT_CORE, QHMC_CONTEXT_HMC_INDEX,
};

/// Encode `index` as RFC 8949 §4.2.1 deterministic CBOR with recursively sorted
/// length-first bytewise map keys `(encoded_key.len(), encoded_key)`.
pub(crate) fn encode_canonical_cbor(index: &OntologicalIndex) -> Result<Vec<u8>, BundleError> {
    validate_ontological_index(index)?;
    let mut val =
        CborValue::serialized(index).map_err(|e| BundleError::Cbor(e.to_string()))?;
    canonicalize_cbor_value(&mut val)?;
    let mut out = Vec::new();
    ciborium::into_writer(&val, &mut out).map_err(|e| BundleError::Cbor(e.to_string()))?;
    Ok(out)
}

fn canonicalize_cbor_value(val: &mut CborValue) -> Result<(), BundleError> {
    match val {
        CborValue::Array(items) => {
            for item in items {
                canonicalize_cbor_value(item)?;
            }
        }
        CborValue::Tag(_, inner) => canonicalize_cbor_value(inner)?,
        CborValue::Map(entries) => {
            let mut keyed: Vec<(Vec<u8>, CborValue, CborValue)> =
                Vec::with_capacity(entries.len());
            for (mut k, mut v) in std::mem::take(entries) {
                canonicalize_cbor_value(&mut k)?;
                canonicalize_cbor_value(&mut v)?;
                let mut kb = Vec::new();
                ciborium::into_writer(&k, &mut kb)
                    .map_err(|e| BundleError::Cbor(e.to_string()))?;
                keyed.push((kb, k, v));
            }
            // RFC 8949 §4.2.1 / CBOR-LD length-first bytewise ordering.
            keyed.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then_with(|| a.0.cmp(&b.0)));
            *entries = keyed.into_iter().map(|(_, k, v)| (k, v)).collect();
        }
        _ => {}
    }
    Ok(())
}

/// Fail-closed validation of [`OntologicalIndex`] schema, maturity gate, DAG acyclicity,
/// cohort references, non-degenerate diameters, chunk uniqueness, and wavebands.
pub(crate) fn validate_ontological_index(index: &OntologicalIndex) -> Result<(), BundleError> {
    if index.schema_version != ONTOLOGICAL_INDEX_SCHEMA_VERSION {
        return Err(BundleError::Cbor(format!(
            "ontological_index: unsupported schema_version {}",
            index.schema_version
        )));
    }
    if !index.chronicle_did.starts_with("did:q42:")
        || index.chronicle_did.len() <= "did:q42:".len()
        || index
            .chronicle_did
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(BundleError::Cbor(format!(
            "ontological_index: invalid chronicle_did '{}'",
            index.chronicle_did
        )));
    }
    if !index.context.iter().any(|c| c == QHMC_CONTEXT_HMC_INDEX)
        || !index.context.iter().any(|c| c == QHMC_CONTEXT_CORE)
    {
        return Err(BundleError::Cbor(
            "ontological_index: missing canonical @context IRIs".into(),
        ));
    }

    if index.maturity_tier >= CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled {
        if index.attested_solely_by_probabilistic_agent {
            return Err(BundleError::Cbor(format!(
                "ontological_index: maturity gate rejected {} — probabilistic agent self-attestation is forbidden at M2/M3",
                index.maturity_tier.as_canonical_tag()
            )));
        }
        if index.uses_legacy_hex_color_fallback {
            return Err(BundleError::Cbor(format!(
                "ontological_index: maturity gate rejected {} — legacy HEX color fallback is forbidden at M2/M3",
                index.maturity_tier.as_canonical_tag()
            )));
        }
    }

    let declared_cohorts = validate_cohorts(index)?;
    validate_entities_and_meronymy(index, &declared_cohorts)?;
    validate_chunks_and_wavebands(index)
}

fn validate_cohorts(index: &OntologicalIndex) -> Result<BTreeSet<u32>, BundleError> {
    let mut cohort_ids = BTreeSet::new();
    for cohort in &index.structural_cohorts {
        if !cohort_ids.insert(cohort.cohort_id) {
            return Err(BundleError::Cbor(format!(
                "ontological_index: duplicate cohort_id {}",
                cohort.cohort_id
            )));
        }
        if cohort.q42_uri.trim().is_empty() || cohort.semantic_instrument_uri.trim().is_empty() {
            return Err(BundleError::Cbor(
                "ontological_index: structural cohort missing q42_uri or semantic_instrument_uri"
                    .into(),
            ));
        }
        // Reject degenerate zero-diameter cohorts (`diameter_max_m <= 0.0`) so downstream
        // EI / bending solvers never divide by zero or yield EI = 0.
        if !cohort.diameter_min_m.is_finite()
            || !cohort.diameter_max_m.is_finite()
            || cohort.diameter_min_m < 0.0
            || cohort.diameter_max_m <= 0.0
            || cohort.diameter_max_m < cohort.diameter_min_m
        {
            return Err(BundleError::Cbor(format!(
                "ontological_index: invalid or degenerate diameter range [{}, {}] on cohort {}",
                cohort.diameter_min_m, cohort.diameter_max_m, cohort.cohort_id
            )));
        }
    }
    Ok(cohort_ids)
}

fn validate_entities_and_meronymy(
    index: &OntologicalIndex,
    declared_cohorts: &BTreeSet<u32>,
) -> Result<(), BundleError> {
    let mut entity_uris = BTreeSet::new();
    for entity in &index.entities {
        if entity.uri.trim().is_empty() || !entity_uris.insert(entity.uri.as_str()) {
            return Err(BundleError::Cbor(format!(
                "ontological_index: empty or duplicate entity uri '{}'",
                entity.uri
            )));
        }
        if !matches!(
            entity.kind.as_str(),
            "STEM-E" | "STEP" | "CTH" | "EngineeredTwin"
        ) {
            return Err(BundleError::Cbor(format!(
                "ontological_index: invalid entity kind '{}'",
                entity.kind
            )));
        }
        validate_positive_scale_range(entity.scale_min_m, entity.scale_max_m, "entity")?;
        for cid in &entity.cohort_ids {
            if !declared_cohorts.contains(cid) {
                return Err(BundleError::Cbor(format!(
                    "ontological_index: entity '{}' references undeclared cohort_id {}",
                    entity.uri, cid
                )));
            }
        }
    }

    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut indegree: BTreeMap<&str, usize> = BTreeMap::new();
    for link in &index.meronymy_links {
        if link.parent_uri.trim().is_empty()
            || link.child_uri.trim().is_empty()
            || link.parent_uri == link.child_uri
        {
            return Err(BundleError::Cbor(
                "ontological_index: invalid or self-parenting meronymy link".into(),
            ));
        }
        if !matches!(
            link.relation.as_str(),
            "hasStructuralPart" | "hostsMicroOrganism" | "hasCellularSample"
        ) {
            return Err(BundleError::Cbor(format!(
                "ontological_index: invalid meronymy relation '{}'",
                link.relation
            )));
        }
        validate_positive_scale_range(link.scale_min_m, link.scale_max_m, "meronymy_link")?;
        indegree.entry(link.parent_uri.as_str()).or_insert(0);
        *indegree.entry(link.child_uri.as_str()).or_insert(0) += 1;
        adj.entry(link.parent_uri.as_str())
            .or_default()
            .push(link.child_uri.as_str());
    }

    // Kahn's topological sort rejects any 2-hop or multi-hop meronymy cycle (`A -> B -> ... -> A`).
    let mut queue: VecDeque<&str> = indegree
        .iter()
        .filter_map(|(&node, &deg)| if deg == 0 { Some(node) } else { None })
        .collect();
    let mut visited = 0usize;
    while let Some(node) = queue.pop_front() {
        visited += 1;
        if let Some(children) = adj.get(node) {
            for &child in children {
                if let Some(deg) = indegree.get_mut(child) {
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(child);
                    }
                }
            }
        }
    }
    if visited != indegree.len() {
        return Err(BundleError::Cbor(
            "ontological_index: cyclic meronymy_links graph rejected".into(),
        ));
    }
    Ok(())
}

fn validate_chunks_and_wavebands(index: &OntologicalIndex) -> Result<(), BundleError> {
    let mut seen_entry_keys = BTreeSet::new();
    let mut seen_uri_tiers = BTreeSet::new();
    for chunk in &index.tier_chunk_table {
        if chunk.uri.trim().is_empty() || chunk.entry_key.trim().is_empty() {
            return Err(BundleError::Cbor(
                "ontological_index: tier chunk has empty uri or entry_key".into(),
            ));
        }
        if !seen_entry_keys.insert(chunk.entry_key.as_str()) {
            return Err(BundleError::Cbor(format!(
                "ontological_index: duplicate tier_chunk_table entry_key '{}'",
                chunk.entry_key
            )));
        }
        if !seen_uri_tiers.insert((chunk.uri.as_str(), chunk.tier)) {
            return Err(BundleError::Cbor(format!(
                "ontological_index: duplicate tier_chunk_table (uri='{}', tier={})",
                chunk.uri, chunk.tier
            )));
        }
        if chunk.tier > MAX_HMC_STREAMING_TIER {
            return Err(BundleError::Cbor(format!(
                "ontological_index: tier {} out of bounds 0..=4",
                chunk.tier
            )));
        }
        if chunk.byte_offset < BUNDLE_PAGE_ALIGN_4096 as u64
            || chunk.byte_offset % BUNDLE_PAGE_ALIGN_4096 as u64 != 0
        {
            return Err(BundleError::UnpageAligned {
                key: chunk.entry_key.clone(),
                offset: chunk.byte_offset,
                alignment: BUNDLE_PAGE_ALIGN_4096,
            });
        }
        if chunk.byte_length == 0 || chunk.byte_offset.checked_add(chunk.byte_length).is_none() {
            return Err(BundleError::EntryOutOfBounds {
                key: chunk.entry_key.clone(),
                offset: chunk.byte_offset,
                length: chunk.byte_length,
            });
        }
        if !is_lower_sha256_hex(&chunk.sha256_hex) {
            return Err(BundleError::Cbor(format!(
                "ontological_index: invalid sha256_hex on tier chunk '{}'",
                chunk.entry_key
            )));
        }
    }
    for wb in &index.waveband_coverage {
        validate_waveband_descriptor(wb)?;
    }
    for link in &index.transduction_links {
        if link.emf_uri.trim().is_empty()
            || link.qac_uri.trim().is_empty()
            || link.transducer_kind.trim().is_empty()
        {
            return Err(BundleError::Cbor(
                "ontological_index: transduction link has empty field".into(),
            ));
        }
    }
    Ok(())
}

/// Cross-check every `tier_chunk_table` entry against `QBDL` directory entries.
pub(crate) fn validate_index_against_bundle_entries(
    index: &OntologicalIndex,
    entries: &[BundleEntry],
) -> Result<(), BundleError> {
    validate_ontological_index(index)?;
    for chunk in &index.tier_chunk_table {
        let Some(entry) = entries.iter().find(|e| e.key == chunk.entry_key) else {
            return Err(BundleError::Cbor(format!(
                "ontological_index: tier chunk '{}' missing from QBDL bundle index",
                chunk.entry_key
            )));
        };
        if entry.offset < BUNDLE_PAGE_ALIGN_4096 as u64
            || entry.offset % BUNDLE_PAGE_ALIGN_4096 as u64 != 0
        {
            return Err(BundleError::UnpageAligned {
                key: entry.key.clone(),
                offset: entry.offset,
                alignment: BUNDLE_PAGE_ALIGN_4096,
            });
        }
        if entry.offset != chunk.byte_offset || entry.length != chunk.byte_length {
            return Err(BundleError::Cbor(format!(
                "ontological_index: tier chunk '{}' range ({}, {}) mismatches QBDL entry ({}, {})",
                chunk.entry_key, chunk.byte_offset, chunk.byte_length, entry.offset, entry.length
            )));
        }
        let entry_sha = sha256_bytes_to_hex(&entry.sha256);
        if entry_sha != chunk.sha256_hex {
            return Err(BundleError::Cbor(format!(
                "ontological_index: tier chunk '{}' sha256 mismatch (chunk {}, QBDL {})",
                chunk.entry_key, chunk.sha256_hex, entry_sha
            )));
        }
    }
    Ok(())
}

/// Validate a full-spectrum [`WavebandCoverageDescriptor`] (explicitly admitting 0 Hz DC,
/// UV, LWIR, RF, infrasound, ultrasound, and seismic outside human visual/audible limits).
pub fn validate_waveband_descriptor(wb: &WavebandCoverageDescriptor) -> Result<(), BundleError> {
    if !wb.min_freq_hz.is_finite()
        || !wb.max_freq_hz.is_finite()
        || wb.min_freq_hz < 0.0
        || wb.max_freq_hz < wb.min_freq_hz
    {
        return Err(BundleError::Cbor(format!(
            "ontological_index: invalid waveband frequency range [{}, {}]",
            wb.min_freq_hz, wb.max_freq_hz
        )));
    }
    if wb.representation.trim().is_empty() || wb.provenance_uri.trim().is_empty() {
        return Err(BundleError::Cbor(
            "ontological_index: waveband descriptor missing representation or provenance_uri"
                .into(),
        ));
    }
    Ok(())
}

fn validate_positive_scale_range(min_m: f64, max_m: f64, label: &str) -> Result<(), BundleError> {
    if !min_m.is_finite() || !max_m.is_finite() || min_m <= 0.0 || max_m < min_m {
        return Err(BundleError::Cbor(format!(
            "ontological_index: invalid {label} scale range [{min_m}, {max_m}]"
        )));
    }
    Ok(())
}

fn is_lower_sha256_hex(s: &str) -> bool {
    s.len() == SHA256_LEN * 2
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub(crate) fn sha256_bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}
