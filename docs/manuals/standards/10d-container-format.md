# `.10d` QuantizedMesh Numeric Parcel Companion (`SectionType::QuantizedMesh`)

- **Spec ID:** `WCTS-0014a`
- **Version:** `2.1.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Companion`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** 40-byte `MeshMiniHeader`, `u16` quantized vertex array, `u16`/`u32` triangle index array, fail-closed ordered finite bounds validation, and exact `f64` endpoint-preserving dequantization in `crates/qualia-core-db/src/container_10d/mesh_section.rs` (regression suite in `tests/mesh_section_bounds.rs`).
  - **Proposed:** Wide-span `f64` encoder quantization parity (current encoder computes span in `f32`); `MSHL` v2 cohort-tagged meshlet codec (`WP-SOTA-14`, targeting the frozen 32-byte `CohortDescriptor` GPU ABI).
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`, `etalon:`)
- **Parent Specification:** [`10d-container-standard.md`](10d-container-standard.md) (`WCTS-0014`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Scope

This document is the focused numeric companion to [`10d-container-standard.md`](10d-container-standard.md) (`WCTS-0014`), specifying the exact binary layout and coordinate decode contract of `SectionType::QuantizedMesh` (`1`). Tensor coordinate semantics remain governed by [`q42-10d-tensor-standard.md`](q42-10d-tensor-standard.md) (`WCTS-0015`); the outer 64-byte header and 24-byte section-table envelope remain governed by `WCTS-0014`.

---

## 2. Binary Layout (`MeshMiniHeader`, 40 Bytes)

A `QuantizedMesh` section begins with a fixed 40-byte `#[repr(C)]` `MeshMiniHeader`, followed by quantized vertex coordinates, then triangle indices:

| Offset | Bytes | Field | Normative Meaning |
|---:|---:|---|---|
| 0 | 2 | `flags: u16` | Bit 0 (`0x0001`) selects `u16` triangle indices; zero selects `u32`. Any other set bit is rejected fail-closed. |
| 2 | 2 | `reserved_u16: u16` | Must be zero. |
| 4 | 4 | `vertex_count: u32` | Number of vertices; decoder ceiling is `4,194,304`. |
| 8 | 4 | `triangle_count: u32` | Number of triangles; decoder ceiling is `4,194,304`. |
| 12 | 12 | `min: [f32; 3]` | Inclusive per-axis lower endpoint of the dequantization frame. |
| 24 | 12 | `max: [f32; 3]` | Inclusive per-axis upper endpoint of the dequantization frame. |
| 36 | 4 | `reserved_u32: u32` | Must be zero. |

The vertex array contains `vertex_count` entries of three little-endian `u16` coordinates (`6` bytes per vertex). The triangle array contains `triangle_count` entries of three little-endian indices (`6` bytes per triangle when bit 0 of `flags` is set, otherwise `12` bytes). The section length must match the 40-byte header plus both arrays for their declared counts. All triangle indices must be `< vertex_count`.

---

## 3. Quantized Coordinate Decode (NORMATIVE)

For each axis (`0 = x`, `1 = y`, `2 = z`), the stored bounds must both be finite and ordered (`min <= max`). Any non-finite endpoint or reversed interval (`min > max`) is rejected with `MeshSectionError::InvalidBounds { axis }`.

Let `q` be a stored unsigned 16-bit coordinate and `M = 65535`. Endpoint rules take precedence over the zero-span branch:
- `q == 0` **MUST** return the stored `min` value bit-for-bit (preserving signed-zero bits).
- `q == 65535` **MUST** return the stored `max` value bit-for-bit.
- Otherwise, if `min == max`, the decoder **MUST** return the stored `min`.
- Otherwise (`0 < q < 65535` and `min < max`), the decoder **MUST** evaluate:
  $$x = \text{f32}\!\left(\text{f64}(\min) + \frac{\text{f64}(q)}{65535.0} \times \bigl(\text{f64}(\max) - \text{f64}(\min)\bigr)\right)$$
  in IEEE 754 `f64`, rounding once to `f32`.

Evaluating the span in `f64` prevents `f32` overflow on wide finite frames and eliminates single-ULP endpoint overshoot. Decoded coordinates are guaranteed finite, monotonic in `q`, and contained within the inclusive declared `[min, max]` interval.

---

## 4. Validation Layers & Compatibility Notes

1. **Envelope Gate (`section.rs`):** Validates outer descriptor type, alignment, reserved bits, offsets/lengths, stride/count consistency, pairwise overlap, and per-section CRC-32C.
2. **Mesh Gate (`mesh_section.rs`):** Validates the 40-byte header, reserved zeros, flags, vertex/triangle limits, finite ordered bounds, exact byte length, and index bounds. A valid CRC-32C never overrides a malformed mesh header, and calling the mesh parser directly does not verify the enclosing container CRC-32C.
3. **Compatibility:** The `f64` endpoint-preserving decode preserves the wire layout of `MeshMiniHeader` and all existing encoded files without bumping the `.10d` container version. Interior coordinates may differ by at most 1 ULP from historical `f32`-span arithmetic, while `q = 0` and `q = 65535` are exact. The current encoder still computes quantization span in `f32`; wide-span encoder parity remains tracked maintenance.

---

## 5. Cross-Reference: `MSHL` v2 & `CohortDescriptor` (32 B)

For cohort-aware multi-part rendering and physics actuation (e.g., wind-coupled Euler-Bernoulli structural flexing across distinct diameter/material cohorts), `QuantizedMesh` and `ClusterDag` (`CDAG`, Sec `23`) are complemented by the frozen 32-byte `#[repr(C, align(16))]` **`CohortDescriptor`** GPU ABI (`instance_offset`, `instance_count`, `diameter_min_m`, `diameter_max_m`, `matter_id`, `flexural_rigidity_ei`, `structural_damping`, `flags`; see [`10d-container-standard.md`](10d-container-standard.md) §5.4 and [`hmc-container-format.md`](hmc-container-format.md) `WCTS-0020`). The `MSHL` v2 cohort-tagged meshlet serialization codec is **Proposed / Queued** under `WP-SOTA-14` and does not alter the `QuantizedMesh` wire layout defined here.

---

## 6. Source Authority & Conformance Reference

- Decoder & codec implementation: [`crates/qualia-core-db/src/container_10d/mesh_section.rs`](../../../crates/qualia-core-db/src/container_10d/mesh_section.rs)
- Public regression suite: [`crates/qualia-core-db/tests/mesh_section_bounds.rs`](../../../crates/qualia-core-db/tests/mesh_section_bounds.rs)
- Ecosystem conformance matrix: [`file-format-conformance.md`](file-format-conformance.md) (`WCTS-0011`)
