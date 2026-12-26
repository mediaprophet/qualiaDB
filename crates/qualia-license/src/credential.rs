// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Pinned blinded `ML-DSA-65` humanitarian credentials with unlinkable per-presentation tokens.

use ml_dsa::{EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{
    ct_eq_32, decode_mldsa65_vk, derive_slot_slope, digest_to_m31_x, encode_mldsa65_vk,
    ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

use crate::{LicenseCallerClass, LicenseError};

/// FIPS 204 context string bound to blinded humanitarian exemption credentials.
pub const CREDENTIAL_MLDSA_CTX: &[u8] = b"qualia-license/blinded-humanitarian-cred/v1";

/// Blinded `ML-DSA-65` credential attesting a zero-cost exempt caller class without exposing identity.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BlindedHumanitarianCredential {
    pub caller_class: LicenseCallerClass,
    pub subject_commitment: [u8; 32],
    pub issued_epoch: u64,
    pub expiry_epoch: u64,
    pub blinding_salt: [u8; 32],
    pub issuer_pk: [u8; ML_DSA_65_PK_LEN],
    pub signature: [u8; ML_DSA_65_SIG_LEN],
}

impl BlindedHumanitarianCredential {
    #[inline]
    pub fn issuer_pk_digest(&self) -> [u8; 32] {
        *blake3::hash(&self.issuer_pk).as_bytes()
    }

    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-license/cred-digest/v1\0");
        for bytes in [
            &[self.caller_class as u8][..],
            &self.subject_commitment,
            &self.issued_epoch.to_le_bytes(),
            &self.expiry_epoch.to_le_bytes(),
            &self.blinding_salt,
            &self.issuer_pk,
        ] {
            h.update(bytes);
        }
        *h.finalize().as_bytes()
    }

    /// Signs a credential for a zero-cost exempt class after verifying `issued_epoch <= expiry_epoch`.
    pub fn sign(
        caller_class: LicenseCallerClass,
        subject_commitment: [u8; 32],
        issued_epoch: u64,
        expiry_epoch: u64,
        blinding_salt: [u8; 32],
        issuer_sk: &ExpandedSigningKey<MlDsa65>,
    ) -> Result<Self, LicenseError> {
        if !caller_class.is_zero_cost_exempt() {
            return Err(LicenseError::InvalidCallerClassForCredential);
        }
        if ct_eq_32(&subject_commitment, &[0u8; 32]) {
            return Err(LicenseError::ZeroSubjectCommitment);
        }
        if issued_epoch > expiry_epoch {
            return Err(LicenseError::InvalidEpochWindow);
        }
        let mut cred = Self {
            caller_class,
            subject_commitment,
            issued_epoch,
            expiry_epoch,
            blinding_salt,
            issuer_pk: encode_mldsa65_vk(&issuer_sk.verifying_key()),
            signature: [0u8; ML_DSA_65_SIG_LEN],
        };
        let digest = cred.signing_digest();
        let sig = issuer_sk
            .sign_deterministic(&digest, CREDENTIAL_MLDSA_CTX)
            .map_err(|_| LicenseError::InvalidCredentialSignature)?;
        cred.signature.copy_from_slice(sig.encode().as_slice());
        Ok(cred)
    }

    /// Derives an unlinkable per-presentation token scoped to `(epoch_slot, blinding_salt)`.
    ///
    /// Distinct `(epoch_slot, blinding_salt)` tuples yield pseudorandom tokens that never expose
    /// the static `signature` or `subject_commitment` across invocations.
    pub fn derive_presentation_token(
        &self,
        epoch_slot: u64,
        blinding_salt: &[u8; 32],
    ) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-license/blinded-presentation/v1\0");
        h.update(&self.subject_commitment);
        h.update(&self.blinding_salt);
        h.update(&self.issuer_pk_digest());
        h.update(&[self.caller_class as u8]);
        h.update(&epoch_slot.to_le_bytes());
        h.update(blinding_salt);
        *h.finalize().as_bytes()
    }

    /// Derives an unlinkable epoch-scoped RLN slot tag `(m31_x, nullifier_commitment)`.
    pub fn derive_rln_presentation_tag(
        &self,
        epoch_slot: u32,
        presentation_salt: &[u8; 32],
    ) -> (u32, [u8; 32]) {
        let token = self.derive_presentation_token(u64::from(epoch_slot), presentation_salt);
        let x = digest_to_m31_x(&token);
        let mut kh = blake3::Hasher::new();
        kh.update(b"qualia-license/blinded-rln-key/v1\0");
        kh.update(&self.subject_commitment);
        kh.update(&self.blinding_salt);
        let key_digest = *kh.finalize().as_bytes();
        let secret = digest_to_m31_x(&key_digest).max(1);
        let slope = derive_slot_slope(secret, epoch_slot);
        let mut nh = blake3::Hasher::new();
        nh.update(b"qualia-license/blinded-rln-tag/v1\0");
        nh.update(&epoch_slot.to_le_bytes());
        nh.update(&x.to_le_bytes());
        nh.update(&slope.to_le_bytes());
        nh.update(presentation_salt);
        (x, *nh.finalize().as_bytes())
    }

    pub fn verify(&self, now_epoch: u64) -> Result<(), LicenseError> {
        if !self.caller_class.is_zero_cost_exempt() {
            return Err(LicenseError::InvalidCallerClassForCredential);
        }
        if ct_eq_32(&self.subject_commitment, &[0u8; 32]) {
            return Err(LicenseError::ZeroSubjectCommitment);
        }
        if self.issued_epoch > self.expiry_epoch {
            return Err(LicenseError::InvalidEpochWindow);
        }
        if now_epoch < self.issued_epoch || now_epoch > self.expiry_epoch {
            return Err(LicenseError::ExpiredCredential);
        }
        let vk = decode_mldsa65_vk(&self.issuer_pk).map_err(|_| LicenseError::InvalidCredentialKey)?;
        let enc_sig = EncodedSignature::<MlDsa65>::try_from(self.signature.as_slice())
            .map_err(|_| LicenseError::InvalidCredentialSignature)?;
        let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig)
            .ok_or(LicenseError::InvalidCredentialSignature)?;
        if !vk.verify_with_context(&self.signing_digest(), CREDENTIAL_MLDSA_CTX, &sig) {
            return Err(LicenseError::InvalidCredentialSignature);
        }
        Ok(())
    }

    pub fn verify_pinned(
        &self,
        now_epoch: u64,
        trusted_issuer_pk_digests: &[[u8; 32]],
    ) -> Result<(), LicenseError> {
        let pk_digest = self.issuer_pk_digest();
        let mut trusted = false;
        for pinned in trusted_issuer_pk_digests {
            trusted |= ct_eq_32(&pk_digest, pinned);
        }
        if !trusted {
            return Err(LicenseError::UntrustedCredentialIssuer);
        }
        self.verify(now_epoch)
    }
}

/// Freshness-bound presentation token binding a verified `BlindedHumanitarianCredential`
/// to a non-zero `(presentation_nonce, context_digest)` and `presented_epoch`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HumanitarianPresentationToken {
    pub credential: BlindedHumanitarianCredential,
    pub presentation_nonce: [u8; 32],
    pub context_digest: [u8; 32],
    pub presented_epoch: u64,
    pub token_digest: [u8; 32],
}

/// Computes the canonical BLAKE3 binding digest for a `HumanitarianPresentationToken`.
pub fn compute_presentation_token_digest(
    credential: &BlindedHumanitarianCredential,
    presentation_nonce: &[u8; 32],
    context_digest: &[u8; 32],
    presented_epoch: u64,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-license/humanitarian-presentation-token/v1\0");
    h.update(&credential.signing_digest());
    h.update(&credential.signature);
    h.update(presentation_nonce);
    h.update(context_digest);
    h.update(&presented_epoch.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Creates a `HumanitarianPresentationToken` binding `(credential, presentation_nonce, context_digest)`
/// after validating non-zero nonce/context and credential validity at `presented_epoch`.
pub fn create_presentation_token(
    credential: BlindedHumanitarianCredential,
    presentation_nonce: [u8; 32],
    context_digest: [u8; 32],
    presented_epoch: u64,
) -> Result<HumanitarianPresentationToken, LicenseError> {
    if ct_eq_32(&presentation_nonce, &[0u8; 32]) || ct_eq_32(&context_digest, &[0u8; 32]) {
        return Err(LicenseError::InvalidPresentationToken);
    }
    credential.verify(presented_epoch)?;
    let token_digest = compute_presentation_token_digest(
        &credential,
        &presentation_nonce,
        &context_digest,
        presented_epoch,
    );
    Ok(HumanitarianPresentationToken {
        credential,
        presentation_nonce,
        context_digest,
        presented_epoch,
        token_digest,
    })
}

/// Verifies a `HumanitarianPresentationToken` for non-zero nonce/context, context equality,
/// freshness (`now_epoch - presented_epoch <= max_age_secs`), pinned issuer validity, and digest.
pub fn verify_presentation_token(
    token: &HumanitarianPresentationToken,
    expected_context_digest: &[u8; 32],
    now_epoch: u64,
    max_age_secs: u64,
    trusted_issuer_pk_digests: &[[u8; 32]],
) -> Result<(), LicenseError> {
    if ct_eq_32(&token.presentation_nonce, &[0u8; 32])
        || ct_eq_32(&token.context_digest, &[0u8; 32])
        || ct_eq_32(expected_context_digest, &[0u8; 32])
        || !ct_eq_32(&token.context_digest, expected_context_digest)
    {
        return Err(LicenseError::InvalidPresentationToken);
    }
    if max_age_secs == 0
        || token.presented_epoch < token.credential.issued_epoch
        || token.presented_epoch > now_epoch
        || now_epoch - token.presented_epoch > max_age_secs
    {
        return Err(LicenseError::ExpiredCredential);
    }
    token
        .credential
        .verify_pinned(now_epoch, trusted_issuer_pk_digests)?;
    let expected = compute_presentation_token_digest(
        &token.credential,
        &token.presentation_nonce,
        &token.context_digest,
        token.presented_epoch,
    );
    if !ct_eq_32(&token.token_digest, &expected) {
        return Err(LicenseError::InvalidPresentationToken);
    }
    Ok(())
}
