# `20270101` Planning Pack — QualiaDB & Webizen v3.2 Decomposition, Codebase Alignment & Prerequisite-First Application Roadmap

**Copyright (c) 2026–2027 Timothy Charles Holborn.** Licensed under Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`), transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Article 27(2) and ICESCR Article 15(1)(c)).

**Date:** 1 January 2027 (`Australia/Sydney` / UTC)  
**Target Working Branch:** `0.0.41.9` (branched from `origin/0.0.41.8` Wave 3 SCC 78-crate baseline @ `95ed2982`)  
**Session Mode:** Documentation-only planning & codebase alignment (zero Rust/source/manifest modifications).  
**Immutable Source Document:** [`../sourcedoc/QualiaDB_&_Webizen__Human-Centric_Agency,_Cryptographic_Identifier_Braid,_Modal_Authorisation_&_Neuro-Symbolic_Application_Architecture_(v3.2).md`](../sourcedoc/QualiaDB_&_Webizen__Human-Centric_Agency,_Cryptographic_Identifier_Braid,_Modal_Authorisation_&_Neuro-Symbolic_Application_Architecture_(v3.2).md) (2,619 newline-terminated lines / 379,520 bytes, SHA-256 `fcf543743b888eacdb003da38cc0e148c16e56d2409f514cbad61eebc634639f`).

---

## 1. Purpose of This Planning Pack

The attached v3.2 architecture specification was authored externally (by Gemini) **without direct access to the live repositories**. As a result, it captures high-value architectural intent — five-way de-conflation, Cryptographic Identifier Braid, cellular sheaf consistency, `Q_Sanct`, walletless `Q-SPARQL-MM`, `ProximitySafetyVeil`, `REL-01..08` charters, `HR01..HR12` treaty pipeline, `L0..L5` refusal rationale lattice, `COMP-01..07`, `REM-SELF` / `REM-ZERO-DEV`, `P0/P1/P2` neuro-symbolic continuum, and `B-TIER-0..4` adaptive platform governance — while simultaneously:

1. **Missing already-implemented `0.0.41.7` / `0.0.41.8` subsystems** (e.g., `qualia-authority`, `qualia-vault`, `qualia-juris`, `qualia-license`, `qualia-qdnf`, `qualia-pouw` Plonky3 `M31` STARKs, `qualia-snow`, `qualia-utxo`, `qualia-currency`, `qualia-broker`, `qualia-tax`, `hmc-kit`, `BioSeal` LWE, `KAnonShardView`, `Anchor92`/`Anchor128`, `poet-aether-ui`, `wellfair-aether-ui`, `coop-aether-ui`, and `webizen-browser-app` on `dual-stack-native-v1`).
2. **Proposing breaking bit-layout / struct / naming collisions** (notably v3.2 §4.3's inline `NQuin` bit layout colliding with `frame_layout.rs`, `AuthBraidAssessment`'s 32-bit mask overflowing on `ID-33`, `AnvilHwProfile::H0..H5` inversion, and `bcp47_language_code` labeled `"ASCII"`).
3. **Assuming applications are already running**, when on disk today default branch mounts (`main` / `master` / `stable`), unmounted companion repositories, hardcoded Windows `C:/github/...` paths, and unfinished native runtime gates prevent the full application suite from building and launching cleanly together.
4. **Carrying an unreconciled multi-draft concatenation tail (`lines 2175–2619`)** with superseded duplicates of `§9 / §9A / §10 / §11` alongside four valuable displaced Humanitarian Use Cases (`HUC-11`, `HUC-15`, `HUC-16`, `HUC-20`) and `§8A.3` SHACL/N3 rules.

This `initialplanning/` suite **pulls the entire v3.2 document apart into modular engineering specifications**, reconciles every claim against verified repository state (both currently mounted default branches and remote frontier branches `0.0.41.7` / `0.0.41.8` / `dual-stack-native-v1` / `clean-room-main`), and locks in a **strict Phase 0 Application-Readiness-First bootstrap** before implementing complex dependent features (`WP-AUTH-01..22`).

> **Note on `.gitignore` & Publication:** Per `qualiaDB/.gitignore` lines 238–240, `docs/plans/` is excluded from Git by default. Matching `codebase-restructure-0.0.40/` and `optimisation-audit-2026-12-31/`, `docs/plans/20270101/` is intentionally tracked on branch **`0.0.41.9`** via `git add -f`.

---

## 2. Reading Order & Pack Contents

| Order | File | Purpose |
|------:|------|---------|
| — | [`../sourcedoc/QualiaDB_&_Webizen__..._(v3.2).md`](../sourcedoc/QualiaDB_&_Webizen__Human-Centric_Agency,_Cryptographic_Identifier_Braid,_Modal_Authorisation_&_Neuro-Symbolic_Application_Architecture_(v3.2).md) | Verbatim byte-exact preserved source document (do not modify) |
| **0** | [`00-application-readiness-and-baseline-bootstrap.md`](./00-application-readiness-and-baseline-bootstrap.md) | **START HERE.** Phase 0 prerequisite plan: fixing branch skew, unmounted repos, Windows paths, parity/`q_hash`/Linux `KeyVault` bugs, and Aether runtime gates so **every application runs properly first** (`Tier B0-0` → `Tier B0-5`) |
| **1** | [`01-codebase-alignment-and-divergence-ledger.md`](./01-codebase-alignment-and-divergence-ledger.md) | Master spec-vs-code reconciliation ledger: **`DEC-01`–`DEC-08`** (`frame_layout.rs`, crate map, corrected `#[repr(C)]` structs, PQC/Zero-ECC, `H0..H5`, `.qap` projections, Chora 3-way split, trailing-draft merge) |
| **2** | [`02-part1-posture-ontology-nquin-and-causal-context.md`](./02-part1-posture-ontology-nquin-and-causal-context.md) | Pull-apart & alignment of **Part I (§§1–5)**: De-conflation, `M1–M4` / `M4-W`, `QualiaAuth`, `EnvRealm`, Sheaf/$Q_{\text{Sanct}}$, `STRAT-1..6`, `qrel:*`, `NQuin` ABI, causal-temporal algebra, 9-facet context, `GAP-01..06` |
| **3** | [`03-part2-identifier-braid-biometrics-zkp-likeness-and-presence.md`](./03-part2-identifier-braid-biometrics-zkp-likeness-and-presence.md) | Pull-apart & alignment of **Part II (§§6–11)**: `ID-01..33`, `BIO-01..18` & `BioSeal`, `Q-SPARQL-MM` ZKP, `M-MED-1..7` & `PhoneticLikenessFrame64`, `S0..S5` presence & `PersistentPresenceState64`, `C-01..C-08` & corrected 128B `AuthBraidAssessment` |
| **4** | [`04-part3-pqc-zero-ecc-and-microledger-coupling.md`](./04-part3-pqc-zero-ecc-and-microledger-coupling.md) | Pull-apart & alignment of **Part III (§§12–13)**: Single-root vault keyring (`0x00..0x04`), microledger coupling, residual ECC audit, `QECP v2`, `PQC-General-L3` / `PQC-CNSA2-L5`, and Alpha/Beta/Gamma cutover |
| **5** | [`05-part4-modal-authz-volition-hr-pipeline-and-refusal-lattice.md`](./05-part4-modal-authz-volition-hr-pipeline-and-refusal-lattice.md) | Pull-apart & alignment of **Part IV (§§14–18)**: Actor Classes `A–E`, `qualia-authz` & `ProximitySafetyVeil`, *Forum Internum* & `REL-01..08`, `HR-1..6` / `HR01..HR12` pipeline, and `L0..L5` refusal rationale lattice |
| **6** | [`06-part5-vault-resilience-compartments-and-humanitarian-dispatch.md`](./06-part5-vault-resilience-compartments-and-humanitarian-dispatch.md) | Pull-apart & alignment of **Part V (§§19–21 + §8A.3)**: `REM-SELF`, `REM-ZERO-DEV`, `COMP-01..07`, `3P-MED/GUARD/PROBATE/COURT`, merged **`HUC-01..HUC-24`** catalog, and Seven-Gate `SLG-VM` dispatch |
| **7** | [`07-part6-commons-polylingual-social-and-five-stratum-apps.md`](./07-part6-commons-polylingual-social-and-five-stratum-apps.md) | Pull-apart & alignment of **Part VI (§§22–23)**: `Sphere::Selfhood` ↔ `PermissiveCommons`, `APP-SOC-01..06`, 5 Usability Invariants, `Q42LEX`/ICU4X, `P0/P1/P2` continuum, Strata `S1..S5`, `B-TIER-0..4` external platform governance |
| **8** | [`08-requirements-traceability-and-staged-roadmap.md`](./08-requirements-traceability-and-staged-roadmap.md) | Pull-apart & alignment of **§§24–26**: Master traceability matrix (`APP-REQ-01..12`, `NET-REQ-01..07`, `GAP-01..06`, `UI-INV-01..05`, `RSX-WIDGET-01..06`, `AC-01..16`), dependency DAG, and re-sequenced `WP-AUTH-01..22` |

---

## 3. Structural Anatomy & Editorial Audit of the 2,619-Line Source Document

The preserved v3.2 file breaks cleanly into an **authoritative core (`lines 1–2174`)** and an **appended multi-draft concatenation tail (`lines 2175–2619`)**:

### 3.1 Authoritative Core (`Lines 1–2174`)

| Region | Source Lines | Sections | Core Topics | Planning File |
| :--- | :--- | :--- | :--- | :--- |
| Preamble | `1–11` | Header | Classification, maturity posture, date, target repos, license notice | `README.md`, `01` |
| **Part I** | `12–288` | §§1–5 | Dual-horizon posture, 5-way de-conflation, `M1–M4`/`M4-W`, `QualiaAuth` (6 sorts, 7 morphisms, 6 `EnvRealm`s), Sheaf $H^0/H^1$ & $Q_{\text{Sanct}}$, `STRAT-1..6`, `qrel:*`, 48B `NQuin`, causal-temporal algebra, 9-facet context, `GAP-01..06` | `02` |
| **Part II** | `289–683` | §§6–11 | `ID-01..33`, `BIO-01..18` & LWE `BioSeal`, `Q-SPARQL-MM` ZKP, `M-MED-1..7` & `PhoneticLikenessFrame64`, `S0..S5` & `PersistentPresenceState64`, `C-01..C-08` & `AuthBraidAssessment` | `03` |
| **Part III** | `684–744` | §§12–13 | Single-root `SHAKE-256` keyring (`0x00..0x04`), Master Plan v2.2 coupling, Pure-PQC Zero-ECC cutover (`PQC-General-L3` / `PQC-CNSA2-L5`) | `04` |
| **Part IV** | `745–1576` | §§14–18 | Classes `A–E`, `qualia-authz` & `ProximitySafetyVeil` (`ModalAuthzDecision64`), *Forum Internum* & `REL-01..08` (`AgentCharterAndVolition64`), `HR-1..6` / `HR01..HR12` (`SemanticInstrumentManifest64`), `L0..L5` (`BoundedRefusalRationale64`) | `05` |
| **Part V** | `1577–1792` | §§19–21 | `REM-SELF` & `REM-ZERO-DEV`, `COMP-01..07` & `3P-MED/GUARD/PROBATE/COURT`, `HUC-01..20`, Seven-Gate `SLG-VM` dispatch | `06` |
| **Part VI** | `1793–2126` | §§22–24 | `PermissiveCommons`, `APP-SOC-01..06`, 5 Usability Invariants, `Q42LEX`/ICU4X (`CommonsSocialEnvelope64`), `P0/P1/P2`, Strata `S1..S5`, `B-TIER-0..4`, `APP-REQ-01..12`, `NET-REQ-01..07`, `APP-PIPE-01..11`, Phase Alpha–Gamma, 6 RSX Widgets | `07`, `08` |
| **Part VII** | `2127–2174` | §§25–26 | `WP-AUTH-01..22` and `AC-01..16` (numbered `53.–68.` in the markdown export list) | `08` |

> **Minor Editorial Defects Spotted Inside `Lines 1–2174`:**
> - **Duplicate `§23.5` heading:** `line 1957` (`Behavior-Adaptive Governance Engine`) and `line 2043` (`Normative RDFS & W3C SHACL Contract: Zero-AI Sufficiency`, which is an earlier subset superseded by `§23.6` at `line 1971`). Resolved in [`07`](./07-part6-commons-polylingual-social-and-five-stratum-apps.md).
> - **Numbered list artifact from doc export:** `§3.1` starts at `3.`, `§4.2` starts at `9.`, `§8.3` at `14.`, `§19.2` at `18.`, `§22.2` at `23.`, `§24.1` at `28.`, `§24.2` at `40.`, `§24.5` at `47.`, `§26` at `53.`. Normalized in this planning pack to canonical IDs (`AC-01..16`, etc.).
> - **Prohibited vocabulary check:** Verified `0` occurrences of the banned legacy self-governance terms (per `ADR 0011` and repository `AGENTS.md` rules) in both the source document and `initialplanning/`.
> - **Codebase line-number drift / missing Master Plan v2.2 & Lexicon v1.9 files:** `"master plan v2.2"` and `"lexicon v1.9"` do not exist in `qualiaDB/docs/`; live equivalents are `WIP/docs/V0.0.41.7-SOTA-WORLD-V25-P64V5-AND-TRACK-C-CLOSURE.md`, `WIP/docs/specs/*`, and `qualiaDB/docs/manuals/adr/0015-q42-v4-namespaced-lexicon.md`.

### 3.2 Multi-Draft Concatenation Tail (`Lines 2175–2619`) — Preserved & Reconciled

| Source Lines | Content | Disposition |
| :--- | :--- | :--- |
| `2175–2199` | Earlier `HUC-01..20` table containing **4 distinct scenarios not identical to `§21.2`**: `HUC-11` (Bereavement/Probate 30-day Living-Principal Liveness Veto + `COMP-07` crypto-shredding), `HUC-15` (Journalism/Election quote-splicing), `HUC-16` (Performers/Indigenous Oral Custodians `ID-33 LikenessConsentLeaseVC`), `HUC-20` (Workplace Right-to-Disconnect `0x43`) | **Merged** into unified `HUC-01..HUC-24` in [`06`](./06-part5-vault-resilience-compartments-and-humanitarian-dispatch.md) |
| `2200–2391` | Detailed `§8A.3` `cml:ContextEnvelope` + `qresp:*` SHACL/N3Logic listings (Break-Glass `COMP-02..07` firewall, Duress priority, `REM-ZERO-DEV` quorum, Probate 30-day liveness veto) | **Integrated** into Part V (`06`) |
| `2392–2482` | Draft A of `§9 / §9A / §10 / §11` (`APP-PIPE-01..10`, `WP-AUTH-01..21`) | **Superseded** by §§24–26 (unique insights kept in `08`) |
| `2483–2567` | Draft B of `§9.2 / §9A / §10` (`APP-PIPE-01..09`, `WP-AUTH-01..19` — notably captures `Webizen Navigator` = Plenum 10D + Old-Web Worker, and `Poet Multimodal Studio`) | **App-context retained** in `00` & `08`; WP numbering superseded by `WP-AUTH-01..22` |
| `2568–2619` | Draft C of `§11` & `WP-AUTH-01..17` | **Superseded** by §§25–26 |

---

## 4. Summary of Load-Bearing Alignment Decisions (`DEC-01`–`DEC-08`)

Detailed rationale and exact file/line references live in [`01-codebase-alignment-and-divergence-ledger.md`](./01-codebase-alignment-and-divergence-ledger.md).

| ID | Decision Area | Verdict |
| :--- | :--- | :--- |
| **`DEC-01`** | 48-Byte `NQuin` Bit Layout (`§4.3` vs `frame_layout.rs` / ADR 0001 / ADR 0008) | **Preserve `frame_layout.rs` intact.** Do NOT move opcodes/parity/stratum tags inline. Enforce `STRAT-1..6` via `Q42LEX` v4 namespaces + indexed `SlgArena` stratum bitset + `SHACL → SlgOpcode` traps. Keep `parity = s ^ p ^ o ^ c ^ m`. |
| **`DEC-02`** | Crate & Repo Topology (`main` 31 crates vs `0.0.41.8` 78 crates) | **Converge on `0.0.41.8` / `0.0.41.7` crates.** Extend existing `qualia-authority` and `qualia-vault`; add `#![no_std]` `crates/qualia-authz` beside them; keep `SLG-VM` in `qualia-core-db/src/governance/webizen/` (no premature monolith split). |
| **`DEC-03`** | Eight `#[repr(C, align(8))]` Binary Structs | **Reuse `qualia_vault::LeU128`. Fix `AuthBraidAssessment` (`active_identifier_mask: u64` for `ID-01..64`, `u16`/`i16` bps fields = exact 128B, zero implicit padding).** Fix `CommonsSocialEnvelope64::bcp47_language_code` comment/validation from `"ASCII"` to UTF-8. |
| **`DEC-04`** | PQC / Zero-ECC (`§13` vs `QECP v1`, Groth16, `qualia-utxo`, `chora`) | **Add `QECP v2` (`ML-DSA-87 + SLH-DSA-SHAKE-128f` & `ML-DSA-65 Pure`)** to `qap-compiler` + `qualiaDB`; use `Plonky3 0.8.0 M31` (already in `qualia-pouw` on `0.0.41.8`); phase cutover Alpha → Beta → Gamma prior to 31 Dec 2027. |
| **`DEC-05`** | `AnvilHwProfile::H0..H5` Inversion | **Keep `anvil-gpu` `H0` (highest GPU) → `H5` (CPU) unchanged.** Rename v3.2 client sensor tiers to `SanctuaryEndpointClass::{E0..E4}` alongside `RuntimeMode::{M1..M4, M4W}`. |
| **`DEC-06`** | Portable `.qap` App Projections (ADR 0012 / ADR 0013) | **Ship Stratum S2–S5 suites as modular `.qap` cartridges/projections** inside `webizen-os-shell`, `poet.qap`, `wellfair.qap`, `cooperative-projects.qap`, and `webizen-browser` — never as a competing manifest ABI or 13 disconnected binaries. |
| **`DEC-07`** | `Chora` Three-Way Disambiguation | Strictly separate: (1) QualiaDB `chora/` commons canvas (Ring B), (2) clean-room zero-MPL `chora/crates/*` 2D engine, and (3) MPL-2.0 Servo-derived `chora-engine` / `WebCivics/chora` sibling worker. |
| **`DEC-08`** | Multi-Draft Tail (`lines 2175–2619`) | Merge displaced scenarios into **`HUC-01..HUC-24`**, fold `§8A.3` SHACL/N3 into Part V, retain Navigator/Poet pipeline context, retire duplicate `§9/9A/10/11` numbering. |

---

## 5. High-Level Execution Order (Applications Running First!)

```text
PHASE 0 — APPLICATION READINESS & BASELINE BOOTSTRAP (Mandatory Prerequisite)
  Tier B0-0: Branch sibling repos to 0.0.41.9 (qualiaDB already branched from 0.0.41.8!), attach missing repos, fix C:/ paths
  Tier B0-1: Standalone foundations green (anvil, qap-compiler, license)
  Tier B0-2: Core substrates green (etalon, qualiaDB + parity/q_hash/Linux KeyVault fixes, vibe-script, hypermedia-production)
  Tier B0-3: Native UI & Web Worker green (chora, Aether root + qualia-host + chora-worker + pixel smoke)
  Tier B0-4: All 8 app surfaces running in Posture P0 (--no-ai-agents):
             poet → wellfair (depends on poet-aether-ui!) → cooperative-projects → webizen-browser
             → webizen-os-shell → webizen-host + Solid-CSS-Databox → webizen-website → synth
  Tier B0-5: End-to-end .qap compile, QECP verify, collect != activate quarantine, and .qar chain verify
        │
        ▼
STAGE B0 — Headless Ontology, Vault, Braid & Zero-ECC Phase Alpha (APP-PIPE-01..02; WP-AUTH-01..03, 05)
STAGE B1 — CLI Recovery, QDNF Q_Sanct, Databox & Core Ledger Coupling (APP-PIPE-03..05; WP-AUTH-04, 11, 15, 18)
STAGE B2 — Silicon/WGSL Liveness, WellFair Sanctuary, Native Shell & HR/Refusal Engines (APP-PIPE-06..08; WP-AUTH-06..10, 17, 19, 20)
STAGE B3 — Walletless M4-W Kiosk, Commons/Social Suite, Fair Projects & Economics (APP-PIPE-09..11; WP-AUTH-12..14, 16, 21, 22)
        + Crypto Cutover Phase Beta (Mid-2027) → Phase Gamma (Pre-Dec 31, 2027 Zero-ECC Freeze)
```

---

## 6. Document Verification Baseline (1 January 2027)

- **Active `qualiaDB` branch:** **`0.0.41.9`** (branched from `origin/0.0.41.8` @ `95ed2982`, 78 workspace crates, `0` non-trivial normal-dep SCCs; prior `main` audit @ `51d1521` had 31 active crates + 3 excluded).
- **Remote `qualiaDB` reference checked:** `0.0.41.7` @ `8777d2e` (58 crates, closure report `b7bd0c4`), `0.0.41.8` @ `95ed2982` (78 crates, Wave 3 SCC report `879eb8da`).
- **All sibling repositories under `/home/antigravity/mediaprophet/` inspected read-only** (plus remote heads and `gh api` checks for `webizen-os-shell`, `webizen-host`, `webizen-desktop`, `chora-engine`, and `WebCivics/*`).
- **Build/runtime status:** No builds or tests were run during this documentation-only session; existing test results cited from repo records (`native-test-repair-2026-11-05.md`, `V0.0.41.7-SOTA-WORLD-V25-P64V5-AND-TRACK-C-CLOSURE.md`, `11-wave3-scc-extraction-and-final-verification-report.md`, `14-IMPLEMENTATION-TRACKER.md`) are explicitly labeled as historical recorded evidence, not re-executed here.
