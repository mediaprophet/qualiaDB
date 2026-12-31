// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Prism-validated canonical WGSL -> WebGL2 GLSL ES 300 substrate and fail-closed
//! `EmfObserverStandpoint` epistemic gate shared across browser and native renderers.

pub use crate::etalon_render::prism_webgl2::{
    compile_all_entry_points, CompiledGlsl, EmulatedStorageBinding,
    MAX_WEBGL2_COMBINED_TEXTURE_UNITS,
};
pub use crate::etalon_render::texture_codec::emf_standpoint::{
    validate_standpoint_epistemic_admission, BandValidityMask, DisplayGamut,
    EmfBandValidityMask, EmfEpistemicSourceClass, EmfObserverStandpoint,
    EpistemicBandViolation,
};

/// Vertex shader entry point name inside [`ANATOMY_EMF_UNIFIED_WGSL`].
pub const ANATOMY_EMF_VERTEX_ENTRY: &str = "vs_anatomy_emf";
/// Fragment shader entry point name inside [`ANATOMY_EMF_UNIFIED_WGSL`].
pub const ANATOMY_EMF_FRAGMENT_ENTRY: &str = "fs_anatomy_emf";
/// Canonical WGSL explicit resource binding count (`<= 4`).
pub const ANATOMY_EMF_BINDING_COUNT: usize = 2;

/// Uniform shader mode indices corresponding to [`AnatomyEmfStandpointPreset`].
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnatomyEmfStandpointPreset {
    HumanPhotopicD65 = 0,
    HumanScotopic = 1,
    PollinatorUvTrichromat = 2,
    FalseColorNdvi = 3,
    ThermalLwIr8To14Um = 4,
    SwirMoisture1600Nm = 5,
    StokesDoLP = 6,
}

impl AnatomyEmfStandpointPreset {
    /// Converts a canonical preset into its [`EmfObserverStandpoint`] descriptor.
    #[inline]
    pub const fn to_observer_standpoint(self) -> EmfObserverStandpoint {
        match self {
            Self::HumanPhotopicD65 => EmfObserverStandpoint::HumanPhotopicCie1931 {
                target_gamut: DisplayGamut::Srgb,
                exposure_ev: 0.0,
                illuminant_temp_k: 6504.0,
            },
            Self::HumanScotopic => EmfObserverStandpoint::HumanMesopicPurkinje {
                scotopic_rod_weight: 1.0,
                exposure_ev: 0.0,
            },
            Self::PollinatorUvTrichromat => {
                EmfObserverStandpoint::PollinatorUvBlueGreen { exposure_ev: 0.0 }
            }
            Self::FalseColorNdvi | Self::SwirMoisture1600Nm => {
                EmfObserverStandpoint::MultispectralNdviSwir
            }
            Self::ThermalLwIr8To14Um => EmfObserverStandpoint::ThermalLwIrPlanck {
                ambient_kelvin: 293.15,
                min_k: 268.15,
                max_k: 348.15,
            },
            Self::StokesDoLP => EmfObserverStandpoint::PolarimetricDoLpAoLp,
        }
    }

    /// Numeric uniform mode passed to the shader's `standpoint_and_clip.x` / `u_standpoint_mode`.
    #[inline]
    pub const fn shader_mode(self) -> u32 {
        self as u32
    }
}

/// Maps an [`EmfObserverStandpoint`] to its deterministic WebGL2 / WGSL shader projection mode.
#[inline]
pub const fn standpoint_shader_mode(standpoint: EmfObserverStandpoint) -> u32 {
    match standpoint {
        EmfObserverStandpoint::HumanPhotopicCie1931 { .. } => {
            AnatomyEmfStandpointPreset::HumanPhotopicD65 as u32
        }
        EmfObserverStandpoint::HumanMesopicPurkinje { .. } => {
            AnatomyEmfStandpointPreset::HumanScotopic as u32
        }
        EmfObserverStandpoint::PollinatorUvBlueGreen { .. } => {
            AnatomyEmfStandpointPreset::PollinatorUvTrichromat as u32
        }
        EmfObserverStandpoint::MultispectralNdviSwir => {
            AnatomyEmfStandpointPreset::FalseColorNdvi as u32
        }
        EmfObserverStandpoint::ThermalLwIrPlanck { .. } => {
            AnatomyEmfStandpointPreset::ThermalLwIr8To14Um as u32
        }
        EmfObserverStandpoint::PolarimetricDoLpAoLp => {
            AnatomyEmfStandpointPreset::StokesDoLP as u32
        }
        EmfObserverStandpoint::HeadlessEmfSensor => 7,
    }
}

/// Fail-closed epistemic guard verifying whether `standpoint` is admitted under `mask`.
///
/// Rejects any non-visible standpoint (UV pollinator, NDVI/SWIR multispectral, LWIR thermal,
/// polarimetric Stokes) whenever `mask` only carries visible channels (`EmfBandValidityMask::VIS_ONLY`).
pub fn validate_standpoint_for_epistemic_mask(
    standpoint: EmfObserverStandpoint,
    mask: EmfBandValidityMask,
) -> Result<(), String> {
    let source_class = if mask.difference(EmfBandValidityMask::VIS_ONLY).is_empty() {
        EmfEpistemicSourceClass::InferredMetamericVisibleOnly
    } else {
        EmfEpistemicSourceClass::ConstitutiveBiophysicalModel
    };
    validate_standpoint_epistemic_admission(source_class, mask, standpoint.required_bands())
        .map_err(|err| err.to_string())
}

pub use super::etalon_webgl2_shader_wgsl::ANATOMY_EMF_UNIFIED_WGSL;

/// Validates [`ANATOMY_EMF_UNIFIED_WGSL`] with Prism and compiles it to WebGL2 `#version 300 es`
/// vertex + fragment GLSL strings, returning `(vertex_glsl, fragment_glsl, combined_texture_units)`
/// while asserting `combined_texture_units <= 14`.
pub fn validate_and_translate_anatomy_webgl2_es300() -> Result<(String, String, usize), String> {
    let compiled = compile_all_entry_points(ANATOMY_EMF_UNIFIED_WGSL)
        .map_err(|err| format!("anatomy WGSL -> GLSL ES 300 translation failed: {err}"))?;

    let vs = compiled
        .iter()
        .find(|entry| entry.entry_point == ANATOMY_EMF_VERTEX_ENTRY)
        .ok_or_else(|| format!("missing vertex entry point `{ANATOMY_EMF_VERTEX_ENTRY}`"))?;
    let fs = compiled
        .iter()
        .find(|entry| entry.entry_point == ANATOMY_EMF_FRAGMENT_ENTRY)
        .ok_or_else(|| format!("missing fragment entry point `{ANATOMY_EMF_FRAGMENT_ENTRY}`"))?;

    if !vs.source.contains("#version 300 es") || !fs.source.contains("#version 300 es") {
        return Err("translated anatomy GLSL missing `#version 300 es` directive".to_string());
    }

    let mut used_emulated_units = Vec::new();
    for unit in vs
        .emulated_storage_bindings
        .iter()
        .chain(fs.emulated_storage_bindings.iter())
        .map(|binding| binding.texture_unit)
    {
        if !used_emulated_units.contains(&unit) {
            used_emulated_units.push(unit);
        }
    }

    let mut non_emulated_samplers: Vec<String> = Vec::new();
    for src in [&vs.source, &fs.source] {
        for line in src.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("uniform ")
                && (trimmed.contains("sampler2D")
                    || trimmed.contains("sampler3D")
                    || trimmed.contains("samplerCube"))
                && !trimmed.contains("_prism_ro_")
                && !non_emulated_samplers
                    .iter()
                    .any(|existing| existing.as_str() == trimmed)
            {
                non_emulated_samplers.push(trimmed.to_string());
            }
        }
    }

    let combined_texture_units = used_emulated_units.len() + non_emulated_samplers.len();
    if combined_texture_units > MAX_WEBGL2_COMBINED_TEXTURE_UNITS {
        return Err(format!(
            "anatomy GLSL uses {combined_texture_units} combined texture units, exceeding WebGL2 cap {MAX_WEBGL2_COMBINED_TEXTURE_UNITS}"
        ));
    }

    Ok((vs.source.clone(), fs.source.clone(), combined_texture_units))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prism_translates_anatomy_emf_wgsl_to_webgl2_es300_within_14_units() {
        let (vs_glsl, fs_glsl, combined_units) = validate_and_translate_anatomy_webgl2_es300()
            .expect("ANATOMY_EMF_UNIFIED_WGSL must translate cleanly to GLSL ES 300");

        assert!(vs_glsl.starts_with("#version 300 es"));
        assert!(fs_glsl.starts_with("#version 300 es"));
        assert!(
            combined_units <= MAX_WEBGL2_COMBINED_TEXTURE_UNITS,
            "combined_units ({combined_units}) exceeded {MAX_WEBGL2_COMBINED_TEXTURE_UNITS}"
        );
        assert!(combined_units >= 1, "emulated EMF storage buffer must account for >= 1 unit");
        assert!(
            !vs_glsl.contains("layout(std430") && !fs_glsl.contains("layout(std430"),
            "std430 SSBO blocks must never be emitted for WebGL2 ES 300"
        );
        assert!(
            fs_glsl.contains("uniform highp usampler2D "),
            "readonly EMF storage buffer must lower to usampler2D"
        );
        assert!(
            vs_glsl.contains("2.0"),
            "vertex shader must emit fallback clip-space remap when EXT_clip_control is absent"
        );
    }

    #[test]
    fn vis_only_epistemic_mask_rejects_non_visible_standpoints_fail_closed() {
        assert_eq!(
            validate_standpoint_for_epistemic_mask(
                AnatomyEmfStandpointPreset::HumanPhotopicD65.to_observer_standpoint(),
                EmfBandValidityMask::VIS_ONLY,
            ),
            Ok(())
        );
        assert_eq!(
            validate_standpoint_for_epistemic_mask(
                AnatomyEmfStandpointPreset::HumanScotopic.to_observer_standpoint(),
                EmfBandValidityMask::VIS_ONLY,
            ),
            Ok(())
        );

        for forbidden in [
            AnatomyEmfStandpointPreset::FalseColorNdvi,
            AnatomyEmfStandpointPreset::ThermalLwIr8To14Um,
            AnatomyEmfStandpointPreset::SwirMoisture1600Nm,
            AnatomyEmfStandpointPreset::PollinatorUvTrichromat,
            AnatomyEmfStandpointPreset::StokesDoLP,
        ] {
            assert!(
                validate_standpoint_for_epistemic_mask(
                    forbidden.to_observer_standpoint(),
                    EmfBandValidityMask::VIS_ONLY,
                )
                .is_err(),
                "{forbidden:?} must fail closed on EmfBandValidityMask::VIS_ONLY"
            );
            assert!(
                validate_standpoint_for_epistemic_mask(
                    forbidden.to_observer_standpoint(),
                    EmfBandValidityMask::ALL_BIOPHYSICAL,
                )
                .is_ok(),
                "{forbidden:?} must be admitted when ALL_BIOPHYSICAL is declared"
            );
        }
    }
}
