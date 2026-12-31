//! Canonical Etalon WESL stdlib container ABI re-exports for `qualia-core-db::wgsl_forge`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn (CC BY-NC-ND 4.0).

#[cfg(feature = "gpu-runtime")]
pub use etalon_wgsl_forge::wesl_stdlib::emf_sinks::verify_emf_ecological_flux_layout;
pub use etalon_wgsl_forge::wesl_stdlib::emf_sinks::{
    EmfConsumerSinkMode, EmfEcologicalFlux16, EmfMobileWebGl2Capabilities, EmfSinkRouteDecision,
    EmfVramContract,
};
#[cfg(feature = "gpu-runtime")]
pub use etalon_wgsl_forge::wesl_stdlib::host_types::verify_all_wesl_stdlib_layouts;
pub use etalon_wgsl_forge::wesl_stdlib::host_types::{
    ArtisticDebugUniforms, BifurcationContext16, Emf64WaveAtom, EmfCellRecord64, EmfMediumProfile,
    EmfSurfaceSpectrum64, GaussianSurfel10D, ImpostorRecord64, InstanceOverride8,
    M64ConstitutiveAtom, PgaMotor3D, PrevisGuidePacket64, Qac64AcousticAtom, QuantumOrbitalShell64,
    SpectralPacket, EMF_BAND_ALL_BIOPHYSICAL, EMF_BAND_LWIR_THERMAL, EMF_BAND_NIR_RED_EDGE,
    EMF_BAND_NONE, EMF_BAND_PAR_VISIBLE, EMF_BAND_RF_ATTENUATION, EMF_BAND_STOKES_POLARIMETRIC,
    EMF_BAND_SWIR_HYDRATION, EMF_BAND_UV_A,
};

/// Frozen byte-layout contract shared with `etalon-wgsl-forge::semantic_capsules::abi_schemas`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrozenCapsuleAbiContract {
    pub struct_name: &'static str,
    pub byte_size: usize,
    pub wgsl_align: usize,
    pub host_align: usize,
    pub is_uniform: bool,
}

pub const FROZEN_CAPSULE_ABI_CONTRACTS: [FrozenCapsuleAbiContract; 5] = [
    FrozenCapsuleAbiContract {
        struct_name: "Matter64Record",
        byte_size: 64,
        wgsl_align: 4,
        host_align: 64,
        is_uniform: false,
    },
    FrozenCapsuleAbiContract {
        struct_name: "EmfWaveState",
        byte_size: 80,
        wgsl_align: 16,
        host_align: 16,
        is_uniform: false,
    },
    FrozenCapsuleAbiContract {
        struct_name: "CohortDescriptor",
        byte_size: 32,
        wgsl_align: 4,
        host_align: 16,
        is_uniform: false,
    },
    FrozenCapsuleAbiContract {
        struct_name: "FluidPressureField",
        byte_size: 48,
        wgsl_align: 16,
        host_align: 16,
        is_uniform: true,
    },
    FrozenCapsuleAbiContract {
        struct_name: "InstructiveDirectionEnvelope",
        byte_size: 64,
        wgsl_align: 16,
        host_align: 16,
        is_uniform: true,
    },
];

/// Verifies `FROZEN_CAPSULE_ABI_CONTRACTS` against `etalon_wgsl_forge::semantic_capsules::FROZEN_ABI_WGSL`.
#[cfg(feature = "gpu-runtime")]
pub fn verify_frozen_capsule_abi_contracts() -> Result<usize, String> {
    use etalon_wgsl_forge::semantic_capsules::FROZEN_ABI_WGSL;
    let module = prism::front::wgsl::parse_str(FROZEN_ABI_WGSL)
        .map_err(|e| format!("FROZEN_ABI_WGSL parse failed: {e}"))?;
    let mut layouter = prism::proc::Layouter::default();
    layouter
        .update(module.to_ctx())
        .map_err(|e| format!("Prism layouter failed: {e}"))?;
    for contract in FROZEN_CAPSULE_ABI_CONTRACTS {
        let (ty_handle, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some(contract.struct_name))
            .ok_or_else(|| format!("missing struct `{}`", contract.struct_name))?;
        let prism::TypeInner::Struct { span, .. } = &ty.inner else {
            return Err(format!("`{}` is not a struct", contract.struct_name));
        };
        let actual_align = (layouter[ty_handle].alignment * 1u32) as usize;
        if (*span as usize) != contract.byte_size
            || actual_align != contract.wgsl_align
            || contract.host_align % actual_align != 0
        {
            return Err(format!(
                "ABI mismatch for `{}`: expected size={} wgsl_align={} host_align={}, got size={} align={}",
                contract.struct_name,
                contract.byte_size,
                contract.wgsl_align,
                contract.host_align,
                span,
                actual_align
            ));
        }
    }
    Ok(FROZEN_CAPSULE_ABI_CONTRACTS.len())
}

#[cfg(test)]
mod tests {
    use core::mem::size_of;

    use bytemuck::{bytes_of, from_bytes, Pod};

    use super::*;

    fn assert_pod_roundtrip_64b<T: Pod + PartialEq + core::fmt::Debug>(value: T) {
        assert_eq!(size_of::<T>(), 64);
        let raw = bytes_of(&value);
        assert_eq!(raw.len(), 64);
        let decoded: &T = from_bytes(raw);
        assert_eq!(*decoded, value);
    }

    #[test]
    fn wesl_stdlib_64b_atoms_roundtrip_bytemuck_bytes() {
        assert_pod_roundtrip_64b(M64ConstitutiveAtom {
            density_kg_m3: 1050.0,
            bulk_modulus_pa: 2.2e9,
            shear_modulus_pa: 1.4e7,
            viscosity_pas: 0.08,
            fiber_axis_oct: 0x1234_5678,
            anisotropy_ratio: 1.25,
            moisture_porosity_packed: 0x4000_8000,
            thermal_packed: 0x3C00_4200,
            electrochem_packed: 0x3800_3E00,
            damage_fatigue_packed: 0x0010_0020,
            optical_ior_packed: 0x3DC0_0000,
            ontology_qhash_low: 0xCAFE_BABE,
            ontology_qhash_high: 0xDEAD_BEEF,
            epistemic_flags: 0x0000_0003,
            temp_kelvin_ita_packed: 0x5C00_4E00,
            reserved_crc32c: 0xA1B2_C3D4,
        });

        assert_pod_roundtrip_64b(Emf64WaveAtom {
            stokes_i: [1.0, 2.0, 3.0, 4.0],
            stokes_q: [0.25, -0.25, 0.5, -0.5],
            stokes_u: [0.1, 0.2, 0.3, 0.4],
            log_lambda_stokes_v: [6.0, 6.2, 6.4, 0.05],
        });

        assert_pod_roundtrip_64b(EmfCellRecord64 {
            lane0: [1.0, 0.0, 0.0, 0.0],
            lane1: [0.0, 1.0, 0.0, 0.0],
            lane2: [0.0, 0.0, 1.0, 0.0],
            lane3: [0.0, 0.0, 0.0, 1.0],
        });

        assert_pod_roundtrip_64b(EmfSurfaceSpectrum64 {
            e0_visible_basis: [-2.1, 1.8, -0.4, 0.15],
            e1_bio_optical: [0.05, 0.48, 0.22, 8_388_608.0],
            e2_polarimetric_rf: [0.0, 0.0, 0.0, 0.0],
            schema134_provenance: [EMF_BAND_ALL_BIOPHYSICAL, 1, 293_150, 0],
        });

        assert_pod_roundtrip_64b(SpectralPacket {
            wavelengths_nm: [440.0, 530.0, 610.0, 700.0],
            radiance: [0.8, 1.2, 1.1, 0.6],
            phase_rad: [0.0, 0.5, 1.0, 1.5],
            polarization: [1.0, 0.0, 0.0, 0.0],
        });

        assert_pod_roundtrip_64b(Qac64AcousticAtom {
            pressure_bands_pa: [0.05, 0.12, 0.08, 0.03],
            particle_vel_imp: [0.01, -0.02, 0.03, 413.3],
            sh_hoa_order1: [1.0, 0.2, -0.3, 0.4],
            doppler_haptic: [1.01, 120.0, 0.5, 0.785],
        });

        assert_pod_roundtrip_64b(ImpostorRecord64 {
            bounds_center_rad: [0.0, 1.5, 0.0, 2.5],
            atlas_uv_rect: [0.0, 0.0, 0.25, 0.25],
            frame_grid_wind: [8, 8, 1, 0],
            spectral_tint_sh: [0x3C00_3C00, 0x3C00_3C00, 0, 0],
        });

        assert_pod_roundtrip_64b(PrevisGuidePacket64 {
            flick_timestamp_lo_hi: [705_600_000, 0],
            shot_index_and_flags: 0x0001_0007,
            cryptomatte_char_seed: 0x55AA_1234,
            focal_mm_tstop_shutter: [50.0, 2.8, 180.0, 24.0],
            line_of_action_axis: [1.0, 0.0, 0.0, 1.0],
            prev_cam_enu_delta: [0.02, -0.01, 0.0, 0.0],
        });

        assert_pod_roundtrip_64b(QuantumOrbitalShell64 {
            center_bohr_l: [0.0, 0.0, 0.7, 1.0],
            exponents_alpha: [3.425_251, 0.623_914, 0.168_855, 0.0],
            contraction_coeff: [0.154_329, 0.535_328, 0.444_635, 0.0],
            mo_density_meta: [1.0, 0.0, 2.0, 0.0],
        });

        // Companion non-64B ABI structs also round-trip through bytemuck cleanly
        let surfel = GaussianSurfel10D {
            pos_radius: [1.0, 2.0, 3.0, 0.25],
            cov_rot_scale: [1, 2, 3, 4],
            spectral_epistemic: [5, 6, 7, 8],
        };
        assert_eq!(size_of::<GaussianSurfel10D>(), 48);
        assert_eq!(*from_bytes::<GaussianSurfel10D>(bytes_of(&surfel)), surfel);

        let motor = PgaMotor3D {
            rotor: [1.0, 0.0, 0.0, 0.0],
            translator: [2.0, -3.0, 4.0, 0.0],
        };
        assert_eq!(size_of::<PgaMotor3D>(), 32);
        assert_eq!(*from_bytes::<PgaMotor3D>(bytes_of(&motor)), motor);

        let bif = BifurcationContext16 {
            mask_low: 0x0000_00FF,
            mask_high: 0x0000_0001,
            epistemic_primary: 2,
            confidence_alpha: 0.92,
        };
        assert_eq!(size_of::<BifurcationContext16>(), 16);
        assert_eq!(*from_bytes::<BifurcationContext16>(bytes_of(&bif)), bif);

        let flux = EmfEcologicalFlux16 {
            uv_par_nir_lwir_wm2: [12.5, 420.0, 310.0, 380.0],
        };
        assert_eq!(size_of::<EmfEcologicalFlux16>(), 16);
        assert_eq!(*from_bytes::<EmfEcologicalFlux16>(bytes_of(&flux)), flux);
    }

    #[cfg(feature = "gpu-runtime")]
    #[test]
    fn reexported_prism_layout_verifiers_succeed() {
        let verified = verify_all_wesl_stdlib_layouts()
            .expect("all 15 base WESL stdlib structs must match Rust POD layouts");
        assert_eq!(verified.len(), 15);
        let flux = verify_emf_ecological_flux_layout()
            .expect("EmfEcologicalFlux16 must match Rust POD layout");
        assert_eq!(flux.size, 16);
        assert_eq!(
            verify_frozen_capsule_abi_contracts()
                .expect("all 5 frozen capsule ABI contracts must match FROZEN_ABI_WGSL"),
            5
        );
    }
}
