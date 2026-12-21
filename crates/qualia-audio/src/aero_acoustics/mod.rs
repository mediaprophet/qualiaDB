// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Live GPU flutter-energy to `.qac` aero-acoustic synthesis and atmospheric
//! wind refraction (`WP-V19-02`, Subsystem 6).

pub mod flutter_synth;
pub mod wind_refraction;

#[cfg(test)]
mod tests;

pub use flutter_synth::{
    aeolian_strouhal_hz, flutter_energy_to_qac_rms, readback_uj_to_joules, AeroAcousticError,
    CohortFlutterFrame, FlutterBlockStats, FlutterQacSynthesizer, SerenePeakLimiter,
    DEFAULT_RADIATION_EFFICIENCY, DEFAULT_SERENE_CEILING_LINEAR, FLUTTER_ENERGY_COHORT_SLOTS,
    FLUTTER_ENERGY_UJ_PER_JOULE, STROUHAL_CYLINDER,
};
pub use wind_refraction::{
    classify_acoustic_waveband, doppler_shift_hz, evaluate_wind_refraction, AcousticWaveband,
    AtmosphericAcousticProfile, RefractionResult, AUDIBLE_UPPER_HZ, INFRASOUND_UPPER_HZ,
};
