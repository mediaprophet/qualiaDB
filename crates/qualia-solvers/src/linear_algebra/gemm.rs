//! Dynamic-size general matrix multiply (GEMM) — the canonical dense-linear-algebra core.
//!
//! This is the **one** dynamic GEMM for the engine. Before this, three private
//! re-implementations competed (`specialized_libs/linear_algebra` heap GEMM,
//! `gguf_bridge` GPU `coop_gemv`, and the fixed-size [`super::Matrix4x4`]). The
//! specialized libs route their dynamic matmul here; the GPU `coop_gemv` kernel is
//! the *same contract* executed on `wgpu` and is checked against this code as its
//! CPU parity reference (`gemm_parity_probe`).
//!
//! Idiom (matches `super::cholesky`): **zero allocation**, caller-owned **row-major**
//! slices with explicit dimensions, fail-closed on a dimension mismatch
//! (`SolversError::InvalidDimension`). No `DMatrix`, no heap, no dependency.

use crate::SolversError;

/// Whether a GEMM operand is used as stored (`No`) or transposed (`Yes`).
///
/// `op(X)` below means `X` when `No` and `Xᵀ` when `Yes`. Transpose is expressed
/// by index arithmetic only — no operand is ever materialised.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transpose {
    /// Use the operand as stored.
    No,
    /// Use the transpose of the operand.
    Yes,
}

/// General matrix multiply (BLAS-3 `gemm` shape), row-major, zero-heap:
///
/// ```text
/// C := alpha · op(A) · op(B) + beta · C
/// ```
///
/// where `op(A)` is `m×k`, `op(B)` is `k×n`, and `C` is `m×n`. Operands are
/// caller-owned row-major slices:
/// - `a` holds `op==No ? m×k : k×m` → always `m*k` elements.
/// - `b` holds `op==No ? k×n : n×k` → always `k*n` elements.
/// - `c` is `m*n` elements, read (when `beta != 0`) and overwritten in place.
///
/// `beta == 0.0` is honoured as a hard zero (the existing contents of `c`, which
/// may be uninitialised garbage, are *not* read) — matching BLAS semantics so a
/// fresh output buffer need not be zeroed first.
///
/// Returns `SolversError::InvalidDimension` if any slice length disagrees with
/// `m`, `n`, `k`.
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
    if a.len() != m * k || b.len() != k * n || c.len() != m * n {
        return Err(SolversError::InvalidDimension);
    }

    // ── Best-path-with-CPU-floor offload (additive; behaviour-preserving) ──────────
    //
    // The capability-aware forge dispatcher (`wgsl_forge::dispatch::gemm_f64`) picks
    // the best compute path *actually present on this machine* for the raw product
    // `P = op(A)·op(B)`, while always keeping this CPU triple-loop as the floor. We hand
    // off the product whenever:
    //   1. an accelerator actually exists (`caps().cuda || caps().wgpu`) — so a no-GPU
    //      machine takes the EXACT existing CPU path below with zero behaviour change;
    //   2. the problem is large enough (`m·n·k >= GEMM_GPU_THRESHOLD`) to amortise
    //      dispatch/transfer overhead — small GEMMs stay on the CPU.
    //
    // `gemm_f64` computes only the *plain* row-major product (no alpha/beta/transpose),
    // so the full BLAS shape is reconstructed around it:
    //   • a transpose flag is honoured by *materialising* that operand once into a
    //     row-major scratch buffer (`op(A)` as `m×k`, `op(B)` as `k×n`) — an O(m·k)/O(k·n)
    //     copy dominated by the O(m·n·k) GEMM being offloaded. This unlocks the hot
    //     covariance `XᵀX` (PCA/ridge/linear) and attention `Q·Kᵀ`.
    //   • `alpha`/`beta` are applied in the O(m·n) CPU combine afterward, exactly as the
    //     loop below would (`beta == 0` is a hard zero, so `c` is not read — BLAS rule).
    // The materialised operand equals exactly what `a_at`/`b_at` would read, and the
    // dispatcher's CPU floor uses the same increasing-index accumulation as the loop
    // below, so the answers agree to f64 summation precision.
    //
    // f64 on the GPU is **CUDA-only**: WGSL has no `f64`, so for a non-NVIDIA GPU the
    // dispatcher itself falls back to its own f64 CPU floor (the `caps().wgpu` term just
    // means "an accelerator is present"; the actual f64 GPU kernel is native CUDA-f64).
    // Crucially, a forge error is NEVER propagated out of the solver: on `Err(_)` we fall
    // through to the CPU path below, which is always correct. Sub-threshold or
    // off-accelerator, the unchanged CPU code runs — byte-identical to before.
    // GPU best-path GEMM via the forge — only when it's compiled in (native +
    // wgsl-forge). On wasm32 the forge module doesn't exist; the CPU floor below runs.
    #[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
    {
        use etalon_wgsl_forge::numerical::dispatch::{caps, GEMM_GPU_THRESHOLD};
        use std::borrow::Cow;
        let work = m.saturating_mul(n).saturating_mul(k);
        // Skip caps() on small work — the CUDA probe can panic if libcuda is missing
        // and we do not need it below the GPU threshold.
        if work >= GEMM_GPU_THRESHOLD {
            crate::gpu_dispatch::install_device_policy();
            let caps = caps();
            if caps.cuda || caps.wgpu {
                // op(A): row-major m×k — stored m×k already (No) or k×m (Yes → transpose).
                let a_eff: Cow<[f64]> = match transa {
                    Transpose::No => Cow::Borrowed(a),
                    Transpose::Yes => {
                        let mut t = vec![0.0_f64; m * k];
                        for i in 0..m {
                            for l in 0..k {
                                t[i * k + l] = a[l * m + i];
                            }
                        }
                        Cow::Owned(t)
                    }
                };
                // op(B): row-major k×n — stored k×n already (No) or n×k (Yes → transpose).
                let b_eff: Cow<[f64]> = match transb {
                    Transpose::No => Cow::Borrowed(b),
                    Transpose::Yes => {
                        let mut t = vec![0.0_f64; k * n];
                        for l in 0..k {
                            for j in 0..n {
                                t[l * n + j] = b[j * k + l];
                            }
                        }
                        Cow::Owned(t)
                    }
                };
                // BLAS gemm dims are (m, n, k); the dispatcher takes (m, k, n): op(A) is m×k,
                // op(B) is k×n, C is m×n, so the mapping is gemm(m,n,k) → dispatch(m,k,n).
                if let Ok(product) =
                    etalon_wgsl_forge::numerical::dispatch::gemm_f64(m, k, n, &a_eff, &b_eff)
                {
                    // Apply alpha/beta exactly as the CPU loop would (beta==0 ⇒ c not read).
                    if beta == 0.0 {
                        for (ci, &p) in c.iter_mut().zip(product.iter()) {
                            *ci = alpha * p;
                        }
                    } else {
                        for (ci, &p) in c.iter_mut().zip(product.iter()) {
                            *ci = alpha * p + beta * *ci;
                        }
                    }
                    return Ok(());
                }
                // Forge path was eligible but errored — fall through to the CPU floor.
            }
        }
    }

    gemm_cpu_simd(transa, transb, m, n, k, alpha, a, b, beta, c)
}

/// Scalar `fp_precise` CPU GEMM reference (`C := alpha · op(A) · op(B) + beta · C`, zero-heap).
pub fn gemm_cpu_scalar(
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
    if m.checked_mul(k) != Some(a.len())
        || k.checked_mul(n) != Some(b.len())
        || m.checked_mul(n) != Some(c.len())
    {
        return Err(SolversError::InvalidDimension);
    }
    if m == 0 || n == 0 {
        return Ok(());
    }
    if k == 0 {
        apply_beta_only(m * n, beta, c);
        return Ok(());
    }
    let a_at = |i: usize, l: usize| -> f64 {
        match transa {
            Transpose::No => a[i * k + l],
            Transpose::Yes => a[l * m + i],
        }
    };
    let b_at = |l: usize, j: usize| -> f64 {
        match transb {
            Transpose::No => b[l * n + j],
            Transpose::Yes => b[j * k + l],
        }
    };
    for i in 0..m {
        for j in 0..n {
            let mut s = 0.0;
            for l in 0..k {
                s += a_at(i, l) * b_at(l, j);
            }
            let idx = i * n + j;
            // beta==0 ⇒ hard zero, so c may be uninitialised on entry (BLAS rule).
            c[idx] = if beta == 0.0 {
                alpha * s
            } else {
                alpha * s + beta * c[idx]
            };
        }
    }
    Ok(())
}

#[inline]
fn apply_beta_only(len: usize, beta: f64, c: &mut [f64]) {
    if beta == 0.0 {
        c[..len].fill(0.0);
    } else {
        for v in c[..len].iter_mut() {
            *v *= beta;
        }
    }
}

/// Register-blocked `4x4` `f64` SIMD CPU GEMM (`C := alpha · op(A) · op(B) + beta · C`, zero-heap).
pub fn gemm_cpu_simd(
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
    if m.checked_mul(k) != Some(a.len())
        || k.checked_mul(n) != Some(b.len())
        || m.checked_mul(n) != Some(c.len())
    {
        return Err(SolversError::InvalidDimension);
    }
    if m == 0 || n == 0 {
        return Ok(());
    }
    if k == 0 {
        apply_beta_only(m * n, beta, c);
        return Ok(());
    }

    #[cfg(target_arch = "x86_64")]
    {
        if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
            unsafe {
                gemm_4x4_avx2_fma(transa, transb, m, n, k, alpha, a, b, beta, c);
            }
            return Ok(());
        }
        unsafe {
            gemm_4x4_sse2(transa, transb, m, n, k, alpha, a, b, beta, c);
        }
        return Ok(());
    }

    #[cfg(target_arch = "aarch64")]
    {
        if std::arch::is_aarch64_feature_detected!("neon") {
            unsafe {
                gemm_4x4_neon(transa, transb, m, n, k, alpha, a, b, beta, c);
            }
            return Ok(());
        }
    }

    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    {
        gemm_4x4_wasm(transa, transb, m, n, k, alpha, a, b, beta, c);
        return Ok(());
    }

    #[allow(unreachable_code)]
    gemm_cpu_scalar(transa, transb, m, n, k, alpha, a, b, beta, c)
}

#[cfg(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    all(target_arch = "wasm32", target_feature = "simd128")
))]
#[inline(always)]
fn write_scalar_c(idx: usize, acc: f64, alpha: f64, beta: f64, c: &mut [f64]) {
    c[idx] = if beta == 0.0 {
        alpha * acc
    } else {
        alpha * acc + beta * c[idx]
    };
}

#[cfg(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    all(target_arch = "wasm32", target_feature = "simd128")
))]
#[inline]
fn gemm_scalar_panel_rows(
    transa: Transpose,
    transb: Transpose,
    i_start: usize,
    i_end: usize,
    j_start: usize,
    j_end: usize,
    m: usize,
    n: usize,
    k: usize,
    alpha: f64,
    a: &[f64],
    b: &[f64],
    beta: f64,
    c: &mut [f64],
) {
    let a_at = |i: usize, l: usize| -> f64 {
        match transa {
            Transpose::No => a[i * k + l],
            Transpose::Yes => a[l * m + i],
        }
    };
    let b_at = |l: usize, j: usize| -> f64 {
        match transb {
            Transpose::No => b[l * n + j],
            Transpose::Yes => b[j * k + l],
        }
    };
    for i in i_start..i_end {
        for j in j_start..j_end {
            let mut s = 0.0;
            for l in 0..k {
                s += a_at(i, l) * b_at(l, j);
            }
            write_scalar_c(i * n + j, s, alpha, beta, c);
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn gemm_4x4_avx2_fma(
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
) {
    use core::arch::x86_64::*;

    let alpha_v = _mm256_set1_pd(alpha);
    let beta_v = _mm256_set1_pd(beta);
    let rows4 = m & !3;
    let cols4 = n & !3;

    let mut i0 = 0usize;
    while i0 < rows4 {
        let mut j0 = 0usize;
        while j0 < cols4 {
            let mut c0 = _mm256_setzero_pd();
            let mut c1 = _mm256_setzero_pd();
            let mut c2 = _mm256_setzero_pd();
            let mut c3 = _mm256_setzero_pd();

            match transb {
                Transpose::No => {
                    for l in 0..k {
                        let bv = _mm256_loadu_pd(b.as_ptr().add(l * n + j0));
                        let (a0, a1, a2, a3) = match transa {
                            Transpose::No => (
                                *a.get_unchecked(i0 * k + l),
                                *a.get_unchecked((i0 + 1) * k + l),
                                *a.get_unchecked((i0 + 2) * k + l),
                                *a.get_unchecked((i0 + 3) * k + l),
                            ),
                            Transpose::Yes => {
                                let base = l * m + i0;
                                (
                                    *a.get_unchecked(base),
                                    *a.get_unchecked(base + 1),
                                    *a.get_unchecked(base + 2),
                                    *a.get_unchecked(base + 3),
                                )
                            }
                        };
                        c0 = _mm256_fmadd_pd(_mm256_set1_pd(a0), bv, c0);
                        c1 = _mm256_fmadd_pd(_mm256_set1_pd(a1), bv, c1);
                        c2 = _mm256_fmadd_pd(_mm256_set1_pd(a2), bv, c2);
                        c3 = _mm256_fmadd_pd(_mm256_set1_pd(a3), bv, c3);
                    }
                }
                Transpose::Yes => {
                    let k4 = k & !3;
                    let mut l0 = 0usize;
                    while l0 < k4 {
                        let r0 = _mm256_loadu_pd(b.as_ptr().add(j0 * k + l0));
                        let r1 = _mm256_loadu_pd(b.as_ptr().add((j0 + 1) * k + l0));
                        let r2 = _mm256_loadu_pd(b.as_ptr().add((j0 + 2) * k + l0));
                        let r3 = _mm256_loadu_pd(b.as_ptr().add((j0 + 3) * k + l0));

                        let t0 = _mm256_unpacklo_pd(r0, r1);
                        let t1 = _mm256_unpackhi_pd(r0, r1);
                        let t2 = _mm256_unpacklo_pd(r2, r3);
                        let t3 = _mm256_unpackhi_pd(r2, r3);

                        let b_cols = [
                            _mm256_permute2f128_pd::<0x20>(t0, t2),
                            _mm256_permute2f128_pd::<0x20>(t1, t3),
                            _mm256_permute2f128_pd::<0x31>(t0, t2),
                            _mm256_permute2f128_pd::<0x31>(t1, t3),
                        ];

                        for (dl, &bv) in b_cols.iter().enumerate() {
                            let l = l0 + dl;
                            let (a0, a1, a2, a3) = match transa {
                                Transpose::No => (
                                    *a.get_unchecked(i0 * k + l),
                                    *a.get_unchecked((i0 + 1) * k + l),
                                    *a.get_unchecked((i0 + 2) * k + l),
                                    *a.get_unchecked((i0 + 3) * k + l),
                                ),
                                Transpose::Yes => {
                                    let base = l * m + i0;
                                    (
                                        *a.get_unchecked(base),
                                        *a.get_unchecked(base + 1),
                                        *a.get_unchecked(base + 2),
                                        *a.get_unchecked(base + 3),
                                    )
                                }
                            };
                            c0 = _mm256_fmadd_pd(_mm256_set1_pd(a0), bv, c0);
                            c1 = _mm256_fmadd_pd(_mm256_set1_pd(a1), bv, c1);
                            c2 = _mm256_fmadd_pd(_mm256_set1_pd(a2), bv, c2);
                            c3 = _mm256_fmadd_pd(_mm256_set1_pd(a3), bv, c3);
                        }
                        l0 += 4;
                    }
                    for l in k4..k {
                        let bv = _mm256_set_pd(
                            *b.get_unchecked((j0 + 3) * k + l),
                            *b.get_unchecked((j0 + 2) * k + l),
                            *b.get_unchecked((j0 + 1) * k + l),
                            *b.get_unchecked(j0 * k + l),
                        );
                        let (a0, a1, a2, a3) = match transa {
                            Transpose::No => (
                                *a.get_unchecked(i0 * k + l),
                                *a.get_unchecked((i0 + 1) * k + l),
                                *a.get_unchecked((i0 + 2) * k + l),
                                *a.get_unchecked((i0 + 3) * k + l),
                            ),
                            Transpose::Yes => {
                                let base = l * m + i0;
                                (
                                    *a.get_unchecked(base),
                                    *a.get_unchecked(base + 1),
                                    *a.get_unchecked(base + 2),
                                    *a.get_unchecked(base + 3),
                                )
                            }
                        };
                        c0 = _mm256_fmadd_pd(_mm256_set1_pd(a0), bv, c0);
                        c1 = _mm256_fmadd_pd(_mm256_set1_pd(a1), bv, c1);
                        c2 = _mm256_fmadd_pd(_mm256_set1_pd(a2), bv, c2);
                        c3 = _mm256_fmadd_pd(_mm256_set1_pd(a3), bv, c3);
                    }
                }
            }

            let rows = [c0, c1, c2, c3];
            for (r, &cv) in rows.iter().enumerate() {
                let dst = c.as_mut_ptr().add((i0 + r) * n + j0);
                let out_v = if beta == 0.0 {
                    _mm256_mul_pd(alpha_v, cv)
                } else {
                    let cur = _mm256_loadu_pd(dst);
                    _mm256_fmadd_pd(alpha_v, cv, _mm256_mul_pd(beta_v, cur))
                };
                _mm256_storeu_pd(dst, out_v);
            }
            j0 += 4;
        }
        if cols4 < n {
            gemm_scalar_panel_rows(
                transa,
                transb,
                i0,
                i0 + 4,
                cols4,
                n,
                m,
                n,
                k,
                alpha,
                a,
                b,
                beta,
                c,
            );
        }
        i0 += 4;
    }

    if rows4 < m {
        for i in rows4..m {
            let mut j0 = 0usize;
            while j0 < cols4 {
                let mut cv = _mm256_setzero_pd();
                match transb {
                    Transpose::No => {
                        for l in 0..k {
                            let av = match transa {
                                Transpose::No => *a.get_unchecked(i * k + l),
                                Transpose::Yes => *a.get_unchecked(l * m + i),
                            };
                            let bv = _mm256_loadu_pd(b.as_ptr().add(l * n + j0));
                            cv = _mm256_fmadd_pd(_mm256_set1_pd(av), bv, cv);
                        }
                    }
                    Transpose::Yes => {
                        for l in 0..k {
                            let av = match transa {
                                Transpose::No => *a.get_unchecked(i * k + l),
                                Transpose::Yes => *a.get_unchecked(l * m + i),
                            };
                            let bv = _mm256_set_pd(
                                *b.get_unchecked((j0 + 3) * k + l),
                                *b.get_unchecked((j0 + 2) * k + l),
                                *b.get_unchecked((j0 + 1) * k + l),
                                *b.get_unchecked(j0 * k + l),
                            );
                            cv = _mm256_fmadd_pd(_mm256_set1_pd(av), bv, cv);
                        }
                    }
                }
                let dst = c.as_mut_ptr().add(i * n + j0);
                let out_v = if beta == 0.0 {
                    _mm256_mul_pd(alpha_v, cv)
                } else {
                    let cur = _mm256_loadu_pd(dst);
                    _mm256_fmadd_pd(alpha_v, cv, _mm256_mul_pd(beta_v, cur))
                };
                _mm256_storeu_pd(dst, out_v);
                j0 += 4;
            }
            if cols4 < n {
                gemm_scalar_panel_rows(transa, transb, i, i + 1, cols4, n, m, n, k, alpha, a, b, beta, c);
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn gemm_4x4_sse2(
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
) {
    use core::arch::x86_64::*;

    let alpha_v = _mm_set1_pd(alpha);
    let beta_v = _mm_set1_pd(beta);
    let rows4 = m & !3;
    let cols4 = n & !3;

    let mut i0 = 0usize;
    while i0 < rows4 {
        let mut j0 = 0usize;
        while j0 < cols4 {
            let mut c0_lo = _mm_setzero_pd();
            let mut c0_hi = _mm_setzero_pd();
            let mut c1_lo = _mm_setzero_pd();
            let mut c1_hi = _mm_setzero_pd();
            let mut c2_lo = _mm_setzero_pd();
            let mut c2_hi = _mm_setzero_pd();
            let mut c3_lo = _mm_setzero_pd();
            let mut c3_hi = _mm_setzero_pd();

            for l in 0..k {
                let (b_lo, b_hi) = match transb {
                    Transpose::No => (
                        _mm_loadu_pd(b.as_ptr().add(l * n + j0)),
                        _mm_loadu_pd(b.as_ptr().add(l * n + j0 + 2)),
                    ),
                    Transpose::Yes => (
                        _mm_set_pd(
                            *b.get_unchecked((j0 + 1) * k + l),
                            *b.get_unchecked(j0 * k + l),
                        ),
                        _mm_set_pd(
                            *b.get_unchecked((j0 + 3) * k + l),
                            *b.get_unchecked((j0 + 2) * k + l),
                        ),
                    ),
                };
                let (a0, a1, a2, a3) = match transa {
                    Transpose::No => (
                        *a.get_unchecked(i0 * k + l),
                        *a.get_unchecked((i0 + 1) * k + l),
                        *a.get_unchecked((i0 + 2) * k + l),
                        *a.get_unchecked((i0 + 3) * k + l),
                    ),
                    Transpose::Yes => {
                        let base = l * m + i0;
                        (
                            *a.get_unchecked(base),
                            *a.get_unchecked(base + 1),
                            *a.get_unchecked(base + 2),
                            *a.get_unchecked(base + 3),
                        )
                    }
                };
                let v0 = _mm_set1_pd(a0);
                let v1 = _mm_set1_pd(a1);
                let v2 = _mm_set1_pd(a2);
                let v3 = _mm_set1_pd(a3);
                c0_lo = _mm_add_pd(c0_lo, _mm_mul_pd(v0, b_lo));
                c0_hi = _mm_add_pd(c0_hi, _mm_mul_pd(v0, b_hi));
                c1_lo = _mm_add_pd(c1_lo, _mm_mul_pd(v1, b_lo));
                c1_hi = _mm_add_pd(c1_hi, _mm_mul_pd(v1, b_hi));
                c2_lo = _mm_add_pd(c2_lo, _mm_mul_pd(v2, b_lo));
                c2_hi = _mm_add_pd(c2_hi, _mm_mul_pd(v2, b_hi));
                c3_lo = _mm_add_pd(c3_lo, _mm_mul_pd(v3, b_lo));
                c3_hi = _mm_add_pd(c3_hi, _mm_mul_pd(v3, b_hi));
            }

            let pairs = [
                (c0_lo, c0_hi),
                (c1_lo, c1_hi),
                (c2_lo, c2_hi),
                (c3_lo, c3_hi),
            ];
            for (r, &(lo, hi)) in pairs.iter().enumerate() {
                let dst = c.as_mut_ptr().add((i0 + r) * n + j0);
                let (out_lo, out_hi) = if beta == 0.0 {
                    (_mm_mul_pd(alpha_v, lo), _mm_mul_pd(alpha_v, hi))
                } else {
                    let cur_lo = _mm_loadu_pd(dst);
                    let cur_hi = _mm_loadu_pd(dst.add(2));
                    (
                        _mm_add_pd(_mm_mul_pd(alpha_v, lo), _mm_mul_pd(beta_v, cur_lo)),
                        _mm_add_pd(_mm_mul_pd(alpha_v, hi), _mm_mul_pd(beta_v, cur_hi)),
                    )
                };
                _mm_storeu_pd(dst, out_lo);
                _mm_storeu_pd(dst.add(2), out_hi);
            }
            j0 += 4;
        }
        if cols4 < n {
            gemm_scalar_panel_rows(
                transa,
                transb,
                i0,
                i0 + 4,
                cols4,
                n,
                m,
                n,
                k,
                alpha,
                a,
                b,
                beta,
                c,
            );
        }
        i0 += 4;
    }

    if rows4 < m {
        let cols2 = n & !1;
        for i in rows4..m {
            let mut j0 = 0usize;
            while j0 < cols2 {
                let mut cv = _mm_setzero_pd();
                for l in 0..k {
                    let av = match transa {
                        Transpose::No => *a.get_unchecked(i * k + l),
                        Transpose::Yes => *a.get_unchecked(l * m + i),
                    };
                    let bv = match transb {
                        Transpose::No => _mm_loadu_pd(b.as_ptr().add(l * n + j0)),
                        Transpose::Yes => _mm_set_pd(
                            *b.get_unchecked((j0 + 1) * k + l),
                            *b.get_unchecked(j0 * k + l),
                        ),
                    };
                    cv = _mm_add_pd(cv, _mm_mul_pd(_mm_set1_pd(av), bv));
                }
                let dst = c.as_mut_ptr().add(i * n + j0);
                let out_v = if beta == 0.0 {
                    _mm_mul_pd(alpha_v, cv)
                } else {
                    let cur = _mm_loadu_pd(dst);
                    _mm_add_pd(_mm_mul_pd(alpha_v, cv), _mm_mul_pd(beta_v, cur))
                };
                _mm_storeu_pd(dst, out_v);
                j0 += 2;
            }
            if cols2 < n {
                gemm_scalar_panel_rows(transa, transb, i, i + 1, cols2, n, m, n, k, alpha, a, b, beta, c);
            }
        }
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn gemm_4x4_neon(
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
) {
    use core::arch::aarch64::*;

    let alpha_v = vdupq_n_f64(alpha);
    let beta_v = vdupq_n_f64(beta);
    let rows4 = m & !3;
    let cols4 = n & !3;

    let mut i0 = 0usize;
    while i0 < rows4 {
        let mut j0 = 0usize;
        while j0 < cols4 {
            let mut c0_lo = vdupq_n_f64(0.0);
            let mut c0_hi = vdupq_n_f64(0.0);
            let mut c1_lo = vdupq_n_f64(0.0);
            let mut c1_hi = vdupq_n_f64(0.0);
            let mut c2_lo = vdupq_n_f64(0.0);
            let mut c2_hi = vdupq_n_f64(0.0);
            let mut c3_lo = vdupq_n_f64(0.0);
            let mut c3_hi = vdupq_n_f64(0.0);

            for l in 0..k {
                let (b_lo, b_hi) = match transb {
                    Transpose::No => (
                        vld1q_f64(b.as_ptr().add(l * n + j0)),
                        vld1q_f64(b.as_ptr().add(l * n + j0 + 2)),
                    ),
                    Transpose::Yes => {
                        let tmp_lo = [*b.get_unchecked(j0 * k + l), *b.get_unchecked((j0 + 1) * k + l)];
                        let tmp_hi = [
                            *b.get_unchecked((j0 + 2) * k + l),
                            *b.get_unchecked((j0 + 3) * k + l),
                        ];
                        (vld1q_f64(tmp_lo.as_ptr()), vld1q_f64(tmp_hi.as_ptr()))
                    }
                };
                let (a0, a1, a2, a3) = match transa {
                    Transpose::No => (
                        *a.get_unchecked(i0 * k + l),
                        *a.get_unchecked((i0 + 1) * k + l),
                        *a.get_unchecked((i0 + 2) * k + l),
                        *a.get_unchecked((i0 + 3) * k + l),
                    ),
                    Transpose::Yes => {
                        let base = l * m + i0;
                        (
                            *a.get_unchecked(base),
                            *a.get_unchecked(base + 1),
                            *a.get_unchecked(base + 2),
                            *a.get_unchecked(base + 3),
                        )
                    }
                };
                let v0 = vdupq_n_f64(a0);
                let v1 = vdupq_n_f64(a1);
                let v2 = vdupq_n_f64(a2);
                let v3 = vdupq_n_f64(a3);
                c0_lo = vfmaq_f64(c0_lo, v0, b_lo);
                c0_hi = vfmaq_f64(c0_hi, v0, b_hi);
                c1_lo = vfmaq_f64(c1_lo, v1, b_lo);
                c1_hi = vfmaq_f64(c1_hi, v1, b_hi);
                c2_lo = vfmaq_f64(c2_lo, v2, b_lo);
                c2_hi = vfmaq_f64(c2_hi, v2, b_hi);
                c3_lo = vfmaq_f64(c3_lo, v3, b_lo);
                c3_hi = vfmaq_f64(c3_hi, v3, b_hi);
            }

            let pairs = [
                (c0_lo, c0_hi),
                (c1_lo, c1_hi),
                (c2_lo, c2_hi),
                (c3_lo, c3_hi),
            ];
            for (r, &(lo, hi)) in pairs.iter().enumerate() {
                let dst = c.as_mut_ptr().add((i0 + r) * n + j0);
                let (out_lo, out_hi) = if beta == 0.0 {
                    (vmulq_f64(alpha_v, lo), vmulq_f64(alpha_v, hi))
                } else {
                    let cur_lo = vld1q_f64(dst);
                    let cur_hi = vld1q_f64(dst.add(2));
                    (
                        vfmaq_f64(vmulq_f64(beta_v, cur_lo), alpha_v, lo),
                        vfmaq_f64(vmulq_f64(beta_v, cur_hi), alpha_v, hi),
                    )
                };
                vst1q_f64(dst, out_lo);
                vst1q_f64(dst.add(2), out_hi);
            }
            j0 += 4;
        }
        if cols4 < n {
            gemm_scalar_panel_rows(
                transa,
                transb,
                i0,
                i0 + 4,
                cols4,
                n,
                m,
                n,
                k,
                alpha,
                a,
                b,
                beta,
                c,
            );
        }
        i0 += 4;
    }

    if rows4 < m {
        let cols2 = n & !1;
        for i in rows4..m {
            let mut j0 = 0usize;
            while j0 < cols2 {
                let mut cv = vdupq_n_f64(0.0);
                for l in 0..k {
                    let av = match transa {
                        Transpose::No => *a.get_unchecked(i * k + l),
                        Transpose::Yes => *a.get_unchecked(l * m + i),
                    };
                    let bv = match transb {
                        Transpose::No => vld1q_f64(b.as_ptr().add(l * n + j0)),
                        Transpose::Yes => {
                            let tmp = [*b.get_unchecked(j0 * k + l), *b.get_unchecked((j0 + 1) * k + l)];
                            vld1q_f64(tmp.as_ptr())
                        }
                    };
                    cv = vfmaq_f64(cv, vdupq_n_f64(av), bv);
                }
                let dst = c.as_mut_ptr().add(i * n + j0);
                let out_v = if beta == 0.0 {
                    vmulq_f64(alpha_v, cv)
                } else {
                    let cur = vld1q_f64(dst);
                    vfmaq_f64(vmulq_f64(beta_v, cur), alpha_v, cv)
                };
                vst1q_f64(dst, out_v);
                j0 += 2;
            }
            if cols2 < n {
                gemm_scalar_panel_rows(transa, transb, i, i + 1, cols2, n, m, n, k, alpha, a, b, beta, c);
            }
        }
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
fn gemm_4x4_wasm(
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
) {
    use core::arch::wasm32::*;

    let alpha_v = f64x2_splat(alpha);
    let beta_v = f64x2_splat(beta);
    let rows4 = m & !3;
    let cols4 = n & !3;

    let mut i0 = 0usize;
    while i0 < rows4 {
        let mut j0 = 0usize;
        while j0 < cols4 {
            let mut c0_lo = f64x2_splat(0.0);
            let mut c0_hi = f64x2_splat(0.0);
            let mut c1_lo = f64x2_splat(0.0);
            let mut c1_hi = f64x2_splat(0.0);
            let mut c2_lo = f64x2_splat(0.0);
            let mut c2_hi = f64x2_splat(0.0);
            let mut c3_lo = f64x2_splat(0.0);
            let mut c3_hi = f64x2_splat(0.0);

            for l in 0..k {
                let (b_lo, b_hi) = match transb {
                    Transpose::No => unsafe {
                        (
                            v128_load(b.as_ptr().add(l * n + j0).cast::<v128>()),
                            v128_load(b.as_ptr().add(l * n + j0 + 2).cast::<v128>()),
                        )
                    },
                    Transpose::Yes => {
                        let lo = [b[j0 * k + l], b[(j0 + 1) * k + l]];
                        let hi = [b[(j0 + 2) * k + l], b[(j0 + 3) * k + l]];
                        unsafe {
                            (
                                v128_load(lo.as_ptr().cast::<v128>()),
                                v128_load(hi.as_ptr().cast::<v128>()),
                            )
                        }
                    }
                };
                let (a0, a1, a2, a3) = match transa {
                    Transpose::No => (
                        a[i0 * k + l],
                        a[(i0 + 1) * k + l],
                        a[(i0 + 2) * k + l],
                        a[(i0 + 3) * k + l],
                    ),
                    Transpose::Yes => {
                        let base = l * m + i0;
                        (a[base], a[base + 1], a[base + 2], a[base + 3])
                    }
                };
                let v0 = f64x2_splat(a0);
                let v1 = f64x2_splat(a1);
                let v2 = f64x2_splat(a2);
                let v3 = f64x2_splat(a3);
                c0_lo = f64x2_add(c0_lo, f64x2_mul(v0, b_lo));
                c0_hi = f64x2_add(c0_hi, f64x2_mul(v0, b_hi));
                c1_lo = f64x2_add(c1_lo, f64x2_mul(v1, b_lo));
                c1_hi = f64x2_add(c1_hi, f64x2_mul(v1, b_hi));
                c2_lo = f64x2_add(c2_lo, f64x2_mul(v2, b_lo));
                c2_hi = f64x2_add(c2_hi, f64x2_mul(v2, b_hi));
                c3_lo = f64x2_add(c3_lo, f64x2_mul(v3, b_lo));
                c3_hi = f64x2_add(c3_hi, f64x2_mul(v3, b_hi));
            }

            let pairs = [
                (c0_lo, c0_hi),
                (c1_lo, c1_hi),
                (c2_lo, c2_hi),
                (c3_lo, c3_hi),
            ];
            for (r, &(lo, hi)) in pairs.iter().enumerate() {
                unsafe {
                    let dst = c.as_mut_ptr().add((i0 + r) * n + j0);
                    let (out_lo, out_hi) = if beta == 0.0 {
                        (f64x2_mul(alpha_v, lo), f64x2_mul(alpha_v, hi))
                    } else {
                        let cur_lo = v128_load(dst.cast::<v128>());
                        let cur_hi = v128_load(dst.add(2).cast::<v128>());
                        (
                            f64x2_add(f64x2_mul(alpha_v, lo), f64x2_mul(beta_v, cur_lo)),
                            f64x2_add(f64x2_mul(alpha_v, hi), f64x2_mul(beta_v, cur_hi)),
                        )
                    };
                    v128_store(dst.cast::<v128>(), out_lo);
                    v128_store(dst.add(2).cast::<v128>(), out_hi);
                }
            }
            j0 += 4;
        }
        if cols4 < n {
            gemm_scalar_panel_rows(
                transa,
                transb,
                i0,
                i0 + 4,
                cols4,
                n,
                m,
                n,
                k,
                alpha,
                a,
                b,
                beta,
                c,
            );
        }
        i0 += 4;
    }

    if rows4 < m {
        let cols2 = n & !1;
        for i in rows4..m {
            let mut j0 = 0usize;
            while j0 < cols2 {
                let mut cv = f64x2_splat(0.0);
                for l in 0..k {
                    let av = match transa {
                        Transpose::No => a[i * k + l],
                        Transpose::Yes => a[l * m + i],
                    };
                    let bv = match transb {
                        Transpose::No => unsafe {
                            v128_load(b.as_ptr().add(l * n + j0).cast::<v128>())
                        },
                        Transpose::Yes => {
                            let tmp = [b[j0 * k + l], b[(j0 + 1) * k + l]];
                            unsafe { v128_load(tmp.as_ptr().cast::<v128>()) }
                        }
                    };
                    cv = f64x2_add(cv, f64x2_mul(f64x2_splat(av), bv));
                }
                unsafe {
                    let dst = c.as_mut_ptr().add(i * n + j0);
                    let out_v = if beta == 0.0 {
                        f64x2_mul(alpha_v, cv)
                    } else {
                        let cur = v128_load(dst.cast::<v128>());
                        f64x2_add(f64x2_mul(alpha_v, cv), f64x2_mul(beta_v, cur))
                    };
                    v128_store(dst.cast::<v128>(), out_v);
                }
                j0 += 2;
            }
            if cols2 < n {
                gemm_scalar_panel_rows(transa, transb, i, i + 1, cols2, n, m, n, k, alpha, a, b, beta, c);
            }
        }
    }
}

/// Plain product `C := A · B` for `A` (`m×k`), `B` (`k×n`), `C` (`m×n`),
/// all row-major and caller-owned. Thin wrapper over [`gemm`] with
/// `alpha = 1`, `beta = 0` and no transposes.
pub fn matmul(
    m: usize,
    k: usize,
    n: usize,
    a: &[f64],
    b: &[f64],
    c: &mut [f64],
) -> Result<(), SolversError> {
    gemm(Transpose::No, Transpose::No, m, n, k, 1.0, a, b, 0.0, c)
}

/// Matrix–vector product `y := op(A) · x`.
///
/// `op(A)` is `m×n`; `a` holds `op==No ? m×n : n×m` (always `m*n` elements),
/// `x` is length `n`, `y` is length `m` (overwritten). Zero-heap; the dynamic
/// analogue of [`super::Matrix4x4::multiply_vector`], and the shape the GPU
/// `coop_gemv` decode kernel computes per output row.
pub fn matvec(
    transa: Transpose,
    m: usize,
    n: usize,
    a: &[f64],
    x: &[f64],
    y: &mut [f64],
) -> Result<(), SolversError> {
    if a.len() != m * n || x.len() != n || y.len() != m {
        return Err(SolversError::InvalidDimension);
    }

    // ── Best-path-with-CPU-floor offload (additive; behaviour-preserving) ──────────
    //
    // Mirror of the [`gemm`] fast-path above. The forge dispatcher
    // (`wgsl_forge::dispatch::gemv_f64`) computes the *plain* product `y = A·x` only
    // (it has no transpose support), so we only hand off when ALL hold:
    //   1. it IS the plain product — `transa == Transpose::No` — because `gemv_f64`
    //      cannot express `Aᵀ·x`;
    //   2. an accelerator actually exists (`caps().cuda || caps().wgpu`) — so a no-GPU
    //      machine takes the EXACT existing CPU loop below with zero behaviour change;
    //   3. the problem is large enough (`m·n >= GEMM_GPU_THRESHOLD`) to amortise
    //      dispatch/transfer overhead — small GEMVs stay on the CPU.
    //
    // Dimensions map directly: here `A` is m×n (row-major), `x` is length n, `y` is
    // length m — exactly `gemv_f64(m, n, a, x)`'s `y[M] = A[M×N]·x[N]` contract, so no
    // re-mapping is needed (unlike gemm's (m,n,k)→(m,k,n) swap). f64 on the GPU is
    // CUDA-only (WGSL has no f64); on a non-NVIDIA GPU the dispatcher itself falls back
    // to its own f64 CPU floor, whose increasing-`j` summation order matches this loop,
    // so answers agree to f64 summation precision.
    //
    // A forge error is NEVER propagated: on `Err(_)` we fall through to the CPU loop
    // below, which is always correct. Any transpose, sub-threshold size, or
    // off-accelerator run executes the unchanged CPU code — byte-identical to before.
    #[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
    if transa == Transpose::No {
        use etalon_wgsl_forge::numerical::dispatch::{caps, GEMM_GPU_THRESHOLD};
        let work = m.saturating_mul(n);
        if work >= GEMM_GPU_THRESHOLD {
            crate::gpu_dispatch::install_device_policy();
            let caps = caps();
            if caps.cuda || caps.wgpu {
                if let Ok(result) = etalon_wgsl_forge::numerical::dispatch::gemv_f64(m, n, a, x) {
                    y.copy_from_slice(&result);
                    return Ok(());
                }
                // Forge path was eligible but errored — fall through to the CPU floor.
            }
        }
    }

    matvec_cpu_simd(transa, m, n, a, x, y);
    Ok(())
}

fn matvec_cpu_simd(transa: Transpose, m: usize, n: usize, a: &[f64], x: &[f64], y: &mut [f64]) {
    if m == 0 {
        return;
    }
    if n == 0 {
        y.fill(0.0);
        return;
    }
    match transa {
        Transpose::No => {
            for i in 0..m {
                let row = &a[i * n..(i + 1) * n];
                y[i] = dot_f64_simd(row, x);
            }
        }
        Transpose::Yes => {
            y.fill(0.0);
            for j in 0..n {
                let xj = x[j];
                if xj != 0.0 {
                    axpy_f64_simd(xj, &a[j * m..(j + 1) * m], y);
                }
            }
        }
    }
}

#[inline]
const fn flatten_4x4(m: &[[f64; 4]; 4]) -> [f64; 16] {
    [
        m[0][0], m[0][1], m[0][2], m[0][3],
        m[1][0], m[1][1], m[1][2], m[1][3],
        m[2][0], m[2][1], m[2][2], m[2][3],
        m[3][0], m[3][1], m[3][2], m[3][3],
    ]
}

#[inline]
const fn unflatten_4x4(c: &[f64; 16]) -> [[f64; 4]; 4] {
    [
        [c[0], c[1], c[2], c[3]],
        [c[4], c[5], c[6], c[7]],
        [c[8], c[9], c[10], c[11]],
        [c[12], c[13], c[14], c[15]],
    ]
}

/// Scalar `fp_precise` `4x4` `f64` matrix multiply (zero-heap).
#[inline]
pub fn matmul_4x4_f64_scalar(a: &[[f64; 4]; 4], b: &[[f64; 4]; 4]) -> [[f64; 4]; 4] {
    let mut out = [[0.0_f64; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            let mut sum = 0.0;
            for l in 0..4 {
                sum += a[i][l] * b[l][j];
            }
            out[i][j] = sum;
        }
    }
    out
}

/// Register-blocked `4x4` `f64` SIMD matrix multiply (zero-heap).
#[inline]
pub fn matmul_4x4_f64_simd(a: &[[f64; 4]; 4], b: &[[f64; 4]; 4]) -> [[f64; 4]; 4] {
    let a_flat = flatten_4x4(a);
    let b_flat = flatten_4x4(b);
    let mut c_flat = [0.0_f64; 16];
    let _ = gemm_cpu_simd(
        Transpose::No,
        Transpose::No,
        4,
        4,
        4,
        1.0,
        &a_flat,
        &b_flat,
        0.0,
        &mut c_flat,
    );
    unflatten_4x4(&c_flat)
}

#[inline]
pub fn dot_f64_scalar(a: &[f64], b: &[f64]) -> f64 {
    let len = a.len().min(b.len());
    let mut s = 0.0;
    for i in 0..len {
        s += a[i] * b[i];
    }
    s
}

#[inline]
pub fn dot_f64_simd(a: &[f64], b: &[f64]) -> f64 {
    let _len = a.len().min(b.len());
    #[cfg(target_arch = "x86_64")]
    {
        if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
            return unsafe { dot_f64_avx2_fma(a, b, _len) };
        }
        return unsafe { dot_f64_sse2(a, b, _len) };
    }
    #[cfg(target_arch = "aarch64")]
    {
        if std::arch::is_aarch64_feature_detected!("neon") {
            return unsafe { dot_f64_neon(a, b, _len) };
        }
    }
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    {
        return dot_f64_wasm(a, b, _len);
    }
    #[allow(unreachable_code)]
    dot_f64_scalar(a, b)
}

#[inline]
pub fn axpy_f64_scalar(alpha: f64, x: &[f64], y: &mut [f64]) {
    let len = x.len().min(y.len());
    for i in 0..len {
        y[i] += alpha * x[i];
    }
}

#[inline]
pub fn axpy_f64_simd(alpha: f64, x: &[f64], y: &mut [f64]) {
    let _len = x.len().min(y.len());
    #[cfg(target_arch = "x86_64")]
    {
        if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
            unsafe { axpy_f64_avx2_fma(alpha, x, y, _len) };
            return;
        }
        unsafe { axpy_f64_sse2(alpha, x, y, _len) };
        return;
    }
    #[cfg(target_arch = "aarch64")]
    {
        if std::arch::is_aarch64_feature_detected!("neon") {
            unsafe { axpy_f64_neon(alpha, x, y, _len) };
            return;
        }
    }
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    {
        axpy_f64_wasm(alpha, x, y, _len);
        return;
    }
    #[allow(unreachable_code)]
    axpy_f64_scalar(alpha, x, y);
}

#[inline]
pub fn add_f64_scalar(a: &[f64], b: &[f64], out: &mut [f64]) {
    let len = a.len().min(b.len()).min(out.len());
    for i in 0..len {
        out[i] = a[i] + b[i];
    }
}

#[inline]
pub fn add_f64_simd(a: &[f64], b: &[f64], out: &mut [f64]) {
    let _len = a.len().min(b.len()).min(out.len());
    #[cfg(target_arch = "x86_64")]
    {
        if std::is_x86_feature_detected!("avx2") {
            unsafe { add_f64_avx2(a, b, out, _len) };
            return;
        }
        unsafe { add_f64_sse2(a, b, out, _len) };
        return;
    }
    #[cfg(target_arch = "aarch64")]
    {
        if std::arch::is_aarch64_feature_detected!("neon") {
            unsafe { add_f64_neon(a, b, out, _len) };
            return;
        }
    }
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    {
        add_f64_wasm(a, b, out, _len);
        return;
    }
    #[allow(unreachable_code)]
    add_f64_scalar(a, b, out);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn dot_f64_avx2_fma(a: &[f64], b: &[f64], len: usize) -> f64 {
    use core::arch::x86_64::*;
    let mut acc = _mm256_setzero_pd();
    let mut i = 0usize;
    while i + 4 <= len {
        let va = _mm256_loadu_pd(a.as_ptr().add(i));
        let vb = _mm256_loadu_pd(b.as_ptr().add(i));
        acc = _mm256_fmadd_pd(va, vb, acc);
        i += 4;
    }
    let mut lanes = [0.0_f64; 4];
    _mm256_storeu_pd(lanes.as_mut_ptr(), acc);
    let mut sum = (lanes[0] + lanes[2]) + (lanes[1] + lanes[3]);
    while i < len {
        sum += a[i] * b[i];
        i += 1;
    }
    sum
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn dot_f64_sse2(a: &[f64], b: &[f64], len: usize) -> f64 {
    use core::arch::x86_64::*;
    let mut acc = _mm_setzero_pd();
    let mut i = 0usize;
    while i + 2 <= len {
        let va = _mm_loadu_pd(a.as_ptr().add(i));
        let vb = _mm_loadu_pd(b.as_ptr().add(i));
        acc = _mm_add_pd(acc, _mm_mul_pd(va, vb));
        i += 2;
    }
    let mut lanes = [0.0_f64; 2];
    _mm_storeu_pd(lanes.as_mut_ptr(), acc);
    let mut sum = lanes[0] + lanes[1];
    while i < len {
        sum += a[i] * b[i];
        i += 1;
    }
    sum
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn axpy_f64_avx2_fma(alpha: f64, x: &[f64], y: &mut [f64], len: usize) {
    use core::arch::x86_64::*;
    let av = _mm256_set1_pd(alpha);
    let mut i = 0usize;
    while i + 4 <= len {
        let vx = _mm256_loadu_pd(x.as_ptr().add(i));
        let vy = _mm256_loadu_pd(y.as_ptr().add(i));
        _mm256_storeu_pd(y.as_mut_ptr().add(i), _mm256_fmadd_pd(av, vx, vy));
        i += 4;
    }
    while i < len {
        y[i] += alpha * x[i];
        i += 1;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn axpy_f64_sse2(alpha: f64, x: &[f64], y: &mut [f64], len: usize) {
    use core::arch::x86_64::*;
    let av = _mm_set1_pd(alpha);
    let mut i = 0usize;
    while i + 2 <= len {
        let vx = _mm_loadu_pd(x.as_ptr().add(i));
        let vy = _mm_loadu_pd(y.as_ptr().add(i));
        _mm_storeu_pd(
            y.as_mut_ptr().add(i),
            _mm_add_pd(vy, _mm_mul_pd(av, vx)),
        );
        i += 2;
    }
    while i < len {
        y[i] += alpha * x[i];
        i += 1;
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn dot_f64_neon(a: &[f64], b: &[f64], len: usize) -> f64 {
    use core::arch::aarch64::*;
    let mut acc = vdupq_n_f64(0.0);
    let mut i = 0usize;
    while i + 2 <= len {
        let va = vld1q_f64(a.as_ptr().add(i));
        let vb = vld1q_f64(b.as_ptr().add(i));
        acc = vfmaq_f64(acc, va, vb);
        i += 2;
    }
    let mut sum = vgetq_lane_f64::<0>(acc) + vgetq_lane_f64::<1>(acc);
    while i < len {
        sum += a[i] * b[i];
        i += 1;
    }
    sum
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn axpy_f64_neon(alpha: f64, x: &[f64], y: &mut [f64], len: usize) {
    use core::arch::aarch64::*;
    let av = vdupq_n_f64(alpha);
    let mut i = 0usize;
    while i + 2 <= len {
        let vx = vld1q_f64(x.as_ptr().add(i));
        let vy = vld1q_f64(y.as_ptr().add(i));
        vst1q_f64(y.as_mut_ptr().add(i), vfmaq_f64(vy, av, vx));
        i += 2;
    }
    while i < len {
        y[i] += alpha * x[i];
        i += 1;
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
fn dot_f64_wasm(a: &[f64], b: &[f64], len: usize) -> f64 {
    use core::arch::wasm32::*;
    let mut acc = f64x2_splat(0.0);
    let mut i = 0usize;
    while i + 2 <= len {
        unsafe {
            let va = v128_load(a.as_ptr().add(i).cast::<v128>());
            let vb = v128_load(b.as_ptr().add(i).cast::<v128>());
            acc = f64x2_add(acc, f64x2_mul(va, vb));
        }
        i += 2;
    }
    let mut sum = f64x2_extract_lane::<0>(acc) + f64x2_extract_lane::<1>(acc);
    while i < len {
        sum += a[i] * b[i];
        i += 1;
    }
    sum
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
fn axpy_f64_wasm(alpha: f64, x: &[f64], y: &mut [f64], len: usize) {
    use core::arch::wasm32::*;
    let av = f64x2_splat(alpha);
    let mut i = 0usize;
    while i + 2 <= len {
        unsafe {
            let vx = v128_load(x.as_ptr().add(i).cast::<v128>());
            let vy = v128_load(y.as_ptr().add(i).cast::<v128>());
            v128_store(
                y.as_mut_ptr().add(i).cast::<v128>(),
                f64x2_add(vy, f64x2_mul(av, vx)),
            );
        }
        i += 2;
    }
    while i < len {
        y[i] += alpha * x[i];
        i += 1;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn add_f64_avx2(a: &[f64], b: &[f64], out: &mut [f64], len: usize) {
    use core::arch::x86_64::*;
    let mut i = 0usize;
    while i + 4 <= len {
        let va = _mm256_loadu_pd(a.as_ptr().add(i));
        let vb = _mm256_loadu_pd(b.as_ptr().add(i));
        _mm256_storeu_pd(out.as_mut_ptr().add(i), _mm256_add_pd(va, vb));
        i += 4;
    }
    while i < len {
        out[i] = a[i] + b[i];
        i += 1;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn add_f64_sse2(a: &[f64], b: &[f64], out: &mut [f64], len: usize) {
    use core::arch::x86_64::*;
    let mut i = 0usize;
    while i + 2 <= len {
        let va = _mm_loadu_pd(a.as_ptr().add(i));
        let vb = _mm_loadu_pd(b.as_ptr().add(i));
        _mm_storeu_pd(out.as_mut_ptr().add(i), _mm_add_pd(va, vb));
        i += 2;
    }
    while i < len {
        out[i] = a[i] + b[i];
        i += 1;
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn add_f64_neon(a: &[f64], b: &[f64], out: &mut [f64], len: usize) {
    use core::arch::aarch64::*;
    let mut i = 0usize;
    while i + 2 <= len {
        let va = vld1q_f64(a.as_ptr().add(i));
        let vb = vld1q_f64(b.as_ptr().add(i));
        vst1q_f64(out.as_mut_ptr().add(i), vaddq_f64(va, vb));
        i += 2;
    }
    while i < len {
        out[i] = a[i] + b[i];
        i += 1;
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
fn add_f64_wasm(a: &[f64], b: &[f64], out: &mut [f64], len: usize) {
    use core::arch::wasm32::*;
    let mut i = 0usize;
    while i + 2 <= len {
        unsafe {
            let va = v128_load(a.as_ptr().add(i).cast::<v128>());
            let vb = v128_load(b.as_ptr().add(i).cast::<v128>());
            v128_store(out.as_mut_ptr().add(i).cast::<v128>(), f64x2_add(va, vb));
        }
        i += 2;
    }
    while i < len {
        out[i] = a[i] + b[i];
        i += 1;
    }
}

/// Transpose the `m×n` row-major matrix `a` into the `n×m` row-major buffer `out`.
/// Caller-owned, zero-heap. `a` is `m*n`, `out` is `n*m`.
pub fn transpose(m: usize, n: usize, a: &[f64], out: &mut [f64]) -> Result<(), SolversError> {
    if a.len() != m * n || out.len() != m * n {
        return Err(SolversError::InvalidDimension);
    }
    for i in 0..m {
        for j in 0..n {
            out[j * m + i] = a[i * n + j];
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: &[f64], b: &[f64]) {
        assert_eq!(a.len(), b.len());
        for i in 0..a.len() {
            assert!((a[i] - b[i]).abs() < 1e-9, "idx {i}: {} != {}", a[i], b[i]);
        }
    }

    #[test]
    fn matmul_rectangular() {
        // A (2×3) · B (3×2) = C (2×2)
        let a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let b = [7.0, 8.0, 9.0, 10.0, 11.0, 12.0];
        let mut c = [0.0; 4];
        matmul(2, 3, 2, &a, &b, &mut c).unwrap();
        // [[1*7+2*9+3*11, 1*8+2*10+3*12],[4*7+5*9+6*11, 4*8+5*10+6*12]]
        approx(&c, &[58.0, 64.0, 139.0, 154.0]);
    }

    #[test]
    fn matmul_identity_is_noop() {
        let a = [1.0, 2.0, 3.0, 4.0];
        let id = [1.0, 0.0, 0.0, 1.0];
        let mut c = [0.0; 4];
        matmul(2, 2, 2, &a, &id, &mut c).unwrap();
        approx(&c, &a);
    }

    #[test]
    fn gemm_alpha_beta_accumulate() {
        // C := 2·A·B + 3·C
        let a = [1.0, 2.0, 3.0, 4.0];
        let b = [1.0, 0.0, 0.0, 1.0];
        let mut c = [1.0, 1.0, 1.0, 1.0];
        gemm(
            Transpose::No,
            Transpose::No,
            2,
            2,
            2,
            2.0,
            &a,
            &b,
            3.0,
            &mut c,
        )
        .unwrap();
        // 2·A + 3·C0 = 2·[1,2,3,4] + 3·[1,1,1,1]
        approx(&c, &[5.0, 7.0, 9.0, 11.0]);
    }

    #[test]
    fn gemm_beta_zero_ignores_garbage() {
        // beta=0 must not read c (here pre-filled with NaN-ish garbage).
        let a = [1.0, 2.0, 3.0, 4.0];
        let b = [1.0, 0.0, 0.0, 1.0];
        let mut c = [f64::NAN, f64::NAN, f64::NAN, f64::NAN];
        gemm(
            Transpose::No,
            Transpose::No,
            2,
            2,
            2,
            1.0,
            &a,
            &b,
            0.0,
            &mut c,
        )
        .unwrap();
        approx(&c, &a);
    }

    #[test]
    fn gemm_transpose_a_normal_equations() {
        // AᵀA for A (3×2): expect symmetric 2×2. (op(A)=Aᵀ is 2×3, op(A)=A... )
        // m=2, n=2, k=3: C = Aᵀ(2×3) · A(3×2).
        let a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]; // 3×2, row-major
        let mut c = [0.0; 4];
        gemm(
            Transpose::Yes,
            Transpose::No,
            2,
            2,
            3,
            1.0,
            &a,
            &a,
            0.0,
            &mut c,
        )
        .unwrap();
        // AᵀA = [[1+9+25, 2+12+30],[2+12+30, 4+16+36]] = [[35,44],[44,56]]
        approx(&c, &[35.0, 44.0, 44.0, 56.0]);
    }

    #[test]
    fn gemm_transpose_b() {
        // A (2×3) · Bᵀ where B is (2×3) → C (2×2)
        let a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let b = [1.0, 0.0, 1.0, 0.0, 1.0, 0.0]; // 2×3
        let mut c = [0.0; 4];
        gemm(
            Transpose::No,
            Transpose::Yes,
            2,
            2,
            3,
            1.0,
            &a,
            &b,
            0.0,
            &mut c,
        )
        .unwrap();
        // op(B) = Bᵀ (3×2): rows of A dotted with rows of B.
        // C[0][0]=1*1+2*0+3*1=4 ; C[0][1]=1*0+2*1+3*0=2
        // C[1][0]=4*1+5*0+6*1=10; C[1][1]=4*0+5*1+6*0=5
        approx(&c, &[4.0, 2.0, 10.0, 5.0]);
    }

    #[test]
    fn matvec_basic() {
        let a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]; // 2×3
        let x = [1.0, 1.0, 1.0];
        let mut y = [0.0; 2];
        matvec(Transpose::No, 2, 3, &a, &x, &mut y).unwrap();
        approx(&y, &[6.0, 15.0]);
    }

    #[test]
    fn matvec_transposed_matches_dense_transpose() {
        let a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]; // 2×3
        let x = [1.0, 1.0];
        let mut y = [0.0; 3];
        // op(A) = Aᵀ (3×2) · x(2)
        matvec(Transpose::Yes, 3, 2, &a, &x, &mut y).unwrap();
        // Aᵀ rows: [1,4],[2,5],[3,6] dotted with [1,1] = 5,7,9
        approx(&y, &[5.0, 7.0, 9.0]);
    }

    #[test]
    fn transpose_roundtrip() {
        let a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]; // 2×3
        let mut t = [0.0; 6];
        transpose(2, 3, &a, &mut t).unwrap();
        approx(&t, &[1.0, 4.0, 2.0, 5.0, 3.0, 6.0]); // 3×2
        let mut back = [0.0; 6];
        transpose(3, 2, &t, &mut back).unwrap();
        approx(&back, &a);
    }

    #[test]
    fn gemm_via_transpose_equals_matvec() {
        // A·x as a GEMM with n=1 must equal matvec.
        let a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]; // 2×3
        let x = [2.0, 0.0, 1.0];
        let mut y_mv = [0.0; 2];
        matvec(Transpose::No, 2, 3, &a, &x, &mut y_mv).unwrap();
        let mut y_gemm = [0.0; 2];
        gemm(
            Transpose::No,
            Transpose::No,
            2,
            1,
            3,
            1.0,
            &a,
            &x,
            0.0,
            &mut y_gemm,
        )
        .unwrap();
        approx(&y_mv, &y_gemm);
    }

    #[test]
    fn plain_gemm_matches_cpu_above_threshold() {
        // A large plain product (48×48×48 = 110_592 ≥ GEMM_GPU_THRESHOLD) routed
        // through `gemm(No, No, .., 1.0, a, b, 0.0, c)`. On an accelerator box this
        // exercises the forge offload; on CI (no accelerator) it exercises the CPU
        // floor. EITHER WAY the result must equal a SEPARATE pure-CPU triple-loop
        // reference computed inline here, so the test is hermetic and GPU-agnostic.
        const M: usize = 48;
        const K: usize = 48;
        const N: usize = 48;

        // Deterministic data — no RNG, no GPU assumption.
        let mut a = vec![0.0f64; M * K];
        let mut b = vec![0.0f64; K * N];
        for i in 0..M {
            for l in 0..K {
                a[i * K + l] = ((i * 7 + l * 3) % 11) as f64 * 0.25 - 1.0;
            }
        }
        for l in 0..K {
            for j in 0..N {
                b[l * N + j] = ((l * 5 + j * 2) % 13) as f64 * 0.125 - 0.75;
            }
        }

        // Reference: independent triple loop, increasing-k accumulation order.
        let mut reference = vec![0.0f64; M * N];
        for i in 0..M {
            for j in 0..N {
                let mut acc = 0.0f64;
                for l in 0..K {
                    acc += a[i * K + l] * b[l * N + j];
                }
                reference[i * N + j] = acc;
            }
        }

        // Through the wired gemm (plain product → eligible for offload).
        let mut c = vec![0.0f64; M * N];
        gemm(
            Transpose::No,
            Transpose::No,
            M,
            N,
            K,
            1.0,
            &a,
            &b,
            0.0,
            &mut c,
        )
        .unwrap();

        approx(&c, &reference);
    }

    #[test]
    fn plain_gemv_matches_cpu_above_threshold() {
        // A large plain matrix–vector product (m=n=256 → work = 65_536 ≥
        // GEMM_GPU_THRESHOLD=32_768) routed through `matvec(No, ..)`. On an
        // accelerator box this exercises the forge offload (`dispatch::gemv_f64`);
        // on CI (no accelerator) it exercises the CPU floor. EITHER WAY the result
        // must equal a SEPARATE pure-CPU reference computed inline here, so the test
        // is hermetic and GPU-agnostic.
        const M: usize = 256;
        const N: usize = 256;

        // Deterministic data — no RNG, no GPU assumption.
        let mut a = vec![0.0f64; M * N];
        for i in 0..M {
            for j in 0..N {
                a[i * N + j] = ((i * 7 + j * 3) % 11) as f64 * 0.25 - 1.0;
            }
        }
        let mut x = vec![0.0f64; N];
        for (j, xj) in x.iter_mut().enumerate() {
            *xj = ((j * 5) % 13) as f64 * 0.125 - 0.75;
        }

        // Reference: independent dot-product per row, increasing-j accumulation order.
        let mut reference = vec![0.0f64; M];
        for i in 0..M {
            let row = i * N;
            let mut acc = 0.0f64;
            for j in 0..N {
                acc += a[row + j] * x[j];
            }
            reference[i] = acc;
        }

        // Through the wired matvec (plain product → eligible for offload).
        let mut y = vec![0.0f64; M];
        matvec(Transpose::No, M, N, &a, &x, &mut y).unwrap();

        approx(&y, &reference);
    }

    #[test]
    fn transposed_covariance_matches_cpu_above_threshold() {
        // The hot ML op: covariance `Cov = Xᵀ·X` for tall-skinny `X` (n≫p), expressed
        // as `gemm(Transpose::Yes, Transpose::No, p, p, n, 1.0, x, x, 0.0, cov)`. With
        // n=4096, p=8 the work is p·p·n = 262_144 ≥ GEMM_GPU_THRESHOLD, so on an
        // accelerator box this exercises the NEW transpose-materialising offload path;
        // on CI (no accelerator) it exercises the CPU floor. EITHER WAY the result must
        // equal a SEPARATE pure-CPU `XᵀX` reference computed inline here — hermetic,
        // GPU-agnostic, and the regression guard that materialise-then-dispatch equals
        // the index-arithmetic CPU loop.
        const NSAMP: usize = 4096; // k (contraction dim)
        const P: usize = 8; // m == n (feature dim)

        // X is NSAMP×P row-major (stored as op==Yes's k×m). Deterministic, no RNG.
        let mut x = vec![0.0f64; NSAMP * P];
        for r in 0..NSAMP {
            for c in 0..P {
                x[r * P + c] = ((r * 3 + c * 7) % 17) as f64 * 0.125 - 1.0;
            }
        }

        // Reference: Cov[i][j] = Σ_r X[r][i]·X[r][j], increasing-r accumulation.
        let mut reference = vec![0.0f64; P * P];
        for i in 0..P {
            for j in 0..P {
                let mut acc = 0.0f64;
                for r in 0..NSAMP {
                    acc += x[r * P + i] * x[r * P + j];
                }
                reference[i * P + j] = acc;
            }
        }

        // Through the wired gemm: op(A)=Xᵀ (P×NSAMP), op(B)=X (NSAMP×P) → C (P×P).
        let mut cov = vec![0.0f64; P * P];
        gemm(
            Transpose::Yes,
            Transpose::No,
            P,
            P,
            NSAMP,
            1.0,
            &x,
            &x,
            0.0,
            &mut cov,
        )
        .unwrap();

        approx(&cov, &reference);
        // Covariance must be symmetric.
        for i in 0..P {
            for j in 0..P {
                assert!((cov[i * P + j] - cov[j * P + i]).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn scaled_accumulate_transposed_matches_cpu_above_threshold() {
        // Exercises the offload's `alpha`/`beta` combine *together with* a transpose, on
        // the real PCA covariance shape: `C := alpha·(Xᵀ·X) + beta·C0` with
        // alpha=1/(NSAMP−1) (exactly what `pca::fit` passes) and a non-zero beta so the
        // `c`-read branch is hit. Above threshold (P²·NSAMP ≥ GEMM_GPU_THRESHOLD) → on an
        // accelerator this is the materialise→dispatch→combine path; on CI the CPU floor.
        // Either way it must equal the inline reference.
        const NSAMP: usize = 4096;
        const P: usize = 8;
        let alpha = 1.0 / (NSAMP as f64 - 1.0);
        let beta = 0.5;

        let mut x = vec![0.0f64; NSAMP * P];
        for r in 0..NSAMP {
            for c in 0..P {
                x[r * P + c] = ((r * 5 + c * 3) % 13) as f64 * 0.1 - 0.6;
            }
        }
        // Initial C0 — read because beta != 0.
        let mut c = vec![0.0f64; P * P];
        for (i, ci) in c.iter_mut().enumerate() {
            *ci = (i % 5) as f64 * 0.25;
        }
        let c0 = c.clone();

        // Reference: alpha·Σ_r X[r][i]·X[r][j] + beta·C0[i][j].
        let mut reference = vec![0.0f64; P * P];
        for i in 0..P {
            for j in 0..P {
                let mut acc = 0.0f64;
                for r in 0..NSAMP {
                    acc += x[r * P + i] * x[r * P + j];
                }
                reference[i * P + j] = alpha * acc + beta * c0[i * P + j];
            }
        }

        gemm(
            Transpose::Yes,
            Transpose::No,
            P,
            P,
            NSAMP,
            alpha,
            &x,
            &x,
            beta,
            &mut c,
        )
        .unwrap();
        approx(&c, &reference);
    }

    #[test]
    fn rejects_bad_dims() {
        let a = [1.0, 2.0, 3.0, 4.0];
        let b = [1.0, 2.0];
        let mut c = [0.0; 4];
        assert_eq!(
            matmul(2, 2, 2, &a, &b, &mut c),
            Err(SolversError::InvalidDimension)
        );
    }

    #[test]
    fn tiled_4x4_simd_matches_scalar_for_all_transposes_and_tails() {
        let shapes = [
            (1, 1, 1),
            (3, 5, 7),
            (4, 4, 4),
            (5, 7, 9),
            (8, 8, 8),
            (13, 17, 11),
            (16, 16, 16),
        ];
        let transposes = [
            (Transpose::No, Transpose::No),
            (Transpose::Yes, Transpose::No),
            (Transpose::No, Transpose::Yes),
            (Transpose::Yes, Transpose::Yes),
        ];

        for &(m, n, k) in &shapes {
            let a: Vec<f64> = (0..m * k)
                .map(|idx| ((idx * 13 + 3) % 19) as f64 * 0.25 - 2.0)
                .collect();
            let b: Vec<f64> = (0..k * n)
                .map(|idx| ((idx * 7 + 5) % 17) as f64 * 0.125 - 1.0)
                .collect();
            let c_init: Vec<f64> = (0..m * n)
                .map(|idx| ((idx * 11 + 1) % 23) as f64 * 0.5 - 3.0)
                .collect();

            for &(ta, tb) in &transposes {
                for &(alpha, beta) in &[(1.0, 0.0), (1.75, 0.0), (-0.5, 2.25)] {
                    let mut c_simd = if beta == 0.0 {
                        vec![f64::NAN; m * n]
                    } else {
                        c_init.clone()
                    };
                    let mut c_scalar = c_simd.clone();

                    gemm_cpu_simd(ta, tb, m, n, k, alpha, &a, &b, beta, &mut c_simd).unwrap();
                    gemm_cpu_scalar(ta, tb, m, n, k, alpha, &a, &b, beta, &mut c_scalar).unwrap();
                    approx(&c_simd, &c_scalar);

                    #[cfg(target_arch = "x86_64")]
                    unsafe {
                        let mut c_sse2 = if beta == 0.0 {
                            vec![f64::NAN; m * n]
                        } else {
                            c_init.clone()
                        };
                        gemm_4x4_sse2(ta, tb, m, n, k, alpha, &a, &b, beta, &mut c_sse2);
                        approx(&c_sse2, &c_scalar);
                    }
                }
            }
        }
    }

    #[test]
    fn matvec_simd_matches_scalar_tails() {
        for &(m, n) in &[(1, 1), (3, 7), (5, 11), (17, 19)] {
            let a: Vec<f64> = (0..m * n)
                .map(|idx| ((idx * 5 + 1) % 13) as f64 * 0.3 - 1.5)
                .collect();
            let x: Vec<f64> = (0..n)
                .map(|idx| ((idx * 9 + 2) % 11) as f64 * 0.25 - 1.0)
                .collect();
            for &ta in &[Transpose::No, Transpose::Yes] {
                let mut y_simd = vec![0.0_f64; m];
                matvec(ta, m, n, &a, &x, &mut y_simd).unwrap();

                let mut y_ref = vec![0.0_f64; m];
                for i in 0..m {
                    let mut s = 0.0;
                    for j in 0..n {
                        let v = match ta {
                            Transpose::No => a[i * n + j],
                            Transpose::Yes => a[j * m + i],
                        };
                        s += v * x[j];
                    }
                    y_ref[i] = s;
                }
                approx(&y_simd, &y_ref);
            }
        }
    }
}
