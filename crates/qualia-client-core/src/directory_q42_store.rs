//! Three-layer user-organised `.q42` Relational Directory Store (`WP-NP-04`)
//! and Turn 1D `DirectoryAssetReadinessGate`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use std::collections::HashMap;
use std::path::Path;

use qualia_core_db::q42_lex::Q42LexMmap;
use qualia_core_db::q42_volume::{
    decode_payload_catalogue_with_bodies, OpfsSliceRangeSource, Q42RangeQueryCursor,
    Q42RangeQueryPattern, Q42RangeQueryPlan, Q42RangeVolume, UnifiedVolumeBuilder,
    MAX_COMPRESSED_SUPERBLOCK_SIZE, SUPERBLOCK_SIZE,
};
use qualia_core_db::{q_hash, NQuin, QUINS_PER_BLOCK};
use serde::{Deserialize, Serialize};

use super::directory_user_ontology::{
    default_starter_suggestions, ConnectionCeremonyKind, CurationStatus,
    DirectoryAssetReadinessReceipt, DirectorySubjectKind, ExitPersistenceClass,
    GuardianshipBinding, GuardianshipRegimeKind, MountedSemanticInstrument,
    PairwiseConnectionRecord, PersonalOntologyConcept, QueuedRelayEnvelope, RelationExitReceipt,
    SanctuaryPrincipalRecord, SharedHoldingRecord, StarterSuggestion, UserOrganisedEntry,
};
use super::{slugify, DirectoryCategory};

const DIR_SNAPSHOT_KEY: &str = "dir:user-organised-directory:v1";

/// Turn 1D gate ensuring Directory Principal & relation/scope exist prior to asset creation.
pub struct DirectoryAssetReadinessGate;

impl DirectoryAssetReadinessGate {
    /// Evaluates asset creation readiness against `store`.
    pub fn evaluate(
        store: &UserOrganisedDirectoryStore,
        target_scope_id: Option<&str>,
        is_ephemeral_scratch: bool,
    ) -> Result<DirectoryAssetReadinessReceipt, String> {
        store.evaluate_asset_creation_readiness(target_scope_id, is_ephemeral_scratch)
    }
}

/// Three-layer user-organised `.q42` Relational Directory Store (zero AD/LDAP lock-in).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserOrganisedDirectoryStore {
    pub sanctuary_principal: Option<SanctuaryPrincipalRecord>,
    pub starter_suggestions: Vec<StarterSuggestion>,
    pub custom_categories: Vec<DirectoryCategory>,
    pub personal_concepts: Vec<PersonalOntologyConcept>,
    pub instruments: Vec<MountedSemanticInstrument>,
    pub entries: Vec<UserOrganisedEntry>,
    pub guardianships: Vec<GuardianshipBinding>,
    pub holdings: Vec<SharedHoldingRecord>,
    pub connections: Vec<PairwiseConnectionRecord>,
    pub relay_outbox: Vec<QueuedRelayEnvelope>,
    pub updated_at_unix: u64,
}

impl Default for UserOrganisedDirectoryStore {
    fn default() -> Self { Self::new(0) }
}

impl UserOrganisedDirectoryStore {
    /// Creates a new store seeded with mutable `dir:Proposed` starter suggestions.
    pub fn new(updated_at_unix: u64) -> Self {
        Self {
            sanctuary_principal: None, starter_suggestions: default_starter_suggestions(),
            custom_categories: Vec::new(), personal_concepts: Vec::new(), instruments: Vec::new(),
            entries: Vec::new(), guardianships: Vec::new(), holdings: Vec::new(),
            connections: Vec::new(), relay_outbox: Vec::new(), updated_at_unix,
        }
    }

    pub fn set_sanctuary_principal(&mut self, principal_did: impl Into<String>, display_name: impl Into<String>, is_natural_person: bool, active: bool) {
        let attested = self.sanctuary_principal.as_ref().is_some_and(|p| p.personal_stewardship_scope_attested);
        self.sanctuary_principal = Some(SanctuaryPrincipalRecord {
            principal_did: principal_did.into(), display_name: display_name.into(),
            is_natural_person, active, personal_stewardship_scope_attested: attested,
        });
    }

    pub fn attest_personal_stewardship_scope(&mut self, attested: bool) -> Result<(), String> {
        let p = self.sanctuary_principal.as_mut().ok_or("Set Sanctuary Principal before attesting stewardship scope")?;
        p.personal_stewardship_scope_attested = attested;
        Ok(())
    }

    pub fn attest_category(&mut self, id: &str) -> Result<(), String> {
        if let Some(s) = self.starter_suggestions.iter_mut().find(|s| s.id == id) {
            s.curation_status = CurationStatus::Attested;
            return Ok(());
        }
        if self.custom_categories.iter().any(|c| c.id == id) { return Ok(()); }
        Err(format!("Category '{id}' not found"))
    }

    pub fn rename_category(&mut self, id: &str, new_label: &str) -> Result<(), String> {
        let trimmed = new_label.trim();
        if trimmed.is_empty() { return Err("Category label cannot be empty".into()); }
        if let Some(s) = self.starter_suggestions.iter_mut().find(|s| s.id == id) {
            s.label = trimmed.to_string();
            if s.curation_status == CurationStatus::Proposed { s.curation_status = CurationStatus::Attested; }
            return Ok(());
        }
        if let Some(c) = self.custom_categories.iter_mut().find(|c| c.id == id) {
            c.label = trimmed.to_string();
            return Ok(());
        }
        Err(format!("Category '{id}' not found"))
    }

    pub fn merge_categories(&mut self, from_id: &str, into_id: &str) -> Result<(), String> {
        if from_id == into_id { return Err("Cannot merge a category into itself".into()); }
        if !self.active_categories().iter().any(|c| c.id == into_id) { return Err(format!("Target category '{into_id}' is not active")); }
        for e in &mut self.entries {
            if e.categories.iter().any(|c| c == from_id) {
                e.categories.retain(|c| c != from_id);
                if !e.categories.iter().any(|c| c == into_id) { e.categories.push(into_id.to_string()); }
            }
        }
        if let Some(s) = self.starter_suggestions.iter_mut().find(|s| s.id == from_id) {
            s.curation_status = CurationStatus::Dismissed;
            s.merged_into = Some(into_id.to_string());
        } else {
            self.custom_categories.retain(|c| c.id != from_id);
        }
        self.attest_category(into_id)
    }

    pub fn dismiss_category(&mut self, id: &str) -> Result<(), String> {
        if let Some(s) = self.starter_suggestions.iter_mut().find(|s| s.id == id) {
            s.curation_status = CurationStatus::Dismissed;
            return Ok(());
        }
        let before = self.custom_categories.len();
        self.custom_categories.retain(|c| c.id != id);
        (self.custom_categories.len() < before).then_some(()).ok_or_else(|| format!("Category '{id}' not found"))
    }

    pub fn dismiss_all_starter_suggestions(&mut self) {
        for s in &mut self.starter_suggestions { s.curation_status = CurationStatus::Dismissed; }
    }

    pub fn add_custom_category(&mut self, label: &str) -> Result<DirectoryCategory, String> {
        let trimmed = label.trim();
        let id = slugify(trimmed);
        if id.is_empty() { return Err("Category label is empty".into()); }
        if self.active_categories().iter().any(|c| c.id == id) { return Err(format!("Category '{trimmed}' already exists")); }
        let cat = DirectoryCategory { id, label: trimmed.to_string(), kind: "personal_ontology".into(), builtin: false };
        self.custom_categories.push(cat.clone());
        Ok(cat)
    }

    /// Returns active (non-dismissed) starter suggestions + custom categories (`builtin: false`).
    pub fn active_categories(&self) -> Vec<DirectoryCategory> {
        let mut out: Vec<DirectoryCategory> = self.starter_suggestions.iter()
            .filter(|s| s.curation_status != CurationStatus::Dismissed)
            .map(|s| DirectoryCategory { id: s.id.clone(), label: s.label.clone(), kind: s.kind.clone(), builtin: false })
            .collect();
        out.extend(self.custom_categories.iter().cloned());
        out
    }

    pub fn collect_instrument(&mut self, mut pack: MountedSemanticInstrument) -> Result<(), String> {
        if pack.instrument_iri.trim().is_empty() { return Err("SemanticInstrument IRI cannot be empty".into()); }
        pack.collected = true;
        pack.active = false;
        self.instruments.retain(|i| i.instrument_iri != pack.instrument_iri);
        self.instruments.push(pack);
        Ok(())
    }

    pub fn activate_instrument(&mut self, instrument_iri: &str) -> Result<(), String> {
        let inst = self.instruments.iter_mut().find(|i| i.instrument_iri == instrument_iri)
            .ok_or_else(|| format!("SemanticInstrument '{instrument_iri}' must be collected before activation"))?;
        if !inst.collected { return Err(format!("SemanticInstrument '{instrument_iri}' is not collected")); }
        inst.active = true;
        Ok(())
    }

    pub fn deactivate_instrument(&mut self, instrument_iri: &str) -> Result<(), String> {
        let inst = self.instruments.iter_mut().find(|i| i.instrument_iri == instrument_iri)
            .ok_or_else(|| format!("SemanticInstrument '{instrument_iri}' not found"))?;
        inst.active = false;
        Ok(())
    }

    pub fn active_instrument_concepts(&self) -> Vec<&str> {
        self.instruments.iter().filter(|i| i.active).flat_map(|i| i.concept_iris.iter().map(String::as_str)).collect()
    }

    pub fn define_personal_concept(&mut self, concept: PersonalOntologyConcept) -> Result<(), String> {
        if concept.concept_iri.trim().is_empty() || concept.labels.values().all(|v| v.trim().is_empty()) {
            return Err("PersonalOntologyConcept requires non-empty IRI and >= 1 UTF-8 label".into());
        }
        if concept.broader_iris.iter().any(|b| b.ends_with("owl#Thing") || b == "owl:Thing") {
            return Err("SHACL Non-Thing Rule: personal ontology concepts never subclass owl:Thing".into());
        }
        self.personal_concepts.retain(|c| c.concept_iri != concept.concept_iri);
        self.personal_concepts.push(concept);
        Ok(())
    }

    pub fn upsert_entry(&mut self, entry: UserOrganisedEntry) -> Result<(), String> {
        entry.subject_kind.validate(&entry.did)?;
        if let Some(ref ei) = entry.enumerated_identity { let _ = ei.noisy_or_bps()?; }
        self.entries.retain(|e| e.did != entry.did);
        self.entries.push(entry);
        Ok(())
    }

    pub fn attach_guardianship(&mut self, binding: GuardianshipBinding) -> Result<(), String> {
        if binding.relation_id.trim().is_empty() || binding.authority_basis.trim().is_empty()
            || binding.guardian_dids.is_empty() || binding.quorum_threshold == 0
            || usize::from(binding.quorum_threshold) > binding.guardian_dids.len()
        {
            return Err("Invalid GuardianshipRelation parameters or quorum".into());
        }
        let subj = self.entries.iter().find(|e| e.did == binding.subject_did).map(|s| &s.subject_kind);
        match binding.regime {
            GuardianshipRegimeKind::HumanSupportedAgency => if !matches!(subj, Some(DirectorySubjectKind::NaturalPerson)) {
                return Err("SHACL HumanSupportedAgencyShape: subject MUST be a NaturalPerson".into());
            },
            GuardianshipRegimeKind::CollectiveFiduciaryStewardship => {
                let any_human = binding.guardian_dids.iter().any(|gd| matches!(self.entries.iter().find(|e| &e.did == gd).map(|e| &e.subject_kind), Some(DirectorySubjectKind::NaturalPerson)));
                let any_non_human = binding.guardian_dids.iter().any(|gd| self.entries.iter().find(|e| &e.did == gd).is_some_and(|e| !matches!(e.subject_kind, DirectorySubjectKind::NaturalPerson)));
                if !any_human || any_non_human { return Err("SHACL CollectiveFiduciaryShape: guardian MUST be a NaturalPerson".into()); }
            }
            GuardianshipRegimeKind::InstrumentalApparatus => if !matches!(subj, Some(DirectorySubjectKind::SoftwareAgentInstrument { .. } | DirectorySubjectKind::PairedDeviceOrApparatus { .. })) {
                return Err("SHACL InstrumentalApparatusShape: invalid apparatus/agent subject".into());
            },
            GuardianshipRegimeKind::EcologicalAndCulturalCustodianship => if !matches!(subj, Some(DirectorySubjectKind::PlaceOrEcosystem { .. } | DirectorySubjectKind::ExpressiveWorkOrAgreement { .. })) {
                return Err("SHACL EcologicalAndCulturalCustodianshipShape: invalid ecological/cultural subject".into());
            },
        }
        self.guardianships.retain(|g| g.relation_id != binding.relation_id);
        self.guardianships.push(binding);
        Ok(())
    }

    pub fn register_shared_holding(&mut self, holding: SharedHoldingRecord) -> Result<(), String> {
        if holding.persistence_class == ExitPersistenceClass::ThirdPartyAnchoredObligation && holding.anchored_to_third_party_did.as_deref().unwrap_or("").trim().is_empty() {
            return Err("spc:ThirdPartyObligationShape requires anchored_to_third_party_did".into());
        }
        if holding.persistence_class == ExitPersistenceClass::ArtifactAttachedRule && holding.attached_rule_iri.as_deref().unwrap_or("").trim().is_empty() {
            return Err("spc:StickyProhibitionShape requires attached_rule_iri".into());
        }
        self.holdings.retain(|h| h.holding_id != holding.holding_id);
        self.holdings.push(holding);
        Ok(())
    }

    pub fn terminate_relation(&mut self, relation_id: &str) -> Result<RelationExitReceipt, String> {
        let mut found = false;
        if let Some(g) = self.guardianships.iter_mut().find(|g| g.relation_id == relation_id) { g.active = false; found = true; }
        if let Some(c) = self.connections.iter_mut().find(|c| c.connection_id == relation_id) { c.active = false; found = true; }
        if !found { return Err(format!("Relation '{relation_id}' not found")); }
        let mut receipt = RelationExitReceipt { relation_id: relation_id.into(), revoked_capabilities: 0, preserved_third_party_obligations: 0, preserved_co_owned_records: 0, preserved_artifact_rules: 0 };
        for h in self.holdings.iter_mut().filter(|h| h.relation_id == relation_id) {
            let preserve = h.persistence_class != ExitPersistenceClass::RelationGatedCapability;
            h.active = preserve;
            h.preserved_on_exit = preserve;
            match h.persistence_class {
                ExitPersistenceClass::RelationGatedCapability => receipt.revoked_capabilities += 1,
                ExitPersistenceClass::ThirdPartyAnchoredObligation => receipt.preserved_third_party_obligations += 1,
                ExitPersistenceClass::CoOwnedRecord => receipt.preserved_co_owned_records += 1,
                ExitPersistenceClass::ArtifactAttachedRule => receipt.preserved_artifact_rules += 1,
            }
        }
        Ok(receipt)
    }

    pub fn record_pairwise_connection(&mut self, conn: PairwiseConnectionRecord) -> Result<u32, String> {
        let bps = conn.enumerated_identity.noisy_or_bps()?;
        if let ConnectionCeremonyKind::ClaimedPriorConnection { verified_against_sanctuary: false, .. } = &conn.ceremony {
            return Err("ClaimedPriorConnection requires Sanctuary corroboration".into());
        }
        self.connections.retain(|c| c.connection_id != conn.connection_id);
        self.connections.push(conn);
        Ok(bps)
    }

    pub fn enqueue_relay_envelope(&mut self, env: QueuedRelayEnvelope) { self.relay_outbox.push(env); }

    pub fn drain_relay_outbox(&mut self, recipient_did: &str) -> usize {
        self.relay_outbox.iter_mut().filter(|e| !e.delivered && e.recipient_did == recipient_did).map(|e| { e.delivered = true; }).count()
    }

    /// Evaluates Turn 1D readiness before non-scratch user asset creation.
    pub fn evaluate_asset_creation_readiness(&self, target_scope_id: Option<&str>, is_ephemeral_scratch: bool) -> Result<DirectoryAssetReadinessReceipt, String> {
        let active_relation_count = self.connections.iter().filter(|c| c.active).count() + self.guardianships.iter().filter(|g| g.active).count();
        let active_scope_count = self.entries.iter().filter(|e| e.active && matches!(e.subject_kind, DirectorySubjectKind::ProjectOrCivicsTopic { .. })).count();
        if is_ephemeral_scratch {
            return Ok(DirectoryAssetReadinessReceipt {
                permitted: true, ephemeral_scratch: true, principal_did: self.sanctuary_principal.as_ref().map(|p| p.principal_did.clone()),
                resolved_scope_id: target_scope_id.map(str::to_string), active_relation_count, active_scope_count,
                message: "Ephemeral scratch asset permitted without Directory onboarding".into(), receipt_quin_hash: q_hash("dir:readiness:ephemeral_scratch"),
            });
        }
        let principal = self.sanctuary_principal.as_ref().filter(|p| p.active && p.is_natural_person)
            .ok_or("Directory onboarding required (Turn 1D): establish an active NaturalPerson Sanctuary Principal before creating non-scratch assets.")?;
        if active_relation_count == 0 && active_scope_count == 0 && !principal.personal_stewardship_scope_attested {
            return Err("Directory onboarding required (Turn 1D): establish at least one active Directory relation, project/topic scope, or personal sanctuary stewardship scope.".into());
        }
        if let Some(scope_id) = target_scope_id {
            let scope_ok = self.connections.iter().any(|c| c.active && (c.connection_id == scope_id || c.target_did == scope_id))
                || self.guardianships.iter().any(|g| g.active && (g.relation_id == scope_id || g.subject_did == scope_id))
                || self.entries.iter().any(|e| e.active && e.did == scope_id)
                || (principal.personal_stewardship_scope_attested && scope_id == principal.principal_did);
            if !scope_ok {
                return Err(format!("Directory gate blocked: target scope '{scope_id}' is not an active Directory relation, project/topic, or personal stewardship scope."));
            }
        }
        let seed = format!("dir:readiness:{}:{}", principal.principal_did, target_scope_id.unwrap_or("sanctuary"));
        Ok(DirectoryAssetReadinessReceipt {
            permitted: true, ephemeral_scratch: false, principal_did: Some(principal.principal_did.clone()),
            resolved_scope_id: target_scope_id.map(str::to_string), active_relation_count, active_scope_count,
            message: "Directory readiness verified for asset creation".into(), receipt_quin_hash: q_hash(&seed),
        })
    }

    pub fn compile_to_quins_and_lex(&self) -> (Vec<NQuin>, HashMap<u64, String>) {
        let (mut quins, mut lex) = (Vec::new(), HashMap::new());
        let ctx = "https://ns.webcivics.net/directory/sanctuary";
        lex.insert(q_hash(ctx), ctx.to_string());
        let mut add = |s: &str, p: &str, o: &str| {
            let (sh, ph, oh, ch) = (q_hash(s), q_hash(p), q_hash(o), q_hash(ctx));
            lex.insert(sh, s.to_string()); lex.insert(ph, p.to_string()); lex.insert(oh, o.to_string());
            let mut q = NQuin { subject: sh, predicate: ph, object: oh, context: ch, metadata: 0, parity: 0 };
            q.set_sensitivity_tier(NQuin::SENSITIVITY_TIER_FIDUCIARY);
            q.recalculate_parity();
            quins.push(q);
        };
        if let Some(ref p) = self.sanctuary_principal {
            add("dir:Sanctuary", "dir:heldBy", &p.principal_did);
            add(&p.principal_did, "rdf:type", "https://ns.webcivics.net/values/NaturalPerson");
        }
        for s in &self.starter_suggestions {
            let st = match s.curation_status { CurationStatus::Proposed => "dir:Proposed", CurationStatus::Attested => "dir:Attested", CurationStatus::Dismissed => "dir:Dismissed" };
            add(&s.id, "dir:curationStatus", st); add(&s.id, "skos:prefLabel", &s.label);
        }
        for c in &self.custom_categories { add(&c.id, "dir:curationStatus", "dir:Attested"); add(&c.id, "skos:prefLabel", &c.label); }
        for p in &self.personal_concepts {
            add(&p.concept_iri, "rdf:type", "skos:Concept");
            for l in p.labels.values() { add(&p.concept_iri, "skos:prefLabel", l); }
        }
        for inst in &self.instruments {
            add("dir:Sanctuary", "dir:mountedInstrument", &inst.instrument_iri);
            add(&inst.instrument_iri, "si:active", if inst.active { "true" } else { "false" });
        }
        for e in &self.entries { add(&e.did, "rdf:type", e.subject_kind.rdf_class_iri()); add(&e.did, "rdfs:label", &e.display_name); }
        for g in &self.guardianships { add(&g.relation_id, "rdf:type", g.regime.rdf_class_iri()); add(&g.relation_id, "grd:subject", &g.subject_did); }
        for h in &self.holdings { add(&h.holding_id, "spc:persistenceClass", h.persistence_class.rdf_class_iri()); }
        (quins, lex)
    }

    pub fn to_q42_bytes(&self) -> Result<Vec<u8>, String> {
        let (mut quins, lex) = self.compile_to_quins_and_lex();
        if quins.is_empty() { return Err("Cannot serialize empty directory store to .q42".into()); }
        quins.sort_unstable_by_key(|q| q.object);
        let snap = serde_json::to_string(self).map_err(|e| e.to_string())?;
        let mut builder = UnifiedVolumeBuilder::with_lex_map(&lex).map_err(|e| e.to_string())?
            .with_sanctuary().with_fixed_timestamp_ms(self.updated_at_unix.saturating_mul(1000));
        builder.add_payload_catalogue_utf8(DIR_SNAPSHOT_KEY, "application/json", None, "directory_state", &snap).map_err(|e| e.to_string())?;
        for (seq, chunk) in quins.chunks(QUINS_PER_BLOCK).enumerate() { builder.push_block(seq as u64, chunk).map_err(|e| e.to_string())?; }
        Ok(builder.finish_to_bytes())
    }

    pub fn from_q42_bytes(bytes: &[u8]) -> Result<Self, String> {
        let vol = Q42RangeVolume::open(OpfsSliceRangeSource::new(bytes)).map_err(|e| e.to_string())?;
        let mut lex_buf = vec![0u8; usize::try_from(vol.header().lex_length).map_err(|_| "lex overflow")?];
        vol.read_lexicon_into(&mut lex_buf).map_err(|e| e.to_string())?;
        let _lex_view = Q42LexMmap::from_bytes(&lex_buf).map_err(|e| e.to_string())?;
        let (mut comp, mut dec, mut qbuf) = (vec![0u8; MAX_COMPRESSED_SUPERBLOCK_SIZE], vec![0u8; SUPERBLOCK_SIZE], [NQuin::default(); 128]);
        let (mut cursor, plan) = (Q42RangeQueryCursor::default(), Q42RangeQueryPlan::for_pattern(Q42RangeQueryPattern::default()));
        loop {
            let page = vol.execute_query_page_into(plan, cursor, &mut comp, &mut dec, &mut qbuf).map_err(|e| e.to_string())?;
            if qbuf[..page.returned].iter().any(|q| !q.verify_ecc_parity()) { return Err("Q42 NQuin48 ECC parity verification failed".into()); }
            match page.next_cursor { Some(next) => cursor = next, None => break }
        }
        let (off, len) = vol.header().payload_catalogue_range().ok_or("Missing PCAT section in .q42 directory")?;
        let blobs = decode_payload_catalogue_with_bodies(bytes.get(off as usize..off as usize + len as usize).ok_or("PCAT out of bounds")?).map_err(|e| e.to_string())?;
        let snap = blobs.iter().find(|b| b.entry.payload_key == DIR_SNAPSHOT_KEY).ok_or("Missing directory snapshot in PCAT")?;
        serde_json::from_str(&snap.utf8_body).map_err(|e| e.to_string())
    }

    pub fn save_q42(&self, path: &Path) -> Result<(), String> {
        let bytes = self.to_q42_bytes()?;
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    }

    pub fn load_q42(path: &Path) -> Result<Self, String> {
        Self::from_q42_bytes(&std::fs::read(path).map_err(|e| e.to_string())?)
    }
}
