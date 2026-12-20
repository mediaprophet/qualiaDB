# QualiaDB Spatiotemporal & Epistemic Nomenclature Specification (v1.9)

- **Spec ID:** `WCTS-0001`
- **Version:** `1.9.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** `core-ontologies/v19-{nomenclature-lexicon,shacl-shapes,n3logic-rules,bridge}.n3`, `core-ontologies/v19-containers.shex`, `crates/vibe/src/puppeteer/nomenclature.rs` (`N001–N007` diagnostics), `crates/qualia-client-core/src/directory_user_ontology.rs::EnumeratedIdentity`, `crates/qualia-mcp/src/tools/shacl.rs::validate_enumerated_identity_tool`, `crates/qualia-core-db/src/bundle/cbor_ld_manifest.rs` (`characterized_family_manifest` / `parcel_key` aliases).
  - **Proposed:** Complete UI/UX label migration across legacy surfaces and standalone Safety Protocols companion specification (§2.3).
- **Canonical Namespaces:** `https://ns.civics.au/*` (15 v1.9 vocabularies; bridged via RDFS/`skos:closeMatch`/`qrel:*` to legacy `https://ns.webcivics.net/*` and `https://ns.webizen.org/semantic-instrument/` — never `owl:sameAs`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / Finite-Recoupment Permissive Commons (`PC-PAYDOWN-1.0`, free for natural persons).
- **ASCII Wire Boundary:** Does not alter DID method-specific identifiers, CSCP TLV bytes, or IETF RFCXML (those remain ASCII; prose marks such as **☉** never enter wire opcodes, DIDs, or Quins).

---

## 1. Foundational Humanitarian Premise & Layer 0–2 Hierarchy

QualiaDB, Webizen, WellFair, Poet, Synth, `qualia-poiesis`, Etalon, and Anvil invert extractive machine-first specification order. Every linguistic term, relational predicate, and STEM container format is premised upon **human dignity, human agency, guardianship, fiduciary care, love and intergenerational nurture, and the flourishing of the living biosphere** grounded in international human-rights instruments (UDHR, ICCPR, ICESCR, CRC, CRPD, UNDRIP).

### 1.1 Three-Layer Humanitarian Architecture (Layers 0–2)

| Layer | Name | Normative Responsibility | Boundary Rule |
| :--- | :--- | :--- | :--- |
| **Layer 0** | **Humanitarian & Biosphere Reality** | Living natural persons (`qdb:InalienableHumanNature`), families, communities, and real flora/fauna/ecosystems in the physical biosphere. | **Never `owl:Thing`; never `owl:sameAs` a login account, DID, or digital representation.** |
| **Layer 1** | **Human-Centric Relational & Fiduciary Informatics** | **Webizen** (`webizen:InformaticsFiduciary`), `qctx:InfosphereLayer`, `qctx:HumanBelongingContinuum`, `qdb:EnumeratedIdentityState` (`EIS`), `qqualia:*`, `qtool:*`, `qjur:*`, `qrel:*`, `did:qi` instruments, and `PC-PAYDOWN-1.0` fair-terms commons agreements. | Enforces structural non-capture, supportive tool modality, purpose limitation, and human discretion. |
| **Layer 2** | **STEM-Exact Synthesis & Continuum Substrate** | `QCF` ($M^{10} \times E^{10}$), `STEM-E` (**Characterized Form**), `EngineeredTwin`, `STEP` (**Characterized Place**), `CTH` (**Weave**), `SPP` (**Spatial Lens**), `HMC` (**Chronicle**), `.q42`, `.10d`, `.m64`, `.emf`, `.qac`, `.p64`, `.qap`/`.qar`, Etalon, and Anvil. | Serves human truth and communications media; never claims living biology or unearned specialist attestation. |

### 1.2 Five Foundational Invariants

1. **Human Dignity, Fiduciary Duty & Biosphere Flourishing First:** Technology is strictly an instrument serving human dignity, guardianship, and ecological integrity.
2. **Love, Nurture & Anti-Essentialist Belonging:** Human belonging is modeled additively (`qctx:HumanBelongingContinuum`), rejecting blood-quantum fractions and exclusionary racial checkboxes.
3. **Life-Affirming (Eudaemonic) Linguistics & Sober Harm Accountability:** Dystopian, hive-mind, weaponized, and pathogenic metaphors are retired in favor of hospitable popular names and sober forensic accountability (`qdb:ForensicHarmRecord`).
4. **Cross-Cultural, Intergenerational & Multilingual Hospitality:** Everyday terms derive from universal ecological, optical, and artisanal roots (*Form, Place, Weave, Lens, Chronicle, Commons*).
5. **STEM & Epistemic Fidelity Serving Human Truth:** RDFS + SHACL + ShEx + N3Logic and `.q42` nquins guard historical, scientific, and personal truth against hallucination and commercial capture.

---

## 2. Human-Centric (`☉`) vs. Human-Centered (`🎯`) Topology

The semantic distinction between **centered** and **centric** is architectural, not stylistic.

- **Centered (`🎯`)** names a static design methodology (User-Centered Design, Human-Centered AI). The human is a temporary focal point — a target the designer aims at, then leaves while the platform stays at the center.
- **Centric (`☉`)** names the structural topology of the running system. The human is the permanent nucleus from which data, credentials, permissions, and agency radiate. Software agents, relays, ledgers, and DID documents orbit that nucleus and never replace it.

| Dimension | Centered (static methodology) | Centric (systemic topology) |
| :--- | :--- | :--- |
| Role of the human | Temporary focal point of a design process | Permanent nucleus of the running system |
| Typical field | User-Centered Design, Human-Centered AI | **Human-Centric Internet (HCInet)**, QualiaDB, Webizen |
| Prose mark | 🎯 bullseye / ⌖ crosshairs (target) | **☉** nucleus / sun, ⊚ concentric policy rings (core) |
| Failure mode | Ship a product "for users" while keeping a platform as the center | Agents, DNS, chains, or relays treated as the nucleus |

### 2.1 Prose Marks & Wire Restrictions

- **☉** (circled dot / sun) is the default **HCInet** prose mark; **⊚** marks concentric fiduciary policy layers; **✺ / ⟡ / ✹** mark outward radiating human agency.
- Marks MUST NOT appear in DID strings, URI schemes, Quins, or wire opcodes (`did:☉` is forbidden). IETF drafts and ASCII specs write `"human-centric (structural nucleus)"`.
- A natural person is not a DID. **☉** marks the *role* of the principal in the topology, never a join key or `owl:sameAs` merge.
- **HCAI-ANP** (*Human-Centric AI Agreement Negotiation Protocol*, `WCTS-0056`) is a protocol-local acronym and MUST NOT be conflated with Human-Centered AI or used as a DID method name (`did:hcai:` is rejected; native HCInet instrument DID is `did:qi:`, `WCTS-0003`).
- **Civics vs. Civic:** Use **civics** for people-led community work and **civic** for government activity.

### 2.2 Explicit Vocabulary Prohibition Table

Infants, children, elders, and dependent or vulnerable persons are never self-sufficient rulers; they hold inalienable human rights protected through **fiduciary duty, guardianship, human dignity, and human agency** (UDHR, CRC, CRPD).

| Prohibited Term / Pattern | Status | Required Replacement Vocabulary | Automated Diagnostic |
| :--- | :--- | :--- | :--- |
| `[PROHIBITED: "self-sovereign" / "SSI"]` | **STRICTLY PROHIBITED** across all code, comments, commit messages, schemas, and docs | **human-rights, fiduciary, guardianship, human-agency, Enumerated Identity State (`EIS`)** | `vibe` diagnostic `N006` |
| `[PROHIBITED: "sovereign" (identity/data/agent)]` | **STRICTLY PROHIBITED** across all code, comments, commit messages, schemas, and docs | **fiduciary, human-centric, locally stewarded, guardianship-protected, human-agency** | `vibe` diagnostic `N007` |
| `owl:Thing` applied to living persons or organisms | **FORBIDDEN** (SHACL-first fail-closed) | RDFS + SHACL (`qdb:InalienableHumanNature`, `qdb:NaturalPerson`, `qdb:CharacterizedForm`) | `sh:not [ sh:class owl:Thing ]` |
| `owl:sameAs` linking a person to an account/DID/record | **FORBIDDEN** (coercive capture hazard) | Directional `qrel:identifiesViaInstrument`, `qrel:enumeratesFacetOf`, `skos:closeMatch` | `qdb:ForensicHarmRecord` (`coercive-identity-capture`) |

### 2.3 Scope Boundary: Safety Protocols

Operational correspondence defense, institutional escalation, and guardian-held safety keys belong to a dedicated Safety Protocols specification and governance track. Within `WCTS-0001`, forensic harm terms (`qdb:ForensicHarmRecord`: `undeclared-agent-proxy-elicitation`, `provocation-based-token-maxing`, `mandate-purpose-creep`, `ip-correspondence-extraction`, `coercive-identity-capture`) serve as lexical and ontological hooks.

---

## 3. Anti-Dissociative Boundary & Master Nomenclature Matrix

### 3.1 Anti-Dissociative Boundary

Only actual people, flora, fauna, cells, and ecosystems in the physical biosphere are *living*. Computational outputs in QualiaDB are **evidentiary syntheses**, **characterized models**, or **expressive communications media / hypermedia works** — never synthetic living organisms and never replacements for living reality.

- **Retired dissociative / overclaiming terms:** *"Living Form"*, *"Living World"*, *"Living Place"*, *"Enlivening"*, *"Trueform"*, *"3D Asset"*, *"3D Scene"*, and *"Digital Twin"* applied to living organisms.
- **Strict artifact split:** Living organisms, taxa, and natural features are **`Characterized Form` (`STEM-E`)**. **`Engineered Twin`** (or *Techne Twin*) is reserved strictly for human-made `ManufacturedProperty` (buildings, bridges, vessels, tools, vehicles) — never living organisms.

### 3.2 Master Nomenclature Matrix (Popular Names + STEM Acronyms)

| Humanitarian & Experiential Need | Retired / Misleading Term | Popular Name (UI & Prose) | STEM Acronym (Schemas & Agents) | Formal Architectural Term |
| :--- | :--- | :--- | :--- | :--- |
| Characterizing an organism, natural feature, or crafted object | 3D Asset / 3D Model / Prop / Living Form / Trueform / Digital Twin (for life) | **Characterized Form** *(**Engineered Twin** strictly for human-made artifacts)* | **`STEM-E`** *(Spatiotemporal Epistemic Matter-Entity)* | Provenanced Worldline Entity |
| Stewarding & exploring a real or historical place across time | 3D Scene / 3D World / Level / Metaverse / Living Place | **Characterized Place** *(or Place-Synthesis)* | **`STEP`** *(Spatiotemporal Epistemic Place)* | Multi-Temporal Ecological & Civics Domain |
| Sharing unfolding stories, causes, and multiple perspectives | Animation / Cutscene / Scripted Sequence | **Weave** *(or Account Weave)* | **`CTH`** *(Causal-Temporal Hypergraph)* | Diachronic Provenance & Agency Graph |
| Inspecting spatial depth calmly without sensory capture | 3D View / 3D Mode / VR Mode | **Spatial Lens** *(alongside **Page Lens**, **Map Lens**, and **Assistive Micro Lens**)* | **`SPP`** *(Sensory-Physical Projection)* | Observer-Bounded Perceptual Projection |
| Packaging primary archives & syntheses for posterity | 3D Scene File / Game Build / Asset Bundle | **Chronicle** *(or Hypermedia Vessel)* | **`HMC`** *(Hypermedia Container)* | Verifiable Multi-Modal Synthesis Container (`.hmc` `QBDL` v1) |
| Grounding everything in physical law & honest provenance | 3D Engine / Virtual Space / Cyberspace | **Continuum Substrate** *(or Civics Media Commons)* | **`QCF`** *(Qualia Continuum Framework)* | 10D Physical + 10D Epistemological Continuum ($M^{10} \times E^{10}$) |

**VibeScript Automated Nomenclature Diagnostics (`crates/vibe/src/puppeteer/nomenclature.rs`):**
- `N001`: `"3d asset"` → `Characterized Form (STEM-E) or Engineered Twin`
- `N002`: `"3d scene"` → `Characterized Place (STEP)`
- `N003`: `"living form"` → `Characterized Form (STEM-E)`
- `N004`: `"living world"` → `Characterized Place (STEP)`
- `N005`: `"trueform"` → `Characterized Form (STEM-E)`
- `N006` / `N007`: prohibited identity vocabulary → `fiduciary / guardianship / human-agency`

### 3.3 Non-Weaponized Engineering Map

Militarized and pathogenic software jargon is retired in new specifications, UI copy, and APIs while preserving zero wire breakage via `#[serde(alias = ...)]` and `#[deprecated]` type aliases on existing serialized codecs:

| Retired Term | Canonical Non-Weaponized Term | Wire-Compatibility Policy |
| :--- | :--- | :--- |
| `payload` | **`parcel`** / **`instruction_bundle`** | Canonical `parcel_key` with `#[serde(alias = "payload_key")]` on legacy CBOR/JSON codecs (`cbor_ld_manifest.rs`). |
| `kill-switch` | **`safeguard_halt`** | Canonical in runtime policies, deontic interrupts, and safety documentation. |
| `blast radius` | **`impact_horizon`** | Canonical across QDNF (`ImpactHorizonMapShape`) and incident review graphs. |
| `zombie process` | **`orphaned_process`** | Canonical in Anvil / daemon / worker lifecycle telemetry. |
| `viral` / `contagion` | **`circulation`** / **`propagation`** | Canonical in social, P2P, and narrative distribution prose. |

---

## 4. Four-Way Identity Firewall (`EIS` = `EnumeratedIdentityState`)

The bare word *"identity"* MUST NOT be used as an unenumerated catch-all. Upstream references decompose strictly into four non-interchangeable classes under `https://ns.civics.au/qualiadb/core#` (`qdb:`):

1. **`qdb:InalienableHumanNature`** — The living personhood, conscience, bodily integrity, biography, and human dignity of a natural person (UDHR Arts. 1, 6, 12, 18; ICCPR Arts. 16–18). Never `owl:Thing`, never owned by a commercial platform, never linked via `owl:sameAs`.
2. **`qdb:CohortSamenessAttribute`** — Time-bounded qualitative sameness, role, or affiliation shared with peers during $\Delta t$ (`qrel:sharesCohortAttribute`). Ending an affiliation closes $\Delta t$ without altering personhood.
3. **`qdb:EnumeratedIdentityState` (`EIS`)** — The sole valid technical state definition of identity in QualiaDB (retiring the legacy phrase *"Entity Identity System"*):
   $$\text{EIS}(a, C, \Delta t) = \langle \{id_1, \dots, id_k\}_{\text{crypto}}, \{D_1, \dots, D_m\}_{\text{entity}}, J_{\text{fiduciary}} \rangle$$
   Normative SHACL invariants (`qdb:EnumeratedIdentityStateShape`):
   - At least two ($\ge 2$) cryptographic `qdb:IdentifierInstrument` references;
   - At least one ($\ge 1$) entity-centric dataset;
   - Local stewardship by a `webizen:InformaticsFiduciary`;
   - Zero `commercialPlatformOwner` assertions.
4. **`qdb:IdentifierInstrument`** — A revocable technical handle, keypair, credential, or `did:qi` controller instrument linked solely via asymmetric, non-transitive **`qrel:identifiesViaInstrument`**.

### 4.1 Computationally Sympathetic Relational Predicates (`qrel:*`)

| Predicate | Structural Character | Boundary Protected |
| :--- | :--- | :--- |
| `qrel:attestsInalienableNature` | Non-alienable human-rights boundary | Anchors dignity/conscience to a natural person; blocks commercial title claims. |
| `qrel:enumeratesFacetOf` | Asymmetric proper-subset projection | Binds an `EIS` to a fiduciary context without claiming to exhaust the whole person. |
| `qrel:identifiesViaInstrument` | Asymmetric, non-transitive, revocable ($\Delta t$) | Connects a key/DID/credential instrument without granting issuer ownership. |
| `qrel:sharesCohortAttribute` | Time-bounded qualitative trait ($\Delta t$) | Expresses shared roles/affiliations separate from personal nature. |
| `qrel:contextualSenseInLayer` | Context-indexed semiotic binding | Resolves words/terms within exact spatiotemporal, linguistic, or legal `qctx:*` layers. |
| `qrel:conflationHazardWith` | Symmetric negative semantic firewall | Prevents reasoners and LLMs from merging distinct concepts sharing an overloaded word. |
| `qrel:transducesWaveBetween` | Physical wave-domain coupling | Couples Maxwellian `.emf` and mechanical `.qac` waves across physical transducers. |

---

## 5. Universal Human Belonging (`qctx:HumanBelongingContinuum`) & Infosphere Layers

QualiaDB models human belonging across **five additive, non-exclusive facets** (`qctx:HumanBelongingContinuum`), honoring universal shared humanity, parental love, poly-ancestral families, and First Nations custodial stewardship without racial essentialism or blood-quantum fractions:

1. **`qctx:AncestralBioregionalLineage`** — Deep bioregional genetic and epigenetic ancestry across Earth's landscapes, independent of modern border entitlements or historical displacement.
2. **`qctx:CustodialKnowledgeStewardship`** — Intergenerational place-rooted custodial responsibility, oral history, law, and ecological care (UNDRIP alongside UDHR), distinct from racial caste.
3. **`qctx:NatalAndLivedBelonging`** — Birthplace, childhood home, and lifelong local civics standing (UDHR Art. 15).
4. **`qctx:KinshipOfLoveAndNurture`** — Parental love, adoption, blended families, and caregiving households transmitting undivided cultural and biological heritage across origins (UDHR Art. 16).
5. **`qctx:DevelopmentalNurtureWeave`** — Lifelong personal formation through love, nurture, epigenetic expression, and agency, anchored in `qdb:InalienableHumanNature` and stewarded locally inside **Webizen** / **WellFair** fiduciary vaults.

Contextual meaning layers (`qctx:InfosphereLayer`) stratify utterances (`qctx:UtteranceContextFrame`), diachronic lexical shifts (`qctx:LexicalFossilization`), legislative/judicial jurisprudence (`qjur:JurisdictionalLayer`), and place-rooted ethnobotanical/craft praxis (`poiesis:HolisticPraxisConcept`).

---

## 6. Relational Human Qualia (`qqualia:*`) & Supportive Tool Modality (`qtool:*`)

### 6.1 Relational Human Qualia (`qqualia:*`)

`https://ns.civics.au/qualiadb/relational-qualia#` models **contextual indicators and stewarded boundaries** around individual experiential/creative qualia (contemplative focus, craft care, cognitive ease) and interpersonal/social-group qualia (mutual trust, hospitality, shared commemoration, dignity in disagreement) strictly under `webizen:InformaticsFiduciary` custody. Relational qualia records MUST NOT be converted into behavioral-surveillance scores, workplace coercion metrics, or psychographic profiles.

### 6.2 Supportive Instrumentality (`qtool:*`)

Software tools and AI agents are **`qtool:SupportiveInstrument`** artifacts, never moral peers or superiors holding command over natural persons:

1. **Invitation & Proposal Over Imperative Command:** Agents surface inspectable options, uncertainty, and primary citations rather than unappealable decrees.
2. **Preservation of Human Discretion & Dissent:** Multi-party tools preserve minority and dissenting accounts rather than forcing premature algorithmic consensus.
3. **Explicit Agent Disclosure (`qtool:disclosedAgentInvolvement`):** Background AI coaching or drafting in human correspondence MUST be declared explicitly (`prov:actedOnBehalfOf`), prohibiting shadow provocation or "token maxing" extraction.
4. **Purpose Limitation (`qtool:PurposeLimitationCharter`):** Subclass of `odrl:Policy` binding every service or agent strictly to its declared `qtool:mandatedPurposeScope`, protecting authorial copyright and moral rights (UDHR Art. 27(2), ICESCR Art. 15(1)(c), Berne Art. 6bis).

---

## 7. Canonical `https://ns.civics.au/*` Namespaces & Cross-References

All v1.9 normative vocabularies reside under `https://ns.civics.au/*` (defined in full in [`v19-machine-native-lexicon-standard.md`](v19-machine-native-lexicon-standard.md), `WCTS-0002`, and serialized in `core-ontologies/v19-*.n3`):

- `qdb:` `https://ns.civics.au/qualiadb/core#`
- `qrel:` `https://ns.civics.au/qualiadb/relations#`
- `qctx:` `https://ns.civics.au/qualiadb/infosphere-layers#`
- `qjur:` `https://ns.civics.au/qualiadb/jurisprudence#`
- `qqualia:` `https://ns.civics.au/qualiadb/relational-qualia#`
- `qtool:` `https://ns.civics.au/qualiadb/tool-modality#`
- `webizen:` `https://ns.civics.au/webizen/fiduciary#`
- `poiesis:` `https://ns.civics.au/qualia-poiesis/biosphere-techne#`
- `qinst:` `https://ns.civics.au/qualiadb/semantic-instruments#` (`rdfs:subClassOf si:SemanticInstrument`)
- `qfmt:` `https://ns.civics.au/qualiadb/formats#`
- `qhmc:` `https://ns.civics.au/qualiadb/hmc-index#`
- `qstream:` `https://ns.civics.au/qualiadb/adaptive-streaming#`
- `qprod:` `https://ns.civics.au/qualiadb/production#`
- `qlex:` `https://ns.civics.au/qualiadb/lexicon#`
- `vibe:` `https://ns.civics.au/vibescript/runtime#`
- `etalon:` `https://ns.civics.au/etalon/compute#`
- `anvil:` `https://ns.civics.au/anvil/hardware#`

### Companion Specifications

- [`WCTS-REGISTRY.md`](WCTS-REGISTRY.md) — Canonical WCTS numbering & governance policy.
- [`v19-machine-native-lexicon-standard.md`](v19-machine-native-lexicon-standard.md) (`WCTS-0002`) — RDFS/SHACL/ShEx/N3Logic machine-native dictionary.
- [`did-qi-method.md`](did-qi-method.md) (`WCTS-0003`) — `did:qi` pairwise instrument DID method with QECP (`Ed25519 + ML-DSA-87`) & EIS integration.
- [`did-q42-method-draft.md`](did-q42-method-draft.md) (`WCTS-0004`) — `did:q42` non-person entity/Chronicle anchor & QRC coordinate reconciliation.
- [`pc-paydown-licensing-standard.md`](pc-paydown-licensing-standard.md) (`WCTS-0031`) — `PC-PAYDOWN-1.0` finite-recoupment commercial licensing.
