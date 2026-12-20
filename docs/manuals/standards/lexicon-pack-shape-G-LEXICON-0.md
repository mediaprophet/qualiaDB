# G-LEXICON-0 — Lexicon Pack Shape Specification

- **Spec ID:** `WCTS-0054e`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Companion *(Companion to [`unified-authoring-mcp-contract-standard.md`](unified-authoring-mcp-contract-standard.md), `WCTS-0054`)*
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** `crates/vibe/src/lexicon_pin.rs`, conformance fixture `docs/manuals/standards/vectors/lexicon-pack-manifest-example.json` (verified by `cargo test -p vibe --test sprint_b_fixtures`), `GraphDatabase.lexicon_manifest` (`poet_host/invoke/ids/mod.rs`, 1,262 IDs), and `core-ontologies/v19-{nomenclature-lexicon,shacl-shapes,bridge}.n3`.
  - **Proposed:** Automated multi-locale pack signing with `QECP-87` (`WCTS-0030`) and `.q42` v4 embedded `Q42LEX` verification on remote pack import.
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/lexicon#` (`qlex:`), `https://ns.civics.au/vibescript/runtime#` (`vibe:`), `https://ns.civics.au/qualiadb/infosphere-layers#` (`qctx:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

---

## 1. Class: `vibe:LexiconPack` *(bridged to `qlex:LexiconPack`)*

A `vibe:LexiconPack` is a versioned vocabulary and locale-surface manifest resolved via `.q42` v4 volumes (`Q42LEX`, `WCTS-0012`) or `<stem>.lexicon.json` sidecars (conformance vector: [`vectors/lexicon-pack-manifest-example.json`](vectors/lexicon-pack-manifest-example.json)).

| Property | Required | Semantics |
| :--- | :--- | :--- |
| `packId` | Yes | Stable pack identifier (or `did:webizen:ont:<name>` anchor, `WCTS-0005`) |
| `packSemVer` | Yes | SemVer tag; pinned in VibeScript as `lexicon: "packId@SemVer"` |
| `framing` | Yes | `living-SHACL` \| `artifact-OWL` \| `mixed` |
| `upliftFrom` | No | Source ontology/lexicon IRI + `prov:` provenance (WordNet, BioPortal, GO/OBO, FMA, …) |
| `conceptIds` | Yes | Stable concept identifiers (`https://ns.civics.au/*` or `did:webizen:concept:*`) |
| `aliases` | No | `{ from, to: conceptId, framing }` for deterministic migration & `suggested_fix` |
| `localeSurfaces` | No | Concept → multilingual UTF-8 surface strings (supporting `qctx:UtteranceContextFrame`) |

---

## 2. Framing Rules & Fail-Closed Diagnostics

- **`living-SHACL`:** Senses for natural persons, kinship, Country, living organisms, and biosphere entities — **MUST NEVER** be placed under `owl:Thing` or linked via `owl:sameAs` (`WCTS-0001`).
- **`artifact-OWL`:** Technical tool, container, volume, and catalog senses.
- **`mixed`:** Every `conceptId` carries its own framing; version upgrades MUST NOT `owl:Thing`-wash any `living-SHACL` sense.
- **Diagnose Join (`GraphDatabase.lexicon_manifest`):**
  - Missing or unknown pack → fail closed with **`E300` (Held / Not Yet)** + `suggested_fix`.
  - Removed `living-SHACL` sense across a SemVer bump → fail closed with `E300` + explicit alias migration row; silent reinterpretation as an artifact is forbidden.
