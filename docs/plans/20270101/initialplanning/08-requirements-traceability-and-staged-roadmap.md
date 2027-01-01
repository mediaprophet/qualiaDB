# `08` — Consolidated Requirements Matrix & Dependency-Ordered Roadmap (`Phase 0` → `Stage B3`)

**Copyright (c) 2026–2027 Timothy Charles Holborn.** Licensed under Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`), transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Article 27(2) and ICESCR Article 15(1)(c)).

**Source Coverage:** `sourcedoc` lines `2067–2174` (`§§24–26`), plus preserved `Webizen Navigator` / `Poet Multimodal Studio` context from Draft B (`lines 2507–2524`, `DEC-08`).  
**Prerequisite Gate:** Every `WP-AUTH-*` and `Stage B0–B3` task below is **strictly gated on [`00-application-readiness-and-baseline-bootstrap.md`](./00-application-readiness-and-baseline-bootstrap.md) (`Tier B0-0` → `Tier B0-5`)** so all applications build and launch coherently before complex features layer on.

---

## 1. End-to-End Dependency DAG (Applications Running First!)

```mermaid
flowchart TD
    P0["Phase 0: App Readiness & Bootstrap (B0-0..B0-5)<br/>Branch alignment, C:/ fixes, parity/q_hash/Linux KeyVault,<br/>Aether runtime gates, all 8 apps running in P0, .qap builds"]

    subgraph B0 ["Stage B0 — Headless Ontology, Vault & Braid"]
        PIPE01["APP-PIPE-01: CML & HR01..12 Seed Compiler"]
        PIPE02["APP-PIPE-02: qualia-vault & qualia-authority Braid"]
        WP05["WP-AUTH-05: anvil TPM/pKVM & NP64"]
        WP01["WP-AUTH-01: qualia-authority Braid (DEC-03 u64 mask)"]
        WP02["WP-AUTH-02: qualia-vault COMP-01..07 & Shake256"]
        WP03["WP-AUTH-03: qualia-authz Modal Engine (new #![no_std])"]
    end

    subgraph B1 ["Stage B1 — CLI, QDNF, Databox & Core Ledger"]
        PIPE03["APP-PIPE-03: qualia-cli Recovery & Admin"]
        PIPE04["APP-PIPE-04: webizen-host Pure-PQC QDNF"]
        PIPE05["APP-PIPE-05: Solid-CSS / WebCivics Databox"]
        WP18["WP-AUTH-18: qualia-cli REM-SELF / ZERO-DEV"]
        WP04["WP-AUTH-04: qualia-qdnf Q_Sanct & 0x42"]
        WP11["WP-AUTH-11: qualia-license Class A-E & 70/20/10"]
        WP15["WP-AUTH-15: qualia-snow BLAKE3-MAC pulse"]
    end

    subgraph B2 ["Stage B2 — Silicon/WGSL, Sanctuary, Shell & HR/Refusal"]
        PIPE06["APP-PIPE-06: anvil + etalon Liveness Shaders"]
        PIPE07["APP-PIPE-07: wellfair.qap Sanctuary Manager"]
        PIPE08["APP-PIPE-08: Aether RSX + webizen-os-shell / Navigator"]
        WP06["WP-AUTH-06: etalon rPPG/glint/Doppler WGSL"]
        WP07["WP-AUTH-07: webizen-os-shell Aura & Trust HUD"]
        WP08["WP-AUTH-08: mobile AVF & UWB mesh"]
        WP09["WP-AUTH-09: wellfair SafetyVeil & Duress"]
        WP10["WP-AUTH-10: poet PhoneticLikenessFrame64 0x28"]
        WP17["WP-AUTH-17: qualia-juris IHL & 3P-COURT"]
        WP19["WP-AUTH-19: HR01..HR12 Pipeline & Overlays"]
        WP20["WP-AUTH-20: qrationale L0..L5 Lattice"]
    end

    subgraph B3 ["Stage B3 — Walletless Kiosk, Social & Economics"]
        PIPE09["APP-PIPE-09: civic-kiosk.qap (M4-W ZKP)"]
        PIPE10["APP-PIPE-10: APP-SOC-01..06 Cartridges"]
        PIPE11["APP-PIPE-11: collab-fairness & ledger-commons"]
        WP21["WP-AUTH-21: Social Suite & ICU4X"]
        WP12["WP-AUTH-12: qualia-currency Vital Issuance"]
        WP13["WP-AUTH-13: qualia-broker Blinded RFQ"]
        WP14["WP-AUTH-14: qualia-tax & HDCW Escrow"]
        WP16["WP-AUTH-16: qualia-utxo ECC Quarantine"]
        WP22["WP-AUTH-22: Fair Projects, Economics & --no-ai-agents Gate"]
    end

    P0 --> PIPE01 & PIPE02 & WP05
    PIPE02 --> WP01
    WP01 --> WP02 & WP03 & WP04 & WP15 & WP18
    WP02 --> WP18 & WP09 & WP07
    WP03 --> WP11 & WP17 & WP19 & WP09
    WP04 --> PIPE04 & PIPE05 & WP07
    WP05 --> WP06 & WP08
    WP06 --> WP10
    WP07 --> WP08 & WP21
    WP19 --> WP20
    WP11 --> WP12 & WP13 & WP14 & WP16 & WP22
    WP04 & WP06 & WP09 & WP20 --> PIPE09
    WP21 --> PIPE10
    WP12 & WP19 & WP21 --> WP22
    WP22 --> PIPE11
```

---

## 2. Master Requirements Traceability Matrix

Status Legend: **Built** (present & recorded passing on `0.0.41.7`/`0.0.41.8`), **Partial** (foundation exists; v3.2 delta needed), **Net-New** (to build post-Phase 0).

### 2.1 Software Application Requirements (`APP-REQ-01`–`12`)

| ID | Requirement Summary | Owning Repo / Crate(s) | Status (`0.0.41.7/8`) | Decision / WP |
| :---: | :--- | :--- | :---: | :--- |
| **`APP-REQ-01`** | Explicit `aura` fiduciary hat switcher (`Class A–D`) updating memory/compartment bindings | `webizen-os-shell`, `webizen-browser`, `Aether` | Partial | `WP-AUTH-07` |
| **`APP-REQ-02`** | Granular `COMP-01..07` Sanctuary vault, succession & emergency clinical manager | `wellfair`, `qualia-vault`, `ADR 0011` | Partial | `WP-AUTH-02, 09` |
| **`APP-REQ-03`** | Sub-150 ms shared-device multi-user seat switch (`GAP-01`) | `qualia-vault`, `qualia-authority`, `webizen-os-shell` | Net-New | `WP-AUTH-02, 07` |
| **`APP-REQ-04`** | Mandatory verifier-first mutual attestation (`GAP-03`) | `anvil-core`, `qualia-authority`, `qualia-qdnf` | Partial | `WP-AUTH-04, 05` |
| **`APP-REQ-05`** | Calm fiduciary computing & zero-prompt continuity (`GAP-06`) | `Aether`, `webizen-os-shell`, `wellfair` | Partial | `WP-AUTH-07, 09` |
| **`APP-REQ-06`** | `PersistentPresenceState64` `S0..S5` + solar `P0..P2` duty-cycling | `qualia-authority`, `anvil-core`, `webizen-os-shell` | Net-New | `WP-AUTH-01, 05, 08` |
| **`APP-REQ-07`** | Anti-surveillance workplace isolation (`COMP-06`) & zero-bossware guarantee | `qualia-authz`, `qualia-authority`, `webizen-os-shell` | Partial | `WP-AUTH-03, 07` |
| **`APP-REQ-08`** | Silent `ProximitySafetyVeil` configurator (zero UI error cues) | `wellfair`, `qualia-authz` | Net-New | `WP-AUTH-03, 09` |
| **`APP-REQ-09`** | Inter-agent relationship charter studio (`REL-01..08`, `0x30` protest, `0x43` disconnect) | `wellfair`, `qualia-authz` | Net-New | `WP-AUTH-03, 09` |
| **`APP-REQ-10`** | Principal-governed refusal rationale controls (`L0..L5` ceilings) | `qualia-authz`, `wellfair` | Net-New | `WP-AUTH-20` |
| **`APP-REQ-11`** | Poly-lingual & concept-first social suite (`APP-SOC-01..06`, `ICU4X`, oral/sign) | `webizen-os-shell`, `poet`, `Aether` | Partial (`32` fonts/N3) | `DEC-03/06`, `WP-AUTH-21` |
| **`APP-REQ-12`** | Five-stratum useful maturity under strict `--no-ai-agents` (`Posture P0`) | All apps (`poet`, `wellfair`, `coop`, `browser`, `shell`) | Partial | Phase 0 + `WP-AUTH-22` |

### 2.2 Network & Databox Requirements (`NET-REQ-01`–`07`)

| ID | Requirement Summary | Owning Repo / Crate(s) | Status (`0.0.41.7/8`) | WP |
| :---: | :--- | :--- | :---: | :--- |
| **`NET-REQ-01`** | `Q_Sanct` egress strip + pure-PQC `quinn-proto` `ML-KEM-768` / `ML-DSA-65` | `qualia-qdnf`, `webizen-host` | Partial | `WP-AUTH-04` |
| **`NET-REQ-02`** | Pairwise `did:qi` + `0x42 QdnfTariffRequired` metering | `qualia-core-db::did_qi`, `qualia-carriage`, `webizen-host` | Partial | `WP-AUTH-04, 11` |
| **`NET-REQ-03`** | Transport neutrality (CGNAT/Starlink/Tor/mesh) + `Shield::QuasiPublic` | `qualia-qdnf`, `qualia-core-db::p2p` | Partial | `WP-AUTH-04` |
| **`NET-REQ-04`** | `k >= 1,024` K-anonymous shard host + encrypted Databox sync | `q42/volume/kanon_shard.rs`, `webizen-host`, `Solid-CSS-Databox` | Built (`kanon_shard`, bridge) | `WP-AUTH-04, 18` |
| **`NET-REQ-05`** | Sub-500 ms revocation propagation via `pulse` gossip (`GAP-04`) | `qualia-qdnf::quic_pulse`, `qualia-snow`, `webizen-host` | Partial | `WP-AUTH-04, 15` |
| **`NET-REQ-06`** | `TriClockEnvelope` monotonic time sync (`GAP-05`) | `anvil-core`, `qualia-snow`, `qualia-authority` | Net-New | `WP-AUTH-05, 15` |
| **`NET-REQ-07`** | `M31` RLN rate-limited Commons CRDT mesh + ActivityStreams-RDF bridge | `qualia-vault`, `qualia-qdnf`, `qualia-solid-bridge` | Partial (`rln_zk`) | `WP-AUTH-21` |

### 2.3 Six Shared Aether RSX Fiduciary Widgets (`§24.5`)
Build **once** in a shared widget module (`Aether/packages/qualia-host` or `qualiaDB/crates/webizen-studio` / `poet-aether-ui` — reusable by `wellfair`, `cooperative-projects`, `webizen-browser`, and `webizen-os-shell`, zero JS/V8):
1. `<AuraContextBanner/>` — Active `Class A..D` hat indicator.
2. `<BraidConfidenceMeter/>` — Continuous `T0..T4` gradient meter (layer-1 plain language, no raw bps unless Layer 3).
3. `<FiduciaryConsentOverlay/>` — Non-bypassable high-contrast causal-boundary modal.
4. `<AnchorCrestScanner/>` — Real-time camera viewfinder for `Anchor92`/`Anchor128` (`WP-ANCHOR-05` shaders).
5. `<MicroLedgerVoucherTicker/>` — Velocity caps & `70/20/10` recoupment paydown bar.
6. `<SafeCallTrustHud/>` — **Already exists on `0.0.41.7` (`poet-aether-ui`)**; extract/share for `pulse-chat` & `webizen-os-shell`.

### 2.4 System Acceptance Criteria (`AC-01`–`16`, Normalized from `sourcedoc` `53.–68.`)

| ID | Criterion | Verified By |
| :---: | :--- | :--- |
| **`AC-01`** | Modes `M1`, `M2`, `M3` run cleanly without requiring interactive local biometric hardware | Phase 0 + `WP-AUTH-01` |
| **`AC-02`** | Zero binary pass/fail auth collapses; all evaluations emit corrected 128B `AuthBraidAssessment` | `WP-AUTH-01` (`DEC-03`) |
| **`AC-03`** | Silicon attestation (`TPM`/`AVF pKVM`) cryptographically distinguishable from software agents | `WP-AUTH-05` |
| **`AC-04`** | Strict AuthN vs AuthZ separation (`qualia-authz` independent modal evaluation) | `WP-AUTH-03` |
| **`AC-05`** | Raw biometric frames & `CDEK`s pinned in `mlock` RAM and `zeroize`d within `5 ms` | `WP-AUTH-02, 06` |
| **`AC-06`** | Pure-PQC transport (`ML-KEM-768/1024`, `ML-DSA-65/87`); pairing curves disallowed | `DEC-04`, Phase Gamma |
| **`AC-07`** | Zero raw biometric / granular location egress across process/wire (`Q_Sanct`) | `WP-AUTH-04` |
| **`AC-08`** | Silent `ProximitySafetyVeil` triggers zeroization with zero UI error artifacts | `WP-AUTH-03, 09` |
| **`AC-09`** | `< 150 ms` multi-user shared-device seat switch (`GAP-01`) | `WP-AUTH-02, 07` |
| **`AC-10`** | `Anchor92` in-band watermarks survive transcoding and resolve to author attributions | `WP-AUTH-10` (existing base) |
| **`AC-11`** | Walletless ZKP entitlement verification via `Q-SPARQL-MM` (`M4-W`, `< 150 ms` proof+wipe) | `APP-PIPE-09` (`qualia-pouw`) |
| **`AC-12`** | Free-will volitional qualification & `REL-01..08` charters + `0x30` protest + anti-parasocial | `WP-AUTH-03, 09` |
| **`AC-13`** | Deterministic `hr-core-seed-v1.q42` (`HR01..HR12`) & non-regressive Ring `0–3` overlays | `WP-AUTH-19` |
| **`AC-14`** | Principal-bounded `L0..L5` refusal rationale without over-disclosure (clamps `L0/L1` on duress) | `WP-AUTH-20` |
| **`AC-15`** | Zero-jargon UX (`UI-INV-01..05`), anti-rage-bait social, pure-Rust `ICU4X` & oral/sign parity | `WP-AUTH-21` |
| **`AC-16`** | Five-stratum daily workflows pass end-to-end with `--no-ai-agents` (`Posture P0`) | Phase 0 + `WP-AUTH-22` |

---

## 3. Reconciled Engineering Work Packets (`WP-AUTH-01`–`WP-AUTH-22`)

Every packet explicitly names **existing `0.0.41.7`/`0.0.41.8` modules to extend** so nothing is duplicated! *(All depend on Phase 0 `Tier B0-0`–`B0-5` completing first.)*

| WP | Stage | Real Target Repo / Crate Path(s) | Upstream WPs | Existing Code to Extend (Do Not Rebuild!) | Core Deliverable & Test Gate |
| :---: | :---: | :--- | :--- | :--- | :--- |
| **`WP-AUTH-01`** | B0 | `qualiaDB/crates/qualia-authority` | Phase 0 | `attestation.rs`, `bods.rs`, `ubo.rs`; `modalities/identity_fabric.rs` | `braid.rs`, `sheaf_eval.rs`, `correlation.rs` (`C-01..08`), `presence.rs`, corrected 128B `AuthBraidAssessment` (`DEC-03` `u64` mask), `StratumBitset` side-table (`DEC-01`). `cargo test -p qualia-authority` (zero-heap Tier-1). |
| **`WP-AUTH-02`** | B0 | `qualiaDB/crates/qualia-vault` | `01` | `abi.rs`, `kdf.rs`, `rln_zk.rs`, `voucher.rs`; `identity/key_vault.rs`, `sanctuary_crypto.rs` | `Shake256` KDF (`0x00..0x04`), `COMP-01..07` `mlock` lockbox + `zeroize <= 5 ms`, `cold_capsule.rs`, `rem_zero_dev.rs`, `< 150 ms` seat-switch. `cargo test -p qualia-vault`. |
| **`WP-AUTH-03`** | B0 | `qualiaDB/crates/qualia-authz` *(new `#![no_std]`)* | `01` | `modalities/logic/deontic.rs`, `temporal_ltl.rs`, `paraconsistent.rs`, `governance/consent_contract.rs` | `ModalAuthzDecision64`, `ProximitySafetyVeil`, `AgentCharterAndVolition64`, Seven-Gate evaluator adapter, `qext:*` `B-TIER-0..4`. `< 1 ms` `SlgArena` bench. |
| **`WP-AUTH-04`** | B1 | `qualiaDB/crates/qualia-qdnf`, `qualia-carriage`, `webizen-host` | `01` | `quic_pulse.rs`, `session.rs`, `q42/volume/kanon_shard.rs`, `AnchorDataboxBridge` | `Q_Sanct` egress functor, `Shield::QuasiPublic`, `0x42` tariff hook, `< 500 ms` revocation gossip, `MutualBraid` verifier-first handshake. Zero raw bio egress packet test. |
| **`WP-AUTH-05`** | B0 | `anvil/crates/anvil-core` | Phase 0 | `node_profile.rs`, `id_fabric.rs`, `crypto_probe.rs`, `host_probe.rs`, `AnvilP64ResidencyScheduler` | TPM 2.0 / AVF pKVM attestation slots, `TriClockEnvelope` monotonic counter, `P0..P2` power tier hints (`DEC-05` keep `H0..H5` intact). |
| **`WP-AUTH-06`** | B2 | `etalon/crates/etalon-render`, `qualia-vision` | `05` | `WP-ANCHOR-05` 5 `EmfCellRecord64` WGSL shaders, `bioseal_lwe.rs`, `challenge_pad.rs`, `qualia-audio` | Corneal Stokes glint, 18.5–20 kHz oral Doppler, watch ECG↔BCG PTT, demographic fairness calibration suite. |
| **`WP-AUTH-07`** | B2 | `webizen-os-shell`, `webizen-browser`, `Aether` | `02..04` | `Aether/packages/native`, `qualia-host`, `chora-worker`, `browser-chrome-aether` | `aura` switcher (`Class A–D`), Wayland non-spoofable status chrome, 6 shared RSX widgets, `Webizen Navigator` (Plenum 10D + Chora 2D). 60 FPS P0 + pixel probe. |
| **`WP-AUTH-08`** | B2 | `qualia-mobile-harness`, `wellfair`, `webizen-os-shell` | `05..07` | `webizen-native-mobile-debian` profile, `etalon-sense-{ble,camera,nfc}` | Android AVF pKVM micro-VM, UWB `< 1.5m` ranging, camera-torch PPG fallback, `S0..S5` power duty-cycling. |
| **`WP-AUTH-09`** | B2 | `wellfair` (`wellfair-core-q42`, `wellfair-aether-ui`) | `02, 03` | `SanctuaryBioSealVault`, dual-PIN duress, `ADR 0011` (`incapacity_switch`, `dead_mans_switch`) | `COMP-01..07` manager, silent `ProximitySafetyVeil` configurator, `REL-01..08` charter studio, `3P-MED/GUARD/PROBATE` UI. |
| **`WP-AUTH-10`** | B2 | `poet`, `qualiaDB/crates/{hmc-kit, qualia-audio}` | `06` | `poet-aether-ui`, `Anchor92` micro-kerning/PDF-VT, `CA-Polar(256,112)` | `PhoneticLikenessFrame64` (`.hmc 0x28`, collision-checked vs `0x20`/`0x21`), splice verifier, `Poet Multimodal Studio`, `ID-33` consent leases. |
| **`WP-AUTH-11`** | B1 | `qualiaDB/crates/qualia-license`, `mediaprophet/license` | `03` | `recoupment.rs`, `domain_licence`, `paydown_gate.py`, `PC-PAYDOWN-1.0` | Class `A–E` fee-switching wired to `AuthBraidAssessment`, `$34.50/hr` AUD living-floor check, `ML-DSA` support in `license/src/crypto_proof.py`. |
| **`WP-AUTH-12`** | B3 | `qualiaDB/crates/qualia-currency` | `01, 11` | `max_flow.rs`, `validation.rs` (`MAX_24H_WORK_MINUTES = 600`) | Braid `bel_natural_bps`-gated `DualFacetVitalIssuance`; anti-bot farming tests. |
| **`WP-AUTH-13`** | B3 | `qualiaDB/crates/qualia-broker` | `11` | `auction.rs`, `quote.rs`, `qualia-authority::ubo` | Blinded RFQ matching + `N >= 2` / `N = 1` multi-officer approval trees wired to `AuthBraidAssessment`. |
| **`WP-AUTH-14`** | B3 | `qualiaDB/crates/{qualia-tax, qualia-tax-vault, qualia-esg}` | `11` | `instrument_compiler.rs`, `wellfare-core-q42::fiscal_assistant` (`HDCW`) | Ring-fenced tax escrow, DTA royalty splits, GST, dual-2027 CARF/DCRR buckets wired to Branch `0x03`. |
| **`WP-AUTH-15`** | B1 | `qualiaDB/crates/qualia-snow` | `01` | `attestation.rs`, `dag_arena.rs`, `radix_sync.rs` | Pure-PQC `BLAKE3-MAC` `pulse` polling (no ephemeral Ed25519!), UBO-capped `QuorumTicket`, offline `PartitionEpochLease`. |
| **`WP-AUTH-16`** | B3 | `qualiaDB/crates/qualia-utxo` | `11` | `cashvm*.rs`, `frost_dkg.rs`, `frost_musig.rs`, 3,504B `HybridChannelVoucher` | Quarantine `k256`/`frost-secp256k1-tr` under `#[cfg(feature = "legacy-ext-utxo-ecc")]`; native rails `ML-DSA-65` only (`DEC-04`). |
| **`WP-AUTH-17`** | B2 | `qualiaDB/crates/qualia-juris` | `03` | `biosecurity.rs`, `merkle_exclusion.rs`, `governance/law_packages.rs` | Geneva IHL carve-outs, `3P-COURT` proportionality gate & `BLAKE3` Merkle-redacted selective extraction (`ADR 0011` leak trace). |
| **`WP-AUTH-18`** | B1 | `qualiaDB/crates/qualia-cli` | `01..03` | `vault`, `q42`, `hmc`, `verify-graph`, `p64_rollout` | `vault recover --capsule`, `vault recover-social`, `vault selective-disclose`, `attest-coerced-work`, offline `REM-SELF`/`REM-ZERO-DEV` drills. |
| **`WP-AUTH-19`** | B2 | `WebCivics/ns`, `qualiaDB` (`semantic_instruments`, `qualia-juris`), `qap-compiler` | `03, 11` | `SI-01..12` collectable `.hmc`, `instrument_compiler.rs`, `QECP v2` (`DEC-04`) | `HR-1..6` compiler, `hr-core-seed-v1.q42` (`HR01..HR12`), `SemanticInstrumentManifest64`, Ring `0–3` non-regression verifier. |
| **`WP-AUTH-20`** | B2 | `qualiaDB/crates/qualia-authz`, `wellfair` | `03, 19` | `qualia-pouw` Plonky3 `M31` STARK | `qrationale:*` `L0..L5` lattice, `BoundedRefusalRationale64` deterministic zeroing above applied tier, duress `L0/L1` clamp, `L5` proof. |
| **`WP-AUTH-21`** | B3 | `webizen-os-shell`, `poet`, `Aether`, `qualia-qdnf` | `04, 07` | 32-script N3 + 32 SIL OFL fonts, `Parley`, `coop-wallet-directory-chat` | `APP-SOC-01..06` `.qap` cartridges (`DEC-06`), `UI-INV-01..05`, `#![no_std]` `ICU4X` shaping, multi-calendar, UTF-8 `CommonsSocialEnvelope64`, oral/sign parity. |
| **`WP-AUTH-22`** | B3 | `cooperative-projects`, `webizen-os-shell`, `wellfair`, `poet`, `qualiaDB` | `11, 12, 19, 21` | `coop-ledger`, `coop-plan`, `coop-qapp`, `qualia-cooperative-core`, `qualia-currency` | `collab-fairness.qap` & `ledger-commons.qap` projections (`DEC-06`), `qext:*` `B-TIER-0..4` airlock E2E, full `--no-ai-agents` (`Posture P0`) gate (`AC-16`). |

---

## 4. Three-Phase Workspace PQC Cutover Schedule (Cross-Linked to `DEC-04`)

| Phase | Target Window | Gate Conditions |
| :--- | :--- | :--- |
| **Phase Alpha** *(Dual-Stack Coexistence)* | Immediate (after Phase 0 `B0-5`) | Ship `QECP v2` (`0x03`/`0x04`), `Shake256` KDF, `BLAKE3-MAC` `pulse`, `Plonky3 M31` `Q-SPARQL-MM` alongside `v1` verifiers. No breaking lockouts. |
| **Phase Beta** *(Pure-PQC Default Promotion)* | Mid-2027 | New vaults/keys/`.qap`s/sessions default to pure-PQC (`PQC-General-L3` / `PQC-CNSA2-L5`). Remove `zk-culling` (`BLS12-381`) from defaults; retire `qualia-client-core` `Wal` & `shamir_recovery` shims. |
| **Phase Gamma** *(Zero-ECC Freeze)* | **Prior to 31 Dec 2027** | Disable classical curve keygen/signing across internal crates (`compile_error!` guard). Keep `k256`/`frost` strictly under `qualia-utxo` `legacy-ext-utxo-ecc` and `X25519MLKEM768` strictly inside `chora-engine` external TLS. |

---

## 5. Immediate Next Steps (Upon User Authorization to Exit Docs-Only Mode)

1. `qualiaDB` is initialized on **`0.0.41.9`** (branched from `origin/0.0.41.8` @ `95ed2982`). When exiting docs-only mode, cut matching **`0.0.41.9`** branches across the sibling repositories from their latest verified frontier heads (`0.0.41.8`, `0.0.41.7`, `dual-stack-native-v1`, and `clean-room-main`/`wp1-chora-engine-parity`) per [`00`](./00-application-readiness-and-baseline-bootstrap.md) §2 `Tier B0-0`.
2. Approve attaching/cloning `webizen-os-shell`, `webizen-host`, `WebCivics-Databox`, and `WebCivics/ns`.
3. Execute **`Tier B0-0` → `Tier B0-5`** from [`00-application-readiness-and-baseline-bootstrap.md`](./00-application-readiness-and-baseline-bootstrap.md) (including parity, `q_hash`, Linux `KeyVault`, and `C:/github/` fixes) until all 8 apps run cleanly in `Posture P0` and compile to `.qap`.
4. Only then dispatch `Stage B0` (`WP-AUTH-01`, `02`, `03`, `05`).
