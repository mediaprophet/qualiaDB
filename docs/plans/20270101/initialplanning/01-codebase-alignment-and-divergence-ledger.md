# `01` — Codebase Alignment & Divergence Ledger (`DEC-01`–`DEC-08`)

**Copyright (c) 2026–2027 Timothy Charles Holborn.** Licensed under Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`), transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Article 27(2) and ICESCR Article 15(1)(c)).

This ledger resolves every structural mismatch between the externally authored v3.2 specification (which had no repository access) and the real `qualiaDB` / `etalon` / `anvil` / `Aether` / `qap-compiler` / application codebases. **All eight decisions (`DEC-01`–`DEC-08`) are normative for Parts I–VI and the Work Packets in `08`.**

---

## `DEC-01` — 48-Byte `NQuin` Bit-Layout Reconciliation (Preserve `frame_layout.rs`, ADR 0001 & ADR 0008)

### Conflict
v3.2 `§4.3` proposes a brand-new 48-byte `NQuin` bit layout with inline 6-bit ontological stratum tags in `subject[63..58]`, relational family flags in `predicate[63..56]`, and opcodes/trust-tiers/`CRC32C` packed into Word 5 (`parity`). This directly contradicts the **accepted, implemented, test-enforced ABI** across `qualia-core-db`, `vibescript-abi`, `etalon-nquin`, and WASM `3 × v128` SIMD kernels.

### Side-by-Side Comparison

| Word (`u64`) | Real Codebase (`frame_layout.rs`, `lib.rs:1126–1318`, `resolver.rs:46–61`) | Gemini v3.2 `§4.3` Proposal | Collision / Breakage If v3.2 Used |
| :--- | :--- | :--- | :--- |
| **0: `subject`** (`0x00`) | `[63]` `NESTED_BIT_MASK` / `did:q42` MSB; `[0..59]` 60-bit FNV-1a `q_hash` (`0x0FFF_FFFF_FFFF_FFFF`) | `[63..58]` 6-bit Stratum Prefix; `[57..0]` 58-bit hash | Breaks `q_hash()`, `Q42LEX` lookups, `did:q42` `MSB=1` dispatch, and `frame_layout.rs` tag policy. |
| **1: `predicate`** (`0x08`) | `[63]` `DEFEATER_BIT`; `[8..62]` `(path_hash << 8) & PATH_MASK`; `[0..7]` `u8` **`OPCODE_MASK`** (`0x10..0x44+`) | `[63..56]` Relational Family & flags; `[55..0]` `qrel:*` hash | Destroys `DEFEATER_BIT` and removes `predicate[0..7]` opcodes used by `deontic.rs`, `epistemic.rs`, `paraconsistent.rs`, `temporal_ltl.rs`, `SlgArena`, and `ShaclCompiler`. |
| **2: `object`** (`0x10`) | `[63]` `MSB_FLAG` pointer; `[60..62]` closed inline datatype tag (`001`=INT, `010`=DEC, `011`=BOOL, `100`=BLOB, `101`=FLOAT); `[0..59]` value | `MSB=1` target + 6-bit Stratum tag; `MSB=0` inline tags (`001`/`010`/`011`) | Collides with `INLINE_TAG_BLOB` (`100`) and `INLINE_TAG_FLOAT` (`101`, ADR 0008), plus `q_hash` target bits. |
| **3: `context`** (`0x18`) | `[56..63]` sensitivity byte (`PUBLIC=0`, `RESTRICTED=1`, `CLASSIFIED=2`); `[0..55]` 56-bit graph/contract/world hash | Full 64-bit `AuthorityAndInstrumentFrame` hash | Overwrites the sensitivity byte used by `get_sensitivity_byte()` / Sanctuary magnet gates. |
| **4: `metadata`** (`0x20`) | Role-keyed overlay: `[60..63]` `quin_type` nibble (`[61..62]` `PermissiveRoutingLane`); `[56..59]` ODRL sensitivity tier; `[50..59]` per-modality flags; `[32..60]` Tensor10D bake clock; `[0..31]` Lamport / expiry-u32 / `f32` truth degree | Full 64-bit `TAI64N` / epoch | Clobbers `PermissiveRoutingLane`, ODRL sensitivity, modality flags, and `f32` truth degree! *(Note: `AGENTS.md:114` still has stale comment putting Lamport at `[32..60]`; `lib.rs:1178,1264` puts Lamport in `[0..31]`.)* |
| **5: `parity`** (`0x28`) | Full 64-bit 5-field XOR ECC: `s ^ p ^ o ^ c ^ m` (`align(16)`) | Opcodes `[0..7]`, Braid tier `[8..15]`, flags `[16..31]`, `CRC32C` `[32..63]` | Breaks `NQuin::verify_ecc_parity()`, `NQuin48::verify_parity()`, `etalon_nquin::NQuinWire`, and `q42` SuperBlock checksums. |

### Normative Decision (`DEC-01`)
1. **Keep `NQuin` (`align(16)`, 48B) and `foundation/frame_layout.rs` 100% intact.** Never steal hash bits or repurpose `parity` for opcodes or metadata.
2. **Realize `STRAT-1..6` O(1) disjointness without modifying `NQuin`:**
   - Encode stratum classes via **`Q42LEX` v4 page-local namespace IDs** (ADR 0015, e.g., `qdb:NaturalPerson`, `qauth:PersonalConstellationDevice`, `qdb:SoftwareAgent`, `qdb:PersonaFicta`, `qinst:SemanticInstrument`, `poiesis:PhysicalArtifact`).
   - Maintain an in-arena **indexed `StratumBitset` side-table** keyed by `QuinIndex` / interned subject slot (3 bits per slot → 344 KiB for `MAX_SLOTS = 917,504` inside cold/index RAM, zero bits stolen from `NQuin`), enabling true O(1) stratum mismatch traps in `SLG-VM` alongside existing `check_personhood_category_error` (`governance/webizen/agreement.rs:112`).
3. **Keep `0x10..0x44` modality opcodes in `predicate[0..7]`** via `frame_layout::pack_predicate(opcode, path_hash, defeater)`. Audit and role-gate the existing `0x50–0x5C` / `0x70–0x7F` overlaps via `metadata[60..63]` `quin_type` before adding any new opcodes.
4. **Store `AuthorityAndInstrumentFrame` (delegation chain + `SemanticInstrument` + 9-facet `ContextFurnishingFrame` + `COMP-01..07`) in `context[0..55]`** (56-bit hash into an immutable frame table indexed in `.q42`), keeping `context[56..63]` for sensitivity class.
5. **Store full 64-bit `TAI64N` / bitemporal valid-time + transaction-time horizons** in the existing PROV-O bitemporal overlay (`query/temporal_graph.rs`) and frame table — never overwrite `metadata[32..63]` on role-keyed Quins.
6. **Reconcile 5-field XOR parity everywhere** (Phase 0 fix, see [`00`](./00-application-readiness-and-baseline-bootstrap.md) §1.4) and resolve `vibescript_abi::identity::q_hash` (64-bit) vs `qualia_core_db::q_hash` (60-bit). Also record `query/resolver.rs:56` (`TAG_EMBEDDED = 0b001<<60` overlapping `INLINE_TAG_INTEGER`) and `:59` (`TAG_WEBIZEN = 0b1000<<60` overlapping `MSB_FLAG`) for cleanup when touching `resolver.rs`.

---

## `DEC-02` — Crate & Repository Topology Reconciliation (`main` vs. `0.0.41.8` vs. ADR 0001)

`qualiaDB` evolved rapidly across branches: `0.0.40-dev` had 27 crates, `main` (`51d1521`) has **31 active crates**, `0.0.41.7` (`8777d2e`) has **58 crates**, and **`0.0.41.9`** (branched from `0.0.41.8` @ `95ed2982`, Wave 3 SCC extraction) has **78 workspace crates** with **`0` non-trivial normal-dep SCCs** (peak `qualia-core-db` compile RSS `5.933 GiB`). Many crates that v3.2 speaks of as hypothetical *already exist on `0.0.41.9` / `0.0.41.8`*!

| v3.2 Spec Target Name | Exists on `main` (`51d1521`)? | Exists on `0.0.41.9` (from `0.0.41.8`)? | Actual Role / Existing Files & Normative Plan |
| :--- | :--- | :--- | :--- |
| **`qualia-authority`** | No (in-tree `net/qdnf/authority`, `poet_host/native_authority`, etc.) | **YES** (`crates/qualia-authority`, `#![no_std]`, `#![forbid(unsafe_code)]`) | Currently owns `attestation.rs`, `bods.rs`, `ubo.rs` (`EntityKind`, `GovernanceTopology`, `AuthorityRole`, `BODS v0.4`). **Extend** with `braid.rs`, `sheaf_eval.rs`, `presence.rs`, `correlation.rs` — do NOT overwrite! |
| **`qualia-vault`** | No (in-tree `identity/key_vault.rs`, `crypto/sanctuary_*`, `client-core/wellfair/vault*`) | **YES** (`crates/qualia-vault`, `#![no_std]`) | Currently owns `abi.rs` (`LeU128`, `ML_DSA_65_*`, `ML_KEM_768_*`, `DOMAIN_MASK_*`), `cbor.rs`, `kdf.rs`, `rln.rs`, `rln_zk.rs`, `rln_zk_circuit.rs` (24-round Poseidon-M31 RLN-ZK), `voucher.rs`. **Extend** with `compartments.rs`, `cold_capsule.rs`, `rem_zero_dev.rs`, `shake_keyring.rs`. |
| **`qualia-authz`** | No (in-tree `deontic_logic.rs`, `governance/consent_contract.rs`) | **NO** | **CREATE** new `#![no_std]` crate `crates/qualia-authz` depending downward on `{qualia-vault, qualia-authority}` only (**preserving `0` workspace crate SCCs** per ADR 0001 & Wave 3 SCC report). Owns `ModalAuthzDecision64`, `ProximitySafetyVeil`, `AgentCharterAndVolition64`, `BoundedRefusalRationale64`, Seven-Gate evaluator adapter, and `qext:BehavioralPlatformGovernance`. |
| **`qualia-slg-vm`** | No (in-tree `governance/webizen/*`, `modalities/logic/*`) | No (still in `qualia-core-db`) | **Do NOT extract prematurely.** Keep canonical 42 MiB `SlgArena` and `VmFrame` inside `qualia-core-db/src/governance/webizen/` with clean trait boundary into `qualia-authz`. |
| **`qualia-license`** | No (in-tree `domain_licence/*`, `mediaprophet/license`) | **YES** (`crates/qualia-license`) | Owns `credential.rs`, `quorum_cert.rs`, `recoupment.rs`. **Extend** with Class `A–E` fee-switching policy bindings (`PC-PAYDOWN-1.0`). *(Also note `qualia-domain-licence` exists on `0.0.41.8` — consolidate cleanly.)* |
| **`qualia-qdnf`** | No (in-tree `net/qdnf/*`, `crates/qualia-peer`) | **YES** (`crates/qualia-qdnf`) | Owns `partition.rs`, `quic_pulse.rs`, `radix256.rs`, `radix_wire.rs`, `session.rs`, `tick.rs` (plus `qualia-qdnf-types`, `qualia-carriage`). **Extend** with `Q_Sanct` egress filter & `0x42` tariff hook. |
| **`qualia-juris`** | No (in-tree `governance/law_packages.rs`, `modalities/jural.rs`) | **YES** (`crates/qualia-juris`) | Owns `biosecurity.rs`, `merkle_exclusion.rs`. **Extend** with `3P-COURT` proportionality/Merkle-redaction gate, Geneva IHL carve-outs, and `HR01..HR12` treaty pipeline bridge (`semantic_instruments`). |
| **`qualia-pouw`** / **`qualia-bio-pouw`** / **`qualia-pouw-guilds`** | No | **YES** (`0.0.41.8`) | Owns Plonky3 `0.8.0` `Mersenne31` `CirclePcs` STARK (`fri.rs`, `fri_verify.rs`, `stark_m31.rs`), `scheduler.rs`, `HDC1` Zero-PHI bio-PoUW, NUMS `FOUNDING_STEWARD_PK_DIGESTS`. **Reuse** `stark_m31` directly for `Q-SPARQL-MM`! |
| **`qualia-snow`** | No | **YES** (`0.0.41.8`) | Owns `attestation.rs`, `dag_arena.rs`, `radix_sync.rs`. Upgrade poll session keys to `BLAKE3-MAC` (`DEC-04`). |
| **`qualia-utxo`** / **`qualia-fx-bridge`** | No | **YES** (`0.0.41.8`) | Owns `cashvm*.rs`, `frost_dkg.rs`, `frost_musig.rs` (BIP-327 `MuSig2`, 83B `QL42` anchor). Quarantine `k256`/`frost` behind `legacy-ext-utxo-ecc` (`DEC-04`). |
| **`qualia-currency`**, **`qualia-broker`**, **`qualia-tax`**, **`qualia-tax-vault`**, **`qualia-esg`**, **`qualia-compliance`**, **`hmc-kit`** | No | **YES** (`0.0.41.8`) | Already implemented as standalone crates (`max_flow.rs`, `auction.rs`, `instrument_compiler.rs`, `merkle.rs`, etc.). **Reuse & wire to Braid assessments** — do not rewrite! |
| **`webizen-desktop`** | Decoupled repo | Superseded | Legacy Tauri v2 reference repo (`mediaprophet/webizen-desktop`). **Target native shell = `mediaprophet/webizen-os-shell` (`webizen-os-shell` + `webizen-hostd`).** |
| **`webizen-navigator`** | N/A | **In `webizen-browser`** | **`mediaprophet/webizen-browser` (`dual-stack-native-v1`)** = 11-crate + 1-worker Aether Native 3D/2D dual-stack browser (`webizen-browser-app` + `chora-2d-worker`). |
| **`webizen-mobile`** | `qualia-mobile-harness` | Profile + harness | Build as `webizen-native-mobile-debian` / Android 16 AVF profile across `qualia-mobile-harness`, `wellfair/mobile`, `poet/mobile-wasm`, and `webizen-os-shell`. |
| **`webizen-host`**, **`Solid-CSS-Databox`** | Separate repos | Separate repos | `mediaprophet/webizen-host` (10 crates incl. `AnchorDataboxBridge`) + `WebCivics/WebCivics-Databox` / `mediaprophet/Solid-CSS-Databox` + `qualia-solid-bridge`. |

---

## `DEC-03` — Audit & Corrections of All Eight `#[repr(C, align(8))]` Binary Structs

All eight structs from v3.2 must **reuse `qualia_vault::LeU128`** (`crates/qualia-vault/src/abi.rs:64`) instead of redefining duplicate `LeU128` wrappers. Two defects found during byte-layout auditing are corrected normatively below:

### 3.1 Summary Verification Table

| Struct | Size / Align | Source Lines | Audit Status | Action |
| :--- | :--- | :--- | :--- | :--- |
| **`AuthBraidAssessment`** | **128 B / align 8** | `662–681` | **BUG FOUND** | `active_identifier_mask: u32` only addresses **32 bits (`0..=31`)**, **overflowing on `ID-33`!** Apply corrected layout below (`u64` mask + `u16`/`i16` bps fields = exact 128 B). |
| **`CommonsSocialEnvelope64`** | **64 B / align 8** | `1876–1891` | **POLICY FIX** | Comment labels `bcp47_language_code: [u8; 8]` as `"ASCII"`. Change contract & validator to **null-padded UTF-8** BCP-47 / Austlang tag per No-ASCII policy. |
| **`PhoneticLikenessFrame64`** | 64 B / align 8 | `513–530` | Layout OK (`0x00..0x40`) | Verify `.hmc` stream `0x28` does not collide with `VibeCrestMetaBlock` (`0x20`/`0x21`). Place in `hmc-kit` / `qualia-audio`. |
| **`PersistentPresenceState64`** | 64 B / align 8 | `594–614` | Layout OK (`0x00..0x40`) | Add explicit `Zeroize` drop + `mlock` wrapper inside `qualia-authority::presence`. |
| **`ModalAuthzDecision64`** | 64 B / align 8 | `882–901` | Layout OK (`0x00..0x40`) | Place in `qualia-authz`. Zero-check `reserved_pad: [u8; 6]` on decode. |
| **`AgentCharterAndVolition64`** | 64 B / align 8 | `1220–1238` | Layout OK (`0x00..0x40`) | Place in `qualia-authz`. Zero-check `reserved_pad: [u8; 6]`. |
| **`SemanticInstrumentManifest64`** | 64 B / align 8 | `1334–1350` | Layout OK (`0x00..0x40`) | Place in `qualia-core-db::semantic_instruments` / `qualia-juris` as the fixed-size header bridging `InstrumentManifest` (`SI-01..12`). |
| **`BoundedRefusalRationale64`** | 64 B / align 8 | `1556–1574` | Layout OK (`0x00..0x40`) | Place in `qualia-authz`. Enforce deterministic zeroing of fields above `applied_disclosure_level` before MAC-64 computation. |

### 3.2 Corrected `AuthBraidAssessment` (`128 B`, `align(8)`, Zero Implicit Padding)

Since every basis-point confidence value fits in `0..=10_000` (`u16` max `65,535`) and `net_correlation_modifier_bps` fits in `-10_000..=+10_000` (`i16` range `-32,768..=+32,767`), narrowing those six fields from 32-bit to 16-bit recovers **12 bytes** — accommodating `active_identifier_mask: u64` (`ID-01..ID-64` headroom!), explicit `env_realm_and_posture`, and `crypto_suite_and_tier`:

```rust
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AuthBraidAssessment {
    pub braid_commitments_root: [u8; 32],   // 0x00..0x20: BLAKE3 Merkle root of blinded receipts
    pub realm_pairwise_did_qhash: u64,      // 0x20..0x28: Domain-scoped 60-bit q_hash token
    pub window_epoch_ns: u64,               // 0x28..0x30: Attestation window timestamp (monotonic / TAI)
    pub active_identifier_mask: u64,        // 0x30..0x38: Bitmask of ID-01..ID-64 (fixes u32 ID-33 overflow!)
    pub window_ttl_ms: u16,                 // 0x38..0x3A: Decay horizon in ms (up to 65,535 ms)
    pub runtime_and_impairment_flags: u16,  // 0x3A..0x3C: Bits 0..3: Mode M1..M4/M4W; Bits 4..15: Anvil/a11y flags
    pub bel_endpoint_custody_bps: u16,      // 0x3C..0x3E: 0..=10_000 endpoint/device custody
    pub bel_natural_bps: u16,               // 0x3E..0x40: 0..=10_000 live NaturalPerson
    pub bel_non_natural_bps: u16,           // 0x40..0x42: 0..=10_000 AutomatedSoftwareAgent / farm
    pub bel_intended_principal_bps: u16,    // 0x42..0x44: 0..=10_000 intended human custodian
    pub bel_anomaly_or_coercion_bps: u16,   // 0x44..0x46: 0..=10_000 conflict/relay/duress/impersonation
    pub net_correlation_modifier_bps: i16,  // 0x46..0x48: Signed adjustment (-10_000..=+10_000)
    pub env_realm_and_posture: u16,         // 0x48..0x4A: EnvRealm (6 variants) + Shield + Posture P0..P2
    pub crypto_suite_and_tier: u16,         // 0x4A..0x4C: 4-bit crypto_suite_id (L3/CNSA2-L5) + T0..T4 + Class A..E
    pub reserved_pad: [u8; 4],              // 0x4C..0x50: Explicit zeroed alignment padding
    pub org_or_role_vc_digest: [u8; 32],    // 0x50..0x70: All-zero for Class A; BLAKE3 of VC 2.0 otherwise
    pub rln_or_compartment_scope: LeU128,   // 0x70..0x80: M31 RLN nullifier share OR scoped retrieval token
}

const _: () = assert!(core::mem::size_of::<AuthBraidAssessment>() == 128);
const _: () = assert!(core::mem::align_of::<AuthBraidAssessment>() == 8);
```

*(Also note: v3.2 `§11.4` line 668 commented `window_ttl_ms` as `"in seconds/ticks"` — standardize strictly on **milliseconds** or rename if seconds are required.)*

---

## `DEC-04` — Post-Quantum & Zero-ECC Migration Alignment

| Cryptographic Surface | Current Codebase State | Normative Cutover Decision |
| :--- | :--- | :--- |
| **`QECP` Signing (`qap-compiler` & `qualiaDB`)** | `qap-compiler/crates/qap-format-core/src/qecp.rs`: **Strictly dual hybrid** `Ed25519MlDsa87` (`0x01`) and `Ed25519MlDsa65` (`0x02`). No pure-PQC suite yet. `qualiaDB` `main` compiles only `ml-dsa-65` (`0.0.41.8` supports `ml-dsa-44/65/87` + `SLH-DSA`). | **Add `QECP v2` suites** in Phase Alpha: `0x03 = MlDsa87SlhDsaShake128f` (CNSA 2.0 + FIPS 205 root/package/archive manifests) and `0x04 = MlDsa65Pure` (high-rate session keys). Keep `0x01`/`0x02` for **read-only historical verification** after Phase Gamma. |
| **ZKPs (`Q-SPARQL-MM`, `RLN`, `DeonticAccessCircuit`)** | `qualiaDB` `main` uses **Arkworks Groth16 over pairing-based `BLS12-381`** (`zk-culling`, default on). `0.0.41.8` **already adds Plonky3 `0.8.0` `Mersenne31` `CirclePcs` STARKs** (`qualia-pouw/src/{fri.rs, stark_m31.rs}`) and 24-round Poseidon-M31 `RLN-ZK` (`qualia-vault`). | **Prohibit `BLS12-381` Groth16 and `BBS+` for all new credentials/proofs.** Route `Q-SPARQL-MM`, `pq_sd`, and `L5` refusal proofs exclusively through `Plonky3 M31 FRI zk-STARKs` + salted `BLAKE3` Merkle trees (`crypto::pq_sd`). Retain `zk-culling` only behind legacy read feature until Phase Gamma. |
| **KDF / Hash (`SHAKE-256` vs. `BLAKE3` / `SHA-384`)** | `qualiaDB` uses `BLAKE3`, `SHA-256`, `SHA-384`, `SHA3-256/512` — **zero `Shake256` usages currently** in `crates/`. | Add pure-Rust `sha3::Shake256` in `qualia-vault::kdf` (Phase Alpha) for v3.2 §12.1 domain-separated sub-tree derivation, while retaining `BLAKE3-keyed` MAC/Merkle and `SHA-384` (CNSA 2.0) where already deployed. |
| **External L1 Chains & `qualia-utxo`** | `qualia-utxo` (`0.0.41.8`) has `frost_dkg.rs` & `frost_musig.rs` (BIP-327 `MuSig2` / `secp256k1`). | Quarantine `k256` / `frost-secp256k1-tr` strictly behind `#[cfg(feature = "legacy-ext-utxo-ecc")]`. Native/cooperative/wCBDC rails sign exclusively with `ML-DSA-65/87`. |
| **Legacy-Web TLS (`chora-engine`)** | `chora/AGENTS.md` uses `X25519MLKEM768` hybrid TLS 1.3 for external HTTPS sites. | Keep `X25519MLKEM768` **isolated strictly inside the external old-web engine boundary** for browser interoperability with pre-PQC public websites. Internal QDNF (`qualia-qdnf`) uses pure `ML-KEM-768/1024` + `BLAKE3-MAC` `pulse` polling. |

---

## `DEC-05` — Hardware Profile Nomenclature De-Collision (`AnvilHwProfile::H0..H5`)

v3.2 accidentally **inverts** the existing `anvil-gpu` tier scale:

- **Existing Code (`anvil/crates/anvil-gpu` & `WIP/README.md`):** **`H0` = highest-capability Desktop Ray-Query/CoopMat Vulkan**, `H1` = Standard Compute, `H2` = WebGPU Core, `H3` = Mobile WebGPU Compat, `H4` = Mobile WebGL2, **`H5` = CPU Differential Oracle** (`H6` = multi-display topology).
- **Gemini v3.2 Prose:** Uses `H0` = bare browser WASM, `H1` = mobile, `H2–H4` = workstation/desktop.

**Normative Decision (`DEC-05`):** **Never change `AnvilHwProfile::H0..H5` in code.** In all v3.2-derived schemas, APIs, and docs, use **`SanctuaryEndpointClass`** for sensor/enclave custody posture:
- `E0_WebOrBareCli` (was v3.2 "H0" browser/CLI)
- `E1_PocketMobile` (was v3.2 "H1" smartphone / wearable)
- `E2_StandardWorkstation` (was v3.2 "H2" laptop with webcam/mic)
- `E3_AttestedEnclaveNode` (was v3.2 "H3" TPM/AVF pKVM attested node)
- `E4_MultiDeviceConstellation` (was v3.2 "H4" paired desktop + phone + wearable UWB/IMU sheaf)

Pair `SanctuaryEndpointClass::{E0..E4}` orthogonally with `RuntimeMode::{M1_ServerNode, M2_DelegatedAgent, M3_PublicWeb, M4_SanctuaryLocal, M4W_WalletlessTerminalZkp}` and `AnvilHwProfile::{H0..H5}`.

---

## `DEC-06` — Portable `.qap` Application Projections (ADR 0012 / ADR 0013 Alignment)

`qualiaDB` ADR 0012 & ADR 0013 establish **one portable application manifest contract** (`qualia-app-contract` + `qap-compiler` `qap.q42.yaml` / `qap_manifest.cborld`), projected across Poet manifolds, focused mini-apps, and `webizen-os-shell` launch descriptors.

Rather than spawning 13 separate standalone Rust binaries for v3.2's named `.qap` packages, map them cleanly onto existing workspaces + modular `.qap` cartridges:

| v3.2 `.qap` Name | Stratum | Owning Repo / Host Surface | Packaging Form |
| :--- | :---: | :--- | :--- |
| `poet.qap` | S4 | `poet` (`poet-aether-ui`) | Primary `.qap` + native app |
| `wellfair.qap` | S3 | `wellfair` (`wellfair-aether-ui`) | Primary `.qap` + native app |
| `collab-fairness.qap` | S4 | `cooperative-projects` (`coop-projects-native` / `coop-aether-ui`) | Projection/alias of `cooperative-projects.qap` |
| `ledger-commons.qap` | S5 | `cooperative-projects` (`coop-ledger`) + `qualia-currency`/`qualia-tax`/`qualia-broker` | `.qap` dashboard module inside `webizen-os-shell` & `cooperative-projects` |
| `community-grounds.qap`, `broker-rfq.qap` | S5 | `cooperative-projects` + `qualia-broker` + `webizen-host` | `.qap` cartridges hosted in `webizen-os-shell` |
| `social-circles.qap`, `pulse-chat.qap`, `commons-agora.qap`, `commons-forge.qap`, `polyglot-commons.qap` | S2 | `webizen-os-shell` + `qualia-qdnf` + `coop-wallet-directory-chat` + `poet` (`Q42LEX` v4 Studio) | Modular S2 `.qap` cartridges sharing one `APP-SOC` UI kit (no duplicate chat/directory stacks!) |
| `civic-kiosk.qap` | S1 / M4-W | `wellfair` / `webizen-os-shell` kiosk profile (`iot-display`) | Dedicated `webizen-native-iot-display-debian` `.qap` |

---

## `DEC-07` — `Chora` Three-Way Disambiguation & License Ring-Fence

To prevent license contamination and naming confusion across documents and Cargo graphs:

1. **`Chora` Commons Canvas (Ring B, `CC BY-NC-ND 4.0`):** Spatio-temporal commons canvas concept (`qualia://chora/universe`, Qualia `chora/` module). Not an HTML engine, not MPL-2.0.
2. **Clean-Room `chora/crates/*` (Zero-MPL):** `mediaprophet/chora` branches `clean-room-main` / `wp1-chora-engine-parity`, vendored in `Aether/vendor/chora` (7 crates) and consumed by `Aether/packages/chora-worker` and `webizen-browser/workers/chora-2d-worker` (`E0` leak closure!).
3. **MPL-2.0 Old-Web Engine (`chora-engine` / `WebCivics/chora`):** Servo/SpiderMonkey-derived MPL-2.0 browser engine. Always kept in a **separate directory and OS worker process**, integrated strictly via generic traits/IPC (`aether-chora-bridge-protocol`) with zero `qualia-*`/`webizen-*` dependencies inside the MPL tree.

---

## `DEC-08` — Reconciliation of Trailing Multi-Draft Concatenation (`Lines 2175–2619`)

| Trailing Lines | Action |
| :--- | :--- |
| `2175–2199` (Displaced `HUC` rows) | Four distinct scenarios preserved and renumbered as **`HUC-21`–`HUC-24`** alongside `§21.2`'s `HUC-01..20` in [`06`](./06-part5-vault-resilience-compartments-and-humanitarian-dispatch.md) (Bereavement/Probate 30-day veto + `COMP-07` shred; Journalism/Election quote-splicing; Performer/Elder `ID-33` likeness licensing; Workplace Right-to-Disconnect `0x43`). |
| `2200–2391` (`§8A.3` SHACL/N3) | Folded directly into [`06`](./06-part5-vault-resilience-compartments-and-humanitarian-dispatch.md) as the executable `cml:ContextEnvelope` + `qresp:*` rule listings (fixing the `COMP-02..07` break-glass block and Probate 30-day veto). |
| `2392–2619` (3 earlier `§9/9A/10/11` drafts) | Retired from normative numbering in favor of `§§24–26` (`APP-REQ-01..12`, `NET-REQ-01..07`, `APP-PIPE-01..11`, `WP-AUTH-01..22`, `AC-01..16`). Unique operational detail (`Webizen Navigator` = Plenum 10D + Old-Web Worker; `Poet Multimodal Studio`) folded into [`00`](./00-application-readiness-and-baseline-bootstrap.md) and [`08`](./08-requirements-traceability-and-staged-roadmap.md). |
