# Webizen N-Dimensional Renderer & Spatial Lens (`SPP`) SDK Specification

- **Spec ID:** `WCTS-0044`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `anvil@0.0.41.6`, `Aether`
  - **Implemented:** `qualia_core_db::render` (`projection`, `pga` CPU oracle, `contract`, `spectral`, `acoustic`, `standpoint`, `telemetry`, `control`, `physics`, `navigation`, `authoring`, `model_substrate`, `portal`); `webizen-render` (`VolumetricRenderer`, `scene_contract`, `math`, `pipeline`, `shaders`, `audio_contract`); **Etalon** GPU stack (`etalon`, `etalon-core`, `etalon-hal`, **Prism** shader translator, `etalon-wgsl-forge` WESL linker + `semantic_capsules`, `etalon-render`); frozen GPU ABI records (`Matter64Record` 64 B, `EmfWaveState` 80 B, `CohortDescriptor` 32 B, `FluidPressureField` 48 B, `InstructiveDirectionEnvelope` 64 B); `.10d` `MAT5`/`MM64`/`MSHL` v2 and `WP-SOTA-01..15` / `12B` optical/physics foundation.
  - **Proposed:** Complete standalone extraction of `qualia-render`, full `WP-SOTA-16..22` correlated wind-thermal-acoustic GPU compute dispatch, and final **Aether** native surface compositor swap-chain integration across all `webizen-os-shell` lenses.
- **Canonical Namespaces:** `https://ns.civics.au/etalon/compute#` (`etalon:`), `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/hmc-index#` (`qhmc:`), `https://ns.civics.au/anvil/hardware#` (`anvil:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

> **Revision Note (v1.0.0):** This revision migrates the SDK specification completely to **Etalon** (`etalon` + `etalon-render`) and **Prism** (retiring upstream `wgpu 29`, `naga`, Tauri host assumptions, Node.js test harnesses, hardcoded CSS/HEX surface colors, 400–700 nm visible-only clamping, and legacy `"3D scene"` terminology in favor of **Characterized Place [`STEP`]** and **Spatial Lens [`SPP`]**).

---

## 1. Scope & Unified Etalon Architecture

The **Webizen N-Dimensional Renderer SDK** implements the **`SPP` (Spatial Lens — Sensory-Physical Projection)** operator $\Pi_{\text{obs}}: (M^{10} \times E^{10}) \to \mathbb{R}^3 \times \mathbb{R}_t \times S_{\text{sensory}}$ (`WCTS-0001` §3.2), projecting QualiaDB's 10D tensor manifold (`WCTS-0015`) and `.hmc` (`QBDL` v1) **Characterized Places (`STEP`)** and **Characterized Forms (`STEM-E`)** via **Projective Geometric Algebra (PGA)** and **Etalon** GPU pipelines.

Two deployment profiles share one unified engine:
1. **Native / Aether Host (Primary Production Profile):** Embedded by **Aether** (`packages/native` + `webizen-os-shell`, Poet, Synth) through `webizen-render` and `etalon-render` sharing a single physical **Etalon** GPU device (`gpu_context::shared_gpu()`) governed by **Anvil** `NodeProfile64` hardware capability tiers (`H0–H6`, `WCTS-0040`).
2. **WASM Portal (`feature = "portal"`):** `wasm32-unknown-unknown` build exposing `QualiaPortal` for browser compatibility viewports (declared separately from native no-JS/V8 qualification).

---

## 2. Shader & Compute Substrate: Etalon, Prism & `etalon-wgsl-forge` WESL

- **GPU Implementation (`etalon` + `etalon-render`):** All native GPU queues, storage/uniform buffers, DDGI irradiance probes, hardware/software ray tracing (RT), Sparse Virtual Texturing (SVT), Hierarchical Z-Buffer (HZB) occlusion culling, and compute dispatches run on **Etalon** (`mediaprophet/etalon`). Upstream `wgpu` is retired.
- **Shader Translation & Validation (`prism`):** Untrusted and composed WGSL/WESL shaders are validated and translated through **Prism** (`prism` + `etalon-prism-bridge`, replacing `naga`), preserving safe-boundary validation.
- **Modular WESL Composition (`etalon-wgsl-forge` + `semantic_capsules`, `WCTS-0041`):** Shaders are composed from prism-validated WESL modules and `qinst:SemanticInstrument` capsules (`WCTS-0032`) bound to `.10d` `MAT5`/`MM64` material tables and `.m64`/`.emf` physical buffers — never ad-hoc string concatenation or hardcoded artist HEX fallbacks.

---

## 3. One Projection, Many Lenses (`qualia_core_db::render::projection` & `pga`)

Every node's world position in a **Characterized Place (`STEP`)** is computed **once** via the PGA semantic-motor map `10D → 3D` (`manifold_world` / `semantic_motor_intrinsic`). Every lens — **Spatial Lens (`Volume3D`)**, **Page/Map Lens (`Plane2D`)**, and **Assistive Micro Lens** — projects that same manifold point:

- CPU `qualia_core_db::render::pga` is the **normative parity oracle**; GPU `projector.wgsl` MUST match within deterministic tolerance.
- **Standpoint-Gated Visibility (`STANDPOINT_{SPECTATOR, EPHEMERAL, DID, VAULT}`):** `motor_rq_gated` collapses unauthorized or `VAULT` nodes to the identity rotor by construction (surveillance-refusal invariant).
- **Epistemic & Deontic Gating:** `EpistemicState::{Collapsed, Pending, Sandbox}`, `tensor_deontic_lane(μ)`, and temporal slicing (`temporal_slice`) gate rendered visibility against `webizen:InformaticsFiduciary` policy.

---

## 4. Frozen Zero-Heap GPU ABI Layouts (`WP-SOTA-01..15` & `12B`)

All hot-path CPU↔GPU transfers use fixed-size, `#[repr(C)]`, `bytemuck::Pod` structs with zero heap allocation (`V1.9-V1.3-RECONCILIATION-BRIDGE.md` §6):

| Type | Size / Align | Owner / Spec | Role |
| :--- | :--- | :--- | :--- |
| **`Matter64Record`** | **64 B / 64 B** | `.m64` v2 / `WP-SOTA-12B` (`WCTS-0016`) | Density $\rho$, $E$, $G$, $\nu$, moisture/turgor, $c_p$, $k$, yield strength, biochemical marker, $\varepsilon_r$, acoustic velocities, damping $\eta$, porosity, $T$ (K), Kirchhoff $\varepsilon_{\text{LWIR}}$ |
| **`EmfWaveState`** | **80 B / 16 B** | `.emf` v4 / `WP-SOTA-12B` (`WCTS-0017`) | 8 parameterized arbitrary-Hz/nm spectral radiance bands, Stokes $[S_0..S_3]$, phase coherence, albedo, $\kappa(\lambda)$, $n(\lambda)$, $P_{\text{abs}}$, $\alpha_{\text{solar}}$, $\varepsilon_{\text{LWIR}}$, `waveband_profile_id` |
| **`CohortDescriptor`** | **32 B / 16 B** | `WP-SOTA-14` / `vibe::puppeteer::abi` | Addressable structural cohort (`instance_offset/count`, diameter band, `matter_id`, flexural rigidity $EI \propto r^4$, damping, wind/acoustic/thermal flags) |
| **`FluidPressureField`** | **48 B / 16 B** | `WP-SOTA-16` / `vibe::puppeteer::abi` | Unified atmospheric wind/pressure/humidity/temperature grid uniform |
| **`InstructiveDirectionEnvelope`** | **64 B / 16 B** | `WP-SOTA-16` / `vibe::puppeteer::abi` | VibeScript `aura`/`pulse` reduced-order Puppeteer envelope driving correlated 6-physics GPU compute |
| `Tensor10D` | **40 B** | `qualia_core_db::tensor` (`WCTS-0015`) | `[q, v, w, x, y, z, t, α, μ, σ]` manifold node (`TENSOR_STRIDE = 40`, `TensorBufferHeader` 32 B) |
| `Motor` / `RenderQuin` | **64 B / 64 B** | `webizen_render::math` | PGA rotor + translator / `#[repr(C, align(64))]` render atom |
| `CameraUniform` / `ObserverStandpoint` | **128 B / 128 B** | `qualia_core_db::render::telemetry` | Camera & standpoint aperture uniforms |
| `SystemTelemetry` | **48 B** | `qualia_core_db::render::telemetry` | Per-frame runtime telemetry |
| `PortalControlCommand` | **8 B** | `qualia_core_db::render::control` | Input-control-protocol ring command |
| `AcousticUniform` | **328 B** | `qualia_core_db::audio::acoustic_plane` | Spatialized `.qac` acoustic uniform |

---

## 5. Full-Spectrum Wave Physics & Emergent Colour (Retiring CSS & 400–700 nm Clamps)

1. **Full-Spectrum `.emf` (`WCTS-0017b`):** Radiance transport is NEVER restricted to human visible 400–700 nm. `EmfWaveState` + `qhmc:WavebandCoverageDescriptor` span arbitrary Maxwellian intervals (0 Hz geomagnetic, RF/UWB/Wi-Fi, THz, LWIR/MWIR/NIR thermal, visible 380–780 nm, UV, X-ray/micro-CT).
2. **Closed-Loop `.emf` ↔ `.m64` Energy Conservation:** Colour and shading emerge from complex refractive index $n(\lambda) + i\kappa(\lambda)$ and $\rho(\lambda) + \tau(\lambda) + \alpha(\lambda) = 1$, coupling absorbed flux $P_{\text{abs}}$ into `.m64` temperature $T$ and Kirchhoff LWIR emission $\varepsilon(\lambda, T) = \alpha(\lambda, T)$ (`MAT5` / `MM64` `.10d` sections).
3. **Fauna & Assistive Translation (`qdb:FaunaSensoriumProfile`):** The **Spatial Lens** projects objective physical `.emf`/`.qac` wavefields through observer-selected spectral response curves (human photopic/scotopic, non-human pollinator UV / pit-viper LWIR / polarization, or assistive cross-spectrum overlays) governed by Webizen comfort bounds.
4. **Legacy Compatibility Note:** Existing serde fields on `webizen_render::scene_contract::RenderScene` (such as string color properties) remain solely as a cold-boundary compatibility adapter for legacy `M0` sketches; calibrated `M2`/`M3` **Characterized Forms** MUST fail closed if legacy HEX color fallbacks are active (`WCTS-0033`).

---

## 6. Device Renderer & Progressive Streaming (`WP-SOTA-01..15`)

`VolumetricRenderer` + `etalon-render` provide:
- Offscreen & native Aether surface rendering (`VolumetricRenderer::new_offscreen`, linear RGBA8 caller-buffered readback `read_rgba8_into`, cold PNG/data-URI codecs);
- `MSHL` v2 meshlets + HZB occlusion + DDGI / RT global illumination + SVT streaming backed by `.hmc` `QBDL` v1 `Tier-0..4` progressive chunks (`WCTS-0020`);
- VRAM budget governance (`OperationalMode::{Full, Eco, Reserve}` via `gpu_context::VramLedger`) and **Anvil** `H0–H6` capability routing (`WCTS-0040`).

---

## 7. Conformance Verification (Native Rust — No Node.js Dependency)

A conformant implementation MUST pass native Rust tests (retiring legacy Node.js verification scripts):
1. **PGA Parity:** GPU `projector.wgsl` matches CPU `render::pga` oracle.
2. **Prism & Bind-Group Coverage:** All `@group/@binding` slots validated by Prism and `render::contract::assert_wgsl_bindings_covered`.
3. **Frozen ABI Sizes:** Compile-time `size_of` / `align_of` assertions on all §4 structs.
4. **Linear Offscreen Contract & Headless Safety:** Linear RGBA8 readback (`#808080` ≈ 128) and graceful `Err`/`None` when no GPU adapter is present.
5. **Command Line:** `cargo test -p qualia-core-db phenomenal_contract --lib` and `cargo test -p webizen-render`.

---

## 8. References

- [`WCTS-0001` — `human-centric-nomenclature.md`](human-centric-nomenclature.md)
- [`WCTS-0014` — `10d-container-standard.md`](10d-container-standard.md)
- [`WCTS-0015` — `q42-10d-tensor-standard.md`](q42-10d-tensor-standard.md)
- [`WCTS-0016` — `m64-matter-container.md`](m64-matter-container.md)
- [`WCTS-0017` — `emf-container-format.md`](emf-container-format.md) & [`WCTS-0017b` — `full-spectrum-field-contract.md`](full-spectrum-field-contract.md)
- [`WCTS-0040` — `anvil-hardware-capability-standard.md`](anvil-hardware-capability-standard.md)
- [`WCTS-0041` — `etalon-wgsl-wesl-shader-standard.md`](etalon-wgsl-wesl-shader-standard.md)
- [`WCTS-0052` — `aether-native-ui-chora-bridge-standard.md`](aether-native-ui-chora-bridge-standard.md)
