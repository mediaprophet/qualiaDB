//! Unit & probe tests for `qhmc:OntologicalIndex`, `M0–M3` fail-closed maturity gate,
//! multi-scale meronymy uplift, full-spectrum wavebands, and bounded byte-range discovery.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use super::cbor_ld_manifest::{
    AcousticAnchors, CborLdManifest, GeometryLayout, PayloadCatalogueEntry, SectionLayoutEntry,
};
use super::ontological_index::{
    CommonsMaturityTier, MeronymyLink, OntologicalEntityRecord, OntologicalIndex,
    StructuralCohortSelector, TierChunkEntry, WaveTransductionLink, WavebandCoverageDescriptor,
    WavebandDomain,
};
use super::ontological_range::{
    read_ontological_index_via_range, CountingByteRangeReader, SeekByteRangeReader,
};
use super::ontological_validate::sha256_bytes_to_hex;
use super::{BundleError, BundleReader, BundleWriter, BUNDLE_PAGE_ALIGN_4096};

fn build_multi_tier_chronicle_bundle(maturity: CommonsMaturityTier) -> Vec<u8> {
    let mut writer = BundleWriter::new().with_page_align_4096(true);
    // >= 2 MiB of Tier-0..4 parcels placed before the ontological index for deterministic offsets.
    let tiers: [(&str, &str, u8, usize, u8); 5] = [
        ("tiers/tier0_reference_master.10d", "10d", 0, 1_310_720, 0xA0),
        ("tiers/tier1_hero_near.10d", "10d", 1, 524_288, 0xB1),
        ("tiers/tier2_mid_detail.10d", "10d", 2, 262_144, 0xC2),
        ("tiers/tier3_far_proxy.10d", "10d", 3, 65_536, 0xD3),
        ("tiers/tier4_horizon_proxy.10d", "10d", 4, 16_384, 0xE4),
    ];
    for (key, kind, _, size, fill) in tiers {
        writer.add_file(key, kind, vec![fill; size], None).unwrap();
    }

    let planned = writer.planned_entries().unwrap();
    let mut index = OntologicalIndex::new("did:q42:chronicle:cotter-bend-reach-01", maturity);
    index.entities.push(OntologicalEntityRecord {
        uri: "urn:qualia:stem-e:cotter-bend-river-reach".into(),
        kind: "STEM-E".into(),
        scale_min_m: 1e-6,
        scale_max_m: 200.0,
        cohort_ids: vec![101, 102],
    });
    index.meronymy_links = vec![
        MeronymyLink {
            parent_uri: "urn:qualia:stem-e:cotter-bend-river-reach".into(),
            child_uri: "urn:qualia:step:granite-boulder-cohort".into(),
            relation: "hasStructuralPart".into(),
            scale_min_m: 0.25,
            scale_max_m: 120.0,
        },
        MeronymyLink {
            parent_uri: "urn:qualia:step:granite-boulder-cohort".into(),
            child_uri: "urn:qualia:stem-e:epilithic-diatom-biofilm".into(),
            relation: "hostsMicroOrganism".into(),
            scale_min_m: 1e-4,
            scale_max_m: 5e-3,
        },
        MeronymyLink {
            parent_uri: "urn:qualia:stem-e:epilithic-diatom-biofilm".into(),
            child_uri: "urn:qualia:stem-e:diatom-frustule-silica-cell".into(),
            relation: "hasCellularSample".into(),
            scale_min_m: 5e-7,
            scale_max_m: 5e-5,
        },
    ];
    for ((key, _, tier, _, _), entry) in tiers.iter().zip(planned.iter()) {
        assert_eq!(entry.key, *key);
        index.tier_chunk_table.push(TierChunkEntry {
            uri: format!("urn:qualia:chunk:tier{tier}"),
            tier: *tier,
            entry_key: entry.key.clone(),
            byte_offset: entry.offset,
            byte_length: entry.length,
            sha256_hex: sha256_bytes_to_hex(&entry.sha256),
        });
    }
    index.structural_cohorts = vec![
        StructuralCohortSelector {
            cohort_id: 101,
            q42_uri: "urn:qualia:q42:granite-boulder-cohort-a".into(),
            diameter_min_m: 0.5,
            diameter_max_m: 3.2,
            matter_id: 42,
            semantic_instrument_uri: "urn:qualia:instrument:lithology-granite-v1".into(),
        },
        StructuralCohortSelector {
            cohort_id: 102,
            q42_uri: "urn:qualia:q42:river-cobble-cohort-b".into(),
            diameter_min_m: 0.04,
            diameter_max_m: 0.25,
            matter_id: 43,
            semantic_instrument_uri: "urn:qualia:instrument:sediment-cobble-v1".into(),
        },
    ];
    // Full-spectrum wavebands well outside human visual (380-780 nm) and audible (20-20k Hz) limits.
    index.waveband_coverage = vec![
        WavebandCoverageDescriptor {
            wave_domain: WavebandDomain::ElectromagneticEmf,
            min_freq_hz: 0.0,
            max_freq_hz: 50.0,
            representation: "emf-dc-geomagnetic-vector".into(),
            provenance_uri: "urn:qualia:prov:magnetometer-dc".into(),
        },
        WavebandCoverageDescriptor {
            wave_domain: WavebandDomain::ElectromagneticEmf,
            min_freq_hz: 2.0e13,
            max_freq_hz: 1.0e15,
            representation: "emf-lwir-vis-uv-spectral".into(),
            provenance_uri: "urn:qualia:prov:spectroradiometer-v1".into(),
        },
        WavebandCoverageDescriptor {
            wave_domain: WavebandDomain::MechanicalAcousticQac,
            min_freq_hz: 0.05,
            max_freq_hz: 120_000.0,
            representation: "qac-infrasound-audible-ultrasound-hydrophone".into(),
            provenance_uri: "urn:qualia:prov:hydrophone-wideband".into(),
        },
    ];
    index.transduction_links.push(WaveTransductionLink {
        emf_uri: "urn:qualia:emf:water-surface-capillary-glint".into(),
        qac_uri: "urn:qualia:qac:riffle-cavitation-band".into(),
        transducer_kind: "hydrodynamic-surface-acoustic-optical".into(),
    });

    writer.add_ontological_index(&index).unwrap();
    writer.build().unwrap()
}

#[test]
fn hmc_ontological_index_range_read() {
    let bytes = build_multi_tier_chronicle_bundle(
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
    );
    assert!(
        bytes.len() >= 2 * 1024 * 1024,
        "expected >= 2 MiB chronicle bundle, got {} B",
        bytes.len()
    );

    let mut counting = CountingByteRangeReader::new(bytes.as_slice());
    let outcome = read_ontological_index_via_range(&mut counting, 32_768).unwrap();

    assert_eq!(counting.range_reads(), 3, "expected exactly 3 range fetches");
    assert!(
        counting.bytes_read() < 32_768,
        "range read fetched {} B (must be < 32 KiB)",
        counting.bytes_read()
    );
    assert!(
        (counting.bytes_read() as f64) / (bytes.len() as f64) < 0.02,
        "range read fetched >= 2% of total bundle ({} / {})",
        counting.bytes_read(),
        bytes.len()
    );
    assert_eq!(counting.bytes_read(), outcome.bytes_fetched);
    assert_eq!(outcome.index.tier_chunk_table.len(), 5);
    for chunk in &outcome.index.tier_chunk_table {
        assert_eq!(chunk.byte_offset % BUNDLE_PAGE_ALIGN_4096 as u64, 0);
    }

    // Verify Assistive Micro Lens scale uplift (10^2 m -> 10^-3 m -> 10^-6 m).
    let macro_links = outcome.index.select_meronymy_for_micro_lens(100.0);
    assert_eq!(macro_links.len(), 1);
    assert_eq!(macro_links[0].relation, "hasStructuralPart");

    let milli_links = outcome.index.select_meronymy_for_micro_lens(1e-3);
    assert_eq!(milli_links.len(), 1);
    assert_eq!(milli_links[0].relation, "hostsMicroOrganism");

    let micro_links = outcome.index.select_meronymy_for_micro_lens(1e-6);
    assert_eq!(micro_links.len(), 1);
    assert_eq!(micro_links[0].relation, "hasCellularSample");

    // Verify full BundleReader parity.
    let reader = BundleReader::parse(&bytes).unwrap();
    assert_eq!(reader.get_ontological_index().unwrap().unwrap(), outcome.index);
}

#[test]
fn file_backed_seek_range_reader_discovers_index_without_loading_bulk_tiers() {
    let bytes = build_multi_tier_chronicle_bundle(
        CommonsMaturityTier::M3SpecialistAndCommunityAttestedBenchmark,
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("chronicle.hmc");
    std::fs::write(&path, &bytes).unwrap();

    let file_reader = SeekByteRangeReader::open(&path).unwrap();
    let mut counting = CountingByteRangeReader::new(file_reader);
    let outcome = read_ontological_index_via_range(&mut counting, 32_768).unwrap();
    assert_eq!(
        outcome.index.maturity_tier,
        CommonsMaturityTier::M3SpecialistAndCommunityAttestedBenchmark
    );
    assert!(counting.bytes_read() < 32_768);
}

#[test]
fn maturity_gate_fails_closed_at_m2_and_m3() {
    for tier in [
        CommonsMaturityTier::M0AgentSeededProvisionalSketch,
        CommonsMaturityTier::M1StructurallyAndCohortParameterized,
    ] {
        let mut idx = OntologicalIndex::new("did:q42:chronicle:sketch", tier);
        idx.attested_solely_by_probabilistic_agent = true;
        idx.uses_legacy_hex_color_fallback = true;
        assert!(idx.validate().is_ok(), "{tier:?} should allow provisional claims");
    }

    for tier in [
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
        CommonsMaturityTier::M3SpecialistAndCommunityAttestedBenchmark,
    ] {
        let mut agent_only = OntologicalIndex::new("did:q42:chronicle:m2-bad-agent", tier);
        agent_only.attested_solely_by_probabilistic_agent = true;
        assert!(agent_only.validate().is_err());

        let mut hex_fallback = OntologicalIndex::new("did:q42:chronicle:m2-bad-hex", tier);
        hex_fallback.uses_legacy_hex_color_fallback = true;
        assert!(hex_fallback.validate().is_err());
    }
}

#[test]
fn rejects_invalid_schema_chunks_meronymy_cohorts_and_wavebands() {
    let mut bad_ver = OntologicalIndex::new("did:q42:chronicle:x", CommonsMaturityTier::M0AgentSeededProvisionalSketch);
    bad_ver.schema_version = 2;
    assert!(bad_ver.validate().is_err());

    let mut bad_did = OntologicalIndex::new("did:web:not-q42", CommonsMaturityTier::M0AgentSeededProvisionalSketch);
    assert!(bad_did.validate().is_err());
    bad_did.chronicle_did = "did:q42:ok".into();
    bad_did.context.clear();
    assert!(bad_did.validate().is_err());

    let mut bad_meronymy = OntologicalIndex::new("did:q42:chronicle:m", CommonsMaturityTier::M1StructurallyAndCohortParameterized);
    bad_meronymy.meronymy_links.push(MeronymyLink {
        parent_uri: "urn:a".into(),
        child_uri: "urn:a".into(),
        relation: "hasStructuralPart".into(),
        scale_min_m: 1.0,
        scale_max_m: 2.0,
    });
    assert!(bad_meronymy.validate().is_err());

    let mut bad_chunk = OntologicalIndex::new("did:q42:chronicle:c", CommonsMaturityTier::M1StructurallyAndCohortParameterized);
    bad_chunk.tier_chunk_table.push(TierChunkEntry {
        uri: "urn:c".into(),
        tier: 5,
        entry_key: "tiers/t5.10d".into(),
        byte_offset: 4096,
        byte_length: 64,
        sha256_hex: "0".repeat(64),
    });
    assert!(bad_chunk.validate().is_err());
    bad_chunk.tier_chunk_table[0].tier = 0;
    bad_chunk.tier_chunk_table[0].byte_offset = 64; // Inside header / not 4 KB aligned
    assert!(matches!(
        bad_chunk.validate(),
        Err(BundleError::UnpageAligned { .. })
    ));

    let mut dup_cohort = OntologicalIndex::new("did:q42:chronicle:coh", CommonsMaturityTier::M1StructurallyAndCohortParameterized);
    let cohort = StructuralCohortSelector {
        cohort_id: 7,
        q42_uri: "urn:q42:c7".into(),
        diameter_min_m: 0.1,
        diameter_max_m: 0.5,
        matter_id: 1,
        semantic_instrument_uri: "urn:inst:1".into(),
    };
    dup_cohort.structural_cohorts = vec![cohort.clone(), cohort];
    assert!(dup_cohort.validate().is_err());

    let mut neg_wave = OntologicalIndex::new("did:q42:chronicle:w", CommonsMaturityTier::M1StructurallyAndCohortParameterized);
    neg_wave.waveband_coverage.push(WavebandCoverageDescriptor {
        wave_domain: WavebandDomain::MechanicalAcousticQac,
        min_freq_hz: -1.0,
        max_freq_hz: 100.0,
        representation: "qac".into(),
        provenance_uri: "urn:p".into(),
    });
    assert!(neg_wave.validate().is_err());
}

#[test]
fn range_reader_rejects_zip_tampered_index_and_unaligned_bundles() {
    let fake_zip = b"PK\x03\x04".repeat(32);
    let mut zip_slice = fake_zip.as_slice();
    assert!(matches!(
        read_ontological_index_via_range(&mut zip_slice, 32_768),
        Err(BundleError::BadMagic)
    ));

    // Non-4096 bundle must fail closed.
    let mut w = BundleWriter::new();
    w.add_file("a.10d", "10d", vec![1u8; 64], None).unwrap();
    let unaligned = w.build().unwrap();
    let mut u_slice = unaligned.as_slice();
    assert!(matches!(
        read_ontological_index_via_range(&mut u_slice, 32_768),
        Err(BundleError::UnpageAligned { .. })
    ));

    // Tampering with the ontological index parcel bytes must fail SHA-256 verification on range read.
    let mut bytes = build_multi_tier_chronicle_bundle(
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
    );
    let mut probe = bytes.as_slice();
    let read = read_ontological_index_via_range(&mut probe, 32_768).unwrap();
    bytes[read.index_entry_offset as usize] ^= 0xFF;
    let mut tampered = bytes.as_slice();
    assert!(read_ontological_index_via_range(&mut tampered, 32_768).is_err());
}

#[test]
fn cbor_ld_manifest_supports_parcel_key_alias_and_full_spectrum_affordances() {
    // Legacy wire key `"payload_key"` deserializes cleanly into canonical `parcel_key`.
    let legacy_json = r#"{
        "payload_key": "notes/legacy-log.md",
        "mime_type": "text/markdown",
        "role": "field_notes",
        "byte_length": 42,
        "sha256_hex": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    }"#;
    let decoded_legacy: PayloadCatalogueEntry = serde_json::from_str(legacy_json).unwrap();
    assert_eq!(decoded_legacy.parcel_key, "notes/legacy-log.md");

    // Newly emitted manifests serialize canonical `"parcel_key"` on the wire.
    let serialized = serde_json::to_string(&decoded_legacy).unwrap();
    assert!(serialized.contains("\"parcel_key\""));
    assert!(!serialized.contains("\"payload_key\""));
    let decoded_canon: PayloadCatalogueEntry = serde_json::from_str(&serialized).unwrap();
    assert_eq!(decoded_canon, decoded_legacy);

    // UV-only asset with `acoustic_anchors = None` must NOT synthesize {200, 1000, 8000} Hz.
    let layout = GeometryLayout {
        surf1: SectionLayoutEntry { offset: 4096, length: 64, digest: "sha256-a".into() },
        impo1: SectionLayoutEntry { offset: 8192, length: 64, digest: "sha256-b".into() },
        mesh1: SectionLayoutEntry { offset: 12288, length: 64, digest: "sha256-c".into() },
        mesh2: None,
    };
    let mut manifest = CborLdManifest::new(
        "urn:uuid:test-waveband",
        "did:q42:issuer",
        "2026-12-20T00:00:00Z",
        "urn:qualia:entity:uv-flower",
        "DarwinianTaxon",
        "hmc://seeds/uv-petal",
        None::<AcousticAnchors>,
        layout,
        "did:q42:issuer#key-1",
        "zProof",
    );
    manifest
        .credential_subject
        .affordances
        .waveband_coverage
        .push(WavebandCoverageDescriptor {
            wave_domain: WavebandDomain::ElectromagneticEmf,
            min_freq_hz: 7.5e14,
            max_freq_hz: 1.2e15,
            representation: "emf-uv-only".into(),
            provenance_uri: "urn:qualia:prov:uv".into(),
        });
    let json = manifest.encode_to_json().unwrap();
    assert!(
        !json.contains("acoustic_anchors"),
        "UV-only manifest must not serialize synthetic acoustic_anchors"
    );
    let cbor = manifest.encode_to_cbor().unwrap();
    let back = CborLdManifest::decode_from_cbor(&cbor).unwrap();
    assert_eq!(back.credential_subject.affordances.acoustic_anchors, None);
    assert_eq!(back, manifest);
}
