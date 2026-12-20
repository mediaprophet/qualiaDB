# Poet Native Motion & `STAGE-6:ACTUATE` Contract

- **Spec ID:** `WCTS-0054b`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Companion *(Companion to [`unified-authoring-mcp-contract-standard.md`](unified-authoring-mcp-contract-standard.md), `WCTS-0054`)*
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `poet@0.0.41.6`, `Aether`
  - **Implemented:** VibeScript `STAGE-6:ACTUATE` default timeline preset `cohort_envelope_actuate` (`crates/vibe/src/animation/families/timeline.rs`), decoupled legacy fallback `animation::legacy_compat` (`keyframe_blend`), Track B Puppeteer `InstructiveDirectionEnvelope` (`crates/vibe/src/puppeteer/abi.rs`), and UTF-8 byte-span diagnostics (`vibe::diagnose`).
  - **Proposed:** Complete Zero-CSS native **Aether**/**Etalon** GPU surface motion execution across all Poet workbench panes.
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/production#` (`qprod:`), `https://ns.civics.au/vibescript/runtime#` (`vibe:`), `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/webizen/fiduciary#` (`webizen:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

---

## 1. Two Motion Regimes: UI Surface Beats vs. `STAGE-6:ACTUATE` Physical Actuation

Poet separates **human-interface surface beats** from **physical/narrative `STAGE-6:ACTUATE` actuation**:

### 1.1 Named Surface Beats (Aether Native UI Chrome — Serene Defaults)

UI furniture uses exactly three named beats — **no free tweens, no attention-hijacking startle motion**, governed by the observer's local `webizen:InformaticsFiduciary` serene-hospitality profile (`WCTS-0001` §2):

| Beat | Visual Behaviour (Aether / Etalon) | Trigger |
| :--- | :--- | :--- |
| `entrance` | Soft rise + gentle opacity ramp | Surface, lens, dock, or flyout opens |
| `dwell` | Steady focus + quiet cadence | SPARQL query, SHACL/N3 validation, or volume open |
| `exit` | Dissolve along the same depth path | Dismiss, close, or verified `GraphDatabase.volume_commit` |

Under reduced-motion preference, the same named beats collapse to shorter durations or crossfade-only; state MUST NEVER rely on motion alone.

### 1.2 `STAGE-6:ACTUATE` (`cohort_envelope_actuate`) vs. `legacy_compat`

Physical and behavioral motion inside a **Characterized Place (`STEP`)** or **Characterized Form (`STEM-E`)** MUST default to **`cohort_envelope_actuate`** (`vibe::animation::families::timeline::DEFAULT_STAGE6_ACTUATE_PRESET`), driven by compact VibeScript `direction aura|pulse` envelopes (`InstructiveDirectionEnvelope` 64 B) over addressable `CohortDescriptor`s (32 B) evaluated on **Etalon** GPU compute (`WCTS-0050`, `WCTS-0044`). Legacy vertex/spline `keyframe_blend` is decoupled into `vibe::animation::legacy_compat` solely for historical import compatibility and is excluded from default authoring presets.

---

## 2. Gated ≠ Broken & Volume State Semantics

| State | Visual Presentation | Prohibited Behaviour |
| :--- | :--- | :--- |
| `live` | Full contrast; `dwell` permitted | — |
| `local` | Local-only badge | Implying remote or daemon durability |
| `unavailable` | Muted icon + explicit reason | Silent greyed mystery disable |
| `denied` / `fault` | Error highlight on exact `vibe::diagnose` UTF-8 byte `[start, end]` span | Celebratory success motion |
| `committed` | `exit` dissolve strictly after verified `GraphDatabase.volume_commit` | Celebrating WASM `E300` |

Volume dock states (`q42:state` → `qfmt:volumeState`): `closed | open | committed | denied | fault`.

---

## 3. Aspects, Diagnostics & Coordinate Boundaries

- **Aspects:** `Layout`, `Stage`, and `Timeline` are three **aspects** of one surface (`WCTS-0054a`) — never "twins" or "planes".
- **Diagnose Highlighting:** `vibe::diagnose` byte spans (`[start, end]`) highlight the exact offending token (including `N001–N007` nomenclature warnings), never the entire panel.
- **Coordinate & Network Separation:** Spatial coordinate systems live in `WCTS-0054d` (`G-COORD`); below-IP network naming/routing lives in **QDNF** (`WCTS-0055`). Map lenses MUST NOT present a CRS as a network address.
