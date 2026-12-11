//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! Zero-Heap Prolog Sentinel Bridges & Factor-Knowledge Evaluators (`constitution.rs`,
//! `knowledge.rs`, `knowledge_context.rs`, `dyad.rs` -> `NQuin48` slices within 42 MiB).
//! All hot-path encoders and evaluators operate over caller-owned `[u64; 6]` and stack
//! slices with zero `Vec`, `String`, `Box`, or `BTreeMap` allocations.

use super::constitution::BodyConstitution;
use super::dyad::MaternalFetalDyad;
use super::factor::{Effect, EvidenceTier};
use super::knowledge::KnowledgeBase;
use super::knowledge_context::{ContextEdgeKind, KnowledgeContextEdge};
use super::model::AnatomyModel;
use super::physiology::Trimester;
use super::system_key;
use super::temporal::Kinetics;
use super::zero_heap_sentinel::{
    AdmixtureEdgeQuin, NQuin48, OBJ_KARYOTYPE_XX, OBJ_KARYOTYPE_XY, PRED_ABSENT_PART,
    PRED_AGE_MONTHS, PRED_CHEST_MM, PRED_DYAD_CAVITY_PHI_MICRO, PRED_DYAD_GESTATIONAL_DAYS,
    PRED_DYAD_KLOD_TIER, PRED_DYAD_RADIAL_D_MAX_MILLI, PRED_DYAD_RADIAL_D_MIN_MILLI,
    PRED_DYAD_TRIMESTER, PRED_ETHNICITY_AFFILIATION, PRED_HIP_MM, PRED_IMPORTED_ANCESTRY,
    PRED_INSEAM_MM, PRED_KARYOTYPE, PRED_SITTING_HEIGHT_MM, PRED_STATURE_MM, PRED_WAIST_MM,
    QualiaQuin, SentinelError, ZeroHeapDyadState, audit_sentinel_slice_budget, decode_inline_i64,
    encode_inline_i64, q_hash_str,
};

pub const PRED_KNOWLEDGE_SOURCE_CEILING: QualiaQuin = q_hash_str("q42:knowledge:source_ceiling");
pub const PRED_FACTOR_SYSTEM_TARGET: QualiaQuin = q_hash_str("q42:knowledge:factor_system_target");

#[inline]
pub const fn encode_effect_code(effect: Effect) -> u8 {
    match effect {
        Effect::Adverse => 0,
        Effect::Supportive => 1,
        Effect::Modulating => 2,
    }
}

#[inline]
pub const fn decode_effect_code(code: u8) -> Effect {
    match code {
        1 => Effect::Supportive,
        2 => Effect::Modulating,
        _ => Effect::Adverse,
    }
}

#[inline]
pub const fn encode_evidence_tier(tier: EvidenceTier) -> u8 {
    match tier {
        EvidenceTier::CommunityAnecdotal => 0,
        EvidenceTier::TraditionalUse => 1,
        EvidenceTier::NutritionalData => 2,
        EvidenceTier::Mechanistic => 3,
        EvidenceTier::ClinicalEvidence => 4,
    }
}

#[inline]
pub const fn decode_evidence_tier(code: u8) -> EvidenceTier {
    match code {
        4 => EvidenceTier::ClinicalEvidence,
        3 => EvidenceTier::Mechanistic,
        2 => EvidenceTier::NutritionalData,
        1 => EvidenceTier::TraditionalUse,
        _ => EvidenceTier::CommunityAnecdotal,
    }
}

/// Packs `(effect, evidence, weight_milli, onset_minutes, half_life_minutes)` into 56 bits inside `encode_inline_i64`.
#[inline]
pub const fn pack_factor_target_payload(
    effect: Effect,
    evidence: EvidenceTier,
    weight_milli: u32,
    kinetics: Kinetics,
) -> u64 {
    let eff = (encode_effect_code(effect) as i64) & 0x3;
    let ev = (encode_evidence_tier(evidence) as i64) & 0x7;
    let w = (if weight_milli > 1000 {
        1000
    } else {
        weight_milli
    } as i64)
        & 0x7FF;
    let onset = (if kinetics.onset_minutes > 0xFFFFF {
        0xFFFFF
    } else {
        kinetics.onset_minutes
    } as i64)
        & 0xFFFFF;
    let hl = (if kinetics.half_life_minutes > 0xFFFFF {
        0xFFFFF
    } else {
        kinetics.half_life_minutes
    } as i64)
        & 0xFFFFF;
    let packed = eff | (ev << 2) | (w << 5) | (onset << 16) | (hl << 36);
    encode_inline_i64(packed)
}

#[inline]
pub const fn unpack_factor_target_payload(
    obj: u64,
) -> Option<(Effect, EvidenceTier, u32, Kinetics)> {
    let Some(raw) = decode_inline_i64(obj) else {
        return None;
    };
    if raw < 0 {
        return None;
    }
    let eff = decode_effect_code((raw & 0x3) as u8);
    let ev = decode_evidence_tier(((raw >> 2) & 0x7) as u8);
    let w = ((raw >> 5) & 0x7FF) as u32;
    let onset = ((raw >> 16) & 0xFFFFF) as u32;
    let hl = ((raw >> 36) & 0xFFFFF) as u32;
    Some((
        eff,
        ev,
        w,
        Kinetics {
            onset_minutes: onset,
            half_life_minutes: hl,
        },
    ))
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZeroHeapFactorTargetHit {
    pub system_hash: QualiaQuin,
    pub source_hash: QualiaQuin,
    pub effect: Effect,
    pub capped_evidence: EvidenceTier,
    pub weight_milli: u32,
    pub kinetics: Kinetics,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZeroHeapFactorEventSample {
    pub factor_key_hash: QualiaQuin,
    pub at_minute: i64,
    pub dose_scale_pct: u32,
}

/// Zero-heap evaluator over factor-knowledge `NQuin48` slices inside the 42 MiB Prolog Sentinel.
pub struct KnowledgeQuinSlice<'a> {
    pub quins: &'a [[u64; 6]],
}

impl<'a> KnowledgeQuinSlice<'a> {
    pub fn new(quins: &'a [[u64; 6]]) -> Result<Self, SentinelError> {
        audit_sentinel_slice_budget(quins.len(), 0)?;
        for (index, q) in quins.iter().enumerate() {
            if !NQuin48::verify_parity(q) {
                return Err(SentinelError::ParityMismatch { index });
            }
        }
        Ok(Self { quins })
    }

    /// Returns the registered trust ceiling for `source_hash` (defaults to `CommunityAnecdotal`).
    #[inline]
    pub fn source_trust_ceiling(&self, source_hash: QualiaQuin) -> EvidenceTier {
        for q in self.quins {
            if q[0] == source_hash && q[1] == PRED_KNOWLEDGE_SOURCE_CEILING {
                if let Some(code) = decode_inline_i64(q[2]) {
                    if (0..=4).contains(&code) {
                        return decode_evidence_tier(code as u8);
                    }
                }
            }
        }
        EvidenceTier::CommunityAnecdotal
    }

    /// Zero-heap lookup of all system targets for `factor_key_hash`, enforcing source trust ceilings.
    pub fn lookup_targets(
        &self,
        factor_key_hash: QualiaQuin,
        out_hits: &mut [ZeroHeapFactorTargetHit],
    ) -> Result<usize, SentinelError> {
        let mut count = 0usize;
        for q in self.quins {
            if q[0] != factor_key_hash || q[1] != PRED_FACTOR_SYSTEM_TARGET {
                continue;
            }
            let Some((effect, declared_ev, weight_milli, kinetics)) =
                unpack_factor_target_payload(q[2])
            else {
                continue;
            };
            let ceiling = self.source_trust_ceiling(q[4]);
            let capped_evidence = if declared_ev > ceiling {
                ceiling
            } else {
                declared_ev
            };
            if count >= out_hits.len() {
                return Err(SentinelError::OutputBufferTooSmall);
            }
            out_hits[count] = ZeroHeapFactorTargetHit {
                system_hash: q[3],
                source_hash: q[4],
                effect,
                capped_evidence,
                weight_milli,
                kinetics,
            };
            count += 1;
        }
        Ok(count)
    }

    /// Zero-heap temporal system burden evaluator (`(adverse_milli, supportive_milli, dominant_evidence)`).
    pub fn evaluate_system_load_at(
        &self,
        events: &[ZeroHeapFactorEventSample],
        target_system_hash: QualiaQuin,
        query_minute: i64,
    ) -> Result<(u32, u32, EvidenceTier), SentinelError> {
        let mut adverse = 0u32;
        let mut supportive = 0u32;
        let mut dominant = EvidenceTier::CommunityAnecdotal;
        for ev in events {
            let elapsed = query_minute.saturating_sub(ev.at_minute);
            if elapsed < 0 {
                continue;
            }
            for q in self.quins {
                if q[0] != ev.factor_key_hash
                    || q[1] != PRED_FACTOR_SYSTEM_TARGET
                    || q[3] != target_system_hash
                {
                    continue;
                }
                let Some((effect, declared_ev, base_milli, kinetics)) =
                    unpack_factor_target_payload(q[2])
                else {
                    continue;
                };
                let mag = kinetics.magnitude_at(base_milli, ev.dose_scale_pct, elapsed);
                if mag == 0 {
                    continue;
                }
                let ceiling = self.source_trust_ceiling(q[4]);
                let capped = if declared_ev > ceiling {
                    ceiling
                } else {
                    declared_ev
                };
                if capped > dominant {
                    dominant = capped;
                }
                match effect {
                    Effect::Adverse => adverse = adverse.saturating_add(mag).min(10_000),
                    Effect::Supportive => supportive = supportive.saturating_add(mag).min(10_000),
                    Effect::Modulating => {}
                }
            }
        }
        Ok((adverse, supportive, dominant))
    }
}

/// Encodes `KnowledgeBase` sources and entries into caller-owned `NQuin48` storage without heap allocation.
pub fn compile_knowledge_base_quins(
    kb: &KnowledgeBase,
    context_hash: QualiaQuin,
    out_quins: &mut [[u64; 6]],
) -> Result<usize, SentinelError> {
    let mut cursor = 0usize;
    let mut push = |q: [u64; 6]| -> Result<(), SentinelError> {
        if cursor >= out_quins.len() {
            return Err(SentinelError::OutputBufferTooSmall);
        }
        out_quins[cursor] = q;
        cursor += 1;
        Ok(())
    };
    for src in &kb.sources {
        let s_hash = q_hash_str(src.id.trim());
        let ceil = encode_inline_i64(encode_evidence_tier(src.trust_ceiling) as i64);
        push(
            NQuin48::from_parts(s_hash, PRED_KNOWLEDGE_SOURCE_CEILING, ceil, context_hash, 0)
                .into_raw(),
        )?;
    }
    for entry in kb.iter() {
        let f_hash = q_hash_str(entry.key.trim());
        let src_hash = q_hash_str(entry.provenance.source_id.trim());
        for t in &entry.targets {
            let sys_hash = q_hash_str(system_key(&t.system_id));
            let obj = pack_factor_target_payload(t.effect, t.evidence, t.weight_milli, t.kinetics);
            push(
                NQuin48::from_parts(f_hash, PRED_FACTOR_SYSTEM_TARGET, obj, sys_hash, src_hash)
                    .into_raw(),
            )?;
        }
    }
    audit_sentinel_slice_budget(cursor, 0)?;
    Ok(cursor)
}

/// Encodes `BodyConstitution` measurements, karyotype, absent parts, and multi-lineage context into `out_quins` zero-heap.
pub fn compile_constitution_quins(
    constitution: &BodyConstitution,
    subject_hash: QualiaQuin,
    context_hash: QualiaQuin,
    out_quins: &mut [[u64; 6]],
) -> Result<usize, SentinelError> {
    let mut cursor = 0usize;
    let mut push = |pred: QualiaQuin, obj: QualiaQuin| -> Result<(), SentinelError> {
        if cursor >= out_quins.len() {
            return Err(SentinelError::OutputBufferTooSmall);
        }
        out_quins[cursor] =
            NQuin48::from_parts(subject_hash, pred, obj, context_hash, 0).into_raw();
        cursor += 1;
        Ok(())
    };
    if let Some(model) = constitution.characteristics.anatomy_model() {
        let k_obj = match model {
            AnatomyModel::Female => OBJ_KARYOTYPE_XX,
            AnatomyModel::Male => OBJ_KARYOTYPE_XY,
        };
        push(PRED_KARYOTYPE, k_obj)?;
    }
    if let Some(v) = constitution.measurements.stature_mm {
        push(PRED_STATURE_MM, encode_inline_i64(v as i64))?;
    }
    if let Some(v) = constitution.measurements.sitting_height_mm {
        push(PRED_SITTING_HEIGHT_MM, encode_inline_i64(v as i64))?;
    }
    if let Some(v) = constitution.measurements.inseam_mm {
        push(PRED_INSEAM_MM, encode_inline_i64(v as i64))?;
    }
    if let Some(v) = constitution.measurements.chest_mm {
        push(PRED_CHEST_MM, encode_inline_i64(v as i64))?;
    }
    if let Some(v) = constitution.measurements.waist_mm {
        push(PRED_WAIST_MM, encode_inline_i64(v as i64))?;
    }
    if let Some(v) = constitution.measurements.hip_mm {
        push(PRED_HIP_MM, encode_inline_i64(v as i64))?;
    }
    if let Some(v) = constitution.characteristics.age_months {
        push(PRED_AGE_MONTHS, encode_inline_i64(v as i64))?;
    }
    for absent in &constitution.attributes.absent {
        push(PRED_ABSENT_PART, q_hash_str(absent.key.trim()))?;
    }
    for eth in &constitution.knowledge.ethnicities {
        push(PRED_ETHNICITY_AFFILIATION, q_hash_str(eth.token.trim()))?;
    }
    for anc in &constitution.knowledge.genetic_ancestry {
        push(PRED_IMPORTED_ANCESTRY, q_hash_str(anc.token.trim()))?;
    }
    audit_sentinel_slice_budget(cursor, 0)?;
    Ok(cursor)
}

/// Encodes `KnowledgeContextEdge` pack entries into `AdmixtureEdgeQuin` caller slices zero-heap.
pub fn compile_context_pack_edges(
    pack: &[KnowledgeContextEdge],
    superseding_biomarker_by_topic: &[(QualiaQuin, QualiaQuin)],
    out_edges: &mut [AdmixtureEdgeQuin],
) -> Result<usize, SentinelError> {
    let mut cursor = 0usize;
    for edge in pack {
        let topic_hash = q_hash_str(edge.topic.trim());
        let biomarker_hash = superseding_biomarker_by_topic
            .iter()
            .find(|&&(th, _)| th == topic_hash)
            .map(|&(_, bh)| bh)
            .unwrap_or(0);
        let kind_code = match edge.kind {
            ContextEdgeKind::Prevalence => 1,
            ContextEdgeKind::Pharmacology => 2,
            ContextEdgeKind::Screening => 3,
        };
        for tok in &edge.context_tokens {
            if cursor >= out_edges.len() {
                return Err(SentinelError::OutputBufferTooSmall);
            }
            out_edges[cursor] = AdmixtureEdgeQuin {
                lineage_hash: q_hash_str(tok.trim()),
                topic_hash,
                superseding_biomarker_hash: biomarker_hash,
                kind_code,
            };
            cursor += 1;
        }
    }
    Ok(cursor)
}

/// Validates `MaternalFetalDyad` zero-heap, writes `NQuin48` dyad facts into `out_quins`, and builds `ZeroHeapDyadState`.
#[allow(clippy::too_many_arguments)]
pub fn compile_dyad_quins(
    dyad: &MaternalFetalDyad,
    radial_d_min: f32,
    radial_d_max: f32,
    cavity_sdf_phi: f32,
    klod_tier: u8,
    ssm_mode_weights: [f32; 8],
    context_hash: QualiaQuin,
    out_quins: &mut [[u64; 6]],
) -> Result<(ZeroHeapDyadState, usize), SentinelError> {
    if dyad.validate().is_err() {
        return Err(SentinelError::InvalidDyadInvariant);
    }
    if out_quins.len() < 6 {
        return Err(SentinelError::OutputBufferTooSmall);
    }
    let mat_hash = q_hash_str(dyad.maternal.principal.did.trim());
    let child_hash = q_hash_str(dyad.child.pairwise_did.trim());
    let ovum_hash = dyad
        .child
        .parentage
        .ovum_source
        .known()
        .map(|p| q_hash_str(p.did.trim()))
        .unwrap_or(0);
    let sperm_hash = dyad
        .child
        .parentage
        .sperm_source
        .known()
        .map(|p| q_hash_str(p.did.trim()))
        .unwrap_or(0);
    let tri_code: i64 = match dyad.trimester() {
        Some(Trimester::First) => 1,
        Some(Trimester::Second) => 2,
        Some(Trimester::Third) => 3,
        None => return Err(SentinelError::InvalidDyadInvariant),
    };
    let d_min_milli = (radial_d_min * 1000.0).round() as i64;
    let d_max_milli = (radial_d_max * 1000.0).round() as i64;
    let phi_micro = (cavity_sdf_phi * 1_000_000.0).round() as i64;
    let rows = [
        (PRED_DYAD_GESTATIONAL_DAYS, dyad.gestational_age_days as i64),
        (PRED_DYAD_TRIMESTER, tri_code),
        (PRED_DYAD_KLOD_TIER, klod_tier as i64),
        (PRED_DYAD_RADIAL_D_MIN_MILLI, d_min_milli),
        (PRED_DYAD_RADIAL_D_MAX_MILLI, d_max_milli),
        (PRED_DYAD_CAVITY_PHI_MICRO, phi_micro),
    ];
    for (idx, (pred, val)) in rows.into_iter().enumerate() {
        out_quins[idx] =
            NQuin48::from_parts(child_hash, pred, encode_inline_i64(val), context_hash, 0)
                .into_raw();
    }
    let state = ZeroHeapDyadState::from_quin_slice(
        mat_hash,
        child_hash,
        ovum_hash,
        sperm_hash,
        ssm_mode_weights,
        &out_quins[..6],
    )?;
    Ok((state, 6))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anatomy::constitution::{AbsenceReason, AbsentPart};
    use crate::anatomy::dyad::{
        EmergingChild, InterfaceKind, MaternalBody, Parentage, PrincipalRef, Progenitor,
        RightsStage, SocialRightsThreshold,
    };
    use crate::anatomy::factor::FactorKind;
    use crate::anatomy::knowledge::{FactorKnowledge, KnowledgeSource, Provenance};
    use crate::anatomy::knowledge_context::{
        AncestryRecord, EthnicityAffiliation, illustrative_context_pack,
    };
    use crate::anatomy::model::Karyotype;
    use crate::anatomy::physiology::{PhysiologicalState, ReproductiveState};
    use crate::anatomy::zero_heap_sentinel::tests::assert_zero_alloc;
    use crate::anatomy::zero_heap_sentinel::{
        AdmixtureConsiderationHit, ConstitutionQuinSlice, PRED_DIRECT_BIOMARKER,
        SubjectAdmixtureKnowledgeSlice,
    };

    #[test]
    fn knowledge_constitution_context_and_dyad_compile_and_evaluate_zero_heap() {
        // Cold setup (outside hot-path measurement)
        let mut kb = KnowledgeBase::new();
        kb.register_source(KnowledgeSource::new(
            "anecdote-blog",
            "Blog",
            EvidenceTier::CommunityAnecdotal,
        ));
        kb.register_source(KnowledgeSource::new(
            "clinical-ref",
            "Guideline",
            EvidenceTier::ClinicalEvidence,
        ));
        let overclaimed = FactorKnowledge::new(
            "herb:test-tonic",
            FactorKind::Herb,
            "Tonic",
            Provenance {
                source_id: "anecdote-blog".into(),
                source_title: "Blog".into(),
                citation: None,
                imported_at: None,
            },
        )
        .targeting(
            "hepatic",
            Effect::Supportive,
            EvidenceTier::ClinicalEvidence,
            400,
            Kinetics::new(30, 120),
        );
        let alcohol = FactorKnowledge::new(
            "food:ethanol",
            FactorKind::Food,
            "Ethanol",
            Provenance {
                source_id: "clinical-ref".into(),
                source_title: "Guideline".into(),
                citation: None,
                imported_at: None,
            },
        )
        .targeting(
            "hepatic",
            Effect::Adverse,
            EvidenceTier::ClinicalEvidence,
            600,
            Kinetics::new(20, 180),
        );
        kb.insert(overclaimed);
        kb.insert(alcohol);

        let mut body = BodyConstitution::default();
        body.characteristics.karyotype = Some(Karyotype::Xx);
        body.characteristics.age_months = Some(360);
        body.measurements.stature_mm = Some(1700);
        body.measurements.sitting_height_mm = Some(890);
        body.measurements.waist_mm = Some(760);
        body.attributes.absent.push(AbsentPart {
            key: "appendix".into(),
            reason: AbsenceReason::Surgical,
        });
        body.knowledge
            .ethnicities
            .push(EthnicityAffiliation::declared("Mediterranean").unwrap());
        body.knowledge
            .genetic_ancestry
            .push(AncestryRecord::from_import("Han Chinese", "lab-vcf").unwrap());
        let expected_fit = body.fit();

        let pack = illustrative_context_pack();
        let dyad = MaternalFetalDyad {
            maternal: MaternalBody {
                principal: PrincipalRef::new("did:wf:mother-1"),
                state: PhysiologicalState::Reproductive(ReproductiveState::Pregnant(
                    Trimester::Third,
                )),
            },
            child: EmergingChild {
                pairwise_did: "did:wf:child-pairwise-9".into(),
                parentage: Parentage {
                    ovum_source: Progenitor::Known(PrincipalRef::new("did:wf:mother-1")),
                    sperm_source: Progenitor::Donor,
                    intended_parents: vec![PrincipalRef::new("did:wf:co-parent-2")],
                },
                rights_stage: RightsStage::EmergingInGestation,
            },
            gestational_age_days: 224,
            carnegie_stage: None,
            interface: InterfaceKind::Placenta,
            social_rights_threshold: SocialRightsThreshold::Undecided,
        };

        let (subj, ctx) = (
            q_hash_str("did:wf:subject-1"),
            q_hash_str("urn:qualia:sanctuary"),
        );
        let g6pd_marker = q_hash_str("loinc:g6pd-activity");
        let topic_biomarkers = [(q_hash_str("g6pd"), g6pd_marker)];

        assert_zero_alloc(|| {
            // 1. KnowledgeBase -> NQuin48 + zero-heap trust-ceiling & temporal evaluation
            let mut kb_quins = [[0u64; 6]; 16];
            let kb_n = compile_knowledge_base_quins(&kb, ctx, &mut kb_quins).unwrap();
            let kb_slice = KnowledgeQuinSlice::new(&kb_quins[..kb_n]).unwrap();
            let mut f_hits = [ZeroHeapFactorTargetHit {
                system_hash: 0,
                source_hash: 0,
                effect: Effect::Adverse,
                capped_evidence: EvidenceTier::CommunityAnecdotal,
                weight_milli: 0,
                kinetics: Kinetics::CHRONIC,
            }; 4];
            let nh = kb_slice
                .lookup_targets(q_hash_str("herb:test-tonic"), &mut f_hits)
                .unwrap();
            assert_eq!(nh, 1);
            assert_eq!(f_hits[0].capped_evidence, EvidenceTier::CommunityAnecdotal);

            let evs = [
                ZeroHeapFactorEventSample {
                    factor_key_hash: q_hash_str("food:ethanol"),
                    at_minute: 0,
                    dose_scale_pct: 100,
                },
                ZeroHeapFactorEventSample {
                    factor_key_hash: q_hash_str("herb:test-tonic"),
                    at_minute: 0,
                    dose_scale_pct: 100,
                },
            ];
            let (adv, sup, dom) = kb_slice
                .evaluate_system_load_at(&evs, q_hash_str("hepatic"), 20)
                .unwrap();
            assert_eq!((adv, sup, dom), (600, 266, EvidenceTier::ClinicalEvidence));

            // 2. BodyConstitution + SubjectKnowledgeContext -> NQuin48 + zero-heap fit & admixture union
            let mut c_quins = [[0u64; 6]; 24];
            let mut cn = compile_constitution_quins(&body, subj, ctx, &mut c_quins).unwrap();
            c_quins[cn] = NQuin48::from_parts(
                subj,
                PRED_DIRECT_BIOMARKER,
                encode_inline_i64(9800),
                g6pd_marker,
                0,
            )
            .into_raw();
            cn += 1;

            let c_slice = ConstitutionQuinSlice::new(subj, &c_quins[..cn]).unwrap();
            let mut hidden = [0u64; 4];
            let (zh_fit, h_cnt) = c_slice.evaluate_fit(&mut hidden).unwrap();
            assert!((zh_fit.stature_scale - expected_fit.stature_scale).abs() < 1e-6);
            assert!((zh_fit.torso_scale_y - expected_fit.torso_scale_y).abs() < 1e-6);
            assert!((zh_fit.waist_radial - expected_fit.waist_radial).abs() < 1e-6);
            assert_eq!(h_cnt, 1);

            let mut edge_buf = [AdmixtureEdgeQuin {
                lineage_hash: 0,
                topic_hash: 0,
                superseding_biomarker_hash: 0,
                kind_code: 0,
            }; 32];
            let en = compile_context_pack_edges(&pack, &topic_biomarkers, &mut edge_buf).unwrap();
            let adm_slice = SubjectAdmixtureKnowledgeSlice::new(subj, &c_quins[..cn]).unwrap();
            let mut a_hits = [AdmixtureConsiderationHit {
                lineage_hash: 0,
                topic_hash: 0,
                kind_code: 0,
                superseded_by_direct_measurement: false,
                direct_biomarker_value_milli: 0,
            }; 16];
            let ah_n = adm_slice
                .evaluate_admixture_union(&edge_buf[..en], &mut a_hits)
                .unwrap();
            assert!(ah_n >= 2);
            assert!(
                a_hits[..ah_n]
                    .iter()
                    .any(|h| h.topic_hash == q_hash_str("g6pd")
                        && h.superseded_by_direct_measurement)
            );

            // 3. MaternalFetalDyad -> zero-heap validate + NQuin48 + ZeroHeapDyadState
            let mut d_quins = [[0u64; 6]; 8];
            let (d_state, dn) =
                compile_dyad_quins(&dyad, 0.08, 0.75, -0.025, 1, [0.05; 8], ctx, &mut d_quins)
                    .unwrap();
            assert_eq!(
                (dn, d_state.trimester, d_state.gestational_age_days),
                (6, 3, 224)
            );
        });
    }
}
