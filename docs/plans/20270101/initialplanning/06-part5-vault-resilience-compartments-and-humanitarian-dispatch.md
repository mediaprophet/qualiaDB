# `06` — Part V Alignment Spec: Vault Resilience, Compartments & Humanitarian Dispatch (§§19–21 + `§8A.3`)

**Copyright (c) 2026–2027 Timothy Charles Holborn.** Licensed under Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`), transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Article 27(2) and ICESCR Article 15(1)(c)).

**Source Coverage:** `sourcedoc` lines `1577–1792` (`§§19–21`) **plus reconciled displaced tail** lines `2175–2391` (`HUC-11/15/16/20` variants + `§8A.3` `cml:ContextEnvelope` & `qresp:*` SHACL/N3 rules).  
**Governing Decisions:** [`DEC-02` (`qualia-vault`, `qualia-juris`, ADR 0011 reuse)](./01-codebase-alignment-and-divergence-ledger.md#dec-02--crate--repository-topology-reconciliation-main-vs-00418-vs-adr-0001), [`DEC-04` (Pure-PQC Shamir over `ML-KEM`)](./01-codebase-alignment-and-divergence-ledger.md#dec-04--post-quantum--zero-ecc-migration-alignment), [`DEC-08` (Unified `HUC-01..24`)](./01-codebase-alignment-and-divergence-ledger.md#dec-08--reconciliation-of-trailing-multi-draft-concatenation-lines-21752619).

---

## 1. §19 — Self-Information Retrieval (`REM-SELF`) & Zero-Device Social Recovery (`REM-ZERO-DEV`)

### 1.1 `REM-SELF` — Encrypted Cold-Capsule Packaging (`q42-cold-capsule`)
- **Zero plaintext cloud sync:** Stored outside OS cloud-replicated directories (`ext4.vhdx` / Linux Sanctuary) as 4 KiB-aligned `.hmc`/`.q42` encrypted capsules sealed with `ML-KEM-768/1024` + `XChaCha20-Poly1305` / `AES-256-GCM` (`DEC-04` pure-PQC).
- **Heterogeneous `k-of-n` Braid Shards** (Shamir / `GF(2^256)` over `ML-KEM` encapsulations — zero `k256` / `frost-secp256k1-tr`):
  - Shard 1: Offline printed `Anchor128` / `ID-15` tactile recovery plate
  - Shard 2: `Argon2id` (1 GiB RAM cost) passphrase commitment
  - Shard 3: Secondary device (`webizen-mobile` / `ID-12` PQC hardware key)
  - Shards 4 & 5: Two nominated family/co-guardian vaults (`ID-29`, blinded `ML-KEM` shares)
- **Four-Stage Recovery (`qualia-cli vault recover --capsule <path>`):** (1) Offline claim initiation → (2) Progressive confidence + network canary broadcast → (3) 0h fast-path (`>= k` physical/local shards) or 48–168h time-lock degraded path → (4) Fresh custody epoch rotation, pairwise `did:qi` rotation, and Bitstring Status List revocation of lost strands.

### 1.2 `REM-ZERO-DEV` — Dual-Lock Cross-Ring Social + Intrinsic Human Recovery
- **Hard threat invariants:** (1) Even 100% guardian collusion cannot decrypt alone; (2) No impossible 24-word mnemonic required of a fleeing evacuee; (3) Post-quantum confidentiality (`ML-KEM-768` + `ML-DSA-65` + `XChaCha20-Poly1305`).
- **Dual-Lock Formula:** `K_capsule = HKDF-SHAKE256(K_social_quorum || K_intrinsic_human)`
  - *Lock 1 (`K_social_quorum`):* `GF(2^256)` Shamir split across **≥ 3 disjoint `qrel:*` social Rings** (e.g., Ring A Kin, Ring B Community/Peers, Ring C Guild/Advocate), encrypted under each guardian's `ML-KEM-768` PK with blinded pairwise rendezvous tag.
  - *Lock 2 (`K_intrinsic_human`):* Satisfied via *either* Path 2A (`BioSeal::Rep` LWE helper syndrome on borrowed webcam/phone torch) *or* Path 2B (self-authored `CML` episodic life-graph passphrase + `Argon2id`).
- **Five-Step Ceremony (`qualia-cli vault recover-social` / `WellFair` Live-USB):** Ephemeral `pk_boot/sk_boot` → out-of-band vouching (`Anchor92` in-person scan or verified video call) → blinded re-encapsulation to `pk_boot` → 48–72h canary cooling window → local recombination & epoch re-genesis.

### 1.3 Codebase Reuse Map
- Extends `qualia-vault` (`kdf.rs` adding `Shake256`, new `cold_capsule.rs` & `rem_zero_dev.rs`), `qualia-core-db/src/crypto/threshold_pq.rs`, `qualia-core-db/src/identity/vault_manifest.rs`, `qualia-core-db/src/crypto/sanctuary_crypto.rs` (`Argon2id`), and `wellfair` `SanctuaryBioSealVault` (`0.0.41.7`).
- Supersedes `qualia-client-core/src/shamir_recovery.rs` (migrate in Phase Beta).

---

## 2. §20 — Seven-Compartment Sanctuary Lockbox (`COMP-01`–`07`) & Third-Party Retrieval

### 2.1 Compartment Mapping vs. Existing `KeyVault::SubgraphLayer`
Reconcile `qualia-core-db/src/identity/key_vault.rs` (`SubgraphLayer::{Public, Professional, Legal, Medical, Fiduciary}`, 5 tiers) cleanly to v3.2's 7 independent `CDEK_01..07` memory-locked (`mlock`) compartment keys:

| ID | Ontology Class | Contents | Existing `KeyVault` / ADR 0011 Mapping | Default Survivorship / 3P Eligibility |
| :---: | :--- | :--- | :--- | :--- |
| **`COMP-01`** | `wellfair:EmergencyVital` | Blood group, anaphylactic allergies, active meds, implants, communication accommodations | Sub-layer of `Medical` (new split key `CDEK_01`) | `3P-MED` break-glass (`Anchor128` + `ClinicalResponderVC` or 2-witness UWB Good-Samaritan) |
| **`COMP-02`** | `wellfair:ClinicalFull` | Full clinical history, DICOM/pathology `.hmc` twins, care plans, nutrition/welfare logs | `Medical` (`CDEK_02`) | Treating clinician ODRL consent; `3P-GUARD` supported decision-making |
| **`COMP-03`** | `qualia:EstateFiscal` | `TransactionMicroLedger`, royalties, co-op shares, `qualia-tax`, property/vehicle titles | `Legal` / `Fiduciary` (`CDEK_03`) | Financial guardian (`3P-GUARD`), executors (`3P-PROBATE`), scoped `3P-COURT` |
| **`COMP-04`** | `poiesis:Heirloom` | Family `.hmc` chronicles, oral histories, `qrel:*` genealogy, custodial `TK/BC` | `Fiduciary` (`CDEK_04`) | `3P-KIN` / `3P-PROBATE` / cultural custodians |
| **`COMP-05`** | `poiesis:AuthoredWorks` | Source repos, `.vibe`/`.10d` drafts, domains, moral-rights anchors, Likeness Registry | `Professional` (`CDEK_05`) | Executors (`3P-PROBATE`) preserving UDHR Art. 27(2) attribution |
| **`COMP-06`** | `qauth:OrgSegregated` | Work-product created *only* under Class C `OrganizationalMandateCredential` | `Professional` (org-escrow split `CDEK_06`) | Sponsoring `PersonaFicta` escrow + scoped `3P-COURT` |
| **`COMP-07`** | `wellfair:InnerSanctum` | Reflections, therapy/trauma notes, intimate comms, whistleblower drafts, DV escape plans | New `InnerSanctum` (`CDEK_07`) | **NEVER accessible to employers, courts, or heirs. Auto crypto-shredded on `3P-PROBATE`.** |

### 2.2 Four Third-Party Retrieval Protocols (Reconciled with ADR 0011)
1. **`3P-MED` → `COMP-01` Only:** Physical `Anchor128` crest (`ML-KEM-768` pre-wrapped `CDEK_01`) + `ClinicalResponderVC` (`ID-31`, e.g., AHPRA offline trust list) OR 2-witness UWB Good-Samaritan co-sign. **Cryptographically incapable of decrypting `COMP-02..07`.** Logs immutable `EmergencyAccessReceipt` (`ConductRecord` in ADR 0011).
2. **`3P-GUARD` → Scoped `COMP-02/03`:** Non-binary UN CRPD Art. 12 co-agency (`odrl:read`, `coSignAboveThreshold`, `vetoExploitativeTransfer`). Integrates directly with ADR 0011 `IncapacitySwitch` (`qualia-client-core/src/incapacity_switch.rs`, reversible on recovery!).
3. **`3P-PROBATE` / `3P-KIN` → `COMP-03/04/05`:** Statutory Death Certificate / Grant of Probate VC + `m-of-n` pure-PQC Shamir over `ML-KEM` shares + **mandatory 30-day Living-Principal Liveness Veto Window** (any live pulse cancels instantly!) + **automatic `TriggerCryptoShredComp07`**. Integrates with ADR 0011 `DeadMansSwitch` (`qualia-client-core/src/dead_mans_switch.rs`).
4. **`3P-COURT` → Predicate-Scoped Merkle Subgraph:** Zero master backdoors! `qualia-juris` validates jurisdiction, proportionality, and HR non-derogation; `qualia-cli vault selective-disclose` emits **only** matching `NQuin`s + `BLAKE3` Merkle inclusion/redaction proofs (`ADR 0011` `DisclosureEvent` + `TransparencyCc` leak fingerprinting + gag-expiry user alert).

---

## 3. §21 + Displaced Tail (`Lines 2175–2199`) — Unified `HUC-01`–`HUC-24` Catalog (`DEC-08`)

Merging `§21.2` (`lines 1680–1701`) with the **4 distinct scenarios preserved from the earlier draft tail (`lines 2175–2199`)** eliminates accidental loss of probate, journalism, performer, and disconnect scenarios:

| ID | Domain / Scenario | Origin | Key Response (`qresp:*`) |
| :---: | :--- | :---: | :--- |
| **`HUC-01`** | Inpatient clinical triage (unconscious ED, `COMP-01` only) | `§21.2` | `UnsealEmergencyVitalOnly` / `UnsealBreakGlassVitalOnly` |
| **`HUC-02`** | Acute robbery / device confiscation (duress PIN/gesture) | `§21.2` | `ActivateDuressDecoyState` / `EmitSilentDuressDecoy` |
| **`HUC-03`** | DV / coercive-control proximity hazard (BLE/voice/face) | `§21.2` | `ApplySilentProximitySafetyVeil` (`L0`) |
| **`HUC-04`** | Border seizure & refugee travel check (`Travel-Shell`) | `§21.2` | `MountTravelShellZeroPayload` + `Q-SPARQL-MM` |
| **`HUC-05`** | Evolving youth agency (CRC bands + 72h child-capsule lock) | `§21.2` | `EnforceGraduatedChildCoAgency` |
| **`HUC-06`** | Supported decision-making (disability / CRPD Art. 12) | `§21.2` | `AdaptAccessibleModality` + `EnforceSupportedCoAgency` |
| **`HUC-07`** | Deceased estate & digital succession (3P-PROBATE) | `§21.2` | `InitiateTimeLockedProbateDistribution` |
| **`HUC-08`** | Off-grid disaster & bushfire mesh (`P0`, `CB-USRI`) | `§21.2` | `OperateOfflinePartitionMesh` |
| **`HUC-09`** | Indigenous custodial knowledge (`TK/BC` `.hmc 0x0008`) | `§21.2` | `EnforceCustodialThresholdAccess` |
| **`HUC-10`** | Armed conflict & humanitarian neutrality (Geneva IHL) | `§21.2` | `ApplyIhlHumanitarianImmunity` |
| **`HUC-11`** | Workplace surveillance quarantine (`COMP-06` vs bossware) | `§21.2` | `EnforceWorkplaceSanctuaryFirewall` |
| **`HUC-12`** | Anti-deepfake political sabotage (`Anchor92` + `0x28` ribbon) | `§21.2` | `EmitDeepfakeForensicRefutation` |
| **`HUC-13`** | Youth likeness & voice shield (Ring-0 ban `< 18` licensing) | `§21.2` | `RejectMinorLikenessLicensing` |
| **`HUC-14`** | Elder anti-scam & urgent drain defense (cooldown + co-sign) | `§21.2` | `EnforceProtectiveCoolingWindow` |
| **`HUC-15`** | Whistleblower & investigative source (`REL-08`, `0x30` `.qar`) | `§21.2` | `SealConfidentialWhistleblowerRecord` |
| **`HUC-16`** | Walletless displaced-person check-in (`Mode M4-W` ZKP) | `§21.2` | `VerifyWalletlessEntitlementZkp` |
| **`HUC-17`** | Economic adhesion under protest (`0x30` reservation) | `§21.2` | `SealAdhesionUnderProtestReservation` |
| **`HUC-18`** | Shadow-coaching & parasocial AI defense (`REL-02/03`) | `§21.2` | `NeutralizeManipulativeAgentPrompt` |
| **`HUC-19`** | Post-separation child co-parenting (`REL-05`, `0x32`) | `§21.2` | `EnforceStructuredNeutralChannel` |
| **`HUC-20`** | Judicial Merkle subpoena compliance (`3P-COURT`) | `§21.2` | `EmitMerkleRedactedJudicialProof` |
| **`HUC-21`** | **Bereavement & `COMP-07` inner-sanctum crypto-shred** *(30-day Living-Principal Veto)* | Tail `2187` | `InitiateTimeLockedProbateDistribution` + `TriggerCryptoShredComp07` |
| **`HUC-22`** | **Journalism, election speech & 400 ms retalked quote-splicing** | Tail `2191` | `VerifyPhoneticTranscriptLineage` / `FlagPhoneticVisemeSpliceBreach` |
| **`HUC-23`** | **Performers, teachers & elders vs. unauthorized AI cloning** (`ID-33` + `70/20/10`) | Tail `2192` | `BlockUnconsentedLikenessHarvest` / royalty route |
| **`HUC-24`** | **Workplace right-to-disconnect quiet queue** (`REL-07`, LTL `0x43`) | Tail `2198` | `HoldInDisconnectQuietQueue` |

*(Plus explicit `HUC-01` total-device-loss disaster recovery variant from Tail `2177` → `ExecuteZeroDeviceReGenesis` cross-linked to `HUC-08` & `REM-ZERO-DEV`!)*

---

## 4. §21.3 + `§8A.3` — Seven-Gate Defeasible `SLG-VM` Dispatch (`< 1 ms` in 42 MiB `SlgArena`)

Strict short-circuiting priority hierarchy (higher humanitarian gates always defeat lower gates in constant time):

```text
Inbound Request (AuthBraidAssessment + ContextFurnishingFrame)
  ├─ [GATE 1] Protective Block / Stalker Intercept ──(Tripped)───► ConstantTimeOpaqueDeny (L1)
  ├─ [GATE 2] Acute Duress & Decoy Evaluation ───────(Duress)────► ActivateDuressDecoyState (L0)
  ├─ [GATE 3] Emergency Break-Glass (3P-MED) ────────(Emergency)─► UnsealEmergencyVitalOnly (COMP-01 ONLY!)
  ├─ [GATE 4] Ring-0 Human Rights Non-Derogation ────(Violation)─► EmitBoundedRefusalRationale (L4)
  ├─ [GATE 5] Free-Will & Anti-Coercion Sieve ───────(Coerced)───► SealAdhesionUnderProtestReservation / NeutralizePrompt
  ├─ [GATE 6] DV Proximity Safety Veil ──────────────(Proximity)─► ApplySilentProximitySafetyVeil (L0)
  └─ [GATE 7] Modal Authorisation (SLG-VM) ──────────(Resolved)──► Capability Grant / Metered Execution
```

**Preserved `§8A.3` Executable SHACL & N3Logic Invariants (`sourcedoc` lines `2200–2391`):**
- `cml:ContextEnvelope` strictly typed (`zero owl:Thing`).
- SHACL firewall: **`3P-MED` break-glass responses can NEVER target `COMP-02..07`** (fail-closed shape check).
- Priority 1 (*Lex Superior*): Duress overrides all vault/recovery unsealing silently.
- Priority 2: `REM-ZERO-DEV` requires cross-ring quorum (`>= 2` disjoint Rings) + intrinsic human factor + zero duress.
- Priority 3: `3P-PROBATE` strictly enforces the 30-day living-liveness veto and invokes `TriggerCryptoShredComp07`.
