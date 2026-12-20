# QualiaDB SPARQL Conformance Subset, `audit:` Codebase Ontology & Open-World / Cooperative Module Boundary Standard

- **Spec ID:** `WCTS-0062`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Working Draft
- **Code Alignment Baseline:**
  - **Implemented:** `rust-audit/docs/QUALIADB-NOTES.md` (empirically probed SPARQL 1.1 conformance & divergence register against `qualia-cli` / `qualia_core_db` WASM `v0.0.40.15`), `rust-audit/ontology/{codebase.ttl,domains.ttl}` (`audit:` `https://audit.dev/ns#` codebase & 8-domain keyword ontology), `webizen-website/tooling/validate_open_world_schemas.py` (6 JSON Schema Draft 2020-12 Open-World manifests + 16 `webizen:*` bridge event contracts + vocabulary gate), `cooperative-projects/docs/QUALIA_CORE_VS_MODULE_BOUNDARY.md` (zero-SQLite / native `NQuin` boundary across `qualia-cooperative-core`, `qualia-core-db`, `Aether`, `webizen-host`, and `cooperative-projects`).
  - **Proposed:** Full SPARQL 1.1 parser parity in `qualia-core-db` (`;` / `,` predicate-object list sugar, `#` comment lines, reliable `FILTER NOT EXISTS` evaluation, aggregates, property paths, verified `query sparql-star`), documented pure-WASM `WasmQ42Session` lexicon encoding, and full migration of all 9-stage contribution lifecycle + 6 bounded semantic instruments across `cooperative-projects` and `webizen-host`.
- **Canonical Namespaces:** `https://audit.dev/ns#` (`audit:`), `https://webizen.au/schemas/open-world/` (JSON Schema Draft 2020-12), bridged with `https://ns.civics.au/*` (`WCTS-0002`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`

---

## 1. Scope

This working draft consolidates three operational interoperability and verification contracts documented across `rust-audit`, `webizen-website`, and `cooperative-projects`:
1. **QualiaDB SPARQL Supported Subset & Parser Divergence Register:** Empirical behavior verified against `qualia-cli` / `qualia_core_db` so downstream tooling authors write portable, deterministic queries without hitting silent mis-evaluation.
2. **`audit:` (`https://audit.dev/ns#`) Codebase & Domain Classification Ontology:** Standardized graph schema for static multi-language codebase auditing, cross-library gap analysis, and `.q42` ingestion.
3. **Open-World JSON Schema & Cooperative Projects Module Boundary Contracts:** Normative schema validation gates for `webizen.au` open-world scenes and strict zero-SQLite architectural boundaries between QualiaDB core and installable domain modules.

---

## 2. QualiaDB SPARQL Supported Subset & Parser Divergence Register (**Implemented Observed / Parity Proposed**)

Reference probe record: `rust-audit/docs/QUALIADB-NOTES.md` (verified against `v0.0.40.15`).

### 2.1 Confirmed Supported vs. Divergent SPARQL Features

| Feature | Observed Status | Mandatory Workaround / Rule |
| :--- | :--- | :--- |
| Multi-pattern BGP joins (`?s p1 ?o1 . ?s p2 ?o2 .`) | **Supported** (`range-backed hash-join`) | Write **one explicit triple pattern per statement** terminated with `.`. |
| `;` predicate-object list sugar (`?f a T ; p ?o .`) | **Unsupported in SPARQL query parser** (`invalid term token: Punct(';')`) | Do NOT use `;` or `,` in SPARQL queries. *(Note: the Turtle ingest parser DOES accept `;` grouping.)* |
| `#` comment lines in SPARQL queries | **Unsupported** (`Unsupported query form`) | Strip `#` comment lines prior to passing queries to `qualia-cli` / `qualia_core_db`. |
| `MINUS { ... }` set difference | **Supported** (via resident compatibility executor) | **Mandatory negation construct** for gap/coverage queries (e.g., `gaps.sparql`). |
| `FILTER NOT EXISTS { ... }` | **Divergent / Broken** (silently returns `0` results where matches exist, no error) | **PROHIBITED** in production queries until upstream fix is verified; use `MINUS` instead. |
| `OPTIONAL`, `UNION`, `BIND` | Named by range executor | Probe explicitly per consumer query before relying on nested combinations. |
| Aggregates, non-negation `FILTER`, property paths, `sparql-star` | Unprobed / Partially implemented | Treat as **Proposed** until covered by conformance test vectors. |
| Single-file `qualia-cli import` | **Supported** (1 input file per call) | Concatenate multi-file `.ttl` graphs prior to `import` into `.q42`. |
| WASM API (`qualia_core_db.js` + `_bg.wasm`) | `parse_turtle_wasm(ttl)` **Verified**; `parse_n3logic_wasm` & `WasmQ42Session` undocumented/unprobed | Author `.q42` via `qualia-cli import` or documented Rust/WASM APIs; never hand-craft undocumented binary layouts. |

---

## 3. `audit:` Codebase & Domain Classification Ontology (**Implemented**)

Reference ontologies: `rust-audit/ontology/{codebase.ttl,domains.ttl}`.

### 3.1 Core `audit:` Vocabulary (`https://audit.dev/ns#`)

- **Core Classes:** `audit:ScanManifest`, `audit:Directory`, `audit:File` (`rdfs:subClassOf schema:DigitalDocument`), `audit:SourceFile` (`rdfs:subClassOf audit:File, schema:SoftwareSourceCode`), `audit:Function`, `audit:Method` (`rdfs:subClassOf audit:Function`), `audit:Comment`, `audit:Domain`, `audit:Library`, `audit:CanonicalFunction`, `audit:GapReport`, `audit:Gap` (reference function missing in target), `audit:Extra` (target function absent in reference), and `audit:Document`.
- **Scan Status Individuals:** `audit:Pending`, `audit:Processed`, `audit:Stale`, `audit:Failed`.
- **Structural & Code Properties:** `audit:relativePath`, `audit:inDirectory`, `audit:rootName`, `audit:hasFunction`, `audit:belongsTo`, `audit:inScope`, `audit:annotates`, `audit:language` (`rust`, `python`, `wgsl`), `audit:name`, `audit:signature`, `audit:line`, `audit:endLine`, `audit:doc`, `audit:documentedBy`, `audit:docRef`.

### 3.2 Data-Driven Domain Classification (`domains.ttl`)

`domains.ttl` MUST maintain a strict **one-triple-per-line** format (`subject predicate object .`) for `audit-core`'s line-subset parser and defines **8 seed subject-matter domains** (`audit:dom_*` with `audit:label` and `audit:keyword` literals):
1. `audit:dom_physics` (`physics`, `simulate`, `integrator`, `euler`, `rk4`, `rigidbody`, …)
2. `audit:dom_computational_geometry` (`triangulate`, `convex hull`, `delaunay`, `voronoi`, `aabb`, `mesh`, …)
3. `audit:dom_3d` (`vec3`, `mat4`, `quaternion`, `projection`, `frustum`, `shader`, `lighting`, …)
4. `audit:dom_2d` (`vec2`, `sprite`, `rect`, `pixel`, `canvas`, `rasterize`)
5. `audit:dom_graph` (`graph`, `node`, `edge`, `bfs`, `dfs`, `dijkstra`, `topological`, …)
6. `audit:dom_semantics` (`ontology`, `rdf`, `triple`, `sparql`, `iri`, `taxonomy`, `synset`, `wordnet`)
7. `audit:dom_economics` (`price`, `market`, `utility`, `supply`, `demand`, `equilibrium`, `portfolio`, …)
8. `audit:dom_numerics` (`matrix`, `eigen`, `solve`, `linear`, `sparse`, `factorization`, `fft`, …)

---

## 4. Open-World JSON Schema & Bridge Event Contract (**Implemented**)

Reference validator: `webizen-website/tooling/validate_open_world_schemas.py`.

All Open-World manifests hosted under `https://webizen.au/schemas/open-world/` MUST pass `validate_open_world_schemas.py`:
- **Six Mandatory Draft 2020-12 Schemas (`$schema = "https://json-schema.org/draft/2020-12/schema"`):**
  1. `world-tile-index.schema.json`
  2. `geospatial-layer.schema.json`
  3. `world-pack.schema.json`
  4. `life-chapter-role.schema.json`
  5. `vehicle-descriptor.schema.json`
  6. `world-contribution.schema.json`
- **Structural Invariants:** Root `type` MUST be `"object"`, `required` MUST include `"schema"`, `properties.schema` MUST pin a `const` version string, `$id` MUST begin with `"https://webizen.au/schemas/open-world/"`, and BOTH schemas and `bridge-events.md` MUST pass the case-insensitive prohibited-vocabulary regex gate (zero occurrences of prohibited terminology).
- **16 Mandatory `webizen:*` Bridge Events (`schemas/open-world/bridge-events.md`):**
  `webizen:drive-toggle`, `webizen:hitch-toggle`, `webizen:headlights-toggle`, `webizen:drive-camera-toggle`, `webizen:pedal-input`, `webizen:rig-select`, `webizen:camp-deploy-toggle`, `webizen:waypoint-set`, `webizen:map-toggle`, `webizen:layer-toggle`, `webizen:pack-select`, `webizen:role-select`, `webizen:decision-propose`, `webizen:decision-receipt`, `webizen:scanner-toggle`, `webizen:journal-toggle`.

---

## 5. Cooperative Projects vs. QualiaDB Core Module Boundary (**Implemented Core / Module Rollout Proposed**)

Reference specification: `cooperative-projects/docs/QUALIA_CORE_VS_MODULE_BOUNDARY.md`.

### 5.1 Non-Negotiable Core vs. Module Separation Rules

1. **Zero SQLite / Zero CRUD Clones:** Reference baselines (`LedgerCraft`, `PlanCraft`, `ProjectsCraft`) illustrate functional requirements ONLY. Nothing in `qualiaDB`, `Aether`, `webizen-host`, or `cooperative-projects` may use `rusqlite`, relational tables, or ad-hoc heap CRUD stores.
2. **QualiaDB Core Owns Substrate & Kernels:**
   - 48-byte `NQuin` / `.q42` volumes / `.q42j` append-only journals, bitemporal one-clock (`vibe::Instant` / `InstantBridge` separating `occurred_at` valid time from `recorded_at` transaction time), zero-heap `#[repr(C)]` integer minor-unit double-entry accounting (`computational_economics/accounting.rs`), `qualia-cooperative-core` (`record`, `projects`, `finance`, `work_item`, `taxonomy`/`Sphere::Selfhood`, `authoring::delegation` `AI_PROXY` depth `<= 4`, `SelfReviewForbidden`, `qapp_package`), and `semantic_instruments`.
3. **Installable Domain Module (`cooperative-projects`) Owns Domain Workflows:**
   - `coop-ledger` (personal/household/cooperative/SME accounting + 9-stage contribution lifecycle), `coop-plan` (calendars, CPM, resource levelling, EVM S-curves, Monte Carlo), `coop-interop` (MSPDI `.xml`, P6 `.xer`, Jira, OFX/CAMT/CSV, SVG Gantt), and `coop-portal-web` / `coop-qapp` (Aether/Refract UI + Zero-JS SSR portals).
4. **9-Stage Contribution Lifecycle & Accounting Firewalls (`CONTRIBUTION-LIFECYCLE.md`):**
   - Preserves 9 distinct graph stages (`RequestAndAgreement` → `ActivityAndResources` → `OutputOrService` → `SubmissionOrClaim` → `AcceptanceDecision` → `Valuation` → `Obligation` → `SettlementAllocation` → `TransitionDecision`).
   - Enforces three immovable invariants: **Activity ≠ Payable Debt**, **Pool Funded ≠ Contributor Paid** (Git push/merge or sponsor pool payment does NOT discharge contributor obligation without verified `SettlementAllocation` receipts), and **Non-Monetary Recognition Never Silences Debt**.
   - Target upgrade binds the **6 bounded Semantic Instruments** (`source-terminology-reconciliation`, `contribution-lifecycle-completeness`, `identifier-stewardship-grant-scope`, `contextual-assertions-review`, `wellfair-fairness-rights-review`, `licence-transition-readiness`) and `refract` zero-heap `InlinePath` (`[u32; 8]`) (**Proposed**).

---

## 6. Conformance Checklist

| Conformance ID | Requirement | Status |
| :--- | :--- | :--- |
| `SPARQ-CONF-01` | Portable QualiaDB SPARQL queries emit explicit `.`-terminated triple patterns, strip `#` comments, and use `MINUS` (never `FILTER NOT EXISTS`). | Implemented (Parser parity Proposed) |
| `SPARQ-CONF-02` | `audit:` graphs conform to `codebase.ttl` and one-triple-per-line `domains.ttl` (8 seed domains). | Implemented |
| `SPARQ-CONF-03` | All 6 Open-World Draft 2020-12 JSON Schemas and 16 `webizen:*` bridge events pass `validate_open_world_schemas.py` with zero prohibited vocabulary. | Implemented |
| `SPARQ-CONF-04` | Cooperative modules enforce zero SQLite/CRUD, `NQuin`/`.q42j` native persistence, `SelfReviewForbidden`, and the 9-stage `Pool Funded != Contributor Paid` lifecycle. | Core Implemented / Full Module Rollout Proposed |
