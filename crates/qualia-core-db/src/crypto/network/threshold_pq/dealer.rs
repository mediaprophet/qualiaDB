//! Verifiable M-of-N Shamir/Feldman dealer and Lagrange secret reconstruction over GF(2^61 - 1).
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use zeroize::Zeroizing;

use super::types::{
    ThresholdCustodyPolicy, ThresholdGroupPublicKey, ThresholdShareCommitment, ThresholdShareSecret,
};
use crate::crypto::network::digest::shake256_xof;
use crate::crypto::network::entropy::fill_os;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::qecp::QecpSecretKey87;

/// Mersenne prime `p = 2^61 - 1` for exact overflow-free `u128` field arithmetic.
const PRIME_P: u64 = (1u64 << 61) - 1;

#[inline]
fn fp_add(a: u64, b: u64) -> u64 {
    let s = (a as u128) + (b as u128);
    (s % (PRIME_P as u128)) as u64
}

#[inline]
fn fp_sub(a: u64, b: u64) -> u64 {
    if a >= b {
        a - b
    } else {
        PRIME_P - (b - a)
    }
}

#[inline]
fn fp_mul(a: u64, b: u64) -> u64 {
    (((a as u128) * (b as u128)) % (PRIME_P as u128)) as u64
}

fn fp_pow(mut base: u64, mut exp: u64) -> u64 {
    let mut acc = 1u64;
    while exp > 0 {
        if (exp & 1) == 1 {
            acc = fp_mul(acc, base);
        }
        base = fp_mul(base, base);
        exp >>= 1;
    }
    acc
}

#[inline]
fn fp_inv(a: u64) -> Result<u64, CryptoError> {
    if a == 0 {
        return Err(CryptoError::CryptoFailure);
    }
    Ok(fp_pow(a, PRIME_P - 2))
}

fn eval_poly(coeffs: &[u64], x: u64) -> u64 {
    let mut acc = 0u64;
    for &c in coeffs.iter().rev() {
        acc = fp_add(fp_mul(acc, x), c);
    }
    acc
}

/// Dealer for M-of-N PQ threshold custody groups.
pub struct ThresholdDealer;

impl ThresholdDealer {
    /// Deals an M-of-N custody group from fresh OS entropy.
    pub fn deal(
        policy: &ThresholdCustodyPolicy,
    ) -> Result<(ThresholdGroupPublicKey, Vec<ThresholdShareSecret>), CryptoError> {
        let mut seed = Zeroizing::new([0u8; 32]);
        fill_os(&mut seed[..])?;
        Self::deal_from_seed(policy, &seed)
    }

    /// Deterministically deals an M-of-N PQ threshold custody group from a 32-byte seed.
    pub fn deal_from_seed(
        policy: &ThresholdCustodyPolicy,
        seed: &[u8; 32],
    ) -> Result<(ThresholdGroupPublicKey, Vec<ThresholdShareSecret>), CryptoError> {
        // Re-validate policy bounds fail-closed.
        let _ = ThresholdCustodyPolicy::new(policy.threshold_m, policy.total_n, policy.epoch)?;

        let m = policy.threshold_m as usize;
        let n = policy.total_n as usize;

        // Expand polynomial coefficients for 8 x 32-bit secret limbs over GF(2^61 - 1).
        let stream_len = 32 + 8 * (m.saturating_sub(1)) * 8;
        let mut stream = Zeroizing::new(vec![0u8; stream_len]);
        let epoch_be = policy.epoch.to_be_bytes();
        let mn = [policy.threshold_m, policy.total_n];
        shake256_xof(
            &[b"qualia:threshold-pq:dealer:v1", &mn, &epoch_be, seed],
            &mut stream[..],
        );
        let mut cursor = 0usize;

        let mut master_secret = Zeroizing::new([0u8; 32]);
        master_secret.copy_from_slice(&stream[cursor..cursor + 32]);
        cursor += 32;

        // coeffs[limb][deg] for 8 limbs (each encoding 4 bytes of master_secret as u32 < PRIME_P).
        let mut coeffs: Vec<Vec<u64>> = Vec::with_capacity(8);
        for limb in 0..8 {
            let mut poly = vec![0u64; m];
            poly[0] = u32::from_le_bytes(master_secret[limb * 4..limb * 4 + 4].try_into().unwrap()) as u64;
            for coeff in poly.iter_mut().skip(1) {
                let raw: [u8; 8] = stream[cursor..cursor + 8].try_into().unwrap();
                cursor += 8;
                *coeff = u64::from_le_bytes(raw) % PRIME_P;
            }
            coeffs.push(poly);
        }

        // Hash-based PQ Feldman-style commitments to every polynomial coefficient degree k in 0..m.
        let mut polynomial_commitments = Vec::with_capacity(m);
        for k in 0..m {
            let mut h = blake3::Hasher::new_derive_key("qualia:threshold-pq:poly-commit:v1");
            h.update(&(k as u32).to_be_bytes());
            h.update(&policy.epoch.to_be_bytes());
            for limb in 0..8 {
                h.update(&coeffs[limb][k].to_le_bytes());
            }
            polynomial_commitments.push(*h.finalize().as_bytes());
        }

        // First pass: derive per-participant QECP-87 keys & Shamir shares to compute group_id.
        let mut raw_shares = Vec::with_capacity(n);
        let mut group_hasher = blake3::Hasher::new_derive_key("qualia:threshold-pq:group-id:v1");
        group_hasher.update(&[policy.threshold_m, policy.total_n]);
        group_hasher.update(&policy.epoch.to_be_bytes());
        for c in &polynomial_commitments {
            group_hasher.update(c);
        }

        for idx in 1..=policy.total_n {
            let mut limbs = [0u64; 8];
            for limb in 0..8 {
                limbs[limb] = eval_poly(&coeffs[limb], idx as u64);
            }
            let mut sh_h = blake3::Hasher::new_derive_key("qualia:threshold-pq:share-commit:v1");
            sh_h.update(&[idx]);
            sh_h.update(&policy.epoch.to_be_bytes());
            for l in &limbs {
                sh_h.update(&l.to_le_bytes());
            }
            let shamir_commitment = *sh_h.finalize().as_bytes();

            let domain = format!(
                "qualia:threshold-pq:share:{}:{}:{}:{}",
                policy.threshold_m, policy.total_n, policy.epoch, idx
            );
            let (qecp_sk, qecp_pk) = QecpSecretKey87::derive_from_master_seed(seed, domain.as_bytes());
            group_hasher.update(&[idx]);
            group_hasher.update(&shamir_commitment);
            group_hasher.update(&qecp_pk.fingerprint32());

            raw_shares.push((idx, limbs, shamir_commitment, qecp_sk, qecp_pk));
        }
        let group_id = *group_hasher.finalize().as_bytes();

        let mut share_commitments = Vec::with_capacity(n);
        let mut secrets = Vec::with_capacity(n);
        for (signer_id, shamir_limbs, shamir_commitment, qecp_sk, qecp_pk) in raw_shares {
            share_commitments.push(ThresholdShareCommitment {
                signer_id,
                group_id,
                epoch: policy.epoch,
                share_pk: qecp_pk,
                shamir_commitment,
            });
            secrets.push(ThresholdShareSecret {
                signer_id,
                group_id,
                epoch: policy.epoch,
                shamir_limbs,
                shamir_commitment,
                qecp_sk,
                qecp_pk,
            });
        }

        let group_pk = ThresholdGroupPublicKey {
            policy: *policy,
            group_id,
            polynomial_commitments,
            share_commitments,
        };
        Ok((group_pk, secrets))
    }

    /// Reconstructs the 32-byte master custody secret from any `>= M` distinct valid shares
    /// via exact Lagrange interpolation at `x = 0` over `GF(2^61 - 1)`.
    pub fn reconstruct_secret(
        policy: &ThresholdCustodyPolicy,
        shares: &[&ThresholdShareSecret],
    ) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
        let m = policy.threshold_m as usize;
        if shares.len() < m {
            return Err(CryptoError::Unauthorized);
        }
        let subset = &shares[..m];
        let mut seen = 0u32;
        let expected_gid = subset[0].group_id;
        for s in subset {
            if s.signer_id == 0 || s.signer_id > policy.total_n || s.group_id != expected_gid || s.epoch != policy.epoch {
                return Err(CryptoError::Unauthorized);
            }
            let bit = 1u32 << (s.signer_id - 1);
            if (seen & bit) != 0 {
                return Err(CryptoError::Replay);
            }
            seen |= bit;
        }

        let mut out = Zeroizing::new([0u8; 32]);
        for limb in 0..8 {
            let mut acc = 0u64;
            for (i, si) in subset.iter().enumerate() {
                let xi = si.signer_id as u64;
                let mut num = 1u64;
                let mut den = 1u64;
                for (j, sj) in subset.iter().enumerate() {
                    if i == j {
                        continue;
                    }
                    let xj = sj.signer_id as u64;
                    num = fp_mul(num, fp_sub(0, xj));
                    den = fp_mul(den, fp_sub(xi, xj));
                }
                let lagrange = fp_mul(num, fp_inv(den)?);
                acc = fp_add(acc, fp_mul(si.shamir_limbs[limb], lagrange));
            }
            let limb_u32: u32 = acc.try_into().map_err(|_| CryptoError::CryptoFailure)?;
            out[limb * 4..limb * 4 + 4].copy_from_slice(&limb_u32.to_le_bytes());
        }
        Ok(out)
    }
}
