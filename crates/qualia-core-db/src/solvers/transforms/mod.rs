// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Facade over `qualia_solvers::transforms` keeping device-policy hook installation on `dft_accelerated`.

pub use qualia_solvers::transforms::{
    geometric_z, laplace, laplace_numeric, laplace_table, spectral_fft, unit_step_z,
    z_transform_finite, ztransform, LaplaceError,
};
pub use fourier::{dft, dft_accelerated, idft, Cplx};

pub mod fourier {
    pub use qualia_solvers::transforms::fourier::{dft, idft, Cplx};

    pub fn dft_accelerated(x: &[Cplx]) -> Vec<Cplx> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
        crate::solvers::ensure_device_policy();
        qualia_solvers::transforms::fourier::dft_accelerated(x)
    }
}
