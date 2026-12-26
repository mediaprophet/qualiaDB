// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Tier-2 BIP-327-style `MuSig2` key aggregation + BIP-340 verification, non-custodial cross-chain
//! adaptor-signature atomic swap helpers, `.q42` `NQuin` audit digest, and optional `alloc`-gated
//! RFC 9591 `frost-secp256k1-tr` 2-of-3 threshold signing.

#[cfg(feature = "alloc")]
use alloc::collections::BTreeMap;
#[cfg(feature = "alloc")]
use alloc::vec::Vec;

use k256::elliptic_curve::bigint::U256;
use k256::elliptic_curve::ff::PrimeField;
use k256::elliptic_curve::group::prime::PrimeCurveAffine;
use k256::elliptic_curve::ops::{LinearCombination, Reduce};
use k256::elliptic_curve::point::AffineCoordinates;
use k256::elliptic_curve::sec1::{FromEncodedPoint, ToEncodedPoint};
use k256::schnorr::{Signature as SchnorrSignature, SigningKey as SchnorrSigningKey, VerifyingKey as SchnorrVerifyingKey};
use k256::sha2::{Digest, Sha256};
use k256::{AffinePoint, EncodedPoint, FieldBytes, ProjectivePoint, Scalar};
use qualia_vault::NQuin;

/// Upper bound on zero-heap stack-sorted participants in `musig2_key_agg`.
pub const MAX_MUSIG_KEYS: usize = 32;

/// Errors returned by `MuSig2`, BIP-340 verification, adaptor swaps, and `FROST` helpers.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FrostMuSigError {
    EmptyKeySet, TooManyKeys, InvalidPublicKey, InvalidScalar, InvalidSignature, PointAtInfinity,
    InvalidAdaptorSignature, AdaptorExtractionMismatch, InvalidSignerSelection, FrostProtocolFailed,
}

/// Computes BIP-340/BIP-327 tagged SHA-256: `SHA256(SHA256(tag) || SHA256(tag) || parts...)`.
pub fn tagged_sha256(tag: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let tag_hash = Sha256::digest(tag);
    let mut h = Sha256::new();
    h.update(tag_hash);
    h.update(tag_hash);
    for p in parts { h.update(p); }
    let mut out = [0u8; 32];
    out.copy_from_slice(h.finalize().as_slice());
    out
}

#[inline]
fn hash_to_scalar(bytes: [u8; 32]) -> Scalar {
    <Scalar as Reduce<U256>>::reduce_bytes(FieldBytes::from_slice(&bytes))
}

#[inline]
fn parse_scalar_nonzero(bytes: &[u8; 32]) -> Result<Scalar, FrostMuSigError> {
    let s = Option::<Scalar>::from(Scalar::from_repr(*FieldBytes::from_slice(bytes))).ok_or(FrostMuSigError::InvalidScalar)?;
    if bool::from(s.is_zero()) { return Err(FrostMuSigError::InvalidScalar); }
    Ok(s)
}

#[inline]
fn parse_compressed_point(bytes: &[u8; 33]) -> Result<AffinePoint, FrostMuSigError> {
    let ep = EncodedPoint::from_bytes(bytes.as_slice()).map_err(|_| FrostMuSigError::InvalidPublicKey)?;
    let pt = Option::<AffinePoint>::from(AffinePoint::from_encoded_point(&ep)).ok_or(FrostMuSigError::InvalidPublicKey)?;
    if bool::from(pt.is_identity()) { return Err(FrostMuSigError::PointAtInfinity); }
    Ok(pt)
}

#[inline]
fn compress_point(point: AffinePoint) -> Result<[u8; 33], FrostMuSigError> {
    if bool::from(point.is_identity()) { return Err(FrostMuSigError::PointAtInfinity); }
    let ep = point.to_encoded_point(true);
    let raw = ep.as_bytes();
    if raw.len() != 33 { return Err(FrostMuSigError::InvalidPublicKey); }
    let mut out = [0u8; 33];
    out.copy_from_slice(raw);
    Ok(out)
}

#[inline]
fn combine_adaptor_nonce(r_prime: AffinePoint, t_pt: AffinePoint) -> Result<(AffinePoint, bool), FrostMuSigError> {
    let r_agg = (ProjectivePoint::from(r_prime) + ProjectivePoint::from(t_pt)).to_affine();
    if bool::from(r_agg.is_identity()) { return Err(FrostMuSigError::PointAtInfinity); }
    let r_odd = bool::from(r_agg.y_is_odd());
    Ok((if r_odd { -r_agg } else { r_agg }, r_odd))
}

/// Verifies a raw BIP-340 Schnorr signature against a 32-byte x-only public key.
pub fn verify_bip340_schnorr(x_only_pk: &[u8; 32], message: &[u8], sig_64: &[u8; 64]) -> Result<(), FrostMuSigError> {
    let vk = SchnorrVerifyingKey::from_bytes(x_only_pk.as_slice()).map_err(|_| FrostMuSigError::InvalidPublicKey)?;
    let sig = SchnorrSignature::try_from(sig_64.as_slice()).map_err(|_| FrostMuSigError::InvalidSignature)?;
    vk.verify_raw(message, &sig).map_err(|_| FrostMuSigError::InvalidSignature)
}

/// Group-key-bound BIP-327-style `MuSig2` aggregated public key context.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MuSig2KeyAgg {
    pub pubkey_list_hash: [u8; 32],
    pub second_key: [u8; 33],
    pub has_second_key: u8,
    pub y_was_odd: u8,
    pub agg_point_even: AffinePoint,
    pub x_only_bytes: [u8; 32],
}

impl MuSig2KeyAgg {
    /// Converts the aggregated x-only key into a `k256::schnorr::VerifyingKey`.
    pub fn verifying_key(&self) -> Result<SchnorrVerifyingKey, FrostMuSigError> {
        SchnorrVerifyingKey::from_bytes(self.x_only_bytes.as_slice()).map_err(|_| FrostMuSigError::InvalidPublicKey)
    }
}

/// Computes the BIP-327 `KeyAgg` coefficient for compressed participant key `pk_33`.
pub fn musig2_key_agg_coeff(agg: &MuSig2KeyAgg, pk_33: &[u8; 33]) -> Result<Scalar, FrostMuSigError> {
    let _ = parse_compressed_point(pk_33)?;
    if agg.has_second_key != 0 && *pk_33 == agg.second_key { return Ok(Scalar::ONE); }
    Ok(hash_to_scalar(tagged_sha256(b"KeyAgg coefficient", &[&agg.pubkey_list_hash, pk_33])))
}

/// Aggregates up to `MAX_MUSIG_KEYS` compressed 33-byte keys with sorted rogue-key binding.
pub fn musig2_key_agg(pubkeys: &[[u8; 33]]) -> Result<MuSig2KeyAgg, FrostMuSigError> {
    if pubkeys.is_empty() { return Err(FrostMuSigError::EmptyKeySet); }
    if pubkeys.len() > MAX_MUSIG_KEYS { return Err(FrostMuSigError::TooManyKeys); }
    let mut sorted = [[0u8; 33]; MAX_MUSIG_KEYS];
    for (i, pk) in pubkeys.iter().enumerate() { let _ = parse_compressed_point(pk)?; sorted[i] = *pk; }
    let count = pubkeys.len();
    for i in 1..count {
        let key = sorted[i];
        let mut j = i;
        while j > 0 && sorted[j - 1] > key { sorted[j] = sorted[j - 1]; j -= 1; }
        sorted[j] = key;
    }
    let tag_hash = Sha256::digest(b"KeyAgg list");
    let mut h = Sha256::new();
    h.update(tag_hash); h.update(tag_hash);
    for pk in &sorted[..count] { h.update(pk); }
    let mut pubkey_list_hash = [0u8; 32];
    pubkey_list_hash.copy_from_slice(h.finalize().as_slice());
    let (mut second_key, mut has_second_key) = ([0u8; 33], 0u8);
    for pk in &sorted[1..count] {
        if *pk != sorted[0] { second_key = *pk; has_second_key = 1; break; }
    }
    let mut q = ProjectivePoint::IDENTITY;
    for pk in &sorted[..count] {
        let pt = parse_compressed_point(pk)?;
        let coeff = if has_second_key != 0 && *pk == second_key {
            Scalar::ONE
        } else {
            hash_to_scalar(tagged_sha256(b"KeyAgg coefficient", &[&pubkey_list_hash, pk]))
        };
        q += ProjectivePoint::from(pt) * coeff;
    }
    let q_aff = q.to_affine();
    if bool::from(q_aff.is_identity()) { return Err(FrostMuSigError::PointAtInfinity); }
    let y_odd = bool::from(q_aff.y_is_odd());
    let agg_point_even = if y_odd { -q_aff } else { q_aff };
    let mut x_only_bytes = [0u8; 32];
    x_only_bytes.copy_from_slice(agg_point_even.x().as_slice());
    Ok(MuSig2KeyAgg { pubkey_list_hash, second_key, has_second_key, y_was_odd: u8::from(y_odd), agg_point_even, x_only_bytes })
}

/// Secret and public dual-nonce pair for a `MuSig2` signing round.
#[derive(Copy, Clone, Debug)]
pub struct MuSig2NoncePair { k1: Scalar, k2: Scalar, pub pub_nonce: [[u8; 33]; 2] }

/// Generates deterministic dual nonces `(k1, k2)` and compressed `(R1, R2)`.
pub fn musig2_nonce_gen(secret_scalar: &Scalar, agg: &MuSig2KeyAgg, msg: &[u8], aux_rand: &[u8; 32]) -> Result<MuSig2NoncePair, FrostMuSigError> {
    let sk_bytes = secret_scalar.to_bytes();
    let k1 = hash_to_scalar(tagged_sha256(b"MuSig/nonce", &[&[0u8], &sk_bytes, &agg.x_only_bytes, msg, aux_rand]));
    let k2 = hash_to_scalar(tagged_sha256(b"MuSig/nonce", &[&[1u8], &sk_bytes, &agg.x_only_bytes, msg, aux_rand]));
    if bool::from(k1.is_zero()) || bool::from(k2.is_zero()) { return Err(FrostMuSigError::InvalidScalar); }
    Ok(MuSig2NoncePair {
        k1, k2,
        pub_nonce: [compress_point((ProjectivePoint::GENERATOR * k1).to_affine())?, compress_point((ProjectivePoint::GENERATOR * k2).to_affine())?],
    })
}

/// Aggregates participant public dual-nonces and returns `(b, R_even, r_was_odd)`.
pub fn musig2_agg_nonces(nonces: &[[[u8; 33]; 2]], agg: &MuSig2KeyAgg, msg: &[u8]) -> Result<(Scalar, AffinePoint, u8), FrostMuSigError> {
    if nonces.is_empty() { return Err(FrostMuSigError::EmptyKeySet); }
    let (mut r1_sum, mut r2_sum) = (ProjectivePoint::IDENTITY, ProjectivePoint::IDENTITY);
    for pair in nonces {
        r1_sum += ProjectivePoint::from(parse_compressed_point(&pair[0])?);
        r2_sum += ProjectivePoint::from(parse_compressed_point(&pair[1])?);
    }
    let (r1_b, r2_b) = (compress_point(r1_sum.to_affine())?, compress_point(r2_sum.to_affine())?);
    let b = hash_to_scalar(tagged_sha256(b"MuSig/noncecoef", &[&r1_b, &r2_b, &agg.x_only_bytes, msg]));
    let r_raw = (r1_sum + r2_sum * b).to_affine();
    if bool::from(r_raw.is_identity()) { return Err(FrostMuSigError::PointAtInfinity); }
    let r_odd = bool::from(r_raw.y_is_odd());
    Ok((b, if r_odd { -r_raw } else { r_raw }, u8::from(r_odd)))
}

/// Computes a participant's partial `MuSig2` signature scalar `s_i`.
pub fn musig2_partial_sign(
    secret_scalar: &Scalar, nonce: &MuSig2NoncePair, agg: &MuSig2KeyAgg,
    nonce_coef_b: Scalar, r_even: AffinePoint, r_was_odd: u8, msg: &[u8],
) -> Result<Scalar, FrostMuSigError> {
    if bool::from(secret_scalar.is_zero()) { return Err(FrostMuSigError::InvalidScalar); }
    let pk_33 = compress_point((ProjectivePoint::GENERATOR * *secret_scalar).to_affine())?;
    let a_i = musig2_key_agg_coeff(agg, &pk_33)?;
    let x_i = if agg.y_was_odd != 0 { -(a_i * *secret_scalar) } else { a_i * *secret_scalar };
    let k_raw = nonce.k1 + nonce_coef_b * nonce.k2;
    let k_eff = if r_was_odd != 0 { -k_raw } else { k_raw };
    let e = hash_to_scalar(tagged_sha256(b"BIP0340/challenge", &[r_even.x().as_slice(), &agg.x_only_bytes, msg]));
    Ok(k_eff + e * x_i)
}

/// Combines partial `MuSig2` scalars into a verified 64-byte BIP-340 Schnorr signature.
pub fn musig2_combine_partials(partials: &[Scalar], agg: &MuSig2KeyAgg, r_even: AffinePoint, msg: &[u8]) -> Result<[u8; 64], FrostMuSigError> {
    if partials.is_empty() { return Err(FrostMuSigError::EmptyKeySet); }
    let mut s = Scalar::ZERO;
    for p in partials { s += *p; }
    if bool::from(s.is_zero()) { return Err(FrostMuSigError::InvalidSignature); }
    let mut sig = [0u8; 64];
    sig[0..32].copy_from_slice(r_even.x().as_slice());
    sig[32..64].copy_from_slice(s.to_bytes().as_slice());
    verify_bip340_schnorr(&agg.x_only_bytes, msg, &sig)?;
    Ok(sig)
}

/// BIP-340 Schnorr adaptor pre-signature locked to an adaptor point `T = t * G`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AdaptorPreSignature { pub r_prime_33: [u8; 33], pub s_prime_32: [u8; 32] }

/// Produces a deterministic adaptor pre-signature locked to `adaptor_point_33 = t * G`.
pub fn adaptor_presign(
    signing_key: &SchnorrSigningKey, adaptor_point_33: &[u8; 33], msg: &[u8], aux_rand: &[u8; 32],
) -> Result<AdaptorPreSignature, FrostMuSigError> {
    let t_pt = parse_compressed_point(adaptor_point_33)?;
    let d: Scalar = **signing_key.as_nonzero_scalar();
    let d_bytes = d.to_bytes();
    let pk_x = signing_key.verifying_key().to_bytes();
    let k = hash_to_scalar(tagged_sha256(b"qualia-utxo/adaptor-nonce/v1", &[&d_bytes, adaptor_point_33, msg, aux_rand]));
    if bool::from(k.is_zero()) { return Err(FrostMuSigError::InvalidScalar); }
    let r_prime = (ProjectivePoint::GENERATOR * k).to_affine();
    let r_prime_33 = compress_point(r_prime)?;
    let (r_final, r_odd) = combine_adaptor_nonce(r_prime, t_pt)?;
    let k_eff = if r_odd { -k } else { k };
    let e = hash_to_scalar(tagged_sha256(b"BIP0340/challenge", &[r_final.x().as_slice(), pk_x.as_slice(), msg]));
    let s_prime = k_eff + e * d;
    if bool::from(s_prime.is_zero()) { return Err(FrostMuSigError::InvalidAdaptorSignature); }
    let (mut s_prime_32, mut pk_32) = ([0u8; 32], [0u8; 32]);
    s_prime_32.copy_from_slice(s_prime.to_bytes().as_slice());
    pk_32.copy_from_slice(pk_x.as_slice());
    let pre = AdaptorPreSignature { r_prime_33, s_prime_32 };
    adaptor_verify_presig(&pk_32, adaptor_point_33, msg, &pre)?;
    Ok(pre)
}

/// Verifies an adaptor pre-signature before counterparty lockup: `s'*G - e*P == +/- R'`.
pub fn adaptor_verify_presig(
    x_only_pk: &[u8; 32], adaptor_point_33: &[u8; 33], msg: &[u8], pre: &AdaptorPreSignature,
) -> Result<(), FrostMuSigError> {
    let vk = SchnorrVerifyingKey::from_bytes(x_only_pk.as_slice()).map_err(|_| FrostMuSigError::InvalidPublicKey)?;
    let (r_prime, t_pt) = (parse_compressed_point(&pre.r_prime_33)?, parse_compressed_point(adaptor_point_33)?);
    let s_prime = parse_scalar_nonzero(&pre.s_prime_32)?;
    let (r_final, r_odd) = combine_adaptor_nonce(r_prime, t_pt)?;
    let e = hash_to_scalar(tagged_sha256(b"BIP0340/challenge", &[r_final.x().as_slice(), x_only_pk, msg]));
    let lhs = ProjectivePoint::lincomb(&ProjectivePoint::GENERATOR, &s_prime, &ProjectivePoint::from(*vk.as_affine()), &-e).to_affine();
    if lhs != if r_odd { -r_prime } else { r_prime } { return Err(FrostMuSigError::InvalidAdaptorSignature); }
    Ok(())
}

/// Completes an adaptor pre-signature into a valid 64-byte BIP-340 signature using secret `t`.
pub fn adaptor_complete(
    x_only_pk: &[u8; 32], adaptor_secret_32: &[u8; 32], msg: &[u8], pre: &AdaptorPreSignature,
) -> Result<[u8; 64], FrostMuSigError> {
    let t = parse_scalar_nonzero(adaptor_secret_32)?;
    let t_pt = (ProjectivePoint::GENERATOR * t).to_affine();
    adaptor_verify_presig(x_only_pk, &compress_point(t_pt)?, msg, pre)?;
    let (r_final, r_odd) = combine_adaptor_nonce(parse_compressed_point(&pre.r_prime_33)?, t_pt)?;
    let s_prime = parse_scalar_nonzero(&pre.s_prime_32)?;
    let s = if r_odd { s_prime - t } else { s_prime + t };
    if bool::from(s.is_zero()) { return Err(FrostMuSigError::InvalidSignature); }
    let mut sig = [0u8; 64];
    sig[0..32].copy_from_slice(r_final.x().as_slice());
    sig[32..64].copy_from_slice(s.to_bytes().as_slice());
    verify_bip340_schnorr(x_only_pk, msg, &sig)?;
    Ok(sig)
}

/// Extracts and verifies the adaptor secret scalar `t` from `(pre_sig, completed_sig, T)`.
pub fn adaptor_extract_secret(
    pre: &AdaptorPreSignature, completed_sig_64: &[u8; 64], adaptor_point_33: &[u8; 33],
) -> Result<[u8; 32], FrostMuSigError> {
    let (r_prime, t_pt) = (parse_compressed_point(&pre.r_prime_33)?, parse_compressed_point(adaptor_point_33)?);
    let s_prime = parse_scalar_nonzero(&pre.s_prime_32)?;
    let mut s_bytes = [0u8; 32];
    s_bytes.copy_from_slice(&completed_sig_64[32..64]);
    let s = parse_scalar_nonzero(&s_bytes)?;
    let (r_final, r_odd) = combine_adaptor_nonce(r_prime, t_pt)?;
    if r_final.x().as_slice() != &completed_sig_64[0..32] { return Err(FrostMuSigError::AdaptorExtractionMismatch); }
    let t = if r_odd { s_prime - s } else { s - s_prime };
    if bool::from(t.is_zero()) || (ProjectivePoint::GENERATOR * t).to_affine() != t_pt {
        return Err(FrostMuSigError::AdaptorExtractionMismatch);
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(t.to_bytes().as_slice());
    Ok(out)
}

/// Computes a deterministic domain-separated BLAKE3 audit digest over `.q42` `NQuin` records.
pub fn nquin_audit_digest(records: &[NQuin]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-utxo/q42-nquin-audit/v1\0");
    h.update(&(records.len() as u64).to_le_bytes());
    for rec in records {
        h.update(&rec.subject_id.to_le_bytes()); h.update(&rec.predicate_id.to_le_bytes());
        h.update(&rec.object_id.to_le_bytes()); h.update(&rec.graph_context_id.to_le_bytes());
        h.update(&rec.temporal_epoch.to_le_bytes()); h.update(&rec.flags_and_tier.to_le_bytes());
    }
    *h.finalize().as_bytes()
}

/// Verified RFC 9591 `frost-secp256k1-tr` 2-of-3 quorum signature bundle.
#[cfg(feature = "alloc")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrostQuorumSignature {
    pub verifying_key_bytes: Vec<u8>,
    pub signature_bytes: Vec<u8>,
    pub audit_digest: [u8; 32],
}

/// Runs RFC 9591 `frost-secp256k1-tr` 2-of-3 dealer keygen, round1/round2 signing, aggregate, and verify.
#[cfg(feature = "alloc")]
pub fn frost_sign_and_verify_2_of_3<R>(
    audit_digest: [u8; 32], signer_indices: (usize, usize), rng: &mut R,
) -> Result<FrostQuorumSignature, FrostMuSigError>
where R: frost_secp256k1_tr::rand_core::RngCore + frost_secp256k1_tr::rand_core::CryptoRng {
    use frost_secp256k1_tr as frost;
    if signer_indices.0 >= 3 || signer_indices.1 >= 3 || signer_indices.0 == signer_indices.1 {
        return Err(FrostMuSigError::InvalidSignerSelection);
    }
    let (shares, pubkey_package) = frost::keys::generate_with_dealer(3, 2, frost::keys::IdentifierList::Default, &mut *rng)
        .map_err(|_| FrostMuSigError::FrostProtocolFailed)?;
    let mut kps = Vec::with_capacity(3);
    for (_, ss) in shares { kps.push(frost::keys::KeyPackage::try_from(ss).map_err(|_| FrostMuSigError::FrostProtocolFailed)?); }
    let chosen = [&kps[signer_indices.0], &kps[signer_indices.1]];
    let (mut nonces_v, mut commits) = (Vec::with_capacity(2), BTreeMap::new());
    for kp in chosen {
        let (n, c) = frost::round1::commit(kp.signing_share(), rng);
        commits.insert(*kp.identifier(), c); nonces_v.push(n);
    }
    let pkg = frost::SigningPackage::new(commits, &audit_digest);
    let mut sig_shares = BTreeMap::new();
    for (kp, n) in chosen.iter().zip(nonces_v.iter()) {
        sig_shares.insert(*kp.identifier(), frost::round2::sign(&pkg, n, kp).map_err(|_| FrostMuSigError::FrostProtocolFailed)?);
    }
    let group_sig = frost::aggregate(&pkg, &sig_shares, &pubkey_package).map_err(|_| FrostMuSigError::FrostProtocolFailed)?;
    pubkey_package.verifying_key().verify(&audit_digest, &group_sig).map_err(|_| FrostMuSigError::InvalidSignature)?;
    let verifying_key_bytes = pubkey_package.verifying_key().serialize().map_err(|_| FrostMuSigError::FrostProtocolFailed)?;
    let signature_bytes = group_sig.serialize().map_err(|_| FrostMuSigError::FrostProtocolFailed)?;
    Ok(FrostQuorumSignature { verifying_key_bytes, signature_bytes, audit_digest })
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    #[test]
    fn musig2_binding_order_invariance_and_rogue_key_defense() {
        let d1: Scalar = **VaultMasterSeed::from_bytes([0x11; 32]).derive_schnorr_key(VaultBranch::MutualCredit, 1, b"m").as_nonzero_scalar();
        let d2: Scalar = **VaultMasterSeed::from_bytes([0x22; 32]).derive_schnorr_key(VaultBranch::MutualCredit, 2, b"m").as_nonzero_scalar();
        let pk1 = compress_point((ProjectivePoint::GENERATOR * d1).to_affine()).unwrap();
        let pk2 = compress_point((ProjectivePoint::GENERATOR * d2).to_affine()).unwrap();
        let agg_ab = musig2_key_agg(&[pk1, pk2]).unwrap();
        assert_eq!(agg_ab.x_only_bytes, musig2_key_agg(&[pk2, pk1]).unwrap().x_only_bytes);
        let td: Scalar = **VaultMasterSeed::from_bytes([0x33; 32]).derive_schnorr_key(VaultBranch::MutualCredit, 3, b"t").as_nonzero_scalar();
        let target_pt = ProjectivePoint::GENERATOR * td;
        let rogue_pk = compress_point((target_pt - ProjectivePoint::GENERATOR * d1).to_affine()).unwrap();
        assert_ne!(musig2_key_agg(&[pk1, rogue_pk]).unwrap().x_only_bytes, target_pt.to_affine().x().as_slice());
        let msg = b"qualia-utxo/musig2-settlement-test";
        let n1 = musig2_nonce_gen(&d1, &agg_ab, msg, &[0xA1; 32]).unwrap();
        let n2 = musig2_nonce_gen(&d2, &agg_ab, msg, &[0xB2; 32]).unwrap();
        let (b, r_even, r_odd) = musig2_agg_nonces(&[n1.pub_nonce, n2.pub_nonce], &agg_ab, msg).unwrap();
        let s1 = musig2_partial_sign(&d1, &n1, &agg_ab, b, r_even, r_odd, msg).unwrap();
        let s2 = musig2_partial_sign(&d2, &n2, &agg_ab, b, r_even, r_odd, msg).unwrap();
        let sig = musig2_combine_partials(&[s1, s2], &agg_ab, r_even, msg).unwrap();
        verify_bip340_schnorr(&agg_ab.x_only_bytes, msg, &sig).unwrap();
        assert_eq!(verify_bip340_schnorr(&agg_ab.x_only_bytes, b"tampered", &sig), Err(FrostMuSigError::InvalidSignature));
    }

    #[test]
    fn adaptor_swap_both_parities_extract_exact_secret() {
        let sk = VaultMasterSeed::from_bytes([0x44; 32]).derive_schnorr_key(VaultBranch::CommercialContracts, 9, b"swap");
        let mut pk_32 = [0u8; 32]; pk_32.copy_from_slice(sk.verifying_key().to_bytes().as_slice());
        let msg = nquin_audit_digest(&[NQuin { subject_id: 1, predicate_id: 2, object_id: 3, graph_context_id: 4, temporal_epoch: 5, flags_and_tier: 6 }]);
        let (mut saw_even, mut saw_odd) = (false, false);
        for ctr in 1u8..64 {
            let t_bytes = tagged_sha256(b"test/adaptor-t", &[&[ctr]]);
            let t_33 = compress_point((ProjectivePoint::GENERATOR * parse_scalar_nonzero(&t_bytes).unwrap()).to_affine()).unwrap();
            let pre = adaptor_presign(&sk, &t_33, &msg, &[ctr; 32]).unwrap();
            let (_, r_odd) = combine_adaptor_nonce(parse_compressed_point(&pre.r_prime_33).unwrap(), parse_compressed_point(&t_33).unwrap()).unwrap();
            if r_odd { saw_odd = true; } else { saw_even = true; }
            let completed = adaptor_complete(&pk_32, &t_bytes, &msg, &pre).unwrap();
            assert_eq!(adaptor_extract_secret(&pre, &completed, &t_33).unwrap(), t_bytes);
            if saw_even && saw_odd { break; }
        }
        assert!(saw_even && saw_odd);
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn frost_2_of_3_signs_q42_nquin_audit_digest() {
        use shake::digest::{ExtendableOutput, Update, XofReader};
        struct ShakeRng(shake::Shake256Reader);
        impl frost_secp256k1_tr::rand_core::RngCore for ShakeRng {
            fn next_u32(&mut self) -> u32 { let mut b = [0u8; 4]; self.fill_bytes(&mut b); u32::from_le_bytes(b) }
            fn next_u64(&mut self) -> u64 { let mut b = [0u8; 8]; self.fill_bytes(&mut b); u64::from_le_bytes(b) }
            fn fill_bytes(&mut self, dest: &mut [u8]) { self.0.read(dest); }
            fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), frost_secp256k1_tr::rand_core::Error> { self.fill_bytes(dest); Ok(()) }
        }
        impl frost_secp256k1_tr::rand_core::CryptoRng for ShakeRng {}
        let mut xof = shake::Shake256::default(); xof.update(b"qualia-utxo/frost-test-seed/v1");
        let mut rng = ShakeRng(xof.finalize_xof());
        let digest = nquin_audit_digest(&[
            NQuin { subject_id: 10, predicate_id: 20, object_id: 30, graph_context_id: 40, temporal_epoch: 50, flags_and_tier: 1 },
            NQuin { subject_id: 11, predicate_id: 21, object_id: 31, graph_context_id: 40, temporal_epoch: 51, flags_and_tier: 1 },
        ]);
        let quorum = frost_sign_and_verify_2_of_3(digest, (0, 2), &mut rng).unwrap();
        assert_eq!(quorum.audit_digest, digest);
        assert!(!quorum.verifying_key_bytes.is_empty() && !quorum.signature_bytes.is_empty());
        assert_eq!(frost_sign_and_verify_2_of_3(digest, (1, 1), &mut rng), Err(FrostMuSigError::InvalidSignerSelection));
    }
}
