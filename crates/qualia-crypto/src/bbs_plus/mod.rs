//! BBS+ Pairing-Based Signatures and Unlinkable Selective-Disclosure Proofs over BLS12-381.
//!
//! Copyright (c) 2026 Timothy Charles Holborn
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
//!
//! Implements standard Au-Susilo-Mu / Camenisch-Lysyanskaya BBS+ multi-message
//! signatures over BLS12-381 with deterministic RFC 9380 hash-to-G1 generators and
//! unlinkable Fiat-Shamir Schnorr zero-knowledge selective-disclosure proofs.
//! All deserialization and verification routines are strictly **fail-closed**.

pub mod generators;
pub mod proof;
pub mod signature;

#[cfg(test)]
mod tests;

use core::fmt;

use ark_bls12_381::{Fr, G1Affine, G2Affine};
use ark_ec::AffineRepr;
use ark_serialize::{CanonicalDeserialize, CanonicalSerialize};

pub use generators::{hash_to_g1, message_to_fr, PublicGenerators};
pub use proof::{create_proof, verify_proof, BbsSelectiveDisclosureProof};
pub use signature::{generate_keypair, sign, verify, BbsPublicKey, BbsSecretKey, BbsSignature};

pub(crate) const COMPRESSED_FR_LEN: usize = 32;
pub(crate) const COMPRESSED_G1_LEN: usize = 48;
pub(crate) const COMPRESSED_G2_LEN: usize = 96;

/// Error type for BBS+ key, signature, and selective-disclosure proof operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BbsError {
    /// Generator count is smaller than the message vector length.
    InsufficientGenerators { required: usize, available: usize },
    /// Curve point is the point at infinity, not on the curve, or outside the prime-order subgroup.
    InvalidPoint,
    /// Compressed serialization failed or contained malformed, non-canonical, or trailing bytes.
    SerializationError(String),
    /// Scalar is zero or degenerate when a non-zero invertible scalar is required.
    InvalidScalar,
    /// Disclosed index set is out of bounds, duplicated, unsorted, or mismatched.
    InvalidDisclosureSet,
    /// Proof response vector length does not match the number of hidden messages.
    ResponseCountMismatch { expected: usize, actual: usize },
    /// Cryptographic signature or zero-knowledge proof check failed.
    VerificationFailed,
    /// Deterministic hash-to-curve failed to yield a valid non-identity subgroup element.
    HashToCurveFailed,
}

impl fmt::Display for BbsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InsufficientGenerators {
                required,
                available,
            } => write!(
                f,
                "insufficient BBS+ generators: required {required}, available {available}"
            ),
            Self::InvalidPoint => write!(
                f,
                "invalid BBS+ curve point (identity, off-curve, or wrong subgroup)"
            ),
            Self::SerializationError(msg) => write!(f, "BBS+ serialization error: {msg}"),
            Self::InvalidScalar => write!(f, "invalid or degenerate BBS+ scalar"),
            Self::InvalidDisclosureSet => write!(f, "invalid BBS+ disclosed index set"),
            Self::ResponseCountMismatch { expected, actual } => write!(
                f,
                "BBS+ proof response count mismatch: expected {expected}, got {actual}"
            ),
            Self::VerificationFailed => write!(f, "BBS+ verification failed"),
            Self::HashToCurveFailed => write!(f, "BBS+ hash-to-G1 failed"),
        }
    }
}

impl std::error::Error for BbsError {}

/// Verify that a `G1Affine` point is on-curve, in the prime-order subgroup, and non-identity.
#[inline]
pub(crate) fn is_valid_non_identity_g1(point: &G1Affine) -> bool {
    !point.is_zero() && point.is_on_curve() && point.is_in_correct_subgroup_assuming_on_curve()
}

/// Verify that a `G2Affine` point is on-curve, in the prime-order subgroup, and non-identity.
#[inline]
pub(crate) fn is_valid_non_identity_g2(point: &G2Affine) -> bool {
    !point.is_zero() && point.is_on_curve() && point.is_in_correct_subgroup_assuming_on_curve()
}

/// Read an exact sub-slice from `bytes` starting at `*cursor` without panicking.
#[inline]
pub(crate) fn read_exact_slice<'a>(
    bytes: &'a [u8],
    cursor: &mut usize,
    len: usize,
) -> Result<&'a [u8], BbsError> {
    let end = cursor
        .checked_add(len)
        .ok_or_else(|| BbsError::SerializationError("byte offset overflow".to_string()))?;
    if end > bytes.len() {
        return Err(BbsError::SerializationError(format!(
            "unexpected EOF: need {len} bytes at offset {}, total {}",
            *cursor,
            bytes.len()
        )));
    }
    let slice = &bytes[*cursor..end];
    *cursor = end;
    Ok(slice)
}

/// Append compressed canonical serialization of an arkworks value into `out`.
#[inline]
pub(crate) fn write_compressed<T: CanonicalSerialize>(
    val: &T,
    out: &mut Vec<u8>,
) -> Result<(), BbsError> {
    val.serialize_compressed(out)
        .map_err(|e| BbsError::SerializationError(e.to_string()))
}

/// Read a compressed G1 point with on-curve and subgroup validation.
#[inline]
pub(crate) fn read_compressed_g1(bytes: &[u8], cursor: &mut usize) -> Result<G1Affine, BbsError> {
    let slice = read_exact_slice(bytes, cursor, COMPRESSED_G1_LEN)?;
    G1Affine::deserialize_compressed(slice).map_err(|e| BbsError::SerializationError(e.to_string()))
}

/// Read a compressed Fr scalar with canonical modulus validation.
#[inline]
pub(crate) fn read_compressed_fr(bytes: &[u8], cursor: &mut usize) -> Result<Fr, BbsError> {
    let slice = read_exact_slice(bytes, cursor, COMPRESSED_FR_LEN)?;
    Fr::deserialize_compressed(slice).map_err(|e| BbsError::SerializationError(e.to_string()))
}

/// Read a little-endian `u32` from `bytes` at `*cursor`.
#[inline]
pub(crate) fn read_u32_le(bytes: &[u8], cursor: &mut usize) -> Result<u32, BbsError> {
    let slice = read_exact_slice(bytes, cursor, 4)?;
    Ok(u32::from_le_bytes(slice.try_into().unwrap()))
}
