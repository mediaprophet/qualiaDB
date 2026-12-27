// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Pinned `ML-DSA-65` metering-authority energy and validation-effort attestations required
//! for incremental host-backbone re-forge delta admission.

use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use qualia_vault::{ct_eq_32, ML_DSA_65_SIG_LEN};

use crate::{issuer_pk_digest_of, RemunerationError};

/// FIPS 204 signing context for metering-authority re-forge energy attestations.
pub const P64_ENERGY_ATTEST_MLDSA_CTX: &[u8] =
    b"qualia-p64-remuneration/reforge-energy-attest/v1";
/// FIPS 204 signing context for validator re-forge validation-effort attestations.
pub const P64_VALIDATION_ATTEST_MLDSA_CTX: &[u8] =
    b"qualia-p64-remuneration/reforge-validation-attest/v1";

fn pk_is_pinned(digest: &[u8; 32], pinned: &[[u8; 32]]) -> bool {
    if pinned.is_empty() || ct_eq_32(digest, &[0u8; 32]) {
        return false;
    }
    let mut matched = false;
    for p in pinned {
        matched |= !ct_eq_32(p, &[0u8; 32]) && ct_eq_32(digest, p);
    }
    matched
}

fn verify_mldsa65_sig(
    digest: &[u8; 32],
    ctx: &[u8],
    sig_bytes: &[u8; ML_DSA_65_SIG_LEN],
    vk: &MlDsaVerifyingKey<MlDsa65>,
) -> bool {
    let Ok(enc) = EncodedSignature::<MlDsa65>::try_from(sig_bytes.as_slice()) else {
        return false;
    };
    let Some(sig) = MlDsaSignature::<MlDsa65>::decode(&enc) else {
        return false;
    };
    vk.verify_with_context(digest, ctx, &sig)
}

/// Signed metering-authority energy attestation bound to `(cartridge_sha256, new_host_backbone_sha256)`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SignedReforgeEnergyAttestation {
    pub cartridge_sha256: [u8; 32],
    pub new_host_backbone_sha256: [u8; 32],
    pub energy_microledger_id: [u8; 32],
    pub reforge_energy_units: u64,
    pub authority_pk_digest: [u8; 32],
    pub mldsa_sig: [u8; ML_DSA_65_SIG_LEN],
}

impl SignedReforgeEnergyAttestation {
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-p64-remuneration/energy-attest-digest/v1\0");
        h.update(&self.cartridge_sha256);
        h.update(&self.new_host_backbone_sha256);
        h.update(&self.energy_microledger_id);
        h.update(&self.reforge_energy_units.to_le_bytes());
        h.update(&self.authority_pk_digest);
        *h.finalize().as_bytes()
    }

    pub fn sign(
        cartridge_sha256: [u8; 32],
        new_host_backbone_sha256: [u8; 32],
        energy_microledger_id: [u8; 32],
        reforge_energy_units: u64,
        authority_sk: &ExpandedSigningKey<MlDsa65>,
    ) -> Result<Self, RemunerationError> {
        if cartridge_sha256 == [0u8; 32] {
            return Err(RemunerationError::InvalidCartridgeDigest);
        }
        if new_host_backbone_sha256 == [0u8; 32] {
            return Err(RemunerationError::InvalidHostBackbone);
        }
        if energy_microledger_id == [0u8; 32] || reforge_energy_units == 0 {
            return Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt);
        }
        let mut att = Self {
            cartridge_sha256,
            new_host_backbone_sha256,
            energy_microledger_id,
            reforge_energy_units,
            authority_pk_digest: issuer_pk_digest_of(&authority_sk.verifying_key()),
            mldsa_sig: [0u8; ML_DSA_65_SIG_LEN],
        };
        let sig = authority_sk
            .sign_deterministic(&att.signing_digest(), P64_ENERGY_ATTEST_MLDSA_CTX)
            .map_err(|_| RemunerationError::InvalidEnergyAttestation)?;
        att.mldsa_sig.copy_from_slice(sig.encode().as_slice());
        Ok(att)
    }

    pub fn verify_pinned(
        &self,
        expected_cartridge: &[u8; 32],
        expected_backbone: &[u8; 32],
        expected_microledger_id: &[u8; 32],
        expected_energy_units: u64,
        authority_vk: &MlDsaVerifyingKey<MlDsa65>,
        pinned_authority_pk_digests: &[[u8; 32]],
    ) -> Result<(), RemunerationError> {
        let vk_digest = issuer_pk_digest_of(authority_vk);
        if !pk_is_pinned(&vk_digest, pinned_authority_pk_digests)
            || !ct_eq_32(&self.authority_pk_digest, &vk_digest)
        {
            return Err(RemunerationError::UntrustedMeteringAuthority);
        }
        if !ct_eq_32(&self.cartridge_sha256, expected_cartridge)
            || !ct_eq_32(&self.new_host_backbone_sha256, expected_backbone)
            || !ct_eq_32(&self.energy_microledger_id, expected_microledger_id)
            || self.reforge_energy_units != expected_energy_units
            || self.reforge_energy_units == 0
        {
            return Err(RemunerationError::InvalidEnergyAttestation);
        }
        if !verify_mldsa65_sig(
            &self.signing_digest(),
            P64_ENERGY_ATTEST_MLDSA_CTX,
            &self.mldsa_sig,
            authority_vk,
        ) {
            return Err(RemunerationError::InvalidEnergyAttestation);
        }
        Ok(())
    }
}

/// Signed validation-effort attestation bound to `(cartridge_sha256, new_host_backbone_sha256,
/// energy_microledger_id, reforge_nonce)`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SignedValidationEffortAttestation {
    pub cartridge_sha256: [u8; 32],
    pub new_host_backbone_sha256: [u8; 32],
    pub energy_microledger_id: [u8; 32],
    pub reforge_nonce: u64,
    pub validation_effort_units: u64,
    pub validator_pk_digest: [u8; 32],
    pub mldsa_sig: [u8; ML_DSA_65_SIG_LEN],
}

impl SignedValidationEffortAttestation {
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-p64-remuneration/validation-attest-digest/v2\0");
        h.update(&self.cartridge_sha256);
        h.update(&self.new_host_backbone_sha256);
        h.update(&self.energy_microledger_id);
        h.update(&self.reforge_nonce.to_le_bytes());
        h.update(&self.validation_effort_units.to_le_bytes());
        h.update(&self.validator_pk_digest);
        *h.finalize().as_bytes()
    }

    pub fn sign(
        cartridge_sha256: [u8; 32],
        new_host_backbone_sha256: [u8; 32],
        energy_microledger_id: [u8; 32],
        reforge_nonce: u64,
        validation_effort_units: u64,
        validator_sk: &ExpandedSigningKey<MlDsa65>,
    ) -> Result<Self, RemunerationError> {
        if cartridge_sha256 == [0u8; 32] {
            return Err(RemunerationError::InvalidCartridgeDigest);
        }
        if new_host_backbone_sha256 == [0u8; 32] {
            return Err(RemunerationError::InvalidHostBackbone);
        }
        if energy_microledger_id == [0u8; 32] {
            return Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt);
        }
        if reforge_nonce == 0 {
            return Err(RemunerationError::ZeroNonce);
        }
        if validation_effort_units == 0 {
            return Err(RemunerationError::InvalidValidationAttestation);
        }
        let mut att = Self {
            cartridge_sha256,
            new_host_backbone_sha256,
            energy_microledger_id,
            reforge_nonce,
            validation_effort_units,
            validator_pk_digest: issuer_pk_digest_of(&validator_sk.verifying_key()),
            mldsa_sig: [0u8; ML_DSA_65_SIG_LEN],
        };
        let sig = validator_sk
            .sign_deterministic(&att.signing_digest(), P64_VALIDATION_ATTEST_MLDSA_CTX)
            .map_err(|_| RemunerationError::InvalidValidationAttestation)?;
        att.mldsa_sig.copy_from_slice(sig.encode().as_slice());
        Ok(att)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn verify_pinned(
        &self,
        expected_cartridge: &[u8; 32],
        expected_backbone: &[u8; 32],
        expected_microledger_id: &[u8; 32],
        expected_reforge_nonce: u64,
        expected_effort_units: u64,
        validator_vk: &MlDsaVerifyingKey<MlDsa65>,
        pinned_validator_pk_digests: &[[u8; 32]],
    ) -> Result<(), RemunerationError> {
        let vk_digest = issuer_pk_digest_of(validator_vk);
        if !pk_is_pinned(&vk_digest, pinned_validator_pk_digests)
            || !ct_eq_32(&self.validator_pk_digest, &vk_digest)
        {
            return Err(RemunerationError::UntrustedValidator);
        }
        if !ct_eq_32(&self.cartridge_sha256, expected_cartridge)
            || !ct_eq_32(&self.new_host_backbone_sha256, expected_backbone)
            || !ct_eq_32(&self.energy_microledger_id, expected_microledger_id)
            || *expected_microledger_id == [0u8; 32]
            || self.reforge_nonce == 0
            || self.reforge_nonce != expected_reforge_nonce
            || self.validation_effort_units == 0
            || self.validation_effort_units != expected_effort_units
        {
            return Err(RemunerationError::InvalidValidationAttestation);
        }
        if !verify_mldsa65_sig(
            &self.signing_digest(),
            P64_VALIDATION_ATTEST_MLDSA_CTX,
            &self.mldsa_sig,
            validator_vk,
        ) {
            return Err(RemunerationError::InvalidValidationAttestation);
        }
        Ok(())
    }
}

/// Pinned attestation bundle verified before admitting any incremental host re-forge delta.
#[derive(Copy, Clone, Debug)]
pub struct ReforgeAttestationBundle<'a> {
    pub energy_attestation: &'a SignedReforgeEnergyAttestation,
    pub metering_authority_vk: &'a MlDsaVerifyingKey<MlDsa65>,
    pub pinned_metering_pk_digests: &'a [[u8; 32]],
    pub validation_attestation: &'a SignedValidationEffortAttestation,
    pub validator_vk: &'a MlDsaVerifyingKey<MlDsa65>,
    pub pinned_validator_pk_digests: &'a [[u8; 32]],
}
