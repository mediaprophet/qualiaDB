//! Coordinate reference frame safety verifier (`WorldSpace`, `ViewSpace`, `TangentSpace`,
//! `GeocentricECEF`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//! Rejects untransformed cross-frame ops and conflicting duplicate declarations fail-closed.

use crate::{q_hash, NQuin};

use super::{predicates as P, unpack_int, MAX_TRACKED_NODES};

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoordFrame {
    WorldSpace = 1,
    ViewSpace = 2,
    TangentSpace = 3,
    GeocentricECEF = 4,
}

const IRI_WORLD_SPACE: u64 = q_hash("https://ns.civics.au/qualiadb/neuro-symbolic-shader-synthesis#WorldSpace");
const IRI_VIEW_SPACE: u64 = q_hash("https://ns.civics.au/qualiadb/neuro-symbolic-shader-synthesis#ViewSpace");
const IRI_TANGENT_SPACE: u64 = q_hash("https://ns.civics.au/qualiadb/neuro-symbolic-shader-synthesis#TangentSpace");
const IRI_GEOCENTRIC_ECEF: u64 = q_hash("https://ns.civics.au/qualiadb/neuro-symbolic-shader-synthesis#GeocentricECEF");

impl CoordFrame {
    #[inline]
    pub const fn decode_object(raw: u64) -> Result<Self, CoordFrameError> {
        if let Some(code) = unpack_int(raw) {
            return match code {
                1 => Ok(Self::WorldSpace),
                2 => Ok(Self::ViewSpace),
                3 => Ok(Self::TangentSpace),
                4 => Ok(Self::GeocentricECEF),
                _ => Err(CoordFrameError::UnknownFrame { raw }),
            };
        }
        match raw {
            IRI_WORLD_SPACE => Ok(Self::WorldSpace),
            IRI_VIEW_SPACE => Ok(Self::ViewSpace),
            IRI_TANGENT_SPACE => Ok(Self::TangentSpace),
            IRI_GEOCENTRIC_ECEF => Ok(Self::GeocentricECEF),
            _ => Err(CoordFrameError::UnknownFrame { raw }),
        }
    }

    #[inline]
    pub const fn encode_object(self) -> u64 {
        crate::foundation::frame_layout::INLINE_TAG_INTEGER | (self as u64)
    }

    #[inline] pub const fn check_add(self, rhs: Self) -> Result<Self, CoordFrameError> { check_same_frame(self, rhs, FrameOp::Add) }
    #[inline] pub const fn check_sub(self, rhs: Self) -> Result<Self, CoordFrameError> { check_same_frame(self, rhs, FrameOp::Sub) }
    #[inline] pub const fn check_dot(self, rhs: Self) -> Result<Self, CoordFrameError> { check_same_frame(self, rhs, FrameOp::Dot) }
    #[inline] pub const fn check_cross(self, rhs: Self) -> Result<Self, CoordFrameError> { check_same_frame(self, rhs, FrameOp::Cross) }
    #[inline] pub const fn check_transform(self, target: Self) -> Result<Self, CoordFrameError> { Ok(target) }
}

#[inline]
const fn check_same_frame(lhs: CoordFrame, rhs: CoordFrame, op: FrameOp) -> Result<CoordFrame, CoordFrameError> {
    if lhs as u8 == rhs as u8 { Ok(lhs) } else { Err(CoordFrameError::CrossFrameOperation { node_id: 0, op, lhs, rhs }) }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOp { Add = 1, Sub = 2, Dot = 3, Cross = 4, Transform = 5 }

impl FrameOp {
    #[inline]
    pub const fn from_object(raw: u64) -> Result<Self, CoordFrameError> {
        match unpack_int(raw) {
            Some(1) => Ok(Self::Add),
            Some(2) => Ok(Self::Sub),
            Some(3) => Ok(Self::Dot),
            Some(4) => Ok(Self::Cross),
            Some(5) => Ok(Self::Transform),
            _ => Err(CoordFrameError::UnknownFrameOp { raw }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordFrameError {
    UnknownFrame { raw: u64 },
    UnknownFrameOp { raw: u64 },
    ConflictingDeclaration { node_id: u64, predicate: u64 },
    CrossFrameOperation { node_id: u64, op: FrameOp, lhs: CoordFrame, rhs: CoordFrame },
    OutputFrameMismatch { node_id: u64, expected: CoordFrame, actual: CoordFrame },
    IncompleteFrameOp { node_id: u64 },
    NodeTableFull { capacity: usize },
}

#[derive(Clone, Copy, Default)]
struct NodeFrameEntry {
    subject: u64,
    active: bool,
    frame: Option<CoordFrame>,
    op: Option<FrameOp>,
    lhs: Option<CoordFrame>,
    rhs: Option<CoordFrame>,
    transform_to: Option<CoordFrame>,
}

fn find_or_insert(
    table: &mut [NodeFrameEntry; MAX_TRACKED_NODES],
    len: &mut usize,
    subject: u64,
) -> Result<usize, CoordFrameError> {
    if let Some(i) = (0..*len).find(|&i| table[i].subject == subject) {
        return Ok(i);
    }
    if *len >= MAX_TRACKED_NODES {
        return Err(CoordFrameError::NodeTableFull { capacity: MAX_TRACKED_NODES });
    }
    let idx = *len;
    table[idx] = NodeFrameEntry { subject, active: true, ..NodeFrameEntry::default() };
    *len += 1;
    Ok(idx)
}

#[inline]
fn set_once<T: Copy + PartialEq>(
    slot: &mut Option<T>,
    val: T,
    node_id: u64,
    predicate: u64,
) -> Result<(), CoordFrameError> {
    match *slot {
        Some(prev) if prev != val => Err(CoordFrameError::ConflictingDeclaration { node_id, predicate }),
        _ => {
            *slot = Some(val);
            Ok(())
        }
    }
}

/// Verify coordinate-frame coherence across all frame-annotated compute nodes in `quins`.
///
/// Rejects conflicting duplicate `COORD_FRAME`, `FRAME_OP`, `FRAME_LHS`, `FRAME_RHS`,
/// `FRAME_TRANSFORM_TO` declarations fail-closed.
pub fn verify_coord_frames(quins: &[NQuin]) -> Result<usize, CoordFrameError> {
    let mut table = [NodeFrameEntry::default(); MAX_TRACKED_NODES];
    let mut len = 0usize;

    for q in quins {
        match q.predicate {
            P::COORD_FRAME => {
                let f = CoordFrame::decode_object(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                set_once(&mut table[idx].frame, f, q.subject, q.predicate)?;
            }
            P::FRAME_OP => {
                let op = FrameOp::from_object(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                set_once(&mut table[idx].op, op, q.subject, q.predicate)?;
            }
            P::FRAME_LHS => {
                let f = CoordFrame::decode_object(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                set_once(&mut table[idx].lhs, f, q.subject, q.predicate)?;
            }
            P::FRAME_RHS => {
                let f = CoordFrame::decode_object(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                set_once(&mut table[idx].rhs, f, q.subject, q.predicate)?;
            }
            P::FRAME_TRANSFORM_TO => {
                let f = CoordFrame::decode_object(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                set_once(&mut table[idx].transform_to, f, q.subject, q.predicate)?;
            }
            _ => {}
        }
    }

    let mut checked = 0usize;
    for e in &table[..len] {
        if !e.active {
            continue;
        }
        match e.op {
            Some(FrameOp::Transform) => {
                let (Some(from), Some(to)) = (e.lhs, e.transform_to) else {
                    return Err(CoordFrameError::IncompleteFrameOp { node_id: e.subject });
                };
                let out = from.check_transform(to)?;
                if let Some(expected) = e.frame {
                    if expected != out {
                        return Err(CoordFrameError::OutputFrameMismatch { node_id: e.subject, expected, actual: out });
                    }
                }
                checked += 1;
            }
            Some(op) => {
                let (Some(lhs), Some(rhs)) = (e.lhs, e.rhs) else {
                    return Err(CoordFrameError::IncompleteFrameOp { node_id: e.subject });
                };
                if lhs as u8 != rhs as u8 {
                    return Err(CoordFrameError::CrossFrameOperation { node_id: e.subject, op, lhs, rhs });
                }
                if let Some(expected) = e.frame {
                    if expected != lhs {
                        return Err(CoordFrameError::OutputFrameMismatch { node_id: e.subject, expected, actual: lhs });
                    }
                }
                checked += 1;
            }
            None => {
                if e.lhs.is_some() || e.rhs.is_some() || e.transform_to.is_some() {
                    return Err(CoordFrameError::IncompleteFrameOp { node_id: e.subject });
                }
                if e.frame.is_some() {
                    checked += 1;
                }
            }
        }
    }
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wgsl_forge::ontological_verify::{make_ns3_quin as mq, pack_int};

    #[test]
    fn rejects_cross_frame_ops_and_conflicting_duplicate_frame_lhs() {
        assert_eq!(CoordFrame::WorldSpace.check_add(CoordFrame::WorldSpace), Ok(CoordFrame::WorldSpace));
        assert!(matches!(
            CoordFrame::WorldSpace.check_add(CoordFrame::ViewSpace),
            Err(CoordFrameError::CrossFrameOperation { op: FrameOp::Add, lhs: CoordFrame::WorldSpace, rhs: CoordFrame::ViewSpace, .. })
        ));
        assert!(CoordFrame::TangentSpace.check_dot(CoordFrame::GeocentricECEF).is_err());
        assert!(CoordFrame::ViewSpace.check_cross(CoordFrame::WorldSpace).is_err());
        assert_eq!(CoordFrame::ViewSpace.check_transform(CoordFrame::WorldSpace), Ok(CoordFrame::WorldSpace));
        assert!(CoordFrame::decode_object(0).is_err());
        assert_eq!(CoordFrame::decode_object(IRI_GEOCENTRIC_ECEF), Ok(CoordFrame::GeocentricECEF));

        let conflict = [
            mq(1, P::FRAME_OP, pack_int(FrameOp::Add as u64), 1, 0),
            mq(1, P::FRAME_LHS, CoordFrame::WorldSpace.encode_object(), 1, 0),
            mq(1, P::FRAME_LHS, CoordFrame::ViewSpace.encode_object(), 1, 0),
            mq(1, P::FRAME_RHS, CoordFrame::ViewSpace.encode_object(), 1, 0),
        ];
        assert!(matches!(
            verify_coord_frames(&conflict),
            Err(CoordFrameError::ConflictingDeclaration { node_id: 1, predicate: P::FRAME_LHS })
        ));
    }
}
