// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Signed fiduciary override credentials, `k >= 25` cohort commitments, retired-lot registry,
//! taxonomy validation, and `qualia-snow` `>= 14/20` retirement/PoUW finality verification.

use ml_dsa::{EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature};
use qualia_snow::{
    count_capped_quorum_weight, quorum_ticket_signing_digest, verify_attested_quorum_ticket,
    AttestedQuorumTicket, QuorumTicket, SNOW_ALPHA, SNOW_K, TICKET_FLAG_POUW_ATTESTED,
    TICKET_MLDSA_CTX,
};
use qualia_vault::{
    ct_eq_32, decode_mldsa65_vk, encode_mldsa65_vk, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

use crate::{
    EsgError, ASSA_5000_ALIGNMENT, ISSA_5000_ALIGNMENT, MIN_COHORT_K_ANONYMITY,
    SDG_03_OPEN_MEDICINE_SCREENING, SDG_07_CLEAN_ENERGY, SDG_13_CLIMATE_ACTION,
    SDG_15_LIFE_ON_LAND,
};

/// Bitmask of all defined UN SDG and `ASSA 5000` / `ISSA 5000` taxonomy flags.
pub const ALL_DEFINED_TAXONOMY_MASK: u64 = (SDG_07_CLEAN_ENERGY
    | SDG_13_CLIMATE_ACTION
    | SDG_03_OPEN_MEDICINE_SCREENING
    | SDG_15_LIFE_ON_LAND
    | ASSA_5000_ALIGNMENT
    | ISSA_5000_ALIGNMENT) as u64;

/// FIPS 204 context string for signed `UnmatchedGridMix` humanitarian/research overrides.
pub const CTX_FIDUCIARY_OVERRIDE: &[u8] = b"qualia:esg:fiduciary-override:v1";
/// FIPS 204 context string for buyer retirement authorization signatures.
pub const CTX_ESG_RETIREMENT_BUYER: &[u8] = b"qualia:esg:retirement-buyer:v1";

/// Validates that `mask` is non-zero and sets zero undefined taxonomy bits.
#[inline]
pub const fn validate_taxonomy_mask(mask: u64) -> Result<(), EsgError> {
    if mask == 0 {
        return Err(EsgError::EmptyTaxonomyMask);
    }
    if (mask & !ALL_DEFINED_TAXONOMY_MASK) != 0 {
        return Err(EsgError::UndefinedTaxonomyBits);
    }
    Ok(())
}

/// Computes a `k >= 25` cohort membership commitment over strictly sorted, non-zero, distinct digests.
pub fn compute_cohort_commitment(member_digests: &[[u8; 32]]) -> Result<[u8; 32], EsgError> {
    let count = u32::try_from(member_digests.len()).map_err(|_| EsgError::BufferOverflow)?;
    if count < MIN_COHORT_K_ANONYMITY {
        return Err(EsgError::CohortTooSmall { count, min: MIN_COHORT_K_ANONYMITY });
    }
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-esg/cohort-commitment/v1\0");
    h.update(&count.to_le_bytes());
    for (i, d) in member_digests.iter().enumerate() {
        if ct_eq_32(d, &[0u8; 32]) {
            return Err(EsgError::EmptyRequiredField);
        }
        if i > 0 && *d <= member_digests[i - 1] {
            return Err(EsgError::InvalidCohortCommitment);
        }
        h.update(d);
    }
    Ok(*h.finalize().as_bytes())
}

/// Signed fiduciary `ML-DSA-65` credential authorizing an `UnmatchedGridMix` humanitarian/research lot.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FiduciaryOverrideCredential {
    pub issuer_pk: [u8; ML_DSA_65_PK_LEN],
    pub signature: [u8; ML_DSA_65_SIG_LEN],
    pub worker_mutual_credit_id: [u8; 32],
    pub cohort_membership_commitment: [u8; 32],
    pub reporting_period_code: u32,
    pub reserved_pad: u32,
    pub issued_epoch: u64,
    pub expiry_epoch: u64,
}

impl FiduciaryOverrideCredential {
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-esg/fiduciary-override-digest/v1\0");
        h.update(&self.issuer_pk);
        h.update(&self.worker_mutual_credit_id);
        h.update(&self.cohort_membership_commitment);
        h.update(&self.reporting_period_code.to_le_bytes());
        h.update(&self.issued_epoch.to_le_bytes());
        h.update(&self.expiry_epoch.to_le_bytes());
        *h.finalize().as_bytes()
    }

    pub fn sign(
        worker_mutual_credit_id: [u8; 32],
        cohort_membership_commitment: [u8; 32],
        reporting_period_code: u32,
        issued_epoch: u64,
        expiry_epoch: u64,
        fiduciary_sk: &ExpandedSigningKey<MlDsa65>,
    ) -> Result<Self, EsgError> {
        if issued_epoch > expiry_epoch || reporting_period_code == 0 {
            return Err(EsgError::InvalidOverrideCredential);
        }
        let mut cred = Self {
            issuer_pk: encode_mldsa65_vk(&fiduciary_sk.verifying_key()),
            signature: [0u8; ML_DSA_65_SIG_LEN],
            worker_mutual_credit_id,
            cohort_membership_commitment,
            reporting_period_code,
            reserved_pad: 0,
            issued_epoch,
            expiry_epoch,
        };
        let sig = fiduciary_sk
            .sign_deterministic(&cred.signing_digest(), CTX_FIDUCIARY_OVERRIDE)
            .map_err(|_| EsgError::InvalidMlDsaKeyOrSignature)?;
        cred.signature.copy_from_slice(sig.encode().as_slice());
        Ok(cred)
    }

    pub fn verify_pinned(
        &self,
        expected_worker: &[u8; 32],
        expected_cohort_commitment: &[u8; 32],
        expected_period: u32,
        now_epoch: u64,
        trusted_fiduciary_pks: &[[u8; 32]],
    ) -> Result<(), EsgError> {
        if self.reserved_pad != 0 {
            return Err(EsgError::NonZeroPadding);
        }
        if self.issued_epoch > self.expiry_epoch
            || now_epoch < self.issued_epoch
            || now_epoch > self.expiry_epoch
        {
            return Err(EsgError::InvalidOverrideCredential);
        }
        if !ct_eq_32(&self.worker_mutual_credit_id, expected_worker)
            || !ct_eq_32(&self.cohort_membership_commitment, expected_cohort_commitment)
            || self.reporting_period_code != expected_period
        {
            return Err(EsgError::DigestMismatch);
        }
        let pk_digest = *blake3::hash(&self.issuer_pk).as_bytes();
        if !trusted_fiduciary_pks.iter().any(|p| ct_eq_32(p, &pk_digest)) {
            return Err(EsgError::UntrustedSigner);
        }
        verify_mldsa_ctx(&self.issuer_pk, &self.signature, &self.signing_digest(), CTX_FIDUCIARY_OVERRIDE)
    }
}

/// Zero-heap caller-slice-backed unique retired-lot registry preventing double-retirement.
#[derive(Debug)]
pub struct RetiredLotRegistry<'a> {
    slots: &'a mut [[u8; 32]],
    count: usize,
}

impl<'a> RetiredLotRegistry<'a> {
    pub fn new(slots: &'a mut [[u8; 32]]) -> Self {
        Self { slots, count: 0 }
    }

    #[inline] pub fn len(&self) -> usize { self.count }
    #[inline] pub fn is_empty(&self) -> bool { self.count == 0 }

    pub fn contains(&self, lot_id: &[u8; 32]) -> bool {
        self.slots[..self.count].iter().any(|seen| ct_eq_32(seen, lot_id))
    }

    pub fn insert(&mut self, lot_id: [u8; 32]) -> Result<(), EsgError> {
        if self.contains(&lot_id) {
            return Err(EsgError::AlreadyRetired);
        }
        if self.count >= self.slots.len() {
            return Err(EsgError::RegistryCapacityFull);
        }
        self.slots[self.count] = lot_id;
        self.count += 1;
        Ok(())
    }
}

/// Buyer `ML-DSA-65` authorization paired with `qualia-snow` `>= 14/20` finality attestations.
#[derive(Copy, Clone, Debug)]
pub struct RetirementFinalityProof<'a> {
    pub buyer_vk_bytes: [u8; ML_DSA_65_PK_LEN],
    pub buyer_signature: [u8; ML_DSA_65_SIG_LEN],
    pub finality_epoch: u64,
    pub quorum_tickets: &'a [(AttestedQuorumTicket, [u8; ML_DSA_65_PK_LEN])],
    pub trusted_quorum_pks: &'a [[u8; 32]],
}

pub(crate) fn verify_mldsa_ctx(
    pk_bytes: &[u8; ML_DSA_65_PK_LEN],
    sig_bytes: &[u8; ML_DSA_65_SIG_LEN],
    digest: &[u8; 32],
    ctx: &[u8],
) -> Result<(), EsgError> {
    let vk = decode_mldsa65_vk(pk_bytes).map_err(|_| EsgError::InvalidMlDsaKeyOrSignature)?;
    let enc = EncodedSignature::<MlDsa65>::try_from(sig_bytes.as_slice())
        .map_err(|_| EsgError::InvalidMlDsaKeyOrSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(EsgError::InvalidMlDsaKeyOrSignature)?;
    if !vk.verify_with_context(digest, ctx, &sig) {
        return Err(EsgError::InvalidMlDsaKeyOrSignature);
    }
    Ok(())
}

/// Convenience helper signing an `AttestedQuorumTicket` bound to `proof_digest`.
pub fn sign_esg_quorum_ticket(
    proof_digest: [u8; 32],
    ticket_id: [u8; 32],
    pouw_epoch: u64,
    expiry_epoch: u64,
    coarse_bioregion_cb_usri: u32,
    steward_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<(AttestedQuorumTicket, [u8; ML_DSA_65_PK_LEN]), EsgError> {
    let pk_bytes = encode_mldsa65_vk(&steward_sk.verifying_key());
    let entity_class_commitment = *blake3::hash(&pk_bytes).as_bytes();
    let ticket = QuorumTicket {
        ticket_id,
        entity_class_commitment,
        pouw_epoch,
        expiry_epoch,
        coarse_bioregion_cb_usri,
        ticket_flags: TICKET_FLAG_POUW_ATTESTED,
    };
    let digest = quorum_ticket_signing_digest(&ticket, &proof_digest);
    let sig = steward_sk
        .sign_deterministic(&digest, TICKET_MLDSA_CTX)
        .map_err(|_| EsgError::InvalidMlDsaKeyOrSignature)?;
    let mut ml_dsa_65_sig = [0u8; ML_DSA_65_SIG_LEN];
    ml_dsa_65_sig.copy_from_slice(sig.encode().as_slice());
    Ok((
        AttestedQuorumTicket {
            ticket,
            proof_digest,
            ml_dsa_65_sig,
            _trailing_padding: [0u8; 3],
        },
        pk_bytes,
    ))
}

/// Verifies `>= 14/20` distinct pinned `ML-DSA-65` `qualia-snow` tickets bound to `expected_proof_digest`.
pub fn verify_pouw_quorum_finality(
    tickets_in: &[(AttestedQuorumTicket, [u8; ML_DSA_65_PK_LEN])],
    expected_proof_digest: &[u8; 32],
    finality_epoch: u64,
    min_epoch: u64,
    max_epoch: u64,
    trusted_quorum_pks: &[[u8; 32]],
) -> Result<(), EsgError> {
    if ct_eq_32(expected_proof_digest, &[0u8; 32])
        || finality_epoch < min_epoch
        || finality_epoch > max_epoch
        || trusted_quorum_pks.is_empty()
        || tickets_in.len() < SNOW_ALPHA
        || tickets_in.len() > SNOW_K
    {
        return Err(EsgError::InvalidFinalityProof);
    }
    let empty = QuorumTicket {
        ticket_id: [0u8; 32],
        entity_class_commitment: [0u8; 32],
        pouw_epoch: 0,
        expiry_epoch: 0,
        coarse_bioregion_cb_usri: 0,
        ticket_flags: 0,
    };
    let mut tickets = [empty; SNOW_K];
    let mut seen = [[0u8; 32]; SNOW_K];
    let mut n = 0usize;
    for (att, vk_bytes) in tickets_in {
        if !ct_eq_32(&att.proof_digest, expected_proof_digest) {
            return Err(EsgError::InvalidFinalityProof);
        }
        let pk_digest = *blake3::hash(vk_bytes).as_bytes();
        if !trusted_quorum_pks.iter().any(|p| ct_eq_32(p, &pk_digest))
            || !ct_eq_32(&att.ticket.entity_class_commitment, &pk_digest)
            || seen[..n].iter().any(|p| ct_eq_32(p, &pk_digest))
        {
            return Err(EsgError::InvalidFinalityProof);
        }
        verify_attested_quorum_ticket(att, vk_bytes, finality_epoch)
            .map_err(|_| EsgError::InvalidFinalityProof)?;
        seen[n] = pk_digest;
        tickets[n] = att.ticket;
        n += 1;
    }
    if count_capped_quorum_weight(&mut tickets[..n], finality_epoch) < SNOW_ALPHA {
        return Err(EsgError::InvalidFinalityProof);
    }
    Ok(())
}
