//! FIPS 205 (SLH-DSA) key and signature types and key generation entry points.

use core::fmt;

#[cfg(feature = "pqc-slh-dsa")]
use fips205::traits::{KeyGen, SerDes};
use subtle::{Choice, ConstantTimeEq};
use zeroize::{Zeroize, ZeroizeOnDrop};
#[cfg(feature = "pqc-slh-dsa")]
use zeroize::Zeroizing;

use super::super::errors::CryptoError;
use super::super::types::{SLH_DSA_256_PK_LEN, SLH_DSA_256_SK_LEN};
use super::variant::SlhDsaVariant;

pub const SLH_DSA_MAX_PK_LEN: usize = SLH_DSA_256_PK_LEN;
pub const SLH_DSA_MAX_SK_LEN: usize = SLH_DSA_256_SK_LEN;
pub const SLH_DSA_MAX_CTX_LEN: usize = 255;

#[cfg(feature = "pqc-slh-dsa")]
macro_rules! with_slh_variant {
    ($variant:expr, $m:ident => $body:expr) => {
        match $variant {
            SlhDsaVariant::Sha2_128s => {
                use fips205::slh_dsa_sha2_128s as $m;
                $body
            }
            SlhDsaVariant::Sha2_128f => {
                use fips205::slh_dsa_sha2_128f as $m;
                $body
            }
            SlhDsaVariant::Sha2_192s => {
                use fips205::slh_dsa_sha2_192s as $m;
                $body
            }
            SlhDsaVariant::Sha2_192f => {
                use fips205::slh_dsa_sha2_192f as $m;
                $body
            }
            SlhDsaVariant::Sha2_256s => {
                use fips205::slh_dsa_sha2_256s as $m;
                $body
            }
            SlhDsaVariant::Sha2_256f => {
                use fips205::slh_dsa_sha2_256f as $m;
                $body
            }
            SlhDsaVariant::Shake128s => {
                use fips205::slh_dsa_shake_128s as $m;
                $body
            }
            SlhDsaVariant::Shake128f => {
                use fips205::slh_dsa_shake_128f as $m;
                $body
            }
            SlhDsaVariant::Shake192s => {
                use fips205::slh_dsa_shake_192s as $m;
                $body
            }
            SlhDsaVariant::Shake192f => {
                use fips205::slh_dsa_shake_192f as $m;
                $body
            }
            SlhDsaVariant::Shake256s => {
                use fips205::slh_dsa_shake_256s as $m;
                $body
            }
            SlhDsaVariant::Shake256f => {
                use fips205::slh_dsa_shake_256f as $m;
                $body
            }
        }
    };
}

/// Zeroized-on-drop FIPS 205 secret key with redacted `Debug` and constant-time equality.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct SlhDsaSecretKey {
    #[zeroize(skip)]
    pub(super) variant: SlhDsaVariant,
    bytes: [u8; SLH_DSA_MAX_SK_LEN],
}

impl fmt::Debug for SlhDsaSecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SlhDsaSecretKey")
            .field("variant", &self.variant)
            .field("bytes", &"[REDACTED]")
            .finish()
    }
}

impl ConstantTimeEq for SlhDsaSecretKey {
    fn ct_eq(&self, other: &Self) -> Choice {
        let same_variant = Choice::from(u8::from(self.variant == other.variant));
        same_variant & self.bytes.ct_eq(&other.bytes)
    }
}

impl PartialEq for SlhDsaSecretKey {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.ct_eq(other))
    }
}

impl Eq for SlhDsaSecretKey {}

impl SlhDsaSecretKey {
    /// Parses and validates a serialized secret key (recomputes and checks `pk_root`).
    pub fn try_from_slice(variant: SlhDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        let expected = variant.sk_len();
        if bytes.len() < expected {
            return Err(CryptoError::Truncated);
        }
        if bytes.len() > expected {
            return Err(CryptoError::Malformed);
        }
        #[cfg(feature = "pqc-slh-dsa")]
        {
            with_slh_variant!(variant, m => {
                let mut arr = Zeroizing::new([0u8; m::SK_LEN]);
                arr.copy_from_slice(bytes);
                let _validated = m::PrivateKey::try_from_bytes(&*arr)
                    .map_err(|_| CryptoError::CryptoFailure)?;
            });
            let mut buf = [0u8; SLH_DSA_MAX_SK_LEN];
            buf[..expected].copy_from_slice(bytes);
            Ok(Self { variant, bytes: buf })
        }
        #[cfg(not(feature = "pqc-slh-dsa"))]
        {
            Err(CryptoError::Unsupported)
        }
    }

    /// Alias for [`Self::try_from_slice`].
    pub fn from_bytes(variant: SlhDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        Self::try_from_slice(variant, bytes)
    }

    /// Raw serialized secret key bytes (`variant.sk_len()` bytes).
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.variant.sk_len()]
    }

    /// Parameter set for this secret key.
    pub const fn variant(&self) -> SlhDsaVariant {
        self.variant
    }

    /// Derives the corresponding public key (`PK.seed || PK.root`).
    pub fn public_key(&self) -> SlhDsaPublicKey {
        let pk_len = self.variant.pk_len();
        let sk_len = self.variant.sk_len();
        let mut buf = [0u8; SLH_DSA_MAX_PK_LEN];
        buf[..pk_len].copy_from_slice(&self.bytes[pk_len..sk_len]);
        SlhDsaPublicKey {
            variant: self.variant,
            bytes: buf,
        }
    }

    #[cfg(all(test, not(feature = "pqc-slh-dsa")))]
    pub(super) fn non_zero_for_disabled_test(variant: SlhDsaVariant) -> Self {
        let mut bytes = [0u8; SLH_DSA_MAX_SK_LEN];
        bytes[..variant.sk_len()].fill(0x11);
        Self { variant, bytes }
    }
}

/// FIPS 205 public key (`PK.seed || PK.root`).
#[derive(Clone, PartialEq, Eq)]
pub struct SlhDsaPublicKey {
    pub(super) variant: SlhDsaVariant,
    bytes: [u8; SLH_DSA_MAX_PK_LEN],
}

impl fmt::Debug for SlhDsaPublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SlhDsaPublicKey")
            .field("variant", &self.variant)
            .field("len", &self.variant.pk_len())
            .finish()
    }
}

impl PartialEq<Vec<u8>> for SlhDsaPublicKey {
    fn eq(&self, other: &Vec<u8>) -> bool {
        self.as_bytes() == other.as_slice()
    }
}

impl PartialEq<[u8]> for SlhDsaPublicKey {
    fn eq(&self, other: &[u8]) -> bool {
        self.as_bytes() == other
    }
}

impl PartialEq<&[u8]> for SlhDsaPublicKey {
    fn eq(&self, other: &&[u8]) -> bool {
        self.as_bytes() == *other
    }
}

impl SlhDsaPublicKey {
    /// Parses a serialized FIPS 205 public key fail-closed.
    pub fn try_from_slice(variant: SlhDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        let expected = variant.pk_len();
        if bytes.len() < expected {
            return Err(CryptoError::Truncated);
        }
        if bytes.len() > expected {
            return Err(CryptoError::Malformed);
        }
        #[cfg(feature = "pqc-slh-dsa")]
        {
            with_slh_variant!(variant, m => {
                let mut arr = [0u8; m::PK_LEN];
                arr.copy_from_slice(bytes);
                let _validated = m::PublicKey::try_from_bytes(&arr)
                    .map_err(|_| CryptoError::CryptoFailure)?;
            });
            let mut buf = [0u8; SLH_DSA_MAX_PK_LEN];
            buf[..expected].copy_from_slice(bytes);
            Ok(Self { variant, bytes: buf })
        }
        #[cfg(not(feature = "pqc-slh-dsa"))]
        {
            Err(CryptoError::Unsupported)
        }
    }

    /// Alias for [`Self::try_from_slice`].
    pub fn from_bytes(variant: SlhDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        Self::try_from_slice(variant, bytes)
    }

    /// Raw serialized public key bytes (`variant.pk_len()` bytes).
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.variant.pk_len()]
    }

    /// Parameter set for this public key.
    pub const fn variant(&self) -> SlhDsaVariant {
        self.variant
    }
}

/// Heap-backed FIPS 205 signature (prevents `49,856`-byte stack frames on WASM).
#[derive(Clone, PartialEq, Eq)]
pub struct SlhDsaSignature {
    pub(super) variant: SlhDsaVariant,
    pub(super) bytes: Vec<u8>,
}

impl fmt::Debug for SlhDsaSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SlhDsaSignature")
            .field("variant", &self.variant)
            .field("len", &self.bytes.len())
            .finish()
    }
}

impl SlhDsaSignature {
    /// Validates signature byte length for `variant` fail-closed.
    pub fn try_from_slice(variant: SlhDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        let expected = variant.sig_len();
        if bytes.len() < expected {
            return Err(CryptoError::Truncated);
        }
        if bytes.len() > expected {
            return Err(CryptoError::Malformed);
        }
        Ok(Self {
            variant,
            bytes: bytes.to_vec(),
        })
    }

    /// Alias for [`Self::try_from_slice`].
    pub fn from_bytes(variant: SlhDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        Self::try_from_slice(variant, bytes)
    }

    /// Raw signature bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Consumes `self` and returns the inner signature byte vector.
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// Parameter set for this signature.
    pub const fn variant(&self) -> SlhDsaVariant {
        self.variant
    }
}

/// Generates a fresh SLH-DSA keypair using the OS CSPRNG.
pub fn keygen(variant: SlhDsaVariant) -> Result<(SlhDsaSecretKey, SlhDsaPublicKey), CryptoError> {
    #[cfg(feature = "pqc-slh-dsa")]
    {
        let mut sk_buf = [0u8; SLH_DSA_MAX_SK_LEN];
        let mut pk_buf = [0u8; SLH_DSA_MAX_PK_LEN];
        with_slh_variant!(variant, m => {
            let (pk, sk) = m::try_keygen().map_err(|_| CryptoError::EntropyFailure)?;
            let pk_raw = pk.into_bytes();
            let sk_raw = Zeroizing::new(sk.into_bytes());
            pk_buf[..m::PK_LEN].copy_from_slice(&pk_raw);
            sk_buf[..m::SK_LEN].copy_from_slice(&*sk_raw);
        });
        Ok((
            SlhDsaSecretKey { variant, bytes: sk_buf },
            SlhDsaPublicKey { variant, bytes: pk_buf },
        ))
    }
    #[cfg(not(feature = "pqc-slh-dsa"))]
    {
        let _ = variant;
        Err(CryptoError::Unsupported)
    }
}

/// Alias for [`keygen`].
pub fn generate_keypair(
    variant: SlhDsaVariant,
) -> Result<(SlhDsaSecretKey, SlhDsaPublicKey), CryptoError> {
    keygen(variant)
}

/// Deterministic FIPS 205 key generation from `(sk_seed, sk_prf, pk_seed)` of length `variant.n()`.
pub fn keygen_with_seeds(
    variant: SlhDsaVariant,
    sk_seed: &[u8],
    sk_prf: &[u8],
    pk_seed: &[u8],
) -> Result<(SlhDsaSecretKey, SlhDsaPublicKey), CryptoError> {
    let n = variant.n();
    if sk_seed.len() != n || sk_prf.len() != n || pk_seed.len() != n {
        return Err(CryptoError::Range);
    }
    #[cfg(feature = "pqc-slh-dsa")]
    {
        let mut sk_buf = [0u8; SLH_DSA_MAX_SK_LEN];
        let mut pk_buf = [0u8; SLH_DSA_MAX_PK_LEN];
        with_slh_variant!(variant, m => {
            let s_seed: &[u8; m::N] = sk_seed.try_into().map_err(|_| CryptoError::Range)?;
            let s_prf: &[u8; m::N] = sk_prf.try_into().map_err(|_| CryptoError::Range)?;
            let p_seed: &[u8; m::N] = pk_seed.try_into().map_err(|_| CryptoError::Range)?;
            let (pk, sk) = m::KG::keygen_with_seeds(s_seed, s_prf, p_seed);
            let pk_raw = pk.into_bytes();
            let sk_raw = Zeroizing::new(sk.into_bytes());
            pk_buf[..m::PK_LEN].copy_from_slice(&pk_raw);
            sk_buf[..m::SK_LEN].copy_from_slice(&*sk_raw);
        });
        Ok((
            SlhDsaSecretKey { variant, bytes: sk_buf },
            SlhDsaPublicKey { variant, bytes: pk_buf },
        ))
    }
    #[cfg(not(feature = "pqc-slh-dsa"))]
    {
        Err(CryptoError::Unsupported)
    }
}

/// Alias for [`keygen_with_seeds`].
pub fn keygen_from_seed(
    variant: SlhDsaVariant,
    sk_seed: &[u8],
    sk_prf: &[u8],
    pk_seed: &[u8],
) -> Result<(SlhDsaSecretKey, SlhDsaPublicKey), CryptoError> {
    keygen_with_seeds(variant, sk_seed, sk_prf, pk_seed)
}

/// Alias for [`keygen_with_seeds`].
pub fn keygen_from_seeds(
    variant: SlhDsaVariant,
    sk_seed: &[u8],
    sk_prf: &[u8],
    pk_seed: &[u8],
) -> Result<(SlhDsaSecretKey, SlhDsaPublicKey), CryptoError> {
    keygen_with_seeds(variant, sk_seed, sk_prf, pk_seed)
}

/// Alias for [`keygen_with_seeds`].
pub fn keygen_from_kat_seeds(
    variant: SlhDsaVariant,
    sk_seed: &[u8],
    sk_prf: &[u8],
    pk_seed: &[u8],
) -> Result<(SlhDsaSecretKey, SlhDsaPublicKey), CryptoError> {
    keygen_with_seeds(variant, sk_seed, sk_prf, pk_seed)
}

/// Derives a deterministic FIPS 205 keypair from a 32-byte master seed using BLAKE3 XOF.
pub fn keygen_from_master_seed(
    variant: SlhDsaVariant,
    seed: &[u8; 32],
) -> Result<(SlhDsaSecretKey, SlhDsaPublicKey), CryptoError> {
    #[cfg(feature = "pqc-slh-dsa")]
    {
        let n = variant.n();
        let mut expanded = Zeroizing::new([0u8; 96]); // max 3 * 32 = 96 bytes
        let mut hasher = blake3::Hasher::new_derive_key("qualia:slh-dsa:master-seed-v1");
        hasher.update(&[variant as u8]);
        hasher.update(seed);
        hasher.finalize_xof().fill(&mut expanded[..3 * n]);
        keygen_with_seeds(
            variant,
            &expanded[..n],
            &expanded[n..2 * n],
            &expanded[2 * n..3 * n],
        )
    }
    #[cfg(not(feature = "pqc-slh-dsa"))]
    {
        let _ = (variant, seed);
        Err(CryptoError::Unsupported)
    }
}
