//! Acceleration detection and fail-closed numeric kernels (P16.3).
//!
//! Default Vibe eval stays scalar AST. SIMD is used only by the numeric
//! slice kernel when the CPU advertises it. WASM stays sequential and
//! caps a cell cluster at 64.

use crate::bind::AccelerationTier;

/// Native ready-cluster ceiling (P16.2).
pub const CELL_BATCH_NATIVE: usize = 512;
/// WASM sequential chunk (P16.3).
pub const CELL_BATCH_WASM: usize = 64;

/// Cell batch capacity.
pub fn cell_batch_cap() -> usize {
    #[cfg(target_arch = "wasm32")]
    {
        CELL_BATCH_WASM
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        CELL_BATCH_NATIVE
    }
}

/// What the CPU/adapter could run. Not what this eval pass is using.
pub fn detect_available_tier() -> AccelerationTier {
    #[cfg(target_arch = "wasm32")]
    {
        AccelerationTier::ScalarCpu
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        #[cfg(target_arch = "x86_64")]
        if is_x86_feature_detected!("avx512f") {
            return AccelerationTier::VectorSimd512;
        }
        AccelerationTier::ScalarCpu
    }
}

/// Scalar `fp_precise` `out[i] = a[i] + b[i]` over the first `n` elements.
#[inline]
fn add_scalar(a: &[f64], b: &[f64], out: &mut [f64], n: usize) {
    for i in 0..n {
        out[i] = a[i] + b[i];
    }
}

/// Elementwise `out[i] = a[i] + b[i]` with cross-ISA SIMD dispatch (`avx512f`,
/// `avx2`, `sse2` on `x86_64`; NEON on `aarch64`; `simd128` on `wasm32`) and scalar tail.
pub fn add_f64_slices(a: &[f64], b: &[f64], out: &mut [f64]) {
    let n = a.len().min(b.len()).min(out.len());
    #[cfg(all(target_arch = "x86_64", not(target_arch = "wasm32")))]
    {
        if is_x86_feature_detected!("avx512f") {
            unsafe {
                add_avx512(a, b, out, n);
            }
            return;
        }
        if is_x86_feature_detected!("avx2") {
            unsafe {
                add_avx2(a, b, out, n);
            }
            return;
        }
        unsafe {
            add_sse2(a, b, out, n);
        }
        return;
    }
    #[cfg(target_arch = "aarch64")]
    {
        if std::arch::is_aarch64_feature_detected!("neon") {
            unsafe {
                add_neon(a, b, out, n);
            }
            return;
        }
    }
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    {
        add_wasm_simd128(a, b, out, n);
        return;
    }
    #[allow(unreachable_code)]
    add_scalar(a, b, out, n);
}

#[cfg(all(target_arch = "x86_64", not(target_arch = "wasm32")))]
#[target_feature(enable = "avx512f")]
unsafe fn add_avx512(a: &[f64], b: &[f64], out: &mut [f64], n: usize) {
    use std::arch::x86_64::*;
    let mut i = 0;
    while i + 8 <= n {
        let va = _mm512_loadu_pd(a.as_ptr().add(i));
        let vb = _mm512_loadu_pd(b.as_ptr().add(i));
        _mm512_storeu_pd(out.as_mut_ptr().add(i), _mm512_add_pd(va, vb));
        i += 8;
    }
    if i < n {
        add_scalar(&a[i..], &b[i..], &mut out[i..], n - i);
    }
}

#[cfg(all(target_arch = "x86_64", not(target_arch = "wasm32")))]
#[target_feature(enable = "avx2")]
unsafe fn add_avx2(a: &[f64], b: &[f64], out: &mut [f64], n: usize) {
    use std::arch::x86_64::*;
    let mut i = 0;
    while i + 4 <= n {
        let va = _mm256_loadu_pd(a.as_ptr().add(i));
        let vb = _mm256_loadu_pd(b.as_ptr().add(i));
        _mm256_storeu_pd(out.as_mut_ptr().add(i), _mm256_add_pd(va, vb));
        i += 4;
    }
    if i < n {
        add_scalar(&a[i..], &b[i..], &mut out[i..], n - i);
    }
}

#[cfg(all(target_arch = "x86_64", not(target_arch = "wasm32")))]
#[target_feature(enable = "sse2")]
unsafe fn add_sse2(a: &[f64], b: &[f64], out: &mut [f64], n: usize) {
    use std::arch::x86_64::*;
    let mut i = 0;
    while i + 2 <= n {
        let va = _mm_loadu_pd(a.as_ptr().add(i));
        let vb = _mm_loadu_pd(b.as_ptr().add(i));
        _mm_storeu_pd(out.as_mut_ptr().add(i), _mm_add_pd(va, vb));
        i += 2;
    }
    if i < n {
        add_scalar(&a[i..], &b[i..], &mut out[i..], n - i);
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn add_neon(a: &[f64], b: &[f64], out: &mut [f64], n: usize) {
    use std::arch::aarch64::*;
    let mut i = 0;
    while i + 2 <= n {
        let va = vld1q_f64(a.as_ptr().add(i));
        let vb = vld1q_f64(b.as_ptr().add(i));
        vst1q_f64(out.as_mut_ptr().add(i), vaddq_f64(va, vb));
        i += 2;
    }
    if i < n {
        add_scalar(&a[i..], &b[i..], &mut out[i..], n - i);
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
fn add_wasm_simd128(a: &[f64], b: &[f64], out: &mut [f64], n: usize) {
    use std::arch::wasm32::*;
    let mut i = 0;
    while i + 2 <= n {
        unsafe {
            let va = v128_load(a.as_ptr().add(i).cast::<v128>());
            let vb = v128_load(b.as_ptr().add(i).cast::<v128>());
            v128_store(out.as_mut_ptr().add(i).cast::<v128>(), f64x2_add(va, vb));
        }
        i += 2;
    }
    if i < n {
        add_scalar(&a[i..], &b[i..], &mut out[i..], n - i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_or_native_cap_is_bounded() {
        let cap = cell_batch_cap();
        assert!(cap == CELL_BATCH_NATIVE || cap == CELL_BATCH_WASM);
        assert!(cap <= CELL_BATCH_NATIVE);
    }

    #[test]
    fn scalar_add_matches_manual() {
        let a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
        let b = [0.5; 9];
        let mut out = [0.0; 9];
        add_f64_slices(&a, &b, &mut out);
        for i in 0..9 {
            assert!((out[i] - (a[i] + b[i])).abs() < 1e-12);
        }
    }

    #[test]
    fn wasm_never_advertises_simd() {
        #[cfg(target_arch = "wasm32")]
        assert_eq!(detect_available_tier(), AccelerationTier::ScalarCpu);
    }

    #[test]
    fn add_f64_slices_matches_scalar_all_lengths_and_lanes() {
        for len in [0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 65] {
            let a: Vec<f64> = (0..len)
                .map(|idx| (idx as f64) * 0.375 - 12.25)
                .collect();
            let b: Vec<f64> = (0..len)
                .map(|idx| ((idx * 5) as f64) * 0.125 + 3.5)
                .collect();

            let mut expected = vec![0.0_f64; len];
            add_scalar(&a, &b, &mut expected, len);

            let mut actual = vec![0.0_f64; len];
            add_f64_slices(&a, &b, &mut actual);
            assert_eq!(actual, expected, "dispatch parity failed at len={len}");

            #[cfg(all(target_arch = "x86_64", not(target_arch = "wasm32")))]
            {
                let mut sse = vec![0.0_f64; len];
                unsafe { add_sse2(&a, &b, &mut sse, len) };
                assert_eq!(sse, expected, "SSE2 parity failed at len={len}");

                if is_x86_feature_detected!("avx2") {
                    let mut avx = vec![0.0_f64; len];
                    unsafe { add_avx2(&a, &b, &mut avx, len) };
                    assert_eq!(avx, expected, "AVX2 parity failed at len={len}");
                }
                if is_x86_feature_detected!("avx512f") {
                    let mut avx512 = vec![0.0_f64; len];
                    unsafe { add_avx512(&a, &b, &mut avx512, len) };
                    assert_eq!(avx512, expected, "AVX-512 parity failed at len={len}");
                }
            }

            #[cfg(target_arch = "aarch64")]
            if std::arch::is_aarch64_feature_detected!("neon") {
                let mut neon = vec![0.0_f64; len];
                unsafe { add_neon(&a, &b, &mut neon, len) };
                assert_eq!(neon, expected, "NEON parity failed at len={len}");
            }

            #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
            {
                let mut wasm = vec![0.0_f64; len];
                add_wasm_simd128(&a, &b, &mut wasm, len);
                assert_eq!(wasm, expected, "wasm32 simd128 parity failed at len={len}");
            }
        }
    }
}
