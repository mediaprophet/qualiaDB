# `Q42EMFX3` v3 Interpretation & Timed PCM Compatibility Companion (`.emf` v3.0)

- **Spec ID:** `WCTS-0017a`
- **Version:** `3.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Companion`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** `Q42EMF64` v3 opt-in extension (`Q42EMFX3` 64-byte locator, typed schema-1 interpretation JSON, aligned `pcm_f32_le` tracks with per-track BLAKE3 + extension BLAKE3 trailer) in `q42/emf_container/extension/`.
  - **Proposed:** None (new full-spectrum scientific electromagnetic authoring targets `Q42EMF64` v4 in `WCTS-0017`, new acoustic authoring targets `.qac` v1 in `WCTS-0018`, and real-time GPU/WESL wave coupling uses the frozen 80-byte `EmfWaveState` ABI).
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`, `etalon:`)
- **Parent Specification:** [`emf-container-format.md`](emf-container-format.md) (`WCTS-0017`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Situating `Q42EMFX3` v3 Relative to `Q42EMF64` v4 and `EmfWaveState` (80 B)

This companion specifies the opt-in **version `3`** (`Q42EMFX3`) compatibility addendum implemented by `q42/emf_container/` over the 64-byte v2 brick layout:
- **Canonical Forward Path (`Q42EMF64` v4, `WCTS-0017`):** New full-spectrum scientific electromagnetic datasets, Yee FDTD checkpoints, Mueller/IQ/Dose/Biofield profiles, and Schema 133 dispersive material coupling use the 128-byte common `field_envelope` (`Q42EMF64` v4).
- **Canonical Acoustic Path (`.qac` v1, `WCTS-0018`):** Standalone acoustic, elastic, haptic, and timed PCM/STFT datasets use `.qac` v1 rather than embedding PCM inside `.emf` v3.
- **Frozen GPU/WESL Path (`EmfWaveState`, 80 B):** Real-time radiative-thermal coupling into `.m64` `Matter64Record` and `MM64` material bindings uses the frozen 80-byte `EmfWaveState` ABI (`WCTS-0017` §4) indexed by `WavebandCoverageDescriptor` (`WCTS-0017b`), never clamping physical radiance to human-visible 380–780 nm.
- **Role of `Q42EMFX3` v3:** Preserves full read/write compatibility for v2-brick containers that carry explicit colour-preview declarations, exact rational timebases, explicit Hilbert order, and co-located original `pcm_f32_le` tracks. A failed v2/v3 integrity check never retries as v1 legacy.

---

## 2. Physical Field & Version Dispatch

The magic remains `Q42EMF64`; header version at offset `8` is `3`. Header, directory rows, cells (`EmfCellRecord64`), and alignment remain 64 bytes. RGB and PCM are never added as cell fields. All v2 mandatory full-chunk BLAKE3 trailer checks, CRC-32C checks, known flags, zero reserved fields, and limits remain in force.

The header and all directory rows precede canonical contiguous field chunks. Version `3` disallows duplicate `(spatial_hilbert_index, time_slice_index)` pairs and orders spatial keys monotonically; equal spatial keys at different times are valid. Every field chunk must end at or before `extension_start`. Field accessors return only cell records, excluding trailers and extension data.

---

## 3. Extension Layout & 64-Byte `Q42EMFX3` Locator

Immediately after the field chunks, append UTF-8 JSON metadata, zero padding to 64-byte alignment, the PCM section (each track zero-padded to alignment), a 64-byte full BLAKE3 trailer (32-byte digest + 32 zero bytes covering exact metadata + padding + padded PCM bytes), and a final 64-byte locator:

| Locator Byte Offset | Size | Meaning |
|---|---:|---|
| `0` | `8` | Magic `Q42EMFX3` |
| `8` | `8` | Absolute `extension_start` |
| `16` | `8` | Exact JSON byte length, excluding padding |
| `24` | `8` | Padded PCM section byte length |
| `32` | `8` | Extension parcel byte length |
| `40` | `4` | Track count |
| `44` | `4` | Extension schema version (`1`) |
| `48` | `12` | Zero reserved bytes |
| `60` | `4` | CRC-32C of locator bytes `[0..60)` |

`extension_start + parcel_length + 64 + 64` **MUST** equal exact file length. All arithmetic is checked; field and extension extents may not overlap. Readers validate the locator, admitted lengths, and complete extension BLAKE3 digest before parsing metadata. Unknown flags, schema versions, enum values, duplicate JSON keys, unknown metadata keys, nonzero padding, and overlapping track ranges fail closed.

---

## 4. Typed Metadata (`schema_version = 1`) & Original PCM Tracks

The JSON root has strictly `schema_version: 1`, `field`, and `audio_tracks`:
- **`field.colour`:** `spectral_only`, or `rgb_preview` (`primaries`: `rec709`/`rec2020`/`display_p3`, `white_point`: `d65`/`d50`, `transfer`: `linear`/`srgb`/`bt709`/`pq`/`hlg`, `observer: cie1931_2deg`, finite positive `reference_white_nits <= 1e9`). Declares a derivative interpretation only.
- **`field.timebase`:** Exact `epoch` (`scale`: `relative` | `unix_posix` | `tai`, signed `i64` seconds, `nanoseconds` in `0..1e9`), rational positive `ticks_per_second_num/den` (max `1e12` / `1e9`), signed `slice_start_tick`, positive `slice_step_ticks`. Header `f64` epoch agrees within 2 ULPs; exact integers remain authoritative.
- **`field.hilbert_order`:** Explicit `1..=8`, eliminating v2 order inference.
- **`field.spectral_semantics`:** `authored_wavelength_legacy_sigma` or `amplitude_centroid_legacy_sigma`.
- **`audio_tracks[]`:** `codec: pcm_f32_le`, typed `spec` (`id` 1..64 bytes, `purpose`: `recorded`/`sonification`/`reference`, `channels` `1..=32`, `channel_layout`: `mono`/`stereo`/`discrete`, rational `sample_rate_num/den` `<= 1e9` frames/s, `start_tick`, `units`: `normalized_amplitude` | `pascal` | `arbitrary`, positive `units_per_sample`), `frames`, aligned `pcm_offset`, `pcm_bytes == frames * channels * 4`, and 32-byte per-track `blake3`. All samples must be finite; exact bits including signed zero are preserved without resampling or band filtering.

---

## 5. Admission Limits & APIs

Conservative defaults: `16 MiB` whole file, `64 KiB` metadata, `16 MiB` aggregate PCM, `16` tracks (`1,048,576` max dense cells). `EmfContainerWriter::to_bytes_v3(field, tracks, limits)` writes v3; `EmfContainerReader::parse_with_extension_limits` admits v2/v3. `find_chunk_at_time` and `lookup_brick_cell_at_time` select exact stored time slices without substituting missing snapshots. V3 emitters admit wavelengths `1e-9..=1e18 nm` subject to finite `f32` storage.

`supports_legacy_visible_projection` permits an explicitly labelled human-visible derivative only under `spectral_only`; declared `rgb_preview` models refuse that fixed projection until calibrated gamut/transfer conversion is active. Local BLAKE3 checks do not substitute for outer QBDL manifest signatures (`WCTS-0020`, `WCTS-0030`).
