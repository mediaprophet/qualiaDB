//! Post-Quantum Merkle-Salted Selective Disclosure for ACL s 100(4) Receipts (`crypto::pq_sd`).
//!
//! Issues ACL s 100(4) receipt commitments (`SdCborLdCredential`) and selectively discloses
//! `(supply_date, supplier_abn, batch_id)` for gift warranty claims while cryptographically
//! blinding `price_paid_cents` and `currency` (never appearing in presentations or wire bytes).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use std::collections::BTreeMap;

use super::{is_all_zero_32, validate_did_qi_str, AnchorBindingError};
use crate::crypto::pq_sd::{
    PqSdAlg, PqSdPublicKey, SdCborLdCredential, SdCborLdIssuer, SdCborLdPresentation,
};

pub const CLAIM_RECEIPT_ID: &str = "receipt_id";
pub const CLAIM_SUPPLIER_NAME: &str = "supplier_name";
pub const CLAIM_SUPPLIER_ABN: &str = "supplier_abn";
pub const CLAIM_SUPPLY_DATE: &str = "supply_date";
pub const CLAIM_BATCH_ID: &str = "batch_id";
pub const CLAIM_ITEM_DESCRIPTION: &str = "item_description";
pub const CLAIM_PRICE_PAID_CENTS: &str = "price_paid_cents";
pub const CLAIM_CURRENCY: &str = "currency";
pub const CLAIM_SALE_COMMITMENT_C_I_HEX: &str = "sale_commitment_c_i_hex";
pub const CLAIM_UNTP_PASSPORT_URI: &str = "untp_passport_uri";

/// Statutory Australian Consumer Law s 100(4) Proof-of-Transaction claims.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AclSection100Claims {
    pub receipt_id: String,
    pub supplier_name: String,
    pub supplier_abn: String,
    pub supply_date: String,
    pub batch_id: String,
    pub item_description: String,
    pub price_paid_cents: u64,
    pub currency: String,
    pub sale_commitment_c_i: [u8; 32],
    pub untp_passport_uri: String,
}

impl AclSection100Claims {
    /// Fail-closed validation of statutory ACL s 100(4) fields.
    pub fn validate(&self) -> Result<(), AnchorBindingError> {
        if self.receipt_id.trim().is_empty()
            || self.supplier_name.trim().is_empty()
            || self.batch_id.trim().is_empty()
            || self.item_description.trim().is_empty()
            || self.untp_passport_uri.trim().is_empty()
        {
            return Err(AnchorBindingError::InvalidInput(
                "ACL s 100(4) claims must be non-empty",
            ));
        }
        validate_abn_or_acn(&self.supplier_abn)?;
        validate_iso_date(&self.supply_date)?;
        if self.currency.len() != 3 || !self.currency.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Err(AnchorBindingError::InvalidInput(
                "currency must be a 3-letter ISO 4217 code",
            ));
        }
        if is_all_zero_32(&self.sale_commitment_c_i) {
            return Err(AnchorBindingError::InvalidInput(
                "sale_commitment_c_i cannot be all-zero",
            ));
        }
        Ok(())
    }

    fn to_claim_map(&self) -> BTreeMap<String, String> {
        let mut claims = BTreeMap::new();
        claims.insert(CLAIM_RECEIPT_ID.to_string(), self.receipt_id.clone());
        claims.insert(CLAIM_SUPPLIER_NAME.to_string(), self.supplier_name.clone());
        claims.insert(CLAIM_SUPPLIER_ABN.to_string(), self.supplier_abn.clone());
        claims.insert(CLAIM_SUPPLY_DATE.to_string(), self.supply_date.clone());
        claims.insert(CLAIM_BATCH_ID.to_string(), self.batch_id.clone());
        claims.insert(
            CLAIM_ITEM_DESCRIPTION.to_string(),
            self.item_description.clone(),
        );
        claims.insert(
            CLAIM_PRICE_PAID_CENTS.to_string(),
            self.price_paid_cents.to_string(),
        );
        claims.insert(CLAIM_CURRENCY.to_string(), self.currency.clone());
        claims.insert(
            CLAIM_SALE_COMMITMENT_C_I_HEX.to_string(),
            hex::encode(self.sale_commitment_c_i),
        );
        claims.insert(
            CLAIM_UNTP_PASSPORT_URI.to_string(),
            self.untp_passport_uri.clone(),
        );
        claims
    }
}

/// Holder-held PQ selective-disclosure ACL s 100(4) receipt commitment.
#[derive(Clone)]
pub struct AclReceiptCommitment {
    pub receipt_id: String,
    pub issuer_did: String,
    pub credential: SdCborLdCredential,
}

/// Selective-disclosure gift warranty presentation proving `(supply_date, supplier_abn, batch_id)`
/// while cryptographically blinding `price_paid_cents` and `currency`.
#[derive(Clone, Debug)]
pub struct GiftWarrantyPresentation {
    pub inner: SdCborLdPresentation,
    pub cbor_ld_bytes: Vec<u8>,
}

impl GiftWarrantyPresentation {
    #[inline]
    pub fn disclosed_claims(&self) -> &BTreeMap<String, String> {
        self.inner.disclosed_claims()
    }

    #[inline]
    pub fn cbor_ld_bytes(&self) -> &[u8] {
        &self.cbor_ld_bytes
    }
}

/// Wraps `crypto::pq_sd` (`SD-CBOR-LD`) to issue ACL s 100(4) receipt commitments
/// and verify price-blinded gift warranty claims.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PqSdAclWarrantyDiscloser {
    alg: PqSdAlg,
}

impl Default for PqSdAclWarrantyDiscloser {
    fn default() -> Self {
        Self::new(PqSdAlg::MlDsa87)
    }
}

impl PqSdAclWarrantyDiscloser {
    pub const fn new(alg: PqSdAlg) -> Self {
        Self { alg }
    }

    #[inline]
    pub const fn alg(&self) -> PqSdAlg {
        self.alg
    }

    /// Deterministically creates a `PqSd` issuer from a non-zero 32-byte seed.
    pub fn issuer_from_seed(&self, seed: &[u8; 32]) -> Result<SdCborLdIssuer, AnchorBindingError> {
        if is_all_zero_32(seed) {
            return Err(AnchorBindingError::InvalidSeed);
        }
        Ok(SdCborLdIssuer::from_seed(self.alg, seed)?)
    }

    /// Issues a Merkle-salted, PQ-signed ACL s 100(4) receipt commitment.
    pub fn issue_acl_receipt_commitment(
        &self,
        issuer: &SdCborLdIssuer,
        issuer_did: &str,
        claims: &AclSection100Claims,
    ) -> Result<AclReceiptCommitment, AnchorBindingError> {
        validate_did_qi_str(issuer_did)?;
        claims.validate()?;
        let map = claims.to_claim_map();
        let credential = issuer.issue(issuer_did, &claims.receipt_id, &map)?;
        Ok(AclReceiptCommitment {
            receipt_id: claims.receipt_id.clone(),
            issuer_did: issuer_did.to_string(),
            credential,
        })
    }

    /// Selectively discloses strictly `(supply_date, supplier_abn, batch_id)` for a gift
    /// warranty claim, cryptographically blinding `price_paid_cents` and `currency`.
    pub fn disclose_gift_warranty(
        &self,
        commitment: &AclReceiptCommitment,
        verifier_nonce: &[u8],
    ) -> Result<GiftWarrantyPresentation, AnchorBindingError> {
        if verifier_nonce.is_empty() {
            return Err(AnchorBindingError::InvalidInput(
                "verifier_nonce cannot be empty",
            ));
        }
        let inner = commitment.credential.disclose(
            &[CLAIM_SUPPLY_DATE, CLAIM_SUPPLIER_ABN, CLAIM_BATCH_ID],
            verifier_nonce,
        )?;
        let cbor_ld_bytes = inner.to_cbor_ld_bytes()?;
        Ok(GiftWarrantyPresentation {
            inner,
            cbor_ld_bytes,
        })
    }

    /// Verifies a gift warranty selective-disclosure presentation fail-closed and confirms
    /// `(supply_date, supplier_abn, batch_id)` are disclosed while `price_paid_cents` is absent.
    pub fn verify_gift_warranty(
        &self,
        presentation: &GiftWarrantyPresentation,
        issuer_pk: &PqSdPublicKey,
        verifier_nonce: &[u8],
    ) -> Result<(), AnchorBindingError> {
        if verifier_nonce.is_empty() {
            return Err(AnchorBindingError::InvalidInput(
                "verifier_nonce cannot be empty",
            ));
        }
        presentation.inner.verify(issuer_pk, verifier_nonce)?;
        let claims = presentation.disclosed_claims();
        if claims.contains_key(CLAIM_PRICE_PAID_CENTS) || claims.contains_key(CLAIM_CURRENCY) {
            return Err(AnchorBindingError::Unauthorized(
                "price_paid_cents or currency leaked into gift warranty presentation",
            ));
        }
        let supply_date = claims
            .get(CLAIM_SUPPLY_DATE)
            .ok_or(AnchorBindingError::MissingClaim(CLAIM_SUPPLY_DATE))?;
        let supplier_abn = claims
            .get(CLAIM_SUPPLIER_ABN)
            .ok_or(AnchorBindingError::MissingClaim(CLAIM_SUPPLIER_ABN))?;
        let batch_id = claims
            .get(CLAIM_BATCH_ID)
            .ok_or(AnchorBindingError::MissingClaim(CLAIM_BATCH_ID))?;
        validate_iso_date(supply_date)?;
        validate_abn_or_acn(supplier_abn)?;
        if batch_id.trim().is_empty() {
            return Err(AnchorBindingError::MissingClaim(CLAIM_BATCH_ID));
        }
        Ok(())
    }
}

fn validate_abn_or_acn(raw: &str) -> Result<(), AnchorBindingError> {
    let digits: Vec<u8> = raw
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if (digits.len() != 11 && digits.len() != 9) || !digits.iter().all(|b| b.is_ascii_digit()) {
        return Err(AnchorBindingError::InvalidInput(
            "supplier_abn must be 11-digit ABN or 9-digit ACN",
        ));
    }
    Ok(())
}

fn validate_iso_date(date: &str) -> Result<(), AnchorBindingError> {
    let b = date.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b[..4].iter().all(|c| c.is_ascii_digit())
        || !b[5..7].iter().all(|c| c.is_ascii_digit())
        || !b[8..10].iter().all(|c| c.is_ascii_digit())
    {
        return Err(AnchorBindingError::InvalidInput(
            "supply_date must be YYYY-MM-DD",
        ));
    }
    Ok(())
}
