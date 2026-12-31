//! Dublin Core (`dcterms:*`) & W3C PROV (`prov:*`) lineage verification gate.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//! Enforces non-empty origin, license, source, attribution, timestamp, and `.p64` model-checkpoint
//! digests across every capsule/parent/child and `.p64` surrogate (typed or untyped) zero-heap.

use crate::NQuin;

use super::{predicates as P, unpack_int, MAX_HMC_CAPSULES};

pub const BIT_DCTERMS_CREATOR: u8 = 1 << 0;
pub const BIT_DCTERMS_LICENSE: u8 = 1 << 1;
pub const BIT_DCTERMS_SOURCE: u8 = 1 << 2;
pub const BIT_PROV_GENERATED_BY: u8 = 1 << 3;
pub const BIT_PROV_ATTRIBUTED_TO: u8 = 1 << 4;
pub const BIT_PROV_DERIVED_FROM: u8 = 1 << 5;
pub const BIT_PROV_GENERATED_AT: u8 = 1 << 6;
pub const BIT_CHECKPOINT_DIGEST: u8 = 1 << 7;

pub const REQUIRED_BASE_MASK: u8 = BIT_DCTERMS_CREATOR
    | BIT_DCTERMS_LICENSE
    | BIT_DCTERMS_SOURCE
    | BIT_PROV_GENERATED_BY
    | BIT_PROV_ATTRIBUTED_TO
    | BIT_PROV_DERIVED_FROM
    | BIT_PROV_GENERATED_AT;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProvDcSummary {
    pub verified_subjects: usize,
    pub earliest_timestamp: u64,
    pub latest_timestamp: u64,
    pub checkpoint_digests_verified: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvDcError {
    DualTypedWireframeStub { subject: u64 },
    MissingRequiredPredicate { subject: u64, missing_mask: u8 },
    MissingModelCheckpoint { subject: u64 },
    EmptyPredicateValue { subject: u64, predicate: u64 },
    InvalidTimestamp { subject: u64, raw: u64 },
    NoProvenanceSubjects,
    SubjectTableFull { capacity: usize },
}

#[derive(Clone, Copy, Default)]
struct ProvEntry {
    subject: u64,
    is_capsule: bool,
    is_capsule_ref: bool,
    is_p64_surrogate: bool,
    is_wireframe_stub: bool,
    has_non_stub_assertion: bool,
    seen_mask: u8,
    timestamp: u64,
}

fn find_or_insert(
    table: &mut [ProvEntry; MAX_HMC_CAPSULES],
    len: &mut usize,
    subject: u64,
) -> Result<usize, ProvDcError> {
    if let Some(i) = (0..*len).find(|&i| table[i].subject == subject) {
        return Ok(i);
    }
    if *len >= MAX_HMC_CAPSULES {
        return Err(ProvDcError::SubjectTableFull { capacity: MAX_HMC_CAPSULES });
    }
    let idx = *len;
    table[idx] = ProvEntry { subject, ..ProvEntry::default() };
    *len += 1;
    Ok(idx)
}

#[inline]
fn record_bit(
    table: &mut [ProvEntry; MAX_HMC_CAPSULES],
    len: &mut usize,
    q: &NQuin,
    bit: u8,
) -> Result<(), ProvDcError> {
    if q.object == 0 {
        return Err(ProvDcError::EmptyPredicateValue { subject: q.subject, predicate: q.predicate });
    }
    let idx = find_or_insert(table, len, q.subject)?;
    table[idx].seen_mask |= bit;
    Ok(())
}

/// Verify required `dcterms:*`, `prov:*`, and `.p64` model-checkpoint metadata zero-heap.
pub fn verify_prov_dc_gate(
    quins: &[NQuin],
    require_checkpoint_global: bool,
) -> Result<ProvDcSummary, ProvDcError> {
    // Pass 1: collect all WireframeStub subjects so pass 2 rejects dual-typing order-independently.
    let mut stubs = [0u64; MAX_HMC_CAPSULES];
    let mut stub_len = 0usize;
    for q in quins {
        if q.predicate == P::RDF_TYPE && q.object == P::CLASS_WIREFRAME_STUB {
            if !(0..stub_len).any(|i| stubs[i] == q.subject) {
                if stub_len >= MAX_HMC_CAPSULES {
                    return Err(ProvDcError::SubjectTableFull { capacity: MAX_HMC_CAPSULES });
                }
                stubs[stub_len] = q.subject;
                stub_len += 1;
            }
        }
    }

    let mut table = [ProvEntry::default(); MAX_HMC_CAPSULES];
    let mut len = 0usize;
    let mut any_capsule_or_ref = false;
    let mut any_p64 = false;

    for q in quins {
        let p = q.predicate;
        if (0..stub_len).any(|i| stubs[i] == q.subject) {
            if !(p == P::RDF_TYPE && q.object == P::CLASS_WIREFRAME_STUB) {
                return Err(ProvDcError::DualTypedWireframeStub { subject: q.subject });
            }
            let i = find_or_insert(&mut table, &mut len, q.subject)?;
            table[i].is_wireframe_stub = true;
            continue;
        }
        match p {
            P::RDF_TYPE => match q.object {
                P::CLASS_HMC_CAPSULE => {
                    let i = find_or_insert(&mut table, &mut len, q.subject)?;
                    table[i].is_capsule = true;
                    table[i].has_non_stub_assertion = true;
                    any_capsule_or_ref = true;
                }
                P::CLASS_P64_SURROGATE => {
                    let i = find_or_insert(&mut table, &mut len, q.subject)?;
                    table[i].is_p64_surrogate = true;
                    table[i].has_non_stub_assertion = true;
                    any_p64 = true;
                }
                _ => {}
            },
            P::CONTAINS_CAPSULE => {
                let pi = find_or_insert(&mut table, &mut len, q.subject)?;
                table[pi].is_capsule_ref = true;
                table[pi].has_non_stub_assertion = true;
                any_capsule_or_ref = true;
                if q.object != 0 {
                    let ci = find_or_insert(&mut table, &mut len, q.object)?;
                    table[ci].is_capsule_ref = true;
                }
            }
            P::HAS_MEMBRANE_PORT | P::INJECTS_CHANNEL | P::REQUESTS_SCENE_DEPTH
            | P::REQUESTS_BUFFER | P::HAS_UNBOUNDED_LOOP | P::LOOP_BOUND
            | P::MAX_RAYMARCH_STEPS | P::INSTRUCTION_COUNT | P::OVERRIDES_COLORIMETRIC => {
                let i = find_or_insert(&mut table, &mut len, q.subject)?;
                table[i].is_capsule_ref = true;
                table[i].has_non_stub_assertion = true;
                any_capsule_or_ref = true;
            }
            P::P64_SURROGATE_KIND | P::P64_WEIGHT_BYTES | P::P64_INSTRUCTION_UNITS | P::P64_LOW_RANK_R => {
                let i = find_or_insert(&mut table, &mut len, q.subject)?;
                table[i].is_p64_surrogate = true;
                table[i].has_non_stub_assertion = true;
                any_p64 = true;
            }
            P::DCTERMS_CREATOR => record_bit(&mut table, &mut len, q, BIT_DCTERMS_CREATOR)?,
            P::DCTERMS_LICENSE => record_bit(&mut table, &mut len, q, BIT_DCTERMS_LICENSE)?,
            P::DCTERMS_SOURCE => record_bit(&mut table, &mut len, q, BIT_DCTERMS_SOURCE)?,
            P::PROV_WAS_GENERATED_BY => record_bit(&mut table, &mut len, q, BIT_PROV_GENERATED_BY)?,
            P::PROV_WAS_ATTRIBUTED_TO => record_bit(&mut table, &mut len, q, BIT_PROV_ATTRIBUTED_TO)?,
            P::PROV_WAS_DERIVED_FROM => record_bit(&mut table, &mut len, q, BIT_PROV_DERIVED_FROM)?,
            P::PROV_GENERATED_AT_TIME => {
                let ts = unpack_int(q.object).ok_or(ProvDcError::InvalidTimestamp { subject: q.subject, raw: q.object })?;
                if ts == 0 {
                    return Err(ProvDcError::InvalidTimestamp { subject: q.subject, raw: q.object });
                }
                let i = find_or_insert(&mut table, &mut len, q.subject)?;
                table[i].seen_mask |= BIT_PROV_GENERATED_AT;
                if table[i].timestamp == 0 || ts > table[i].timestamp {
                    table[i].timestamp = ts;
                }
            }
            P::MODEL_CHECKPOINT_DIGEST => {
                if q.object == 0 {
                    return Err(ProvDcError::EmptyPredicateValue { subject: q.subject, predicate: p });
                }
                let i = find_or_insert(&mut table, &mut len, q.subject)?;
                table[i].has_non_stub_assertion = true;
                table[i].seen_mask |= BIT_CHECKPOINT_DIGEST;
            }
            _ => {}
        }
    }

    if len == 0 {
        return Err(ProvDcError::NoProvenanceSubjects);
    }

    let mut summary = ProvDcSummary {
        verified_subjects: 0,
        earliest_timestamp: u64::MAX,
        latest_timestamp: 0,
        checkpoint_digests_verified: 0,
    };

    for (i, &e) in table[..len].iter().enumerate() {
        if e.is_wireframe_stub && e.has_non_stub_assertion {
            return Err(ProvDcError::DualTypedWireframeStub { subject: e.subject });
        }
        if e.is_wireframe_stub {
            continue;
        }
        let check_base = if any_capsule_or_ref {
            e.is_capsule || e.is_capsule_ref
        } else {
            i == 0
        };
        if check_base {
            let missing = REQUIRED_BASE_MASK & !e.seen_mask;
            if missing != 0 {
                return Err(ProvDcError::MissingRequiredPredicate { subject: e.subject, missing_mask: missing });
            }
            summary.earliest_timestamp = summary.earliest_timestamp.min(e.timestamp);
            summary.latest_timestamp = summary.latest_timestamp.max(e.timestamp);
            summary.verified_subjects += 1;
        }
        if e.is_p64_surrogate || (check_base && require_checkpoint_global) {
            if (e.seen_mask & BIT_CHECKPOINT_DIGEST) == 0 {
                return Err(ProvDcError::MissingModelCheckpoint { subject: e.subject });
            }
            summary.checkpoint_digests_verified += 1;
        } else if (e.seen_mask & BIT_CHECKPOINT_DIGEST) != 0 {
            summary.checkpoint_digests_verified += 1;
        }
    }

    if any_p64 && summary.checkpoint_digests_verified == 0 {
        return Err(ProvDcError::MissingModelCheckpoint { subject: 0 });
    }
    if summary.verified_subjects == 0 {
        return Err(ProvDcError::NoProvenanceSubjects);
    }
    if summary.earliest_timestamp == u64::MAX {
        summary.earliest_timestamp = 0;
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wgsl_forge::ontological_verify::{make_ns3_quin as mq, pack_int};

    fn full_prov(s: u64, ctx: u64) -> [NQuin; 8] {
        [
            mq(s, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, ctx, 0),
            mq(s, P::DCTERMS_CREATOR, 0x101, ctx, 0),
            mq(s, P::DCTERMS_LICENSE, 0x102, ctx, 0),
            mq(s, P::DCTERMS_SOURCE, 0x103, ctx, 0),
            mq(s, P::PROV_WAS_GENERATED_BY, 0x104, ctx, 0),
            mq(s, P::PROV_WAS_ATTRIBUTED_TO, 0x105, ctx, 0),
            mq(s, P::PROV_WAS_DERIVED_FROM, 0x106, ctx, 0),
            mq(s, P::PROV_GENERATED_AT_TIME, pack_int(1_735_600_000), ctx, 0),
        ]
    }

    #[test]
    fn enforces_dual_stub_untyped_p64_and_all_capsule_roots() {
        let ok = full_prov(1, 9);
        assert_eq!(verify_prov_dc_gate(&ok, false).unwrap().verified_subjects, 1);

        let dual = [
            mq(1, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 9, 0),
            mq(1, P::RDF_TYPE, P::CLASS_WIREFRAME_STUB, 9, 0),
        ];
        assert!(matches!(verify_prov_dc_gate(&dual, false), Err(ProvDcError::DualTypedWireframeStub { subject: 1 })));

        for cls in [
            P::CLASS_EMF_BINDING, P::CLASS_MEMBRANE_PORT, P::CLASS_M64_BINDING,
            P::CLASS_QAC_BINDING, P::CLASS_HOLO_10D_BINDING,
        ] {
            let before = [mq(5, P::RDF_TYPE, cls, 9, 0), mq(5, P::RDF_TYPE, P::CLASS_WIREFRAME_STUB, 9, 0)];
            assert!(matches!(verify_prov_dc_gate(&before, false), Err(ProvDcError::DualTypedWireframeStub { subject: 5 })));
            let after = [mq(5, P::RDF_TYPE, P::CLASS_WIREFRAME_STUB, 9, 0), mq(5, P::RDF_TYPE, cls, 9, 0)];
            assert!(matches!(verify_prov_dc_gate(&after, false), Err(ProvDcError::DualTypedWireframeStub { subject: 5 })));
        }

        let mut untyped_p64 = ok.to_vec();
        untyped_p64.push(mq(77, P::P64_WEIGHT_BYTES, pack_int(4096), 9, 0));
        assert!(matches!(verify_prov_dc_gate(&untyped_p64, false), Err(ProvDcError::MissingModelCheckpoint { subject: 77 })));

        let mut missing_parent_prov = ok.to_vec();
        missing_parent_prov.push(mq(2, P::CONTAINS_CAPSULE, 1, 9, 0));
        assert!(matches!(verify_prov_dc_gate(&missing_parent_prov, false), Err(ProvDcError::MissingRequiredPredicate { subject: 2, .. })));
    }
}
