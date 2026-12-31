//! FIPS 205 (SLH-DSA) parameter-set and pre-hash descriptors.

use super::super::types::{
    AlgorithmSpec, SLH_DSA_128F_SIG_LEN, SLH_DSA_128S_SIG_LEN, SLH_DSA_128_PK_LEN,
    SLH_DSA_128_SK_LEN, SLH_DSA_192F_SIG_LEN, SLH_DSA_192S_SIG_LEN, SLH_DSA_192_PK_LEN,
    SLH_DSA_192_SK_LEN, SLH_DSA_256F_SIG_LEN, SLH_DSA_256S_SIG_LEN, SLH_DSA_256_PK_LEN,
    SLH_DSA_256_SK_LEN,
};

/// All 12 FIPS 205 SLH-DSA parameter sets (SHA2 and SHAKE families across
/// categories 1, 3, and 5, in small `-s` and fast `-f` trade-offs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SlhDsaVariant {
    Sha2_128s,
    Sha2_128f,
    Sha2_192s,
    Sha2_192f,
    Sha2_256s,
    Sha2_256f,
    Shake128s,
    Shake128f,
    Shake192s,
    Shake192f,
    Shake256s,
    Shake256f,
}

impl SlhDsaVariant {
    /// Canonical list of all 12 FIPS 205 parameter sets.
    pub const ALL: [Self; 12] = [
        Self::Sha2_128s,
        Self::Sha2_128f,
        Self::Sha2_192s,
        Self::Sha2_192f,
        Self::Sha2_256s,
        Self::Sha2_256f,
        Self::Shake128s,
        Self::Shake128f,
        Self::Shake192s,
        Self::Shake192f,
        Self::Shake256s,
        Self::Shake256f,
    ];

    /// Security parameter `n` in bytes (seed / hash output size: 16, 24, or 32).
    pub const fn n(self) -> usize {
        match self {
            Self::Sha2_128s | Self::Sha2_128f | Self::Shake128s | Self::Shake128f => 16,
            Self::Sha2_192s | Self::Sha2_192f | Self::Shake192s | Self::Shake192f => 24,
            Self::Sha2_256s | Self::Sha2_256f | Self::Shake256s | Self::Shake256f => 32,
        }
    }

    /// Public key length in bytes (`2 * n`).
    pub const fn pk_len(self) -> usize {
        match self {
            Self::Sha2_128s | Self::Sha2_128f | Self::Shake128s | Self::Shake128f => {
                SLH_DSA_128_PK_LEN
            }
            Self::Sha2_192s | Self::Sha2_192f | Self::Shake192s | Self::Shake192f => {
                SLH_DSA_192_PK_LEN
            }
            Self::Sha2_256s | Self::Sha2_256f | Self::Shake256s | Self::Shake256f => {
                SLH_DSA_256_PK_LEN
            }
        }
    }

    /// Secret key length in bytes (`4 * n`).
    pub const fn sk_len(self) -> usize {
        match self {
            Self::Sha2_128s | Self::Sha2_128f | Self::Shake128s | Self::Shake128f => {
                SLH_DSA_128_SK_LEN
            }
            Self::Sha2_192s | Self::Sha2_192f | Self::Shake192s | Self::Shake192f => {
                SLH_DSA_192_SK_LEN
            }
            Self::Sha2_256s | Self::Sha2_256f | Self::Shake256s | Self::Shake256f => {
                SLH_DSA_256_SK_LEN
            }
        }
    }

    /// Signature length in bytes.
    pub const fn sig_len(self) -> usize {
        match self {
            Self::Sha2_128s | Self::Shake128s => SLH_DSA_128S_SIG_LEN,
            Self::Sha2_128f | Self::Shake128f => SLH_DSA_128F_SIG_LEN,
            Self::Sha2_192s | Self::Shake192s => SLH_DSA_192S_SIG_LEN,
            Self::Sha2_192f | Self::Shake192f => SLH_DSA_192F_SIG_LEN,
            Self::Sha2_256s | Self::Shake256s => SLH_DSA_256S_SIG_LEN,
            Self::Sha2_256f | Self::Shake256f => SLH_DSA_256F_SIG_LEN,
        }
    }

    /// NIST PQC security category (1, 3, or 5).
    pub const fn security_category(self) -> u8 {
        match self {
            Self::Sha2_128s | Self::Sha2_128f | Self::Shake128s | Self::Shake128f => 1,
            Self::Sha2_192s | Self::Sha2_192f | Self::Shake192s | Self::Shake192f => 3,
            Self::Sha2_256s | Self::Sha2_256f | Self::Shake256s | Self::Shake256f => 5,
        }
    }

    /// True for small-signature (`-s`) variants.
    pub const fn is_small(self) -> bool {
        matches!(
            self,
            Self::Sha2_128s
                | Self::Sha2_192s
                | Self::Sha2_256s
                | Self::Shake128s
                | Self::Shake192s
                | Self::Shake256s
        )
    }

    /// True for fast-signing (`-f`) variants.
    pub const fn is_fast(self) -> bool {
        !self.is_small()
    }

    /// True for SHA2-instantiated parameter sets.
    pub const fn is_sha2(self) -> bool {
        matches!(
            self,
            Self::Sha2_128s
                | Self::Sha2_128f
                | Self::Sha2_192s
                | Self::Sha2_192f
                | Self::Sha2_256s
                | Self::Sha2_256f
        )
    }

    /// True for SHAKE-instantiated parameter sets.
    pub const fn is_shake(self) -> bool {
        !self.is_sha2()
    }

    /// Canonical FIPS 205 / NIST ACVP parameter set name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sha2_128s => "SLH-DSA-SHA2-128s",
            Self::Sha2_128f => "SLH-DSA-SHA2-128f",
            Self::Sha2_192s => "SLH-DSA-SHA2-192s",
            Self::Sha2_192f => "SLH-DSA-SHA2-192f",
            Self::Sha2_256s => "SLH-DSA-SHA2-256s",
            Self::Sha2_256f => "SLH-DSA-SHA2-256f",
            Self::Shake128s => "SLH-DSA-SHAKE-128s",
            Self::Shake128f => "SLH-DSA-SHAKE-128f",
            Self::Shake192s => "SLH-DSA-SHAKE-192s",
            Self::Shake192f => "SLH-DSA-SHAKE-192f",
            Self::Shake256s => "SLH-DSA-SHAKE-256s",
            Self::Shake256f => "SLH-DSA-SHAKE-256f",
        }
    }

    /// Parses an ACVP / FIPS 205 parameter set string.
    pub fn from_acvp_name(name: &str) -> Option<Self> {
        match name {
            "SLH-DSA-SHA2-128s" => Some(Self::Sha2_128s),
            "SLH-DSA-SHA2-128f" => Some(Self::Sha2_128f),
            "SLH-DSA-SHA2-192s" => Some(Self::Sha2_192s),
            "SLH-DSA-SHA2-192f" => Some(Self::Sha2_192f),
            "SLH-DSA-SHA2-256s" => Some(Self::Sha2_256s),
            "SLH-DSA-SHA2-256f" => Some(Self::Sha2_256f),
            "SLH-DSA-SHAKE-128s" => Some(Self::Shake128s),
            "SLH-DSA-SHAKE-128f" => Some(Self::Shake128f),
            "SLH-DSA-SHAKE-192s" => Some(Self::Shake192s),
            "SLH-DSA-SHAKE-192f" => Some(Self::Shake192f),
            "SLH-DSA-SHAKE-256s" => Some(Self::Shake256s),
            "SLH-DSA-SHAKE-256f" => Some(Self::Shake256f),
            _ => None,
        }
    }

    /// Network `AlgorithmSpec` descriptor for this parameter set.
    pub const fn algorithm_spec(self) -> AlgorithmSpec {
        match self {
            Self::Sha2_128s => AlgorithmSpec::SLH_DSA_SHA2_128S,
            Self::Sha2_128f => AlgorithmSpec::SLH_DSA_SHA2_128F,
            Self::Sha2_192s => AlgorithmSpec::SLH_DSA_SHA2_192S,
            Self::Sha2_192f => AlgorithmSpec::SLH_DSA_SHA2_192F,
            Self::Sha2_256s => AlgorithmSpec::SLH_DSA_SHA2_256S,
            Self::Sha2_256f => AlgorithmSpec::SLH_DSA_SHA2_256F,
            Self::Shake128s => AlgorithmSpec::SLH_DSA_SHAKE_128S,
            Self::Shake128f => AlgorithmSpec::SLH_DSA_SHAKE_128F,
            Self::Shake192s => AlgorithmSpec::SLH_DSA_SHAKE_192S,
            Self::Shake192f => AlgorithmSpec::SLH_DSA_SHAKE_192F,
            Self::Shake256s => AlgorithmSpec::SLH_DSA_SHAKE_256S,
            Self::Shake256f => AlgorithmSpec::SLH_DSA_SHAKE_256F,
        }
    }
}

/// Supported pre-hash functions for `HashSLH-DSA` (FIPS 205 Algorithm 23 / 25).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HashSlhDsaAlg {
    Sha256,
    Sha512,
    Shake128,
    Shake256,
}

impl HashSlhDsaAlg {
    /// Converts to `fips205::Ph`.
    #[cfg(feature = "pqc-slh-dsa")]
    pub const fn to_fips205(self) -> fips205::Ph {
        match self {
            Self::Sha256 => fips205::Ph::SHA256,
            Self::Sha512 => fips205::Ph::SHA512,
            Self::Shake128 => fips205::Ph::SHAKE128,
            Self::Shake256 => fips205::Ph::SHAKE256,
        }
    }

    /// Digest / XOF output byte length bound by FIPS 205.
    pub const fn digest_len(self) -> usize {
        match self {
            Self::Sha256 | Self::Shake128 => 32,
            Self::Sha512 | Self::Shake256 => 64,
        }
    }

    /// DER-encoded NIST hash algorithm OID.
    pub const fn oid(self) -> &'static [u8; 11] {
        match self {
            Self::Sha256 => &[0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01],
            Self::Sha512 => &[0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x03],
            Self::Shake128 => &[0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x0B],
            Self::Shake256 => &[0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x0C],
        }
    }
}
