//! Unlinkable zero-knowledge selective-disclosure proofs for BBS+ over BLS12-381.
//!
//! Copyright (c) 2026 Timothy Charles Holborn
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)

use ark_bls12_381::{Bls12_381, Fr, G1Affine, G1Projective, G2Affine};
use ark_ec::pairing::Pairing;
use ark_ec::{AffineRepr, CurveGroup, VariableBaseMSM};
use ark_ff::{Field, UniformRand, Zero};
use zeroize::Zeroize;

use super::generators::{hash_to_fr_with_dst, PublicGenerators};
use super::signature::{compute_b_point, verify, BbsPublicKey, BbsSignature};
use super::{
    is_valid_non_identity_g1, read_compressed_fr, read_compressed_g1, read_u32_le,
    write_compressed, BbsError, COMPRESSED_FR_LEN, COMPRESSED_G1_LEN,
};

const PROOF_CHALLENGE_DST: &[u8] = b"QUALIADB_BBS_PLUS_PROOF_CHALLENGE_V1";
const PROOF_TRANSCRIPT_PREFIX: &[u8] = b"QUALIADB-BBS-PLUS-PROOF-TRANSCRIPT-V1";
const PROOF_FIXED_HEADER_LEN: usize = 3 * COMPRESSED_G1_LEN + 5 * COMPRESSED_FR_LEN + 8;

/// Unlinkable zero-knowledge proof of a valid BBS+ signature over `total_message_count`
/// attributes, revealing only `disclosed_indices` without disclosing hidden attributes or
/// allowing correlation back to the original signature or prior presentations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BbsSelectiveDisclosureProof {
    pub a_prime: G1Affine,
    pub a_bar: G1Affine,
    pub d: G1Affine,
    pub challenge: Fr,
    pub e_hat: Fr,
    pub r2_hat: Fr,
    pub r3_hat: Fr,
    pub s_prime_hat: Fr,
    pub m_hat: Vec<Fr>,
    pub disclosed_indices: Vec<usize>,
}

impl BbsSelectiveDisclosureProof {
    /// Validate non-identity and prime-order subgroup membership of all proof points,
    /// and verify `disclosed_indices` is strictly sorted without duplicates.
    pub fn validate_structure(&self) -> Result<(), BbsError> {
        if !is_valid_non_identity_g1(&self.a_prime)
            || !is_valid_non_identity_g1(&self.a_bar)
            || !is_valid_non_identity_g1(&self.d)
        {
            return Err(BbsError::InvalidPoint);
        }
        if self.disclosed_indices.windows(2).any(|w| w[0] >= w[1]) {
            return Err(BbsError::InvalidDisclosureSet);
        }
        Ok(())
    }

    /// Serialize proof into canonical compressed bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>, BbsError> {
        self.validate_structure()?;
        let disc_len = u32::try_from(self.disclosed_indices.len()).map_err(|_| {
            BbsError::SerializationError("disclosed index count exceeds u32::MAX".to_string())
        })?;
        let m_len = u32::try_from(self.m_hat.len()).map_err(|_| {
            BbsError::SerializationError("hidden response count exceeds u32::MAX".to_string())
        })?;

        let total_len = PROOF_FIXED_HEADER_LEN
            + self.disclosed_indices.len() * 4
            + self.m_hat.len() * COMPRESSED_FR_LEN;
        let mut out = Vec::with_capacity(total_len);

        for pt in [&self.a_prime, &self.a_bar, &self.d] {
            write_compressed(pt, &mut out)?;
        }
        for sc in [
            &self.challenge,
            &self.e_hat,
            &self.r2_hat,
            &self.r3_hat,
            &self.s_prime_hat,
        ] {
            write_compressed(sc, &mut out)?;
        }

        out.extend_from_slice(&disc_len.to_le_bytes());
        out.extend_from_slice(&m_len.to_le_bytes());
        for &idx in &self.disclosed_indices {
            let idx_u32 = u32::try_from(idx).map_err(|_| {
                BbsError::SerializationError("disclosed index exceeds u32::MAX".to_string())
            })?;
            out.extend_from_slice(&idx_u32.to_le_bytes());
        }
        for m in &self.m_hat {
            write_compressed(m, &mut out)?;
        }
        Ok(out)
    }

    /// Deserialize proof from compressed bytes, failing closed on trailing bytes,
    /// non-canonical encodings, invalid subgroup points, or non-strict index sets.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, BbsError> {
        if bytes.len() < PROOF_FIXED_HEADER_LEN {
            return Err(BbsError::SerializationError(format!(
                "proof too short: expected >= {PROOF_FIXED_HEADER_LEN} bytes, got {}",
                bytes.len()
            )));
        }
        let mut cursor = 0usize;

        let a_prime = read_compressed_g1(bytes, &mut cursor)?;
        let a_bar = read_compressed_g1(bytes, &mut cursor)?;
        let d = read_compressed_g1(bytes, &mut cursor)?;
        let challenge = read_compressed_fr(bytes, &mut cursor)?;
        let e_hat = read_compressed_fr(bytes, &mut cursor)?;
        let r2_hat = read_compressed_fr(bytes, &mut cursor)?;
        let r3_hat = read_compressed_fr(bytes, &mut cursor)?;
        let s_prime_hat = read_compressed_fr(bytes, &mut cursor)?;

        let disc_len = read_u32_le(bytes, &mut cursor)? as usize;
        let m_len = read_u32_le(bytes, &mut cursor)? as usize;

        let tail_expected = disc_len
            .checked_mul(4)
            .and_then(|v| {
                m_len
                    .checked_mul(COMPRESSED_FR_LEN)
                    .and_then(|m| v.checked_add(m))
            })
            .ok_or_else(|| {
                BbsError::SerializationError("proof vector length overflow".to_string())
            })?;
        let tail_remaining = bytes.len() - cursor;
        if tail_remaining != tail_expected {
            return Err(BbsError::SerializationError(format!(
                "proof tail length mismatch: expected {tail_expected} bytes, got {tail_remaining}"
            )));
        }

        let mut disclosed_indices = Vec::with_capacity(disc_len);
        for _ in 0..disc_len {
            disclosed_indices.push(read_u32_le(bytes, &mut cursor)? as usize);
        }
        let mut m_hat = Vec::with_capacity(m_len);
        for _ in 0..m_len {
            m_hat.push(read_compressed_fr(bytes, &mut cursor)?);
        }

        let proof = Self {
            a_prime,
            a_bar,
            d,
            challenge,
            e_hat,
            r2_hat,
            r3_hat,
            s_prime_hat,
            m_hat,
            disclosed_indices,
        };
        proof.validate_structure()?;
        Ok(proof)
    }
}

fn validate_disclosed_indices(indices: &[usize], total: usize) -> Result<Vec<usize>, BbsError> {
    if indices.iter().any(|&idx| idx >= total) {
        return Err(BbsError::InvalidDisclosureSet);
    }
    let mut sorted = indices.to_vec();
    sorted.sort_unstable();
    if sorted.windows(2).any(|w| w[0] == w[1]) {
        return Err(BbsError::InvalidDisclosureSet);
    }
    Ok(sorted)
}

fn validate_disclosed_messages(
    disclosed: &[(usize, Fr)],
    total: usize,
) -> Result<Vec<(usize, Fr)>, BbsError> {
    if disclosed.iter().any(|&(idx, _)| idx >= total) {
        return Err(BbsError::InvalidDisclosureSet);
    }
    let mut sorted = disclosed.to_vec();
    sorted.sort_unstable_by_key(|(idx, _)| *idx);
    if sorted.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(BbsError::InvalidDisclosureSet);
    }
    Ok(sorted)
}

fn compute_hidden_indices(total: usize, sorted_disclosed: &[usize]) -> Vec<usize> {
    let mut hidden = Vec::with_capacity(total.saturating_sub(sorted_disclosed.len()));
    let mut d_pos = 0usize;
    for idx in 0..total {
        if d_pos < sorted_disclosed.len() && sorted_disclosed[d_pos] == idx {
            d_pos += 1;
        } else {
            hidden.push(idx);
        }
    }
    hidden
}

#[allow(clippy::too_many_arguments)]
fn compute_proof_challenge(
    pk: &BbsPublicKey,
    gens: &PublicGenerators,
    total_message_count: usize,
    a_prime: &G1Affine,
    a_bar: &G1Affine,
    d: &G1Affine,
    t1: &G1Affine,
    t2: &G1Affine,
    sorted_disclosed: &[(usize, Fr)],
    nonce: &[u8],
) -> Result<Fr, BbsError> {
    let mut transcript = Vec::with_capacity(
        PROOF_TRANSCRIPT_PREFIX.len()
            + 96
            + (6 + total_message_count) * COMPRESSED_G1_LEN
            + 16
            + sorted_disclosed.len() * (8 + COMPRESSED_FR_LEN)
            + 8
            + nonce.len(),
    );
    transcript.extend_from_slice(PROOF_TRANSCRIPT_PREFIX);
    write_compressed(&pk.0, &mut transcript)?;
    write_compressed(&gens.h0, &mut transcript)?;
    transcript.extend_from_slice(&(total_message_count as u64).to_le_bytes());
    for hi in &gens.h[..total_message_count] {
        write_compressed(hi, &mut transcript)?;
    }
    for pt in [a_prime, a_bar, d, t1, t2] {
        write_compressed(pt, &mut transcript)?;
    }
    transcript.extend_from_slice(&(sorted_disclosed.len() as u64).to_le_bytes());
    for (idx, msg) in sorted_disclosed {
        transcript.extend_from_slice(&(*idx as u64).to_le_bytes());
        write_compressed(msg, &mut transcript)?;
    }
    transcript.extend_from_slice(&(nonce.len() as u64).to_le_bytes());
    transcript.extend_from_slice(nonce);

    Ok(hash_to_fr_with_dst(&transcript, PROOF_CHALLENGE_DST))
}

fn sample_nonzero_fr(rng: &mut impl ark_std::rand::Rng) -> Fr {
    loop {
        let v = Fr::rand(rng);
        if !v.is_zero() {
            return v;
        }
    }
}

/// Create an unlinkable zero-knowledge selective-disclosure proof as the holder (without `sk`),
/// revealing only `disclosed_indices` and binding `nonce`.
pub fn create_proof(
    pk: &BbsPublicKey,
    gens: &PublicGenerators,
    sig: &BbsSignature,
    messages: &[Fr],
    disclosed_indices: &[usize],
    nonce: &[u8],
) -> Result<BbsSelectiveDisclosureProof, BbsError> {
    pk.validate()?;
    gens.validate()?;
    sig.validate()?;
    if gens.h.len() < messages.len() {
        return Err(BbsError::InsufficientGenerators {
            required: messages.len(),
            available: gens.h.len(),
        });
    }
    let sorted_disclosed = validate_disclosed_indices(disclosed_indices, messages.len())?;

    // Fail-closed holder check: refuse to build a proof from an invalid signature.
    if !verify(pk, gens, sig, messages)? {
        return Err(BbsError::VerificationFailed);
    }

    let b = compute_b_point(gens, &sig.s, messages)?;
    let mut rng = crate::zk_proofs::zk_secure_rng();

    let (mut r1, mut r2, mut r3, mut s_prime, a_prime, a_bar, d) = loop {
        let mut cand_r1 = sample_nonzero_fr(&mut rng);
        let mut cand_r2 = sample_nonzero_fr(&mut rng);
        let mut cand_r3 = cand_r1.inverse().ok_or(BbsError::InvalidScalar)?;
        let mut cand_s_prime = sig.s - cand_r2 * cand_r3;

        let a_prime = (sig.a * cand_r1).into_affine();
        let b_r1 = b * cand_r1;
        let a_bar = (a_prime * (-sig.e) + b_r1).into_affine();
        let d = (b_r1 - gens.h0 * cand_r2).into_affine();

        if is_valid_non_identity_g1(&a_prime)
            && is_valid_non_identity_g1(&a_bar)
            && is_valid_non_identity_g1(&d)
        {
            break (cand_r1, cand_r2, cand_r3, cand_s_prime, a_prime, a_bar, d);
        }
        cand_r1.zeroize();
        cand_r2.zeroize();
        cand_r3.zeroize();
        cand_s_prime.zeroize();
    };

    let hidden_indices = compute_hidden_indices(messages.len(), &sorted_disclosed);
    let mut e_tilde = Fr::rand(&mut rng);
    let mut r2_tilde = Fr::rand(&mut rng);
    let mut r3_tilde = Fr::rand(&mut rng);
    let mut s_prime_tilde = Fr::rand(&mut rng);
    let mut m_tilde: Vec<Fr> = (0..hidden_indices.len())
        .map(|_| Fr::rand(&mut rng))
        .collect();

    // T1 = a_prime * (-e_tilde) + h0 * r2_tilde
    let t1_proj = a_prime * (-e_tilde) + gens.h0 * r2_tilde;

    // T2 = d * r3_tilde + h0 * (-s_prime_tilde) + sum_{j in hidden} h[j] * (-m_tilde[j])
    let mut t2_bases = Vec::with_capacity(2 + hidden_indices.len());
    let mut t2_scalars = Vec::with_capacity(2 + hidden_indices.len());
    t2_bases.push(d);
    t2_scalars.push(r3_tilde);
    t2_bases.push(gens.h0);
    t2_scalars.push(-s_prime_tilde);
    for (&j, &mt) in hidden_indices.iter().zip(m_tilde.iter()) {
        t2_bases.push(gens.h[j]);
        t2_scalars.push(-mt);
    }
    let t2_proj = G1Projective::msm(&t2_bases, &t2_scalars).map_err(|_| BbsError::InvalidScalar)?;

    let t_affines = G1Projective::normalize_batch(&[t1_proj, t2_proj]);
    let (t1, t2) = (t_affines[0], t_affines[1]);

    let disclosed_pairs: Vec<(usize, Fr)> = sorted_disclosed
        .iter()
        .map(|&idx| (idx, messages[idx]))
        .collect();

    let challenge = compute_proof_challenge(
        pk,
        gens,
        messages.len(),
        &a_prime,
        &a_bar,
        &d,
        &t1,
        &t2,
        &disclosed_pairs,
        nonce,
    )?;

    let e_hat = e_tilde + challenge * sig.e;
    let r2_hat = r2_tilde + challenge * r2;
    let r3_hat = r3_tilde + challenge * r3;
    let s_prime_hat = s_prime_tilde + challenge * s_prime;
    let m_hat: Vec<Fr> = hidden_indices
        .iter()
        .zip(m_tilde.iter())
        .map(|(&j, &mt)| mt + challenge * messages[j])
        .collect();

    r1.zeroize();
    r2.zeroize();
    r3.zeroize();
    s_prime.zeroize();
    e_tilde.zeroize();
    r2_tilde.zeroize();
    r3_tilde.zeroize();
    s_prime_tilde.zeroize();
    m_tilde.zeroize();

    Ok(BbsSelectiveDisclosureProof {
        a_prime,
        a_bar,
        d,
        challenge,
        e_hat,
        r2_hat,
        r3_hat,
        s_prime_hat,
        m_hat,
        disclosed_indices: sorted_disclosed,
    })
}

/// Verify an unlinkable BBS+ selective-disclosure proof against `pk`, `gens`,
/// `disclosed_messages`, `total_message_count`, and `nonce` (fail-closed).
pub fn verify_proof(
    pk: &BbsPublicKey,
    gens: &PublicGenerators,
    proof: &BbsSelectiveDisclosureProof,
    disclosed_messages: &[(usize, Fr)],
    total_message_count: usize,
    nonce: &[u8],
) -> Result<bool, BbsError> {
    pk.validate()?;
    gens.validate()?;
    proof.validate_structure()?;

    if gens.h.len() < total_message_count {
        return Err(BbsError::InsufficientGenerators {
            required: total_message_count,
            available: gens.h.len(),
        });
    }

    let sorted_disclosed = validate_disclosed_messages(disclosed_messages, total_message_count)?;
    if proof.disclosed_indices.len() != sorted_disclosed.len()
        || !proof
            .disclosed_indices
            .iter()
            .copied()
            .eq(sorted_disclosed.iter().map(|(idx, _)| *idx))
    {
        return Err(BbsError::InvalidDisclosureSet);
    }

    let expected_hidden = total_message_count - sorted_disclosed.len();
    if proof.m_hat.len() != expected_hidden {
        return Err(BbsError::ResponseCountMismatch {
            expected: expected_hidden,
            actual: proof.m_hat.len(),
        });
    }

    // Reconstruct T1 = (-e_hat) * A' + r2_hat * h0 - c * (A_bar - d)
    let t1_proj = G1Projective::msm(
        &[proof.a_prime, gens.h0, proof.a_bar, proof.d],
        &[-proof.e_hat, proof.r2_hat, -proof.challenge, proof.challenge],
    )
    .map_err(|_| BbsError::InvalidScalar)?;

    // Reconstruct T2 = r3_hat * d - s_prime_hat * h0 - c * g1
    //                  - sum_{i in D} (c * m_i) * h_i - sum_{j in H} m_hat_j * h_j
    let hidden_indices = compute_hidden_indices(total_message_count, &proof.disclosed_indices);
    let mut t2_bases = Vec::with_capacity(3 + total_message_count);
    let mut t2_scalars = Vec::with_capacity(3 + total_message_count);
    t2_bases.push(proof.d);
    t2_scalars.push(proof.r3_hat);
    t2_bases.push(gens.h0);
    t2_scalars.push(-proof.s_prime_hat);
    t2_bases.push(G1Affine::generator());
    t2_scalars.push(-proof.challenge);
    for &(idx, msg) in &sorted_disclosed {
        t2_bases.push(gens.h[idx]);
        t2_scalars.push(-(proof.challenge * msg));
    }
    for (&j, &mh) in hidden_indices.iter().zip(proof.m_hat.iter()) {
        t2_bases.push(gens.h[j]);
        t2_scalars.push(-mh);
    }
    let t2_proj = G1Projective::msm(&t2_bases, &t2_scalars).map_err(|_| BbsError::InvalidScalar)?;

    let t_affines = G1Projective::normalize_batch(&[t1_proj, t2_proj]);
    let (t1_prime, t2_prime) = (t_affines[0], t_affines[1]);

    let c_prime = compute_proof_challenge(
        pk,
        gens,
        total_message_count,
        &proof.a_prime,
        &proof.a_bar,
        &proof.d,
        &t1_prime,
        &t2_prime,
        &sorted_disclosed,
        nonce,
    )?;
    if c_prime != proof.challenge {
        return Ok(false);
    }

    // e(A', pk) == e(A_bar, g2)  <=>  e(A', pk) * e(-A_bar, g2) == 1
    let pairing_ok = Bls12_381::multi_pairing(
        [proof.a_prime, -proof.a_bar],
        [pk.0, G2Affine::generator()],
    )
    .is_zero();
    Ok(pairing_ok)
}
