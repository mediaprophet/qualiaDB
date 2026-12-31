//! Types for M-of-N Post-Quantum Threshold Key Custody (`threshold_pq`).
//!
//! Combines Shamir/Feldman verifiable secret sharing over GF(p) (`p = 2^61 - 1`
//! Mersenne prime per 32-bit chunk for exact, zero-dependency, constant-time
//! Lagrange interpolation) with verifiable per-share QECP-87 (`ML-DSA-87 + Ed25519`)
//! partial signing and 48-byte zero-heap `NQuin` ratification tokens.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use subtle::{Choice, ConstantTimeEq};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::network::errors::CryptoError;
use crate::network::qecp::{
    sign_qecp87, verify_qecp87, QecpProof87, QecpPublicKey87, QecpSecretKey87,
};
use qualia_core_types::NQuin;

/// Maximum number of guardians/participants in a threshold custody group.
pub const MAX_THRESHOLD_N: u8 = 32;

/// M-of-N threshold custody policy bound to a monotonic epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ThresholdCustodyPolicy {
    pub threshold_m: u8,
    pub total_n: u8,
    pub epoch: u64,
}

impl ThresholdCustodyPolicy {
    /// Constructs a validated M-of-N policy (`1 <= m <= n <= 32`). Fails closed otherwise.
    pub fn new(threshold_m: u8, total_n: u8, epoch: u64) -> Result<Self, CryptoError> {
        if threshold_m == 0 || total_n == 0 || threshold_m > total_n || total_n > MAX_THRESHOLD_N {
            return Err(CryptoError::Range);
        }
        Ok(Self {
            threshold_m,
            total_n,
            epoch,
        })
    }
}

/// Public Feldman/Merkle share commitment authenticating share `signer_id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThresholdShareCommitment {
    pub signer_id: u8,
    pub group_id: [u8; 32],
    pub epoch: u64,
    pub share_pk: QecpPublicKey87,
    pub shamir_commitment: [u8; 32],
}

/// Group public key for an M-of-N PQ threshold custody group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThresholdGroupPublicKey {
    pub policy: ThresholdCustodyPolicy,
    pub group_id: [u8; 32],
    pub polynomial_commitments: Vec<[u8; 32]>,
    pub share_commitments: Vec<ThresholdShareCommitment>,
}

impl ThresholdGroupPublicKey {
    /// Verifies that `commitment` belongs to this threshold group (Feldman/Merkle binding).
    pub fn verify_share_commitment(&self, commitment: &ThresholdShareCommitment) -> bool {
        if commitment.group_id != self.group_id || commitment.epoch != self.policy.epoch {
            return false;
        }
        let idx = match commitment.signer_id.checked_sub(1) {
            Some(i) => i as usize,
            None => return false,
        };
        match self.share_commitments.get(idx) {
            Some(expected) => expected == commitment,
            None => false,
        }
    }

    /// Verifies a single participant's QECP-87 (`ML-DSA-87 + Ed25519`) partial signature.
    pub fn verify_partial_sig(
        &self,
        proposal: &[u8],
        context: &[u8],
        partial: &ThresholdPartialSig,
    ) -> Result<(), CryptoError> {
        if partial.group_id != self.group_id || partial.epoch != self.policy.epoch {
            return Err(CryptoError::Unauthorized);
        }
        let idx = partial
            .signer_id
            .checked_sub(1)
            .ok_or(CryptoError::Malformed)? as usize;
        let comm = self
            .share_commitments
            .get(idx)
            .ok_or(CryptoError::Unauthorized)?;
        let msg = partial_signing_digest(&self.group_id, self.policy.epoch, partial.signer_id, context, proposal);
        verify_qecp87(&comm.share_pk, &msg, b"qualia:threshold-pq:v1", &partial.proof)
    }

    /// Verifies an M-of-N quorum of partial signatures:
    /// - Policy must match group policy and epoch.
    /// - At least `policy.threshold_m` distinct valid signers must be present.
    /// - Duplicate `signer_id`s are rejected fail-closed.
    pub fn verify_quorum(
        &self,
        policy: &ThresholdCustodyPolicy,
        proposal: &[u8],
        context: &[u8],
        partials: &[ThresholdPartialSig],
    ) -> Result<(), CryptoError> {
        if policy != &self.policy {
            return Err(CryptoError::Unauthorized);
        }
        if partials.len() < policy.threshold_m as usize {
            return Err(CryptoError::Unauthorized);
        }
        let mut seen_mask: u32 = 0;
        let mut valid_count: u8 = 0;
        for p in partials {
            if p.signer_id == 0 || p.signer_id > policy.total_n {
                return Err(CryptoError::Malformed);
            }
            let bit = 1u32 << (p.signer_id - 1);
            if (seen_mask & bit) != 0 {
                return Err(CryptoError::Replay);
            }
            self.verify_partial_sig(proposal, context, p)?;
            seen_mask |= bit;
            valid_count = valid_count.saturating_add(1);
        }
        if valid_count < policy.threshold_m {
            return Err(CryptoError::Unauthorized);
        }
        Ok(())
    }
}

/// Participant secret share holding Shamir GF(p) limbs + per-share `QecpSecretKey87`.
/// Automatically zeroized on drop with redacted `Debug`.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct ThresholdShareSecret {
    #[zeroize(skip)]
    pub(crate) signer_id: u8,
    #[zeroize(skip)]
    pub(crate) group_id: [u8; 32],
    #[zeroize(skip)]
    pub(crate) epoch: u64,
    pub(crate) shamir_limbs: [u64; 8],
    pub(crate) shamir_commitment: [u8; 32],
    pub(crate) qecp_sk: QecpSecretKey87,
    #[zeroize(skip)]
    pub(crate) qecp_pk: QecpPublicKey87,
}

impl fmt::Debug for ThresholdShareSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThresholdShareSecret")
            .field("signer_id", &self.signer_id)
            .field("epoch", &self.epoch)
            .field("secret", &"[REDACTED]")
            .finish()
    }
}

impl ConstantTimeEq for ThresholdShareSecret {
    fn ct_eq(&self, other: &Self) -> Choice {
        let mut eq = Choice::from(u8::from(
            self.signer_id == other.signer_id && self.epoch == other.epoch,
        ));
        for i in 0..8 {
            eq &= self.shamir_limbs[i].to_le_bytes().ct_eq(&other.shamir_limbs[i].to_le_bytes());
        }
        eq &= self.qecp_sk.ed25519_seed.ct_eq(&other.qecp_sk.ed25519_seed);
        eq
    }
}

impl ThresholdShareSecret {
    #[inline]
    pub fn signer_id(&self) -> u8 {
        self.signer_id
    }

    #[inline]
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Returns the public verifiable commitment for this share.
    pub fn commitment(&self) -> ThresholdShareCommitment {
        ThresholdShareCommitment {
            signer_id: self.signer_id,
            group_id: self.group_id,
            epoch: self.epoch,
            share_pk: self.qecp_pk,
            shamir_commitment: self.shamir_commitment,
        }
    }

    /// Produces a QECP-87 (`ML-DSA-87 + Ed25519`) partial ratification signature over `proposal` & `context`.
    pub fn sign_partial(
        &self,
        proposal: &[u8],
        context: &[u8],
    ) -> Result<ThresholdPartialSig, CryptoError> {
        let msg = partial_signing_digest(&self.group_id, self.epoch, self.signer_id, context, proposal);
        let mut proof = QecpProof87::zeroed();
        sign_qecp87(&self.qecp_sk, &msg, b"qualia:threshold-pq:v1", &mut proof)?;
        Ok(ThresholdPartialSig {
            signer_id: self.signer_id,
            group_id: self.group_id,
            epoch: self.epoch,
            proof,
        })
    }
}

/// Alias for [`ThresholdShareSecret`] (used by hardening/zeroize audits).
pub type ThresholdShare = ThresholdShareSecret;

/// Verifiable partial ratification signature produced by one threshold custodian.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThresholdPartialSig {
    pub signer_id: u8,
    pub group_id: [u8; 32],
    pub epoch: u64,
    pub proof: QecpProof87,
}

impl ThresholdPartialSig {
    /// Packs this ratification vote into a parity-valid 48-byte `NQuin` consensus token
    /// for `qualia_core_db::foundation::crdt::SuspendedTransactionQueue`.
    pub fn to_consensus_quin(&self, agreement_id: u64) -> NQuin {
        let mut h = blake3::Hasher::new_derive_key("qualia:threshold-pq:consensus-quin:v1");
        h.update(&self.group_id);
        h.update(&self.epoch.to_be_bytes());
        h.update(&[self.signer_id]);
        h.update(&agreement_id.to_be_bytes());
        h.update(&self.proof.ed25519_sig);
        let digest = *h.finalize().as_bytes();
        let subject = u64::from_le_bytes(digest[0..8].try_into().unwrap()) & 0x7FFF_FFFF_FFFF_FFFF;
        let predicate = 0x50_0000_0000_0000 | (self.signer_id as u64);
        let object = (u64::from_le_bytes(digest[8..16].try_into().unwrap()) & 0x7FFF_FFFF_FFFF_FFFF)
            | (1u64 << 63);
        let context = agreement_id;
        let metadata = (self.epoch & 0xFFFF_FFFF) | ((self.signer_id as u64) << 32);
        let parity = NQuin::calculate_parity(subject, predicate, object, context, metadata);
        NQuin {
            subject,
            predicate,
            object,
            context,
            metadata,
            parity,
        }
    }

    /// Deliberately flips a bit in the ML-DSA-87 signature half for adversarial tamper testing.
    pub fn corrupt_for_test(&mut self) {
        self.proof.mldsa87_sig[0] ^= 0x01;
    }
}

pub(crate) fn partial_signing_digest(
    group_id: &[u8; 32],
    epoch: u64,
    signer_id: u8,
    context: &[u8],
    proposal: &[u8],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new_derive_key("qualia:threshold-pq:partial-msg:v1");
    h.update(group_id);
    h.update(&epoch.to_be_bytes());
    h.update(&[signer_id]);
    h.update(&(context.len() as u32).to_be_bytes());
    h.update(context);
    h.update(&(proposal.len() as u32).to_be_bytes());
    h.update(proposal);
    *h.finalize().as_bytes()
}
