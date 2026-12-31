// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Canonical 48-byte [`NQuin`] ABI, 5-field XOR parity, `q_hash`, `q_turtle!`,
//! routing lane flags, and `quin_type` metadata overlay helpers shared across
//! QualiaDB workspace crates.

use zeroize::Zeroize;

pub mod paraconsistent;

/// Bits `[63:60]` of `metadata` hold the 4-bit Quin Type nibble.
/// Bits `[62:61]` double as the permissive routing lane on routed quins
/// (role-exclusive overlay documented in `qualia_core_db::frame_layout`).
pub const QUIN_TYPE_SHIFT: u32 = 60;
pub const QUIN_TYPE_MASK: u64 = 0xFu64 << QUIN_TYPE_SHIFT;

/// Read the 4-bit Quin Type tag from `metadata[63:60]`.
#[inline(always)]
pub const fn quin_type(metadata: u64) -> u8 {
    ((metadata >> QUIN_TYPE_SHIFT) & 0xF) as u8
}

/// Write `ty` (low 4 bits) into `metadata[63:60]`, leaving every other bit untouched.
#[inline(always)]
pub const fn with_quin_type(metadata: u64, ty: u8) -> u64 {
    (metadata & !QUIN_TYPE_MASK) | (((ty as u64) & 0xF) << QUIN_TYPE_SHIFT)
}

/// Target lanes configuration identifiers for Qualia data pipelines.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissiveRoutingLane {
    /// Passthrough Fast Path: Local sensor traces, timeline events, and internal files.
    PassthroughStandard = 0x00,
    /// Enforces Permissive Commons compensation milestone evaluation gates.
    EnforcePermissiveCommons = 0x01,
    /// Enforces absolute multi-signatory safeguards for sensitive personal links.
    EnforceBilateralMicroCommons = 0x02,
    /// Triggers GPU/NPU to run bounding hull math and linguistic semantic checking.
    SpatiotemporalAmbiguous = 0x03,
}

// Bitwise parameters checked for targeted DID tracks.
pub const MASK_AUTHENTICATED_NATURAL_PERSON: u16 = 0b0000_0001;
pub const MASK_BILATERAL_IDENTITY_LOCKED: u16 = 0b0000_0010;
pub const MASK_COMMERCIAL_BILLABLE_GATE: u16 = 0b0000_0100;
pub const MASK_WORK_OBLIGATION_SATISFIED: u16 = 0b0000_1000;

/// Evaluates the permissive runtime gate.
#[inline(always)]
pub fn evaluate_permissive_runtime_gate(
    entry_policy_mask: u16,
    requesting_agent_signature_flags: u16,
) -> bool {
    // Fulfilment / work-obligation recovery cannot bypass bilateral identity
    // lock or unauthenticated personhood (E17.6). Check this before the
    // zero-cost open on MASK_WORK_OBLIGATION_SATISFIED.
    if (entry_policy_mask & MASK_BILATERAL_IDENTITY_LOCKED) != 0
        && (requesting_agent_signature_flags & MASK_AUTHENTICATED_NATURAL_PERSON) == 0
    {
        return false;
    }

    // If permissive commons work metrics or cost recoupments are met, data opens at zero cost.
    if (entry_policy_mask & MASK_WORK_OBLIGATION_SATISFIED) != 0 {
        return true;
    }

    // Halt corporate analytics data mining if programmatic micro-payment ticks fail.
    if (requesting_agent_signature_flags & MASK_COMMERCIAL_BILLABLE_GATE) != 0
        && (entry_policy_mask & MASK_COMMERCIAL_BILLABLE_GATE) != 0
    {
        return false;
    }

    true
}

/// Bare-metal 48-byte continuous statement container for the Qualia engine.
/// Fully optimized for zero-copy memory operations on post-2020 architectures.
#[repr(C, align(16))]
#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Zeroize,
    bytemuck::Pod,
    bytemuck::Zeroable,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct NQuin {
    /// Subject identifier code reference index.
    pub subject: u64,
    /// Predicate relation code reference index.
    pub predicate: u64,
    /// Object value or entity code reference index.
    pub object: u64,
    /// Graph Context identifier code reference index.
    pub context: u64,
    /// The Fifth Vector: Metadata, Policy bitmasks, and geometric traits.
    pub metadata: u64,
    /// The Sixth Vector: ECC Parity and Checksum bits (making the Quin 48 bytes).
    pub parity: u64,
}

impl NQuin {
    const NESTED_BIT_MASK: u64 = 1 << 63;

    /// `true` when the subject is nested.
    #[inline(always)]
    pub fn is_subject_nested(&self) -> bool {
        (self.subject & Self::NESTED_BIT_MASK) != 0
    }

    /// Subject literal id.
    #[inline(always)]
    pub fn get_subject_literal_id(&self) -> u64 {
        self.subject & !Self::NESTED_BIT_MASK
    }

    // ── Metadata field bit-layout (v3, post §4.1 migration) ─────────────────
    //
    // [63:60]  Quin Type  — 4-bit nibble; bits [62:61] are the routing lane
    // [59:56]  Sensitivity tier — 4-bit ODRL layer (0=PUBLIC..4=FIDUCIARY)
    // [55:32]  Reserved — 24 bits for Phase 2 temporal/spatial flags
    // [31:0]   Lamport clock — 32-bit logical clock for CRDT ordering

    const LANE_MASK: u64 = 0b11 << 61;
    const SHIFT_LANE: u32 = 61;

    /// PermissiveRoutingLane.
    #[inline(always)]
    pub fn identify_routing_lane(&self) -> PermissiveRoutingLane {
        let metadata = self.metadata;
        let lane_bits = (metadata & Self::LANE_MASK) >> Self::SHIFT_LANE;
        match lane_bits {
            0x01 => PermissiveRoutingLane::EnforcePermissiveCommons,
            0x02 => PermissiveRoutingLane::EnforceBilateralMicroCommons,
            0x03 => PermissiveRoutingLane::SpatiotemporalAmbiguous,
            _ => PermissiveRoutingLane::PassthroughStandard,
        }
    }

    pub const SENSITIVITY_PUBLIC: u8 = 0x00;
    pub const SENSITIVITY_RESTRICTED: u8 = 0x01;
    pub const SENSITIVITY_CLASSIFIED: u8 = 0x02;

    /// Sensitivity byte.
    #[inline(always)]
    pub fn get_sensitivity_byte(&self) -> u8 {
        (self.context >> 56) as u8
    }

    /// Sets the sensitivity byte.
    #[inline(always)]
    pub fn set_sensitivity_byte(&mut self, sensitivity: u8) {
        self.context &= 0x00FF_FFFF_FFFF_FFFF;
        self.context |= (sensitivity as u64) << 56;
    }

    /// Quin type tag.
    #[inline(always)]
    pub fn get_quin_type(&self) -> u8 {
        quin_type(self.metadata)
    }

    /// Write the 4-bit Quin Type nibble into bits `[63:60]`, preserving all other bits.
    #[inline(always)]
    pub fn set_quin_type(&mut self, ty: u8) {
        self.metadata = with_quin_type(self.metadata, ty);
    }

    // ── Sensitivity tier (bits [59:56]) — ODRL layer ─────────────────────────

    pub const SENSITIVITY_TIER_PUBLIC: u8 = 0x00;
    pub const SENSITIVITY_TIER_PROFESSIONAL: u8 = 0x01;
    pub const SENSITIVITY_TIER_LEGAL: u8 = 0x02;
    pub const SENSITIVITY_TIER_MEDICAL: u8 = 0x03;
    pub const SENSITIVITY_TIER_FIDUCIARY: u8 = 0x04;

    /// Read the 4-bit ODRL sensitivity tier from bits `[59:56]`.
    #[inline(always)]
    pub fn get_sensitivity_tier(&self) -> u8 {
        ((self.metadata >> 56) & 0xF) as u8
    }

    /// Write the 4-bit ODRL sensitivity tier into bits `[59:56]`, preserving all other bits.
    #[inline(always)]
    pub fn set_sensitivity_tier(&mut self, tier: u8) {
        self.metadata = (self.metadata & !(0xFu64 << 56)) | ((tier as u64 & 0xF) << 56);
    }

    // ── Lamport clock (bits [31:0]) ──────────────────────────────────────────

    /// Extracts the 32-bit Lamport logical clock from bits `[31:0]`.
    #[inline(always)]
    pub fn extract_lamport_clock(&self) -> u32 {
        (self.metadata & 0xFFFF_FFFF) as u32
    }

    /// Sets the 32-bit Lamport logical clock in bits `[31:0]`, preserving all upper bits.
    #[inline(always)]
    pub fn set_lamport_clock(&mut self, clock: u32) {
        self.metadata = (self.metadata & !0xFFFF_FFFFu64) | (clock as u64);
    }

    /// Returns bits `[31:0]` of the metadata field.
    /// After the v3 migration this is the Lamport clock; call `extract_lamport_clock()`
    /// directly for clarity in new code.
    #[inline(always)]
    pub fn extract_clean_metadata_value(&self) -> u64 {
        self.metadata & 0xFFFF_FFFF
    }

    /// XOR parity over the five semantic fields. Store in `parity` at creation time;
    /// call `verify_ecc_parity()` to confirm integrity.
    #[inline(always)]
    pub const fn calculate_parity(
        subject: u64,
        predicate: u64,
        object: u64,
        context: u64,
        metadata: u64,
    ) -> u64 {
        subject ^ predicate ^ object ^ context ^ metadata
    }

    /// `true` when the ECC parity holds.
    #[inline(always)]
    pub fn verify_ecc_parity(&self) -> bool {
        self.parity
            == Self::calculate_parity(
                self.subject,
                self.predicate,
                self.object,
                self.context,
                self.metadata,
            )
    }

    /// Recalculate and store ECC parity after mutating any field.
    #[inline(always)]
    pub fn recalculate_parity(&mut self) {
        self.parity = Self::calculate_parity(
            self.subject,
            self.predicate,
            self.object,
            self.context,
            self.metadata,
        );
    }

    /// Builds a conduct-violation quin.
    #[inline(always)]
    pub fn new_conduct_violation(reason: &[u8]) -> Self {
        let mut quin = Self::default();
        quin.predicate = 0x42_0000_0000_0000; // q42:conductViolation
        let mut obj_bytes = [0u8; 8];
        let len = core::cmp::min(reason.len(), 8);
        obj_bytes[..len].copy_from_slice(&reason[..len]);
        quin.object = u64::from_le_bytes(obj_bytes);
        quin.parity = Self::calculate_parity(
            quin.subject,
            quin.predicate,
            quin.object,
            quin.context,
            quin.metadata,
        );
        quin
    }
}

pub const MODALITY_FLAG_LLM_TENSOR: u8 = 0b1001;
pub const MODALITY_FLAG_DENSE_PHYSICS: u8 = 0b1000;
/// CLIP / mmproj vision encoder tensors in a multimodal GGUF bundle.
pub const MODALITY_FLAG_VISION_TENSOR: u8 = 0b1010;

pub trait QuinPointerExt {
    /// Extracts the modality flag.
    fn extract_modality_flag(&self) -> u8;
    /// Extracts the byte offset.
    fn extract_byte_offset(&self) -> u64;
}

impl QuinPointerExt for NQuin {
    #[inline(always)]
    fn extract_modality_flag(&self) -> u8 {
        (self.object >> 60) as u8
    }

    #[inline(always)]
    fn extract_byte_offset(&self) -> u64 {
        self.object & 0x0FFF_FFFF_FFFF_FFFF
    }
}

/// Generates a deterministic, collision-resistant 60-bit token from a raw byte stream.
/// Uses FNV-1a truncated to 60 bits so the top 4 bits `[60..63]` remain free for
/// datatype/modality/tag overlays.
#[inline(always)]
pub const fn generate_60bit_token(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325; // FNV offset basis
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x100000001b3); // FNV prime
        i += 1;
    }
    // Truncate to 60 bits (the top 4 bits are reserved for datatype tags in the O vector)
    hash & 0x0FFF_FFFF_FFFF_FFFF
}

/// A zero-allocation compile-time hashing function for Q-Turtle macros.
/// Uses FNV-1a, then truncates to 60 bits so the result is a pure IDENTIFIER:
/// the top 4 bits `[60..63]` are reserved as the role-keyed type/modality/tag
/// overlay. Bit-for-bit identical to [`generate_60bit_token`].
pub const fn q_hash(s: &str) -> u64 {
    generate_60bit_token(s.as_bytes())
}

/// Advanced 2026 Q-Turtle Macro.
/// Translates terse semantic triples into physical 48-byte hardware Quins
/// strictly at compile time. Eliminates runtime string allocations entirely.
#[macro_export]
macro_rules! q_turtle {
    ($s:expr, $p:expr, $o:expr) => {
        $crate::NQuin {
            subject: $crate::q_hash($s),
            predicate: $crate::q_hash($p),
            object: $crate::q_hash($o),
            context: 0,
            metadata: 0b01 << 61, // Default to Permissive Commons routing
            parity: 0,
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nquin_abi_is_48_bytes_aligned_16() {
        assert_eq!(core::mem::size_of::<NQuin>(), 48);
        assert_eq!(core::mem::align_of::<NQuin>(), 16);
    }

    #[test]
    fn nquin_five_field_xor_parity_round_trips() {
        let mut q = NQuin {
            subject: q_hash("urn:qualia:s"),
            predicate: q_hash("urn:qualia:p"),
            object: q_hash("urn:qualia:o"),
            context: q_hash("urn:qualia:c"),
            metadata: 0x0123_4567_89AB_CDEF,
            parity: 0,
        };
        assert!(!q.verify_ecc_parity());
        q.recalculate_parity();
        assert_eq!(
            q.parity,
            q.subject ^ q.predicate ^ q.object ^ q.context ^ q.metadata
        );
        assert!(q.verify_ecc_parity());
        q.metadata ^= 1;
        assert!(!q.verify_ecc_parity());
    }

    #[test]
    fn permissive_gate_blocks_bypass_without_natural_person_auth() {
        let policy = MASK_BILATERAL_IDENTITY_LOCKED | MASK_WORK_OBLIGATION_SATISFIED;
        assert!(!evaluate_permissive_runtime_gate(policy, 0));
        assert!(evaluate_permissive_runtime_gate(
            policy,
            MASK_AUTHENTICATED_NATURAL_PERSON
        ));
    }

    #[test]
    fn q_hash_masks_to_60_bits() {
        assert_eq!(q_hash("https://qualiadb.org/test") >> 60, 0);
    }

    #[test]
    fn generate_60bit_token_matches_q_hash_and_masks() {
        let samples = ["", "North Spring", "https://qualiadb.org/test", "urn:qualia:s"];
        for s in samples {
            let tok = generate_60bit_token(s.as_bytes());
            assert_eq!(tok, q_hash(s));
            assert_eq!(tok & 0xF000_0000_0000_0000, 0);
        }
        // Known FNV-1a 64-bit offset basis masked to 60 bits for empty input
        assert_eq!(generate_60bit_token(b""), 0xcbf29ce484222325 & 0x0FFF_FFFF_FFFF_FFFF);
    }
}
