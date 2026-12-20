# G-B-001 — `.q42` v4 Volume Shape Specification

- **Spec ID:** `WCTS-0054f`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Companion *(Companion to [`unified-authoring-mcp-contract-standard.md`](unified-authoring-mcp-contract-standard.md), `WCTS-0054`)*
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `poet@0.0.41.6`
  - **Implemented:** Unified `.q42` v4 volume engine (`crates/qualia-core-db/src/q42/volume/`, `WCTS-0012`), live host invokes `GraphDatabase.volume_open` and `GraphDatabase.volume_commit` (`poet_host/invoke/ids/mod.rs`, 1,262 IDs), `QBDL` v1 `.hmc` Chronicle container (`WCTS-0020`), and `core-ontologies/v19-bridge.n3`.
  - **Proposed:** Native Aether volume-dock persistence telemetry across all desktop/mobile vaults (`WCTS-0023`).
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/formats#` (`qfmt:`), `https://ns.civics.au/vibescript/runtime#` (`vibe:`), `https://ns.civics.au/qualiadb/hmc-index#` (`qhmc:`); bridged from legacy `q42:` in `core-ontologies/v19-bridge.n3`.
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

---

## 1. Class: `q42:Volume` *(bridged to `qfmt:VolumeQ42V4`)*

Grounded in `crates/qualia-core-db/src/q42/volume/` (`.q42` v4 unified volumes with embedded `Q42LEX`, `BIDX`, and 5-field NQuin ECC — `WCTS-0012`) and composable inside `.hmc` `QBDL` v1 **Chronicles** (`WCTS-0020`).

| Property | Canonical Bridge (`qfmt:`) | Semantics |
| :--- | :--- | :--- |
| `q42:pathOrHandle` | `qfmt:volumeHandle` | Local vault path or opaque Aether/daemon handle |
| `q42:sanctuary` | `qfmt:sanctuaryMode` | Fail-closed boolean; defaults to sanctuary-safe commit semantics |
| `q42:openedVia` | `vibe:InvokeId` | `GraphDatabase.volume_open` |
| `q42:committedVia` | `vibe:InvokeId` | `GraphDatabase.volume_commit` |
| `q42:state` | `qfmt:volumeState` | `closed` \| `open` \| `committed` \| `denied` \| `fault` |

---

## 2. Authoring Surface & Chronicle Integration

- **Container Backing:** Serves as `q42:backedBy` storage for Poet `Container` and `Manifold` surfaces (`WCTS-0054a`), driving the `Layout` → `Stage` → `Timeline` commit beats (`WCTS-0054b`).
- **Honest Failure Handling:** WASM/sandboxed hosts without native disk commit capability MUST report `E300` (`denied` or `fault`) and NEVER display `committed`.
- **Chronicle Packaging:** When sealed into a `QBDL` v1 `.hmc` Chronicle (`WCTS-0020`), `.q42` v4 volumes are indexed by 4 KB-aligned entries in `qhmc:OntologicalIndex` (`manifest/ontological_index.cborld`) alongside `.10d`/`.m64`/`.emf`/`.qac` sections.
- **No Ad-Hoc Prefixes:** Hosts MUST use registered `GraphDatabase.volume_*` IDs and MUST NOT invent unregistered `qualia.volume.*` aliases.
