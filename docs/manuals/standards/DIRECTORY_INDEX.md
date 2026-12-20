---
created: 2026-06-30
updated: 2026-12-20
update_scope: Comprehensive (WCTS 1.0 / 0.0.41.6)
---

# Web Civics Technical Specifications (`docs/manuals/standards/`) Index

## Overview
Canonical ground-truth index of the **Web Civics Technical Specifications (`WCTS`)** suite for the QualiaDB, Etalon, Anvil, Aether, Chora, Synth, Poet, WellFair, `qap-compiler`, `license`, and `vibe-script` ecosystem on branch `0.0.41.6`.

Start with [WCTS-REGISTRY.md](WCTS-REGISTRY.md) for governance rules, maturity states (`Working Draft` / `Candidate Specification` / `Normative Specification`), and `WCTS-0001`..`WCTS-0062` numbering. Working sprint plans live in [docs/plans/standards-working-plans/](../../plans/standards-working-plans/), point-in-time reviews in [docs/reviews/standards-reviews/](../../reviews/standards-reviews/), QDNF implementation evidence in [docs/plans/qdnf-imp/](../../plans/qdnf-imp/), and superseded historical drafts in [docs/archive/](../../archive/ARCHIVE_NOTICE.md).

## Subdirectories
- [qualia-decentralized-network-fabric/](qualia-decentralized-network-fabric/README.md) (`WCTS-0055`) — QDNF 0.2 native below-IP stack (32 specification documents: `QLink`, `QRoute`, `QResolve`, `QSession`, `QSR`, `LIG`).
- [vectors/](vectors/DIRECTORY_INDEX.md) — Machine-readable conformance vectors (`acoustic-plane-v0.1.json`, `lexicon-pack-manifest-example.json`).
- [references/](references/qbdl-streaming-advisor-proposal-2026-11-12.md) — Preserved non-normative external reference proposals.

## Series 0001–0009: Humanitarian Premise, Nomenclature, Lexicon & Identity
- [WCTS-REGISTRY.md](WCTS-REGISTRY.md) — Web Civics Technical Specifications Registry & Governance Policy.
- [human-centric-nomenclature.md](human-centric-nomenclature.md) (`WCTS-0001`, v1.9.0) — Spatiotemporal & epistemic nomenclature, anti-dissociative & non-weaponized maps.
- [v19-machine-native-lexicon-standard.md](v19-machine-native-lexicon-standard.md) (`WCTS-0002`, v1.9.0) — 15 `https://ns.civics.au/*` vocabularies, 12+ SHACL shapes, 11 N3Logic rules, ShEx, 4-way `EIS` firewall.
- [did-qi-method.md](did-qi-method.md) (`WCTS-0003`, v0.2.0) — Pairwise contextual `did:qi` with `QECP` (`Ed25519 + ML-DSA-87`) & `EIS` integration.
- [did-q42-method-draft.md](did-q42-method-draft.md) (`WCTS-0004`, v1.0.0) — `did:q42` canonical entity/Chronicle anchor & 60-bit FNV-1a QRC handle reconciliation.
- [did-webizen-method.md](did-webizen-method.md) (`WCTS-0005`, v0.2.0) — `did:webizen` concept/agent layer & CNSA 2.0 `QECP` alignment.
- [physical-anchor-custody-standard.md](physical-anchor-custody-standard.md) (`WCTS-0006`, v1.0.0) — Physical, biometric (`natural-order-biometrics`), EMF anchor custody & `BioSeal`.
- [wellfair-fiduciary-vault-standard.md](wellfair-fiduciary-vault-standard.md) (`WCTS-0007`, v1.0.0) — `webizen:InformaticsFiduciary`, `HumanBelongingContinuum`, `PurposeLimitationCharter`, Sanctuary health SHACL.

## Series 0010–0029: Binary Containers, Media, Packaging & Knowledge Formats
- [file-formats-overview.md](file-formats-overview.md) (`WCTS-0010`, v2.0.0) — Master binary container family overview, integrity & alignment contracts.
- [file-format-conformance.md](file-format-conformance.md) (`WCTS-0011`, v2.0.0) — Cross-format conformance matrix, executed checks & migration register.
- [q42-format-internal-draft.md](q42-format-internal-draft.md) (`WCTS-0012`, v4.0.0) — `.q42` v3/v4 volume, 48 B `NQuin`, 5-field ECC, `Q42LEX`, `PCAT`, `Q42VOL` v2.
- [yaml-ld-q42-specification.md](yaml-ld-q42-specification.md) (`WCTS-0013`, v2.1.0) — `yaml-ld-q42` v2.1 manifests, 5-field parity, zero `owl:sameAs`, `https://ns.civics.au/*`.
- [10d-container-standard.md](10d-container-standard.md) (`WCTS-0014`, v2.1.0) — `.10d` v2 envelope, 24 B descriptors, Sec 1–24 (`SDFB`), `MAT5`/`MM64`, `MID2` `0x0300–0x0308`.
- [10d-container-format.md](10d-container-format.md) (`WCTS-0014a`, v2.1.0) — `.10d` QuantizedMesh (Section 1) numeric layout & `MSHL` v2 / `CohortDescriptor` cross-ref.
- [10d-typed-field-payloads.md](10d-typed-field-payloads.md) (`WCTS-0014b`, v2.1.0) — `.10d` `MID2` typed field registry (`0x0300–0x0308`, incl. `HOLO`, `SDFB`, `PARTICLE_SET`).
- [10d-skeletal-animation.md](10d-skeletal-animation.md) (`WCTS-0014c`, v2.0.0) — `.10d` `SKL1`, `SKL2` multi-regime biomechanics & `SSM1` PCA basis.
- [10d-opaque-preservation.md](10d-opaque-preservation.md) (`WCTS-0014d`, v2.0.0) — `.10d` unknown-section opaque preservation contract.
- [q42-10d-tensor-standard.md](q42-10d-tensor-standard.md) (`WCTS-0015`, v2.1.0) — `Tensor10D` coordinate basis (`Selector=1, Coordinate=2`), metric laws, σ projection, QUBO.
- [m64-matter-container.md](m64-matter-container.md) (`WCTS-0016`, v2.1.0) — `.m64` v2 container, Modes `0–5` (incl. `BioTissue`), codec 3 BLAKE3 & frozen 64 B `Matter64Record`.
- [e64-compatibility-format.md](e64-compatibility-format.md) (`WCTS-0016a`, v2.1.0) — `.e64` historical compatibility alias for `.m64` v1/v2.
- [m64-georaster-v3.md](m64-georaster-v3.md) (`WCTS-0016b`, v3.0.0) — `.m64` GRM3 v3 192 B georaster profile.
- [emf-container-format.md](emf-container-format.md) (`WCTS-0017`, v4.0.0) — `.emf` (`Q42EMF64` v2/v3/v4 128 B common envelope), Schema 133 coupling & frozen 80 B `EmfWaveState`.
- [emf-v3-extension.md](emf-v3-extension.md) (`WCTS-0017a`, v3.0.0) — `.emf` `Q42EMFX3` v3 compatibility addendum.
- [full-spectrum-field-contract.md](full-spectrum-field-contract.md) (`WCTS-0017b`, v1.9.0) — Arbitrary-Hz Maxwellian spectrum, `WavebandCoverageDescriptor`, `FaunaSensoriumProfile`, `qrel:transducesWaveBetween`.
- [qac-acoustic-container.md](qac-acoustic-container.md) (`WCTS-0018`, v1.1.0) — `.qac` v1 128 B envelope, PCM/STFT/Haptic/Elastic profiles & Schema 200 acoustic coupling.
- [q42-acoustic-plane-draft.md](q42-acoustic-plane-draft.md) (`WCTS-0018a`, v1.0.0) — `Q4AU` v3 (64 B + `SofaHrirEntry`), `HolosonicSonicToken48`, `SceneAudioBusGraph`.
- [p64-weight-container-standard.md](p64-weight-container-standard.md) (`WCTS-0019`, v4.0.0) — `.p64` v4 neural weight container, MoE roles, `ETLMDTA`/`ETLIMD1`/`ETLMOE2`.
- [hmc-container-format.md](hmc-container-format.md) (`WCTS-0020`, v2.0.0) — `.hmc` Chronicle sole canonical `QBDL` v1 (`4096 B`), `qhmc:OntologicalIndex`, `Tier-0..4`, `M0–M3`, ZIP deprecated.
- [qap-qar-container-standard.md](qap-qar-container-standard.md) (`WCTS-0021`, v1.0.0) — `.qap` (`QAP\0` v1) app package, Sanctuary Staging Quarantine & `.qar` (`QAR\0` v1) cold archive.
- [qualia-embedded-credential-pdf-standard.md](qualia-embedded-credential-pdf-standard.md) (`WCTS-0022`, v1.0.0) — `QEC-PDF` embedded PDF credentials (`QECP-87`, `did:qi`).
- [qualia-vault-manifest.md](qualia-vault-manifest.md) (`WCTS-0023`, v1.0.0) — Personal vault manifest aligned to Aether/Webizen native, `did:qi`, `yaml-ld-q42` v2.1, `.qap`/`.qar`.
- [q42-symbolic-algebra-encoding.md](q42-symbolic-algebra-encoding.md) (`WCTS-0024`, v1.0.0) — Symbolic algebra `NQuin` encoding (`Exp`/`Ln`/`Sin`/`Cos`/`Tan`), `https://ns.civics.au/*`, `zk_pq`.
- [q42-network-modality-draft.md](q42-network-modality-draft.md) (`WCTS-0025`, v0.2.0) — Network-modality `.q42` profile with 5-field parity.
- [qnf-network-container-draft.md](qnf-network-container-draft.md) (`WCTS-0026`, v0.2.0) — `.qnf` network container candidate with CNSA 2.0 `Qecp87` COSE.

## Series 0030–0039: Post-Quantum Cryptography, Licensing, Semantic Instruments & Production
- [pqc-cryptographic-suite-standard.md](pqc-cryptographic-suite-standard.md) (`WCTS-0030`, v1.0.0) — Full FIPS 203/204/205, X-Wing, CNSA 2.0, `QECP`, PQ-HPKE, COSE-PQ, FN-DSA/HQC/LMS, Threshold, PQ-SD, STARK ZK.
- [pc-paydown-licensing-standard.md](pc-paydown-licensing-standard.md) (`WCTS-0031`, v1.0.0) — `PC-PAYDOWN-1.0` Two-Pathway Gate, `hro:` ODRL rights ontology, `CommonsObligation`, credit allocations.
- [semantic-instrument-unification-standard.md](semantic-instrument-unification-standard.md) (`WCTS-0032`, v1.0.0) — `qinst:SemanticInstrument rdfs:subClassOf si:SemanticInstrument`, v1.0.0 manifest, guardianship & currencies.
- [qprod-production-maturity-pipeline-standard.md](qprod-production-maturity-pipeline-standard.md) (`WCTS-0033`, v1.0.0) — 9-stage `qprod:*` workflow, `M0–M3` maturity claims, Synth 1,186-morphism / validator / Story Bible.
- [geometry-asset-ontology.md](geometry-asset-ontology.md) (`WCTS-0034`, v1.0.0) — Characterized Form (`STEM-E`) vs Engineered Twin `.10d` v2 ontology & SHACL bridge.

## Series 0040–0049: Hardware, GPU Shaders, Sensing, Inference & Rendering
- [anvil-hardware-capability-standard.md](anvil-hardware-capability-standard.md) (`WCTS-0040`, v1.0.0) — `NodeProfile64` (`NP64`), `AnvilOpcode`, `H0–H6` tiers, `display-rig.q42.yaml`, `FrameSyncPacket`.
- [etalon-wgsl-wesl-shader-standard.md](etalon-wgsl-wesl-shader-standard.md) (`WCTS-0041`, v1.0.0) — WESL linker, Prism, `SemanticCapsule`, 17 domain triads, `etalon-nquin`, broadcast QC.
- [etalon-multi-sensor-capture-standard.md](etalon-multi-sensor-capture-standard.md) (`WCTS-0042`, v1.0.0) — `#![no_std]` `etalon-sense-core` 4 KB HMC capture, `WavebandCoverageDescriptor`, sensing bridge.
- [etalon-governed-inference-standard.md](etalon-governed-inference-standard.md) (`WCTS-0043`, v1.0.0) — Etalon inference session contract, `etalon-model-io` byte leases, operator delta codecs.
- [webizen-renderer-sdk-spec.md](webizen-renderer-sdk-spec.md) (`WCTS-0044`, v1.0.0) — Etalon/Prism/WESL/WP-SOTA native renderer SDK & `SpatialLens` projection.

## Series 0050–0069: Scripting, UI, Engine Boundaries, Authoring, Networking & Interop
- [vibescript-core.md](vibescript-core.md) (`WCTS-0050`, v0.1.2) — VibeScript core EBNF (incl. Puppeteer `direction`/`cohort`/`wind_field`), frozen ABI, `STAGE-6:ACTUATE`, `N001–N007`.
- [vibescript-abi-and-v02-contract-standard.md](vibescript-abi-and-v02-contract-standard.md) (`WCTS-0051`, v1.0.0) — `#![no_std]` `vibescript-abi` SDK, `vibescript-tooling-descriptor/1`, VibeScript 0.2 REPL/Host contract.
- [aether-native-ui-chora-bridge-standard.md](aether-native-ui-chora-bridge-standard.md) (`WCTS-0052`, v1.0.0) — Aether native GUI, `refract`, Zero-CSS VibeScript GPU UI, `aether-chora-bridge-protocol`.
- [chora-engine-boundary-standard.md](chora-engine-boundary-standard.md) (`WCTS-0053`, v1.0.0) — Chora old-web MPL-2.0 isolation, `chora_*` C-ABI, `EmbedderCertVerifier`, `EmbedderKeystoreProvider`, PQ TLS.
- [unified-authoring-mcp-contract-standard.md](unified-authoring-mcp-contract-standard.md) (`WCTS-0054`, v1.0.0) — `qualia-app-contract`, Poet Lenses/Workbench, `qualia-mcp` Authoring JSON-RPC protocol.
- [poet-container-manifold-link-shapes.md](poet-container-manifold-link-shapes.md) (`WCTS-0054a`, v1.0.0) — Poet surface container/manifold SHACL link shapes (v1.9 bridged).
- [poet-motion-contract.md](poet-motion-contract.md) (`WCTS-0054b`, v1.0.0) — Poet/Aether native motion & `STAGE-6:ACTUATE` contract.
- [poet-ontology-join-contract.md](poet-ontology-join-contract.md) (`WCTS-0054c`, v1.0.0) — Poet ontology join contract (aligned to `core-ontologies/v19-*` & 1,262 IDs).
- [g-coord-coordinate-system-shapes.md](g-coord-coordinate-system-shapes.md) (`WCTS-0054d`, v1.0.0) — Coordinate system shapes bridged to `https://ns.civics.au/*` & Puppeteer spatial envelopes.
- [lexicon-pack-shape-G-LEXICON-0.md](lexicon-pack-shape-G-LEXICON-0.md) (`WCTS-0054e`, v1.0.0) — Lexicon pack shape aligned to `qlex:` & `vibe:`.
- [q42-volume-shape-G-B-001.md](q42-volume-shape-G-B-001.md) (`WCTS-0054f`, v1.0.0) — `.q42` v4 volume shape bridged to `qfmt:` / `QBDL` Chronicle.
- [hcai-agreement-negotiation-protocol.md](hcai-agreement-negotiation-protocol.md) (`WCTS-0056`, v0.2.0) — HCAI-ANP agreement negotiation anchored to `did:qi`, `QECP-87`, `qtool:PurposeLimitationCharter`, `PC-PAYDOWN-1.0`.
- [webizen-protocol-rfc.md](webizen-protocol-rfc.md) (`WCTS-0057`, v1.0.0) — Webizen fiduciary protocol (Aether/VibeScript/QECP/`PC-PAYDOWN-1.0`).
- [qualia-qapp-loopback-protocol.md](qualia-qapp-loopback-protocol.md) (`WCTS-0058`, v1.0.0) — Localhost WebView compatibility binding reconciled with native `.qap` (`QAP\0` v1).
- [qualia-sync-protocol.md](qualia-sync-protocol.md) (`WCTS-0059`, v2.0.0) — Legacy libp2p sync compatibility boundary vs. canonical QDNF `QSession`/`QStream`.
- [AGENT_INTENT_LOGGING_SPEC.md](AGENT_INTENT_LOGGING_SPEC.md) (`WCTS-0060`, v2.0.0) — Agent intent logging aligned to `did:qi`, `QECP-87`, `qtool:*`, `qqualia:*`.
- [MULTI_AGENT_PROTOCOL.md](MULTI_AGENT_PROTOCOL.md) (`WCTS-0060a`, v2.0.0) — Multi-agent supportive coordination protocol (`qtool:SupportiveToolSuitabilityShape`).
- [SEMANTIC_HEADER_SCHEMA.md](SEMANTIC_HEADER_SCHEMA.md) (`WCTS-0060b`, v2.0.0) — Semantic header schema (`https://ns.civics.au/*`, `did:qi`, `QECP-87`, `parcel`).
- [solid-qchk-local-bridge-profile.md](solid-qchk-local-bridge-profile.md) (`WCTS-0061`, v1.0.0) — Solid-Webizen bridge, `QCHK` capability profile & `:4242` native local bridge.
- [sparql-conformance-and-audit-ontology-standard.md](sparql-conformance-and-audit-ontology-standard.md) (`WCTS-0062`, v1.0.0) — QualiaDB SPARQL supported subset, `rust-audit` `audit:` ontology & Open-World/Cooperative module boundaries.

## Portal & Verification
- [index.html](index.html) — Static HTML standards portal (`0.0.41.6`).
- Automated hygiene & index verifier: `python3 scripts/verify_standards_hygiene.py`.

## Changelog
- **2026-12-20**: Completed full `0.0.41.6` WCTS overhaul (Phases 0–3): relocated non-standards & logs to `docs/{plans,reviews,archive}/`, fixed ABI/parity/acronym defects across 50 existing specs, authored 18 new ecosystem specs, added `WCTS-REGISTRY.md` and `scripts/verify_standards_hygiene.py`.
- **2026-11-12**: Completed six format standards and conformance register reflecting full BLAKE3 repairs.
- **2026-06-30**: Initial automated index generation.
