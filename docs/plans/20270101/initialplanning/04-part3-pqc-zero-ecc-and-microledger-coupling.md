# `04` — Part III Alignment Spec: Pure-PQC Zero-ECC & Unified Microledger Substrate (§§12–13)

**Copyright (c) 2026–2027 Timothy Charles Holborn.** Licensed under Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`), transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Article 27(2) and ICESCR Article 15(1)(c)).

**Source Coverage:** `sourcedoc` lines `684–744` (`§§12–13`).  
**Governing Decisions:** [`DEC-02` (`0.0.41.8` ledger crates)](./01-codebase-alignment-and-divergence-ledger.md#dec-02--crate--repository-topology-reconciliation-main-vs-00418-vs-adr-0001), [`DEC-04` (Pure-PQC / Zero-ECC cutover)](./01-codebase-alignment-and-divergence-ledger.md#dec-04--post-quantum--zero-ecc-migration-alignment).

---

## 1. §12 — Single-Root Vault Keyring & Microledger Coupling

### 1.1 Domain-Separated `SHAKE-256` Sub-Tree Derivation (Branches `0x00..0x04`)
One `qualia-vault` memory-mapped `.q42` SuperBlock root drives both authentication (`AuthBraidAssessment`) and microledger clearing — eliminating separate "auth system" vs. "crypto wallet" key silos.

> **Codebase Gap Note:** `qualiaDB` currently uses `BLAKE3`, `SHA-256`, `SHA-384`, and `SHA3-256/512` with **zero `Shake256` call sites**. Add `derive_branch_key_shake256(root_seed, branch_tag, context)` inside `crates/qualia-vault/src/kdf.rs` (using `sha3::Shake256`) during Phase Alpha.

| Branch | Purpose | Target `0.0.41.8` Crate(s) & Primitives | Braid Coupling & Guarantee |
| :---: | :--- | :--- | :--- |
| **`0x00`** | Sub-cent QDNF carriage, `.p64`/`.q42` metering & CPC/CPM media | `qualia-vault` (`ScopedVelocityEnvelope`, `voucher.rs` `HybridChannelVoucher` 3,504 B), `qualia-carriage` (`128 B` `QdnfCarriageMicroTick`), `qualia-qdnf` | Pairwise `ML-DSA-65` session keys; double-spend exposes `M31` polynomial `envelope_slash_key` in 2 `M31` field ops without leaking `Sphere::Selfhood`. |
| **`0x01`** | Regional mutual credit & vital unpaid human work | `qualia-currency` (`DualFacetVitalIssuance`, `max_flow.rs`, `validation.rs`, `MAX_24H_WORK_MINUTES = 600`) | Requires high `bel_natural_bps` (Class A + `CB-USRI`); blocks bot farms (`bel_non_natural_bps`) from minting vital-care credits. |
| **`0x02`** | Commercial contracts, blinded multi-broker RFQ & recoupment | `qualia-authority` (`ubo.rs`, `bods.rs`), `qualia-broker` (`auction.rs`, `quote.rs`), `qualia-license` (`recoupment.rs`), `qualia-utxo` (`cashvm*`) | Class C `PersonaFicta` SLG-VM authority trees (`N >= 2` s127 or `N = 1` sole director, acyclically grounded in living UBOs) driving `70/20/10` splits. |
| **`0x03`** | Cooperative reserve, ESG assurance & ring-fenced tax vaults | `qualia-esg`, `qualia-compliance`, `qualia-tax` (`instrument_compiler.rs`), `qualia-tax-vault`, `wellfare-core-q42::fiscal_assistant` (`HDCW`) | `TransactionMicroLedger` (160 B), EnergyTag/65°C AERMP exergy floors, dual-2027 CARF/DCRR (`1 Jan 2027` / `1 Jul 2027`) withholding splits. |
| **`0x04`** | Accessible SIMD PoUW tickets & multi-guild consensus | `qualia-pouw` (`stark_m31.rs`, `fri.rs`), `qualia-bio-pouw` (`HDC1`), `qualia-pouw-guilds` (12 NUMS `FOUNDING_STEWARD_PK_DIGESTS`), `qualia-snow` (`dag_arena.rs`, `radix_sync.rs`) | `Anvil` `NodeProfile64` (`ID-11`) + UBO-grounded voting caps on `QuorumTicket`; Tier-1 PoUW folds 3,309 B `ML-DSA-65` sigs into `BLAKE3` FRI STARKs. |

*(Note: In `qualiaDB/docs/`, "Master Plan v2.2" corresponds operationally to the **QualiaDB v2.5** release crates documented in `WIP/docs/V0.0.41.7-SOTA-WORLD-V25-P64V5-AND-TRACK-C-CLOSURE.md`, where `WP-1`–`WP-22` are already implemented with `MAJOR = 0`!)*

### 1.2 Retiring Legacy `qualia-client-core` Wallet Stubs
- `crates/qualia-client-core/src/wallet/ledger.rs` (NDJSON `IlpDispatch`/`TxBroadcast`/`TokenMint`), `shamir_recovery.rs`, and standalone BIP32/eCash single-key handles are **superseded** by `qualia-vault` + `qualia-authority` Braid sub-trees.
- Keep a thin compatibility shim mapping legacy `Wal` handles to Branch `0x00` `ScopedVelocityEnvelope` through Phase Alpha; remove in Phase Beta once `cooperative-projects` and `wellfair` finish migrating.

---

## 2. §13 — Pure-PQC Zero-ECC Architecture & Pre-Dec 2027 Regulatory Cutover

### 2.1 Cited Regulatory Baselines
- **US NIST (`IR 8547` & Dec 2026 advisory):** Elliptic curves `< 384 bits` (`P-256`, `Ed25519`, `secp256k1`) deprecated immediately and disallowed for new key/sig generation after **31 Dec 2027**; pairing-based curves (`BLS12-381`, `BN254`) flagged *"most vulnerable — mitigate immediately"*.
- **US NSA `CNSA 2.0`:** `ML-KEM-1024`, `ML-DSA-87`, `LMS`/`XMSS`, `AES-256`, `SHA-384`/`SHA-512` starting **1 Jan 2027** (no ECC hybrid required where pure PQC is supported).
- **UK GCHQ / NCSC (Dec 30, 2026):** `ML-KEM-768` + `ML-DSA-65` general defaults; hybrids strictly temporary bridges.
- **Australian ASD (Dec 31, 2026):** Flags `P-256`, `Curve25519`, and pairings as weakened; ISM PQC target end-of-2030.

### 2.2 Five-Surface Residual ECC Audit Reconciled to Real Code

| # | Residual ECC Surface | Real Codebase Location(s) | Normative Pure-PQC Remediation (`DEC-04`) | Cutover Phase |
| :---: | :--- | :--- | :--- | :---: |
| **1** | **Pairing-based `BBS+` & Groth16 `BLS12-381`** | `qualiaDB/crates/qualia-core-db/src/crypto/{bbs_plus.rs, deontic_circuit.rs}` (`ark-groth16` / `ark-bls12-381`, feature `zk-culling` default on!) | **Immediate hard ban for new credentials/proofs.** Use `crypto::pq_sd` (salted `BLAKE3` Merkle selective disclosure + `ML-DSA-65/87`) and `qualia-pouw` Plonky3 `M31` FRI zk-STARKs. Move `zk-culling` off default features in Phase Beta. | **Alpha → Beta** |
| **2** | **`QECP v1` (`Ed25519 + ML-DSA-87/65`) & `qualia-core-db` Ed25519 VCs** | `qap-compiler/crates/qap-format-core/src/qecp.rs` (`Ed25519MlDsa87`, `Ed25519MlDsa65` dual-required); `verifiable_credential.rs`; `domain_licence`; `accountability_ledger.rs`; `license/src/crypto_proof.py` | Add **`QECP v2`** (`0x03 = MlDsa87SlhDsaShake128f`, `0x04 = MlDsa65Pure`). Add `ML-DSA-65/87` verification to `license/src/crypto_proof.py` (or subprocess `qapc`). Keep `QECP v1` strictly **read-only historical verify** after Phase Gamma. | **Alpha → Gamma** |
| **3** | **`qualia-snow` fast `pulse` poll keys** | `qualia-snow/src/attestation.rs`, `qualia-qdnf/src/quic_pulse.rs` | Derive 256-bit pairwise symmetric keys from `ML-KEM-768/1024` QUIC handshakes; authenticate `avapoll`/`avareply` frames via **`BLAKE3-keyed MAC`**. | **Alpha → Beta** |
| **4** | **Internal vault sub-trees & guardian quorums (`k256` / `frost-secp256k1-tr`)** | `qualia-core-db/src/crypto/threshold_pq.rs`, `qualia-client-core/src/shamir_recovery.rs`, `qualia-utxo/src/frost_*.rs` | Strip `k256` and `frost-secp256k1-tr` from `qualia-authority`, `qualia-vault`, `wellfair`, and `qualia-snow`. Use **Shamir / `GF(2^256)` over `ML-KEM-768/1024`** for `REM-SELF`/`3P-PROBATE` and **multi-sig / STARK-folded `ML-DSA`** for `m-of-n` authorization. | **Beta → Gamma** |
| **5** | **External L1 chains (`qualia-utxo`), legacy USB FIDO2 (`ID-12`) & old-web TLS (`chora-engine`)** | `qualia-utxo`, `HybridChannelVoucher.schnorr_sig_64`, `chora/AGENTS.md` (`X25519MLKEM768`) | Quarantine `k256`/`frost` strictly behind `#[cfg(feature = "legacy-ext-utxo-ecc")]`. On native/wCBDC rails, `ml_dsa_65_sig` (3,309 B) is sole mandatory signature (`schnorr_sig_64` = `SHAKE-256` tag or zero). Downgrade legacy `P-256` FIDO2 to local capacitive-touch entropy gate co-signed by host `ML-DSA`. Keep `X25519MLKEM768` strictly inside external `chora-engine` TLS compatibility boundary. | **Gamma** |

### 2.3 Dual Agility Profiles (`crypto_suite_id`, 4-bit header tag)
- **`PQC-General-L3` (Default Personal, Mobile & QDNF Mesh — NCSC / NIST Cat 3):** `ML-KEM-768` + `ML-DSA-65` + `XChaCha20-Poly1305` / `AES-256-GCM` + `BLAKE3` / `SHAKE-256` + `SLH-DSA-SHAKE-128f` + Plonky3 `M31` FRI zk-STARKs.
- **`PQC-CNSA2-L5` (High-Assurance Civic, Judicial, Critical Infra & Long-Horizon `.qar`):** `ML-KEM-1024` + `ML-DSA-87` + `AES-256-GCM` + `SHA-384` / `SHA-512` / `SHAKE-256` + `SLH-DSA-SHAKE-256s` / `LMS SHA-256/192` (for immutable `Anvil` boot manifests).
- **Negotiated cleanly** via `crypto_suite_id` inside `QdnfAuthChallenge`, `.q42` SuperBlock headers, and corrected `AuthBraidAssessment::crypto_suite_and_tier` (`0x4A..0x4C`).

---

## 3. Safe Three-Phase Cutover Alignment (Cross-Reference `08` §4)
1. **Phase Alpha (Immediate, post-Phase 0):** Dual-stack coexistence. Ship `QECP v2` (`0x03`/`0x04`), `Shake256` KDF, `BLAKE3-MAC` `pulse`, and `Plonky3 M31` `Q-SPARQL-MM` alongside existing `v1` verifiers. Zero developer lockout.
2. **Phase Beta (Mid-2027):** Default pure-PQC for **all newly created** vaults, keys, `.qap`s, and sessions. Demote `zk-culling` (`BLS12-381`), `Ed25519`, `secp256k1`, and `P-256` to read-only verification / quarantined adapter features. Retire `qualia-client-core` `Wal` shim.
3. **Phase Gamma (Prior to 31 Dec 2027):** Hard-disable classical ECC key/signature generation across internal crates (`compile_error!` guard if accidentally enabled without `legacy-ext-utxo-ecc` / `chora-legacy-tls`).
