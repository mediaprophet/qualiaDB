// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Facade over `qualia_solvers::linear_algebra` preserving device-policy hook installation on GEMM/GEMV entry points.

pub use qualia_solvers::linear_algebra::{
    cholesky, eigen, lu, qr, spectral, svd, vector, ConstTensorContractor, FixedLanczosEigensolver,
    Matrix4x4, StaticLuDecomposition, Tensor3x3x3, Vector4,
};

pub mod gemm {
    pub use qualia_solvers::linear_algebra::gemm::{transpose, Transpose};
    pub(crate) use qualia_solvers::linear_algebra::gemm::{
        add_f64_scalar, add_f64_simd, axpy_f64_scalar, axpy_f64_simd, dot_f64_scalar, dot_f64_simd,
        gemm_cpu_scalar, gemm_cpu_simd, matmul_4x4_f64_scalar, matmul_4x4_f64_simd,
    };
    use qualia_solvers::SolversError;

    #[allow(clippy::too_many_arguments)]
    pub fn gemm(
        transa: Transpose,
        transb: Transpose,
        m: usize,
        n: usize,
        k: usize,
        alpha: f64,
        a: &[f64],
        b: &[f64],
        beta: f64,
        c: &mut [f64],
    ) -> Result<(), SolversError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
        crate::solvers::ensure_device_policy();
        qualia_solvers::linear_algebra::gemm::gemm(transa, transb, m, n, k, alpha, a, b, beta, c)
    }

    pub fn matmul(
        m: usize,
        k: usize,
        n: usize,
        a: &[f64],
        b: &[f64],
        c: &mut [f64],
    ) -> Result<(), SolversError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
        crate::solvers::ensure_device_policy();
        qualia_solvers::linear_algebra::gemm::matmul(m, k, n, a, b, c)
    }

    pub fn matvec(
        transa: Transpose,
        m: usize,
        n: usize,
        a: &[f64],
        x: &[f64],
        y: &mut [f64],
    ) -> Result<(), SolversError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
        crate::solvers::ensure_device_policy();
        qualia_solvers::linear_algebra::gemm::matvec(transa, m, n, a, x, y)
    }
}
