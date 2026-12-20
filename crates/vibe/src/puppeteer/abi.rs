//! Frozen Cross-Agent Binary ABI Contracts for Hierarchical "Puppeteer"
//! Instructive Direction Envelopes, Structural Cohorts, and Correlated Wind Fields.
//!
//! Byte layouts match `V1.9-V1.3-RECONCILIATION-BRIDGE.md` §§6.3–6.4 and
//! Etalon WGSL `std430` storage/uniform buffers byte-for-byte.

use core::mem::{align_of, size_of};

/// Sentinel cohort mask targeting every addressable structural cohort.
pub const ALL_COHORTS_MASK: u32 = 0xFFFF_FFFF;

/// Direction actuation mode encoded in `InstructiveDirectionEnvelope::cohort_mask_and_flags[1]`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DirectionMode {
    /// Continuous ontological / physical state modulation.
    #[default]
    Aura = 0,
    /// Discrete event / excitation impulse.
    Pulse = 1,
}

impl DirectionMode {
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    pub const fn from_u32(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Aura),
            1 => Some(Self::Pulse),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Aura => "aura",
            Self::Pulse => "pulse",
        }
    }
}

/// Bitflag constants for `CohortDescriptor::flags`.
pub struct CohortFlags;

impl CohortFlags {
    /// Bit 0: cohort participates in aero-structural wind coupling.
    pub const WIND_COUPLED: u32 = 1 << 0;
    /// Bit 1: cohort emits mechanical `.qac` acoustic energy.
    pub const ACOUSTIC_EMITTER: u32 = 1 << 1;
    /// Bit 2: cohort participates in `.m64` convective/radiative thermal balance.
    pub const THERMAL_ACTIVE: u32 = 1 << 2;
    /// Mask of all defined cohort flag bits.
    pub const ALL_DEFINED: u32 = Self::WIND_COUPLED | Self::ACOUSTIC_EMITTER | Self::THERMAL_ACTIVE;
}

/// GPU-resident structural cohort descriptor (`qhmc:StructuralCohortSelector`).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CohortDescriptor {
    pub instance_offset: u32,
    pub instance_count: u32,
    pub diameter_min_m: f32,
    pub diameter_max_m: f32,
    pub matter_id: u32,
    pub flexural_rigidity_ei: f32, // EI proportional to r^4 (N * m^2)
    pub structural_damping: f32,
    pub flags: u32, // bit 0: wind_coupled, bit 1: acoustic_emitter, bit 2: thermal_active
}

const _: () = assert!(size_of::<CohortDescriptor>() == 32);
const _: () = assert!(align_of::<CohortDescriptor>() == 16);

impl CohortDescriptor {
    pub const BYTE_LEN: usize = 32;

    /// Zero-copy slice view over the frozen 32-byte ABI layout.
    pub fn as_bytes(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }

    /// Serialize into an exact 32-byte little-endian ABI parcel.
    pub fn to_bytes(&self) -> [u8; 32] {
        let mut out = [0u8; 32];
        out.copy_from_slice(bytemuck::bytes_of(self));
        out
    }

    /// Deserialize from an exact 32-byte ABI parcel.
    pub fn from_bytes(bytes: &[u8; 32]) -> Self {
        bytemuck::pod_read_unaligned(bytes)
    }

    /// Deserialize from a byte slice if its length equals 32 bytes.
    pub fn from_slice(bytes: &[u8]) -> Option<Self> {
        let arr: &[u8; 32] = bytes.try_into().ok()?;
        Some(Self::from_bytes(arr))
    }
}

/// Unified correlated atmospheric pressure & wind field uniform (`qdb:CorrelatedWindField`).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FluidPressureField {
    pub cell_origin: [f32; 4],     // xyz = world origin (m), w = ambient_temp_k
    pub cell_dimensions: [f32; 4], // xyz = cell size (m), w = relative_humidity [0, 1]
    pub grid_resolution: [u32; 4], // Nx, Ny, Nz, sim_tick_low32
}

const _: () = assert!(size_of::<FluidPressureField>() == 48);
const _: () = assert!(align_of::<FluidPressureField>() == 16);

impl FluidPressureField {
    pub const BYTE_LEN: usize = 48;

    /// Zero-copy slice view over the frozen 48-byte ABI layout.
    pub fn as_bytes(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }

    /// Serialize into an exact 48-byte ABI parcel.
    pub fn to_bytes(&self) -> [u8; 48] {
        let mut out = [0u8; 48];
        out.copy_from_slice(bytemuck::bytes_of(self));
        out
    }

    /// Deserialize from an exact 48-byte ABI parcel.
    pub fn from_bytes(bytes: &[u8; 48]) -> Self {
        bytemuck::pod_read_unaligned(bytes)
    }

    /// Deserialize from a byte slice if its length equals 48 bytes.
    pub fn from_slice(bytes: &[u8]) -> Option<Self> {
        let arr: &[u8; 48] = bytes.try_into().ok()?;
        Some(Self::from_bytes(arr))
    }
}

/// Compact reduced-order Puppeteer direction envelope (`aura` or `pulse`).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct InstructiveDirectionEnvelope {
    pub origin_and_radius: [f32; 4],     // xyz = envelope focus (m), w = influence radius (m)
    pub wind_vector_and_gust: [f32; 4],  // xyz = macro airflow u(x,t) (m/s), w = pressure_trough_pa
    pub time_bounds_and_phase: [f32; 4], // x = start_s, y = duration_s, z = turbulence_intensity, w = moisture_flux_bias
    pub cohort_mask_and_flags: [u32; 4], // x = target_cohort_id (0xFFFF_FFFF = all), y = mode (0=aura, 1=pulse), z = instrument_id, w = flags
}

const _: () = assert!(size_of::<InstructiveDirectionEnvelope>() == 64);
const _: () = assert!(align_of::<InstructiveDirectionEnvelope>() == 16);

impl InstructiveDirectionEnvelope {
    pub const BYTE_LEN: usize = 64;

    /// Zero-copy slice view over the frozen 64-byte ABI layout.
    pub fn as_bytes(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }

    /// Serialize into an exact 64-byte ABI parcel.
    pub fn to_bytes(&self) -> [u8; 64] {
        let mut out = [0u8; 64];
        out.copy_from_slice(bytemuck::bytes_of(self));
        out
    }

    /// Deserialize from an exact 64-byte ABI parcel.
    pub fn from_bytes(bytes: &[u8; 64]) -> Self {
        bytemuck::pod_read_unaligned(bytes)
    }

    /// Deserialize from a byte slice if its length equals 64 bytes.
    pub fn from_slice(bytes: &[u8]) -> Option<Self> {
        let arr: &[u8; 64] = bytes.try_into().ok()?;
        Some(Self::from_bytes(arr))
    }

    /// Decode the actuation mode stored in `cohort_mask_and_flags[1]`.
    pub fn mode(&self) -> Option<DirectionMode> {
        DirectionMode::from_u32(self.cohort_mask_and_flags[1])
    }
}
