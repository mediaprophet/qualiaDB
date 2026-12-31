# Repository Optimisation Audit: `Aether` & `qap-compiler`

**Audit Date:** 2026-12-31 · **Revision 5 (Wave 1–4 Complete on `0.0.41.8`):** 2026-12-31  
**Wave 1–4 Verified Packets:** `Aether` `NS-WP5` (`c15b1bbf`, `VERDICT: ACCEPT`, unified `vendor/hypermedia/*` pins) · `qap-compiler` `OPT-P2-RENDER-SYNTH-QAP` (`dbb1ff55`, `VERDICT: ACCEPT`).  
**Repositories:** [`Aether`](file:///C:/github/Aether) (`0.0.41.8`) · [`qap-compiler`](file:///C:/github/qap-compiler) (`0.0.41.8`, `dbb1ff55`)  
**Scope:** `Aether` (`core`, `signals`, `generational-box`, `refract`, `native`, `native-dom`, `web`, `interpreter`, `subsecond`, `vendor/hypermedia/*`) and `qap-compiler` (`qap-format-core`, `qap-compiler-engine`, `qapc-cli`)  
**Status Summary:** **`Aether`:** `3 ✅ Implemented` · `3 🟡 Partial` · `3 🔴 Open` · **`qap-compiler`:** `3 ✅ Implemented` · `2 🟡 Partial` · `0 🔴 Open`  
**Navigation:** [← Master Index](README.md) · [CPU & Zero-Heap](01-cpu-memory-zero-heap-hotpaths.md) · [GPU & Etalon](02-gpu-etalon-rendering-compute.md) · [Storage & I/O](03-storage-io-containers.md) · [Cargo & Build](04-cargo-build-dependencies-binary-size.md)

> Status badges reflect committed HEADs verified on 2026-12-31 (`Aether` `c5998796` + `54813346013d`, `qap-compiler` `1280bfe`).

---

## 1. `Aether` (UI Toolkit, Reactivity & Native/WASM Renderers)

### OPT-AE-01 — Duplicate `etalon` + `prism` Crate Graphs Compiled in `Aether/Cargo.lock`
- **Status:** `✅ IMPLEMENTED (Committed 54813346)`
- **Severity / ROI Tier:** `P0 Critical` · Build Time / GPU Type Safety / Binary Size
- **Locations:** [Aether/Cargo.toml](file:///C:/github/Aether/Cargo.toml#L97-L100) (`L199-L206`), `vendor/hypermedia/{vector-compute-renderer,vector-compute-shaders,gpu-command-profiler}/Cargo.toml`, [Aether/Cargo.lock](file:///C:/github/Aether/Cargo.lock)
- **Verification Note (2026-12-31 Rev 4):** Unified `Aether/Cargo.toml`, `vendor/hypermedia/*`, `Cargo.lock`, and `packages/qualia-host/Cargo.lock` onto `etalon` `25eabc9567dc` and `hypermedia-production` `bc2e813cf276` (single canonical revision each; 0 duplicates).

### OPT-AE-02 — `BaseDocument::resolve()` Ignores `style_dirty` (Written 16×, Read 0×)
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · CPU / Memory
- **Locations:** [clean_room_doc.rs](file:///C:/github/Aether/packages/native-dom/src/clean_room_doc.rs#L800-L804) (`L900-L903`, `L1107-L1983`, unit test `L2047-L2071`)
- **Verification Note (2026-12-31 Rev 2):** Guarded `BaseDocument::resolve()` with `if !self.style_dirty && self.last_frame.is_some() { return; }`, added missing `style_dirty = true` markers across `get_node_mut`, `scroll_to`, `set_focus_to`, `clear_focus`, widgets, sub-documents, hover/pointer/input handlers, and added unit test `resolve_skips_clean_document_and_mutations_redirty`.
- *(Optional follow-up: split `style_dirty` / `layout_dirty` / `paint_dirty` so scroll/hover updates skip full CSS cascade.)*

### OPT-AE-03 — Zero Glyph Cache, Full `DisplayList` Clone & `O(N×M)` Radii Lookup in `paint_bridge.rs`
- **Status:** `✅ IMPLEMENTED (Committed c5998796)`
- **Severity / ROI Tier:** `P0 Critical` · CPU / Memory
- **Location:** [paint_bridge.rs](file:///C:/github/Aether/packages/native/src/paint_bridge.rs#L15-L105)
- **Verification Note (2026-12-31 Rev 4):** Committed in `c5998796` — replaced `O(N×M)` linear `lookup_radii` scan with `O(1)` spatially bucketed `HashMap<(i32, i32), Vec<(LayoutRect, RoundedRectRadii)>>`, added 512-entry `PaintTextCache` `shaped_cache` storing `CachedParleyText` (`CachedGlyphRun` + `max_advance`), and eliminated `DisplayList` cloning.

### OPT-AE-04 — `gpu-cpu-fallback` Double-Records Every Primary GPU Frame
- **Status:** `🔴 OPEN`
- **Severity / ROI Tier:** `P1 High` · CPU / Memory
- **Location:** [renderer_fallback.rs](file:///C:/github/Aether/packages/native/src/renderer_fallback.rs#L52-L70), [aether_renderer.rs](file:///C:/github/Aether/packages/native/src/aether_renderer.rs#L366-L382)
- **Recommended Optimisation:** Replace intermediate `Scene::new()` + `append_scene` with a direct-forwarding `enum` wrapping inner GPU vs softbuffer `ScenePainter<'a>`.

### OPT-AE-05 — `generational-box` / `signals` / `ReactiveContext` Lock Contention & Heap Overhead (vs `refract`)
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P1 High` · CPU / Memory
- **Locations:** [entry.rs](file:///C:/github/Aether/packages/generational-box/src/entry.rs#L23-L35), [sync.rs](file:///C:/github/Aether/packages/generational-box/src/sync.rs#L148-L279), [signal.rs](file:///C:/github/Aether/packages/signals/src/signal.rs#L24-L421), [reactive_context.rs](file:///C:/github/Aether/packages/core/src/reactive_context.rs#L100-L318)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** Relaxed `RcStorageEntry::add_ref` from `SeqCst` → `Relaxed`, and `drop_ref` from `SeqCst` → `Release` + `Acquire` fence on `prev == 0` (correct Arc-style drop ordering).
  - **What remains open:** Global `SYNC_RUNTIME` `Mutex` sharding/capping, `parking_lot::Mutex` + `SmallVec`/`FxHashSet` in `signals`/`ReactiveContext`, skipping empty `take`/`extend`, and `refract` `QuinWindow` fast paths.

### OPT-AE-06..09 — Diff Scratch, WASM Size, JS↔WASM Bridge & Event Cloning
| ID | Status | Sev | Location | Verification Note / Remaining Issue |
|---|---|---|---|---|
| `OPT-AE-06` | `🔴 OPEN` | `P2` | [diff/node.rs](file:///C:/github/Aether/packages/core/src/diff/node.rs#L106), [diff/iterator.rs](file:///C:/github/Aether/packages/core/src/diff/iterator.rs#L25-L90) (`L391-L392`), [arena.rs](file:///C:/github/Aether/packages/core/src/arena.rs#L105) | Per-node `AttributeDiffScratch`, ~7 `Vec`s + `plan.stable.clone()` per fragment, SipHash `template_roots` |
| `OPT-AE-07` | `🟡 PARTIAL` | `P2` | [Aether/Cargo.toml](file:///C:/github/Aether/Cargo.toml#L420-L433), [packages/web/Cargo.toml](file:///C:/github/Aether/packages/web/Cargo.toml#L19) (`L33`, `L36`, `L86`, `L92-L93`), [packages/aether/Cargo.toml](file:///C:/github/Aether/packages/aether/Cargo.toml#L38) | **Fixed:** `[profile.release]` now sets `opt-level = 3`, `lto = "thin"`, `strip = "symbols"`, `incremental = false` (keeping `strip = "none"` on `wasm-split-release` for `wasm-opt`). **Open:** Feature-gate `devtools`/`subsecond`; remove duplicate `"web-sys/Element"` |
| `OPT-AE-08` | `🟡 PARTIAL` | `P2` | [native.ts](file:///C:/github/Aether/packages/interpreter/src/ts/native.ts#L166-L172), [web/src/dom.rs](file:///C:/github/Aether/packages/web/src/dom.rs#L124-L156), [mutations.rs](file:///C:/github/Aether/packages/web/src/mutations.rs#L17-L101), [core.ts](file:///C:/github/Aether/packages/interpreter/src/ts/core.ts#L130-L376) | **Fixed:** `fetchAgainstHost` stack-overflow crash fixed via `CHUNK = 8192` loop. **Open:** `target.closest('[data-aether-id]')`, numeric `itoa`/`ryu`, `core.ts` `this.local`/`splice` GC churn |
| `OPT-AE-09` | `🔴 OPEN` | `P3` | [clean_room_doc.rs](file:///C:/github/Aether/packages/native-dom/src/clean_room_doc.rs#L1669-L1748) | Unnecessary event struct clones on dispatch |

---

## 2. `qap-compiler` (`.qap` / `.qar` Container Compiler & QECP)

### OPT-QAP-01 — Whole-Archive `Vec<u8>` Buffering & 2×–4× Redundant Hashing / QECP Verification
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · CPU / IO / Memory
- **Locations:** [qap-format-core/src/lib.rs](file:///C:/github/qap-compiler/crates/qap-format-core/src/lib.rs#L360-L373) (`L718-L745`), [derived_cache.rs](file:///C:/github/qap-compiler/crates/qap-compiler-engine/src/derived_cache.rs#L27-L40), [qapc-cli/src/main.rs](file:///C:/github/qap-compiler/crates/qapc-cli/src/main.rs#L124-L193)
- **Verification Note (2026-12-31 Rev 3):**
  - **What was fixed:** Streaming 64 KiB `compute_reader_digest32` in `qap-format-core`; `derived_cache.rs::hash_file_sha256` streams via `BufReader` (`O(1)` RAM); `QapContainerReader::parse` uses `checked_add`; **`qapc verify` on `.qap` ([main.rs](file:///C:/github/qap-compiler/crates/qapc-cli/src/main.rs#L186-L195)) now uses single-pass `parse_with_trusted_key`!**
  - **What remains open:** Streaming writers / `memmap2` readers to remove 2× archive `Vec<u8>` buffering; caching per-entry digests and removing duplicate QECP verification inside `sign_and_seal` and `activate_by_natural_person`.

### OPT-QAP-02 — Bit-by-Bit Software `compute_crc32c`
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · CPU
- **Location:** [qap-format-core/src/lib.rs](file:///C:/github/qap-compiler/crates/qap-format-core/src/lib.rs#L412-L502)
- **Verification Note (2026-12-31 Rev 2):** Replaced bit-by-bit loop with runtime-dispatched x86_64 SSE4.2 (`_mm_crc32_u64`/`_u8`) + aarch64 CRC (`__crc32cd`/`__crc32cb`) + pure-Rust slicing-by-8 fallback (~20–100× faster).

### OPT-QAP-03 — Crypto Crate Split, Fake CBOR-LD, `.qar` Hex TOC Bloat & Missing `ZeroizeOnDrop`
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P1 High` · Build / Security / Storage Size
- **Locations:** [qap-format-core/src/lib.rs](file:///C:/github/qap-compiler/crates/qap-format-core/src/lib.rs#L375-L383), [qecp.rs](file:///C:/github/qap-compiler/crates/qap-format-core/src/qecp.rs#L230-L240), [qap-compiler/Cargo.toml](file:///C:/github/qap-compiler/Cargo.toml#L16-L22), [qecp_envelope.rs](file:///C:/github/qap-compiler/crates/qap-format-core/src/qecp_envelope.rs#L19-L28)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** Replaced `write!` loop in `hex_encode` with a static 16-byte `HEX` LUT; added `impl Drop for QecpKeypair` scrubbing `ed25519_seed` and `mldsa_seed` via `write_volatile` + `compiler_fence(SeqCst)`.
  - **What remains open:** Aligning crypto dependency versions with `qualiaDB` (`fips204`/`ed25519-dalek 2.2`/`sha2 0.10`), replacing JSON-wrapped `[0xD9, 0x05, 0x01]` with deterministic `ciborium` CBOR-LD, deduplicating `.qar` custodian pubkeys / binary signatures (~20 KiB/version bloat), and fixed `[u8; N]` arrays in `QecpSignatureEnvelope`.

### OPT-QAP-04 — Missing `[profile.release]` in `qap-compiler/Cargo.toml`
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P2 Medium` · Build
- **Location:** [qap-compiler/Cargo.toml](file:///C:/github/qap-compiler/Cargo.toml#L33-L38)
- **Verification Note (2026-12-31 Rev 2):** Added `[profile.release]` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `incremental = false`).

### OPT-QAP-05 — `O(n²)` Vibe Pre-Parse & Wrong Offset on Duplicate/Commented Lines
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P2 Medium` · CPU / Correctness
- **Location:** [qap-compiler-engine/src/lib.rs](file:///C:/github/qap-compiler/crates/qap-compiler-engine/src/lib.rs#L72-L130)
- **Verification Note (2026-12-31 Rev 2):** Switched brace counting to a single byte pass and replaced `trimmed.find(l)` with exact `line_offset + leading_ws` tracking (`O(n)` and eliminates wrong-offset matches). *(Minor optional follow-up: avoid re-parsing entrypoint on activate.)*
