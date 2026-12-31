//! Network-facing crypto types. Full digests; compact hashes stay in QDNF types.

use crate::net::qdnf::errors::QdnfError;

pub const SHA384_LEN: usize = 48;
pub const X25519_LEN: usize = 32;
pub const AEAD_KEY_LEN: usize = 32;
pub const AEAD_NONCE_LEN: usize = 12;
pub const AEAD_TAG_LEN: usize = 16;
pub const ML_KEM_512_PK_LEN: usize = 800;
pub const ML_KEM_512_SK_LEN: usize = 1632;
pub const ML_KEM_512_CT_LEN: usize = 768;
pub const ML_KEM_768_PK_LEN: usize = 1184;
pub const ML_KEM_768_SK_LEN: usize = 2400;
pub const ML_KEM_768_CT_LEN: usize = 1088;
pub const ML_KEM_1024_PK_LEN: usize = 1568;
pub const ML_KEM_1024_SK_LEN: usize = 3168;
pub const ML_KEM_1024_CT_LEN: usize = 1568;
pub const ML_KEM_SS_LEN: usize = 32;
pub const ML_DSA_44_PK_LEN: usize = 1312;
pub const ML_DSA_44_SK_LEN: usize = 2560;
pub const ML_DSA_44_SIG_LEN: usize = 2420;
pub const ML_DSA_65_PK_LEN: usize = 1952;
pub const ML_DSA_65_SK_LEN: usize = 4032;
pub const ML_DSA_65_SIG_LEN: usize = 3309;
pub const ML_DSA_87_PK_LEN: usize = 2592;
pub const ML_DSA_87_SK_LEN: usize = 4896;
pub const ML_DSA_87_SIG_LEN: usize = 4627;
pub const SLH_DSA_128_PK_LEN: usize = 32;
pub const SLH_DSA_128_SK_LEN: usize = 64;
pub const SLH_DSA_192_PK_LEN: usize = 48;
pub const SLH_DSA_192_SK_LEN: usize = 96;
pub const SLH_DSA_256_PK_LEN: usize = 64;
pub const SLH_DSA_256_SK_LEN: usize = 128;
pub const SLH_DSA_128S_SIG_LEN: usize = 7856;
pub const SLH_DSA_128F_SIG_LEN: usize = 17088;
pub const SLH_DSA_192S_SIG_LEN: usize = 16224;
pub const SLH_DSA_192F_SIG_LEN: usize = 35664;
pub const SLH_DSA_256S_SIG_LEN: usize = 29792;
pub const SLH_DSA_256F_SIG_LEN: usize = 49856;
pub const ED25519_PK_LEN: usize = 32;
pub const ED25519_SK_LEN: usize = 32;
pub const ED25519_SIG_LEN: usize = 64;

/// Purpose labels bound into every provider grant.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPurpose {
    QLinkEphemeral = 1,
    QLinkAead = 2,
    QSessionEphemeral = 3,
    QSessionAead = 4,
    ControllerSign = 5,
    RouteUpdate = 6,
    RecordSign = 7,
    DiscoveryHmac = 8,
    ObjectContent = 9,
    ObjectRecipient = 10,
}

/// Machine-readable NIST Post-Quantum Security Category.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NistSecurityLevel {
    Classical = 0,
    L1 = 1,
    L2 = 2,
    L3 = 3,
    L5 = 5,
}

/// Alias for [`NistSecurityLevel`].
pub type SecurityLevel = NistSecurityLevel;

/// CNSA 2.0 classical-only algorithm sunset (2030-01-01T00:00:00Z).
pub const CLASSICAL_SUNSET_UNIX: u64 = 1_893_456_000;
/// NIST Category 1/3 transition sunset (2035-01-01T00:00:00Z).
pub const TRANSITION_SUNSET_UNIX: u64 = 2_051_222_400;

/// Typed algorithm/length pair with NIST security level, CNSA 2.0 compliance, and sunset policy.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlgorithmSpec {
    pub algorithm: u16,
    pub length: u16,
}

impl AlgorithmSpec {
    pub const SHA384: Self = Self {
        algorithm: 1,
        length: SHA384_LEN as u16,
    };
    pub const X25519: Self = Self {
        algorithm: 4,
        length: X25519_LEN as u16,
    };
    pub const ML_KEM_768: Self = Self {
        algorithm: 5,
        length: ML_KEM_768_PK_LEN as u16,
    };
    pub const ML_KEM_1024: Self = Self {
        algorithm: 6,
        length: ML_KEM_1024_PK_LEN as u16,
    };
    pub const ML_DSA_65: Self = Self {
        algorithm: 7,
        length: ML_DSA_65_PK_LEN as u16,
    };
    pub const ML_DSA_87: Self = Self {
        algorithm: 8,
        length: ML_DSA_87_PK_LEN as u16,
    };
    pub const ML_KEM_512: Self = Self {
        algorithm: 9,
        length: ML_KEM_512_PK_LEN as u16,
    };
    pub const ML_DSA_44: Self = Self {
        algorithm: 10,
        length: ML_DSA_44_PK_LEN as u16,
    };
    pub const SLH_DSA_SHA2_128S: Self = Self {
        algorithm: 11,
        length: SLH_DSA_128_PK_LEN as u16,
    };
    pub const SLH_DSA_SHA2_128F: Self = Self {
        algorithm: 12,
        length: SLH_DSA_128_PK_LEN as u16,
    };
    pub const SLH_DSA_SHA2_192S: Self = Self {
        algorithm: 13,
        length: SLH_DSA_192_PK_LEN as u16,
    };
    pub const SLH_DSA_SHA2_192F: Self = Self {
        algorithm: 14,
        length: SLH_DSA_192_PK_LEN as u16,
    };
    pub const SLH_DSA_SHA2_256S: Self = Self {
        algorithm: 15,
        length: SLH_DSA_256_PK_LEN as u16,
    };
    pub const SLH_DSA_SHA2_256F: Self = Self {
        algorithm: 16,
        length: SLH_DSA_256_PK_LEN as u16,
    };
    pub const SLH_DSA_SHAKE_128S: Self = Self {
        algorithm: 17,
        length: SLH_DSA_128_PK_LEN as u16,
    };
    pub const SLH_DSA_SHAKE_128F: Self = Self {
        algorithm: 18,
        length: SLH_DSA_128_PK_LEN as u16,
    };
    pub const SLH_DSA_SHAKE_192S: Self = Self {
        algorithm: 19,
        length: SLH_DSA_192_PK_LEN as u16,
    };
    pub const SLH_DSA_SHAKE_192F: Self = Self {
        algorithm: 20,
        length: SLH_DSA_192_PK_LEN as u16,
    };
    pub const SLH_DSA_SHAKE_256S: Self = Self {
        algorithm: 21,
        length: SLH_DSA_256_PK_LEN as u16,
    };
    pub const SLH_DSA_SHAKE_256F: Self = Self {
        algorithm: 22,
        length: SLH_DSA_256_PK_LEN as u16,
    };
    pub const X_WING: Self = Self {
        algorithm: 23,
        length: (ML_KEM_768_PK_LEN + X25519_LEN) as u16,
    };
    pub const CNSA2_HYBRID_KEM: Self = Self {
        algorithm: 24,
        length: (ML_KEM_1024_PK_LEN + X25519_LEN) as u16,
    };
    pub const FN_DSA_512: Self = Self {
        algorithm: 25,
        length: 897,
    };
    pub const FN_DSA_1024: Self = Self {
        algorithm: 26,
        length: 1793,
    };
    pub const HQC_128: Self = Self {
        algorithm: 27,
        length: 2241,
    };
    pub const HQC_192: Self = Self {
        algorithm: 28,
        length: 4514,
    };
    pub const HQC_256: Self = Self {
        algorithm: 29,
        length: 7237,
    };
    pub const STATEFUL_HBS: Self = Self {
        algorithm: 30,
        length: 56,
    };

    /// CNSA 2.0 hybrid defense-in-depth mandate: a single algorithm is never enough.
    #[inline]
    pub const fn single_algorithm_is_enough() -> bool {
        false
    }

    /// Machine-readable NIST security category for this algorithm specification.
    #[inline]
    pub const fn nist_level(self) -> NistSecurityLevel {
        match self.algorithm {
            4 => NistSecurityLevel::Classical,
            9 | 11 | 12 | 17 | 18 | 25 | 27 => NistSecurityLevel::L1,
            10 => NistSecurityLevel::L2,
            5 | 7 | 13 | 14 | 19 | 20 | 23 | 28 => NistSecurityLevel::L3,
            1 | 6 | 8 | 15 | 16 | 21 | 22 | 24 | 26 | 29 | 30 => NistSecurityLevel::L5,
            _ => NistSecurityLevel::Classical,
        }
    }

    /// True iff this primitive satisfies NSA CNSA 2.0 baseline requirements.
    #[inline]
    pub const fn cnsa_2_0_compliant(self) -> bool {
        matches!(
            self.algorithm,
            1 | 6 | 8 | 15 | 16 | 21 | 22 | 24 | 30
        )
    }

    /// Optional deprecation / sunset UNIX timestamp (exclusive upper bound).
    #[inline]
    pub const fn sunset_epoch(self) -> Option<u64> {
        match self.algorithm {
            4 => Some(CLASSICAL_SUNSET_UNIX),
            5 | 7 | 9 | 10 | 11 | 12 | 13 | 14 | 17 | 18 | 19 | 20 | 23 | 25 | 27 | 28 => {
                Some(TRANSITION_SUNSET_UNIX)
            }
            1 | 6 | 8 | 15 | 16 | 21 | 22 | 24 | 26 | 29 | 30 => None,
            _ => Some(0),
        }
    }

    /// Returns `true` iff this algorithm is active (not sunset) at `unix_epoch`.
    #[inline]
    pub const fn is_active_at_epoch(self, unix_epoch: u64) -> bool {
        match self.sunset_epoch() {
            Some(sunset) => unix_epoch < sunset,
            None => true,
        }
    }

    /// Asserts `actual_len` equals the declared length; `Range` error otherwise.
    pub fn check(self, actual_len: usize) -> Result<(), QdnfError> {
        if actual_len != self.length as usize {
            return Err(QdnfError::Range);
        }
        Ok(())
    }

    /// Asserts both exact length AND that this algorithm is not sunset at `unix_epoch`.
    pub fn check_at_epoch(self, actual_len: usize, unix_epoch: u64) -> Result<(), QdnfError> {
        self.check(actual_len)?;
        if !self.is_active_at_epoch(unix_epoch) {
            return Err(QdnfError::Expired);
        }
        Ok(())
    }
}

/// Key epoch bound to a controller and purpose.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEpoch {
    pub purpose: KeyPurpose,
    pub epoch: u64,
    pub controller: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn algorithm_spec_checks_expected_lengths_and_rejects_mismatches() {
        let specs: &[(AlgorithmSpec, usize)] = &[
            (AlgorithmSpec::SHA384, SHA384_LEN),
            (AlgorithmSpec::X25519, X25519_LEN),
            (AlgorithmSpec::ML_KEM_512, ML_KEM_512_PK_LEN),
            (AlgorithmSpec::ML_KEM_768, ML_KEM_768_PK_LEN),
            (AlgorithmSpec::ML_KEM_1024, ML_KEM_1024_PK_LEN),
            (AlgorithmSpec::ML_DSA_44, ML_DSA_44_PK_LEN),
            (AlgorithmSpec::ML_DSA_65, ML_DSA_65_PK_LEN),
            (AlgorithmSpec::ML_DSA_87, ML_DSA_87_PK_LEN),
            (AlgorithmSpec::SLH_DSA_SHA2_128S, SLH_DSA_128_PK_LEN),
            (AlgorithmSpec::SLH_DSA_SHA2_128F, SLH_DSA_128_PK_LEN),
            (AlgorithmSpec::SLH_DSA_SHA2_192S, SLH_DSA_192_PK_LEN),
            (AlgorithmSpec::SLH_DSA_SHA2_192F, SLH_DSA_192_PK_LEN),
            (AlgorithmSpec::SLH_DSA_SHA2_256S, SLH_DSA_256_PK_LEN),
            (AlgorithmSpec::SLH_DSA_SHA2_256F, SLH_DSA_256_PK_LEN),
            (AlgorithmSpec::SLH_DSA_SHAKE_128S, SLH_DSA_128_PK_LEN),
            (AlgorithmSpec::SLH_DSA_SHAKE_128F, SLH_DSA_128_PK_LEN),
            (AlgorithmSpec::SLH_DSA_SHAKE_192S, SLH_DSA_192_PK_LEN),
            (AlgorithmSpec::SLH_DSA_SHAKE_192F, SLH_DSA_192_PK_LEN),
            (AlgorithmSpec::SLH_DSA_SHAKE_256S, SLH_DSA_256_PK_LEN),
            (AlgorithmSpec::SLH_DSA_SHAKE_256F, SLH_DSA_256_PK_LEN),
        ];

        for (i, &(spec, expected_len)) in specs.iter().enumerate() {
            assert_eq!(spec.check(expected_len), Ok(()));
            assert_eq!(spec.check(expected_len.saturating_sub(1)), Err(QdnfError::Range));
            assert_eq!(spec.check(expected_len + 1), Err(QdnfError::Range));
            for &(other, _) in &specs[i + 1..] {
                assert_ne!(
                    spec.algorithm, other.algorithm,
                    "duplicate AlgorithmSpec id: {}",
                    spec.algorithm
                );
            }
        }
    }

    #[test]
    fn fips_length_constants_match_upstream_crates() {
        #[cfg(feature = "pqc-ml-kem-512")]
        {
            assert_eq!(ML_KEM_512_PK_LEN, fips203::ml_kem_512::EK_LEN);
            assert_eq!(ML_KEM_512_SK_LEN, fips203::ml_kem_512::DK_LEN);
            assert_eq!(ML_KEM_512_CT_LEN, fips203::ml_kem_512::CT_LEN);
        }

        #[cfg(feature = "pqc-ml-dsa-44")]
        {
            assert_eq!(ML_DSA_44_PK_LEN, fips204::ml_dsa_44::PK_LEN);
            assert_eq!(ML_DSA_44_SK_LEN, fips204::ml_dsa_44::SK_LEN);
            assert_eq!(ML_DSA_44_SIG_LEN, fips204::ml_dsa_44::SIG_LEN);
        }

        #[cfg(feature = "pqc-slh-dsa")]
        {
            assert_eq!(SLH_DSA_128_PK_LEN, fips205::slh_dsa_sha2_128s::PK_LEN);
            assert_eq!(SLH_DSA_128_SK_LEN, fips205::slh_dsa_sha2_128s::SK_LEN);
            assert_eq!(SLH_DSA_128S_SIG_LEN, fips205::slh_dsa_sha2_128s::SIG_LEN);
            assert_eq!(SLH_DSA_128F_SIG_LEN, fips205::slh_dsa_sha2_128f::SIG_LEN);
            assert_eq!(SLH_DSA_128S_SIG_LEN, fips205::slh_dsa_shake_128s::SIG_LEN);
            assert_eq!(SLH_DSA_128F_SIG_LEN, fips205::slh_dsa_shake_128f::SIG_LEN);

            assert_eq!(SLH_DSA_192_PK_LEN, fips205::slh_dsa_sha2_192s::PK_LEN);
            assert_eq!(SLH_DSA_192_SK_LEN, fips205::slh_dsa_sha2_192s::SK_LEN);
            assert_eq!(SLH_DSA_192S_SIG_LEN, fips205::slh_dsa_sha2_192s::SIG_LEN);
            assert_eq!(SLH_DSA_192F_SIG_LEN, fips205::slh_dsa_sha2_192f::SIG_LEN);
            assert_eq!(SLH_DSA_192S_SIG_LEN, fips205::slh_dsa_shake_192s::SIG_LEN);
            assert_eq!(SLH_DSA_192F_SIG_LEN, fips205::slh_dsa_shake_192f::SIG_LEN);

            assert_eq!(SLH_DSA_256_PK_LEN, fips205::slh_dsa_sha2_256s::PK_LEN);
            assert_eq!(SLH_DSA_256_SK_LEN, fips205::slh_dsa_sha2_256s::SK_LEN);
            assert_eq!(SLH_DSA_256S_SIG_LEN, fips205::slh_dsa_sha2_256s::SIG_LEN);
            assert_eq!(SLH_DSA_256F_SIG_LEN, fips205::slh_dsa_sha2_256f::SIG_LEN);
            assert_eq!(SLH_DSA_256S_SIG_LEN, fips205::slh_dsa_shake_256s::SIG_LEN);
            assert_eq!(SLH_DSA_256F_SIG_LEN, fips205::slh_dsa_shake_256f::SIG_LEN);
        }
    }
}
