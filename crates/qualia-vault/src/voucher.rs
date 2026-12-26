// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Hybrid `secp256k1` Schnorr + FIPS 204 `ML-DSA-65` voucher signing, verification, and progression.

use k256::schnorr::{
    Signature as SchnorrSignature, SigningKey as SchnorrSigningKey,
    VerifyingKey as SchnorrVerifyingKey,
};
use ml_dsa::{
    EncodedSignature, EncodedVerifyingKey, ExpandedSigningKey, MlDsa65,
    Signature as MlDsaSignature, VerifyingKey as MlDsaVerifyingKey,
};

use crate::abi::{
    HybridChannelVoucher, LeU128, M31_PRIME, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};
use crate::rln::{digest_to_m31_x, evaluate_rln_share, RlnShare};

/// Fixed FIPS 204 context string bound to every `HybridChannelVoucher` `ML-DSA-65` signature.
pub const VOUCHER_MLDSA_CTX: &[u8] = b"qualia-vault/hybrid-voucher/v1";

/// Errors produced while encoding, signing, verifying, or advancing a `HybridChannelVoucher`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VoucherError {
    /// Explicit `_trailing_padding` bytes were non-zero.
    NonZeroPadding,
    /// Embedded RLN `y` coordinate was not strictly less than `M31_PRIME`.
    InvalidRlnFieldElement,
    /// Hybrid signature generation failed.
    SigningFailed,
    /// `secp256k1` BIP-340 Schnorr signature decoding or verification failed.
    InvalidSchnorrSignature,
    /// FIPS 204 `ML-DSA-65` signature decoding or verification failed.
    InvalidMlDsaSignature,
    /// `ML-DSA-65` verifying key bytes could not be converted.
    InvalidVerifyingKey,
    /// Next voucher belonged to a different `channel_id`.
    ChannelMismatch,
    /// Next voucher `sequence_nonce` was not strictly greater than the previous nonce.
    NonMonotonicNonce {
        /// Previous voucher sequence nonce.
        prev: u64,
        /// Candidate next voucher sequence nonce.
        next: u64,
    },
    /// Next voucher `cumulative_units` decreased below the previous value.
    NonMonotonicUnits {
        /// Previous cumulative units.
        prev: LeU128,
        /// Candidate next cumulative units.
        next: LeU128,
    },
}

/// Encodes an `ML-DSA-65` verifying key into its canonical 1,952-byte representation.
pub fn encode_mldsa65_vk(vk: &MlDsaVerifyingKey<MlDsa65>) -> [u8; ML_DSA_65_PK_LEN] {
    let encoded = vk.encode();
    let mut out = [0u8; ML_DSA_65_PK_LEN];
    out.copy_from_slice(encoded.as_slice());
    out
}

/// Decodes a canonical 1,952-byte array into an `ML-DSA-65` verifying key.
pub fn decode_mldsa65_vk(
    bytes: &[u8; ML_DSA_65_PK_LEN],
) -> Result<MlDsaVerifyingKey<MlDsa65>, VoucherError> {
    let enc = EncodedVerifyingKey::<MlDsa65>::try_from(bytes.as_slice())
        .map_err(|_| VoucherError::InvalidVerifyingKey)?;
    Ok(MlDsaVerifyingKey::<MlDsa65>::decode(&enc))
}

/// Computes the pre-RLN BLAKE3 message digest mapped to the RLN polynomial `x` coordinate.
pub fn voucher_rln_message_digest(
    channel_id: &[u8; 32],
    envelope_or_policy_hash: &[u8; 32],
    cumulative_units: LeU128,
    sequence_nonce: u64,
    epoch_slot: u32,
    epoch_anchor: &[u8; 32],
) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"qualia-vault/hybrid-voucher-rln-msg/v1\0");
    hasher.update(channel_id);
    hasher.update(envelope_or_policy_hash);
    hasher.update(&cumulative_units.0);
    hasher.update(&sequence_nonce.to_le_bytes());
    hasher.update(&epoch_slot.to_le_bytes());
    hasher.update(epoch_anchor);
    *hasher.finalize().as_bytes()
}

/// Reconstructs the public `RlnShare` embedded in a `HybridChannelVoucher`.
pub fn extract_rln_share(voucher: &HybridChannelVoucher) -> RlnShare {
    let epoch_slot = voucher.rln_slot();
    let msg_digest = voucher_rln_message_digest(
        &voucher.channel_id,
        &voucher.envelope_or_policy_hash,
        voucher.cumulative_units,
        voucher.sequence_nonce,
        epoch_slot,
        &voucher.epoch_anchor,
    );
    RlnShare {
        epoch_slot,
        x: digest_to_m31_x(&msg_digest),
        y: voucher.rln_y_m31(),
    }
}

/// Deterministically signs a `HybridChannelVoucher` with BIP-340 Schnorr, `ML-DSA-65`, and RLN.
#[allow(clippy::too_many_arguments)]
pub fn sign_hybrid_voucher(
    channel_id: [u8; 32],
    envelope_or_policy_hash: [u8; 32],
    cumulative_units: LeU128,
    sequence_nonce: u64,
    epoch_slot: u32,
    rln_slash_key: u32,
    epoch_anchor: [u8; 32],
    schnorr_sk: &SchnorrSigningKey,
    mldsa_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<HybridChannelVoucher, VoucherError> {
    let rln_msg = voucher_rln_message_digest(
        &channel_id,
        &envelope_or_policy_hash,
        cumulative_units,
        sequence_nonce,
        epoch_slot,
        &epoch_anchor,
    );
    let share = evaluate_rln_share(rln_slash_key, epoch_slot, &rln_msg);
    let rln_slot_and_nullifier_y =
        HybridChannelVoucher::pack_rln_slot_and_y(share.epoch_slot, share.y);

    let mut voucher = HybridChannelVoucher {
        channel_id,
        envelope_or_policy_hash,
        cumulative_units,
        sequence_nonce,
        rln_slot_and_nullifier_y,
        epoch_anchor,
        schnorr_sig_64: [0u8; 64],
        ml_dsa_65_sig: [0u8; ML_DSA_65_SIG_LEN],
        _trailing_padding: [0u8; 3],
    };

    let digest = voucher.signing_digest();
    let mut aux_hasher = blake3::Hasher::new();
    aux_hasher.update(b"qualia-vault/schnorr-aux/v1\0");
    aux_hasher.update(&digest);
    aux_hasher.update(&channel_id);
    aux_hasher.update(&sequence_nonce.to_le_bytes());
    let aux_rand = *aux_hasher.finalize().as_bytes();

    let schnorr_sig = schnorr_sk
        .sign_raw(&digest, &aux_rand)
        .map_err(|_| VoucherError::SigningFailed)?;
    let schnorr_bytes = schnorr_sig.to_bytes();
    voucher.schnorr_sig_64.copy_from_slice(schnorr_bytes.as_slice());

    let mldsa_sig = mldsa_sk
        .sign_deterministic(&digest, VOUCHER_MLDSA_CTX)
        .map_err(|_| VoucherError::SigningFailed)?;
    let mldsa_bytes = mldsa_sig.encode();
    voucher.ml_dsa_65_sig.copy_from_slice(mldsa_bytes.as_slice());

    Ok(voucher)
}

/// Verifies trailing-padding zeroization, RLN field range, Schnorr signature, and `ML-DSA-65` signature.
pub fn verify_hybrid_voucher(
    voucher: &HybridChannelVoucher,
    schnorr_vk: &SchnorrVerifyingKey,
    mldsa_vk: &MlDsaVerifyingKey<MlDsa65>,
) -> Result<(), VoucherError> {
    if voucher._trailing_padding != [0u8; 3] {
        return Err(VoucherError::NonZeroPadding);
    }
    if voucher.rln_y_m31() >= M31_PRIME {
        return Err(VoucherError::InvalidRlnFieldElement);
    }

    let digest = voucher.signing_digest();
    let schnorr_sig = SchnorrSignature::try_from(voucher.schnorr_sig_64.as_slice())
        .map_err(|_| VoucherError::InvalidSchnorrSignature)?;
    schnorr_vk
        .verify_raw(&digest, &schnorr_sig)
        .map_err(|_| VoucherError::InvalidSchnorrSignature)?;

    let enc_sig = EncodedSignature::<MlDsa65>::try_from(voucher.ml_dsa_65_sig.as_slice())
        .map_err(|_| VoucherError::InvalidMlDsaSignature)?;
    let mldsa_sig =
        MlDsaSignature::<MlDsa65>::decode(&enc_sig).ok_or(VoucherError::InvalidMlDsaSignature)?;
    if !mldsa_vk.verify_with_context(&digest, VOUCHER_MLDSA_CTX, &mldsa_sig) {
        return Err(VoucherError::InvalidMlDsaSignature);
    }

    Ok(())
}

/// Enforces channel consistency, strictly increasing `sequence_nonce`, and monotonic `cumulative_units`.
pub fn check_voucher_progression(
    prev: &HybridChannelVoucher,
    next: &HybridChannelVoucher,
) -> Result<(), VoucherError> {
    if next._trailing_padding != [0u8; 3] {
        return Err(VoucherError::NonZeroPadding);
    }
    if next.rln_y_m31() >= M31_PRIME {
        return Err(VoucherError::InvalidRlnFieldElement);
    }
    if !crate::ct_eq_32(&prev.channel_id, &next.channel_id) {
        return Err(VoucherError::ChannelMismatch);
    }
    if next.sequence_nonce <= prev.sequence_nonce {
        return Err(VoucherError::NonMonotonicNonce {
            prev: prev.sequence_nonce,
            next: next.sequence_nonce,
        });
    }
    if !next.cumulative_units.ge(prev.cumulative_units) {
        return Err(VoucherError::NonMonotonicUnits {
            prev: prev.cumulative_units,
            next: next.cumulative_units,
        });
    }
    Ok(())
}
