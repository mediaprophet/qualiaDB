# Etalon WGSL/WESL Shader Modularity, Semantic Capsules, GPU Sieve & Broadcast QC Standard

- **Spec ID:** `WCTS-0041`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification
- **Code Alignment Baseline:**
  - **Implemented:** `etalon@0.0.41.6` (`crates/etalon-wgsl-forge/src/{wesl_linker.rs,certify.rs,layout_verifier.rs,wesl_stdlib/anvil_bridge.rs,wesl_domains/mod.rs,wesl_triads/mod.rs,semantic_capsules/{mod.rs,registry.rs,reference_capsules.rs,shaders.rs}}`, `crates/etalon-nquin/src/{lib.rs,layout.rs,sieve.rs,radix.rs}`, `crates/etalon-gate-validator/src/lib.rs`); `WIP/docs/WGSL-WESL-STATE-OF-THE-ART-STANDARDS.md` (`STD-ETALON-WESL-SOTA-2026-12-12`).
  - **Proposed / Ongoing Integration:** Live-frame-loop wiring of all SOTA rendering passes and closed-loop `.emf`/`.m64` energy-conservation benchmarks inside `EtalonSceneGraph::render_frame` (`WP-SOTA-12B`, `WP-SOTA-14`, `WP-SOTA-15`, `WP-SOTA-16`); hardware GPU CI qualification beyond Mesa `lavapipe` headless Vulkan.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qinst: <https://ns.civics.au/qualiadb/semantic-instruments#>`, `https://ns.civics.au/qualiadb/phenomena#`, `https://ns.civics.au/license/PC-PAYDOWN-1.0`, bridged to `si: <https://ns.webizen.org/semantic-instrument/>`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / PC-PAYDOWN-1.0

---

## 1. Scope & Engineering Mandate

This specification defines the normative shader authoring, deterministic WESL modular linking, `prism` multi-backend compilation/validation, host-device POD ABI verification, specialist `qinst:SemanticInstrument` physics capsule registration, 48-byte `etalon-nquin` GPU sieve, and `etalon-gate-validator` broadcast quality-control standards across the Etalon GPU stack.

Every shader authored across `etalon`, `qualiaDB`, `hypermedia-production`, `synth`, and `poet` **MUST** uphold:
- **Zero Monolithic Duplication:** Reusable math, noise, SDF, tonemapping, and physics helpers **MUST** be authored as modular `.wesl` packages linked deterministically via `etalon-wgsl-forge::wesl_linker`.
- **Linear & Perceptual Color Discipline:** All lighting and compositing execute in linear space (`ACEScg` / linear sRGB) with perceptual Oklab/Oklch palette operations, AgX / ACES / PBR-Neutral tonemapping, Interleaved Gradient Noise (`IGN`) dithering, and analytical anti-aliasing (`dpdx`/`dpdy`/`fwidth`).
- **GPU Occupancy & Uniformity:** Branchless hot loops (`select`, `step`, `smoothstep`, `fma`), strict WGSL uniformity (`textureSampleLevel` inside non-uniform branches), 3-vertex `@builtin(vertex_index)` fullscreen triangles, and workgroup sizes in multiples of `64` (`(64,1,1)`, `(8,8,1)`, `(256,1,1)`).

---

## 2. Deterministic WESL Linking & `@if` Conditional Specialization (`wesl_linker.rs`)

`WeslModuleRegistry` registers named modules keyed by canonical `a::b::c` paths and produces a `LinkedWeslShader` (`wgsl`, `module_order`, BLAKE3 `source_hash`):

1. **Import Resolution & Cycle Rejection:** Supports `import a::b::c;` and `import a::b::{sym1, sym2};` with deterministic depth-first topological ordering and diamond deduplication. Any cyclic import fails closed with `WeslError::ImportCycle(Vec<String>)`; missing roots or imports fail closed with `UnknownModule` / `UnknownImport`.
2. **Conditional Specialization:** Supports `@if(FLAG)` / `@elif(FLAG)` / `@else` directives up to `MAX_CONDITIONAL_DEPTH = 64`, driven by a deterministic `BTreeMap<String, bool>` flag table.
3. **Header Hoisting:** `enable ...;`, `requires ...;`, and `diagnostic(...)` directives from all transitive modules are deduplicated and hoisted cleanly to the top of the emitted WGSL.
4. **Anvil Override Specialization (`wesl_stdlib/anvil_bridge.rs`):** Maps all 18 `ANVIL_OVERRIDE_NAMES` (`ANVIL_HW_PROFILE`, `FIDELITY_TIER`, `ASSURANCE_CLASS`, `WORKGROUP_SIZE`, `WORKGROUP_SIZE_X`, `WORKGROUP_SIZE_Y`, `SIMD_WIDTH`, `SIMD_SUBGROUP_WIDTH`, `USE_DP4A`, `USE_COOP_MATRIX`, `USE_HW_RT`, `ENABLE_SPECTRAL_STOKES_EMF`, `ENABLE_KULISCH_DETERMINISM`, `SANCTUARY_VIS_ONLY_GATE`, `MAX_VOLUMETRIC_STEPS`, `RENDER_LENS_MODE`, `COLOR_OUTPUT_ENCODING`, `EMF_OUTPUT_SINK_MODE`) through `prism::back::pipeline_constants::process_overrides`.
5. **Live Artistic Debug Block:** Binds 64-byte (`4 × vec4<f32>`, `#[repr(C, align(16))]`) `ArtisticDisplayDebugUniforms` (`etalon::std::artistic_debug`) for live exposure, tonemap curve, Oklab contrast/chroma, roughness/SSS, sun elevation, fBM warp, spring damping, dither gain, and diagnostic lens mode.

---

## 3. `prism` Multi-Backend Validation & Host-Device Layout Verification (`certify.rs`, `layout_verifier.rs`)

### 3.1 Multi-Backend Validation (`certify.rs` & `wesl_linker.rs`)

- **Prism IR Gate (`validate_wgsl`):** Parses WGSL via `prism::front::wgsl::parse_str` and validates with `ValidationFlags::all()` and `Capabilities::all()`, emitting a `ValidationReport` (`source_hash`, sorted `entry_points`, `binding_count`, `prism_validated`).
- **Multi-Backend Targets (`validate_linked_multi_backend`):** Validates linked WESL/WGSL across **WGSL -> SPIR-V** (`WeslError::SpirvEmit`) and, for `AnvilHwProfile::H0WasmWebGl2`, **WebGL2 GLSL ES 3.00** (`WeslError::GlslEmit`).
- **Offline Native Compilers (`validate_native`):** Optionally certifies emitted PTX (`ptxas`), HLSL (`dxc -T cs_6_0`), and MSL (`xcrun -sdk macosx metal`) shaders.
- **CPU Oracle Comparison (`compare_f32`):** Rejects non-finite tolerances/outputs; default `OracleTolerance { absolute: 1.0e-6, relative: 1.0e-5 }`.

### 3.2 Host-Device Struct Layout Verification (`layout_verifier.rs`)

Every shared Rust `#[repr(C)]` `bytemuck::Pod` uniform or storage struct **MUST** be verified against WGSL `std140`/`std430` rules using `verify_wgsl_struct_layout` or `assert_wgsl_struct_layout!`, which runs `prism::proc::Layouter` and fails closed on:
- `SizeMismatch`, `AlignmentMismatch`, `MissingField`, or `FieldOffsetMismatch` (preventing silent `vec3<f32>` alignment traps and host/device size drift).

---

## 4. Domain WESL Library & 17-Domain Triad Architecture (`wesl_domains/`, `wesl_triads/`)

Etalon organizes its 256-archetype shader catalog across modular domain libraries (`etalon::domain::*`) and three-stage GPU kernel triads (`wesl_triads/`):

- **11 Core Domain Modules (`ALL_WESL_DOMAIN_MODULES`):** `out` (`out_mastering.wesl`), `bio`, `fauna`, `flora`, `eco`, `cosmos`, `sense`, `quantum`, `poiesis`, `studio`, `vector`, plus 3 reference kernels (`ref_bio27_tissue`, `ref_flo11_20_foliar`, `ref_cos16_19_kerr`).
- **17 Domain Triad Modules (`wesl_triads/` — 16 specialized `.wesl` triad modules + `out_mastering` mastering triad across all 256 archetypes):**
  1. `bio_cellular` · 2. `bio_clinical` · 3. `cos_planetary` · 4. `cos_relativistic` · 5. `eco_atmosphere` · 6. `eco_geosphere` · 7. `fau_appearance` · 8. `fau_biomech` · 9. `flo_dynamics` · 10. `flo_radiative` · 11. `poi_made_world` · 12. `qnt_l6` (`L6QuantumPhysics`) · 13. `sen_empirical` · 14. `stu_grade_qc` · 15. `stu_optics` · 16. `vec_compute` · 17. `out_mastering` (`OUT-01..07` mastering/QC triad in `wesl_domains/out_mastering.wesl`).

---

## 5. Frozen §6.1–6.4 POD GPU ABI (`semantic_capsules/mod.rs`)

All five cross-agent physics/rendering storage records live in canonical WESL module `qinst::abi::frozen_records` (`FROZEN_ABI_MODULE_PATH`) and carry compile-time `size_of` / `align_of` assertions plus Prism `Layouter` verification:

### 5.1 `Matter64Record` — 64 Bytes (`#[repr(C, align(64))]`)
16 × 4-byte scalar fields (`offset 0..60`): `mass_density: f32`, `youngs_modulus: f32`, `shear_modulus: f32`, `poisson_ratio: f32`, `moisture_turgor_ratio: f32`, `thermal_capacity: f32`, `thermal_conductivity: f32`, `yield_strength: f32`, `biochemical_marker_id: u32`, `dielectric_permittivity: f32`, `acoustic_velocity_shear: f32`, `acoustic_velocity_bulk: f32`, `damping_loss_factor: f32`, `porosity: f32`, `temperature_k: f32`, `thermal_emissivity_lwir: f32`.

### 5.2 `EmfWaveState` — 80 Bytes (`#[repr(C, align(16))]`)
| Offset | Size | WGSL / Rust Type | Field |
| ---: | ---: | :--- | :--- |
| `0` | `32` | `array<f32, 8>` / `[f32; 8]` | `spectral_radiance` *(arbitrary wavebands — never clamped to 380–780 nm)* |
| `32` | `16` | `vec4<f32>` / `[f32; 4]` | `polarization_stokes` |
| `48` | `16` | `4 × f32` | `phase_coherence`, `scattering_albedo`, `extinction_coeff`, `refractive_index_real` |
| `64` | `16` | `3 × f32, u32` | `absorbed_power_w_m2`, `solar_band_absorptance`, `thermal_lwir_emissivity`, `waveband_profile_id` |

### 5.3 `CohortDescriptor` — 32 Bytes (`#[repr(C, align(16))]`)
8 × 4-byte fields: `instance_offset: u32`, `instance_count: u32`, `diameter_min_m: f32`, `diameter_max_m: f32`, `matter_id: u32`, `flexural_rigidity_ei: f32`, `structural_damping: f32`, `flags: u32`.

### 5.4 `FluidPressureField` — 48 Bytes (`#[repr(C, align(16))]`)
`cell_origin: vec4<f32>` (`0..16`), `cell_dimensions: vec4<f32>` (`16..32`), `grid_resolution: vec4<u32>` (`32..48`).

### 5.5 `InstructiveDirectionEnvelope` — 64 Bytes (`#[repr(C, align(16))]`)
`origin_and_radius: vec4<f32>` (`0..16`), `wind_vector_and_gust: vec4<f32>` (`16..32`), `time_bounds_and_phase: vec4<f32>` (`32..48`), `cohort_mask_and_flags: vec4<u32>` (`48..64`).

---

## 6. Specialist `SemanticCapsule` Registry & Three Reference Physics Capsules

`SemanticCapsuleRegistry` (`semantic_capsules/registry.rs`) binds `qinst:SemanticInstrument` (`rdfs:subClassOf si:SemanticInstrument`) capsules to Prism-verified WESL compute shaders and deterministic CPU reference oracles:

- **Fail-Closed `SemanticCapsuleManifest` Validation:** Rejects missing fields, `instrument_uri == release_id`, `format_version != "1.0.0"`, missing `prov_was_attributed_to`, missing `odrl_has_policy` (canonical: `https://ns.civics.au/license/PC-PAYDOWN-1.0`), `honesty_fail_closed != true`, empty `test_vectors`, missing WGSL entry point in Prism report, non-finite inputs, physical-bounds violations, and spectral conservation error $|\rho + \tau + \alpha - 1| > 10^{-5}$.
- **Three Reference `@compute @workgroup_size(64)` Physics Capsules (`reference_capsules.rs`):**
  1. **Euler-Bernoulli Branch-Cohort Sway** (`.../euler-bernoulli-branch-sway`, entry `euler_bernoulli_branch_sway_cs`): $I = \frac{\pi}{4} r^4$, $EI = E \cdot I$, $\delta = \frac{F L^3}{3 EI}$, $\omega_0 = \frac{(\beta_1 L)^2}{L^2} \sqrt{\frac{EI}{\rho \pi r^2}}$ with $(\beta_1 L)^2 = 3.5160152685$ (verifies $16\times$ rigidity scaling on doubled radius).
  2. **Kirchhoff Radiative-Thermal Balance** (`.../kirchhoff-radiative-thermal`): enforces $\rho + \tau + \alpha = 1$, $P_{\text{abs}} = \alpha E_{\text{inc}}$, $P_{\text{em}} = \varepsilon_{\text{LWIR}} \sigma (T_s^4 - T_{\text{sky}}^4)$ ($\sigma = 5.670374419 \times 10^{-8}\text{ W}\cdot\text{m}^{-2}\cdot\text{K}^{-4}$), $\frac{dT}{dt} = \frac{P_{\text{abs}} - P_{\text{em}}}{\rho d c_p}$.
  3. **Monin-Obukhov Forced Convective Cooling** (`.../monin-obukhov-convective-cooling`): $h_c(u) = h_0 + k_u u^{0.8}$, $H = h_c(T_s - T_a)$, $\frac{dT}{dt} = -\frac{H}{\rho d c_p}$.

---

## 7. `etalon-nquin` 48-Byte GPU Sieve & Radix Sort (`crates/etalon-nquin/`)

- **Universal Wire Layout (`NQuinWire`, `#[repr(C, align(16))]`, `NQUIN_BYTES = 48`, `NQUIN_ALIGN = 16`):** Six `u64` words (`subject`, `predicate`, `object`, `context`, `metadata`, `parity`) implementing `bytemuck::Pod + Zeroable`.
- **Canonical 5-Field XOR Parity:** `parity = subject ^ predicate ^ object ^ context ^ metadata`. Legacy 4-field parity omitting non-zero `metadata` **MUST** fail `is_parity_valid()`.
- **GPU Kernels:** Warp-scan equality sieve (`GpuNQuinSieve`, `NQUIN_WARP_SCAN_WGSL`) across selectable `QuinField` slots and stable GPU LSD radix sort (`GpuRadixSorter`) with deterministic CPU reference oracles (`sieve_eq_cpu`, `radix_sort_u64_cpu`).

---

## 8. `etalon-gate-validator` Fail-Closed Broadcast QC Standard (`crates/etalon-gate-validator/`)

`etalon-gate-validator` enforces five broadcast and Sanctuary safety gates over rendered OpenEXR 2.0 frame sequences and WAV audio masters before release:

| Gate | Standard / Method | Normative Defaults & Fail-Closed Thresholds |
| :--- | :--- | :--- |
| **1. OpenEXR 2.0 Decode** | `OPENEXR_MAGIC` scanline/channel validation | Max axis `16,384`, max file `512 MiB`, max `256` attrs, max `64` channels; rejects `NaN`/`Inf` and out-of-Rec.2020-gamut pixels. |
| **2. Photosensitive Epilepsy (Harding)** | ITU-R BT.1702 (`evaluate_harding_itur_bt1702_sequence`) | Default `fps = 24.0`, `max_flash_hz = 3.0` (`< 3 Hz` flash guard); records `opposing_transition_count`, `harding_safe`, `finite_clean`. |
| **3. Broadcast Loudness** | ITU-R BS.1770 (`evaluate_itur_bs1770_loudness`) | WAV PCM / IEEE Float (`max 128M` samples); default `target_lufs = -23.0` LUFS `± 1.0 LU`, `max_true_peak_dbtp = -1.0 dBTP`. |
| **4. Forensic Watermark** | Haar DWT `Anchor92` (`extract_haar_dwt_anchor92_watermark`) | When `expected_watermark_hex` is requested, extracted parcel **MUST** match exactly (`WatermarkGateReceipt::passed`). |
| **5. Sanctuary Zero-Egress Pixel Diff** | `SANCTUARY_POSE_BIT31` + `SANCTUARY_SCRUBBED_CHANNELS` | Verifies zero Sanctuary taint (`sanctuary_tainted_attr == false`) and scrubbed egress across all 10 AOV channels (`R`, `G`, `B`, `CryptoAsset`, `DepthZ`, `MotionX`, `MotionY`, `NormalOctX`, `NormalOctY`, `PoseMask`). |

---

## 9. Conformance Checklist

1. WESL linking rejects import cycles, unknown modules/imports, and malformed `@if` directives; produces deterministic BLAKE3 `source_hash`.
2. Every shader compiles and validates through `prism` (`ValidationFlags::all()`) and passes `assert_wgsl_struct_layout!` for all host-device POD structs.
3. All five frozen §6.1–6.4 ABI structs match exact byte sizes (`64`, `80`, `32`, `48`, `64` B) and field offsets in Rust and WGSL.
4. All 3 reference `SemanticCapsule`s pass Prism validation and CPU oracle vectors within `1e-9` and reject missing inputs or energy conservation violations fail-closed.
5. `NQuinWire` enforces `48` B / `16` B alignment and 5-field XOR parity; `etalon-gate-validator` fails closed on `>= 3 Hz` flashes, loudness violations, watermark mismatch, or Sanctuary channel taint.
