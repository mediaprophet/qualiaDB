//! Deterministic evaluator for composed multi-principal + `EntityContextBinding` stacks.

use crate::agency_delegation::{delegation_permits, AccessDecision, AccessRequest, AgencyDelegation};
use crate::entity_context_stack::{
    ComposedAccessOutcome, ComposedDelegationDecision, ComposedOperationContext, DutyPolarity,
    EntityContextBinding, EntityContextKind, ParaconsistentConflictHold, PrincipalBinding,
    PrincipalRoleKind, OP_DEFEASIBLE_OVERRIDE,
};
use crate::taxonomy::Taxonomy;
use crate::trigger::TriggerContext;

fn collect_acting_principals(delegation: &AgencyDelegation) -> Vec<PrincipalBinding> {
    let mut principals = Vec::with_capacity(1 + delegation.additional_principals.len());
    if !delegation.principal_did.trim().is_empty()
        && !delegation
            .additional_principals
            .iter()
            .any(|p| p.principal_did == delegation.principal_did)
    {
        principals.push(PrincipalBinding::new(
            delegation.principal_did.clone(),
            PrincipalRoleKind::PrimaryNaturalPerson,
        ));
    }
    principals.extend(delegation.additional_principals.iter().cloned());
    principals
}

fn parse_instrument_duty(instrument_id: &str) -> Option<(String, DutyPolarity)> {
    let lower = instrument_id.trim().to_ascii_lowercase();
    for (prefix, polarity) in [
        ("obligate:", DutyPolarity::Obligate),
        ("require:", DutyPolarity::Obligate),
        ("permit:", DutyPolarity::Permit),
        ("allow:", DutyPolarity::Permit),
        ("forbid:", DutyPolarity::Forbid),
        ("prohibit:", DutyPolarity::Forbid),
        ("deny:", DutyPolarity::Forbid),
    ] {
        if let Some(topic) = lower.strip_prefix(prefix) {
            if !topic.trim().is_empty() {
                return Some((topic.trim().to_string(), polarity));
            }
        }
    }
    None
}

struct ResolvedDuty<'a> {
    ctx: &'a EntityContextBinding,
    topic: String,
    polarity: DutyPolarity,
}

fn collect_entity_duties<'a>(
    contexts: &'a [EntityContextBinding],
    op_ctx: &'a ComposedOperationContext,
) -> Vec<ResolvedDuty<'a>> {
    let mut duties = Vec::new();
    for ctx in contexts {
        if ctx.forbids_commercial_profiling {
            duties.push(ResolvedDuty {
                ctx,
                topic: "commercial_profiling".to_string(),
                polarity: DutyPolarity::Forbid,
            });
        }
        if ctx.requires_corporate_commons_recovery {
            duties.push(ResolvedDuty {
                ctx,
                topic: "corporate_commons_recovery".to_string(),
                polarity: DutyPolarity::Obligate,
            });
        }
        for inst in &ctx.attached_instrument_ids {
            if let Some((topic, polarity)) = parse_instrument_duty(inst) {
                duties.push(ResolvedDuty {
                    ctx,
                    topic,
                    polarity,
                });
            }
        }
    }
    for assertion in &op_ctx.duty_assertions {
        if let Some(ctx) = contexts.iter().find(|c| c.entity_id == assertion.entity_id) {
            duties.push(ResolvedDuty {
                ctx,
                topic: assertion.topic.trim().to_ascii_lowercase(),
                polarity: assertion.polarity,
            });
        }
    }
    duties
}

const fn is_protective_floor(ctx: &EntityContextBinding) -> bool {
    ctx.non_derogable_human_rights_floor
        || matches!(
            ctx.kind,
            EntityContextKind::School
                | EntityContextKind::HouseholdSanctuary
                | EntityContextKind::Jurisdiction
        )
}

/// Deterministic zero-stub evaluator for multi-principal + institutional/jurisdictional
/// `EntityContextBinding` stacks attached to an `AgencyDelegation`.
pub fn evaluate_composed_entity_delegation(
    delegation: &AgencyDelegation,
    domains: &Taxonomy,
    request: &AccessRequest,
    trigger_ctx: &TriggerContext,
    op_ctx: &ComposedOperationContext,
) -> ComposedDelegationDecision {
    let base_decision = delegation_permits(delegation, domains, request, trigger_ctx);
    let acting_principals = collect_acting_principals(delegation);

    let mut effective_jurisdictions: Vec<String> = Vec::new();
    if let Some(ref j) = delegation.jurisdiction {
        effective_jurisdictions.push(j.clone());
    }
    for ctx in &delegation.entity_contexts {
        if ctx.kind == EntityContextKind::Jurisdiction
            && !effective_jurisdictions.contains(&ctx.entity_id)
        {
            effective_jurisdictions.push(ctx.entity_id.clone());
        }
    }

    let corporate_commons_recovery_required = delegation
        .entity_contexts
        .iter()
        .any(|c| c.requires_corporate_commons_recovery || c.kind == EntityContextKind::Business)
        || acting_principals
            .iter()
            .any(|p| p.role == PrincipalRoleKind::RepresentedLegalPerson);

    let commercial_profiling_forbidden = delegation
        .entity_contexts
        .iter()
        .any(|c| c.forbids_commercial_profiling);

    let non_derogable_human_rights_floor_active = delegation
        .entity_contexts
        .iter()
        .any(|c| c.non_derogable_human_rights_floor)
        || !delegation.values_anchor.trim().is_empty();

    let mut applied_reasons = Vec::new();
    if corporate_commons_recovery_required
        && (op_ctx.actor_is_software_agent || op_ctx.acting_as_employee_session)
    {
        applied_reasons.push(
            "Business corporate Permissive Commons recovery duties propagate across software-agent and employee sessions"
                .to_string(),
        );
    }

    if (op_ctx.actor_is_software_agent || op_ctx.acting_as_employee_session)
        && !acting_principals.iter().any(|p| p.role.is_natural_person())
    {
        let reason = "accountability vacuum: software agent or employee session requires at least one natural-person PrincipalBinding".to_string();
        applied_reasons.push(reason.clone());
        return ComposedDelegationDecision {
            outcome: ComposedAccessOutcome::Denied,
            base_decision: AccessDecision::Deny(reason),
            corporate_commons_recovery_required,
            commercial_profiling_forbidden,
            non_derogable_human_rights_floor_active,
            remedy_stripping_blocked: false,
            acting_principals,
            effective_jurisdictions,
            paraconsistent_hold: None,
            applied_reasons,
        };
    }

    let remedy_stripping_instrument = delegation.entity_contexts.iter().any(|c| {
        c.attached_instrument_ids.iter().any(|id| {
            let l = id.to_ascii_lowercase();
            l.contains("remedy_stripping") || l.contains("forecloses_remedy")
        })
    });
    if (op_ctx.attempts_remedy_stripping || remedy_stripping_instrument)
        && non_derogable_human_rights_floor_active
    {
        let reason = "RemedyStripping blocked: non-derogable human-rights floor (School / HouseholdSanctuary / Jurisdiction / values_anchor) cannot be waived by commercial ToS".to_string();
        applied_reasons.push(reason.clone());
        return ComposedDelegationDecision {
            outcome: ComposedAccessOutcome::Denied,
            base_decision: AccessDecision::Deny(reason),
            corporate_commons_recovery_required,
            commercial_profiling_forbidden,
            non_derogable_human_rights_floor_active,
            remedy_stripping_blocked: true,
            acting_principals,
            effective_jurisdictions,
            paraconsistent_hold: None,
            applied_reasons,
        };
    }

    let protective_profiling_floor = delegation
        .entity_contexts
        .iter()
        .any(|c| c.forbids_commercial_profiling && is_protective_floor(c));
    if op_ctx.attempts_commercial_profiling && protective_profiling_floor {
        let reason =
            "commercial profiling blocked by School / HouseholdSanctuary / Jurisdiction protective floor"
                .to_string();
        applied_reasons.push(reason.clone());
        return ComposedDelegationDecision {
            outcome: ComposedAccessOutcome::Denied,
            base_decision: AccessDecision::Deny(reason),
            corporate_commons_recovery_required,
            commercial_profiling_forbidden,
            non_derogable_human_rights_floor_active,
            remedy_stripping_blocked: false,
            acting_principals,
            effective_jurisdictions,
            paraconsistent_hold: None,
            applied_reasons,
        };
    }

    let duties = collect_entity_duties(&delegation.entity_contexts, op_ctx);
    for (i, a) in duties.iter().enumerate() {
        for b in duties.iter().skip(i + 1) {
            if a.ctx.entity_id == b.ctx.entity_id
                || a.topic != b.topic
                || !a.polarity.conflicts_with(b.polarity)
            {
                continue;
            }
            if a.ctx.binding_weight > b.ctx.binding_weight {
                applied_reasons.push(format!(
                    "OP_DEFEASIBLE_OVERRIDE (0x{:02x}): {} (weight {}) governs {} (weight {}) on '{}'",
                    OP_DEFEASIBLE_OVERRIDE,
                    a.ctx.entity_id,
                    a.ctx.binding_weight,
                    b.ctx.entity_id,
                    b.ctx.binding_weight,
                    a.topic
                ));
            } else if b.ctx.binding_weight > a.ctx.binding_weight {
                applied_reasons.push(format!(
                    "OP_DEFEASIBLE_OVERRIDE (0x{:02x}): {} (weight {}) governs {} (weight {}) on '{}'",
                    OP_DEFEASIBLE_OVERRIDE,
                    b.ctx.entity_id,
                    b.ctx.binding_weight,
                    a.ctx.entity_id,
                    a.ctx.binding_weight,
                    a.topic
                ));
            } else {
                let reason = format!(
                    "incompatible duties at equal binding_weight ({}) on '{}': {} ({:?}) vs {} ({:?})",
                    a.ctx.binding_weight, a.topic, a.ctx.entity_id, a.polarity, b.ctx.entity_id, b.polarity
                );
                applied_reasons.push(reason.clone());
                let hold = ParaconsistentConflictHold::new(
                    vec![a.ctx.entity_id.clone(), b.ctx.entity_id.clone()],
                    reason.clone(),
                );
                return ComposedDelegationDecision {
                    outcome: ComposedAccessOutcome::HeldParaconsistentConflict,
                    base_decision: AccessDecision::Deny(reason),
                    corporate_commons_recovery_required,
                    commercial_profiling_forbidden,
                    non_derogable_human_rights_floor_active,
                    remedy_stripping_blocked: false,
                    acting_principals,
                    effective_jurisdictions,
                    paraconsistent_hold: Some(hold),
                    applied_reasons,
                };
            }
        }
    }

    let outcome = if base_decision.is_permit() {
        ComposedAccessOutcome::Permitted
    } else {
        ComposedAccessOutcome::Denied
    };

    ComposedDelegationDecision {
        outcome,
        base_decision,
        corporate_commons_recovery_required,
        commercial_profiling_forbidden,
        non_derogable_human_rights_floor_active,
        remedy_stripping_blocked: false,
        acting_principals,
        effective_jurisdictions,
        paraconsistent_hold: None,
        applied_reasons,
    }
}
