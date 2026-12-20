//! Architect hardening tests for `qhmc:OntologicalIndex` & bounded `QBDL` v1 range admission:
//! overlapping entries, trailing unindexed bytes, unknown flags, exact pre-read byte budgets,
//! multi-hop meronymy cycles, duplicate `(uri, tier)` / `entry_key`, dangling `cohort_ids`,
//! degenerate `[0.0, 0.0]` cohort diameters, DID control characters, RFC 8949 canonical CBOR
//! key ordering, and `BundleReader::get_ontological_index()` entry kind validation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use ciborium::Value as CborValue;
use sha2::{Digest, Sha256};

use super::format::{
    BundleEntry, BUNDLE_FLAG_PAGE_ALIGN_4096, BUNDLE_HEADER_SIZE, BUNDLE_MAGIC,
    BUNDLE_PAGE_ALIGN_4096, BUNDLE_VERSION, OFF_ENTRY_COUNT, OFF_FLAGS, OFF_INDEX_LENGTH,
    OFF_INDEX_OFFSET, OFF_MAGIC, OFF_TOTAL_LENGTH, OFF_VERSION,
};
use super::ontological_index::{
    CommonsMaturityTier, MeronymyLink, OntologicalEntityRecord, OntologicalIndex,
    StructuralCohortSelector, TierChunkEntry, ONTOLOGICAL_INDEX_ENTRY_KEY,
    ONTOLOGICAL_INDEX_ENTRY_KIND,
};
use super::ontological_range::{read_ontological_index_via_range, CountingByteRangeReader};
use super::{BundleReader, BundleWriter};

fn make_minimal_valid_chronicle() -> Vec<u8> {
    let mut w = BundleWriter::new().with_page_align_4096(true);
    w.add_file("tiers/t0.10d", "10d", vec![0x11; 128], None).unwrap();
    let planned = w.planned_entries().unwrap();
    let mut idx = OntologicalIndex::new(
        "did:q42:chronicle:hardening",
        CommonsMaturityTier::M1StructurallyAndCohortParameterized,
    );
    idx.tier_chunk_table.push(TierChunkEntry {
        uri: "urn:qualia:t0".into(),
        tier: 0,
        entry_key: planned[0].key.clone(),
        byte_offset: planned[0].offset,
        byte_length: planned[0].length,
        sha256_hex: super::ontological_validate::sha256_bytes_to_hex(&planned[0].sha256),
    });
    w.add_ontological_index(&idx).unwrap();
    w.build().unwrap()
}

#[test]
fn range_admission_rejects_overlapping_entries_trailing_bytes_and_unknown_flags() {
    // 1. Unknown header flag bits (e.g., 0x0003) must fail closed.
    let mut bad_flags = make_minimal_valid_chronicle();
    bad_flags[OFF_FLAGS..OFF_FLAGS + 2].copy_from_slice(&3u16.to_le_bytes());
    let mut slice = bad_flags.as_slice();
    assert!(read_ontological_index_via_range(&mut slice, 32_768).is_err());

    // 2. Trailing unindexed bytes after footer (total_length updated to match file,
    //    but index_offset + index_length != total_length) must fail closed.
    let mut trailing = make_minimal_valid_chronicle();
    trailing.extend_from_slice(&[0u8; 16]);
    let new_total = trailing.len() as u64;
    trailing[OFF_TOTAL_LENGTH..OFF_TOTAL_LENGTH + 8].copy_from_slice(&new_total.to_le_bytes());
    let mut slice = trailing.as_slice();
    assert!(read_ontological_index_via_range(&mut slice, 32_768).is_err());

    // 3. Overlapping byte ranges between distinct directory entries must fail closed.
    let idx = OntologicalIndex::new(
        "did:q42:chronicle:overlap",
        CommonsMaturityTier::M0AgentSeededProvisionalSketch,
    );
    let idx_bytes = idx.encode_to_cbor().unwrap();
    let idx_sha = Sha256::digest(&idx_bytes).to_vec();
    let mut raw = vec![0u8; BUNDLE_PAGE_ALIGN_4096 * 2];
    raw[BUNDLE_PAGE_ALIGN_4096..BUNDLE_PAGE_ALIGN_4096 + idx_bytes.len()]
        .copy_from_slice(&idx_bytes);
    let entries = vec![
        BundleEntry {
            key: ONTOLOGICAL_INDEX_ENTRY_KEY.into(),
            kind: ONTOLOGICAL_INDEX_ENTRY_KIND.into(),
            offset: BUNDLE_PAGE_ALIGN_4096 as u64,
            length: idx_bytes.len() as u64,
            sha256: idx_sha.clone(),
            meta: None,
        },
        BundleEntry {
            key: "tiers/overlapping.10d".into(),
            kind: "10d".into(),
            offset: BUNDLE_PAGE_ALIGN_4096 as u64, // exact overlap with index!
            length: idx_bytes.len() as u64,
            sha256: idx_sha,
            meta: None,
        },
    ];
    let index_offset = raw.len() as u64;
    let mut footer = Vec::new();
    ciborium::into_writer(&entries, &mut footer).unwrap();
    raw.extend_from_slice(&footer);
    let total_len = raw.len() as u64;
    raw[OFF_MAGIC..OFF_MAGIC + 4].copy_from_slice(&BUNDLE_MAGIC);
    raw[OFF_VERSION..OFF_VERSION + 2].copy_from_slice(&BUNDLE_VERSION.to_le_bytes());
    raw[OFF_FLAGS..OFF_FLAGS + 2].copy_from_slice(&BUNDLE_FLAG_PAGE_ALIGN_4096.to_le_bytes());
    raw[OFF_ENTRY_COUNT..OFF_ENTRY_COUNT + 4].copy_from_slice(&2u32.to_le_bytes());
    raw[OFF_INDEX_OFFSET..OFF_INDEX_OFFSET + 8].copy_from_slice(&index_offset.to_le_bytes());
    raw[OFF_INDEX_LENGTH..OFF_INDEX_LENGTH + 8]
        .copy_from_slice(&(footer.len() as u64).to_le_bytes());
    raw[OFF_TOTAL_LENGTH..OFF_TOTAL_LENGTH + 8].copy_from_slice(&total_len.to_le_bytes());
    let mut slice = raw.as_slice();
    assert!(read_ontological_index_via_range(&mut slice, 32_768).is_err());
}

#[test]
fn range_admission_enforces_exact_pre_read_max_index_bytes_boundaries() {
    let bytes = make_minimal_valid_chronicle();
    let index_length = u64::from_le_bytes(
        bytes[OFF_INDEX_LENGTH..OFF_INDEX_LENGTH + 8]
            .try_into()
            .unwrap(),
    );

    // Budget < 64 B rejects BEFORE the 1st range read (0 bytes fetched).
    let mut c0 = CountingByteRangeReader::new(bytes.as_slice());
    assert!(read_ontological_index_via_range(&mut c0, (BUNDLE_HEADER_SIZE - 1) as u64).is_err());
    assert_eq!(c0.range_reads(), 0);
    assert_eq!(c0.bytes_read(), 0);

    // Budget == 64 + index_length - 1 rejects BEFORE the 2nd range read (only 64 B header fetched).
    let mut c1 = CountingByteRangeReader::new(bytes.as_slice());
    let below_footer = (BUNDLE_HEADER_SIZE as u64) + index_length - 1;
    assert!(read_ontological_index_via_range(&mut c1, below_footer).is_err());
    assert_eq!(c1.range_reads(), 1);
    assert_eq!(c1.bytes_read(), BUNDLE_HEADER_SIZE as u64);

    // Budget == 64 + index_length fetches header + footer and rejects BEFORE the 3rd range read.
    let mut c2 = CountingByteRangeReader::new(bytes.as_slice());
    let exact_footer = (BUNDLE_HEADER_SIZE as u64) + index_length;
    assert!(read_ontological_index_via_range(&mut c2, exact_footer).is_err());
    assert_eq!(c2.range_reads(), 2);
    assert_eq!(c2.bytes_read(), exact_footer);
}

#[test]
fn rejects_multihop_meronymy_cycle_duplicate_chunks_dangling_cohorts_zero_diameter_and_ctrl_did() {
    // Multi-hop meronymy cycle A -> B -> C -> A.
    let mut cyc = OntologicalIndex::new(
        "did:q42:chronicle:cyc",
        CommonsMaturityTier::M1StructurallyAndCohortParameterized,
    );
    cyc.meronymy_links = vec![
        MeronymyLink {
            parent_uri: "urn:a".into(),
            child_uri: "urn:b".into(),
            relation: "hasStructuralPart".into(),
            scale_min_m: 1.0,
            scale_max_m: 10.0,
        },
        MeronymyLink {
            parent_uri: "urn:b".into(),
            child_uri: "urn:c".into(),
            relation: "hostsMicroOrganism".into(),
            scale_min_m: 1e-3,
            scale_max_m: 1e-2,
        },
        MeronymyLink {
            parent_uri: "urn:c".into(),
            child_uri: "urn:a".into(),
            relation: "hasCellularSample".into(),
            scale_min_m: 1e-6,
            scale_max_m: 1e-5,
        },
    ];
    assert!(cyc.validate().is_err());

    // Duplicate (uri, tier) and duplicate entry_key in tier_chunk_table.
    let mut dup_tier = OntologicalIndex::new(
        "did:q42:chronicle:dup-tier",
        CommonsMaturityTier::M1StructurallyAndCohortParameterized,
    );
    dup_tier.tier_chunk_table = vec![
        TierChunkEntry {
            uri: "urn:tree".into(),
            tier: 1,
            entry_key: "tiers/a.10d".into(),
            byte_offset: 4096,
            byte_length: 64,
            sha256_hex: "0".repeat(64),
        },
        TierChunkEntry {
            uri: "urn:tree".into(),
            tier: 1,
            entry_key: "tiers/b.10d".into(),
            byte_offset: 8192,
            byte_length: 64,
            sha256_hex: "1".repeat(64),
        },
    ];
    assert!(dup_tier.validate().is_err());

    dup_tier.tier_chunk_table[1].tier = 2;
    dup_tier.tier_chunk_table[1].entry_key = "tiers/a.10d".into();
    assert!(dup_tier.validate().is_err());

    // Dangling cohort_id referenced by an entity.
    let mut dangling = OntologicalIndex::new(
        "did:q42:chronicle:dangling",
        CommonsMaturityTier::M1StructurallyAndCohortParameterized,
    );
    dangling.entities.push(OntologicalEntityRecord {
        uri: "urn:e1".into(),
        kind: "STEM-E".into(),
        scale_min_m: 0.1,
        scale_max_m: 10.0,
        cohort_ids: vec![999],
    });
    assert!(dangling.validate().is_err());

    // Degenerate [0.0, 0.0] cohort diameter.
    let mut zero_dia = OntologicalIndex::new(
        "did:q42:chronicle:zero-dia",
        CommonsMaturityTier::M1StructurallyAndCohortParameterized,
    );
    zero_dia.structural_cohorts.push(StructuralCohortSelector {
        cohort_id: 1,
        q42_uri: "urn:q42:c1".into(),
        diameter_min_m: 0.0,
        diameter_max_m: 0.0,
        matter_id: 1,
        semantic_instrument_uri: "urn:inst:1".into(),
    });
    assert!(zero_dia.validate().is_err());

    // ASCII control character in chronicle_did.
    let ctrl_did = OntologicalIndex::new(
        "did:q42:chronicle:\x07bell",
        CommonsMaturityTier::M0AgentSeededProvisionalSketch,
    );
    assert!(ctrl_did.validate().is_err());
}

#[test]
fn canonical_cbor_sorts_map_keys_length_first_bytewise_and_reader_checks_entry_kind() {
    let mut idx = OntologicalIndex::new(
        "did:q42:chronicle:rfc8949",
        CommonsMaturityTier::M1StructurallyAndCohortParameterized,
    );
    idx.structural_cohorts.push(StructuralCohortSelector {
        cohort_id: 1,
        q42_uri: "urn:q42:c1".into(),
        diameter_min_m: 0.05,
        diameter_max_m: 0.3,
        matter_id: 7,
        semantic_instrument_uri: "urn:inst:1".into(),
    });
    idx.entities.push(OntologicalEntityRecord {
        uri: "urn:e1".into(),
        kind: "STEM-E".into(),
        scale_min_m: 0.1,
        scale_max_m: 10.0,
        cohort_ids: vec![1],
    });

    let cbor = idx.encode_to_cbor().unwrap();
    let val: CborValue = ciborium::from_reader(cbor.as_slice()).unwrap();
    let CborValue::Map(entries) = val else {
        panic!("expected CBOR map");
    };
    let encoded_keys: Vec<Vec<u8>> = entries
        .iter()
        .map(|(k, _)| {
            let mut kb = Vec::new();
            ciborium::into_writer(k, &mut kb).unwrap();
            kb
        })
        .collect();
    for pair in encoded_keys.windows(2) {
        let ord = pair[0].len().cmp(&pair[1].len()).then_with(|| pair[0].cmp(&pair[1]));
        assert!(
            ord.is_lt(),
            "RFC 8949 map keys not strictly length-first bytewise sorted: {:?} vs {:?}",
            pair[0],
            pair[1]
        );
    }

    // BundleReader::get_ontological_index() must reject wrong entry.kind fail-closed.
    let mut w = BundleWriter::new().with_page_align_4096(true);
    w.add_file(ONTOLOGICAL_INDEX_ENTRY_KEY, "json", cbor, None).unwrap();
    let bad_kind_bundle = w.build().unwrap();
    let reader = BundleReader::parse(&bad_kind_bundle).unwrap();
    assert!(reader.get_ontological_index().is_err());
}
