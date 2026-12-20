# Full-Spectrum Electromagnetic & Acoustic Field Contract

- **Spec ID:** `WCTS-0017b`
- **Version:** `1.9.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Companion`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** Arbitrary-Hz `q42::field_spectrum` (Schema 132 rev 1), `q42::field_envelope` v4 (`Q42EMF64` v4 & `.qac` v1), `q42::emf_profiles` (`0x0100..=0x0107`), `q42::material_coupling` (Schema 133 Debye/Lorentz/anisotropic permittivity/permeability, Kramers-Kronig passivity, Schema 200 acoustic coupling, photoacoustic/piezoelectric/thermoelastic transduction & I/Q carrier conjugation), frozen 80-byte **`EmfWaveState`** (`etalon_render::spectral::matter64_emf`, `container_10d::material_m64_emf`), `etalon-sense-core` `WavebandCoverageDescriptor`, and DICOM retained-source acquisition profiles.
  - **Proposed:** Embedding `WavebandCoverageDescriptor` and `transduction_links` inside `bundle/cbor_ld_manifest.rs` (`WP-SOTA-13B`, ABI frozen in `V1.9-V1.3-RECONCILIATION-BRIDGE.md` §6.5); additional non-human `qdb:FaunaSensoriumProfile` runtime projection presets in Etalon shaders.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qdb:`, `qhmc:`, `qrel:`, `qfmt:`, `etalon:`)
- **Companion Specifications:** [`emf-container-format.md`](emf-container-format.md) (`WCTS-0017`), [`qac-acoustic-container.md`](qac-acoustic-container.md) (`WCTS-0018`), [`m64-matter-container.md`](m64-matter-container.md) (`WCTS-0016`), [`hmc-container-format.md`](hmc-container-format.md) (`WCTS-0020`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Full-Spectrum Normative Invariant

Full-spectrum physical fidelity is an immutable invariant of the `.emf`, `.qac`, `.m64`, `.10d`, and `.hmc` architecture. **No container, schema, or constitutive wave ABI may clamp electromagnetic observations to the human-visible `380–780 nm` (or `400–700 nm`) band**, nor clamp mechanical/acoustic fields to human `20 Hz–20 kHz` hearing.

- **Electromagnetic Domain (`.emf`, `WCTS-0017`):** Retains actual physical quantities and coordinates across DC/static, ELF/VLF/RF, microwave, THz, LWIR/MWIR/SWIR/NIR infrared, visible, UV, EUV, X-ray, and gamma measurements. Static and aperiodic fields record absent carrier information explicitly without fabricating zero-frequency wavelengths. Quantum observables (phase, correlations, photon counts, entanglement) use dedicated registered descriptors rather than forcing a classical frequency axis.
- **Mechanical & Acoustic Domain (`.qac`, `WCTS-0018`):** Retains physically distinct acoustic pressure, particle velocity, Cauchy stress tensors, haptics, infrasound, audible sound, and medical/sonar ultrasound. Frequency overlap alone NEVER implies electromagnetic-to-acoustic equivalence; cross-domain coupling MUST be declared explicitly via **`qrel:transducesWaveBetween`**.
- **Derived Views vs. Physical Truth:** Human sRGB/HDR display images, legacy `Tensor10D.sigma` preview mappings, and perceptual sonification are derived standpoint projections. They NEVER replace calibrated source observations, and sensor/display hardware limits never narrow container scope.

---

## 2. `WavebandCoverageDescriptor`, `qdb:FaunaSensoriumProfile` & `qrel:transducesWaveBetween`

### 2.1 `WavebandCoverageDescriptor` (`qhmc:WavebandCoverageDescriptor`)
Every `.hmc` Chronicle (`qhmc:OntologicalIndex`, `WCTS-0020`), `etalon-sense-core` capture (`WCTS-0042`), and `EmfWaveState` waveband table (`waveband_profile_id`) declares explicit spectral coverage over arbitrary frequency intervals:
- `wave_domain`: `"electromagnetic-emf"` (`ElectromagneticEmf`) | `"mechanical-acoustic-qac"` (`MechanicalAcousticQac`)
- `min_freq_hz: f64` and `max_freq_hz: f64` (`0.0 <= min_freq_hz <= max_freq_hz`, finite)
- `representation`: declared physical quantity/axis encoding (e.g., Schema 132 radiometric bins, 8-band `EmfWaveState`, STFT/PCM/Cauchy-stress)
- `provenance_uri`: IRI of the originating sensor, calibrated response curve, or physical solver

### 2.2 `qdb:FaunaSensoriumProfile` (Non-Human & Specialized Observer Standpoints)
Visual and auditory rendering projects from the shared physical `.emf`/`.qac` fields through an observer's **`qdb:FaunaSensoriumProfile`** (extending `obs:`/`sense:` standpoints under `https://ns.civics.au/qualiadb/core#`) — supporting human trichromatic photopic/scotopic vision, avian tetrachromatic UV vision, pollinator UV-polarized sensing, pit-viper LWIR thermal sensing, cetacean/chiropteran ultrasonic echolocation, elephant infrasound, and synthetic instrumentation — without modifying the stored physical asset.

### 2.3 Explicit Cross-Domain Transduction (`qrel:transducesWaveBetween`)
Physical energy transfer between electromagnetic (`.emf`) and mechanical/acoustic (`.qac`) domains MUST be declared with an explicit **`qrel:transducesWaveBetween`** link (`transduction_links` in `qhmc:OntologicalIndex`: `{ emf_uri, qac_uri, transducer_kind }`), backed by a physical operator in `q42::material_coupling::transduction`:
- **Photoacoustic / Optoacoustic:** Thermoelastic pressure $p_0 = \Gamma \mu_a \Phi$ with thermal and stress confinement checks.
- **Piezoelectric / Electro-Elastic:** Electromechanical coupling factor $k^2 < 1$.
- **Thermoelastic (Duhamel-Neumann):** Radiatively absorbed power $P_{\text{abs}}$ driving `.m64` $\Delta T$ and mechanical stress.
- **Coupled Interface Scattering & Carrier Conjugation:** Explicit EMF ($\exp(-i\omega t)$) $\leftrightarrow$ QAC ($\exp(+i\omega t)$) I/Q baseband conjugation (`convert_iq_carrier_convention`).

---

## 3. Frozen 80-Byte `EmfWaveState` & Closed-Loop Radiative-Thermal Coupling

The GPU/WESL constitutive wave packet **`EmfWaveState`** (`#[repr(C, align(16))]`, 80 bytes, `WCTS-0017` §4) carries 8 parameterized arbitrary-Hz `spectral_radiance` bands, full 4-component `polarization_stokes`, `phase_coherence`, `scattering_albedo`, `extinction_coeff`, `refractive_index_real`, `absorbed_power_w_m2`, `solar_band_absorptance`, `thermal_lwir_emissivity`, and `waveband_profile_id`:
- Enforces band-wise conservation $\rho(\lambda) + \tau(\lambda) + \alpha(\lambda) = 1$ via `SpectralOpticalBands`.
- Enforces Kirchhoff parity $\varepsilon_{\text{LWIR}} = \alpha_{\text{LWIR}}$ against `.m64` `Matter64Record::thermal_emissivity_lwir` (`WCTS-0016` §6).
- Feeds `absorbed_power_w_m2` into `.m64` thermal state (`temperature_k`), distinguishing high-absorptance dark surfaces from low-absorptance reflective surfaces physically rather than via baked RGB albedos.

---

## 4. Implemented Spectral & Material Coupling Primitives (`qualiaDB@0.0.41.6`)

### 4.1 Radiometric Spectral Axis (`q42::field_spectrum`, Schema 132 rev 1)
`admit_axis(Block, expected_samples, Limits, ResponseValidator)` admits positive finite ascending `f64` `frequency_hz` or `vacuum_wavelength_m` coordinates with no visible-band restriction (`N` coordinates for point samples, `N + 1` edges for bin integrals/averages):

| Quantity | Frequency Axis | Vacuum Wavelength Axis |
|---|---|---|
| `spectral_radiance` | $\text{W}\,\text{sr}^{-1}\,\text{m}^{-2}\,\text{Hz}^{-1}$ | $\text{W}\,\text{sr}^{-1}\,\text{m}^{-2}\,\text{m}^{-1}$ |
| `spectral_irradiance` | $\text{W}\,\text{m}^{-2}\,\text{Hz}^{-1}$ | $\text{W}\,\text{m}^{-2}\,\text{m}^{-1}$ |
| `bin_integrated_radiance` | $\text{W}\,\text{sr}^{-1}\,\text{m}^{-2}$ | $\text{W}\,\text{sr}^{-1}\,\text{m}^{-2}$ |
| `bin_integrated_irradiance` | $\text{W}\,\text{m}^{-2}$ | $\text{W}\,\text{m}^{-2}$ |
| `dimensionless_reflectance` | `1` | `1` |

Checked helpers perform $c/f$, photon-energy conversion, and point-density Jacobians (reversing ordering explicitly on wavelength/frequency conversion; rejecting density Jacobians on reflectance or bin integrals; failing closed on overflow/underflow). Sensor response references require an explicit typed `ResponseValidator` rather than assuming a flat response.

### 4.2 Live `q42::material_coupling` Suite (Schema 133, Schema 200 & Transduction)
- **Schema 133 (`constitutive.rs`, `dispersion.rs`):** Multi-pole Debye + Lorentz + ohmic conductivity $\varepsilon(\omega), \mu(\omega)$; $3\times 3$ symmetric/Hermitian anisotropic constitutive tensors; active Hamilton quaternion rotations (`1e-12` tolerance); Kramers-Kronig passivity & Brillouin energy density.
- **Schema 200 (`acoustic_coupling.rs`):** Fluid and isotropic/orthotropic elastic media, 6-component `CauchyStress6`, planar normal/oblique fluid-fluid and fluid-solid Zoeppritz energy partitioning ($R_E + T_E = 1$), power-law acoustic attenuation, and strict EMF vs QAC material namespace separation.
- **Cryptographic Binding (`binding.rs`):** Schema 105 `.m64` & 16-KB `BankedConstituentLut` BLAKE3-256 verification, Schema 106 proper-rigid vs general-affine transforms, and signed-`i128` rational clock half-open validity intervals.
- **Transduction (`transduction.rs`):** Photoacoustic, piezoelectric, Duhamel-Neumann thermoelastic, coupled radar/sonar scattering, and EMF/QAC I/Q carrier conjugation.

### 4.3 External Acquisition & DICOM Preservation
DICOM integration preserves exact retained-source acquisition bytes, bounded nested datasets, enhanced per-frame geometry/identities, quantitative mappings, and lossless monochrome 8/16-bit RLE views without claiming universal transfer-syntax or full IOD conformance. Existing Etalon sensing (`etalon-sense-core`, `WCTS-0042`) and QualiaDB sensing records reuse these contracts without discarding raw measurements.
