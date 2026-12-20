# QualiaDB Comprehensive Post-Quantum Cryptographic (PQC) Suite Standard

- **Spec ID:** `WCTS-0030`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification
- **Code Alignment Baseline:**
  - **Implemented:** `qualiaDB@0.0.41.6` (`crates/qualia-core-db/src/crypto/network/{mod.rs,types.rs,minima.rs,qecp.rs,kem/,mldsa/,slh_dsa/,hybrid_kem/,pq_handshake/,hpke_pq/,cose/,fn_dsa/,hqc_kem/,stateful_hbs/,threshold_pq/,object_stream/wrap.rs,vectors/{fips_kat.rs,cry02.rs}}` and `crates/qualia-core-db/src/crypto/{zk_trait.rs,pq_sd/,zk_pq/}`).
  - **Feature-Gated Optional Subsystems:** `fn_dsa` (`pqc-fndsa`), `hqc_kem` (`pqc-hqc`), `stateful_hbs` (`pqc-stateful-hbs`), classical pairing comparison `zk-culling`.
  - **Proposed / Open Qualification:** Formal external security proof and third-party side-channel audit of `CRY-02` and `zk_pq` FRI/STARK parameters; FND-03 freeze of alternate proof pairs and cookie admission chunks noted in `minima.rs`; hardware-enclave (TPM2 / Secure Enclave / StrongBox) direct ML-DSA signing backends beyond `SoftwareBackend` / `HardwareBackend` trait shims.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qsec:`, `qcrypto:`, `qdnf:`, `qinst:`, bridged to legacy `https://ns.webcivics.net/*` via RDFS — never `owl:sameAs`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / PC-PAYDOWN-1.0

---

## 1. Scope & Cryptographic Policy Invariants

This specification standardizes the 10-subsystem Post-Quantum Cryptography (PQC) suite implemented in `qualia-core-db`. It governs key encapsulation, digital signatures, archival root seals, hybrid defense-in-depth combiners, `CRY-02` authenticated transport handshakes, RFC 9180 PQ-HPKE object-stream encryption, PQ-COSE envelopes, M-of-N threshold custody, post-quantum selective disclosure, and transparent post-quantum zero-knowledge proofs.

### 1.1 Mandatory Security & Memory Invariants

1. **No Classical-Only Authority:** `AlgorithmSpec::single_algorithm_is_enough() == false`, `pq_handshake::classical_only_authority_is_enough() == false`, and `minima::automatic_classical_retry() == false`. Classical-only negotiation profiles (`PROFILE_CLASSICAL = 0`) and classical-only COSE algorithm IDs (`-7`, `-8`, `-19`, `-35`, `-37`, `-257`) **MUST** fail closed.
2. **CNSA 2.0 Policy & Sunset Epochs (`types.rs`, `minima.rs`):**
   - `CLASSICAL_SUNSET_UNIX = 1_893_456_000` (`2030-01-01T00:00:00Z`).
   - `TRANSITION_SUNSET_UNIX = 2_051_222_400` (`2035-01-01T00:00:00Z`) for NIST L1/L2/L3 transition suites.
   - `enforce_cnsa_2_0_policy(suite)` **MUST** reject empty or single-algorithm suites (`suite.len() < 2`), any non-CNSA-2.0 primitive (`!spec.cnsa_2_0_compliant()`), and duplicate algorithm IDs.
3. **Secret Hygiene & Constant-Time Discipline:** All secret keys, seeds, and shared secrets **MUST** derive `Zeroize` + `ZeroizeOnDrop` (or wrap stack temporaries in `Zeroizing`), implement redacted `Debug` (`[REDACTED]`), and use `subtle::ConstantTimeEq` for secret comparisons.
4. **Tier-1 Zero-Heap Hot Path:** Multi-kilobyte PQC proofs and KEM transcripts **MUST NOT** be sharded across `SlgArena` `NQuin` slots; they reside in cold sidecar tables referenced by fixed 48-byte `#[repr(C)]` handles (`QecpProofRef`, `QecpKemRef`) verified with zero heap allocation (`assert_zero_alloc`).

---

## 2. Canonical `AlgorithmSpec` Registry (`crypto/network/types.rs`)

| ID | Constant | Wire PK/Digest Len | NIST Level | CNSA 2.0 | Sunset Epoch |
| ---: | :--- | ---: | :--- | :--- | :--- |
| `1` | `SHA384` | `48` B | `L5` | Yes | None |
| `4` | `X25519` | `32` B | `Classical` | No | `2030-01-01Z` |
| `5` | `ML_KEM_768` | `1,184` B | `L3` | No | `2035-01-01Z` |
| `6` | `ML_KEM_1024` | `1,568` B | `L5` | Yes | None |
| `7` | `ML_DSA_65` | `1,952` B | `L3` | No | `2035-01-01Z` |
| `8` | `ML_DSA_87` | `2,592` B | `L5` | Yes | None |
| `9` | `ML_KEM_512` | `800` B | `L1` | No | `2035-01-01Z` |
| `10` | `ML_DSA_44` | `1,312` B | `L2` | No | `2035-01-01Z` |
| `11`–`12` | `SLH_DSA_SHA2_128S` / `128F` | `32` B | `L1` | No | `2035-01-01Z` |
| `13`–`14` | `SLH_DSA_SHA2_192S` / `192F` | `48` B | `L3` | No | `2035-01-01Z` |
| `15`–`16` | `SLH_DSA_SHA2_256S` / `256F` | `64` B | `L5` | Yes | None |
| `17`–`18` | `SLH_DSA_SHAKE_128S` / `128F` | `32` B | `L1` | No | `2035-01-01Z` |
| `19`–`20` | `SLH_DSA_SHAKE_192S` / `192F` | `48` B | `L3` | No | `2035-01-01Z` |
| `21`–`22` | `SLH_DSA_SHAKE_256S` / `256F` | `64` B | `L5` | Yes | None |
| `23` | `X_WING` (`ML-KEM-768 + X25519`) | `1,216` B | `L3` | No | `2035-01-01Z` |
| `24` | `CNSA2_HYBRID_KEM` (`ML-KEM-1024 + X25519`) | `1,600` B | `L5` | Yes | None |
| `25`–`26` | `FN_DSA_512` / `FN_DSA_1024` | `897` / `1,793` B | `L1` / `L5` | No | `2035` / None |
| `27`–`29` | `HQC_128` / `HQC_192` / `HQC_256` | `2,241` / `4,514` / `7,237` B | `L1` / `L3` / `L5` | No | `2035` / `2035` / None |
| `30` | `STATEFUL_HBS` (RFC 8554 LMS) | `56` B | `L5` | Yes | None |

---

## 3. Subsystem 1: FIPS 203 ML-KEM (`crypto/network/kem/`)

Wire and API names **MUST** use canonical `ML-KEM-*` terminology (never historical Kyber).

| Variant | Public Key (`EK`) | Secret Key (`DK`) | Ciphertext (`CT`) | Shared Secret (`SS`) |
| :--- | ---: | ---: | ---: | ---: |
| `MlKem512` | `800` B | `1,632` B | `768` B | `32` B |
| `MlKem768` | `1,184` B | `2,400` B | `1,088` B | `32` B |
| `MlKem1024` | `1,568` B | `3,168` B | `1,568` B | `32` B |

- **KAT Entry Points:** `keygen_from_seed(variant, d: &[u8; 32], z: &[u8; 32])` and `encapsulate_deterministic(variant, public, m: &[u8; 32])`.
- **Fail-Closed Parsing:** Cross-variant decapsulation (`decapsulate_for`), truncated/oversized keys/ciphertexts, and out-of-modulus encapsulation keys fail closed with `CryptoError::Malformed`.

---

## 4. Subsystem 2: FIPS 204 ML-DSA & `HashML-DSA` (`crypto/network/mldsa/`)

| Variant | Discriminant | Public Key | Secret Key | Signature |
| :--- | ---: | ---: | ---: | ---: |
| `MlDsa44` | `44` | `1,312` B | `2,560` B | `2,420` B |
| `MlDsa65` | `65` | `1,952` B | `4,032` B | `3,309` B |
| `MlDsa87` | `87` | `2,592` B | `4,896` B | `4,627` B |

- **Context Bound:** Every pure and pre-hash signing/verification call enforces `ctx.len() <= MAX_ML_DSA_CTX_LEN` (`255` bytes) fail-closed.
- **Secret-Key Bounds Validation:** Deserializing `MlDsaSecretKey` rejects all-zero buffers and validates FIPS 204 §5.2 `s1`/`s2` `[-eta, eta]` coefficient bounds fail-closed.
- **Signing Modes:** Hedged OS CSPRNG (`sign_with_context`), deterministic `rnd = [0u8; 32]` (`sign_deterministic`), and explicit `rnd` KAT signing (`sign_with_seed`).
- **`HashML-DSA` Pre-Hash OIDs (`hash_mldsa.rs`):** Supports `Sha256` (`32` B, OID `06 09 60 86 48 01 65 03 04 02 01`), `Sha512` (`64` B, `...02 03`), `Shake128` (`32` B, `...02 0B`), and pure-Rust FIPS 202 `Shake256` (`64` B, `...02 0C`).

---

## 5. Subsystem 3: FIPS 205 SLH-DSA & Archival Root Profiles (`crypto/network/slh_dsa/`)

Supports all 12 FIPS 205 parameter sets (`SlhDsaVariant::ALL`): `SHA2` and `SHAKE` across `128s/128f` (`PK 32 B, SK 64 B, Sig 7,856 / 17,088 B`), `192s/192f` (`PK 48 B, SK 96 B, Sig 16,224 / 35,664 B`), and `256s/256f` (`PK 64 B, SK 128 B, Sig 29,792 / 49,856 B`), plus `HashSLH-DSA` (`Sha256`, `Sha512`, `Shake128`, `Shake256`).

### Archival Root-Signing Profiles (`slh_dsa/archival.rs`)

| Profile Constant | Tag | Variant | Target Magic | Domain Context |
| :--- | ---: | :--- | :--- | :--- |
| `QAR_COLD_STORAGE_256S` | `1` | `SLH-DSA-SHA2-256s` | `QAR\0` | `qualia:qar:cold-storage:v1` |
| `Q42_EVIDENTIARY_SEAL_256S` | `2` | `SLH-DSA-SHA2-256s` | `Q42\0` | `qualia:q42:evidentiary-seal:v1` |
| `Q42_EVIDENTIARY_SEAL_SHAKE_256S` | `3` | `SLH-DSA-SHAKE-256s` | `Q42\0` | `qualia:q42:evidentiary-seal-shake:v1` |
| `QAR_FAST_VERIFICATION_128S` | `4` | `SLH-DSA-SHA2-128s` | `QAR\0` | `qualia:qar:fast-verify:v1` |

Canonical prefix `QUALIA-ARCHIVAL-ROOT-V1` binds container magic, profile tag, and variant deterministically.

---

## 6. Subsystem 4: Hybrid KEMs (`X-Wing`, CNSA 2.0) & 48 B `QecpKemRef` (`crypto/network/hybrid_kem/`)

1. **IETF X-Wing (`ML-KEM-768 + X25519`, `draft-connolly-cfrg-xwing-kem`):**
   - `XWING_PK_LEN = 1,216` B (`pk_M[1184] || pk_X[32]`), `XWING_CT_LEN = 1,120` B (`ct_M[1088] || ct_X[32]`), `XWING_SEED_LEN = 32` B, `XWING_SS_LEN = 32` B.
   - `expand_dk(seed) = SHAKE256(seed, 96) -> (d, z, sk_X)`.
   - Combiner: `SHA3-256(ss_M || ss_X || ct_X || pk_X || XWING_LABEL)` where `XWING_LABEL = [0x5c, 0x2e, 0x2f, 0x2f, 0x5e, 0x5c]` (`\.//^\`).
2. **CNSA 2.0 Hybrid KEM (`ML-KEM-1024 + X25519`):**
   - `CNSA2_PK_LEN = 1,600` B (`1568 + 32`), `CNSA2_CT_LEN = 1,600` B (`1568 + 32`), `CNSA2_SS_LEN = 32` B.
   - Combiner: `SHA3-256(ss_M1024 || ss_X || ct_X || pk_X || b"QUALIA-CNSA2-MLKEM1024-X25519-V1")`.
3. **Fail-Closed X25519 Guards (`x25519_guard.rs`):** Both suites **MUST** reject all-zero / low-order X25519 public points (`reject_weak_x25519_point`) and all-zero shared secrets (`reject_all_zero_secret`).
4. **48-Byte Zero-Heap `QecpKemRef` (`kem_ref.rs`):** `#[repr(C)]` (`6 × u64`, `QECP_KEM_REF_WIRE_LEN = 48`):
   - `exchange_digest_lo`, `exchange_digest_hi`: BLAKE3-256 transcript commitment (`qualia:qecp-kem:v1:exchange-ref`; optional one-way `ss-confirm` tag, never storing secret bytes).
   - `sidecar_slot_ptr`: 63-bit slot ID with `MSB = 1` (`1u64 << 63`).
   - `recipient_fp_prefix`: leading 64 bits of `BLAKE3("qualia:qecp-kem:v1:pk-fp", suite || pk)`.
   - `suite_len_epoch`: `suite[63..56]` (`0x76` X-Wing, `0xA4` CNSA 2.0) | `ct_len[55..32]` | `established_at_unix[31..0]`.
   - `parity`: XOR of the first 5 words; packs directly into a single parity-valid `NQuin` via `to_nquin()`.

---

## 7. Subsystem 5: `QECP` Hybrid Signatures & `CRY-02` PQ Handshake (`qecp.rs`, `pq_handshake/`, `minima.rs`)

### 7.1 `QECP` v1 Wire Proofs & 48 B `QecpProofRef` (`crypto/network/qecp.rs`)

- **Magic:** `QECP_WIRE_MAGIC = b"QECP\x01"` (`5` B), followed by `suite` (`0x87` for CNSA 2.0 `ML-DSA-87 + Ed25519`, `0x65` for Category 3 `ML-DSA-65 + Ed25519`).
- **Fixed Wire Lengths:**
  - Detached `QecpProof87`: `4,697` B (`6 + 4,627 + 64`).
  - Self-describing `QecpSignedBundle87`: `7,321` B (`6 + 2,592 + 32 + 4,627 + 64`).
  - Detached `QecpProof65`: `3,379` B (`6 + 3,309 + 64`).
- **Verification:** Requires BOTH `ML-DSA` and `Ed25519` (rejecting weak Ed25519 keys) to succeed. `QecpProofRef` commits a verified proof into one 48-byte `NQuin` sidecar reference inside `SlgArena`.

### 7.2 `CRY-02` PQ Handshake & `minima.rs` Downgrade Defense

- **Strict State Machine (`pq_handshake/fsm.rs`):**
  `Idle -> Reachability -> SharesExchanged -> HandshakeKeys -> Proofs -> Finished -> Traffic`.
- **Forbidden 0-RTT:** `const FORBIDDEN_ZERO_RTT: bool = true`. `application_data_allowed(state)` returns `true` **only** in `HandshakeState::Traffic`. Any attempt to jump to `Traffic` prior to `Finished` returns `CryptoError::Downgrade`; reverse transitions return `CryptoError::Unauthorized`.
- **Framed Key Shares (`pq_handshake/wire.rs`, `HANDSHAKE_WIRE_VERSION = 0x01`):**
  - `HandshakeInitiatorShare` (`1,218` B): `profile(1) || version(1) || ml_kem_768_pk(1184) || x25519_pk(32)`.
  - `HandshakeResponderShare` (`1,122` B): `profile(1) || version(1) || ml_kem_768_ct(1088) || x25519_pk(32)`.
  - `profile == 0` (`PROFILE_CLASSICAL`) fails closed with `CryptoError::Downgrade`; unknown profiles return `CryptoError::UnknownProfile`.
- **Transcript & Key Schedule:** Domain `b"QPR-TRANSCRIPT-PQ-1"` with length-delimited `u16be(label_len) || label || u32be(val_len) || val` hashed by SHA-384 (`StrongDigest`). Hybrid secret input freezes order `ML-KEM SS (32 B) || X25519 SS (32 B)` fed into `HKDF-SHA384` with salt `b"qpr-pq-1"` and separated domains `b"qpr-pq-1/qlink"` vs. `b"qpr-pq-1/qsession"`.
- **Mutual Proofs & Ratcheting:** Both peers sign the SHA-384 transcript digest with `QECP-87` under `HANDSHAKE_PROOF_CONTEXT = b"cry02-mutual-proof"`. Forward-secret session rekeying derives generation `g >= 1` via `HKDF-SHA384(salt=transcript_digest, ikm=current_key, info=b"qpr-pq-1/qsession/ratchet-key-v1" || u64be(g))`.
- **Peer/Realm Minima (`minima.rs`):** Fixed 8-slot zero-heap `MinimaCache` admits only `PROFILE_QPR_PQ_1 = 1` when `!revoked` and rejects missing offers (`Malformed`), classical offers (`Downgrade`), unknown profiles (`UnknownProfile`), and revoked peers (`Revoked`).

---

## 8. Subsystem 6: RFC 9180 PQ-HPKE & Multi-Recipient `object_stream` (`hpke_pq/`, `object_stream/wrap.rs`)

### 8.1 Supported RFC 9180 Cipher Suites

| Component | Variants & IANA IDs |
| :--- | :--- |
| **Modes (`HpkeMode`)** | `Base` (`0x00`), `Auth` (`0x02`) |
| **KEM (`HpkeKem`)** | `XWing` (`0x647a`, `n_pk=1216, n_enc=1120`), `MlKem768` (`0x0041`, `1184/1088`), `MlKem1024` (`0x0042`, `1568/1568`) |
| **KDF (`HpkeKdf`)** | `HkdfSha256` (`0x0001`, `Nh=32`), `HkdfSha384` (`0x0002`, `Nh=48`) |
| **AEAD (`HpkeAead`)** | `Aes256Gcm` (`0x0002`, `Nk=32, Nn=12, Nt=16`), `ChaCha20Poly1305` (`0x0003`, `Nk=32, Nn=12, Nt=16`) |

### 8.2 Object-Stream Wrapping (`object_stream/wrap.rs`)

- **Single-Recipient Metadata Wrap (`QBDL-PWR-V1\0`):** Binds `WrapContext` (`QBDL-PWC-V1\0`) as AEAD AAD over `ML-KEM-768 || X25519` derived via `HKDF-SHA384` (`qbdl-stream-protected-v1/metadata-wrap-key\0`).
- **Multi-Recipient PQ-HPKE Bundle (`wrap_multi_recipient_pq`):** Magic `b"QPQW\x01"`, up to `MULTI_PQ_MAX_RECIPIENTS = 64` recipients across `X-Wing`, `ML-KEM-768`, and `ML-KEM-1024`, bound to info prefix `b"qualia:object-stream:multi-pq-v1"` for `.qap`, `.q42`, and `.10d` parcels.

---

## 9. Subsystem 7: PQ-COSE Envelopes (`crypto/network/cose/pq_cose.rs`)

Bounded deterministic CBOR `COSE_Sign1` and `COSE-HPKE` envelopes register strictly non-colliding negative COSE algorithm IDs and reject classical-only IDs (`-7`, `-8`, `-19`, `-35`, `-37`, `-257`) fail-closed:

| COSE Alg ID | `PqCoseAlg` Variant | Underlying Primitive |
| ---: | :--- | :--- |
| `-48`, `-49`, `-50` | `MlDsa44`, `MlDsa65`, `MlDsa87` | FIPS 204 `ML-DSA` |
| `-51` .. `-56` | `SlhDsaSha2_{128s,128f,192s,192f,256s,256f}` | FIPS 205 `SLH-DSA-SHA2` |
| `-57` .. `-62` | `SlhDsaShake{128s,128f,192s,192f,256s,256f}` | FIPS 205 `SLH-DSA-SHAKE` |
| `-65065`, `-65087` | `Qecp65`, `Qecp87` | `QECP` (`ML-DSA-65/87 + Ed25519`) |
| `-65100`, `-65101`, `-65102` | `CoseHpkeXWing`, `CoseHpkeMlKem768`, `CoseHpkeMlKem1024` | RFC 9180 `PQ-HPKE` (`PqCoseHpkeEnvelope`) |

Verification of a COSE signature establishes cryptographic integrity only; host authority (`QBS-04`) **MUST** independently admit the verifying key and controller.

---

## 10. Subsystem 8: Alternative-Assumption PQC (`fn_dsa/`, `hqc_kem/`, `stateful_hbs/`)

To prevent monoculture risk if module-lattice assumptions degrade, three feature-gated non-ML-KEM/ML-DSA primitives are registered in `AlgorithmSpec`:

1. **`FN-DSA` (`pqc-fndsa`, Draft FIPS 206 Falcon-512 / Falcon-1024):** Pure-Rust constant-time `no_std`-capable NTRU-lattice compact signatures (`FnDsa512`: `logn=9`, `PK 897 B`; `FnDsa1024`: `logn=10`, `PK 1,793 B`) for constrained edge links.
2. **`HQC` (`pqc-hqc`, NIST FIPS 207):** Code-based backup KEM (`Hqc128`, `Hqc192`, `Hqc256`; `PK 2,241 / 4,514 / 7,237 B`) rejecting all-zero keys and malformed wire buffers fail-closed.
3. **Stateful Hash-Based Signatures (`pqc-stateful-hbs`, RFC 8554 LMS-SHA256):** `LmsSha256H5` (`32` leaves) and `LmsSha256H10` (`1,024` leaves) paired with `LMOTS_SHA256_N32_W8` (`PK 56 B`). `StatefulHbsSigner` mandates a crash-safe `MonotonicLeafStore` (`FileMonotonicLeafStore` on native) that **MUST** fail closed on leaf-index rollback or OTS exhaustion.

---

## 11. Subsystem 9: M-of-N PQ Threshold Custody (`crypto/network/threshold_pq/`)

Provides guardianship and cooperative quorum custody (`1 <= threshold_m <= total_n <= MAX_THRESHOLD_N = 32`) bound to a monotonic `epoch`:

- **Verifiable Secret Sharing:** Shamir/Feldman splitting over the Mersenne prime field $\mathbb{F}_p$ ($p = 2^{61} - 1$) per 32-bit chunk with constant-time Lagrange interpolation and `ThresholdShareCommitment` verification.
- **Partial Signing & Quorum Ratification:** Each participant signs `partial_signing_digest(group_id, epoch, signer_id, context, proposal)` with `QECP-87` (`ML-DSA-87 + Ed25519`, context `b"qualia:threshold-pq:v1"`). `verify_quorum` rejects duplicate `signer_id`s, policy/epoch mismatches, and fewer than `threshold_m` valid partials, emitting 48-byte `NQuin` ratification tokens for `SuspendedTransactionQueue` (`crdt.rs`).

---

## 12. Subsystem 10: PQ Selective Disclosure (`pq_sd/`) & Transparent STARK ZK (`zk_pq/`, `zk_trait.rs`)

### 12.1 Merkle-Salted Post-Quantum Selective Disclosure (`crypto/pq_sd/`)

Replaces pairing-based `bbs_plus` for quantum-safe long-lived credentials via two containers — `SdCborLdCredential` (structured claims) and `SdNQuinCredential` (48-byte `NQuin` claims):

- Per-claim random salts commit into a BLAKE3 Merkle tree (`NODE_DOMAIN = "qualia:pq-sd:node:v1"`).
- The issuer signs the Merkle root under `ROOT_SIG_CTX = b"qualia:pq-sd:root-sig:v1"` using `PqSdAlg::MlDsa87` (tag `1`), `SlhDsaSha2_128s` (tag `2`), or `SlhDsaSha2_256s` (tag `3`).
- Presenters reveal any subset of claims with Merkle authentication paths while keeping undisclosed claims cryptographically blinded.

### 12.2 Backend-Agnostic ZK Traits & Transparent FRI/STARK (`zk_trait.rs`, `zk_pq/`)

- **Shared Traits (`zk_trait.rs`):** `ZkBackend` (`setup_params`, `prove`, `verify`), `ZkProver`, `ZkVerifier`, and `ZkPredicateBackend` (`prove_threshold` / `verify_threshold` for `value >= threshold`; `prove_range` / `verify_range` for `lo <= value <= hi`).
- **Transparent Post-Quantum FRI/STARK (`zk_pq/stark.rs`):** Zero trusted setup, zero elliptic curves, zero pairings:
  - **Field:** Goldilocks prime $p = 2^{64} - 2^{32} + 1$ (`0xFFFF_FFFF_0000_0001`), primitive generator $g = 7$, coset shift $7$.
  - **Parameters:** `TRACE_LEN = 16`, `BLOWUP = 4`, `DOMAIN_SIZE = 64` (`LDE_DEPTH = 6`), `FRI_ROUNDS = 4` (`64 -> 32 -> 16 -> 8 -> 4`), `REMAINDER_SIZE = 4`, `FRI_QUERIES = 8`.
  - **Wire Proof (`PROOF_MAGIC = b"QST1"`):** Fixed size `PQ_STARK_PROOF_LEN = 9,956` bytes (`4 + 32 + 32 + 4*32 + 4*8 + 8*1,216`), enabling Tier-1 zero-heap verification (`verify_stark_zero_heap`) and zero-heap `NQuin` deontic culling (`cull_quins_zero_heap`).

---

## 13. NIST ACVP KAT Vectors & Conformance Verification (`crypto/network/vectors/`)

A conformant implementation **MUST** pass all deterministic vector and adversarial suites in `vectors/fips_kat.rs`, `vectors/cry02.rs`, and `pqc_e2e_zero_heap`:

1. **FIPS 203 / 204 / 205 & X-Wing KATs (`vectors/fips_kat.rs`):** Deterministic round-trips for all `ML-KEM` (`512/768/1024`), `ML-DSA` (`44/65/87` + `HashML-DSA`), `SLH-DSA` (`SHA2`/`SHAKE`), and `X-Wing` (`XWING_LABEL == [0x5c, 0x2e, 0x2f, 0x2f, 0x5e, 0x5c]`), plus adversarial rejection of truncated/oversized inputs, 1-bit signature flips, wrong contexts, `ctx.len() == 256`, and weak X25519 points.
2. **Frozen `CRY-02.12` Oracle Vectors (`vectors/cry02.rs`):**
   - Transcript `[(suite, qpr-pq-1), (role, initiator)]` SHA-384 digest:
     `ee2f945dd01bbc31ae228d7c290e6e0af0565c340e9ce9aee937134108e830b1735ea4b105926b219c1ffbec2b448af5`
   - Hybrid `HKDF-SHA384` `qpr-pq-1/qlink/i2r` (`[0x11;32] || [0x22;32]`):
     `e4c3fcd4ce69a212c883d7114078ce410751cf110fb37d61ee618df833e1bea5`
   - Unkeyed Finished MAC (`role = qsession`):
     `e54cbc5e7a76090d363870c177dcae3585212d137ad915883472ab3707387f88ef2aaec684bd799d9ad65ad074d707d8`
   - HMAC Finished (`i2r`, secret `[0x42;32]`):
     `5cde4e858f2da421619aa6b32ff7f2501cbd3eb67b690fbd69ca82c7d87da8711a77626b7f0abc02d78a71bc36cb58d9`
3. **Dual-Target Compilation & Zero-Heap Hot Path:** Clean build across native targets and `wasm32-unknown-unknown`, with zero heap allocations on `QecpProofRef`, `QecpKemRef`, `verify_stark_zero_heap`, and `cull_quins_zero_heap`.
