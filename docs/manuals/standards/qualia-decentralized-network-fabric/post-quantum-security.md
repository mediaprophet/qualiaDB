# QPR Post-Quantum Security and Crypto Reuse

- **Spec ID:** `WCTS-0055` *(Companion: Post-Quantum Transport & Record Profile `qpr-pq-1` / CNSA 2.0)*
- **Version:** `0.2.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Companion *(Master PQC Specification: [`pqc-cryptographic-suite-standard.md`](../pqc-cryptographic-suite-standard.md), `WCTS-0030`)*
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented (`crates/qualia-core-db/src/crypto/network/`):** Full NIST FIPS 203 (`kem/`: `ML-KEM-512/768/1024`), FIPS 204 (`mldsa/`: `ML-DSA-44/65/87` + `HashML-DSA`), FIPS 205 (`slh_dsa/`: `SLH-DSA` SHA2 & SHAKE `128s/128f/192s/192f/256s/256f`), hybrid KEM (`hybrid_kem/`: IETF `X-Wing` `ML-KEM-768 + X25519` & CNSA 2.0 `ML-KEM-1024 + X25519`), CNSA 2.0 `QECP-87` (`qecp.rs`: `Ed25519 + ML-DSA-87`, wired into `did_qi/qecp.rs`), `pq_handshake/` (`CRY-02` staged handshake + `minima.rs` fail-closed downgrade guard), RFC 9180 `PQ-HPKE` (`hpke_pq/` + `object_stream/`), `COSE-PQ` (`cose/`), alternative-assumption PQC (`fn_dsa/` Falcon-512/1024, `hqc_kem/` HQC-128/192/256, `stateful_hbs/` LMS/HSS), M-of-N threshold custody (`threshold_pq/`), and NIST ACVP KAT vectors (`vectors/`).
  - **Proposed:** Complete live multi-node QLink/QSession bearer integration and independent third-party cryptographic audit over the full QPR state machine.
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/webizen/fiduciary#` (`webizen:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

**Working profile:** `qpr-pq-1` & CNSA 2.0 (`WCTS-0030`), mandatory default (`minima.rs` forbids `PROFILE_CLASSICAL`).

## 1. Security objective and profile boundary

The [Qualia Peer Runtime](./peer-runtime.md) enforces quantum-resistant confidentiality and authentication using QualiaDB's live `crates/qualia-core-db/src/crypto/network/` PQC library ([`WCTS-0030`](../pqc-cryptographic-suite-standard.md)). The architectural contribution is binding those standardized NIST/IETF primitives with governed peer operation, compact evidence, `ZeroizeOnDrop`, and bounded zero-heap hot-path handles. This design does not invent a cipher, KEM, or signature algorithm, and does not assert FIPS 140-3 module validation.

The earlier `qdnf-crypto-1` suite is a classical compatibility reference only. `minima.rs` enforces `PROFILE_CLASSICAL` rejection fail-closed (`CryptoError::Downgrade`, zero automatic classical retry, `single_algorithm_is_enough == false`).

Distinguish three claims: resistance to later decryption of recorded traffic, resistance to an
active quantum attacker forging authentication, and durability of signed historical evidence.
Hybrid key establishment alone addresses neither the controller-authority chain nor stored-record
forgery. Each capability, route, contract, checkpoint and recovery authorization in a claimed PQ
trust path must have an accepted PQ binding. Transport upgrade does not repair classical-only roots.

## 2. Target algorithm choices (Aligned with `WCTS-0030`)

| Purpose | Live `0.0.41.6` Primitive (`crypto/network/`) | Role |
|---|---|---|
| Online key establishment | `hybrid_kem/`: **X-Wing** (`ML-KEM-768 + X25519`) and CNSA 2.0 **`ML-KEM-1024 + X25519`** | Hybrid classical + FIPS 203 KEM with validated inputs, all-zero X25519 rejection, and transcript-bound key confirmation |
| Controller/session & durable proofs | **`QECP-87`** (`Ed25519 + ML-DSA-87`, `qecp.rs`) and `dual_sign.rs` (`ML-DSA-65 + Ed25519`) | Mandatory dual-proof policy; both signatures must verify (`single_algorithm_is_enough == false`) |
| Transcript, authority & artifact commitments | SHA-384 / SHA-256 / BLAKE3 with explicit algorithm/length | Versioned full digests outside compact 48 B Quin fields |
| Key derivation & private tokens | HKDF-SHA-384 / HKDF-SHA-256 / HMAC with domain labels | Independent link/session/record/discovery keys |
| Packet encryption | ChaCha20-Poly1305 & AES-256-GCM (256-bit keys) | Symmetric traffic protection with bounded nonce discipline |
| Multi-recipient sealed custody | **`hpke_pq/`** (RFC 9180 HPKE `Base`/`Auth` over X-Wing / ML-KEM-768/1024) + **`cose/`** (`COSE-PQ`) | Sealed `.qap`, `.q42`, `.10d`, and `.hmc` recipient wrapping |
| Archival root & non-lattice diversity | **`slh_dsa/`** (FIPS 205 SHA2/SHAKE `128s..256f`), **`fn_dsa/`**, **`hqc_kem/`**, **`stateful_hbs/`** (LMS/HSS), **`threshold_pq/`** | Long-term `.qar` / `.q42` archival seals, backup code-based KEM, compact edge sigs, and M-of-N recovery custody |

## 3. Live `0.0.41.6` Crypto Module Anchors (`crates/qualia-core-db/src/crypto/network/`)

| Module Anchor | Implemented Capability (`0.0.41.6`) | Master Spec Section |
|---|---|---|
| `crypto/network/kem/` | Unified FIPS 203 `ML-KEM-512 / 768 / 1024` with ACVP seed entry points & `ZeroizeOnDrop` | `WCTS-0030` §2 |
| `crypto/network/mldsa/` | Unified FIPS 204 `ML-DSA-44 / 65 / 87` + `HashML-DSA` (`<= 255` B context) | `WCTS-0030` §3 |
| `crypto/network/slh_dsa/` | Full FIPS 205 `SLH-DSA` SHA2 & SHAKE `128s/128f/192s/192f/256s/256f` archival seals | `WCTS-0030` §4 |
| `crypto/network/hybrid_kem/` | IETF `X-Wing` (`ML-KEM-768 + X25519`), CNSA 2.0 `ML-KEM-1024 + X25519`, 48 B `QecpKemRef` | `WCTS-0030` §5 |
| `crypto/network/qecp.rs` & `did_qi/qecp.rs` | `QECP-87` (`Ed25519 + ML-DSA-87`) hybrid proofs wired into `did:qi` CRUD | `WCTS-0030` §6, `WCTS-0003` §9.5 |
| `crypto/network/pq_handshake/` & `minima.rs` | `CRY-02` staged PQ handshake, session rekeying, 0-RTT disabled, classical downgrade rejected | `WCTS-0030` §7 |
| `crypto/network/hpke_pq/` & `object_stream/` | RFC 9180 PQ-HPKE & multi-recipient `.qap`/`.q42`/`.10d` wrapping | `WCTS-0030` §8 |
| `crypto/network/cose/` & `threshold_pq/` | PQ-COSE (`ML-DSA-*`, `SLH-DSA-*`, `QECP-*`, `COSE-HPKE`) & M-of-N threshold custody | `WCTS-0030` §9–10 |
| `crypto/network/{fn_dsa,hqc_kem,stateful_hbs}/` | FN-DSA (Falcon-512/1024), HQC-128/192/256, crash-safe monotonic LMS/HSS | `WCTS-0030` §11 |
| `crypto/network/vectors/` & `crypto/{pq_sd,zk_pq}/` | NIST ACVP KAT vectors, Merkle-salted PQ selective disclosure, transparent PQ ZK | `WCTS-0030` §12–13 |

All QPR network adapters reuse these single-source modules directly rather than forking primitives. Large signature/KEM buffers use leased caller-owned arenas rather than inflating per-peer hot tables.

## 4. Online handshake design

[RFC 10024](https://www.rfc-editor.org/rfc/rfc10024.html) standardizes X25519MLKEM768 for TLS 1.3.
Its client share is ML-KEM public key followed by X25519 public key; its server share is ML-KEM
ciphertext followed by X25519 public key. Its combined secret orders the ML-KEM contribution first.
QPR adopts those component encodings/order as prior art. QSession is not TLS, so the QDNF transcript,
combiner use and state machine still need their own review and vectors.

The proposed QPR exchange has explicit stages to avoid deriving encrypted handshake keys from a
transcript that already includes the ciphertext they would encrypt:

1. **Reachability and admission:** exchange a compact offer/retry nonce and prove return reachability
   or an existing relationship. Reserve a handshake slot, bytes, work and deadline. This grants no
   identity, application permission, or security downgrade.
2. **Key shares:** initiator provides fresh X25519 and ML-KEM-768 encapsulation keys; responder
   returns fresh X25519 and an ML-KEM ciphertext. Bind roles, nonces, offered/selected profiles,
   observed path/bearer, retry chain, target and permitted context into the share transcript.
3. **Handshake keys:** validate component keys/lengths and reject all-zero X25519. Feed the ordered
   32-byte ML-KEM secret plus 32-byte X25519 secret into transcript-bound HKDF-SHA-384. Use separate
   link/session domains and directional handshake labels. Neither secret may be omitted or XORed.
4. **Authentication:** encrypted proof messages bind the share transcript, paired controller keys,
   full authority evidence, service request, RAR/DNI and critical features. Verify both selected
   signatures and controller authority. Anonymous requester mode must still meet its declared
   capability-possession profile; it cannot claim mutually authenticated principals.
5. **Confirmation and traffic:** each party proves possession of the combined secret with a Finished
   MAC over the authenticated transcript. Derive application traffic/exporter keys from the confirmed
   state with separate labels. No application payload or irreversible operation precedes this boundary.
6. **Erasure:** erase ephemeral KEM decapsulation keys, DH keys and intermediate secrets after their
   required confirmation/retransmission lifetime. Retransmissions use retained exact handshake bytes,
   not regenerated randomness under a reused transcript or nonce.

ML-KEM's implicit rejection behavior must remain intact. A decapsulation result is not, by itself,
evidence of valid peer input or identity; Finished/authentication failure rejects the handshake
without a distinguishable secret-dependent error oracle. Use audited constant-time primitives and
bound failed attempts before expensive work.

QLink and QSession use distinct exchanges/secrets. A PQ QSession can protect payloads over a weaker
or hostile carrier, but cannot claim PQ protection of classical link/route metadata. A full native
PQ claim requires hybrid QLink plus PQ-authenticated control authority. Packet forwarding uses
symmetric authentication and current compiled evidence handles, not ML-DSA per packet.

Traffic-key derivation from an old secret is key update, not recovery from compromise. Fresh hybrid
rehandshake and newly verified authority are required for any recovery claim; periodic rekey alone
does not provide post-compromise security. Disable 0-RTT application data in the initial PQ profile.

## 5. Dual proofs, semantic binding and algorithm agility

The initial proof bundle contains two COSE_Sign1 objects over the same exact deterministic-CBOR
binding object. That object names the proof-policy version, both algorithms and key references,
controller/epoch, purpose, audience, record type, exact payload or its typed full digest, and semantic
bundle digest where applicable. Both signatures are required. Altering the pair, stripping a proof,
changing the contract context, or importing a proof from another role fails validation.

Use [RFC 9964](https://www.rfc-editor.org/rfc/rfc9964.html) for the ML-DSA COSE algorithm/key profile
(ML-DSA-65 has COSE algorithm value `-49`); this is distinct from QDNF's unsigned local registry IDs.
Follow its signing input and FIPS context rules exactly. The current `CryptoContext` wrapper is not
automatically interoperable. Freeze both COSE proofs, external associated data and shared binding
object bytes; this is a new application proof policy, not a claim that two signatures form a newly
standardized composite primitive.

All security-relevant references in the PQ record schemas use typed digests, initially SHA-384
(48 bytes). The existing SHA-256 operation/checkpoint recipe in the initial QSync draft is a
different record profile. The PQ variant uses new domain/version labels and SHA-384 throughout the
operation ID, envelope/content, semantic bundle and Merkle tree commitments. Recompute from exact
source bytes: hashing an old 32-byte digest into 48 bytes does not upgrade its collision resistance.

Q42 indexes, 60-bit hashes and 128-bit DNI routing coordinates remain lookup/routing aids. Verify
full evidence at endpoints/admission boundaries. Do not expand the 48-byte NQuin ABI or assume a
48-byte SHA-384 value fits alongside all Quin fields. Persist exact digests in core evidence records
and reference them with collision-checked handles. Decode variable digest lengths only within the
fixed allowlist and schema bounds; never assume every digest is `[u8; 32]`.

Profile negotiation authenticates the entire offered set, selected suite and minimum local policy.
Cache known peer/realm minimums with authority and expiry; an untrusted failure cannot lower them.
An attacker who strips PQ support causes failure, not classical retry. Legacy mode requires explicit
local policy and is reported as classical; it is excluded from PQ conformance and cannot inherit a
PQ-required contract or confidential-data grant. Certificate/controller reissuance, recovery and
rollback follow the same minimums. Multiple independent signatures can express an M-of-N rule;
that is not a threshold ML-DSA algorithm or an aggregate-signature proof.

## 6. Wire size, fragmentation and denial of service

| Component | Encoded primitive bytes |
|---|---:|
| ML-KEM-768 public key / ciphertext | 1,184 / 1,088 |
| Hybrid initiator / responder share, including X25519 | 1,216 / 1,120 |
| ML-DSA-65 public key / signature | 1,952 / 3,309 |
| Ed25519 public key / signature added to a dual proof | 32 / 64 |

KEM sizes follow RFC 10024/FIPS 203; ML-DSA sizes follow FIPS 204 and the repository's signer
constants. Framing, two-way proofs, authority chains, ciphertext tags and semantic references add
more. A single dual signature is already 3,373 bytes before those extras. Do not place full proofs
in beacons or pretend they fit a 1,200-byte datagram.

The current QLink rule permits fragmentation only after neighbor authentication. PQ bootstrap
therefore requires an explicit **admission-stage handshake chunk profile**, not an implicit exception
or a temporary classical session represented as PQ. A cookie/relationship MAC gates a bounded slot
and binds locator, handshake ID, offered profile, expected total length and expiry; it proves return
reachability/secret possession only. Initially cap one handshake flight at 16 KiB and 16 chunks,
with at most 32 in-progress handshakes globally and two per admitted locator/relationship, further
limited by the aggregate arena. Count all pending flights, retransmits, keys and worker scratch.

Before return validation, enforce a small fixed reply/amplification budget; afterwards enforce
independent global/work limits because cookie holders can still attack. Authenticate each chunk
where a relationship secret permits it; otherwise bind complete ordered chunk bytes in the final
hybrid transcript before trust. Duplicates do not extend deadlines. Conflicting lengths/chunks
terminate bounded state. These messages never become application data or general unauthenticated
64 KiB reassembly. Their cookie, framing and retry vectors must freeze before PQ QLink is enabled.

If a bearer cannot carry a flight within its chunk/MTU limits, report unsupported profile or use an
explicitly authorized capable route; do not drop the PQ component. Large authority chains/SLH-DSA
objects use prior cached evidence or separately bounded retrieval after an adequate secure channel;
the initial profile may reject uncached oversized chains. Parsing untrusted evidence provisionally
does not authenticate it. The first native PQ slice should use short, provisioned authority chains.

## 7. Custody, recovery and long-lived evidence

The classical X25519 HPKE envelope in `qdnf-crypto-1` does not satisfy a PQ custody claim. Define a
separately versioned hybrid recipient-key envelope using the chosen established KEM/KDF/AEAD
construction; do not label arbitrary KEM concatenation as RFC 9180 HPKE interoperability. Bind
recipient paired keys/epoch, expiry, purpose, inner operation ID and ciphertext digest, and authenticate
the sender under the accepted record profile. Keep this feature disabled until its envelope and
key-evolution vectors are independently tested. Offline retrieval remains optional for the first
online replacement release.

Static recipient-key compromise can expose stored ciphertext even with PQ algorithms. Forward
secrecy requires a tested ephemeral/prekey/ratchet lifecycle and actual erasure. Rewrap retained data
keys and reissue authorizations under approved migration policy when algorithms/keys change; retain
original evidence and migration provenance without claiming that an old forged signature becomes
trustworthy by being re-signed. A recovery authority must itself meet the PQ policy before replacing
controller keys. SLH-DSA root evidence offers optional algorithm diversity with different size/work
costs; it never automatically substitutes for the mandatory online proof pair.

## 8. Implementation and acceptance

P14 in [Implementation and Conformance](./implementation-conformance.md#qdnf-p14--post-quantum-replacement-security)
owns the crypto adapters, paired authority, transcript/proof/digest schemas and handshake chunking.

Required evidence includes primitive known-answer and malformed-input vectors, independent hybrid
transcripts and Finished checks, cross-role/key-pair substitution, stripping/downgrade/rollback,
wrong semantic digest, real revocation, replay and restart. Measure allocations, stack and arena
peaks, entropy failures, secret zeroization and cancellation at each crypto stage. Test short MTUs,
full handshake queues, malicious lengths, missing chunks, burst verification and concurrent cold work.

Benchmark complete authorized connections and durable record validation, including PQ bytes,
evidence caching, energy/time and denied inputs. Audit side-channel behavior and dependency versions;
passing round trips does not establish quantum resistance or a reviewed protocol. Report separate
claims for PQ sessions, native link/control authority and offline custody. The production replacement
target requires the first two; reduced classical demonstrations remain explicitly experimental.
