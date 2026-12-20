# `GRM3` M64 Georaster Profile Companion (`.m64` v3.0)

- **Spec ID:** `WCTS-0016b`
- **Version:** `3.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Candidate Companion`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** Opt-in `.m64` v3 192-byte header (`64 B` base `M64Header` + `128 B` `GRM3` block), `64 × 64` raw Codec `0` strata chunks, strict fail-closed checked reader and caller-buffered writer in `q42/m64_matter/` and geospatial conversion modules.
  - **Proposed:** Codec `3` BLAKE3 chunk integrity revision for a future `GRM3` schema revision (v1 currently specifies raw Codec `0` strata chunks only).
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`)
- **Parent Specification:** [`m64-matter-container.md`](m64-matter-container.md) (`WCTS-0016`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Scope & Compatibility

For the base header, record modes (`0..=5`), and Codec `3` BLAKE3 profile, see the [M64 Matter Container Standard](m64-matter-container.md) (`WCTS-0016`). `GRM3` is an explicit opt-in v3 georaster profile; existing v1/v2 defaults (`M64_VERSION = 2`) remain unchanged, and earlier v1/v2 readers reject v3 fail-closed.

---

## 2. Extended Header Layout (Bytes `64..192`)

Version `3` requires canonical `m64\0` magic (rejects `e64\0`), `version = 3`, `flags = 0`, `header_size = 192`, and `chunk_table_offset = 192`. The initial 64-byte `M64Header` retains its standard fields and flags-covering CRC-32C; its `f32` origin and base elevation are summary values that **MUST** equal the `f32` narrowing of the authoritative `GRM3` fields.

The 128-byte little-endian `GRM3` block occupies absolute file offsets `64..192`:

| Block Bytes | Field |
|---|---|
| `0..4` | Magic `GRM3` |
| `4..6` / `6..8` | `u16` schema revision `1` / `u16` block size `128` |
| `8..16` / `16..24` | `u64` source width / `u64` source height (both nonzero) |
| `24..32` / `32..40` | `f64` first-cell-center latitude / longitude in degrees |
| `40..44` / `44..48` | `i32` origin elevation mm / `u32` cell size mm (nonzero) |
| `48..52` / `52..56` / `56..58` | Original `f32` epoch bits / `u32` SRID / `u16` vertical datum declaration |
| `58` / `59` / `60` | Row direction (`0` north, `1` south) / anchor (`0` first-cell-center) / basis (`0` local east-north) |
| `61` / `62` / `63` | Edge policy (`0` reject partial, `1` repeat nearest) / nodata policy (`0` none, `1` `i32` sentinel) / reserved zero |
| `64..68` / `68..72` | `i32` nodata sentinel (zero when none) / `u32` chunk grid size `64` |
| `72..80` / `80..88` / `88..96` | `u64` emitted records / `u64` chunks / `u64` parcel bytes |
| `96..124` / `124..128` | Reserved zero / CRC-32C of block bytes `0..124` |

---

## 3. Georeferencing, Elevation & Chunk Semantics

- **Anchor & Absolute Elevation:** The first sample center lies at the declared geographic anchor. Each `surface_elevation_mm` in Mode `0x02` strata records stores the absolute integer elevation in the declared vertical datum (including any nodata sentinel). Neither writer nor reader adds or subtracts `origin_elevation_mm` a second time.
- **Grid Orientation:** Columns increase east and rows increase in the declared north/south direction with uniform `cell_size_mm` spacing. Identifier codes (`SRID`, vertical datum) are retained declarations, not authority proofs; no implicit datum transformation or projection is performed by the container codec.
- **Chunks & Limits:** Dimensions and cell size must be nonzero, origin finite and within valid geographic ranges, epoch finite, and chunk axes within the 16-bit Hilbert grid. Each raw Codec `0` strata chunk holds `64 × 64 = 4096` row-major records contiguous after the directory. Directory SRID must match `GRM3`. All checksums, summary narrowings, counts, and exact lengths must agree; unsupported flags, codecs, modes, or reserved bytes fail closed.
- **Elevation-Only Population & Padding:** Only elevation is populated in strata records; remaining strata fields are zero and do not assert physical subsurface composition. Nodata is distinguishable from valid elevations with no interpolation. Samples outside `source_width × source_height` are padding (under repeat-nearest, equal to the closest edge sample; under reject-partial, partial chunks are refused); checked source accessors report out-of-extent separately from nodata.

---

## 4. Caller-Buffered Determinism & Assurance Scope

Callers supply output buffers, chunk-overlap scratch space, and explicit file/chunk/record limits. Writers preflight size, metadata, and cancellation before any write; decoders check cancellation and capacity before mutating caller buffers. Checksums detect accidental corruption only; authenticity and provenance require an enclosing verified manifest or signature (`WCTS-0020`, `WCTS-0030`).
