# M64 Matter Container Standard (`.m64` v2.1)

- **Spec ID:** `WCTS-0016`
- **Version:** `2.1.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Specification`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** `.m64` v1/v2 64-byte header, 64-byte chunk directory, Modes `0–5` (Point `0x00`, Holo `0x01`, Strata `0x02`, Phase Junction `0x03`, Shell `0x04`, and **BioTissue `0x05` `M64BioTissueRecord`**), Codec `3` full 32-byte BLAKE3 + 32-byte zero trailer, `LRM3` 128-byte local reference frame, opt-in developmental `GRM3` v3 georaster, and frozen 64-byte GPU/WESL constitutive ABI `Matter64Record` (`etalon_render::spectral::matter64_emf`, `container_10d::material_m64_emf`).
  - **Proposed:** LZ4 compressed chunk Codec `1` (declared/reserved, rejected by checked reader); Codec `3` upgrade for `GRM3` v3.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`, `etalon:`)
- **Companion Specifications:** [`e64-compatibility-format.md`](e64-compatibility-format.md) (`WCTS-0016a`), [`m64-georaster-v3.md`](m64-georaster-v3.md) (`WCTS-0016b`), [`10d-container-standard.md`](10d-container-standard.md) (`WCTS-0014`), [`emf-container-format.md`](emf-container-format.md) (`WCTS-0017`), [`file-formats-overview.md`](file-formats-overview.md) (`WCTS-0010`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Purpose and Identity

M64 stores fixed 64-byte matter records organized into independently addressed chunks. Point samples, holographic matter, subsurface strata, phase junctions, shells, and biological tissues are distinct record modes; each chunk carries a single mode. This is not the `.emf` electromagnetic-field container (`WCTS-0017`). Canonical magic is the four bytes `6d 36 34 00` (`m64` followed by NUL). The [E64 compatibility spelling](e64-compatibility-format.md) (`WCTS-0016a`), `65 36 34 00`, is accepted for v1/v2 only. Extension-based guessing **MUST NOT** replace magic/version checks.

All scalar fields use little-endian encoding. Directory offsets are absolute file offsets. Fixed-width records do not imply that arbitrary source bytes may safely be cast to native structs: alignment, endianness, range validation, and lifetime remain obligations.

---

## 2. Header: 64 Bytes

| Offset | Bytes | Type | Meaning |
|---:|---:|---|---|
| 0 | 4 | bytes | Canonical magic (`6d 36 34 00`; `65 36 34 00` admitted for v1/v2 compat) |
| 4 | 4 | u32 | Version (`2` default writer; `1`, `2`, opt-in `3` GRM3 readable) |
| 8 | 8 | u64 | Header size: `64` for v1/v2; `192` for GRM3 v3 |
| 16 | 8 | u64 | Exact total file length |
| 24 | 8 | f32[2] | Spatial origin: latitude, longitude |
| 32 | 8 | f32[2] | Elevation datum: base altitude in metres, vertical scale factor |
| 40 | 8 | u64 | Directory offset |
| 48 | 8 | u64 | Number of 64-byte directory rows |
| 56 | 4 | u32 | Header CRC-32C |
| 60 | 4 | u32 | Flags |

The current header CRC covers **the concatenation of bytes `[0, 56)` and `[60, 64)`** (excluding bytes `[56, 60)` rather than zeroing them). Historical CRCs covering only `[0, 56)` are accepted for read compatibility only; new writers MUST emit the flags-covering CRC.

Recognized flags are bit 4 (`0x10`, 16³ volumetric brick layout) and bit 5 (`0x20`, `LRM3` local reference frame present). Other bits are rejected by the checked profile. `LRM3` starts at `header_size` and occupies 128 bytes before the directory without changing the v1/v2 `header_size` field from `64`. `GRM3` v3 requires `flags == 0`.

---

## 3. Directory: 64 Bytes per Chunk

| Offset | Bytes | Type | Meaning |
|---:|---:|---|---|
| 0 | 16 | bytes | Chunk UUID |
| 16 | 8 | u64 | Hilbert key |
| 24 | 8 | u64 | Parcel offset (`payload_offset` wire alias) |
| 32 | 4 | u32 | Stored byte length, including any trailer |
| 36 | 4 | u32 | Record count, excluding the trailer |
| 40 | 4 | u32 | Spatial reference identifier (`SRID`; `0` for `LRM3` local micrometre) |
| 44 | 2 | u16 | LUT epoch |
| 46 | 1 | u8 | Record mode (`0x00..=0x05`) |
| 47 | 1 | u8 | Codec identifier |
| 48 | 12 | bytes | Defective historical digest prefix; zero in current raw/full profiles |
| 60 | 4 | u32 | CRC-32C of row bytes `[0, 60)` |

Mode identifiers (`M64CellMode` in `q42/m64_matter/layout.rs`) are:
- `0x00` (`M64_MODE_POINT`): Point
- `0x01` (`M64_MODE_HOLO`): Holo
- `0x02` (`M64_MODE_STRATA`): Strata
- `0x03` (`M64_MODE_PHASE_JUNCTURE`): Phase Junction
- `0x04` (`M64_MODE_SHELL`): Shell
- `0x05` (`M64_MODE_BIO_TISSUE`): **BioTissue** (`M64BioTissueRecord`, per-record CRC-32C)

Unsupported mode values **MUST** fail closed (`M64Error::InvalidRecordMode`) before record interpretation.

| Codec | Encoding and Acceptance |
|---:|---|
| `0` | Raw records, exactly `64 × count` bytes. With a zero prefix, accepted without cryptographic chunk assurance. A nonzero prefix requires explicit legacy migration admission. |
| `1` | Reserved/declared LZ4 path; rejected by the checked reader. |
| `2` | Defective legacy prefix-verified records, exactly `64 × count`. Migration-only. |
| `3` | Current full BLAKE3 records: exactly `64 × count + 64`; prefix bytes MUST be zero. |

For Codec `3`, the final 64 bytes contain the **complete 32-byte default BLAKE3 digest over only the record bytes**, followed by 32 zero bytes. All 32 digest bytes and all 32 padding bytes are checked. Per-record CRC fields (where present) are included in the hashed bytes. The trailer is excluded from record iteration and GPU upload.

---

## 4. Record Modes (64 Bytes Each)

Every table below spans exactly 64 bytes. The generic container reader does not certify physical plausibility; consumers must validate finite values, domain bounds, referenced topology, and units before simulation.

### 4.1 Point Record (Mode `0x00`)

| Offset | Bytes | Type | Meaning |
|---:|---:|---|---|
| 0 | 12 | f32[3] | Local x/y offsets in metres; z in metres relative to datum |
| 12 | 4 | f32 | Intensity |
| 16 | 6 | i16[3] | Quantized normal (clamped `[-1, 1]` × `32767`) |
| 22 | 1 | u8 | ASPRS LiDAR classification |
| 23 | 1 | u8 | Return information |
| 24 | 8 | u8[8] | Spectral channels |
| 32 | 4 | u32 | Packed density, hardness, hydraulic porosity, and flags |
| 36 | 4 | u32 | Timestamp, epoch seconds |
| 40 | 8 | u64 | FNV-based DID reference |
| 48 | 16 | bytes | Reserved |

Point records have no per-record CRC; Codec `3` supplies chunk integrity.

### 4.2 Holo Record (Mode `0x01` — `M64HoloRecord`)

| Offset | Bytes | Type | Meaning |
|---:|---:|---|---|
| 0 | 6 | binary16[3] | Local origin (`x, y, z`) |
| 6 | 1 | u8 | Metric variety: `0` Euclidean, `1` cyclic, `2` hyperbolic |
| 7 | 1 | u8 | Semantic node index |
| 8 | 2 | i16 | Parent joint offset (`0` = root) |
| 10 | 4 | binary16[2] | Allometric scale bounds `[min_scale, max_scale]` |
| 14 | 2 | i16 | Topological spin / phyllotaxis curl |
| 16 | 6 | binary16[3] | Natural eigen-frequencies `(ω_x, ω_y, ω_z)` |
| 22 | 2 | binary16 | Damping decay (`γ`) |
| 24 | 2 | binary16 | Mass amplitude (`α`-axis) |
| 26 | 2 | u16 | Phase attractor mask (`q` branches) |
| 28 | 4 | u32 | Packed Hamiltonian potential well parameters |
| 32 | 12 | i8[12] | Spherical/Bessel SDF harmonic weights |
| 44 | 4 | i8[4] | Tropism sensitivities `[Photo, Gravito, Hydro, Wind]` |
| 48 | 6 | u8[6] | 6-band parameterized EMF reflectance spectrum (band intervals declared via `WavebandCoverageDescriptor`, never restricted to 380–780 nm) |
| 54 | 2 | u8[2] | `[subsurface_scattering, microfacet_roughness]` |
| 56 | 8 | u64 | Provenance DID hash |

Holo records have no per-record CRC; Codec `3` supplies chunk integrity.

### 4.3 Strata Record (Mode `0x02`)

| Offset | Bytes | Type | Meaning |
|---:|---:|---|---|
| 0 | 4 | i32 | Surface elevation, mm |
| 4 | 2 | u16 | Water-table depth, mm |
| 6 | 2 | u16 | Fluid depth, mm |
| 8 | 4 | i16[2] | Horizontal velocity, mm/s |
| 12 | 2 | u16 | Sediment concentration, ppm |
| 14 | 2 | u16 | Roughness code (millimetre convention) |
| 16 | 12 | u16[6] | Layer thicknesses, mm |
| 28 | 6 | u8[6] | Layer material/LUT indices |
| 34 | 6 | u8[6] | Moisture fractions, `0–255` |
| 40 | 6 | u8[6] | Compaction codes |
| 46 | 6 | u8[6] | Artefact codes |
| 52 | 2 | u16 | Shear strength, kPa |
| 54 | 2 | u16 | Repose angle, tenths of a degree |
| 56 | 2 | u16 | Dielectric coefficient × 100 |
| 58 | 2 | u16 | Acoustic speed, m/s |
| 60 | 4 | u32 | CRC-32C over `[0, 60)` |

Material indices and LUT epochs require an agreed consumer-side LUT bank; the base header defines no implicit embedded LUT section.

### 4.4 Phase Junction Record (Mode `0x03`)

| Offset | Bytes | Type | Meaning |
|---:|---:|---|---|
| 0 | 8 | u64 | DID reference |
| 8 | 8 | u64 | Lamport clock |
| 16 | 12 | i32[3] | Anchor, mm |
| 28 | 4 | u32 | Branch identifier |
| 32 | 4 | u32 | Event flags (`0–4`: excavation, collapse, flood, cartoon, speculative) |
| 36 | 4 | f32 | Action value (profile-dependent) |
| 40 | 16 | f32[4] | Stress values |
| 56 | 2 | u16 | Radius, mm |
| 58 | 1 | u8 | Material identifier |
| 59 | 1 | u8 | Delay in ticks |
| 60 | 4 | u32 | CRC-32C over `[0, 60)` |

### 4.5 Shell Record (Mode `0x04`)

| Offset | Bytes | Type | Meaning |
|---:|---:|---|---|
| 0 | 4 | u32 | Face identifier |
| 4 | 12 | u32[3] | Vertex references |
| 16 | 12 | u32[3] | Edge references |
| 28 | 12 | f32[3] | Normal |
| 40 | 12 | f32[3] | Centroid |
| 52 | 4 | f32 | Crease value |
| 56 | 4 | u32 | Flags |
| 60 | 4 | u32 | CRC-32C over `[0, 60)` |

### 4.6 BioTissue Record (Mode `0x05` — `M64BioTissueRecord`, Implemented)

Defined in [`crates/qualia-core-db/src/q42/m64_matter/bio_tissue_record.rs`](../../../crates/qualia-core-db/src/q42/m64_matter/bio_tissue_record.rs) (`M64_MODE_BIO_TISSUE = 0x05`, `#[repr(C, align(64))]`, maps 1:1 to WGSL `array<vec4<u32>, 4>`, zero implicit padding). Encodes spatially varying bone density, trabecular/collagen fabric, muscle fiber orientation, myosteatosis, and fascia SDF sliding inside `16³` Hilbert bricks in `LRM3` anatomical micrometre coordinates:

| Offset | Bytes | Type | Field & Normative Meaning |
|---:|---:|---|---|
| 0 | 8 | u64 | `header`: packed cell/element header (`SKL2` element index, local voxel coords, flags) |
| 8 | 2 | u16 | `tissue_class_id`: `0` Empty, `1` CorticalBone, `2` TrabecularBone, `3` HyalineCartilage, `4` CalcifiedTesserae, `5` CuticularSclerite, `6` SkeletalMuscle, `7` Myocardium, `8` FasciaAponeurosis, `9` Adipose, `10` Lumen, `11` EpicardialFat |
| 10 | 2 | u16 | `ontogeny_pathology_flags`: `0` Intact, bit 0 Osteopenic, bit 1 Osteoporotic, bit 2 SoftCallus, bit 3 HardCallus, bit 4 Sclerotic, bit 5 Implant |
| 12 | 2 | u16 | `apparent_density_kg_m3`: wet density $\rho_{\text{app}}$ ($\text{kg}/\text{m}^3$) |
| 14 | 2 | u16 | `mineral_vbmd_mg_cm3`: quantitative CT volumetric BMD ($\text{mg HA}/\text{cm}^3$) |
| 16 | 2 | u16 | `porosity_bv_tv_q16`: bone volume fraction (BV/TV) or porosity in Q16 (`0..65535 → 0.0..1.0`) |
| 18 | 2 | u16 | `mineralization_ratio_q16`: calcification/mineralization ratio in Q16 (`0..65535 → 0.0..1.0`) |
| 20 | 2 | binary16 | `elastic_e1_mpa_f16`: longitudinal Young's modulus $E_1$ (`f16` MPa) |
| 22 | 2 | binary16 | `elastic_e2_mpa_f16`: transverse Young's modulus $E_2$ (`f16` MPa) |
| 24 | 2 | binary16 | `elastic_e3_mpa_f16`: out-of-plane Young's modulus $E_3$ (`f16` MPa) |
| 26 | 2 | binary16 | `shear_g12_mpa_f16`: in-plane shear modulus $G_{12}$ (`f16` MPa) |
| 28 | 8 | i16[4] | `fabric_quat_snorm16`: orthotropic trabecular/collagen fabric orientation quaternion `(x, y, z, w)` in SNORM16 |
| 36 | 4 | i16[2] | `fiber_dir_oct16`: primary fiber/osteon/fascicle direction on $S^2$ as octahedral 16-bit pair |
| 40 | 1 | i8 | `muscle_hu_q8`: skeletal muscle CT radiodensity in signed HU (`-128..127`) |
| 41 | 1 | u8 | `imat_frac_q8`: intramuscular adipose tissue (IMAT / PDFF) fraction in Q8 (`0..255 → 0.0..1.0`) |
| 42 | 2 | binary16 | `fascia_sdf_mm_f16`: signed distance to nearest fascia/aponeurosis plane (`f16` mm) |
| 44 | 2 | u16 | `perfusion_metabolic_q16`: normalized tissue perfusion/metabolic activity in Q16 (`0..65535 → 0.0..1.0`) |
| 46 | 2 | u8[2] | `reserved`: must be zero |
| 48 | 8 | u64 | `epistemic_method_packed`: packed epistemic tier, observation method, observer role, stability, and confidence |
| 56 | 4 | u32 | `optical_lut_index`: subsurface optical/radiometric albedo + scattering index into banked LUT |
| 60 | 4 | u32 | `crc32c`: CRC-32C checksum over bytes `[0, 60)` |

---

## 5. Spatial Layout & Local Reference Frame (`LRM3`)

The volumetric brick profile uses `16 × 16 × 16` records (`4096` records per brick). Local Morton order interleaves the 4 bits of `x`, `y`, `z` (`x` at `3i`, `y` at `3i+1`, `z` at `3i+2`). Macro brick order uses a Hilbert key (helpers support orders up to 21; producers and consumers must agree on order). A full Codec `3` brick occupies `262,208` bytes (`262,144` record bytes + `64`-byte BLAKE3 trailer).

`LRM3` is a 128-byte block placed at `header_size` when flag `0x20` is set:

| Offset | Bytes | Type | Meaning |
|---:|---:|---|---|
| 0 | 4 | bytes | `LRM3` |
| 4 | 2 | u16 | Version `1` |
| 6 | 1 | u8 | Tier |
| 7 | 1 | u8 | Frame: `0` Cartesian, `1` cylindrical, `2` spherical |
| 8 | 8 | u64 | DID reference |
| 16 | 24 | f64[3] | Origin |
| 40 | 16 | f32[4] | Quaternion `x, y, z, w` |
| 56 | 12 | f32[3] | Scale in micrometres |
| 68 | 12 | i32[3] | Minimum bounds, micrometres |
| 80 | 12 | i32[3] | Maximum bounds, micrometres |
| 92 | 32 | bytes | Reserved |
| 124 | 4 | u32 | CRC-32C over `[0, 124)` |

---

## 6. Frozen GPU/WESL Constitutive ABI: `Matter64Record` (64 Bytes — Implemented)

To bind `.m64` continuum matter properties directly to Etalon WESL/WGSL shaders, `MM64` `.10d` constitutive sidecars (`WCTS-0014` §5.2), and closed-loop radiative-thermal `.emf` coupling (`EmfWaveState`, `WCTS-0017` §7), the ecosystem freezes the 64-byte `#[repr(C, align(64))]` **`Matter64Record`** ABI (`etalon_render::spectral::matter64_emf::Matter64Record`, re-exported in `qualia_core_db::container_10d::material_m64_emf`):

```rust
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Matter64Record {
    pub mass_density: f32,            // rho: kg / m^3
    pub youngs_modulus: f32,          // E: Pa
    pub shear_modulus: f32,           // G: Pa
    pub poisson_ratio: f32,           // nu: dimensionless
    pub moisture_turgor_ratio: f32,   // 0.0 (bone dry) .. 1.0 (full turgor)
    pub thermal_capacity: f32,        // c_p: J / (kg * K)
    pub thermal_conductivity: f32,    // k: W / (m * K)
    pub yield_strength: f32,          // Pa
    pub biochemical_marker_id: u32,   // Saponin / resin / oil profile ID
    pub dielectric_permittivity: f32, // Relative eps_r
    pub acoustic_velocity_shear: f32, // m / s
    pub acoustic_velocity_bulk: f32,  // m / s
    pub damping_loss_factor: f32,     // eta: dimensionless loss factor
    pub porosity: f32,                // Pore volume fraction [0, 1]
    pub temperature_k: f32,           // Thermodynamic temperature T (K, default 293.15)
    pub thermal_emissivity_lwir: f32, // Kirchhoff LWIR emissivity eps_LWIR (>3-15 um, [0, 1])
}
```

- **Compile-Time Invariant:** `size_of::<Matter64Record>() == 64 && align_of::<Matter64Record>() == 64`.
- **Thermodynamic Extension Note:** The final 8 bytes (`temperature_k` at offset `56` and `thermal_emissivity_lwir` at offset `60`) allocate the former 2-float reserved tail from earlier audit drafts so closed-loop radiative heating ($\Delta Q = P_{\text{abs}} \cdot \Delta t \to \Delta T = \Delta Q / (\rho \, c_p \, d)$) and Kirchhoff LWIR emission ($\varepsilon_{\text{LWIR}} = \alpha_{\text{LWIR}}$) stay strictly inside one 64-byte L1 cache line.

---

## 7. `GRM3` Georaster v3

The [GRM3 companion](m64-georaster-v3.md) (`WCTS-0016b`) specifies the 128-byte metadata block at file offsets `64..192`. It uses canonical `m64\0` magic, `header_size = 192`, `chunk_table_offset = 192`, `flags = 0`, and **raw Codec `0` strata chunks** (`64 × 64` row-major cells, `4096` records per chunk). Codec `3` must not be substituted without a separately versioned `GRM3` revision.

---

## 8. Checked Admission, Migration & Worked Layout

The checked reader bounds file bytes, directory rows, and total records via explicit limits, validates exact declared file length, version, header size, flags, header/directory CRCs, and non-overlapping chunk ranges via caller-provided interval scratch. Record CRCs are verified for Modes `2`, `3`, `4`, and `5` (`Strata`, `PhaseJuncture`, `Shell`, `BioTissue`); Modes `0` and `1` (`Point`, `Holo`) rely on Codec `3` BLAKE3 chunk integrity.

Default parsing rejects Codec `2` and Codec `0` chunks with nonzero legacy prefixes (`parse_legacy_with_limits` is explicit migration-only). For migration, validate source records and independent provenance, compute full 32-byte BLAKE3 digests, append 64-byte trailers, set Codec `3`, zero the 12-byte prefix, rebuild CRCs/lengths, and verify under the default checked reader.

A minimal illustrative v2 one-record Codec `3` layout: header `[0, 64)`, directory `[64, 128)`, record `[128, 192)`, BLAKE3 digest `[192, 224)`, zero trailer padding `[224, 256)` (`offset = 128`, `stored_len = 128`, `count = 1`, `codec = 3`, `total_file_size = 256`).

---

## 9. Implementation Authority

- Container & layout: [`q42/m64_matter/mod.rs`](../../../crates/qualia-core-db/src/q42/m64_matter/mod.rs), [`layout.rs`](../../../crates/qualia-core-db/src/q42/m64_matter/layout.rs), [`chunk_directory.rs`](../../../crates/qualia-core-db/src/q42/m64_matter/chunk_directory.rs), [`checked_reader.rs`](../../../crates/qualia-core-db/src/q42/m64_matter/checked_reader.rs), [`bio_tissue_record.rs`](../../../crates/qualia-core-db/src/q42/m64_matter/bio_tissue_record.rs), [`holo_record.rs`](../../../crates/qualia-core-db/src/q42/m64_matter/holo_record.rs), [`lrm3.rs`](../../../crates/qualia-core-db/src/q42/m64_matter/lrm3.rs)
- Shared BLAKE3 chunk integrity: [`q42/chunk_integrity/mod.rs`](../../../crates/qualia-core-db/src/q42/chunk_integrity/mod.rs)
- Constitutive GPU/MM64 binding: [`container_10d/material_m64_emf.rs`](../../../crates/qualia-core-db/src/container_10d/material_m64_emf.rs)
- Conformance: [`file-format-conformance.md`](file-format-conformance.md) (`WCTS-0011`)
