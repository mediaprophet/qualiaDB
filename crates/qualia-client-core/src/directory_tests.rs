//! Unit and `.q42` round-trip tests for `directory` (`WP-NP-04`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use super::*;
use qualia_core_db::q42_lex::Q42LexMmap;
use qualia_core_db::q42_volume::{OpfsSliceRangeSource, Q42RangeVolume};
use std::collections::BTreeMap;

fn actor(id: &str, name: &str, did: &str, ty: &str, roles: &[&str]) -> Actor {
    Actor {
        id: id.into(),
        actor_type: ty.into(),
        name: name.into(),
        organization: None,
        qualifications: vec![],
        roles: roles.iter().map(|s| s.to_string()).collect(),
        verification_status: "VERIFIED".into(),
        pairwise_did: did.into(),
        root_did_uri: None,
        routing_hints: vec![],
    }
}

fn contact(name: &str, did: &str, categories: &[&str]) -> ChatContact {
    ChatContact {
        actor_id: format!("contact-{did}"),
        display_name: name.into(),
        did: did.into(),
        source: "connect".into(),
        added_at: 0,
        relay_endpoint: None,
        nym_address: None,
        categories: categories.iter().map(|s| s.to_string()).collect(),
    }
}

fn entries_of(actors: &[Actor], contacts: &[ChatContact]) -> Vec<DirectoryEntry> {
    build_view_core(actors, contacts, &BTreeMap::new(), builtin_categories(), &[]).entries
}

fn agreement(id: &str, relationship_did: &str, parties: &[&str]) -> Agreement {
    Agreement {
        id: id.into(),
        title: "Care relationship".into(),
        relationship_did: relationship_did.into(),
        parties: parties.iter().map(|s| s.to_string()).collect(),
        values_anchors: vec!["urn:qualia:values:udhr".into()],
        undertakings: vec![],
        consents: vec![],
        stage: crate::agreements::FormationStage::Draft,
        jurisdiction: None,
        intents: Vec::new(),
        artifact_context: None,
        created_at: 0,
        updated_at: 0,
    }
}

#[test]
fn slugify_makes_stable_ids() {
    assert_eq!(slugify("Health Practitioners"), "health-practitioners");
    assert_eq!(slugify("  My Co-op!! "), "my-co-op");
    assert_eq!(slugify("A/B\\C"), "a-b-c");
}

#[test]
fn slugify_preserves_full_utf8_scripts_and_hashes_emoji_only() {
    assert_eq!(slugify("家族"), "家族");
    assert_eq!(slugify("العائلة"), "العائلة");
    assert_eq!(slugify("परिवार"), "परिवार");
    assert_eq!(slugify("Семья"), "семья");
    // Cherokee became bicameral in Unicode 8.0: U+13E3 U+13B3 U+13A9 lowercases to U+ABB3 U+AB83 U+AB79.
    assert_eq!(slugify("ᏣᎳᎩ"), "ꮳꮃꭹ");
    assert_eq!(slugify("ꮳꮃꭹ"), "ꮳꮃꭹ");
    assert_eq!(slugify("W̱SÁNEĆ"), "w̱sáneć");
    let fam_emoji = slugify("👨‍👩‍👧‍👦");
    let fire_emoji = slugify("🔥🔥");
    assert!(fam_emoji.starts_with("u-") && fam_emoji.len() == 18);
    assert!(fire_emoji.starts_with("u-") && fire_emoji.len() == 18);
    assert_ne!(fam_emoji, fire_emoji);
    assert_eq!(slugify("   "), "");
}

#[test]
fn inference_routes_by_kind_and_org() {
    assert!(infer_categories(&["clinician".into()], &None).contains(&"health".to_string()));
    assert!(infer_categories(&["AGENT".into()], &None).contains(&"agents".to_string()));
    assert!(!infer_categories(&["AGENT".into()], &None).contains(&"people".to_string()));
    assert!(infer_categories(&["FRIEND".into()], &None).contains(&"family-friends".to_string()));
    assert!(infer_categories(&[], &Some("Acme".into())).contains(&"organizations".to_string()));
    assert!(!infer_categories(&[], &Some("Acme".into())).contains(&"people".to_string()));
    assert!(infer_categories(&[], &None).contains(&"people".to_string()));
    let affiliated = infer_categories(&["clinician".into()], &Some("Acme".into()));
    assert!(affiliated.contains(&"people".to_string()));
    assert!(affiliated.contains(&"organizations".to_string()));
}

#[test]
fn who_kind_cuts_human_org_tool() {
    assert_eq!(classify_who_kind(&["FRIEND".into()], &None), WhoKind::Human);
    assert_eq!(classify_who_kind(&["ORGANIZATION".into()], &None), WhoKind::Organization);
    assert_eq!(classify_who_kind(&["AGENT".into()], &None), WhoKind::Tool);
    assert_eq!(classify_who_kind(&["chatbot".into()], &None), WhoKind::Tool);
    assert_eq!(classify_who_kind(&["clinician".into()], &Some("Acme Hospital".into())), WhoKind::Human);
    assert_eq!(WhoKind::Organization.chrome_label(), "Organization · legal person");
    assert_eq!(WhoKind::Tool.chrome_label(), "Tool");
    assert_eq!(WhoKind::Human.chrome_label(), "Human");
}

#[test]
fn directory_lists_humans_first() {
    let actors = vec![
        actor("org", "Acme Ltd", "did:wf:acme", "ORGANIZATION", &[]),
        actor("bot", "HelpBot", "did:wf:bot", "AGENT", &["chatbot"]),
        actor("zed", "Zed", "did:wf:zed", "FRIEND", &[]),
        actor("ann", "Ann", "did:wf:ann", "FRIEND", &[]),
    ];
    let view = build_view_core(&actors, &[], &BTreeMap::new(), builtin_categories(), &[]);
    let names: Vec<&str> = view.entries.iter().map(|e| e.display_name.as_str()).collect();
    assert_eq!(names, vec!["Ann", "Zed", "Acme Ltd", "HelpBot"]);
    assert_eq!(view.entries[0].who_kind, "human");
    assert_eq!(view.entries[2].who_kind, "organization");
    assert_eq!(view.entries[3].who_kind, "tool");
}

#[test]
fn same_did_in_both_stores_merges_to_one_entry() {
    let actors = vec![actor("a1", "Dr Smith", "did:wf:smith", "PRACTITIONER", &["clinician"])];
    let contacts = vec![contact("Dr Smith", "did:wf:smith", &["health"])];
    let view = build_view_core(&actors, &contacts, &BTreeMap::new(), builtin_categories(), &[]);
    assert_eq!(view.entries.len(), 1);
    assert_eq!(view.entries[0].sources, vec!["directory-actor", "contact"]);
    assert!(view.entries[0].categories.contains(&"health".to_string()));
}

#[test]
fn directory_entry_carries_nym_address_from_contact() {
    let mut c = contact("Bob", "did:qi:bob", &[]);
    c.nym_address = Some("bob_client.bob_sphinx@nym_gateway".into());
    let view = build_view_core(&[], &[c], &BTreeMap::new(), builtin_categories(), &[]);
    assert_eq!(view.entries[0].nym_address, Some("bob_client.bob_sphinx@nym_gateway".into()));
}

#[test]
fn explicit_assignment_overrides_inference() {
    let actors = vec![actor("a1", "Bob", "did:wf:bob", "FRIEND", &[])];
    let mut assignments = BTreeMap::new();
    assignments.insert("did:wf:bob".to_string(), vec!["cooperative".to_string()]);
    let view = build_view_core(&actors, &[], &assignments, builtin_categories(), &[]);
    assert_eq!(view.entries[0].categories, vec!["cooperative".to_string()]);
}

#[test]
fn distinct_dids_stay_separate_and_sorted() {
    let actors = vec![
        actor("a1", "Zed", "did:wf:z", "FRIEND", &[]),
        actor("a2", "Ann", "did:wf:a", "FRIEND", &[]),
    ];
    let view = build_view_core(&actors, &[], &BTreeMap::new(), builtin_categories(), &[]);
    assert_eq!(view.entries[0].display_name, "Ann");
    assert_eq!(view.entries[1].display_name, "Zed");
}

#[test]
fn agreements_join_onto_the_governed_party() {
    let actors = vec![
        actor("a1", "Dr Smith", "did:wf:smith", "PRACTITIONER", &["clinician"]),
        actor("a2", "Bob", "did:wf:bob", "FRIEND", &[]),
    ];
    let ags = vec![agreement("ag-1", "did:wf:smith", &["did:wf:me", "did:wf:smith"])];
    let view = build_view_core(&actors, &[], &BTreeMap::new(), builtin_categories(), &ags);
    assert_eq!(view.entries.iter().find(|e| e.did == "did:wf:smith").unwrap().agreement_ids, vec!["ag-1"]);
    assert!(view.entries.iter().find(|e| e.did == "did:wf:bob").unwrap().agreement_ids.is_empty());
    let r = search_core(view.entries, builtin_categories(), "", &BTreeMap::new());
    let facet = r.facets.iter().find(|f| f.id == "agreements").unwrap();
    assert!(facet.values.iter().any(|v| v.value == "with" && v.count == 1));
    assert!(facet.values.iter().any(|v| v.value == "without" && v.count == 1));
}

#[test]
fn concept_search_matches_by_meaning() {
    let actors = vec![actor("a1", "Dr Smith", "did:wf:smith", "PRACTITIONER", &["clinician"])];
    let entries = entries_of(&actors, &[]);
    assert_eq!(search_core(entries.clone(), builtin_categories(), "doctor", &BTreeMap::new()).total, 1);
    assert_eq!(search_core(entries, builtin_categories(), "cooperative", &BTreeMap::new()).total, 0);
}

#[test]
fn query_tokens_are_anded() {
    let actors = vec![
        actor("a1", "Dr Smith", "did:wf:smith", "FRIEND", &[]),
        actor("a2", "Dr Jones", "did:wf:jones", "FRIEND", &[]),
    ];
    let r = search_core(entries_of(&actors, &[]), builtin_categories(), "dr smith", &BTreeMap::new());
    assert_eq!(r.total, 1);
    assert_eq!(r.entries[0].display_name, "Dr Smith");
}

#[test]
fn facets_count_and_narrow() {
    let actors = vec![
        actor("a1", "Dr Smith", "did:wf:smith", "PRACTITIONER", &["clinician"]),
        actor("a2", "Bob", "did:wf:bob", "FRIEND", &[]),
    ];
    let entries = entries_of(&actors, &[]);
    let all = search_core(entries.clone(), builtin_categories(), "", &BTreeMap::new());
    assert_eq!(all.facets.iter().find(|f| f.id == "category").unwrap().values.iter().find(|v| v.value == "health").unwrap().count, 1);
    let mut sel = BTreeMap::new();
    sel.insert("category".into(), vec!["health".into()]);
    let narrowed = search_core(entries, builtin_categories(), "", &sel);
    assert_eq!(narrowed.total, 1);
    assert_eq!(narrowed.entries[0].display_name, "Dr Smith");
}

#[test]
fn user_can_dismiss_all_starters_and_organise_via_personal_ontology_and_instruments() {
    let mut store = UserOrganisedDirectoryStore::new(1_765_000_000);
    assert_eq!(store.starter_suggestions.len(), 9);
    assert!(store.starter_suggestions.iter().all(|s| s.curation_status == CurationStatus::Proposed));
    assert!(store.active_categories().iter().all(|c| !c.builtin));

    store.rename_category("family-friends", "家族と友達").unwrap();
    assert_eq!(store.active_categories().iter().find(|c| c.id == "family-friends").unwrap().label, "家族と友達");

    store.dismiss_all_starter_suggestions();
    assert!(store.active_categories().is_empty());

    let custom = store.add_custom_category("परिवार").unwrap();
    assert_eq!(custom.id, "परिवार");
    assert!(store.define_personal_concept(PersonalOntologyConcept {
        concept_iri: "urn:personal:care-circle".into(),
        labels: BTreeMap::from([("en".into(), "Care Circle".into()), ("ja".into(), "ケアサークル".into())]),
        broader_iris: vec!["skos:Concept".into()],
        facet_tags: vec!["sanctuary".into()],
        n3_lens_rule: Some("{ ?x a values:NaturalPerson } => { ?x dir:careCircle true } .".into()),
    }).is_ok());
    assert!(store.define_personal_concept(PersonalOntologyConcept {
        concept_iri: "urn:personal:bad".into(),
        labels: BTreeMap::from([("en".into(), "Bad".into())]),
        broader_iris: vec!["owl:Thing".into()],
        facet_tags: vec![],
        n3_lens_rule: None,
    }).is_err());

    // collect != activate; deactivate preserves historical_entry_ids
    store.collect_instrument(MountedSemanticInstrument {
        instrument_iri: "si:homelessness-inquiry-pack".into(),
        title: "Civics Homelessness Inquiry Pack".into(),
        version: "1.0.0".into(),
        collected: false,
        active: true,
        concept_iris: vec!["urn:si:housing-advocate".into()],
        shacl_shape_iris: vec!["urn:si:DutyOfInquiryShape".into()],
        n3_rules: vec!["{ ?x a spc:SocialRelation } => { ?x dir:inquiryVisible true } .".into()],
        historical_entry_ids: vec!["did:qi:entry-hist-1".into()],
    }).unwrap();
    assert!(store.active_instrument_concepts().is_empty(), "collected instrument must stay quarantined until activated");
    store.activate_instrument("si:homelessness-inquiry-pack").unwrap();
    assert_eq!(store.active_instrument_concepts(), vec!["urn:si:housing-advocate"]);
    store.deactivate_instrument("si:homelessness-inquiry-pack").unwrap();
    assert!(store.active_instrument_concepts().is_empty());
    assert_eq!(store.instruments[0].historical_entry_ids, vec!["did:qi:entry-hist-1"]);
}

#[test]
fn guardianship_regimes_exit_persistence_ceremonies_gate_and_q42_roundtrip() {
    let mut store = UserOrganisedDirectoryStore::new(1_765_000_100);
    // Turn 1D gate fails closed before principal + relation/scope exist
    assert!(store.evaluate_asset_creation_readiness(None, false).is_err());
    assert!(DirectoryAssetReadinessGate::evaluate(&store, None, true).unwrap().ephemeral_scratch);

    store.set_sanctuary_principal("did:qi:alice", "Alice", true, true);
    assert!(store.evaluate_asset_creation_readiness(None, false).is_err());

    let alice = UserOrganisedEntry {
        did: "did:qi:alice".into(),
        display_name: "Alice".into(),
        subject_kind: DirectorySubjectKind::NaturalPerson,
        categories: vec!["people".into()],
        enumerated_identity: Some(EnumeratedIdentity::pairwise(
            "did:qi:alice",
            "home",
            vec![6_000, 5_000],
        )),
        relay: StoreAndForwardRelay::HomeHostAppliance,
        verification_status: "VERIFIED".into(),
        active: true,
    };
    let child = UserOrganisedEntry {
        did: "did:qi:leo".into(),
        display_name: "Leo".into(),
        subject_kind: DirectorySubjectKind::NaturalPerson,
        categories: vec![],
        enumerated_identity: None,
        relay: StoreAndForwardRelay::DirectPeer,
        verification_status: "VERIFIED".into(),
        active: true,
    };
    let river = UserOrganisedEntry {
        did: "did:qi:yarra-river".into(),
        display_name: "Birrarung (Yarra River)".into(),
        subject_kind: DirectorySubjectKind::PlaceOrEcosystem { bioregion_or_country: Some("Wurundjeri Country".into()) },
        categories: vec![],
        enumerated_identity: None,
        relay: StoreAndForwardRelay::DirectPeer,
        verification_status: "ATTESTED".into(),
        active: true,
    };
    let bot = UserOrganisedEntry {
        did: "did:qi:agent:scribe".into(),
        display_name: "Scribe Agent".into(),
        subject_kind: DirectorySubjectKind::SoftwareAgentInstrument {
            directing_principal_dids: vec!["did:qi:alice".into()],
            entity_contexts: vec!["urn:entity:clinic".into()],
        },
        categories: vec![],
        enumerated_identity: None,
        relay: StoreAndForwardRelay::PocketCosignerMobile,
        verification_status: "ATTESTED".into(),
        active: true,
    };
    let coop = UserOrganisedEntry {
        did: "did:qi:org:commons".into(),
        display_name: "Commons Coop".into(),
        subject_kind: DirectorySubjectKind::LegalOrganization { controlling_mind_dids: vec!["did:qi:alice".into()] },
        categories: vec![],
        enumerated_identity: None,
        relay: StoreAndForwardRelay::DirectPeer,
        verification_status: "ATTESTED".into(),
        active: true,
    };
    for e in [alice, child, river, bot, coop] { store.upsert_entry(e).unwrap(); }

    // Reject unanchored agent:software
    assert!(store.upsert_entry(UserOrganisedEntry {
        did: "did:qi:agent:rogue".into(),
        display_name: "Rogue".into(),
        subject_kind: DirectorySubjectKind::SoftwareAgentInstrument { directing_principal_dids: vec![], entity_contexts: vec![] },
        categories: vec![],
        enumerated_identity: None,
        relay: StoreAndForwardRelay::DirectPeer,
        verification_status: "UNVERIFIED".into(),
        active: true,
    }).is_err());

    // Enforce HumanSupportedAgency subject MUST be NaturalPerson
    assert!(store.attach_guardianship(GuardianshipBinding {
        relation_id: "rel-bad-human".into(),
        regime: GuardianshipRegimeKind::HumanSupportedAgency,
        guardian_dids: vec!["did:qi:alice".into()],
        subject_did: "did:qi:yarra-river".into(),
        authority_basis: "bad".into(),
        quorum_threshold: 1,
        control_stage: ControlStage::CoSigned,
        active: true,
    }).is_err());

    // Valid 4 regimes
    for (id, regime, subj) in [
        ("rel-ward", GuardianshipRegimeKind::HumanSupportedAgency, "did:qi:leo"),
        ("rel-river", GuardianshipRegimeKind::EcologicalAndCulturalCustodianship, "did:qi:yarra-river"),
        ("rel-coop", GuardianshipRegimeKind::CollectiveFiduciaryStewardship, "did:qi:org:commons"),
        ("rel-bot", GuardianshipRegimeKind::InstrumentalApparatus, "did:qi:agent:scribe"),
    ] {
        store.attach_guardianship(GuardianshipBinding {
            relation_id: id.into(),
            regime,
            guardian_dids: vec!["did:qi:alice".into()],
            subject_did: subj.into(),
            authority_basis: "UDHR / SPC Charter".into(),
            quorum_threshold: 1,
            control_stage: ControlStage::CoSigned,
            active: true,
        }).unwrap();
    }

    // Noisy-OR < 1.0 guard & pairwise ceremony + relay outbox
    assert!(EnumeratedIdentity::pairwise("did:qi:x", "ctx", vec![10_000]).noisy_or_bps().is_err());
    let bps = store.record_pairwise_connection(PairwiseConnectionRecord {
        connection_id: "conn-1".into(),
        target_did: "did:qi:leo".into(),
        enumerated_identity: EnumeratedIdentity::pairwise("did:qi:pair-alice-leo", "family", vec![8_000, 8_000]),
        ceremony: ConnectionCeremonyKind::ClaimedPriorConnection {
            claimed_context: "household".into(),
            corroborating_digest_hex: "deadbeef".into(),
            verified_against_sanctuary: true,
        },
        relay: StoreAndForwardRelay::PocketCosignerMobile,
        active: true,
    }).unwrap();
    assert!(bps > 9_000 && bps < 10_000);
    store.enqueue_relay_envelope(QueuedRelayEnvelope {
        envelope_id: "env-1".into(),
        recipient_did: "did:qi:leo".into(),
        relay: StoreAndForwardRelay::PocketCosignerMobile,
        payload_digest_hex: "abc".into(),
        delivered: false,
    });
    assert_eq!(store.drain_relay_outbox("did:qi:leo"), 1);

    // Gate now passes for non-scratch asset creation
    assert!(store.evaluate_asset_creation_readiness(Some("conn-1"), false).unwrap().permitted);

    // Differentiated persistence on exit
    store.register_shared_holding(SharedHoldingRecord { holding_id: "h-key".into(), relation_id: "conn-1".into(), label: "House Key".into(), persistence_class: ExitPersistenceClass::RelationGatedCapability, anchored_to_third_party_did: None, attached_rule_iri: None, active: true, preserved_on_exit: false }).unwrap();
    store.register_shared_holding(SharedHoldingRecord { holding_id: "h-ward".into(), relation_id: "conn-1".into(), label: "Child Support".into(), persistence_class: ExitPersistenceClass::ThirdPartyAnchoredObligation, anchored_to_third_party_did: Some("did:qi:leo".into()), attached_rule_iri: None, active: true, preserved_on_exit: true }).unwrap();
    store.register_shared_holding(SharedHoldingRecord { holding_id: "h-mem".into(), relation_id: "conn-1".into(), label: "Memories".into(), persistence_class: ExitPersistenceClass::CoOwnedRecord, anchored_to_third_party_did: None, attached_rule_iri: None, active: true, preserved_on_exit: true }).unwrap();
    store.register_shared_holding(SharedHoldingRecord { holding_id: "h-rule".into(), relation_id: "conn-1".into(), label: "No-Publish".into(), persistence_class: ExitPersistenceClass::ArtifactAttachedRule, anchored_to_third_party_did: None, attached_rule_iri: Some("spc:NoPublish".into()), active: true, preserved_on_exit: true }).unwrap();

    let exit = store.terminate_relation("conn-1").unwrap();
    assert_eq!(exit.revoked_capabilities, 1);
    assert_eq!(exit.preserved_third_party_obligations, 1);
    assert_eq!(exit.preserved_co_owned_records, 1);
    assert_eq!(exit.preserved_artifact_rules, 1);

    // Deterministic .q42 NQuin48 + Q42LEX round-trip (plus UTF-8 lexicon verification)
    store.add_custom_category("家族").unwrap();
    let b1 = store.to_q42_bytes().unwrap();
    let b2 = store.to_q42_bytes().unwrap();
    assert_eq!(b1, b2, ".q42 serialization must be byte-deterministic");
    let vol = Q42RangeVolume::open(OpfsSliceRangeSource::new(b1.as_slice())).unwrap();
    let mut lex_buf = vec![0u8; vol.header().lex_length as usize];
    vol.read_lexicon_into(&mut lex_buf).unwrap();
    let lex_view = Q42LexMmap::from_bytes(&lex_buf).unwrap();
    assert_eq!(lex_view.lookup_owned(qualia_core_db::q_hash("家族")).as_deref(), Some("家族"));

    let restored = UserOrganisedDirectoryStore::from_q42_bytes(&b1).unwrap();
    assert_eq!(restored, store);
}

#[test]
fn v19_four_way_eis_identity_firewall_enforces_all_invariants() {
    let valid_eis = EnumeratedIdentity {
        pairwise_did: "did:qi:z6MkValidEisPairwise".into(),
        context_label: "household-sanctuary".into(),
        signal_weights_bps: vec![7_000, 6_500],
        identity_layer: IdentityLayerKind::EnumeratedIdentityState,
        identifier_instruments: vec![
            IdentifierInstrumentRef {
                instrument_id: "did:qi:z6MkKeyEd25519".into(),
                crypto_scheme: "Ed25519".into(),
                attested: true,
                relation_predicate: "qrel:identifiesViaInstrument".into(),
            },
            IdentifierInstrumentRef {
                instrument_id: "did:qi:z6MkKeyMlDsa87".into(),
                crypto_scheme: "ML-DSA-87".into(),
                attested: true,
                relation_predicate: "https://ns.civics.au/qualiadb/relations#identifiesViaInstrument".into(),
            },
        ],
        entity_centric_datasets: vec!["sanctuary://vault/family-records.q42".into()],
        stewarded_by_fiduciary: Some("did:qi:z6MkWebizenFiduciary".into()),
        commercial_platform_owner: None,
        asserts_owl_same_as_person: false,
    };

    let bps = valid_eis.validate_eis_firewall().expect("valid 4-way EIS must pass");
    assert!(bps > 8_500 && bps < 10_000);
    assert_eq!(
        IdentityLayerKind::EnumeratedIdentityState.rdf_class_iri(),
        "https://ns.civics.au/qualiadb/core#EnumeratedIdentityState"
    );

    // Backward-compatible serde deserialization of legacy JSON without new EIS fields.
    let legacy_json = r#"{"pairwise_did":"did:qi:legacy","context_label":"home","signal_weights_bps":[5000]}"#;
    let legacy: EnumeratedIdentity = serde_json::from_str(legacy_json).expect("legacy JSON deserializes");
    assert_eq!(legacy.identity_layer, IdentityLayerKind::EnumeratedIdentityState);
    assert_eq!(legacy.noisy_or_bps().unwrap(), 5_000);
    assert!(legacy.validate_eis_firewall().is_err(), "legacy stub lacks fiduciary/datasets/2 instruments");

    // Negative: < 2 distinct crypto instruments
    let mut one_id = valid_eis.clone();
    one_id.identifier_instruments.truncate(1);
    assert!(one_id.validate_eis_firewall().is_err());

    // Negative: missing entity-centric dataset
    let mut no_ds = valid_eis.clone();
    no_ds.entity_centric_datasets.clear();
    assert!(no_ds.validate_eis_firewall().is_err());

    // Negative: missing Webizen InformaticsFiduciary
    let mut no_fid = valid_eis.clone();
    no_fid.stewarded_by_fiduciary = None;
    assert!(no_fid.validate_eis_firewall().is_err());

    // Negative: commercialPlatformOwner asserted
    let mut commercial = valid_eis.clone();
    commercial.commercial_platform_owner = Some("https://platform.example/owner".into());
    assert!(commercial.validate_eis_firewall().is_err());

    // Negative: owl:sameAs person capture flag or instrument relation
    let mut same_as_flag = valid_eis.clone();
    same_as_flag.asserts_owl_same_as_person = true;
    assert!(same_as_flag.validate_eis_firewall().is_err());

    let mut same_as_rel = valid_eis.clone();
    same_as_rel.identifier_instruments[0].relation_predicate = "owl:sameAs".into();
    assert!(same_as_rel.validate_eis_firewall().is_err());

    // Negative: KD-20 certainty collapse (>= 10_000 bps)
    let mut collapse = valid_eis.clone();
    collapse.signal_weights_bps.push(10_000);
    assert!(collapse.validate_eis_firewall().is_err());
}
