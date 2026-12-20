# G-COORD — Coordinate System, Realm & Spatial Envelope Shapes

- **Spec ID:** `WCTS-0054d`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Companion *(Companion to [`unified-authoring-mcp-contract-standard.md`](unified-authoring-mcp-contract-standard.md), `WCTS-0054`)*
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `poet@0.0.41.6`
  - **Implemented:** In-process `vibe::catalog::cosmic` (`Cosmic.geodetic_to_ecef`, `Cosmic.geodetic_distance`, `Cosmic.body_profile`, `Cosmic.flrw_distance`, `Cosmic.stardate_to_gregorian`), `GraphDatabase.sparql`, `Render.gpu_set_camera`, `poet_host/invoke/ids/mod.rs` (1,262 IDs), and Track B Puppeteer spatial envelope coordinates (`FluidPressureField` 48 B, `InstructiveDirectionEnvelope` 64 B in `crates/vibe/src/puppeteer/abi.rs`).
  - **Proposed:** Complete native **Aether**/**Etalon** Map Lens & Cosmos Lens multi-scale rendering over `.hmc` `QBDL` v1 `Tier-0..4` streams.
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/vibescript/runtime#` (`vibe:`), `http://www.opengis.net/ont/geosparql#` (`geo:`), `http://www.w3.org/2006/time#` (`time:`); bridged to legacy `q42:` in `core-ontologies/v19-bridge.n3`.
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

---

## 1. Normative Scope & Network Separation

`G-COORD` models coordinate reference systems, realms, and spatiotemporal positions for **Characterized Places (`STEP`)**, Map/Spatial Lenses, and VibeScript cells:
- **Not a Network Address:** Network identity, below-IP adjacency, and routing live strictly in **QDNF** (`WCTS-0055`). A `CoordinateSystem` or `Position` is NEVER an IP address, DNS name, or DNI.
- **Not a Person:** `did:q42:` anchors non-person entities and topological QRC loci (`WCTS-0004`); a coordinate locus is NEVER a natural person (`WCTS-0001`).
- **UTF-8 First:** All authored place names, Indigenous/custodial toponyms, and aliases MUST remain full UTF-8 without ASCII folding; machine tokens (`earth`, `cosmos`, `fictional`, `speculative`, `viewpoint`) are identifiers, not display labels.

---

## 2. Classes & Canonical Bridge (`q42:*` → `https://ns.civics.au/*`)

- **`q42:CoordinateSystem`** *(bridged to `qdb:CoordinateReferenceFrame`)*: Grounds in (1) GeoSPARQL / WGS84 (`geo:`) for Earth, (2) `did:q42:` QRC/anchor coordinates (`WCTS-0004`) and `.10d` `Tensor10D` frames (`WCTS-0015`), and (3) `time:ProperInterval` / Allen interval algebra (`modalities/spatio_temporal.rs`).
- **`q42:Realm`:** `earth` (geospatial/OSM/GIS), `cosmos` (celestial/FLRW via `Cosmic.*`), `fictional` (authored worlds), `speculative` (counterfactual/what-if), `viewpoint` (observer-relative `SpatialLens`).
- **`q42:Position`:** Realm-scoped coordinate (`q42:inRealm`, `q42:inSystem`, optional `q42:time`). Also aligns directly with metric `[x, y, z]` world origins in `FluidPressureField::cell_origin` and `InstructiveDirectionEnvelope::origin_and_radius` (`WCTS-0050` §11.6) for `STAGE-6:ACTUATE`.

---

## 3. VibeScript Surface & Live Host Binds

Positions are represented as typed VibeScript records or `direction` / `wind_field` metric tuples without inventing unregistered `qualia.coord.*` invokes:

| Operation | Live `vibe:InvokeId` (`poet_host/invoke/ids/mod.rs`) | Execution |
| :--- | :--- | :--- |
| Geospatial graph query | `GraphDatabase.sparql` | Local kernel / daemon |
| Earth geodetic transforms | `Cosmic.geodetic_to_ecef`, `Cosmic.geodetic_distance` | In-process (`vibe::catalog::cosmic`) |
| Celestial / cosmological math | `Cosmic.body_profile`, `Cosmic.flrw_distance` | In-process |
| Narrative / epoch time | `Cosmic.stardate_to_gregorian` | In-process |
| Etalon Spatial Lens camera | `Render.gpu_set_camera` | Native Aether/Etalon preview |
| Puppeteer spatial wind/gust | `direction` / `wind_field` (`crates/vibe/src/puppeteer/`) | Frozen 48 B / 64 B Etalon GPU parcels |
