# Physical, Biometric & EMF Anchor Custody Standard

- **Spec ID:** `WCTS-0006`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:**
  - **Implemented:** `qualiaDB@0.0.41.6` (`core-ontologies/{physical-anchor-custody.n3,physical-anchor-custody.shacl.n3,natural-order-biometrics.shacl.n3}`, `crates/qualia-core-db/src/anchor_pqc_bindings/{mod.rs,custody.rs,custody_transitions.rs,hpke_capsule.rs,bioseal.rs,archival.rs,warranty_sd.rs}`, `crates/qualia-core-db/src/q42/volume/kanon_shard.rs`); `hypermedia-production@0.0.41.6` (`CA-Polar(256,112)` SCL-8, `Anchor92`, `0xF9AD` $D_4$ sync, carriers `S1`–`S6`); `etalon@0.0.41.6` (5 `EmfCellRecord64` optical anchor WGSL shaders, 5-frame `LlrRingBuffer`, `< 30 ms` causal Live Photon Loop); `wellfair@master` (`SanctuaryBioSealVault`, 6-stage custody FSM, ACL s 100(4) receipt join, protective block-list, epoch-locked NFC child capsules, `.qar` archiver); `poet@0.0.41.6` (PDF/VT delta tiles, micro-kerning, jacquard tags, vintage weave PUF, Safe-Call Trust HUD); `license@main` (`src/paydown_gate.py`).
  - **Proposed / Namespace Migration:** Normative RDFS/SHACL files currently bind legacy `https://ns.webcivics.net/{physical-anchor#,custody#,wellfair#,biosphere#,poiesis#,human-rights#}` prefixes; v1.9 bridge mapping to canonical `https://ns.civics.au/*` namespaces (Section 8) is defined normatively here and staged for ontology bridge publication without breaking existing `.q42` volume IRIs.
- **Canonical Namespaces:** `https://ns.civics.au/*` (bridged to legacy `anchor: <https://ns.webcivics.net/physical-anchor#>`, `custody: <https://ns.webcivics.net/custody#>`, `wellfair: <https://ns.webcivics.net/wellfair#>`, `bio: <https://ns.webcivics.net/biosphere#>`, `poiesis: <https://ns.webcivics.net/poiesis#>`, `hr: <https://ns.webcivics.net/human-rights#>` via RDFS / `skos:closeMatch` — never `owl:sameAs`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / PC-PAYDOWN-1.0

---

## 1. Scope & Natural-Order Human-Rights Foundation

This specification defines the ontological, cryptographic, physical-carrier, and privacy-preserving custody contracts for:

1. **QR-Free Physical & EMF Anchors (`anchor:Anchor128`, `anchor:Anchor92`):** Optical, geometric, acoustic, and dielectric artifact identifiers embedded directly into physical items and media streams across six carrier modalities (`S1`–`S6`) with K-anonymous 12-bit shard routing (`k >= 1,024`).
2. **Six-Stage Physical Custody Lifecycle (`custody:CustodyRecord`):** Fail-closed QECP (`WCTS-0030`) custody transitions from fabrication through wholesale, retail checkout privacy airlock, consumer ownership, anti-hijack retail return escrow, and second-hand transfer.
3. **Australian Consumer Law (ACL) s 100(4) Receipts & UNTP Digital Product Passports:** Local-only statutory receipt joins inside WellFair with post-quantum selective disclosure (`crypto::pq_sd`) and price-blinded gift warranty vouchers.
4. **Non-Surveillance Natural-Order Biometrics & Cancelable `BioSeal` (`natural-order-biometrics.shacl.n3`):** Strict SHACL separation between living `bio:NaturalPerson` dignity-bearers and manufactured `poiesis:PhysicalArtifact` commodities, prohibiting raw biometric template export and requiring ISO/IEC 24745 cancelable relationship-salted LWE Fuzzy Extractor projections.
5. **Protective Block-Lists, Duress Cover & Offline Child Safeguarding Capsules:** Hard `acp:deny` precedence with constant-time byte-identical `GenericArtworkOnly` responses, silent `SanctuaryDuressVault` decoy cover, and epoch-locked NFC child emergency capsules with 72-hour TEE audit-flush locks.

---

## 2. Physical Anchor Profiles, FEC Codecs & Carriers (`S1`–`S6`)

### 2.1 Dual-Profile Anchor Specification (`physical-anchor-custody.n3` / `.shacl.n3`)

| Property | Profile A: `anchor:Anchor128` | Profile B: `anchor:Anchor92` |
| :--- | :--- | :--- |
| **Use Domain** | Fabrication, CAD/3MF manufacturing & Engineered Twin provenance | High-noise optical, textile, print, archival & live media streams |
| **Identifier Parcel** | 128-bit digest inside 23-byte `CreationTreeAnchor` (with 16-bit `anchor:bomSlot` for `AREF`/`IOVR`) | 92-bit scoped identifier (`12-bit` shard prefix + `80-bit` BLAKE3 digest) inside a 112-bit frame |
| **FEC Codec (`anchor:fecCodec`)** | `RS(64,32)` over $\mathrm{GF}(256)$ | `CA-Polar(256,112)-SCL8` (`#![no_std]`, `< 8 KiB` stack, recovers up to 120/256 scratched slots) |
| **Unified Orientation Sync (`anchor:syncCosetHex`)** | `0xF9AD` (16-chip $D_4$ dihedral rotation/mirror sync polynomial) | `0xF9AD` (16-chip $D_4$ dihedral sync + Luby/RaptorQ fountain tiler for 45% surviving surface recovery) |
| **Shard Routing (`anchor:shardId12Bit`)** | Top 12 bits of `digest_128` (`0..=4095`) | Leading 12-bit routing prefix (`0..=4095`) |
| **Mandatory Carrier** | At least one of `CarrierS1`..`CarrierS6` (`sh:minCount 1`) | Optical / print / textile / Haar DWT (`WCTS-0041`) / EMF stream |

### 2.2 Six Physical Carrier Modalities (`anchor:AnchorCarrier`)

| Carrier | Class IRI | Physical Mechanism |
| :--- | :--- | :--- |
| **S1** | `anchor:CarrierS1` | Digital Mesh / `.10d` `SDFB` (`0x0307`) zero-crossing surface attribution (`0.0 µm` `ProtectedFaceMask`, `FEMC` $\sigma_{\text{vM}} < 0.25\,\sigma_{\text{yield}}$). |
| **S2** | `anchor:CarrierS2` | Directional-finish & layer-step encoding (LayerCode `.3mf` additive manufacturing). |
| **S3** | `anchor:CarrierS3` | Subsurface dielectric voids (AirCode near-infrared optical probing). |
| **S4** | `anchor:CarrierS4` | Micro-facet BRDF glint & differential "Maker's Sundial Crest". |
| **S5** | `anchor:CarrierS5` | Vibro-acoustic mass-neutral TPMS gyroid eigenmode ratios (`.qac`, `WCTS-0018`). |
| **S6** | `anchor:CarrierS6` | Chipless RF / dielectric cavity permittivity notches (`Q42EMF64`, `WCTS-0017`) with fail-closed `.m64` carbon-black gating. |

### 2.3 12-Bit K-Anonymous `mmap` Routing Shards (`kanon_shard.rs`)

Public discovery resolves through read-only, zero-copy `mmap` shard files at `/public/shards/{000..fff}.q42` (`KANON_SHARD_PATH_LEN = 22`), strictly **outside** the mutable 42 MiB Prolog Sentinel arena:

- **Binary Format (`KANON_SHARD_MAGIC = b"Q42KSH01"`, `KANON_SHARD_VERSION = 1`):** 64-byte cache-line-aligned header (`KANON_SHARD_HEADER_BYTES = 64`) followed by sorted 64-byte fixed entries (`KANON_SHARD_ENTRY_BYTES = 64`), verified via CRC-32C.
- **Entry Kinds:** `0` (`DummyDecoyPadding`), `1` (`Anchor128`), `2` (`Anchor92`, left-aligned into 12 bytes with 4 trailing zero bytes enforced fail-closed).
- **K-Anonymity Guarantee (`anchor:KAnonShardVolumeShape`):** Every shard **MUST** maintain `anchor:kAnonMinCardinality >= 1024` (`KANON_MIN_ANONYMITY_SET = 1024`) via deterministic decoy padding (`Q42KSH01-DECOY-V1`), lexicographic sorting (`KANON_FLAG_SORTED_LEX`), and constant-time (`subtle`) zero-heap binary search (`assert_zero_alloc`) so querying a shard never leaks which physical item is being resolved.

---

## 3. Six-Stage Custody State Machine & Anti-Hijack Invariants

`custody:CustodyRecord` tracks artifact custody across six ordered states governed by `physical-anchor-custody.shacl.n3` and implemented in `anchor_pqc_bindings/{custody.rs,custody_transitions.rs}`:

| Stage | State IRI | Semantic Posture |
| ---: | :--- | :--- |
| **1** | `custody:Dormant` | Fabricated & minted under QECP-signed `custody:batchMerkleRoot` ($R_{\text{batch}}$); public specs readable, personal routing locked. |
| **2** | `custody:InTransit` | Wholesale carton/pallet UNTP traceability delegation (`custody:cartonSubRoot` $R_{\text{carton}}$). |
| **3** | `custody:RetailStock` | Retail sub-root delegated; pre-purchase product specs and statutory warranty terms visible; 32-byte genesis seed `sk_0_seed` sealed inside retail packaging. |
| **4** | `custody:Active` | Consumer claimed via `custody:PurchaseReceiptCredential` (`RetailStock -> Active`) and bound to natural-person `did:qi`. |
| **5** | `custody:RetailReSealEscrow` | Returned item held under buyer co-signed `custody:CustodyRelinquish` (`Active -> RetailReSealEscrow`). |
| **6** | `custody:BearerClaimable` | Released via `custody:CustodyTransferCredential` for P2P resale, gift, or op-shop rebind into a new `Active` controller. |

### Mandatory Cryptographic Transition Rules

1. **Checkout Privacy Airlock (`PurchaseReceiptCredentialShape`):** Point-of-Sale signs a `QECP` credential (`QECP_DOMAIN_POS_RECEIPT`) strictly over the **outer salted commitment** $c_i = \mathrm{BLAKE3}(\mathrm{Anchor}_i \parallel \mathrm{salt}_i)$ (`ANCHOR_POS_COMMIT_DOMAIN`), never learning the buyer's personal `did:qi`. After checkout, the buyer unwraps the physical 32-byte `GenesisSeed32` (`sk_0_seed`, `sealedSeedProvisioned = true`) and rotates control to a local `pk_1` (`QECP_DOMAIN_GENESIS_ROTATE` / `QECP_DOMAIN_BUYER_CLAIM`).
2. **Stage 5 Anti-Hijack Retail Return (`RetailReturnRelinquishShape`):** Returning an item **MUST** present a buyer co-signed `QECP` `CustodyRelinquish` (`QECP_DOMAIN_CUSTODY_RELINQUISH`) transitioning `Active -> RetailReSealEscrow` **and** provision a fresh replacement sealed seed `sk_0_seed'` (`replacementSeedProvisioned = true`, `QECP_DOMAIN_RETAIL_RESEAL`), preventing "buy-claim-return" shelf hijacking against subsequent buyers.
3. **Stage 6 Clean P2P Transfer (`CustodyTransferCredentialShape`):** Transfers (`QECP_DOMAIN_P2P_TRANSFER`) **MUST** assert `custody:priorEndpointsWiped = true` so prior owner payment, AR, and notification endpoints are cleanly purged.

---

## 4. ACL Section 100(4) Receipts & UNTP Digital Product Passports

`custody:AclSection100ReceiptShape` binds private statutory Australian Consumer Law s 100(4) receipts locally inside WellFair to a `untp:DigitalProductPassport`:

- **Mandatory Receipt Fields:** `custody:supplierName`, `custody:supplierAbnOrIdentifier`, `custody:supplyDate` (`xsd:dateTime`), `custody:productOrServiceDescription`, and `[1..*]` `custody:linkedUntpPassport`.
- **Zero-Telemetry Recall & Price-Blinded Gift Vouchers (`anchor_pqc_bindings/warranty_sd.rs`):** `PqSdAclWarrantyDiscloser` issues Merkle-salted `crypto::pq_sd` (`WCTS-0030`) presentations proving `(supply_date, supplier_abn, batch_id)` for warranty service or safety recall checks while cryptographically blinding `considerationPaid` (`price_paid_cents`) whenever `custody:priceBlindedGiftVoucher = true`.

---

## 5. Non-Surveillance Natural-Order Biometrics & Cancelable `BioSeal`

Governed by `core-ontologies/natural-order-biometrics.shacl.n3` and enforced in `anchor_pqc_bindings/bioseal.rs`:

### 5.1 Jurisprudential Partitioning (RDFS + SHACL — Never OWL on Living Persons)

1. **`bio:NaturalPersonShape` (UDHR Arts. 1 & 6, ICCPR Art. 16):** A living `bio:NaturalPerson` **MUST NOT** be typed as `owl:Thing`, `poiesis:PhysicalArtifact`, or `poiesis:TransferableCommodity`, and **MUST** have `sh:maxCount 0` for `poiesis:commercialOwner` and `poiesis:vendorIssuer`.
2. **`wellfair:InalienableBiometricShape` (UDHR Art. 3, ICCPR Art. 17, CRC Art. 8):** A `wellfair:BiometricEndowment` **MUST** link `[1..1]` via `wellfair:inherentToPerson` to a `bio:NaturalPerson`, **MUST NOT** be typed as `owl:Thing`/`PhysicalArtifact`/`TransferableCommodity`, **MUST NOT** carry `vendorIssuer` or `commercialOwner`, and **MUST** enforce `wellfair:rawTemplateExportPermitted = false`.

### 5.2 Cancelable `BioSeal` Projection Contract (`wellfair:BioSealProjectionShape`)

Every `wellfair:BioSealProjection` **MUST** satisfy all of the following fail-closed SHACL and Rust binding invariants:

- `wellfair:derivedFromEndowment` `[1..1]` referencing a `wellfair:BiometricEndowment`;
- `wellfair:boundToControllerDid` `[1..1]` matching `^did:qi:z[1-9A-HJ-NP-Za-km-z]+$` (`WCTS-0003`);
- `wellfair:relationshipMorphSalt` `[1..1]` per-relationship / per-context secret salt guaranteeing cross-context unlinkability and instant revocation;
- `wellfair:cancelableStandard = "ISO/IEC 24745"` and `wellfair:projectionScheme = "LWE-FuzzyExtractor"`;
- `wellfair:biosenseConsentActive = true` (fail-closed active consent);
- `wellfair:rawTemplateExportPermitted = false` (`RawTemplateExportForbidden` guard — raw biological measurements stay strictly in volatile Sanctuary memory with RAII zeroization and are **NEVER** persisted externally or sent over any network);
- `poiesis:vendorIssuer` `sh:maxCount 0` (Sanctuary-custodied by the natural person or authorized guardian, never vendor-issued).

`QecpBioSealBinder` binds only the cancelable commitment (`r_commit`, `morph_salt` digest, `controller_did:qi`, `context_id`) under `QECP-87`.

### 5.3 Causal Live-Call Anti-Deepfake & Witness Thresholds (`anchor_pqc_bindings/archival.rs`)

Live-call verification combines `< 30 ms` causal `.emf` Live Photon Loop challenge-response (`MAX_CAUSAL_PHOTON_LOOP_MS`), rPPG/PAD liveness (`MIN_RPPG_LIVENESS_PAD_SCORE`), and Profile B (`Anchor92`) stream watermarks, archivable via `SlhDsaArchivalRootSealer` into `.qar` cold vaults (`WCTS-0021`).

---

## 6. Protective Block-Lists, Duress Cover & Child Safeguarding Capsules

### 6.1 `ProtectiveBlockList` & `SanctuaryDuressVault` (`physical-anchor-custody.n3` §4)

- **Hard `acp:deny` Precedence (N3Logic & SHACL):** Whenever `custody:blockListActive = true`, the policy engine **MUST** enforce `custody:acpRulePrecedence = acp:deny`, set `custody:publicAgentFallbackEnabled = false`, and return `custody:GenericArtworkOnly` — a constant-time, byte-identical public artwork response indistinguishable from a logged-out or generic scan, preventing stalker oracle leakage.
- **Silent Duress Cover (`custody:DuressDecoyCoverActive`):** Entering a Decoy PIN activates `SanctuaryDuressVault`, silently freezing active disclosure leases without alerting a coercer.

### 6.2 Epoch-Locked Offline `ChildSafeguardingCapsule` (`anchor_pqc_bindings/hpke_capsule.rs`)

Designed for emergency medical and guardian identification (CRC Arts. 7, 8, 16) carried on an ISO 15693 / NTAG high-memory NFC garment button or inner micro-matrix:

- **Inert to Strangers:** `custody:inertToStrangers = true`; parcel is sealed with RFC 9180 `PQ-HPKE` (`X-Wing` or `ML-KEM-1024` + `ChaCha20Poly1305`) bound via AAD to `(epoch_id, anvil_np64_device_uuid)` within `<= 4,096`-byte garment-button framing (`NFC_FRAME_MAGIC`, `NFC_BUTTON_MAX_BYTES`).
- **Parental/Guardian Quorum:** Requires `custody:parentalQuorumPolicy` (e.g., `1-of-2` or `2-of-2` parent/guardian `did:qi` in WellFair) and a short-lived `custody:epochSubkeyId` sealed inside an accredited responder TEE.
- **72-Hour Audit Flush Lock (`DelayedStoreAndForwardAuditTokenShape`):** Every offline responder unseal emits a TEE co-signed `DelayedStoreAndForwardAuditToken`. If `custody:unflushedAuditAgeHours > 72` after network reconnection, the Anvil `NP64` (`WCTS-0040`) monotonic lock **MUST** refuse subsequent epoch unsealing (`teeEpochUnsealAllowed = false`) until guardian audit tokens are flushed.

---

## 7. Two-Pathway `PC-PAYDOWN-1.0` License Record Bridge

`physical-anchor-custody.shacl.n3` §6 enforces the non-fabricated-debt boundary shared with `WCTS-0031`:

- **`custody:PathwayAAcceptedContract`:** Requires non-empty `custody:affirmativeAcceptanceRecord` (`minLength 4`) and `custody:commercialFeeScheduleAccepted = true` before asserting any commercial recoupment obligation.
- **`custody:PathwayBNonLicenseeNotice`:** N3Logic and SHACL **MUST** enforce `custody:contractualDebtAsserted = false`, `custody:affirmativeAcceptanceRecord` `sh:maxCount 0`, and `custody:statutoryNoticeReserved = true` (reserving statutory copyright and moral rights under UDHR Art. 27(2) / ICESCR Art. 15(1)(c) without fabricating contractual debt).

---

## 8. v1.9 Canonical Namespace Bridge (`https://ns.civics.au/*`)

To maintain wire parity with existing `.q42` ontology volumes while converging onto `WCTS-0002`, implementations **MUST** bridge legacy prefixes via directional RDFS `rdfs:subClassOf` / `rdfs:subPropertyOf` or `skos:closeMatch` (never `owl:sameAs`):

| Legacy Prefix (`.n3` v0.5.1) | Legacy Namespace IRI | Canonical v1.9 Target Namespace |
| :--- | :--- | :--- |
| `anchor:` | `https://ns.webcivics.net/physical-anchor#` | `https://ns.civics.au/qualiadb/physical-anchor#` |
| `custody:` | `https://ns.webcivics.net/custody#` | `https://ns.civics.au/qualiadb/custody#` |
| `wellfair:` | `https://ns.webcivics.net/wellfair#` | `https://ns.civics.au/wellfair#` |
| `bio:` | `https://ns.webcivics.net/biosphere#` | `https://ns.civics.au/biosphere#` |
| `poiesis:` | `https://ns.webcivics.net/poiesis#` | `https://ns.civics.au/poiesis#` |
| `hr:` | `https://ns.webcivics.net/human-rights#` | `https://ns.civics.au/human-rights#` |

---

## 9. Conformance Checklist

A conformant implementation **MUST** pass:
1. All SHACL shapes in `physical-anchor-custody.shacl.n3` and `natural-order-biometrics.shacl.n3` (zero `owl:Thing` on `NaturalPerson`/`BiometricEndowment`/`BioSealProjection`; zero `rawTemplateExportPermitted = true`).
2. `KAnonShardView` zero-copy `mmap` validation (`Q42KSH01`, `k >= 1,024`, CRC-32C, constant-time lookup, zero heap allocation).
3. Complete 6-stage custody transition tests including Stage 4 blinded `c_i` airlock, Stage 5 `CustodyRelinquish` replacement-seed enforcement, and Stage 6 endpoint wipe.
4. `HpkePqChildCapsuleSealer` `<= 4,096` B NFC framing, AAD `(epoch_id, anvil_np64_device_uuid)` binding, and 72-hour audit-flush lock enforcement.
5. `PqSdAclWarrantyDiscloser` selective disclosure proving ACL s 100(4) warranty facts while blinding purchase price.
