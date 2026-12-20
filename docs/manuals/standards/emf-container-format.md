# EMF Electromagnetic Field Container Standard (`.emf` / `Q42EMF64` v4.0)

- **Spec ID:** `WCTS-0017`
- **Version:** `4.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Specification`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** `Q42EMF64` **v4** common 128-byte envelope (`q42/field_envelope/`, `Family::EmfV4Candidate`, `QUALIA-FIELD-INDEX-v1\0`), full typed EMF v4 profiles `0x0100..=0x0107` (`q42/emf_profiles/`: Field, Ray, Yee FDTD, Spectrum Schema 132, Mueller/Original, IQ, Dose, Biofield), 128-byte Mode 0 / Mode 2 wire records & Yee FDTD / CPML / ADE dispersion operators (`q42/emf_operators/`, `QUALIA-YEE-CHECKPOINT-v1\0`), Schema 133 Debye/Lorentz/anisotropic material coupling & Kramers-Kronig passivity (`q42/material_coupling/`), retained `Q42EMF64` **v2** (64 B header/directory/cell + full 64 B BLAKE3 trailer) and opt-in **v3** (`Q42EMFX3`, `WCTS-0017a`) compatibility codecs (`q42/emf_container/`), and frozen 80-byte GPU/WESL **`EmfWaveState`** (`etalon_render::spectral::matter64_emf`, `container_10d::material_m64_emf`).
  - **Proposed:** Renaming the Rust enum variant `Family::EmfV4Candidate` to a non-candidate spelling in a coordinated API pass; QDNF authenticated streaming range proofs.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`, `qhmc:`, `qrel:`, `etalon:`)
- **Companion Specifications:** [`emf-v3-extension.md`](emf-v3-extension.md) (`WCTS-0017a`), [`full-spectrum-field-contract.md`](full-spectrum-field-contract.md) (`WCTS-0017b`), [`m64-matter-container.md`](m64-matter-container.md) (`WCTS-0016`), [`qac-acoustic-container.md`](qac-acoustic-container.md) (`WCTS-0018`), [`file-formats-overview.md`](file-formats-overview.md) (`WCTS-0010`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Scope, Magic & Version Family

`.emf` (`Q42EMF64`) is the canonical electromagnetic and wave-optical field container across arbitrary frequencies (static/DC, radio, microwave, THz, IR, visible, UV, X-ray, gamma). It is neither Windows Enhanced Metafile nor `.e64` (`WCTS-0016a`). Sibling `.10d` files hold geometry and typed field declarations (`WCTS-0014`), `.m64` holds physical matter (`WCTS-0016`), and `.qac` holds mechanical/acoustic fields (`WCTS-0018`). Display RGBA or sonification is a derived view, never replacement scientific storage.

All numeric wire fields are little-endian. Version dispatch on bytes `[0..10]` (`Q42EMF64` + `u16` version):
- **Version `4` (Canonical Current):** 128-byte common `field_envelope` shared with `.qac` v1 (`WCTS-0018`), BLAKE3 index commitment (`QUALIA-FIELD-INDEX-v1\0`), typed metadata schemas (Schemas `1–7`, `105–107`, `132–134`), full-spectrum profile modes `0x0100..=0x0107`, 128-byte Mode 0 / Mode 2 wire records, and Schema 133 dispersive/anisotropic material coupling.
- **Version `2` (Retained Compatibility):** 64-byte header, 64-byte directory rows, 64-byte `EmfCellRecord64` bricks with mandatory 64-byte full-BLAKE3 chunk trailers (§5).
- **Version `3` (Retained Compatibility Addendum):** Opt-in `Q42EMFX3` interpretation + original timed PCM trailer over v2 bricks ([`emf-v3-extension.md`](emf-v3-extension.md), `WCTS-0017a`).
- **Version `1` (Deprecated Legacy Migration-Only):** Truncated 16-byte prefix; rejected by default (`LegacyIntegrityRequiresOptIn`), admitted solely via `parse_legacy_with_limits`.

---

## 2. Canonical `Q42EMF64` v4 Common Envelope (`q42/field_envelope/`)

### 2.1 128-Byte Header & 128-Byte Directory Rows
`Q42EMF64` v4 adopts the shared `field_envelope` (`HEADER_BYTES = 128`, `DIRECTORY_BYTES = 128`, `Family::EmfV4Candidate`):
- **Magic:** 8 bytes `Q42EMF64` (`51 34 32 45 4d 46 36 34`) at offset `0`.
- **Version:** Little-endian `u16` = `4` at offset `8`.
- **Parcel Alignment:** Chunk starts are 64-byte aligned by default, or **4096-byte page-aligned** when header flag bit 0 is set. Codec `0` is raw. Reserved bytes and inter-region gaps MUST be zero.
- **Metadata Integrity:** Every 128-byte header and 128-byte directory row carries a CRC-32C at bytes `[124..128)` computed over all 128 bytes with `[124..128)` zeroed.
- **Whole-Index BLAKE3 Commitment:** Computed with domain prefix `QUALIA-FIELD-INDEX-v1\0`, followed by the header (with index-digest and CRC fields zeroed), then exact directory and metadata bytes.
- **Per-Chunk BLAKE3 Commitment:** Each directory row commits a full 32-byte BLAKE3 digest over its stored chunk bytes; requested whole chunks are verified before numeric admission.
- **Typed Metadata Blocks:** 16-byte block headers and 8-byte-padded typed fields with strictly ascending nonzero IDs and field keys. Unknown critical metadata fails closed.
- **Default Structural Admission Limits (`field_envelope::Limits`):** `256 MiB` file, `4 MiB` metadata, `4096` entries/blocks, `128` fields/block, `16 KiB` strings, `16 MiB` single chunk, `256 MiB` aggregate decoded bytes.

### 2.2 Canonical v4 Profile Modes (`q42/emf_profiles/` & `q42/emf_operators/`)
`q42/emf_profiles/` implements canonical modes `0x0100..=0x0107` (with compatibility aliases `0..=7`), enforcing explicit units, frame conventions, calibration/evidence/provenance links, and physical realizability without recasting:

| Mode (Compat) | Profile | Wire Record & Physics Contract |
|---|---|---|
| `0x0100` (`0`) | **Field** | **128-byte** electromagnetic field wire records (`FieldRecord`) with explicit `E`, `B`/`H`, instantaneous/phasor amplitude convention (`peak`/`rms`, $\exp(-i\omega t)$), frame pose, and validity masks. |
| `0x0101` (`1`) | **Ray** | Radiometric ray / path contribution records (`RayRecord`) with explicit units and optical path delay. |
| `0x0102` (`2`) | **Yee FDTD** | **128-byte** staggered-grid 3D Cartesian Yee FDTD records (`YeeRecord`, `q42/emf_operators/yee_fdtd.rs`), 3D CFL admission gate (`admit_yee_timestep`), CPML boundary restart (`cpml_restart.rs`), ADE dispersive polarization (`dispersion_ade.rs`), Poynting flux (`poynting_energy.rs`), GPU parity (`gpu_parity.rs`), and BLAKE3 checkpoint sealing (`QUALIA-YEE-CHECKPOINT-v1\0`, fail-closed on incomplete boundary/auxiliary state or undeclared no-phi profile). |
| `0x0103` (`3`) | **Spectrum** | Arbitrary-Hz / vacuum-wavelength radiometric spectra (`SpectrumRecord`, **Schema 132** in `q42/field_spectrum/`, `WCTS-0017b`). |
| `0x0104` (`4`) | **Mueller / Original** | 4×4 Mueller polarization matrices (`MuellerRecord`, Cloude coherency physical-realizability check, passive rotation) or verified opaque raw acquisition bytes (Schemas `6`/`7`). |
| `0x0105` (`5`) | **Baseband IQ** | Complex I/Q RF acquisition packets (`IqHeader` + `IqPacketView`, Nyquist checks, signed baseband offsets, CRC-32C, explicit carrier-sign conjugation). |
| `0x0106` (`6`) | **Ionizing Dose** | Transport / absorbed (`Gy`) and equivalent (`Sv`) dose records (`DoseTransportRecord`, Schema 107 Calibration + Schema 134 ModelEvidence; never emits universal safety verdicts). |
| `0x0107` (`7`) | **Biofield** | Bioelectromagnetic potential/field records (`BiofieldRecord`, `BioContextSpec`, Schema 134 ModelEvidence; never emits clinical verdicts). |

---

## 3. Schema 133 Constitutive Material Coupling (`q42/material_coupling/`)

`q42/material_coupling/` binds EMF v4 containers cryptographically and physically to `.m64` matter (`WCTS-0016`) and `.qac` acoustic media (`WCTS-0018`):
- **Schema 133 Dispersive & Anisotropic Constitutive Models (`constitutive.rs`):** Multi-pole Debye relaxation + Lorentz resonance + ohmic conductivity $\varepsilon(\omega)$ and $\mu(\omega)$; full $3\times 3$ symmetric/Hermitian anisotropic constitutive tensors; active Hamilton quaternion frame rotations (`QUATERNION_NORM_SQ_TOLERANCE = 1e-12`).
- **Causality & Passivity (`dispersion.rs`):** Numerical Kramers-Kronig Hilbert consistency checks, passivity verification ($\omega \operatorname{Im}\varepsilon \ge 0$, $\omega \operatorname{Im}\mu \ge 0$), and Brillouin dispersive stored energy density.
- **Cryptographic `.m64` Binding (`binding.rs`):** Schema 105 BLAKE3-256 verification of `.m64` containers and 16-KB `BankedConstituentLut`, Schema 106 proper-rigid vs general-affine transform separation, and signed-`i128` rational clock half-open `[from, until)` validity intervals.
- **Cross-Modality Transduction (`transduction.rs`):** Photoacoustic thermoelastic pressure ($p_0 = \Gamma \mu_a \Phi$) with thermal/stress confinement checks, piezoelectric electro-elastic coupling ($k^2 < 1$), Duhamel-Neumann thermoelastic stress, coupled radar/sonar interface scattering, and explicit EMF ($\exp(-i\omega t)$) $\leftrightarrow$ QAC ($\exp(+i\omega t)$) I/Q carrier conjugation (`qrel:transducesWaveBetween`).

---

## 4. Frozen GPU/WESL ABI: `EmfWaveState` (80 Bytes — Implemented)

For real-time Etalon WESL/WGSL shaders, `MM64` `.10d` constitutive bindings (`WCTS-0014` §5.2), and closed-loop radiative-thermal coupling into `.m64` `Matter64Record` (`WCTS-0016` §6), the ecosystem freezes the 80-byte `#[repr(C, align(16))]` **`EmfWaveState`** struct (`etalon_render::spectral::matter64_emf::EmfWaveState`, re-exported in `container_10d::material_m64_emf`):

```rust
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct EmfWaveState {
    pub spectral_radiance: [f32; 8],  // 8 parameterized wavebands (arbitrary Hz/nm/um; NOT clamped to 380-780 nm)
    pub polarization_stokes: [f32; 4],// S0, S1, S2, S3
    pub phase_coherence: f32,
    pub scattering_albedo: f32,       // rho(lambda) integrated reflectance proxy
    pub extinction_coeff: f32,        // kappa(lambda)
    pub refractive_index_real: f32,   // n(lambda)
    pub absorbed_power_w_m2: f32,     // P_abs = integral alpha(lambda)*E_inc(lambda) dlambda -> .m64 delta-Q
    pub solar_band_absorptance: f32,  // alpha_solar (0.3-2.5 um), e.g. ~0.95 carbon-black vs ~0.18 TiO2-white
    pub thermal_lwir_emissivity: f32, // eps_LWIR (>3-15 um, Kirchhoff eps(lambda, T) = alpha(lambda, T))
    pub waveband_profile_id: u32,     // Index into WavebandCoverageDescriptor table
}
```

- **Compile-Time Invariant:** `size_of::<EmfWaveState>() == 80 && align_of::<EmfWaveState>() == 16` (exact WGSL `std430` `vec4` alignment, zero implicit tail padding).
- **Conservation & Closed-Loop Thermal Invariants:**
  - Across every waveband $\lambda$: $\rho(\lambda) + \tau(\lambda) + \alpha(\lambda) = 1$ (validated fail-closed in `SpectralOpticalBands::validate()`).
  - Kirchhoff's Law of Thermal Radiation: $\varepsilon(\lambda, T) = \alpha(\lambda, T)$ (`|thermal_lwir_emissivity - matter64.thermal_emissivity_lwir| <= 1e-4`).
  - Absorbed broadband irradiance $P_{\text{abs}}$ drives `.m64` thermodynamic heating ($\Delta Q = P_{\text{abs}}\,\Delta t \to \Delta T$ on `Matter64Record::temperature_k`), never substituting baked RGB/HEX color values for spectral absorptance.
- **Waveband Coverage Cross-Reference:** `waveband_profile_id` indexes the active **`WavebandCoverageDescriptor`** (`WCTS-0017b`, `WCTS-0020` `qhmc:OntologicalIndex`), allowing any 8-band parameterization across arbitrary Hz/nm/$\mu$m intervals (e.g., `WavebandProfile::BROADBAND_SOLAR_THERMAL`, UV pollinator bands, IR thermal, RF/microwave).

---

## 5. Retained `Q42EMF64` v2 Compatibility Layout (`q42/emf_container/`)

Existing v2 `.emf` files remain fully readable and writable for backward compatibility. Header, directory rows, and cells are each **64 bytes**, little-endian, followed by a mandatory 64-byte full-BLAKE3 chunk trailer (`64 * N + 64` bytes per chunk).

### 5.1 v2 Header (64 Bytes)
| Offset | Size/Type | Field and Meaning |
|---:|---|---|
| 0 | 8 bytes | `Q42EMF64` |
| 8 | u16 | Version `2` (or `3` with `Q42EMFX3` addendum, `WCTS-0017a`) |
| 10 | u16 | Container flags (`bit 0`: 8×8×8 bricks, `bit 1`: polarization, `bit 2`: spectral bands; `bit 3` legacy `BAO_VERIFIED` MUST be zero) |
| 12 | u32 | Number of directory rows |
| 16 | u64 | File-relative directory offset |
| 24 | f64 | Reference epoch in seconds |
| 32 | u32[3] | Grid dimensions in bricks, X/Y/Z |
| 44 | f32 | Voxel spacing in metres |
| 48 | f32[3] | Origin in metres |
| 60 | u32 | CRC-32C of header bytes `[0, 60)` |

### 5.2 v2 Directory Row (64 Bytes)
| Offset | Size/Type | Field |
|---:|---|---|
| 0 | u64 | Spatial Hilbert key |
| 8 | u64 | Chunk start, file-relative |
| 16 | u32 | Stored length including v2 trailer (`64 * cell_count + 64`) |
| 20 | u32 | Cell count, excluding trailer |
| 24 | u16 | Spectral band mask |
| 26 | u16 | Chunk flags (`bit 2 = 0x0004` mandatory full-BLAKE3 trailer; `bit 1` legacy prefix MUST be zero) |
| 28 | u32 | Time-slice index |
| 32 | 16 bytes | Historical `bao_hash_prefix`; MUST be all zero in v2/v3 |
| 48 | 12 bytes | Reserved; MUST be zero |
| 60 | u32 | CRC-32C of row bytes `[0, 60)` |

### 5.3 v2 Cell Record (`EmfCellRecord64`, 64 Bytes)
All 16 lanes are `f32`: `e_field_xyz` (`0, 4, 8`, V/m), `b_field_xyz` (`12, 16, 20`, T), `poynting_flux` (`24`, W/m²), `wavelength_nm` (`28`, nm), `refractive_n` (`32`), `extinction_k` (`36`), `coherence_phase` (`40`, rad), `stokes_q/u/v` (`44, 48, 52`), `spectral_sigma` (`56`), `confidence_alpha` (`60`).

### 5.4 v2 Full BLAKE3 Trailer, Bricks & Migration
- Each chunk stores `[0, 64*N)` exact cell bytes, `[64*N, 64*N+32)` full 32-byte `blake3::hash(R)`, and `[64*N+32, 64*N+64)` 32 zero bytes (excluded from cell iteration).
- Full brick = `8³ = 512` cells (`32,768` record bytes + `64` trailer bytes = `32,832` bytes), local Morton order (`X` at `3i`, `Y` at `3i+1`, `Z` at `3i+2`), macro 3D Hilbert key.
- `EmfContainerReader::parse` enforces default `16 MiB` file / `4096` row ceilings (`1,048,576` max dense cells). Version `1` legacy files require explicit `parse_legacy_with_limits` migration and MUST NEVER trigger silent fallback on v2/v3/v4 digest failure.

---

## 6. Implementation References

- Common v4 envelope: [`q42/field_envelope/mod.rs`](../../../crates/qualia-core-db/src/q42/field_envelope/mod.rs)
- v4 EMF profiles & operators: [`q42/emf_profiles/mod.rs`](../../../crates/qualia-core-db/src/q42/emf_profiles/mod.rs), [`q42/emf_operators/yee_fdtd.rs`](../../../crates/qualia-core-db/src/q42/emf_operators/yee_fdtd.rs)
- Schema 133 material coupling & transduction: [`q42/material_coupling/mod.rs`](../../../crates/qualia-core-db/src/q42/material_coupling/mod.rs)
- Frozen 80-byte `EmfWaveState` binding: [`container_10d/material_m64_emf.rs`](../../../crates/qualia-core-db/src/container_10d/material_m64_emf.rs)
- Retained v2/v3 compatibility codecs: [`q42/emf_container/header.rs`](../../../crates/qualia-core-db/src/q42/emf_container/header.rs), [`reader.rs`](../../../crates/qualia-core-db/src/q42/emf_container/reader.rs), [`writer.rs`](../../../crates/qualia-core-db/src/q42/emf_container/writer.rs)
- Full-spectrum contract & conformance: [`full-spectrum-field-contract.md`](full-spectrum-field-contract.md) (`WCTS-0017b`), [`file-format-conformance.md`](file-format-conformance.md) (`WCTS-0011`)
