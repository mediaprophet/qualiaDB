//! Extended core logic modality dispatchers for `evaluate_modality`.
//!
//! Covers canonical modality normalization (all 42 `LOGIC_MODALITY_SHAPES` names
//! and snake_case aliases) plus the 13 core modalities beyond the original 8.

use super::*;

/// Normalize a modality name or `LOGIC_MODALITY_SHAPES` identifier (with or
/// without `q42:` prefix) to its canonical dispatch key.
pub(super) fn normalize_modality(raw: &str) -> &str {
    let s = raw.strip_prefix("q42:").unwrap_or(raw);
    match s {
        // ── 21 core modalities ───────────────────────────────────────────────
        "deontic" | "DeonticConfigurationShape" | "DeonticConfiguration" => "deontic",
        "epistemic" | "EpistemicConfigurationShape" | "EpistemicConfiguration" => "epistemic",
        "linear" | "LinearConfigurationShape" | "LinearConfiguration" => "linear",
        "asp" | "AspConfigurationShape" | "ASPConfiguration" => "asp",
        "paraconsistent" | "ParaconsistentConfigurationShape" | "ParaconsistentConfiguration" => {
            "paraconsistent"
        }
        "dialectical" | "DialecticalConfigurationShape" | "DialecticalConfiguration" => {
            "dialectical"
        }
        "defeasible" | "DefeasibleConfigurationShape" | "DefeasibleConfiguration" => "defeasible",
        "ltl" | "LtlConfigurationShape" | "LTLConfiguration" => "ltl",
        "allen_interval" | "allen" | "AllenIntervalConfigurationShape" => "allen_interval",
        "probabilistic" | "ProbabilisticConfigurationShape" => "probabilistic",
        "dl" | "dl_subsumption" | "DlSubsumptionConfigurationShape" => "dl",
        "argumentation" | "ArgumentationConfigurationShape" => "argumentation",
        "metric_temporal" | "mtl" | "MetricTemporalConfigurationShape" => "metric_temporal",
        "contrary_to_duty" | "ctd" | "ContraryToDutyConfigurationShape" => "contrary_to_duty",
        "causal_necessity" | "causal" | "CausalNecessityConfigurationShape" => "causal_necessity",
        "abductive" | "AbductiveConfigurationShape" => "abductive",
        "closed_world" | "naf" | "ClosedWorldConfigurationShape" => "closed_world",
        "fuzzy" | "FuzzyConfigurationShape" => "fuzzy",
        "ctl" | "CtlConfigurationShape" => "ctl",
        "modal" | "ModalConfigurationShape" => "modal",
        "rcc8" | "Rcc8ConfigurationShape" => "rcc8",
        // ── 7 SDL+ deontic stack shapes ──────────────────────────────────────
        "deontic_lifecycle" | "DeonticLifecycleConfigurationShape" => "deontic_lifecycle",
        "deontic_ext" | "DeonticExtConfigurationShape" => "deontic_ext",
        "jural" | "JuralConfigurationShape" => "jural",
        "stit" | "StitConfigurationShape" => "stit",
        "mens_rea" | "MensReaConfigurationShape" => "mens_rea",
        "interaction_governance" | "InteractionGovernanceConfigurationShape" => {
            "interaction_governance"
        }
        "meta_deontic" | "MetaDeonticConfigurationShape" => "meta_deontic",
        // ── 14 extended legal-logic §16–§30 shapes ───────────────────────────
        "responsibility_status" | "responsibility" | "ResponsibilityStatusConfigurationShape" => {
            "responsibility_status"
        }
        "systemic_meta_guard" | "SystemicMetaGuardConfigurationShape" => "systemic_meta_guard",
        "juridical_capacity" | "capacity" | "JuridicalCapacityConfigurationShape" => {
            "juridical_capacity"
        }
        "delegation_chain" | "delegation" | "DelegationChainConfigurationShape" => {
            "delegation_chain"
        }
        "contract_formation" | "contract" | "ContractFormationConfigurationShape" => {
            "contract_formation"
        }
        "socioeconomics" | "SocioeconomicsConfigurationShape" => "socioeconomics",
        "capability_gap" | "CapabilityGapConfigurationShape" => "capability_gap",
        "resilient_identity" | "identity_fabric" | "ResilientIdentityConfigurationShape" => {
            "resilient_identity"
        }
        "zk_gated" | "ZkGatedConfigurationShape" => "zk_gated",
        "proportionality" | "ProportionalityConfigurationShape" => "proportionality",
        "sense_translation" | "SenseTranslationConfigurationShape" => "sense_translation",
        "consensus" | "ConsensusConfigurationShape" => "consensus",
        "manifold_logic" | "ManifoldLogicConfigurationShape" => "manifold_logic",
        "carrier_binding" | "carrier" | "CarrierBindingConfigurationShape" => "carrier_binding",
        other => other,
    }
}

pub(super) fn parse_u64_vec(v: &Value, key: &str) -> Vec<u64> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default()
}

pub(super) fn parse_f64_vec(v: &Value, key: &str) -> Vec<f64> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default()
}

pub(super) fn parse_points(v: &Value, key: &str) -> Vec<(f64, f64)> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|p| {
                    if let Some(pair) = p.as_array() {
                        Some((pair.first()?.as_f64()?, pair.get(1)?.as_f64()?))
                    } else {
                        Some((p.get("x")?.as_f64()?, p.get("y")?.as_f64()?))
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Dispatch the 13 extended core modalities (linear, dialectical, defeasible,
/// allen_interval, metric_temporal, contrary_to_duty, causal_necessity,
/// abductive, closed_world, fuzzy, ctl, modal, rcc8).
pub(super) fn eval_extended_core_modality(
    canonical: &str,
    v: &Value,
) -> Option<Result<String, McpSystemError>> {
    match canonical {
        "linear" => {
            use crate::modalities::linear::{can_consume, consume_quin, is_consumed};
            let mut q = v
                .get("quin")
                .and_then(|x| parse_quin(x).ok())
                .unwrap_or_default();
            let reusable = json_bool(v, "reusable", false);
            let allowed = can_consume(&q, reusable);
            if allowed && !reusable {
                consume_quin(&mut q);
            }
            Some(Ok(json!({
                "modality": "linear",
                "can_consume": allowed,
                "consumed": is_consumed(&q)
            })
            .to_string()))
        }
        "dialectical" => {
            use crate::modalities::dialectical::{
                is_dialectical_contradiction, synthesize_dialectical,
            };
            let thesis = v
                .get("thesis")
                .and_then(|x| parse_quin(x).ok())
                .unwrap_or_default();
            let antithesis = v
                .get("antithesis")
                .and_then(|x| parse_quin(x).ok())
                .unwrap_or_default();
            let contradiction = is_dialectical_contradiction(&thesis, &antithesis);
            let synthesis = synthesize_dialectical(&thesis, &antithesis);
            Some(Ok(json!({
                "modality": "dialectical",
                "contradiction": contradiction,
                "synthesized": synthesis.is_some(),
                "synthesis_predicate": synthesis.map(|s| s.predicate)
            })
            .to_string()))
        }
        "defeasible" => {
            use crate::modalities::defeasible::{
                evaluate_defeasible_frame, DefeasibleStatus, DefeasibleVerdict,
            };
            let quins = parse_quin_slice(v, "quins").unwrap_or_default();
            let ctx = json_u64(v, "context_hash", 0);
            let mut out = vec![
                DefeasibleVerdict {
                    claim: NQuin::default(),
                    status: DefeasibleStatus::Active,
                };
                quins.len().max(1)
            ];
            let res = evaluate_defeasible_frame(&quins, ctx, &mut out)
                .map_err(|_| McpSystemError::InvalidParameters);
            Some(res.map(|n| {
                let verdicts: Vec<Value> = out[..n]
                    .iter()
                    .map(|ver| {
                        json!({
                            "status": format!("{:?}", ver.status),
                            "claim_subject": ver.claim.subject
                        })
                    })
                    .collect();
                json!({
                    "modality": "defeasible",
                    "verdict_count": n,
                    "verdicts": verdicts
                })
                .to_string()
            }))
        }
        "allen_interval" => {
            use crate::modalities::interval_reasoning::{TemporalAlgebra, TemporalInterval};
            let a_start = v.get("a_start").and_then(Value::as_i64).unwrap_or(0);
            let a_end = v.get("a_end").and_then(Value::as_i64).unwrap_or(10).max(a_start);
            let b_start = v.get("b_start").and_then(Value::as_i64).unwrap_or(20);
            let b_end = v.get("b_end").and_then(Value::as_i64).unwrap_or(30).max(b_start);
            let ia = TemporalInterval::new(1, a_start, a_end);
            let ib = TemporalInterval::new(2, b_start, b_end);
            let rel = TemporalAlgebra::determine_relation(&ia, &ib);
            Some(Ok(json!({
                "modality": "allen_interval",
                "relation": format!("{rel:?}"),
                "overlaps": ia.overlaps(&ib)
            })
            .to_string()))
        }
        "metric_temporal" => {
            use crate::modalities::temporal_ltl::holds_within;
            let trace = parse_quin_slice(v, "trace").unwrap_or_default();
            let trigger = json_u64(v, "trigger", 0);
            let target = json_u64(v, "target", 0);
            let window = json_u64(v, "window", 0);
            Some(Ok(json!({
                "modality": "metric_temporal",
                "holds_within": holds_within(&trace, trigger, target, window)
            })
            .to_string()))
        }
        "contrary_to_duty" => {
            use crate::modalities::logic::deontic::evaluate_contrary_to_duty;
            let facts = parse_quin_slice(v, "facts").unwrap_or_default();
            let party = json_u64(v, "party", 0);
            let primary = json_u64(v, "primary", 0);
            let reparation = json_u64(v, "reparation", 0);
            Some(Ok(json!({
                "modality": "contrary_to_duty",
                "satisfied": evaluate_contrary_to_duty(&facts, party, primary, reparation)
            })
            .to_string()))
        }
        "causal_necessity" => {
            use crate::modalities::causal::but_for_cause;
            let edges = parse_quin_slice(v, "edges").unwrap_or_default();
            let roots = parse_u64_vec(v, "roots");
            let cause = json_u64(v, "cause", 0);
            let effect = json_u64(v, "effect", 0);
            Some(Ok(json!({
                "modality": "causal_necessity",
                "but_for_necessary": but_for_cause(&edges, &roots, cause, effect)
            })
            .to_string()))
        }
        "abductive" => {
            use crate::modalities::abductive::abductive_explanation;
            let rules = parse_quin_slice(v, "rules").unwrap_or_default();
            let observation = json_u64(v, "observation", 0);
            let explains = json_u64(v, "explains", crate::q_hash("abduces:explains"));
            let hypothesis = abductive_explanation(&rules, observation, explains);
            Some(Ok(json!({
                "modality": "abductive",
                "explained": hypothesis.is_some(),
                "hypothesis": hypothesis
            })
            .to_string()))
        }
        "closed_world" => {
            use crate::modalities::defeasible::holds_by_default;
            let facts = parse_quin_slice(v, "facts").unwrap_or_default();
            let goal = v
                .get("goal")
                .and_then(|x| parse_quin(x).ok())
                .unwrap_or_default();
            Some(Ok(json!({
                "modality": "closed_world",
                "holds_by_default": holds_by_default(&facts, &goal)
            })
            .to_string()))
        }
        "fuzzy" => {
            use crate::modalities::fuzzy::{conjunction, disjunction, t_norm_godel};
            let quins = parse_quin_slice(v, "quins").unwrap_or_default();
            let conj = if quins.is_empty() {
                let a = json_f64(v, "a", 1.0) as f32;
                let b = json_f64(v, "b", 1.0) as f32;
                t_norm_godel(a, b)
            } else {
                conjunction(&quins)
            };
            let disj = if quins.is_empty() { 0.0 } else { disjunction(&quins) };
            Some(Ok(json!({
                "modality": "fuzzy",
                "conjunction": conj,
                "disjunction": disj
            })
            .to_string()))
        }
        "ctl" => {
            use crate::modalities::ctl::{always_globally, exists_finally};
            let graph = parse_quin_slice(v, "graph").unwrap_or_default();
            let start = json_u64(v, "start", 0);
            let prop = json_u64(v, "prop", 0);
            let next = json_u64(v, "next", crate::q_hash("ctl:next"));
            let holds = json_u64(v, "holds", crate::q_hash("ctl:holds"));
            let op = json_str(v, "operator", "EF");
            let satisfied = match op {
                "AG" => always_globally(&graph, start, prop, next, holds),
                _ => exists_finally(&graph, start, prop, next, holds),
            };
            Some(Ok(json!({
                "modality": "ctl",
                "operator": op,
                "satisfied": satisfied
            })
            .to_string()))
        }
        "modal" => {
            use crate::modalities::modal::{necessary, possible};
            let graph = parse_quin_slice(v, "graph").unwrap_or_default();
            let world = json_u64(v, "world", 0);
            let prop = json_u64(v, "prop", 0);
            let accesses = json_u64(v, "accesses", crate::q_hash("modal:accesses"));
            let holds = json_u64(v, "holds", crate::q_hash("modal:holds"));
            let op = json_str(v, "operator", "box");
            let satisfied = match op {
                "diamond" | "possible" => possible(&graph, world, prop, accesses, holds),
                _ => necessary(&graph, world, prop, accesses, holds),
            };
            Some(Ok(json!({
                "modality": "modal",
                "operator": op,
                "satisfied": satisfied
            })
            .to_string()))
        }
        "rcc8" => {
            use crate::modalities::spatio_temporal::evaluate_rcc8_points;
            let id_a = json_u64(v, "id_a", 1);
            let id_b = json_u64(v, "id_b", 2);
            let pts_a = parse_points(v, "region_a");
            let pts_b = parse_points(v, "region_b");
            let rel = evaluate_rcc8_points(id_a, &pts_a, id_b, &pts_b);
            Some(Ok(json!({
                "modality": "rcc8",
                "relation": format!("{rel:?}")
            })
            .to_string()))
        }
        _ => None,
    }
}
