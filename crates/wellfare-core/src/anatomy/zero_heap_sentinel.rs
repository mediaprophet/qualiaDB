//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! Tier-1 Zero-Heap Prolog Sentinel Evaluators for Human Anatomy, Multi-Lineage Admixture,
//! Biophysical Chromophore Spectrum (`ITA°`), and Maternal-Fetal / Ontogenetic Dyad State.
//! Operates strictly over 48-byte `#[repr(C)]` `NQuin48` / `[u64; 6]` SuperBlock slices,
//! 64-bit FNV-1a `QualiaQuin` hashes, and caller stack/scratch buffers inside the
//! 42 MiB (`44_040_192` byte) Prolog Sentinel budget — zero `Vec`, `String`, `Box`, or `BTreeMap`.

use super::constitution::{
    REF_INSEAM_RATIO, REF_SITTING_RATIO, VH_FEMALE_STATURE_MM, VH_MALE_STATURE_MM,
};
pub use crate::record::{q_hash, q_hash_str};

pub type QualiaQuin = u64;
pub const PROLOG_SENTINEL_MAX_BYTES: usize = 42 * 1024 * 1024;
pub const NQUIN48_BYTE_WIDTH: usize = 48;
pub const PROLOG_SENTINEL_MAX_QUINS: usize = PROLOG_SENTINEL_MAX_BYTES / NQUIN48_BYTE_WIDTH;
pub const INLINE_TAG_INTEGER: u64 = 0b001 << 60;
pub const PAYLOAD_MASK_60: u64 = 0x0FFF_FFFF_FFFF_FFFF;

pub const PRED_KARYOTYPE: QualiaQuin = q_hash_str("q42:anatomy:karyotype");
pub const PRED_STATURE_MM: QualiaQuin = q_hash_str("q42:anatomy:stature_mm");
pub const PRED_SITTING_HEIGHT_MM: QualiaQuin = q_hash_str("q42:anatomy:sitting_height_mm");
pub const PRED_INSEAM_MM: QualiaQuin = q_hash_str("q42:anatomy:inseam_mm");
pub const PRED_CHEST_MM: QualiaQuin = q_hash_str("q42:anatomy:chest_mm");
pub const PRED_WAIST_MM: QualiaQuin = q_hash_str("q42:anatomy:waist_mm");
pub const PRED_HIP_MM: QualiaQuin = q_hash_str("q42:anatomy:hip_mm");
pub const PRED_AGE_MONTHS: QualiaQuin = q_hash_str("q42:anatomy:age_months");
pub const PRED_ABSENT_PART: QualiaQuin = q_hash_str("q42:anatomy:absent_part");
pub const PRED_ETHNICITY_AFFILIATION: QualiaQuin = q_hash_str("q42:ethnicity");
pub const PRED_IMPORTED_ANCESTRY: QualiaQuin = q_hash_str("q42:genetic-ancestry");
pub const PRED_DIRECT_BIOMARKER: QualiaQuin = q_hash_str("q42:clinical:direct-biomarker");
pub const PRED_RACE_CORRECTION_MULTIPLIER: QualiaQuin =
    q_hash_str("q42:clinical:race-correction-multiplier");
pub const PRED_ITA_MILLIDEG: QualiaQuin = q_hash_str("q42:chromophore:ita_millideg");
pub const PRED_EUMELANIN_MILLI: QualiaQuin = q_hash_str("q42:chromophore:eumelanin_milli");
pub const PRED_PHEOMELANIN_MILLI: QualiaQuin = q_hash_str("q42:chromophore:pheomelanin_milli");
pub const PRED_OXY_HB_MILLI: QualiaQuin = q_hash_str("q42:chromophore:oxy_hb_milli");
pub const PRED_DEOXY_HB_MILLI: QualiaQuin = q_hash_str("q42:chromophore:deoxy_hb_milli");
pub const PRED_BILIRUBIN_MILLI: QualiaQuin = q_hash_str("q42:chromophore:bilirubin_milli");
pub const PRED_DYAD_GESTATIONAL_DAYS: QualiaQuin = q_hash_str("q42:dyad:gestational_days");
pub const PRED_DYAD_TRIMESTER: QualiaQuin = q_hash_str("q42:dyad:trimester");
pub const PRED_DYAD_KLOD_TIER: QualiaQuin = q_hash_str("q42:dyad:klod_tier");
pub const PRED_DYAD_RADIAL_D_MIN_MILLI: QualiaQuin = q_hash_str("q42:dyad:radial_d_min_milli");
pub const PRED_DYAD_RADIAL_D_MAX_MILLI: QualiaQuin = q_hash_str("q42:dyad:radial_d_max_milli");
pub const PRED_DYAD_CAVITY_PHI_MICRO: QualiaQuin = q_hash_str("q42:dyad:cavity_phi_micro");
pub const OBJ_KARYOTYPE_XX: QualiaQuin = q_hash_str("q42:karyotype:XX");
pub const OBJ_KARYOTYPE_XY: QualiaQuin = q_hash_str("q42:karyotype:XY");

/// 48-byte, 16-byte aligned Super-Quin matching `vibescript_abi::NQuin48` bit-for-bit.
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NQuin48(pub [u64; 6]);
const _: () = {
    assert!(core::mem::size_of::<NQuin48>() == 48);
    assert!(core::mem::align_of::<NQuin48>() == 16);
};
impl NQuin48 {
    #[inline]
    pub const fn from_parts(s: u64, p: u64, o: u64, c: u64, m: u64) -> Self {
        Self([s, p, o, c, m, s ^ p ^ o ^ c ^ m])
    }
    #[inline]
    pub const fn into_raw(self) -> [u64; 6] {
        self.0
    }
    #[inline]
    pub const fn verify_parity(w: &[u64; 6]) -> bool {
        w[5] == (w[0] ^ w[1] ^ w[2] ^ w[3] ^ w[4])
    }
}

#[inline]
pub const fn encode_inline_i64(val: i64) -> u64 {
    INLINE_TAG_INTEGER | ((val as u64) & PAYLOAD_MASK_60)
}

#[inline]
pub const fn decode_inline_i64(obj: u64) -> Option<i64> {
    if (obj & (0b111 << 60)) != INLINE_TAG_INTEGER || (obj >> 63) != 0 {
        return None;
    }
    let raw = obj & PAYLOAD_MASK_60;
    Some(if (raw & (1u64 << 59)) != 0 {
        (raw | !PAYLOAD_MASK_60) as i64
    } else {
        raw as i64
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentinelError {
    BudgetExceeded {
        required_bytes: usize,
        limit_bytes: usize,
    },
    ParityMismatch {
        index: usize,
    },
    OutputBufferTooSmall,
    ProhibitedRaceNorming,
    InvalidChromophoreConservation,
    InvalidDyadInvariant,
}

/// Enforces the 42 MiB (`44_040_192`-byte) Prolog Sentinel ceiling over `NQuin48` + scratch slices.
#[inline]
pub const fn audit_sentinel_slice_budget(
    quin_count: usize,
    scratch_bytes: usize,
) -> Result<usize, SentinelError> {
    let limit = PROLOG_SENTINEL_MAX_BYTES;
    let Some(qb) = quin_count.checked_mul(NQUIN48_BYTE_WIDTH) else {
        return Err(SentinelError::BudgetExceeded {
            required_bytes: usize::MAX,
            limit_bytes: limit,
        });
    };
    let Some(total) = qb.checked_add(scratch_bytes) else {
        return Err(SentinelError::BudgetExceeded {
            required_bytes: usize::MAX,
            limit_bytes: limit,
        });
    };
    if total > limit {
        return Err(SentinelError::BudgetExceeded {
            required_bytes: total,
            limit_bytes: limit,
        });
    }
    Ok(total)
}

#[inline]
fn validate_quin_slice(quins: &[[u64; 6]]) -> Result<(), SentinelError> {
    audit_sentinel_slice_budget(quins.len(), 0)?;
    for (index, q) in quins.iter().enumerate() {
        if !NQuin48::verify_parity(q) {
            return Err(SentinelError::ParityMismatch { index });
        }
    }
    Ok(())
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZeroHeapBodyFit {
    pub reference_stature_mm: u16,
    pub age_months: u16,
    pub stature_scale: f32,
    pub torso_scale_y: f32,
    pub leg_scale_y: f32,
    pub chest_radial: f32,
    pub waist_radial: f32,
    pub hip_radial: f32,
    pub identity: bool,
}

/// Zero-copy view over `&[[u64; 6]]` Quins declaring personal body measurements/karyotype.
/// Ethnicity, ancestry, and skin chromophore Quins never alter `ZeroHeapBodyFit`.
pub struct ConstitutionQuinSlice<'a> {
    pub subject_hash: QualiaQuin,
    pub quins: &'a [[u64; 6]],
}

impl<'a> ConstitutionQuinSlice<'a> {
    pub fn new(subject_hash: QualiaQuin, quins: &'a [[u64; 6]]) -> Result<Self, SentinelError> {
        validate_quin_slice(quins)?;
        Ok(Self {
            subject_hash,
            quins,
        })
    }

    pub fn evaluate_fit(
        &self,
        absent_part_hashes_out: &mut [QualiaQuin],
    ) -> Result<(ZeroHeapBodyFit, usize), SentinelError> {
        let (mut is_xx, mut stature, mut sitting, mut inseam) = (false, 0u16, 0u16, 0u16);
        let (mut chest, mut waist, mut hip, mut age_months, mut hidden_count) =
            (0u16, 0u16, 0u16, 0u16, 0usize);
        for q in self.quins {
            if q[0] != self.subject_hash {
                continue;
            }
            if q[1] == PRED_KARYOTYPE {
                is_xx = q[2] == OBJ_KARYOTYPE_XX;
            } else if q[1] == PRED_ABSENT_PART {
                if hidden_count >= absent_part_hashes_out.len() {
                    return Err(SentinelError::OutputBufferTooSmall);
                }
                absent_part_hashes_out[hidden_count] = q[2];
                hidden_count += 1;
            } else if let Some(val) =
                decode_inline_i64(q[2]).filter(|&v| v > 0 && v <= u16::MAX as i64)
            {
                let v = val as u16;
                if q[1] == PRED_STATURE_MM {
                    stature = v;
                } else if q[1] == PRED_SITTING_HEIGHT_MM {
                    sitting = v;
                } else if q[1] == PRED_INSEAM_MM {
                    inseam = v;
                } else if q[1] == PRED_CHEST_MM {
                    chest = v;
                } else if q[1] == PRED_WAIST_MM {
                    waist = v;
                } else if q[1] == PRED_HIP_MM {
                    hip = v;
                } else if q[1] == PRED_AGE_MONTHS {
                    age_months = v;
                }
            }
        }
        let ref_h = if is_xx {
            VH_FEMALE_STATURE_MM
        } else {
            VH_MALE_STATURE_MM
        };
        let (rc, rw, rh) = if is_xx {
            (940.0, 780.0, 1000.0)
        } else {
            (1000.0, 900.0, 980.0)
        };
        let stature_scale = if stature > 0 {
            (stature as f32 / ref_h as f32).clamp(0.25, 2.4)
        } else {
            1.0
        };
        let (torso_scale_y, leg_scale_y) = if stature > 0 && sitting > 0 {
            let r = sitting as f32 / stature as f32;
            (
                (r / REF_SITTING_RATIO).clamp(0.7, 1.35),
                ((1.0 - r) / (1.0 - REF_SITTING_RATIO)).clamp(0.7, 1.45),
            )
        } else if stature > 0 && inseam > 0 {
            let r = inseam as f32 / stature as f32;
            (
                ((1.0 - r) / (1.0 - REF_INSEAM_RATIO)).clamp(0.7, 1.35),
                (r / REF_INSEAM_RATIO).clamp(0.7, 1.45),
            )
        } else {
            (1.0, 1.0)
        };
        let ratio = |m: u16, r: f32| {
            if m > 0 {
                (m as f32 / r).clamp(0.55, 1.8)
            } else {
                1.0
            }
        };
        let (chest_radial, waist_radial, hip_radial) =
            (ratio(chest, rc), ratio(waist, rw), ratio(hip, rh));
        let identity = stature_scale == 1.0
            && torso_scale_y == 1.0
            && leg_scale_y == 1.0
            && chest_radial == 1.0
            && waist_radial == 1.0
            && hip_radial == 1.0;
        Ok((
            ZeroHeapBodyFit {
                reference_stature_mm: ref_h,
                age_months,
                stature_scale,
                torso_scale_y,
                leg_scale_y,
                chest_radial,
                waist_radial,
                hip_radial,
                identity,
            },
            hidden_count,
        ))
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmixtureEdgeQuin {
    pub lineage_hash: QualiaQuin,
    pub topic_hash: QualiaQuin,
    pub superseding_biomarker_hash: QualiaQuin,
    pub kind_code: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmixtureConsiderationHit {
    pub lineage_hash: QualiaQuin,
    pub topic_hash: QualiaQuin,
    pub kind_code: u8,
    pub superseded_by_direct_measurement: bool,
    pub direct_biomarker_value_milli: i64,
}

/// Zero-heap evaluator for multi-lineage union & anti-race-norming enforcement (§1.5).
pub struct SubjectAdmixtureKnowledgeSlice<'a> {
    pub subject_hash: QualiaQuin,
    pub quins: &'a [[u64; 6]],
}

impl<'a> SubjectAdmixtureKnowledgeSlice<'a> {
    pub fn new(subject_hash: QualiaQuin, quins: &'a [[u64; 6]]) -> Result<Self, SentinelError> {
        validate_quin_slice(quins)?;
        Ok(Self {
            subject_hash,
            quins,
        })
    }

    pub fn collect_lineage_union(
        &self,
        out_lineages: &mut [QualiaQuin],
    ) -> Result<usize, SentinelError> {
        let mut count = 0usize;
        for q in self.quins {
            if q[0] != self.subject_hash {
                continue;
            }
            if q[1] == PRED_RACE_CORRECTION_MULTIPLIER {
                return Err(SentinelError::ProhibitedRaceNorming);
            }
            if (q[1] == PRED_ETHNICITY_AFFILIATION || q[1] == PRED_IMPORTED_ANCESTRY)
                && !out_lineages[..count].contains(&q[2])
            {
                if count >= out_lineages.len() {
                    return Err(SentinelError::OutputBufferTooSmall);
                }
                out_lineages[count] = q[2];
                count += 1;
            }
        }
        Ok(count)
    }

    /// Evaluates ALL ancestral threads while letting directly measured biomarkers supersede priors.
    pub fn evaluate_admixture_union(
        &self,
        edges: &[AdmixtureEdgeQuin],
        out_hits: &mut [AdmixtureConsiderationHit],
    ) -> Result<usize, SentinelError> {
        let mut lineages = [0u64; 32];
        let lineage_count = self.collect_lineage_union(&mut lineages)?;
        let mut hit_count = 0usize;
        for edge in edges {
            if !lineages[..lineage_count].contains(&edge.lineage_hash) {
                continue;
            }
            let mut direct_val = 0i64;
            let mut has_direct = false;
            for q in self.quins {
                if q[0] == self.subject_hash
                    && q[1] == PRED_DIRECT_BIOMARKER
                    && q[3] == edge.superseding_biomarker_hash
                {
                    if let Some(v) = decode_inline_i64(q[2]) {
                        direct_val = v;
                        has_direct = true;
                        break;
                    }
                }
            }
            if hit_count >= out_hits.len() {
                return Err(SentinelError::OutputBufferTooSmall);
            }
            out_hits[hit_count] = AdmixtureConsiderationHit {
                lineage_hash: edge.lineage_hash,
                topic_hash: edge.topic_hash,
                kind_code: edge.kind_code,
                superseded_by_direct_measurement: has_direct,
                direct_biomarker_value_milli: direct_val,
            };
            hit_count += 1;
        }
        Ok(hit_count)
    }

    /// Fail-closed audit rejecting colonial race-correction multipliers on eGFR or spirometry.
    pub fn audit_anti_race_norming(
        &self,
        clinical_multiplier_milli: i64,
    ) -> Result<(), SentinelError> {
        if clinical_multiplier_milli != 1000
            || self
                .quins
                .iter()
                .any(|q| q[1] == PRED_RACE_CORRECTION_MULTIPLIER)
        {
            return Err(SentinelError::ProhibitedRaceNorming);
        }
        Ok(())
    }
}

/// Biophysical cutaneous `.emf` v4 chromophore bed decoupled from `SSM` morph weights (§1.5).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChromophoreEmfBed {
    pub eumelanin: f32,
    pub pheomelanin: f32,
    pub oxy_hb: f32,
    pub deoxy_hb: f32,
    pub bilirubin: f32,
    pub ita_deg: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChromophoreOpticalResponse {
    pub erythema_index: f32,
    pub cyanosis_fraction: f32,
    pub jaundice_index: f32,
    pub total_hemoglobin: f32,
    pub rppg_melanin_gain_calibration: f32,
}

impl ChromophoreEmfBed {
    /// Derives `ITA°` from CIE `L*`/`b*` continuously without discrete racial categories.
    pub fn from_lab(
        l_star: f32,
        b_star: f32,
        oxy_hb: f32,
        deoxy_hb: f32,
        bilirubin: f32,
    ) -> Result<Self, SentinelError> {
        let ita_deg = ((l_star - 50.0).atan2(b_star.max(1e-3)))
            .to_degrees()
            .clamp(-90.0, 90.0);
        let melanin_load = ((65.0 - ita_deg) / 140.0).clamp(0.02, 0.98);
        let pheomelanin = (b_star / 60.0).clamp(0.02, 0.45) * (1.0 - 0.5 * melanin_load);
        let eumelanin = (melanin_load - 0.35 * pheomelanin).clamp(0.01, 0.98);
        let bed = Self {
            eumelanin,
            pheomelanin,
            oxy_hb,
            deoxy_hb,
            bilirubin,
            ita_deg,
        };
        bed.conserve_and_validate()?;
        Ok(bed)
    }

    pub fn from_quin_slice(
        subject_hash: QualiaQuin,
        quins: &[[u64; 6]],
    ) -> Result<Self, SentinelError> {
        validate_quin_slice(quins)?;
        let (mut ita, mut eu, mut ph, mut oxy, mut deoxy, mut bili) =
            (28.0_f32, 0.25, 0.08, 0.65, 0.15, 0.02);
        for q in quins {
            if q[0] != subject_hash {
                continue;
            }
            if let Some(v) = decode_inline_i64(q[2]) {
                let f = v as f32 / 1000.0;
                if q[1] == PRED_ITA_MILLIDEG {
                    ita = f;
                } else if q[1] == PRED_EUMELANIN_MILLI {
                    eu = f;
                } else if q[1] == PRED_PHEOMELANIN_MILLI {
                    ph = f;
                } else if q[1] == PRED_OXY_HB_MILLI {
                    oxy = f;
                } else if q[1] == PRED_DEOXY_HB_MILLI {
                    deoxy = f;
                } else if q[1] == PRED_BILIRUBIN_MILLI {
                    bili = f;
                }
            }
        }
        let bed = Self {
            eumelanin: eu,
            pheomelanin: ph,
            oxy_hb: oxy,
            deoxy_hb: deoxy,
            bilirubin: bili,
            ita_deg: ita,
        };
        bed.conserve_and_validate()?;
        Ok(bed)
    }

    pub fn conserve_and_validate(&self) -> Result<f32, SentinelError> {
        let vals = [
            self.eumelanin,
            self.pheomelanin,
            self.oxy_hb,
            self.deoxy_hb,
            self.bilirubin,
            self.ita_deg,
        ];
        if vals.iter().any(|v| !v.is_finite())
            || !(0.0..=1.0).contains(&self.eumelanin)
            || !(0.0..=1.0).contains(&self.pheomelanin)
            || !(0.0..=1.5).contains(&self.oxy_hb)
            || !(0.0..=1.5).contains(&self.deoxy_hb)
            || !(0.0..=1.0).contains(&self.bilirubin)
            || !(-90.0..=90.0).contains(&self.ita_deg)
        {
            return Err(SentinelError::InvalidChromophoreConservation);
        }
        let total_hb = self.oxy_hb + self.deoxy_hb;
        if total_hb <= 0.0 || total_hb > 2.0 {
            return Err(SentinelError::InvalidChromophoreConservation);
        }
        Ok(total_hb)
    }

    pub fn optical_response(&self) -> Result<ChromophoreOpticalResponse, SentinelError> {
        let total_hb = self.conserve_and_validate()?;
        let melanin_attenuation = 1.0 + 1.45 * self.eumelanin + 0.35 * self.pheomelanin;
        Ok(ChromophoreOpticalResponse {
            erythema_index: (self.oxy_hb / total_hb) * melanin_attenuation,
            cyanosis_fraction: self.deoxy_hb / total_hb,
            jaundice_index: self.bilirubin / (1.0 + 0.15 * self.pheomelanin),
            total_hemoglobin: total_hb,
            rppg_melanin_gain_calibration: melanin_attenuation,
        })
    }
}

/// Zero-heap maternal-fetal / ontogenetic dyad state (`KLOD0..KLOD3`, `SSM`, radial `d in [0, 1]`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZeroHeapDyadState {
    pub maternal_subject_hash: QualiaQuin,
    pub child_pairwise_hash: QualiaQuin,
    pub ovum_progenitor_hash: QualiaQuin,
    pub sperm_progenitor_hash: QualiaQuin,
    pub gestational_age_days: u16,
    pub trimester: u8,
    pub klod_tier: u8,
    pub radial_d_min: f32,
    pub radial_d_max: f32,
    pub cavity_sdf_phi: f32,
    pub ssm_mode_weights: [f32; 8],
}

impl ZeroHeapDyadState {
    pub fn from_quin_slice(
        maternal_subject_hash: QualiaQuin,
        child_pairwise_hash: QualiaQuin,
        ovum_progenitor_hash: QualiaQuin,
        sperm_progenitor_hash: QualiaQuin,
        ssm_mode_weights: [f32; 8],
        quins: &[[u64; 6]],
    ) -> Result<Self, SentinelError> {
        validate_quin_slice(quins)?;
        let (mut days, mut tri, mut klod) = (0u16, 0u8, 2u8);
        let (mut d_min, mut d_max, mut phi) = (0.0_f32, 1.0_f32, -0.02_f32);
        for q in quins {
            if q[0] != child_pairwise_hash {
                continue;
            }
            if let Some(v) = decode_inline_i64(q[2]) {
                if q[1] == PRED_DYAD_GESTATIONAL_DAYS {
                    days = v.clamp(0, u16::MAX as i64) as u16;
                } else if q[1] == PRED_DYAD_TRIMESTER {
                    tri = v.clamp(0, 255) as u8;
                } else if q[1] == PRED_DYAD_KLOD_TIER {
                    klod = v.clamp(0, 255) as u8;
                } else if q[1] == PRED_DYAD_RADIAL_D_MIN_MILLI {
                    d_min = v as f32 / 1000.0;
                } else if q[1] == PRED_DYAD_RADIAL_D_MAX_MILLI {
                    d_max = v as f32 / 1000.0;
                } else if q[1] == PRED_DYAD_CAVITY_PHI_MICRO {
                    phi = v as f32 / 1_000_000.0;
                }
            }
        }
        let state = Self {
            maternal_subject_hash,
            child_pairwise_hash,
            ovum_progenitor_hash,
            sperm_progenitor_hash,
            gestational_age_days: days,
            trimester: tri,
            klod_tier: klod,
            radial_d_min: d_min,
            radial_d_max: d_max,
            cavity_sdf_phi: phi,
            ssm_mode_weights,
        };
        state.validate()?;
        Ok(state)
    }

    pub fn validate(&self) -> Result<(), SentinelError> {
        let collapsed = self.maternal_subject_hash == 0
            || self.child_pairwise_hash == 0
            || self.child_pairwise_hash == self.maternal_subject_hash
            || (self.ovum_progenitor_hash != 0
                && self.child_pairwise_hash == self.ovum_progenitor_hash)
            || (self.sperm_progenitor_hash != 0
                && self.child_pairwise_hash == self.sperm_progenitor_hash);
        let bad_bounds = self.klod_tier > 3
            || self.trimester > 3
            || (self.trimester > 0
                && (self.gestational_age_days == 0 || self.gestational_age_days > 300))
            || !self.radial_d_min.is_finite()
            || !self.radial_d_max.is_finite()
            || self.radial_d_min < 0.0
            || self.radial_d_max > 1.0
            || self.radial_d_min > self.radial_d_max
            || !self.cavity_sdf_phi.is_finite()
            || self.cavity_sdf_phi > -1e-4
            || self.ssm_mode_weights.iter().any(|w| !w.is_finite());
        if collapsed || bad_bounds {
            return Err(SentinelError::InvalidDyadInvariant);
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    struct CountingAlloc;
    thread_local! { static MEASURING: Cell<bool> = const { Cell::new(false) }; static ALLOC_CALLS: Cell<u64> = const { Cell::new(0) }; }
    #[global_allocator]
    static GLOBAL: CountingAlloc = CountingAlloc;
    unsafe impl GlobalAlloc for CountingAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            MEASURING.with(|m| {
                if m.get() {
                    ALLOC_CALLS.with(|c| c.set(c.get() + 1));
                }
            });
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
    }
    pub(crate) fn assert_zero_alloc<F: FnOnce()>(f: F) {
        ALLOC_CALLS.with(|c| c.set(0));
        MEASURING.with(|m| m.set(true));
        f();
        MEASURING.with(|m| m.set(false));
        assert_eq!(
            ALLOC_CALLS.with(|c| c.get()),
            0,
            "hot path performed heap allocation"
        );
    }

    #[test]
    fn constitution_slice_is_zero_heap_and_ignores_ethnicity_for_ssm() {
        let (subj, ctx) = (
            q_hash_str("did:q42:person:sample"),
            q_hash_str("urn:qualia:sanctuary"),
        );
        let quins = [
            NQuin48::from_parts(subj, PRED_KARYOTYPE, OBJ_KARYOTYPE_XX, ctx, 0).into_raw(),
            NQuin48::from_parts(subj, PRED_STATURE_MM, encode_inline_i64(1720), ctx, 0).into_raw(),
            NQuin48::from_parts(
                subj,
                PRED_ETHNICITY_AFFILIATION,
                q_hash_str("aboriginal-australian"),
                ctx,
                0,
            )
            .into_raw(),
            NQuin48::from_parts(subj, PRED_ABSENT_PART, q_hash_str("appendix"), ctx, 0).into_raw(),
        ];
        let slice = ConstitutionQuinSlice::new(subj, &quins).unwrap();
        let mut hidden = [0u64; 8];
        let mut fit = None;
        assert_zero_alloc(|| {
            fit = Some(slice.evaluate_fit(&mut hidden).unwrap());
        });
        let (f, h_len) = fit.unwrap();
        assert_eq!(f.reference_stature_mm, VH_FEMALE_STATURE_MM);
        assert!((f.stature_scale - (1720.0 / 1676.0)).abs() < 1e-4);
        assert_eq!((h_len, hidden[0]), (1, q_hash_str("appendix")));
    }

    #[test]
    fn admixture_union_direct_measurement_supremacy_and_no_race_norming() {
        let (subj, ctx, cyp2d6) = (
            q_hash_str("did:q42:person:admixed"),
            q_hash_str("urn:qualia:sanctuary"),
            q_hash_str("hgnc:CYP2D6"),
        );
        let (lin_a, lin_b, lin_c) = (
            q_hash_str("aboriginal-australian"),
            q_hash_str("celtic"),
            q_hash_str("east-asian"),
        );
        let quins = [
            NQuin48::from_parts(subj, PRED_ETHNICITY_AFFILIATION, lin_a, ctx, 0).into_raw(),
            NQuin48::from_parts(subj, PRED_ETHNICITY_AFFILIATION, lin_b, ctx, 0).into_raw(),
            NQuin48::from_parts(subj, PRED_IMPORTED_ANCESTRY, lin_c, ctx, 0).into_raw(),
            NQuin48::from_parts(
                subj,
                PRED_DIRECT_BIOMARKER,
                encode_inline_i64(2000),
                cyp2d6,
                0,
            )
            .into_raw(),
        ];
        let edges = [
            AdmixtureEdgeQuin {
                lineage_hash: lin_a,
                topic_hash: q_hash_str("metabolic-visceral"),
                superseding_biomarker_hash: q_hash_str("mri:pdff"),
                kind_code: 1,
            },
            AdmixtureEdgeQuin {
                lineage_hash: lin_c,
                topic_hash: q_hash_str("pgx-cyp2d6"),
                superseding_biomarker_hash: cyp2d6,
                kind_code: 2,
            },
        ];
        let view = SubjectAdmixtureKnowledgeSlice::new(subj, &quins).unwrap();
        let mut hits = [AdmixtureConsiderationHit {
            lineage_hash: 0,
            topic_hash: 0,
            kind_code: 0,
            superseded_by_direct_measurement: false,
            direct_biomarker_value_milli: 0,
        }; 8];
        let mut n_hits = 0usize;
        assert_zero_alloc(|| {
            n_hits = view.evaluate_admixture_union(&edges, &mut hits).unwrap();
            view.audit_anti_race_norming(1000).unwrap();
        });
        assert_eq!(n_hits, 2);
        assert!(
            !hits[0].superseded_by_direct_measurement && hits[1].superseded_by_direct_measurement
        );
        assert_eq!(hits[1].direct_biomarker_value_milli, 2000);
        assert_eq!(
            view.audit_anti_race_norming(1159),
            Err(SentinelError::ProhibitedRaceNorming)
        );
        let bad_quin = [NQuin48::from_parts(
            subj,
            PRED_RACE_CORRECTION_MULTIPLIER,
            encode_inline_i64(1159),
            ctx,
            0,
        )
        .into_raw()];
        assert_eq!(
            SubjectAdmixtureKnowledgeSlice::new(subj, &bad_quin)
                .unwrap()
                .audit_anti_race_norming(1000),
            Err(SentinelError::ProhibitedRaceNorming)
        );
    }

    #[test]
    fn chromophore_ita_spectrum_conservation_and_dyad_validation() {
        let light = ChromophoreEmfBed::from_lab(72.0, 14.0, 0.65, 0.15, 0.02).unwrap();
        let deep = ChromophoreEmfBed::from_lab(32.0, 18.0, 0.65, 0.15, 0.02).unwrap();
        assert!(light.ita_deg > 45.0 && deep.ita_deg < -20.0);
        let (r_light, r_deep) = (
            light.optical_response().unwrap(),
            deep.optical_response().unwrap(),
        );
        assert!((r_light.total_hemoglobin - r_deep.total_hemoglobin).abs() < 1e-6);
        assert!(r_deep.rppg_melanin_gain_calibration > r_light.rppg_melanin_gain_calibration);

        let (mat, child, ctx) = (
            q_hash_str("did:q42:mother"),
            q_hash_str("did:q42:child-pairwise"),
            q_hash_str("urn:qualia:sanctuary"),
        );
        let d_quins = [
            NQuin48::from_parts(
                child,
                PRED_DYAD_GESTATIONAL_DAYS,
                encode_inline_i64(168),
                ctx,
                0,
            )
            .into_raw(),
            NQuin48::from_parts(child, PRED_DYAD_TRIMESTER, encode_inline_i64(2), ctx, 0)
                .into_raw(),
            NQuin48::from_parts(child, PRED_DYAD_KLOD_TIER, encode_inline_i64(0), ctx, 0)
                .into_raw(),
            NQuin48::from_parts(
                child,
                PRED_DYAD_RADIAL_D_MIN_MILLI,
                encode_inline_i64(920),
                ctx,
                0,
            )
            .into_raw(),
            NQuin48::from_parts(
                child,
                PRED_DYAD_RADIAL_D_MAX_MILLI,
                encode_inline_i64(1000),
                ctx,
                0,
            )
            .into_raw(),
            NQuin48::from_parts(
                child,
                PRED_DYAD_CAVITY_PHI_MICRO,
                encode_inline_i64(-35000),
                ctx,
                0,
            )
            .into_raw(),
        ];
        assert_zero_alloc(|| {
            let dyad =
                ZeroHeapDyadState::from_quin_slice(mat, child, mat, 0, [0.1; 8], &d_quins).unwrap();
            assert_eq!(dyad.trimester, 2);
            assert!(
                ZeroHeapDyadState::from_quin_slice(mat, mat, mat, 0, [0.0; 8], &d_quins).is_err()
            );
        });
        assert!(audit_sentinel_slice_budget(PROLOG_SENTINEL_MAX_QUINS, 0).is_ok());
        assert!(audit_sentinel_slice_budget(PROLOG_SENTINEL_MAX_QUINS + 1, 0).is_err());
    }
}
