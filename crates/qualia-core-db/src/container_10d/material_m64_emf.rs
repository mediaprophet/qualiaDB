//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! Backward-compatible `MAT5` / `.m64` / `.emf` constitutive binding sidecar (`MAGIC_MM64`).
//!
//! Preserves 100% bit-exact compatibility with all legacy `MAT1`–`MAT5` `.10d` material sections
//! while binding canonical 64-byte [`Matter64Record`], 80-byte [`EmfWaveState`], and 96-byte
//! [`SpectralOpticalBands`] onto materials with fail-closed energy conservation, Stokes, and
//! Kirchhoff validation.

use super::material_section::{read_u16, read_u32, read_u64, MaterialRecord};
pub use etalon_render::spectral::matter64_emf::{
    EmfWaveState, Matter64Record, SpectralConservationError, SpectralOpticalBands,
    WaveMatterPreset, WavebandProfile,
};

pub const MAGIC_MM64: [u8; 4] = *b"MM64";
pub const MAT5_MATTER_EMF_VERSION: u16 = 1;
pub const MAT5_MATTER_EMF_HEADER_SIZE: usize = 8;
pub const MAT5_MATTER_EMF_BINDING_SIZE: usize = 256;
pub const MAX_MAT5_MATTER_EMF_BINDINGS: usize = 4096;

pub const MM64_FLAG_SOLAR_THERMAL_COUPLED: u32 = 1 << 0;
pub const MM64_KNOWN_FLAGS: u32 = MM64_FLAG_SOLAR_THERMAL_COUPLED;

const KIRCHHOFF_EMISSIVITY_TOLERANCE: f32 = 1.0e-4;

/// Errors arising from encoding, decoding, or mapping `MM64` material constitutive sidecars.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mat5MatterEmfError {
    Empty,
    CountLimit,
    OutputTooSmall {
        needed: usize,
        got: usize,
    },
    OutputCountTooSmall,
    Layout,
    Conservation {
        index: usize,
        error: SpectralConservationError,
    },
    KirchhoffMismatch {
        index: usize,
    },
    WavebandProfileMismatch {
        index: usize,
        binding_profile_id: u32,
        wave_profile_id: u32,
    },
    UnsupportedRgbWavebandProfile {
        profile_id: u32,
    },
}

/// Canonical 256-byte binding pairing a `MAT4`/`MAT5` `material_id` with frozen `.m64` matter,
/// `.emf` wave state, and 8-band energy-conserving spectral optical coefficients.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat5MatterEmfBinding {
    pub material_id: u64,
    pub flags: u32,
    pub waveband_profile_id: u32,
    pub matter64: Matter64Record,
    pub emf_wave_state: EmfWaveState,
    pub optical_bands: SpectralOpticalBands,
}

impl Mat5MatterEmfBinding {
    /// Construct a validated binding from a calibrated [`WaveMatterPreset`].
    pub fn from_preset(material_id: u64, preset: &WaveMatterPreset) -> Self {
        Self {
            material_id,
            flags: MM64_FLAG_SOLAR_THERMAL_COUPLED,
            waveband_profile_id: preset.initial_wave.waveband_profile_id,
            matter64: preset.matter,
            emf_wave_state: preset.initial_wave,
            optical_bands: preset.optical,
        }
    }

    /// Fail-closed validation of physical bounds, Stokes invariants, profile parity, spectral
    /// energy conservation, and Kirchhoff LWIR parity.
    pub fn validate(&self, index: usize) -> Result<(), Mat5MatterEmfError> {
        if self.flags & !MM64_KNOWN_FLAGS != 0 {
            return Err(Mat5MatterEmfError::Layout);
        }
        if self.waveband_profile_id != self.emf_wave_state.waveband_profile_id {
            return Err(Mat5MatterEmfError::WavebandProfileMismatch {
                index,
                binding_profile_id: self.waveband_profile_id,
                wave_profile_id: self.emf_wave_state.waveband_profile_id,
            });
        }
        self.matter64
            .validate()
            .map_err(|error| Mat5MatterEmfError::Conservation { index, error })?;
        self.optical_bands
            .validate()
            .map_err(|error| Mat5MatterEmfError::Conservation { index, error })?;
        self.emf_wave_state
            .validate()
            .map_err(|error| Mat5MatterEmfError::Conservation { index, error })?;

        let lwir = self.optical_bands.lwir_emissivity();
        if (self.matter64.thermal_emissivity_lwir - lwir).abs() > KIRCHHOFF_EMISSIVITY_TOLERANCE
            || (self.emf_wave_state.thermal_lwir_emissivity - lwir).abs()
                > KIRCHHOFF_EMISSIVITY_TOLERANCE
        {
            return Err(Mat5MatterEmfError::KirchhoffMismatch { index });
        }
        Ok(())
    }
}

/// Build a PBR [`MaterialRecord`] whose visible linear albedo emerges directly from a calibrated
/// [`WaveMatterPreset`]'s spectral reflectance $\rho(\lambda)$. Fails closed unless the preset
/// uses [`WavebandProfile::BROADBAND_SOLAR_THERMAL`] (where bands `[3, 2, 1]` map to Vis-R/G/B).
pub fn material_record_from_wave_matter_preset(
    id: u64,
    preset: &WaveMatterPreset,
) -> Result<MaterialRecord, Mat5MatterEmfError> {
    let profile_id = preset.initial_wave.waveband_profile_id;
    if profile_id != WavebandProfile::BROADBAND_SOLAR_THERMAL.profile_id {
        return Err(Mat5MatterEmfError::UnsupportedRgbWavebandProfile { profile_id });
    }
    preset
        .optical
        .validate()
        .map_err(|error| Mat5MatterEmfError::Conservation { index: 0, error })?;
    let rgb = preset.optical.visible_linear_rgb();
    Ok(MaterialRecord {
        id,
        base_color: [rgb[0], rgb[1], rgb[2], 1.0],
        metallic: preset.metallic,
        roughness: preset.roughness,
        ior: preset
            .initial_wave
            .refractive_index_real
            .clamp(1.0, super::material_mat5::MAX_MAT5_IOR),
        ..MaterialRecord::legacy_default()
    })
}

/// Exact encoded byte size for a `MM64` constitutive sidecar bundle.
pub const fn mat5_matter_emf_encoded_len(binding_count: usize) -> Option<usize> {
    if binding_count == 0 || binding_count > MAX_MAT5_MATTER_EMF_BINDINGS {
        return None;
    }
    match binding_count.checked_mul(MAT5_MATTER_EMF_BINDING_SIZE) {
        Some(body) => MAT5_MATTER_EMF_HEADER_SIZE.checked_add(body),
        None => None,
    }
}

fn write_f32_canonical(dst: &mut [u8], pos: &mut usize, val: f32) {
    let canonical = if val == 0.0 { 0.0f32 } else { val };
    dst[*pos..*pos + 4].copy_from_slice(&canonical.to_le_bytes());
    *pos += 4;
}

fn write_u32_le(dst: &mut [u8], pos: &mut usize, val: u32) {
    dst[*pos..*pos + 4].copy_from_slice(&val.to_le_bytes());
    *pos += 4;
}

fn read_f32_le(src: &[u8], pos: &mut usize) -> f32 {
    let val = f32::from_le_bytes(src[*pos..*pos + 4].try_into().expect("checked bounds"));
    *pos += 4;
    val
}

fn read_u32_advance(src: &[u8], pos: &mut usize) -> u32 {
    let val = read_u32(src, *pos);
    *pos += 4;
    val
}

/// Deterministically encode validated `MM64` constitutive bindings into `out` (normalizing `-0.0`).
pub fn encode_mat5_matter_emf_sidecar(
    bindings: &[Mat5MatterEmfBinding],
    out: &mut [u8],
) -> Result<usize, Mat5MatterEmfError> {
    if bindings.is_empty() {
        return Err(Mat5MatterEmfError::Empty);
    }
    if bindings.len() > MAX_MAT5_MATTER_EMF_BINDINGS {
        return Err(Mat5MatterEmfError::CountLimit);
    }
    let needed =
        mat5_matter_emf_encoded_len(bindings.len()).ok_or(Mat5MatterEmfError::CountLimit)?;
    if out.len() < needed {
        return Err(Mat5MatterEmfError::OutputTooSmall {
            needed,
            got: out.len(),
        });
    }
    for (idx, b) in bindings.iter().enumerate() {
        b.validate(idx)?;
    }

    out[..4].copy_from_slice(&MAGIC_MM64);
    out[4..6].copy_from_slice(&MAT5_MATTER_EMF_VERSION.to_le_bytes());
    out[6..8].copy_from_slice(&(bindings.len() as u16).to_le_bytes());

    let mut off = MAT5_MATTER_EMF_HEADER_SIZE;
    for b in bindings {
        let start = off;
        out[off..off + 8].copy_from_slice(&b.material_id.to_le_bytes());
        off += 8;
        write_u32_le(out, &mut off, b.flags);
        write_u32_le(out, &mut off, b.waveband_profile_id);

        let m = &b.matter64;
        write_f32_canonical(out, &mut off, m.mass_density);
        write_f32_canonical(out, &mut off, m.youngs_modulus);
        write_f32_canonical(out, &mut off, m.shear_modulus);
        write_f32_canonical(out, &mut off, m.poisson_ratio);
        write_f32_canonical(out, &mut off, m.moisture_turgor_ratio);
        write_f32_canonical(out, &mut off, m.thermal_capacity);
        write_f32_canonical(out, &mut off, m.thermal_conductivity);
        write_f32_canonical(out, &mut off, m.yield_strength);
        write_u32_le(out, &mut off, m.biochemical_marker_id);
        write_f32_canonical(out, &mut off, m.dielectric_permittivity);
        write_f32_canonical(out, &mut off, m.acoustic_velocity_shear);
        write_f32_canonical(out, &mut off, m.acoustic_velocity_bulk);
        write_f32_canonical(out, &mut off, m.damping_loss_factor);
        write_f32_canonical(out, &mut off, m.porosity);
        write_f32_canonical(out, &mut off, m.temperature_k);
        write_f32_canonical(out, &mut off, m.thermal_emissivity_lwir);

        let w = &b.emf_wave_state;
        for v in w.spectral_radiance {
            write_f32_canonical(out, &mut off, v);
        }
        for v in w.polarization_stokes {
            write_f32_canonical(out, &mut off, v);
        }
        write_f32_canonical(out, &mut off, w.phase_coherence);
        write_f32_canonical(out, &mut off, w.scattering_albedo);
        write_f32_canonical(out, &mut off, w.extinction_coeff);
        write_f32_canonical(out, &mut off, w.refractive_index_real);
        write_f32_canonical(out, &mut off, w.absorbed_power_w_m2);
        write_f32_canonical(out, &mut off, w.solar_band_absorptance);
        write_f32_canonical(out, &mut off, w.thermal_lwir_emissivity);
        write_u32_le(out, &mut off, w.waveband_profile_id);

        for v in b.optical_bands.rho_band {
            write_f32_canonical(out, &mut off, v);
        }
        for v in b.optical_bands.tau_band {
            write_f32_canonical(out, &mut off, v);
        }
        for v in b.optical_bands.alpha_band {
            write_f32_canonical(out, &mut off, v);
        }
        debug_assert_eq!(off - start, MAT5_MATTER_EMF_BINDING_SIZE);
    }
    Ok(off)
}

/// Decode and fail-closed validate an `MM64` constitutive sidecar into caller-owned slice `out`.
pub fn decode_mat5_matter_emf_sidecar_into(
    bytes: &[u8],
    out: &mut [Mat5MatterEmfBinding],
) -> Result<usize, Mat5MatterEmfError> {
    if bytes.len() < MAT5_MATTER_EMF_HEADER_SIZE || bytes[..4] != MAGIC_MM64 {
        return Err(Mat5MatterEmfError::Layout);
    }
    if read_u16(bytes, 4) != MAT5_MATTER_EMF_VERSION {
        return Err(Mat5MatterEmfError::Layout);
    }
    let count = usize::from(read_u16(bytes, 6));
    let expected = mat5_matter_emf_encoded_len(count).ok_or(Mat5MatterEmfError::Layout)?;
    if bytes.len() != expected {
        return Err(Mat5MatterEmfError::Layout);
    }
    if out.len() < count {
        return Err(Mat5MatterEmfError::OutputCountTooSmall);
    }

    let mut off = MAT5_MATTER_EMF_HEADER_SIZE;
    for (idx, dst) in out.iter_mut().take(count).enumerate() {
        let material_id = read_u64(bytes, off);
        off += 8;
        let flags = read_u32_advance(bytes, &mut off);
        let waveband_profile_id = read_u32_advance(bytes, &mut off);

        let matter64 = Matter64Record {
            mass_density: read_f32_le(bytes, &mut off),
            youngs_modulus: read_f32_le(bytes, &mut off),
            shear_modulus: read_f32_le(bytes, &mut off),
            poisson_ratio: read_f32_le(bytes, &mut off),
            moisture_turgor_ratio: read_f32_le(bytes, &mut off),
            thermal_capacity: read_f32_le(bytes, &mut off),
            thermal_conductivity: read_f32_le(bytes, &mut off),
            yield_strength: read_f32_le(bytes, &mut off),
            biochemical_marker_id: read_u32_advance(bytes, &mut off),
            dielectric_permittivity: read_f32_le(bytes, &mut off),
            acoustic_velocity_shear: read_f32_le(bytes, &mut off),
            acoustic_velocity_bulk: read_f32_le(bytes, &mut off),
            damping_loss_factor: read_f32_le(bytes, &mut off),
            porosity: read_f32_le(bytes, &mut off),
            temperature_k: read_f32_le(bytes, &mut off),
            thermal_emissivity_lwir: read_f32_le(bytes, &mut off),
        };

        let mut spectral_radiance = [0.0f32; 8];
        for slot in &mut spectral_radiance {
            *slot = read_f32_le(bytes, &mut off);
        }
        let mut polarization_stokes = [0.0f32; 4];
        for slot in &mut polarization_stokes {
            *slot = read_f32_le(bytes, &mut off);
        }
        let emf_wave_state = EmfWaveState {
            spectral_radiance,
            polarization_stokes,
            phase_coherence: read_f32_le(bytes, &mut off),
            scattering_albedo: read_f32_le(bytes, &mut off),
            extinction_coeff: read_f32_le(bytes, &mut off),
            refractive_index_real: read_f32_le(bytes, &mut off),
            absorbed_power_w_m2: read_f32_le(bytes, &mut off),
            solar_band_absorptance: read_f32_le(bytes, &mut off),
            thermal_lwir_emissivity: read_f32_le(bytes, &mut off),
            waveband_profile_id: read_u32_advance(bytes, &mut off),
        };

        let mut rho_band = [0.0f32; 8];
        let mut tau_band = [0.0f32; 8];
        let mut alpha_band = [0.0f32; 8];
        for slot in &mut rho_band {
            *slot = read_f32_le(bytes, &mut off);
        }
        for slot in &mut tau_band {
            *slot = read_f32_le(bytes, &mut off);
        }
        for slot in &mut alpha_band {
            *slot = read_f32_le(bytes, &mut off);
        }

        let binding = Mat5MatterEmfBinding {
            material_id,
            flags,
            waveband_profile_id,
            matter64,
            emf_wave_state,
            optical_bands: SpectralOpticalBands {
                rho_band,
                tau_band,
                alpha_band,
            },
        };
        binding.validate(idx)?;
        *dst = binding;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container_10d::{
        decode_material_section_into, encode_material_section, SubmeshRange,
    };

    #[test]
    fn mm64_sidecar_roundtrips_bit_exact_and_preserves_mat5_compatibility() {
        let black = WaveMatterPreset::carbon_black_enamel_panel();
        let white = WaveMatterPreset::titanium_white_enamel_panel();
        let b0 = Mat5MatterEmfBinding::from_preset(101, &black);
        let b1 = Mat5MatterEmfBinding::from_preset(102, &white);

        let needed = mat5_matter_emf_encoded_len(2).unwrap();
        assert_eq!(needed, 8 + 2 * 256);
        let mut buf = vec![0u8; needed];
        assert_eq!(
            encode_mat5_matter_emf_sidecar(&[b0, b1], &mut buf).unwrap(),
            needed
        );

        let mut decoded = [b0; 2];
        assert_eq!(
            decode_mat5_matter_emf_sidecar_into(&buf, &mut decoded).unwrap(),
            2
        );
        assert_eq!(decoded, [b0, b1]);

        let m_black = material_record_from_wave_matter_preset(101, &black).unwrap();
        let m_white = material_record_from_wave_matter_preset(102, &white).unwrap();
        assert!(m_white.base_color[0] > m_black.base_color[0] * 10.0);
        let ranges = [
            SubmeshRange {
                first_index: 0,
                index_count: 3,
                material_id: 101,
                semantic_id: 1,
            },
            SubmeshRange {
                first_index: 3,
                index_count: 3,
                material_id: 102,
                semantic_id: 2,
            },
        ];
        let mat_len =
            crate::container_10d::material_mat5::encoded_len_for_materials(&[m_black, m_white], 2)
                .unwrap();
        let mut mat_buf = vec![0u8; mat_len];
        encode_material_section(&[m_black, m_white], &ranges, 6, &mut mat_buf).unwrap();
        let mut out_mats = [MaterialRecord::legacy_default(); 2];
        let mut out_ranges = ranges;
        decode_material_section_into(&mat_buf, 6, &mut out_mats, &mut out_ranges).unwrap();
        assert_eq!(out_mats, [m_black, m_white]);
    }

    #[test]
    fn mm64_sidecar_fails_closed_on_malformed_framing_physics_and_profile_mismatch() {
        let base =
            Mat5MatterEmfBinding::from_preset(7, &WaveMatterPreset::carbon_black_enamel_panel());
        let mut valid_buf = vec![0u8; mat5_matter_emf_encoded_len(1).unwrap()];
        encode_mat5_matter_emf_sidecar(&[base], &mut valid_buf).unwrap();
        let mut out = [base];
        let mut bad_cases = vec![
            {
                let mut v = valid_buf.clone();
                v[0] = b'X';
                v
            },
            {
                let mut v = valid_buf.clone();
                v[4] = 99;
                v
            },
            {
                let mut v = valid_buf.clone();
                v.push(0);
                v
            },
            valid_buf[..valid_buf.len() - 4].to_vec(),
        ];
        for bytes in bad_cases.drain(..) {
            assert_eq!(
                decode_mat5_matter_emf_sidecar_into(&bytes, &mut out),
                Err(Mat5MatterEmfError::Layout)
            );
        }

        let mut buf = vec![0u8; mat5_matter_emf_encoded_len(1).unwrap()];
        let check_conservation = |mutate: fn(&mut Mat5MatterEmfBinding), b: &mut [u8]| {
            let mut m = base;
            mutate(&mut m);
            assert!(matches!(
                encode_mat5_matter_emf_sidecar(&[m], b),
                Err(Mat5MatterEmfError::Conservation { .. })
            ));
        };
        check_conservation(|m| m.optical_bands.rho_band[1] += 0.25, &mut buf);
        check_conservation(|m| m.matter64.youngs_modulus = f32::NAN, &mut buf);
        check_conservation(|m| m.emf_wave_state.spectral_radiance[2] = -0.1, &mut buf);
        check_conservation(
            |m| m.emf_wave_state.polarization_stokes = [1.0, 2.0, 0.0, 0.0],
            &mut buf,
        );

        let mut bad_k = base;
        bad_k.matter64.thermal_emissivity_lwir = 0.20;
        assert_eq!(
            encode_mat5_matter_emf_sidecar(&[bad_k], &mut buf),
            Err(Mat5MatterEmfError::KirchhoffMismatch { index: 0 })
        );
        let mut bad_prof = base;
        bad_prof.waveband_profile_id = 7;
        assert!(matches!(
            encode_mat5_matter_emf_sidecar(&[bad_prof], &mut buf),
            Err(Mat5MatterEmfError::WavebandProfileMismatch {
                binding_profile_id: 7,
                wave_profile_id: 0,
                ..
            })
        ));
        let mut custom_preset = WaveMatterPreset::carbon_black_enamel_panel();
        custom_preset.initial_wave.waveband_profile_id = 42;
        assert_eq!(
            material_record_from_wave_matter_preset(9, &custom_preset),
            Err(Mat5MatterEmfError::UnsupportedRgbWavebandProfile { profile_id: 42 })
        );
    }
}
