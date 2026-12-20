# E64 Compatibility Format Companion (`.e64` v2.1)

- **Spec ID:** `WCTS-0016a`
- **Version:** `2.1.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Companion`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** `e64\0` (`65 36 34 00`) compatibility magic admission in `q42/m64_matter/layout.rs` and `checked_reader.rs` for v1/v2 across all six M64 modes (`0x00` Point through `0x05` BioTissue) and Codec `3` BLAKE3 chunk integrity.
  - **Proposed:** None (new authoring emits canonical `m64\0`; `e64\0` is strictly a compatibility alias).
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`)
- **Parent Specification:** [`m64-matter-container.md`](m64-matter-container.md) (`WCTS-0016`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Identity and Scope

E64 is the historical `e64` plus NUL magic spelling of the M64 matter container. It is **not** an alias for `.emf` (`WCTS-0017`), a second electromagnetic-cell encoding, or an independent 64-byte field schema. Its first four bytes are `65 36 34 00`. The checked matter reader accepts this spelling for versions `1` and `2`. Canonical new M64 authoring uses `6d 36 34 00`. Opt-in `GRM3` version 3 (`WCTS-0016b`) requires canonical `m64\0` magic and rejects `e64\0`.

---

## 2. Complete Wire Mapping

Every structural rule and record table in the [M64 standard](m64-matter-container.md) (`WCTS-0016`) applies unchanged to E64 v1/v2 except the four magic bytes:

| Component | Size and Interpretation |
|---|---|
| Header | 64 bytes; `u32` version at `4`, `u64` header size at `8`, exact total length at `16`, directory offset/count at `40`/`48`, CRC at `56`, flags at `60` |
| Header CRC | CRC-32C over concatenated `[0, 56)` and `[60, 64)`; includes the `e64\0` magic bytes |
| Optional `LRM3` | 128 bytes at `header_size` offset when flag `0x20` is set |
| Directory | 64 bytes per row; mode at `46`, codec at `47`, obsolete prefix at `48`, CRC at `60` |
| Records | 64 bytes each; Modes `0` Point, `1` Holo, `2` Strata, `3` Phase Junction, `4` Shell, and **`5` BioTissue (`M64BioTissueRecord`)** |
| Spatial profile | Optional 16³ bricks under flag `0x10`; local Morton and macro Hilbert conventions identical to M64 |
| Full integrity | Codec `3`, full 32-byte BLAKE3 digest plus 32 zero bytes after the records |

Numeric fields are little-endian. Embedded `f32`/`f64`/`binary16` encodings, georeferencing, reserved fields, LUT resolution, record CRC coverage (Modes `2..=5`), and reader limits are identical to M64.

---

## 3. Current Integrity Profile & Migration

An E64 chunk using Codec `3` has stored length `64 × record_count + 64`. Its obsolete 12-byte prefix **MUST** be all zero. Its 64-byte trailer contains BLAKE3 over precisely the record bytes followed by 32 zero bytes; all 64 trailer bytes are verified and excluded from record iteration.

Codec `0` with zero prefix remains an admitted raw profile without cryptographic chunk integrity. Codec `1` is rejected by the checked reader. Codec `2`, and Codec `0` with nonzero prefixes, are defective historical encodings admitted only via `parse_legacy_with_limits`.

Migration procedure:
1. Identify magic, version, header, mode, and codec under explicit resource limits.
2. Admit legacy prefixes only through the explicit migration API.
3. Validate actual records and independent trusted commitments, append full 64-byte BLAKE3 trailers, select Codec `3`, and zero the 12-byte prefix.
4. Recalculate lengths, offsets, directory CRCs, and (when canonicalizing magic to `m64\0`) header CRC.
5. Revalidate under the default checked reader and regenerate any enclosing `QBDL` Chronicle digests/signatures.

---

## 4. Worked Layout & Source Ownership

A minimal one-record v2 Codec `3` object uses header `[0, 64)`, directory `[64, 128)`, record `[128, 192)`, BLAKE3 digest `[192, 224)`, and zero padding `[224, 256)` (`count = 1`, `stored_len = 128`, `codec = 3`, `total_file_size = 256`). It differs from the corresponding M64 object only in the 4-byte magic and resulting header CRC.

E64 shares [`q42/m64_matter/layout.rs`](../../../crates/qualia-core-db/src/q42/m64_matter/layout.rs), [`checked_reader.rs`](../../../crates/qualia-core-db/src/q42/m64_matter/checked_reader.rs), and [`q42/chunk_integrity/mod.rs`](../../../crates/qualia-core-db/src/q42/chunk_integrity/mod.rs). See [`file-format-conformance.md`](file-format-conformance.md) (`WCTS-0011`) for executed checks.
