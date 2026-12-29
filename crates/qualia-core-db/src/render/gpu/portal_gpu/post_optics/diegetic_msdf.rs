// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Strict pass-boundary split between Diegetic 3D UI (`surface.diegetic_quad`)
//! and post-tonemap exposure-invariant MSDF analytical/cartographic overlays.

use super::super::super::output_pass::{
    exposure_scale_for_diegetic_compensation, OutputBoundaryTag,
};

/// Hard upper bound on bloom contribution emitted by diegetic 3D UI quads.
pub const DIEGETIC_MAX_BLOOM_CONTRIBUTION: f32 = 0.15;

/// Minimum WCAG 2.1 AA contrast ratio for normal MSDF overlay text.
pub const MSDF_WCAG_AA_NORMAL_CONTRAST: f32 = 4.5;

/// Minimum WCAG 2.1 AA contrast ratio for large MSDF overlay text / map markers.
pub const MSDF_WCAG_AA_LARGE_CONTRAST: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiegeticMsdfError {
    DepthTestRequired,
    InvalidStage,
    InvalidReactiveIsolation,
    BloomCapExceeded,
    ExposureInvariantRequired,
    PostOpticsBypassRequired,
    InvalidContrastThreshold,
    InvalidExposureEv,
    NonFiniteRadiance,
    ContrastBelowWcag,
}

/// Depth-tested 3D scene-linear UI quad layer (`surface.diegetic_quad`).
///
/// Guarantees:
/// - Depth-tested in scene-linear 3D space (`OutputBoundaryTag::SceneLinearPreTonemap`)
/// - Writes `reactive_mask.g = 1.0` so TAA blur/ghosting is strictly isolated
/// - Clamps bloom contribution to `<= 0.15`
/// - Optionally compensates radiance against EV100 camera exposure drift
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiegeticQuadLayer {
    pub stage: OutputBoundaryTag,
    pub depth_test_enabled: bool,
    pub reactive_diegetic_flag: f32,
    pub bloom_contribution_cap: f32,
    pub exposure_ev_compensation: bool,
    pub max_compensated_gain: f32,
}

impl Default for DiegeticQuadLayer {
    fn default() -> Self {
        Self {
            stage: OutputBoundaryTag::SceneLinearPreTonemap,
            depth_test_enabled: true,
            reactive_diegetic_flag: 1.0,
            bloom_contribution_cap: DIEGETIC_MAX_BLOOM_CONTRIBUTION,
            exposure_ev_compensation: true,
            max_compensated_gain: 16.0,
        }
    }
}

impl DiegeticQuadLayer {
    pub fn validate(&self) -> Result<(), DiegeticMsdfError> {
        if self.stage != OutputBoundaryTag::SceneLinearPreTonemap {
            return Err(DiegeticMsdfError::InvalidStage);
        }
        if !self.depth_test_enabled {
            return Err(DiegeticMsdfError::DepthTestRequired);
        }
        if !self.reactive_diegetic_flag.is_finite() || self.reactive_diegetic_flag < 1.0 {
            return Err(DiegeticMsdfError::InvalidReactiveIsolation);
        }
        if !self.bloom_contribution_cap.is_finite()
            || !(0.0..=DIEGETIC_MAX_BLOOM_CONTRIBUTION).contains(&self.bloom_contribution_cap)
        {
            return Err(DiegeticMsdfError::BloomCapExceeded);
        }
        if !self.max_compensated_gain.is_finite() || self.max_compensated_gain <= 0.0 {
            return Err(DiegeticMsdfError::NonFiniteRadiance);
        }
        Ok(())
    }

    pub fn clamped_bloom_contribution(&self, requested: f32) -> f32 {
        if !requested.is_finite() {
            return 0.0;
        }
        requested.clamp(
            0.0,
            self.bloom_contribution_cap
                .clamp(0.0, DIEGETIC_MAX_BLOOM_CONTRIBUTION),
        )
    }

    /// Encodes the reactive mask texel for a diegetic quad pixel (`.g` strictly `1.0`).
    pub fn reactive_mask_texel(&self, base_reactivity: f32) -> [f32; 4] {
        let r = if base_reactivity.is_finite() {
            base_reactivity.clamp(0.0, 1.0).max(1.0)
        } else {
            1.0
        };
        [r, 1.0, 0.0, 1.0]
    }

    /// Compensates linear RGB emission against camera EV100 drift so diegetic signage
    /// stays legible across midday sun and dusk exposure shifts.
    pub fn compensated_radiance(
        &self,
        base_rgb: [f32; 3],
        scene_exposure_ev: f32,
    ) -> Result<[f32; 3], DiegeticMsdfError> {
        self.validate()?;
        if !base_rgb.iter().all(|v| v.is_finite() && *v >= 0.0) {
            return Err(DiegeticMsdfError::NonFiniteRadiance);
        }
        if !self.exposure_ev_compensation {
            return Ok(base_rgb);
        }
        let scale = exposure_scale_for_diegetic_compensation(scene_exposure_ev)
            .ok_or(DiegeticMsdfError::InvalidExposureEv)?;
        let inv_scale = (1.0 / scale).clamp(1.0 / self.max_compensated_gain, self.max_compensated_gain);
        Ok([
            base_rgb[0] * inv_scale,
            base_rgb[1] * inv_scale,
            base_rgb[2] * inv_scale,
        ])
    }
}

/// Strictly post-tonemap, exposure-invariant MSDF overlay layer for crisp cartographic
/// labels, analytical HUD glyphs, and accessible text immune to LUT, DOF, motion blur, and bloom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MsdfOverlayLayer {
    pub stage: OutputBoundaryTag,
    pub exposure_invariant: bool,
    pub bypass_lut_grading: bool,
    pub bypass_dof: bool,
    pub bypass_motion_blur: bool,
    pub bypass_bloom: bool,
    pub min_wcag_contrast_ratio: f32,
}

impl Default for MsdfOverlayLayer {
    fn default() -> Self {
        Self {
            stage: OutputBoundaryTag::PostTonemapExposureInvariant,
            exposure_invariant: true,
            bypass_lut_grading: true,
            bypass_dof: true,
            bypass_motion_blur: true,
            bypass_bloom: true,
            min_wcag_contrast_ratio: MSDF_WCAG_AA_NORMAL_CONTRAST,
        }
    }
}

impl MsdfOverlayLayer {
    pub fn validate(&self) -> Result<(), DiegeticMsdfError> {
        if self.stage != OutputBoundaryTag::PostTonemapExposureInvariant {
            return Err(DiegeticMsdfError::InvalidStage);
        }
        if !self.exposure_invariant {
            return Err(DiegeticMsdfError::ExposureInvariantRequired);
        }
        if !self.bypass_lut_grading
            || !self.bypass_dof
            || !self.bypass_motion_blur
            || !self.bypass_bloom
        {
            return Err(DiegeticMsdfError::PostOpticsBypassRequired);
        }
        if !self.min_wcag_contrast_ratio.is_finite()
            || self.min_wcag_contrast_ratio < MSDF_WCAG_AA_LARGE_CONTRAST
        {
            return Err(DiegeticMsdfError::InvalidContrastThreshold);
        }
        Ok(())
    }

    /// Checks whether a foreground/background sRGB pair satisfies the configured WCAG contrast floor.
    pub fn check_wcag_contrast(
        &self,
        fg_srgb: [f32; 3],
        bg_srgb: [f32; 3],
    ) -> Result<f32, DiegeticMsdfError> {
        self.validate()?;
        let ratio = wcag_contrast_ratio(fg_srgb, bg_srgb);
        if ratio + 1.0e-5 < self.min_wcag_contrast_ratio {
            return Err(DiegeticMsdfError::ContrastBelowWcag);
        }
        Ok(ratio)
    }
}

/// Verified split pairing both layers on strictly disjoint render stages.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiegeticMsdfPassSplit {
    pub diegetic: DiegeticQuadLayer,
    pub msdf_overlay: MsdfOverlayLayer,
}

impl Default for DiegeticMsdfPassSplit {
    fn default() -> Self {
        Self {
            diegetic: DiegeticQuadLayer::default(),
            msdf_overlay: MsdfOverlayLayer::default(),
        }
    }
}

impl DiegeticMsdfPassSplit {
    pub fn validate_split(&self) -> Result<(), DiegeticMsdfError> {
        self.diegetic.validate()?;
        self.msdf_overlay.validate()?;
        if self.diegetic.stage == self.msdf_overlay.stage {
            return Err(DiegeticMsdfError::InvalidStage);
        }
        Ok(())
    }
}

fn srgb_to_linear_channel(c: f32) -> f32 {
    let v = c.clamp(0.0, 1.0);
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Computes WCAG 2.1 relative luminance for display sRGB in `[0.0, 1.0]`.
pub fn relative_luminance_srgb(rgb: [f32; 3]) -> f32 {
    0.2126 * srgb_to_linear_channel(rgb[0])
        + 0.7152 * srgb_to_linear_channel(rgb[1])
        + 0.0722 * srgb_to_linear_channel(rgb[2])
}

/// Computes WCAG 2.1 contrast ratio (`[1.0, 21.0]`) between two display sRGB colors.
pub fn wcag_contrast_ratio(fg_srgb: [f32; 3], bg_srgb: [f32; 3]) -> f32 {
    let l1 = relative_luminance_srgb(fg_srgb);
    let l2 = relative_luminance_srgb(bg_srgb);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_split_enforces_disjoint_stages_and_invariants() {
        let split = DiegeticMsdfPassSplit::default();
        assert!(split.validate_split().is_ok());
        assert_eq!(split.diegetic.stage, OutputBoundaryTag::SceneLinearPreTonemap);
        assert_eq!(
            split.msdf_overlay.stage,
            OutputBoundaryTag::PostTonemapExposureInvariant
        );
        assert_ne!(split.diegetic.stage, split.msdf_overlay.stage);
    }

    #[test]
    fn diegetic_layer_isolates_taa_clamps_bloom_and_compensates_ev() {
        let d = DiegeticQuadLayer::default();
        assert_eq!(d.reactive_mask_texel(0.2)[1], 1.0);
        assert_eq!(d.reactive_mask_texel(f32::NAN)[1], 1.0);
        assert_eq!(d.clamped_bloom_contribution(2.5), DIEGETIC_MAX_BLOOM_CONTRIBUTION);
        assert_eq!(d.clamped_bloom_contribution(0.08), 0.08);
        assert_eq!(d.clamped_bloom_contribution(-0.5), 0.0);

        let ev0 = d.compensated_radiance([1.0, 1.0, 1.0], 0.0).unwrap();
        let ev2 = d.compensated_radiance([1.0, 1.0, 1.0], 2.0).unwrap();
        // exposure_scale_from_ev(ev) == 2^ev: compensating by 1/2^ev preserves radiance after exposure.
        let s2 = exposure_scale_for_diegetic_compensation(2.0).unwrap();
        assert!((ev2[0] * s2 - ev0[0]).abs() < 1.0e-5);
        assert!(ev2[0] < ev0[0]);

        let mut bad = d;
        bad.depth_test_enabled = false;
        assert_eq!(bad.validate(), Err(DiegeticMsdfError::DepthTestRequired));
        bad = d;
        bad.bloom_contribution_cap = 0.25;
        assert_eq!(bad.validate(), Err(DiegeticMsdfError::BloomCapExceeded));
        bad = d;
        bad.reactive_diegetic_flag = 0.5;
        assert_eq!(
            bad.validate(),
            Err(DiegeticMsdfError::InvalidReactiveIsolation)
        );
    }

    #[test]
    fn msdf_overlay_rejects_post_optics_bleed_and_checks_wcag() {
        let m = MsdfOverlayLayer::default();
        assert!(m.check_wcag_contrast([1.0, 1.0, 1.0], [0.05, 0.05, 0.05]).is_ok());
        assert_eq!(
            m.check_wcag_contrast([0.5, 0.5, 0.5], [0.45, 0.45, 0.45]),
            Err(DiegeticMsdfError::ContrastBelowWcag)
        );

        let mut bad = m;
        bad.exposure_invariant = false;
        assert_eq!(
            bad.validate(),
            Err(DiegeticMsdfError::ExposureInvariantRequired)
        );
        bad = m;
        bad.bypass_lut_grading = false;
        assert_eq!(
            bad.validate(),
            Err(DiegeticMsdfError::PostOpticsBypassRequired)
        );
        bad = m;
        bad.bypass_bloom = false;
        assert_eq!(
            bad.validate(),
            Err(DiegeticMsdfError::PostOpticsBypassRequired)
        );
        bad = m;
        bad.stage = OutputBoundaryTag::PostOpticsGraded;
        assert_eq!(bad.validate(), Err(DiegeticMsdfError::InvalidStage));
    }
}
