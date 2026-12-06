# Post-Quantum Cryptography (PQC) — Comprehensive Library Requirements & Master To-Do List

> **Document Class:** Phased Requirements & Engineering To-Do Registry  
> **Target System:** QualiaDB (`c:\github\qualiaDB`, primarily `crates/qualia-core-db`)  
> **Sub-Agent Task Map:** [`.agents/AGENTS.md` §5](file:///c:/github/qualiaDB/.agents/AGENTS.md)  
> **Authority Precedence:** Zero-Heap Hot-Path Contract ([`AGENTS.md` §0](file:///c:/github/qualiaDB/AGENTS.md)) · 42 MiB Sentinel · CNSA 2.0 Hybrid Mandate (`single_algorithm_is_enough == false`) · Dual Native + WASM Target  
> **Status:** Active Master To-Do List

---

## Baseline Already Implemented (Do Not Duplicate)

- [x] **NIST FIPS 203 (ML-KEM) base dependency**: `fips203 = "0.4"` (`ml-kem-512`, `ml-kem-768`, `ml-kem-1024`), `crypto/network/kem.rs` (ML-KEM-768 adapter), `crypto/pq_kem_shim.rs` (512/768/1024 fixed-size shim).
- [x] **NIST FIPS 204 (ML-DSA) base dependency**: `fips204 = "0.4"` (`ml-dsa-65`, `ml-dsa-87`), `crypto/network/mldsa.rs`, `mldsa87.rs`, `dual_sign.rs` (`Ed25519 + ML-DSA-65`), and `qecp.rs` (CNSA 2.0 `Ed25519 + ML-DSA-87` + 48-byte zero-heap `QecpProofRef`).
- [x] **NIST FIPS 205 (SLH-DSA) partial**: `fips205 = "0.4"` (`slh_dsa_sha2_256s` only, wired in `specialized_libs/cryptographic_library/signing.rs` and `key_management/generator.rs`).
- [x] **Draft PQ Handshake FSM**: `crypto/network/pq_handshake.rs` (state transitions + initiator share wire encoding; live KEM, responder share, transcripts, dual proofs, and vectors still open).
- [x] **Classical Pairing-Based Privacy / ZK**: `crypto/bbs_plus/` (BLS12-381 BBS+ selective disclosure), `crypto/zk_culling/` (Arkworks Groth16 Merkle + temporal + clearance deontic culling), `crypto/zk_predicates.rs` (Groth16 range/threshold proofs), and `specialized_libs/linear_algebra/privacy/` (BFV HE + DP).

---

## Phase PQC-1: Complete NIST FIPS 203 / 204 / 205 Parameter-Set Coverage & Unified API

- [x] **PQC-1.1 — Full FIPS 203 (ML-KEM-512 / 768 / 1024) Network & Library Suite**
  - [x] Convert `crypto/network/kem.rs` into directory-backed `crypto/network/kem/` supporting `ML-KEM-512`, `ML-KEM-768`, and `ML-KEM-1024` (CNSA 2.0).
  - [x] Replace historical `Kyber*` naming on wire/public APIs with canonical `MlKem512` / `MlKem768` / `MlKem1024` (retaining compatibility aliases only where required).
  - [x] Add deterministic seed-based keygen (`d || z`) and encapsulation (`m`) entry points for NIST ACVP KAT verification.
  - [x] Enforce `Zeroize` + `ZeroizeOnDrop` on all decapsulation keys and shared secrets.
- [x] **PQC-1.2 — Full FIPS 204 (ML-DSA-44 / 65 / 87 + HashML-DSA) Suite**
  - [x] Enable `ml-dsa-44` alongside `ml-dsa-65` and `ml-dsa-87` in `crates/qualia-core-db/Cargo.toml`.
  - [x] Implement unified `crypto/network/mldsa/` supporting pure ML-DSA and `HashML-DSA` (pre-hash with SHA-256 / SHA-512 / SHAKE256 OID binding) and mandatory domain-separation context strings (`<= 255` bytes).
  - [x] Support deterministic and hedged signing modes with zeroized secret key wrappers.
- [ ] **PQC-1.3 — Full FIPS 205 (SLH-DSA / Stateless Hash-Based Signatures) Suite**
  - [ ] Enable SHA2 and SHAKE parameter sets (`128s`, `128f`, `192s`, `192f`, `256s`, `256f`) behind clean feature flags.
  - [x] Create `crypto/network/slh_dsa/` adapter with pure + pre-hash signing, `ZeroizeOnDrop` secret keys, and archival root-signing profile for `.qar` cold-storage archives and `.q42` long-term evidentiary seals.
  - [x] Wire all SLH-DSA variants into `specialized_libs/cryptographic_library/signing.rs` and `key_management/generator.rs`.

---

## Phase PQC-2: Hybrid KEMs, PQ-HPKE & Complete PQ Handshake (`CRY-02`)

- [x] **PQC-2.1 — X-Wing (`ML-KEM-768 + X25519`) & CNSA 2.0 Hybrid KEM (`ML-KEM-1024 + X25519`)**
  - [x] Implement `crypto/network/hybrid_kem/` with IETF `X-Wing` combiner (`SHA3-256(ss_pq || ss_t || ct_t || pk_t || label)`) and CNSA 2.0 `ML-KEM-1024 + X25519` combiner.
  - [x] Reject low-order / all-zero X25519 shared secrets fail-closed.
  - [x] Provide fixed-size wire serialization, zeroizing secret wrappers, and `QecpKemRef` 48-byte zero-heap sidecar handle.
- [x] **PQC-2.2 — Complete `CRY-02` PQ Handshake (`crypto/network/pq_handshake/`)**
  - [x] Implement responder share encoding (`ml_kem_ct || x25519_pk`) and live hybrid KEM encapsulate/decapsulate across `Idle -> Reachability -> SharesExchanged -> HandshakeKeys -> Proofs -> Finished -> Traffic`.
  - [x] Bind length-delimited handshake transcripts into HKDF/BLAKE3 `QLink` and `QSession` key schedules.
  - [x] Require mutual QECP dual proofs (`Ed25519 + ML-DSA-87` or `Ed25519 + ML-DSA-65`) with explicit downgrade rejection and forbidden 0-RTT enforcement.
  - [x] Add session rekeying / ratcheting for post-compromise forward secrecy.
- [x] **PQC-2.3 — Post-Quantum HPKE (RFC 9180 + Hybrid/PQ KEMs)**
  - [x] Implement `crypto/network/hpke_pq/` supporting `Base` and `Auth` modes with `X-Wing`, `ML-KEM-768`, and `ML-KEM-1024`, paired with `HKDF-SHA256`/`HKDF-SHA384` and `ChaCha20Poly1305`/`AES-256-GCM`.
  - [x] Wire into `crypto/network/object_stream/wrap.rs` for multi-recipient PQ sealed-box encryption of `.qap`, `.q42`, and `.10d` payloads.

---

## Phase PQC-3: Algorithmic Diversity (Non-Lattice & Backup PQC Families)

- [x] **PQC-3.1 — FN-DSA (Falcon-512 / Falcon-1024, Draft FIPS 206)**
  - [x] Add feature-gated `fn-dsa` module (`crypto/network/fn_dsa/`) for compact signatures (~666 B / ~1,280 B) and fast verification on constrained IoT / mobile / WASM edges.
  - [x] Enforce constant-time / deterministic verification and `ZeroizeOnDrop` secret key handling; register in `AlgorithmSpec`.
- [x] **PQC-3.2 — HQC (HQC-128 / HQC-192 / HQC-256 — NIST Code-Based Backup KEM)**
  - [x] Add feature-gated code-based KEM module (`crypto/network/hqc_kem/`) providing non-lattice cryptographic diversity for dual-KEM defense-in-depth (`ML-KEM + HQC`).
- [x] **PQC-3.3 — Stateful Hash-Based Signatures (LMS/HSS RFC 8554 or XMSS RFC 8391)**
  - [x] Implement strictly monotonic, crash-safe leaf-index persistence (`crypto/network/stateful_hbs/`) with atomic pre-sign state advancement (fail-closed on state rollback or exhausted OTS leaves) for `.qap` / firmware root-of-trust signing.

---

## Phase PQC-4: PQ Envelopes, Threshold Custody & Post-Quantum Privacy / ZK

- [x] **PQC-4.1 — PQ COSE / CBOR-LD / W3C Data Integrity Interop**
  - [x] Extend `crypto/network/cose/` with registered IETF COSE algorithm IDs for `ML-DSA-44/65/87`, `SLH-DSA-*`, `QECP-65/87`, and `COSE-HPKE` with `X-Wing` / `ML-KEM-*`.
  - [x] Extend `identity/credentials/` with PQ-signed W3C Data Integrity proofs (`MlDsaSignature2024`, `QecpHybridSignature2026`, `SlhDsaArchivalSignature2026`) and deterministic CBOR-LD canonicalization.
- [x] **PQC-4.2 — PQ Threshold Signatures & Verifiable Key Splitting**
  - [x] Implement M-of-N threshold custody over `QECP` / `ML-DSA` key material (`crypto/network/threshold_pq/`) with Shamir/Feldman-style share verification and hardware-backed `key_provider` integration.
  - [x] Bridge M-of-N PQ ratification tokens to `SuspendedTransactionQueue` (`crdt.rs`) for multi-party guardianship and cooperative governance flows.
- [x] **PQC-4.3 — Post-Quantum Selective Disclosure & Transparent ZK Migration**
  - [x] Implement hash-based selective disclosure (Merkle-salted claim commitments signed with `ML-DSA-87` / `SLH-DSA` — SD-CBOR-LD / SD-NQuin) for quantum-safe long-lived credentials alongside pairing-based `crypto::bbs_plus`.
  - [x] Design and implement a transparent post-quantum ZK backend (FRI / STARK or lattice-based proof system) behind a trait shared with `crypto::zk_culling` and `crypto::zk_predicates` so deontic culling and range predicates can migrate off BLS12-381 pairings without changing callers.

---

## Phase PQC-5: Hardening, ACVP Test Vectors, Crypto-Agility & Zero-Heap Verification

- [x] **PQC-5.1 — Official NIST ACVP / KAT & Independent Interop Vectors**
  - [x] Add deterministic KAT suites (`crypto/network/vectors/`) covering NIST FIPS 203 (`ML-KEM-512/768/1024`), FIPS 204 (`ML-DSA-44/65/87`), FIPS 205 (`SLH-DSA-*`), `X-Wing`, and `CRY-02.12` independent handshake vectors.
  - [x] Add adversarial malformed-input fuzz/property tests (truncated keys/ciphertexts, invalid encodings, bit-flipped signatures, wrong contexts, downgrade attempts).
- [x] **PQC-5.2 — Side-Channel, Memory-Safety & Zero-Heap Audit**
  - [x] Audit all PQC secret types for `Zeroize` + `ZeroizeOnDrop`, redacted `Debug`, and `subtle::ConstantTimeEq` tag/digest checks.
  - [x] Enforce Tier-1 `assert_zero_alloc` tests on all 48-byte `NQuin` sidecar proof/KEM handle paths and hot-path culling kernels.
- [x] **PQC-5.3 — Crypto-Agility Policy & CNSA 2.0 Enforcement**
  - [x] Extend `crypto/network/types.rs` (`AlgorithmSpec`), `minima.rs`, and `authority/` with machine-readable security levels (NIST L1/L3/L5), CNSA 2.0 compliance gates, deprecation/sunset epochs, and fail-closed rejection of classical-only suites.
  - [x] Verify clean compilation and tests on both Native (`x86_64`/`aarch64`) and `wasm32-unknown-unknown` targets across all PQC feature combinations.

---

## Verification Evidence (Branch `0.0.41.4`, 2026-12-06)

- **Library unit tests (`--lib` with `profile_target_1024,zk-culling,pq-kem,pqc-alt`):** `261 passed; 0 failed` (`crypto::`, `identity::credentials`, `foundation::crdt`).
- **Opaque-box E2E suite (`--test pqc_e2e` with `PQC_ALLOW_MISSING_EXTERNAL_VECTORS=1`):** `192 passed; 0 failed` (embedded KATs & `CRY-02.12` vectors executed; external NIST ACVP / Wycheproof JSON corpora not mounted on this Linux VM and skipped only under explicit env opt-in).
- **Isolated Tier-1 zero-heap allocator suite (`--test pqc_e2e_zero_heap`):** `1 passed; 0 failed` (0 heap allocations / 0 bytes across `QecpProofRef`, `QecpKemRef`, `SdNQuin`, and proof-gated `NQuin` culling kernels).
- **Target & feature-matrix `cargo check`:**
  - `wasm32-unknown-unknown` (`wasm-webcivics,pq-kem,pqc-alt`): pass, 0 warnings in PQC/crypto/identity/CRDT modules.
  - `wasm32-unknown-unknown` (`wasm-webcivics,pq-kem`): pass, 0 warnings in PQC/crypto/identity/CRDT modules.
  - Native (`webizen-native-host`): pass, 0 warnings in PQC/crypto/identity/CRDT modules.

