# Dimension 3: Storage, I/O & Container Formats

**Audit Date:** 2026-12-31 · **Revision 2 (Post-Implementation Verification):** 2026-12-31  
**Dimension:** Zero-copy `mmap` vs heap copies, 64-byte page alignment, `.q42`/`.10d` v2/`.hmc`/`.p64`/`.qap`/`.qar` formats, WAL/fsync/CSD/ZNS storage drivers, CBOR-LD, and integrity hashing/PQC throughput  
**Navigation:** [← Master Index](README.md) · [CPU & Zero-Heap](01-cpu-memory-zero-heap-hotpaths.md) · [GPU & Etalon](02-gpu-etalon-rendering-compute.md) · [Cargo & Build](04-cargo-build-dependencies-binary-size.md)

---

## 1. Cross-Stack Container & I/O Scorecard

| Container / Store | Status | Verification Note (2026-12-31 Rev 2) | Remaining Open Work |
|---|---|---|---|
| **WAL (`wal.rs`)** | `🟡 PARTIAL` | Added `append_mutations_batch` (single buffered write + `sync_data()`) | Pad `WAL_HEADER_SIZE` `32 → 64 B / 4 KiB`; single-append buffering; streaming/`mmap` `recover()` |
| **Storage (`storage_driver.rs`)** | `🟡 PARTIAL` | `MmapDriver::read_range` fixed to `seek` + `read_exact` (no full-file copy!) | Zero-copy `Arc<Mmap>` in `read()`; append FD cache; collision-free `key_to_filename` |
| **`.q42` SuperBlock (`storage.rs`, `q42_volume.rs`)** | `🔴 OPEN` | Untouched | Reusable `AlignedSuperBlock` (`align(16)`) + `bytemuck::cast_slice` + `decompress_into` |
| **`.q42` Range Join (`sparql_executor.rs`)** | `🔴 OPEN` | Untouched | `range_hash_join.rs` or block-nested superblock join |
| **`.10d` v2 (`crc32c.rs`, `integrity.rs`)** | `🟡 PARTIAL` | **HW SSE4.2 + ARMv8 CRC + slicing-by-8 implemented!** `auto_realism` 128 MiB `fs::read` replaced with 64 KiB streaming! | Eliminate double-pass whole-file vs per-section CRC in `integrity.rs` |
| **`.hmc` Stream (`volumetric_hmc_stream.rs`)** | `✅ IMPLEMENTED` | `state_fingerprint: u64` computed once at construction (`O(1)` lookup) | Optional: switch initial one-shot FNV-1a to word-width hash or BLAKE3 |
| **`.p64` Vault (`p64_runtime.rs`, `parallel.rs`)** | `🔴 OPEN` | Untouched | Avoid map-then-reopen in `Streamed` mode; `MADV_SEQUENTIAL`; fused quant dot |
| **`.qap` / `.qar` (`qap-compiler`)** | `🟡 PARTIAL` | **HW/slicing-by-8 CRC-32C implemented!** `derived_cache.rs` streams via 64 KiB `BufReader`! `QapContainerReader::parse` hardened with `checked_add`! | Streaming writers/`mmap` readers; cache per-entry digests (kill 2×–4× QECP verify); real `ciborium` CBOR-LD; compact binary `.qar` TOC |
| **ZNS (`zns_storage.rs`)** | `🟡 PARTIAL` | LBA bug fixed (`zone_start_lba + write_position / 4096`) | Use `device_info.sector_size as u64` + pooled DMA buffers |

---

## 2. Priority I/O & Container Findings

### OPT-IO-01 — Replace Bit-by-Bit & 1-Byte Table CRC-32C Across `qap-compiler` & `qualiaDB`
- **Status:** `✅ IMPLEMENTED (Working Tree)` · **Severity:** `P0 Critical`
- **Locations:** [qap-format-core/src/lib.rs](file:///C:/github/qap-compiler/crates/qap-format-core/src/lib.rs#L412-L502), [container_10d/crc32c.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/container_10d/crc32c.rs#L37-L124)
- **Verification Note (2026-12-31 Rev 2):** Both repositories now dispatch runtime-detected x86_64 SSE4.2 (`_mm_crc32_u64`/`_u8`) and aarch64 CRC (`__crc32cd`/`__crc32cb`), with pure-Rust slicing-by-8 Castagnoli fallback (~20–100× throughput jump).

### OPT-IO-02 — Eliminate Redundant Whole-File Hashing & Reads
- **Status:** `🟡 PARTIAL` · **Severity:** `P0 Critical`
- **Verification Note (2026-12-31 Rev 2):**
  - **Fixed:** `synth` 3-exe `FILE_SHA_CACHE` (`OPT-SYN-02`), `synth` `svt_cook_slim` immutable re-hash removed, `auto_realism` reused `ktx2_bytes` digest + 64 KiB streaming immutability check (`OPT-SYN-08`), `qap-compiler` `derived_cache.rs` 64 KiB streaming (`compute_reader_digest32`), `webizen-render` `state_fingerprint` cached once (`OPT-WR-02`).
  - **Open:** `synth/src/production/package.rs` 3–4× resource SHA-256 (`OPT-SYN-03`); `qap-compiler` 2×–4× redundant QECP/SHA-256 passes in `qapc verify`, `sign_and_seal`, and `activate_by_natural_person` (`OPT-QAP-01`).

### OPT-IO-03 — `WriteAheadLog` Group Commit & `MmapDriver` True Zero-Copy Range Reads
- **Status:** `🟡 PARTIAL` · **Severity:** `P0 Critical` · `qualiaDB`
- **Verification Note (2026-12-31 Rev 2):** **Fixed:** `wal.rs::append_mutations_batch` and `MmapDriver::read_range` seek+`read_exact`. **Open:** 64 B / 4 KiB WAL header padding, zero-copy `Arc<Mmap>` in `MmapDriver::read`, FD cache, collision-free `key_to_filename`.

### OPT-IO-04 — True Deterministic CBOR-LD (`ciborium`) & Compact `.qar` TOC
- **Status:** `🔴 OPEN` · **Severity:** `P1 High` · `qap-compiler`
- **Locations:** [qap-format-core/src/lib.rs](file:///C:/github/qap-compiler/crates/qap-format-core/src/lib.rs#L256-L262) (`L415-L419`, `L972-L1014`)
- **Recommended Optimisation:** Encode deterministic CBOR-LD via `ciborium`, deduplicate custodian public keys, and store raw binary signatures instead of ~20 KiB hex-in-JSON per version.

### OPT-IO-05 — Streaming `h6_master_export` Tile Pipeline & Deduplicated `H0..H6` SVT Cooking
- **Status:** `🟡 PARTIAL` · **Severity:** `P1 High` · `synth` & `hypermedia-production`
- **Verification Note (2026-12-31 Rev 2):** **Fixed:** `svt_pyramid_cook.rs` cooks each `(channel, base_res)` mip pyramid once (`OPT-HM-04`). **Open:** Parallel channel cooking in `svt_cook_slim.rs` and streaming/parallel `h6_master_export` tiles (`OPT-SYN-07`).
