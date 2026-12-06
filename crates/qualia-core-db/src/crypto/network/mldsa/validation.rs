//! Fail-closed FIPS 204 ML-DSA secret key coefficient and zeroization checks.

use subtle::ConstantTimeEq;

use crate::crypto::network::errors::CryptoError;

use super::variant::MlDsaVariant;

#[inline]
pub(crate) fn is_all_zero(bytes: &[u8]) -> bool {
    let acc = bytes.iter().fold(0u8, |acc, &b| acc | b);
    bool::from(acc.ct_eq(&0u8))
}

/// Validates packed `s1 || s2` polynomial coefficients in `sk[128..]` against
/// FIPS 204 §5.2 `[-eta, eta]` bounds (preventing `fips204`'s `bit_unpack`
/// `[-5, 2]` / `[-11, 4]` range-check bug).
pub(crate) fn validate_s1_s2_bounds(
    variant: MlDsaVariant,
    bytes: &[u8],
) -> Result<(), CryptoError> {
    if bytes.len() != variant.sk_len() {
        return Err(CryptoError::Malformed);
    }
    match variant {
        // ML-DSA-44: eta=2, l=4, k=4 -> 8 * 96 = 768 bytes at [128..896]
        MlDsaVariant::MlDsa44 => validate_eta2_packed(&bytes[128..896]),
        // ML-DSA-65: eta=4, l=5, k=6 -> 11 * 128 = 1408 bytes at [128..1536]
        MlDsaVariant::MlDsa65 => validate_eta4_packed(&bytes[128..1536]),
        // ML-DSA-87: eta=2, l=7, k=8 -> 15 * 96 = 1440 bytes at [128..1568]
        MlDsaVariant::MlDsa87 => validate_eta2_packed(&bytes[128..1568]),
    }
}

fn validate_eta2_packed(s_bytes: &[u8]) -> Result<(), CryptoError> {
    if !s_bytes.len().is_multiple_of(3) {
        return Err(CryptoError::Malformed);
    }
    let mut bad = 0u32;
    for chunk in s_bytes.chunks_exact(3) {
        let word =
            u32::from(chunk[0]) | (u32::from(chunk[1]) << 8) | (u32::from(chunk[2]) << 16);
        let mut shift = 0u32;
        while shift < 24 {
            let nibble = (word >> shift) & 0x07;
            // Valid 3-bit values for eta=2 are 0..=4 (encoding [2, 1, 0, -1, -2]).
            bad |= u32::from(nibble > 4);
            shift += 3;
        }
    }
    if bad != 0 {
        return Err(CryptoError::Malformed);
    }
    Ok(())
}

fn validate_eta4_packed(s_bytes: &[u8]) -> Result<(), CryptoError> {
    let mut bad = 0u8;
    for &b in s_bytes {
        let lo = b & 0x0f;
        let hi = b >> 4;
        // Valid 4-bit nibbles for eta=4 are 0..=8 (encoding [4, ..., -4]).
        bad |= u8::from(lo > 8) | u8::from(hi > 8);
    }
    if bad != 0 {
        return Err(CryptoError::Malformed);
    }
    Ok(())
}
