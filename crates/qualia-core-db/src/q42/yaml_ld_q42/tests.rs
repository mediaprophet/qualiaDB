use super::*;

    const WORKSPACE_YAML: &str = r##"
"@id": "did:q42:app:health-dashboard"
theme_tokens:
  primary: "#58a6ff"
pages:
  - url_path: "/health"
    name: "Health Dashboard"
    panes:
      - component_id: "sensor-data"
        x: 1
        y: 1
        w: 6
        h: 4
        data_bindings:
          - "did:q42:patient1#heartrate"
    views:
      - manifold: "did:q42:patient1#vitals"
        kind: "Scene3D"
        sensitivity: "RightsBounded"
        requires_attestation: true
"##;

    const HCF_YAML: &str = r##"
"@context":
  "@vocab": "https://qualiadb.org/schema/hcf#"
"@id": "doc:civics_writing_sample"
"@type": "HypermediaDocument"
"title": "Civics Writing Sample"
"author": "Timothy Holborn"
"date": "2026-09-26"
"licence": "PermissiveCommons"
"summary": "Minimal HCF for wasm ingest"
"depicts":
  - "did:q42:design:rover_field_utility_4wd"
"tags":
  - civics
  - yaml-ld-q42
"content":
  - "@type": "Section"
    "heading": "Introduction"
    "blocks":
      - "@type": "Paragraph"
        "text": "HypermediaDocument is the SoT; Markdown is an optional projector."
        "markdown": "**Bold** projector field"
"##;

    const ASSET_YAML: &str = r##"
---
"@context":
  "@vocab": "https://qualiadb.org/schema/q42#"
"@id": "urn:qualia:design:rover-field-utility-4wd:rev1"
"@type":
  - "HypermediaAssetManifest"
  - "made:Artefact"
name: "rover-field-utility-4wd"
title: "NPWS 4WD Field Utility Rover"
brief: "Made-World Hypermedia (.hmc) Digital Twin"
did: "did:q42:design:rover_field_utility_4wd"
domain: "made_world"
fiction: false
quality_profile: "production16"
licence_policy: "PermissiveCommons"
project:
  working: "ontology"
  delivered: "dist"
  sources:
    - "manifest.q42.yaml"
    - "ontology/artefact.ttl"
    - "source/rover-field-utility-4wd.vibe"
dimensions_si:
  length_m: 4.92
  curb_mass_kg: 2280.0
profiles:
  - id: "film"
    target: "linear_render"
    resource: "dist/rover-field-utility-4wd-pbr.10d"
  - id: "open_world_game"
    target: "realtime_streaming"
    resource: "dist/lods/rover-field-utility-4wd-lod0.10d"
  - id: "cartoon"
    target: "stylized_realtime"
    shading_model: "Stylized"
    resource: "dist/rover-field-utility-4wd.10d"
components:
  - id: "chassis-frame"
    did: "did:q42:design:rover_field_utility_4wd#part-chassis-frame"
    class: "made:StructuralFrame"
    label: "Ladder-frame steel chassis"
ports:
  - id: "aux-dc-bus-24v"
    medium: "electrical_dc"
    direction: "bidirectional"
    unit: "qudt:Watt"
    rated_capacity: 2400.0
instance_state_64:
  id: "q42state:rover_instance_state_64"
  struct_size_bytes: 64
  axes: "vec4<f32>: [steering, suspension, weathering, battery_soc]"
  stages:
    - id: "factory_new"
      min: 0.0
      max: 0.15
distributions:
  - id: "hmc-container"
    title: "Hypermedia Container"
    format: "application/vnd.qualia.hmc"
    path: "dist/rover-field-utility-4wd.hmc"
    derived_from: "source/rover-field-utility-4wd.vibe"
lods:
  - id: "lod0"
    file: "dist/lods/rover-field-utility-4wd-lod0.10d"
    distance_band_m: "0-25m"
    triangles: 65000
"##;

    #[test]
    fn compile_workspace_pages_emits_page_pane_and_manifold_view_quins() {
        let (quins, lex) =
            compile_workspace_yaml_ld_to_quins(WORKSPACE_YAML.as_bytes(), 42, 7).unwrap();
        assert!(
            quins.len() >= 8,
            "expected page + pane + view quins, got {}",
            quins.len()
        );
        let pred_page = q_hash("q42:SystemPageDef");
        let pred_pane = q_hash("q42:SystemPaneState");
        let pred_view = q_hash("q42:ManifoldViewDef");
        let pred_binding = q_hash("q42:paneDataBinding");
        assert!(quins.iter().any(|q| q.predicate == pred_page));
        assert!(quins.iter().any(|q| q.predicate == pred_pane));
        assert!(quins.iter().any(|q| q.predicate == pred_view));
        assert!(quins.iter().any(|q| q.predicate == pred_binding));
        assert!(lex.values().any(|s| s == "did:q42:patient1#vitals"));
        assert_eq!(quins[0].context, 42);
    }

    #[test]
    fn compile_hcf_emits_title_heading_text_and_lexicon() {
        let (quins, lexicon) = compile_hcf_yaml_ld_to_quins(HCF_YAML.as_bytes(), 1, 9).unwrap();
        assert!(!quins.is_empty());
        assert!(lexicon.values().any(|s| s == "Civics Writing Sample"));
        assert!(lexicon.values().any(|s| s == "Introduction"));
        assert!(lexicon
            .values()
            .any(|s| s.contains("HypermediaDocument is the SoT")));
        assert!(lexicon.values().any(|s| s.contains("Bold")));
        assert!(lexicon.values().any(|s| s == "civics"));
        assert!(lexicon
            .values()
            .any(|s| s == "did:q42:design:rover_field_utility_4wd"));
        let pred_title = q_hash("hcf:title");
        assert!(quins.iter().any(|q| q.predicate == pred_title));
        let pred_heading = q_hash("hcf:heading");
        assert!(quins.iter().any(|q| q.predicate == pred_heading));
        let pred_text = q_hash("hcf:text");
        assert!(quins.iter().any(|q| q.predicate == pred_text));
        let pred_md = q_hash("hcf:markdown");
        assert!(quins.iter().any(|q| q.predicate == pred_md));
    }

    #[test]
    fn compile_asset_manifest_emits_dcat_bom_ports_lods_and_extracts_project() {
        let (quins, lex, fmt) = compile_yaml_ld_q42_auto(ASSET_YAML.as_bytes(), 7, 1).unwrap();
        assert_eq!(fmt, "yaml-ld-q42/asset");
        assert!(quins.len() >= 25, "got {} quins", quins.len());
        assert!(lex
            .values()
            .any(|s| s == "did:q42:design:rover_field_utility_4wd#part-chassis-frame"));
        assert!(lex.values().any(|s| s == "dist/rover-field-utility-4wd.hmc"));
        assert!(quins
            .iter()
            .any(|q| q.predicate == q_hash("made:hasComponent")));
        assert!(quins.iter().any(|q| q.predicate == q_hash("made:hasPort")));
        assert!(quins
            .iter()
            .any(|q| q.predicate == q_hash("dcat:distribution")));
        assert!(quins
            .iter()
            .any(|q| q.predicate == q_hash("q42:hasLodLevel")));
        assert!(quins
            .iter()
            .any(|q| q.predicate == q_hash("q42:hasDeliveryProfile")));

        let cfg = extract_synth_project_from_yaml_ld(ASSET_YAML.as_bytes()).unwrap();
        assert_eq!(cfg.name, "rover-field-utility-4wd");
        assert_eq!(cfg.domain, "made_world");
        assert_eq!(cfg.working, "ontology");
        assert_eq!(cfg.delivered, "dist");
        assert_eq!(cfg.sources.len(), 3);
    }

    #[test]
    fn auto_dispatches_workspace_hcf_and_asset() {
        let (wq, wlex, wfmt) = compile_yaml_ld_q42_auto(WORKSPACE_YAML.as_bytes(), 0, 1).unwrap();
        assert_eq!(wfmt, "yaml-ld-q42/workspace");
        assert!(wq.len() >= 2);
        assert!(!wlex.is_empty());

        let (hq, hlex, hfmt) = compile_yaml_ld_q42_auto(HCF_YAML.as_bytes(), 0, 1).unwrap();
        assert_eq!(hfmt, "yaml-ld-q42/hcf");
        assert!(!hq.is_empty());
        assert!(!hlex.is_empty());

        let (aq, alex, afmt) = compile_yaml_ld_q42_auto(ASSET_YAML.as_bytes(), 0, 1).unwrap();
        assert_eq!(afmt, "yaml-ld-q42/asset");
        assert!(!aq.is_empty());
        assert!(!alex.is_empty());
    }

    #[test]
    fn auto_rejects_unknown_shape() {
        let err = compile_yaml_ld_q42_auto(b"foo: bar\n", 0, 0).unwrap_err();
        assert!(
            err.contains("HypermediaAssetManifest")
                || err.contains("WebizenWorkspace")
                || err.contains("HypermediaDocument"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn hcf_content_without_type_still_compiles() {
        let yaml = r#"
"@id": "doc:bare"
"content":
  - heading: "Only section"
    blocks:
      - text: "hello"
"#;
        let (quins, lexicon) = compile_hcf_yaml_ld_to_quins(yaml.as_bytes(), 0, 0).unwrap();
        assert!(!quins.is_empty());
        assert!(lexicon.values().any(|s| s == "Only section"));
        assert!(lexicon.values().any(|s| s == "hello"));
    }

    #[test]
    fn compile_multiscale_computational_strata_and_archetype_instance_with_utf8_labels() {
        let yaml = r##"
"@id": "urn:qualia:instance:corymbia-tree-042"
"@type": "HypermediaAssetManifest"
name: "corymbia-aparrerinja-instance-042"
domain: "biosphere"
epistemic_zone: "reality"
embodiment_mode: "archetype_instance"
labels:
  en: "Ghost Gum"
  rer: "Ilwempe"
  zh: "幽灵桉"
  ar: "شجرة الصمغ الشبح"
coordinates_10d: [1.0, 3.0, 2.0, -23.6980, 133.8807, 582.4, 1732060800.0, 0.92, 0.99, 0.55]
archetype_ref:
  digest: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
  digest_alg: "BLAKE3-256"
  entity_id: "did:q42:taxon:corymbia_aparrerinja#archetype"
  taxon_iri: "https://intenteco.org/taxa/Corymbia_aparrerinja"
  seed: 987654321012345678
  age_days: 14600.0
  stage: "Adult"
computational_strata:
  - id: "leaf-lamina"
    level: "L1_OrganOrSubsystem"
    kind: "OrganOrSubAssembly"
    embodiment_state: "ArchetypeReferenced"
    scale_m: 0.12
  - id: "leaf-trichomes-and-stomata"
    level: "L2_TissueOrFollicle"
    kind: "FollicleOrTrichome"
    parent: "leaf-lamina"
    embodiment_state: "ProceduralSynthesized"
    scale_m: 0.00015
  - id: "endophytic-mycelium-and-phyllosphere-bacteria"
    level: "L3_HarbouredConsortia"
    kind: "EndophyticOrDermatophyticFungus"
    regime: "MutualistSymbiont"
    parent: "leaf-lamina"
    taxon_iri: "https://intenteco.org/taxa/Botryosphaeria_australis"
    embodiment_state: "ComputationalOnly"
    n3_rule: "urn:qualia:logic:EndophyteDroughtResilienceRule"
    belnap_status: "True"
  - id: "chloroplast-photosystem-ii"
    level: "L4_CellularOrOrganellar"
    kind: "ChloroplastOrPlastid"
    parent: "leaf-lamina"
    embodiment_state: "ComputationalOnly"
  - id: "chlorophyll-a-reaction-center-dft"
    level: "L6_QuantumChemistry"
    kind: "DftExchangeCorrelationGrid"
    regime: "ElectronicExcitation"
    parent: "chloroplast-photosystem-ii"
    quantum_basis: "def2-SVP"
    xc_functional: "GGA-PBE-Autodiff"
    hartree_energy: -2934.12841797
    homo_lumo_gap_ev: 1.86
    qpu_nquin: "urn:qualia:qforge:statevector:ps2_chl_a_excited"
"##;
        let (quins, lex, fmt) = compile_yaml_ld_q42_auto(yaml.as_bytes(), 99, 12).unwrap();
        assert_eq!(fmt, "yaml-ld-q42/asset");
        assert!(lex.values().any(|s| s == "Ilwempe@rer"));
        assert!(lex.values().any(|s| s == "幽灵桉@zh"));
        assert!(lex.values().any(|s| s == "شجرة الصمغ الشبح@ar"));
        assert!(quins
            .iter()
            .any(|q| q.predicate == q_hash("q42:hasArchetypeRef")));
        assert!(quins
            .iter()
            .any(|q| q.predicate == q_hash("q42:hasComputationalStratum")));
        assert!(quins
            .iter()
            .any(|q| q.predicate == q_hash("q42chem:hartreeEnergy")));
        assert!(quins
            .iter()
            .any(|q| q.predicate == q_hash("q42chem:qForgeStateVectorNQuin")));
        assert!(quins
            .iter()
            .any(|q| q.predicate == q_hash("q42:coord10d:mu")));
    }

    #[test]
    fn asset_manifest_did_emits_qrel_has_canonical_anchor_and_zero_owl_same_as() {
        let yaml = r#"
"@id": "https://ns.civics.au/asset/test-anchor"
"@type": "HypermediaAssetManifest"
did: "did:q42:asset:test_anchor"
name: "test-anchor"
project:
  working: "ontology"
  delivered: "dist"
"#;
        let (quins, lexicon, fmt) = compile_yaml_ld_q42_auto(yaml.as_bytes(), 11, 3).unwrap();
        assert_eq!(fmt, "yaml-ld-q42/asset");
        assert!(
            quins.iter().any(|q| q.predicate == q_hash("qrel:hasCanonicalAnchor")),
            "DID must emit qrel:hasCanonicalAnchor"
        );
        assert!(
            quins.iter().any(|q| q.predicate == q_hash("dct:identifier")),
            "DID must emit dct:identifier"
        );
        assert!(
            !quins.iter().any(|q| q.predicate == q_hash("owl:sameAs")),
            "owl:sameAs must never be emitted"
        );
        assert!(
            !lexicon.values().any(|s| s == "owl:sameAs" || s == "owl:Thing"),
            "lexicon must not contain owl:sameAs or owl:Thing"
        );
    }
