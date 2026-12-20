# Qualia Acoustic & Mechanical Wave Container Standard (`.qac` v1.1)

- **Spec ID:** `WCTS-0018`
- **Version:** `1.1.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Specification`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** `.qac` v1 128-byte common `field_envelope` (`qac\0\0\0\0\0`, version `1`, `QUALIA-FIELD-INDEX-v1\0`), `audio::qac::signal` PCM (`0x0100`) / STFT (`0x0101`) / Opaque (`0x0104`) admission & native BLAKE3 publication, full domain profile suite in `audio::qac::profiles/` including Pressure-Velocity (`0x0000`), **Elastic Stress-Velocity (`0x0001`, `ElasticStressVelocityRecord` `64 B`, `CauchyStress6`)**, Ray (`0x0003`), HOA (`0x0102`), HRIR/RIR (`0x0103`), Modal (`0x0104`), Perceptual (`0x0105`), **Haptic (`0x0106`, `HapticRecord` `64 B`, Schema 207)**, Ultrasound (`0x0107`, Schema 208), and Schema 200 acoustic material coupling (`q42/material_coupling/acoustic_coupling.rs`).
  - **Proposed:** Renaming `Family::QacV1Candidate` in a coordinated API pass; completing Portal/browser playback readers across every profile mode.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`, `qhmc:`, `qrel:`, `etalon:`)
- **Companion Specifications:** [`q42-acoustic-plane-draft.md`](q42-acoustic-plane-draft.md) (`WCTS-0018a`), [`full-spectrum-field-contract.md`](full-spectrum-field-contract.md) (`WCTS-0017b`), [`emf-container-format.md`](emf-container-format.md) (`WCTS-0017`), [`file-formats-overview.md`](file-formats-overview.md) (`WCTS-0010`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Scope & Wire Identity

`.qac` is the canonical container for acoustic, infrasonic, audible, ultrasonic, elastodynamic, and mechanical-haptic wave observations and models. It shares the 128-byte common `field_envelope` with `Q42EMF64` v4 (`WCTS-0017`) while maintaining strict physical separation between electromagnetic and mechanical wave domains. External measurements and imported source objects retain exact original bytes and identities.

### 1.1 Header, Directory & Integrity
- **Magic:** 8 bytes `71 61 63 00 00 00 00 00` (`qac\0\0\0\0\0`) at offset `0`.
- **Version:** Little-endian `u16` version `1` at offset `8`.
- **Envelope & Alignment:** Common header and each directory row are `128` bytes. Chunk parcel starts are `64`-byte aligned, or `4096`-byte aligned when header bit `0` is set. Codec `0` is raw. Reserved bytes and alignment gaps MUST be zero.
- **CRC-32C & BLAKE3:** Every 128-byte header and directory row computes CRC-32C with its final `4` bytes zeroed. The whole-index BLAKE3 commitment hashes domain bytes `QUALIA-FIELD-INDEX-v1\0`, the header (with digest/CRC fields zeroed), and exact directory + metadata bytes. Each directory row commits a full 32-byte BLAKE3 digest over its stored chunk bytes; whole chunks are verified before typed numeric access.
- **Metadata Blocks:** 16-byte headers and 8-byte-padded typed fields with strictly increasing nonzero IDs and field keys. Flags, reserved bytes, counts, finite floats, and UTF-8 strings are checked and bounded; unknown critical semantics fail closed.

---

## 2. Implemented Typed Signal & Continuum Profiles (`audio/qac/`)

Canonical QAC v1 mode discriminants (`audio/qac/profiles/types.rs` and `audio/qac/signal/`):

| Mode | Stride / Layout | Profile & Disambiguation Schema | Normative Interpretation |
|---|---|---|---|
| `0x0000` | `64 B` | Pressure-Velocity (`pressure_velocity.rs`) | Continuum acoustic pressure perturbation $p$ (Pa) and particle velocity $\mathbf{v}$ (m/s). |
| `0x0001` | `64 B` | **Elastic Stress-Velocity** (`elastic.rs`) | `ElasticStressVelocityRecord` (`64 B`): full symmetric 6-component **`CauchyStress6`** (`[xx, yy, zz, xy, yz, xz]` in Pa, tensile-positive, hydrostatic pressure $p = -\operatorname{tr}(\sigma)/3$), velocity, displacement, validity bits (`VELOCITY`, `STRESS`, `DISPLACEMENT`), Hookean tensor strain vs Voigt engineering shear ($\gamma = 2\varepsilon$), active $R \sigma R^T$ quaternion rotations (`1e-12` norm-sq budget), and explicit `VacuumMask` vs `UnknownMedium`. |
| `0x0003` | `64 B` | Acoustic Ray (`ray_rir.rs`, Schema `206`) | Geometric acoustic ray / path contribution record (unit direction tolerance `<= 1e-5`). |
| `0x0100` | `ch × scalar` | **PCM Preservation** (`signal/`, Schema `210`) | Explicit LE `f32`/`f64` or signed `16`/`24`/`32`-bit PCM; time/channel layout. |
| `0x0101` | `ch × bins × scalar` | **STFT / CQT Preservation** (`signal/`, Schema `201`) | Full-bin complex `f32` or magnitude `f32`; rectangular window, all $N$ bins, forward negative-exponent unscaled / inverse $1/N$, signed rational Hz frequency offsets. |
| `0x0102` | `4 × (L+1)² B` | Higher-Order Ambisonics (`hoa.rs`) | Temporal HOA frames for orders $L = 0..=3$ (up to 16 channels, `SN3D`/`N3D` ACN). |
| `0x0103` | `taps × 4 B` | HRIR / RIR (`hrir.rs`) | Head-related and room impulse response FIR taps with explicit delay reference (`relative-to-excitation-origin`, or `legacy-unknown` under Schema `209`). |
| `0x0104` | `1 B` / `32 B` | Opaque Original (`stride = 1`) / Modal Resonance (`modal.rs`, `32 B`, Schema `206`) | Exact opaque source byte retention, or damped modal resonance oscillators (disambiguated by Schema `206` + `stride = 32`). |
| `0x0105` | `4 × feat` / `ch × scalar` | Perceptual Features (`perceptual.rs`, Schema `203`) / Raw RF-IQ Ultrasound (`ultrasound.rs`) | Auditory filterbank features or raw baseband-IQ / RF ultrasound acquisition frames. |
| `0x0106` | `64 B` / `1 B` | **Haptic Mechanical Sample** (`haptic.rs`, Schema `207`) / Validity Mask (`stride = 1`) | **`HapticRecord`** (`64 B`, disambiguated by Schema `207` + `stride = 64`): `contact_position_m: [f32; 3]`, `contact_area_m2: f32`, `force_local_xyz_n: [f32; 3]`, `normal_indentation_m: f32`, `displacement_local_xyz_m: [f32; 3]`, `carrier_hz: f32`, `validity_bits: u32` (`FORCE`, `INDENTATION`, `DISPLACEMENT`, `CARRIER_HZ`), `contact_ref: u32`. Enforces explicit `ForceActionConvention` (`ForceOnBody` vs `ForceOnDevice`) and strictly separates passive storage (`read_haptic_qac`) from `ActuatorCommand` authorization (`evaluate_actuator_command_at` checking `device_profile_digest`, `authority_receipt_digest`, and exact `i128` expiry `[< expiry]`). |
| `0x0107` | `64 B` / `ch × scalar` | Ultrasound/Sonar Summary (`ultrasound.rs`, Schema `208`) / Auxiliary Typed Array | Beam summary records (`stride = 64`, Schema `208`) or typed multidimensional auxiliary arrays. |

### 2.1 Metadata Schemas, Units & Calibration
- **Shared Schemas `1–5`:** Clocks, frames (`right-handed-X-forward-Y-left-Z-up`), descriptors, provenance, and instants with checked signed-`i128` rational timing (`MAX_CLOCK_NUM = 10^15`, `MAX_CLOCK_DEN = 10^12`).
- **Schema `210` (rev 1):** Channel order, units per stored sample, stored offset, purpose, and physical relation. Distinguishes unitless digital values, raw integer counts, and calibrated physical units (Pa). Raw counts NEVER silently become Pa; derived physical values do not re-apply calibration.
- **Schemas `201` / `202` / `205`:** Transform conventions (`201`), calibration lineage (`202`), and shape/model identity (`205`).
- **Explicit `SampleStatus` (`0..=6`):** `Valid`, `Missing`, `Unknown`, `Saturated`, `Silence`, `Unvoiced`, `ModelUnavailable` — replacing synthetic zeros or `±inf`.

---

## 3. Schema 200 Acoustic Coupling, `WavebandCoverageDescriptor` & Transduction

- **Schema 200 Material Coupling (`q42/material_coupling/acoustic_coupling.rs`):** Models fluid and isotropic/orthotropic elastic continuum media, 6-component `CauchyStress6` and `TensorStrain6`, planar normal/oblique fluid-fluid and fluid-solid Zoeppritz energy partitioning ($R_E + T_E = 1$), power-law acoustic attenuation dispersion, and strict EMF vs QAC material namespace separation.
- **`WavebandCoverageDescriptor` (`WCTS-0017b`, `WCTS-0020`):** Every `.qac` stream or Chronicle entry declares `wave_domain = "mechanical-acoustic-qac"` with exact `[min_freq_hz, max_freq_hz]` (covering infrasound, audible bands, vibrotactile haptics, and MHz ultrasound without clamping to `20 Hz–20 kHz`).
- **Cross-Modality Transduction (`qrel:transducesWaveBetween`):** Any electromagnetic-to-acoustic or acoustic-to-electromagnetic coupling (photoacoustic, piezoelectric, thermoelastic, coupled radar/sonar) MUST be declared explicitly via `qrel:transducesWaveBetween` (`q42/material_coupling/transduction.rs`); frequency overlap alone never implies physical transduction.

---

## 4. Implemented Rust APIs & Publication

- `q42::field_envelope::StructuralView::open` validates bounded structure and index integrity (`Family::QacV1Candidate`).
- `q42::field_semantics::admit_shared` validates shared metadata, reference closure, provenance, and validity using caller scratch limits.
- `audio::qac::signal::{admit, encode}` performs full pre-hash budget checks, whole-chunk BLAKE3 verification, endian-safe unaligned decoding, and atomic staging (errors leave final output untouched).
- `audio::qac::profiles::*` implements zero-ambiguity typed admission and encoding across continuum, spatial, modal, perceptual, haptic, and ultrasound profiles.
- **Default Limits:** `256 MiB` file, `4 MiB` metadata, `4096` entries/blocks, `128` fields/block, `16 KiB` strings, `16 MiB` chunk, `256 MiB` aggregate decoded bytes.
- **Native Publication:** Content-addressed `spectral/audio/{64-hex-blake3}.qac` paths under `publish_qac`, `produce_pcm`, and `publish_current_signal` with exact byte-equality reuse and complete typed admission before filesystem creation. Publication roots must be exclusively controlled; per-object limits are not global disk quotas.
