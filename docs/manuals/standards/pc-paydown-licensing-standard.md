# `PC-PAYDOWN-1.0` Permissive Commons Licensing, Rights Ontology & Credit Reconciliation Standard

- **Spec ID:** `WCTS-0031`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification
- **Code Alignment Baseline:**
  - **Implemented:** `mediaprophet/license/src/paydown_gate.py` (Two-Pathway `PC-PAYDOWN-1.0` Gate, `CommonsObligationBinding`, `SemanticInstrumentPolicyBinding`, `to_odrl_jsonld`, Ed25519 acceptance signing), `mediaprophet/license/ontology/rights-instrument-model.ttl` (`hro:` ODRL + SHACL ontology), `mediaprophet/license/contexts/rights-context.jsonld`, `qualiaDB/core-ontologies/{permissive-commons.n3,social-permissive-commons.n3,source-asset-licensing.n3}`, `qualiaDB/crates/qualia-core-db/src/bundle/cbor_ld_manifest.rs::CommonsObligation`, `qualiaDB/crates/qualia-core-db/src/net/qdnf/economics/{obligation,reserve,settle,recover,adapter,consent,router}.rs`, `qualiaDB/crates/qualia-cooperative-core/src/{projects,finance}.rs`.
  - **Proposed:** Live external payment rail settlement adapters (Stripe / ILP / generic rails currently return `Unsupported` in `qdnf/economics/adapter.rs`), full automated calendar-cutoff periodic statement finality and residual disposition workflows (`FUND-01`–`FUND-06`), dedicated standards-exemption workflow adapter (`CONTRACT-AND-IP-ARCHITECTURE.md` §10), and legally adopted production contract text (repository terms explicitly remain working legal drafts pending adoption).
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/semantic-instruments#` (`qinst:`), `https://ns.civics.au/qualiadb/production#` (`qprod:`), `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/license/PC-PAYDOWN-1.0` *(RDFS/SKOS-bridged to legacy `https://ns.webcivics.net/permissive-commons/` `pc:`, `https://ns.webcivics.net/social-permissive-commons/` `spc:`, `https://ns.webcivics.net/license-rights/` `hro:`, `https://ns.webcivics.net/custody#` `custody:`, `https://ns.webcivics.net/source-asset-licensing/` `src-lic:`, `https://ns.webizen.org/semantic-instrument/` `si:`)*
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`

---

## 1. Scope & Architectural Premise

This specification defines the normative technical, ontological, and gatekeeping rules for **`PC-PAYDOWN-1.0`** (Permissive Commons Finite-Recoupment Licensing), the **Humanitarian Licensing Rights and Applied Instruments Ontology (`hro:`)**, **Social Permissive Commons (`spc:`)** exit-persistence semantics, **Source-Asset Licensing (`src-lic:`)** inheritance, and **Pre-Funded Credit Allocation & Periodic Reconciliation** across the QualiaDB, Webizen, Poet, Synth, and Ecopunk ecosystem.

`PC-PAYDOWN-1.0` reconciles two core humanitarian requirements:
1. **Free Personal & Non-Commercial Civics Commons:** Natural persons (`NaturalPerson`) and non-commercial civics expressions (`NonCommercialCivics`) enjoy offline `$0` use without incurring automatic personal debt.
2. **Finite Cost Recovery Without Perpetual Enclosure:** Commercial exploitation compensates creators' audited production costs plus a hard-capped fair return until a finite collective obligation cap (`c_max`) is discharged, after which economic fees automatically extinguish into offline `$0` `pc:PermissiveCommonsDischarged` while authorship attribution (`pc:attributedTo` / `prov:wasAttributedTo`) remains permanent.

> **Normative Boundary (Legal vs. Technical Authority):** As specified in `mediaprophet/license/CONTRACT-AND-IP-ARCHITECTURE.md`, the rights ontology (`hro:`) is the semantic source of truth for system design, the adopted legal text governs according to applicable law, and technical policy implements or evidences selected relations without silently overriding either. Publication of a fee schedule or technical artifact NEVER creates a contractual debt against a non-assenting party.

---

## 2. Two-Pathway `PC-PAYDOWN-1.0` Verification Gate (**Implemented**)

Reference implementation: `mediaprophet/license/src/paydown_gate.py`.

Every commercial or non-commercial licensing decision MUST separate **contractual formation** from **non-licensee statutory reservation** into strictly disjoint pathways.

### 2.1 Actor Classification (`ActorKind`) & Gate Outcomes (`PaydownOutcome`)

| `ActorKind` | Pathway | `PaydownOutcome` | Emitted RDF Class | `licence_granted` | `offline_zero_cost` | `contractual_debt_asserted` | `statutory_notice_reserved` |
| :--- | :--- | :--- | :--- | :---: | :---: | :---: | :---: |
| `NaturalPerson` | `Commons` | `PermittedFreeCommons` | `pc:PermittedFreeCommons` | `true` | `true` | `false` | `true` |
| `NonCommercialCivics` | `Commons` | `PermittedFreeCommons` | `pc:PermittedFreeCommons` | `true` | `true` | `false` | `true` |
| `CommercialEntity` (valid Pathway A acceptance, `c_paid < c_max`) | `PathwayA` | `AcceptedContract` | `custody:PathwayAAcceptedContract` | `true` | `false` | `true` | `true` |
| `CommercialEntity` (valid Pathway A acceptance, `c_paid >= c_max`) | `PathwayA` | `PermissiveCommonsDischarged` | `pc:PermissiveCommonsDischarged` | `true` | `true` | `false` | `true` |
| `CommercialEntity` (missing/invalid acceptance or invalid ledger) | `PathwayB` | `NonLicenseeNotice` | `custody:PathwayBNonLicenseeNotice` | `false` | `false` | `false` | `true` |
| `ExcludedActor` | `PathwayB` | `NonLicenseeNotice` | `custody:PathwayBNonLicenseeNotice` | `false` | `false` | `false` | `true` |

### 2.2 Mandatory Contract Formation Gate (`AcceptanceRecord`)

Pathway A (`AcceptedContract`) MUST NOT activate unless an `AcceptanceRecord` passes fail-closed verification (`_validate_acceptance`):

| Field | Normative Requirement |
| :--- | :--- |
| `terms_hash` | 64-character SHA-256 hex digest matching `expected_terms_hash` (case-insensitive). |
| `release_hash` | 64-character SHA-256 hex digest matching `expected_release_hash` (case-insensitive). |
| `offeror_id`, `offeror_authority` | Non-empty legal/authority identifiers for the licensor. |
| `offeree_id`, `offeree_authority` | Non-empty legal/authority identifiers proving personal capacity or authority to bind a named principal. |
| `acceptance_action` | MUST be in `VALID_ACCEPTANCE_ACTIONS = {"click-accepted", "signed-standard-form", "negotiated", "deed-executed"}`. MUST reject `INVALID_NOTICE_ONLY_ACTIONS = {"public-notice-only", "template-not-accepted", "passive-view", ""}`. |
| `acceptance_receipt_id`, `accepted_at_iso` | Non-empty durable receipt identifier and ISO-8601 timestamp. |
| `commercial_fee_schedule_accepted` | MUST be `true`. |
| `ed25519_public_key_hex`, `ed25519_signature_hex` | Optional; if either is present, BOTH MUST be valid hex and verify via RFC 8032 Ed25519 over `ACCEPTANCE_DOMAIN + SHA3-512(canonical_json(record))`, where `ACCEPTANCE_DOMAIN = b"PC-PAYDOWN-1.0-ACCEPTANCE-V1\x00"`. |

Any missing field, digest mismatch, notice-only action, invalid signature, or prohibited nomenclature check failure MUST fail closed to **Pathway B (`NonLicenseeNotice`)** with `licence_granted = false`, `amount_due_dollars = 0`, `contractual_debt_asserted = false`, and `statutory_notice_reserved = true`.

### 2.3 Finite Paydown Ledger (`PaydownLedgerState`)

- Tracks integer `c_paid >= 0` against finite cap `c_max > 0` denominated in `SEMANTIC_UNIT_URI = "civics:SemanticUnit"`.
- Invalid ledger parameters (`c_paid < 0`, `c_max <= 0`, `unit_uri != "civics:SemanticUnit"`, `unit_rate_dollars < 0`) fail closed to Pathway B (`NonLicenseeNotice`).
- **Automatic Sunset Invariant:** Whenever `c_paid >= c_max` under a verified Pathway A acceptance (or when `CommonsObligationBinding::is_discharged()` holds for a commercial actor), the gate MUST transition automatically to `PermissiveCommonsDischarged` (`offline_zero_cost = true`, `amount_due_dollars = 0`, `contractual_debt_asserted = false`).

### 2.4 Non-Fabrication & Prohibited Harms Rules (`CONTRACT-AND-IP-ARCHITECTURE.md`)

1. **Zero Debt Fabrication:** Public inspection (`public-notice-only`) or unauthorized technical access NEVER establishes contractual assent or contractual debt. Any claim against a non-assenting or excluded actor proceeds solely under applicable statutory copyright, confidentiality, or regulatory pathways.
2. **Operational Clause Taxonomy:** Generated instruments MUST label operative clauses as `grant_boundary`, `condition`, `covenant`, `representation_or_warranty`, `statutory_notice`, or `procedure`.
3. **Prohibited Harms Outside Grant:** Trafficking, forced labour, slavery, exploitation, violence, unlawful surveillance, persecution, coercion, and deliberate evasion of accountability lie permanently outside the IP grant and cannot be authorized by paying a fee or retroactive licence price.
4. **Breach Classification (7 Disjoint Classes):** Licensed & compliant; contract breach inside grant; act outside grant boundary; post-termination act; excluded/non-assenting actor; mandatory statutory exception/defence; third-party harm or illegality.
5. **No Blanket Standards Exemption (**Proposed**):** Membership in or implementation of an external standard (W3C, IETF, IEEE, etc.) does NOT confer an implicit licence; standards permissions require a separately approved bounded instrument.

---

## 3. `CommonsObligation` & `qinst:SemanticInstrument` Policy Parity (**Implemented**)

### 3.1 `CommonsObligation` 20% ROI-Cap Parity (`paydown_gate.py` & `cbor_ld_manifest.rs`)

Both `qualiaDB`'s `CborLdManifest::CommonsObligation` and `license/src/paydown_gate.py::CommonsObligationBinding` enforce integer-cent finite recoupment:

| Field | Type | Rule |
| :--- | :--- | :--- |
| `licence_class` | `String` | Default `"PC-PAYDOWN-1.0"`; projects to `"SocialPermissiveCommons"` once discharged. |
| `production_cost_cents` | `u64` / `int >= 0` | Audited production cost in minor currency units. |
| `roi_cap_percent` | `u8` / `int` | Hard-clamped to `MAX_COMMONS_ROI_PERCENT = 20` (`min(max(0, roi), 20)`). |
| `accumulated_pool_cents` | `u64` / `int >= 0` | Cumulative commercial recoupment credited to the collective pool. |
| `transaction_cost_per_mib_cents` | `u64` / `int >= 0` | Declared transport/transfer cost per MiB (distinct from obligation recovery). |
| `perpetual_fees_prohibited` | `bool` | MUST be `true` under `PC-PAYDOWN-1.0` (`pc:CommonsObligationShape`). |

**Capped Total & Discharge Formula:**
$$\text{total\_capped\_cost\_cents} = \text{production\_cost\_cents} + \left\lfloor \frac{\text{production\_cost\_cents} \cdot \min(\max(0, \text{roi\_cap\_percent}), 20)}{100} \right\rfloor$$

- `is_discharged()` is `true` iff `production_cost_cents <= 0` OR `accumulated_pool_cents >= total_capped_cost_cents()`.
- Note on `permissive-commons.n3` ontology reconciliation: `permissive-commons.n3` defines a broader governance-bounded `pc:RoiMultiplierCapShape` (`pc:roiMultiplier` in `[1.0, 10.0]` under Regime A `pc:SelfExtinguishingCommonsProfile`, defaulting to `pc:CollectivePool`) and an optional Regime B (`pc:OngoingCommercialRoyaltyProfile`) strictly gated by `pc:WellfairFairnessRightsReview` certifying `pc:noNegativeHumanRightsImpact = true`. For `PC-PAYDOWN-1.0` technical capsules and `.hmc` Chronicles, the stricter **20% ROI cap (`roi_cap_percent <= 20`, i.e., `1.20x`)** and `perpetual_fees_prohibited = true` apply by default.

### 3.2 `qinst:SemanticInstrument` Fail-Closed Policy Guardrails (`evaluate_semantic_instrument_policy`)

`SemanticInstrumentPolicyBinding` binds `qinst:SemanticInstrument` (`rdfs:subClassOf si:SemanticInstrument`) to `odrl:hasPolicy`, `prov:wasAttributedTo`, `qinst:governsTraitOrPhenomenon`, `qprod:commonsMaturityTier`, and `CommonsObligationBinding`.

`_check_semantic_instrument_guardrails` MUST reject (failing closed to `permitted = false`, `PathwayBNonLicenseeNotice`) whenever ANY of the following violations occur:
1. Missing/empty `instrument_uri`, `policy_uri`, `attributed_to`, or `governs_trait_or_phenomenon`.
2. Any prohibited vocabulary substring in any URI/metadata field.
3. Any `owl:sameAs` / `owl#sameAs` person-capture predicate in metadata or `actor_relation_predicates`, or `asserts_owl_same_as_person == true`.
4. `perpetual_fees_prohibited == false`, or negative `production_cost_cents` / `accumulated_pool_cents`.
5. Unrecognized `qprod:CommonsMaturityTier` outside `{M0, M1, M2, M3}` (short code or full `qprod:` IRI).
6. **High-Maturity (`M2`/`M3`) AI Self-Attestation Block:** `maturity_tier in {M2, M3}` AND `attested_solely_by_probabilistic_agent == true`.
7. **High-Maturity (`M2`/`M3`) HEX Fallback Block:** `maturity_tier in {M2, M3}` AND `uses_legacy_hex_color_fallback == true` (requires physical `.emf` wave-matter profiles).

`to_odrl_jsonld(binding, decision)` serializes the evaluated binding into W3C ODRL 2.2 JSON-LD referencing `@type: ["qinst:SemanticInstrument", "si:SemanticInstrument"]` and `odrl:hasPolicy`.

---

## 4. `hro:` Humanitarian Rights & Applied Instruments Ontology (**Implemented**)

Reference files: `mediaprophet/license/ontology/rights-instrument-model.ttl`, `mediaprophet/license/contexts/rights-context.jsonld`.

### 4.1 Core Classes & Legal-Effect Taxonomy

- **Rights & Provenance:** `hro:RightsStatement` (`rdfs:subClassOf prov:Entity`) links `hro:position` (`jural:JuralRelation`), `hro:holder`, `hro:counterparty`, `hro:action` (13 SKOS actions: `Inspect`, `Collect`, `Store`, `Process`, `Infer`, `Derive`, `Modify`, `Disclose`, `Publish`, `Delete`, `Audit`, `Delegate`, `Revoke`), `hro:resource`, and mandatory `hro:authoritySource`.
- **Authority Sources (`hro:AuthoritySource`):** `StatuteOrMandatoryLaw`, `CopyrightOrOtherIP`, `AcceptedContract`, `ValidConsent`, `CourtOrRegulatoryOrder`, `BindingOrganisationalRule`, `ProjectPolicy`, `HumanitarianPrinciple`, `MachineProposedMapping`.
- **Legal Instruments (`hro:LegalInstrument`):** `PublicInspectionLicence`, `ContractAndIPLicence`, `RightsGovernedInformationAgreement`, `TransborderTransferSchedule` (all subclasses of `odrl:Policy`), plus `ContributorInstrument`, `ConsentRecord`, `JudgmentOrOrder`.
- **Technical Instruments (`hro:TechnicalInstrument`):** `CapabilityToken`, `IdentityRoleCredential`, `LicenceEntitlementToken`, `AcceptanceReceipt`, `DelegationToken`, `ConsentToken`, `ObligationToken`, `ProvenanceAttestation`, `RevocationRecord`, `LedgerRecord`, `SmartContractExecution`.
- **Legal Effects (`hro:LegalEffect`):** `EvidenceOnly`, `AccessControlEffect`, `ContractuallyRecognised`, `StatutorilyRecognised`, `AdjudicatedEffect` — preventing technical tokens from claiming self-originating legal authority.
- **Creator Investments (`hro:CreatorInvestment`):** `HumanLabourInvestment`, `ComputeAndTokenInvestment`, `InfrastructureInvestment`, `OpportunityCostInvestment`, `SafetyAndComplianceInvestment`, `EnforcementInvestment`.

### 4.2 Mandatory `hro:` SHACL Safeguards

| SHACL Shape | Target Class | Enforced Invariant |
| :--- | :--- | :--- |
| `hro:RightsStatementShape` | `hro:RightsStatement` | Requires `position`, `holder`, `counterparty`, `action`, `resource`, and `authoritySource` (`minCount 1`). |
| `hro:TechnicalInstrumentShape` | `hro:TechnicalInstrument` | Requires `issuer`, `subject`, `authoritySource`, single `legalEffect`, and `revocationMechanism`. |
| `hro:LedgerPrivacyShape` | `hro:LedgerRecord` | Enforces `hro:storesSensitiveData = false` (commitments/references only, never raw sensitive content). |
| `hro:NoAutonomousAdjudicationShape` | `hro:SmartContractExecution` | Enforces `hro:automatedAdjudication = false` and `hro:requiresHumanReview = true`. |
| `hro:CreatorProtectionPolicyShape` | `hro:CreatorProtectionPolicy` | Enforces `publicInspectionNotPermission = true`, `technicalAccessNotPermission = true`, `commercialExploitationRequiresPermission = true`, `mayRefuseOrConditionLicence = true`, `excludedAgentsReceiveNoLicence = true`, and `creatorEconomicSurvivalIsHumanitarianInterest = true`. |
| `hro:CreatorInvestmentShape` | `hro:CreatorInvestment` | Requires single `contributor`, single `investmentCategory`, `valuationMethod`, `evidence`, and `recoveryTreatment`. |
| `pc:CommonsObligationShape` | `pc:CommonsObligation` | Requires single `pc:licenceClass` and `pc:perpetualFeesProhibited = true`. |
| `qinst:SemanticInstrumentPolicyShape` | `qinst:SemanticInstrument` | Requires `prov:wasAttributedTo`, `qinst:governsTraitOrPhenomenon`, and `odrl:hasPolicy`. |

---

## 5. Social Permissive Commons (`spc:`) & Source-Asset Licensing (`src-lic:`) (**Implemented**)

### 5.1 Differentiated Exit Persistence (`social-permissive-commons.n3`)

In any `spc:SocialRelation` among 2+ `values:Agent` parties (where each agent is self-hosted and external platforms are solely an `spc:ExternalPlatformBoundary` interop case), exit (`spc:Dissolving` / `spc:Dissolved`) decomposes `spc:sharedHolding` entries strictly by `spc:PersistenceClass`:

| `spc:PersistenceClass` | Exit Behavior | SHACL Firewall |
| :--- | :--- | :--- |
| `spc:RelationGatedCapability` | **Revokes fast** on exit (`spc:revokesOnExit = true`). Keys, joint accounts, access grants. | — |
| `spc:ThirdPartyAnchoredObligation` | **Persists until external authority** (`spc:persistsUntilAuthority = true`, `spc:anchoredTo` third party, e.g., child guardianship). | `spc:ThirdPartyObligationShape` |
| `spc:CoOwnedRecord` | **Persists, non-erasable unilaterally** (`spc:nonErasableUnilaterally = true`). Shared testimony/memories. | — |
| `spc:ArtifactAttachedRule` | **Persists & travels with artifact** (`spc:travelsWithArtifact = true`, `spc:attachedRule`), surviving exit and transfer (e.g., no-publish prohibition). | `spc:StickyProhibitionShape` |

Coercion under `spc:Asymmetric` power profiles triggers `spc:AsymmetricConsentShape` / `values:CoercedConsentFlag`. Lawful basis (`spc:consentBasis`) spans all 6 GDPR Art. 6 bases (`dpv:LegalBasis`) without collapsing everything to consent.

### 5.2 3D & Hypermedia Conversion Licensing (`source-asset-licensing.n3`)

When converting external 3D/CAD assets (`.glb`/`.gltf`, `.obj`, `.stl`, `.step`, `.dxf`, legacy `.10d`) into `.10d` v2 + `.q42` + `.hmc`:
- **SHACL Firewall (`src-lic:SourceAssetProvenanceShape`):** Every `src-lic:SourceAssetRecord` MUST declare non-empty `src-lic:spdxIdentifier` (`minLength 2`), `src-lic:sourceCrc32c` (matching `.10d` `PRV1` `ProvenanceSidecar`), and UTF-8 `src-lic:attributionNotice` (`minLength 3`). Stripping source licence metadata is forbidden.
- **High-Water-Mark N3Logic Rules:** Every `src-lic:ConvertedEmbodiment` derived via `prov:wasDerivedFrom` inherits `pc:attributedTo` from every `src-lic:originalCreator` with `src-lic:requiresAttributionPreservation = true`. Any derivation from `src-lic:AuthorMoralRightsQualiaCcByNcNd` locks `commercialUsePermittedWithoutSettlement = false` and `derivativesPermittedOutsideEcosystem = false`.

---

## 6. Pre-Funded Credit Allocations & Periodic Reconciliation

Reference specifications: `ecopunk/docs/planning/tech/{semantic-agreements-and-compensation.md,credit-allocations-and-periodic-reconciliation.md}`; native code owners: `qualiaDB/crates/qualia-core-db/src/net/qdnf/economics/` (**Implemented** core invariants) and `qualiaDB/crates/qualia-cooperative-core/src/finance.rs` (**Implemented** ledger).

### 6.1 Three-Balance Separation Invariant (**Implemented** in QDNF / **Proposed** for Full Period Workflow)

Systems MUST maintain three strictly distinct, linked records without substituting one for another:
1. **Provider Allocation (`REQ-CREDIT-001`–`006`):** What spending has been explicitly authorized and pre-funded (`funded`, `available`, `reserved`, `consumed/settled`, `returned`, `delegated`, `disputed/reversed`). Exceeding authorized backing MUST NOT silently create provider debt or overdraft.
2. **Contribution / Commons Obligation (`qdnf/economics/obligation.rs`):** What compensation remains due, enforcing the finite pool invariant:
   $$S + W + H \le T$$
   where $S$ = settled recovery, $W$ = authorized non-cash discharge, $H$ = active holds, and $T$ = finite obligation target.
3. **Settlement Record (`qdnf/economics/settle.rs`):** What verified event actually discharged which obligation. A pre-funding reservation, period statement, queued wallet event, or token transfer is NOT settlement unless verified under the operative agreement.

### 6.2 Provider-Controlled Residuals & Authority Boundaries (`REQ-CREDIT-005`–`011`)

- At period cutoff, unspent available credit remains provider-attributed and follows explicit provider instructions: **Return**, **Carry-Forward**, or **Delegate** to a named cause/purpose. Unused credit MUST NOT auto-convert into provider-independent revenue, an uninstructed donation, or an automatic renewal.
- **Unit-Safety Firewall (`REQ-AGR-004`, `REQ-CREDIT-009`):** Effort minutes, capital cents, token minor units, and resource metrics MUST NOT be summed without an explicit ratified valuation/conversion agreement.
- **Consent & Budget Independence (`qdnf/economics/{consent,router}.rs`, `REQ-CREDIT-011`):** Payment NEVER enlarges human consent scope, data/device authority, or host resource budgets. No-charge human-rights use is NEVER recorded as a payment, contribution waiver, or personal debt.
- **Rail Honesty (`qdnf/economics/adapter.rs`):** In-process test settlement MUST NOT be represented as external rail settlement; external rail adapters returning `Unsupported` remain explicitly unimplemented (**Proposed** under `FUND-01`–`FUND-06`).

---

## 7. Conformance Checklist

| Conformance ID | Requirement | Status |
| :--- | :--- | :--- |
| `PC-CONF-01` | `NaturalPerson` and `NonCommercialCivics` evaluate to `PermittedFreeCommons` (`$0` offline, zero contractual debt). | Implemented |
| `PC-CONF-02` | `CommercialEntity` without valid `AcceptanceRecord` or with notice-only action fails closed to `PathwayBNonLicenseeNotice` (`licence_granted = false`, `contractual_debt_asserted = false`). | Implemented |
| `PC-CONF-03` | `CommercialEntity` with verified Pathway A acceptance and `c_paid >= c_max` sunsets automatically to `PermissiveCommonsDischarged` (`$0` offline). | Implemented |
| `PC-CONF-04` | `CommonsObligation` enforces `roi_cap_percent <= 20` and `perpetual_fees_prohibited = true`. | Implemented |
| `PC-CONF-05` | `qinst:SemanticInstrument` policy gate rejects `M2`/`M3` AI self-attestation, `M2`/`M3` HEX fallback, `owl:sameAs` person capture, and prohibited terminology. | Implemented |
| `PC-CONF-06` | `hro:` SHACL rejects `SmartContractExecution` autonomous adjudication and raw sensitive data on `LedgerRecord`. | Implemented |
| `PC-CONF-07` | `spc:` exit decomposition preserves `CoOwnedRecord`, enforces sticky `ArtifactAttachedRule`, and locks `ThirdPartyAnchoredObligation` until authority. | Implemented |
| `PC-CONF-08` | Pre-funded credit reconciliation preserves `S + W + H <= T`, zero automatic overdraft, and provider-directed residuals. | Core Invariants Implemented / Full Period & Live Rails Proposed |
