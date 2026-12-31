//! 9-basis SI dimensional exponent algebra (`[m, kg, s, A, K, mol, cd, sr, nm]`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//! Zero-heap Tier-1 verifier rejecting dimensional mismatches and conflicting declarations fail-closed.

use crate::foundation::frame_layout::{INLINE_TAG_INTEGER, INLINE_TAG_MASK, MSB_FLAG};
use crate::NQuin;

use super::{predicates as P, unpack_int, MAX_TRACKED_NODES};

pub const DIM_METER: usize = 0;
pub const DIM_KILOGRAM: usize = 1;
pub const DIM_SECOND: usize = 2;
pub const DIM_AMPERE: usize = 3;
pub const DIM_KELVIN: usize = 4;
pub const DIM_MOLE: usize = 5;
pub const DIM_CANDELA: usize = 6;
pub const DIM_STERADIAN: usize = 7;
pub const DIM_NANOMETER: usize = 8;

pub const MIN_EXPONENT: i8 = -32;
pub const MAX_EXPONENT: i8 = 31;
const PACKED_USED_MASK: u64 = (1u64 << 54) - 1;

/// Signed SI exponent vector ordered as `[m, kg, s, A, K, mol, cd, sr, nm]`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SiUnitVector(pub [i8; 9]);

impl SiUnitVector {
    pub const DIMENSIONLESS: Self = Self([0, 0, 0, 0, 0, 0, 0, 0, 0]);
    pub const ANGLE: Self = Self([0, 0, 0, 0, 0, 0, 0, 0, 0]);
    pub const LENGTH: Self = Self([1, 0, 0, 0, 0, 0, 0, 0, 0]);
    pub const AREA: Self = Self([2, 0, 0, 0, 0, 0, 0, 0, 0]);
    pub const VOLUME: Self = Self([3, 0, 0, 0, 0, 0, 0, 0, 0]);
    pub const MASS: Self = Self([0, 1, 0, 0, 0, 0, 0, 0, 0]);
    pub const TIME: Self = Self([0, 0, 1, 0, 0, 0, 0, 0, 0]);
    pub const FREQUENCY: Self = Self([0, 0, -1, 0, 0, 0, 0, 0, 0]);
    pub const CURRENT: Self = Self([0, 0, 0, 1, 0, 0, 0, 0, 0]);
    pub const TEMPERATURE: Self = Self([0, 0, 0, 0, 1, 0, 0, 0, 0]);
    pub const AMOUNT: Self = Self([0, 0, 0, 0, 0, 1, 0, 0, 0]);
    pub const LUMINOUS_INTENSITY: Self = Self([0, 0, 0, 0, 0, 0, 1, 0, 0]);
    pub const SOLID_ANGLE: Self = Self([0, 0, 0, 0, 0, 0, 0, 1, 0]);
    pub const WAVELENGTH: Self = Self([0, 0, 0, 0, 0, 0, 0, 0, 1]);
    pub const DENSITY: Self = Self([-3, 1, 0, 0, 0, 0, 0, 0, 0]);
    pub const VELOCITY: Self = Self([1, 0, -1, 0, 0, 0, 0, 0, 0]);
    pub const FORCE: Self = Self([1, 1, -2, 0, 0, 0, 0, 0, 0]);
    pub const PRESSURE: Self = Self([-1, 1, -2, 0, 0, 0, 0, 0, 0]);
    pub const ENERGY: Self = Self([2, 1, -2, 0, 0, 0, 0, 0, 0]);
    pub const POWER: Self = Self([2, 1, -3, 0, 0, 0, 0, 0, 0]);
    /// Radiance `W·sr⁻¹·m⁻² = kg·s⁻³·sr⁻¹`.
    pub const RADIANCE: Self = Self([0, 1, -3, 0, 0, 0, 0, -1, 0]);
    /// Spectral radiance `W·sr⁻¹·m⁻²·nm⁻¹ = kg·s⁻³·sr⁻¹·nm⁻¹`.
    pub const SPECTRAL_RADIANCE: Self = Self([0, 1, -3, 0, 0, 0, 0, -1, -1]);
    /// Irradiance `W·m⁻² = kg·s⁻³`.
    pub const IRRADIANCE: Self = Self([0, 1, -3, 0, 0, 0, 0, 0, 0]);
    /// Heat flux `W·m⁻² = kg·s⁻³`.
    pub const HEAT_FLUX: Self = Self([0, 1, -3, 0, 0, 0, 0, 0, 0]);
    /// Specific acoustic impedance `Pa·s·m⁻¹ = kg·m⁻²·s⁻¹`.
    pub const ACOUSTIC_IMPEDANCE: Self = Self([-2, 1, -1, 0, 0, 0, 0, 0, 0]);
    /// Thermal conductivity `W·m⁻¹·K⁻¹ = kg·m·s⁻³·K⁻¹`.
    pub const THERMAL_CONDUCTIVITY: Self = Self([1, 1, -3, 0, -1, 0, 0, 0, 0]);
    /// Specific heat capacity `J·kg⁻¹·K⁻¹ = m²·s⁻²·K⁻¹`.
    pub const SPECIFIC_HEAT: Self = Self([2, 0, -2, 0, -1, 0, 0, 0, 0]);

    #[inline]
    pub const fn new(exps: [i8; 9]) -> Self {
        Self(exps)
    }

    #[inline]
    pub const fn is_dimensionless(self) -> bool {
        let e = self.0;
        e[0] == 0 && e[1] == 0 && e[2] == 0 && e[3] == 0 && e[4] == 0 && e[5] == 0 && e[6] == 0 && e[7] == 0 && e[8] == 0
    }

    #[inline]
    pub const fn add_compat(self, rhs: Self) -> Result<Self, SiUnitError> {
        let mut i = 0;
        while i < 9 {
            if self.0[i] != rhs.0[i] {
                return Err(SiUnitError::DimensionalMismatch { lhs: self, rhs });
            }
            i += 1;
        }
        Ok(self)
    }

    #[inline]
    pub const fn sub_compat(self, rhs: Self) -> Result<Self, SiUnitError> {
        self.add_compat(rhs)
    }

    #[inline]
    pub const fn mul(self, rhs: Self) -> Result<Self, SiUnitError> {
        let mut out = [0i8; 9];
        let mut i = 0;
        while i < 9 {
            match self.0[i].checked_add(rhs.0[i]) {
                Some(v) => out[i] = v,
                None => return Err(SiUnitError::ExponentOverflow { axis: i as u8 }),
            }
            i += 1;
        }
        Ok(Self(out))
    }

    #[inline]
    pub const fn div(self, rhs: Self) -> Result<Self, SiUnitError> {
        let mut out = [0i8; 9];
        let mut i = 0;
        while i < 9 {
            match self.0[i].checked_sub(rhs.0[i]) {
                Some(v) => out[i] = v,
                None => return Err(SiUnitError::ExponentOverflow { axis: i as u8 }),
            }
            i += 1;
        }
        Ok(Self(out))
    }

    #[inline]
    pub const fn pow(self, exp: i8) -> Result<Self, SiUnitError> {
        let mut out = [0i8; 9];
        let mut i = 0;
        while i < 9 {
            match self.0[i].checked_mul(exp) {
                Some(v) => out[i] = v,
                None => return Err(SiUnitError::ExponentOverflow { axis: i as u8 }),
            }
            i += 1;
        }
        Ok(Self(out))
    }

    /// Pack into an `INLINE_TAG_INTEGER`-tagged `NQuin.object` (9 signed 6-bit lanes = 54 bits).
    pub const fn pack_u64(self) -> Result<u64, SiUnitError> {
        let mut payload = 0u64;
        let mut i = 0;
        while i < 9 {
            let e = self.0[i];
            if e < MIN_EXPONENT || e > MAX_EXPONENT {
                return Err(SiUnitError::ExponentOutOfPackRange { axis: i as u8, value: e });
            }
            payload |= ((e as u8 & 0x3F) as u64) << (i * 6);
            i += 1;
        }
        Ok(INLINE_TAG_INTEGER | payload)
    }

    /// Unpack an `INLINE_TAG_INTEGER`-tagged `NQuin.object` back into a [`SiUnitVector`].
    pub const fn unpack_u64(raw: u64) -> Result<Self, SiUnitError> {
        if (raw & MSB_FLAG) != 0 || (raw & INLINE_TAG_MASK) != INLINE_TAG_INTEGER {
            return Err(SiUnitError::InvalidEncoding { raw });
        }
        let payload = raw & !INLINE_TAG_MASK;
        if (payload & !PACKED_USED_MASK) != 0 {
            return Err(SiUnitError::InvalidEncoding { raw });
        }
        let mut out = [0i8; 9];
        let mut i = 0;
        while i < 9 {
            let raw6 = ((payload >> (i * 6)) & 0x3F) as u8 as i8;
            out[i] = (raw6 << 2) >> 2;
            i += 1;
        }
        Ok(Self(out))
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitBinaryOp { Add = 1, Sub = 2, Mul = 3, Div = 4 }

impl UnitBinaryOp {
    #[inline]
    pub const fn from_u64(raw: u64) -> Result<Self, SiUnitError> {
        match unpack_int(raw) {
            Some(1) => Ok(Self::Add),
            Some(2) => Ok(Self::Sub),
            Some(3) => Ok(Self::Mul),
            Some(4) => Ok(Self::Div),
            _ => Err(SiUnitError::UnknownUnitOp { raw }),
        }
    }

    #[inline]
    pub const fn apply(self, lhs: SiUnitVector, rhs: SiUnitVector) -> Result<SiUnitVector, SiUnitError> {
        match self {
            Self::Add => lhs.add_compat(rhs),
            Self::Sub => lhs.sub_compat(rhs),
            Self::Mul => lhs.mul(rhs),
            Self::Div => lhs.div(rhs),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiUnitError {
    DimensionalMismatch { lhs: SiUnitVector, rhs: SiUnitVector },
    OutputUnitMismatch { node_id: u64, expected: SiUnitVector, actual: SiUnitVector },
    ConflictingDeclaration { node_id: u64, predicate: u64 },
    ExponentOverflow { axis: u8 },
    ExponentOutOfPackRange { axis: u8, value: i8 },
    InvalidEncoding { raw: u64 },
    UnknownUnitOp { raw: u64 },
    IncompleteUnitOp { node_id: u64 },
    NodeTableFull { capacity: usize },
}

#[derive(Clone, Copy, Default)]
struct NodeUnitEntry {
    subject: u64,
    active: bool,
    unit: Option<SiUnitVector>,
    op: Option<UnitBinaryOp>,
    lhs: Option<SiUnitVector>,
    rhs: Option<SiUnitVector>,
}

fn find_or_insert(
    table: &mut [NodeUnitEntry; MAX_TRACKED_NODES],
    len: &mut usize,
    subject: u64,
) -> Result<usize, SiUnitError> {
    if let Some(i) = (0..*len).find(|&i| table[i].subject == subject) {
        return Ok(i);
    }
    if *len >= MAX_TRACKED_NODES {
        return Err(SiUnitError::NodeTableFull { capacity: MAX_TRACKED_NODES });
    }
    let idx = *len;
    table[idx] = NodeUnitEntry { subject, active: true, ..NodeUnitEntry::default() };
    *len += 1;
    Ok(idx)
}

#[inline]
fn set_once<T: Copy + PartialEq>(
    slot: &mut Option<T>,
    val: T,
    node_id: u64,
    predicate: u64,
) -> Result<(), SiUnitError> {
    match *slot {
        Some(prev) if prev != val => Err(SiUnitError::ConflictingDeclaration { node_id, predicate }),
        _ => {
            *slot = Some(val);
            Ok(())
        }
    }
}

/// Verify SI dimensional consistency across all unit-annotated compute nodes in `quins`.
///
/// Rejects conflicting duplicate `SI_UNIT`, `UNIT_OP`, `UNIT_LHS`, `UNIT_RHS` declarations fail-closed.
pub fn verify_si_units(quins: &[NQuin]) -> Result<usize, SiUnitError> {
    let mut table = [NodeUnitEntry::default(); MAX_TRACKED_NODES];
    let mut len = 0usize;

    for q in quins {
        match q.predicate {
            P::SI_UNIT => {
                let u = SiUnitVector::unpack_u64(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                set_once(&mut table[idx].unit, u, q.subject, q.predicate)?;
            }
            P::UNIT_OP => {
                let op = UnitBinaryOp::from_u64(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                set_once(&mut table[idx].op, op, q.subject, q.predicate)?;
            }
            P::UNIT_LHS => {
                let u = SiUnitVector::unpack_u64(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                set_once(&mut table[idx].lhs, u, q.subject, q.predicate)?;
            }
            P::UNIT_RHS => {
                let u = SiUnitVector::unpack_u64(q.object)?;
                let idx = find_or_insert(&mut table, &mut len, q.subject)?;
                set_once(&mut table[idx].rhs, u, q.subject, q.predicate)?;
            }
            _ => {}
        }
    }

    let mut checked = 0usize;
    for e in &table[..len] {
        if !e.active {
            continue;
        }
        match (e.op, e.lhs, e.rhs) {
            (Some(op), Some(lhs), Some(rhs)) => {
                let result = op.apply(lhs, rhs)?;
                if let Some(expected) = e.unit {
                    if expected != result {
                        return Err(SiUnitError::OutputUnitMismatch {
                            node_id: e.subject,
                            expected,
                            actual: result,
                        });
                    }
                }
                checked += 1;
            }
            (None, None, None) => {
                if e.unit.is_some() {
                    checked += 1;
                }
            }
            _ => return Err(SiUnitError::IncompleteUnitOp { node_id: e.subject }),
        }
    }
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wgsl_forge::ontological_verify::{make_ns3_quin as mq, pack_int};

    #[test]
    fn unit_pack_roundtrip_and_derived_identities() {
        for u in [
            SiUnitVector::DIMENSIONLESS, SiUnitVector::LENGTH, SiUnitVector::AREA,
            SiUnitVector::VOLUME, SiUnitVector::ANGLE, SiUnitVector::RADIANCE,
            SiUnitVector::SPECTRAL_RADIANCE, SiUnitVector::IRRADIANCE, SiUnitVector::HEAT_FLUX,
            SiUnitVector::ACOUSTIC_IMPEDANCE, SiUnitVector::TEMPERATURE, SiUnitVector::WAVELENGTH,
        ] {
            let packed = u.pack_u64().expect("pack");
            assert_eq!(SiUnitVector::unpack_u64(packed).expect("unpack"), u);
        }
        assert_eq!(SiUnitVector::POWER.div(SiUnitVector::AREA).unwrap(), SiUnitVector::IRRADIANCE);
        assert_eq!(SiUnitVector::RADIANCE.div(SiUnitVector::WAVELENGTH).unwrap(), SiUnitVector::SPECTRAL_RADIANCE);
        assert_eq!(SiUnitVector::DENSITY.mul(SiUnitVector::VELOCITY).unwrap(), SiUnitVector::ACOUSTIC_IMPEDANCE);
        assert_eq!(SiUnitVector::LENGTH.pow(3).unwrap(), SiUnitVector::VOLUME);
    }

    #[test]
    fn rejects_radiance_plus_dimensionless_and_conflicting_duplicate_unit_lhs() {
        assert_eq!(
            SiUnitVector::SPECTRAL_RADIANCE.add_compat(SiUnitVector::DIMENSIONLESS).unwrap_err(),
            SiUnitError::DimensionalMismatch { lhs: SiUnitVector::SPECTRAL_RADIANCE, rhs: SiUnitVector::DIMENSIONLESS }
        );
        assert!(SiUnitVector::unpack_u64(INLINE_TAG_INTEGER | (1u64 << 55)).is_err());
        assert!(SiUnitVector::new([32, 0, 0, 0, 0, 0, 0, 0, 0]).pack_u64().is_err());
        assert!(SiUnitVector::new([120, 0, 0, 0, 0, 0, 0, 0, 0]).pow(2).is_err());

        let dimless = SiUnitVector::DIMENSIONLESS.pack_u64().unwrap();
        let rad = SiUnitVector::SPECTRAL_RADIANCE.pack_u64().unwrap();
        let conflict = [
            mq(1, P::UNIT_OP, pack_int(UnitBinaryOp::Add as u64), 1, 0),
            mq(1, P::UNIT_LHS, dimless, 1, 0),
            mq(1, P::UNIT_LHS, rad, 1, 0),
            mq(1, P::UNIT_RHS, rad, 1, 0),
        ];
        assert!(matches!(
            verify_si_units(&conflict),
            Err(SiUnitError::ConflictingDeclaration { node_id: 1, predicate: P::UNIT_LHS })
        ));
    }
}
