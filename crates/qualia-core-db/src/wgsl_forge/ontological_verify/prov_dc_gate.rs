//! Dublin Core (`dcterms:*`) & W3C PROV (`prov:*`) lineage verification gate.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//! Enforces non-empty origin, license, source, attribution, timestamp, and `.p64` model-checkpoint
//! digests across composite `.hmc` graphs without heap allocation.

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

/// Summary emitted by Stage 3 Dublin Core / W3C PROV verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProvDcSummary {
    pub verified_subjects: usize,
    pub earliest_timestamp: u64,
    pub latest_timestamp: u64,
    pub checkpoint_digests_verified: usize,
}

/// Fail-closed provenance verification errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvDcError {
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
    is_p64_surrogate: bool,
    is_wireframe_stub: bool,
    seen_mask: u8,
    timestamp: u64,
}

fn find_or_insert(
    table: &mut [ProvEntry; MAX_HMC_CAPSULES],
    len: &mut usize,
    subject: u64,
) -> Result<usize, ProvDcError> {
    let mut i = 0;
    while i < *len {
        if table[i].subject == subject {
            return Ok(i);
        }
        i += 1;
    }
    if *len >= MAX_HMC_CAPSULES {
        return Err(ProvDcError::SubjectTableFull {
            capacity: MAX_HMC_CAPSULES,
        });
    }
    let idx = *len;
    table[idx] = ProvEntry {
        subject,
        ..ProvEntry::default()
    };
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
        return Err(ProvDcError::EmptyPredicateValue {
            subject: q.subject,
            predicate: q.predicate,
        });
    }
    let idx = find_or_insert(table, len, q.subject)?;
    table[idx].seen_mask |= bit;
    Ok(())
}

/// Verify required `dcterms:*`, `prov:*`, and optional/`.p64`-mandated model checkpoint metadata.
///
/// Zero-heap: uses fixed-size stack storage capped at [`MAX_HMC_CAPSULES`].
pub fn verify_prov_dc_gate(
    quins: &[NQuin],
    require_checkpoint_global: bool,
) -> Result<ProvDcSummary, ProvDcError> {
    let mut table = [ProvEntry::default(); MAX_HMC_CAPSULES];
    let mut len = 0usize;
    let mut any_capsule = false;
    let mut any_p64 = false;

    for q in quins {
        match q.predicate {
            P::RDF_TYPE => match q.object {
                P::CLASS_HMC_CAPSULE => {
                    let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                    table[idx].is_capsule = true;
                    any_capsule = true;
                }
                P::CLASS_WIREFRAME_STUB => {
                    let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                    table[idx].is_wireframe_stub = true;
                }
                P::CLASS_P64_SURROGATE => {
                    let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                    table[idx].is_p64_surrogate = true;
                    any_p64 = true;
                }
                _ => {}
            },
            P::DCTERMS_CREATOR => record_bit(&mut table, &mut len, q, BIT_DCTERMS_CREATOR)?,
            P::DCTERMS_LICENSE => record_bit(&mut table, &mut len, q, BIT_DCTERMS_LICENSE)?,
            P::DCTERMS_SOURCE => record_bit(&mut table, &mut len, q, BIT_DCTERMS_SOURCE)?,
            P::PROV_WAS_GENERATED_BY => record_bit(&mut table, &mut len, q, BIT_PROV_GENERATED_BY)?,
            P::PROV_WAS_ATTRIBUTED_TO => record_bit(&mut table, &mut len, q, BIT_PROV_ATTRIBUTED_TO)?,
            P::PROV_WAS_DERIVED_FROM => record_bit(&mut table, &mut len, q, BIT_PROV_DERIVED_FROM)?,
            P::PROV_GENERATED_AT_TIME => {
                let ts = unpack_int(q.object).ok_or(ProvDcError::InvalidTimestamp {
                    subject: q.subject,
                    raw: q.object,
                })?;
                if ts == 0 {
                    return Err(ProvDcError::InvalidTimestamp {
                        subject: q.subject,
                        raw: q.object,
                    });
                }
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                table[idx].seen_mask |= BIT_PROV_GENERATED_AT;
                if table[idx].timestamp == 0 || ts > table[idx].timestamp {
                    table[idx].timestamp = ts;
                }
            }
            P::MODEL_CHECKPOINT_DIGEST => {
                if q.object == 0 {
                    return Err(ProvDcError::EmptyPredicateValue {
                        subject: q.subject,
                        predicate: q.predicate,
                    });
                }
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                table[idx].seen_mask |= BIT_CHECKPOINT_DIGEST;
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

    let mut i = 0;
    while i < len {
        let e = table[i];
        if e.is_wireframe_stub {
            i += 1;
            continue;
        }
        let check_base = if any_capsule { e.is_capsule } else { i == 0 };
        if check_base {
            let missing = REQUIRED_BASE_MASK & !e.seen_mask;
            if missing != 0 {
                return Err(ProvDcError::MissingRequiredPredicate {
                    subject: e.subject,
                    missing_mask: missing,
                });
            }
            if e.timestamp < summary.earliest_timestamp {
                summary.earliest_timestamp = e.timestamp;
            }
            if e.timestamp > summary.latest_timestamp {
                summary.latest_timestamp = e.timestamp;
            }
            summary.verified_subjects += 1;
        }
        let needs_ckpt = e.is_p64_surrogate || (check_base && require_checkpoint_global);
        if needs_ckpt {
            if (e.seen_mask & BIT_CHECKPOINT_DIGEST) == 0 {
                return Err(ProvDcError::MissingModelCheckpoint { subject: e.subject });
            }
            summary.checkpoint_digests_verified += 1;
        } else if (e.seen_mask & BIT_CHECKPOINT_DIGEST) != 0 {
            summary.checkpoint_digests_verified += 1;
        }
        i += 1;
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
    use crate::wgsl_forge::ontological_verify::{make_ns3_quin, pack_int};

    fn full_prov_quins(subject: u64, ctx: u64) -> [NQuin; 8] {
        [
            make_ns3_quin(subject, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, ctx, 0),
            make_ns3_quin(subject, P::DCTERMS_CREATOR, 0x101, ctx, 0),
            make_ns3_quin(subject, P::DCTERMS_LICENSE, 0x102, ctx, 0),
            make_ns3_quin(subject, P::DCTERMS_SOURCE, 0x103, ctx, 0),
            make_ns3_quin(subject, P::PROV_WAS_GENERATED_BY, 0x104, ctx, 0),
            make_ns3_quin(subject, P::PROV_WAS_ATTRIBUTED_TO, 0x105, ctx, 0),
            make_ns3_quin(subject, P::PROV_WAS_DERIVED_FROM, 0x106, ctx, 0),
            make_ns3_quin(subject, P::PROV_GENERATED_AT_TIME, pack_int(1_735_600_000), ctx, 0),
        ]
    }

    #[test]
    fn passes_complete_prov_and_rejects_missing_or_zero_fields() {
        let ok = full_prov_quins(1, 9);
        let summary = verify_prov_dc_gate(&ok, false).expect("valid prov");
        assert_eq!(summary.verified_subjects, 1);
        assert_eq!(summary.earliest_timestamp, 1_735_600_000);

        let missing_license = &ok[..2];
        assert!(matches!(
            verify_prov_dc_gate(missing_license, false),
            Err(ProvDcError::MissingRequiredPredicate { .. })
        ));
        assert!(matches!(
            verify_prov_dc_gate(&ok, true),
            Err(ProvDcError::MissingModelCheckpoint { subject: 1 })
        ));
    }
}
