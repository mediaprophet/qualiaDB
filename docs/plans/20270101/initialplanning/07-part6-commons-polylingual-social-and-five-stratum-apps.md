# `07` — Part VI Alignment Spec: Permissive Commons, Poly-Lingual Social & Five-Stratum Apps (§§22–23)

**Copyright (c) 2026–2027 Timothy Charles Holborn.** Licensed under Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`), transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Article 27(2) and ICESCR Article 15(1)(c)).

**Source Coverage:** `sourcedoc` lines `1793–2066` (`§§22–23`, resolving duplicate `§23.5` heading at `line 2043` into unified `§23.6` contract).  
**Governing Decisions:** [`DEC-03` (UTF-8 `CommonsSocialEnvelope64`)](./01-codebase-alignment-and-divergence-ledger.md#dec-03--audit--corrections-of-all-eight-reprc-align8-binary-structs), [`DEC-06` (`.qap` cartridge projections)](./01-codebase-alignment-and-divergence-ledger.md#dec-06--portable-qap-application-projections-adr-0012--adr-0013-alignment).

---

## 1. §22 — Dual-Sphere Commons, `APP-SOC-01..06`, Usability & Poly-Lingual Parity

### 1.1 Dual-Sphere Membrane (`Sphere::Selfhood` ↔ `PermissiveCommons`)
- **`qcommons:PermissiveCommonsGraph`:** Content-addressed, append-only shared substrate. Permanently zero-fee for `Class A` natural persons and `Class B` humanitarian/civics co-ops; works graduating from `PC-PAYDOWN-1.0` finite recoupment transition automatically into the Commons.
- **Anti-enclosure seals:** Published works embed `Anchor92`/`Anchor128` watermarks + persistent `W3C PROV` `NQuin`s preserving UDHR Art. 27(2) attribution; unconsented commercial harvesting (`Class C/D/E`) triggers `0x42 QdnfTariffRequired`.
- **`qsocial:DecentralizedSocialSpace`:** Zero algorithmic rage-bait, zero engagement sorting, zero surveillance feeds. Uses peer-owned `WebCivics-Databox` / `Solid-CSS-Databox`, `qualia-qdnf pulse`, local `:4242` LAN/UWB/LoRa meshes, and airlocked ActivityStreams-RDF bridges with strictly chronological, bioregional, guild, or circle lenses.

### 1.2 Social & Commons Suite (`APP-SOC-01`–`06`) Mapped via `DEC-06`
*(Do NOT spawn 6 isolated duplicate chat/directory stacks — mount as modular Stratum S2 `.qap` cartridges sharing `coop-wallet-directory-chat`, `qualia-qdnf`, `qualia-solid-bridge`, and `poet` `Q42LEX` v4!)*

| ID | Package | Purpose | Deterministic `P0` Core | Safety / Non-Coercion |
| :---: | :--- | :--- | :--- | :--- |
| **`APP-SOC-01`** | `commons-agora.qap` | Neighbourhood/bioregional noticeboards, skill share, tool lending | `CB-USRI` chronological boards + `M31` RLN posting | Zero ads/pixels; graceful expiry; pairwise `did:qi` |
| **`APP-SOC-02`** | `social-circles.qap` | Kin, friends, care groups & guilds (Ring A/B/C) | `qrel:*` rings + `REM-ZERO-DEV` setup + calendars | `REL-04/05`; one-tap severance; anti-crawl |
| **`APP-SOC-03`** | `pulse-chat.qap` | 1:1, family & guild encrypted messaging/calls | `quinn-proto` `ML-KEM-768` + offline `:4242` mesh | `0x43` quiet hours; `ProximitySafetyVeil` auto-mute |
| **`APP-SOC-04`** | `community-grounds.qap` | Microgrids, community kitchens, tool libraries, civic voting | `qualia-currency` mutual credit + solar surplus | 1-human-1-ticket UBO-grounded quorum |
| **`APP-SOC-05`** | `commons-forge.qap` | Open curricula, repair manuals, public-domain media | `.q42`/`.hmc` browser + `Anchor92` check + fork | `PC-PAYDOWN-1.0` + moral attribution |
| **`APP-SOC-06`** | `polyglot-commons.qap` | First-language preservation, bilingual glosses, oral & sign | Diplomatic alignment + `.qac` viseme + `Q42LEX` v4 | `TK/BC` `0x0008` custodial safeguards |

### 1.3 Five Zero-Jargon Usability Invariants (`UI-INV-01`–`05`)
1. **`UI-INV-01`:** Ban raw crypto/ontology jargon in primary screens (`ML-DSA-65`, `NQuin`, `SLG-VM`, `SHACL`, `bps` → *"Protected"*, *"Family Circle"*, *"Verified Human"*, *"Local Storage"*, *"Safety Shield"*).
2. **`UI-INV-02`:** Three-layer progressive disclosure (Layer 1: calm everyday card → Layer 2: plain-language rationale → Layer 3: raw `NQuin`/proof inspector).
3. **`UI-INV-03`:** Forgiving 15–60s calm undo window + one-tap relationship pause/revoke.
4. **`UI-INV-04`:** Offline-first `< 2 ms` local `mmap` responsiveness (zero spinner/cloud-gate blocking).
5. **`UI-INV-05`:** Universal assistive & low-literacy parity (screen-readers, serene high-contrast, oral prompts, switch controls, pictorial icons).

### 1.4 Poly-Lingual, Multi-Calendar & Oral/Sign Architecture (`qi18n:*`)
- **Concept-First `Q42LEX` v4 Synsets:** UI labels reference stable 64-bit concept IDs projected through `locale-{bcp47}.q42` SuperBlocks (inflections, CLDR plurals, honorifics).
- **Existing Codebase Reuse:** `qualiaDB` already ships **32-script / 50+ language N3 ontology + 32 bundled SIL OFL-1.1 fonts (`vendor/fonts/`)** (`WIP/docs/VIBE-ETALON-ZERO-CSS-UI-P64-OFFLINE-SANCTUARY-ROLLOUT.md`) plus `Parley` + `AccessKit` + IME in `Aether`. Add pure-Rust **`ICU4X`** (`#![no_std]`) shaping for UAX #9 BiDi (Arabic/Hebrew), Indic/SEA conjuncts, vertical CJK + ruby, and Australian Indigenous **Austlang** orthographies.
- **Multi-Calendar Projection:** Internal monotonic `TAI64N` projected onto Gregorian, Islamic Hijri, Hebrew, Persian Solar Hijri, Buddhist, or local ecological/seasonal calendars.
- **First-Class Oral & Sign Parity:** Spoken `.qac` (`PhoneticLikenessFrame64`) and `.10d SKL2` sign-language recordings carry equal legal/evidentiary standing as written documents.
- **Struct Fix (`DEC-03`):** `CommonsSocialEnvelope64` (64B, `align(8)`) — update `bcp47_language_code: [u8; 8]` validation contract from `"ASCII"` to **null-padded UTF-8** BCP-47 / Austlang tag.

---

## 2. §23 — Five-Stratum Stack, `P0/P1/P2` Continuum & Adaptive External Platform Governance

### 2.1 De-Conflating Symbolic AI, Sub-Symbolic Neural Models & Autonomous Agents
- **`Posture P0` — Standalone Deterministic Symbolic AI (`--no-ai-agents`):** `.q42` `NQuin` KR&R, RDFS, SHACL/ShEx, N3Logic, Modal `SLG-VM`. **Zero probabilistic neural models, zero autonomous agents, zero network required.** Every daily human workflow across all 5 strata MUST pass in `P0`.
- **`Posture P1` — Offline Local Neuro-Symbolic AI (Zero WAN):** Couples compact local **`.p64` v5.0** specialist models (`qualia-p64-runtime`, `etalon-inference-kernel`, `AnvilP64ResidencyScheduler` — **already built on `0.0.41.7`/`0.0.41.8`!**) directly to local `P0` `SLG-VM`/SHACL constraints with zero internet sockets.
- **`Posture P2` — Airlocked & Behavior-Governed External Platforms (`qext:*`):** Controlled bridge to external clouds, closed AI ecosystems, and institutional portals strictly across `qext:ExternalPlatformAirlock`.

### 2.2 Five Interlocking Strata (`S1`–`S5`, with `S2` as Horizontal Connective Tissue)
```text
S5: PLURALISTIC ECONOMICS        (coop-ledger, qualia-currency, qualia-broker, qualia-tax, community-grounds)
 ▲
S4: COLLABORATIVE PROJECTS       (cooperative-projects / collab-fairness.qap, poet.qap, commons-forge)
 ▲
S3: PERSONAL & FAMILY WELFARE    (wellfair.qap: COMP-01..07, ProximitySafetyVeil, Anchor128, dietary L2/L3)
 ▲      ▲                 ▲
 │      ▼                 │
S2: SOCIAL & PERMISSIVE COMMONS  (APP-SOC-01..06: horizontal connective tissue across S3, S4, S5!)
 ▲
S1: DETERMINISTIC FOUNDATIONS    (qualia-authority, qualia-vault, qualia-authz, SLG-VM, Anvil, Etalon, Aether, ICU4X)
```

### 2.3 Multi-Posture Execution Mapping & Codebase Alignment
- **Stratum S4 (`collab-fairness.qap` → `cooperative-projects`):** Reuses `qualia-cooperative-core` (`COP-01..19`, 9-stage lifecycle, `Pool Funded != Contributor Paid`, add-wins merge by entry ID) + `crates/coop-{ledger,plan,interop,portal-web,connectors,qapp,wallet-directory-chat,aether-ui}` + `work-graph`. Tracks 5 weighted contribution facets (creation, semantic instruments, care/logistics, translation/a11y, equipment/capital) + `0x30` dissent branches.
- **Stratum S5 (`ledger-commons.qap`):** Reuses `coop-ledger` + `qualia-vault` + `qualia-currency` (`DualFacetVitalIssuance`) + `qualia-license` (`70/20/10` recoupment progress) + `qualia-tax`/`qualia-tax-vault` + `wellfare-core-q42::fiscal_assistant` (`HDCW` dual-2027 CARF/DCRR) + `qualia-snow` + `qualia-broker` (blinded RFQ).

### 2.4 Behavior-Adaptive Governance for External Platforms (`qext:BehavioralPlatformGovernance`)
Deterministic scoring engine inside `qualia-authz` + `webizen-browser` (`social-web-host` / `chora-2d-worker`) that escalates future airlock restrictions based on observed platform behavior (`qext:ObservedPlatformBehaviorEvent`):

| Tier | Triggering Observed Behaviors | Technical Airlock Rules | Economic / Evidentiary Rules |
| :---: | :--- | :--- | :--- |
| **`B-TIER-0`** | Cooperative peer; honors `PurposeLimitationCharter`, open export, `L2..L4` bounds | Standard `REL-03` pairwise `did:qi` + `Q_Sanct`-blinded exchange | Standard reciprocity; Class A/B zero-fee or fair Class C/D settlement |
| **`B-TIER-1`** | Countdown dark patterns, parasocial hooks, shadow-coaching, tracking beacons | Auto-strip framing to plain-fact `Aether` cards; synthetic/ephemeral tokens; per-request `did:qi` rotation | `CognitiveNudgeTaintedAssent` (voids secondary waivers); `0x42` tariff on agent probes |
| **`B-TIER-2`** | Coercive lock-in, forced data/IP surrender, blocking portability/interop | **Shadow-Mirror first** (`MaintainLocalShadowReplica` in `.q42`/`.hmc`); minimum-survival scrubbed egress + `Anchor92` seal | Seals bitemporal `0x30` `StructuralDuressReservation` in `.qar` (`HUC-17`) |
| **`B-TIER-3`** | Retaliatory de-platforming, freezing, shadow-banning, throttling, price-gouging | **Disposable Servo/Chora micro-VM airlock** (`RetaliationIsolationAirlock`); multi-homed QDNF/co-op mirror fallback | Signed `ForensicHarmRecord` + K-anonymous guild hazard warning (`CollectivePlatformHazardSignal`) |
| **`B-TIER-4`** | Proven unconsented AI training harvest, deepfake cloning, credential replay, exploit probing | **Hard Fail-Closed Quarantine (`Gate 1` / `Class E`)**: revoke all leases, block outbound context, `L1` opaque deny | Freeze `PersonaFicta` license standing (`--verify-graph` chain-of-title breach) + retroactive `70/20/10` + court `.qar` bundle |

- **Hysteresis & Rehabilitation (`qext:RehabilitationProbationRule`):** De-escalation back toward `B-TIER-0` requires sustained `0x40` *Always* zero-violation compliance across `N` epochs + settled recoupment arrears — never a PR announcement!

### 2.5 Consolidated SHACL & N3Logic Contract (Resolving Duplicate `§23.5` / `§23.6`)
Merge source `§23.5` (`line 2043`, superseded subset) into `§23.6` (`lines 1971–2041`):
1. `qapp:MultiPostureApplicationSufficiencyShape`: enforces `supportsPostureP0StandaloneDeterministic = true` (including `--no-ai-agents` baseline gate), `supportsPostureP1OfflineLocalModelsZeroWan = true`, `enforcesPostureP2ExternalPlatformAirlock = true`, and `requiresExternalCloudAiForCoreWorkflow != true`.
2. `qext:BehavioralPlatformAirlockShape`: forbids any Tier `>= 2` platform from unmirrored primary data custody or raw vault/social-graph egress.
3. `qcollab:FairCollaborationCharterShape`: requires `attestationEscrowThreshold >= 1` and `preservesMoralRightsAttribution = true`.
4. Executable N3 rule escalating `RetaliatoryServiceThrottle | CoerciveAdhesionLockIn | UnconsentedTrainingHarvest` → `B-TIER-3`, local shadow-mirror first, synthetic minimum airlock, `Anchor92` seal, and `.qar` protest/harm record.
