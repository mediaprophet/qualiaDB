# `.qualia` Personal Vault Manifest Specification

- **Spec ID:** `WCTS-0023`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA — NOT submitted to W3C, IETF, or OASIS)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `Aether`, `qap-compiler@main`, `wellfair@master`
  - **Implemented:** Unified `.q42` v4 volumes (`crates/qualia-core-db/src/q42/volume/`, `WCTS-0012`); `yaml-ld-q42` v2.1 manifests (`WCTS-0013`); `DirectoryState` vault persistence (`crates/qualia-client-core/src/api.rs`); `did:qi` + `QECP-87` (`did_qi/qecp.rs`, `WCTS-0003`); `qap-compiler` `.qap` (`QAP\0` v1) and `.qar` (`QAR\0` v1) containers (`WCTS-0021`); v1.9 `webizen:InformaticsFiduciary` & `qdb:EnumeratedIdentityState` ontologies (`core-ontologies/v19-*.n3`).
  - **Proposed:** OS file-association `.qualia` vault opener inside the **Aether** native desktop/mobile shell (`webizen-os-shell` / WellFair) and deterministic CBOR-LD compact vault manifest projection verified against `WCTS-0002` SHACL shapes.
- **Canonical Namespaces:** `https://ns.civics.au/webizen/fiduciary#` (`webizen:`), `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/formats#` (`qfmt:`), `https://ns.civics.au/qualiadb/relations#` (`qrel:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

> **Revision Note (v1.0.0):** This revision retires the defunct `qualia-flutter` ("Flutter-first") and Tauri desktop mandates, retracts premature W3C/IETF/OASIS readiness claims, and aligns `.qualia` vault manifests with **Aether native / Webizen Desktop**, **`https://ns.civics.au/*`**, **`did:qi` + 4-way EIS**, **`yaml-ld-q42` v2.1**, and **`.qap` / `.qar`**.

---

## 1. Role & Artifact Separation

A `.qualia` manifest is the portable human-centric **vault entry descriptor** that tells an **Aether** native host (`webizen-os-shell`, WellFair, Poet) how to open a person's locally stewarded `webizen:InformaticsFiduciary` vault without conflating low-level storage artifacts:

| Artifact | Canonical Role | Spec |
| :--- | :--- | :--- |
| **`.qualia`** | Personal/group vault entry manifest (human-facing context, EIS pointers, mounted volumes, profiles) | **This spec (`WCTS-0023`)** |
| **`.q42` (v4)** | Unified 48-byte `NQuin` graph volume with embedded `Q42LEX`, `BIDX`, and 5-field ECC | `WCTS-0012` |
| **`.hmc` (`QBDL` v1)** | Verifiable hypermedia **Chronicle** container (`qhmc:OntologicalIndex`, `Tier-0..4`) | `WCTS-0020` |
| **`.qap` (`QAP\0` v1)** | Signed native application package (`manifest/qap.q42.yaml` + `.vibe` + `.q42`) | `WCTS-0021` |
| **`.qar` (`QAR\0` v1)** | Bitemporal evidentiary cold-storage archive preserving superseded versions | `WCTS-0021` |
| **`.qchk`** | Scoped capability envelope (`WCTS-0061`) | `WCTS-0061` |
| **`yaml-ld-q42` v2.1** | Declarative workspace, layout, and `.qap` authoring manifest | `WCTS-0013` |

---

## 2. Human-Centric & Target Environment Principles

1. **Aether Native First:** Desktop (`packages/native` + Etalon GPU) and mobile (**WellFair**) vaults open `.qualia` manifests through the **Aether** native GUI toolkit (`WCTS-0052`) backed by `qualia-core-db` / `qualia-client-core`. Defunct Flutter and Tauri shells are retired.
2. **Four-Way Identity Firewall (`WCTS-0001`):** The manifest references a **`qdb:EnumeratedIdentityState` (`EIS`)** and pairwise **`did:qi:`** instruments via `qrel:identifiesViaInstrument` — never reducing a living person (`qdb:InalienableHumanNature`) to a `did:q42:` pointer or single key.
3. **Offline-First & Fiduciary Custody:** Opening a vault MUST succeed with zero Internet connectivity, zero remote `@context` fetches, and zero commercial platform dependency.
4. **Sanctuary & Cold-Archive Continuity:** A vault MAY reference active `.q42` v4 volumes, installed `.qap` applications (only after clearing Sanctuary Staging Quarantine, `WCTS-0021`), and bitemporal `.qar` cold archives for pruned historical versions.

---

## 3. Authoring Formats & Projections

1. **Human-Readable Primary Forms:** `yaml-ld-q42` v2.1 (`*.q42.yaml`, `WCTS-0013`) or Turtle/N3 (`*.qualia` in UTF-8, No-ASCII-only restriction) using canonical `https://ns.civics.au/*` prefixes.
2. **Compact Binary Projection:** Deterministic **CBOR-LD** (`0xD9 0x05 0x01`) with Q42 lexicon compaction for mobile/sync exchange and `QECP-87` (`Ed25519 + ML-DSA-87`) integrity sealing (`WCTS-0030`).

---

## 4. Canonical Turtle / N3 Example (`https://ns.civics.au/*`)

```turtle
@prefix webizen: <https://ns.civics.au/webizen/fiduciary#> .
@prefix qdb:     <https://ns.civics.au/qualiadb/core#> .
@prefix qrel:    <https://ns.civics.au/qualiadb/relations#> .
@prefix qfmt:    <https://ns.civics.au/qualiadb/formats#> .
@prefix dcterms: <http://purl.org/dc/terms/> .

<> a webizen:VaultManifest ;
    dcterms:title "Personal Fiduciary Vault"@en ;
    dcterms:description "Offline-first personal vault manifest for Aether desktop and WellFair mobile continuity."@en ;
    webizen:stewardedByFiduciary <urn:webizen:fiduciary:local-primary> ;
    qrel:enumeratesFacetOf <urn:eis:personal-primary> ;
    qrel:identifiesViaInstrument <did:qi:zDgtiZgtgfbh7upfLB47yVTWLdSN4CcoaPHok9sew2BVu> ;
    qfmt:includesVolume <vault/main.q42>, <vault/health.q42> ;
    qfmt:includesColdArchive <archive/history-2026.qar> ;
    qfmt:includesCapabilityEnvelope <profiles/health.qchk> ;
    qfmt:includesWorkspaceManifest <workspace/home.q42.yaml> ;
    webizen:entryPointQap <apps/wellfair.qap> ;
    webizen:preferredHost "aether-native" ;
    webizen:wellfairProfile "personal-fiduciary-vault" .
```

*(Note: Legacy v1 `.q42.lex` / `.q42.bidx` sidecar links are deprecated and omitted for unified `.q42` v4 volumes.)*

---

## 5. Opening Semantics (Normative)

When an Aether native host opens a `.qualia` manifest, it MUST:
1. Parse the manifest (Turtle/N3, `yaml-ld-q42` v2.1, or CBOR-LD) offline without remote HTTP context resolution.
2. Verify the manifest's `QECP-87` signature (when sealed) and validate the referenced `qdb:EnumeratedIdentityState` (`EIS`) against `qdb:EnumeratedIdentityStateShape` (fail closed if `commercialPlatformOwner` is present or `< 2` cryptographic instruments exist).
3. Mount referenced `.q42` v4 volumes (reading embedded `Q42LEX` and `BIDX`) and register any `.qar` cold-archive chain-of-custody anchors.
4. Load scoped `.qchk` capability envelopes (`WCTS-0061`) without widening consent.
5. Verify any referenced `.qap` entry point has cleared Sanctuary Staging Quarantine (`WCTS-0021`) before launching its Aether native RSX / VibeScript surface.

---

## 6. Relationship to `DirectoryState`

`DirectoryState` (`crates/qualia-client-core/src/api.rs`) is host-internal runtime persistence; `.qualia` is the portable vault entry manifest; `manifest/qap.q42.yaml` (`WCTS-0021`) is the application package manifest. Hosts synchronize with `DirectoryState` on open without treating host-private cache paths as portable vault truth.

---

## 7. References

- [`WCTS-0001` — `human-centric-nomenclature.md`](human-centric-nomenclature.md)
- [`WCTS-0003` — `did-qi-method.md`](did-qi-method.md)
- [`WCTS-0007` — `wellfair-fiduciary-vault-standard.md`](wellfair-fiduciary-vault-standard.md)
- [`WCTS-0012` — `q42-format-internal-draft.md`](q42-format-internal-draft.md)
- [`WCTS-0013` — `yaml-ld-q42-specification.md`](yaml-ld-q42-specification.md)
- [`WCTS-0021` — `qap-qar-container-standard.md`](qap-qar-container-standard.md)
- [`WCTS-0052` — `aether-native-ui-chora-bridge-standard.md`](aether-native-ui-chora-bridge-standard.md)
