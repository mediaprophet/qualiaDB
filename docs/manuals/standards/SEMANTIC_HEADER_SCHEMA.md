# Semantic Header Schema (Agent Intent Logging)

- **Spec ID:** `WCTS-0060b`
- **Version:** `2.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Companion *(Companion to `WCTS-0060`)*
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** Canonical v1.9 namespaces (`core-ontologies/v19-*.n3`), `did:qi` + `QECP-87` (`did_qi/qecp.rs`), logic engines (`modalities/logic/*.rs`), and coordination opcodes `0x70–0x72` (`governance/coordination.rs`).
  - **Proposed:** Automated native Semantic Header parser & `.q42` v4 AOT compiler ingesting `agent-intents/raw-logs/` directly.
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/tool-modality#` (`qtool:`), `https://ns.civics.au/qualiadb/relational-qualia#` (`qqualia:`), `https://ns.civics.au/qualiadb/relations#` (`qrel:`), `https://ns.civics.au/etalon/compute#` (`etalon:`). *(Legacy `http://webizen.org/ns/core#` is retired.)*
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

---

## 1. Overview

The **Semantic Header** is a normative N3/Turtle block prepended to every Agent Intent JSONL log (`WCTS-0060`). It binds unstructured session transcripts to 48-byte `.q42` v4 NQuins, declaring the **Six Vectors of Transparency**, **`did:qi` + `QECP-87`** signatures, **`qtool:PurposeLimitationCharter`**, **`qtool:disclosedAgentInvolvement`**, `OP_RESOURCE_DECLARATION` bids, and hardware/logic routing constraints.

---

## 2. The Six Vectors of Transparency (Normative N3 Syntax)

Every Semantic Header MUST declare canonical `https://ns.civics.au/*` prefixes and all six vectors:

```turtle
@prefix qdb:     <https://ns.civics.au/qualiadb/core#> .
@prefix qtool:   <https://ns.civics.au/qualiadb/tool-modality#> .
@prefix qqualia: <https://ns.civics.au/qualiadb/relational-qualia#> .
@prefix qrel:    <https://ns.civics.au/qualiadb/relations#> .
@prefix etalon:  <https://ns.civics.au/etalon/compute#> .
@prefix odrl:    <http://www.w3.org/ns/odrl/2/> .
@prefix prov:    <http://www.w3.org/ns/prov#> .
@prefix xsd:     <http://www.w3.org/2001/XMLSchema#> .
@prefix task:    <urn:uuid:> .

# Vector 1: Who (Supportive Instrument + did:qi + QECP-87 + Purpose Limitation)
<did:qi:zDgtiZgtgfbh7upfLB47yVTWLdSN4CcoaPHok9sew2BVu>
    a qtool:SupportiveInstrument ;
    qtool:disclosedAgentInvolvement "true"^^xsd:boolean ;
    qtool:boundToCharter <urn:charter:code-audit-2026> ;
    qtool:mandatedPurposeScope "bounded-standards-documentation-update" ;
    qdb:signatureSuite <https://ns.civics.au/qualiadb/core#QecpProof87> ;
    qdb:qecpProofDigest "sha384:..." ;
    prov:actedOnBehalfOf <urn:eis:human-steward-primary> ;
    qqualia:nonExtractiveBoundary "true"^^xsd:boolean ;
    qdb:intentStatus qdb:STATUS_COMPLETED .

# Vector 2: When (Temporal Origin)
<did:qi:zDgtiZgtgfbh7upfLB47yVTWLdSN4CcoaPHok9sew2BVu>
    qdb:executedAt "2026-12-20T09:11:00Z"^^xsd:dateTime .

# Vector 3: Why (Task Provenance & Lock Acquisition)
<did:qi:zDgtiZgtgfbh7upfLB47yVTWLdSN4CcoaPHok9sew2BVu>
    qdb:acquiresLock task:123e4567-e89b-12d3-a456-426614174000 .

# Vector 4: What (Action Parcel Digest — non-weaponized canonical term)
<did:qi:zDgtiZgtgfbh7upfLB47yVTWLdSN4CcoaPHok9sew2BVu>
    qdb:actionParcelDigest "sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08" .

# Vector 5: Where (Graph State Dependency)
<did:qi:zDgtiZgtgfbh7upfLB47yVTWLdSN4CcoaPHok9sew2BVu>
    qdb:executesOnGraphState "lamport_root:1A2B3C4D5E" .

# Vector 6: Cost (Resource Expenditure)
<did:qi:zDgtiZgtgfbh7upfLB47yVTWLdSN4CcoaPHok9sew2BVu>
    qdb:burnsTokens "2500"^^xsd:integer .
```

*(Wire compatibility note: Parsers ingesting pre-2.0 logs MAY accept `actionPayload` as a deprecated alias for `qdb:actionParcelDigest`.)*

---

## 3. `OP_RESOURCE_DECLARATION` (Pre-Flight Token & Compute Bid)

```turtle
task:123e4567-e89b-12d3-a456-426614174000 a qdb:ResourceDeclaration, qtool:PurposeLimitationCharter, odrl:Policy ;
    qtool:mandatedPurposeScope "bounded-standards-documentation-update" ;
    qdb:maxTokens "3000"^^xsd:integer ;
    etalon:maxComputeCycles "5000000"^^xsd:integer ;
    qdb:apiCostCap "0.05"^^xsd:decimal .
```

If Vector 6 (`qdb:burnsTokens`) exceeds `1.10 * qdb:maxTokens`, the anti-usury breaker triggers `qdb:STATUS_ABORTED_COST_OVERRUN` and quarantines the parcel into `SuspendedTransactionQueue`.

---

## 4. Logic & Hardware Routing Predicates

- **Etalon GPU / Geometric Algebra:** `etalon:usesPgaKernel`, `etalon:computeProfile` (`WCTS-0040`, `WCTS-0041`)
- **Calculus / Solvers:** `qdb:solveCalculus`, `qdb:chemistryModeling`, `qdb:physicsSimulation`, `qdb:medicalComputing`, `qdb:cryptography`
- **Offline QPU Gate:** Declaring `qdb:quantumOptimize` when no QPU is present fails closed immediately with `HardwareUnavailable`.
- **Advanced Modalities:** `qdb:paraconsistentCheck`, `qdb:spatialRegion`

---

## 5. Disposition Status Codes

Every Semantic Header MUST terminate with one `qdb:intentStatus`:
- `qdb:STATUS_COMPLETED`
- `qdb:STATUS_LOCKED`
- `qdb:STATUS_ABORTED_COST_OVERRUN`
- `qdb:STATUS_ABORTED_TIMEOUT`
- `qdb:STATUS_CONTESTED`
