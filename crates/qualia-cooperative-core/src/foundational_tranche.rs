//! Multi-decade `FoundationalBootstrappingTranche` recovery pools and Stage 9 hooks.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::bootstrapping_and_scopes::{
    accumulate_agent_supply_cost_base_cents, ContractedAgentSupplyRecord, LicensingRegimeProfile,
    WorkScopeKind,
};
use crate::contribution_lifecycle::{
    evaluate_transition_readiness, ActivityAndResources, LifecycleObligation,
    SettlementAllocation, TransitionDecision, TransitionReadiness,
};
use crate::finance::div_round_bankers;
use crate::projects::Project;
use crate::record::{q_hash_str, NQuin, SensitivityClass};

/// Licensee classification for foundational tranche recovery quotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrancheLicenseeKind {
    NaturalPersonPersonalOrHumanitarian,
    LegalPersonCommercial,
}

/// Multi-year/multi-decade foundational bootstrapping pool paid down strictly by `LegalPerson`
/// commercial licensees (and `$0` for `NaturalPerson` humanitarian/personal use) toward Stage 9
/// enduring community commons conversion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundationalBootstrappingTranche {
    pub tranche_id: String,
    pub title: String,
    #[serde(default)]
    pub predecessor_repositories: Vec<String>,
    pub valued_historical_effort_cents: i64,
    pub valued_equipment_and_subscription_cents: i64,
    pub beneficiary_shares_bps: Vec<(String, u32)>,
    pub settled_by_legal_persons_cents: i64,
    pub disbursed_to_beneficiaries_cents: i64,
}

impl FoundationalBootstrappingTranche {
    /// Total valued obligation in integer minor units (cents).
    pub const fn total_obligation_cents(&self) -> i64 {
        let effort = if self.valued_historical_effort_cents > 0 {
            self.valued_historical_effort_cents
        } else {
            0
        };
        let equip = if self.valued_equipment_and_subscription_cents > 0 {
            self.valued_equipment_and_subscription_cents
        } else {
            0
        };
        effort.saturating_add(equip)
    }

    /// Remaining collectible target from `LegalPerson` commercial licensees.
    pub const fn remaining_collectible_cents(&self) -> i64 {
        let settled = if self.settled_by_legal_persons_cents > 0 {
            self.settled_by_legal_persons_cents
        } else {
            0
        };
        let rem = self.total_obligation_cents() - settled;
        if rem > 0 { rem } else { 0 }
    }

    /// Settled pool funds not yet disbursed to beneficiaries (`Pool Funded != Contributor Paid`).
    pub const fn undisbursed_settled_cents(&self) -> i64 {
        let settled = if self.settled_by_legal_persons_cents > 0 {
            self.settled_by_legal_persons_cents
        } else {
            0
        };
        let disbursed = if self.disbursed_to_beneficiaries_cents > 0 {
            self.disbursed_to_beneficiaries_cents
        } else {
            0
        };
        let rem = settled - disbursed;
        if rem > 0 { rem } else { 0 }
    }

    /// Validate that beneficiary shares are non-empty, valid DIDs, and sum to exactly `10_000` bps.
    pub fn validate_shares(&self) -> Result<(), String> {
        if self.beneficiary_shares_bps.is_empty() {
            return Err("beneficiary_shares_bps cannot be empty".to_string());
        }
        let mut total_bps: u64 = 0;
        for (did, bps) in &self.beneficiary_shares_bps {
            if did.trim().is_empty() {
                return Err("beneficiary DID cannot be empty".to_string());
            }
            total_bps += *bps as u64;
        }
        if total_bps != 10_000 {
            return Err(format!(
                "beneficiary_shares_bps must sum to 10_000 bps, found {total_bps}"
            ));
        }
        Ok(())
    }

    /// Compute per-beneficiary payout shares in cents using integer `div_round_bankers`.
    pub fn allocate_beneficiary_payouts_cents(
        &self,
        pool_cents: i64,
    ) -> Result<Vec<(String, i64)>, String> {
        self.validate_shares()?;
        let amount = pool_cents.max(0) as i128;
        Ok(self
            .beneficiary_shares_bps
            .iter()
            .map(|(did, bps)| {
                (
                    did.clone(),
                    div_round_bankers(amount * (*bps as i128), 10_000),
                )
            })
            .collect())
    }

    /// Quote recovery fee for a licensee (`$0` for `NaturalPerson`, clamped pay-down for `LegalPerson`).
    pub fn quote_licensee_charge_cents(
        &self,
        licensee: TrancheLicenseeKind,
        requested_recovery_cents: i64,
    ) -> i64 {
        match licensee {
            TrancheLicenseeKind::NaturalPersonPersonalOrHumanitarian => 0,
            TrancheLicenseeKind::LegalPersonCommercial => requested_recovery_cents
                .max(0)
                .min(self.remaining_collectible_cents()),
        }
    }

    /// Record a `LegalPerson` pay-down into the pool (rejects positive charges to `NaturalPerson`).
    pub fn record_legal_person_settlement(
        &mut self,
        licensee: TrancheLicenseeKind,
        amount_cents: i64,
    ) -> Result<i64, String> {
        if licensee == TrancheLicenseeKind::NaturalPersonPersonalOrHumanitarian && amount_cents > 0 {
            return Err(
                "NaturalPerson personal/humanitarian use cannot be charged for foundational recovery"
                    .to_string(),
            );
        }
        let accepted = self.quote_licensee_charge_cents(licensee, amount_cents);
        self.settled_by_legal_persons_cents =
            self.settled_by_legal_persons_cents.saturating_add(accepted);
        Ok(accepted)
    }

    /// Record verified payout disbursement to beneficiaries (cannot exceed collected pool funds).
    pub fn record_beneficiary_disbursement(&mut self, amount_cents: i64) -> Result<i64, String> {
        let amt = amount_cents.max(0);
        let available = self.undisbursed_settled_cents();
        if amt > available {
            return Err(format!(
                "disbursement ({amt}) exceeds undisbursed settled pool ({available})"
            ));
        }
        self.disbursed_to_beneficiaries_cents =
            self.disbursed_to_beneficiaries_cents.saturating_add(amt);
        Ok(amt)
    }

    /// Enforce `Pool Funded != Contributor Paid`: true only when target > 0, shares sum to
    /// `10_000` bps, `LegalPerson` settlements cover target, AND beneficiaries have received payouts.
    pub fn is_ready_for_commons_transition(&self) -> bool {
        if self.validate_shares().is_err() {
            return false;
        }
        let target = self.total_obligation_cents();
        target > 0
            && self.settled_by_legal_persons_cents >= target
            && self.disbursed_to_beneficiaries_cents >= target
    }

    /// Zero-heap compilation into 48-byte `NQuin`s.
    pub fn compile_to_quins(&self, out: &mut [NQuin]) -> usize {
        let s = q_hash_str(&self.tranche_id);
        let ctx = q_hash_str("coop:foundationalTranche");
        let meta = SensitivityClass::Restricted.to_metadata_mask();
        let triples = [
            (
                q_hash_str("http://www.w3.org/1999/02/22-rdf-syntax-ns#type"),
                q_hash_str("https://vocab.Burst.net.au/coop#FoundationalBootstrappingTranche"),
            ),
            (
                q_hash_str("https://vocab.Burst.net.au/coop#totalObligationCents"),
                self.total_obligation_cents() as u64,
            ),
            (
                q_hash_str("https://vocab.Burst.net.au/coop#settledByLegalPersonsCents"),
                self.settled_by_legal_persons_cents.max(0) as u64,
            ),
            (
                q_hash_str("https://vocab.Burst.net.au/coop#disbursedToBeneficiariesCents"),
                self.disbursed_to_beneficiaries_cents.max(0) as u64,
            ),
        ];
        let mut written = 0;
        for (p, o) in triples {
            if written >= out.len() {
                break;
            }
            out[written] = NQuin::new(s, p, o, ctx, meta);
            written += 1;
        }
        written
    }
}

/// Deduplicate tranches by `tranche_id` to enforce single-counting across dependent projects.
pub fn single_counted_tranches<'a>(
    tranches: &'a [FoundationalBootstrappingTranche],
) -> Vec<&'a FoundationalBootstrappingTranche> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut unique = Vec::new();
    for t in tranches {
        if seen.insert(t.tranche_id.as_str()) {
            unique.push(t);
        }
    }
    unique
}

/// Total foundational obligation in cents counted strictly once per unique `tranche_id`.
pub fn single_counted_obligation_cents(tranches: &[FoundationalBootstrappingTranche]) -> i64 {
    single_counted_tranches(tranches)
        .into_iter()
        .fold(0i64, |acc, t| acc.saturating_add(t.total_obligation_cents()))
}

/// Backward-compatible wrapper pairing `Project` with its work scope, licensing regime,
/// foundational tranche references, and `"My Agents"` supply records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScopedProject {
    pub project: Project,
    #[serde(default)]
    pub work_scope: WorkScopeKind,
    #[serde(default)]
    pub licensing_regime: LicensingRegimeProfile,
    #[serde(default)]
    pub foundational_tranche_ids: Vec<String>,
    #[serde(default)]
    pub contracted_agent_supplies: Vec<ContractedAgentSupplyRecord>,
}

impl ActivityAndResources {
    /// Total `"My Agents"` supply expenses recorded directly on this Stage 2 activity.
    pub fn supply_expense_cents(&self) -> i64 {
        accumulate_agent_supply_cost_base_cents(&self.contracted_agent_supplies)
    }
}

impl TransitionDecision {
    /// Evaluate Stage 9 transition readiness alongside Regime A/B and linked foundational tranches.
    pub fn evaluate_with_regime_and_tranches(
        &self,
        obligations: &[LifecycleObligation],
        allocations: &[SettlementAllocation],
        regime: &LicensingRegimeProfile,
        linked_tranches: &[FoundationalBootstrappingTranche],
    ) -> TransitionReadiness {
        if let Err(err) = regime.validate() {
            return TransitionReadiness::Failed { reason: err };
        }
        for tranche in single_counted_tranches(linked_tranches) {
            if !tranche.is_ready_for_commons_transition() {
                return TransitionReadiness::Held {
                    reason: format!(
                        "foundational tranche '{}' not yet settled and disbursed ({} undisbursed)",
                        tranche.tranche_id,
                        tranche.undisbursed_settled_cents()
                    ),
                };
            }
        }
        evaluate_transition_readiness(self, obligations, allocations)
    }
}
