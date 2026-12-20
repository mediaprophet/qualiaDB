# Etalon Multi-Sensor Capture, Arbitrary-Hz Full-Spectrum & Sensing Bridge Standard

- **Spec ID:** `WCTS-0042`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification
- **Code Alignment Baseline:**
  - **Implemented:** `etalon@0.0.41.6` (`crates/etalon-sense-core/src/{lib.rs,hmc_capture.rs,capability.rs,quantity.rs,spectrum.rs,alignment.rs,policy.rs}`, `crates/etalon-sense-gpu` `PreparedIqPower`, `docs/{sensing-release.md,prepared-compute.md}`), `qualiaDB@0.0.41.6` (`crates/qualia-etalon-sensing-bridge/src/lib.rs`).
  - **Qualification / Deployment Limits (Explicitly Open per `sensing-release.md` & `prepared-compute.md`):** `PreparedIqPower` currently retains `ColdUnbounded` classification until target-specific hardware allocator and numerical qualification completes (not yet admitted as `HotZeroHeap`); native Vulkan is the sole implemented backend for `Adapter::prepare_compute` (other backends return `UnsupportedBackend`); physical DSP, NPU, radio, and camera hardware deployment requires host-supplied vendor SDKs, drivers, calibration evidence, and explicit deployment admission.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qhmc: <https://ns.civics.au/qualiadb/hmc-index#>`, `qdb: <https://ns.civics.au/qualiadb/core#>`, `qrel:transducesWaveBetween`, plus `urn:qualia:idf:*` Identifier Fabric planes in `qualia-etalon-sensing-bridge`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / PC-PAYDOWN-1.0

---

## 1. Scope & Core Architectural Boundaries

This specification standardizes the zero-heap, memory-safe sensor acquisition contract (`etalon-sense-core`), 4 KB-aligned `.hmc` (`QBDL` v1) multi-sensor capture indexing, arbitrary-Hz electromagnetic/acoustic separation, host-owned one-shot authorization boundaries, prepared native GPU signal compute (`PreparedIqPower`), and the explicit QualiaDB sensing bridge (`qualia-etalon-sensing-bridge`).

### 1.1 Hard Crate & Authority Boundaries

1. **`#![no_std]` and `#![forbid(unsafe_code)]`:** `etalon-sense-core` compiles strictly `#![no_std]` with `#![forbid(unsafe_code)]` and zero heap allocation; all multi-sensor alignment and `.hmc` index emitters operate on fixed-capacity, caller-buffered storage.
2. **Capabilities Are Not Permissions:** Declaring a `SensorCapability`, `SpectralCoverage`, or `ObservationEnvelope` describes data shapes and physical units only; it **MUST NEVER** imply hardware presence, calibration truth, or capture authorization.
3. **Host-Owned Policy & Consent:** `etalon-sense-core::policy` uses opaque non-zero `PolicyId` labels and defines no legal, guardian, or personhood ontology. Environmental and scientific observations can operate with `subject: None` and `actor: None` without fabricating a human subject; QualiaDB supplies human consent and guardianship enforcement via `qualia-etalon-sensing-bridge`.
4. **No Silent Physical Substitution:** Adapters **MUST** fail closed when a required capability, clock synchronization, or policy authority is unavailable; they **MUST NOT** silently substitute uncalibrated values or CPU fallbacks for claimed accelerator execution.

---

## 2. Typed Capabilities, Physical Quantities & Arbitrary-Hz Spectral Contracts

### 2.1 Modalities, Encodings & Dimensional Type Safety (`capability.rs`, `quantity.rs`)

- **10 Declared Modalities (`Modality`):**
  - **Electromagnetic (9):** `Wifi`, `Bluetooth`, `Cellular`, `Sdr`, `Radar`, `VisibleCamera`, `NearInfraredCamera`, `ThermalCamera`, `FieldInstrument`.
  - **Mechanical Acoustic (1):** `Microphone`.
- **8 Sample Encodings (`SampleEncoding`):** `U8` (`1` B), `U16` / `I16` (`2` B), `I32` / `F32` / `ComplexI16` (`4` B), `F64` / `ComplexF32` (`8` B).
- **15 Physical Quantities (`PhysicalQuantity`) & 29 Explicit `Unit`s:** `SensorCapability::new` enforces dimensional compatibility (`quantity.accepts_unit(unit)`) and complex-encoding fidelity (`RfChannelResponse` **MUST** use `ComplexI16`/`ComplexF32`; real scalar quantities **MUST NOT** use complex encodings). Bounded extents (`[u32; 4]`, rank `1..=4`) compute exact overflow-checked `max_payload_bytes`.

### 2.2 Strict Separation of Maxwellian `.emf` and Mechanical `.qac` (`spectrum.rs`, `hmc_capture.rs`)

- **`SpectralCoverage` (`spectrum.rs`):** Separates electromagnetic `SpectralBand` axes (`CarrierHertz >= 0`, signed `BasebandHertz`, `ModulationHertz >= 0`, `WavelengthMeters > 0`) from mechanical `AcousticBand` (`lower_hz >= 0`, `lower_hz < upper_hz`). Electromagnetic bands are rejected on `Modality::Microphone`, and `AcousticBand` is rejected on all 9 electromagnetic modalities fail-closed (`ContractError::InvalidBand`).
- **Arbitrary-Hz `WavebandCoverageDescriptor` (`hmc_capture.rs`):** Strictly partitions `WaveDomain::ElectromagneticEmf` (`"electromagnetic-emf"`) from `WaveDomain::MechanicalAcousticQac` (`"mechanical-acoustic-qac"`) without ever clamping `.emf` to human visible light (380–780 nm):

| Constructor / Modality | `WaveDomain` | Frequency Range (`Hz`) | `WaveRepresentation` |
| :--- | :--- | :--- | :--- |
| `magnetometer_dc_ut` | `ElectromagneticEmf` | `0.0 ..= 100.0` (0 Hz DC) | `VectorField3Axis` |
| `gnss_multi_band` | `ElectromagneticEmf` | `1.17645e9 ..= 1.57542e9` | `GnssCarrierPhase` |
| `rf_csi_wifi_ble_5g` | `ElectromagneticEmf` | `2.4e9 ..= 5.8e9` | `ChannelStateInformation` |
| `uwb_impulse_radar` | `ElectromagneticEmf` | `3.1e9 ..= 10.6e9` | `ImpulseRadar` |
| `lwir_thermal_3_15_um` | `ElectromagneticEmf` | `2.0e13 ..= 1.0e14` (3–15 µm) | `SpectralRadiance` |
| `uv_spectral_300_400_nm` | `ElectromagneticEmf` | `7.5e14 ..= 1.0e15` (300–400 nm) | `SpectralRadiance` |
| `barometer_pressure` | `MechanicalAcousticQac` | `0.0 ..= 20.0` | `BarometricPressure` |
| `acoustic_infrasound` | `MechanicalAcousticQac` | `0.1 ..= 20.0` | `AcousticPressureWave` |
| `acoustic_audible` | `MechanicalAcousticQac` | `20.0 ..= 20_000.0` | `AcousticPressureWave` |
| `acoustic_ultrasound` | `MechanicalAcousticQac` | `20_000.0 ..= 200_000.0` | `AcousticPressureWave` |
| `seismic_substrate` | `MechanicalAcousticQac` | `0.01 ..= 500.0` | `SeismicSubstrateVibration` |

Vacuum wavelength conversion (`from_wavelength_nm`) uses exact `SPEED_OF_LIGHT_M_S = 299_792_458.0`.

### 2.3 Directional Wave Transduction (`TransductionLink`)

Cross-domain energy conversion (e.g., piezoelectric/microphone acoustic-to-EMF or loudspeaker/ultrasonic EMF-to-acoustic) **MUST** be represented explicitly via `TransductionLink` (`qrel:transducesWaveBetween`), linking distinct non-empty `emf_uri != qac_uri` with an explicit `transducer_kind` rather than conflating wave domains.

---

## 3. 4 KB-Aligned `QBDL` v1 Capture Chunks & Frozen `qhmc:OntologicalIndex` (`hmc_capture.rs`)

### 3.1 `AlignedCaptureChunkDescriptor` (`QBDL` v1 `BUNDLE_FLAG_PAGE_ALIGN_4096 = 0x0001`)

Every captured stream chunk written into a canonical `.hmc` Chronicle (`WCTS-0020`) **MUST** satisfy:
- `QBDL_PAGE_ALIGN_BYTES = 4096`, `byte_offset % 4096 == 0` (helper: `align_up_4096`), `byte_length > 0`, no `u64` overflow (`checked_add`),
- `tier <= 4` (`Tier-0..4` adaptive streaming tiers),
- Non-empty `uri` and non-empty `parcel_key` *(non-weaponized canonical field name; legacy wire bridges mapping `payload_key` **MUST** translate explicitly at ingress/egress)*,
- Valid 64-byte ASCII hexadecimal SHA-256 digest (`sha256_hex`).

### 3.2 `qdb:SensorCaptureRigProfile` & Fail-Closed `M0–M3` Maturity Gate

`SensorCaptureRigProfile<'a, MAX_BANDS, MAX_LINKS, MAX_CHUNKS>` is a fixed-capacity, zero-heap rig descriptor binding `rig_uri`, `chronicle_did`, `CommonsMaturityTier` (`M0`..`M3`), `attested_solely_by_probabilistic_agent`, and `uses_legacy_hex_color_fallback`:

- **Fail-Closed `M0–M3` Gate (`validate_maturity_gate`):** Any profile declaring `M2` or `M3` **MUST** fail closed with `ContractError::InvalidQuality` if either `attested_solely_by_probabilistic_agent == true` OR `uses_legacy_hex_color_fallback == true`.
- **Zero-Heap Frozen `qhmc:OntologicalIndex` Emission (`write_ontological_index_json`):** Entry key `manifest/ontological_index.cborld` (`kind = "ontological_index"`, `schema_version = 1`), streaming deterministic JSON into any `&mut dyn core::fmt::Write` with `@context: ["https://ns.civics.au/qualiadb/hmc-index#", "https://ns.civics.au/qualiadb/core#"]`, `chronicle_did`, `maturity_tier`, gate flags, `tier_chunk_table` (using `parcel_key`), `waveband_coverage`, and `transduction_links`. Emission aborts (`Err(fmt::Error)`) if `validate_maturity_gate()` fails.

---

## 4. Caller-Buffered Clock Alignment & One-Shot Policy Boundary (`alignment.rs`, `policy.rs`)

### 4.1 Multi-Clock Observation Alignment (`alignment.rs`)

- **Hard Bounds:** `MAX_ALIGNMENT_MEMBERS = 64`, `MAX_ALIGNMENT_SYNCHRONIZATIONS = 64`.
- **Clock Domain Isolation (`ClockDomain { clock_id != 0, restart_epoch }`):** Raw timestamps from distinct clock domains are **NEVER** directly compared; converting a non-target `ClockStamp` requires exactly one supplied valid `ClockSynchronization` targeting `AlignmentConfig::target`.
- **Origin-Preserving Keys (`ObservationKey`):** Binds `(observation_kind, source_kind, source_id, stream_id, generation, sequence, quantity_id, unit_id)` so recorded or synthetic frames can never satisfy a live-capture expectation. Missing observations (`Reject` / `PreserveMissing`) and unknown timestamps (`Reject` / `PreserveUnaligned`) are governed explicitly.

### 4.2 Synchronous One-Shot Policy Authorization (`policy.rs`)

To eliminate TOCTOU token reuse between authorization and hardware dispatch:
1. `authorize_once(request, evaluator, epochs, revocations)` checks `PolicyEpochProvider` and `RevocationProvider` (`None` -> `StateUnavailable`; revoked -> `Revoked`; authority mismatch -> `StateChanged`; evaluator `Deny`/`Unknown` -> fail closed) and returns a **non-copyable** `OperationDecision` bound to exact `(request, decision_commitment, policy_epoch, revocation_snapshot)`.
2. `dispatch_once(decision, request, evaluator, epochs, revocations, dispatch)` **consumes** `OperationDecision`, re-verifies exact request equality, unchanged `policy_epoch`, unchanged `revocation`, and identical `DecisionCommitment`, and invokes the synchronous `FnOnce` callback only if all checks pass. Callers **MUST NOT** queue deferred hardware work out of the callback without a fresh policy boundary.

---

## 5. Prepared Native Compute & `PreparedIqPower` (`prepared-compute.md`, `sensing-release.md`)

`Adapter::prepare_compute(&PreparedComputeDescriptor)` (implemented on native Vulkan with the `wgsl` feature; other backends return `UnsupportedBackend`) creates an isolated private device, queue, persistent mapped upload/readback buffers, pre-recorded command buffer, and private fence for zero-Rust-allocation hot execution:

- **Fixed Bind Group `0` Layout:** Binding `0` read-only storage input (`I` B), Binding `1` read-write storage output (`O` B), Binding `2` uniform parameters (`P` B). Logical buffer budget: `2 * (I + P + O)` (for complex IQ `4N` input/output + `16` B params = `16N + 32` B).
- **Isolation & Safety:** Rejects `DEBUG`, `VALIDATION`, `GPU_BASED_VALIDATION`, and `DEBUG_PRINTF` instance flags (which inject backend allocations) while keeping Etalon Core WGSL validation enabled. Excluded from `Instance::poll_all`; clears unused input padding and entire GPU output buffer before every dispatch.
- **Failure Poisoning & Quarantine:** Preflight capacity errors clear caller output and preserve reusability; backend errors, timeouts, device loss, or sequence exhaustion permanently poison the owner (`PreparedComputeError::Poisoned`) and clear caller output. `retire()` drains in-flight work before destruction or quarantines uncertain resources rather than freeing in-use GPU memory.
- **`etalon-sense-gpu::prepared::PreparedIqPower`:** Wraps `prepare_compute` with pre/post host policy checks and remains classified `ColdUnbounded` until hardware-specific allocator qualification (`cargo test -p etalon-test --test etalon-prepared -- --ignored --test-threads=1`) is recorded for the target device.

---

## 6. QualiaDB Sensing Bridge & Identifier Fabric Mapping (`qualia-etalon-sensing-bridge/src/lib.rs`)

`qualia-etalon-sensing-bridge` (`#![forbid(unsafe_code)]`) translates validated `ObservationEnvelope`s into `BridgedObservation`s while retaining the **complete original envelope** alongside the derived `MeasurementRecord`:

1. **Explicit Host Authority (`BridgeAuthority` & `ConsentBridgeAuthority`):**
   - `BridgeAuthority` affirms cross-registry source/quantity/unit mapping (`confirm_mapping`), specific parcel binding (`approve`), and clock/calibration namespace parity (`confirm_clock_namespace`, `confirm_calibration_namespace` — both default to `false` fail-closed!).
   - `bridge_observation_with_consent` enforces `SensingAction::Process`, verifies `confirm_consent_scope`, and revalidates the `SensingPermit` against `IdentityAuthority`, `SensingScopeAuthority`, `RevocationAuthority`, and `TrustedUnixClock`.
2. **8-Quin Identifier Fabric Emission (`enumerate_fabric_quins`):** Emits up to 8 parity-valid 48-byte `NQuin`s enforcing strict plane separation (never equating raw sensor evidence with a `NaturalAgent`):
   - `out[0..5]`: Sensing record index quads (`RECORD_ID`, `FIELD_ID`, `FIELD_KIND`, `SOURCE_KNOWN`, `SOURCE_ID`) in `urn:qualia:idf:plane:Claim`.
   - `out[5]`: Sensor source tagged `InstrumentKind::SensorId` on `urn:qualia:idf:plane:Instrument`.
   - `out[6]`: Spatiotemporal observation window tagged `EnvironmentPredicateShape` on `urn:qualia:idf:plane:Handle`.
   - `out[7]`: Declared `SpectralCoverage` distinguishing the 9 EMF modalities from mechanical `AcousticBand`.

---

## 7. Conformance Checklist

1. `etalon-sense-core` builds cleanly `#![no_std]` with `#![forbid(unsafe_code)]` and zero heap allocation across `hmc_capture`, `alignment`, `capability`, `spectrum`, and `policy`.
2. `AlignedCaptureChunkDescriptor` rejects non-4096-aligned offsets, `tier > 4`, zero length, invalid hex SHA-256, and empty `uri`/`parcel_key`.
3. `WavebandCoverageDescriptor` and `SpectralCoverage` reject cross-domain mixing between `.emf` and `.qac` and accept `0.0 Hz` DC through UV/LWIR `.emf` without visible-band clamping.
4. `SensorCaptureRigProfile::validate_maturity_gate` rejects `M2`/`M3` whenever `attested_solely_by_probabilistic_agent` or `uses_legacy_hex_color_fallback` is true.
5. `policy::dispatch_once` fails closed on epoch drift, revocation, request mismatch, or `Unknown` evaluator outcome; `qualia-etalon-sensing-bridge` preserves the full `ObservationEnvelope` and enforces `BridgeAuthority` fail-closed defaults.
