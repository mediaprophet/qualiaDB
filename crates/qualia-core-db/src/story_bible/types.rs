use crate::{NQuin, q_hash};

/// Exact Facebook/Oculus integer flick rate (`1` flick = `1 / 705,600,000` second).
/// Exact integer divisor for `24`, `25`, `30`, `48`, `50`, `60`, `90`, `120` fps and `44.1` / `48` / `96` / `192` kHz audio.
pub const FLICKS_PER_SECOND: u64 = 705_600_000;

/// Maximum memory budget (`42 MiB`) permitted inside the core Prolog Sentinel hot reasoning arena.
pub const SENTINEL_42MIB_BYTES: usize = 42 * 1024 * 1024;

/// Maximum bounded concept DAG nodes evaluated per zero-heap stack pass.
pub const MAX_CONCEPT_DAG_NODES: usize = 64;

const INLINE_TAG_INTEGER: u64 = 0b001 << 60;
const INLINE_TAG_BOOLEAN: u64 = 0b011 << 60;
const PAYLOAD_60BIT_MASK: u64 = 0x0FFF_FFFF_FFFF_FFFF;

/// 5-Track Epistemic Claim Grounding (FRS Vol. I §3).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpistemicTrack {
    Empirical = 0,
    Allegorical = 1,
    CulturalTradition = 2,
    Fictional = 3,
    Promotional = 4,
}

/// 5-Axis Canonical Audience Adaptation Presets (FRS Vol. I §4).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudiencePresetKind {
    EarlyChildhood = 0,
    CitizenExplainer = 1,
    PractitionerTechnician = 2,
    ExecutiveBrief = 3,
    TraumaSafe = 4,
}

impl AudiencePresetKind {
    /// Returns `(min_wpm, max_wpm, min_quant_permille, max_quant_permille, max_flash_millihz)`.
    pub const fn shacl_bounds(self) -> (u16, u16, u16, u16, u16) {
        match self {
            Self::EarlyChildhood => (80, 125, 0, 180, 1800),
            Self::CitizenExplainer => (115, 165, 100, 480, 2500),
            Self::PractitionerTechnician => (135, 195, 450, 950, 2900),
            Self::ExecutiveBrief => (130, 185, 250, 750, 2500),
            Self::TraumaSafe => (85, 135, 50, 420, 1500),
        }
    }
}

/// Source chain-of-title license tier (fail-closed against copyleft contamination).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoryLicenseRegime {
    QualiaAuthorMoralRightsCcByNcNd4 = 0,
    PermissiveCommonsPaydown1 = 1,
    UpstreamPermissiveOpen = 2,
    UnattributedOrUnknown = 3,
    IncompatibleCopyleftContamination = 4,
}

impl StoryLicenseRegime {
    pub const fn is_admitted_for_story_production(self) -> bool {
        matches!(
            self,
            Self::QualiaAuthorMoralRightsCcByNcNd4
                | Self::PermissiveCommonsPaydown1
                | Self::UpstreamPermissiveOpen
        )
    }
}

/// Zero-heap Causal Concept DAG Node (`Copy`, 32 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CausalConceptNode {
    pub node_did_hash: u64,
    /// Bitmask of parent concept indices (`0..64`) in the bounded project DAG.
    pub parent_mask_u64: u64,
    pub license: StoryLicenseRegime,
    pub track: EpistemicTrack,
    pub mandatory_core_causal: bool,
    pub quantitative_claim: bool,
    pub sanctuary_tainted_local_only: bool,
    pub has_primary_citation: bool,
}

/// Zero-heap Living `NaturalPerson` Voice & Likeness Consent Claim (`Copy`, 32 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterConsentClaim {
    pub character_did_hash: u64,
    pub consent_scope_project_did_hash: u64,
    pub depicts_living_natural_person: bool,
    pub typed_as_owl_thing_or_artifact: bool,
    pub qecp_ed25519_verified: bool,
    pub qecp_ml_dsa_87_verified: bool,
    pub consent_revoked: bool,
    pub _pad: [u8; 3],
}

/// Zero-heap `.emf` Style Bible Optical Claim (`Copy`, 24 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StyleEmfClaim {
    pub style_did_hash: u64,
    pub emf_profile_uri_hash: u64,
    pub key_illuminant_kelvin: u32,
    pub uses_legacy_hex_color_truth: bool,
    pub schema134_biophysical_valid: bool,
    pub _pad: [u8; 2],
}

/// Zero-heap Audience Adaptation Proportionality Claim (`Copy`, 24 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudienceProportionalityClaim {
    pub preset: AudiencePresetKind,
    pub _pad0: u8,
    pub pacing_wpm: u16,
    pub max_flash_millihz: u16,
    pub _pad1: u16,
    /// Bitmask of `CausalConceptNode` indices (`0..64`) retained in this audience adaptation.
    pub retained_concept_mask_u64: u64,
}

/// Zero-heap Flick-Exact Shot Audit Claim (`Copy`, 48 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShotAuditRecord {
    pub shot_did_hash: u64,
    pub character_did_hash: u64,
    pub style_did_hash: u64,
    pub start_flick: u64,
    pub duration_flicks: u64,
    /// Bitmask of `CausalConceptNode` indices (`0..64`) referenced by this shot.
    pub concept_source_mask_u64: u64,
    pub requests_external_cloud_burst: bool,
    pub line_of_action_180_valid: bool,
    pub direct_sanctuary_taint: bool,
    pub _pad: [u8; 5],
}

/// Fail-closed Story Bible SHACL / Sentinel violation codes.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoryViolationCode {
    SentinelArenaBudgetExceeded = 1,
    InvalidFlickRateOrZeroDuration = 2,
    NonMonotonicShotTimelineOverlap = 3,
    LivingPersonTypedAsOwlThingOrArtifact = 4,
    MissingOrSingleAlgoQecpVoiceConsent = 5,
    RevokedOrOutOfScopeVoiceConsent = 6,
    SanctuaryTaintedExternalBurstForbidden = 7,
    CopyleftOrUnattributedSourceRejected = 8,
    EmpiricalClaimMissingPrimaryCitation = 9,
    LegacyHexColorTruthRejectedUseEmf = 10,
    InvalidIlluminantKelvinBounds = 11,
    HardingFlashDutyOfCareExceeded3Hz = 12,
    AudienceMissingMandatoryCausalNode = 13,
    AudiencePacingOrQuantRatioOutOfBounds = 14,
    LineOfAction180AxisViolation = 15,
    CausalConceptDagCycleDetected = 16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoryBibleViolation {
    pub code: StoryViolationCode,
    pub subject_did_hash: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoryBibleAuditVerdict {
    pub admitted: bool,
    pub violation_count: usize,
    pub tainted_shot_mask_u64: u64,
    pub total_duration_flicks: u64,
    pub emitted_quin_count: usize,
}

#[inline]
const fn make_story_quin(
    subject: u64,
    predicate: u64,
    object: u64,
    context: u64,
    sensitivity: u64,
) -> NQuin {
    let s = subject & PAYLOAD_60BIT_MASK;
    let p = (predicate << 8) | 0x20;
    let c = (context & 0x00FF_FFFF_FFFF_FFFF) | ((sensitivity & 0xFF) << 56);
    let m = (0b01u64 << 61) | 1u64;
    let parity = NQuin::calculate_parity(s, p, object, c, m);
    NQuin {
        subject: s,
        predicate: p,
        object,
        context: c,
        metadata: m,
        parity,
    }
}

/// Zero-heap serializer packing validated `ShotAuditRecord` facts into caller-owned `NQuin` slots.
pub fn pack_story_shot_quins(
    project_did_hash: u64,
    shots: &[ShotAuditRecord],
    tainted_shot_mask: u64,
    out_quins: &mut [NQuin],
) -> usize {
    let pred_dur = q_hash("https://ns.webcivics.net/synth-story#durationFlicks");
    let pred_burst = q_hash("https://ns.webcivics.net/synth-story#externalBurstPermitted");
    let mut cursor = 0usize;

    for (idx, shot) in shots.iter().enumerate() {
        if cursor + 2 > out_quins.len() {
            break;
        }
        let tainted =
            shot.direct_sanctuary_taint || (idx < 64 && ((tainted_shot_mask >> idx) & 1) == 1);
        let sens = if tainted { 1 } else { 0 };
        let dur_obj = INLINE_TAG_INTEGER | (shot.duration_flicks & PAYLOAD_60BIT_MASK);
        let burst_allowed = !tainted && shot.requests_external_cloud_burst;
        let burst_obj = INLINE_TAG_BOOLEAN | u64::from(burst_allowed);

        out_quins[cursor] = make_story_quin(
            shot.shot_did_hash,
            pred_dur,
            dur_obj,
            project_did_hash,
            sens,
        );
        out_quins[cursor + 1] = make_story_quin(
            shot.shot_did_hash,
            pred_burst,
            burst_obj,
            project_did_hash,
            sens,
        );
        cursor += 2;
    }
    cursor
}
