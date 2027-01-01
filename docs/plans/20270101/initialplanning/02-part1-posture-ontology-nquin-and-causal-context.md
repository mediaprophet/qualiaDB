# `02` — Part I Alignment Spec: Posture, Ontology, `NQuin` ABI & Causal Context (§§1–5)

**Copyright (c) 2026–2027 Timothy Charles Holborn.** Licensed under Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`), transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Article 27(2) and ICESCR Article 15(1)(c)).

**Source Coverage:** `sourcedoc` lines `12–288` (`§§1–5`).  
**Governing Decisions:** [`DEC-01` (`frame_layout.rs`)](./01-codebase-alignment-and-divergence-ledger.md#dec-01--48-byte-nquin-bit-layout-reconciliation-preserve-frame_layoutrs-adr-0001--adr-0008), [`DEC-02` (crate topology)](./01-codebase-alignment-and-divergence-ledger.md#dec-02--crate--repository-topology-reconciliation-main-vs-00418-vs-adr-0001), [`DEC-05` (`E0..E4` vs `H0..H5`)](./01-codebase-alignment-and-divergence-ledger.md#dec-05--hardware-profile-nomenclature-de-collision-anvilhwprofileh0h5).

---

## 1. §1 — Dual-Horizon Posture & Five-Way De-Conflation

### 1.1 Source Requirements Pulled Apart
- **Dual-horizon development reality (§1.1):** Remote servers (`webizen-host`), autonomous/semi-autonomous dev agents (Antigravity IDE, `Synth-Colab-Ultra`, CI), and public web browsers run *today* without local TPM/biometric sensors. Authentication must treat those modes as explicit first-class runtime postures rather than disabling authentication or blocking server/CI builds.
- **Five-way de-conflation (§1.2):** Eliminate binary `authenticated == true/false` and eliminate mistaking endpoint key possession for living human presence:
  1. `qauth:Identifier` — Atomic locator, silicon root, physical anchor, blinded sensor commitment, cadence receipt, or relational VC.
  2. `qauth:evaluate_braid` — `#![no_std]` fixed-point function (`0..=10_000` bps) evaluating strands + cross-correlations inside a window (epistemic session truth).
  3. `qauthz:evaluate_modal_policy` — Strictly separate downstream normative/modal evaluator (`SLG-VM` + `SHACL` + `N3Logic` + `ODRL 2.2`, opcodes `0x10..0x44`) deciding permitted/obliged/forbidden/veiled actions even when the owner is authenticated at `T4`.
  4. `qauth:EnumeratedIdentityState` — Agent- and entity-centric state across isolated `.q42` named graphs (`Sphere::Selfhood` vs. `PermissiveCommons`).
  5. **Nomenclature upgrade:** Retire `"Fabric"` in favor of **Cryptographic Identifier Braid (`qauth:IdentifierBraid`)**, **Identifier Strands (`qauth:IdentifierStrand`)**, and **Correlation Lattice (`qauth:CorrelationLattice`)** — avoiding collision with corporate namespace "Fabric" and `Weave [CTH]`.
- **Prior-art & recoupment lineage (§1.3):** Historical provenance lineage (2000s media/phonetic provenance, ~2013 W3C VC/DID efforts) motivates baking finite cost-recovery (`mediaprophet/license`), Class C/D metering, and UDHR Art. 27(2) moral rights into the core runtime.

### 1.2 Codebase Alignment & Reuse Map
- **`crates/qualia-core-db/src/modalities/identity_fabric.rs`** (already implements `identifier_is_not_identity`, `identity_survives_loss`, `surviving_anchors`, `recompute_fabric`) and **`anvil/crates/anvil-core/src/id_fabric.rs`** (implements `AttestationTier`, `SanctuaryPolicy`, `verify_sanctuary_policy`): retain API compatibility with `pub use` aliases during staged rename to `IdentifierBraid` terminology (do not churn live imports during Phase 0).
- **`docs/work-in-progress/CONTINUITY_GATE_HANDLE_REVOKE_WIP.md`**: already enforces `handle ≠ who` (revoking ABN/DNS/registry strings never erases `NaturalAgent` who or Sanctuary Keep volumes). Extend this invariant into `qauth:evaluate_braid`.
- **`crates/qualia-core-db/src/identity/identifier.rs`**: `did:q42` is explicitly a `Plane::Handle` / `Plane::Instrument` **Q42 Resource Coordinate (QRC)**, never a W3C DID Document or `NaturalPerson`.
- **Net-new:** `qualia-authority::braid` (`evaluate_braid`) and `qualia-authz` (`evaluate_modal_policy` strictly separate from AuthN).

---

## 2. §2 — Coexisting Runtime Postures (`Mode M1–M4` & `M4-W`)

Per **`DEC-05`**, pair `RuntimeMode` orthogonally with `SanctuaryEndpointClass::{E0..E4}` (leaving `AnvilHwProfile::H0..H5` strictly for GPU/compute tiering):

| Runtime Mode | Rust Variant | Target Environment | Minimum Braid Strands | Codebase Alignment |
| :--- | :--- | :--- | :--- | :--- |
| **M1: Server / Host Steward** | `RuntimeMode::ServerNode` | `webizen-host`, `WebCivics-Databox`, `civics.au`, AERMP microgrid | `ID-02` + `ID-27` (`QECP`) + `ID-26` (mutual QUIC `ML-KEM-768`) + Steward `AgentExecutionVC` | `webizen-host` + `qualia-cli` `:4242` daemon + `qualia-qdnf` (`0.0.41.8`). Never impersonates a `NaturalPerson`. |
| **M2: Dev, CI & Burst Agent** | `RuntimeMode::DelegatedAgent` | Antigravity IDE sub-agents, `hmc-devd`, `Synth-Colab-Ultra`, CI compilers | `ID-05` (`AgentExecutionVC`) + `ID-27` binary pin + `ScopedVelocityEnvelope` | Reuses `qualia-vault::voucher` + `qualia-cooperative-core` `"My Agents"` `ContractedAgentSupplyRecord`. |
| **M3: Public Web & Impaired Client** | `RuntimeMode::PublicWeb` | Browser `wasm32` (`E0_WebOrBareCli`), headless Linux CLI, assistive terminals | Anon read: 0 strands. Class A: `ID-02` + `ID-04` (`M31` RLN) + `ID-24`/`ID-25` + `ID-13` | `webizen-website` (`world-host`), `webizen-lite-wasm`, `qualia-wasm`, `qualia-cli`. Uses `ImpairedFacultyCompensation` (missing sensors = uncertainty, NOT bot disbelief). |
| **M4: Full Sanctuary Local Node** | `RuntimeMode::SanctuaryLocal` | `webizen-os-shell` (Wayland/Aether RSX), mobile AVF pKVM (`E1..E4`), LAN/UWB mesh | `ID-01..04` + `ID-09..12` + `ID-13..15` + `ID-16..25` | `webizen-os-shell`, `webizen-browser`, `wellfair`, `poet`, `anvil-core`. Unlocks `T3–T4` & `Sphere::Selfhood`. |
| **M4-W: Walletless Terminal ZKP** | `RuntimeMode::WalletlessTerminalZkp` | Zero-carried-device `civic-kiosk` (`iot-display`) | Ephemeral `Anvil` enclave capture + `k >= 1,024` shard + `Q-SPARQL-MM` STARK | See [`03`](./03-part2-identifier-braid-biometrics-zkp-likeness-and-presence.md) §3 (`qualia-pouw` Plonky3 `M31`). |

---

## 3. §3 — Category `QualiaAuth`: Sorts, Morphisms, `EnvRealm` & Cellular Sheaf

### 3.1 Six Disjoint Ontological Sorts (Zero `owl:Thing` for Living Beings)
1. `NatPers` (`qdb:NaturalPerson` / `qdb:InalienableHumanNature`) — living human principal.
2. `PersDev` (`qauth:PersonalConstellationDevice`) — user-custodied hardware endpoints (`E1..E4`).
3. `Transducer` (`anvil:SensorTransducer`) — IMU, PPG/ECG, `.emf` camera, `.qac` mic, barometer, GNSS, UWB/BLE/Wi-Fi, touch matrix.
4. `NetInfra` (`qdnf:NetworkAndReferenceSubstrate`) — CPE/Starlink router, Wi-Fi BSSID/802.11az RTT, cell towers, GNSS SV, QDNF relays.
5. `EnvRealm` (`qctx:EnvironmentalRealm`) — 6-variant coproduct:
   - `Env_Sanctuary` (home, camper, Class A)
   - `Env_BiosphereOffGrid` (bush/coastal off-grid, Class A)
   - `Env_Organisational` (office LAN/MDM, suggests `aura` switch to Class C inside `COMP-06`)
   - `Env_CivicGov` (courts, libraries, municipal/statutory spaces — *civic* = government; visitor stays Class A)
   - `Env_CommercialPublic` (shopping centres, privately operated trains/trams/buses — activates **`Shield::QuasiPublic`** anti-surveillance firewall; commuter is NEVER a Class C agent of the transit franchise!)
   - `Env_ClinicalFiduciary` (hospitals, ambulances, care homes — patient stays Class A + `3P-MED` ready; clinician presents `ID-31`)
6. `PersonaFicta` (`qdb:PersonaFicta`) — corporations, trusts, statutory agencies, hospitals, incorporated co-ops.

### 3.2 Seven Generating Morphisms & Non-Commutativity Firewall
- `m_ref: Identifier_P -> NatPers` (referential handle; zero live physical proof alone)
- `m_dev: Identifier_D -> PersDev` (silicon/TPM/pKVM continuity; cannot prove human vs. daemon)
- `sigma_bio: Transducer(PersDev) × NatPers -> Obs_Bio` (somatocentric live organism; raw stays in `Sphere::Selfhood`)
- `mu_mesh: PersDev_i × PersDev_j -> Obs_Mesh` (UWB `< 1.5m`, synced IMU/barometer across watch/phone/workstation)
- `tau_net: Transducer(PersDev) × NetInfra -> Obs_Net` (gateway MAC/mDNS `:4242`, Wi-Fi RTT, GNSS Doppler; high tracking risk if unblinded)
- `eps_env: Transducer(PersDev) × EnvRealm -> Obs_Env` (50/60 Hz mains flicker, `RT_60`, transit/ward/MDM beacons)
- **`alpha_org: PersonaFicta -> NatPers` vs. `omega_env: PersonaFicta -> EnvRealm`:** Strictly **non-commutative** — inhabiting a space operated by `L` (`omega_env`) NEVER implies acting as an agent of `L` (`alpha_org`).

### 3.3 Cellular Sheaf Cohomology ($H^0$ vs. $H^1$) & Sanctuary Quotient Functor (`Q_Sanct`)
- **Session sheaf graph $X = (V, E)$:** Global section agreement ($H^0$, coboundary $\|\delta s\|_1 \le \epsilon$) yields super-additive confidence across {Watch, Phone, Workstation, Router, GNSS}; cohomological obstruction ($H^1$, $\delta s(e) \gg \tau$) isolates relay/replay forks (e.g., cloud VM replaying token while watch+phone ride a Melbourne tram).
- **`Q_Sanct: RawObs -> BlindedCommit`:** Raw BSSIDs, GPS coordinates, beacon IDs, and PPG waveforms are strictly non-exportable. Only fixed-point residuals (`net_correlation_modifier_bps`) and salted `BLAKE3` Merkle commitments cross process/network boundaries.
- **Codebase Reuse:** `crates/qualia-core-db/src/solvers/topology/sheaf.rs` and `.10d` `GTOPSHEF` / `SHR1` CSR cellular sheaf structures **already exist**. Build `qualia-authority::sheaf_eval` as a small `#![no_std]` fixed-point coboundary kernel sharing the same restriction-map model (Tier-1 zero-heap, capped graph size for `MAX_SLOTS`). Note `qualia-core-db/src/net/qdnf/route` & `qualia-qdnf` host `Q_Sanct` at egress.

---

## 4. §4 — Six-Stratum Separation, `qrel:*` & Aligned `NQuin` Encoding

### 4.1 Six Disjoint Ontological Strata (`STRAT-1..6`)
| Code | Stratum | Existing Ontology Alignment (`core-ontologies/top-level-entity-agent-guardianship.n3`) |
| :--- | :--- | :--- |
| **`STRAT-1`** | `qdb:NaturalPerson` / `qdb:InalienableHumanNature` ("Souls") | Aligns directly to `NaturalPerson` + `self:MoralFrame` (zero `owl:Thing`). Adjacent `poiesis:BiosphereModelForm` for non-human living organisms. |
| **`STRAT-2`** | `qauth:PersonalConstellationDevice` / `anvil:HardwareEndpoint` | Aligns to `anvil-core` `NodeProfile64` + `HardwareIsolationFacts`. |
| **`STRAT-3`** | `qdb:SoftwareAgent` (`InformaticsFiduciary`, `SupportiveInstrument`, `AutomatedSoftwareAgent`) | Aligns to `ArtificialAgent` / `agent:software` (`prov:actedOnBehalfOf` mandatory; zero personhood/copyright authorship). |
| **`STRAT-4`** | `qdb:PersonaFicta` / `qctx:CivicCooperativeCommons` | Aligns to `LegalPerson` + `qualia-authority::ubo` (`EntityKind::{PersonaFictaCommercial, PersonaFictaFiduciary}`, acyclic UBO check `<= 64` nodes / `256` edges). |
| **`STRAT-5`** | `qinst:SemanticInstrument` / `qjur:JurisprudentialInstrument` | Aligns directly to `crates/qualia-core-db/src/semantic_instruments/*` (`SI-01..12`) & `qualia-tax::instrument_compiler`. |
| **`STRAT-6`** | `poiesis:PhysicalArtifact` / `EngineeredTwin` / `CreativeWork` | Aligns to `.10d`/`.m64`/`.hmc` assets (`owl:Thing` permitted *only* for legacy external artifact catalogs). |

### 4.2 Five-Domain Directional Relations (`qrel:*`, Replacing Symmetric `owl:sameAs`)
1. **Human-to-Human (`STRAT-1 -> STRAT-1`):** Kinship/nurture (`unitesParent`, `nurturesChild`, additive `CustodialKnowledgeStewardship` banning blood-quantum reduction), fiduciary care/CRPD Art. 12 `supportsDecisionMakingFor` / `exercisesParentalCustodyFor`, peer vouching/protective block (`restrictsContactViaProtectiveBlock`).
2. **Human ↔ Agent/Device (`STRAT-1 <-> STRAT-2/3`):** `stewardedByFiduciary` vs. `interactsWithExternalAgent` (foreign allegiance firewall); `holdsPrimaryPhysicalCustodyOf` vs. `sharesHouseholdDeviceWith` vs. `operatesEphemeralKioskOn`; `holdsInalienableMoralRightsOver`.
3. **Agent ↔ Device/Agent (`STRAT-3 <-> STRAT-2/3`):** `executesInsideEnclaveOn` (isolating co-resident Class A/M2/Class C agents on one laptop!), `spawnsBoundedSubAgent` (monotonic capability/velocity attenuation), `qtool:hiddenCoachingAgent` (`ForensicHarmRecord` surfacing undeclared shadow AI coaching).
4. **Entity Relations (`STRAT-4 <-> STRAT-1/3/4/6`):** `hasUltimateBeneficialOwner` (acyclic SHACL/UBO check), `hasAccountableOfficer`, `alpha_org` (`delegatesOrganizationalMandateTo`) vs. `omega_env` (`operatesEnvironmentalSpace`), `disjointBeneficialOwnerFrom`.
5. **Instrument, Delegation Chain & Thing (`STRAT-5/6`):** `governedBySemanticInstrument`, `routesDependencyRecoupmentTo`, monotonic `DelegationChainLink` (`Scope_{k+1} ⊆ Scope_k`, `Expiry_{k+1} <= Expiry_k`, `Velocity_{k+1} <= Velocity_k`), `hasStructuralPart`, `transducesWaveBetween`, `transfersArtifactCustodyTo`.

### 4.3 `NQuin` Storage Alignment (`DEC-01` — Supersedes v3.2 §4.3 Inline Bit Packing)
- Preserve `NQuin { subject, predicate, object, context, metadata, parity }` (`align(16)`, 48B, 5-field XOR `parity`).
- **Do NOT implement v3.2 §4.3's inline `subject[63..58]` stratum prefix or `parity` opcode/CRC32C table.**
- Enforce `qdb:OntologicalStratumFirewallShape` (`§4.4`) via:
  1. `Q42LEX` v4 page-local namespace tags (ADR 0015),
  2. Cold-indexed 3-bit-per-slot **`StratumBitset`** in `SlgArena` side-memory (O(1) register check without modifying `NQuin`),
  3. Existing `governance/webizen/agreement.rs::check_personhood_category_error` compiled into `SlgOpcode`,
  4. `context[0..55]` referencing the interned **`AuthorityAndInstrumentFrame`** (delegation chain + `SemanticInstrument` + `ContextFurnishingFrame` + `COMP-01..07`).
- Add SHACL/N3 Rule A (co-resident device split: `PersonaFicta`-aligned agent forced into `COMP-06` + `OrgRecoupmentStream`) and Rule B (`SemanticInstrument` specialist moral attribution + non-personal recoupment trigger) to `core-ontologies/` and `modalities/logic/shacl/`.

---

## 5. §5 — Causal-Temporal Algebra, 9-Facet Context & `GAP-01..06`

### 5.1 Five-Axis Causal & Multi-Temporal Algebra (`qtime:*` & `qcause:*`)
| Axis | Mathematical Model | Existing Codebase Owner | Extension Needed |
| :--- | :--- | :--- | :--- |
| **1. Strict Bitemporal** | `[t_v_start, t_v_end)` valid time vs. `[t_tx_start, t_tx_end)` transaction time | `crates/qualia-core-db/src/query/temporal_graph.rs` (PROV-O overlay) + `.qar` 4-axis timestamps | Add `BitemporalHorizonFrame` binding to `AuthorityAndInstrumentFrame` (`context[0..55]`). |
| **2. Allen Intervals & LTL** | 13 Allen relations + `0x40..0x44` (`□`, `◇`, `○`, `U`, `R`) | `modalities/spatio_temporal.rs` + `modalities/temporal_ltl.rs` (`OP_LTL_*`) + `sparql_mm.rs` | Wire LTL cooldown holds (`0x44`) and disconnect windows (`0x43`) into `qualia-authz`. |
| **3. SCM & `do()` Causality** | Causal DAG, `but_for`, counterfactual `do(X)` | `modalities/causal.rs` (`MAX_CAUSAL_NODES = 256`, `do_intervene`) + `dialectical.rs` | Emit causal parent edges into `TransactionMicroLedger.parent_accumulator_root`. |
| **4. Relativistic / Proper Time** | `ObserverStatus`, Lamport/vector clocks, Minkowski light-cone | `lib.rs:1264` Lamport clock + `foundation/crdt.rs` + `OCS` docs | Add velocity-bound check for `C-05` relativistic contradiction rule. |
| **5. Developmental / Historical Epochs** | CRC evolving childhood bands; historical lexical eras | `wellfare-core::anatomy::birth` + `modalities/spatiotemporal_linguistics/drift_engine.rs` | Bind CRC age/maturity band progression to `REL-06` ODRL lease schedules. |

### 5.2 Nine-Facet `ContextFurnishingFrame` (`qctx:*` & `cml:*`)
Automatically assembled, `Q_Sanct`-blinded, and interned as the 56-bit `context[0..55]` handle (`DEC-01`):
1. Spatio-Environmental (`EnvRealm` + `CB-USRI` + `cml:networkConnectivityState`).
2. Causal-Temporal & Lifecycle Horizon (bitemporal + `qcause:*` + LTL timers).
3. Fiduciary Role, `aura` Hat & Monotonic Delegation Chain (`Class A–D`).
4. Linguistic, Cultural & Diachronic Layer (`qctx:UtteranceContextFrame`, `TK/BC` `0x0008`).
5. Cognitive, Physiological & Accessibility Hospitality (`qqualia:*`, `serene-hospitality-default`, `SubsetProjectionFunctor`).
6. Epistemic Modality & Paraconsistent Perspective (`Empirical`, `Allegorical`, `Counterfactual`, `0x30` counter-record).
7. Purpose-Sole Deontic & ODRL Charter (`qtool:PurposeLimitationCharter`, `odrl:purpose`).
8. Thermodynamic & Ecological Footprint (`Anvil` RAPL/solar provenance `0x01..0x04`, 65°C AERMP).
9. Jurisdictional & Humanitarian *Lex Superior* (`qjur:*`, Geneva IHL carve-outs).

### 5.3 Six Operational Edge-Case Closures (`GAP-01`–`GAP-06`)
| Gap ID | Problem | Normative Closure | Owning Crates |
| :--- | :--- | :--- | :--- |
| **`GAP-01`** | Shared household/classroom/shift-work devices | `qauth:SharedDeviceSeatLease`: `< 150 ms` `BioSeal`/`Anchor128` tap swaps `mlock` key pages & zeroizes previous user seat | `qualia-vault`, `qualia-authority`, `webizen-os-shell`, `wellfair` |
| **`GAP-02`** | 30–100 yr `.qar` cryptographic agility | Dual-family `SLH-DSA` (FIPS 205) archival roots + epoch re-wrapping (`QECP v2`, `DEC-04`) | `qap-compiler`, `qualia-vault`, `qualia-core-db::crypto` |
| **`GAP-03`** | Phony kiosks / verifier impersonation | Mandatory verifier-first mutual attestation (`MutualBraid`): kiosk proves `Anvil` silicon + steward VC + signed `PurposeLimitationCharter` *before* requesting user ZKP | `anvil-core`, `qualia-authority`, `qualia-qdnf`, `civic-kiosk` |
| **`GAP-04`** | Consent withdrawal & stale cached leases | Short auto-expiring epoch capabilities + `pulse` Bitstring Status List revocation tombstones `< 500 ms` | `qualia-qdnf`, `qualia-authz`, `qualia-solid-bridge`, `webizen-host` |
| **`GAP-05`** | Offline wall-clock rewind attacks | `qtime:TriClockEnvelope`: cross-check `Anvil` TPM/TEE monotonic counter + `qualia-snow` consensus epoch + authenticated Roughtime | `anvil-core`, `qualia-snow`, `qualia-authority` |
| **`GAP-06`** | MFA popup / notification fatigue | Calm Fiduciary Computing: passive sheaf continuity handles routine Class A ops; reserve high-contrast modal overlays strictly for causal boundaries | `Aether`, `webizen-os-shell`, `wellfair` |

### 5.4 Part I Implementation & Verification Gates
- `StratumBitset` side-table zero-heap check (`assert_zero_alloc` in `SlgArena`) + `SHACL` disjointness test rejecting `SoftwareAgent` claiming `NaturalPerson` or missing `prov:actedOnBehalfOf` / `executesOnDevice`.
- Non-commutativity test: visiting `Env_CommercialPublic` (`omega_env`) yields Class A + `Shield::QuasiPublic` and never flips session to Class C (`alpha_org`).
- Sheaf $H^0/H^1$ coboundary test reproducing the tram vs. cloud-VM relay localization without false lockout.
- `TriClockEnvelope` rewind rejection test and `SharedDeviceSeatLease` `< 150 ms` zeroization benchmark.
