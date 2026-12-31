// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Bounded stylistic lenses at three typed pipeline hooks:
//! - [`StylisticLensPhase::PreScatter`]: surface normals and incidence modulation.
//! - [`StylisticLensPhase::PostRadiometric`]: SHACL conservation ceiling enforcing
//!   `outgoing_flux <= incident_flux` fail-closed.
//! - [`StylisticLensPhase::DisplayReferred`]: downstream of exposure contract,
//!   rejecting unbounded bloom and clamping output luminance to `peak_nits`.

use crate::spatial_styling::cascade::{CascadeError, ColorimetricContract};

const FLUX_EPS: f32 = 1e-6;

/// Typed execution hook for a bounded stylistic lens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StylisticLensPhase {
    PreScatter,
    PostRadiometric,
    DisplayReferred,
}

/// Normal/incidence sample entering the `PreScatter` hook.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreScatterSample {
    pub normal: [f32; 3],
    pub view_dir: [f32; 3],
    pub incidence_cos: f32,
}

/// Linear radiometric RGB flux entering the `PostRadiometric` hook.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadiometricSample {
    pub incident_flux: [f32; 3],
    pub outgoing_flux: [f32; 3],
}

/// Display-referred sample downstream of `ACEScg -> AgX` tone mapping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplaySample {
    pub exposure_ev: f32,
    pub agx_rgb_nits: [f32; 3],
}

/// Clamped display-referred output annotated with whether peak-nit clamping fired.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplayLensResult {
    pub sample: DisplaySample,
    pub was_clamped: bool,
}

/// Bounded stylistic lens descriptor targeting one explicit [`StylisticLensPhase`].
#[derive(Debug, Clone, PartialEq)]
pub struct StylisticLens {
    pub id: String,
    pub phase: StylisticLensPhase,
    pub normal_tilt_bias: [f32; 3],
    pub flux_scale: [f32; 3],
    pub display_gain: f32,
    pub bloom_add_nits: f32,
}

impl StylisticLens {
    pub fn pre_scatter(id: impl Into<String>, normal_tilt_bias: [f32; 3]) -> Self {
        Self {
            id: id.into(),
            phase: StylisticLensPhase::PreScatter,
            normal_tilt_bias,
            flux_scale: [1.0, 1.0, 1.0],
            display_gain: 1.0,
            bloom_add_nits: 0.0,
        }
    }

    pub fn post_radiometric(id: impl Into<String>, flux_scale: [f32; 3]) -> Self {
        Self {
            id: id.into(),
            phase: StylisticLensPhase::PostRadiometric,
            normal_tilt_bias: [0.0; 3],
            flux_scale,
            display_gain: 1.0,
            bloom_add_nits: 0.0,
        }
    }

    pub fn display_referred(
        id: impl Into<String>,
        display_gain: f32,
        bloom_add_nits: f32,
    ) -> Self {
        Self {
            id: id.into(),
            phase: StylisticLensPhase::DisplayReferred,
            normal_tilt_bias: [0.0; 3],
            flux_scale: [1.0, 1.0, 1.0],
            display_gain,
            bloom_add_nits,
        }
    }
}

/// Errors produced by fail-closed stylistic lens enforcement.
#[derive(Debug, Clone, PartialEq)]
pub enum LensError {
    PhaseMismatch { expected: StylisticLensPhase, got: StylisticLensPhase },
    NonFiniteParameter(&'static str),
    NegativeParameter(&'static str),
    DegenerateVector(&'static str),
    ShaclFluxCeilingExceeded { channel: usize, outgoing: f32, incident: f32 },
    ShaclTotalFluxExceeded { outgoing_sum: f32, incident_sum: f32 },
    UnboundedBloomRejected { requested_nits: f32, peak_nits: f32 },
    Contract(CascadeError),
}

impl From<CascadeError> for LensError {
    fn from(err: CascadeError) -> Self {
        Self::Contract(err)
    }
}

fn normalize3(v: [f32; 3], field: &'static str) -> Result<[f32; 3], LensError> {
    if !v.iter().all(|c| c.is_finite()) {
        return Err(LensError::NonFiniteParameter(field));
    }
    let (x, y, z) = (v[0] as f64, v[1] as f64, v[2] as f64);
    let len_sq = x * x + y * y + z * z;
    if !len_sq.is_finite() || len_sq <= 1e-24 {
        return Err(LensError::DegenerateVector(field));
    }
    let inv = 1.0 / len_sq.sqrt();
    let out = [(x * inv) as f32, (y * inv) as f32, (z * inv) as f32];
    if !out.iter().all(|c| c.is_finite()) {
        return Err(LensError::DegenerateVector(field));
    }
    Ok(out)
}

/// Apply a `PreScatter` lens to perturb surface normals and recompute incidence cosine.
pub fn apply_pre_scatter_lens(
    lens: &StylisticLens,
    sample: PreScatterSample,
) -> Result<PreScatterSample, LensError> {
    if lens.phase != StylisticLensPhase::PreScatter {
        return Err(LensError::PhaseMismatch {
            expected: StylisticLensPhase::PreScatter,
            got: lens.phase,
        });
    }
    if !lens.normal_tilt_bias.iter().all(|c| c.is_finite()) {
        return Err(LensError::NonFiniteParameter("normal_tilt_bias"));
    }
    let base_n = normalize3(sample.normal, "sample.normal")?;
    let view = normalize3(sample.view_dir, "sample.view_dir")?;
    let biased = [
        base_n[0] + lens.normal_tilt_bias[0],
        base_n[1] + lens.normal_tilt_bias[1],
        base_n[2] + lens.normal_tilt_bias[2],
    ];
    let n_out = normalize3(biased, "biased_normal")?;
    let cos = (n_out[0] * view[0] + n_out[1] * view[1] + n_out[2] * view[2]).clamp(0.0, 1.0);
    Ok(PreScatterSample {
        normal: n_out,
        view_dir: view,
        incidence_cos: cos,
    })
}

/// Apply a `PostRadiometric` lens enforcing SHACL `outgoing_flux <= incident_flux` fail-closed.
pub fn apply_post_radiometric_lens(
    lens: &StylisticLens,
    sample: RadiometricSample,
) -> Result<RadiometricSample, LensError> {
    if lens.phase != StylisticLensPhase::PostRadiometric {
        return Err(LensError::PhaseMismatch {
            expected: StylisticLensPhase::PostRadiometric,
            got: lens.phase,
        });
    }
    let mut out = [0.0f32; 3];
    let mut in_sum = 0.0f32;
    let mut out_sum = 0.0f32;
    for (c, slot) in out.iter_mut().enumerate() {
        let inc = sample.incident_flux[c];
        let base_out = sample.outgoing_flux[c];
        let scale = lens.flux_scale[c];
        if !inc.is_finite() || !base_out.is_finite() || !scale.is_finite() {
            return Err(LensError::NonFiniteParameter("post_radiometric_flux"));
        }
        if inc < 0.0 || base_out < 0.0 || scale < 0.0 {
            return Err(LensError::NegativeParameter("post_radiometric_flux"));
        }
        let next = base_out * scale;
        if next > inc + FLUX_EPS {
            return Err(LensError::ShaclFluxCeilingExceeded {
                channel: c,
                outgoing: next,
                incident: inc,
            });
        }
        *slot = next;
        in_sum += inc;
        out_sum += next;
    }
    if out_sum > in_sum + FLUX_EPS {
        return Err(LensError::ShaclTotalFluxExceeded {
            outgoing_sum: out_sum,
            incident_sum: in_sum,
        });
    }
    Ok(RadiometricSample {
        incident_flux: sample.incident_flux,
        outgoing_flux: out,
    })
}

/// Apply a `DisplayReferred` lens downstream of `ACEScg`/`AgX`, rejecting unbounded bloom and clamping to `peak_nits`.
pub fn apply_display_referred_lens(
    lens: &StylisticLens,
    contract: &ColorimetricContract,
    sample: DisplaySample,
) -> Result<DisplayLensResult, LensError> {
    if lens.phase != StylisticLensPhase::DisplayReferred {
        return Err(LensError::PhaseMismatch {
            expected: StylisticLensPhase::DisplayReferred,
            got: lens.phase,
        });
    }
    contract.validate()?;
    if !sample.exposure_ev.is_finite()
        || !lens.display_gain.is_finite()
        || !lens.bloom_add_nits.is_finite()
    {
        return Err(LensError::NonFiniteParameter("display_lens"));
    }
    if lens.display_gain < 0.0 || lens.bloom_add_nits < 0.0 {
        return Err(LensError::NegativeParameter("display_lens"));
    }
    if lens.bloom_add_nits > contract.peak_nits {
        return Err(LensError::UnboundedBloomRejected {
            requested_nits: lens.bloom_add_nits,
            peak_nits: contract.peak_nits,
        });
    }
    let mut rgb = [0.0f32; 3];
    let mut was_clamped = false;
    for (c, slot) in rgb.iter_mut().enumerate() {
        let ch = sample.agx_rgb_nits[c];
        if !ch.is_finite() {
            return Err(LensError::NonFiniteParameter("agx_rgb_nits"));
        }
        if ch < 0.0 {
            return Err(LensError::NegativeParameter("agx_rgb_nits"));
        }
        let boosted = ch * lens.display_gain + lens.bloom_add_nits;
        if boosted > contract.peak_nits {
            *slot = contract.peak_nits;
            was_clamped = true;
        } else {
            *slot = boosted;
        }
    }
    Ok(DisplayLensResult {
        sample: DisplaySample {
            exposure_ev: sample.exposure_ev,
            agx_rgb_nits: rgb,
        },
        was_clamped,
    })
}

/// Ordered 3-phase pipeline holding validated stylistic lenses.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LensPipeline {
    pre_scatter: Vec<StylisticLens>,
    post_radiometric: Vec<StylisticLens>,
    display_referred: Vec<StylisticLens>,
}

impl LensPipeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, expected: StylisticLensPhase, lens: StylisticLens) -> Result<(), LensError> {
        if lens.phase != expected {
            return Err(LensError::PhaseMismatch {
                expected,
                got: lens.phase,
            });
        }
        match expected {
            StylisticLensPhase::PreScatter => self.pre_scatter.push(lens),
            StylisticLensPhase::PostRadiometric => self.post_radiometric.push(lens),
            StylisticLensPhase::DisplayReferred => self.display_referred.push(lens),
        }
        Ok(())
    }

    pub fn run_pre_scatter(&self, mut s: PreScatterSample) -> Result<PreScatterSample, LensError> {
        s.normal = normalize3(s.normal, "sample.normal")?;
        s.view_dir = normalize3(s.view_dir, "sample.view_dir")?;
        if !s.incidence_cos.is_finite() || !(0.0..=1.0).contains(&s.incidence_cos) {
            return Err(LensError::NonFiniteParameter("sample.incidence_cos"));
        }
        for lens in &self.pre_scatter {
            s = apply_pre_scatter_lens(lens, s)?;
        }
        Ok(s)
    }

    pub fn run_post_radiometric(&self, mut s: RadiometricSample) -> Result<RadiometricSample, LensError> {
        let mut in_sum = 0.0f32;
        let mut out_sum = 0.0f32;
        for c in 0..3 {
            let (inc, out) = (s.incident_flux[c], s.outgoing_flux[c]);
            if !inc.is_finite() || !out.is_finite() {
                return Err(LensError::NonFiniteParameter("post_radiometric_flux"));
            }
            if inc < 0.0 || out < 0.0 {
                return Err(LensError::NegativeParameter("post_radiometric_flux"));
            }
            if out > inc + FLUX_EPS {
                return Err(LensError::ShaclFluxCeilingExceeded { channel: c, outgoing: out, incident: inc });
            }
            in_sum += inc;
            out_sum += out;
        }
        if out_sum > in_sum + FLUX_EPS {
            return Err(LensError::ShaclTotalFluxExceeded { outgoing_sum: out_sum, incident_sum: in_sum });
        }
        for lens in &self.post_radiometric {
            s = apply_post_radiometric_lens(lens, s)?;
        }
        Ok(s)
    }

    pub fn run_display_referred(
        &self,
        contract: &ColorimetricContract,
        mut s: DisplaySample,
    ) -> Result<DisplayLensResult, LensError> {
        contract.validate()?;
        if !s.exposure_ev.is_finite() {
            return Err(LensError::NonFiniteParameter("exposure_ev"));
        }
        for &ch in &s.agx_rgb_nits {
            if !ch.is_finite() {
                return Err(LensError::NonFiniteParameter("agx_rgb_nits"));
            }
            if ch < 0.0 {
                return Err(LensError::NegativeParameter("agx_rgb_nits"));
            }
            if ch > contract.peak_nits {
                return Err(LensError::UnboundedBloomRejected {
                    requested_nits: ch,
                    peak_nits: contract.peak_nits,
                });
            }
        }
        let mut clamped = false;
        for lens in &self.display_referred {
            let res = apply_display_referred_lens(lens, contract, s)?;
            s = res.sample;
            clamped |= res.was_clamped;
        }
        Ok(DisplayLensResult {
            sample: s,
            was_clamped: clamped,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_radiometric_shacl_ceiling_and_display_clamp_work() {
        let contract = ColorimetricContract::new(1000.0).unwrap();
        let pre = StylisticLens::pre_scatter("tilt", [0.1, 0.0, 0.0]);
        let p_out = apply_pre_scatter_lens(
            &pre,
            PreScatterSample {
                normal: [0.0, 1.0, 0.0],
                view_dir: [0.0, 1.0, 0.0],
                incidence_cos: 1.0,
            },
        )
        .unwrap();
        assert!(p_out.incidence_cos < 1.0 && p_out.incidence_cos > 0.99);

        let safe_post = StylisticLens::post_radiometric("dim", [0.8, 0.8, 0.8]);
        assert!(apply_post_radiometric_lens(
            &safe_post,
            RadiometricSample {
                incident_flux: [1.0, 1.0, 1.0],
                outgoing_flux: [0.9, 0.8, 0.7],
            }
        )
        .is_ok());

        let rogue_post = StylisticLens::post_radiometric("amplified", [1.5, 1.0, 1.0]);
        assert!(matches!(
            apply_post_radiometric_lens(
                &rogue_post,
                RadiometricSample {
                    incident_flux: [1.0, 1.0, 1.0],
                    outgoing_flux: [0.9, 0.5, 0.5],
                }
            ),
            Err(LensError::ShaclFluxCeilingExceeded { channel: 0, .. })
        ));

        let rogue_bloom = StylisticLens::display_referred("bloom_bomb", 1.0, 2500.0);
        assert!(matches!(
            apply_display_referred_lens(
                &rogue_bloom,
                &contract,
                DisplaySample {
                    exposure_ev: 0.0,
                    agx_rgb_nits: [100.0, 100.0, 100.0],
                }
            ),
            Err(LensError::UnboundedBloomRejected { .. })
        ));

        let bright = StylisticLens::display_referred("highlight", 2.0, 50.0);
        let res = apply_display_referred_lens(
            &bright,
            &contract,
            DisplaySample {
                exposure_ev: 0.0,
                agx_rgb_nits: [600.0, 200.0, 100.0],
            },
        )
        .unwrap();
        assert!(res.was_clamped);
        assert_eq!(res.sample.agx_rgb_nits, [1000.0, 450.0, 250.0]);
    }

    #[test]
    fn large_normal_and_empty_pipeline_validation_regressions() {
        let contract = ColorimetricContract::new(1000.0).unwrap();
        let pre = StylisticLens::pre_scatter("id", [0.0, 0.0, 0.0]);
        let p = apply_pre_scatter_lens(
            &pre,
            PreScatterSample { normal: [1e20, 0.0, 0.0], view_dir: [1.0, 0.0, 0.0], incidence_cos: 1.0 },
        )
        .unwrap();
        assert_eq!(p.normal, [1.0, 0.0, 0.0]);
        let empty = LensPipeline::new();
        assert!(empty.run_pre_scatter(PreScatterSample { normal: [f32::NAN, 1.0, 0.0], view_dir: [0.0, 1.0, 0.0], incidence_cos: 1.0 }).is_err());
        assert!(empty.run_post_radiometric(RadiometricSample { incident_flux: [1.0; 3], outgoing_flux: [1.5, 0.5, 0.5] }).is_err());
        assert!(empty.run_display_referred(&contract, DisplaySample { exposure_ev: 0.0, agx_rgb_nits: [1500.0, 0.0, 0.0] }).is_err());
        assert!(empty.run_display_referred(&contract, DisplaySample { exposure_ev: 0.0, agx_rgb_nits: [-1.0, 0.0, 0.0] }).is_err());
    }
}
