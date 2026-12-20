# Semantic Instrument Unification, Guardianship Regimes & Ontological Currencies Standard

- **Spec ID:** `WCTS-0032`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification
- **Code Alignment Baseline:**
  - **Implemented:** `qualiaDB/core-ontologies/{semantic-instruments.n3,semantic-instrument-shapes.n3,semantic-instrument-capability-profile.n3,top-level-entity-agent-guardianship.n3,ontological-currencies.n3}`, `qualiaDB/crates/qualia-core-db/src/semantic_instruments/{manifest.rs,wgsl_bridge.rs,wgsl_bridge_capsules.rs,wgsl_bridge_shaders.rs,execution/runner.rs}`, `qualiaDB/core-ontologies/v19-bridge.n3` (`qinst:SemanticInstrument rdfs:subClassOf si:SemanticInstrument`), `WIP/docs/V1.9-V1.3-RECONCILIATION-BRIDGE.md` §1.2.
  - **Proposed:** Sector-profile endorsement governance authority (`D9` held in `semantic-instruments.n3`), canonical package content-digest algorithm standardization beyond current SHA-256 (`D3` noted in `semantic-instruments.n3`), and full GPU execution dispatch of arbitrary user-authored `qinst:` capsules beyond the 3 reference physics capsules + 6 core reference evaluators currently wired in `runner.rs` / `wgsl_bridge.rs`.
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/semantic-instruments#` (`qinst:`), `https://ns.civics.au/license/PC-PAYDOWN-1.0` *(RDFS-bridged to `https://ns.webizen.org/semantic-instrument/` `si:`, `https://ns.webcivics.net/top/` `qtop:`, `https://ns.webcivics.net/guardianship/` `grd:`, `https://ns.webcivics.net/ontological-currency/` `oc:`, `https://ns.webcivics.net/capability/` `cap:`, `https://ns.webcivics.net/values/` `values:`)*
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`

---

## 1. Scope & Single Unified Instrument Architecture

This specification establishes the normative unification of **`qinst:SemanticInstrument`** (v1.9 specialist algorithmic & physics capsules) with **`si:SemanticInstrument`** (SI-01 governance, packaging, capability/RPL, and fail-closed execution framework), together with the co-primary **Entity / Agent / 4-Regime Guardianship Triad (`qtop:`/`values:`/`grd:`)** and the **6-Class Ontological Currencies (`oc:`)** unit-conflation firewall.

**Normative Resolution (Zero Fork):**
```turtle
qinst:SemanticInstrument rdfs:subClassOf si:SemanticInstrument .
```
Every `qinst:SemanticInstrument` is a strict specialization of `si:SemanticInstrument` and inherits all `si:` governance primitives: immutable `si:InstrumentRelease`, collectable `si:InstrumentPackage`, named `si:EntryPoint`, fail-closed `si:HonestyPolicy`, bounded `si:ResourceLimits`, deterministic `si:TestManifest`, digested `si:BadgePresentation`, `si:Attestation`, `si:HostCapabilityGrant`, and `si:ExecutionReceipt`.

---

## 2. Core `si:` & `qinst:` Identity, Lifecycle & Distinction Invariants (**Implemented**)

Reference ontologies: `core-ontologies/semantic-instruments.n3`, `core-ontologies/semantic-instrument-shapes.n3`, `core-ontologies/semantic-instrument-capability-profile.n3`.

### 2.1 Mandatory Identifier Separation (Zero Collapse)

1. **Five Distinct Identifiers:** The abstract `si:SemanticInstrument` (`si:instrumentId`), immutable `si:InstrumentRelease` (`si:releaseId`), collectable `si:InstrumentPackage` (`si:packageId`), `si:BadgePresentation`, and any `si:Attestation` / `si:CapabilityCredential` MUST have distinct IRIs/DIDs. `InstrumentManifest::validate()` fails closed if `instrument_id == release_id`.
2. **Who / Tool / Claim Separation:** Living persons (`values:NaturalPerson`) are modeled in RDFS + SHACL (never `owl:Thing`) and MUST NEVER be typed as or linked via `owl:sameAs` to an instrument, release, package, or result claim (`si:WhoToolClaimCollapseFlag`, `si:InstrumentRelease-notAPerson`).
3. **Artwork Is Not Proof:** A `si:BadgeAsset` (static image or `.10d` animated visual) MUST be digested (`si:assetDigest`) with `si:accessibleText`, and MUST NEVER be typed as `si:Attestation` (`si:ArtworkAsProofFlag`).
4. **Skill vs. Capacity vs. Runtime Permission:** `cap:Capability` (skill), `si:CapacityGrant` (professional licence/mandate), and `si:HostCapabilityGrant` (least-privilege runtime host access) are pairwise disjoint (`si:CapabilityPermissionCollapseFlag`).
5. **Signature Is Origin, Not Truth:** `si:HonestyPolicyShape` mandates `si:signatureIsNotTruth = true` and `si:incompleteInputBehaviour` in `{si:Held, si:FailClosed}`.
6. **Multi-Dimensional Lifecycle:** Implementations MUST NOT collapse the 6 orthogonal lifecycle dimensions: `AuthoringState` (`Draft..ReviewReady`), `PublicationState` (`Unpublished|Published|Withdrawn|Superseded|Revoked`), `ResolutionState` (`Unresolved..IntegrityFailed`), `InstallationState` (`NotCollected|Collected|Installed`), `TrustState` (`Unassessed..LocallyTrusted`), and `ActivationState` (`Inactive|Active|Suspended|PolicyRefused`). Revoked/withdrawn/superseded releases MUST NEVER be presented as active (`si:RevokedPresentedAsActiveFlag`).
7. **Content Category Honesty:** Every release MUST declare `si:ContentCategory` (`Demo`, `Reference`, or `Operational`). `Demo` and `Reference` seeds fail closed (`InstrumentError::DemoUnlabelled`) if `honesty_notice` omits explicit seed labelling.
8. **Capability & RPL Profile (`semantic-instrument-capability-profile.n3`):** `si:CapabilityCredential` MUST reference `si:assessmentInstrument` (`si:InstrumentRelease`) without becoming it (`si:AwardIsInstrumentFlag`). Unavailable evidence (`si:evidenceUnavailable = true`) MUST report `si:unresolvedEvidence` and MUST NOT be coerced into an unmet capability (`si:MissingEvidenceTreatedAsAbsenceFlag`).

---

## 3. Canonical Manifest Format v1.0.0 & Legacy Compatibility (**Implemented**)

Reference implementation: `qualiaDB/crates/qualia-core-db/src/semantic_instruments/manifest.rs`.

| Constant / Field | Normative Value / Type | Semantics |
| :--- | :--- | :--- |
| `COLLECTABLE_FORMAT_VERSION` | `"1.0.0"` | Canonical format version emitted for all new v1.9 `si:`/`qinst:` collectables. |
| `LEGACY_COLLECTABLE_FORMAT_VERSION` | `"0.1.0-demo"` | Accepted on read by `is_supported_format_version()` for backward compatibility. |
| `QINST_SEMANTIC_INSTRUMENT_CLASS` | `"https://ns.civics.au/qualiadb/semantic-instruments#SemanticInstrument"` | Canonical `qinst:` class IRI. |
| `SI_SEMANTIC_INSTRUMENT_CLASS` | `"https://ns.webizen.org/semantic-instrument/SemanticInstrument"` | Base `si:` class IRI. |
| `PC_PAYDOWN_POLICY_URI` | `"https://ns.civics.au/license/PC-PAYDOWN-1.0"` | Canonical finite-recoupment ODRL policy URI (`WCTS-0031`). |

### 3.1 `InstrumentManifest` & Flattened `QinstSpecializationMetadata`

`InstrumentManifest` requires 18 non-empty core fields (`format_version`, `instrument_id`, `release_id`, `version`, `name`, `purpose`, `prohibited_interpretation`, `domain`, `ontology_reference`, `entry_point`, `citation`, `honesty_notice`, `incomplete_input`, `result_kind`, `licence`, `authored_by`, `accessible_text`, `visual_media_type`) plus `content_category`, `content_digest`, and `#[serde(flatten)] extra: BTreeMap<String, Value>`.

When specializing `si:SemanticInstrument` (`specializes_si == true`, `instrument_class == QINST_SEMANTIC_INSTRUMENT_CLASS`, or `wgsl_entry_point.is_some()`), `QinstSpecializationMetadata` binds flattened top-level keys:
- `specializes_si: bool`
- `instrument_class: String`
- `wgsl_entry_point: Option<String>`
- `wesl_module_path: Option<String>`
- `governs_trait_or_phenomenon: Option<String>`
- `odrl_policy_uri: Option<String>` (**mandatory** — fail-closed `MissingField("odrl_policy_uri")`)
- `prov_was_attributed_to: Option<String>` (**mandatory** — fail-closed `MissingField("prov_was_attributed_to")`)

---

## 4. `si:EntryPoint` ↔ Prism-Validated WESL/WGSL Bridge & Execution Runner (**Implemented**)

Reference implementations: `qualiaDB/crates/qualia-core-db/src/semantic_instruments/{wgsl_bridge.rs,execution/runner.rs}`.

### 4.1 `WgslInstrumentEntrypoint` (`WeglInstrumentEntrypoint` Alias)

`WgslInstrumentEntrypoint` (re-exported as `pub type WeglInstrumentEntrypoint = WgslInstrumentEntrypoint;` per Reconciliation Bridge §1.2) binds a named `si:EntryPoint` directly to a WESL module and WGSL compute entry point (never a bespoke numeric Host ID):

```rust
pub struct WgslInstrumentEntrypoint {
    pub si_entry_point: String,
    pub wesl_module_path: String,
    pub wgsl_entry_point: String,
    pub trait_or_phenomenon_uri: String,
}
```

### 4.2 Reference `qinst:` Physics Capsules (`QinstCapsuleKind`)

| Entry Point Constant | `QinstCapsuleKind` | Physical Governing Law & Fail-Closed Bounds |
| :--- | :--- | :--- |
| `qinst.euler_bernoulli.branch_sway` | `EulerBernoulliBranchSway` | Cantilever second moment $I = \frac{\pi}{4} r^4$, flexural rigidity $EI$, tip deflection $\delta = \frac{F L^3}{3 EI}$, fundamental $\omega_0 = \frac{\beta_1^2}{L^2}\sqrt{\frac{EI}{\rho \pi r^2}}$ ($\beta_1^2 = 3.5160152685$), phase lag $\arctan(\eta)$. |
| `qinst.kirchhoff.radiative_thermal` | `KirchhoffRadiativeThermal` | Energy conservation fail-closed check $|\rho + \tau + \alpha - 1.0| \le 10^{-5}$; absorbed $P_{\text{abs}} = \alpha E_{\text{inc}}$; LWIR emission $P_{\text{em}} = \varepsilon_{\text{LWIR}} \sigma (T_s^4 - T_{\text{sky}}^4)$ ($\sigma = 5.670374419 \times 10^{-8}\text{ W m}^{-2}\text{ K}^{-4}$); $\frac{dT}{dt} = \frac{P_{\text{abs}} - P_{\text{em}}}{\rho d c_p}$. |
| `qinst.monin_obukhov.convective_cooling` | `MoninObukhovConvectiveCooling` | Convective transfer $h_c = h_0 + k_u u^{0.8}$; sensible flux $H = h_c (T_s - T_a)$; cooling rate $\frac{dT}{dt} = -\frac{H}{\rho d c_p}$. |

### 4.3 End-to-End Validation & Execution Pipeline (`execute_qinst_capsule` & `run_entry`)

1. **Governance Pre-Check (`validate_qinst_capsule_wgsl`):** Rejects empty `odrl_policy_uri`, empty `prov_was_attributed_to`, or `honesty_fail_closed == false`.
2. **WESL Linking & Prism Validation:** Registers `FROZEN_ABI_MODULE_PATH` (`FROZEN_ABI_WGSL`) in `etalon_wgsl_forge::wesl_linker::WeslModuleRegistry`, links `wesl_source`, computes `linked_source_hash`, and under feature `gpu-runtime` executes `etalon_wgsl_forge::certify::validate_wgsl(&linked.wgsl)` verifying `report.prism_validated == true` and presence of `wgsl_entry_point`. Without `gpu-runtime`, reports `prism_validated = false` and `prism_status = "prism-validate-disabled-non-gpu-profile"` honestly (never fabricating validation).
3. **Deterministic `si:TestManifest` Verification (`verify_qinst_test_manifest`):** Rejects empty `test_vectors`. Every `DeterministicVector` MUST evaluate within `tolerance` with finite outputs before live inputs are evaluated.
4. **Fail-Closed `si:HonestyPolicy` (`enforce_honesty_inputs`):** Checks every `HonestyInputRequirement` (`HonestyInputDomain::M64 | Emf`), rejecting missing keys (`InstrumentError::MissingInput`), non-finite values, non-positive values when `strictly_positive`, negative values, or values outside `[0, 1]` when `unit_interval`.
5. **Runner Dispatch (`execution/runner.rs`):**
   - `preflight()` activates only `closed` installs in `LocalRegistry`.
   - `run_entry()` checks cancellation, allowed entry points (`"assess"`, `"recognise"`, or registered `is_qinst_wgsl_entry_point()`), and resource budgets (`max_steps > 0`, `input.len() <= max_input_bytes`).
   - Empty input returns `RunOutcome::Held` with an `ExecutionReceipt` (never fabricating default inputs).
   - Emits `ExecutionReceipt` binding `release_id`, `content_digest`, `lock.digest()`, `entry_point`, SHA-256 input/output commitments, optional `parent_receipt`, and `outcome`.

---

## 5. Top-Level Entity, Agent & 4-Regime Guardianship Triad (**Implemented**)

Reference ontology: `qualiaDB/core-ontologies/top-level-entity-agent-guardianship.n3`.

Living beings and identifiable world subjects form a co-primary RDFS + SHACL triad (`qtop:Entity`, `values:Agent`, `grd:GuardianshipRelation`) explicitly guarded against `owl:Thing` reduction (`qtop:LivingEntityNotThingShape`, `sh:not qtop:NotOwlThingShape`):

- **`qtop:Entity` Subclasses:** `self:Living`, `self:HumanBeing`, `qtop:PlaceOrEcosystemEntity`, `qtop:InstitutionalEntity` (`SchoolEntity`, `BusinessEntity`, `ClinicalOrWelfareEntity`, `CooperativeEntity`, `jur:Jurisdiction`), `qtop:ArtefactOrApparatusEntity`, `qtop:ExpressiveOrKnowledgeWork`, `qtop:VirtualEntity` (plus `qtop:VirtualProperty`).
- **Multi-Principal & Entity Contexts:** `values:Agent rdfs:subClassOf qtop:Entity` (`skos:closeMatch foaf:Agent, prov:Agent`, never `owl:sameAs`). Software agents (`agent:software rdfs:subClassOf values:ArtificialAgent`) MUST bind $\ge 1$ directing principal via `qtop:hasPrincipal` (`grd:ArtificialAgentGuardianShape`) and MAY bind 0..N institutional/jurisdictional context frames via `qtop:inEntityContext`.

### 5.1 Four Mutually Disjoint SHACL-Guarded `grd:GuardianshipRelation` Regimes

Every `grd:GuardianshipRelation` requires `grd:guardian` (`values:Agent`), `grd:subject` (`qtop:Entity`), `grd:authorityBasis`, and `grd:effectivity` (`sense:EffectivityInterval`), with optional `grd:quorumThreshold` and `grd:controlStage` (`GuardianSole` | `CoSigned` | `PrincipalSole`):

| Regime Class | Subject / Guardian Constraint | Normative Scope & N3Logic Rule |
| :--- | :--- | :--- |
| `grd:HumanSupportedAgencyGuardianship` | Subject MUST be `values:NaturalPerson`. | Supported agency (UN CRC, UN CRPD, WellFair) — never ownership. Infers `?p values:inherentDignity true`. |
| `grd:EcologicalAndCulturalCustodianship` | Subject is living species, place/watershed, or TK/BC commons. | Custodial duty and protective standing — never commodification. |
| `grd:CollectiveFiduciaryStewardship` | Guardian MUST be `values:NaturalPerson` (M-of-N stewards). | Downward human accountability for `LegalPerson` / `CooperativeEntity` / Commons pool. Infers `?lp values:controllingMind ?np`. |
| `grd:InstrumentalApparatusGuardianship` | Subject is `values:ArtificialAgent` or paired hardware device. | Enforces zero accountability vacuum. Infers `?a values:actsFor ?g`. |

Each regime's SHACL shape explicitly forbids membership in the other three regimes (`sh:not`) and forbids `owl:Thing`.

---

## 6. Ontological Currencies & Six-Class Unit-Conflation Firewall (**Implemented**)

Reference ontology: `qualiaDB/core-ontologies/ontological-currencies.n3`.

An `oc:OntologicalCurrencyInstrument` is carried as signed W3C CBOR-LD (`0xD9 0x05 0x01`) + `COSE_Sign1` (`Ed25519 + ML-DSA`) + 48-byte `NQuin48` records. Every instance MUST satisfy `oc:OntologicalCurrencyInstrumentShape` (never `owl:Thing`):
- Exact integer mantissa `oc:quantityCoefficient` (`xsd:integer`, **never** `f64`) and non-negative `oc:decimalScale` ($\text{value} = \text{quantityCoefficient} \times 10^{-\text{decimalScale}}$).
- Mandatory `oc:unitIri`, cryptographic `oc:agreementDigest`, and single `oc:finalityState` (`Observed` | `Recorded` | `PendingSettlement` | `Settled` | `Retired` | `Discharged` | `Voided`).

### 6.1 Six Mutually Disjoint Instrument Classes

No class may be summed with or converted into another without an explicit ratified valuation/conversion agreement; each SHACL shape carries five `sh:not` disjointness clauses:

| # | Class | Purpose & Specific Properties |
| :---: | :--- | :--- |
| 1 | `oc:ResourceObservationUnit` | Non-monetary physical/compute observation (`oc:meterKind`, `oc:observationQuality`); `Unknown` is never encoded as zero or debt. |
| 2 | `oc:ContributionProvenanceUnit` | Non-tradable moral-rights & contribution record (`oc:contributor` `values:NaturalPerson`, `oc:workScope`, `oc:evidenceRef`). |
| 3 | `oc:FiniteRecoveryShare` | Self-extinguishing Permissive Commons recovery share (`S + W + H <= T`; `oc:poolId`, `oc:beneficiary`, `oc:targetRecoveryCap`). |
| 4 | `oc:ProviderAllocationCredit` | Pre-funded allowance bounded to `oc:authorizedBacking` (`oc:provider`, `oc:periodId`, `oc:unusedCreditInstruction`: `ReturnToProvider` \| `CarryForward` \| `DelegateToCommonsPool`). |
| 5 | `oc:ScopedEntitlementVoucher` | Purpose-scoped humanitarian/welfare voucher or mutual-credit instrument (`oc:entitlementScope`, `oc:clearingLimit`). |
| 6 | `oc:FiduciarySettlementUnit` | Real settled monetary/asset unit (`oc:settlementRail`, `oc:treasuryPurpose`: `OperationalTreasury` \| `ProjectFundingEscrow` \| `RoyaltyAndCompensationPool` \| `TaxAndSuperEscrow` \| `BountyEscrow` \| `PersonalSanctuaryVault`). |

---

## 7. Conformance Checklist

| Conformance ID | Requirement | Status |
| :--- | :--- | :--- |
| `SI-CONF-01` | `qinst:SemanticInstrument` specializes `si:SemanticInstrument` and requires `odrl_policy_uri` + `prov_was_attributed_to`. | Implemented |
| `SI-CONF-02` | Manifest emits `"1.0.0"`, reads `"0.1.0-demo"` legacy compat, rejects `instrument_id == release_id`, and rejects unlabelled `Demo`/`Reference` seeds. | Implemented |
| `SI-CONF-03` | `WgslInstrumentEntrypoint` links via `WeslModuleRegistry`, runs Prism validation under `gpu-runtime`, verifies `si:TestManifest` vectors, and enforces fail-closed `si:HonestyPolicy`. | Implemented |
| `SI-CONF-04` | Empty input to `run_entry` yields `RunOutcome::Held` with commitment-bound `ExecutionReceipt`; unknown entry points fail `UnknownEntryPoint`. | Implemented |
| `SI-CONF-05` | All 4 `grd:GuardianshipRelation` subclasses enforce mutual disjointness, `sh:not owl:Thing`, and mandatory `qtop:hasPrincipal` on `values:ArtificialAgent`. | Implemented |
| `SI-CONF-06` | All 6 `oc:OntologicalCurrencyInstrument` subclasses enforce integer-scaled math, `unitIri`, `agreementDigest`, `finalityState`, and mutual disjointness. | Implemented |
