# Poet Container · Manifold · Link · Surface Aspects Shapes

- **Spec ID:** `WCTS-0054a`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Companion *(Companion to [`unified-authoring-mcp-contract-standard.md`](unified-authoring-mcp-contract-standard.md), `WCTS-0054`)*
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `poet@0.0.41.6`, `Aether`
  - **Implemented:** `crates/qualia-core-db/shapes/poet-surface.shacl.ttl`, `core-ontologies/v19-{nomenclature-lexicon,shacl-shapes,bridge}.n3`, and live VibeScript host invokes (`poet_host/invoke/ids/mod.rs`, 1,262 IDs).
  - **Proposed:** Complete native **Aether**/**Etalon** lens rendering across all `Container`, `Manifold`, and `Link` aspects.
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/vibescript/runtime#` (`vibe:`), `https://ns.civics.au/qualiadb/formats#` (`qfmt:`); legacy `q42:` (`https://ns.webcivics.net/q42/`) bridged via RDFS/`skos:closeMatch` in `core-ontologies/v19-bridge.n3`.
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

---

## 1. Metamodel & Anti-Dissociative Boundary

`q42:Container`, `q42:Manifold`, `q42:Link`, and their three surface aspects (`q42:Layout`, `q42:Stage`, `q42:Timeline`) are **technical authoring software artifacts** (`OWL-ok`). They MAY host SHACL-first content (a `qdb:InalienableHumanNature` record, a `qdb:CharacterizedForm` [`STEM-E`], or a `qdb:CharacterizedPlace` [`STEP`]) without collapsing that living/biosphere content into `owl:Thing`.

Do **not** overload legal `FormationStage`. `Layout`, `Stage`, and `Timeline` are **aspects** (three readings of one surface) — never "twins", never "planes", and never applied to living organisms.

---

## 2. Classes & Canonical Bridge (`q42:*` → `https://ns.civics.au/*`)

### `q42:Container` *(bridged to `qdb:AuthoringContainer`)*

Content-shaped work surface rendered through Poet's native **Page Lens**, **Map Lens**, **Spatial Lens**, or **Assistive Micro Lens** (`WCTS-0001` §3.2):

| Property | Notes |
| :--- | :--- |
| `q42:containerType` | Surface kind (`doc`, `graph`, `map`, `spatial_lens`, `micro_lens`, `cell_host`, …) |
| `q42:backedBy` | Optional `q42:Volume` (`.q42` v4, `WCTS-0054f`) or `.hmc` `QBDL` v1 Chronicle (`WCTS-0020`) |
| `q42:hasPosition` | Optional `q42:Position` (`WCTS-0054d`); VibeScript cells may carry spatiotemporal position |
| `q42:layout` / `q42:stage` / `q42:timeline` | 1:1 surface aspects |
| `q42:openedVia` | Live `vibe:InvokeId` from `poet_host/invoke/ids/mod.rs` (1,262 IDs) |

### `q42:Manifold`

Nests containers and other manifolds with an optional shared `q42:CoordinateSystem` (`q42:nests`, `q42:coordinateSystem`).

### `q42:Link`

Typed semantic relation (`q42:linkFrom`, `q42:linkTo`, `q42:linkType`) between containers, manifolds, or named graph nodes — never a visual-only wire.

---

## 3. Aspects, `STAGE-6:ACTUATE` & Volume Backing

| Aspect | Role | Native Motion / Actuation Binding (`WCTS-0054b`) |
| :--- | :--- | :--- |
| `q42:Layout` | 2D / Page Lens structure | Calm layout transitions (Aether native) |
| `q42:Stage` | Spatial depth / Etalon `SPP` camera | Entrance beat (soft rise); Etalon `SpatialLens` |
| `q42:Timeline` | Diachronic `CTH` **Weave** & `STAGE-6:ACTUATE` | Dwell/exit beats + `cohort_envelope_actuate` (`WCTS-0050`) |

- **Volume Backing:** When a Container sits on a `.q42` v4 Volume (`WCTS-0054f`), `q42:state` tracks `closed | open | committed | denied | fault`. Commit beats fire strictly after a verified `GraphDatabase.volume_commit`; WASM `E300` transitions to `fault` or `denied`, never `committed`.
- **Language Cells:** VibeScript cells inside a Container MAY carry `q42:hasPosition` and `q42:viewpointRealm` with full UTF-8 labels.
- **Unbound Controls:** Controls whose `vibe:InvokeId` is unavailable on the current host profile MUST appear explicitly gated, never broken.
