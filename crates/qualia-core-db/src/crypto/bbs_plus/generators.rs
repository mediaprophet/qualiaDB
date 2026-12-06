//! Deterministic RFC 9380 hash-to-G1 public generators and hash-to-scalar helpers for BBS+.
//!
//! Copyright (c) 2026 Timothy Charles Holborn
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)

use ark_bls12_381::{g1::Config as G1Config, Fq, Fr, G1Affine, G1Projective};
use ark_ec::hashing::curve_maps::wb::WBMap;
use ark_ec::hashing::map_to_curve_hasher::MapToCurve;
use ark_ec::{AffineRepr, CurveGroup};
use ark_ff::PrimeField;
use sha2::{Digest, Sha256};

use super::{
    is_valid_non_identity_g1, read_compressed_g1, read_u32_le, write_compressed, BbsError,
    COMPRESSED_G1_LEN,
};

/// Canonical QualiaDB domain tag for deriving BBS+ generator seeds.
pub const DEFAULT_GENERATOR_DOMAIN: &[u8] = b"QUALIADB-BBS-PLUS-BLS12381-SHA256-V1";

/// RFC 9380 domain separation tag for BLS12-381 G1 Simplified SWU hash-to-curve.
pub const HASH_TO_G1_DST: &[u8] = b"QUALIADB_BBS_BLS12381G1_XMD:SHA-256_SSWU_RO_";

/// Domain separation tag for mapping arbitrary message byte slices to BLS12-381 `Fr`.
pub const MSG_TO_FR_DST: &[u8] = b"QUALIADB_BBS_BLS12381_MSG_TO_FR_V1";

const SHA256_OUT_LEN: usize = 32;
const SHA256_BLOCK_LEN: usize = 64;

/// RFC 9380 §5.3.1 `expand_message_xmd` instantiated with SHA-256.
pub(crate) fn expand_message_xmd_sha256(
    msg: &[u8],
    dst: &[u8],
    out: &mut [u8],
) -> Result<(), BbsError> {
    let len_in_bytes = out.len();
    if len_in_bytes > u16::MAX as usize {
        return Err(BbsError::HashToCurveFailed);
    }
    let ell = len_in_bytes.div_ceil(SHA256_OUT_LEN);
    if ell > 255 {
        return Err(BbsError::HashToCurveFailed);
    }
    if ell == 0 {
        return Ok(());
    }

    // RFC 9380 §5.3.3: hash oversized DSTs (> 255 bytes) with "H2C-OVERSIZE-DST-".
    let mut dst_buf = [0u8; 255];
    let dst_len = if dst.len() > 255 {
        let mut h = Sha256::new();
        h.update(b"H2C-OVERSIZE-DST-");
        h.update(dst);
        let digest = h.finalize();
        dst_buf[..SHA256_OUT_LEN].copy_from_slice(&digest);
        SHA256_OUT_LEN
    } else {
        dst_buf[..dst.len()].copy_from_slice(dst);
        dst.len()
    };
    let dst_prime = &dst_buf[..dst_len];
    let dst_len_byte = [dst_len as u8];
    let l_i_b_str = (len_in_bytes as u16).to_be_bytes();

    let mut h = Sha256::new();
    h.update([0u8; SHA256_BLOCK_LEN]);
    h.update(msg);
    h.update(l_i_b_str);
    h.update([0u8]);
    h.update(dst_prime);
    h.update(dst_len_byte);
    let b0: [u8; SHA256_OUT_LEN] = h.finalize().into();

    let mut h1 = Sha256::new();
    h1.update(b0);
    h1.update([1u8]);
    h1.update(dst_prime);
    h1.update(dst_len_byte);
    let mut bi: [u8; SHA256_OUT_LEN] = h1.finalize().into();

    let mut written = 0usize;
    let first_take = len_in_bytes.min(SHA256_OUT_LEN);
    out[..first_take].copy_from_slice(&bi[..first_take]);
    written += first_take;

    for i in 2..=ell {
        let mut hi = Sha256::new();
        let mut xored = [0u8; SHA256_OUT_LEN];
        for idx in 0..SHA256_OUT_LEN {
            xored[idx] = b0[idx] ^ bi[idx];
        }
        hi.update(xored);
        hi.update([i as u8]);
        hi.update(dst_prime);
        hi.update(dst_len_byte);
        bi = hi.finalize().into();

        let take = (len_in_bytes - written).min(SHA256_OUT_LEN);
        out[written..written + take].copy_from_slice(&bi[..take]);
        written += take;
    }

    Ok(())
}

/// Deterministically hash an arbitrary byte string to a uniform `Fr` scalar using SHA-256 XMD.
#[inline]
pub(crate) fn hash_to_fr_with_dst(msg: &[u8], dst: &[u8]) -> Fr {
    let mut uniform = [0u8; 64];
    let _ = expand_message_xmd_sha256(msg, dst, &mut uniform);
    Fr::from_be_bytes_mod_order(&uniform)
}

/// Deterministically map an arbitrary message byte slice to a BLS12-381 `Fr` scalar.
pub fn message_to_fr(msg: &[u8]) -> Fr {
    hash_to_fr_with_dst(msg, MSG_TO_FR_DST)
}

/// Deterministically hash `msg` to a valid non-identity prime-order `G1Affine` point
/// using RFC 9380 `expand_message_xmd` (SHA-256), Simplified SWU + 11-isogeny (`WBMap`),
/// and cofactor clearing (`clear_cofactor`).
pub fn hash_to_g1(msg: &[u8], dst: &[u8]) -> Result<G1Affine, BbsError> {
    let mut uniform_bytes = [0u8; 128];
    expand_message_xmd_sha256(msg, dst, &mut uniform_bytes)?;

    let u0 = Fq::from_be_bytes_mod_order(&uniform_bytes[0..64]);
    let u1 = Fq::from_be_bytes_mod_order(&uniform_bytes[64..128]);

    let q0 = WBMap::<G1Config>::map_to_curve(u0).map_err(|_| BbsError::HashToCurveFailed)?;
    let q1 = WBMap::<G1Config>::map_to_curve(u1).map_err(|_| BbsError::HashToCurveFailed)?;

    let combined: G1Projective = q0.into_group() + q1;
    let point: G1Affine = combined.into_affine().clear_cofactor();

    if !is_valid_non_identity_g1(&point) {
        return Err(BbsError::HashToCurveFailed);
    }
    Ok(point)
}

/// Public commitment generators `(h0, h[0..L])` in G1 for BBS+ signing and proving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicGenerators {
    pub h0: G1Affine,
    pub h: Vec<G1Affine>,
}

impl PublicGenerators {
    /// Derive `PublicGenerators` supporting up to `message_count` messages under the default domain.
    pub fn derive(message_count: usize) -> Result<Self, BbsError> {
        Self::derive_with_domain(DEFAULT_GENERATOR_DOMAIN, message_count)
    }

    /// Derive `PublicGenerators` supporting up to `message_count` messages under a caller domain.
    pub fn derive_with_domain(domain: &[u8], message_count: usize) -> Result<Self, BbsError> {
        let mut seed_h0 = Vec::with_capacity(domain.len() + 3);
        seed_h0.extend_from_slice(domain);
        seed_h0.extend_from_slice(b"-H0");
        let h0 = hash_to_g1(&seed_h0, HASH_TO_G1_DST)?;

        let mut h = Vec::with_capacity(message_count);
        for idx in 0..message_count {
            let mut seed_hi = Vec::with_capacity(domain.len() + 11);
            seed_hi.extend_from_slice(domain);
            seed_hi.extend_from_slice(b"-H-");
            seed_hi.extend_from_slice(&(idx as u64).to_be_bytes());
            h.push(hash_to_g1(&seed_hi, HASH_TO_G1_DST)?);
        }

        let gens = Self { h0, h };
        gens.validate()?;
        Ok(gens)
    }

    /// Validate that `h0` and every `h[i]` are non-identity points in the G1 prime-order subgroup.
    pub fn validate(&self) -> Result<(), BbsError> {
        if !is_valid_non_identity_g1(&self.h0) || !self.h.iter().all(is_valid_non_identity_g1) {
            return Err(BbsError::InvalidPoint);
        }
        Ok(())
    }

    /// Serialize generators as compressed G1 points: `u32_le(h.len) || h0 || h[0] || ...`.
    pub fn to_bytes(&self) -> Result<Vec<u8>, BbsError> {
        self.validate()?;
        let count = u32::try_from(self.h.len()).map_err(|_| {
            BbsError::SerializationError("generator count exceeds u32::MAX".to_string())
        })?;
        let mut out = Vec::with_capacity(4 + (1 + self.h.len()) * COMPRESSED_G1_LEN);
        out.extend_from_slice(&count.to_le_bytes());
        write_compressed(&self.h0, &mut out)?;
        for hi in &self.h {
            write_compressed(hi, &mut out)?;
        }
        Ok(out)
    }

    /// Deserialize compressed `PublicGenerators`, failing closed on malformed points or trailing bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, BbsError> {
        let mut cursor = 0usize;
        let count = read_u32_le(bytes, &mut cursor)? as usize;
        let h0 = read_compressed_g1(bytes, &mut cursor)?;

        let remaining = bytes.len() - cursor;
        let expected_rem = count
            .checked_mul(COMPRESSED_G1_LEN)
            .ok_or_else(|| BbsError::SerializationError("generator count overflow".to_string()))?;
        if remaining != expected_rem {
            return Err(BbsError::SerializationError(format!(
                "generator byte length mismatch: expected {expected_rem} remaining bytes, got {remaining}"
            )));
        }

        let mut h = Vec::with_capacity(count);
        for _ in 0..count {
            h.push(read_compressed_g1(bytes, &mut cursor)?);
        }

        let gens = Self { h0, h };
        gens.validate()?;
        Ok(gens)
    }
}
