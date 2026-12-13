//! Binary `.q42` (`Q42RangeVolume` + `Q42LexMmap` 48-byte `NQuin`) compiler & verifier for
//! Webizen AI Synth Story Bibles, Causal Concept DAGs (`BifurcationContext16` Branch A/B + QUDT),
//! and `StoryMaster.hmc` companion semantic graphs.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::collections::HashMap;
use std::io;

use crate::q42_volume::{UnifiedVolumeBuilder, WasmSliceQ42Reader};
use crate::{NQuin, QUINS_PER_BLOCK, q_hash};

use super::types::{EpistemicTrack, FLICKS_PER_SECOND, StoryLicenseRegime};

const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const STORY_NS: &str = "https://qualiadb.org/ontology/synth-story-bible#";
const QUDT_UNIT_PRED: &str = "http://qudt.org/schema/qudt/unit";
const STORY_DEFAULT_GRAPH: &str = "urn:qualia:story:graph:canonical";
pub const STORY_BRANCH_A_GRAPH: &str = "urn:qualia:story:branch:A";
pub const STORY_BRANCH_B_GRAPH: &str = "urn:qualia:story:branch:B";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConceptDagCompilerNode {
    pub concept_iri: String,
    pub parent_iris: Vec<String>,
    pub citation_iri: Option<String>,
    pub qudt_unit_iri: Option<String>,
    pub branch_graph_iri: Option<String>,
    pub license: StoryLicenseRegime,
    pub track: EpistemicTrack,
    pub mandatory_core_causal: bool,
    pub sanctuary_tainted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoryBibleCharacterEntry {
    pub character_iri: String,
    pub depicts_living_natural_person: bool,
    pub consent_grant_iri: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoryBibleStyleEntry {
    pub style_iri: String,
    pub emf_profile_iri: String,
    pub key_illuminant_kelvin: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoryBibleLocationEntry {
    pub location_iri: String,
    pub crs_iri: String,
    pub aqua_profile_iri: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoryBibleShotEntry {
    pub shot_iri: String,
    pub character_iri: String,
    pub style_iri: String,
    pub location_iri: Option<String>,
    pub start_flick: u64,
    pub duration_flicks: u64,
    pub concept_iris: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoryBibleVolumeSpec {
    pub project_iri: String,
    pub sanctuary_restricted: bool,
    pub concepts: Vec<ConceptDagCompilerNode>,
    pub characters: Vec<StoryBibleCharacterEntry>,
    pub styles: Vec<StoryBibleStyleEntry>,
    pub locations: Vec<StoryBibleLocationEntry>,
    pub shots: Vec<StoryBibleShotEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoryQ42VolumeReceipt {
    pub byte_len: usize,
    pub lexicon_terms: usize,
    pub quin_count: usize,
    pub is_unified_volume: bool,
    pub sanctuary_flagged: bool,
}

struct StoryQuinAccumulator {
    terms: HashMap<u64, String>,
    quins: Vec<NQuin>,
}

impl StoryQuinAccumulator {
    fn new() -> Self {
        Self {
            terms: HashMap::new(),
            quins: Vec::new(),
        }
    }

    fn bind_iri(&mut self, iri: &str) -> io::Result<u64> {
        if !crate::bundle::semantic_model::valid_iri(iri) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Story Q42 requires valid absolute IRI, got: {iri}"),
            ));
        }
        let h = q_hash(iri);
        if h == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "zero q_hash for IRI",
            ));
        }
        if let Some(existing) = self.terms.get(&h) {
            if existing != iri {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("q_hash collision between {existing} and {iri}"),
                ));
            }
        } else {
            self.terms.insert(h, iri.to_owned());
        }
        Ok(h)
    }

    fn assert_iri_fact(
        &mut self,
        subject: &str,
        predicate: &str,
        object: &str,
        graph: &str,
        metadata: u64,
    ) -> io::Result<()> {
        let s = self.bind_iri(subject)?;
        let p = self.bind_iri(predicate)?;
        let o = self.bind_iri(object)?;
        let c = self.bind_iri(graph)?;
        let parity = NQuin::calculate_parity(s, p, o, c, metadata);
        self.quins.push(NQuin {
            subject: s,
            predicate: p,
            object: o,
            context: c,
            metadata,
            parity,
        });
        Ok(())
    }

    fn seal(mut self, sanctuary: bool) -> io::Result<(Vec<u8>, StoryQ42VolumeReceipt)> {
        if self.quins.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot seal empty Story Q42 volume",
            ));
        }
        let key_fn = |q: &NQuin| {
            (
                q.object,
                q.subject,
                q.predicate,
                q.context,
                q.metadata,
                q.parity,
            )
        };
        self.quins.sort_unstable_by_key(key_fn);
        self.quins.dedup_by_key(|q| key_fn(q));
        let lexicon_terms = self.terms.len();
        let quin_count = self.quins.len();

        let mut builder = UnifiedVolumeBuilder::with_lex_map(&self.terms)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?
            .with_fixed_timestamp_ms(0);
        if sanctuary {
            builder = builder.with_sanctuary();
        }
        for (block_idx, chunk) in self.quins.chunks(QUINS_PER_BLOCK).enumerate() {
            builder.push_block(block_idx as u64, chunk)?;
        }
        let bytes = builder.finish_to_bytes();
        let receipt = verify_story_q42_volume(&bytes, Some((lexicon_terms, quin_count)))?;
        Ok((bytes, receipt))
    }
}

const fn track_class_iri(track: EpistemicTrack) -> &'static str {
    match track {
        EpistemicTrack::Empirical => {
            "https://qualiadb.org/ontology/synth-story-bible#EmpiricalClaim"
        }
        EpistemicTrack::Allegorical => {
            "https://qualiadb.org/ontology/synth-story-bible#AllegoricalClaim"
        }
        EpistemicTrack::CulturalTradition => {
            "https://qualiadb.org/ontology/synth-story-bible#CulturalTraditionClaim"
        }
        EpistemicTrack::Fictional => {
            "https://qualiadb.org/ontology/synth-story-bible#FictionalClaim"
        }
        EpistemicTrack::Promotional => {
            "https://qualiadb.org/ontology/synth-story-bible#PromotionalClaim"
        }
    }
}

const fn license_iri(license: StoryLicenseRegime) -> &'static str {
    match license {
        StoryLicenseRegime::QualiaAuthorMoralRightsCcByNcNd4 => {
            "urn:qualia:license:CC-BY-NC-ND-4.0"
        }
        StoryLicenseRegime::PermissiveCommonsPaydown1 => "urn:qualia:license:PC-PAYDOWN-1.0",
        StoryLicenseRegime::UpstreamPermissiveOpen => "urn:qualia:license:UPSTREAM-PERMISSIVE",
        StoryLicenseRegime::UnattributedOrUnknown => "urn:qualia:license:UNATTRIBUTED",
        StoryLicenseRegime::IncompatibleCopyleftContamination => {
            "urn:qualia:license:COPYLEFT-REJECTED"
        }
    }
}

/// Compile a standalone `sources/concept_dag.q42` unified binary `.q42` volume.
pub fn compile_concept_dag_to_q42_volume(
    project_iri: &str,
    concepts: &[ConceptDagCompilerNode],
    sanctuary_restricted: bool,
) -> io::Result<(Vec<u8>, StoryQ42VolumeReceipt)> {
    let mut acc = StoryQuinAccumulator::new();
    let pred_concept = format!("{STORY_NS}hasConceptNode");
    let pred_parent = format!("{STORY_NS}derivedFromConcept");
    let pred_cite = format!("{STORY_NS}primaryCitation");
    let pred_lic = format!("{STORY_NS}licenseRegime");
    let pred_taint = format!("{STORY_NS}sanctuarySphere");

    acc.assert_iri_fact(
        project_iri,
        RDF_TYPE,
        &format!("{STORY_NS}StoryProject"),
        STORY_DEFAULT_GRAPH,
        FLICKS_PER_SECOND,
    )?;

    let mut any_taint = sanctuary_restricted;
    for node in concepts {
        let graph = node
            .branch_graph_iri
            .as_deref()
            .unwrap_or(STORY_DEFAULT_GRAPH);
        acc.assert_iri_fact(
            &node.concept_iri,
            RDF_TYPE,
            track_class_iri(node.track),
            graph,
            0,
        )?;
        acc.assert_iri_fact(project_iri, &pred_concept, &node.concept_iri, graph, 0)?;
        acc.assert_iri_fact(
            &node.concept_iri,
            &pred_lic,
            license_iri(node.license),
            graph,
            u64::from(node.mandatory_core_causal),
        )?;
        for p in &node.parent_iris {
            acc.assert_iri_fact(&node.concept_iri, &pred_parent, p, graph, 0)?;
        }
        if let Some(cite) = &node.citation_iri {
            acc.assert_iri_fact(&node.concept_iri, &pred_cite, cite, graph, 0)?;
        }
        if let Some(unit) = &node.qudt_unit_iri {
            acc.assert_iri_fact(&node.concept_iri, QUDT_UNIT_PRED, unit, graph, 1)?;
        }
        if node.sanctuary_tainted {
            any_taint = true;
            acc.assert_iri_fact(
                &node.concept_iri,
                &pred_taint,
                "urn:qualia:sphere:Selfhood",
                graph,
                1,
            )?;
        }
    }

    acc.seal(any_taint)
}

/// Compile a full `bible/story_bible.q42` unified binary `.q42` volume compatible with
/// `SemanticModelBuilder::merge_q42` and `StoryMaster.hmc` (`QBDL` v1).
pub fn compile_story_bible_to_q42_volume(
    spec: &StoryBibleVolumeSpec,
) -> io::Result<(Vec<u8>, StoryQ42VolumeReceipt)> {
    let mut acc = StoryQuinAccumulator::new();
    acc.assert_iri_fact(
        &spec.project_iri,
        RDF_TYPE,
        &format!("{STORY_NS}StoryProject"),
        STORY_DEFAULT_GRAPH,
        FLICKS_PER_SECOND,
    )?;

    let pred_concept = format!("{STORY_NS}hasConceptNode");
    let pred_char = format!("{STORY_NS}hasCharacter");
    let pred_consent = format!("{STORY_NS}voiceLikenessConsentGrant");
    let pred_style = format!("{STORY_NS}hasStyleBible");
    let pred_emf = format!("{STORY_NS}emfOpticalProfile");
    let pred_loc = format!("{STORY_NS}hasLocationChronotope");
    let pred_crs = format!("{STORY_NS}geodeticCrs");
    let pred_aqua = format!("{STORY_NS}aquaBioOpticalProfile");
    let pred_shot = format!("{STORY_NS}hasShot");
    let pred_shot_char = format!("{STORY_NS}featuresCharacter");
    let pred_shot_style = format!("{STORY_NS}usesStyleBible");
    let pred_shot_loc = format!("{STORY_NS}setAtLocation");
    let pred_shot_concept = format!("{STORY_NS}groundsConcept");

    let mut any_taint = spec.sanctuary_restricted;
    for node in &spec.concepts {
        let graph = node
            .branch_graph_iri
            .as_deref()
            .unwrap_or(STORY_DEFAULT_GRAPH);
        acc.assert_iri_fact(
            &node.concept_iri,
            RDF_TYPE,
            track_class_iri(node.track),
            graph,
            0,
        )?;
        acc.assert_iri_fact(
            &spec.project_iri,
            &pred_concept,
            &node.concept_iri,
            graph,
            0,
        )?;
        if let Some(cite) = &node.citation_iri {
            acc.assert_iri_fact(
                &node.concept_iri,
                &format!("{STORY_NS}primaryCitation"),
                cite,
                graph,
                0,
            )?;
        }
        if let Some(unit) = &node.qudt_unit_iri {
            acc.assert_iri_fact(&node.concept_iri, QUDT_UNIT_PRED, unit, graph, 1)?;
        }
        if node.sanctuary_tainted {
            any_taint = true;
        }
    }

    for ch in &spec.characters {
        let class_iri = if ch.depicts_living_natural_person {
            "https://qualiadb.org/ontology/human-rights#NaturalPerson"
        } else {
            "https://qualiadb.org/ontology/synth-story-bible#FictionalCharacter"
        };
        acc.assert_iri_fact(
            &ch.character_iri,
            RDF_TYPE,
            class_iri,
            STORY_DEFAULT_GRAPH,
            0,
        )?;
        acc.assert_iri_fact(
            &spec.project_iri,
            &pred_char,
            &ch.character_iri,
            STORY_DEFAULT_GRAPH,
            0,
        )?;
        if let Some(consent_iri) = &ch.consent_grant_iri {
            acc.assert_iri_fact(
                &ch.character_iri,
                &pred_consent,
                consent_iri,
                STORY_DEFAULT_GRAPH,
                0,
            )?;
        }
    }

    for st in &spec.styles {
        let k = u64::from(st.key_illuminant_kelvin);
        acc.assert_iri_fact(
            &st.style_iri,
            RDF_TYPE,
            &format!("{STORY_NS}EmfStyleBible"),
            STORY_DEFAULT_GRAPH,
            k,
        )?;
        acc.assert_iri_fact(
            &spec.project_iri,
            &pred_style,
            &st.style_iri,
            STORY_DEFAULT_GRAPH,
            0,
        )?;
        acc.assert_iri_fact(
            &st.style_iri,
            &pred_emf,
            &st.emf_profile_iri,
            STORY_DEFAULT_GRAPH,
            k,
        )?;
    }

    for loc in &spec.locations {
        acc.assert_iri_fact(
            &loc.location_iri,
            RDF_TYPE,
            &format!("{STORY_NS}LocationChronotope"),
            STORY_DEFAULT_GRAPH,
            0,
        )?;
        acc.assert_iri_fact(
            &spec.project_iri,
            &pred_loc,
            &loc.location_iri,
            STORY_DEFAULT_GRAPH,
            0,
        )?;
        acc.assert_iri_fact(
            &loc.location_iri,
            &pred_crs,
            &loc.crs_iri,
            STORY_DEFAULT_GRAPH,
            0,
        )?;
        if let Some(aqua) = &loc.aqua_profile_iri {
            acc.assert_iri_fact(&loc.location_iri, &pred_aqua, aqua, STORY_DEFAULT_GRAPH, 0)?;
        }
    }

    for shot in &spec.shots {
        acc.assert_iri_fact(
            &shot.shot_iri,
            RDF_TYPE,
            &format!("{STORY_NS}TimelineShot"),
            STORY_DEFAULT_GRAPH,
            shot.start_flick,
        )?;
        acc.assert_iri_fact(
            &spec.project_iri,
            &pred_shot,
            &shot.shot_iri,
            STORY_DEFAULT_GRAPH,
            shot.duration_flicks,
        )?;
        acc.assert_iri_fact(
            &shot.shot_iri,
            &pred_shot_char,
            &shot.character_iri,
            STORY_DEFAULT_GRAPH,
            0,
        )?;
        acc.assert_iri_fact(
            &shot.shot_iri,
            &pred_shot_style,
            &shot.style_iri,
            STORY_DEFAULT_GRAPH,
            0,
        )?;
        if let Some(loc_iri) = &shot.location_iri {
            acc.assert_iri_fact(
                &shot.shot_iri,
                &pred_shot_loc,
                loc_iri,
                STORY_DEFAULT_GRAPH,
                0,
            )?;
        }
        for c_iri in &shot.concept_iris {
            acc.assert_iri_fact(
                &shot.shot_iri,
                &pred_shot_concept,
                c_iri,
                STORY_DEFAULT_GRAPH,
                0,
            )?;
        }
    }

    acc.seal(any_taint)
}

/// Open, decompress, and ECC-verify a sealed Story `.q42` unified volume byte slice.
pub fn verify_story_q42_volume(
    bytes: &[u8],
    expected_counts: Option<(usize, usize)>,
) -> io::Result<StoryQ42VolumeReceipt> {
    use crate::q42_volume::{
        FLAG_SANCTUARY, MAX_COMPRESSED_SUPERBLOCK_SIZE, OpfsSliceRangeSource, Q42RangeQueryCursor,
        Q42RangeQueryPattern, Q42RangeQueryPlan, Q42RangeVolume, SUPERBLOCK_SIZE,
    };

    let reader = WasmSliceQ42Reader::open(bytes)?;
    if !reader.is_unified_volume() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Story Q42 volume must be a unified Q42RangeVolume",
        ));
    }
    let vol = Q42RangeVolume::open(OpfsSliceRangeSource::new(bytes))?;
    let hdr = vol.header();
    let lex_start = hdr.lex_offset as usize;
    let lex_end = lex_start + (hdr.lex_length as usize);
    let lex = crate::q42_lex::Q42LexMmap::from_bytes(&bytes[lex_start..lex_end])
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;

    let lexicon_terms = lex.entry_count();
    let mut quin_count = 0usize;
    if vol.block_count() > 0 {
        let mut compressed = vec![0u8; MAX_COMPRESSED_SUPERBLOCK_SIZE];
        let mut decoded = vec![0u8; SUPERBLOCK_SIZE];
        let mut out = vec![<NQuin as bytemuck::Zeroable>::zeroed(); QUINS_PER_BLOCK];
        let plan = Q42RangeQueryPlan::for_pattern(Q42RangeQueryPattern::default());
        let mut cursor = Q42RangeQueryCursor::default();
        loop {
            let page =
                vol.execute_query_page_into(plan, cursor, &mut compressed, &mut decoded, &mut out)?;
            for row in &out[..page.returned] {
                if !row.verify_ecc_parity() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Story Q42 contains corrupted NQuin ECC parity",
                    ));
                }
            }
            quin_count += page.returned;
            let Some(next) = page.next_cursor else { break };
            cursor = next;
        }
    }

    if let Some((exp_terms, exp_quins)) = expected_counts {
        if lexicon_terms != exp_terms || quin_count != exp_quins {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Story Q42 count mismatch: expected ({exp_terms}, {exp_quins}), got ({lexicon_terms}, {quin_count})"
                ),
            ));
        }
    }
    Ok(StoryQ42VolumeReceipt {
        byte_len: bytes.len(),
        lexicon_terms,
        quin_count,
        is_unified_volume: true,
        sanctuary_flagged: (hdr.flags & FLAG_SANCTUARY) != 0,
    })
}
