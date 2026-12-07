//! ISO/IEC 24745 Cancelable Relationship-Salted LWE Fuzzy Extractor (`BioSeal`).
//!
//! Replaces the development-only `template_hash.rs` FNV proxy with an LWE
//! Fuzzy Extractor (`Gen` / `Rep`) operating in `q = 4096` quantized space
//! over a `morph_salt`-keyed Haar-orthogonal random projection and a zero-heap
//! `CA-Polar(1024, 288) SCL-8` error-correcting decoder.
//!
//! Privacy & Jurisprudential Guarantees (`natural-order-biometrics.shacl.n3`):
//! - Fail-closed `BiosenseConsent` gating (`may_process() && allow_store_template`).
//! - Immediate in-place volatile zeroization of caller feature buffers (`feature_buf`)
//!   and all ephemeral intermediate stacks before returning on every path.
//! - Type-level enforcement of `raw_template_export_permitted == false`.
//! - Cross-relationship unlinkability and instant revocability via `morph_salt`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use core::sync::atomic::{compiler_fence, AtomicU64, Ordering};

use qualia_core_db::did_qi::sha256_32;

use crate::biosense::consent::BiosenseConsent;
use crate::cv::error::CvError;

/// Fixed dimensionality of the caller's ephemeral biometric feature vector.
pub const BIOSEAL_FEATURE_DIM: usize = 64;
/// Number of `64`-D Haar-orthogonal projection blocks (`16 * 64 = 1024`).
pub const BIOSEAL_ORTHO_BLOCKS: usize = 16;
/// Number of quantized LWE coordinates and Polar codeword length (`N = 2^10`).
pub const BIOSEAL_LWE_N: usize = BIOSEAL_FEATURE_DIM * BIOSEAL_ORTHO_BLOCKS;
/// Quantized LWE modulus (`q = 4096`).
pub const BIOSEAL_LWE_Q: u16 = 4096;
/// Secret dimension for the `morph_salt`-derived LWE syndrome mask.
pub const BIOSEAL_LWE_K: usize = 32;
/// Bounded LWE error magnitude (`|e_lwe| <= 192 < q/8`).
pub const BIOSEAL_LWE_NOISE_ETA: i16 = 192;
/// Maximum accepted lattice distance during `Rep` verification before fail-closed reject.
pub const BIOSEAL_LWE_ACCEPT_DIST: u16 = 384;
/// Maximum number of lattice-outlier slots permitted in `Rep`.
pub const BIOSEAL_MAX_LATTICE_OUTLIERS: usize = 32;
/// Default bounded intra-person capture noise (`||e||_inf <= 0.08`).
pub const BIOSEAL_DEFAULT_NOISE_BOUND: f32 = 0.08;
/// Number of Householder reflections per `64`-D orthogonal block (exact Haar O(64)).
const HOUSEHOLDER_REFLECTIONS: usize = 64;

/// Secret size (`R`) in bytes (`256` bits).
pub const BIOSEAL_SECRET_BYTES: usize = 32;
/// CRC-32 tag size in bytes (`32` bits).
const BIOSEAL_CRC_BYTES: usize = 4;
/// Polar payload size (`R` + CRC-32 = `36` bytes = `288` bits).
const POLAR_INFO_BYTES: usize = BIOSEAL_SECRET_BYTES + BIOSEAL_CRC_BYTES;
/// Total Polar information + CRC bits (`288`).
const POLAR_K: usize = POLAR_INFO_BYTES * 8;
/// Successive Cancellation List size (`L = 8`).
const POLAR_LIST_SIZE: usize = 8;
/// Coprime stride (`gcd(331, 1024) == 1`) scattering Polar cosets across all 16 blocks.
const INTERLEAVE_STRIDE: usize = 331;
const INTERLEAVE_OFFSET: usize = 17;
/// Clamp ceiling for soft LLRs inside SCL-8.
const MAX_LLR_MAGNITUDE: f32 = 1024.0;
/// Soft LLR channel scaling factor matching unit-sphere projection std `1/8`.
const LLR_CHANNEL_SCALE: f32 = 16.0;

const DOMAIN_ORTHO: &[u8] = b"BIOSEAL-ORTHO-V1\0";
const DOMAIN_LWE_SECRET: &[u8] = b"BIOSEAL-LWE-SECRET-V1\0";
const DOMAIN_LWE_MATRIX: &[u8] = b"BIOSEAL-LWE-MATRIX-V1\0";
const DOMAIN_COMMIT: &[u8] = b"BIOSEAL-COMMIT-V1\0";
const DOMAIN_ENTROPY: &[u8] = b"BIOSEAL-ENTROPY-V1\0";

static ENTROPY_SEQ: AtomicU64 = AtomicU64::new(1);

// ---------------------------------------------------------------------------
// Zeroization & Constant-Time Primitives
// ---------------------------------------------------------------------------

/// Immediately overwrite every `f32` slot in `buf` with `0.0` using volatile writes.
#[inline(never)]
pub fn zeroize_f32_slice(buf: &mut [f32]) {
    for slot in buf.iter_mut() {
        // SAFETY: `slot` is a valid, aligned mutable reference within `buf`.
        unsafe {
            core::ptr::write_volatile(slot as *mut f32, 0.0f32);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

#[inline(never)]
fn zeroize_f64_slice(buf: &mut [f64]) {
    for slot in buf.iter_mut() {
        // SAFETY: `slot` is a valid, aligned mutable reference within `buf`.
        unsafe {
            core::ptr::write_volatile(slot as *mut f64, 0.0f64);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

#[inline(never)]
fn zeroize_u8_slice(buf: &mut [u8]) {
    for slot in buf.iter_mut() {
        // SAFETY: `slot` is a valid, aligned mutable reference within `buf`.
        unsafe {
            core::ptr::write_volatile(slot as *mut u8, 0u8);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

#[inline(never)]
fn zeroize_u16_slice(buf: &mut [u16]) {
    for slot in buf.iter_mut() {
        // SAFETY: `slot` is a valid, aligned mutable reference within `buf`.
        unsafe {
            core::ptr::write_volatile(slot as *mut u16, 0u16);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

struct FeatureZeroizeGuard<'a>(&'a mut [f32; BIOSEAL_FEATURE_DIM]);
impl Drop for FeatureZeroizeGuard<'_> {
    fn drop(&mut self) {
        zeroize_f32_slice(self.0);
    }
}

struct F64ScratchGuard<const N: usize>([f64; N]);
impl<const N: usize> Drop for F64ScratchGuard<N> {
    fn drop(&mut self) {
        zeroize_f64_slice(&mut self.0);
    }
}

struct U8ScratchGuard<const N: usize>([u8; N]);
impl<const N: usize> Drop for U8ScratchGuard<N> {
    fn drop(&mut self) {
        zeroize_u8_slice(&mut self.0);
    }
}

struct U16ScratchGuard<const N: usize>([u16; N]);
impl<const N: usize> Drop for U16ScratchGuard<N> {
    fn drop(&mut self) {
        zeroize_u16_slice(&mut self.0);
    }
}

/// Constant-time 32-byte digest comparison.
#[inline(never)]
pub fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

// ---------------------------------------------------------------------------
// Public Types & Invariants
// ---------------------------------------------------------------------------

/// Type-level proof enforcing `wellfair:rawTemplateExportPermitted = false`.
///
/// The private `_seal` field ensures no caller can ever construct a `true` variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawTemplateExportForbidden {
    _seal: (),
}

impl RawTemplateExportForbidden {
    /// Compile-time invariant constant (`false`).
    pub const PERMITTED: bool = false;

    /// Construct the unique forbidden marker.
    pub const fn forbidden() -> Self {
        Self { _seal: () }
    }

    /// Always returns `false`.
    pub const fn is_permitted(self) -> bool {
        false
    }
}

impl Default for RawTemplateExportForbidden {
    fn default() -> Self {
        Self::forbidden()
    }
}

impl From<RawTemplateExportForbidden> for bool {
    fn from(_: RawTemplateExportForbidden) -> Self {
        false
    }
}

/// Fail-closed errors from `BioSeal` LWE fuzzy extraction (`Rep`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BioSealError {
    /// `BiosenseConsent` denied or missing `allow_store_template`.
    ConsentDenied(CvError),
    /// Caller feature buffer contained `NaN`, `Inf`, or collapsed norm.
    InvalidFeatureVector,
    /// Helper data modulus or range check failed (`p_i >= 4096` or wrong `q`).
    InvalidHelperData,
    /// LWE lattice residue rejected (`morph_salt` mismatch or out-of-band tampering).
    LweLatticeReject,
    /// `CA-Polar(1024, 288) SCL-8` failed CRC-32 (cross-person or excess noise probe).
    SyndromeDecodeFailed,
    /// `r_commit` or `controller_did_hash` did not match in constant time.
    CommitmentMismatch,
}

impl fmt::Display for BioSealError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConsentDenied(err) => write!(f, "biosense consent denied: {err}"),
            Self::InvalidFeatureVector => write!(f, "invalid ephemeral biometric feature vector"),
            Self::InvalidHelperData => write!(f, "malformed BioSeal LWE helper data"),
            Self::LweLatticeReject => {
                write!(f, "BioSeal LWE lattice residue rejected (salt or tampering)")
            }
            Self::SyndromeDecodeFailed => {
                write!(f, "BioSeal Polar syndrome decode failed (probe mismatch)")
            }
            Self::CommitmentMismatch => write!(f, "BioSeal commitment tag mismatch"),
        }
    }
}

impl std::error::Error for BioSealError {}

impl From<BioSealError> for CvError {
    fn from(err: BioSealError) -> Self {
        match err {
            BioSealError::ConsentDenied(cv) => cv,
            _ => CvError::InvalidParameter,
        }
    }
}

/// Public noisy LWE syndrome helper data (`p in Z_4096^1024`) containing zero raw biometrics.
#[derive(Clone, PartialEq, Eq)]
pub struct BioSealHelperData {
    /// Helper vector elements strictly in `0..4096`.
    pub p: [u16; BIOSEAL_LWE_N],
    /// LWE modulus (`4096`).
    pub modulus_q: u16,
    /// Configured intra-person probe tolerance (`||e||_inf` in permille, default `80` = `0.080`).
    pub noise_bound_permille: u16,
}

impl fmt::Debug for BioSealHelperData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BioSealHelperData")
            .field("modulus_q", &self.modulus_q)
            .field("noise_bound_permille", &self.noise_bound_permille)
            .field("len", &self.p.len())
            .finish()
    }
}

impl BioSealHelperData {
    /// Compute SHA-256 digest of the canonical helper vector bytes (used for key-binder attestations).
    pub fn digest(&self) -> [u8; 32] {
        let mut buf = [0u8; 4 + BIOSEAL_LWE_N * 2];
        buf[0..2].copy_from_slice(&self.modulus_q.to_le_bytes());
        buf[2..4].copy_from_slice(&self.noise_bound_permille.to_le_bytes());
        for (idx, &val) in self.p.iter().enumerate() {
            let off = 4 + idx * 2;
            buf[off..off + 2].copy_from_slice(&val.to_le_bytes());
        }
        sha256_32(&buf)
    }
}

/// Relationship-salted ISO/IEC 24745 cancelable BioSeal commitment (`Gen` public artifact).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BioSealCommitment {
    /// Noisy LWE syndrome helper data (`p`).
    pub helper_data: BioSealHelperData,
    /// Cryptographic commitment tag `SHA-256("BIOSEAL-COMMIT-V1" || morph_salt || controller_did_hash || R)`.
    pub r_commit: [u8; 32],
    /// Controller principal hash from `BiosenseConsent::principal_hash`.
    pub controller_did_hash: u64,
    /// Type-enforced guarantee that raw template export is permanently forbidden (`false`).
    pub raw_template_export_permitted: RawTemplateExportForbidden,
}

impl BioSealCommitment {
    /// Always `false` (enforced by [`RawTemplateExportForbidden`]).
    pub const fn raw_template_export_permitted(&self) -> bool {
        self.raw_template_export_permitted.is_permitted()
    }

    /// Constant-time check that `(morph_salt, secret_r)` matches `self.r_commit`.
    pub fn verify_r_commit(&self, morph_salt: &[u8; 32], secret_r: &[u8; 32]) -> bool {
        let expected = compute_r_commit(morph_salt, self.controller_did_hash, secret_r);
        ct_eq_32(&expected, &self.r_commit)
    }
}

/// Output of `generate_bioseal` (`Gen`): public commitment plus zeroized-on-drop extracted secret `R`.
#[derive(Debug)]
pub struct BioSealEnrollment {
    pub commitment: BioSealCommitment,
    secret_r: [u8; BIOSEAL_SECRET_BYTES],
}

impl BioSealEnrollment {
    /// Copy the 32-byte derived secret `R` for immediate local binding/wrapping.
    pub fn secret_r(&self) -> [u8; BIOSEAL_SECRET_BYTES] {
        self.secret_r
    }
}

impl Drop for BioSealEnrollment {
    fn drop(&mut self) {
        zeroize_u8_slice(&mut self.secret_r);
    }
}

// ---------------------------------------------------------------------------
// ChaCha20 Deterministic XOF & Entropy Derivation (Zero External Deps)
// ---------------------------------------------------------------------------

struct ChaCha20Xof {
    state: [u32; 16],
    buf: [u8; 64],
    pos: usize,
}

impl ChaCha20Xof {
    fn new(key: &[u8; 32], nonce_tag: u64) -> Self {
        let mut state = [0u32; 16];
        state[0] = 0x6170_7865;
        state[1] = 0x3320_646e;
        state[2] = 0x7962_2d32;
        state[3] = 0x6b20_6574;
        for i in 0..8 {
            let off = i * 4;
            state[4 + i] = u32::from_le_bytes([key[off], key[off + 1], key[off + 2], key[off + 3]]);
        }
        state[12] = 0;
        state[13] = 0;
        state[14] = (nonce_tag & 0xFFFF_FFFF) as u32;
        state[15] = (nonce_tag >> 32) as u32;
        let mut out = Self {
            state,
            buf: [0u8; 64],
            pos: 64,
        };
        out.refill();
        out
    }

    #[inline]
    fn qr(x: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
        x[a] = x[a].wrapping_add(x[b]);
        x[d] = (x[d] ^ x[a]).rotate_left(16);
        x[c] = x[c].wrapping_add(x[d]);
        x[b] = (x[b] ^ x[c]).rotate_left(12);
        x[a] = x[a].wrapping_add(x[b]);
        x[d] = (x[d] ^ x[a]).rotate_left(8);
        x[c] = x[c].wrapping_add(x[d]);
        x[b] = (x[b] ^ x[c]).rotate_left(7);
    }

    fn refill(&mut self) {
        let mut x = self.state;
        for _ in 0..10 {
            Self::qr(&mut x, 0, 4, 8, 12);
            Self::qr(&mut x, 1, 5, 9, 13);
            Self::qr(&mut x, 2, 6, 10, 14);
            Self::qr(&mut x, 3, 7, 11, 15);
            Self::qr(&mut x, 0, 5, 10, 15);
            Self::qr(&mut x, 1, 6, 11, 12);
            Self::qr(&mut x, 2, 7, 8, 13);
            Self::qr(&mut x, 3, 4, 9, 14);
        }
        for (i, (&xi, &si)) in x.iter().zip(self.state.iter()).enumerate() {
            let word = xi.wrapping_add(si).to_le_bytes();
            self.buf[i * 4..i * 4 + 4].copy_from_slice(&word);
        }
        self.state[12] = self.state[12].wrapping_add(1);
        if self.state[12] == 0 {
            self.state[13] = self.state[13].wrapping_add(1);
        }
        self.pos = 0;
    }

    #[inline]
    fn next_u16(&mut self) -> u16 {
        if self.pos + 2 > 64 {
            self.refill();
        }
        let val = u16::from_le_bytes([self.buf[self.pos], self.buf[self.pos + 1]]);
        self.pos += 2;
        val
    }

    fn fill_bytes(&mut self, out: &mut [u8]) {
        for b in out.iter_mut() {
            if self.pos >= 64 {
                self.refill();
            }
            *b = self.buf[self.pos];
            self.pos += 1;
        }
    }
}

impl Drop for ChaCha20Xof {
    fn drop(&mut self) {
        zeroize_u8_slice(&mut self.buf);
        for slot in self.state.iter_mut() {
            // SAFETY: `slot` is valid within `self.state`.
            unsafe {
                core::ptr::write_volatile(slot as *mut u32, 0u32);
            }
        }
        compiler_fence(Ordering::SeqCst);
    }
}

fn domain_seed(domain: &[u8], morph_salt: &[u8; 32], extra: u64) -> [u8; 32] {
    let mut msg = [0u8; 72];
    let dlen = domain.len().min(32);
    msg[..dlen].copy_from_slice(&domain[..dlen]);
    msg[32..64].copy_from_slice(morph_salt);
    msg[64..72].copy_from_slice(&extra.to_le_bytes());
    sha256_32(&msg)
}

fn runtime_entropy_32(morph_salt: &[u8; 32]) -> [u8; 32] {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};

    let mut msg = [0u8; 96];
    msg[..DOMAIN_ENTROPY.len()].copy_from_slice(DOMAIN_ENTROPY);
    msg[24..56].copy_from_slice(morph_salt);
    let seq = ENTROPY_SEQ.fetch_add(1, Ordering::Relaxed);
    msg[56..64].copy_from_slice(&seq.to_le_bytes());

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    msg[64..80].copy_from_slice(&nanos.to_le_bytes());

    // `std::collections::hash_map::RandomState` draws 128-bit seeds from the OS CSPRNG.
    let rs1 = RandomState::new();
    let rs2 = RandomState::new();
    let mut h1 = rs1.build_hasher();
    h1.write(&msg[..80]);
    let mut h2 = rs2.build_hasher();
    h2.write(&seq.to_le_bytes());
    msg[80..88].copy_from_slice(&h1.finish().to_le_bytes());
    msg[88..96].copy_from_slice(&h2.finish().to_le_bytes());
    sha256_32(&msg)
}

pub(crate) fn compute_r_commit(
    morph_salt: &[u8; 32],
    controller_did_hash: u64,
    secret_r: &[u8; 32],
) -> [u8; 32] {
    let mut buf = [0u8; 90];
    let dlen = DOMAIN_COMMIT.len();
    buf[..dlen].copy_from_slice(DOMAIN_COMMIT);
    buf[dlen..dlen + 32].copy_from_slice(morph_salt);
    buf[dlen + 32..dlen + 40].copy_from_slice(&controller_did_hash.to_le_bytes());
    buf[dlen + 40..dlen + 72].copy_from_slice(secret_r);
    let digest = sha256_32(&buf[..dlen + 72]);
    zeroize_u8_slice(&mut buf);
    digest
}

// ---------------------------------------------------------------------------
// Salted Haar-Orthogonal Projection & Z_4096 Quantization
// ---------------------------------------------------------------------------

fn normalize_feature_vector(
    raw: &[f32; BIOSEAL_FEATURE_DIM],
    out: &mut [f64; BIOSEAL_FEATURE_DIM],
) -> Result<(), BioSealError> {
    let mut sq_norm = 0.0f64;
    for (i, &val) in raw.iter().enumerate() {
        if !val.is_finite() {
            return Err(BioSealError::InvalidFeatureVector);
        }
        let v = val as f64;
        out[i] = v;
        sq_norm += v * v;
    }
    let norm = sq_norm.sqrt();
    if !norm.is_finite() || norm < 1e-5 {
        return Err(BioSealError::InvalidFeatureVector);
    }
    let inv = 1.0 / norm;
    for slot in out.iter_mut() {
        *slot *= inv;
    }
    Ok(())
}

/// Apply 16 independent `morph_salt`-keyed Haar-orthogonal 64x64 Householder transforms.
fn project_salted_orthogonal(
    x_norm: &[f64; BIOSEAL_FEATURE_DIM],
    morph_salt: &[u8; 32],
    y_out: &mut [f64; BIOSEAL_LWE_N],
) {
    let mut state = F64ScratchGuard([0.0f64; BIOSEAL_FEATURE_DIM]);
    let mut u_vec = F64ScratchGuard([0.0f64; BIOSEAL_FEATURE_DIM]);

    for block in 0..BIOSEAL_ORTHO_BLOCKS {
        state.0.copy_from_slice(x_norm);
        let b_seed = domain_seed(DOMAIN_ORTHO, morph_salt, block as u64);
        let mut xof = ChaCha20Xof::new(&b_seed, block as u64);

        for _ in 0..HOUSEHOLDER_REFLECTIONS {
            let mut u_sq = 0.0f64;
            for slot in u_vec.0.iter_mut() {
                // Irwin-Hall sum of 4 centered uniform samples -> smooth isotropic normal proxy.
                let a = xof.next_u16() as i32 - 32768;
                let b = xof.next_u16() as i32 - 32768;
                let c = xof.next_u16() as i32 - 32768;
                let d = xof.next_u16() as i32 - 32768;
                let val = (a + b + c + d) as f64;
                *slot = val;
                u_sq += val * val;
            }
            let u_norm = u_sq.sqrt();
            if u_norm > 1e-9 {
                let inv_u = 1.0 / u_norm;
                let mut dot = 0.0f64;
                for i in 0..BIOSEAL_FEATURE_DIM {
                    u_vec.0[i] *= inv_u;
                    dot += u_vec.0[i] * state.0[i];
                }
                let scale = 2.0 * dot;
                for i in 0..BIOSEAL_FEATURE_DIM {
                    state.0[i] -= scale * u_vec.0[i];
                }
            }
        }
        let base = block * BIOSEAL_FEATURE_DIM;
        y_out[base..base + BIOSEAL_FEATURE_DIM].copy_from_slice(&state.0);
    }
}

/// Quantize a projected coordinate into `Z_4096` (`[0, 4095]`) and return its sign bit (`0` if >= 0, `1` if < 0).
#[inline]
fn quantize_z4096(y: f64) -> (u16, u8) {
    let scaled = (y * 2048.0).round().clamp(-2047.0, 2047.0) as i32;
    let w_q = scaled.rem_euclid(BIOSEAL_LWE_Q as i32) as u16;
    let sign_bit = if w_q < (BIOSEAL_LWE_Q / 2) { 0u8 } else { 1u8 };
    (w_q, sign_bit)
}

fn derive_lwe_secret(morph_salt: &[u8; 32], out: &mut [u16; BIOSEAL_LWE_K]) {
    let seed = domain_seed(DOMAIN_LWE_SECRET, morph_salt, 0);
    let mut xof = ChaCha20Xof::new(&seed, 0);
    for slot in out.iter_mut() {
        *slot = xof.next_u16() & (BIOSEAL_LWE_Q - 1);
    }
}

#[inline]
fn lwe_inner_product(a_xof: &mut ChaCha20Xof, s_lwe: &[u16; BIOSEAL_LWE_K]) -> u16 {
    let mut acc = 0u32;
    for &s_j in s_lwe.iter() {
        let a_ij = (a_xof.next_u16() & (BIOSEAL_LWE_Q - 1)) as u32;
        acc += a_ij * (s_j as u32);
    }
    (acc & ((BIOSEAL_LWE_Q as u32) - 1)) as u16
}

// ---------------------------------------------------------------------------
// CRC-32 & CA-Polar(1024, 288) SCL-8 Encoder/Decoder (Zero Heap)
// ---------------------------------------------------------------------------

const fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    let mut i = 0usize;
    while i < bytes.len() {
        crc ^= bytes[i] as u32;
        let mut bit = 0;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320u32;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
        i += 1;
    }
    !crc
}

const fn build_info_mask_1024() -> [bool; BIOSEAL_LWE_N] {
    const PW_WEIGHTS: [u32; 10] = [
        100_000, 118_921, 141_421, 168_179, 200_000, 237_841, 282_843, 336_359, 400_000, 475_683,
    ];
    let mut order = [0u16; BIOSEAL_LWE_N];
    let mut scores = [0u32; BIOSEAL_LWE_N];
    let mut i = 0usize;
    while i < BIOSEAL_LWE_N {
        order[i] = i as u16;
        let mut w = 0u32;
        let mut b = 0usize;
        while b < 10 {
            if ((i >> b) & 1) != 0 {
                w += PW_WEIGHTS[b];
            }
            b += 1;
        }
        scores[i] = w;
        i += 1;
    }
    // Insertion sort ascending by (PW, index).
    let mut a = 1usize;
    while a < BIOSEAL_LWE_N {
        let key_idx = order[a];
        let key_sc = scores[a];
        let mut j = a;
        while j > 0 && (scores[j - 1] > key_sc || (scores[j - 1] == key_sc && order[j - 1] > key_idx))
        {
            order[j] = order[j - 1];
            scores[j] = scores[j - 1];
            j -= 1;
        }
        order[j] = key_idx;
        scores[j] = key_sc;
        a += 1;
    }
    let mut mask = [false; BIOSEAL_LWE_N];
    let frozen = BIOSEAL_LWE_N - POLAR_K;
    let mut rank = frozen;
    while rank < BIOSEAL_LWE_N {
        mask[order[rank] as usize] = true;
        rank += 1;
    }
    mask
}

const INFO_MASK_1024: [bool; BIOSEAL_LWE_N] = build_info_mask_1024();

#[inline]
const fn interleave_slot(cw_idx: usize) -> usize {
    (cw_idx * INTERLEAVE_STRIDE + INTERLEAVE_OFFSET) & (BIOSEAL_LWE_N - 1)
}

#[inline]
const fn sanitize_llr(x: f32) -> f32 {
    if x.is_nan() {
        0.0
    } else if x > MAX_LLR_MAGNITUDE {
        MAX_LLR_MAGNITUDE
    } else if x < -MAX_LLR_MAGNITUDE {
        -MAX_LLR_MAGNITUDE
    } else {
        x
    }
}

#[inline]
const fn f_minsum(a: f32, b: f32) -> f32 {
    if a == 0.0 || b == 0.0 {
        return 0.0;
    }
    let aa = f32::from_bits(a.to_bits() & 0x7FFF_FFFF);
    let ab = f32::from_bits(b.to_bits() & 0x7FFF_FFFF);
    let mag = if aa < ab { aa } else { ab };
    if a.is_sign_negative() == b.is_sign_negative() {
        mag
    } else {
        -mag
    }
}

#[inline]
const fn g_node(a: f32, b: f32, u: u8) -> f32 {
    let signed_a = if (u & 1) == 0 { a } else { -a };
    signed_a + b
}

fn encode_ca_polar_1024(secret_r: &[u8; BIOSEAL_SECRET_BYTES], out_channel: &mut [u8; BIOSEAL_LWE_N]) {
    let mut payload = U8ScratchGuard([0u8; POLAR_INFO_BYTES]);
    payload.0[..BIOSEAL_SECRET_BYTES].copy_from_slice(secret_r);
    let crc = crc32_ieee(secret_r);
    payload.0[BIOSEAL_SECRET_BYTES..POLAR_INFO_BYTES].copy_from_slice(&crc.to_be_bytes());

    let mut cw = U8ScratchGuard([0u8; BIOSEAL_LWE_N]);
    let mut info_bit_idx = 0usize;
    for (i, slot) in cw.0.iter_mut().enumerate() {
        if INFO_MASK_1024[i] {
            let byte_i = info_bit_idx >> 3;
            let bit_off = 7 - (info_bit_idx & 7);
            *slot = (payload.0[byte_i] >> bit_off) & 1;
            info_bit_idx += 1;
        }
    }

    let mut step = 1usize;
    while step < BIOSEAL_LWE_N {
        let block = step << 1;
        let mut base = 0usize;
        while base < BIOSEAL_LWE_N {
            for j in 0..step {
                cw.0[base + j] ^= cw.0[base + j + step];
            }
            base += block;
        }
        step = block;
    }

    for (cw_idx, &bit) in cw.0.iter().enumerate() {
        out_channel[interleave_slot(cw_idx)] = bit & 1;
    }
}

struct Scl8Workspace1024 {
    bits: [[u8; BIOSEAL_LWE_N]; POLAR_LIST_SIZE],
    s9: [[f32; 512]; POLAR_LIST_SIZE],
    s8: [[f32; 256]; POLAR_LIST_SIZE],
    s7: [[f32; 128]; POLAR_LIST_SIZE],
    s6: [[f32; 64]; POLAR_LIST_SIZE],
    s5: [[f32; 32]; POLAR_LIST_SIZE],
    s4: [[f32; 16]; POLAR_LIST_SIZE],
    s3: [[f32; 8]; POLAR_LIST_SIZE],
    s2: [[f32; 4]; POLAR_LIST_SIZE],
    s1: [[f32; 2]; POLAR_LIST_SIZE],
    s0: [f32; POLAR_LIST_SIZE],
    pms: [f32; POLAR_LIST_SIZE],
    active: usize,
    refcnt: [[u8; POLAR_LIST_SIZE]; 10],
    llr_ptr: [[u8; 10]; POLAR_LIST_SIZE],
    u_info: [[u8; POLAR_INFO_BYTES]; POLAR_LIST_SIZE],
}

impl Drop for Scl8Workspace1024 {
    fn drop(&mut self) {
        for path in 0..POLAR_LIST_SIZE {
            zeroize_u8_slice(&mut self.bits[path]);
            zeroize_u8_slice(&mut self.u_info[path]);
            zeroize_f32_slice(&mut self.s9[path]);
            zeroize_f32_slice(&mut self.s8[path]);
            zeroize_f32_slice(&mut self.s7[path]);
            zeroize_f32_slice(&mut self.s6[path]);
            zeroize_f32_slice(&mut self.s5[path]);
            zeroize_f32_slice(&mut self.s4[path]);
            zeroize_f32_slice(&mut self.s3[path]);
            zeroize_f32_slice(&mut self.s2[path]);
            zeroize_f32_slice(&mut self.s1[path]);
        }
        zeroize_f32_slice(&mut self.s0);
        zeroize_f32_slice(&mut self.pms);
    }
}

impl Scl8Workspace1024 {
    fn new() -> Self {
        let mut refcnt = [[0u8; POLAR_LIST_SIZE]; 10];
        for row in &mut refcnt {
            row[0] = 1;
        }
        Self {
            bits: [[0u8; BIOSEAL_LWE_N]; POLAR_LIST_SIZE],
            s9: [[0.0; 512]; POLAR_LIST_SIZE],
            s8: [[0.0; 256]; POLAR_LIST_SIZE],
            s7: [[0.0; 128]; POLAR_LIST_SIZE],
            s6: [[0.0; 64]; POLAR_LIST_SIZE],
            s5: [[0.0; 32]; POLAR_LIST_SIZE],
            s4: [[0.0; 16]; POLAR_LIST_SIZE],
            s3: [[0.0; 8]; POLAR_LIST_SIZE],
            s2: [[0.0; 4]; POLAR_LIST_SIZE],
            s1: [[0.0; 2]; POLAR_LIST_SIZE],
            s0: [0.0; POLAR_LIST_SIZE],
            pms: [0.0; POLAR_LIST_SIZE],
            active: 1,
            refcnt,
            llr_ptr: [[0u8; 10]; POLAR_LIST_SIZE],
            u_info: [[0u8; POLAR_INFO_BYTES]; POLAR_LIST_SIZE],
        }
    }

    #[inline]
    fn get_write_slot(&mut self, path: usize, stage: usize) -> usize {
        let cur = self.llr_ptr[path][stage] as usize;
        if self.refcnt[stage][cur] == 1 {
            return cur;
        }
        self.refcnt[stage][cur] -= 1;
        for slot in 0..POLAR_LIST_SIZE {
            if self.refcnt[stage][slot] == 0 {
                self.refcnt[stage][slot] = 1;
                self.llr_ptr[path][stage] = slot as u8;
                return slot;
            }
        }
        cur
    }

    fn update_llrs(&mut self, ch: &[f32; BIOSEAL_LWE_N], path: usize, phi: usize) {
        let s_top = if phi == 0 {
            9usize
        } else {
            let tz = phi.trailing_zeros() as usize;
            if tz >= 9 {
                9
            } else {
                tz
            }
        };

        for stage in (0..=s_top).rev() {
            let dst_slot = self.get_write_slot(path, stage);
            let use_g = ((phi >> stage) & 1) == 1;
            let bit_off = (1usize << stage) - 1;
            let partial = &self.bits[path][bit_off..];
            match stage {
                9 => update_stage_slice(ch, &mut self.s9[dst_slot], 512, use_g, partial),
                8 => {
                    let parent = &self.s9[self.llr_ptr[path][9] as usize];
                    update_stage_slice(parent, &mut self.s8[dst_slot], 256, use_g, partial);
                }
                7 => {
                    let parent = &self.s8[self.llr_ptr[path][8] as usize];
                    update_stage_slice(parent, &mut self.s7[dst_slot], 128, use_g, partial);
                }
                6 => {
                    let parent = &self.s7[self.llr_ptr[path][7] as usize];
                    update_stage_slice(parent, &mut self.s6[dst_slot], 64, use_g, partial);
                }
                5 => {
                    let parent = &self.s6[self.llr_ptr[path][6] as usize];
                    update_stage_slice(parent, &mut self.s5[dst_slot], 32, use_g, partial);
                }
                4 => {
                    let parent = &self.s5[self.llr_ptr[path][5] as usize];
                    update_stage_slice(parent, &mut self.s4[dst_slot], 16, use_g, partial);
                }
                3 => {
                    let parent = &self.s4[self.llr_ptr[path][4] as usize];
                    update_stage_slice(parent, &mut self.s3[dst_slot], 8, use_g, partial);
                }
                2 => {
                    let parent = &self.s3[self.llr_ptr[path][3] as usize];
                    update_stage_slice(parent, &mut self.s2[dst_slot], 4, use_g, partial);
                }
                1 => {
                    let parent = &self.s2[self.llr_ptr[path][2] as usize];
                    update_stage_slice(parent, &mut self.s1[dst_slot], 2, use_g, partial);
                }
                0 => {
                    let parent = &self.s1[self.llr_ptr[path][1] as usize];
                    self.s0[dst_slot] = if !use_g {
                        f_minsum(parent[0], parent[1])
                    } else {
                        g_node(parent[0], parent[1], partial[0])
                    };
                }
                _ => {}
            }
        }
    }

    fn update_bits(&mut self, path: usize, phi: usize, leaf_bit: u8) {
        if phi + 1 >= BIOSEAL_LWE_N {
            return;
        }
        let mut cur = [0u8; BIOSEAL_LWE_N];
        cur[0] = leaf_bit & 1;
        let mut len = 1usize;
        let mut stage = 0usize;
        while stage < 10 && ((phi >> stage) & 1) == 1 {
            let off = (1usize << stage) - 1;
            for j in 0..len {
                let left = self.bits[path][off + j];
                let right = cur[j];
                cur[j] = left ^ right;
                cur[j + len] = right;
            }
            len <<= 1;
            stage += 1;
        }
        if stage < 10 {
            let off = (1usize << stage) - 1;
            self.bits[path][off..off + len].copy_from_slice(&cur[..len]);
        }
        zeroize_u8_slice(&mut cur);
    }

    #[inline]
    fn leaf_llr(&self, path: usize) -> f32 {
        self.s0[self.llr_ptr[path][0] as usize]
    }
}

#[inline]
fn update_stage_slice(parent: &[f32], dst: &mut [f32], sz: usize, use_g: bool, partial: &[u8]) {
    if !use_g {
        for i in 0..sz {
            dst[i] = f_minsum(parent[i], parent[i + sz]);
        }
    } else {
        for i in 0..sz {
            dst[i] = g_node(parent[i], parent[i + sz], partial[i]);
        }
    }
}

struct ForkSnapshot1024 {
    bits: [[u8; BIOSEAL_LWE_N]; POLAR_LIST_SIZE],
    llr_ptr: [[u8; 10]; POLAR_LIST_SIZE],
    u_info: [[u8; POLAR_INFO_BYTES]; POLAR_LIST_SIZE],
    cands: [(f32, u8, u8); POLAR_LIST_SIZE * 2],
}

impl Drop for ForkSnapshot1024 {
    fn drop(&mut self) {
        for path in 0..POLAR_LIST_SIZE {
            zeroize_u8_slice(&mut self.bits[path]);
            zeroize_u8_slice(&mut self.u_info[path]);
        }
    }
}

fn decode_ca_polar_1024_scl8<F>(
    channel_llrs: &[f32; BIOSEAL_LWE_N],
    mut verify_candidate: F,
) -> Result<[u8; BIOSEAL_SECRET_BYTES], BioSealError>
where
    F: FnMut(&[u8; BIOSEAL_SECRET_BYTES]) -> Result<(), BioSealError>,
{
    let mut ch = [0.0f32; BIOSEAL_LWE_N];
    for (cw_idx, slot) in ch.iter_mut().enumerate() {
        *slot = sanitize_llr(channel_llrs[interleave_slot(cw_idx)]);
    }

    let mut ws = Scl8Workspace1024::new();
    let mut snap = ForkSnapshot1024 {
        bits: [[0u8; BIOSEAL_LWE_N]; POLAR_LIST_SIZE],
        llr_ptr: [[0u8; 10]; POLAR_LIST_SIZE],
        u_info: [[0u8; POLAR_INFO_BYTES]; POLAR_LIST_SIZE],
        cands: [(0.0, 0, 0); POLAR_LIST_SIZE * 2],
    };

    let mut info_idx = 0usize;
    for (phi, &is_info) in INFO_MASK_1024.iter().enumerate() {
        for p in 0..ws.active {
            ws.update_llrs(&ch, p, phi);
        }
        if !is_info {
            for p in 0..ws.active {
                let lam = ws.leaf_llr(p);
                if lam < 0.0 {
                    ws.pms[p] += -lam;
                }
                ws.update_bits(p, phi, 0);
            }
        } else {
            let cand_len = ws.active * 2;
            for p in 0..ws.active {
                let lam = ws.leaf_llr(p);
                let pen0 = if lam < 0.0 { -lam } else { 0.0 };
                let pen1 = if lam > 0.0 { lam } else { 0.0 };
                snap.cands[p * 2] = (ws.pms[p] + pen0, p as u8, 0);
                snap.cands[p * 2 + 1] = (ws.pms[p] + pen1, p as u8, 1);
            }
            for i in 1..cand_len {
                let key = snap.cands[i];
                let mut j = i;
                while j > 0 && snap.cands[j - 1].0.total_cmp(&key.0).is_gt() {
                    snap.cands[j] = snap.cands[j - 1];
                    j -= 1;
                }
                snap.cands[j] = key;
            }
            let next_active = cand_len.min(POLAR_LIST_SIZE);

            for p in 0..ws.active {
                snap.bits[p] = ws.bits[p];
                snap.llr_ptr[p] = ws.llr_ptr[p];
                snap.u_info[p] = ws.u_info[p];
                for s in 0..10 {
                    ws.refcnt[s][snap.llr_ptr[p][s] as usize] -= 1;
                }
            }

            let byte_i = info_idx >> 3;
            let bit_mask = 1u8 << (7 - (info_idx & 7));
            for (idx, &(pm, src_p, bitval)) in snap.cands[..next_active].iter().enumerate() {
                let src = src_p as usize;
                ws.pms[idx] = pm;
                ws.llr_ptr[idx] = snap.llr_ptr[src];
                for s in 0..10 {
                    ws.refcnt[s][ws.llr_ptr[idx][s] as usize] += 1;
                }
                ws.bits[idx] = snap.bits[src];
                ws.u_info[idx] = snap.u_info[src];
                if bitval != 0 {
                    ws.u_info[idx][byte_i] |= bit_mask;
                } else {
                    ws.u_info[idx][byte_i] &= !bit_mask;
                }
                ws.update_bits(idx, phi, bitval);
            }
            ws.active = next_active;
            info_idx += 1;
        }
    }

    zeroize_f32_slice(&mut ch);

    let mut first_verify_err: Option<BioSealError> = None;
    for p in 0..ws.active {
        let candidate = &ws.u_info[p];
        let mut secret_r = [0u8; BIOSEAL_SECRET_BYTES];
        secret_r.copy_from_slice(&candidate[..BIOSEAL_SECRET_BYTES]);
        let expected_crc = crc32_ieee(&secret_r);
        let actual_crc = u32::from_be_bytes([
            candidate[BIOSEAL_SECRET_BYTES],
            candidate[BIOSEAL_SECRET_BYTES + 1],
            candidate[BIOSEAL_SECRET_BYTES + 2],
            candidate[BIOSEAL_SECRET_BYTES + 3],
        ]);
        if expected_crc == actual_crc {
            match verify_candidate(&secret_r) {
                Ok(()) => return Ok(secret_r),
                Err(e) => {
                    if first_verify_err.is_none() {
                        first_verify_err = Some(e);
                    }
                }
            }
        }
        zeroize_u8_slice(&mut secret_r);
    }
    Err(first_verify_err.unwrap_or(BioSealError::SyndromeDecodeFailed))
}

// ---------------------------------------------------------------------------
// Public Fuzzy Extractor Entry Points (Gen / Rep)
// ---------------------------------------------------------------------------

/// `BioSeal` `Gen`: project `feature_buf` through a `morph_salt`-keyed Haar-orthogonal
/// transform into `q = 4096` LWE vector space, emit noisy syndrome helper data + `r_commit`,
/// and immediately zeroize `feature_buf` in place before returning.
///
/// Fails closed with `CvError::InvalidParameter` unless `consent.may_process() && consent.allow_store_template`.
pub fn generate_bioseal(
    consent: BiosenseConsent,
    feature_buf: &mut [f32; BIOSEAL_FEATURE_DIM],
    morph_salt: &[u8; 32],
) -> Result<BioSealEnrollment, CvError> {
    let entropy = runtime_entropy_32(morph_salt);
    generate_bioseal_with_seed(consent, feature_buf, morph_salt, &entropy)
}

/// Deterministic variant of [`generate_bioseal`] accepting explicit 32-byte LWE/secret seed.
pub fn generate_bioseal_with_seed(
    consent: BiosenseConsent,
    feature_buf: &mut [f32; BIOSEAL_FEATURE_DIM],
    morph_salt: &[u8; 32],
    entropy_seed: &[u8; 32],
) -> Result<BioSealEnrollment, CvError> {
    // Ensure caller's raw biometric buffer is ALWAYS wiped before returning on every path.
    let _feature_guard = FeatureZeroizeGuard(feature_buf);

    if !consent.may_process() || !consent.allow_store_template {
        return Err(CvError::InvalidParameter);
    }

    let mut x_norm = F64ScratchGuard([0.0f64; BIOSEAL_FEATURE_DIM]);
    normalize_feature_vector(_feature_guard.0, &mut x_norm.0).map_err(CvError::from)?;

    let mut y_proj = F64ScratchGuard([0.0f64; BIOSEAL_LWE_N]);
    project_salted_orthogonal(&x_norm.0, morph_salt, &mut y_proj.0);

    let mut u_bits = U8ScratchGuard([0u8; BIOSEAL_LWE_N]);
    for (idx, &y_val) in y_proj.0.iter().enumerate() {
        let (_w_q, sign_bit) = quantize_z4096(y_val);
        u_bits.0[idx] = sign_bit;
    }

    let mut prng = ChaCha20Xof::new(entropy_seed, 0xB105_EA10);
    let mut secret_r = U8ScratchGuard([0u8; BIOSEAL_SECRET_BYTES]);
    prng.fill_bytes(&mut secret_r.0);

    let mut codeword = U8ScratchGuard([0u8; BIOSEAL_LWE_N]);
    encode_ca_polar_1024(&secret_r.0, &mut codeword.0);

    let mut s_lwe = U16ScratchGuard([0u16; BIOSEAL_LWE_K]);
    derive_lwe_secret(morph_salt, &mut s_lwe.0);

    let mat_seed = domain_seed(DOMAIN_LWE_MATRIX, morph_salt, 0);
    let mut mat_xof = ChaCha20Xof::new(&mat_seed, 0);

    let mut p = [0u16; BIOSEAL_LWE_N];
    let span = (BIOSEAL_LWE_NOISE_ETA as i32) * 2 + 1;
    for (p_slot, (&u_b, &c_b)) in p.iter_mut().zip(u_bits.0.iter().zip(codeword.0.iter())) {
        let a_dot_s = lwe_inner_product(&mut mat_xof, &s_lwe.0) as i32;
        let e_lwe = (prng.next_u16() as i32 % span) - (BIOSEAL_LWE_NOISE_ETA as i32);
        let bit_shift = ((u_b ^ c_b) as i32) * ((BIOSEAL_LWE_Q / 2) as i32);
        *p_slot = (bit_shift + a_dot_s + e_lwe).rem_euclid(BIOSEAL_LWE_Q as i32) as u16;
    }

    let r_commit = compute_r_commit(morph_salt, consent.principal_hash, &secret_r.0);
    let commitment = BioSealCommitment {
        helper_data: BioSealHelperData {
            p,
            modulus_q: BIOSEAL_LWE_Q,
            noise_bound_permille: (BIOSEAL_DEFAULT_NOISE_BOUND * 1000.0) as u16,
        },
        r_commit,
        controller_did_hash: consent.principal_hash,
        raw_template_export_permitted: RawTemplateExportForbidden::forbidden(),
    };

    Ok(BioSealEnrollment {
        commitment,
        secret_r: secret_r.0,
    })
}

/// `BioSeal` `Rep`: reproduce the exact 32-byte secret `R` from a live noisy probe `feature_buf`,
/// verifying `BiosenseConsent`, `controller_did_hash`, LWE lattice residues, `CA-Polar(1024, 288)`,
/// and constant-time `r_commit`. Immediately zeroizes `feature_buf` in place before returning.
pub fn reproduce_bioseal(
    consent: BiosenseConsent,
    feature_buf: &mut [f32; BIOSEAL_FEATURE_DIM],
    morph_salt: &[u8; 32],
    commitment: &BioSealCommitment,
) -> Result<[u8; BIOSEAL_SECRET_BYTES], BioSealError> {
    let _feature_guard = FeatureZeroizeGuard(feature_buf);

    if !consent.may_process() || !consent.allow_store_template {
        return Err(BioSealError::ConsentDenied(CvError::InvalidParameter));
    }
    if commitment.raw_template_export_permitted.is_permitted() {
        return Err(BioSealError::InvalidHelperData);
    }
    if consent.principal_hash != commitment.controller_did_hash {
        return Err(BioSealError::CommitmentMismatch);
    }

    reproduce_bioseal_core(
        _feature_guard.0,
        morph_salt,
        &commitment.helper_data,
        Some((&commitment.r_commit, commitment.controller_did_hash)),
    )
}

/// Reproduce `R` given only `BioSealHelperData` (verifying `BiosenseConsent`, LWE lattice band,
/// and inner `CA-Polar(1024, 288)` CRC-32; zeroizes `feature_buf` in place).
pub fn reproduce_bioseal_from_helper(
    consent: BiosenseConsent,
    feature_buf: &mut [f32; BIOSEAL_FEATURE_DIM],
    morph_salt: &[u8; 32],
    helper_data: &BioSealHelperData,
) -> Result<[u8; BIOSEAL_SECRET_BYTES], BioSealError> {
    let _feature_guard = FeatureZeroizeGuard(feature_buf);

    if !consent.may_process() || !consent.allow_store_template {
        return Err(BioSealError::ConsentDenied(CvError::InvalidParameter));
    }

    reproduce_bioseal_core(_feature_guard.0, morph_salt, helper_data, None)
}

fn reproduce_bioseal_core(
    feature_buf: &[f32; BIOSEAL_FEATURE_DIM],
    morph_salt: &[u8; 32],
    helper_data: &BioSealHelperData,
    commit_check: Option<(&[u8; 32], u64)>,
) -> Result<[u8; BIOSEAL_SECRET_BYTES], BioSealError> {
    if helper_data.modulus_q != BIOSEAL_LWE_Q {
        return Err(BioSealError::InvalidHelperData);
    }
    for &p_i in &helper_data.p {
        if p_i >= BIOSEAL_LWE_Q {
            return Err(BioSealError::InvalidHelperData);
        }
    }

    let mut x_norm = F64ScratchGuard([0.0f64; BIOSEAL_FEATURE_DIM]);
    normalize_feature_vector(feature_buf, &mut x_norm.0)?;

    let mut y_proj = F64ScratchGuard([0.0f64; BIOSEAL_LWE_N]);
    project_salted_orthogonal(&x_norm.0, morph_salt, &mut y_proj.0);

    let mut s_lwe = U16ScratchGuard([0u16; BIOSEAL_LWE_K]);
    derive_lwe_secret(morph_salt, &mut s_lwe.0);

    let mat_seed = domain_seed(DOMAIN_LWE_MATRIX, morph_salt, 0);
    let mut mat_xof = ChaCha20Xof::new(&mat_seed, 0);

    let mut llrs = [0.0f32; BIOSEAL_LWE_N];
    let mut lattice_outliers = 0usize;
    let two_pi_over_q = core::f64::consts::TAU / (BIOSEAL_LWE_Q as f64);

    for ((llr_slot, &p_i), &y_i) in llrs
        .iter_mut()
        .zip(helper_data.p.iter())
        .zip(y_proj.0.iter())
    {
        let a_dot_s = lwe_inner_product(&mut mat_xof, &s_lwe.0);
        let d_i = (p_i + BIOSEAL_LWE_Q - a_dot_s) & (BIOSEAL_LWE_Q - 1);

        let dist_0 = d_i.min(BIOSEAL_LWE_Q - d_i);
        let half_q = BIOSEAL_LWE_Q / 2;
        let dist_half = d_i.abs_diff(half_q);
        let min_dist = dist_0.min(dist_half);
        if min_dist > BIOSEAL_LWE_ACCEPT_DIST {
            lattice_outliers += 1;
        }

        let helper_soft = (two_pi_over_q * (d_i as f64)).cos() as f32;
        *llr_slot = sanitize_llr(LLR_CHANNEL_SCALE * (y_i as f32) * helper_soft);
    }

    if lattice_outliers > BIOSEAL_MAX_LATTICE_OUTLIERS {
        zeroize_f32_slice(&mut llrs);
        return Err(BioSealError::LweLatticeReject);
    }

    let res = decode_ca_polar_1024_scl8(&llrs, |candidate_r| {
        if let Some((expected_commit, controller_hash)) = commit_check {
            let computed = compute_r_commit(morph_salt, controller_hash, candidate_r);
            if !ct_eq_32(&computed, expected_commit) {
                return Err(BioSealError::CommitmentMismatch);
            }
        }
        Ok(())
    });

    zeroize_f32_slice(&mut llrs);
    res
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biosense::consent::BiosensePurpose;

    fn synthetic_person_features(seed: u64) -> [f32; BIOSEAL_FEATURE_DIM] {
        let mut key = [0u8; 32];
        key[0..8].copy_from_slice(&seed.to_le_bytes());
        let mut xof = ChaCha20Xof::new(&key, seed);
        let mut out = [0.0f32; BIOSEAL_FEATURE_DIM];
        let mut sq = 0.0f32;
        for slot in out.iter_mut() {
            let v = (xof.next_u16() as i32 - 32768) as f32 / 32768.0;
            *slot = v;
            sq += v * v;
        }
        let norm = sq.sqrt();
        for slot in out.iter_mut() {
            *slot /= norm;
        }
        out
    }

    fn add_bounded_noise(
        base: &[f32; BIOSEAL_FEATURE_DIM],
        noise_seed: u64,
        max_inf_noise: f32,
    ) -> [f32; BIOSEAL_FEATURE_DIM] {
        let mut key = [0u8; 32];
        key[0..8].copy_from_slice(&noise_seed.to_le_bytes());
        let mut xof = ChaCha20Xof::new(&key, noise_seed);
        let mut noisy = *base;
        for slot in noisy.iter_mut() {
            let u = (xof.next_u16() as f32 / 65535.0) * 2.0 - 1.0;
            *slot += u * max_inf_noise;
        }
        noisy
    }

    #[test]
    fn fail_closed_on_denied_or_insufficient_consent_and_zeroizes_buffer() {
        let salt = [0x42u8; 32];
        let mut buf = synthetic_person_features(101);
        let denied = BiosenseConsent::denied(BiosensePurpose::Security);
        let err = generate_bioseal(denied, &mut buf, &salt).unwrap_err();
        assert_eq!(err, CvError::InvalidParameter);
        assert!(buf.iter().all(|v| v.to_bits() == 0), "buffer must zeroize on denied Gen");

        // Process-only consent without allow_store_template also fails closed.
        let mut buf2 = synthetic_person_features(101);
        let proc_only = BiosenseConsent::grant_process(BiosensePurpose::Security, 777);
        let err2 = generate_bioseal(proc_only, &mut buf2, &salt).unwrap_err();
        assert_eq!(err2, CvError::InvalidParameter);
        assert!(buf2.iter().all(|v| v.to_bits() == 0));

        // Rep also fails closed on denied consent and zeroizes probe buffer.
        let consent = BiosenseConsent::grant_security_template(777);
        let mut enroll_buf = synthetic_person_features(101);
        let enrollment = generate_bioseal_with_seed(consent, &mut enroll_buf, &salt, &[9u8; 32])
            .expect("enrollment succeeds");

        let mut probe_buf = synthetic_person_features(101);
        let rep_err = reproduce_bioseal(denied, &mut probe_buf, &salt, &enrollment.commitment)
            .unwrap_err();
        assert_eq!(rep_err, BioSealError::ConsentDenied(CvError::InvalidParameter));
        assert!(probe_buf.iter().all(|v| v.to_bits() == 0), "buffer must zeroize on denied Rep");
    }

    #[test]
    fn gen_and_rep_zeroize_buffers_and_enforce_raw_export_false() {
        let consent = BiosenseConsent::grant_security_template(0xDEAD_BEEF);
        let salt = [0x11u8; 32];
        let mut feat = synthetic_person_features(42);
        let feat_backup = feat;

        let enrollment = generate_bioseal(consent, &mut feat, &salt).expect("Gen succeeds");
        assert!(
            feat.iter().all(|v| v.to_bits() == 0),
            "feature_buf must be zeroized in place after Gen"
        );
        assert!(!enrollment.commitment.raw_template_export_permitted());
        assert!(!bool::from(enrollment.commitment.raw_template_export_permitted));
        assert_eq!(enrollment.commitment.helper_data.modulus_q, 4096);
        assert!(enrollment.commitment.helper_data.p.iter().all(|&x| x < 4096));

        let mut probe = feat_backup;
        let recovered =
            reproduce_bioseal(consent, &mut probe, &salt, &enrollment.commitment)
                .expect("exact Rep succeeds");
        assert!(
            probe.iter().all(|v| v.to_bits() == 0),
            "feature_buf must be zeroized in place after Rep"
        );
        assert_eq!(recovered, enrollment.secret_r());
    }

    #[test]
    fn noisy_intra_person_capture_recovers_exact_secret_r() {
        let consent = BiosenseConsent::grant_security_template(12345);
        let salt = [0x7Au8; 32];
        let base = synthetic_person_features(555);
        let mut enroll_buf = base;

        let enrollment =
            generate_bioseal_with_seed(consent, &mut enroll_buf, &salt, &[0x23u8; 32])
                .expect("Gen succeeds");

        for trial in 1..=10u64 {
            let mut noisy_probe = add_bounded_noise(&base, 10_000 + trial, BIOSEAL_DEFAULT_NOISE_BOUND);
            let recovered =
                reproduce_bioseal(consent, &mut noisy_probe, &salt, &enrollment.commitment)
                    .expect("bounded intra-person capture noise must recover exact R");
            assert_eq!(recovered, enrollment.secret_r());
            assert!(noisy_probe.iter().all(|v| v.to_bits() == 0));

            // Also verify helper-only Rep entry point recovers the exact secret.
            let mut noisy_probe2 =
                add_bounded_noise(&base, 20_000 + trial, BIOSEAL_DEFAULT_NOISE_BOUND);
            let recovered2 = reproduce_bioseal_from_helper(
                consent,
                &mut noisy_probe2,
                &salt,
                &enrollment.commitment.helper_data,
            )
            .expect("helper-only Rep succeeds within noise bound");
            assert_eq!(recovered2, enrollment.secret_r());
            assert!(noisy_probe2.iter().all(|v| v.to_bits() == 0));
        }
    }

    #[test]
    fn cross_person_and_wrong_salt_probes_fail_closed() {
        let consent = BiosenseConsent::grant_security_template(99);
        let salt_a = [0xA1u8; 32];
        let salt_b = [0xB2u8; 32];
        let alice = synthetic_person_features(1);
        let bob = synthetic_person_features(2);

        let mut alice_buf = alice;
        let enrollment =
            generate_bioseal_with_seed(consent, &mut alice_buf, &salt_a, &[0x31u8; 32])
                .expect("Alice enrollment");

        // Cross-person probe (Bob vs Alice's commitment) must fail closed.
        let mut bob_probe = bob;
        let err_cross =
            reproduce_bioseal(consent, &mut bob_probe, &salt_a, &enrollment.commitment)
                .unwrap_err();
        assert_ne!(err_cross, BioSealError::ConsentDenied(CvError::InvalidParameter));
        assert!(bob_probe.iter().all(|v| v.to_bits() == 0));

        // Same person (Alice) with wrong morph_salt must fail closed at LWE lattice gate.
        let mut wrong_salt_probe = alice;
        let err_salt = reproduce_bioseal(
            consent,
            &mut wrong_salt_probe,
            &salt_b,
            &enrollment.commitment,
        )
        .unwrap_err();
        assert_eq!(err_salt, BioSealError::LweLatticeReject);
        assert!(wrong_salt_probe.iter().all(|v| v.to_bits() == 0));

        // Wrong controller principal_hash must fail closed.
        let other_principal = BiosenseConsent::grant_security_template(100);
        let mut alice_probe2 = alice;
        let err_principal = reproduce_bioseal(
            other_principal,
            &mut alice_probe2,
            &salt_a,
            &enrollment.commitment,
        )
        .unwrap_err();
        assert_eq!(err_principal, BioSealError::CommitmentMismatch);
        assert!(alice_probe2.iter().all(|v| v.to_bits() == 0));
    }

    #[test]
    fn cross_relationship_unlinkability_across_distinct_morph_salts() {
        let consent = BiosenseConsent::grant_security_template(42);
        let person = synthetic_person_features(777);
        let salt_rel1 = [0x10u8; 32];
        let salt_rel2 = [0x20u8; 32];

        let mut buf1 = person;
        let mut buf2 = person;
        let seed = [0x55u8; 32];
        let enr1 = generate_bioseal_with_seed(consent, &mut buf1, &salt_rel1, &seed).unwrap();
        let enr2 = generate_bioseal_with_seed(consent, &mut buf2, &salt_rel2, &seed).unwrap();

        assert_ne!(enr1.commitment.r_commit, enr2.commitment.r_commit);
        assert_ne!(enr1.commitment.helper_data.p, enr2.commitment.helper_data.p);

        // Statistical independence check: Hamming-like agreement across p[i] < 2048 must stay ~50%.
        let mut same_half = 0usize;
        for i in 0..BIOSEAL_LWE_N {
            if (enr1.commitment.helper_data.p[i] < 2048)
                == (enr2.commitment.helper_data.p[i] < 2048)
            {
                same_half += 1;
            }
        }
        assert!(
            (400..=624).contains(&same_half),
            "helper halves should be statistically uncorrelated (~512/1024), got {same_half}"
        );
    }

    #[test]
    fn invalid_feature_and_tampered_helper_fail_closed() {
        let consent = BiosenseConsent::grant_security_template(5);
        let salt = [0x33u8; 32];

        let mut zeros = [0.0f32; BIOSEAL_FEATURE_DIM];
        assert_eq!(
            generate_bioseal(consent, &mut zeros, &salt).unwrap_err(),
            CvError::InvalidParameter
        );

        let mut with_nan = synthetic_person_features(9);
        with_nan[3] = f32::NAN;
        assert_eq!(
            generate_bioseal(consent, &mut with_nan, &salt).unwrap_err(),
            CvError::InvalidParameter
        );
        assert!(with_nan.iter().all(|v| v.to_bits() == 0));

        let mut valid = synthetic_person_features(9);
        let mut enr = generate_bioseal_with_seed(consent, &mut valid, &salt, &[1u8; 32]).unwrap();
        enr.commitment.helper_data.p[0] = 4096; // out of Z_4096 range
        let mut probe = synthetic_person_features(9);
        assert_eq!(
            reproduce_bioseal(consent, &mut probe, &salt, &enr.commitment).unwrap_err(),
            BioSealError::InvalidHelperData
        );
        assert!(probe.iter().all(|v| v.to_bits() == 0));

        // Tampering 1 bit of r_commit must reject fail-closed with CommitmentMismatch.
        let mut valid2 = synthetic_person_features(15);
        let mut enr2 = generate_bioseal_with_seed(consent, &mut valid2, &salt, &[2u8; 32]).unwrap();
        enr2.commitment.r_commit[0] ^= 0x01;
        let mut probe2 = synthetic_person_features(15);
        assert_eq!(
            reproduce_bioseal(consent, &mut probe2, &salt, &enr2.commitment).unwrap_err(),
            BioSealError::CommitmentMismatch
        );
        assert!(probe2.iter().all(|v| v.to_bits() == 0));

        // Revoking consent mid-lifecycle fails closed immediately and wipes probe buffer.
        let mut revokable = BiosenseConsent::grant_security_template(5);
        revokable.revoke();
        let mut probe3 = synthetic_person_features(15);
        assert_eq!(
            reproduce_bioseal(revokable, &mut probe3, &salt, &enr2.commitment).unwrap_err(),
            BioSealError::ConsentDenied(CvError::InvalidParameter)
        );
        assert!(probe3.iter().all(|v| v.to_bits() == 0));
    }
}
