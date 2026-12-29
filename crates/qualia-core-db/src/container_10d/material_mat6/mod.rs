// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Fixed binary `.10d` `MAT6` 64-byte layered slab material records.
//!
//! Coexists alongside legacy `MAT1`–`MAT5` (576 B) sections without modifying
//! `material_mat5.rs`. Each material binds `1..=4` contiguous 64-byte
//! [`Mat6SlabRecord`] entries referencing `.m64` `Matter64Record` indices, plus
//! an optional cold CBOR-LD (`CBLD`) metadata slice that is never parsed on the
//! hot path.

pub mod codec;
#[cfg(test)]
mod tests;

use bytemuck::{Pod, Zeroable};
use core::mem::{align_of, offset_of, size_of};

pub use codec::{
    decode_mat6_section_into, encode_mat6_section, mat6_encoded_len, DecodedMat6Section,
    Mat6MaterialInput,
};

pub const MAGIC_MAT6: [u8; 4] = *b"MAT6";
pub const MATERIAL_V6_SECTION_VERSION: u16 = 6;
pub const MAX_MAT6_SLABS_PER_MATERIAL: usize = 4;
pub const MAX_MAT6_MATERIALS: usize = 4096;

pub const MAT6_SECTION_HEADER_SIZE: usize = 32;
pub const MAT6_MATERIAL_HEADER_SIZE: usize = 16;
pub const MAT6_SLAB_RECORD_SIZE: usize = 64;

pub const MAT6_SLAB_FLAG_THIN_WALLED: u16 = 1 << 0;
pub const MAT6_SLAB_FLAG_DOUBLE_SIDED: u16 = 1 << 1;
pub const MAT6_SLAB_FLAG_EMISSIVE_ROLE_SHIFT: u16 = 2;
pub const MAT6_SLAB_FLAG_EMISSIVE_ROLE_MASK: u16 = 0b11 << MAT6_SLAB_FLAG_EMISSIVE_ROLE_SHIFT;
pub const MAT6_SLAB_KNOWN_FLAGS: u16 =
    MAT6_SLAB_FLAG_THIN_WALLED | MAT6_SLAB_FLAG_DOUBLE_SIDED | MAT6_SLAB_FLAG_EMISSIVE_ROLE_MASK;

pub const MAT6_COLD_CBLD_ABSENT: u16 = 0;
pub const MAT6_COLD_CBLD_PRESENT: u16 = 1;

pub const MAT6_EMISSIVE_ROLE_MASK: u32 = 0b11;
pub const MAT6_EMISSIVE_UNIT_SHIFT: u32 = 2;
pub const MAT6_EMISSIVE_UNIT_MASK: u32 = 0b11 << MAT6_EMISSIVE_UNIT_SHIFT;
pub const MAT6_EMISSIVE_KNOWN_BITS: u32 = MAT6_EMISSIVE_ROLE_MASK | MAT6_EMISSIVE_UNIT_MASK;

pub const MAX_MAT6_THICKNESS_UM: f32 = 1_000_000.0;
pub const MIN_MAT6_IOR: f32 = 1.0;
pub const MAX_MAT6_IOR: f32 = 3.0;
pub const MAX_MAT6_EMISSION_VALUE: f32 = 1_000_000.0;
pub const MAX_MAT6_DETAIL_SCALE_M: f32 = 1_000.0;

/// Physical slab classification in a `MAT6` layered stack.
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mat6SlabKind {
    BaseSubstrate = 0,
    Coating = 1,
    Emissive = 2,
    PorousFilm = 3,
    StylizedRamp = 4,
    OrganicCanopy = 5,
}

impl Mat6SlabKind {
    #[inline]
    pub const fn from_raw(value: u16) -> Option<Self> {
        match value {
            0 => Some(Self::BaseSubstrate),
            1 => Some(Self::Coating),
            2 => Some(Self::Emissive),
            3 => Some(Self::PorousFilm),
            4 => Some(Self::StylizedRamp),
            5 => Some(Self::OrganicCanopy),
            _ => None,
        }
    }
}

/// Emissive energy-coupling role. Default is `AppearanceOnly` (`0`).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mat6EmissiveRole {
    #[default]
    AppearanceOnly = 0,
    DirectLtc = 1,
    GiOnly = 2,
    FullCoupled = 3,
}

impl Mat6EmissiveRole {
    #[inline]
    pub const fn from_raw(bits: u32) -> Option<Self> {
        match bits & MAT6_EMISSIVE_ROLE_MASK {
            0 => Some(Self::AppearanceOnly),
            1 => Some(Self::DirectLtc),
            2 => Some(Self::GiOnly),
            3 => Some(Self::FullCoupled),
            _ => None,
        }
    }
}

/// Radiometric unit tag for `Mat6SlabRecord::emission_value`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mat6EmissiveUnit {
    #[default]
    Nits = 0,
    Kelvin = 1,
    Spectral = 2,
}

impl Mat6EmissiveUnit {
    #[inline]
    pub const fn from_raw(bits: u32) -> Option<Self> {
        match (bits & MAT6_EMISSIVE_UNIT_MASK) >> MAT6_EMISSIVE_UNIT_SHIFT {
            0 => Some(Self::Nits),
            1 => Some(Self::Kelvin),
            2 => Some(Self::Spectral),
            _ => None,
        }
    }
}

/// Pack emissive role (bits 0..=1) and unit (bits 2..=3) into a canonical `u32`.
#[inline]
pub const fn pack_emissive_role_and_unit(role: Mat6EmissiveRole, unit: Mat6EmissiveUnit) -> u32 {
    (role as u32) | ((unit as u32) << MAT6_EMISSIVE_UNIT_SHIFT)
}

/// Fail-closed validation and codec errors for `MAT6` sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mat6SectionError {
    BadMagic,
    UnsupportedVersion { found: u16 },
    UnknownHeaderFlags { flags: u16 },
    NonZeroReserved,
    EmptyMaterials,
    TooManyMaterials { count: usize },
    InvalidSlabCount { material_index: usize, count: usize },
    SlabCountMismatch { header_total: u32, summed: usize },
    InvalidMaterialFlags { material_index: usize, flags: u8 },
    InvalidColdCbldFlag { material_index: usize, flag: u16 },
    ColdCbldOutOfBounds { material_index: usize },
    ColdCbldLengthMismatch { header_len: usize, actual_len: usize },
    CrcMismatch { expected: u32, actual: u32 },
    TruncatedInput { needed: usize, got: usize },
    TrailingBytes { expected: usize, actual: usize },
    DuplicateMaterialIndex { material_index: u32, first_entry: usize, second_entry: usize },
    OutputTooSmall { needed: usize, got: usize },
    MaterialBufferTooSmall { needed: usize, got: usize },
    SlabBufferTooSmall { needed: usize, got: usize },
    SizeOverflow,
    InvalidSlabKind { material_index: usize, slab_index: usize, kind: u16 },
    InvalidSlabFlags { material_index: usize, slab_index: usize, flags: u16 },
    InvalidEmissiveBits { material_index: usize, slab_index: usize, bits: u32 },
    InvalidSlabBounds { material_index: usize, slab_index: usize, field: &'static str },
    EmissiveRoleFlagMismatch { material_index: usize, slab_index: usize },
}

/// 32-byte section header for a `.10d` `MAT6` slab array.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
pub struct Mat6SectionHeader {
    pub magic: [u8; 4],
    pub version: u16,
    pub header_flags: u16,
    pub material_count: u32,
    pub total_slab_count: u32,
    pub cold_cbld_byte_len: u32,
    pub crc32c: u32,
    pub reserved: [u32; 2],
}

/// 16-byte per-material header indexing `1..=4` contiguous `Mat6SlabRecord` entries
/// and an optional cold `CBLD` sidecar slice.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
pub struct Mat6MaterialHeader {
    pub material_index: u32,
    pub slab_count: u8,
    pub flags: u8,
    pub cold_cbld_flag: u16,
    pub cold_cbld_offset: u32,
    pub cold_cbld_len: u32,
}

/// Fixed 64-byte cache-line-aligned layered optical slab record.
///
/// Exact byte offsets:
/// - `0..4`: `matter_id: u32`
/// - `4..6`: `slab_kind: u16`
/// - `6..8`: `slab_flags: u16`
/// - `8..12`: `thickness_um: f32`
/// - `12..16`: `ior: f32`
/// - `16..20`: `roughness: f32`
/// - `20..24`: `coverage: f32`
/// - `24..36`: `base_tint_rgb: [f32; 3]`
/// - `36..40`: `emissive_role_and_unit: u32`
/// - `40..44`: `emission_value: f32`
/// - `44..48`: `anisotropy: f32`
/// - `48..52`: `scattering_albedo: f32`
/// - `52..56`: `detail_scale_m: f32`
/// - `56..64`: `reserved: [u32; 2]`
#[repr(C, align(64))]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Mat6SlabRecord {
    pub matter_id: u32,
    pub slab_kind: u16,
    pub slab_flags: u16,
    pub thickness_um: f32,
    pub ior: f32,
    pub roughness: f32,
    pub coverage: f32,
    pub base_tint_rgb: [f32; 3],
    pub emissive_role_and_unit: u32,
    pub emission_value: f32,
    pub anisotropy: f32,
    pub scattering_albedo: f32,
    pub detail_scale_m: f32,
    pub reserved: [u32; 2],
}

impl Mat6SlabRecord {
    /// Safe calibrated default base substrate (`emissive_role = AppearanceOnly`).
    #[inline]
    pub const fn default_base_substrate(matter_id: u32) -> Self {
        Self {
            matter_id,
            slab_kind: Mat6SlabKind::BaseSubstrate as u16,
            slab_flags: 0,
            thickness_um: 0.0,
            ior: 1.5,
            roughness: 0.5,
            coverage: 1.0,
            base_tint_rgb: [0.5, 0.5, 0.5],
            emissive_role_and_unit: pack_emissive_role_and_unit(
                Mat6EmissiveRole::AppearanceOnly,
                Mat6EmissiveUnit::Nits,
            ),
            emission_value: 0.0,
            anisotropy: 0.0,
            scattering_albedo: 0.5,
            detail_scale_m: 0.0,
            reserved: [0, 0],
        }
    }

    #[inline]
    pub const fn slab_kind_enum(&self) -> Option<Mat6SlabKind> {
        Mat6SlabKind::from_raw(self.slab_kind)
    }

    #[inline]
    pub const fn emissive_role(&self) -> Option<Mat6EmissiveRole> {
        Mat6EmissiveRole::from_raw(self.emissive_role_and_unit)
    }

    #[inline]
    pub const fn emissive_unit(&self) -> Option<Mat6EmissiveUnit> {
        Mat6EmissiveUnit::from_raw(self.emissive_role_and_unit)
    }

    /// Packed `(slab_kind | (slab_flags << 16))` matching WGSL `Mat6SlabWgsl::slab_kind_and_flags`.
    #[inline]
    pub const fn packed_kind_and_flags(&self) -> u32 {
        (self.slab_kind as u32) | ((self.slab_flags as u32) << 16)
    }

    /// Validate all fields fail-closed.
    pub fn validate(&self, material_index: usize, slab_index: usize) -> Result<(), Mat6SectionError> {
        if Mat6SlabKind::from_raw(self.slab_kind).is_none() {
            return Err(Mat6SectionError::InvalidSlabKind {
                material_index,
                slab_index,
                kind: self.slab_kind,
            });
        }
        if self.slab_flags & !MAT6_SLAB_KNOWN_FLAGS != 0 {
            return Err(Mat6SectionError::InvalidSlabFlags {
                material_index,
                slab_index,
                flags: self.slab_flags,
            });
        }
        if self.emissive_role_and_unit & !MAT6_EMISSIVE_KNOWN_BITS != 0 {
            return Err(Mat6SectionError::InvalidEmissiveBits {
                material_index,
                slab_index,
                bits: self.emissive_role_and_unit,
            });
        }
        if Mat6EmissiveUnit::from_raw(self.emissive_role_and_unit).is_none() {
            return Err(Mat6SectionError::InvalidEmissiveBits {
                material_index,
                slab_index,
                bits: self.emissive_role_and_unit,
            });
        }
        let flag_role =
            ((self.slab_flags & MAT6_SLAB_FLAG_EMISSIVE_ROLE_MASK) >> MAT6_SLAB_FLAG_EMISSIVE_ROLE_SHIFT) as u32;
        let field_role = self.emissive_role_and_unit & MAT6_EMISSIVE_ROLE_MASK;
        if flag_role != field_role {
            return Err(Mat6SectionError::EmissiveRoleFlagMismatch {
                material_index,
                slab_index,
            });
        }
        if self.reserved != [0, 0] {
            return Err(Mat6SectionError::NonZeroReserved);
        }
        let check = |ok: bool, field: &'static str| {
            if ok {
                Ok(())
            } else {
                Err(Mat6SectionError::InvalidSlabBounds {
                    material_index,
                    slab_index,
                    field,
                })
            }
        };
        check(
            self.thickness_um.is_finite() && (0.0..=MAX_MAT6_THICKNESS_UM).contains(&self.thickness_um),
            "thickness_um",
        )?;
        check(
            self.ior.is_finite() && (MIN_MAT6_IOR..=MAX_MAT6_IOR).contains(&self.ior),
            "ior",
        )?;
        check(
            self.roughness.is_finite() && (0.0..=1.0).contains(&self.roughness),
            "roughness",
        )?;
        check(
            self.coverage.is_finite() && (0.0..=1.0).contains(&self.coverage),
            "coverage",
        )?;
        for c in self.base_tint_rgb {
            check(c.is_finite() && (0.0..=1.0).contains(&c), "base_tint_rgb")?;
        }
        check(
            self.emission_value.is_finite()
                && (0.0..=MAX_MAT6_EMISSION_VALUE).contains(&self.emission_value),
            "emission_value",
        )?;
        check(
            self.anisotropy.is_finite() && (-1.0..=1.0).contains(&self.anisotropy),
            "anisotropy",
        )?;
        check(
            self.scattering_albedo.is_finite() && (0.0..=1.0).contains(&self.scattering_albedo),
            "scattering_albedo",
        )?;
        check(
            self.detail_scale_m.is_finite()
                && (0.0..=MAX_MAT6_DETAIL_SCALE_M).contains(&self.detail_scale_m),
            "detail_scale_m",
        )?;
        Ok(())
    }

    /// Normalize `-0.0` to canonical `+0.0` for deterministic byte encoding and CRC-32C.
    #[inline]
    pub fn canonicalize(mut self) -> Self {
        let z = |v: f32| if v == 0.0 { 0.0f32 } else { v };
        self.thickness_um = z(self.thickness_um);
        self.ior = z(self.ior);
        self.roughness = z(self.roughness);
        self.coverage = z(self.coverage);
        self.base_tint_rgb = [
            z(self.base_tint_rgb[0]),
            z(self.base_tint_rgb[1]),
            z(self.base_tint_rgb[2]),
        ];
        self.emission_value = z(self.emission_value);
        self.anisotropy = z(self.anisotropy);
        self.scattering_albedo = z(self.scattering_albedo);
        self.detail_scale_m = z(self.detail_scale_m);
        self
    }
}

const _: () = assert!(size_of::<Mat6SectionHeader>() == MAT6_SECTION_HEADER_SIZE);
const _: () = assert!(size_of::<Mat6MaterialHeader>() == MAT6_MATERIAL_HEADER_SIZE);
const _: () = assert!(size_of::<Mat6SlabRecord>() == MAT6_SLAB_RECORD_SIZE);
const _: () = assert!(align_of::<Mat6SlabRecord>() == 64);

const _: () = assert!(offset_of!(Mat6SlabRecord, matter_id) == 0);
const _: () = assert!(offset_of!(Mat6SlabRecord, slab_kind) == 4);
const _: () = assert!(offset_of!(Mat6SlabRecord, slab_flags) == 6);
const _: () = assert!(offset_of!(Mat6SlabRecord, thickness_um) == 8);
const _: () = assert!(offset_of!(Mat6SlabRecord, ior) == 12);
const _: () = assert!(offset_of!(Mat6SlabRecord, roughness) == 16);
const _: () = assert!(offset_of!(Mat6SlabRecord, coverage) == 20);
const _: () = assert!(offset_of!(Mat6SlabRecord, base_tint_rgb) == 24);
const _: () = assert!(offset_of!(Mat6SlabRecord, emissive_role_and_unit) == 36);
const _: () = assert!(offset_of!(Mat6SlabRecord, emission_value) == 40);
const _: () = assert!(offset_of!(Mat6SlabRecord, anisotropy) == 44);
const _: () = assert!(offset_of!(Mat6SlabRecord, scattering_albedo) == 48);
const _: () = assert!(offset_of!(Mat6SlabRecord, detail_scale_m) == 52);
const _: () = assert!(offset_of!(Mat6SlabRecord, reserved) == 56);
