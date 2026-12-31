//! Unified FIPS 204 ML-DSA-44 / ML-DSA-65 / ML-DSA-87 types and pure signing/verification.

use core::fmt;

use subtle::{Choice, ConstantTimeEq};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use super::dispatch;
use super::validation::{is_all_zero, validate_s1_s2_bounds};
use crate::crypto::network::entropy::fill_os;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::types::{
    AlgorithmSpec, ML_DSA_44_PK_LEN, ML_DSA_44_SIG_LEN, ML_DSA_44_SK_LEN, ML_DSA_65_PK_LEN,
    ML_DSA_65_SIG_LEN, ML_DSA_65_SK_LEN, ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN, ML_DSA_87_SK_LEN,
};

macro_rules! with_mldsa_variant {
    ($variant:expr, $m:ident => $body:expr) => {
        match $variant {
            #[cfg(feature = "pqc-ml-dsa-44")]
            MlDsaVariant::MlDsa44 => {
                use fips204::ml_dsa_44 as $m;
                $body
            }
            #[cfg(not(feature = "pqc-ml-dsa-44"))]
            MlDsaVariant::MlDsa44 => {
                return Err(CryptoError::Unsupported);
            }
            MlDsaVariant::MlDsa65 => {
                use fips204::ml_dsa_65 as $m;
                $body
            }
            MlDsaVariant::MlDsa87 => {
                use fips204::ml_dsa_87 as $m;
                $body
            }
        }
    };
}

/// Maximum FIPS 204 domain-separation context length in bytes.
pub const MAX_ML_DSA_CTX_LEN: usize = 255;

/// FIPS 204 ML-DSA parameter sets.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MlDsaVariant {
    MlDsa44 = 44,
    MlDsa65 = 65,
    MlDsa87 = 87,
}

impl MlDsaVariant {
    /// Public key length in bytes.
    pub const fn pk_len(self) -> usize {
        match self {
            Self::MlDsa44 => ML_DSA_44_PK_LEN,
            Self::MlDsa65 => ML_DSA_65_PK_LEN,
            Self::MlDsa87 => ML_DSA_87_PK_LEN,
        }
    }

    /// Secret key length in bytes.
    pub const fn sk_len(self) -> usize {
        match self {
            Self::MlDsa44 => ML_DSA_44_SK_LEN,
            Self::MlDsa65 => ML_DSA_65_SK_LEN,
            Self::MlDsa87 => ML_DSA_87_SK_LEN,
        }
    }

    /// Signature length in bytes.
    pub const fn sig_len(self) -> usize {
        match self {
            Self::MlDsa44 => ML_DSA_44_SIG_LEN,
            Self::MlDsa65 => ML_DSA_65_SIG_LEN,
            Self::MlDsa87 => ML_DSA_87_SIG_LEN,
        }
    }

    /// Network `AlgorithmSpec` descriptor for this variant.
    pub const fn algorithm_spec(self) -> AlgorithmSpec {
        match self {
            Self::MlDsa44 => AlgorithmSpec::ML_DSA_44,
            Self::MlDsa65 => AlgorithmSpec::ML_DSA_65,
            Self::MlDsa87 => AlgorithmSpec::ML_DSA_87,
        }
    }
}

/// Variant-tagged ML-DSA secret key with `ZeroizeOnDrop`, redacted `Debug`, and constant-time equality.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct MlDsaSecretKey {
    #[zeroize(skip)]
    variant: MlDsaVariant,
    bytes: [u8; ML_DSA_87_SK_LEN],
}

impl fmt::Debug for MlDsaSecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MlDsaSecretKey")
            .field("variant", &self.variant)
            .field("bytes", &"[REDACTED]")
            .finish()
    }
}

impl ConstantTimeEq for MlDsaSecretKey {
    fn ct_eq(&self, other: &Self) -> Choice {
        let var_eq = (self.variant as u8).ct_eq(&(other.variant as u8));
        let bytes_eq = self.bytes.ct_eq(&other.bytes);
        var_eq & bytes_eq
    }
}

impl PartialEq for MlDsaSecretKey {
    fn eq(&self, other: &Self) -> bool {
        self.ct_eq(other).into()
    }
}

impl Eq for MlDsaSecretKey {}

impl MlDsaSecretKey {
    pub(crate) fn zeroed(variant: MlDsaVariant) -> Self {
        Self {
            variant,
            bytes: [0u8; ML_DSA_87_SK_LEN],
        }
    }

    #[inline]
    pub(crate) fn as_bytes_mut(&mut self) -> &mut [u8] {
        &mut self.bytes[..self.variant.sk_len()]
    }

    pub(crate) fn from_raw_array(variant: MlDsaVariant, raw: &[u8]) -> Self {
        let mut sk = Self::zeroed(variant);
        sk.as_bytes_mut().copy_from_slice(raw);
        sk
    }

    /// Deserialize and validate an ML-DSA secret key from an exact-length slice,
    /// enforcing FIPS 204 §5.2 `s1`/`s2` `[-eta, eta]` coefficient bounds fail-closed.
    pub fn try_from_slice(variant: MlDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        if bytes.len() != variant.sk_len() || is_all_zero(bytes) {
            return Err(CryptoError::Malformed);
        }
        validate_s1_s2_bounds(variant, bytes)?;
        with_mldsa_variant!(variant, m => {
            dispatch::validate_sk_bytes::<m::PrivateKey, { m::SK_LEN }>(bytes)?;
        });
        Ok(Self::from_raw_array(variant, bytes))
    }

    /// Alias for [`Self::try_from_slice`].
    #[inline]
    pub fn from_bytes(variant: MlDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        Self::try_from_slice(variant, bytes)
    }

    /// Raw secret key bytes for this variant.
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.variant.sk_len()]
    }

    /// Parameter-set variant of this secret key.
    #[inline]
    pub const fn variant(&self) -> MlDsaVariant {
        self.variant
    }

    /// Derive the corresponding ML-DSA public key, failing closed if zeroized or malformed.
    pub fn try_public_key(&self) -> Result<MlDsaPublicKey, CryptoError> {
        let raw = self.as_bytes();
        if is_all_zero(raw) {
            return Err(CryptoError::Malformed);
        }
        validate_s1_s2_bounds(self.variant, raw)?;
        let mut pk = MlDsaPublicKey::zeroed(self.variant);
        with_mldsa_variant!(self.variant, m => {
            dispatch::derive_pk::<m::PrivateKey, m::PublicKey, { m::SK_LEN }, { m::PK_LEN }>(
                raw,
                pk.as_bytes_mut(),
            )?;
        });
        Ok(pk)
    }

    /// Derive the corresponding ML-DSA public key (panics if called after `zeroize()`).
    pub fn public_key(&self) -> MlDsaPublicKey {
        self.try_public_key()
            .expect("validated non-zeroized MlDsa secret key")
    }
}

/// Variant-tagged ML-DSA public key.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MlDsaPublicKey {
    variant: MlDsaVariant,
    bytes: [u8; ML_DSA_87_PK_LEN],
}

impl MlDsaPublicKey {
    pub(crate) fn zeroed(variant: MlDsaVariant) -> Self {
        Self {
            variant,
            bytes: [0u8; ML_DSA_87_PK_LEN],
        }
    }

    #[inline]
    pub(crate) fn as_bytes_mut(&mut self) -> &mut [u8] {
        &mut self.bytes[..self.variant.pk_len()]
    }

    pub(crate) fn from_raw_array(variant: MlDsaVariant, raw: &[u8]) -> Self {
        let mut pk = Self::zeroed(variant);
        pk.as_bytes_mut().copy_from_slice(raw);
        pk
    }

    /// Deserialize and validate an ML-DSA public key from an exact-length slice.
    pub fn try_from_slice(variant: MlDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        if bytes.len() != variant.pk_len() {
            return Err(CryptoError::Malformed);
        }
        with_mldsa_variant!(variant, m => {
            dispatch::validate_pk_bytes::<m::PublicKey, { m::PK_LEN }>(bytes)?;
        });
        Ok(Self::from_raw_array(variant, bytes))
    }

    /// Alias for [`Self::try_from_slice`].
    #[inline]
    pub fn from_bytes(variant: MlDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        Self::try_from_slice(variant, bytes)
    }

    /// Raw public key bytes for this variant.
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.variant.pk_len()]
    }

    /// Parameter-set variant of this public key.
    #[inline]
    pub const fn variant(&self) -> MlDsaVariant {
        self.variant
    }
}

/// Variant-tagged ML-DSA signature.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MlDsaSignature {
    variant: MlDsaVariant,
    bytes: [u8; ML_DSA_87_SIG_LEN],
}

impl MlDsaSignature {
    pub(crate) fn zeroed(variant: MlDsaVariant) -> Self {
        Self {
            variant,
            bytes: [0u8; ML_DSA_87_SIG_LEN],
        }
    }

    #[inline]
    pub(crate) fn as_bytes_mut(&mut self) -> &mut [u8] {
        &mut self.bytes[..self.variant.sig_len()]
    }

    pub(crate) fn from_raw_array(variant: MlDsaVariant, raw: &[u8]) -> Self {
        let mut sig = Self::zeroed(variant);
        sig.as_bytes_mut().copy_from_slice(raw);
        sig
    }

    /// Deserialize an ML-DSA signature from an exact-length slice.
    pub fn try_from_slice(variant: MlDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        if bytes.len() != variant.sig_len() {
            return Err(CryptoError::Malformed);
        }
        Ok(Self::from_raw_array(variant, bytes))
    }

    /// Alias for [`Self::try_from_slice`].
    #[inline]
    pub fn from_bytes(variant: MlDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        Self::try_from_slice(variant, bytes)
    }

    /// Raw signature bytes for this variant.
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.variant.sig_len()]
    }

    /// Parameter-set variant of this signature.
    #[inline]
    pub const fn variant(&self) -> MlDsaVariant {
        self.variant
    }
}

#[inline]
pub(crate) fn validate_ctx(ctx: &[u8]) -> Result<(), CryptoError> {
    if ctx.len() > MAX_ML_DSA_CTX_LEN {
        return Err(CryptoError::Malformed);
    }
    Ok(())
}

fn keygen_from_seed_into(
    variant: MlDsaVariant,
    xi: &[u8; 32],
    sk: &mut MlDsaSecretKey,
    pk: &mut MlDsaPublicKey,
) -> Result<(), CryptoError> {
    with_mldsa_variant!(variant, m => {
        dispatch::keygen_seed::<m::KG, m::PublicKey, m::PrivateKey, { m::PK_LEN }, { m::SK_LEN }>(
            xi,
            sk.as_bytes_mut(),
            pk.as_bytes_mut(),
        );
    });
    Ok(())
}

/// Generate a fresh ML-DSA keypair using the OS CSPRNG.
pub fn keygen(variant: MlDsaVariant) -> Result<(MlDsaSecretKey, MlDsaPublicKey), CryptoError> {
    #[cfg(not(feature = "pqc-ml-dsa-44"))]
    if variant == MlDsaVariant::MlDsa44 {
        return Err(CryptoError::Unsupported);
    }
    let mut xi = Zeroizing::new([0u8; 32]);
    fill_os(&mut *xi)?;
    let mut sk = MlDsaSecretKey::zeroed(variant);
    let mut pk = MlDsaPublicKey::zeroed(variant);
    keygen_from_seed_into(variant, &*xi, &mut sk, &mut pk)?;
    Ok((sk, pk))
}

/// Deterministically derive an ML-DSA keypair from a 32-byte FIPS 204 `xi` seed.
///
/// # Panics
///
/// Panics if `variant == MlDsaVariant::MlDsa44` and the `pqc-ml-dsa-44` Cargo feature is disabled.
/// Prefer [`crate::crypto::network::mldsa::keygen_from_seed_variant`] for fail-closed handling.
#[deprecated(note = "use fallible keygen_from_seed_variant")]
pub fn keygen_from_seed(variant: MlDsaVariant, xi: &[u8; 32]) -> (MlDsaSecretKey, MlDsaPublicKey) {
    let mut sk = MlDsaSecretKey::zeroed(variant);
    let mut pk = MlDsaPublicKey::zeroed(variant);
    keygen_from_seed_into(variant, xi, &mut sk, &mut pk)
        .expect("ML-DSA-44 requires the `pqc-ml-dsa-44` Cargo feature");
    (sk, pk)
}

/// Hedged (OS RNG) pure ML-DSA signing with fail-closed `ctx.len() <= 255` check.
pub fn sign_with_context(
    sk: &MlDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
) -> Result<MlDsaSignature, CryptoError> {
    validate_ctx(ctx)?;
    if is_all_zero(sk.as_bytes()) {
        return Err(CryptoError::Malformed);
    }
    validate_s1_s2_bounds(sk.variant, sk.as_bytes())?;
    let mut sig = MlDsaSignature::zeroed(sk.variant);
    with_mldsa_variant!(sk.variant, m => {
        dispatch::sign_pure_os::<m::PrivateKey, { m::SK_LEN }, { m::SIG_LEN }>(
            sk.as_bytes(),
            message,
            ctx,
            sig.as_bytes_mut(),
        )?;
    });
    Ok(sig)
}

/// Deterministic (`rnd = [0u8; 32]`) pure ML-DSA signing with fail-closed `ctx.len() <= 255` check.
#[inline]
pub fn sign_deterministic(
    sk: &MlDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
) -> Result<MlDsaSignature, CryptoError> {
    sign_with_seed(sk, message, ctx, &[0u8; 32])
}

/// Explicit-seed (`rnd`) pure ML-DSA signing for KAT testing (`ctx.len() <= 255`).
pub fn sign_with_seed(
    sk: &MlDsaSecretKey,
    message: &[u8],
    ctx: &[u8],
    rnd: &[u8; 32],
) -> Result<MlDsaSignature, CryptoError> {
    validate_ctx(ctx)?;
    if is_all_zero(sk.as_bytes()) {
        return Err(CryptoError::Malformed);
    }
    validate_s1_s2_bounds(sk.variant, sk.as_bytes())?;
    let mut sig = MlDsaSignature::zeroed(sk.variant);
    with_mldsa_variant!(sk.variant, m => {
        dispatch::sign_pure_seed::<m::PrivateKey, { m::SK_LEN }, { m::SIG_LEN }>(
            sk.as_bytes(),
            message,
            ctx,
            rnd,
            sig.as_bytes_mut(),
        )?;
    });
    Ok(sig)
}

/// Pure ML-DSA verification with fail-closed `ctx.len() <= 255` and variant-match checks.
pub fn verify_with_context(
    pk: &MlDsaPublicKey,
    message: &[u8],
    ctx: &[u8],
    sig: &MlDsaSignature,
) -> Result<(), CryptoError> {
    validate_ctx(ctx)?;
    if pk.variant != sig.variant {
        return Err(CryptoError::Malformed);
    }
    let ok = with_mldsa_variant!(pk.variant, m => {
        dispatch::verify_pure::<m::PublicKey, { m::PK_LEN }, { m::SIG_LEN }>(
            pk.as_bytes(),
            message,
            ctx,
            sig.as_bytes(),
        )?
    });
    if ok {
        Ok(())
    } else {
        Err(CryptoError::Unauthorized)
    }
}
