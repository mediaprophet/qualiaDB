//! Three cooperative work scopes, `"My Agents"` supply provenance, and dual licensing regimes
//! (`SelfExtinguishingCommonsProfile` vs `OngoingCommercialRoyaltyProfile`).

use serde::{Deserialize, Serialize};

use crate::finance::div_round_bankers;
pub use crate::foundational_tranche::{
    single_counted_obligation_cents, single_counted_tranches, FoundationalBootstrappingTranche,
    ScopedProject, TrancheLicenseeKind,
};
use crate::record::{q_hash_str, NQuin, SensitivityClass};

/// Minimum Regime A return multiplier in basis points (`10_000` = `1.0x` cost recovery).
pub const MIN_ROI_BPS: u32 = 10_000;
/// Maximum Regime A return multiplier in basis points (`100_000` = `10.0x` anti-rent-extraction cap).
pub const MAX_ROI_BPS: u32 = 100_000;

/// Three first-class cooperative work scopes (`DefinedProject` is default for serde compatibility).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "scope_kind", rename_all = "snake_case")]
pub enum WorkScopeKind {
    #[default]
    DefinedProject,
    GroupWork,
    TopicOrServicePatternInquiry {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target_statute_or_service_uri: Option<String>,
        #[serde(default)]
        contested_institutional_claims: Vec<String>,
        #[serde(default)]
        poet_wellfair_evidence_refs: Vec<String>,
    },
}

impl WorkScopeKind {
    /// Canonical RDFS/SHACL class IRI for this work scope.
    pub const fn rdf_class_iri(&self) -> &'static str {
        match self {
            Self::DefinedProject => "https://vocab.Burst.net.au/coop#DefinedProject",
            Self::GroupWork => "https://vocab.Burst.net.au/coop#GroupWork",
            Self::TopicOrServicePatternInquiry { .. } => {
                "https://vocab.Burst.net.au/coop#TopicOrServicePatternInquiry"
            }
        }
    }

    /// True when this work is a community civics inquiry into a law or public-sector service pattern.
    pub const fn is_civics_inquiry(&self) -> bool {
        matches!(self, Self::TopicOrServicePatternInquiry { .. })
    }

    /// Zero-heap compilation of this work scope into 48-byte `NQuin`s.
    pub fn compile_to_quins(&self, scope_id: &str, out: &mut [NQuin]) -> usize {
        if out.is_empty() {
            return 0;
        }
        let s = q_hash_str(scope_id);
        let ctx = q_hash_str("coop:workScope");
        let meta = SensitivityClass::Restricted.to_metadata_mask();
        let mut written = 0;
        out[written] = NQuin::new(
            s,
            q_hash_str("http://www.w3.org/1999/02/22-rdf-syntax-ns#type"),
            q_hash_str(self.rdf_class_iri()),
            ctx,
            meta,
        );
        written += 1;
        if let Self::TopicOrServicePatternInquiry {
            target_statute_or_service_uri,
            contested_institutional_claims,
            poet_wellfair_evidence_refs,
        } = self
        {
            if let Some(uri) = target_statute_or_service_uri {
                if written < out.len() {
                    out[written] = NQuin::new(
                        s,
                        q_hash_str("https://vocab.Burst.net.au/coop#targetStatuteOrService"),
                        q_hash_str(uri),
                        ctx,
                        meta,
                    );
                    written += 1;
                }
            }
            if written < out.len() {
                out[written] = NQuin::new(
                    s,
                    q_hash_str("https://vocab.Burst.net.au/coop#contestedClaimsCount"),
                    contested_institutional_claims.len() as u64,
                    ctx,
                    meta,
                );
                written += 1;
            }
            if written < out.len() {
                out[written] = NQuin::new(
                    s,
                    q_hash_str("https://vocab.Burst.net.au/coop#evidenceRefsCount"),
                    poet_wellfair_evidence_refs.len() as u64,
                    ctx,
                    meta,
                );
                written += 1;
            }
        }
        written
    }
}

/// Dual commercial licensing regime (`WellfairFairnessRightsReview`-gated).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "regime", rename_all = "snake_case")]
pub enum LicensingRegimeProfile {
    /// Regime A: `$0` for `NaturalPerson` personal/humanitarian use; `LegalPerson` licensees pay
    /// down the finite pool up to `1x..10x` (`10_000..=100_000` bps) until Stage 9 transition.
    SelfExtinguishingCommonsProfile {
        roi_multiplier_bps: u32,
        #[serde(default)]
        transitioned_to_commons: bool,
    },
    /// Regime B: Ongoing commercial royalties permitted ONLY when `fairness_rights_review_passed == true`.
    OngoingCommercialRoyaltyProfile {
        fairness_rights_review_passed: bool,
        #[serde(default)]
        royalty_rate_bps: u32,
        #[serde(default)]
        natural_person_humanitarian_exempt: bool,
    },
}

impl Default for LicensingRegimeProfile {
    fn default() -> Self {
        Self::SelfExtinguishingCommonsProfile {
            roi_multiplier_bps: MIN_ROI_BPS,
            transitioned_to_commons: false,
        }
    }
}

impl LicensingRegimeProfile {
    /// Canonical ontology URI identifying this licensing regime in `permissive-commons.n3`.
    pub const fn profile_iri(&self) -> &'static str {
        match self {
            Self::SelfExtinguishingCommonsProfile { .. } => {
                "https://ns.webcivics.net/permissive-commons/SelfExtinguishingCommonsProfile"
            }
            Self::OngoingCommercialRoyaltyProfile { .. } => {
                "https://ns.webcivics.net/permissive-commons/OngoingCommercialRoyaltyProfile"
            }
        }
    }

    /// Validate structural invariants (`1x..10x` cap on Regime A; fairness-review gate on Regime B).
    pub fn validate(&self) -> Result<(), String> {
        match *self {
            Self::SelfExtinguishingCommonsProfile {
                roi_multiplier_bps, ..
            } => {
                if !(MIN_ROI_BPS..=MAX_ROI_BPS).contains(&roi_multiplier_bps) {
                    return Err(format!(
                        "roi_multiplier_bps ({roi_multiplier_bps}) must be within 1x..10x ({MIN_ROI_BPS}..={MAX_ROI_BPS})"
                    ));
                }
                Ok(())
            }
            Self::OngoingCommercialRoyaltyProfile {
                fairness_rights_review_passed,
                royalty_rate_bps,
                ..
            } => {
                if !fairness_rights_review_passed {
                    return Err(
                        "OngoingCommercialRoyaltyProfile requires fairness_rights_review_passed == true"
                            .to_string(),
                    );
                }
                if royalty_rate_bps > 10_000 {
                    return Err(format!(
                        "royalty_rate_bps ({royalty_rate_bps}) cannot exceed 10_000 bps"
                    ));
                }
                Ok(())
            }
        }
    }

    /// True only for Regime B when `fairness_rights_review_passed == true`.
    pub const fn allows_ongoing_commercial_fees(&self) -> bool {
        matches!(
            self,
            Self::OngoingCommercialRoyaltyProfile {
                fairness_rights_review_passed: true,
                ..
            }
        )
    }

    /// Fee owed by a `NaturalPerson` personal or humanitarian user (always `0` in Regime A).
    pub const fn natural_person_fee_cents(&self, base_fee_cents: i64) -> i64 {
        match *self {
            Self::SelfExtinguishingCommonsProfile { .. } => 0,
            Self::OngoingCommercialRoyaltyProfile {
                natural_person_humanitarian_exempt,
                ..
            } => {
                if natural_person_humanitarian_exempt || base_fee_cents <= 0 {
                    0
                } else {
                    base_fee_cents
                }
            }
        }
    }

    /// Maximum finite recovery target in cents for Regime A `LegalPerson` pay-down.
    pub fn legal_person_obligation_cap_cents(
        &self,
        creation_cost_cents: i64,
    ) -> Result<i64, String> {
        self.validate()?;
        match *self {
            Self::SelfExtinguishingCommonsProfile {
                roi_multiplier_bps,
                transitioned_to_commons,
            } => {
                if transitioned_to_commons {
                    return Ok(0);
                }
                Ok(div_round_bankers(
                    (creation_cost_cents.max(0) as i128) * (roi_multiplier_bps as i128),
                    10_000,
                ))
            }
            Self::OngoingCommercialRoyaltyProfile { .. } => Err(
                "Regime B ongoing royalty profile does not compute a self-extinguishing pool cap"
                    .to_string(),
            ),
        }
    }

    /// Zero-heap compilation of this licensing profile into 48-byte `NQuin`s.
    pub fn compile_to_quins(&self, work_id: &str, out: &mut [NQuin]) -> usize {
        if out.is_empty() {
            return 0;
        }
        let s = q_hash_str(work_id);
        let ctx = q_hash_str("pc:licensingRegime");
        let meta = SensitivityClass::Restricted.to_metadata_mask();
        let mut written = 0;
        out[written] = NQuin::new(
            s,
            q_hash_str("https://ns.webcivics.net/permissive-commons/regimeProfile"),
            q_hash_str(self.profile_iri()),
            ctx,
            meta,
        );
        written += 1;
        if written < out.len() {
            let param = match *self {
                Self::SelfExtinguishingCommonsProfile {
                    roi_multiplier_bps, ..
                } => roi_multiplier_bps as u64,
                Self::OngoingCommercialRoyaltyProfile {
                    fairness_rights_review_passed,
                    ..
                } => u64::from(fairness_rights_review_passed),
            };
            out[written] = NQuin::new(
                s,
                q_hash_str("https://ns.webcivics.net/permissive-commons/regimeGateValue"),
                param,
                ctx,
                meta,
            );
            written += 1;
        }
        written
    }
}

/// `"My Agents"` contracted AI/compute supply record: binds natural-person Principal authorship
/// (never transferred to the AI or compute provider) to purchased supply cost inputs and `.qar`
/// R&D history — including exploratory/unemployed iterations (`employed_in_release = false`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractedAgentSupplyRecord {
    pub id: String,
    pub project_id: String,
    pub principal_natural_person_did: String,
    pub agent_software_id: String,
    pub supply_provider_entity_id: String,
    pub token_or_subscription_expense_cents: i64,
    pub energy_millijoules: u64,
    pub compute_seconds: u64,
    #[serde(default)]
    pub qar_construct_lineage_digests: Vec<String>,
    pub employed_in_release: bool,
    pub recorded_at_unix: u32,
}

impl ContractedAgentSupplyRecord {
    /// Validate that Principal authorship stays on a natural person and provider stays a non-author supplier.
    pub fn validate(&self) -> Result<(), String> {
        if self.principal_natural_person_did.trim().is_empty() {
            return Err("principal_natural_person_did cannot be empty".to_string());
        }
        if self.agent_software_id.trim().is_empty() {
            return Err("agent_software_id cannot be empty".to_string());
        }
        if self.supply_provider_entity_id.trim().is_empty() {
            return Err("supply_provider_entity_id cannot be empty".to_string());
        }
        if self.agent_software_id == self.principal_natural_person_did
            || self.supply_provider_entity_id == self.principal_natural_person_did
        {
            return Err(
                "software agent or supply provider cannot impersonate the natural-person Principal"
                    .to_string(),
            );
        }
        if self.token_or_subscription_expense_cents < 0 {
            return Err("token_or_subscription_expense_cents cannot be negative".to_string());
        }
        Ok(())
    }

    /// Moral-rights and authorship anchor belongs exclusively to the natural-person Principal.
    pub fn sole_moral_rights_principal_did(&self) -> &str {
        &self.principal_natural_person_did
    }

    /// Zero-heap compilation of `"My Agents"` supply provenance into 48-byte `NQuin`s.
    pub fn compile_to_quins(&self, out: &mut [NQuin]) -> usize {
        let s = q_hash_str(&self.id);
        let ctx = q_hash_str(&self.project_id);
        let meta = SensitivityClass::Restricted.to_metadata_mask() | (self.recorded_at_unix as u64);
        let triples = [
            (q_hash_str("http://www.w3.org/1999/02/22-rdf-syntax-ns#type"), q_hash_str("https://vocab.Burst.net.au/coop#ContractedAgentSupplyRecord")),
            (q_hash_str("https://ns.webcivics.net/values/actsFor"), q_hash_str(&self.principal_natural_person_did)),
            (q_hash_str("https://vocab.Burst.net.au/coop#contractedSoftwareAgent"), q_hash_str(&self.agent_software_id)),
            (q_hash_str("https://vocab.Burst.net.au/coop#supplyProviderEntity"), q_hash_str(&self.supply_provider_entity_id)),
            (q_hash_str("https://vocab.Burst.net.au/coop#supplyExpenseCents"), self.token_or_subscription_expense_cents.max(0) as u64),
            (q_hash_str("https://vocab.Burst.net.au/coop#energyMillijoules"), self.energy_millijoules),
            (q_hash_str("https://vocab.Burst.net.au/coop#computeSeconds"), self.compute_seconds),
            (q_hash_str("https://vocab.Burst.net.au/coop#employedInRelease"), u64::from(self.employed_in_release)),
        ];
        let mut written = 0;
        for (p, o) in triples {
            if written >= out.len() {
                return written;
            }
            out[written] = NQuin::new(s, p, o, ctx, meta);
            written += 1;
        }
        for digest in &self.qar_construct_lineage_digests {
            if written >= out.len() {
                break;
            }
            out[written] = NQuin::new(
                s,
                q_hash_str("https://vocab.Burst.net.au/coop#qarLineageDigest"),
                q_hash_str(digest),
                ctx,
                meta,
            );
            written += 1;
        }
        written
    }
}

/// Accumulate full contracted-agent supply cost base in cents across both shipped and
/// exploratory/unemployed R&D iterations (`employed_in_release = false` still counts).
pub fn accumulate_agent_supply_cost_base_cents(records: &[ContractedAgentSupplyRecord]) -> i64 {
    records.iter().fold(0i64, |acc, r| {
        acc.saturating_add(r.token_or_subscription_expense_cents.max(0))
    })
}

#[cfg(test)]
#[path = "bootstrapping_and_scopes_tests.rs"]
mod tests;
