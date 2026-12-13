use crate::NQuin;

use super::types::{
    AudienceProportionalityClaim, CausalConceptNode, CharacterConsentClaim, EpistemicTrack,
    FLICKS_PER_SECOND, MAX_CONCEPT_DAG_NODES, SENTINEL_42MIB_BYTES, ShotAuditRecord,
    StoryBibleAuditVerdict, StoryBibleViolation, StoryViolationCode, StyleEmfClaim,
    pack_story_shot_quins,
};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct StoryProjectAuditInput<'a> {
    pub project_did_hash: u64,
    pub flick_rate_per_second: u64,
    pub active_arena_bytes: usize,
    pub concepts: &'a [CausalConceptNode],
    pub characters: &'a [CharacterConsentClaim],
    pub styles: &'a [StyleEmfClaim],
    pub audiences: &'a [AudienceProportionalityClaim],
    pub shots: &'a [ShotAuditRecord],
}

#[inline]
fn push_violation(
    out: &mut [StoryBibleViolation],
    count: &mut usize,
    code: StoryViolationCode,
    subject_did_hash: u64,
) {
    if *count < out.len() {
        out[*count] = StoryBibleViolation {
            code,
            subject_did_hash,
        };
    }
    *count += 1;
}

/// Iterative fixed-stack (`64`-bit) transitive Sanctuary taint & cycle closure over `CausalConceptNode`s.
fn compute_concept_taint_and_cycle_mask(concepts: &[CausalConceptNode]) -> (u64, Option<u64>) {
    let n = concepts.len().min(MAX_CONCEPT_DAG_NODES);
    let mut tainted_mask: u64 = 0;
    for (i, node) in concepts.iter().take(n).enumerate() {
        if node.sanctuary_tainted_local_only {
            tainted_mask |= 1u64 << i;
        }
        if ((node.parent_mask_u64 >> i) & 1) == 1 {
            return (tainted_mask, Some(node.node_did_hash));
        }
    }

    // Bounded Bellman-Ford / Warshall fixed-point propagation (non-recursive, max 64 iterations)
    let mut ancestor_masks = [0u64; MAX_CONCEPT_DAG_NODES];
    for i in 0..n {
        ancestor_masks[i] = concepts[i].parent_mask_u64;
    }

    for _ in 0..n {
        let mut changed = false;
        for i in 0..n {
            let mut expanded = ancestor_masks[i];
            let mut p_bits = expanded;
            while p_bits != 0 {
                let p_idx = p_bits.trailing_zeros() as usize;
                p_bits &= p_bits - 1;
                if p_idx < n {
                    expanded |= ancestor_masks[p_idx];
                }
            }
            if ((expanded >> i) & 1) == 1 {
                return (tainted_mask, Some(concepts[i].node_did_hash));
            }
            if expanded != ancestor_masks[i] {
                ancestor_masks[i] = expanded;
                changed = true;
            }
            if (expanded & tainted_mask) != 0 {
                tainted_mask |= 1u64 << i;
            }
        }
        if !changed {
            break;
        }
    }

    (tainted_mask, None)
}

/// Tier-1 Mandatory Zero-Heap 42 MiB Prolog Sentinel Story Bible, Consent, Proportionality & Taint Auditor.
///
/// Allocates **0 bytes** on the heap: all state resides in fixed stack registers/arrays and writes into
/// caller-owned `out_violations` and `out_quins` slices.
pub fn audit_story_bible_zero_heap(
    input: &StoryProjectAuditInput<'_>,
    out_violations: &mut [StoryBibleViolation],
    out_quins: &mut [NQuin],
) -> StoryBibleAuditVerdict {
    let mut v_count = 0usize;

    // 1. 42 MiB Prolog Sentinel memory ceiling check
    let working_bytes = input
        .active_arena_bytes
        .saturating_add(core::mem::size_of_val(input.concepts))
        .saturating_add(core::mem::size_of_val(input.characters))
        .saturating_add(core::mem::size_of_val(input.styles))
        .saturating_add(core::mem::size_of_val(input.audiences))
        .saturating_add(core::mem::size_of_val(input.shots));
    if working_bytes > SENTINEL_42MIB_BYTES {
        push_violation(
            out_violations,
            &mut v_count,
            StoryViolationCode::SentinelArenaBudgetExceeded,
            input.project_did_hash,
        );
    }

    if input.flick_rate_per_second != FLICKS_PER_SECOND {
        push_violation(
            out_violations,
            &mut v_count,
            StoryViolationCode::InvalidFlickRateOrZeroDuration,
            input.project_did_hash,
        );
    }

    // 2. Causal Concept DAG chain-of-title, empirical grounding, cycle check, and transitive Sanctuary taint
    let n_concepts = input.concepts.len().min(MAX_CONCEPT_DAG_NODES);
    let mut mandatory_causal_mask: u64 = 0;
    let mut quantitative_mask: u64 = 0;

    for (idx, node) in input.concepts.iter().take(n_concepts).enumerate() {
        if !node.license.is_admitted_for_story_production() {
            push_violation(
                out_violations,
                &mut v_count,
                StoryViolationCode::CopyleftOrUnattributedSourceRejected,
                node.node_did_hash,
            );
        }
        if node.track == EpistemicTrack::Empirical && !node.has_primary_citation {
            push_violation(
                out_violations,
                &mut v_count,
                StoryViolationCode::EmpiricalClaimMissingPrimaryCitation,
                node.node_did_hash,
            );
        }
        if node.mandatory_core_causal {
            mandatory_causal_mask |= 1u64 << idx;
        }
        if node.quantitative_claim {
            quantitative_mask |= 1u64 << idx;
        }
    }

    let (tainted_concept_mask, maybe_cycle_subject) =
        compute_concept_taint_and_cycle_mask(input.concepts);
    if let Some(cycle_did) = maybe_cycle_subject {
        push_violation(
            out_violations,
            &mut v_count,
            StoryViolationCode::CausalConceptDagCycleDetected,
            cycle_did,
        );
    }

    // 3. Living NaturalPerson dignity guard (zero owl:Thing / PhysicalArtifact) & QECP dual-signature consent
    for ch in input.characters {
        if ch.depicts_living_natural_person {
            if ch.typed_as_owl_thing_or_artifact {
                push_violation(
                    out_violations,
                    &mut v_count,
                    StoryViolationCode::LivingPersonTypedAsOwlThingOrArtifact,
                    ch.character_did_hash,
                );
            }
            if !ch.qecp_ed25519_verified || !ch.qecp_ml_dsa_87_verified {
                push_violation(
                    out_violations,
                    &mut v_count,
                    StoryViolationCode::MissingOrSingleAlgoQecpVoiceConsent,
                    ch.character_did_hash,
                );
            }
            if ch.consent_revoked || ch.consent_scope_project_did_hash != input.project_did_hash {
                push_violation(
                    out_violations,
                    &mut v_count,
                    StoryViolationCode::RevokedOrOutOfScopeVoiceConsent,
                    ch.character_did_hash,
                );
            }
        }
    }

    // 4. Parametric .emf Style Bible validation (prohibits empirical RGB hex truth)
    for st in input.styles {
        if st.uses_legacy_hex_color_truth
            || st.emf_profile_uri_hash == 0
            || !st.schema134_biophysical_valid
        {
            push_violation(
                out_violations,
                &mut v_count,
                StoryViolationCode::LegacyHexColorTruthRejectedUseEmf,
                st.style_did_hash,
            );
        }
        if st.key_illuminant_kelvin < 1500 || st.key_illuminant_kelvin > 25_000 {
            push_violation(
                out_violations,
                &mut v_count,
                StoryViolationCode::InvalidIlluminantKelvinBounds,
                st.style_did_hash,
            );
        }
    }

    // 5. 5-Axis Audience Adaptation Proportionality & < 3.0 Hz Harding duty-of-care check
    for aud in input.audiences {
        let (min_wpm, max_wpm, min_q_pm, max_q_pm, max_flash_mhz) = aud.preset.shacl_bounds();
        if aud.max_flash_millihz > max_flash_mhz || aud.max_flash_millihz >= 3000 {
            push_violation(
                out_violations,
                &mut v_count,
                StoryViolationCode::HardingFlashDutyOfCareExceeded3Hz,
                input.project_did_hash,
            );
        }
        if (aud.retained_concept_mask_u64 & mandatory_causal_mask) != mandatory_causal_mask {
            push_violation(
                out_violations,
                &mut v_count,
                StoryViolationCode::AudienceMissingMandatoryCausalNode,
                input.project_did_hash,
            );
        }
        let retained_total = aud.retained_concept_mask_u64.count_ones().max(1);
        let retained_quant = (aud.retained_concept_mask_u64 & quantitative_mask).count_ones();
        let quant_permille = ((retained_quant * 1000) / retained_total) as u16;
        if aud.pacing_wpm < min_wpm
            || aud.pacing_wpm > max_wpm
            || quant_permille < min_q_pm
            || quant_permille > max_q_pm
        {
            push_violation(
                out_violations,
                &mut v_count,
                StoryViolationCode::AudiencePacingOrQuantRatioOutOfBounds,
                input.project_did_hash,
            );
        }
    }

    // 6. Flick-exact Shot Timeline, 180-deg Line-of-Action, and Sanctuary Zero-Burst Gate
    let mut cursor_flick: u64 = 0;
    let mut total_duration_flicks: u64 = 0;
    let mut tainted_shot_mask: u64 = 0;

    for (idx, shot) in input.shots.iter().enumerate() {
        if shot.duration_flicks == 0 {
            push_violation(
                out_violations,
                &mut v_count,
                StoryViolationCode::InvalidFlickRateOrZeroDuration,
                shot.shot_did_hash,
            );
        }
        if idx > 0 && shot.start_flick < cursor_flick {
            push_violation(
                out_violations,
                &mut v_count,
                StoryViolationCode::NonMonotonicShotTimelineOverlap,
                shot.shot_did_hash,
            );
        }
        cursor_flick = shot.start_flick.saturating_add(shot.duration_flicks);
        total_duration_flicks = total_duration_flicks.saturating_add(shot.duration_flicks);

        if !shot.line_of_action_180_valid {
            push_violation(
                out_violations,
                &mut v_count,
                StoryViolationCode::LineOfAction180AxisViolation,
                shot.shot_did_hash,
            );
        }

        let is_tainted = shot.direct_sanctuary_taint
            || ((shot.concept_source_mask_u64 & tainted_concept_mask) != 0);
        if is_tainted && idx < 64 {
            tainted_shot_mask |= 1u64 << idx;
        }
        if is_tainted && shot.requests_external_cloud_burst {
            push_violation(
                out_violations,
                &mut v_count,
                StoryViolationCode::SanctuaryTaintedExternalBurstForbidden,
                shot.shot_did_hash,
            );
        }
    }

    let emitted_quin_count = if v_count == 0 {
        pack_story_shot_quins(
            input.project_did_hash,
            input.shots,
            tainted_shot_mask,
            out_quins,
        )
    } else {
        0
    };

    StoryBibleAuditVerdict {
        admitted: v_count == 0,
        violation_count: v_count,
        tainted_shot_mask_u64: tainted_shot_mask,
        total_duration_flicks,
        emitted_quin_count,
    }
}
