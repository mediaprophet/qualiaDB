//! BBS+ keys, signing, and pairing verification over BLS12-381.
//!
//! Copyright (c) 2026 Timothy Charles Holborn
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)

use core::fmt;

use ark_bls12_381::{Bls12_381, Fr, G1Affine, G1Projective, G2Affine};
use ark_ec::pairing::Pairing;
use ark_ec::{AffineRepr, CurveGroup, VariableBaseMSM};
use ark_ff::{Field, UniformRand, Zero};
use ark_serialize::CanonicalDeserialize;
use zeroize::{Zeroize, ZeroizeOnDrop};

use super::generators::PublicGenerators;
use super::{
    is_valid_non_identity_g1, is_valid_non_identity_g2, read_compressed_fr, read_compressed_g1,
    write_compressed, BbsError, COMPRESSED_FR_LEN, COMPRESSED_G1_LEN, COMPRESSED_G2_LEN,
};

const SIGNATURE_BYTES_LEN: usize = COMPRESSED_G1_LEN + 2 * COMPRESSED_FR_LEN;

/// BBS+ issuer secret signing key (`Fr*`, zeroized on drop).
#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct BbsSecretKey(pub(crate) Fr);

impl fmt::Debug for BbsSecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("BbsSecretKey").field(&"[REDACTED]").finish()
    }
}

impl BbsSecretKey {
    /// Generate a fresh non-zero BBS+ secret key using OS/browser CSPRNG entropy.
    pub fn generate() -> Self {
        let mut rng = crate::zk_proofs::zk_secure_rng();
        loop {
            let sk = Fr::rand(&mut rng);
            if !sk.is_zero() {
                return Self(sk);
            }
        }
    }

    /// Construct from an existing scalar, rejecting zero.
    pub fn from_fr(sk: Fr) -> Result<Self, BbsError> {
        if sk.is_zero() {
            return Err(BbsError::InvalidScalar);
        }
        Ok(Self(sk))
    }

    /// Borrow the underlying scalar.
    pub fn as_fr(&self) -> &Fr {
        &self.0
    }

    /// Derive the corresponding G2 public key `pk = g2 * sk`.
    pub fn public_key(&self) -> BbsPublicKey {
        BbsPublicKey((G2Affine::generator() * self.0).into_affine())
    }

    /// Serialize secret key as 32 compressed scalar bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>, BbsError> {
        let mut out = Vec::with_capacity(COMPRESSED_FR_LEN);
        write_compressed(&self.0, &mut out)?;
        Ok(out)
    }

    /// Deserialize secret key from exact 32-byte compressed scalar representation.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, BbsError> {
        if bytes.len() != COMPRESSED_FR_LEN {
            return Err(BbsError::SerializationError(format!(
                "expected {COMPRESSED_FR_LEN} bytes for BbsSecretKey, got {}",
                bytes.len()
            )));
        }
        let mut cursor = 0usize;
        Self::from_fr(read_compressed_fr(bytes, &mut cursor)?)
    }
}

/// BBS+ issuer public verification key in G2 (`pk = g2 * sk`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BbsPublicKey(pub G2Affine);

impl BbsPublicKey {
    /// Construct and validate a `BbsPublicKey` (non-identity, on-curve, prime-order subgroup).
    pub fn new(point: G2Affine) -> Result<Self, BbsError> {
        let pk = Self(point);
        pk.validate()?;
        Ok(pk)
    }

    /// Fail-closed validation: non-identity, on-curve, and prime-order G2 subgroup.
    pub fn validate(&self) -> Result<(), BbsError> {
        if !is_valid_non_identity_g2(&self.0) {
            return Err(BbsError::InvalidPoint);
        }
        Ok(())
    }

    /// Borrow the underlying affine G2 point.
    pub fn as_affine(&self) -> &G2Affine {
        &self.0
    }

    /// Serialize public key as 96 compressed G2 bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>, BbsError> {
        self.validate()?;
        let mut out = Vec::with_capacity(COMPRESSED_G2_LEN);
        write_compressed(&self.0, &mut out)?;
        Ok(out)
    }

    /// Deserialize public key from exact 96-byte compressed G2 encoding with subgroup validation.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, BbsError> {
        if bytes.len() != COMPRESSED_G2_LEN {
            return Err(BbsError::SerializationError(format!(
                "expected {COMPRESSED_G2_LEN} bytes for BbsPublicKey, got {}",
                bytes.len()
            )));
        }
        let point = G2Affine::deserialize_compressed(bytes)
            .map_err(|e| BbsError::SerializationError(e.to_string()))?;
        Self::new(point)
    }
}

/// BBS+ multi-message signature `(A, e, s)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BbsSignature {
    pub a: G1Affine,
    pub e: Fr,
    pub s: Fr,
}

impl BbsSignature {
    /// Fail-closed validation of `A` (non-identity, on-curve, prime-order G1 subgroup).
    pub fn validate(&self) -> Result<(), BbsError> {
        if !is_valid_non_identity_g1(&self.a) {
            return Err(BbsError::InvalidPoint);
        }
        Ok(())
    }

    /// Serialize signature as `A (48B) || e (32B) || s (32B)` (112 bytes total).
    pub fn to_bytes(&self) -> Result<Vec<u8>, BbsError> {
        self.validate()?;
        let mut out = Vec::with_capacity(SIGNATURE_BYTES_LEN);
        write_compressed(&self.a, &mut out)?;
        write_compressed(&self.e, &mut out)?;
        write_compressed(&self.s, &mut out)?;
        Ok(out)
    }

    /// Deserialize signature from exact 112 compressed bytes with subgroup validation.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, BbsError> {
        if bytes.len() != SIGNATURE_BYTES_LEN {
            return Err(BbsError::SerializationError(format!(
                "expected {SIGNATURE_BYTES_LEN} bytes for BbsSignature, got {}",
                bytes.len()
            )));
        }
        let mut cursor = 0usize;
        let sig = Self {
            a: read_compressed_g1(bytes, &mut cursor)?,
            e: read_compressed_fr(bytes, &mut cursor)?,
            s: read_compressed_fr(bytes, &mut cursor)?,
        };
        sig.validate()?;
        Ok(sig)
    }
}

/// Generate a fresh BBS+ issuer keypair `(sk, pk)`.
pub fn generate_keypair() -> (BbsSecretKey, BbsPublicKey) {
    let sk = BbsSecretKey::generate();
    let pk = sk.public_key();
    (sk, pk)
}

/// Compute `B = g1 + h0 * s + sum_{i=0..L} h[i] * messages[i]`.
pub(crate) fn compute_b_point(
    gens: &PublicGenerators,
    s: &Fr,
    messages: &[Fr],
) -> Result<G1Projective, BbsError> {
    if gens.h.len() < messages.len() {
        return Err(BbsError::InsufficientGenerators {
            required: messages.len(),
            available: gens.h.len(),
        });
    }
    let mut bases = Vec::with_capacity(1 + messages.len());
    let mut scalars = Vec::with_capacity(1 + messages.len());
    bases.push(gens.h0);
    scalars.push(*s);
    for (hi, mi) in gens.h.iter().zip(messages.iter()) {
        bases.push(*hi);
        scalars.push(*mi);
    }
    let msm = G1Projective::msm(&bases, &scalars).map_err(|_| BbsError::InvalidScalar)?;
    Ok(G1Projective::from(G1Affine::generator()) + msm)
}

/// Sign a vector of scalar messages `(m_0, ..., m_{L-1})` under `sk` and `gens`.
pub fn sign(
    sk: &BbsSecretKey,
    gens: &PublicGenerators,
    messages: &[Fr],
) -> Result<BbsSignature, BbsError> {
    if sk.0.is_zero() {
        return Err(BbsError::InvalidScalar);
    }
    gens.validate()?;
    if gens.h.len() < messages.len() {
        return Err(BbsError::InsufficientGenerators {
            required: messages.len(),
            available: gens.h.len(),
        });
    }

    let mut rng = crate::zk_proofs::zk_secure_rng();
    let (e, mut inv) = loop {
        let candidate = Fr::rand(&mut rng);
        if candidate.is_zero() {
            continue;
        }
        if let Some(inv) = (sk.0 + candidate).inverse() {
            break (candidate, inv);
        }
    };

    let (s, b) = loop {
        let candidate_s = Fr::rand(&mut rng);
        if candidate_s.is_zero() {
            continue;
        }
        let b = compute_b_point(gens, &candidate_s, messages)?;
        if !b.is_zero() {
            break (candidate_s, b);
        }
    };

    let a = (b * inv).into_affine();
    inv.zeroize();

    let sig = BbsSignature { a, e, s };
    sig.validate()?;
    Ok(sig)
}

/// Verify a BBS+ signature over `messages` against `pk` and `gens` (fail-closed).
pub fn verify(
    pk: &BbsPublicKey,
    gens: &PublicGenerators,
    sig: &BbsSignature,
    messages: &[Fr],
) -> Result<bool, BbsError> {
    pk.validate()?;
    gens.validate()?;
    sig.validate()?;

    let b = compute_b_point(gens, &sig.s, messages)?.into_affine();
    let pk_plus_e_g2 = (pk.0.into_group() + G2Affine::generator() * sig.e).into_affine();
    if b.is_zero() || pk_plus_e_g2.is_zero() {
        return Ok(false);
    }

    // e(A, pk + g2 * e) == e(B, g2)  <=>  e(A, pk + g2 * e) * e(-B, g2) == 1
    let valid = Bls12_381::multi_pairing([sig.a, -b], [pk_plus_e_g2, G2Affine::generator()])
        .is_zero();
    Ok(valid)
}
