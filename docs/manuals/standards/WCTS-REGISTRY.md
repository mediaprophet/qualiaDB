# Web Civics Technical Specifications (WCTS) Registry & Governance Policy

- **Registry Version:** 1.1.0 (29 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA — no external submissions made)*
- **Ecosystem Code Baseline:** `qualiaDB@0.0.41.7`, `etalon@0.0.41.7`, `anvil@0.0.41.7`, `hypermedia-production@0.0.41.7`, `synth@v0.0.41.35`, `poet@feat/v25-bio-pouw-guilds`, `qap-compiler@main`, `license@main`, `vibe-script@main`, `wellfair@master`, `Aether`, `chora` (MPL-2.0 isolated)
- **License & Moral Rights:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`), aligned with `mediaprophet/license` finite-recoupment commercial licensing (`PC-PAYDOWN-1.0`, free for natural persons).

---

## 1. Governance & Document Standards Rules

1. **Normative Directory Purity:** `docs/manuals/standards/` holds strictly normative specifications, companion profiles, conformance vectors (`vectors/`), and archival reference proposals (`references/`). Sprint plans live in `docs/plans/`, point-in-time reviews in `docs/reviews/`, and superseded legacy drafts in `docs/archive/`.
2. **Mandatory WCTS Header:** Every specification carries a uniform metadata header declaring:
   - `Spec ID` (`WCTS-XXXX`), `Version` (SemVer), `Standards Body` (`Web Civics Standards Track`), `External SDO Liaison` (`None / TBA` unless explicitly submitted), `Maturity Status` (`Working Draft` | `Candidate Specification` | `Normative Specification` | `Deprecated`), `Code Alignment Baseline` (explicitly distinguishing **Implemented** vs. **Proposed** behavior), `Canonical Namespaces`, and `License`.
3. **Humanitarian & Vocabulary Invariants (v1.9):**
   - Canonical namespaces live under `https://ns.civics.au/*` (bridged to legacy `https://ns.webcivics.net/*` and `https://ns.webizen.org/semantic-instrument/` via RDFS / `skos:closeMatch` / directional `qrel:*` — never `owl:sameAs`).
   - Living persons and organisms are modeled via RDFS + SHACL/ShEx/N3Logic — never `owl:Thing`, and never linked via `owl:sameAs` to accounts or platform records.
   - Strictly human-rights, fiduciary, guardianship, and human-agency vocabulary (zero prohibited terminology).
   - Anti-dissociative terminology: **Characterized Form** (`STEM-E`), **Engineered Twin** (human-made artifacts only), **Characterized Place** (`STEP`), **Weave** (`CTH`), **Spatial Lens** (`SPP`), **Chronicle** (`HMC`).
   - Non-weaponized engineering terminology: `parcel` / `instruction_bundle` (with wire-compatibility aliases where legacy codecs serialize `payload_key`), `safeguard_halt`, `impact_horizon`, `orphaned_process`.
4. **MPL-2.0 Engine Boundary:** `chora` (Servo-derived old-web engine) remains strictly MPL-2.0 isolated from QualiaDB/Aether/Webizen Ring B code; integration occurs solely over documented C-ABI / embedder traits and sibling-worker IPC (`aether-chora-bridge-protocol`).

---

## 2. Canonical WCTS Numbering Index

### Series 0001–0009: Humanitarian Premise, Nomenclature, Lexicon & Identity
| Spec ID | Document | Version | Status | Scope |
| :--- | :--- | :--- | :--- | :--- |
| `WCTS-0001` | [human-centric-nomenclature.md](human-centric-nomenclature.md) | 1.9.0 | Normative Specification | Spatiotemporal & epistemic nomenclature, anti-dissociative & non-weaponized maps |
| `WCTS-0002` | [v19-machine-native-lexicon-standard.md](v19-machine-native-lexicon-standard.md) | 1.9.0 | Normative Specification | 15 `ns.civics.au/*` vocabularies, 12 SHACL shapes, 11 N3Logic rules, ShEx, 4-way EIS firewall |
| `WCTS-0003` | [did-qi-method.md](did-qi-method.md) | 0.2.0 | Candidate Specification | Pairwise contextual `did:qi` with QECP (`Ed25519 + ML-DSA-87`) & EIS integration |
| `WCTS-0004` | [did-q42-method-draft.md](did-q42-method-draft.md) | 1.0.0 | Candidate Specification | `did:q42` canonical anchor & 60-bit FNV-1a QRC handle reconciliation |
| `WCTS-0005` | [did-webizen-method.md](did-webizen-method.md) | 0.2.0 | Candidate Specification | `did:webizen` concept/agent layer & CNSA 2.0 QECP alignment |
| `WCTS-0006` | [physical-anchor-custody-standard.md](physical-anchor-custody-standard.md) | 1.0.0 | Candidate Specification | Physical, biometric (`natural-order-biometrics`), EMF anchor custody & `BioSeal` |
| `WCTS-0007` | [wellfair-fiduciary-vault-standard.md](wellfair-fiduciary-vault-standard.md) | 1.0.0 | Candidate Specification | `webizen:InformaticsFiduciary`, `HumanBelongingContinuum`, `PurposeLimitationCharter`, health SHACL |

### Series 0010–0029: Binary Containers, Media, Packaging & Knowledge Formats
| Spec ID | Document | Version | Status | Scope |
| :--- | :--- | :--- | :--- | :--- |
| `WCTS-0010` | [file-formats-overview.md](file-formats-overview.md) | 2.0.0 | Normative Specification | Master binary container family overview, integrity & alignment contracts |
| `WCTS-0011` | [file-format-conformance.md](file-format-conformance.md) | 2.0.0 | Normative Specification | Cross-format conformance matrix, executed checks & migration register |
| `WCTS-0012` | [q42-format-internal-draft.md](q42-format-internal-draft.md) | 4.0.0 | Candidate Specification | `.q42` v3/v4 volume, 48 B `NQuin`, 5-field ECC, `Q42LEX`, `PCAT`, `Q42VOL` v2 |
| `WCTS-0013` | [yaml-ld-q42-specification.md](yaml-ld-q42-specification.md) | 2.1.0 | Normative Specification | `yaml-ld-q42` v2.1 manifests, 5-field parity, zero `owl:sameAs`, `ns.civics.au/*` |
| `WCTS-0014` | [10d-container-standard.md](10d-container-standard.md) | 2.1.0 | Normative Specification | `.10d` v2 envelope, 24 B descriptors, Sec 1–24 (`SDFB`), `MAT5`/`MM64`, `MID2` `0x0300–0x0308` |
| `WCTS-0014a` | [10d-container-format.md](10d-container-format.md) | 2.1.0 | Normative Companion | `.10d` QuantizedMesh (Section 1) numeric layout & `MSHL` v2 / `CohortDescriptor` cross-ref |
| `WCTS-0014b` | [10d-typed-field-payloads.md](10d-typed-field-payloads.md) | 2.1.0 | Normative Companion | `.10d` `MID2` typed field registry (`0x0300–0x0308`, incl. `HOLO`, `SDFB`, `PARTICLE_SET`) |
| `WCTS-0014c` | [10d-skeletal-animation.md](10d-skeletal-animation.md) | 2.0.0 | Normative Companion | `.10d` `SKL1`, `SKL2` multi-regime biomechanics & `SSM1` PCA basis |
| `WCTS-0014d` | [10d-opaque-preservation.md](10d-opaque-preservation.md) | 2.0.0 | Normative Companion | `.10d` unknown-section opaque preservation contract |
| `WCTS-0015` | [q42-10d-tensor-standard.md](q42-10d-tensor-standard.md) | 2.1.0 | Normative Specification | `Tensor10D` coordinate basis (`Selector=1, Coordinate=2`), metric laws, σ projection, QUBO |
| `WCTS-0016` | [m64-matter-container.md](m64-matter-container.md) | 2.1.0 | Normative Specification | `.m64` v2 container, Modes `0–5` (incl. `BioTissue`), codec 3 BLAKE3 & frozen 64 B `Matter64Record` |
| `WCTS-0016a` | [e64-compatibility-format.md](e64-compatibility-format.md) | 2.1.0 | Normative Companion | `.e64` historical compatibility alias for `.m64` v1/v2 |
| `WCTS-0016b` | [m64-georaster-v3.md](m64-georaster-v3.md) | 3.0.0 | Candidate Companion | `.m64` GRM3 v3 192 B georaster profile |
| `WCTS-0017` | [emf-container-format.md](emf-container-format.md) | 4.0.0 | Normative Specification | `.emf` (`Q42EMF64` v2/v3/v4 128 B common envelope), Schema 133 coupling & frozen 80 B `EmfWaveState` |
| `WCTS-0017a` | [emf-v3-extension.md](emf-v3-extension.md) | 3.0.0 | Normative Companion | `.emf` `Q42EMFX3` v3 compatibility addendum |
| `WCTS-0017b` | [full-spectrum-field-contract.md](full-spectrum-field-contract.md) | 1.9.0 | Normative Companion | Arbitrary-Hz Maxwellian spectrum, `WavebandCoverageDescriptor`, `FaunaSensoriumProfile`, `qrel:transducesWaveBetween` |
| `WCTS-0018` | [qac-acoustic-container.md](qac-acoustic-container.md) | 1.1.0 | Normative Specification | `.qac` v1 128 B envelope, PCM/STFT/Haptic/Elastic profiles & Schema 200 acoustic coupling |
| `WCTS-0018a` | [q42-acoustic-plane-draft.md](q42-acoustic-plane-draft.md) | 1.0.0 | Candidate Companion | `Q4AU` v3 (64 B + `SofaHrirEntry`), `HolosonicSonicToken48`, `SceneAudioBusGraph` |
| `WCTS-0019` | [p64-weight-container-standard.md](p64-weight-container-standard.md) | 4.0.0 | Normative Specification | `.p64` v4 neural weight container, MoE roles, `ETLMDTA`/`ETLIMD1`/`ETLMOE2` |
| `WCTS-0020` | [hmc-container-format.md](hmc-container-format.md) | 2.0.0 | Normative Specification | `.hmc` Chronicle sole canonical `QBDL` v1 (`4096 B`), `qhmc:OntologicalIndex`, `Tier-0..4`, `M0–M3`, ZIP deprecated |
| `WCTS-0021` | [qap-qar-container-standard.md](qap-qar-container-standard.md) | 1.0.0 | Normative Specification | `.qap` (`QAP\0` v1) app package, Sanctuary Staging Quarantine & `.qar` (`QAR\0` v1) cold archive |
| `WCTS-0022` | [qualia-embedded-credential-pdf-standard.md](qualia-embedded-credential-pdf-standard.md) | 1.0.0 | Candidate Specification | `QEC-PDF` (renamed from `QECP` to resolve crypto collision) embedded PDF credentials |
| `WCTS-0023` | [qualia-vault-manifest.md](qualia-vault-manifest.md) | 1.0.0 | Candidate Specification | Personal vault manifest aligned to Aether/Webizen native, `did:qi`, `yaml-ld-q42` v2, `.qap`/`.qar` |
| `WCTS-0024` | [q42-symbolic-algebra-encoding.md](q42-symbolic-algebra-encoding.md) | 1.0.0 | Candidate Specification | Symbolic algebra `NQuin` encoding (`Exp`/`Ln`/`Sin`/`Cos`/`Tan`), `ns.civics.au/*`, `zk_pq` |
| `WCTS-0025` | [q42-network-modality-draft.md](q42-network-modality-draft.md) | 0.2.0 | Working Draft | Network-modality `.q42` profile with 5-field parity |
| `WCTS-0026` | [qnf-network-container-draft.md](qnf-network-container-draft.md) | 0.2.0 | Working Draft | `.qnf` network container candidate with CNSA 2.0 `Qecp87` COSE |

### Series 0030–0039: Post-Quantum Cryptography, Licensing, Semantic Instruments & Production
| Spec ID | Document | Version | Status | Scope |
| :--- | :--- | :--- | :--- | :--- |
| `WCTS-0030` | [pqc-cryptographic-suite-standard.md](pqc-cryptographic-suite-standard.md) | 1.0.0 | Normative Specification | Full FIPS 203/204/205, X-Wing, CNSA 2.0, QECP, PQ-HPKE, COSE-PQ, FN-DSA/HQC/LMS, Threshold, PQ-SD, STARK ZK |
| `WCTS-0031` | [pc-paydown-licensing-standard.md](pc-paydown-licensing-standard.md) | 1.0.0 | Normative Specification | `PC-PAYDOWN-1.0` Two-Pathway Gate, `hro:` ODRL rights ontology, `CommonsObligation`, credit allocations |
| `WCTS-0032` | [semantic-instrument-unification-standard.md](semantic-instrument-unification-standard.md) | 1.0.0 | Normative Specification | `qinst:SemanticInstrument rdfs:subClassOf si:SemanticInstrument`, v1.0.0 manifest, guardianship & currencies |
| `WCTS-0033` | [qprod-production-maturity-pipeline-standard.md](qprod-production-maturity-pipeline-standard.md) | 1.0.0 | Normative Specification | 9-stage `qprod:*` workflow, `M0–M3` maturity claims, Synth 1,300-morphism / validator / Story Bible |
| `WCTS-0034` | [geometry-asset-ontology.md](geometry-asset-ontology.md) | 1.0.0 | Normative Specification | Characterized Form (`STEM-E`) vs Engineered Twin `.10d` v2 ontology & SHACL bridge |

### Series 0040–0049: Hardware, GPU Shaders, Sensing, Inference & Rendering
| Spec ID | Document | Version | Status | Scope |
| :--- | :--- | :--- | :--- | :--- |
| `WCTS-0040` | [anvil-hardware-capability-standard.md](anvil-hardware-capability-standard.md) | 1.0.0 | Normative Specification | `NodeProfile64` (`NP64`), `AnvilOpcode`, `H0–H6` tiers, `display-rig.q42.yaml`, `FrameSyncPacket` |
| `WCTS-0041` | [etalon-wgsl-wesl-shader-standard.md](etalon-wgsl-wesl-shader-standard.md) | 1.0.0 | Normative Specification | WESL linker, Prism, `SemanticCapsule`, 17 domain triads, `etalon-nquin`, broadcast QC |
| `WCTS-0042` | [etalon-multi-sensor-capture-standard.md](etalon-multi-sensor-capture-standard.md) | 1.0.0 | Normative Specification | `#![no_std]` `etalon-sense-core` 4 KB HMC capture, `WavebandCoverageDescriptor`, sensing bridge |
| `WCTS-0043` | [etalon-governed-inference-standard.md](etalon-governed-inference-standard.md) | 1.0.0 | Candidate Specification | Etalon inference session contract, `etalon-model-io` byte leases, operator delta codecs |
| `WCTS-0044` | [webizen-renderer-sdk-spec.md](webizen-renderer-sdk-spec.md) | 1.0.0 | Candidate Specification | Etalon/Prism/WESL/WP-SOTA native renderer SDK & `SpatialLens` projection |

### Series 0050–0069: Scripting, UI, Engine Boundaries, Authoring, Networking & Interop
| Spec ID | Document | Version | Status | Scope |
| :--- | :--- | :--- | :--- | :--- |
| `WCTS-0050` | [vibescript-core.md](vibescript-core.md) | 0.1.2 | Normative Specification | VibeScript core EBNF (incl. Puppeteer `direction`/`cohort`/`wind_field`), frozen ABI, `STAGE-6:ACTUATE`, `N001–N007` |
| `WCTS-0051` | [vibescript-abi-and-v02-contract-standard.md](vibescript-abi-and-v02-contract-standard.md) | 1.0.0 | Candidate Specification | `#![no_std]` `vibescript-abi` SDK, `vibescript-tooling-descriptor/1`, VibeScript 0.2 REPL/Host contract |
| `WCTS-0052` | [aether-native-ui-chora-bridge-standard.md](aether-native-ui-chora-bridge-standard.md) | 1.0.0 | Candidate Specification | Aether native GUI, `refract`, Zero-CSS VibeScript GPU UI, `aether-chora-bridge-protocol` |
| `WCTS-0053` | [chora-engine-boundary-standard.md](chora-engine-boundary-standard.md) | 1.0.0 | Normative Specification | Chora old-web MPL-2.0 isolation, `chora_*` C-ABI, `EmbedderCertVerifier`, `EmbedderKeystoreProvider`, PQ TLS |
| `WCTS-0054` | [unified-authoring-mcp-contract-standard.md](unified-authoring-mcp-contract-standard.md) | 1.0.0 | Candidate Specification | `qualia-app-contract`, Poet Lenses/Workbench, `qualia-mcp` Authoring JSON-RPC protocol |
| `WCTS-0054a` | [poet-container-manifold-link-shapes.md](poet-container-manifold-link-shapes.md) | 1.0.0 | Candidate Companion | Poet surface container/manifold SHACL link shapes (v1.9 bridged) |
| `WCTS-0054b` | [poet-motion-contract.md](poet-motion-contract.md) | 1.0.0 | Candidate Companion | Poet/Aether native motion & `STAGE-6:ACTUATE` contract |
| `WCTS-0054c` | [poet-ontology-join-contract.md](poet-ontology-join-contract.md) | 1.0.0 | Candidate Companion | Poet ontology join contract (aligned to `core-ontologies/v19-*` & 1,262 IDs) |
| `WCTS-0054d` | [g-coord-coordinate-system-shapes.md](g-coord-coordinate-system-shapes.md) | 1.0.0 | Candidate Companion | Coordinate system shapes bridged to `ns.civics.au/*` & Puppeteer spatial envelopes |
| `WCTS-0054e` | [lexicon-pack-shape-G-LEXICON-0.md](lexicon-pack-shape-G-LEXICON-0.md) | 1.0.0 | Candidate Companion | Lexicon pack shape aligned to `qlex:` & `vibe:` |
| `WCTS-0054f` | [q42-volume-shape-G-B-001.md](q42-volume-shape-G-B-001.md) | 1.0.0 | Candidate Companion | `.q42` v4 volume shape bridged to `qfmt:` / `QBDL` Chronicle |
| `WCTS-0055` | [qualia-decentralized-network-fabric/README.md](qualia-decentralized-network-fabric/README.md) | 0.2.0 | Candidate Specification | QDNF below-IP fabric (32 spec docs: QLink, QRoute, QResolve, QSession, QSR, LIG) |
| `WCTS-0056` | [hcai-agreement-negotiation-protocol.md](hcai-agreement-negotiation-protocol.md) | 0.2.0 | Candidate Specification | HCAI-ANP agreement negotiation anchored to `did:qi`, `QECP-87`, `qtool:PurposeLimitationCharter`, `PC-PAYDOWN-1.0` |
| `WCTS-0057` | [webizen-protocol-rfc.md](webizen-protocol-rfc.md) | 1.0.0 | Candidate Specification | Webizen fiduciary protocol (Aether/VibeScript/QECP/`PC-PAYDOWN-1.0`; retires JS/Lightning/PoW) |
| `WCTS-0058` | [qualia-qapp-loopback-protocol.md](qualia-qapp-loopback-protocol.md) | 1.0.0 | Candidate Specification | Localhost compatibility binding reconciled with native `.qap` (`QAP\0` v1) & Sanctuary Quarantine |
| `WCTS-0059` | [qualia-sync-protocol.md](qualia-sync-protocol.md) | 2.0.0 | Working Draft | Legacy libp2p sync compatibility boundary vs. canonical QDNF `QSession`/`QStream` |
| `WCTS-0060` | [AGENT_INTENT_LOGGING_SPEC.md](AGENT_INTENT_LOGGING_SPEC.md) | 2.0.0 | Candidate Specification | Agent intent logging aligned to `did:qi`, `QECP-87`, `qtool:*`, `qqualia:*` |
| `WCTS-0060a` | [MULTI_AGENT_PROTOCOL.md](MULTI_AGENT_PROTOCOL.md) | 2.0.0 | Candidate Companion | Multi-agent supportive coordination protocol (`qtool:SupportiveToolSuitabilityShape`) |
| `WCTS-0060b` | [SEMANTIC_HEADER_SCHEMA.md](SEMANTIC_HEADER_SCHEMA.md) | 2.0.0 | Candidate Companion | Semantic header schema (`https://ns.civics.au/*`, `did:qi`, `QECP-87`, `parcel`) |
| `WCTS-0061` | [solid-qchk-local-bridge-profile.md](solid-qchk-local-bridge-profile.md) | 1.0.0 | Working Draft | Solid-Webizen bridge, `QCHK` capability profile & `:4242` native local bridge |
| `WCTS-0062` | [sparql-conformance-and-audit-ontology-standard.md](sparql-conformance-and-audit-ontology-standard.md) | 1.0.0 | Working Draft | QualiaDB SPARQL supported subset, `rust-audit` `audit:` ontology & Open-World/Cooperative module boundaries |
