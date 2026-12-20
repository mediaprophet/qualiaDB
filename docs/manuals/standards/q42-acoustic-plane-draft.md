# Q42 AcousticPlane & `Q4AU` v3 Real-Time Spatial Audio Companion

- **Spec ID:** `WCTS-0018a`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Candidate Companion`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** 64-bit `SonicToken` + SPSC `SonicTokenRing`, 328-byte `AcousticUniform`, 1024-byte `Q3AS` SharedArrayBuffer layout (`audio/acoustic_plane.rs`, `acoustic_sab.rs`), `Q4AU` v1/v2 (`20 B` header) and **`Q4AU` v3 (`Q4AuHeaderV3` `64 B` cache-line header + `SofaHrirEntry` HOA/SOFA FIR table, `audio/audio_spectral_sheet_v3.rs`)**, 48-byte **`HolosonicSonicToken48`** (`audio/holosonic.rs`), and zero-heap 4-bus **`SceneAudioBusGraph`** (`audio/scene_audio_graph.rs`).
  - **Proposed:** Complete Portal/WASM reader migration from `Q4AU` preview sidecars onto canonical `.qac` v1 (`WCTS-0018`) for all scientific and archival audio playback.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`, `qhmc:`, `etalon:`)
- **Parent & Related Specifications:** [`qac-acoustic-container.md`](qac-acoustic-container.md) (`WCTS-0018`, canonical `.qac` v1 archival/scientific container), [`q42-10d-tensor-standard.md`](q42-10d-tensor-standard.md) (`WCTS-0015`), [`full-spectrum-field-contract.md`](full-spectrum-field-contract.md) (`WCTS-0017b`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Scope & Relationship to Canonical `.qac` v1 (`WCTS-0018`)

This companion defines the **U3 AcousticPlane** real-time runtime binary contracts for QualiaDB native and WASM hosts:
1. Hot-path symbolic events (64-bit `SonicToken` and 48-byte `HolosonicSonicToken48`).
2. Zero-heap 4-bus spatial wavefield synthesis (`SceneAudioBusGraph`) with shared SDF+BVH occlusion and camera PGA `Motor` synchronization.
3. Real-time binaural/HOA spectral sidecars (`Q4AU` v1/v2/v3 with embedded `SofaHrirEntry` FIR tables).
4. Worklet transport (`AcousticUniform` `328 B` and `Q3AS` `1024 B` SharedArrayBuffer).

**Normative Storage Boundary:** Authoritative archival, scientific, calibrated PCM/STFT, elastodynamic, haptic, and ultrasonic audio storage **MUST** use the canonical **`.qac` v1** container ([`qac-acoustic-container.md`](qac-acoustic-container.md), `WCTS-0018`), not `Q4AU` sidecars or lossy MP3/AAC streams. U0 inference emits structured symbolic tokens, never raw PCM.

---

## 2. Compute Universe Placement

| Universe | ID | Memory Discipline | Notes |
|---|---|---|---|
| U0 | `LlmInference` | KV + `.p64` weights | May emit symbolic Sonic Tokens; **never PCM** |
| U1 | `Tensor10D` | SOA pin | U3 aliases U1 read-only |
| U2 | `SpatialLens` (`Viewport`) | Render targets | Visual physical/preview projection |
| U3 | `AcousticPlane` | Same as U1 (zero-heap hot path) | Muted when `OperationalMode::Reserve` |

---

## 3. Symbolic Audio Tokens (`SonicToken` 8 B & `HolosonicSonicToken48` 48 B)

### 3.1 Compact `SonicToken` (8 Bytes, `#[repr(C)]`, `Pod`)
- Bit layout: `[0..7]` `delta_time` (`u8`), `[8..11]` `event_type` (`0` NoteOn, `1` NoteOff, `2` ControlChange, `3` Parametric), `[12..15]` `channel`, `[16..23]` `note`, `[24..31]` `velocity`, `[32..47]` `tensor_index` (`u16`), `[48..63]` `flags` (`SONIC_MAGIC = 0x0053`).
- Transport: Process-local SPSC `SonicTokenRing` (`SONIC_RING_CAP = 128`, `UnsafeCell<[u64; 128]>` + `AtomicU32` indices) and 16 × 8 B slots inside `Q3AS`.

### 3.2 `HolosonicSonicToken48` (48 Bytes, `#[repr(C)]`, `Pod` — `audio/holosonic.rs`)
Zero-heap volumetric wavefield telemetry record emitted by `HolosonicTelemetryBus` (`size_of == 48`):

| Offset | Bytes | Field | Meaning |
|---:|---:|---|---|
| 0 | 8 | `origin_quin_hash: u64` | 64-bit origin `NQuin` hash or semantic entity identifier |
| 8 | 1 | `archetype: u8` | `HolosonicModality`: `0` VectorCorridor, `1` WaterResonance, `2` FloraWind, `3` Bioacoustic, `4` LandmarkBeacon |
| 9 | 1 | `deontic_permit: u8` | `0` Permitted, `1` Obligatory, `2` Forbidden/Escrow |
| 10 | 2 | `flags: u16` | `SONIC_MAGIC` and status bits |
| 12 | 4 | `tensor_index: u32` | Associated `Tensor10D` node index |
| 16 | 4 | `fundamental_hz: f32` | Base fundamental frequency (Hz) |
| 20 | 4 | `phase_rad: f32` | Instantaneous wavefield phase at listener (rad) |
| 24 | 4 | `epistemic_q: f32` | Epistemic certainty `q` in `[0.0, 1.0]` |
| 28 | 4 | `interference_gain: f32` | Constructive/destructive wave interference gain ratio |
| 32 | 4 | `occlusion_gain: f32` | Direct-path acoustic occlusion transmission gain `[0.0, 1.0]` |
| 36 | 12 | `position: [f32; 3]` | World-space emitter position `[x, y, z]` (m) |

---

## 4. `SceneAudioBusGraph` (Zero-Heap 4-Bus Spatial Graph — `audio/scene_audio_graph.rs`)

Synchronizes `AudioListenerPose` (`position`, `forward`, `up`, `right`, `velocity`, `yaw_rad`, `manifold_w`) directly from the camera's 3D PGA `Motor`, managing up to `MAX_SCENE_AUDIO_EMITTERS = 64` emitters with shared analytical SDF + BVH obstacle occlusion (`evaluate_acoustic_occlusion_zero_heap`, material-specific rock/timber/foliage/water absorption, Fresnel diffraction delay, RBJ DF2T biquad low-pass filtering) across four zero-heap buses:
1. **`DirectBinauralBus`:** Continuous Holosonic wave superposition, per-emitter DF2T occlusion filtering, and short-FIR HRIR binaural convolution (`ZERO_HEAP_HRIR_TAPS = 16`, ITD + ILD + head-shadow).
2. **`EarlyReflectionsBus`:** 6-tap (`EARLY_REFLECTION_TAPS = 6`) stereo early-reflection delay line driven by scene geometry.
3. **`LateReverbFreeverbBus`:** Stereo Schroeder/Freeverb 4-comb + 2-allpass network modulated by enclosure density and manifold coordinate $w$.
4. **`HolosonicTelemetryBus`:** Fixed 64-entry ring (`HOLOSONIC_TELEMETRY_RING_CAP = 64`) of 48-byte `HolosonicSonicToken48` records plus SPSC publication to `SonicTokenRing`.

---

## 5. `AcousticUniform` (328 B) & SharedArrayBuffer (`Q3AS`, 1024 B)

- **`AcousticUniform` (`328 B`, `#[repr(C)]`, 82 floats):** `alpha`, `mu`, `position[3]`, `track_v`, `manifold_w`, `epistemic_q`, `fm_index`, `frequency_hz`, `enabled: u32`, `gain_l`, `gain_r`, `itd_seconds`, `azimuth_rad`, `elevation_rad`, `room_damp`, `stft_frame`, `preview_bins[64]`.
- **`Q3AS` (`1024 B`, magic `0x5133_4153`, version `1`):**
  - `[0..32)`: `AcousticSabHeader` (`28 B` Pod + 4 B slot pad: `magic`, `version`, `uniform_seq`, `token_write`, `token_read`, `stft_frame`, `sample_rate` default `48000`)
  - `[32..384)`: `AcousticUniform` (`328 B` used in `352 B` slot)
  - `[384..512)`: `16 × 8 B` `SonicToken` ring
  - `[512..840)`: `f32[82]` float mirror for worklet `Float32Array` view
  - `[840..1024)`: Reserved zero (`184 B`)
- Readers **MUST** reject SAB buffers whose `byteLength != 1024`.

---

## 6. Legacy Phenomenal $\sigma$ Preview Mapping (Non-Authoritative)

For legacy portal UI previews only (`audio/acoustic_plane.rs`), scalar `Tensor10D.sigma` projects via:
$$\lambda_{\text{nm}} = 400 + \operatorname{fract}(\sigma)\times 300, \qquad t = \operatorname{clamp}\!\left(\frac{\lambda_{\text{nm}} - 400}{300}, 0, 1\right), \qquad f_{\text{Hz}} = \operatorname{clamp}\bigl(1760(1 - t) + 110 t,\; 55,\; 8000\bigr)$$
satisfying integer-wrap invariance $f_{\text{Hz}}(\sigma) = f_{\text{Hz}}(\sigma + n)$.

**Legacy-Projection Note (v1.9):** This `400–700 nm` mapping is strictly a **legacy human-visible UI preview sonification heuristic**, NOT a physical equivalence between electromagnetic wavelength and acoustic frequency. Authoritative multi-band electromagnetic fields use arbitrary-Hz `.emf` v4 / `EmfWaveState` (`WCTS-0017`, `WCTS-0017b`), authoritative acoustics use `.qac` v1 (`WCTS-0018`), and any physical cross-domain coupling requires an explicit `qrel:transducesWaveBetween` operator.

---

## 7. Spectral Sidecar Format (`Q4AU` v1/v2 & Live `Q4AU` v3)

### 7.1 `Q4AU` v1/v2 (`20 B` Header — `audio/audio_spectral_sheet.rs`)
Magic `0x5134_4155` (`"Q4AU"`), `version: u16` (`1` plane-0 only; `2` appends 12-byte `Q4M2` sub-header + mel & MFCC planes), `_pad: u16` (`0 = STFT`, `1 = CQT`), `bin_count: u32`, `frame_count: u32`, `sample_rate: u32`.

### 7.2 `Q4AU` v3 (`Q4AuHeaderV3` 64 B + `SofaHrirEntry` — `audio/audio_spectral_sheet_v3.rs`)
Cache-line-aligned `#[repr(C, align(64))]` 64-byte header (`Q4AU_VERSION_V3 = 3`) supporting Higher-Order Ambisonics up to 3rd order (`(L+1)^2 <= 16` channels, `SN3D_ACN = 0` or `N3D_ACN = 1`), embedded SOFA HRIR FIR tables, octave-band RT60, and acoustic portal coupling:

| Offset | Bytes | Field | Normative Meaning |
|---:|---:|---|---|
| 0 | 4 | `magic: u32` | `0x5134_4155` (`"Q4AU"`) |
| 4 | 2 | `version: u16` | `3` (`Q4AU_VERSION_V3`) |
| 6 | 2 | `transform_kind: u16` | `0 = STFT`, `1 = CQT`, `2 = HOA_STFT` |
| 8 | 4 | `bin_count: u32` | Frequency bins per frame (`> 0`) |
| 12 | 4 | `frame_count: u32` | Frame count (`> 0`) |
| 16 | 4 | `sample_rate: u32` | Sample rate (Hz, e.g. `48000`) |
| 20 | 1 | `ambisonic_order: u8` | HOA order $L \in \{0..=3\}$ (`(L+1)^2` channels) |
| 21 | 1 | `channel_normalization: u8` | `0 = SN3D_ACN`, `1 = N3D_ACN` |
| 22 | 2 | `sofa_fir_taps: u16` | FIR taps per ear in SOFA table (default `64`) |
| 24 | 4 | `sofa_direction_count: u32` | Number of `SofaHrirEntry` directions |
| 28 | 4 | `sofa_block_offset: u32` | Absolute byte offset to SOFA table (`0` if absent) |
| 32 | 2 | `mel_count: u16` | Mel band count (`0` if absent) |
| 34 | 2 | `mfcc_count: u16` | MFCC count (`0` if absent) |
| 36 | 12 | `rt60_bands_sec: [f32; 3]` | Low / mid / high octave-band RT60 decay times (s) |
| 48 | 8 | `portal_coupling_did_hash: u64` | Linked acoustic portal boundary DID hash |
| 56 | 4 | `portal_transmission_gain: f32` | Portal transmission scalar gain `[0.0, 1.0]` |
| 60 | 4 | `header_crc32c: u32` | CRC-32C over header bytes `[0..60)` |

Each **`SofaHrirEntry`** (`#[repr(C)]`, `524` bytes for `SOFA_DEFAULT_FIR_TAPS = 64`) stores `azimuth_deg: f32`, `elevation_deg: f32`, `itd_samples: f32`, `left_fir: [f32; 64]`, and `right_fir: [f32; 64]`. Zero-heap `encode_hoa_acn_sn3d` computes ACN/SN3D real spherical-harmonic gains into caller-supplied `[f32; 16]`.

---

## 8. Conformance Verification

Conforming implementations MUST preserve zero-heap hot-path APIs (`&mut [T]` caller buffers), reject `Q3AS` buffers with `byteLength != 1024`, validate `Q4AuHeaderV3` CRC-32C and HOA order bounds, and store archival/scientific audio in `.qac` v1 (`WCTS-0018`):

```bash
cargo test -p qualia-core-db audio:: --lib
cargo test -p qualia-core-db phenomenal_hrtf phenomenal_sigma_visual_audio_parity --lib
```