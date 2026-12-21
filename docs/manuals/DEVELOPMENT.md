# Development Guide

Build, test, benchmark, and contribute to QualiaDB / Webizen.

_Branch: `0.0.41.6` | Last updated: 2026-12-21_

---

## Prerequisites

| Tool | Required for | Notes |
|---|---|---|
| [Rust](https://rustup.rs/) | Everything | Workspace includes Rust 2024 edition crates; CI uses stable / `1.99.1` (`etalon-vibe.yml`) |
| [wasm-pack](https://rustwasm.github.io/wasm-pack/installer/) | WASM browser build | Workspace pins `wasm-bindgen = "=0.2.129"` |
| Aether CLI | Webizen Studio | Primary shipped desktop target (`crates/webizen-studio`; library pinned `=0.8.0-alpha.3`) |
| Node.js ≥ 24 | Docs test suite, API explorer | Matches `package.json` `engines.node >= 24` |
| Tauri CLI (decoupled) | External `webizen-desktop` repo only | `webizen-desktop` is no longer in this workspace; its release workflow here is disabled |

### Sibling repositories & workspace exclusions (required)

Root `Cargo.toml` (`[workspace.dependencies]`) depends on three pinned sibling git repositories:
- `mediaprophet/etalon` at rev `12b1bdc672d9769ae811e8fb01d21a17bf52a309` (18 etalon crates + `prism`)
- `mediaprophet/anvil` at rev `4f41c2907a5ef433ab8c28d8d160a275f82c632f` (`anvil-core`, `vault-security` feature)
- `mediaprophet/Aether` at rev `afceb624fc115291cbf05367b93fca83c9fba7b3` (`aether =0.8.0-alpha.3`)

A first build requires network access to those repositories (there is no offline build from this repository alone). Three directories are excluded from the default Cargo workspace (`Cargo.toml` `exclude`) and build separately: `crates/qualia-etalon-sensing-bridge`, `applications/sensing-inspect`, and `tools/accelerator-harness` (aligned to the same `etalon` revision `12b1bdc672d9…`).

---

## Build from Source

### Native CLI (all platforms)

```bash
cargo build --release -p qualia-cli
./target/release/qualia-cli --help
```

### Webizen Studio desktop app (primary shipped desktop target)

```bash
cd crates/webizen-studio
dx build --release

# Or to run in development mode:
dx serve --platform desktop
```

### WASM browser module

**Main portal + LLM engine** (`docs/pkg/qualia/` — spatial demo, U3 acoustic, **and the WASM
WebGPU LLM**). Use the script — it sets the SIMD/8 MB-stack/4 GB-memory RUSTFLAGS the LLM call
tree needs and publishes the canonical `qualia.*` names:

```powershell
./scripts/package-qualia-wasm.ps1
# = wasm-pack build … --no-default-features --features portal,wasm-llm,wasm-logic,wasm-scientific
```

**Full playground** (the 6 science evaluators + API explorer + the LLM/q42 exports). This is the
shared `docs/playground/qualia_core_db.*` artifact imported by `science-playground.html`,
`benchmark.html`, `llmdemo`, etc. — keep it a strict **superset** (no science export dropped):

```powershell
$env:RUSTFLAGS = "-C target-feature=+simd128 -C link-arg=-zstack-size=8388608 -C link-arg=--max-memory=4294967296"
wasm-pack build crates/qualia-core-db --target web --out-dir pkg-playground --release -- `
  --no-default-features --features portal,wasm-llm,wasm-logic,wasm-scientific,wasm-playground
cp crates/qualia-core-db/pkg-playground/qualia_core_db.{js,d.ts} docs/playground/
cp crates/qualia-core-db/pkg-playground/qualia_core_db_bg.wasm{,.d.ts} docs/playground/
```

#### Browser LLM (P64 AOT)

The browser compiles GGUF to canonical P64 v3 through
`compileGgufToP64`, caches it with `loadOrCompileP64`, and boots the WebGPU
engine from the validated container. GGUF remains a direct-load fallback.
Historical Q42-named exports are retained as P64 aliases.

The WASM target and full playground bundle build successfully. The remaining
real-model WebGPU release checks are tracked in
[`p64-q42-inference-pipeline.md`](p64-q42-inference-pipeline.md).

Key sources are `gguf_bridge/`, `q42/p64_weight.rs`,
`shaders/fused_attention.wgsl`, `shaders/fused_transformer.wgsl`, and
`shaders/fused_ffn.wgsl`.

**Headless verification harnesses** (Playwright + Chrome WebGPU):

```bash
node agent-tools/wasm-mc2-test.mjs          # decode coherence + tok/s (wasm-llm-test.html)
WASM_MODEL=models/smollm2-360m-instruct-q8_0.gguf node agent-tools/wasm-mc2-test.mjs  # quant check
node agent-tools/llmdemo-test.mjs           # intended end-to-end gate: GGUF→P64→OPFS→generate
node agent-tools/gguf-types.mjs <model.gguf>  # dump per-tensor quant types
```

Manual: [`qualia-wasm-portal.md`](qualia-wasm-portal.md). Verify: `node docs/tests/phenomenal-verify.mjs`.


### Feature Flags

The 10D tensor system and related components can be enabled via Cargo feature flags:

```bash
# Enable 10D tensor coordinate system
cargo build --features tensor-10d

# Enable GPU acceleration (CUDA/Metal/Vulkan)
cargo build --features tensor-gpu

# Enable NPU acceleration (Neural Engine)
cargo build --features tensor-npu

# Enable all tensor features
cargo build --features tensor-10d,tensor-gpu,tensor-npu

# Enable sanctuary cryptography
cargo build --features sanctuary-crypto
```

**Feature Descriptions:**
- `tensor-10d`: Enables the 10D tensor coordinate system [q, v, w, x, y, z, t, α, μ, σ] and all tensor operations
- `tensor-gpu`: Enables GPU acceleration for tensor operations via CUDA, Metal, or Vulkan
- `tensor-npu`: Enables NPU acceleration for tensor operations (Apple Neural Engine, etc.)
- `sanctuary-crypto`: Enables sanctuary lane cryptography with PBKDF2 key derivation and AEAD ciphers


### Cross-platform CI builds (recommended for releases)

GitHub Actions (`.github/workflows/release-cli.yml`, `release-desktop.yml`, `release-wasm.yml`) builds on tag push:

- `qualia-cli` Debian Native (`container: debian:bookworm`, `glibc >= 2.36`):
  - `webizen-native-host` (`amd64`, `arm64`) -> `qualia-cli_<ver>_amd64.deb`, `qualia-cli_<ver>_arm64.deb`
  - `webizen-native-iot-headless` (`arm64`, `armhf`, `opt-level = "z"`) -> `qualia-cli-iot-headless_<ver>_arm64.deb`, `qualia-cli-iot-headless_<ver>_armhf.deb`
- `qualia-cli` Windows (`x86_64-pc-windows-msvc`) & macOS (`x86_64-apple-darwin`, `aarch64-apple-darwin`)
- Six Canonical Webizen Native Debian Profiles (`[profile.webizen-host]`, `[profile.webizen-desktop]`, `[profile.webizen-subsystem]`, `[profile.webizen-mobile]`, `[profile.webizen-iot-headless]`, `[profile.webizen-iot-display]`)

```bash
git tag v0.0.41
git push origin v0.0.41
```

### Cross-compiling the CLI locally (Windows → Debian Bookworm Linux)

```powershell
cd scripts/cross-linux
.\build-debian.ps1 -Profile webizen-native-host -Arch amd64
.\build-debian.ps1 -Profile webizen-native-iot-headless -Arch arm64
```

### Serve the local docs / API explorer

```powershell
.\docs\tests\run-local.ps1 -Serve -Port 8765
# API Explorer: http://localhost:8765/api-explorer/
```

---

## CLI Command Reference

```bash
# ── Streaming RDF → Q42 ingestion ─────────────────────────────────────
qualia-cli import data.ttl output.q42 --progress text
qualia-cli import data.ttl output.q42 --job-dir ./jobs/data --progress json
qualia-cli ingest-job status ./jobs/data
qualia-cli ingest-job continue ./jobs/data                 # restartable after interruption
qualia-cli verify-graph --input data.ttl --dataset output.q42 --memory-mib 32 --temp-gib 24

# ── Mapped tabular ingestion (writes beside the source) ───────────────
qualia-cli ingest csv people.csv --map people-shape.ttl
qualia-cli ingest json people.json --map people-shape.ttl

# ── Inspection & volume ops (unified v4) ───────────────────────────────
qualia-cli q42 inspect output.q42            # header, flags, lex, FIDX/PIDX
qualia-cli q42 verify output.q42 --level full # layered SuperBlock / volume-set walk
qualia-cli q42 magnet output.q42             # fail-closed public magnet
qualia-cli q42 compact output.q42            # rewrite to current v4
qualia-cli inspect output.q42                # decode and display Quin fields
qualia-cli dump output.q42                   # stream-dump raw Quins
qualia-cli export-solid --input output.q42 --output ./solid-pod/ # W3C Solid LDP export

# ── Querying ───────────────────────────────────────────────────────────
qualia-cli query sparql output.q42        # interactive SPARQL query

# ── Daemon ─────────────────────────────────────────────────────────────
qualia-cli daemon start                   # start on http://localhost:4242
qualia-cli daemon stop

# ── Capability profiles ────────────────────────────────────────────────
qualia profile compile profile.jsonld profile.qchk
qualia profile list
qualia profile inspect profile.qchk

# ── Resource catalog (LLMs, ontologies, SPARQL endpoints) ─────────────
qualia resources list llms
qualia resources list ontologies
qualia resources list sparql
qualia resources show <id>
qualia resources download <id>           # streams → GGufSharder → WAL
qualia resources import-ontology <id>   # download + SHACL-validate + ingest

# ── Webizen / identity workflows ──────────────────────────────────────
qualia webizen init
qualia webizen ingest
qualia webizen validate-gitmark
qualia webizen publish-ipfs
qualia webizen seed-webtorrent
qualia webizen dns-frontdoor             # generate did:web + DNS TXT records

# ── Benchmarks ────────────────────────────────────────────────────────
qualia bench --suite full
qualia benchmark --suite full            # alias
```

Full subcommand list: `qualia --help`

---

## Testing

### Run the full test suite

```bash
cargo test -p qualia-core-db
```

The `qualia-core-db` test suite covers SPARQL, SHACL, biosciences/biomedical/chemistry engines, SPARQL-Star, temporal graph queries, WAL/DAG linking, and WASM bridge paths. Use the current CI result rather than a hard-coded count when reporting coverage.

### Run SPARQL-specific tests

```bash
cargo test -p qualia-core-db sparql
```

### Run the browser test suite

```powershell
.\docs\tests\run-local.ps1 -Serve -Port 8765
# Open http://localhost:8765/tests/ — 271-test suite (WASM/Native/Both modes)
```

### Run Criterion micro-benchmarks

```bash
cargo bench -p qualia-core-db
```

---

## Benchmarking

### Native harness (authoritative)

```bash
qualia bench --suite full
```

- Exercises: Lazy SuperBlock scans (LZ4 40 KB blocks), mmap point queries, two-hop graph traversal, filter queries, and live sysinfo RSS telemetry (WebSocket on `:9090`).
- Output: `docs/llm_benchmark_results.json` (12 categories including rights, escrow, and Nym tests).
- Visualisation: open `docs/benchmark.html` or `docs/benchmark_visualizer.html` for the live block heatmap and dashboard.

### Testing with large datasets

```powershell
# Download reference datasets (2 GB – 12 GB):
./scripts/fetch_massive_datasets.ps1
```

```bash
# Ingest DBpedia with a durable checkpoint:
qualia-cli import ./data/mappingbased-objects.ttl.bz2 ./data/dbpedia.q42 --job-dir ./jobs/dbpedia --segment-mib 512

# Memory-mapped query:
qualia-cli query sparql ./data/dbpedia.q42
```

### Building the WordNet playground dataset

```bash
bash scripts/fetch_wordnet.sh --subset 100000
# Outputs: one unified v4 wordnet.q42 (lex + bidx + LZ4 SuperBlocks inside)
```

Rebuild the WASM module after updating the dataset:

```bash
wasm-pack build crates/qualia-core-db --target web \
  --out-dir ../../docs/playground --no-typescript
```

Commit `docs/playground/` artefacts to trigger a GitHub Pages deploy.

---

## Running the Daemon Locally

The native daemon listens on `http://localhost:4242`. Endpoints include `/health`, `/query` (SPARQL), `/update`, `/vibe/capabilities`, `/chat/publish`, `/chat/pull`, and WebTorrent routes. The Vibe capability endpoint is open in development mode; production requests require a local `X-Qualia-Token`.

```bash
cargo run --release -p qualia-cli -- daemon start
```

The browser may probe a paired daemon only after a user gesture. A standalone browser graph is an isolated snapshot, not a persistent native graph transaction; see [WASM capability profiles](wasm-capability-profiles.html).

---

## GPU Inference

In-process LLM inference uses a platform-specific GPU backend selected at startup:

| Platform | Backend | Notes |
|---|---|---|
| Windows x86_64 | DirectML 1.15 | `directml_bridge.rs`; requires D3D12-capable GPU |
| macOS (Apple Silicon) | Accelerate / AMX | `metal_bridge.rs`; `cblas_sgemm` via Accelerate framework |
| Linux / all others | wgpu / Vulkan | `gguf_bridge.rs` + `fused_transformer.wgsl` shader |
| WASM | Profile-dependent WebGPU / fallback | Browser surfaces use the compiled capability profile; the native real-model path and browser fallback are documented separately |

The backend selection is automatic and falls through in priority order: DirectML → Accelerate → wgpu. No configuration required.

Model weights are loaded through a resident GGUF or explicitly mounted P64 mmap. The `LocalLlmAgent` runs a Phase 8 bifurcated autoregressive loop with a mid-generation Webizen Sentinel rollback channel. See [`p64-q42-inference-pipeline.md`](p64-q42-inference-pipeline.md) for the full inference pipeline.

---

## SPARQL Development

The SPARQL engine lives in `crates/qualia-core-db/src/sparql_*.rs`. Key modules:

| Module | Purpose |
|---|---|
| `sparql_parser.rs` | SPARQL 1.1 + RDF-Star parser |
| `sparql_ast.rs` | AST types |
| `sparql_planner.rs` | Query planner |
| `sparql_executor.rs` | Executor (joins, filters, aggregates) |
| `sparql_aggregates.rs` | GROUP BY / aggregate functions |
| `sparql_filter.rs` | FILTER expression evaluation |
| `sparql_update.rs` | SPARQL Update (INSERT/DELETE DATA) |
| `sparql_endpoint.rs` | HTTP SPARQL endpoint (port 4242 `/query`) |
| `sparql_did.rs` | DID-authenticated federation |
| `sparql_federated.rs` | SERVICE clause federation |
| `sparql_results.rs` | SPARQL JSON / XML result serialisation |
| `sparql_extensions.rs` | Qualia-specific extension functions |
| `sparql_mm.rs` | Multimedia / modality extensions |
| `sparql_websocket.rs` | WebSocket-based live SPARQL subscriptions |
| `sparql_shacl.rs` | SHACL validation integrated into query |

SPARQL-Star tests: `crates/qualia-core-db/tests/sparql_star_tests.rs`

---

## RDF Parsers

Supported RDF input formats for `qualia-cli import`:

| Format | Module | Notes |
|---|---|---|
| Turtle / Turtle-Star | `turtle_star.rs` | Default RDF format |
| N-Triples / N-Triples-Star | `ntriples_star.rs` | |
| N-Quads / N-Quads-Star | `nquads_star.rs` | Named graphs |
| TriG / TriG-Star | `trig_star.rs` | Named graphs + RDF-Star |
| N3 | `n3_star.rs` | N3Logic rules |
| JSON-LD | `json_ld_stream.rs` | Streaming |
| CBOR-LD | `cbor_parser.rs` | Zero-alloc, offline |

---

## Build status

Do not treat this manual as a static build-status ledger. The CI workflows and the commands above are the current source of truth; record a failing crate, target, command, and log link in the issue or tracking document that owns it. This avoids leaving historical resolution failures in public setup instructions after they have been fixed.

---

## AI Agent Orientation

Required reading before modifying any code:

- [`CLAUDE.md`](../../CLAUDE.md) — primary orientation for Claude Code. Covers the LLM inference stack, backend modes, bifurcated compute, Webizen VM gates, daemon port, and core invariants.
- [`AGENTS.md`](../../AGENTS.md) — multi-agent coordination. Covers immovable rules, Quin bit layout, known inconsistencies, and per-module guidance.

These supersede the older `AI_INSTRUCTIONS.md`.

---

## Releases & Versioning

- **Current branch:** `0.0.40`
- **Release config:** `release.toml` (cargo-release)
- **Release notes:** [CHANGELOG.md](../../CHANGELOG.md)
- **CI:** `.github/workflows/release.yml` — builds on tag push (Windows, macOS, Linux)

To cut a release:

```bash
git tag v0.0.40
git push origin v0.0.40
```

ADRs (Architectural Decision Records): [`docs/manuals/adr/`](adr/)
