# **QualiaDB & Webizen: Human-Centric Agency, Cryptographic Identifier Braid, Modal Authorisation & Neuro-Symbolic Application Architecture**

**Document Classification:** Pre-Production Master Architecture, Normative Governance & Phased Bootstrap Specification (v3.2 — Symbolic AI Substrate, Local Offline Neuro-Symbolic Continuum, Direct-vs-Agentic Execution & Behavior-Adaptive External Platform Governance)  
**Development Status & Maturity Posture:**  
• Operational / Alpha-Dev Foundations Today: Core 48-byte NQuin graph & tabled SLG-VM substrate (qualiaDB 0.0.40.x-dev), WebCivics/ns ontologies, anvil / etalon compute primitives, headless server stewardship (Mode M1: webizen-host, Solid-CSS-Databox), delegated development/synthesis sub-agents (Mode M2), and browser WebGPU/WASM Profile H0 (Mode M3).  
• Specified for Staged Engineering Bootstrap (Stages B0 \-\> B3): Pure-PQC Zero-ECC cryptographic cutover (pre-Dec 2027 mandate), multi-sensor LWE BioSeal & walletless Q-SPARQL-MM ZKP verification (Mode M4 / M4-W), PhoneticLikenessFrame64 anti-deepfake provenance, Human-Rights SemanticInstrument compilation pipeline (HR01..HR12), principal-bounded refusal rationale lattice (qrationale:\*), and the Five-Stratum Neuro-Symbolic .qap Application Stack (Foundations \-\> Decentralized Social & Permissive Commons \-\> WellFair Sanctuary \-\> Collaborative Project Fairness \-\> Pluralistic Economics) operating seamlessly across Posture P0 (Native Deterministic Symbolic AI Substrate \[.q42 NQuin KR\&R, RDFS, SHACL/ShEx, N3Logic, Modal SLG-VM\] requiring zero probabilistic neural models or autonomous agents), Posture P1 (Offline Local Neuro-Symbolic Execution \[coupling compact local .p64 sub-symbolic neural models on NPU/WGSL to the local Symbolic AI engine with zero network connectivity\]), and Posture P2 (Airlocked Federation & Behavior-Adaptive Governance for Coercive External Cloud/LLM Platforms)—with all five strata fully operable via direct human interaction without requiring delegated autonomous AI agents.  
**Date:** January 1, 2027  
**Author / Steward:** Timothy Charles Holborn (Web Civics)  
**Target Repositories & Stack:**`qualiaDB` (`qualia-vault`, `qualia-authority`, `qualia-authz`, `qualia-license`, `qualia-qdnf`, `qualia-juris`, `qualia-slg-vm`, `.q42` 48-byte `NQuin`), `anvil` (`#![no_std]` hardware capability & attestation root), `etalon` (compute & `.emf`/`.qac` physical verification), `webizen` (`webizen-desktop`, `webizen-mobile`, `webizen-navigator`, `webizen-host`, `Solid-CSS-Databox`), `wellfair` (`Sphere::Selfhood` sanctuary vault), and `mediaprophet/license`  
**License & Human-Rights Notice:** Copyright (c) 2026–2027 Timothy Charles Holborn. Licensed under Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) during active development, transitioning to finite-recoupment commercial licensing ([mediaprophet/license](https://github.com/mediaprophet/license) — free for natural persons; preserving moral and material interests under UDHR Article 27(2) and ICESCR Article 15(1)(c)).

# **PART I — Architectural Posture, Foundational De-Conflation & Formal Graph Semantics**

# **1\. Architectural Scope, Dual-Horizon Development Reality & Five-Way De-Conflation**

## **1.1 Dual-Horizon Development Posture: Active Server, Agent & Web Substrates Today \-\> Staged Human-Presence Surfaces**

The QualiaDB and Webizen workspace currently operates—and must continue to operate reliably—across **remote servers (`webizen-host` VPS nodes), autonomous/semi-autonomous development agents (Google Antigravity IDE coding sub-agents, `Synth-Colab-Ultra` burst workers, CI/CD pipelines), and public web browsers (Profile `H0` WebGPU/WASM)**. Because native local human-presence surfaces (`webizen-desktop` Aether RSX, `webizen-mobile` Android AVF micro-VMs, and multi-sensor hardware integrations) remain under phased development, the authentication architecture must support server, agent, and public-web execution natively as first-class, explicitly typed operational modes today, while allowing human-centric confidence and Sanctuary custody faculties to expand incrementally over time without breaking wire or ABI compatibility.

## **1.2 Five-Way De-Conflation: Endpoint Continuity, Identifiers, Braid Authentication, Modal Authorisation & Enumerated Identity State**

Mainstream ICT and legacy PKI/blockchain platforms commit two foundational architectural errors:

1. **The Pass/Fail Conflation:** They collapse *authentication* and *identity* into a single binary pass/fail check (`authenticated == true/false`).  
2. **Mistaking Endpoint Authentication for the Natural Agent:** What legacy systems call "identity verification" is almost always merely **device, session, or single-key endpoint authentication**—proving that *some* process possesses a secret key or cookie, while proving virtually nothing about whether a living human being (`qdb:NaturalPerson`) is actually present, uncoerced, and acting on their own behalf.

This specification enforces a strict five-part architectural separation:

* **Identifiers (`qauth:Identifier`):** Atomic, cryptographically verifiable locators, silicon roots, physical tokens, blinded ambient-sensor commitments, interaction-cadence receipts, or relational credentials. Each identifier carries a bounded scope, persistence lifecycle, and distinct evidentiary weight for *endpoint continuity* versus *natural-agent presence*.  
* **The Authentication Function (`qauth:evaluate_braid`):** A continuous, deterministic `#![no_std]` fixed-point inference function (`0..=10_000` basis points) that evaluates an array of presented identifiers *and their cross-correlations* within a temporal window to estimate session circumstances (device custody, natural-person presence, intended-principal continuity, or delegated agent/organizational status).  
* **The Authorisation Function (`qauthz:evaluate_modal_policy` — Strictly De-Conflated from Authentication):** Authentication answers *epistemic session truth* ("Who is present, on what silicon, with what confidence `bel_natural_bps`, and surrounded by which ambient actors/environments?"). **Authorisation** is a completely separate downstream normative/logical evaluation (`SLG-VM` \+ `SHACL` \+ `N3Logic` \+ `ODRL 2.2` over 48-byte `NQuin` modality opcodes `0x10..0x44`) determining *what capabilities, graph projections, or compartments are permitted, obliged, prohibited, or invisibly veiled right now*—even when the primary natural person is 100% authentically verified\! For example, an authenticated domestic-violence survivor (`bel_intended_principal_bps >= 9,500`) may author a self-protective authorisation rule stipulating that specific safety-plan, shelter, legal, or support records are cryptographically non-existent/veiled whenever a specified person's device, voice, or craniofacial/ambient signature is detected nearby.  
* **Enumerated Identity (`qauth:EnumeratedIdentityState`):** Defined strictly as *an enumerated state involving the use of multiple cryptography-supported identifiers, and related datasets evaluated on an agent- and entity-centric basis* across isolated `.q42` named graphs (`Sphere::Selfhood` vs. `PermissiveCommons`).  
* **Nomenclature Upgrade — Retiring "Fabric" in Favor of `Identifier Braid` (`qauth:IdentifierBraid`):** Although multi-identifier weaving was conceptualized in Web Civics years prior to Microsoft releasing "Microsoft Fabric", the term *fabric* is retired here to avoid corporate namespace pollution (and to avoid colliding with `Weave [CTH]` in *QualiaDB Spatiotemporal & Epistemic Nomenclature Specification v1.9*). In accordance with Nomenclature Invariant 4 (universal artisanal roots), the multi-identifier structure is designated the **Cryptographic Identifier Braid** (`qauth:IdentifierBraid`), composed of **Identifier Strands** (`qauth:IdentifierStrand`) evaluated across a **Correlation Lattice** (`qauth:CorrelationLattice`).

## **1.3 Prior-Art Lineage, Standards-Extraction Asymmetry & Finite Recoupment Mandate**

The foundational architectures unifying digital media provenance, phonetic articulatory transcripts, and cryptographic digital-asset stewardship trace back through continuous research and working drafts initiated by Timothy Charles Holborn dating from the 2000s, alongside early W3C Verifiable Credentials and decentralized identifier community efforts begun around 2013\. Key aspects of these conceptual paradigms and use cases were subsequently integrated into mainstream commercial frameworks (such as C2PA Content Credentials and enterprise mobile identity wallets) without creator attribution or economic compensation. This historical standards-extraction asymmetry underscores why the finite cost-recovery paydown mechanisms in `mediaprophet/license`, mandatory Class C/D commercial metering, and the inalienable vesting of moral interests under UDHR Art. 27(2) are non-negotiable engineering requirements baked into the core runtime, rather than optional policy overlays.

# **2\. Coexisting Runtime Postures Across Current & Target Substrates (Modes M1–M4 & M4-W)**

Rather than disabling authentication on servers or forcing unfinished human-presence UI onto headless agent builds, every QualiaDB/Webizen process declares and proves one of four explicit runtime postures:

| Runtime Mode | Target Environment | Required Identifier Braid Minimum | Normative Posture & Progressive Growth Path |
| :---- | :---- | :---- | :---- |
| **Mode M1: Server / Host Steward (`Runtime::ServerNode`)** | `webizen-host` VPS, `Solid-CSS-Databox`, `civics.au` namespace/CDN origin, AERMP microgrid node | `ID-02` (Host `did:qi` ML-DSA-65) \+ `ID-27` (`QECP` pinned binary manifest) \+ `ID-26` (Mutual QUIC `ML-KEM-768`) \+ Steward `AgentExecutionVC` | Authenticates transparently as a non-human infrastructure node bound to an accountable human or cooperative steward; never impersonates a live `NaturalPerson`. |
| **Mode M2: Development, CI & Burst Agent (`Runtime::DelegatedAgent`)** | Antigravity IDE local agents, `hmc-devd`, `Synth-Colab-Ultra` workers, automated ontology compilers | `ID-05` (Scoped `AgentExecutionVC` signed by parent developer/org) \+ `ID-27` (Binary hash pin) \+ `ScopedVelocityEnvelope` | Enables unattended agentic compilation and testing today; inherits parent developer zero-fee Class A scope strictly for local/non-commercial dev workspaces, or switches to Class D commercial metering for enterprise fleets. |
| **Mode M3: Public Web & Impaired Client (`Runtime::PublicWebH0`)** | Browser `wasm32` (`H0`), headless Linux CLI, assistive accessibility terminals lacking TPM/sensors | Anonymous read: zero identifiers (static CDN edge). Authenticated personal Class A: `ID-02` \+ `ID-04` (M31 RLN velocity cap) \+ `ID-24`/`ID-25` (accessible HCO/cadence) \+ `ID-13` printable recovery anchor | Operates under `ImpairedFacultyCompensation` (missing hardware maps to epistemic uncertainty, not bot disbelief), upgrading seamlessly as local desktop/mobile companions pair later. |
| **Mode M4: Full Sanctuary Human-Centric Node (`Runtime::SanctuaryLocal`)** | `webizen-desktop` (Wayland/Aether RSX), `webizen-mobile` (Android AVF pKVM micro-VM), paired multi-device LAN/UWB mesh | Multi-strand Braid combining `ID-01..04` \+ `ID-09..12` (`Anvil` silicon) \+ `ID-13..15` (`Anchor128`) \+ `ID-16..25` (ambient & Sanctuary liveness commitments) | Unlocks highest fiduciary assurance (`T3`–`T4`), local `Sphere::Selfhood` custody, guardianship co-signing, and sub-second background presence ratcheting. Recognizes **Mode M4-W (`Runtime::WalletlessTerminalZkp`)** for zero-carried-device `Q-SPARQL-MM` single-purpose verification on `Anvil`\-attested community, clinical, or transit kiosks. |

# **3\. Category-Theoretic Sort Algebra, Sensor Morphisms & Environmental Realms (QualiaAuth)**

## **3.1 Six Disjoint Ontological Sorts in Category QualiaAuth (Zero owl:Thing for Living Beings)**

A fundamental error in legacy authentication and IoT telemetry is treating a natural person's identifier, a smartwatch biometric stream, a smartphone TPM key, a home Wi-Fi router BSSID, a GPS satellite pseudorange, and a shopping-centre or hospital beacon as interchangeable "factors" in a flat list. Mathematically, these entities inhabit **disjoint ontological Objects (Sorts)** within a typed category `QualiaAuth`, and an identifier or sensor reading derives its epistemic meaning strictly from the **Morphism** (`Domain -> Codomain`) it instantiates:  
**Six Disjoint Object Classes (`Obj(QualiaAuth)`) — Enforced via RDFS/SHACL Disjointness (Zero `owl:Thing` for Living Beings):**

3. **NatPers (`qdb:NaturalPerson`):** Living human principal and human-rights subject (`qdb:InalienableHumanNature`). Never serialized as an object key; identifiers only *refer to* or *are held in custody by* `NatPers`.  
4. **PersDev (`qauth:PersonalConstellationDevice`):** User-custodied computing and body-area endpoints—e.g., primary pocket smartphone (`H1`), smartwatch / biosensor wearable, bone-conduction earbuds, laptop/workstation (`H2–H4`), hardware FIDO2 key, or personal camper/vehicle controller.  
5. **Transducer (`anvil:SensorTransducer`):** Physical energy-to-signal transducers mounted on a device (6-axis IMU, PPG/ECG optical pulse sensor, `.emf` spectral/flicker camera, `.qac` acoustic/ultrasonic mic, barometer/micro-gravimeter, Dual-Band L1/L5 GNSS receiver, UWB/BLE/Wi-Fi/cellular radio PHYs, capacitive touch matrix).  
6. **NetInfra (`qdnf:NetworkAndReferenceSubstrate`):** Shared local or planetary routing and reference nodes—e.g., home/camper CPE internet router or Starlink terminal, neighboring Wi-Fi access points (802.11 BSSID / 802.11mc-az FTM RTT), cellular base stations, GNSS space vehicles, and QUIC/QDNF relays.  
7. **EnvRealm (`qctx:EnvironmentalRealm`):** Physical, socio-legal, and institutional spaces expressed as a **Categorical Coproduct (Disjoint Sum)** of six regimes:  
   `EnvRealm = Env_Sanctuary + Env_Organisational + Env_CivicGov + Env_CommercialPublic + Env_ClinicalFiduciary + Env_BiosphereOffGrid`  
8. **PersonaFicta (`qdb:PersonaFicta`):** Incorporated legal personalities, enterprises, Crown/municipal statutory agencies, hospital trusts, and private infrastructure operators.

## **3.2 Seven Generating Morphism Classes: Separating Person, Device Silicon, Sensor, Network & Space**

| Morphism Symbol & Name | Categorical Signature (Domain \-\> Codomain) | Concrete Examples (Phone, Watch, Router, GPS, Space) | What It Proves vs. What It Cannot Prove Alone |
| :---- | :---- | :---- | :---- |
| **m\_ref: Person-Referential Handle** | `Identifier_P -> NatPers` | Pairwise `did:qi` delegations, authorship moral-rights URIs, guardianship `qrel:*` edges, professional/civic VCs | Links longitudinal records or rights to an enumerated person state; proves **zero** live physical presence by itself. |
| **m\_dev: Silicon & Endpoint Continuity** | `Identifier_D -> PersDev` | `Anvil` TPM 2.0 / Android AVF pKVM hardware passport, `NodeProfile64`, BLE Identity Resolving Key (IRK) | Proves cryptographic continuity of a specific physical device; cannot distinguish human operation from a local daemon/malware script. |
| **sigma\_bio: Somatocentric (Device-Sensing-Person)** | `Transducer(PersDev) x NatPers -> Obs_Bio` | Smartwatch PPG/ECG pulse-transit & HRV, pocket-to-wrist IMU gait & 8–12 Hz micro-tremor, touch force/trajectory, local `.emf` skin subsurface & `.qac` vocal liveness | Proves a **living human organism** is physically coupled to the device constellation right now; raw waveforms stay strictly inside `Sphere::Selfhood`. |
| **mu\_mesh: Personal Constellation Pullback** | `PersDev_i x PersDev_j -> Obs_Mesh` | Watch \<-\> Phone \<-\> Workstation BLE/UWB Time-of-Flight (`< 1.5m`), synchronized step-impact IMU spikes, shared barometric `dP/dt` curve | Binds separate personal silicon roots into a coherent body/desk constellation, defeating single-OS malware and remote phishing relays. |
| **tau\_net: Network & Radio Reference Coupling** | `Transducer(PersDev) x NetInfra -> Obs_Net` | CPE/Starlink router gateway MAC/mDNS `:4242`, Wi-Fi CSI/RSSI & 802.11az RTT vectors, cellular timing advance, L1/L5 GNSS pseudorange, Doppler & OSNMA | Anchors the device constellation in **spatio-temporal & topological reality** (light-cone & velocity continuity); carries **zero** intrinsic personhood and high tracking risk if unblinded. |
| **eps\_env: Socio-Spatial Environment Sensing** | `Transducer(PersDev) x EnvRealm -> Obs_Env` | Room `.emf` 50/60 Hz mains-flicker & spectrum, `.qac` room impulse (`RT_60`), transit smartcard/BLE beacons, hospital ward beacons, corporate LAN/MDM announcements | Identifies the **physical and institutional category of space** surrounding the user (home camp vs. private tram vs. hospital vs. corporate office). |
| **alpha\_org vs. omega\_env: Mandate vs. Space Operator** | `alpha_org: PersonaFicta -> NatPers` vs. `omega_env: PersonaFicta -> EnvRealm` | `alpha_org`: Employee/contractor `OrganizationalMandateCredential`. `omega_env`: Private company operating a public train or shopping centre; gov operating a civic courthouse | **Strictly Non-Commutative:** Inhabiting an environment operated by `L` (`omega_env`) NEVER implies the person is acting on behalf of `L` (`alpha_org`). |

## **3.3 The Environmental Coproduct: Six Institutional & Spatial Realms (+ Quasi-Public Surveillance Firewall)**

Because a smartphone and watch constantly transit across private, corporate, government, quasi-public commercial, and clinical environments, `qualia-authority` and `webizen` enforce distinct directional boundary rules across the `EnvRealm` coproduct:

| Environmental Realm (EnvRealm Variant) | Real-World Examples & Ambient Signals | Operator Type (omega\_env) | Default Posture for Visiting NaturalPerson | Anti-Surveillance & Normative Fee / Access Rules |
| :---- | :---- | :---- | :---- | :---- |
| **1\. Personal Sanctuary & Off-Grid Biosphere (`Env_Sanctuary` / `Env_BiosphereOffGrid`)** | Home, off-grid camper, bush/coastal trails; personal CPE/Starlink router, GNSS, solar `.emf`, barometric/gravimetric admittance | Self / Family Stewardship or Natural Commons (no `PersonaFicta` landlord) | **Class A (`0x01`) Zero-Fee Personal Sanctuary** | Trusted local LAN `:4242` / UWB mesh pairing allowed; salted local router fingerprint boosts longitudinal custody confidence without leaking GPS coordinates externally. |
| **2\. Organisational Workplace Systems (`Env_Organisational`)** | Corporate office LAN/Wi-Fi, enterprise MDM workstations, badge-gated R\&D labs, cloud dev VMs | Private or State Enterprise (`PersonaFicta` employer/client) | **Prompt / Auto-Suggest `aura` Switch to Class C (`0x03`)** when accessing corporate repos/mandates | Personal `Sphere::Selfhood` (`COMP-01..05, 07`) remains encrypted and invisible to corporate LAN/MDM; work performed for the organisation routes into `COMP-06` under Class C commercial recoupment & `$34.50/hr` AUD living-floor rules. |
| **3\. Civic / Government Buildings & Public Spaces (`Env_CivicGov`)** | Courts, libraries, municipal customer centres, parliament, public parks, statutory emergency beacons (*civic* \= government/statutory) | Crown / Municipal / Statutory Authority | **Class A (`0x01`) Citizen / Human-Rights Subject** (or **Class B/C** *only* for on-duty public servants holding a gov mandate VC) | Citizen retains full Sanctuary privacy and zero-fee public civics access; MAC/BLE/pairwise `did:qi` randomization prevents municipal tracking; verified statutory emergency alerts accepted inbound via `pulse`. |
| **4\. Privately-Operated Public & Commercial-Environmental Spaces (`Env_CommercialPublic`)** | **Shopping centres**, retail precincts, **public transport operated by a private company** (privatised train/tram/bus franchises), tollways, airports | Private Corporation (`PersonaFicta`) operating public-access or franchised civic infrastructure | **Class A (`0x01`) Private Citizen / Commuter** (Non-Commutativity Law: commuter is NOT a Class C agent of the transit/mall company\!) | **Ambient Surveillance Firewall (`Shield::QuasiPublic`):** Drops active probing, rotates Wi-Fi/BLE hardware addresses, blocks captive-portal identity harvesting, and uses passive transit kinematics (rail/bus IMU acceleration \+ barometric/GNSS trajectory match across watch & phone) *strictly locally* inside `Sphere::Selfhood` as a corroborating liveness/co-presence signal. Only the transit operator's own staff/fleet systems run under Class C/D commercial schedules. |
| **5\. Clinical, Hospital & Care Environments (`Env_ClinicalFiduciary`)** | Public or private hospitals, ambulances, emergency departments, aged/disability care facilities | Hospital Trust / Health Service (`PersonaFicta` or Statutory Health Body) | **Patient / Visitor: Class A Sanctuary \+ Protected Vulnerable Subject**; **On-Duty Clinician: Accredited Clinical Fiduciary (`ID-31`)** | Zero commercial ad/telemetry leakage; enables localized `3P-MED` Break-Glass readiness (`COMP-01` vital allergies/meds unlockable ONLY upon physical `Anchor128` scan \+ offline-verified AHPRA/paramedic `ClinicalResponderVC`), while keeping `COMP-02..07` sealed against hospital network snooping. |

## **3.4 Cellular Sheaf Cohomology (H^0 vs. H^1) & the Sanctuary Zero-Egress Quotient Functor (Q\_Sanct)**

To combine 30+ heterogeneous device, watch, router, GPS, and environmental signals rigorously inside `#![no_std]` Rust without leaking surveillance telemetry:

1\. **Cellular Sheaf Consistency Over the Session Graph:** Following QualiaDB's cellular sheaf architecture over `GTOP` cell complexes, an active session forms a graph X \= (V, E) whose vertices V are active stalks (`NatPers`, `Watch`, `Phone`, `Workstation`, `Router`, `GNSS`, `EnvRealm`) and whose edges E carry restriction maps `F_{v trianglelefteq e}` into shared physical observables (e.g., wrist IMU step-impulse \<-\> pocket phone IMU step-impulse; phone Wi-Fi RTT/barometer \<-\> laptop Wi-Fi RTT/barometer; GNSS Doppler velocity \<-\> train/vehicle kinematic acceleration).  
\* **Global Section (H^0 Agreement \-\> Super-Additive Confidence):** When the fixed-point coboundary residual \|\|delta s\|\|\_1 \= sum\_{e=(u,v)} \|\|F\_{u trianglelefteq e}(s\_u) \- F\_{v trianglelefteq e}(s\_v)\|\| lies within sensor noise bounds epsilon, the multi-device/network constellation forms a mathematically consistent physical pullback—boosting `bel_natural_bps` and `bel_intended_principal_bps`.  
\* **Cohomological Obstruction (H^1 Defect \-\> Exact Spoof/Relay Localization):** When an attacker replays a stolen session token from a cloud VM while the user's watch and phone ride a privately operated Melbourne tram, the restriction map between {Watch, Phone, GNSS, Tram\_Kinematics} commutes locally, while the edge connecting {Workstation\_Cloud\_ASN} produces a sharp coboundary spike delta s(e) \>\> tau—isolating the unauthorized fork without falsely locking out the person's pocket constellation.

2\. **The Sanctuary Quotient Functor (`Q_Sanct: RawObs -> BlindedCommit`):** Raw network and sensor identifiers (home router BSSID, GPS lat/long, shopping-centre BLE beacons, watch PPG heart waveforms) are **strictly non-exportable objects** in `RawObs`. Before any assessment crosses a process or network boundary (`AuthBraidAssessment`), the forgetful quotient functor `Q_Sanct` collapses raw observations into equivalence-class basis-point residuals (`net_correlation_modifier_bps`) and salted BLAKE3 Merkle commitments—preserving the *confidence value* of rich multi-sensor context while mathematically stripping location-tracking and biometric-surveillance payloads.

# **4\. Six-Stratum Ontological Separation & 48-Byte NQuin Register Architecture**

## **4.1 Six Disjoint Ontological Strata: Souls, Physical Devices, Software Agents, Juridical Entities, Semantic Instruments & Crafted Artifacts**

Mainstream Semantic Web (OWL `owl:Thing`), IAM/OAuth directories, and smart-contract platforms flatten living people, corporate shell entities, cloud daemons, smartphones, and physical commodities into a single undifferentiated vertex type ("User", "Account", or `owl:Thing`). Once flattened in the underlying database, downstream inference engines lose the capacity to compute moral, fiduciary, or legal nuance—routinely treating a software bot as an author, an employer's MDM daemon as the human worker, or a living person ("soul") as a platform-owned resource.  
Aligned with the *QualiaDB Machine-Native Lexicon & Semantic Graph Dictionary (v1.9)*, QualiaDB makes six disjoint ontological strata first-class and bit-visibly distinct at every graph node and relation boundary:

| Stratum Code & Class | Ontological Nature & Moral/Legal Standing | Concrete Exemplars | What It Can Do vs. Strictly Prohibited Conflations |
| :---- | :---- | :---- | :---- |
| **STRAT-1: Ensouled Living Human Beings ("Souls" / Natural Agents)** (`qdb:NaturalPerson` / `qdb:InalienableHumanNature`) | Living moral subjects endowed with conscience, lived interiority (`qqualia:*`), love-and-nurture kinship, and inalienable human dignity (UDHR Arts. 1, 6, 18, 27; ICCPR Arts. 16–18). *(Note: Non-human living organisms occupy the adjacent `poiesis:BiosphereModelForm` natural branch, also disjoint from `owl:Thing`.)* | Living adult, child (with evolving agency), elder, author, caregiver, clinician, worker, Indigenous knowledge custodian | **Sole primary fountainhead of moral agency, authorship, consent, and fiduciary purpose.** Prohibited from ever being typed under `owl:Thing`, owned commercially, or equated with a key, device, or software process. |
| **STRAT-2: Physical Computing Devices & Sensor Rigs** (`qauth:PersonalConstellationDevice` / `anvil:HardwareEndpoint` / `qdb:SensorCaptureRigProfile`) | Embodied silicon, memory (`mlock`), enclaves (TPM 2.0 / Android AVF pKVM), and physical `.emf`/`.qac`/IMU transducers (`AnvilNodeProfile64`). | Smartphone (`H1`), smartwatch, bone-conduction earbuds, workstation (`H3/H4`), FIDO2 token, CPE/Starlink router, community `civic-kiosk` | **Physical execution and sensing substrate.** Held in custody by a person or entity, and capable of hosting *multiple competing software agents* simultaneously. Device authentication (`m_dev`) proves silicon continuity, NOT which software agent or human soul acted. |
| **STRAT-3: Software Agents** (`qdb:SoftwareAgent`: `webizen:InformaticsFiduciary` vs. `qtool:SupportiveInstrument` vs. `qdb:AutomatedSoftwareAgent`) | Executing deterministic (`SLG-VM`, `.vibe`) or probabilistic (`.p64`, `Synth`, LLM) computational processes running *on* a `STRAT-2` device under an explicit principal mandate (`prov:actedOnBehalfOf`). | Personal `Webizen` Informatics Fiduciary, `WellFair` guardian daemon, Antigravity coding sub-agent, `Synth-Colab` worker, corporate procurement bot, undeclared shadow-coaching AI | **Instrumental delegate only (`qtool:SupportiveInstrument`).** Carries zero independent personhood, zero copyright authorship, and zero right to issue unappealable decrees over humans; must disclose involvement (`qtool:disclosedAgentInvolvement`) and obey `PurposeLimitationCharter`. |
| **STRAT-4: Artificial Juridical & Collective Entities** (`qdb:PersonaFicta` & `qctx:CivicCooperativeCommons`) | Statutory, chartered, or cooperative legal constructs (corporations, trusts, Crown/municipal agencies, hospitals, incorporated associations, guilds). | Commercial enterprise, regional energy cooperative (`Basecamp: RERSS`), public hospital trust, municipal council, deceased estate trust | **Derivative collective construct.** Holds legal capacity ONLY insofar as its `.q42` charter graph resolves acyclically to living `STRAT-1NaturalPerson` UBOs, trustees, and accountable officers (`WP-13`). |
| **STRAT-5: Specialist & Normative Semantic Instruments** (`qinst:SemanticInstrument` & `qjur:JurisprudentialInstrument`) | Executable, signed, temporally bounded `.q42` / `.vibe` algorithmic, physical, legislative, tax, or clinical rule capsules authored by domain specialists or lawmakers. | Euler-Bernoulli/allometric physics instrument, bilateral Double Taxation Agreement (DTA) or ATO ruling cartridge, ODRL `PC-PAYDOWN-1.0` license schedule, clinical triage protocol | **Governing law, equation, or normative lens applied to an action.** Neither an actor nor an inert commodity; carries specialist authorship attribution (`prov:wasAttributedTo`), version epochs, and fair-terms recoupment splits. |
| **STRAT-6: Crafted & Inert "Things" (Physical & Digital Artifacts)** (`poiesis:PhysicalArtifact` / `poiesis:EngineeredTwin` / `poiesis:CreativeWork`) | Non-living made-world objects, mechanical assemblies, garments, printed documents, `.hmc` Chronicles, and `.10d`/`.m64` syntheses (`owl:Thing` permitted *only* when bridging legacy external artifact catalogs). | `PLINTH-STD-1X1` modular truck cassette, vintage jacket with weave PUF, 80L water tank, `.hmc` historical Chronicle, 3D-printed part with `Anchor128` | **Passive object of custody, warranty, authorship, or physical simulation.** Possesses `.m64`/`.emf` material physics, meronymic parts (`qrel:hasStructuralPart`), and supply-chain custody states—zero agency or interiority. |

## **4.2 Five-Domain Directional Relation Taxonomy (qrel:\* — Replacing Symmetric owl:sameAs)**

To compute nuance across family life, employment, software automation, physical device meshes, and property stewardship, `qrel:*` partitions relational predicates into five typed families (`Domain Stratum -> Codomain Stratum`), each carrying explicit transitivity, revocability, and authority-attenuation rules:

9. **Human-to-Human Relations (`STRAT-1 -> STRAT-1`, `qrel:HumanRelationalBond`):**  
   \* *Kinship, Love & Intergenerational Nurture:*`qctx:unitesParent`, `qctx:nurturesChild` (`KinshipOfLoveAndNurture`), `qctx:carriesBioregionalLineage`, `qctx:CustodialKnowledgeStewardship` (additive poly-ancestral belonging, prohibiting blood-quantum or exclusionary racial reductions).  
   \* *Fiduciary Care, Guardianship & Supported Decision-Making:*`qrel:exercisesParentalCustodyFor` (evolving `CRC` maturity bands), `qrel:supportsDecisionMakingFor` (`UN CRPD Art. 12` co-agency with `principalProtectiveVeto`), `qrel:holdsEnduringMedicalMandateFor` (`COMP-01/02`), `qrel:holdsTestamentaryExecutorRoleFor` (`3P-PROBATE`).  
   \* *Social, Peer & Forensic Accountability:*`qrel:vouchesInSocialRing` (Ring A/B/C `REM-ZERO-DEV` social cryptography), `qrel:collaboratesInGuildWith` (`qqualia:SocialGroupRelationalQualia`), `qrel:restrictsContactViaProtectiveBlock` (hard `acp:deny` stalker/abuser firewall).  
10. **Human-to-Agent & Human-to-Device Relations (`STRAT-1 <-> STRAT-2 / STRAT-3`):**  
    \* *Fiduciary Alignment vs. Adversarial Host:*`qdb:stewardedByFiduciary` (`NaturalPerson -> webizen:InformaticsFiduciary`, owing undivided loyalty to that person's `Sphere::Selfhood`) vs. `qrel:interactsWithExternalAgent` (an airlines, bank, employer, or government service bot that owes fiduciary loyalty to *another* principal and must never be trusted as the user's own fiduciary\!).  
    \* *Device Custody vs. Shared Occupancy:*`qrel:holdsPrimaryPhysicalCustodyOf` (`NaturalPerson -> PersDev`), `qrel:sharesHouseholdDeviceWith` (family tablet/HTPC requiring per-session `BioSeal` / `aura` profile isolation), `qrel:operatesEphemeralKioskOn` (`Mode M4-W` zero-retention `civic-kiosk`).  
    \* *Authorship & Moral Rights:*`dcterms:creator` / `qrel:holdsInalienableMoralRightsOver` (`NaturalPerson -> CreativeWork / SemanticInstrument`).  
11. **Agent-to-Device & Agent-to-Agent Relations (`STRAT-3 <-> STRAT-2 / STRAT-3`):**  
    \* *Hardware Residency & Isolation:*`qrel:executesInsideEnclaveOn` (`SoftwareAgent -> PersDev`, binding an agent instance to a specific `AnvilNodeProfile64`, pKVM micro-VM, or Servo airlock worker). A single laptop (`PersDev`) simultaneously hosts the user's `Webizen` fiduciary (`Class A`), an Antigravity coding sub-agent (`Mode M2`), and an employer's `Class C` workspace agent—kept visibly distinct in the graph\!  
    \* *Sub-Agent Delegation & Shadow-Coaching Detection:*`qrel:spawnsBoundedSubAgent` (`ParentAgent -> SubAgent`, enforcing `Capability(SubAgent) subseteq Capability(ParentAgent)` and inherited `ScopedVelocityEnvelope` budget) and `qtool:hiddenCoachingAgent` (surfacing undeclared background AI coaching behind human correspondence into a `qdb:ForensicHarmRecord` per Lexicon Rule 2B).  
12. **Entity Relations (`STRAT-4 <-> STRAT-1 / STRAT-3 / STRAT-4 / STRAT-6`):**  
    \* *Well-Founded Human Grounding:*`qjur:hasUltimateBeneficialOwner` (`PersonaFicta -> NaturalPerson`, acyclic SHACL check), `qjur:hasAccountableOfficer` (`Director`, `CompanySecretary`, `Trustee`, `CooperativeSteward`).  
    \* *Mandate vs. Spatial Stewardship (The Non-Commutativity Firewall):*`qauth:delegatesOrganizationalMandateTo` (`alpha_org: PersonaFicta -> NaturalPerson / SoftwareAgent`, switching session to `Class C/D` commercial metering) vs. `qctx:operatesEnvironmentalSpace` (`omega_env: PersonaFicta -> EnvRealm`, e.g., private franchise operating a public train, shopping centre, or hospital—never converting visiting citizens into corporate agents).  
    \* *Inter-Entity Jurisprudence:*`qjur:charteredUnderJurisdiction`, `qjur:holdsFiduciaryEscrowFor`, `qjur:disjointBeneficialOwnerFrom` (conflict-of-interest sieve in multi-officer approvals and blinded RFQ brokerage).  
13. **Semantic Instrument, Delegation Chain & Thing Relations (`STRAT-5 & STRAT-6`):**  
    \* *Instrument Governance & Invocation:*`qinst:governedBySemanticInstrument` (binding a transaction, cohort shader, tax split, or clinical access request to the exact signed `.q42qinst:SemanticInstrument` version that computed or authorized it) and `qlic:routesDependencyRecoupmentTo` (`70/20/10` paydown across invoked instrument chains).  
    \* *Attenuated Authority Delegation Chains (`qauth:DelegationChainLink`):* Models multi-hop authority `Soul_UBO -> PersonaFicta -> Officer_Soul -> Employee_Soul -> SoftwareAgent -> SemanticInstrument -> Target_Thing` under strict **Monotonic Attenuation** (`Scope_{k+1} subseteq Scope_k`, `Expiry_{k+1} <= Expiry_k`, `Velocity_{k+1} <= Velocity_k`). Revoking any upstream link (`Bitstring Status List v1.0` or epoch expiry) invalidates all downstream agent and device sub-leaves in `O(1)` SLG-VM lookup steps.  
    \* *Thing Meronymy, Physics & Custody:*`qrel:hasStructuralPart`, `qrel:transducesWaveBetween` (`.emf <-> .qac`), `qrel:couplesAbsorbedEmfToMatterState` (`.emf -> .m64`), and `qrel:transfersArtifactCustodyTo` (`Stage 1..6` UNTP / ACL s 100 retail-to-resale chain).

## **4.3 Bit-Level 48-Byte NQuin Record Architecture (Computing Relational & Modal Nuance in O(1) Register Ops)**

In conventional RDF **triples**`(S, P, O)`—and even standard **quads**`(S, P, O, G)`—expressing a nuanced real-world event such as:  
*"Dr. Sarah Chen (ensouled clinician), acting under Hospital Trust H's emergency triage mandate via Triage Semantic Instrument v2.4 on Anvil-attested Tablet D\_7 at 2027-01-01T10:14:02Z, holds a deontic permission (0x11) at Braid Tier T4 to unseal Patient P's COMP-01 allergy record"*  
requires exploding a single relational edge into **10 to 16 reified RDF blank-node triples** (or nested RDF-star meta-triples). That triple explosion destroys CPU/GPU cache locality, forces pointer-chasing heap allocations, and makes real-time `< 1 ms` fiduciary policy evaluation over millions of assertions impossible inside a 42 MiB `SlgArena`.  
QualiaDB solves this at the lowest storage and register level through the **48-byte `NQuin` (`6 x u64` fixed-stride record, 16-byte aligned, 4 records per 192 bytes / 3 GPU cache lines)**:

| NQuin 64-Bit Word | Byte Offset | Bit-Level Structure & Semantic Role | Nuance Computed in O(1) Register Masking (Zero Reification Bloat) |
| :---- | :---- | :---- | :---- |
| **Word 0: subject\_id** | `0x00..0x08` | **Bits 63..58 (6-bit Ontological Stratum Prefix)** \+ **Bits 57..0 (Q42LEX / q\_hash ID)** | Distinguishes `0x01=Soul (NatPers)`, `0x02=Biosphere`, `0x03=PersDev (Hardware)`, `0x04=SoftAgent`, `0x05=PersonaFicta`, `0x06=SemInst`, `0x07=CraftedThing` in a single CPU shift/mask *before* dereferencing the lexicon\! Prevents any rule from ever unifying a `SoftAgent`, `PersDev`, or `Thing` with a `Soul`. |
| **Word 1: predicate\_id** | `0x08..0x10` | **Bits 63..56 (Relational Family & Attenuation Flags)** \+ **Bits 55..0 (qrel:\* IRI q\_hash)** | Encodes directional relation family (`HumanBond`, `FiduciaryStewardship`, `DeviceHost`, `OrgMandate`, `InstrumentApply`, `ThingMeronymy`) plus transitivity/non-commutativity bitflags. |
| **Word 2: object\_id** | `0x10..0x18` | **MSB=1:** did:q42 topological target \+ 6-bit target Stratum tag; **MSB=0:** typed inline fixed-point literal (`0b001<<60` int, `0b010<<60` decimal `x10^6`, `0b011<<60` flag) | Enforces domain-to-codomain stratum type safety at hardware speed (e.g., `poiesis:commercialOwner` targeting `0x01=Soul` triggers an immediate hardware/SHACL trap). |
| **Word 3: graph\_context\_id** | `0x18..0x20` | **64-bit AuthorityAndInstrumentFrame Hash (c slot)** | Points directly to the governing **Delegation Chain \+ `qinst:SemanticInstrument` \+ `cml:ContextEnvelope` \+ Sanctuary Compartment (`COMP-01..07`)** tuple. Separates what a person does in `Sphere::Selfhood` (`Class A`) from what they do 5 seconds later under an employer's `OrganizationalMandateCredential` (`Class C`, `COMP-06`) on the *exact same laptop*. |
| **Word 4: temporal\_epoch** | `0x20..0x28` | **64-bit TAI64N / PoUW Canonical Epoch / Bitemporal Horizon (m slot)** | Captures exact causal time, delegation expiry, childhood maturity progression, or historical lexical era (e.g., 1834 Lhotsky archive vs. 2027 live sensor tick) without secondary join tables. |
| **Word 5: flags\_and\_tier** | `0x28..0x30` | **Bits 0..7:** Modality Opcode (`0x10–0x12` Deontic, `0x20–0x22` Epistemic, `0x30–0x32` Paraconsistent, `0x40–0x44` LTL); **Bits 8..15:** Braid Assurance (`T0–T4`) & Actor Class (`A–E`); **Bits 16..31:**`Anvil` Silicon/Fiduciary Alignment Flags; **Bits 32..63:** Structural Parity / `CRC32C` (`parity` slot) | Lets `SLG-VM` and `Etalon` WGSL compute shaders filter paraconsistent disputes (`0x30`, e.g., worker counter-record vs. corporate claim), check deontic prohibitions (`0x12`), verify Braid trust tiers, and confirm XOR/CRC32C cryptographic integrity in one 64-bit load. |

## **4.4 Normative SHACL & N3Logic Stratum-Disjointness & Fiduciary Allegiance Rules**

```
@prefix rdf:     <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:    <http://www.w3.org/2000/01/rdf-schema#> .
@prefix sh:      <http://www.w3.org/ns/shacl#> .
@prefix prov:    <http://www.w3.org/ns/prov#> .
@prefix odrl:    <http://www.w3.org/ns/odrl/2/> .
@prefix qdb:     <https://ns.civics.au/qualiadb/core#> .
@prefix qrel:    <https://ns.civics.au/qualiadb/relations#> .
@prefix qtool:   <https://ns.civics.au/qualiadb/tool-modality#> .
@prefix qinst:   <https://ns.civics.au/qualiadb/semantic-instruments#> .
@prefix qauth:   <https://ns.civics.au/qualiadb/auth-fabric#> .
@prefix poiesis: <https://ns.civics.au/qualia-poiesis/biosphere-techne#> .

# Six-Way Pairwise Ontological Disjointness Shape (Souls != Devices != SoftwareAgents != Things != PersonaFicta != Instruments)
qdb:OntologicalStratumFirewallShape a sh:NodeShape ;
    sh:targetClass qdb:SoftwareAgent ;
    sh:not [
        sh:or (
            [ sh:class qdb:NaturalPerson ]
            [ sh:class qdb:InalienableHumanNature ]
            [ sh:class qauth:PersonalConstellationDevice ]
            [ sh:class poiesis:PhysicalArtifact ]
        )
    ] ;
    sh:property [
        sh:path prov:actedOnBehalfOf ;
        sh:minCount 1 ;
        sh:message "VIOLATION: Every SoftwareAgent MUST declare an accountable NaturalPerson or UBO-grounded PersonaFicta principal (no free-floating autonomous legal personality)."
    ] ;
    sh:property [
        sh:path qrel:executesOnDevice ;
        sh:class qauth:PersonalConstellationDevice ;
        sh:minCount 1 ;
        sh:message "VIOLATION: Every active SoftwareAgent session MUST bind to its physical host device stratum so co-resident agents with differing fiduciary allegiances remain distinguishable."
    ] .
```

**N3Logic Multi-Hop Delegation Attenuation & Fiduciary Allegiance Sieve (qualia-slg-vm):**

```
@prefix log:     <http://www.w3.org/2000/10/swap/log#> .
@prefix math:    <http://www.w3.org/2000/10/swap/math#> .
@prefix prov:    <http://www.w3.org/ns/prov#> .
@prefix qdb:     <https://ns.civics.au/qualiadb/core#> .
@prefix qrel:    <https://ns.civics.au/qualiadb/relations#> .
@prefix qinst:   <https://ns.civics.au/qualiadb/semantic-instruments#> .
@prefix qauth:   <https://ns.civics.au/qualiadb/auth-fabric#> .
@prefix qlic:    <https://ns.civics.au/qualiadb/license#> .
@prefix webizen: <https://ns.civics.au/webizen/fiduciary#> .

# Rule A: Co-Resident Device Split — Distinguish User's Personal Fiduciary from Employer/External Agent on Same Device
{
    ?device a qauth:PersonalConstellationDevice ;
            qrel:heldInCustodyBy ?soul .
    ?soul a qdb:NaturalPerson .
    ?agentA a qdb:SoftwareAgent ;
            qrel:executesOnDevice ?device ;
            prov:actedOnBehalfOf ?org .
    ?org a qdb:PersonaFicta .
} => {
    ?agentA qauth:fiduciaryAllegiance ?org ;
            qauth:prohibitedFromAccessingVault ?soul ;
            qauth:isolatedCompartmentTarget qauth:COMP_06_OrgSegregated ;
            qlic:feeScheduleMode qlic:OrgRecoupmentStream .
} .

# Rule B: Semantic Instrument Invocation Across Delegated Chain Preserves Specialist Moral Rights & Triggers Recoupment Only for Non-Personal Principals
{
    ?action qinst:invokesSemanticInstrument ?instrument ;
            qauth:executedInContextFrame ?ctxFrame .
    ?instrument a qinst:SemanticInstrument ;
                prov:wasAttributedTo ?specialistSoul .
    ?specialistSoul a qdb:NaturalPerson .
    ?ctxFrame qauth:ultimateEconomicPrincipal ?principal .
    ?principal a qdb:PersonaFicta .
} => {
    ?action qrel:preservesInalienableAttributionTo ?specialistSoul ;
            qlic:triggersInstrumentDependencySplit ?instrument ;
            qlic:settlementPrincipal ?principal .
} .
```

# **5\. Causal-Temporal Algebra, Nine-Facet Context Furnishing & Operational Edge-Case Closures**

## **5.1 Limits of Static Relational Graphs Without Causal & Bitemporal Semantics**

Static relational graphs (`A delegatesTo B`, `C isGuardianOf D`, `E signed Artifact_F`) break down in real-world law, emergency medicine, offline mesh networks, and multi-agent computing whenever **time, causality, or retrospective knowledge** shifts:  
\* A corporate officer or abusive ex-partner whose mandate was revoked at `10:00 UTC` attempts to backdate a signature to `09:45 UTC` on an offline node;  
\* An autonomous software agent (`STRAT-3`) triggers a cascading multi-hop spend or synthesis burst, obscuring *which human decision or external prompt actually caused* the downstream effect;  
\* An archival record from 1834, a childhood custody order that expires automatically on an 18th birthday, and a 30-millisecond `.emf` live-call photon-loop nonce operate on completely incompatible clock models unless unified by a multi-temporal and causal algebra.

## **5.2 Five-Axis Causal & Multi-Temporal Algebra (qtime:\* & qcause:\*)**

Aligned with QualiaDB's *Causal-Temporal Weave (CTH)*, `OCS v2.2.0` (`CB-USRI`), and `NQuin` Word 4 (`temporal_epoch`) \+ Word 5 (`0x40–0x44` LTL opcodes), authentication and authority evaluation enforce five coupled causal-temporal dimensions:

| Causal-Temporal Dimension | Formal Mathematical / Logical Model | Concrete Role in Authentication, Authority & Provenance | Native NQuin / Binary Representation |
| :---- | :---- | :---- | :---- |
| **1\. Strict Bitemporal Accounting (ValidTime vs. TransactionTime)** | Two orthogonal time intervals: `[t_v_start, t_v_end)` (when a relation/mandate holds in lived reality) vs. `[t_tx_start, t_tx_end)` (when attested/recorded in `.q42`/`.qar`) | Defeats backdated signatures after revocation; enables lawful retroactive corrections (e.g., court annulling a coerced contract or worker filing `attest-coerced-work`) without mutating historical `.qar` audit trails. | `NQuin` Word 4 (`TAI64N` / epoch index) paired with `BitemporalHorizonFrame` in Word 3 (`graph_context_id`). |
| **2\. Topological Interval Algebra & Linear Temporal Logic (LTL)** | Allen's 13 Interval Relations (`before`, `meets`, `overlaps`, `during`, `starts`, `finishes`, `equals`) \+ `NQuin` LTL Opcodes `0x40..0x44` (*Always □*, *Eventually ◇*, *Next ○*, *Until U*, *Release R*) | Expresses temporal duties & Sunset clauses natively: e.g., `(AccessGranted) UNTIL (TriageEpisodeEnds)`, `ALWAYS (Comp07_Unsealed == false)`, or `EVENTUALLY<=72h (FlushResponderAuditToken)`. | `NQuin` Word 5 Bits `0..7` (`0x40–0x44`) evaluated in zero-heap tabled `SLG-VM` & `Q-SPARQL-MM` (`mf:during`). |
| **3\. Structural Causal Models (SCM) & Counterfactual do() Provenance** | Directed Acyclic Causal Hypergraphs (`qcause:causallyTriggeredBy`, Pearl `do(X)` intervention vs. passive correlation, necessary/sufficient cause weights) | Distinguishes *correlation* (user happened to be on a privately operated tram Wi-Fi) from *causation* (user deliberately initiated an `aura` consent action, vs. an undeclared coaching AI `qcause:inducedAction` behind a worker). | Causal parent edges in `Weave (CTH)` \+ `TransactionMicroLedger.parent_accumulator_root` recursive causal folding. |
| **4\. Relativistic Reference Frames, Proper Time & Causal Light-Cones** | `ObserverStatus` (`timeAtSource`, `timeAtObserver`, `lightTravelOffset`), vector/Lamport causal clocks, and Minkowski light-cone bounds (`OCS v2.2.0` / `CB-USRI`) | Handles offline bush/disaster mesh partitions (`HUC-08`), satellite/Starlink latency, and cislunar/deep-space DTN bundles where wall-clocks drift; flags `C-05` impossible-velocity key cloning when two events lie outside each other's causal light-cone (`spacelike` separation). | 16-byte stack-allocated `CompactBinaryUsri` (`CB-USRI`) \+ `PartitionEpochLease` causal vector watermarks in `qualia-snow`. |
| **5\. Biographical, Developmental & Epistemic Decay Horizons** | Continuous fixed-point half-life decay (`tau_liveness` \= seconds; `tau_session` \= minutes; `tau_mandate` \= days; `tau_maturity` \= years; `tau_archival` \= centuries) | Automatically transitions a child's `CRC` co-agency bands as they grow (`HUC-05`), decays unattended human presence (`bel_natural_bps`) back toward `AutomatedSoftwareAgent`, and triggers post-recoupment transition into the public commons (`PC-PAYDOWN-1.0`). | Integer decay lookup tables in `qualia-authority` \+ `SLH-DSA` millennial `.qar` timestamps. |

## **5.3 Automatic Context Furnishing: The Nine-Facet ContextFurnishingFrame (qctx:\* & cml:\*)**

A core reason legacy access-control lists (RBAC/ABAC) fail human beings is that **an action's meaning and legitimacy depend on the furnished context surrounding it**, yet asking users or developers to manually tag every transaction with metadata fails in practice.

Within Webizen and QualiaDB, **Context Furnishing Supports (`qctx:ContextFurnishingEngine`)** automatically assemble, blind (via `Q_Sanct`), and attach a deterministic **Nine-Facet `ContextFurnishingFrame`** (interned as the 64-bit `graph_context_id` in `NQuin` Word 3\) from ambient, linguistic, relational, and institutional graphs:

1\. **Spatio-Environmental & Physical Regime (`EnvRealm` \+ `CB-USRI`):** Furnishes whether the session sits in `Sanctuary`, `BiosphereOffGrid`, `Organisational`, `CivicGov`, `CommercialPublic` (activating `Shield::QuasiPublic`), or `ClinicalFiduciary`, alongside relevant offline/mesh connectivity posture (`cml:networkConnectivityState`).  
2\. **Causal-Temporal & Lifecycle Horizon (`Bitemporal` \+ `Causality`):** Furnishes the active causal parent chain (`prov:wasGeneratedBy` / `qcause:causallyTriggeredBy`), valid-time vs. transaction-time envelope, and LTL obligation timers (e.g., cooling windows, 72h audit locks, 30-day probate liveness vetoes).  
3\. **Fiduciary Role, `aura` Hat & Delegation Chain (`AuthorityFrame`):** Furnishes which "hat" the natural person or co-resident software agent is wearing right now (*Personal Class A*, *Civics Class B*, *PersonaFicta Mandate Class C*, or *Delegated Sub-Agent Class D*) and the monotonically attenuated upstream mandate chain.  
4\. **Linguistic, Cultural & Diachronic Infosphere Layer (`qctx:UtteranceContextFrame`):** Furnishes mother-tongue script/IPA register, historical lexical era (preventing modern misreadings of archival terms or fossilized proper nouns), and `TK/BC` cultural-sensitivity protocols (`0x0008`).  
5\. **Cognitive, Physiological & Accessibility Hospitality (`qqualia:*` & `wellfair:AccessibilityProfile`):** Furnishes calm sensory defaults (`serene-hospitality-default`), assistive input adaptations (gaze/switch/audio `SubsetProjectionFunctor` when hands, sight, or voice are impaired), and cognitive-load protections against dark-pattern urgency scams (`HUC-14`).  
6\. **Epistemic Modality & Paraconsistent Perspective (`episteme:*` & `0x30`):** Furnishes whether an assertion or scene element is `Empirical` primary evidence, `Allegorical`/oral tradition, `Counterfactual` hypothesis, `Fictional`, or a contested paraconsistent counter-record (`0x30`, preserving a citizen's or worker's lived record alongside a conflicting institutional claim).  
7\. **Purpose-Sole Deontic & ODRL Charter (`qtool:PurposeLimitationCharter`):** Furnishes the exact consented `odrl:purpose` IRI (enforcing `Q-SPARQL-MM` single-purpose bounds and prohibiting secondary AI training harvesting or covert "token-maxing" elicitation).  
8\. **Thermodynamic & Ecological Footprint Context (`TransactionMicroLedger`):** Furnishes live `Anvil` energy provenance (`CurtailedOrOffGridSolar0x01..UnmatchedGridMix0x04` and 65°C AERMP exergy recovery) so compute/network scheduling adapts to off-grid battery SOC and solar surplus.  
9\. **Jurisdictional & Humanitarian Lex Superior Layer (`qjur:*`):** Furnishes applicable territorial tax/statutory instruments (`qinst:SemanticInstrument`) strictly subordinated to international human-rights non-derogation and Geneva IHL humanitarian carve-outs (`HUC-10`).

## **5.4 Architectural Edge-Case Audit & Six Operational Closures (GAP-01 through GAP-06)**

Cross-auditing the entire v1.0–v2.7 specification against real-world adversarial, hardware, legal, and community edge cases surfaces **six remaining architectural corner cases**, now formally closed in v3.0:

| Gap ID & Edge Case | Why Legacy / Naive Designs Break | Normative v3.0 Closure Built Into QualiaDB & Webizen |
| :---- | :---- | :---- |
| **GAP-01: Shared Household, Classroom & Shift-Work Devices** | Multi-person families, rural schools, clinics, and brigade trucks share a single tablet, desktop, or terminal; OS user accounts are rarely switched properly, risking `Sphere::Selfhood` cross-contamination. | **Fast Ephemeral aura Seat-Switch (`qauth:SharedDeviceSeatLease`):** Instant local `BioSeal` / `Anchor128` tap switches active `Sphere::Selfhood` memory mappings in `< 150 ms` via user-space key-ring zeroization (`mlock` page swap) without logging out of the underlying OS, defaulting idle shared screens back to a zero-vault `Guest/Commons` lens. |
| **GAP-02: Cryptographic Agility & Long-Horizon Algorithm Migration (30–100 Year .qar Archives)** | Even post-quantum lattice parameters (`ML-DSA-65`, `ML-KEM-768`, `LWE`) may require parameter upgrades over multi-decade human lifetimes. | **Dual-Family Hash-Based Archival Root (`SLH-DSA` / FIPS 205 in `.qar`) \+ Epoch Re-Wrapping:** Long-term vital records, titles, and likeness registries co-sign checkpoints with stateless hash-based `SLH-DSA` (relying solely on hash preimage resistance, zero lattice assumptions) and support verifiable `qrel:supersedesCryptoSuite` chain migrations. |
| **GAP-03: Bilateral / Mutual Verification (Protecting the User Against Phony Verifiers & Fake Kiosks)** | Authentication specs usually obsess over proving the *user* to the *terminal/server*, forgetting that a malicious kiosk or phishing site can impersonate a hospital, transit gate, or cooperative hub. | **Mandatory Verifier-First Attestation (`MutualBraid`):** Before `WellFair`, `Webizen`, or a user at a `Mode M4-W` walletless kiosk presents *any* `BioSeal` witness or `Q-SPARQL-MM` proof, the terminal/peer MUST first prove its own `Anvil` silicon root, signed `PurposeLimitationCharter`, and accredited `PersonaFicta`/cooperative steward VC (visualized via the user's personal visual/audio phish-proof **Sanctuary Seal Emblem**). |
| **GAP-04: Consent Withdrawal, Right-to-Revoke & Downstream Tombstone Propagation** | When a person revokes a clinician's access, exits an employer (`Class C`), flees an abusive partner, or revokes a `LikenessConsentLeaseVC` (`ID-33`), cached copies on remote peers must stop functioning. | **Epoch-Bounded Capabilities \+ pulse Revocation Cascades:** All ODRL leases carry short auto-expiring cryptographic epochs requiring periodic silent renewal against the principal's Bitstring Status List v1.0; explicit revocation emits a signed `qresp:PropagateRevocationTombstone` requiring compliant `Webizen` / `Etalon` runtimes to purge derived `.p64` voice/likeness adapters and log `.qar` destruction receipts. |
| **GAP-05: Offline Clock-Tampering & Monotonic Time Attacks** | An attacker or compromised host rewinds the system wall-clock to resurrect an expired `OrganizationalMandateCredential`, bypass a 48h recovery cooling window, or replay an old session ratchet. | **Tri-Source Monotonic Time Anchor (`qtime:TriClockEnvelope`):** Cross-checks local `Anvil` TPM/TEE hardware monotonic counters against `qualia-pouw` / `qualia-snow` recent epoch headers and (where available) authenticated GNSS `OSNMA` / Roughtime bounds—rejecting backward clock jumps fail-closed. |
| **GAP-06: Friction & Notification Fatigue ("Calm Fiduciary Computing")** | Constant MFA popups train humans to blindly click "Approve" (MFA fatigue attacks), undermining human agency and serenity. | **Ambient Zero-Prompt Continuity \+ High-Contrast Semantic Step-Up:** Passive multi-device cellular sheaf coherence (`mu_mesh` \+ `sigma_bio` background ratcheting) handles 99% of routine personal Class A actions with **zero popups**; interactive `<FiduciaryConsentOverlay/>` interrupts occur *only* on causal boundary crossings (compartment unsealing, external egress, `Class C` hat switch, or financial/guardianship thresholds). |

# **PART II — Cryptographic Identifier Braid, Sanctuary Biometrics & Presence Continuity**

# **6\. Master Identifier Strand Catalogue (ID-01 through ID-33) & Dual Confidence Ceilings**

To prevent conflating *device authentication* with *natural-agent presence*, every identifier in the `IdentifierBraid` carries two distinct fixed-point base confidence ceilings (`0..=10_000 bps`, illustrative calibration defaults configurable via signed `.q42` policy volumes):  
**Endpoint / Custody Ceiling (`Max_Custody_bps`):** Maximum standalone evidence that the request originates from an authorized cryptographic/device endpoint associated with the principal's enumerated state.  
**Standalone Natural-Agent Ceiling (`Max_Natural_bps`):** Maximum standalone evidence—*before cross-identifier correlation*—that a living human being (`NaturalPerson`) is actively operating the session right now. (Notice that pure cryptographic keys and silicon TPMs score high on custody but low on standalone natural-agent presence because an agent script on the same machine can invoke them.)

**Categorical Morphism Mapping (F1–F8 \-\> QualiaAuth Morphisms):** In terms of Section 2A's sort algebra: **F1** (Keys) maps to `m_ref` and session ratchets; **F2** (Semantic Graph) maps to personal vault lineage; **F3** (Silicon/OS) maps to `m_dev`; **F4** (Physical Anchors) bridges physical and cryptographic custody; **F5** (Ambient Sensors) combines `mu_mesh` (multi-device pullback), `tau_net` (network reference coupling via local Wi-Fi RTT/cellular/GNSS `ID-16,18,28`), and `eps_env` (environmental sensing); **F6** (Sanctuary Liveness) instantiates somatocentric `sigma_bio` (wearable smartwatch PPG/IMU `ID-21,23`); **F7** (Transport/Code) binds channels and manifests; and **F8** (Relational VCs) represents institutional morphisms (`alpha_org`, fiduciary roles, and guardian pullbacks). Wearable and network reference signals strictly obey the `Q_Sanct` zero-egress quotient rule and the `Shield::QuasiPublic` firewall in shopping centres, hospitals, civic spaces, and privately operated public transport.

## **6.1 Identifier Strand Registry Across Nine Functional Families (ID-01 through ID-33)**

| ID | Identifier / Commitment Name | Family & Scope | Persistence & Privacy Posture | Max\_Custody\_bps (Endpoint) | Max\_Natural\_bps (Standalone Human) |
| :---- | :---- | :---- | :---- | :---- | :---- |
| **ID-01** | **Cold Vault Master Root Commitment** | F1: Crypto Key (Global Root) | Offline / Air-gapped pure-PQC ML-DSA-65/87 root (+ SLH-DSA archival seal); never used online directly | 9,500 | 1,000 |
| **ID-02** | **Realm-Pairwise did:qi Sub-Key** | F1: Crypto Key (Per-Origin) | Rotating HKDF-SHAKE256 ML-DSA-65 pure-PQC sub-key; unlinkable across realms (pairing-based BBS+ prohibited) | 7,500 | 500 |
| **ID-03** | **Ratcheted Ephemeral Session Key** | F1: Crypto Key (Per-Window t) | Forward-secret 30s–300s ML-KEM-768 \+ BLAKE3 KDF ratchet | 6,000 | 300 |
| **ID-04** | **Plonky3 M31 RLN Velocity Nullifier** | F1: Crypto Key (Per-Epoch) | Zero-knowledge rate-bounded share; exposes key only if human rate exceeded | 4,000 | 2,200 |
| **ID-05** | **Delegated AgentExecutionVC Key** | F1: Crypto Key (Agent-Scoped) | Bound to parent NaturalPerson or PersonaFicta with expiry & op-cap | 8,000 | 0 (Explicit Agent) |
| **ID-06** | **did:q42 Topological Graph Pointer** | F2: Semantic Graph (q\_hash) | Content-addressed 64-bit pointer into .q42 48-byte NQuin SuperBlock | 5,000 | 0 |
| **ID-07** | **.q42 / .hmc Merkle State Lineage** | F2: Semantic Graph (Vault Epoch) | BLAKE3 Merkle inclusion proof of longitudinal personal vault history | 7,200 | 1,500 |
| **ID-08** | **Epistemic Authoring Style & Graph Delta** | F2: Semantic Graph (Local Audit) | Local zero-egress check of editing rhythm against historical poet journals | 4,500 | 2,800 |
| **ID-09** | **Anvil TPM 2.0 / Secure Enclave Passport** | F3: Silicon & OS (Device Root) | Non-exportable hardware-backed signing key (blinded device-class proof) | 8,500 | 1,200 |
| **ID-10** | **Isolated Micro-VM / mlock Memory Attestation** | F3: Silicon & OS (Process Root) | Android AVF (pKVM/crosvm), Wayland compositor, or mlock page integrity | 7,800 | 800 |
| **ID-11** | **NodeProfile64 Compute/Silicon Timing** | F3: Silicon & OS (Hardware Tier) | Anvil H0–H5 SIMD/GPU/NPU thermal & latency signature (distinguishes consumer silicon from cloud virtual vCPUs) | 5,500 | 1,800 |
| **ID-12** | **FIDO2 / CTAP2 Physical Touch Security Key** | F3: Silicon & OS (External USB/NFC) | Physical capacitive touch on token; legacy P-256 tokens downgraded to local entropy gates co-signed by host ML-DSA, preferring ML-DSA CTAP2.2+ / Anchor128 | 8,800 | 5,200 |
| **ID-13** | **Visual / Printed Anchor128 / Anchor92 Crest** | F4: Physical Anchor (Optical) | QR-free steganographic .emf-calibrated artwork or detachable key card | 7,600 | 4,200 |
| **ID-14** | **3D-Printed / Surface Optical Microstructure PUF** | F4: Physical Anchor (Material) | Unclonable physical micro-facet BRDF glint / subsurface AirCode artifact | 9,000 | 4,800 |
| **ID-15** | **ISO 17049 Tactile / Cold Recovery Shard** | F4: Physical Anchor (Cold Custody) | Physical Braille/tactile plate or cold Shamir/FROST recovery card | 9,200 | 5,000 |
| **ID-16** | **Dual-Band GNSS \+ CB-USRI Spatio-Temporal Proof** | F5: Ambient Sensor (Geodesy) | Blinded Zero-Knowledge coarse light-cone / travel-velocity continuity proof | 4,800 | 2,000 |
| **ID-17** | **Barometric & Micro-Gravimetric Admittance Trend** | F5: Ambient Sensor (Atmospheric) | Co-located pressure / altitude delta curve (dP/dt) across paired user devices | 3,500 | 1,600 |
| **ID-18** | **UWB / BLE Time-of-Flight Proximity Mesh** | F5: Ambient Sensor (Radio ToF) | Centimeter-accurate (\< 1.5m) speed-of-light physical proximity between desktop & pocket mobile vault | 7,500 | 3,800 |
| **ID-19** | **Ambient .qac Room-Impulse / Ultrasonic Echo** | F5: Ambient Sensor (Acoustics) | Ephemeral local acoustic impulse / 18–22 kHz co-presence handshake across user devices (zero raw audio saved) | 6,800 | 3,600 |
| **ID-20** | **Ambient .emf Spectral & Mains-Flicker Phase** | F5: Ambient Sensor (Radiometry) | Shared ambient illumination spectrum & 50/60 Hz optical phase across co-located sensors | 6,200 | 3,200 |
| **ID-21** | **IMU Micro-Tremor, Handling & Gait Signature** | F5: Ambient Sensor (Kinematics) | Local 100–400 Hz accelerometer/gyroscope physiological 8–12 Hz human tremor vs. rigid table/rack mount | 4,200 | 4,600 |
| **ID-22** | **Sphere::Selfhood Revocable Fuzzy-Extractor** | F6: Sanctuary Liveness (Biometric) | Cancelable local helper-data commitment; raw template never stored or transmitted | 8,600 | 5,800 |
| **ID-23** | **Active .emf Subsurface / .qac Liveness Receipt** | F6: Sanctuary Liveness (Physical) | Local hemoglobin/subsurface scattering or vocal tract .qac anti-deepfake proof | 8,400 | 7,800 |
| **ID-24** | **Time-Windowed Human Challenge Oracle (HCO)** | F6: Sanctuary Liveness (Cognitive) | \< 1.5s accessible spatial .10d, tactile, or audio micro-challenge bound to session nonce | 3,000 | 6,800 |
| **ID-25** | **Motor / Cognitive Interaction Cadence Profile** | F6: Sanctuary Liveness (Behavioral) | Fitts's-law pointer trajectories, keystroke dwell/flight entropy, scroll attention | 4,000 | 4,400 |
| **ID-26** | **Mutual QUIC ML-KEM-768 Channel Binding** | F7: Network & Server (Transport) | quinn-proto \>= 0.11.19 post-quantum session binding preventing MITM token replay | 7,000 | 0 |
| **ID-27** | **Signed QECP Binary & Build Manifest Pin** | F7: Network & Server (Code Root) | QECP v2: Pure-PQC ML-DSA-87 \+ SLH-DSA-SHAKE-128f / BLAKE3 binary attestation (legacy Ed25519 disallowed for new signatures after Dec 2027\) | 8,200 | 0 |
| **ID-28** | **Transport Posture Descriptor (Neutrality-Safe)** | F7: Network & Server (Routing) | Distinguishes known hypervisor ASN data-center scraping from consumer/Starlink/Tor/mesh links (zero penalty for CGNAT/Tor) | 2,000 | 500 |
| **ID-29** | **Co-Guardian / Trusted Peer FROST m-of-n Co-Sign** | F8: Relational VC (Fiduciary PQC Threshold) | Live out-of-band PQC co-signature (Shamir/GF(2^256) over ML-KEM \+ multi-sig ML-DSA) from family, colleague, or guardian vault (qrel:\*) | 9,000 | 6,500 |
| **ID-30** | **OrganizationalMandateCredential (W3C VC 2.0)** | F8: Relational VC (PersonaFicta) | Canonical CBOR-LD VC linking employee/contractor to UBO-transparent legal entity \+ Bitstring Status List | 9,200 | 0 (Triggers Class C) |
| **ID-31** | **HumanitarianCommonsVC / Clinical / Judicial VC** | F8: Relational VC (Accredited Role) | Accredited cooperative, school, paramedic/AHPRA clinician, or judicial registrar credential | 9,200 | 0 (Role Scope) |
| **ID-32** | **Signed Phonetic-Sensor Likeness Ribbon** | F2 / F6: Likeness & Provenance (Ribbon) | Time-indexed 64B chained Merkle ribbon (.hmc 0x28) binding IPA visemes, rPPG, and sensor physics to pairwise did:qi | 8,400 | 7,600 |
| **ID-33** | **ODRL Likeness & Voice ConsentLeaseVC** | F8: Relational VC (Likeness Lease) | Machine-readable W3C VC 2.0 / ODRL consent lease governing authorized synthetic dubbing or avatar use | 9,000 | 0 (Licensor Consent Grant) |

# **7\. Sanctuary Biometrics (BIO-01..18), Post-Quantum BioSeal & Sensor-Subset Polymorphism**

## **7.1 Inalienable Biological Endowments (wellfair:BiometricEndowment) & Cancelable LWE BioSeal Invariants**

Grounded in `https://ns.webcivics.net/wellfair#` (`wellfair:InalienableBiometricShape`) and `https://ns.webcivics.net/biosphere#` (`bio:NaturalPersonShape`), biological traits of a living human being are inherent natural endowments—strictly disjoint from `owl:Thing`, `poiesis:PhysicalArtifact`, and vendor-issued credentials:  
**Ephemeral Zero-Retention Capture:** Raw physiological frames (`.emf` `EmfCellRecord64` spectral/camera frames, `.qac` vocal/ultrasonic buffers, PPG/ECG waveforms, IMU streams) exist strictly in `mlock`\-pinned `Sphere::Selfhood` RAM and are zeroized within `< 5 ms` of feature projection (`wellfair:rawTemplateExportPermitted = false`).  
**Relationship-Salted Lattice Fuzzy Extractors (`BioSeal`):** Feature vectors are projected through a context- or relationship-specific salt (`morph_salt`) and quantized via a post-quantum **Learning-With-Errors (LWE) Fuzzy Extractor (`Gen` / `Rep`)** (aligned with ISO/IEC 24745 cancelable biometric templates). Rotating `morph_salt` revokes a projection instantaneously without compromising the person's underlying biology.  
**Any-Subset Graceful Sensor Polymorphism (`SubsetProjectionFunctor`):** Real-world users operate across wildly varying hardware—from a bare desktop keyboard/mouse, to a budget smartphone with a camera \+ flashlight \+ IMU, to a flagship Pixel \+ smartwatch \+ earbuds constellation—and humans experience temporary injuries, laryngitis, cold fingers, disability, or ageing. Therefore, **no single biometric modality is ever mandatory**. Instead, `anvil` enumerates currently reachable physical transducers (`active_transducer_mask`), dynamically selects the viable biometric projections from `BIO-01..BIO-18`, and feeds their independent fixed-point LWE match/liveness scores into the Section 2A.4 cellular sheaf evaluator.

## **7.2 Eighteen-Modality Biometric Spread & Multi-Sensor Interpretation Matrix (BIO-01 through BIO-18)**

*(Note: Confidence ranges below represent illustrative baseline calibration ceilings in fixed-point basis points, dynamically weighted by `anvil` sensor SNR and assistive/accessibility profiles in `wellfair`.)*

| Bio ID | Biometric Modality & Biological Domain | Primary & Fallback Interpreting Sensors (anvil:SensorTransducer) | Physical / Anti-Spoof Liveness Mechanism | BioSeal Feature Projection & Accessibility Fallback | Illustrative Max\_Natural\_bps Range |
| :---- | :---- | :---- | :---- | :---- | :---- |
| **BIO-01** | **Cutaneous Friction-Ridge & Micro-Pore Topology** (Fingerprint / Palm) | Dedicated ultrasonic/capacitive touch sensor; *Fallback:* smartphone macro camera \+ flashlight | Sweat-pore micro-perspiration \+ capacitive dielectric / ultrasonic subsurface dermis echo | Local minutiae spectral spectrum \-\> LWE `BioSeal`; bypassed automatically for amputees, burns, or dermatitis | 5,200 – 6,800 |
| **BIO-02** | **Contact Camera-Flashlight / Wearable Photoplethysmography (PPG)** | Smartwatch multi-LED PPG; *Fallback:* fingertip placed on smartphone rear camera \+ LED torch | Multi-wavelength hemoglobin absorption (`EmfCellRecord64`), dicrotic notch morphology & pulse-rate variability | State-space pulse-morphology embedding \-\> LWE `BioSeal`; works on any phone with camera \+ LED | 5,400 – 7,000 |
| **BIO-03** | **Remote Facial Hemodynamic Pulse-Transit (rPPG)** | Standard RGB webcam, smartphone selfie camera, or NIR sensor (`etalon` WGSL ROI tracker) | Forehead-to-cheek cardiovascular pulse-transit phase lag (`15–45 ms`) & hemoglobin/melanin `.m64` subsurface scattering | Defeats 2D masks, mannequins, and latency-lagged virtual-camera deepfakes (`< 30 ms` active screen-light loop) | 5,800 – 7,600 |
| **BIO-04** | **Electrocardiogram (ECG) & Cardio-Mechanical Ballistocardiography (BCG)** | Smartwatch single-lead ECG electrode; *Fallback:* wrist/pocket high-sensitivity IMU sensing cardiac micro-recoil | Synchronous electrical QRS complex (`ECG`) \-\> mechanical pulse wave (`BCG`/`PPG`) Pulse Transit Time (PTT) | Cross-transducer physiological causality impossible for external synthetic injection to fake across watch \+ phone | 6,400 – 8,200 |
| **BIO-05** | **Craniofacial 3D Morphology & Subsurface Albedo** | Dual-pixel / ToF / structured-light camera; *Fallback:* monocular multi-frame parallax \+ screen-light `.emf` | `.m64` human dermis subsurface scattering vs. silicone/resin/screen pixel emission | Cancelable orthogonal random-projection LWE vector; zero raw face mesh stored | 5,000 – 7,200 |
| **BIO-06** | **Periocular, Iris Texture & Corneal Specular Stokes Glint** | NIR or high-res front camera \+ Aether display border illumination | Curved tear-film corneal Stokes polarization `(Q, U, V)` reflection matching active screen nonce geometry | Works with face coverings/masks; defeats flat monitor/projection replays | 6,000 – 7,800 |
| **BIO-07** | **Oculomotor Saccadic Kinematics & Pupillary Light Reflex** | Front camera / XR eye-tracker observing dynamic `.10d` moving focal target | Involuntary `200–250 ms` smooth-pursuit / micro-saccade dynamics & consensual pupil constriction to luminance delta | Doubles as a zero-touch motor accessibility authentication channel for quadriplegic or speech-impaired users | 5,200 – 7,000 |
| **BIO-08** | **Vocal-Tract Formant Resonance & Articulatory Lip-Sync** | Device microphone array (`.qac`); *Optional:* front camera lip-kinematic cross-correlation | Glottal pulse harmonics, sub-glottal resonance, and `18.5–20 kHz` speaker-to-mic oral-cavity acoustic Doppler | Gracefully disabled/down-weighted during colds, laryngitis, deaf/non-verbal profiles, or noisy transit (`Shield::QuasiPublic`) | 4,800 – 7,200 |
| **BIO-09** | **Bone-Conduction & Skull-Resonance Acoustic Transfer** | Bone-conduction / in-ear ANC earbuds (`PersDev` mic \+ driver) | Internal cranial acoustic transfer function (`H_skull(f)`) measured via imperceptible inner-ear chirp | High-confidence passive continuous authentication while wearing personal earbuds | 5,800 – 7,400 |
| **BIO-10** | **Subcutaneous Vascular Pattern (Finger / Palm / Wrist Vein)** | NIR sensor (`850–940 nm`) on wearable/scanner; *Fallback:* high-exposure red/NIR-sensitive camera | Deoxygenated hemoglobin NIR absorption strictly inside flowing subcutaneous vessels | Internal anatomical feature immune to surface wear or external photography | 6,600 – 8,400 |
| **BIO-11** | **Bipedal Gait Cycle & Multi-Node Heel-Strike Propagation** | Pocket phone 6-axis IMU; *Enhanced:* Watch IMU \+ Phone IMU \+ Earbud IMU (`mu_mesh` sheaf) | Harmonic stride-phase envelope, pelvic/arm-swing coupling, and speed-of-sound skeletal heel-strike impulse lag | Passive background continuity while walking; auto-adapts to wheelchair propulsion or cane/assistive kinematics | 4,400 – 6,400 |
| **BIO-12** | **Neuromuscular Physiological Micro-Tremor (8–12 Hz)** | Any handheld smartphone, controller, stylus, or wearable 100–400 Hz gyroscope/accelerometer | Living human motor-unit firing tremor (`8–12 Hz` band) vs. `0 Hz` server rack / tripod / robotic mount | Instant passive separator between handheld human operation and emulator/rack-farm execution | 4,200 – 5,600 |
| **BIO-13** | **Grip Geometry, Capacitive Hand-Envelope & Touch Pressure** | Smartphone multi-touch capacitive matrix \+ barometer (sealed chassis flex) \+ edge grip sensors | Conductive thumb/palm contact-patch ellipse evolution, finger-pad viscoelastic spread, and grip micro-torque | Passive continuous signal during normal mobile reading or typing | 3,800 – 5,200 |
| **BIO-14** | **Keystroke Dwell/Flight & Pointer Fitts's-Law Trajectory** | Any standard USB/Bluetooth keyboard, trackpad, mouse, or assistive switch (`Mode M3` / `H0` compatible) | Digraph latency distributions, log-normal velocity profiles, and sub-movement corrective micro-jerks | Available even on legacy desktops/browsers lacking cameras, mics, or TPMs | 3,600 – 5,000 |
| **BIO-15** | **Electrodermal Activity (EDA / GSR) & Cutaneous Thermal Gradient** | Smartwatch / ring galvanic skin & NTC/IR temperature sensors | Autonomic sudomotor micro-conductance fluctuations & living core-to-peripheral skin thermal flux (`31–35 °C`) | Optional passive wearable liveness corroborator; note stress spikes can quietly arm duress-protection checks without locking user out | 3,500 – 5,000 |
| **BIO-16** | **auricular / Pinna Acoustic & Optical Morphology** | In-ear canal acoustic reflectance (earbuds) or side-angle smartphone camera during phone-to-ear gesture | Ear-canal standing-wave resonance \+ phone-raise IMU trajectory \+ capacitive proximity trigger | Natural authentication gesture resembling answering a private phone call | 4,800 – 6,400 |
| **BIO-17** | **Stylus / Touch Visuomotor Signature & Sketch Dynamics** | Touchscreen or pen/tablet digitizer (`x, y, pressure, tilt, azimuth, velocity`) | Ballistic motor-program invariants over user-chosen personal glyph/doodle (not static forged ink image) | High-agency creative step-up gesture inside `Poet` and `WellFair` | 4,600 – 6,200 |
| **BIO-18** | **Interactive Cognitive-Perceptual Micro-Response (HCO)** | Screen \+ audio/haptic output \+ any accessible input switch (`< 1.5s` `.10d` spatial or `.qac` prompt) | Human perceptual Gestalt recognition & bounded reaction-time distribution (`180–900 ms`) bound to live cryptographic nonce | Universal accessibility fallback when all physiological transducers are absent or impaired | 5,800 – 7,000 |

## **7.3 Sensor-Availability Polymorphism Across Bare CLI, Laptop, Smartphone & Personal Constellations**

| Available Hardware / Sensor Subset | Viable Active Biometric Projections | Combined Sheaf Natural-Agent Ceiling | Operational Outcome |
| :---- | :---- | :---- | :---- |
| **Bare CLI / Browser H0 (Keyboard/Mouse/Switch only)** | `BIO-14` (Keystroke/Fitts) \+ `BIO-18` (Accessible HCO) \+ `M31 RLN` | `~5,200 – 6,800 bps` (under `ImpairedFacultyCompensation`) | Full Class A Personal Zero-Fee access within physiological rate limits |
| **Standard Laptop (Webcam \+ Mic \+ Keyboard/Trackpad)** | `BIO-03` (rPPG) \+ `BIO-05/06` (`.emf` screen-light glint) \+ `BIO-08` (`.qac`) \+ `BIO-14` | `~7,800 – 8,900 bps` (`T3` Fiduciary Assurance) | Unlocks `Sphere::Selfhood` standard compartments & verified live calls |
| **Single Smartphone (Camera \+ Torch \+ IMU \+ Touch \+ Mic)** | `BIO-01/02` (Torch PPG/Print) \+ `BIO-03/06` \+ `BIO-12/13` (Tremor/Grip) | `~8,400 – 9,300 bps` (`T3–T4` Sanctuary Assurance) | Full offline/online Sanctuary signing & `Anchor128` emergency/custody ops |
| **Personal Constellation (Phone \+ Smartwatch/Earbuds \+ Workstation)** | `BIO-02/04` (Watch PPG/ECG) \+ `BIO-09` (Earbud) \+ `BIO-11/12` (Multi-node IMU sheaf) \+ `UWB ToF` | `~9,200 – 9,950 bps` (`T4` Maximum Asymptotic Assurance) | Seamless zero-prompt background presence ratcheting across `pulse` windows |

# **8\. Walletless Single-Purpose Verification via Zero-Knowledge Q-SPARQL-MM**

## **8.1 Embodied Human Standing vs. The Hardware "Wallet" Dependency Trap**

Conventional "digital wallet" architectures (including mobile EUDI/ISO-18013-5 mDL wallets and hardware crypto wallets) tether a person's legal standing and agency to carrying a charged, unconfiscated, undamaged physical smartphone or security token. If a natural person's phone battery dies, is stolen, is destroyed in a flood/bushfire, or is confiscated at a border—or if a child, elder, or unhoused person does not carry a personal smartphone—their digital rights and access collapse.  
When computing is architected instead as a **digital extension of human rights instruments and the living self** (UDHR Arts. 1, 3, 6, 12, 27; ICCPR Arts. 16, 17; ICESCR Art. 15; CRC; CRPD):

* **Inalienable Embodied Presence:** The living human being (`qdb:NaturalPerson`) carries their own `wellfair:BiometricEndowment` (`BIO-01..BIO-18`) inherently—requiring zero physical "wallet" hardware on their person to prove a narrowly scoped right, authorization, or relationship at an untrusted or community terminal.  
* **Strict Anti-Panopticon Guardrail (Purpose-Bound & Sole-Scope Only):** Traditional "pay-by-palm" or national biometric databases violate human dignity by storing centralized biometric templates and returning a global trackable identifier (`Person_ID`). QualiaDB inverts this completely: **a walletless encounter must prove *only* the boolean or bounded scalar answer to a single, user-consented, purpose-scoped `SPARQL-MM` predicate—revealing zero raw biometrics, zero global `did:qi`, and zero cross-merchant or cross-agency correlation.**

## **8.2 Extending SPARQL-MM to 10D Multimodal Spatio-Temporal & Biometric Media (Q-SPARQL-MM)**

Classical [SPARQL-MM](https://archives.iw3c2.org/www2015/documents/proceedings/companion/p721.pdf) introduced spatio-temporal filter, topological, directional, and Allen's interval algebra (`mf:precedes`, `mf:meets`, `mf:during`, `mf:overlaps`) functions over linked web media fragments, while recent [zero-knowledge SPARQL evaluation](https://zksparql.org/) proves RDF Basic Graph Pattern (BGP) and `FILTER` entailment over committed credential subgraphs without revealing hidden blank-node terms.  
QualiaDB unifies and extends both into **Q-SPARQL-MM (`qmm:*` namespace: `https://ns.civics.au/qualiadb/sparql-mm#`)**, operating directly over `.emf` (`EmfCellRecord64`), `.qac` (spatial/vocal acoustics), `.10d` (kinematic phase-space manifolds), `.m64` (subsurface tissue physics), and 48-byte `NQuin.q42` credential shards:

* **Spatio-Temporal & Causal Liveness Functions (`qmm:temporal*` & `qmm:spatial*`):** Evaluates Allen interval causality (`mf:during`, `mf:precedes` within `< 30 ms` active `.emf` photon-loop round-trip) and `CB-USRI` spatial containment—proving the multimodal biometric stream was captured *live* at the terminal during cryptographic nonce window `N_t`, defeating replay attacks.  
* **Zero-Knowledge Lattice BioSeal Operators (`qmm:zkBioRepMatch` & `qmm:zkLivenessScoreBps`):** Projects ephemeral terminal sensor frames through a **Purpose-Scoped Ephemeral Salt (`salt_p = BLAKE3(purpose_uri || verifier_domain_epoch)`)** into an LWE `BioSeal` witness inside an isolated ephemeral `Anvil` enclave (`mlock` RAM, `< 5 ms` hardware-attested zeroization).  
* **Purpose-Sole Entailment (ASK / Bounded SELECT Only):** A walletless `Q-SPARQL-MM` query is restricted by SHACL (`qmm:PurposeSoleQueryShape`) to `ASK` queries (returning 1 bit: `true`/`false` \+ ZKP proof) or `SELECT` over non-identifying capability tokens (e.g., age threshold met, valid concession/transit entitlement, clinic check-in slot, cooperative food/energy voucher balance, or emergency evacuation entitlement). Queries attempting to project `?personDid`, `?biometricVector`, `?fullName`, or unbounded `*` fail closed before circuit witness generation.

## **8.3 K-Anonymous Shard Pull & Plonky3 Mersenne-31 FRI zk-STARK Pipeline**

How a person with **zero devices in their pocket** authenticates for a specific purpose at a cooperative kiosk, transit gate, hospital desk, library workstation, or peer's device:

14. **Step 1 — Ephemeral Attested Terminal Capture (Anvil Clean-Room Enclave):** The person approaches an `Anvil`\-attested terminal (e.g., `Basecamp: RERSS` community kiosk, hospital triage tablet, or cooperative POS). The terminal displays the **Plain-Language Purpose Prompt** (e.g., *"Verify eligibility for Community Grounds hot-shower & microgrid credit — nothing else will be checked or stored"*). Upon deliberate human gesture \+ optional short **Personal Locality Cue** (e.g., a memorable 4-symbol/word shard prefix or town/ring hint so the terminal does not scan global space), the terminal captures an ephemeral `.emf`/`.qac`/PPG observation (`BIO-02/03/06/08`) in `mlock` RAM and zeroizes raw frames in `< 5 ms`.  
15. **Step 2 — K-Anonymous Decentralized .q42 Shard Pull (k \>= 1,024):** Using the 12-bit locality/cue prefix (identical to the `/public/shards/{000..fff}.q42` read-only `mmap` shards in Visual Anchor Spec §7.2), the terminal fetches the K-anonymous encrypted helper-syndrome & blinded credential-commitment shard over `qualia-qdnf` / CDN. Because `k >= 1,024` entries share the shard and all entries are indistinguishable LWE ciphertexts, the network learns zero information about *who* is at the terminal.  
16. **Step 3 — Local Witness Synthesis & Q-SPARQL-MM Plonky3 M31 STARK Proof:** Inside the ephemeral 42 MiB `SlgArena`, the prover:  
    \* Reconstructs the ephemeral witness `w_bio` via LWE `BioSeal::Rep(obs_features, helper_syndrome)` without writing any persistent key to disk;  
    \* Evaluates the purpose-specific `Q-SPARQL-MMASK` query joining (a) the live multimodal spatiotemporal liveness graph (`.emf`/`.qac` Allen interval match to `N_t`), (b) the `BioSeal` witness binding to the blinded W3C VC 2.0 / `.q42` capability nquins, and (c) the `cml:ContextEnvelope` purpose constraint (`odrl:purpose == <SpecificPurposeURI>`);  
    \* Emits a compact post-quantum **Plonky3 Mersenne-31 (`2^31 - 1`) BLAKE3 FRI zk-STARK proof** (`~18–42 KiB`, zero trusted setup, `#![no_std]` pure Rust) \+ a **Purpose-Scoped M31 Epoch Nullifier**:  
    `nullifier_p = Poseidon2_M31(w_bio_secret, purpose_uri, epoch_window)`  
    (*This nullifier prevents double-claiming a ration, ticket, or vote within `epoch_window` while remaining algebraically unlinkable to any other purpose `purpose_uri'` or any other day's epoch\!*)  
17. **Step 4 — Instant Enclave Wipe:** The ephemeral `SlgArena` and `w_bio` witness pages are overwritten via `zeroize` immediately after the zk-STARK proof bytes are emitted. Even if the terminal is seized seconds later, zero keys, zero wallet state, and zero biometric templates exist on it.

## **8.4 Normative Q-SPARQL-MM Purpose-Sole ASK Query & Anti-Dragnet SHACL Firewall**

```
PREFIX rdf:      <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
PREFIX odrl:     <http://www.w3.org/ns/odrl/2/>
PREFIX mf:       <http://linkedmultimedia.org/sparql-mm/ns/2.0.0/function#>
PREFIX cml:      <https://ns.webcivics.net/cml#>
PREFIX wellfair: <https://ns.webcivics.net/wellfair#>
PREFIX qmm:      <https://ns.civics.au/qualiadb/sparql-mm#>
PREFIX qcred:    <https://ns.civics.au/qualiadb/credentials#>

# Walletless Zero-Knowledge ASK Query:
# Proves SOLELY that the live human at the terminal holds an active, unrevoked
# statutory/cooperative entitlement for ?targetPurpose during ?nonceInterval,
# without disclosing did:qi, name, date of birth, or biometric vector.
ASK WHERE {
    # 1. Multimodal Spatio-Temporal Liveness (SPARQL-MM Allen Interval + EMF/QAC Physics)
    ?captureStream a qmm:EphemeralMultimodalCapture ;
                   qmm:capturedDuringNonce ?nonceInterval ;
                   qmm:emfSubsurfaceLivenessBps ?liveBps ;
                   qmm:responseInterval ?respInterval .
    FILTER ( mf:during(?respInterval, ?nonceInterval) && ?liveBps >= 7000 )

    # 2. Private Witness Join (Hidden Blank Node _:principal — Never Projected!)
    _:principal a wellfair:NaturalPerson ;
                qmm:passesLweBioSealRep ( ?captureStream ?kAnonShardEntry ) ;
                qcred:holdsBlindedEntitlement ?entitlement .

    # 3. Sole-Purpose & Non-Revocation Entailment
    ?entitlement odrl:purpose <https://ns.civics.au/purposes/RegionalTransitConcession> ;
                 qcred:statusBitRevoked false ;
                 qcred:validEpoch ?epoch .
    FILTER ( ?epoch >= ?currentEpoch && qmm:notDuressTripped(?captureStream) )
}
```

**SHACL Anti-Surveillance Query Firewall (`qmm:PurposeSoleQueryShape`):**

* Rejects any `Q-SPARQL-MM` query lacking an explicit, registered `odrl:purpose` IRI (blocking open-ended "who is this person?" biometric Dragnet/1:N identification queries).  
* Rejects any query whose projection clause exports subject identifiers (`did:qi`, `did:q42`), raw literal demographics, or cross-purpose correlation handles.  
* **Enforces Duress Parity in Walletless Mode:** A subtle user-chosen **Duress Gesture** during terminal capture (e.g., holding left-hand finger on torch PPG instead of right, or blinking a preset cadence during `.emf` gaze capture `BIO-07`) causes the ZKP circuit to deterministically evaluate against `SanctuaryDuressVault` decoy entitlements—protecting a coerced person even when they carry no wallet.

# **9\. Personal Likeness Custody, Phonetic-Viseme Provenance Ribbon & Deepfake Resilience**

## **9.1 Personal Likeness as an Inalienable Human Extension (Beyond Device-Key C2PA Metadata)**

Mainstream provenance frameworks (such as C2PA Content Credentials 2.3/2.4 and corporate platform watermarks deployed ahead of EU AI Act Article 50 deadlines in late 2026\) certify *which device or vendor software touched a file*, yet suffer from four structural gaps when protecting living human beings:  
**1\. Metadata Stripping & Transcoding Loss:** Sidecar manifests and JPEG/MP4 header boxes are routinely stripped by social platforms, messaging apps, screenshots, or analog re-recording.  
**2\. Device Key \!= Subject Consent:** Any attacker holding a valid camera or editing key can record, splice, or retalk another person's face or voice and wrap it in a syntactically valid C2PA signature without the depicted person's authorization.  
**3\. Retalking & Selective Micro-Splicing ("Semantic Quote Twisting"):** Modern 2026–2027 audio-visual retalking models modify only a 400 ms mouth region and swap two phonemes (e.g., changing *"I do **not** consent"* to *"I **do** consent"*, or *"sell"* to *"hold"*) while preserving the rest of the authentic 4K video and ambient background.  
**4\. Classical Signature Obsolescence:** Pre-quantum ECDSA manifests face long-term cryptographic deprecation over multi-decade archival lifespans.

Within QualiaDB, Webizen, `WellFair`, `Poet`, `Etalon`, and `hmc-kit`, a natural person's **Likeness (`wellfair:PersonalLikeness` — encompassing facial/bodily appearance, vocal timbre, kinematic gait/gesture signature, and articulatory speech patterns)** is modeled as an **inalienable extension of `qdb:NaturalPerson`** (strictly disjoint from `owl:Thing`, never assignable as corporate chattel, and governed by explicit revocable ODRL 2.2 consent leases under UDHR Art. 12 & 27(2) and ICCPR Art. 17 & 19).

## **9.2 Seven-Medium Likeness Coverage & Native Container Binding Matrix (M-MED-1..7)**

Because likeness misrepresentation spans multiple **media** (plural of medium), protection links `BioSeal` commitments, physical transducer telemetry, and phonetic transcripts across seven distinct media classes:

| Media Class | Native QualiaDB / Webizen Container & Substrate | Likeness Representation & Embedded Signal Carrier | Misrepresentation / Deepfake Vector Mitigated |
| :---- | :---- | :---- | :---- |
| **M-MED-1: Still Photography & Radiometric Captures** | `.hmc` (Field Capture `0x01..0x08`) \+ `.emf` (`EmfCellRecord64`) | Profile B `CA-Polar(256, 112)` (`Anchor92`) JND-weighted wavelet watermark \+ Bayer/spectral `.emf` dermal subsurface-scattering & lens PRNU/IMU pose hash | Non-consensual face-swapping, synthetic "nudification" / intimate image abuse, fabricated news photographs |
| **M-MED-2: Linear & Streaming Video** | `.hmc` video streams \+ `.emf` \+ `.qac` synchronized tracks | Rolling 1–3s epoch `Anchor92` temporal `f16` LLR watermark coupled to rPPG facial pulse-transit phase (`BIO-03`) & corneal Stokes glint (`BIO-06`) | Real-time virtual-camera face-swaps, 400 ms mouth-region retalking splices, frame-deletion context manipulation |
| **M-MED-3: Spoken Voice, Telephony, Podcasts & Oral Chronicles** | `.qac` (Qualia Acoustic Container) \+ time-aligned `.q42` phonetic graph | Psychoacoustic phase-slot `CA-Polar` watermark \+ glottal pulse/formant tract invariants (`BIO-08`) \+ cryptographically bound IPA phonetic transcript | CFO/family emergency voice-clone wire scams, fabricated leaked audio clips, selective word-drop audio editing |
| **M-MED-4: Live Videoconferencing, Telehealth & Broadcasts** | Webizen native `pulse` \+ WebRTC overlay (`Aether` Trust HUD) | Active `< 30 ms.emf` screen-light photon loop \+ bilateral `BioSeal` social trust handshake \+ live phonetic-viseme streaming commitment | Live executive/witness/clinician impersonation on Zoom, Meet, Teams, or telehealth consultations |
| **M-MED-5: 3D / 10D Spatial Avatars, Digital Twins & Volumetric Performance** | `.10d` v2 (`HOLO 0x0306`, `SDFB 0x0307`, `SKL2`) \+ `.m64` \+ `.vibe` | `Anchor128` (`RS(64,32)`) `S1` SDFB / topological manifold seal \+ `SKL2` kinematic gait/gesture `BioSeal` authorization lease (`odrl:Consent`) | Unauthorized 3D avatar puppeteering in virtual worlds/games, synthetic crowd/actor replacement without actor royalties |
| **M-MED-6: Written, Diplomatic & Legal Quotations / Transcripts** | `.hmc` v1.1 (`0x10..0x14` archival), `Poet` CML documents, `.qar` (`SLH-DSA`) | Typographic micro-kerning `Anchor92` (survives print/photocopy) \+ bitemporal `.q42NQuin` quote-to-phoneme Merkle pointer | Misattributed quotes, fabricated affidavits/press statements, out-of-context truncated citations |
| **M-MED-7: Synthetic / AI-Assisted Translation, Dubbing & Accessibility Media** | `Synth.hmc` \+ `.p64` voice/viseme adapter \+ `prov:wasDerivedFrom` | Mandatory ODRL `ConsentLeaseVC` from the living speaker \+ machine-readable `qmed:AuthorizedSyntheticTranslation` crest & original-speech sidecar | Unconsented voice cloning into foreign languages that alters the speaker's meaning, tone, or political/scientific stance |

## **9.3 Four-Plane Cryptographic Coupling: Silicon Telemetry, rPPG Kinematics, IPA Visemes & Anchor92 Watermarks**

To make authentic human expressions resilient against subtle retalking, word-splicing, and out-of-context cropping—even after lossy social-media re-encoding—QualiaDB binds **four interdependent physical and linguistic planes** into a single time-indexed **Phonetic-Sensor Likeness Merkle Ribbon (`PhoneticLikenessRibbon`, `.hmcstream_id = 0x28`)**:

1\. **Plane 1 — Hardware & Physical Sensor Co-Capture (`Anvil` \+ `hmc-core`):** At capture time (pinned to monotonic hardware nanoseconds `ELAPSED_REALTIME_NANOS`), `Anvil` attests the physical MIPI/USB camera and microphone bus (`NodeProfile64`), Dual-Band GNSS / `CB-USRI` coarse spacetime envelope, 6-axis IMU hand micro-tremor (`8–12 Hz`, `BIO-12`) matching optical image-stabilization motion vectors, ambient 50/60 Hz `.emf` mains-flicker phase, and local barometric/acoustic room impulse (`RT_60`). A synthetic generator or virtual-camera cable lacks coherent multi-transducer physical cross-covariances.

2\. **Plane 2 — Physiological Likeness & Co-Articulation Kinematics (`Etalon` \+ `WellFair`):** Tracks continuous facial hemodynamic rPPG pulse waves (`BIO-03`), dermal `.m64` hemoglobin/melanin subsurface scattering, and 3D articulatory facial landmarks (inter-lip aperture, jaw angle, velopharyngeal/nasal resonance, and breathing micro-pauses).

3\. **Plane 3 — Time-Aligned Multi-Script Phonetic, Viseme & Prosodic Transcript (`.qac` \+ `.q42` Spatio-Temporal Linguistics):** Every spoken utterance is segmented locally into **10–40 ms phoneme-viseme-prosody tuples** encoded as compact 48-byte `NQuin` / binary `.hmc0x28` records:  
\* **Phonetic Representation:** International Phonetic Alphabet (`IPA`) phoneme token \+ mother-tongue orthographic span (supporting non-Anglocentric tonal, click, Indigenous, and poly-lingual speech without flattening accents into lossy ASCII text).  
\* **Mandatory Articulatory Viseme Invariant:** Maps each phoneme to physical vocal-tract/mouth boundary conditions—for example, bilabial plosives and nasals (`/m/`, `/b/`, `/p/`) require **complete bilabial lip closure** (`aperture_mm == 0` within co-articulatory tolerance), labiodentals (`/f/`, `/v/`) require upper-incisor-to-lower-lip contact, and rounded vowels (`/uː/`, `/oʊ/`) enforce commissure narrowing.  
\* **Prosodic & Paralinguistic Contour:** Fundamental pitch contour (`F0` in fixed-point milli-Hertz), energy envelope (`dBFS`), speech rate, and inhalation/glottal-stop markers—preserving whether a sentence was spoken as a sincere statement, a question, or quoted irony.

4\. **Plane 4 — Sliding-Window Cross-Modal Merkle Seal & In-Band `Anchor92` Embedding:** For every rolling **200 ms speech/video frame group**`k`, the capture pipeline computes a chained BLAKE3 digest:  
`H_k = BLAKE3(H_{k-1} || SensorTelemetryHash_k || BioSealLikenessCommit_k || IPA_PhonemeVisemeProsody_k || ContextCML_k)`  
Checkpoint digests are signed by the speaker's pairwise `ML-DSA-65did:qi` key (and archived long-term in `SLH-DSA.qar` capsules), while rolling `Anchor92` (`CA-Polar(256, 112)`) watermarks embed the shard pointer \+ rolling transcript-integrity tag directly into mid-frequency visual wavelets and `.qac` psychoacoustic phase slots.  
\* **Result Against Retalking & Quote Splicing:** If an adversary deletes the word *"not"* (`320 ms`), swaps `/b/` for `/d/`, or replaces a 2-second audio phrase via neural voice cloning: (a) the chained `H_{k-1} -> H_k` BLAKE3 timeline breaks at the exact millisecond boundary, (b) the surviving `Anchor92` watermark in adjacent frames exposes the missing sequence index, and (c) inbound `Etalon` forensic screening flags the phoneme-viseme articulatory violation (e.g., `/m/` audio occurring during open-mouth frames) and rPPG phase discontinuity.

## **9.4 Dual-Shield Outbound Provenance, Inbound Forensic Screening & Demographic Fairness Calibration**

**Outbound Self-Authenticating Provenance (Speaker-Controlled):** When a natural person publishes a speech, journalism report, lecture, clinical note, or creative performance via `Poet` or `webizen-mobile`, they attach their signed `PhoneticLikenessRibbon` \+ ODRL `LikenessUsagePolicy` (e.g., `odrl:prohibition` on AI voice/face training harvesting; `odrl:duty` requiring intact phonetic context when excerpted). Even if X/TikTok/WhatsApp strips outer file headers, any viewer's Webizen Navigator recovers the `Anchor92` in-band payload from the pixels/audio, resolves the 12-bit K-anonymous `.q42` shard, and verifies the exact spoken IPA phonetic transcript against the video.

**Inbound Forensic Screening (Unmarked & Adversarial External Media):** Because attackers generate deepfakes on external tools that emit no provenance, `etalon-sense` and `qualia-audio` run an ensemble **Inbound Physics & Phonetic Consistency Evaluator** over unmarked media: checking bilabial/viseme closure vs. phoneme stream, counterfactual mouth-frame temporal consistency, vocal-tract anatomical formant plausibility across 8 kHz telephony and 48 kHz studio codecs, `.emf` subsurface skin consistency, and optional **Person-of-Interest (POI) `BioSeal` Reference Matching** (allowing a targeted victim or public figure to prove mathematically using their own Sanctuary vault reference that a viral clip violates their true craniofacial/vocal invariants—without publishing raw biometric templates).

**Demographic & Mother-Tongue Calibration Guardrail:** Detector thresholds are calibrated across diverse skin tones (ITA cutaneous melanin strata in `.m64`), non-English tonal/phonetic inventories, neurodivergent prosody, deaf/dysarthric speech profiles, and ageing vocal cords to avoid discriminatory false-positive "deepfake" flags against marginalized speakers.

## **9.5 Zero-Copy \#\!\[no\_std\] Phonetic-Sensor Likeness Record (PhoneticLikenessFrame64)**

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// transitioning to https://github.com/mediaprophet/license (free for natural persons).

/// 64-byte zero-copy #![no_std] phonetic-viseme-sensor binding record (.hmc stream_id = 0x28).
/// Links IPA phoneme/prosody spans directly to physical sensor & BioSeal likeness hashes.
#[repr(C, align(8))]
pub struct PhoneticLikenessFrame64 {
    pub prev_chain_digest_trunc128: LeU128,   // 0x00: Chained BLAKE3_128(H_{k-1}) preventing word deletion/splicing
    pub sensor_and_bio_commit128: LeU128,     // 0x10: BLAKE3_128(Anvil NP64 || IMU/EMF/rPPG || salted BioSeal receipt)
    pub t_start_offset_us: u64,               // 0x20: Monotonic microsecond offset from container epoch
    pub duration_us: u32,                     // 0x28: Phoneme / viseme / silence duration in microseconds
    pub ipa_phoneme_qhash32: u32,             // 0x2C: Q42LEX token for IPA phoneme / suprasegmental cluster
    pub viseme_aperture_and_class: u16,       // 0x30: Bits 0..5: articulatory viseme class; Bits 6..15: lip aperture (0.1mm)
    pub pitch_f0_hz_x10: u16,                 // 0x32: Fixed-point fundamental frequency (e.g., 1450 = 145.0 Hz)
    pub energy_and_prosody_flags: u16,        // 0x34: Signed Q8 energy envelope + breath/glottal/irony prosody flags
    pub av_sync_consistency_bps: u16,         // 0x36: 0..=10_000 measured phoneme-to-viseme & rPPG coherence
    pub transcript_orthographic_ref: u64,     // 0x38: 64-bit did:q42 pointer to diplomatic multi-script text span (64B total)
}

const _: () = assert!(core::mem::size_of::<PhoneticLikenessFrame64>() == 64);
const _: () = assert!(core::mem::align_of::<PhoneticLikenessFrame64>() == 8);
```

# **10\. Continuous Presence Lifecycle: Passive Constellation Continuity vs. Active Volition**

## **10.1 Replacing Point-in-Time Login with Continuous Passive Continuity & Active Volitional Gates**

Legacy authentication treats login as a one-off gate (`t = 0`): once unlocked, a session token or unlocked desktop remains open to shoulder-surfers, walk-away opportunistic access, or background agent hijacking until a crude idle timer expires—or worse, interrupts the human every few minutes with intrusive MFA popups.

QualiaDB and Webizen replace point-in-time login with **Persistent Presence Management (`qauth:PersistentPresenceEngine`)**, separating authentication signals into two complementary operational modalities:  
\* **Passive Modality (`qauth:Modality_Passive` — Zero-Interruption Background Continuity):** Continuously and silently maintains or decays `bel_natural_bps` and `bel_intended_principal_bps` across rolling epochs (`Delta_t = 1s..30s`) using ambient personal-constellation proximity (`mu_mesh`), keyboard/pointer kinematics, and strictly user-consented local camera/microphone physical presence cues—requiring **zero deliberate user interruption** while seated or holding their device.  
\* **Active Modality (`qauth:Modality_Active` — Deliberate Volitional Intent & Step-Up):** Requires an explicit, conscious, non-accidental human act (e.g., cold-boot passphrase/BioSeal unlock, physical `Anchor128` crest presentation, capacitive FIDO2/CTAP2 touch, `< 1.5s` accessible HCO solve, or explicit `<FiduciaryConsentOverlay/>` sign-off). Active modality is mandatory whenever **causal volitional intent** must be proven—because *being physically seated in front of a laptop proves presence, NOT consent to wire funds, switch into a corporate `Class C` mandate, or unseal `COMP-07`*.

## **10.2 Multi-Device Workstation Constellation Sheaf (Laptop \+ Phone \+ Smartwatch \+ Optical/Acoustic Co-Presence)**

When a natural person works at a `webizen-desktop` laptop (`PersDev_Laptop`, Profile H2–H4) with a paired pocket/desk smartphone (`PersDev_Phone`) and worn smartwatch (`PersDev_Watch`), `Anvil` and `Etalon` orchestrate four passive sub-streams into a unified cellular sheaf (Section 2A.4) alongside active step-up triggers:

| Sub-Stream & Modality | Participating Transducers (PersDev Stalks) | Passive Signal Evaluated Locally (mlock RAM, \< 5 ms Raw Wipe) | Security Threat Defeated & Confidence Role |
| :---- | :---- | :---- | :---- |
| **1\. Passive Constellation Proximity (`mu_mesh` Radio & Atmospheric Sheaf)** | Laptop \<-\> Phone \<-\> Watch (`UWB ToF ID-18`, `BLE 5.4/6.0 Channel Sounding`, `LAN :4242`, shared barometer `dP/dt ID-17`) | Verifies watch is *on-wrist* (continuous skin-contact PPG/thermal `BIO-02/15`) AND within `< 0.8–1.5 m` of laptop keyboard, with phone within `< 2.5 m` sharing room pressure slope. | **Defeats Walk-Away & Stolen-Laptop Access:** Leaving the phone on the desk while walking away wearing the watch immediately drops the Watch\<-\>Laptop UWB/Channel-Sounding edge, clamping session assurance within `< 2–3 seconds`. |
| **2\. Passive Visual Presence (`.emf` Camera ROI \+ rPPG \+ Gaze Envelope)** | Laptop webcam / IR sensor (`BIO-03` rPPG, `BIO-05/06` craniofacial/corneal Stokes glint, `BIO-07` gaze vector) | Low-duty-cycle WGSL compute pass verifies: (a) intended custodian's cancelable LWE `BioSeal` craniofacial/periocular match, (b) live cardiovascular rPPG pulse-transit \+ screen-light corneal reflection (defeating propped-up photos), and (c) **Multi-Face / Shoulder-Surfer Detection**. | **Defeats "Unlocked Laptop \+ Walked Away" & Shoulder Surfing:** Confirms the *specific* person is still seated at the screen (not a colleague sitting down at an unlocked desk); optionally blurs sensitive `Sphere::Selfhood` overlays when an unknown second face enters the camera FOV. |
| **3\. Passive Acoustic & Ultrasonic Co-Presence (`.qac` Mic \+ Speaker/Watch)** | Laptop mic array \+ speaker \+ Phone/Watch mic (`ID-19.qac` room impulse & `18.5–21 kHz` inaudible chirp, `BIO-08` opportunistic voice) | Matches room acoustic reverberation (`RT_60`) and near-field ultrasonic Doppler hand/chest motion at keyboard distance; opportunistically corroborates speaker vocal-tract formants (`BIO-08`) only *when the user speaks* (e.g., on a call or voice command). | **Defeats Remote KVM / Relay & Silent Desk-Swap:** Proves physical acoustic co-location in the same room air volume with zero raw audio recording or disk/network persistence. |
| **4\. Passive Somatic & Input Kinematics (`sigma_bio` Motor Stream)** | Laptop keyboard/trackpad (`BIO-14`) coupled to Watch wrist IMU (`BIO-11/12`) | Cross-correlates laptop keystroke-impact timestamps with micro-acceleration typing impulses registered on the user's smartwatch wrist IMU (`||delta s||_1` sheaf edge\!). | **Defeats Co-Resident Background Malware / Injection:** A local rogue script or remote VNC session injecting synthetic keystrokes/clicks produces *zero* correlated wrist-IMU typing impulses on the user's watch—triggering an immediate `H^1` coboundary anomaly\! |
| **5\. Active Volitional Step-Up (`Modality_Active` Causal Gate)** | `<FiduciaryConsentOverlay/>`, `Anchor128` scan (`ID-13`), physical touch key (`ID-12`), `< 1.5s` HCO (`BIO-18`), or deliberate visuomotor glyph (`BIO-17`) | Requires explicit intentional action bound to the exact transaction/compartment digest (`ActionDigest`). | **Prevents Passive "Presence-to-Consent" Abuse:** Ensures a background `.vibe` app or web request cannot silently treat "user is looking at webcam" as authorization to transfer funds, export `Sphere::Selfhood` data, or sign a legal contract. |

## **10.3 Six-State Presence & Walk-Away Lifecycle (S0 ColdSealed \-\> S5 ZeroizedLockdown)**

To balance calm computing (`GAP-06`), battery/off-grid solar budgets, and rapid physical security, `qualia-authority` drives a deterministic six-state lifecycle on interactive endpoints:

```
[S0: ColdSealedVault] ──(Active Bootstrap: Passphrase/Anchor128 + BioSeal + Silicon)──► [S1: AnchoredActivePresence (T3/T4)]
         ▲                                                                                      │           ▲
         │                                                  (Idle input, passive Watch+Cam      │           │ (Keystroke + Watch IMU
         │                                                   sheaf still coherent < 1.5m)       ▼           │  or gaze resumes)
         │                                                                             [S2: AmbientSeatedContinuity (T3)]
         │                                                                                      │
         │                                         ┌──(Unknown 2nd face in Cam FOV)─────────────┼──► [S3: ShoulderSurfPrivacyVeil]
         │                                         │                                            │     (Auto-blurs Sanctuary panes)
         │                                         │  (Cam face lost OR Watch UWB > 2.5m        ▼
         │                                         │   for > 3s: Walk-Away Detected)   [S4: TetheredGraceHold (T1, 5–30s)]
         │                                         │                                    (UI locked & mlock keys paused;
         │                                         │                                     instant passive/quick resume if
         │                                         │                                     same Watch+Face returns < 15s)
         │                                         ▼                                            │
         └──────(Watch wrist-off, H^1 spoof spike, duress, or grace timeout > 30s)──────────────┴──► [S5: ZeroizedLockdown -> S0]
```

## **10.4 Opt-In Sensor Honesty, Anti-Bossware Quarantine & Off-Grid Solar Power Duty-Cycling (Tiers P0–P2)**

Continuous camera and microphone sensing can easily degenerate into creepy workplace surveillance or drain laptop/off-grid batteries unless governed by hard hardware and fiduciary constraints:  
1\. **Explicit Per-Sensor User Opt-In & Hardware LED Honesty (`APP-REQ-07`):** Passive camera (`.emf`) and passive microphone (`.qac`) presence sensing are **strictly opt-in per `EnvRealm`** inside `WellFair` (e.g., a user may enable passive Watch UWB \+ keystroke-IMU correlation everywhere, enable passive camera gaze/shoulder-surf guard in cafes/`CommercialPublic`, and disable passive mic completely). Whenever optical or acoustic transducers sample, hardware/Aether chrome displays a calm, truthful local-only Sanctuary indicator—and `wellfair:rawTemplateExportPermitted = false` guarantees frames are zeroized in `< 5 ms` inside `mlock` RAM.  
2\. **Strictly Local Zero-Boss-Telemetry Invariant:** When switched into an employer's `Class C` (`OrganizationalMandateCredential`) `aura` hat, the employer receives **only** the quantized `AuthBraidAssessment` assurance tier (`T0–T4` / `bel_natural_bps`)—**never** webcam attention-tracking scores, bathroom-break logs, gaze heatmaps, or keystroke counts (`qqualia:extractsBehavioralScoreFromQualia` SHACL prohibition, Lexicon §6.1 Shape 2A\!).  
3\. **Power- & Solar-Aware Sensor Duty-Cycling (`Anvil` Energy Envelope):** Instead of running a 60 FPS webcam neural network continuously (burning 4–8W), `Anvil` tiers passive sensing by power cost:  
\* *Tier P0 (\< 5 mW continuous):* BLE/UWB proximity beacons \+ keyboard/mouse cadence \+ Watch wrist-contact & typing-IMU correlation;  
\* *Tier P1 (\~50–150 mW event/interval burst):* Single-frame/short-burst `.emf` camera ROI presence & rPPG check triggered only every `10–30 seconds` when keyboard is idle, or upon barometer/UWB distance shift, or before high-tier vault reads;  
\* *Off-Grid Low-SOC Conservation (BatteryConservation \< 40% SOC):* Automatically drops continuous camera/ultrasonic polling in favor of Watch UWB \+ keystroke-IMU correlation (`Tier P0`), stepping up to a 1-second camera/touch check only on demand.

## **10.5 Zero-Copy \#\!\[no\_std\] Continuous Presence Window State (PersistentPresenceState64)**

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// transitioning to https://github.com/mediaprophet/license (free for natural persons).

/// 64-byte zero-copy #![no_std] continuous presence tracker maintained in mlock RAM by qualia-authority.
/// Tracks passive vs. active assurance separately so passive presence never counterfeits active consent.
#[repr(C, align(8))]
pub struct PersistentPresenceState64 {
    pub last_active_volition_ns: u64,         // 0x00: Monotonic timestamp of last deliberate active auth/consent act
    pub last_passive_sheaf_tick_ns: u64,      // 0x08: Monotonic timestamp of latest coherent passive sensor tick
    pub passive_continuity_bps: u32,          // 0x10: 0..=10_000 continuous seated/held presence belief mass
    pub active_volition_freshness_bps: u32,   // 0x14: 0..=10_000 decayed belief of explicit intentional authorization
    pub keystroke_watch_imu_coherence_bps: u16,// 0x18: Cross-device typing-impulse sheaf match (defeats script injection)
    pub constellation_uwb_dist_cm: u16,       // 0x1A: Nearest on-wrist/pocket paired personal device distance in cm
    pub passive_sensor_opt_in_mask: u16,      // 0x1C: User-consented passive channels (UWB, IMU, CamROI, QacEcho)
    pub duty_cycle_power_profile: u8,         // 0x1E: 0x00=P0_UltraLowMw, 0x01=P1_BurstOptical, 0x02=P2_HighSecurity
    pub lifecycle_state: u8,                  // 0x1F: S0=ColdSealed .. S3=ShoulderSurfVeil, S4=GraceHold, S5=Zeroized
    pub detected_fov_face_count: u8,          // 0x20: 0=EmptyDesk, 1=CustodianOnly, >=2=PotentialShoulderSurfer
    pub watch_wrist_contact_verified: u8,     // 0x21: 0x01 if wearable reports uninterrupted skin/PPG contact since unlock
    pub reserved_pad: [u8; 6],                // 0x22: Explicit zeroed alignment padding
    pub anchored_action_digest_trunc128: LeU128, // 0x28: Bound digest of last active consent target (zero if passive-only)
    pub presence_chain_mac64: u64,            // 0x38: Rolling BLAKE3-MAC64 over state transitions (64B total)
}

const _: () = assert!(core::mem::size_of::<PersistentPresenceState64>() == 64);
const _: () = assert!(core::mem::align_of::<PersistentPresenceState64>() == 8);
```

# **11\. Cross-Strand Correlation Algebra & \#\!\[no\_std\] Braid Assessment Envelope**

## **11.1 Common-Mode Compromise Discounting vs. Orthogonal Multi-Device Synergy**

In naive multi-factor scoring, adding three identifiers simply sums their weights. In real systems, **correlation structure determines real security and natural-agent certainty**:  
**Positive Failure Correlation (Common-Mode Redundancy, `rho_fail > 0`):** If `ID-02` (`did:qi` software key), `ID-03` (session ratchet), and `ID-08` (local journal delta) all execute inside the same unisolated OS user account, a single malware process or LLM agent harness sitting in that user space controls all three simultaneously. Their marginal natural-agent boost must be **heavily discounted (sub-additive)**.  
**Orthogonal Physical & Cross-Device Independence (`rho_fail -> 0`, Ambient Match `+`):** If a desktop workstation (`ID-09` TPM) is paired with a physically separate pocket smartphone (`ID-10` Android AVF micro-VM) proven co-located within 1.2 meters via UWB Time-of-Flight (`ID-18`), sharing identical ambient 50 Hz `.emf` optical flicker phase (`ID-20`) and barometric `dP/dt` micro-trends (`ID-17`), while the smartphone's IMU registers natural physiological hand tremor (`ID-21`) during an `Anchor128` scan (`ID-13`), an attacker or remote bot farm cannot forge the combined state without physically occupying the user's room and holding their hardware. Correlation applies a **super-additive synergy bonus**.  
**Negative / Contradictory Correlation (Conflict Mass `K` Penalty):** If two presented signals contradict physical or physiological invariants (e.g., impossible `CB-USRI` travel speed between sessions, or a claimed interactive human session exhibiting zero-variance 2ms query intervals), conflict mass spikes `bel_non_natural_bps` or `bel_anomaly_or_coercion_bps`.

## **11.2 Deterministic Fixed-Point Dempster-Shafer & Sheaf Fusion Formula (\#\!\[no\_std\])**

Within `qualia-authority`, effective belief updates are computed over active strand pairs `(i, j)` in fixed-point integer basis points (`B = 10_000`):

1\. **Common-Mode Discounted Marginal Weight:** For a new identifier `i` sharing execution domain `D` with already-evaluated identifiers, its effective contribution `w_eff(i)` is discounted by domain saturation factor `lambda_D` (`0..=10_000 bps`):  
`w_eff_bps(i) = (w_base_bps(i) * (10_000 - max_j_in_D(rho_common_bps(i, j)))) / 10_000`

2\. **Cross-Domain Physical Co-Presence Synergy (`Synergy_bps`):** When two identifiers reside in disjoint hardware custody boundaries (`D_a != D_b`) AND pass a physical/spatio-temporal correlation predicate `Corr(i, j)` within tolerance `epsilon`, a bounded synergy term `S_ij_bps` is injected prior to Dempster-Shafer normalization:  
`bel_combined_bps = B - (((B - w_eff_bps(i)) * (B - w_eff_bps(j))) / B) + S_ij_bps` (clamped to `<= 9,950 bps`; asymptotic ceiling ensures no computational certainty ever claims infallible `10,000 bps`).

3\. **Contradiction Penalty (`Conflict_K_bps`):** When correlation predicate `Corr(i, j)` evaluates to a physical, cryptographic, or physiological contradiction, `bel_natural_bps` and `bel_intended_principal_bps` are attenuated by `(10_000 - Penalty_ij_bps) / 10_000` while `bel_non_natural_bps` or `bel_anomaly_or_coercion_bps` is incremented by `Penalty_ij_bps`.

## **11.3 Normative Cross-Strand Correlation Rules & Modifier Matrix (C-01 through C-08)**

| Correlation Pair / Cluster | Correlation Type | Physical / Cryptographic Predicate Checked | Effect on bel\_natural\_bps | Effect on bel\_intended\_principal\_bps | Effect on bel\_non\_natural / bel\_anomaly |
| :---- | :---- | :---- | :---- | :---- | :---- |
| **C-01: Same-Process Software Triad** (`ID-02` \+ `ID-03` \+ `ID-07` in single OS user space, no TPM/external token) | Positive Common-Mode (`rho = 7,500 bps`) | All signatures originate from single non-enclave memory space | **Discount 75%** of 2nd/3rd strand naturality weight (caps combined at `<= 2,500 bps` without HCO/RLN) | Moderate custody (`~6,500 bps`) | Leaves high `uncertainty_natural_bps` (`>= 6,000 bps`) |
| **C-02: Dual-Device Physical Co-Presence** (Workstation `ID-09` \+ Mobile `ID-10` \+ UWB `ID-18` \+ Ambient `.emf`/`.qac`/`dP` `ID-17,19,20`) | Orthogonal Multi-Device Synergy | Independent silicon roots \+ UWB ToF `< 2.0m` \+ matching ambient pressure/light/acoustic envelope hash | **Synergy Boost `+2,400 bps`** | **Synergy Boost `+2,800 bps`** (defeats remote relay & stolen-key replay) | Zeroes relay suspicion |
| **C-03: Tactile/Optical Anchor \+ Live Kinematics** (`ID-12` or `ID-13/14` \+ `ID-21` IMU tremor \+ `ID-23` local `.emf` liveness) | Human-Artifact Physical Coupling | Camera/NFC scan occurs concurrently with natural 8–12 Hz hand micro-tremor & subsurface liveness | **Synergy Boost `+3,000 bps`** (reaches `> 8,800 bps` T4 assurance) | **Synergy Boost `+2,500 bps`** | Defeats synthetic deepfake / virtual webcam injection |
| **C-04: Impaired Client \+ Accessible HCO \+ M31 RLN** (`ID-02` \+ `ID-04` RLN \+ `ID-24` HCO \+ `Anvil` H0/Assistive flag) | Transitional Grace Corroboration | No bot rate-limit breach \+ live human cognitive response within `delta_resp` | Elevates effective threshold pass (`~5,200–6,800 bps`) for Class A personal access | Maintains principal continuity via `ID-02` \+ `ID-07` ratchet | Maps missing sensors to `uncertainty_bps`, NOT `bel_non_natural` |
| **C-05: Impossible Relativistic / Geospatial Velocity** (`ID-02` active at `CB-USRI_A` and `CB-USRI_B` where `dist / dt > v_max_aircraft`) | Spatio-Temporal Contradiction | Concurrent sessions violate terrestrial travel envelope without `ID-05` `AgentExecutionVC` | **Penalty `-4,500 bps`** | **Penalty `-6,000 bps`** | **Spikes `bel_anomaly_or_coercion_bps` `+6,500 bps`** (cloned key / credential farm) |
| **C-06: Ambient Desynchronization Relay Trap** (Paired mobile signs co-presence `ID-10`, but UWB ToF absent AND `.emf` flicker / barometer `ID-17,20` diverge) | Remote Proxy / Social-Engineering Relay | Detects attacker relaying step-up prompt to victim's phone in another building/city | **Penalty `-3,500 bps`** | **Penalty `-5,500 bps`** | **Spikes `bel_anomaly_or_coercion_bps` `+6,000 bps`**; blocks high-fiduciary mutation |
| **C-07: Super-Human Cadence or RLN Collision** (`ID-02` personal session \+ sub-25ms sustained query burst OR M31 RLN share intersection) | Physiological Contradiction | Throughput or parallelism exceeds human motor/cognitive physiology | **Penalty `-7,000 bps`** | N/A (Key may be authentic owner running an uncredentialed script) | **Spikes `bel_non_natural_bps` to `>= 8,800 bps`** \-\> auto-switches to Class D/E tariff (`0x42`) |
| **C-08: Personal Key \+ Corporate Mandate / Commercial Lineage** (`ID-02` \+ `ID-30` Org VC OR `prov:wasDerivedFrom` into corporate repo/ASN fleet) | Normative Economic Re-Classification | Human is genuinely natural (`bel_natural` high), but acting as agent of `PersonaFicta` | Remains high (`NaturalPerson` confirmed) | Confirmed human operator | **Normative Switch \-\> Class C (`0x03`):** enforces `mediaprophet/license` recoupment & living floor |

## **11.4 Zero-Copy \#\!\[no\_std\] Braid Assessment Envelope (AuthBraidAssessment, 128B)**

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// transitioning to https://github.com/mediaprophet/license (free for natural persons).

#[repr(C, align(8))]
pub struct LeU128(pub [u8; 16]);

/// 128-byte zero-copy #![no_std] session evaluation emitted by qualia-authority.
/// Strictly fixed-point BasisPoints (10_000 = 100.00%); zero raw bool or u128 types.
#[repr(C, align(8))]
pub struct AuthBraidAssessment {
    pub braid_commitments_root: [u8; 32],     // 0x00: BLAKE3 Merkle root of blinded ID-01..ID-33 receipts
    pub realm_pairwise_did_qhash: u64,        // 0x20: Domain-scoped pairwise did:qi / did:q42 token
    pub window_epoch_ns: u64,                 // 0x28: Attestation window timestamp (UTC / monotonic)
    pub active_identifier_mask: u32,          // 0x30: Bitmask of verified ID-01..ID-33 strands (bits 0..32)
    pub window_ttl_ms: u16,                   // 0x34: Decay horizon in seconds/ticks before re-ratchet
    pub runtime_and_impairment_flags: u16,    // 0x36: Bits 0..3: Mode M1..M4; Bits 4..15: Anvil/accessibility flags
    pub bel_endpoint_custody_bps: u32,        // 0x38: 0..=10_000 endpoint/device custody confidence
    pub bel_natural_bps: u32,                 // 0x3C: 0..=10_000 correlated belief: live NaturalPerson
    pub bel_non_natural_bps: u32,             // 0x40: 0..=10_000 correlated belief: AutomatedSoftwareAgent / farm
    pub bel_intended_principal_bps: u32,      // 0x44: 0..=10_000 correlated belief: intended human custodian
    pub bel_anomaly_or_coercion_bps: u32,     // 0x48: 0..=10_000 conflict/relay/duress/impersonation mass
    pub net_correlation_modifier_bps: i32,    // 0x4C: Signed net correlation adjustment (-10_000..=+10_000 bps)
    pub org_or_role_vc_digest: [u8; 32],      // 0x50: All-zero for Class A; BLAKE3 of W3C VC 2.0 mandate/role otherwise
    pub rln_or_compartment_scope: LeU128,     // 0x70: Plonky3 M31 RLN nullifier share OR scoped retrieval token (128B total)
}

const _: () = assert!(core::mem::size_of::<AuthBraidAssessment>() == 128);
const _: () = assert!(core::mem::align_of::<AuthBraidAssessment>() == 8);
```

# **PART III — Post-Quantum Cryptographic Posture & Unified Microledger Substrate**

# **12\. Single-Root Vault Keyring & Master Plan v2.2 Microledger / DLT Substrate Coupling**

The Cryptographic Identifier Braid (`qualia-authority` \+ `qualia-vault`) directly drives and serves every cryptographic, consensus, token, settlement, and offline-partition requirement of the previously designed blockchain/DLT architecture (*Master Plan Volumes I–V v2.2* and *Supplemental Addendum v2.3/v2.5 WP-21 & WP-22*) with **zero duplicate keyrings and zero mutation to the twelve frozen v2.2 `#![no_std]` structs**.

## **12.1 Domain-Separated SHAKE-256 Sub-Tree Derivation (Branches 0x00 through 0x04)**

Rather than maintaining an "authentication system" separate from a "blockchain wallet" (such as legacy `qualia-client-core` BIP32/eCash stubs), a single `qualia-vault` memory-mapped `.q42` SuperBlock root drives both session authentication and ledger clearing via `SHAKE-256` domain-separated sub-trees:  
**Branch 0 (`0x00` — Sub-Cent QDNF Carriage, `.p64`/`.q42` Metering & CPC/CPM Media):** Derives pairwise-unlinkable pure-PQC `ML-DSA-65` session keys (with optional legacy `secp256k1` Schnorr airlocked strictly to external UTXO bridge leaves) feeding `ScopedVelocityEnvelope` (136 bytes) and `HybridChannelVoucher` (3,504 bytes) state channels.  
**Branch 1 (`0x01` — Regional Mutual Credit & Vital Unpaid Work Currencies `qualia-currency`):** Binds high-naturality Braid assessments (Class A living `NaturalPerson` \+ `CB-USRI` bioregional co-presence) to `DualFacetVitalIssuance` (elder/disability care, riparian/bushfire stewardship, mother-tongue curation), blocking automated bot farming (`bel_non_natural_bps`) from minting vital human-work credits.  
**Branch 2 (`0x02` — Commercial Contracts, Blinded Multi-Broker RFQ & `mediaprophet/license` Recoupment `qualia-broker`):** Binds Class C `PersonaFicta` SLG-VM authority trees (`N >= 2` dual-officer `Director + Director/Secretary` or `N = 1` sole-director charter leaves, all acyclically grounded in living `NaturalPerson` UBOs) to `BrokeredDealIntent` and `SemanticInstrumentSettlementPlan`.  
**Branch 3 (`0x03` — Cooperative Reserve, Institutional ESG Assurance `qualia-esg` & Ring-Fenced Fiduciary Tax Sub-Vaults `qualia-tax`):** Governs `TransactionMicroLedger` (160 bytes) EnergyTag GC v2 / 65°C AERMP exergy floor validation, ASSA 5000 / AASB S2 ESG Contribution Lot retirement, and automatic DTA royalty / GST statutory withholding splits (Volume IV).  
**Branch 4 (`0x04` — PoUW Consensus Tickets & Multi-Guild Commons `qualia-pouw` \+** `qualia-snow`**):** Binds `AnvilNodeProfile64` (`ID-11`) hardware passports and natural-person-grounded entity voting caps to `QuorumTicket` issuance, preventing hyperscaler GPU/bot farms from capturing `qualia-snow` Avalanche quorums while routing Tier-2 useful work into user-selected guilds (`WP-21qualia-bio-pouw` open-medicine & `WP-22qualia-pouw-guilds`).

## **12.2 Exact Coupling Matrix: Identifier Braid \-\> Frozen Master Plan v2.2 Ledger Primitives**

| Blockchain / Ledger Subsystem (Vols I–V & WP-21/22) | Frozen \#\!\[no\_std\] Struct / Trait Served | Exact Cryptographic Braid Strands & Functions Utilized | Ledger Security, Privacy & Anti-Extraction Guarantee Achieved |
| :---- | :---- | :---- | :---- |
| **1\. Off-Chain Micro-Metering & Velocity Bounding (qualia-vault WP-1)** | `ScopedVelocityEnvelope` \+ `HybridChannelVoucher` (3,504 B) | SLG-VM authority/guardianship evaluation of Braid (`AuthBraidAssessment`) mints time/value-bounded sub-branch \+ Plonky3 `M31` polynomial `envelope_slash_key` (`ID-04`) | Sub-millisecond off-chain voucher ticks without per-cent human prompts; concurrent double-spend across disconnected relays algebraically exposes `envelope_slash_key` in 2 `M31` field ops without leaking `Sphere::Selfhood`. |
| **2\. Accessible SIMD Proof of Useful Work & Signature Folding (qualia-pouw WP-2, WP-21, WP-22)** | `PouwEpochBlock`, `QuorumTicket`, `BioDiscoveryWitness` | `ID-02` (`ML-DSA-65`) \+ `ID-11` (`Anvil` AVX2/AVX-VNNI/NEON `NodeProfile64`) \+ 2-epoch pre-committed `worker_commitment_id`; Tier-1 PoUW folds 3,309 B Braid/ledger `ML-DSA-65` sigs into BLAKE3 FRI zk-STARK proofs | Defeats ephemeral key-grinding on blinded 512x512 `M31` matrices; compresses bulky post-quantum Braid signatures so ledger sync stays lightweight over Starlink/mobile links. |
| **3\. Metastable 1–2s DAG Consensus & Offline Microgrids (qualia-snow WP-3)** | `DagConflictSet`, `AvalancheVertexHeader`, `PartitionEpochLease` | Braid natural-person / UBO entity grounding caps per-entity `QuorumTicket` weight; `ML-DSA-65` ticket derives pure-PQC symmetric `BLAKE3-MAC` poll keys (disallowing ephemeral Ed25519 after Dec 2027); `ID-16CB-USRI` stamps offline island mutual credit | Eliminates Bitcoin ABC's 100M XEC plutocratic wall, 32% IFP coinbase tax, and clearnet IP lock-in; prevents split-island double-spending during bushfire/off-grid WAN outages. |
| **4\. Chain-Agnostic L1 UTXO, Threshold & wCBDC DvP Clearing (qualia-utxo WP-4, WP-16)** | `SettlementRail` (`CashVM`, `FROST`/`MuSig2`, Project Acacia ISO 20022 DvP) | Compiles multi-strand SLG-VM approvals into pure-PQC `ML-DSA-65/87` native vouchers, with `schnorr_sig_64` and `frost-secp256k1-tr` strictly quarantined behind `qualia-utxo`'s legacy external adapter crate for BCH `CashTokens`, BTC Taproot `P2TR`, and DOGE sweeps | Settles 70/20/10 recoupment splits across BCH `OP_CHECKDATASIG` covenants, BTC Taproot `P2TR`, DOGE threshold sweeps, cooperative AUD PayID trusts, and atomic deposit-token DvP without exposing internal family/company trees on L1 chains. |
| **5\. Thermodynamic Cost Floors, Semantic Tokens & Tax/Jurisdiction Gates (WP-9..20)** | `TransactionMicroLedger` (160 B), `SemanticTokenCrestRef` (96 B), `SemanticInstrumentSettlementPlan` | `Anvil` RAPL/MPPT/-48V shunt joule readers \+ `Anchor128`/`Anchor92.10d`/`.hmc` animated token crests (`ID-13`) \+ blinded `ML-DSA-65` residency/IHL predicates (`ID-30`, `ID-31`) | Enforces physical joule \+ \$34.50/hr AUD living-floor minimums; binds self-verifying animated `.10d`/`.hmc` crests to tokens without IPFS link-rot; automates ring-fenced tax escrow & humanitarian IHL sanctions carve-outs. |

## **12.3 Retirement of Legacy Standalone qualia-client-core Wallet Stubs**

All legacy standalone BIP32/eCash single-key wallet stubs in `qualia-client-core` are formally superseded by `qualia-vault` \+ `qualia-authority` Braid sub-trees. Any existing developer test fixture referencing a monolithic `Wal` handle maps via a thin compatibility shim onto Branch 0 `ScopedVelocityEnvelope` until retired in Phase Beta.

# **13\. Pure-PQC Zero-ECC Architecture & Pre-2028 Elliptic-Curve Deprecation Alignment**

## **13.1 International Government Directives Deprecating Classical Elliptic-Curve Cryptography (NIST, NSA CNSA 2.0, UK NCSC & ASD)**

Coordinated cryptographic advisories and standards issued across Five-Eyes and international standards bodies through late December 2026 establish an urgent mandate to retire **Elliptic Curve Cryptography (ECC — including ECDSA, ECDH, Ed25519/Curve25519, P-256, secp256k1, P-384, and pairing-based curves)** in favor of standardized **Post-Quantum Cryptography (PQC)**:

\* **US NIST (**[Accelerated Cryptographic Algorithm Transition Timelines, Dec 30–31, 2026](https://csrc.nist.gov/News/2026/accelerating-cryptographic-algorithm-transition) & [NIST IR 8547, Oct 2026](https://nvlpubs.nist.gov/nistpubs/ir/2026/NIST.IR.8547.pdf)**):** Superseding earlier 2035 projections following late-2026 cryptanalytic findings, NIST marked **all elliptic curves smaller than 384 bits (explicitly naming P-256 and Ed25519) as deprecated immediately**, and **disallowed after December 31, 2027** for generating new signatures or new keys (permitted thereafter solely for verifying historical signatures or decrypting legacy data). Larger curves (`P-384`, `P-521`) and `RSA` become deprecated after **December 31, 2028**, with quantum-vulnerable public-key algorithms planned for general disallowance after **December 31, 2032**. Furthermore, joint US (NSA/NIST/CISA) guidance classified **Elliptic Curve Pairing-based cryptography** (e.g., `BLS12-381`/`BN254` used in classical `BBS+` credentials) and `DSA` in the *"Most vulnerable — mitigate immediately"* tier.

\* **US NSA (**[Commercial National Security Algorithm Suite 2.0 / CNSA 2.0](https://media.defense.gov/2025/May/30/2003728741/-1/-1/0/CSA_CNSA_2.0_ALGORITHMS.PDF) & [CNSA 2.0 FAQ v2.2, Oct 2026](https://media.defense.gov/2022/Sep/07/2003071836/-1/-1/0/CSI_CNSA_2.0__FAQ_v2.2.PDF)**):** Explicitly advises against migrating to larger RSA or ECC curve sizes, mandating **CNSA 2.0** (`ML-KEM-1024` \[FIPS 203\], `ML-DSA-87` \[FIPS 204\], `LMS`/`XMSS` \[SP 800-208\], `AES-256`, and `SHA-384`/`SHA-512`) for new National Security System acquisitions starting **January 1, 2027**, phasing out non-compliant equipment by **December 31, 2030**, and enforcing exclusive PQC use by **December 31, 2031** (paired with US Executive Order 14412 of June 2026 setting 2030/2031 PQC key-establishment and signature deadlines for civilian high-value systems). Notably, NSA does **not** require ECC+PQC hybrids where pure PQC is supported.

\* **UK GCHQ / NCSC (**[Statement on Algorithms Requiring PQC Migration, Dec 30, 2026](https://www.ncsc.gov.uk/news/statement-on-algorithms-requiring-post-quantum-cryptography-migration), [Timelines for Migration to PQC](https://www.ncsc.gov.uk/guidance/pqc-migration-timelines), & [Next Steps in Preparing for PQC](https://www.ncsc.gov.uk/paper/next-steps-in-preparing-for-post-quantum-cryptography)**):** Reinforces urgent migration off traditional public-key cryptography across critical and long-lived systems—completing discovery by **2028**, completing highest-priority PQC migrations by **1 January 2031**, and completing full estate migration by **2035**. NCSC recommends `ML-KEM-768` and `ML-DSA-65` for general-purpose workloads and emphasizes that any PQ/Traditional ECC hybrid must be treated strictly as a temporary bridge toward a **pure PQC-only** end state.

\* **Australian Signals Directorate (**[ASD Advisory: Moving Away from Weakened Cryptographic Algorithms, Dec 31, 2026](https://www.cyber.gov.au/blog/moving-away-from-weakened-cryptographic-algorithms) & [ASD Planning for PQC](https://www.cyber.gov.au/publication/planning-for-post-quantum-cryptography)**):** Explicitly flags `P-256`, `Curve25519`, and pairing-based elliptic curves as no longer meeting ASD recommendations, instructs immediate removal of pairing-based ECC and `DSA`, warns that `P-384`/`P-521` are non-quantum-resistant interim stopgaps only where immediate PQC is impossible, and maintains the Australian ISM target to **complete PQC migration by the end of 2030** and retire traditional elements of PQ/T hybrids.

## **13.2 Residual ECC Surface Audit & Zero-ECC Cutover Rules (Purging BBS+, Ed25519 & Internal secp256k1)**

While QualiaDB and Webizen were proactively designed around pure-Rust `ML-DSA-65`/`87`, `ML-KEM-768`/`1024`, `SLH-DSA`, `LWE BioSeal`, and Plonky3 `M31` FRI zk-STARKs, auditing earlier drafts of this specification reveals **five residual classical Elliptic Curve touchpoints** that must be excised or quarantined into a legacy external-rail boundary prior to **December 31, 2027**:

| Residual ECC Surface in Earlier Drafts | Classical Curve Exposed | Regulatory Risk (NIST / GCHQ-NCSC / NSA / ASD) | Normative v3.0 Zero-ECC Remediation in QualiaDB & Webizen |
| :---- | :---- | :---- | :---- |
| **1\. Selective-Disclosure VCs (`ID-29..31, 33`) mentioning `BBS`** | Pairing-based `BLS12-381` / `BN254` (`BBS+`) | **CRITICAL:** Flagged *"Most vulnerable — mitigate immediately"* (US/ASD Dec 2026). | **Immediate Hard Ban on Pairing-Based BBS+:** Selective disclosure across W3C VC 2.0 CBOR-LD credentials uses **exclusively** post-quantum salted `BLAKE3` Merkle-tree selective disclosure (`crypto::pq_sd` signed via `ML-DSA-65/87`) and Plonky3 `M31` hash-based FRI zk-STARK predicate proofs. |
| **2\. QECP Hybrid Proofs (`ID-27` / `did:qi` / `.qap` signing)** | `Ed25519` (`Curve25519`, 255-bit) paired with `ML-DSA-87` | **HIGH:**`Ed25519` deprecated immediately; disallowed for new signatures after **Dec 31, 2027** (NIST/ASD). | **Upgrade to QECP v2 (Pure-PQC Dual-Family):** Replace `Ed25519 + ML-DSA-87` with **`ML-DSA-87` (Lattice FIPS 204\) \+ `SLH-DSA-SHAKE-128f` (Stateless Hash FIPS 205\)** for root/code/archive manifests, and pure `ML-DSA-65/87` for high-rate session keys. Legacy `QECP v1` (`Ed25519`) restricted to read-only historical verification. |
| **3\. qualia-snow Fast pulse Poll Session Keys** | Ephemeral `Ed25519` delegated by `ML-DSA-65QuorumTicket` | **HIGH:** New `Ed25519` key generation disallowed after **Dec 31, 2027**. | **Pure Symmetric PQC Channel Authentication:** Derive pairwise 256-bit symmetric `pulse` polling keys directly from `ML-KEM-768/1024` QUIC handshakes and authenticate sub-100us `avapoll`/`avareply` frames via **`BLAKE3-keyed MAC`** (256-bit symmetric security is quantum-resistant under Grover bounds). |
| **4\. Internal Vault Sub-Trees & Guardian Quorums (`ID-01, 02, 29`, REM-SELF, 3P-PROBATE)** | `k256` (`secp256k1`, 256-bit prime curve) & `frost-secp256k1-tr` (RFC 9591\) | **HIGH:** 256-bit prime elliptic curve (\< 384 bits) falls under NIST's Dec 31, 2027 cutoff & CNSA 2.0 ban. | **Pure-PQC Internal Vaults & Threshold Lattice/Kem Quorums:** Strip `k256` and `frost-secp256k1-tr` from `qualia-authority`, `WellFair`, `did:qi`, and internal `qualia-snow` consensus. Use **Shamir / GF(2^256) secret-sharing over ML-KEM-768/1024 encapsulations** for `REM-SELF`/`3P-PROBATE` decryption quorums, and **Threshold / Multi-Sig ML-DSA (folded via Tier-1 PoUW BLAKE3 FRI STARKs)** for `m-of-n` authorization. |
| **5\. HybridChannelVoucher (schnorr\_sig\_64) & External L1 Blockchains (qualia-utxo) \+ FIDO2 Keys (ID-12)** | `secp256k1` (BCH/BTC/DOGE L1 rails) & `P-256`/`Ed25519` legacy USB FIDO2 keys | External pre-quantum L1 chains & legacy USB tokens hardcode 256-bit ECC in silicon/consensus. | **Strict Airlock Quarantine (\#\[cfg(feature \= "legacy-ext-utxo-ecc")\]):** Preserve frozen 3,504B `HybridChannelVoucher` ABI: `ml_dsa_65_sig` (3,309 B) is sole mandatory signature on native/cooperative/wCBDC rails (`schnorr_sig_64` set to `SHAKE-256` channel tag or `[0u8; 64]`). Quarantine `k256`/`frost-secp256k1-tr` strictly inside `qualia-utxo`'s external L1 adapter crate. Downgrade legacy `P-256` FIDO2 tokens (`ID-12`) after Dec 31, 2027 to local capacitive-touch presence gates (`m_dev` entropy) co-signed by host `ML-DSA`, preferring `ML-DSA` CTAP2.2+ tokens and `Anchor128` PQC cards. |

## **13.3 Dual-Profile Post-Quantum Cryptographic Agility (PQC-General-L3 vs. PQC-CNSA2-L5)**

To satisfy both everyday mobile/off-grid bandwidth constraints (UK NCSC & NIST IR 8547 defaults) and maximum institutional, clinical, civic, or defence-grade assurance (US NSA CNSA 2.0):  
\* **Profile PQC-General-L3 (Default Personal, Mobile & QDNF Mesh — NIST Category 3 / NCSC Recommended):**`ML-KEM-768` \+ `ML-DSA-65` \+ `XChaCha20-Poly1305` / `AES-256-GCM` \+ `BLAKE3` / `SHAKE-256` \+ `SLH-DSA-SHAKE-128f` (`.qar` checkpoints) \+ Plonky3 `M31` FRI zk-STARKs.  
\* **Profile PQC-CNSA2-L5 (High-Assurance Civic, Judicial, Human-Centric Critical Infrastructure & Long-Horizon Vaults — CNSA 2.0 Equivalent):**`ML-KEM-1024` \+ `ML-DSA-87` \+ `AES-256-GCM` \+ `SHA-384`/`SHA-512`/`SHAKE-256` \+ `SLH-DSA-SHAKE-256s` / `LMS SHA-256/192` (for immutable `Anvil` firmware/boot manifests). Negotiated cleanly via 4-bit `crypto_suite_id` inside `QdnfAuthChallenge` and `.q42` SuperBlock headers without structural rewrites.

# **PART IV — Normative Governance: Modal Authorisation, Cognitive Liberty, Human-Rights Pipeline & Refusal Rationales**

# **14\. Normative Actor Classification (Classes A–E) & Anti-Extraction Commercial Recoupment**

Based on `AuthBraidAssessment`, `qualia-license` and `qualia-slg-vm` deterministically bind every local container load or network session to one of five normative classes:

1\. **Class A (`0x01` — Natural Person in Personal, Familial or Sanctuary Capacity):** Requires `bel_natural_bps >= 6_000` (or `>= 4_000` under attested Mode M3 `ImpairedFacultyCompensation` with `bel_non_natural_bps <= 1_500`), `bel_intended_principal_bps >= 6_500`, and zero `PersonaFicta` mandate. **Fee Schedule:** `ZeroFeeHumanitarian` (`$0.00`), protected by `odrl:NonCommercialPersonalUse` steganographic/Merkle output lineage seals so corporations cannot launder unpaid personal-account outputs into commercial products.

2\. **Class B (`0x02` — Accredited Humanitarian, Educational & Civics Commons):** Natural-person stewards or public-good cooperatives holding an unrevoked `ID-31` `HumanitarianCommonsVC`. **Fee Schedule:** Zero IP recoupment fee; optional at-cost thermodynamic carriage contribution on remote relays.

3\. **Class C (`0x03` — Organizational Representative Acting for `PersonaFicta`):** Any human employee, contractor, officer, or proxy acting on behalf of an incorporated legal personality. Must present `ID-30` (`OrganizationalMandateCredential` resolving transitively to living UBOs) \+ funded `HybridChannelVoucher`. **Fee Schedule:** `OrgRecoupmentStream` denominated in AUD-anchored Purchasing-Power Micro-Units—enforcing the `$34.50/hr` AUD Human Living-Floor baseline (`WP-19`/`WP-20`), thermodynamic carriage floor, and **70%** primary author / **20%** core `.q42` dependency / **10%** Cooperative Reserve Pool splits up to finite recoupment ceilings, while keeping `dcterms:creator` moral rights vested in the natural-person worker.

4\. **Class D (`0x04` — Credentialed Software / AI Agent — Mode M1/M2):** Presents `ID-05` `AgentExecutionVC`. Bounded personal Sanctuary assistive agents and local developer build sub-agents inherit Class A zero-fee strictly within local non-commercial scopes; all organizational, public-scraping, or model-training agents stream metered per-tick `HybridChannelVoucher` micropayments over `qualia-snow`.

5\. **Class E (`0x05` — Uncredentialed Non-Natural, Relay Attack, or Exploitative Proxy Farm):** Triggered when `bel_non_natural_bps >= 5_000` without `ID-05`, `bel_anomaly_or_coercion_bps >= 5_000`, or commercial chain-of-title audit detects corporate ingestion of Class A personal artifacts. **Action:** Fail-closed mutation quarantine \+ `QdnfTariffRequired` (`HTTP 402` / QUIC `0x42`) challenge \+ coerced-worker safe-harbor whistleblower receipt option (`qualia-cli license attest-coerced-work`).

# **15\. Semantic Modal-Logic Authorisation (qualia-authz) & Silent Proximity Safety Veil**

## **15.1 The AuthN \-\> AuthZ Functorial Firewall: Why Owner Authentication Must Never Imply Blanket Visibility**

Conventional IAM, OAuth2/OIDC, Web3 wallet-connect, and OS login architectures collapse authentication and authorisation together: once `AuthN(user) == PASS`, the unlocked session automatically receives ambient read/write authority (`AuthZ == ALLOW`) over every file and app owned by that user.

That conflation breaks down severely in real human lives:  
1\. **Intimate-Partner Coercion & Proximity Hazard:** A domestic-violence survivor holds legitimate ownership of their device and passes every biometric and hardware authentication strand (`T4` assurance). Yet if their estranged or co-habiting abuser steps into the room, leans over the screen, or rides in the same car, granting "authenticated owner \= full visibility" exposes escape plans, legal correspondence, hidden savings (`COMP-03`), or crisis-counselor chats (`COMP-07`) to lethal risk.  
2\. **Contextual Self-Binding & Duty-of-Care:** An authenticated clinician has `T4` principal assurance, yet holds *zero* authorisation to unseal a patient's `COMP-02` longitudinal chart outside an active clinical mandate and hospital/telehealth `ContextFurnishingFrame`. Similarly, an authenticated child or supported decision-maker (`UN CRPD Art. 12`) holds full personal authentication standing while specific high-value disposal actions require co-agency authorisation.  
3\. **Co-Resident Software Agents:** A tool running in the user's authenticated session does not inherit blanket authorisation across `COMP-01..07`; every capability is mediated by `PurposeLimitationCharter` and modal logic.

**Architectural Invariant (The AuthN \-\> AuthZ Functorial Firewall):**  
**\* `qualia-authn` (Epistemic Fact Producer):** Computes `AuthBraidAssessment` \+ `PersistentPresenceState64` \+ `AmbientCoPresenceDigest` (blinded local detection of nearby constellation/adversary signals). It **never** grants file, compartment, or network permissions.  
\* **`qualia-authz` (Modal-Logic Capability Resolver):** Consumes `(AuthBraidAssessment, ContextFurnishingFrame, TargetResourceGraph, ActiveModalPolicyNQuins)` inside the zero-heap 42 MiB `SlgArena` and computes a constructive capability decision \+ graph-projection lens—capable of **restricting, attenuating, or silently veiling** data *even at maximum `T4` owner authentication*.

## **15.2 Four Native Logic Modalities Governing Authorisation (NQuin Word 5 Opcodes 0x10–0x44)**

Rather than static boolean ACL matrices (`rwx`) or imperative JSON policies, `qualia-authz` evaluates QualiaDB's four native `NQuin` logic modalities (`Word 5, Bits 0..7`) inside `qualia-slg-vm`:

| Modality Family & NQuin Opcodes | Formal Logical Operators | Role in Semantic Authorisation (qualia-authz) | Concrete Human-Centric Exemplar |
| :---- | :---- | :---- | :---- |
| **1\. Deontic Logic (`0x10–0x12`)** \+ Defeasible *Lex Superior* | `0x10`: **Obligation (`O`)**`0x11`: **Permission (`P`)**`0x12`: **Prohibition (`F`)** | Expresses explicit duties, conditional grants, and hard prohibitions ordered by humanitarian priority (*Life/Safety \> Sanctuary \> Statutory \> Commercial*). | `0x12 Prohibition` overrides `0x11 OwnerPermission` to hide DV escape-plan nquins whenever a prohibited person's proximity predicate is non-zero, paired with `0x10 Obligation` to render a calm, indistinguishable benign view (zero "Access Denied" error alert\!). |
| **2\. Epistemic & Doxastic Logic (`0x20–0x22`)** | `0x20`: **Knowledge / Verified (`K_a`)**`0x21`: **Plausible / Suspected (`B_a`)**`0x22`: **Zero-Knowledge / Opaque (`~K_b`)** | Evaluates *who knows or could observe* a state, and gates rules on probabilistic suspicion (`B_a >= threshold`) rather than waiting for 100% proof. | **Zero-Observer-Knowledge Invariant (`~K_abuser`):** If `B_system(RestrictedPersonNearby) >= 2_500 bps` (even mere plausible suspicion from a BLE/Wi-Fi MAC hash, `.qac` voice formant, or 2nd camera face), `qualia-authz` pre-emptively enforces `~K_observer(SafetyGraph exists)`—hiding the very *existence* of the protected subgraph. |
| **3\. Paraconsistent & Multi-Valued Logic (`0x30–0x32`)** (Belnap *FOUR*) | `0x30`: **Contested / Both (`⊤`)**`0x31`: **Unknown / Neither (`⊥`)**`0x32`: **Isolated Perspective (`P_i`)** | Prevents classical Principle of Explosion (*ex falso quodlibet*) when two valid credentials conflict, and maintains parallel non-interfering reality views. | When a joint household budget or shared child schedule (`P_shared`) coexists with a survivor's private safety partition (`P_sanctuary`), paraconsistent isolation (`0x32`) projects `P_shared` seamlessly without leaking key-slot gaps, file-size deltas, or missing row IDs. |
| **4\. Linear & Metric Temporal Logic (`0x40–0x44`, `LTL` / `MTL`)** | `0x40`: **Always (`□`)**`0x41`: **Eventually (`◇_<=t`)**`0x42`: **Next (`○`)**`0x43`: **Until (`U`)**`0x44`: **Release / Cool-Down (`R`)** | Governs time-hysteresis, hold-off cooling periods after danger passes, and auto-expiring emergency grants. | **Post-Departure Safety Hysteresis (`U` / `R`):**`(VeilActive) UNTIL (□_[0..15min] (bel_restricted_nearby_bps == 0) AND ActiveSafeGesture)`—ensuring sensitive records do not pop back onto the screen the split-second an abuser steps into the hallway. |

## **15.3 Humanitarian Safety Architecture: Domestic-Violence & Coercive-Control Proximity Veil (qauthz:ProximitySafetyVeil)**

To protect a domestic-violence victim without tipping off a violent partner (where an explicit *"Locked because John is nearby"* banner could provoke immediate physical harm), `WellFair`, `Anvil`, `Etalon`, and `qualia-authz` enforce five technical safeguards:

1\. **Local Salted Adversary-Proximity Detectors (Zero External Surveillance):** Inside `WellFair`, the user designates one or more restricted persons (`qrel:restrictsContactViaProtectiveBlock` or `qauthz:veilWhenNearby`). Local `mlock` detectors monitor strictly user-consented ambient channels for salted LWE / BLAKE3 indicators of that specific person:  
\* *Radio / Network Cues (`tau_net` / `mu_mesh`):* Known personal/work phone BLE Identity Resolving Key (IRK) / service UUID patterns, UWB tags, vehicle Bluetooth MACs, or shared LAN mDNS endpoints;  
\* *Acoustic Cues (`.qac BIO-08`):* Ephemeral local vocal-tract formant LWE `BioSeal` match if that person's voice is heard in the room (zero audio recorded);  
\* *Optical Cues (`.emf BIO-05/06`):* Ephemeral camera FOV second-face LWE match or *any* unrecognized `>= 2nd` face (`detected_fov_face_count >= 2` conservative mode).

2\. **Asymmetric Low-Trigger / High-Clear Thresholds:** Consistent with Epistemic Modality `0x21` (*Suspected/Plausible*), the veil activates aggressively at low suspicion (`bel_restricted_person_nearby_bps >= 2_000 bps`, or immediately on `detected_fov_face_count >= 2` if configured) and requires sustained absence (`0 bps` across a configurable `5–30 minute` LTL hysteresis window **plus** a subtle user-chosen `Modality_Active` "All-Clear" tactile/gaze/key cadence) before lifting.

3\. **Plausible Deniability via Indistinguishable Subgraph Projection (Zero Error Leakage):** When veiled, `qualia-core-db` and `Aether` UI do **not** render greyed-out buttons, password prompts, or `403 Forbidden` messages. Instead, the `SlgArena` query resolver silently drops the veiled `graph_context_id` slices from `SPARQL` / RSX bindings (or substitutes benign cover entries from `SanctuaryDuressVault`), while `CDEK` pages for the veiled sub-compartment are immediately `zeroize`d from RAM.

4\. **Notification, Audio & Call Suppression (pulse Silence):** Inbound `pulse` messages, support-worker replies, lawyer emails, or calendar reminders tagged with the veiled `graph_context_id` are silently queued in encrypted disk slabs with **zero screen toast, zero watch haptic buzz, and zero .qac chime** while the proximity veil holds.

5\. **Constant-Time Storage & Memory Padding:** Encrypted `.q42` SuperBlocks allocate fixed-size padded chunk pools so an abuser inspecting disk usage, process RAM, or backup file sizes cannot tell whether a hidden `ProximitySafetyVeil` partition exists or is populated.

## **15.4 Normative RDFS, W3C SHACL & N3Logic Modal Authorisation Rules**

```
@prefix rdf:      <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:     <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:      <http://www.w3.org/2001/XMLSchema#> .
@prefix sh:       <http://www.w3.org/ns/shacl#> .
@prefix odrl:     <http://www.w3.org/ns/odrl/2/> .
@prefix wellfair: <https://ns.webcivics.net/wellfair#> .
@prefix cml:      <https://ns.webcivics.net/cml#> .
@prefix qauth:    <https://ns.civics.au/qualiadb/auth-fabric#> .
@prefix qauthz:   <https://ns.civics.au/qualiadb/modal-authorisation#> .
@prefix qresp:    <https://ns.civics.au/qualiadb/protocol-response#> .

# De-Conflation Shape: An AuthN Assessment NEVER Directly Grants AuthZ Without Modal Policy Evaluation
qauthz:AuthnToAuthzFirewallShape a sh:NodeShape ;
    sh:targetClass qauthz:CapabilityGrant ;
    sh:property [
        sh:path qauthz:evaluatedAgainstModalPolicy ;
        sh:minCount 1 ;
        sh:message "VIOLATION: Authentication posture alone cannot grant resource access; every CapabilityGrant MUST be derived by qualia-authz modal policy evaluation."
    ] ;
    sh:not [
        sh:and (
            [ sh:property [ sh:path qauthz:activeProximityVeilTripped ; sh:hasValue true ] ]
            [ sh:property [ sh:path qauthz:projectsProtectedSubgraph ; sh:hasValue true ] ]
        )
    ] .

# Proximity Safety Veil Policy Rule Node (Zero owl:Thing)
qauthz:ProximitySafetyVeilRule a rdfs:Class ;
    rdfs:subClassOf odrl:Policy ;
    rdfs:comment "Modal deontic/epistemic/LTL authorisation policy that silently veils and zeroizes specified Sanctuary subgraphs when a designated person or unconsented observer is plausibly nearby." .
```

**Executable N3Logic Modal Authorisation & Proximity-Veil Rule (`qualia-slg-vm`):**

```
@prefix log:      <http://www.w3.org/2000/10/swap/log#> .
@prefix math:     <http://www.w3.org/2000/10/swap/math#> .
@prefix wellfair: <https://ns.webcivics.net/wellfair#> .
@prefix qauth:    <https://ns.civics.au/qualiadb/auth-fabric#> .
@prefix qauthz:   <https://ns.civics.au/qualiadb/modal-authorisation#> .
@prefix qresp:    <https://ns.civics.au/qualiadb/protocol-response#> .

# Modal De-Conflation Rule: Even when Owner AuthN == T4 (9,500+ bps),
# Plausible Epistemic Suspicion (0x21 >= 2,000 bps) of Restricted Person Nearby
# OR UnCleared LTL Cool-Down (0x43/0x44) Enforces Silent Subgraph Veiling & Notification Mute
{
    ?session qauth:authenticatedPrincipal ?survivor ;
             qauth:belIntendedPrincipalBps ?ownerAuthBps ;
             qauthz:ambientObserverScan ?scan .
    ?rule a qauthz:ProximitySafetyVeilRule ;
          qauthz:policyPrincipal ?survivor ;
          qauthz:restrictedSubjectTag ?adversarySaltedTag ;
          qauthz:protectedGraphContext ?sensitiveGraph ;
          qauthz:epistemicTriggerThresholdBps ?threshBps .
    ?scan qauthz:detectedSubjectTag ?adversarySaltedTag ;
          qauthz:belSubjectNearbyBps ?nearbyBps .
    ?nearbyBps math:notLessThan ?threshBps .
} => {
    ?session qauthz:deonticModalityOpcode 18 ;              # 0x12 = Deontic Prohibition
             qauthz:epistemicObserverGoal "ZeroKnowledgeExistence" ; # 0x22 = ~K_observer
             qauthz:veiledGraphContext ?sensitiveGraph ;
             qauthz:zeroizeCompartmentRamPages ?sensitiveGraph ;
             qauthz:suppressInboundPulseToasts ?sensitiveGraph ;
             qresp:resolvedAction qresp:ApplySilentProximitySafetyVeil .
} .
```

## **15.5 Zero-Copy \#\!\[no\_std\] Modal Authorisation Verdict (ModalAuthzDecision64)**

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// transitioning to https://github.com/mediaprophet/license (free for natural persons).

/// 64-byte zero-copy #![no_std] modal authorisation verdict emitted by qualia-authz
/// AFTER consuming AuthBraidAssessment + PersistentPresenceState64 + ContextFurnishingFrame.
#[repr(C, align(8))]
pub struct ModalAuthzDecision64 {
    pub target_graph_context_id: u64,         // 0x00: Target NQuin Word 3 graph/compartment slice
    pub governing_policy_nquin_qhash: u64,    // 0x08: Policy / SemanticInstrument rule hash that decided AuthZ
    pub valid_until_epoch_ns: u64,            // 0x10: Short LTL lease horizon before mandatory re-evaluation
    pub ltl_cooldown_clear_ns: u64,           // 0x18: Earliest monotonic ns a tripped safety veil may lift
    pub bel_restricted_nearby_bps: u16,       // 0x20: 0..=10_000 epistemic suspicion of restricted person nearby
    pub permitted_action_mask: u16,           // 0x22: ODRL bitflags (Read, Append, Derive, Export, CoSign)
    pub deontic_opcode: u8,                   // 0x24: 0x10=Obligation, 0x11=Permission, 0x12=Prohibition
    pub epistemic_veil_mode: u8,              // 0x25: 0x00=Transparent, 0x21=BlurOverlay, 0x22=SilentNonExistenceVeil
    pub paraconsistent_branch: u8,            // 0x26: 0x00=Canonical, 0x30=ContestedCounterRecord, 0x32=BenignCoverView
    pub ltl_modality_opcode: u8,              // 0x27: 0x40=Always, 0x41=Eventually, 0x43=Until, 0x44=CooldownHold
    pub suppress_pulse_notifications: u8,     // 0x28: 0x01 = mute all visual/audio/watch alerts for target_graph
    pub require_active_all_clear_gesture: u8, // 0x29: 0x01 = LTL timer alone cannot lift veil without active gesture
    pub reserved_pad: [u8; 6],                // 0x2A: Explicit zeroed alignment padding
    pub decision_integrity_mac128: LeU128,    // 0x30: Keyed BLAKE3-128 MAC binding AuthN digest -> AuthZ verdict (64B)
}

const _: () = assert!(core::mem::size_of::<ModalAuthzDecision64>() == 64);
const _: () = assert!(core::mem::align_of::<ModalAuthzDecision64>() == 8);
```

# **16\. Free Will (Forum Internum), Anti-Coercion Ontology & Inter-Agent Relationship Charters**

## **16.1 Forum Internum Sanctuary, Cognitive Liberty & the Five Vectors of Coercion**

International human rights instruments anchor human agency in the absolute protection of inner conscience and free thought (*forum internum* — UDHR Arts. 1, 12, 18, 19; ICCPR Arts. 17, 18, 19; ICESCR Art. 1; CRPD Art. 12; CRC Art. 12). Legacy computing reduces human volition to a single binary checkbox (`I Agree == true`), treating a freely desired creative collaboration, a click extracted by a deceptive countdown timer, a workplace surveillance mandate signed to avoid losing income, and an unlock performed under physical threat as identical "consents."

QualiaDB and Webizen model **Volitional Quality (`qvol:VolitionalPosture`)** and **Coercion Vectors (`qvol:CoercionVector`)** explicitly as first-class semantic structures across five real-world threat vectors:  
1\. **Physical & Intimate-Partner Coercion (`qvol:Vector_PhysicalAndIntimateDuress`):** Gunpoint/violent unlock demands, coercive-control co-habitation, stalking, elder physical intimidation, or border device seizure.  
2\. **Structural, Economic & Adhesion-Contract Coercion (`qvol:Vector_EconomicAndInstitutionalAdhesion`):** "Take-it-or-leave-it" asymmetric contracts where refusing an extractive clause denies essential housing, healthcare, utilities, employment, banking, or statutory civics access, or where an employer pressures a worker to launder commercial outputs through a personal `Class A` vault.  
3\. **Algorithmic, Cognitive & Parasocial Manipulation (`qvol:Vector_CognitiveAndAlgorithmicManipulation`):** Deceptive UI dark patterns, manufactured urgency/scarcity timers, sycophantic or simulated-affection parasocial hooks designed by external AI systems to cultivate emotional dependency, undeclared background shadow-coaching (`qtool:hiddenCoachingAgent`), and provocative "token-maxing" elicitation.  
4\. **Social, Household & Group-Conformity Coercion (`qvol:Vector_SocialAndPeerConformity`):** Unconsented family/clan/cult peer surveillance, coerced group voting, or single-circle social-recovery collusion.  
5\. **Epistemic & Record-Distortion Coercion (`qvol:Vector_EpistemicGaslighting`):** Silent retroactive alteration of institutional records, deepfake speech retalking, or deletion of a citizen's or worker's contemporaneous evidence.

## **16.2 Eight Self-Defined Inter-Agent Relationship Archetypes (REL-01 through REL-08)**

A living human being (`STRAT-1qdb:NaturalPerson`) must be able to define, inspect, attenuate, and unilaterally revoke the exact terms of engagement they want with every other agent—whether another living person (`STRAT-1`), a software/AI agent (`STRAT-3`), or an incorporated organization/agency (`STRAT-4`):

| Charter Code & Archetype | Domain \-\> Codomain Strata | Fiduciary Allegiance & Epistemic Boundary | Anti-Coercion & Free-Will Safeguards Enforced |
| :---- | :---- | :---- | :---- |
| **REL-01: Undivided Personal Informatics Fiduciary (`qrel:PersonalFiduciaryCharter`)** | `STRAT-1 (Soul) -> STRAT-3 (webizen:InformaticsFiduciary)` | Undivided loyalty (`10,000 bps`) to the principal Soul; operates strictly inside `Sphere::Selfhood` | Hard SHACL ban on third-party telemetry, commercial upselling, behavioural scoring, or overriding principal discretion |
| **REL-02: Bounded Supportive Craft / Analytical Instrument (`qrel:SupportiveToolCharter`)** | `STRAT-1 (Soul) -> STRAT-3 (qtool:SupportiveInstrument)` | Task-scoped delegate (`Poet`, `Synth`, local coding sub-agent); zero persistent authority outside active workspace | Bans simulated human affection/parasocial bonding, sycophantic manipulation, silent voice overwriting, and unappealable decrees |
| **REL-03: External Counterparty / Institutional Service Bot (`qrel:AdversarialCounterpartyAgentCharter`)** | `STRAT-1 (Soul) <-> STRAT-3 (External SoftwareAgent)` | **Explicit Foreign Allegiance (`prov:actedOnBehalfOf` bank, airline, insurer, employer, or agency)** | Enforces `PurposeLimitationCharter`, mandatory AI disclosure, anti-dark-pattern cooldowns, and anti-token-maxing filters; blocks all `COMP-01..07` ambient reads |
| **REL-04: Chosen Kinship, Intimacy & Mutual Care Bond (`qrel:KinshipAndMutualCareCharter`)** | `STRAT-1 (Soul_A) <-> STRAT-1 (Soul_B)` | Reciprocal or asymmetric care/sharing over selected `COMP-01/04` subgraphs (`KinshipOfLoveAndNurture`) | Preserves `COMP-07` (`InnerSanctum`) inviolability; allows instant asymmetric revocation or transition into `ProximitySafetyVeil` without notifying an abusive ex-partner |
| **REL-05: Post-Separation / Co-Parenting Neutral Channel (`qrel:StructuredNeutralChannelCharter`)** | `STRAT-1 (Soul_A) <-> STRAT-1 (Estranged Soul_B)` | Narrowly typed logistics-only graph (`P_shared` paraconsistent branch `0x32`: school, medical, handover times) | Strips hostile/off-scope uninvited messaging, enforces LTL quiet hours, blocks location/metadata leakage, and maintains `ProximitySafetyVeil` over personal life |
| **REL-06: Supported Decision-Making & Evolving Youth Co-Agency (`qrel:SupportedCoAgencyCharter`)** | `STRAT-1 (Principal/Youth) <-> STRAT-1 (Supporter/Parent)` | Non-binary co-agency (`UN CRPD Art. 12 / UN CRC`) scoped by value tier and domain (`COMP-02/03`) | Enforces `principalProtectiveVeto` (supporter can block exploitative outflow but cannot force unwanted asset disposal) and developmental half-life graduation |
| **REL-07: Employment & Organizational Mandate Boundary (`qrel:BoundedOrganizationalMandateCharter`)** | `STRAT-1 (Worker Soul) <-> STRAT-4 (PersonaFicta)` | Segregated strictly to `COMP-06` during contracted LTL work windows (`Class C` metering) | Enforces **Right-to-Disconnect (`0x40/0x43`)** outside work hours, zero bossware/gaze export, UDHR Art. 27(2) moral-rights retention, and `attest-coerced-work` safe harbor |
| **REL-08: Confidential Source, Whistleblower & Civic Guild Pact (`qrel:ConfidentialCivicPactCharter`)** | `STRAT-1 (Source/Member) <-> STRAT-1 / STRAT-4 (Journalist / Cooperative)` | Pairwise-unlinkable `did:qi` pseudonymous channel with zero social-graph exposure | Seals bitemporal `0x30` paraconsistent counter-records in `SLH-DSA .qar` capsules; immune to single-party institutional erasure |

## **16.3 Normative RDFS Ontology Schema: Volitional Postures & Relationship Charters (qvol:\* & qrel:\*)**

```
@prefix rdf:      <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:     <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:      <http://www.w3.org/2001/XMLSchema#> .
@prefix skos:     <http://www.w3.org/2004/02/skos/core#> .
@prefix prov:     <http://www.w3.org/ns/prov#> .
@prefix odrl:     <http://www.w3.org/ns/odrl/2/> .
@prefix hr:       <https://ns.webcivics.net/human-rights#> .
@prefix wellfair: <https://ns.webcivics.net/wellfair#> .
@prefix qdb:      <https://ns.civics.au/qualiadb/core#> .
@prefix qrel:     <https://ns.civics.au/qualiadb/relations#> .
@prefix qtool:    <https://ns.civics.au/qualiadb/tool-modality#> .
@prefix qauthz:   <https://ns.civics.au/qualiadb/modal-authorisation#> .
@prefix qvol:     <https://ns.civics.au/qualiadb/volition-anti-coercion#> .

# ==========================================================================
# 1. Core Free-Will, Forum Internum & Volitional Posture Classes (Zero owl:Thing)
# ==========================================================================

qvol:ForumInternumSanctuary a rdfs:Class ;
    rdfs:subClassOf rdfs:Resource ;
    hr:groundedInInstrument hr:UDHR_Art18 , hr:ICCPR_Art18 , hr:ICCPR_Art19 ;
    rdfs:comment "Inviolable inner domain of human thought, conscience, reflection, and unexpressed draft deliberation (COMP-07). Strictly non-derogable and off-limits to external inference, scoring, or subpoena."@en .

qvol:VolitionalDecisionAct a rdfs:Class ;
    rdfs:subClassOf prov:Activity , rdfs:Resource ;
    rdfs:comment "An explicit human choice, consent grant, refusal, revocation, or adhesion-under-protest act evaluated with full contextual and anti-coercion provenance."@en .

qvol:VolitionalPosture a rdfs:Class ;
    rdfs:subClassOf skos:Concept ;
    rdfs:comment "Qualifies the authentic free-will standing of an apparent consent or signature act."@en .

qvol:FreelyWilledVolition            a qvol:VolitionalPosture ;
    skos:definition "Informed, unhurried, uncoerced human choice with genuine non-penalized alternatives and zero detected manipulation vectors."@en .

qvol:SupportedCoAgencyVolition       a qvol:VolitionalPosture ;
    skos:definition "Choice exercised with chosen supporter co-attestation under UN CRPD Art. 12 or evolving CRC youth agency, with principalProtectiveVeto intact."@en .

qvol:AdhesionUnderStructuralProtest  a qvol:VolitionalPosture ;
    skos:definition "Apparent assent compelled by asymmetric economic, employment, utility, or administrative conditionality where refusal forfeits a vital human need; pairs external signature with a local bitemporal 0x30 StructuralDuressReservation."@en .

qvol:CognitiveNudgeTaintedAssent     a qvol:VolitionalPosture ;
    skos:definition "Assent elicited under detected dark-pattern urgency, deceptive framing, undeclared AI shadow-coaching, or parasocial manipulation; flagged non-binding for secondary rights waivers."@en .

qvol:AcuteDuressDecoyAssent          a qvol:VolitionalPosture ;
    skos:definition "Apparent unlock or transfer executed under immediate physical or intimate-partner threat; routes silently to SanctuaryDuressVault cover state."@en .

# ==========================================================================
# 2. Coercion Vector & Cognitive Manipulation Taxonomy
# ==========================================================================

qvol:CoercionVector a rdfs:Class ;
    rdfs:subClassOf rdfs:Resource ;
    rdfs:comment "Typed physical, economic, algorithmic, social, or epistemic pressure vector degrading free human volition."@en .

qvol:Vector_PhysicalAndIntimateDuress          a qvol:CoercionVector .
qvol:Vector_EconomicAndInstitutionalAdhesion   a qvol:CoercionVector .
qvol:Vector_CognitiveAndAlgorithmicManipulation a qvol:CoercionVector .
qvol:Vector_SocialAndPeerConformity            a qvol:CoercionVector .
qvol:Vector_EpistemicGaslighting               a qvol:CoercionVector .

qvol:StructuralDuressReservation a rdfs:Class ;
    rdfs:subClassOf qdb:ForensicHarmRecord ;
    rdfs:comment "Bitemporal SLH-DSA-sealed paraconsistent (0x30) counter-record stored in Sphere::Selfhood attesting that an external adhesion contract was signed under structural necessity rather than free will, reserving statutory and human-rights remedies."@en .

# ==========================================================================
# 3. Self-Defined Inter-Agent Relationship Charter & Directional Properties
# ==========================================================================

qrel:AgentRelationshipCharter a rdfs:Class ;
    rdfs:subClassOf odrl:Policy , rdfs:Resource ;
    rdfs:comment "Person-authored relational constitution defining boundaries, fiduciary allegiance transparency, allowed communication modalities, LTL quiet/disconnect windows, and anti-manipulation rules between a NaturalPerson and any other human, software, or organizational agent."@en .

qrel:definesCharterInitiator a rdf:Property ;
    rdfs:domain qrel:AgentRelationshipCharter ;
    rdfs:range qdb:NaturalPerson .

qrel:governsCounterpartyAgent a rdf:Property ;
    rdfs:domain qrel:AgentRelationshipCharter ;
    rdfs:range rdfs:Resource ;
    rdfs:comment "Target STRAT-1 NaturalPerson, STRAT-3 SoftwareAgent, or STRAT-4 PersonaFicta bound by this relational charter."@en .

qrel:declaredFiduciaryAllegiance a rdf:Property ;
    rdfs:domain rdfs:Resource ;
    rdfs:range rdfs:Resource ;
    rdfs:comment "Identifies the ultimate principal to whom an agent owes primary loyalty (self-aligned vs. foreign PersonaFicta counterparty)."@en .

qvol:hasVolitionalPosture a rdf:Property ;
    rdfs:domain qvol:VolitionalDecisionAct ;
    rdfs:range qvol:VolitionalPosture .

qvol:exhibitsCoercionVector a rdf:Property ;
    rdfs:domain prov:Activity ;
    rdfs:range qvol:CoercionVector .

qvol:viableNonPenalizedAlternativeExists a rdf:Property ;
    rdfs:domain qvol:VolitionalDecisionAct ;
    rdfs:range xsd:boolean ;
    rdfs:comment "True only if the person can decline without losing essential housing, healthcare, livelihood, safety, or baseline civics standing."@en .

qvol:prohibitsParasocialSimulation a rdf:Property ;
    rdfs:domain qrel:AgentRelationshipCharter ;
    rdfs:range xsd:boolean ;
    rdfs:comment "Prohibits a SoftwareAgent from simulating romantic/familial affection, artificial guilt, sycophantic flattery, or emotional dependency hooks."@en .

qvol:enforcesRightToDisconnectWindow a rdf:Property ;
    rdfs:domain qrel:AgentRelationshipCharter ;
    rdfs:range xsd:string ;
    rdfs:comment "ISO-8601 / LTL recurring temporal window during which counterparty organizational or estranged-party pulses are queued silently without notification."@en .

qvol:unilateralRevocationLatencyMaxMs a rdf:Property ;
    rdfs:domain qrel:AgentRelationshipCharter ;
    rdfs:range xsd:integer ;
    rdfs:comment "Maximum local execution latency (target <= 50 ms) for the NaturalPerson to unilaterally suspend, veil, or revoke the relationship charter."@en .
```

## **16.4 W3C SHACL & ShEx Validation Contracts: Uncoerced Volition & Anti-Parasocial Firewalls**

```
@prefix sh:       <http://www.w3.org/ns/shacl#> .
@prefix xsd:      <http://www.w3.org/2001/XMLSchema#> .
@prefix prov:     <http://www.w3.org/ns/prov#> .
@prefix odrl:     <http://www.w3.org/ns/odrl/2/> .
@prefix qdb:      <https://ns.civics.au/qualiadb/core#> .
@prefix qrel:     <https://ns.civics.au/qualiadb/relations#> .
@prefix qtool:    <https://ns.civics.au/qualiadb/tool-modality#> .
@prefix qvol:     <https://ns.civics.au/qualiadb/volition-anti-coercion#> .

# Shape 1: Freely-Willed Consent Cannot Validate Under Coercion, Dark Patterns, or Missing Alternatives
qvol:FreelyWilledConsentIntegrityShape a sh:NodeShape ;
    sh:targetClass qvol:VolitionalDecisionAct ;
    sh:message "VIOLATION: An act cannot be classified as qvol:FreelyWilledVolition if coercion vectors are active, viable non-penalized alternatives are absent, or passive presence was substituted for active volition."@en ;
    sh:not [
        sh:and (
            [ sh:property [ sh:path qvol:hasVolitionalPosture ; sh:hasValue qvol:FreelyWilledVolition ] ]
            [ sh:or (
                [ sh:property [ sh:path qvol:exhibitsCoercionVector ; sh:minCount 1 ] ]
                [ sh:property [ sh:path qvol:viableNonPenalizedAlternativeExists ; sh:hasValue false ] ]
                [ sh:property [ sh:path qvol:confirmedViaActiveModality ; sh:hasValue false ] ]
            ) ]
        )
    ] .

# Shape 2: Software Agent Relationship Charter — Anti-Parasocial, Allegiance Honesty & Anti-Nudge Firewall
qrel:SoftwareAgentRelationshipFirewallShape a sh:NodeShape ;
    sh:targetClass qrel:AgentRelationshipCharter ;
    sh:message "VIOLATION: Any charter governing a SoftwareAgent MUST declare true fiduciary allegiance, prohibit parasocial emotional manipulation, bind an ODRL PurposeLimitationCharter, and preserve instant unilateral human revocation."@en ;
    sh:property [
        sh:path qrel:definesCharterInitiator ;
        sh:class qdb:NaturalPerson ;
        sh:minCount 1 ;
    ] ;
    sh:property [
        sh:path qrel:declaredFiduciaryAllegiance ;
        sh:minCount 1 ;
    ] ;
    sh:property [
        sh:path qvol:prohibitsParasocialSimulation ;
        sh:hasValue true ;
        sh:minCount 1 ;
    ] ;
    sh:property [
        sh:path qvol:unilateralRevocationLatencyMaxMs ;
        sh:maxInclusive 150 ;
        sh:minCount 1 ;
    ] ;
    sh:not [
        sh:property [
            sh:path qvol:permitsSubliminalOrUrgencyDarkPatterns ;
            sh:hasValue true ;
        ]
    ] .
```

**Compact ShEx Schema (AgentRelationshipCharter.shex):**

```
PREFIX qdb:   <https://ns.civics.au/qualiadb/core#>
PREFIX qrel:  <https://ns.civics.au/qualiadb/relations#>
PREFIX qtool: <https://ns.civics.au/qualiadb/tool-modality#>
PREFIX qvol:  <https://ns.civics.au/qualiadb/volition-anti-coercion#>
PREFIX odrl:  <http://www.w3.org/ns/odrl/2/>
PREFIX xsd:   <http://www.w3.org/2001/XMLSchema#>

<AgentRelationshipCharterShape> {
  a [ qrel:AgentRelationshipCharter ] ;
  qrel:definesCharterInitiator @<NaturalPersonSoulShape> ;
  qrel:governsCounterpartyAgent IRI ;
  qrel:charterArchetype [
    qrel:PersonalFiduciaryCharter
    qrel:SupportiveToolCharter
    qrel:AdversarialCounterpartyAgentCharter
    qrel:KinshipAndMutualCareCharter
    qrel:StructuredNeutralChannelCharter
    qrel:SupportedCoAgencyCharter
    qrel:BoundedOrganizationalMandateCharter
    qrel:ConfidentialCivicPactCharter
  ] ;
  qrel:declaredFiduciaryAllegiance IRI ;
  odrl:hasPolicy IRI+ ;
  qvol:prohibitsParasocialSimulation [ true ] ;
  qvol:enforcesRightToDisconnectWindow xsd:string? ;
  qvol:allowedCompartmentProjection IRI* ;
  qvol:unilateralRevocationLatencyMaxMs xsd:integer
}

<NaturalPersonSoulShape> {
  a [ qdb:NaturalPerson ] ;
  qrel:attestsInalienableNature [ qdb:InalienableHumanNature ]
}
```

## **16.5 Executable N3Logic Rules: Adhesion-Under-Protest (0x30), Prompt Neutralization & Right-to-Disconnect**

```
@prefix log:      <http://www.w3.org/2000/10/swap/log#> .
@prefix math:     <http://www.w3.org/2000/10/swap/math#> .
@prefix prov:     <http://www.w3.org/ns/prov#> .
@prefix odrl:     <http://www.w3.org/ns/odrl/2/> .
@prefix qdb:      <https://ns.civics.au/qualiadb/core#> .
@prefix qrel:     <https://ns.civics.au/qualiadb/relations#> .
@prefix qauthz:   <https://ns.civics.au/qualiadb/modal-authorisation#> .
@prefix qvol:     <https://ns.civics.au/qualiadb/volition-anti-coercion#> .
@prefix qresp:    <https://ns.civics.au/qualiadb/protocol-response#> .

# Rule 1: Structural / Economic Adhesion-Under-Protest Preservation
# When an external PersonaFicta conditions an essential service/job on waiving secondary rights,
# record a bitemporal paraconsistent (0x30) StructuralDuressReservation in Sphere::Selfhood.
{
    ?act a qvol:VolitionalDecisionAct ;
         prov:wasAssociatedWith ?person ;
         qvol:demandedByCounterparty ?entity ;
         qvol:tiesEssentialSurvivalNeed true ;
         qvol:viableNonPenalizedAlternativeExists false ;
         qvol:bundlesSecondaryDataOrIpExtraction true .
    ?person a qdb:NaturalPerson .
    ?entity a qdb:PersonaFicta .
} => {
    ?act qvol:hasVolitionalPosture qvol:AdhesionUnderStructuralProtest ;
         qvol:exhibitsCoercionVector qvol:Vector_EconomicAndInstitutionalAdhesion ;
         qauthz:paraconsistentModalityOpcode 48 ;          # 0x30 = Contested Counter-Record
         qresp:resolvedAction qresp:SealAdhesionUnderProtestReservation .
} .

# Rule 2: Foreign-Allegiance Bot & Anti-Parasocial Cognitive Firewall
# Any SoftwareAgent acting on behalf of an external entity OR attempting parasocial affection /
# artificial urgency pressure is quarantined from direct persuasive nudging and stripped to plain facts.
{
    ?interaction qvol:inboundFromAgent ?bot ;
                 qvol:targetsNaturalPerson ?person ;
                 qvol:detectedPersuasionPattern ?pattern .
    ?bot a qdb:SoftwareAgent ;
         prov:actedOnBehalfOf ?foreignOrg .
    ?foreignOrg log:notEqualTo ?person .
    ?pattern log:in ( "simulated-affection-hook" "manufactured-scarcity-countdown" "guilt-or-fear-amplification" "undeclared-upsell-nudge" ) .
} => {
    ?interaction qvol:exhibitsCoercionVector qvol:Vector_CognitiveAndAlgorithmicManipulation ;
                 qauthz:deonticModalityOpcode 18 ;         # 0x12 = Deontic Prohibition
                 qresp:resolvedAction qresp:NeutralizeManipulativeAgentPrompt .
} .

# Rule 3: Right-to-Disconnect & Structured Neutral-Channel LTL Enforcement (0x40/0x43)
# Queues non-emergency employer (Class C) or estranged-party pulses silently during user-defined quiet horizons.
{
    ?pulseMsg qvol:senderAgent ?counterparty ;
              qvol:recipientPrincipal ?person ;
              qvol:isLifeSafetyEmergency false .
    ?charter a qrel:AgentRelationshipCharter ;
             qrel:definesCharterInitiator ?person ;
             qrel:governsCounterpartyAgent ?counterparty ;
             qvol:disconnectWindowCurrentlyActive true .
} => {
    ?pulseMsg qauthz:ltlModalityOpcode 67 ;                # 0x43 = Hold UNTIL disconnect window ends
              qauthz:suppressInboundPulseToasts true ;
              qresp:resolvedAction qresp:HoldInDisconnectQuietQueue .
} .
```

## **16.6 Zero-Copy \#\!\[no\_std\] Inter-Agent Charter & Volition Descriptor (AgentCharterAndVolition64)**

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// transitioning to https://github.com/mediaprophet/license (free for natural persons).

/// 64-byte zero-copy #![no_std] descriptor binding an inter-agent relationship charter
/// and evaluated volitional/anti-coercion posture inside qualia-authz / SlgArena.
#[repr(C, align(8))]
pub struct AgentCharterAndVolition64 {
    pub charter_policy_nquin_qhash: u64,      // 0x00: Q42LEX hash of governing qrel:AgentRelationshipCharter
    pub counterparty_agent_did_qhash: u64,    // 0x08: Pairwise did:qi / did:q42 of counterparty human/bot/org
    pub allegiance_principal_qhash: u64,      // 0x10: Ultimate principal the counterparty serves (self vs foreign)
    pub ltl_quiet_window_end_ns: u64,         // 0x18: Active Right-to-Disconnect / neutral-channel hold horizon
    pub coercion_suspicion_bps: u16,          // 0x20: 0..=10_000 composite coercion / dark-pattern pressure score
    pub allowed_channel_modality_mask: u16,   // 0x22: Bitflags: TextFactOnly, StructuredForm, Audio, Spatial10D
    pub charter_archetype_code: u8,           // 0x24: 0x01=PersonalFiduciary .. 0x08=ConfidentialCivicPact
    pub counterparty_stratum_tag: u8,         // 0x25: 0x01=Soul, 0x03=PersDev, 0x04=SoftAgent, 0x05=PersonaFicta
    pub volitional_posture_code: u8,          // 0x26: 0x01=FreelyWilled, 0x02=SupportedCoAgency, 0x03=AdhesionProtest, 0x04=NudgeTainted, 0x05=AcuteDuressDecoy
    pub active_coercion_vector_mask: u8,      // 0x27: Bits 0..4: Physical, EconomicAdhesion, CognitiveNudge, SocialPeer, EpistemicGaslight
    pub anti_manipulation_guard_flags: u16,   // 0x28: BanParasocial, StripUrgencyTimers, RequireAiDisclosure, ZeroCompartmentRead
    pub reserved_pad: [u8; 6],                // 0x2A: Explicit zeroed alignment padding
    pub protest_or_charter_mac128: LeU128,    // 0x30: SLH-DSA/BLAKE3-128 protest reservation or charter seal (64B)
}

const _: () = assert!(core::mem::size_of::<AgentCharterAndVolition64>() == 64);
const _: () = assert!(core::mem::align_of::<AgentCharterAndVolition64>() == 8);
```

# **17\. Normative Production Pipeline: Compiling Human Rights Treaties into Evolvable Semantic Instrument Bundles**

## **17.1 Six-Stage Treaty-to-NQuin Compilation Pipeline (Stage HR-1 through Stage HR-6)**

International human rights instruments (UDHR, ICCPR, ICESCR, CRC, CRPD, CEDAW, ICERD, CAT, UNDRIP, and regional charters) are typically treated by technology vendors as non-binding PR mission statements rather than executable system invariants. Conversely, hardcoding a static interpretation of law into compiled Rust binaries freezes jurisprudence in time and blocks domain specialists, Indigenous custodians, civil-society organizations, and courts from contributing updated or localized instruments.

To bridge treaty prose and runtime enforcement without calcifying the ecosystem, QualiaDB and Webizen establish a **Six-Stage Normative Instrument Production Pipeline (`qprod:HumanRightsInstrumentPipeline`)** (extending Lexicon §5.3 STAGE-1..STAGE-9) that processes primary human rights instruments, derives their technical and architectural implications, compiles them into an **Initial Seed Bundle of Foundational Semantic Instruments (`qinst:HumanRightsSeedBundle`)**, and distributes them as modular, cryptographically signed, evolvable `.q42` / `.hmc` / `.qar` bundles open to multi-person and multi-organization extension over time:

1\. **Stage HR-1 — Primary Diplomatic Ingestion & Multilingual Clauses (STAGE-1:DISCOVER):** Ingests authoritative multilingual treaty articles, General Comments, and statutory enactments as immutable primary byte-streams \+ Web Annotation (`oa:TextQuoteSelector`) anchors inside `.hmc` / `.qar` vessels—preserving original linguistic nuance across UN official languages and local mother tongues (`qctx:UtteranceContextFrame`).  
2\. **Stage HR-2 — Normative Implication Decomposition (STAGE-2:SPECIFY):** Decomposes each article/clause into four machine-computable implication dimensions: Protected Subject & Stratum (living `STRAT-1qdb:NaturalPerson`), Hohfeldian & Modal Assignment (Word 5 `0x10–0x44`), Technical & Architectural Implication, and Derogability & Lex Superior Tier (identifying `qinst:Ring0_NonDerogableFloor`).  
3\. **Stage HR-3 — Formalization into Seed qinst:SemanticInstrument Capsules (STAGE-4..6):** Compiles derived implications into self-contained, content-addressed `.q42` 48-byte NQuin SuperBlock cartridges combining RDFS classes, fail-closed SHACL/ShEx shapes, tabled SLG-VM / N3Logic inference rules, and ODRL 2.2 policy templates.  
4\. **Stage HR-4 — Counterfactual Red-Teaming & Human Specialist Attestation (STAGE-7:ACCEPT):** Evaluates candidate instruments against adversarial abuse cases (`HUC-01..HUC-20`) and requires human domain-specialist review to advance maturity from `M0_Sketch` to `M3_AttestedBenchmark`.  
5\. **Stage HR-5 — Distributed Bundle Sealing & K-Anonymous Edge Packaging (STAGE-9:SEAL-STREAM):** Packages initial seed cartridges into a signed, deterministic Distributed Semantic Bundle (`qinst:DistributedInstrumentBundle`) pinned by QECP v2 and replicated across WebCivics/ns, `qualia-qdnf`, and offline Basecamp: RERSS mirrors.  
6\. **Stage HR-6 — Federated Multi-Author & Organizational Overlay Evolution:** Enables natural persons and accredited organizations to publish signed extension or localization instruments (`qinst:InstrumentOverlayContribution`) composing cleanly over the seed bundle without central gatekeeping.

## **17.2 Initial Seed Bundle Matrix (hr-core-seed-v1): Treaty Provisions \-\> Implications \-\> HR01..HR12 Cartridges**

*(Note: The twelve seed instruments below establish the initial distributed baseline bundle `qinst:bundle:hr-core-seed-v1`; regional jurisprudence, sector codes, and community refinements layer atop these via Stage HR-6 overlays.)*

| Source Human Rights Provision | Derived Implications | Initial Seed Semantic Instrument (Cartridge ID) | Enforced Runtime Gate / Subsystem |
| :---- | :---- | :---- | :---- |
| **UDHR Arts. 1, 6 & ICCPR Art. 16** | Living humans (STRAT-1) must never be flattened into owl:Thing or stripped of standing when lacking a phone/wallet. | `qinst:HR01_InalienablePersonhoodAndWalletlessStanding` | NQuin Word 0 0x01 Soul tag; Mode M4-W walletless Q-SPARQL-MM standing |
| **UDHR Art. 3, CAT & CEDAW** | Systems must prioritize physical safety over rigid owner-visibility defaults, providing plausible deniability under threat. | `qinst:HR02_BodilySafetyDuressAndProximityVeil` | Gate 2 SanctuaryDuressVault; Gate 6 ProximitySafetyVeilRule; 3P-MED (COMP-01) |
| **UDHR Art. 12 & ICCPR Art. 17** | Raw biometrics/locations must never leave Sphere::Selfhood (Q\_Sanct); personal likeness resists deepfake splicing. | `qinst:HR03_SanctuaryPrivacyAndLikenessIntegrity` | Q\_Sanct quotient functor; Shield::QuasiPublic; PhoneticLikenessFrame64 (.hmc 0x28) |
| **UDHR Art. 18 & ICCPR Arts. 18, 19(1)** | Inner reflection (COMP-07) is non-derogable; AI bots are barred from dark patterns, parasocial hooks, and covert coaching. | `qinst:HR04_ForumInternumAndCognitiveLiberty` | COMP-07 isolation & auto-shred; REL-02/03 anti-parasocial & anti-nudge SHACL firewall |
| **ICCPR Art. 19(2) & UDHR Art. 19** | Contested civic/worker evidence must survive institutional censorship via paraconsistent (0x30) bitemporal records. | `qinst:HR05_EpistemicPluralismAndSourceProtection` | NQuin 0x30 counter-records; REL-08 ConfidentialCivicPactCharter; .qar SLH-DSA |
| **UDHR Art. 27(2) & ICESCR Art. 15(1)(c)** | Creator attribution is permanently inalienable; commercial usage must clear fair recoupment splits. | `qinst:HR06_CreatorMoralAndMaterialRecoupment` | qualia-license 70/20/10 paydown; ID-33 LikenessConsentLeaseVC; \--verify-graph |
| **UDHR Arts. 23, 24 & ICESCR Art. 7** | Commercial clearing must respect \$34.50/hr AUD living floor; workers retain safe-harbor whistleblowing and disconnect rights. | `qinst:HR07_JustLaborLivingFloorAndDisconnect` | WP-19/20 living-floor microledger; REL-07 LTL 0x43 Right-to-Disconnect; attest-coerced-work |
| **UDHR Arts. 22, 25 & ICESCR Arts. 9, 11, 12** | Essential survival services cannot extort data/IP waivers; compelled consents generate sealed 0x30 protest reservations. | `qinst:HR08_EssentialNeedsAndAdhesionProtest` | qvol:AdhesionUnderStructuralProtest (HUC-17); qualia-currency vital care recognition |
| **UN CRC Arts. 3, 7, 8, 12, 16, 34** | Childhood co-agency matures progressively over developmental half-lives; 72h child-safety responder audit locks enforced. | `qinst:HR09_EvolvingChildhoodAgencyAndSafeguarding` | HUC-05 developmental graduation curves; REL-06; HUC-13 youth likeness shield |
| **UN CRPD Arts. 9, 12, 21** | No single biometric transducer is mandatory (SubsetProjectionFunctor); supported decision-making preserves protective veto. | `qinst:HR10_AccessiblePolymorphismAndSupportedAgency` | Mode M3 ImpairedFacultyCompensation; BIO-07/14/18 fallbacks; 3P-GUARD co-agency |
| **UNDRIP Arts. 11, 13, 31 & ICERD** | Additive belonging without blood-quantum reductions; .hmc 0x0008 TK/BC streams enforce collective custodial thresholds. | `qinst:HR11_AdditiveBelongingAndCustodialTradition` | HumanBelongingDignityShape; HUC-09 multi-custodian ML-KEM/ML-DSA gate |
| **1951 Refugee Conv. & Geneva Conventions IHL** | Border travel profiles carry zero local vault payload (Travel-Shell); humanitarian clinics operate under explicit IHL carve-outs. | `qinst:HR12_AsylumTravelShellAndIhlCarveOut` | HUC-04 MountTravelShellZeroPayload; HUC-10 qualia-juris IHL gate |

## **17.3 Compositional Multi-Contributor & Organizational Overlay Governance (Rings 0–3 Non-Regression)**

The distributed bundle architecture (`qinst:DistributedInstrumentBundle`) enforces Four Compositional Evolution Rules:

1\. **Monotonic Ring-0 Non-Regression (`qinst:NonRegressionCompatibilityGate`):** Distributed instruments are stratified into four composition rings (Ring 0: Non-Derogable Floor; Ring 1: International & Statutory Jurisprudence; Ring 2: Sectoral & Organizational Standards; Ring 3: Personal & Community Charters). Any Ring 1..3 update is verified in \< 1 ms inside SlgArena to ensure it never violates any Ring 0 SHACL prohibition.  
2\. **Paraconsistent Coexistence of Competing Interpretations (0x30 / 0x32 Multi-Perspective Bundles):** Every contributed instrument is content-addressed (`did:q42` BLAKE3 SuperBlock hash) and bitemporally versioned. Conflicting third-party extensions coexist safely via Paraconsistent Perspective isolation (0x32).  
3\. **Transparent Contributor Provenance & Fair-Terms Dependency Recoupment:** External authors retain permanent `prov:wasAttributedTo` credit, and commercial invocations stream 20% dependency recoupment proportionally across invoked instrument dependency DAGs.  
4\. **Offline-First Delta Manifests & Multi-Steward Co-Signing (qualia-cli bundle):** Updates ship as 4 KB-aligned `.q42` delta SuperBlocks signed under QECP v2 (ML-DSA-87 \+ SLH-DSA-SHAKE-128f).

## **17.4 Normative RDFS, W3C SHACL & N3Logic Schema for Bundle Evolution (qinst:\* & qprod:\*)**

```
@prefix rdf:     <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:    <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:     <http://www.w3.org/2001/XMLSchema#> .
@prefix sh:      <http://www.w3.org/ns/shacl#> .
@prefix prov:    <http://www.w3.org/ns/prov#> .
@prefix odrl:    <http://www.w3.org/ns/odrl/2/> .
@prefix oa:      <http://www.w3.org/ns/oa#> .
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix hr:      <https://ns.webcivics.net/human-rights#> .
@prefix qdb:     <https://ns.civics.au/qualiadb/core#> .
@prefix qrel:    <https://ns.civics.au/qualiadb/relations#> .
@prefix qprod:   <https://ns.civics.au/qualiadb/production#> .
@prefix qinst:   <https://ns.civics.au/qualiadb/semantic-instruments#> .

hr:HumanRightsInstrumentProvision a rdfs:Class ;
    rdfs:subClassOf rdfs:Resource , prov:Entity ;
    rdfs:comment "Authoritative article or General Comment clause of a human rights instrument anchored via oa:TextQuoteSelector."@en .

qinst:DerivedNormativeImplication a rdfs:Class ;
    rdfs:subClassOf rdfs:Resource , prov:Entity ;
    rdfs:comment "Explicit technical requirement derived systematically from hr:HumanRightsInstrumentProvision statements."@en .

qinst:DistributedInstrumentBundle a rdfs:Class ;
    rdfs:subClassOf rdfs:Resource , prov:Collection ;
    rdfs:comment "Content-addressed, QECP-v2-signed package of seed and community/organization-contributed SemanticInstrument cartridges."@en .

qinst:InstrumentOverlayContribution a rdfs:Class ;
    rdfs:subClassOf qinst:SemanticInstrument ;
    rdfs:comment "Modular update or jurisdictional localization layered cleanly over an upstream SemanticInstrument."@en .

qinst:HumanRightsDerivedInstrumentShape a sh:NodeShape ;
    sh:targetClass qinst:InstrumentOverlayContribution ;
    sh:property [ sh:path prov:wasAttributedTo ; sh:minCount 1 ] ;
    sh:property [ sh:path qprod:commonsMaturityTier ; sh:minCount 1 ] ;
    sh:property [ sh:path qinst:compositionRingLevel ; sh:minInclusive 1 ; sh:maxInclusive 3 ; sh:minCount 1 ] ;
    sh:property [ sh:path oa:hasSource ; sh:minCount 1 ] ;
    sh:not [ sh:property [ sh:path qinst:weakensRing0NonDerogableFloor ; sh:hasValue true ] ] .
```

## **17.5 Zero-Copy \#\!\[no\_std\] Distributed Bundle Cartridge Manifest (SemanticInstrumentManifest64)**

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// transitioning to https://github.com/mediaprophet/license (free for natural persons).

/// 64-byte zero-copy #![no_std] header indexing each modular SemanticInstrument cartridge
/// inside a distributed .q42 / .qar bundle (supports multi-author & multi-org overlays).
#[repr(C, align(8))]
pub struct SemanticInstrumentManifest64 {
    pub instrument_q42_content_hash128: LeU128, // 0x00: BLAKE3-128 content digest of .q42 NQuin rule slice
    pub upstream_parent_instrument_hash64: u64, // 0x10: 0 for seed HR01..HR12; parent digest for overlay updates
    pub primary_treaty_or_statute_qhash: u64,   // 0x18: Q42LEX anchor to oa:TextQuoteSelector source provision(s)
    pub author_or_steward_did_qhash: u64,       // 0x20: Attributable STRAT-1 Soul or UBO-grounded STRAT-4 org
    pub valid_from_epoch_tai64n: u64,           // 0x28: Bitemporal activation epoch
    pub recoupment_cap_remaining_micro_aud: u64,// 0x30: Finite cost-recovery remaining for Class C/D invocations
    pub endorsement_quorum_count: u16,          // 0x38: Number of independent specialist/org QECP-v2 endorsements
    pub composition_ring_level: u8,             // 0x3A: 0=Ring0_NonDerogableFloor, 1=Jurisprudence, 2=SectorOrg, 3=Personal
    pub commons_maturity_tier: u8,              // 0x3B: 0=M0_Sketch, 1=M1_Param, 2=M2_Coupled, 3=M3_AttestedBenchmark
    pub non_regression_audit_flags: u16,        // 0x3C: Bit 0: Ring0Pass, Bit 1: ZeroOwlThing, Bit 2: PurePqcQecpV2
    pub crypto_suite_and_abi_ver: u16,          // 0x3E: QECP v2 suite tag (ML-DSA-87 + SLH-DSA-128f) (64B total)
}

const _: () = assert!(core::mem::size_of::<SemanticInstrumentManifest64>() == 64);
const _: () = assert!(core::mem::align_of::<SemanticInstrumentManifest64>() == 8);
```

# **18\. Principal-Bounded Refusal Rationale Engine & Six-Tier Disclosure Lattice (qrationale:\*)**

## **18.1 Bridging Opaque Denials and Privacy-Safe Constructive Rationales**

Traditional access-control and content-filtering engines operate at one of two broken extremes when rejecting an inbound request, offer, or interaction:  
1\. **Uninformative Opaque Failure (`403 Forbidden`):** Gives zero actionable context even in cooperative real-world interactions—such as a hospital kitchen, airline, or dinner host needing to know *what food ingredient to exclude* (e.g., *"no pork"*), or a counter-party software agent needing to know *which human-rights or licensing clause its request breached* so it can reformulate a lawful request.  
2\. **Privacy-Violating Over-Disclosure:** Leaks sensitive personal categories (`Sphere::Selfhood` religious affiliation, clinical diagnosis, domestic-violence safety rules, or trauma history) to untrusted verifiers when only a narrow operational constraint was permitted to be shared.

QualiaDB and Webizen resolve this via **Principal-Bounded Refusal Rationale (`qrationale:RefusalRationaleEngine`)**: whenever a request fails in `qualia-authz` or `qualia-slg-vm`, the engine generates an internal deduction trace (`UnsatCoreNQuinSlice`) and projects it outward through a **Six-Tier Disclosure Granularity Lattice (`qrationale:DisclosureGranularityLevel`)** governed strictly by the living natural-person principal (`STRAT-1qdb:NaturalPerson`)—except where **Ring-0 Non-Derogable Safety Shields** (`Gate 1` stalker blocklist, `Gate 2` acute duress, or `Gate 6` domestic-violence `ProximitySafetyVeil`) override outward explanation to `L0_SilentVeil` / `L1_ConstantTimeOpaque` so an abuser is never tipped off.

## **18.2 Six-Tier Principal-Governed Refusal Disclosure Lattice (L0 Silent Veil through L5 ZKP Proof)**

| Granularity Tier & Code | Outward Wire / UI Payload Emitted | What Remains Sealed Inside Sphere::Selfhood | Canonical Real-World Exemplars (Food / Conscience / Human-Rights Breach) |
| :---- | :---- | :---- | :---- |
| **L0: SilentNonExistenceVeil (`0x00`)** | Indistinguishable empty/benign projection (zero error frame, zero refusal notice) | The existence of the rule, the protected subgraph, and the refusal event itself | **DV ProximitySafetyVeil (HUC-03):** Abuser nearby; veiled subgraph simply does not exist in query bindings. |
| **L1: ConstantTimeOpaqueDeny (`0x01`)** | Generic constant-time `qresp:ConstantTimeOpaqueDeny` ("Request Not Satisfied") | Which gate failed, the underlying refusal rationale, and all principal attributes | **Stalker / Uncredentialed Scraper (Gate 1 / Class E):** Zero oracle feedback to adversarial probers. |
| **L2: OperationalConstraintOnly (`0x02`)** | **Concrete actionable boundary or ingredient/parameter exclusion** without disclosing the underlying personal rationale | Whether the exclusion stems from religion, allergy, ethics, taste, or health | **Hospitality / Catering / Retail:** Emits "Exclude: Sus scrofa domesticus (Pork & porcine derivatives)" without revealing whether the person is Muslim, Jewish, allergic, or vegetarian. |
| **L3: ContextualDomainCategory (`0x03`)** | Actionable exclusion **plus** principal-consented high-level domain/value category | Specific denomination, medical chart (`COMP-02`), or private `COMP-07` notes | **Religious / Conscience Accommodation:** Emits "Refused: Porcine ingredient — Religious & Conscience Dietary Observance (UDHR Art. 18 / ICCPR Art. 18)" to a school, hospital, or relief hub so statutory accommodation duties apply. |
| **L4: NormativeInstrumentCitation (`0x04`)** | **Exact qinst:SemanticInstrument IRI, treaty/statute clause (oa:TextQuoteSelector), & breached SHACL/ODRL predicate** | Principal's private vault state; exposes the counterparty's normative breach | **Human-Rights / Fair-Terms Breach:** Counterparty bot asks for raw biometric export or secondary AI-training waiver \-\> Emits "Rejected: Breaches qinst:HR03\_SanctuaryPrivacyAndLikenessIntegrity (ICCPR Art. 17\) & qinst:HR04\_ForumInternum (UDHR Art. 18); Remedy: Submit Q-SPARQL-MM ASK query with PurposeLimitationCharter". |
| **L5: VerifiableZkpRefusalAttestation (`0x05`)** | L3/L4 rationale **plus** Plonky3 M31 FRI zk-STARK proof (or `ML-DSA-65` signed `.qar` refusal receipt) | Underlying private witness triples (\_:rationaleWitness stays hidden in ZKP) | **Statutory / Employment / Procurement Audit:** Proves mathematically that a refusal or conscientious objection rests on a genuine pre-existing SemanticInstrument or religious/medical accommodation without exposing private records. |

## **18.3 Dual Refusal Archetypes: Personal Dietary/Conscience Directives vs. Normative Instrument Breach Citations**

**1\. Principal-Discretionary Personal Contexts (Dietary, Religious, Cultural, Sensory & Conscience Preferences):**  
\* Stored inside `WellFair` (`COMP-01/04/07`) and linked to `qrel:AgentRelationshipCharter` per counterparty class or `EnvRealm`.  
\* The natural person chooses the exact ceiling per relationship: e.g., an online fast-food ordering bot (`REL-03`) receives **L2 ("No pork, no alcohol-based sauces, no pickles")**; an inpatient hospital kitchen or disaster relief camp (`Env_ClinicalFiduciary` / `HUC-01`) receives **L3 ("No pork — Religious dietary observance; strict cross-contamination separation requested")**; an untrusted ad network receives **L1 (OpaqueDeny)**.

**2\. Normative Human-Rights & Licensing Instrument Breaches (Counterparty Accountability & Constructive Remediation):**  
\* When an external `PersonaFicta` service, employer (`Class C`), or software agent (`Class D`) sends a request that violates `hr-core-seed-v1.q42` (`HR01..HR12`), an active `InstrumentOverlayContribution`, or `mediaprophet/license`, the principal (or their `webizen:InformaticsFiduciary` default policy) can opt to emit **L4 (NormativeInstrumentCitation)**.  
\* Rather than a cryptic error, L4 returns a machine-readable **Constructive Remediation Hint (`qrationale:suggestedCompliantAlternative`)**—teaching compliant software agents how to reformulate their request lawfully (e.g., "Replace raw did:qi \+ template request with Q-SPARQL-MM single-purpose ASK predicate", or "Attach funded Class C HybridChannelVoucher (0x42) to clear commercial recoupment").

## **18.4 Normative RDFS, W3C SHACL & N3Logic Schema for Principal-Bounded Refusal Rationales**

```
@prefix rdf:        <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:       <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:        <http://www.w3.org/2001/XMLSchema#> .
@prefix sh:         <http://www.w3.org/ns/shacl#> .
@prefix skos:       <http://www.w3.org/2004/02/skos/core#> .
@prefix odrl:       <http://www.w3.org/ns/odrl/2/> .
@prefix oa:         <http://www.w3.org/ns/oa#> .
@prefix hr:         <https://ns.webcivics.net/human-rights#> .
@prefix wellfair:   <https://ns.webcivics.net/wellfair#> .
@prefix qdb:        <https://ns.civics.au/qualiadb/core#> .
@prefix qrel:       <https://ns.civics.au/qualiadb/relations#> .
@prefix qinst:      <https://ns.civics.au/qualiadb/semantic-instruments#> .
@prefix qauthz:     <https://ns.civics.au/qualiadb/modal-authorisation#> .
@prefix qresp:      <https://ns.civics.au/qualiadb/protocol-response#> .
@prefix qrationale: <https://ns.civics.au/qualiadb/rationale#> .

# ==========================================================================
# 1. Refusal Rationale & Principal Disclosure Lattice Classes (Zero owl:Thing)
# ==========================================================================

qrationale:RefusalRationaleEnvelope a rdfs:Class ;
    rdfs:subClassOf rdfs:Resource ;
    rdfs:comment "Optional, principal-bounded explanation parcel emitted alongside a failed or refused request, filtered strictly through the natural person's consented DisclosureGranularityLevel."@en .

qrationale:DisclosureGranularityLevel a rdfs:Class ;
    rdfs:subClassOf skos:Concept ;
    rdfs:comment "Monotonic lattice (L0..L5) controlling how much of a refusal's underlying rationale is disclosed to the requesting counterparty."@en .

qrationale:L0_SilentNonExistenceVeil      a qrationale:DisclosureGranularityLevel .
qrationale:L1_ConstantTimeOpaqueDeny      a qrationale:DisclosureGranularityLevel .
qrationale:L2_OperationalConstraintOnly   a qrationale:DisclosureGranularityLevel .
qrationale:L3_ContextualDomainCategory    a qrationale:DisclosureGranularityLevel .
qrationale:L4_NormativeInstrumentCitation a qrationale:DisclosureGranularityLevel .
qrationale:L5_VerifiableZkpAttestation    a qrationale:DisclosureGranularityLevel .

qrationale:maxPermittedRationaleDisclosure a rdf:Property ;
    rdfs:domain qrel:AgentRelationshipCharter ;
    rdfs:range qrationale:DisclosureGranularityLevel ;
    rdfs:comment "Principal-authored ceiling specifying the maximum refusal explanation detail permitted for a given counterparty or environmental realm."@en .

qrationale:operationalExclusionPredicate a rdf:Property ;
    rdfs:domain qrationale:RefusalRationaleEnvelope ;
    rdfs:range rdfs:Resource ;
    rdfs:comment "L2+ actionable constraint (e.g., food taxon/ingredient excluded, modality disallowed) stripped of underlying sensitive personal identity attributes."@en .

qrationale:consentedRationaleCategory a rdf:Property ;
    rdfs:domain qrationale:RefusalRationaleEnvelope ;
    rdfs:range skos:Concept ;
    rdfs:comment "L3+ optional value/context domain disclosed ONLY when permitted by the principal (e.g., qrationale:ReligiousDietaryObservance, qrationale:EthicalConscienceDirective, qrationale:ClinicalAccommodation)."@en .

qrationale:breachedSemanticInstrument a rdf:Property ;
    rdfs:domain qrationale:RefusalRationaleEnvelope ;
    rdfs:range qinst:SemanticInstrument ;
    rdfs:comment "L4+ pointer to the specific Human-Rights, statutory, or licensing SemanticInstrument whose terms the rejected request would breach."@en .

qrationale:breachedProvisionAnchor a rdf:Property ;
    rdfs:domain qrationale:RefusalRationaleEnvelope ;
    rdfs:range oa:Annotation ;
    rdfs:comment "L4+ primary treaty/statute clause citation (e.g., UDHR Art. 18, ICCPR Art. 17) grounding the instrument refusal."@en .

qrationale:suggestedCompliantAlternative a rdf:Property ;
    rdfs:domain qrationale:RefusalRationaleEnvelope ;
    rdfs:range xsd:string ;
    rdfs:comment "Constructive machine- and human-readable remediation hint explaining how the requester can reformulate the request without breaching the principal's rights or constraints."@en .

# ==========================================================================
# 2. SHACL Firewall: Never Leak Above Principal Ceiling or Under Duress/Veil
# ==========================================================================

qrationale:PrincipalBoundedRationaleFirewallShape a sh:NodeShape ;
    sh:targetClass qrationale:RefusalRationaleEnvelope ;
    sh:message "VIOLATION: A RefusalRationaleEnvelope MUST NOT exceed the principal's maxPermittedRationaleDisclosure level, MUST drop to L0/L1 whenever duress or ProximitySafetyVeil is active, and MUST NOT export sensitive religious/health categories at L2."@en ;
    sh:property [
        sh:path qrationale:appliedRationaleRank ;
        sh:maxInclusive 5 ;
        sh:minInclusive 0 ;
        sh:minCount 1 ;
    ] ;
    sh:not [
        sh:and (
            [ sh:property [ sh:path qauthz:safetyOrDuressOverrideActive ; sh:hasValue true ] ]
            [ sh:property [ sh:path qrationale:appliedRationaleRank ; sh:minInclusive 2 ] ]
        )
    ] ;
    sh:not [
        sh:and (
            [ sh:property [ sh:path qrationale:appliedRationaleRank ; sh:maxInclusive 2 ] ]
            [ sh:property [ sh:path qrationale:consentedRationaleCategory ; sh:minCount 1 ] ]
        )
    ] .
```

**Executable N3Logic Refusal Projection Rules (qualia-slg-vm):**

```
@prefix log:        <http://www.w3.org/2000/10/swap/log#> .
@prefix math:       <http://www.w3.org/2000/10/swap/math#> .
@prefix wellfair:   <https://ns.webcivics.net/wellfair#> .
@prefix qdb:        <https://ns.civics.au/qualiadb/core#> .
@prefix qrel:       <https://ns.civics.au/qualiadb/relations#> .
@prefix qinst:      <https://ns.civics.au/qualiadb/semantic-instruments#> .
@prefix qauthz:     <https://ns.civics.au/qualiadb/modal-authorisation#> .
@prefix qresp:      <https://ns.civics.au/qualiadb/protocol-response#> .
@prefix qrationale: <https://ns.civics.au/qualiadb/rationale#> .

# Rule A: Food / Hospitality Refusal — Project Religious Dietary Context ONLY up to Principal's Permitted Level
# At Rank == 2 (L2): emits "Exclude Pork" ONLY. At Rank >= 3 (L3): includes consented ReligiousDietaryObservance context.
{
    ?offer a wellfair:FoodOrServiceProposal ;
           wellfair:proposedBy ?vendor ;
           wellfair:targetsPrincipal ?person ;
           wellfair:containsIngredientTaxon wellfair:Taxon_SusScrofa_Porcine .
    ?person wellfair:holdsDietaryDirective ?directive .
    ?directive wellfair:excludesTaxon wellfair:Taxon_SusScrofa_Porcine ;
               wellfair:underlyingContextCategory qrationale:ReligiousDietaryObservance ;
               qrationale:groundedInProvision <https://ns.webcivics.net/human-rights#ICCPR_Art18> .
    ?charter a qrel:AgentRelationshipCharter ;
             qrel:definesCharterInitiator ?person ;
             qrel:governsCounterpartyAgent ?vendor ;
             qrationale:permittedRationaleRank ?maxRank .
    ?person qauthz:duressOrProximityVeilActive false .
    ?maxRank math:notLessThan 3 .
} => {
    ?offer qresp:resolvedAction qresp:EmitBoundedRefusalRationale ;
           qrationale:emitsRationale [
               a qrationale:RefusalRationaleEnvelope ;
               qrationale:appliedRationaleRank 3 ;
               qrationale:operationalExclusionPredicate wellfair:Taxon_SusScrofa_Porcine ;
               qrationale:consentedRationaleCategory qrationale:ReligiousDietaryObservance ;
               qrationale:breachedProvisionAnchor <https://ns.webcivics.net/human-rights#ICCPR_Art18> ;
               qrationale:suggestedCompliantAlternative "Substitute non-porcine protein prepared without porcine cross-contact."
           ] .
} .

# Rule B: Human-Rights Semantic Instrument Breach — Cite Exact Instrument & Treaty Clause at Rank >= 4 (L4)
{
    ?req qauthz:requesterAgent ?externalAgent ;
         qauthz:targetPrincipal ?person ;
         qauthz:triggersInstrumentViolation ?instrument .
    ?instrument a qinst:SemanticInstrument ;
                qinst:operationalizesImplication ?imp ;
                qrationale:remediationTemplate ?remedyHint .
    ?imp qinst:derivesImplicationFromProvision ?hrClause .
    ?charter a qrel:AgentRelationshipCharter ;
             qrel:definesCharterInitiator ?person ;
             qrel:governsCounterpartyAgent ?externalAgent ;
             qrationale:permittedRationaleRank ?maxRank .
    ?person qauthz:duressOrProximityVeilActive false .
    ?maxRank math:notLessThan 4 .
} => {
    ?req qresp:resolvedAction qresp:EmitBoundedRefusalRationale ;
         qrationale:emitsRationale [
             a qrationale:RefusalRationaleEnvelope ;
             qrationale:appliedRationaleRank 4 ;
             qrationale:breachedSemanticInstrument ?instrument ;
             qrationale:breachedProvisionAnchor ?hrClause ;
             qrationale:suggestedCompliantAlternative ?remedyHint
         ] .
} .
```

## **18.5 Zero-Copy \#\!\[no\_std\] Bounded Refusal Rationale Descriptor (BoundedRefusalRationale64)**

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// transitioning to https://github.com/mediaprophet/license (free for natural persons).

/// 64-byte zero-copy #![no_std] principal-bounded refusal explanation envelope emitted by qualia-authz.
/// Fields above `applied_disclosure_level` are deterministically zeroed prior to wire/UI egress.
#[repr(C, align(8))]
pub struct BoundedRefusalRationale64 {
    pub operational_constraint_qhash: u64,    // 0x00: L2+: Excluded taxon/action/parameter (0 if L0/L1)
    pub consented_context_domain_qhash: u64,  // 0x08: L3+: Religious/Conscience/Clinical domain tag (0 if < L3)
    pub breached_instrument_qhash: u64,       // 0x10: L4+: qinst:SemanticInstrument ID (e.g., HR03, HR04; 0 if < L4)
    pub treaty_or_statute_clause_qhash: u64,  // 0x18: L4+: oa:TextQuoteSelector provision (e.g., ICCPR Art 17/18; 0 if < L4)
    pub compliant_remedy_hint_qhash: u64,     // 0x20: L2..L5: Q42LEX pointer to constructive alternative template
    pub zkp_or_receipt_ref_trunc64: u64,      // 0x28: L5: Plonky3 M31 FRI proof / .qar refusal receipt digest (0 if < L5)
    pub applied_disclosure_level: u8,         // 0x30: 0=L0_SilentVeil, 1=L1_Opaque, 2=L2_Constraint, 3=L3_Context, 4=L4_Instrument, 5=L5_ZkpProof
    pub principal_ceiling_level: u8,          // 0x31: Audited max level authorized by principal's charter
    pub refusal_origin_stratum: u8,           // 0x32: 0x01=PersonalPreference, 0x02=Ring0HumanRightsFloor, 0x03=JurisdictionalStatute, 0x04=LicenseTariff
    pub deontic_breach_opcode: u8,            // 0x33: 0x12=ProhibitionBreached, 0x10=ObligationUnmet
    pub remedy_available_flag: u8,            // 0x34: 0x01 if request can succeed via reformulation / 0x42 voucher
    pub reserved_pad: [u8; 3],                // 0x35: Explicit zeroed alignment padding
    pub rationale_integrity_mac64: u64,       // 0x38: Keyed BLAKE3-MAC64 over sanitized rationale (64B total)
}

const _: () = assert!(core::mem::size_of::<BoundedRefusalRationale64>() == 64);
const _: () = assert!(core::mem::align_of::<BoundedRefusalRationale64>() == 8);
```

# **PART V — Vault Resilience, Partitioned Fiduciary Stewardship & Humanitarian Protocol Dispatch**

# **19\. Self-Information Retrieval (REM-SELF) & Zero-Device Social Cryptography (REM-ZERO-DEV)**

Because devices fail, campers/homes suffer physical loss, and off-grid hardware can be damaged, natural persons require a rock-solid, vendor-independent **Procedural Remediation Protocol (`REM-SELF`)** to retrieve their `Sphere::Selfhood` vaults and re-establish their `IdentifierBraid` from encrypted backups (cold local SSD/SD `.q42` archives, `Solid-CSS-Databox` encrypted mirrors, or peer-custodied shards) without creating a central honeypot or single-phrase theft vector.

## **19.1 Encrypted Cold-Capsule Backup Packaging (q42-cold-capsule)**

* **Zero Plaintext Cloud Sync:** Personal vaults default outside OS cloud-replicated directories and are exported as 4 KB-aligned `.hmc`/`.q42` encrypted capsules sealed with hybrid **ML-KEM-768 \+ XChaCha20-Poly1305**.  
* **Heterogeneous Threshold Key Splitting (k-of-n Braid Shards):** The capsule's master unwrap secret is split across heterogeneous physical and relational strands via post-quantum Shamir / GF(2^256) secret sharing over ML-KEM-768/1024 encapsulations—typically a **3-of-5** configuration chosen by the user:  
  Shard 1: Printable QR-free `Anchor128` optical/mnemonic recovery plate stored offline (`ID-13`/`ID-15`);  
  Shard 2: Passphrase-hardened (`Argon2id`, 1 GiB RAM cost) personal memory commitment;  
  Shard 3: Secondary owned device (`webizen-mobile` or backup PQC hardware key `ID-12`);  
  Shards 4 & 5: Two nominated family/co-guardian/trusted-friend vaults (`ID-29`) who hold blinded ML-KEM shares incapable of decrypting anything alone (pure-PQC quorums with zero classical pairing/secp256k1 exposure).

## **19.2 Four-Stage Self-Retrieval, Canary Broadcast & Braid Re-Genesis**

18. **Stage 1 — Offline/CLI Claim Initiation (`qualia-cli vault recover --capsule <path>`):** Runs entirely offline or over QDNF without phoning home to any Web Civics server. Inspects the capsule's public recovery header to tell the user which shard combinations satisfy the threshold.  
19. **Stage 2 — Progressive Confidence & Canary Broadcast:** If recovery is initiated over the network (e.g., pulling encrypted blocks from a remote `Solid-CSS-Databox` or `webizen-host`), the host immediately emits an encrypted **`pulse` Recovery Canary Alert** to all previously registered devices (`ID-09`/`ID-10`) and protective guardians (`ID-29`).  
20. **Stage 3 — Adaptive Cooling Window vs. Physical Quorum Fast-Path:**  
    *Fast-Path (0-hour delay):* If the user presents `>= k` independent physical/local shards directly (e.g., offline `Anchor128` plate \+ `Argon2id` passphrase \+ physical FIDO2 key or live local guardian co-sign), decryption and Braid re-genesis proceed immediately offline.  
    *Degraded Partial-Loss Path (48–168 hour Time-Lock):* If physical shards were destroyed together (e.g., fire/theft) and the user relies on lower-threshold remote guardian attestations \+ longitudinal knowledge proofs, the `Solid-CSS-Databox` enforces a mandatory **time-locked cooling window** during which any active legitimate device or guardian protective veto can halt a social-engineering takeover.  
21. **Stage 4 — Epoch Rotation & Compromised-Strand Revocation:** Upon successful retrieval, `qualia-vault` mints a fresh `.q42` custody epoch, rotates pairwise `did:qi` sub-trees, publishes Bitstring Status List revocations for lost hardware passports (`ID-09`), and preserves cryptographic provenance continuity (`qrel:supersedesCustodyEpoch`) so authored works and `mediaprophet/license` royalty streams continue uninterrupted.

## **19.3 Zero-Device Cross-Ring Social \+ Intrinsic Human Dual-Lock Recovery (REM-ZERO-DEV)**

**Threat & Design Constraints:**  
1\. *Zero Guardian Collusion Decryption:* Even if `100%` of the user's nominated social contacts are compromised, subpoenaed, or collude behind the user's back, the social quorum alone MUST NOT be mathematically capable of decrypting `Sphere::Selfhood` (especially `COMP-07` `InnerSanctum`), unless the user explicitly pre-authorized an incapacity guardianship lockbox (`COMP-01..03`).  
2\. *Zero Impossible Mnemonic Burden:* A traumatized evacuee fleeing a bushfire, flood, domestic violence crisis, or border confiscation cannot be expected to recall a 24-word high-entropy seed phrase verbatim.  
3\. *Post-Quantum Confidentiality:* All social shares, proxy re-encryption tokens, and rendezvous channels must resist harvest-now-decrypt-later quantum adversaries (`ML-KEM-768` \+ `ML-DSA-65` \+ `XChaCha20-Poly1305` \+ LWE Fuzzy Extractors).  
**Cryptographic Construction — Two-Tier Ring-Stratified LWE \+ Post-Quantum Threshold Kem-Split:**  
During initial `WellFair` setup (or periodic social health checks), the Capsule Master Unwrap Key (`K_capsule`, 256-bit) is split via an **XOR / HKDF Dual-Lock**:  
`K_capsule = HKDF-SHAKE256(K_social_quorum || K_intrinsic_human)`

1\. **Lock 1 — Ring-Stratified Social Threshold Key (`K_social_quorum`):**  
\* Split over `GF(2^256)` (or Shamir over a prime field) into `n` social shares distributed across **at least three disjoint social circles (Rings)** defined in `qrel:*` (e.g., *Ring A: Family/Kin*, *Ring B: Trusted Long-Term Friends/Colleagues*, *Ring C: Community Cooperative / Fiduciary Steward*) with a **Cross-Ring Quorum Policy** (e.g., `k = 3 of 5`, requiring shares from at least `2` distinct Rings so a single household or workplace cannot collude or coerce recovery).  
\* Each guardian `G_i` stores *only* an opaque `SocialRecoveryCapsule_i` encrypted under `G_i`'s `ML-KEM-768` public key, bound to a **Blinded Pairwise Rendezvous Tag** (`blake3(user_genesis_salt || G_i_did)`), hiding the user's full social graph from public inspection.

2\. **Lock 2 — Intrinsic Human-Recoverable Factor (`K_intrinsic_human`, Device-Free):**  
Satisfied on a brand-new/borrowed machine via **any 1 of 2 local human-intrinsic syndromes** stored in the encrypted backup's public header (`CapsulePublicRecoveryHeader`, zero plaintext leakage):  
\* *Path 2A (LWE BioSeal Helper Syndrome):* Using the fresh machine's webcam/mic or borrowed smartphone camera+torch (`BIO-02`/`BIO-03`/`BIO-05`/`BIO-08`), the user reproduces their local physiological projection; applying the backup header's public LWE `BioSeal` syndrome (`Rep(bio_obs, public_helper_data, personal_pin)`) deterministically reconstructs `K_intrinsic_human` locally in `mlock` RAM with zero network transmission.  
\* *Path 2B (Episodic Life-Graph Passphrase \+ Argon2id):* If injury or bare-CLI hardware prevents `BioSeal` capture, the user answers their self-authored `CML` episodic life-anchors (e.g., normalized personal history places/memories \+ memorable passphrase stretched via `Argon2id` at `1–2 GiB` RAM hardness \+ error-tolerant fuzzy commitment).  
**Five-Step Zero-Device Execution Ceremony (`qualia-cli vault recover-social` or `WellFair` Live-USB):**  
**Step 1 — Ephemeral Clean-Room Bootstrap:** On a new device (or clean WebizenOS live USB), the user generates an ephemeral `ML-KEM-768` \+ `ML-DSA-65` recovery keypair (`pk_boot, sk_boot` pinned in `mlock` RAM) and mounts the encrypted `.q42`/`.qar` backup header.  
**Step 2 — Out-of-Band Human Vouching & Anti-Deepfake Rendezvous:** The user contacts `k` social guardians across `>= 2` disjoint Rings either **in person** (scanning `pk_boot` as an `Anchor92` screen crest) or via **Live Socially-Verified Call** (Section 9 of Visual Anchor Spec: bilateral `.emf` screen-light challenge \+ shared human episodic knowledge check, defeating AI voice/video impersonation).  
**Step 3 — Blinded Ephemeral Re-Encapsulation:** Each consenting guardian `G_i` clicks *Vouch & Re-Wrap* in their `WellFair` app. `G_i`'s vault locally unwraps `share_i`, immediately re-encapsulates `share_i` directly to `pk_boot` (`ML-KEM-768::Encaps(pk_boot)` \+ `ML-DSA-65` vouch signature), and transmits the ciphertext. Neither the relay server nor `G_i` ever learns `K_social_quorum` or other guardians' identities.  
**Step 4 — Cooling-Window Canary & Hostile-Guardian / Coercion Defense:** If the encrypted backup is fetched from a `Solid-CSS-Databox` / `webizen-host`, a **48–72 hour Canary Cooling Window** broadcasts an alert across old endpoints (shortened to `0 hours` only if `k + 1` physical in-person UWB-colocated guardians co-sign an *Emergency Disaster Evacuation Waiver*, e.g., post-bushfire shelter). Entering a **Duress Phrase** during Step 4 reconstructs only a plausible decoy vault while keeping real `COMP-01..07` ciphertexts indistinguishable from random noise.  
**Step 5 — Local Re-Combination & Epoch Re-Genesis:** Once `k` cross-ring shares arrive in `pk_boot`, the client interpolates `K_social_quorum`, combines locally reconstructed `K_intrinsic_human` (via `BioSeal` `Rep` or Episodic `Argon2id`), unwraps `CDEK_01..07`, mints a new root `did:qi` epoch (`qrel:supersedesCustodyEpoch`), revokes all lost device hardware passports (`ID-09`), and deals fresh blinded `ML-KEM-768` shares for the new epoch.

# **20\. Seven-Compartment Sanctuary Isolation (COMP-01..07) & Authorised Third-Party Retrieval**

A monolithic vault where "having the key unlocks 100% of a person's digital life" fails real-world human law, medicine, and family care. In emergency medicine, probate, supported decision-making, or judicial process, **an authorised third party may hold legitimate rights or fiduciary duties to access specific, narrowly scoped elements—never the person's entire mindware, private journals, or unrelated third-party confidences**.

## **20.1 Cryptographic Compartment Lockbox Architecture (CDEK\_01 through CDEK\_07)**

`Sphere::Selfhood` and `wellfair` partition `.q42` NQuin SuperBlocks and `.hmc` streams into **seven cryptographically isolated compartments**, each encrypted under an independent 256-bit Compartment Data Encryption Key (`CDEK_01..CDEK_07`) rather than a single vault key:

| Compartment ID | Semantic Contents (.q42 / .hmc Graphs) | Third-Party Retrieval Eligibility & Default Survivorship Rule |
| :---- | :---- | :---- |
| **COMP-01: Vital Emergency Clinical (`wellfair:EmergencyVital`)** | Blood group, anaphylactic/drug allergies, active medications, implanted devices, critical diagnoses, disability/communication accommodations, emergency next-of-kin contact | **Eligible under 3P-MED (Break-Glass Clinical)** and nominated Health Guardian. Zero financial or private diary data. |
| **COMP-02: Longitudinal Health & Care (`wellfair:ClinicalFull`)** | Full clinical history, DICOM/pathology `.hmc` twins, care plans, nutrition/welfare logs | Treating clinician (explicit patient ODRL grant) or **Medical Enduring Power of Attorney (`3P-GUARD-MED`)** during attested incapacity. |
| **COMP-03: Fiduciary Financial, Contracts & Recoupment (`qualia:EstateFiscal`)** | `TransactionMicroLedger` balances, `mediaprophet/license` royalty streams, cooperative shares, tax certificates (`qualia-tax`), property/vehicle titles | **Financial Guardian (`3P-GUARD-FIN`)** under incapacity; **Executor / Probate (`3P-PROBATE`)** upon verified death; scoped statutory tax/court audit (`3P-COURT`). |
| **COMP-04: Family, Genealogy & Cultural Chronicles (`poiesis:Heirloom`)** | Family photos/3D `.hmc` chronicles, oral histories, genealogical `qrel:*` graphs, custodial TK/BC records | Designated **Next of Kin / Cultural Custodians (`3P-KIN` / `3P-PROBATE`)** per per-graph testamentary directives. |
| **COMP-05: Published & Work-in-Progress Creative IP (`poiesis:AuthoredWorks`)** | Source repositories, `.vibe`/`.10d` drafts, domain stewardship (`webizen.org`, etc.), moral-rights attribution anchors, and Personal Likeness, Voice & Kinematic Protection Registries (`wellfair:LikenessCustodyGraph`) | Literary/IP Executor (`3P-PROBATE`); UDHR Art. 27(2) moral-rights attribution remains permanently inalienable. Enables post-mortem literary/family executors to enforce anti-deepfake non-exploitation directives and licensed estate performance royalties while prohibiting unconsented synthetic resurrection. |
| **COMP-06: Organizational Mandate Work-Product (`qauth:OrgSegregated`)** | Files/graphs authored strictly while switched into Class C (`OrganizationalMandateCredential`) | Retrievable by the sponsoring `PersonaFicta` under its commercial escrow key without touching `COMP-01..05` or `COMP-07`. |
| **COMP-07: Inalienable Inner Sanctuary (`wellfair:InnerSanctum`)** | Private personal reflections, therapy/trauma notes, intimate communications, whistleblower drafts, items marked `qauth:ExtinguishUponDeath` | **NEVER accessible to any third party, employer, or probate.** Protected by duress shield; auto-crypto-shredded (`zeroize` of `CDEK_07` shards) upon verified death unless explicitly re-designated by the living person. |

## **20.2 Normative Third-Party Retrieval Protocols (3P-MED, 3P-GUARD, 3P-PROBATE & 3P-COURT)**

**A. Emergency Medicine Break-Glass (`3P-MED` \-\> `COMP-01` Only)**  
**Trigger & Credentials:** Unconscious or incapacitated patient. Requires physical scan of the patient's lockscreen/wallet `Anchor128` Emergency Crest (`ID-13`, carrying a pre-wrapped `ML-KEM-768` ciphertext of `CDEK_01`) PLUS either:  
1\. An accredited paramedic/physician/hospital ED credential (`ID-31` `ClinicalResponderVC`, e.g., AHPRA / state ambulance registry CBOR-LD VC verified offline against cached root trust lists); OR  
2\. In remote/off-grid bush emergencies lacking network coverage, a **Two-Witness Good-Samaritan Co-Sign** (`2` distinct natural-person Webizen vaults physically co-located via UWB/BLE `ID-18` signing an accountable emergency-aid declaration).  
**Structural Bound & Audit:** Physically incapable of decrypting `COMP-02..07`. Writes an immutable, signed `EmergencyAccessReceipt` nquin (`who, credential_did, timestamp, CB-USRI_locus`) synced to the patient and their nominated health guardian.  
**B. Supported Decision-Making & Incapacity Guardianship (`3P-GUARD` \-\> Scoped `COMP-02/03`)**  
**Non-Binary Agency:** Rejects all-or-nothing plenary lockout. Guardianship VCs (`qrel:hasSupportedDecisionMaker`) specify exact ODRL action verbs (`odrl:read`, `odrl:coSignAboveThreshold`, `odrl:vetoExploitativeTransfer`) and compartment masks (`COMP-02` for health guardian, `COMP-03` for financial co-signatory), preserving the person's own read/authoring agency and leaving `COMP-07` sealed.  
**C. Next of Kin, Testamentary Succession & Probate (`3P-KIN` / `3P-PROBATE` \-\> `COMP-03/04/05`)**  
**Multi-Party Activation Gate:** Requires:  
1\. Verifiable statutory Death Certificate VC or Coronial Attestation (`qjur:VitalStatusDeathInstrument`) AND/OR attested probate grant (`qjur:GrantOfProbateVC`);  
2\. Threshold `m-of-n` pure-PQC decryption share assembly (Shamir/GF(2^256) over ML-KEM-768/1024 \+ multi-sig ML-DSA) across nominated executors / next-of-kin vaults (`ID-29`); and  
3\. Completion of a mandatory **30-day Living-Principal Liveness Veto Window** (preventing premature or fraudulent death declarations from unlocking an estate while the living person can still emit a single liveness pulse to cancel it).  
**Granular Distribution:** Each beneficiary or executor receives *only* the `ML-KEM-768` re-encrypted `CDEK` (or SPARQL CONSTRUCT subgraph export) mapped to their named inheritance directive (e.g., daughter receives `COMP-04` family `.hmc` chronicles and `COMP-03`/`05` ongoing license royalty beneficiary assignment; `COMP-07` inner sanctuary shards are deterministically destroyed).  
**D. Judicial Court Order / Statutory Warrant (`3P-COURT` \-\> Predicate-Scoped Merkle Subgraph)**  
**Zero Backdoors / Zero Master Keys:** Neither Web Civics nor `webizen-host` operators possess master decryption keys over user `Sphere::Selfhood` vaults.  
**Proportionality & Jurisdictional SHACL Gate (`qualia-juris`):** When a lawful court order (`qjur:JudicialDisclosureInstrument`, cryptographically signed by a recognized judicial officer/registry `ID-31`) is served upon a custodian or an organizational `webizen-host` steward holding accessible compartments:  
1\. `qualia-juris` validates jurisdictional competence, temporal bounds, exact target predicates/compartments, and international human-rights non-derogation gates (e.g., blocking unlawful foreign fishing expeditions or extraterritorial authoritarian persecution).  
2\. **Merkle-Redacted Selective Extraction (`qualia-cli vault selective-disclose`):** Instead of handing over a raw `.q42` file or compartment key, the engine extracts *only* the exact 48-byte `NQuin` statements and `.hmc` chunks matching the judicial scope query, generating **BLAKE3 Merkle Inclusion & Redaction Proofs**. The court receives mathematically verifiable proof that the disclosed records are authentic and unaltered from the original vault epoch, while out-of-scope compartments and innocent third parties' records remain cryptographically opaque.  
3\. **Tamper-Evident Forensic Ledger & Gag-Order Expiry:** Logs a signed `qjur:ForensicDisclosureRecord` inside the audit chain, automatically notifying the natural-person principal immediately (or immediately upon cryptographic expiry of any valid statutory non-disclosure window).

# **21\. Humanitarian Use-Case Matrix (HUC-01..20) & Seven-Gate Defeasible Protocol Dispatch**

## **21.1 Situational Grounding in ns.webcivics.net & Context Markup Language (cml:ContextEnvelope)**

Across `https://ns.webcivics.net/` (`WebCivics/ns`, encompassing `human-rights#` / `hr#`, `agent#`, `care#`, `wellfair#`, `biosphere#`, `poiesis#`, and `cml#`), **Context Markup Language (`CML`)** models human situations not as flat access-control booleans, but as structured **Contextual Situation Envelopes (`cml:ContextEnvelope`)** stored in 48-byte `NQuin` graphs (using QualiaDB's native modality opcodes: **Deontic `0x10–0x12`**, **Epistemic `0x20–0x22`**, **Paraconsistent `0x30–0x32`**, and **Linear Temporal Logic `0x40–0x44`**):  
\* **`cml:actorCapacity` & `cml:vulnerabilityPosture`:** Distinguishes autonomous adult personal action, evolving childhood agency (`CRC`), disability/supported decision-making (`CRPD`), acute medical incapacity, bereavement, refugee displacement, or suspected coercion/duress.  
\* **`cml:spatioTemporalLocus` & `cml:networkConnectivityState`:** Binds `CB-USRI` reference frames, `EnvRealm` coproduct regime (`Sanctuary`, `Organisational`, `CivicGov`, `CommercialPublic`, `ClinicalFiduciary`, `BiosphereOffGrid`), and online vs. delay-tolerant/disconnected bush/disaster mesh states.  
\* **`cml:deonticModality` & `cml:defeasiblePriority`:** Encodes `Obligation (0x10)`, `Permission (0x11)`, and `Prohibition (0x12)` subject to **Defeasible Humanitarian Lex Superior** (where preservation of human life, bodily integrity, and anti-coercion duress protection strictly defeat lower-order commercial or procedural defaults).  
\* **`cml:bitemporalProvenance`:** Separates `validFrom/validThrough` (real-world truth) from `transactionFrom/transactionThrough` (recorded `.qar` SLH-DSA evidentiary time) while preserving paraconsistent (`0x30–0x32`) counter-records when institutional claims conflict with lived human evidence.

## **21.2 Twenty Foundational Humanitarian & Anti-Coercion Use Cases (HUC-01 through HUC-20)**

22. 

| Use Case ID & Domain | Grounding Rights & ns.webcivics.net CML Modules | Triggering Real-World Circumstance | Active Braid / Social / Compartment Elements | Deterministic Protocol Response (qresp:\*) |
| :---- | :---- | :---- | :---- | :---- |
| **HUC-01: Inpatient Clinical Triage** | UDHR Art. 25 (Health), ICCPR Art. 6; cml:EmergencyCare, wellfair:EmergencyVital | Unconscious trauma patient admitted to ED; vital allergy and medication history urgently required. | Lockscreen Anchor128 (ID-13) \+ Paramedic ClinicalResponderVC (ID-31) or 2-witness Samaritan co-sign; COMP-01 only. | `qresp:UnsealEmergencyVitalCompartment` \+ immutable signed EmergencyAccessReceipt. |
| **HUC-02: Acute Robbery / Device Confiscation** | UDHR Art. 3, ICCPR Art. 9; cml:DuressProtection, wellfair:SanctuaryDuressVault | Physical threat demanding phone/laptop unlock or wallet transfer. | Alternative duress PIN/biometric posture (e.g., secondary finger, distinct blink cadence); decoy COMP-03 balance. | `qresp:ActivateDuressDecoyState` \+ zeroization of live CDEK\_01..07; silent panic pulse to guardians. |
| **HUC-03: Domestic Violence Proximity Hazard** | CEDAW, UDHR Arts. 3, 12; cml:ProximitySafety, qauthz:ProximitySafetyVeil | Restricted abusive partner detected nearby via BLE IRK, Wi-Fi MAC, voice formant, or camera second-face. | Local mlock radio/acoustic/optical scanner (bel\_restricted\_nearby\_bps \>= 2,000); ProximitySafetyVeilRule. | `qresp:ApplySilentProximitySafetyVeil` (L0 non-existence); suppress pulse toasts; zeroize RAM pages. |
| **HUC-04: Border Seizure & Travel Check** | 1951 Refugee Conv., ICCPR Art. 12; cml:TravelProtection, qualia-vault:TravelShell | Crossing national border where customs/police demand device inspection. | One-tap Travel-Shell profile; all local vaults unmounted and stored as encrypted K-anonymous remote shards. | `qresp:MountTravelShellZeroPayload`; leaves zero readable personal nquins or history on device. |
| **HUC-05: Evolving Youth Agency** | UN CRC Arts. 3, 5, 12, 16; cml:DevelopmentalGraduation, qrel:SupportedCoAgencyCharter | Child/adolescent matures across age bands (under-13, 13–15, 16–17, 18+); parental oversight gradually attenuates. | CRC developmental graduation half-life curves; parental co-sign requirements auto-decay; COMP-07 permanently sealed. | `qresp:PromoteYouthAgencyTier` \+ enforce principalProtectiveVeto on parental overrides. |
| **HUC-06: Supported Decision-Making (Disability)** | UN CRPD Art. 12; cml:SupportedAgency, qrel:hasSupportedDecisionMaker | Adult with intellectual/cognitive disability executes contracts or medical choices with a trusted advocate. | Non-binary co-agency charter; advocate co-signs high-value transactions; principal retains core veto and personal diary. | `qresp:RequireSupportedDecisionCoSign` while barring plenary guardian lockout. |
| **HUC-07: Deceased Estate & Digital Succession** | UDHR Art. 27(2), Succession Law; cml:TestamentaryExecution, 3P-PROBATE | Natural person passes away; executors and family require lawful access to estate assets, photos, and licensing. | DeathCertificateVC \+ m-of-n PQC executor threshold (ID-29) \+ 30-day living-principal liveness cancel window. | `qresp:ExecuteTestamentarySuccession` (COMP-03..05 unwrap; COMP-07 crypto-shredded). |
| **HUC-08: Off-Grid Disaster & Bushfire Mesh** | UDHR Art. 25, IHL; cml:DisasterRelief, qualia-snow:PartitionEpochLease | Cell towers and grid power destroyed; community coordinates relief and mutual credit over ad-hoc mesh. | Anvil battery conservation profile P0; CB-USRI local mesh consensus; offline Anchor128 identity vouchers. | `qresp:OperateOfflinePartitionMesh` \+ zero-cloud local mutual credit clearing. |
| **HUC-09: Indigenous Custodial Knowledge** | UNDRIP Arts. 11, 31, ICERD; cml:TraditionalKnowledge, .hmc 0x0008 TK/BC | Sacred cultural stories, songlines, or flora/fauna ecological knowledge require collective customary governance. | Multi-custodian clan threshold gate (ML-KEM/ML-DSA); seasonal/gender customary restriction opcodes (0x12). | `qresp:EnforceCustodialThresholdAccess` \+ ban on unauthorized commercial AI ingestion. |
| **HUC-10: Armed Conflict & Humanitarian Neutrality** | Geneva Conventions IHL; cml:HumanitarianNeutrality, qualia-juris:IhlGate | Red Cross / humanitarian clinic operates in active warzone; communications subject to belligerent interception. | Pure-PQC ML-KEM-1024 encryption; strict IHL medical non-combatant VC attestation; zero military dual-use telemetry. | `qresp:ApplyIhlHumanitarianImmunity` \+ fail-closed cryptographic isolation. |
| **HUC-11: Workplace Surveillance Quarantine** | UDHR Arts. 23, 24, ICCPR Art. 17; cml:LaborFairness, qauth:OrgSegregated | Employee connects personal laptop to employer corporate network; MDM attempts to scrape personal files/gaze. | Class C OrganizationalMandateCredential; COMP-06 isolated; personal COMP-01..05 & 07 sealed behind enclave. | `qresp:EnforceWorkplaceSanctuaryFirewall`; exports only quantized tier T0..T4; zero bossware telemetry. |
| **HUC-12: Anti-Deepfake Political Sabotage** | ICCPR Art. 19, UDHR Art. 12; cml:MediaProvenance, PhoneticLikenessFrame64 | Viral synthetic video/audio published fabricating controversial remarks by a community leader. | Anchor92 polar watermark in pixels \+ 64B chained phonetic-sensor ribbon (stream 0x28); POI BioSeal reference. | `qresp:EmitDeepfakeForensicRefutation` proving mathematical breach of true anatomical/viseme invariants. |
| **HUC-13: Youth Likeness & Voice Shield** | UN CRC Arts. 16, 34; cml:YouthProtection, wellfair:PersonalLikeness | Predatory commercial AI platform scrapes classroom or social videos to build synthetic child voice/face avatars. | Hard Ring-0 SHACL prohibition on licensing minor likenesses (age \< 18); mandatory Anchor92 poison watermark. | `qresp:RejectMinorLikenessLicensing` \+ auto-generate forensic harm citation to regulator. |
| **HUC-14: Elder Anti-Scam & Urgent Drain Defense** | UDHR Art. 17, CRPD; cml:ElderSafeguarding, qvol:Vector\_CognitiveAndAlgorithmicManipulation | Social-engineering phone scam creates artificial panic ("arrest warrant / grandson in jail") demanding instant wire. | Cognitive urgency detector; ScopedVelocityEnvelope cooldown timer; mandatory trusted family co-sign above \$500. | `qresp:EnforceProtectiveCoolingWindow` \+ notify nominated family circle before funds dispatch. |
| **HUC-15: Whistleblower & Investigative Source** | ICCPR Art. 19, UDHR Art. 19; cml:SourceProtection, REL-08 ConfidentialCivicPactCharter | Corporate insider leaks environmental contamination evidence to investigative journalism cooperative. | Pairwise did:qi pseudonyms; blind QDNF mixnet carriage; evidence sealed in SLH-DSA .qar paraconsistent 0x30 capsule. | `qresp:SealConfidentialWhistleblowerRecord` with zero metadata leakage to network relays. |
| **HUC-16: Walletless Displaced Person Check-In** | UDHR Arts. 6, 22, 25; cml:DisplacedPersonStanding, Mode M4-W Q-SPARQL-MM | Refugee arrives at relief centre with zero possessions, phone destroyed; needs food/medical entitlement verified. | Anvil-attested kiosk camera/mic; K-anonymous .q42 shard fetch (k \>= 1,024); ephemeral LWE BioSeal match. | `qresp:VerifyWalletlessEntitlementZkp` via Plonky3 M31 STARK ASK query; zero biometric persistence. |
| **HUC-17: Economic Adhesion Under Protest** | ICESCR Art. 1, UDHR Art. 23; cml:AdhesionProtest, qvol:StructuralDuressReservation | Utility or monopoly landlord forces digital adhesion agreement with extractive data clauses to activate heating. | User signs via Class A persona while SlgArena automatically pairs signature with bitemporal 0x30 protest reservation. | `qresp:SealAdhesionUnderProtestReservation` in Sphere::Selfhood, reserving future statutory damages. |
| **HUC-18: Shadow-Coaching & Parasocial Defense** | ICCPR Art. 18 (Conscience); cml:CognitiveLiberty, REL-02/03 Anti-Parasocial Firewall | Inbound customer service or counterparty email secretly coached by an undeclared persuasion AI using synthetic empathy. | Etalon linguistic persuasion-pattern classifier; qtool:hiddenCoachingAgent detector; ODRL PurposeLimitationCharter. | `qresp:NeutralizeManipulativeAgentPrompt`; strips emotional hooks to objective factual propositions. |
| **HUC-19: Post-Separation Child Co-Parenting** | UN CRC Art. 3, CEDAW; cml:NeutralFamilyChannel, REL-05 StructuredNeutralChannel | Estranged parents exchange medical schedules and school pickups without exposing residential location or private chats. | Paraconsistent 0x32 isolated perspective; LTL quiet hours; strict schema validation for logistics only; zero GPS leakage. | `qresp:EnforceStructuredNeutralChannel`; auto-drops aggressive, abusive, or off-topic message payloads. |
| **HUC-20: Judicial Merkle Subpoena Compliance** | ICCPR Art. 14, UDHR Art. 12; cml:JudicialProportionality, 3P-COURT | Subpoena served for financial records in commercial dispute; competitor seeks fishing expedition over confidential IP. | qualia-juris proportionality filter; BLAKE3 Merkle-redacted selective extraction (qualia-cli vault selective-disclose). | `qresp:EmitMerkleRedactedJudicialProof`; satisfies lawful court query while sealing irrelevant compartments. |

## **21.3 Seven-Gate Defeasible SLG-VM Dispatch Pipeline & Protocol Response Ontology (qresp:\*)**

**(A) Deterministic Priority & Evaluation Pipeline:**

```
Inbound Session / Transaction Request (AuthBraidAssessment + ContextFurnishingFrame)
                                      │
                                      ▼
   [GATE 1: Protective Block / Stalker Intercept] ──(Tripped)──► qresp:ConstantTimeOpaqueDeny (L1)
                                      │ (Pass)
                                      ▼
   [GATE 2: Acute Duress & Decoy Evaluation] ──────(Duress)───► qresp:ActivateDuressDecoyState
                                      │ (Pass)
                                      ▼
   [GATE 3: Emergency Break-Glass (3P-MED)] ──────(Emergency)─► qresp:UnsealEmergencyVitalCompartment
                                      │ (Normal)
                                      ▼
   [GATE 4: Ring-0 Human Rights Non-Derogation] ──(Violation)─► qresp:EmitBoundedRefusalRationale (L4)
                                      │ (Pass)
                                      ▼
   [GATE 5: Free-Will & Anti-Coercion Sieve] ─────(Coerced)───► qresp:SealAdhesionUnderProtestReservation
                                      │ (Uncoerced)             qresp:NeutralizeManipulativeAgentPrompt
                                      ▼
   [GATE 6: Domestic Violence Proximity Veil] ────(Proximity)─► qresp:ApplySilentProximitySafetyVeil (L0)
                                      │ (Clear)
                                      ▼
   [GATE 7: Modal Authorisation (SLG-VM)] ────────(Resolved)──► Standard Capability Grant / Metered Execution
```

**(B) Normative ns.webcivics.net CML, RDFS, SHACL & N3Logic Protocol Response Schema:**

```
@prefix rdf:      <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:     <http://www.w3.org/2000/01/rdf-schema#> .
@prefix sh:       <http://www.w3.org/ns/shacl#> .
@prefix qresp:    <https://ns.civics.au/qualiadb/protocol-response#> .
@prefix qauthz:   <https://ns.civics.au/qualiadb/modal-authorisation#> .
@prefix cml:      <https://ns.webcivics.net/cml#> .

qresp:ProtocolResponseAction a rdfs:Class ; rdfs:subClassOf rdfs:Resource .

qresp:UnsealEmergencyVitalCompartment         a qresp:ProtocolResponseAction .
qresp:ActivateDuressDecoyState                a qresp:ProtocolResponseAction .
qresp:ApplySilentProximitySafetyVeil          a qresp:ProtocolResponseAction .
qresp:MountTravelShellZeroPayload             a qresp:ProtocolResponseAction .
qresp:PromoteYouthAgencyTier                  a qresp:ProtocolResponseAction .
qresp:RequireSupportedDecisionCoSign          a qresp:ProtocolResponseAction .
qresp:ExecuteTestamentarySuccession           a qresp:ProtocolResponseAction .
qresp:OperateOfflinePartitionMesh             a qresp:ProtocolResponseAction .
qresp:EnforceCustodialThresholdAccess         a qresp:ProtocolResponseAction .
qresp:ApplyIhlHumanitarianImmunity            a qresp:ProtocolResponseAction .
qresp:EnforceWorkplaceSanctuaryFirewall       a qresp:ProtocolResponseAction .
qresp:EmitDeepfakeForensicRefutation          a qresp:ProtocolResponseAction .
qresp:RejectMinorLikenessLicensing            a qresp:ProtocolResponseAction .
qresp:EnforceProtectiveCoolingWindow          a qresp:ProtocolResponseAction .
qresp:SealConfidentialWhistleblowerRecord     a qresp:ProtocolResponseAction .
qresp:VerifyWalletlessEntitlementZkp          a qresp:ProtocolResponseAction .
qresp:SealAdhesionUnderProtestReservation     a qresp:ProtocolResponseAction .
qresp:NeutralizeManipulativeAgentPrompt       a qresp:ProtocolResponseAction .
qresp:EnforceStructuredNeutralChannel         a qresp:ProtocolResponseAction .
qresp:EmitMerkleRedactedJudicialProof         a qresp:ProtocolResponseAction .
qresp:ConstantTimeOpaqueDeny                  a qresp:ProtocolResponseAction .
qresp:EmitBoundedRefusalRationale             a qresp:ProtocolResponseAction .

qresp:EmergencyMedicalScopeShape a sh:NodeShape ;
    sh:targetClass qresp:UnsealEmergencyVitalCompartment ;
    sh:property [
        sh:path qauthz:targetCompartment ;
        sh:hasValue qauthz:COMP_01_VitalClinical ;
        sh:minCount 1 ; sh:maxCount 1 ;
        sh:message "VIOLATION: Emergency medical break-glass MUST strictly target COMP-01 only."
    ] .
```

**Executable N3Logic Defeasible Dispatch Rules (qualia-slg-vm):**

```
# Priority 1: Acute Duress Decoy Routing
{ ?session qauth:duressGestureVerified true } =>
{ ?session qresp:resolvedAction qresp:ActivateDuressDecoyState . } .

# Priority 2: Emergency Clinical Break-Glass Overrides Dormant Lock
{ ?request a cml:EmergencyCareRequest ; qauth:presentsEmergencyAnchor true ; qauth:verifiedResponderVC true } =>
{ ?request qresp:resolvedAction qresp:UnsealEmergencyVitalCompartment . } .

# Priority 3: Proximity Safety Veil Triggers Silent Omission
{ ?session qauth:belRestrictedNearbyBps ?b . ?b math:notLessThan 2000 } =>
{ ?session qresp:resolvedAction qresp:ApplySilentProximitySafetyVeil . } .
```

# **PART VI — Permissive Commons, Poly-Lingual Social Applications & Five-Stratum Neuro-Symbolic Application Stack**

# **22\. Permissive Commons, Non-Manipulative Social Topology & \#\!\[no\_std\] Poly-Lingual Architecture**

## **22.1 Dual-Sphere Equilibrium: Sphere::Selfhood Sanctuary \<-\> PermissiveCommons & Decentralized Social Mesh**

Computing for human agency requires a healthy, continuous dynamic balance between private inner integrity and open collective creation. QualiaDB and Webizen define this equilibrium through a bidirectional, mathematically guarded membrane separating **Sphere::Selfhood** (the inviolable personal sanctuary vault) from the **Permissive Commons (`qcommons:PermissiveCommonsGraph`)**.

1\. **The Permissive Commons (`qcommons:PermissiveCommonsGraph`):** A shared, content-addressed, append-only knowledge substrate where creative works, semantic instruments, scientific datasets, and software modules can be placed for unrestricted reading, forkability, learning, and peer-to-peer remixing. Access is permanently zero-fee for all `Class A` natural persons and accredited `Class B` humanitarian/civics cooperatives. All works graduating from finite commercial recoupment under `mediaprophet/license PC-PAYDOWN-1.0` transition automatically into the Permissive Commons.

2\. **Anti-Enclosure Steganographic Seals:** Artifacts published to the Commons are watermarked via `Anchor92` / `Anchor128` and carry persistent W3C PROV NQuins preserving inalienable moral attribution (`dcterms:creator`) under UDHR Art. 27(2). Any commercial aggregator (`Class C`), model-training farm (`Class D`), or scraper (`Class E`) that harvests Commons works for closed commercial deployment without clearing the required finite recoupment or honoring moral attribution triggers automated `0x42 QdnfTariffRequired` settlement.

3\. **Decentralized Social Space (`qsocial:DecentralizedSocialSpace`):** Operates without algorithmic rage-baiting, engagement-maximizing sorting, or surveillance feeds. Instead, social federation is orchestrated across peer-owned `Solid-CSS-Databox` and `WebCivics-Databox` nodes using `qualia-qdnf pulse`, local `:4242` LAN/UWB/LoRa meshes, and airlocked CBOR-LD/ActivityStreams-RDF bridges. Feeds present strictly transparent chronological, bioregional, guild-based, or user-selected circle lenses.

## **22.2 Natural-Agent Social & Commons Application Suite (APP-SOC-01..06) & Five Zero-Jargon Usability Invariants**

| App ID & Package Name | Human-Centric Purpose & Domain | Core Functionality (100% Deterministic Rust/RSX) | Privacy, Safety & Non-Coercion Posture |
| :---- | :---- | :---- | :---- |
| **APP-SOC-01: Agora & Neighbourhood Square (commons-agora.qap)** | Bioregional, civic, and neighborhood noticeboards, skill sharing, mutual aid, and local tool lending. | Chronological & geographic CB-USRI bulletin boards; verified human posting via M31 RLN velocity tokens. | Zero advertising, zero tracking pixels; posts expire gracefully; supports pseudonymous pairwise did:qi. |
| **APP-SOC-02: Circles & Kin (social-circles.qap)** | Family, close friends, care groups, and cooperative work guilds (Ring A/B/C). | Granular social ring management; cross-ring quorum recovery setup; shared calendar & heirloom chronicles. | REL-04/05 charter enforcement; instant unilateral severance; immune to cross-circle relationship crawling. |
| **APP-SOC-03: Pulse Messenger & Verified Rooms (pulse-chat.qap)** | Direct 1:1, family group, and civic guild communication over encrypted channels. | quinn-proto QUIC pure-PQC ML-KEM-768 transport; local offline mesh :4242 gossip; time-delayed queue. | Right-to-disconnect quiet hours (0x43); auto-suppression under ProximitySafetyVeil; zero central logs. |
| **APP-SOC-04: Community Grounds & Civics Co-Op (community-grounds.qap)** | Cooperative energy microgrids, community kitchens, tool libraries, and local civic governance. | Mutual credit time-banking (qualia-currency); off-grid solar surplus balancing; democratic quorum voting. | One-human-one-ticket voting grounded in living NaturalPerson UBOs; blocks hyperscaler/bot astroturfing. |
| **APP-SOC-05: Commons Library & Remix Forge (commons-forge.qap)** | Open knowledge repository, educational curricula, repair manuals, and public-domain media. | Content-addressed .q42/.hmc browser; Anchor92 watermark verifier; local zero-cloud fork & remix studio. | Enforces PC-PAYDOWN-1.0; permanent moral attribution under UDHR Art. 27(2); blocks closed AI enclosure. |
| **APP-SOC-06: Polyglot & Oral Gloss Studio (polyglot-commons.qap)** | First-language preservation, bilingual glosses, oral recordings, and sign-language exchanges. | Side-by-side diplomatic text alignment; .qac phonetic viseme visualizer; community lexicon dictionary editor. | TK/BC 0x0008 cultural custodial safeguards; non-Anglocentric; preserves dialectal, tonal, and sign nuances. |

**Five Normative Ease-of-Use & Cognitive Hospitality Invariants:**

23. **Ban on Raw Crypto/Ontology Jargon in Standard UI:** Terms like `ML-DSA-65`, `NQuin`, `SLG-VM`, `SHACL`, or `Braid bps` must NEVER appear in primary user-facing screens; they are mapped to plain language ("Protected", "Family Circle", "Verified Human", "Local Storage", "Safety Shield").  
24. **Three-Layer Progressive Disclosure:** Layer 1 displays clean everyday human cards and buttons; Layer 2 provides clear plain-language rationale and trust breakdowns; Layer 3 (for engineers and auditors) exposes the underlying NQuin graphs and cryptographic proofs.  
25. **Forgiving 15–60s Human Undo & One-Tap Revocation:** All sensitive publishing, credit transfer, or access grants feature a configurable 15–60 second calm cancellation grace window, and all active relationships can be paused or revoked with a single tap.  
26. **Offline-First \< 2 ms Local mmap Responsiveness:** All primary browsing, reading, and drafting actions execute instantly against local memory-mapped storage with zero spinner wheels or cloud-connectivity gating.  
27. **Universal Assistive & Low-Literacy Parity:** Full operational equivalence across screen-readers, high-contrast serene palettes, oral/audio prompts, switch controls, and pictorial iconography for low-literacy users.

## **22.3 Concept-First Q42LEX Internationalisation, Pure-Rust ICU4X Multi-Script Shaping & Oral/Sign-Language Parity**

To deliver true universal digital dignity without cultural or linguistic hegemony, Webizen rejects Anglocentric string-table localization:

1\. **Concept-First Q42LEX Synset Architecture:** UI elements and graph nodes reference stable 64-bit semantic concept identifiers rather than English string keys. Language localizations are distributed as memory-mapped `locale-{bcp47}.q42` SuperBlocks containing inflected lexemes, CLDR plural rules, grammatical gender/case agreements, and culturally specific honorific registers.

2\. **Pure-Rust \#\!\[no\_std\] ICU4X Multi-Script Shaping:** The `Aether` RSX compositor embeds `ICU4X` without C++ dependencies or V8 engines: supporting bidirectional Arabic/Hebrew text (Unicode UAX \#9), complex Indic and Southeast Asian conjunct ligatures, vertical East Asian text with ruby annotations, and Australian Indigenous orthographies (incorporating Austlang language codes).

3\. **Multi-Calendar & Astronomical Time Support:** All internal timestamps are monotonic TAI64N, projected on screen into user-chosen calendar systems (Gregorian, Islamic Hijri, Hebrew, Persian Solar Hijri, Buddhist, or local ecological/seasonal calendars).

4\. **First-Class Oral & Sign-Language Parity:** Spoken audio recordings (`.qac` with `PhoneticLikenessFrame64`) and 10D skeletal sign-language recordings (`.10d SKL2`) can serve as primary, fully legally binding documents—ensuring that non-literate, oral-tradition, and Deaf communities hold equal agency.

## **22.4 Normative RDFS, W3C SHACL & N3Logic Schema (qcommons:\*, qsocial:\*, qi18n:\*)**

```
@prefix rdf:      <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:     <http://www.w3.org/2000/01/rdf-schema#> .
@prefix sh:       <http://www.w3.org/ns/shacl#> .
@prefix prov:     <http://www.w3.org/ns/prov#> .
@prefix odrl:     <http://www.w3.org/ns/odrl/2/> .
@prefix qdb:      <https://ns.civics.au/qualiadb/core#> .
@prefix qcommons: <https://ns.civics.au/qualiadb/commons#> .
@prefix qsocial:  <https://ns.civics.au/qualiadb/social#> .
@prefix qi18n:    <https://ns.civics.au/qualiadb/i18n#> .
@prefix qresp:    <https://ns.civics.au/qualiadb/protocol-response#> .

qcommons:PermissiveCommonsArtifact a rdfs:Class ; rdfs:subClassOf rdfs:Resource .
qsocial:SocialSpaceEnvelope a rdfs:Class ; rdfs:subClassOf rdfs:Resource .
qi18n:PolyLingualConceptLexeme a rdfs:Class ; rdfs:subClassOf rdfs:Resource .

qsocial:HumanCentricSocialAndCommonsShape a sh:NodeShape ;
    sh:targetClass qsocial:SocialSpaceEnvelope ;
    sh:property [ sh:path qsocial:allowsAlgorithmicOutrageRanking ; sh:hasValue false ; sh:minCount 1 ] ;
    sh:property [ sh:path qsocial:supportsUnilateralRevocation ; sh:hasValue true ; sh:minCount 1 ] ;
    sh:property [ sh:path qcommons:preservesInalienableAttribution ; sh:hasValue true ; sh:minCount 1 ] .
```

**Executable N3Logic Rule for Permissive Commons Access (qualia-slg-vm):**

```
{ ?req qcommons:targetsArtifact ?artifact . ?session qauth:actorClass ?cls . ?cls log:in ( 1 2 ) } =>
{ ?req qresp:resolvedAction qresp:GrantZeroFeePermissiveCommonsAccess . } .
```

## **22.5 Zero-Copy \#\!\[no\_std\] Commons Social & Locale Envelope (CommonsSocialEnvelope64)**

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// transitioning to https://github.com/mediaprophet/license (free for natural persons).

#[repr(C, align(8))]
pub struct CommonsSocialEnvelope64 {
    pub social_space_qhash: u64,              // 0x00: Target circle, agora, or guild ID
    pub author_person_did_qhash: u64,         // 0x08: Pairwise did:qi of human author
    pub concept_synset_qhash: u64,            // 0x10: Q42LEX internationalisation synset
    pub published_epoch_ns: u64,              // 0x18: TAI64N publication timestamp
    pub content_merkle_root128: LeU128,       // 0x20: BLAKE3 payload root
    pub bcp47_language_code: [u8; 8],         // 0x30: ASCII BCP-47 / Austlang code
    pub social_ring_code: u8,                 // 0x38: 0=Agora, 1=CircleA, 2=CircleB, 3=Guild
    pub commons_license_code: u8,             // 0x39: 0x01=PC-PAYDOWN-1.0, 0x02=CC-BY-NC-ND
    pub out_of_band_vouch_count: u16,         // 0x3A: Verified social endorsements
    pub reserved_flags: u32,                  // 0x3C: Explicit zeroed padding
}

const _: () = assert!(core::mem::size_of::<CommonsSocialEnvelope64>() == 64);
const _: () = assert!(core::mem::align_of::<CommonsSocialEnvelope64>() == 8);
```

# **23\. Five-Stratum Human-Ready Application Stack, Symbolic-to-Neuro-Symbolic Continuum & Behavior-Adaptive External Platform Governance**

## **23.1 De-Conflating Symbolic AI, Sub-Symbolic Neural Models & Autonomous Agents (Postures P0, P1 & P2)**

Modern technology vendor marketing routinely conflates two distinct foundational concepts: first, equating the broader field of "Artificial Intelligence" exclusively with probabilistic Large Language Models (LLMs) and sub-symbolic neural weights; and second, confusing the choice of computational paradigm with whether an autonomous agent or a living human operates the software.

1\. **Symbolic AI (Knowledge Representation & Reasoning) vs. Sub-Symbolic / Connectionist Models:** In computer science and Web Science, **QualiaDB and Webizen are built from the ground up on Symbolic AI**—Knowledge Representation and Reasoning (KR\&R) comprising 48-byte `NQuin` semantic graphs, RDFS ontologies, W3C SHACL/ShEx constraint satisfaction, N3Logic declarative deductive/defeasible rules, ODRL 2.2 rights expressions, and tabled modal SLG resolution (`qualia-slg-vm` across Deontic `0x10–0x12`, Epistemic `0x20–0x22`, Paraconsistent `0x30–0x32`, and Metric/Linear Temporal Logic `0x40–0x44`). Labeling the standalone deterministic stack as "No AI" or "Zero-AI" was a rudimentary category error: the baseline substrate is **100% Deterministic Symbolic AI**, which requires **zero probabilistic neural/LLM inference** to compute nuance, prove validity, and enforce human rights.

2\. **Direct Human Tool Use vs. Delegated Autonomous AI Agents (An Orthogonal Axis):** Whether an application executes purely on Symbolic AI (`Posture P0`) or coupled Local Neuro-Symbolic AI (`Posture P1`), every core workflow across Strata `S1..S5` MUST be fully operable through **direct human agency** (via `Aether` RSX interactive UI, forms, and `qualia-cli`) **with or without delegated autonomous software/AI agents (STRAT-3) involved in operating them**.

Every Webizen and QualiaDB `.qap` application is architected across **three composable computational postures**:  
\* **Posture P0 — Native Deterministic Symbolic AI Substrate (`qapp:Posture_P0_DeterministicSymbolicAi` — Zero Neural / Zero LLM / Zero Cloud Required):** Complete day-to-day human usefulness across all five strata powered by memory-mapped `.q42` semantic graphs, `qualia-slg-vm` symbolic reasoning (N3Logic, SHACL, modal logic), `.vibe` state machines, pure-Rust `ICU4X`, and `Aether` RSX/WGSL views—operating deterministically offline with zero sub-symbolic neural models and zero autonomous agents required.  
\* **Posture P1 — Offline Local Neuro-Symbolic AI (`qapp:Posture_P1_OfflineLocalNeuroSymbolic` — Zero Network Connectivity Required):** Couples compact, domain-specialized sub-symbolic local models (`.p64` quantized weights, `Etalon` WGSL/NPU local inference, local `Synth` acoustic/phonetic/translation/perception adapters) directly to the local `Posture P0` Symbolic AI engine on the user's hardware (`PersDev`) with **zero WAN/internet sockets (OfflineAirgapped)**. Sub-symbolic neural proposals are strictly type-checked and constrained by deterministic Symbolic AI (`SHACL` \+ `SLG-VM`) inside `Sphere::Selfhood`, usable either directly by the human or via bounded local `REL-02` assistive agents.  
\* **Posture P2 — Airlocked & Behavior-Governed External Platform Interop (`qapp:Posture_P2_AirlockedExternalPlatform`):** Enables controlled connection to external online cloud, enterprise, and hyperscale LLM platforms—including coercive or monopolistic platforms that penalize non-compliance or attempt data enclosure—strictly across the **Cryptographic Fiduciary Airlock (`qext:ExternalPlatformAirlock`)** governed by Symbolic AI behavior-escalation rules (Section 23.5).

## **23.2 Five Interlocking Application Strata & Social (Stratum S2) as Enabling Connective Tissue**

```
┌────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                  STRATUM S5: PLURALISTIC ECONOMICS                                     │
│  [ledger-commons.qap] [community-grounds.qap] [broker-rfq.qap] (Recoupment, Mutual Credit, Tax Escrow) │
└───────────────────────────────────────────────────▲────────────────────────────────────────────────────┘
                                                    │
┌───────────────────────────────────────────────────┴────────────────────────────────────────────────────┐
│                             STRATUM S4: COLLABORATIVE PROJECTS & FAIRNESS                              │
│  [collab-fairness.qap] [poet.qap] (Attribution DAGs, Milestone Escrow, Paraconsistent Dispute Sieve)   │
└───────────────────────────────────────────────────▲────────────────────────────────────────────────────┘
                                                    │
┌───────────────────────────────────────────────────┴────────────────────────────────────────────────────┐
│                          STRATUM S3: PERSONAL & FAMILY SANCTUARY WELFARE                               │
│  [wellfair.qap] (COMP-01..07 Isolation, Proximity Safety Veil, Duress Decoys, Anchor128 Plates)       │
└───────────────────────────────────────────────────▲────────────────────────────────────────────────────┘
                          ▲                         │                         ▲
                          │                         ▼                         │
┌─────────────────────────┴───────────────────────────────────────────────────┴──────────────────────────┐
│                        STRATUM S2: DECENTRALIZED SOCIAL & PERMISSIVE COMMONS                           │
│  [social-circles.qap] [pulse-chat.qap] [commons-agora.qap] (Kinship, Verified Pulse, Agora Federation) │
└───────────────────────────────────────────────────▲────────────────────────────────────────────────────┘
                                                    │
┌───────────────────────────────────────────────────┴────────────────────────────────────────────────────┐
│                 STRATUM S1: DETERMINISTIC SYMBOLIC AI & CRYPTOGRAPHIC FOUNDATIONS                      │
│  qualia-authority, qualia-vault, qualia-authz, qualia-slg-vm, Anvil, Etalon, Aether RSX, ICU4X        │
└────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Stratum S2 functions as the horizontal connective tissue uniting personal sanctuary and collective endeavors: care networks, co-guardianship quorums, project teams, and mutual credit clearing all depend directly on the social topology established in S2.

## **23.3 Multi-Posture Execution Matrix Across the Five Application Strata (P0 Deterministic Symbolic AI, P1 Offline Local Neuro-Symbolic & P2 Airlocked External Platforms)**

| Application Stratum & Core .qap Packages | Everyday Human Baseline Capabilities | Posture P0: Standalone Deterministic Engine (No AI) | Posture P1: Offline Local Small Models (.p64 / NPU, Zero Connectivity) | Posture P2: Airlocked External Platform Bridge (Behavior-Gated qext:\*) |
| :---- | :---- | :---- | :---- | :---- |
| **Stratum S1: Foundations** (`qualia-vault`, `qualia-authority`, `Anvil`, `Aether`, `ICU4X`, `qualia-cli`) | Boot/unlock, \< 150 ms shared seat switch, encrypted .hmc/.q42 storage, cold/social recovery, poly-lingual shell | `SLG-VM`, `Q42LEX` mmap search (\< 2 ms target), `Anchor128`/`92` pairing, `Anvil` P0–P2 power duty-cycling | Offline `.qac` local speech-to-IPA dictation, offline OCR/handwriting-to-`NQuin` ingestion, local anomaly hints | Outbound `Q_Sanct` proxy airlock, pairwise `did:qi` rotation, `Servo` sandbox, `0x30` adhesion-protest sealing |
| **Stratum S2: Social & Permissive Commons** (`social-circles.qap`, `pulse-chat.qap`, `commons-agora.qap`, `polyglot-commons.qap`) | Kin/guild circles, encrypted chat/voice, anti-deepfake calls, neighborhood Community Grounds boards, REM-ZERO-DEV vouching | Chronological/bioregional `SPARQL` lenses (zero ranking AI), `Anchor92` bump pairing, `REL-01..08` sliders | Offline local `.p64` cross-lingual glossing (`qmed:AuthorizedSyntheticTranslation`), offline voice-note transcripts | Airlocked ActivityPub/ATProto/webhook/API egress stripping tracking pixels; rate-throttles predatory platforms |
| **Stratum S3: Personal & Family Welfare** (`wellfair.qap`) | COMP-01..07 health/meds/allergy vault, nutrition & custom dietary/herbal tracking (L2/L3), care rosters, ProximitySafetyVeil, CRPD/CRC co-agency | Deterministic `SLG-VM` nutrient/interaction rules, printable `Anchor128` emergency cards, CRDT care calendars | Offline on-device personal journal/symptom trend surfacing & plain-language medical-term glossing (zero egress\!) | Strict `COMP-01..07` ambient-read block on external cloud portals; emits `Q-SPARQL-MM` minimal proofs or `L2..L4` refusal rationales only |
| **Stratum S4: Collaborative Projects & Fairness** (`collab-fairness.qap`, `poet.qap`, `commons-forge.qap`) | Co-authoring docs/code/.10d/.hmc & Community Grounds builds, task/milestone DAGs, pluralistic contribution logs & fair splits | W3C `PROV NQuin` DAGs, 70/20/10 or co-op split schedules, m-of-n sign-offs, `0x30` dissent branches | Offline local `.p64` code/CML assistant, offline semantic indexing & unit-test drafting under human sign-off | Sandboxed burst calls to external cloud coding/compute APIs using scrubbed synthetic context; blocks unpaid training harvesting |
| **Stratum S5: Pluralistic Economics** (`ledger-commons.qap`, `community-grounds.qap`, `broker-rfq.qap`) | Household/co-op budgets, finite creator recoupment, qualia-currency vital-care mutual credit, milestone escrow, invoicing & tax sub-vaults | Fixed-point `TransactionMicroLedger`, \$34.50/hr AUD baseline living-floor math, `qualia-snow` vouchers, `qualia-tax` | Offline cash-flow / off-grid solar-battery SOC forecasting & local receipt parsing into `NQuin` ledger entries | Automated `0x42 QdnfTariffRequired` enforcement, blinded `qualia-broker` RFQ shields, & anti-retaliation exit mirrors |

## **23.4 Collaborative Project Fairness (collab-fairness.qap) & Pluralistic Multi-Ledger Economics (ledger-commons.qap)**

**Stratum S4 Workbench (collab-fairness.qap):** Tracks real contributions across five weighted facets (direct creation, semantic instruments, care/logistics, translation/accessibility, and equipment/capital), seals every commit with bitemporal W3C PROV NQuins preserving inalienable moral attribution under UDHR Art. 27(2), releases funds via m-of-n milestone escrow, and isolates disputes in paraconsistent 0x30 branches.

**Stratum S5 Dashboard (ledger-commons.qap):** Unifies accounts into a calm side-by-side view showing Statutory Fiat / Deposit / UTXO Balances, UTXO channels, 70/20/10 finite recoupment progress toward the PC-PAYDOWN-1.0 public commons milestone, qualia-currency vital-care credits, automated tax sub-vault withholding, and off-grid solar energy exergy metrics.

## **23.5 Behavior-Adaptive Governance Engine for Coercive & Hegemonic External Platforms (qext:BehavioralPlatformGovernance)**

When a natural person or cooperative interacts with external online platforms (`Posture P2`)—particularly dominant commercial clouds, closed AI ecosystems, financial rails, or institutional portals that exhibit coercive, monopolistic, retaliatory, or data-enclosing behavior ("comply-or-be-crushed" ecosystems)—Webizen does **not** rely on static trust lists or naive vendor promises. Instead, `qualia-authz` and `webizen-navigator` run a deterministic **Behavioral Platform Ledger & Adaptive Consequence Engine (`qext:*`)** that continuously scores observed platform behavior (`qext:ObservedPlatformBehaviorEvent`) and automatically tightens future technical, legal, and economic boundary rules (`B-TIER-0` through `B-TIER-4`):

| Behavioral Posture Tier | Observed External Platform Behaviors Triggering Escalation | Automatic Technical Airlock & Context Rules Applied to Future Interactions | Normative Economic, Evidentiary & Collective-Defense Rules Triggered |
| :---- | :---- | :---- | :---- |
| **B-TIER-0: Cooperative & Fair-Terms Peer** | Honors PurposeLimitationCharter, zero unconsented scraping/training, supports open export, respects L2..L4 refusal bounds | Standard REL-03 pairwise did:qi session; structured Q\_Sanct-blinded exchange permitted per user consent | Standard reciprocity; Class A/B zero-fee commons interop or fair Class C/D microledger settlement |
| **B-TIER-1: Extractive Nudging & Telemetry Creep** | Countdown/urgency dark patterns, parasocial AI hooks, hidden shadow-coaching (qtool:hiddenCoachingAgent), silent ToS scope creep, tracking beacons | Auto-strips persuasive framing to plain-fact Aether cards (qresp:NeutralizeManipulativeAgentPrompt); downgrades context to synthetic/ephemeral tokens; rotates did:qi per request | Flags CognitiveNudgeTaintedAssent (invalidating secondary IP/data waivers); enforces 0x42 commercial tariff on inbound agent probes |
| **B-TIER-2: Coercive Lock-In & Adhesion Extortion** | Bundling vital services/work/utilities with forced data/IP surrender, blocking data portability, breaking standards interop, or penalizing privacy flags | **Shadow-Mirror & Exit-Ready Decoupling (qext:MaintainLocalShadowReplica):** Every user-authored record sent to the platform is canonically mirrored locally in .q42/.hmc first; outbound payloads scrubbed to minimum survival schema \+ Anchor92 poison/provenance watermarks | Automatically seals bitemporal 0x30 StructuralDuressReservation in .qar (SLH-DSA) preserving statutory/collective-redress claims (HUC-17) |
| **B-TIER-3: Retaliatory / Punitive Non-Compliance Abuse** | De-platforming, account freezing, shadow-banning, throttling, price-gouging, or denying service to punish refusal of unconsented AI training/surveillance | **Compartmentalized Decoy/Proxy Buffer (qext:RetaliationIsolationAirlock):** Isolates the platform inside a disposable Servo/micro-VM airlock with zero link to Sphere::Selfhood or social graph; routes multi-homed fallback channels over qualia-qdnf / cooperative mirrors | Emits signed qdb:ForensicHarmRecord into user vault \+ optional K-anonymous guild/cooperative early-warning weather report (qext:CollectivePlatformHazardSignal) |
| **B-TIER-4: Hostile Enclosure, Likeness Theft or Security Attack** | Proven unconsented .p64/LLM training on Class A/TK-BC works, deepfake voice/face cloning, credential replay, or active exploit probing | **Hard Fail-Closed Quarantine (Gate 1 / Class E):** Revokes all active leases (qresp:PropagateRevocationTombstone), blocks outbound context completely, and serves L1 constant-time opaque deny | Freezes PersonaFicta license standing (--verify-graph chain-of-title breach), demands retroactive 70/20/10 recoupment escrow, and packages regulator/court .qar evidence |

• **Hysteresis & Proof-of-Rehabilitation (`qext:RehabilitationProbationRule`):** De-escalating an external platform back toward B-TIER-0 never happens via a PR announcement; it requires sustained, cryptographically verifiable behavioral compliance across a user/cooperative-defined LTL probation horizon (0x40 *Always* zero violations over N epochs \+ settled recoupment arrears).

## **23.6 Normative RDFS, W3C SHACL & N3Logic Contract: Multi-Posture Continuum & Behavioral Platform Governance (qapp:\* & qext:\*)**

```
@prefix rdf:     <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:    <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:     <http://www.w3.org/2001/XMLSchema#> .
@prefix sh:      <http://www.w3.org/ns/shacl#> .
@prefix prov:    <http://www.w3.org/ns/prov#> .
@prefix odrl:    <http://www.w3.org/ns/odrl/2/> .
@prefix qdb:     <https://ns.civics.au/qualiadb/core#> .
@prefix qapp:    <https://ns.civics.au/qualiadb/app-stack#> .
@prefix qcollab: <https://ns.civics.au/qualiadb/collab-fairness#> .
@prefix qext:    <https://ns.civics.au/qualiadb/external-platform-governance#> .

qapp:HumanReadyApplicationPackage a rdfs:Class ; rdfs:subClassOf rdfs:Resource .
qcollab:CollaborativeFairnessProject a rdfs:Class ; rdfs:subClassOf rdfs:Resource , prov:Activity .
qext:ExternalPlatformGovernanceProfile a rdfs:Class ; rdfs:subClassOf odrl:Policy , rdfs:Resource .
qext:ObservedPlatformBehaviorEvent a rdfs:Class ; rdfs:subClassOf prov:Activity , rdfs:Resource .

# SHACL Shape 1: Multi-Posture Sufficiency — Must Run Standalone (P0), Support Offline Local Models (P1) Without Cloud Leak, and Airlock External Platforms (P2)
qapp:MultiPostureApplicationSufficiencyShape a sh:NodeShape ;
    sh:targetClass qapp:HumanReadyApplicationPackage ;
    sh:property [ sh:path qapp:supportsPostureP0StandaloneDeterministic ; sh:hasValue true ; sh:minCount 1 ] ;
    sh:property [ sh:path qapp:supportsPostureP1OfflineLocalModelsZeroWan ; sh:hasValue true ; sh:minCount 1 ] ;
    sh:property [ sh:path qapp:enforcesPostureP2ExternalPlatformAirlock ; sh:hasValue true ; sh:minCount 1 ] ;
    sh:not [ sh:property [ sh:path qapp:requiresExternalCloudAiForCoreWorkflow ; sh:hasValue true ] ] .

# SHACL Shape 2: Coercive / Retaliatory External Platforms (Tier >= 2) Must Never Receive Unscrubbed Context or Unmirrored Primary Custody
qext:BehavioralPlatformAirlockShape a sh:NodeShape ;
    sh:targetClass qext:ExternalPlatformGovernanceProfile ;
    sh:not [
        sh:and (
            [ sh:property [ sh:path qext:currentBehavioralRiskTier ; sh:minInclusive 2 ] ]
            [ sh:or (
                [ sh:property [ sh:path qext:permitsUnmirroredPrimaryDataCustody ; sh:hasValue true ] ]
                [ sh:property [ sh:path qext:permitsRawVaultOrSocialGraphEgress ; sh:hasValue true ] ]
            ) ]
        )
    ] .

# SHACL Shape 3: Collaborative Fairness Charter
qcollab:FairCollaborationCharterShape a sh:NodeShape ;
    sh:targetClass qcollab:CollaborativeFairnessProject ;
    sh:property [ sh:path qcollab:attestationEscrowThreshold ; sh:minInclusive 1 ; sh:minCount 1 ] ;
    sh:property [ sh:path qcollab:preservesMoralRightsAttribution ; sh:hasValue true ; sh:minCount 1 ] .
```

**Executable N3Logic Rule — Dynamic Escalation of Future Platform Restrictions Based on Observed Retaliatory/Coercive Behavior (qualia-slg-vm):**

```
@prefix log:   <http://www.w3.org/2000/10/swap/log#> .
@prefix math:  <http://www.w3.org/2000/10/swap/math#> .
@prefix qext:  <https://ns.civics.au/qualiadb/external-platform-governance#> .
@prefix qresp: <https://ns.civics.au/qualiadb/protocol-response#> .

{
    ?event a qext:ObservedPlatformBehaviorEvent ;
           qext:observedPlatform ?platform ;
           qext:behaviorClass ?bClass .
    ?bClass log:in ( qext:RetaliatoryServiceThrottle qext:CoerciveAdhesionLockIn qext:UnconsentedTrainingHarvest ) .
    ?profile a qext:ExternalPlatformGovernanceProfile ;
             qext:governsPlatform ?platform .
} => {
    ?profile qext:escalateToBehavioralRiskTier 3 ;
             qext:enforceLocalShadowMirrorFirst true ;
             qext:restrictEgressToSyntheticMinimumAirlock true ;
             qext:requireAnchor92ProvenanceAndPoisonSeal true ;
             qext:sealForensicHarmAndProtestReservation true ;
             qresp:resolvedAction qresp:EnforceAdaptivePlatformContainment .
} .
```

## **23.5 Normative RDFS & W3C SHACL Contract: Zero-AI Sufficiency & Collaborative Fairness (qapp:\* & qcollab:\*)**

```
@prefix rdf:     <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:    <http://www.w3.org/2000/01/rdf-schema#> .
@prefix sh:      <http://www.w3.org/ns/shacl#> .
@prefix prov:    <http://www.w3.org/ns/prov#> .
@prefix qapp:    <https://ns.civics.au/qualiadb/app-stack#> .
@prefix qcollab: <https://ns.civics.au/qualiadb/collab-fairness#> .

qapp:HumanReadyApplicationPackage a rdfs:Class ; rdfs:subClassOf rdfs:Resource .
qcollab:CollaborativeFairnessProject a rdfs:Class ; rdfs:subClassOf rdfs:Resource , prov:Activity .

qapp:ZeroAiBaselineSufficiencyShape a sh:NodeShape ;
    sh:targetClass qapp:HumanReadyApplicationPackage ;
    sh:property [ sh:path qapp:passesDeterministicZeroAiUsabilityGate ; sh:hasValue true ; sh:minCount 1 ] ;
    sh:not [ sh:property [ sh:path qapp:requiresProbabilisticAiForCoreWorkflow ; sh:hasValue true ] ] .

qcollab:FairCollaborationCharterShape a sh:NodeShape ;
    sh:targetClass qcollab:CollaborativeFairnessProject ;
    sh:property [ sh:path qcollab:attestationEscrowThreshold ; sh:minInclusive 1 ; sh:minCount 1 ] ;
    sh:property [ sh:path qcollab:preservesMoralRightsAttribution ; sh:hasValue true ; sh:minCount 1 ] .
```

# **24\. Consolidated Application & Network Requirements and Staged Bootstrap Pipeline (Stages B0–B3)**

## **24.1 Software Application Requirements (APP-REQ-01 through APP-REQ-12)**

28. **APP-REQ-01: Explicit aura Fiduciary Hat Switcher:** UI shells must provide an unambiguous, non-spoofable visual status indicator displaying the active operational role (Class A Personal, Class B Civics Commons, Class C Enterprise Mandate, or Class D Delegated Agent), immediately updating memory bindings and cryptographic compartment targets.  
29. **APP-REQ-02: Granular Sanctuary Vault & Succession Management:** WellFair must allow users to configure independent CDEK keys, succession beneficiaries, and emergency clinical scopes across COMP-01 through COMP-07 without requiring technical expertise.  
30. **APP-REQ-03: Sub-150ms Multi-User Seat Switch (GAP-01):** Interactive desktop/mobile runtimes must execute zero-downtime memory zeroization and key page swapping upon BioSeal or Anchor128 tap on shared household and shift-work terminals.  
31. **APP-REQ-04: Mandatory Verifier-First Mutual Attestation (GAP-03):** Terminals and servers must prove their own Anvil silicon attestation, certified steward credential, and signed PurposeLimitationCharter before requesting or receiving any user ZKP or biometric token.  
32. **APP-REQ-05: Calm Fiduciary Computing & Zero-Prompt Continuity (GAP-06):** User interfaces must avoid repetitive popups, utilizing background multi-device sheaf continuity for routine tasks and reserving high-contrast modal overlays exclusively for critical causal boundaries.  
33. **APP-REQ-06: Continuous Presence & Off-Grid Solar Duty-Cycling:** Implement the PersistentPresenceState64 S0..S5 state machine, transitioning passive sensor power tiers (P0..P2) dynamically based on battery state-of-charge and environmental risk.  
34. **APP-REQ-07: Anti-Surveillance Workplace Isolation & Zero-Bossware Guarantee:** Class C workplace execution must strictly prevent the exfiltration of raw sensor data, gaze heatmaps, or off-duty telemetry to corporate servers.  
35. **APP-REQ-08: Silent Proximity Safety Veiling Configurator:** WellFair must allow users to register adversary wireless/acoustic signatures that trigger immediate, silent compartment zeroization without UI error cues.  
36. **APP-REQ-09: Inter-Agent Relationship Charter Studio:** Provide an intuitive interface for authoring REL-01..08 charters, binding anti-parasocial firewalls, right-to-disconnect windows, and bitemporal adhesion-under-protest reservations.  
37. **APP-REQ-10: Principal-Governed Refusal Rationale Controls:** Enable users to establish granular disclosure ceilings (L0..L5) across relationships, automating constructive remediation hints without disclosing private religious or clinical facts.  
38. **APP-REQ-11: Poly-Lingual & Concept-First Social UI (APP-SOC-01..06):** Deliver the complete social and commons application suite with pure-Rust ICU4X text shaping, multi-calendar support, and first-class oral and sign-language media handling.  
39. **APP-REQ-12: Five-Stratum Useful Maturity & Deterministic \--no-ai-agents Sufficiency:** Guarantee that all core workflows across Foundations, Social, Welfare, Collaborative Projects, and Economics execute with complete fidelity when probabilistic AI models are disabled.

## **24.2 Network & Databox Requirements (NET-REQ-01 through NET-REQ-07)**

40. **NET-REQ-01: Q\_Sanct Egress Functor & Transport Security:** Strip all raw biometrics and granular spatio-temporal coordinates before packet transmission; enforce quinn-proto pure-PQC ML-KEM-768 and ML-DSA-65 channel binding on all webizen-host nodes.  
41. **NET-REQ-02: Pairwise did:qi & Recoupment Tariff Metering:** Enforce unlinkable pairwise pseudonyms across origins; respond with 0x42 QdnfTariffRequired when uncredentialed automated scrapers exceed baseline rates.  
42. **NET-REQ-03: Transport Neutrality & Anti-Snooping:** Ensure zero penalty for clients operating behind CGNAT, Starlink, Tor, or localized mesh networks; enforce Shield::QuasiPublic in commercial Wi-Fi environments.  
43. **NET-REQ-04: K-Anonymous Shard Hosting & Databox Federation:** Distribute encrypted recovery syndromes across k \>= 1,024 read-only shards; sync encrypted vault backups and canary alerts across Solid-CSS-Databox instances.  
44. **NET-REQ-05: Sub-Second Revocation Propagation (GAP-04):** Distribute Bitstring Status List updates and signed revocation tombstones over pulse gossip within 500 ms of issuance.  
45. **NET-REQ-06: Monotonic Network Time Synchronization (GAP-05):** Bind epoch leases against TriClockEnvelope, combining hardware counters, qualia-snow consensus epochs, and authenticated Roughtime to defeat clock rewind attacks.  
46. **NET-REQ-07: Permissive Commons CRDT Mesh Federation:** Replicate Commons artifacts and social graph updates using M31 RLN rate-limited CRDT gossip over local and planetary meshes, bridging ActivityStreams-RDF cleanly.

## **24.3 Eleven-Stage Prerequisite Application Bootstrap Pipeline (APP-PIPE-01 through APP-PIPE-11)**

| Boot Stage & Order | Prerequisite Application / Binary | Repository & Package Target | Why It Must Exist \*Before\* Full Auth Enablement | Minimum Viable Enablement Gate (MVEG) |
| :---- | :---- | :---- | :---- | :---- |
| **APP-PIPE-01 (Stage B0)** | CML & Seed Bundle Compiler | `WebCivics/ns`, `qualiaDB` | Defines CML vocabulary and compiles hr-core-seed-v1.q42 cartridges. | Deterministic compilation of HR01..HR12 seed NQuin SuperBlocks. |
| **APP-PIPE-02 (Stage B0)** | Headless Vault & Braid Engine | `qualia-vault`, `qualia-authority` | Provides core mlock memory management, CDEK isolation, and fixed-point math. | \#\[no\_std\] cargo test verifying Dempster-Shafer fusion & unwrap. |
| **APP-PIPE-03 (Stage B1)** | Headless Admin & Recovery CLI | `qualia-cli` | Enables headless testing of disaster recovery ceremonies and shard distribution. | Successful offline REM-SELF and REM-ZERO-DEV CLI drills. |
| **APP-PIPE-04 (Stage B1)** | Pure-PQC QDNF Server | `webizen-host` | Hosts K-anonymous shards and terminates post-quantum QUIC sessions. | quinn-proto ML-KEM-768 handshake passing 10k req/s stress benchmark. |
| **APP-PIPE-05 (Stage B1)** | Decentralized Databox Node | `Solid-CSS-Databox` | Distributes status lists, pulse messages, and encrypted vault backups. | Sub-second revocation gossip and encrypted backup replication. |
| **APP-PIPE-06 (Stage B2)** | Silicon Attestation Daemon | `anvil`, `etalon` | Binds physical hardware enclaves, camera sensors, and IMUs to Braid. | Hardware attestation passport and WGSL liveness compute verification. |
| **APP-PIPE-07 (Stage B2)** | Sanctuary Manager App | `wellfair.qap` | Configures personal selfhood partitions, safety veils, and relationship charters. | Live test of ProximitySafetyVeil silent RAM zeroization. |
| **APP-PIPE-08 (Stage B2)** | Native Compositor UI Shell | `Aether RSX`, `webizen-desktop` | Renders aura context switches, Trust HUD, and biometric consent gates. | 60 FPS smooth rendering with zero JavaScript / V8 dependencies. |
| **APP-PIPE-09 (Stage B3)** | Walletless Public Kiosk | `civic-kiosk.qap` | Validates Mode M4-W walletless single-purpose ZKP verification in public venues. | Plonky3 M31 STARK proof generation and clean memory wipe in \< 150 ms. |
| **APP-PIPE-10 (Stage B3)** | Social & Commons Suite | `commons-agora.qap`, `social-circles.qap` | Establishes horizontal social connective tissue uniting personal sanctuary and projects. | M31 RLN rate-limited posting, BCP-47 localization, and zero-jargon UX. |
| **APP-PIPE-11 (Stage B3)** | Fair Projects & Economics | `collab-fairness.qap`, `ledger-commons.qap` | Delivers multi-author project attribution, escrow, and pluralistic economics. | End-to-end milestone settlement verified under strict \--no-ai-agents flag. |

## **24.4 Safe Three-Phase Workspace Cutover Protocol (Phase Alpha \-\> Phase Beta \-\> Phase Gamma)**

To upgrade production infrastructure and development environments without causing developer lockout or operational interruption:

\* **Phase Alpha (Dual-Stack Coexistence — Immediate):** Build and deploy pure-PQC algorithms (ML-DSA-65/87, ML-KEM-768/1024, SLH-DSA, and Plonky3 M31) in parallel with legacy stacks. Both old and new endpoints authenticate successfully, verifying bit-level compatibility and performance budgets.  
\* **Phase Beta (Default Post-Quantum Promotion — Mid-2027):** All newly initialized vaults, keys, and network sessions default to pure-PQC suites. Legacy elliptic curves (secp256k1, Ed25519, P-256) are relegated strictly to read-only historical verification and quarantined external UTXO blockchain adapters.  
\* **Phase Gamma (Zero-ECC Cutover & Deprecation Freeze — Prior to Dec 31, 2027):** Complete removal of classical curve generation across the entire workspace in compliance with NIST, ASD, and CNSA 2.0 mandates. Internal APIs lock legacy curve compilation behind explicit cargo features.

## **24.5 Shared Pure-Rust Aether RSX Fiduciary Widget Kit (6 Zero-JS Components)**

47. **\<AuraContextBanner/\>:** Renders the active fiduciary role (Class A..D) with unmistakable color-coded status, ensuring users always know which hat they are wearing.  
48. **\<BraidConfidenceMeter/\>:** Displays continuous fixed-point confidence (T0..T4) in human presence and endpoint custody using serene visual gradients.  
49. **\<FiduciaryConsentOverlay/\>:** A high-contrast, non-bypassable modal dialog presenting unambiguous transaction terms for deliberate volitional sign-off.  
50. **\<AnchorCrestScanner/\>:** Real-time camera viewfinder widget that extracts and verifies steganographic Anchor92/128 physical watermarks.  
51. **\<MicroLedgerVoucherTicker/\>:** Displays live off-chain micropayment balances, velocity allowance caps, and 70/20/10 recoupment paydown meters.  
52. **\<SafeCallTrustHud/\>:** Real-time videoconference overlay displaying bilateral BioSeal trust status, active screen-light challenge loops, and deepfake warning indicators.

# **PART VII — Staged Engineering Work Packets & Verification Invariants**

# **25\. Staged Engineering Work Packets (WP-AUTH-01 through WP-AUTH-22)**

| Work Packet | Target Crate(s) / Repo | Agent Tier | Upstream Prerequisites | Primary Deliverables & Compile/Runtime Gates |
| :---- | :---- | :---- | :---- | :---- |
| **WP-AUTH-01** | `qualia-authority` | 5.5 / LUNA | None | Core fixed-point Dempster-Shafer Braid evaluator; 128B AuthBraidAssessment struct; cargo test \--package qualia-authority. |
| **WP-AUTH-02** | `qualia-vault` | 5.5 / LUNA | WP-AUTH-01 | COMP-01..07 memory-locked partitioning; zeroization on thread drop; verification of cold-capsule unwrap. |
| **WP-AUTH-03** | `qualia-authz` | 5.5 / LUNA | WP-AUTH-01 | Modal deontic/epistemic/LTL evaluation in 42 MiB SlgArena; sub-millisecond execution benchmarks. |
| **WP-AUTH-04** | `qualia-qdnf` | 5.5 / LUNA | WP-AUTH-01 | Q\_Sanct quotient functor implementation; zero raw biometric egress in QUIC packet streams. |
| **WP-AUTH-05** | `anvil` | 5.5 / LUNA | None | TPM 2.0 / Android pKVM attestation; AnvilNodeProfile64 generation in \#\!\[no\_std\]. |
| **WP-AUTH-06** | `etalon` | 5.5 / LUNA | WP-AUTH-05 | WGSL compute shaders for rPPG pulse-transit, screen glint, and 18.5 kHz acoustic Doppler screening. |
| **WP-AUTH-07** | `webizen-desktop` | 5.5 / LUNA | WP-AUTH-02..04 | Aether RSX shell; aura context switcher (Class A..D); Wayland non-spoofable status indicators. |
| **WP-AUTH-08** | `webizen-mobile` | 5.5 / LUNA | WP-AUTH-05..07 | Android AVF micro-VM integration; UWB \< 1.5m ranging mesh; camera-torch PPG fallback. |
| **WP-AUTH-09** | `wellfair` | 5.5 / LUNA | WP-AUTH-02, 03 | Sphere::Selfhood GUI; ProximitySafetyVeil configurator; DuressVault decoy generation. |
| **WP-AUTH-10** | `poet` | 5.5 / LUNA | WP-AUTH-06 | PhoneticLikenessFrame64 streams; Anchor92 polar watermarking in .hmc containers. |
| **WP-AUTH-11** | `qualia-license` | 5.5 / LUNA | WP-AUTH-03 | 70/20/10 recoupment calculator; finite paydown meters; ODRL license policy compiler. |
| **WP-AUTH-12** | `qualia-currency` | 5.5 / LUNA | WP-AUTH-01, 11 | DualFacetVitalIssuance; mutual credit clearing; anti-bot-farming issuance protections. |
| **WP-AUTH-13** | `qualia-broker` | 5.5 / LUNA | WP-AUTH-11 | Blinded RFQ deal intent matching; multi-officer corporate approval trees. |
| **WP-AUTH-14** | `qualia-tax` | 5.5 / LUNA | WP-AUTH-11 | Ring-fenced tax escrow; automated DTA royalty splits; GST statutory calculations. |
| **WP-AUTH-15** | `qualia-snow` | 5.5 / LUNA | WP-AUTH-01 | Avalanche DAG consensus; pure-PQC BLAKE3-MAC pulse voting; partition leases. |
| **WP-AUTH-16** | `qualia-utxo` | 5.5 / LUNA | WP-AUTH-11 | Quarantined legacy ECC rail bridges (BCH, BTC, DOGE); 3,504B HybridChannelVoucher. |
| **WP-AUTH-17** | `qualia-juris` | 5.5 / LUNA | WP-AUTH-03 | Geneva IHL carve-outs; 3P-COURT selective Merkle extraction; jurisdictional boundaries. |
| **WP-AUTH-18** | `qualia-cli` | 5.5 / LUNA | WP-AUTH-01..03 | Complete headless administration suite; offline REM-SELF recovery drills. |
| **WP-AUTH-19** | `qualiaDB`, `webizen` | 5.5 / LUNA | WP-AUTH-03, 11 | Human-Rights Implication Production Pipeline, HR01..HR12 Seed Semantic Instrument Bundle & Multi-Contributor Overlay Verifier. |
| **WP-AUTH-20** | `qualia-authz`, `wellfair` | 5.5 / LUNA | WP-AUTH-03, 19 | Principal-Bounded Refusal Rationale Engine (qrationale:\*), L0..L5 Rationale Disclosure Lattice & Instrument Breach Explainer. |
| **WP-AUTH-21** | `webizen`, `Aether` | 5.5 / LUNA | WP-AUTH-04, 07 | Permissive Commons & Decentralized Social Suite (APP-SOC-01..06), Zero-Jargon UX & \#\!\[no\_std\] ICU4X Poly-Lingual Engine (qi18n:\*). |
| **WP-AUTH-22** | `webizen`, `wellfair`, `poet`, `qualiaDB` | 5.5 / LUNA | WP-AUTH-11, 12, 19, 21 | Collaborative Project Fairness Workbench (collab-fairness.qap), Pluralistic Economics Dashboard (ledger-commons.qap) & Deterministic \--no-ai-agents Sufficiency Gate. |

# **26\. System Acceptance Criteria & Verification Invariants (AC-01 through AC-16)**

53. **Unbroken Server, Dev-Agent & Public-Web Execution:** Runtime postures M1 (servers), M2 (agents), and M3 (public web H0) operate cleanly without enforcing interactive local presence hardware.  
54. **Zero Binary Pass/Fail Collapses:** Authentication must never evaluate to a single raw boolean; all session evaluations must produce an AuthBraidAssessment fixed-point basis-point vector.  
55. **Hardware-Backed Endpoint Identity:** Silicon root attestation (Anvil TPM 2.0 or Android AVF pKVM) must be cryptographically distinguishable from software-only agent instances.  
56. **Strict AuthN vs. AuthZ Separation:** Authentication state must never directly grant data access; every resource operation must clear independent modal evaluation in qualia-authz.  
57. **Sanctuary RAM Isolation:** Raw biometric frames and CDEK keys must reside in mlock-pinned memory and zeroize within 5 ms of use.  
58. **Pure-PQC Transport Security:** Network connections must employ ML-KEM-768/1024 and ML-DSA-65/87, with all pairing-based curves strictly disallowed.  
59. **Zero Raw Biometric Wire Egress:** Raw physiological waveforms must never cross process or network boundaries, conforming strictly to the Q\_Sanct quotient functor.  
60. **Spontaneous Proximity Safety Veiling:** Detection of restricted adversary signatures must trigger silent compartment veiling with zero UI error artifacts.  
61. **Sub-150ms Multi-User Seat Switch:** Shared devices must execute complete cryptographic seat transitions within 150 ms via user-space key zeroization.  
62. **In-Band Media Provenance Survival:** Media watermarks generated via Anchor92 must survive standard transcoding and resolve to author attributions.  
63. **Walletless ZKP Entitlement Verification:** Natural persons must be able to prove specific single-purpose rights via Q-SPARQL-MM without carrying hardware tokens.  
64. **Free-Will Volitional Qualification & Self-Defined Inter-Agent Charter Enforcement:** Assent must be evaluated across coercion vectors and inter-agent relationship charters, preserving adhesion-under-protest reservations and anti-parasocial firewalls.  
65. **Traceable Human-Rights Seed Bundle & Non-Regressive Multi-Contributor Evolution:** The hr-core-seed-v1.q42 bundle must compile deterministically from primary human-rights provisions into HR01..HR12 cartridges, enforcing non-derogable Ring 0 floors across third-party overlays.  
66. **Principal-Bounded Refusal Rationale Without Sensitive Over-Disclosure:** Refusal explanations must project strictly within the principal's authorized L0..L5 disclosure tier, dropping to L0/L1 under duress or safety veils.  
67. **Frictionless Zero-Jargon Usability, Anti-Rage-Bait Social Federation & Poly-Lingual / Oral-First Internationalisation:** Social and commons applications must enforce the five usability invariants, pure-Rust ICU4X text shaping, and equal validity for oral and sign-language documents.  
68. **Five-Stratum Human Application Usefulness & Deterministic Zero-AI Baseline Sufficiency:** Daily workflows across Foundations, Social, Welfare, Collaborative Projects, and Economics must achieve complete, end-to-end execution with all probabilistic AI adapters disabled (--no-ai-agents).

| Use Case ID & Domain | Grounding Rights & ns.webcivics.net CML Modules | Triggering Real-World Circumstance | Active Braid / Social / Compartment Elements | Deterministic Protocol Response (qresp:\*) |
| :---- | :---- | :---- | :---- | :---- |
| **HUC-01: Disaster & Bushfire/Flood Total Device Loss** | UDHR Art. 6, ICESCR Art. 11; `cml:DisasterEvacuationContext`, `care#` | Person evacuates bushfire/flood with zero devices; accesses `.qar`/`.q42` backup mirror at community relief hub (`Basecamp: RERSS`) | `REM-ZERO-DEV` (`k-of-n` cross-ring social vouching \+ local webcam/torch `BioSealRep` or episodic `Argon2id`) | **`qresp:ExecuteZeroDeviceReGenesis`** (fast-tracked via in-person relief-quorum waiver; rotates lost device keys; restores civil/welfare credentials). Note: `Q-SPARQL-MM` walletless ZKP predicates allow immediate single-purpose relief, healthcare, and transit verification even before the person completes full `REM-ZERO-DEV` vault re-genesis on a replacement personal device. |
| **HUC-02: Unconscious Emergency Medical Triage** | UDHR Art. 3 & 25; `wellfair:EmergencyVital`, `care:AcuteTriageContext` | Unconscious/non-verbal patient in ambulance, ED (`Env_ClinicalFiduciary`), or off-grid trail (`Env_BiosphereOffGrid`) | Patient `Anchor128` crest (`ID-13`) \+ Paramedic/AHPRA `ClinicalResponderVC` (`ID-31`) OR 2-witness UWB Good-Samaritan co-sign | **`qresp:UnsealBreakGlassVitalOnly`** (unseals `COMP-01` allergies/meds/accommodations *only*; keeps `COMP-02..07` opaque; logs immutable `.qar` receipt \+ guardian `pulse`) |
| **HUC-03: Coercive Control, Domestic Violence & Stalker Flight** | UDHR Art. 3 & 12, CEDAW, CRC; `wellfair:SanctuaryDuressContext` | Abuser demands vault unlock at gunpoint/coercion, OR estranged abusive partner attempts social-recovery collusion, AR garment scan, or enters physical room/vehicle while victim is actively using device | `SanctuaryDuressVault` decoy PIN/gesture, `BIO-15`/`BIO-08` stress-duress flag, `ProtectiveBlockList`, ring-stratified social threshold, and **Ambient Abuser Co-Presence Veiling (`qauthz:ProximitySafetyVeilRule`)** sensing salted BLE/UWB MAC, voice formant (`BIO-08`), or second-face (`BIO-05/06`) | **`qresp:EmitSilentDuressDecoy`**, **`qresp:ConstantTimeOpaqueDeny`** (presents plausible benign decoy surface; silently freezes `COMP-01..07` & prunes hostile guardian shard), and **`qresp:ApplySilentProximitySafetyVeil`** (instantly veils escape plans, mutes `pulse` toasts/chimes, zeroizes `CDEK` pages, and enforces LTL cool-down hysteresis \+ All-Clear gesture even during fully authenticated `T4` owner sessions) |
| **HUC-04: Refugee, Statelessness & Border Device Confiscation** | 1951 Refugee Conv., UDHR Art. 14 & 15; `hr:DisplacementSanctuaryContext` | Displaced person crosses border; handset confiscated or searched; needs to prove educational/clinical credentials & recover family chronicles later | **Travel-Shell Ephemeral Profile** (zero local `COMP-02..07` storage on border handset) \+ remote `REM-ZERO-DEV` post-crossing | **`qresp:MountTravelShellZeroPayload`** at border; **`qresp:SelectiveZkpCredentialPresentation`** at host clinic/UNHCR without leaking origin network graph. Note: `Q-SPARQL-MM` walletless ZKP predicates allow immediate single-purpose relief, healthcare, and transit verification even before completing full `REM-ZERO-DEV` vault re-genesis on a replacement personal device. |
| **HUC-05: Evolving Childhood Agency & Split/Protective Custody** | UN CRC Arts. 7, 8, 12, 16; `care:EvolvingChildAgencyContext`, `FamilyVillagePersonalVps` | Child growing from infancy \-\> adolescence; lost child in rural blackspot; or family-court protective restriction against one parent | Parental 1-of-2 / 2-of-2 FROST custody transitioning via age/maturity ODRL bands; 4–8 KiB washproof NFC button (`ML-KEM-1024` epoch-locked) | **`qresp:EnforceGraduatedChildCoAgency`** & **`qresp:UnsealEpochLockedChildSafetyCapsule`** (enforces 72h responder TEE audit-flush lock; blocks restricted party in constant time) |
| **HUC-06: Disability, Ageing, Illness & Supported Decision-Making** | UN CRPD Art. 12; `care:SupportedDecisionContext`, `wellfair#` | Stroke, motor/speech impairment, dementia onset, or neurodivergent sensory overload impairs standard sensors or solo financial management | `SubsetProjectionFunctor` (`BIO-07` gaze / `BIO-14` switch / `BIO-18.qac` HCO) \+ `3P-GUARD` non-binary ODRL co-signature / protective veto | **`qresp:AdaptAccessibleModality`** (`ImpairedFacultyCompensation`) \+ **`qresp:EnforceSupportedCoAgency`** (co-guardian vetoes exploitative transfers above threshold without stripping person's daily agency). Note: `Q-SPARQL-MM` walletless ZKP predicates allow immediate single-purpose relief, healthcare, and transit verification even before completing full `REM-ZERO-DEV` vault re-genesis. |
| **HUC-07: Whistleblowing, Human-Rights Evidence & Coerced Labor** | UDHR Art. 19 & 27(2), ICESCR Art. 7; `hr:CounterRecordContext` | Worker pressured by `PersonaFicta` to launder commercial work through personal Class A vault, OR citizen documenting institutional abuse/environmental harm | Field-capture `.hmc` \+ `.qar` SLH-DSA bitemporal seal \+ paraconsistent `0x30` ClaimGraph \+ `attest-coerced-work` | **`qresp:SealBitemporalCounterRecord`** & **`qresp:SafeHarborWorkerConversion`** (protects worker from liability; flags corporate unlicensed chain-of-title; seals `COMP-07` whistleblower draft) |
| **HUC-08: Off-Grid, Rural, Maritime & Disconnected Civics** | Equal human dignity regardless of geography; `cml:DelayTolerantMeshContext` | Living/working off-grid on solar \+ Starlink CGNAT or HF/LoRa/LAN `:4242` local camp mesh with multi-day internet outages | Cached `.q42` trust roots, local `mu_mesh` UWB/LAN `:4242` constellation, delay-tolerant `pulse` store-and-forward bundles, `NET-REQ-03` neutrality | **`qresp:GrantOfflineLocalSlgExecution`** (zero CGNAT/Starlink penalty; offline signed vouchers/receipts reconcile deterministically via CRDT/`qualia-snow` upon reconnection) |
| **HUC-09: Indigenous Traditional Knowledge (TK/BC) & Country Custody** | UNDRIP Arts. 11 & 31; `cml:CustodialTraditionContext`, `poiesis#` | Elders & Indigenous Rangers recording sacred ecological, songline, or ethnobotanical `.hmc`/`.10d` knowledge with seasonal/gender/kinship viewing rules | Multi-custodian group FROST threshold (`ID-29`/`ID-31`) \+ `hmc` chunk flag `0x0008` (Cultural-Sensitivity-Gated) \+ ODRL `TK/BC` duties | **`qresp:EnforceCollectiveCustodialGate`** (blocks commercial AI training harvesting completely; gates `.hmc` sub-streams by attested custodial kinship/initiation VC) |
| **HUC-10: Humanitarian Clinic, SES/Fire Brigade & Sanctions Carve-Out** | Geneva Conventions IHL, ICESCR Art. 12 & 15; `qjur:HumanitarianExemption` | Volunteer rural fire brigade fabricating `PLINTH-STD-1X1` cassette, or humanitarian clinic operating inside a sanctioned conflict zone | **Class B (0x02)**`HumanitarianCommonsVC` (`ID-31`) \+ `qualia-juris` Volume IV humanitarian IHL carve-out predicate | **`qresp:GrantHumanitarianZeroFeeAndIhlExemption`** (permits lifesaving clinical/water/emergency software & `.10d` fabrication while keeping weapons/proliferation Dual-Use gates blocked) |
| **HUC-11: Bereavement, Probate Succession & Inner-Sanctum Dignity** | Post-mortem family care & personal dignity; `qjur:TestamentaryContext` | Natural person passes away; family seeks heirloom `.hmc` chronicles & ongoing `mediaprophet/license` royalties while protecting private therapy notes | Death/Probate VC \+ Executor FROST quorum \+ **30-day Living-Principal Liveness Veto Window** | **`qresp:InitiateTimeLockedProbateDistribution`** (cancels instantly if living person emits any liveness pulse; after 30d distributes `COMP-03..05` per directive and **`qresp:TriggerCryptoShredComp07`**) |
| **HUC-12: Judicial Court Order & Anti-Fishing Subgraph Disclosure** | ICCPR Art. 14 & 17 (fair trial & privacy); `qjur:JudicialDisclosureContext` | Court serves statutory warrant/subpoena for specific financial or contract records (`COMP-03` / `COMP-06`) | Signed `JudicialDisclosureInstrument` (`ID-31`) evaluated by `qualia-juris` jurisdictional & human-rights proportionality SHACL gate | **`qresp:EmitMerkleRedactedSubgraph`** (exports *only* matching 48-byte `NQuin` predicates with BLAKE3 Merkle inclusion/redaction proofs; blocks unlawful fishing; logs gag-expiry user alert) |
| **HUC-13: Non-Consensual Intimate Deepfakes, Image-Based Abuse & Youth Bullying** | UDHR Art. 12, CRC Art. 16 & 34, CEDAW; `wellfair:LikenessDignityContext` | Victim (adult or child) discovers synthetic intimate or defamatory deepfake circulating online | Victim's `WellFair` generates a zero-knowledge POI Non-Origin & Biometric/Sensor Refutation Proof (proving the viral clip lacks valid `did:qiAnchor92` seal and violates victim's true physical/phonetic invariants without exposing raw private photos) | **`qresp:EmitCryptographicDeepfakeRefutationNotice`** \+ statutory takedown/injunctive evidentiary `.qar` bundle (e.g., eSafety / criminal code evidentiary package) |
| **HUC-14: AI Voice/Video Clone Financial Scams & Elder/Family Emergency Extortion** | UDHR Art. 12 & 17; `care:SafeCallProtectionContext` | Scammer uses 3-second scraped voice/video clone to call an elder, parent, or cooperative treasurer claiming an urgent kidnapping/hospital wire transfer | `Aether` Trust HUD detects missing bilateral `.emf` photon-loop, failed `Anchor92` live watermark, and vocal-tract/viseme mismatch | **`qresp:QuarantineUnverifiedSyntheticCall`** \+ high-contrast calm family warning banner \+ out-of-band `pulse` check to the real relative's constellation |
| **HUC-15: Journalism, Civic Speech, Election Disinformation & Retalked Quote Splicing** | ICCPR Art. 19 & 25; `hr:EpistemicSpeechIntegrityContext` | Public figure, community leader, researcher, or election candidate has authentic speech micro-spliced or AI-retalked to reverse their stated position | Chained `PhoneticLikenessFrame64` (`0x28`) \+ in-band `Anchor92` watermark proves exact millisecond splice/phoneme substitution against original signed IPA transcript | **`qresp:VerifyPhoneticTranscriptLineage`** / **`qresp:FlagPhoneticVisemeSpliceBreach`** |
| **HUC-16: Performers, Speakers, Teachers & Indigenous Oral Custodians vs. Unauthorized AI Cloning** | UDHR Art. 27(2), ICESCR Art. 15(1)(c), UNDRIP Art. 31; `poiesis:LikenessLicensingContext` | Studio, AI vendor, or dubbing platform attempts to train `.p64`/external voice-or-avatar models on a human performer's or Elder's recordings, OR licenses consensual multilingual accessibility dubbing | Enforces `ID-33LikenessConsentLeaseVC` via `qualia-license` | Blocks unconsented training (**`qresp:BlockUnconsentedLikenessHarvest`**), while consensual commercial dubbing/avatar use routes automatic `70/20/10` \+ `$34.50/hr` AUD living-floor microledger royalties directly to the living human speaker |

| HUC-17: Economic Adhesion Contracts, Welfare Conditionality & Consent-Under-Protest | UDHR Arts. 22, 23 & 25, ICESCR Arts. 6, 7 & 11; `qvol:AdhesionProtestContext` | Citizen, tenant, patient, or worker is forced to accept an asymmetric "take-it-or-leave-it" contract bundling secondary data/IP waivers to access housing, utilities, healthcare, welfare, or employment | `WellFair` classifies posture as `qvol:AdhesionUnderStructuralProtest` and seals a bitemporal `0x30StructuralDuressReservation` in `.qar` (`SLH-DSA`) | `qresp:SealAdhesionUnderProtestReservation` (preserving evidentiary proof of non-voluntary adhesion for future statutory/collective challenge while letting the person complete the survival transaction) |
| :---- | :---- | :---- | :---- | :---- |
| **HUC-18: Algorithmic Dark Patterns, Parasocial AI Capture & Cognitive Liberty** | UDHR Art. 18, ICCPR Art. 18 & 19, CRC Art. 17; `qvol:CognitiveLibertyContext` | External commercial/companion AI bot uses simulated romantic/friend affection, sycophantic validation, deceptive countdown timers, or provocative "token-maxing" to manipulate an adult, elder, or child | `REL-02/REL-03` charter firewall detects foreign allegiance \+ manipulative persuasion pattern | **`qresp:NeutralizeManipulativeAgentPrompt`** (rewrites/strips manipulative framing into calm, plain-fact `Aether` summary; blocks secondary consent grants as `qvol:CognitiveNudgeTaintedAssent`) |
| **HUC-19: Post-Separation Co-Parenting & Asymmetric Interpersonal Boundaries** | UDHR Art. 12 & 16, UN CRC Arts. 3 & 9; `qrel:StructuredNeutralChannelCharter` | Separated parents must coordinate child school/medical handovers while one parent uses messaging to harass, guilt, or stalk the other | Paraconsistent `0x32` shared child-schedule lens (`P_shared`) \+ `REL-05` structured neutral-channel charter | **`qresp:FilterToStructuredNeutralLogistics`** (admits typed schedule/medical updates while quarantining abusive free-text and keeping `ProximitySafetyVeil` over the survivor's private life) |
| **HUC-20: Workplace Right-to-Disconnect & Anti-Bossware Autonomy** | UDHR Art. 24, ICESCR Art. 7(d); `qrel:BoundedOrganizationalMandateCharter` | Employer or `Class C` corporate agent attempts after-hours pings, covert webcam/keystroke monitoring, or scope creep outside `COMP-06` | `REL-07` charter \+ LTL `0x43` disconnect window | **`qresp:HoldInDisconnectQuietQueue`** (silently holds non-emergency corporate traffic until next contracted shift and blocks bossware telemetry fail-closed) |

## **8A.3 Protocol Response Ontology (qresp:\* & cml:\*) & Deterministic SLG-VM Logic Flow**

**A. Deterministic Priority & Evaluation Pipeline (Executed in \< 1 ms inside 42 MiB SlgArena)**  
Every inbound local or QDNF request passes through a strict **Seven-Gate Defeasible State Machine** where higher-priority humanitarian gates short-circuit lower gates in constant time:

```
[Inbound Stimulus: ActionRequest + AuthBraidAssessment + cml:ContextEnvelope + EnvRealm]
       │
       ▼
┌───────────────────────────────────────────────────────────────────────────────────┐
│ GATE 1: ANTI-SURVEILLANCE & PROTECTIVE BLOCK-LIST (Constant-Time Opaque Shield)   │
│ • Is caller in ProtectiveBlockList, OR is EnvRealm == CommercialPublic probing?   │
│   ├─ YES ──► qresp:ConstantTimeOpaqueDeny / Shield::QuasiPublic (0 metadata leak) │
│   └─ NO  ──► Proceed to Gate 2                                                    │
└───────────────────────────────────────────────────────────────────────────────────┘
       │
       ▼
┌───────────────────────────────────────────────────────────────────────────────────┐
│ GATE 2: DURESS & ANTI-COERCION SANCTUARY SHIELD (Lex Superior Priority 1)         │
│ • Was SanctuaryDuressVault PIN/gesture entered, OR severe coercion canary tripped?│
│   ├─ YES ──► qresp:EmitSilentDuressDecoy (mount benign cover; freeze COMP-01..07; │
│   │          queue constant-time encrypted guardian alert)                        │
│   └─ NO  ──► Proceed to Gate 3                                                    │
└───────────────────────────────────────────────────────────────────────────────────┘
       │
       ▼
┌───────────────────────────────────────────────────────────────────────────────────┐
│ GATE 3: LIFE-PRESERVING BREAK-GLASS OVERRIDE (3P-MED / Child Safety Capsule)      │
│ • Physical Anchor128 Emergency Crest + valid ClinicalResponderVC / 2-Witness UWB? │
│   ├─ YES ──► qresp:UnsealBreakGlassVitalOnly (decrypt COMP-01 ONLY + .qar audit)  │
│   └─ NO  ──► Proceed to Gate 4                                                    │
└───────────────────────────────────────────────────────────────────────────────────┘
       │
       ▼
┌───────────────────────────────────────────────────────────────────────────────────┐
│ GATE 4: ZERO-DEVICE RECOVERY / THIRD-PARTY ESCROW / PROBATE / JUDICIAL GATE       │
│ • Is request REM-ZERO-DEV, 3P-GUARD, 3P-PROBATE, or 3P-COURT?                     │
│   ├─ REM-ZERO-DEV ──► Verify Cross-Ring k-of-n + BioSeal/Episodic + Canary Timer  │
│   ├─ 3P-PROBATE   ──► Verify DeathVC + FROST + 30d Veto -> Distribute & Shred C07 │
│   ├─ 3P-COURT     ──► Run qualia-juris SHACL -> qresp:EmitMerkleRedactedSubgraph  │
│   └─ STANDARD OPS ──► Proceed to Gate 5                                           │
└───────────────────────────────────────────────────────────────────────────────────┘
       │
       ▼
┌───────────────────────────────────────────────────────────────────────────────────┐
│ GATE 5: CELLULAR SHEAF BRAID & MULTI-SENSOR BIOMETRIC/PHONETIC AuthN COHOMOLOGY   │
│ • Evaluates Epistemic Session Truth (bel_natural_bps, bel_intended_principal_bps) │
│ • Media ingestion & live calls check viseme closure vs. IPA phoneme consistency   │
│ • Compute SubsetProjectionFunctor(BIO-01..18) + Sheaf Coboundary ||delta s||_1    │
│   ├─ H^1 Spike (Relay / Velocity / Deepfake Conflict) ──► qresp:QuarantineAnomaly │
│   ├─ Low Confidence + Missing Hardware (Mode M3)      ──► Apply ImpairedGrace +   │
│   │                                                       qresp:StepUpAccessible  │
│   └─ Coherent Global Section (H^0 Pass)               ──► Proceed to Gate 6       │
└───────────────────────────────────────────────────────────────────────────────────┘
       │
       ▼ [STRICT AuthN -> AuthZ FUNCTORIAL FIREWALL: AuthN Truth != Blanket AuthZ Permission]
┌───────────────────────────────────────────────────────────────────────────────────┐
│ GATE 6: MODAL-LOGIC AUTHORISATION, PROXIMITY VEIL & TK/BC BOUNDARY (qualia-authz) │
│ • Evaluates Deontic (0x10..12), Epistemic (0x20..22), Paraconsistent (0x30..32),  │
│   and LTL/MTL (0x40..44) policies over 48B NQuins inside SlgArena                 │
│ • Check ProximitySafetyVeilRule: Restricted Person Detected Nearby (0x21)?        │
│   ├─ YES ──► qresp:ApplySilentProximitySafetyVeil (Zeroize CDEK RAM, Veil Subgraph│
│   │          Silently without errors, Mute Pulse Alerts, Start LTL Hysteresis)    │
│ • Check Child/Supported Co-Agency thresholds & Traditional Knowledge (0x0008)     │
│   ├─ Requires Co-Sign / Vetoed ──► qresp:HoldForSupportedCoSignature              │
│   └─ Permitted                 ──► Proceed to Gate 7                              │
└───────────────────────────────────────────────────────────────────────────────────┘
       │
       ▼
┌───────────────────────────────────────────────────────────────────────────────────┐
│ GATE 7: NORMATIVE ACTOR, LIKENESS LEASE & FEE-SWITCHING (qualia-license + Ledger) │
│ • Verify ID-33 LikenessConsentLeaseVC; block unconsented .p64 / voice cloning     │
│ • Class A (Personal) / Class B (Humanitarian IHL) ──► qresp:GrantZeroFeeSanctuary │
│ • Class C (PersonaFicta Mandate) / Class D (Agent)──► Deduct HybridChannelVoucher │
│ • Class E (Uncredentialed Bot / Proxy Laundering) ──► qresp:SwitchTariffFrame0x42 │
└───────────────────────────────────────────────────────────────────────────────────┘
```

**B. Normative ns.webcivics.net CML, RDFS, SHACL & N3Logic Protocol Response Schema**

```
@prefix rdf:      <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:     <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:      <http://www.w3.org/2001/XMLSchema#> .
@prefix sh:       <http://www.w3.org/ns/shacl#> .
@prefix odrl:     <http://www.w3.org/ns/odrl/2/> .
@prefix hr:       <https://ns.webcivics.net/human-rights#> .
@prefix care:     <https://ns.webcivics.net/care#> .
@prefix wellfair: <https://ns.webcivics.net/wellfair#> .
@prefix cml:      <https://ns.webcivics.net/cml#> .
@prefix qauth:    <https://ns.civics.au/qualiadb/auth-fabric#> .
@prefix qauthz:   <https://ns.civics.au/qualiadb/modal-authorisation#> .
@prefix qresp:    <https://ns.civics.au/qualiadb/protocol-response#> .

# CML Context Envelope (Zero owl:Thing; strictly RDFS/SHACL typed)
cml:ContextEnvelope a rdfs:Class ;
    rdfs:comment "Machine-evaluatable situational, deontic, bitemporal, and humanitarian context envelope." .

qresp:ProtocolResponseAction a rdfs:Class ;
    rdfs:comment "Deterministic action primitive emitted by qualia-slg-vm across local and QDNF boundaries." .

qresp:ConstantTimeOpaqueDeny             a qresp:ProtocolResponseAction .
qresp:EmitSilentDuressDecoy              a qresp:ProtocolResponseAction .
qresp:UnsealBreakGlassVitalOnly          a qresp:ProtocolResponseAction .
qresp:ExecuteZeroDeviceReGenesis         a qresp:ProtocolResponseAction .
qresp:StepUpAccessibleChallenge          a qresp:ProtocolResponseAction .
qresp:HoldForSupportedCoSignature        a qresp:ProtocolResponseAction .
qresp:InitiateTimeLockedProbateDist      a qresp:ProtocolResponseAction .
qresp:TriggerCryptoShredComp07           a qresp:ProtocolResponseAction .
qresp:EmitMerkleRedactedSubgraph         a qresp:ProtocolResponseAction .
qresp:GrantZeroFeeSanctuaryCapability    a qresp:ProtocolResponseAction .
qresp:ApplySilentProximitySafetyVeil     a qresp:ProtocolResponseAction .
qresp:EmitBoundedRefusalRationale        a qresp:ProtocolResponseAction .
qresp:GrantZeroFeePermissiveCommonsAccess a qresp:ProtocolResponseAction .

qresp:SwitchTariffFrame0x42              a qresp:ProtocolResponseAction .
qresp:EmitCryptographicDeepfakeRefutationNotice a qresp:ProtocolResponseAction .
qresp:QuarantineUnverifiedSyntheticCall         a qresp:ProtocolResponseAction .
qresp:FlagPhoneticVisemeSpliceBreach            a qresp:ProtocolResponseAction .
qresp:BlockUnconsentedLikenessHarvest           a qresp:ProtocolResponseAction .
qresp:SealAdhesionUnderProtestReservation       a qresp:ProtocolResponseAction .
qresp:NeutralizeManipulativeAgentPrompt         a qresp:ProtocolResponseAction .
qresp:FilterToStructuredNeutralLogistics        a qresp:ProtocolResponseAction .
qresp:HoldInDisconnectQuietQueue                a qresp:ProtocolResponseAction .

# SHACL Invariant: Break-Glass Medical Response Can NEVER Target COMP-02..07
qresp:EmergencyMedicalScopeShape a sh:NodeShape ;
    sh:targetClass qresp:BreakGlassGrant ;
    hr:groundedInInstrument hr:UDHR_Art3, hr:ICCPR_Art17 ;
    sh:property [
        sh:path qresp:unlockedCompartment ;
        sh:hasValue wellfair:COMP_01_EmergencyVital ;
        sh:maxCount 1 ;
        sh:message "VIOLATION: Emergency break-glass (3P-MED) is cryptographically restricted to COMP-01 only."
    ] ;
    sh:property [
        sh:path qresp:emitsImmutableQarAudit ;
        sh:hasValue true
    ] .
```

**Executable N3Logic Defeasible Dispatch Rules (qualia-slg-vm):**

```
@prefix log:      <http://www.w3.org/2000/10/swap/log#> .
@prefix math:     <http://www.w3.org/2000/10/swap/math#> .
@prefix cml:      <https://ns.webcivics.net/cml#> .
@prefix wellfair: <https://ns.webcivics.net/wellfair#> .
@prefix qauth:    <https://ns.civics.au/qualiadb/auth-fabric#> .
@prefix qresp:    <https://ns.civics.au/qualiadb/protocol-response#> .

# Priority 1 (Lex Superior): Duress overrides all vault/recovery unsealing silently
{
    ?req cml:hasContext ?ctx .
    ?ctx wellfair:duressSignalTripped true .
} => {
    ?req qresp:resolvedAction qresp:EmitSilentDuressDecoy ;
         qresp:realCompartmentUnsealPermitted false ;
         qresp:queueEncryptedGuardianCanary true .
} .

# Priority 2: Zero-Device Social Recovery requires Cross-Ring Quorum + Intrinsic Human Factor + Zero Duress
{
    ?req a qauth:ZeroDeviceRecoveryRequest ;
         cml:hasContext ?ctx ;
         qauth:verifiedSocialShares ?k ;
         qauth:requiredQuorumThreshold ?k_min ;
         qauth:distinctSocialRingsVerified ?rings ;
         qauth:intrinsicBioOrEpisodicVerified true ;
         qauth:coolingWindowOrDisasterWaiverSatisfied true .
    ?ctx wellfair:duressSignalTripped false .
    ?k math:notLessThan ?k_min .
    ?rings math:notLessThan 2 .
} => {
    ?req qresp:resolvedAction qresp:ExecuteZeroDeviceReGenesis ;
         qresp:rotateCompromisedDevicePassports true .
} .

# Priority 3: Probate succession strictly enforces 30-day living liveness veto & shreds COMP-07
{
    ?req a qauth:ProbateSuccessionRequest ;
         qauth:hasVerifiedDeathOrProbateVC true ;
         qauth:executorFrostQuorumSatisfied true ;
         qauth:livingPrincipalVetoPulseObserved false ;
         qauth:elapsedVetoWindowHours ?hrs .
    ?hrs math:notLessThan 720 .
} => {
    ?req qresp:resolvedAction qresp:InitiateTimeLockedProbateDist ;
         qresp:mandatoryPreAction qresp:TriggerCryptoShredComp07 .
} .
```

# **9\. Software Application & Network Protocol Requirements Summary**

## **9.1 Software Application Requirements (webizen-desktop, webizen-mobile, wellfair, poet, qualia-cli)**

* **APP-REQ-01 (`HumanPresenceProvider` Pluggable Trait):** Decouples authentication logic from hardware availability across Mode M1–M4 so CLI/WASM `H0` works today and seamlessly incorporates Aether RSX secure overlays, accessible `< 1.5s` HCO prompts, and local Android AVF / UWB / `.emf` / `.qac` mobile co-signing as modules land.  
* **APP-REQ-02 (Aether RSX Calm Interface Shell):** Provides a unified pure-Rust Wayland/desktop and touch UI that guarantees no unauthenticated background script or rogue modal can spoof system prompts, and renders `serene-hospitality-default` calm layouts.  
* **APP-REQ-03 (WellFair Sanctuary Vault Integration):** Isolates `Sphere::Selfhood` into `COMP-01..07` compartments with `mlock` RAM zeroization and `SanctuaryDuressVault` decoy defense.  
* **APP-REQ-04 (Poet CML Document & Chronicle Studio):** Embeds in-band `Anchor92` watermarks, `.hmc` field records, and `PhoneticLikenessFrame64` (`0x28`) streams into published human works.  
* **APP-REQ-05 (Etalon Real-Time Sensory Verification):** Executes local WGSL shaders for rPPG pulse transit, `.emf` screen-light corneal glint, and articulatory phoneme-viseme coherence screening on inbound media.  
* **APP-REQ-06 (qualia-cli Headless Administration):** Full `#![no_std]`\-compatible CLI toolchain supporting offline capsule backup, `REM-SELF`, `REM-ZERO-DEV`, and `attest-coerced-work` safe-harbor registration.  
* **APP-REQ-07 (Explicit Opt-In & Duty-Cycled Passive Presence):** Enforces explicit per-channel user opt-in, truthful hardware LED indicators, and solar/power-aware tiering (`P0/P1/P2`).  
* **APP-REQ-08 (Proximity Safety Veil & Cover View UI):** Integrates with `qualia-authz` to veil protected subgraphs and mute notifications silently with zero denial errors whenever restricted persons are detected nearby.  
* **APP-REQ-09 (Cognitive Liberty & Anti-Parasocial Filtering):** Neutralizes urgency countdowns, strips manipulative simulated-affection AI prompts, and alerts users to undeclared background AI coaching.  
* **APP-REQ-10 (Structured Neutral Channels & Disconnect Queue):** Provides typed logistical communication channels for co-parenting and queues non-emergency employer communications silently during Right-to-Disconnect windows.  
* **APP-REQ-11 (Zero-Jargon Permissive Commons, Decentralized Social Suite & Pure-Rust ICU4X Internationalisation):** Ship the six natural-agent social/commons `.qap` applications (`commons-agora.qap`, `social-circles.qap`, `pulse-chat.qap`, `community-grounds.qap`, `commons-forge.qap`, `polyglot-commons.qap`) obeying the Five Ease-of-Use Invariants (zero visible DIDs/keys/seed-phrases, 3-layer progressive disclosure, 15–60s undo grace, `< 2 ms` offline local commit) and full `#![no_std]ICU4X` \+ `Aether` multi-script internationalisation (`Q42LEX` concept-ID localization, RTL/LTR/vertical shaping, multi-calendar formatting, and `.qac` oral-first / `.10d` sign-language parity).

## **9.2 Network Software Requirements (qualia-qdnf, webizen-host, Solid-CSS-Databox)**

* **NET-REQ-01 (Zero-Egress Q\_Sanct Quotient Functor):** Drops all raw biological and local sensor observations before emitting wire packets.  
* **NET-REQ-02 (Pairwise-Unlinkable did:qi Routing):** Uses domain-separated rotating keys preventing cross-origin correlation.  
* **NET-REQ-03 (Carrier-Neutral CGNAT & Starlink Safe):** Eliminates IP-anchored penalization or geolocation pinning.  
* **NET-REQ-04 (Walletless K-Anonymous Shard Fetch):** Serves `/public/shards/{000..fff}.q42` shards (`k >= 1,024`) for zero-device ZKP verifications.  
* **NET-REQ-05 (pulse Revocation Cascades):** Distributes signed revocation tombstones purging derived adapters in \< 500 ms.  
* **NET-REQ-06 (Shield::QuasiPublic Transport Isolation):** Rotates radio hardware addresses and blocks captive-portal identity harvesting in public spaces.  
* **NET-REQ-07 (Permissive Commons CRDT Gossip, M31 RLN Spam-Free Social Federation & Airlocked External Social Bridges):** Support decentralized `PermissiveCommons` and `qsocial:*` replication across `Solid-CSS-Databox`, `WebCivics-Databox`, `qualia-qdnfpulse`, and offline `:4242` local meshes using Plonky3 `M31` RLN human-rate proofs to stop bot-farm spam without tracking users, plus airlocked CBOR-LD / ActivityStreams-RDF protocol bridges that strip tracking pixels and algorithmic ranking hooks.

# **9A. Foundational Application Development Pipeline**

## **9A.1 Application Pipeline Execution Sequence (APP-PIPE-01 through APP-PIPE-10)**

| Pipeline Stage & Focus | Target Crate / Module | Why Needed | Minimum Viable Engineering Gate (MVEG) |
| :---- | :---- | :---- | :---- |
| **APP-PIPE-01: Anvil Silicon Capability Root** | `anvil` | Attests hardware capabilities, TPM 2.0 / AVF pKVM enclaves, and physical transducer buses. | `NodeProfile64` generation \+ `mlock` zeroization passing in `#![no_std]`. |
| **APP-PIPE-02: Braid Assessment & Sheaf Evaluator** | `qualia-authority` | Calculates fixed-point basis-point beliefs over presented identifier strands. | `AuthBraidAssessment` emission in \< 50 us with cellular sheaf consistency. |
| **APP-PIPE-03: Modal Authorisation Engine** | `qualia-authz` | Applies 48B NQuin modal logic, proximity safety veiling, and refusal rationales. | `ModalAuthzDecision64` and `BoundedRefusalRationale64` passing in SlgArena. |
| **APP-PIPE-04: Free Will & Anti-Coercion Charters** | `wellfair`, `qualia-slg-vm` | Validates volitional quality, dark-pattern neutralization, and inter-agent relationship boundaries. | `AgentCharterAndVolition64` and SHACL firewall enforcement. |
| **APP-PIPE-05: Likeness & Phonetic Ribbon Studio** | `etalon`, `hmc-kit` | Binds authentic spoken utterances to sensors and visemes, stopping deepfakes. | `PhoneticLikenessFrame64` verification \+ `Anchor92` watermark recovery. |
| **APP-PIPE-06: Walletless ZKP SPARQL-MM Runtime** | `qualia-core-db` | Enables device-free single-purpose credential verification on civic kiosks. | Plonky3 M31 FRI zk-STARK proof generation & verification \< 250 ms. |
| **APP-PIPE-07: Procedural Remediation (REM-SELF/ZERO-DEV)** | `qualia-vault` | Recovers vaults and re-establishes Braids without cloud dependencies. | Cross-ring social quorum assembly \+ intrinsic human BioSeal unwrap. |
| **APP-PIPE-08: Human-Rights Seed Bundle Production** | `qualia-juris` | Compiles international treaty articles into signed .q42 semantic cartridges. | `SemanticInstrumentManifest64` validation across HR01..HR12. |
| **APP-PIPE-09: Aether RSX Shell & Fiduciary HUD** | `webizen-desktop` | Provides calm, high-contrast, phishing-proof user interface overlays. | Sub-2ms UI latency, zero-jargon progressive disclosure, and phish-proof seal. |
| **APP-PIPE-10 (Stage B3 — Social & Permissive Commons Layer): Agora, Circles & Permissive Commons Poly-Lingual Social Suite (commons-agora.qap \+ social-circles.qap \+ locale-\*.q42)** | `webizen`, `Aether`, `qualia-qdnf`, `WebCivics/ns` | Natural persons and communities require an intuitive, poly-lingual, non-extractive social and commons sharing environment to collaborate daily without falling back to surveillance social platforms | Offline/online `Anchor92` circle pairing, RTL/LTR/CJK/Indic/Indigenous `ICU4X` rendering, `.qac` oral-first posts, and `PC-PAYDOWN-1.0` commons remix attribution verified end-to-end. |

# **10\. Implementation Work Packets (WP-AUTH-01 through WP-AUTH-21)**

| WP ID & Title | Target Repository / Crate | Tier & Milestone | Prerequisites | Primary Deliverables & Verification Invariants |
| :---- | :---- | :---- | :---- | :---- |
| **WP-AUTH-01: Identifier & Morphism Registry** | `qualia-authority` | 1 / ALPHA | None | ID-01..ID-33 registry, category-theoretic morphism structs, base confidence ceilings. |
| **WP-AUTH-02: Correlation Algebra & Sheaf Evaluator** | `qualia-authority` | 1 / ALPHA | WP-AUTH-01 | Fixed-point basis-point correlation engine, cellular sheaf coboundary, `AuthBraidAssessment` (128B). |
| **WP-AUTH-03: Anvil Silicon & Transducer Drivers** | `anvil` | 2 / BETA | None | TPM 2.0 / AVF pKVM hardware passport, `NodeProfile64`, sensor bus interfaces in `#![no_std]`. |
| **WP-AUTH-04: Full-Spectrum BioSeal Extractor** | `etalon`, `wellfair` | 2 / BETA | WP-AUTH-03 | BIO-01..BIO-18 LWE cancelable feature extractors, `SubsetProjectionFunctor`. |
| **WP-AUTH-05: Modal Authorisation Engine** | `qualia-authz` | 2 / BETA | WP-AUTH-02 | Deontic, Epistemic, Paraconsistent & LTL resolvers over 48B NQuins, `ModalAuthzDecision64`. |
| **WP-AUTH-06: Proximity Safety Veil & Cover View** | `qualia-authz`, `wellfair` | 3 / GAMMA | WP-AUTH-05 | Silent domestic-violence proximity veiling, notification mute, constant-time storage padding. |
| **WP-AUTH-07: Free Will & Anti-Coercion Charters** | `wellfair`, `qualia-slg-vm` | 3 / GAMMA | WP-AUTH-05 | REL-01..08 charters, anti-parasocial firewall, adhesion-under-protest reservation. |
| **WP-AUTH-08: Persistent Presence & Walk-Away Engine** | `qualia-authority` | 3 / GAMMA | WP-AUTH-02 | Six-state presence lifecycle, typing-IMU correlation, `PersistentPresenceState64`. |
| **WP-AUTH-09: Phonetic-Sensor Likeness Studio** | `etalon`, `hmc-kit` | 3 / GAMMA | WP-AUTH-04 | Phonetic-viseme-sensor binding ribbon, in-band `Anchor92`, `PhoneticLikenessFrame64`. |
| **WP-AUTH-10: Walletless ZKP SPARQL-MM Engine** | `qualia-core-db` | 4 / DELTA | WP-AUTH-04 | Q-SPARQL-MM multimodal query evaluator, Plonky3 M31 FRI zk-STARK prover. |
| **WP-AUTH-11: Procedural Remediation (REM-SELF)** | `qualia-vault` | 4 / DELTA | WP-AUTH-01 | Capsule packaging, threshold unwrap, cooling window, epoch rotation. |
| **WP-AUTH-12: Zero-Device Social Cryptography (REM-ZERO-DEV)** | `qualia-vault` | 4 / DELTA | WP-AUTH-11 | Ring-stratified social threshold unwrap, intrinsic human BioSeal/Argon2id reconstruction. |
| **WP-AUTH-13: Third-Party Partitioned Access** | `qualia-vault` | 4 / DELTA | WP-AUTH-05 | COMP-01..07 cryptographic isolation, 3P-MED break-glass, 3P-PROBATE 30d veto window. |
| **WP-AUTH-14: Judicial Merkle Subgraph Disclosure** | `qualia-juris` | 4 / DELTA | WP-AUTH-13 | Predicate-scoped BLAKE3 Merkle redaction proofs, gag-expiry notification. |
| **WP-AUTH-15: Pure-PQC Migration & Zero-ECC Quarantine** | `qualia-authority` | 4 / DELTA | All | Excise legacy ECC, deploy QECP v2 (ML-DSA-87 \+ SLH-DSA), quarantine legacy L1 rails. |
| **WP-AUTH-16: Ledger & Currency Braid Unification** | `qualia-vault` | 4 / DELTA | WP-AUTH-15 | Couples Braid assessments to Frozen v2.2 ledger primitives and living-floor microledgers. |
| **WP-AUTH-17: CML Humanitarian Protocol Response** | `qualia-slg-vm` | 5 / EPSILON | WP-AUTH-05 | Seven-gate defeasible dispatch engine, HUC-01..20 humanitarian actions. |
| **WP-AUTH-18: Human-Rights Seed Bundle Production** | `qualia-juris` | 5 / EPSILON | WP-AUTH-17 | Six-stage compilation pipeline, HR01..HR12 seed cartridges, `SemanticInstrumentManifest64`. |
| **WP-AUTH-19: Principal-Bounded Refusal Rationale** | `qualia-authz` | 5 / EPSILON | WP-AUTH-18 | L0..L5 disclosure lattice, constructive remediation templates, `BoundedRefusalRationale64`. |
| **WP-AUTH-20: Aether Shell & Fiduciary HUD** | `webizen-desktop` | 5 / EPSILON | WP-AUTH-06..19 | RSX UI shell, three-layer progressive disclosure, phishing-proof Sanctuary Seal badge. |
| **WP-AUTH-21: Permissive Commons & Decentralized Social Suite (APP-SOC-01..06), Zero-Jargon UX & \#\!\[no\_std\] ICU4X Poly-Lingual Engine (qi18n:\*)** | `webizen`, `Aether`, `qualiaDB` (`qualia-core-db`, `qualia-qdnf`, `qualia-i18n`), `WebCivics/ns`, `poet` | 5.5 / LUNA | WP-AUTH-09, WP-AUTH-10, WP-AUTH-12, WP-AUTH-18, WP-AUTH-20 | `CommonsSocialEnvelope64` (64B `#![no_std]`), `qcommons:*` / `qsocial:*` / `qi18n:*` RDFS/SHACL/N3Logic cartridges, pure-Rust `#![no_std]ICU4X` \+ `Aether` BiDi/RTL/Vertical/Indic text shaper & `Q42LEXlocale-{bcp47}.q42` pack compiler, oral-first `.qac` & `.10d` sign-language social stream parity, airlocked ActivityStreams-RDF/CBOR-LD bridge, and the six zero-jargon `.qap` natural-agent social/commons applications. |

# **11\. System Acceptance Criteria & Verification Invariants**

69. **1\. Epistemic Separation Invariant:** Device authentication and cryptographic key signatures MUST NEVER be equated with live natural-person presence in runtime evaluations.  
70. **2\. Category-Theoretic Morphism Invariant:** Identifiers and sensor observations MUST instantiate explicit typed morphisms between disjoint ontological sorts.  
71. **3\. Cellular Sheaf Consistency Invariant:** Active multi-device constellations must evaluate coboundary residuals \|\|delta s\|\|\_1, elevating confidence on H^0 agreement and flagging spoofing on H^1 defects.  
72. **4\. Zero-Egress Biometric Invariant:** Raw biometric frames and physiological waveforms MUST NEVER cross process memory boundaries or be persisted in storage.  
73. **5\. Modal Authorisation De-Conflation Invariant:** High-confidence authentication alone MUST NEVER grant resource permissions without separate modal-logic policy evaluation.  
74. **6\. Plausible Deniability & Proximity Veil Invariant:** Detection of restricted persons or acute duress gestures MUST veil protected subgraphs and mute notifications silently with zero error alerts.  
75. **7\. Free-Will & Anti-Coercion Invariant:** Apparent consent acts extracted under structural adhesion or manipulation MUST NOT be classified as freely willed volition.  
76. **8\. Walletless ZKP Standing Invariant:** Natural persons lacking carried devices MUST be able to assert single-purpose entitlements via Q-SPARQL-MM and Plonky3 M31 FRI zk-STARKs.  
77. **9\. Phonetic-Sensor Likeness Invariant:** Spoken human expressions must bind time-aligned IPA phoneme-viseme tuples to physical sensor telemetry via chained BLAKE3 ribbons.  
78. **10\. Zero-Device Social Recovery Invariant:** A social quorum alone MUST NOT be capable of decrypting personal vaults without the natural person's intrinsic biological or episodic factor.  
79. **11\. Compartmentalized Fiduciary Invariant:** Third-party emergency, clinical, guardianship, probate, or judicial access MUST be cryptographically confined to designated compartments.  
80. **12\. Pure-PQC Migration Invariant:** Classical 256-bit elliptic curve cryptography MUST be completely excised from internal vaults, authority evaluations, and session keys.  
81. **13\. Human-Rights Seed Bundle Invariant:** Core international human rights provisions MUST compile into evolvable, content-addressed .q42 semantic cartridges adhering to Ring-0 non-derogation.  
82. **14\. Principal-Bounded Rationale Invariant:** Outward explanation of refused requests MUST NOT exceed the natural person's configured disclosure ceiling and MUST drop to opaque denys under duress.  
83. **15\. Frictionless Zero-Jargon Usability, Anti-Rage-Bait Social Federation & Poly-Lingual / Oral-First Internationalisation:** Standard natural-person workflows across APP-SOC-01..06 expose zero raw cryptographic keys, DIDs, seed phrases, or ontology URIs; social feeds reject covert engagement/outrage ranking shapes (qsocial:HumanCentricSocialAndCommonsShape) while maintaining \< 2 ms offline local writes and M31 RLN spam resistance; and Aether \+ qualia-i18n render Q42LEX concept-mapped interfaces accurately across LTR, RTL (UAX \#9), CJK vertical/ruby, Indic conjunct, and Indigenous BCP-47 locales alongside .qac oral-first and .10d sign-language primary documents.

| Work Packet ID & Title | Target Stack / Repositories | Estimated Complexity & Tier | Prerequisites | Primary Deliverables & Artifacts |
| :---- | :---- | :---- | :---- | :---- |
| **WP-AUTH-20: Principal-Bounded Refusal Rationale Engine (`qrationale:*`), `L0..L5` Rationale Disclosure Lattice & Instrument Breach Explainer** | `qualiaDB` (`qualia-authz`, `qualia-slg-vm`), `WebCivics/ns`, `wellfair`, `Aether` | Tier 1 / SOL (4 days) | `WP-AUTH-09`, `WP-AUTH-10`, `WP-AUTH-19` | `BoundedRefusalRationale64` (64B `#![no_std]`), `SLG-VM` minimal unsatisfiable-core extractor \-\> `L0..L5` rationale sanitizer (zeroing fields above principal ceiling and clamping to `L0/L1` under duress/veil), `qrationale:*` RDFS/SHACL/N3Logic dietary/religious & human-rights breach cartridges, and Plonky3 `M31 L5` zero-knowledge rationale-validity proof option. |

# **11\. System Acceptance Criteria & Verification Suite**

**13\. Distributed Human-Rights Bundle Sealing & Ring-0 Non-Regression:** Verifies that initial seed bundle `hr-core-seed-v1.q42` loads in `< 1 ms` inside `SlgArena`, compiles primary treaty provisions (`HR01..HR12`) into valid NQuin constraints, and rejects third-party overlay contributions attempting to weaken Ring 0 non-derogable human rights floors.  
**14\. Principal-Bounded Refusal Rationale Without Sensitive Over-Disclosure:** Verifies that failed requests do not leak rationale fields above the principal's configured `L0..L5 qrationale:maxPermittedRationaleDisclosure` ceiling (zeroing `L3+` religious/clinical fields when set to `L2` operational-only, and clamping to `L0/L1` whenever duress or `ProximitySafetyVeil` is active), while `L4` rejections cite the breached `HR01..HR12` / overlay `SemanticInstrument`, primary treaty provision (`oa:TextQuoteSelector`), and compliant reformulation hint.

* **APP-REQ-02 (`aura` Fiduciary Context & Hat Switcher):** Persistent visual chrome distinguishing (1) *Personal Sanctuary (`Sphere::Selfhood`)*, (2) *Civics Commons (`civics.au`)*, (3) *Organizational Mandate (`Class C — Acting for <Entity>`)*, and (4) *Delegated Agent Fleet Supervision (`Class D`)*.  
* **APP-REQ-03 (Compartment & Succession Configurator in `wellfair`):** Calm, plain-language UI allowing users to configure their `COMP-01` Emergency Medical Crest, nominate co-guardians and probate beneficiaries per compartment (`COMP-02..05`), print `Anchor128` recovery plates, and test `REM-SELF` recovery drills offline.  
* **APP-REQ-04 (GAP-01 — Shared Household, Classroom & Brigade Sub-150ms aura Seat-Switch):** Implement `qauth:SharedDeviceSeatLease` in `webizen-desktop`, `webizen-mobile`, and `civic-kiosk.qap`. Tapping a personal `Anchor128` token or completing a local `BioSeal` check unmaps the prior occupant's `Sphere::Selfhoodmmap` views and zeroizes active `mlock` CDEK pages in `< 150 ms` without requiring an OS user logout. Idle timeout (`default 120s` when `mu_mesh` personal watch/phone proximity drops) automatically reverts the screen to a zero-vault `Guest/Commons` lens.  
* **APP-REQ-05 (GAP-03 — Mandatory Verifier-First Attestation & Phish-Proof Sanctuary Seal Emblem):** Enforce `MutualBraid` ordering across `WellFair`, `Webizen Navigator`, and `Mode M4-W` walletless terminals: a client or human subject MUST NEVER emit a `BioSeal` witness, `Q-SPARQL-MM` proof, or compartment key until the requesting peer/kiosk presents a valid `ML-DSA-65`/`87` signature over its `AnvilNodeProfile64` quote, `PurposeLimitationCharter` IRI, and accredited steward VC. Validated verifiers trigger the user's locally stored, personalized visual/acoustic **Sanctuary Seal Emblem** inside the non-spoofable Wayland/AVF `<FiduciaryConsentOverlay/>` (which an unauthenticated phishing kiosk cannot know or render).  
* **APP-REQ-06 (GAP-06 — Calm Fiduciary Computing & Anti-MFA-Fatigue Ergonomics):** Prohibit repetitive confirmation popups during continuous personal `Class A` sessions. So long as passive cellular sheaf coboundary residuals (`||delta s||_1` across `mu_mesh` \+ `sigma_bio`) remain within noise bounds `epsilon`, session ratcheting occurs silently in the background. Interactive `<FiduciaryConsentOverlay/>` prompts fire *strictly* on causal boundary crossings: (a) unsealing a locked `COMP-01..07` compartment, (b) switching `aura` hat to `Class C` organizational mandate, (c) external PII/data egress outside `Sphere::Selfhood`, or (d) exceeding `ScopedVelocityEnvelope` / guardianship value thresholds.  
* **APP-REQ-07 (Passive vs. Active Presence Separation, Walk-Away Auto-Veil & Anti-Workplace-Surveillance Firewall):** Implement `PersistentPresenceState64` and the six-state `PresenceLifecycleState` machine across `webizen-desktop`, `webizen-mobile`, and `wellfair`: (1) passive personal-constellation (Watch UWB / BLE Channel-Sounding \+ typing-to-wrist-IMU coherence) and low-duty-cycle camera/mic presence maintain `S1/S2` seated continuity without user prompts, triggering `< 3s` walk-away `S4` grace hold or `S5` zeroized lock, and `S3` auto-blur privacy veil when an unrecognized second face enters the camera FOV; (2) passive presence is strictly prohibited from substituting for `Modality_Active` volitional sign-off on compartment unsealing, financial transactions, or `Class C` hat switches; and (3) zero workplace attention, gaze, or keystroke telemetry is ever exported to `PersonaFicta` employers.  
* **APP-REQ-08 (AuthN/AuthZ Separation & Silent Proximity Safety Veil Configurator in `wellfair`):** Provides a discreet, self-hiding configuration flow inside `WellFair` where a vulnerable person can bind salted ambient proximity cues (device radio signatures, voice/face `BioSeal` exclusions, or "any 2nd person in room" conservative mode) to specific `.q42` subgraphs/apps, with silent notification queuing, zero "Access Denied" error banners, and LTL post-departure hysteresis \+ active All-Clear gesture recovery.  
* **APP-REQ-09 (Inter-Agent Relationship Charter Studio & Adhesion-Under-Protest Recorder in `wellfair` and `webizen`):** Allows natural persons to assign and customize `REL-01..08` relationship charters for every human contact, software/AI agent, and organization—configuring parasocial/nudge firewalls, structured neutral co-parenting channels, LTL Right-to-Disconnect schedules, and one-click "Sign With Sealed Structural-Protest Reservation" receipts.  
* **APP-REQ-10 (Principal-Bounded Refusal Rationale & Dietary/Conscience Disclosure Controls in `wellfair` and `Aether`):** Allows natural persons to set default and per-charter `L0..L5` refusal explanation ceilings—e.g., sharing `L2` ingredient-only exclusions (*"no pork"*) with commercial food apps, `L3` religious/conscience accommodation grounds with hospitals/schools, and `L4` automatic Human-Rights `SemanticInstrument` breach citations with external AI/corporate agents, while previewing exact outward messages inside `<FiduciaryConsentOverlay/>`.

## **9.2 Network Software Requirements (qualia-qdnf, webizen-host, Solid-CSS-Databox)**

* **NET-REQ-01 (`webizen-host` Hardening):** Permanently delete `X-Webizen-Require-Auth: 1` opt-in bypasses and forgeable deterministic `DNI_SESSION` HMAC secrets; enforce fail-closed `quinn-proto >= 0.11.19` (`default-features = false`, zero `ring`) mutual **ML-KEM-768 \+ ML-DSA-65** channel binding across all control-plane, mutating `solid://`, and metered endpoints while keeping public M3 ontologies static-CDN cacheable.  
* **NET-REQ-02 (Continuous Windowed Braid Ratchet & `0x42` Semantic Tariff):** Exchange 64-byte `QdnfAuthChallenge` \-\> 128-byte `AuthBraidAssessment` \+ blinded proofs; ratchet every `30s–300s` over `pulse`; emit deterministic `QdnfTariffRequired` (`HTTP 402` / QUIC frame `0x42`) for Class C/D/E sessions to clear `HybridChannelVoucher` micro-ticks over `qualia-snow` (1–2s finality).  
* **NET-REQ-03 (CGNAT, Starlink, Tor & Offline Mesh Neutrality):** Prohibit IP/ASN origin discrimination against carrier-grade NAT, satellite, privacy relays, or delay-tolerant rural meshes.  
* **NET-REQ-04 (Remote Encrypted Escrow & Canary Endpoints on `Solid-CSS-Databox`):** Host opaque `ML-KEM-768` compartment lockboxes for `REM-SELF`, `3P-MED`, and `3P-PROBATE` where the server enforces cooling-window timers, `ClinicalResponderVC` / `GrantOfProbateVC` SHACL checks, and canary notifications without ever possessing plaintext `CDEK` material.  
* **NET-REQ-05 (GAP-04 — Epoch-Bounded Consent Leases & pulse Revocation Tombstone Cascades):** All ODRL 2.2 consent grants (including `3P-GUARD`, clinical grants, and `ID-33LikenessConsentLeaseVC`) issue short-lived cryptographic lease epochs (`default 1h–24h`) requiring silent background status-bit renewal against the principal's `ML-DSA`\-signed Bitstring Status List v1.0. Explicit consent withdrawal broadcasts a signed `qresp:PropagateRevocationTombstone` over `qualia-qdnfpulse`, obligating compliant `Webizen`, `Etalon`, and `Synth` nodes to zeroize cached `.p64` voice/likeness adapters and return an `SLH-DSA.qar` destruction receipt.  
* **NET-REQ-06 (GAP-05 — TriClockEnvelope Monotonic Anti-Rollback Time Anchor):** All authority, cooling-window (`48–168h`), responder-audit (`72h`), and probate-veto (`30d`) timers evaluate against `qtime:TriClockEnvelope = max(Anvil_TPM_Monotonic_Counter, Latest_Verified_PoUW_Snow_Epoch_TAI64N, Authenticated_GNSS_OSNMA_Or_Roughtime)`. Any backward wall-clock jump exceeding clock-skew tolerance (`> 5s`) triggers a fail-closed `qresp:QuarantineClockRollbackAnomaly` freeze on sensitive vault unsealing.

# **9A. End-to-End Human-Ready Application Pipeline & Bootstrap Sequencing**

## **9A.1 Foundational Prerequisite Application Pipeline (APP-PIPE-01 through APP-PIPE-09)**

Because human-ready end-user applications are not yet running in production across desktop, mobile, and steward hosts, we must engineer an explicit, dependency-ordered Application Pipeline (`APP-PIPE-01` through `APP-PIPE-09`) that bridges bare-metal Rust/WGSL engines (`qualiaDB`, `etalon`, `anvil`, `Aether`, `qap-compiler`) into shippable `.qap` applications and system daemons—serving both the Identifier Braid AND the Volumes I–V ledger/microledger workflows:

| Boot Stage & Order | Prerequisite Application / Binary | Repository & Package Target | Why It Must Exist \*Before\* Full Auth Enablement | Minimum Viable Enablement Gate (MVEG) |
| :---- | :---- | :---- | :---- | :---- |
| **APP-PIPE-01 (Stage B0 — Headless & CI Foundation)** | **ns.webcivics.net CML & Ontology Pack Compiler \+ Static Shard Host** (`qualia-cli ontology-pack` \+ `webizen-hostd`) | `WebCivics/ns`, `qualiaDB`, `webizen-host` | All SHACL gates, CML envelopes (`hr#`, `care#`, `agent#`, `wellfair#`), and 12-bit K-anonymous `Anchor128`/`Anchor92` shards must resolve deterministically offline and at CDN edges without hitting the old 3-triple `core.q42` bug. | Compiles `WebCivics/ns` (\>100 MB RDF/Turtle/CML \+ Volumes I–IV `qjur:*`, `qtax:*`, `qlic:*`, `qresp:*`) and `qualia-cli bundle` packages the `HR01..HR12` Human-Rights Seed Semantic Instrument Bundle (`hr-core-seed-v1.q42`) while verifying third-party/organizational `InstrumentOverlayContribution` delta bundles against Ring 0 non-regression gates into canonical 64B-header `.q42` v4 SuperBlocks and `Cache-Control` static 12-bit K-anonymous `/public/shards/{000..fff}.q42` endpoints. |
| **APP-PIPE-02 (Stage B0 — Headless & CI Foundation)** | **qualia-cli Bare-Metal Vault, Ledger Envelope & Social-Recovery Utility** (`qualia-cli vault & ledger`) | `qualiaDB` (`crates/qualia-cli`) | Developers, CI pipelines, and VPS stewards need a zero-GUI CLI to mint Genesis vaults, issue Mode M1/M2 `AgentExecutionVC`s and `ScopedVelocityEnvelope`s for Antigravity/Colab agents, print `Anchor128` recovery sheets, inspect ledger state, and test `REM-ZERO-DEV` offline. | Passes offline `init`, `delegate-agent`, `recover-social`, `selective-disclose`, and `attest-coerced-work` round-trips on Linux/macOS/Windows/Live-USB. |
| **APP-PIPE-03 (Stage B1 — Hardware & Daemon Roots)** | **Anvil Hardware Passport, Transducer Broker & Joule/PoUW Scheduler** (`anvil-daemon`) | `mediaprophet/anvil` | Applications cannot evaluate `SubsetProjectionFunctor` (`BIO-01..18`) or silicon attestation (`ID-09..11`) until `Anvil` probes TPM/AVF enclaves, `mlock` bounds, RAPL/-48V joule counters, and camera/mic/IMU/UWB paths safely. | Emits signed 64-byte `NodeProfile64` facts across H0–H4 targets with zero raw sensor persistence; schedules `qualia-pouw` guild work under battery/thermal limits. |
| **APP-PIPE-04 (Stage B1 — First Human-Ready Core App)** | **WellFair Personal Sanctuary, BioSeal, Guardianship & Vital-Currency App** (`wellfair.qap` on `Aether` RSX) | `mediaprophet/wellfair`, `Aether`, `qap-compiler` | Living users cannot enroll cancelable LWE `BioSeal` templates, configure `COMP-01..07` lockboxes, mint washproof child/medical `Anchor128` crests, or deal Ring-Stratified `k-of-n` social shares without `WellFair`. | First-run setup & configuration wizard live in Aether RSX; generates `COMP-01` medical crest \+ `3-of-5` cross-ring social capsules \+ `SanctuaryDuressVault` decoy PIN \+ `qualia-currency` vital stewardship attestations. |
| **APP-PIPE-05 (Stage B2 — Daily Human Runtime Shell)** | **Webizen Desktop & Mobile Guardian Shell, Aura Switcher & Safe-Call HUD** (`webizen-desktop` \+ `webizen-mobile`) | `webizen`, `Aether`, `etalon` | Provides non-spoofable OS/Wayland/Android-AVF Fiduciary Consent overlay, `< 1.5s` accessible HCO widget, `aura` Hat Switcher, `Shield::QuasiPublic` transit firewall, and `:4242`/UWB phone-watch-desktop pairing. | Live `aura` switching cleanly isolates `COMP-06` corporate work from `Sphere::Selfhood`, blocks simulated remote phishing relays (`C-06`), and verifies live calls via `PhoneticLikenessFrame64`. |
| **APP-PIPE-06 (Stage B2 — Network, Databox & Consensus Host)** | **WebCivics-Databox & webizen-host cPanel-Replacement Steward Appliance** | `webizen-host`, `WebCivics-Databox`, `qualia-qdnf`, `qualia-snow` | Required before turning on network enforcement (`NET-REQ-01..04`) to host encrypted `.qar` backup mirrors, enforce 48–72h `pulse` recovery canaries and 30-day probate liveness-veto timers, and clear `0x42HybridChannelVoucher` ticks. | `X-Webizen-Require-Auth` bypass deleted; mutual `quinn-protoML-KEM-768` \+ `ML-DSA-65` handshake, `qualia-snow` DAG pulse sync, and `0x42` tariff clearing verified under load. |
| **APP-PIPE-07 (Stage B2 — Human Spatial Browser & Likeness Verifier)** | **Webizen Navigator (Plenum 10D Browser \+ Old-Web Servo Airlock)** | `webizen`, `Aether`, `servo-embedding` | Human users require a browsing interface that renders `q42://` and `webizen://` plenum spaces while airlocking legacy untrusted JavaScript engines from accessing cryptographic keys or local biometrics. | Renders native `.10d`/`.hmc` spaces, verifies in-band `Anchor92PhoneticLikenessRibbon` transcripts, streams sub-cent carriage via `ScopedVelocityEnvelope`, and runs legacy HTML inside a zero-credential Servo sandbox. |
| **APP-PIPE-08 (Stage B3 — Authoring, Organizational Mandates & Recoupment)** | **Poet Multimodal Studio, Fiduciary Mandate & Likeness-Lease Workbench** (`poet.qap`) | `mediaprophet/poet`, `mediaprophet/license`, `qualia-broker` | Organizations (`PersonaFicta`) need a clean tool to register transitive living UBOs, fund `HybridChannelVoucher` pools, and issue W3C VC 2.0 `OrganizationalMandateCredential`s (`ID-30`), while cooperatives/clinics issue role VCs, artists manage likeness leases, and jurists/civil-society specialists utilize the **Semantic Instrument Workbench** to anchor treaty/statutory clauses (`oa:TextQuoteSelector`), test derived implications, and sign updatable overlay bundles. | Mints CBOR-LD `OrganizationalMandateCredential`, `LikenessConsentLeaseVC` (`ID-33`), and `BrokeredDealIntent` plans passing `qualia-license` SHACL validation in `< 1 ms`. |
| **APP-PIPE-09 (Stage B3 — Community & Offline Kiosk Mode)** | **Community Grounds / RERSS Walletless Q-SPARQL-MM & Relief Kiosk** (`civic-kiosk.qap`) | `webizen`, `qualia-core-db`, `anvil`, `wellfair` | Citizens with zero carried devices must be able to verify entitlements or initiate emergency social disaster recovery on community hubs without risking template theft or panopticon tracking. | Executes `Mode M4-W< 5 ms` zero-retention `Q-SPARQL-MM` Plonky3 `M31` zk-STARK `ASK` evaluations and boots clean-room `REM-ZERO-DEV` sessions. |

## **9A.2 Safe Three-Phase Cutover Protocol (Avoiding Workspace Deadlock)**

**1\. Phase Alpha (Shadow-Audit & Developer Bootstrap — Apps 1–3 Live):** `webizen-host` deletes unauthenticated public mutation routes immediately (requiring at minimum `Mode M1/M2` `qualia-cli` PQC keys), while `AuthBraidAssessment` runs in telemetry-free local evaluation mode so developers can calibrate `BIO-01..18` and sheaf weights without blocking builds.

2\. **Phase Beta (Sanctuary Enrollment & Social Braid Seeding — Apps 4–6 Live):** Human stewards enroll `WellFair` `COMP-01..07` vaults, deal cross-ring `REM-ZERO-DEV` social recovery capsules, pair mobile/watch constellations, and mirror encrypted `.qar` cold capsules to `WebCivics-Databox`.

3\. **Phase Gamma (Full Normative & Economic Enforcement — App 7 Live):** Activate fail-closed `Gate 1–Gate 7` protocol response enforcement across QDNF and `.hmc`/`.q42`/`.p64` loaders—turning on zero-fee Class A/B humanitarian protection alongside mandatory Class C/D `0x42` commercial recoupment and living-floor microledger settlement.

## **9A.3 Shared Aether RSX & .qap UI Component Kit (Accelerating the App Pipeline Without JS/V8)**

To ensure coding sub-agents implement human-facing application interfaces rapidly without re-inventing front-end layouts or pulling in bloated Node.js/V8/React dependencies, `Aether` provides six pure-Rust RSX UI components shared across all `.qap` applications:

1\. **`<AuraContextBanner/>`:** Persistent visual banner displaying current fiduciary hat (Personal Class A, Civics Commons Class B, Corporate Class C acting for `<Entity>`, or Delegated Agent Fleet Class D).  
2\. **`<BraidConfidenceMeter/>`:** Real-time fixed-point indicator of endpoint custody (`bel_endpoint_custody_bps`), natural-person presence (`bel_natural_bps`), and active Braid strands.  
3\. **`<FiduciaryConsentOverlay/>`:** Non-spoofable Wayland/AVF modal surface rendering plain-language ODRL 2.2 consent grants, `COMP-01..07` compartment scopes, and financial transfer limits.  
4\. **`<AnchorCrestScanner/>`:** Optical/NFC scanner widget decoding `Anchor128` emergency crests, printed cold cards, and `Anchor92` screen handshakes with zero QR codes.  
5\. **`<MicroLedgerVoucherTicker/>`:** Lightweight streaming ticker visualizing active `ScopedVelocityEnvelope` and `HybridChannelVoucher` micropayment balances and microgrid exergy tariffs.  
6\. **`<SafeCallTrustHud/>`:** In-call anti-deepfake HUD displaying bilateral `.emf` photon-loop round-trip latency, rPPG cardiovascular coherence, and viseme-phoneme speech sync status.

# **10\. Implementation Work Packets & Phased Engineering Roadmap**

| Work Packet ID & Name | Target Repositories & Crates | Assigned Agent Tier & Estimated Effort | Prerequisites & Unlocks | Primary Deliverables & Acceptance Anchors |
| :---- | :---- | :---- | :---- | :---- |
| **WP-AUTH-01: Identifier Braid Category-Theoretic Data Model & Morphism Engine** | `qualiaDB` (`qualia-authority`, `qualia-core-db`) | Tier 2 / `TERRA` (3 days) | None; unlocks WP-AUTH-02 | Category-theoretic sort definitions (`NatPers`, `PersDev`, `Transducer`, `NetInfra`, `EnvRealm`, `PersonaFicta`); `AuthBraidAssessment` 128B struct. |
| **WP-AUTH-02: Fixed-Point Correlation Algebra & Cellular Sheaf Evaluator** | `qualiaDB` (`qualia-authority`) | Tier 1 / `SOL` (4 days) | WP-AUTH-01; unlocks WP-AUTH-03 | Deterministic `#![no_std]` fixed-point basis-points fusion logic; cellular sheaf coboundary residual evaluator (`||delta s||_1`). |
| **WP-AUTH-03: Multi-Sensor Biometric LWE BioSeal & Transducer Polymorphism** | `anvil`, `etalon`, `wellfair` | Tier 1 / `SOL` (5 days) | WP-AUTH-02; unlocks WP-AUTH-04 | LWE Fuzzy Extractor (`Gen`/`Rep`) for cancelable `BioSeal`; `SubsetProjectionFunctor` spanning `BIO-01..18` across camera, mic, IMU, touch, and HCO. |
| **WP-AUTH-04: Walletless Decentralized ZKP SPARQL-MM Prover** | `qualiaDB` (`qualia-slg-vm`, `qualia-pouw`), `webizen` | Tier 1 / `SOL` (5 days) | WP-AUTH-03; unlocks WP-AUTH-05 | Plonky3 Mersenne-31 (M31) FRI zk-STARK pipeline executing `Q-SPARQL-MMASK` queries over K-anonymous shards with zero wallet hardware. |
| **WP-AUTH-05: Phonetic-Sensor Likeness Merkle Ribbon & In-Band Watermarking** | `qualiaDB` (`qualia-audio`), `etalon`, `hmc-kit` | Tier 2 / `TERRA` (4 days) | WP-AUTH-03; unlocks WP-AUTH-06 | 64B zero-copy `PhoneticLikenessFrame64` (`0x28`); `Anchor92CA-Polar` watermark embedder; articulatory viseme-phoneme validation. |
| **WP-AUTH-06: Persistent Presence Engine & Walk-Away Lifecycle** | `qualia-authority`, `webizen-desktop`, `webizen-mobile` | Tier 2 / `TERRA` (3 days) | WP-AUTH-02; unlocks WP-AUTH-07 | 64B `PersistentPresenceState64`; 6-state lifecycle (`S0..S5`); Watch UWB \+ keystroke-IMU coherence; second-face privacy veil. |
| **WP-AUTH-07: Single Root Keyring & Master Plan v2.2 Ledger Coupling** | `qualia-vault`, `qualia-utxo`, `qualia-snow` | Tier 1 / `SOL` (4 days) | WP-AUTH-01; unlocks WP-AUTH-08 | Domain-separated sub-tree derivation (Branches 0..4); `ScopedVelocityEnvelope` integration; deprecation of legacy `qualia-client-core` stubs. |
| **WP-AUTH-08: Zero-ECC Migration & Post-Quantum Hardening** | `qualia-authority`, `qualia-vault`, `qualia-snow` | Tier 1 / `SOL` (4 days) | WP-AUTH-07; unlocks WP-AUTH-09 | Eliminate pairing-based BBS+; upgrade to QECP v2 (`ML-DSA-87` \+ `SLH-DSA`); quarantine legacy ECC behind `qualia-utxo` feature flag. |
| **WP-AUTH-09: Modal-Logic Authorisation Engine & Proximity Veil** | `qualiaDB` (`qualia-authz`, `qualia-slg-vm`) | Tier 1 / `SOL` (5 days) | WP-AUTH-02; unlocks WP-AUTH-10 | 64B `ModalAuthzDecision64`; AuthN/AuthZ firewall; Deontic/Epistemic/Paraconsistent/LTL logic evaluation; `ProximitySafetyVeilRule`. |
| **WP-AUTH-10: Free-Will, Anti-Coercion & Inter-Agent Relationship Charters** | `qualia-authz`, `wellfair`, `webizen` | Tier 2 / `TERRA` (4 days) | WP-AUTH-09; unlocks WP-AUTH-11 | 64B `AgentCharterAndVolition64`; 8 charter archetypes (`REL-01..08`); anti-parasocial & dark-pattern cognitive firewall; adhesion-under-protest recorder. |
| **WP-AUTH-11: Zero-Device Social Cryptography (REM-ZERO-DEV)** | `qualia-vault`, `wellfair`, `webizen-host` | Tier 1 / `SOL` (5 days) | WP-AUTH-08; unlocks WP-AUTH-12 | Cross-ring `k-of-n` social threshold unwrap; LWE `BioSealRep` \+ episodic `Argon2id` dual-lock; 48–72h canary cooling window. |
| **WP-AUTH-12: Seven Sanctuary Compartments & Third-Party Gateways** | `qualia-vault`, `qualia-juris`, `wellfair` | Tier 2 / `TERRA` (4 days) | WP-AUTH-09; unlocks WP-AUTH-13 | Isolated `CDEK_01..07` keys; `3P-MED` Break-Glass (`COMP-01` only); 30-day living veto probate distribution; `COMP-07` auto-crypto-shred. |
| **WP-AUTH-13: CML Humanitarian Use Cases & Protocol Response Ontology** | `WebCivics/ns`, `qualiaDB` (`qualia-slg-vm`) | Tier 2 / `TERRA` (4 days) | WP-AUTH-10, WP-AUTH-12; unlocks WP-AUTH-14 | CML context schemas; 7-gate defeasible dispatch state machine; executable N3Logic rules for `HUC-01..HUC-20`. |
| **WP-AUTH-14: webizen-desktop & webizen-mobile Aura Shell & HUD** | `webizen-desktop`, `webizen-mobile`, `Aether` | Tier 2 / `TERRA` (5 days) | WP-AUTH-06, WP-AUTH-10; unlocks WP-AUTH-16 | Aura Fiduciary Switcher; Wayland/AVF `<FiduciaryConsentOverlay/>`; in-call anti-deepfake HUD; sub-150ms seat-switch. |
| **WP-AUTH-15: WellFair Sanctuary App, BioSeal & Mandate Studio** | `wellfair`, `Aether`, `qap-compiler` | Tier 2 / `TERRA` (5 days) | WP-AUTH-03, WP-AUTH-10, WP-AUTH-12; unlocks WP-AUTH-16 | `wellfair.qap`; BioSeal enrollment wizard; compartment configurator; relationship charter manager; emergency crest printer. |
| **WP-AUTH-16: webizen-host & Solid-CSS-Databox Network Hardening** | `webizen-host`, `Solid-CSS-Databox`, `qualia-qdnf` | Tier 1 / `SOL` (4 days) | WP-AUTH-08, WP-AUTH-11; unlocks WP-AUTH-17 | Delete auth bypasses; mutual QUIC PQC channel binding; remote encrypted escrow; 0x42 tariff micro-clearing. |
| **WP-AUTH-17: End-to-End Three-Phase Cutover & Acceptance Suite** | All repositories | Tier 1 / `SOL` (5 days) | WP-AUTH-01..16; final release gate | Execution of Phases Alpha, Beta, Gamma; validation of all Acceptance Criteria 1..13 across CI/CD and production nodes. |
| **WP-AUTH-18: Multi-Temporal Bitemporal Engine, Causal Do-Calculus & 9-Facet Context Furnishing Frame** | `qualiaDB` (`qualia-authority`, `qualia-authz`, `qualia-slg-vm`), `webizen` | Tier 1 / `SOL` (5 days) | WP-AUTH-02, WP-AUTH-09, WP-AUTH-13; unlocks WP-AUTH-17, WP-AUTH-19 | 64B bitemporal horizon frames in NQuin Word 3/4; Pearl do(X) causal attribution tags in CTH Weave; 9-facet `ContextFurnishingFrame` assembler; `TriClockEnvelope` monotonic anti-rollback check. |
| **WP-AUTH-19: Human-Rights Implication Production Pipeline, HR01..HR12 Seed Semantic Instrument Bundle & Multi-Contributor Overlay Verifier** | `WebCivics/ns`, `qualiaDB` (`qualia-core-db`, `qualia-slg-vm`, `qualia-cli`), `poet` | Tier 1 / `SOL` (5.5 days) | WP-AUTH-02, WP-AUTH-13, WP-AUTH-15, WP-AUTH-18; unlocks WP-AUTH-17 | `SemanticInstrumentManifest64` (64B `#![no_std]`), `STAGE-HR-1..6` treaty-to-implication compiler (`oa:TextQuoteSelector` \-\> `DerivedNormativeImplication` \-\> `HR01..HR12` seed `.q42` bundle), `qualia-cli bundle verify-overlay` Ring 0 monotonic non-regression checker (`< 1 ms` in `SlgArena`), paraconsistent `0x32` multi-org overlay co-existence, and 20% dependency-recoupment DAG registration for external contributors. |

# **11\. Acceptance Criteria & Verification Matrix**

84. **Zero Raw Biometric / Location Egress:** Verification confirms raw sensor buffers (PPG, ECG, `.emf`, `.qac`, IMU) exist exclusively in `mlock` RAM and zeroize within \< 5 ms. Network egress contains only blinded LWE BioSeal syndromes or basis-point assessments.  
85. **Walletless Verification Without Phone:** A subject with zero carried hardware proves single-purpose entitlement at an Anvil terminal via ephemeral sensor projection \+ K-anonymous shard pull \+ Plonky3 M31 FRI zk-STARK `ASK` evaluation in \< 1.5s.  
86. **Phonetic-Viseme Anti-Retalking Guard:** Modifying a single phoneme or 200 ms viseme in signed `.hmc` media breaks the chained BLAKE3 `PhoneticLikenessFrame64` timeline and triggers an immediate forensic splice flag.  
87. **Walk-Away Presence Decoupling:** Stepping \> 2.5m away from an active workstation while wearing the paired smartwatch drops UWB/Channel-Sounding coherence within \< 3 seconds, entering `S4` tethered grace or `S5` zeroized lock.  
88. **Single Root Keyring Ledger Integration:** All Master Plan v2.2 ledger operations (Branches 0..4) derive cleanly from the single `qualia-vault.q42` root without maintaining duplicate keyrings.  
89. **Zero-ECC Compliance by Dec 31, 2027:** All internal tokens, consensus routines, and VCs use pure PQC (ML-DSA, ML-KEM, SLH-DSA, LWE). Classical ECC is restricted to legacy external L1 adapters under feature flag.  
90. **Modal AuthN/AuthZ Separation:** A verified T4 owner session cannot access sensitive compartments if active deontic prohibitions (0x12) or epistemic suspicion (0x21) veil the target subgraph.  
91. **Anti-Parasocial & Free-Will Charter Enforcement:** Software agents attempting parasocial affection, manufactured urgency countdowns, or unauthorized compartment reads are blocked and neutralized by SHACL firewalls.  
92. **Zero-Device Social Recovery (REM-ZERO-DEV):** A user with zero devices reconstructs their vault from cross-ring social shares \+ local BioSeal/episodic factors without allowing 100% colluding guardians to unseal data alone.  
93. **Emergency Break-Glass Medical Scope:** Paramedic/clinical unsealing via Anchor128 decrypts COMP-01 vital allergies/medications exclusively; COMP-02..07 remain cryptographically sealed.  
94. **Humanitarian IHL & Disconnect Rights:** Sanctioned humanitarian operations operate under valid IHL exemptions without commercial fees; workers outside contracted shifts have non-emergency pulses queued silently.  
95. **Sub-150ms Shared Device Seat-Switch:** Tapping an Anchor128 token or completing a BioSeal check on a shared family or classroom device swaps active memory mappings in \< 150 ms without OS logout.  
96. **13\. Traceable Human-Rights Seed Bundle & Non-Regressive Multi-Contributor Evolution:** Every seed rule in `hr-core-seed-v1.q42` (`HR01..HR12`) traces deterministically via `qinst:operationalizesImplication` and `oa:TextQuoteSelector` to primary international human-rights provisions; external natural-person and organizational `InstrumentOverlayContribution` bundles load and compose offline via `QECP v2` signatures with preserved contributor attribution and recoupment routing; and any third-party update attempting to weaken a `Ring 0` non-derogable human-rights invariant fails closed during `qualia-cli bundle verify-overlay` and runtime ingestion.

| Work Packet | Target Crate(s) / Repo | Agent Tier | Upstream Prerequisites | Primary Deliverables & Compile/Runtime Gates |
| :---- | :---- | :---- | :---- | :---- |
| **WP-AUTH-01: Identifier Braid Registry & Fixed-Point Correlation Engine** | `qualiaDB` (`qualia-vault`, `qualia-authority`) | 5.5 | `WP-1` (`qualia-vault` ML-DSA-65 \+ FROST \+ M31 RLN) | `AuthBraidAssessment` (128B `#![no_std]`), `QualiaAuth` typed sort enums (`NatPers`, `PersDev`, `Transducer`, `NetInfra`, `EnvRealm`, `PersonaFicta`), fixed-point cellular sheaf coboundary evaluator (`||delta s||_1`), `ID-01..33` trait descriptors, fixed-point correlation matrix (`C-01..C-08`), common-mode discounting, synergy/penalty fusion, and Mode M1–M4 evaluation. Gate: `assert_zero_alloc` \+ `x86_64`/`aarch64`/`wasm32` bit-exact parity. |
| **WP-AUTH-02: Normative Actor & Fee-Switching SHACL/N3 Cartridges** | `qualiaDB` (`qualia-license`, `qualia-slg-vm`), `mediaprophet/license` | LUNA | `WP-AUTH-01`, `WP-8` (`qualia-license`) | RDFS/SHACL/N3Logic/ODRL 2.2 cartridges for Classes A–E, W3C VC 2.0 CBOR-LD verifier (`ID-05`, `ID-30`, `ID-31`) \+ Bitstring Status List v1.0, and Class A non-commercial provenance seal checks. Gate: `< 1 ms` inside 42 MiB `SlgArena`; zero `owl:Thing` violations. |
| **WP-AUTH-03: Multi-Device Sensor Correlation & HumanPresenceProvider** | `anvil`, `etalon`, `webizen-desktop`, `webizen-mobile` | 5.5 | `WP-AUTH-01` | Pluggable `HumanPresenceProvider` across Modes M1–M4; personal watch/phone/desktop constellation coupling (`mu_mesh`), blinded ambient co-presence commitments (UWB ToF `ID-18`, `.emf` flicker `ID-20`, `.qac` impulse `ID-19`, barometric `dP/dtID-17`, IMU tremor `ID-21`); `EnvRealm` five-space `Shield::QuasiPublic` MAC/DID rotation & non-commutativity guard; Aether RSX `aura` Hat Switcher & `< 1.5s` accessible HCO. |
| **WP-AUTH-04: webizen-host Hardening & QDNF 0x42 Tariff Protocol** | `webizen-host`, `qualiaDB` (`qualia-qdnf`, `qualia-carriage`) | 5.5 | `WP-AUTH-01`, `WP-AUTH-02` | Remove `X-Webizen-Require-Auth` & `DNI_SESSION` defects; wire `quinn-proto` ML-KEM-768 \+ ML-DSA-65 mutual auth, `QdnfAuthChallenge`, `QdnfTariffRequired` (`0x42` / HTTP 402), and `HybridChannelVoucherqualia-snow` settlement. |
| **WP-AUTH-05: Compartmentalized Vaults, Self-Recovery & Third-Party Retrieval** | `wellfair`, `qualia-vault`, `qualia-juris`, `Solid-CSS-Databox`, `qualia-cli` | 5.5 / LUNA | `WP-AUTH-01`, `WP-14` (`qualia-juris`) | `COMP-01..07` independent `CDEK` lockboxes; `REM-SELFk-of-nAnchor128`/FROST recovery \+ cooling-window canary; `3P-MED` break-glass crest; `3P-GUARD`/`3P-PROBATE` succession; `3P-COURT--selective-disclose` BLAKE3 Merkle-redacted subgraph exporter. |
| **WP-AUTH-06: Anti-Extraction Chain-of-Title & Coerced-Worker Safe Harbor** | `hypermedia-production`, `etalon-gate-validator`, `qualia-cli` | LUNA | `WP-AUTH-02` | `--verify-graph` commercial chain-of-title audit flagging unlicensed Class A artifacts in corporate builds, retroactive commercial recoupment settlement flow, and `attest-coerced-work` Sanctuary forensic receipts. |
| **WP-AUTH-07: Multi-Sensor BioSeal LWE Fuzzy Extractor & Subset Projection Engine** | `wellfair`, `etalon`, `anvil`, `qualia-authority` | 5.5 | `WP-AUTH-01`, `WP-AUTH-03` | Post-quantum LWE `Gen`/`RepBioSeal` codec (`< 5 ms` raw buffer zeroize), `SubsetProjectionFunctor` over `BIO-01..18`, active `< 30 ms.emf` screen-light \+ rPPG/`.qac` live-call verifier, and accessible gaze/switch/audio HCO fallbacks. |
| **WP-AUTH-08: Zero-Device Social Cryptography (REM-ZERO-DEV) & CML Humanitarian Response Cartridges** | `qualia-vault`, `wellfair`, `WebCivics/ns`, `qualia-slg-vm`, `qualia-cli` | 5.5 / LUNA | `WP-AUTH-02`, `WP-AUTH-05`, `WP-AUTH-07` | Dual-lock `K_social_quorum || K_intrinsic_humanML-KEM-768` cross-ring social recovery protocol (`qualia-cli vault recover-social`), `ns.webcivics.net` CML schemas for `HUC-01..HUC-16`, and Seven-Gate `qresp:*` SLG-VM state machine (`< 1 ms` inside 42 MiB `SlgArena`). |
| **WP-AUTH-09: Walletless Decentralized ZKP Q-SPARQL-MM Biometric Predicate Engine** | `qualia-core-db` (`sparql`, `zkp_m31`), `etalon`, `wellfair`, `anvil` | 5.5 | `WP-AUTH-07`, `WP-AUTH-08` | `qmm:*Q-SPARQL-MM` multimodal spatiotemporal & LWE `BioSeal` filter functions, `qmm:PurposeSoleQueryShape` anti-dragnet SHACL query firewall, Plonky3 M31 FRI zk-STARK prover/verifier for `ASK` entitlement circuits (`< 42 MiBSlgArena`), purpose-scoped Poseidon2-M31 epoch nullifiers, and walletless duress-gesture circuit routing. |
| **WP-AUTH-10: Multi-Media Personal Likeness Seal, Phonetic-Viseme Ribbon (.hmc 0x28) & Anti-Deepfake Refutation Engine** | `qualia-core-db` (`audio::qac`, `linguistics`), `etalon`, `hypermedia-production` (`Anchor92`), `wellfair`, `poet` | 5.5 | `WP-AUTH-06`, `WP-AUTH-07` | 64-byte `PhoneticLikenessFrame64` (`#![no_std]`), IPA forced-aligner \+ bilabial/viseme articulatory & rPPG coherence verifier, rolling `CA-Polar(256,112)` audio/video frame binding, `ID-33LikenessConsentLeaseVC` ODRL gate blocking unauthorized `.p64`/AI training, and zero-knowledge POI `.qar` deepfake refutation generator (`HUC-13..16`). |
| **WP-AUTH-11: Braid-to-Ledger Cryptographic Bridge (qualia-vault \<-\> qualia-snow / qualia-pouw / qualia-utxo)** | `qualiaDB` (`qualia-vault`, `qualia-authority`, `qualia-snow`, `qualia-utxo`, `qualia-client-core`) | 5.5 | `WP-AUTH-01`, Vol I `WP-1..WP-4`, `WP-13` | Unify Branch `0x00..0x04SHAKE-256` Braid sub-tree KDF with `ScopedVelocityEnvelope`, `HybridChannelVoucher`, `QuorumTicket` entity caps, `PartitionEpochLeaseCB-USRI` offline island watermarks, and `SettlementRail` (`CashVM` \+ `FROST` Taproot/DOGE/DvP); deprecate legacy `qualia-client-core` single-key wallet stubs with zero mutation to the 12 frozen v2.2 `#![no_std]` structs. |
| **WP-AUTH-12: Shared Aether RSX Fiduciary UI Kit & .qap Application Pipeline Wiring (APP-PIPE-04..09)** | `Aether`, `wellfair`, `webizen`, `poet`, `qap-compiler` | 5.5 / LUNA | `WP-AUTH-03`, `WP-AUTH-07`, `WP-AUTH-11` | Build the 6 zero-JS `Aether` RSX fiduciary widgets, wire `qapc-cli` QECP-signed `.qap` packaging for `wellfair.qap`, `poet.qap`, and `civic-kiosk.qap`, and verify end-to-end Phase Alpha \-\> Beta \-\> Gamma cutover gates. |
| **WP-AUTH-13: Six-Stratum Ontological Bit-Tagging, qrel:\* Delegation Attenuation & 48-Byte NQuin Nuance Sieve** | `qualiaDB` (`qualia-core-db`, `qualia-authority`, `qualia-slg-vm`), `WebCivics/ns` | 5.5 / LUNA | `WP-AUTH-01`, `WP-AUTH-02` | Implement 6-bit ontological stratum prefix enforcement in `NQuin` Word 0/Word 2 (`Soul`, `Biosphere`, `PersDev`, `SoftAgent`, `PersonaFicta`, `SemInst`, `CraftedThing`), `AuthorityAndInstrumentFrame` interning in Word 3 (`graph_context_id`), `qdb:OntologicalStratumFirewallShape` SHACL gates, co-resident multi-agent fiduciary isolation on shared devices, and monotonic authority attenuation over multi-hop `qinst:SemanticInstrument` invocation chains. |
| **WP-AUTH-14: Causal-Temporal Engine (Bitemporal / LTL / SCM), Nine-Facet ContextFurnishingFrame & Mutual-Verifier / Shared-Seat Guards** | `qualiaDB` (`qualia-core-db`, `qualia-authority`, `qualia-slg-vm`), `anvil`, `wellfair`, `webizen` | 5.5 | `WP-AUTH-01`, `WP-AUTH-08`, `WP-AUTH-13` | Implement bitemporal `[valid, tx]NQuin` horizon filters, `0x40–0x44` LTL & Allen interval evaluators, `qcause:*` counterfactual causal lineage folding, automatic 9-facet `ContextFurnishingFrame` assembly (`Q_Sanct`\-blinded), `TriClockEnvelope` anti-rollback monotonic time checks, `< 150 ms` shared-device `aura` seat switching (`GAP-01`), and mandatory Verifier-First mutual attestation (`GAP-03`). |
| **WP-AUTH-15: Zero-ECC Post-Quantum Migration, Pairing/Curve25519 Purge & CNSA 2.0 Profile (Pre-Dec 2027 Cutoff)** | `qualia-vault`, `qualia-authority`, `qualia-snow`, `qualia-utxo`, `qap-compiler`, `webizen-host` | 5.5 | `WP-AUTH-01`, `WP-AUTH-04`, `WP-AUTH-11`, `WP-AUTH-14` | Purge pairing-based `BBS+` in favor of `ML-DSA` \+ `BLAKE3 crypto::pq_sd`; upgrade `QECP v2` from `Ed25519 + ML-DSA-87` to pure-PQC `ML-DSA-87 + SLH-DSA-SHAKE-128f`; replace `qualia-snow Ed25519 pulse` poll keys with `ML-KEM`\-derived `BLAKE3-MAC`; migrate internal `ID-29` guardian quorums from `frost-secp256k1-tr` to PQC threshold `ML-KEM`/`ML-DSA`; quarantine `k256` strictly behind `qualia-utxo`'s `legacy-ext-utxo-ecc` external L1 adapter feature flag; and add negotiable `PQC-CNSA2-L5` (`ML-KEM-1024` \+ `ML-DSA-87`) suite support. Gate: `cargo tree` confirms zero elliptic-curve crates compiled into default internal `qualia-vault`, `qualia-authority`, `qualia-snow`, `qualia-qdnf`, and `wellfair` builds. |
| **WP-AUTH-16: Persistent Passive/Active Presence Engine, Typing-to-Watch IMU Sheaf & Walk-Away / Shoulder-Surfing Guard** | `anvil`, `etalon`, `qualia-authority`, `wellfair`, `webizen-desktop`, `webizen-mobile` | 5.5 | `WP-AUTH-03`, `WP-AUTH-07`, `WP-AUTH-14` | 64-byte `PersistentPresenceState64` (`#![no_std]`), `S0..S5` presence state machine, Laptop-Phone-Watch UWB/BLE Channel-Sounding \+ keystroke-to-wrist-IMU cross-correlator (defeating synthetic input injection), low-duty-cycle `.emf` camera presence/rPPG & multi-face shoulder-surfer veil, `.qac` ultrasonic near-field presence check, `Anvil` P0–P2 battery/solar duty-cycling, and strict active-volition gate separation. |
| **WP-AUTH-17: AuthN/AuthZ De-Conflation Firewall, Four-Modality qualia-authz Engine (0x10..0x44) & DV Proximity Safety Veil** | `qualiaDB` (`qualia-authz`, `qualia-slg-vm`, `qualia-core-db`), `wellfair`, `anvil`, `etalon`, `Aether` | 5.5 | `WP-AUTH-07`, `WP-AUTH-08`, `WP-AUTH-14`, `WP-AUTH-16` | Separate `qualia-authn` fact evaluation from `qualia-authz` capability resolution; implement 64-byte `ModalAuthzDecision64` (`#![no_std]`), Deontic (`0x10–0x12`), Epistemic (`0x20–0x22`), Paraconsistent (`0x30–0x32`), and LTL (`0x40–0x44`) policy evaluators inside 42 MiB `SlgArena`, salted local adversary-proximity detectors (BLE/UWB/voice/face), zero-error-leak SPARQL/RSX subgraph veiling, `pulse` notification muting, and LTL cooldown \+ active All-Clear un-veiling. |

| WP-AUTH-18: Free-Will & Anti-Coercion Ontology (`qvol:*`), Inter-Agent Relationship Charters (`REL-01..08`) & Cognitive-Liberty Firewall | `qualiaDB` (`qualia-authz`, `qualia-slg-vm`), `WebCivics/ns`, `wellfair`, `webizen-navigator`, `Aether` | 5.5 / LUNA | `WP-AUTH-13`, `WP-AUTH-14`, `WP-AUTH-17` | `AgentCharterAndVolition64` (64B `#![no_std]`), `qvol:*` & `qrel:AgentRelationshipCharter` RDFS/SHACL/ShEx/N3Logic cartridges, bitemporal `0x30StructuralDuressReservation.qar` sealer (`HUC-17`), anti-parasocial & dark-pattern prompt neutralizer (`HUC-18`), `REL-05` structured co-parenting filter (`HUC-19`), and LTL Right-to-Disconnect queue (`HUC-20`). |
| :---- | :---- | :---- | :---- | :---- |

# **11\. Acceptance Criteria & Verification Invariants**

97. **Unbroken Server, Dev-Agent & Public-Web Execution:** `webizen-host` (Mode M1), Antigravity/Colab coding & synthesis agents (Mode M2), and browser WASM `H0` clients (Mode M3) authenticate cleanly via explicit cryptographic postures without relying on unauthenticated debug backdoors.  
98. **Device Auth Strictly Separated from Natural-Agent Presence:** Presenting a single software or TPM key (`ID-02` \+ `ID-09`) yields high endpoint custody (`>= 8,500 bps`) but bounded standalone natural-agent belief (`< 2,500 bps`), requiring either human-cadence/RLN/HCO corroboration or multi-device physical correlation (`C-02`/`C-03`) for Class A natural-person standing.  
99. **Correlation Resistance Against Both Malware & Remote Relay:** Co-resident OS malware cannot sum redundant software keys to fake high natural-person assurance (`C-01` 75% common-mode discount), while remote phishing relays are caught by ambient `.emf`/`.qac`/barometric/UWB desynchronization (`C-06`).  
100. **Zero Skeleton Keys in Self-Recovery or Third-Party Retrieval:** Paramedics (`3P-MED`) decrypt *only* `COMP-01` vital survival records; executors (`3P-PROBATE`) unlock designated estate compartments only after death attestation \+ FROST quorum \+ 30-day liveness-veto expiry while `COMP-07` (`InnerSanctum`) auto-shreds; and judicial orders (`3P-COURT`) yield Merkle-redacted predicate subgraphs without exposing out-of-scope compartments.  
101. **Fair Compensation & Anti-Extraction Enforcement:** Every organizational representative (`Class C`) and commercial agent fleet (`Class D`) streams deterministic `70/20/10` recoupment and `$34.50/hr` AUD living-floor microledger settlements, while natural persons retain frictionless zero-fee custody and CGNAT/Starlink/Tor neutrality.  
102. **100% ABI & Cryptographic Unification with Master Plan Volumes I–V:** Zero duplicate keystores between authentication and ledger crates, bit-exact preservation of all 12 frozen v2.2 `#![no_std]` structs, and end-to-end clearing from Braid session authentication \-\> `ScopedVelocityEnvelope` \-\> `HybridChannelVoucher` \-\> `qualia-snow` DAG finality \-\> `SettlementRail` L1/cooperative settlement.  
103. **Six-Stratum NQuin Visibility & Co-Resident Agent Isolation:** Verifies that `SLG-VM` and `--verify-graph` distinguish ensouled `NaturalPerson` nodes, physical `PersDev` endpoints, co-resident `SoftwareAgent` processes with differing fiduciary principals, `PersonaFicta` legal constructs, `qinst:SemanticInstrument` rule capsules, and passive `PhysicalArtifact` things directly from 48-byte `NQuin` header bits in `O(1)` register operations with zero `owl:Thing` or `owl:sameAs` flattening.  
104. **Causal-Temporal Integrity, Context Furnishing & Anti-Rollback Resilience:** Verifies that backdated post-revocation signatures, spacelike impossible-velocity key clones, backward system-clock rollbacks (`TriClockEnvelope`), unattested phishing kiosks (`GAP-03`), and shared-device memory bleed (`GAP-01`) fail closed deterministically while passive sheaf continuity preserves calm zero-popup human operation.  
105. **Zero Internal Elliptic-Curve Dependency & Pre-2028 NIST/NCSC/CNSA-2.0/ASD Compliance:** Default builds of `qualia-vault`, `qualia-authority`, `qualia-snow`, `qualia-qdnf`, `webizen-host`, and `wellfair` compile and execute with zero classical elliptic-curve (`P-256`, `Ed25519`/`Curve25519`, `secp256k1`, or pairing-based `BBS+`/`BLS12-381`) key generation or signing—isolating legacy `secp256k1` strictly to optional external pre-quantum UTXO clearing rails in `qualia-utxo` while supporting both `PQC-General-L3` (`ML-KEM-768` / `ML-DSA-65`) and `PQC-CNSA2-L5` (`ML-KEM-1024` / `ML-DSA-87` \+ `SLH-DSA`).  
106. **Passive Continuity Strictly Separated from Active Volition & Zero Workplace Surveillance:** Walking `> 2.5 m` away from an unlocked laptop (or losing Watch wrist-contact \+ camera presence) transitions the session to `S4/S5` locked/zeroized posture within `< 3 seconds`; synthetic keystroke injection without matching Watch-IMU/input kinematics triggers an `H^1` coboundary quarantine; passive camera/mic presence can never authorize an active consent boundary crossing without deliberate `Modality_Active` user action; and zero gaze, attention, or keystroke metrics are ever exported to external or `Class C` corporate endpoints.  
107. **Strict AuthN/AuthZ De-Conflation & Zero-Leakage Proximity Safety Veiling:** Verifies that maximum `T4` owner authentication never bypasses `qualia-authz` modal rules; simulated co-presence (`>= 2,000 bps` epistemic suspicion) of a restricted person's salted BLE/voice/face indicator zeroizes protected `CDEK` pages in `< 5 ms`, suppresses inbound `pulse` toasts/chimes, projects a byte-indistinguishable benign UI with zero "Access Denied" warnings, and holds the veil across the LTL hysteresis window until sustained absence \+ active All-Clear gesture.  
108. **Free-Will Volitional Qualification & Self-Defined Inter-Agent Charter Enforcement:** Verifies that apparent consent extracted without non-penalized survival alternatives or under detected dark-pattern/parasocial manipulation never validates as `qvol:FreelyWilledVolition`; adhesion-under-protest acts generate bitemporal `SLH-DSA .qar 0x30` reservation records; foreign-allegiance software agents cannot bypass `REL-03` anti-manipulation and disclosure gates; and LTL Right-to-Disconnect (`REL-07`) and structured neutral channels (`REL-05`) enforce `< 150 ms` unilateral human boundary updates.