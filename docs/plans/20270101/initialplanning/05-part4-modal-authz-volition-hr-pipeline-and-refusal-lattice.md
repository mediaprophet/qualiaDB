# `05` — Part IV Alignment Spec: Modal AuthZ, Volition, Human-Rights Pipeline & Refusal Lattice (§§14–18)

**Copyright (c) 2026–2027 Timothy Charles Holborn.** Licensed under Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`), transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Article 27(2) and ICESCR Article 15(1)(c)).

**Source Coverage:** `sourcedoc` lines `745–1576` (`§§14–18`).  
**Governing Decisions:** [`DEC-01` (`predicate[0..7]` opcodes)](./01-codebase-alignment-and-divergence-ledger.md#dec-01--48-byte-nquin-bit-layout-reconciliation-preserve-frame_layoutrs-adr-0001--adr-0008), [`DEC-02` (new `crates/qualia-authz`)](./01-codebase-alignment-and-divergence-ledger.md#dec-02--crate--repository-topology-reconciliation-main-vs-00418-vs-adr-0001), [`DEC-03` (64B structs)](./01-codebase-alignment-and-divergence-ledger.md#dec-03--audit--corrections-of-all-eight-reprc-align8-binary-structs).

---

## 1. §14 — Normative Actor Classification (`Classes A–E`) & Fee-Switching

Deterministic output of `AuthBraidAssessment` consumed by `qualia-license`, `qualia-core-db/src/domain_licence`, `mediaprophet/license/src/paydown_gate.py`, and the `:4242` `QDNF` 5-meter daemon:

| Class | Code | Trigger Condition | Fee / Recoupment & Rights Posture | Codebase Integration |
| :--- | :---: | :--- | :--- | :--- |
| **Class A** | `0x01` | `bel_natural_bps >= 6_000` (or `>= 4_000` under `Mode M3` `ImpairedFacultyCompensation`), `org_or_role_vc_digest == 0`, zero coercion/non-natural breach | **Zero-Fee Personal Sanctuary** (`PC-PAYDOWN-1.0` natural-person exemption); full `Sphere::Selfhood` custody | `domain_licence` `RepresentedPrincipalContext` blocks commercial proxy claiming Class A! |
| **Class B** | `0x02` | Unrevoked `ID-31` `HumanitarianCommonsVC` / accredited civics co-op | **Zero-Fee Humanitarian/Civics Commons** (note: no-charge use ≠ payment or debt discharge per `ecopunk/AGENTS.md`) | `qualia-license`, `qualia-juris` Geneva IHL carve-outs |
| **Class C** | `0x03` | Presents `ID-30` `OrganizationalMandateCredential` or commercial lineage (`C-08`) | **Commercial Recoupment Stream** (`70/20/10` finite paydown, `$34.50/hr` AUD living-floor checks); work isolated inside `COMP-06` | `qualia-license::recoupment`, `license/src/paydown_gate.py`, `qualia-cooperative-core` |
| **Class D** | `0x04` | Presents `ID-05` `AgentExecutionVC` (`Mode M1/M2`) | Personal/local dev agents inherit parent Class A scope *strictly* for local non-commercial work; enterprise fleets metered | `qualia-vault::voucher` (`ScopedVelocityEnvelope`) |
| **Class E** | `0x05` | `bel_non_natural_bps >= 5_000` w/o `ID-05`, `bel_anomaly_or_coercion_bps >= 5_000`, or uncredentialed scraper | **`0x42 QdnfTariffRequired` / Quarantine** | `qualia-qdnf`, `qualia-carriage` (`QdnfCarriageMicroTick`), `webizen-host` |

---

## 2. §15 — Modal-Logic Authorisation (`qualia-authz`) & Silent `ProximitySafetyVeil`

### 2.1 AuthN → AuthZ Functorial Firewall
- **Rule:** Authentication (`qualia-authority::evaluate_braid`) **never** directly grants resource access. Every read/write/export/co-sign passes through `qualia-authz::evaluate_modal_policy(AuthBraidAssessment, PersistentPresenceState64, ContextFurnishingFrame, target_graph) -> ModalAuthzDecision64`.
- **Placement (`DEC-02`):** Create new `#![no_std]` crate `crates/qualia-authz` depending downward on `qualia-vault` and `qualia-authority` (using `qualia-core-db/src/governance/webizen/` `SlgArena` through a clean adapter trait — zero circular deps).

### 2.2 Four Native Logic Modalities (`predicate[0..7]` per `DEC-01`)
| Modality | Canonical Opcodes (`qualia-core-db`) | Role in `qualia-authz` |
| :--- | :--- | :--- |
| **Deontic (SDL+)** | `0x10` `OP_OBLIGATE`, `0x11` `OP_PERMIT`, `0x12` `OP_FORBID` (+ `0x13..0x17`, `DEFEATER_BIT` bit 63) | Permissions, obligations, prohibitions, defeasible overrides (`modalities/logic/deontic.rs`) |
| **Epistemic** | `0x20` `OP_KNOW`, `0x21` `OP_BELIEVE`, `0x22` `OP_DOUBT` | Belief-bounded visibility & `epistemic_veil_mode` (`0x00` Transparent, `0x21` Blur, `0x22` SilentNonExistenceVeil) |
| **Paraconsistent** | `0x30` `OP_ISOLATE`/`CONTRADICTION`, `0x31` `OP_CONTRADICTION_SCORE`/`GLUT`, `0x32` `OP_PARACONSISTENT_MERGE`/`BELNAP_BOTH` | Worker counter-records, `AdhesionUnderStructuralProtest` (`0x30`), benign cover view (`0x32`) without explosion |
| **Temporal (LTL)** | `0x40` `GLOBALLY` (□), `0x41` `FINALLY` (◇), `0x42` `NEXT` (○), `0x43` `UNTIL` (U), `0x44` `RELEASE` / CooldownHold (R) | Lease expiry, `0x43` right-to-disconnect quiet queue, `0x44` safety-veil cooldown hysteresis |

*(Note: Preserve exact `predicate[0..7]` encoding via `frame_layout::pack_predicate`; do NOT pack opcodes into `parity` as drafted in v3.2 §4.3.)*

### 2.3 Domestic-Violence & Coercive-Control `ProximitySafetyVeil` (`qauthz:ProximitySafetyVeil`)
- **Scenario:** Even when the survivor is authenticated at `T4` (`bel_intended_principal_bps >= 9,500`), if a user-configured restricted person's salted BLE IRK / Wi-Fi MAC / voice formant (`BIO-08`) / second-face (`BIO-05/06`) is detected nearby:
  1. Sets `epistemic_veil_mode = 0x22` (`SilentNonExistenceVeil`) over selected escape-plan, shelter, legal, and support graphs (`COMP-07` / tagged subgraphs).
  2. Immediately zeroizes live `CDEK` RAM pages for those graphs.
  3. Sets `suppress_pulse_notifications = 0x01` (silences chimes/toasts/watch alerts — zero error popup or visual giveaway!).
  4. Enforces LTL `0x44` cooldown hysteresis (`ltl_cooldown_clear_ns`) **plus** `require_active_all_clear_gesture = 0x01` (timer expiry alone cannot lift the veil).
  5. Emits `ModalAuthzDecision64` (64B, `align(8)`, keyed `BLAKE3-128` MAC binding AuthN digest → AuthZ verdict).

---

## 3. §16 — *Forum Internum*, Anti-Coercion Ontology & `REL-01..08` Relationship Charters

### 3.1 Cognitive Liberty & Five Coercion Vectors
Models `qvol:*` volitional postures (`FreelyWilled = 0x01`, `SupportedCoAgency = 0x02`, `AdhesionProtest = 0x03`, `NudgeTainted = 0x04`, `AcuteDuressDecoy = 0x05`) across 5 bit-flagged coercion vectors:
1. Physical duress / threat
2. Economic adhesion ("take-it-or-leave-it" utility/welfare/work/housing contracts)
3. Cognitive / algorithmic manipulation (countdown dark patterns, parasocial AI hooks, "token-maxing")
4. Social / peer coercion
5. Epistemic gaslighting / shadow-coaching (`qtool:hiddenCoachingAgent`)

### 3.2 Eight Self-Defined Inter-Agent Relationship Archetypes (`REL-01`–`REL-08`)
| Code | Charter Class | Domain → Codomain | Key Boundary / Safeguard |
| :---: | :--- | :--- | :--- |
| **`REL-01`** | `PersonalFiduciaryCharter` | `STRAT-1 → STRAT-3` (`webizen:InformaticsFiduciary`) | Undivided loyalty (`10,000 bps`) to principal's `Sphere::Selfhood` |
| **`REL-02`** | `SupportiveToolCharter` | `STRAT-1 → STRAT-3` (`qtool:SupportiveInstrument`) | Task-scoped (`Poet`, `Synth`, local `.p64`); zero independent authorship |
| **`REL-03`** | `AdversarialCounterpartyAgentCharter` | `STRAT-1 ↔ STRAT-3` (external bot) | Explicit foreign allegiance; strips parasocial hooks & urgency timers |
| **`REL-04`** | `KinshipAndMutualCareCharter` | `STRAT-1 ↔ STRAT-1` | Reciprocal/asymmetric care over chosen `COMP-01/04`; unilateral pause/revoke |
| **`REL-05`** | `StructuredNeutralChannelCharter` | `STRAT-1 ↔ STRAT-1` (estranged co-parent) | Typed logistics-only schema (`P_shared`, `0x32`); drops abuse, seals location |
| **`REL-06`** | `SupportedCoAgencyCharter` | `STRAT-1 ↔ STRAT-1` (CRPD Art. 12 / CRC) | Non-binary co-agency + `principalProtectiveVeto` + maturing age bands |
| **`REL-07`** | `BoundedOrganizationalMandateCharter` | `STRAT-1 ↔ STRAT-4` (`PersonaFicta`) | Strict `COMP-06` isolation; `0x43` right-to-disconnect queue; zero bossware |
| **`REL-08`** | `ConfidentialCivicPactCharter` | `STRAT-1 ↔ STRAT-1/4` (source/guild) | Pairwise-unlinkable `did:qi`; blind QDNF carriage; `SLH-DSA` `.qar` `0x30` |

### 3.3 N3Logic / SHACL Rules & Binary Struct
- **Executable rules:** (a) Adhesion-under-protest seals bitemporal `0x30` `StructuralDuressReservation` in `.qar` while letting survival transactions complete; (b) Prompt neutralization rewrites manipulative agent framing into plain-fact `Aether` cards and marks secondary waivers `CognitiveNudgeTaintedAssent`; (c) Right-to-disconnect holds non-emergency Class C traffic until next contracted shift.
- **Struct:** `qualia-authz::AgentCharterAndVolition64` (64B, `align(8)`, `DEC-03`: zero-check `reserved_pad: [u8; 6]`).
- **Existing Codebase Bridge:** Extend `crates/qualia-core-db/src/governance/consent_contract.rs`, `modalities/logic/deontic.rs`, and `crates/qualia-client-core/src/{consent_credential.rs, duty_of_inquiry.rs}` (ADR 0011). Add `REL-01..08` ontology file under `core-ontologies/`.

---

## 4. §17 — Human-Rights Treaty Compilation Pipeline (`HR-1..6` & `HR01..HR12`)

### 4.1 Six-Stage Pipeline (`HR-1` → `HR-6`)
Reuses `qualia-core-db/src/semantic_instruments/*` (`SI-01..12` collectable `.hmc` packaging, `manufacture.rs`, `resolve.rs`, `execution.rs`, `rpl.rs`, `attestation.rs`) and `qualia-tax/src/instrument_compiler.rs` (`0.0.41.8`)!

1. **`HR-1` Diplomatic Source Ingestion:** Canonical treaty/statute texts anchored by `oa:TextQuoteSelector` + `Q42LEX` v4.
2. **`HR-2` Normative Implication Extraction:** Deontic/epistemic/causal propositions authored & human-reviewed (zero unreviewed AI decree!).
3. **`HR-3` SHACL / N3Logic / `SlgOpcode` Compilation:** Compiles into bounded zero-heap cartridges verified against `42 MiB` `SlgArena`.
4. **`HR-4` Non-Regression Ring Audit:** Verifies Ring `1..3` overlays never weaken Ring `0` non-derogable floors (`Ring0Pass` bit).
5. **`HR-5` Test Vectors & `M0..M3` Maturity Grading:** Positive/negative fixtures (using `si:HonestyPolicy`, `si:Reference` separation).
6. **`HR-6` `QECP v2` `.q42` / `.qar` Release Sealing:** Signed with `ML-DSA-87 + SLH-DSA-SHAKE-128f` (`DEC-04`), indexed by `SemanticInstrumentManifest64` (64B, `align(8)`).

### 4.2 Initial Seed Bundle (`hr-core-seed-v1.q42` — `HR01`–`HR12`)
| Cartridge | Primary Treaty Anchor | Runtime Enforcement Gate |
| :---: | :--- | :--- |
| **`HR01`** | UDHR Arts. 1, 6; ICCPR Art. 16 | Inalienable personhood (zero `owl:Thing`) & walletless standing (`M4-W`) |
| **`HR02`** | UDHR Art. 3; CAT; CEDAW | Bodily safety, duress decoy & `ProximitySafetyVeil` |
| **`HR03`** | UDHR Art. 12; ICCPR Art. 17 | `Q_Sanct` privacy & likeness integrity (`Anchor92` / `PhoneticLikenessFrame64`) |
| **`HR04`** | UDHR Art. 18; ICCPR Arts. 18, 19(1) | *Forum Internum* (`COMP-07`), anti-dark-pattern & anti-shadow-coaching |
| **`HR05`** | ICCPR Art. 19(2); UDHR Art. 19 | Epistemic pluralism & source protection (`0x30` bitemporal counter-records) |
| **`HR06`** | UDHR Art. 27(2); ICESCR Art. 15(1)(c) | Inalienable creator moral rights & `70/20/10` recoupment (`qualia-license`) |
| **`HR07`** | UDHR Arts. 23, 24; ICESCR Art. 7 | `$34.50/hr` AUD living floor, whistleblower safe harbor, `0x43` disconnect |
| **`HR08`** | UDHR Arts. 22, 25; ICESCR Arts. 9, 11, 12 | Essential-needs anti-extortion (`0x30` adhesion-under-protest) |
| **`HR09`** | UN CRC Arts. 3, 7, 8, 12, 16, 34 | Evolving childhood agency (`REL-06`) & 72h child-safety responder audit lock |
| **`HR10`** | UN CRPD Arts. 9, 12, 21 | Accessible `SubsetProjectionFunctor` & supported decision-making veto |
| **`HR11`** | UNDRIP Arts. 11, 13, 31; ICERD | Additive belonging & `.hmc 0x0008` TK/BC collective custodial thresholds |
| **`HR12`** | 1951 Refugee Conv.; Geneva IHL | Zero-payload Travel-Shell & humanitarian IHL carve-outs (`qualia-juris`) |

### 4.3 Rings `0–3` Compositional Overlay Governance
- **Ring 0:** Non-derogable human-rights floor (`HR01..HR12` invariants — cannot be weakened by any overlay!).
- **Ring 1:** Territorial/statutory jurisprudence (`qualia-juris`, `qualia-tax`).
- **Ring 2:** Sector / organizational / cooperative overlay (`PersonaFicta` charters).
- **Ring 3:** Personal conscience / household directives (e.g., dietary preferences, notification windows).

---

## 5. §18 — Principal-Bounded Refusal Rationale Engine (`qrationale:*`, `L0`–`L5`)

Prevents both **opaque hostile errors** ("403 Forbidden") and **privacy-leaking explanations** ("Denied because user has celiac disease / practices Islam / has a DV safety plan"):

| Tier | Code | Outward Payload | Clamped Automatically When |
| :---: | :---: | :--- | :--- |
| **`L0`** | `0x00` | `SilentNonExistenceVeil` (empty/benign, zero refusal event) | `ProximitySafetyVeil` or Acute Duress active |
| **`L1`** | `0x01` | Constant-time `ConstantTimeOpaqueDeny` ("Request Not Satisfied") | Protective Blocklist (`Gate 1`) or `Class E` hostile probe |
| **`L2`** | `0x02` | Operational constraint only (e.g., *"Exclude Pork"*) | Default personal dietary/conscience ceiling |
| **`L3`** | `0x03` | Operational constraint + consented domain category (e.g., *ReligiousDietaryObservance*) | Explicitly consented by principal (never leaks medical chart / `COMP-07`) |
| **`L4`** | `0x04` | Exact `qinst:SemanticInstrument` ID, `oa:TextQuoteSelector` clause & breached predicate | Ring-0 human-rights breach (`HR01..HR12`) / commercial license breach |
| **`L5`** | `0x05` | `L3/L4` + Plonky3 `M31` FRI zk-STARK proof or `ML-DSA-65` `.qar` receipt | Verifiable audit/dispute settlement without revealing private witnesses |

- **Placement:** `qualia-authz::rationale::BoundedRefusalRationale64` (64B, `align(8)`). Fields above `applied_disclosure_level` **must be deterministically zeroed before computing `rationale_integrity_mac64`** — enforced by unit test verifying zero bit leakage across `L0..L5`.
