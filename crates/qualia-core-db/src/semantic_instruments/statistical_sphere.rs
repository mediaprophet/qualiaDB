//! Statistical Sphere Semantic Instruments (`si:` × `qb:` × `obs:ObserverStandpoint`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn
//! License: CC BY-NC-ND 4.0 (https://creativecommons.org/licenses/by-nc-nd/4.0/)
//!
//! Enables specialists and everyday users to author and execute bounded logical
//! considerations over immutable `.q42` statistical observation slices under an
//! explicit `ObserverStandpoint`, emitting verifiable `StatisticalExecutionReceipt`s
//! and plural coexisting `StatisticalResultClaim`s (`INT-AX-1..5`, `STAT-AX-2`).

use crate::q_hash;
use crate::query::sdmx_cube::{
    filter_by_observer_standpoint, ConfidentialityMark, ObserverStandpoint, SdmxObservationV2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatisticalMethodKind {
    N3LogicThreshold,
    ShaclQualityGate,
    RivalCompositeModel,
    ConcordanceTransfer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatisticalEvalOutcome {
    Evaluated,
    FailClosedMissingInputs,
    FailClosedEditionMismatch,
    FailClosedProhibitedPersonPivot,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatisticalInstrumentSpec {
    pub instrument_id: String,
    pub release_id: String,
    pub entry_point: String,
    pub author_agent: String,
    pub method_kind: StatisticalMethodKind,
    /// Required spatial edition hash (`0` = edition-agnostic).
    pub required_spatial_edition_hash: u64,
    /// Minimum fraction of matched observations that must be non-suppressed (0.0..=1.0).
    pub min_public_ratio: f64,
    /// Weight or threshold parameter for the model/rule.
    pub parameter: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatisticalExecutionReceipt {
    pub receipt_id: u64,
    pub instrument_release_id: String,
    pub entry_point: String,
    pub input_commitment: u64,
    pub output_commitment: u64,
    pub standpoint: ObserverStandpoint,
    pub matched_observations: usize,
    pub suppressed_observations: usize,
    pub outcome: StatisticalEvalOutcome,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatisticalResultClaim {
    pub claim_id: u64,
    pub receipt_id: u64,
    pub instrument_release_id: String,
    pub computed_metric: f64,
    pub threshold_triggered: bool,
    pub epistemic_certainty: f32,
    pub summary: String,
}

/// Evaluate a bounded statistical Semantic Instrument over an immutable observation slice
/// under an explicit `ObserverStandpoint`.
///
/// Enforces:
/// - `STAT-AX-2` / `INT-AX-5`: halts fail-closed if `target_is_natural_person == true`.
/// - `INT-AX-4`: halts fail-closed on spatial edition mismatch or insufficient non-suppressed inputs.
/// - `INT-AX-9`: never mutates `observations`.
pub fn evaluate_statistical_instrument(
    spec: &StatisticalInstrumentSpec,
    observations: &[SdmxObservationV2],
    standpoint: &ObserverStandpoint,
    target_is_natural_person: bool,
) -> (StatisticalExecutionReceipt, Option<StatisticalResultClaim>) {
    let rel_hash = q_hash(&spec.release_id);
    let ep_hash = q_hash(&spec.entry_point);

    let make_fail = |outcome: StatisticalEvalOutcome, matched: usize, suppressed: usize| {
        let receipt_id = rel_hash ^ ep_hash.rotate_left(11) ^ (outcome as u64).rotate_left(23);
        (
            StatisticalExecutionReceipt {
                receipt_id,
                instrument_release_id: spec.release_id.clone(),
                entry_point: spec.entry_point.clone(),
                input_commitment: 0,
                output_commitment: 0,
                standpoint: *standpoint,
                matched_observations: matched,
                suppressed_observations: suppressed,
                outcome,
            },
            None,
        )
    };

    // 1. Prohibited ecological-fallacy / person-pivot guard (STAT-AX-2)
    if target_is_natural_person {
        return make_fail(StatisticalEvalOutcome::FailClosedProhibitedPersonPivot, 0, 0);
    }

    // 2. Spatial edition applicability guard (INT-AX-4)
    if spec.required_spatial_edition_hash != 0
        && standpoint.spatial_edition_hash != spec.required_spatial_edition_hash
    {
        return make_fail(StatisticalEvalOutcome::FailClosedEditionMismatch, 0, 0);
    }

    // 3. Filter immutable observations strictly under ObserverStandpoint
    let mut filtered = vec![SdmxObservationV2::default(); observations.len().max(1)];
    let (matched, _) = filter_by_observer_standpoint(observations, standpoint, &mut filtered);
    if matched == 0 {
        return make_fail(StatisticalEvalOutcome::FailClosedMissingInputs, 0, 0);
    }

    let mut input_commitment = rel_hash ^ (standpoint.observed_start_unix as u64);
    let mut suppressed = 0usize;
    let mut usable_sum = 0.0f64;
    let mut usable_count = 0usize;
    let mut certainty_sum = 0.0f32;

    for obs in &filtered[..matched] {
        input_commitment ^= obs.observation_id.rotate_left(7);
        if obs.confidentiality == ConfidentialityMark::SuppressedForPrivacy {
            suppressed += 1;
        } else {
            usable_sum += obs.measure_value;
            usable_count += 1;
            certainty_sum += obs.confidentiality.epistemic_certainty();
        }
    }

    let public_ratio = usable_count as f64 / matched as f64;
    if usable_count == 0 || public_ratio < spec.min_public_ratio {
        return make_fail(
            StatisticalEvalOutcome::FailClosedMissingInputs,
            matched,
            suppressed,
        );
    }

    let mean = usable_sum / usable_count as f64;
    let (computed_metric, threshold_triggered, summary) = match spec.method_kind {
        StatisticalMethodKind::N3LogicThreshold => {
            let triggered = mean >= spec.parameter;
            (
                mean,
                triggered,
                format!("N3 threshold evaluation: mean={mean:.2} vs limit={:.2}", spec.parameter),
            )
        }
        StatisticalMethodKind::ShaclQualityGate => {
            let passed = public_ratio >= spec.min_public_ratio;
            (
                public_ratio,
                passed,
                format!("SHACL data-quality gate: usable_ratio={public_ratio:.2}"),
            )
        }
        StatisticalMethodKind::RivalCompositeModel => {
            let weighted = mean * spec.parameter;
            (
                weighted,
                weighted >= 100.0,
                format!("Composite model (weight={:.3}): index={weighted:.2}", spec.parameter),
            )
        }
        StatisticalMethodKind::ConcordanceTransfer => {
            let allocated = usable_sum * spec.parameter;
            (
                allocated,
                false,
                format!("Concorded transfer (allocation={:.3}): value={allocated:.2}", spec.parameter),
            )
        }
    };

    let output_commitment =
        input_commitment ^ computed_metric.to_bits().rotate_left(13) ^ ep_hash.rotate_left(29);
    let receipt_id = rel_hash ^ input_commitment.rotate_left(5) ^ output_commitment.rotate_left(19);
    let claim_id = receipt_id ^ q_hash(&summary).rotate_left(9);
    let epistemic_certainty = (certainty_sum / usable_count as f32).clamp(0.0, 1.0);

    let receipt = StatisticalExecutionReceipt {
        receipt_id,
        instrument_release_id: spec.release_id.clone(),
        entry_point: spec.entry_point.clone(),
        input_commitment,
        output_commitment,
        standpoint: *standpoint,
        matched_observations: matched,
        suppressed_observations: suppressed,
        outcome: StatisticalEvalOutcome::Evaluated,
    };

    let claim = StatisticalResultClaim {
        claim_id,
        receipt_id,
        instrument_release_id: spec.release_id.clone(),
        computed_metric,
        threshold_triggered,
        epistemic_certainty,
        summary,
    };

    (receipt, Some(claim))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::sdmx_cube::{civil_to_unix_secs, parse_sdmx_csv_v2_into};

    fn sample_abs_slice() -> Vec<SdmxObservationV2> {
        let csv = concat!(
            "DATAFLOW,MEASURE,REGION_TYPE,ASGS_2021,FREQ,TIME_PERIOD,OBS_VALUE,UNIT_MEASURE,OBS_STATUS\n",
            "ABS:ABS_ANNUAL_ERP_ASGS2021(1.2.0),ERP,SA2,801051053,A,2024,5210,PSNS,F\n",
            "ABS:ABS_ANNUAL_ERP_ASGS2021(1.2.0),ERP,SA2,801051055,A,2024,4547,PSNS,F\n"
        );
        let mut buf = [SdmxObservationV2::default(); 4];
        let n = parse_sdmx_csv_v2_into(csv, "ASGS_2021", civil_to_unix_secs(2025, 3, 27), &mut buf);
        buf[..n].to_vec()
    }

    #[test]
    fn rival_instruments_produce_coexisting_claims_and_distinct_receipts() {
        let slice = sample_abs_slice();
        let sp = ObserverStandpoint::new(
            civil_to_unix_secs(2024, 1, 1),
            civil_to_unix_secs(2024, 12, 31) + 86399,
            civil_to_unix_secs(2026, 12, 6),
            q_hash("ASGS_2021"),
        );

        let inst_b = StatisticalInstrumentSpec {
            instrument_id: "https://ns.webizen.org/si/housing-stress-model-a".into(),
            release_id: "https://ns.webizen.org/si/housing-stress-model-a/1.0.0".into(),
            entry_point: "assess".into(),
            author_agent: "did:webizen:specialist-a".into(),
            method_kind: StatisticalMethodKind::RivalCompositeModel,
            required_spatial_edition_hash: q_hash("ASGS_2021"),
            min_public_ratio: 0.8,
            parameter: 0.025,
        };
        let inst_b_prime = StatisticalInstrumentSpec {
            instrument_id: "https://ns.webizen.org/si/housing-stress-model-b".into(),
            release_id: "https://ns.webizen.org/si/housing-stress-model-b/1.0.0".into(),
            entry_point: "assess".into(),
            author_agent: "did:webizen:community-b".into(),
            method_kind: StatisticalMethodKind::RivalCompositeModel,
            required_spatial_edition_hash: q_hash("ASGS_2021"),
            min_public_ratio: 0.8,
            parameter: 0.032,
        };

        let (r1, c1) = evaluate_statistical_instrument(&inst_b, &slice, &sp, false);
        let (r2, c2) = evaluate_statistical_instrument(&inst_b_prime, &slice, &sp, false);

        assert_eq!(r1.outcome, StatisticalEvalOutcome::Evaluated);
        assert_eq!(r2.outcome, StatisticalEvalOutcome::Evaluated);
        assert_ne!(r1.receipt_id, r2.receipt_id);
        let c1 = c1.expect("claim 1");
        let c2 = c2.expect("claim 2");
        assert_ne!(c1.claim_id, c2.claim_id);
        assert!((c1.computed_metric - c2.computed_metric).abs() > 1.0);
    }

    #[test]
    fn fail_closed_on_person_pivot_and_edition_mismatch() {
        let slice = sample_abs_slice();
        let sp_2021 = ObserverStandpoint::new(
            civil_to_unix_secs(2024, 1, 1),
            civil_to_unix_secs(2024, 12, 31) + 86399,
            civil_to_unix_secs(2026, 12, 6),
            q_hash("ASGS_2021"),
        );
        let spec = StatisticalInstrumentSpec {
            instrument_id: "https://ns.webizen.org/si/regional-threshold".into(),
            release_id: "https://ns.webizen.org/si/regional-threshold/1.0.0".into(),
            entry_point: "assess".into(),
            author_agent: "did:webizen:analyst".into(),
            method_kind: StatisticalMethodKind::N3LogicThreshold,
            required_spatial_edition_hash: q_hash("ASGS_2021"),
            min_public_ratio: 0.8,
            parameter: 4000.0,
        };

        // Prohibited population-to-person pivot (STAT-AX-2)
        let (r_person, c_person) = evaluate_statistical_instrument(&spec, &slice, &sp_2021, true);
        assert_eq!(r_person.outcome, StatisticalEvalOutcome::FailClosedProhibitedPersonPivot);
        assert!(c_person.is_none());

        // Edition mismatch (ASGS_2016 standpoint vs ASGS_2021 required instrument)
        let sp_2016 = ObserverStandpoint::new(
            civil_to_unix_secs(2016, 1, 1),
            civil_to_unix_secs(2016, 12, 31) + 86399,
            civil_to_unix_secs(2026, 12, 6),
            q_hash("ASGS_2016"),
        );
        let (r_ed, c_ed) = evaluate_statistical_instrument(&spec, &slice, &sp_2016, false);
        assert_eq!(r_ed.outcome, StatisticalEvalOutcome::FailClosedEditionMismatch);
        assert!(c_ed.is_none());
    }
}
