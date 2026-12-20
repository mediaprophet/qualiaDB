# Qualia Embedded Credential PDF Standard (`QEC-PDF`)

- **Spec ID:** `WCTS-0022`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `wellfair@master`
  - **Implemented:** C2PA vocabulary & `C2paVerificationStatus` honesty ladder (`crates/qualia-core-db/src/sparql_library/sparql_mm.rs`); CNSA 2.0 `QECP` (`Ed25519 + ML-DSA-87`) & `COSE-PQ` signing primitives (`crates/qualia-core-db/src/crypto/network/{qecp.rs,cose/}`); post-quantum transparent ZK predicates and hash-based selective disclosure (`crates/qualia-core-db/src/crypto/{zk_pq/,pq_sd/}`); native credential verification (`crates/qualia-core-db/src/crypto/verifiable_credential.rs`); W3C VC runtime (`crates/qualia-core-db/src/identity/credentials/mod.rs`); WellFair clinical/welfare/authority/disclosure modules (`wellfair` / `wellfair-core`).
  - **Proposed:** Full JUMBF-in-PDF `QEC-PDF` C2PA manifest writer/extractor with COSE/X.509 claim-signature crypto verification, `qualia:content_binding` PDF text normalizer, and Aether native UI verification badges.
- **Canonical Namespaces:** `https://ns.civics.au/webizen/fiduciary#` (`webizen:`), `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/relations#` (`qrel:`), `https://ns.civics.au/qualiadb/formats#` (`qfmt:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

> **Acronym Disambiguation Notice (v1.0.0 — Critical Collision Resolved):** Earlier draft v0.1 abbreviated this specification as `QECP`. That acronym collided with **`QECP`** (*Qualia Enveloped Cryptographic Proof* — the canonical hybrid `Ed25519 + ML-DSA-87` post-quantum proof primitive in `crates/qualia-core-db/src/crypto/network/qecp.rs`, `WCTS-0030`). Effective v1.0.0, this embedded-PDF credential standard is normatively designated **`QEC-PDF`**, while **`QECP`** is reserved exclusively for the cryptographic proof suite.

---

## 1. Purpose

`QEC-PDF` defines how a **signed RDF / CBOR-LD verifiable credential** is embedded inside a **PDF document** via C2PA JUMBF boxes (C2PA Appendix A.4) so that QualiaDB / **WellFair** parsers extract structured, verified credentials directly — eliminating OCR and NLP extraction ambiguity — while remaining 100% backward-compatible with ordinary PDF readers.

Target domains include:
1. Pathology and clinical reports (`ClinicalReportCredential` → `EvidenceType::ClinicianObserved`);
2. Government welfare and social-support determinations (`WelfareDecisionCredential`);
3. Academic transcripts (`TranscriptCredential`); and
4. Financial statements (`BankStatementCredential`).

---

## 2. Relationship to C2PA Content Credentials

`QEC-PDF` extends [C2PA Technical Specification 2.4](https://spec.c2pa.org/) (JUMBF-in-PDF Appendix A.4) rather than inventing a parallel PDF container:

- **Existing C2PA Vocabulary (`sparql_library/sparql_mm.rs`):** Reuses `c2pa::HAS_CREDENTIAL`, `HAS_MANIFEST`, `HAS_SIGNATURE`, `C2paVerificationStatus::{Unsupported, ParsedOnly, SignatureVerified, TrustChainEvaluated}`, and its strict honesty ladder (field presence NEVER implies verified status).
- **`QEC-PDF` Extensions Over Base C2PA:**
  1. `qualia:credential` — CBOR-LD W3C Verifiable Credential with **`QECP` (`Ed25519 + ML-DSA-87`)** hybrid proof (`WCTS-0030`).
  2. `qualia:native_credential` — Compact binary Qualia NQuin credential for zero-heap engine ingestion.
  3. `qualia:content_binding` — SHA-256 hash binding the credential to the PDF's normalized visible text (`whitespace-collapse-nfc`).
  4. `qualia:disclosure_profile` — Issuer-supplied tiered disclosure hint (enforced by holder/fiduciary presentation logic).

---

## 3. `QEC-PDF` Assertion Types & Identity Binding

### 3.1 Natural-Person Subject Binding (`did:qi` + EIS — Never `did:q42`)

Under the v1.9 Four-Way Identity Firewall (`WCTS-0001` §4, `WCTS-0003`, `WCTS-0004`):
- Natural-person subjects and issuers MUST be referenced via pairwise/contextual **`did:qi:`** instruments (`qdb:IdentifierInstrument`) bound into the person's **`qdb:EnumeratedIdentityState` (`EIS`)** via `qrel:identifiesViaInstrument` — **never `did:q42:`** (reserved strictly for non-person entities/Chronicles) and **never `owl:sameAs` a living person**.
- Document/report artifacts themselves MAY carry a `did:q42:<multihash>` content anchor.

### 3.2 `qualia:credential` (W3C Verifiable Credential Parcel)

- **Assertion label:** `qualia:credential`
- **Encoding:** Deterministic CBOR-LD (`WCTS-0013`) using canonical `https://ns.civics.au/*` contexts (replacing retired `https://qualia.ai/contexts/wellfair/v1`):
  - `@context`: `["https://www.w3.org/ns/credentials/v2", "https://ns.civics.au/webizen/fiduciary#", "https://ns.civics.au/qualiadb/core#"]`
  - `id`: credential URI (e.g., `urn:wellfair:clinical_report:<uuid>`)
  - `type`: `["VerifiableCredential", "<DomainCredentialType>"]`
  - `issuer`: issuer `did:qi:` (verified against `authority_attestation`)
  - `credentialSubject`: pairwise subject `did:qi:` + structured clinical/welfare/academic/financial claims
  - `proof`: **`QECP-87` (`Ed25519 + ML-DSA-87`)** hybrid Data Integrity / PQ-COSE proof (`WCTS-0030`; legacy `ML-DSA-65` or `Ed25519` proofs accepted read-only for historical records and clearly labeled as non-CNSA-2.0).

### 3.3 `qualia:native_credential` (Compact Native Parcel)

- **Assertion label:** `qualia:native_credential`
- Compact binary parcel (`crypto/verifiable_credential.rs`): 28-byte header + $N \times 48$-byte NQuin claims + signature envelope (upgrading from Ed25519-only to `QECP-87` for new CNSA 2.0 issuances).

### 3.4 `qualia:content_binding` (Visible Text Hash Binding)

CBOR map with `text_hash` (32 B SHA-256), `text_hash_algorithm` (`"sha-256"`), `text_normalization` (`"whitespace-collapse-nfc"`), and `credential_id`. A broken text hash MUST flag the PDF as modified after credential embedding.

### 3.5 `qualia:disclosure_profile` (Tiered Disclosure Hint)

CBOR map declaring suggested recipient profiles (`self`, `clinician`, `social_worker`, `government`) with `fields`, `redactions`, and `epistemic` level (`clinician_observed`, `self_reported`, `summary_only`). Enforcement resides exclusively with the holder's local `webizen:InformaticsFiduciary` vault (`WCTS-0007`).

---

## 4. PDF Embedding (C2PA Appendix A.4)

1. Embed the C2PA Manifest Store as a JUMBF (`jumd`/`jumb`) PDF content stream referenced from the PDF `/AF` array with `/AFRelationship /C2PA`.
2. Include standard C2PA provenance assertions, `qualia:credential` (and/or `qualia:native_credential`), `qualia:content_binding`, optional `qualia:disclosure_profile`, C2PA claim, and COSE claim signature.
3. Non-C2PA PDF readers render the document normally; C2PA-only readers validate the manifest and ignore unknown `qualia:*` assertions; `QEC-PDF` readers extract and verify both the C2PA manifest and the independent `QECP-87` credential proof.

---

## 5. Tiered Disclosure & Post-Quantum Selective Disclosure (`crypto::pq_sd` & `crypto::zk_pq`)

Holder-controlled tiered disclosure combines:
1. **Fiduciary Presentation Logic:** `wellfair-core` (`build_presentation`), disclosure traceability (`disclosure.rs`), and explicit consent credentials (`WCTS-0007`).
2. **Post-Quantum Selective Disclosure (`crates/qualia-core-db/src/crypto/pq_sd/`):** Merkle-salted hash-based selective disclosure signed with `ML-DSA-87` / `SLH-DSA`, allowing a holder to reveal only the summary claim (e.g., `"medical condition confirmed"`) without exposing raw pathology lab values.
3. **Transparent Post-Quantum ZK Predicates (`crates/qualia-core-db/src/crypto/zk_pq/`):** Proves threshold/range or biometric commitment claims (e.g., age threshold or `BioSeal` match, `WCTS-0006`) without revealing underlying sensitive values or biometric templates, replacing classical pairing/SNARK-only assumptions.

---

## 6. Parser Behavior & Honesty Invariants

A conformant `QEC-PDF` parser MUST:
1. Scan PDF streams for JUMBF (`jumd`) → C2PA Manifest Store → `qualia:credential` / `qualia:native_credential`.
2. Independently verify the credential's `QECP-87` proof, verify `qualia:content_binding` against extracted normalized text, and evaluate C2PA manifest status honestly (`ParsedOnly` vs. `SignatureVerified`).
3. **Never** present NLP-extracted text as a verified credential, **never** promote `ParsedOnly` to `SignatureVerified`, **never** hide a broken content binding, and **never** label self-reported claims as `ClinicianObserved`.

### Required Aether / WellFair UI Status Badges

| Verification State | Badge | Semantics |
| :--- | :--- | :--- |
| `QEC-PDF` verified + content binding intact | Green — `"Signed credential"` | Authoritative structured data verified via `QECP` |
| `QEC-PDF` present, proof unverified or C2PA `ParsedOnly` | Amber — `"Credential present, unverified"` | Treat as unconfirmed claim |
| `QEC-PDF` content binding mismatch | Red — `"Content binding broken"` | Visible PDF text edited after credential issuance |
| No `QEC-PDF` manifest | Grey — `"No embedded credential"` | Unstructured PDF; any extraction must carry NLP honesty label |

---

## 7. Domain Credential Schemas

`QEC-PDF` defines four initial domain schemas (`ClinicalReportCredential`, `WelfareDecisionCredential`, `TranscriptCredential`, `BankStatementCredential`), each carrying a pairwise `did:qi:` `subject`, ISO-8601 dates, structured typed fields, and `issuing_authority` attested via `wellfair-core` `authority_attestation.rs`.

---

## 8. References

- [`WCTS-0001` — `human-centric-nomenclature.md`](human-centric-nomenclature.md)
- [`WCTS-0003` — `did-qi-method.md`](did-qi-method.md)
- [`WCTS-0007` — `wellfair-fiduciary-vault-standard.md`](wellfair-fiduciary-vault-standard.md)
- [`WCTS-0030` — `pqc-cryptographic-suite-standard.md`](pqc-cryptographic-suite-standard.md)
- C2PA Technical Specification 2.4 (<https://spec.c2pa.org/>), ISO 19566-5 (JUMBF), W3C VC Data Model.
- Code anchors: `crates/qualia-core-db/src/sparql_library/sparql_mm.rs`, `crates/qualia-core-db/src/crypto/{verifiable_credential.rs,pq_sd/,zk_pq/,network/qecp.rs}`, `crates/qualia-core-db/src/identity/credentials/mod.rs`, `mediaprophet/wellfair` (`wellfair-core`).
