# QualiaDB Multi-Agent Collaboration Pipeline: Quantum Chemistry
_Branch: `0.0.17-dev`_

This document extends the Global `AGENTS.md` rules with specific targets and pipelines to build the Quantum electronic-structure Hartree-Fock (HF) and Density Functional Theory (DFT) engine (Challenge #20). 

These tasks are designed for independent, parallel AI subagent swarm execution.

---

## 4. Quantum Chemistry Task Map 

Each task below is scoped to be completable in one session (≤ 2h of code). Tasks are
**independent** — they do not depend on each other unless noted. All implementations MUST adhere strictly to the global 42MB Prolog Sentinel and Zero-Heap hot-path rules.

---

### Task H — Basis Set & Spatial Discretization
**Target:** `crates/qualia-core-db/src/specialized_libs/chemistry_modeling/basis_set.rs`  
**Objective:** 
- Implement `category_theory::Object` structures to represent contracted Cartesian and real-spherical Gaussian-Type Orbitals (GTOs).
- Create a deserialization module that natively parses JSON atomic basis datasets (STO-3G, def2-SVP) from the Basis Set Exchange.
- Automate the parsing of Effective Core Potentials (ECPs) for heavy elements to include scalar-relativistic effects without intractable cost.

### Task I — Analytical Integral Engine
**Target:** `crates/qualia-core-db/src/specialized_libs/chemistry_modeling/integrals.rs`  
**Objective:** 
- Build the core molecular integral evaluator for overlap, kinetic, nuclear attraction, and two-electron repulsion integrals (ERIs).
- Implement an adaptive dispatch policy:
  - Utilize the **Obara-Saika (OS) / Head-Gordon-Pople (HGP)** recursive schemes for low angular momentum (s, p, d).
  - Utilize **Rys Quadrature** to bypass deep recursion for high angular momentum (f, g) orbitals.
- All integral tensors must be represented using `shared::ZeroHeapMatrix`.

### Task J — Self-Consistent Field (SCF) Iterative Driver
**Target:** `crates/qualia-core-db/src/specialized_libs/chemistry_modeling/scf.rs`  
**Objective:** 
- Solve the nonlinear generalized Roothaan-Hall eigenvalue problem ($FC = SCE$).
- Handle Restricted (RHF) and Unrestricted (UHF) formalisms.
- Implement advanced quasi-Newton convergence acceleration specifically **Direct Inversion in the Iterative Subspace (DIIS)** and **Broyden mixing** to mathematically manage charge-sloshing instabilities in transition metal complexes.
- Implement objective markers to mandate $10^{-8}$ Hartree energy convergence.

### Task K — Density Functional Theory (DFT) Integration
**Target:** `crates/qualia-core-db/src/specialized_libs/chemistry_modeling/dft.rs`  
**Objective:** 
- Extend the SCF driver to include Exchange-Correlation Integration.
- Implement numerical grid evaluation for Local Density Approximation (LDA) and Generalized Gradient Approximation (GGA).
- **Rule:** Do NOT use C-bindings to `libxc`. You must utilize Rust-native automatic differentiation (autodiff) frameworks to compute exact analytical derivatives of the functional expressions.

### Task L — Final Q-Forge Semantic Bridge (Current Swarm Priority)
**Target:** `crates/qualia-extensions/src/qpu_extension.rs`  
**Objective:** 
- Finalize the `qualia-q-forge` bridge implementation.
- Convert final StateVector responses to deterministic `NQuin` topological pointers.
- Construct unit tests asserting that the DQC API scheduler correctly leverages the **QGroup heuristic** (sorting the VQE job queue by similarity in circuit depth and total shot count) to perfectly mitigate parallel hardware slowdowns.

---

## 5. Comprehensive Post-Quantum Cryptography (PQC) Library Task Map

Master requirements & checklist: [`docs/plans/pqc-comprehensive-crypto-library-todo.md`](../docs/plans/pqc-comprehensive-crypto-library-todo.md).  
Each task below is independently assignable to a subagent with disjoint file ownership. All new modules must be directory-backed (`< 500` lines/file per root `AGENTS.md` §0-B), enforce `Zeroize` + `ZeroizeOnDrop` on secret material, fail closed on malformed inputs, and respect Tier-1 zero-heap hot-path rules on `NQuin` sidecar handles.

---

### Task PQC-1 — Full FIPS 203 (ML-KEM-512 / 768 / 1024) Unified Adapter
**Recommended Model:** `pro`  
**Target:** `crates/qualia-core-db/src/crypto/network/kem/`  
**Objective:**
- Refactor `crypto/network/kem.rs` into a directory-backed module supporting `ML-KEM-512`, `ML-KEM-768`, and `ML-KEM-1024` (CNSA 2.0) with canonical `MlKem*` wire naming.
- Add deterministic seed-based keygen/encaps entry points for NIST ACVP KAT testing and enforce `ZeroizeOnDrop` on decapsulation keys and shared secrets.
- Verify with `cargo test -p qualia-core-db --lib crypto::network::kem`.

### Task PQC-2 — Full FIPS 204 (ML-DSA-44 / 65 / 87 + HashML-DSA) Suite
**Recommended Model:** `pro`  
**Target:** `crates/qualia-core-db/src/crypto/network/mldsa/`  
**Objective:**
- Enable `ml-dsa-44` alongside `ml-dsa-65` and `ml-dsa-87` and unify pure ML-DSA + `HashML-DSA` (pre-hash OID binding) with mandatory `<= 255`-byte domain-separation context strings.
- Support hedged and deterministic signing modes, redacted `Debug`, and `ZeroizeOnDrop` secret wrappers.
- Verify with `cargo test -p qualia-core-db --lib crypto::network::mldsa`.

### Task PQC-3 — Full FIPS 205 (SLH-DSA SHA2 & SHAKE Parameter Sets)
**Recommended Model:** `pro`  
**Target:** `crates/qualia-core-db/src/crypto/network/slh_dsa/` and `crates/qualia-core-db/src/specialized_libs/cryptographic_library/signing.rs`  
**Objective:**
- Expose `SLH-DSA` SHA2 and SHAKE `128s/128f/192s/192f/256s/256f` (pure + pre-hash) behind clean Cargo features.
- Add an archival root-signing profile for `.qar` cold-storage archives and `.q42` long-term evidentiary seals, wired into `cryptographic_library`.
- Verify with `cargo test -p qualia-core-db --lib slh_dsa`.

### Task PQC-4 — X-Wing (`ML-KEM-768 + X25519`) & CNSA 2.0 Hybrid KEM (`ML-KEM-1024 + X25519`)
**Recommended Model:** `pro`  
**Target:** `crates/qualia-core-db/src/crypto/network/hybrid_kem/`  
**Objective:**
- Implement the IETF `X-Wing` combiner (`SHA3-256(ss_pq || ss_t || ct_t || pk_t || label)`) and CNSA 2.0 `ML-KEM-1024 + X25519` hybrid KEM.
- Reject low-order / all-zero X25519 shared secrets fail-closed and provide a 48-byte zero-heap `QecpKemRef` `NQuin` sidecar handle verified with `assert_zero_alloc`.
- Verify with `cargo test -p qualia-core-db --lib hybrid_kem`.

### Task PQC-5 — Complete `CRY-02` PQ Handshake & Session Ratcheting
**Recommended Model:** `pro`  
**Target:** `crates/qualia-core-db/src/crypto/network/pq_handshake.rs` (decompose into `crypto/network/pq_handshake/` if `> 500` lines)  
**Objective:**
- Complete live hybrid KEM encapsulate/decapsulate, responder share wire encoding, length-delimited transcript hashing into `QLink`/`QSession` key schedules, mutual QECP dual proofs, and session rekeying.
- Enforce forbidden 0-RTT and fail-closed downgrade rejection across every state transition.
- Verify with `cargo test -p qualia-core-db --lib pq_handshake`.

### Task PQC-6 — Post-Quantum HPKE (RFC 9180) & `object_stream` Recipient Wrapping
**Recommended Model:** `pro`  
**Target:** `crates/qualia-core-db/src/crypto/network/hpke_pq/` and `crates/qualia-core-db/src/crypto/network/object_stream/wrap.rs`  
**Objective:**
- Implement RFC 9180 HPKE (`Base` and `Auth` modes) over `X-Wing`, `ML-KEM-768`, and `ML-KEM-1024` with `HKDF-SHA256`/`HKDF-SHA384` and `ChaCha20Poly1305`/`AES-256-GCM`.
- Integrate multi-recipient PQ sealed-box wrapping into `object_stream` for `.qap`, `.q42`, and `.10d` payloads.
- Verify with `cargo test -p qualia-core-db --lib hpke_pq` and `object_stream`.

### Task PQC-7 — Alternative-Assumption PQC (FN-DSA / HQC / Stateful HBS)
**Recommended Model:** `pro`  
**Target:** `crates/qualia-core-db/src/crypto/network/fn_dsa/`, `hqc_kem/`, and `stateful_hbs/`  
**Objective:**
- Add feature-gated **FN-DSA (Falcon-512/1024)** for compact edge signatures, **HQC (128/192/256)** code-based backup KEM for non-lattice diversity, and **stateful hash-based signatures (LMS/HSS or XMSS)** with crash-safe monotonic leaf-index persistence (fail-closed on rollback/exhaustion).
- Register all algorithms in `AlgorithmSpec`.

### Task PQC-8 — PQ COSE / CBOR-LD Envelopes & Threshold Key Custody
**Recommended Model:** `pro`  
**Target:** `crates/qualia-core-db/src/crypto/network/cose/`, `crates/qualia-core-db/src/crypto/network/threshold_pq/`, and `crates/qualia-core-db/src/identity/credentials/`  
**Objective:**
- Add IETF PQ COSE algorithm IDs (`ML-DSA-*`, `SLH-DSA-*`, `QECP-*`, `COSE-HPKE`) and W3C Data Integrity PQ proof suites over deterministic CBOR-LD.
- Implement M-of-N PQ threshold custody / verifiable secret sharing integrated with `key_provider` and `SuspendedTransactionQueue` (`crdt.rs`).

### Task PQC-9 — Post-Quantum Selective Disclosure (SD-CBOR-LD / SD-NQuin) & Transparent ZK Backend
**Recommended Model:** `pro`  
**Target:** `crates/qualia-core-db/src/crypto/pq_sd/` and `crates/qualia-core-db/src/crypto/zk_pq/`  
**Objective:**
- Implement hash-based Merkle-salted selective disclosure signed with `ML-DSA-87` / `SLH-DSA` for quantum-safe long-lived credentials (complementing pairing-based `crypto::bbs_plus`).
- Introduce a backend-agnostic ZK trait shared with `crypto::zk_culling` and `crypto::zk_predicates` and implement a transparent post-quantum ZK backend (FRI/STARK or lattice proof) for deontic culling and range predicates.

### Task PQC-10 — NIST ACVP KAT Suites, Side-Channel Audit, CNSA 2.0 Policy & Dual Native/WASM CI
**Recommended Model:** `pro` (audit/vectors) or `flash` (CI matrix wiring)  
**Target:** `crates/qualia-core-db/src/crypto/network/vectors/`, `crates/qualia-core-db/src/crypto/network/minima.rs`, and `crates/qualia-core-db/src/crypto/network/types.rs`  
**Objective:**
- Add official NIST ACVP Known Answer Tests for FIPS 203/204/205, X-Wing, and `CRY-02.12` handshake vectors plus adversarial malformed-input tests.
- Enforce `ConstantTimeEq`, `ZeroizeOnDrop`, CNSA 2.0 policy gates (`single_algorithm_is_enough == false`), `assert_zero_alloc` on hot-path handles, and clean compilation on both Native and `wasm32-unknown-unknown`.

---

## 6. Cross-Stack Optimisation Audit & Neuro-Symbolic Shader Synthesis Task Map

Master audit suite, phased roadmap, and packet registry (`docs/plans/optimisation-audit-2026-12-31/`):
- **Master Executive Summary & Top-25 Scorecard:** [`docs/plans/optimisation-audit-2026-12-31/README.md`](../docs/plans/optimisation-audit-2026-12-31/README.md) (plus dimension reports `01`–`04` and per-repo audits `05`–`09` covering `qualiaDB`, `etalon`, `hypermedia-production`, `synth`, `Aether`, `vibe-script`, and `qap-compiler`).
- **Neuro-Symbolic Physical & Compute Synthesis (v3.0) Plan (`NS-WP1`–`NS-WP6`):** [`docs/plans/optimisation-audit-2026-12-31/10-neuro-symbolic-shader-synthesis-plan.md`](../docs/plans/optimisation-audit-2026-12-31/10-neuro-symbolic-shader-synthesis-plan.md) and source monograph [`research/Semantic WGSL Generation & Neuro-Symbolic Shader Synthesis for QualiaDB & Etalon.md`](../docs/plans/optimisation-audit-2026-12-31/research/Semantic%20WGSL%20Generation%20&%20Neuro-Symbolic%20Shader%20Synthesis%20for%20QualiaDB%20&%20Etalon.md).
- **Swarm Packet Registry (`OPT-*` & `NS-WP1`–`NS-WP6`):** [`docs/plans/optimisation-audit-2026-12-31/task-registry.json`](../docs/plans/optimisation-audit-2026-12-31/task-registry.json) — disjoint file ownership, wave ordering, model tiers, and `cargo test` / `synth-audit` verification gates.
