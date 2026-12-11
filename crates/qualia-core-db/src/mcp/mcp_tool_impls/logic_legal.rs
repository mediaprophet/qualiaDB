//! SDL+ deontic (7 shapes) and extended legal-logic §16–§30 (14 shapes)
//! dispatchers for `evaluate_modality`.

use super::logic_modalities::{parse_f64_vec, parse_u64_vec};
use super::*;

fn parse_capacity_status(s: &str) -> crate::modalities::capacity::CapacityStatus {
    use crate::modalities::capacity::CapacityStatus;
    match s {
        "Impaired" | "impaired" => CapacityStatus::Impaired,
        "UnderDuress" | "under_duress" | "duress" => CapacityStatus::UnderDuress,
        _ => CapacityStatus::Intact,
    }
}

fn parse_deontic_status(s: &str) -> crate::modalities::logic::deontic::DeonticStatus {
    use crate::modalities::logic::deontic::DeonticStatus;
    match s {
        "Defeated" => DeonticStatus::Defeated,
        "Expired" => DeonticStatus::Expired,
        "Malformed" => DeonticStatus::Malformed,
        "Pending" => DeonticStatus::Pending,
        "Violated" => DeonticStatus::Violated,
        "Discharged" => DeonticStatus::Discharged,
        _ => DeonticStatus::Active,
    }
}

/// Dispatch the 7 SDL+ deontic shapes and 14 extended legal-logic §16–§30 shapes.
pub(super) fn eval_sdl_and_legal_modality(
    canonical: &str,
    v: &Value,
) -> Option<Result<String, McpSystemError>> {
    match canonical {
        // ── 7 SDL+ deontic stack shapes ──────────────────────────────────────
        "deontic_lifecycle" => {
            use crate::modalities::logic::deontic::norm_lifecycle_status;
            let norm = v
                .get("norm")
                .and_then(|x| parse_quin(x).ok())
                .unwrap_or_default();
            let now_unix = json_u64(v, "now_unix", 0) as u32;
            let effective_from = json_u64(v, "effective_from", 0) as u32;
            let defeaters = parse_u64_vec(v, "active_defeaters");
            let facts = parse_quin_slice(v, "facts").unwrap_or_default();
            let status = norm_lifecycle_status(&norm, now_unix, effective_from, &defeaters, &facts);
            Some(Ok(json!({
                "modality": "deontic_lifecycle",
                "status": format!("{status:?}")
            })
            .to_string()))
        }
        "deontic_ext" => {
            use crate::modalities::logic::deontic::{is_gratuitous, is_optional};
            let norms = parse_quin_slice(v, "norms").unwrap_or_default();
            let party = json_u64(v, "party", 0);
            let action = json_u64(v, "action", 0);
            Some(Ok(json!({
                "modality": "deontic_ext",
                "optional": is_optional(&norms, party, action),
                "gratuitous": is_gratuitous(&norms, party, action)
            })
            .to_string()))
        }
        "jural" => {
            use crate::modalities::jural::{correlative_quin, jural_correlativity_holds};
            let rel = v
                .get("relation")
                .and_then(|x| parse_quin(x).ok())
                .unwrap_or_default();
            let graph = parse_quin_slice(v, "graph").unwrap_or_default();
            let corr = correlative_quin(&rel);
            let holds = jural_correlativity_holds(&rel, &graph);
            Some(Ok(json!({
                "modality": "jural",
                "correlativity_holds": holds,
                "correlative": {
                    "subject": corr.subject,
                    "predicate": corr.predicate,
                    "object": corr.object
                }
            })
            .to_string()))
        }
        "stit" => {
            use crate::modalities::stit::{agentive_status, brought_about};
            let norm = v
                .get("norm")
                .and_then(|x| parse_quin(x).ok())
                .unwrap_or_default();
            let facts = parse_quin_slice(v, "facts").unwrap_or_default();
            let agent = json_u64(v, "agent", norm.subject);
            let content = json_u64(v, "content", norm.object);
            let status = agentive_status(&norm, &facts);
            Some(Ok(json!({
                "modality": "stit",
                "brought_about": brought_about(&facts, agent, content),
                "status": format!("{status:?}")
            })
            .to_string()))
        }
        "mens_rea" => {
            use crate::modalities::deontic_compose::classify_mens_rea;
            let norm = v
                .get("norm")
                .and_then(|x| parse_quin(x).ok())
                .unwrap_or_default();
            let facts = parse_quin_slice(v, "facts").unwrap_or_default();
            let epistemic = parse_quin_slice(v, "epistemic").unwrap_or_default();
            let duty_to_know = json_bool(v, "duty_to_know", false);
            let classification = classify_mens_rea(&norm, &facts, &epistemic, duty_to_know);
            Some(Ok(json!({
                "modality": "mens_rea",
                "classification": format!("{classification:?}")
            })
            .to_string()))
        }
        "interaction_governance" => {
            use crate::modalities::interaction_governance::{
                map_policy, permits_execution, Governance,
            };
            let status = parse_deontic_status(json_str(v, "status", "Active"));
            let g = Governance {
                non_derogable: json_bool(v, "non_derogable", false),
                humanitarian: json_bool(v, "humanitarian", false),
                ambiguous: json_bool(v, "ambiguous", false),
            };
            let mode = map_policy(status, g);
            Some(Ok(json!({
                "modality": "interaction_governance",
                "policy_mode": format!("{mode:?}"),
                "permits_execution": permits_execution(mode)
            })
            .to_string()))
        }
        "meta_deontic" => {
            use crate::modalities::logic::deontic::DeonticVerdict;
            use crate::modalities::meta_deontic::{breach_provenance, build_breach_record};
            let norm = v
                .get("norm")
                .and_then(|x| parse_quin(x).ok())
                .unwrap_or_default();
            let status = parse_deontic_status(json_str(v, "status", "Violated"));
            let instrument = json_u64(v, "instrument", 0);
            let now_unix = json_u64(v, "now_unix", 0) as u32;
            let mut verdict = DeonticVerdict::default();
            verdict.norm = norm;
            verdict.status = status;
            verdict.opcode = (norm.predicate & 0xFF) as u8;
            let rec = build_breach_record(&verdict, instrument, now_unix);
            Some(Ok(json!({
                "modality": "meta_deontic",
                "breach_recorded": rec.is_some(),
                "provenance_instrument": rec.as_ref().map(breach_provenance).unwrap_or(0)
            })
            .to_string()))
        }
        // ── 14 extended legal-logic §16–§30 shapes ───────────────────────────
        "responsibility_status" => {
            use crate::modalities::responsibility::{adjudicate, is_enforceable_fact};
            let confirmed = json_bool(v, "confirmed", false);
            let dismissed = json_bool(v, "dismissed", false);
            let status = adjudicate(confirmed, dismissed);
            Some(Ok(json!({
                "modality": "responsibility_status",
                "status": format!("{status:?}"),
                "enforceable": is_enforceable_fact(status)
            })
            .to_string()))
        }
        "systemic_meta_guard" => {
            use crate::modalities::responsibility::{
                accountability_vacuum, enforcer_overreach, rule_of_law_asymmetry,
            };
            let asym = rule_of_law_asymmetry(
                json_bool(v, "institution_granted_power", false),
                json_bool(v, "person_denied_remedy", false),
            );
            let overreach = enforcer_overreach(
                json_bool(v, "system_blocked", false),
                json_bool(v, "has_appeal_path", true),
            );
            let vacuum = accountability_vacuum(
                json_bool(v, "harm_occurred", false),
                json_bool(v, "has_accountable_natural_person", true),
            );
            Some(Ok(json!({
                "modality": "systemic_meta_guard",
                "rule_of_law_asymmetry": asym,
                "enforcer_overreach": overreach,
                "accountability_vacuum": vacuum,
                "guard_triggered": asym || overreach || vacuum
            })
            .to_string()))
        }
        "juridical_capacity" => {
            use crate::modalities::capacity::{stipulation_binding, stipulation_voidable};
            let cap = parse_capacity_status(json_str(v, "capacity_status", "Intact"));
            Some(Ok(json!({
                "modality": "juridical_capacity",
                "capacity_status": format!("{cap:?}"),
                "binding": stipulation_binding(cap),
                "voidable": stipulation_voidable(cap)
            })
            .to_string()))
        }
        "delegation_chain" => {
            use crate::modalities::delegation::{authority_after_crl, has_delegated_authority};
            let edges = parse_quin_slice(v, "edges").unwrap_or_default();
            let root = json_u64(v, "root_authority", 0);
            let agent = json_u64(v, "agent", 0);
            let crl = parse_u64_vec(v, "crl");
            let authorized = if crl.is_empty() {
                has_delegated_authority(&edges, root, agent)
            } else {
                authority_after_crl(&edges, root, &crl, agent)
            };
            Some(Ok(json!({
                "modality": "delegation_chain",
                "authorized": authorized
            })
            .to_string()))
        }
        "contract_formation" => {
            use crate::modalities::contract::{formation_stage, is_binding_contract};
            let stipulated = json_bool(v, "stipulated", false);
            let accepted = json_bool(v, "accepted", false);
            let offeror = parse_capacity_status(json_str(v, "offeror_capacity", "Intact"));
            let acceptor = parse_capacity_status(json_str(v, "acceptor_capacity", "Intact"));
            let stage = formation_stage(stipulated, accepted);
            Some(Ok(json!({
                "modality": "contract_formation",
                "stage": format!("{stage:?}"),
                "binding": is_binding_contract(stipulated, accepted, offeror, acceptor)
            })
            .to_string()))
        }
        "socioeconomics" => {
            use crate::modalities::socioeconomics::{
                commons_cost, is_commons_discharged, outstanding,
            };
            let production_cost = json_u64(v, "production_cost", 100);
            let roi_cap = json_u64(v, "roi_cap_percent", 10);
            let max_roi = json_u64(v, "max_roi_percent", 20);
            let pool = json_u64(v, "pool", 0);
            let cost = commons_cost(production_cost, roi_cap, max_roi);
            Some(Ok(json!({
                "modality": "socioeconomics",
                "commons_cost": cost,
                "discharged": is_commons_discharged(pool, cost),
                "outstanding": outstanding(pool, cost)
            })
            .to_string()))
        }
        "capability_gap" => {
            use crate::modalities::capability_gap::{capability_gap, requirements_met};
            let required = parse_u64_vec(v, "required");
            let held = parse_u64_vec(v, "held");
            let mut out = vec![0u64; required.len().max(1)];
            let n = capability_gap(&required, &held, &[], &mut out);
            Some(Ok(json!({
                "modality": "capability_gap",
                "requirements_met": requirements_met(&required, &held, &[]),
                "missing_count": n,
                "missing": &out[..n]
            })
            .to_string()))
        }
        "resilient_identity" => {
            use crate::modalities::identity_fabric::{
                identity_survives_loss, surviving_anchors,
            };
            let total = json_u64(v, "total_anchors", 3) as usize;
            let lost = json_u64(v, "lost_anchors", 0) as usize;
            let quorum = json_u64(v, "recovery_quorum", 2) as usize;
            Some(Ok(json!({
                "modality": "resilient_identity",
                "surviving_anchors": surviving_anchors(total, lost),
                "survives": identity_survives_loss(total, lost, quorum)
            })
            .to_string()))
        }
        "zk_gated" => {
            use crate::modalities::legal_compose::zk_eligibility;
            let verified = json_bool(v, "zk_verified", false);
            let elig = zk_eligibility(verified);
            Some(Ok(json!({
                "modality": "zk_gated",
                "eligibility": format!("{elig:?}")
            })
            .to_string()))
        }
        "proportionality" => {
            #[cfg(not(target_arch = "wasm32"))]
            {
                use crate::modalities::legal_compose::{marginal_harm, proportionality_met};
                let expr = json_str(v, "harm_expr", "x");
                let wrt = json_str(v, "wrt", "x");
                let at = json_f64(v, "at", 1.0);
                let advantage = json_f64(v, "advantage", 2.0);
                let mh = marginal_harm(expr, wrt, at);
                let prop = proportionality_met(expr, wrt, at, advantage);
                Some(Ok(json!({
                    "modality": "proportionality",
                    "marginal_harm": mh,
                    "proportionate": prop
                })
                .to_string()))
            }
            #[cfg(target_arch = "wasm32")]
            {
                let mh = json_f64(v, "marginal_harm", 0.0);
                let advantage = json_f64(v, "advantage", 1.0);
                Some(Ok(json!({
                    "modality": "proportionality",
                    "marginal_harm": mh,
                    "proportionate": mh < advantage
                })
                .to_string()))
            }
        }
        "sense_translation" => {
            use crate::modalities::legal_compose::translation_status;
            let status = translation_status(
                json_bool(v, "machine_proposed", false),
                json_bool(v, "human_attested", false),
                json_bool(v, "translatable", true),
            );
            Some(Ok(json!({
                "modality": "sense_translation",
                "match_status": format!("{status:?}")
            })
            .to_string()))
        }
        "consensus" => {
            use crate::modalities::consensus::{is_globally_valid, transaction_status};
            let assented = json_u64(v, "parties_assented", 0) as usize;
            let total = json_u64(v, "total_parties", 1) as usize;
            let local_valid = json_bool(v, "local_valid", true);
            let synced = json_bool(v, "synced", false);
            let tx = transaction_status(assented, total);
            Some(Ok(json!({
                "modality": "consensus",
                "tx_status": format!("{tx:?}"),
                "globally_valid": is_globally_valid(local_valid, synced)
            })
            .to_string()))
        }
        "manifold_logic" => {
            use crate::modalities::manifold_logic::{continuous_to_fact, integrate_abs};
            let samples = parse_f64_vec(v, "samples");
            let threshold = json_f64(v, "signal_threshold", 0.5);
            let fact_id = json_u64(v, "fact_id", 1);
            let integral = integrate_abs(&samples);
            let instantiated = continuous_to_fact(&samples, threshold, fact_id);
            Some(Ok(json!({
                "modality": "manifold_logic",
                "integral": integral,
                "instantiated_fact": instantiated
            })
            .to_string()))
        }
        "carrier_binding" => {
            use crate::modalities::carrier::{media_tag, verify_binding};
            let blob = json_str(v, "blob", "").as_bytes();
            let computed = media_tag(blob);
            let expected = json_u64(v, "media_tag", computed);
            Some(Ok(json!({
                "modality": "carrier_binding",
                "media_tag": computed,
                "binding_valid": verify_binding(blob, expected)
            })
            .to_string()))
        }
        _ => None,
    }
}
