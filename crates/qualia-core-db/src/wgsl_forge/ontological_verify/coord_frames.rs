//! Coordinate reference frame safety verifier (`WorldSpace`, `ViewSpace`, `TangentSpace`,
//! `GeocentricECEF`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//! Rejects untransformed cross-frame add/sub/dot/cross fail-closed prior to IR allocation.

use crate::{q_hash, NQuin};

use super::{predicates as P, unpack_int, MAX_TRACKED_NODES};

/// Canonical coordinate reference frames enforced by the `.q42` verifier.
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
    /// Decode from either an `INLINE_TAG_INTEGER` code (`1..=4`) or a canonical `ns3:` frame IRI hash.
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

    /// Encode as an `INLINE_TAG_INTEGER` object value.
    #[inline]
    pub const fn encode_object(self) -> u64 {
        crate::foundation::frame_layout::INLINE_TAG_INTEGER | (self as u64)
    }

    /// Validate vector addition within matching coordinate frames.
    #[inline]
    pub const fn check_add(self, rhs: Self) -> Result<Self, CoordFrameError> {
        check_same_frame(self, rhs, FrameOp::Add)
    }

    /// Validate vector subtraction within matching coordinate frames.
    #[inline]
    pub const fn check_sub(self, rhs: Self) -> Result<Self, CoordFrameError> {
        check_same_frame(self, rhs, FrameOp::Sub)
    }

    /// Validate dot product within matching coordinate frames.
    #[inline]
    pub const fn check_dot(self, rhs: Self) -> Result<Self, CoordFrameError> {
        check_same_frame(self, rhs, FrameOp::Dot)
    }

    /// Validate cross product within matching coordinate frames.
    #[inline]
    pub const fn check_cross(self, rhs: Self) -> Result<Self, CoordFrameError> {
        check_same_frame(self, rhs, FrameOp::Cross)
    }

    /// Explicit transform node converting `self` into `target` frame.
    #[inline]
    pub const fn check_transform(self, target: Self) -> Result<Self, CoordFrameError> {
        Ok(target)
    }
}

#[inline]
const fn check_same_frame(
    lhs: CoordFrame,
    rhs: CoordFrame,
    op: FrameOp,
) -> Result<CoordFrame, CoordFrameError> {
    if lhs as u8 == rhs as u8 {
        Ok(lhs)
    } else {
        Err(CoordFrameError::CrossFrameOperation {
            node_id: 0,
            op,
            lhs,
            rhs,
        })
    }
}

/// Frame-sensitive vector operation codes.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOp {
    Add = 1,
    Sub = 2,
    Dot = 3,
    Cross = 4,
    Transform = 5,
}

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

/// Zero-heap coordinate-frame validation errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordFrameError {
    UnknownFrame { raw: u64 },
    UnknownFrameOp { raw: u64 },
    CrossFrameOperation {
        node_id: u64,
        op: FrameOp,
        lhs: CoordFrame,
        rhs: CoordFrame,
    },
    OutputFrameMismatch {
        node_id: u64,
        expected: CoordFrame,
        actual: CoordFrame,
    },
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
    let mut i = 0;
    while i < *len {
        if table[i].subject == subject {
            return Ok(i);
        }
        i += 1;
    }
    if *len >= MAX_TRACKED_NODES {
        return Err(CoordFrameError::NodeTableFull {
            capacity: MAX_TRACKED_NODES,
        });
    }
    let idx = *len;
    table[idx] = NodeFrameEntry {
        subject,
        active: true,
        ..NodeFrameEntry::default()
    };
    *len += 1;
    Ok(idx)
}

/// Verify coordinate-frame coherence across all frame-annotated compute nodes in `quins`.
///
/// Zero-heap: uses fixed-size stack storage capped at [`MAX_TRACKED_NODES`].
pub fn verify_coord_frames(quins: &[NQuin]) -> Result<usize, CoordFrameError> {
    let mut table = [NodeFrameEntry::default(); MAX_TRACKED_NODES];
    let mut len = 0usize;

    for q in quins {
        match q.predicate {
            P::COORD_FRAME => {
                let f = CoordFrame::decode_object(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                table[idx].frame = Some(f);
            }
            P::FRAME_OP => {
                let op = FrameOp::from_object(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                table[idx].op = Some(op);
            }
            P::FRAME_LHS => {
                let f = CoordFrame::decode_object(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                table[idx].lhs = Some(f);
            }
            P::FRAME_RHS => {
                let f = CoordFrame::decode_object(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                table[idx].rhs = Some(f);
            }
            P::FRAME_TRANSFORM_TO => {
                let f = CoordFrame::decode_object(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                table[idx].transform_to = Some(f);
            }
            _ => {}
        }
    }

    let mut checked = 0usize;
    let mut i = 0;
    while i < len {
        let e = table[i];
        if e.active {
            match e.op {
                Some(FrameOp::Transform) => {
                    let (Some(from), Some(to)) = (e.lhs, e.transform_to) else {
                        return Err(CoordFrameError::IncompleteFrameOp { node_id: e.subject });
                    };
                    let out = from.check_transform(to)?;
                    if let Some(expected) = e.frame {
                        if expected != out {
                            return Err(CoordFrameError::OutputFrameMismatch {
                                node_id: e.subject,
                                expected,
                                actual: out,
                            });
                        }
                    }
                    checked += 1;
                }
                Some(op) => {
                    let (Some(lhs), Some(rhs)) = (e.lhs, e.rhs) else {
                        return Err(CoordFrameError::IncompleteFrameOp { node_id: e.subject });
                    };
                    if lhs as u8 != rhs as u8 {
                        return Err(CoordFrameError::CrossFrameOperation {
                            node_id: e.subject,
                            op,
                            lhs,
                            rhs,
                        });
                    }
                    if let Some(expected) = e.frame {
                        if expected != lhs {
                            return Err(CoordFrameError::OutputFrameMismatch {
                                node_id: e.subject,
                                expected,
                                actual: lhs,
                            });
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
        i += 1;
    }
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_cross_frame_ops_and_accepts_transform() {
        assert_eq!(
            CoordFrame::WorldSpace.check_add(CoordFrame::WorldSpace),
            Ok(CoordFrame::WorldSpace)
        );
        assert!(matches!(
            CoordFrame::WorldSpace.check_add(CoordFrame::ViewSpace),
            Err(CoordFrameError::CrossFrameOperation {
                op: FrameOp::Add,
                lhs: CoordFrame::WorldSpace,
                rhs: CoordFrame::ViewSpace,
                ..
            })
        ));
        assert!(CoordFrame::TangentSpace
            .check_dot(CoordFrame::GeocentricECEF)
            .is_err());
        assert!(CoordFrame::ViewSpace
            .check_cross(CoordFrame::WorldSpace)
            .is_err());
        assert_eq!(
            CoordFrame::ViewSpace.check_transform(CoordFrame::WorldSpace),
            Ok(CoordFrame::WorldSpace)
        );
        assert!(CoordFrame::decode_object(0).is_err());
        assert_eq!(
            CoordFrame::decode_object(IRI_GEOCENTRIC_ECEF),
            Ok(CoordFrame::GeocentricECEF)
        );
    }
}
