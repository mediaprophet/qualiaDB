# Repository Optimisation Audit: `qualiaDB` & `vibe-script`

**Audit Date:** 2026-12-31 · **Revision 5 (Wave 1–4 Complete on `0.0.41.8`):** 2026-12-31  
**Wave 1–4 Verified Packets:** `OPT-P2-QDB-NQUIN` (`18397372`), `OPT-P2-QDB-ARENA-INDEX` (`1d48c6c8`), `OPT-P2-VIBE-VM` (`51c7911e`), `OPT-P2-RENDER-SYNTH-QAP` (`3780b147`), `OPT-P3-CORE-SPLIT` (`02f19c73`), `NS-WP1` (`qualiaDB` `8afb5e85`, `vibe-script` `e86b61e2`), `NS-WP3` (`292ec8ff`), `NS-WP4` (`dbf32d16` + `60bf0ba8`), `NS-WP5` (`d008ce1c` + `14f095e8`), `NS-WP6` (`420b8f93`) — all `VERDICT: ACCEPT`.  
**Repositories:** [`qualiaDB`](file:///C:/github/qualiaDB) (`0.0.41.8`) · [`vibe-script`](file:///C:/github/vibe-script) (`0.0.41.8`)  
**Scope:** `qualia-core-db` (4,207 `.rs` files / 43.3 MB), `vibe`, `vibescript-abi`, `vibe-wasm`, `qualia-inference-kernel`, `qualia-p64-*`, `webizen-render`, `vibe-lsp`, `vibe-play`, `vibe-docs`, `vibe-tooling`  
**Status Summary:** **`qualiaDB`:** `1 ✅ Implemented` · `14 🟡 Partial` · `14 🔴 Open` *(+ `OPT-ET-04` tracked in [06](06-repo-etalon.md))* · **`vibe-script`:** `0 ✅ Implemented` · `3 🟡 Partial` · `0 🔴 Open` *(+ `etalon` lock pin synced to `b91fdf30`)*  
**Navigation:** [← Master Index](README.md) · [CPU & Zero-Heap](01-cpu-memory-zero-heap-hotpaths.md) · [GPU & Etalon](02-gpu-etalon-rendering-compute.md) · [Storage & I/O](03-storage-io-containers.md) · [Cargo & Build](04-cargo-build-dependencies-binary-size.md)

> **License & Invariant Notice:** Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0. All recommendations preserve the 42 MiB `SlgArena` Sentinel, 48-byte `NQuin` wire/ABI format, `ZeroizeOnDrop`/`ConstantTimeEq` PQC contracts, and human-rights vocabulary. Status badges reflect uncommitted working-tree diffs verified on 2026-12-31.
>
> **Neuro-Symbolic Synthesis Roadmap:** `OPT-QDB-01` (5-field parity prereq), `OPT-QDB-10g` (4-Rung RLVR/GRPO Reward Ladder in `qualia-p64-scorer`), `OPT-VIBE-03` (typed slice ABI fast paths), `.q42` SI unit/frame SHACL verification, coupled `.hmc` `aura`/`pulse` spatial styling, and `.hmc` VibeScript sandbox quotas are scheduled in [`10-neuro-symbolic-shader-synthesis-plan.md`](10-neuro-symbolic-shader-synthesis-plan.md) (`NS-WP3`–`NS-WP6`).

---

## 1. `qualiaDB` Core (`qualia-core-db`)

### OPT-QDB-01 — Unify 5-Field `NQuin` Parity Checking (Correctness + Silent Data Loss)
- **Status:** `🔴 OPEN`
- **Severity / ROI Tier:** `P0 Critical` · Correctness / CPU
- **Location:** [arena.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/arena.rs#L102) (`L102`, `L274`), [vm.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/vm.rs#L21), [deontic_logic.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/deontic_logic.rs#L255), [deontic.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/modalities/logic/deontic.rs#L399) (`L399`, `L429`) vs canonical [lib.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/lib.rs#L1289-L1305) (`NQuin::calculate_parity`) and [arena_admit.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/arena_admit.rs#L248-L269)
- **Evidence & Root Cause:** Canonical `NQuin::calculate_parity` XORs all 5 fields (`subject ^ predicate ^ object ^ context ^ metadata`). Over 25 sites in `arena.rs`, `vm.rs`, and `deontic.rs` still validate the legacy 4-field XOR (`s ^ p ^ o ^ ctx`), even though `arena.rs:101` and `vm.rs:21` set `metadata: 1`.
- **Quantified / Estimated Impact:** Canonical 5-field `NQuin`s carrying non-zero Lamport clocks, sensitivity tiers, or routing lanes are silently dropped as "corrupt" or flagged `DeonticStatus::Malformed` during reasoning passes.
- **Recommended Optimisation:** Route all internal parity checks and producers through `NQuin::calculate_parity` / `verify_ecc_parity`. Restrict legacy 4-field classification exclusively to ingress normalization boundaries via `arena_admit::classify_parity`.

### OPT-QDB-02 — `SlgArena` Power-of-Two Cache-Line Slots, `calloc` Init & Pooled Reuse
- **Status:** `🔴 OPEN`
- **Severity / ROI Tier:** `P0 Critical` · CPU / Memory
- **Location:** [webizen/mod.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/mod.rs#L34-L37) (`MAX_SLOTS = 917_504`), [arena.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/arena.rs#L160-L175) (`SlgArena::new`), [arena.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/arena.rs#L413-L432) (`check_table`, `write_table`); call sites [orchestrator.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/inference/orchestrator.rs#L404), [mcp_server.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/mcp/mcp_server.rs#L636), [poet_host/mod.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/poet_host/mod.rs#L1850), [ingest.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/query/ingest.rs#L688)
- **Evidence & Root Cause:**
  1. `MAX_SLOTS = (42 * 1024 * 1024) / 48 = 917_504` is not a power of 2, forcing integer modulo (`% MAX_SLOTS`) on every hash probe and ring advance.
  2. `SlgArena::new()` pushes 917,504 zeroed `NQuin`s in a loop, eagerly faulting all 42 MiB of physical RAM immediately.
  3. Four major call sites construct fresh `SlgArena::new()` instances instead of leasing a pooled arena via `ArenaAdmit`.
- **Quantified / Estimated Impact:** ~10–40 ms physical page-fault + ~917K writes per cold instantiation; integer-div latency per probe; up to 42 MiB redundant RSS per concurrent caller.
- **Recommended Optimisation:** Adopt a power-of-two slot count inside the 42 MiB Sentinel ceiling — e.g., `524_288` slots × 64 B padded cache-line-aligned slots (**32 MiB** — eliminating both `%` modulo *and* 48 B/64 B cache-line straddling!) or `524_288` × 48 B (24 MiB) with SoA side lanes. Zero-init via `bytemuck::Zeroable::zeroed_vec` so OS demand-zeros untouched pages, and lease/reuse via `ArenaAdmit` + `reset_pass()`.

### OPT-QDB-03 — `SlgArena::fire_guard_rules` Stack Bloat, `O(N²)` Dedup & Per-Opcode Active-Quin Copies
- **Status:** `🔴 OPEN`
- **Severity / ROI Tier:** `P0 Critical` · CPU / Memory
- **Location:** [arena.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/arena.rs#L64-L135) (`join_premise`), [arena.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/arena.rs#L348-L410) (`fire_guard_rules`, `has_quin`), [arena.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/arena.rs#L435-L451) (`find_mutable_quin`), [vm.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/vm.rs#L41) (`node_has_class`, `unify_frame` L58, `execute_standard_ltl` L171, `execute_snapshot_logic` L195)
- **Evidence & Root Cause:**
  - `fire_guard_rules` puts `facts = [NQuin; 1024]` (**48 KiB**) + `pending` (**12 KiB**) on the stack. Inside its commit loop, each pending conclusion calls `has_quin()`, which allocates **another 48 KiB** on the stack and linearly scans up to 512 ring slots (`O(pending × active_quins)`).
  - `join_premise` executes an unindexed nested-loop join (`O(|facts|^|premise|)`, up to `MAX_PREMISE_DEPTH = 16`).
  - `vm.rs` copies **12–24 KiB** of active quins onto the stack via `collect_active_quins` **per opcode**.
- **Quantified / Estimated Impact:** >100 KiB peak stack frames (stack-overflow risk on WASM/mobile/worker threads), exponential blowup on multi-triple N3 rules, and tens of KiB memcpy per VM instruction.
- **Recommended Optimisation:** Snapshot active quins once per round into caller/arena scratch with a dirty flag; maintain a tiny fixed open-addressed `(subject, predicate)` hash index for `has_quin` and predicate-selective joins; probe `fast_hash_goal` directly in `find_mutable_quin` when `object != 0`.

### OPT-QDB-04 — `QueryExecutor` Unindexed `O(N)` Scans, `O(N²)` RDF-Star & `SELECT *` + `GROUP BY` Bug
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · CPU / Memory
- **Location:** [sparql_executor.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/sparql_library/sparql_executor.rs#L804-L810), [L943-L956](file:///C:/github/qualiaDB/crates/qualia-core-db/src/sparql_library/sparql_executor.rs#L943-L956), [L1159-L1298](file:///C:/github/qualiaDB/crates/qualia-core-db/src/sparql_library/sparql_executor.rs#L1159-L1298), [L1300-L1425](file:///C:/github/qualiaDB/crates/qualia-core-db/src/sparql_library/sparql_executor.rs#L1300-L1425), [L1636-L1655](file:///C:/github/qualiaDB/crates/qualia-core-db/src/sparql_library/sparql_executor.rs#L1636-L1655); [sparql_planner.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/sparql_library/sparql_planner.rs#L254-L256)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** `sparql_planner.rs:256` now returns `group_op` instead of `root_op` when `select.var_count == 0` (`SELECT *` with `GROUP BY`/aggregates), with unit test `test_select_star_with_group_by_retains_group_operator` (`L580-L602`).
  - **What remains open:** `sparql_executor.rs` is untouched — `QueryExecutor` still ignores `QuinIndex`, `lookup_star_components` remains `O(N²)`, `execute_hash_join` still runs sort-merge over `Vec<BindingRow>`, `execute_describe` remains `O(R²)` / `O(R × N)`, and `execute_limit` still materializes all upstream rows.
- **Recommended Optimisation:** Wire `Option<&'a QuinIndex>` (CSR + FxHash) into `QueryExecutor`; prebuild a one-shot `FxHashMap<u64, [u64; 3]>` for RDF-star; replace `execute_hash_join` with true open-addressed hash join on the smaller side; push `LIMIT`/`OFFSET` down.

### OPT-QDB-05 — `Q42RangeNestedLoopJoin` Re-Decompresses Right Volume Per Left Row
- **Status:** `🔴 OPEN`
- **Severity / ROI Tier:** `P0 Critical` · IO / CPU
- **Location:** [sparql_executor.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/sparql_library/sparql_executor.rs#L180-L340) (`execute_range_nested_loop_join_page_into`, `execute_range_volume_set_nested_loop_join_page_into`)
- **Evidence & Root Cause:** For every row `left_rows[state.left_index]`, `state.right_scan` resets to `default()` and re-reads + LZ4-decompresses the entire right-side Q42 volume from block 0.
- **Quantified / Estimated Impact:** `O(|L| × B_R)` superblock reads and LZ4 decompressions (catastrophic over HTTP/OPFS range sources).
- **Recommended Optimisation:** Route through `range_hash_join.rs` when the build side fits the bounded table; otherwise block-nest over decoded right superblocks (`O(B_L × B_R)`).

### OPT-QDB-06 — `WriteAheadLog::append_mutation` Calls `sync_all()` Per 48 B `NQuin` & Misaligns Header to 32 B
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · IO / Durability
- **Location:** [wal.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/wal.rs#L28) (`WAL_HEADER_SIZE = 32`), [wal.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/wal.rs#L94-L106) (`append_mutations_batch`)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** Added `append_mutations_batch(&mut self, quins: &[NQuin])` (`wal.rs:94-106`), packing the slice into one buffered write followed by a single `self.file.sync_data()?`.
  - **What remains open:** `WAL_HEADER_SIZE` is still `32` (misaligning 48 B records against 64 B cache lines / 4 KiB sectors); single-quin `append_mutation` still calls `sync_all()`; `recover()` still calls `read_to_end`.
- **Recommended Optimisation:** Pad header to 64 bytes (or 4,096 bytes for sector/direct I/O alignment); stream or `mmap` during `recover()`; consider `sync_data()` / buffered writer on single appends where metadata sync isn't required.

### OPT-QDB-07 — `MmapDriver::read` & `read_range` Full-File Heap Copies + Uncached FD + Filename Collisions
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · IO / Memory
- **Location:** [storage_driver.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/storage_driver.rs#L193-L204) (`key_to_filename`), [storage_driver.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/storage_driver.rs#L271-L296) (`MmapDriver::read_range`)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** `MmapDriver::read_range` (`storage_driver.rs:275-296`) no longer calls `self.read(key)?`; it opens the file, checks EOF via metadata, uses `saturating_add`, seeks to `offset`, and calls `read_exact` for only the requested byte slice.
  - **What remains open:** `MmapDriver::read` still maps the file then calls `Ok(mmap.to_vec())`; `append()` still opens/closes the file descriptor per write; `key_to_filename` collision hazard (`a/b` vs `a_b`) remains.
- **Recommended Optimisation:** Expose zero-copy `Arc<Mmap>` handles for large `.q42`/`.10d`/`.p64` reads; cache open append FDs; use unambiguous hex/percent-encoded filenames.

### OPT-QDB-08 — `qualia-core-db` Monolith (4,207 Files / 43.3 MB) Forces `codegen-units = 16` & `opt-level = "s"`
- **Status:** `🔴 OPEN`
- **Severity / ROI Tier:** `P0 Critical` · Build Time / CI RAM / Runtime Speed
- **Location:** [qualiaDB/Cargo.toml](file:///C:/github/qualiaDB/Cargo.toml#L297-L320), [qualia-core-db/Cargo.toml](file:///C:/github/qualiaDB/crates/qualia-core-db/Cargo.toml#L169-L445), [lib.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/lib.rs) (73 `pub mod`s, 2,003 lines)
- **Evidence & Root Cause:** Single crate bundles pure kernel reasoning with `tokio(full)`, `axum`, `rustls`, `boringtun`, `mp4`, `png`, `basisu`, `etalon-inference`, `ark-*`, `fhe`, and all 18 `fips20x` PQC parameter sets. Single-CGU LLVM OOMs 7 GB CI runners, forcing `codegen-units = 16` and downgrading `webizen-host`/`desktop`/`subsystem` from `opt-level = 3` to `opt-level = "s"`.
- **Recommended Optimisation:** Execute the 9-crate extraction detailed in [04-cargo-build-dependencies-binary-size.md](04-cargo-build-dependencies-binary-size.md) (starting with `qualia-specialized-libs` 8.2 MB and `qualia-render` 5.1 MB) to drop peak LLVM RAM ~4–6× and restore `opt-level = 3`, `codegen-units = 1`, ThinLTO on the lean `qualia-core-db` kernel.

### OPT-QDB-09 — 48 B `NQuin` Cache-Line Straddling & Dead SIMD Loads in `execute_program_simd`
- **Status:** `🔴 OPEN`
- **Severity / ROI Tier:** `P1 High` · CPU / Memory
- **Location:** [lib.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/lib.rs#L1131-L1161) (`pub struct NQuin`), [webizen_bytecode.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen_bytecode.rs#L205-L248) (`execute_program_simd`); duplicate incompatible struct at [p2p/protocol.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/p2p/protocol.rs#L16-L23)
- **Recommended Optimisation:** Keep 48-byte `NQuin` ABI/wire format; add internal SoA columnar slab (`subjects`, `predicates`, `objects`, cold lanes) for vectorized AVX2/NEON/WASM-SIMD128 scans (2× effective memory bandwidth). Remove/rename the incompatible `p2p/protocol.rs` `NQuin` struct.

### OPT-QDB-10 — `QuinIndex`, `shacl_compiler`, `SuperBlockWriter`, CRC-32C, `q42_volume`, `zns_storage`, PQC & `specialized_libs`

| ID | Status | Sev | Location | Verification Note / Remaining Issue | Fix |
|---|---|---|---|---|---|
| `OPT-QDB-10a` | `🔴 OPEN` | `P1` | [indexing.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/query/indexing.rs#L11-L100) | `QuinIndex::from_slice` copies full slice (`to_vec()`), 4× SipHash `HashMap<u64, Vec<usize>>` | CSR arrays (`keys`/`offsets`/`rows`) + open-addressed FxHash + borrow `&[NQuin]` |
| `OPT-QDB-10b` | `🟡 PARTIAL` | `P1` | [shacl_compiler.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/query/shacl_compiler.rs#L74-L150) (`L231-L240`) | **Fixed:** Hoisted `SystemTime::now()` + `evaluate_deontic_contract` outside loop (`deontic_verdict_matches`). **Open:** Epistemic constraint path if applicable | Hoist epistemic contract evaluation similarly |
| `OPT-QDB-10c` | `🟡 PARTIAL` | `P1` | [storage.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/storage.rs#L16-L75) | **Fixed:** Reuses `scratch: Box<QualiaSuperBlock>` + `copy_from_slice`. **Open:** Batched `flush_sync()` | Defer `sync_data()` until explicit flush |
| `OPT-QDB-10d` | `🟡 PARTIAL` | `P1` | [crc32c.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/container_10d/crc32c.rs#L37-L124), [integrity.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/container_10d/integrity.rs#L64-L82) | **Fixed:** `crc32c_update` now uses x86_64 SSE4.2 + aarch64 CRC + slicing-by-8 fallback (~30–50× faster). **Open:** `integrity.rs` double-pass file/section hashing | Eliminate redundant full-file re-hash when all section CRCs are verified |
| `OPT-QDB-10e` | `🔴 OPEN` | `P1` | [q42_volume.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/q42/q42_volume.rs#L493-L518) | Per-SuperBlock `Vec<NQuin>` alloc + unaligned reads | 16 B aligned `AlignedSuperBlock` + `bytemuck::cast_slice` + `_into` API |
| `OPT-QDB-10f` | `🟡 PARTIAL` | `P1` | [qecp.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/crypto/network/qecp.rs#L204-L207), [qualia-core-db/Cargo.toml](file:///C:/github/qualiaDB/crates/qualia-core-db/Cargo.toml#L223-L246) | **Fixed:** `verify_qecp87` now verifies cheap `Ed25519` before `mldsa87::verify`. **Open:** Feature-gate `pqc-slh-dsa`/`pqc-full` + RustCrypto/FIPS consolidation | Gate 12 `fips205` parameter sets behind feature flag |
| `OPT-QDB-10g` | `🟡 PARTIAL` | `P1` | [qualia-p64-scorer/src/lib.rs](file:///C:/github/qualiaDB/crates/qualia-p64-scorer/src/lib.rs#L98-L103) | **Fixed:** `canonical_default` sets `forbidden_tokens: &[]`, cutting scan passes in half (`368 → 184`). **Open:** Single-pass Aho-Corasick | Replace per-token dual comment-stripping with `#![no_std]` Aho-Corasick |
| `OPT-QDB-10h` | `🔴 OPEN` | `P2` | [webizen_bytecode.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen_bytecode.rs#L94-L192), [graph_accel/cpu.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/query/graph_accel/cpu.rs#L6-L64) | Re-decodes bytecode per quin; radix sort makes 9 heap allocs + dead `out_keys` | Pre-decode `[CompiledOp; 16]`; caller scratch + skip constant byte passes |
| `OPT-QDB-10i` | `🟡 PARTIAL` | `P2` | [zns_storage.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/zns_storage.rs#L273) | **Fixed:** LBA calculation bug fixed (`zone.zone_start_lba + write_position / 4096`). **Open:** Hardcoded `4096` sector size & `data.to_vec()` copy | Use `device_info.sector_size as u64` + pooled buffers |
| `OPT-QDB-10j` | `🔴 OPEN` | `P2` | `crates/qualia-core-db/src/specialized_libs/` (584 files / 8.2 MB) | Zero `rayon`/`par_iter` uses despite `rayon` dep; `String`-keyed matrix storage | Gate `par_iter` behind `not(wasm32)`; `u64` keys on hot matrix paths |
| `OPT-QDB-10k` | `🔴 OPEN` | `P2` | [ethology.rs](file:///C:/github/qualiaDB/crates/qualia-p64-runtime/src/ethology.rs#L242-L249), [verify.rs](file:///C:/github/qualiaDB/crates/qualia-p64-trunks/src/verify.rs#L57-L84) | `O(N)` `find_individual` scan; scalar checked `i128` MACs in O-LoRA | Fixed `[Option<(u64, u16)>; 512]` open-addressed table; hoist overflow bounds |

---

## 2. VibeScript Engine, `vibe-wasm`, & `webizen-render` (`qualiaDB` crates)

### OPT-VIBE-01 — Unboxed `Value` Enum (~120 B per Stack Slot)
- **Status:** `🔴 OPEN`
- **Severity / ROI Tier:** `P0 Critical` · Memory / CPU
- **Location:** [value.rs](file:///C:/github/qualiaDB/crates/vibe/src/value.rs#L27-L38) (`L27-L38`, `L75-L81`, `L327-L332`, `L373-L449`)
- **Recommended Optimisation:** Box rare/heavy variants to shrink `Value` to 24–32 B; adjust semantic billing constants in `native_budget.rs:25` if fixed per-cell metering is required.

### OPT-VIBE-02 — `Vm::exec_op` Per-Call Re-Validation, Per-Op `String` Clones & Recursive `call_user`
- **Status:** `🔴 OPEN`
- **Severity / ROI Tier:** `P0 Critical` · CPU / Memory
- **Location:** [vm.rs](file:///C:/github/qualiaDB/crates/vibe/src/bytecode/vm.rs#L151) (`L193`, `L266-L289`, `L429-L438`, `L491-L559`, `L611-L617`, `L851-L955`); [task_admission.rs](file:///C:/github/qualiaDB/crates/vibe/src/bytecode/task_admission.rs#L56-L117)
- **Recommended Optimisation:** Validate chunks once into a `VerifiedChunk<'a>` newtype; add `get_string_const_ref(&self, idx) -> &'a str`; flatten `call_user` to an iterative frame stack using `base_sp` offsets; use stack `[Value; 8]` for small `call_host` arg lists.

### OPT-VIBE-03 — `ExtensionRegistry::with_builtin_providers()` Rebuilt Per VM/Engine & Heavy ABI Marshaling
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P1 High` · CPU / Memory
- **Location:** [eval_router.rs](file:///C:/github/qualiaDB/crates/vibe/src/extension_registry/eval_router.rs#L66-L73) (`L199-L299`, `L349-L463`), [dispatch_adapter.rs](file:///C:/github/qualiaDB/crates/vibe/src/extension_registry/dispatch_adapter.rs#L78), [bind/dispatch.rs](file:///C:/github/qualiaDB/crates/vibe/src/bind/dispatch.rs#L26-L39)
- **Verification Note (2026-12-31 Rev 3):** Added `ExtensionRegistry::builtin_providers() -> &'static ExtensionRegistry<'static>` backed by `OnceLock`. Remaining: wiring callers (`Vm::new`, `Engine::new`, `vibe-lsp`), caching `PreparedCallHandle` per PC, and typed slice ABI fast paths.

### OPT-VIBE-04 — Lexer Rebuilds 8 `HashMap`s Per Non-English Identifier; `O(N²)` Constant Interning
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P1 High` · CPU / Memory
- **Location:** [lex.rs](file:///C:/github/qualiaDB/crates/vibe/src/lex.rs#L702-L709), [bytecode/op.rs](file:///C:/github/qualiaDB/crates/vibe/src/bytecode/op.rs#L376-L399), [eval/call.rs](file:///C:/github/qualiaDB/crates/vibe/src/eval/call.rs#L272) (`L298-L299`, `L560-L561`)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** `is_keyword_in` (`lex.rs:705-706`) now caches `LocaleRegistry::default()` in `static REG: OnceLock<LocaleRegistry>`, eliminating 8 `HashMap` rebuilds per non-English identifier token.
  - **What remains open:** English keyword linear scan, `O(N²)` `Chunk::add_string` in `bytecode/op.rs`, and `aliases`/`enums` `HashMap` clones per call/lambda iteration in `eval/call.rs`.

### OPT-VIBE-05 — `vibe-wasm`: `wasm-opt = false` (1.42 MiB) & Double-JSON Parse
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P1 High` · Build / Binary Size / CPU
- **Location:** [vibe-wasm/Cargo.toml](file:///C:/github/qualiaDB/crates/vibe-wasm/Cargo.toml#L16-L23), [vibe-wasm/src/lib.rs](file:///C:/github/qualiaDB/crates/vibe-wasm/src/lib.rs#L930-L936) (`L1161-L1165`), artifact `vibe_wasm_bg.wasm` (**1,483,981 bytes** baseline)
- **Verification Note (2026-12-31 Rev 3):** Removed `serde-wasm-bindgen`, gated `serde` to non-`wasm32`, enabled `wasm-opt = ["-Oz", "--enable-bulk-memory", "--enable-nontrapping-float-to-int"]`, and added `parse_edit_value(&serde_json::Value)` removing double JSON serialization/parse in `parse_edits_json`. Remaining: batch `Reflect::set` / JSON bridge & reuse `thread_local!` `LocalHost`.

### OPT-WR-01 — `webizen-render::render_vertices` Acquires/Submits/Presents Per Primitive
- **Status:** `🔴 OPEN`
- **Severity / ROI Tier:** `P0 Critical` · GPU / CPU
- **Location:** [draw.rs](file:///C:/github/qualiaDB/crates/webizen-render/src/wgpu_renderer/draw.rs#L226-L363)
- **Recommended Optimisation:** Batch all primitives into a single ring-allocated vertex buffer and one `RenderPass` per frame, submitting and presenting once at `end_frame()`.

### OPT-WR-02 — `stream_state_fingerprint` Hashes Up to 256 MiB Byte-by-Byte Twice Per Update
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · CPU / IO
- **Location:** [volumetric_hmc.rs](file:///C:/github/qualiaDB/crates/webizen-render/src/volumetric_hmc.rs#L474-L485), [volumetric_hmc_stream.rs](file:///C:/github/qualiaDB/crates/webizen-render/src/volumetric_hmc_stream.rs#L39) (`L216-L241`)
- **Verification Note (2026-12-31 Rev 2):** `state_fingerprint: u64` is now computed **once** during `build_texture_stream_state` via `compute_stream_state_fingerprint` and returned in `O(1)` by `stream_state_fingerprint` (`L239-L241`). *(Optional follow-up: upgrade initial one-shot FNV-1a loop to word-width hash or BLAKE3 for faster initial load on 256 MiB bundles.)*

### OPT-WR-03 — `scene_preview`, Synchronous `poll(wait_indefinitely)`, `try_shared_gpu` & MSDF Atlas
- **Status:** `🔴 OPEN`
- **Severity / ROI Tier:** `P1–P2` · GPU / Memory
- **Locations:** [scene_preview.rs](file:///C:/github/qualiaDB/crates/webizen-render/src/wgpu_renderer/scene_preview.rs#L225-L385), [readback.rs](file:///C:/github/qualiaDB/crates/webizen-render/src/wgpu_renderer/readback.rs#L58-L137), [renderer.rs](file:///C:/github/qualiaDB/crates/webizen-render/src/wgpu_renderer/renderer.rs#L175-L265) (`L487`), [vector_pipeline.rs](file:///C:/github/qualiaDB/crates/webizen-render/src/geo_viewport/vector_pipeline.rs#L265-L298)
- **Recommended Optimisation:** Single batched vertex upload in `scene_preview`; persistent double-buffered readback ring + deferred drop on resize; reuse `try_shared_gpu()` in `WgpuRenderer::new()`; cache MSDF atlas bytes in `OnceLock` and share GPU texture per device.

---

## 3. `vibe-script` Tooling (`vibe-lsp`, `vibe-play`, `vibe-docs`, `vibe-tooling`)

> **Bonus Cross-Repo Fix:** `vibe-script/Cargo.lock` has updated its `etalon` git pin from `6358af575615` → **`b91fdf3052fd`** (matching `etalon` HEAD and `qualiaDB`).

### OPT-VS-01 — Missing `[profile.release]` & `[profile.webizen-*]` Profiles
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P1 High` · Build / Binary Size
- **Location:** [vibe-script/Cargo.toml](file:///C:/github/vibe-script/Cargo.toml#L18-L23)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** Added `[profile.release]` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `incremental = false`).
  - **What remains open:** Canonical `[profile.webizen-*]` profiles are still absent if needed for host profile parity.

### OPT-VS-02 — `vibe-lsp` Full-Doc Sync, `O(D·N)` Positions, Doc Clones & Registry Rebuild Per Request
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P1 High` · CPU / IO
- **Location:** [server.rs](file:///C:/github/vibe-script/crates/vibe-lsp/src/server.rs#L48-L155), [catalog_intel.rs](file:///C:/github/vibe-script/crates/vibe-lsp/src/catalog_intel.rs#L84-L132)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** Added `LineIndex` (`partition_point` `O(log L)` byte-offset→LSP position lookup) reused across all diagnostics in `get_diagnostics_for_target`, and cached `DEFAULT_COMPLETIONS` (including `ExtensionRegistry::with_builtin_providers()`) in `OnceLock`.
  - **What remains open:** `textDocumentSync: 2` (incremental sync), borrowing `&str` instead of cloning full doc `String`s on completion/hover/codeAction, and caching `ExtensionRegistry` for hover/non-default completion paths.

### OPT-VS-03 — Unused `serde` Dep, `vibe-play` Framing/Body Cap, `vibe-docs` `insert(0)` & `vibe-tooling`
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P2–P3` · Build / CPU / IO
- **Locations:** [vibe-docs/src/main.rs](file:///C:/github/vibe-script/crates/vibe-docs/src/main.rs#L36-L47), [vibe-play/src/main.rs](file:///C:/github/vibe-script/crates/vibe-play/src/main.rs#L81-L185), [vibe-lsp/Cargo.toml](file:///C:/github/vibe-script/crates/vibe-lsp/Cargo.toml#L12), [vibe-tooling/src/lib.rs](file:///C:/github/vibe-script/crates/vibe-tooling/src/lib.rs#L111-L147)
- **Verification Note (2026-12-31 Rev 3):**
  - **What was fixed:** `vibe-lsp/Cargo.toml` removed unused `serde` (`derive`). `vibe-docs` replaced `O(L²)` `doc_lines.insert(0, ...)` with `push` + `reverse()`. `vibe-play` added incremental `scan_from` (`O(H)` header scan), `MAX_BODY_BYTES = 16 MiB` (`413`), and `OnceLock` caches for `/api/extensions` and `/api/extensions/all`.
  - **What remains open:** Using `serde_json::to_writer` in `vibe-tooling::manifest_bytes`; optional multi-threaded accept & static caching in `vibe-play`.
