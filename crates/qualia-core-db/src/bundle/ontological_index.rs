//! Header-discoverable `qhmc:OntologicalIndex` (`manifest/ontological_index.cborld`)
//! schema types for 4 KB-aligned `QBDL` v1 `.hmc` Chronicles.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use super::format::{BundleEntry, BundleError};
pub use super::ontological_range::{
    read_ontological_index_via_range, ByteRangeReader, CountingByteRangeReader,
    OntologicalIndexRangeRead, SeekByteRangeReader,
};
pub use super::ontological_validate::validate_waveband_descriptor;
use super::ontological_validate::{
    encode_canonical_cbor, validate_index_against_bundle_entries, validate_ontological_index,
};

/// Canonical entry key for the header-discoverable ontological index parcel.
pub const ONTOLOGICAL_INDEX_ENTRY_KEY: &str = "manifest/ontological_index.cborld";
/// Canonical `BundleEntry::kind` tag for [`OntologicalIndex`].
pub const ONTOLOGICAL_INDEX_ENTRY_KIND: &str = "ontological_index";
/// Canonical JSON-LD / CBOR-LD `@context` IRI for `.hmc` ontological indices.
pub const QHMC_CONTEXT_HMC_INDEX: &str = "https://ns.civics.au/qualiadb/hmc-index#";
/// Canonical QualiaDB core `@context` IRI.
pub const QHMC_CONTEXT_CORE: &str = "https://ns.civics.au/qualiadb/core#";
/// Frozen v1 schema version for [`OntologicalIndex`].
pub const ONTOLOGICAL_INDEX_SCHEMA_VERSION: u32 = 1;
/// Maximum progressive streaming tier index (`Tier-0` ..= `Tier-4`).
pub const MAX_HMC_STREAMING_TIER: u8 = 4;

/// Mandatory `M0–M3` Commons Maturity Tier for honest epistemic governance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum CommonsMaturityTier {
    #[serde(rename = "M0")]
    M0AgentSeededProvisionalSketch = 0,
    #[serde(rename = "M1")]
    M1StructurallyAndCohortParameterized = 1,
    #[serde(rename = "M2")]
    M2PhysicsAndPhenomenonCoupled = 2,
    #[serde(rename = "M3")]
    M3SpecialistAndCommunityAttestedBenchmark = 3,
}

impl CommonsMaturityTier {
    /// Frozen CBOR-LD string tag (`"M0"`..=`"M3"`).
    pub const fn as_canonical_tag(self) -> &'static str {
        match self {
            Self::M0AgentSeededProvisionalSketch => "M0",
            Self::M1StructurallyAndCohortParameterized => "M1",
            Self::M2PhysicsAndPhenomenonCoupled => "M2",
            Self::M3SpecialistAndCommunityAttestedBenchmark => "M3",
        }
    }

    /// Parse a canonical `"M0" | "M1" | "M2" | "M3"` tag.
    pub fn from_canonical_tag(tag: &str) -> Option<Self> {
        match tag {
            "M0" => Some(Self::M0AgentSeededProvisionalSketch),
            "M1" => Some(Self::M1StructurallyAndCohortParameterized),
            "M2" => Some(Self::M2PhysicsAndPhenomenonCoupled),
            "M3" => Some(Self::M3SpecialistAndCommunityAttestedBenchmark),
            _ => None,
        }
    }
}

/// Physical wave domain tag for full-spectrum electromagnetic and mechanical-acoustic parcels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WavebandDomain {
    #[serde(rename = "electromagnetic-emf")]
    ElectromagneticEmf,
    #[serde(rename = "mechanical-acoustic-qac")]
    MechanicalAcousticQac,
}

/// Entity entry inside `qhmc:OntologicalIndex.entities`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OntologicalEntityRecord {
    pub uri: String,
    /// Must be `"STEM-E" | "STEP" | "CTH" | "EngineeredTwin"`.
    pub kind: String,
    pub scale_min_m: f64,
    pub scale_max_m: f64,
    #[serde(default)]
    pub cohort_ids: Vec<u32>,
}

/// Multi-scale part-whole link inside `qhmc:OntologicalIndex.meronymy_links`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeronymyLink {
    pub parent_uri: String,
    pub child_uri: String,
    /// Must be `"hasStructuralPart" | "hostsMicroOrganism" | "hasCellularSample"`.
    pub relation: String,
    pub scale_min_m: f64,
    pub scale_max_m: f64,
}

/// 5-tier 4 KB-aligned parcel locator inside `qhmc:OntologicalIndex.tier_chunk_table`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierChunkEntry {
    pub uri: String,
    /// `0..=4` (`Tier0ReferenceMaster` ..= `Tier4DistantHorizonProxy`).
    pub tier: u8,
    pub entry_key: String,
    pub byte_offset: u64,
    pub byte_length: u64,
    pub sha256_hex: String,
}

/// Diameter-banded structural cohort selector inside `qhmc:OntologicalIndex.structural_cohorts`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructuralCohortSelector {
    pub cohort_id: u32,
    pub q42_uri: String,
    pub diameter_min_m: f32,
    pub diameter_max_m: f32,
    pub matter_id: u32,
    pub semantic_instrument_uri: String,
}

/// Non-clamped full-spectrum electromagnetic (`.emf`) or mechanical-acoustic (`.qac`) band descriptor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WavebandCoverageDescriptor {
    pub wave_domain: WavebandDomain,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub representation: String,
    pub provenance_uri: String,
}

/// Cross-domain coupling between an `.emf` descriptor and a `.qac` descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaveTransductionLink {
    pub emf_uri: String,
    pub qac_uri: String,
    pub transducer_kind: String,
}

/// Frozen `qhmc:OntologicalIndex` v1 CBOR-LD record stored at `manifest/ontological_index.cborld`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OntologicalIndex {
    #[serde(rename = "@context")]
    pub context: Vec<String>,
    pub schema_version: u32,
    pub chronicle_did: String,
    pub maturity_tier: CommonsMaturityTier,
    pub attested_solely_by_probabilistic_agent: bool,
    pub uses_legacy_hex_color_fallback: bool,
    #[serde(default)]
    pub entities: Vec<OntologicalEntityRecord>,
    #[serde(default)]
    pub meronymy_links: Vec<MeronymyLink>,
    #[serde(default)]
    pub tier_chunk_table: Vec<TierChunkEntry>,
    #[serde(default)]
    pub structural_cohorts: Vec<StructuralCohortSelector>,
    #[serde(default)]
    pub waveband_coverage: Vec<WavebandCoverageDescriptor>,
    #[serde(default)]
    pub transduction_links: Vec<WaveTransductionLink>,
}

impl OntologicalIndex {
    /// Construct a v1 index pre-populated with canonical `@context` IRIs.
    pub fn new(chronicle_did: impl Into<String>, maturity_tier: CommonsMaturityTier) -> Self {
        Self {
            context: vec![
                QHMC_CONTEXT_HMC_INDEX.to_string(),
                QHMC_CONTEXT_CORE.to_string(),
            ],
            schema_version: ONTOLOGICAL_INDEX_SCHEMA_VERSION,
            chronicle_did: chronicle_did.into(),
            maturity_tier,
            attested_solely_by_probabilistic_agent: false,
            uses_legacy_hex_color_fallback: false,
            entities: Vec::new(),
            meronymy_links: Vec::new(),
            tier_chunk_table: Vec::new(),
            structural_cohorts: Vec::new(),
            waveband_coverage: Vec::new(),
            transduction_links: Vec::new(),
        }
    }

    /// Encode to RFC 8949 §4.2.1 canonical CBOR bytes after fail-closed schema validation.
    pub fn encode_to_cbor(&self) -> Result<Vec<u8>, BundleError> {
        encode_canonical_cbor(self)
    }

    /// Decode from CBOR bytes and validate fail-closed.
    pub fn decode_from_cbor(bytes: &[u8]) -> Result<Self, BundleError> {
        let index: Self =
            ciborium::from_reader(bytes).map_err(|e| BundleError::Cbor(e.to_string()))?;
        index.validate()?;
        Ok(index)
    }

    /// Select meronymy links active at a given physical scale (`10^2 m -> 10^-3 m -> 10^-6 m`)
    /// for Assistive Micro Lens uplift without loading unrelated parcels.
    pub fn select_meronymy_for_micro_lens(&self, scale_m: f64) -> Vec<&MeronymyLink> {
        if !scale_m.is_finite() || scale_m <= 0.0 {
            return Vec::new();
        }
        self.meronymy_links
            .iter()
            .filter(|link| scale_m >= link.scale_min_m && scale_m <= link.scale_max_m)
            .collect()
    }

    /// Fail-closed schema, maturity-gate, DAG acyclicity, cohort, chunk, and waveband validation.
    pub fn validate(&self) -> Result<(), BundleError> {
        validate_ontological_index(self)
    }

    /// Validate schema invariants AND cross-check every `tier_chunk_table` entry against
    /// the bundle's `QBDL` directory index (`offset`, `length`, `sha256`, 4 KB alignment).
    pub fn validate_against_bundle_entries(
        &self,
        entries: &[BundleEntry],
    ) -> Result<(), BundleError> {
        validate_index_against_bundle_entries(self, entries)
    }
}
