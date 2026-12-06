//! Feature-gated FN-DSA (Falcon-512 / Falcon-1024, Draft FIPS 206) compact PQC signatures.
//!
//! Backed by Thomas Pornin's pure-Rust, constant-time, `no_std`-capable `fn-dsa` crate.
//! Enforces `Zeroize` + `ZeroizeOnDrop`, redacted `Debug`, and canonical wire validation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use fn_dsa::{
    signature_size, sign_key_size, vrfy_key_size, CryptoRng, KeyPairGenerator,
    KeyPairGeneratorStandard, RngCore, RngError, SigningKey, SigningKeyStandard, VerifyingKey,
    VerifyingKeyStandard, DOMAIN_NONE, FN_DSA_LOGN_1024, FN_DSA_LOGN_512, HASH_ID_RAW, SHAKE256,
};
use subtle::{Choice, ConstantTimeEq};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::crypto::network::entropy::fill_os;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::types::AlgorithmSpec;

/// FN-DSA parameter set selector (Falcon-512 / NIST L1, Falcon-1024 / NIST L5).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FnDsaVariant {
    FnDsa512 = 9,
    FnDsa1024 = 10,
}

impl FnDsaVariant {
    #[inline]
    pub const fn logn(self) -> u32 {
        match self {
            Self::FnDsa512 => FN_DSA_LOGN_512,
            Self::FnDsa1024 => FN_DSA_LOGN_1024,
        }
    }

    #[inline]
    pub const fn pk_len(self) -> usize {
        vrfy_key_size(self.logn())
    }

    #[inline]
    pub const fn sk_len(self) -> usize {
        sign_key_size(self.logn())
    }

    #[inline]
    pub const fn sig_len(self) -> usize {
        signature_size(self.logn())
    }

    #[inline]
    pub const fn algorithm_spec(self) -> AlgorithmSpec {
        algorithm_spec(self)
    }
}

/// Canonical [`AlgorithmSpec`] registration for FN-DSA variants.
#[inline]
pub const fn algorithm_spec(variant: FnDsaVariant) -> AlgorithmSpec {
    match variant {
        FnDsaVariant::FnDsa512 => AlgorithmSpec::FN_DSA_512,
        FnDsaVariant::FnDsa1024 => AlgorithmSpec::FN_DSA_1024,
    }
}

struct OsFnDsaRng;

impl CryptoRng for OsFnDsaRng {}

impl RngCore for OsFnDsaRng {
    fn next_u32(&mut self) -> u32 {
        let mut buf = [0u8; 4];
        self.fill_bytes(&mut buf);
        u32::from_le_bytes(buf)
    }

    fn next_u64(&mut self) -> u64 {
        let mut buf = [0u8; 8];
        self.fill_bytes(&mut buf);
        u64::from_le_bytes(buf)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        fill_os(dest).expect("OS CSPRNG entropy failure in FN-DSA");
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), RngError> {
        fill_os(dest).map_err(|_| RngError::from(core::num::NonZeroU32::new(1).unwrap()))
    }
}

struct ShakeDeterministicRng(SHAKE256);

impl ShakeDeterministicRng {
    fn new(domain: &[u8], parts: &[&[u8]]) -> Self {
        let mut sh = SHAKE256::new();
        sh.inject(domain);
        for p in parts {
            sh.inject(&(p.len() as u64).to_be_bytes());
            sh.inject(p);
        }
        sh.flip();
        Self(sh)
    }
}

impl CryptoRng for ShakeDeterministicRng {}

impl RngCore for ShakeDeterministicRng {
    fn next_u32(&mut self) -> u32 {
        let mut buf = [0u8; 4];
        self.0.extract(&mut buf);
        u32::from_le_bytes(buf)
    }

    fn next_u64(&mut self) -> u64 {
        let mut buf = [0u8; 8];
        self.0.extract(&mut buf);
        u64::from_le_bytes(buf)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        self.0.extract(dest);
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), RngError> {
        self.0.extract(dest);
        Ok(())
    }
}

/// FN-DSA verifying (public) key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FnDsaPublicKey {
    variant: FnDsaVariant,
    bytes: Vec<u8>,
}

impl FnDsaPublicKey {
    /// Parses and validates an FN-DSA public key (exact length + canonical FN-DSA decode).
    pub fn from_bytes(variant: FnDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        let expected = variant.pk_len();
        if bytes.len() < expected {
            return Err(CryptoError::Truncated);
        }
        if bytes.len() != expected {
            return Err(CryptoError::Malformed);
        }
        if bytes[0] != variant.logn() as u8 {
            return Err(CryptoError::Malformed);
        }
        let _vk = VerifyingKeyStandard::decode(bytes).ok_or(CryptoError::Malformed)?;
        Ok(Self {
            variant,
            bytes: bytes.to_vec(),
        })
    }

    #[inline]
    pub fn variant(&self) -> FnDsaVariant {
        self.variant
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Constant-time / deterministic FN-DSA signature verification. Fails closed on any mismatch.
    pub fn verify(&self, message: &[u8], signature: &FnDsaSignature) -> Result<(), CryptoError> {
        if signature.variant != self.variant {
            return Err(CryptoError::Unauthorized);
        }
        if self.bytes.first().copied() != Some(self.variant.logn() as u8) {
            return Err(CryptoError::Malformed);
        }
        let vk = VerifyingKeyStandard::decode(&self.bytes).ok_or(CryptoError::Malformed)?;
        if vk.verify(&signature.bytes, &DOMAIN_NONE, &HASH_ID_RAW, message) {
            Ok(())
        } else {
            Err(CryptoError::Unauthorized)
        }
    }
}

/// FN-DSA compact signature (~666 B for FN-DSA-512, ~1,280 B for FN-DSA-1024).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FnDsaSignature {
    variant: FnDsaVariant,
    bytes: Vec<u8>,
}

impl FnDsaSignature {
    /// Parses a fixed-length FN-DSA signature wire encoding fail-closed.
    pub fn from_bytes(variant: FnDsaVariant, bytes: &[u8]) -> Result<Self, CryptoError> {
        let expected = variant.sig_len();
        if bytes.len() < expected {
            return Err(CryptoError::Truncated);
        }
        if bytes.len() != expected {
            return Err(CryptoError::Malformed);
        }
        Ok(Self {
            variant,
            bytes: bytes.to_vec(),
        })
    }

    #[inline]
    pub fn variant(&self) -> FnDsaVariant {
        self.variant
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// FN-DSA signing (secret) key with `ZeroizeOnDrop` and redacted `Debug`.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct FnDsaSecretKey {
    #[zeroize(skip)]
    variant: FnDsaVariant,
    bytes: Vec<u8>,
    pk_bytes: Vec<u8>,
}

impl fmt::Debug for FnDsaSecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FnDsaSecretKey")
            .field("variant", &self.variant)
            .field("secret", &"[REDACTED]")
            .finish()
    }
}

impl ConstantTimeEq for FnDsaSecretKey {
    fn ct_eq(&self, other: &Self) -> Choice {
        Choice::from(u8::from(self.variant == other.variant)) & self.bytes.ct_eq(&other.bytes)
    }
}

impl PartialEq for FnDsaSecretKey {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.ct_eq(other))
    }
}

impl Eq for FnDsaSecretKey {}

impl FnDsaSecretKey {
    /// Generates a fresh FN-DSA keypair from OS CSPRNG.
    pub fn generate(variant: FnDsaVariant) -> Result<(Self, FnDsaPublicKey), CryptoError> {
        let mut seed = Zeroizing::new([0u8; 32]);
        fill_os(&mut seed[..])?;
        let mut rng = OsFnDsaRng;
        let logn = variant.logn();
        let mut sk_buf = vec![0u8; sign_key_size(logn)];
        let mut pk_buf = vec![0u8; vrfy_key_size(logn)];
        let mut kg = KeyPairGeneratorStandard::default();
        kg.keygen(logn, &mut rng, &mut sk_buf, &mut pk_buf);
        let pk = FnDsaPublicKey::from_bytes(variant, &pk_buf)?;
        let sk = Self {
            variant,
            bytes: sk_buf,
            pk_bytes: pk_buf,
        };
        Ok((sk, pk))
    }

    /// Deterministically derives an FN-DSA keypair from a 32-byte seed.
    pub fn from_seed(
        variant: FnDsaVariant,
        seed: &[u8; 32],
    ) -> Result<(Self, FnDsaPublicKey), CryptoError> {
        let logn = variant.logn();
        let mut rng =
            ShakeDeterministicRng::new(b"qualia:fn-dsa:keygen:v1", &[&[logn as u8], seed]);
        let mut sk_buf = vec![0u8; sign_key_size(logn)];
        let mut pk_buf = vec![0u8; vrfy_key_size(logn)];
        let mut kg = KeyPairGeneratorStandard::default();
        kg.keygen(logn, &mut rng, &mut sk_buf, &mut pk_buf);
        let pk = FnDsaPublicKey::from_bytes(variant, &pk_buf)?;
        let sk = Self {
            variant,
            bytes: sk_buf,
            pk_bytes: pk_buf,
        };
        Ok((sk, pk))
    }

    #[inline]
    pub fn variant(&self) -> FnDsaVariant {
        self.variant
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    #[inline]
    pub fn public_key(&self) -> FnDsaPublicKey {
        FnDsaPublicKey {
            variant: self.variant,
            bytes: self.pk_bytes.clone(),
        }
    }

    /// Randomized FN-DSA signing using OS CSPRNG.
    pub fn sign(&self, message: &[u8]) -> Result<FnDsaSignature, CryptoError> {
        let mut sk = SigningKeyStandard::decode(&self.bytes).ok_or(CryptoError::Malformed)?;
        let mut sig = vec![0u8; self.variant.sig_len()];
        let mut rng = OsFnDsaRng;
        sk.sign(&mut rng, &DOMAIN_NONE, &HASH_ID_RAW, message, &mut sig);
        Ok(FnDsaSignature {
            variant: self.variant,
            bytes: sig,
        })
    }

    /// Deterministic FN-DSA signing seeded via `SHAKE256(domain || sk || message)`.
    pub fn sign_deterministic(&self, message: &[u8]) -> Result<FnDsaSignature, CryptoError> {
        let mut sk = SigningKeyStandard::decode(&self.bytes).ok_or(CryptoError::Malformed)?;
        let mut sig = vec![0u8; self.variant.sig_len()];
        let mut rng = ShakeDeterministicRng::new(
            b"qualia:fn-dsa:sign-det:v1",
            &[&[self.variant.logn() as u8], &self.bytes, message],
        );
        sk.sign(&mut rng, &DOMAIN_NONE, &HASH_ID_RAW, message, &mut sig);
        Ok(FnDsaSignature {
            variant: self.variant,
            bytes: sig,
        })
    }
}
