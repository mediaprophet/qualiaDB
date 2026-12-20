# `.10d` Structural Opaque Preservation Companion

- **Spec ID:** `WCTS-0014d`
- **Version:** `2.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Companion`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** `OpaquePreservationBudget`, `OpaqueContainerView`, `OpaquePreservationError`, `inspect_opaque_container`, `copy_opaque_container_into`, and `replace_known_section_bytes_preserving_layout` in `crates/qualia-core-db/src/container_10d/section/opaque_preservation.rs` (re-exported from `container_10d::section`).
  - **Proposed:** Required/optional extension negotiation and dependency graphs for unknown sections; lossless unknown-section retention inside higher-level mutators such as `attach_material_section`.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`)
- **Parent Specification:** [`10d-container-standard.md`](10d-container-standard.md) (`WCTS-0014`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Scope & Non-Admission Guarantee

This additive Core SDK contract inspects and copies `.10d` v1/v2 container bytes structurally without altering the `.10d` v1/v2 wire layout or relaxing the strict `parse_section_table` default used by rendering and typed codecs.

- Structural retention **never** admits unknown section tags, unknown header flags, or nonzero descriptor `reserved16` metadata to rendering, execution, governance, or semantic authoring.
- Unsupported outer header versions (`!= 1 && != 2`), nonzero header `pad0`, and unknown alignment tiers fail closed.
- Source buffers are strictly immutable; disjoint safe Rust borrows prevent source/output aliasing.

---

## 2. Structural Inspection (`inspect_opaque_container`)

`OpaquePreservationBudget { max_bytes, max_sections }` bounds every call explicitly; the outer header's `MAX_SECTION_COUNT` (`1024`) remains an independent ceiling.

`inspect_opaque_container(bytes, budget)` returns an immutable borrowed `OpaqueContainerView` only after validating:
1. Canonical outer header grammar, version, and caller budgets.
2. Whole-container CRC-32C (offset `52`, bytes `[52, 56)` treated as zero).
3. Complete raw section-table traversal:
   - Every nonzero raw section tag is unique (`0` rejected).
   - Known alignment tier (`0..=3`), aligned start offsets, and aligned zero-copy table storage (unaligned backing returns a typed error).
   - Checked `u64` `stride × count == length`, in-bounds table and section ranges, pairwise non-overlap, metadata non-intersection, interior zero padding, and per-section CRC-32C.

Unknown tags and nonzero descriptor `reserved16` metadata are retained without assigning semantics. Existing interior-zero padding and uninterpreted-tail rules are preserved.

---

## 3. Exact Copy (`copy_opaque_container_into`)

`copy_opaque_container_into(source, budget, output)` validates `source` via `inspect_opaque_container`, checks output capacity before any write, and copies every byte identically — preserving known and unknown section parcels, descriptors, outer version, flags, metadata, table offset/order, and tail bytes. Trailing output bytes beyond `source.len()` are untouched.

---

## 4. Layout-Preserving Known-Section Replacement (`replace_known_section_bytes_preserving_layout`)

`replace_known_section_bytes_preserving_layout` is a bounded structural byte operation, not semantic authoring admission. The caller's typed codec owner remains responsible for section validity and cross-section consistency.

- **Allowed Mutation:** Replaces one implemented `SectionType` parcel at its exact existing offset and exact existing byte length. Section addition, relocation, version upgrade, and flags rewrites are unsupported.
- **Byte-Identical No-Ops:** May copy any structurally valid container (including containers with retained unknown sections).
- **Fail-Closed Safety Gate on Changed Bytes:** Any non-identical replacement **MUST** refuse if the container contains:
  - any unknown header flag,
  - any nonzero descriptor reserved metadata,
  - any unimplemented or unknown section tag, or
  - any nonzero uninterpreted tail byte (zero tail padding may remain).
- **Rationale:** Because required/optional extension and dependency negotiation for unknown sections is not yet specified, mutating a known section could silently invalidate an unknown dependent section even when offsets stay fixed; CRC recalculation alone cannot establish safety.
- **Transactional Atomicity:** All validation, policy, budget, and capacity checks complete before the first output write. On success, only target parcel bytes, the target descriptor's CRC-32C, and the whole-container CRC-32C change.

---

## 5. Complexity, Portability & Maintenance Notes

- Pairwise overlap and duplicate-tag verification is $O(S^2)$ in the admitted section count ($S \le \min(\text{budget.max\_sections}, 1024)$); CRC traversals are linear in admitted byte length.
- Existing headers and descriptors follow little-endian wire layout; big-endian hosts are not qualified.
- Higher-level mutators such as `attach_material_section` retain their strict decode/re-encode behavior and do not currently preserve unknown sections.
- Source implementation: [`crates/qualia-core-db/src/container_10d/section/opaque_preservation.rs`](../../../crates/qualia-core-db/src/container_10d/section/opaque_preservation.rs) (re-exported via [`section.rs`](../../../crates/qualia-core-db/src/container_10d/section.rs)); support fixtures in `tests/opaque_preservation_support/mod.rs`.
