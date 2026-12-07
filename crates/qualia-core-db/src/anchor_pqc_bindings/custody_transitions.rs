//! Stage 5 (`CustodyRelinquish`) & Stage 6 (`CustodyTransferCredential`) QECP Proofs.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use subtle::ConstantTimeEq;

use super::custody::{MutSeedZeroizeGuard, QecpAnchorCustodyEngine, GENESIS_KEYGEN_DOMAIN};
use super::{
    ct_eq_32, is_all_zero_32, push_len_bytes, push_len_str, validate_did_qi_str,
    AnchorBindingError,
};
use crate::crypto::network::qecp::{QecpProof87, QecpPublicKey87, QecpSecretKey87};

pub const QECP_DOMAIN_CUSTODY_RELINQUISH: &[u8] = b"qualia:anchor:custody-relinquish:v1";
pub const QECP_DOMAIN_RETAIL_RESEAL: &[u8] = b"qualia:anchor:retail-reseal:v1";
pub const QECP_DOMAIN_P2P_TRANSFER: &[u8] = b"qualia:anchor:p2p-transfer:v1";

/// Stage 5 buyer-co-signed return relinquishment (`Active -> RetailReSealEscrow`),
/// blocking buy-claim-return shelf hijacking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustodyRelinquish {
    pub relinquish_id: String,
    pub item_id: String,
    pub buyer_did: String,
    pub buyer_pk_1: QecpPublicKey87,
    pub retailer_did: String,
    pub retailer_pk: QecpPublicKey87,
    pub old_commitment_c_i: [u8; 32],
    pub replacement_commitment_c_i: [u8; 32],
    pub old_genesis_pk_0: QecpPublicKey87,
    pub replacement_genesis_pk_0: QecpPublicKey87,
    pub relinquished_at_unix: u64,
    pub buyer_proof: QecpProof87,
    pub retailer_countersig: QecpProof87,
}

/// Target custody destination for Stage 6 P2P transfer or op-shop bearer release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustodyTransferTarget {
    PeerRecipient {
        recipient_did: String,
        recipient_pk_2: QecpPublicKey87,
    },
    OpShopBearerClaimable {
        bearer_claim_commitment: [u8; 32],
    },
}

/// Stage 6 P2P resale/gift or `BearerClaimable` op-shop release credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustodyTransferCredential {
    pub transfer_id: String,
    pub item_id: String,
    pub from_did: String,
    pub from_pk: QecpPublicKey87,
    pub target: CustodyTransferTarget,
    pub prior_endpoints_wiped: bool,
    pub transferred_at_unix: u64,
    pub owner_proof: QecpProof87,
}

impl QecpAnchorCustodyEngine {
    /// Issues a Stage 5 buyer-signed + retailer-countersigned `CustodyRelinquish`
    /// (`Active -> RetailReSealEscrow`) with replacement `sk_0_seed'` (`pk_0' != pk_0`).
    #[allow(clippy::too_many_arguments)]
    pub fn issue_custody_relinquish(
        relinquish_id: &str,
        item_id: &str,
        buyer_did: &str,
        buyer_sk_1: &QecpSecretKey87,
        retailer_did: &str,
        retailer_sk: &QecpSecretKey87,
        old_commitment_c_i: [u8; 32],
        replacement_commitment_c_i: [u8; 32],
        old_genesis_pk_0: QecpPublicKey87,
        replacement_sk_0_seed: &mut [u8; 32],
        relinquished_at_unix: u64,
    ) -> Result<CustodyRelinquish, AnchorBindingError> {
        let replacement_guard = MutSeedZeroizeGuard(replacement_sk_0_seed);
        if relinquish_id.trim().is_empty() || item_id.trim().is_empty() {
            return Err(AnchorBindingError::InvalidInput(
                "relinquish_id and item_id cannot be empty",
            ));
        }
        validate_did_qi_str(buyer_did)?;
        validate_did_qi_str(retailer_did)?;
        if is_all_zero_32(&old_commitment_c_i) || is_all_zero_32(&replacement_commitment_c_i) {
            return Err(AnchorBindingError::InvalidInput(
                "commitments must be non-zero",
            ));
        }
        if ct_eq_32(&old_commitment_c_i, &replacement_commitment_c_i) {
            return Err(AnchorBindingError::InvalidInput(
                "replacement commitment must rotate from old commitment",
            ));
        }
        if is_all_zero_32(replacement_guard.0) {
            return Err(AnchorBindingError::InvalidSeed);
        }
        let (_rep_sk, replacement_genesis_pk_0) =
            QecpSecretKey87::derive_from_master_seed(replacement_guard.0, GENESIS_KEYGEN_DOMAIN);
        if replacement_genesis_pk_0 == old_genesis_pk_0 {
            return Err(AnchorBindingError::InvalidInput(
                "replacement genesis pk_0 must differ from old pk_0",
            ));
        }
        let buyer_pk_1 = buyer_sk_1.public_key()?;
        let retailer_pk = retailer_sk.public_key()?;
        let digest = custody_relinquish_digest(
            relinquish_id,
            item_id,
            buyer_did,
            &buyer_pk_1,
            retailer_did,
            &old_commitment_c_i,
            &replacement_commitment_c_i,
            &replacement_genesis_pk_0,
            relinquished_at_unix,
        );
        let buyer_proof =
            Self::sign_transition_digest(buyer_sk_1, QECP_DOMAIN_CUSTODY_RELINQUISH, &digest)?;
        let retailer_countersig =
            Self::sign_transition_digest(retailer_sk, QECP_DOMAIN_RETAIL_RESEAL, &digest)?;
        Ok(CustodyRelinquish {
            relinquish_id: relinquish_id.to_string(),
            item_id: item_id.to_string(),
            buyer_did: buyer_did.to_string(),
            buyer_pk_1,
            retailer_did: retailer_did.to_string(),
            retailer_pk,
            old_commitment_c_i,
            replacement_commitment_c_i,
            old_genesis_pk_0,
            replacement_genesis_pk_0,
            relinquished_at_unix,
            buyer_proof,
            retailer_countersig,
        })
    }

    /// Verifies both buyer QECP signature and retailer QECP countersignature on `CustodyRelinquish`.
    pub fn verify_custody_relinquish(
        relinquish: &CustodyRelinquish,
        expected_buyer_pk: Option<&QecpPublicKey87>,
        expected_retailer_pk: Option<&QecpPublicKey87>,
    ) -> Result<(), AnchorBindingError> {
        validate_did_qi_str(&relinquish.buyer_did)?;
        validate_did_qi_str(&relinquish.retailer_did)?;
        if ct_eq_32(
            &relinquish.old_commitment_c_i,
            &relinquish.replacement_commitment_c_i,
        ) || relinquish.replacement_genesis_pk_0 == relinquish.old_genesis_pk_0
        {
            return Err(AnchorBindingError::InvalidStageTransition);
        }
        if let Some(pin) = expected_buyer_pk {
            if &relinquish.buyer_pk_1 != pin {
                return Err(AnchorBindingError::SignerMismatch);
            }
        }
        if let Some(pin) = expected_retailer_pk {
            if &relinquish.retailer_pk != pin {
                return Err(AnchorBindingError::SignerMismatch);
            }
        }
        let digest = custody_relinquish_digest(
            &relinquish.relinquish_id,
            &relinquish.item_id,
            &relinquish.buyer_did,
            &relinquish.buyer_pk_1,
            &relinquish.retailer_did,
            &relinquish.old_commitment_c_i,
            &relinquish.replacement_commitment_c_i,
            &relinquish.replacement_genesis_pk_0,
            relinquish.relinquished_at_unix,
        );
        Self::verify_transition_digest(
            &relinquish.buyer_pk_1,
            QECP_DOMAIN_CUSTODY_RELINQUISH,
            &digest,
            &relinquish.buyer_proof,
        )?;
        Self::verify_transition_digest(
            &relinquish.retailer_pk,
            QECP_DOMAIN_RETAIL_RESEAL,
            &digest,
            &relinquish.retailer_countersig,
        )
    }

    /// Issues a Stage 6 `CustodyTransferCredential` (`Active -> Rebound` or `BearerClaimable`),
    /// enforcing `prior_endpoints_wiped == true`.
    pub fn issue_custody_transfer(
        transfer_id: &str,
        item_id: &str,
        from_did: &str,
        from_sk: &QecpSecretKey87,
        target: CustodyTransferTarget,
        prior_endpoints_wiped: bool,
        transferred_at_unix: u64,
    ) -> Result<CustodyTransferCredential, AnchorBindingError> {
        if !prior_endpoints_wiped {
            return Err(AnchorBindingError::InvalidStageTransition);
        }
        if transfer_id.trim().is_empty() || item_id.trim().is_empty() {
            return Err(AnchorBindingError::InvalidInput(
                "transfer_id and item_id cannot be empty",
            ));
        }
        validate_did_qi_str(from_did)?;
        validate_transfer_target(&target)?;
        let from_pk = from_sk.public_key()?;
        let digest = custody_transfer_digest(
            transfer_id,
            item_id,
            from_did,
            &from_pk,
            &target,
            prior_endpoints_wiped,
            transferred_at_unix,
        );
        let owner_proof =
            Self::sign_transition_digest(from_sk, QECP_DOMAIN_P2P_TRANSFER, &digest)?;
        Ok(CustodyTransferCredential {
            transfer_id: transfer_id.to_string(),
            item_id: item_id.to_string(),
            from_did: from_did.to_string(),
            from_pk,
            target,
            prior_endpoints_wiped,
            transferred_at_unix,
            owner_proof,
        })
    }

    /// Verifies a Stage 6 `CustodyTransferCredential` fail-closed.
    pub fn verify_custody_transfer(
        cred: &CustodyTransferCredential,
        expected_from_pk: Option<&QecpPublicKey87>,
    ) -> Result<(), AnchorBindingError> {
        if !cred.prior_endpoints_wiped {
            return Err(AnchorBindingError::InvalidStageTransition);
        }
        validate_did_qi_str(&cred.from_did)?;
        validate_transfer_target(&cred.target)?;
        if let Some(pin) = expected_from_pk {
            if &cred.from_pk != pin {
                return Err(AnchorBindingError::SignerMismatch);
            }
        }
        let digest = custody_transfer_digest(
            &cred.transfer_id,
            &cred.item_id,
            &cred.from_did,
            &cred.from_pk,
            &cred.target,
            cred.prior_endpoints_wiped,
            cred.transferred_at_unix,
        );
        Self::verify_transition_digest(
            &cred.from_pk,
            QECP_DOMAIN_P2P_TRANSFER,
            &digest,
            &cred.owner_proof,
        )
    }
}

fn validate_transfer_target(target: &CustodyTransferTarget) -> Result<(), AnchorBindingError> {
    match target {
        CustodyTransferTarget::PeerRecipient { recipient_did, .. } => {
            validate_did_qi_str(recipient_did)?;
            Ok(())
        }
        CustodyTransferTarget::OpShopBearerClaimable {
            bearer_claim_commitment,
        } => {
            if bool::from(bearer_claim_commitment.ct_eq(&[0u8; 32])) {
                return Err(AnchorBindingError::InvalidInput(
                    "bearer_claim_commitment cannot be all-zero",
                ));
            }
            Ok(())
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn custody_relinquish_digest(
    relinquish_id: &str,
    item_id: &str,
    buyer_did: &str,
    buyer_pk_1: &QecpPublicKey87,
    retailer_did: &str,
    old_c_i: &[u8; 32],
    replacement_c_i: &[u8; 32],
    replacement_pk_0: &QecpPublicKey87,
    relinquished_at_unix: u64,
) -> [u8; 32] {
    let mut buf = Vec::with_capacity(256);
    push_len_str(&mut buf, relinquish_id);
    push_len_str(&mut buf, item_id);
    push_len_str(&mut buf, buyer_did);
    buf.extend_from_slice(&buyer_pk_1.fingerprint32());
    push_len_str(&mut buf, retailer_did);
    buf.extend_from_slice(old_c_i);
    buf.extend_from_slice(replacement_c_i);
    buf.extend_from_slice(&replacement_pk_0.fingerprint32());
    buf.extend_from_slice(&relinquished_at_unix.to_le_bytes());
    let mut h = blake3::Hasher::new_derive_key("qualia:anchor:custody-relinquish-digest:v1");
    h.update(&buf);
    *h.finalize().as_bytes()
}

fn custody_transfer_digest(
    transfer_id: &str,
    item_id: &str,
    from_did: &str,
    from_pk: &QecpPublicKey87,
    target: &CustodyTransferTarget,
    prior_endpoints_wiped: bool,
    transferred_at_unix: u64,
) -> [u8; 32] {
    let mut buf = Vec::with_capacity(256);
    push_len_str(&mut buf, transfer_id);
    push_len_str(&mut buf, item_id);
    push_len_str(&mut buf, from_did);
    buf.extend_from_slice(&from_pk.fingerprint32());
    match target {
        CustodyTransferTarget::PeerRecipient {
            recipient_did,
            recipient_pk_2,
        } => {
            buf.push(1);
            push_len_str(&mut buf, recipient_did);
            push_len_bytes(&mut buf, &recipient_pk_2.fingerprint32());
        }
        CustodyTransferTarget::OpShopBearerClaimable {
            bearer_claim_commitment,
        } => {
            buf.push(2);
            buf.extend_from_slice(bearer_claim_commitment);
        }
    }
    buf.push(u8::from(prior_endpoints_wiped));
    buf.extend_from_slice(&transferred_at_unix.to_le_bytes());
    let mut h = blake3::Hasher::new_derive_key("qualia:anchor:custody-transfer-digest:v1");
    h.update(&buf);
    *h.finalize().as_bytes()
}
